//! A `.clip` file's vector lists: each list (a data chunk) a run of objects, big-endian, each a
//! header then its points. A vector layer's lines are its stroke list's objects that are lines;
//! they come back as our lines, each with its kind of curve.
//!
//! An object's header: its size, where its named fields end, a point's size, where a point's
//! fixed fields end, the point count, the flags word, the box, the main and sub colours (three
//! words each, a channel in a word's top byte), the opacity, then from where the named fields
//! end the brush: its style's number and its radius. A point: its place, its box, its flags
//! (bit 0 a corner, 0x200 a point put in for the starting and ending), thirteen numbers (the pen's
//! pressure, tilt and velocity first, the starting and ending's share fifth, the line's width share
//! sixth, its opacity share seventh), then a quadratic piece's handle or a cubic piece's two. A
//! line is drawn with its brush style's size, density and opacity dynamics read at each dab from
//! those numbers (the starting and ending's share as one more input, between the target's minimum
//! and the whole), the size then times the width share and the density times the opacity share.
//!
//! Our own lines are written the same way ([`record`]), each with a brush style of the file's
//! ([`Style`]): a round brush, its anti-aliasing, hardness and density, and the dynamics of its
//! size, opacity and density, their graphs kept as the file's graph rows ([`graph_curve`]); its
//! starting and ending in its points' shares, its size's and density's dynamics taking them.

use std::collections::HashMap;
use std::sync::Arc;

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::curve::Curve;
use craftstudiopaint_engine::dynamics::{Effector, PRESSURE, RANDOM, START_END, TILT, VELOCITY, default_tilt_curve};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::subtool::{AntiAliasing, BrushSettings, target};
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
/// A point's flags: a corner, a corner's spike (its length and way the point's eighth to tenth
/// numbers), and a point put in to hold the starting and ending's shares.
const CORNER: u32 = 0x1;
const SPIKE: u32 = 0x2;
const ADDED: u32 = 0x200;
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

/// What a brush style row says that our lines keep: its anti-aliasing, hardness and density
/// (0..100), the dynamics of its size, opacity and density, the minimums its size and density take
/// from the starting and ending (none: they don't), and whether it is plain: a round brush whose
/// size, opacity and density take only the pen's pressure and tilt, the velocity and chance (the
/// size and density the starting and ending too), whose other settings take no inputs, and which
/// lays no pattern, texture, spray, watercolour, edge, blur or colour change, so a line drawn with
/// our round brush of its size and these dynamics loses nothing of it. Our own lines are written
/// with plain styles.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Style {
    pub anti_aliasing: AntiAliasing,
    pub hardness: f32,
    pub flow: f32,
    pub size: Effector,
    pub opacity: Effector,
    pub density: Effector,
    /// 0..1.
    pub size_in_out: Option<f32>,
    pub density_in_out: Option<f32>,
    pub plain: bool,
}

impl Style {
    /// The style a line drawn with `s` is written with.
    pub(crate) fn of(s: &BrushSettings) -> Style {
        let unit = |v: f32| if v.is_finite() { v.clamp(0.0, 100.0) } else { 100.0 };
        Style {
            anti_aliasing: s.anti_aliasing,
            hardness: unit(s.tip.hardness),
            flow: unit(s.tip.flow),
            size: s.size_effector.clone(),
            opacity: s.ink.opacity_effector.clone(),
            density: s.tip.flow_effector.clone(),
            size_in_out: s.start_end.target(target::SIZE),
            density_in_out: s.start_end.target(target::FLOW),
            plain: true,
        }
    }
}

/// An effector's word: bit 0 its setting follows it at all (a plain style's size, opacity,
/// density and thickness hold the word 1, its other settings 0), the inputs it takes, and the
/// stroke's starting and ending (the share each point keeps).
const EFFECTOR_ON: u32 = 0x1;
const INPUTS: u32 = PRESSURE | TILT | VELOCITY | RANDOM;
/// The most points a graph row keeps, and the bytes one takes (its x and y).
pub(crate) const GRAPH_POINTS: usize = 16;
const GRAPH_POINT: usize = 16;

/// A setting's dynamics as a brush style keeps them (`b`, big-endian words): the effector's word,
/// then for pressure its minimum and its graph's number, for tilt its minimum and its graph's
/// number, the velocity's minimum, chance's minimum, the starting and ending's minimum, then (when
/// the bytes go on) tilt's maximum and the velocity's graph's number; minimums and the maximum
/// as 32-bit floats. A graph `graphs` doesn't hold is the one a new effector starts with
/// (pressure straight up, velocity straight down, tilt full until half upright). None when the
/// bytes are short, or it takes the starting and ending or anything else our lines don't keep.
#[cfg(test)]
pub(crate) fn effector_of(b: &[u8], graphs: &HashMap<u32, Curve>) -> Option<Effector> {
    effector_parts(b, graphs).filter(|(_, se)| se.is_none()).map(|(e, _)| e)
}

/// [`effector_of`], taking the starting and ending too: the effector and the minimum the starting
/// and ending takes it to (none: it doesn't take it).
pub(crate) fn effector_parts(b: &[u8], graphs: &HashMap<u32, Curve>) -> Option<(Effector, Option<f32>)> {
    let flags = if b.is_empty() { 0 } else { be32(b, 0)? };
    let takes = INPUTS | START_END;
    if flags & !(EFFECTOR_ON | takes) != 0 || (flags & takes != 0 && flags & EFFECTOR_ON == 0) {
        return None;
    }
    let mut at = 4usize;
    let mut word = || {
        let w = be32(b, at);
        at += 4;
        w
    };
    let number = |w: u32| Some(f32::from_bits(w)).filter(|v| v.is_finite());
    let mut e = Effector { on: flags & INPUTS, ..Effector::off() };
    let graph = |id: u32, or: Curve| graphs.get(&id).cloned().unwrap_or(or);
    if flags & PRESSURE != 0 {
        e.pressure_min = number(word()?)?;
        e.pressure_curve = graph(word()?, Curve::linear());
    }
    if flags & TILT != 0 {
        e.tilt_min = number(word()?)?;
        e.tilt_curve = graph(word()?, default_tilt_curve());
    }
    if flags & VELOCITY != 0 {
        e.velocity_min = number(word()?)?;
    }
    if flags & RANDOM != 0 {
        e.random_min = number(word()?)?;
    }
    let start_end = if flags & START_END != 0 { Some(number(word()?)?.clamp(0.0, 1.0)) } else { None };
    if flags & TILT != 0
        && let Some(w) = word()
    {
        e.tilt_max = number(w)?;
    }
    if flags & VELOCITY != 0
        && let Some(w) = word()
    {
        e.velocity_curve = graph(w, Curve::falling());
    }
    Some((e.clamped(), start_end))
}

/// `e` as a brush style keeps it (see [`effector_of`]), every part written; `graph` numbers each
/// of its graphs.
pub(crate) fn effector_blob(e: &Effector, graph: &mut dyn FnMut(&Curve) -> u32) -> Vec<u8> {
    effector_blob_with(e, None, graph)
}

/// [`effector_blob`] taking the starting and ending to `start_end` (its minimum, 0..1) when given.
pub(crate) fn effector_blob_with(
    e: &Effector,
    start_end: Option<f32>,
    graph: &mut dyn FnMut(&Curve) -> u32,
) -> Vec<u8> {
    let on = e.on & e.available & INPUTS;
    let mut out = Vec::new();
    put32(&mut out, EFFECTOR_ON | on | if start_end.is_some() { START_END } else { 0 });
    let number = |v: f32| if v.is_finite() { v.to_bits() } else { 0 };
    if on & PRESSURE != 0 {
        put32(&mut out, number(e.pressure_min));
        put32(&mut out, graph(&e.pressure_curve));
    }
    if on & TILT != 0 {
        put32(&mut out, number(e.tilt_min));
        put32(&mut out, graph(&e.tilt_curve));
    }
    if on & VELOCITY != 0 {
        put32(&mut out, number(e.velocity_min));
    }
    if on & RANDOM != 0 {
        put32(&mut out, number(e.random_min));
    }
    if let Some(m) = start_end {
        put32(&mut out, number(m.clamp(0.0, 1.0)));
    }
    if on & TILT != 0 {
        put32(&mut out, number(e.tilt_max));
    }
    if on & VELOCITY != 0 {
        put32(&mut out, graph(&e.velocity_curve));
    }
    out
}

/// A graph row's curve: `count` points (at most [`GRAPH_POINTS`]), each `size` bytes of `b`, its
/// x and y big-endian doubles first. None with fewer than two.
pub(crate) fn graph_curve(count: i64, size: i64, b: &[u8]) -> Option<Curve> {
    let n = usize::try_from(count).ok()?.min(GRAPH_POINTS);
    let size = usize::try_from(size).ok().filter(|s| *s >= GRAPH_POINT)?;
    let pts: Vec<(f32, f32)> = (0..n)
        .map_while(|k| Some((be_f64(b, k * size)? as f32, be_f64(b, k * size + 8)? as f32)))
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    (pts.len() >= 2).then(|| Curve::new(&pts))
}

/// A graph row's numbers for `c`: its point count, a point's size and the points (its first
/// [`GRAPH_POINTS`]).
pub(crate) fn graph_blob(c: &Curve) -> (i64, i64, Vec<u8>) {
    let pts: Vec<(f32, f32)> = c.points().iter().take(GRAPH_POINTS).copied().collect();
    let mut out = Vec::with_capacity(pts.len() * GRAPH_POINT);
    for (x, y) in &pts {
        put_f64(&mut out, f64::from(*x));
        put_f64(&mut out, f64::from(*y));
    }
    (pts.len() as i64, GRAPH_POINT as i64, out)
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
                let flags = be32(data, p + 32).unwrap_or(0);
                let spike = (flags & SPIKE != 0)
                    .then(|| {
                        let (len, x, y) = (be_f32(data, p + 64)?, be_f32(data, p + 68)?, be_f32(data, p + 72)?);
                        (len.is_finite() && len > 0.0 && x.is_finite() && y.is_finite()).then(|| (Vec2::new(x, y), len))
                    })
                    .flatten();
                KeptPoint {
                    at: place(0),
                    handles: [handle(0), handle(1)],
                    corner: flags & CORNER != 0,
                    spike,
                    pressure: finite(be_f32(data, p + 36), 1.0).clamp(0.0, 1.0),
                    tilt: finite(be_f32(data, p + 40), 1.0).clamp(0.0, 1.0),
                    velocity: finite(be_f32(data, p + 44), 0.0).clamp(0.0, 1.0),
                    width: finite(be_f32(data, p + 56), 1.0).max(0.0),
                    opacity: finite(be_f32(data, p + 60), 1.0).clamp(0.0, 1.0),
                    in_out: finite(be_f32(data, p + 52), 1.0).clamp(0.0, 1.0),
                    added: flags & ADDED != 0,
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
/// anti-aliasing, hardness, density and dynamics when `styles` holds it; where its style's size or
/// density takes the starting and ending, each point's share taken into its width or opacity share
/// (the size or density there as the style makes it).
pub(crate) fn lines(objects: &[KeptObject], offset: Vec2, styles: &HashMap<u32, Style>) -> Vec<Arc<VectorStroke>> {
    let mut out = Vec::new();
    for o in objects {
        let Some(radius) = o.radius.filter(|_| o.flags & LINE != 0 && !o.points.is_empty()) else { continue };
        let kind = CurveKind::from_code(o.flags);
        let closed = o.flags & CLOSED != 0 && o.points.len() > 2;
        let style = o.style.and_then(|n| styles.get(&n));
        let share = |m: Option<f32>, s: f32| m.map_or(1.0, |m| m + (1.0 - m) * s);
        let points: Vec<KeptPoint> = o
            .points
            .iter()
            .map(|p| KeptPoint {
                at: p.at + offset,
                handles: p.handles.map(|h| h.map(|h| h + offset)),
                width: p.width * share(style.and_then(|s| s.size_in_out), p.in_out),
                opacity: p.opacity * share(style.and_then(|s| s.density_in_out), p.in_out),
                in_out: 1.0,
                ..*p
            })
            .collect();
        let (path, pins) = kept_path(kind, &points, closed);
        let corners = pins.iter().zip(&points).filter(|(_, p)| p.corner).map(|(k, _)| *k).collect();
        let mut settings = BrushSettings::round(radius * 2.0);
        settings.ink.opacity = o.opacity * 100.0;
        if let Some(st) = style {
            settings.anti_aliasing = st.anti_aliasing;
            settings.tip.hardness = st.hardness;
            settings.tip.flow = st.flow;
            settings.size_effector = st.size.clone();
            settings.ink.opacity_effector = st.opacity.clone();
            settings.tip.flow_effector = st.density.clone();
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
            held: None,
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

/// Whether a line drawn with `s` comes back from the file drawn the same: a round brush with none of
/// what its brush style isn't written with here (a tip's picture, a flattened tip, spray, a texture,
/// a second brush, a watercolour edge, colours mixed or changing, another blending than normal).
pub(crate) fn kept_whole(s: &BrushSettings) -> bool {
    use craftstudiopaint_engine::subtool::{BlendMode, ColourMixing};
    s.tip.pictures.is_empty()
        && s.tip.thickness >= 100.0
        && s.tip.thickness_effector.on & INPUTS == 0
        && !s.spray.on
        && s.texture.paper.is_none()
        && !s.dual.on
        && !s.water_edge.on
        && !s.jitter.per_dab
        && !s.jitter.per_stroke
        && !s.stroke.ribbon
        && s.ink.mixing == ColourMixing::None
        && s.ink.blend == BlendMode::Normal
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

/// Our line `line` as the file keeps it, its brush style `style` (one of [`Style::of`] its
/// settings, the dynamics the style's): its control points with their kind's handles (see
/// `VectorStroke::kept_points_shared`: points put in for its starting and ending), each with the
/// pen's pressure and tilt, the velocity input, its starting and ending's share, its width share
/// and its opacity share; its radius half its brush size; the kind in the flags word
/// (with the bit every brush line has, for quadratic lines), closed when it ends where it starts;
/// its colours and opacity; its seed in the header and every point. None for a line with no
/// samples.
pub(crate) fn record(line: &VectorStroke, style: u32) -> Option<Vec<u8>> {
    let width =
        |p: &craftstudiopaint_engine::stroke::PathPoint| if p.scale.is_finite() { p.scale.max(0.0) } else { 1.0 };
    let (points, closed) = line.kept_points_shared(&width);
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
        let spike = if p.spike.is_some() { SPIKE } else { 0 };
        let added = if p.added { ADDED } else { 0 };
        put32(&mut out, if p.corner { CORNER | spike | added } else { spike | added });
        let mut f = [0f32; 13];
        (f[0], f[1], f[2], f[4], f[5], f[6]) = (p.pressure, p.tilt, p.velocity, p.in_out, p.width, p.opacity);
        if let Some((way, len)) = p.spike {
            (f[7], f[8], f[9]) = (len, way.x, way.y);
        }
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
            (f[0], f[1], f[5], f[6]) = (*pressure, 1.0, *width, 1.0);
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

    #[test]
    fn a_corner_is_written_with_its_spike_and_read_back() {
        use craftstudiopaint_engine::stroke::PathPoint;
        // an L of straight pieces, a hard 4 px brush, its corner kept
        let p = |x: f32, y: f32| PathPoint {
            x,
            y,
            pressure: 1.0,
            tilt: 1.0,
            azimuth: 0.0,
            twist: 0.0,
            time: 0.0,
            speed: 0.0,
            scale: 1.0,
            opacity: 1.0,
        };
        let mut path: Vec<PathPoint> = (0..=60).map(|k| p(20.0 + k as f32, 50.0)).collect();
        path.extend((1..=60).map(|k| p(80.0, 50.0 + k as f32)));
        let line = VectorStroke {
            path,
            pins: vec![60],
            corners: vec![60],
            fitted: true,
            settings: Arc::new(BrushSettings::round(4.0)),
            colour: Rgba::new(0.0, 0.0, 0.0, 1.0),
            sub: Rgba::new(1.0, 1.0, 1.0, 1.0),
            zoom: 1.0,
            seed: 3,
            curve: CurveKind::Polyline,
            held: None,
        };
        let o = objects(&record(&line, 1).unwrap());
        let pts = &o[0].points;
        // the corner: both flags, out √2 × its edges' reach toward the outer corner (its 2 px radius
        // less a quarter of the middle anti-aliasing's 2 px of it); the ends none
        let point = |k: usize| 92 + k * 88;
        let bytes = record(&line, 1).unwrap();
        assert_eq!(be32(&bytes, point(1) + 32), Some(CORNER | SPIKE));
        assert_eq!((be32(&bytes, point(0) + 32), be32(&bytes, point(2) + 32)), (Some(CORNER), Some(0)));
        let (way, len) = pts[1].spike.unwrap();
        assert!((len - 1.5 * std::f32::consts::SQRT_2).abs() < 1e-4, "{len}");
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert!((way.x - half).abs() < 1e-4 && (way.y + half).abs() < 1e-4, "{way:?}");
        assert!(pts[0].spike.is_none() && pts[2].spike.is_none());
    }

    #[test]
    fn a_lines_starting_and_ending_are_written_in_its_points_and_read_back() {
        use craftstudiopaint_engine::stroke::PathPoint;
        use craftstudiopaint_engine::subtool::{InOutKind, Length};
        let p = |x: f32| PathPoint {
            x,
            y: 50.0,
            pressure: 1.0,
            tilt: 1.0,
            azimuth: 0.0,
            twist: 0.0,
            time: 0.0,
            speed: 0.0,
            scale: 1.0,
            opacity: 1.0,
        };
        // a straight 100 px line rising over 40 px and falling over 20 px, its size to a fifth
        let mut s = BrushSettings::round(8.0);
        let se = &mut s.start_end;
        se.set_target(target::SIZE, true, 20.0);
        (se.kind, se.by_speed) = (InOutKind::Length, false);
        (se.start_length, se.end_length) = (Length::px(40.0), Length::px(20.0));
        let line = VectorStroke {
            path: (0..=100).map(|k| p(k as f32)).collect(),
            pins: Vec::new(),
            corners: Vec::new(),
            fitted: true,
            settings: Arc::new(s.clone()),
            colour: Rgba::new(0.0, 0.0, 0.0, 1.0),
            sub: Rgba::new(1.0, 1.0, 1.0, 1.0),
            zoom: 1.0,
            seed: 3,
            curve: CurveKind::Polyline,
            held: None,
        };
        let bytes = record(&line, 1).unwrap();
        let o = objects(&bytes);
        let pts = &o[0].points;
        // the ends at nought, points put in a quarter of each length apart, marked as put in
        assert_eq!((pts[0].in_out, pts.last().unwrap().in_out), (0.0, 0.0));
        assert!(pts.len() >= 10, "{}", pts.len());
        let x10 = pts.iter().position(|q| (q.at.x - 10.0).abs() < 1e-3).unwrap();
        assert!((pts[x10].in_out - (std::f32::consts::FRAC_PI_2 * 0.25).sin()).abs() < 1e-3);
        assert_eq!(be32(&bytes, 92 + x10 * 88 + 32), Some(ADDED));
        assert!(pts[x10].added && !pts[0].added);
        // the style: the size's dynamics take the starting and ending to a fifth
        let st = Style::of(&s);
        assert_eq!((st.size_in_out, st.density_in_out), (Some(0.2), None));
        let blob = effector_blob_with(&st.size, st.size_in_out, &mut |_| 0);
        assert_eq!(blob, words(&[1 | START_END, 0.2f32.to_bits()]));
        assert_eq!(effector_parts(&blob, &HashMap::new()), Some((Effector::off(), Some(0.2))));
        assert!(effector_of(&blob, &HashMap::new()).is_none());
        // read back: each point's share taken into its width (the size there as the style makes it)
        let styles: HashMap<u32, Style> = [(1, st)].into();
        let o = objects(&bytes);
        let back = lines(&o, Vec2::new(0.0, 0.0), &styles);
        let start = back[0].path.first().unwrap();
        let mid = back[0].path.iter().find(|q| (q.x - 60.0).abs() < 0.5).unwrap();
        assert!((start.scale - 0.2).abs() < 1e-4 && (mid.scale - 1.0).abs() < 1e-4, "{} {}", start.scale, mid.scale);
        // a line with no starting and ending: shares of 1 and no points put in
        let plain = VectorStroke { settings: Arc::new(BrushSettings::round(8.0)), ..line };
        let o = objects(&record(&plain, 1).unwrap());
        assert_eq!(o[0].points.len(), 2);
        assert!(o[0].points.iter().all(|q| q.in_out == 1.0 && !q.added));
    }

    /// Big-endian words.
    fn words(w: &[u32]) -> Vec<u8> {
        w.iter().flat_map(|w| w.to_be_bytes()).collect()
    }

    #[test]
    fn a_styles_dynamics_read_and_written_as_the_file_keeps_them() {
        let bent = Curve::new(&[(0.0, 0.0), (0.4, 0.8), (1.0, 1.0)]);
        let lean = Curve::new(&[(0.0, 1.0), (0.3, 0.5), (1.0, 0.0)]);
        let graphs: HashMap<u32, Curve> = [(5, bent.clone()), (6, lean.clone())].into();
        // every input: the word, pressure's minimum and graph, tilt's, velocity's and chance's
        // minimums, then tilt's maximum and velocity's graph (7: not in the file)
        let all = PRESSURE | TILT | VELOCITY | RANDOM;
        let b = words(&[
            1 | all,
            0.25f32.to_bits(),
            5,
            0.5f32.to_bits(),
            6,
            0.1f32.to_bits(),
            0.3f32.to_bits(),
            2.0f32.to_bits(),
            7,
        ]);
        let e = effector_of(&b, &graphs).unwrap();
        assert_eq!(e.on, all);
        assert_eq!((e.pressure_min, e.tilt_min, e.velocity_min, e.random_min, e.tilt_max), (0.25, 0.5, 0.1, 0.3, 2.0));
        assert_eq!((&e.pressure_curve, &e.tilt_curve, &e.velocity_curve), (&bent, &lean, &Curve::falling()));
        // written back the same way, each graph by the number it is given
        let mut named = Vec::new();
        let again = effector_blob(&e, &mut |c| {
            named.push(c.clone());
            [5, 6, 7][named.len() - 1]
        });
        assert_eq!(again, b);
        assert_eq!(named, vec![bent.clone(), lean.clone(), Curve::falling()]);
        // the older, shorter form: tilt's maximum 1 and velocity's graph the falling line
        let short = words(&[1 | TILT | VELOCITY, 0.5f32.to_bits(), 9, 0.2f32.to_bits()]);
        let e = effector_of(&short, &graphs).unwrap();
        assert_eq!((e.tilt_max, &e.tilt_curve, &e.velocity_curve), (1.0, &default_tilt_curve(), &Curve::falling()));
        // pressure alone; no inputs (the word 1, or no bytes)
        let p = effector_of(&words(&[0x11, 0.0f32.to_bits(), 5]), &graphs).unwrap();
        assert_eq!((p.on, p.pressure_min, &p.pressure_curve), (PRESSURE, 0.0, &bent));
        assert!(!effector_of(&words(&[1]), &graphs).unwrap().is_on());
        assert!(!effector_of(&[], &graphs).unwrap().is_on());
        // not ours: the starting and ending, inputs without the word's first bit, cut short
        assert!(effector_of(&words(&[0x101, 0.5f32.to_bits()]), &graphs).is_none());
        assert!(effector_of(&words(&[0x10, 0.5f32.to_bits(), 5]), &graphs).is_none());
        assert!(effector_of(&words(&[0x11, 0.5f32.to_bits()]), &graphs).is_none());
        // a graph row: its points, each a size apart, at most 16
        let mut pts = Vec::new();
        for (x, y) in [(0.0f64, 0.0f64), (0.4, 0.8), (1.0, 1.0)] {
            pts.extend_from_slice(&x.to_be_bytes());
            pts.extend_from_slice(&y.to_be_bytes());
            pts.extend_from_slice(&[0; 8]);
        }
        assert_eq!(graph_curve(3, 24, &pts), Some(bent.clone()));
        assert_eq!(graph_curve(1, 24, &pts), None);
        let (count, size, blob) = graph_blob(&bent);
        assert_eq!((count, size, blob.len()), (3, 16, 48));
        assert_eq!(graph_curve(count, size, &blob), Some(bent));
        let many: Vec<(f32, f32)> = (0..20).map(|k| (k as f32 / 19.0, 1.0)).collect();
        let (count, size, blob) = graph_blob(&Curve::new(&many));
        assert_eq!((count, graph_curve(99, size, &blob).map(|c| c.points().len())), (16, Some(16)));
    }
}
