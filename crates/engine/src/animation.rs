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
use crate::geom::{Affine, Vec2};
pub use crate::motion::{CHANNELS, Channel, KeyRow, LayerKeys, Motion, RowKey, joined};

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

/// The value of `keys` at `frame`: the first key's before it, the last's after, between two by the
/// first's way of moving on (none without keys).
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
    /// The layers given keyframes, with their keys (some turned off since: [`LayerKeys::on`]).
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

    /// Layer `id`'s keyframes on this timeline while they are on (none: off).
    pub fn keys(&self, id: LayerId) -> Option<&LayerKeys> {
        self.keyed.iter().find(|k| k.layer == id && k.on)
    }

    pub fn keys_mut(&mut self, id: LayerId) -> Option<&mut LayerKeys> {
        self.keyed.iter_mut().find(|k| k.layer == id && k.on)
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
                k.move_frames(|f| Some(scale(f)));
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

    /// Frames inserted after `at`: what is set at `at` stays and goes on through them, the keys after
    /// it move later (the official help), and the timeline is as much longer. `only`: on these layers'
    /// tracks alone, the timeline as long as it was (the official help).
    pub fn insert_frames(&mut self, at: u32, count: u32, only: Option<&[LayerId]>) {
        let on = |id: LayerId| only.is_none_or(|o| o.contains(&id));
        let count = count.min(MAX_FRAMES.saturating_sub(self.end));
        for k in self.keyed.iter_mut().filter(|k| on(k.layer)) {
            k.move_frames(|f| Some(if f > at { f.saturating_add(count) } else { f }));
        }
        for t in self.tracks.iter_mut().filter(|t| on(t.folder)) {
            for k in t.keys.iter_mut().filter(|k| k.frame > at) {
                k.frame = k.frame.saturating_add(count);
            }
        }
        if only.is_none() && self.end > at {
            self.end += count;
        }
        self.biggest_end = self.biggest_end.max(self.end);
    }

    /// Frames taken away from `at` on: keys inside go, later ones move earlier; `only` as with
    /// [`Timeline::insert_frames`].
    pub fn delete_frames(&mut self, at: u32, count: u32, only: Option<&[LayerId]>) {
        let on = |id: LayerId| only.is_none_or(|o| o.contains(&id));
        let gone = at..at.saturating_add(count);
        for k in self.keyed.iter_mut().filter(|k| on(k.layer)) {
            k.move_frames(|f| (!gone.contains(&f)).then(|| if f >= gone.end { f - count } else { f }));
        }
        for t in self.tracks.iter_mut().filter(|t| on(t.folder)) {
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
        if only.is_none() && self.end > at {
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
    /// How it stands off its folder's picture, when the folder's keys have moved it since (none: it
    /// doesn't).
    pub moved: Option<Affine>,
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
    /// Edit track › Edit layers with active keyframes: the keyed layer drawn on for the while,
    /// shown before its keys move it (never kept in a file).
    pub editing: Option<LayerId>,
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
    /// Every timeline's keyframes following a change of the whole canvas (see
    /// [`LayerKeys::follow_canvas`]).
    pub fn follow_canvas(&mut self, point: &dyn Fn(Vec2) -> Vec2, swap: bool, mirror: bool) {
        for k in self.timelines.iter_mut().flat_map(|t| &mut t.keyed) {
            k.follow_canvas(point, swap, mirror);
        }
    }

    /// An animation of one timeline.
    pub fn with(timeline: Timeline) -> Animation {
        Animation {
            timelines: vec![timeline],
            current: 0,
            enabled: true,
            onion: OnionSkin::default(),
            edited_only: false,
            frame: None,
            editing: None,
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
        fn clear(list: &mut [Layer]) {
            for l in list {
                l.cel_hidden = false;
                l.moved = None;
                l.keyed = false;
                l.faint = false;
                clear(&mut l.children);
            }
        }
        clear(&mut self.layers);
        self.show_keys(active);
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

    /// The keyed layers at the frame shown: each one's opacity (its own again while its keys are off
    /// or another timeline shows), the map its picture is drawn through, and the mark that it and
    /// what it holds can't be drawn on (the official help), but for the one being edited.
    fn show_keys(&mut self, active: bool) {
        let Some(a) = self.animation.as_ref() else { return };
        let now = a.timeline().filter(|_| active);
        let mut opacities: Vec<(LayerId, f32)> = Vec::new();
        for k in a.timelines.iter().flat_map(|t| &t.keyed) {
            if now.is_none_or(|t| t.keys(k.layer).is_none()) {
                opacities.push((k.layer, k.own_opacity()));
            }
        }
        let mut keyed: Vec<(LayerId, Option<Affine>, bool)> = Vec::new();
        if let Some(t) = now {
            for k in t.keyed.iter().filter(|k| k.on) {
                opacities.push((k.layer, k.value(Channel::Opacity, t.current)));
                keyed.push((k.layer, k.map_at(t.current), a.editing != Some(k.layer)));
            }
        }
        for (id, v) in opacities {
            if let Some(l) = self.layer_mut(id) {
                l.opacity = v;
            }
        }
        fn mark(l: &mut Layer) {
            l.keyed = true;
            for c in &mut l.children {
                mark(c);
            }
        }
        for (id, map, locked) in keyed {
            if let Some(l) = self.layer_mut(id) {
                l.moved = map;
                if locked {
                    mark(l);
                }
            }
        }
    }

    /// The layer whose keyframes the chosen layer `id`'s are: a cel's are its whole animation
    /// folder's, and a layer's inside a folder with keyframes on are that folder's (the official
    /// help); else its own.
    pub fn key_target(&self, id: LayerId) -> LayerId {
        let t = self.animation.as_ref().and_then(Animation::timeline);
        let mut target = self.anim_folder_of(id).unwrap_or(id);
        let mut at = target;
        for _ in 0..=crate::document::MAX_DEPTH {
            let Some(up) = self.place(at).and_then(|p| p.parent) else { break };
            if t.is_some_and(|t| t.keys(up).is_some()) {
                target = up;
            }
            at = up;
        }
        target
    }

    /// The map layer `id`'s own pixels are drawn through at the frame shown, its folders' with it
    /// (none: it stands where it is).
    pub fn shown_map(&self, id: LayerId) -> Option<Affine> {
        let mut map = self.layer(id)?.moved;
        let mut at = id;
        for _ in 0..=crate::document::MAX_DEPTH {
            let Some(up) = self.place(at).and_then(|p| p.parent) else { break };
            map = joined(map, self.layer(up).and_then(|l| l.moved));
            at = up;
        }
        map
    }

    /// Where a layer's centre of rotation starts (measured: the canvas's middle).
    pub fn first_centre(&self) -> Vec2 {
        Vec2::new(self.width as f32 / 2.0, self.height as f32 / 2.0)
    }

    /// The keyframes of layers `gone` taken off every timeline (merged into one picture, they have
    /// been worked in).
    pub fn drop_keys(&mut self, gone: &[LayerId]) {
        for t in self.animation.iter_mut().flat_map(|a| &mut a.timelines) {
            t.keyed.retain(|k| !gone.contains(&k.layer));
        }
    }

    /// Layer `from`'s keyframes and cel tracks, and those of what it holds, given to its copy `to`
    /// on every timeline.
    pub(crate) fn copy_tracks(&mut self, from: LayerId, to: LayerId) {
        fn ids(l: &Layer, out: &mut Vec<LayerId>) {
            out.push(l.id);
            for c in &l.children {
                ids(c, out);
            }
        }
        let (mut a, mut b) = (Vec::new(), Vec::new());
        if let (Some(x), Some(y)) = (self.layer(from), self.layer(to)) {
            ids(x, &mut a);
            ids(y, &mut b);
        }
        for t in self.animation.iter_mut().flat_map(|x| &mut x.timelines) {
            for (old, new) in a.iter().zip(&b) {
                if let Some(k) = t.keyed.iter().find(|k| k.layer == *old).cloned() {
                    t.keyed.push(LayerKeys { layer: *new, ..k });
                }
                if let Some(tr) = t.tracks.iter().find(|tr| tr.folder == *old).cloned() {
                    t.tracks.push(CelTrack { folder: *new, ..tr });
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
        any | self.lay_onion(chosen) | self.lay_light(chosen) | self.lay_editing()
    }

    /// Edit layers with active keyframes: the layer edited shown as it is before its keys move it,
    /// the others faint (the official help: half see-through), the paper as it is.
    fn lay_editing(&mut self) -> bool {
        let Some(a) = self.animation.as_ref().filter(|a| a.active()) else { return false };
        let Some(id) = a.editing else { return false };
        let own = a.timeline().and_then(|t| t.keys(id)).map(LayerKeys::own_opacity);
        // a layer holding the one edited isn't faint itself: what else it holds is
        fn holds(l: &Layer, id: LayerId) -> bool {
            l.id == id || l.children.iter().any(|c| holds(c, id))
        }
        fn fade(list: &mut [Layer], id: LayerId) {
            for l in list.iter_mut().filter(|l| l.id != id) {
                if holds(l, id) {
                    fade(&mut l.children, id);
                } else {
                    l.faint = true;
                }
            }
        }
        fade(&mut self.layers, id);
        if let Some(l) = self.layer_mut(id) {
            l.moved = None;
            if let Some(v) = own {
                l.opacity = v;
            }
        }
        true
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
                l.skin = Some(Skin { tint: None, opacity, order: 1000, moved: None });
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
        // a folder its keys move: each skin stands where its cel stood at the frame nearest the one
        // shown that shows it (GUESS)
        let map_at = |frame: u32| t.keys(folder).and_then(|k| k.map_at(frame));
        let now = map_at(t.current);
        let stood = |frame: u32| -> Option<Affine> {
            let there = map_at(frame);
            match now {
                _ if there == now => None,
                None => there,
                // the folder's map now taken back, so only the way between the two is left
                Some(m) => m.inverse().map(|back| there.unwrap_or(Affine::IDENTITY).then(back)),
            }
        };
        let mut skins: Vec<(String, Skin)> = Vec::new();
        let tint = |c: crate::colour::Rgba| (o.mode == OnionColour::Monochrome).then_some([c.r, c.g, c.b]);
        let before: &[CelKey] = here.and_then(|i| track.keys.get(..i)).unwrap_or(&[]);
        // (each with the frame before the key after it: the last it shows at)
        let next_at = |i: usize| track.keys.get(i + 1).map_or(t.current, |n| n.frame.saturating_sub(1));
        for (k, (i, key)) in
            before.iter().enumerate().rev().filter(|(_, k)| k.cel.is_some()).take(o.before as usize).enumerate()
        {
            let order = k as u32 + 1;
            if let Some(c) = &key.cel {
                let moved = stood(next_at(i));
                skins.push((c.clone(), Skin { tint: tint(o.before_colour), opacity: o.opacity(order), order, moved }));
            }
        }
        let after: &[CelKey] = match here {
            Some(i) => track.keys.get(i + 1..).unwrap_or(&[]),
            None => &track.keys,
        };
        for (k, key) in after.iter().filter(|k| k.cel.is_some()).take(o.after as usize).enumerate() {
            let order = k as u32 + 1;
            if let Some(c) = &key.cel {
                let moved = stood(key.frame);
                skins.push((c.clone(), Skin { tint: tint(o.after_colour), opacity: o.opacity(order), order, moved }));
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
        t.insert_frames(3, 2, None);
        assert_eq!(t.tracks[0].keys.iter().map(|k| k.frame).collect::<Vec<_>>(), [0, 6, 8]);
        assert_eq!(t.end, 12);
        t.delete_frames(5, 2, None);
        // frames 5 and 6 go: the key at 6 (cel 2) goes, cel 2 carrying on from 5; 8 moves to 6
        let keys: Vec<(u32, Option<&str>)> = t.tracks[0].keys.iter().map(|k| (k.frame, k.cel.as_deref())).collect();
        assert_eq!(keys, [(0, Some("1")), (5, Some("2")), (6, Some("3"))]);
        assert_eq!(t.end, 10);
    }

    #[test]
    fn frames_inserted_at_a_cel_come_after_it_and_make_it_last_longer() {
        let mut t = Timeline::new("T", 24, 10);
        for folder in [1, 2] {
            let tr = t.track_mut(folder).unwrap();
            tr.set(0, Some("1".into()));
            tr.set(3, Some("2".into()));
        }
        t.insert_frames(0, 2, None);
        let frames = |t: &Timeline, k: usize| t.tracks[k].keys.iter().map(|k| k.frame).collect::<Vec<_>>();
        assert_eq!(frames(&t, 0), [0, 5], "the cel at the frame shown stays there, held two frames more");
        assert_eq!(t.tracks[0].cel_at(4), Some("1"));
        assert_eq!(t.end, 12);
        // one track alone: the other's keys and the timeline's end stay
        t.insert_frames(0, 3, Some(&[2]));
        assert_eq!((frames(&t, 0), frames(&t, 1), t.end), (vec![0, 5], vec![0, 8], 12));
        t.delete_frames(1, 3, Some(&[2]));
        assert_eq!((frames(&t, 0), frames(&t, 1), t.end), (vec![0, 5], vec![0, 5], 12));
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
        let mut k = LayerKeys::new(1, Vec2::ZERO, 1.0);
        assert_eq!(k.opacity_at(3), None);
        k.set(Channel::Opacity, 2, 0.4, Interp::Smooth);
        k.set(Channel::Opacity, 10, 1.0, Interp::Smooth);
        assert_eq!(k.opacity_at(0), Some(0.4), "before the first key: its value");
        assert_eq!(k.opacity_at(20), Some(1.0), "after the last: its value");
        // smooth (the default): half way is half way, a quarter in eases (0.15625 of the way)
        assert!((k.opacity_at(6).unwrap() - 0.7).abs() < 1e-6);
        assert!((k.opacity_at(4).unwrap() - (0.4 + 0.6 * 0.15625)).abs() < 1e-6);
        k.set_interp(KeyRow::Opacity, 2, Interp::Linear);
        assert!((k.opacity_at(4).unwrap() - 0.55).abs() < 1e-6);
        k.set_interp(KeyRow::Opacity, 2, Interp::Hold);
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

    /// A 128 x 128 work, paper hidden: layer "Box" with a red 8 x 8 square from (10, 10), keyed to
    /// move from where it is at frame 0 to (`to`) by frame 10.
    fn moving(to: Motion) -> (Document, LayerId) {
        let mut d = Document::new(128, 128, 72);
        d.paper.visible = false;
        let id = d.layers[0].id;
        for y in 10..18 {
            for x in 10..18 {
                d.layer_mut(id).unwrap().pixels.set_pixel(x, y, [255, 0, 0, 255]);
            }
        }
        let mut t = Timeline::new("T", 24, 24);
        let mut k = LayerKeys::new(id, d.first_centre(), 1.0);
        k.set_motion(0, k.motion_at(0), Interp::Linear);
        k.set_motion(10, to, Interp::Linear);
        t.keyed.push(k);
        d.animation = Some(Animation::with(t));
        (d, id)
    }

    fn at_frame(d: &mut Document, f: u32) {
        d.animation.as_mut().and_then(Animation::timeline_mut).unwrap().current = f;
        d.show_frame();
    }

    /// The document's picture worked out anew.
    fn picture(d: &Document) -> crate::raster::Raster {
        let mut c = crate::compose::Composite::new(d.width, d.height);
        c.update(d);
        c.picture().clone()
    }

    /// The box round what `r` shows.
    fn drawn(r: &crate::raster::Raster) -> Option<(u32, u32, u32, u32)> {
        let mut out: Option<(u32, u32, u32, u32)> = None;
        for y in 0..r.height() {
            for x in 0..r.width() {
                if r.pixel(x, y)[3] >= 128 {
                    let (a, b, c, e) = out.unwrap_or((x, y, x, y));
                    out = Some((a.min(x), b.min(y), c.max(x), e.max(y)));
                }
            }
        }
        out
    }

    fn still() -> Motion {
        Motion::still(Vec2::new(64.0, 64.0))
    }

    #[test]
    fn a_keyed_layer_is_drawn_moved_at_each_frame_from_its_own_untouched_pixels() {
        let (mut d, id) = moving(Motion { place: Vec2::new(114.0, 94.0), ..still() });
        let own = d.layer(id).unwrap().pixels.clone();
        at_frame(&mut d, 0);
        assert_eq!(drawn(&picture(&d)), Some((10, 10, 17, 17)));
        at_frame(&mut d, 5);
        assert_eq!(drawn(&picture(&d)), Some((35, 25, 42, 32)), "half way: 25 right and 15 down");
        at_frame(&mut d, 10);
        assert_eq!(drawn(&picture(&d)), Some((60, 40, 67, 47)), "across two tiles");
        // back and forth over every frame: the pixels are the ones drawn, and a frame shown again is
        // the same to the byte (nothing is drawn from a moved picture)
        at_frame(&mut d, 3);
        let third = picture(&d);
        for f in (0..24).chain((0..24).rev()) {
            at_frame(&mut d, f);
            picture(&d);
        }
        at_frame(&mut d, 3);
        assert!(picture(&d) == third && d.layer(id).unwrap().pixels == own);
        // with the timeline off it stands where it was drawn
        d.animation.as_mut().unwrap().enabled = false;
        d.show_frame();
        assert_eq!(drawn(&picture(&d)), Some((10, 10, 17, 17)));
    }

    #[test]
    fn a_kept_picture_follows_the_keys_and_the_layer_under_the_pointer_is_where_it_shows() {
        let (mut d, id) = moving(Motion { place: Vec2::new(114.0, 94.0), ..still() });
        let mut kept = crate::compose::Composite::new(128, 128);
        for f in [0, 7, 2, 10, 0] {
            at_frame(&mut d, f);
            kept.update(&d);
            assert!(*kept.picture() == picture(&d), "frame {f}: the kept picture is the one worked out anew");
        }
        assert_eq!((d.layer_at(12, 12), d.layer_at(62, 42)), (Some(id), None));
        at_frame(&mut d, 10);
        assert_eq!((d.layer_at(12, 12), d.layer_at(62, 42)), (None, Some(id)));
        assert!(d.drawn_in(id, 62, 42) && !d.drawn_in(id, 12, 12) && !d.drawn_in(id, -1, 500));
    }

    #[test]
    fn scale_and_turn_go_about_the_centre_of_rotation() {
        // the square's own corner the centre, twice as wide and turned a quarter clockwise
        let at = Vec2::new(10.0, 10.0);
        let (mut d, _) =
            moving(Motion { place: Vec2::new(60.0, 60.0), scale: Vec2::new(200.0, 100.0), turn: 90.0, centre: at });
        at_frame(&mut d, 10);
        // 16 across becomes 16 down, 8 down becomes 8 to the left
        assert_eq!(drawn(&picture(&d)), Some((52, 60, 59, 75)));
    }

    #[test]
    fn a_keyed_folder_moves_what_it_holds_and_a_layer_moved_twice_is_read_once() {
        // a half-pixel move in the layer and another in its folder: whole together, so the square's
        // edge stays sharp (two readings would leave half-covered pixels)
        let (mut d, id) = moving(Motion { place: Vec2::new(84.5, 64.0), ..still() });
        let folder = d.group(&[id]).unwrap();
        let mut k = LayerKeys::new(folder, d.first_centre(), 1.0);
        k.set_motion(0, Motion { place: Vec2::new(94.5, 64.0), ..still() }, Interp::Hold);
        d.animation.as_mut().and_then(Animation::timeline_mut).unwrap().keyed.push(k);
        at_frame(&mut d, 10);
        let p = picture(&d);
        assert_eq!(drawn(&p), Some((61, 10, 68, 17)), "20.5 and 30.5 right");
        let shares: Vec<u8> = (58..72).map(|x| p.pixel(x, 12)[3]).collect();
        assert!(shares.iter().all(|a| *a == 0 || *a == 255), "{shares:?}");
        // passing through, the same
        d.layer_mut(folder).unwrap().blend = crate::document::LayerBlend::Through;
        assert!(picture(&d) == p);
        // neither can be drawn on, and the keys asked for are the folder's
        assert!(d.layer(id).unwrap().keyed && !d.layer(id).unwrap().paintable());
        assert_eq!(d.key_target(id), folder);
        assert_eq!(d.shown_map(id).map(|m| m.apply(Vec2::ZERO)), Some(Vec2::new(51.0, 0.0)));
    }

    #[test]
    fn masks_borders_and_gradients_move_with_their_layer() {
        let (mut d, id) = moving(Motion { place: Vec2::new(104.0, 64.0), ..still() });
        // a mask hiding the square's left half, and the canvas's left edge
        let mut m = crate::document::Mask::clear(128, 128);
        for y in 0..128 {
            for x in 0..14 {
                m.hidden.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        d.layer_mut(id).unwrap().mask = Some(m);
        at_frame(&mut d, 10);
        assert_eq!(drawn(&picture(&d)), Some((54, 10, 57, 17)), "40 right, its left half hidden");
        d.layer_mut(id).unwrap().mask = None;
        d.layer_mut(id).unwrap().border =
            crate::fills::Border { on: true, thickness: 3.0, colour: crate::colour::Rgba::BLACK };
        let p = picture(&d);
        assert_eq!((p.pixel(49, 12), p.pixel(58, 12), p.pixel(12, 12)[3]), ([0, 0, 0, 255], [0, 0, 0, 255], 0));
        // a gradient layer: each colour 40 px along
        let g = d.add_gradient(Some(id), crate::colour::Rgba::BLACK, crate::colour::Rgba::WHITE);
        if let Some(l) = d.layer_mut(g).and_then(|l| l.gradient.as_mut()) {
            (l.start, l.end) = ((0.0, 0.0), (128.0, 0.0));
        }
        let was = picture(&d);
        let mut k = LayerKeys::new(g, d.first_centre(), 1.0);
        k.set_motion(0, Motion { place: Vec2::new(104.0, 64.0), ..still() }, Interp::Hold);
        d.animation.as_mut().and_then(Animation::timeline_mut).unwrap().keyed.push(k);
        d.show_frame();
        let now = picture(&d);
        assert!([50, 80, 120].iter().all(|x| now.pixel(*x, 90)[0].abs_diff(was.pixel(*x - 40, 90)[0]) <= 1));
    }

    #[test]
    fn the_layers_own_opacity_comes_back_while_its_keys_are_off() {
        let (mut d, id) = moving(still());
        let op = |d: &Document| d.layer(id).unwrap().opacity;
        let key = |d: &mut Document, f: &dyn Fn(&mut LayerKeys)| {
            f(&mut d.animation.as_mut().and_then(Animation::timeline_mut).unwrap().keyed[0])
        };
        key(&mut d, &|k| {
            k.set_own_opacity(0.8);
            k.set(Channel::Opacity, 0, 0.2, Interp::Smooth);
        });
        d.show_frame();
        assert_eq!(op(&d), 0.2);
        key(&mut d, &|k| k.on = false);
        d.show_frame();
        assert_eq!(op(&d), 0.8, "off: its own");
        assert!(d.layer(id).unwrap().paintable());
        key(&mut d, &|k| k.on = true);
        d.show_frame();
        assert_eq!(op(&d), 0.2, "on again: the keys are back (the official help)");
        key(&mut d, &|k| assert!(k.remove_key(KeyRow::Opacity, 0)));
        d.show_frame();
        assert_eq!(op(&d), 0.8, "its last opacity key gone: its own");
    }

    #[test]
    fn onion_skins_stand_where_their_cels_stood_when_the_folder_moves() {
        // a folder moving 10 px a frame, cel 1 at frames 0-1, cel 2 at 2-3, cel 3 from 4; each cel the
        // same square
        let mut d = Document::new(128, 64, 72);
        d.paper.visible = false;
        let folder = d.add_above(None, LayerKind::Folder);
        let mut ids = Vec::new();
        for name in ["1", "2", "3"] {
            let id = d.add_above(Some(folder), LayerKind::Raster);
            let l = d.layer_mut(id).unwrap();
            l.name = name.into();
            for y in 20..24 {
                for x in 10..14 {
                    l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
            assert!(d.move_to(id, folder, crate::document::Drop::Into));
            ids.push(id);
        }
        d.layer_mut(folder).unwrap().anim_folder = true;
        let mut t = Timeline::new("T", 24, 12);
        for (f, c) in [(0, "1"), (2, "2"), (4, "3")] {
            t.track_mut(folder).unwrap().set(f, Some(c.into()));
        }
        let mut k = LayerKeys::new(folder, Vec2::new(64.0, 32.0), 1.0);
        k.set_motion(0, Motion::still(Vec2::new(64.0, 32.0)), Interp::Linear);
        k.set_motion(10, Motion { place: Vec2::new(164.0, 32.0), ..k.motion_at(0) }, Interp::Linear);
        t.keyed.push(k);
        t.current = 2;
        let mut a = Animation::with(t);
        a.onion.on = true;
        d.animation = Some(a);
        d.show_frame();
        assert!(d.lay_skins(ids[1]));
        let p = picture(&d);
        // cel 2 at frame 2: 20 right; cel 1 as it stood at frame 1 (10 right), blue; cel 3 as at
        // frame 4 (40 right), green
        let half = |p: [u8; 4], c: usize| p[c] >= 127 && p[3] >= 127 && p[3] <= 128;
        assert_eq!(p.pixel(31, 21), [0, 0, 0, 255]);
        assert!(half(p.pixel(21, 21), 2), "{:?}", p.pixel(21, 21));
        assert!(half(p.pixel(51, 21), 1), "{:?}", p.pixel(51, 21));
        assert_eq!((p.pixel(11, 21)[3], p.pixel(41, 21)[3]), (0, 0));
        d.clear_skins();
        assert_eq!(drawn(&picture(&d)), Some((30, 20, 33, 23)));
    }

    #[test]
    fn a_keyed_layer_edited_shows_unmoved_with_the_others_faint_on_the_screen_alone() {
        let (mut d, id) = moving(Motion { place: Vec2::new(114.0, 64.0), ..still() });
        let other = d.add_layer();
        d.layer_mut(other).unwrap().pixels.set_pixel(100, 100, [0, 0, 0, 255]);
        at_frame(&mut d, 10);
        assert!(!d.layer(id).unwrap().paintable(), "keyed: it can't be drawn on (the official help)");
        d.animation.as_mut().unwrap().editing = Some(id);
        d.show_frame();
        assert!(d.layer(id).unwrap().paintable());
        assert_eq!(picture(&d).pixel(62, 12), [255, 0, 0, 255], "what goes out still moves");
        assert!(d.lay_skins(id));
        let p = picture(&d);
        assert_eq!((p.pixel(12, 12), p.pixel(62, 12)[3], p.pixel(100, 100)[3]), ([255, 0, 0, 255], 0, 128));
        d.clear_skins();
        assert_eq!(picture(&d).pixel(100, 100)[3], 255);
    }

    #[test]
    fn merging_works_the_keys_in_and_copies_keep_theirs() {
        let (mut d, id) = moving(Motion { place: Vec2::new(114.0, 64.0), ..still() });
        let copy = d.duplicate(id, crate::document::CopyNaming::Copy).unwrap();
        at_frame(&mut d, 10);
        let keyed = |d: &Document| d.animation.as_ref().unwrap().timeline().unwrap().keyed.len();
        assert_eq!((keyed(&d), d.layer(copy).unwrap().moved), (2, d.layer(id).unwrap().moved));
        let before = picture(&d);
        assert!(d.merge(&[id, copy], id, false));
        d.show_frame();
        assert_eq!(keyed(&d), 0);
        assert!(picture(&d) == before, "merged, it looks the same and doesn't move again");
        // the canvas cut: the keys go with it
        let (mut d, _) = moving(Motion { place: Vec2::new(114.0, 64.0), ..still() });
        at_frame(&mut d, 5);
        let was = drawn(&picture(&d)).unwrap();
        let cut = d.cropped(crate::geom::IRect::new(8, 4, 120, 100));
        assert_eq!(drawn(&picture(&cut)), Some((was.0 - 8, was.1 - 4, was.2 - 8, was.3 - 4)));
        let turned = crate::canvas::turned(&d, crate::canvas::Turn::FlipHorizontal);
        assert_eq!(drawn(&picture(&turned)), Some((127 - was.2, was.1, 127 - was.0, was.3)));
    }

    /// The most a frame of a keyed 1920 x 1080 work (with its blank space) may take to work out
    /// with every core: a frame at 30 a second.
    const MOVED_FRAME_MS: f64 = 33.3;

    #[test]
    #[ignore = "timed: run in release"]
    fn a_painted_hd_layer_turning_is_worked_out_within_a_frame_timed() {
        let (w, h) = (2304, 1296);
        let mut d = Document::new(w, h, 72);
        let id = d.layers[0].id;
        for ty in 0..h.div_ceil(crate::raster::TILE) {
            for tx in 0..w.div_ceil(crate::raster::TILE) {
                let t = d.layer_mut(id).unwrap().pixels.tile_mut(tx, ty).unwrap();
                for (i, p) in t.px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    *p = [(i % 200) as u8, 40, 90, 255];
                }
            }
        }
        let mut t = Timeline::new("T", 30, 120);
        let mut k = LayerKeys::new(id, d.first_centre(), 1.0);
        k.set_motion(0, k.motion_at(0), Interp::Smooth);
        k.set_motion(100, Motion { turn: 30.0, scale: Vec2::new(140.0, 140.0), ..k.motion_at(0) }, Interp::Smooth);
        t.keyed.push(k);
        d.animation = Some(Animation::with(t));
        let mut c = crate::compose::Composite::new(w, h);
        let mut took = Vec::new();
        for f in 10..40 {
            at_frame(&mut d, f);
            let t = std::time::Instant::now();
            c.update(&d);
            took.push(t.elapsed().as_secs_f64() * 1e3);
        }
        took.sort_by(f64::total_cmp);
        let median = took[took.len() / 2];
        println!("{w} x {h}, one painted layer turning: {median:.1} ms a frame, {:.1} at most", took[took.len() - 1]);
        assert!(median < MOVED_FRAME_MS, "{median:.1} ms");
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
