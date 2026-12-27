//! A tablet's pen, whichever way the system gives it, with all it says: pressure, lean, barrel turn,
//! eraser end and side buttons.
//!
//! - Windows with Windows Ink: the pen comes as winit's touches; the rest is read from the system's
//!   pointer messages before winit has them (`system`).
//! - Windows with the driver's Windows Ink off: the pen comes as the mouse; WinTab reads it (`wintab`).
//! - X11 and a Mac: the pen comes as the mouse; its own events are read beside it (`tablet`,
//!   `tablet_events`).
//! - Wayland: winit reads no pen; the tablet protocol does (`wayland`), and what it reads is handed on
//!   as the touches and hovering a pen makes on Windows.
//!
//! Each of the window's events takes along what the pen said as it came ([`Told`]), and the log says
//! which pens and tablets there are, how they are read and what the first strokes came to.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::Mutex;

/// Each pen pointer's last lean: radians from upright, and the direction it leans (radians
/// clockwise from screen-up); none for a pen that doesn't say.
static LEANS: Mutex<Option<HashMap<u64, (f32, f32)>>> = Mutex::new(None);
/// Each pen pointer's last pressure (0..1), for a pen that gives one.
static PRESSURES: Mutex<Option<HashMap<u64, f32>>> = Mutex::new(None);
/// Each pen pointer's last barrel turn, radians clockwise, for pens that give one.
static ROLLS: Mutex<Option<HashMap<u64, f32>>> = Mutex::new(None);
/// Each pen pointer's last flags (its side buttons held, its eraser end down).
static FLAGS: Mutex<Option<HashMap<u64, u32>>> = Mutex::new(None);
/// Each pointer the system has said is a pen (true) or a finger (false).
static KINDS: Mutex<Option<HashMap<u64, bool>>> = Mutex::new(None);
/// Pointers the system took back whose lift hasn't come yet.
static TAKEN_BACK: Mutex<Vec<u64>> = Mutex::new(Vec::new());
/// The lines the log has had of the pens and tablets, each told once.
static LOGGED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// The most of them (a loose plug tells the same devices again and again under new numbers).
const LINES: usize = 40;

/// A tablet's pen moving the mouse pointer (X11, a Mac and WinTab give it as the mouse): its pressure
/// (0..1) and whether its eraser end is the one on the tablet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MousePen {
    pub pressure: f32,
    pub eraser: bool,
}

/// The pen moving the mouse pointer now, while a tablet's pen is what moves it.
#[cfg(not(test))]
static MOUSE_PEN: Mutex<Option<MousePen>> = Mutex::new(None);
#[cfg(test)]
thread_local! {
    /// (a test's own: the pen of a test beside it made its mouse a pen's)
    static MOUSE_PEN: Mutex<Option<MousePen>> = const { Mutex::new(None) };
}

/// Does `what` with [`MOUSE_PEN`].
fn with_mouse_pen<R>(what: impl FnOnce(&Mutex<Option<MousePen>>) -> R) -> R {
    #[cfg(not(test))]
    return what(&MOUSE_PEN);
    #[cfg(test)]
    MOUSE_PEN.with(what)
}

/// The pen's latest readings under X11 and through WinTab, newest last: the mouse's moves come
/// apart from them (winit's own, on another connection or as other messages), and each takes the
/// reading made where it is, not the latest, which may be ahead of it or behind.
static MOUSE_PEN_TRAIL: Mutex<VecDeque<Reading>> = Mutex::new(VecDeque::new());

/// A reading of the pen moving the mouse pointer: where it put the pointer (window pixels), where the
/// pen itself was, finer than the pointer's whole pixels, if its tablet says, and how it was held.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reading {
    pointer: (f32, f32),
    pen: MousePen,
    fine: Option<(f32, f32)>,
    lean: Option<(f32, f32)>,
    roll: Option<f32>,
}
/// How many readings the trail keeps: more than come in while a slow frame is drawn.
const TRAIL: usize = 64;

/// The places a tablet's driver put the pen at since the mouse pointer's last event, oldest first. The
/// system tells the pointer's moves no oftener than they are taken, once a frame, where the pen is read
/// hundreds of times a second: these stand between two of them.
static BETWEEN: Mutex<Between> = Mutex::new(Between { read: VecDeque::new(), agreed: 0, last: None });

struct Between {
    /// The pen's pose at each place; none: it didn't press.
    read: VecDeque<Option<Pose>>,
    /// Whether each of the last 32 packets put the pen where the pointer was, the newest the lowest bit.
    agreed: u32,
    /// Where the pointer's last event was.
    last: Option<(f32, f32)>,
}

/// The most places kept between two of the pointer's events: half a second of a pen read 500 times a second.
const MOST_BETWEEN: usize = 256;
/// How many of the last 32 packets are to agree with the pointer for the places to be taken (a driver may map
/// its tablet otherwise than it says, or move the pointer as a mouse does).
const AGREED: u32 = 4;
/// How near (pixels) a place is to the pointer's last event to be that event's own, read after it.
const SAME_PLACE: f32 = 1.5;

/// What the mouse pointer did in one of its events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerDid {
    Move,
    Press,
    Lift,
}

/// The mouse pointer's id among the pens: a pen moving it keeps its lean, turn and flags there.
const MOUSE: u64 = u64::MAX;

const FLAG_BARREL: u32 = 0x1;
const FLAG_INVERTED: u32 = 0x2;
const FLAG_ERASER: u32 = 0x4;
/// The pen's second side button held: a flag of our own (Windows's pen flags have one).
const FLAG_SECOND_BARREL: u32 = 0x100;

/// What a pen said of itself at one of its samples.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// 0..1; none: it gives none.
    pub pressure: Option<f32>,
    /// Radians from upright, and the direction it leans (clockwise from screen-up); none: it doesn't say.
    pub lean: Option<(f32, f32)>,
    /// Its barrel's turn, radians clockwise.
    pub roll: Option<f32>,
    /// Its eraser end is the one on the tablet.
    pub eraser: bool,
    /// Its first and second side buttons, held.
    pub sides: [bool; 2],
    /// Where it was (window pixels), finer than the mouse pointer it moves, if its tablet says.
    pub fine: Option<(f32, f32)>,
}

/// What was read of the pen as one of the window's events came, kept with it until its frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    /// Where the pen, pressing, was between the event before and this one, each with its place.
    earlier: Vec<Pose>,
    /// Where the mouse pointer was, for one of the mouse's events whose own reading wasn't in yet.
    waits_at: Option<(f32, f32)>,
    pose: Option<Pose>,
}

impl Told {
    /// Of touch `id`: what its pen says now, if it is a pen's.
    pub fn touch(id: u64) -> Told {
        let pose = (is_pen(id) == Some(true)).then(|| Pose {
            pressure: of(&PRESSURES, id),
            lean: of(&LEANS, id),
            roll: of(&ROLLS, id),
            fine: None,
            ..held(id)
        });
        Told { pose, ..Told::default() }
    }

    /// Of the mouse pointer at `at` (window pixels): what the tablet pen moving it said there, else
    /// what it said last; and where it has been since the pointer's event before.
    pub fn mouse(at: (f32, f32), did: PointerDid) -> Told {
        let earlier = places_between(at, did);
        match read_at(at) {
            Some(pose) => Told { earlier, waits_at: None, pose: Some(pose) },
            None => {
                let pose = mouse_pen().map(|pen| Pose {
                    pressure: Some(pen.pressure),
                    lean: of(&LEANS, MOUSE),
                    roll: of(&ROLLS, MOUSE),
                    eraser: pen.eraser,
                    fine: None,
                    ..held(MOUSE)
                });
                Told { earlier, waits_at: Some(at), pose }
            }
        }
    }

    /// The pen having said `pose`, for tests.
    #[cfg(test)]
    pub fn of(pose: Option<Pose>) -> Told {
        Told { pose, ..Told::default() }
    }

    /// The pen having been at the places of `earlier` before, for tests.
    #[cfg(test)]
    pub fn after(self, earlier: Vec<Pose>) -> Told {
        Told { earlier, ..self }
    }

    /// Where the pen, pressing, was since the event before (each pose has its place).
    pub fn earlier(&self) -> &[Pose] {
        &self.earlier
    }

    /// What the pen said (none: no pen's event). A reading that came after its event (the tablet's
    /// messages and the mouse's cross) is taken now.
    pub fn pose(&self) -> Option<Pose> {
        self.waits_at.and_then(read_at).or(self.pose)
    }
}

/// What `all` keeps for pointer `id`.
fn of<T: Copy>(all: &Mutex<Option<HashMap<u64, T>>>, id: u64) -> Option<T> {
    all.lock().ok()?.as_ref()?.get(&id).copied()
}

/// Keeps `value` for pointer `id` in `all` (none: nothing).
fn keep<T>(all: &Mutex<Option<HashMap<u64, T>>>, id: u64, value: Option<T>) {
    if let Ok(mut all) = all.lock() {
        let all = all.get_or_insert_with(Default::default);
        match value {
            Some(v) => all.insert(id, v),
            None => all.remove(&id),
        };
    }
}

/// Pen `id`'s end on the tablet and its side buttons, in a pose saying nothing else.
fn held(id: u64) -> Pose {
    let flags = of(&FLAGS, id).unwrap_or(0);
    Pose {
        eraser: flags & (FLAG_INVERTED | FLAG_ERASER) != 0,
        sides: [flags & FLAG_BARREL != 0, flags & FLAG_SECOND_BARREL != 0],
        ..Pose::default()
    }
}

/// A tablet's driver put the pen at `place` (window pixels; none: it doesn't say), held as
/// [`set_mouse_pen`] last said; whether that is where the pointer was then (`agrees`).
#[cfg_attr(not(windows), allow(dead_code))]
fn pen_was_at(place: Option<(f32, f32)>, agrees: bool) {
    let Some(pen) = mouse_pen() else { return };
    let pose = place.filter(|_| pen.pressure > 0.0).map(|at| Pose {
        pressure: Some(pen.pressure),
        lean: of(&LEANS, MOUSE),
        roll: of(&ROLLS, MOUSE),
        eraser: pen.eraser,
        fine: Some(at),
        ..held(MOUSE)
    });
    if let Ok(mut between) = BETWEEN.lock() {
        between.agreed = between.agreed << 1 | u32::from(agrees);
        if between.read.len() >= MOST_BETWEEN {
            between.read.pop_front();
        }
        between.read.push_back(pose);
    }
}

/// Where the pen, pressing, was since the pointer's event before this one at `at`, whose own place is left
/// out. A lift takes the places up to it and a press leaves those of its own stroke for its next move, for
/// the driver's packets are read before the pointer's events of the same frame.
fn places_between(at: (f32, f32), did: PointerDid) -> Vec<Pose> {
    let Ok(mut between) = BETWEEN.lock() else { return Vec::new() };
    let last = between.last.replace(at);
    let agreed = between.agreed.count_ones() >= AGREED;
    let read = &mut between.read;
    let taken: Vec<Option<Pose>> = match did {
        PointerDid::Move => read.drain(..).collect(),
        PointerDid::Lift => {
            let to = read.iter().position(Option::is_none).map_or(read.len(), |up| up + 1);
            read.drain(..to).collect()
        }
        PointerDid::Press => {
            let own = read.iter().rposition(Option::is_none).map_or(0, |up| up + 1);
            read.drain(..own);
            Vec::new()
        }
    };
    if !agreed {
        return Vec::new();
    }
    let is_at = |p: &Pose, at: (f32, f32)| {
        p.fine.is_some_and(|(x, y)| (x - at.0).abs() <= SAME_PLACE && (y - at.1).abs() <= SAME_PLACE)
    };
    let mut places: Vec<Pose> = taken.into_iter().flatten().collect();
    // the event before may have come ahead of its own packet
    if let Some(own) = last.and_then(|last| places.iter().take(2).rposition(|p| is_at(p, last))) {
        places.drain(..=own);
    }
    if places.last().is_some_and(|p| is_at(p, at)) {
        places.pop();
    }
    places
}

/// The pose of the pen moving the mouse pointer as it was read with the pointer at `at`, if it was lately.
fn read_at(at: (f32, f32)) -> Option<Pose> {
    mouse_pen()?;
    let r = reading_at(at)?;
    let (lean, roll, fine) = (r.lean, r.roll, r.fine);
    Some(Pose { pressure: Some(r.pen.pressure), lean, roll, eraser: r.pen.eraser, fine, ..held(MOUSE) })
}

/// Pointer `id`'s pen pressure as it now is (none: it gives none).
#[cfg_attr(not(windows), allow(dead_code))]
fn pen_pressure(id: u64, pressure: Option<f32>) {
    keep(&PRESSURES, id, pressure.map(|p| p.clamp(0.0, 1.0)));
}

/// Pointer `id`'s lean (none: it doesn't say) and turn as they now are.
fn keep_pose(id: u64, lean: Option<(f32, f32)>, roll: Option<f32>) {
    keep(&LEANS, id, lean);
    keep(&ROLLS, id, roll);
}

/// Pointer `id`'s pen flags as they now are.
fn pen_flags(id: u64, flags: u32) {
    keep(&FLAGS, id, Some(flags));
}

/// Whether pointer `id` is a pen (true) or a finger (false), if the system said which: a touch
/// screen may give its fingers a pressure too, so a pressure alone doesn't make a pen.
pub fn is_pen(id: u64) -> Option<bool> {
    of(&KINDS, id)
}

/// The system said pointer `id` is a pen (`pen`) or a finger.
fn pointer_kind(id: u64, pen: bool) {
    keep(&KINDS, id, Some(pen));
}

/// The system took pointer `id` back (a palm it has made out, say).
#[cfg_attr(not(windows), allow(dead_code))]
fn taken_back(id: u64) {
    if let Ok(mut all) = TAKEN_BACK.lock()
        && !all.contains(&id)
    {
        all.push(id);
    }
}

/// Whether pointer `id`, lifting, is one the system took back: winit gives that as any other lift.
pub fn was_taken_back(id: u64) -> bool {
    let Ok(mut all) = TAKEN_BACK.lock() else { return false };
    let found = all.iter().position(|p| *p == id);
    found.map(|at| all.swap_remove(at)).is_some()
}

/// The tablet pen moving the mouse pointer, if one is (none: a mouse, or a system that gives the
/// pen as a pen).
fn mouse_pen() -> Option<MousePen> {
    with_mouse_pen(|pen| pen.lock().ok().and_then(|p| *p))
}

/// The latest reading of the pen moving the mouse pointer made with the pointer at `at`.
fn reading_at(at: (f32, f32)) -> Option<Reading> {
    let near = |p: (f32, f32)| (p.0 - at.0).abs() < 1e-3 && (p.1 - at.1).abs() < 1e-3;
    MOUSE_PEN_TRAIL.lock().ok()?.iter().rev().find(|r| near(r.pointer)).copied()
}

/// The pen moving the mouse pointer was read with the pointer at `at`, itself at `fine` (window
/// pixels, finer than whole ones) if its tablet says: held as [`set_mouse_pen`] last said.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn keep_fine_mouse_pen_at(at: (f32, f32), pen: MousePen, fine: Option<(f32, f32)>) {
    let reading = Reading { pointer: at, pen, fine, lean: of(&LEANS, MOUSE), roll: of(&ROLLS, MOUSE) };
    if let Ok(mut trail) = MOUSE_PEN_TRAIL.lock() {
        if trail.len() >= TRAIL {
            trail.pop_front();
        }
        trail.push_back(reading);
    }
}

/// What moves the mouse pointer now: a tablet's pen with its lean (none: its tablet doesn't say),
/// or (none) something else.
fn set_mouse_pen(pen: Option<(MousePen, Option<(f32, f32)>)>) {
    with_mouse_pen(|now| {
        if let Ok(mut now) = now.lock() {
            *now = pen.map(|(p, _)| p);
        }
    });
    // another pointer moving it: the pen's readings are past
    if pen.is_none()
        && let Ok(mut trail) = MOUSE_PEN_TRAIL.lock()
    {
        trail.clear();
        if let Ok(mut between) = BETWEEN.lock() {
            between.read.clear();
        }
    }
    keep(&LEANS, MOUSE, pen.and_then(|(_, lean)| lean));
    // no pen moving it: no turn either
    if pen.is_none() {
        set_mouse_pen_roll(None);
    }
}

/// The barrel turn (radians clockwise) of the tablet pen moving the mouse pointer, if its tablet
/// gives one (WinTab's twist, as an Art Pen's).
fn set_mouse_pen_roll(roll: Option<f32>) {
    keep(&ROLLS, MOUSE, roll.filter(|_| mouse_pen().is_some()));
}

/// A line about the pens and tablets for the log, told once and no more than [`LINES`] of them:
/// whether it was told.
fn tell_once(line: String) -> bool {
    let new = LOGGED.lock().is_ok_and(|mut logged| logged.len() < LINES && logged.insert(line.clone()));
    if new {
        log::info!("pen: {line}");
    }
    new
}

/// How a pen that is touch `id` is read, for the log.
pub fn touch_way(id: u64) -> &'static str {
    if id >= tools::FIRST_ID {
        "a pen, through Wayland's tablet protocol"
    } else if cfg!(windows) {
        "a pen, through Windows Ink"
    } else {
        "a pen, as the system's touches"
    }
}

/// How a pen that moves the mouse is read, for the log.
pub const MOUSE_WAY: &str = if cfg!(windows) {
    "a pen, through WinTab"
} else if cfg!(target_os = "macos") {
    "a pen, through the Mac's tablet events"
} else {
    "a pen, through X11"
};

/// The first strokes (and presses on the interface) by each way of pointing, for the log: what they
/// came by, and the pressure and lean they had.
#[derive(Default)]
pub struct Strokes {
    /// Those going on, by their pointer.
    now: HashMap<u64, Stroke>,
    /// How many of each way were told.
    told: HashMap<&'static str, u32>,
}

struct Stroke {
    way: &'static str,
    pressures: Option<(f32, f32)>,
    leans: bool,
    samples: u32,
}

/// The strokes told of each way.
const STROKES: u32 = 3;

impl Strokes {
    /// Pointer `id` went down, read by `way`.
    pub fn begin(&mut self, id: u64, way: &'static str) {
        if self.told.get(way).is_none_or(|n| *n < STROKES) {
            self.now.insert(id, Stroke { way, pressures: None, leans: false, samples: 0 });
        }
    }

    /// A sample of it while down, with the pen's pose if it is a pen's.
    pub fn sample(&mut self, id: u64, pose: Option<&Pose>) {
        let Some(s) = self.now.get_mut(&id) else { return };
        s.samples += 1;
        let Some(pose) = pose else { return };
        s.leans |= pose.lean.is_some();
        if let Some(p) = pose.pressure {
            let (low, high) = s.pressures.unwrap_or((p, p));
            s.pressures = Some((low.min(p), high.max(p)));
        }
    }

    /// Pointer `id` lifted: what its stroke came to, for the log (none: enough were told).
    pub fn end(&mut self, id: u64) -> Option<String> {
        let s = self.now.remove(&id)?;
        let n = self.told.entry(s.way).or_default();
        *n += 1;
        let pressure = s
            .pressures
            .map_or_else(|| "no pressure told".to_owned(), |(low, high)| format!("pressure {low:.2} to {high:.2}"));
        let lean = if s.leans { "with tilt" } else { "no tilt told" };
        Some(format!("stroke {n} by {}: {pressure}, {lean}, {} samples", s.way, s.samples))
    }
}

/// Where a tablet pen's pressure and tilts are among its device's axes (XInput valuators): each
/// one's number and range; and whether the device is the pen's eraser end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
struct PenAxes {
    pressure: Option<(u16, f64, f64)>,
    tilt_x: Option<(u16, f64, f64)>,
    tilt_y: Option<(u16, f64, f64)>,
    eraser: bool,
}

/// A pen's reading as it last was: pressure (0..1) and tilts towards the right and the user,
/// degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
struct PenReading {
    pressure: f32,
    tilt_x: f32,
    tilt_y: f32,
}

/// The axes an XInput event carries, by number: `mask` says which (a bit each), `values` gives
/// them in that order, as fixed point (whole part, fraction of 2^32).
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
fn axis_values(mask: &[u32], values: &[(i32, u32)]) -> Vec<(u16, f64)> {
    let mut next = values.iter();
    let mut out = Vec::new();
    for (word, bits) in mask.iter().enumerate() {
        for bit in 0..32 {
            if bits & (1 << bit) == 0 {
                continue;
            }
            let Some(&(whole, part)) = next.next() else { return out };
            out.push(((word * 32 + bit) as u16, f64::from(whole) + f64::from(part) / 4_294_967_296.0));
        }
    }
    out
}

/// `last` with what an event's `values` change of the pen's `axes` (an axis it leaves out is as
/// it was): pressure from its range to 0..1; a tilt as degrees, its range taken as degrees when it
/// lies within ±90 (as tablets' drivers give it), else spread over ±60.
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
fn pen_reading(axes: &PenAxes, values: &[(u16, f64)], last: PenReading) -> PenReading {
    let of = |axis: Option<(u16, f64, f64)>| {
        let (n, min, max) = axis?;
        values.iter().find(|(k, _)| *k == n).map(|&(_, v)| (v, min, max))
    };
    let tilt = |axis, was: f32| {
        of(axis).map_or(was, |(v, min, max)| {
            if min >= -90.0 && max <= 90.0 {
                v as f32
            } else {
                let mid = (min + max) / 2.0;
                ((v - mid) / ((max - min) / 2.0).max(1e-9) * 60.0) as f32
            }
        })
    };
    PenReading {
        pressure: of(axes.pressure)
            .map_or(last.pressure, |(v, min, max)| ((v - min) / (max - min).max(1e-9)).clamp(0.0, 1.0) as f32),
        tilt_x: tilt(axes.tilt_x, last.tilt_x),
        tilt_y: tilt(axes.tilt_y, last.tilt_y),
    }
}

/// The lean of a pen tilted `tilt_x` degrees towards the right and `tilt_y` towards the user
/// (each −90..90): its angle from upright and the direction its top leans, clockwise from up.
fn lean_of(tilt_x: f32, tilt_y: f32) -> (f32, f32) {
    // short of flat, where the tangent runs off
    let tangent = |degrees: f32| degrees.clamp(-89.9, 89.9).to_radians().tan();
    let (x, y) = (tangent(tilt_x), tangent(tilt_y));
    (x.hypot(y).atan(), x.atan2(-y).rem_euclid(std::f32::consts::TAU))
}

/// Starts reading the pens over `window`, `wake` waking the app for what [`take_events`] then gives.
#[cfg(windows)]
pub fn watch(window: &winit::window::Window, _wake: winit::event_loop::EventLoopProxy<()>) {
    system::watch(window);
}

/// Starts reading the pens over `window`, `wake` waking the app for what [`take_events`] then gives.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn watch(window: &winit::window::Window, wake: winit::event_loop::EventLoopProxy<()>) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let on = match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Wayland(_)) => "Wayland",
        Ok(RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_)) => "X11",
        _ => "a system not known",
    };
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| "not told".to_owned());
    let (session, desktop) = (var("XDG_SESSION_TYPE"), var("XDG_CURRENT_DESKTOP"));
    tell_once(format!("the window is on {on} (session: {session}, desktop: {desktop})"));
    tablet::watch(window);
    #[cfg(target_os = "linux")]
    wayland::watch(window, wake);
    #[cfg(not(target_os = "linux"))]
    drop(wake);
}

/// Starts reading a tablet pen's pressure, lean and eraser end from the system's tablet events, on
/// a Mac.
#[cfg(target_os = "macos")]
pub fn watch(_window: &winit::window::Window, _wake: winit::event_loop::EventLoopProxy<()>) {
    tablet_events::watch();
}

#[cfg(not(any(windows, unix)))]
pub fn watch(_window: &winit::window::Window, _wake: winit::event_loop::EventLoopProxy<()>) {}

/// Starts a tablet driver's WinTab on `window` (Windows), once the window's first frame has shown: a
/// driver that takes long to answer then holds up a window that shows already, not one left blank.
/// `folder` keeps the record of how far that got. Elsewhere nothing.
pub fn start_tablet(_window: &winit::window::Window, _folder: &std::path::Path) {
    #[cfg(windows)]
    if wintab_trying(_folder) {
        system::start_tablet(_window);
        wintab_made(_folder);
    }
}

/// The record of a tablet driver's WinTab being started: "trying" and the app's version while it is,
/// "made" once it is.
#[cfg_attr(not(windows), allow(dead_code))]
const WINTAB_RECORD: &str = "wintab.txt";

/// A tablet driver's WinTab is about to be started: whether it is to be. Not if the run before went
/// down in it with this version (the record still says "trying"): it stays off then, with a line in
/// the log. Else the record says "trying" until [`wintab_made`].
#[cfg_attr(not(windows), allow(dead_code))]
fn wintab_trying(folder: &std::path::Path) -> bool {
    let path = folder.join(WINTAB_RECORD);
    let trying = format!("trying {}", env!("CRAFTSTUDIOPAINT_VERSION"));
    if std::fs::read_to_string(&path).is_ok_and(|saved| saved.trim() == trying) {
        log::warn!(
            "pen: WinTab left out: the tablet's driver took the app down as this version last started it, so the pen \
             comes through Windows Ink or as the mouse (deleting {WINTAB_RECORD} in the app's folder tries it again)"
        );
        return false;
    }
    wintab_record(&path, &trying);
    true
}

/// WinTab is started (or there is none to start).
#[cfg_attr(not(windows), allow(dead_code))]
fn wintab_made(folder: &std::path::Path) {
    wintab_record(&folder.join(WINTAB_RECORD), &format!("made {}", env!("CRAFTSTUDIOPAINT_VERSION")));
}

#[cfg_attr(not(windows), allow(dead_code))]
fn wintab_record(path: &std::path::Path, text: &str) {
    if let Err(e) = std::fs::write(path, text) {
        log::warn!("pen: WinTab's record couldn't be kept: {}", e.kind());
    }
}

/// Stops reading the pens, before the window's connection closes.
pub fn stop() {
    #[cfg(target_os = "linux")]
    wayland::stop();
}

/// The cursor the interface wants, shown for a pen hovering the window as for the mouse.
pub fn set_cursor(_icon: egui::CursorIcon) {
    #[cfg(target_os = "linux")]
    wayland::set_cursor(_icon);
}

/// What the pens read by the app itself did since the last call, for a window at `scale` physical
/// pixels a logical one: `each` gets the window events winit makes of a pen on Windows (touches with a
/// force, and the pointer moving as it hovers), one at a time, the pen's pose as it was with it.
pub fn take_events(_scale: f64, _each: impl FnMut(winit::event::WindowEvent)) {
    #[cfg(target_os = "linux")]
    hand_on(wayland::take_frames(), _scale, _each);
}

/// See [`take_events`].
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn hand_on(frames: Vec<tools::ToolFrame>, scale: f64, mut each: impl FnMut(winit::event::WindowEvent)) {
    for frame in frames {
        let id = frame.id;
        pointer_kind(id, true);
        keep_pose(id, frame.lean, frame.roll);
        // (a side button pressed and let go within the frame counts for what it did in it)
        pen_flags(id, frame.flags | frame.clicked);
        for event in frame.events {
            each(window_event(event, scale));
        }
        pen_flags(id, frame.flags);
    }
}

/// What a pen read by the app itself did: where in the window it is in logical pixels, its
/// pressure 0..1.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
enum PenEvent {
    /// Over the window, its tip up.
    Hover {
        id: u64,
        x: f64,
        y: f64,
    },
    Down {
        id: u64,
        x: f64,
        y: f64,
        pressure: f32,
    },
    Move {
        id: u64,
        x: f64,
        y: f64,
        pressure: f32,
    },
    Up {
        id: u64,
        x: f64,
        y: f64,
        pressure: f32,
    },
    /// Away from the window.
    Gone,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn window_event(event: PenEvent, scale: f64) -> winit::event::WindowEvent {
    use winit::dpi::PhysicalPosition;
    use winit::event::{DeviceId, Force, Touch, TouchPhase, WindowEvent};
    let device_id = DeviceId::dummy();
    let touch = |id, x: f64, y: f64, phase, pressure: f32| {
        WindowEvent::Touch(Touch {
            device_id,
            phase,
            location: PhysicalPosition::new(x * scale, y * scale),
            force: Some(Force::Normalized(f64::from(pressure))),
            id,
        })
    };
    match event {
        PenEvent::Hover { x, y, .. } => {
            WindowEvent::CursorMoved { device_id, position: PhysicalPosition::new(x * scale, y * scale) }
        }
        PenEvent::Down { id, x, y, pressure } => touch(id, x, y, TouchPhase::Started, pressure),
        PenEvent::Move { id, x, y, pressure } => touch(id, x, y, TouchPhase::Moved, pressure),
        PenEvent::Up { id, x, y, pressure } => touch(id, x, y, TouchPhase::Ended, pressure),
        PenEvent::Gone => WindowEvent::CursorLeft { device_id },
    }
}

mod tools;

#[cfg(target_os = "linux")]
mod wayland;

#[cfg(windows)]
#[allow(unsafe_code)]
mod wintab;

/// A Mac tablet's tilt (each −1..1, towards the right and up the tablet) as degrees towards the
/// right and towards the user, spread over ±60 as the X11 tilts in a raw range are.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn tablet_tilt((x, y): (f64, f64)) -> (f32, f32) {
    ((x.clamp(-1.0, 1.0) * 60.0) as f32, (-y.clamp(-1.0, 1.0) * 60.0) as f32)
}

/// What a Mac mouse event is to the middle button: its press, a drag with it held, its release, or
/// none of those.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum MacMiddle {
    Down,
    Held,
    Up,
    Other,
}

/// A Mac tablet pen's side buttons, from one event to the next. The tablet's driver gives each side
/// button as a click of its own choosing. Given as the right button (or as no click) it is the
/// pen's side button; given as the middle button it is that button, as the mouse's, and no side
/// button's press as well.
#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
struct MacSides {
    /// The middle button went down and hasn't come up.
    middle_down: bool,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl MacSides {
    /// Follows an event that is `event` to the middle button: whether the middle button is down
    /// with it (going down, held or coming up in it, or down since an earlier one).
    fn follow(&mut self, event: MacMiddle) -> bool {
        let down = self.middle_down || event != MacMiddle::Other;
        self.middle_down = match event {
            MacMiddle::Down | MacMiddle::Held => true,
            MacMiddle::Up => false,
            MacMiddle::Other => self.middle_down,
        };
        down
    }
}

/// The pen flags of a Mac tablet's event with a side button held (`side`) as its tablet point says:
/// the barrel's, unless the middle button is down with it, by the events so far (`middle`:
/// [`MacSides::follow`]) or by the system (`middle_pressed`, asked only then: a side button's
/// tablet point may come just before the click it gives).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn mac_side_flags(side: bool, middle: bool, middle_pressed: impl FnOnce() -> bool) -> u32 {
    if side && !middle && !middle_pressed() { FLAG_BARREL } else { 0 }
}

/// A Mac tablet's pen, which winit gives as the mouse: each mouse event a pen makes carries its
/// tablet point (pressure, tilt, buttons), read by a monitor of the app's events that sees it
/// before winit does; which end is near the tablet comes with its proximity. Unsafe as the
/// system's calls are.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod tablet_events {
    use std::cell::Cell;
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2_app_kit::{NSEvent, NSEventButtonMask, NSEventMask, NSEventSubtype, NSEventType, NSPointingDeviceType};

    use super::{MOUSE, MacMiddle, MacSides, MousePen};

    /// The middle button's number in a mouse event.
    const MIDDLE: isize = 2;
    /// The middle button in the mouse's buttons pressed now.
    const MIDDLE_PRESSED: usize = 1 << 2;

    thread_local! {
        /// The log has said that a tablet's pen came.
        static TOLD: Cell<bool> = const { Cell::new(false) };
    }

    pub fn watch() {
        // each of the pen's moves, not the last of them once a frame: stabilization counts them
        NSEvent::setMouseCoalescingEnabled(false);
        let mask = NSEventMask::LeftMouseDown
            | NSEventMask::LeftMouseUp
            | NSEventMask::LeftMouseDragged
            | NSEventMask::RightMouseDown
            | NSEventMask::RightMouseUp
            | NSEventMask::RightMouseDragged
            | NSEventMask::OtherMouseDown
            | NSEventMask::OtherMouseUp
            | NSEventMask::OtherMouseDragged
            | NSEventMask::MouseMoved
            | NSEventMask::TabletPoint
            | NSEventMask::TabletProximity;
        // the pen's end near the tablet is its eraser (as its proximity said)
        let eraser = Cell::new(false);
        // and whether the middle button is down, which a side button may be given as
        let sides = Cell::new(MacSides::default());
        let monitor = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: the system hands the monitor a live event, for as long as it runs
            read(unsafe { event.as_ref() }, &eraser, &sides);
            event.as_ptr()
        });
        // SAFETY: the monitor gives back the event it was given, for winit to take as ever
        match unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &monitor) } {
            // it watches for as long as the app runs
            Some(watching) => std::mem::forget(watching),
            None => log::warn!("pen: a tablet's pen isn't read: no monitor of the app's events"),
        }
    }

    /// A mouse or tablet event: the pen it comes from kept as what moves the mouse pointer, or
    /// none (the mouse's own event, or the pen gone from the tablet).
    fn read(event: &NSEvent, eraser: &Cell<bool>, sides: &Cell<MacSides>) {
        let kind = event.r#type();
        // the middle button, as the events of the mouse's other buttons say (a button's number is
        // only asked of them)
        let others = [NSEventType::OtherMouseDown, NSEventType::OtherMouseDragged, NSEventType::OtherMouseUp];
        let to_middle = if !others.contains(&kind) || event.buttonNumber() != MIDDLE {
            MacMiddle::Other
        } else if kind == NSEventType::OtherMouseDown {
            MacMiddle::Down
        } else if kind == NSEventType::OtherMouseUp {
            MacMiddle::Up
        } else {
            MacMiddle::Held
        };
        let mut state = sides.get();
        let middle = state.follow(to_middle);
        sides.set(state);
        // a subtype is only asked of a mouse's event (a tablet's own has none)
        let subtype =
            (kind != NSEventType::TabletPoint && kind != NSEventType::TabletProximity).then(|| event.subtype());
        if kind == NSEventType::TabletProximity || subtype == Some(NSEventSubtype::TabletProximity) {
            let near = event.isEnteringProximity();
            eraser.set(near && event.pointingDeviceType() == NSPointingDeviceType::Eraser);
            if !near {
                super::set_mouse_pen(None);
            }
        } else if kind == NSEventType::TabletPoint || subtype == Some(NSEventSubtype::TabletPoint) {
            let tilt = event.tilt();
            let (x, y) = super::tablet_tilt((tilt.x, tilt.y));
            let pen = MousePen { pressure: event.pressure().clamp(0.0, 1.0), eraser: eraser.get() };
            if TOLD.with(|t| !t.replace(true)) {
                super::tell_once(
                    "a tablet's pen, read through the Mac's tablet events, with pressure and tilt".to_owned(),
                );
            }
            super::set_mouse_pen(Some((pen, Some(super::lean_of(x, y)))));
            // a side button held is the barrel's, unless it is given as the middle button
            let side = event.buttonMask().intersects(NSEventButtonMask::PenLowerSide | NSEventButtonMask::PenUpperSide);
            let pressed = || NSEvent::pressedMouseButtons() & MIDDLE_PRESSED != 0;
            super::pen_flags(MOUSE, super::mac_side_flags(side, middle, pressed));
        } else {
            // the mouse or the trackpad moves the pointer
            super::set_mouse_pen(None);
        }
    }
}

/// A tablet's pen under X11: its devices found by their pressure axis, their XInput 2 events read
/// on a connection of our own, on a thread of its own.
#[cfg(all(unix, not(target_os = "macos")))]
mod tablet {
    use std::collections::HashMap;
    use std::error::Error;

    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::connection::Connection;
    use x11rb::protocol::Event;
    use x11rb::protocol::xinput::{self, ConnectionExt as _, DeviceClassData, XIEventMask};
    use x11rb::protocol::xproto::ConnectionExt as _;

    use super::{MousePen, PenAxes, PenReading};

    pub fn watch(window: &winit::window::Window) {
        let Ok(handle) = window.window_handle() else { return };
        let id = match handle.as_raw() {
            RawWindowHandle::Xlib(h) => h.window as u32,
            RawWindowHandle::Xcb(h) => h.window.get(),
            // Wayland: the tablet protocol reads it there (`wayland`)
            _ => return,
        };
        let started = std::thread::Builder::new().name("tablet pen".into()).spawn(move || {
            if let Err(e) = read(id) {
                log::warn!("pen: a tablet's pen isn't read under X11: {e}");
            }
        });
        if let Err(e) = started {
            log::warn!("pen: a tablet's pen isn't read under X11: {e}");
        }
    }

    /// The pens' events on `window`, each kept as what moves the mouse pointer; a pointer that
    /// isn't a pen moving it lets that go. Devices plugged in or out are found again.
    fn read(window: u32) -> Result<(), Box<dyn Error>> {
        let (conn, screen) = x11rb::connect(None)?;
        conn.xinput_xi_query_version(2, 2)?.reply()?;
        let root = conn.setup().roots.get(screen).map(|s| s.root).ok_or("no screen")?;
        let select = |on: u32, mask: XIEventMask| {
            conn.xinput_xi_select_events(
                on,
                &[xinput::EventMask { deviceid: xinput::Device::ALL.into(), mask: vec![mask] }],
            )
        };
        select(window, XIEventMask::MOTION | XIEventMask::BUTTON_PRESS | XIEventMask::BUTTON_RELEASE)?;
        select(root, XIEventMask::HIERARCHY)?;
        conn.flush()?;
        let mut pens = find_pens(&conn)?;
        let mut last: HashMap<u16, PenReading> = HashMap::new();
        loop {
            match conn.wait_for_event()? {
                Event::XinputHierarchy(_) => pens = find_pens(&conn)?,
                Event::XinputMotion(e) | Event::XinputButtonPress(e) | Event::XinputButtonRelease(e)
                    if e.deviceid == e.sourceid =>
                {
                    let Some(axes) = pens.get(&e.deviceid) else {
                        super::set_mouse_pen(None);
                        continue;
                    };
                    let values: Vec<(i32, u32)> = e.axisvalues.iter().map(|v| (v.integral, v.frac)).collect();
                    let was = last.get(&e.deviceid).copied().unwrap_or_default();
                    let now = super::pen_reading(axes, &super::axis_values(&e.valuator_mask, &values), was);
                    last.insert(e.deviceid, now);
                    let pen = MousePen { pressure: now.pressure, eraser: axes.eraser };
                    let tilts = axes.tilt_x.is_some() || axes.tilt_y.is_some();
                    let lean = tilts.then(|| super::lean_of(now.tilt_x, now.tilt_y));
                    super::set_mouse_pen(Some((pen, lean)));
                    // where it put the pointer, as winit has it (fixed point, 16 bits of fraction)
                    let at = |v: xinput::Fp1616| (f64::from(v) / 65536.0) as f32;
                    super::keep_fine_mouse_pen_at((at(e.event_x), at(e.event_y)), pen, None);
                }
                _ => {}
            }
        }
    }

    /// The pointer devices that are pens: those with a pressure axis, by id.
    fn find_pens(conn: &impl Connection) -> Result<HashMap<u16, PenAxes>, Box<dyn Error>> {
        let reply = conn.xinput_xi_query_device(xinput::Device::ALL)?.reply()?;
        let mut names: HashMap<u32, String> = HashMap::new();
        let mut out = HashMap::new();
        for info in reply.infos {
            if info.type_ != xinput::DeviceType::SLAVE_POINTER {
                continue;
            }
            let name = String::from_utf8_lossy(&info.name).into_owned();
            if !super::is_pen_device(&name) {
                continue;
            }
            let mut axes = PenAxes { eraser: name.to_lowercase().contains("eraser"), ..PenAxes::default() };
            for class in &info.classes {
                let DeviceClassData::Valuator(v) = &class.data else { continue };
                if v.label == 0 {
                    continue;
                }
                if let std::collections::hash_map::Entry::Vacant(e) = names.entry(v.label) {
                    e.insert(String::from_utf8_lossy(&conn.get_atom_name(v.label)?.reply()?.name).into_owned());
                }
                let fixed = |f: xinput::Fp3232| f64::from(f.integral) + f64::from(f.frac) / 4_294_967_296.0;
                let axis = Some((v.number, fixed(v.min), fixed(v.max)));
                match names.get(&v.label).map(String::as_str) {
                    Some("Abs Pressure") => axes.pressure = axis,
                    Some("Abs Tilt X") => axes.tilt_x = axis,
                    Some("Abs Tilt Y") => axes.tilt_y = axis,
                    _ => {}
                }
            }
            if let Some((_, _, most)) = axes.pressure {
                let tilt = if axes.tilt_x.is_some() { "with tilt" } else { "no tilt" };
                super::tell_once(format!("{name}, read through X11, pressure to {most}, {tilt}"));
                out.insert(info.deviceid, axes);
            }
        }
        if out.is_empty() {
            super::tell_once(
                "X11 lists no device with a pressure: a pen is the mouse until one is plugged in".to_owned(),
            );
        }
        Ok(out)
    }
}

/// Whether an X11 pointer device with a pressure among its axes is a pen by its `name`: a tablet's
/// mouse (its "cursor") and its buttons (its "pad") are made with one too and never move it, and would
/// paint nothing.
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
fn is_pen_device(name: &str) -> bool {
    let last = name.split_whitespace().next_back().unwrap_or_default().to_lowercase();
    let last = last.split(':').next().unwrap_or_default();
    last != "cursor" && last != "pad"
}

/// The window's own procedure, put in front of winit's: unsafe as the system's calls are.
#[cfg(windows)]
#[allow(unsafe_code)]
mod system {
    use std::sync::atomic::{AtomicIsize, Ordering};

    use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Controls::{
        FEEDBACK_PEN_BARRELVISUALIZATION, FEEDBACK_PEN_DOUBLETAP, FEEDBACK_PEN_PRESSANDHOLD, FEEDBACK_PEN_RIGHTTAP,
        FEEDBACK_PEN_TAP, POINTER_DEVICE_INFO, POINTER_DEVICE_TYPE_EXTERNAL_PEN, POINTER_DEVICE_TYPE_INTEGRATED_PEN,
        POINTER_DEVICE_TYPE_TOUCH, POINTER_DEVICE_TYPE_TOUCH_PAD, RegisterPointerDeviceNotifications,
        SetWindowFeedbackSetting,
    };
    use windows::Win32::UI::Input::Pointer::{
        GetPointerDevice, GetPointerDevices, GetPointerFrameInfo, GetPointerInfo, GetPointerPenInfo, GetPointerType,
        POINTER_INFO, POINTER_PEN_INFO,
    };

    use windows::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, GWLP_WNDPROC, POINTER_INPUT_TYPE, PT_PEN, PT_TOUCH, RemovePropW, SetPropW,
        SetWindowLongPtrW, WM_ACTIVATE, WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_POINTERDEVICECHANGE,
        WM_POINTERDOWN, WM_POINTERUP, WM_POINTERUPDATE, WNDPROC,
    };
    use windows::core::{PCWSTR, w};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// What the pen info gives (`penMask`): its pressure, out of 1024, its turn and its tilts.
    const PEN_MASK_PRESSURE: u32 = 0x1;
    const PEN_MASK_ROTATION: u32 = 0x2;
    const PEN_MASK_TILT_X: u32 = 0x4;
    const PEN_MASK_TILT_Y: u32 = 0x8;
    /// A pointer message's flags (its `wparam`'s high word): the pointer touches the screen.
    const POINTER_FLAG_INCONTACT: usize = 0x4;
    /// A pointer's flags, as a message's and as a frame gives them: the system took it back, and
    /// what it did is to be undone.
    const POINTER_FLAG_CANCELED: u32 = 0x8000;
    /// A mouse message's buttons held (its `wparam`): the left, right and middle, and the two
    /// side ones.
    const MOUSE_BUTTONS: usize = 0x0001 | 0x0002 | 0x0010 | 0x0020 | 0x0040;

    /// The pen's gestures the system makes of a pen held still or tapped, as its tablet service
    /// asks a window for them (the window's property of this name, or its answer to
    /// `WM_TABLET_QUERYSYSTEMGESTURESTATUS`): press and hold for a right click, the ripples shown
    /// for a tap and for the barrel button, and flicks, all off. A pen held still on the canvas
    /// paints there.
    const PEN_SERVICE: PCWSTR = w!("MicrosoftTabletPenServiceProperty");
    const WM_TABLET_QUERYSYSTEMGESTURESTATUS: u32 = 0x02CC;
    const TABLET_DISABLE_PRESSANDHOLD: usize = 0x0000_0001;
    const TABLET_DISABLE_PENTAPFEEDBACK: usize = 0x0000_0008;
    const TABLET_DISABLE_PENBARRELFEEDBACK: usize = 0x0000_0010;
    const TABLET_DISABLE_FLICKS: usize = 0x0001_0000;
    const PEN_GESTURES_OFF: usize = TABLET_DISABLE_PRESSANDHOLD
        | TABLET_DISABLE_PENTAPFEEDBACK
        | TABLET_DISABLE_PENBARRELFEEDBACK
        | TABLET_DISABLE_FLICKS;

    /// winit's procedure for the window, called after ours.
    static WINIT: AtomicIsize = AtomicIsize::new(0);

    pub fn watch(window: &winit::window::Window) {
        let Ok(handle) = window.window_handle() else { return };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
        let hwnd = HWND(handle.hwnd.get() as *mut core::ffi::c_void);
        go_first(hwnd);
        quiet_pen_gestures(hwnd);
        // (told as a tablet is plugged in or out, too)
        // SAFETY: the window is this thread's own; the system lets the asking go with it
        if let Err(e) = unsafe { RegisterPointerDeviceNotifications(hwnd, false) } {
            log::warn!("pen: Windows won't tell of tablets plugged in: {e}");
        }
        list_devices();
    }

    /// Our procedure called for each of `hwnd`'s messages, before the one it has.
    fn go_first(hwnd: HWND) {
        let ours = pointer_messages as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;
        // SAFETY: the window is this thread's own and lives as long as the app; winit's procedure,
        // kept, is called for every message after ours
        let winit = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, ours as usize as isize) };
        WINIT.store(winit, Ordering::Relaxed);
    }

    /// A tablet whose driver has Windows Ink off: its pen read through WinTab, on `window`.
    pub fn start_tablet(window: &winit::window::Window) {
        let Ok(handle) = window.window_handle() else { return };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
        super::wintab::open(HWND(handle.hwnd.get() as *mut core::ffi::c_void));
    }

    /// The system's own handling of a pen held still or tapped on `hwnd` turned off: no ring
    /// growing round a pen held still to make a right click, no ripples for its taps and barrel
    /// button, no flicks. They are for clicking with a pen as with a mouse; on a canvas a pen held
    /// still is painting.
    fn quiet_pen_gestures(hwnd: HWND) {
        let off: i32 = 0;
        for feedback in [
            FEEDBACK_PEN_PRESSANDHOLD,
            FEEDBACK_PEN_TAP,
            FEEDBACK_PEN_DOUBLETAP,
            FEEDBACK_PEN_RIGHTTAP,
            FEEDBACK_PEN_BARRELVISUALIZATION,
        ] {
            // SAFETY: the window is this thread's own; the setting is a BOOL, as large as said (a
            // system without the setting leaves it as it was)
            let _ = unsafe {
                SetWindowFeedbackSetting(hwnd, feedback, 0, size_of::<i32>() as u32, Some((&raw const off).cast()))
            };
        }
        // SAFETY: the window is this thread's own; the property's value is the flags themselves,
        // taken off again as the window goes
        if let Err(e) = unsafe { SetPropW(hwnd, PEN_SERVICE, Some(HANDLE(PEN_GESTURES_OFF as *mut core::ffi::c_void))) }
        {
            log::warn!("pen: the system's press and hold stays on: {e}");
        }
    }

    /// Notes what the other pointers in `id`'s frame are, and any taken back. winit takes a whole
    /// frame from its first message and skips the rest, so a second finger's own messages never
    /// come here: unnoted, a finger with a pressure would be taken for a pen, and draw whatever the
    /// finger settings say.
    fn frame_kinds(id: u32) {
        let mut count = 0;
        // SAFETY: a count to fill, no pointers asked for yet
        if unsafe { GetPointerFrameInfo(id, &mut count, None) }.is_err() || count < 2 {
            return;
        }
        let mut pointers = vec![POINTER_INFO::default(); count as usize];
        // SAFETY: room for the `count` pointers it said there are
        if unsafe { GetPointerFrameInfo(id, &mut count, Some(pointers.as_mut_ptr())) }.is_err() {
            return;
        }
        for pointer in pointers.iter().take(count as usize) {
            if pointer.pointerType == PT_PEN || pointer.pointerType == PT_TOUCH {
                super::pointer_kind(u64::from(pointer.pointerId), pointer.pointerType == PT_PEN);
            }
            if pointer.pointerFlags.0 & POINTER_FLAG_CANCELED != 0 {
                super::taken_back(u64::from(pointer.pointerId));
            }
        }
    }

    /// The words for a device: its name, and what it is.
    fn words(d: &POINTER_DEVICE_INFO) -> String {
        let end = d.productString.iter().position(|c| *c == 0).unwrap_or(d.productString.len());
        let name = String::from_utf16_lossy(d.productString.get(..end).unwrap_or_default());
        let kind = match d.pointerDeviceType {
            t if t == POINTER_DEVICE_TYPE_INTEGRATED_PEN => "a screen's pen",
            t if t == POINTER_DEVICE_TYPE_EXTERNAL_PEN => "a tablet's pen",
            t if t == POINTER_DEVICE_TYPE_TOUCH => "a touch screen",
            t if t == POINTER_DEVICE_TYPE_TOUCH_PAD => "a touch pad",
            _ => "another pointer",
        };
        format!("{name} ({kind})")
    }

    /// The pens and touch screens the system lists, for the log: at the start, and again as one is
    /// plugged in or out.
    fn list_devices() {
        let mut count = 0;
        // SAFETY: a count to fill, no devices asked for yet
        if unsafe { GetPointerDevices(&mut count, None) }.is_err() || count == 0 {
            super::tell_once("Windows lists no pen and no touch screen: a tablet may still move the mouse".to_owned());
            return;
        }
        let mut devices = vec![POINTER_DEVICE_INFO::default(); count as usize];
        // SAFETY: room for as many devices as said
        if unsafe { GetPointerDevices(&mut count, Some(devices.as_mut_ptr())) }.is_err() {
            return;
        }
        for d in devices.iter().take(count as usize) {
            super::tell_once(format!("Windows lists {}", words(d)));
        }
    }

    /// Pen `id` landed: its device and what the system gives of it, in the log the first time.
    fn tell_pen(id: u32) {
        let mut pointer = POINTER_INFO::default();
        // SAFETY: `pointer` is an info to fill for this pointer
        if unsafe { GetPointerInfo(id, &mut pointer) }.is_err() {
            return;
        }
        let mut device = POINTER_DEVICE_INFO::default();
        // SAFETY: `device` is an info to fill for the device the system just named
        if unsafe { GetPointerDevice(pointer.sourceDevice, &mut device) }.is_err() {
            return;
        }
        let mut info = POINTER_PEN_INFO::default();
        // SAFETY: `info` is a pen info to fill for this pointer
        let mask = if unsafe { GetPointerPenInfo(id, &mut info) }.is_ok() { info.penMask } else { 0 };
        let pressure = if mask & PEN_MASK_PRESSURE != 0 { "with pressure" } else { "no pressure" };
        let tilt = if mask & (PEN_MASK_TILT_X | PEN_MASK_TILT_Y) != 0 { "with tilt" } else { "no tilt" };
        super::tell_once(format!("{} read through Windows Ink, {pressure}, {tilt}", words(&device)));
    }

    /// A pen's pointer message: its pressure and tilt kept by pointer, then the message on to
    /// winit (a hovering pen's to the system, as the mouse's). And the session's end, seen to first.
    unsafe extern "system" fn pointer_messages(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        crate::ending::message(msg, wparam.0);
        if msg == WM_POINTERDEVICECHANGE {
            list_devices();
        }
        // the pen's gestures, as the window's property has them (a system that asks)
        if msg == WM_TABLET_QUERYSYSTEMGESTURESTATUS {
            return LRESULT(PEN_GESTURES_OFF as isize);
        }
        if msg == WM_DESTROY {
            // SAFETY: the property this window was given
            let _ = unsafe { RemovePropW(hwnd, PEN_SERVICE) };
        }
        // WinTab's packets: the pen as the mouse, with its pressure (Windows Ink off)
        if super::wintab::message(hwnd, msg, wparam, lparam) {
            return LRESULT(0);
        }
        // the window coming to the front (the low word not WA_INACTIVE) or going back: its WinTab
        // context is seen to once winit and the system have done with it, the keyboard given to it
        if msg == WM_ACTIVATE {
            let result = to_winit(hwnd, msg, wparam, lparam);
            super::wintab::activated(hwnd, wparam.0 & 0xFFFF != 0);
            return result;
        }
        // the mouse's own moving the pointer, or pressing, with no packet from the pen: not the pen
        // (the pointer in the window's pixels, a signed word each in `lparam`)
        if msg == WM_MOUSEMOVE || msg == WM_LBUTTONDOWN {
            super::wintab::mouse_at((i32::from(lparam.0 as u16 as i16), i32::from((lparam.0 >> 16) as u16 as i16)));
        }
        // a tablet's pen moving the mouse (Windows Ink off) pressing, and up again: the mouse with
        // no button held (its keys and buttons in `wparam`)
        match msg {
            WM_LBUTTONDOWN => super::wintab::pressed(),
            WM_MOUSEMOVE | WM_LBUTTONUP if wparam.0 & MOUSE_BUTTONS == 0 => super::wintab::pen_up(hwnd),
            _ => {}
        }
        let mut hovering = false;
        if msg == WM_POINTERDOWN || msg == WM_POINTERUPDATE || msg == WM_POINTERUP {
            // the pointer's id is the low word of `wparam`
            let id = (wparam.0 & 0xFFFF) as u32;
            // a pen or a finger, as the system knows it (a touch screen's fingers may have a pressure)
            let mut kind = POINTER_INPUT_TYPE::default();
            // SAFETY: `kind` is a type to fill for this pointer
            if unsafe { GetPointerType(id, &mut kind) }.is_ok() && (kind == PT_PEN || kind == PT_TOUCH) {
                super::pointer_kind(u64::from(id), kind == PT_PEN);
                // the system gives the pen itself (Windows Ink on): WinTab's packets wait
                if kind == PT_PEN {
                    super::wintab::ink_pen();
                }
            }
            frame_kinds(id);
            if (wparam.0 >> 16) as u32 & POINTER_FLAG_CANCELED != 0 {
                super::taken_back(u64::from(id));
            }
            if msg == WM_POINTERDOWN && kind == PT_PEN {
                tell_pen(id);
            }
            // a pen held above the screen (not touching it)
            let touching = (wparam.0 >> 16) & POINTER_FLAG_INCONTACT != 0;
            hovering = msg == WM_POINTERUPDATE && kind == PT_PEN && !touching;
            let mut info = POINTER_PEN_INFO::default();
            // SAFETY: `info` is a pen info to fill; a pointer that isn't a pen fails and is left
            if unsafe { GetPointerPenInfo(id, &mut info) }.is_ok() {
                let tilted = info.penMask & (PEN_MASK_TILT_X | PEN_MASK_TILT_Y) != 0;
                let lean = tilted.then(|| super::lean_of(info.tiltX as f32, info.tiltY as f32));
                // degrees clockwise
                let roll = (info.penMask & PEN_MASK_ROTATION != 0).then(|| (info.rotation as f32).to_radians());
                super::keep_pose(u64::from(id), lean, roll);
                super::pen_flags(u64::from(id), info.penFlags);
                let pressed = info.penMask & PEN_MASK_PRESSURE != 0;
                super::pen_pressure(u64::from(id), pressed.then(|| info.pressure as f32 / 1024.0));
            }
        }
        // a hovering pen's moves to the system's own handling, which makes them the mouse's, so the
        // brush cursor follows it (winit would take them as touches moving that never began, and
        // the cursor would stay where the mouse last was)
        if hovering {
            // SAFETY: the message as it came, to the system's default procedure
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        to_winit(hwnd, msg, wparam, lparam)
    }

    /// The message on to winit's procedure for the window.
    fn to_winit(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        // SAFETY: the procedure winit set, as SetWindowLongPtrW gave it back, for its own window
        let winit: WNDPROC = unsafe { std::mem::transmute::<isize, WNDPROC>(WINIT.load(Ordering::Relaxed)) };
        unsafe { CallWindowProcW(winit, hwnd, msg, wparam, lparam) }
    }

    #[cfg(test)]
    mod tests {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, HWND_MESSAGE, SendMessageW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ENDSESSION,
            WM_QUERYENDSESSION,
        };

        use super::*;

        /// Windows ending its session, as it tells a window of it (one for messages only: none is seen).
        #[test]
        fn what_isnt_saved_is_kept_by_the_time_the_window_has_answered_that_windows_signs_out() {
            let mut open = crate::ending::tests::Unsaved::new("signs-out");
            // SAFETY: a window of the system's own plain class, this thread's
            let hwnd = unsafe {
                let (class, none) = (w!("STATIC"), WINDOW_STYLE::default());
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    class,
                    None,
                    none,
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    None,
                    None,
                )
            }
            .expect("a window for messages");
            go_first(hwnd);
            // SAFETY: that window, on its own thread
            let send = |msg, ends: usize| unsafe { SendMessageW(hwnd, msg, Some(WPARAM(ends)), None) };
            // called off after all: the app goes on, nothing waited for
            send(WM_ENDSESSION, 0);
            assert_eq!(open.kept(), 0);
            assert_eq!(send(WM_QUERYENDSESSION, 0).0, 1, "it may end");
            send(WM_ENDSESSION, 1);
            assert_eq!(open.kept(), 2);
            // SAFETY: as above
            unsafe { DestroyWindow(hwnd) }.expect("gone");
            assert!(open.comes_back());
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The tests of what moves the mouse pointer, one at a time: it is the app's, not a test's.
    pub(crate) fn mouse_pointer_tests() -> std::sync::MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A Mac tablet's side button its driver gives as the middle button is that button, and no side
    /// button's press as well. Given as the right button, or as no click, it is the barrel as before.
    #[test]
    fn a_mac_side_button_given_as_the_middle_button_is_no_barrel_press() {
        let mut sides = MacSides::default();
        let mut flags = |event, side, pressed: bool| {
            let middle = sides.follow(event);
            mac_side_flags(side, middle, || pressed)
        };
        // as the right button (a tablet point in each of its events), or held with no click: the barrel
        assert_eq!(flags(MacMiddle::Other, true, false), FLAG_BARREL);
        assert_eq!(flags(MacMiddle::Other, false, false), 0);
        // as the middle button: its press, its drags, a tablet point of its own between them and
        // its release are never the barrel
        for event in [MacMiddle::Down, MacMiddle::Held, MacMiddle::Other, MacMiddle::Held, MacMiddle::Up] {
            assert_eq!(flags(event, true, false), 0, "{event:?}");
        }
        // after it, a side button held is the barrel again
        assert_eq!(flags(MacMiddle::Other, true, false), FLAG_BARREL);
        assert_eq!(flags(MacMiddle::Other, false, false), 0);
        // a tablet point that comes just before its middle click: the system already has it down
        assert_eq!(flags(MacMiddle::Other, true, true), 0);
        // the mouse's own middle button (no side button held) is never the barrel either
        assert_eq!(flags(MacMiddle::Down, false, true), 0);
        assert_eq!(flags(MacMiddle::Up, false, false), 0);
        assert_eq!(flags(MacMiddle::Other, true, false), FLAG_BARREL);
    }

    #[test]
    fn a_pointer_taken_back_is_told_once() {
        assert!(!was_taken_back(921));
        taken_back(921);
        taken_back(921);
        assert!(!was_taken_back(922));
        assert!(was_taken_back(921));
        assert!(!was_taken_back(921));
    }

    #[test]
    fn a_pointer_is_a_pen_or_a_finger_as_the_system_said() {
        assert_eq!(is_pen(911), None);
        pointer_kind(911, false);
        pointer_kind(912, true);
        assert_eq!((is_pen(911), is_pen(912)), (Some(false), Some(true)));
    }

    #[test]
    fn a_tablets_axes_give_its_pressure_and_tilts() {
        // axes 2 (pressure 0..65535), 3 and 4 (tilts, degrees) in a mask with gaps
        let values = axis_values(&[0b11100, 0b1], &[(32768, 0), (-30, 0), (15, 1 << 31), (7, 0)]);
        assert_eq!(values, [(2, 32768.0), (3, -30.0), (4, 15.5), (32, 7.0)]);
        let axes = PenAxes {
            pressure: Some((2, 0.0, 65535.0)),
            tilt_x: Some((3, -64.0, 63.0)),
            tilt_y: Some((4, -64.0, 63.0)),
            eraser: false,
        };
        let now = pen_reading(&axes, &values, PenReading::default());
        assert!((now.pressure - 0.5).abs() < 1e-3 && now.tilt_x == -30.0 && now.tilt_y == 15.5, "{now:?}");
        // an event that leaves an axis out keeps it as it was
        let later = pen_reading(&axes, &axis_values(&[0b100], &[(65535, 0)]), now);
        assert_eq!((later.pressure, later.tilt_x, later.tilt_y), (1.0, -30.0, 15.5));
        // tilts in a raw range are spread over ±60 degrees
        let raw = PenAxes { tilt_x: Some((3, 0.0, 1000.0)), ..axes };
        assert_eq!(pen_reading(&raw, &[(3, 1000.0)], now).tilt_x, 60.0);
    }

    #[test]
    fn a_mac_tablets_tilt_becomes_degrees_towards_the_right_and_the_user() {
        assert_eq!(tablet_tilt((0.0, 0.0)), (0.0, 0.0));
        // full tilt right and up the tablet (away from the user); past full is full
        assert_eq!(tablet_tilt((1.0, 1.0)), (60.0, -60.0));
        assert_eq!(tablet_tilt((-0.5, -2.0)), (-30.0, 60.0));
        // tilted towards the user, its top leans down the screen
        let (x, y) = tablet_tilt((0.0, -0.5));
        let (tilt, towards) = lean_of(x, y);
        assert!((tilt - 30f32.to_radians()).abs() < 1e-4 && (towards - std::f32::consts::PI).abs() < 1e-4);
    }

    #[test]
    fn a_tilt_becomes_a_lean_clockwise_from_up() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let (tilt, _) = lean_of(0.0, 0.0);
        assert!(near(tilt, 0.0));
        // leaning right, towards the user, left, away
        for ((x, y), direction) in
            [((30.0, 0.0), 90.0), ((0.0, 30.0), 180.0), ((-30.0, 0.0), 270.0), ((0.0, -30.0), 0.0)]
        {
            let (tilt, towards) = lean_of(x, y);
            assert!(near(tilt, 30f32.to_radians()), "{x} {y}: {tilt}");
            assert!(near(towards, f32::to_radians(direction)), "{x} {y}: {towards}");
        }
        // flat on the screen, still leaning right
        let (tilt, towards) = lean_of(90.0, 0.0);
        assert!((tilt - std::f32::consts::FRAC_PI_2).abs() < 0.01 && near(towards, std::f32::consts::FRAC_PI_2));
    }

    #[test]
    fn a_pen_leaning_across_both_axes_takes_its_true_lean() {
        // 45 degrees from upright towards the bottom right is 35.26 along each axis
        let each = 0.5f32.sqrt().atan().to_degrees();
        let (tilt, towards) = lean_of(each, each);
        assert!((tilt.to_degrees() - 45.0).abs() < 1e-3, "{tilt}");
        assert!((towards.to_degrees() - 135.0).abs() < 1e-3, "{towards}");
    }

    #[test]
    fn a_touchs_pen_says_all_it_says_and_a_finger_nothing() {
        pointer_kind(921, true);
        pen_pressure(921, Some(1.5));
        keep_pose(921, Some((0.5, 1.0)), Some(0.25));
        pen_flags(921, FLAG_BARREL | FLAG_INVERTED);
        let pose = Told::touch(921).pose().expect("a pen");
        assert_eq!((pose.pressure, pose.lean, pose.roll), (Some(1.0), Some((0.5, 1.0)), Some(0.25)));
        assert_eq!((pose.eraser, pose.sides), (true, [true, false]));
        // no pressure as it lands is a pressure all the same; a pen without one says none
        pen_pressure(921, Some(0.0));
        assert_eq!(Told::touch(921).pose().and_then(|p| p.pressure), Some(0.0));
        pen_pressure(921, None);
        keep_pose(921, None, None);
        pen_flags(921, FLAG_SECOND_BARREL);
        let pose = Told::touch(921).pose().expect("a pen");
        assert_eq!(pose, Pose { sides: [false, true], ..Pose::default() });
        // a finger that tells a pressure is a finger; so is one the system says nothing of
        pointer_kind(922, false);
        pen_pressure(922, Some(0.5));
        assert_eq!((Told::touch(922).pose(), Told::touch(923).pose()), (None, None));
    }

    #[test]
    fn the_mouse_pointer_takes_the_pens_reading_made_where_it_is() {
        let _one = mouse_pointer_tests();
        let pen = |pressure| MousePen { pressure, eraser: false };
        let told = |x: f32| Told::mouse((x, 20.0), PointerDid::Move).pose();
        let pressure = |x: f32| told(x).and_then(|p| p.pressure);
        set_mouse_pen(None);
        keep_fine_mouse_pen_at((10.0, 20.0), pen(0.2), None);
        assert_eq!(told(10.0), None, "the mouse moves it");
        // read on ahead of the mouse's moves: each move takes the reading where it is
        for (x, pressure) in [(10.0, 0.2), (11.0, 0.3), (12.5, 0.5), (14.0, 0.7)] {
            set_mouse_pen(Some((pen(pressure), Some((pressure, 1.0)))));
            keep_fine_mouse_pen_at((x, 20.0), pen(pressure), None);
        }
        assert_eq!((pressure(10.0), pressure(12.5)), (Some(0.2), Some(0.5)));
        assert_eq!(told(12.5).and_then(|p| p.lean), Some((0.5, 1.0)), "its lean there too");
        // held still as it presses harder: the latest there; somewhere not yet read: as last read
        keep_fine_mouse_pen_at((10.0, 20.0), pen(0.9), None);
        assert_eq!((pressure(10.0), pressure(30.0)), (Some(0.9), Some(0.7)));
        // where the pen was, finer than the pointer's whole pixels, where its tablet says
        keep_fine_mouse_pen_at((15.0, 20.0), pen(0.7), Some((15.375, 19.75)));
        assert_eq!(told(15.0).and_then(|p| p.fine), Some((15.375, 19.75)));
        assert_eq!(told(12.5).and_then(|p| p.fine), None);
        set_mouse_pen(None);
        assert_eq!((told(12.5), told(15.0)), (None, None), "the mouse moves it");
        // the system's pen messages starting: what WinTab said a moment before is let go
        #[cfg(windows)]
        {
            set_mouse_pen(Some((pen(0.4), None)));
            wintab::ink_pen();
            assert_eq!(mouse_pen(), None);
        }
    }

    #[test]
    fn the_places_a_pen_was_at_between_two_of_the_pointers_moves_come_with_the_second() {
        let _one = mouse_pointer_tests();
        let read = |x: f32, pressure: f32, agrees| {
            set_mouse_pen(Some((MousePen { pressure, eraser: false }, None)));
            pen_was_at(Some((x, 5.0)), agrees);
        };
        let told = |x: f32, did| {
            let told = Told::mouse((x, 5.0), did);
            told.earlier().iter().filter_map(|p| Some((p.fine?.0, p.pressure?))).collect::<Vec<_>>()
        };
        set_mouse_pen(None);
        BETWEEN.lock().unwrap().agreed = 0;
        // four packets a frame, the pointer told once: where the driver's places aren't the pointer's, nothing
        (1..=4).for_each(|k| read(k as f32 * 10.0, 0.5, false));
        assert_eq!(told(40.0, PointerDid::Move), []);
        // over the tablet, not pressing: nothing either, and its places are known for the pointer's
        (1..=8).for_each(|_| read(50.0, 0.0, true));
        assert_eq!(told(50.0, PointerDid::Move), []);
        // pressed and moved on within a frame: the press leaves its stroke's places for the move after it
        read(52.0, 0.0, false);
        (6..=9).for_each(|k| read(k as f32 * 10.0, k as f32 / 10.0, k == 9));
        assert_eq!(told(60.0, PointerDid::Press), []);
        assert_eq!(told(90.0, PointerDid::Move), [(70.0, 0.7), (80.0, 0.8)]);
        // the pointer ahead of its packet: that packet, read after it, isn't told again
        read(100.0, 0.5, false);
        assert_eq!(told(110.0, PointerDid::Move), [(100.0, 0.5)]);
        (11..=13).for_each(|k| read(k as f32 * 10.0, 0.5, k == 13));
        assert_eq!(told(130.0, PointerDid::Move), [(120.0, 0.5)]);
        // lifted and pressed again within a frame: each stroke has its own
        for (x, pressure) in [(140.0, 0.4), (150.0, 0.2), (151.0, 0.0), (200.0, 0.3), (210.0, 0.3), (220.0, 0.3)] {
            read(x, pressure, false);
        }
        assert_eq!(told(151.0, PointerDid::Lift), [(140.0, 0.4)]);
        assert_eq!(told(200.0, PointerDid::Press), []);
        assert_eq!(told(220.0, PointerDid::Move), [(210.0, 0.3)]);
        // the mouse moves it: the pen's places are past
        read(230.0, 0.5, true);
        set_mouse_pen(None);
        assert_eq!(told(240.0, PointerDid::Move), []);
    }

    #[test]
    fn a_reading_that_comes_after_its_event_is_taken_and_one_in_time_stays() {
        let _one = mouse_pointer_tests();
        let read = |x: f32, pressure| {
            let pen = MousePen { pressure, eraser: false };
            set_mouse_pen(Some((pen, None)));
            keep_fine_mouse_pen_at((x, 5.0), pen, None);
        };
        set_mouse_pen(None);
        // the press comes before anything was read of the pen that made it
        let press = Told::mouse((40.0, 5.0), PointerDid::Move);
        assert_eq!(press.pose(), None);
        read(40.0, 0.25);
        assert_eq!(press.pose().and_then(|p| p.pressure), Some(0.25));
        // read in time: what the pen does there afterwards is another event's
        let in_time = Told::mouse((40.0, 5.0), PointerDid::Move);
        read(40.0, 0.75);
        assert_eq!(in_time.pose().and_then(|p| p.pressure), Some(0.25));
        // a move whose reading never comes keeps what the pen last said as it came
        let unread = Told::mouse((41.5, 5.0), PointerDid::Move);
        read(43.0, 0.5);
        assert_eq!(unread.pose().and_then(|p| p.pressure), Some(0.75));
        set_mouse_pen(None);
    }

    #[test]
    fn a_pens_frames_come_as_a_pens_touches_each_with_its_own_pose() {
        use tools::ToolFrame;
        use winit::event::{TouchPhase as T, WindowEvent as W};
        let id = tools::FIRST_ID + 77;
        let frame = |lean, flags, clicked, events| ToolFrame {
            id,
            lean: Some((lean, 0.0)),
            roll: None,
            flags,
            clicked,
            events,
        };
        let (x, y) = (100.0, 50.0);
        let frames = vec![
            frame(0.1, 0, 0, vec![PenEvent::Hover { id, x, y }]),
            // a side button pressed and let go in the frame the tip lands in
            frame(0.2, 0, FLAG_BARREL, vec![PenEvent::Down { id, x, y, pressure: 0.0 }]),
            frame(0.3, FLAG_ERASER, 0, vec![PenEvent::Move { id, x, y, pressure: 0.5 }]),
            frame(0.4, 0, 0, vec![PenEvent::Up { id, x, y, pressure: 0.0 }, PenEvent::Gone]),
        ];
        let mut seen = Vec::new();
        // drawn at 150 %: the protocol's logical pixels are the window's own there
        hand_on(frames, 1.5, |event| match event {
            W::CursorMoved { position, .. } => seen.push(("hover", position.x, position.y, 0.0, Pose::default())),
            W::Touch(t) => {
                let phase = match t.phase {
                    T::Started => "down",
                    T::Moved => "move",
                    T::Ended => "up",
                    T::Cancelled => "cancel",
                };
                let force = t.force.map_or(-1.0, |f| f.normalized());
                let pose = Told::touch(t.id).pose().expect("a pen's touch");
                seen.push((phase, t.location.x, t.location.y, force, pose));
            }
            W::CursorLeft { .. } => seen.push(("gone", 0.0, 0.0, 0.0, Pose::default())),
            other => panic!("{other:?}"),
        });
        let kinds: Vec<_> = seen.iter().map(|s| (s.0, s.3)).collect();
        assert_eq!(kinds, [("hover", 0.0), ("down", 0.0), ("move", 0.5), ("up", 0.0), ("gone", 0.0)]);
        assert!(seen[..4].iter().all(|s| (s.1, s.2) == (150.0, 75.0)), "{seen:?}");
        let leans: Vec<_> = seen[1..4].iter().filter_map(|s| s.4.lean.map(|l| l.0)).collect();
        assert_eq!(leans, [0.2, 0.3, 0.4]);
        assert_eq!((seen[1].4.sides, seen[2].4.sides), ([true, false], [false, false]));
        assert_eq!((seen[1].4.eraser, seen[2].4.eraser), (false, true));
    }

    #[test]
    fn a_tablets_mouse_and_buttons_under_x11_are_no_pens() {
        for pen in [
            "Wacom Intuos Pro M Pen stylus",
            "Wacom Intuos Pro M Pen eraser",
            "xwayland-tablet stylus:12",
            "Deco Pad Pen",
        ] {
            assert!(is_pen_device(pen), "{pen}");
        }
        for not in ["Wacom Intuos Pro M Pen cursor", "xwayland-tablet cursor:12", "Wacom Intuos Pro M Pad pad"] {
            assert!(!is_pen_device(not), "{not}");
        }
    }

    #[test]
    fn a_driver_that_took_the_app_down_is_left_out_until_the_record_goes() {
        let folder = std::env::temp_dir().join(format!("csp-wintab-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        assert!(wintab_trying(&folder), "never started");
        // the app went down in it: the next start leaves it out
        assert!(!wintab_trying(&folder));
        wintab_made(&folder);
        assert!(wintab_trying(&folder), "made");
        // another version tries it again
        std::fs::write(folder.join(WINTAB_RECORD), "trying 0.0.0").expect("written");
        assert!(wintab_trying(&folder));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_first_strokes_of_each_way_are_told_with_their_pressure() {
        let mut strokes = Strokes::default();
        let mut stroke = |way, poses: &[Option<Pose>]| {
            strokes.begin(5, way);
            poses.iter().for_each(|p| strokes.sample(5, p.as_ref()));
            strokes.end(5)
        };
        let pen = |pressure, lean| Some(Pose { pressure: Some(pressure), lean, ..Pose::default() });
        let told = stroke("a pen", &[pen(0.5, None), pen(0.125, Some((0.1, 0.0))), pen(0.75, None)]);
        assert_eq!(told.as_deref(), Some("stroke 1 by a pen: pressure 0.12 to 0.75, with tilt, 3 samples"));
        // the mouse has none; it is counted apart
        let mouse = stroke("the mouse", &[None, None]);
        assert_eq!(mouse.as_deref(), Some("stroke 1 by the mouse: no pressure told, no tilt told, 2 samples"));
        // three of each, then no more
        assert!(stroke("a pen", &[]).is_some_and(|l| l.starts_with("stroke 2 ")));
        assert!(stroke("a pen", &[]).is_some());
        assert_eq!(stroke("a pen", &[pen(0.5, None)]), None);
        assert!(stroke("the mouse", &[None]).is_some());
    }
}
