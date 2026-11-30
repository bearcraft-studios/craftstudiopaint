//! Rulers on a layer (the ruler tool, as measured): a straight ruler, a curve ruler (a smooth
//! curve through the points pressed) and an ellipse figure ruler that strokes started near them
//! follow, and a symmetry ruler whose line every stroke is mirrored (or turned) about.

use crate::geom::Vec2;

/// A ruler, in canvas pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Ruler {
    /// A straight ruler through `a` and `b` (its line runs on past them).
    Line { a: Vec2, b: Vec2 },
    /// A symmetry ruler: its line through `a` and `b`, how many copies of a stroke it makes
    /// (2 at first), mirrored ones among them (line symmetry, on at first) or only turned ones.
    Symmetry { a: Vec2, b: Vec2, lines: u8, mirror: bool },
    /// A curve ruler: a smooth curve passing through each of its points (measured: the spline).
    Curve { points: Vec<Vec2> },
    /// A figure ruler's ellipse: its middle, its half widths across and down, turned by `angle`
    /// radians.
    Ellipse { centre: Vec2, radii: Vec2, angle: f32 },
}

/// How many pieces a curve ruler's span between two points is drawn and followed in, and an
/// ellipse all round.
const SPAN_STEPS: usize = 24;
const ELLIPSE_STEPS: usize = 180;

/// The point `t` (0..1) of the way from `p1` to `p2` on a smooth curve through `p0`, `p1`, `p2`,
/// `p3` (Catmull-Rom).
fn catmull_rom(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let (t2, t3) = (t * t, t * t * t);
    let f = |a: f32, b: f32, c: f32, d: f32| {
        0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3)
    };
    Vec2::new(f(p0.x, p1.x, p2.x, p3.x), f(p0.y, p1.y, p2.y, p3.y))
}

/// The nearest point to `p` on the lines through `path`'s points, and how far it is.
pub fn nearest_on(path: &[Vec2], p: Vec2) -> Option<(Vec2, f32)> {
    if let [only] = path {
        return Some((*only, only.distance(p)));
    }
    path.windows(2)
        .filter_map(|w| {
            let [a, b] = w else { return None };
            let d = *b - *a;
            let l2 = d.x * d.x + d.y * d.y;
            let t = if l2 > 1e-9 { (((p.x - a.x) * d.x + (p.y - a.y) * d.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let q = *a + d * t;
            Some((q, q.distance(p)))
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
}

/// The most copies a symmetry ruler makes.
pub const MAX_LINES: u8 = 20;

/// One copy a symmetry ruler makes of a stroke: mirrored across its line first (or not), then
/// turned about its first point by `turn` radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Copy {
    pub mirror: bool,
    pub turn: f32,
}

impl Ruler {
    /// Its two points (a curve's first and last, an ellipse's middle and the end of its first
    /// half width).
    pub fn ends(&self) -> (Vec2, Vec2) {
        match self {
            Ruler::Line { a, b } | Ruler::Symmetry { a, b, .. } => (*a, *b),
            Ruler::Curve { points } => {
                let first = points.first().copied().unwrap_or(Vec2::ZERO);
                (first, points.last().copied().unwrap_or(first))
            }
            Ruler::Ellipse { centre, radii, angle } => {
                let (s, c) = angle.sin_cos();
                (*centre, *centre + Vec2::new(c, s) * radii.x)
            }
        }
    }

    /// Whether strokes started near it follow it (the symmetry ruler copies them instead).
    pub fn snaps(&self) -> bool {
        !matches!(self, Ruler::Symmetry { .. })
    }

    /// The line it draws and strokes follow, as points (none for straight and symmetry rulers,
    /// whose lines run on without end).
    pub fn path(&self) -> Vec<Vec2> {
        match self {
            Ruler::Curve { points } => {
                let n = points.len();
                let at = |i: isize| points.get(i.clamp(0, n as isize - 1) as usize).copied().unwrap_or(Vec2::ZERO);
                let mut out = Vec::with_capacity(n * SPAN_STEPS + 1);
                for i in 0..n.saturating_sub(1) as isize {
                    for k in 0..SPAN_STEPS {
                        let t = k as f32 / SPAN_STEPS as f32;
                        out.push(catmull_rom(at(i - 1), at(i), at(i + 1), at(i + 2), t));
                    }
                }
                out.extend(points.last().copied());
                out
            }
            Ruler::Ellipse { centre, radii, angle } => {
                let (s, c) = angle.sin_cos();
                (0..=ELLIPSE_STEPS)
                    .map(|k| {
                        let t = std::f32::consts::TAU * k as f32 / ELLIPSE_STEPS as f32;
                        let (x, y) = (radii.x * t.cos(), radii.y * t.sin());
                        *centre + Vec2::new(x * c - y * s, x * s + y * c)
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// The point of what it draws nearest `p`, and how far that is.
    pub fn nearest(&self, p: Vec2) -> (Vec2, f32) {
        match self {
            Ruler::Line { .. } | Ruler::Symmetry { .. } => {
                let q = self.project(p);
                (q, q.distance(p))
            }
            _ => nearest_on(&self.path(), p).unwrap_or((p, f32::INFINITY)),
        }
    }

    /// The same ruler with each of its points moved by `f` (onto the screen, say); an ellipse
    /// moved by its middle and the ends of its two half widths.
    pub fn mapped(&self, f: impl Fn(Vec2) -> Vec2) -> Ruler {
        match self {
            Ruler::Line { a, b } => Ruler::Line { a: f(*a), b: f(*b) },
            Ruler::Symmetry { a, b, lines, mirror } => {
                Ruler::Symmetry { a: f(*a), b: f(*b), lines: *lines, mirror: *mirror }
            }
            Ruler::Curve { points } => Ruler::Curve { points: points.iter().map(|p| f(*p)).collect() },
            Ruler::Ellipse { centre, radii, angle } => {
                let (s, c) = angle.sin_cos();
                let o = f(*centre);
                let ax = f(*centre + Vec2::new(c, s) * radii.x) - o;
                let ay = f(*centre + Vec2::new(-s, c) * radii.y) - o;
                Ruler::Ellipse { centre: o, radii: Vec2::new(ax.length(), ay.length()), angle: ax.y.atan2(ax.x) }
            }
        }
    }

    /// Its line's way (a unit vector; across when its points meet).
    fn way(&self) -> Vec2 {
        let (a, b) = self.ends();
        let d = b - a;
        let l = d.length();
        if l > 1e-6 { d * (1.0 / l) } else { Vec2::new(1.0, 0.0) }
    }

    /// The point of its line nearest `p`.
    pub fn project(&self, p: Vec2) -> Vec2 {
        let (a, _) = self.ends();
        let u = self.way();
        let t = (p.x - a.x) * u.x + (p.y - a.y) * u.y;
        a + u * t
    }

    /// How far `p` is from its line.
    pub fn distance(&self, p: Vec2) -> f32 {
        self.project(p).distance(p)
    }

    /// The copies a symmetry ruler makes of each stroke, the stroke itself first (none for a
    /// straight ruler). With line symmetry, `lines` copies: half of them turned evenly, each with
    /// its mirror image; without, `lines` turns.
    pub fn copies(&self) -> Vec<Copy> {
        let Ruler::Symmetry { lines, mirror, .. } = *self else { return Vec::new() };
        let n = lines.clamp(1, MAX_LINES);
        let tau = std::f32::consts::TAU;
        if mirror {
            let turns = (n / 2).max(1);
            (0..turns)
                .flat_map(|k| {
                    let turn = tau * f32::from(k) / f32::from(turns);
                    [Copy { mirror: false, turn }, Copy { mirror: true, turn }]
                })
                .collect()
        } else {
            (0..n).map(|k| Copy { mirror: false, turn: tau * f32::from(k) / f32::from(n) }).collect()
        }
    }

    /// Where copy `c` puts point `p`, and how it turns a direction at angle `angle` (radians):
    /// the new angle.
    pub fn place(&self, c: Copy, p: Vec2, angle: f32) -> (Vec2, f32) {
        let (a, _) = self.ends();
        let u = self.way();
        let axis = u.y.atan2(u.x);
        let (mut q, mut ang) = (p, angle);
        if c.mirror {
            q = self.project(p) * 2.0 - p;
            ang = 2.0 * axis - angle;
        }
        let (sin, cos) = c.turn.sin_cos();
        let d = q - a;
        (a + Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos), ang + c.turn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_ruler_takes_points_onto_its_line() {
        let r = Ruler::Line { a: Vec2::new(0.0, 0.0), b: Vec2::new(100.0, 100.0) };
        let p = r.project(Vec2::new(100.0, 0.0));
        assert!(p.distance(Vec2::new(50.0, 50.0)) < 1e-4);
        assert!((r.distance(Vec2::new(100.0, 0.0)) - 70.710_68).abs() < 1e-3);
        // beyond its ends too
        assert!(r.project(Vec2::new(300.0, 300.0)).distance(Vec2::new(300.0, 300.0)) < 1e-3);
        assert!(r.copies().is_empty());
        // points that meet still make a line
        let flat = Ruler::Line { a: Vec2::new(5.0, 5.0), b: Vec2::new(5.0, 5.0) };
        assert!(flat.project(Vec2::new(9.0, 9.0)).distance(Vec2::new(9.0, 5.0)) < 1e-4);
    }

    #[test]
    fn a_curve_ruler_passes_through_its_points_and_points_are_taken_onto_it() {
        let pts = vec![Vec2::new(0.0, 0.0), Vec2::new(100.0, 80.0), Vec2::new(200.0, 0.0), Vec2::new(300.0, 80.0)];
        let r = Ruler::Curve { points: pts.clone() };
        let path = r.path();
        for p in &pts {
            assert!(path.iter().any(|q| q.distance(*p) < 1e-3), "through {p:?}");
        }
        // smooth: between the first two points it bows (not a straight piece)
        let mid = path[SPAN_STEPS / 2];
        let straight = Vec2::new(50.0, 40.0);
        assert!(mid.distance(straight) > 1.0);
        let (q, d) = r.nearest(Vec2::new(100.0, 95.0));
        assert!((d - 15.0).abs() < 1.0 && q.distance(Vec2::new(100.0, 80.0)) < 1.0);
        assert!(r.snaps() && r.copies().is_empty());
        let (a, b) = r.ends();
        assert_eq!((a, b), (pts[0], pts[3]));
    }

    #[test]
    fn an_ellipse_ruler_goes_round_its_middle_and_maps_onto_the_screen() {
        let r = Ruler::Ellipse { centre: Vec2::new(100.0, 100.0), radii: Vec2::new(60.0, 30.0), angle: 0.0 };
        let (q, d) = r.nearest(Vec2::new(100.0, 40.0));
        assert!(q.distance(Vec2::new(100.0, 70.0)) < 0.5 && (d - 30.0).abs() < 0.5);
        let (q, _) = r.nearest(Vec2::new(200.0, 100.0));
        assert!(q.distance(Vec2::new(160.0, 100.0)) < 0.5);
        // turned a quarter, its long side down
        let turned = Ruler::Ellipse {
            centre: Vec2::new(100.0, 100.0),
            radii: Vec2::new(60.0, 30.0),
            angle: std::f32::consts::FRAC_PI_2,
        };
        let (q, _) = turned.nearest(Vec2::new(100.0, 200.0));
        assert!(q.distance(Vec2::new(100.0, 160.0)) < 0.5);
        // doubled on the screen: twice the size
        if let Ruler::Ellipse { centre, radii, .. } = r.mapped(|p| p * 2.0) {
            assert!(centre.distance(Vec2::new(200.0, 200.0)) < 1e-3 && (radii.x - 120.0).abs() < 1e-3);
        }
    }

    #[test]
    fn a_symmetry_ruler_mirrors_and_turns_strokes() {
        // the measured one: two lines, line symmetry, a line straight down
        let r = Ruler::Symmetry { a: Vec2::new(100.0, 0.0), b: Vec2::new(100.0, 50.0), lines: 2, mirror: true };
        let c = r.copies();
        assert_eq!(c.len(), 2);
        let (q, ang) = r.place(c[1], Vec2::new(80.0, 30.0), 0.3);
        assert!(q.distance(Vec2::new(120.0, 30.0)) < 1e-3);
        // a direction mirrored across a line straight down: π − θ
        assert!((ang - (std::f32::consts::PI - 0.3)).abs() < 1e-4);
        assert_eq!(r.place(c[0], Vec2::new(80.0, 30.0), 0.3), (Vec2::new(80.0, 30.0), 0.3));
        // six lines with symmetry: three turns, each with its mirror; without: six turns
        let (a, b) = r.ends();
        let six = Ruler::Symmetry { a, b, lines: 6, mirror: true };
        assert_eq!(six.copies().len(), 6);
        assert_eq!(six.copies().iter().filter(|c| c.mirror).count(), 3);
        let turns = Ruler::Symmetry { a, b, lines: 6, mirror: false };
        let (q, _) = turns.place(turns.copies()[3], Vec2::new(110.0, 0.0), 0.0);
        assert!(q.distance(Vec2::new(90.0, 0.0)) < 1e-3);
    }
}
