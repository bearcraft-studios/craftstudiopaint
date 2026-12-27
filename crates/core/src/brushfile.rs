//! The brushes a project file's vector lines were drawn with, kept whole: every setting, and the
//! tip pictures and papers they name with their pixels. A line drawn with a brush brought in from a
//! file, or with one of ours whose settings were changed, looks the same when it is opened again. The
//! lines name their brush by its number; two lines of one brush share it (its size and opacity apart:
//! those are kept with each line).
//!
//! One list names every setting for writing and reading alike ([`fields`]); it takes the settings
//! apart field by field, so that one added later has to be added here too.

use std::collections::HashMap;

use craftstudiopaint_engine::curve::Curve;
use craftstudiopaint_engine::dynamics::Effector;
use craftstudiopaint_engine::flood::ScaleMode;
use craftstudiopaint_engine::materials;
use craftstudiopaint_engine::subtool::{
    AntiAliasing, AntiOverflow, BlendMode, BrushSettings, BrushTip, ColourJitter, ColourMixing, Correction, Direction,
    DualBrush, DualMode, EraseSettings, Flip, Gap, InOutKind, Ink, JitterTarget, Length, Quality, Repeat, Spray,
    StabilizationMode, StartEnd, StrokeSettings, Texture, TextureMode, ToolKind, WaterEdge,
};
use serde_json::{Map, Value, json};

/// The most entries read of one of a brush's lists.
const MOST: usize = 256;

static NOTHING: Value = Value::Null;

/// Settings going into a file, or coming out of one over what they were (`read`): each under its name.
struct Io<'a> {
    read: Option<&'a Value>,
    out: Map<String, Value>,
}

impl Io<'_> {
    fn found(&self, k: &str) -> Option<&Value> {
        self.read.and_then(|v| v.get(k))
    }

    fn put(&mut self, k: &str, v: Value) {
        if self.read.is_none() {
            self.out.insert(k.to_owned(), v);
        }
    }

    fn num(&mut self, k: &str, v: &mut f32) {
        self.put(k, json!(*v));
        if let Some(n) = self.found(k).and_then(number) {
            *v = n;
        }
    }

    fn flag(&mut self, k: &str, v: &mut bool) {
        self.put(k, json!(*v));
        if let Some(b) = self.found(k).and_then(Value::as_bool) {
            *v = b;
        }
    }

    fn whole<T: Copy + Into<i64> + TryFrom<i64>>(&mut self, k: &str, v: &mut T) {
        self.put(k, json!((*v).into()));
        if let Some(n) = self.found(k).and_then(Value::as_i64).and_then(|n| T::try_from(n).ok()) {
            *v = n;
        }
    }

    /// A choice, by the number the sub tool files give it.
    fn choice<T: Copy>(&mut self, k: &str, v: &mut T, code: fn(T) -> i32, of: fn(i32) -> T) {
        self.put(k, json!(code(*v)));
        if let Some(c) = self.found(k).and_then(Value::as_i64).and_then(|c| i32::try_from(c).ok()) {
            *v = of(c);
        }
    }

    /// Settings of their own under one name.
    fn part<T>(&mut self, k: &str, v: &mut T, each: impl FnOnce(&mut T, &mut Io)) {
        let mut io = Io { read: self.read.map(|r| r.get(k).unwrap_or(&NOTHING)), out: Map::new() };
        each(v, &mut io);
        self.put(k, Value::Object(io.out));
    }

    fn length(&mut self, k: &str, v: &mut Length) {
        self.part(k, v, |Length { value, tens }, io| {
            io.num("value", value);
            io.flag("tens", tens);
        });
    }

    fn effector(&mut self, k: &str, v: &mut Effector) {
        self.part(k, v, |e, io| {
            let Effector {
                available,
                on,
                pressure_min,
                tilt_min,
                velocity_min,
                random_min,
                tilt_max,
                pressure_curve,
                tilt_curve,
                velocity_curve,
            } = e;
            io.whole("available", available);
            io.whole("on", on);
            io.num("pressureMin", pressure_min);
            io.num("tiltMin", tilt_min);
            io.num("velocityMin", velocity_min);
            io.num("randomMin", random_min);
            io.num("tiltMax", tilt_max);
            io.curve("pressure", pressure_curve);
            io.curve("tilt", tilt_curve);
            io.curve("velocity", velocity_curve);
        });
        if self.read.is_some() {
            *v = std::mem::take(v).clamped();
        }
    }

    fn curve(&mut self, k: &str, v: &mut Curve) {
        self.put(k, json!(v.points().iter().map(|p| [p.0, p.1]).collect::<Vec<_>>()));
        if let Some(a) = self.found(k).and_then(Value::as_array) {
            let points: Vec<(f32, f32)> =
                a.iter().take(MOST).filter_map(|p| Some((number(p.get(0)?)?, number(p.get(1)?)?))).collect();
            if !points.is_empty() {
                *v = Curve::new(&points);
            }
        }
    }

    fn direction(&mut self, k: &str, v: &mut Direction) {
        self.part(k, v, |Direction { angle, sources, random }, io| {
            io.num("angle", angle);
            io.whole("sources", sources);
            io.num("random", random);
        });
    }
}

fn number(v: &Value) -> Option<f32> {
    v.as_f64().map(|n| n as f32).filter(|n| n.is_finite()).map(|n| n.clamp(-1e6, 1e6))
}

fn kind_of(c: i32) -> ToolKind {
    [ToolKind::Brush, ToolKind::Eraser].into_iter().find(|k| k.code() == c).unwrap_or(ToolKind::Pen)
}

/// A tip's settings, its pictures apart ([`pictures`]).
fn tip(t: &mut BrushTip, io: &mut Io) {
    let BrushTip {
        pictures: _,
        unread: _,
        hardness,
        thickness,
        thickness_effector,
        vertical,
        direction,
        flip_horizontal,
        flip_vertical,
        flow,
        flow_effector,
        adjust_flow_by_gap,
    } = t;
    io.num("hardness", hardness);
    io.num("thickness", thickness);
    io.effector("thicknessBy", thickness_effector);
    io.flag("vertical", vertical);
    io.direction("direction", direction);
    io.choice("flipHorizontal", flip_horizontal, Flip::code, Flip::from_code);
    io.choice("flipVertical", flip_vertical, Flip::code, Flip::from_code);
    io.num("flow", flow);
    io.effector("flowBy", flow_effector);
    io.flag("flowByGap", adjust_flow_by_gap);
}

fn spray(s: &mut Spray, io: &mut Io) {
    let Spray { on, size, size_effector, size_linked, density, density_effector, bias, direction, fixed } = s;
    io.flag("on", on);
    io.length("size", size);
    io.effector("sizeBy", size_effector);
    io.flag("sizeLinked", size_linked);
    io.num("density", density);
    io.effector("densityBy", density_effector);
    io.num("bias", bias);
    io.direction("direction", direction);
    io.flag("fixed", fixed);
}

fn stroke(s: &mut StrokeSettings, io: &mut Io) {
    let StrokeSettings { gap, interval, interval_effector, continuous, adjust_velocity, ribbon, repeat, darken_tips } =
        s;
    io.choice("gap", gap, Gap::code, Gap::from_code);
    io.num("interval", interval);
    io.effector("intervalBy", interval_effector);
    io.flag("continuous", continuous);
    io.flag("velocity", adjust_velocity);
    io.flag("ribbon", ribbon);
    io.choice("repeat", repeat, Repeat::code, Repeat::from_code);
    io.flag("darken", darken_tips);
}

/// A texture's settings, its paper apart ([`pictures`]).
fn texture(t: &mut Texture, io: &mut Io) {
    let Texture {
        paper: _,
        density,
        density_effector,
        invert,
        emphasize,
        scale,
        rotation,
        brightness,
        contrast,
        mode,
        per_dab,
    } = t;
    io.num("density", density);
    io.effector("densityBy", density_effector);
    io.flag("invert", invert);
    io.flag("emphasize", emphasize);
    io.num("scale", scale);
    io.num("rotation", rotation);
    io.num("brightness", brightness);
    io.num("contrast", contrast);
    io.choice("mode", mode, TextureMode::code, TextureMode::from_code);
    io.flag("perDab", per_dab);
}

fn ink(i: &mut Ink, io: &mut Io) {
    let Ink {
        opacity,
        opacity_effector,
        blend,
        mixing,
        perceptual,
        brightness_correction,
        paint_amount,
        paint_amount_effector,
        paint_density,
        paint_density_effector,
        colour_stretch,
        high_quality_blur,
        fixed_blur,
        blur,
        blur_effector,
    } = i;
    io.num("opacity", opacity);
    io.effector("opacityBy", opacity_effector);
    io.choice("blend", blend, BlendMode::code, BlendMode::from_code);
    // (two numbers, as the files keep it)
    let (mut on, mut how) = mixing.codes();
    io.whole("mixing", &mut on);
    io.whole("mixingKind", &mut how);
    *mixing = ColourMixing::from_codes(on, how);
    io.flag("perceptual", perceptual);
    io.whole("brightnessCorrection", brightness_correction);
    io.num("paintAmount", paint_amount);
    io.effector("paintAmountBy", paint_amount_effector);
    io.num("paintDensity", paint_density);
    io.effector("paintDensityBy", paint_density_effector);
    io.num("stretch", colour_stretch);
    io.flag("fineBlur", high_quality_blur);
    io.flag("fixedBlur", fixed_blur);
    io.length("blur", blur);
    io.effector("blurBy", blur_effector);
}

fn jitter(j: &mut ColourJitter, io: &mut Io) {
    let ColourJitter {
        per_dab,
        hue,
        hue_effector,
        saturation,
        saturation_effector,
        luminosity,
        luminosity_effector,
        sub_colour,
        sub_colour_effector,
        per_stroke,
        stroke_hue,
        stroke_saturation,
        stroke_luminosity,
        stroke_sub_colour,
        target,
    } = j;
    io.flag("perDab", per_dab);
    io.num("hue", hue);
    io.effector("hueBy", hue_effector);
    io.num("saturation", saturation);
    io.effector("saturationBy", saturation_effector);
    io.num("luminosity", luminosity);
    io.effector("luminosityBy", luminosity_effector);
    io.num("sub", sub_colour);
    io.effector("subBy", sub_colour_effector);
    io.flag("perStroke", per_stroke);
    io.num("strokeHue", stroke_hue);
    io.num("strokeSaturation", stroke_saturation);
    io.num("strokeLuminosity", stroke_luminosity);
    io.num("strokeSub", stroke_sub_colour);
    io.choice("target", target, JitterTarget::code, JitterTarget::from_code);
}

fn start_end(s: &mut StartEnd, io: &mut Io) {
    let StartEnd { targets, kind, start, start_length, start_percent, end, end_length, end_percent, by_speed } = s;
    io.put("targets", json!(targets.iter().map(|(id, on, min)| json!([id, on, min])).collect::<Vec<_>>()));
    if let Some(a) = io.found("targets").and_then(Value::as_array) {
        *targets = a
            .iter()
            .take(MOST)
            .filter_map(|t| Some((u32::try_from(t.get(0)?.as_u64()?).ok()?, t.get(1)?.as_bool()?, number(t.get(2)?)?)))
            .collect();
    }
    io.choice("kind", kind, InOutKind::code, InOutKind::from_code);
    io.flag("start", start);
    io.length("startLength", start_length);
    io.num("startPercent", start_percent);
    io.flag("end", end);
    io.length("endLength", end_length);
    io.num("endPercent", end_percent);
    io.flag("bySpeed", by_speed);
}

fn correction(c: &mut Correction, io: &mut Io) {
    let Correction {
        sharp_corners,
        stabilization,
        by_speed,
        mode,
        post,
        post_strength,
        post_by_speed,
        post_by_scale,
        post_bezier,
        taper,
        snap,
        vector_magnet,
        magnet_power,
    } = c;
    io.flag("corners", sharp_corners);
    io.whole("stabilization", stabilization);
    io.flag("bySpeed", by_speed);
    io.choice("mode", mode, StabilizationMode::code, StabilizationMode::from_code);
    io.flag("post", post);
    io.num("postStrength", post_strength);
    io.flag("postBySpeed", post_by_speed);
    io.flag("postByScale", post_by_scale);
    io.flag("postBezier", post_bezier);
    io.num("taper", taper);
    io.flag("snap", snap);
    io.flag("magnet", vector_magnet);
    io.num("magnetPower", magnet_power);
}

fn dual(d: &mut DualBrush, io: &mut Io) {
    let DualBrush {
        on,
        mode,
        apply_rgb,
        size,
        size_effector,
        size_linked,
        anti_aliasing,
        tip: second,
        spray: particles,
        stroke: line,
        texture: paper,
    } = d;
    io.flag("on", on);
    io.choice("mode", mode, DualMode::code, DualMode::from_code);
    io.flag("rgb", apply_rgb);
    io.length("size", size);
    io.effector("sizeBy", size_effector);
    io.flag("sizeLinked", size_linked);
    io.choice("antiAliasing", anti_aliasing, AntiAliasing::code, AntiAliasing::from_code);
    io.part("tip", second, tip);
    io.part("spray", particles, spray);
    io.part("stroke", line, stroke);
    io.part("texture", paper, texture);
}

/// Every setting but the pictures.
fn fields(s: &mut BrushSettings, io: &mut Io) {
    let BrushSettings {
        kind,
        size,
        size_effector,
        size_on_screen,
        at_least_one_pixel,
        ink: paint,
        jitter: colours,
        anti_aliasing,
        quality,
        tip: shape,
        spray: particles,
        stroke: line,
        texture: paper,
        water_edge,
        start_end: ends,
        correction: corrected,
        erase,
        overflow,
        dual: second,
        shown,
    } = s;
    io.choice("kind", kind, ToolKind::code, kind_of);
    io.length("size", size);
    io.effector("sizeBy", size_effector);
    io.flag("onScreen", size_on_screen);
    io.flag("onePixel", at_least_one_pixel);
    io.part("ink", paint, ink);
    io.part("jitter", colours, jitter);
    io.choice("antiAliasing", anti_aliasing, AntiAliasing::code, AntiAliasing::from_code);
    io.choice("quality", quality, Quality::code, Quality::from_code);
    io.part("tip", shape, tip);
    io.part("spray", particles, spray);
    io.part("stroke", line, stroke);
    io.part("texture", paper, texture);
    io.part("edge", water_edge, |w, io| {
        let WaterEdge { on, width, vivid, opacity, darkness, strength, vividness, after_stroke, blur } = w;
        io.flag("on", on);
        io.length("width", width);
        io.flag("vivid", vivid);
        io.num("opacity", opacity);
        io.num("darkness", darkness);
        io.num("strength", strength);
        io.num("vividness", vividness);
        io.flag("after", after_stroke);
        io.length("blur", blur);
    });
    io.part("startEnd", ends, start_end);
    io.part("correction", corrected, correction);
    io.part("erase", erase, |e, io| {
        let EraseSettings { vector_eraser, vector_kind, refer_all_layers, all_layers } = e;
        io.flag("vector", vector_eraser);
        io.whole("kind", vector_kind);
        io.flag("refer", refer_all_layers);
        io.flag("all", all_layers);
    });
    io.part("overflow", overflow, |o, io| {
        let AntiOverflow { on, vector_path, tolerance, scaling_on, scaling, scale_mode } = o;
        io.flag("on", on);
        io.flag("vectorPath", vector_path);
        io.num("tolerance", tolerance);
        io.flag("scalingOn", scaling_on);
        io.length("scaling", scaling);
        io.choice("scaleMode", scale_mode, ScaleMode::code, ScaleMode::from_code);
    });
    io.part("dual", second, dual);
    io.put("shown", json!(shown));
    if let Some(a) = io.found("shown").and_then(Value::as_array) {
        *shown = a.iter().take(MOST).filter_map(|n| u32::try_from(n.as_u64()?).ok()).collect();
    }
}

// ---- writing ----

/// The brushes of a file being written, each once, and the pictures they name; and what else its lines share.
#[derive(Default)]
pub(crate) struct Brushes {
    /// By the place of the settings a line shares (they stay where they are while the file is made).
    by_place: HashMap<*const BrushSettings, usize>,
    by_words: HashMap<String, usize>,
    brushes: Vec<Value>,
    /// Tips (true) and papers, by their numbers here.
    pictures: Vec<(bool, u16)>,
    /// The reference layers' lines the lines are held by.
    pub held: crate::heldfile::HeldTiles,
}

impl Brushes {
    /// The number of the brush a line was drawn with.
    pub fn number(&mut self, s: &BrushSettings) -> usize {
        if let Some(n) = self.by_place.get(&std::ptr::from_ref(s)) {
            return *n;
        }
        // (each line keeps these itself)
        let mut kept = s.clone();
        kept.size = Length::px(10.0);
        kept.ink.opacity = 100.0;
        let mut io = Io { read: None, out: Map::new() };
        fields(&mut kept, &mut io);
        let mut v = Value::Object(io.out);
        let mut pic = |tip: bool, id: u16| {
            let at = self.pictures.iter().position(|p| *p == (tip, id));
            at.unwrap_or_else(|| {
                self.pictures.push((tip, id));
                self.pictures.len() - 1
            })
        };
        let pictures = json!({
            "tip": s.tip.pictures.iter().map(|i| pic(true, *i)).collect::<Vec<_>>(),
            "dualTip": s.dual.tip.pictures.iter().map(|i| pic(true, *i)).collect::<Vec<_>>(),
            "paper": s.texture.paper.map(|i| pic(false, i)),
            "dualPaper": s.dual.texture.paper.map(|i| pic(false, i)),
        });
        if let Some(o) = v.as_object_mut() {
            o.insert("pictures".to_owned(), pictures);
        }
        let n = *self.by_words.entry(v.to_string()).or_insert_with(|| {
            self.brushes.push(v);
            self.brushes.len() - 1
        });
        self.by_place.insert(std::ptr::from_ref(s), n);
        n
    }

    /// The brushes, and what is said of their pictures, whose pixels are the file's parts from number
    /// `first` on.
    pub fn json(&self, first: usize) -> (Value, Value) {
        let pictures = self.pictures.iter().enumerate().map(|(k, (tip, id))| {
            let name = if *tip { materials::tip_name(*id) } else { materials::paper_name(*id) };
            let mut v =
                json!({ "tip": tip, "builtin": (*id < materials::ADDED).then_some(*id), "name": name, "blob": first + k });
            let shape = if *tip {
                // (a tip of paint alone says nothing more, as before there were others)
                materials::tip_image(*id).map(|t| {
                    let mut said = Map::new();
                    if let n @ 2.. = t.all_planes().0 {
                        said.insert("planes".into(), json!(n));
                    }
                    if let Some(wide) = t.fills().width() {
                        said.insert("wide".into(), json!(wide));
                    }
                    Value::Object(said)
                })
            } else {
                materials::paper_image(*id)
                    .map(|p| json!({ "width": p.size().0, "height": p.size().1, "across": p.across() }))
            };
            if let (Some(v), Some(Value::Object(more))) = (v.as_object_mut(), shape) {
                v.extend(more);
            }
            v
        });
        (json!(self.brushes), pictures.collect())
    }

    /// The pictures' pixels, packed, in their order.
    pub fn blobs(&self) -> Vec<Vec<u8>> {
        crate::par::map(&self.pictures, |(tip, id)| {
            let pixels = if *tip {
                materials::tip_image(*id).map(|t| t.all_planes().1)
            } else {
                materials::paper_image(*id).map(|p| p.pixels().to_vec())
            };
            miniz_oxide::deflate::compress_to_vec_zlib(&pixels.unwrap_or_default(), 6)
        })
    }
}

// ---- reading ----

/// The brushes of a file's `head`, in order, its parts being `blobs`. What of one can't be read is a
/// plain round pen's.
pub(crate) fn read(head: &Value, blobs: &[&[u8]]) -> Vec<BrushSettings> {
    let list = |k: &str| head.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let pictures: Vec<Option<(bool, u16)>> = list("brushPictures").iter().map(|p| picture(p, blobs)).collect();
    let named = |v: Option<&Value>, tip: bool| {
        let i = usize::try_from(v?.as_u64()?).ok()?;
        pictures.get(i).copied().flatten().filter(|p| p.0 == tip).map(|p| p.1)
    };
    let brush = |v: &Value| {
        let mut s = BrushSettings::round(10.0);
        fields(&mut s, &mut Io { read: Some(v), out: Map::new() });
        let of = |k: &str| v.get("pictures").and_then(|p| p.get(k));
        let tips = |k: &str| {
            let all = of(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
            all.iter().take(MOST).filter_map(|i| named(Some(i), true)).collect()
        };
        s.tip.pictures = tips("tip");
        s.dual.tip.pictures = tips("dualTip");
        s.texture.paper = named(of("paper"), false);
        s.dual.texture.paper = named(of("dualPaper"), false);
        s
    };
    list("brushes").iter().map(brush).collect()
}

/// A picture as it is numbered now: ours while its name is the same, else its pixels brought in.
fn picture(v: &Value, blobs: &[&[u8]]) -> Option<(bool, u16)> {
    let tip = v.get("tip")?.as_bool()?;
    let name = v.get("name").and_then(Value::as_str).unwrap_or("");
    let ours = v.get("builtin").and_then(Value::as_u64).and_then(|i| u16::try_from(i).ok());
    let same = |i: &u16| {
        *i < materials::ADDED
            && !name.is_empty()
            && name == if tip { materials::tip_name(*i) } else { materials::paper_name(*i) }
    };
    if let Some(i) = ours.filter(same) {
        return Some((tip, i));
    }
    let packed = blobs.get(usize::try_from(v.get("blob")?.as_u64()?).ok()?)?;
    let most = materials::MOST_PAPER_SIDE * materials::MOST_PAPER_SIDE;
    let pixels = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(packed, most).ok()?;
    let whole = |k: &str| v.get(k).and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok());
    let id = if tip {
        let mut p = materials::TipPicture::from_planes(whole("planes").unwrap_or(1), pixels)?;
        if let Some(wide) = v.get("wide").and_then(number) {
            p.fills = materials::Fills::wide(wide);
        }
        materials::add_tip_picture(p, name)
    } else if let (Some(width), Some(height)) = (whole("width"), whole("height")) {
        let across = v.get("across").and_then(number).unwrap_or(width as f32);
        materials::add_paper_picture(materials::PaperPicture { width, height, across, pixels }, name)
    } else {
        materials::add_paper(pixels, name)
    };
    id.map(|i| (tip, i))
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::subtool::ToolKind;
    use craftstudiopaint_engine::tools::ToolSet;

    /// Written, and read back from its own words.
    fn again(s: &BrushSettings) -> BrushSettings {
        let mut kept = Brushes::default();
        kept.number(s);
        let (brushes, pictures) = kept.json(0);
        let words = json!({ "brushes": brushes, "brushPictures": pictures }).to_string();
        let blobs = kept.blobs();
        let blobs: Vec<&[u8]> = blobs.iter().map(Vec::as_slice).collect();
        let mut back = read(&serde_json::from_str(&words).unwrap(), &blobs).remove(0);
        back.size = s.size;
        back.ink.opacity = s.ink.opacity;
        back
    }

    #[test]
    fn every_default_brush_reads_back_the_same() {
        let mut n = 0;
        for t in &ToolSet::defaults().tools {
            for sub in t.groups.iter().flat_map(|g| &g.sub_tools) {
                assert_eq!(again(&sub.initial), sub.initial, "{}", sub.name);
                n += 1;
            }
        }
        assert!(n > 20, "{n}");
    }

    /// Every number, flag and choice in the words of a brush changed one at a time: each is read.
    #[test]
    fn each_setting_is_kept_on_its_own() {
        let mut s = BrushSettings::round(10.0);
        s.kind = ToolKind::Brush;
        // (which kind of mixing says something only while colours mix)
        s.ink.mixing = ColourMixing::Blend;
        let words = |s: &BrushSettings| {
            let mut io = Io { read: None, out: Map::new() };
            fields(&mut s.clone(), &mut io);
            Value::Object(io.out)
        };
        let base = words(&s);
        let mut places = Vec::new();
        fn walk(v: &Value, at: String, out: &mut Vec<String>) {
            match v {
                Value::Object(o) => o.iter().for_each(|(k, v)| walk(v, format!("{at}/{k}"), out)),
                Value::Array(_) => {}
                _ => out.push(at),
            }
        }
        walk(&base, String::new(), &mut places);
        assert!(places.len() > 200, "{}", places.len());
        for p in places {
            let mut v = base.clone();
            let slot = v.pointer_mut(&p).unwrap();
            let tried = match &*slot {
                Value::Bool(b) => vec![json!(!b)],
                _ => vec![json!(1), json!(0), json!(2), json!(12), json!(0.25)],
            };
            let was = slot.clone();
            let mut kept = false;
            for t in tried.into_iter().filter(|t| t.as_f64() != was.as_f64() || t.is_boolean()) {
                *v.pointer_mut(&p).unwrap() = t.clone();
                let mut out = s.clone();
                fields(&mut out, &mut Io { read: Some(&v), out: Map::new() });
                let now = words(&out);
                let now = now.pointer(&p).unwrap();
                kept |= *now == t || (now.is_number() && now.as_f64() == t.as_f64());
            }
            assert!(kept, "{p} isn't read");
        }
    }

    #[test]
    fn a_brushs_own_pictures_go_with_it_and_a_damaged_list_is_a_plain_pen() {
        let pixels: Vec<u8> = (0..materials::TIP_SIZE * materials::TIP_SIZE).map(|i| (i * 7 % 251) as u8).collect();
        let paper: Vec<u8> = (0..64 * 64).map(|i| (i * 13 % 241) as u8).collect();
        let mut s = BrushSettings::round(10.0);
        s.tip.pictures = vec![materials::add_tip(pixels.clone(), "Leaf").unwrap(), 0];
        s.texture.paper = materials::add_paper(paper, "Linen");
        assert!(s.texture.paper.is_some());
        assert_eq!(again(&s), s);
        // a tip of two tones, one of colours and a paper that is no square, less fine than it is drawn
        let mut own = s.clone();
        let two =
            |c: u8| -> Vec<u8> { (0..150 * 150).flat_map(|i| [(i % 251) as u8, c, 40, (i % 256) as u8]).collect() };
        let grey: Vec<u8> = (0..150 * 150).flat_map(|i| [(i % 251) as u8; 4]).collect();
        own.tip.pictures = [grey, two(200)]
            .iter()
            .map(|px| materials::add_tip_picture(materials::TipPicture::from_rgba(150, 150, px), "Own").unwrap())
            .collect();
        // and one three times as wide as it is tall, which a ribbon lays by its own sides
        let strip = materials::TipPicture::from_rgba(90, 30, &[0, 0, 0, 255].repeat(90 * 30));
        own.tip.pictures.push(materials::add_tip_picture(strip, "Strip").unwrap());
        let paper = materials::PaperPicture { width: 6, height: 4, across: 24.0, pixels: (0..24).collect() };
        own.texture.paper = materials::add_paper_picture(paper, "Small");
        assert!(own.texture.paper.is_some());
        assert_eq!(again(&own), own);
        // one brush for lines that differ in size and opacity alone
        let mut kept = Brushes::default();
        let mut large = s.clone();
        large.size = Length::px(90.0);
        large.ink.opacity = 20.0;
        assert_eq!((kept.number(&s), kept.number(&large), kept.number(&BrushSettings::round(5.0))), (0, 0, 1));
        assert_eq!(kept.blobs().len(), 3);
        // pixels gone: the brush without them
        let (brushes, pictures) = kept.json(0);
        let back = read(&json!({ "brushes": brushes, "brushPictures": pictures }), &[]);
        assert_eq!(back[0].tip.pictures, [0]);
        assert_eq!(back[0].texture.paper, None);
        let odd = json!({ "brushes": [3, { "size": [], "tip": { "flow": "x" }, "shown": 1, "pictures": { "tip": [9, -1] } }] });
        let plain = BrushSettings::round(10.0);
        assert_eq!(read(&odd, &[]), [plain.clone(), plain]);
    }
}
