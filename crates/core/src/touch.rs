//! The canvas's pointers as the system gives them, turned into what they mean.
//!
//! - The pen (or a mouse) draws with the tool in hand (a mouse's strokes aren't stabilized). While
//!   keys are held it moves the view instead: Space drags the canvas along, Shift + Space turns it
//!   round the screen's middle, Ctrl + Space clicks zoom in a step at the pointer and Alt + Space
//!   out.
//! - The mouse's wheel zooms a step a notch round the pointer; with Shift it turns the canvas (as
//!   the modifier key settings have it as shipped). The mouse's other buttons and a pen's eraser
//!   end and side buttons do what those settings say (the right button the eyedropper, the eraser
//!   end the eraser).
//! - One finger draws (when finger drawing is on).
//! - Two fingers move, zoom and turn the canvas; a second finger soon after the first calls the
//!   first one's stroke off.
//! - A quick tap of two fingers undoes, of three redoes.

use craftstudiopaint_engine::geom::Vec2;

use crate::editor::{Editor, PenState};
use crate::modkeys::{self, Process, TempTool};

/// What kind of pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PointerKind {
    Touch,
    Pen,
    Mouse,
}

/// Where a pointer is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Phase {
    Down,
    Move,
    Up,
    Cancel,
}

/// One pointer event, in screen units, at `time` seconds.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PointerEvent {
    pub id: u64,
    pub phase: Phase,
    pub kind: PointerKind,
    pub x: f32,
    pub y: f32,
    /// 0..1 (a finger or mouse: 1).
    pub pressure: f32,
    /// The touch's larger radius in screen units, 0 when unknown.
    pub radius: f32,
    /// A pen's lean from upright, radians (not a number when unknown).
    pub tilt: f32,
    /// Which way a pen leans on the screen, radians as screen angles go: 0 to the right,
    /// clockwise positive (not a number when unknown).
    pub azimuth: f32,
    /// A pen's turn about its own axis, radians (0 when unknown).
    pub twist: f32,
    /// Seconds.
    pub time: f64,
}

impl PointerEvent {
    /// An event without a pen's tilt.
    pub fn new(
        id: u64,
        phase: Phase,
        kind: PointerKind,
        x: f32,
        y: f32,
        pressure: f32,
        radius: f32,
        time: f64,
    ) -> PointerEvent {
        PointerEvent { id, phase, kind, x, y, pressure, radius, tilt: f32::NAN, azimuth: f32::NAN, twist: 0.0, time }
    }

    /// The pen's state at this event, `pressure` as given.
    fn pen_state(&self, pressure: f32) -> PenState {
        PenState { pressure, tilt: self.tilt, azimuth: self.azimuth, twist: self.twist, time: self.time }
    }
}

/// The keys held down that change what the pen and mouse do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct HeldKeys {
    pub space: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// The touch settings.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct GestureSettings {
    pub finger_drawing: bool,
    pub rotate_with_two_fingers: bool,
    pub two_finger_tap_undo: bool,
    pub three_finger_tap_redo: bool,
}

impl Default for GestureSettings {
    fn default() -> GestureSettings {
        GestureSettings {
            finger_drawing: true,
            rotate_with_two_fingers: true,
            two_finger_tap_undo: true,
            three_finger_tap_redo: true,
        }
    }
}

/// A touch larger than this (interface units) is a palm, and ignored.
pub const PALM_RADIUS: f32 = 40.0;
/// A second finger this soon after the first (seconds) makes the first one's stroke a gesture.
pub const STROKE_GRACE: f64 = 0.25;
/// A tap lasts at most this long (seconds) and moves at most this far (interface units).
pub const TAP_TIME: f64 = 0.35;
pub const TAP_SLOP: f32 = 10.0;
/// How far a notch of the wheel scrolls the canvas when set to scroll (interface units, GUESS: as
/// far as a notch scrolls a palette's list).
pub const WHEEL_SCROLL: f32 = 40.0;

/// What a touch did beyond the editor's own changes, for the interface to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum TouchOutcome {
    Undo,
    Redo,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    at: Vec2,
    from: Vec2,
}

#[derive(Clone, Copy, Debug)]
struct Gesture {
    centre: Vec2,
    spread: f32,
    angle: f32,
}

#[derive(Clone, Copy, Debug)]
struct Tap {
    started: f64,
    fingers: usize,
    moved: bool,
}

/// What the pen, the mouse and a drawing finger do on the canvas: draw with the tool in hand, or
/// a view tool's or the eyedropper's job.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolMode {
    #[default]
    Draw,
    /// Drags the canvas along.
    Hand,
    /// Turns it round the screen's middle.
    Rotate,
    /// A click zooms in a step (with Alt out).
    Zoom,
    /// Takes the colour under the pointer.
    Eyedropper,
    /// Drags out a ruler of this kind (the ruler tool's sub tools, in order).
    Ruler(u8),
    /// The operation tool's sub tools, in order: 0 object (picks and changes lines and
    /// layers), 1 select layer (a press chooses the layer drawn there).
    Operation(u8),
    /// The correct line tool's sub tools (built: 0 control point).
    Correct(u8),
    /// The comic tool's frame border sub tools (see `editor::frames::FRAME_SUBS`).
    Frame(u8),
    /// The comic tool's balloon sub tools (see `editor::comic::BALLOON_SUBS`).
    Balloon(u8),
    /// The comic tool's flash, focus line and speed line sub tools (their place in
    /// `editor::comic::STREAM_SUBS`).
    Stream(u8),
    /// The figure tool's direct draw sub tools (see `editor::figures::FIGURE_SUBS`).
    Figure(u8),
    /// The liquify tool: a drag warps the layer under its disc.
    Liquify,
}

/// A pen or mouse drag moving the view while keys are held.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ViewDrag {
    /// Dragging the canvas along, from where the pointer was.
    Pan { id: u64, last: Vec2 },
    /// Turning it round the screen's middle, from the pointer's last angle there.
    Rotate { id: u64, last_angle: f32 },
    /// A zoom click, waiting for the pointer to lift.
    Zoom { id: u64 },
    /// Changing the brush size: from the pointer's first place across and the size then.
    Size { id: u64, from: f32, size: f32 },
}

/// The pointers down on the canvas.
#[derive(Debug, Default)]
pub struct Touches {
    fingers: Vec<Finger>,
    /// The pointer drawing, and when its stroke began.
    drawing: Option<(u64, f64)>,
    gesture: Option<Gesture>,
    /// Fingers lifted after a gesture don't draw until all are up.
    held: bool,
    tap: Option<Tap>,
    view_drag: Option<ViewDrag>,
    /// The pointer taking colours with the eyedropper.
    picking: Option<u64>,
    /// The pointer dragging out a ruler.
    ruling: Option<u64>,
    /// The pointer working the object tool.
    operating: Option<u64>,
    /// The keys that took the object tool for the moment (any of them let go ends it).
    object_keys: u32,
    /// The pointer whose stroke was refused, and where it is (screen points).
    refused: Option<(u64, Vec2)>,
    /// Wheel notches turned but not yet acted on (a trackpad turns it a little at a time).
    wheel: f32,
    pub keys: HeldKeys,
    /// The keyboard's keys held and the on-screen edge keyboard's: `keys` is either.
    physical: HeldKeys,
    edge: HeldKeys,
    pub settings: GestureSettings,
    pub mode: ToolMode,
    /// A tool's key held down (the temporary tool switch).
    pub tool_hold: Option<crate::commands::ToolHold>,
    /// The pointer's buttons held, as the shell tells them (the modifier key settings' bits).
    pub buttons: u32,
    /// The pointer drawing with a tool for the moment (the eraser, ...), and what to go back to.
    erasing: Option<(u64, crate::editor::ToolBack)>,
    /// The pointer dragging the selection with its pixels (Interlock selection and image), and
    /// where it pressed on the canvas.
    interlocking: Option<(u64, Vec2)>,
    /// A press set to Show Menu, and where it was made; where its menu opens once it lifts.
    menu: Option<(u64, Vec2)>,
    menu_at: Option<Vec2>,
}

impl Touches {
    /// Where the canvas's menu opens (screen points): a press set to Show Menu made there has
    /// lifted. Taken once.
    pub fn take_menu(&mut self) -> Option<Vec2> {
        self.menu_at.take()
    }

    /// Where the pointer whose stroke was refused is (screen points), while it is down.
    pub fn refused_at(&self) -> Option<Vec2> {
        self.refused.map(|(_, at)| at)
    }

    /// Takes one event; returns what it did beyond drawing and moving the canvas.
    pub fn handle(&mut self, e: &mut Editor, ev: PointerEvent) -> Option<TouchOutcome> {
        let at = Vec2::new(ev.x, ev.y);
        // a refused stroke's pointer is followed until it lifts
        if let Some((id, _)) = self.refused
            && id == ev.id
        {
            self.refused = matches!(ev.phase, Phase::Move).then_some((id, at));
        }
        if !at.is_finite() {
            return None;
        }
        let pressure = if ev.pressure.is_finite() && ev.pressure > 0.0 { ev.pressure.min(1.0) } else { 1.0 };
        match ev.kind {
            PointerKind::Pen | PointerKind::Mouse => {
                self.pen(e, ev, at, pressure);
                None
            }
            PointerKind::Touch => self.touch(e, ev, at),
        }
    }

    /// The keys held changed: Ctrl let go ends the object tool's moment (measured: what it
    /// picked goes).
    pub fn set_keys(&mut self, e: &mut Editor, keys: HeldKeys) {
        self.physical = keys;
        self.held_keys_changed(e);
    }

    /// The on-screen edge keyboard's keys held changed.
    pub fn set_edge_keys(&mut self, e: &mut Editor, keys: HeldKeys) {
        self.edge = keys;
        self.held_keys_changed(e);
    }

    fn held_keys_changed(&mut self, e: &mut Editor) {
        let (p, q) = (self.physical, self.edge);
        let keys = HeldKeys {
            space: p.space || q.space,
            shift: p.shift || q.shift,
            ctrl: p.ctrl || q.ctrl,
            alt: p.alt || q.alt,
        };
        // a key that took the object tool for the moment let go ends it (measured with Ctrl: what
        // it picked goes)
        if self.object_keys & !modkeys::mask(keys) != 0 {
            self.object_keys = 0;
            if self.mode == ToolMode::Draw {
                self.operating = None;
            }
            e.object_for_now_done();
        }
        self.keys = keys;
    }

    fn pen(&mut self, e: &mut Editor, ev: PointerEvent, at: Vec2, pressure: f32) {
        if self.tool_job(e, ev, at) {
            return;
        }
        // Shift and Alt (as the modifier keys give them) add to or take from a selection, and
        // square a shape
        let (shift, alt) = modkeys::shift_alt(e, self.mode, self.keys);
        e.set_held(shift, alt);
        e.set_finger(false);
        // Ctrl lets a transform's snapping go for the moment (read)
        e.set_ctrl(self.keys.ctrl);
        e.set_refer_switch(modkeys::switches_refer(e, self.mode, self.keys));
        match ev.phase {
            Phase::Down
                if self.mode == ToolMode::Draw
                    && modkeys::held_by(e, self.mode, modkeys::mask(self.keys) | self.buttons)
                        == Process::Tool(TempTool::Object) =>
            {
                // the object tool for the moment, on vector lines (measured with Ctrl)
                self.operating = e.object_press_for_now(at).then_some(ev.id);
                self.object_keys = if self.operating.is_some() { modkeys::mask(self.keys) } else { 0 };
            }
            Phase::Down => {
                // the pen takes over from a finger drawing
                if self.drawing.is_some() {
                    e.stroke_end();
                }
                // a mouse's strokes aren't stabilized (measured)
                let stabilized = ev.kind != PointerKind::Mouse;
                self.drawing = e.stroke_begin_as(at, ev.pen_state(pressure), stabilized).then_some((ev.id, ev.time));
                self.refused = (self.drawing.is_none() && e.refuses_strokes()).then_some((ev.id, at));
            }
            Phase::Move if self.drawing.is_some_and(|(id, _)| id == ev.id) => e.stroke_to(at, ev.pen_state(pressure)),
            Phase::Up if self.drawing.is_some_and(|(id, _)| id == ev.id) => {
                e.stroke_to(at, ev.pen_state(pressure));
                e.stroke_end();
                self.drawing = None;
            }
            Phase::Cancel if self.drawing.is_some_and(|(id, _)| id == ev.id) => {
                e.cancel_stroke();
                self.drawing = None;
            }
            _ => {}
        }
        // the eraser taken for the moment goes back to the tool in hand
        if let Some((id, was)) = self.erasing
            && id == ev.id
            && matches!(ev.phase, Phase::Up | Phase::Cancel)
        {
            self.erasing = None;
            e.tool_back(was);
        }
    }

    /// A view tool's or the eyedropper's part of the pointer (or the tool the keys held give for
    /// the moment); true when it took the event.
    fn tool_job(&mut self, e: &mut Editor, ev: PointerEvent, at: Vec2) -> bool {
        // a press set to Show Menu: its menu opens where it was made when it lifts (GUESS: at the
        // lift)
        if let Some((id, from)) = self.menu
            && id == ev.id
        {
            if matches!(ev.phase, Phase::Up | Phase::Cancel) {
                self.menu = None;
                self.menu_at = (ev.phase == Phase::Up).then_some(from);
            }
            return true;
        }
        // what the keys held and the pointer's buttons make of a press (Modifier Key Settings)
        let inputs = modkeys::mask(self.keys) | self.buttons;
        let held = if ev.phase == Phase::Down { modkeys::held_by(e, self.mode, inputs) } else { Process::None };
        if ev.phase == Phase::Down && self.for_the_moment(e, ev, held) {
            return true;
        }
        let viewing = matches!(self.mode, ToolMode::Hand | ToolMode::Rotate | ToolMode::Zoom);
        let view = matches!(
            held,
            Process::Tool(TempTool::Hand | TempTool::Rotate | TempTool::ZoomIn | TempTool::ZoomOut)
                | Process::BrushSize
        );
        if self.view_drag.is_some() || (ev.phase == Phase::Down && (view || viewing)) {
            self.drag_view(e, ev, at, held);
            return true;
        }
        match held {
            // the layer picker for the moment: the press chooses the layer drawn there (measured
            // with Ctrl + Shift)
            Process::Tool(TempTool::SelectLayer) => {
                if let Some(p) = e.screen_to_canvas(at) {
                    e.pick_layer_at(p);
                }
                return true;
            }
            Process::Tool(TempTool::Eyedropper) => self.picking = Some(ev.id),
            _ if ev.phase == Phase::Down && self.mode == ToolMode::Eyedropper => self.picking = Some(ev.id),
            _ => {}
        }
        // the pointer taking colours (the eyedropper's, or one for the moment)
        if let Some(id) = self.picking
            && id == ev.id
        {
            if matches!(ev.phase, Phase::Down | Phase::Move | Phase::Up) {
                e.pick_colour(at);
            }
            if matches!(ev.phase, Phase::Up | Phase::Cancel) {
                self.picking = None;
            }
            return true;
        }
        // the ruler tool drags out a ruler; the figure tool a figure, laid as a stroke
        if let ToolMode::Ruler(kind) = self.mode
            && ev.phase == Phase::Down
            && self.ruling.is_none()
        {
            self.ruling = e.ruler_begin(at, kind).then_some(ev.id);
            return true;
        }
        if let ToolMode::Figure(sub) = self.mode
            && ev.phase == Phase::Down
            && self.ruling.is_none()
        {
            self.ruling = e.figure_begin(at, sub).then_some(ev.id);
            return true;
        }
        // a selection tool's extra "Interlock selection and image" (Ctrl as shipped): with something
        // selected the drag moves the selection with the pixels under it, one undo step at the lift
        if ev.phase == Phase::Down
            && self.mode == ToolMode::Draw
            && self.interlocking.is_none()
            && modkeys::interlocks(e, self.mode, self.keys)
            && let Some(from) = e.interlock_begin(at)
        {
            self.interlocking = Some((ev.id, from));
            return true;
        }
        if let Some((id, from)) = self.interlocking
            && id == ev.id
        {
            match ev.phase {
                Phase::Move => e.interlock_to(from, at),
                Phase::Up => {
                    e.interlock_to(from, at);
                    e.interlock_end();
                    self.interlocking = None;
                }
                Phase::Cancel => {
                    e.interlock_cancel();
                    self.interlocking = None;
                }
                Phase::Down => {}
            }
            return true;
        }
        // a drawing sub tool's extra "Straight line" (Shift as shipped): a line dragged out from the
        // press, laid at the release
        if self.mode == ToolMode::Draw && held == Process::Aux(modkeys::STRAIGHT_LINE) && self.ruling.is_none() {
            self.ruling = e.straight_line_begin(at).then_some(ev.id);
            if self.ruling.is_some() {
                return true;
            }
        }
        if self.ruling == Some(ev.id) {
            match ev.phase {
                Phase::Move => e.ruler_to(at),
                Phase::Up => {
                    e.ruler_to(at);
                    e.ruler_end();
                    self.ruling = None;
                }
                Phase::Cancel => {
                    self.ruling = None;
                    e.ruler_to(at);
                    e.ruler_end();
                }
                Phase::Down => {}
            }
            return true;
        }
        if matches!(self.mode, ToolMode::Ruler(_) | ToolMode::Figure(_)) {
            return true;
        }
        // the object tool's moment with Ctrl held: its drag goes on
        if self.mode == ToolMode::Draw && self.operating == Some(ev.id) {
            match ev.phase {
                Phase::Move => e.object_to(at),
                Phase::Up | Phase::Cancel => {
                    if ev.phase == Phase::Up {
                        e.object_to(at);
                    }
                    e.object_release();
                    self.operating = None;
                }
                Phase::Down => {}
            }
            return true;
        }
        // the liquify tool: a drag warps the layer (the keys' "Flip liquify mode", Alt as
        // shipped, the opposite mode; their "Straight line", Shift as shipped, a line from the
        // press)
        if self.mode == ToolMode::Liquify {
            match ev.phase {
                Phase::Down if self.operating.is_none() => {
                    let flip = modkeys::extra(held) == Some(900);
                    let straight = held == Process::Aux(modkeys::STRAIGHT_LINE);
                    self.operating = e.liquify_press(at, flip, straight).then_some(ev.id);
                }
                Phase::Move if self.operating == Some(ev.id) => e.liquify_to(at, ev.pressure),
                Phase::Up | Phase::Cancel if self.operating == Some(ev.id) => {
                    if ev.phase == Phase::Up {
                        e.liquify_to(at, ev.pressure);
                    }
                    e.liquify_release();
                    self.operating = None;
                }
                _ => {}
            }
            return true;
        }
        // the frame border tools: a frame dragged, pressed corner by corner or drawn, a division
        if let ToolMode::Frame(sub) = self.mode {
            match ev.phase {
                Phase::Down if self.operating.is_none() => {
                    self.operating = e.frame_begin(at, sub).then_some(ev.id);
                }
                Phase::Move if self.operating == Some(ev.id) => e.frame_to(at),
                Phase::Up | Phase::Cancel if self.operating == Some(ev.id) => {
                    e.frame_to(at);
                    e.frame_release();
                    self.operating = None;
                }
                _ => {}
            }
            return true;
        }
        // the balloon, flash, focus and speed line tools: dragged, pressed out or drawn
        let comic = match self.mode {
            ToolMode::Balloon(s) => Some(crate::editor::comic::ComicTool::Balloon(s)),
            ToolMode::Stream(s) => Some(crate::editor::comic::ComicTool::Stream(s)),
            _ => None,
        };
        if let Some(tool) = comic {
            match ev.phase {
                Phase::Down if self.operating.is_none() => {
                    self.operating = e.comic_begin(at, tool).then_some(ev.id);
                }
                Phase::Move if self.operating == Some(ev.id) => e.comic_to(at),
                Phase::Up | Phase::Cancel if self.operating == Some(ev.id) => {
                    e.comic_to(at);
                    e.comic_release();
                    self.operating = None;
                }
                _ => {}
            }
            return true;
        }
        if let ToolMode::Correct(sub @ (crate::editor::correct::WIDTH_SUB | crate::editor::correct::REDRAW_SUB)) =
            self.mode
        {
            // Adjust line width: the drag changes the lines under the brush; Redraw vector line:
            // a stroke started on a line redraws it
            let redraw = sub == crate::editor::correct::REDRAW_SUB;
            match ev.phase {
                Phase::Down if self.operating.is_none() => {
                    let took = if redraw { e.redraw_press(at, ev.time) } else { e.width_press(at) };
                    self.operating = took.then_some(ev.id);
                }
                Phase::Move if self.operating == Some(ev.id) => {
                    if redraw {
                        e.redraw_to(at, ev.time);
                    } else {
                        e.width_to(at);
                    }
                }
                Phase::Up | Phase::Cancel if self.operating == Some(ev.id) => {
                    let up = ev.phase == Phase::Up;
                    if redraw {
                        // the release takes a last step where the pen lifts
                        e.redraw_release(up.then_some(at));
                    } else {
                        if up {
                            e.width_to(at);
                        }
                        e.width_release();
                    }
                    self.operating = None;
                }
                _ => {}
            }
            return true;
        }
        if self.mode == ToolMode::Correct(crate::editor::correct::REDRAW_WIDTH_SUB) {
            // Redraw vector line width: a stroke along a line lays its width by the pen's pressure
            match ev.phase {
                Phase::Down if self.operating.is_none() => {
                    self.operating = e.width_redraw_press(at, ev.pressure).then_some(ev.id);
                }
                Phase::Move if self.operating == Some(ev.id) => e.width_redraw_to(at, ev.pressure),
                Phase::Up | Phase::Cancel if self.operating == Some(ev.id) => {
                    // the lift takes no step of its own
                    e.width_redraw_release();
                    self.operating = None;
                }
                _ => {}
            }
            return true;
        }
        if self.mode == ToolMode::Correct(crate::editor::correct::PINCH_SUB) {
            // Pinch vector line: a press grabs a line, the drag pulls it (Shift as the keys give it)
            let (shift, alt) = modkeys::shift_alt(e, self.mode, self.keys);
            e.set_held(shift, alt);
            match ev.phase {
                Phase::Down if self.operating.is_none() => {
                    self.operating = e.pinch_press(at, ev.pressure).then_some(ev.id);
                }
                Phase::Move if self.operating == Some(ev.id) => e.pinch_to(at, ev.pressure),
                Phase::Up | Phase::Cancel if self.operating == Some(ev.id) => {
                    e.pinch_release((ev.phase == Phase::Up).then_some((at, ev.pressure)));
                    self.operating = None;
                }
                _ => {}
            }
            return true;
        }
        if let ToolMode::Correct(sub) = self.mode
            && sub > 0
        {
            // Simplify / Connect vector line: worked by dragging over the lines
            match ev.phase {
                Phase::Down if self.operating.is_none() => {
                    self.operating = e.fix_press(at).then_some(ev.id);
                }
                Phase::Move if self.operating == Some(ev.id) => e.fix_to(at),
                Phase::Up | Phase::Cancel if self.operating == Some(ev.id) => {
                    if ev.phase == Phase::Up {
                        e.fix_to(at);
                    }
                    e.fix_release();
                    self.operating = None;
                }
                _ => {}
            }
            return true;
        }
        if let ToolMode::Correct(_) = self.mode {
            match ev.phase {
                Phase::Down if self.operating.is_none() => {
                    // the keys' extra (add, delete, switch corner...) for this press
                    self.operating = e.point_press_as(at, modkeys::point_process(held)).then_some(ev.id);
                }
                Phase::Move if self.operating == Some(ev.id) => e.point_to(at),
                Phase::Up | Phase::Cancel if self.operating == Some(ev.id) => {
                    if ev.phase == Phase::Up {
                        e.point_to(at);
                    }
                    e.point_release();
                    self.operating = None;
                }
                _ => {}
            }
            return true;
        }
        if let ToolMode::Operation(sub) = self.mode {
            match (sub, ev.phase) {
                (0, Phase::Down) if self.operating.is_none() => {
                    self.operating = e.object_press(at).then_some(ev.id);
                }
                (1, Phase::Down) => {
                    if let Some(p) = e.screen_to_canvas(at) {
                        e.pick_layer_with(p, modkeys::extra(held));
                    }
                }
                (_, Phase::Move) if self.operating == Some(ev.id) => e.object_to(at),
                (_, Phase::Up | Phase::Cancel) if self.operating == Some(ev.id) => {
                    if ev.phase == Phase::Up {
                        e.object_to(at);
                    }
                    e.object_release();
                    self.operating = None;
                }
                _ => {}
            }
            return true;
        }
        false
    }

    /// A press's tool for the moment that the other paths don't take: the eraser (a pen's tail
    /// switch as shipped) or another of the tool set's tools, groups or sub tools draws in place of
    /// the tool in hand until the pointer lifts (GUESS for keys: taken at the press, not when they
    /// go down); a press set to Show Menu is kept from the tool and opens the canvas's menu; a
    /// pointer's button set to nothing or a tool's own use does nothing (GUESS). True when the
    /// press is taken.
    fn for_the_moment(&mut self, e: &mut Editor, ev: PointerEvent, held: Process) -> bool {
        if let Process::Tool(t @ (TempTool::Eraser | TempTool::Named(_))) = held
            && self.mode == ToolMode::Draw
        {
            let back = match e.prefs().modifier_keys.named_of(t).cloned() {
                Some(r) => e.tool_for_now(&r),
                None if t == TempTool::Eraser => e.eraser_for_now(),
                None => None,
            };
            self.erasing = back.map(|b| (ev.id, b));
            return false;
        }
        if held == Process::ShowMenu {
            self.menu = Some((ev.id, Vec2::new(ev.x, ev.y)));
            return true;
        }
        self.buttons != 0 && !matches!(held, Process::Tool(_) | Process::BrushSize | Process::View(_))
    }

    /// The angle of `at` round the screen's middle.
    fn angle_round_centre(e: &Editor, at: Vec2) -> f32 {
        let d = at - e.view_centre();
        d.y.atan2(d.x)
    }

    /// The mouse's wheel turned by `notches` (positive away from the user) over screen point
    /// `at`, as the modifier key settings say for the keys held (`shift`: the wheel's own event's
    /// Shift): as shipped each whole notch zooms a step in (away) or out round the pointer, and with
    /// Shift turns the canvas a rotation step (away: anticlockwise) round the screen's middle; the
    /// other view actions zoom the other way, or scroll the canvas up and down or across
    /// ([`WHEEL_SCROLL`] a notch, GUESS). The one-step pairs zoom a step a notch as the first pair
    /// does (GUESS).
    pub fn wheel(&mut self, e: &mut Editor, at: Vec2, notches: f32, shift: bool) {
        if !(notches.is_finite() && at.is_finite()) {
            return;
        }
        let view = match modkeys::wheel(e, self.mode, self.keys, shift) {
            Process::View(v) => v,
            _ => 0,
        };
        // a turn the other way starts afresh
        if self.wheel * notches < 0.0 {
            self.wheel = 0.0;
        }
        self.wheel += notches;
        let scroll = WHEEL_SCROLL * e.viewport().density;
        for _ in 0..64 {
            let step = if self.wheel >= 1.0 {
                1.0
            } else if self.wheel <= -1.0 {
                -1.0
            } else {
                break;
            };
            self.wheel -= step;
            let away = step > 0.0;
            match view {
                1 | 6 if away => e.zoom_in(Some(at)),
                1 | 6 => e.zoom_out(Some(at)),
                5 | 7 if away => e.zoom_out(Some(at)),
                5 | 7 => e.zoom_in(Some(at)),
                2 if away => e.rotate_by(-e.prefs().rotation_step),
                2 => e.rotate_by(e.prefs().rotation_step),
                3 => e.gesture(Vec2::ZERO, Vec2::new(0.0, scroll * step), 1.0, 0.0),
                4 => e.gesture(Vec2::ZERO, Vec2::new(scroll * step, 0.0), 1.0, 0.0),
                _ => {}
            }
        }
        // more than that at once is dropped
        self.wheel = self.wheel.clamp(-1.0, 1.0);
    }

    fn drag_view(&mut self, e: &mut Editor, ev: PointerEvent, at: Vec2, held: Process) {
        match (ev.phase, self.view_drag) {
            (Phase::Down, _) => {
                // the keys' tool for the moment, else the view tool in hand's (the zoom tool's
                // extra, Alt, zooms out)
                let tool = match (held, self.mode) {
                    (Process::Tool(t), _) => t,
                    (Process::BrushSize, _) => {
                        let size = e.settings().size_px();
                        self.view_drag = Some(ViewDrag::Size { id: ev.id, from: at.x, size });
                        return;
                    }
                    (Process::Aux(1), ToolMode::Zoom) => TempTool::ZoomOut,
                    (_, ToolMode::Zoom) => TempTool::ZoomIn,
                    (_, ToolMode::Rotate) => TempTool::Rotate,
                    _ => TempTool::Hand,
                };
                self.view_drag = Some(match tool {
                    TempTool::ZoomIn => {
                        e.zoom_in(Some(at));
                        ViewDrag::Zoom { id: ev.id }
                    }
                    TempTool::ZoomOut => {
                        e.zoom_out(Some(at));
                        ViewDrag::Zoom { id: ev.id }
                    }
                    TempTool::Rotate => ViewDrag::Rotate { id: ev.id, last_angle: Touches::angle_round_centre(e, at) },
                    _ => ViewDrag::Pan { id: ev.id, last: at },
                });
            }
            (Phase::Move | Phase::Up, Some(ViewDrag::Size { id, from, size })) if id == ev.id => {
                // GUESS: the size follows the pointer across, a canvas pixel a screen pixel
                e.set_brush_size(size + (at.x - from) / e.zoom().max(1e-3));
                if ev.phase == Phase::Up {
                    self.view_drag = None;
                }
            }
            (Phase::Move | Phase::Up, Some(ViewDrag::Pan { id, last })) if id == ev.id => {
                e.gesture(Vec2::ZERO, at - last, 1.0, 0.0);
                self.view_drag = (ev.phase == Phase::Move).then_some(ViewDrag::Pan { id, last: at });
            }
            (Phase::Move | Phase::Up, Some(ViewDrag::Rotate { id, last_angle })) if id == ev.id => {
                let angle = Touches::angle_round_centre(e, at);
                e.gesture(e.view_centre(), Vec2::ZERO, 1.0, wrap(angle - last_angle));
                self.view_drag = (ev.phase == Phase::Move).then_some(ViewDrag::Rotate { id, last_angle: angle });
            }
            (Phase::Up, Some(ViewDrag::Zoom { id })) if id == ev.id => self.view_drag = None,
            (Phase::Cancel, Some(_)) => self.view_drag = None,
            _ => {}
        }
    }

    fn touch(&mut self, e: &mut Editor, ev: PointerEvent, at: Vec2) -> Option<TouchOutcome> {
        let density = e.viewport().density;
        match ev.phase {
            Phase::Down => {
                if ev.radius.is_finite() && ev.radius > PALM_RADIUS * density {
                    return None;
                }
                e.set_finger(true);
                self.fingers.retain(|f| f.id != ev.id);
                self.fingers.push(Finger { id: ev.id, at, from: at });
                let n = self.fingers.len();
                match self.tap.as_mut() {
                    Some(t) => t.fingers = t.fingers.max(n),
                    None => self.tap = Some(Tap { started: ev.time, fingers: n, moved: false }),
                }
                if n == 1 && self.mode != ToolMode::Draw {
                    if self.settings.finger_drawing && !self.held {
                        self.tool_job(e, ev, at);
                    }
                } else if n == 1 {
                    if self.settings.finger_drawing && self.drawing.is_none() && !self.held {
                        self.drawing = e.stroke_begin(at, ev.pen_state(1.0)).then_some((ev.id, ev.time));
                        self.refused = (self.drawing.is_none() && e.refuses_strokes()).then_some((ev.id, at));
                    }
                } else if n == 2 {
                    self.view_drag = None;
                    self.refused = None;
                    self.picking = None;
                    // a second finger calls a ruler being dragged out off
                    if self.ruling.take().is_some() {
                        e.ruler_cancel();
                    }
                    // and the object tool's drag ends where it got to
                    if self.operating.take().is_some() {
                        e.object_release();
                    }
                    if let Some((id, began)) = self.drawing
                        && self.fingers.iter().any(|f| f.id == id)
                    {
                        if ev.time - began < STROKE_GRACE {
                            e.cancel_stroke();
                        } else {
                            e.stroke_end();
                        }
                        self.drawing = None;
                    }
                    self.start_gesture();
                }
                None
            }
            Phase::Move => {
                let slop = TAP_SLOP * density;
                let f = self.fingers.iter_mut().find(|f| f.id == ev.id)?;
                f.at = at;
                if f.at.distance(f.from) > slop
                    && let Some(t) = self.tap.as_mut()
                {
                    t.moved = true;
                }
                if self.drawing.is_some_and(|(id, _)| id == ev.id) {
                    e.stroke_to(at, ev.pen_state(1.0));
                } else if self.gesture.is_none()
                    && (self.view_drag.is_some()
                        || self.picking == Some(ev.id)
                        || self.ruling == Some(ev.id)
                        || self.operating == Some(ev.id))
                {
                    self.tool_job(e, ev, at);
                } else if self.gesture.is_some() {
                    self.move_gesture(e);
                }
                None
            }
            Phase::Up | Phase::Cancel => {
                let known = self.fingers.iter().any(|f| f.id == ev.id);
                if self.gesture.is_none()
                    && (self.view_drag.is_some()
                        || self.picking == Some(ev.id)
                        || self.ruling == Some(ev.id)
                        || self.operating == Some(ev.id))
                {
                    self.tool_job(e, ev, at);
                }
                self.fingers.retain(|f| f.id != ev.id);
                if self.drawing.is_some_and(|(id, _)| id == ev.id) {
                    if ev.phase == Phase::Up {
                        e.stroke_to(at, ev.pen_state(1.0));
                        e.stroke_end();
                    } else {
                        e.cancel_stroke();
                    }
                    self.drawing = None;
                }
                if self.gesture.is_some() {
                    if self.fingers.len() < 2 {
                        self.gesture = None;
                        self.held = true;
                    } else {
                        // the next two fingers carry on from where they are
                        self.start_gesture();
                    }
                }
                let mut outcome = None;
                if self.fingers.is_empty() {
                    self.held = false;
                    if let Some(t) = self.tap.take()
                        && known
                        && ev.phase == Phase::Up
                        && !t.moved
                        && ev.time - t.started <= TAP_TIME
                    {
                        if t.fingers == 2 && self.settings.two_finger_tap_undo {
                            e.undo();
                            outcome = Some(TouchOutcome::Undo);
                        } else if t.fingers == 3 && self.settings.three_finger_tap_redo {
                            e.redo();
                            outcome = Some(TouchOutcome::Redo);
                        } else if t.fingers == 1 && !self.settings.finger_drawing && e.transforming() {
                            // a finger's double tap may finish a transform (a drawing finger presses
                            // the canvas itself)
                            e.transform_double_press(at, ev.time);
                        }
                    }
                }
                outcome
            }
        }
    }

    /// The first two fingers' middle, spread and angle.
    fn pair(&self) -> Option<(Vec2, f32, f32)> {
        let (a, b) = (self.fingers.first()?.at, self.fingers.get(1)?.at);
        let d = b - a;
        Some((a.lerp(b, 0.5), d.length(), d.y.atan2(d.x)))
    }

    fn start_gesture(&mut self) {
        if let Some((centre, spread, angle)) = self.pair() {
            self.gesture = Some(Gesture { centre, spread, angle });
        }
    }

    fn move_gesture(&mut self, e: &mut Editor) {
        let Some((centre, spread, angle)) = self.pair() else { return };
        let Some(g) = self.gesture.as_mut() else { return };
        let scale = if g.spread > 1e-3 && spread > 1e-3 { spread / g.spread } else { 1.0 };
        let turn = if self.settings.rotate_with_two_fingers { wrap(angle - g.angle) } else { 0.0 };
        e.gesture(g.centre, centre - g.centre, scale, turn);
        *g = Gesture { centre, spread, angle };
    }
}

/// An angle brought within -π..π.
fn wrap(a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    let mut a = a % std::f32::consts::TAU;
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    } else if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Viewport;
    use craftstudiopaint_engine::document::Document;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(200, 100, 72));
        e.set_viewport(Viewport { width: 300.0, height: 200.0, density: 1.0, insets: [0.0; 4] });
        e
    }

    fn ev(id: u64, phase: Phase, kind: PointerKind, x: f32, y: f32, time: f64) -> PointerEvent {
        PointerEvent::new(id, phase, kind, x, y, 1.0, 0.0, time)
    }

    fn touch(
        t: &mut Touches,
        e: &mut Editor,
        id: u64,
        phase: Phase,
        x: f32,
        y: f32,
        time: f64,
    ) -> Option<TouchOutcome> {
        t.handle(e, ev(id, phase, PointerKind::Touch, x, y, time))
    }

    fn painted(e: &mut Editor) -> bool {
        e.flush();
        e.document().layers.iter().any(|l| !l.pixels.is_clear())
    }

    #[test]
    fn the_pen_draws() {
        let (mut e, mut t) = (editor(), Touches::default());
        t.handle(&mut e, ev(1, Phase::Down, PointerKind::Pen, 100.0, 100.0, 0.0));
        t.handle(&mut e, ev(1, Phase::Move, PointerKind::Pen, 150.0, 100.0, 0.1));
        t.handle(&mut e, ev(1, Phase::Up, PointerKind::Pen, 160.0, 100.0, 0.2));
        assert!(painted(&mut e) && e.can_undo() && !e.stroking());
    }

    #[test]
    fn a_cancelled_pen_stroke_leaves_nothing() {
        let (mut e, mut t) = (editor(), Touches::default());
        t.handle(&mut e, ev(1, Phase::Down, PointerKind::Pen, 100.0, 100.0, 0.0));
        t.handle(&mut e, ev(1, Phase::Move, PointerKind::Pen, 150.0, 100.0, 0.1));
        t.handle(&mut e, ev(1, Phase::Cancel, PointerKind::Pen, 150.0, 100.0, 0.2));
        assert!(!painted(&mut e) && !e.can_undo());
    }

    #[test]
    fn a_second_finger_soon_after_calls_the_stroke_off_and_moves_the_canvas() {
        let (mut e, mut t) = (editor(), Touches::default());
        touch(&mut t, &mut e, 1, Phase::Down, 100.0, 100.0, 0.0);
        touch(&mut t, &mut e, 1, Phase::Move, 110.0, 100.0, 0.05);
        assert!(painted(&mut e));
        touch(&mut t, &mut e, 2, Phase::Down, 200.0, 100.0, 0.1);
        assert!(!painted(&mut e) && !e.can_undo());
        let before = e.zoom();
        // spread from 90 to 180 apart: twice the zoom
        touch(&mut t, &mut e, 2, Phase::Move, 290.0, 100.0, 0.5);
        assert!((e.zoom() / before - 2.0).abs() < 1e-3);
        touch(&mut t, &mut e, 2, Phase::Up, 290.0, 100.0, 0.6);
        // the finger left behind doesn't draw
        touch(&mut t, &mut e, 1, Phase::Move, 50.0, 50.0, 0.7);
        touch(&mut t, &mut e, 1, Phase::Up, 50.0, 50.0, 0.8);
        assert!(!painted(&mut e));
    }

    #[test]
    fn two_fingers_turn_the_canvas_unless_turned_off() {
        let (mut e, mut t) = (editor(), Touches::default());
        t.settings.finger_drawing = false;
        touch(&mut t, &mut e, 1, Phase::Down, 100.0, 100.0, 0.0);
        touch(&mut t, &mut e, 2, Phase::Down, 200.0, 100.0, 0.0);
        // the second finger goes a quarter turn round the first
        touch(&mut t, &mut e, 2, Phase::Move, 100.0, 200.0, 0.5);
        assert!((e.rotation_degrees() - 90.0).abs() < 1e-2, "{}", e.rotation_degrees());
        touch(&mut t, &mut e, 2, Phase::Up, 100.0, 200.0, 0.6);
        touch(&mut t, &mut e, 1, Phase::Up, 100.0, 100.0, 0.6);
        t.settings.rotate_with_two_fingers = false;
        touch(&mut t, &mut e, 1, Phase::Down, 100.0, 100.0, 1.0);
        touch(&mut t, &mut e, 2, Phase::Down, 200.0, 100.0, 1.0);
        touch(&mut t, &mut e, 2, Phase::Move, 100.0, 200.0, 1.5);
        assert!((e.rotation_degrees() - 90.0).abs() < 1e-2);
    }

    #[test]
    fn a_long_stroke_is_kept_when_a_second_finger_comes() {
        let (mut e, mut t) = (editor(), Touches::default());
        touch(&mut t, &mut e, 1, Phase::Down, 100.0, 100.0, 0.0);
        touch(&mut t, &mut e, 1, Phase::Move, 150.0, 100.0, 0.5);
        touch(&mut t, &mut e, 2, Phase::Down, 200.0, 150.0, 1.0);
        assert!(painted(&mut e) && e.can_undo());
    }

    #[test]
    fn a_double_tap_finishes_a_transform_when_fingers_dont_draw() {
        let (mut e, mut t) = (editor(), Touches::default());
        t.settings.finger_drawing = false;
        e.fill_layer(craftstudiopaint_engine::colour::Rgba::BLACK);
        e.set_prefs(crate::prefs::Prefs { double_press_finish: true, ..e.prefs().clone() });
        assert!(e.transform_begin((false, false)));
        e.transform_set(|p, _, _| p.angle = 90.0);
        let steps = e.history_done();
        touch(&mut t, &mut e, 1, Phase::Down, 150.0, 100.0, 1.0);
        touch(&mut t, &mut e, 1, Phase::Up, 150.0, 100.0, 1.05);
        assert!(e.transforming());
        touch(&mut t, &mut e, 2, Phase::Down, 152.0, 101.0, 1.3);
        touch(&mut t, &mut e, 2, Phase::Up, 152.0, 101.0, 1.35);
        assert!(!e.transforming());
        assert_eq!(e.history_done(), steps + 1);
    }

    #[test]
    fn two_finger_tap_undoes_and_three_redoes() {
        let (mut e, mut t) = (editor(), Touches::default());
        t.handle(&mut e, ev(9, Phase::Down, PointerKind::Pen, 100.0, 100.0, 0.0));
        t.handle(&mut e, ev(9, Phase::Up, PointerKind::Pen, 120.0, 100.0, 0.1));
        assert!(painted(&mut e));
        touch(&mut t, &mut e, 1, Phase::Down, 100.0, 100.0, 1.0);
        touch(&mut t, &mut e, 2, Phase::Down, 150.0, 100.0, 1.02);
        touch(&mut t, &mut e, 1, Phase::Up, 100.0, 100.0, 1.1);
        assert_eq!(touch(&mut t, &mut e, 2, Phase::Up, 150.0, 100.0, 1.12), Some(TouchOutcome::Undo));
        assert!(!painted(&mut e));
        for (id, x) in [(1, 100.0), (2, 150.0), (3, 200.0)] {
            touch(&mut t, &mut e, id, Phase::Down, x, 100.0, 2.0);
        }
        touch(&mut t, &mut e, 1, Phase::Up, 100.0, 100.0, 2.1);
        touch(&mut t, &mut e, 2, Phase::Up, 150.0, 100.0, 2.1);
        assert_eq!(touch(&mut t, &mut e, 3, Phase::Up, 200.0, 100.0, 2.15), Some(TouchOutcome::Redo));
        assert!(painted(&mut e));
        // too slow for a tap
        touch(&mut t, &mut e, 1, Phase::Down, 100.0, 100.0, 3.0);
        touch(&mut t, &mut e, 2, Phase::Down, 150.0, 100.0, 3.0);
        touch(&mut t, &mut e, 1, Phase::Up, 100.0, 100.0, 4.0);
        assert_eq!(touch(&mut t, &mut e, 2, Phase::Up, 150.0, 100.0, 4.0), None);
        // turned off
        t.settings.two_finger_tap_undo = false;
        touch(&mut t, &mut e, 1, Phase::Down, 100.0, 100.0, 5.0);
        touch(&mut t, &mut e, 2, Phase::Down, 150.0, 100.0, 5.0);
        touch(&mut t, &mut e, 1, Phase::Up, 100.0, 100.0, 5.1);
        assert_eq!(touch(&mut t, &mut e, 2, Phase::Up, 150.0, 100.0, 5.1), None);
        assert!(painted(&mut e));
    }

    #[test]
    fn palms_are_ignored_and_finger_drawing_can_be_off() {
        let (mut e, mut t) = (editor(), Touches::default());
        let mut palm = ev(9, Phase::Down, PointerKind::Touch, 100.0, 100.0, 0.0);
        palm.radius = 60.0;
        t.handle(&mut e, palm);
        assert!(!e.stroking());
        t.settings.finger_drawing = false;
        touch(&mut t, &mut e, 1, Phase::Down, 100.0, 100.0, 1.0);
        touch(&mut t, &mut e, 1, Phase::Move, 150.0, 100.0, 1.1);
        touch(&mut t, &mut e, 1, Phase::Up, 150.0, 100.0, 1.2);
        assert!(!painted(&mut e));
    }

    #[test]
    fn held_keys_make_the_pen_move_the_view() {
        let (mut e, mut t) = (editor(), Touches::default());
        // Space: the canvas follows the drag
        t.keys = HeldKeys { space: true, ..HeldKeys::default() };
        let start = e.to_screen().apply(Vec2::ZERO);
        t.handle(&mut e, ev(0, Phase::Down, PointerKind::Mouse, 100.0, 100.0, 0.0));
        t.handle(&mut e, ev(0, Phase::Move, PointerKind::Mouse, 130.0, 90.0, 0.1));
        // the key let go mid-drag: the drag still ends as it began
        t.keys = HeldKeys::default();
        t.handle(&mut e, ev(0, Phase::Up, PointerKind::Mouse, 140.0, 90.0, 0.2));
        assert!(e.to_screen().apply(Vec2::ZERO).distance(start + Vec2::new(40.0, -10.0)) < 1e-3);
        assert!(!painted(&mut e));
        // Shift + Space: a quarter turn round the middle
        t.keys = HeldKeys { space: true, shift: true, ..HeldKeys::default() };
        let c = e.view_centre();
        t.handle(&mut e, ev(0, Phase::Down, PointerKind::Pen, c.x + 50.0, c.y, 1.0));
        t.handle(&mut e, ev(0, Phase::Move, PointerKind::Pen, c.x, c.y + 50.0, 1.1));
        t.handle(&mut e, ev(0, Phase::Up, PointerKind::Pen, c.x, c.y + 50.0, 1.2));
        assert!((e.rotation_degrees() - 90.0).abs() < 1e-2);
        // Ctrl + Space: a click zooms in a step; Alt + Space out
        let z = e.zoom();
        t.keys = HeldKeys { space: true, ctrl: true, ..HeldKeys::default() };
        t.handle(&mut e, ev(0, Phase::Down, PointerKind::Mouse, 100.0, 100.0, 2.0));
        t.handle(&mut e, ev(0, Phase::Up, PointerKind::Mouse, 100.0, 100.0, 2.1));
        let zoomed = e.zoom();
        assert!(zoomed > z);
        t.keys = HeldKeys { space: true, alt: true, ..HeldKeys::default() };
        t.handle(&mut e, ev(0, Phase::Down, PointerKind::Mouse, 100.0, 100.0, 3.0));
        t.handle(&mut e, ev(0, Phase::Up, PointerKind::Mouse, 100.0, 100.0, 3.1));
        assert!(e.zoom() < zoomed);
        assert!(!painted(&mut e) && !e.can_undo());
        // keys up: the pen draws again
        t.keys = HeldKeys::default();
        t.handle(&mut e, ev(0, Phase::Down, PointerKind::Pen, 100.0, 100.0, 4.0));
        t.handle(&mut e, ev(0, Phase::Up, PointerKind::Pen, 120.0, 100.0, 4.1));
        assert!(painted(&mut e));
    }

    #[test]
    fn the_wheel_zooms_a_step_a_notch_and_with_shift_turns() {
        let (mut e, mut t) = (editor(), Touches::default());
        let at = Vec2::new(40.0, 60.0);
        let under = e.screen_to_canvas(at).unwrap();
        let z = e.zoom();
        t.wheel(&mut e, at, 1.0, false);
        let one = e.zoom();
        assert!(one > z);
        // the point under the pointer stays under it
        assert!(e.to_screen().apply(under).distance(at) < 1e-2);
        // a trackpad's small turns add up to a notch
        t.wheel(&mut e, at, 0.4, false);
        t.wheel(&mut e, at, 0.4, false);
        assert_eq!(e.zoom(), one);
        t.wheel(&mut e, at, 0.4, false);
        assert!(e.zoom() > one);
        t.wheel(&mut e, at, -1.0, false);
        assert!((e.zoom() - one).abs() < 1e-4);
        // with Shift, a notch away turns anticlockwise by the rotation step
        t.wheel(&mut e, at, 1.0, true);
        assert!((e.rotation_degrees() + crate::editor::ROTATION_STEP).abs() < 1e-3);
        t.wheel(&mut e, at, -2.0, true);
        assert!((e.rotation_degrees() - crate::editor::ROTATION_STEP).abs() < 1e-3);
        t.wheel(&mut e, at, f32::NAN, true);
        t.wheel(&mut e, at, 1e9, false);
        assert!(e.zoom() > 0.0 && e.zoom().is_finite());
    }

    #[test]
    fn angles_wrap() {
        assert!((wrap(3.0 * std::f32::consts::PI) - std::f32::consts::PI).abs() < 1e-4);
        assert!((wrap(-1.5 * std::f32::consts::PI) - 0.5 * std::f32::consts::PI).abs() < 1e-4);
        assert_eq!(wrap(f32::NAN), 0.0);
    }
}
