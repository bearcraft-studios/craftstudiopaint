//! Animation: a work's timelines, each a run of frames at a frame rate with a playback range, and
//! its animation folders, whose layers are cels shown one at a time, frame by frame, as each
//! folder's track says.
//!
//! A track keeps its cels by name (a name no layer has yet may be set to a frame, and renaming a
//! cel renames it on every track). A frame shows the cel set at the last key at or before it; a
//! key may set no cel (nothing shows from there). Frames count from 0 here; the interface shows
//! them from 1.

use crate::colour::Rgba;
use crate::document::{Document, Layer, LayerId};

/// The file's unit of time: ticks of a sixtieth of a second.
pub const TICKS_PER_SECOND: f64 = 60.0;

/// The frame rates a timeline may take (frames a second; GUESS: whole numbers from 1 to 120, the
/// lists offering 8, 10, 12, 15, 24, 30 and 60, measured).
pub const MIN_FPS: u32 = 1;
pub const MAX_FPS: u32 = 120;
pub const FPS_LIST: [u32; 7] = [8, 10, 12, 15, 24, 30, 60];

/// The most frames a timeline may hold (GUESS: the grade we match has no measured limit; ours).
pub const MAX_FRAMES: u32 = 100_000;

/// A new timeline's settings (measured in New and New timeline: 30 fps, 120 frames, divided every
/// 6 frames, scene and shot 1).
pub const DEFAULT_FPS: u32 = 30;
pub const DEFAULT_FRAMES: u32 = 120;
pub const DEFAULT_DIVISION: u32 = 6;

/// The name of the cel a new animation work starts with, and of its folder (measured).
pub const FIRST_CEL: &str = "1";
pub const FOLDER_NAME: &str = "Animation folder";

/// A key on a track: from `frame` on, the cel named `cel` shows (none: nothing).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CelKey {
    pub frame: u32,
    pub cel: Option<String>,
}

/// An animation folder's track on a timeline: its keys, in frame order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CelTrack {
    pub folder: LayerId,
    pub keys: Vec<CelKey>,
}

impl CelTrack {
    pub fn new(folder: LayerId) -> CelTrack {
        CelTrack { folder, keys: Vec::new() }
    }

    /// The cel shown at `frame` (none: nothing). Before the first key nothing shows (GUESS: the
    /// track's frames before it are drawn empty).
    pub fn cel_at(&self, frame: u32) -> Option<&str> {
        self.keys.iter().rev().find(|k| k.frame <= frame).and_then(|k| k.cel.as_deref())
    }

    /// The key set exactly at `frame`.
    pub fn key_at(&self, frame: u32) -> Option<&CelKey> {
        self.keys.iter().find(|k| k.frame == frame)
    }

    /// Sets `cel` from `frame` on (replacing a key there).
    pub fn set(&mut self, frame: u32, cel: Option<String>) {
        match self.keys.binary_search_by_key(&frame, |k| k.frame) {
            Ok(i) => {
                if let Some(k) = self.keys.get_mut(i) {
                    k.cel = cel;
                }
            }
            Err(i) => self.keys.insert(i, CelKey { frame, cel }),
        }
    }

    /// Takes the key at `frame` away; whether there was one.
    pub fn remove(&mut self, frame: u32) -> bool {
        let before = self.keys.len();
        self.keys.retain(|k| k.frame != frame);
        self.keys.len() != before
    }

    /// Every key naming `from` names `to` instead.
    pub fn rename(&mut self, from: &str, to: &str) {
        for k in &mut self.keys {
            if k.cel.as_deref() == Some(from) {
                k.cel = Some(to.to_owned());
            }
        }
    }
}

/// How a key's value moves on to the next key's (measured names: hold, linear, smooth; the smooth
/// one the format's own default, a curve flat at both keys).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interp {
    Hold,
    Linear,
    Smooth,
}

impl Interp {
    /// The format's name for it.
    pub fn code(self) -> &'static str {
        match self {
            Interp::Hold => "Constant",
            Interp::Linear => "Linear",
            Interp::Smooth => "Default",
        }
    }

    pub fn of_code(s: &str) -> Interp {
        match s {
            "Constant" => Interp::Hold,
            "Linear" => Interp::Linear,
            _ => Interp::Smooth,
        }
    }
}

/// A keyframe: a value from `frame` on, moving on to the next key's as `interp` says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumKey {
    pub frame: u32,
    pub value: f32,
    pub interp: Interp,
}

/// A layer whose keyframes are on (Edit track › Enable keyframes on this layer): its opacity's keys
/// (0..1), in frame order.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerKeys {
    pub layer: LayerId,
    pub opacity: Vec<NumKey>,
}

impl LayerKeys {
    /// The opacity at `frame`: the first key's before it, the last's after, between two by the
    /// first's way of moving on (none without keys).
    pub fn opacity_at(&self, frame: u32) -> Option<f32> {
        value_at(&self.opacity, frame)
    }

    /// Sets the opacity's key at `frame` (a new one moves on smoothly).
    pub fn set_opacity(&mut self, frame: u32, value: f32) {
        let value = value.clamp(0.0, 1.0);
        match self.opacity.binary_search_by_key(&frame, |k| k.frame) {
            Ok(i) => {
                if let Some(k) = self.opacity.get_mut(i) {
                    k.value = value;
                }
            }
            Err(i) => self.opacity.insert(i, NumKey { frame, value, interp: Interp::Smooth }),
        }
    }
}

/// The value of `keys` at `frame` (see [`LayerKeys::opacity_at`]).
pub fn value_at(keys: &[NumKey], frame: u32) -> Option<f32> {
    let first = keys.first()?;
    if frame <= first.frame {
        return Some(first.value);
    }
    let i = keys.iter().rposition(|k| k.frame <= frame)?;
    let a = keys.get(i)?;
    let Some(b) = keys.get(i + 1) else { return Some(a.value) };
    let t = (frame - a.frame) as f32 / (b.frame - a.frame).max(1) as f32;
    let k = match a.interp {
        Interp::Hold => 0.0,
        Interp::Linear => t,
        // a cubic curve flat at both ends (measured: 20 % to 100 % over ten frames read 28 % two
        // frames in and 92 % eight in)
        Interp::Smooth => t * t * (3.0 - 2.0 * t),
    };
    Some(a.value + (b.value - a.value) * k)
}

/// A timeline: its frames, the playback range, the frame shown and its tracks.
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub name: String,
    /// Frames a second.
    pub fps: u32,
    /// The playback range: its first frame and the frame after its last.
    pub start: u32,
    pub end: u32,
    /// The frame shown.
    pub current: u32,
    /// The furthest end the range has had (a new track's clip covers up to it).
    pub biggest_end: u32,
    /// The ruler's heavier line every this many frames (Division line).
    pub division: u32,
    pub scene: u32,
    pub shot: u32,
    pub tracks: Vec<CelTrack>,
    /// The layers whose keyframes are on, with their keys.
    pub keyed: Vec<LayerKeys>,
    /// The file's id of the timeline.
    pub uuid: [u8; 16],
}

impl Timeline {
    /// A timeline `frames` long at `fps`, from frame 0, showing its first frame.
    pub fn new(name: &str, fps: u32, frames: u32) -> Timeline {
        let frames = frames.clamp(1, MAX_FRAMES);
        Timeline {
            name: name.to_owned(),
            fps: fps.clamp(MIN_FPS, MAX_FPS),
            start: 0,
            end: frames,
            current: 0,
            biggest_end: frames,
            division: DEFAULT_DIVISION,
            scene: 1,
            shot: 1,
            tracks: Vec::new(),
            keyed: Vec::new(),
            uuid: [0; 16],
        }
    }

    /// How many frames the playback range holds.
    pub fn frames(&self) -> u32 {
        self.end.saturating_sub(self.start)
    }

    /// Layer `id`'s keyframes on this timeline (none: off).
    pub fn keys(&self, id: LayerId) -> Option<&LayerKeys> {
        self.keyed.iter().find(|k| k.layer == id)
    }

    pub fn keys_mut(&mut self, id: LayerId) -> Option<&mut LayerKeys> {
        self.keyed.iter_mut().find(|k| k.layer == id)
    }

    pub fn track(&self, folder: LayerId) -> Option<&CelTrack> {
        self.tracks.iter().find(|t| t.folder == folder)
    }

    /// Folder `folder`'s track, made when it has none.
    pub fn track_mut(&mut self, folder: LayerId) -> Option<&mut CelTrack> {
        if !self.tracks.iter().any(|t| t.folder == folder) {
            self.tracks.push(CelTrack::new(folder));
        }
        self.tracks.iter_mut().find(|t| t.folder == folder)
    }

    /// The frame shown kept on the timeline (it may stand past the playback range).
    pub fn clamp_current(&mut self) {
        self.current = self.current.min(MAX_FRAMES - 1);
    }

    /// The frame after `frame` in the playback range (the first again past its last, when `wrap`);
    /// none past the last without `wrap`.
    pub fn next_frame(&self, frame: u32, wrap: bool) -> Option<u32> {
        let last = self.end.saturating_sub(1).max(self.start);
        if frame < last {
            Some(frame + 1)
        } else if wrap {
            Some(self.start)
        } else {
            None
        }
    }

    /// The time of `frame` in ticks.
    pub fn ticks(&self, frame: u32) -> f64 {
        f64::from(frame) * TICKS_PER_SECOND / f64::from(self.fps.max(1))
    }

    /// The frame rate changed to `fps`; with `keep_time` the frames are stretched so each key keeps
    /// its time (measured in the reference's dialog: Change total number of frames).
    pub fn set_fps(&mut self, fps: u32, keep_time: bool) {
        let fps = fps.clamp(MIN_FPS, MAX_FPS);
        if keep_time && fps != self.fps {
            let k = f64::from(fps) / f64::from(self.fps.max(1));
            let scale = |f: u32| ((f64::from(f) * k).round() as u32).min(MAX_FRAMES);
            self.start = scale(self.start);
            self.end = scale(self.end).max(self.start + 1);
            self.biggest_end = scale(self.biggest_end).max(self.end);
            self.current = scale(self.current);
            for k in &mut self.keyed {
                for key in &mut k.opacity {
                    key.frame = scale(key.frame);
                }
                k.opacity.dedup_by_key(|key| key.frame);
            }
            for t in &mut self.tracks {
                let mut keys: Vec<CelKey> = Vec::new();
                for key in &t.keys {
                    let frame = scale(key.frame);
                    if let Some(last) = keys.last_mut()
                        && last.frame == frame
                    {
                        last.cel = key.cel.clone();
                    } else {
                        keys.push(CelKey { frame, cel: key.cel.clone() });
                    }
                }
                t.keys = keys;
            }
        }
        self.fps = fps;
        self.clamp_current();
    }

    /// Frames inserted before `at` (keys from there move later), or taken away from `at` on
    /// (keys inside go, later ones move earlier).
    pub fn insert_frames(&mut self, at: u32, count: u32) {
        let count = count.min(MAX_FRAMES.saturating_sub(self.end));
        for k in &mut self.keyed {
            for key in &mut k.opacity {
                if key.frame >= at {
                    key.frame += count;
                }
            }
        }
        for t in &mut self.tracks {
            for k in &mut t.keys {
                if k.frame >= at {
                    k.frame += count;
                }
            }
        }
        if self.end > at {
            self.end += count;
        }
        self.biggest_end = self.biggest_end.max(self.end);
    }

    pub fn delete_frames(&mut self, at: u32, count: u32) {
        let gone = at..at.saturating_add(count);
        for k in &mut self.keyed {
            k.opacity.retain(|key| !gone.contains(&key.frame));
            for key in &mut k.opacity {
                if key.frame >= gone.end {
                    key.frame -= count;
                }
            }
        }
        for t in &mut self.tracks {
            // the cel showing at the first frame after the cut carries on from `at`
            let carried = t.cel_at(gone.end).map(str::to_owned);
            let had_key_after = t.key_at(gone.end).is_some();
            t.keys.retain(|k| !gone.contains(&k.frame));
            for k in &mut t.keys {
                if k.frame >= gone.end {
                    k.frame -= count;
                }
            }
            if !had_key_after && carried.is_some() && t.cel_at(at).map(str::to_owned) != carried {
                t.set(at, carried);
            }
        }
        if self.end > at {
            self.end = self.end.saturating_sub(count.min(self.end - at)).max(self.start + 1);
        }
        self.clamp_current();
    }
}

/// How the onion skin colours the cels round the one shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnionColour {
    /// Each in one colour (the cels before in one, after in another), by its brightness.
    Monochrome,
    /// In their own colours.
    Colour,
}

/// The onion skin's settings (measured in its dialog: 1 cel each way, monochrome, blue before and
/// green after, the opacity from 50 % falling by 10 % a cel).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnionSkin {
    pub on: bool,
    pub before: u32,
    pub after: u32,
    pub mode: OnionColour,
    pub before_colour: Rgba,
    pub after_colour: Rgba,
    pub use_opacity: bool,
    /// Percent.
    pub start: u32,
    pub step: u32,
}

impl Default for OnionSkin {
    fn default() -> Self {
        OnionSkin {
            on: false,
            before: 1,
            after: 1,
            mode: OnionColour::Monochrome,
            before_colour: Rgba::new(0.0, 0.0, 1.0, 1.0),
            after_colour: Rgba::new(0.0, 1.0, 0.0, 1.0),
            use_opacity: true,
            start: 50,
            step: 10,
        }
    }
}

impl OnionSkin {
    /// The opacity of the skin `k` cels away (1 = the next), 0..1.
    pub fn opacity(&self, k: u32) -> f32 {
        if !self.use_opacity {
            return 1.0;
        }
        let pct = i64::from(self.start) - i64::from(self.step) * i64::from(k.saturating_sub(1));
        (pct.clamp(0, 100) as f32) / 100.0
    }
}

/// How a cel shows as an onion skin: in one colour (none: its own) at an opacity; `order` how many
/// cels away it is (the farther go on first).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub tint: Option<[f32; 3]>,
    pub opacity: f32,
    pub order: u32,
}

/// A work's animation: its timelines, the one shown, and the settings shared by them.
#[derive(Clone, Debug, PartialEq)]
pub struct Animation {
    pub timelines: Vec<Timeline>,
    pub current: usize,
    /// Animation › Timeline › Enable timeline: off, every cel shows as a plain layer would.
    pub enabled: bool,
    pub onion: OnionSkin,
    /// Animation › Show animation cels › Show edited cel only.
    pub edited_only: bool,
    /// The output frame (the part exported; the canvas round it is blank space), canvas pixels.
    pub frame: Option<crate::geom::IRect>,
    /// The light table: shown or not, the cel locked as the one edited, the layers registered to
    /// each cel and to the whole canvas, and their opacity (measured in the Animation cels palette:
    /// 50).
    pub light: LightTable,
}

/// The light table's settings and registered layers.
#[derive(Clone, Debug, PartialEq)]
pub struct LightTable {
    pub on: bool,
    pub locked: Option<LayerId>,
    pub cels: Vec<(LayerId, Vec<LayerId>)>,
    pub canvas: Vec<LayerId>,
    pub opacity: f32,
}

impl Default for LightTable {
    fn default() -> Self {
        LightTable { on: false, locked: None, cels: Vec::new(), canvas: Vec::new(), opacity: 0.5 }
    }
}

impl LightTable {
    /// The layers registered for cel `cel`: its own, then the canvas's.
    pub fn of(&self, cel: LayerId) -> Vec<LayerId> {
        let own = self.cels.iter().find(|(c, _)| *c == cel).map(|(_, l)| l.clone()).unwrap_or_default();
        own.into_iter().chain(self.canvas.iter().copied()).collect()
    }

    /// Registers `layer` on cel `cel`'s light table (none: the canvas's).
    pub fn register(&mut self, cel: Option<LayerId>, layer: LayerId) -> bool {
        let list = match cel {
            Some(c) => match self.cels.iter().position(|(x, _)| *x == c) {
                Some(i) => match self.cels.get_mut(i) {
                    Some((_, l)) => l,
                    None => return false,
                },
                None => {
                    self.cels.push((c, Vec::new()));
                    match self.cels.last_mut() {
                        Some((_, l)) => l,
                        None => return false,
                    }
                }
            },
            None => &mut self.canvas,
        };
        if list.contains(&layer) {
            return false;
        }
        list.push(layer);
        true
    }
}

impl Animation {
    /// An animation of one timeline.
    pub fn with(timeline: Timeline) -> Animation {
        Animation {
            timelines: vec![timeline],
            current: 0,
            enabled: true,
            onion: OnionSkin::default(),
            edited_only: false,
            frame: None,
            light: LightTable::default(),
        }
    }

    pub fn timeline(&self) -> Option<&Timeline> {
        self.timelines.get(self.current)
    }

    pub fn timeline_mut(&mut self) -> Option<&mut Timeline> {
        self.timelines.get_mut(self.current)
    }

    /// Whether the timeline decides what shows (there is one, and it is enabled).
    pub fn active(&self) -> bool {
        self.enabled && self.timeline().is_some()
    }
}

/// The name of the next cel after `after` (measured from the official help: after 1 comes 2, a cel
/// between 1 and 2 is 1a; after A comes B), not taken by any of `taken`.
pub fn next_cel_name(after: Option<&str>, taken: &[&str]) -> String {
    let free = |n: &str| !taken.contains(&n);
    let Some(base) = after.filter(|b| !b.is_empty()) else {
        // the first: one more than the highest number there, else 1
        let top = taken.iter().filter_map(|n| n.parse::<u64>().ok()).max().unwrap_or(0);
        return (top + 1).to_string();
    };
    let stepped = step_name(base);
    if let Some(s) = stepped.as_deref()
        && free(s)
    {
        return s.to_owned();
    }
    // between two: the base with a letter after it
    for c in 'a'..='z' {
        let n = format!("{base}{c}");
        if free(&n) {
            return n;
        }
    }
    let mut k = 2;
    loop {
        let n = format!("{base} {k}");
        if free(&n) {
            return n;
        }
        k += 1;
    }
}

/// `name` stepped on by one: its number, else its last letter.
fn step_name(name: &str) -> Option<String> {
    if let Ok(n) = name.parse::<u64>() {
        return Some((n + 1).to_string());
    }
    let digits = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if digits.len() < name.len() {
        let n: u64 = name.get(digits.len()..)?.parse().ok()?;
        return Some(format!("{digits}{}", n + 1));
    }
    let last = name.chars().last()?;
    let next = match last {
        'a'..='y' | 'A'..='Y' => char::from(last as u8 + 1),
        _ => return None,
    };
    Some(format!("{}{next}", name.get(..name.len() - last.len_utf8())?))
}

impl Document {
    /// Whether this is an animation work (it has a timeline).
    pub fn animated(&self) -> bool {
        self.animation.as_ref().is_some_and(|a| a.timeline().is_some())
    }

    /// The cel folder `folder` shows at the frame shown (by name), when the timeline decides.
    pub fn shown_cel(&self, folder: LayerId) -> Option<&str> {
        let a = self.animation.as_ref().filter(|a| a.active())?;
        let t = a.timeline()?;
        t.track(folder)?.cel_at(t.current)
    }

    /// Which of each animation folder's cels show at the frame shown: every other one is marked
    /// hidden by the timeline (none is when there is no timeline or it is off). Call after anything
    /// that changes the frame, a track or the cels.
    pub fn show_frame(&mut self) {
        let shown: Vec<(LayerId, Option<String>)> = {
            let mut out = Vec::new();
            fn go(list: &[Layer], out: &mut Vec<LayerId>) {
                for l in list {
                    if l.anim_folder {
                        out.push(l.id);
                    }
                    go(&l.children, out);
                }
            }
            let mut folders = Vec::new();
            go(&self.layers, &mut folders);
            let active = self.animation.as_ref().is_some_and(Animation::active);
            for f in folders {
                if active {
                    out.push((f, self.shown_cel(f).map(str::to_owned)));
                } else {
                    out.push((f, None));
                }
            }
            out
        };
        let active = self.animation.as_ref().is_some_and(Animation::active);
        // the keyed layers' opacity at the frame shown
        let keyed: Vec<(LayerId, f32)> = self
            .animation
            .as_ref()
            .filter(|a| a.active())
            .and_then(Animation::timeline)
            .map(|t| t.keyed.iter().filter_map(|k| Some((k.layer, k.opacity_at(t.current)?))).collect())
            .unwrap_or_default();
        for (id, v) in keyed {
            if let Some(l) = self.layer_mut(id) {
                l.opacity = v;
            }
        }
        fn clear(list: &mut [Layer]) {
            for l in list {
                l.cel_hidden = false;
                clear(&mut l.children);
            }
        }
        clear(&mut self.layers);
        if !active {
            return;
        }
        for (folder, cel) in shown {
            if let Some(f) = self.layer_mut(folder) {
                // the first cel of that name shows (names are kept apart; GUESS for twins)
                let pick = cel.as_deref().and_then(|c| f.children.iter().rposition(|l| l.name == c));
                for (i, l) in f.children.iter_mut().enumerate() {
                    l.cel_hidden = Some(i) != pick;
                }
            }
        }
    }

    /// The onion skins round the cel shown in the animation folder holding `chosen` (measured: with
    /// one cel each way, the cel set at the key before in blue and the one at the key after in green,
    /// each at half opacity, under the cel shown): marked on those cels for the screen's picture;
    /// whether any is. [`Document::clear_skins`] takes them away again (exports and merges never see
    /// them).
    pub fn lay_skins(&mut self, chosen: LayerId) -> bool {
        // Show edited cel only: the cel being edited shows in its folder in place of the frame's
        // (GUESS from its name)
        let edited = self.animation.as_ref().is_some_and(|a| a.active() && a.edited_only);
        let mut any = false;
        if edited
            && let Some(cel) = self.cel_of(chosen)
            && let Some(folder) = self.place(cel).and_then(|p| p.parent)
            && let Some(f) = self.layer_mut(folder)
        {
            for l in &mut f.children {
                l.cel_hidden = l.id != cel;
            }
            any = true;
        }
        any | self.lay_onion(chosen) | self.lay_light(chosen)
    }

    /// The light table's layers registered for the cel edited (the locked one, else the chosen
    /// one's cel) shown in their own colours at the table's opacity, under the cels shown.
    fn lay_light(&mut self, chosen: LayerId) -> bool {
        let Some(a) = self.animation.as_ref().filter(|a| a.active() && a.light.on) else { return false };
        let target = a.light.locked.or_else(|| self.cel_of(chosen)).unwrap_or(chosen);
        let registered = a.light.of(target);
        let opacity = a.light.opacity;
        let mut any = false;
        for id in registered {
            if id == target {
                continue;
            }
            if let Some(l) = self.layer_mut(id)
                && l.cel_hidden
            {
                l.skin = Some(Skin { tint: None, opacity, order: 1000 });
                any = true;
            }
        }
        any
    }

    fn lay_onion(&mut self, chosen: LayerId) -> bool {
        let Some(a) = self.animation.as_ref().filter(|a| a.active() && a.onion.on) else { return false };
        let Some(t) = a.timeline() else { return false };
        let Some(folder) = self.anim_folder_of(chosen) else { return false };
        let Some(track) = t.track(folder) else { return false };
        let o = a.onion;
        // the key showing now, then the keys with a cel before and after it
        let here = track.keys.iter().rposition(|k| k.frame <= t.current);
        let shown = here.and_then(|i| track.keys.get(i)).and_then(|k| k.cel.clone());
        let mut skins: Vec<(String, Skin)> = Vec::new();
        let tint = |c: crate::colour::Rgba| (o.mode == OnionColour::Monochrome).then_some([c.r, c.g, c.b]);
        let before: &[CelKey] = here.and_then(|i| track.keys.get(..i)).unwrap_or(&[]);
        for (k, key) in before.iter().rev().filter(|k| k.cel.is_some()).take(o.before as usize).enumerate() {
            let order = k as u32 + 1;
            if let Some(c) = &key.cel {
                skins.push((c.clone(), Skin { tint: tint(o.before_colour), opacity: o.opacity(order), order }));
            }
        }
        let after: &[CelKey] = match here {
            Some(i) => track.keys.get(i + 1..).unwrap_or(&[]),
            None => &track.keys,
        };
        for (k, key) in after.iter().filter(|k| k.cel.is_some()).take(o.after as usize).enumerate() {
            let order = k as u32 + 1;
            if let Some(c) = &key.cel {
                skins.push((c.clone(), Skin { tint: tint(o.after_colour), opacity: o.opacity(order), order }));
            }
        }
        let Some(f) = self.layer_mut(folder) else { return false };
        let mut any = false;
        for l in &mut f.children {
            // the cel shown itself is no skin (GUESS: a cel set again later shows once)
            if shown.as_deref() == Some(l.name.as_str()) {
                continue;
            }
            if let Some((_, s)) = skins.iter().find(|(n, s)| *n == l.name && s.opacity > 0.0) {
                l.skin = Some(*s);
                any = true;
            }
        }
        any
    }

    /// Every onion skin taken away, the frame's cels shown again (see [`Document::lay_skins`]).
    pub fn clear_skins(&mut self) {
        fn go(list: &mut [Layer]) {
            for l in list {
                l.skin = None;
                go(&mut l.children);
            }
        }
        go(&mut self.layers);
        self.show_frame();
    }

    /// The animation folder holding layer `id` (the folder itself when it is one).
    pub fn anim_folder_of(&self, id: LayerId) -> Option<LayerId> {
        let mut at = Some(id);
        let mut depth = 0;
        while let Some(i) = at {
            if self.layer(i).is_some_and(|l| l.anim_folder) {
                return Some(i);
            }
            at = self.place(i).and_then(|p| p.parent);
            depth += 1;
            if depth > crate::document::MAX_DEPTH {
                break;
            }
        }
        None
    }

    /// The cel (a layer right inside an animation folder) holding layer `id`, or `id` itself.
    pub fn cel_of(&self, id: LayerId) -> Option<LayerId> {
        let mut at = id;
        for _ in 0..=crate::document::MAX_DEPTH {
            let p = self.place(at)?.parent?;
            if self.layer(p).is_some_and(|l| l.anim_folder) {
                return Some(at);
            }
            at = p;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::LayerKind;

    #[test]
    fn a_track_shows_the_last_cel_set_at_or_before_a_frame_and_nothing_before_its_first_key() {
        let mut t = CelTrack::new(5);
        t.set(2, Some("1".into()));
        t.set(4, Some("2".into()));
        t.set(7, None);
        let at: Vec<Option<&str>> = (0..9).map(|f| t.cel_at(f)).collect();
        assert_eq!(
            at,
            vec![None, None, Some("1"), Some("1"), Some("2"), Some("2"), Some("2"), None, None],
            "keys at 2, 4 and an empty one at 7"
        );
        t.set(4, Some("3".into()));
        assert_eq!(t.keys.len(), 3, "a key set again at its frame is replaced, not added");
        assert!(t.remove(4) && !t.remove(4));
        assert_eq!(t.cel_at(5), Some("1"));
    }

    #[test]
    fn new_cel_names_step_on_and_take_a_letter_between_two() {
        assert_eq!(next_cel_name(None, &[]), "1");
        assert_eq!(next_cel_name(None, &["1", "2", "7"]), "8");
        assert_eq!(next_cel_name(Some("1"), &["1"]), "2");
        assert_eq!(next_cel_name(Some("1"), &["1", "2"]), "1a", "between 1 and 2 (measured: 1a)");
        assert_eq!(next_cel_name(Some("1"), &["1", "2", "1a"]), "1b");
        assert_eq!(next_cel_name(Some("A"), &["A"]), "B", "after A comes B (measured)");
        assert_eq!(next_cel_name(Some("B"), &["A", "B", "C"]), "Ba", "between B and C (measured: Ba)");
        assert_eq!(next_cel_name(Some("cel 9"), &["cel 9"]), "cel 10");
    }

    #[test]
    fn the_frame_shown_picks_each_folders_cel_and_hides_the_others() {
        let mut d = Document::new(64, 64, 72);
        let folder = d.add_above(None, LayerKind::Folder);
        let mut ids = Vec::new();
        for name in ["1", "2", "3"] {
            let id = d.add_above(Some(folder), LayerKind::Raster);
            d.layer_mut(id).unwrap().name = name.into();
            ids.push(id);
        }
        // (the layers were added above the folder: move them in)
        for id in &ids {
            assert!(d.move_to(*id, folder, crate::document::Drop::Into));
        }
        d.layer_mut(folder).unwrap().anim_folder = true;
        let mut tl = Timeline::new("Timeline 1", 24, 12);
        let tr = tl.track_mut(folder).unwrap();
        tr.set(0, Some("1".into()));
        tr.set(3, Some("3".into()));
        tr.set(6, None);
        d.animation = Some(Animation::with(tl));
        let hidden =
            |d: &Document| -> Vec<bool> { ids.iter().map(|id| d.layer(*id).is_some_and(|l| l.cel_hidden)).collect() };
        d.show_frame();
        assert_eq!(hidden(&d), [false, true, true], "frame 0 shows cel 1");
        d.animation.as_mut().and_then(Animation::timeline_mut).unwrap().current = 4;
        d.show_frame();
        assert_eq!(hidden(&d), [true, true, false], "frame 4 shows cel 3");
        d.animation.as_mut().and_then(Animation::timeline_mut).unwrap().current = 6;
        d.show_frame();
        assert_eq!(hidden(&d), [true, true, true], "an empty key shows nothing");
        d.animation.as_mut().unwrap().enabled = false;
        d.show_frame();
        assert_eq!(hidden(&d), [false, false, false], "with the timeline off every cel shows (official help)");
        assert_eq!(d.cel_of(ids[1]), Some(ids[1]));
        assert_eq!(d.anim_folder_of(ids[2]), Some(folder));
        assert_eq!(d.cel_of(folder), None);
    }

    #[test]
    fn a_new_frame_rate_keeps_the_frames_or_stretches_them_to_keep_their_time() {
        let mut t = Timeline::new("T", 8, 24);
        t.track_mut(1).unwrap().set(4, Some("1".into()));
        t.track_mut(1).unwrap().set(5, Some("2".into()));
        let mut kept = t.clone();
        kept.set_fps(24, false);
        assert_eq!((kept.fps, kept.end, kept.tracks[0].keys[0].frame), (24, 24, 4));
        t.set_fps(24, true);
        // measured in the help: 8 to 24 fps triples the frames
        assert_eq!((t.fps, t.end), (24, 72));
        assert_eq!(t.tracks[0].keys.iter().map(|k| k.frame).collect::<Vec<_>>(), [12, 15]);
        assert!((t.ticks(12) - 30.0).abs() < 1e-9, "frame 12 at 24 fps is half a second: 30 ticks");
    }

    #[test]
    fn frames_go_in_and_out_moving_the_keys_after_them() {
        let mut t = Timeline::new("T", 24, 10);
        let tr = t.track_mut(1).unwrap();
        tr.set(0, Some("1".into()));
        tr.set(4, Some("2".into()));
        tr.set(6, Some("3".into()));
        t.insert_frames(3, 2);
        assert_eq!(t.tracks[0].keys.iter().map(|k| k.frame).collect::<Vec<_>>(), [0, 6, 8]);
        assert_eq!(t.end, 12);
        t.delete_frames(5, 2);
        // frames 5 and 6 go: the key at 6 (cel 2) goes, cel 2 carrying on from 5; 8 moves to 6
        let keys: Vec<(u32, Option<&str>)> = t.tracks[0].keys.iter().map(|k| (k.frame, k.cel.as_deref())).collect();
        assert_eq!(keys, [(0, Some("1")), (5, Some("2")), (6, Some("3"))]);
        assert_eq!(t.end, 10);
    }

    #[test]
    fn onion_skins_mark_the_cels_set_before_and_after_and_are_taken_away_again() {
        let mut d = Document::new(64, 64, 72);
        let folder = d.add_above(None, LayerKind::Folder);
        let mut ids = Vec::new();
        for name in ["1", "2", "3", "4"] {
            let id = d.add_above(Some(folder), LayerKind::Raster);
            d.layer_mut(id).unwrap().name = name.into();
            assert!(d.move_to(id, folder, crate::document::Drop::Into));
            ids.push(id);
        }
        d.layer_mut(folder).unwrap().anim_folder = true;
        let mut tl = Timeline::new("T", 24, 12);
        let tr = tl.track_mut(folder).unwrap();
        for (f, c) in [(0, "1"), (2, "2"), (4, "3"), (6, "4")] {
            tr.set(f, Some(c.into()));
        }
        tl.current = 5;
        let mut a = Animation::with(tl);
        a.onion.before = 2;
        d.animation = Some(a);
        d.show_frame();
        assert!(!d.lay_skins(ids[2]), "off as shipped");
        d.animation.as_mut().unwrap().onion.on = true;
        assert!(d.lay_skins(ids[2]));
        let skin = |d: &Document, i: usize| d.layer(ids[i]).unwrap().skin;
        // frame 5 shows cel 3: cels 2 and 1 before it (2 then 1), cel 4 after
        assert_eq!(skin(&d, 1).map(|s| (s.order, s.opacity)), Some((1, 0.5)));
        assert_eq!(skin(&d, 0).map(|s| (s.order, s.opacity)), Some((2, 0.4)));
        assert_eq!(skin(&d, 3).map(|s| (s.order, s.tint)), Some((1, Some([0.0, 1.0, 0.0]))));
        assert_eq!(skin(&d, 1).unwrap().tint, Some([0.0, 0.0, 1.0]), "the cels before in blue (measured)");
        assert!(skin(&d, 2).is_none(), "the cel shown is no skin");
        d.clear_skins();
        assert!((0..4).all(|i| skin(&d, i).is_none()));
    }

    #[test]
    fn onion_skins_show_on_the_screens_picture_under_the_cel_shown_at_their_opacity() {
        use crate::compose::Composite;
        let mut d = Document::new(16, 16, 72);
        let folder = d.add_above(None, LayerKind::Folder);
        let mut ids = Vec::new();
        for name in ["1", "2"] {
            let id = d.add_above(Some(folder), LayerKind::Raster);
            d.layer_mut(id).unwrap().name = name.into();
            assert!(d.move_to(id, folder, crate::document::Drop::Into));
            ids.push(id);
        }
        d.layer_mut(folder).unwrap().anim_folder = true;
        // cel 1 black at (2, 2) and (5, 5); cel 2 black at (5, 5)
        for (i, x) in [(0, 2), (0, 5), (1, 5)] {
            d.layer_mut(ids[i]).unwrap().pixels.set_pixel(x, x, [0, 0, 0, 255]);
        }
        let mut tl = Timeline::new("T", 24, 4);
        tl.track_mut(folder).unwrap().set(0, Some("1".into()));
        tl.track_mut(folder).unwrap().set(1, Some("2".into()));
        tl.current = 1;
        let mut a = Animation::with(tl);
        a.onion.on = true;
        d.animation = Some(a);
        d.show_frame();
        assert!(d.lay_skins(ids[1]));
        let mut c = Composite::new(16, 16);
        c.update(&d);
        // the skin: blue at half over the white paper (measured #8D8DFF over white for a pencil's 90 %)
        let p = c.picture().pixel(2, 2);
        assert!((127..=128).contains(&p[0]) && p[0] == p[1] && p[2] == 255, "{p:?}");
        assert_eq!(c.picture().pixel(5, 5), [0, 0, 0, 255], "under the cel shown");
        d.clear_skins();
        c.update(&d);
        assert_eq!(c.picture().pixel(2, 2), [255, 255, 255, 255], "gone again with the skins");
    }

    #[test]
    fn keyed_opacity_holds_moves_straight_or_eases_between_keys() {
        let mut k = LayerKeys { layer: 1, opacity: Vec::new() };
        assert_eq!(k.opacity_at(3), None);
        k.set_opacity(2, 0.4);
        k.set_opacity(10, 1.0);
        assert_eq!(k.opacity_at(0), Some(0.4), "before the first key: its value");
        assert_eq!(k.opacity_at(20), Some(1.0), "after the last: its value");
        // smooth (the default): half way is half way, a quarter in eases (0.15625 of the way)
        assert!((k.opacity_at(6).unwrap() - 0.7).abs() < 1e-6);
        assert!((k.opacity_at(4).unwrap() - (0.4 + 0.6 * 0.15625)).abs() < 1e-6);
        k.opacity[0].interp = Interp::Linear;
        assert!((k.opacity_at(4).unwrap() - 0.55).abs() < 1e-6);
        k.opacity[0].interp = Interp::Hold;
        assert_eq!(k.opacity_at(9), Some(0.4));
        assert_eq!((Interp::of_code("Default"), Interp::Hold.code()), (Interp::Smooth, "Constant"));
    }

    #[test]
    fn the_light_table_shows_the_layers_registered_for_the_cel_edited() {
        let mut d = Document::new(16, 16, 72);
        let folder = d.add_above(None, LayerKind::Folder);
        let mut ids = Vec::new();
        for name in ["1", "2", "3"] {
            let id = d.add_above(Some(folder), LayerKind::Raster);
            d.layer_mut(id).unwrap().name = name.into();
            assert!(d.move_to(id, folder, crate::document::Drop::Into));
            ids.push(id);
        }
        d.layer_mut(folder).unwrap().anim_folder = true;
        let mut tl = Timeline::new("T", 24, 4);
        tl.track_mut(folder).unwrap().set(0, Some("2".into()));
        let mut a = Animation::with(tl);
        assert!(a.light.register(Some(ids[1]), ids[0]));
        assert!(!a.light.register(Some(ids[1]), ids[0]), "once");
        a.light.register(None, ids[2]);
        assert_eq!(a.light.of(ids[1]), [ids[0], ids[2]]);
        d.animation = Some(a);
        d.show_frame();
        assert!(!d.lay_skins(ids[1]), "off: nothing shows");
        d.animation.as_mut().unwrap().light.on = true;
        assert!(d.lay_skins(ids[1]));
        let skin = |d: &Document, i: usize| d.layer(ids[i]).unwrap().skin;
        assert_eq!(skin(&d, 0).map(|s| (s.tint, s.opacity)), Some((None, 0.5)), "in its own colours at 50 %");
        assert!(skin(&d, 2).is_some(), "the canvas's light table too");
        d.clear_skins();
        assert!(skin(&d, 0).is_none());
    }

    #[test]
    fn smooth_keys_ease_as_the_app_reads_them() {
        let keys = [
            NumKey { frame: 0, value: 0.2, interp: Interp::Smooth },
            NumKey { frame: 10, value: 1.0, interp: Interp::Smooth },
        ];
        let pct = |f: u32| (value_at(&keys, f).unwrap() * 100.0).round() as u32;
        assert_eq!((pct(2), pct(8)), (28, 92), "measured on opening our file");
        assert_eq!((pct(0), pct(10), pct(20)), (20, 100, 100));
    }

    #[test]
    fn the_onion_skins_fade_by_their_step() {
        let o = OnionSkin::default();
        assert_eq!([o.opacity(1), o.opacity(2), o.opacity(6), o.opacity(9)], [0.5, 0.4, 0.0, 0.0]);
        assert_eq!(OnionSkin { use_opacity: false, ..o }.opacity(3), 1.0);
    }
}
