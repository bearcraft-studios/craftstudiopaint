//! Response curves: how a dynamics input (pressure, tilt, velocity) becomes a setting's factor.
//!
//! A curve maps 0..1 to 0..1 through control points on the unit square, as the sub tool stores them
//! (x the input, y the output). Between points it bends smoothly without swinging past them (a
//! monotone cubic: a flat stretch between two equal points stays flat), and it is held level
//! before its first point and after its last.

use std::sync::Arc;

/// How many places a curve is read at; between them it is read in a straight line.
const STEPS: usize = 256;

/// A curve through control points (see the module's notes).
#[derive(Clone)]
pub struct Curve {
    points: Arc<[(f32, f32)]>,
    table: Arc<[f32]>,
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
        let table = (0..STEPS).map(|i| monotone(&pts, i as f32 / (STEPS - 1) as f32)).collect::<Vec<_>>();
        Curve { points: pts.into(), table: table.into() }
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
}

/// The monotone cubic (Fritsch and Carlson's tangents) through `pts` at `x`.
fn monotone(pts: &[(f32, f32)], x: f32) -> f32 {
    let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else { return x };
    if x <= first.0 {
        return first.1;
    }
    if x >= last.0 {
        return last.1;
    }
    let n = pts.len();
    let slope = |i: usize| -> f32 {
        match (pts.get(i), pts.get(i + 1)) {
            (Some(a), Some(b)) if b.0 > a.0 => (b.1 - a.1) / (b.0 - a.0),
            _ => 0.0,
        }
    };
    // the tangent at each point: the mean of the slopes either side, zero at a peak or a flat
    let tangent = |i: usize| -> f32 {
        if i == 0 {
            return slope(0);
        }
        if i + 1 >= n {
            return slope(n.saturating_sub(2));
        }
        let (s0, s1) = (slope(i - 1), slope(i));
        if s0 * s1 <= 0.0 {
            return 0.0;
        }
        // the harmonic mean keeps the curve from overshooting
        2.0 * s0 * s1 / (s0 + s1)
    };
    let i = pts.partition_point(|p| p.0 <= x).saturating_sub(1);
    let (Some(&a), Some(&b)) = (pts.get(i), pts.get(i + 1)) else { return x };
    let h = b.0 - a.0;
    if h <= 0.0 {
        return a.1;
    }
    let s = slope(i);
    let (mut m0, mut m1) = (tangent(i), tangent(i + 1));
    if s == 0.0 {
        m0 = 0.0;
        m1 = 0.0;
    } else {
        // the end tangents are kept within three times the slope (monotone)
        m0 = m0.clamp(-3.0 * s.abs(), 3.0 * s.abs());
        m1 = m1.clamp(-3.0 * s.abs(), 3.0 * s.abs());
    }
    let t = (x - a.0) / h;
    let (t2, t3) = (t * t, t * t * t);
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    (h00 * a.1 + h10 * h * m0 + h01 * b.1 + h11 * h * m1).clamp(0.0, 1.0)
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
    fn it_passes_through_its_points_without_overshooting() {
        // a plateau: rising steeply to 1 and staying there
        let c = Curve::new(&[(0.0, 0.0), (0.6, 0.0), (0.693, 1.0), (0.8909, 1.0), (1.0, 1.0)]);
        for &(x, y) in c.points() {
            assert!((c.eval(x) - y).abs() < 1e-2, "{x} {}", c.eval(x));
        }
        // flat between equal points, and never past them
        assert!(c.eval(0.3) < 1e-3 && (c.eval(0.8) - 1.0).abs() < 1e-3);
        for i in 0..=200 {
            let y = c.eval(i as f32 / 200.0);
            assert!((0.0..=1.0).contains(&y));
        }
        // a rising curve rises everywhere
        let s = Curve::new(&[(0.0, 0.0), (0.1455, 0.0), (0.3, 0.0727), (1.0, 1.0)]);
        let ys: Vec<f32> = (0..=100).map(|i| s.eval(i as f32 / 100.0)).collect();
        assert!(ys.windows(2).all(|w| w[1] >= w[0] - 1e-5), "{ys:?}");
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
