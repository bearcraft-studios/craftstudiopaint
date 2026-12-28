//! The animation work's commands as the interface offers them (the Animation menu, the Timeline
//! palette's buttons, Window › Timeline) and their dialogs: Change settings, Change frame rate and
//! New timeline, Go to specified frame, Assign cel to frame and Insert / Delete frame (measured),
//! the exports' settings, Onion skin settings, and the New dialog's animation work.

use craftstudiopaint_engine::animation::{FPS_LIST, MAX_FPS, MAX_FRAMES, MIN_FPS};
use craftstudiopaint_engine::document::LayerId;

use super::Ui;
use super::dialog::Dialog;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use crate::editor::Editor;
use crate::editor::animating::{
    ANIMATION_PRESETS, AnimatedIllustration, AnimationWork, FramesChange, MOST_CELS, PlaySettings, preset_blank,
};

/// What the animation's buttons and menu lines do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimAction {
    /// Window › Timeline.
    TimelinePalette,
    NewFolder,
    NewCel,
    AssignCelDialog,
    RemoveCel,
    PlayStop,
    /// Playback settings' lines: 0 real time, 1 all frames, 2 loop, 3 render 2D camera, 4 render
    /// before playback, 5 prefer speed, 6 prefer quality.
    PlaySetting(u8),
    GoStart,
    GoEnd,
    GoPrevious,
    GoNext,
    GoToDialog,
    EnableTimeline,
    NewTimelineDialog,
    PreviousTimeline,
    NextTimeline,
    SettingsDialog,
    FrameRateDialog,
    InsertFramesDialog,
    DeleteFramesDialog,
    RenameTimelineOrder,
    RenameLayerOrder,
    SelectPreviousCel,
    SelectNextCel,
    FirstDisplayed,
    LastDisplayed,
    EditedCelOnly,
    Onion,
    ZoomIn,
    ZoomOut,
    /// The New dialog's project kinds (0 the illustration, 5 the animation).
    NewKind(u8),
    /// File › Export animation: an image sequence (its settings first), or a file of `kind` (where
    /// first, then its settings).
    ExportSequence,
    ExportFile(super::FileKind),
    /// The image sequence's Export to button.
    SequenceFolder,
    /// The chosen layer's keyframes: on or off, a key added at the frame shown, its way of moving on
    /// (0 hold, 1 linear, 2 smooth), that key deleted, all deleted; the key before or after.
    ToggleKeyframes,
    AddKeyframe,
    KeyInterp(u8),
    DeleteKeyframe,
    DeleteKeyframes,
    /// Edit track › Edit layers with active keyframes.
    EditKeyed,
    PreviousKey,
    NextKey,
    /// Light table › 0 Enable light table, 1 Lock current animation cel as editing target, 2 Register
    /// selected layer, 3 Deregister all images from light table.
    LightTable(u8),
    /// Show animation cels › Onion skin settings, and its colour wells (before: true).
    OnionDialog,
    OnionColour(bool),
}

/// The lists: the Timeline palette's timelines, a dialog's frame rates, New's animation presets and
/// frame rates, Assign cel to frame's cels.
pub const TIMELINE_LIST: u8 = 0;
pub const FPS_CHOICE: u8 = 1;
pub const NEW_PRESET: u8 = 2;
pub const NEW_FPS: u8 = 3;
pub const CEL_CHOICE: u8 = 4;
/// The Timeline palette's Keyframe interpolation list, its lines in the menu's order (the official
/// help's names).
pub const KEY_INTERP_LIST: u8 = 8;
pub const KEY_INTERPS: [(&str, craftstudiopaint_engine::animation::Interp); 3] = [
    ("Hold", craftstudiopaint_engine::animation::Interp::Hold),
    ("Linear", craftstudiopaint_engine::animation::Interp::Linear),
    ("Smooth", craftstudiopaint_engine::animation::Interp::Smooth),
];

/// The dialogs' fields, by their rows.
pub const F_NAME: u8 = 0;
pub const F_START: u8 = 1;
pub const F_END: u8 = 2;
pub const F_DIVISION: u8 = 3;
pub const F_SCENE: u8 = 4;
pub const F_SHOT: u8 = 5;
pub const F_FPS: u8 = 6;
pub const F_FRAMES: u8 = 7;
pub const F_COUNT: u8 = 8;
pub const F_CEL: u8 = 9;
/// New's animation fields: the output frame's width, height and resolution, the blank space's top,
/// bottom, left and right.
pub const F_OUT_W: u8 = 20;
pub const F_OUT_H: u8 = 21;
pub const F_DPI: u8 = 22;
pub const F_BLANK: u8 = 23;

/// The checks: Change frame rate's Change total number of frames.
pub const T_KEEP_TIME: u8 = 0;
/// Insert frame's and Delete frame's: Selected layers only, Preview.
pub const T_SELECTED: u8 = 4;
pub const T_PREVIEW: u8 = 5;
/// The APNG export's: Delete blank spaces, Color reduction.
pub const T_TRIM: u8 = 6;
pub const T_REDUCE: u8 = 7;
/// New's: Create animated illustration; an animation's Set timeline name automatically and Set file
/// name automatically.
pub const T_ILLUSTRATED: u8 = 10;
pub const T_AUTO_NAME: u8 = 11;
pub const T_AUTO_FILE: u8 = 12;
/// New's animated illustration: its number of cels and that box's list.
pub const F_CELS: u8 = 50;
pub const NEW_CELS: u8 = 9;

/// An animation dialog.
#[derive(Clone, Debug, PartialEq)]
pub enum AnimDialog {
    /// Change settings: the name, the playback range (its first frame and the frame after its last,
    /// both from 1 as measured: "1" and "121" for 120 frames), division, scene and shot.
    Settings {
        name: String,
        start: u32,
        end: u32,
        division: u32,
        scene: u32,
        shot: u32,
    },
    FrameRate {
        fps: u32,
        keep_time: bool,
    },
    NewTimeline {
        name: String,
        fps: u32,
        frames: u32,
        scene: u32,
        shot: u32,
        division: u32,
    },
    /// Go to specified frame (from 1).
    GoTo {
        frame: u32,
    },
    /// Assign cel to frame: the folder's track, the frame (from 0), its cels and the name typed.
    Assign {
        folder: LayerId,
        frame: u32,
        cels: Vec<String>,
        name: String,
    },
    /// Insert frame / Delete frame: how many at the frame shown, on the chosen layers' tracks alone or
    /// on all, and whether what it does shows before OK.
    Frames {
        change: FramesChange,
        preview: bool,
    },
    /// An animated GIF's, animated PNG's or movie's settings, its file chosen (`fps`: the
    /// timeline's, for the playback line).
    Export {
        settings: crate::animexport::AnimExport,
        kind: super::FileKind,
        name: String,
        location: String,
        fps: u32,
    },
    /// Onion skin settings (measured: the cels each way, the colour mode and colours, the opacity).
    Onion(craftstudiopaint_engine::animation::OnionSkin),
    /// The image sequence's settings: its pictures' format, the folder chosen and how it reads.
    Sequence {
        settings: crate::animexport::AnimExport,
        kind: super::FileKind,
        folder: Option<String>,
        shown: String,
        fps: u32,
    },
}

/// The pictures an image sequence may be written as (measured list; BMP first).
pub const SEQUENCE_KINDS: [(super::FileKind, &str); 6] = [
    (super::FileKind::Bmp, "BMP"),
    (super::FileKind::Jpeg, "JPEG"),
    (super::FileKind::Png, "PNG"),
    (super::FileKind::Tiff, "TIFF"),
    (super::FileKind::Tga, "Targa"),
    (super::FileKind::Webp, "WebP"),
];

/// Onion skin settings' fields, check and list.
pub const F_BEFORE: u8 = 40;
pub const F_AFTER: u8 = 41;
pub const F_START_OPACITY: u8 = 42;
pub const F_STEP_OPACITY: u8 = 43;
pub const T_ONION_OPACITY: u8 = 3;
pub const ONION_MODE: u8 = 7;
/// The colour modes (measured: Monochrome first; the other GUESS: its own colours).
pub const ONION_MODES: [&str; 2] = ["Monochrome", "Color"];

/// The export an animation's file kind is.
pub fn anim_format(kind: super::FileKind) -> Option<crate::animexport::AnimFormat> {
    use crate::animexport::AnimFormat;
    match kind {
        super::FileKind::Gif => Some(AnimFormat::Gif),
        super::FileKind::Apng => Some(AnimFormat::Apng),
        super::FileKind::Avi => Some(AnimFormat::Avi),
        super::FileKind::WebpAnim => Some(AnimFormat::Webp),
        _ => None,
    }
}

/// The export dialogs' fields and checks.
pub const F_OUT_WIDTH: u8 = 30;
pub const F_OUT_HEIGHT: u8 = 31;
pub const F_FROM: u8 = 32;
pub const F_TO: u8 = 33;
pub const F_RATE: u8 = 34;
pub const F_LOOPS: u8 = 35;
pub const F_PREFIX: u8 = 36;
pub const F_SUFFIX: u8 = 37;
pub const F_SEPARATOR: u8 = 38;
pub const F_START_NUMBER: u8 = 39;
pub const T_DITHER: u8 = 1;
pub const T_TRANSPARENCY: u8 = 2;
pub const LOOP_CHOICE: u8 = 5;
pub const SEQUENCE_KIND: u8 = 6;

fn number(text: &str) -> Option<u32> {
    crate::numbers::number(text).filter(|v| *v >= 0.0).map(|v| v.round().min(f64::from(u32::MAX)) as u32)
}

impl AnimDialog {
    pub fn title(&self) -> &'static str {
        match self {
            AnimDialog::Settings { .. } => "Change settings",
            AnimDialog::FrameRate { .. } => "Change frame rate",
            AnimDialog::NewTimeline { .. } => "New timeline",
            AnimDialog::GoTo { .. } => "Go to specified frame",
            // measured: the assign dialog is titled so
            AnimDialog::Assign { .. } => "Select layer",
            AnimDialog::Frames { change, .. } if change.insert => "Insert frame",
            AnimDialog::Frames { .. } => "Delete frame",
            AnimDialog::Export { kind: super::FileKind::Gif, .. } => "Animated GIF export settings",
            AnimDialog::Export { kind: super::FileKind::Apng, .. } => "Animated sticker (APNG) export settings",
            // measured in title case
            AnimDialog::Export { kind: super::FileKind::WebpAnim, .. } => "Animated WebP Export Settings",
            AnimDialog::Export { .. } => "Movie export settings",
            AnimDialog::Sequence { .. } => "Image sequence export settings",
            AnimDialog::Onion(_) => "Onion skin settings",
        }
    }

    /// Its size, units (measured at 150 %: Change settings 681 x 384 px, Change frame rate 456 x
    /// 152, New timeline 734 x 384; the others GUESS in their manner).
    pub fn size(&self) -> (f32, f32) {
        let px = |w: f32, h: f32| (w / 1.5, h / 1.5);
        match self {
            AnimDialog::Settings { .. } => px(681.0, 384.0),
            AnimDialog::FrameRate { .. } => px(456.0, 152.0),
            AnimDialog::NewTimeline { .. } => px(734.0, 384.0),
            // measured: Go to specified frame 689 x 152, Insert / Delete frame 471 x 167, the assign
            // dialog 841 x 389
            AnimDialog::GoTo { .. } => px(689.0, 152.0),
            AnimDialog::Frames { .. } => px(471.0, 167.0),
            AnimDialog::Assign { .. } => px(841.0, 389.0),
            // measured: GIF 861 x 406, APNG 861 x 444, the movie 906 x 699, the sequence 771 x 863
            AnimDialog::Export { kind: super::FileKind::Gif, .. } => px(861.0, 406.0),
            AnimDialog::Export { kind: super::FileKind::Apng, .. } => px(861.0, 444.0),
            // measured: 861 x 585
            AnimDialog::Export { kind: super::FileKind::WebpAnim, .. } => px(861.0, 585.0),
            AnimDialog::Export { .. } => px(906.0, 699.0),
            AnimDialog::Sequence { .. } => px(771.0, 863.0),
            // measured: 599 x 527
            AnimDialog::Onion(_) => px(599.0, 527.0),
        }
    }

    pub fn field(&self, k: u8) -> String {
        match (self, k) {
            (AnimDialog::Settings { name, .. } | AnimDialog::NewTimeline { name, .. }, F_NAME) => name.clone(),
            (AnimDialog::Settings { start, .. }, F_START) => start.to_string(),
            (AnimDialog::Settings { end, .. }, F_END) => end.to_string(),
            (AnimDialog::Settings { division, .. } | AnimDialog::NewTimeline { division, .. }, F_DIVISION) => {
                division.to_string()
            }
            (AnimDialog::Settings { scene, .. } | AnimDialog::NewTimeline { scene, .. }, F_SCENE) => scene.to_string(),
            (AnimDialog::Settings { shot, .. } | AnimDialog::NewTimeline { shot, .. }, F_SHOT) => shot.to_string(),
            (AnimDialog::FrameRate { fps, .. } | AnimDialog::NewTimeline { fps, .. }, F_FPS) => fps.to_string(),
            (AnimDialog::NewTimeline { frames, .. }, F_FRAMES) => frames.to_string(),
            (AnimDialog::GoTo { frame }, F_COUNT) => frame.to_string(),
            (AnimDialog::Frames { change, .. }, F_COUNT) => change.count.to_string(),
            (AnimDialog::Assign { name, .. }, F_CEL) => name.clone(),
            (AnimDialog::Export { settings: x, .. } | AnimDialog::Sequence { settings: x, .. }, k) => {
                export_field(x, k)
            }
            (AnimDialog::Onion(o), F_BEFORE) => o.before.to_string(),
            (AnimDialog::Onion(o), F_AFTER) => o.after.to_string(),
            (AnimDialog::Onion(o), F_START_OPACITY) => o.start.to_string(),
            (AnimDialog::Onion(o), F_STEP_OPACITY) => o.step.to_string(),
            _ => String::new(),
        }
    }

    /// A field typed: numbers kept in their ranges (GUESS: 1 up), names as typed.
    pub fn set_field(&mut self, k: u8, text: &str) {
        let clean: String = text.chars().filter(|c| !c.is_control()).take(64).collect();
        let n = number(text);
        match (self, k) {
            (AnimDialog::Settings { name, .. } | AnimDialog::NewTimeline { name, .. }, F_NAME) => *name = clean,
            (AnimDialog::Settings { start, .. }, F_START) => {
                if let Some(v) = n {
                    *start = v.clamp(1, MAX_FRAMES);
                }
            }
            (AnimDialog::Settings { end, .. }, F_END) => {
                if let Some(v) = n {
                    *end = v.clamp(2, MAX_FRAMES + 1);
                }
            }
            (AnimDialog::Settings { division, .. } | AnimDialog::NewTimeline { division, .. }, F_DIVISION) => {
                if let Some(v) = n {
                    *division = v.clamp(1, 999);
                }
            }
            (AnimDialog::Settings { scene, .. } | AnimDialog::NewTimeline { scene, .. }, F_SCENE) => {
                if let Some(v) = n {
                    *scene = v.min(9999);
                }
            }
            (AnimDialog::Settings { shot, .. } | AnimDialog::NewTimeline { shot, .. }, F_SHOT) => {
                if let Some(v) = n {
                    *shot = v.min(9999);
                }
            }
            (AnimDialog::FrameRate { fps, .. } | AnimDialog::NewTimeline { fps, .. }, F_FPS) => {
                if let Some(v) = n {
                    *fps = v.clamp(MIN_FPS, MAX_FPS);
                }
            }
            (AnimDialog::NewTimeline { frames, .. }, F_FRAMES) => {
                if let Some(v) = n {
                    *frames = v.clamp(1, MAX_FRAMES);
                }
            }
            (AnimDialog::GoTo { frame }, F_COUNT) => {
                if let Some(v) = n {
                    *frame = v.clamp(1, MAX_FRAMES);
                }
            }
            (AnimDialog::Frames { change, .. }, F_COUNT) => {
                if let Some(v) = n {
                    change.count = v.clamp(1, MAX_FRAMES);
                }
            }
            (AnimDialog::Assign { name, .. }, F_CEL) => *name = clean,
            (AnimDialog::Export { settings: x, .. } | AnimDialog::Sequence { settings: x, .. }, k) => {
                set_export_field(x, k, text)
            }
            // GUESS: 0 to 9 skins each way, the opacities 0 to 100 %
            (AnimDialog::Onion(o), F_BEFORE) => o.before = n.map_or(o.before, |v| v.min(9)),
            (AnimDialog::Onion(o), F_AFTER) => o.after = n.map_or(o.after, |v| v.min(9)),
            (AnimDialog::Onion(o), F_START_OPACITY) => o.start = n.map_or(o.start, |v| v.min(100)),
            (AnimDialog::Onion(o), F_STEP_OPACITY) => o.step = n.map_or(o.step, |v| v.min(100)),
            _ => {}
        }
    }

    pub fn toggle(&mut self, k: u8) {
        match (self, k) {
            (AnimDialog::FrameRate { keep_time, .. }, T_KEEP_TIME) => *keep_time = !*keep_time,
            (AnimDialog::Frames { change, .. }, T_SELECTED) => change.selected = !change.selected,
            (AnimDialog::Frames { preview, .. }, T_PREVIEW) => *preview = !*preview,
            (AnimDialog::Export { settings: x, .. }, T_TRIM) => x.trim = !x.trim,
            (AnimDialog::Export { settings: x, .. }, T_REDUCE) => x.reduce = !x.reduce,
            (AnimDialog::Export { settings: x, .. }, T_DITHER) => x.dither = !x.dither,
            (AnimDialog::Export { settings: x, .. }, T_TRANSPARENCY) => x.transparency = !x.transparency,
            (AnimDialog::Onion(o), T_ONION_OPACITY) => o.use_opacity = !o.use_opacity,
            _ => {}
        }
    }

    pub fn choices(&self, k: u8) -> (Vec<String>, Option<usize>) {
        match (self, k) {
            (AnimDialog::FrameRate { fps, .. } | AnimDialog::NewTimeline { fps, .. }, FPS_CHOICE) => {
                (FPS_LIST.iter().map(|f| format!("{f} fps")).collect(), FPS_LIST.iter().position(|f| f == fps))
            }
            (AnimDialog::Assign { cels, name, .. }, CEL_CHOICE) => (cels.clone(), cels.iter().position(|c| c == name)),
            // measured: Unlimited, Number of loops
            (AnimDialog::Export { settings: x, .. }, LOOP_CHOICE) => {
                (vec!["Unlimited".to_owned(), "Number of loops".to_owned()], Some(usize::from(x.loops.is_some())))
            }
            (AnimDialog::Onion(o), ONION_MODE) => (
                ONION_MODES.iter().map(|m| (*m).to_owned()).collect(),
                Some(usize::from(o.mode == craftstudiopaint_engine::animation::OnionColour::Colour)),
            ),
            (AnimDialog::Sequence { kind, .. }, SEQUENCE_KIND) => (
                SEQUENCE_KINDS.iter().map(|(_, n)| (*n).to_owned()).collect(),
                SEQUENCE_KINDS.iter().position(|(k, _)| k == kind),
            ),
            _ => (Vec::new(), None),
        }
    }

    pub fn choose(&mut self, k: u8, i: usize) {
        match (self, k) {
            (AnimDialog::FrameRate { fps, .. } | AnimDialog::NewTimeline { fps, .. }, FPS_CHOICE) => {
                if let Some(f) = FPS_LIST.get(i) {
                    *fps = *f;
                }
            }
            (AnimDialog::Assign { cels, name, .. }, CEL_CHOICE) => {
                if let Some(c) = cels.get(i) {
                    *name = c.clone();
                }
            }
            (AnimDialog::Export { settings: x, .. }, LOOP_CHOICE) => {
                x.loops = (i == 1).then(|| x.loops.unwrap_or(1));
            }
            (AnimDialog::Onion(o), ONION_MODE) => {
                use craftstudiopaint_engine::animation::OnionColour;
                o.mode = if i == 1 { OnionColour::Colour } else { OnionColour::Monochrome };
            }
            (AnimDialog::Sequence { kind, .. }, SEQUENCE_KIND) => {
                if let Some((k, _)) = SEQUENCE_KINDS.get(i) {
                    *kind = *k;
                }
            }
            _ => {}
        }
    }

    /// OK: what the dialog says done to `e`.
    pub fn apply(&self, e: &mut Editor) {
        match self {
            AnimDialog::Settings { name, start, end, division, scene, shot } => {
                // from 1, the end the frame after the last
                let s = start.saturating_sub(1);
                let end = end.saturating_sub(1).max(s + 1);
                e.change_timeline(name, s, end, *division, *scene, *shot);
            }
            AnimDialog::FrameRate { fps, keep_time } => {
                e.change_frame_rate(*fps, *keep_time);
            }
            AnimDialog::NewTimeline { name, fps, frames, scene, shot, division } => {
                e.new_timeline(name, *fps, *frames, *scene, *shot, *division);
            }
            AnimDialog::GoTo { frame } => {
                e.go_to_frame(frame.saturating_sub(1));
            }
            AnimDialog::Assign { folder, frame, name, .. } => {
                // nothing picked nor typed: nothing changes (GUESS)
                let cel = name.trim();
                if !cel.is_empty() {
                    e.assign_cel(*folder, *frame, Some(cel));
                }
            }
            AnimDialog::Frames { change, .. } => {
                e.change_frames(*change);
            }
            // (the exports' OK goes through the interface: `Ui::anim_ok`)
            AnimDialog::Export { .. } | AnimDialog::Sequence { .. } => {}
            AnimDialog::Onion(o) => {
                e.set_onion(*o);
            }
        }
    }

    /// Draws it in `r` (its frame and title bar included).
    pub fn draw(&self, out: &mut Out, r: R, th: &Theme, typing: Option<FieldId>) {
        let u = |px: f32| px / 1.5;
        frame(out, r, self.title(), th);
        let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + u(x), r.y + u(y), u(w), u(h));
        // OK and Cancel at the right (measured: 120 x 37 px, 18 px in from the right, from 51 and 96;
        // Go to specified frame's 127 wide from 543, Insert / Delete frame's 127 x 29 from 333 at 52
        // and 90, the assign dialog's 120 wide from 698)
        let (bx, bw, ok_y, cancel_y, bh) = match self {
            AnimDialog::GoTo { .. } => (543.0, 127.0, 51.0, 96.0, 37.0),
            AnimDialog::Frames { .. } => (333.0, 127.0, 52.0, 90.0, 29.0),
            AnimDialog::Assign { .. } => (698.0, 120.0, 51.0, 96.0, 37.0),
            _ => (r.w * 1.5 - 138.0, 119.0, 51.0, 96.0, 37.0),
        };
        button(out, at(bx, ok_y, bw, bh), "OK", Action::DialogOk, true, th);
        button(out, at(bx, cancel_y, bw, bh), "Cancel", Action::DialogCancel, false, th);
        // the rows: a label ending 152 px in, its box from 161 px, 45 px apart from 70 (measured)
        let row = |out: &mut Out, k: usize, label: &str, value: String, field: u8, wide: bool, after: Option<&str>| {
            let y = 70.0 + 45.0 * k as f32;
            out.text(at(0.0, y - 13.0, 152.0, 26.0), label.to_owned(), TEXT, th.text, Align::Right);
            let w = if wide { 291.0 } else { 96.0 };
            value_field(out, at(161.0, y - 18.0, w, 36.0), value, FieldId::Anim(field), typing, th);
            if !wide {
                out.icon(at(272.0, y - 13.0, 24.0, 26.0), Icon::ChevronRight, 14.0, th.text);
            }
            if let Some(a) = after {
                out.text(at(311.0, y - 13.0, 120.0, 26.0), a.to_owned(), TEXT, th.text, Align::Left);
            }
        };
        match self {
            AnimDialog::Settings { .. } => {
                row(out, 0, "Timeline name:", self.field(F_NAME), F_NAME, true, None);
                row(out, 1, "Start frame:", self.field(F_START), F_START, false, Some("(Frame)"));
                row(out, 2, "End frame:", self.field(F_END), F_END, false, Some("(Frame)"));
                row(out, 3, "Division line:", self.field(F_DIVISION), F_DIVISION, false, None);
                row(out, 4, "Scene number:", self.field(F_SCENE), F_SCENE, false, None);
                row(out, 5, "Shot number:", self.field(F_SHOT), F_SHOT, false, None);
            }
            AnimDialog::NewTimeline { .. } => {
                out.text(at(0.0, 57.0, 152.0, 26.0), "Timeline name:".to_owned(), TEXT, th.text, Align::Right);
                value_field(out, at(161.0, 52.0, 329.0, 36.0), self.field(F_NAME), FieldId::Anim(F_NAME), typing, th);
                fps_row(out, &at, self.field(F_FPS), 115.0, typing, th);
                row(out, 2, "Playback time:", self.field(F_FRAMES), F_FRAMES, false, Some("(Frame)"));
                row(out, 3, "Scene number:", self.field(F_SCENE), F_SCENE, false, None);
                row(out, 4, "Shot number:", self.field(F_SHOT), F_SHOT, false, None);
                row(out, 5, "Division line:", self.field(F_DIVISION), F_DIVISION, false, None);
            }
            AnimDialog::FrameRate { keep_time, .. } => {
                fps_row(out, &at, self.field(F_FPS), 70.0, typing, th);
                check(
                    out,
                    at(18.0, 96.0, 24.0, 24.0),
                    *keep_time,
                    "Change total number of frames",
                    ToggleId::Anim(T_KEEP_TIME),
                    th,
                );
            }
            AnimDialog::GoTo { .. } => {
                // measured: the label from 22 px, its box 104 px wide from 244, "(Frame)" after
                out.text(at(22.0, 57.0, 220.0, 26.0), "Frame number(T):".to_owned(), TEXT, th.text, Align::Left);
                value_field(out, at(244.0, 52.0, 104.0, 37.0), self.field(F_COUNT), FieldId::Anim(F_COUNT), typing, th);
                out.text(at(356.0, 57.0, 120.0, 26.0), "(Frame)".to_owned(), TEXT, th.text, Align::Left);
            }
            AnimDialog::Frames { change, preview } => {
                // measured: the label from 22 px, its box 96 px wide from 176 with its ">", the checks
                // Selected layers only and Split clip(D) under it, Preview under Cancel (ours has no
                // clips along its tracks to split: that one greyed)
                out.text(at(22.0, 57.0, 160.0, 26.0), "Number of frames:".to_owned(), TEXT, th.text, Align::Left);
                value_field(out, at(176.0, 52.0, 96.0, 36.0), self.field(F_COUNT), FieldId::Anim(F_COUNT), typing, th);
                out.icon(at(285.0, 57.0, 24.0, 26.0), Icon::ChevronRight, 14.0, th.text);
                for (x, y, on, text, id) in [
                    (19.0, 97.0, change.selected, "Selected layers only", T_SELECTED),
                    (333.0, 127.0, *preview, "Preview", T_PREVIEW),
                ] {
                    check(out, at(x, y, 22.0, 22.0), on, text, ToggleId::Anim(id), th);
                }
                let b = at(19.0, 127.0, 22.0, 22.0);
                out.rect(b, th.field);
                out.outline(b, th.button_rim, 1.0 / 1.5, 0.0);
                out.text(
                    R::new(b.right() + 4.0, b.y, 180.0, b.h),
                    "Split clip(D)".to_owned(),
                    TEXT,
                    th.text_disabled,
                    Align::Left,
                );
                out.hit(b, Hit::Act(Action::NotYet));
            }
            AnimDialog::Export { settings: x, kind, fps, .. } => export_form(out, r, x, *kind, *fps, th, typing),
            AnimDialog::Onion(o) => onion_form(out, r, o, th, typing),
            AnimDialog::Sequence { settings: x, kind, shown, .. } => sequence_form(out, r, x, *kind, shown, th, typing),
            AnimDialog::Assign { cels, name, .. } => {
                // the folder's cels to pick from, the name typed under them (a name no cel has yet
                // may be set: the official help)
                // measured: "Select layer:" ending 203 px in, the list 465 px wide from 211 and 51 to
                // 314, "Enter layer name(S):" with its box from 329 to 366 under it
                out.text(at(0.0, 57.0, 203.0, 26.0), "Select layer:".to_owned(), TEXT, th.text, Align::Right);
                let list = at(211.0, 51.0, 465.0, 263.0);
                out.rect(list, th.list);
                for (i, c) in cels.iter().enumerate().take(12) {
                    let line = R::new(list.x, list.y + 4.0 + i as f32 * 16.0, list.w, 16.0);
                    if c == name {
                        out.rect(line, th.chosen_row);
                    }
                    out.text(R::new(line.x + 4.0, line.y, line.w - 4.0, line.h), c.clone(), TEXT, th.text, Align::Left);
                    out.hit(line, Hit::Act(Action::Anim(AnimAction::AssignCelDialog)));
                    out.hit(line, Hit::Choice(ChoiceId::Anim(CEL_CHOICE)));
                }
                out.text(at(0.0, 334.0, 203.0, 26.0), "Enter layer name(S):".to_owned(), TEXT, th.text, Align::Right);
                value_field(out, at(211.0, 329.0, 465.0, 37.0), name.clone(), FieldId::Anim(F_CEL), typing, th);
            }
        }
    }
}

/// The frame rate row: its box and list button (measured: 96 px from 161, the list 36 px from 266).
fn fps_row(
    out: &mut Out,
    at: &dyn Fn(f32, f32, f32, f32) -> R,
    value: String,
    y: f32,
    typing: Option<FieldId>,
    th: &Theme,
) {
    out.text(at(0.0, y - 13.0, 152.0, 26.0), "Frame rate:".to_owned(), TEXT, th.text, Align::Right);
    value_field(out, at(161.0, y - 18.0, 96.0, 36.0), value, FieldId::Anim(F_FPS), typing, th);
    let list = at(266.0, y - 18.0, 36.0, 36.0);
    out.round(list, th.field, 2.0);
    out.icon(list, Icon::ChevronDown, 12.0, th.icon);
    out.hit(list, Hit::Choice(ChoiceId::Anim(FPS_CHOICE)));
}

fn frame(out: &mut Out, r: R, title: &str, th: &Theme) {
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    let (bar, _) = r.split_top(24.0);
    out.rect(bar, th.header);
    out.system_words(bar, title.to_owned(), TEXT, th.text_dim, Align::Centre);
    let close = R::new(bar.right() - 24.0, bar.y, 24.0, 24.0);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
}

fn button(out: &mut Out, b: R, label: &str, action: Action, chosen: bool, th: &Theme) {
    out.round(b, if chosen { th.default_button } else { th.field }, 2.0);
    out.outline(b, th.button_rim, 1.0 / 1.5, 2.0);
    out.text(b, label.to_owned(), TEXT, th.text, Align::Centre);
    out.hit(b, Hit::Act(action));
}

fn value_field(out: &mut Out, b: R, text: String, id: FieldId, typing: Option<FieldId>, th: &Theme) {
    out.rect(b, th.field);
    out.outline(b, th.button_rim, 1.0 / 1.5, 0.0);
    if typing != Some(id) {
        out.clip(b);
        out.text(R::new(b.x + 4.0, b.y, b.w - 6.0, b.h), text, TEXT, th.text, Align::Left);
        out.unclip();
    }
    out.hit(b, Hit::Field(id));
}

/// A field that can't be typed in now.
fn greyed_field(out: &mut Out, b: R, text: String, th: &Theme) {
    out.rect(b, th.field);
    out.text(R::new(b.x + 4.0, b.y, b.w - 6.0, b.h), text, TEXT, th.text_disabled, Align::Left);
}

fn check(out: &mut Out, b: R, on: bool, label: &str, id: ToggleId, th: &Theme) {
    out.rect(b, th.field);
    out.outline(b, th.button_rim, 1.0 / 1.5, 0.0);
    if on {
        out.icon(b, Icon::Check, 12.0, th.text);
    }
    out.text(R::new(b.right() + 4.0, b.y, 260.0, b.h), label.to_owned(), TEXT, th.text, Align::Left);
    // the box and its words take the press (no further: buttons may stand beside them)
    let words = super::build::text_width(label, TEXT);
    out.hit(R::new(b.x, b.y, b.w + 4.0 + words + 4.0, b.h), Hit::Toggle(id));
}

/// An export dialog's field `k`'s text.
fn export_field(x: &crate::animexport::AnimExport, k: u8) -> String {
    match k {
        F_OUT_WIDTH => x.width.to_string(),
        F_OUT_HEIGHT => x.height.to_string(),
        F_FROM => x.from.to_string(),
        F_TO => x.to.to_string(),
        F_RATE => x.fps.to_string(),
        F_LOOPS => x.loops.unwrap_or(1).to_string(),
        F_PREFIX => x.prefix.clone(),
        F_SUFFIX => x.suffix.clone(),
        F_SEPARATOR => x.separator.clone(),
        F_START_NUMBER => x.start.to_string(),
        _ => String::new(),
    }
}

/// An export dialog's field `k` typed (the sizes 1 to 7680 by 4320 at most: the movie's measured
/// limit, GUESS for the others; the frame rate 1 to 120; names without the characters a file name
/// can't hold).
fn set_export_field(x: &mut crate::animexport::AnimExport, k: u8, text: &str) {
    let clean = || {
        text.chars()
            .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
            .take(64)
            .collect::<String>()
    };
    match k {
        F_PREFIX => return x.prefix = clean(),
        F_SUFFIX => return x.suffix = clean(),
        F_SEPARATOR => return x.separator = clean(),
        _ => {}
    }
    let Some(v) = number(text) else { return };
    match k {
        F_OUT_WIDTH => x.width = v.clamp(1, 7680),
        F_OUT_HEIGHT => x.height = v.clamp(1, 4320),
        F_FROM => x.from = v.clamp(1, x.to.max(1)),
        F_TO => x.to = v.clamp(x.from.max(1), MAX_FRAMES),
        F_RATE => x.fps = v.clamp(MIN_FPS, MAX_FPS),
        F_LOOPS => {
            if x.loops.is_some() {
                x.loops = Some(v.clamp(1, 65535));
            }
        }
        F_START_NUMBER => x.start = v.min(99_999_999),
        _ => {}
    }
}

/// The GIF's, APNG's and movie's settings (measured rows: the size, the range, the frame rate,
/// the loops, the playback line, the options; the movie: its AVI versions, size, rate).
fn export_form(
    out: &mut Out,
    r: R,
    x: &crate::animexport::AnimExport,
    kind: super::FileKind,
    fps: u32,
    th: &Theme,
    typing: Option<FieldId>,
) {
    let u = |px: f32| px / 1.5;
    let at = |xx: f32, y: f32, w: f32, h: f32| R::new(r.x + u(xx), r.y + u(y), u(w), u(h));
    let label = |out: &mut Out, right: f32, y: f32, text: &str| {
        out.text(
            R::new(r.x + u(right) - 200.0, r.y + u(y) - 12.0, 200.0, 24.0),
            text.to_owned(),
            TEXT,
            th.text,
            Align::Right,
        );
    };
    let more =
        |out: &mut Out, xx: f32, y: f32| out.icon(at(xx, y - 18.0, 24.0, 36.0), Icon::ChevronRight, 14.0, th.text);
    let field = |out: &mut Out, xx: f32, y: f32, k: u8| {
        value_field(out, at(xx, y - 18.0, 104.0, 37.0), export_field(x, k), FieldId::Anim(k), typing, th);
    };
    let words = |out: &mut Out, xx: f32, y: f32, text: &str| {
        out.text(at(xx, y - 13.0, 300.0, 26.0), text.to_owned(), TEXT, th.text, Align::Left);
    };
    if kind == super::FileKind::Avi {
        // AVI 1.0 chosen; 2.0 not built; the info box (the format's limits, our words)
        out.ring(r.x + u(31.0), r.y + u(67.0), 6.0, th.icon, 1.0);
        out.disc(r.x + u(31.0), r.y + u(67.0), 3.5, th.text);
        words(out, 46.0, 67.0, "Export as AVI1.0(N)");
        out.ring(r.x + u(270.0), r.y + u(67.0), 6.0, th.icon_disabled, 1.0);
        out.text(at(286.0, 54.0, 300.0, 26.0), "Export as AVI2.0(D)".to_owned(), TEXT, th.text_disabled, Align::Left);
        label(out, 116.0, 160.0, "Width:");
        field(out, 123.0, 160.0, F_OUT_WIDTH);
        more(out, 238.0, 160.0);
        label(out, 116.0, 214.0, "Height:");
        field(out, 123.0, 214.0, F_OUT_HEIGHT);
        more(out, 238.0, 214.0);
        label(out, 183.0, 312.0, "Frame rate:");
        field(out, 191.0, 312.0, F_RATE);
        more(out, 306.0, 312.0);
        let info = at(18.0, 366.0, 735.0, 262.0);
        out.outline(info, th.separator, 1.0 / 1.5, 0.0);
        for (k, line) in [
            "Movies are written without compression, up to 2 GB.",
            "Their frames are whole pictures, 7680 x 4320 px at most.",
            "MP4 isn't available.",
        ]
        .iter()
        .enumerate()
        {
            out.text(at(93.0, 380.0 + 44.0 * k as f32, 640.0, 26.0), (*line).to_owned(), TEXT, th.text, Align::Left);
        }
        return;
    }
    label(out, 152.0, 70.0, "Width:");
    field(out, 161.0, 70.0, F_OUT_WIDTH);
    more(out, 279.0, 70.0);
    label(out, 385.0, 70.0, "Height:");
    field(out, 393.0, 70.0, F_OUT_HEIGHT);
    more(out, 511.0, 70.0);
    words(out, 551.0, 70.0, "px");
    label(out, 152.0, 115.0, "Export range:");
    field(out, 161.0, 115.0, F_FROM);
    more(out, 279.0, 115.0);
    words(out, 347.0, 115.0, "to");
    field(out, 393.0, 115.0, F_TO);
    more(out, 511.0, 115.0);
    words(out, 543.0, 115.0, "(Frame)");
    label(out, 152.0, 160.0, "Frame rate:");
    field(out, 161.0, 160.0, F_RATE);
    more(out, 279.0, 160.0);
    words(out, 318.0, 160.0, "fps");
    label(out, 152.0, 205.0, "Loop count:");
    let list = at(161.0, 187.0, 150.0, 37.0);
    out.round(list, th.field, 2.0);
    let loop_name = if x.loops.is_some() { "Number of loops" } else { "Unlimited" };
    out.text(R::new(list.x, list.y, list.w - 16.0, list.h), loop_name.to_owned(), TEXT * 0.92, th.text, Align::Centre);
    out.icon(R::new(list.right() - 16.0, list.y, 14.0, list.h), Icon::ChevronDown, 11.0, th.icon);
    out.hit(list, Hit::Choice(ChoiceId::Anim(LOOP_CHOICE)));
    if x.loops.is_some() {
        field(out, 327.0, 205.0, F_LOOPS);
        more(out, 444.0, 205.0);
        words(out, 484.0, 205.0, "Time(s)");
    }
    let (secs, n) = x.playback(fps);
    let line = format!("Playback time: {secs:.1} s ( Image number: {n} )");
    out.text(at(0.0, 245.0, r.w * 1.5 - 245.0, 26.0), line, TEXT, th.text, Align::Centre);
    let gif = kind == super::FileKind::Gif;
    let webp = kind == super::FileKind::WebpAnim;
    let group = at(
        18.0,
        288.0,
        584.0,
        if gif {
            98.0
        } else if webp {
            278.0
        } else {
            136.0
        },
    );
    out.outline(group, th.separator, 1.0 / 1.5, 0.0);
    out.text(at(35.0, 275.0, 200.0, 26.0), "Export options".to_owned(), TEXT, th.text, Align::Left);
    if gif {
        check(out, at(47.0, 313.0, 24.0, 24.0), x.dither, "Dithering", ToggleId::Anim(T_DITHER), th);
        check(
            out,
            at(47.0, 345.0, 24.0, 24.0),
            x.transparency,
            "Export transparency",
            ToggleId::Anim(T_TRANSPARENCY),
            th,
        );
    } else if webp {
        check(
            out,
            at(47.0, 313.0, 24.0, 24.0),
            x.transparency,
            "Export transparency",
            ToggleId::Anim(T_TRANSPARENCY),
            th,
        );
        // Compression method (measured: Prioritize quality chosen, Quality 100 greyed under it);
        // ours always lossless, so Prioritize file size isn't offered (greyed)
        out.outline(at(48.0, 369.0, 524.0, 167.0), th.separator, 1.0 / 1.5, 0.0);
        out.text(at(65.0, 356.0, 300.0, 26.0), "Compression method".to_owned(), TEXT, th.text, Align::Left);
        out.ring(r.x + u(89.0), r.y + u(408.0), 7.0, th.icon, 1.0);
        out.disc(r.x + u(89.0), r.y + u(408.0), 3.5, th.text);
        out.text(at(106.0, 395.0, 300.0, 26.0), "Prioritize quality".to_owned(), TEXT, th.text, Align::Left);
        out.ring(r.x + u(89.0), r.y + u(445.0), 7.0, th.icon_disabled, 1.0);
        out.text(at(106.0, 432.0, 300.0, 26.0), "Prioritize file size".to_owned(), TEXT, th.text_disabled, Align::Left);
        out.text(
            R::new(r.x + u(176.0) - 200.0, r.y + u(488.0) - 12.0, 200.0, 24.0),
            "Quality:".to_owned(),
            TEXT,
            th.text_disabled,
            Align::Right,
        );
        let q = at(191.0, 470.0, 98.0, 36.0);
        out.rect(q, th.field);
        out.text(R::new(q.x + 6.0, q.y, q.w - 6.0, q.h), "100".to_owned(), TEXT, th.text_disabled, Align::Left);
        out.icon(at(310.0, 470.0, 24.0, 36.0), Icon::ChevronRight, 14.0, th.icon_disabled);
    } else {
        for (y, on, text, id) in
            [(313.0, x.trim, "Delete blank spaces(R)", T_TRIM), (351.0, x.reduce, "Color reduction", T_REDUCE)]
        {
            check(out, at(47.0, y, 24.0, 24.0), on, text, ToggleId::Anim(id), th);
        }
    }
}

/// The image sequence's settings (measured: where it goes, the files' names, the picture format,
/// the size, the frames and their rate).
fn sequence_form(
    out: &mut Out,
    r: R,
    x: &crate::animexport::AnimExport,
    kind: super::FileKind,
    shown: &str,
    th: &Theme,
    typing: Option<FieldId>,
) {
    let u = |px: f32| px / 1.5;
    let at = |xx: f32, y: f32, w: f32, h: f32| R::new(r.x + u(xx), r.y + u(y), u(w), u(h));
    let label = |out: &mut Out, right: f32, y: f32, text: &str| {
        out.text(
            R::new(r.x + u(right) - 220.0, r.y + u(y) - 12.0, 220.0, 24.0),
            text.to_owned(),
            TEXT,
            th.text,
            Align::Right,
        );
    };
    let field = |out: &mut Out, b: R, k: u8| value_field(out, b, export_field(x, k), FieldId::Anim(k), typing, th);
    let heading = |out: &mut Out, y: f32, h: f32, text: &str| {
        out.outline(at(18.0, y, 607.0, h), th.separator, 1.0 / 1.5, 0.0);
        out.text(at(35.0, y - 13.0, 300.0, 26.0), text.to_owned(), TEXT, th.text, Align::Left);
    };
    label(out, 145.0, 70.0, "Preset:");
    let preset = at(153.0, 52.0, 352.0, 37.0);
    out.round(preset, th.field, 2.0);
    out.text(preset, "Custom".to_owned(), TEXT, th.text, Align::Centre);
    label(out, 145.0, 114.0, "Export to(F):");
    let to = at(153.0, 96.0, 397.0, 37.0);
    out.rect(to, th.field);
    out.text(R::new(to.x + 4.0, to.y, to.w - 6.0, to.h), shown.to_owned(), TEXT, th.text_dim, Align::Left);
    let pick = at(559.0, 96.0, 37.0, 37.0);
    out.round(pick, th.field, 2.0);
    out.icon(pick, Icon::Open, 14.0, th.icon);
    out.hit(pick, Hit::Act(Action::Anim(AnimAction::SequenceFolder)));
    heading(out, 146.0, 199.0, "File name settings");
    label(out, 190.0, 179.0, "File name:");
    let example = x.file_name(0, "");
    out.text(at(198.0, 166.0, 400.0, 26.0), example.trim_end_matches('.').to_owned(), TEXT, th.text, Align::Left);
    label(out, 190.0, 220.0, "File prefix(N):");
    field(out, at(198.0, 202.0, 352.0, 37.0), F_PREFIX);
    label(out, 190.0, 265.0, "File suffix(M):");
    field(out, at(198.0, 247.0, 352.0, 37.0), F_SUFFIX);
    label(out, 190.0, 310.0, "Separator:");
    field(out, at(198.0, 292.0, 112.0, 37.0), F_SEPARATOR);
    label(out, 430.0, 310.0, "Start number(C):");
    field(out, at(438.0, 292.0, 112.0, 37.0), F_START_NUMBER);
    heading(out, 373.0, 154.0, "Advanced Settings");
    label(out, 145.0, 410.0, "Type(I):");
    let types = at(153.0, 392.0, 239.0, 37.0);
    out.round(types, th.field, 2.0);
    let name = SEQUENCE_KINDS.iter().find(|(k, _)| *k == kind).map_or("", |(_, n)| n);
    out.text(R::new(types.x, types.y, types.w - 16.0, types.h), name.to_owned(), TEXT, th.text, Align::Centre);
    out.icon(R::new(types.right() - 16.0, types.y, 14.0, types.h), Icon::ChevronDown, 11.0, th.icon);
    out.hit(types, Hit::Choice(ChoiceId::Anim(SEQUENCE_KIND)));
    heading(out, 556.0, 150.0, "Size Settings");
    label(out, 145.0, 594.0, "Drawing area:");
    let area = at(153.0, 576.0, 397.0, 37.0);
    out.round(area, th.field, 2.0);
    out.text(area, "Output frame".to_owned(), TEXT, th.text, Align::Centre);
    label(out, 230.0, 639.0, "Width:");
    field(out, at(236.0, 621.0, 89.0, 37.0), F_OUT_WIDTH);
    label(out, 453.0, 639.0, "Height:");
    field(out, at(461.0, 621.0, 89.0, 37.0), F_OUT_HEIGHT);
    heading(out, 733.0, 120.0, "Frame export");
    field(out, at(101.0, 753.0, 104.0, 37.0), F_FROM);
    out.text(at(228.0, 758.0, 60.0, 26.0), "To".to_owned(), TEXT, th.text, Align::Left);
    field(out, at(334.0, 753.0, 104.0, 37.0), F_TO);
    out.text(at(445.0, 758.0, 100.0, 26.0), "(Frame)".to_owned(), TEXT, th.text, Align::Left);
    label(out, 190.0, 816.0, "Frame rate:");
    field(out, at(198.0, 798.0, 104.0, 37.0), F_RATE);
}

impl Ui {
    /// An animation dialog's OK: the exports ask the app to write (a file chosen already, or the
    /// sequence's pictures one by one into its folder); the others change the work.
    pub(crate) fn anim_ok(&mut self, e: &mut Editor, d: AnimDialog) {
        match d {
            AnimDialog::Export { settings, kind, name, location, .. } => {
                self.anim_export = Some(settings);
                self.asked_doc = Some(self.doc_id);
                self.requests.push(super::UiRequest::Save { name, kind, ask: false, location: Some(location) });
            }
            AnimDialog::Sequence { settings, kind, folder, fps, shown } => {
                let Some(folder) = folder else {
                    // where first (as the batch export asks); the dialog stays
                    self.dialog =
                        Some(Dialog::Anim(Box::new(AnimDialog::Sequence { settings, kind, folder: None, shown, fps })));
                    self.requests.push(super::UiRequest::ChooseFolder);
                    return;
                };
                let frames = settings.frames(fps);
                for k in 0..frames.len() {
                    let name = settings.file_name(k as u32, kind.extension());
                    self.requests.push(super::UiRequest::SaveInFolder { folder: folder.clone(), name, kind });
                }
                self.anim_queue = frames.into_iter().collect();
                self.anim_export = Some(settings);
            }
            other => {
                let made = matches!(other, AnimDialog::NewTimeline { .. });
                other.apply(e);
                if made {
                    self.timeline_up(e);
                }
            }
        }
    }

    /// A timeline was made: the palette it is worked on with shows (ours: one put away left nothing to see
    /// of it). Simple Mode has no palettes.
    pub(crate) fn timeline_up(&mut self, e: &mut Editor) {
        if !self.simple {
            self.show_palette(e, super::layout::Palette::Timeline);
        }
    }

    /// The canvas shown to be animated: its timeline shows, or a new one's settings.
    pub(crate) fn animate_shown(&mut self, e: &mut Editor) {
        if e.timeline().is_some() {
            self.timeline_up(e);
        } else {
            self.anim_act(e, AnimAction::NewTimelineDialog);
        }
    }

    /// Insert frame's and Delete frame's Preview: what the dialog says shown on the timeline while it is
    /// ticked, and taken back when it goes off or the dialog closes without OK.
    pub(crate) fn frames_sync(&mut self, e: &mut Editor) {
        let want = match &self.dialog {
            Some(Dialog::Anim(d)) => match &**d {
                AnimDialog::Frames { change, preview: true } => Some(*change),
                _ => None,
            },
            _ => None,
        };
        if want != self.frames_shown {
            e.frames_show(want);
            self.frames_shown = want;
        }
    }

    /// The sequence's folder chosen (its dialog open): kept in it; whether it was the sequence's.
    pub(crate) fn anim_folder_chosen(&mut self, _e: &Editor, location: &str, shown: &str) -> bool {
        let Some(Dialog::Anim(d)) = self.dialog.as_mut() else { return false };
        let AnimDialog::Sequence { folder, shown: s, .. } = &mut **d else { return false };
        *folder = Some(location.to_owned());
        *s = shown.to_owned();
        self.bump();
        true
    }

    /// One of the sequence's pictures was written (or not): when the last is, it says so (our
    /// words); whether it was the sequence's.
    pub(crate) fn anim_sequence_saved(&mut self, ok: bool) -> bool {
        if self.anim_export.as_ref().is_none_or(|x| x.format != crate::animexport::AnimFormat::Sequence) {
            return false;
        }
        if !ok {
            self.anim_queue.clear();
        }
        if self.anim_queue.is_empty() {
            self.anim_export = None;
            if ok {
                self.dialog = Some(Dialog::Message("The image sequence is written.".to_owned()));
            }
            self.bump();
        }
        true
    }

    /// The file the app writes for an animation export of `kind` (none: not one).
    pub(crate) fn anim_file(&mut self, e: &Editor, kind: super::FileKind) -> Option<super::MakingInto> {
        let x = self.anim_export.clone()?;
        if x.format == crate::animexport::AnimFormat::Sequence {
            let frame = self.anim_queue.pop_front()?;
            let doc = e.document().clone();
            return Some(Box::new(move |out| {
                let bytes = crate::animexport::frame_file(&doc, &x, frame, kind)?;
                out.write_all(&bytes).map_err(|e| e.to_string())
            }));
        }
        anim_format(kind)?;
        let doc = e.document().clone();
        Some(Box::new(move |out| crate::animexport::write_file(&doc, &x, out)))
    }
}

impl AnimDialog {
    /// The onion skin settings' colour of the cels before (or after) set (from its well).
    pub fn set_onion_colour(&mut self, before: bool, rgb: u32) {
        if let AnimDialog::Onion(o) = self {
            let c = craftstudiopaint_engine::colour::Rgba::from_rgb_hex(rgb & 0xFF_FFFF);
            if before {
                o.before_colour = c;
            } else {
                o.after_colour = c;
            }
        }
    }
}

/// Onion skin settings (measured: Number of skins with the cels before and after, View Settings
/// with the colour mode, the two colours and the opacity's start and step).
fn onion_form(
    out: &mut Out,
    r: R,
    o: &craftstudiopaint_engine::animation::OnionSkin,
    th: &Theme,
    typing: Option<FieldId>,
) {
    let u = |px: f32| px / 1.5;
    let at = |xx: f32, y: f32, w: f32, h: f32| R::new(r.x + u(xx), r.y + u(y), u(w), u(h));
    let label = |out: &mut Out, right: f32, y: f32, text: &str| {
        out.text(
            R::new(r.x + u(right) - 220.0, r.y + u(y) - 12.0, 220.0, 24.0),
            text.to_owned(),
            TEXT,
            th.text,
            Align::Right,
        );
    };
    let words = |out: &mut Out, xx: f32, y: f32, text: &str| {
        out.text(at(xx, y - 13.0, 200.0, 26.0), text.to_owned(), TEXT, th.text, Align::Left);
    };
    let more =
        |out: &mut Out, xx: f32, y: f32| out.icon(at(xx, y - 18.0, 24.0, 36.0), Icon::ChevronRight, 14.0, th.text);
    let ok_x = 453.0;
    button(out, at(ok_x, 51.0, 128.0, 37.0), "OK", Action::DialogOk, true, th);
    button(out, at(ok_x, 96.0, 128.0, 37.0), "Cancel", Action::DialogCancel, false, th);
    out.outline(at(18.0, 63.0, 420.0, 122.0), th.separator, 1.0 / 1.5, 0.0);
    words(out, 35.0, 63.0, "Number of skins");
    label(out, 168.0, 100.0, "Previous frame:");
    value_field(out, at(176.0, 82.0, 60.0, 37.0), o.before.to_string(), FieldId::Anim(F_BEFORE), typing, th);
    more(out, 250.0, 100.0);
    words(out, 288.0, 100.0, "cels");
    label(out, 168.0, 145.0, "Next frame:");
    value_field(out, at(176.0, 127.0, 60.0, 37.0), o.after.to_string(), FieldId::Anim(F_AFTER), typing, th);
    more(out, 250.0, 145.0);
    words(out, 288.0, 145.0, "cels");
    out.outline(at(18.0, 212.0, 420.0, 296.0), th.separator, 1.0 / 1.5, 0.0);
    words(out, 35.0, 212.0, "View Settings");
    label(out, 168.0, 250.0, "Color mode:");
    let mode = at(176.0, 232.0, 164.0, 37.0);
    out.round(mode, th.field, 2.0);
    let name = ONION_MODES
        .get(usize::from(o.mode == craftstudiopaint_engine::animation::OnionColour::Colour))
        .copied()
        .unwrap_or("");
    out.text(R::new(mode.x, mode.y, mode.w - 16.0, mode.h), name.to_owned(), TEXT, th.text, Align::Centre);
    out.icon(R::new(mode.right() - 16.0, mode.y, 14.0, mode.h), Icon::ChevronDown, 11.0, th.icon);
    out.hit(mode, Hit::Choice(ChoiceId::Anim(ONION_MODE)));
    for (y, text, c, before) in
        [(295.0, "Previous frame(C):", o.before_colour, true), (340.0, "Next frame(L):", o.after_colour, false)]
    {
        label(out, 290.0, y, text);
        let well = at(296.0, y - 19.0, 120.0, 38.0);
        out.rect(well, th.field);
        out.rect(well.inset(u(6.0)), c.clamped().rgb_hex());
        out.hit(well, Hit::Act(Action::Anim(AnimAction::OnionColour(before))));
    }
    check(
        out,
        at(34.0, 367.0, 24.0, 24.0),
        o.use_opacity,
        "Specify opacity level",
        ToggleId::Anim(T_ONION_OPACITY),
        th,
    );
    label(out, 183.0, 422.0, "Start:");
    value_field(out, at(191.0, 404.0, 60.0, 37.0), o.start.to_string(), FieldId::Anim(F_START_OPACITY), typing, th);
    more(out, 265.0, 422.0);
    words(out, 303.0, 422.0, "%");
    label(out, 183.0, 467.0, "Step opacity:");
    value_field(out, at(191.0, 449.0, 60.0, 37.0), o.step.to_string(), FieldId::Anim(F_STEP_OPACITY), typing, th);
    more(out, 265.0, 467.0);
    words(out, 303.0, 467.0, "%");
}

// ---- New's animation work ----

/// New's animation work's size (measured: 1359 x 1297 px at 150 %).
pub const NEW_ANIMATION_SIZE: (f32, f32) = (1359.0 / 1.5, 1297.0 / 1.5);
/// Its form's top and foot, 150 % pixels from the dialog's top.
const NEW_WORK: (f32, f32) = (270.0, 1236.0);

/// The form's height and as much of it as shows in a dialog `h` units tall.
pub(crate) fn new_work_scroll(h: f32) -> (f32, f32) {
    let all = (NEW_WORK.1 - NEW_WORK.0) / 1.5;
    (all, (all - (NEW_ANIMATION_SIZE.1 - h).max(0.0)).max(0.0))
}

/// The preset list's names (measured), Custom last.
pub fn preset_names() -> Vec<String> {
    ANIMATION_PRESETS.iter().map(|p| p.0.to_owned()).chain(std::iter::once("Custom".to_owned())).collect()
}

/// The preset the work's numbers match (Custom: none).
pub fn preset_of(w: &AnimationWork) -> Option<usize> {
    // the one picked, while its numbers stand (a number typed makes it Custom)
    w.preset.filter(|i| {
        ANIMATION_PRESETS.get(*i).is_some_and(|(_, pw, ph, dpi, blank)| {
            (w.width, w.height, w.dpi) == (*pw, *ph, *dpi)
                && w.blank == if *blank { preset_blank(*pw, *ph) } else { [0; 4] }
        })
    })
}

/// A preset chosen.
pub fn set_preset(w: &mut AnimationWork, i: usize) {
    if let Some((_, pw, ph, dpi, blank)) = ANIMATION_PRESETS.get(i) {
        w.width = *pw;
        w.height = *ph;
        w.dpi = *dpi;
        w.blank = if *blank { preset_blank(*pw, *ph) } else { [0; 4] };
        w.preset = Some(i);
    }
}

/// New's animation field `k`'s text.
pub fn work_field(w: &AnimationWork, k: u8) -> Option<String> {
    Some(match k {
        F_OUT_W => w.width.to_string(),
        F_OUT_H => w.height.to_string(),
        F_DPI => w.dpi.to_string(),
        F_NAME => w.timeline_name(),
        F_FPS => w.fps.to_string(),
        F_FRAMES => w.frames.to_string(),
        F_SCENE => w.scene.to_string(),
        F_SHOT => w.shot.to_string(),
        F_DIVISION => w.division.to_string(),
        k if (F_BLANK..F_BLANK + 4).contains(&k) => w.blank.get(usize::from(k - F_BLANK))?.to_string(),
        _ => return None,
    })
}

/// New's animation field `k` typed.
pub fn set_work_field(w: &mut AnimationWork, k: u8, text: &str) {
    if k == F_NAME {
        w.timeline = text.chars().filter(|c| !c.is_control()).take(64).collect();
        return;
    }
    let Some(v) = number(text) else { return };
    match k {
        F_OUT_W => w.width = v.clamp(1, 30_000),
        F_OUT_H => w.height = v.clamp(1, 30_000),
        F_DPI => w.dpi = v.clamp(1, 10_000),
        F_FPS => w.fps = v.clamp(MIN_FPS, MAX_FPS),
        F_FRAMES => w.frames = v.clamp(1, MAX_FRAMES),
        F_SCENE => w.scene = v.min(9999),
        F_SHOT => w.shot = v.min(9999),
        F_DIVISION => w.division = v.clamp(1, 999),
        k if (F_BLANK..F_BLANK + 4).contains(&k) => {
            if let Some(b) = w.blank.get_mut(usize::from(k - F_BLANK)) {
                *b = v.min(30_000);
            }
        }
        _ => {}
    }
}

/// New's animation fields' text: an animation's, or the animated illustration's.
pub fn new_field(n: &super::dialog::NewCanvas, k: u8) -> Option<String> {
    match &n.animation {
        Some(w) => work_field(w, k),
        None => (k == F_CELS).then(|| n.illustrated.cels.to_string()),
    }
}

/// New's animation field `k` typed.
pub fn set_new_field(n: &mut super::dialog::NewCanvas, k: u8, text: &str) {
    match n.animation.as_mut() {
        Some(w) => set_work_field(w, k, text),
        None if k == F_CELS => {
            if let Some(v) = number(text) {
                n.illustrated.cels = v.clamp(1, MOST_CELS);
            }
        }
        None => {}
    }
}

/// New's animation checks pressed.
pub fn toggle_new(n: &mut super::dialog::NewCanvas, k: u8) {
    match (k, n.animation.as_mut()) {
        (T_ILLUSTRATED, None) => n.illustrated.on = !n.illustrated.on,
        (T_AUTO_NAME, Some(w)) => w.auto_name = !w.auto_name,
        (T_AUTO_FILE, Some(w)) => w.auto_file = !w.auto_file,
        _ => {}
    }
}

/// The numbers of cels the animated illustration's list offers, by how long they play at `fps` (the
/// official help: its list goes by the playback time; GUESS: these times), the most last.
pub fn cel_counts(fps: u32) -> Vec<u32> {
    let mut counts: Vec<u32> = [0.5, 1.0, 1.5, 2.0, 3.0]
        .map(|s: f64| AnimatedIllustration::cels_for(s, fps))
        .into_iter()
        .filter(|c| (1..MOST_CELS).contains(c))
        .collect();
    counts.push(MOST_CELS);
    counts.dedup();
    counts
}

/// A line of that list.
pub fn cel_count_name(cels: u32, fps: u32) -> String {
    format!("{cels} ({:.1} seconds)", AnimatedIllustration { on: true, cels, fps }.seconds())
}

/// The New dialog with the animation kind chosen (measured: 1359 x 1297 px at 150 %): the project
/// row with the animation lit, the file name, the preset list (the animation presets) and the unit
/// (px), the work's form, Record timelapse at the foot, OK and Cancel at the top right.
pub fn draw_new(
    out: &mut Out,
    r: R,
    n: &super::dialog::NewCanvas,
    w: &AnimationWork,
    th: &Theme,
    typing: Option<FieldId>,
) {
    // (with Add to presets open the field typed is its name)
    let typing = typing.filter(|_| n.user.add.is_none());
    let u = |px: f32| px / 1.5;
    let at = |x: f32, y: f32, ww: f32, h: f32| R::new(r.x + u(x), r.y + u(y), u(ww), u(h));
    frame(out, r, "New", th);
    button(out, at(1216.0, 51.0, 119.0, 37.0), "OK", Action::DialogOk, true, th);
    button(out, at(1216.0, 96.0, 119.0, 37.0), "Cancel", Action::DialogCancel, false, th);
    let label = |out: &mut Out, right: f32, y: f32, text: &str| {
        out.text(
            R::new(r.x + u(right) - 200.0, r.y + u(y) - 12.0, 200.0, 24.0),
            text.to_owned(),
            TEXT,
            th.text,
            Align::Right,
        );
    };
    // the project kinds: the animation lit; the illustration, the comic and the animation take a press
    label(out, 127.0, 88.0, "Project:");
    let strip = at(152.0, 51.0, 405.0, 75.0);
    out.rect(strip, th.field);
    out.outline(strip, th.button_rim, 1.0 / 1.5, 0.0);
    for (k, icon) in super::dialog::NEW_KINDS.iter().enumerate() {
        let b = at(153.0 + 64.0 * k as f32, 52.0, 64.0, 73.0);
        let lit = k == 5;
        if lit {
            out.rect(b, th.default_button);
        }
        let live = k == 0 || k == 2 || k == 5;
        out.icon(
            b,
            *icon,
            26.0,
            if lit {
                th.text_chosen
            } else if live {
                th.icon
            } else {
                th.icon_disabled
            },
        );
        if live {
            // the comic: a work of many pages (`ui::story`)
            let a = if k == 2 {
                Action::Story(super::story::StoryAction::Kind(2))
            } else {
                Action::Anim(AnimAction::NewKind(k as u8))
            };
            out.hit(b, Hit::Act(a));
        }
    }
    label(out, 127.0, 153.0, "File name:");
    // (GUESS: a name set by the scene and shot is shown greyed, and isn't typed over)
    let name = at(143.0, 134.0, 1012.0, 37.0);
    if w.auto_file {
        greyed_field(out, name, n.file_name(), th);
    } else {
        value_field(out, name, n.name.clone(), FieldId::DialogName, typing, th);
    }
    label(out, 127.0, 243.0, "Preset:");
    let preset = at(143.0, 224.0, 906.0, 38.0);
    out.round(preset, th.field, 2.0);
    let shown = n.work_presets().into_iter().nth(n.shown_work()).unwrap_or_default();
    out.text(R::new(preset.x, preset.y, preset.w - 20.0, preset.h), shown, TEXT, th.text, Align::Centre);
    out.icon(R::new(preset.right() - 20.0, preset.y, 18.0, preset.h), Icon::ChevronDown, 12.0, th.icon);
    out.hit(preset, Hit::Choice(ChoiceId::NewPreset));
    // Add to presets, and the delete button (lit while the box names a preset added)
    let added = n.shown_user().is_some();
    for (x, icon, k, live) in
        [(1058.0, Icon::Save, super::new_presets::ADD, true), (1104.0, Icon::Delete, super::new_presets::DELETE, added)]
    {
        let b = at(x, 224.0, 37.0, 38.0);
        out.round(b, th.field, 2.0);
        out.icon(b, icon, 14.0, if live { th.icon } else { th.icon_disabled });
        if live {
            out.hit(b, Hit::Toggle(ToggleId::NewPreset(k)));
        }
    }
    label(out, 1253.0, 243.0, "Unit:");
    let unit = at(1262.0, 224.0, 74.0, 38.0);
    out.round(unit, th.field, 2.0);
    out.text(unit, "px".to_owned(), TEXT, th.text, Align::Centre);
    // on a screen lower than the dialog the form scrolls, and what is under it stays in the dialog
    let low = (NEW_ANIMATION_SIZE.1 - r.h).max(0.0);
    let at = |x: f32, y: f32, ww: f32, h: f32| R::new(r.x + u(x), r.y + u(y) - low, u(ww), u(h));
    let (_, view) = new_work_scroll(r.h);
    let form = R::new(r.x, r.y + u(NEW_WORK.0), r.w, view);
    if low > 0.0 {
        out.hit(form, Hit::Scroll(super::ScrollId::StoryDialog));
    }
    out.clip(form);
    draw_work(out, R::new(r.x, r.y - if low > 0.0 { n.scroll } else { 0.0 }, r.w, r.h), w, th, typing);
    out.unclip();
    out.text(at(23.0, 1252.0, 300.0, 26.0), "Record timelapse:".to_owned(), TEXT, th.text, Align::Left);
    let lapse = at(338.0, 1249.0, 269.0, 30.0);
    out.round(lapse, th.field, 2.0);
    let shown = super::dialog::NEW_TIMELAPSE.get(n.timelapse).copied().unwrap_or("Off");
    out.text(lapse, shown.to_owned(), TEXT, th.text, Align::Centre);
    out.icon(R::new(lapse.right() - 20.0, lapse.y, 18.0, lapse.h), Icon::ChevronDown, 12.0, th.icon);
    out.hit(lapse, Hit::Choice(ChoiceId::NewTimelapse));
}

/// New's form for an animation work in `r` (the dialog), under the project row and the file name
/// and preset rows the dialog draws (measured: the output frame's block at the left with its
/// picture, the blank space under it; the story's and the timeline's at the right).
pub fn draw_work(out: &mut Out, r: R, w: &AnimationWork, th: &Theme, typing: Option<FieldId>) {
    let u = |px: f32| px / 1.5;
    let at = |x: f32, y: f32, ww: f32, h: f32| R::new(r.x + u(x), r.y + u(y), u(ww), u(h));
    let label = |out: &mut Out, right: f32, y: f32, text: &str, live: bool| {
        out.text(
            R::new(r.x + u(right) - 260.0, r.y + u(y) - 12.0, 260.0, 24.0),
            text.to_owned(),
            TEXT,
            if live { th.text } else { th.text_disabled },
            Align::Right,
        );
    };
    let heading = |out: &mut Out, x: f32, y: f32, right: f32, text: &str| {
        out.text(
            R::new(r.x + u(x), r.y + u(y) - 12.0, 300.0, 24.0),
            text.to_owned(),
            TEXT * 0.92,
            th.text,
            Align::Left,
        );
        let after = super::build::text_width(text, TEXT * 0.92) + 6.0;
        out.hline(r.x + u(x) + after, r.x + u(right), r.y + u(y), th.separator);
    };
    let field = |out: &mut Out, b: R, k: u8, live: bool| {
        if live {
            value_field(out, b, work_field(w, k).unwrap_or_default(), FieldId::Anim(k), typing, th);
        } else {
            greyed_field(out, b, work_field(w, k).unwrap_or_default(), th);
        }
    };
    let more = |out: &mut Out, x: f32, y: f32| out.icon(at(x, y, 24.0, 36.0), Icon::ChevronRight, 14.0, th.text);
    // the blocks' grounds (measured: the left block 23-659 px, the right 688-1316, from 270 down)
    out.rect(at(23.0, 270.0, 1301.0, 966.0), th.list);
    // the output frame (measured rows 70, 115 and 160 px into the block: Width, Height, Resolution)
    heading(out, 32.0, 289.0, 658.0, "Size of output frame");
    for (k, (name, id, y)) in
        [("Width:", F_OUT_W, 324.0), ("Height:", F_OUT_H, 369.0), ("Resolution:", F_DPI, 414.0)].into_iter().enumerate()
    {
        label(out, 182.0, y, name, true);
        field(out, at(190.0, y - 18.0, 96.0, 36.0), id, true);
        if k < 2 {
            more(out, 300.0, y - 18.0);
        }
    }
    // the frame's picture: the canvas white, the output frame's line blue (measured)
    let pic = at(374.0, 317.0, 273.0, 204.0);
    out.rect(pic, 0xFFFFFF);
    let (cw, ch) = w.canvas();
    let s = ((pic.w - 8.0) / cw as f32).min((pic.h - 8.0) / ch as f32);
    let shown = pic.centred(cw as f32 * s, ch as f32 * s);
    let [top, _, left, _] = w.blank;
    let inner = R::new(shown.x + left as f32 * s, shown.y + top as f32 * s, w.width as f32 * s, w.height as f32 * s);
    out.outline(inner, 0x0000FF, 1.0, 0.0);
    // Animation frame settings (measured: ticked; title-safe area and overflow frame off, not built)
    heading(out, 60.0, 559.0, 658.0, "Animation frame settings");
    check_off(out, at(33.0, 548.0, 22.0, 22.0), true, th);
    for (y, text) in [(599.0, "Title-safe area(M)"), (726.0, "Overflow frame(D)")] {
        check_off(out, at(47.0, y - 11.0, 22.0, 22.0), false, th);
        out.text(at(75.0, y - 13.0, 300.0, 26.0), text.to_owned(), TEXT, th.text_disabled, Align::Left);
    }
    // the blank space (measured: Top and Bottom at the left, Left and Right beside them)
    heading(out, 64.0, 989.0, 481.0, "Blank space");
    for (k, (name, x_label, x_box, y)) in [
        ("Top:", 196.0, 205.0, 1026.0),
        ("Bottom:", 196.0, 205.0, 1071.0),
        ("Left:", 496.0, 505.0, 1026.0),
        ("Right:", 496.0, 505.0, 1071.0),
    ]
    .into_iter()
    .enumerate()
    {
        label(out, x_label, y, name, true);
        field(out, at(x_box, y - 18.0, 96.0, 36.0), F_BLANK + k as u8, true);
        more(out, x_box + 114.0, y - 18.0);
    }
    // the story's settings (not built but for the file's name by scene and shot: shown greyed as measured)
    heading(out, 689.0, 289.0, 1308.0, "Story Information");
    label(out, 876.0, 325.0, "Story name:", false);
    out.rect(at(884.0, 307.0, 288.0, 36.0), th.field);
    // the lists and box beside them (measured places; greyed with them)
    let greyed_list = |out: &mut Out, b: R, text: &str| {
        out.round(b, th.field, 2.0);
        out.text(R::new(b.x, b.y, b.w - 18.0, b.h), text.to_owned(), TEXT, th.text_disabled, Align::Centre);
        out.icon(R::new(b.right() - 18.0, b.y, 16.0, b.h), Icon::ChevronDown, 12.0, th.icon_disabled);
        out.hit(b, Hit::Act(Action::NotYet));
    };
    greyed_list(out, at(1184.0, 307.0, 130.0, 36.0), "Bottom left");
    out.rect(at(884.0, 352.0, 60.0, 36.0), th.field);
    out.text(at(890.0, 352.0, 50.0, 36.0), "1".to_owned(), TEXT, th.text_disabled, Align::Left);
    greyed_list(out, at(952.0, 397.0, 362.0, 36.0), "C- + Scenes + Shots");
    check_off(out, at(690.0, 358.0, 22.0, 22.0), true, th);
    out.text(at(717.0, 356.0, 200.0, 26.0), "Number of stories".to_owned(), TEXT, th.text_disabled, Align::Left);
    let auto_file = ToggleId::Anim(T_AUTO_FILE);
    check(out, at(690.0, 403.0, 22.0, 22.0), w.auto_file, "Set file name automatically", auto_file, th);
    check_off(out, at(690.0, 448.0, 22.0, 22.0), false, th);
    out.text(
        at(717.0, 446.0, 260.0, 26.0),
        "Manage files using folders".to_owned(),
        TEXT,
        th.text_disabled,
        Align::Left,
    );
    // the timeline (measured rows from 534 px, 45 apart)
    heading(out, 689.0, 497.0, 1308.0, "Timeline");
    label(out, 884.0, 534.0, "Timeline name:", true);
    field(out, at(892.0, 516.0, 370.0, 36.0), F_NAME, !w.auto_name);
    label(out, 884.0, 579.0, "Frame rate:", true);
    field(out, at(892.0, 561.0, 96.0, 36.0), F_FPS, true);
    let list = at(997.0, 561.0, 36.0, 36.0);
    out.round(list, th.field, 2.0);
    out.icon(list, Icon::ChevronDown, 12.0, th.icon);
    out.hit(list, Hit::Choice(ChoiceId::Anim(NEW_FPS)));
    for (name, id, y) in [
        ("Playback time:", F_FRAMES, 624.0),
        ("Scene number:", F_SCENE, 669.0),
        ("Shot number:", F_SHOT, 714.0),
        ("Division line:", F_DIVISION, 759.0),
    ] {
        label(out, 884.0, y, name, true);
        field(out, at(892.0, y - 18.0, 96.0, 36.0), id, true);
        more(out, 1003.0, y - 18.0);
    }
    // the frame numbering (measured: "Frame number (from 1)"; the others not built)
    let numbering = at(1079.0, 606.0, 236.0, 36.0);
    out.round(numbering, th.field, 2.0);
    out.text(
        R::new(numbering.x, numbering.y, numbering.w - 18.0, numbering.h),
        "Frame number (from 1)".to_owned(),
        TEXT,
        th.text,
        Align::Centre,
    );
    out.icon(R::new(numbering.right() - 18.0, numbering.y, 16.0, numbering.h), Icon::ChevronDown, 12.0, th.icon);
    // Set timeline name automatically (measured under Division line, its naming list beside it: the
    // list's other ways not built: greyed)
    let auto_name = ToggleId::Anim(T_AUTO_NAME);
    check(out, at(704.0, 791.0, 22.0, 22.0), w.auto_name, "Set timeline name automatically", auto_name, th);
    greyed_list(out, at(1006.0, 785.0, 308.0, 36.0), "C- + Scenes + Shots");
    label(out, 884.0, 849.0, "Image interpolation:", false);
    let interp = at(892.0, 831.0, 329.0, 36.0);
    out.round(interp, th.field, 2.0);
    out.text(interp, "Smooth edges (bilinear)".to_owned(), TEXT, th.text_disabled, Align::Centre);
    heading(out, 689.0, 901.0, 1308.0, "Template");
    for (y, text) in [(931.0, "Shot template(U)"), (1066.0, "Cel template")] {
        check_off(out, at(704.0, y - 11.0, 22.0, 22.0), false, th);
        out.text(at(732.0, y - 13.0, 300.0, 26.0), text.to_owned(), TEXT, th.text_disabled, Align::Left);
    }
}

fn check_off(out: &mut Out, b: R, on: bool, th: &Theme) {
    out.rect(b, th.field);
    if on {
        out.icon(b, Icon::Check, 11.0, th.text_disabled);
    }
    out.hit(b, Hit::Act(Action::NotYet));
}

// ---- what the interface does with them ----

impl Ui {
    /// An animation command from a button, a menu line or a key.
    pub(crate) fn anim_act(&mut self, e: &mut Editor, a: AnimAction) {
        let now = self.clock;
        match a {
            AnimAction::TimelinePalette => {
                self.toggle_palette(e, super::layout::Palette::Timeline);
                self.sync_viewport(e);
            }
            AnimAction::NewFolder => {
                e.new_animation_folder();
            }
            AnimAction::NewCel => {
                e.new_animation_cel();
            }
            AnimAction::AssignCelDialog => {
                let (Some(folder), Some(frame)) = (e.chosen_anim_folder(), e.current_frame()) else { return };
                let cels: Vec<String> = e
                    .document()
                    .layer(folder)
                    .map(|f| f.children.iter().map(|l| l.name.clone()).collect())
                    .unwrap_or_default();
                // measured: no cel picked, the name's box empty
                self.dialog =
                    Some(Dialog::Anim(Box::new(AnimDialog::Assign { folder, frame, cels, name: String::new() })));
            }
            AnimAction::RemoveCel => {
                e.remove_assigned_cel();
            }
            AnimAction::PlayStop => {
                e.toggle_play(now);
            }
            AnimAction::PlaySetting(k) => {
                let mut s = e.play_settings();
                match k {
                    0 => s.real_time = true,
                    1 => s.real_time = false,
                    2 => s.looped = !s.looped,
                    3 => s.render_camera = !s.render_camera,
                    4 => s.render_first = !s.render_first,
                    5 => s.speed = true,
                    _ => s.speed = false,
                }
                e.set_play_settings(s);
            }
            AnimAction::GoStart => {
                e.go_to_start();
            }
            AnimAction::GoEnd => {
                e.go_to_end();
            }
            AnimAction::GoPrevious => {
                e.go_to_previous_frame();
            }
            AnimAction::GoNext => {
                e.go_to_next_frame();
            }
            AnimAction::GoToDialog => {
                let frame = e.current_frame().unwrap_or(0) + 1;
                self.dialog = Some(Dialog::Anim(Box::new(AnimDialog::GoTo { frame })));
            }
            AnimAction::EnableTimeline => {
                let on = e.animation().is_some_and(|a| a.enabled);
                e.set_timeline_enabled(!on);
            }
            AnimAction::NewTimelineDialog => {
                let n = e.animation().map_or(0, |a| a.timelines.len()) + 1;
                let (fps, frames) = e.timeline().map_or((30, 120), |t| (t.fps, t.end.saturating_sub(t.start).max(1)));
                self.dialog = Some(Dialog::Anim(Box::new(AnimDialog::NewTimeline {
                    name: format!("Timeline {n}"),
                    fps,
                    frames,
                    scene: 1,
                    shot: 1,
                    division: 6,
                })));
            }
            AnimAction::PreviousTimeline => {
                e.step_timeline(false);
            }
            AnimAction::NextTimeline => {
                e.step_timeline(true);
            }
            AnimAction::SettingsDialog => {
                let Some(t) = e.timeline() else { return };
                self.dialog = Some(Dialog::Anim(Box::new(AnimDialog::Settings {
                    name: t.name.clone(),
                    start: t.start + 1,
                    end: t.end + 1,
                    division: t.division,
                    scene: t.scene,
                    shot: t.shot,
                })));
            }
            AnimAction::FrameRateDialog => {
                let Some(t) = e.timeline() else { return };
                self.dialog = Some(Dialog::Anim(Box::new(AnimDialog::FrameRate { fps: t.fps, keep_time: false })));
            }
            AnimAction::InsertFramesDialog | AnimAction::DeleteFramesDialog => {
                let insert = a == AnimAction::InsertFramesDialog;
                let change = FramesChange { insert, count: 1, selected: false };
                self.dialog = Some(Dialog::Anim(Box::new(AnimDialog::Frames { change, preview: false })));
            }
            AnimAction::RenameTimelineOrder => {
                e.rename_cels_in_timeline_order();
            }
            AnimAction::RenameLayerOrder => {
                e.rename_cels_in_layer_order();
            }
            AnimAction::SelectPreviousCel => {
                e.select_cel(false);
            }
            AnimAction::SelectNextCel => {
                e.select_cel(true);
            }
            AnimAction::FirstDisplayed => {
                e.set_range_edge(true);
            }
            AnimAction::LastDisplayed => {
                e.set_range_edge(false);
            }
            AnimAction::EditedCelOnly | AnimAction::Onion => {
                // round 2's onion skin and edited cel only: the switches kept with the work
                e.toggle_anim_view(a == AnimAction::Onion);
            }
            AnimAction::ZoomIn | AnimAction::ZoomOut => {
                self.timeline.zoom_by(if a == AnimAction::ZoomIn { 1 } else { -1 });
            }
            AnimAction::LightTable(k) => match k {
                0 | 1 => {
                    e.toggle_light_table(k == 1);
                }
                2 => {
                    e.register_light();
                }
                _ => {
                    e.deregister_light();
                }
            },
            AnimAction::ToggleKeyframes => {
                e.toggle_keyframes();
            }
            AnimAction::AddKeyframe => {
                e.add_keyframe();
            }
            AnimAction::KeyInterp(k) => self.choose_key_interp(e, usize::from(k)),
            AnimAction::EditKeyed => {
                e.toggle_key_editing();
            }
            AnimAction::DeleteKeyframe => {
                e.delete_keyframe();
            }
            AnimAction::DeleteKeyframes => {
                e.delete_all_keyframes();
            }
            AnimAction::PreviousKey => {
                e.go_to_key(false);
            }
            AnimAction::NextKey => {
                e.go_to_key(true);
            }
            AnimAction::OnionDialog => {
                let Some(o) = e.animation().map(|a| a.onion) else { return };
                self.dialog = Some(Dialog::Anim(Box::new(AnimDialog::Onion(o))));
            }
            AnimAction::OnionColour(before) => {
                if let Some(Dialog::Anim(d)) = self.dialog.take() {
                    let start = match &*d {
                        AnimDialog::Onion(o) => {
                            if before { o.before_colour } else { o.after_colour }.clamped().rgb_hex()
                        }
                        _ => 0,
                    };
                    self.dialog = Some(Dialog::ColourPick(Box::new(super::dialog::ColourPick::new(
                        start,
                        super::dialog::ColourTarget::Onion(before),
                        Some(Box::new(Dialog::Anim(d))),
                    ))));
                }
            }
            AnimAction::ExportSequence => {
                let settings =
                    crate::animexport::AnimExport::first(crate::animexport::AnimFormat::Sequence, e.document());
                let fps = e.timeline().map_or(30, |t| t.fps);
                self.dialog = Some(Dialog::Anim(Box::new(AnimDialog::Sequence {
                    settings,
                    kind: super::FileKind::Bmp,
                    folder: None,
                    shown: String::new(),
                    fps,
                })));
            }
            AnimAction::SequenceFolder => self.requests.push(super::UiRequest::ChooseFolder),
            AnimAction::ExportFile(kind) => {
                let name = format!("{}.{}", self.name, kind.extension());
                self.requests.push(super::UiRequest::ChooseExport { name, kind });
            }
            AnimAction::NewKind(k) => {
                if let Some(Dialog::NewCanvas(n)) = self.dialog.as_mut() {
                    let date = super::dialog::today();
                    // (each kind has its own presets)
                    n.user.chosen = None;
                    if k == 5 {
                        n.animation.get_or_insert_with(AnimationWork::default);
                        n.name = format!("Animation {date}");
                    } else {
                        n.animation = None;
                        n.name = format!("Illustration {date}");
                    }
                }
            }
        }
        self.bump();
    }

    /// A press or drag on the Timeline palette's ruler (`track` none) or a track's frames: the frame
    /// under the pointer shown; on a track, the cel it shows chosen (else its folder; GUESS).
    pub(crate) fn timeline_drag(&mut self, e: &mut Editor, track: Option<LayerId>, r: R, x: f32) {
        let scroll = self.scroll.get(&super::hits::ScrollId::TimelineFrames).copied().unwrap_or(0.0);
        // a key pressed on the track: its frame, the key chosen (its diamond reaches into the frame
        // before its own)
        let fw = self.timeline.frame_w();
        let keys = track.and_then(|id| e.timeline().and_then(|t| t.keys(id)));
        let key = keys.and_then(|k| super::timeline::key_under(k, r.x, x, fw, scroll).map(|f| (k.layer, f)));
        let Some(f) = key.map(|k| k.1).or_else(|| super::timeline::frame_at(r.x, x, fw, scroll)) else { return };
        self.timeline.key = key;
        e.stop_playing();
        e.go_to_frame(f);
        // the track's layer chosen: an animation folder's cel shown there (else the folder); with the
        // ruler, the chosen layer's folder's cel shown there (measured: the layer palette's choice
        // followed the frame)
        let folder = track.or_else(|| e.chosen_anim_folder());
        if let Some(id) = folder {
            let pick = if e.document().layer(id).is_some_and(|l| l.anim_folder) {
                let cel = e.document().shown_cel(id).and_then(|c| {
                    e.document().layer(id).and_then(|fl| fl.children.iter().rev().find(|l| l.name == c)).map(|l| l.id)
                });
                // from the ruler a frame without a cel leaves the choice where it is
                if track.is_none() { cel } else { Some(cel.unwrap_or(id)) }
            } else {
                Some(id)
            };
            if let Some(pick) = pick
                && e.layer() != pick
            {
                e.select_layer(pick);
            }
        }
        self.bump();
    }

    /// The key shown chosen on the timeline (a layer's, at a frame).
    pub fn choose_key(&mut self, key: Option<(LayerId, u32)>) {
        self.timeline.key = key;
    }

    /// The Keyframe interpolation list: its names, and the key at the frame shown's (else the one new
    /// keys take).
    pub(crate) fn key_interps(&self, e: &Editor) -> (Vec<String>, Option<usize>) {
        let now = e.key_here_on_layer().map_or(e.key_interp(), |k| k.interp);
        (KEY_INTERPS.iter().map(|(n, _)| (*n).to_owned()).collect(), KEY_INTERPS.iter().position(|(_, i)| *i == now))
    }

    pub(crate) fn choose_key_interp(&mut self, e: &mut Editor, i: usize) {
        if let Some((_, interp)) = KEY_INTERPS.get(i) {
            e.set_key_interp(*interp);
        }
    }

    /// The timeline list chosen from: that timeline shown.
    pub(crate) fn timeline_names(&self, e: &Editor) -> (Vec<String>, Option<usize>) {
        e.animation()
            .map_or((Vec::new(), None), |a| (a.timelines.iter().map(|t| t.name.clone()).collect(), Some(a.current)))
    }
}

/// An animation work's output frame over its canvas (measured: a line a pixel wide, #9A9ACD, round the
/// part exported, the blank space outside it; GUESS: always shown).
const FRAME_LINE: u32 = 0x9A9ACD;

pub(super) fn output_frame(out: &mut Out, d: f32, e: &Editor, canvas: R) {
    let (w, h) = e.canvas_size();
    let whole = craftstudiopaint_engine::geom::IRect::from_size(w, h);
    let Some(f) = e.animation().filter(|a| !a.timelines.is_empty()).and_then(|a| a.frame).filter(|f| *f != whole)
    else {
        return;
    };
    let m = e.to_screen();
    let at = |x: i32, y: i32| m.apply(craftstudiopaint_engine::geom::Vec2::new(x as f32, y as f32)) * (1.0 / d);
    let corners = [at(f.x0, f.y0), at(f.x1, f.y0), at(f.x1, f.y1), at(f.x0, f.y1)];
    out.clip(canvas);
    for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        out.line(a.x, a.y, b.x, b.y, FRAME_LINE, 1.0 / d);
    }
    out.unclip();
}

/// The Animation menu's playback settings shown ticked: real time, all frames, loop, render 2D
/// camera, render before playback, speed, quality.
pub fn play_ticks(s: PlaySettings) -> [bool; 7] {
    [s.real_time, !s.real_time, s.looped, s.render_camera, s.render_first, s.speed, !s.speed]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialogs_fields_keep_their_numbers_in_range_and_ok_does_what_they_say() {
        let mut d =
            AnimDialog::Settings { name: "Timeline 1".into(), start: 1, end: 121, division: 6, scene: 1, shot: 1 };
        d.set_field(F_START, "0");
        assert_eq!(d.field(F_START), "1", "frames count from 1");
        d.set_field(F_END, "25");
        d.set_field(F_NAME, "Walk\n");
        assert_eq!(d.field(F_NAME), "Walk");
        let mut e = Editor::new(AnimationWork::default().document());
        d.apply(&mut e);
        let t = e.timeline().unwrap();
        assert_eq!((t.name.as_str(), t.start, t.end), ("Walk", 0, 24), "End frame 25 is the frame after the 24th");
        let mut f = AnimDialog::FrameRate { fps: 30, keep_time: false };
        f.choose(FPS_CHOICE, 4);
        assert_eq!(f.field(F_FPS), "24", "the list's fifth: 24 fps (measured list 8 10 12 15 24 30 60)");
        f.toggle(T_KEEP_TIME);
        f.set_field(F_FPS, "500");
        assert_eq!(f.field(F_FPS), MAX_FPS.to_string());
        f.set_field(F_FPS, "12");
        f.apply(&mut e);
        assert_eq!((e.timeline().unwrap().fps, e.timeline().unwrap().end), (12, 10), "24 frames at 30 fps kept 0.8 s");
        let mut g = AnimDialog::GoTo { frame: 1 };
        g.set_field(F_COUNT, "7");
        g.apply(&mut e);
        assert_eq!(e.current_frame(), Some(6));
    }

    #[test]
    fn the_small_dialogs_have_their_measured_titles_and_sizes_and_assign_starts_empty() {
        let px = |d: &AnimDialog| {
            let (w, h) = d.size();
            ((w * 1.5).round() as u32, (h * 1.5).round() as u32)
        };
        let go = AnimDialog::GoTo { frame: 1 };
        assert_eq!((go.title(), px(&go)), ("Go to specified frame", (689, 152)));
        let frames =
            |insert| AnimDialog::Frames { change: FramesChange { insert, count: 1, selected: false }, preview: false };
        let ins = frames(true);
        assert_eq!((ins.title(), px(&ins)), ("Insert frame", (471, 167)));
        let del = frames(false);
        assert_eq!((del.title(), px(&del)), ("Delete frame", (471, 167)));
        let mut e = Editor::new(AnimationWork::default().document());
        let mut ui = Ui::new(super::super::LayoutKind::Desktop, true);
        ui.anim_act(&mut e, AnimAction::AssignCelDialog);
        let Some(Dialog::Anim(d)) = ui.dialog.as_ref() else { panic!("not open") };
        assert_eq!((d.title(), px(d), d.field(F_CEL)), ("Select layer", (841, 389), String::new()), "measured");
        // OK with nothing picked changes nothing (GUESS)
        let before = e.timeline().cloned();
        d.apply(&mut e);
        assert_eq!(e.timeline().cloned(), before);
    }

    #[test]
    fn news_animation_presets_set_the_frame_and_its_blank_space() {
        let mut w = AnimationWork::default();
        assert_eq!(preset_of(&w), None, "Custom with the first preset's numbers in it (measured)");
        set_preset(&mut w, 0);
        assert_eq!(preset_of(&w), Some(0));
        set_preset(&mut w, 2);
        assert_eq!(preset_of(&w), Some(2));
        assert_eq!((w.width, w.height, w.dpi, w.blank), (1920, 1080, 192, [108, 108, 192, 192]));
        set_preset(&mut w, 3);
        assert_eq!((w.width, w.height, w.blank), (1080, 1920, [0; 4]), "no margins");
        set_work_field(&mut w, F_BLANK + 2, "10");
        assert_eq!(w.blank, [0, 0, 10, 0]);
        assert_eq!(preset_of(&w), None, "Custom once a number is typed");
        assert_eq!(preset_names().len(), 6);
        set_work_field(&mut w, F_FPS, "0");
        assert_eq!(w.fps, MIN_FPS);
    }
}
