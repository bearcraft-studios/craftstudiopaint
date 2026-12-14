//! A `.clip` file's vector lists: each list (a data chunk) a run of objects, big-endian, each a
//! header then its points. A vector layer's lines are its stroke list's objects that are lines;
//! they come back as our lines, each with its kind of curve.
//!
//! An object's header: its size, where its named fields end, a point's size, where a point's
//! fixed fields end, the point count, the flags word, the box, the main and sub colours (three
//! words each, a channel in a word's top byte), the opacity, then from where the named fields
//! end the brush: its style's number and its radius. A point: its place, its box, its flags
//! (bit 0 a corner), thirteen numbers (the pen's pressure first, the line's width share sixth,
//! its opacity share seventh), then a quadratic piece's handle or a cubic piece's two.
//!
//! Our own lines are written the same way ([`record`]), each with a brush style of the file's
//! ([`Style`]): a plain round brush, its anti-aliasing and hardness.

use std::collections::HashMap;
use std::sync::Arc;

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::dynamics::{Input, RANDOM, VELOCITY};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::stroke::PathPoint;
use craftstudiopaint_engine::subtool::{AntiAliasing, BrushSettings};
use craftstudiopaint_engine::vector::{CurveKind, KeptPoint, VectorStroke, kept_path};

/// The flags word's bits: a line (the other objects: fills 0x2, rulers 0x4, balloons 0x8), and
/// closed; and the bit every line the brush lays has.
const LINE: u32 = 0x1;
const CLOSED: u32 = 0x100;
const BRUSH_LINE: u32 = 0x2000;
/// The header we write: its size and where its named fields end (the newer form, a spare word
/// after them, then the brush), and a point's fixed fields' size.
const HEADER: usize = 92;
const NAMED: usize = 76;
/// A point's flags: a corner.
const CORNER: u32 = 0x1;
/// The least a header and a point hold, bytes (a point: its place, box, flags and 13 numbers).
const LEAST_HEADER: usize = 72;
const LEAST_POINT: usize = 88;

/// One object of a vector list as the file keeps it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KeptObject {
    pub flags: u32,
    pub points: Vec<KeptPoint>,
    pub colour: Rgba,
    pub sub: Rgba,
    /// 0..1.
    pub opacity: f32,
    /// Its brush's radius, layer pixels (none: the header holds no brush).
    pub radius: Option<f32>,
    /// Its brush style's number (a `BrushStyle` row's MainId; none: no brush).
    pub style: Option<u32>,
}

/// What a brush style row says that our lines keep: its anti-aliasing and hardness (0..100),
/// and whether it is plain: a round brush whose settings take no inputs (no pressure, tilt,
/// speed or chance) and lay no pattern, texture, spray, watercolour, edge, blur or colour change,
/// so a line drawn with our round brush of its size loses nothing of it. Our own lines are
/// written with plain styles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Style {
    pub anti_aliasing: AntiAliasing,
    pub hardness: f32,
    pub plain: bool,
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at.checked_add(4)?)?.try_into().ok().map(u32::from_be_bytes)
}

fn be_f32(b: &[u8], at: usize) -> Option<f32> {
    be32(b, at).map(f32::from_bits)
}

fn be_f64(b: &[u8], at: usize) -> Option<f64> {
    b.get(at..at.checked_add(8)?)?.try_into().ok().map(u64::from_be_bytes).map(f64::from_bits)
}

/// A colour channel from its word's top byte.
fn channel(w: u32) -> f32 {
    f32::from((w >> 24) as u8) / 255.0
}

/// A number read as it is when it is one, else `or`.
fn finite(v: Option<f32>, or: f32) -> f32 {
    v.filter(|v| v.is_finite()).unwrap_or(or)
}

/// The objects of a vector list's data (the chunk's payload), in order; reading stops at one
/// that doesn't fit.
pub(crate) fn objects(data: &[u8]) -> Vec<KeptObject> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let (Some(h), Some(named), Some(size), Some(fixed), Some(count), Some(flags)) = (
        be32(data, at),
        be32(data, at + 4),
        be32(data, at + 8),
        be32(data, at + 12),
        be32(data, at + 16),
        be32(data, at + 20),
    ) {
        let (h, named, size, fixed, count) =
            (h as usize, named as usize, size as usize, fixed as usize, count as usize);
        let Some(len) = count.checked_mul(size).and_then(|n| n.checked_add(h)) else { break };
        if h < LEAST_HEADER || size < LEAST_POINT || fixed > size || at.saturating_add(len) > data.len() {
            break;
        }
        let rgb = |o: usize| {
            let c = |k: usize| be32(data, at + o + 4 * k).map_or(0.0, channel);
            Rgba::new(c(0), c(1), c(2), 1.0)
        };
        let opacity = be_f64(data, at + 64).filter(|o| o.is_finite()).map_or(1.0, |o| o.clamp(0.0, 1.0) as f32);
        let brush = named >= LEAST_HEADER && named + 12 <= h;
        let radius = brush
            .then(|| be_f64(data, at + named + 4))
            .flatten()
            .filter(|r| r.is_finite() && *r > 0.0)
            .map(|r| r as f32);
        let style = brush.then(|| be32(data, at + named)).flatten();
        let points = (0..count)
            .map(|k| {
                let p = at + h + k * size;
                let place = |o: usize| {
                    let (x, y) = (be_f64(data, p + o).unwrap_or(0.0), be_f64(data, p + o + 8).unwrap_or(0.0));
                    Vec2::new(x as f32, y as f32)
                };
                let handle =
                    |n: usize| (fixed >= LEAST_POINT && fixed + 16 * (n + 1) <= size).then(|| place(fixed + 16 * n));
                KeptPoint {
                    at: place(0),
                    handles: [handle(0), handle(1)],
                    corner: be32(data, p + 32).is_some_and(|f| f & CORNER != 0),
                    pressure: finite(be_f32(data, p + 36), 1.0).clamp(0.0, 1.0),
                    width: finite(be_f32(data, p + 56), 1.0).max(0.0),
                    opacity: finite(be_f32(data, p + 60), 1.0).clamp(0.0, 1.0),
                }
            })
            .collect();
        out.push(KeptObject { flags, points, colour: rgb(40), sub: rgb(52), opacity, radius, style });
        at += len;
    }
    out
}

/// The lines among `objects` (each with points and a brush) as our lines, moved by `offset` (the
/// layer's place on the canvas): its kind from its flags word, laid along its curve, its control
/// points the kept points, a round brush of its radius at its opacity, with its style's
/// anti-aliasing and hardness when `styles` holds it.
pub(crate) fn lines(objects: &[KeptObject], offset: Vec2, styles: &HashMap<u32, Style>) -> Vec<Arc<VectorStroke>> {
    let mut out = Vec::new();
    for o in objects {
        let Some(radius) = o.radius.filter(|_| o.flags & LINE != 0 && !o.points.is_empty()) else { continue };
        let kind = CurveKind::from_code(o.flags);
        let closed = o.flags & CLOSED != 0 && o.points.len() > 2;
        let points: Vec<KeptPoint> = o
            .points
            .iter()
            .map(|p| KeptPoint { at: p.at + offset, handles: p.handles.map(|h| h.map(|h| h + offset)), ..*p })
            .collect();
        let (path, pins) = kept_path(kind, &points, closed);
        let corners = pins.iter().zip(&points).filter(|(_, p)| p.corner).map(|(k, _)| *k).collect();
        let mut settings = BrushSettings::round(radius * 2.0);
        settings.ink.opacity = o.opacity * 100.0;
        if let Some(st) = o.style.and_then(|n| styles.get(&n)) {
            settings.anti_aliasing = st.anti_aliasing;
            settings.tip.hardness = st.hardness;
        }
        out.push(Arc::new(VectorStroke {
            path,
            pins,
            corners,
            fitted: true,
            settings: Arc::new(settings),
            colour: o.colour,
            sub: o.sub,
            zoom: 1.0,
            seed: 0,
            curve: kind,
        }));
    }
    out
}

/// Whether every one of `objects` is a line with a brush whose style `styles` holds and is plain
/// (see [`Style`]): a list read whole and written back as it was.
pub(crate) fn all_plain(objects: &[KeptObject], styles: &HashMap<u32, Style>) -> bool {
    objects.iter().all(|o| {
        o.flags & LINE != 0 && o.radius.is_some() && o.style.and_then(|n| styles.get(&n)).is_some_and(|s| s.plain)
    })
}

fn put32(out: &mut Vec<u8>, w: u32) {
    out.extend_from_slice(&w.to_be_bytes());
}

fn put_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_be_bytes());
}

/// A colour channel as its word: the 8 bits repeated through the word's 32.
fn channel_word(v: f32) -> u32 {
    let b = if v.is_finite() { (v.clamp(0.0, 1.0) * 255.0).round() as u32 } else { 0 };
    b * 0x0101_0101
}

/// A box (x0, y0, x1, y1) round `pts` grown by `r` each way, whole pixels outward.
fn box_round(pts: impl Iterator<Item = Vec2>, r: f32) -> [i32; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in pts {
        (x0, y0, x1, y1) = (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y));
    }
    if x0 > x1 {
        return [0; 4];
    }
    let whole = |v: f32| if v.is_finite() { v.clamp(-1e9, 1e9) as i32 } else { 0 };
    [whole((x0 - r).floor()), whole((y0 - r).floor()), whole((x1 + r).ceil()), whole((y1 + r).ceil())]
}

/// Our line `line` as the file keeps it, its brush style `style`: its control points with their
/// kind's handles (see `VectorStroke::kept_points`), each with the pen's pressure, its width share
/// (the sample's width times what its size takes from the pen's pressure and tilt) and its
/// opacity share; its radius half its brush size; the kind in the flags word (with the bit every
/// brush line has, for quadratic lines), closed when it ends where it starts; its colours and
/// opacity; its seed in the header and every point. None for a line with no samples.
pub(crate) fn record(line: &VectorStroke, style: u32) -> Option<Vec<u8>> {
    let effector = &line.settings.size_effector;
    let width = |p: &PathPoint| {
        let input = Input { pressure: p.pressure, tilt: p.tilt, velocity: 0.0, random: 1.0 };
        let w = p.scale * effector.factor_without(&input, VELOCITY | RANDOM);
        if w.is_finite() { w.max(0.0) } else { 1.0 }
    };
    let (points, closed) = line.kept_points(&width);
    if points.is_empty() {
        return None;
    }
    let handles = match line.curve {
        CurveKind::Quadratic => 1,
        CurveKind::Cubic => 2,
        _ => 0,
    };
    let size = LEAST_POINT + 16 * handles;
    let radius = line.settings.size_px() / 2.0;
    let radius = if radius.is_finite() && radius > 0.0 { radius } else { 0.5 };
    let mut flags = line.curve.code() | LINE | if closed { CLOSED } else { 0 };
    if line.curve == CurveKind::Quadratic {
        flags |= BRUSH_LINE;
    }
    let seed = line.seed as u32;
    let mut out = Vec::with_capacity(HEADER + points.len() * size);
    for w in [HEADER as u32, NAMED as u32, size as u32, LEAST_POINT as u32, points.len() as u32, flags] {
        put32(&mut out, w);
    }
    for v in box_round(line.path.iter().map(|p| Vec2::new(p.x, p.y)), radius) {
        put32(&mut out, v as u32);
    }
    for c in [line.colour, line.sub] {
        for v in [c.r, c.g, c.b] {
            put32(&mut out, channel_word(v));
        }
    }
    let opacity = line.settings.ink.opacity / 100.0;
    put_f64(&mut out, if opacity.is_finite() { f64::from(opacity.clamp(0.0, 1.0)) } else { 1.0 });
    put32(&mut out, 0);
    put32(&mut out, style);
    put_f64(&mut out, f64::from(radius));
    put32(&mut out, seed);
    let n = points.len();
    for (k, p) in points.iter().enumerate() {
        let next = if k + 1 < n {
            points.get(k + 1)
        } else if closed {
            points.first()
        } else {
            None
        };
        put_f64(&mut out, f64::from(p.at.x));
        put_f64(&mut out, f64::from(p.at.y));
        let piece = std::iter::once(p.at).chain(next.map(|q| q.at)).chain(p.handles.iter().flatten().copied());
        for v in box_round(piece, radius) {
            put32(&mut out, v as u32);
        }
        put32(&mut out, u32::from(p.corner) * CORNER);
        let mut f = [0f32; 13];
        (f[0], f[1], f[4], f[5], f[6]) = (p.pressure, 1.0, 1.0, p.width, p.opacity);
        for v in f {
            out.extend_from_slice(&v.to_be_bytes());
        }
        // the seed's bits in place of the twelfth number
        if let Some(slot) = out.len().checked_sub(8).and_then(|at| out.get_mut(at..at + 4)) {
            slot.copy_from_slice(&seed.to_be_bytes());
        }
        for h in p.handles.iter().take(handles) {
            let h = h.unwrap_or(p.at);
            put_f64(&mut out, f64::from(h.x));
            put_f64(&mut out, f64::from(h.y));
        }
    }
    Some(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An object's bytes as the file keeps it (header `h` bytes with its named fields ending at
    /// `named`; each point `(x, y, corner, pressure, width, handles)`).
    #[allow(clippy::type_complexity)]
    pub(crate) fn object(
        h: usize,
        named: usize,
        flags: u32,
        colour: [u8; 3],
        radius: f64,
        points: &[(f64, f64, bool, f32, f32, Vec<(f64, f64)>)],
    ) -> Vec<u8> {
        let size = 88 + 16 * points.first().map_or(0, |p| p.5.len());
        let mut b = Vec::new();
        for w in [h as u32, named as u32, size as u32, 88, points.len() as u32, flags] {
            b.extend_from_slice(&w.to_be_bytes());
        }
        for w in [0i32, 0, 100, 100] {
            b.extend_from_slice(&w.to_be_bytes());
        }
        for c in colour {
            b.extend_from_slice(&(u32::from(c) << 24).to_be_bytes());
        }
        for _ in 0..3 {
            b.extend_from_slice(&0xFFFF_FFFFu32.to_be_bytes());
        }
        b.extend_from_slice(&1.0f64.to_be_bytes());
        b.resize(named, 0);
        b.extend_from_slice(&7u32.to_be_bytes());
        b.extend_from_slice(&radius.to_be_bytes());
        b.resize(h, 0);
        for (x, y, corner, pressure, width, handles) in points {
            b.extend_from_slice(&x.to_be_bytes());
            b.extend_from_slice(&y.to_be_bytes());
            b.extend_from_slice(&[0; 16]);
            b.extend_from_slice(&u32::from(*corner).to_be_bytes());
            let mut f = [0f32; 13];
            (f[0], f[5], f[6]) = (*pressure, *width, 1.0);
            for v in f {
                b.extend_from_slice(&v.to_be_bytes());
            }
            for (hx, hy) in handles {
                b.extend_from_slice(&hx.to_be_bytes());
                b.extend_from_slice(&hy.to_be_bytes());
            }
        }
        b
    }

    #[test]
    fn a_vector_lists_objects_read_as_the_file_lays_them_out() {
        // a 5.x line (92-byte header, the brush after a spare word) and a quadratic one after it
        let mut data = object(
            92,
            76,
            0x2011,
            [0, 0, 0],
            5.0,
            &[(1000.0, 1000.0, true, 1.0, 1.0, vec![]), (2000.0, 1000.0, false, 0.5, 0.75, vec![])],
        );
        data.extend(object(
            88,
            72,
            0x2021,
            [255, 0, 0],
            2.5,
            &[(0.0, 0.0, false, 1.0, 1.0, vec![(10.0, 20.0)]), (20.0, 0.0, false, 1.0, 1.0, vec![(0.0, 0.0)])],
        ));
        let o = objects(&data);
        assert_eq!(o.len(), 2);
        assert_eq!((o[0].flags, o[0].radius, o[0].colour), (0x2011, Some(5.0), Rgba::new(0.0, 0.0, 0.0, 1.0)));
        assert_eq!(o[0].sub, Rgba::new(1.0, 1.0, 1.0, 1.0));
        let p = o[0].points[1];
        assert_eq!(
            (p.at, p.corner, p.pressure, p.width, p.handles),
            (Vec2::new(2000.0, 1000.0), false, 0.5, 0.75, [None; 2])
        );
        assert!(o[0].points[0].corner);
        assert_eq!(
            (o[1].radius, o[1].colour.r, o[1].points[0].handles[0]),
            (Some(2.5), 1.0, Some(Vec2::new(10.0, 20.0)))
        );
        // cut short: what fits is kept
        assert_eq!(objects(&data[..data.len() - 1]).len(), 1);
        // as lines: the kind from the flags, moved by the layer's offset, a round brush twice the
        // radius, the points the line's control points
        let l = lines(&o, Vec2::new(-10.0, 5.0), &HashMap::new());
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].curve, l[1].curve), (CurveKind::Polyline, CurveKind::Quadratic));
        assert_eq!(l[0].settings.size_px(), 10.0);
        assert_eq!((l[0].path[0].x, l[0].path[0].y), (990.0, 1005.0));
        assert_eq!(l[0].controls(), vec![0, l[0].path.len() - 1]);
        assert_eq!(l[0].corners, vec![0]);
        let top = l[1].path.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((top - 15.0).abs() < 0.05, "{top}");
        // not lines (a fill, a balloon) left out
        let fill = object(88, 72, 0x102, [0, 0, 0], 1.0, &[(0.0, 0.0, false, 1.0, 1.0, vec![])]);
        assert!(lines(&objects(&fill), Vec2::new(0.0, 0.0), &HashMap::new()).is_empty());
    }
}
