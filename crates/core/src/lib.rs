//! The session both apps drive. All app logic lives here (state, commands, pen and touch
//! handling), over `craftstudiopaint-engine` and `craftstudiopaint-gpu`. The two interfaces are
//! thin native shells over it: the Android app (Kotlin / Jetpack Compose) reaches it through
//! UniFFI's Kotlin bindings, and the desktop app (egui) calls it directly. They draw what it says
//! and hand it input; only interface and OS services (windows, files, the pen's events) stay
//! native.
//!
//! On Android and on the iPad the session draws the canvas itself, on a render thread of its own,
//! into the window the app hands over (`attach_window`), on the iPad with the interface over it
//! ([`paint`]); the desktop app draws it with its own device through [`Session::render`].

uniffi::setup_scaffolding!();

pub mod animexport;
pub mod animfile;
#[cfg(target_os = "ios")]
mod apple;
pub mod applog;
mod brushfile;
#[cfg(test)]
mod called_off_tests;
pub mod clip;
pub mod cls;
pub mod colours;
pub mod commands;
mod compsfile;
pub mod detail;
pub mod editor;
#[cfg(test)]
mod file_tests;
pub mod files;
pub mod gpu_start;
mod heldfile;
pub mod icc;
pub mod imports;
#[cfg(any(target_os = "ios", test))]
pub mod ios;
#[cfg(test)]
mod kept_tests;
mod late;
pub mod layers;
pub mod licences;
mod local_time;
pub mod matlib;
pub mod memory;
pub mod modkeys;
pub mod numbers;
#[cfg(test)]
mod open_tests;
#[cfg(test)]
mod page_tests;
mod pagefile;
#[cfg(feature = "paint")]
pub mod paint;
pub mod panels;
pub mod pdf;
pub mod penpressure;
pub mod prefs;
pub mod prefs_more;
pub mod recovery;
mod resting;
pub mod saving;
pub mod scene_json;
pub mod settings;
pub mod shortcuts;
pub mod spaces;
pub mod story;
mod subimport;
pub mod subview;
pub mod sut;
pub mod timelapse;
pub mod touch;
pub mod ui;
pub mod vp8;
pub mod watermark;
mod zipread;

/// The largest file the sub tool import takes (the apps read no larger).
pub const SUB_TOOL_FILE_LIMIT: u64 = zipread::MAX_ARCHIVE as u64;
/// The largest colour file the colour set import takes (the apps read no larger).
pub const COLOUR_FILE_LIMIT: u64 = cls::MAX_FILE as u64;
/// The largest workspace file taken.
pub const WORKSPACE_FILE_LIMIT: u64 = ui::workspaces::MAX_FILE as u64;
/// The largest auto action set file taken.
pub const AUTO_ACTION_FILE_LIMIT: u64 = ui::auto_action::files::MAX_FILE as u64;

pub(crate) use craftstudiopaint_engine::par;
#[cfg(any(target_os = "android", target_os = "ios"))]
mod render;
#[cfg(target_os = "android")]
mod window;

// the iPad's app has no interface but the one the core paints
#[cfg(all(target_os = "ios", not(feature = "paint")))]
compile_error!("the iPad's app is built with the feature `paint` (see ios/build-rust.sh)");

use std::io::Write as _;
use std::sync::Arc;
use std::time::Instant;

use applog::stall::At;
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::{DEFAULT_DPI, DEFAULT_SIZE, Document};
use craftstudiopaint_gpu::{Renderer, wgpu};
use parking_lot::{Condvar, Mutex};

pub use commands::Command;
pub use craftstudiopaint_engine as engine;
pub use craftstudiopaint_gpu as gpu;
pub use editor::{Editor, LayerFlag, PenState, Viewport};
pub use layers::{LayerAction, LayerButton, LayerPanel, LayerRow};
pub use modkeys::PointerButtons;
pub use panels::{Control, PanelItem, PropertyRow, ToolPanel};
pub use touch::{GestureSettings, HeldKeys, Phase, PointerEvent, PointerKind, ToolMode, TouchOutcome};
pub use ui::{
    DeviceFacts, FileCheck, FileKind, Icon, LayoutKind, Scaling, SelectionBorder, Shape, TextField, ThemeKind, Ui,
    UiFrame, UiImage, UiRequest, WindowEdge, WindowOp, has_ending,
};

/// The app's name, as both apps show it. A working name: this is the one place to change it in
/// the code (the Android app's label and the desktop's window title read it or match it).
pub const APP_NAME: &str = "Craft Studio Paint";

/// A canvas's size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CanvasSize {
    pub width: u32,
    pub height: u32,
}

/// The tool in hand and its main settings, the colours, what undo can do, and the view.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ToolState {
    pub tool: String,
    pub sub_tool: String,
    /// The brush size, pixels.
    pub size: f32,
    /// 0..1.
    pub opacity: f32,
    /// `0xRRGGBB`, the main and sub colours.
    pub colour: u32,
    pub sub_colour: u32,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Screen pixels per canvas pixel.
    pub zoom: f32,
    /// Degrees, clockwise.
    pub rotation: f32,
    pub flipped: bool,
}

/// Why the session couldn't do something with a window.
#[derive(Debug, uniffi::Error)]
pub enum SessionError {
    Window { reason: String },
    File { reason: String },
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionError::Window { reason } => write!(f, "window: {reason}"),
            SessionError::File { reason } => write!(f, "file: {reason}"),
        }
    }
}

impl SessionError {
    fn reason(&self) -> &str {
        match self {
            SessionError::Window { reason } | SessionError::File { reason } => reason,
        }
    }
}

/// A document's file: made, or to be written as it is made.
enum Made {
    Bytes(Vec<u8>),
    Into(ui::MakingInto),
}

/// The log's line of a file made since `began` (its bytes), or why it wasn't.
fn file_told(kind: FileKind, began: Instant, made: &Result<u64, String>) {
    let took = applog::short(began.elapsed().as_secs_f64() * 1000.0);
    match made {
        Ok(size) => applog::tell("save", &format!("a {kind:?} file of {} KB made in {took} ms", size >> 10)),
        Err(e) => applog::tell("save", &format!("a {kind:?} file couldn't be made ({took} ms): {e}")),
    }
}

/// A start that opened what an earlier run left has lasted after this many seconds.
const LASTED: f64 = 20.0;

pub(crate) struct State {
    pub(crate) editor: Editor,
    pub(crate) ui: Ui,
    touches: touch::Touches,
    /// The window drawn into (Android, the iPad), in pixels.
    pub(crate) window_size: (u32, u32),
    pub(crate) reconfigure: bool,
    #[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
    pub(crate) stop: bool,
    /// The revision last drawn into the window.
    #[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
    pub(crate) drawn: u64,
    /// The interface's frame painted over the canvas (the iPad).
    #[cfg(feature = "paint")]
    pub(crate) shown: paint::over::Shown,
    /// Where the settings are kept (none: not kept), what was last kept, and the state they
    /// were last looked at in.
    settings_dir: Option<std::path::PathBuf>,
    kept: Option<std::sync::Arc<serde_json::Value>>,
    kept_key: u64,
    /// The kept settings are in but their tools, which come once the files brought in are read
    /// (`use_kept_tools`): nothing is kept until then, it would be without them.
    tools_due: bool,
    /// The sub tools' settings as they were last worked out to be kept.
    tool_entries: settings::Entries,
    /// What isn't saved, kept for the next start, and since when (the session's clock) some of it isn't
    /// kept yet.
    recovery: recovery::Recovery,
    recovery_since: Option<f64>,
    /// When what an earlier run left was opened, until the app has lasted [`LASTED`] seconds more.
    recovery_opened: Option<f64>,
    /// The edits and open documents the undo steps were last weighed at, and when (the session's clock)
    /// all that isn't saved was last kept for want of memory.
    weighed: Option<(u64, usize)>,
    kept_for_memory: Option<f64>,
    /// When half of the undo steps last went for want of memory.
    undo_halved: Option<f64>,
    /// The packing of layers nobody works on.
    resting: resting::Resting,
    /// The pens and mice that are down, and when the system called all that is down off, until one of them
    /// tells of itself again.
    pens: Vec<u64>,
    called_off: Option<f64>,
    /// The sub tool files brought in, by their keys (kept in the settings folder too).
    pub(crate) sub_tool_files: std::collections::HashMap<String, std::sync::Arc<Vec<u8>>>,
    #[cfg(test)]
    counts: Counts,
}

/// How often the state was locked by the apps' calls, and looked after once they were done (what
/// isn't kept yet looked at, the canvas's thread woken).
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    locks: u32,
    looked_after: u32,
}

/// One sample of a pointer as the system reports it, `age` seconds old (a pen's samples gathered by
/// the system come late): its place in screen pixels, a pen's lean from upright (`tilt`, radians)
/// and the way it leans on the screen (`azimuth`, radians as screen angles go), either not a number
/// when unknown.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PointerSample {
    pub id: u64,
    pub phase: Phase,
    pub kind: PointerKind,
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    pub radius: f32,
    pub tilt: f32,
    pub azimuth: f32,
    pub age: f64,
}

impl PointerSample {
    fn event(&self, now: f64) -> PointerEvent {
        let s = *self;
        let time = now - if s.age.is_finite() { s.age.clamp(0.0, 1.0) } else { 0.0 };
        let ev = PointerEvent::new(s.id, s.phase, s.kind, s.x, s.y, s.pressure, s.radius, time);
        PointerEvent { tilt: s.tilt, azimuth: s.azimuth, ..ev }
    }
}

/// What a report of the pointers leaves an app to do.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PointerReport {
    /// [`Session::ui_revision`] after it: while pointers move, the interface is read again when it
    /// changed.
    pub revision: u64,
    /// Whether the interface may show something else than when it was last read: once a pointer came
    /// down or lifted, it is read again when so.
    pub read: bool,
    /// [`Session::ui_wake_after`] after it (nothing to ask for where `read`: reading it says so again).
    pub wake_after: f64,
}

/// `made` (a file's bytes, or what was written of them), unless a part of a picture kept packed couldn't be unpacked any more: what is made
/// then misses it. Everything that writes a picture of an open document goes through here.
pub(crate) fn whole<T>(made: T) -> Result<T, String> {
    #[cfg(test)]
    let lost = engine::raster::lost_tiles() + tests::LOST.get();
    #[cfg(not(test))]
    let lost = engine::raster::lost_tiles();
    if lost == 0 {
        return Ok(made);
    }
    log::error!("{lost} tiles couldn't be unpacked: no file is written");
    Err(DAMAGED_TEXT.to_owned())
}

/// What is told when [`whole`] finds a part missing.
pub(crate) const DAMAGED_TEXT: &str = "A part of the picture is damaged in the device's memory, so no file was written. Start the app again: the picture comes back as it was last kept.";

/// What a file that trips its reader begins with, for the tests.
#[cfg(test)]
const TRIPS: &[u8] = b"trips its reader";

/// How long a pen's work waits for its next sample once the system called everything off, seconds.
const CALLED_OFF: f64 = 1.0;

impl State {
    /// The settings that say why the app looks and acts as it does, for the log.
    fn settings_said(&self) -> String {
        let p = self.editor.prefs();
        let on = |b: bool| if b { "on" } else { "off" };
        format!(
            "{}; {} undo steps at most within {}% of the memory, drawing with fingers {}, recovery {}, \
             pen pressure {}",
            self.ui.interface_said(),
            p.undo_levels,
            p.more.memory_share,
            on(self.touches.settings.finger_drawing),
            on(p.more.recovery),
            penpressure::said(&p.pen_pressure),
        )
    }

    /// A number that changes whenever what the kept settings hold may have changed.
    fn settings_key(&self) -> u64 {
        let e = &self.editor;
        self.ui
            .revision()
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(e.setting_changes().wrapping_mul(0xC2B2_AE3D_27D4_EB4F))
            .wrapping_add(u64::from(self.touches.settings.finger_drawing))
    }

    /// What the fingers on the canvas do without a report of their own, at `now`: the canvas follows
    /// two of them once both their places are in, and one held still long enough is a long press (what
    /// shows is read again then).
    fn fingers_held(&mut self, now: f64) {
        if self.called_off.is_some_and(|t| now - t >= CALLED_OFF) {
            self.called_off = None;
            for id in std::mem::take(&mut self.pens) {
                self.pointer_lost(id);
            }
            self.ui.bump_revision();
        }
        self.ui.follow_work(&mut self.editor, &mut self.touches, now);
        self.touches.settle(&mut self.editor);
        self.ui.held_menu(&mut self.editor, now);
        if self.touches.hold(&mut self.editor, now) {
            self.ui.bump_revision();
        }
    }

    /// Counts a call of an app's that may change anything.
    #[cfg(test)]
    fn counted(&mut self) {
        self.counts.locks += 1;
        self.counts.looked_after += 1;
    }

    /// See [`Session::ui_wake_after`].
    fn wakes_after(&self, now: f64) -> f64 {
        let held = self.touches.hold_in(now);
        let called_off = self.called_off.map(|t| (t + CALLED_OFF - now).max(0.01));
        [self.ui.wake_after(&self.editor, now), held, called_off, self.recovery_wake(now)]
            .into_iter()
            .flatten()
            .reduce(f64::min)
            .unwrap_or(-1.0)
    }

    /// What an app has to read again after the pointers told so far.
    fn reported(&mut self, now: f64) -> PointerReport {
        self.ui.set_clock(now);
        self.fingers_held(now);
        PointerReport {
            revision: self.ui.shown_revision(&self.editor, &self.touches),
            read: self.ui.unread(&self.editor, &self.touches),
            wake_after: self.wakes_after(now),
        }
    }

    /// Pointer `id`'s lift won't come: what it does ends where it got to.
    fn pointer_lost(&mut self, id: u64) {
        self.ui.pointer_lost(&mut self.editor, &mut self.touches, id);
        self.touches.lost(&mut self.editor, id);
    }

    /// A pen's or a mouse's event: which of them are down, and none of them is called off.
    fn pen_told(&mut self, ev: &PointerEvent) {
        self.called_off = None;
        self.touches.pen_tells(ev);
        match ev.phase {
            Phase::Down if !self.pens.contains(&ev.id) => self.pens.push(ev.id),
            Phase::Up | Phase::Cancel => self.pens.retain(|p| *p != ev.id),
            _ => {}
        }
    }

    /// See [`Session::touch_called_off`].
    fn touch_called_off(&mut self, now: f64) {
        if let Some(id) = self.ui.pressed_by().filter(|id| !self.pens.contains(id)) {
            self.ui.pointer_lost(&mut self.editor, &mut self.touches, id);
        }
        self.touches.fingers_called_off(&mut self.editor, now);
        self.called_off = (!self.pens.is_empty()).then_some(now);
    }

    /// The recovery data at `now` (the session's clock): a document saved or closed since has its data
    /// gone; one that isn't saved is kept once the minutes asked are over since it changed, after each
    /// step when asked, or `at_once`.
    fn mind_recovery(&mut self, now: f64, at_once: bool) {
        if !self.ui.pressing() && !self.editor.stroking() {
            self.see_to_recovery(now, at_once);
        }
    }

    /// See [`State::mind_recovery`], whatever is under way.
    fn see_to_recovery(&mut self, now: f64, at_once: bool) {
        if !self.recovery.on() {
            return;
        }
        // (a dialog open is answered first)
        if self.ui.dialog.is_none()
            && let Some(why) = self.recovery.trouble()
        {
            self.ui.tell(format!(
                "What isn't saved can't be kept for the next start: {why}. Should the app stop, changes since the last save would be lost: make room, or save now."
            ));
        }
        let more = &self.editor.prefs().more;
        let (on, each) = (more.recovery, more.recovery_each);
        let wait = self.recovery.every(more.recovery_minutes);
        if at_once || self.recovery_opened.is_some_and(|t| now - t >= LASTED) {
            self.recovery_opened = None;
            self.recovery.settled();
        }
        let unsaved = self.ui.unsaved_docs(&self.editor);
        self.recovery.let_go(|d| on && unsaved.iter().any(|u| u.0 == d));
        let new: Vec<u64> = unsaved.iter().filter(|(d, n)| self.recovery.wants(*d, *n, at_once)).map(|u| u.0).collect();
        if !on || new.is_empty() {
            self.recovery_since = None;
            return;
        }
        let since = *self.recovery_since.get_or_insert(now);
        if at_once || each || now - since >= wait {
            self.recovery_since = None;
            self.recovery.keep(self.ui.unsaved_to_keep(&self.editor, &new));
        }
    }

    /// Holds the undo steps of all open documents to their part of the memory, once a step was taken.
    fn mind_undo(&mut self) {
        let now = (self.editor.edits(), self.ui.tabs_open());
        if self.weighed == Some(now) || self.editor.stroking() {
            return;
        }
        self.weighed = Some(now);
        let share = self.editor.prefs().more.memory_share;
        self.ui.hold_undo_to(&mut self.editor, memory::undo_most(self.ui.device_memory, share, self.ui.desktop));
    }

    /// The time-lapse's next frame, when one is due: never while something is pressed or drawn.
    fn mind_lapse(&mut self) {
        if !self.ui.pressing() {
            self.editor.mind_lapse();
        }
    }

    /// The system is short of memory and may end the app: half of what the undo steps hold goes, and
    /// what isn't saved is kept for the next start now, not in some minutes. Each once a minute at most:
    /// the app asks every few seconds while the system says so.
    fn memory_low(&mut self, now: f64) {
        let due = |last: Option<f64>| last.is_none_or(|t| now - t >= 60.0);
        if due(self.undo_halved) && !self.editor.stroking() {
            let held = self.ui.undo_bytes(&mut self.editor);
            if held > memory::UNDO_LEAST {
                self.undo_halved = Some(now);
                self.ui.hold_undo_to(&mut self.editor, (held / 2).max(memory::UNDO_LEAST));
            }
        }
        if due(self.kept_for_memory) && !self.ui.pressing() && !self.editor.stroking() {
            self.kept_for_memory = Some(now);
            self.mind_recovery(now, true);
        }
    }

    /// Seconds until the recovery data is kept (none: nothing waits).
    fn recovery_wake(&self, now: f64) -> Option<f64> {
        let wait = self.recovery.every(self.editor.prefs().more.recovery_minutes);
        self.recovery_since.map(|s| (s + wait - now).max(0.01))
    }

    /// Keeps the settings when they changed (not while a press or stroke is under way: once it
    /// ends).
    fn keep_if_changed(&mut self, force: bool) {
        if self.settings_dir.is_none() || self.tools_due || (!force && (self.ui.pressing() || self.editor.stroking())) {
            return;
        }
        let key = self.settings_key();
        if !force && key == self.kept_key {
            return;
        }
        self.kept_key = key;
        let now = settings::snapshot(self);
        if self.kept.as_deref() == Some(&now) {
            return;
        }
        let now = std::sync::Arc::new(now);
        if let Some(dir) = &self.settings_dir {
            if let Err(e) = settings::keep_sub_view_files(dir, &self.ui.sub_view.pictures) {
                log::warn!("keeping the sub view's pictures in {}: {e}", dir.display());
            }
            if let Err(e) = settings::keep_watermark_files(dir, &self.ui) {
                log::warn!("keeping the watermarks' pictures in {}: {e}", dir.display());
            }
            if let Err(e) = crate::ui::materials::keep_files(dir, &self.ui) {
                log::warn!("keeping the materials' pictures in {}: {e}", dir.display());
            }
            settings::save_soon(dir, std::sync::Arc::clone(&now));
        }
        self.kept = Some(now);
    }
}

pub(crate) struct Shared {
    pub(crate) state: Mutex<State>,
    pub(crate) wake: Condvar,
    started: Instant,
    /// The stroke under way's lag, for its log line (taken after `state`, never before).
    pub(crate) lag: Mutex<applog::stroke_lag::StrokeLag>,
    /// The canvas frame on its way: when it began and was gathered, what it was of and what its
    /// compositing took (taken after `state`).
    frame: Mutex<Option<applog::slow_frames::Gathered>>,
    /// The slow canvas frames told so far (taken after `state`).
    slow: Mutex<applog::slow_frames::SlowFrames>,
    /// The interface's slow frames told so far.
    slow_ui: Mutex<applog::slow_frames::SlowFrames>,
    /// What the interface's thread left to the render thread (taken after `state`, or without it).
    late: Mutex<late::Late>,
    /// What the interface's thread is at in here, for a stall's line.
    place: Arc<applog::stall::Place>,
    /// The memory as last told (taken after `state`).
    memory_told: Mutex<applog::memory_told::MemoryTold>,
}

impl Shared {
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// A frame of the canvas is gathered (call with `state` held; working it out began at `began`,
    /// on the session's clock, before the editor's flush): the stroke's samples taken in so far
    /// are the ones it shows.
    pub(crate) fn frame_gathered(&self, st: &mut State, began: f64) {
        let now = self.now();
        self.lag.lock().gathered(now);
        let compose = st.editor.take_compose_times();
        let d = st.editor.document();
        let about = applog::worst::CanvasAbout {
            width: d.width,
            height: d.height,
            layers: d.layers.len(),
            zoom: st.editor.zoom(),
            stroking: st.editor.stroking(),
        };
        *self.frame.lock() = Some(applog::slow_frames::Gathered { began, gathered: now, about, compose, gpu: None });
    }

    /// What drawing the frame gathered last cost the GPU, counted: its log line tells it.
    pub(crate) fn frame_drawn(&self, work: craftstudiopaint_gpu::Work) {
        if let Some(g) = self.frame.lock().as_mut() {
            g.gpu = Some(work);
        }
    }

    /// The frame gathered last is shown (presented): the stroke's lag takes it in, and a stroke
    /// that ended waiting on it is told; a slow one is told and kept among the slowest.
    pub(crate) fn frame_shown(&self) {
        let now = self.now();
        let frame = self.frame.lock().take();
        if let Some(g) = frame {
            // the tool's names if the session can be read without waiting
            let tool = || self.state.try_lock().map(|st| applog::private::in_hand(st.editor.tools()));
            let ms = g.ms(now);
            applog::worst::offer(ms as f32, || g.doing(tool()));
            let seen = self.slow.lock().due(ms, now);
            if let Some(seen) = seen {
                applog::tell("frame", &applog::slow_frames::slow_line(seen, &g, now, &g.doing(tool())));
            }
        }
        let words = self.lag.lock().shown(now);
        if let Some(w) = words {
            applog::tell("stroke", &w);
        }
    }

    /// Watches the stroke's lag round a pointer event that arrived at `arrived` (call with the
    /// state held, after the event was handled; `was`: whether a stroke was under way before).
    fn watch_stroke(&self, st: &State, ev: &PointerEvent, was: bool, arrived: f64) {
        let now_on = st.editor.stroking();
        if !was && !now_on {
            return;
        }
        let stamps = craftstudiopaint_engine::paint::stamps_time();
        let mut lag = self.lag.lock();
        let mut told = Vec::new();
        if !was {
            let kind = match ev.kind {
                PointerKind::Pen => "pen",
                PointerKind::Mouse => "mouse",
                PointerKind::Touch => "finger",
            };
            let tools = st.editor.tools();
            let about = format!(
                "{kind}, \u{201c}{}\u{201d} at {} px",
                applog::private::sub_tool(tools.sub_tool()),
                applog::short(f64::from(tools.settings().size_px()))
            );
            told.extend(lag.began(ev.id, about, arrived, stamps));
        }
        lag.taken(ev.id, ev.time, arrived);
        if !now_on {
            told.extend(lag.ended(self.now(), stamps));
        }
        drop(lag);
        for w in told {
            applog::tell("stroke", &w);
        }
    }
}

/// One document open in an app.
#[derive(uniffi::Object)]
pub struct Session {
    shared: Arc<Shared>,
    #[cfg(any(target_os = "android", target_os = "ios"))]
    thread: std::sync::Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session").finish_non_exhaustive()
    }
}

impl Session {
    /// The memory's line in the log, when one is due (`low`: the system says it runs short).
    pub fn tell_memory(&self, m: &memory::Memory, low: bool) {
        let now = self.shared.now();
        let line = self.look(|st| {
            if !self.shared.memory_told.lock().due(m, low, now) {
                return None;
            }
            let undo = (!st.editor.stroking()).then(|| st.ui.undo_bytes(&mut st.editor));
            Some(applog::memory_told::line(m, low, undo))
        });
        if let Some(l) = line {
            applog::tell("memory", &l);
        }
    }

    /// The line of a stroke whose last samples weren't seen shown, as the app goes away or its log is
    /// shared.
    fn tell_stroke(&self) {
        let words = self.shared.lag.lock().told_now();
        if let Some(w) = words {
            applog::tell("stroke", &w);
        }
    }

    /// Document `doc` (none: the shown one) as a file of `kind`. It is taken as it stands and made into
    /// a file without holding up the canvas or the interface: a large one takes seconds.
    fn file_of(&self, kind: FileKind, doc: Option<u64>) -> Result<Vec<u8>, SessionError> {
        let began = Instant::now();
        let made = self.file_made(kind, doc).and_then(|m| match m {
            Made::Bytes(b) => Ok(b),
            Made::Into(making) => {
                let mut out = std::io::Cursor::new(Vec::new());
                self.make_into(making, &mut out).map_err(|reason| SessionError::File { reason })?;
                Ok(out.into_inner())
            }
        });
        file_told(kind, began, &made.as_ref().map(|b| b.len() as u64).map_err(ToString::to_string));
        made
    }

    /// The same for a file `write` writes whole or not at all (as `saving::write_whole_with`): an animation's
    /// is written as it is made and never held in one piece.
    fn file_into<T>(
        &self,
        kind: FileKind,
        doc: Option<u64>,
        write: impl FnOnce(&mut dyn FnMut(&mut std::fs::File) -> std::io::Result<()>) -> std::io::Result<T>,
    ) -> std::io::Result<T> {
        let began = Instant::now();
        let made = match self.file_made(kind, doc) {
            Ok(m) => m,
            Err(e) => {
                file_told(kind, began, &Err(e.to_string()));
                return Err(std::io::Error::other(e.reason().to_owned()));
            }
        };
        let mut made = Some(made);
        write(&mut |f| {
            let (size, written) = match made.take() {
                Some(Made::Bytes(b)) => (b.len() as u64, f.write_all(&b)),
                Some(Made::Into(making)) => {
                    let made = self.make_into(making, f);
                    (f.metadata().map_or(0, |m| m.len()), made.map_err(std::io::Error::other))
                }
                None => (0, Err(std::io::Error::other("nothing left to write"))),
            };
            file_told(kind, began, &written.as_ref().map(|()| size).map_err(ToString::to_string));
            written
        })
    }

    /// Document `doc` written as a file of `kind` at `path`, whole or not at all.
    pub fn write_document(&self, doc: u64, kind: FileKind, path: &std::path::Path) -> std::io::Result<()> {
        self.file_into(kind, Some(doc), |write| saving::write_whole_with(path, |f| write(f)))
    }

    fn file_made(&self, kind: FileKind, doc: Option<u64>) -> Result<Made, SessionError> {
        struct Taken {
            doc: u64,
            edits: u64,
            document: Document,
            chosen: craftstudiopaint_engine::document::LayerId,
            quick_mask: Option<craftstudiopaint_engine::document::LayerId>,
            /// A `.clip` that may go over the file it was opened from.
            over: bool,
            options: files::ExportOptions,
        }
        let failed = |reason: String| SessionError::File { reason };
        let taken = self.with(|st| {
            let shown = doc.is_none_or(|d| d == st.ui.shown_document());
            if shown {
                st.editor.flush();
                st.mind_lapse();
                // an animation's export: its file, or the image sequence's next picture
                if let Some(made) = st.ui.anim_file(&st.editor, kind) {
                    return Err(Ok(made));
                }
            }
            let parked = doc.filter(|_| !shown);
            let e = match parked {
                None => &st.editor,
                Some(d) => match st.ui.parked_editor(d) {
                    Some(e) => e,
                    None => return Err(Err(failed("its canvas was closed".to_owned()))),
                },
            };
            Ok(Taken {
                doc: doc.unwrap_or_else(|| st.ui.shown_document()),
                edits: e.edits(),
                document: e.document_to_keep(),
                chosen: e.layer(),
                quick_mask: e.quick_mask_layer(),
                over: st.ui.saving_over() || !shown,
                options: files::ExportOptions { png_level: e.prefs().png_level, ..st.ui.export_options.clone() },
            })
        });
        let t = match taken {
            Ok(t) => t,
            Err(Ok(making)) => return Ok(Made::Into(making)),
            Err(Err(e)) => return Err(e),
        };
        let made = match kind {
            FileKind::Project => files::project_bytes(&t.document, t.chosen),
            FileKind::Clip => {
                let bytes = clip::write_with(&t.document, t.chosen, t.quick_mask);
                // over the file opened only what comes out whole: else it stays as it was
                if t.over && !clip::sound(&t.document, &bytes) {
                    log::error!("a .clip written over its file wouldn't come out whole: not written");
                    let reason = "The file wouldn't come out whole, so it was left as it was. Use Save as.";
                    return Err(failed(reason.to_owned()));
                }
                bytes
            }
            // the exports, with the settings last asked and the PNG compression level preferred
            _ => files::export_bytes(&t.document, kind, &t.options).map_err(failed)?,
        };
        // (never a file that misses a part of the picture, over a good one least of all)
        let bytes = whole(made).map_err(failed)?;
        if !matches!(kind, FileKind::Project | FileKind::Clip) {
            return Ok(Made::Bytes(bytes));
        }
        let writing = ui::Writing::of(t.doc, t.edits, &t.document, kind, &bytes);
        self.with(|st| st.ui.writing(writing));
        Ok(Made::Bytes(bytes))
    }
}

impl Session {
    /// Waits for the tools as kept to be back: what comes in before them would go again with them.
    pub(crate) fn await_tools(&self) {
        let mut st = self.shared.state.lock();
        while st.tools_due {
            if self.shared.wake.wait_for(&mut st, std::time::Duration::from_secs(30)).timed_out() {
                return;
            }
        }
    }

    /// What a file opened now may take of the memory.
    fn room(&self) -> memory::Room {
        let (total, desktop) = self.look(|st| (st.ui.device_memory, st.ui.desktop));
        memory::Room::of(total, desktop)
    }

    /// The bytes of the file at `path`; none, the user told why, when it can't be read or is larger than
    /// `room` has.
    fn read_handed(&self, name: &str, path: &str, room: &memory::Room) -> Option<Vec<u8>> {
        let size = std::fs::metadata(path).map_or(0, |m| m.len());
        if !room.take(size, 0) {
            self.tell(room.refused().unwrap_or_default().to_owned());
            return None;
        }
        let failed = |e: std::io::Error| {
            let gone = e.kind() == std::io::ErrorKind::NotFound;
            self.open_failed(name.to_owned(), String::new(), e.to_string(), gone);
        };
        std::fs::read(path).map_err(failed).ok()
    }

    /// A file that is no document but something the app keeps: a sub tool, tool group or brush file (or
    /// an archive of them), a colour set, a workspace or an auto action set. Brought in, whichever way it
    /// came (whether it could be); any other is given back.
    fn brought_in(&self, name: String, bytes: Vec<u8>) -> Result<bool, (String, Vec<u8>)> {
        // an archive of brush files (as brush sites hand out): opened, its tools taken
        let archive = name.to_ascii_lowercase().ends_with(".zip") && zipread::looks_like_zip(&bytes);
        let tools = subimport::is_tool_name(&name) || sut::is_sub_tool(&bytes) || sut::is_brush_file(&bytes);
        Ok(if archive || tools {
            self.import_sub_tool_files(vec![name], vec![bytes], Vec::new())
        } else if cls::is_colour_file(&name, &bytes) {
            self.import_colour_set(name, bytes)
        } else if ui::workspaces::is_workspace_file(&name) {
            self.import_workspace(name, bytes)
        } else if ui::auto_action::files::is_set_file(&name) {
            self.import_auto_actions(name, bytes)
        } else {
            return Err((name, bytes));
        })
    }

    /// `open_file_at`, refused when it takes more than `room` has.
    fn open_within(&self, name: String, location: String, bytes: Vec<u8>, room: &memory::Room) -> bool {
        // what kind of file and how big: never its name
        let kind = applog::private::kind_of(&name);
        applog::actions::remember(&format!("opened {kind} of {} KB", bytes.len() >> 10));
        let began = Instant::now();
        // (what a save cut short leaves where the system made its file first)
        if bytes.is_empty() {
            applog::tell("open", &format!("{kind} is empty"));
            self.with(|st| st.ui.tell(ui::empty_file_said(&name)));
            return false;
        }
        // brushes and the like picked in File › Open: brought in, as dropped on the window
        let (name, bytes) = match self.brought_in(name, bytes) {
            Ok(done) => return done,
            Err(document) => document,
        };
        // a work's management file: the work's pages read from its folder
        if story::is_cmc(&bytes) {
            self.with(|st| st.ui.open_work_file(&name, &location, &bytes));
            return true;
        }
        let location = Some(location).filter(|l| !l.is_empty());
        let seen = ui::Seen::of(&bytes, None);
        let bytes = std::sync::Arc::new(bytes);
        // a project file not all of which could be read isn't written over
        let mut damaged = false;
        // what the file is, and whether saving goes back to it in its own format (a .clip's parts
        // this app doesn't read are kept with the document and go back with it)
        let read = subimport::guarded(|| match imports::format_of(&bytes) {
            #[cfg(test)]
            _ if bytes.starts_with(TRIPS) => panic!("a reader tripped"),
            _ if clip::is_clip(&bytes) => clip::read_within(&bytes, room).map(|(d, chosen, _)| {
                let kept = d.kept.is_some();
                ((d, chosen), kept, FileKind::Clip)
            }),
            Some(imports::Format::Png) => {
                imports::read_png_within(&name, &bytes, room).map(|d| (d, false, FileKind::Project))
            }
            Some(imports::Format::Psd) => {
                imports::read_psd_within(&name, &bytes, room).map(|d| (d, false, FileKind::Project))
            }
            Some(imports::Format::Jpeg) => {
                imports::read_jpeg_within(&name, &bytes, room).map(|d| (d, false, FileKind::Project))
            }
            _ => files::read_project_within(&bytes, room)
                .map(|(d, chosen, whole)| {
                    damaged = !whole;
                    ((d, chosen), whole, FileKind::Project)
                })
                .map_err(|e| e.to_string()),
        });
        let took = applog::short(began.elapsed().as_secs_f64() * 1000.0);
        match &read {
            Ok(((d, _), ..)) => applog::tell(
                "open",
                &format!("{kind} read in {took} ms: {}\u{d7}{} px, {} layers", d.width, d.height, d.layers.len()),
            ),
            Err(e) => {
                let why = applog::private::without_name(e, &name);
                applog::tell("open", &format!("{kind} couldn't be read ({took} ms): {why}"));
            }
        }
        self.with(|st| match read {
            Ok(((doc, chosen), ours, format)) => {
                st.ui.open_document(&mut st.editor, doc, chosen, &name, ours, format, location);
                if ours {
                    st.ui.saw(seen);
                }
                if damaged {
                    log::warn!("a project file opened that isn't whole");
                    let name: String = name.chars().take(60).collect();
                    st.ui.tell(format!(
                        "Not all of \u{201C}{name}\u{201D} could be read: it is damaged, or from a later version of the app. What could be read is open; saving it makes a new file."
                    ));
                }
                true
            }
            Err(e) => {
                st.ui.tell(e);
                false
            }
        })
    }
}

impl Session {
    /// Makes the file `making` took: the canvas and the interface go on meanwhile.
    fn make(&self, making: ui::Making) -> Result<Vec<u8>, SessionError> {
        self.check_not_held();
        making().map_err(|reason| SessionError::File { reason })
    }

    /// The same for one written to `out` as it is made, refused when it misses a part of the picture.
    fn make_into(&self, making: ui::MakingInto, out: &mut dyn animexport::Out) -> Result<(), String> {
        self.check_not_held();
        making(out).and_then(whole)
    }

    fn check_not_held(&self) {
        #[cfg(test)]
        assert!(
            self.shared.state.try_lock_for(std::time::Duration::from_secs(5)).is_some(),
            "a file is made with the session held"
        );
    }

    /// A page's file `bytes`, taken in without the session held (see `pagefile`).
    fn page_taken(&self, bytes: Vec<u8>) -> pagefile::PageFile {
        let store = self.look(|st| st.ui.page_store.clone());
        pagefile::PageFile::taken(bytes, store.as_ref().map(|s| s.folder()))
    }

    /// [`Session::ui_frame`] when it may show something else than when it was last read; none: the one
    /// read last still stands.
    pub fn ui_frame_if_new(&self) -> Option<UiFrame> {
        let now = self.shared.now();
        let new = self.with_canvas_state(|st| {
            st.ui.set_clock(now);
            st.fingers_held(now);
            st.editor.flush();
            st.ui.unread(&st.editor, &st.touches)
        });
        new.then(|| self.ui_frame())
    }
}

/// The recovery data as the checks look at it.
#[cfg(test)]
impl Session {
    /// Waits for what is being kept.
    pub(crate) fn finish_recovery(&self) {
        self.shared.state.lock().recovery.wait();
    }

    /// The data looked at as `later` seconds from now.
    pub(crate) fn look_at_recovery(&self, later: f64) {
        let now = self.shared.now() + later;
        self.shared.state.lock().mind_recovery(now, false);
    }
}

impl Session {
    /// Runs `f` on the state, which may change anything: what isn't kept yet is looked at after it,
    /// the canvas is drawn again if it changed, and the interface counts as changed.
    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        self.with_canvas_state(|st| {
            st.ui.mark_unread();
            f(st)
        })
    }

    /// Only looks something up: nothing is looked after and nobody woken.
    fn look<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        let _at = self.shared.place.at(At::Call);
        let mut st = self.shared.lock();
        #[cfg(test)]
        {
            st.counts.locks += 1;
        }
        self.shared.take_due(&mut st);
        f(&mut st)
    }

    /// As [`Session::with`], for what changes the interface only in ways [`Ui::unread`] sees.
    fn with_canvas_state<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        let _at = self.shared.place.at(At::Call);
        let mut st = self.shared.lock();
        #[cfg(test)]
        st.counted();
        self.shared.take_late(&mut st);
        self.shared.made_no_more();
        self.shared.looked_after(&mut st, f)
    }
}

impl Shared {
    /// Runs `f` on the state held, then looks after what it may have changed and wakes the canvas.
    fn looked_after<T>(self: &Arc<Self>, st: &mut State, f: impl FnOnce(&mut State) -> T) -> T {
        let tool = tool_in_hand(&st.editor);
        let out = f(st);
        if !st.ui.material_jobs.is_empty() {
            ui::tool_materials::run_jobs(st);
        }
        if tool_in_hand(&st.editor) != tool {
            let (tool, sub) = applog::private::in_hand(st.editor.tools());
            applog::actions::remember(&format!("tool: {tool} \u{203a} {sub}"));
        }
        st.mind_undo();
        resting::mind(self, st);
        st.keep_if_changed(false);
        st.mind_recovery(self.now(), false);
        self.wake.notify_all();
        out
    }

    /// The interface as it shows now, asked for at `began`; read from here on.
    fn frame_read(&self, st: &mut State, began: f64) -> UiFrame {
        let now = self.now();
        st.ui.set_clock(now);
        st.fingers_held(now);
        self.flush_for_interface(st);
        let frame = st.ui.frame(&st.editor, &st.touches);
        st.ui.mark_read(&st.editor, &st.touches);
        // a slow one is told: the interface is built whole each time, mostly on the thread the touches come on
        let done = self.now();
        let ms = (done - began) * 1000.0;
        if let Some(seen) = self.slow_ui.lock().due(ms, done) {
            applog::tell("frame", &applog::slow_frames::slow_interface_line(seen, ms, frame.shapes.len()));
        }
        frame
    }

    /// One pointer event taken in: the interface's, or the canvas's (see [`Session::pointer`]).
    fn take_pointer(&self, st: &mut State, event: PointerEvent, arrived: f64) -> Option<TouchOutcome> {
        if event.kind != PointerKind::Touch {
            st.pen_told(&event);
        }
        let was = st.editor.stroking();
        let out = if st.ui.pointer(&mut st.editor, &mut st.touches, &event) {
            // (a hand resting on the canvas while the pen is on a palette doesn't tap)
            // (a press that moves the window has no lift)
            if event.kind == PointerKind::Pen && (event.phase != Phase::Down || st.ui.pressed()) {
                st.touches.pen_about(&event);
            }
            None
        } else {
            let out = st.touches.handle(&mut st.editor, event);
            match out {
                Some(TouchOutcome::Undo) => applog::actions::remember("undo by fingers"),
                Some(TouchOutcome::Redo) => applog::actions::remember("redo by fingers"),
                None => {}
            }
            st.ui.canvas_menu_from(&mut st.touches);
            // what the press has to tell (a pin that can't be added)
            if let Some(m) = st.editor.take_notice() {
                st.ui.tell(m);
            }
            out
        };
        self.watch_stroke(st, &event, was, arrived);
        out
    }
}

impl Session {
    /// Where the window's own maximise button took presses in the last frame (screen pixels: x, y,
    /// width, height); none where it doesn't show (the system's title bar, the bar hidden, a
    /// dialog over it). The desktop app tells the system, whose snap layouts come up over it.
    pub fn maximise_button(&self) -> Option<[f32; 4]> {
        self.look(|st| st.ui.hit_pixels(ui::Hit::Act(ui::Action::WindowMaximise)))
    }

    fn edit<T>(&self, f: impl FnOnce(&mut Editor) -> T) -> T {
        self.with(|st| f(&mut st.editor))
    }

    /// Draws the canvas into `target` (`size` pixels) with `renderer`, over the surround colour;
    /// the commands are returned to be submitted before the interface drawn over them.
    pub fn render(
        &self,
        renderer: &mut Renderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        size: (u32, u32),
    ) -> wgpu::CommandBuffer {
        let mut st = self.shared.state.lock();
        let began = self.shared.now();
        st.editor.flush();
        st.mind_lapse();
        self.shared.frame_gathered(&mut st, began);
        let surround = st.ui.theme().colours().surround;
        let commands = draw(&st.editor, surround, renderer, device, queue, target, size);
        self.shared.frame_drawn(renderer.last_work());
        commands
    }

    /// The frame [`Session::render`] drew the canvas for was presented (the desktop app, after
    /// presenting): the stroke's log line takes it in.
    pub fn frame_shown(&self) {
        self.shared.frame_shown();
    }

    /// Runs `f` on the interface and the editor (the desktop's headless snapshot and tests).
    pub fn with_ui<T>(&self, f: impl FnOnce(&mut Ui, &mut Editor, &mut touch::Touches) -> T) -> T {
        self.with(|st| f(&mut st.ui, &mut st.editor, &mut st.touches))
    }

    /// Runs `f` on the editor (the desktop's headless snapshot and tests).
    pub fn with_editor<T>(&self, f: impl FnOnce(&mut Editor) -> T) -> T {
        self.edit(f)
    }

    /// [`Session::copied_picture`]'s picture as pixels (width, height, straight RGBA rows from the
    /// top), for a system clipboard that takes pixels (the desktop's).
    pub fn copied_pixels(&self) -> Option<(u32, u32, Vec<u8>)> {
        let (layer, area, canvas, dpi) = self.with(|st| st.editor.copied())?;
        let (w, h, rgba) = editor::clipboard::picture_of(&layer, area, canvas, dpi)?;
        let own = picture_hash((w, h, &rgba[..]));
        self.with(|st| st.ui.own_picture = Some(own));
        Some((w, h, rgba))
    }

    /// Whether `picture` (a PNG's bytes, or a size and pixels) is the one last handed to the
    /// system's clipboard.
    fn own_picture(&self, picture: impl std::hash::Hash) -> bool {
        self.with(|st| st.ui.own_picture).is_some_and(|own| own == picture_hash(picture))
    }
}

/// What a picture handed to the system's clipboard hashes to.
fn picture_hash(picture: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::hash::DefaultHasher::new();
    picture.hash(&mut h);
    h.finish()
}

/// Which tool and sub tool are in hand (to see them change).
fn tool_in_hand(e: &Editor) -> (usize, Option<usize>) {
    let tools = e.tools();
    (tools.current(), tools.group().map(|g| g.selected))
}

/// What the canvas's picture depends on: the document and view, and the surround's colour.
#[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
pub(crate) fn canvas_key(st: &State) -> u64 {
    st.editor.revision() ^ (u64::from(st.ui.theme() == ThemeKind::Light) << 63)
}

/// Draws the editor's canvas through its view.
pub(crate) fn draw(
    editor: &Editor,
    surround: u32,
    renderer: &mut Renderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &wgpu::TextureView,
    size: (u32, u32),
) -> wgpu::CommandBuffer {
    let frame = editor.render_frame();
    let m = editor.to_screen();
    let surround = Rgba::from_rgb_hex(surround);
    // the checker under clear parts in Preferences › Canvas › Transparency's colours (read)
    renderer.set_checker(editor.prefs().checker);
    renderer.render(
        device,
        queue,
        &frame,
        target,
        size,
        [m.a, m.b, m.c, m.d, m.e, m.f],
        [surround.r, surround.g, surround.b, 1.0],
    )
}

#[uniffi::export]
impl Session {
    /// A session on a new document of the default size, in the desktop's workspace.
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Session::for_app(LayoutKind::Desktop, true)
    }

    /// A session for an app: the workspace it starts in, and whether it is the desktop app (it
    /// has a Quit).
    #[uniffi::constructor]
    pub fn for_app(kind: LayoutKind, desktop: bool) -> Arc<Self> {
        let s = Session::with_canvas(DEFAULT_SIZE.0, DEFAULT_SIZE.1, DEFAULT_DPI);
        s.with(|st| st.ui = Ui::new(kind, desktop));
        applog::stall::watch_place(&s.shared.place);
        s
    }

    /// A session on a new document of `width` × `height` pixels at `dpi`.
    #[uniffi::constructor]
    pub fn with_canvas(width: u32, height: u32, dpi: u32) -> Arc<Self> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        applog::init_system_log();
        let document = Document::new(width, height, dpi);
        log::info!("session on a {}×{} canvas at {} dpi", document.width, document.height, document.dpi);
        let editor = Editor::new(document);
        applog::private::know_names(editor.tools());
        let state = State {
            editor,
            ui: Ui::new(LayoutKind::Desktop, true),
            touches: touch::Touches::default(),
            window_size: (1, 1),
            reconfigure: true,
            stop: false,
            drawn: 0,
            #[cfg(feature = "paint")]
            shown: paint::over::Shown::default(),
            settings_dir: None,
            kept: None,
            kept_key: 0,
            tools_due: false,
            tool_entries: settings::Entries::default(),
            recovery: recovery::Recovery::default(),
            recovery_since: None,
            recovery_opened: None,
            weighed: None,
            kept_for_memory: None,
            undo_halved: None,
            resting: resting::Resting::default(),
            pens: Vec::new(),
            called_off: None,
            sub_tool_files: std::collections::HashMap::new(),
            #[cfg(test)]
            counts: Counts::default(),
        };
        Arc::new(Session {
            shared: Arc::new(Shared {
                state: Mutex::new(state),
                wake: Condvar::new(),
                started: Instant::now(),
                lag: Mutex::default(),
                frame: Mutex::default(),
                slow: Mutex::default(),
                slow_ui: Mutex::default(),
                late: Mutex::default(),
                place: Arc::default(),
                memory_told: Mutex::default(),
            }),
            #[cfg(any(target_os = "android", target_os = "ios"))]
            thread: std::sync::Mutex::new(None),
        })
    }

    pub fn canvas_size(&self) -> CanvasSize {
        self.edit(|e| {
            let (width, height) = e.canvas_size();
            CanvasSize { width, height }
        })
    }

    /// Changes whenever anything shown changes (the document or the interface).
    pub fn revision(&self) -> u64 {
        self.look(|st| st.editor.revision().wrapping_add(st.ui.revision().wrapping_mul(0x1_0000_0001)))
    }

    // ---- the screen ----

    /// The window, `width` × `height` pixels, `density` pixels an interface unit, the system's
    /// bars over `left`, `top`, `right` and `bottom` pixels. The interface is laid out inside it
    /// and the canvas fitted into the canvas window.
    pub fn set_viewport(&self, width: f32, height: f32, density: f32, left: f32, top: f32, right: f32, bottom: f32) {
        self.with(|st| st.ui.set_window(&mut st.editor, width, height, density, [left, top, right, bottom]));
    }

    /// The system's keyboard covers `height` pixels of the window's foot (0 while it is away). The
    /// interface isn't laid out anew: a typed text's launcher keeps clear of it.
    pub fn set_keyboard(&self, height: f32) {
        self.with(|st| st.ui.set_keyboard(&st.editor, height));
    }

    /// The canvas-to-screen map `[a, b, c, d, e, f]`: `(a·x + c·y + e, b·x + d·y + f)`.
    pub fn view_map(&self) -> Vec<f32> {
        self.edit(|e| {
            let m = e.to_screen();
            vec![m.a, m.b, m.c, m.d, m.e, m.f]
        })
    }

    /// The mouse's wheel turned by `notches` (positive away from the user) over screen point
    /// (`x`, `y`), Shift held or not.
    pub fn wheel(&self, x: f32, y: f32, notches: f32, shift: bool) {
        self.with(|st| {
            if !st.ui.wheel(x, y, notches) {
                st.touches.wheel(&mut st.editor, craftstudiopaint_engine::geom::Vec2::new(x, y), notches, shift);
            }
        });
    }

    /// The mouse moved over the window with no button down (screen pixels).
    pub fn hover(&self, x: f32, y: f32) {
        let now = self.shared.now();
        self.with_canvas_state(|st| {
            st.ui.set_clock(now);
            st.ui.hover(&mut st.editor, x, y)
        });
    }

    /// The mouse (or a hovering pen) left the window: nothing stays lit, no tooltip shows.
    pub fn hover_gone(&self) {
        self.with_canvas_state(|st| st.ui.hover_gone(&mut st.editor));
    }

    /// Zooms by `scale` round screen point (`x`, `y`): a trackpad's pinch.
    pub fn zoom_at(&self, x: f32, y: f32, scale: f32) {
        self.edit(|e| e.gesture(craftstudiopaint_engine::geom::Vec2::new(x, y), Default::default(), scale, 0.0));
    }

    /// A pointer event on the canvas; returns what it did beyond drawing and moving the canvas. Once
    /// every pointer of a report is in, read [`Session::ui_revision`] or [`Session::ui_frame`]: the
    /// canvas follows two fingers then.
    pub fn pointer(&self, event: PointerEvent) -> Option<TouchOutcome> {
        let _at = self.shared.place.at(At::Pointers);
        let arrived = self.shared.now();
        self.with_canvas_state(|st| self.shared.take_pointer(st, event, arrived))
    }

    /// One report of the system's pointers, its samples in order (those gathered since the last
    /// report first): all taken in at once, then the canvas follows two fingers to where they are,
    /// what isn't kept yet is looked at and the canvas is drawn, once for them all. Returns what the
    /// app has to read again.
    pub fn pointer_report(&self, samples: Vec<PointerSample>) -> PointerReport {
        let now = self.shared.now();
        self.report(samples.iter().map(|s| s.event(now)), now)
    }

    /// The system called off all that is down without saying what that was (one finger at the screen's
    /// corner stands for it all). The fingers are gone. A pen or a mouse may well go on: another device's
    /// pointer coming down is told this way too; without a sample for [`CALLED_OFF`] seconds what it was
    /// doing ends where it got to and is kept.
    pub fn touch_called_off(&self) -> PointerReport {
        let now = self.shared.now();
        self.with_canvas_state(|st| {
            applog::actions::remember("the system called the touch off");
            st.touch_called_off(now);
            st.reported(now)
        })
    }

    /// Pointer `id`'s lift won't come (the window lost the focus with it down): what it does on the canvas
    /// ends where it got to and is kept, and a press on the interface is called off.
    pub fn pointer_lost(&self, id: u64) {
        self.with(|st| {
            st.pens.retain(|p| *p != id);
            st.pointer_lost(id);
        });
    }

    /// A pointer event stamped with the session's clock (no tilt).
    pub fn pointer_now(
        &self,
        id: u64,
        phase: Phase,
        kind: PointerKind,
        x: f32,
        y: f32,
        pressure: f32,
        radius: f32,
    ) -> Option<TouchOutcome> {
        let time = self.shared.now();
        self.pointer(PointerEvent::new(id, phase, kind, x, y, pressure, radius, time))
    }

    /// A pointer sample `age` seconds old (a pen's samples batched by the system come late), with a
    /// pen's lean from upright (`tilt`, radians) and the way it leans on the screen (`azimuth`,
    /// radians as screen angles go), either not a number when unknown.
    pub fn pointer_sample(
        &self,
        id: u64,
        phase: Phase,
        kind: PointerKind,
        x: f32,
        y: f32,
        pressure: f32,
        radius: f32,
        tilt: f32,
        azimuth: f32,
        age: f64,
    ) -> Option<TouchOutcome> {
        let sample = PointerSample { id, phase, kind, x, y, pressure, radius, tilt, azimuth, age };
        self.pointer(sample.event(self.shared.now()))
    }

    /// The session's clock, seconds (for pointer events' times).
    pub fn now(&self) -> f64 {
        self.shared.now()
    }

    /// Time passes with the pen held: a stroke that sprays continuously lays more. True while one
    /// wants calling again.
    pub fn tick(&self) -> bool {
        let time = self.shared.now();
        self.with_canvas_state(|st| {
            st.editor.tick(time);
            st.editor.wants_ticks()
        })
    }

    pub fn gesture_settings(&self) -> GestureSettings {
        self.with(|st| st.touches.settings)
    }

    pub fn set_gesture_settings(&self, settings: GestureSettings) {
        self.with(|st| st.touches.settings = settings);
    }

    /// The system's own limits for a finger: how far it may move and still be held still (pixels), and how
    /// long a long press is (seconds). Without them: the usual ones.
    pub fn set_touch_limits(&self, slop: f32, hold: f64) {
        self.with(|st| st.touches.limits = touch::TouchLimits::told(slop, hold));
    }

    /// The keys held down that change what the pen and mouse do (Space, Shift, Ctrl, Alt).
    pub fn set_held_keys(&self, keys: HeldKeys) {
        self.with(|st| st.touches.set_keys(&mut st.editor, keys));
    }

    /// The pointer's buttons held, for the presses to come (the mouse's right and middle buttons,
    /// a pen's eraser end and side buttons): the modifier key settings say what a press with them
    /// does (as shipped the right button takes the eyedropper, the eraser end the eraser). Set
    /// before the press, cleared after its lift.
    pub fn set_pointer_buttons(&self, buttons: PointerButtons) {
        self.look(|st| st.touches.buttons = buttons.mask());
    }

    // ---- commands ----

    /// Does `command`; false when there was nothing to do.
    pub fn command(&self, command: Command) -> bool {
        applog::actions::remember(&format!("Cmd({command:?})"));
        self.edit(|e| commands::run(e, command))
    }

    /// A key pressed (a tool's letter, or see [`commands::shortcut`] for the names); true when it
    /// did something.
    pub fn key(&self, key: String, ctrl: bool, shift: bool, alt: bool) -> bool {
        let now = self.shared.now();
        self.with(|st| {
            if st.ui.key(&mut st.editor, &mut st.touches, &key, ctrl, shift, alt) {
                return true;
            }
            shortcuts::Keys::new(&key, ctrl, shift, alt)
                .is_some_and(|keys| st.ui.later_key(&mut st.editor, &mut st.touches, &keys, now))
        })
    }

    /// A key let go (named as [`Session::key`] names them); true when it changed something (a
    /// tool held for a moment gives back the one before).
    pub fn key_up(&self, key: String) -> bool {
        let now = self.shared.now();
        self.with(|st| st.ui.tool_key_up(&mut st.editor, &mut st.touches, &key, now))
    }

    // ---- the interface ----

    /// The interface as it shows now: its shapes, the canvas window's place, the field typed in.
    pub fn ui_frame(&self) -> UiFrame {
        let _at = self.shared.place.at(At::Interface);
        let began = self.shared.now();
        self.with(|st| self.shared.frame_read(st, began))
    }

    /// The selection's border as it shows now (it marches on by itself, the rest of the frame standing);
    /// none when none shows.
    pub fn ui_border(&self) -> Option<SelectionBorder> {
        let now = self.shared.now();
        self.look(|st| st.ui.border(&st.editor, now))
    }

    /// A picture the last frame named (`Shape::Image`), at the size it named.
    pub fn ui_image(&self, id: u64) -> Option<UiImage> {
        self.look(|st| st.ui.image(id, &st.editor))
    }

    /// Changes whenever the interface's own state changes (not with every stroke): an app redraws
    /// the interface when it does, and when a press ends. The sign under a refused stroke's
    /// pointer follows it, so its place counts too.
    pub fn ui_revision(&self) -> u64 {
        let now = self.shared.now();
        self.with_canvas_state(|st| {
            st.ui.set_clock(now);
            st.fingers_held(now);
            st.ui.shown_revision(&st.editor, &st.touches)
        })
    }

    /// Seconds until the interface changes on its own (a tip coming up, a finger held still on the canvas
    /// becoming a long press): an app reads the frame again then. Negative: it won't. The selection's
    /// border isn't told here: see `ui_border`.
    pub fn ui_wake_after(&self) -> f64 {
        let now = self.shared.now();
        self.look(|st| st.wakes_after(now))
    }

    /// Whether the device has a touch screen (the desktop app asks the system at start): the
    /// interface takes the touch sizes on one, the mouse sizes on one without (the measured
    /// rule; Preferences can change it).
    pub fn set_touch_screen(&self, touch: bool) {
        self.with(|st| st.ui.set_touch_screen(&mut st.editor, touch));
    }

    /// Whether the system asks apps for less motion: the foil window's picture then stands still until
    /// it is dragged.
    pub fn set_reduce_motion(&self, on: bool) {
        self.with(|st| st.ui.set_reduce_motion(on));
    }

    /// The memory in use as the system reports it, percent of the system's: the whole system's and
    /// this app's. The Information palette shows them (blank until an app tells them).
    pub fn set_memory_use(&self, system: u8, application: u8) {
        self.with(|st| {
            st.editor.mind_memory(application);
            st.ui.set_memory(Some((system, application)));
        });
    }

    /// The device's memory, bytes: what the undo steps may hold and how large a canvas is made follow it.
    pub fn set_device_memory(&self, total: u64) {
        self.with(|st| {
            st.ui.device_memory = (total > 0).then_some(total);
            st.weighed = None;
            resting::set_most_open(st.ui.device_memory);
        });
    }

    /// Looks at the memory in use (the tablet apps, every few seconds and when the system says it runs short):
    /// `low` when the system says so, and may then end the app.
    pub fn mind_memory(&self, low: bool) {
        if let Some(m) = memory::Memory::now() {
            if self.shared.state.lock().ui.device_memory != Some(m.total) {
                self.set_device_memory(m.total);
            }
            let (system, ours) = m.percents();
            self.set_memory_use(system, ours);
            self.tell_memory(&m, low);
        }
        if low {
            let now = self.shared.now();
            self.with(|st| {
                resting::mind_low(&self.shared, st);
                st.memory_low(now);
            });
        }
    }

    /// Keeps what isn't saved for the next start at once (the desktop app, its GPU's device lost).
    pub fn keep_recovery(&self) {
        let now = self.shared.now();
        self.with(|st| st.mind_recovery(now, true));
    }

    /// The system ends the app (its session's end, the PC shutting down): what the pointers do ends where
    /// it got to, and the settings and what isn't saved are kept for the next start, written before this
    /// returns. No file of the person's is touched. False: something not saved isn't kept (it can't be
    /// written, or the preferences say not to).
    pub fn keep_as_it_ends(&self) -> bool {
        let now = self.shared.now();
        let written = self.with(|st| {
            let pressing = st.ui.pressed_by().into_iter();
            for id in pressing.chain(std::mem::take(&mut st.pens)).collect::<Vec<_>>() {
                st.pointer_lost(id);
            }
            st.touches.all_lost(&mut st.editor);
            st.keep_if_changed(true);
            st.see_to_recovery(now, true);
            st.recovery.written()
        });
        settings::written();
        while !written() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        self.look(|st| {
            let unsaved = st.ui.unsaved_docs(&st.editor);
            unsaved.into_iter().all(|(doc, edits)| st.recovery.has(doc, edits))
        })
    }

    /// The Information palette's work time counts from this many seconds ago (the headless
    /// snapshots show a document open a while).
    pub fn set_work_time(&self, seconds: f64) {
        let now = self.shared.now();
        self.with(|st| {
            st.ui.set_clock(now);
            st.ui.set_work_time(seconds);
        });
    }

    /// The screen the app shows on: its width in pixels and in millimetres as the system reports
    /// them, and its pixels to one unit of the interface. Display resolution settings start from
    /// the resolution they make (without them: from 96 dpi).
    pub fn set_screen(&self, width_px: f32, width_mm: f32, unit: f32) {
        self.with(|st| st.ui.set_screen(width_px, width_mm, unit));
    }

    /// What the device is, for the layout picked by itself (Preferences can choose another). Call it
    /// before `set_settings_folder`: the class kept from the first start, and a kept choice, win.
    pub fn set_device(&self, device: DeviceFacts) {
        self.with(|st| st.ui.set_device(&mut st.editor, device));
    }

    /// Reads the settings kept in folder `path` (made when first kept) and puts them back, and
    /// keeps them there from now on. Call it once, after `set_touch_screen` (a kept choice of the
    /// interface's sizes beats the touch screen's rule).
    pub fn set_settings_folder(&self, path: String) {
        self.use_settings_folder(path);
        self.open_left();
    }

    /// `set_settings_folder` without the documents an earlier run left: `open_left` opens those, off the
    /// thread the interface is on.
    pub fn use_settings_folder(&self, path: String) {
        self.use_settings_but_tools(path);
        self.use_kept_tools();
    }

    /// `use_settings_folder` without the tools, which `use_kept_tools` puts back right after, off the thread
    /// the interface is on: with hundreds of brushes brought in reading their files takes seconds. The
    /// default tools are there meanwhile, and nothing is kept.
    pub fn use_settings_but_tools(&self, path: String) {
        let dir = std::path::PathBuf::from(path);
        let kept = settings::load(&dir).map(std::sync::Arc::new);
        let pages = pagefile::Store::new(&dir).map(std::sync::Arc::new);
        self.with(|st| {
            st.tools_due = true;
            if let Some(v) = &kept {
                settings::apply_all_but_tools(st, v);
                settings::apply_sub_view(&mut st.ui, v, &dir);
                settings::apply_watermark(&mut st.ui, v, &dir);
                crate::ui::materials::put_back(&mut st.ui, v, &dir);
            }
            st.ui.page_store = pages;
            st.settings_dir = Some(dir);
            st.kept = kept;
            st.kept_key = st.settings_key().wrapping_add(1);
            applog::tell("settings", &st.settings_said());
            if applog::runs::take_crashed() {
                st.ui.offer_log();
            }
        });
    }

    /// The tools as kept, after `use_settings_but_tools`: the files brought in are read without holding
    /// anything up, then the tools are put back at once (no stroke or press under way).
    pub fn use_kept_tools(&self) {
        let Some((dir, kept)) = self.look(|st| {
            let dir = st.settings_dir.clone().filter(|_| st.tools_due)?;
            Some((dir, st.kept.clone()))
        }) else {
            return;
        };
        let files = settings::load_sub_tool_files(&dir);
        let ahead = kept.as_ref().map(|v| settings::Ahead::read(v, &files)).unwrap_or_default();
        let busy = |st: &mut State| st.editor.stroking() || st.ui.pressing();
        let mut read = Some((files, ahead));
        while read.is_some() {
            if self.look(busy) {
                std::thread::sleep(std::time::Duration::from_millis(20));
                continue;
            }
            self.with(|st| {
                if busy(st) {
                    return;
                }
                let Some((files, mut ahead)) = read.take() else { return };
                st.sub_tool_files.extend(files);
                if let Some(v) = &kept {
                    settings::apply_kept_tools(st, v, &mut ahead);
                }
                st.tools_due = false;
                st.kept_key = st.settings_key().wrapping_add(1);
            });
        }
    }

    /// What an earlier run left unsaved when it stopped is open again, and is kept from now on. Once,
    /// after the settings' folder is known. The files are read without holding anything up.
    pub fn open_left(&self) {
        let Some(left) = self.with(|st| st.settings_dir.clone().map(|dir| st.recovery.begin(&dir))) else { return };
        let passed_over = left.passed_over;
        let found = left.read();
        let now = self.shared.now();
        self.with(|st| {
            for f in &found {
                let doc = st.ui.recovered(&mut st.editor, f);
                st.recovery.take_over(f, doc, st.editor.edits());
            }
            st.recovery_opened = Some(now);
            st.ui.tell_recovered(&found.into_iter().map(|f| f.name).collect::<Vec<_>>());
            if passed_over > 0 {
                st.ui.tell_passed_over(passed_over);
            }
        });
    }

    /// Keeps the settings now if they changed, and what isn't saved for the next start (the app going to
    /// the background, or closing).
    pub fn keep_settings(&self) {
        let now = self.shared.now();
        self.with(|st| {
            // off the screen (the tablet's and phone's app) no pointer's lift comes any more. The system
            // doesn't always say whose touch it calls off, and a stroke still counted as under way
            // would keep the settings and what isn't saved from being kept
            if !st.ui.desktop {
                st.touches.all_lost(&mut st.editor);
            }
            st.keep_if_changed(true);
            st.mind_recovery(now, true);
            st.recovery.asking(st.ui.place_asked_for());
        });
        settings::written();
        self.tell_stroke();
    }

    /// Lists the system's fonts (folders the platform keeps them in; the app names them): the
    /// text tool's font list holds them. Returns how many faces were new.
    pub fn use_font_folders(&self, folders: Vec<String>) -> u32 {
        let dirs: Vec<std::path::PathBuf> = folders.into_iter().map(std::path::PathBuf::from).collect();
        let n = craftstudiopaint_engine::fonts::register_folders(&dirs, 4);
        self.with(|st| st.ui.bump_revision());
        u32::try_from(n).unwrap_or(u32::MAX)
    }

    /// The save the prompt asked for was called off (its file dialog cancelled), or the folder asked for
    /// wasn't picked: what it was for (a new canvas, opening, quitting) stays undone.
    pub fn save_cancelled(&self) {
        self.with(|st| st.ui.save_cancelled());
    }

    /// The timelapse asked for by `UiRequest::ExportTimelapse` is to be made now: its frames, one
    /// after another, for the system's encoder; the interface shows how far it is. None when nothing was
    /// recorded. To be called, and its frames asked for, off the interface's thread; then `timelapse_ends`,
    /// however it went.
    pub fn timelapse_begin(&self) -> Option<Arc<timelapse::TimelapseFilm>> {
        let (reel, c) = self.look(|st| (st.editor.lapse().reel(), st.ui.lapse_choices));
        let film = Arc::new(reel.film(c.secs(), c.side(), c.aspect())?);
        self.with(|st| st.ui.lapse_begins(Arc::clone(&film)));
        Some(film)
    }

    /// The timelapse was written as `name`; or wasn't (`error`: why, the user is told); one stopped
    /// by the user ends without a word.
    pub fn timelapse_ends(&self, name: String, error: Option<String>) {
        self.with(|st| st.ui.lapse_ends(&name, error.as_deref()));
    }

    /// The app is asked to close (its window's close button): the prompt to save first when the
    /// document changed; `UiRequest::Quit` once it may.
    pub fn request_quit(&self) {
        self.with(|st| st.ui.request_quit(&mut st.editor));
    }

    /// What the interface asked of the app since the last call (files, leaving).
    pub fn take_requests(&self) -> Vec<UiRequest> {
        // the Sub View's picture opened as a document of its own (measured), here: no file to pick
        let open = self.look(|st| {
            std::mem::take(&mut st.ui.open_sub_view_picture)
                .then(|| st.ui.sub_view.picture().map(|p| (format!("{}.png", p.name), p.bytes.as_ref().clone())))
                .flatten()
        });
        if let Some((name, bytes)) = open {
            self.open_file(name, bytes);
        }
        let asked = self.with_canvas_state(|st| {
            let asked = st.ui.take_requests();
            // (taken: no more to read than before they were asked)
            st.ui.requests_taken();
            // closing as it should: what isn't saved was let go
            if asked.contains(&UiRequest::Quit) {
                st.recovery.close();
            }
            asked
        });
        if asked.contains(&UiRequest::ShareLog) {
            self.tell_stroke();
        }
        asked
    }

    /// Whether a text field is being typed in (its keys are the field's, not shortcuts).
    pub fn typing(&self) -> bool {
        self.with(|st| st.ui.field.is_some())
    }

    /// The text in the field being typed in changed.
    pub fn set_field_text(&self, text: String) {
        self.with(|st| st.ui.set_field_text(&mut st.editor, text));
    }

    /// The characters selected in the field being typed in (from, to, counted in characters;
    /// equal when only the caret shows), as the app's field reports them.
    pub fn set_field_selection(&self, from: u32, to: u32) {
        self.with(|st| st.ui.set_field_selection(&mut st.editor, from as usize, to as usize));
    }

    /// The field being typed in is done: its text taken (`commit`) or dropped.
    pub fn field_done(&self, commit: bool) {
        self.with(|st| st.ui.field_done(&mut st.editor, commit));
    }

    /// `file_bytes` kept whole in `folder` (the app's own) before it is written to the document at
    /// `location` (`name`: its file's name), as `keep_save` keeps bytes: the copy's number, to be copied
    /// over from `kept_save_path` and dropped by `save_done`. The file never passes through the app: a
    /// very large one needn't fit its memory. `doc`: the document the save was asked for
    /// (`asked_document`), whichever is shown by now.
    pub fn keep_file(
        &self,
        folder: String,
        location: String,
        name: String,
        kind: FileKind,
        doc: u64,
    ) -> Result<u64, SessionError> {
        let document = kind.is_document();
        self.file_into(kind, Some(doc), |write| saving::keep_with(&folder, &location, &name, document, |f| write(f)))
            .map_err(|e| SessionError::File { reason: e.to_string() })
    }

    /// The export of `kind` a batch asks for (`UiRequest::SaveInFolder`) kept in `folder` the same way before it
    /// is written to the document at `location` (named `name`).
    pub fn keep_export(
        &self,
        folder: String,
        location: String,
        name: String,
        kind: FileKind,
    ) -> Result<u64, SessionError> {
        self.file_into(kind, None, |write| saving::keep_with(&folder, &location, &name, false, |f| write(f)))
            .map_err(|e| SessionError::File { reason: e.to_string() })
    }

    /// `folder_bytes(file)` kept in `folder` the same way before it is written to the document at
    /// `location` (named `name`).
    pub fn keep_folder_file(
        &self,
        folder: String,
        location: String,
        name: String,
        file: String,
    ) -> Result<u64, SessionError> {
        saving::keep_save(folder, location, name, false, self.folder_bytes(file)?)
    }

    /// The document as a file of `kind`.
    pub fn file_bytes(&self, kind: FileKind) -> Result<Vec<u8>, SessionError> {
        self.file_of(kind, None)
    }

    /// Document `doc` (`asked_document`), whichever is shown by now, as a file of `kind`.
    pub fn document_bytes(&self, doc: u64, kind: FileKind) -> Result<Vec<u8>, SessionError> {
        self.file_of(kind, Some(doc))
    }

    /// The document the last save asked for (`UiRequest::Save`) is of: told with it, another may be
    /// shown by the time it is written.
    pub fn asked_document(&self) -> u64 {
        self.with(|st| st.ui.asked_document())
    }

    /// A place was picked for a document asked for by `UiRequest::Save` (`ask`), to be written as `kind`:
    /// false when a `.clip` file there would lose something: the user is asked first, and the save is
    /// asked for again when it is to go on.
    pub fn place_chosen(&self, name: String, location: String, kind: FileKind) -> bool {
        self.with(|st| st.ui.place_chosen(&mut st.editor, &name, &location, kind))
    }

    /// The file at `location` is about to be read to be opened, or (`saving`) the document asked for to be
    /// written there: the interface says so until `file_ends`. False when just that is under way already
    /// (a second tap): nothing is to be done then.
    pub fn file_begins(&self, saving: bool, location: String) -> bool {
        self.with(|st| {
            let doc = st.ui.asked_document();
            let edits = if doc == st.ui.shown_document() {
                st.editor.edits()
            } else {
                st.ui.parked_editor(doc).map_or(0, Editor::edits)
            };
            st.ui.file_begins(saving, &location, edits)
        })
    }

    /// What `file_begins` said is done, or failed.
    pub fn file_ends(&self, saving: bool, location: String) {
        self.with(|st| {
            st.ui.file_ends(saving, &location);
            // (the app was to close meanwhile)
            if st.ui.quit_due() {
                st.ui.request_quit(&mut st.editor);
            }
        });
    }

    /// Document `doc` couldn't be written as `name` at `location` (`reason`): the user is told. `gone`:
    /// its file isn't there any more, or this app may no longer write it: its next save asks where.
    pub fn save_failed(&self, doc: u64, name: String, location: String, reason: String, gone: bool) {
        let gone_said = if gone { " (its place is gone)" } else { "" };
        let why = applog::private::without_name(&reason, &name);
        applog::tell("save", &format!("{} couldn't be written{gone_said}: {why}", applog::private::kind_of(&name)));
        self.with(|st| st.ui.save_failed(doc, &name, &location, &reason, gone));
    }

    /// The document whose place was being picked as the system stopped the app, when it is open again
    /// (`open_left`): the file picked is written with it. Once.
    pub fn resumed_save(&self) -> Option<u64> {
        self.with(|st| st.ui.take_resumed())
    }

    /// File `name` at `location` (as asked for by `UiRequest::OpenLocation`, or picked) couldn't be read:
    /// the user is told `reason`, or, when it is `gone` (not there any more, or no longer this app's to
    /// read), what to do.
    pub fn open_failed(&self, name: String, location: String, reason: String, gone: bool) {
        // (the system may give a file it doesn't know any more a number for a name)
        let name = self.with(|st| st.ui.listed_name(&location)).unwrap_or(name);
        let why = applog::private::without_name(&reason, &name);
        let gone_said = if gone { " (it is gone)" } else { "" };
        applog::tell("open", &format!("{} couldn't be opened{gone_said}: {why}", applog::private::kind_of(&name)));
        self.with(|st| st.ui.open_failed(&name, &location, &reason, gone));
    }

    /// Whether the system `lent` the file at `location` only until the app ends: File › Recent leaves such
    /// a file out. Told before it is opened.
    pub fn set_lent(&self, location: String, lent: bool) {
        self.with(|st| st.ui.set_lent(location, lent));
    }

    /// `changed_outside` of document `doc`'s own file, whichever is shown.
    pub fn document_changed_outside(&self, doc: u64, size: Option<u64>, time: Option<i64>) -> ui::FileCheck {
        self.with(|st| st.ui.document_changed_outside(doc, size, time))
    }

    /// `looked_at` of document `doc`'s own file, whichever is shown.
    pub fn document_looked_at(&self, doc: u64, bytes: Vec<u8>) -> bool {
        self.with(|st| st.ui.document_looked_at(doc, &bytes))
    }

    /// Opens the whole copy of a save cut short, its document not written: as `open_file`, the document
    /// not saved.
    pub fn open_kept(&self, name: String, bytes: Vec<u8>) -> bool {
        if !self.open_file(name, bytes) {
            return false;
        }
        let now = self.shared.now();
        self.with(|st| {
            st.ui.not_saved();
            st.mind_recovery(now, true);
        });
        true
    }

    /// As `open_kept`, the copy read by the core from the file at `path` (`kept_save_path`): a very large
    /// one doesn't pass through the app's own memory, where it may not fit (and the app would stop at
    /// every start, the copy still there).
    pub fn open_kept_at(&self, name: String, path: String) -> bool {
        match std::fs::read(&path) {
            Ok(bytes) => self.open_kept(name, bytes),
            Err(e) => {
                log::warn!("reading the kept copy of a save: {e}");
                false
            }
        }
    }

    /// Where the export of `kind` asked by `UiRequest::ChooseExport` goes (`location`: a path,
    /// or the system's address for it; `name`: its file's name): its settings are asked next.
    pub fn export_chosen(&self, name: String, location: String, kind: FileKind) {
        self.with(|st| st.ui.export_chosen(&st.editor, &name, &location, kind));
    }

    /// The folder asked for by `UiRequest::ChooseFolder` (`location`: the system's address for
    /// it; `shown`: how it reads, e.g. its path).
    pub fn folder_chosen(&self, location: String, shown: String) {
        self.with(|st| st.ui.folder_chosen(&mut st.editor, &location, &shown));
    }

    /// A file picked for Story › Import Page(s) (`UiRequest::ImportPages`): a picture, `.clip` or
    /// PSD document, a new page of the work shown after its chosen page; false (the user told why)
    /// when it can't be read.
    pub fn import_page(&self, name: String, bytes: Vec<u8>) -> bool {
        if clip::is_clip(&bytes) {
            // its own bytes become the page's file, all they hold with them
            let read = subimport::guarded(|| clip::read(&bytes)).map(|_| self.page_taken(bytes));
            return self.with(|st| match read {
                Ok(file) => {
                    st.ui.import_page_file(file);
                    true
                }
                Err(e) => {
                    st.ui.tell(e);
                    false
                }
            });
        }
        let read = subimport::guarded(|| match imports::format_of(&bytes) {
            Some(imports::Format::Png) => imports::read_png(&name, &bytes),
            Some(imports::Format::Psd) => imports::read_psd(&name, &bytes),
            Some(imports::Format::Jpeg) => imports::read_jpeg(&name, &bytes),
            _ => Err(format!("{name} isn't a picture or a document that can be a page.")),
        });
        let read = read.and_then(|(doc, chosen)| Ok(self.page_taken(whole(clip::write(&doc, chosen))?)));
        self.with(|st| match read {
            Ok(file) => {
                st.ui.import_page_file(file);
                true
            }
            Err(e) => {
                st.ui.tell(e);
                false
            }
        })
    }

    /// The bytes of the file `UiRequest::WriteInFolder` names (a work's page or management file, a
    /// page's export).
    pub fn folder_bytes(&self, name: String) -> Result<Vec<u8>, SessionError> {
        let making = self.with(|st| {
            st.editor.flush();
            st.ui.folder_making(&st.editor, &name)
        });
        self.make(making.map_err(|reason| SessionError::File { reason })?)
    }

    /// When the file handed over next was last changed, as the system tells it (in the system's own
    /// unit; none where it doesn't): told before `open_file_at`, `drop_file`, `saved_at`, `read_in_folder`
    /// and `written_in_folder`, so that a change another program makes later is noticed.
    pub fn file_time(&self, time: Option<i64>) {
        self.with(|st| st.ui.file_time(time));
    }

    /// Asked before a file that is there is written over: the document's own in place
    /// (`UiRequest::Save` with no question and a document's kind; `name` empty), or a work's
    /// (`UiRequest::WriteInFolder`'s `name`). `size` and `time` are what the system says of it now. Not
    /// `Same`: nothing is written (`Read`: the file is read and handed to `looked_at` first).
    pub fn changed_outside(&self, name: String, size: Option<u64>, time: Option<i64>) -> ui::FileCheck {
        self.with(|st| st.ui.changed_outside(&name, size, time))
    }

    /// The file `changed_outside` asked to read: true when another program changed it (nothing is to be
    /// written: the user is asked).
    pub fn looked_at(&self, name: String, bytes: Vec<u8>) -> bool {
        self.with(|st| st.ui.looked_at(&name, &bytes))
    }

    /// The file `UiRequest::WriteInFolder` asked for was written (`ok`), or not.
    pub fn written_in_folder(&self, name: String, ok: bool) {
        self.with(|st| st.ui.written_in_folder(&mut st.editor, &name, ok));
    }

    /// The file `UiRequest::ReadInFolder` asked for: its bytes, or none when it couldn't be read.
    pub fn read_in_folder(&self, name: String, bytes: Option<Vec<u8>>) {
        let file = bytes.map(|b| self.page_taken(b));
        self.with(|st| st.ui.folder_file(&mut st.editor, &name, file));
    }

    /// The page `UiRequest::ReadPage` names, read and opened (off the thread the interface is on).
    pub fn read_page(&self, work: u64, file: String, new_tab: bool) {
        // (another was asked for since: that one opens instead)
        let asked = self.look(|st| {
            let page = st.ui.story.work(work)?.work.pages.iter().find(|p| p.file == file)?.bytes.clone();
            (new_tab || st.ui.story.still_asked(work, &file)).then_some(page)
        });
        let Some(page) = asked else { return };
        let room = self.room();
        let read = subimport::guarded(|| page.document_within(&room));
        self.with(|st| st.ui.page_read(&mut st.editor, work, &file, new_tab, false, read));
    }

    /// The file asked for by `UiRequest::SaveInFolder` was written (`ok`), or not.
    pub fn saved_in_folder(&self, ok: bool) {
        self.with(|st| st.ui.saved_in_folder(ok));
    }

    /// The file of `kind` was written as `name`.
    pub fn saved(&self, name: String, kind: FileKind) {
        self.with(|st| st.ui.saved(&mut st.editor, &name, kind, None));
    }

    /// The file of `kind` was written as `name` at `location` (a path, or the system's address
    /// for it): a project is saved there again next time, and File › Recent lists it.
    pub fn saved_at(&self, name: String, location: String, kind: FileKind) {
        applog::actions::remember(&format!("saved as {kind:?}"));
        self.with(|st| st.ui.saved(&mut st.editor, &name, kind, Some(location).filter(|l| !l.is_empty())));
    }

    /// Something went wrong with a file: the user is told `reason`.
    pub fn tell(&self, reason: String) {
        if let Some(said) = applog::private::notice(&reason) {
            applog::tell("files", &said);
        }
        self.with(|st| st.ui.tell(reason));
    }

    /// Opens file `name` from its bytes: a project file, a PNG or a PSD (by what the bytes are);
    /// false (the user told why) when it can't be read.
    pub fn open_file(&self, name: String, bytes: Vec<u8>) -> bool {
        self.open_file_at(name, String::new(), bytes)
    }

    /// Opens file `name` read from `location` (a path, or the system's address for it; empty when
    /// unknown): as `open_file`, the document opening beside the others (a new tab); our own
    /// project files are saved back there, and File › Recent lists it.
    pub fn open_file_at(&self, name: String, location: String, bytes: Vec<u8>) -> bool {
        let room = self.room();
        self.open_within(name, location, bytes, &room)
    }

    /// As `open_file_at`, the file read by the core from `path` (the file itself, or the shell's own copy
    /// of it, which can go once this returns): a large one doesn't pass through the shell's own memory,
    /// where it may not fit.
    pub fn open_file_from(&self, name: String, location: String, path: String) -> bool {
        let room = self.room();
        self.read_handed(&name, &path, &room).is_some_and(|bytes| self.open_within(name, location, bytes, &room))
    }

    /// As `drop_file`, the file read by the core from `path` (see `open_file_from`).
    pub fn drop_file_from(&self, name: String, location: String, path: String) -> bool {
        let room = self.room();
        self.read_handed(&name, &path, &room).is_some_and(|bytes| self.drop_file(name, location, bytes))
    }

    /// As `document_looked_at`, the file read by the core from `path` (see `open_file_from`).
    pub fn document_looked_at_from(&self, doc: u64, path: String) -> bool {
        std::fs::read(&path).is_ok_and(|bytes| self.document_looked_at(doc, bytes))
    }

    /// As `looked_at`, the file read by the core from `path` (see `open_file_from`).
    pub fn looked_at_from(&self, name: String, path: String) -> bool {
        std::fs::read(&path).is_ok_and(|bytes| self.looked_at(name, bytes))
    }

    /// As `import_page`, the file read by the core from `path` (see `open_file_from`).
    pub fn import_page_from(&self, name: String, path: String) -> bool {
        let room = self.room();
        self.read_handed(&name, &path, &room).is_some_and(|bytes| self.import_page(name, bytes))
    }

    /// As `read_in_folder`, the file read by the core from `path` (see `open_file_from`).
    pub fn read_in_folder_from(&self, name: String, path: String) {
        self.read_in_folder(name, std::fs::read(&path).ok());
    }

    /// Sub tool file `name` brought in (`UiRequest::ImportSubTool`, or dropped on the window): the
    /// sub tool, named after the file, goes at the end of the group in hand and is chosen
    /// (measured); the file is kept with the settings so it is there next time. False (the user
    /// told why) when it can't be read.
    pub fn import_sub_tool(&self, name: String, bytes: Vec<u8>) -> bool {
        self.await_tools();
        self.with(|st| match subimport::bring_in(st, &name, bytes) {
            Ok(_) => {
                st.ui.use_hand(&mut st.editor, &mut st.touches);
                true
            }
            Err(e) => {
                st.ui.tell(e);
                false
            }
        })
    }

    /// Tool group file or Photoshop brush file `name` brought in (measured: a new group named
    /// after the file at the end of the tool in hand's groups, chosen, each sub tool by its own
    /// name, numbered when the tool has it already; a brush file's presets as the tool in hand's
    /// kind); the file is kept with the settings so the group is there next time.
    pub fn import_tool_group(&self, name: String, bytes: Vec<u8>) -> bool {
        self.await_tools();
        self.with(|st| match subimport::bring_in_group(st, &name, bytes) {
            Ok(_) => {
                st.ui.use_hand(&mut st.editor, &mut st.touches);
                true
            }
            Err(e) => {
                st.ui.tell(e);
                false
            }
        })
    }

    /// The group in hand as a tool group file (`UiRequest::ExportToolGroup`).
    pub fn tool_group_file(&self) -> Result<Vec<u8>, SessionError> {
        self.with(|st| {
            let tools = st.editor.tools();
            let (Some(tool), Some(group)) = (tools.tool(), tools.group()) else {
                return Err(SessionError::File { reason: "There is no tool group.".to_owned() });
            };
            let items: Vec<sut::GroupItem> = group
                .sub_tools
                .iter()
                .filter(|s| s.op.is_none())
                .map(|s| sut::GroupItem::of(s, &s.name, (&tool.name, &group.name), &st.sub_tool_files))
                .collect();
            if items.is_empty() {
                return Err(SessionError::File { reason: "Only drawing sub tools can be exported.".to_owned() });
            }
            Ok(sut::write_group(&items))
        })
    }

    /// How many sub tools of the group in hand go out as files of their own
    /// (`UiRequest::ExportSubTools`), and each one's file name and file.
    pub fn group_sub_tool_count(&self) -> u32 {
        self.with(|st| {
            st.editor.tools().group().map_or(0, |g| g.sub_tools.iter().filter(|s| s.op.is_none()).count() as u32)
        })
    }

    pub fn group_sub_tool_name(&self, index: u32) -> String {
        self.with(|st| {
            st.editor
                .tools()
                .group()
                .and_then(|g| g.sub_tools.iter().filter(|s| s.op.is_none()).nth(index as usize))
                .map_or_else(String::new, |s| format!("{}.{}", s.name, sut::EXTENSION))
        })
    }

    pub fn group_sub_tool_bytes(&self, index: u32) -> Result<Vec<u8>, SessionError> {
        self.with(|st| {
            let tools = st.editor.tools();
            let (tool, group) = (tools.tool().map_or("", |t| t.name.as_str()), tools.group());
            let group_name = group.map_or("", |g| g.name.as_str());
            let sub = group
                .and_then(|g| g.sub_tools.iter().filter(|s| s.op.is_none()).nth(index as usize))
                .ok_or(SessionError::File { reason: "There is no such sub tool.".to_owned() })?;
            Ok(sut::write_one(&sut::GroupItem::of(sub, &sub.name, (tool, group_name), &st.sub_tool_files)))
        })
    }

    /// Colour set or swatch file `name` brought in (`UiRequest::ImportColourSet`): its colours a new
    /// set, named as the file says (a swatch file has no name: after the file), after the shown one
    /// and shown. False (the user told why) when it can't be
    /// read.
    pub fn import_colour_set(&self, name: String, bytes: Vec<u8>) -> bool {
        let read = cls::read(&name, &bytes);
        self.with(|st| match read {
            Ok(set) => {
                st.editor.edit_colours(|c, _| {
                    c.add_set(set);
                    true
                });
                st.ui.bump_revision();
                true
            }
            Err(e) => {
                st.ui.tell(e);
                false
            }
        })
    }

    /// The shown colour set as the file `name` the user picked (`UiRequest::ExportColourSet`): a
    /// swatch file when it ends in `.aco`, else a colour set file.
    pub fn colour_set_file(&self, name: String) -> Result<Vec<u8>, SessionError> {
        self.with(|st| {
            st.editor
                .colours()
                .set()
                .map(
                    |s| if name.to_ascii_lowercase().ends_with(".aco") { colours::write_aco(s) } else { cls::write(s) },
                )
                .ok_or_else(|| SessionError::File { reason: "There is no color set to export.".to_owned() })
        })
    }

    /// Workspace file `name` brought in (`UiRequest::ImportWorkspace`): registered under its name and
    /// shown, Workspace import settings asked first while they say so. False (the user told why) when
    /// it can't be read.
    pub fn import_workspace(&self, name: String, bytes: Vec<u8>) -> bool {
        self.with(|st| st.ui.import_workspace(&mut st.editor, &name, &bytes))
    }

    /// The workspace as it stands as the file `name` the user picked (`UiRequest::ExportWorkspace`).
    pub fn workspace_file(&self, name: String) -> Vec<u8> {
        self.with(|st| st.ui.workspace_file(&st.editor, &name))
    }

    /// Auto action set file `name` brought in (`UiRequest::ImportAutoActions`): a set more in the Auto
    /// Action palette, shown. False (the user told why) when it can't be read.
    pub fn import_auto_actions(&self, name: String, bytes: Vec<u8>) -> bool {
        self.with(|st| st.ui.import_auto_actions(&mut st.editor, &name, &bytes))
    }

    /// The auto action set shown as the file `name` the user picked (`UiRequest::ExportAutoActions`).
    pub fn auto_action_file(&self, name: String) -> Vec<u8> {
        self.with(|st| st.ui.auto_action_file(&name))
    }

    /// The sub tool in hand as a sub tool file (`UiRequest::ExportSubTool`).
    pub fn sub_tool_file(&self) -> Result<Vec<u8>, SessionError> {
        self.with(|st| {
            let tools = st.editor.tools();
            if tools.op().is_some() {
                return Err(SessionError::File { reason: "Only drawing sub tools can be exported.".to_owned() });
            }
            let sub = tools.sub_tool();
            let tool = tools.tool().map_or("", |t| t.name.as_str());
            let group = tools.group().map_or("", |g| g.name.as_str());
            Ok(sut::write_one(&sut::GroupItem::of(sub, &sub.name, (tool, group), &st.sub_tool_files)))
        })
    }

    /// A file dropped on the window, read from `location` (a path, or the system's address for
    /// it; empty when unknown): a sub tool file, a colour set, a workspace or an auto action set is
    /// brought in, anything else opens as File › Open would.
    pub fn drop_file(&self, name: String, location: String, bytes: Vec<u8>) -> bool {
        self.brought_in(name, bytes).unwrap_or_else(|(name, bytes)| self.open_file_at(name, location, bytes))
    }

    /// A picture picked (or taken) as `UiRequest::OpenPicture`, `OpenMatchPicture`, `PickPhoto` or
    /// `TakePhoto` asked: put on the canvas or on a new one, the watermark's, the Sub View's, or else one
    /// of Color Match's sources. Brushes picked there (who looks for how to bring one in finds File ›
    /// Import first) are brought in.
    pub fn add_picture(&self, name: String, bytes: Vec<u8>) -> bool {
        let (name, bytes) = match self.brought_in(name, bytes) {
            Ok(done) => return done,
            Err(picture) => picture,
        };
        if let Some(put) = self.picture_came(&name, &bytes) {
            return put;
        }
        self.with(|st| {
            if st.ui.picture_is_for(ui::importing::PictureFor::Watermark) {
                st.ui.watermark_picture(&name, &bytes)
            } else if st.ui.picture_is_for(ui::importing::PictureFor::SubView) {
                st.ui.add_sub_view_picture(&mut st.editor, &name, bytes)
            } else {
                st.ui.add_match_picture(&mut st.editor, &name, &bytes)
            }
        })
    }

    /// Whether any open document changed since it was last saved or opened.
    pub fn unsaved(&self) -> bool {
        self.with(|st| st.ui.unsaved_count(&st.editor) > 0)
    }

    /// The system's documents folder (its address and how it shows): Batch export starts there
    /// until another folder is chosen (measured).
    pub fn set_documents_folder(&self, location: String, shown: String) {
        self.with(|st| {
            if st.ui.batch_folder.is_none() && !location.is_empty() {
                st.ui.batch_folder = Some((location, shown));
            }
        });
    }

    /// The app reads and clears the system's clipboard (`UiRequest::PasteClipboard`,
    /// `UiRequest::ClaimClipboard`); until it says so, Paste takes only the app's own copy.
    pub fn set_system_clipboard(&self, on: bool) {
        self.with(|st| st.ui.system_clipboard = on);
    }

    /// A picture (PNG or JPEG bytes) read from the system's clipboard, as
    /// `UiRequest::PasteClipboard` asked: pasted on a new layer, or a new document of it. False
    /// (nothing done) when the bytes aren't a picture.
    pub fn paste_picture(&self, bytes: Vec<u8>, new_document: bool) -> bool {
        if !new_document && self.own_picture(&bytes[..]) {
            return false;
        }
        match imports::picture_rgba("clipboard", &bytes) {
            Ok((w, h, rgba)) => self.paste_pixels(w, h, rgba, new_document),
            Err(_) => false,
        }
    }

    /// The same with the picture's pixels: `width` × `height`, straight RGBA, rows from the top.
    pub fn paste_pixels(&self, width: u32, height: u32, rgba: Vec<u8>, new_document: bool) -> bool {
        if !new_document && self.own_picture((width, height, &rgba[..])) {
            return false;
        }
        self.with(|st| {
            if new_document {
                match editor::clipboard::document_of_picture(width, height, &rgba) {
                    Some(doc) => {
                        let name = st.ui.fresh_name();
                        st.ui.add_doc(&mut st.editor, doc, &name, false, None, FileKind::Project);
                        // measured: shown at 100 % (not past it), marked as changed
                        if st.editor.zoom() > 1.0 {
                            st.editor.actual_size();
                        }
                        st.editor.mark_edited();
                        true
                    }
                    None => false,
                }
            } else {
                st.editor.paste_picture(width, height, &rgba)
            }
        })
    }

    /// The system's clipboard held no picture: Paste takes the app's own copy (`shown`: Paste to
    /// shown position).
    pub fn paste_own(&self, shown: bool) -> bool {
        self.edit(|e| e.paste(shown))
    }

    /// What Copy or Cut took last as a PNG for the system's clipboard (`UiRequest::CopyPicture`):
    /// the layer alone, cut to what was selected; none when nothing was copied or it is empty.
    /// That picture pasted back in the app is the app's own copy (`paste_picture` says false).
    pub fn copied_picture(&self) -> Option<Vec<u8>> {
        let (layer, area, canvas, dpi) = self.with(|st| st.editor.copied())?;
        let (w, h, rgba) = editor::clipboard::picture_of(&layer, area, canvas, dpi)?;
        let png = editor::clipboard::png_of(w, h, &rgba, dpi)?;
        let own = picture_hash(&png[..]);
        self.with(|st| st.ui.own_picture = Some(own));
        Some(png)
    }

    /// The open documents' names in the tab bar's order, and which is shown.
    pub fn document_names(&self) -> Vec<String> {
        self.with(|st| st.ui.doc_names().0)
    }

    /// The window's title: the document's name (a star when unsaved), its size, resolution and
    /// zoom, and the app's name.
    pub fn title(&self) -> String {
        self.look(|st| st.ui.window_title(&st.editor))
    }

    /// Whether the window draws its own title bar and frame (the desktop on Windows, as the app we
    /// match does): the interface then draws the title bar with the window's buttons and asks for
    /// the window to move, minimise, maximise and resize (`UiRequest::Window`).
    pub fn set_own_title_bar(&self, own: bool) {
        self.with(|st| st.ui.set_own_title_bar(&mut st.editor, own));
    }

    /// Whether the window is maximised (its edges then don't resize it).
    pub fn set_window_maximised(&self, maximised: bool) {
        self.with(|st| st.ui.set_window_maximised(maximised));
    }

    /// The document's name (its file's, without the extension).
    pub fn document_name(&self) -> String {
        self.with(|st| st.ui.name.clone())
    }

    // ---- tools ----

    pub fn tool_state(&self) -> ToolState {
        self.edit(|e| {
            let s = e.settings();
            ToolState {
                tool: e.tools().tool().map_or(String::new(), |t| t.name.clone()),
                sub_tool: e.tools().sub_tool().name.clone(),
                size: s.size_px(),
                opacity: s.ink.opacity / 100.0,
                colour: e.colour().rgb_hex(),
                sub_colour: e.sub_colour().rgb_hex(),
                can_undo: e.can_undo(),
                can_redo: e.can_redo(),
                zoom: e.zoom(),
                rotation: e.rotation_degrees(),
                flipped: e.flipped(),
            }
        })
    }

    /// The brush size of the tool in hand, pixels.
    pub fn set_brush_size(&self, px: f32) {
        self.edit(|e| e.set_brush_size(px));
    }

    /// The opacity of the tool in hand, 0..1.
    pub fn set_opacity(&self, opacity: f32) {
        self.edit(|e| e.set_opacity(opacity));
    }

    /// The main colour, `0xRRGGBB`.
    pub fn set_colour(&self, rgb: u32) {
        // the colour wheel takes its hue too
        self.with(|st| st.ui.set_colour(&mut st.editor, Rgba::from_rgb_hex(rgb)));
    }

    /// The sub colour, `0xRRGGBB`.
    pub fn set_sub_colour(&self, rgb: u32) {
        self.edit(|e| e.set_sub_colour(Rgba::from_rgb_hex(rgb)));
    }

    pub fn swap_colours(&self) {
        self.edit(Editor::swap_colours);
    }

    // ---- the tool panel ----

    /// The tools, the tool in hand's groups and its group's sub tools.
    pub fn tool_panel(&self) -> ToolPanel {
        self.edit(|e| panels::tool_panel(e))
    }

    pub fn select_tool(&self, index: u32) -> bool {
        self.edit(|e| e.tools_mut().select_tool(index as usize))
    }

    pub fn select_group(&self, index: u32) -> bool {
        self.edit(|e| e.tools_mut().select_group(index as usize))
    }

    pub fn select_sub_tool(&self, index: u32) -> bool {
        self.edit(|e| e.tools_mut().select_sub_tool(index as usize))
    }

    /// The sub tool in hand's settings, as the panel shows them.
    pub fn property_rows(&self) -> Vec<PropertyRow> {
        self.edit(|e| panels::property_rows(e))
    }

    /// Sets a row of the panel (a slider's number, a toggle's 0 or 1, a choice's index).
    pub fn set_property(&self, item: u32, value: f32) -> bool {
        self.edit(|e| panels::set_property(e, item, value))
    }

    /// The sub tool in hand's settings back to its defaults.
    pub fn reset_sub_tool(&self) {
        self.edit(|e| e.tools_mut().reset_sub_tool());
    }

    // ---- the layer panel ----

    /// The layers, top first, and the buttons for the chosen one.
    pub fn layer_panel(&self) -> LayerPanel {
        self.edit(|e| layers::layer_panel(e))
    }

    /// Chooses layer `id` to work on.
    pub fn select_layer(&self, id: u64) -> bool {
        self.edit(|e| layers::select(e, id))
    }

    /// Runs a layer panel button.
    pub fn layer_action(&self, action: LayerAction) -> bool {
        self.edit(|e| layers::layer_action(e, action))
    }

    /// The chosen text layer's text.
    pub fn set_layer_text(&self, text: String) -> bool {
        self.edit(|e| layers::set_text(e, &text))
    }

    /// Shows or hides layer `id`.
    pub fn set_layer_visible(&self, id: u64, visible: bool) -> bool {
        self.edit(|e| e.set_layer_visible(id, visible))
    }

    /// Opens or closes folder `id` in the list.
    pub fn set_folder_open(&self, id: u64, open: bool) -> bool {
        self.edit(|e| e.set_folder_open(id, open))
    }

    /// The chosen layer's opacity, percent.
    pub fn set_layer_opacity(&self, percent: f32) -> bool {
        self.edit(|e| e.set_layer_opacity(percent / 100.0))
    }

    /// Gives the chosen layer the blending mode at `index` of the panel's list.
    pub fn set_layer_mode(&self, index: u32) -> bool {
        self.edit(|e| layers::set_layer_mode(e, index))
    }

    pub fn undo(&self) -> bool {
        self.edit(Editor::undo)
    }

    pub fn redo(&self) -> bool {
        self.edit(Editor::redo)
    }

    // ---- the window (Android, the iPad) ----

    /// Starts drawing into the window `window` (an id from `NativeWindows.acquire`, on the iPad from
    /// `acquire_layer`), `width` × `height` pixels. The session owns the window from here on.
    pub fn attach_window(&self, window: u64, width: u32, height: u32) -> Result<(), SessionError> {
        self.detach_window();
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            #[cfg(target_os = "ios")]
            use apple as window;
            let native =
                window::take(window).ok_or_else(|| SessionError::Window { reason: format!("no window {window}") })?;
            self.with(|st| {
                st.window_size = (width.max(1), height.max(1));
                st.stop = false;
                st.reconfigure = true;
                st.drawn = 0;
            });
            let shared = Arc::clone(&self.shared);
            let handle = std::thread::Builder::new()
                .name("craftstudiopaint-render".to_owned())
                .spawn(move || render::run(shared, native))
                .map_err(|e| SessionError::Window { reason: e.to_string() })?;
            *self.thread.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
            Ok(())
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let _ = (width, height);
            Err(SessionError::Window { reason: format!("only the tablet apps hand windows over (asked for {window})") })
        }
    }

    pub fn resize_window(&self, width: u32, height: u32) {
        self.with(|st| {
            let size = (width.max(1), height.max(1));
            if st.window_size != size {
                st.window_size = size;
                st.reconfigure = true;
            }
        });
    }

    /// Stops drawing and lets go of the window (call before the platform destroys it). Returns
    /// once the render thread has finished.
    pub fn detach_window(&self) {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let handle = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(handle) = handle {
                self.with(|st| st.stop = true);
                let _ = handle.join();
                self.with(|st| st.stop = false);
            }
        }
    }
}

/// The core's version, as both apps show it.
#[uniffi::export]
pub fn core_version() -> String {
    env!("CRAFTSTUDIOPAINT_VERSION").to_owned()
}

/// This build, as the log and the graphics start's record name it: the version, and the commit for
/// one made by the Release workflow (`0.0.1+137118c12`), as test builds share a version.
pub(crate) fn build_name() -> String {
    named_build(&core_version(), option_env!("GITHUB_SHA"))
}

/// `version` with the commit's first nine digits behind it, in one word (the start's record keeps
/// its words apart by spaces); the version alone when the commit isn't known.
pub(crate) fn named_build(version: &str, commit: Option<&str>) -> String {
    match commit.and_then(|c| c.get(..9)).filter(|c| c.bytes().all(|b| b.is_ascii_hexdigit())) {
        Some(short) => format!("{version}+{short}"),
        None => version.to_owned(),
    }
}

/// How many of the interface's texts an app keeps laid out: more than a tablet shows with every
/// palette open at once and each menu after another over them (counted: 208, and 417). With fewer kept than a frame has, each frame lays them all out again (the
/// one needed next is always the one just let go).
pub const TEXTS_KEPT: u32 = 512;

/// See [`TEXTS_KEPT`].
#[uniffi::export]
pub fn texts_kept() -> u32 {
    TEXTS_KEPT
}

/// The app's name (see [`APP_NAME`]).
#[uniffi::export]
pub fn app_name() -> String {
    APP_NAME.to_owned()
}

/// The project file's extension (without its dot).
#[uniffi::export]
pub fn project_extension() -> String {
    files::EXTENSION.to_owned()
}

/// The extension project files had before (still opened).
#[uniffi::export]
pub fn old_project_extension() -> String {
    files::OLD_EXTENSION.to_owned()
}

/// The `.clip` extension.
#[uniffi::export]
pub fn clip_extension() -> String {
    clip::EXTENSION.to_owned()
}

/// The format a save asked for as `asked` is written in at the place named `name`: what the name says
/// when the place was just `picked`, the document's own format when it goes back to its own file
/// ([`FileKind::written_at`]).
#[uniffi::export]
pub fn written_kind(asked: FileKind, name: String, picked: bool) -> FileKind {
    asked.written_at(&name, picked)
}

/// The system's faces the interface's text was set in ([`use_system_interface_faces`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SystemFaces {
    /// The menus', the tabs', the titles' and the tips'.
    pub interface: bool,
    /// The palettes' and the dialogs' words'.
    pub words: bool,
}

/// Sets the interface's text in the system's own fonts where the platform has those the app we match
/// uses (measured on Windows: Segoe UI in the menus, the tabs, the dialogs' titles and the tips;
/// Microsoft Sans Serif everywhere else, [`words_fonts`] naming those that stand in for it); which of
/// them were found. The desktop app calls it once before its first frame and paints with
/// [`engine::text::interface_face`] and [`engine::text::words_face`].
pub fn use_system_interface_faces() -> SystemFaces {
    // kept for as long as the app runs, as the built-in face is
    let kept = |bytes: Vec<u8>| -> &'static [u8] { Box::leak(bytes.into_boxed_slice()) };
    let interface = windows_fonts()
        .and_then(|dir| std::fs::read(dir.join("segoeui.ttf")).ok())
        .is_some_and(|face| craftstudiopaint_engine::text::set_interface_face(kept(face)));
    let words = words_fonts()
        .iter()
        .filter_map(|file| std::fs::read(file).ok())
        .any(|face| craftstudiopaint_engine::text::set_words_face(kept(face)));
    SystemFaces { interface, words }
}

/// Windows' own folder of fonts.
fn windows_fonts() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("WINDIR").or_else(|| std::env::var_os("SystemRoot")).filter(|_| cfg!(windows))?;
    Some(std::path::PathBuf::from(dir).join("Fonts"))
}

/// The files the palettes' and dialogs' words' face is looked for in, the first found taken: the
/// measured one, Microsoft Sans Serif (Windows has it, and so does macOS), then Arial, whose letters
/// are as wide, and on Linux, where neither comes with the system, Liberation Sans, made as wide as
/// Arial. Without any of them the words stay in the interface's face, at sizes fitted to the measured
/// room ([`ui`]'s `layout::words_text`).
fn words_fonts() -> Vec<std::path::PathBuf> {
    if let Some(dir) = windows_fonts() {
        return ["micross.ttf", "arial.ttf"].map(|f| dir.join(f)).to_vec();
    }
    let files: &[&str] = if cfg!(target_os = "macos") {
        &[
            "/System/Library/Fonts/Supplemental/Microsoft Sans Serif.ttf",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/Library/Fonts/Arial.ttf",
        ]
    } else if cfg!(target_os = "linux") {
        &[
            "/usr/share/fonts/truetype/msttcorefonts/Arial.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/liberation-sans-fonts/LiberationSans-Regular.ttf",
            "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
            "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
        ]
    } else {
        &[]
    };
    files.iter().map(std::path::PathBuf::from).collect()
}

/// The advances of the letters of `text`, one line of the interface's, where the system sets them on
/// whole pixels: on Windows in the system's faces (`system_face`: the interface's, else the words') at
/// a size that is a whole number of pixels, as the app we match leaves its text to it (measured: every
/// word looked at in its menus, tabs, palettes and dialogs to the pixel). None where the app sets them
/// as the face spaces them.
pub fn letter_advances(system_face: bool, text: &str, px: f32) -> Option<Vec<engine::text::LetterAdvance>> {
    use craftstudiopaint_engine::text as t;
    let (face, built_in) = if system_face {
        (t::interface_face(), t::interface_face_is_built_in())
    } else {
        (t::words_face(), t::words_face_is_built_in())
    };
    if built_in || !cfg!(windows) { None } else { whole_advances(face, text, px) }
}

/// [`engine::text::pixel_advances`] at `px` pixels where that is a whole number.
fn whole_advances(face: &[u8], text: &str, px: f32) -> Option<Vec<engine::text::LetterAdvance>> {
    let whole = px.round();
    let fits = (px - whole).abs() <= 0.02 && (1.0..=255.0).contains(&whole);
    if fits { craftstudiopaint_engine::text::pixel_advances(face, text, whole as u8) } else { None }
}

/// The folders the platform keeps its fonts in that apps may read (for `Session::use_font_folders`).
#[uniffi::export]
pub fn system_font_folders() -> Vec<String> {
    let var = |k: &str| std::env::var_os(k).map(std::path::PathBuf::from);
    let home = var("HOME");
    let mut out: Vec<std::path::PathBuf> = Vec::new();
    if cfg!(target_os = "android") {
        out.extend(["/system/fonts", "/product/fonts"].map(std::path::PathBuf::from));
    } else if cfg!(target_os = "windows") {
        out.extend(var("WINDIR").or_else(|| var("SystemRoot")).map(|w| w.join("Fonts")));
        out.extend(var("LOCALAPPDATA").map(|l| l.join("Microsoft").join("Windows").join("Fonts")));
    } else if cfg!(target_os = "ios") {
        out.push(std::path::PathBuf::from("/System/Library/Fonts"));
    } else if cfg!(target_os = "macos") {
        out.extend(["/System/Library/Fonts", "/Library/Fonts"].map(std::path::PathBuf::from));
        out.extend(home.map(|h| h.join("Library").join("Fonts")));
    } else {
        out.extend(["/usr/share/fonts", "/usr/local/share/fonts"].map(std::path::PathBuf::from));
        out.extend(
            var("XDG_DATA_HOME")
                .or_else(|| home.as_ref().map(|h| h.join(".local").join("share")))
                .map(|d| d.join("fonts")),
        );
        out.extend(home.map(|h| h.join(".fonts")));
    }
    out.into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

#[cfg(test)]
mod read_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn pen(s: &Session, phase: Phase, x: f32, pressure: f32) {
        s.pointer(PointerEvent::new(1, phase, PointerKind::Pen, x, 400.0, pressure, 0.0, 0.0));
    }

    #[test]
    fn a_new_session_holds_the_default_document() {
        let s = Session::new();
        assert_eq!(s.canvas_size(), CanvasSize { width: DEFAULT_SIZE.0, height: DEFAULT_SIZE.1 });
        let t = s.tool_state();
        // the pencil: 10 px at 90 % (our defaults sit within 3 % of the facts)
        assert_eq!((t.tool.as_str(), t.sub_tool.as_str()), ("Sketch", "Pencil"));
        assert!((t.size / 10.0 - 1.0).abs() <= 0.03 && (t.opacity / 0.9 - 1.0).abs() <= 0.03);
        assert_eq!((t.colour, t.sub_colour), (0x000000, 0xFFFFFF));
        assert!(!t.can_undo && !t.can_redo && !t.flipped);
        assert_eq!(app_name(), "Craft Studio Paint");
    }

    thread_local! {
        /// Tiles that couldn't be unpacked, made up for the files this thread makes.
        pub(crate) static LOST: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }

    #[test]
    fn no_file_is_handed_out_that_misses_a_part_of_the_picture() {
        let s = Session::with_canvas(32, 32, 72);
        let animation = |kind: animexport::AnimFormat| {
            s.with_ui(|ui, e, _| ui.anim_export = Some(animexport::AnimExport::first(kind, e.document())));
        };
        let kinds = [FileKind::Project, FileKind::Clip, FileKind::Png, FileKind::Psd, FileKind::Pdf];
        for lost in [0, 1] {
            LOST.set(lost);
            for kind in kinds {
                let made = s.file_bytes(kind);
                assert_eq!(made.is_err(), lost > 0, "{kind:?}");
                assert!(made.map_or_else(|e| e.to_string().contains(DAMAGED_TEXT), |b| !b.is_empty()), "{kind:?}");
            }
            animation(animexport::AnimFormat::Gif);
            assert_eq!(s.file_bytes(FileKind::Gif).is_err(), lost > 0);
            s.with_ui(|ui, _, _| ui.anim_export = None);
            LOST.set(0);
        }
        // (none ever was in these tests)
        assert_eq!(engine::raster::lost_tiles(), 0);
    }

    #[test]
    fn a_stroke_the_system_called_off_without_saying_whose_doesnt_stop_the_work_being_kept() {
        let dir = std::env::temp_dir().join(format!("craftstudiopaint-called-off-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::for_app(LayoutKind::Tablet, false);
        s.set_viewport(1280.0, 800.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        s.with_editor(|e| e.add_layer());
        // the pen, the system's pointer 0, draws; the system takes the screen, and the cancel the canvas
        // is handed names a finger numbered 0, not the pen
        let pointer = |phase, kind, x| {
            s.with(|st| st.touches.handle(&mut st.editor, PointerEvent::new(0, phase, kind, x, 400.0, 0.5, 0.0, 0.0)));
        };
        pointer(Phase::Down, PointerKind::Pen, 560.0);
        pointer(Phase::Move, PointerKind::Pen, 600.0);
        pointer(Phase::Cancel, PointerKind::Touch, 0.0);
        assert!(s.with_editor(|e| e.stroking()), "not the finger's stroke to end");
        // the app goes to the background: the stroke ends there, and what isn't saved is kept
        s.keep_settings();
        s.finish_recovery();
        assert!(!s.with_editor(|e| e.stroking()));
        let kept = std::fs::read_dir(dir.join("recovery")).map_or(0, |d| d.flatten().count());
        assert!(kept >= 2, "{kept} files kept");
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_made_while_a_transform_is_under_way_keeps_the_layer_as_it_was_before_it() {
        let s = Session::with_canvas(400, 300, 72);
        // a 200 × 100 box from (100, 100), its transform moved 50 px down and not confirmed
        s.with_editor(|e| {
            e.select_all();
            e.shrink_selection(100.0, false, true);
            e.fill_layer(Rgba::BLACK);
            e.deselect();
            assert!(e.transform_begin((false, false)));
            e.transform_set(|p, _, _| p.offset = engine::geom::Vec2::new(0.0, 50.0));
        });
        let bytes = s.file_bytes(FileKind::Project).unwrap();
        s.saved("Box.craft".into(), FileKind::Project);
        // called off: the document counts as saved, and its file holds it, not what the box showed
        s.with_editor(|e| assert!(e.transform_cancel()));
        assert!(!s.unsaved());
        let (doc, chosen) = files::read_project(&bytes).unwrap();
        let painted = doc.layer(chosen).unwrap().pixels.painted_bounds();
        assert_eq!(painted, engine::geom::IRect::new(100, 100, 300, 200));
        // nor is what a filter's or a correction's dialog shows before its OK
        s.with_editor(|e| {
            assert!(e.adjust_begin());
            e.adjust_show(Some(&editor::adjusting::Change::Correction(engine::adjust::Correction::Reverse)));
            assert_eq!(e.document().layer(chosen).unwrap().pixels.pixel(150, 150), [255; 4]);
        });
        let (doc, chosen) = files::read_project(&s.file_bytes(FileKind::Project).unwrap()).unwrap();
        assert_eq!(doc.layer(chosen).unwrap().pixels.pixel(150, 150), [0, 0, 0, 255]);
    }

    #[test]
    fn letters_go_on_whole_pixels_only_at_a_whole_size_in_a_system_face() {
        let built_in = engine::fonts::BUILT_IN;
        assert!(whole_advances(built_in, "Layer 1", 18.0).is_some_and(|a| a.len() == 7));
        // 9 1/3 units at 150 % is 14 px, whatever the last bit says
        assert!(whole_advances(built_in, "Layer 1", 14.0 / 1.5 * 1.5).is_some());
        for px in [16.5, 13.2, 0.0, -3.0, 400.0, f32::NAN, f32::INFINITY] {
            assert_eq!(whole_advances(built_in, "Layer 1", px), None, "{px}");
        }
        // the tests run in the built-in face, left as it spaces its letters
        assert_eq!(letter_advances(false, "Layer 1", 18.0), None);
        assert_eq!(letter_advances(true, "Animation", 18.0), None);
    }

    #[test]
    fn the_palettes_and_dialogs_words_are_as_wide_as_measured() {
        // the measured face is the first looked for on Windows
        if let Some(dir) = windows_fonts() {
            assert_eq!(words_fonts().first(), Some(&dir.join("micross.ttf")));
        }
        let Some(face) = words_fonts().iter().find_map(|f| std::fs::read(f).ok()) else {
            eprintln!("no system face: the measured widths left unchecked");
            return;
        };
        if !cfg!(windows) {
            return;
        }
        // the ink of words all over the interface at 150 %: a pixel of room before it and up to two
        // after (the reference's own, its letters on whole pixels at 18 px)
        for (text, ink) in [
            ("Pencil", 47.0),
            ("Mechanical pencil", 140.0),
            ("Sketch", 53.0),
            ("Add from downloads", 163.0),
            ("Default color set", 129.0),
            ("Normal", 55.0),
            ("Resolution:", 88.0),
            ("Working profile:", 124.0),
            ("Basic expression color:", 183.0),
            ("sRGB IEC61966-2.1 (Default)", 235.0),
            ("Automatically switch IME when typing text into panel(V)", 437.0),
        ] {
            let letters = whole_advances(&face, text, 18.0).expect("its letters");
            let wide: f32 = letters.iter().map(|l| l.whole).sum();
            assert!((0.0..=3.0).contains(&(wide - ink)), "{text}: {wide} px for {ink} of ink");
        }
    }

    #[test]
    fn a_new_documents_name_takes_the_local_date_either_side_of_midnight() {
        let now = applog::unix_now_ms() / 1000;
        let in_day = now.rem_euclid(86_400);
        let date = |days: i64| applog::date((now + days * 86_400) * 1000).replace('-', "");
        // half past eleven the evening before, and half past midnight the day after, where the user is
        for (offset, days) in [(-in_day - 1800, -1), (86_400 - in_day + 1800, 1)] {
            local_time::tell(Some(offset));
            let s = Session::new();
            let name = format!("Illustration {}", date(days));
            assert!(s.title().starts_with(&name), "{} for {name}", s.title());
            // New's own name, numbered past the one open
            assert_eq!(s.with_ui(|ui, _, _| ui.fresh_name()), format!("{name} 2"));
            let Some(ui::dialog::Dialog::NewCanvas(n)) = s.with_ui(|ui, e, t| {
                ui.act(e, t, ui::Action::New);
                ui.dialog.clone()
            }) else {
                panic!("New isn't open")
            };
            assert_eq!(n.name, format!("{name} 2"));
        }
        // in step with UTC, its own day
        local_time::tell(Some(0));
        let name = Session::new().title();
        assert!([0, 1].iter().any(|d| name.starts_with(&format!("Illustration {}", date(*d)))), "{name}");
        local_time::tell(None);
    }

    #[test]
    fn a_clip_saved_with_quick_mask_on_marks_its_layer() {
        // read: the Quick Mask's layer marked in the file, read back an ordinary selection layer in
        // the selection layers' colour (unmarked it would keep its red)
        let s = Session::new();
        s.with_editor(|e| {
            e.select_all();
            assert!(e.toggle_quick_mask());
        });
        let bytes = s.file_bytes(FileKind::Clip).expect("written");
        let (back, _, _) = clip::read(&bytes).expect("read");
        let l = back.layers.iter().find(|l| l.name == "Quick Mask").expect("the Quick Mask's layer");
        assert!(l.selection && l.colour.main.rgb_hex() == 0x008000, "{:?}", l.colour);
    }

    #[test]
    fn a_clip_opened_and_saved_over_its_file_keeps_the_layers_of_every_kind_in_it() {
        use craftstudiopaint_engine::document::Document;
        use craftstudiopaint_engine::text::TextBox;
        let dir = std::env::temp_dir().join(format!("craftstudiopaint-over-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let path = dir.join("Page.clip");
        let mut d = Document::new(120, 80, 72);
        let colour = craftstudiopaint_engine::colour::Rgba::BLACK;
        d.add_text(None, TextBox::new("Words", 20.0, 20.0, 20.0, colour));
        std::fs::write(&path, clip::write(&d, d.layers[0].id)).expect("written");
        let place = path.to_string_lossy().into_owned();
        let s = Session::new();
        assert!(s.open_file_at("Page.clip".into(), place.clone(), std::fs::read(&path).expect("read")));
        s.with_editor(|e| {
            e.add_layer();
            assert!(e.rename_layer("New"));
        });
        assert!(s.key("S".into(), true, false, false));
        let asked: Vec<UiRequest> = s.take_requests();
        let request = UiRequest::Save {
            name: "Page.clip".into(),
            kind: FileKind::Clip,
            ask: false,
            location: Some(place.clone()),
        };
        assert_eq!(asked, [request], "over the file, with no question");
        let bytes = s.file_bytes(FileKind::Clip).expect("whole");
        saving::write_whole(&path, &bytes).expect("written");
        s.saved_at("Page.clip".into(), place, FileKind::Clip);
        assert!(!s.unsaved());
        let (back, _, _) = clip::read(&std::fs::read(&path).expect("there")).expect("read");
        let names: Vec<&str> = back.layers.iter().map(|l| l.name.as_str()).collect();
        assert!(names.contains(&"New") && names.len() == 3, "{names:?}");
        assert_eq!(back.layers.iter().filter_map(|l| l.text.as_ref()).map(|t| t.text.as_str()).next(), Some("Words"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tool_key_let_go_after_the_hold_time_gives_back_the_tool_before() {
        let s = Session::new();
        let tool = |s: &Session| s.tool_state().tool;
        // let go at once: the switch stays (measured hold time 500 ms)
        assert!(s.key("J".into(), false, false, false));
        assert_eq!(tool(&s), "Blend");
        assert!(!s.key_up("J".into()));
        assert_eq!(tool(&s), "Blend");
        // with no hold time, any let-go gives the tool back; the key's repeats are taken
        s.with_editor(|e| e.set_prefs(crate::prefs::Prefs { tool_hold_ms: 0, ..e.prefs().clone() }));
        assert!(s.key("P".into(), false, false, false));
        let held = tool(&s);
        assert!(s.key("P".into(), false, false, false));
        assert_eq!(tool(&s), held);
        assert!(s.key_up("p".into()));
        assert_eq!(tool(&s), "Blend");
    }

    #[test]
    fn the_fingers_take_effect_when_the_app_reads_the_interface() {
        let s = Session::for_app(LayoutKind::Tablet, false);
        s.set_viewport(1600.0, 2560.0, 2.5, 0.0, 98.0, 0.0, 0.0);
        let (x, y) = s.with_editor(|e| (e.view_centre().x, e.view_centre().y));
        let finger = |id, phase, x: f32, age: f64| {
            s.pointer_sample(id, phase, PointerKind::Touch, x, y, 1.0, 0.0, f32::NAN, f32::NAN, age);
        };
        // a finger landed: the app is asked to look again once it has been held half a second
        assert!(s.ui_wake_after() < 0.0);
        let before = s.ui_revision();
        finger(1, Phase::Down, x, 0.0);
        let wake = s.ui_wake_after();
        assert!(wake > 0.4 && wake <= 0.505, "{wake}");
        assert_eq!((s.ui_revision(), s.with_editor(|e| e.colour().rgb_hex())), (before, 0));
        finger(1, Phase::Cancel, x, 0.0);
        assert!(s.ui_wake_after() < 0.0);
        // looked at then: the paper's white is picked, and the interface is read again
        finger(1, Phase::Down, x, 0.6);
        assert_ne!(s.ui_revision(), before);
        assert_eq!(s.with_editor(|e| e.colour().rgb_hex()), 0xFF_FFFF);
        finger(1, Phase::Up, x, 0.0);
        assert!(!s.with_editor(|e| e.can_undo()));
        // two fingers: the canvas follows once both are in and the app reads
        finger(1, Phase::Down, x - 100.0, 0.0);
        finger(2, Phase::Down, x + 100.0, 0.0);
        let was = s.view_map();
        finger(1, Phase::Move, x - 60.0, 0.0);
        finger(2, Phase::Move, x + 140.0, 0.0);
        s.ui_revision();
        let now = s.view_map();
        assert!((now[4] - was[4] - 40.0).abs() < 0.1 && (now[0] - was[0]).abs() < 1e-4, "{was:?} {now:?}");
    }

    #[test]
    fn the_interface_is_read_again_while_a_refused_strokes_sign_follows_the_finger() {
        // measured on the tablet: the sign follows the finger while it is down. The app reads the
        // interface again on a move only when this revision changes (seen on the device: the sign
        // stayed where the stroke began)
        let s = Session::for_app(LayoutKind::Tablet, false);
        s.set_viewport(1600.0, 2560.0, 2.5, 0.0, 98.0, 0.0, 0.0);
        let mid = s.with_editor(|e| e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(800.0, 600.0)));
        assert!(s.with_editor(|e| e.select_paper()));
        let finger = |phase, dx: f32| {
            s.pointer(PointerEvent::new(5, phase, PointerKind::Pen, mid.x + dx, mid.y, 0.5, 0.0, 0.0));
            s.ui_revision()
        };
        let before = s.ui_revision();
        let mut seen = vec![before, finger(Phase::Down, 0.0)];
        assert!(s.with(|st| st.touches.refused_at().is_some()), "the paper takes no stroke");
        for dx in [12.0, 24.0, 36.0] {
            seen.push(finger(Phase::Move, dx));
        }
        seen.push(finger(Phase::Up, 36.0));
        assert!(seen.windows(2).all(|w| w[0] != w[1]), "{seen:x?}");
        assert!(s.with(|st| st.touches.refused_at().is_none()), "lifted: the sign goes");
    }

    #[test]
    fn png_exports_are_packed_as_the_preference_asks() {
        let s = Session::new();
        for x in [100.0, 300.0, 500.0] {
            pen(&s, Phase::Down, x, 0.8);
            pen(&s, Phase::Move, x + 150.0, 0.8);
            pen(&s, Phase::Up, x + 150.0, 0.8);
        }
        let at = |level| {
            s.with(|st| {
                let p = crate::prefs::Prefs { png_level: level, ..st.editor.prefs().clone() };
                st.editor.set_prefs(p);
            });
            s.file_bytes(FileKind::Png).unwrap().len()
        };
        use crate::prefs::PngLevel;
        let (high, mid, low) = (at(PngLevel::High), at(PngLevel::Mid), at(PngLevel::Low));
        // a drawing packs smaller the higher the level
        assert!(high <= mid && mid < low, "{high} {mid} {low}");
    }

    #[test]
    fn the_first_window_fits_the_canvas_whatever_was_set_before_it() {
        // as the desktop app starts: the touch screen, the title bar and the modes told before the
        // window has a size
        for touch in [false, true] {
            for own_title in [false, true] {
                for simple in [false, true] {
                    let s = Session::new();
                    s.set_touch_screen(touch);
                    s.set_own_title_bar(own_title);
                    s.with(|st| st.ui.set_simple(&mut st.editor, simple));
                    s.set_viewport(2160.0, 1350.0, 1.5, 0.0, 0.0, 0.0, 0.0);
                    let zoom = || s.with_editor(|e| e.zoom());
                    let what = format!("touch {touch}, own title {own_title}, simple {simple}");
                    assert!(zoom() > 0.4, "{what}: {}", zoom());
                    // the window made larger: still the fitted view
                    let small = zoom();
                    s.set_viewport(2880.0, 1800.0, 1.5, 0.0, 0.0, 0.0, 0.0);
                    assert!(zoom() > small, "{what}: {small} {}", zoom());
                    // once there is a window, the title bar keeps the view
                    let large = zoom();
                    s.set_own_title_bar(!own_title);
                    assert!((zoom() - large).abs() < 1e-4, "{what}: {large} {}", zoom());
                }
            }
        }
    }

    #[test]
    fn the_session_draws_with_the_pen_undoes_and_redoes() {
        let s = Session::with_canvas(200, 100, 72);
        s.set_viewport(1280.0, 800.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        let r0 = s.revision();
        // inside the canvas window (the docks take the window's sides)
        pen(&s, Phase::Down, 560.0, 0.5);
        pen(&s, Phase::Move, 600.0, 0.7);
        pen(&s, Phase::Up, 640.0, 0.9);
        assert!(s.revision() != r0);
        let painted = || s.with_editor(|e| !e.document().layers[0].pixels.is_clear());
        assert!(painted() && s.tool_state().can_undo);
        assert!(s.undo());
        assert!(!painted() && s.tool_state().can_redo);
        assert!(s.redo());
        assert!(painted());
    }

    #[test]
    fn keys_and_commands_reach_the_editor() {
        let s = Session::with_canvas(200, 100, 72);
        assert!(s.key("E".into(), false, false, false));
        assert_eq!(s.tool_state().tool, "Eraser");
        assert!(!s.key("Q".into(), false, false, false));
        assert!(s.command(Command::Pen));
        s.set_brush_size(33.0);
        s.set_opacity(0.25);
        s.set_colour(0x123456);
        let t = s.tool_state();
        assert_eq!((t.tool.as_str(), t.size, t.opacity, t.colour), ("Pen", 33.0, 0.25, 0x123456));
        s.swap_colours();
        assert_eq!(s.tool_state().colour, 0xFFFFFF);
        s.set_held_keys(HeldKeys { space: true, ..HeldKeys::default() });
        s.set_viewport(1280.0, 800.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        let before = s.view_map();
        pen(&s, Phase::Down, 600.0, 1.0);
        pen(&s, Phase::Up, 620.0, 1.0);
        assert_eq!(s.view_map()[4], before[4] + 20.0);
        assert!(!s.tool_state().can_undo);
        s.zoom_at(10.0, 10.0, 2.0);
        assert!((s.tool_state().zoom / (before[0]) - 2.0).abs() < 1e-3);
        // the panel's lists and rows
        assert!(s.select_tool(3) && s.tool_state().tool == "Eraser");
        assert!(s.select_sub_tool(1) && s.tool_state().sub_tool == "Soft");
        assert!(!s.select_group(4));
        let rows = s.property_rows();
        assert!(rows.iter().any(|r| r.label == "Brush size"));
        assert!(s.set_property(1000, 120.0) && s.tool_state().size == 120.0);
        s.reset_sub_tool();
        // the soft eraser's 50 px, moved within 3 %
        assert!((s.tool_state().size / 50.0 - 1.0).abs() <= 0.03);
        assert_eq!(s.tool_panel().tools.len(), 12);
        assert!(!s.tick());
        let mut g = s.gesture_settings();
        g.finger_drawing = false;
        s.set_gesture_settings(g);
        assert!(!s.gesture_settings().finger_drawing);
    }

    #[test]
    fn the_pointers_buttons_reach_the_modifier_key_settings() {
        let s = Session::new();
        s.set_viewport(1280.0, 800.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        let mouse = |phase: Phase| {
            s.pointer(PointerEvent::new(1, phase, PointerKind::Mouse, 600.0, 400.0, 1.0, 0.0, 0.0));
        };
        // the right button held: the eyedropper (as shipped), nothing drawn
        s.set_colour(0x123456);
        s.set_pointer_buttons(PointerButtons { right: true, ..PointerButtons::default() });
        mouse(Phase::Down);
        mouse(Phase::Up);
        assert_ne!(s.tool_state().colour, 0x123456);
        assert!(!s.tool_state().can_undo);
        // let go: the press draws again
        s.set_pointer_buttons(PointerButtons::default());
        mouse(Phase::Down);
        mouse(Phase::Up);
        assert!(s.tool_state().can_undo);
    }

    #[test]
    fn the_screen_an_app_reports_starts_display_resolution_settings() {
        let s = Session::with_canvas(100, 100, 72);
        s.set_viewport(2560.0, 1440.0, 1.5, 0.0, 0.0, 0.0, 0.0);
        // 2560 px over the 328 mm the system gives: 198.2 dpi (measured), not the 96 without them
        s.set_screen(2560.0, 328.0, 1.5);
        s.with(|st| {
            st.ui.act(&mut st.editor, &mut st.touches, crate::ui::Action::PrintSize);
            st.ui.act(&mut st.editor, &mut st.touches, crate::ui::Action::DialogOk);
        });
        let f = s.ui_frame();
        let shows =
            |text: &str| f.shapes.iter().any(|s| matches!(s, crate::ui::Shape::Text { text: t, .. } if t == text));
        assert!(shows("198.2dpi") && !shows("96.0dpi"));
    }

    #[test]
    fn the_canvas_is_fitted_in_the_canvas_window_and_files_round_trip() {
        let s = Session::with_canvas(100, 100, 72);
        // a tablet at 2.5 pixels a unit, its status bar 60 pixels over the top
        s.set_viewport(3200.0, 2000.0, 2.5, 0.0, 60.0, 0.0, 0.0);
        let f = s.ui_frame();
        let top = s.view_map()[5] / 2.5;
        assert!(top >= f.canvas_y && f.canvas_y > 24.0 + 60.0 / 2.5, "{top} {}", f.canvas_y);
        assert!(!f.shapes.is_empty());
        // a press on the menu bar is the interface's; the canvas's starts no stroke
        s.pointer(PointerEvent::new(1, Phase::Down, PointerKind::Pen, 20.0, 60.0 + 10.0 * 2.5, 1.0, 0.0, 0.0));
        s.pointer(PointerEvent::new(1, Phase::Up, PointerKind::Pen, 20.0, 60.0 + 10.0 * 2.5, 1.0, 0.0, 0.0));
        assert!(!s.tool_state().can_undo);
        // the project's bytes open again; a PNG and a PSD can be had
        let bytes = s.file_bytes(FileKind::Project).expect("project");
        assert!(s.open_file("Test.craft".into(), bytes));
        assert_eq!(s.document_name(), "Test");
        assert!(!s.unsaved());
        assert!(!s.open_file("x".into(), b"nope".to_vec()));
        assert!(s.file_bytes(FileKind::Png).is_ok() && s.file_bytes(FileKind::Psd).is_ok());
    }

    #[test]
    fn windows_belong_to_the_tablet_apps() {
        let s = Session::new();
        if cfg!(not(target_os = "android")) {
            assert!(s.attach_window(1, 10, 10).is_err());
        }
        s.detach_window();
    }
}
