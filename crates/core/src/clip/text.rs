//! A `.clip` file's text layers: each text block is its string (UTF-8) and its attribute records
//! (little-endian: an id, a length, the bytes). The first block is the layer's own columns; a
//! balloon layer's further blocks follow in two arrays (each block a length and its bytes), each
//! naming the balloon it stands in. A second set of the same records ("added" attributes) follows
//! each block, its runs in a shorter form.
//!
//! The records ours reads and writes: the style runs (11: bold and italic, a colour, a size share
//! and a face of their own), the alignment (35, and per paragraph 12), the line spacing (13), the
//! underline and strike runs (16, 20), the face (31, and the list of faces 57), the size (32,
//! hundredths of a point), the text's own styles (33: bold, italic, underline, strike, down the
//! page), its colour (34), the caret (39), the box (42: the text's own extent, or the box it wraps
//! in), the balloon it stands in (45), wrapping at the box (53), the turn (58: tenths of a degree
//! past 180), its extent (63) and corners about its point (64), set round a circle (66; its radius
//! in tenths 67, counter-clockwise 68, spaced evenly 69, the stretch's start and end 70, 71), and
//! where its point lies in the box (72). The others are written as the app writes them for a
//! plain text.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::fonts;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::text::{CharStyle, TextAlign, TextBox, TextCircle};

/// The text's own styles' bits (record 33): bold, italic, underlined, struck through, and down
/// the page (read: bold 1, italic 2, underline 4, strike 8, down the page 16).
const BOLD: u32 = 0x1;
const ITALIC: u32 = 0x2;
const UNDERLINE: u32 = 0x4;
const STRIKE: u32 = 0x8;
const VERTICAL: u32 = 0x10;
/// A style run's own settings (the byte after its styles): its colour, its size share, its face
/// (read: 1 and 2; GUESS 4 for the face).
const RUN_COLOUR: u8 = 0x1;
const RUN_SIZE: u8 = 0x2;
const RUN_FACE: u8 = 0x4;
/// The turn's record: tenths of a degree, 180 degrees for none (read: 1800 upright, 2095 turned
/// 29.5 degrees clockwise).
const UPRIGHT: i64 = 1800;

/// One text block as the file keeps it: its string and its records in their order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Block {
    pub text: String,
    pub records: Vec<(u32, Vec<u8>)>,
}

impl Block {
    fn get(&self, id: u32) -> Option<&[u8]> {
        self.records.iter().find(|(i, _)| *i == id).map(|(_, b)| b.as_slice())
    }

    fn u32(&self, id: u32) -> Option<u32> {
        le32(self.get(id)?, 0)
    }

    fn i32s(&self, id: u32) -> Vec<i32> {
        self.get(id).map_or_else(Vec::new, |b| b.as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes(*c)).collect())
    }
}

/// The first four numbers of `v` (0 for those missing).
fn four(v: Vec<i32>) -> [i32; 4] {
    let mut it = v.into_iter();
    std::array::from_fn(|_| it.next().unwrap_or(0))
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn le16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

/// The records of an attribute blob, in order.
pub(super) fn records(b: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let (Some(id), Some(len)) = (le32(b, at), le32(b, at + 4)) {
        let Some(body) = b.get(at + 8..(at + 8).saturating_add(len as usize)) else { break };
        out.push((id, body.to_vec()));
        at += 8 + body.len();
    }
    out
}

fn blob(records: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (id, body) in records {
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
    }
    out
}

/// An array column's parts: each a length (little-endian) and its bytes.
pub(super) fn array_parts(b: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(len) = le32(b, at) {
        let Some(part) = b.get(at + 4..(at + 4).saturating_add(len as usize)) else { break };
        out.push(part);
        at += 4 + part.len();
    }
    out
}

fn array(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for p in parts {
        out.extend_from_slice(&(p.len() as u32).to_le_bytes());
        out.extend_from_slice(p);
    }
    out
}

/// A run record's runs: each its first character, its length and its bytes. The style runs'
/// length word counts their start and length too (read: 26 for 18 bytes).
fn runs(b: &[u8], counted: bool) -> Vec<(usize, usize, &[u8])> {
    let Some(n) = le32(b, 0) else { return Vec::new() };
    let mut out = Vec::new();
    let mut at = 4usize;
    for _ in 0..n.min(100_000) {
        let (Some(start), Some(len), Some(size)) = (le32(b, at), le32(b, at + 4), le32(b, at + 8)) else { break };
        let size = if counted { (size as usize).saturating_sub(8) } else { size as usize };
        let Some(body) = b.get(at + 12..(at + 12).saturating_add(size)) else { break };
        out.push((start as usize, len as usize, body));
        at += 12 + body.len();
    }
    out
}

fn run_record(runs: &[(usize, usize, Vec<u8>)], counted: bool) -> Vec<u8> {
    let mut out = (runs.len() as u32).to_le_bytes().to_vec();
    for (start, len, body) in runs {
        out.extend_from_slice(&(*start as u32).to_le_bytes());
        out.extend_from_slice(&(*len as u32).to_le_bytes());
        let size = body.len() + if counted { 8 } else { 0 };
        out.extend_from_slice(&(size as u32).to_le_bytes());
        out.extend_from_slice(body);
    }
    out
}

/// The added attributes' form of a run record: each run its bytes alone, after their length.
fn added_runs(bodies: &[Vec<u8>]) -> Vec<u8> {
    let mut out = (bodies.len() as u32).to_le_bytes().to_vec();
    for b in bodies {
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        out.extend_from_slice(b);
    }
    out
}

/// A colour word of the file: the 16-bit channel twice (read: 0xFFFFFFFF white).
fn colour_word(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u32 * 0x0001_0001
}

fn word_colour(w: u32) -> f32 {
    f32::from((w >> 16) as u16) / 65535.0
}

/// The faces a block names (record 57): each its name as listed and its PostScript name.
fn face_list(b: &Block) -> Vec<(String, String)> {
    let Some(r) = b.get(57) else { return Vec::new() };
    let n = le16(r, 0).unwrap_or(0);
    let mut out = Vec::new();
    let mut at = 2usize;
    let take = |at: &mut usize| -> Option<String> {
        let len = le16(r, *at)? as usize;
        let s = String::from_utf8_lossy(r.get(*at + 2..*at + 2 + len)?).into_owned();
        *at += 2 + len;
        Some(s)
    };
    for _ in 0..n {
        let (Some(shown), Some(ps)) = (take(&mut at), take(&mut at)) else { break };
        out.push((shown, ps));
    }
    out
}

/// The PostScript name of the face listed as `shown` (the faces the block names first, then the
/// faces we have; empty: the default face).
fn postscript(shown: &str, list: &[(String, String)]) -> String {
    if shown.is_empty() {
        return String::new();
    }
    if let Some((_, ps)) = list.iter().find(|(s, _)| s == shown) {
        return ps.clone();
    }
    fonts::faces()
        .iter()
        .find(|f| f.info.display() == shown || f.info.family == shown)
        .map_or_else(|| list.first().map_or_else(String::new, |(_, ps)| ps.clone()), |f| f.info.postscript.clone())
}

/// A face's name as listed and its PostScript name, for a text's `font` (empty: the default). A
/// face this device hasn't keeps its name (listed as its family and style, GUESS from the
/// PostScript name's parts: "Tahoma" listed "Tahoma Regular", as read).
fn face_names(font: &str) -> (String, String) {
    let f = fonts::chosen(font);
    if !font.is_empty() && f.info.postscript != font {
        let (family, style) = font.split_once('-').unwrap_or((font, "Regular"));
        return (format!("{family} {style}"), font.to_owned());
    }
    (f.info.display(), f.info.postscript.clone())
}

/// How far a text round a circle counter-clockwise reaches beyond it (its characters stand inside
/// it, their descent outside): measured across its first character (the caret's line runs from
/// the character's top to its foot).
fn reach_outside(t: &TextBox, radius: f32, dpi: u32) -> f32 {
    let px = t.size_px(dpi);
    let ((x0, y0), (x1, y1)) = t.caret(0, dpi);
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len = (dx * dx + dy * dy).sqrt();
    let out = ((x1 - t.x) * dx + (y1 - t.y) * dy) / len - radius;
    if out.is_finite() { out.clamp(0.0, px) } else { px / 4.0 }
}

/// The text of block `b` on a layer moved by `offset` (canvas pixels) at `dpi`; `middles` the
/// layer's balloons' middles (a text in a balloon, record 45 counting them from 1, keeps its box
/// about its middle).
pub(super) fn text_of(b: &Block, offset: Vec2, dpi: u32, middles: &[Vec2]) -> TextBox {
    let list = face_list(b);
    let shown = b.get(31).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_default();
    let font = postscript(&shown, &list);
    let size = b.u32(32).map_or(craftstudiopaint_engine::text::DEFAULT_SIZE, |s| s as f32 / 100.0);
    let colour = b.get(34).map_or(Rgba::BLACK, |c| {
        let w = |k: usize| le32(c, k * 4).map_or(0.0, word_colour);
        Rgba::new(w(0), w(1), w(2), 1.0)
    });
    let text = b.text.clone();
    let mut t = TextBox::new(&text, 0.0, 0.0, size, colour);
    t.font = font.clone();
    let flags = b.u32(33).unwrap_or(0);
    t.bold = flags & BOLD != 0;
    t.italic = flags & ITALIC != 0;
    t.underline = flags & UNDERLINE != 0;
    t.strike = flags & STRIKE != 0;
    t.vertical = flags & VERTICAL != 0;
    // the alignment: stored 0 left, 1 right, 2 centre, 3 to 6 the box's lines filled out (the
    // last line left, right, centred, every line)
    match b.u32(35).unwrap_or(0) {
        1 => t.align = TextAlign::Right,
        2 => t.align = TextAlign::Centre,
        3 => t.justify = Some(0),
        4 => t.justify = Some(2),
        5 => t.justify = Some(1),
        6 => t.justify = Some(3),
        _ => {}
    }
    if let Some((_, _, body)) = b.get(13).map(|r| runs(r, false)).and_then(|r| r.into_iter().next())
        && le32(body, 0) == Some(1)
        && let Some(v) = body.get(body.len().saturating_sub(8)..).and_then(|s| <[u8; 8]>::try_from(s).ok())
    {
        let v = f64::from_le_bytes(v);
        if v.is_finite() && v > 0.0 {
            t.line_space = v as f32;
        }
    }
    // the characters' own looks: the style runs, the underline and strike runs
    let n = text.chars().count();
    let base = t.base_style();
    let mut styles = vec![base; n];
    let mut own = false;
    let mut faces: Vec<String> = Vec::new();
    for (start, len, body) in b.get(11).map(|r| runs(r, true)).unwrap_or_default() {
        let (Some(&bits), Some(&mask)) = (body.first(), body.get(1)) else { continue };
        let colour = (mask & RUN_COLOUR != 0).then(|| {
            let c = |k: usize| le16(body, 2 + 2 * k).map_or(0.0, |v| f32::from(v) / 65535.0);
            Rgba::new(c(0), c(1), c(2), 1.0)
        });
        let share = body.get(8..16).and_then(|s| <[u8; 8]>::try_from(s).ok()).map(f64::from_le_bytes);
        let scale = share.filter(|s| mask & RUN_SIZE != 0 && s.is_finite() && *s > 0.0);
        let name_len = le16(body, 16).unwrap_or(0) as usize;
        let name: String = body
            .get(18..18 + name_len * 2)
            .map(|u| {
                char::decode_utf16(u.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)))
                    .filter_map(Result::ok)
                    .collect()
            })
            .unwrap_or_default();
        let face = if name.is_empty() { None } else { Some(postscript(&name, &list)) };
        for s in styles.iter_mut().skip(start).take(len) {
            s.bold = bits & 1 != 0 || t.bold;
            s.italic = bits & 2 != 0 || t.italic;
            if let Some(c) = colour {
                s.colour = c;
            }
            if let Some(k) = scale {
                s.size = size * (k / 100.0) as f32;
            }
            if let Some(f) = face.as_ref().filter(|f| **f != font) {
                let k = faces.iter().position(|x| x == f).unwrap_or_else(|| {
                    faces.push(f.clone());
                    faces.len() - 1
                });
                s.font = k as u16 + 1;
            }
        }
    }
    for (id, under) in [(16u32, true), (20, false)] {
        for (start, len, body) in b.get(id).map(|r| runs(r, false)).unwrap_or_default() {
            let on = le16(body, 0).unwrap_or(0) != 0;
            for s in styles.iter_mut().skip(start).take(len) {
                if under {
                    s.underline = on || t.underline;
                } else {
                    s.strike = on || t.strike;
                }
            }
        }
    }
    if styles.iter().any(|s| *s != base) {
        own = true;
    }
    if own {
        t.styles = styles;
        t.faces = faces;
    }
    let angle = b.u32(58).map_or(0.0, |v| (i64::from(v) - UPRIGHT) as f32 / 10.0);
    t.angle = angle.to_radians();
    let boxed = b.u32(53).unwrap_or(0) != 0;
    let in_balloon = b.u32(45).unwrap_or(0);
    let [r0, r1, r2, r3] = four(b.i32s(42));
    let middle =
        (in_balloon > 0).then(|| middles.get(in_balloon as usize - 1).copied()).flatten().unwrap_or(Vec2::ZERO);
    let (x0, y0) = (r0 as f32 + offset.x + middle.x, r1 as f32 + offset.y + middle.y);
    let (w, h) = ((r2 - r0) as f32, (r3 - r1) as f32);
    if boxed && w > 0.0 && h > 0.0 {
        t.frame = Some((w, h));
    }
    // the point: the box's corner less where the first corner stands from it, turned back
    let [c0, c1, _, _] = four(b.i32s(64));
    let (cx, cy) = (c0 as f32 / 100.0, c1 as f32 / 100.0);
    let (s, co) = t.turn().sin_cos();
    let (ux, uy) = (cx * co + cy * s, -cx * s + cy * co);
    if b.u32(66).unwrap_or(0) != 0 {
        // round a circle: the point its middle (GUESS: the radius the box's half less a line)
        let px = t.size_px(dpi);
        let start = b.get(70).and_then(|v| <[u8; 8]>::try_from(v).ok()).map_or(0.0, f64::from_be_bytes) as f32;
        let end = b.get(71).and_then(|v| <[u8; 8]>::try_from(v).ok()).map_or(360.0, f64::from_be_bytes) as f32;
        // its radius in tenths (read: 1000 for the tool's 100), its direction (counter-clockwise 1)
        // and its even spacing (GUESS which of the two is which: both read on together)
        let radius = b.u32(67).map_or(w / 2.0 - px, |r| r as f32 / 10.0);
        let radius = radius.clamp(craftstudiopaint_engine::text::CIRCLE_MIN, craftstudiopaint_engine::text::CIRCLE_MAX);
        let clockwise = b.u32(68).unwrap_or(0) == 0;
        let even = b.u32(69).unwrap_or(0) != 0;
        t.circle = Some(TextCircle { radius, clockwise, start, end, even });
        t.x = x0 - ux;
        t.y = y0 - uy;
    } else if t.vertical && t.frame.is_none() {
        // down the page: the point is the box's top right (as the file keeps it); ours stands
        // where our box's top right meets the file's
        t.x = x0;
        t.y = y0;
        let [_, by0, bx1, _] = laid_box(&t, dpi);
        t.x += (x0 + w) - bx1;
        t.y += y0 - by0;
    } else {
        t.x = x0 - ux;
        t.y = y0 - uy;
    }
    t
}

/// A text's box, upright, as the file keeps it: ours, a text down the page's widened to the
/// characters standing out of its column (read: the app draws such a text within the box kept,
/// cutting off what stands out of it).
fn laid_box(t: &TextBox, dpi: u32) -> [f32; 4] {
    let b = t.bounds(dpi);
    if !t.vertical {
        return b;
    }
    t.char_boxes(0, t.text.chars().count(), dpi)
        .iter()
        .filter(|c| c.iter().all(|v| v.is_finite()))
        .fold(b, |[x0, y0, x1, y1], &[cx0, cy0, cx1, cy1]| [x0.min(cx0), y0.min(cy0), x1.max(cx1), y1.max(cy1)])
}

/// The records of one text block as the app writes them for a plain text, with `t`'s own: its
/// string's runs, face, size, styles, colour, alignment, spacing, box, point, turn and circle;
/// `balloon` the balloon it stands in (counted from 1) and that balloon's middle, its box then
/// kept about it; `offscreen` none (the app draws it again).
pub(super) fn block_of(t: &TextBox, dpi: u32, balloon: Option<(u32, Vec2)>) -> (Block, Vec<u8>) {
    let n = t.text.chars().count();
    let (shown, ps) = face_names(&t.font);
    let mut faces: Vec<(String, String)> = vec![(shown.clone(), ps)];
    let styles = if t.styles.len() == n { t.styles.clone() } else { vec![t.base_style(); n] };
    let base = t.base_style();
    // the style runs: characters looking alike together
    let mut style_runs: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    let mut added_style: Vec<Vec<u8>> = Vec::new();
    let mut k = 0usize;
    while k < n.max(1) {
        let s = styles.get(k).copied().unwrap_or(base);
        let len = styles.iter().skip(k).take_while(|o| same_run(**o, s)).count().max(1);
        let bits = u8::from(s.bold) | u8::from(s.italic) << 1;
        let colour_own = s.colour != base.colour;
        let size_own = (s.size - base.size).abs() > 1e-3;
        let face = t.face_name(s.font).to_owned();
        let face_own = s.font != 0 && face != t.font;
        let mut body = vec![bits, 0];
        let mut mask = 0u8;
        let c = if colour_own { s.colour } else { Rgba::BLACK };
        if colour_own {
            mask |= RUN_COLOUR;
        }
        for v in [c.r, c.g, c.b] {
            body.extend_from_slice(
                &(if colour_own { (v.clamp(0.0, 1.0) * 65535.0).round() as u16 } else { 0 }).to_le_bytes(),
            );
        }
        let scale = if size_own && base.size > 0.0 { f64::from(s.size / base.size) * 100.0 } else { 0.0 };
        if size_own {
            mask |= RUN_SIZE;
        }
        body.extend_from_slice(&scale.to_le_bytes());
        let name: Vec<u16> = if face_own {
            mask |= RUN_FACE;
            let (shown, ps) = face_names(&face);
            if !faces.iter().any(|(_, p)| *p == ps) {
                faces.push((shown.clone(), ps));
            }
            shown.encode_utf16().collect()
        } else {
            Vec::new()
        };
        body.extend_from_slice(&(name.len() as u16).to_le_bytes());
        for u in name {
            body.extend_from_slice(&u.to_le_bytes());
        }
        if let Some(m) = body.get_mut(1) {
            *m = mask;
        }
        // the added form: the styles, the settings' bits, whether anything was set (read)
        let mut a = vec![bits, mask, u8::from(bits != 0 || mask != 0)];
        a.resize(14, 0);
        added_style.push(a);
        style_runs.push((k, if n == 0 { 0 } else { len }, body));
        k += len;
    }
    let whole = |v: Vec<u8>| vec![(0usize, n, v)];
    let stored_align: u16 = match (t.justify, t.align) {
        (Some(0), _) => 3,
        (Some(2), _) => 4,
        (Some(1), _) => 5,
        (Some(_), _) => 6,
        (None, TextAlign::Left) => 0,
        (None, TextAlign::Right) => 1,
        (None, TextAlign::Centre) => 2,
    };
    let layout_align: u32 = match t.align {
        TextAlign::Left => 0,
        TextAlign::Centre => 1,
        TextAlign::Right => 2,
    };
    let mut spacing = vec![1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    spacing.extend_from_slice(&f64::from(if t.line_space.is_finite() { t.line_space } else { 120.0 }).to_le_bytes());
    let mut ratio = 100f64.to_le_bytes().to_vec();
    ratio.extend_from_slice(&100f64.to_le_bytes());
    // the underline and strike runs (characters underlined or struck)
    let lined = |f: fn(&CharStyle) -> bool| -> Vec<(usize, usize, Vec<u8>)> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < n {
            let on = styles.get(i).is_some_and(f);
            let len = styles.iter().skip(i).take_while(|s| f(s) == on).count().max(1);
            if on {
                out.push((i, len, 1u16.to_le_bytes().to_vec()));
            }
            i += len;
        }
        out
    };
    let under = lined(|s| s.underline);
    let strike = lined(|s| s.strike);
    let bit = |on: bool, b: u32| if on { b } else { 0 };
    let flags = bit(t.bold, BOLD)
        | bit(t.italic, ITALIC)
        | bit(t.underline, UNDERLINE)
        | bit(t.strike, STRIKE)
        | bit(t.vertical, VERTICAL);
    let colour: Vec<u8> =
        [t.colour.r, t.colour.g, t.colour.b].iter().flat_map(|v| colour_word(*v).to_le_bytes()).collect();
    // where it lies: the box upright, the point, the corners turned about the box's middle
    let px = t.size_px(dpi);
    let (bx0, by0, bx1, by1, ax, ay) = match t.circle {
        Some(c) => {
            // the box round the circle as the app keeps it (the app finds the circle's middle
            // from the box's corner by it): clockwise, a line beyond the circle (read: radius
            // 100 at 30 px, 130); counter-clockwise, the characters' descent (read: 107, a
            // face reaching 6.2 below its line; whole pixels up, GUESS)
            let r = if c.clockwise || t.vertical {
                c.radius + px
            } else {
                c.radius + reach_outside(t, c.radius, dpi).ceil()
            };
            (t.x - r, t.y - r, t.x + r, t.y + r, t.x, t.y)
        }
        None => {
            let [x0, y0, x1, y1] = laid_box(t, dpi);
            let (ax, ay) = if t.vertical && t.frame_size().is_none() { (x1, y0) } else { (t.x, t.y) };
            (x0, y0, x1, y1, ax, ay)
        }
    };
    // the box in whole pixels; its corners turned about the text's middle, kept about the point
    // turned likewise (the point read back exactly, whatever the turn)
    let (mx, my) = ((bx0 + bx1) / 2.0, (by0 + by1) / 2.0);
    let (sin, cos) = t.turn().sin_cos();
    let turn = |x: f32, y: f32| (mx + (x - mx) * cos - (y - my) * sin, my + (x - mx) * sin + (y - my) * cos);
    let (wx0, wy0, wx1, wy1) = (bx0.floor(), by0.floor(), bx1.ceil(), by1.ceil());
    let (tax, tay) = turn(ax, ay);
    let mut corners = Vec::new();
    for (x, y) in [(wx0, wy0), (wx1, wy0), (wx1, wy1), (wx0, wy1)] {
        let (x, y) = turn(x, y);
        corners.extend_from_slice(&(((x - tax) * 100.0).round() as i32).to_le_bytes());
        corners.extend_from_slice(&(((y - tay) * 100.0).round() as i32).to_le_bytes());
    }
    // a text in a balloon keeps its box about the balloon's middle
    let (mid, number) = balloon.map_or((Vec2::ZERO, 0), |(k, m)| (m, k));
    let rect = [
        (wx0 - mid.x).round() as i32,
        (wy0 - mid.y).round() as i32,
        (wx1 - mid.x).round() as i32,
        (wy1 - mid.y).round() as i32,
    ];
    let rect_bytes: Vec<u8> = rect.iter().flat_map(|v| v.to_le_bytes()).collect();
    let extent: Vec<u8> = [(wx1 - wx0) as i32, (wy1 - wy0) as i32].iter().flat_map(|v| v.to_le_bytes()).collect();
    let point: Vec<u8> =
        [(ax - wx0).round() as i32, (ay - wy0).round() as i32].iter().flat_map(|v| v.to_le_bytes()).collect();
    let turned = (UPRIGHT + (t.turn().to_degrees() * 10.0).round() as i64).clamp(0, 3600) as u32;
    let mut reading_face = vec![4, 0, 50, 0, 0, 0, 0, 0, 0, 0];
    reading_face.extend_from_slice(&(shown.len() as u16).to_le_bytes());
    reading_face.extend_from_slice(shown.as_bytes());
    let mut face_rec = (faces.len() as u16).to_le_bytes().to_vec();
    for (s, p) in &faces {
        face_rec.extend_from_slice(&(s.len() as u16).to_le_bytes());
        face_rec.extend_from_slice(s.as_bytes());
        face_rec.extend_from_slice(&(p.len() as u16).to_le_bytes());
        face_rec.extend_from_slice(p.as_bytes());
    }
    let words = |v: &[u32]| -> Vec<u8> { v.iter().flat_map(|w| w.to_le_bytes()).collect() };
    let circle = t.circle;
    let (start, end) = circle.map_or((0.0, 360.0), |c| (f64::from(c.start), f64::from(c.end)));
    let empty = Vec::new;
    let records: Vec<(u32, Vec<u8>)> = vec![
        (11, run_record(&style_runs, true)),
        (26, run_record(&whole(ratio), false)),
        (17, empty()),
        (12, run_record(&whole(stored_align.to_le_bytes().to_vec()), false)),
        (13, run_record(&whole(spacing), false)),
        (14, empty()),
        (27, empty()),
        (28, empty()),
        (29, run_record(&whole(1u16.to_le_bytes().to_vec()), false)),
        (65, run_record(&whole(1u16.to_le_bytes().to_vec()), false)),
        (30, run_record(&whole(0u32.to_le_bytes().to_vec()), false)),
        (15, empty()),
        (19, empty()),
        (16, if under.is_empty() { empty() } else { run_record(&under, false) }),
        (20, if strike.is_empty() { empty() } else { run_record(&strike, false) }),
        (18, run_record(&whole(0u16.to_le_bytes().to_vec()), false)),
        (21, empty()),
        (22, empty()),
        (31, shown.as_bytes().to_vec()),
        (32, words(&[(t.size * 100.0).round().max(1.0) as u32])),
        (33, words(&[flags])),
        (34, colour),
        (35, words(&[u32::from(stored_align)])),
        (37, words(&[0])),
        (44, words(&[1000])),
        (38, words(&[2])),
        (43, words(&[50])),
        (39, words(&[n as u32, 0])),
        (40, empty()),
        (41, empty()),
        (42, rect_bytes),
        (45, words(&[number])),
        (46, words(&[0])),
        (47, reading_face),
        (48, words(&[1])),
        (53, words(&[u32::from(t.frame_size().is_some())])),
        (55, words(&[0])),
        (52, words(&[1])),
        (54, words(&[0, 0, 0, 0, u32::MAX])),
        (56, words(&[0, 1000, 0, u32::MAX, u32::MAX, u32::MAX])),
        (49, words(&[1003])),
        (50, words(&[0])),
        (51, words(&[0])),
        (57, face_rec),
        (58, words(&[turned])),
        (59, words(&[900])),
        (60, words(&[900])),
        (61, words(&[0])),
        (62, words(&[0])),
        (63, extent),
        (64, corners),
        (66, words(&[u32::from(circle.is_some())])),
        (67, words(&[circle.map_or(1000, |c| (c.radius * 10.0).round().max(0.0) as u32)])),
        (68, words(&[u32::from(circle.is_some_and(|c| !c.clockwise))])),
        (69, words(&[u32::from(circle.is_some_and(|c| c.even))])),
        (70, start.to_be_bytes().to_vec()),
        (71, end.to_be_bytes().to_vec()),
        (72, point),
        (73, words(&[1])),
        (74, words(&[u32::from(circle.is_some())])),
    ];
    // the added records: the runs in their short form, the faces' list left out, the rest the same
    let zero = |count: usize| added_runs(&vec![0u32.to_le_bytes().to_vec(); count]);
    let added: Vec<(u32, Vec<u8>)> = records
        .iter()
        .map(|(id, body)| {
            let short = match id {
                11 => added_runs(&added_style),
                12 => added_runs(&[layout_align.to_le_bytes().to_vec()]),
                16 => added_runs(&vec![1u32.to_le_bytes().to_vec(); under.len()]),
                20 => added_runs(&vec![1u32.to_le_bytes().to_vec(); strike.len()]),
                26 | 13 | 29 | 65 | 30 | 18 => zero(1),
                57 => Vec::new(),
                _ => body.clone(),
            };
            let short = if matches!(id, 16 | 20) && body.is_empty() { Vec::new() } else { short };
            (*id, short)
        })
        .collect();
    let added_blob = blob(&added);
    let mut added_part = (added_blob.len() as u32).to_le_bytes().to_vec();
    added_part.extend(added_blob);
    (Block { text: t.text.clone(), records }, added_part)
}

/// Whether two characters' looks share a style run (bold, italic, colour, size, face).
fn same_run(a: CharStyle, b: CharStyle) -> bool {
    a.bold == b.bold
        && a.italic == b.italic
        && a.colour == b.colour
        && (a.size - b.size).abs() < 1e-3
        && a.font == b.font
}

/// The columns of a text layer holding `texts` (the first its own, the others in the arrays),
/// each with the balloon it stands in (counted from 1) and that balloon's middle; `balloons`
/// whether the layer holds balloons.
pub(super) fn columns(
    texts: &[(TextBox, Option<(u32, Vec2)>)],
    dpi: u32,
    balloons: bool,
) -> Vec<(&'static str, &'static str, super::Value)> {
    use super::Value;
    let blocks: Vec<(Block, Vec<u8>)> = texts.iter().map(|(t, b)| block_of(t, dpi, *b)).collect();
    let first =
        blocks.first().cloned().unwrap_or_else(|| block_of(&TextBox::new("", 0.0, 0.0, 30.0, Rgba::BLACK), dpi, None));
    let rest = blocks.get(1..).unwrap_or_default();
    let mut added = first.1.clone();
    for (_, a) in rest {
        added.extend_from_slice(a);
    }
    let turned = texts.iter().any(|(t, _)| t.turn() != 0.0);
    let mut out: Vec<(&'static str, &'static str, Value)> = vec![
        ("MaterialContentType", "INTEGER", Value::Int(110)),
        ("TextLayerType", "INTEGER", Value::Int(i64::from(balloons))),
        ("TextLayerString", "BLOB", Value::Blob(first.0.text.as_bytes().to_vec())),
        ("TextLayerAttributes", "BLOB", Value::Blob(blob(&first.0.records))),
        ("TextLayerAddAttributesV01", "BLOB", Value::Blob(added)),
        ("TextLayerAttributesVersion", "INTEGER", Value::Int(1)),
        ("TextLayerNameAutoChangeEnabled", "INTEGER", Value::Int(1)),
    ];
    if !rest.is_empty() {
        let strings: Vec<Vec<u8>> = rest.iter().map(|(b, _)| b.text.as_bytes().to_vec()).collect();
        let attrs: Vec<Vec<u8>> = rest.iter().map(|(b, _)| blob(&b.records)).collect();
        out.push(("TextLayerStringArray", "BLOB", Value::Blob(array(&strings))));
        out.push(("TextLayerAttributesArray", "BLOB", Value::Blob(array(&attrs))));
    }
    if turned {
        // read: a turned text's layer carries the text format's version
        out.push(("TextLayerVersion", "INTEGER", Value::Int(16_814_081)));
    }
    out
}

/// The text blocks of a layer row: its own, then the arrays' (each with its records).
pub(super) fn blocks(string: &[u8], attributes: &[u8], strings: &[u8], attribute_array: &[u8]) -> Vec<Block> {
    let mut out = vec![Block { text: String::from_utf8_lossy(string).into_owned(), records: records(attributes) }];
    for (s, a) in array_parts(strings).into_iter().zip(array_parts(attribute_array)) {
        out.push(Block { text: String::from_utf8_lossy(s).into_owned(), records: records(a) });
    }
    out
}

/// Whether block `b`, read as `t`, holds something `t` doesn't: a record other than those a plain
/// text has, or one of them set otherwise than `t` written again sets it. What this app works out
/// anew from the text (the caret, the boxes, the corners, the app's own picture) and the faces'
/// names (a face this device hasn't is listed by a guess) aren't looked at; looks of characters
/// and paragraphs are, by what they say rather than byte for byte.
pub(super) fn unread(b: &Block, t: &TextBox, dpi: u32) -> bool {
    let (fresh, _) = block_of(t, dpi, None);
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-3 * b.abs().max(1.0);
    let le = |v: &[u8]| v.first_chunk::<8>().map(|v| f64::from_le_bytes(*v));
    let be = |v: &[u8]| v.first_chunk::<8>().map(|v| f64::from_be_bytes(*v));
    b.records.iter().any(|(id, body)| {
        let Some(ours) = fresh.get(*id) else { return !body.is_empty() };
        if body == ours {
            return false;
        }
        match id {
            // worked out anew, the underline and strike runs (read whole), the faces' names, and a
            // number that goes by the app's version (read: 1000 in older files, 1003 in newer: GUESS
            // that it is one)
            39 | 42 | 50 | 63 | 64 | 72 | 16 | 20 | 31 | 47 | 57 | 45 | 49 => false,
            // the style runs: their bits and what they set
            11 => runs(body, true).iter().any(|(_, _, r)| {
                let name = le16(r, 16).map_or(0, usize::from);
                r.len() != 18 + 2 * name
                    || r.first().is_none_or(|bits| bits & !3 != 0)
                    || r.get(1).is_none_or(|mask| mask & !(RUN_COLOUR | RUN_SIZE | RUN_FACE) != 0)
            }),
            // a run for each paragraph or stretch: every one as ours (the line spacing its percent)
            12 | 13 | 18 | 26 | 29 | 30 | 65 => {
                let one = runs(ours, false).first().map(|r| r.2.to_vec()).unwrap_or_default();
                runs(body, false).iter().any(|(_, _, r)| {
                    let same_spacing = *id == 13
                        && r.len() == one.len()
                        && r.get(..10) == one.get(..10)
                        && r.get(10..).and_then(le).zip(one.get(10..).and_then(le)).is_some_and(|(a, b)| near(a, b));
                    *r != one.as_slice() && !same_spacing
                })
            }
            // the circle's stretch, degrees
            70 | 71 => be(body).zip(be(ours)).is_none_or(|(a, b)| !near(a, b)),
            // a text not round a circle keeps the circle's settings the tool had
            67..=69 => t.circle.is_some(),
            _ => true,
        }
    })
}

/// The records' ids a block names (for checks).
#[cfg(test)]
pub(super) fn ids(b: &Block) -> Vec<u32> {
    b.records.iter().map(|(i, _)| *i).collect()
}

/// The records of `b` by id (for checks).
#[cfg(test)]
pub(super) fn by_id(b: &Block) -> std::collections::HashMap<u32, Vec<u8>> {
    b.records.iter().cloned().collect()
}
