//! The pen's pressure for the whole app: one curve every pen's pressure goes through before the
//! brushes' own curves (Pen Pressure Settings, `ui::pen_pressure`), and what its window works with
//! while it is open. A straight line is as made: the pen's pressure is then passed on untouched. Fingers
//! and mice, and a pen that never told a pressure, have none to change.
//!
//! Read: the steps of Stronger and Lighter, each undoing the other exactly. GUESSES: how the strokes
//! drawn make a curve (`fitted`), and that a graph dragged by hand goes before the strokes drawn.

use craftstudiopaint_engine::curve::Curve;
use serde_json::{Value, json};

/// How many levels the strokes' pressures are counted in.
const LEVELS: usize = 256;
/// The fewest samples a curve is made of (ours).
const FEWEST: u32 = 10;
/// The hand's middle pressures a curve is made for (ours: a lighter or harder one counts as these).
const MIDDLE: (f32, f32) = (0.2, 0.8);
/// The most points a kept curve holds (as many as a graph takes).
const MOST_POINTS: usize = 32;

/// The curve tried while the window is open, in the preferences' place, and the pressures of the
/// strokes drawn meanwhile, counted by level.
#[derive(Clone, Debug, PartialEq)]
pub struct Trial {
    pub curve: Curve,
    /// The strokes are being drawn for a curve to be made of them (the first step).
    pub collecting: bool,
    /// The graph was dragged by hand in the first step.
    pub by_hand: bool,
    levels: Vec<u32>,
}

impl Trial {
    pub fn new(curve: Curve) -> Trial {
        Trial { curve, collecting: true, by_hand: false, levels: vec![0; LEVELS] }
    }

    /// A pen on the canvas told `pressure` (0..1).
    pub fn saw(&mut self, pressure: f32) {
        if !self.collecting || !(pressure > 0.0 && pressure <= 1.0) {
            return;
        }
        if let Some(n) = self.levels.get_mut((pressure * (LEVELS - 1) as f32).round() as usize) {
            *n = n.saturating_add(1);
        }
    }

    /// The strokes from here on alone.
    pub fn forget(&mut self) {
        self.by_hand = false;
        self.levels.fill(0);
    }

    /// The curve the strokes drawn ask for (none: too few of them).
    pub fn fitted(&self) -> Option<Curve> {
        fitted(self.middle()?)
    }

    /// The pressure half of the samples stay under (none: too few of them).
    fn middle(&self) -> Option<f32> {
        let all: u64 = self.levels.iter().map(|n| u64::from(*n)).sum();
        if all < u64::from(FEWEST) {
            return None;
        }
        let mut under = 0;
        let at = self.levels.iter().position(|n| {
            under += u64::from(*n);
            under * 2 >= all
        })?;
        Some(at as f32 / (LEVELS - 1) as f32)
    }
}

/// The curve giving a hand whose middle pressure is `m` the middle of the range: through (m, 0.5),
/// as steep there as the power curve that goes through it, its ends in the corners.
fn fitted(m: f32) -> Option<Curve> {
    let m = m.clamp(MIDDLE.0, MIDDLE.1);
    let steep = 0.5f32.ln() / m.ln() * 0.5 / m;
    // the curve runs through the middle of its inner side, along it: two points either side
    let across = 0.7 * m.min(1.0 - m).min(0.5 / steep);
    let up = across * steep;
    let points = [(0.0, 0.0), (m - across, 0.5 - up), (m + across, 0.5 + up), (1.0, 1.0)];
    points.iter().all(|p| p.0.is_finite() && p.1.is_finite()).then(|| tidy(&points))
}

/// The curve of `points`: exactly the straight line when they all lie on it.
pub fn tidy(points: &[(f32, f32)]) -> Curve {
    let ends = points.first().is_some_and(|p| p.0 <= 1e-4) && points.last().is_some_and(|p| p.0 >= 1.0 - 1e-4);
    if ends && points.iter().all(|p| (p.0 - p.1).abs() < 1e-4) { Curve::linear() } else { Curve::new(points) }
}

/// The graph's points one step stronger (thicker for the same press) or lighter (read). A line of two
/// points has nothing between its ends to bend: it first gets two more.
pub fn stepped(points: &[(f32, f32)], stronger: bool) -> Vec<(f32, f32)> {
    let step = |y: f32| {
        let y = if stronger { (4.0 * y + 2.25).sqrt() - 1.5 } else { (y * y + 3.0 * y) / 4.0 };
        y.clamp(0.0, 1.0)
    };
    let mut v = points.to_vec();
    if let [a, b] = points {
        let part = |k: f32| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
        v = vec![*a, part(1.0 / 3.0), part(2.0 / 3.0), *b];
    }
    v.into_iter().map(|(x, y)| (x, step(y))).collect()
}

/// The curve as kept (none: straight, nothing to keep).
pub fn to_json(curve: &Curve) -> Option<Value> {
    (!curve.is_linear()).then(|| curve.points().iter().map(|p| json!([p.0, p.1])).collect())
}

/// A kept curve read back; anything unreadable is the straight line.
pub fn from_json(v: &Value) -> Curve {
    let point = |p: &Value| {
        let n = |i: usize| p.get(i).and_then(Value::as_f64).map(|n| n as f32).filter(|n| (0.0..=1.0).contains(n));
        Some((n(0)?, n(1)?))
    };
    let points: Option<Vec<(f32, f32)>> =
        v.as_array().filter(|a| (2..=MOST_POINTS).contains(&a.len())).and_then(|a| a.iter().map(point).collect());
    points.map_or_else(Curve::linear, |p| tidy(&p))
}

/// The curve in the log's words: the pen log's own pressures are the pen's, before it.
pub fn said(curve: &Curve) -> String {
    if curve.is_linear() {
        return "straight".to_owned();
    }
    let points: Vec<String> = curve.points().iter().map(|p| format!("{:.2}:{:.2}", p.0, p.1)).collect();
    format!("set by hand ({})", points.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stronger_and_lighter_undo_each_other_back_to_the_very_straight_line() {
        let line = Curve::linear();
        let strong = stepped(line.points(), true);
        assert_eq!(strong.len(), 4);
        assert!(tidy(&strong).eval(0.5) > 0.54, "{}", tidy(&strong).eval(0.5));
        let light = stepped(line.points(), false);
        assert!(tidy(&light).eval(0.5) < 0.46, "{}", tidy(&light).eval(0.5));
        assert!(tidy(&stepped(&strong, false)).is_linear());
        assert!(tidy(&stepped(&light, true)).is_linear());
        // however often: always between nothing and full, the ends where they were
        let mut v = line.points().to_vec();
        for _ in 0..50 {
            v = stepped(&v, true);
        }
        assert_eq!((v.first(), v.last()), (Some(&(0.0, 0.0)), Some(&(1.0, 1.0))));
        assert!(v.iter().all(|p| (0.0..=1.0).contains(&p.1)));
    }

    #[test]
    fn the_strokes_middle_pressure_comes_out_in_the_middle() {
        let hand = |at: f32| {
            let mut t = Trial::new(Curve::linear());
            for k in -10..=10 {
                t.saw((at + k as f32 * 0.01).clamp(0.01, 1.0));
            }
            t.fitted().expect("enough")
        };
        for m in [0.25, 0.35, 0.6, 0.75] {
            let c = hand(m);
            assert!((c.eval(m) - 0.5).abs() < 0.02, "{m}: {}", c.eval(m));
            assert!((0..100).all(|k| c.eval(k as f32 / 100.0) <= c.eval((k + 1) as f32 / 100.0) + 1e-5), "{m} falls");
            assert_eq!((c.eval(0.0), c.eval(1.0)), (0.0, 1.0));
        }
        // a light hand gets more for its press, a heavy one less
        assert!(hand(0.3).eval(0.3) > 0.45 && hand(0.7).eval(0.7) < 0.55);
        // the very lightest and hardest still give a curve that rises
        assert!(hand(0.02).eval(0.2) > 0.4 && hand(1.0).eval(0.8) < 0.6);
        // too few samples, and none taken once they aren't collected
        let mut t = Trial::new(Curve::linear());
        for _ in 0..9 {
            t.saw(0.3);
        }
        assert!(t.fitted().is_none());
        t.collecting = false;
        t.saw(0.3);
        assert!(t.fitted().is_none());
        t.collecting = true;
        t.saw(0.3);
        assert!(t.fitted().is_some());
        t.forget();
        assert!(t.fitted().is_none());
    }

    #[test]
    fn a_kept_curve_reads_back_and_anything_else_is_straight() {
        let c = Curve::new(&[(0.0, 0.1), (0.4, 0.7), (1.0, 0.9)]);
        assert_eq!(from_json(&to_json(&c).expect("kept")), c);
        assert_eq!(to_json(&Curve::linear()), None);
        for bad in [json!(null), json!([]), json!([[0, 0]]), json!([[0, 0], [1, 7]]), json!([[0, 0], ["x", 1]])] {
            assert!(from_json(&bad).is_linear(), "{bad}");
        }
        let many: Value = (0..=40).map(|k| json!([k as f64 / 40.0, 0.5])).collect();
        assert!(from_json(&many).is_linear());
        assert_eq!(said(&Curve::linear()), "straight");
        assert_eq!(said(&c), "set by hand (0.00:0.10 0.40:0.70 1.00:0.90)");
    }
}
