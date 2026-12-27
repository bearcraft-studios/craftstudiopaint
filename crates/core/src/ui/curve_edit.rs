//! A curve's points edited in its graph, the same way in every curve the app has: a setting's three
//! dynamics curves, the tone curve, the gradients' mixing rate curve, the freeform gradient's output
//! curve and the pen pressure's.
//!
//! A press takes the nearest point within reach (a square 26 units wide round it, 36 for a finger); on a
//! free place of the graph it adds a point there, while there is room. The point then follows, an inner
//! one between its neighbours, an end up and down its side; pulled more than 50 units off the graph an
//! inner point goes, an end stays, and either is let go. Read: the reaches, the 50 units, the unit kept
//! between neighbours, 16 points for the dynamics, 32 for the other curves. GUESS: the wider reach is the
//! finger's.

use super::draw::{Out, R};
use super::hits::{Hit, SliderId};

/// How far from a point's middle a press still takes it, units across and up: the mouse and the pen, a
/// finger.
pub(crate) const REACH: f32 = 13.0;
pub(crate) const FINGER_REACH: f32 = 18.0;
/// How far off its graph a point is let go, an inner one taken out, units.
pub(crate) const OFF: f32 = 50.0;
/// The most points a setting's dynamics curve holds.
pub(crate) const DYNAMICS_POINTS: usize = 16;
/// A drag that holds no point: a press on nothing, or its point is gone.
const NOTHING: usize = usize::MAX;

/// A pointer on a graph: where it went down and where it is, units from the graph's left and its foot,
/// and the graph's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spot {
    pub down: (f32, f32),
    pub now: (f32, f32),
    pub size: (f32, f32),
    pub finger: bool,
}

impl Spot {
    /// The pointer that went `down` and is `now` there, over the graph `g`.
    pub fn new(g: R, down: (f32, f32), now: (f32, f32), finger: bool) -> Spot {
        let at = |p: (f32, f32)| (p.0 - g.x, g.bottom() - p.1);
        Spot { down: at(down), now: at(now), size: (g.w.max(1.0), g.h.max(1.0)), finger }
    }

    /// A pen pressed and still at (`x`, `y`), 0..1 across and up a graph 255 units wide and tall.
    #[cfg(test)]
    pub fn at(x: f32, y: f32) -> Spot {
        let p = (x * 255.0, y * 255.0);
        Spot { down: p, now: p, size: (255.0, 255.0), finger: false }
    }

    /// The same press dragged to (`x`, `y`).
    #[cfg(test)]
    pub fn to(self, x: f32, y: f32) -> Spot {
        Spot { now: (x * self.size.0, y * self.size.1), ..self }
    }
}

/// The point of `pts` (0..1 across and up) a press takes: the nearest within reach.
pub(crate) fn nearest(pts: &[(f32, f32)], at: (f32, f32), size: (f32, f32), finger: bool) -> Option<usize> {
    let reach = if finger { FINGER_REACH } else { REACH };
    let off = |p: &(f32, f32)| (p.0 * size.0 - at.0, p.1 * size.1 - at.1);
    pts.iter()
        .enumerate()
        .map(|(i, p)| (i, off(p)))
        .filter(|(_, (x, y))| x.abs() <= reach && y.abs() <= reach)
        .min_by(|a, b| (a.1.0.hypot(a.1.1)).total_cmp(&b.1.0.hypot(b.1.1)))
        .map(|(i, _)| i)
}

/// The points `pts` (0..1, in order) pressed or dragged at `spot`; `grab` is the point held (none before
/// the press, put back when it is let go), `most` how many the curve may have. Whether a point changed.
pub(crate) fn follow(pts: &mut Vec<(f32, f32)>, grab: &mut Option<usize>, spot: &Spot, most: usize) -> bool {
    let (w, h) = spot.size;
    // a point and its neighbour stand at least a unit apart
    let gap = 1.0 / w;
    let between = |pts: &[(f32, f32)], before: Option<usize>, after: usize| {
        let lo = before.and_then(|i| pts.get(i)).map_or(0.0, |p| p.0 + gap);
        let hi = pts.get(after).map_or(1.0, |p| p.0 - gap);
        (lo, hi)
    };
    let mut changed = false;
    if grab.is_none() {
        let (x, y) = (spot.down.0 / w, spot.down.1 / h);
        *grab = nearest(pts, spot.down, spot.size, spot.finger);
        if grab.is_none() && (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) && pts.len() < most {
            let at = pts.iter().position(|p| p.0 >= x).unwrap_or(pts.len());
            let (lo, hi) = between(pts, at.checked_sub(1), at);
            if at > 0 && at < pts.len() && lo <= hi {
                pts.insert(at, (x.clamp(lo, hi), y));
                *grab = Some(at);
                changed = true;
            }
        }
        *grab = grab.or(Some(NOTHING));
    }
    // (a point taken stands where it is until the pointer moves, however its pressure does)
    if spot.now == spot.down {
        return changed;
    }
    let Some(i) = grab.filter(|i| *i < pts.len()) else { return changed };
    let last = pts.len() - 1;
    let ends = i == 0 || i == last;
    let (x, y) = spot.now;
    if x < -OFF || y < -OFF || x > w + OFF || y > h + OFF {
        *grab = Some(NOTHING);
        if !ends {
            pts.remove(i);
            changed = true;
        }
        return changed;
    }
    let (lo, hi) = between(pts, i.checked_sub(1), i + 1);
    if let Some(p) = pts.get_mut(i) {
        let was = *p;
        let x = match i {
            0 => 0.0,
            _ if ends => 1.0,
            _ => (x / w).clamp(lo.min(hi), hi.max(lo)),
        };
        *p = (x, (y / h).clamp(0.0, 1.0));
        changed |= *p != was;
    }
    changed
}

/// The graph `g` takes presses for `id`: over itself, and a finger's reach round it for the points on its
/// sides, as far as nothing laid out before stands there.
pub(crate) fn graph(out: &mut Out, g: R, id: SliderId) {
    let hit = Hit::Slider(id);
    let (mut x0, mut y0) = (g.x - FINGER_REACH, g.y - FINGER_REACH);
    let (mut x1, mut y1) = (g.right() + FINGER_REACH, g.bottom() + FINGER_REACH);
    // (what the window or the list holding the graph covers isn't beside it)
    let holds = |(r, h): &(R, Hit)| matches!(h, Hit::Block | Hit::Scroll(_)) && g.intersect(r).h > 0.0;
    let from = out.hits.iter().rposition(holds).map_or(0, |i| i + 1);
    for (r, _) in out.hits.iter().skip(from) {
        let over = |a: &R| a.x < g.right() && a.right() > g.x && a.y < g.bottom() && a.bottom() > g.y;
        if over(r) || r.x >= x1 || r.right() <= x0 || r.y >= y1 || r.bottom() <= y0 {
            continue;
        }
        if r.bottom() <= g.y {
            y0 = y0.max(r.bottom());
        } else if r.y >= g.bottom() {
            y1 = y1.min(r.y);
        } else if r.right() <= g.x {
            x0 = x0.max(r.right());
        } else {
            x1 = x1.min(r.x);
        }
    }
    out.hit(R::new(x0, y0, x1 - x0, y1 - y0), hit);
    out.hit(g, hit);
    out.graphs.push((id, g));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nine points close together, as brushes shared by their makers have them.
    fn close() -> Vec<(f32, f32)> {
        vec![
            (0.0, 0.0),
            (0.05, 0.25),
            (0.2, 0.27),
            (0.25, 0.44),
            (0.45, 0.48),
            (0.47, 0.65),
            (0.7, 0.75),
            (0.75, 0.93),
            (1.0, 1.0),
        ]
    }

    const SIZE: (f32, f32) = (170.0, 150.0);

    fn press(pts: &mut Vec<(f32, f32)>, from: (f32, f32), to: (f32, f32), finger: bool, most: usize) -> Option<usize> {
        let at = |p: (f32, f32)| (p.0 * SIZE.0, p.1 * SIZE.1);
        let mut grab = None;
        let down = Spot { down: at(from), now: at(from), size: SIZE, finger };
        follow(pts, &mut grab, &down, most);
        let taken = grab;
        for k in 1..=8 {
            let t = k as f32 / 8.0;
            let now = at((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
            follow(pts, &mut grab, &Spot { now, ..down }, most);
        }
        taken.filter(|i| *i != NOTHING)
    }

    #[test]
    fn the_nearest_of_points_close_together_is_taken() {
        // both within a finger's reach: the nearer goes, not the first
        let pts = close();
        for (i, p) in pts.iter().enumerate() {
            for finger in [false, true] {
                let mut now = pts.clone();
                let from = (p.0 + 2.0 / SIZE.0, p.1 - 2.0 / SIZE.1);
                assert_eq!(press(&mut now, from, from, finger, 16), Some(i));
                assert_eq!(now, pts, "a press alone moved point {i}");
            }
        }
        let mut now = pts.clone();
        assert_eq!(press(&mut now, (0.45, 0.48), (0.4, 0.2), true, 16), Some(4));
        assert_eq!(now.len(), 9);
        assert!((now[4].0 - 0.4).abs() < 1e-3 && (now[4].1 - 0.2).abs() < 1e-3, "{now:?}");
    }

    #[test]
    fn a_finger_reaches_further_than_a_pen() {
        let mut pts = vec![(0.0, 0.0), (0.5, 0.5), (1.0, 1.0)];
        let beside = (0.5 + 16.0 / SIZE.0, 0.5);
        assert_eq!(press(&mut pts.clone(), beside, beside, true, 16), Some(1));
        // the pen adds one there
        assert_eq!(press(&mut pts, beside, beside, false, 16), Some(2));
        assert_eq!(pts.len(), 4);
    }

    #[test]
    fn a_point_added_stays_between_its_neighbours_and_a_full_curve_takes_none() {
        let mut pts = vec![(0.0, 0.0), (0.5, 0.5), (1.0, 1.0)];
        assert_eq!(press(&mut pts, (0.25, 0.8), (0.9, 0.9), false, 16), Some(1));
        assert_eq!(pts.len(), 4);
        assert!((pts[1].0 - (0.5 - 1.0 / SIZE.0)).abs() < 1e-4 && (pts[1].1 - 0.9).abs() < 1e-3, "{pts:?}");
        assert_eq!(press(&mut pts.clone(), (0.75, 0.2), (0.7, 0.1), false, 4), None);
        // a press outside the graph, by no point, adds none
        assert_eq!(press(&mut pts, (0.5, -0.1), (0.5, 0.5), false, 16), None);
        assert_eq!(pts.len(), 4);
    }

    #[test]
    fn a_point_pulled_well_off_the_graph_goes_and_an_end_stays() {
        let (inner, far) = (vec![(0.0, 0.0), (0.5, 0.6), (1.0, 1.0)], 60.0 / SIZE.1);
        for finger in [false, true] {
            let mut pts = inner.clone();
            press(&mut pts, (0.5, 0.6), (0.5, 1.0 + far), finger, 16);
            assert_eq!(pts, [(0.0, 0.0), (1.0, 1.0)]);
            // just past the side it is held at the side
            let mut pts = inner.clone();
            press(&mut pts, (0.5, 0.6), (0.5, 1.0 + 0.7 * far), finger, 16);
            assert_eq!(pts, [(0.0, 0.0), (0.5, 1.0), (1.0, 1.0)]);
            // an end moves up and down its side only
            let mut pts = inner.clone();
            press(&mut pts, (0.0, 0.0), (0.4, 0.3), finger, 16);
            assert!(pts.len() == 3 && pts[0].0 == 0.0 && (pts[0].1 - 0.3).abs() < 1e-3, "{pts:?}");
            press(&mut pts, (1.0, 1.0), (1.6, 0.5), finger, 16);
            assert!(pts.len() == 3 && pts[2].0 == 1.0, "{pts:?}");
        }
    }
}
