//! Lines as documents keep them: their control points (each with its place, its handles toward
//! the next point, whether it is a corner, the pen's pressure and the line's width there) joined
//! by the line's kind of curve, laid out as the dense paths our lines are drawn along.
//!
//! The kinds: straight pieces (and lines of no kind) run straight from point to point; a
//! quadratic piece bends toward its one handle, a cubic piece toward its two; a spline runs
//! through every point, each piece shaped by the three points either side of it.
//!
//! Our own lines go the other way as their control points ([`VectorStroke::kept_points`]): a
//! Bézier piece's handles laid so its curve runs nearest the line's samples between its two
//! points.

use super::{CurveKind, VectorStroke, closed_path, corner_spike, lengths};
use crate::dynamics::{Input, speed_of_velocity, velocity_input};
use crate::geom::Vec2;
use crate::stroke::PathPoint;

/// A control point of a kept line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeptPoint {
    pub at: Vec2,
    /// Its handles toward the next point: a quadratic piece's one, a cubic piece's two (none:
    /// the piece runs straight).
    pub handles: [Option<Vec2>; 2],
    /// A corner: a spline's pieces either side of it don't look past it.
    pub corner: bool,
    /// The pen's pressure here, 0..1.
    pub pressure: f32,
    /// How upright the pen stood here, 0..1 (1 upright), and the stroke's velocity input here, 0..1
    /// (as the dynamics read them).
    pub tilt: f32,
    pub velocity: f32,
    /// The line's width here, a share of its size.
    pub width: f32,
    /// How opaque the line is here, a share of its opacity (the control point tool's fades).
    pub opacity: f32,
    /// A corner's spike (see [`super::corner_spike`]): its way out and its length.
    pub spike: Option<(Vec2, f32)>,
    /// The share of the line's starting and ending here, 0..1 (1: none; see [`super::inout`]).
    pub in_out: f32,
    /// Put in to hold a starting's or an ending's shares (see [`super::kept_with_shares`]).
    pub added: bool,
}

impl KeptPoint {
    /// A point of a plain line's shape: its place, its handles and whether it is a corner.
    pub fn plain(at: Vec2, handles: [Option<Vec2>; 2], corner: bool) -> KeptPoint {
        KeptPoint {
            at,
            handles,
            corner,
            pressure: 1.0,
            tilt: 1.0,
            velocity: 0.0,
            width: 1.0,
            opacity: 1.0,
            spike: None,
            in_out: 1.0,
            added: false,
        }
    }
}

/// How far apart (canvas pixels) a kept line's samples lie at most along its pieces.
pub const KEPT_SAMPLE: f32 = 1.0;

/// A spline's neighbour lies at most this many times the piece's length from the point it
/// neighbours, but never nearer than [`SPLINE_REACH_LEAST`] pixels: one farther is taken in
/// along its way.
const SPLINE_REACH: f32 = 2.5;
const SPLINE_REACH_LEAST: f32 = 10.0;

/// `q` (a neighbour of `c`, whose piece is `len` long) taken in to at most
/// max([`SPLINE_REACH`] × `len`, [`SPLINE_REACH_LEAST`]) from `c`.
fn reined(q: Vec2, c: Vec2, len: f32) -> Vec2 {
    let d = q.distance(c);
    let reach = (SPLINE_REACH * len).max(SPLINE_REACH_LEAST);
    if d <= reach || d < 1e-9 { q } else { c + (q - c) * (reach / d) }
}

/// The six points a spline's piece from `points[i]` to the next is worked out from: the two
/// before it, its own two ends, the two after it. A corner (or the open line's end) stands in
/// for every point past it; neighbours too far off are taken in ([`reined`]).
pub(super) fn spline_six(points: &[KeptPoint], i: usize, closed: bool) -> [Vec2; 6] {
    let n = points.len();
    let at = |k: isize| -> Option<&KeptPoint> {
        let k = if closed { k.rem_euclid(n as isize) } else { k };
        usize::try_from(k).ok().and_then(|k| points.get(k))
    };
    let i = i as isize;
    let (Some(p0), Some(p1)) = (at(i), at(i + 1)) else { return [Vec2::new(0.0, 0.0); 6] };
    let (c, d) = (p0.at, p1.at);
    let len = c.distance(d);
    // before: the point before (unless this one is a corner), then the one before that
    let (b, a) = match at(i - 1).filter(|_| !p0.corner) {
        None => (c, c),
        Some(prev) => {
            let b = reined(prev.at, c, len);
            let a = match at(i - 2).filter(|_| !prev.corner) {
                None => b,
                Some(pp) => reined(pp.at, b, b.distance(c)),
            };
            (b, a)
        }
    };
    // after: the point after the piece (unless its end is a corner), then the one after that
    let (e, f) = match at(i + 2).filter(|_| !p1.corner) {
        None => (d, d),
        Some(next) => {
            let e = reined(next.at, d, len);
            let f = match at(i + 3).filter(|_| !next.corner) {
                None => e,
                Some(nn) => reined(nn.at, e, e.distance(d)),
            };
            (e, f)
        }
    };
    [a, b, c, d, e, f]
}

/// The weights (out of 99) the six points of [`spline_six`] take at `t` (0..1) along the piece:
/// a quadratic in each half, the piece's own ends at 0 and 1 whole.
fn spline_weights(t: f32) -> [f32; 6] {
    let t2 = t * t;
    if t < 0.5 {
        [
            -14.0 * t2 + 10.0 * t,
            96.0 * t2 - 68.0 * t,
            -164.0 * t2 + 99.0,
            96.0 * t2 + 68.0 * t,
            -16.0 * t2 - 12.0 * t,
            2.0 * t2 + 2.0 * t,
        ]
    } else {
        [
            2.0 * t2 - 6.0 * t + 4.0,
            -16.0 * t2 + 44.0 * t - 28.0,
            96.0 * t2 - 260.0 * t + 164.0,
            -164.0 * t2 + 328.0 * t - 65.0,
            96.0 * t2 - 124.0 * t + 28.0,
            -14.0 * t2 + 18.0 * t - 4.0,
        ]
    }
}

/// The place `t` (0..1) along the piece from `p0` to `p1` on a line of kind `kind` (`six`: a
/// spline's [`spline_six`]).
pub(super) fn piece_at(kind: CurveKind, p0: &KeptPoint, p1: &KeptPoint, six: &[Vec2; 6], t: f32) -> Vec2 {
    let u = 1.0 - t;
    match (kind, p0.handles) {
        (CurveKind::Quadratic, [Some(h), _]) => p0.at * (u * u) + h * (2.0 * t * u) + p1.at * (t * t),
        (CurveKind::Cubic, [Some(h1), Some(h2)]) => {
            p0.at * (u * u * u) + h1 * (3.0 * t * u * u) + h2 * (3.0 * t * t * u) + p1.at * (t * t * t)
        }
        (CurveKind::Spline, _) => {
            let mut s = Vec2::new(0.0, 0.0);
            for (p, k) in six.iter().zip(spline_weights(t)) {
                s = s + *p * k;
            }
            s * (1.0 / 99.0)
        }
        _ => p0.at * u + p1.at * t,
    }
}

/// The path a line of kind `kind` through `points` runs (closed: on round to its first point,
/// which ends it again), its samples no more than [`KEPT_SAMPLE`] apart, with the pen's pressure
/// and tilt, the velocity, the width and the opacity going straight from point to point by the
/// curve's own parameter (as the line drawer lays them: each dab, placed by its length along the
/// piece, takes the numbers at the parameter found there, not at its share of the length); and
/// where in it each point lies.
pub fn kept_path(kind: CurveKind, points: &[KeptPoint], closed: bool) -> (Vec<PathPoint>, Vec<usize>) {
    let n = points.len();
    let sample = |p: Vec2, k: &KeptPoint, o: &KeptPoint, t: f32, i: usize| PathPoint {
        x: p.x,
        y: p.y,
        pressure: k.pressure + (o.pressure - k.pressure) * t,
        tilt: k.tilt + (o.tilt - k.tilt) * t,
        azimuth: 0.0,
        twist: 0.0,
        time: (i as f64 + f64::from(t)) * 0.01,
        speed: speed_of_velocity(k.velocity + (o.velocity - k.velocity) * t),
        scale: k.width + (o.width - k.width) * t,
        opacity: k.opacity + (o.opacity - k.opacity) * t,
    };
    let (mut path, mut pins) = (Vec::new(), Vec::new());
    let Some(first) = points.first() else { return (path, pins) };
    path.push(sample(first.at, first, first, 0.0, 0));
    pins.push(0);
    let pieces = if closed && n > 2 { n } else { n.saturating_sub(1) };
    for i in 0..pieces {
        let (Some(k), Some(o)) = (points.get(i), points.get((i + 1) % n)) else { break };
        let six = if kind == CurveKind::Spline { spline_six(points, i, closed) } else { [Vec2::new(0.0, 0.0); 6] };
        // the piece's length, near enough, sets how many samples it takes
        let mut len = 0.0f32;
        let mut prev = k.at;
        for s in 1..=16 {
            let q = piece_at(kind, k, o, &six, s as f32 / 16.0);
            len += prev.distance(q);
            prev = q;
        }
        let steps = (len / KEPT_SAMPLE).ceil().max(1.0) as usize;
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let at = if s == steps { o.at } else { piece_at(kind, k, o, &six, t) };
            path.push(sample(at, k, o, t, i));
        }
        if i + 1 < n {
            pins.push(path.len() - 1);
        }
    }
    (path, pins)
}

/// The shape alone of a line of kind `kind` through `points` ([`kept_path`]), in pieces at most `gap` pixels
/// long; closed, its last piece runs on to its first point, which isn't told twice.
pub fn kept_shape(kind: CurveKind, points: &[KeptPoint], closed: bool, gap: f32) -> Vec<Vec2> {
    let n = points.len();
    let mut out = Vec::new();
    let pieces = if closed && n > 1 { n } else { n.saturating_sub(1) };
    for i in 0..pieces {
        let (Some(k), Some(o)) = (points.get(i), points.get((i + 1) % n)) else { break };
        let six = if kind == CurveKind::Spline { spline_six(points, i, closed) } else { [Vec2::ZERO; 6] };
        let (mut len, mut prev) = (0.0f32, k.at);
        for s in 1..=16 {
            let q = piece_at(kind, k, o, &six, s as f32 / 16.0);
            len += prev.distance(q);
            prev = q;
        }
        let straight = kind != CurveKind::Spline && k.handles == [None; 2];
        let steps = if straight { 1 } else { (len / gap.max(0.1)).ceil().clamp(2.0, 4096.0) as usize };
        out.push(k.at);
        out.extend((1..steps).map(|s| piece_at(kind, k, o, &six, s as f32 / steps as f32)));
    }
    if !closed || n == 1 {
        out.extend(points.last().map(|p| p.at));
    }
    out
}

impl VectorStroke {
    /// Its control points as a document keeps them, and whether it is closed (its last sample on
    /// its first: the point closing it left out, its last piece running on round to its first
    /// point). Each point: its place; the handles of the piece after it by the line's kind (a
    /// quadratic piece's one, a cubic piece's two), laid so the piece's curve runs nearest the
    /// line's own samples between its two points (by their share of the piece's length); whether
    /// it is a corner (an open line's first point is one, as files keep it) and a corner's spike
    /// (its reach there: half its size times the sample's width and what its size takes from the
    /// pen); the pen's pressure and tilt, the velocity input, `width(sample)` and the opacity there.
    pub fn kept_points(&self, width: &dyn Fn(&PathPoint) -> f32) -> (Vec<KeptPoint>, bool) {
        let controls = self.controls();
        let along = lengths(&self.path);
        let total = along.last().copied().unwrap_or(0.0);
        let closed = closed_path(&self.path, total) && controls.len() > 2;
        let n = if closed { controls.len() - 1 } else { controls.len() };
        let at = |i: usize| self.path.get(i).map_or(Vec2::ZERO, |p| Vec2::new(p.x, p.y));
        let reach = |p: &PathPoint| {
            let input = Input { pressure: p.pressure, tilt: p.tilt, velocity: velocity_input(p.speed), random: 1.0 };
            self.spike_reach(&input, p.scale)
        };
        let mut out = Vec::with_capacity(n);
        for k in 0..n {
            let Some((&a, p)) = controls.get(k).and_then(|a| Some((a, self.path.get(*a)?))) else { break };
            let handles = match (self.curve, controls.get(k + 1)) {
                (CurveKind::Quadratic | CurveKind::Cubic, Some(&b)) => {
                    let (pa, pb) = (at(a), at(b));
                    let span = along.get(b).copied().unwrap_or(0.0) - along.get(a).copied().unwrap_or(0.0);
                    // the samples between, each by its share of the piece's length
                    let inner: Vec<(f32, Vec2)> = (a + 1..b)
                        .filter(|_| span > 1e-6)
                        .map(|i| {
                            (
                                (along.get(i).copied().unwrap_or(0.0) - along.get(a).copied().unwrap_or(0.0)) / span,
                                at(i),
                            )
                        })
                        .collect();
                    if self.curve == CurveKind::Quadratic {
                        [Some(quadratic_handle(pa, pb, &inner)), None]
                    } else {
                        let (h1, h2) = cubic_handles(pa, pb, &inner);
                        [Some(h1), Some(h2)]
                    }
                }
                _ => [None; 2],
            };
            out.push(KeptPoint {
                at: Vec2::new(p.x, p.y),
                handles,
                corner: self.corners.contains(&a) || (!closed && k == 0),
                pressure: p.pressure,
                tilt: p.tilt,
                velocity: velocity_input(p.speed),
                width: width(p),
                opacity: p.opacity,
                spike: if self.corners.contains(&a) { corner_spike(&self.path, a, reach(p)) } else { None },
                in_out: 1.0,
                added: false,
            });
        }
        (out, closed)
    }
}

/// The handle of the quadratic piece from `a` to `b` running nearest `inner` (each sample with
/// its share of the way along): least squares; half way between the ends with none.
fn quadratic_handle(a: Vec2, b: Vec2, inner: &[(f32, Vec2)]) -> Vec2 {
    let (mut num, mut den) = (Vec2::ZERO, 0.0f32);
    for &(t, p) in inner {
        let u = 1.0 - t;
        let c = 2.0 * t * u;
        num = num + (p - a * (u * u) - b * (t * t)) * c;
        den += c * c;
    }
    let h = if den > 1e-9 { num * (1.0 / den) } else { (a + b) * 0.5 };
    if h.is_finite() { h } else { (a + b) * 0.5 }
}

/// The two handles of the cubic piece from `a` to `b` running nearest `inner` (see
/// [`quadratic_handle`]); with too few samples to tell them apart, the cubic that is the nearest
/// quadratic piece.
fn cubic_handles(a: Vec2, b: Vec2, inner: &[(f32, Vec2)]) -> (Vec2, Vec2) {
    let q = quadratic_handle(a, b, inner);
    let raised = (a + (q - a) * (2.0 / 3.0), b + (q - b) * (2.0 / 3.0));
    if inner.len() < 2 {
        return raised;
    }
    let (mut m11, mut m12, mut m22) = (0.0f32, 0.0f32, 0.0f32);
    let (mut r1, mut r2) = (Vec2::ZERO, Vec2::ZERO);
    for &(t, p) in inner {
        let u = 1.0 - t;
        let (b1, b2) = (3.0 * t * u * u, 3.0 * t * t * u);
        let r = p - a * (u * u * u) - b * (t * t * t);
        m11 += b1 * b1;
        m12 += b1 * b2;
        m22 += b2 * b2;
        r1 = r1 + r * b1;
        r2 = r2 + r * b2;
    }
    // nearly singular (the samples all near one place along the piece): the quadratic's
    let det = m11 * m22 - m12 * m12;
    if det.abs() <= 1e-3 * m11 * m22 {
        return raised;
    }
    let h1 = (r1 * m22 - r2 * m12) * (1.0 / det);
    let h2 = (r2 * m11 - r1 * m12) * (1.0 / det);
    if h1.is_finite() && h2.is_finite() { (h1, h2) } else { raised }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(pts: &[(f32, f32)]) -> Vec<KeptPoint> {
        pts.iter()
            .map(|&(x, y)| KeptPoint {
                at: Vec2::new(x, y),
                handles: [None; 2],
                corner: false,
                pressure: 1.0,
                tilt: 1.0,
                velocity: 0.0,
                width: 1.0,
                opacity: 1.0,
                spike: None,
                in_out: 1.0,
                added: false,
            })
            .collect()
    }

    fn near(p: &PathPoint, x: f32, y: f32) -> bool {
        (p.x - x).abs() < 1e-3 && (p.y - y).abs() < 1e-3
    }

    #[test]
    fn kept_lines_run_through_their_points_by_their_kind() {
        // straight pieces: every sample on the piece, at most a pixel apart, through each point
        let pts = kept(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
        let (path, pins) = kept_path(CurveKind::Polyline, &pts, false);
        assert_eq!(pins, vec![0, 10, 20]);
        assert!(path.windows(2).all(|w| w[0].distance(&w[1]) <= KEPT_SAMPLE + 1e-4));
        assert!(path[5].y.abs() < 1e-6 && (path[15].x - 10.0).abs() < 1e-6);
        // closed: on round to the first point, which isn't a second pin
        let (path, pins) = kept_path(CurveKind::Polyline, &pts, true);
        assert_eq!(pins, vec![0, 10, 20]);
        assert!(near(path.last().unwrap(), 0.0, 0.0) && path.len() > 30);
        // a quadratic piece through its handle's pull: halfway, a quarter of each end and half
        // the handle
        let mut q = kept(&[(0.0, 0.0), (20.0, 0.0)]);
        q[0].handles[0] = Some(Vec2::new(10.0, 20.0));
        let (path, pins) = kept_path(CurveKind::Quadratic, &q, false);
        let top = path.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((top - 10.0).abs() < 0.05 && near(&path[pins[1]], 20.0, 0.0), "{top}");
        // a cubic piece by its two handles: halfway 3/8 of each handle
        let mut c = kept(&[(0.0, 0.0), (30.0, 0.0)]);
        c[0].handles = [Some(Vec2::new(0.0, 16.0)), Some(Vec2::new(30.0, 16.0))];
        let (path, _) = kept_path(CurveKind::Cubic, &c, false);
        let top = path.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((top - 12.0).abs() < 0.05, "{top}");
        // a quarter of the way: 27/64 of the first handle, 9/64 of the second
        let mut c = kept(&[(0.0, 0.0), (30.0, 0.0)]);
        c[0].handles = [Some(Vec2::new(0.0, 16.0)), Some(Vec2::new(30.0, 32.0))];
        let q = piece_at(CurveKind::Cubic, &c[0], &c[1], &[Vec2::new(0.0, 0.0); 6], 0.25);
        assert!((q.x - 4.6875).abs() < 1e-4 && (q.y - 11.25).abs() < 1e-4, "{q:?}");
        // without its handles a Bézier piece runs straight
        let (path, _) = kept_path(CurveKind::Cubic, &kept(&[(0.0, 0.0), (30.0, 0.0)]), false);
        assert!(path.iter().all(|p| p.y == 0.0));
    }

    #[test]
    fn a_kept_spline_runs_through_its_points_shaped_by_three_either_side() {
        // the weights make the piece's own ends whole at 0 and 1 and meet halfway
        let at = |t: f32| spline_weights(t);
        assert_eq!(at(0.0), [0.0, 0.0, 99.0, 0.0, 0.0, 0.0]);
        let one = at(1.0);
        assert!(one.iter().zip([0.0, 0.0, 0.0, 99.0, 0.0, 0.0]).all(|(a, b)| (a - b).abs() < 1e-4));
        let (lo, hi) = (at(0.5 - 1e-6), at(0.5));
        assert!(lo.iter().zip(hi).all(|(a, b)| (a - b).abs() < 1e-3), "{lo:?} {hi:?}");
        assert!([0.1f32, 0.3, 0.7, 0.9].iter().all(|t| (at(*t).iter().sum::<f32>() - 99.0).abs() < 1e-3));
        assert_eq!(hi, [1.5, -10.0, 58.0, 58.0, -10.0, 1.5]);
        // a zigzag: the spline goes through every point, past them between
        let pts = kept(&[(0.0, 0.0), (20.0, 20.0), (40.0, 0.0), (60.0, 20.0), (80.0, 0.0)]);
        let (path, pins) = kept_path(CurveKind::Spline, &pts, false);
        for (k, p) in pins.iter().zip(&pts) {
            assert!(near(&path[*k], p.at.x, p.at.y), "{k}: {:?}", path[*k]);
        }
        // the middle piece's middle by the six weights, (0, 0) standing in for the point before
        // the first: x (58·20 + 58·40 − 10·60 + 1.5·80) ÷ 99, y (58·20 − 10·20) ÷ 99
        let six = spline_six(&pts, 1, false);
        assert_eq!(six[..2], [Vec2::new(0.0, 0.0); 2]);
        let mid = piece_at(CurveKind::Spline, &pts[1], &pts[2], &six, 0.5);
        assert!((mid.x - 3000.0 / 99.0).abs() < 1e-3 && (mid.y - 960.0 / 99.0).abs() < 1e-3, "{mid:?}");
        assert!(path.iter().any(|p| (p.x - mid.x).abs() < 0.6 && (p.y - mid.y).abs() < 0.6));
        // a corner stands in for the points past it: the piece after it runs as if the line
        // started there
        let mut cornered = pts.clone();
        cornered[1].corner = true;
        let (cp, cpins) = kept_path(CurveKind::Spline, &cornered, false);
        let (sp, spins) = kept_path(CurveKind::Spline, &pts[1..], false);
        let (m1, m2) = (cp[(cpins[1] + cpins[2]) / 2], sp[(spins[0] + spins[1]) / 2]);
        assert!(near(&m1, m2.x, m2.y), "{m1:?} {m2:?}");
        // and the piece into it as if the line ended there
        let (ep, epins) = kept_path(CurveKind::Spline, &pts[..2], false);
        let (m1, m2) = (cp[cpins[1] / 2], ep[epins[1] / 2]);
        assert!(near(&m1, m2.x, m2.y), "{m1:?} {m2:?}");
        // a neighbour far off is taken in to 2.5 times the piece's length (at least 10 px)
        assert_eq!(reined(Vec2::new(100.0, 0.0), Vec2::new(0.0, 0.0), 8.0), Vec2::new(20.0, 0.0));
        assert_eq!(reined(Vec2::new(100.0, 0.0), Vec2::new(0.0, 0.0), 2.0), Vec2::new(10.0, 0.0));
        assert_eq!(reined(Vec2::new(19.0, 0.0), Vec2::new(0.0, 0.0), 8.0), Vec2::new(19.0, 0.0));
    }

    /// A line of kind `curve` along `pts` (canvas pixels, a sample each), its widths `scale(i)`.
    fn stroke_along(curve: CurveKind, pts: &[(f32, f32)], scale: &dyn Fn(usize) -> f32) -> VectorStroke {
        let p0 = PathPoint {
            x: 0.0,
            y: 0.0,
            pressure: 1.0,
            tilt: 1.0,
            azimuth: 0.0,
            twist: 0.0,
            time: 0.0,
            speed: 0.0,
            scale: 1.0,
            opacity: 1.0,
        };
        VectorStroke {
            path: pts.iter().enumerate().map(|(i, &(x, y))| PathPoint { x, y, scale: scale(i), ..p0 }).collect(),
            pins: Vec::new(),
            corners: Vec::new(),
            fitted: false,
            settings: std::sync::Arc::new(crate::subtool::BrushSettings::round(4.0)),
            colour: crate::colour::Rgba::BLACK,
            sub: crate::colour::Rgba::WHITE,
            zoom: 1.0,
            seed: 1,
            curve,
            held: None,
        }
    }

    /// How far `s`'s samples ever lie from the path `back` runs.
    fn strays(s: &VectorStroke, back: &[PathPoint]) -> f32 {
        let seg = |p: Vec2, a: &PathPoint, b: &PathPoint| {
            let (a, b) = (Vec2::new(a.x, a.y), Vec2::new(b.x, b.y));
            let d = b - a;
            let l2 = d.dot(d);
            let t = if l2 > 1e-9 { ((p - a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
            p.distance(a + d * t)
        };
        s.path
            .iter()
            .map(|p| back.windows(2).map(|w| seg(Vec2::new(p.x, p.y), &w[0], &w[1])).fold(f32::MAX, f32::min))
            .fold(0.0, f32::max)
    }

    #[test]
    fn our_lines_kept_as_control_points_run_where_they_ran() {
        // a wave a sample a pixel, its width growing along it
        let wave: Vec<(f32, f32)> = (0..=240).map(|i| (i as f32, 100.0 + 30.0 * (i as f32 / 40.0).sin())).collect();
        let wide = |i: usize| 0.5 + i as f32 / 240.0;
        for curve in [CurveKind::Quadratic, CurveKind::Cubic] {
            let s = stroke_along(curve, &wave, &wide);
            let (pts, closed) = s.kept_points(&|p| p.scale);
            assert!(!closed);
            // a point at every control point, the handles its kind's, the first a corner
            assert_eq!(pts.len(), s.controls().len());
            assert!(
                pts[..pts.len() - 1]
                    .iter()
                    .all(|p| p.handles.iter().flatten().count() == if curve == CurveKind::Cubic { 2 } else { 1 })
            );
            assert!(pts[0].corner && !pts[1].corner);
            assert!((pts[0].width - 0.5).abs() < 1e-6 && (pts[pts.len() - 1].width - 1.5).abs() < 1e-6);
            // laid out again, the curves run within a twentieth of a pixel of the samples
            let (back, _) = kept_path(curve, &pts, false);
            let off = strays(&s, &back);
            assert!(off < 0.05, "{curve:?}: {off}");
        }
        // straight pieces and splines keep no handles
        let s = stroke_along(CurveKind::Spline, &wave, &wide);
        assert!(s.kept_points(&|_| 1.0).0.iter().all(|p| p.handles == [None; 2]));
        // a closed line (its last sample on its first): the closing point left out
        let ring: Vec<(f32, f32)> = (0..=360)
            .map(|d| {
                let a = (d % 360) as f32 * std::f32::consts::PI / 180.0;
                (100.0 + 50.0 * a.cos(), 100.0 + 50.0 * a.sin())
            })
            .collect();
        let s = stroke_along(CurveKind::Quadratic, &ring, &|_| 1.0);
        let (pts, closed) = s.kept_points(&|_| 1.0);
        assert!(closed && !pts[0].corner);
        assert_eq!(pts.len(), s.controls().len() - 1);
        let (back, _) = kept_path(CurveKind::Quadratic, &pts, true);
        assert!(strays(&s, &back) < 0.05, "{}", strays(&s, &back));
    }

    #[test]
    fn a_kept_lines_pressure_and_width_go_straight_from_point_to_point() {
        let mut pts = kept(&[(0.0, 0.0), (10.0, 0.0)]);
        (pts[0].pressure, pts[0].width) = (0.2, 0.5);
        (pts[1].pressure, pts[1].width) = (1.0, 1.5);
        (pts[0].tilt, pts[1].tilt, pts[1].velocity) = (0.2, 1.0, 0.5);
        let (path, _) = kept_path(CurveKind::Polyline, &pts, false);
        let mid = path[5];
        assert!((mid.pressure - 0.6).abs() < 1e-5 && (mid.scale - 1.0).abs() < 1e-5, "{mid:?}");
        // the tilt and the velocity input too
        assert!((mid.tilt - 0.6).abs() < 1e-5 && (velocity_input(mid.speed) - 0.25).abs() < 1e-4, "{mid:?}");
        // by the curve's parameter, not by length: a quadratic piece whose handle sits near its
        // end runs slowly there, so half way along its length the width has gone more than half
        let mut q = kept(&[(0.0, 0.0), (100.0, 0.0)]);
        (q[0].width, q[1].width, q[0].handles[0]) = (0.0, 1.0, Some(Vec2::new(95.0, 0.0)));
        let (path, _) = kept_path(CurveKind::Quadratic, &q, false);
        let half = path.iter().find(|p| p.x >= 50.0).unwrap();
        // x(t) = 190 t (1 − t) + 100 t² = 50 at t = 0.3081
        assert!((half.scale - 0.3081).abs() < 0.012, "{half:?}");
    }
}
