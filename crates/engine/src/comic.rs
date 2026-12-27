//! Comic balloons with their tails, and focus lines, speed lines and flashes (measured).
//!
//! A balloon layer keeps its balloons as shapes and draws its pixels from them: overlapping
//! balloons on one layer merge into one outline, a tail's wedge merges into its balloon (its
//! outline opens where they join), a thought tail is a chain of small ellipses drawn over it. A
//! focus or speed lines layer keeps its reference shape, its settings and a seed, and draws its
//! lines from them, the same lines each time.

use crate::colour::Rgba;
use crate::geom::{IRect, Vec2};
use crate::random::{Random, pixel_hash};
use crate::raster::{Raster, TILE, TILE_BYTES};
use crate::vector::{CurveKind, KeptPoint, kept_shape};

/// A full-round balloon's corner handles, a share of the half side toward the box's corner
/// (fitted on two drags: within 1 px of the measured outlines).
pub const ROUND_HANDLE: f32 = 0.68;
/// How far inside a balloon's line rim its edge falls to clear, pixels (measured: 1.5 at the
/// stored anti-aliasing 2, a 5 px line showing 3.4 px of ink).
pub fn balloon_edge(anti_aliasing: u8) -> f32 {
    match anti_aliasing {
        0 => 0.0,
        1 => 0.5,
        2 => 1.5,
        _ => 2.5,
    }
}

/// How finely curves are cut into straight pieces, pixels.
const FLAT: f32 = 1.5;

/// Where an uneven reference's teeth reach furthest out, degrees below the right (measured).
const JAG_PEAK: f32 = 6.0;

/// A balloon's outline.
#[derive(Clone, Debug, PartialEq)]
pub enum BalloonShape {
    /// A box from corner to corner, its corners rounded by `round` (0 square .. 1 full: a share
    /// of the half sides), or the ellipse it holds.
    Box { from: Vec2, to: Vec2, round: f32, ellipse: bool },
    /// A smooth closed curve through its points (the curve balloon).
    Curve(Vec<Vec2>),
    /// A closed curve of another kind, or with corners: its points, each with the handles of the piece
    /// after it.
    Curved { kind: CurveKind, points: Vec<CurvePoint> },
    /// A closed outline of straight pieces (the balloon pen's).
    Path(Vec<Vec2>),
    /// A rounded box edited by its points (measured): each quarter a curve from one side's
    /// point to the next's, pulled toward the corner point between them by [`ROUND_HANDLE`];
    /// the sides' points clockwise from the top, the corners from the top right.
    Rounded { on: [Vec2; 4], corners: [Vec2; 4] },
}

/// A point of a balloon's curve: its place, the handles of the piece after it (a quadratic piece's one, a
/// cubic piece's two; a spline has none) and whether it is a corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurvePoint {
    pub at: Vec2,
    pub handles: [Option<Vec2>; 2],
    pub corner: bool,
}

impl CurvePoint {
    pub fn new(at: Vec2, corner: bool) -> CurvePoint {
        CurvePoint { at, handles: [None; 2], corner }
    }

    fn mapped(&self, f: impl Fn(Vec2) -> Vec2) -> CurvePoint {
        CurvePoint { at: f(self.at), handles: self.handles.map(|h| h.map(&f)), corner: self.corner }
    }
}

/// The line of kind `kind` through `points`, cut into short straight pieces; closed, it ends before its
/// first point.
pub fn curve_line(kind: CurveKind, points: &[CurvePoint], closed: bool) -> Vec<Vec2> {
    let points: Vec<KeptPoint> = points.iter().map(|p| KeptPoint::plain(p.at, p.handles, p.corner)).collect();
    kept_shape(kind, &points, closed, FLAT)
}

/// How many control points an ellipse balloon (or a focus lines' ellipse) shows, evenly round
/// it from the top (measured: every 18°).
pub const ELLIPSE_POINTS: usize = 20;

/// How a tail runs from its press to its tip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TailBend {
    Straight,
    Polyline,
    Spline,
}

impl TailBend {
    pub fn from_code(c: u8) -> TailBend {
        match c {
            1 => TailBend::Polyline,
            2 => TailBend::Spline,
            _ => TailBend::Straight,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            TailBend::Straight => 0,
            TailBend::Polyline => 1,
            TailBend::Spline => 2,
        }
    }
}

/// A balloon's tail: from the press inside the balloon to its tip.
#[derive(Clone, Debug, PartialEq)]
pub struct Tail {
    pub points: Vec<Vec2>,
    pub bend: TailBend,
    /// Its width at the press, pixels.
    pub width: f32,
    /// A chain of small ellipses (a thought balloon's) instead of a wedge.
    pub thought: bool,
}

/// One balloon.
#[derive(Clone, Debug, PartialEq)]
pub struct Balloon {
    pub shape: BalloonShape,
    pub tails: Vec<Tail>,
    /// The line's width, pixels.
    pub line: f32,
    pub line_colour: Rgba,
    pub fill_colour: Rgba,
    /// 0..1.
    pub fill_opacity: f32,
    pub draw_line: bool,
    pub draw_fill: bool,
    /// A rough line (the rough rounded balloon's).
    pub rough: bool,
    /// The line's edge (see [`balloon_edge`]).
    pub edge: f32,
}

impl Balloon {
    /// A balloon of `shape` drawn with a `line` px line in `line_colour`, filled with
    /// `fill_colour` (the measured defaults: both drawn, the fill opaque).
    pub fn new(shape: BalloonShape, line: f32, line_colour: Rgba, fill_colour: Rgba) -> Balloon {
        Balloon {
            shape,
            tails: Vec::new(),
            line: line.clamp(0.1, 1000.0),
            line_colour,
            fill_colour,
            fill_opacity: 1.0,
            draw_line: true,
            draw_fill: true,
            rough: false,
            edge: balloon_edge(2),
        }
    }

    /// The closed outline, cut into short straight pieces.
    pub fn outline(&self) -> Vec<Vec2> {
        outline(&self.shape)
    }

    /// Whether canvas point `p` is inside the balloon (its tails' wedges included).
    pub fn contains(&self, p: Vec2) -> bool {
        inside(&self.outline(), p)
            || self.tails.iter().filter(|t| !t.thought).any(|t| inside(&wedge(&t.points, t.bend, t.width), p))
    }

    /// The balloon's middle: its outline's bounds' middle.
    pub fn middle(&self) -> Vec2 {
        match bounds(&self.outline()) {
            Some((x0, y0, x1, y1)) => Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0),
            None => Vec2::ZERO,
        }
    }

    /// The bounds of all it draws (outline, tails and line), canvas pixels.
    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let mut pts = self.outline();
        for t in &self.tails {
            pts.extend(t.points.iter().copied());
            if t.thought {
                for (c, w, h) in thought_bubbles(&t.points, t.width) {
                    pts.push(Vec2::new(c.x - w / 2.0, c.y - h / 2.0));
                    pts.push(Vec2::new(c.x + w / 2.0, c.y + h / 2.0));
                }
            }
        }
        bounds(&pts).map(|(x0, y0, x1, y1)| {
            let m = self.line / 2.0 + 1.0;
            (x0 - m, y0 - m, x1 + m, y1 + m)
        })
    }

    /// The balloon moved by `d`.
    pub fn moved(&self, d: Vec2) -> Balloon {
        self.mapped(|p| p + d)
    }

    /// The balloon with every point mapped by `f`.
    pub fn mapped(&self, f: impl Fn(Vec2) -> Vec2) -> Balloon {
        let shape = match &self.shape {
            BalloonShape::Box { from, to, round, ellipse } => {
                BalloonShape::Box { from: f(*from), to: f(*to), round: *round, ellipse: *ellipse }
            }
            BalloonShape::Curve(p) => BalloonShape::Curve(p.iter().map(|q| f(*q)).collect()),
            BalloonShape::Path(p) => BalloonShape::Path(p.iter().map(|q| f(*q)).collect()),
            BalloonShape::Curved { kind, points } => {
                BalloonShape::Curved { kind: *kind, points: points.iter().map(|p| p.mapped(&f)).collect() }
            }
            BalloonShape::Rounded { on, corners } => BalloonShape::Rounded { on: on.map(&f), corners: corners.map(&f) },
        };
        let tails =
            self.tails.iter().map(|t| Tail { points: t.points.iter().map(|q| f(*q)).collect(), ..t.clone() }).collect();
        Balloon { shape, tails, ..self.clone() }
    }

    /// The control points the object tool shows on the outline (measured): an ellipse's 20 round
    /// it from the top, a rounded box's four sides' points and four corners (side, corner, side,
    /// ...), a square box's corners, a curve's or a path's own points.
    pub fn controls(&self) -> Vec<Vec2> {
        match editable(&self.shape) {
            BalloonShape::Curve(p) | BalloonShape::Path(p) => p,
            BalloonShape::Curved { points, .. } => points.iter().map(|p| p.at).collect(),
            BalloonShape::Rounded { on, corners } => {
                on.iter().zip(corners.iter()).flat_map(|(a, b)| [*a, *b]).collect()
            }
            BalloonShape::Box { .. } => Vec::new(),
        }
    }

    /// The balloon with its control point `k` moved to `to` (its shape becomes one edited by its
    /// points, the rest staying where it is: measured).
    pub fn with_control_moved(&self, k: usize, to: Vec2) -> Balloon {
        let shape = match editable(&self.shape) {
            BalloonShape::Curve(mut p) => {
                if let Some(q) = p.get_mut(k) {
                    *q = to;
                }
                BalloonShape::Curve(p)
            }
            BalloonShape::Path(mut p) => {
                if let Some(q) = p.get_mut(k) {
                    *q = to;
                }
                BalloonShape::Path(p)
            }
            BalloonShape::Curved { kind, mut points } => {
                let n = points.len();
                let by = points.get(k).map_or(Vec2::ZERO, |p| to - p.at);
                if let Some(p) = points.get_mut(k) {
                    p.at = to;
                    // (a cubic's handles go with their point)
                    if kind == CurveKind::Cubic {
                        p.handles[0] = p.handles[0].map(|h| h + by);
                    }
                }
                if kind == CurveKind::Cubic
                    && let Some(p) = points.get_mut((k + n.max(1) - 1) % n.max(1))
                {
                    p.handles[1] = p.handles[1].map(|h| h + by);
                }
                BalloonShape::Curved { kind, points }
            }
            BalloonShape::Rounded { mut on, mut corners } => {
                let slot = if k.is_multiple_of(2) { on.get_mut(k / 2) } else { corners.get_mut(k / 2) };
                if let Some(q) = slot {
                    *q = to;
                }
                BalloonShape::Rounded { on, corners }
            }
            other => other,
        };
        Balloon { shape, ..self.clone() }
    }

    /// Its tails' points the object tool shows: (tail, point, where), the press first, the tip
    /// last.
    pub fn tail_controls(&self) -> Vec<(usize, usize, Vec2)> {
        self.tails
            .iter()
            .enumerate()
            .flat_map(|(t, tail)| tail.points.iter().enumerate().map(move |(i, p)| (t, i, *p)))
            .collect()
    }

    /// The balloon with point `i` of tail `t` moved to `to`.
    pub fn with_tail_point_moved(&self, t: usize, i: usize, to: Vec2) -> Balloon {
        let mut b = self.clone();
        if let Some(q) = b.tails.get_mut(t).and_then(|tail| tail.points.get_mut(i)) {
            *q = to;
        }
        b
    }
}

/// `shape` as a shape edited by its points (the object tool's): an ellipse as a closed curve
/// through its 20 points, a box with rounded corners as its sides' and corners' points (a part
/// rounded one as wholly rounded), a square box as its four corners; the others as they are.
pub fn editable(shape: &BalloonShape) -> BalloonShape {
    match shape {
        BalloonShape::Box { from, to, round, ellipse } => {
            let (x0, x1) = (from.x.min(to.x), from.x.max(to.x));
            let (y0, y1) = (from.y.min(to.y), from.y.max(to.y));
            let c = Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            if *ellipse {
                BalloonShape::Curve(ellipse_controls(c, (x1 - x0) / 2.0, (y1 - y0) / 2.0))
            } else if *round > 0.0 {
                BalloonShape::Rounded {
                    on: [Vec2::new(c.x, y0), Vec2::new(x1, c.y), Vec2::new(c.x, y1), Vec2::new(x0, c.y)],
                    corners: [Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1), Vec2::new(x0, y0)],
                }
            } else {
                BalloonShape::Path(vec![Vec2::new(x0, y0), Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1)])
            }
        }
        other => other.clone(),
    }
}

/// The 20 control points of an ellipse round `c` with half axes `rx`, `ry`, clockwise from its
/// top (measured: every 18° of its angle).
pub fn ellipse_controls(c: Vec2, rx: f32, ry: f32) -> Vec<Vec2> {
    (0..ELLIPSE_POINTS)
        .map(|k| {
            let t = std::f32::consts::TAU * k as f32 / ELLIPSE_POINTS as f32;
            Vec2::new(c.x + rx * t.sin(), c.y - ry * t.cos())
        })
        .collect()
}

/// A rounded box edited by its points: each quarter from side point `on[i]` to `on[i + 1]`, its
/// handles [`ROUND_HANDLE`] of the way toward corner `corners[i]`.
pub fn rounded_quarters(on: &[Vec2; 4], corners: &[Vec2; 4]) -> Vec<Vec2> {
    let k = ROUND_HANDLE;
    let mut out = Vec::new();
    for i in 0..4 {
        let (Some(&p0), Some(&p3), Some(&c)) = (on.get(i), on.get((i + 1) % 4), corners.get(i)) else { continue };
        let (p1, p2) = (p0 + (c - p0) * k, p3 + (c - p3) * k);
        let n = ((p0.distance(p1) + p1.distance(p2) + p2.distance(p3)) / FLAT).ceil().clamp(4.0, 2048.0) as usize;
        for j in 0..n {
            out.push(cubic(p0, p1, p2, p3, j as f32 / n as f32));
        }
    }
    out
}

/// The closed outline of `shape`, cut into short straight pieces.
pub fn outline(shape: &BalloonShape) -> Vec<Vec2> {
    match shape {
        BalloonShape::Box { from, to, round, ellipse } => {
            let (x0, x1) = (from.x.min(to.x), from.x.max(to.x));
            let (y0, y1) = (from.y.min(to.y), from.y.max(to.y));
            if *ellipse {
                ellipse_points(Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0), (x1 - x0) / 2.0, (y1 - y0) / 2.0)
            } else {
                rounded_box(x0, y0, x1, y1, *round)
            }
        }
        BalloonShape::Curve(p) => closed_spline(p),
        BalloonShape::Path(p) => p.clone(),
        BalloonShape::Curved { kind, points } => curve_line(*kind, points, true),
        BalloonShape::Rounded { on, corners } => rounded_quarters(on, corners),
    }
}

/// An ellipse round `c` with half axes `rx`, `ry`, as points.
pub fn ellipse_points(c: Vec2, rx: f32, ry: f32) -> Vec<Vec2> {
    let r = rx.abs().max(ry.abs());
    let n = ((std::f32::consts::TAU * r / FLAT).ceil() as usize).clamp(12, 4096);
    (0..n)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / n as f32;
            Vec2::new(c.x + rx * a.cos(), c.y + ry * a.sin())
        })
        .collect()
}

/// A box from (x0, y0) to (x1, y1), its corners rounded by `round` (a share of the half sides,
/// 0..1), each corner a cubic with handles [`ROUND_HANDLE`] of its reach toward the corner.
pub fn rounded_box(x0: f32, y0: f32, x1: f32, y1: f32, round: f32) -> Vec<Vec2> {
    let round = if round.is_finite() { round.clamp(0.0, 1.0) } else { 0.0 };
    let (rx, ry) = ((x1 - x0) / 2.0 * round, (y1 - y0) / 2.0 * round);
    if rx < 0.5 || ry < 0.5 {
        return vec![Vec2::new(x0, y0), Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1)];
    }
    let k = ROUND_HANDLE;
    // each corner from the side before to the side after, clockwise from the top left
    let corners = [
        (
            Vec2::new(x0, y0 + ry),
            Vec2::new(x0, y0 + ry - k * ry),
            Vec2::new(x0 + rx - k * rx, y0),
            Vec2::new(x0 + rx, y0),
        ),
        (
            Vec2::new(x1 - rx, y0),
            Vec2::new(x1 - rx + k * rx, y0),
            Vec2::new(x1, y0 + ry - k * ry),
            Vec2::new(x1, y0 + ry),
        ),
        (
            Vec2::new(x1, y1 - ry),
            Vec2::new(x1, y1 - ry + k * ry),
            Vec2::new(x1 - rx + k * rx, y1),
            Vec2::new(x1 - rx, y1),
        ),
        (
            Vec2::new(x0 + rx, y1),
            Vec2::new(x0 + rx - k * rx, y1),
            Vec2::new(x0, y1 - ry + k * ry),
            Vec2::new(x0, y1 - ry),
        ),
    ];
    let mut out = Vec::new();
    for (p0, p1, p2, p3) in corners {
        let n = ((p0.distance(p1) + p1.distance(p2) + p2.distance(p3)) / FLAT).ceil().clamp(4.0, 2048.0) as usize;
        for i in 0..=n {
            out.push(cubic(p0, p1, p2, p3, i as f32 / n as f32));
        }
    }
    out
}

fn cubic(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let u = 1.0 - t;
    p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t)
}

/// The slopes at each point of an open cubic spline through `pts`, its knots evenly spaced and its ends
/// natural. Solved by sweeps (the system is diagonally dominant).
fn spline_slopes(pts: &[Vec2]) -> Vec<Vec2> {
    let n = pts.len();
    let at = |i: usize| pts.get(i.min(n.saturating_sub(1))).copied().unwrap_or(Vec2::ZERO);
    let mut d = vec![Vec2::ZERO; n];
    for _ in 0..64 {
        for i in 0..n {
            let prev = i.checked_sub(1).and_then(|k| d.get(k)).copied().unwrap_or(Vec2::ZERO);
            let next = d.get(i + 1).copied().unwrap_or(Vec2::ZERO);
            let v = if i == 0 {
                ((at(1) - at(0)) * 3.0 - next) * 0.5
            } else if i + 1 == n {
                ((at(i) - at(i - 1)) * 3.0 - prev) * 0.5
            } else {
                ((at(i + 1) - at(i - 1)) * 3.0 - prev - next) * 0.25
            };
            if let Some(x) = d.get_mut(i) {
                *x = v;
            }
        }
    }
    d
}

fn hermite(p0: Vec2, p1: Vec2, d0: Vec2, d1: Vec2, t: f32) -> Vec2 {
    let (t2, t3) = (t * t, t * t * t);
    p0 * (2.0 * t3 - 3.0 * t2 + 1.0) + d0 * (t3 - 2.0 * t2 + t) + p1 * (-2.0 * t3 + 3.0 * t2) + d1 * (t3 - t2)
}

/// A smooth closed curve through `pts`, as points: a spline, each piece shaped by the three points either side
/// of it (measured on two curve balloons: their lines run along it within their own width).
pub fn closed_spline(pts: &[Vec2]) -> Vec<Vec2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let points: Vec<CurvePoint> = pts.iter().map(|p| CurvePoint::new(*p, false)).collect();
    curve_line(CurveKind::Spline, &points, true)
}

/// A smooth open curve through `pts` (a cubic spline on even knots, its ends natural), as points.
pub fn open_spline(pts: &[Vec2]) -> Vec<Vec2> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let d = spline_slopes(pts);
    let mut out = Vec::new();
    for i in 0..n - 1 {
        let (Some(&p0), Some(&p1), Some(&d0), Some(&d1)) = (pts.get(i), pts.get(i + 1), d.get(i), d.get(i + 1)) else {
            continue;
        };
        let steps = ((p0.distance(p1) + (d0.length() + d1.length()) / 3.0) / FLAT).ceil().clamp(2.0, 2048.0) as usize;
        for s in 0..steps {
            out.push(hermite(p0, p1, d0, d1, s as f32 / steps as f32));
        }
    }
    out.extend(pts.last().copied());
    out
}

/// A tail's path from its press to its tip, as points.
pub fn tail_path(points: &[Vec2], bend: TailBend) -> Vec<Vec2> {
    match (bend, points.len()) {
        (_, 0 | 1) => points.to_vec(),
        (TailBend::Straight, _) => {
            vec![points.first().copied().unwrap_or(Vec2::ZERO), points.last().copied().unwrap_or(Vec2::ZERO)]
        }
        (TailBend::Polyline, _) => points.to_vec(),
        (TailBend::Spline, _) => open_spline(points),
    }
}

/// A tail's wedge: `width` wide at its press narrowing evenly to a point at its tip, as a closed
/// outline.
pub fn wedge(points: &[Vec2], bend: TailBend, width: f32) -> Vec<Vec2> {
    let path = tail_path(points, bend);
    if path.len() < 2 {
        return Vec::new();
    }
    let total: f32 = path.windows(2).map(|w| w.first().zip(w.get(1)).map_or(0.0, |(a, b)| a.distance(*b))).sum();
    if total < 0.5 {
        return Vec::new();
    }
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut s = 0.0;
    let n = path.len();
    for i in 0..n {
        let p = path.get(i).copied().unwrap_or(Vec2::ZERO);
        let prev = path.get(i.saturating_sub(1)).copied().unwrap_or(p);
        let next = path.get((i + 1).min(n - 1)).copied().unwrap_or(p);
        if i > 0 {
            s += prev.distance(p);
        }
        let dir = (next - prev).normalized_or(Vec2::new(1.0, 0.0));
        let normal = Vec2::new(-dir.y, dir.x);
        let half = width.max(0.0) / 2.0 * (1.0 - s / total).max(0.0);
        if i + 1 == n {
            left.push(p);
        } else {
            left.push(p + normal * half);
            right.push(p - normal * half);
        }
    }
    right.reverse();
    left.extend(right);
    left
}

/// A thought tail's bubbles from its press to its tip: each one's middle, width and height
/// (measured: 20 level ellipses over a 377 px tail 30 wide, shrinking evenly from 0.92 of the
/// width to 0.36, 1.95 times as wide as tall, each the next's width on).
pub fn thought_bubbles(points: &[Vec2], width: f32) -> Vec<(Vec2, f32, f32)> {
    let path = tail_path(points, TailBend::Spline);
    let total: f32 = path.windows(2).map(|w| w.first().zip(w.get(1)).map_or(0.0, |(a, b)| a.distance(*b))).sum();
    let width = if width.is_finite() { width.clamp(1.0, 1000.0) } else { 30.0 };
    if total < 1.0 {
        return Vec::new();
    }
    let (w0, w1) = (0.92 * width, 0.36 * width);
    let first = 0.6 * w0;
    let mut out = Vec::new();
    let mut s = first.min(total);
    // the bubbles' widths shrink evenly from the first to the tip
    let width_at = |s: f32| w0 + (w1 - w0) * ((s - first) / (total - first).max(1.0)).clamp(0.0, 1.0);
    while out.len() < 512 {
        let w = width_at(s);
        out.push((point_along(&path, s), w, w / 1.95));
        let step = w;
        if s >= total || step < 0.5 {
            break;
        }
        s = (s + step).min(total);
    }
    out
}

/// The point `s` along polyline `path`.
fn point_along(path: &[Vec2], s: f32) -> Vec2 {
    let mut left = s.max(0.0);
    for w in path.windows(2) {
        let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
        let d = a.distance(*b);
        if left <= d && d > 0.0 {
            return a.lerp(*b, left / d);
        }
        left -= d;
    }
    path.last().copied().unwrap_or(Vec2::ZERO)
}

/// Whether point `p` is inside closed outline `poly` (even-odd).
pub fn inside(poly: &[Vec2], p: Vec2) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut c = false;
    for i in 0..n {
        let (Some(a), Some(b)) = (poly.get(i), poly.get((i + 1) % n)) else { continue };
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            c = !c;
        }
    }
    c
}

/// The bounds of `pts` (x0, y0, x1, y1).
pub fn bounds(pts: &[Vec2]) -> Option<(f32, f32, f32, f32)> {
    let mut it = pts.iter().filter(|p| p.is_finite());
    let first = it.next()?;
    Some(
        it.fold((first.x, first.y, first.x, first.y), |(a, b, c, d), p| {
            (a.min(p.x), b.min(p.y), c.max(p.x), d.max(p.y))
        }),
    )
}

/// A field of numbers over a box of pixels.
struct Field {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    v: Vec<f32>,
}

impl Field {
    fn new(x0: i32, y0: i32, x1: i32, y1: i32, fill: f32) -> Field {
        let (w, h) = ((x1 - x0).max(0), (y1 - y0).max(0));
        Field { x0, y0, w, h, v: vec![fill; (w as usize) * (h as usize)] }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (lx, ly) = (x - self.x0, y - self.y0);
        (lx >= 0 && ly >= 0 && lx < self.w && ly < self.h).then(|| (ly as usize) * (self.w as usize) + lx as usize)
    }

    fn get(&self, x: i32, y: i32) -> Option<f32> {
        self.index(x, y).and_then(|i| self.v.get(i).copied())
    }

    fn get_mut(&mut self, x: i32, y: i32) -> Option<&mut f32> {
        let i = self.index(x, y)?;
        self.v.get_mut(i)
    }
}

/// The signed distance to closed outline `poly` over field box `b` (negative inside), exact
/// within `reach` of the outline, ±infinity beyond.
fn signed_distance(poly: &[Vec2], b: (i32, i32, i32, i32), reach: f32) -> Field {
    let (x0, y0, x1, y1) = b;
    let mut d = Field::new(x0, y0, x1, y1, f32::INFINITY);
    let n = poly.len();
    if n < 2 {
        return d;
    }
    for i in 0..n {
        let (Some(a), Some(c)) = (poly.get(i), poly.get((i + 1) % n)) else { continue };
        let (lo_x, hi_x) = (a.x.min(c.x) - reach, a.x.max(c.x) + reach);
        let (lo_y, hi_y) = (a.y.min(c.y) - reach, a.y.max(c.y) + reach);
        let ab = *c - *a;
        let len2 = ab.dot(ab);
        for y in (lo_y.floor() as i32).max(y0)..=(hi_y.ceil() as i32).min(y1 - 1) {
            for x in (lo_x.floor() as i32).max(x0)..=(hi_x.ceil() as i32).min(x1 - 1) {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let t = if len2 > 0.0 { ((p - *a).dot(ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let dist = p.distance(*a + ab * t);
                if let Some(v) = d.get_mut(x, y)
                    && dist < *v
                {
                    *v = dist;
                }
            }
        }
    }
    // the inside by rows (even-odd crossings at the pixels' middles)
    let mut xs: Vec<f32> = Vec::new();
    for y in y0..y1 {
        let cy = y as f32 + 0.5;
        xs.clear();
        for i in 0..n {
            let (Some(a), Some(c)) = (poly.get(i), poly.get((i + 1) % n)) else { continue };
            if (a.y > cy) != (c.y > cy) {
                xs.push(a.x + (cy - a.y) / (c.y - a.y) * (c.x - a.x));
            }
        }
        xs.sort_by(f32::total_cmp);
        for [l, r] in xs.as_chunks::<2>().0 {
            let from = ((l - 0.5).ceil() as i32).max(x0);
            let to = ((r - 0.5).ceil() as i32).min(x1);
            for x in from..to {
                if let Some(v) = d.get_mut(x, y) {
                    *v = -*v;
                }
            }
        }
    }
    d
}

/// A smooth noise in -1..1 over the plane (for the rough line), our own.
fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |dx: i32, dy: i32| pixel_hash(xi as i32 + dx, yi as i32 + dy, seed) * 2.0 - 1.0;
    let top = h(0, 0) + (h(1, 0) - h(0, 0)) * sx;
    let bottom = h(0, 1) + (h(1, 1) - h(0, 1)) * sx;
    top + (bottom - top) * sy
}

/// Lays premultiplied colour `c` at coverage `a` over pixel (x, y) of `r`.
fn lay(r: &mut Raster, x: i32, y: i32, c: Rgba, a: f32) {
    if a <= 0.0 || x < 0 || y < 0 || x >= r.width() as i32 || y >= r.height() as i32 {
        return;
    }
    let under = r.pixel(x as u32, y as u32);
    r.set_pixel(x as u32, y as u32, laid(under, c, a));
}

/// Premultiplied colour `c` at coverage `a` over pixel `under`.
fn laid(under: [u8; 4], c: Rgba, a: f32) -> [u8; 4] {
    if a <= 0.0 {
        return under;
    }
    let a = (a * c.a).clamp(0.0, 1.0);
    let mix = |src: f32, dst: u8| (src * a * 255.0 + f32::from(dst) * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
    [
        mix(c.r, under[0]),
        mix(c.g, under[1]),
        mix(c.b, under[2]),
        (a * 255.0 + f32::from(under[3]) * (1.0 - a)).round().clamp(0.0, 255.0) as u8,
    ]
}

/// Lays premultiplied picture `top` over `r` (both the canvas's size), tile by tile where `top`
/// has pixels.
pub fn lay_over(r: &mut Raster, top: &Raster) {
    let rect = top.painted_bounds();
    if rect.is_empty() {
        return;
    }
    for y in rect.y0.max(0)..rect.y1.min(r.height() as i32) {
        for x in rect.x0.max(0)..rect.x1.min(r.width() as i32) {
            let t = top.pixel(x as u32, y as u32);
            if t[3] == 0 {
                continue;
            }
            let u = r.pixel(x as u32, y as u32);
            let k = 1.0 - f32::from(t[3]) / 255.0;
            let mix = |a: u8, b: u8| (f32::from(a) + f32::from(b) * k).round().clamp(0.0, 255.0) as u8;
            r.set_pixel(x as u32, y as u32, [mix(t[0], u[0]), mix(t[1], u[1]), mix(t[2], u[2]), mix(t[3], u[3])]);
        }
    }
}

/// The coverage of a band `half` wide either side of an outline at distance `d`, falling to
/// clear over `edge` inside its rim (none: in or out by the pixel's middle).
fn band(d: f32, half: f32, edge: f32) -> f32 {
    if edge <= 0.0 {
        return if d.abs() <= half { 1.0 } else { 0.0 };
    }
    ((half - d.abs()) / edge).clamp(0.0, 1.0)
}

/// A closed outline of a balloon layer (a balloon's, or one of its tails' wedges), looked up tile by tile.
struct Part {
    balloon: usize,
    poly: Vec<Vec2>,
    /// How far from it its distance is told.
    reach: f32,
    /// The tiles (row by row) its pieces come within reach of, each with the piece; by tile.
    near: Vec<(u32, u32)>,
    /// From row `first` on: where the row's pixels' middles cross it, from left to right.
    first: i32,
    rows: Vec<Vec<f32>>,
}

/// The pixels of box `b` within `reach` of the piece from `a` to `c` (its box grown by it): from and to, both
/// in it.
fn piece_box(a: Vec2, c: Vec2, reach: f32, b: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (lo_x, hi_x) = (a.x.min(c.x) - reach, a.x.max(c.x) + reach);
    let (lo_y, hi_y) = (a.y.min(c.y) - reach, a.y.max(c.y) + reach);
    (
        (lo_x.floor() as i32).max(b.0),
        (lo_y.floor() as i32).max(b.1),
        (hi_x.ceil() as i32).min(b.2 - 1),
        (hi_y.ceil() as i32).min(b.3 - 1),
    )
}

impl Part {
    /// Outline `poly` of balloon number `balloon` as the canvas's pixels in `b` see it, the canvas `cols`
    /// tiles wide.
    fn new(balloon: usize, poly: Vec<Vec2>, reach: f32, b: (i32, i32, i32, i32), cols: u32) -> Part {
        let side = TILE as i32;
        let mut near = Vec::new();
        let ys = poly.iter().map(|p| p.y);
        let (top, bottom) = (ys.clone().fold(f32::INFINITY, f32::min), ys.fold(f32::NEG_INFINITY, f32::max));
        let first = (top.floor() as i32 - 1).max(b.1);
        let last = (bottom.ceil() as i32 + 1).min(b.3);
        let mut rows = vec![Vec::new(); (last - first).max(0) as usize];
        for (i, a) in poly.iter().enumerate() {
            let Some(c) = poly.get((i + 1) % poly.len()) else { continue };
            let (x0, y0, x1, y1) = piece_box(*a, *c, reach, b);
            if x0 <= x1 && y0 <= y1 {
                for ty in y0 / side..=y1 / side {
                    near.extend((x0 / side..=x1 / side).map(|tx| (ty as u32 * cols + tx as u32, i as u32)));
                }
            }
            let from = (a.y.min(c.y).floor() as i32 - 1).max(first);
            let to = (a.y.max(c.y).ceil() as i32 + 1).min(last);
            for y in from..to {
                let cy = y as f32 + 0.5;
                if (a.y > cy) != (c.y > cy)
                    && let Some(row) = rows.get_mut((y - first) as usize)
                {
                    row.push(a.x + (cy - a.y) / (c.y - a.y) * (c.x - a.x));
                }
            }
        }
        near.sort_unstable();
        rows.iter_mut().for_each(|r| r.sort_by(f32::total_cmp));
        Part { balloon, poly, reach, near, first, rows }
    }

    /// The runs of row `y`'s pixels inside it (even-odd), each from its first to past its last.
    fn runs(&self, y: i32) -> impl Iterator<Item = (i32, i32)> {
        let row = usize::try_from(y - self.first).ok().and_then(|k| self.rows.get(k));
        row.into_iter()
            .flat_map(|r| r.as_chunks::<2>().0)
            .map(|[l, r]| ((l - 0.5).ceil() as i32, (r - 0.5).ceil() as i32))
    }

    /// Its pieces near tile number `tile`.
    fn pieces(&self, tile: u32) -> &[(u32, u32)] {
        let from = self.near.partition_point(|n| n.0 < tile);
        let to = self.near.partition_point(|n| n.0 <= tile);
        self.near.get(from..to).unwrap_or_default()
    }

    /// The signed distance to it of the pixels `b` of tile `at` (row by row in `d`, the tile's side a row):
    /// negative inside, exact near its pieces `near`, ±infinity elsewhere.
    fn distances(&self, near: &[(u32, u32)], at: (i32, i32), b: (i32, i32, i32, i32), d: &mut [f32]) {
        let side = TILE as usize;
        let row_of = |y: i32| (y - at.1) as usize * side;
        // (the squares first, the roots of the least of them after)
        let mut least = vec![f64::INFINITY; d.len()];
        for (_, i) in near {
            let i = *i as usize;
            let (Some(a), Some(c)) = (self.poly.get(i), self.poly.get((i + 1) % self.poly.len())) else { continue };
            let (x0, y0, x1, y1) = piece_box(*a, *c, self.reach, b);
            let ab = *c - *a;
            let len2 = ab.dot(ab);
            for y in y0..=y1 {
                let from = row_of(y) + (x0 - at.0) as usize;
                let Some(row) = least.get_mut(from..from + (x1 + 1 - x0).max(0) as usize) else { continue };
                for (x, v) in (x0..).zip(row) {
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let t = if len2 > 0.0 { ((p - *a).dot(ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
                    let off = p - (*a + ab * t);
                    let (dx, dy) = (f64::from(off.x), f64::from(off.y));
                    *v = v.min(dx * dx + dy * dy);
                }
            }
        }
        d.iter_mut().zip(least).for_each(|(d, v)| *d = v.sqrt() as f32);
        for y in b.1..b.3 {
            for (from, to) in self.runs(y) {
                let (from, to) = (from.max(b.0), to.min(b.2));
                if from < to
                    && let Some(row) = d.get_mut(row_of(y) + (from - at.0) as usize..row_of(y) + (to - at.0) as usize)
                {
                    row.iter_mut().for_each(|v| *v = -*v);
                }
            }
        }
    }
}

/// Pixel (`x`, `y`) of a balloon layer, `d` from the merged outline where balloon `bl`'s is nearest.
fn balloon_pixel(bl: &Balloon, d: f32, x: i32, y: i32) -> [u8; 4] {
    let mut px = [0; 4];
    if !d.is_finite() && d > 0.0 {
        return px;
    }
    if bl.draw_fill {
        let cover = (0.5 - d).clamp(0.0, 1.0);
        px = laid(px, bl.fill_colour, cover * bl.fill_opacity.clamp(0.0, 1.0));
    }
    if bl.draw_line && d.is_finite() {
        let mut half = bl.line / 2.0;
        if bl.rough {
            // measured on the rough balloon: its ink 4.7 px wide on average, varying by
            // 1.0 px over about 17 px of outline
            half *= 1.16 + 0.6 * value_noise(x as f32 / 18.0, y as f32 / 18.0, 0x5EED);
        }
        px = laid(px, bl.line_colour, band(d, half, bl.edge));
    }
    px
}

/// Tile `tx`, `ty` of a layer of `balloons` whose outlines `parts` are merged into one, its pixels in `b`
/// alone; none where nothing is. A tile no line comes near is one colour, or nothing.
fn balloon_tile(
    balloons: &[Balloon],
    parts: &[Part],
    b: (i32, i32, i32, i32),
    (tx, ty): (u32, u32),
    cols: u32,
) -> Option<Box<[u8]>> {
    let side = TILE as i32;
    let at = (tx as i32 * side, ty as i32 * side);
    let here = (b.0.max(at.0), b.1.max(at.1), b.2.min(at.0 + side), b.3.min(at.1 + side));
    if here.0 >= here.2 || here.1 >= here.3 {
        return None;
    }
    // how far the merged outline is and whose is nearest: the same all over, until a line comes near
    let mut all = (f32::INFINITY, None::<usize>);
    let mut each: Vec<(f32, Option<usize>)> = Vec::new();
    let mut d = Vec::new();
    for p in parts {
        let near = p.pieces(ty * cols + tx);
        if near.is_empty() {
            // wholly inside it, or wholly outside
            if !p.runs(here.1).any(|(from, to)| (from..to).contains(&here.0)) {
                continue;
            }
            if each.is_empty() {
                all = (f32::NEG_INFINITY, Some(p.balloon));
                break;
            }
            for v in each.iter_mut().filter(|v| v.0 > f32::NEG_INFINITY) {
                *v = (f32::NEG_INFINITY, Some(p.balloon));
            }
            continue;
        }
        d.resize((TILE * TILE) as usize, 0.0);
        p.distances(near, at, here, &mut d);
        if each.is_empty() {
            each.resize((TILE * TILE) as usize, all);
        }
        for (v, d) in each.iter_mut().zip(&d) {
            if *d < v.0 {
                *v = (*d, Some(p.balloon));
            }
        }
    }
    let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
    let mut any = false;
    if each.is_empty() {
        let colour = balloon_pixel(balloons.get(all.1?)?, all.0, here.0, here.1);
        any = colour != [0; 4];
        for y in here.1..here.3 {
            let row = ((y - at.1) * side) as usize;
            let run = row + (here.0 - at.0) as usize..row + (here.2 - at.0) as usize;
            if let Some(row) = px.as_chunks_mut::<4>().0.get_mut(run) {
                row.fill(colour);
            }
        }
        return any.then_some(px);
    }
    for (i, (px, (d, whose))) in px.as_chunks_mut::<4>().0.iter_mut().zip(&each).enumerate() {
        let (x, y) = (at.0 + i as i32 % side, at.1 + i as i32 / side);
        if x < here.0 || y < here.1 || x >= here.2 || y >= here.3 {
            continue;
        }
        if let Some(bl) = whose.and_then(|k| balloons.get(k)) {
            *px = balloon_pixel(bl, *d, x, y);
            any |= *px != [0; 4];
        }
    }
    any.then_some(px)
}

/// Draws `balloons` (one layer's) on a clear `width` × `height` raster: overlapping balloons and
/// their tails' wedges merged into one outline, each part's line and fill its own balloon's; the
/// thought tails' bubbles over them. Worked out tile by tile, several at once: a balloon costs what is near
/// its line, not the box round all of them.
pub fn render_balloons(balloons: &[Balloon], width: u32, height: u32) -> Raster {
    let mut r = Raster::new(width, height);
    let Some(all) = balloons
        .iter()
        .filter_map(Balloon::bounds)
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
    else {
        return r;
    };
    let b = (
        (all.0.floor() as i32).max(0),
        (all.1.floor() as i32).max(0),
        (all.2.ceil() as i32 + 1).min(width as i32),
        (all.3.ceil() as i32 + 1).min(height as i32),
    );
    if b.0 >= b.2 || b.1 >= b.3 {
        return r;
    }
    let cols = r.grid().0;
    // each balloon's outline, then its tails'
    let parts: Vec<Vec<Part>> = crate::par::map(&(0..balloons.len()).collect::<Vec<_>>(), |&i| {
        let Some(bl) = balloons.get(i) else { return Vec::new() };
        let tails = bl.tails.iter().filter(|t| !t.thought).map(|t| wedge(&t.points, t.bend, t.width));
        std::iter::once(bl.outline())
            .chain(tails)
            .filter(|p| p.len() >= 3)
            .map(|p| Part::new(i, p, bl.line * 0.75 + 2.0, b, cols))
            .collect()
    });
    let parts: Vec<Part> = parts.into_iter().flatten().collect();
    let at: Vec<(u32, u32)> = r.tiles_in(IRect::new(b.0, b.1, b.2, b.3)).collect();
    let made = crate::par::map(&at, |&t| balloon_tile(balloons, &parts, b, t, cols).map(crate::raster::Px::packed));
    let mut flats = crate::raster::Flats::default();
    for ((tx, ty), px) in at.into_iter().zip(made) {
        if let Some(px) = px {
            r.set_tile(tx, ty, flats.tile(px));
        }
    }
    // the thought tails' bubbles, each its own fill and line, over the balloons
    for bl in balloons {
        for t in bl.tails.iter().filter(|t| t.thought) {
            for (c, w, h) in thought_bubbles(&t.points, t.width) {
                let poly = ellipse_points(c, w / 2.0, h / 2.0);
                let m = bl.line / 2.0 + 2.0;
                let bb = (
                    ((c.x - w / 2.0 - m).floor() as i32).max(0),
                    ((c.y - h / 2.0 - m).floor() as i32).max(0),
                    ((c.x + w / 2.0 + m).ceil() as i32).min(width as i32),
                    ((c.y + h / 2.0 + m).ceil() as i32).min(height as i32),
                );
                if bb.0 >= bb.2 || bb.1 >= bb.3 {
                    continue;
                }
                let d = signed_distance(&poly, bb, bl.line * 0.75 + 2.0);
                for y in bb.1..bb.3 {
                    for x in bb.0..bb.2 {
                        let Some(v) = d.get(x, y) else { continue };
                        if bl.draw_fill {
                            lay(&mut r, x, y, bl.fill_colour, (0.5 - v).clamp(0.0, 1.0) * bl.fill_opacity);
                        }
                        if bl.draw_line && v.is_finite() {
                            lay(&mut r, x, y, bl.line_colour, band(v, bl.line / 2.0, bl.edge));
                        }
                    }
                }
            }
        }
    }
    r.drop_clear_tiles();
    r
}

/// The topmost balloon in `balloons` under canvas point `p`.
pub fn balloon_at(balloons: &[Balloon], p: Vec2) -> Option<usize> {
    balloons.iter().rposition(|b| b.contains(p))
}

// ---- focus lines, speed lines and flashes ----

/// Which family of lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamKind {
    /// Along rays from a middle (focus lines and flashes).
    Focus,
    /// Parallel, across a reference line (speed lines).
    Speed,
}

/// Where a line lies against the reference shape: from it outward (focus: its inner side;
/// speed: its start), centred on it, or ending on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BasePoint {
    Start,
    Middle,
    End,
}

impl BasePoint {
    pub fn from_code(c: u8) -> BasePoint {
        match c {
            1 => BasePoint::Middle,
            2 => BasePoint::End,
            _ => BasePoint::Start,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            BasePoint::Start => 0,
            BasePoint::Middle => 1,
            BasePoint::End => 2,
        }
    }
}

/// A focus or speed lines tool's settings (the stored names in the comments).
#[derive(Clone, Debug, PartialEq)]
pub struct StreamSettings {
    /// The lines' width, pixels (`StreamBrushSize`), and its disarray, a share (`…Disturb`).
    pub size: f32,
    pub size_disarray: Option<f32>,
    /// The gap between lines: degrees round the middle, or pixels along the reference.
    pub gap: f32,
    pub gap_by_angle: bool,
    pub gap_disarray: Option<f32>,
    /// Lines in groups: how many a group, its disarray, and the gap between groups in lines.
    pub group: Option<(f32, Option<f32>, f32)>,
    /// The lines' length, pixels, and its disarray.
    pub length: f32,
    pub length_disarray: Option<f32>,
    /// Lines run on to the canvas's edge.
    pub extend: bool,
    pub base: BasePoint,
    /// How far a line's place along it wanders, pixels (`StreamStartGapDisturb`).
    pub start_disarray: Option<f32>,
    /// An uneven reference: how many teeth, and their height in pixels.
    pub jag: Option<(u32, f32)>,
    /// The lines narrow to nothing over these shares of their length at the start and the end.
    pub taper_in: Option<f32>,
    pub taper_out: Option<f32>,
    /// The middle filled, at this opacity (0..1).
    pub fill: Option<f32>,
    /// Speed lines' angle, degrees (0: across).
    pub angle: f32,
    /// Speed lines' most lines.
    pub max_lines: u32,
    /// The pixels' edges smoothed.
    pub anti_aliasing: bool,
    /// The narrow end's share of the width where the lines taper (measured: the firework's
    /// dots start at 30 % of their size).
    pub taper_least: f32,
    /// Lines laid as soft dots (the firework's, measured): each dot's gap as a share of its size,
    /// and the dots' hardness (0..1).
    pub dots: Option<(f32, f32)>,
}

/// A layer of focus or speed lines: its reference shape, settings, seed and colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Streams {
    pub kind: StreamKind,
    pub settings: StreamSettings,
    /// Focus: the reference ellipse's middle and half axes (`points` empty), or a curve through
    /// `points`. Speed: the reference line's points.
    pub centre: Vec2,
    pub radii: Vec2,
    pub points: Vec<Vec2>,
    pub seed: u64,
    pub colour: Rgba,
    pub fill_colour: Rgba,
    /// Focus: the point the lines run from, when moved off the reference's middle (measured:
    /// the object tool drags it alone).
    pub focus: Option<Vec2>,
    /// The first line's direction round the focus, radians, when set by the object tool's
    /// handle (none: from the seed).
    pub turn: Option<f32>,
    /// Speed: the reference a smooth curve through its points (Make curve), else straight
    /// pieces.
    pub curve: bool,
}

/// One line: its points from start to end and its full width.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamLine {
    pub from: Vec2,
    pub to: Vec2,
    pub width: f32,
}

fn vary(rng: &mut Random, value: f32, disarray: Option<f32>) -> f32 {
    match disarray {
        Some(d) => value * (1.0 + d.clamp(0.0, 1.0) * rng.signed()),
        None => value,
    }
}

impl Streams {
    /// The lines this layer draws on a `width` × `height` canvas (the same each time).
    pub fn lines(&self, width: u32, height: u32) -> Vec<StreamLine> {
        match self.kind {
            StreamKind::Focus => self.focus_lines(width, height),
            StreamKind::Speed => self.speed_lines(width, height),
        }
    }

    /// The gaps between successive lines (grouped), as positions from 0 up to `span`.
    fn positions(&self, rng: &mut Random, span: f32) -> Vec<f32> {
        let s = &self.settings;
        let gap = s.gap.max(if s.gap_by_angle { 0.05 } else { 0.5 });
        let mut out = Vec::new();
        let mut at = rng.unit() * gap;
        let mut in_group = 0usize;
        let mut group_size = s.group.map_or(usize::MAX, |(n, d, _)| vary(rng, n, d).round().max(1.0) as usize);
        while at < span && out.len() < 20_000 {
            out.push(at);
            in_group += 1;
            let step = vary(rng, gap, s.gap_disarray).max(gap * 0.05);
            match s.group {
                Some((n, d, between)) if in_group >= group_size => {
                    at += step * between.max(1.0);
                    in_group = 0;
                    group_size = vary(rng, n, d).round().max(1.0) as usize;
                }
                _ => at += step,
            }
        }
        out
    }

    /// The focus lines' reference outline: the curve through its points, else its ellipse.
    pub fn outline(&self) -> Vec<Vec2> {
        if self.points.len() >= 3 {
            closed_spline(&self.points)
        } else {
            ellipse_points(self.centre, self.radii.x.abs().max(0.5), self.radii.y.abs().max(0.5))
        }
    }

    /// The point the focus lines run from.
    pub fn focus_point(&self) -> Vec2 {
        self.focus.unwrap_or(match bounds(&self.points).filter(|_| self.points.len() >= 3) {
            Some((x0, y0, x1, y1)) => Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0),
            None => self.centre,
        })
    }

    /// The first line's direction round the focus, radians: the handle's when set, else the
    /// seed's (the same each time).
    pub fn first_direction(&self) -> f32 {
        if let Some(t) = self.turn {
            return t;
        }
        let mut rng = Random::new(self.seed);
        let span = if self.settings.gap_by_angle { 360.0 } else { ring_length(&self.outline()) };
        self.positions(&mut rng, span);
        rng.unit() * std::f32::consts::TAU
    }

    fn focus_lines(&self, width: u32, height: u32) -> Vec<StreamLine> {
        let s = &self.settings;
        let mut rng = Random::new(self.seed);
        let c = self.focus_point();
        let ring = self.outline();
        let ellipse = self.points.len() < 3 && self.focus.is_none();
        let (rx, ry) = (self.radii.x.abs().max(0.5), self.radii.y.abs().max(0.5));
        // the farthest the canvas reaches from the middle (where extended lines end)
        let far = [(0.0, 0.0), (width as f32, 0.0), (0.0, height as f32), (width as f32, height as f32)]
            .iter()
            .map(|&(x, y)| Vec2::new(x, y).distance(c))
            .fold(0.0f32, f32::max)
            + 2.0;
        // the reference's directions: by angle, or by distance along its outline
        let directions: Vec<f32> = if s.gap_by_angle {
            self.positions(&mut rng, 360.0).iter().map(|a| a.to_radians()).collect()
        } else {
            let mut lens = vec![0.0f32];
            for i in 0..ring.len() {
                let (Some(a), Some(b)) = (ring.get(i), ring.get((i + 1) % ring.len())) else { continue };
                lens.push(lens.last().copied().unwrap_or(0.0) + a.distance(*b));
            }
            let total = lens.last().copied().unwrap_or(0.0);
            // the handle's direction moves where along the outline the first line falls
            let start = self.turn.map_or(0.0, |t| {
                let dir = Vec2::new(t.cos(), t.sin());
                let along = |k: usize| ring.get(k).map_or(-2.0, |p| (*p - c).normalized_or(Vec2::ZERO).dot(dir));
                let k = (0..ring.len()).max_by(|&a, &b| along(a).total_cmp(&along(b))).unwrap_or(0);
                lens.get(k).copied().unwrap_or(0.0)
            });
            self.positions(&mut rng, total)
                .iter()
                .map(|&d| {
                    let d = if total > 0.0 { (d + start).rem_euclid(total) } else { d };
                    let k = lens.partition_point(|&l| l <= d).saturating_sub(1).min(ring.len().saturating_sub(1));
                    let p = ring.get(k).copied().unwrap_or(c);
                    (p.y - c.y).atan2(p.x - c.x)
                })
                .collect()
        };
        let seeded = rng.unit() * std::f32::consts::TAU;
        let turn = self.turn.unwrap_or(seeded);
        directions
            .into_iter()
            .map(|a| {
                let a = a + if s.gap_by_angle { turn } else { 0.0 };
                let d = Vec2::new(a.cos(), a.sin());
                // the reference's reach along this ray from the focus
                let mut re = if ellipse {
                    1.0 / ((d.x / rx).powi(2) + (d.y / ry).powi(2)).sqrt()
                } else {
                    ray_reach(&ring, c, d)
                };
                // an uneven reference: its Number of teeth round the reference, straight up and
                // down from Height/2 inside to Height/2 outside, furthest out 6° below the right
                // (measured: dense focus lines' inner ends -145..+160 px for 6 teeth of 300, the
                // peaks 6° below the right for 2 and 6 teeth alike; the flash pattern's ends 80 px
                // in to 94 px out of its ellipse, 32 teeth of 200)
                if let Some((teeth, h)) = s.jag {
                    let f = ((a - JAG_PEAK.to_radians()) / std::f32::consts::TAU * teeth.max(1) as f32).rem_euclid(1.0);
                    let tooth = (2.0 * f - 1.0).abs();
                    re += h * (tooth - 0.5);
                }
                let offset = s.start_disarray.map_or(0.0, |w| w * rng.signed());
                let len = vary(&mut rng, s.length, s.length_disarray).max(1.0);
                let r0 = re + offset;
                let (mut a0, mut a1) = match s.base {
                    BasePoint::Start => (r0, r0 + len),
                    BasePoint::Middle => (r0 - len / 2.0, r0 + len / 2.0),
                    BasePoint::End => (r0 - len, r0),
                };
                if s.extend {
                    a1 = a1.max(far);
                }
                a0 = a0.max(0.0);
                let w = vary(&mut rng, s.size, s.size_disarray).max(0.1);
                StreamLine { from: c + d * a0, to: c + d * a1.max(a0), width: w }
            })
            .filter(|l| l.from.distance(l.to) >= 0.5)
            .collect()
    }

    fn speed_lines(&self, width: u32, height: u32) -> Vec<StreamLine> {
        let s = &self.settings;
        let mut rng = Random::new(self.seed);
        let a = s.angle.to_radians();
        let d = Vec2::new(a.cos(), a.sin());
        let n = Vec2::new(-d.y, d.x);
        let path = if self.curve { open_spline(&self.points) } else { self.points.clone() };
        let Some((lo, hi)) = path
            .iter()
            .map(|p| p.dot(n))
            .fold(None, |acc: Option<(f32, f32)>, v| Some(acc.map_or((v, v), |(l, h)| (l.min(v), h.max(v)))))
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for m in self.positions(&mut rng, (hi - lo).max(0.0)) {
            if out.len() >= s.max_lines.max(1) as usize {
                break;
            }
            let m = lo + m;
            // where the reference line stands at this height
            let q = path
                .windows(2)
                .find_map(|w| {
                    let (p0, p1) = (*w.first()?, *w.get(1)?);
                    let (v0, v1) = (p0.dot(n), p1.dot(n));
                    ((v0 - m) * (v1 - m) <= 0.0 && (v1 - v0).abs() > 1e-6).then(|| p0.lerp(p1, (m - v0) / (v1 - v0)))
                })
                .or_else(|| path.first().copied())
                .unwrap_or(Vec2::ZERO);
            let q = q + d * s.start_disarray.map_or(0.0, |w| w * rng.signed());
            let len = vary(&mut rng, s.length, s.length_disarray).max(1.0);
            let (mut t0, mut t1) = match s.base {
                BasePoint::Start => (0.0, len),
                BasePoint::Middle => (-len / 2.0, len / 2.0),
                BasePoint::End => (-len, 0.0),
            };
            if s.extend {
                // across the whole canvas through q
                let (mut lo_t, mut hi_t) = (f32::NEG_INFINITY, f32::INFINITY);
                for (pv, dv, size) in [(q.x, d.x, width as f32), (q.y, d.y, height as f32)] {
                    if dv.abs() > 1e-6 {
                        let (ta, tb) = ((-2.0 - pv) / dv, (size + 2.0 - pv) / dv);
                        lo_t = lo_t.max(ta.min(tb));
                        hi_t = hi_t.min(ta.max(tb));
                    }
                }
                if lo_t.is_finite() && hi_t.is_finite() && lo_t < hi_t {
                    (t0, t1) = (t0.min(lo_t), t1.max(hi_t));
                }
            }
            let w = vary(&mut rng, s.size, s.size_disarray).max(0.1);
            out.push(StreamLine { from: q + d * t0, to: q + d * t1, width: w });
        }
        out
    }

    /// Draws the lines (and the middle's fill) on a clear `width` × `height` raster.
    pub fn render(&self, width: u32, height: u32) -> Raster {
        let mut r = Raster::new(width, height);
        let s = &self.settings;
        if let (Some(op), StreamKind::Focus) = (s.fill, self.kind) {
            let ring = self.outline();
            if let Some((x0, y0, x1, y1)) = bounds(&ring) {
                for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(height as i32) {
                    for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(width as i32) {
                        if inside(&ring, Vec2::new(x as f32 + 0.5, y as f32 + 0.5)) {
                            lay(&mut r, x, y, self.fill_colour, op.clamp(0.0, 1.0));
                        }
                    }
                }
            }
        }
        for line in self.lines(width, height) {
            match s.dots {
                Some((gap, hardness)) => draw_dots(&mut r, &line, s, gap, hardness, self.colour),
                None => draw_tapered(&mut r, &line, s.taper_in, s.taper_out, s.anti_aliasing, self.colour),
            }
        }
        r.drop_clear_tiles();
        r
    }
}

/// The length of closed outline `ring`.
fn ring_length(ring: &[Vec2]) -> f32 {
    (0..ring.len()).filter_map(|i| Some(ring.get(i)?.distance(*ring.get((i + 1) % ring.len())?))).sum()
}

/// How far along the ray from `c` in direction `d` it first meets closed outline `ring` (0 when
/// it misses).
fn ray_reach(ring: &[Vec2], c: Vec2, d: Vec2) -> f32 {
    let mut best: Option<f32> = None;
    for i in 0..ring.len() {
        let (Some(&a), Some(&b)) = (ring.get(i), ring.get((i + 1) % ring.len())) else { continue };
        let e = b - a;
        let den = d.cross(e);
        if den.abs() < 1e-9 {
            continue;
        }
        let w = a - c;
        let t = w.cross(e) / den;
        let u = w.cross(d) / den;
        if t > 0.0 && (0.0..=1.0).contains(&u) && best.is_none_or(|x| t < x) {
            best = Some(t);
        }
    }
    best.unwrap_or(0.0)
}

/// Draws one line on `r` as soft dots (the firework's, measured): each dot's size and density
/// grow with the line's taper from its least share, the next dot `gap` of its size on.
fn draw_dots(r: &mut Raster, l: &StreamLine, s: &StreamSettings, gap: f32, hardness: f32, c: Rgba) {
    let ab = l.to - l.from;
    let len = ab.length();
    if len < 0.5 || !len.is_finite() {
        return;
    }
    let dir = ab * (1.0 / len);
    let least = s.taper_least.clamp(0.0, 1.0);
    let tin = s.taper_in.map_or(0.0, |t| t.clamp(0.0, 1.0) * len);
    let share = |t: f32| if tin > 0.0 && t < tin { least + (1.0 - least) * t / tin } else { 1.0 };
    let (w, h) = (r.width() as i32, r.height() as i32);
    let mut t = 0.0f32;
    let mut n = 0;
    while t <= len && n < 4096 {
        let k = share(t);
        let size = (l.width * k).max(0.5);
        let shape = crate::tip::Shape {
            radius: size / 2.0,
            thickness: 1.0,
            vertical: false,
            angle: 0.0,
            hardness,
            edge: 1.5,
            picture: None,
            flip_x: false,
            flip_y: false,
            strip: None,
        };
        let p = l.from + dir * t;
        let reach = shape.reach().ceil() as i32;
        let (px, py) = (p.x.floor() as i32, p.y.floor() as i32);
        for y in (py - reach).max(0)..(py + reach + 1).min(h) {
            for x in (px - reach).max(0)..(px + reach + 1).min(w) {
                let cover = shape.coverage(x as f32 + 0.5 - p.x, y as f32 + 0.5 - p.y);
                if cover > 0.0 {
                    lay(r, x, y, c, cover * k);
                }
            }
        }
        t += (size * gap).max(1.0);
        n += 1;
    }
}

/// Draws one line on `r`: its full width narrowing straight to nothing over `taper_in` of its
/// length at the start and `taper_out` at the end.
fn draw_tapered(r: &mut Raster, l: &StreamLine, taper_in: Option<f32>, taper_out: Option<f32>, aa: bool, c: Rgba) {
    let ab = l.to - l.from;
    let len = ab.length();
    if len < 0.5 || !len.is_finite() {
        return;
    }
    let dir = ab * (1.0 / len);
    let n = Vec2::new(-dir.y, dir.x);
    let half = l.width / 2.0 + 1.0;
    let corners = [l.from + n * half, l.to + n * half, l.to - n * half, l.from - n * half];
    let Some((_, y0, _, y1)) = bounds(&corners) else { return };
    let (w, h) = (r.width() as i32, r.height() as i32);
    let (tin, tout) =
        (taper_in.map_or(0.0, |t| t.clamp(0.0, 1.0) * len), taper_out.map_or(0.0, |t| t.clamp(0.0, 1.0) * len));
    let mut xs: Vec<f32> = Vec::new();
    for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32 + 1).min(h) {
        let cy = y as f32 + 0.5;
        xs.clear();
        for i in 0..4 {
            let (Some(a), Some(b)) = (corners.get(i), corners.get((i + 1) % 4)) else { continue };
            if (a.y > cy) != (b.y > cy) {
                xs.push(a.x + (cy - a.y) / (b.y - a.y) * (b.x - a.x));
            }
        }
        if xs.len() < 2 {
            continue;
        }
        let (lo, hi) = xs.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
        for x in ((lo - 1.0).floor() as i32).max(0)..((hi + 1.0).ceil() as i32).min(w) {
            let p = Vec2::new(x as f32 + 0.5, cy) - l.from;
            let t = p.dot(dir);
            if !(0.0..=len).contains(&t) {
                continue;
            }
            let mut width = l.width;
            if tin > 0.0 && t < tin {
                width *= t / tin;
            }
            if tout > 0.0 && len - t < tout {
                width *= (len - t) / tout;
            }
            let d = p.dot(n).abs();
            let cover = if aa {
                (width / 2.0 - d + 0.5).clamp(0.0, 1.0)
            } else if d <= width / 2.0 {
                1.0
            } else {
                0.0
            };
            if cover > 0.0 {
                lay(r, x, y, c, cover);
            }
        }
    }
}

#[cfg(test)]
mod balloon_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn ink(r: &Raster, x: u32, y: u32) -> u8 {
        r.pixel(x, y)[3]
    }

    #[test]
    fn a_full_round_box_is_fuller_than_its_ellipse_and_inside_its_box() {
        let o = rounded_box(200.0, 150.0, 600.0, 400.0, 1.0);
        let (x0, y0, x1, y1) = bounds(&o).unwrap();
        assert!(
            (x0 - 200.0).abs() < 0.1
                && (x1 - 600.0).abs() < 0.1
                && (y0 - 150.0).abs() < 0.1
                && (y1 - 400.0).abs() < 0.1
        );
        // the measured outline's middle line: 88 px above the middle the side stands 159.5 px out,
        // 63 px above it 183.3 (an ellipse's: 142.4 and 178.0)
        for (up, out) in [(88.0, 159.5), (63.0, 183.3)] {
            let row = 275.0 - up;
            let left =
                o.iter().filter(|p| (p.y - row).abs() < 1.0 && p.x < 400.0).map(|p| p.x).fold(f32::INFINITY, f32::min);
            assert!((400.0 - left - out).abs() < 2.0, "{up}: {}", 400.0 - left);
        }
    }

    #[test]
    fn overlapping_balloons_merge_into_one_outline() {
        let a = Balloon::new(
            BalloonShape::Box { from: Vec2::new(10.0, 10.0), to: Vec2::new(110.0, 70.0), round: 1.0, ellipse: false },
            5.0,
            Rgba::BLACK,
            Rgba::WHITE,
        );
        let b = Balloon::new(
            BalloonShape::Box { from: Vec2::new(80.0, 40.0), to: Vec2::new(180.0, 100.0), round: 1.0, ellipse: false },
            5.0,
            Rgba::BLACK,
            Rgba::WHITE,
        );
        // a point of b's outline well inside a
        let inner = rounded_box(10.0, 10.0, 110.0, 70.0, 1.0);
        let p = b.outline().into_iter().find(|p| inside(&inner, *p) && p.x < 95.0 && p.y < 60.0 && p.y > 45.0).unwrap();
        let (x, y) = (p.x as u32, p.y as u32);
        let alone = render_balloons(std::slice::from_ref(&b), 200, 120);
        let both = render_balloons(&[a, b], 200, 120);
        // drawn alone, its line shows; merged with a, it is gone (filled white)
        assert!(ink(&alone, x, y) > 200 && alone.pixel(x, y)[0] < 60, "{:?}", alone.pixel(x, y));
        assert_eq!(both.pixel(x, y), [255, 255, 255, 255]);
    }

    #[test]
    fn the_line_shows_its_measured_ink_across_a_straight_edge() {
        let b = Balloon::new(
            BalloonShape::Box { from: Vec2::new(20.0, 20.0), to: Vec2::new(120.0, 80.0), round: 0.0, ellipse: false },
            5.0,
            Rgba::BLACK,
            Rgba::WHITE,
        );
        let r = render_balloons(&[b], 140, 100);
        // the top edge at y 20, seen over white: 0.67, 1, 1, 0.67 dark across rows 18..21
        // (measured 0.71, 0.97, 0.97, 0.71)
        let dark: Vec<f32> = (16..24)
            .map(|y| {
                let p = r.pixel(60, y);
                (f32::from(p[3]) - f32::from(p[0])) / 255.0
            })
            .collect();
        let total: f32 = dark.iter().sum();
        assert!((total - 3.33).abs() < 0.2, "{total} {dark:?}");
        assert!(
            (dark[2] - 0.67).abs() < 0.05 && dark[3] > 0.95 && dark[4] > 0.95 && (dark[5] - 0.67).abs() < 0.05,
            "{dark:?}"
        );
    }

    #[test]
    fn a_tail_merges_and_opens_the_outline() {
        let mut b = Balloon::new(
            BalloonShape::Box { from: Vec2::new(20.0, 20.0), to: Vec2::new(120.0, 80.0), round: 0.0, ellipse: true },
            5.0,
            Rgba::BLACK,
            Rgba::WHITE,
        );
        b.tails.push(Tail {
            points: vec![Vec2::new(70.0, 60.0), Vec2::new(70.0, 140.0)],
            bend: TailBend::Straight,
            width: 20.0,
            thought: false,
        });
        let r = render_balloons(&[b], 140, 160);
        // where the ellipse's foot was (70, 80) lies inside the tail now: white
        assert_eq!(r.pixel(70, 80), [255, 255, 255, 255]);
        // the tail's sides are drawn below the ellipse
        assert!(ink(&r, 70, 120) > 0);
        assert!((60..66).any(|x| r.pixel(x, 100)[0] < 100 && ink(&r, x, 100) > 200));
    }

    #[test]
    fn a_thought_tail_is_a_chain_of_level_bubbles_as_measured() {
        let bubbles = thought_bubbles(&[Vec2::new(1000.0, 620.0), Vec2::new(1350.0, 760.0)], 30.0);
        // measured: 20 bubbles from 27.7 wide to 10.7, the last at the tip
        assert!((18..=22).contains(&bubbles.len()), "{}", bubbles.len());
        let (c0, w0, h0) = bubbles[0];
        assert!((w0 - 27.6).abs() < 1.0 && (w0 / h0 - 1.95).abs() < 0.01);
        assert!(c0.distance(Vec2::new(1016.9, 626.4)) < 3.0, "{c0:?}");
        let (cl, wl, _) = *bubbles.last().unwrap();
        assert!(cl.distance(Vec2::new(1350.0, 760.0)) < 1.0 && (wl - 10.8).abs() < 1.0);
    }

    fn scattered() -> StreamSettings {
        StreamSettings {
            size: 8.0,
            size_disarray: None,
            gap: 2.0,
            gap_by_angle: true,
            gap_disarray: Some(0.5),
            group: Some((5.0, Some(0.25), 8.0)),
            length: 500.0,
            length_disarray: None,
            extend: true,
            base: BasePoint::Start,
            start_disarray: Some(100.0),
            jag: None,
            taper_in: Some(1.0),
            taper_out: None,
            fill: None,
            angle: 0.0,
            max_lines: 200,
            anti_aliasing: false,
            taper_least: 0.0,
            dots: None,
        }
    }

    #[test]
    fn an_uneven_reference_goes_round_in_straight_teeth_as_measured() {
        // dense focus lines drawn as measured: 4 px apart along a 300 × 200 ellipse, no start
        // disarray, 6 teeth of 300
        let mut set = scattered();
        set.gap = 4.0;
        set.gap_by_angle = false;
        set.gap_disarray = None;
        set.group = None;
        set.start_disarray = None;
        set.jag = Some((6, 300.0));
        let s = Streams {
            kind: StreamKind::Focus,
            settings: set,
            centre: Vec2::new(800.0, 600.0),
            radii: Vec2::new(300.0, 200.0),
            points: Vec::new(),
            seed: 3,
            colour: Rgba::BLACK,
            fill_colour: Rgba::WHITE,
            focus: None,
            turn: None,
            curve: false,
        };
        let c = Vec2::new(800.0, 600.0);
        let off: Vec<(f32, f32)> = s
            .lines(1600, 1200)
            .iter()
            .map(|l| {
                let d = l.from - c;
                let a = d.y.atan2(d.x);
                let reach = 1.0 / ((a.cos() / 300.0).powi(2) + (a.sin() / 200.0).powi(2)).sqrt();
                (a.to_degrees().rem_euclid(360.0), d.length() - reach)
            })
            .collect();
        let lo = off.iter().map(|o| o.1).fold(f32::MAX, f32::min);
        let hi = off.iter().map(|o| o.1).fold(f32::MIN, f32::max);
        // measured: -145 .. +160 (half the height either side)
        assert!((lo + 150.0).abs() < 8.0 && (hi - 150.0).abs() < 8.0, "{lo} {hi}");
        // furthest out 6° below the right and every 60° round, furthest in half a tooth on
        let near = |deg: f32| {
            off.iter().filter(|o| (o.0 - deg).abs() < 2.0 || (o.0 - deg - 360.0).abs() < 2.0).map(|o| o.1).sum::<f32>()
                / off.iter().filter(|o| (o.0 - deg).abs() < 2.0 || (o.0 - deg - 360.0).abs() < 2.0).count().max(1)
                    as f32
        };
        assert!(near(66.0) > 120.0 && near(36.0) < -120.0, "{} {}", near(66.0), near(36.0));
        assert!(near(6.0) > near(0.0) + 40.0, "the peak 6° below the right: {} {}", near(6.0), near(0.0));
    }

    #[test]
    fn scattered_focus_lines_come_in_groups_with_the_measured_gaps() {
        let s = Streams {
            kind: StreamKind::Focus,
            settings: scattered(),
            centre: Vec2::new(800.0, 600.0),
            radii: Vec2::new(200.0, 150.0),
            points: Vec::new(),
            seed: 7,
            colour: Rgba::BLACK,
            fill_colour: Rgba::WHITE,
            focus: None,
            turn: None,
            curve: false,
        };
        let lines = s.lines(1600, 1200);
        // measured: 73 and 82 lines; gaps inside groups 1–3°, between groups about 16°
        assert!((60..=95).contains(&lines.len()), "{}", lines.len());
        let mut angles: Vec<f32> = lines.iter().map(|l| (l.to.y - 600.0).atan2(l.to.x - 800.0).to_degrees()).collect();
        angles.sort_by(f32::total_cmp);
        let gaps: Vec<f32> = angles.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.iter().filter(|g| **g < 4.0).all(|g| *g >= 0.9 && *g <= 3.1));
        let between: Vec<f32> = gaps.iter().copied().filter(|g| *g > 4.0).collect();
        let mean = between.iter().sum::<f32>() / between.len() as f32;
        assert!((12.0..=22.0).contains(&mean), "{mean}");
        // every line reaches past the canvas's corners' distance and starts within 100 px of the ellipse
        for l in &lines {
            assert!(l.to.distance(Vec2::new(800.0, 600.0)) > 999.0);
        }
        // the same seed draws the same lines
        assert_eq!(lines, s.lines(1600, 1200));
    }

    #[test]
    fn speed_lines_fill_the_reference_band_across_the_canvas() {
        let mut set = scattered();
        set.size = 4.0;
        set.size_disarray = Some(0.5);
        set.gap = 30.0;
        set.gap_by_angle = false;
        set.group = Some((3.0, Some(0.25), 4.0));
        set.start_disarray = Some(50.0);
        set.base = BasePoint::Middle;
        set.taper_in = Some(0.2);
        set.taper_out = Some(0.2);
        let s = Streams {
            kind: StreamKind::Speed,
            settings: set,
            centre: Vec2::ZERO,
            radii: Vec2::ZERO,
            points: vec![Vec2::new(800.0, 300.0), Vec2::new(800.0, 900.0)],
            seed: 3,
            colour: Rgba::BLACK,
            fill_colour: Rgba::WHITE,
            focus: None,
            turn: None,
            curve: false,
        };
        let lines = s.lines(1600, 1200);
        // measured: 12 level lines between y 335 and 871, across the whole canvas
        assert!((8..=18).contains(&lines.len()), "{}", lines.len());
        for l in &lines {
            assert!((l.from.y - l.to.y).abs() < 0.01 && (300.0..=900.0).contains(&l.from.y));
            assert!(l.from.x.min(l.to.x) <= 0.0 && l.from.x.max(l.to.x) >= 1600.0);
            assert!((2.0..=6.0).contains(&l.width));
        }
        let r = s.render(1600, 1200);
        // no smoothing: every drawn pixel is fully black
        let y = lines[0].from.y.round() as u32;
        assert_eq!(r.pixel(800, y), [0, 0, 0, 255]);
    }

    #[test]
    fn the_curve_balloon_runs_through_its_points_without_a_corner() {
        let pts = [
            Vec2::new(250.0, 850.0),
            Vec2::new(450.0, 800.0),
            Vec2::new(600.0, 900.0),
            Vec2::new(500.0, 1050.0),
            Vec2::new(300.0, 1000.0),
        ];
        let c = closed_spline(&pts);
        for p in pts {
            assert!(c.iter().map(|q| q.distance(p)).fold(f32::INFINITY, f32::min) < 0.01);
        }
        // through each point it goes on the way it came
        for p in pts {
            let i = c.iter().position(|q| q.distance(p) < 0.01).unwrap();
            let (before, after) = (c[(i + c.len() - 1) % c.len()], c[(i + 1) % c.len()]);
            let (a, b) = ((p - before).normalized_or(p), (after - p).normalized_or(p));
            assert!(a.dot(b) > 0.99, "{p:?}: {a:?} {b:?}");
        }
    }

    #[test]
    fn an_ellipse_balloon_shows_twenty_points_from_its_top_and_bends_where_one_is_dragged() {
        // measured: 20 points every 18 degrees from the top of a 400 x 250 ellipse
        let b = Balloon::new(
            BalloonShape::Box { from: Vec2::new(200.0, 200.0), to: Vec2::new(600.0, 450.0), round: 0.0, ellipse: true },
            5.0,
            Rgba::BLACK,
            Rgba::WHITE,
        );
        let c = b.controls();
        assert_eq!(c.len(), 20);
        assert!(c[0].distance(Vec2::new(400.0, 200.0)) < 0.01);
        assert!(c[1].distance(Vec2::new(461.8, 206.1)) < 0.2, "{:?}", c[1]);
        assert!(c[5].distance(Vec2::new(600.0, 325.0)) < 0.01);
        // the curve through the 20 points keeps to the ellipse within half a pixel
        let curve = Balloon { shape: editable(&b.shape), ..b.clone() };
        let worst = curve
            .outline()
            .iter()
            .map(|p| (((p.x - 400.0) / 200.0).powi(2) + ((p.y - 325.0) / 125.0).powi(2)).sqrt())
            .map(|r| (r - 1.0).abs() * 125.0)
            .fold(0.0f32, f32::max);
        assert!(worst < 0.5, "{worst}");
        // the right point dragged 80 px out: only the curve near it moves (measured)
        let moved = b.with_control_moved(5, Vec2::new(680.0, 325.0));
        let (x0, _, x1, _) = bounds(&moved.outline()).unwrap();
        assert!((x1 - 680.0).abs() < 1.0 && (x0 - 200.0).abs() < 1.0);
        assert_eq!(moved.controls()[0], c[0]);
    }

    #[test]
    fn a_rounded_balloon_shows_its_sides_and_corners_and_a_corner_pulls_its_quarter() {
        let b = Balloon::new(
            BalloonShape::Box {
                from: Vec2::new(800.0, 200.0),
                to: Vec2::new(1200.0, 450.0),
                round: 1.0,
                ellipse: false,
            },
            5.0,
            Rgba::BLACK,
            Rgba::WHITE,
        );
        // measured: the four sides' points on the line and the box's corners off it
        let c = b.controls();
        assert_eq!(c.len(), 8);
        assert_eq!(c[0], Vec2::new(1000.0, 200.0));
        assert_eq!(c[1], Vec2::new(1200.0, 200.0));
        // as edited it draws the same outline as before (within a pixel)
        let same = Balloon { shape: editable(&b.shape), ..b.clone() };
        let a = b.outline();
        for p in same.outline() {
            let d = a.iter().map(|q| q.distance(p)).fold(f32::MAX, f32::min);
            assert!(d < 1.0, "{d}");
        }
        // the top right corner pulled out bulges that quarter only
        let pulled = b.with_control_moved(1, Vec2::new(1260.0, 150.0));
        let (_, y0, x1, y1) = bounds(&pulled.outline()).unwrap();
        assert!(x1 > 1200.5 && y0 < 199.5 && (y1 - 450.0).abs() < 0.5);
    }

    #[test]
    fn focus_lines_run_from_a_moved_focus_and_start_on_the_reference() {
        let mut s = Streams {
            kind: StreamKind::Focus,
            settings: StreamSettings { start_disarray: None, ..scattered() },
            centre: Vec2::new(800.0, 600.0),
            radii: Vec2::new(200.0, 120.0),
            points: Vec::new(),
            seed: 11,
            colour: Rgba::BLACK,
            fill_colour: Rgba::WHITE,
            focus: None,
            turn: None,
            curve: false,
        };
        // the handle fixes the first line's direction: turning it turns every line
        let a = s.first_direction();
        s.turn = Some(a);
        let before = s.lines(1600, 1200);
        s.turn = Some(a + 0.2);
        let turned = s.lines(1600, 1200);
        let angle = |l: &StreamLine| (l.to.y - 600.0).atan2(l.to.x - 800.0);
        let d = (angle(&turned[0]) - angle(&before[0])).rem_euclid(std::f32::consts::TAU);
        assert!((d - 0.2).abs() < 0.01, "{d}");
        // the focus moved alone: the lines point at it and start where their rays leave the ellipse
        s.focus = Some(Vec2::new(880.0, 660.0));
        for l in s.lines(1600, 1200) {
            let dir = (l.to - l.from).normalized_or(Vec2::ZERO);
            let back = (l.from - Vec2::new(880.0, 660.0)).normalized_or(Vec2::ZERO);
            assert!(dir.dot(back) > 0.999);
            let r = ((l.from.x - 800.0) / 200.0).powi(2) + ((l.from.y - 600.0) / 120.0).powi(2);
            assert!((r - 1.0).abs() < 0.03, "{r}");
        }
    }

    #[test]
    fn the_firework_lays_growing_soft_dots_their_gap_twice_their_size() {
        // measured: dots from 30 % of 50 px at the inner end to the whole at the outer, each the
        // next two of its sizes on (gaps 30, 39, 53, 68, 85 px along a 285 px spoke)
        let set =
            StreamSettings { size: 50.0, taper_in: Some(1.0), taper_least: 0.3, dots: Some((2.0, 0.3)), ..scattered() };
        let line = StreamLine { from: Vec2::new(100.0, 300.0), to: Vec2::new(385.0, 300.0), width: 50.0 };
        let mut r = Raster::new(600, 600);
        draw_dots(&mut r, &line, &set, 2.0, 0.3, Rgba::BLACK);
        // the dots' middles along the row: local peaks of coverage
        let row: Vec<u8> = (0..600).map(|x| r.pixel(x, 300)[3]).collect();
        let peaks: Vec<usize> =
            (1..599).filter(|&x| row[x] > 0 && row[x] >= row[x - 1] && row[x] > row[x + 1]).collect();
        assert!((5..=8).contains(&peaks.len()), "{peaks:?}");
        let gaps: Vec<f32> = peaks.windows(2).map(|w| (w[1] - w[0]) as f32).collect();
        assert!(gaps.windows(2).all(|g| g[1] >= g[0]), "{gaps:?}");
        assert!((25.0..=36.0).contains(&gaps[0]), "{gaps:?}");
    }
}
