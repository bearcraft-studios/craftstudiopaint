//! A `.clip` file's balloons and frames: objects of a layer's balloon list, each with a longer
//! header naming its shape's kind (a balloon, a balloon's tail, a frame), its line's brush style
//! and its fill's style, and the line's radius. A balloon list belongs to a text layer (the
//! balloons its texts stand in); a frame folder's list holds its frames, from which the app draws
//! the folder's mask and border lines again (neither is stored).
//!
//! Read: a balloon's outline points (straight pieces, a spline, or quadratic pieces with their
//! handles), its line's width and colour and its fill's colour; a frame's polygon, its line's
//! width and colour. Written as the app writes them: a balloon of side points and corners as
//! quadratic pieces (two points a side, the second's handle the corner), an ellipse as a spline
//! through its control points, other outlines as straight pieces; frames as closed straight
//! outlines with their corners' spikes.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::comic::{Balloon, BalloonShape, CurvePoint, Tail, TailBend};
use craftstudiopaint_engine::frames::FrameBorder;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::vector::CurveKind;

/// The header's size these objects have, where their named fields end, a point's fixed size.
const HEADER: usize = 100;
const NAMED: usize = 76;
const POINT: usize = 88;
const QUAD_POINT: usize = 104;
/// The shapes' kinds (read: 0x130 a balloon, 0x410 a frame, 0x111 a tail; 0x311 a thought
/// balloon's tail, from the format's write-ups: GUESS which tail it is).
pub(super) const BALLOON: u32 = 0x130;
pub(super) const FRAME: u32 = 0x410;
const TAIL: u32 = 0x111;
const THOUGHT_TAIL: u32 = 0x311;
const TAILS: [u32; 2] = [TAIL, THOUGHT_TAIL];
/// The flags word: closed, a balloon list's object, the kind of curve (0x10 straight pieces, 0x20
/// quadratic, 0x80 a spline), and a frame's kept corners (read: 0x1118 a frame, 0x128 a rounded
/// balloon, 0x188 an ellipse).
const CLOSED: u32 = 0x100;
const BALLOON_LIST: u32 = 0x8;
const STRAIGHT: u32 = 0x10;
const QUADRATIC: u32 = 0x20;
const SPLINE: u32 = 0x80;
const KEPT_CORNERS: u32 = 0x1000;
/// A point's flags: a corner, and a corner with its spike.
const CORNER: u32 = 0x1;
const SPIKE: u32 = 0x2;

/// One balloon list object as read: its kind, flags, colours, line radius and points (each its
/// place and, on quadratic pieces, its handle).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Shape {
    pub kind: u32,
    pub flags: u32,
    pub main: Rgba,
    pub sub: Rgba,
    pub radius: f32,
    pub points: Vec<(Vec2, Option<Vec2>)>,
    /// Which of them are corners.
    pub corners: Vec<bool>,
    /// Its box's middle, as the file keeps it (a text in this balloon keeps its box about it).
    pub middle: Vec2,
    /// Its line's brush style's number (0: none), its opacity (0..1) and whether every point is
    /// as this app writes one: no flags beyond a corner's, the pen's and the line's shares whole.
    pub style: u32,
    pub opacity: f64,
    pub plain_points: bool,
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn be_f64(b: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

fn channel(w: u32) -> f32 {
    f32::from((w >> 24) as u8) / 255.0
}

/// The objects of a balloon list's chunk whose header names a kind (others skipped).
pub(super) fn shapes(data: &[u8], offset: Vec2) -> Vec<Shape> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let (Some(h), Some(named), Some(size), Some(count), Some(flags)) =
        (be32(data, at), be32(data, at + 4), be32(data, at + 8), be32(data, at + 16), be32(data, at + 20))
    {
        let (h, named, size, count) = (h as usize, named as usize, size as usize, count as usize);
        if h < 72 || size < POINT || h.checked_add(count.saturating_mul(size)).is_none_or(|e| at + e > data.len()) {
            break;
        }
        let w = |k: usize| be32(data, at + k).unwrap_or(0);
        let colour = |k: usize| Rgba::new(channel(w(k)), channel(w(k + 4)), channel(w(k + 8)), 1.0);
        // the shape's part: a spare word when the named fields end at 76, then the kind, two
        // styles and the radius
        let kind_at = named.max(72);
        let kind = if h >= kind_at + 20 { w(kind_at) } else { 0 };
        let radius = be_f64(data, at + kind_at + 12).unwrap_or(0.0) as f32;
        let b = |k: usize| be32(data, at + 24 + 4 * k).unwrap_or(0) as i32;
        let middle = Vec2::new(((b(0) + b(2)) / 2) as f32, ((b(1) + b(3)) / 2) as f32);
        let mut points = Vec::with_capacity(count);
        let mut corners = Vec::with_capacity(count);
        let mut plain_points = true;
        for k in 0..count {
            let p = at + h + k * size;
            let (Some(x), Some(y)) = (be_f64(data, p), be_f64(data, p + 8)) else { break };
            let share = |o: usize| be32(data, p + o).map_or(0.0, f32::from_bits);
            plain_points &= be32(data, p + 32).is_some_and(|f| f & !(CORNER | SPIKE) == 0)
                && [36, 40, 52, 56, 60].iter().all(|o| share(*o) == 1.0);
            let handle = (size >= QUAD_POINT)
                .then(|| be_f64(data, p + 88).zip(be_f64(data, p + 96)))
                .flatten()
                .map(|(hx, hy)| Vec2::new(hx as f32, hy as f32) + offset);
            points.push((Vec2::new(x as f32, y as f32) + offset, handle));
            corners.push(be32(data, p + 32).is_some_and(|f| f & CORNER != 0));
        }
        if kind != 0 {
            out.push(Shape {
                kind,
                flags,
                main: colour(40),
                sub: colour(52),
                radius: if radius.is_finite() { radius.max(0.0) } else { 0.0 },
                points,
                corners,
                middle: middle + offset,
                style: w(kind_at + 4),
                opacity: be_f64(data, at + 64).unwrap_or(1.0),
                plain_points,
            });
        }
        at += h + count * size;
    }
    out
}

/// The balloons of a balloon list's shapes, each tail joining the balloon before it (read: a
/// tail is the closed outline of its wedge, its two sides from either side of the press to the
/// tip; ours keeps the press, the tip and the width between the sides' first points).
pub(super) fn balloons(shapes: &[Shape]) -> Vec<Balloon> {
    let mut out: Vec<Balloon> = Vec::new();
    for s in shapes {
        let pts: Vec<Vec2> = s.points.iter().map(|p| p.0).collect();
        if TAILS.contains(&s.kind) {
            if let (Some(b), Some(t)) = (out.last_mut(), tail_of(&pts, s.kind == THOUGHT_TAIL)) {
                b.tails.push(t);
            }
            continue;
        }
        if s.kind != BALLOON || pts.len() < 2 {
            continue;
        }
        // (a rounded box's side points come twice)
        let twice = s.points.as_chunks::<2>().0.iter().any(|[a, b]| a.0.distance(b.0) < 1.0);
        let curved = |kind: CurveKind| BalloonShape::Curved {
            kind,
            points: s
                .points
                .iter()
                .zip(&s.corners)
                .map(|(p, corner)| CurvePoint { handles: [p.1, None], ..CurvePoint::new(p.0, *corner) })
                .collect(),
        };
        let shape = if s.flags & QUADRATIC != 0 && s.points.len() == 8 && twice {
            // two points a side: the side's point, then the corner as the next piece's handle
            let on: [Vec2; 4] = std::array::from_fn(|i| s.points.get(2 * i).map_or(Vec2::ZERO, |p| p.0));
            let corners: [Vec2; 4] =
                std::array::from_fn(|i| s.points.get(2 * i + 1).and_then(|p| p.1).unwrap_or(Vec2::ZERO));
            BalloonShape::Rounded { on, corners }
        } else if s.flags & QUADRATIC != 0 && s.points.iter().all(|p| p.1.is_some()) {
            curved(CurveKind::Quadratic)
        } else if s.flags & SPLINE != 0 && s.corners.contains(&true) {
            curved(CurveKind::Spline)
        } else if s.flags & SPLINE != 0 {
            BalloonShape::Curve(pts)
        } else {
            BalloonShape::Path(pts)
        };
        out.push(Balloon::new(shape, (s.radius * 2.0).max(0.1), s.main, s.sub));
    }
    out
}

/// A tail from its wedge's outline (an odd count of points: one side, the tip, the other side
/// back): its spine the middles of the sides' points facing each other, then the tip.
fn tail_of(pts: &[Vec2], thought: bool) -> Option<Tail> {
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let m = n / 2;
    let mut spine: Vec<Vec2> = (0..m).filter_map(|i| Some((*pts.get(i)? + *pts.get(n - 1 - i)?) * 0.5)).collect();
    spine.push(*pts.get(m)?);
    let width = pts.first()?.distance(*pts.last()?);
    let bend = if spine.len() > 2 { TailBend::Polyline } else { TailBend::Straight };
    Some(Tail { points: spine, bend, width, thought })
}

/// Whether a list's shapes hold something this app's balloons (its frames, for a frame folder's:
/// `frame`) don't: another kind of shape, a tail bent or a thought balloon's, a line of another
/// brush than a plain one (`plain` of its style's number), of varying width, or see-through, frames
/// not all of one line or not all of straight sides.
pub(super) fn unread(shapes: &[Shape], frame: bool, plain: &dyn Fn(u32) -> bool) -> bool {
    let first = shapes.iter().find(|s| s.kind == if frame { FRAME } else { BALLOON });
    let Some(first) = first else { return !shapes.is_empty() };
    let mut before = false;
    shapes.iter().any(|s| {
        let tail = s.kind == TAIL;
        let known = match (frame, s.kind) {
            (true, FRAME) => {
                s.flags & !(KEPT_CORNERS | CLOSED | BALLOON_LIST) == STRAIGHT
                    && s.radius == first.radius
                    && s.main == first.main
            }
            // a tail: its wedge's two sides and tip alone, after its balloon
            (false, TAIL) => before && s.points.len() == 3 && s.flags & STRAIGHT != 0,
            (false, BALLOON) => s.flags & !(CLOSED | STRAIGHT | QUADRATIC | SPLINE | BALLOON_LIST | KEPT_CORNERS) == 0,
            _ => false,
        };
        before |= s.kind == BALLOON;
        !(known && s.plain_points && s.opacity == 1.0 && (tail || s.style == 0 || plain(s.style)))
    })
}

/// The middles of the balloons among `shapes` (tails left out), in the list's order: a text in
/// balloon k keeps its box about the k-th.
pub(super) fn middles(shapes: &[Shape]) -> Vec<Vec2> {
    shapes.iter().filter(|s| !TAILS.contains(&s.kind)).map(|s| s.middle).collect()
}

/// A frame folder's frames from its list's shapes (none when it holds no frame).
pub(super) fn frames(shapes: &[Shape]) -> Option<FrameBorder> {
    let frames: Vec<&Shape> = shapes.iter().filter(|s| s.kind == FRAME && s.points.len() >= 3).collect();
    let first = frames.first()?;
    let width = first.radius * 2.0;
    Some(FrameBorder {
        frames: frames.iter().map(|s| s.points.iter().map(|p| p.0).collect()).collect(),
        width: craftstudiopaint_engine::frames::clean_width(width),
        colour: first.main,
        draw: width > 0.0,
    })
}

fn put32(out: &mut Vec<u8>, w: u32) {
    out.extend_from_slice(&w.to_be_bytes());
}

fn put_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_be_bytes());
}

fn word(v: f32) -> u32 {
    let b = (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    b * 0x0101_0101
}

/// A point as written: its place, its handle (quadratic pieces), its flags and its spike.
type Point = (Vec2, Option<Vec2>, u32, [f32; 3]);

/// One object: its kind, flags, colours, styles, radius and points (each its place, flags, spike
/// and, for quadratic pieces, its handle), as the app writes balloons and frames.
#[allow(clippy::too_many_arguments)]
fn object(
    kind: u32,
    flags: u32,
    main: Rgba,
    sub: Rgba,
    style: u32,
    fill: u32,
    radius: f32,
    points: &[Point],
    seed: u32,
) -> (Vec<u8>, Vec2) {
    let quad = points.iter().any(|p| p.1.is_some());
    let size = if quad { QUAD_POINT } else { POINT };
    let reach = radius + 1.0;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (p, h, _, _) in points {
        for q in std::iter::once(*p).chain(*h) {
            x0 = x0.min(q.x);
            y0 = y0.min(q.y);
            x1 = x1.max(q.x);
            y1 = y1.max(q.y);
        }
    }
    let boxed = [
        (x0 - reach).floor() as i32,
        (y0 - reach).floor() as i32,
        (x1 + reach).ceil() as i32,
        (y1 + reach).ceil() as i32,
    ];
    // the box's middle as the file's readers take it: whole pixels, halved down
    let [bx0, by0, bx1, by1] = boxed;
    let middle = Vec2::new(((bx0 + bx1) / 2) as f32, ((by0 + by1) / 2) as f32);
    let mut out = Vec::new();
    for w in [HEADER as u32, NAMED as u32, size as u32, POINT as u32, points.len() as u32, flags] {
        put32(&mut out, w);
    }
    for v in boxed {
        put32(&mut out, v as u32);
    }
    for c in [main.r, main.g, main.b, sub.r, sub.g, sub.b] {
        put32(&mut out, word(c));
    }
    put_f64(&mut out, 1.0);
    // a frame's spare word is 1, a balloon's 0 (read)
    put32(&mut out, u32::from(kind == FRAME));
    put32(&mut out, kind);
    put32(&mut out, style);
    put32(&mut out, fill);
    put_f64(&mut out, f64::from(radius.max(0.0)));
    put32(&mut out, seed);
    for (k, (p, h, f, spike)) in points.iter().enumerate() {
        let next = points.get((k + 1) % points.len()).map_or(*p, |q| q.0);
        put_f64(&mut out, f64::from(p.x));
        put_f64(&mut out, f64::from(p.y));
        for v in [
            (p.x.min(next.x) - reach).floor(),
            (p.y.min(next.y) - reach).floor(),
            (p.x.max(next.x) + reach).ceil(),
            (p.y.max(next.y) + reach).ceil(),
        ] {
            put32(&mut out, v as i32 as u32);
        }
        put32(&mut out, *f);
        // the numbers: pressure, tilt, velocity, angle, starting and ending, width, opacity, the
        // spike's length and way, then four not written (read: 1, 1, 0, 0, 1, 1, 1)
        for v in [1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, spike[0], spike[1], spike[2], 0.0, 0.0, 0.0] {
            out.extend_from_slice(&f32::to_be_bytes(v));
        }
        if quad {
            let h = h.unwrap_or(*p);
            put_f64(&mut out, f64::from(h.x));
            put_f64(&mut out, f64::from(h.y));
        }
    }
    (out, middle)
}

/// A closed outline's corners' spikes: for each point, how far out (the radius over the cosine of
/// half the turn, at most four radii) and which way (between the two sides, outward), as a closed
/// outline's corners are written (read: a right angle of radius 2.5 gives 3.5355 along the
/// diagonal). A corner turning by less than 30 degrees or doubling back gets none (the line
/// drawer's rule).
fn spikes(points: &[Vec2], radius: f32) -> Vec<[f32; 3]> {
    let n = points.len();
    (0..n)
        .map(|k| {
            let (Some(&a), Some(&p), Some(&b)) = (points.get((k + n - 1) % n), points.get(k), points.get((k + 1) % n))
            else {
                return [0.0; 3];
            };
            let (u, v) = ((p - a).normalized_or(Vec2::ZERO), (b - p).normalized_or(Vec2::ZERO));
            let cos = u.dot(v);
            let way = (u - v).normalized_or(Vec2::ZERO);
            if !(-0.99..=0.866).contains(&cos) || way.length() < 0.5 {
                return [0.0; 3];
            }
            let len = (radius / ((1.0 + cos) / 2.0).sqrt().max(0.25)).min(4.0 * radius);
            [len, way.x, way.y]
        })
        .collect()
}

/// A balloon list's chunk for `balloons` (their lines with style `style`, fills with style
/// `fill`), and each balloon's middle as the file keeps it (none for one not written).
pub(super) fn balloon_list(
    balloons: &[Balloon],
    style: u32,
    fill: u32,
    seed: &mut dyn FnMut() -> u32,
) -> (Vec<u8>, Vec<Option<Vec2>>) {
    let mut out = Vec::new();
    let mut middles = Vec::new();
    for b in balloons {
        let (flags, points): (u32, Vec<Point>) = match &b.shape {
            BalloonShape::Rounded { on, corners } => {
                let mut pts = Vec::new();
                for (p, c) in on.iter().zip(corners) {
                    pts.push((*p, Some(*p), CORNER, [0.0; 3]));
                    pts.push((*p, Some(*c), CORNER, [0.0; 3]));
                }
                (CLOSED | QUADRATIC | BALLOON_LIST, pts)
            }
            BalloonShape::Box { from, to, ellipse: true, .. } => {
                let c = (*from + *to) * 0.5;
                let (rx, ry) = ((to.x - from.x).abs() / 2.0, (to.y - from.y).abs() / 2.0);
                let pts = craftstudiopaint_engine::comic::ellipse_controls(c, rx, ry);
                (CLOSED | SPLINE | BALLOON_LIST, pts.into_iter().map(|p| (p, None, 0, [0.0; 3])).collect())
            }
            BalloonShape::Curve(pts) => {
                (CLOSED | SPLINE | BALLOON_LIST, pts.iter().map(|p| (*p, None, 0, [0.0; 3])).collect())
            }
            BalloonShape::Path(pts) => {
                (CLOSED | STRAIGHT | BALLOON_LIST, pts.iter().map(|p| (*p, None, CORNER, [0.0; 3])).collect())
            }
            BalloonShape::Curved { kind: kind @ (CurveKind::Spline | CurveKind::Quadratic), points } => {
                let quadratic = *kind == CurveKind::Quadratic;
                let handle = |p: &CurvePoint| quadratic.then(|| p.handles[0].unwrap_or(p.at));
                let corner = |p: &CurvePoint| if p.corner { CORNER } else { 0 };
                (
                    CLOSED | BALLOON_LIST | if quadratic { QUADRATIC } else { SPLINE },
                    points.iter().map(|p| (p.at, handle(p), corner(p), [0.0; 3])).collect(),
                )
            }
            shape => {
                // other boxes, a cubic curve: their outline as straight pieces
                let pts = craftstudiopaint_engine::comic::outline(shape);
                (CLOSED | STRAIGHT | BALLOON_LIST, pts.into_iter().map(|p| (p, None, 0, [0.0; 3])).collect())
            }
        };
        if points.len() < 2 {
            middles.push(None);
            continue;
        }
        let radius = if b.draw_line { b.line / 2.0 } else { 0.0 };
        let (data, middle) = object(BALLOON, flags, b.line_colour, b.fill_colour, style, fill, radius, &points, seed());
        out.extend(data);
        middles.push(Some(middle));
        // its tails after it: each its wedge's closed outline, no brush or fill of its own (read)
        for t in &b.tails {
            let wedge = craftstudiopaint_engine::comic::wedge(&t.points, t.bend, t.width);
            if wedge.len() < 3 {
                continue;
            }
            let sp = spikes(&wedge, radius);
            let points: Vec<_> = wedge.iter().zip(sp).map(|(p, s)| (*p, None, CORNER | SPIKE, s)).collect();
            let kind = if t.thought { THOUGHT_TAIL } else { TAIL };
            let flags = KEPT_CORNERS | CLOSED | STRAIGHT | BALLOON_LIST;
            out.extend(object(kind, flags, b.line_colour, b.fill_colour, 0, 0, 0.0, &points, seed()).0);
        }
    }
    (out, middles)
}

/// A frame folder's list chunk for `frame` (its lines with style `style`, fills with `fill`).
pub(super) fn frame_list(frame: &FrameBorder, style: u32, fill: u32, seed: &mut dyn FnMut() -> u32) -> Vec<u8> {
    let mut out = Vec::new();
    let radius = if frame.draw { frame.width / 2.0 } else { 0.0 };
    for f in frame.frames.iter().filter(|f| f.len() >= 3) {
        let sp = spikes(f, radius);
        let points: Vec<_> = f.iter().zip(sp).map(|(p, s)| (*p, None, CORNER | SPIKE, s)).collect();
        out.extend(
            object(
                FRAME,
                KEPT_CORNERS | CLOSED | STRAIGHT | BALLOON_LIST,
                frame.colour,
                Rgba::WHITE,
                style,
                fill,
                radius,
                &points,
                seed(),
            )
            .0,
        );
    }
    out
}
