//! Response curves: how a dynamics input (pressure, tilt, velocity) becomes a setting's factor.
//!
//! A curve maps 0..1 to 0..1 through control points on the unit square, as the sub tool stores them
//! (x the input, y the output). The points steer a smooth curve rather than lie on it: it starts at
//! the first point, ends at the last, and between them runs through the middle of each inner side
//! of the line joining the points, touching that line there (a quadratic B-spline on evenly spaced
//! knots, as measured: the drawn graph and the strokes follow it within half a percent). It is held
//! level before its first point and after its last.

use std::sync::Arc;

/// How many places a curve is read at; between them it is read in a straight line.
const STEPS: usize = 256;

/// A curve through control points (see the module's notes).
#[derive(Clone)]
pub struct Curve {
    points: Arc<[(f32, f32)]>,
    table: Arc<[f32]>,
    /// Where the curve settles: the first of its last points that share the last one's height.
    settles: f32,
}

impl PartialEq for Curve {
    fn eq(&self, other: &Curve) -> bool {
        self.points == other.points
    }
}

impl std::fmt::Debug for Curve {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Curve").field(&self.points).finish()
    }
}

impl Default for Curve {
    fn default() -> Curve {
        Curve::linear()
    }
}

impl Curve {
    /// The straight line from (0, 0) to (1, 1).
    pub fn linear() -> Curve {
        Curve::new(&[(0.0, 0.0), (1.0, 1.0)])
    }

    /// The line from (0, 1) to (1, 0): the more of the input, the less of the setting.
    pub fn falling() -> Curve {
        Curve::new(&[(0.0, 1.0), (1.0, 0.0)])
    }

    /// The curve through `points`: clamped to the unit square and sorted by x; of points sharing
    /// an x the first wins. Fewer than two usable points give the straight line.
    pub fn new(points: &[(f32, f32)]) -> Curve {
        let mut pts: Vec<(f32, f32)> = points
            .iter()
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|&(x, y)| (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)))
            .collect();
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        pts.dedup_by(|later, earlier| (later.0 - earlier.0).abs() < 1e-6);
        if pts.len() < 2 {
            pts = vec![(0.0, 0.0), (1.0, 1.0)];
        }
        let table = (0..STEPS).map(|i| spline(&pts, i as f32 / (STEPS - 1) as f32)).collect::<Vec<_>>();
        let level = pts.last().map_or(0.0, |p| p.1);
        let run = pts.iter().rev().take_while(|p| (p.1 - level).abs() < 1e-6).count();
        let settles = pts.get(pts.len() - run).map_or(1.0, |p| p.0);
        Curve { points: pts.into(), table: table.into(), settles }
    }

    pub fn points(&self) -> &[(f32, f32)] {
        &self.points
    }

    /// Whether this is the straight line from (0, 0) to (1, 1).
    pub fn is_linear(&self) -> bool {
        self.points.len() == 2 && self.points.first() == Some(&(0.0, 0.0)) && self.points.last() == Some(&(1.0, 1.0))
    }

    /// The curve at `x` (not a number reads as 0).
    pub fn eval(&self, x: f32) -> f32 {
        let x = if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
        let f = x * (STEPS - 1) as f32;
        let i = (f.floor() as usize).min(STEPS - 2);
        let at = |k: usize| self.table.get(k).copied().unwrap_or(x);
        let (a, b) = (at(i), at(i + 1));
        (a + (b - a) * (f - i as f32)).clamp(0.0, 1.0)
    }

    /// [`Curve::eval`], but at its last height from the first of its last points that share that
    /// height (the smooth curve would still be on its way there until the very last point).
    pub fn eval_settled(&self, x: f32) -> f32 {
        match self.points.last() {
            Some(&(_, level)) if x.is_finite() && x >= self.settles => level,
            _ => self.eval(x),
        }
    }
}

/// The curve's height at `x`: the B-spline steered by `pts` (sorted by x), read off densely
/// sampled pieces (the curve's x only grows along it, as the points' x do).
fn spline(pts: &[(f32, f32)], x: f32) -> f32 {
    let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else { return x };
    if x <= first.0 {
        return first.1;
    }
    if x >= last.0 {
        return last.1;
    }
    let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let n = pts.len();
    if n < 3 {
        let t = (x - first.0) / (last.0 - first.0).max(1e-6);
        return first.1 + (last.1 - first.1) * t;
    }
    // the pieces: quadratic Béziers from the start (or a side's middle) through the next point to
    // the next side's middle (or the end)
    for j in 0..n - 2 {
        let (Some(&a), Some(&c), Some(&b)) = (pts.get(j), pts.get(j + 1), pts.get(j + 2)) else { break };
        let s = if j == 0 { a } else { mid(a, c) };
        let e = if j + 3 == n { b } else { mid(c, b) };
        if x > e.0 && j + 3 < n {
            continue;
        }
        // x(t) = (1-t)²s + 2t(1-t)c + t²e, solved for t (it only grows)
        let (qa, qb, qc) = (s.0 - 2.0 * c.0 + e.0, 2.0 * (c.0 - s.0), s.0 - x);
        let t = if qa.abs() < 1e-7 {
            if qb.abs() < 1e-9 { 0.0 } else { -qc / qb }
        } else {
            let d = (qb * qb - 4.0 * qa * qc).max(0.0).sqrt();
            let t1 = (-qb + d) / (2.0 * qa);
            let t2 = (-qb - d) / (2.0 * qa);
            if (-1e-4..=1.0 + 1e-4).contains(&t1) { t1 } else { t2 }
        }
        .clamp(0.0, 1.0);
        let u = 1.0 - t;
        return (u * u * s.1 + 2.0 * t * u * c.1 + t * t * e.1).clamp(0.0, 1.0);
    }
    last.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_straight_line_reads_back_its_input() {
        let c = Curve::linear();
        for i in 0..=100 {
            let x = i as f32 / 100.0;
            assert!((c.eval(x) - x).abs() < 1e-4);
        }
        assert!(c.is_linear() && !Curve::falling().is_linear());
        assert!((Curve::falling().eval(0.25) - 0.75).abs() < 1e-4);
    }

    #[test]
    fn it_follows_the_measured_curves() {
        // the tilt curve drawn in the dynamics window (read off its pixels) and the pens' widths
        // along a pressure ramp: (points, [(input, measured output)])
        type Case = (&'static [(f32, f32)], &'static [(f32, f32)]);
        let cases: [Case; 3] = [
            (
                &[(0.0, 1.0), (0.2455, 0.9273), (0.3909, 0.4), (0.6545, 0.0), (1.0, 0.0)],
                &[(0.1, 0.957), (0.2, 0.885), (0.3, 0.722), (0.4, 0.432), (0.5, 0.238), (0.6, 0.114), (0.7, 0.051)],
            ),
            (
                &[(0.0, 0.0), (0.5, 0.2455), (0.9273, 0.7091), (1.0, 1.0)],
                &[(0.1, 0.051), (0.25, 0.127), (0.5, 0.293), (0.75, 0.518), (0.9, 0.738)],
            ),
            (
                &[(0.0, 0.0), (0.1818, 0.4), (0.7, 0.9636), (1.0, 1.0)],
                &[(0.1, 0.201), (0.25, 0.444), (0.5, 0.741), (0.75, 0.922), (0.9, 0.978)],
            ),
        ];
        for (points, measured) in cases {
            let c = Curve::new(points);
            for &(x, want) in measured {
                let got = c.eval(x);
                assert!((got - want).abs() < 0.012, "{points:?} at {x}: {got} (measured {want})");
            }
        }
    }

    #[test]
    fn it_starts_and_ends_on_its_points_and_never_overshoots() {
        // a plateau: rising steeply to 1 and staying there
        let c = Curve::new(&[(0.0, 0.0), (0.6, 0.0), (0.693, 1.0), (0.8909, 1.0), (1.0, 1.0)]);
        assert!(c.eval(0.0).abs() < 1e-3 && (c.eval(1.0) - 1.0).abs() < 1e-3);
        // low before the rise, level after it, and within the points' range everywhere
        assert!(c.eval(0.3) < 0.05 && (c.eval(0.95) - 1.0).abs() < 1e-3);
        for i in 0..=200 {
            let y = c.eval(i as f32 / 200.0);
            assert!((0.0..=1.0).contains(&y));
        }
        // a rising curve rises everywhere
        let s = Curve::new(&[(0.0, 0.0), (0.1455, 0.0), (0.3, 0.0727), (1.0, 1.0)]);
        let ys: Vec<f32> = (0..=100).map(|i| s.eval(i as f32 / 100.0)).collect();
        assert!(ys.windows(2).all(|w| w[1] >= w[0] - 1e-5), "{ys:?}");
        // three points: one quadratic Bézier
        let q = Curve::new(&[(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)]);
        assert!((q.eval(0.5) - 0.5).abs() < 1e-3);
    }

    #[test]
    fn read_settled_it_holds_its_last_height_from_where_it_settles() {
        // the pencil's thickness tilt: meets 0 at 0.4909 and stays there; smooth, its tail reads a
        // tenth at 0.5556
        let c = Curve::new(&[(0.0, 1.0), (0.25, 1.0), (0.3509, 0.6667), (0.4909, 0.0), (1.0, 0.0)]);
        assert!((c.eval(0.5556) - 0.113).abs() < 0.005, "{}", c.eval(0.5556));
        assert_eq!(c.eval_settled(0.5556), 0.0);
        assert_eq!(c.eval_settled(0.4909), 0.0);
        // before it settles, the smooth curve
        for x in [0.1, 0.3, 0.4444, 0.49] {
            assert_eq!(c.eval_settled(x), c.eval(x));
        }
        // a rise settling at 1; one ending on a lone point settles only there
        let r = Curve::new(&[(0.0, 0.0), (0.6, 0.0), (0.8, 1.0), (1.0, 1.0)]);
        assert!(r.eval(0.85) < 0.99 && r.eval_settled(0.85) == 1.0);
        let l = Curve::linear();
        assert!((l.eval_settled(0.5) - 0.5).abs() < 1e-4 && l.eval_settled(1.0) == 1.0);
        assert_eq!(l.eval_settled(f32::NAN), 0.0);
    }

    #[test]
    fn it_holds_level_past_its_ends_and_takes_bad_points() {
        let c = Curve::new(&[(0.2, 0.3), (0.6, 0.8)]);
        assert!((c.eval(0.0) - 0.3).abs() < 1e-4 && (c.eval(0.9) - 0.8).abs() < 1e-4);
        let bad = Curve::new(&[(f32::NAN, 0.0)]);
        assert!(bad.is_linear());
        assert_eq!(Curve::linear().eval(f32::NAN), 0.0);
        assert_eq!(Curve::linear().eval(4.0), 1.0);
        // points out of order or out of the square are sorted and clamped
        let c = Curve::new(&[(1.5, 2.0), (-1.0, 0.0)]);
        assert!(c.is_linear());
    }
}
