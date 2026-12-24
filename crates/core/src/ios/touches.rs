//! The touches as the system gives them, on their way to the session.
//!
//! A Pencil's force reaches the iPad later than its place does: a sample comes with an estimate, and
//! its true force follows a moment after. Once a stroke is under way the estimate is the force told
//! last, a sample or two old, and is drawn with. At a stroke's start there is none yet and the
//! estimate is a guess, which would begin every light stroke with a blot: so a Pencil's first samples
//! wait here for the first true force, or [`LONGEST`] at most.

use std::sync::Arc;

use parking_lot::Mutex;

use super::{pressure, tilt};
use crate::{Phase, PointerEvent, PointerKind, PointerReport, Session};

/// How long a Pencil's first samples wait for its true force, seconds.
const LONGEST: f64 = 0.05;

/// One touch at one moment, as the system tells it: places in points of the canvas's view, angles in
/// radians, times in seconds on the system's own clock.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct SystemTouch {
    /// The app's number for the touch while it is down.
    pub id: u64,
    pub phase: Phase,
    pub kind: PointerKind,
    pub x: f64,
    pub y: f64,
    /// Its force, 1 an ordinary press, and the most the device can tell of it (0: it tells none).
    pub force: f64,
    pub most_force: f64,
    /// A Pencil's: how far it is off the glass (a quarter turn: upright), which way its top leans
    /// (from the view's right, clockwise) and its barrel's turn (0 where the Pencil has none).
    pub altitude: f64,
    pub azimuth: f64,
    pub roll: f64,
    /// Half as wide as the touch is, points.
    pub radius: f64,
    pub time: f64,
    /// The number of the update that is to bring this sample's true force (none: it is known).
    pub expects: Option<i64>,
}

/// The true force of a sample given as an estimate.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct KnownForce {
    /// The number the sample expected it under ([`SystemTouch::expects`]).
    pub update: i64,
    pub force: f64,
    pub most_force: f64,
}

/// What a report of touches leaves the app to do.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct TouchesTold {
    /// What the core said to it; none when nothing went on to the core yet.
    pub report: Option<PointerReport>,
    /// All that went on were moves of touches already down.
    pub moving: bool,
    /// Seconds until [`SystemTouches::waited`] is to be called; negative: not at all.
    pub again: f64,
}

/// A Pencil whose stroke hasn't begun: its samples, waiting for the first true force.
#[derive(Debug)]
struct Waiting {
    id: u64,
    /// When the first of them came.
    since: f64,
    samples: Vec<SystemTouch>,
}

/// The touches of one canvas view, handed on to its session.
#[derive(uniffi::Object)]
pub struct SystemTouches {
    session: Arc<Session>,
    held: Mutex<Held>,
}

struct Held {
    /// Pixels to a point.
    scale: f64,
    waiting: Vec<Waiting>,
    /// The tool the Pencil's double tap took the eraser in place of.
    before_eraser: Option<String>,
}

/// The tool a Pencil's double tap takes in hand, and the one it goes back to when the eraser was
/// chosen otherwise.
const ERASER: &str = "Eraser";
const PEN: &str = "Pen";

impl Held {
    /// Takes `touches` in at `now`: those that go on to the session, in order.
    fn take(&mut self, touches: &[SystemTouch], now: f64) -> Vec<SystemTouch> {
        let mut on = Vec::new();
        for t in touches {
            let at = self.waiting.iter().position(|w| w.id == t.id);
            match (at, t.phase) {
                // the system took it back before its stroke began: there is nothing to take back
                (Some(at), Phase::Cancel) => {
                    self.waiting.swap_remove(at);
                }
                (Some(at), _) => {
                    if let Some(w) = self.waiting.get_mut(at) {
                        w.samples.push(*t);
                    }
                    // the system knows this one's force already (a lift's says nothing: it is none)
                    if t.expects.is_none() && t.phase == Phase::Move {
                        self.goes_on(at, t.force, t.most_force, &mut on);
                    }
                }
                (None, Phase::Down) if t.kind == PointerKind::Pen && t.expects.is_some() => {
                    self.waiting.push(Waiting { id: t.id, since: now, samples: vec![*t] });
                }
                (None, _) => on.push(*t),
            }
        }
        on
    }

    /// The Pencil waiting at `at` goes on, its first true force told: that stands for the samples
    /// before it, and for those after it as the system's own estimates do from then on.
    fn goes_on(&mut self, at: usize, force: f64, most_force: f64, on: &mut Vec<SystemTouch>) {
        if force > 0.0 && at < self.waiting.len() {
            let w = self.waiting.swap_remove(at);
            on.extend(w.samples.iter().map(|s| SystemTouch { force, most_force, ..*s }));
        }
    }

    /// True forces came: a Pencil waiting for one of them goes on.
    fn known(&mut self, forces: &[KnownForce]) -> Vec<SystemTouch> {
        let mut on = Vec::new();
        for f in forces {
            let waits = |w: &Waiting| w.samples.iter().any(|s| s.expects == Some(f.update));
            if let Some(at) = self.waiting.iter().position(waits) {
                self.goes_on(at, f.force, f.most_force, &mut on);
            }
        }
        on
    }

    /// The Pencils that waited their longest at `now` go on with what was estimated.
    fn overdue(&mut self, now: f64) -> Vec<SystemTouch> {
        let mut on = Vec::new();
        self.waiting.retain_mut(|w| {
            let waits = now - w.since < LONGEST;
            if !waits {
                on.append(&mut w.samples);
            }
            waits
        });
        on
    }

    /// Seconds until the first of them has waited its longest; negative: none waits.
    fn again(&self, now: f64) -> f64 {
        let due = self.waiting.iter().map(|w| (w.since + LONGEST - now).max(0.001));
        due.reduce(f64::min).unwrap_or(-1.0)
    }
}

/// `t` as the core takes it, `scale` pixels to a point, `ago` seconds before the session's `now`.
fn event(t: &SystemTouch, scale: f64, now: f64, ago: f64) -> PointerEvent {
    let ago = if ago.is_finite() { ago.clamp(0.0, 1.0) } else { 0.0 };
    let pen = t.kind == PointerKind::Pen;
    let event = PointerEvent::new(
        t.id,
        t.phase,
        t.kind,
        (t.x * scale) as f32,
        (t.y * scale) as f32,
        // (a finger's and a mouse's press is a whole one)
        if pen { pressure(t.force, t.most_force) } else { 1.0 },
        (t.radius * scale) as f32,
        now - ago,
    );
    if !pen {
        return event;
    }
    // the core's screen angles are the system's: from the right, clockwise
    let twist = if t.roll.is_finite() { t.roll as f32 } else { 0.0 };
    PointerEvent { tilt: tilt(t.altitude), azimuth: t.azimuth as f32, twist, ..event }
}

impl SystemTouches {
    /// Hands `on` to the session.
    fn hand(&self, on: Vec<SystemTouch>, now: f64) -> TouchesTold {
        let (scale, again) = {
            let held = self.held.lock();
            (held.scale, held.again(now))
        };
        if on.is_empty() {
            return TouchesTold { report: None, moving: true, again };
        }
        let moving = on.iter().all(|t| t.phase == Phase::Move);
        let at = self.session.now();
        let report = self.session.report(on.iter().map(|t| event(t, scale, at, now - t.time)), at);
        TouchesTold { report: Some(report), moving, again }
    }
}

#[uniffi::export]
impl SystemTouches {
    #[uniffi::constructor]
    pub fn new(session: Arc<Session>) -> Arc<SystemTouches> {
        Arc::new(SystemTouches {
            session,
            held: Mutex::new(Held { scale: 1.0, waiting: Vec::new(), before_eraser: None }),
        })
    }

    /// The screen's pixels to a point.
    pub fn set_scale(&self, scale: f64) {
        if scale.is_finite() && scale > 0.0 {
            self.held.lock().scale = scale;
        }
    }

    /// Touches came, in order (those the system gathered since the last report first), at `now` on
    /// the clock they are timed by.
    pub fn touched(&self, touches: Vec<SystemTouch>, now: f64) -> TouchesTold {
        let on = self.held.lock().take(&touches, now);
        self.hand(on, now)
    }

    /// True forces came for samples given as estimates.
    pub fn known(&self, forces: Vec<KnownForce>, now: f64) -> TouchesTold {
        let on = self.held.lock().known(&forces);
        self.hand(on, now)
    }

    /// The time asked for passed: what waited too long goes on as it was estimated.
    pub fn waited(&self, now: f64) -> TouchesTold {
        let on = self.held.lock().overdue(now);
        self.hand(on, now)
    }

    /// The Pencil was tapped twice: the eraser is taken in hand, or given back for the tool before it.
    pub fn tapped_twice(&self) {
        let tool = self.session.tool_state().tool;
        let next = {
            let mut held = self.held.lock();
            if tool == ERASER {
                held.before_eraser.take().unwrap_or_else(|| PEN.to_owned())
            } else {
                held.before_eraser = Some(tool);
                ERASER.to_owned()
            }
        };
        self.session.with_editor(|e| e.select_tool_named(&next));
    }

    /// The canvas goes away: what waits is let go of.
    pub fn forget(&self) {
        self.held.lock().waiting.clear();
    }
}
