//! A `.clip` file's vector lists: each list (a data chunk) a run of objects, big-endian, each a
//! header then its points. A vector layer's lines are its stroke list's objects that are lines;
//! they come back as our lines, each with its kind of curve.
//!
//! An object's header: its size, where its named fields end, a point's size, where a point's
//! fixed fields end, the point count, the flags word, the box, the main and sub colours (three
//! words each, a channel in a word's top byte), the opacity, then from where the named fields
//! end the brush: its style's number and its radius. A point: its place, its box, its flags
//! (bit 0 a corner), thirteen numbers (the pen's pressure first, the line's width share sixth),
//! then a quadratic piece's handle or a cubic piece's two.

use std::sync::Arc;

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::subtool::BrushSettings;
use craftstudiopaint_engine::vector::{CurveKind, KeptPoint, VectorStroke, kept_path};

/// The flags word's bits: a line (the other objects: fills 0x2, rulers 0x4, balloons 0x8), and
/// closed.
const LINE: u32 = 0x1;
const CLOSED: u32 = 0x100;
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
        let radius = (named >= LEAST_HEADER && named + 12 <= h)
            .then(|| be_f64(data, at + named + 4))
            .flatten()
            .filter(|r| r.is_finite() && *r > 0.0)
            .map(|r| r as f32);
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
                }
            })
            .collect();
        out.push(KeptObject { flags, points, colour: rgb(40), sub: rgb(52), opacity, radius });
        at += len;
    }
    out
}

/// The lines among `objects` (each with points and a brush) as our lines, moved by `offset` (the
/// layer's place on the canvas): its kind from its flags word, laid along its curve, its control
/// points the kept points, a round brush of its radius at its opacity.
pub(crate) fn lines(objects: &[KeptObject], offset: Vec2) -> Vec<Arc<VectorStroke>> {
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
            (f[0], f[5]) = (*pressure, *width);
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
        let l = lines(&o, Vec2::new(-10.0, 5.0));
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
        assert!(lines(&objects(&fill), Vec2::new(0.0, 0.0)).is_empty());
    }
}
