//! A line laid point by point (a curve balloon's, a bent tail's, speed and curved focus lines'): each press
//! puts a point that goes with the pointer until it lifts, the first press's drag a second one; the line shows
//! through the points as they stand, open, with a circle at each and a square at a corner. A press on the last
//! point turns it into a corner or back, its double press ends the line, and the last point can be taken back.

use craftstudiopaint_engine::comic::{self, BalloonShape, CurvePoint};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::vector::CurveKind;

/// A point laid: its place, a cubic's handle toward the next one (its own place: none) and whether it is a
/// corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LaidPoint {
    pub at: Vec2,
    pub handle: Vec2,
    pub corner: bool,
}

impl LaidPoint {
    fn new(at: Vec2) -> LaidPoint {
        LaidPoint { at, handle: at, corner: false }
    }
}

/// What the press under way moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Held {
    /// None is, or it moves nothing.
    Nothing,
    /// The first press, made at this screen point: moved on from there, a second point goes with it.
    First(Vec2),
    /// The last point.
    Point,
    /// The last point's handle, once moved on from this screen point.
    Handle(Vec2),
}

/// How a press (screen pixels) falls on the line, by the reaches of the pointer that made it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Reach {
    pub first: f32,
    pub last: f32,
    /// The press is a double press's second.
    pub twice: bool,
}

/// What a press did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pressed {
    /// The line goes on.
    On,
    /// It is done.
    Done,
}

/// The line being laid.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LaidLine {
    pub(super) kind: CurveKind,
    /// It ends as a closed shape: a press on its first point ends it too.
    pub(super) closes: bool,
    pub(super) points: Vec<LaidPoint>,
    pub(super) held: Held,
    /// The press before turned the last point into a corner, or back: a double press's first doesn't.
    turned: bool,
}

impl LaidLine {
    /// A line of kind `kind` begun at `p` by a press at screen point `at`.
    pub fn new(kind: CurveKind, closes: bool, p: Vec2, at: Vec2) -> LaidLine {
        let held = if kind == CurveKind::Cubic { Held::Handle(at) } else { Held::First(at) };
        LaidLine { kind, closes, points: vec![LaidPoint::new(p)], held, turned: false }
    }

    /// Whether it can end as it stands.
    pub fn enough(&self) -> bool {
        self.points.len() >= if self.closes && self.kind != CurveKind::Cubic { 3 } else { 2 }
    }

    /// The next press at `p` (screen point `at`; `screen` takes the canvas there).
    pub(super) fn press(&mut self, p: Vec2, at: Vec2, reach: Reach, screen: impl Fn(Vec2) -> Vec2) -> Pressed {
        let far = |q: Option<&LaidPoint>| q.map_or(f32::INFINITY, |q| screen(q.at).distance(at));
        let turned = std::mem::take(&mut self.turned);
        self.held = Held::Nothing;
        if far(self.points.last()) <= reach.last {
            // (speed lines and the like end on a second press however long after: measured)
            if reach.twice || !self.closes {
                if let Some(q) = self.points.last_mut().filter(|_| turned) {
                    q.corner = !q.corner;
                }
                return Pressed::Done;
            }
            match self.kind {
                CurveKind::Spline => {
                    if let Some(q) = self.points.last_mut() {
                        q.corner = !q.corner;
                        self.turned = true;
                    }
                }
                // (the public guide: a tap on a polyline's last point takes it away)
                CurveKind::Polyline if self.points.len() > 1 => {
                    self.points.pop();
                }
                _ => {}
            }
            return Pressed::On;
        }
        if self.closes && self.enough() && far(self.points.first()) <= reach.first {
            return Pressed::Done;
        }
        self.points.push(LaidPoint::new(p));
        self.held = if self.kind == CurveKind::Cubic { Held::Handle(at) } else { Held::Point };
        Pressed::On
    }

    /// The pointer goes on to `p` (screen point `at`); one within `slack` of where it came down hasn't moved.
    pub fn follow(&mut self, p: Vec2, at: Vec2, slack: f32) {
        match self.held {
            Held::Nothing => {}
            Held::First(from) if from.distance(at) > slack => {
                self.points.push(LaidPoint::new(p));
                self.held = Held::Point;
            }
            Held::Handle(from) if from.distance(at) > slack => {
                if let Some(q) = self.points.last_mut() {
                    q.handle = p;
                }
            }
            Held::First(_) | Held::Handle(_) => {}
            Held::Point => {
                if let Some(q) = self.points.last_mut() {
                    *q = LaidPoint::new(p);
                }
            }
        }
    }

    /// The pointer lifts: what it moved stays where it is.
    pub fn lift(&mut self) {
        self.held = Held::Nothing;
    }

    /// The last point is taken back; false when none is left.
    pub fn back(&mut self) -> bool {
        self.points.pop();
        self.held = Held::Nothing;
        self.turned = false;
        !self.points.is_empty()
    }

    /// The press under way is called off: what it laid goes again; false when nothing is left.
    pub fn press_off(&mut self) -> bool {
        match self.held {
            Held::Nothing => !self.points.is_empty(),
            _ => self.back(),
        }
    }

    pub fn places(&self) -> Vec<Vec2> {
        self.points.iter().map(|p| p.at).collect()
    }

    /// The points with the handles of the pieces after them: a quadratic's are the middles between the
    /// points laid, which are its handles (its first point and its last their own).
    fn curve(points: &[LaidPoint], kind: CurveKind, closed: bool) -> Vec<CurvePoint> {
        match kind {
            CurveKind::Quadratic => {
                let mut on: Vec<Vec2> = points.iter().map(|p| p.at).collect();
                if closed {
                    on.extend(on.first().copied());
                }
                if on.len() < 3 {
                    return on.into_iter().map(|p| CurvePoint::new(p, false)).collect();
                }
                let mut out = Vec::new();
                let mut start = on.first().copied().unwrap_or(Vec2::ZERO);
                for (i, w) in on.windows(2).enumerate().skip(1) {
                    let [c, next] = w else { continue };
                    out.push(CurvePoint { at: start, handles: [Some(*c), None], corner: false });
                    start = if i + 2 == on.len() { *next } else { (*c + *next) * 0.5 };
                }
                if !closed {
                    out.push(CurvePoint::new(start, false));
                }
                out
            }
            CurveKind::Cubic => points
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let next = points.get(i + 1).or(points.first().filter(|_| closed));
                    let into = next.map(|n| n.at * 2.0 - n.handle);
                    CurvePoint { at: p.at, handles: [Some(p.handle), into], corner: p.corner }
                })
                .collect(),
            _ => points.iter().map(|p| CurvePoint::new(p.at, p.corner)).collect(),
        }
    }

    /// The line as it shows, open, and on to `ahead` (where the pointer is over the canvas) when no press is
    /// under way.
    pub fn path(&self, ahead: Option<Vec2>) -> Vec<Vec2> {
        let mut points = self.points.clone();
        points.extend(ahead.filter(|_| self.held == Held::Nothing).map(LaidPoint::new));
        comic::curve_line(self.kind, &LaidLine::curve(&points, self.kind, false), false)
    }

    /// The handles to show, each with its point: a cubic's, either side of it.
    pub fn handles(&self) -> Vec<(Vec2, Vec2)> {
        let own = self.points.iter().filter(|p| p.handle != p.at);
        own.flat_map(|p| [(p.at, p.handle), (p.at, p.at * 2.0 - p.handle)]).collect()
    }

    /// The balloon it closes to.
    pub fn balloon(&self) -> BalloonShape {
        match self.kind {
            CurveKind::Polyline | CurveKind::Plain => BalloonShape::Path(self.places()),
            CurveKind::Spline if self.points.iter().all(|p| !p.corner) => BalloonShape::Curve(self.places()),
            kind => BalloonShape::Curved { kind, points: LaidLine::curve(&self.points, kind, true) },
        }
    }
}
