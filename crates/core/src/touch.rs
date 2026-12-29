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
//! - One finger draws (when finger drawing is on), once it has moved further than the system's own
//!   limit for a finger held still, or lifts: until then a second finger may still come, however soon
//!   or late, and nothing shows. What it draws starts where it landed. The pen and the mouse never
//!   wait.
//! - One finger held still picks the colour under it (or takes the tool the modifier key settings
//!   give a long press).
//! - Two fingers move, zoom and turn the canvas. One landing while the first already draws does
//!   nothing: the stroke goes on until its own finger lifts.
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
/// How much longer than a long press a tap's fingers may stay without one landing or lifting (seconds;
/// measured: 500 ms is a tap, 550 isn't).
pub const TAP_OVER: f64 = 0.025;
/// How far a finger moves before it is no longer tapping or held still, where the system doesn't say
/// (interface units; measured at 2.056 pixels a unit: 14 px is a tap, 16 px a gesture).
pub const TOUCH_SLOP: f32 = 8.0;
/// A finger held still this long (seconds) is a long press, where the system doesn't say (measured: 500 ms
/// is one, 400 isn't).
pub const HOLD_TIME: f64 = 0.5;
/// Two fingers begin to turn the canvas once they have turned this far (degrees; read).
pub const TURN_START: f32 = 5.0;
/// A canvas turned by fingers goes upright, or on a side or its head, from this near (degrees; read)...
pub const TURN_CATCH: f32 = 5.0;
/// ...and stays there until they have turned it this far off (degrees; read, and measured from upright:
/// 7.5 turns nothing, 8 turns it 8).
pub const TURN_LEAVE: f32 = 7.5;
/// How long after a pen lifted a finger that lands is still the hand's beside it (seconds,
/// GUESS: a hand set down again between two strokes comes sooner, a tap meant to undo later).
pub const AFTER_PEN: f64 = 0.25;
/// How far a notch of the wheel scrolls the canvas when set to scroll (interface units, GUESS: as
/// far as a notch scrolls a palette's list).
pub const WHEEL_SCROLL: f32 = 40.0;

/// What the system itself calls a moved finger and a long press: the device's maker and the user's own
/// accessibility settings decide, and every app on it follows them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchLimits {
    /// Pixels a finger may move and still be held still (none: [`TOUCH_SLOP`]).
    pub slop: Option<f32>,
    /// Seconds a finger is held for a long press.
    pub hold: f64,
}

impl Default for TouchLimits {
    fn default() -> TouchLimits {
        TouchLimits { slop: None, hold: HOLD_TIME }
    }
}

impl TouchLimits {
    /// The limits as a system tells them; what can't be one is left as it is here.
    pub fn told(slop: f32, hold: f64) -> TouchLimits {
        TouchLimits {
            slop: (slop.is_finite() && slop >= 1.0).then_some(slop),
            hold: if hold.is_finite() && hold > 0.0 { hold.clamp(0.1, 10.0) } else { HOLD_TIME },
        }
    }

    /// Whole pixels a finger may move and still be held still, at `density` pixels a unit.
    fn slop(&self, density: f32) -> f32 {
        self.slop.unwrap_or_else(|| (TOUCH_SLOP * density).round().max(1.0))
    }
}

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

/// A finger alone on the canvas that has done nothing yet: a second may still come, or it may be held
/// still. What it sent is kept, to be done from where it landed.
#[derive(Debug)]
struct Waiting {
    id: u64,
    since: f64,
    events: Vec<PointerEvent>,
    /// Held past a long press that had nothing to do (where fingers don't draw): it waits to move on.
    still: bool,
}

/// Two fingers on the canvas: where they were when the last landed, their middle, spread and angle as
/// last followed.
#[derive(Clone, Copy, Debug)]
struct Gesture {
    from: (Vec2, Vec2),
    centre: Vec2,
    spread: f32,
    angle: f32,
    /// Their spread when they first moved after the last landed.
    first_spread: Option<f32>,
    /// The canvas moves with them (one moved as far as no tap may), scales with them (their spread changed
    /// that much) and turns with them.
    moving: bool,
    scaling: bool,
    turning: bool,
    /// How far they have turned in all since the last landed (radians), and how much of it a 3D layer's
    /// camera was given.
    turned: f32,
    rolled: f32,
    /// The canvas's turn by them, from when they begin to turn it.
    lock: Option<TurnLock>,
}

/// The canvas's turn while two fingers turn it, degrees: it locks at each quarter turn (0, 90, 180, 270)
/// they bring it to, once for each while they are down, so that going on past one they left isn't held
/// up again.
#[derive(Clone, Copy, Debug)]
struct TurnLock {
    /// The turn it had when they began.
    from: f32,
    /// The quarter it stands at, and those it was brought to so far (a bit each).
    held: Option<u8>,
    caught: u8,
}

impl TurnLock {
    /// A canvas turned by `from` when the fingers begin.
    fn new(from: f32) -> TurnLock {
        // (a turn is kept in the view's own numbers: a hair off is standing there)
        TurnLock { from, held: quarter_near(from, 0.01), caught: 0 }
    }

    /// The canvas's turn once the fingers have turned by `turned` in all.
    fn at(&mut self, turned: f32) -> f32 {
        let to = self.from + turned;
        if let Some(held) = self.held {
            let off = wrap((to - 90.0 * f32::from(held)).to_radians()).to_degrees();
            if off.abs() < TURN_LEAVE {
                return 90.0 * f32::from(held);
            }
            self.held = None;
        }
        if let Some(k) = quarter_near(to, TURN_CATCH).filter(|k| self.caught & (1 << k) == 0) {
            self.caught |= 1 << k;
            self.held = Some(k);
            return 90.0 * f32::from(k);
        }
        to
    }
}

/// The quarter turn (0 to 3) within `reach` of a turn, degrees.
fn quarter_near(degrees: f32, reach: f32) -> Option<u8> {
    (0..4u8).find(|&k| wrap((degrees - 90.0 * f32::from(k)).to_radians()).to_degrees().abs() <= reach)
}

/// Fingers that may still be tapping. As the system's own taps go, one is over once the fingers have
/// stayed a long press without one landing or lifting, however long it lasts in all.
#[derive(Clone, Copy, Debug)]
struct Tap {
    /// When a finger last landed or lifted, and whether they stayed too long before one did.
    last: f64,
    slow: bool,
    fingers: usize,
    /// The furthest one has been from where it landed (screen pixels).
    travel: f32,
}

impl Tap {
    fn new(time: f64) -> Tap {
        Tap { last: time, slow: false, fingers: 1, travel: 0.0 }
    }

    /// A finger landed or lifted at `time`.
    fn then(&mut self, time: f64, limits: &TouchLimits) {
        self.slow |= time - self.last > limits.hold + TAP_OVER;
        self.last = time;
    }

    /// Whether the fingers, the last just lifted, tapped (`slop`: pixels a finger may move).
    fn tapped(&self, slop: f32) -> bool {
        !self.slow && self.travel < slop
    }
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
    Size { id: u64, from: Vec2, size: f32 },
}

impl ViewDrag {
    /// The pointer dragging.
    fn id(self) -> u64 {
        match self {
            ViewDrag::Pan { id, .. }
            | ViewDrag::Rotate { id, .. }
            | ViewDrag::Zoom { id }
            | ViewDrag::Size { id, .. } => id,
        }
    }
}

/// The pointers down on the canvas.
#[derive(Debug, Default)]
pub struct Touches {
    fingers: Vec<Finger>,
    /// The finger that may draw once no second one can come.
    waiting: Option<Waiting>,
    /// The pointer drawing.
    drawing: Option<u64>,
    gesture: Option<Gesture>,
    /// The gesture moves a 3D layer's camera, not the canvas.
    on_3d: bool,
    /// Fingers lifted after a gesture don't draw until all are up.
    held: bool,
    /// Other fingers landed beside one at work: they do nothing until all are up.
    spent: bool,
    tap: Option<Tap>,
    view_drag: Option<ViewDrag>,
    /// The pointer taking colours with the eyedropper.
    picking: Option<u64>,
    /// The pointer dragging out a ruler.
    ruling: Option<u64>,
    /// The pointer working the object tool.
    operating: Option<u64>,
    /// The keys that took the object tool for the moment (any of them let go ends it), or the finger
    /// whose long press did (its lift ends it).
    object_keys: u32,
    object_held: Option<u64>,
    /// The pointer whose stroke was refused, and where it is (screen points).
    refused: Option<(u64, Vec2)>,
    /// Wheel notches turned but not yet acted on (a trackpad turns it a little at a time).
    wheel: f32,
    pub keys: HeldKeys,
    /// The keyboard's keys held and the on-screen edge keyboard's: `keys` is either.
    physical: HeldKeys,
    edge: HeldKeys,
    pub settings: GestureSettings,
    pub limits: TouchLimits,
    pub mode: ToolMode,
    /// The pressure curve tried while Pen Pressure Settings shows, in the preferences' place.
    pub trial: Option<crate::penpressure::Trial>,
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
    /// The pen or mouse pressed, on the canvas or the interface, and when the pen last lifted.
    pen_down: Option<u64>,
    pen_lifted: Option<f64>,
    /// A pen has told how hard it presses: from then on a pressure of 0 is one.
    pen_presses: bool,
    /// None has, and one drew at 0 for [`PEN_TELLS_WITHIN`]: a pen's 0 is a full one until one tells.
    pen_silent: bool,
    /// What a pen that touches at 0 did so far, while neither is known (see [`Touches::pen_waits`]).
    unpressed: Vec<PointerEvent>,
}

/// How long a pen may touch at a pressure of 0, seconds, before it is taken for one that has none to
/// tell. (OURS: longer than a pen that presses lands at 0; a pen that tells none shows a session's first
/// stroke this much late.)
const PEN_TELLS_WITHIN: f64 = 0.3;

impl Touches {
    /// Where the canvas's menu opens (screen points): a press set to Show Menu made there has
    /// lifted. Taken once.
    pub fn take_menu(&mut self) -> Option<Vec2> {
        self.menu_at.take()
    }

    /// Where the brush size is being dragged from (screen points), while it is.
    pub fn size_drag(&self) -> Option<Vec2> {
        match self.view_drag {
            Some(ViewDrag::Size { from, .. }) => Some(from),
            _ => None,
        }
    }

    /// Where the pointer whose stroke was refused is (screen points), while it is down.
    pub fn refused_at(&self) -> Option<Vec2> {
        self.refused.map(|(_, at)| at)
    }

    /// Whether two fingers hold the canvas.
    pub fn moving_canvas(&self) -> bool {
        self.gesture.is_some()
    }

    /// Whether pointer `id` pressed the canvas and hasn't lifted: what it does next is the canvas's.
    pub fn owns(&self, id: u64) -> bool {
        self.fingers.iter().any(|f| f.id == id) || self.works(id)
    }

    /// Whether pointer `id` draws, works a tool or moves the view.
    fn works(&self, id: u64) -> bool {
        let dragging = self.view_drag.is_some_and(|d| d.id() == id);
        let held = [self.drawing, self.picking, self.ruling, self.operating, self.interlocking.map(|i| i.0)];
        let waits = self.unpressed.first().is_some_and(|w| w.id == id);
        dragging || waits || held.contains(&Some(id)) || self.menu.is_some_and(|m| m.0 == id)
    }

    /// Pointer `id`'s lift won't come (another press of its came first, or the window lost it): what it
    /// was doing ends where it got to and is kept, and it is no tap.
    pub fn lost(&mut self, e: &mut Editor, id: u64) {
        if self.fingers.iter().any(|f| f.id == id) {
            self.tap = None;
        }
        self.finish(e, id);
        self.fingers.retain(|f| f.id != id);
        if self.gesture.is_some() && self.fingers.len() < 2 {
            self.gesture = None;
            self.held = true;
        }
        if self.fingers.is_empty() {
            self.held = false;
            self.spent = false;
        }
        if self.pen_down == Some(id) {
            self.pen_down = None;
        }
    }

    /// No pointer's lift will come any more (the app left the screen): what each was doing ends where it
    /// got to and is kept, as [`Touches::lost`] ends one's.
    pub fn all_lost(&mut self, e: &mut Editor) {
        let held = [self.drawing, self.picking, self.ruling, self.operating, self.pen_down, self.object_held];
        let mut ids: Vec<u64> = self.fingers.iter().map(|f| f.id).chain(held.into_iter().flatten()).collect();
        ids.extend(self.view_drag.map(ViewDrag::id));
        ids.extend(self.interlocking.map(|i| i.0));
        ids.extend(self.menu.map(|m| m.0));
        ids.extend(self.erasing.map(|x| x.0));
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            self.lost(e, id);
        }
    }

    /// The system called the fingers off at `time` without saying which: none of them is down any more.
    pub fn fingers_called_off(&mut self, e: &mut Editor, time: f64) {
        let fingers: Vec<_> = self.fingers.iter().map(|f| (f.id, f.at)).collect();
        for (id, at) in fingers {
            self.handle(e, PointerEvent::new(id, Phase::Cancel, PointerKind::Touch, at.x, at.y, 0.0, 0.0, time));
        }
    }

    /// Ends what pointer `id` is doing where it got to, as its lift would.
    fn finish(&mut self, e: &mut Editor, id: u64) {
        // (a pen that never pressed)
        if self.unpressed.first().is_some_and(|w| w.id == id) {
            self.unpressed.clear();
        }
        if self.waiting.as_ref().is_some_and(|w| w.id == id) {
            self.waiting = None;
        }
        if self.drawing == Some(id) {
            e.stroke_end();
            self.drawing = None;
        }
        if self.view_drag.is_some_and(|d| d.id() == id) {
            self.view_drag = None;
        }
        if self.interlocking.is_some_and(|i| i.0 == id) {
            e.interlock_end();
            self.interlocking = None;
        }
        // (the tools' own work: a Cancel ends it where it got to)
        if self.works(id) {
            let ev = PointerEvent::new(id, Phase::Cancel, PointerKind::Touch, 0.0, 0.0, 1.0, 0.0, 0.0);
            self.tool_job(e, ev, Vec2::ZERO);
            // (with another tool taken up meanwhile, no tool's work is left to end)
            for held in [&mut self.picking, &mut self.ruling, &mut self.operating] {
                *held = held.filter(|by| *by != id);
            }
        }
        self.refused = self.refused.filter(|r| r.0 != id);
        if self.object_held == Some(id) {
            self.object_held = None;
            e.object_for_now_done();
        }
        if let Some((by, was)) = self.erasing
            && by == id
        {
            self.erasing = None;
            e.tool_back(was);
        }
    }

    /// Follows the pen (or the mouse), over the canvas or the interface: while it is down, the fingers on
    /// the canvas are the hand beside it, and neither tap, move the canvas nor start anything until all of
    /// them are up.
    pub fn pen_about(&mut self, ev: &PointerEvent) {
        match ev.phase {
            _ if ev.kind == PointerKind::Touch => {}
            Phase::Down => {
                self.pen_down = Some(ev.id);
                self.waiting = None;
                self.tap = None;
                self.gesture = None;
                self.spent = !self.fingers.is_empty();
            }
            Phase::Up | Phase::Cancel if self.pen_down == Some(ev.id) => {
                self.pen_down = None;
                // (a mouse has no hand on the screen)
                self.pen_lifted = (ev.kind == PointerKind::Pen).then_some(ev.time);
            }
            _ => {}
        }
    }

    /// The pen's last lift is long over (for tests: [`AFTER_PEN`] not waited for).
    #[cfg(test)]
    pub(crate) fn pen_long_gone(&mut self) {
        self.pen_lifted = None;
    }

    /// Whether a finger landing at `time` is the hand beside a pen that is down, or just lifted.
    fn beside_pen(&self, time: f64) -> bool {
        self.pen_down.is_some() || self.pen_lifted.is_some_and(|t| (0.0..AFTER_PEN).contains(&(time - t)))
    }

    /// Takes one event; returns what it did beyond drawing and moving the canvas.
    pub fn handle(&mut self, e: &mut Editor, ev: PointerEvent) -> Option<TouchOutcome> {
        let at = Vec2::new(ev.x, ev.y);
        e.hold_liquify(self.mode == ToolMode::Liquify);
        // a refused stroke's pointer is followed until it lifts
        if let Some((id, _)) = self.refused
            && id == ev.id
        {
            self.refused = matches!(ev.phase, Phase::Move).then_some((id, at));
        }
        if !at.is_finite() {
            return None;
        }
        match ev.kind {
            PointerKind::Pen | PointerKind::Mouse => {
                self.pen_about(&ev);
                self.pen_tells(&ev);
                if !self.pen_waits(e, &ev) {
                    self.pen_at_work(e, ev);
                }
                None
            }
            PointerKind::Touch => {
                let done = self.touch(e, ev, at);
                // two fingers that moved a 3D layer's camera are up: one step
                // (while one stays down it may still be a two-finger tap)
                if self.gesture.is_none() && (self.fingers.is_empty() || self.tap.is_none()) {
                    e.fingers_lift_3d();
                }
                done
            }
        }
    }

    /// Notes whether pens tell how hard they press, by `ev`: a press on the interface tells it too, most
    /// often before the first stroke.
    pub fn pen_tells(&mut self, ev: &PointerEvent) {
        if ev.kind == PointerKind::Pen && ev.pressure > 0.0 && ev.pressure < 1.0 {
            self.pen_presses = true;
            self.pen_silent = false;
        }
    }

    /// Whether `ev` waits, a pen's that touches at a pressure of 0 with none known to tell one yet. Some
    /// pens begin a touch so, and drawn as a full one it would be a blot; others have no pressure to tell
    /// and say 0 all the time. A pressure coming settles it, and all that waited goes on as it was told;
    /// none by [`PEN_TELLS_WITHIN`], or by the lift, and it goes on at a full one. (A pen whose device says
    /// it has none is handed over with no number for it: it never waits.)
    fn pen_waits(&mut self, e: &mut Editor, ev: &PointerEvent) -> bool {
        if ev.phase == Phase::Down {
            // (one waiting still: its lift never came)
            self.unpressed.clear();
        }
        let none = ev.kind == PointerKind::Pen && ev.pressure <= 0.0;
        match self.unpressed.first() {
            Some(w) if w.id == ev.id => {
                let long = ev.time - w.time >= PEN_TELLS_WITHIN;
                match ev.phase {
                    // nothing began that would have to end
                    Phase::Cancel => self.unpressed.clear(),
                    Phase::Down | Phase::Move if none && !long => self.unpressed.push(*ev),
                    _ => {
                        self.pen_settled(e, ev.pressure > 0.0, long);
                        return false;
                    }
                }
                true
            }
            None if none && ev.phase == Phase::Down && !self.pen_presses && !self.pen_silent => {
                self.unpressed.push(*ev);
                true
            }
            _ => false,
        }
    }

    /// What waited for a pen's pressure is done: one came (`presses`), or none did. Pens tell none from now
    /// on if it was waited for `long`; a touch shorter than that may be a pen's that hardly pressed.
    fn pen_settled(&mut self, e: &mut Editor, presses: bool, long: bool) {
        self.pen_presses |= presses;
        if long && !self.pen_presses {
            self.pen_silent = true;
            log::info!("a pen draws at a pressure of 0 all the time: taken for one that tells none, it presses fully");
        }
        for ev in std::mem::take(&mut self.unpressed) {
            // a spray held still lays what it would have meanwhile
            if e.wants_ticks() {
                e.tick(ev.time);
            }
            self.pen_at_work(e, ev);
        }
    }

    /// A pen held still at a pressure of 0 has waited its longest at `now`. True when it had.
    fn pen_waited(&mut self, e: &mut Editor, now: f64) -> bool {
        let over = self.unpressed.first().is_some_and(|w| now - w.time >= PEN_TELLS_WITHIN);
        if over {
            self.pen_settled(e, false, true);
        }
        over
    }

    /// A pen's or a mouse's event does what it does, at the pressure it tells: a full one where it has
    /// none to tell.
    fn pen_at_work(&mut self, e: &mut Editor, ev: PointerEvent) {
        let pressure = match ev.pressure {
            p if p.is_finite() && p > 0.0 => p.min(1.0),
            p if p <= 0.0 && ev.kind == PointerKind::Pen && self.pen_presses => 0.0,
            _ => 1.0,
        };
        let pressure = self.pen_pressed(e, &ev, pressure).unwrap_or(pressure);
        // (what works by the event's own pressure, the liquify tool's as others', has the same one)
        self.pen(e, PointerEvent { pressure, ..ev }, Vec2::new(ev.x, ev.y), pressure);
    }

    /// A pen's `pressure` through the app's curve (Pen Pressure Settings; the one tried while its window
    /// shows); none with a straight one, and for a pointer with no pressure of its own: it stays as it is.
    fn pen_pressed(&mut self, e: &Editor, ev: &PointerEvent, pressure: f32) -> Option<f32> {
        if ev.kind != PointerKind::Pen || !self.pen_presses || !ev.pressure.is_finite() {
            return None;
        }
        if let Some(t) = self.trial.as_mut() {
            t.saw(pressure);
        }
        let curve = self.trial.as_ref().map_or(&e.prefs().pen_pressure, |t| &t.curve);
        (!curve.is_linear()).then(|| curve.eval(pressure))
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
        // the pen takes over from a finger at work
        if ev.phase == Phase::Down {
            for id in self.fingers.iter().map(|f| f.id).collect::<Vec<_>>() {
                self.finish(e, id);
            }
        }
        if self.tool_job(e, ev, at) {
            return;
        }
        self.tell_keys(e);
        e.set_finger(false);
        e.set_unpressed(ev.kind != PointerKind::Pen);
        match ev.phase {
            Phase::Down if self.object_by_keys(e, &ev, at) => {}
            Phase::Down => {
                // the pen takes over from a finger drawing
                if self.drawing.is_some() {
                    e.stroke_end();
                }
                // a mouse's strokes aren't stabilized (measured)
                let stabilized = ev.kind != PointerKind::Mouse;
                self.drawing = e.stroke_begin_as(at, ev.pen_state(pressure), stabilized).then_some(ev.id);
                self.refused = (self.drawing.is_none() && e.refuses_strokes()).then_some((ev.id, at));
            }
            Phase::Move if self.drawing == Some(ev.id) => e.stroke_to(at, ev.pen_state(pressure)),
            Phase::Up if self.drawing == Some(ev.id) => {
                e.stroke_to(at, ev.pen_state(pressure));
                e.stroke_end();
                self.drawing = None;
            }
            Phase::Cancel if self.drawing == Some(ev.id) => {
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

    /// Tells the editor what the keys held mean to a stroke, a selection or a transform's box.
    fn tell_keys(&self, e: &mut Editor) {
        // Shift and Alt (as the modifier keys give them) add to or take from a selection, and
        // square a shape
        let (shift, alt) = modkeys::shift_alt(e, self.mode, self.keys);
        e.set_held(shift, alt);
        // Ctrl lets a transform's snapping go for the moment (read)
        e.set_ctrl(self.keys.ctrl);
        e.set_refer_switch(modkeys::switches_refer(e, self.mode, self.keys));
    }

    /// The object tool for the moment by the keys held, on vector lines (measured with Ctrl); true when
    /// they give it, whether or not a line was there: the press draws nothing.
    fn object_by_keys(&mut self, e: &mut Editor, ev: &PointerEvent, at: Vec2) -> bool {
        let inputs = modkeys::mask(self.keys) | self.buttons;
        if self.mode != ToolMode::Draw || modkeys::held_by(e, self.mode, inputs) != Process::Tool(TempTool::Object) {
            return false;
        }
        self.operating = e.object_press_for_now(at).then_some(ev.id);
        self.object_keys = if self.operating.is_some() { modkeys::mask(self.keys) } else { 0 };
        true
    }

    /// What the keys held (the edge keyboard's, a keyboard's) make of a finger's press with a drawing tool in
    /// hand, as of a pen's: the view moved, a colour or a layer picked, the brush sized, a straight line.
    /// False when it starts a stroke after all: no key is held, or they only change the stroke.
    fn keys_take(&mut self, e: &mut Editor, ev: PointerEvent, at: Vec2) -> bool {
        // (another tool taken for the moment by the press itself goes on to draw)
        if modkeys::mask(self.keys) == 0 || self.erasing.is_some_and(|(id, _)| id == ev.id) {
            return false;
        }
        self.tool_job(e, ev, at) || self.object_by_keys(e, &ev, at)
    }

    /// A view tool's or the eyedropper's part of the pointer (or the tool the keys held give for
    /// the moment); true when it took the event.
    fn tool_job(&mut self, e: &mut Editor, ev: PointerEvent, at: Vec2) -> bool {
        if ev.phase == Phase::Down {
            e.pressed(at, ev.time, ev.kind);
        }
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
        // the right button takes back the last point of a line laid point by point (the public guide)
        if ev.phase == Phase::Down && self.buttons & modkeys::RIGHT_CLICK != 0 && e.take_point_back() {
            return true;
        }
        // what the keys held and the pointer's buttons make of a press (Modifier Key Settings)
        let inputs = modkeys::mask(self.keys) | self.buttons;
        let held = if ev.phase == Phase::Down { modkeys::held_by(e, self.mode, inputs) } else { Process::None };
        if held != Process::None {
            // a key left held is the first thing to look for where a pen didn't draw
            crate::applog::actions::remember(&format!("a press with keys or buttons held: {held:?}"));
        }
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
                    if ev.phase == Phase::Up {
                        e.frame_to(at);
                    }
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
                    if ev.phase == Phase::Up {
                        e.comic_to(at);
                        e.comic_release();
                    } else {
                        e.comic_press_off();
                    }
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
        // (a transform under way takes the object tool's presses for its box, as every other tool's)
        if let ToolMode::Operation(sub) = self.mode
            && !self.boxed(e)
        {
            match (sub, ev.phase) {
                (0, Phase::Down) if self.operating.is_none() => {
                    // a 3D layer's objects and camera first (Shift adds to the choice: read)
                    e.set_held(self.keys.shift, self.keys.alt);
                    let took = e.object_press_3d(at, self.buttons) || e.object_press(at);
                    self.operating = took.then_some(ev.id);
                }
                (1, Phase::Down) => {
                    if let Some(p) = e.screen_to_canvas(at) {
                        e.pick_layer_with(p, modkeys::extra(held));
                    }
                }
                (_, Phase::Move) if self.operating == Some(ev.id) => {
                    if !e.object_to_3d(at) {
                        e.object_to(at);
                    }
                }
                (_, Phase::Up | Phase::Cancel) if self.operating == Some(ev.id) && e.dragging_3d() => {
                    if ev.phase == Phase::Up {
                        e.object_to_3d(at);
                    }
                    e.object_release_3d();
                    self.operating = None;
                }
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
        // the object tool keeps the right and middle buttons for itself (as shipped): on a 3D layer
        // they move the camera
        if self.mode == ToolMode::Operation(0)
            && self.buttons & (modkeys::RIGHT_CLICK | modkeys::MIDDLE_CLICK) != 0
            && matches!(held, Process::None | Process::Reserved)
            && e.scene_editable()
        {
            return false;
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
                        let size = e.tool_size();
                        self.view_drag = Some(ViewDrag::Size { id: ev.id, from: at, size });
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
                // GUESS: the size follows the pointer across, a canvas pixel a screen pixel; not
                // starting from the size in hand, the pointer's way from the press is its radius
                let zoom = e.zoom().max(1e-3);
                let from_now = e.prefs().more.size_from_now;
                let to = if from_now { size + (at.x - from.x) / zoom } else { 2.0 * at.distance(from) / zoom };
                e.set_tool_size(to);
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
            (Phase::Cancel, Some(d)) if d.id() == ev.id => self.view_drag = None,
            _ => {}
        }
    }

    fn touch(&mut self, e: &mut Editor, ev: PointerEvent, at: Vec2) -> Option<TouchOutcome> {
        let density = e.viewport().density;
        let slop = self.limits.slop(density);
        match ev.phase {
            Phase::Down => {
                if ev.radius.is_finite() && ev.radius > PALM_RADIUS * density {
                    return None;
                }
                // (its last lift never came)
                if self.owns(ev.id) {
                    self.lost(e, ev.id);
                }
                self.fingers.push(Finger { id: ev.id, at, from: at });
                if self.beside_pen(ev.time) {
                    self.spent = true;
                    self.tap = None;
                    return None;
                }
                e.set_finger(true);
                match self.fingers.len() {
                    1 => {
                        let time = ev.time;
                        self.tap = Some(Tap::new(time));
                        if !self.held && !self.at_work() {
                            self.waiting = Some(Waiting { id: ev.id, since: time, events: vec![ev], still: false });
                        }
                    }
                    n => {
                        if let Some(t) = self.tap.as_mut() {
                            t.fingers = t.fingers.max(n);
                            t.then(ev.time, &self.limits);
                        }
                        if n == 2 && !self.spent {
                            self.second_finger(e);
                        }
                    }
                }
                None
            }
            Phase::Move => {
                let travel = self.follow(ev.id, at)?;
                if let Some(w) = self.waiting.as_mut().filter(|w| w.id == ev.id) {
                    w.events.push(ev);
                    if travel > slop {
                        self.stop_waiting(e);
                    } else {
                        self.hold(e, ev.time);
                    }
                } else if self.gesture.is_none() {
                    self.finger_job(e, ev, at);
                }
                // (two fingers' canvas follows once both are where they are now: `settle`)
                None
            }
            Phase::Up | Phase::Cancel => {
                // a pointer that didn't press the canvas has nothing to end here
                if !self.fingers.iter().any(|f| f.id == ev.id) {
                    return None;
                }
                // a finger the system called off (a palm) makes the others' no tap either
                if ev.phase == Phase::Cancel {
                    self.tap = None;
                }
                self.settle(e);
                if self.waiting.as_ref().is_some_and(|w| w.id == ev.id) {
                    if ev.phase == Phase::Cancel {
                        self.waiting = None;
                    } else if self.follow(ev.id, at).is_some_and(|travel| travel <= slop) {
                        self.hold(e, ev.time);
                    }
                    self.stop_waiting(e);
                } else if ev.phase == Phase::Up {
                    self.follow(ev.id, at);
                }
                if self.gesture.is_none() {
                    self.finger_job(e, ev, at);
                }
                self.fingers.retain(|f| f.id != ev.id);
                if self.gesture.is_some() {
                    if self.fingers.len() < 2 {
                        self.gesture = None;
                        self.held = true;
                    } else {
                        // the next two fingers carry on from where they are
                        self.start_gesture();
                    }
                }
                if let Some(t) = self.tap.as_mut() {
                    t.then(ev.time, &self.limits);
                }
                let mut outcome = None;
                if self.fingers.is_empty() {
                    self.held = false;
                    self.spent = false;
                    if let Some(t) = self.tap.take()
                        && t.tapped(slop)
                    {
                        // (what the taps' few pixels moved the camera by goes back)
                        e.fingers_tapped_3d();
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

    /// Finger `id` is at `at` now: how far that is from where it landed (none: not a finger followed).
    fn follow(&mut self, id: u64, at: Vec2) -> Option<f32> {
        let f = self.fingers.iter_mut().find(|f| f.id == id)?;
        f.at = at;
        let travel = at.distance(f.from);
        if let Some(t) = self.tap.as_mut() {
            t.travel = t.travel.max(travel);
        }
        Some(travel)
    }

    /// Whether a pointer draws, works a tool or moves the view.
    fn at_work(&self) -> bool {
        self.drawing.is_some()
            || self.view_drag.is_some()
            || self.picking.is_some()
            || self.ruling.is_some()
            || self.operating.is_some()
            || self.interlocking.is_some()
    }

    /// A second finger landed beside the first. Nothing done yet, it is a gesture, or a tap. While the
    /// first draws, the stroke goes on and until all are up the others do nothing: no gesture, no tap
    /// (measured with a pen tool; GUESS: the same for whatever a tool drags out, and still nothing once the
    /// first has lifted). The same while the first is held for a long press (read: the system's gestures
    /// wait for it to end).
    fn second_finger(&mut self, e: &mut Editor) {
        self.waiting = None;
        let moving = self.interlocking.map(|i| i.0);
        let works = |id: u64| [self.drawing, self.ruling, self.operating, self.picking, moving].contains(&Some(id));
        if self.fingers.iter().any(|f| works(f.id)) {
            self.spent = true;
            self.tap = None;
            return;
        }
        self.view_drag = None;
        self.refused = None;
        self.picking = None;
        self.menu = None;
        // a ruler the pen drags out is called off
        if self.ruling.take().is_some() {
            e.ruler_cancel();
        }
        // and the object tool's drag ends where it got to
        if self.operating.take().is_some() {
            e.object_release();
        }
        // the object tool on a 3D layer whose camera the fingers move (read: turned on first); the
        // whole gesture is one or the other
        self.on_3d = self.mode == ToolMode::Operation(0) && e.fingers_move_camera();
        self.start_gesture();
    }

    /// No second finger is awaited any more: what the waiting one sent is done, from where it landed.
    fn stop_waiting(&mut self, e: &mut Editor) {
        let Some(w) = self.waiting.take() else { return };
        if !self.settings.finger_drawing {
            self.swipe(e, w.events);
            return;
        }
        for ev in w.events {
            // a spray held still lays what it would have meanwhile
            if e.wants_ticks() {
                e.tick(ev.time);
            }
            self.finger_job(e, ev, Vec2::new(ev.x, ev.y));
        }
    }

    /// Where fingers don't draw, one that moved on takes what the modifier key settings give a single swipe
    /// (as shipped the hand) from where it landed until it lifts; one that lifted without moving does
    /// nothing. A tool's own work is never a finger's here: only a view tool's, the eyedropper's, a
    /// layer's pick and (with the tool in hand a drawing one) another tool for the moment.
    fn swipe(&mut self, e: &mut Editor, events: Vec<PointerEvent>) {
        let Some(&first) = events.first() else { return };
        let from = Vec2::new(first.x, first.y);
        let slop = self.limits.slop(e.viewport().density);
        let moved = events.iter().any(|ev| Vec2::new(ev.x, ev.y).distance(from) > slop);
        // (with keys held a tap does what they say: a zoom's step, a colour picked)
        if !moved && modkeys::mask(self.keys) == 0 {
            return;
        }
        let drawing = self.mode == ToolMode::Draw;
        let works = |held| match held {
            Process::Tool(TempTool::Object) => false,
            Process::Tool(TempTool::Eraser | TempTool::Named(_)) => drawing,
            Process::Tool(_) | Process::BrushSize => true,
            _ => false,
        };
        // keys held say what the finger does (GUESS), a swipe with them set to something of its own first
        let keys = modkeys::mask(self.keys);
        let swiped = if works(modkeys::held_by(e, self.mode, keys | modkeys::SINGLE_SWIPE)) {
            modkeys::SINGLE_SWIPE
        } else if keys != 0 && works(modkeys::held_by(e, self.mode, keys)) {
            0
        } else {
            return;
        };
        let buttons = std::mem::replace(&mut self.buttons, swiped);
        let taken = self.tool_job(e, first, from);
        self.buttons = buttons;
        // the eraser for the moment draws from where it landed
        if !taken && self.erasing.is_some_and(|(id, _)| id == first.id) {
            self.finger_job(e, first, from);
        }
        for ev in events.into_iter().skip(1) {
            self.finger_job(e, ev, Vec2::new(ev.x, ev.y));
        }
    }

    /// Whether the object tool is in hand with a transform under way: its presses are the box's.
    fn boxed(&self, e: &Editor) -> bool {
        self.mode == ToolMode::Operation(0) && e.transforming() && self.operating.is_none()
    }

    /// A lone finger's part in what the tool in hand does, or what the keys held make of it.
    fn finger_job(&mut self, e: &mut Editor, ev: PointerEvent, at: Vec2) {
        let draws = self.drawing == Some(ev.id);
        let starts = ev.phase == Phase::Down && (self.mode == ToolMode::Draw || self.boxed(e));
        if draws || starts {
            self.tell_keys(e);
            e.set_unpressed(true);
        }
        match ev.phase {
            Phase::Down if starts && self.keys_take(e, ev, at) => {}
            Phase::Down if starts => {
                self.drawing = e.stroke_begin(at, ev.pen_state(1.0)).then_some(ev.id);
                self.refused = (self.drawing.is_none() && e.refuses_strokes()).then_some((ev.id, at));
            }
            Phase::Move if draws => e.stroke_to(at, ev.pen_state(1.0)),
            Phase::Up if draws => {
                e.stroke_to(at, ev.pen_state(1.0));
                e.stroke_end();
                self.drawing = None;
            }
            Phase::Cancel if draws => {
                e.cancel_stroke();
                self.drawing = None;
            }
            _ if ev.phase == Phase::Down || self.view_drag.is_some() || self.works(ev.id) => {
                self.tool_job(e, ev, at);
            }
            _ => {}
        }
        if self.refused.is_some_and(|(id, _)| id == ev.id) {
            self.refused = matches!(ev.phase, Phase::Down | Phase::Move).then_some((ev.id, at));
        }
        // the object tool a long press took for the moment: what it picked goes once the finger lifts
        if self.object_held == Some(ev.id) && matches!(ev.phase, Phase::Up | Phase::Cancel) {
            self.object_held = None;
            e.object_for_now_done();
        }
        // the tool a long press took for the moment goes back to the one in hand
        if let Some((id, was)) = self.erasing
            && id == ev.id
            && matches!(ev.phase, Phase::Up | Phase::Cancel)
        {
            self.erasing = None;
            e.tool_back(was);
        }
    }

    /// A finger waiting still at `now` (the session's clock) has been held long enough: it takes what the
    /// modifier key settings give a long press (as shipped the eyedropper, for nearly every tool) until it
    /// lifts, and what it would have drawn is let go. With nothing set for one, it starts on what it is there
    /// for (where fingers don't draw: it waits to move on). True when it was.
    ///
    /// The object tool for the moment (with the tool in hand a drawing one) picks the vector line under the
    /// finger and drags it at once; what it picked goes once the finger lifts (GUESS both: as with a key let
    /// go, and the reference's long press not measured).
    pub fn hold(&mut self, e: &mut Editor, now: f64) -> bool {
        if self.pen_waited(e, now) {
            return true;
        }
        let Some(w) = self.waiting.as_mut() else { return false };
        let (id, long) = (w.id, now - w.since >= self.limits.hold && !w.still);
        let Some(at) = self.fingers.iter().find(|f| f.id == id).map(|f| f.at).filter(|_| long) else { return false };
        let held = modkeys::held_by(e, self.mode, modkeys::mask(self.keys) | modkeys::LONG_PRESS);
        let object = held == Process::Tool(TempTool::Object) && self.mode == ToolMode::Draw;
        if !object && !matches!(held, Process::Tool(t) if t != TempTool::Object) {
            if self.settings.finger_drawing {
                self.stop_waiting(e);
            } else {
                w.still = true;
            }
            return true;
        }
        self.waiting = None;
        if object {
            // a press on a line picks it and a press on a picked one drags it: the long press does both, so
            // the finger moves the line at once
            if e.object_press_for_now(at) && e.object_press_for_now(at) {
                self.operating = Some(id);
                self.object_held = Some(id);
            }
            return true;
        }
        // (a view tool in hand would take the press itself)
        if held == Process::Tool(TempTool::Eyedropper) {
            self.picking = Some(id);
            e.pick_colour(at);
            return true;
        }
        let ev = PointerEvent::new(id, Phase::Down, PointerKind::Touch, at.x, at.y, 1.0, 0.0, now);
        let buttons = std::mem::replace(&mut self.buttons, modkeys::LONG_PRESS);
        let taken = self.tool_job(e, ev, at);
        self.buttons = buttons;
        // another tool for the moment (the eraser) draws from here
        if !taken {
            self.finger_job(e, ev, at);
        }
        true
    }

    /// Seconds until a finger waiting still has been held long enough, or a pen has waited its longest for
    /// a pressure (none: none waits), and a little more: an app's timer counts whole milliseconds and may
    /// look a moment early.
    pub fn hold_in(&self, now: f64) -> Option<f64> {
        let left = |since: f64, longest: f64| (since + longest - now).clamp(0.0, longest) + 0.005;
        if let Some(pen) = self.unpressed.first() {
            return Some(left(pen.time, PEN_TELLS_WITHIN));
        }
        self.waiting.as_ref().filter(|w| !w.still).map(|w| left(w.since, self.limits.hold))
    }

    /// The first two fingers' middle, spread and angle.
    fn pair(&self) -> Option<(Vec2, f32, f32)> {
        let (a, b) = (self.fingers.first()?.at, self.fingers.get(1)?.at);
        let d = b - a;
        Some((a.lerp(b, 0.5), d.length(), d.y.atan2(d.x)))
    }

    fn start_gesture(&mut self) {
        let was = self.gesture.map_or((false, false, false), |g| (g.moving, g.scaling, g.turning));
        let (moving, scaling, turning) = was;
        let from = (self.fingers.first().map(|f| f.at), self.fingers.get(1).map(|f| f.at));
        self.gesture = self.pair().zip(from.0.zip(from.1)).map(|((centre, spread, angle), from)| Gesture {
            from,
            centre,
            spread,
            angle,
            first_spread: None,
            moving,
            scaling,
            turning,
            turned: 0.0,
            rolled: 0.0,
            lock: None,
        });
    }

    /// The canvas follows two fingers to where they are now. The system tells of one finger at a time, so
    /// this is called once every finger's place is in (the session does when an app reads whether the
    /// interface changed, or its frame): between two fingers' places the pair looks turned and spread.
    ///
    /// Each part goes its own way, as the system's gestures do (measured, and read for when each starts):
    /// - the canvas moves once a finger is as far as no tap may be from where it was when the last finger
    ///   landed, and then by the fingers' whole way from there;
    /// - it scales once their spread has changed that much from what it was when they first moved, and then
    ///   from their spread at that moment;
    /// - it turns once they have turned [`TURN_START`], by all of it at once and then as they do, but
    ///   locks at each quarter turn from [`TURN_CATCH`] away until they are [`TURN_LEAVE`] off it (see
    ///   [`TurnLock`]): a canvas standing upright isn't left askew by a pinch or a scroll that turns a
    ///   little, and one turned back comes to stand upright exactly.
    ///
    /// Neither a scale nor a turn makes it no tap (measured: fingers that spread the canvas x 1.038 while
    /// neither went 16 px still undid).
    pub fn settle(&mut self, e: &mut Editor) {
        let Some((centre, spread, angle)) = self.pair() else { return };
        let (Some(a), Some(b)) = (self.fingers.first().map(|f| f.at), self.fingers.get(1).map(|f| f.at)) else {
            return;
        };
        let slop = self.limits.slop(e.viewport().density);
        let on_3d = self.on_3d && !self.boxed(e);
        let Some(g) = self.gesture.as_mut() else { return };
        g.turned += wrap(angle - g.angle);
        g.angle = angle;
        if (a, b) != g.from {
            g.first_spread.get_or_insert(spread);
        }
        g.moving |= a.distance(g.from.0) >= slop || b.distance(g.from.1) >= slop;
        if !g.scaling && g.first_spread.is_some_and(|s| (spread - s).abs() >= slop) {
            g.scaling = true;
            g.spread = spread;
        }
        g.turning |= g.turned.abs() >= TURN_START.to_radians();
        let turn = if !g.turning || !self.settings.rotate_with_two_fingers {
            0.0
        } else if on_3d {
            g.turned - std::mem::replace(&mut g.rolled, g.turned)
        } else {
            let now = e.rotation_degrees();
            let to = g.lock.get_or_insert_with(|| TurnLock::new(now)).at(g.turned.to_degrees());
            wrap((to - now).to_radians())
        };
        let scale = if g.scaling && g.spread > 1e-3 && spread > 1e-3 { spread / g.spread } else { 1.0 };
        // until the canvas moves, it scales and turns about the fingers' middle as it is
        let (pivot, way) = if g.moving { (g.centre, centre - g.centre) } else { (centre, Vec2::ZERO) };
        if way != Vec2::ZERO || scale != 1.0 || turn != 0.0 {
            if on_3d {
                e.camera_fingers(pivot, way, scale, turn);
            } else {
                e.two_fingers(pivot, way, scale, turn);
            }
        }
        if g.moving {
            g.centre = centre;
        }
        if g.scaling {
            g.spread = spread;
        }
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

    /// What a pen paints with `strokes` (each sample's seconds and pressure, along a line), one after
    /// another, `known` saying whether it told a pressure before: every layer's pixels.
    fn penned(known: bool, strokes: &[&[(f64, f32)]]) -> Vec<[u8; 4]> {
        let (mut e, mut t) = (editor(), Touches::default());
        e.actual_size();
        let pen =
            |phase, x, y, pressure, time| PointerEvent::new(1, phase, PointerKind::Pen, x, y, pressure, 0.0, time);
        if known {
            t.pen_tells(&pen(Phase::Down, 0.0, 0.0, 0.5, 0.0));
        }
        for (n, samples) in strokes.iter().enumerate() {
            for (i, &(time, pressure)) in samples.iter().enumerate() {
                let phase = match i {
                    0 => Phase::Down,
                    _ if i + 1 == samples.len() => Phase::Up,
                    _ => Phase::Move,
                };
                let (x, y) = (100.0 + 10.0 * i as f32, 80.0 + 30.0 * n as f32);
                t.handle(&mut e, pen(phase, x, y, pressure, 1.0 + 10.0 * n as f64 + time));
            }
        }
        assert!(!e.stroking() && t.unpressed.is_empty());
        e.flush();
        let size = e.document().size();
        let layers = &e.document().layers;
        let all = |l: &craftstudiopaint_engine::document::Layer| {
            (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y))).map(|(x, y)| l.pixels.pixel(x, y)).collect()
        };
        layers.iter().flat_map(|l| -> Vec<[u8; 4]> { all(l) }).collect()
    }

    #[test]
    fn a_sessions_first_stroke_begins_as_light_as_the_pen_lands() {
        // landing at none, then pressing: as the same stroke of a pen that told its pressure before
        let light = [(0.0, 0.0), (0.01, 0.0), (0.02, 0.1), (0.03, 0.3), (0.04, 0.3), (0.05, 0.0)];
        let known = penned(true, &[&light]);
        assert!(penned(false, &[&light]) == known, "a blot where it landed");
        // (which a full pressure there would show)
        let blot = [(0.0, 1.0), (0.01, 1.0), (0.02, 0.1), (0.03, 0.3), (0.04, 0.3), (0.05, 0.0)];
        assert!(penned(true, &[&blot]) != known);
        // straight from none to full is a pressure told too
        let hard = [(0.0, 0.0), (0.01, 1.0), (0.02, 1.0), (0.03, 0.0)];
        assert!(penned(false, &[&hard]) == penned(true, &[&hard]));
        // a touch that never pressed doesn't make the next one's landing a blot
        let graze = [(0.0, 0.0), (0.01, 0.0)];
        assert!(penned(false, &[&graze, &light]) == penned(true, &[&[(0.0, 1.0), (0.01, 1.0)], &light]));
    }

    #[test]
    fn a_pen_with_no_pressure_to_tell_draws_at_full_strength() {
        let stroke = |pressure: f32, apart: f64| (0..8).map(|i| (apart * f64::from(i), pressure)).collect::<Vec<_>>();
        // over its wait, and lifted before it; none of it lost, nor of the strokes after
        for apart in [0.1, 0.01] {
            let full = stroke(1.0, apart);
            let full = penned(true, &[&full, &full]);
            assert!(full.iter().any(|p| p[3] > 0));
            // no number for the pressure (its device has none), or 0 all the time
            for none in [f32::NAN, 0.0] {
                let none = stroke(none, apart);
                assert!(penned(false, &[&none, &none]) == full, "{apart}");
            }
            // (one without beside one that tells its pressure)
            let none = stroke(f32::NAN, apart);
            assert!(penned(true, &[&none, &none]) == full, "{apart}");
        }
        // held still it shows once the wait is over, the app looking again just then; its next stroke at once
        let (mut e, mut t) = (editor(), Touches::default());
        let pen = |phase, time| PointerEvent::new(1, phase, PointerKind::Pen, 100.0, 100.0, 0.0, 0.0, time);
        t.handle(&mut e, pen(Phase::Down, 1.0));
        assert!(!e.stroking() && t.owns(1) && t.hold_in(1.1).is_some_and(|s| s > 0.2 && s < 0.21));
        assert!(!t.hold(&mut e, 1.2) && t.hold(&mut e, 1.305) && e.stroking() && t.hold_in(1.4).is_none());
        t.handle(&mut e, pen(Phase::Up, 1.5));
        assert!(!e.stroking());
        t.handle(&mut e, pen(Phase::Down, 2.0));
        assert!(e.stroking());
        t.handle(&mut e, pen(Phase::Up, 2.1));
        // taken back, or lost, before it pressed: nothing
        for lost in [false, true] {
            let (mut e, mut t) = (editor(), Touches::default());
            t.handle(&mut e, pen(Phase::Down, 1.0));
            if lost {
                t.all_lost(&mut e);
            } else {
                t.handle(&mut e, pen(Phase::Cancel, 1.1));
            }
            assert!(!t.owns(1) && t.hold_in(1.1).is_none() && !painted(&mut e) && !e.can_undo());
        }
    }

    #[test]
    fn a_quick_circle_comes_out_round_by_finger_pen_and_mouse_on_both_layers() {
        // a circle of 100 px at 1200 px a second, 60 samples a second
        for kind in [PointerKind::Touch, PointerKind::Pen, PointerKind::Mouse] {
            for vector in [false, true] {
                let mut e = Editor::new(Document::new(400, 400, 72));
                e.set_viewport(Viewport { width: 400.0, height: 400.0, density: 1.0, insets: [0.0; 4] });
                e.actual_size();
                if vector {
                    e.add_vector_layer();
                }
                let mut t = Touches::default();
                t.settings.finger_drawing = true;
                for i in 0..=36 {
                    let (sin, cos) = (i as f32 * 0.2).sin_cos();
                    let phase = match i {
                        0 => Phase::Down,
                        36 => Phase::Up,
                        _ => Phase::Move,
                    };
                    let time = 1.0 + f64::from(i) / 60.0;
                    t.handle(&mut e, ev(1, phase, kind, 200.0 + 100.0 * cos, 200.0 + 100.0 * sin, time));
                }
                assert!(painted(&mut e), "{kind:?} {vector}");
                if !vector {
                    continue;
                }
                // the line kept turns a little at a time: joined straight it turned 11 degrees a sample
                let line = e.document().layers.iter().find_map(|l| l.strokes.first()).expect("a line").clone();
                let turn = line
                    .path
                    .windows(3)
                    .map(|w| {
                        let (ax, ay, bx, by) = (w[1].x - w[0].x, w[1].y - w[0].y, w[2].x - w[1].x, w[2].y - w[1].y);
                        (ax * by - ay * bx).atan2(ax * bx + ay * by).abs().to_degrees()
                    })
                    .fold(0.0f32, f32::max);
                assert!(turn < 7.0, "{kind:?}: {turn} degrees");
            }
        }
    }

    #[test]
    fn a_cancelled_pen_stroke_leaves_nothing() {
        let (mut e, mut t) = (editor(), Touches::default());
        t.handle(&mut e, ev(1, Phase::Down, PointerKind::Pen, 100.0, 100.0, 0.0));
        t.handle(&mut e, ev(1, Phase::Move, PointerKind::Pen, 150.0, 100.0, 0.1));
        t.handle(&mut e, ev(1, Phase::Cancel, PointerKind::Pen, 150.0, 100.0, 0.2));
        assert!(!painted(&mut e) && !e.can_undo());
    }

    /// The phone the gestures were measured on: 329 dots an inch, the canvas fitted into it.
    fn phone() -> Editor {
        let mut e = Editor::new(Document::new(540, 1170, 72));
        e.set_viewport(Viewport { width: 1080.0, height: 2340.0, density: 329.0 / 160.0, insets: [0.0; 4] });
        e
    }

    use Phase::{Down, Move, Up};

    /// A finger's part in a report: which, what it does and where.
    type Part = (u64, Phase, f32, f32);
    /// Reports, by the milliseconds they come at.
    type Steps<'a> = &'a [(f64, &'a [Part])];

    /// One report of the system's: every finger's part at `time`, then the interface read, as the apps do.
    fn report(t: &mut Touches, e: &mut Editor, time: f64, parts: &[Part]) -> Option<TouchOutcome> {
        let mut out = None;
        for &(id, phase, x, y) in parts {
            out = touch(t, e, id, phase, x, y, time).or(out);
        }
        t.settle(e);
        t.hold(e, time);
        out
    }

    /// Reports `steps` (milliseconds from second `t0`).
    fn play(t: &mut Touches, e: &mut Editor, t0: f64, steps: Steps<'_>) -> Option<TouchOutcome> {
        steps.iter().fold(None, |out, (ms, parts)| report(t, e, t0 + ms / 1000.0, parts).or(out))
    }

    /// Two fingers at (540, 1100) ± `radius` along `degrees`.
    fn two(phase: Phase, radius: f32, degrees: f32) -> [Part; 2] {
        let (s, c) = degrees.to_radians().sin_cos();
        [(1, phase, 540.0 - radius * c, 1100.0 - radius * s), (2, phase, 540.0 + radius * c, 1100.0 + radius * s)]
    }

    /// Two fingers landing, taken evenly to another radius and angle over `steps` reports, and lifted.
    fn pinch(e: &mut Editor, t: &mut Touches, t0: f64, from: (f32, f32), to: (f32, f32), steps: u32) {
        report(t, e, t0, &two(Down, from.0, from.1));
        for k in 1..=steps {
            let f = k as f32 / steps as f32;
            let (r, a) = (from.0 + (to.0 - from.0) * f, from.1 + (to.1 - from.1) * f);
            report(t, e, t0 + 0.15 + 0.03 * f64::from(k), &two(Move, r, a));
        }
        report(t, e, t0 + 0.2 + 0.03 * f64::from(steps), &two(Up, to.0, to.1));
    }

    /// A finger's stroke done straight away, as a pen's is: what a finger's should leave.
    fn at_once(e: &mut Editor, steps: &[(f64, f32, f32)]) {
        for (k, &(time, x, y)) in steps.iter().enumerate() {
            let pen = ev(1, Move, PointerKind::Touch, x, y, time).pen_state(1.0);
            if e.wants_ticks() {
                e.tick(time);
            }
            if k == 0 {
                assert!(e.stroke_begin(Vec2::new(x, y), pen));
            } else {
                e.stroke_to(Vec2::new(x, y), pen);
            }
        }
        e.stroke_end();
    }

    #[test]
    fn taps_are_told_from_gestures_as_measured() {
        let (a, b) = ((400.0, 1200.0), (700.0, 1200.0));
        let down: [Part; 2] = [(1, Down, a.0, a.1), (2, Down, b.0, b.1)];
        let up = |dx: f32| [(1, Up, a.0 + dx, a.1), (2, Up, b.0 + dx, b.1)];
        let (mut e, mut t) = (phone(), Touches::default());
        let mut t0 = 0.0;
        // a stroke to undo, then the fingers: whether they undid it, the canvas staying where it was
        let mut tapped = |what: &str, steps: Steps<'_>, tap: bool| {
            t0 += 10.0;
            t.handle(&mut e, ev(9, Down, PointerKind::Pen, 300.0, 500.0, t0));
            t.handle(&mut e, ev(9, Up, PointerKind::Pen, 800.0, 700.0, t0 + 0.4));
            let (done, view) = (e.history_done(), e.to_screen());
            let out = play(&mut t, &mut e, t0 + 1.0, steps);
            assert_eq!(out, tap.then_some(TouchOutcome::Undo), "{what}");
            assert_eq!(e.history_done(), done - usize::from(tap), "{what}");
            if tap {
                assert_eq!(e.to_screen(), view, "{what}: a tap moves nothing");
            }
        };
        for (ms, tap) in [(150.0, true), (350.0, true), (500.0, true), (550.0, false), (700.0, false)] {
            tapped(&format!("{ms} ms"), &[(0.0, &down), (ms, &up(0.0))], tap);
        }
        for (px, tap) in [(5.0, true), (10.0, true), (12.0, true), (14.0, true), (16.0, false), (20.0, false)] {
            let moved = [(1, Move, a.0 + px, a.1), (2, Move, b.0 + px, b.1)];
            tapped(&format!("moved {px} px"), &[(0.0, &down), (50.0, &moved), (100.0, &up(px))], tap);
        }
        // measured: landing 100 and 300 ms apart, lifting 200 ms apart; read: no landing or lifting a long
        // press after the last, however long in all
        for (ms, tap) in [(100.0, true), (300.0, true), (450.0, true), (550.0, false)] {
            let steps: [(f64, &[_]); 3] = [(0.0, &down[..1]), (ms, &down[1..]), (ms + 80.0, &up(0.0))];
            tapped(&format!("landing {ms} ms apart"), &steps, tap);
        }
        for (ms, tap) in [(200.0, true), (450.0, true), (550.0, false)] {
            let lifts = up(0.0);
            let steps: [(f64, &[_]); 3] = [(0.0, &down), (80.0, &lifts[..1]), (80.0 + ms, &lifts[1..])];
            tapped(&format!("lifting {ms} ms apart"), &steps, tap);
        }
        let lifts = up(0.0);
        let slow: [(f64, &[_]); 4] =
            [(0.0, &down[..1]), (450.0, &down[1..]), (900.0, &lifts[..1]), (1350.0, &lifts[1..])];
        tapped("1.35 s in all", &slow, true);
        // the second finger's own way counts from its own landing
        let late = [(2, Down, b.0 + 10.0, b.1)];
        let on = [(1, Move, a.0 + 10.0, a.1), (2, Move, b.0 + 20.0, b.1)];
        let steps: [(f64, &[_]); 4] = [(0.0, &down[..1]), (50.0, &late), (100.0, &on), (150.0, &up(10.0))];
        tapped("each 10 px from its landing", &steps, true);
    }

    #[test]
    fn the_canvas_moves_the_fingers_whole_way_and_scales_from_where_they_were_told_from_a_tap() {
        let (mut e, mut t) = (phone(), Touches::default());
        t.settings.finger_drawing = false;
        let at = |e: &Editor| e.to_screen().apply(Vec2::ZERO);
        // 16 px move it 16, 100 in ten steps 100
        for (way, steps) in [(16.0, 1u16), (100.0, 10)] {
            let start = at(&e);
            report(&mut t, &mut e, 1.0, &[(1, Down, 400.0, 1100.0), (2, Down, 600.0, 1100.0)]);
            for k in 1..=steps {
                let d = way * f32::from(k) / f32::from(steps);
                let parts = [(1, Move, 400.0 + d, 1100.0), (2, Move, 600.0 + d, 1100.0)];
                report(&mut t, &mut e, 1.1 + 0.02 * f64::from(k), &parts);
            }
            report(&mut t, &mut e, 2.0, &[(1, Up, 400.0 + way, 1100.0), (2, Up, 600.0 + way, 1100.0)]);
            assert!(at(&e).distance(start + Vec2::new(way, 0.0)) < 0.01, "{way} px: {:?}", at(&e) - start);
        }
        // measured: 150 to 170 px from the middle in four steps scaled by 340 / 330, 150 to 225 in eight
        // by 450 / 337.5; read: the spread when they first moved (585 px) changed by 16 px or more (555), 300 to
        // 150 in twenty by 300 / 555
        for (from, to, steps, scale) in
            [(150.0, 170.0, 4, 340.0 / 330.0), (150.0, 225.0, 8, 450.0 / 337.5), (300.0, 150.0, 20, 300.0 / 555.0)]
        {
            let before = e.zoom();
            pinch(&mut e, &mut t, 3.0, (from, 0.0), (to, 0.0), steps);
            assert!((e.zoom() / before / scale - 1.0).abs() < 1e-3, "{from} to {to}: {}", e.zoom() / before);
        }
        assert_eq!(e.rotation_degrees(), 0.0);
        // far across and down in one report: one finger's place in before the other's looks like a turn
        // and a pinch, and is neither
        let (zoom, start) = (e.zoom(), at(&e));
        report(&mut t, &mut e, 9.0, &two(Down, 75.0, 0.0));
        let [p, q] = two(Move, 75.0, 0.0);
        report(&mut t, &mut e, 9.1, &[(1, Move, p.2 + 40.0, p.3 + 90.0), (2, Move, q.2 + 40.0, q.3 + 90.0)]);
        assert!((e.zoom() / zoom - 1.0).abs() < 1e-5 && e.rotation_degrees() == 0.0);
        assert!(at(&e).distance(start + Vec2::new(40.0, 90.0)) < 0.01);
    }

    #[test]
    fn a_pinch_moves_scales_and_turns_the_canvas_each_from_its_own_start() {
        let (mut e, mut t) = (phone(), Touches::default());
        let at = |e: &Editor| e.to_screen().apply(Vec2::new(270.0, 585.0));
        // measured: each finger 15 px out a pixel at a time scaled the canvas by 330 / 318 (the spread at the
        // first move, 302, changed by 16 px) and, neither finger having gone 16 px, undid as a tap
        let (zoom, middle) = (e.zoom(), at(&e));
        report(&mut t, &mut e, 1.0, &two(Down, 150.0, 0.0));
        for k in 1..=15u8 {
            report(&mut t, &mut e, 1.1 + 0.02 * f64::from(k), &two(Move, 150.0 + f32::from(k), 0.0));
            let want = if k < 9 { 1.0 } else { (300.0 + 2.0 * f32::from(k)) / 318.0 };
            assert!((e.zoom() / zoom - want).abs() < 1e-4, "{k} px: {}", e.zoom() / zoom);
        }
        assert_eq!(report(&mut t, &mut e, 1.5, &two(Up, 165.0, 0.0)), Some(TouchOutcome::Undo));
        // the middle stays where the fingers' is (the screen's 540, 1100 here)
        let pinned = e.to_screen().apply(e.screen_to_canvas(Vec2::new(540.0, 1100.0)).unwrap());
        assert!(pinned.distance(Vec2::new(540.0, 1100.0)) < 0.01 && at(&e) != middle);
        // both 15 px the same way while they spread 10 px: moved by all 15 at once, not scaled
        let (mut e, mut t) = (phone(), Touches::default());
        let (zoom, start) = (e.zoom(), at(&e));
        report(&mut t, &mut e, 1.0, &[(1, Down, 400.0, 1100.0), (2, Down, 700.0, 1100.0)]);
        report(&mut t, &mut e, 1.05, &[(1, Move, 395.0, 1105.0), (2, Move, 705.0, 1105.0)]);
        assert_eq!(at(&e), start);
        report(&mut t, &mut e, 1.1, &[(1, Move, 395.0, 1116.0), (2, Move, 705.0, 1116.0)]);
        assert!(at(&e).distance(start + Vec2::new(0.0, 16.0)) < 0.01 && e.zoom() == zoom);
        // a third finger lands, the first two go on as they were: the third doesn't count
        report(&mut t, &mut e, 1.2, &[(3, Down, 550.0, 1500.0)]);
        report(&mut t, &mut e, 1.3, &[(1, Move, 395.0, 1136.0), (2, Move, 705.0, 1136.0), (3, Move, 500.0, 1400.0)]);
        assert!(at(&e).distance(start + Vec2::new(0.0, 36.0)) < 0.01 && e.zoom() == zoom);
    }

    #[test]
    fn an_upright_canvas_turns_past_a_threshold_by_the_whole_angle() {
        // as measured: degrees, the fingers' distance from the middle, and how far the canvas turned
        for (degrees, radius, turned) in [
            (5.0, 150.0, 0.0),
            (7.0, 200.0, 0.0),
            (7.5, 300.0, 0.0),
            (8.0, 200.0, 8.0),
            (9.0, 200.0, 9.0),
            (-9.0, 200.0, -9.0),
            (9.0, 100.0, 9.0),
            (13.0, 200.0, 13.0),
            (31.0, 150.0, 31.0),
        ] {
            let (mut e, mut t) = (phone(), Touches::default());
            let zoom = e.zoom();
            pinch(&mut e, &mut t, 1.0, (radius, 0.0), (radius, degrees), 10);
            assert!((e.rotation_degrees() - turned).abs() < 0.02, "{degrees} at {radius}: {}", e.rotation_degrees());
            assert!((e.zoom() / zoom - 1.0).abs() < 1e-3);
            // with the setting off it never turns
            let (mut e, mut t) = (phone(), Touches::default());
            t.settings.rotate_with_two_fingers = false;
            pinch(&mut e, &mut t, 1.0, (radius, 0.0), (radius, degrees), 10);
            assert_eq!(e.rotation_degrees(), 0.0);
        }
        // nothing, then all of it at once, then upright again from 5 degrees and kept there
        let (mut e, mut t) = (phone(), Touches::default());
        report(&mut t, &mut e, 1.0, &two(Down, 200.0, 0.0));
        for (k, (degrees, turned)) in
            [(4.0, 0.0), (7.4, 0.0), (8.2, 8.2), (9.0, 9.0), (5.2, 5.2), (4.8, 0.0), (-2.0, 0.0)]
                .into_iter()
                .enumerate()
        {
            report(&mut t, &mut e, 1.1 + 0.1 * k as f64, &two(Move, 200.0, degrees));
            assert!((e.rotation_degrees() - turned).abs() < 0.02, "{degrees}: {}", e.rotation_degrees());
        }
        // a pinch and a turn in one gesture
        let (mut e, mut t) = (phone(), Touches::default());
        let zoom = e.zoom();
        pinch(&mut e, &mut t, 1.0, (150.0, 0.0), (250.0, 20.0), 20);
        assert!((e.rotation_degrees() - 20.0).abs() < 0.05 && e.zoom() / zoom > 1.4);
    }

    /// A canvas turned by `degrees` (0: as it opens) and nothing touching it.
    fn turned(degrees: f32) -> (Editor, Touches) {
        let mut e = phone();
        e.rotate_by(degrees);
        (e, Touches::default())
    }

    #[test]
    fn a_turn_ending_near_a_quarter_ends_on_it_exactly() {
        // from, by how much the fingers turn, and the turn it ends at
        for (from, by, ends) in [
            (30.0, -28.0, 0.0),
            (30.0, -33.0, 0.0),
            (-14.0, 17.0, 0.0),
            (3.0, -6.0, 0.0),
            (60.0, 27.0, 90.0),
            (-60.0, -34.0, -90.0),
            (150.0, 33.0, 180.0),
            (-150.0, -26.0, 180.0),
            // and not from further off
            (30.0, -24.0, 6.0),
            (30.0, -36.0, 0.0),
            (30.0, -38.0, -8.0),
            (30.0, 10.0, 40.0),
            (-45.0, 90.0, 45.0),
        ] {
            let (mut e, mut t) = turned(from);
            pinch(&mut e, &mut t, 1.0, (200.0, 0.0), (240.0, by), 60);
            let (is, m) = (e.rotation_degrees(), e.to_screen());
            let what = format!("{from} by {by}: {is}");
            if ends % 90.0 == 0.0 {
                let off = wrap((is - ends).to_radians()).to_degrees();
                assert!(off.abs() < 1e-3, "{what}");
                assert!(m.b == 0.0 && m.c == 0.0 || m.a == 0.0 && m.d == 0.0, "{what}, not exactly: {m:?}");
            } else {
                assert!((is - ends).abs() < 0.05, "{what}");
            }
        }
    }

    #[test]
    fn a_pinch_or_a_scroll_that_twists_a_little_leaves_an_upright_canvas_upright() {
        for twist in [-7.0, -3.0, 2.0, 5.5, 7.4] {
            // a pinch
            let (mut e, mut t) = turned(0.0);
            let zoom = e.zoom();
            pinch(&mut e, &mut t, 1.0, (150.0, 0.0), (280.0, twist), 30);
            let m = e.to_screen();
            assert!(m.b == 0.0 && m.c == 0.0 && e.zoom() / zoom > 1.5, "{twist}: {m:?}");
            // a scroll
            let (mut e, mut t) = turned(0.0);
            let start = e.to_screen().apply(Vec2::ZERO);
            report(&mut t, &mut e, 1.0, &two(Down, 200.0, 0.0));
            for k in 1..=30u8 {
                let f = f32::from(k) / 30.0;
                let [p, q] = two(Move, 200.0, twist * f);
                let parts = [(p.0, p.1, p.2, p.3 + 300.0 * f), (q.0, q.1, q.2, q.3 + 300.0 * f)];
                report(&mut t, &mut e, 1.1 + 0.02 * f64::from(k), &parts);
            }
            let m = e.to_screen();
            assert!(m.b == 0.0 && m.c == 0.0, "{twist}: {m:?}");
            assert!(m.apply(Vec2::ZERO).distance(start + Vec2::new(0.0, 300.0)) < 0.1, "{twist}: it scrolled");
        }
        // a canvas turned on purpose isn't turned by so small a twist either
        let (mut e, mut t) = turned(30.0);
        pinch(&mut e, &mut t, 1.0, (150.0, 0.0), (280.0, 4.5), 30);
        assert!((e.rotation_degrees() - 30.0).abs() < 1e-3);
    }

    #[test]
    fn a_slow_turn_goes_through_upright_and_on_and_isnt_held_there_twice() {
        let (mut e, mut t) = turned(20.0);
        report(&mut t, &mut e, 1.0, &two(Down, 200.0, 0.0));
        let mut time = 1.1;
        let mut to = |e: &mut Editor, t: &mut Touches, by: f32| {
            time += 0.01;
            report(t, e, time, &two(Move, 200.0, by));
            e.rotation_degrees()
        };
        // a fifth of a degree at a time, down to 20 past upright
        for k in 26..=200i16 {
            let by = -0.2 * f32::from(k);
            let want = 20.0 + by;
            let is = to(&mut e, &mut t, by);
            if (-7.4..=4.9).contains(&want) {
                assert_eq!(is, 0.0, "at {want}");
            } else if !(-7.6..=5.1).contains(&want) {
                assert!((is - want).abs() < 0.02, "at {want}: {is}");
            }
        }
        // back over it with the same fingers: with them all the way
        for k in 0..=200i16 {
            let by = -40.0 + 0.2 * f32::from(k);
            let is = to(&mut e, &mut t, by);
            assert!((is - (20.0 + by)).abs() < 0.02, "back at {}: {is}", 20.0 + by);
        }
        // the next two fingers find it again
        report(&mut t, &mut e, 9.0, &two(Up, 200.0, 0.0));
        pinch(&mut e, &mut t, 10.0, (200.0, 0.0), (200.0, -18.0), 40);
        assert_eq!(e.rotation_degrees(), 0.0);
    }

    #[test]
    fn locking_and_letting_go_turn_the_canvas_about_the_fingers_middle() {
        let (mut e, mut t) = turned(25.0);
        // the fingers' middle going across as they turn and open
        let at = |k: u16| {
            let f = f32::from(k);
            let (s, c) = (-0.5 * f).to_radians().sin_cos();
            let (r, x, y) = (200.0 + 0.5 * f, 540.0 + 2.0 * f, 1100.0 - f);
            ([(1, Move, x - r * c, y - r * s), (2, Move, x + r * c, y + r * s)], Vec2::new(x, y))
        };
        let (start, _) = at(0);
        report(&mut t, &mut e, 1.0, &start.map(|(id, _, x, y)| (id, Down, x, y)));
        for k in 1..=20 {
            report(&mut t, &mut e, 1.0 + 0.01 * f64::from(k), &at(k).0);
        }
        let mut under = e.screen_to_canvas(at(20).1).unwrap();
        let (mut last, mut jumps) = (e.rotation_degrees(), 0);
        for k in 21..=90 {
            let (parts, middle) = at(k);
            report(&mut t, &mut e, 1.0 + 0.01 * f64::from(k), &parts);
            let is = e.rotation_degrees();
            jumps += usize::from((is - last).abs() > 2.0);
            last = is;
            let shown = e.to_screen().apply(under);
            assert!(shown.distance(middle) < 0.05, "{k}, turned {is}: {shown:?} for {middle:?}");
            under = e.screen_to_canvas(middle).unwrap();
        }
        assert_eq!(jumps, 2, "it locked and let go");
        assert!((last + 20.0).abs() < 0.05, "{last}");
    }

    #[test]
    fn a_finger_shows_nothing_until_it_moves_on_and_then_its_stroke_is_whole_from_where_it_landed() {
        let (mut e, mut t) = (phone(), Touches::default());
        let steps: Vec<(f64, f32, f32)> = [0.0f32, 3.0, 8.0, 14.0, 16.0, 17.0, 60.0, 130.0, 220.0]
            .map(|d| (1.0 + f64::from(d) / 500.0, 300.0 + d, 900.0))
            .into();
        for (k, &(time, x, y)) in steps.iter().enumerate() {
            report(&mut t, &mut e, time, &[(1, if k == 0 { Down } else { Move }, x, y)]);
            // 16 px: still held still; 17: a stroke
            assert_eq!(e.stroking(), x >= 317.0, "{x}");
            assert_eq!(painted(&mut e), x >= 317.0, "{x}");
        }
        let &(time, x, y) = steps.last().unwrap();
        report(&mut t, &mut e, time, &[(1, Up, x, y)]);
        let mut whole = phone();
        at_once(&mut whole, &[steps.clone(), vec![(time, x, y)]].concat());
        assert_eq!(e.history_done(), 1);
        assert!(e.document() == whole.document(), "the same stroke as one that never waited");
    }

    #[test]
    fn a_finger_that_lifts_without_moving_leaves_its_dot_then() {
        let (mut e, mut t) = (phone(), Touches::default());
        report(&mut t, &mut e, 1.0, &[(1, Down, 500.0, 900.0)]);
        report(&mut t, &mut e, 1.3, &[(1, Move, 502.0, 900.0)]);
        assert!(!painted(&mut e) && !e.stroking());
        report(&mut t, &mut e, 1.4, &[(1, Up, 502.0, 900.0)]);
        assert!(painted(&mut e) && e.history_done() == 1);
        // a spray held as long has laid what it would have meanwhile
        let spray = || {
            let mut e = phone();
            e.tools_mut().settings_mut().stroke.continuous = true;
            e
        };
        let (mut e, mut t) = (spray(), Touches::default());
        report(&mut t, &mut e, 1.0, &[(1, Down, 500.0, 900.0)]);
        report(&mut t, &mut e, 1.45, &[(1, Move, 501.0, 900.0)]);
        report(&mut t, &mut e, 1.46, &[(1, Up, 501.0, 900.0)]);
        let mut whole = spray();
        at_once(&mut whole, &[(1.0, 500.0, 900.0), (1.45, 501.0, 900.0), (1.46, 501.0, 900.0)]);
        assert!(painted(&mut e) && e.document() == whole.document());
        // one called off by the system leaves nothing
        let (mut e, mut t) = (phone(), Touches::default());
        report(&mut t, &mut e, 1.0, &[(1, Down, 500.0, 900.0)]);
        report(&mut t, &mut e, 1.2, &[(1, Phase::Cancel, 500.0, 900.0)]);
        assert!(!painted(&mut e) && !t.hold(&mut e, 2.0));
    }

    #[test]
    fn the_pens_first_mark_is_there_at_once() {
        for kind in [PointerKind::Pen, PointerKind::Mouse] {
            let (mut e, mut t) = (phone(), Touches::default());
            t.handle(&mut e, ev(5, Down, kind, 300.0, 900.0, 1.0));
            assert!(e.stroking() && painted(&mut e), "{kind:?}: drawn as it touches, not once it moves or lifts");
            t.handle(&mut e, ev(5, Up, kind, 300.0, 900.0, 1.01));
            assert_eq!(e.history_done(), 1);
        }
        // a finger resting by the pen changes nothing: not the pen's first mark, and none of its own
        let draw = |finger: bool| {
            let (mut e, mut t) = (phone(), Touches::default());
            if finger {
                report(&mut t, &mut e, 0.9, &[(1, Down, 700.0, 1500.0)]);
            }
            t.handle(&mut e, ev(5, Down, PointerKind::Pen, 300.0, 900.0, 1.0));
            assert!(painted(&mut e));
            for k in 1..=6 {
                let time = 1.0 + 0.1 * f64::from(k);
                t.handle(&mut e, ev(5, Move, PointerKind::Pen, 300.0 + 40.0 * k as f32, 900.0, time));
                if finger {
                    report(&mut t, &mut e, time, &[(1, Move, 700.0, 1500.0 + 8.0 * k as f32)]);
                }
            }
            t.handle(&mut e, ev(5, Up, PointerKind::Pen, 540.0, 900.0, 1.7));
            if finger {
                report(&mut t, &mut e, 1.9, &[(1, Up, 700.0, 1548.0)]);
            }
            e
        };
        let (with, alone) = (draw(true), draw(false));
        assert!(with.document() == alone.document() && with.history_done() == 1);
        assert_eq!(with.colour(), alone.colour());
    }

    #[test]
    fn a_second_finger_while_the_first_still_waits_makes_it_a_gesture() {
        for apart in [0.02, 0.1, 0.3, 0.45] {
            let (mut e, mut t) = (phone(), Touches::default());
            report(&mut t, &mut e, 1.0, &[(1, Down, 400.0, 1100.0)]);
            report(&mut t, &mut e, 1.0 + apart / 2.0, &[(1, Move, 408.0, 1100.0)]);
            report(&mut t, &mut e, 1.0 + apart, &[(2, Down, 600.0, 1100.0)]);
            assert!(!painted(&mut e) && !e.stroking());
            let start = e.to_screen().apply(Vec2::ZERO);
            report(&mut t, &mut e, 1.6, &[(1, Move, 408.0, 1160.0), (2, Move, 600.0, 1160.0)]);
            assert!(e.to_screen().apply(Vec2::ZERO).distance(start + Vec2::new(0.0, 60.0)) < 0.01);
            report(&mut t, &mut e, 1.7, &[(2, Up, 600.0, 1160.0)]);
            // the finger left behind neither draws nor picks a colour
            report(&mut t, &mut e, 1.8, &[(1, Move, 300.0, 900.0)]);
            report(&mut t, &mut e, 2.9, &[(1, Up, 300.0, 900.0)]);
            assert!(!painted(&mut e) && !e.can_undo());
            assert_eq!(e.colour().rgb_hex(), 0);
        }
    }

    /// A pinch whose first finger lands early and has already moved `gone` pixels when the second lands
    /// `after` milliseconds later; then both open by 60 px.
    fn quick_pinch(e: &mut Editor, t: &mut Touches, t0: f64, after: f64, gone: f32) {
        let at = |ms: f64| t0 + ms / 1000.0;
        report(t, e, at(0.0), &[(1, Down, 450.0, 1200.0)]);
        let moves = (after / 10.0).max(1.0) as u32;
        for k in 1..=moves {
            let f = k as f32 / moves as f32;
            report(t, e, at(after * f64::from(f)), &[(1, Move, 450.0 - gone * f, 1200.0)]);
        }
        report(t, e, at(after), &[(2, Down, 650.0, 1200.0)]);
        for k in 1..=24u8 {
            let d = 2.5 * f32::from(k);
            let parts = [(1, Move, 450.0 - gone - d, 1200.0), (2, Move, 650.0 + d, 1200.0)];
            report(t, e, at(after + 10.0 * f64::from(k)), &parts);
        }
        let up = [(1, Up, 390.0 - gone, 1200.0), (2, Up, 710.0, 1200.0)];
        assert!(report(t, e, at(after + 300.0), &up).is_none());
    }

    #[test]
    fn a_quick_pinch_zooms_and_leaves_no_mark_unless_its_first_finger_was_drawing_already() {
        for after in [20.0, 50.0, 100.0, 150.0, 200.0, 250.0] {
            for gone in [0.0, 10.0, 12.0, 14.0, 16.0, 17.0, 20.0, 40.0, 80.0, 160.0] {
                let (mut e, mut t) = (phone(), Touches::default());
                let (zoom, view) = (e.zoom(), e.to_screen());
                quick_pinch(&mut e, &mut t, 1.0, after, gone);
                let what = format!("the second {after} ms later, the first {gone} px on");
                // how far it went decides, not how long it took
                if gone <= 16.0 {
                    assert!(!painted(&mut e) && !e.can_undo(), "{what}: no mark");
                    assert!(e.zoom() / zoom > 1.2, "{what}: {}", e.zoom() / zoom);
                } else {
                    assert!(painted(&mut e) && e.history_done() == 1, "{what}: its stroke stays");
                    assert_eq!(e.to_screen(), view, "{what}: and the canvas too");
                }
            }
        }
    }

    #[test]
    fn the_systems_own_limits_are_followed() {
        // a device that lets a finger move 24 px and calls 400 ms a long press
        let blue = craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x33_66CC);
        let device = || {
            let (mut e, mut t) = (phone(), Touches::default());
            e.fill_layer(blue);
            t.limits = TouchLimits::told(24.0, 0.4);
            (e, t)
        };
        for (gone, draws) in [(20.0, false), (24.0, false), (25.0, true)] {
            let (mut e, mut t) = device();
            report(&mut t, &mut e, 1.0, &[(1, Down, 450.0, 1200.0)]);
            report(&mut t, &mut e, 1.1, &[(1, Move, 450.0 + gone, 1200.0)]);
            assert_eq!(e.stroking(), draws, "{gone} px");
        }
        let (mut e, mut t) = device();
        report(&mut t, &mut e, 1.0, &[(1, Down, 500.0, 900.0)]);
        assert!(t.hold_in(1.0).is_some_and(|s| s > 0.4 && s < 0.41));
        assert!(!t.hold(&mut e, 1.395) && t.hold(&mut e, 1.405));
        assert_eq!(e.colour().rgb_hex(), 0x33_66CC);
        report(&mut t, &mut e, 1.5, &[(1, Up, 500.0, 900.0)]);
        // and a tap ends with it
        for (ms, tap) in [(400.0, true), (450.0, false)] {
            let done = e.history_done();
            report(&mut t, &mut e, 3.0, &two(Down, 150.0, 0.0));
            let out = report(&mut t, &mut e, 3.0 + ms / 1000.0, &two(Up, 150.0, 0.0));
            assert_eq!((out.is_some(), e.history_done()), (tap, done - usize::from(tap)), "{ms} ms");
        }
        // a system that says nothing sensible: the measured ones
        for (slop, hold) in [(0.0, 0.0), (f32::NAN, f64::NAN), (-3.0, -1.0)] {
            assert_eq!(TouchLimits::told(slop, hold), TouchLimits::default());
        }
        assert_eq!(TouchLimits::default().slop(329.0 / 160.0), 16.0);
    }

    #[test]
    fn a_second_finger_during_a_stroke_is_ignored_and_the_first_draws_on() {
        // as measured: the second lands 250 ms in, the first goes on 300 ms later
        let drawn = [(1.0, 300.0), (1.05, 350.0), (1.1, 450.0), (1.15, 550.0), (1.55, 650.0)];
        let (mut e, mut t) = (phone(), Touches::default());
        let view = e.to_screen();
        for (time, x) in drawn {
            if x == 650.0 {
                report(&mut t, &mut e, 1.25, &[(2, Down, 700.0, 1500.0)]);
                assert!(e.stroking());
                report(&mut t, &mut e, time, &[(1, Move, x, 1900.0), (2, Move, 800.0, 1500.0)]);
            } else {
                report(&mut t, &mut e, time, &[(1, if x == 300.0 { Down } else { Move }, x, 1900.0)]);
            }
        }
        assert!(report(&mut t, &mut e, 1.65, &[(1, Up, 650.0, 1900.0), (2, Up, 800.0, 1500.0)]).is_none());
        let mut whole = phone();
        let steps: Vec<_> = drawn.iter().map(|&(time, x)| (time, x, 1900.0)).chain([(1.65, 650.0, 1900.0)]).collect();
        at_once(&mut whole, &steps);
        assert!(e.document() == whole.document(), "the stroke as if it had been alone");
        assert!(e.history_done() == 1 && e.to_screen() == view);
        // both lifted soon after the second landed: no tap
        report(&mut t, &mut e, 2.0, &[(1, Down, 300.0, 1800.0)]);
        report(&mut t, &mut e, 2.05, &[(1, Move, 400.0, 1800.0)]);
        report(&mut t, &mut e, 2.1, &[(2, Down, 700.0, 1500.0)]);
        let out = report(&mut t, &mut e, 2.15, &[(1, Up, 400.0, 1800.0), (2, Up, 700.0, 1500.0)]);
        assert_eq!((out, e.history_done()), (None, 2));
        // the first lifted, the stroke is done: the second, the first landed again and a third do nothing
        report(&mut t, &mut e, 3.0, &[(1, Down, 300.0, 1700.0)]);
        report(&mut t, &mut e, 3.1, &[(1, Move, 500.0, 1700.0)]);
        report(&mut t, &mut e, 3.2, &[(2, Down, 700.0, 1500.0)]);
        report(&mut t, &mut e, 3.3, &[(1, Up, 500.0, 1700.0)]);
        assert!(!e.stroking() && e.history_done() == 3);
        let was = e.document().clone();
        report(&mut t, &mut e, 3.4, &[(2, Move, 900.0, 1300.0)]);
        report(&mut t, &mut e, 3.5, &[(1, Down, 400.0, 1000.0)]);
        report(&mut t, &mut e, 3.6, &[(3, Down, 200.0, 1000.0)]);
        report(&mut t, &mut e, 3.7, &[(1, Move, 500.0, 900.0), (2, Move, 800.0, 1400.0), (3, Move, 90.0, 900.0)]);
        assert!(!t.hold(&mut e, 4.4));
        let up = [(1, Up, 500.0, 900.0), (2, Up, 800.0, 1400.0), (3, Up, 90.0, 900.0)];
        assert!(report(&mut t, &mut e, 4.5, &up).is_none());
        assert!(*e.document() == was && e.to_screen() == view && e.history_done() == 3);
        // all up: the next ones tap and draw again
        report(&mut t, &mut e, 5.0, &[(1, Down, 400.0, 1200.0), (2, Down, 700.0, 1200.0)]);
        let out = report(&mut t, &mut e, 5.1, &[(1, Up, 400.0, 1200.0), (2, Up, 700.0, 1200.0)]);
        assert_eq!((out, e.history_done()), (Some(TouchOutcome::Undo), 2));
        report(&mut t, &mut e, 6.0, &[(1, Down, 300.0, 500.0)]);
        report(&mut t, &mut e, 6.1, &[(1, Move, 500.0, 500.0)]);
        assert!(e.stroking());
    }

    #[test]
    fn a_second_finger_is_ignored_while_a_tool_drags_something_out() {
        for mode in [ToolMode::Ruler(0), ToolMode::Liquify] {
            let (mut e, mut t) = (phone(), Touches::default());
            e.fill_layer(craftstudiopaint_engine::colour::Rgba::BLACK);
            t.mode = mode;
            let at_it = |t: &Touches| [t.ruling, t.operating].contains(&Some(1));
            report(&mut t, &mut e, 1.0, &[(1, Down, 300.0, 900.0)]);
            assert!(!at_it(&t), "{mode:?} waits as a stroke does");
            report(&mut t, &mut e, 1.1, &[(1, Move, 500.0, 950.0)]);
            assert!(at_it(&t), "{mode:?}");
            let view = e.to_screen();
            report(&mut t, &mut e, 1.5, &[(2, Down, 700.0, 1500.0)]);
            report(&mut t, &mut e, 1.6, &[(1, Move, 600.0, 1000.0), (2, Move, 800.0, 1500.0)]);
            assert!(at_it(&t) && e.to_screen() == view, "{mode:?}");
            report(&mut t, &mut e, 1.7, &[(1, Up, 600.0, 1000.0)]);
            assert!(!at_it(&t) && !e.liquifying(), "{mode:?}");
            report(&mut t, &mut e, 1.8, &[(2, Up, 800.0, 1500.0)]);
            assert_eq!(e.to_screen(), view, "{mode:?}");
            // the ruler runs from where its finger landed to where it lifted
            let canvas = |e: &Editor, x: f32, y: f32| e.screen_to_canvas(Vec2::new(x, y)).unwrap();
            let ruler = craftstudiopaint_engine::rulers::Ruler::Line {
                a: canvas(&e, 300.0, 900.0),
                b: canvas(&e, 600.0, 1000.0),
            };
            assert_eq!(e.rulers_shown(), if mode == ToolMode::Ruler(0) { vec![ruler] } else { vec![] });
        }
    }

    #[test]
    fn a_finger_held_still_picks_the_colour_under_it() {
        let blue = craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x33_66CC);
        // whatever the tool in hand, a view tool too
        for mode in [ToolMode::Draw, ToolMode::Hand, ToolMode::Operation(0), ToolMode::Eyedropper] {
            let (mut e, mut t) = (phone(), Touches::default());
            e.fill_layer(blue);
            t.mode = mode;
            let (done, view) = (e.history_done(), e.to_screen());
            assert_eq!(t.hold_in(1.0), None);
            report(&mut t, &mut e, 1.0, &[(1, Down, 500.0, 900.0)]);
            // an app's timer looks again just after, never before
            assert!(t.hold_in(1.2).is_some_and(|s| s > 0.301 && s < 0.32), "{:?}", t.hold_in(1.2));
            report(&mut t, &mut e, 1.3, &[(1, Move, 504.0, 903.0)]);
            assert!(!t.hold(&mut e, 1.4), "measured: 400 ms isn't long");
            assert_eq!(e.colour().rgb_hex(), 0);
            assert!(t.hold(&mut e, 1.5), "500 ms is");
            assert_eq!(e.colour().rgb_hex(), 0x33_66CC, "{mode:?}");
            assert_eq!(t.hold_in(1.5), None);
            // it stays the eyedropper till it lifts: nothing drawn, nothing moved
            e.set_colour(craftstudiopaint_engine::colour::Rgba::BLACK);
            report(&mut t, &mut e, 1.7, &[(1, Move, 600.0, 1000.0)]);
            assert_eq!(e.colour().rgb_hex(), 0x33_66CC, "{mode:?}");
            report(&mut t, &mut e, 1.8, &[(1, Up, 600.0, 1000.0)]);
            assert_eq!((e.history_done(), e.to_screen()), (done, view), "{mode:?}");
        }
        // a second finger while one is held picking: the canvas stays, no tap, the first picks on
        let (mut e, mut t) = (phone(), Touches::default());
        e.fill_layer(blue);
        let (done, view) = (e.history_done(), e.to_screen());
        report(&mut t, &mut e, 1.0, &[(1, Down, 500.0, 900.0)]);
        assert!(t.hold(&mut e, 1.5));
        e.set_colour(craftstudiopaint_engine::colour::Rgba::BLACK);
        report(&mut t, &mut e, 1.6, &[(2, Down, 700.0, 900.0)]);
        report(&mut t, &mut e, 1.7, &[(1, Move, 450.0, 1000.0), (2, Move, 800.0, 1100.0)]);
        assert_eq!((e.to_screen(), e.colour().rgb_hex()), (view, 0x33_66CC));
        assert!(report(&mut t, &mut e, 1.8, &[(1, Up, 450.0, 1000.0), (2, Up, 800.0, 1100.0)]).is_none());
        assert_eq!(e.history_done(), done);
        // lifted before an app looked: still a long press, no dot
        let (mut e, mut t) = (phone(), Touches::default());
        e.fill_layer(blue);
        let done = e.history_done();
        touch(&mut t, &mut e, 1, Down, 500.0, 900.0, 1.0);
        touch(&mut t, &mut e, 1, Up, 500.0, 900.0, 1.6);
        assert_eq!((e.colour().rgb_hex(), e.history_done()), (0x33_66CC, done));
        // one that moved on draws, however long it then stays
        e.set_colour(craftstudiopaint_engine::colour::Rgba::BLACK);
        report(&mut t, &mut e, 3.0, &[(1, Down, 500.0, 900.0)]);
        report(&mut t, &mut e, 3.1, &[(1, Move, 560.0, 900.0)]);
        assert!(!t.hold(&mut e, 4.5));
        report(&mut t, &mut e, 4.6, &[(1, Up, 560.0, 900.0)]);
        assert_eq!((e.colour().rgb_hex(), e.history_done()), (0, done + 1));
        // a late report of a finger already far off is a stroke, not a long press (a busy app's)
        touch(&mut t, &mut e, 1, Down, 500.0, 1200.0, 6.0);
        touch(&mut t, &mut e, 1, Move, 600.0, 1200.0, 6.7);
        touch(&mut t, &mut e, 1, Up, 700.0, 1200.0, 6.8);
        assert_eq!((e.colour().rgb_hex(), e.history_done()), (0, done + 2));
    }

    #[test]
    fn the_touch_settings_hold_for_every_gesture() {
        use crate::modkeys::{LONG_PRESS, Process, TempTool};
        let fill = |e: &mut Editor| {
            e.fill_layer(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x33_66CC));
            e.history_done()
        };
        // fingers don't draw: one draws nothing, moved or held, two are as ever
        let (mut e, mut t) = (phone(), Touches::default());
        let done = fill(&mut e);
        t.settings.finger_drawing = false;
        report(&mut t, &mut e, 1.0, &[(1, Down, 500.0, 900.0)]);
        report(&mut t, &mut e, 2.0, &[(1, Move, 700.0, 900.0)]);
        report(&mut t, &mut e, 2.1, &[(1, Up, 700.0, 900.0)]);
        assert_eq!((e.colour().rgb_hex(), e.history_done()), (0, done));
        let zoom = e.zoom();
        pinch(&mut e, &mut t, 3.0, (150.0, 0.0), (225.0, 0.0), 8);
        assert!((e.zoom() / zoom - 450.0 / 337.5).abs() < 1e-3);
        let tap = |e: &mut Editor, t: &mut Touches, t0: f64, n: u64| {
            let fingers = |phase| (1..=n).map(|id| (id, phase, 200.0 * id as f32, 1100.0)).collect::<Vec<_>>();
            report(t, e, t0, &fingers(Down));
            report(t, e, t0 + 0.1, &fingers(Up))
        };
        assert_eq!(tap(&mut e, &mut t, 5.0, 2), Some(TouchOutcome::Undo));
        assert_eq!(tap(&mut e, &mut t, 6.0, 3), Some(TouchOutcome::Redo));
        // each tap off by its own setting
        t.settings.two_finger_tap_undo = false;
        assert_eq!((tap(&mut e, &mut t, 7.0, 2), e.history_done()), (None, done));
        t.settings.two_finger_tap_undo = true;
        assert_eq!(tap(&mut e, &mut t, 8.0, 2), Some(TouchOutcome::Undo));
        t.settings.three_finger_tap_redo = false;
        assert_eq!((tap(&mut e, &mut t, 9.0, 3), e.history_done()), (None, done - 1));
        // a long press set to nothing in the modifier key settings: the finger draws on from where it
        // landed; set to the eraser: it erases, and the tool in hand is back once it lifts
        let held = |process: Process| {
            let (mut e, mut t) = (phone(), Touches::default());
            fill(&mut e);
            let mut p = e.prefs().clone();
            p.modifier_keys.replace(None, LONG_PRESS, &[process]);
            e.set_prefs(p);
            let tool = e.tools().sub_tool().name.clone();
            // the layer's pixels along the stroke, and their opacity in all
            let covered = |e: &mut Editor| {
                e.flush();
                let layer = e.document().layer(e.layer()).unwrap();
                let pixels: Vec<[u8; 4]> = (500..=600)
                    .map(|x| {
                        let p = e.screen_to_canvas(Vec2::new(x as f32, 900.0)).unwrap();
                        layer.pixels.pixel(p.x as u32, p.y as u32)
                    })
                    .collect();
                let opacity: u32 = pixels.iter().map(|p| u32::from(p[3])).sum();
                (pixels, opacity)
            };
            let before = covered(&mut e);
            report(&mut t, &mut e, 1.0, &[(1, Down, 500.0, 900.0)]);
            assert!(t.hold(&mut e, 1.55) && e.stroking());
            report(&mut t, &mut e, 1.7, &[(1, Move, 600.0, 900.0)]);
            report(&mut t, &mut e, 1.8, &[(1, Up, 600.0, 900.0)]);
            assert_eq!((e.colour().rgb_hex(), e.tools().sub_tool().name.clone()), (0, tool));
            (before, covered(&mut e))
        };
        let (before, drawn) = held(Process::None);
        assert!(drawn.0 != before.0 && drawn.1 == before.1, "{before:?} {drawn:?}");
        let (before, erased) = held(Process::Tool(TempTool::Eraser));
        assert!(erased.1 < before.1, "{before:?} {erased:?}");
    }

    #[test]
    fn where_fingers_dont_draw_one_swipes_the_canvas_along_and_a_long_press_picks_its_colour() {
        use crate::modkeys::{LONG_PRESS, Process, SINGLE_SWIPE};
        let blue = craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x33_66CC);
        let rig = || {
            let (mut e, mut t) = (phone(), Touches::default());
            e.fill_layer(blue);
            t.settings.finger_drawing = false;
            (e.history_done(), e, t)
        };
        let at = |e: &Editor| e.to_screen().apply(Vec2::ZERO);
        // as the modifier key settings ship: a swipe takes the hand from where the finger landed, nothing
        // moving until it is past the system's limit, then by its whole way
        for mode in [ToolMode::Draw, ToolMode::Ruler(0), ToolMode::Liquify, ToolMode::Operation(0)] {
            let (done, mut e, mut t) = rig();
            t.mode = mode;
            let start = at(&e);
            report(&mut t, &mut e, 1.0, &[(1, Down, 500.0, 900.0)]);
            report(&mut t, &mut e, 1.05, &[(1, Move, 510.0, 912.0)]);
            assert_eq!(at(&e), start, "{mode:?}");
            report(&mut t, &mut e, 1.1, &[(1, Move, 530.0, 940.0)]);
            assert!(at(&e).distance(start + Vec2::new(30.0, 40.0)) < 0.01, "{mode:?}: {:?}", at(&e) - start);
            report(&mut t, &mut e, 1.2, &[(1, Move, 430.0, 1040.0)]);
            report(&mut t, &mut e, 1.3, &[(1, Up, 430.0, 1040.0)]);
            assert!(at(&e).distance(start + Vec2::new(-70.0, 140.0)) < 0.01, "{mode:?}");
            assert_eq!((e.history_done(), e.colour().rgb_hex(), e.rulers_shown().len()), (done, 0, 0), "{mode:?}");
            // held still: the eyedropper, until it lifts (liquify's own settings give a long press nothing)
            report(&mut t, &mut e, 2.0, &[(1, Down, 500.0, 900.0)]);
            assert!(t.hold_in(2.0).is_some() && !t.hold(&mut e, 2.4) && t.hold(&mut e, 2.5));
            let picks = mode != ToolMode::Liquify;
            assert_eq!(e.colour().rgb_hex(), if picks { 0x33_66CC } else { 0 }, "{mode:?}");
            let to = if picks { 700.0 } else { 500.0 };
            report(&mut t, &mut e, 2.6, &[(1, Move, to, 900.0)]);
            report(&mut t, &mut e, 2.7, &[(1, Up, to, 900.0)]);
            assert!(at(&e).distance(start + Vec2::new(-70.0, 140.0)) < 0.01 && e.history_done() == done);
            // a tap: nothing
            e.set_colour(craftstudiopaint_engine::colour::Rgba::BLACK);
            report(&mut t, &mut e, 3.0, &[(1, Down, 500.0, 900.0)]);
            report(&mut t, &mut e, 3.1, &[(1, Up, 504.0, 900.0)]);
            assert_eq!((e.colour().rgb_hex(), e.history_done()), (0, done), "{mode:?}");
        }
        // a swipe and a long press set to nothing: nothing, and no timer kept waking
        let (done, mut e, mut t) = rig();
        let mut p = e.prefs().clone();
        p.modifier_keys.replace(None, SINGLE_SWIPE, &[Process::None]);
        p.modifier_keys.replace(None, LONG_PRESS, &[Process::None]);
        e.set_prefs(p);
        let (view, start) = (e.to_screen(), at(&e));
        report(&mut t, &mut e, 1.0, &[(1, Down, 500.0, 900.0)]);
        assert!(t.hold(&mut e, 1.5) && t.hold_in(1.6).is_none() && !t.hold(&mut e, 2.0));
        report(&mut t, &mut e, 2.1, &[(1, Move, 600.0, 1000.0)]);
        report(&mut t, &mut e, 2.2, &[(1, Up, 600.0, 1000.0)]);
        assert_eq!((e.to_screen(), e.colour().rgb_hex(), e.history_done()), (view, 0, done));
        assert_eq!(at(&e), start);
        // a second finger after a swipe began: the two move the canvas on together
        let (_, mut e, mut t) = rig();
        let start = at(&e);
        report(&mut t, &mut e, 1.0, &[(1, Down, 500.0, 900.0)]);
        report(&mut t, &mut e, 1.1, &[(1, Move, 500.0, 940.0)]);
        report(&mut t, &mut e, 1.2, &[(2, Down, 700.0, 900.0)]);
        report(&mut t, &mut e, 1.3, &[(1, Move, 500.0, 960.0), (2, Move, 700.0, 920.0)]);
        assert!(at(&e).distance(start + Vec2::new(0.0, 60.0)) < 0.01, "{:?}", at(&e) - start);
    }

    #[test]
    fn a_long_press_set_to_the_object_tool_drags_the_line_under_the_finger() {
        use crate::modkeys::{LONG_PRESS, Process, TempTool};
        let mut e = phone();
        let id = e.add_vector_layer();
        e.select_tool_named("Pen");
        let (a, b) = (Vec2::new(300.0, 1000.0), Vec2::new(800.0, 1000.0));
        e.stroke_begin_as(a, PenState::new(1.0, 0.0), false);
        for k in 1..=40 {
            e.stroke_to(a.lerp(b, k as f32 / 40.0), PenState::new(1.0, f64::from(k) * 0.01));
        }
        e.stroke_end();
        let mut p = e.prefs().clone();
        p.modifier_keys.replace(None, LONG_PRESS, &[Process::Tool(TempTool::Object)]);
        e.set_prefs(p);
        let (tool, done) = (e.tools().sub_tool().name.clone(), e.history_done());
        let line = |e: &Editor| e.document().layer(id).and_then(|l| l.strokes[0].bounds()).unwrap();
        let before = line(&e);
        let mut t = Touches::default();
        report(&mut t, &mut e, 1.0, &[(1, Down, 550.0, 1000.0)]);
        assert!(t.hold(&mut e, 1.5) && e.picked().is_some() && !e.stroking());
        report(&mut t, &mut e, 1.6, &[(1, Move, 550.0, 1100.0)]);
        report(&mut t, &mut e, 1.7, &[(1, Up, 550.0, 1100.0)]);
        let after = line(&e);
        // the press is on one of its points: that point goes the finger's way (50 canvas pixels)
        assert!(after.3 > before.3 + 40.0 && (after.0 - before.0).abs() < 1.0, "{before:?} {after:?}");
        assert_eq!(e.history_done(), done + 1);
        // lifted: what it picked goes, the pen still in hand, a finger draws again
        assert!(e.picked().is_none());
        assert_eq!(e.tools().sub_tool().name, tool);
        report(&mut t, &mut e, 2.0, &[(1, Down, 300.0, 600.0)]);
        report(&mut t, &mut e, 2.1, &[(1, Move, 400.0, 600.0)]);
        assert!(e.stroking());
        report(&mut t, &mut e, 2.2, &[(1, Up, 400.0, 600.0)]);
        // held where there is no line: nothing at all
        let was = e.document().clone();
        report(&mut t, &mut e, 3.0, &[(1, Down, 550.0, 1800.0)]);
        assert!(t.hold(&mut e, 3.5) && e.picked().is_none());
        report(&mut t, &mut e, 3.6, &[(1, Move, 650.0, 1800.0)]);
        report(&mut t, &mut e, 3.7, &[(1, Up, 650.0, 1800.0)]);
        assert!(*e.document() == was);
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
