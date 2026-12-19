//! An animation work's timelines, tracks and settings in the project file (as JSON beside the
//! layers, which keep their ids).

use craftstudiopaint_engine::animation::{
    Animation, CelKey, CelTrack, Channel, Interp, LayerKeys, NumKey, OnionColour, OnionSkin, Timeline,
};
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::geom::{IRect, Vec2};
use serde_json::{Value, json};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> [u8; 16] {
    let mut out = [0u8; 16];
    for (k, slot) in out.iter_mut().enumerate() {
        *slot = s.get(2 * k..2 * k + 2).and_then(|p| u8::from_str_radix(p, 16).ok()).unwrap_or(0);
    }
    out
}

fn rgb(c: Rgba) -> u32 {
    c.rgb_hex()
}

fn from_rgb(v: Option<&Value>, default: Rgba) -> Rgba {
    v.and_then(Value::as_u64).map_or(default, |c| {
        let c = c as u32;
        let ch = |s: u32| f32::from(((c >> s) & 0xFF) as u8) / 255.0;
        Rgba::new(ch(16), ch(8), ch(0), 1.0)
    })
}

/// A layer's keyframes as the project file keeps them: the opacity's keys where files have always had
/// them, the other channels' by their names, and each channel's value without keys.
fn keyed_json(k: &LayerKeys) -> Value {
    let keys =
        |c: Channel| k.curve(c).iter().map(|key| json!([key.frame, key.value, key.interp.code()])).collect::<Vec<_>>();
    let moves: serde_json::Map<String, Value> = Channel::ALL
        .iter()
        .zip(Channel::NAMES)
        .filter(|(c, _)| **c != Channel::Opacity && !k.curve(**c).is_empty())
        .map(|(c, n)| (n.to_owned(), json!(keys(*c))))
        .collect();
    json!({
        "layer": k.layer, "on": k.on, "opacity": keys(Channel::Opacity), "moves": moves,
        "base": k.base, "aspect": k.keep_aspect,
    })
}

/// A layer's keyframes read back (files from before layers could be moved hold opacity keys alone; the
/// layer stands still about `centre` then, its own opacity what `opacity` says it was saved at).
fn keyed_from(v: &Value, centre: Vec2, opacity: &dyn Fn(u64) -> f32) -> Option<LayerKeys> {
    let real = |v: Option<&Value>| v.and_then(Value::as_f64).map(|x| x as f32);
    let layer = v.get("layer")?.as_u64()?;
    let mut k = LayerKeys::new(layer, centre, Channel::Opacity.clean(opacity(layer)));
    k.on = v.get("on").and_then(Value::as_bool).unwrap_or(true);
    k.keep_aspect = v.get("aspect").and_then(Value::as_bool).unwrap_or(true);
    let base = v.get("base").and_then(Value::as_array);
    for ((i, c), name) in Channel::ALL.iter().enumerate().zip(Channel::NAMES) {
        if let (Some(b), Some(slot)) = (real(base.and_then(|b| b.get(i))), k.base.get_mut(i)) {
            *slot = c.clean(b);
        }
        let keys = if *c == Channel::Opacity { v.get(name) } else { v.get("moves").and_then(|m| m.get(name)) };
        let mut keys: Vec<NumKey> = keys
            .and_then(Value::as_array)
            .map(|keys| {
                keys.iter()
                    .filter_map(|key| {
                        Some(NumKey {
                            frame: u32::try_from(key.get(0)?.as_u64()?).ok()?,
                            value: c.clean(real(key.get(1))?),
                            interp: Interp::of_code(key.get(2).and_then(Value::as_str).unwrap_or("")),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        keys.sort_by_key(|key| key.frame);
        keys.dedup_by_key(|key| key.frame);
        if let Some(curve) = k.curve_mut(*c) {
            *curve = keys;
        }
    }
    Some(k)
}

/// `a` as the project file keeps it.
pub fn to_json(a: &Animation) -> Value {
    let timelines: Vec<Value> = a
        .timelines
        .iter()
        .map(|t| {
            let tracks: Vec<Value> = t
                .tracks
                .iter()
                .map(|tr| json!({ "folder": tr.folder, "keys": tr.keys.iter().map(|k| json!([k.frame, k.cel])).collect::<Vec<_>>() }))
                .collect();
            json!({
                "name": t.name, "fps": t.fps, "start": t.start, "end": t.end, "current": t.current,
                "biggestEnd": t.biggest_end, "division": t.division, "scene": t.scene, "shot": t.shot,
                "uuid": hex(&t.uuid), "tracks": tracks,
                "keyed": t.keyed.iter().map(keyed_json).collect::<Vec<_>>(),
            })
        })
        .collect();
    let o = &a.onion;
    json!({
        "timelines": timelines,
        "current": a.current,
        "enabled": a.enabled,
        "editedOnly": a.edited_only,
        "frame": a.frame.map(|r| json!([r.x0, r.y0, r.x1, r.y1])),
        "light": {
            "on": a.light.on, "locked": a.light.locked, "opacity": a.light.opacity,
            "canvas": a.light.canvas,
            "cels": a.light.cels.iter().map(|(c, l)| json!([c, l])).collect::<Vec<_>>(),
        },
        "onion": {
            "on": o.on, "before": o.before, "after": o.after, "mono": o.mode == OnionColour::Monochrome,
            "beforeColour": rgb(o.before_colour), "afterColour": rgb(o.after_colour),
            "useOpacity": o.use_opacity, "start": o.start, "step": o.step,
        },
    })
}

fn u(v: &Value, k: &str, default: u32) -> u32 {
    v.get(k).and_then(Value::as_u64).map_or(default, |x| u32::try_from(x).unwrap_or(u32::MAX))
}

/// An animation read back (none: not one, or no timeline); `centre` the canvas's middle, where a
/// layer turns about when its file doesn't say, and `opacity` each layer's as saved.
pub fn from_json(v: Option<&Value>, centre: Vec2, opacity: &dyn Fn(u64) -> f32) -> Option<Animation> {
    let v = v.filter(|v| v.is_object())?;
    let timelines: Vec<Timeline> = v
        .get("timelines")?
        .as_array()?
        .iter()
        .take(1000)
        .map(|t| {
            let mut tl = Timeline::new(t.get("name").and_then(Value::as_str).unwrap_or(""), u(t, "fps", 30), 1);
            tl.start = u(t, "start", 0);
            tl.end = u(t, "end", 1).max(tl.start + 1);
            tl.current = u(t, "current", 0);
            tl.biggest_end = u(t, "biggestEnd", tl.end).max(tl.end);
            tl.division = u(t, "division", 6).max(1);
            tl.scene = u(t, "scene", 1);
            tl.shot = u(t, "shot", 1);
            tl.uuid = unhex(t.get("uuid").and_then(Value::as_str).unwrap_or(""));
            tl.tracks = t
                .get("tracks")
                .and_then(Value::as_array)
                .map(|tracks| {
                    tracks
                        .iter()
                        .filter_map(|tr| {
                            let folder = tr.get("folder")?.as_u64()?;
                            let mut keys: Vec<CelKey> = tr
                                .get("keys")
                                .and_then(Value::as_array)
                                .map(|ks| {
                                    ks.iter()
                                        .filter_map(|k| {
                                            let frame = u32::try_from(k.get(0)?.as_u64()?).ok()?;
                                            let cel = k.get(1).and_then(Value::as_str).map(str::to_owned);
                                            Some(CelKey { frame, cel })
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();
                            keys.sort_by_key(|k| k.frame);
                            keys.dedup_by_key(|k| k.frame);
                            Some(CelTrack { folder, keys })
                        })
                        .collect()
                })
                .unwrap_or_default();
            tl.keyed = t
                .get("keyed")
                .and_then(Value::as_array)
                .map(|ks| ks.iter().filter_map(|k| keyed_from(k, centre, opacity)).collect())
                .unwrap_or_default();
            tl
        })
        .collect();
    if timelines.is_empty() {
        return None;
    }
    let mut a = Animation::with(Timeline::new("", 1, 1));
    a.current = v.get("current").and_then(Value::as_u64).map_or(0, |c| c as usize).min(timelines.len() - 1);
    a.timelines = timelines;
    a.enabled = v.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    a.edited_only = v.get("editedOnly").and_then(Value::as_bool).unwrap_or(false);
    a.frame = v.get("frame").and_then(Value::as_array).and_then(|f| {
        let n = |k: usize| f.get(k).and_then(Value::as_i64).and_then(|x| i32::try_from(x).ok());
        Some(IRect { x0: n(0)?, y0: n(1)?, x1: n(2)?, y1: n(3)? })
    });
    if let Some(l) = v.get("light") {
        let ids = |x: Option<&Value>| -> Vec<u64> {
            x.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).collect()).unwrap_or_default()
        };
        a.light.on = l.get("on").and_then(Value::as_bool).unwrap_or(false);
        a.light.locked = l.get("locked").and_then(Value::as_u64);
        a.light.opacity = l.get("opacity").and_then(Value::as_f64).map_or(0.5, |o| (o as f32).clamp(0.0, 1.0));
        a.light.canvas = ids(l.get("canvas"));
        a.light.cels = l
            .get("cels")
            .and_then(Value::as_array)
            .map(|cs| cs.iter().filter_map(|c| Some((c.get(0)?.as_u64()?, ids(c.get(1))))).collect())
            .unwrap_or_default();
    }
    if let Some(o) = v.get("onion") {
        let d = OnionSkin::default();
        a.onion = OnionSkin {
            on: o.get("on").and_then(Value::as_bool).unwrap_or(false),
            before: u(o, "before", d.before).min(99),
            after: u(o, "after", d.after).min(99),
            mode: if o.get("mono").and_then(Value::as_bool).unwrap_or(true) {
                OnionColour::Monochrome
            } else {
                OnionColour::Colour
            },
            before_colour: from_rgb(o.get("beforeColour"), d.before_colour),
            after_colour: from_rgb(o.get("afterColour"), d.after_colour),
            use_opacity: o.get("useOpacity").and_then(Value::as_bool).unwrap_or(true),
            start: u(o, "start", d.start).min(100),
            step: u(o, "step", d.step).min(100),
        };
    }
    Some(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_animation_comes_back_from_the_project_file_as_it_went() {
        let mut t = Timeline::new("Timeline 1", 24, 48);
        t.track_mut(7).unwrap().set(0, Some("1".into()));
        t.track_mut(7).unwrap().set(5, None);
        t.current = 9;
        t.uuid = [3; 16];
        let mut k = LayerKeys::new(4, Vec2::new(432.0, 324.0), 0.75);
        k.set(Channel::Opacity, 2, 0.5, Interp::Linear);
        k.set(Channel::Opacity, 8, 1.0, Interp::Smooth);
        k.set(Channel::PlaceX, 0, -120.25, Interp::Smooth);
        k.set(Channel::Turn, 3, 33.5, Interp::Hold);
        k.keep_aspect = false;
        t.keyed.push(k);
        let mut off = LayerKeys::new(5, Vec2::new(10.0, 20.0), 1.0);
        off.set(Channel::ScaleY, 7, 250.0, Interp::Linear);
        off.on = false;
        t.keyed.push(off);
        let mut a = Animation::with(t);
        a.timelines.push(Timeline::new("Second", 12, 6));
        a.current = 1;
        a.frame = Some(IRect { x0: 72, y0: 54, x1: 792, y1: 594 });
        a.onion.before = 3;
        a.onion.after_colour = Rgba::new(1.0, 0.0, 0.0, 1.0);
        a.light.on = true;
        a.light.locked = Some(7);
        a.light.register(Some(7), 9);
        a.light.register(None, 3);
        let text = to_json(&a).to_string();
        let back = from_json(Some(&serde_json::from_str(&text).unwrap()), Vec2::ZERO, &|_| 1.0).unwrap();
        assert_eq!(back, a);
        assert!(from_json(Some(&json!({ "timelines": [] })), Vec2::ZERO, &|_| 1.0).is_none());
        assert!(from_json(Some(&json!("x")), Vec2::ZERO, &|_| 1.0).is_none());
    }

    #[test]
    fn a_file_from_before_layers_moved_keeps_its_opacity_keys_and_stands_still() {
        let v = json!({ "timelines": [{ "name": "T", "fps": 24, "start": 0, "end": 10, "keyed": [
            { "layer": 9, "opacity": [[0, 0.25, "Linear"], [4, 1.0, "Default"]] }
        ] }] });
        let a = from_json(Some(&v), Vec2::new(50.0, 40.0), &|id| if id == 9 { 0.5 } else { 1.0 }).unwrap();
        let k = a.timelines[0].keys(9).expect("on");
        assert_eq!((k.opacity_at(0), k.opacity_at(4), k.map_at(3)), (Some(0.25), Some(1.0), None));
        assert_eq!((k.motion_at(0).centre, k.own_opacity()), (Vec2::new(50.0, 40.0), 0.5));
    }
}
