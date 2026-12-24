//! Rulers on a layer (the ruler tool, as measured): a straight ruler, curve rulers (a smooth
//! curve through the points pressed, straight pieces between them, or cubic Bézier pieces between
//! anchors with handles) and figure rulers (an ellipse, a rectangle or a polygon inscribed in a
//! box and turned) that strokes started near them follow; a symmetry ruler whose line every
//! stroke is mirrored (or turned) about; and a perspective ruler: one to three vanishing points, a
//! stroke anywhere on its layer running toward the one its first heading is nearest (or, with one
//! point, across or down; with two, down).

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
    /// A curve ruler of straight pieces through its points (measured: the polyline).
    Polyline { points: Vec<Vec2> },
    /// A cubic Bézier curve ruler: each anchor with its handle (where its press was dragged to);
    /// the curve leaves an anchor toward its handle and comes into it from the handle mirrored
    /// (measured).
    Bezier { anchors: Vec<(Vec2, Vec2)> },
    /// A quadratic Bézier curve ruler: its first point an anchor, each later one a control
    /// point; the curve runs through the middle of each two neighbouring control points and ends
    /// at the last point (measured).
    Quadratic { points: Vec<Vec2> },
    /// A figure ruler's rectangle (`corners` 4, `rect`) or polygon (a corner at the top, stretched
    /// to its box: measured), its middle and half sizes, turned by `angle` radians.
    Polygon { centre: Vec2, radii: Vec2, angle: f32, corners: u8, rect: bool },
    /// A perspective ruler: its vanishing points (one to three; the first two on the eye level),
    /// its guides, each a point the line from its vanishing point runs through, and its switches.
    Perspective { points: Vec<Vec2>, guides: Vec<(u8, Vec2)>, flags: PerspectiveFlags },
    /// A parallel line special ruler: every stroke on its layer runs the way of the line from `a`
    /// to `b` (either sense), wherever it starts.
    Parallel { a: Vec2, b: Vec2 },
    /// A parallel curve special ruler: its points, made into a curve as `curve` says
    /// ([`CURVE_STRAIGHT`], [`CURVE_SPLINE`] or [`CURVE_QUADRATIC`]); a stroke runs along the curve
    /// offset to where it starts.
    ParallelCurve { points: Vec<Vec2>, curve: u8 },
    /// A radial line special ruler: every stroke runs along the line through its start and
    /// `centre`.
    Radial { centre: Vec2 },
    /// A radial curve special ruler: its centre and curve; a stroke runs along the curve turned
    /// about the centre to meet its start.
    RadialCurve { centre: Vec2, points: Vec<Vec2>, curve: u8 },
    /// A concentric circle special ruler: its middle, half widths and turn (radians); a stroke runs
    /// along the ellipse of the same shape through its start.
    Concentric { centre: Vec2, radii: Vec2, angle: f32 },
    /// A guide: a line across (or down) through `at`; a stroke started near it keeps to it.
    Guide { at: Vec2, across: bool },
}

/// A perspective ruler's vanishing point's switches: whether strokes may run toward it (on for a
/// new point), whether it is fixed in place, and its way when it is at infinity (radians: every
/// stroke toward it runs that way, wherever it starts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointFlags {
    pub snap: bool,
    pub fixed: bool,
    pub infinite: Option<f32>,
}

impl Default for PointFlags {
    fn default() -> PointFlags {
        PointFlags { snap: true, fixed: false, infinite: None }
    }
}

/// A perspective ruler's switches: each of its points' (a point without its own as a new one's),
/// whether strokes may run along the eye level (one point) and square to it (one or two points),
/// whether its eye level is fixed (off for a new ruler), and its type: how many of its first points
/// make it a one-, two- or three-point ruler (0: all its points, up to three); points past the type
/// are extra points (Add vanishing point), which don't change it.
#[derive(Clone, Debug, PartialEq)]
pub struct PerspectiveFlags {
    pub points: Vec<PointFlags>,
    pub level: bool,
    pub upright: bool,
    pub level_fixed: bool,
    pub kind: u8,
}

impl Default for PerspectiveFlags {
    fn default() -> PerspectiveFlags {
        PerspectiveFlags { points: Vec::new(), level: true, upright: true, level_fixed: false, kind: 0 }
    }
}

impl PerspectiveFlags {
    /// A new ruler's switches for `n` points, all of them its type's.
    fn of(n: usize) -> PerspectiveFlags {
        PerspectiveFlags { points: vec![PointFlags::default(); n], kind: n.min(3) as u8, ..PerspectiveFlags::default() }
    }
}

/// The turn either way from the line toward the ruler's move handle that an extra vanishing
/// point's two guides take (degrees).
const EXTRA_GUIDE_TURN: f32 = 10.0;

/// How near level (degrees) an eye level counts as level for Horizontalize eye level (ours: the
/// places are single floats, a turned level line comes back a few millionths of a degree off).
const LEVEL_ENOUGH: f32 = 1e-4;

/// How a special ruler's points make its curve: straight pieces, a spline through them, or
/// quadratic Bézier pieces (the curve ruler's first three ways).
pub const CURVE_STRAIGHT: u8 = 0;
pub const CURVE_SPLINE: u8 = 1;
pub const CURVE_QUADRATIC: u8 = 2;
/// How far past a curve's ends its straight run-on reaches for a stroke following it (endless,
/// in effect).
const RUN_ON_FAR: f32 = 1.0e5;
/// The widest turn one piece of a parallel curve's round join takes, and the points each piece
/// is drawn with.
const JOIN_STEP: f32 = std::f32::consts::PI / 6.0;
const JOIN_SAMPLES: usize = 6;

/// The curve through special ruler points as `curve` says.
pub fn special_curve_path(points: &[Vec2], curve: u8) -> Vec<Vec2> {
    match curve {
        CURVE_STRAIGHT => points.to_vec(),
        CURVE_QUADRATIC => quadratic_path(points),
        _ => spline_path(points),
    }
}

/// The smooth curve through `points` (see [`Ruler::Curve`]).
fn spline_path(points: &[Vec2]) -> Vec<Vec2> {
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

fn unit(v: Vec2) -> Option<Vec2> {
    let l = v.length();
    (l > 1e-6).then(|| v * (1.0 / l))
}

/// `path` without points repeated one after another.
fn without_repeats(path: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::with_capacity(path.len());
    for p in path {
        if out.last().is_none_or(|q| q.distance(*p) > 1e-6) {
            out.push(*p);
        }
    }
    out
}

/// The ways a path leaves its first point and comes into its last.
fn end_ways(path: &[Vec2]) -> Option<(Vec2, Vec2)> {
    let first = path.windows(2).find_map(|w| unit(*w.get(1)? - *w.first()?))?;
    let last = path.windows(2).rev().find_map(|w| unit(*w.get(1)? - *w.first()?))?;
    Some((first, last))
}

/// `path` run on straight by `by` past both its ends.
fn run_on(path: &[Vec2], by: f32) -> Option<Vec<Vec2>> {
    let (d0, d1) = end_ways(path)?;
    let (first, last) = (*path.first()?, *path.last()?);
    let mut out = Vec::with_capacity(path.len() + 2);
    out.push(first - d0 * by);
    out.extend_from_slice(path);
    out.push(last + d1 * by);
    Some(out)
}

/// The line a stroke from `s` follows on a parallel curve whose points' box measures `extent`
/// (width + height) and whose curve is `path`: the curve run on straight by `extent` past both
/// ends, offset along its normals by how far `s` is from it (signed by its side), its outer turns
/// joined by round arcs in pieces of at most 30°, its inner ones where the offset pieces meet;
/// then run on without end.
pub fn parallel_curve_guide(path: &[Vec2], extent: f32, s: Vec2) -> Option<Vec<Vec2>> {
    let pts = without_repeats(path);
    let run = run_on(&pts, extent)?;
    let segs: Vec<(Vec2, Vec2, Vec2)> = run
        .windows(2)
        .filter_map(|w| {
            let (a, b) = (*w.first()?, *w.get(1)?);
            Some((a, b, unit(b - a)?))
        })
        .collect();
    // the nearest point of the run-on curve, and which side `s` is on
    let mut best = (f32::INFINITY, 0.0f32);
    for (a, b, d) in &segs {
        let len = a.distance(*b);
        let t = (s - *a).dot(*d).clamp(0.0, len);
        let q = *a + *d * t;
        let dist = q.distance(s);
        if dist < best.0 {
            best = (dist, if d.cross(s - q) >= 0.0 { dist } else { -dist });
        }
    }
    let off = best.1;
    let normal = |d: Vec2| Vec2::new(-d.y, d.x) * off;
    let dir = |t: f32| Vec2::new(t.cos(), t.sin());
    let mut out = Vec::with_capacity(segs.len() * 2);
    for (i, (a, b, d)) in segs.iter().enumerate() {
        let n = normal(*d);
        if i == 0 {
            out.push(*a + n);
        }
        let Some((_, _, d2)) = segs.get(i + 1) else {
            out.push(*b + n);
            break;
        };
        let (cross, dot) = (d.cross(*d2), d.dot(*d2));
        let turn = cross.atan2(dot);
        let n2 = normal(*d2);
        if turn.abs() < 1e-6 || off.abs() < 1e-6 {
            out.push(*b + n);
        } else if cross * off < 0.0 {
            // the outer side: a round join about the corner
            out.push(*b + n);
            let pieces = (turn.abs() / JOIN_STEP).ceil().max(1.0);
            let step = turn / pieces;
            let r = off.abs();
            let start = n.y.atan2(n.x);
            for k in 0..pieces as usize {
                let t0 = start + step * k as f32;
                let (p0, p2) = (*b + dir(t0) * r, *b + dir(t0 + step) * r);
                let c = *b + dir(t0 + step * 0.5) * (r / (step * 0.5).cos());
                for j in 1..=JOIN_SAMPLES {
                    let t = j as f32 / JOIN_SAMPLES as f32;
                    let u = 1.0 - t;
                    out.push(p0 * (u * u) + c * (2.0 * u * t) + p2 * (t * t));
                }
            }
        } else {
            // the inner side: where the two offset pieces meet
            let next = *b + n2;
            match Ruler::meeting(*a + n, *b + n, next, next + *d2) {
                Some(m) if turn.abs() < 150f32.to_radians() => out.push(m),
                _ => out.extend([*b + n, next]),
            }
        }
    }
    let (d0, d1) = (segs.first()?.2, segs.last()?.2);
    let (first, last) = (*out.first()?, *out.last()?);
    out.insert(0, first - d0 * RUN_ON_FAR);
    out.push(last + d1 * RUN_ON_FAR);
    Some(out)
}

/// The line a stroke from `s` follows on a radial curve about `centre` whose curve is `path`:
/// the curve turned about the centre (never scaled) so that its first point as far from the
/// centre as `s` (between two of its points, or on its straight run-on past the end) lands on
/// `s`; run on straight past both ends. None from the centre itself.
pub fn radial_curve_guide(centre: Vec2, path: &[Vec2], s: Vec2) -> Option<Vec<Vec2>> {
    let pts = without_repeats(path);
    let r = s.distance(centre);
    if r < 1e-8 {
        return None;
    }
    let (d0, d1) = end_ways(&pts)?;
    let (first, last) = (*pts.first()?, *pts.last()?);
    let radius = |p: Vec2| p.distance(centre);
    let mut q = (radius(first) - r).abs().lt(&1e-6).then_some(first);
    if q.is_none() {
        q = pts.windows(2).find_map(|w| {
            let (a, b) = (*w.first()?, *w.get(1)?);
            let (r1, r2) = (radius(a), radius(b));
            ((r1 - r) * (r2 - r) <= 0.0 && (r2 - r1).abs() > 1e-9).then(|| a + (b - a) * ((r - r1) / (r2 - r1)))
        });
    }
    if q.is_none() {
        // on the straight run-on past the end, as far from the centre as `s`
        let v = last - centre;
        let bq = d1.dot(v);
        let disc = bq * bq - (v.dot(v) - r * r);
        if disc >= 0.0 {
            let t = -bq + disc.sqrt();
            q = (t >= 0.0).then(|| last + d1 * t);
        }
    }
    let q =
        q.or_else(|| pts.iter().copied().min_by(|a, b| (radius(*a) - r).abs().total_cmp(&(radius(*b) - r).abs())))?;
    let (qv, sv) = (q - centre, s - centre);
    let turn = sv.y.atan2(sv.x) - qv.y.atan2(qv.x);
    let (sn, cs) = turn.sin_cos();
    let rot = |p: Vec2| {
        let v = p - centre;
        centre + Vec2::new(v.x * cs - v.y * sn, v.x * sn + v.y * cs)
    };
    let mut out = Vec::with_capacity(pts.len() + 2);
    out.push(rot(first - d0 * RUN_ON_FAR));
    out.extend(pts.iter().map(|p| rot(*p)));
    out.push(rot(last + d1 * RUN_ON_FAR));
    Some(out)
}

/// The most corners a polygon figure ruler takes, and the fewest.
pub const MAX_CORNERS: u8 = 64;
pub const MIN_CORNERS: u8 = 3;
/// A polygon figure ruler's corners at first (measured).
pub const DEFAULT_CORNERS: u8 = 6;
/// How far right of a one-point perspective's vanishing point its upright line stands (measured).
const ONE_POINT_UPRIGHT: f32 = 100.0;

/// How many pieces a curve ruler's span between two points is drawn and followed in, and an
/// ellipse all round.
/// The cosine of the sharpest turn between two pieces of a path that still draws a smooth curve (20
/// degrees).
const SMOOTH_TURN: f32 = 0.94;
const SPAN_STEPS: usize = 24;
const ELLIPSE_STEPS: usize = 180;

/// The line through quadratic Bézier points (see [`Ruler::Quadratic`]): from the first point,
/// each control point bending the piece to the middle between it and the next (the last piece
/// ending at the last point); two points make a straight line.
pub fn quadratic_path(points: &[Vec2]) -> Vec<Vec2> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(n * SPAN_STEPS + 1);
    let mut start = points.first().copied().unwrap_or(Vec2::ZERO);
    for i in 1..n - 1 {
        let (Some(c), Some(next)) = (points.get(i).copied(), points.get(i + 1).copied()) else { break };
        let end = if i == n - 2 { next } else { (c + next) * 0.5 };
        for k in 0..SPAN_STEPS {
            let t = k as f32 / SPAN_STEPS as f32;
            let u = 1.0 - t;
            out.push(start * (u * u) + c * (2.0 * u * t) + end * (t * t));
        }
        start = end;
    }
    out.push(start);
    out
}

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
    /// Its two points (a curve's first and last, an ellipse's or polygon's middle and the end of
    /// its first half width, a perspective's first two vanishing points).
    pub fn ends(&self) -> (Vec2, Vec2) {
        match self {
            Ruler::Line { a, b } | Ruler::Symmetry { a, b, .. } => (*a, *b),
            Ruler::Curve { points } | Ruler::Polyline { points } | Ruler::Quadratic { points } => {
                let first = points.first().copied().unwrap_or(Vec2::ZERO);
                (first, points.last().copied().unwrap_or(first))
            }
            Ruler::Bezier { anchors } => {
                let first = anchors.first().map_or(Vec2::ZERO, |a| a.0);
                (first, anchors.last().map_or(first, |a| a.0))
            }
            Ruler::Ellipse { centre, radii, angle } | Ruler::Polygon { centre, radii, angle, .. } => {
                let (s, c) = angle.sin_cos();
                (*centre, *centre + Vec2::new(c, s) * radii.x)
            }
            Ruler::Perspective { points, .. } => {
                let first = points.first().copied().unwrap_or(Vec2::ZERO);
                (first, points.get(1).copied().unwrap_or(first + Vec2::new(1.0, 0.0)))
            }
            Ruler::Parallel { a, b } => (*a, *b),
            Ruler::ParallelCurve { points, .. } => {
                let first = points.first().copied().unwrap_or(Vec2::ZERO);
                (first, points.last().copied().unwrap_or(first))
            }
            Ruler::Radial { centre } => (*centre, *centre + Vec2::new(1.0, 0.0)),
            Ruler::RadialCurve { centre, points, .. } => (*centre, points.first().copied().unwrap_or(*centre)),
            Ruler::Concentric { centre, radii, angle } => {
                let (s, c) = angle.sin_cos();
                (*centre, *centre + Vec2::new(c, s) * radii.x)
            }
            Ruler::Guide { at, across } => (*at, *at + if *across { Vec2::new(1.0, 0.0) } else { Vec2::new(0.0, 1.0) }),
        }
    }

    /// Whether strokes started near it follow it (the symmetry ruler copies them instead; a
    /// perspective ruler takes every stroke on its layer its own way: see
    /// [`Ruler::perspective_ways`]; special rulers and guides take strokes by their own rules:
    /// see [`Ruler::special_rank`]).
    pub fn snaps(&self) -> bool {
        matches!(
            self,
            Ruler::Line { .. }
                | Ruler::Curve { .. }
                | Ruler::Ellipse { .. }
                | Ruler::Polyline { .. }
                | Ruler::Bezier { .. }
                | Ruler::Quadratic { .. }
                | Ruler::Polygon { .. }
        )
    }

    /// A special ruler's place in the order strokes try them (parallel line, parallel curve,
    /// radial line, radial curve, concentric circle: the first of these on the layer takes every
    /// stroke, however far it starts); none for other rulers.
    pub fn special_rank(&self) -> Option<u8> {
        match self {
            Ruler::Parallel { .. } => Some(0),
            Ruler::ParallelCurve { .. } => Some(1),
            Ruler::Radial { .. } => Some(2),
            Ruler::RadialCurve { .. } => Some(3),
            Ruler::Concentric { .. } => Some(4),
            _ => None,
        }
    }

    /// The line (or curve) a stroke starting at `s` follows on a special ruler: a parallel line
    /// through `s`; the line through `s` and a radial ruler's centre; the ellipse through `s` of
    /// a concentric ruler's shape and turn about its middle; a parallel curve's offset curve, a
    /// radial curve's turned curve (see [`parallel_curve_guide`], [`radial_curve_guide`]); a
    /// guide's own line. None for other rulers, and from a radial ruler's centre.
    pub fn special_guide(&self, s: Vec2) -> Option<Ruler> {
        match self {
            Ruler::Parallel { .. } => Some(Ruler::Line { a: s, b: s + self.way() }),
            Ruler::Radial { centre } => (centre.distance(s) > 1e-6).then_some(Ruler::Line { a: s, b: *centre }),
            Ruler::Concentric { centre, radii, angle } => {
                let (sn, cs) = angle.sin_cos();
                let d = s - *centre;
                let (u, v) = (d.x * cs + d.y * sn, -d.x * sn + d.y * cs);
                let (rx, ry) = (radii.x.max(1e-8), radii.y.max(1e-8));
                let k = ((u / rx).powi(2) + (v / ry).powi(2)).sqrt();
                Some(Ruler::Ellipse { centre: *centre, radii: Vec2::new(rx * k, ry * k), angle: *angle })
            }
            Ruler::ParallelCurve { points, curve } => {
                let (x0, x1, y0, y1) =
                    points.iter().fold((f32::MAX, f32::MIN, f32::MAX, f32::MIN), |(a, b, c, d), p| {
                        (a.min(p.x), b.max(p.x), c.min(p.y), d.max(p.y))
                    });
                let extent = (x1 - x0) + (y1 - y0);
                let points = parallel_curve_guide(&special_curve_path(points, *curve), extent, s)?;
                Some(Ruler::Polyline { points })
            }
            Ruler::RadialCurve { centre, points, curve } => {
                let points = radial_curve_guide(*centre, &special_curve_path(points, *curve), s)?;
                Some(Ruler::Polyline { points })
            }
            Ruler::Guide { .. } => Some(Ruler::Line { a: self.ends().0, b: self.ends().1 }),
            _ => None,
        }
    }

    /// A perspective ruler of `points` vanishing points as the Create Perspective Ruler dialog
    /// makes it on a `width` × `height` canvas (measured on 1600 × 1200): one point at the middle
    /// with guides 45° down either side; two at the left and right edges on the eye level across
    /// the middle, their guides crossing a quarter of the width above and below the middle; three
    /// adds one a width above the middle, its guides through the left and right edges a quarter
    /// of the width under the eye level.
    pub fn perspective(points: u8, width: u32, height: u32) -> Ruler {
        let (w, h) = (width as f32, height as f32);
        let mid = Vec2::new(w / 2.0, h / 2.0);
        let q = w / 4.0;
        let (points, guides) = match points {
            1 => (vec![mid], vec![(0, mid + Vec2::new(-q, q)), (0, mid + Vec2::new(q, q))]),
            2 => (
                vec![Vec2::new(0.0, mid.y), Vec2::new(w, mid.y)],
                vec![
                    (0, mid + Vec2::new(0.0, -q)),
                    (0, mid + Vec2::new(0.0, q)),
                    (1, mid + Vec2::new(0.0, -q)),
                    (1, mid + Vec2::new(0.0, q)),
                ],
            ),
            _ => (
                vec![Vec2::new(0.0, mid.y), Vec2::new(w, mid.y), Vec2::new(mid.x, mid.y - w)],
                vec![
                    (0, mid + Vec2::new(0.0, -q)),
                    (0, mid + Vec2::new(0.0, q)),
                    (1, mid + Vec2::new(0.0, -q)),
                    (1, mid + Vec2::new(0.0, q)),
                    (2, Vec2::new(0.0, mid.y + q)),
                    (2, Vec2::new(w, mid.y + q)),
                ],
            ),
        };
        let flags = PerspectiveFlags::of(points.len());
        Ruler::Perspective { points, guides, flags }
    }

    /// A perspective ruler of `points` and `guides` with every switch as a new one has it (its
    /// type as many of the points as it can take, up to three).
    pub fn new_perspective(points: Vec<Vec2>, guides: Vec<(u8, Vec2)>) -> Ruler {
        let flags = PerspectiveFlags::of(points.len());
        Ruler::Perspective { points, guides, flags }
    }

    /// A perspective ruler's type: one, two or three (its first points); its points past that are
    /// extra points. None for other rulers.
    pub fn perspective_type(&self) -> usize {
        match self {
            Ruler::Perspective { points, flags, .. } => {
                let n = points.len().min(3);
                if flags.kind == 0 { n } else { usize::from(flags.kind).min(n) }
            }
            _ => 0,
        }
    }

    /// The same perspective ruler with an extra vanishing point at `at` (Add vanishing point: its
    /// type unchanged), appended after its points, snapping as a new point does, with two guides
    /// from it toward `toward` (the ruler's move handle) turned 10° one way and then the other.
    pub fn with_extra_point(&self, at: Vec2, toward: Vec2) -> Ruler {
        let mut out = self.clone();
        let kind = self.perspective_type() as u8;
        let Ruler::Perspective { points, guides, flags } = &mut out else { return out };
        let Ok(k) = u8::try_from(points.len()) else { return self.clone() };
        flags.kind = kind;
        flags.points.resize(points.len(), PointFlags::default());
        points.push(at);
        flags.points.push(PointFlags::default());
        let d = toward - at;
        for turn in [EXTRA_GUIDE_TURN, -EXTRA_GUIDE_TURN] {
            let (s, c) = turn.to_radians().sin_cos();
            guides.push((k, at + Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c)));
        }
        out
    }

    /// The vanishing point where the lines through `a0`–`a1` and `b0`–`b1` meet (none for lines
    /// running alike).
    pub fn meeting(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> Option<Vec2> {
        let (d, e) = (a1 - a0, b1 - b0);
        let den = d.x * e.y - d.y * e.x;
        if den.abs() < 1e-6 * d.length().max(1e-6) * e.length().max(1e-6) {
            return None;
        }
        let t = ((b0.x - a0.x) * e.y - (b0.y - a0.y) * e.x) / den;
        let p = a0 + d * t;
        (p.x.is_finite() && p.y.is_finite()).then_some(p)
    }

    /// The ways a stroke from `p` may run on a perspective ruler, every snap toggle on (see
    /// [`Ruler::perspective_ways_with`]).
    pub fn perspective_ways(&self, p: Vec2) -> Vec<Vec2> {
        self.perspective_ways_with(p, [true; 3])
    }

    /// The ways a stroke from `p` may run on a perspective ruler: toward each vanishing point
    /// whose snap is on (a point at infinity: along its fixed way), then square to the eye level
    /// with one or two points, then along it with one, each only while its switch is on; the
    /// stroke tool's `toggles` let each through too (one point: the point, the eye level, the
    /// upright; two: each point, the upright; three: each point); extra points past the ruler's
    /// type count whatever the toggles say. Unit vectors.
    pub fn perspective_ways_with(&self, p: Vec2, toggles: [bool; 3]) -> Vec<Vec2> {
        let kind = self.perspective_type();
        let Ruler::Perspective { points, flags, .. } = self else { return Vec::new() };
        let toggle = |i: usize| toggles.get(i).copied().unwrap_or(true);
        let mut out: Vec<Vec2> = Vec::new();
        for (i, vp) in points.iter().enumerate() {
            let f = flags.points.get(i).copied().unwrap_or_default();
            if !f.snap || (i < kind && !toggle(i)) {
                continue;
            }
            match f.infinite {
                Some(a) => out.push(Vec2::new(a.cos(), a.sin())),
                None => out.extend(unit(*vp - p)),
            }
        }
        let level = self.eye_level().map_or(Vec2::new(1.0, 0.0), |(_, u)| u);
        let up = Vec2::new(-level.y, level.x);
        if matches!(kind, 1 | 2) && flags.upright && toggle(2) {
            out.push(up);
        }
        if kind == 1 && flags.level && toggle(1) {
            out.push(level);
        }
        out
    }

    /// The way of [`Ruler::perspective_ways_with`] from `p` nearest heading `h` (a unit vector,
    /// either sense alike); of equally near ways, the earlier.
    pub fn perspective_way_with(&self, p: Vec2, h: Vec2, toggles: [bool; 3]) -> Option<Vec2> {
        let mut best: Option<(f32, Vec2)> = None;
        for w in self.perspective_ways_with(p, toggles) {
            let near = (w.x * h.x + w.y * h.y).abs();
            if best.is_none_or(|(b, _)| near > b) {
                best = Some((near, w));
            }
        }
        best.map(|(_, w)| w)
    }

    /// [`Ruler::perspective_way_with`] with every toggle on.
    pub fn perspective_way(&self, p: Vec2, h: Vec2) -> Option<Vec2> {
        self.perspective_way_with(p, h, [true; 3])
    }

    /// A perspective ruler's eye level: a point on it and its way (across through the first
    /// point of a one-point ruler, extra points or not; through the first two with more).
    pub fn eye_level(&self) -> Option<(Vec2, Vec2)> {
        let Ruler::Perspective { points, .. } = self else { return None };
        let a = *points.first()?;
        let way = match points.get(1) {
            Some(b) if self.perspective_type() > 1 && b.distance(a) > 1e-3 => (*b - a) * (1.0 / b.distance(a)),
            _ => Vec2::new(1.0, 0.0),
        };
        Some((a, way))
    }

    /// A perspective ruler's upright line, square to the eye level (measured: 100 px right of a
    /// single point; halfway between two; none with three), by its type: a point on it and its
    /// way.
    pub fn upright(&self) -> Option<(Vec2, Vec2)> {
        let Ruler::Perspective { points, .. } = self else { return None };
        let (_, level) = self.eye_level()?;
        let up = Vec2::new(-level.y, level.x);
        match (self.perspective_type(), points.as_slice()) {
            (1, [a, ..]) => Some((*a + level * ONE_POINT_UPRIGHT, up)),
            (2, [a, b, ..]) => Some(((*a + *b) * 0.5, up)),
            _ => None,
        }
    }

    /// A perspective ruler's vanishing point `k`'s switches (none for other rulers or past its
    /// points).
    pub fn point_flags(&self, k: usize) -> Option<PointFlags> {
        let Ruler::Perspective { points, flags, .. } = self else { return None };
        (k < points.len()).then(|| flags.points.get(k).copied().unwrap_or_default())
    }

    /// The same perspective ruler with vanishing point `k`'s switches set by `f`.
    pub fn with_point_flags(&self, k: usize, f: impl FnOnce(&mut PointFlags)) -> Ruler {
        let mut out = self.clone();
        if let Ruler::Perspective { points, flags, .. } = &mut out
            && k < points.len()
        {
            if flags.points.len() < points.len() {
                flags.points.resize(points.len(), PointFlags::default());
            }
            if let Some(slot) = flags.points.get_mut(k) {
                f(slot);
            }
        }
        out
    }

    /// The same perspective ruler with its eye-level and upright ways' switches set.
    pub fn with_extra_ways(&self, level: bool, upright: bool) -> Ruler {
        let mut out = self.clone();
        if let Ruler::Perspective { flags, .. } = &mut out {
            flags.level = level;
            flags.upright = upright;
        }
        out
    }

    /// The fixed way vanishing point `k` takes when sent to infinity (radians): its first
    /// guide's way when it has one; otherwise the second point the eye level's way and the third
    /// that square to it (the first, the eye level's way too); with the eye level fixed a point on
    /// it takes the eye level's way.
    pub fn infinite_way(&self, k: usize) -> Option<f32> {
        let Ruler::Perspective { points, guides, .. } = self else { return None };
        let vp = *points.get(k)?;
        let (_, level) = self.eye_level()?;
        let a = level.y.atan2(level.x);
        // with the eye level fixed a point on it runs along it, guides or not
        if self.level_fixed() && k < self.level_points() {
            return Some(a);
        }
        if let Some(d) = guides.iter().find(|(i, _)| usize::from(*i) == k).and_then(|(_, g)| unit(*g - vp)) {
            return Some(d.y.atan2(d.x));
        }
        Some(if k == 2 { a + std::f32::consts::FRAC_PI_2 } else { a })
    }

    /// How many of a perspective ruler's vanishing points lie on its eye level: the first, and the
    /// second when it is a two- or three-point ruler (an extra point never).
    pub fn level_points(&self) -> usize {
        match self {
            Ruler::Perspective { points, .. } if self.perspective_type() > 1 => points.len().min(2),
            Ruler::Perspective { points, .. } => points.len().min(1),
            _ => 0,
        }
    }

    /// Whether a perspective ruler's eye level is fixed (Fix eye level).
    pub fn level_fixed(&self) -> bool {
        matches!(self, Ruler::Perspective { flags, .. } if flags.level_fixed)
    }

    /// The same perspective ruler with its eye level fixed or freed.
    pub fn with_level_fixed(&self, on: bool) -> Ruler {
        let mut out = self.clone();
        if let Ruler::Perspective { flags, .. } = &mut out {
            flags.level_fixed = on;
        }
        out
    }

    /// Where a perspective ruler's eye level handle sits: where the upright line crosses the eye
    /// level, or halfway between the first two points with three.
    pub fn level_handle(&self) -> Option<Vec2> {
        let Ruler::Perspective { points, .. } = self else { return None };
        self.upright().map(|(o, _)| o).or_else(|| match points.as_slice() {
            [a, b, ..] => Some((*a + *b) * 0.5),
            _ => None,
        })
    }

    /// Where vanishing point `k` goes when dragged to `to`: with the eye level fixed a point on it
    /// slides along it (`to` taken square onto it), else `to` itself.
    pub fn point_drag_to(&self, k: usize, to: Vec2) -> Vec2 {
        let (Ruler::Perspective { points, .. }, Some((_, way))) = (self, self.eye_level()) else { return to };
        match points.get(k) {
            Some(p) if self.level_fixed() && k < self.level_points() => {
                let d = to - *p;
                *p + way * (d.x * way.x + d.y * way.y)
            }
            _ => to,
        }
    }

    /// The same perspective ruler turned so its eye level lies level (Horizontalize eye level):
    /// the points on the eye level turned by the least angle about its handle (either sense of the
    /// line alike); a point at infinity turns its guides and way with it, another point's guides
    /// stay where they are; the other points stay. Itself when the eye level is level already.
    pub fn horizontalized(&self) -> Ruler {
        let (Some((_, way)), Some(pivot)) = (self.eye_level(), self.level_handle()) else { return self.clone() };
        let now = way.y.atan2(way.x).to_degrees();
        let turn = (90.0 - now).rem_euclid(180.0) - 90.0;
        if turn.abs() < LEVEL_ENOUGH {
            return self.clone();
        }
        let (sin, cos) = turn.to_radians().sin_cos();
        let spin = |q: Vec2| {
            let d = q - pivot;
            pivot + Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos)
        };
        let on_level = self.level_points();
        let mut out = self.clone();
        let Ruler::Perspective { points, guides, flags } = &mut out else { return out };
        for (k, p) in points.iter_mut().enumerate().take(on_level) {
            *p = spin(*p);
            if let Some(a) = flags.points.get_mut(k).and_then(|f| f.infinite.as_mut()) {
                *a += turn.to_radians();
                for (i, g) in guides.iter_mut() {
                    if usize::from(*i) == k {
                        *g = spin(*g);
                    }
                }
            }
        }
        out
    }

    /// The same perspective ruler with another vanishing point where two guides meet (up to
    /// three), the guides kept: it joins the ruler's type, before any extra points; none when they
    /// don't meet or it is a three-point ruler.
    pub fn with_vanishing_point(&self, a: (Vec2, Vec2), b: (Vec2, Vec2)) -> Option<Ruler> {
        let vp = Ruler::meeting(a.0, a.1, b.0, b.1)?;
        let mut out = match self {
            Ruler::Perspective { .. } => self.clone(),
            _ => Ruler::new_perspective(Vec::new(), Vec::new()),
        };
        let k = out.perspective_type();
        let Ruler::Perspective { points, guides, flags } = &mut out else { return None };
        if k >= 3 {
            return None;
        }
        flags.points.resize(points.len(), PointFlags::default());
        points.insert(k, vp);
        flags.points.insert(k, PointFlags::default());
        flags.kind = (k + 1) as u8;
        // the extra points after it move up one
        for (i, _) in guides.iter_mut() {
            if usize::from(*i) >= k {
                *i = i.saturating_add(1);
            }
        }
        // each guide through the end of its drag farther from the point
        for (p, q) in [a, b] {
            guides.push((k as u8, if p.distance(vp) > q.distance(vp) { p } else { q }));
        }
        Some(out)
    }

    /// The same perspective ruler with vanishing point `k` moved to `to` (its guides keeping their
    /// ways: their points moved with it); a fixed point stays where it is.
    pub fn with_point_moved(&self, k: usize, to: Vec2) -> Ruler {
        if self.point_flags(k).is_some_and(|f| f.fixed) {
            return self.clone();
        }
        let mut out = self.clone();
        let Ruler::Perspective { points, guides, .. } = &mut out else { return out };
        let Some(p) = points.get_mut(k) else { return self.clone() };
        let d = to - *p;
        *p = to;
        for (i, g) in guides.iter_mut() {
            if usize::from(*i) == k {
                *g = *g + d;
            }
        }
        out
    }

    /// The same perspective ruler with guide `g`'s line turned about its vanishing point to run
    /// through `to` (the guide's white handle, as the manual says).
    pub fn with_guide_through(&self, g: usize, to: Vec2) -> Ruler {
        let mut out = self.clone();
        if let Ruler::Perspective { guides, .. } = &mut out
            && let Some(slot) = guides.get_mut(g)
        {
            slot.1 = to;
        }
        out
    }

    /// Guide `g`'s white handle dragged to `to`: the guide turned about its vanishing point
    /// ([`Ruler::with_guide_through`]), except that with the eye level fixed a point on it (not a
    /// fixed point) slides along it instead, to where the line from the guide's own point through
    /// `to` meets the eye level (its other guides keeping their own points); that line running
    /// along the eye level sends the point to infinity its way.
    pub fn with_guide_turned(&self, g: usize, to: Vec2) -> Ruler {
        let Ruler::Perspective { guides, .. } = self else { return self.clone() };
        let Some((k, through)) = guides.get(g).copied() else { return self.clone() };
        let k = usize::from(k);
        let slides = self.level_fixed() && k < self.level_points() && !self.point_flags(k).is_some_and(|f| f.fixed);
        let Some((o, way)) = self.eye_level().filter(|_| slides) else { return self.with_guide_through(g, to) };
        if to.distance(through) < 1e-3 {
            return self.clone();
        }
        let meets = Ruler::meeting(through, to, o, o + way);
        let mut out = self.with_point_flags(k, |f| f.infinite = meets.map_or(Some(way.y.atan2(way.x)), |_| None));
        if let (Some(vp), Ruler::Perspective { points, .. }) = (meets, &mut out)
            && let Some(p) = points.get_mut(k)
        {
            *p = vp;
        }
        out
    }

    /// The same perspective ruler with guide `g`'s vanishing point slid along the guide to where
    /// `p` falls on it (its blue handles), the point's other guides keeping their ways.
    pub fn with_point_along_guide(&self, g: usize, p: Vec2) -> Ruler {
        let Ruler::Perspective { points, guides, .. } = self else { return self.clone() };
        let Some((k, through)) = guides.get(g).copied() else { return self.clone() };
        let Some(vp) = points.get(usize::from(k)).copied() else { return self.clone() };
        let d = through - vp;
        let len2 = d.x * d.x + d.y * d.y;
        if len2 < 1e-9 {
            return self.clone();
        }
        let t = ((p - vp).x * d.x + (p - vp).y * d.y) / len2;
        // the guide's own point stays where it is (the line through it is the same)
        let moved = self.with_point_moved(usize::from(k), vp + d * t);
        moved.with_guide_through(g, through)
    }

    /// The same perspective ruler without vanishing point `k` and its guides (none left: no
    /// ruler; measured by the manual: three points become two, two one, one none); an extra
    /// point's going leaves the type as it is, and a one-point ruler losing its point goes, extra
    /// points and all.
    pub fn without_point(&self, k: usize) -> Option<Ruler> {
        let kind = self.perspective_type();
        let mut out = self.clone();
        let Ruler::Perspective { points, guides, flags } = &mut out else { return Some(out) };
        if k >= points.len() {
            return Some(self.clone());
        }
        points.remove(k);
        if points.is_empty() || (kind == 1 && k == 0) {
            return None;
        }
        flags.kind = kind.saturating_sub(usize::from(k < kind)) as u8;
        // the later points' switches move down with them
        if k < flags.points.len() {
            flags.points.remove(k);
        }
        *guides = guides
            .iter()
            .filter(|(i, _)| usize::from(*i) != k)
            .map(|(i, g)| (if usize::from(*i) > k { i - 1 } else { *i }, *g))
            .collect();
        Some(out)
    }

    /// The same perspective ruler without guide `g`.
    pub fn without_guide(&self, g: usize) -> Ruler {
        let mut out = self.clone();
        if let Ruler::Perspective { guides, .. } = &mut out
            && g < guides.len()
        {
            guides.remove(g);
        }
        out
    }

    /// The same perspective ruler with a guide added along the line from `a` to `b`: to the
    /// vanishing point that line points at most nearly, through the end farther from it.
    pub fn with_guide_along(&self, a: Vec2, b: Vec2) -> Ruler {
        let Ruler::Perspective { points, .. } = self else { return self.clone() };
        let line = Ruler::Line { a, b };
        let Some(k) = (0..points.len()).min_by(|x, y| {
            let d = |i: usize| points.get(i).map_or(f32::INFINITY, |p| line.distance(*p));
            d(*x).total_cmp(&d(*y))
        }) else {
            return self.clone();
        };
        let vp = points.get(k).copied().unwrap_or(a);
        let through = if a.distance(vp) > b.distance(vp) { a } else { b };
        let mut out = self.clone();
        if let Ruler::Perspective { guides, .. } = &mut out {
            guides.push((k as u8, through));
        }
        out
    }

    /// The same ruler moved by `d`.
    pub fn moved_by(&self, d: Vec2) -> Ruler {
        self.mapped(|p| p + d)
    }

    /// The same perspective ruler with its eye level moved square to itself by `by` (its first two
    /// points and their guides with it).
    pub fn with_eye_level_moved(&self, by: f32) -> Ruler {
        let Some((_, level)) = self.eye_level() else { return self.clone() };
        let Ruler::Perspective { points, .. } = self else { return self.clone() };
        let shift = Vec2::new(-level.y, level.x) * by;
        let mut out = self.clone();
        for k in 0..points.len().min(2) {
            if let Some(p) = points.get(k) {
                out = out.with_point_moved(k, *p + shift);
            }
        }
        out
    }

    /// A polygon figure ruler's corners (canvas): a rectangle's box corners, or a regular polygon
    /// with a corner at the top stretched to fill its box (measured), turned.
    fn polygon_corners(centre: Vec2, radii: Vec2, angle: f32, corners: u8, rect: bool) -> Vec<Vec2> {
        let unit: Vec<Vec2> = if rect {
            vec![Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0), Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0)]
        } else {
            let n = corners.clamp(MIN_CORNERS, MAX_CORNERS);
            let raw: Vec<Vec2> = (0..n)
                .map(|k| {
                    let t = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * f32::from(k) / f32::from(n);
                    Vec2::new(t.cos(), t.sin())
                })
                .collect();
            let (x0, x1, y0, y1) = raw.iter().fold((f32::MAX, f32::MIN, f32::MAX, f32::MIN), |(a, b, c, d), p| {
                (a.min(p.x), b.max(p.x), c.min(p.y), d.max(p.y))
            });
            let fit = |v: f32, lo: f32, hi: f32| if hi - lo > 1e-6 { 2.0 * (v - lo) / (hi - lo) - 1.0 } else { 0.0 };
            raw.iter().map(|p| Vec2::new(fit(p.x, x0, x1), fit(p.y, y0, y1))).collect()
        };
        let (s, c) = angle.sin_cos();
        unit.iter()
            .map(|u| {
                let (x, y) = (u.x * radii.x, u.y * radii.y);
                centre + Vec2::new(x * c - y * s, x * s + y * c)
            })
            .collect()
    }

    /// The line it draws and strokes follow, as points (none for straight, symmetry and
    /// perspective rulers, whose lines run on without end).
    pub fn path(&self) -> Vec<Vec2> {
        match self {
            Ruler::Polyline { points } => points.clone(),
            Ruler::Quadratic { points } => quadratic_path(points),
            Ruler::Bezier { anchors } => {
                let mut out = Vec::with_capacity(anchors.len() * SPAN_STEPS + 1);
                for w in anchors.windows(2) {
                    let [(a0, h0), (a1, h1)] = w else { continue };
                    let into = *a1 * 2.0 - *h1;
                    for k in 0..SPAN_STEPS {
                        let t = k as f32 / SPAN_STEPS as f32;
                        let u = 1.0 - t;
                        out.push(
                            *a0 * (u * u * u) + *h0 * (3.0 * u * u * t) + into * (3.0 * u * t * t) + *a1 * (t * t * t),
                        );
                    }
                }
                out.extend(anchors.last().map(|a| a.0));
                out
            }
            Ruler::Polygon { centre, radii, angle, corners, rect } => {
                let mut c = Ruler::polygon_corners(*centre, *radii, *angle, *corners, *rect);
                c.extend(c.first().copied());
                c
            }
            Ruler::Curve { points } => spline_path(points),
            Ruler::ParallelCurve { points, curve } | Ruler::RadialCurve { points, curve, .. } => {
                special_curve_path(points, *curve)
            }
            Ruler::Ellipse { centre, radii, angle } | Ruler::Concentric { centre, radii, angle } => {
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

    /// Whether it draws a smooth curve, no corner in it (a curve, an ellipse, a polyline as fine as
    /// one): a stroke along it runs smoothly from sample to sample; along any other, straight.
    pub fn curves(&self) -> bool {
        let mut path = self.path();
        path.dedup_by(|a, b| a.distance(*b) < 1e-3);
        path.len() > 2
            && path.windows(3).all(|w| {
                let [a, b, c] = w else { return false };
                let (u, v) = (*b - *a, *c - *b);
                let along = u.x * v.x + u.y * v.y;
                along >= SMOOTH_TURN * u.x.hypot(u.y) * v.x.hypot(v.y)
            })
    }

    /// The point of what it draws nearest `p`, and how far that is.
    pub fn nearest(&self, p: Vec2) -> (Vec2, f32) {
        match self {
            Ruler::Line { .. } | Ruler::Symmetry { .. } | Ruler::Parallel { .. } | Ruler::Guide { .. } => {
                let q = self.project(p);
                (q, q.distance(p))
            }
            Ruler::Radial { centre } => (*centre, centre.distance(p)),
            Ruler::Perspective { .. } => (p, f32::INFINITY),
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
            Ruler::Polyline { points } => Ruler::Polyline { points: points.iter().map(|p| f(*p)).collect() },
            Ruler::Quadratic { points } => Ruler::Quadratic { points: points.iter().map(|p| f(*p)).collect() },
            Ruler::Bezier { anchors } => {
                Ruler::Bezier { anchors: anchors.iter().map(|(a, h)| (f(*a), f(*h))).collect() }
            }
            Ruler::Perspective { points, guides, flags } => {
                // a point at infinity keeps its way as the map turns or mirrors it
                let mut flags = flags.clone();
                for (i, pf) in flags.points.iter_mut().enumerate() {
                    if let (Some(a), Some(vp)) = (pf.infinite, points.get(i)) {
                        let w = f(*vp + Vec2::new(a.cos(), a.sin())) - f(*vp);
                        pf.infinite = Some(w.y.atan2(w.x));
                    }
                }
                Ruler::Perspective {
                    points: points.iter().map(|p| f(*p)).collect(),
                    guides: guides.iter().map(|(k, g)| (*k, f(*g))).collect(),
                    flags,
                }
            }
            Ruler::Polygon { centre, radii, angle, corners, rect } => {
                let (s, c) = angle.sin_cos();
                let o = f(*centre);
                let ax = f(*centre + Vec2::new(c, s) * radii.x) - o;
                let ay = f(*centre + Vec2::new(-s, c) * radii.y) - o;
                Ruler::Polygon {
                    centre: o,
                    radii: Vec2::new(ax.length(), ay.length()),
                    angle: ax.y.atan2(ax.x),
                    corners: *corners,
                    rect: *rect,
                }
            }
            Ruler::Ellipse { centre, radii, angle } | Ruler::Concentric { centre, radii, angle } => {
                let (s, c) = angle.sin_cos();
                let o = f(*centre);
                let ax = f(*centre + Vec2::new(c, s) * radii.x) - o;
                let ay = f(*centre + Vec2::new(-s, c) * radii.y) - o;
                let (centre, radii, angle) = (o, Vec2::new(ax.length(), ay.length()), ax.y.atan2(ax.x));
                if matches!(self, Ruler::Concentric { .. }) {
                    Ruler::Concentric { centre, radii, angle }
                } else {
                    Ruler::Ellipse { centre, radii, angle }
                }
            }
            Ruler::Parallel { a, b } => Ruler::Parallel { a: f(*a), b: f(*b) },
            Ruler::ParallelCurve { points, curve } => {
                Ruler::ParallelCurve { points: points.iter().map(|p| f(*p)).collect(), curve: *curve }
            }
            Ruler::Radial { centre } => Ruler::Radial { centre: f(*centre) },
            Ruler::RadialCurve { centre, points, curve } => {
                Ruler::RadialCurve { centre: f(*centre), points: points.iter().map(|p| f(*p)).collect(), curve: *curve }
            }
            Ruler::Guide { at, across } => {
                // across or down still when moved square (a quarter turn swaps them); turned any
                // other way (onto a turned view, say), a straight line
                let o = f(*at);
                let way = f(*at + if *across { Vec2::new(1.0, 0.0) } else { Vec2::new(0.0, 1.0) }) - o;
                let square = way.x.abs().min(way.y.abs()) <= 1e-4 * way.length();
                if square || !way.is_finite() {
                    Ruler::Guide { at: o, across: if way.is_finite() { way.x.abs() >= way.y.abs() } else { *across } }
                } else {
                    Ruler::Line { a: o, b: o + way }
                }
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
        // an odd count turns only, whatever line symmetry says (measured: 3 and 5 lines give 3
        // and 5 turned copies)
        if mirror && n % 2 == 0 {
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
    fn rulers_know_whether_they_curve() {
        let at = |v: &[(f32, f32)]| v.iter().map(|&(x, y)| Vec2::new(x, y)).collect::<Vec<_>>();
        let bend = at(&[(0.0, 0.0), (100.0, 80.0), (200.0, 0.0)]);
        assert!(Ruler::Curve { points: bend.clone() }.curves());
        assert!(Ruler::Ellipse { centre: Vec2::ZERO, radii: Vec2::new(90.0, 40.0), angle: 0.3 }.curves());
        assert!(!Ruler::Polyline { points: bend.clone() }.curves());
        assert!(!Ruler::Line { a: Vec2::ZERO, b: Vec2::new(9.0, 0.0) }.curves());
        let radii = Vec2::new(50.0, 50.0);
        assert!(!Ruler::Polygon { centre: Vec2::ZERO, radii, angle: 0.0, corners: 6, rect: false }.curves());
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
    fn polyline_bezier_and_polygon_rulers_draw_as_measured() {
        let pts = vec![Vec2::new(200.0, 150.0), Vec2::new(500.0, 300.0), Vec2::new(800.0, 150.0)];
        let poly = Ruler::Polyline { points: pts.clone() };
        assert_eq!(poly.path(), pts);
        let (q, d) = poly.nearest(Vec2::new(350.0, 300.0));
        assert!(d < 70.0 && q.y < 300.0);
        // the Bézier leaves its first anchor toward its handle, comes into the next from the
        // mirror of its handle (measured)
        let b = Ruler::Bezier {
            anchors: vec![
                (Vec2::new(200.0, 500.0), Vec2::new(300.0, 420.0)),
                (Vec2::new(600.0, 600.0), Vec2::new(700.0, 680.0)),
            ],
        };
        let path = b.path();
        assert_eq!(path.first().copied(), Some(Vec2::new(200.0, 500.0)));
        assert_eq!(path.last().copied(), Some(Vec2::new(600.0, 600.0)));
        let early = path[2] - path[0];
        assert!(early.x > 0.0 && early.y < 0.0, "toward the handle: {early:?}");
        let late = path[path.len() - 1] - path[path.len() - 3];
        assert!(late.x > 0.0 && late.y > 0.0, "{late:?}");
        // the measured hexagon: a corner at the top, stretched to its box
        let hex = Ruler::Polygon {
            centre: Vec2::new(1250.0, 850.0),
            radii: Vec2::new(150.0, 150.0),
            angle: 0.0,
            corners: 6,
            rect: false,
        };
        let c = hex.path();
        assert_eq!(c.len(), 7);
        for (got, want) in c.iter().zip([(1250.0, 700.0), (1400.0, 775.0), (1400.0, 925.0), (1250.0, 1000.0)]) {
            assert!(got.distance(Vec2::new(want.0, want.1)) < 0.5, "{got:?} {want:?}");
        }
        let rect = Ruler::Polygon {
            centre: Vec2::new(0.0, 0.0),
            radii: Vec2::new(10.0, 5.0),
            angle: 0.0,
            corners: 4,
            rect: true,
        };
        assert_eq!(rect.path()[0], Vec2::new(-10.0, -5.0));
    }

    #[test]
    fn perspective_rulers_are_set_as_measured_and_give_their_ways() {
        // one point: the middle; strokes toward it, across or down
        let one = Ruler::perspective(1, 1600, 1200);
        let Ruler::Perspective { points, guides, .. } = &one else { panic!() };
        assert_eq!(points, &vec![Vec2::new(800.0, 600.0)]);
        assert_eq!(guides.len(), 2);
        assert!(!one.snaps());
        let ways = one.perspective_ways(Vec2::new(300.0, 300.0));
        assert_eq!(ways.len(), 3);
        assert!((ways[0].y / ways[0].x - 0.6).abs() < 1e-4, "toward the point: {ways:?}");
        assert_eq!(one.upright().map(|u| u.0), Some(Vec2::new(900.0, 600.0)));
        // two points at the edges on the eye level; strokes toward either or down
        let two = Ruler::perspective(2, 1600, 1200);
        assert_eq!(two.ends(), (Vec2::new(0.0, 600.0), Vec2::new(1600.0, 600.0)));
        assert_eq!(two.perspective_ways(Vec2::new(800.0, 900.0)).len(), 3);
        // a heading exactly between the two points' ways takes the first point's
        let from = Vec2::new(800.0, 900.0);
        let (w0, w1) = (two.perspective_ways(from)[0], two.perspective_ways(from)[1]);
        let between = (w0 + w1) * (1.0 / (w0 + w1).length());
        let mid = Vec2::new(-between.y, between.x);
        assert_eq!(two.perspective_way(from, mid), Some(w0));
        // one point: toward it, then upright, then across
        let ways = one.perspective_ways(Vec2::new(300.0, 300.0));
        assert!(ways[1].x.abs() < 1e-6 && ways[2].y.abs() < 1e-6, "{ways:?}");
        assert_eq!(two.upright().map(|u| u.0), Some(Vec2::new(800.0, 600.0)));
        // three: one more a width above the middle, no plain ways
        let three = Ruler::perspective(3, 1600, 1200);
        let Ruler::Perspective { points, .. } = &three else { panic!() };
        assert_eq!(points[2], Vec2::new(800.0, -1000.0));
        assert_eq!(three.perspective_ways(Vec2::new(10.0, 10.0)).len(), 3);
        // a point where two guides meet (measured (885, 556) for these drags)
        let vp = Ruler::meeting(
            Vec2::new(200.0, 900.0),
            Vec2::new(600.0, 700.0),
            Vec2::new(200.0, 300.0),
            Vec2::new(600.0, 450.0),
        )
        .expect("they meet");
        assert!(vp.distance(Vec2::new(885.7, 557.1)) < 0.5, "{vp:?}");
        let added = Ruler::new_perspective(Vec::new(), Vec::new())
            .with_vanishing_point(
                (Vec2::new(200.0, 900.0), Vec2::new(600.0, 700.0)),
                (Vec2::new(200.0, 300.0), Vec2::new(600.0, 450.0)),
            )
            .expect("added");
        assert_eq!(added.perspective_ways(Vec2::ZERO).len(), 3);
        // moved: the point and its guides; the eye level moves both points
        let moved = two.with_eye_level_moved(-50.0);
        assert_eq!(moved.ends(), (Vec2::new(0.0, 550.0), Vec2::new(1600.0, 550.0)));
        let m = one.with_point_moved(0, Vec2::new(700.0, 500.0));
        assert_eq!(m.ends().0, Vec2::new(700.0, 500.0));
        assert!(Ruler::meeting(Vec2::ZERO, Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0), Vec2::new(1.0, 1.0)).is_none());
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
        // odd counts with line symmetry ticked: n copies turned 360°/n apart, none mirrored
        for n in [3u8, 5] {
            let odd = Ruler::Symmetry { a, b, lines: n, mirror: true }.copies();
            assert_eq!(odd.len(), usize::from(n));
            assert!(odd.iter().all(|c| !c.mirror));
            let step = std::f32::consts::TAU / f32::from(n);
            assert!(odd.iter().enumerate().all(|(k, c)| (c.turn - step * k as f32).abs() < 1e-5));
        }
        // four with it: two turns, each mirrored
        assert_eq!(Ruler::Symmetry { a, b, lines: 4, mirror: true }.copies().len(), 4);
    }
    #[test]
    fn a_quadratic_curve_runs_through_the_middles_of_its_control_points() {
        // measured: points (1050, 300), (1150, 150), (1250, 300), (1350, 150), (1450, 300); the
        // ruler at x 1150 y 201.6, x 1200 y 225.5, x 1250 y 262.9, x 1400 y 235.7
        let pts: Vec<Vec2> = [(1050.0, 300.0), (1150.0, 150.0), (1250.0, 300.0), (1350.0, 150.0), (1450.0, 300.0)]
            .iter()
            .map(|(x, y)| Vec2::new(*x, *y))
            .collect();
        let r = Ruler::Quadratic { points: pts.clone() };
        let path = r.path();
        let y_at = |x: f32| {
            path.windows(2)
                .find(|w| (w[0].x - x) * (w[1].x - x) <= 0.0 && w[0].x != w[1].x)
                .map(|w| w[0].y + (w[1].y - w[0].y) * (x - w[0].x) / (w[1].x - w[0].x))
                .unwrap_or(f32::NAN)
        };
        for (x, y) in [(1150.0, 201.6), (1200.0, 225.5), (1250.0, 262.9), (1400.0, 235.7)] {
            assert!((y_at(x) - y).abs() < 1.6, "x {x}: {} for {y}", y_at(x));
        }
        assert_eq!((path.first().copied(), path.last().copied()), (pts.first().copied(), pts.last().copied()));
        assert_eq!(quadratic_path(&pts[..2]), pts[..2].to_vec());
        assert_eq!(r.mapped(|p| p * 2.0).ends().1, Vec2::new(2900.0, 600.0));
    }

    #[test]
    fn a_parallel_line_ruler_takes_strokes_its_way_from_any_start() {
        // 30° either sense, wherever the stroke starts
        let (sn, cs) = 30f32.to_radians().sin_cos();
        let r = Ruler::Parallel { a: Vec2::new(10.0, 10.0), b: Vec2::new(10.0 + cs * 50.0, 10.0 + sn * 50.0) };
        assert!(!r.snaps() && r.special_rank() == Some(0));
        for s in [Vec2::new(300.0, -40.0), Vec2::new(-5.0, 900.0)] {
            let g = r.special_guide(s).unwrap();
            let q = g.nearest(s + Vec2::new(100.0, 0.0)).0 - s;
            let deg = q.y.atan2(q.x).to_degrees();
            assert!((deg - 30.0).abs() < 1e-3 || (deg + 150.0).abs() < 1e-3, "{deg}");
            assert!(g.nearest(s).1 < 1e-3);
        }
    }

    #[test]
    fn a_radial_line_ruler_takes_strokes_along_the_ray_through_its_centre() {
        let c = Vec2::new(200.0, 100.0);
        let r = Ruler::Radial { centre: c };
        let s = Vec2::new(260.0, 180.0);
        let g = r.special_guide(s).unwrap();
        // a point off the ray goes onto it: the ray through s and the centre
        let q = g.nearest(Vec2::new(300.0, 180.0)).0;
        assert!((q - c).cross(s - c).abs() < 1e-2);
        assert!(r.special_guide(c).is_none());
        assert_eq!(r.special_rank(), Some(2));
    }

    #[test]
    fn a_concentric_ruler_follows_the_ellipse_of_its_shape_through_the_start() {
        // half widths 100 x 50, start 200 right of the middle: the 200 x 100 ellipse
        let c = Vec2::new(500.0, 400.0);
        let r = Ruler::Concentric { centre: c, radii: Vec2::new(100.0, 50.0), angle: 0.0 };
        let g = r.special_guide(c + Vec2::new(200.0, 0.0)).unwrap();
        assert_eq!(g, Ruler::Ellipse { centre: c, radii: Vec2::new(200.0, 100.0), angle: 0.0 });
        // a pen drifting off it is taken back onto it
        let q = g.nearest(c + Vec2::new(0.0, 130.0)).0;
        assert!(q.distance(c + Vec2::new(0.0, 100.0)) < 0.5, "{q:?}");
        // turned, the start's scale is read in the ruler's own frame
        let turned = Ruler::Concentric { centre: c, radii: Vec2::new(100.0, 50.0), angle: std::f32::consts::FRAC_PI_2 };
        let Some(Ruler::Ellipse { radii, .. }) = turned.special_guide(c + Vec2::new(0.0, 300.0)) else { panic!() };
        assert!((radii.x - 300.0).abs() < 1e-2 && (radii.y - 150.0).abs() < 1e-2, "{radii:?}");
        assert_eq!(r.special_rank(), Some(4));
    }

    #[test]
    fn a_parallel_curve_guide_is_the_offset_curve_with_round_outer_corners() {
        // straight right, then a 90° turn down; a start 50 px outside the corner's side
        let pts = vec![Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0), Vec2::new(100.0, 100.0)];
        let r = Ruler::ParallelCurve { points: pts, curve: CURVE_STRAIGHT };
        let Some(Ruler::Polyline { points: g }) = r.special_guide(Vec2::new(50.0, -50.0)) else { panic!() };
        // the guide's points near the corner sit on a radius-50 quarter arc from (100, -50) to
        // (150, 0)
        let corner = Vec2::new(100.0, 0.0);
        let arc: Vec<Vec2> = g.iter().copied().filter(|p| p.x > 100.01 && p.y < -0.01).collect();
        assert!(arc.len() >= 3, "{arc:?}");
        assert!(arc.iter().all(|p| (p.distance(corner) - 50.0).abs() < 0.2), "{arc:?}");
        assert!(g.iter().any(|p| p.distance(Vec2::new(100.0, -50.0)) < 1e-3));
        assert!(g.iter().any(|p| p.distance(Vec2::new(150.0, 0.0)) < 1e-3));
        // the straight pieces 50 px off; past the ends it runs on straight
        let follow = Ruler::Polyline { points: g.clone() };
        assert!((follow.nearest(Vec2::new(-400.0, -60.0)).0.y + 50.0).abs() < 1e-2);
        assert!((follow.nearest(Vec2::new(160.0, 2000.0)).0.x - 150.0).abs() < 1e-2);
        // on the inner side the corner stays sharp: the offset pieces meet at (75, 25)
        let Some(Ruler::Polyline { points: inner }) = r.special_guide(Vec2::new(50.0, 25.0)) else { panic!() };
        assert!(inner.iter().any(|p| p.distance(Vec2::new(75.0, 25.0)) < 1e-3), "{inner:?}");
        // a start on the curve follows the curve itself
        let Some(Ruler::Polyline { points: on }) = r.special_guide(Vec2::new(40.0, 0.0)) else { panic!() };
        assert!(on.iter().any(|p| p.distance(corner) < 1e-3));
    }

    #[test]
    fn a_parallel_curve_runs_on_past_its_ends_by_its_box() {
        // the offset is read off the curve run on by the points' box width + height (here 400):
        // a start 250 past the end, 20 above, is 20 off the run-on line, not off the end
        let pts = vec![Vec2::new(0.0, 0.0), Vec2::new(200.0, 0.0), Vec2::new(300.0, 100.0)];
        let r = Ruler::ParallelCurve { points: pts, curve: CURVE_STRAIGHT };
        let (sn, cs) = 45f32.to_radians().sin_cos();
        let way = Vec2::new(cs, sn);
        let s = Vec2::new(300.0, 100.0) + way * 250.0 + Vec2::new(sn, -cs) * 20.0;
        let Some(Ruler::Polyline { points: g }) = r.special_guide(s) else { panic!() };
        let follow = Ruler::Polyline { points: g };
        assert!(follow.nearest(s).1 < 1e-2);
        // the first straight piece offset by 20 too (the same side)
        assert!((follow.nearest(Vec2::new(100.0, -30.0)).0.y + 20.0).abs() < 1e-2);
    }

    #[test]
    fn a_radial_curve_is_turned_onto_the_start_never_scaled() {
        let c = Vec2::new(0.0, 0.0);
        let pts = vec![Vec2::new(20.0, 0.0), Vec2::new(40.0, 20.0), Vec2::new(60.0, 20.0)];
        let far = Vec2::new(60.0, 20.0).length();
        let r = Ruler::RadialCurve { centre: c, points: pts.clone(), curve: CURVE_STRAIGHT };
        assert_eq!(r.special_rank(), Some(3));
        // a start twice as far as the far end: the curve turned, then its straight run-on
        let s = Vec2::new(0.0, 2.0 * far);
        let Some(Ruler::Polyline { points: g }) = r.special_guide(s) else { panic!() };
        let follow = Ruler::Polyline { points: g.clone() };
        assert!(follow.nearest(s).1 < 1e-2, "{}", follow.nearest(s).1);
        // the turned curve keeps its distances from the centre (20, 44.7, 63.2): no scaling
        let radii: Vec<f32> = g[1..g.len() - 1].iter().map(|p| p.distance(c)).collect();
        for (got, want) in radii.iter().zip(pts.iter().map(|p| p.distance(c))) {
            assert!((got - want).abs() < 1e-3, "{radii:?}");
        }
        // turned by angle(s) - angle(q), q on the run-on at (124.9, 20)
        let qx = ((2.0 * far).powi(2) - 400.0).sqrt();
        let turn = std::f32::consts::FRAC_PI_2 - 20f32.atan2(qx);
        let first = g[1];
        assert!((first.y.atan2(first.x) - turn).abs() < 1e-3);
        // a start between the curve's points: the point at its radius is found between them,
        // linearly by radius (so a little inside it here: 29.2 for 30), and turned onto the
        // start's ray, so the guide crosses that ray there; it crosses at an angle, so it passes
        // the start a little off the ray
        let s2 = Vec2::new(-30.0, 0.0);
        let Some(Ruler::Polyline { points: g2 }) = r.special_guide(s2) else { panic!() };
        let (a, b) = (pts[0], pts[1]);
        let q = a + (b - a) * ((30.0 - a.length()) / (b.length() - a.length()));
        assert!(q.length() < 29.5, "{q:?}");
        let crossing = g2
            .windows(2)
            .filter(|w| w[0].y * w[1].y <= 0.0 && w[0].y != w[1].y)
            .map(|w| w[0].x + (w[1].x - w[0].x) * (w[0].y / (w[0].y - w[1].y)))
            .filter(|x| *x < 0.0)
            .min_by(|x, y| (x + 30.0).abs().total_cmp(&(y + 30.0).abs()));
        assert!(crossing.is_some_and(|x| (x + q.length()).abs() < 1e-3), "{crossing:?} {q:?} {g2:?}");
        let near = Ruler::Polyline { points: g2 }.nearest(s2);
        assert!(near.1 < 1.0 && near.0.x < 0.0, "{near:?}");
        assert!(r.special_guide(c).is_none());
    }

    #[test]
    fn special_rulers_move_whole() {
        let d = Vec2::new(5.0, -3.0);
        let r =
            Ruler::RadialCurve { centre: Vec2::new(1.0, 1.0), points: vec![Vec2::ZERO, Vec2::new(4.0, 0.0)], curve: 2 };
        assert_eq!(
            r.moved_by(d),
            Ruler::RadialCurve { centre: Vec2::new(6.0, -2.0), points: vec![d, Vec2::new(9.0, -3.0)], curve: 2 }
        );
        let c = Ruler::Concentric { centre: Vec2::ZERO, radii: Vec2::new(10.0, 5.0), angle: 0.0 };
        assert_eq!(
            c.mapped(|p| p * 2.0),
            Ruler::Concentric { centre: Vec2::ZERO, radii: Vec2::new(20.0, 10.0), angle: 0.0 }
        );
        // a guide turned a quarter goes down; turned less, a straight line
        let g = Ruler::Guide { at: Vec2::new(0.0, 40.0), across: true };
        assert!(matches!(g.mapped(|p| Vec2::new(-p.y, p.x)), Ruler::Guide { across: false, .. }));
        assert!(matches!(g.mapped(|p| Vec2::new(p.x - p.y * 0.5, p.y + p.x * 0.5)), Ruler::Line { .. }));
        assert!((g.nearest(Vec2::new(70.0, 10.0)).0 - Vec2::new(70.0, 40.0)).length() < 1e-4);
    }

    #[test]
    fn a_vanishing_point_with_its_snap_off_is_never_chosen() {
        let r = Ruler::perspective(2, 1600, 1000);
        let p = Vec2::new(800.0, 700.0);
        let toward_first = (Vec2::new(0.0, 500.0) - p) * (1.0 / (Vec2::new(0.0, 500.0) - p).length());
        let to_second = (Vec2::new(1600.0, 500.0) - p) * (1.0 / (Vec2::new(1600.0, 500.0) - p).length());
        assert!(r.perspective_way(p, toward_first).unwrap().distance(toward_first) < 1e-4);
        // point 1's snap off: a stroke aimed at it takes the next nearest way, point 2's
        let off = r.with_point_flags(0, |f| f.snap = false);
        assert_eq!(off.point_flags(0).map(|f| f.snap), Some(false));
        assert!(off.perspective_way(p, toward_first).unwrap().distance(to_second) < 1e-4);
        // the stroke tool's toggle for point 1 does the same
        assert!(r.perspective_way_with(p, toward_first, [false, true, true]).unwrap().distance(to_second) < 1e-4);
        // a new point's snap is on
        assert!(r.point_flags(1).is_some_and(|f| f.snap && !f.fixed && f.infinite.is_none()));
        assert!(r.point_flags(2).is_none());
    }

    #[test]
    fn the_eye_level_and_upright_switches_take_their_ways_away() {
        let r = Ruler::perspective(1, 1600, 1200);
        let p = Vec2::new(100.0, 900.0);
        let (s5, c5) = 5f32.to_radians().sin_cos();
        let near_level = Vec2::new(c5, s5);
        assert!(r.perspective_way(p, near_level).unwrap().distance(Vec2::new(1.0, 0.0)) < 1e-4);
        // the eye-level switch off (or toggle 2): the vanishing point's way instead
        let to_vp = (Vec2::new(800.0, 600.0) - p) * (1.0 / (Vec2::new(800.0, 600.0) - p).length());
        let no_level = r.with_extra_ways(false, true);
        assert!(no_level.perspective_way(p, near_level).unwrap().distance(to_vp) < 1e-4);
        assert!(r.perspective_way_with(p, near_level, [true, false, true]).unwrap().distance(to_vp) < 1e-4);
        // the upright switch off (or toggle 3): a stroke straight down takes another way
        let down = Vec2::new(0.0, 1.0);
        assert!(r.perspective_way(p, down).unwrap().distance(down) < 1e-4);
        assert!(r.with_extra_ways(true, false).perspective_way(p, down).unwrap().distance(down) > 0.1);
        assert!(r.perspective_way_with(p, down, [true, true, false]).unwrap().distance(down) > 0.1);
        // three points have neither
        assert_eq!(Ruler::perspective(3, 1600, 1200).perspective_ways(p).len(), 3);
    }

    #[test]
    fn a_point_at_infinity_gives_its_fixed_way_from_anywhere() {
        let r = Ruler::perspective(2, 1600, 1000);
        // its way: its first guide's (point 1's first guide runs to (800, 100))
        let a = r.infinite_way(0).unwrap();
        let g = Vec2::new(800.0, 100.0) - Vec2::new(0.0, 500.0);
        assert!((a - g.y.atan2(g.x)).abs() < 1e-5);
        let inf = r.with_point_flags(0, |f| f.infinite = Some(30f32.to_radians()));
        let w = Vec2::new(30f32.to_radians().cos(), 30f32.to_radians().sin());
        for p in [Vec2::new(10.0, 10.0), Vec2::new(1500.0, 900.0)] {
            assert!(inf.perspective_ways(p)[0].distance(w) < 1e-5);
        }
        // a third point with no guide goes square to the eye level, a second along it
        let bare =
            Ruler::new_perspective(vec![Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0), Vec2::new(50.0, -900.0)], vec![]);
        assert!((bare.infinite_way(1).unwrap()).abs() < 1e-6);
        assert!((bare.infinite_way(2).unwrap() - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        // turned a quarter, its way turns with it
        let turned = inf.mapped(|p| Vec2::new(-p.y, p.x));
        let a = turned.point_flags(0).and_then(|f| f.infinite).unwrap();
        assert!((a - 120f32.to_radians()).abs() < 1e-4, "{a}");
    }

    #[test]
    fn a_fixed_point_stays_and_switches_follow_their_points() {
        let r = Ruler::perspective(3, 1600, 1200).with_point_flags(0, |f| f.fixed = true);
        assert_eq!(r.with_point_moved(0, Vec2::new(5.0, 5.0)), r);
        assert_ne!(r.with_point_moved(1, Vec2::new(5.0, 5.0)), r);
        // the second point's snap off; the first taken away: the switch moves down with it
        let r = r.with_point_flags(1, |f| f.snap = false);
        let two = r.without_point(0).unwrap();
        assert_eq!(two.point_flags(0).map(|f| (f.snap, f.fixed)), Some((false, false)));
        assert_eq!(two.point_flags(1).map(|f| f.snap), Some(true));
        // a point added where two guides meet starts with its snap on
        let one = Ruler::perspective(1, 1600, 1200).with_point_flags(0, |f| f.snap = false);
        let added =
            one.with_vanishing_point((Vec2::ZERO, Vec2::new(10.0, 0.0)), (Vec2::new(20.0, 5.0), Vec2::new(20.0, 10.0)));
        assert_eq!(added.unwrap().point_flags(1).map(|f| f.snap), Some(true));
    }

    #[test]
    fn tools9_a_fixed_eye_level_keeps_its_points_on_it() {
        let r = Ruler::perspective(2, 1600, 1200);
        assert!(!r.level_fixed(), "off for a new ruler");
        let to = Vec2::new(100.0, 300.0);
        // free: a point goes where it is dragged
        assert_eq!(r.point_drag_to(0, to), to);
        // fixed: the points on the eye level slide along it
        let fixed = r.with_level_fixed(true);
        assert!(fixed.level_fixed());
        assert!(fixed.point_drag_to(0, to).distance(Vec2::new(100.0, 600.0)) < 1e-3);
        assert!(fixed.point_drag_to(1, to).distance(Vec2::new(100.0, 600.0)) < 1e-3);
        // a third point is not on it
        let three = Ruler::perspective(3, 1600, 1200).with_level_fixed(true);
        assert_eq!(three.level_points(), 2);
        assert_eq!(three.point_drag_to(2, to), to);
        // sent to infinity a point on a fixed eye level runs along it, not along its guide
        let guide = r.infinite_way(0).unwrap();
        assert!(guide.abs() > 0.1, "{guide}");
        assert!(fixed.infinite_way(0).unwrap().abs() < 1e-6);
        assert!(
            (three.infinite_way(2).unwrap() - Ruler::perspective(3, 1600, 1200).infinite_way(2).unwrap()).abs() < 1e-6
        );
    }

    #[test]
    fn tools9_horizontalize_turns_the_eye_level_level_about_its_handle() {
        // a two-point ruler whose eye level runs at about 174 degrees
        let (p0, p1) = (Vec2::new(1000.0, 600.0), Vec2::new(0.0, 700.0));
        let r = Ruler::new_perspective(vec![p0, p1], vec![(0, Vec2::new(500.0, 300.0)), (1, Vec2::new(500.0, 900.0))]);
        let pivot = r.level_handle().unwrap();
        assert!(pivot.distance(Vec2::new(500.0, 650.0)) < 1e-3);
        let h = r.horizontalized();
        let Ruler::Perspective { points, guides, .. } = &h else { panic!() };
        // level now, turned the least way (under 6 degrees) about the handle
        assert!((points[0].y - points[1].y).abs() < 1e-3, "{points:?}");
        assert!((points[0].y - pivot.y).abs() < 1e-3);
        assert!((points[0].distance(pivot) - p0.distance(pivot)).abs() < 1e-2);
        assert!(points[0].distance(p0) < 60.0 && points[0].x > pivot.x);
        // a point's guides stay where they are
        assert_eq!(guides, &vec![(0, Vec2::new(500.0, 300.0)), (1, Vec2::new(500.0, 900.0))]);
        // level already: unchanged; a third point stays
        assert_eq!(h.horizontalized(), h);
        let three = Ruler::perspective(3, 1600, 1200);
        assert_eq!(three.horizontalized(), three);
        let tilted = three.with_point_moved(1, Vec2::new(1600.0, 800.0));
        let Ruler::Perspective { points: t, .. } = tilted.horizontalized() else { panic!() };
        assert!((t[0].y - t[1].y).abs() < 1e-3);
        assert_eq!(t[2], Vec2::new(800.0, -1000.0));
        // a point at infinity turns its way and its guides with it
        let inf = r.with_point_flags(0, |f| f.infinite = Some(0.5));
        let Ruler::Perspective { flags, guides, .. } = inf.horizontalized() else { panic!() };
        let turn = flags.points[0].infinite.unwrap() - 0.5;
        assert!(turn.abs() > 0.05 && turn.abs() < 0.11, "{turn}");
        assert!(guides[0].1.distance(Vec2::new(500.0, 300.0)) > 1.0);
        assert_eq!(guides[1].1, Vec2::new(500.0, 900.0));
    }

    #[test]
    fn tools10_an_extra_point_keeps_the_type_and_aims_its_guides_at_the_handle() {
        let r = Ruler::perspective(2, 1600, 1200);
        let (at, toward) = (Vec2::new(300.0, 900.0), Vec2::new(733.0, 533.0));
        let x = r.with_extra_point(at, toward);
        assert_eq!((r.perspective_type(), x.perspective_type()), (2, 2));
        let Ruler::Perspective { points, guides, .. } = &x else { panic!() };
        assert_eq!(points.len(), 3);
        assert_eq!(points[2], at);
        assert_eq!(x.point_flags(2), Some(PointFlags::default()), "it snaps as a new point does");
        let [.., (k1, g1), (k2, g2)] = guides.as_slice() else { panic!() };
        assert_eq!((*k1, *k2), (2, 2));
        let way = |g: Vec2| (g - at).y.atan2((g - at).x).to_degrees();
        let aim = way(toward);
        assert!((way(*g1) - aim - 10.0).abs() < 1e-3 && (way(*g2) - aim + 10.0).abs() < 1e-3, "{g1:?} {g2:?}");
        assert!((g1.distance(at) - toward.distance(at)).abs() < 1e-2);
        // the eye level, the upright and the points on the eye level as they were
        assert_eq!((x.eye_level(), x.upright(), x.level_points()), (r.eye_level(), r.upright(), 2));
        // a three-point ruler takes one too
        let three = Ruler::perspective(3, 1600, 1200).with_extra_point(at, toward);
        assert_eq!(three.perspective_type(), 3);
        assert!(matches!(&three, Ruler::Perspective { points, .. } if points.len() == 4));
    }

    #[test]
    fn tools10_extra_points_snap_whatever_the_toggles_and_leave_a_one_point_ruler_as_it_was() {
        let one = Ruler::perspective(1, 1600, 1200);
        let x = one.with_extra_point(Vec2::new(100.0, 100.0), Vec2::new(500.0, 500.0));
        assert_eq!(x.perspective_type(), 1);
        let p = Vec2::new(100.0, 400.0);
        // the toggles off: only the extra point's way
        assert_eq!(x.perspective_ways_with(p, [false; 3]), vec![Vec2::new(0.0, -1.0)]);
        // on: the point, the extra point, the upright and the eye level (one point's ways)
        assert_eq!(x.perspective_ways(p).len(), 4);
        // its snap off: not a way
        let off = x.with_point_flags(1, |f| f.snap = false);
        assert!(off.perspective_ways_with(p, [false; 3]).is_empty());
        // a one-point ruler's eye level stays across through its point
        assert_eq!(x.eye_level(), one.eye_level());
        assert_eq!(x.level_points(), 1);
        assert_eq!(x.horizontalized(), x);
        assert_eq!(x.upright(), one.upright());
    }

    #[test]
    fn tools10_points_made_or_deleted_with_extra_points_there() {
        let at = Vec2::new(300.0, 900.0);
        let x = Ruler::perspective(1, 1600, 1200).with_extra_point(at, Vec2::new(500.0, 500.0));
        // a point the ruler tool makes joins the type before the extra point
        let a = (Vec2::new(1200.0, 300.0), Vec2::new(1400.0, 500.0));
        let b = (Vec2::new(1200.0, 900.0), Vec2::new(1400.0, 700.0));
        let two = x.with_vanishing_point(a, b).expect("a point");
        assert_eq!(two.perspective_type(), 2);
        let Ruler::Perspective { points, guides, .. } = &two else { panic!() };
        assert_eq!(points[2], at);
        assert_eq!(guides.iter().filter(|(k, _)| *k == 2).count(), 2, "the extra point's guides follow it");
        assert_eq!(guides.iter().filter(|(k, _)| *k == 1).count(), 2);
        // an extra point goes: the type stays; a type point goes: one fewer
        let gone = two.without_point(2).expect("a ruler");
        assert_eq!((gone.perspective_type(), gone.point_flags(2)), (2, None));
        let less = two.without_point(0).expect("a ruler");
        assert_eq!(less.perspective_type(), 1);
        assert!(matches!(&less, Ruler::Perspective { points, .. } if points[1] == at));
        // a one-point ruler losing its point goes, extra points and all
        assert_eq!(x.without_point(0), None);
        assert_eq!(x.without_point(1).map(|r| r.perspective_type()), Some(1));
    }

    #[test]
    fn tools10_a_guide_turned_on_a_fixed_eye_level_slides_its_point_along_it() {
        let r = Ruler::perspective(2, 1600, 1200);
        let Ruler::Perspective { guides, .. } = &r else { panic!() };
        let (k, through) = guides[0];
        assert_eq!((k, through), (0, Vec2::new(800.0, 200.0)));
        let to = Vec2::new(600.0, 300.0);
        // free: the guide turns about its point
        assert_eq!(r.with_guide_turned(0, to), r.with_guide_through(0, to));
        let fixed = r.with_level_fixed(true);
        let t = fixed.with_guide_turned(0, to);
        let Ruler::Perspective { points, guides: g, .. } = &t else { panic!() };
        // where the line from (800, 200) through (600, 300) meets y = 600
        assert!(points[0].distance(Vec2::new(0.0, 600.0)) < 1e-3, "{points:?}");
        assert_eq!(points[1], Vec2::new(1600.0, 600.0));
        assert_eq!(g, guides, "the guides keep their own points");
        let to = Vec2::new(500.0, 400.0);
        let Ruler::Perspective { points, .. } = fixed.with_guide_turned(0, to) else { panic!() };
        assert!(points[0].distance(Vec2::new(200.0, 600.0)) < 1e-2, "{points:?}");
        // along the eye level: the point goes to infinity its way
        let inf = fixed.with_guide_turned(0, Vec2::new(500.0, 200.0));
        assert!(inf.point_flags(0).and_then(|f| f.infinite).is_some_and(|a| a.abs() < 1e-6));
        // a fixed point stays and its guide turns about it
        let pinned = fixed.with_point_flags(0, |f| f.fixed = true);
        assert_eq!(pinned.with_guide_turned(0, to), pinned.with_guide_through(0, to));
        // a guide of the third point: turned as before
        let three = Ruler::perspective(3, 1600, 1200).with_level_fixed(true);
        assert_eq!(three.with_guide_turned(4, to), three.with_guide_through(4, to));
    }
}
