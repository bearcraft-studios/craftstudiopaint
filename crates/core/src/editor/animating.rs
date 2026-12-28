//! Animation works: making one, its timelines and animation folders, new cels and which frame
//! shows which, moving through the frames and playing them back.

use craftstudiopaint_engine::animation::{
    self, Animation, CelKey, DEFAULT_DIVISION, FIRST_CEL, FOLDER_NAME, MAX_FPS, MAX_FRAMES, MIN_FPS, Timeline,
};
use craftstudiopaint_engine::document::{Document, Drop, LayerId, LayerKind};
use craftstudiopaint_engine::fills::Expression;
use craftstudiopaint_engine::geom::IRect;

use super::Editor;

/// What New makes for an animation work (measured in New's Animation kind: the output frame 720 x
/// 540 at 144 dpi with a tenth of each side's length as blank space round it, one timeline 120
/// frames long at 30 fps divided every 6 frames, scene and shot 1).
#[derive(Clone, Debug, PartialEq)]
pub struct AnimationWork {
    /// The output frame's size, pixels.
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    /// The blank space round the output frame: top, bottom, left, right (pixels).
    pub blank: [u32; 4],
    pub timeline: String,
    pub fps: u32,
    pub frames: u32,
    pub scene: u32,
    pub shot: u32,
    pub division: u32,
    pub paper: bool,
    pub expression: Expression,
    /// Set timeline name automatically and Set file name automatically: named by the scene and the shot
    /// ([`AnimationWork::code`]) instead of as typed.
    pub auto_name: bool,
    pub auto_file: bool,
    /// The preset last picked from New's list (none: "Custom", as the dialog opens: measured with
    /// the first preset's numbers in it).
    pub preset: Option<usize>,
}

impl Default for AnimationWork {
    fn default() -> Self {
        AnimationWork {
            width: 720,
            height: 540,
            dpi: 144,
            blank: [54, 54, 72, 72],
            timeline: "Timeline 1".into(),
            fps: animation::DEFAULT_FPS,
            frames: animation::DEFAULT_FRAMES,
            scene: 1,
            shot: 1,
            division: DEFAULT_DIVISION,
            paper: true,
            expression: Expression::Colour,
            auto_name: false,
            auto_file: false,
            preset: None,
        }
    }
}

/// The New dialog's animation presets (measured): the output frame, its dpi and whether it has blank
/// space round it (a tenth of each side when it does).
pub const ANIMATION_PRESETS: [(&str, u32, u32, u32, bool); 5] = [
    ("720 x 540 (144dpi) with blank space", 720, 540, 144, true),
    ("1280 x 720 (144dpi) with blank space", 1280, 720, 144, true),
    ("1920 x 1080 (192dpi) with blank space", 1920, 1080, 192, true),
    ("1080 x 1920 (72dpi), no margins", 1080, 1920, 72, false),
    ("1080 x 1080 (72dpi), no margins", 1080, 1080, 72, false),
];

/// The blank space a preset puts round a `width` x `height` frame (measured: 72 and 54 round 720 x
/// 540, 128 and 72 round 1280 x 720, 192 and 108 round 1920 x 1080: a tenth of each side).
pub fn preset_blank(width: u32, height: u32) -> [u32; 4] {
    let (x, y) = ((width as f32 / 10.0).round() as u32, (height as f32 / 10.0).round() as u32);
    [y, y, x, x]
}

impl AnimationWork {
    /// The name by scene and shot, "C-001-0001" (the official help's example of the first of its ways,
    /// the one New shows chosen: C-, three digits of the scene, four of the shot).
    pub fn code(&self) -> String {
        format!("C-{:03}-{:04}", self.scene, self.shot)
    }

    /// The timeline's name: typed, or by its scene and shot.
    pub fn timeline_name(&self) -> String {
        if self.auto_name { self.code() } else { self.timeline.clone() }
    }

    /// The canvas: the output frame with its blank space.
    pub fn canvas(&self) -> (u32, u32) {
        let [t, b, l, r] = self.blank;
        (self.width.saturating_add(l).saturating_add(r).max(1), self.height.saturating_add(t).saturating_add(b).max(1))
    }

    /// The document New makes: paper and an animation folder holding cel 1, shown from the first
    /// frame (measured: "Animation folder" with cel "1" chosen, its track showing 1 at frame 1).
    pub fn document(&self) -> Document {
        let (w, h) = self.canvas();
        let mut doc = Document::expressed(w, h, self.dpi, self.expression);
        doc.paper.visible = self.paper;
        let mut t = Timeline::new(&self.timeline_name(), self.fps, self.frames);
        t.division = self.division.max(1);
        t.scene = self.scene;
        t.shot = self.shot;
        let [top, _, left, _] = self.blank;
        let frame =
            IRect { x0: left as i32, y0: top as i32, x1: (left + self.width) as i32, y1: (top + self.height) as i32 };
        animated_from(&mut doc, t, frame);
        doc
    }
}

/// `doc`'s first layer made cel 1 of a new animation folder, set at the first frame of timeline `t`,
/// which plays `frame`.
fn animated_from(doc: &mut Document, mut t: Timeline, frame: IRect) {
    let first = doc.layers.first().map(|l| l.id);
    let folder = doc.add_above(first, LayerKind::Folder);
    if let Some(f) = doc.layer_mut(folder) {
        f.name = FOLDER_NAME.into();
        f.anim_folder = true;
    }
    if let Some(id) = first {
        if let Some(l) = doc.layer_mut(id) {
            l.name = FIRST_CEL.into();
        }
        doc.move_to(id, folder, Drop::Into);
    }
    if let Some(track) = t.track_mut(folder) {
        track.set(0, Some(FIRST_CEL.into()));
    }
    let mut a = Animation::with(t);
    a.frame = Some(frame);
    doc.animation = Some(a);
    doc.show_frame();
}

/// The most cels an animated illustration has (the official help: 24 for the illustration kind).
pub const MOST_CELS: u32 = 24;

/// New's Create animated illustration: whether it is ticked, how many cels and how many of them play in
/// a second (the official help's picture: 8 cels at 8 fps at first, playing 1.0 seconds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimatedIllustration {
    pub on: bool,
    pub cels: u32,
    pub fps: u32,
}

impl Default for AnimatedIllustration {
    fn default() -> Self {
        AnimatedIllustration { on: false, cels: 8, fps: 8 }
    }
}

impl AnimatedIllustration {
    /// How long its cels play, seconds.
    pub fn seconds(self) -> f64 {
        f64::from(self.cels) / f64::from(self.fps.max(1))
    }

    /// How many cels play `seconds` at `fps`.
    pub fn cels_for(seconds: f64, fps: u32) -> u32 {
        (seconds * f64::from(fps)).round().max(1.0) as u32
    }

    /// `doc`, the canvas New makes, made one: a timeline as many frames long as it has cels, the canvas's
    /// layer its cel 1 in an animation folder (the official help), all of the canvas played.
    pub fn animate(self, doc: &mut Document) {
        let t = Timeline::new("Timeline 1", self.fps, self.cels.clamp(1, MOST_CELS));
        let frame = IRect::from_size(doc.width, doc.height);
        animated_from(doc, t, frame);
    }
}

/// The cel a new animation work starts with chosen (measured: cel 1, inside its animation folder).
pub fn first_cel(doc: &Document) -> Option<LayerId> {
    doc.layers.iter().find(|l| l.anim_folder).and_then(|f| f.children.first()).map(|l| l.id)
}

/// What Insert frame and Delete frame do: `count` frames at the frame shown; `selected`: on the chosen
/// layers' tracks alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramesChange {
    pub insert: bool,
    pub count: u32,
    pub selected: bool,
}

/// Playback under way: when it began (the session's clock) and from which frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playback {
    pub since: f64,
    pub from: u32,
}

/// Animation › Playback settings (measured as shipped: real time, looped, quality first).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaySettings {
    /// Play in real time (frames may be skipped), else Play all frames.
    pub real_time: bool,
    pub looped: bool,
    pub render_camera: bool,
    pub render_first: bool,
    /// Prefer speed, else Prefer quality.
    pub speed: bool,
}

impl Default for PlaySettings {
    fn default() -> Self {
        PlaySettings { real_time: true, looped: true, render_camera: false, render_first: false, speed: false }
    }
}

impl Editor {
    pub fn animation(&self) -> Option<&Animation> {
        self.document.animation.as_ref()
    }

    /// The timeline shown.
    pub fn timeline(&self) -> Option<&Timeline> {
        self.animation().and_then(Animation::timeline)
    }

    /// The frame shown (counted from 0), on a work with a timeline.
    pub fn current_frame(&self) -> Option<u32> {
        self.timeline().map(|t| t.current)
    }

    /// The animation folder the chosen layer is in (or is).
    pub fn chosen_anim_folder(&self) -> Option<LayerId> {
        self.document.anim_folder_of(self.layer)
    }

    /// Shows frame `frame` (no undo step; the frame is kept with the work); false when it is the
    /// one shown or there is no timeline.
    pub fn go_to_frame(&mut self, frame: u32) -> bool {
        let frame = frame.min(MAX_FRAMES - 1);
        let Some(t) = self.document.animation.as_mut().and_then(Animation::timeline_mut) else { return false };
        if t.current == frame {
            return false;
        }
        t.current = frame;
        self.document.show_frame();
        self.changed();
        true
    }

    /// Animation › Move frame: the playback range's first or last frame, the frame before or after.
    pub fn go_to_start(&mut self) -> bool {
        let Some(s) = self.timeline().map(|t| t.start) else { return false };
        self.go_to_frame(s)
    }

    pub fn go_to_end(&mut self) -> bool {
        let Some(e) = self.timeline().map(|t| t.end.saturating_sub(1).max(t.start)) else { return false };
        self.go_to_frame(e)
    }

    /// The frame before, the playback range's last from its first while loop play is on (GUESS:
    /// measured greyed at the first frame with loop play on, so it stops there).
    pub fn go_to_previous_frame(&mut self) -> bool {
        let Some(t) = self.timeline() else { return false };
        if t.current <= t.start {
            return false;
        }
        let f = t.current - 1;
        self.go_to_frame(f)
    }

    pub fn go_to_next_frame(&mut self) -> bool {
        let Some(t) = self.timeline() else { return false };
        let f = t.current + 1;
        if f >= MAX_FRAMES {
            return false;
        }
        self.go_to_frame(f)
    }

    /// Whether Move frame's lines can go: (start, end, previous, next) (measured greyed at the first
    /// frame: Go to start and Go to previous frame).
    pub fn frame_moves(&self) -> [bool; 4] {
        let Some(t) = self.timeline() else { return [false; 4] };
        let last = t.end.saturating_sub(1).max(t.start);
        [t.current != t.start, t.current != last, t.current > t.start, t.current + 1 < MAX_FRAMES]
    }

    /// Animation › New animation layer › Animation folder: an empty animation folder above the chosen
    /// layer (outside any animation folder: they don't nest, the official help), chosen, with a track.
    pub fn new_animation_folder(&mut self) -> Option<LayerId> {
        if !self.document.animated() {
            return None;
        }
        self.name_step("New animation folder");
        let mut made = None;
        self.edit_document(None, |e| {
            made = Some(e.add_animation_folder());
            true
        });
        made
    }

    /// An empty animation folder with its track put above the chosen layer, never inside another
    /// animation folder (above the one holding it), and chosen.
    fn add_animation_folder(&mut self) -> LayerId {
        let above = self.document.anim_folder_of(self.layer).unwrap_or(self.layer);
        let taken: Vec<String> = self.document.all().iter().map(|l| l.name.clone()).collect();
        let id = self.document.add_above(Some(above), LayerKind::Folder);
        if let Some(f) = self.document.layer_mut(id) {
            f.name = folder_name(&taken);
            f.anim_folder = true;
        }
        if let Some(t) = self.document.animation.as_mut().and_then(Animation::timeline_mut) {
            t.track_mut(id);
        }
        self.layer = id;
        self.others.clear();
        self.on_mask = false;
        id
    }

    /// Whether Animation › New animation cel can go: a timeline and an animation folder chosen (or a
    /// layer in one), or no animation folder yet (ours: the first cel brings its own, where the
    /// reference's stays greyed until one is made and chosen).
    pub fn can_new_cel(&self) -> bool {
        self.document.animated()
            && (self.chosen_anim_folder().is_some() || !self.document.all().iter().any(|l| l.anim_folder))
    }

    /// Animation › New animation cel: a new raster layer in the chosen animation folder, set to the
    /// frame shown (the next frame when a cel is set there already), named after the cel before it
    /// (official help: 2 after 1, 1a between 1 and 2), chosen; the frame it went to shown.
    pub fn new_animation_cel(&mut self) -> Option<LayerId> {
        if !self.can_new_cel() {
            return None;
        }
        let Some(folder) = self.chosen_anim_folder() else { return self.first_animation_cel() };
        let t = self.timeline()?;
        let track = t.track(folder);
        let mut frame = t.current;
        if track.and_then(|tr| tr.key_at(frame)).is_some_and(|k| k.cel.is_some()) {
            frame += 1;
        }
        // the cel before it names it: the one shown at the frame before, else the chosen cel
        let before = track
            .and_then(|tr| frame.checked_sub(1).and_then(|f| tr.cel_at(f)))
            .map(str::to_owned)
            .or_else(|| self.document.cel_of(self.layer).and_then(|c| self.document.layer(c)).map(|l| l.name.clone()));
        let names: Vec<String> = self
            .document
            .layer(folder)
            .map(|f| f.children.iter().map(|l| l.name.clone()).collect())
            .unwrap_or_default();
        let taken: Vec<&str> = names.iter().map(String::as_str).collect();
        let name = animation::next_cel_name(before.as_deref(), &taken);
        // placed above the cel it follows (else at the folder's top)
        let above = before.as_deref().and_then(|b| {
            self.document.layer(folder).and_then(|f| f.children.iter().rev().find(|l| l.name == b).map(|l| l.id))
        });
        self.name_step("New animation cel");
        let mut made = None;
        self.edit_document(None, |e| {
            let id = match above {
                Some(a) => e.document.add_above(Some(a), LayerKind::Raster),
                None => {
                    let id = e.document.add_above(Some(folder), LayerKind::Raster);
                    e.document.move_to(id, folder, Drop::Into);
                    id
                }
            };
            if let Some(l) = e.document.layer_mut(id) {
                l.name = name.clone();
            }
            if let Some(t) = e.document.animation.as_mut().and_then(Animation::timeline_mut) {
                if let Some(tr) = t.track_mut(folder) {
                    tr.set(frame, Some(name));
                }
                t.current = frame;
            }
            e.layer = id;
            e.others.clear();
            e.on_mask = false;
            made = Some(id);
            true
        });
        made
    }

    /// The first cel where there is no animation folder yet: a folder above the chosen layer with cel 1 in
    /// it, set to the frame shown, in one step.
    fn first_animation_cel(&mut self) -> Option<LayerId> {
        self.name_step("New animation cel");
        let mut made = None;
        self.edit_document(None, |e| {
            let folder = e.add_animation_folder();
            let id = e.document.add_above(Some(folder), LayerKind::Raster);
            e.document.move_to(id, folder, Drop::Into);
            if let Some(l) = e.document.layer_mut(id) {
                l.name = FIRST_CEL.into();
            }
            if let Some(t) = e.document.animation.as_mut().and_then(Animation::timeline_mut) {
                let frame = t.current;
                if let Some(tr) = t.track_mut(folder) {
                    tr.set(frame, Some(FIRST_CEL.into()));
                }
            }
            e.layer = id;
            made = Some(id);
            true
        });
        made
    }

    /// Sets cel `cel` (by name; none: nothing) to frame `frame` on folder `folder`'s track (Assign
    /// cel to frame); one undo step.
    pub fn assign_cel(&mut self, folder: LayerId, frame: u32, cel: Option<&str>) -> bool {
        if self.document.layer(folder).is_none_or(|f| !f.anim_folder) || self.timeline().is_none() {
            return false;
        }
        let same =
            self.timeline().and_then(|t| t.track(folder)).and_then(|tr| tr.key_at(frame)).map(|k| k.cel.as_deref())
                == Some(cel);
        if same {
            return false;
        }
        let cel = cel.map(str::to_owned);
        self.name_step("Assign cel to frame");
        self.edit_document(None, |e| {
            let Some(t) = e.document.animation.as_mut().and_then(Animation::timeline_mut) else { return false };
            let Some(tr) = t.track_mut(folder) else { return false };
            tr.set(frame.min(MAX_FRAMES - 1), cel);
            true
        })
    }

    /// Remove assigned cel: the key at the frame shown on the chosen folder's track goes.
    pub fn remove_assigned_cel(&mut self) -> bool {
        let Some(folder) = self.chosen_anim_folder() else { return false };
        let Some(frame) = self.current_frame() else { return false };
        if self.timeline().and_then(|t| t.track(folder)).and_then(|tr| tr.key_at(frame)).is_none() {
            return false;
        }
        self.name_step("Delete");
        self.edit_document(None, |e| {
            let Some(t) = e.document.animation.as_mut().and_then(Animation::timeline_mut) else { return false };
            t.track_mut(folder).is_some_and(|tr| tr.remove(frame))
        })
    }

    /// The cels set on the chosen folder's track at the frame shown (none: not set there).
    pub fn key_here(&self) -> Option<&CelKey> {
        let folder = self.chosen_anim_folder()?;
        let t = self.timeline()?;
        t.track(folder)?.key_at(t.current)
    }

    /// Animation › Timeline › Enable timeline.
    pub fn set_timeline_enabled(&mut self, on: bool) -> bool {
        let Some(a) = self.document.animation.as_ref() else { return false };
        if a.enabled == on || a.timeline().is_none() {
            return false;
        }
        self.name_step("Enable timeline");
        self.edit_document(None, |e| {
            if let Some(a) = e.document.animation.as_mut() {
                a.enabled = on;
            }
            true
        })
    }

    /// Animation › Timeline › Change settings: the shown timeline's name, playback range (`start`
    /// and `end` its first frame and the frame after its last), division line, scene and shot.
    pub fn change_timeline(&mut self, name: &str, start: u32, end: u32, division: u32, scene: u32, shot: u32) -> bool {
        let name = name.trim().to_owned();
        let end = end.clamp(start.saturating_add(1), MAX_FRAMES);
        let Some(t) = self.timeline() else { return false };
        if (t.name.as_str(), t.start, t.end, t.division, t.scene, t.shot)
            == (name.as_str(), start, end, division.max(1), scene, shot)
        {
            return false;
        }
        self.name_step("Change settings");
        self.edit_document(None, |e| {
            let Some(t) = e.document.animation.as_mut().and_then(Animation::timeline_mut) else { return false };
            if !name.is_empty() {
                t.name = name;
            }
            t.start = start;
            t.end = end;
            t.biggest_end = t.biggest_end.max(end);
            t.division = division.max(1);
            t.scene = scene;
            t.shot = shot;
            true
        })
    }

    /// Animation › Timeline › Change frame rate (`keep_time`: Change total number of frames).
    pub fn change_frame_rate(&mut self, fps: u32, keep_time: bool) -> bool {
        let fps = fps.clamp(MIN_FPS, MAX_FPS);
        if self.timeline().is_none_or(|t| t.fps == fps) {
            return false;
        }
        self.name_step("Change frame rate");
        self.edit_document(None, |e| {
            let Some(t) = e.document.animation.as_mut().and_then(Animation::timeline_mut) else { return false };
            t.set_fps(fps, keep_time);
            true
        })
    }

    /// Animation › Timeline › New timeline: a timeline after the others, shown, with a track for
    /// every animation folder (empty).
    pub fn new_timeline(&mut self, name: &str, fps: u32, frames: u32, scene: u32, shot: u32, division: u32) -> bool {
        let mut t = Timeline::new(name.trim(), fps, frames);
        t.scene = scene;
        t.shot = shot;
        t.division = division.max(1);
        let folders: Vec<LayerId> = self.document.all().iter().filter(|l| l.anim_folder).map(|l| l.id).collect();
        for f in folders {
            t.track_mut(f);
        }
        let (w, h) = self.document.size();
        self.name_step("New timeline");
        self.edit_document(None, |e| {
            let a = e.document.animation.get_or_insert_with(|| {
                let mut a = Animation::with(t.clone());
                a.timelines.clear();
                a.frame = Some(IRect { x0: 0, y0: 0, x1: w as i32, y1: h as i32 });
                a
            });
            a.timelines.push(t);
            a.current = a.timelines.len() - 1;
            a.enabled = true;
            true
        })
    }

    /// Goes to the timeline before or after the one shown (Go to previous / next timeline).
    pub fn step_timeline(&mut self, forward: bool) -> bool {
        let Some(a) = self.document.animation.as_ref() else { return false };
        let to = if forward { a.current + 1 } else { a.current.wrapping_sub(1) };
        if to >= a.timelines.len() {
            return false;
        }
        self.name_step("Change timeline");
        self.edit_document(None, |e| {
            if let Some(a) = e.document.animation.as_mut() {
                a.current = to;
            }
            true
        })
    }

    /// Shows timeline `i` (the timeline list's choice).
    pub fn choose_timeline(&mut self, i: usize) -> bool {
        let Some(a) = self.document.animation.as_ref() else { return false };
        if i >= a.timelines.len() || i == a.current {
            return false;
        }
        self.name_step("Change timeline");
        self.edit_document(None, |e| {
            if let Some(a) = e.document.animation.as_mut() {
                a.current = i;
            }
            true
        })
    }

    /// Animation › Timeline › Insert frame or Delete frame, as `f` says, at the frame shown.
    pub fn change_frames(&mut self, f: FramesChange) -> bool {
        // (made from the timeline as it was, not from what Preview shows)
        self.frames_show(None);
        self.name_step(if f.insert { "Insert frame" } else { "Delete frame" });
        self.edit_document(None, |e| e.frames_changed(f))
    }

    /// Insert frame's or Delete frame's Preview: the change `f` shown on the timeline as it was before
    /// it (none: as it was); no undo step.
    pub fn frames_show(&mut self, f: Option<FramesChange>) {
        let put_back = self.shown_before.take();
        if f.is_none() && put_back.is_none() {
            return;
        }
        if let Some(before) = put_back {
            self.restore(before);
        }
        if let Some(f) = f {
            self.end_work();
            let before = self.snapshot();
            if self.frames_changed(f) {
                self.shown_before = Some(before);
            }
        }
        self.changed();
    }

    /// `f` done to the document; whether anything changed.
    fn frames_changed(&mut self, f: FramesChange) -> bool {
        let Some(at) = self.current_frame() else { return false };
        // the chosen layers' tracks: their animation folders', and their own
        let only: Option<Vec<LayerId>> = f.selected.then(|| {
            let layers = std::iter::once(self.layer).chain(self.others.iter().copied());
            layers.flat_map(|l| [Some(l), self.document.anim_folder_of(l)]).flatten().collect()
        });
        let Some(t) = self.document.animation.as_mut().and_then(Animation::timeline_mut) else { return false };
        let was = t.clone();
        if f.insert {
            t.insert_frames(at, f.count, only.as_deref());
        } else {
            t.delete_frames(at, f.count, only.as_deref());
        }
        let changed = *t != was;
        self.document.show_frame();
        changed
    }

    /// Edit track › Set as first / last displayed frame: the playback range starts at, or ends
    /// with, the frame shown.
    pub fn set_range_edge(&mut self, first: bool) -> bool {
        let Some(t) = self.timeline() else { return false };
        let (start, end) =
            if first { (t.current, t.end.max(t.current + 1)) } else { (t.start.min(t.current), t.current + 1) };
        let (name, division, scene, shot) = (t.name.clone(), t.division, t.scene, t.shot);
        self.change_timeline(&name, start, end, division, scene, shot)
    }

    /// Edit track › Select previous / next cel: the cel shown before or after the chosen one along
    /// the timeline is chosen and its frame shown (with the timeline off: the cel under or over it in
    /// the folder, wrapping at its ends; official help).
    pub fn select_cel(&mut self, next: bool) -> bool {
        let Some(folder) = self.chosen_anim_folder() else { return false };
        let Some(f) = self.document.layer(folder) else { return false };
        let chosen_cel = self.document.cel_of(self.layer);
        let active = self.animation().is_some_and(Animation::active);
        if !active {
            let n = f.children.len();
            if n == 0 {
                return false;
            }
            let i = chosen_cel.and_then(|c| f.children.iter().position(|l| l.id == c)).unwrap_or(0);
            let j = if next { (i + 1) % n } else { (i + n - 1) % n };
            let Some(id) = f.children.get(j).map(|l| l.id) else { return false };
            return self.select_layer(id);
        }
        let Some(t) = self.timeline() else { return false };
        let Some(track) = t.track(folder) else { return false };
        let here = t.current;
        // the keys with a cel, in frame order; the one after (or before) the frame shown
        let key = if next {
            track.keys.iter().find(|k| k.frame > here && k.cel.is_some())
        } else {
            let shown_from = track.keys.iter().rev().find(|k| k.frame <= here).map_or(0, |k| k.frame);
            track.keys.iter().rev().find(|k| k.frame < shown_from && k.cel.is_some())
        };
        let Some(k) = key.cloned() else { return false };
        let id = k.cel.as_deref().and_then(|c| f.children.iter().rev().find(|l| l.name == c)).map(|l| l.id);
        self.go_to_frame(k.frame);
        if let Some(id) = id {
            self.select_layer(id);
        }
        true
    }

    /// Edit track › Rename in timeline order: the chosen folder's cels numbered from 1 in the order
    /// the timeline first shows them, the others after in layer order; the layers put in that order
    /// (official help).
    pub fn rename_cels_in_timeline_order(&mut self) -> bool {
        self.rename_cels(true)
    }

    /// Edit track › Rename in layer order: numbered from 1, bottom up.
    pub fn rename_cels_in_layer_order(&mut self) -> bool {
        self.rename_cels(false)
    }

    fn rename_cels(&mut self, by_timeline: bool) -> bool {
        let Some(folder) = self.chosen_anim_folder() else { return false };
        let Some(f) = self.document.layer(folder) else { return false };
        let cels: Vec<(LayerId, String)> = f.children.iter().map(|l| (l.id, l.name.clone())).collect();
        let mut order: Vec<LayerId> = Vec::new();
        if by_timeline && let Some(track) = self.timeline().and_then(|t| t.track(folder)) {
            for k in &track.keys {
                if let Some(id) = k.cel.as_deref().and_then(|c| cels.iter().find(|(_, n)| n == c)).map(|(id, _)| *id)
                    && !order.contains(&id)
                {
                    order.push(id);
                }
            }
        }
        for (id, _) in &cels {
            if !order.contains(id) {
                order.push(*id);
            }
        }
        let renamed: Vec<(LayerId, String, String)> = order
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                cels.iter().find(|(c, _)| c == id).map(|(_, old)| (*id, old.clone(), (i + 1).to_string()))
            })
            .collect();
        let layer_order_same = !by_timeline || order == cels.iter().map(|(id, _)| *id).collect::<Vec<_>>();
        if renamed.iter().all(|(_, old, new)| old == new) && layer_order_same {
            return false;
        }
        self.name_step(if by_timeline { "Rename in timeline order" } else { "Rename in layer order" });
        self.edit_document(None, |e| {
            // every name through a placeholder first, so swapped names don't collide
            let tracks = |e: &mut Editor, from: &str, to: &str| {
                if let Some(a) = e.document.animation.as_mut() {
                    for t in &mut a.timelines {
                        for tr in t.tracks.iter_mut().filter(|tr| tr.folder == folder) {
                            tr.rename(from, to);
                        }
                    }
                }
            };
            for (id, old, _) in &renamed {
                let tmp = format!("\u{1}{id}");
                tracks(e, old, &tmp);
            }
            for (id, _, new) in &renamed {
                let tmp = format!("\u{1}{id}");
                tracks(e, &tmp, new);
                if let Some(l) = e.document.layer_mut(*id) {
                    l.name = new.clone();
                }
            }
            if by_timeline && let Some(f) = e.document.layer_mut(folder) {
                // the layer palette's order follows: the first shown at the bottom
                f.children.sort_by_key(|l| order.iter().position(|id| *id == l.id).unwrap_or(usize::MAX));
            }
            true
        })
    }

    /// A cel renamed from `old` to `new` in folder `folder`: every timeline's keys follow, unless
    /// another cel there has that name already (official help).
    pub(crate) fn cel_renamed(&mut self, id: LayerId, old: &str, new: &str) {
        let Some(folder) = self.document.place(id).and_then(|p| p.parent) else { return };
        let Some(f) = self.document.layer(folder).filter(|f| f.anim_folder) else { return };
        if f.children.iter().any(|l| l.id != id && l.name == new) {
            return;
        }
        if let Some(a) = self.document.animation.as_mut() {
            for t in &mut a.timelines {
                for tr in t.tracks.iter_mut().filter(|tr| tr.folder == folder) {
                    tr.rename(old, new);
                }
            }
        }
    }

    /// Cel `name` of folder `folder` deleted from the layer palette: its keys go from every timeline
    /// (Preferences' Remove cel when deleting/moving layer, on as shipped).
    pub(crate) fn cel_deleted(&mut self, folder: LayerId, name: &str) {
        if let Some(a) = self.document.animation.as_mut() {
            for t in &mut a.timelines {
                for tr in t.tracks.iter_mut().filter(|tr| tr.folder == folder) {
                    tr.keys.retain(|k| k.cel.as_deref() != Some(name));
                }
            }
        }
    }

    /// Show edited cel only, or Enable onion skin (`onion`), switched (kept with the work, no undo
    /// step: GUESS).
    pub fn toggle_anim_view(&mut self, onion: bool) -> bool {
        let Some(a) = self.document.animation.as_mut() else { return false };
        if onion {
            a.onion.on = !a.onion.on;
        } else {
            a.edited_only = !a.edited_only;
        }
        self.changed();
        true
    }

    /// Onion skin settings OK'd (kept with the work; no undo step: GUESS).
    pub fn set_onion(&mut self, o: craftstudiopaint_engine::animation::OnionSkin) -> bool {
        let Some(a) = self.document.animation.as_mut() else { return false };
        if a.onion == o {
            return false;
        }
        a.onion = o;
        self.changed();
        true
    }

    // ---- the light table ----

    /// Light table › Enable light table, Lock current animation cel as editing target (kept with the
    /// work; no undo step: GUESS).
    pub fn toggle_light_table(&mut self, lock: bool) -> bool {
        let chosen = self.document.cel_of(self.layer);
        let Some(a) = self.document.animation.as_mut() else { return false };
        if lock {
            a.light.locked = match a.light.locked {
                Some(_) => None,
                None => chosen,
            };
        } else {
            a.light.on = !a.light.on;
        }
        self.changed();
        true
    }

    /// Light table › Register selected layer: the chosen layer onto the locked cel's light table
    /// (else the whole canvas's: GUESS); an undo step.
    pub fn register_light(&mut self) -> bool {
        let layer = self.layer;
        let Some(a) = self.animation() else { return false };
        let target = a.light.locked;
        if target == Some(layer) {
            return false;
        }
        self.name_step("Register selected layer");
        self.edit_document(None, |e| e.document.animation.as_mut().is_some_and(|a| a.light.register(target, layer)))
    }

    /// Light table › Deregister all images from light table: the locked cel's (else the canvas's).
    pub fn deregister_light(&mut self) -> bool {
        let Some(a) = self.animation() else { return false };
        let target = a.light.locked;
        let any = match target {
            Some(c) => a.light.cels.iter().any(|(x, l)| *x == c && !l.is_empty()),
            None => !a.light.canvas.is_empty(),
        };
        if !any {
            return false;
        }
        self.name_step("Deregister all images from light table");
        self.edit_document(None, |e| {
            let Some(a) = e.document.animation.as_mut() else { return false };
            match target {
                Some(c) => a.light.cels.retain(|(x, _)| *x != c),
                None => a.light.canvas.clear(),
            }
            true
        })
    }

    // ---- playback ----

    /// Playback under way.
    pub fn playing(&self) -> bool {
        self.playback.is_some()
    }

    pub fn play_settings(&self) -> PlaySettings {
        self.play
    }

    pub fn set_play_settings(&mut self, s: PlaySettings) {
        if self.play != s {
            self.play = s;
            self.mark_changed();
        }
    }

    /// Animation › Play/Stop at `now` (the session's clock, seconds): playback starts from the frame
    /// shown (from the range's first when it is past the range), or stops where it is.
    pub fn toggle_play(&mut self, now: f64) -> bool {
        if self.playback.take().is_some() {
            self.mark_changed();
            return true;
        }
        // a keyed layer being drawn on plays moved again
        if self.key_editing() {
            if let Some(a) = self.document.animation.as_mut() {
                a.editing = None;
            }
            self.changed();
        }
        let Some(t) = self.timeline() else { return false };
        let from = if t.current >= t.end || t.current < t.start { t.start } else { t.current };
        self.playback = Some(Playback { since: now, from });
        self.go_to_frame(from);
        self.mark_changed();
        true
    }

    /// Stops playback (Esc, a press elsewhere).
    pub fn stop_playing(&mut self) -> bool {
        if self.playback.take().is_some() {
            self.mark_changed();
            true
        } else {
            false
        }
    }

    /// Playback moved on to `now`: the frame its time has reached shown (in real time; with Play all
    /// frames the next frame each frame's time); at the range's end back to its first with loop play,
    /// else stopped on its last.
    pub(crate) fn play_tick(&mut self, now: f64) {
        let Some(p) = self.playback else { return };
        let Some(t) = self.timeline() else {
            self.playback = None;
            return;
        };
        let (start, end, fps) = (t.start, t.end.max(t.start + 1), f64::from(t.fps.max(1)));
        let len = u64::from(end - start);
        let mut steps = ((now - p.since) * fps).max(0.0).floor() as u64;
        if !self.play.real_time {
            // every frame shown: no more than one step on from the frame shown
            let shown = u64::from(t.current.saturating_sub(start));
            let from = u64::from(p.from.saturating_sub(start));
            let done = if shown >= from { shown - from } else { shown + len - from };
            steps = steps.min(done + 1);
        }
        let at = u64::from(p.from.saturating_sub(start)) + steps;
        let frame = if self.play.looped {
            start + (at % len) as u32
        } else if at >= len {
            self.playback = None;
            end - 1
        } else {
            start + at as u32
        };
        self.go_to_frame(frame);
    }

    /// Seconds until playback shows its next frame (none: not playing).
    pub fn play_wake(&self, now: f64) -> Option<f64> {
        let p = self.playback?;
        let fps = f64::from(self.timeline()?.fps.max(1));
        let into = (now - p.since) * fps;
        Some(((into.floor() + 1.0 - into) / fps).clamp(0.001, 1.0))
    }
}

/// A new animation folder's name: "Animation folder", then with a number from 2 (GUESS: the help
/// says folder A is followed by B; ours steps the trailing number).
fn folder_name(taken: &[String]) -> String {
    if !taken.iter().any(|n| n == FOLDER_NAME) {
        return FOLDER_NAME.to_owned();
    }
    (2..).map(|k| format!("{FOLDER_NAME} {k}")).find(|n| !taken.contains(n)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> Editor {
        Editor::new(AnimationWork::default().document())
    }

    fn cels(e: &Editor) -> Vec<String> {
        let folder = e.document().all().iter().find(|l| l.anim_folder).map(|l| l.id).unwrap();
        e.document().layer(folder).unwrap().children.iter().map(|l| l.name.clone()).collect()
    }

    fn shown(e: &Editor) -> Vec<String> {
        let folder = e.document().all().iter().find(|l| l.anim_folder).map(|l| l.id).unwrap();
        e.document().layer(folder).unwrap().children.iter().filter(|l| l.shows()).map(|l| l.name.clone()).collect()
    }

    #[test]
    fn a_new_animation_work_is_an_animation_folder_holding_cel_1_shown_from_the_first_frame() {
        let w = AnimationWork::default();
        assert_eq!(w.canvas(), (864, 648), "720 x 540 with 72 and 54 px round it (measured)");
        assert_eq!(preset_blank(1280, 720), [72, 72, 128, 128]);
        assert_eq!(preset_blank(1920, 1080), [108, 108, 192, 192]);
        let e = work();
        let d = e.document();
        assert_eq!((d.width, d.height, d.dpi), (864, 648, 144));
        let top = d.layers.last().unwrap();
        assert!(top.anim_folder && top.name == "Animation folder");
        assert_eq!(cels(&e), ["1"]);
        assert_eq!(first_cel(d), Some(top.children[0].id), "cel 1 is chosen (measured)");
        let t = e.timeline().unwrap();
        assert_eq!((t.name.as_str(), t.fps, t.start, t.end, t.current, t.division), ("Timeline 1", 30, 0, 120, 0, 6));
        assert_eq!(t.tracks[0].cel_at(0), Some("1"));
        assert_eq!(d.animation.as_ref().unwrap().frame, Some(IRect { x0: 72, y0: 54, x1: 792, y1: 594 }));
    }

    #[test]
    fn new_cels_go_to_the_frame_shown_or_the_next_one_and_are_named_on_from_the_cel_before() {
        let mut e = work();
        // frame 1 has cel 1: the new cel goes to frame 2 and is called 2
        let two = e.new_animation_cel().unwrap();
        assert_eq!((e.current_frame(), cels(&e)), (Some(1), vec!["1".to_owned(), "2".to_owned()]));
        assert_eq!(e.layer(), two);
        assert_eq!(shown(&e), ["2"]);
        e.go_to_frame(5);
        let three = e.new_animation_cel().unwrap();
        assert_eq!(e.current_frame(), Some(5), "a frame without a cel takes the new one itself");
        assert_eq!(e.document().layer(three).unwrap().name, "3");
        // between 1 and 2 (frame 1 shows 1, a cel set at 2): 1a
        e.go_to_frame(0);
        let between = e.new_animation_cel().unwrap();
        assert_eq!(e.document().layer(between).unwrap().name, "1a");
        assert_eq!(e.current_frame(), Some(1));
        assert_eq!(shown(&e), ["1a"]);
        // the layers stand in name order: 1a over 1, 2 over 1a, 3 at the top
        assert_eq!(cels(&e), ["1", "1a", "2", "3"]);
        // each a step of its own
        assert!(e.undo());
        assert_eq!(cels(&e), ["1", "2", "3"]);
    }

    #[test]
    fn the_frames_move_and_playback_follows_the_clock_looping_in_the_range() {
        let mut e = work();
        assert!(!e.go_to_previous_frame(), "greyed at the first frame (measured)");
        assert_eq!(e.frame_moves(), [false, true, false, true]);
        assert!(e.go_to_end());
        assert_eq!(e.current_frame(), Some(119));
        assert!(e.go_to_start() && e.go_to_next_frame());
        assert_eq!(e.current_frame(), Some(1));
        e.change_timeline("Timeline 1", 0, 10, 6, 1, 1);
        assert!(e.toggle_play(100.0));
        assert!(e.playing());
        // 30 fps: a third of a second is 10 frames on from frame 1, wrapping round the 10 frames
        e.play_tick(100.0 + 10.0 / 30.0 + 1e-6);
        assert_eq!(e.current_frame(), Some(1));
        e.play_tick(100.0 + 4.0 / 30.0 + 1e-6);
        assert_eq!(e.current_frame(), Some(5));
        let wake = e.play_wake(100.0 + 4.5 / 30.0).unwrap();
        assert!((wake - 0.5 / 30.0).abs() < 1e-6, "the next frame in half a frame's time");
        e.set_play_settings(PlaySettings { looped: false, ..PlaySettings::default() });
        e.play_tick(100.0 + 20.0 / 30.0);
        assert_eq!((e.current_frame(), e.playing()), (Some(9), false), "without loop play it stops on the last frame");
        assert!(e.toggle_play(200.0) && e.toggle_play(200.5) && !e.playing());
    }

    #[test]
    fn play_all_frames_never_skips_one() {
        let mut e = work();
        e.set_play_settings(PlaySettings { real_time: false, ..PlaySettings::default() });
        e.toggle_play(0.0);
        e.play_tick(1.0);
        assert_eq!(e.current_frame(), Some(1), "a whole second late, still only the next frame");
        e.play_tick(1.1);
        assert_eq!(e.current_frame(), Some(2));
    }

    #[test]
    fn assigning_and_removing_cels_changes_what_each_frame_shows_and_renames_follow() {
        let mut e = work();
        let folder = e.chosen_anim_folder().unwrap();
        e.new_animation_cel();
        e.go_to_frame(0);
        assert!(e.assign_cel(folder, 3, Some("1")));
        assert!(!e.assign_cel(folder, 3, Some("1")), "the same again changes nothing");
        e.go_to_frame(3);
        assert_eq!(shown(&e), ["1"]);
        assert!(e.assign_cel(folder, 4, None));
        e.go_to_frame(4);
        assert!(shown(&e).is_empty());
        assert!(e.remove_assigned_cel());
        assert_eq!(shown(&e), ["1"], "the key gone, frame 4 shows what frame 3 set");
        // renaming cel 1 renames it on the track
        let one = e.document().layer(folder).unwrap().children[0].id;
        e.select_layer(one);
        assert!(e.rename_layer("A"));
        assert_eq!(e.timeline().unwrap().track(folder).unwrap().cel_at(0), Some("A"));
        assert_eq!(shown(&e), ["A"]);
    }

    #[test]
    fn rename_in_timeline_order_numbers_the_cels_as_they_are_shown() {
        let mut e = work();
        let folder = e.chosen_anim_folder().unwrap();
        e.new_animation_cel(); // 2 at frame 1
        e.go_to_frame(5);
        e.new_animation_cel(); // 3 at frame 5
        // shown 3 first, then 1, then 2
        e.assign_cel(folder, 0, Some("3"));
        e.assign_cel(folder, 1, Some("1"));
        e.assign_cel(folder, 5, Some("2"));
        assert!(e.rename_cels_in_timeline_order());
        let keys: Vec<Option<String>> =
            e.timeline().unwrap().track(folder).unwrap().keys.iter().map(|k| k.cel.clone()).collect();
        assert_eq!(keys, [Some("1".into()), Some("2".into()), Some("3".into())]);
        assert_eq!(cels(&e), ["1", "2", "3"]);
        assert!(!e.rename_cels_in_timeline_order(), "in order already: nothing to do");
    }

    #[test]
    fn a_new_timeline_comes_after_the_others_and_frame_rate_changes_stretch_on_request() {
        let mut e = work();
        assert!(e.new_timeline("Timeline 2", 24, 48, 1, 1, 6));
        let a = e.animation().unwrap();
        assert_eq!((a.timelines.len(), a.current), (2, 1));
        assert_eq!(e.timeline().unwrap().tracks.len(), 1, "a track for the animation folder");
        assert!(e.step_timeline(false));
        assert_eq!(e.timeline().unwrap().name, "Timeline 1");
        assert!(e.change_frame_rate(15, true));
        let t = e.timeline().unwrap();
        assert_eq!((t.fps, t.end), (15, 60));
        assert!(e.set_timeline_enabled(false));
        assert_eq!(shown(&e), ["1"], "the one cel shows with the timeline off");
    }

    #[test]
    fn keyed_opacity_follows_the_frame_and_the_opacity_set_keys_it() {
        let mut doc = AnimationWork::default().document();
        let one = doc.add_above(None, LayerKind::Raster);
        let mut e = Editor::new(doc);
        e.select_layer(one);
        assert!(!e.keyframes_on() && !e.add_keyframe());
        assert!(e.toggle_keyframes() && e.keyframes_on());
        e.go_to_frame(1);
        assert!(e.set_layer_opacity(0.4), "keyed at frame 2 (measured: 40 % typed there)");
        e.go_to_frame(9);
        assert!(e.set_layer_opacity(1.0));
        let op = |e: &Editor| e.document().layer(one).unwrap().opacity;
        e.go_to_frame(5);
        assert!((op(&e) - 0.7).abs() < 1e-6, "half way between, eased: {}", op(&e));
        e.go_to_frame(0);
        assert!((op(&e) - 0.4).abs() < 1e-6, "before the first key: its value");
        assert!(e.go_to_key(true) && e.current_frame() == Some(1));
        assert!(e.go_to_key(true) && e.current_frame() == Some(9));
        assert!(!e.go_to_key(true));
        e.go_to_frame(1);
        assert!(e.set_key_interp(craftstudiopaint_engine::animation::Interp::Hold));
        e.go_to_frame(8);
        assert!((op(&e) - 0.4).abs() < 1e-6, "held");
        assert!(e.delete_all_keyframes());
        assert!(e.toggle_keyframes() && !e.keyframes_on());
        assert_eq!(op(&e), 1.0, "its own opacity again");
    }

    #[test]
    fn folders_never_nest_and_take_their_own_names() {
        let mut e = work();
        let a = e.new_animation_folder().unwrap();
        assert_eq!(e.document().layer(a).unwrap().name, "Animation folder 2");
        assert_eq!(e.document().place(a).unwrap().parent, None, "beside the first, not in it (official help)");
        assert!(e.timeline().unwrap().track(a).is_some());
        assert_eq!(folder_name(&["Animation folder".into(), "Animation folder 2".into()]), "Animation folder 3");
        let mut plain = Editor::new(Document::new(32, 32, 72));
        assert!(plain.new_animation_folder().is_none() && !plain.can_new_cel(), "an illustration has no timeline");
    }
}
