//! Opening pictures made elsewhere as documents (File > Open), as measured: a **PNG** becomes one
//! raster layer named after the file, at the file's resolution (72 dpi without one), with no paper;
//! a **PSD** keeps its layers (names, opacity, blending modes, visibility, clipping, locked
//! transparency and folders) with no paper, at its resolution (72 dpi without one), its top layer
//! chosen. A **JPEG** opens as a PNG does. Reading is lenient: what can't be read is left out,
//! never a crash.

use std::sync::Arc;

use craftstudiopaint_engine::adjust::{Correction, Curve, Levels};
use craftstudiopaint_engine::document::{Document, Layer, LayerBlend, LayerId, LayerKind, MAX_SIDE, Mask, Paper};
use craftstudiopaint_engine::gradmap::GradientMap;
use craftstudiopaint_engine::raster::{Raster, TILE, Tile};
use craftstudiopaint_engine::subtool::BlendMode;

use crate::memory::Room;

/// What a file is, by its first bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Project,
    Png,
    Psd,
    Jpeg,
}

/// The kind of file `bytes` hold (none: not one we open).
pub fn format_of(bytes: &[u8]) -> Option<Format> {
    match bytes.get(..8)? {
        b"CRAFTPNT" => Some(Format::Project),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] => Some(Format::Png),
        b if b.starts_with(b"8BPS") => Some(Format::Psd),
        [0xFF, 0xD8, 0xFF, ..] => Some(Format::Jpeg),
        _ => None,
    }
}

/// The most pixels a picture opened may have (a canvas this big takes 4 GB as it is painted).
const MAX_PIXELS: u64 = 1 << 30;
/// The resolution a file without one opens at.
const DEFAULT_DPI: u32 = 72;

/// A file's name without its folder or ending.
pub fn stem(name: &str) -> String {
    let s = std::path::Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    if s.is_empty() { "Layer 1".to_owned() } else { s.to_owned() }
}

/// A picture from straight RGBA rows (`w` × `h`), premultiplied into tiles; tiles with nothing in
/// them are left out.
pub(crate) fn raster_from_straight(w: u32, h: u32, rgba: &[u8]) -> Raster {
    let mut r = Raster::new(w, h);
    let (cols, rows) = r.grid();
    for ty in 0..rows {
        for tx in 0..cols {
            let mut tile = Tile::transparent();
            let mut any = false;
            for (k, p) in tile.px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (tx * TILE + k as u32 % TILE, ty * TILE + k as u32 / TILE);
                if x >= w || y >= h {
                    continue;
                }
                let at = (y as usize * w as usize + x as usize) * 4;
                let Some(&[cr, cg, cb, ca]) = rgba.get(at..at + 4) else { continue };
                if ca == 0 {
                    continue;
                }
                any = true;
                let a = u32::from(ca);
                let pm = |v: u8| ((u32::from(v) * a + 127) / 255) as u8;
                *p = [pm(cr), pm(cg), pm(cb), ca];
            }
            if any {
                r.set_tile(tx, ty, Some(Arc::new(tile)));
            }
        }
    }
    r
}

fn check_size(w: u32, h: u32) -> Result<(), String> {
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(format!("The picture is too big to open ({w} × {h})."));
    }
    Ok(())
}

/// Room for a picture of one layer: its tiles, and its pixels twice over while they are made of them.
fn flat_picture(w: u32, h: u32, room: &Room) -> Result<(), String> {
    let layer = u64::from(w) * u64::from(h) * 4;
    room.canvas(w, h);
    room.take(layer, layer * 2);
    room.refused().map_or(Ok(()), |why| Err(why.to_owned()))
}

// ---- PNG ----

/// A PNG as a document: one raster layer named after the file `name`, no paper.
pub fn read_png(name: &str, bytes: &[u8]) -> Result<(Document, LayerId), String> {
    read_png_within(name, bytes, &Room::any())
}

/// [`read_png`], refused when it takes more than `room` has.
pub(crate) fn read_png_within(name: &str, bytes: &[u8], room: &Room) -> Result<(Document, LayerId), String> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = d.read_info().map_err(|e| format!("The PNG couldn't be read ({e})."))?;
    let (w, h) = (reader.info().width, reader.info().height);
    check_size(w, h)?;
    flat_picture(w, h, room)?;
    let dpi = reader
        .info()
        .pixel_dims
        .filter(|p| p.unit == png::Unit::Meter && p.xppu > 0)
        .map_or(DEFAULT_DPI, |p| ((p.xppu as f32 * 0.0254).round() as u32).clamp(1, 9_999));
    let size = reader.output_buffer_size().ok_or("The PNG is too big to open.")?;
    let mut buf = vec![0; size];
    let frame = reader.next_frame(&mut buf).map_err(|e| format!("The PNG couldn't be read ({e})."))?;
    let (colour, _) = reader.output_color_type();
    let px = (w as usize) * (h as usize);
    let src = buf.get(..frame.buffer_size()).unwrap_or_default();
    let mut rgba = vec![0u8; px * 4];
    for (i, out) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let get = |k: usize| src.get(k).copied().unwrap_or(0);
        *out = match colour {
            png::ColorType::Rgba => [get(i * 4), get(i * 4 + 1), get(i * 4 + 2), get(i * 4 + 3)],
            png::ColorType::Rgb => [get(i * 3), get(i * 3 + 1), get(i * 3 + 2), 255],
            png::ColorType::GrayscaleAlpha => [get(i * 2), get(i * 2), get(i * 2), get(i * 2 + 1)],
            png::ColorType::Grayscale => [get(i), get(i), get(i), 255],
            png::ColorType::Indexed => [0, 0, 0, 0],
        };
    }
    let mut layer = Document::new(w, h, dpi).blank_layer(1, stem(name), LayerKind::Raster);
    layer.pixels = raster_from_straight(w, h, &rgba);
    let doc = Document::from_parts(w, h, dpi, Paper::NONE, vec![layer]);
    Ok((doc, 1))
}

/// A JPEG as a document, as a PNG opens: one raster layer named after the file, no paper, at its
/// resolution (72 dpi without one).
pub fn read_jpeg(name: &str, bytes: &[u8]) -> Result<(Document, LayerId), String> {
    read_jpeg_within(name, bytes, &Room::any())
}

/// [`read_jpeg`], refused when it takes more than `room` has.
pub(crate) fn read_jpeg_within(name: &str, bytes: &[u8], room: &Room) -> Result<(Document, LayerId), String> {
    let mut d = jpeg_decoder::Decoder::new(std::io::Cursor::new(bytes));
    let px = d.decode().map_err(|e| format!("The JPEG couldn't be read ({e})."))?;
    let info = d.info().ok_or("The JPEG couldn't be read.")?;
    let (mut w, mut h) = (u32::from(info.width), u32::from(info.height));
    check_size(w, h)?;
    flat_picture(w, h, room)?;
    // four inks from a file no Adobe marker says keeps them turned over, as they are (the decoder
    // turns every one over)
    let plain = adobe_transform(bytes).is_none();
    let n = w as usize * h as usize;
    let mut rgba = vec![0u8; n * 4];
    let get = |k: usize| px.get(k).copied().unwrap_or(0);
    for (i, out) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *out = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => [get(i * 3), get(i * 3 + 1), get(i * 3 + 2), 255],
            jpeg_decoder::PixelFormat::L8 => [get(i), get(i), get(i), 255],
            jpeg_decoder::PixelFormat::L16 => [get(i * 2), get(i * 2), get(i * 2), 255],
            jpeg_decoder::PixelFormat::CMYK32 => {
                // (what is left of the paper under each ink)
                let left = |c: usize| if plain { get(i * 4 + c) } else { 255 - get(i * 4 + c) };
                let (c, m, y, k) = (left(0), left(1), left(2), left(3));
                let f = |v: u8| ((u16::from(v) * u16::from(k)) / 255) as u8;
                [f(c), f(m), f(y), 255]
            }
        };
    }
    // a camera's picture, taken with the camera turned
    let turn = d.exif_data().map_or(1, exif_turn);
    if turn > 1 {
        rgba = turned(&rgba, w as usize, h as usize, turn);
        if turn > 4 {
            (w, h) = (h, w);
        }
    }
    let dpi = jfif_dpi(bytes).unwrap_or(DEFAULT_DPI);
    let mut layer = Document::new(w, h, dpi).blank_layer(1, stem(name), LayerKind::Raster);
    layer.pixels = raster_from_straight(w, h, &rgba);
    Ok((Document::from_parts(w, h, dpi, Paper::NONE, vec![layer]), 1))
}

/// How a picture is turned to be looked at (the Exif standard's orientation, 1 to 8: 1 as it is) from
/// its Exif data, a TIFF header first.
fn exif_turn(exif: &[u8]) -> u16 {
    let big = exif.starts_with(b"MM");
    let u16_at = |i: usize| {
        let b: [u8; 2] = exif.get(i..i.checked_add(2)?)?.try_into().ok()?;
        Some(if big { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) })
    };
    let find = || {
        let b: [u8; 4] = exif.get(4..8)?.try_into().ok()?;
        let at = if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) } as usize;
        let n = usize::from(u16_at(at)?);
        // (each entry 12 bytes: its tag, kind, count and value)
        let entry = (0..n).map(|i| at + 2 + i * 12).find(|e| u16_at(*e) == Some(0x0112))?;
        u16_at(entry + 8)
    };
    find().filter(|t| (1..=8).contains(t)).unwrap_or(1)
}

/// Straight RGBA pixels, `w` × `h`, turned as orientation `turn` asks (over 4: the sides change places).
fn turned(rgba: &[u8], w: usize, h: usize, turn: u16) -> Vec<u8> {
    let (nw, nh) = if turn > 4 { (h, w) } else { (w, h) };
    let src = rgba.as_chunks::<4>().0;
    let mut out = vec![0u8; rgba.len()];
    for (i, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i % nw.max(1), i / nw.max(1));
        let (rx, ry) = (nw - 1 - x, nh.saturating_sub(1 + y));
        let (sx, sy) = match turn {
            2 => (rx, y),
            3 => (rx, ry),
            4 => (x, ry),
            5 => (y, x),
            6 => (y, rx),
            7 => (ry, rx),
            8 => (ry, x),
            _ => (x, y),
        };
        if let Some(p) = src.get(sy * w + sx) {
            *px = *p;
        }
    }
    out
}

/// A JPEG's resolution from its JFIF header, when it gives one in dots per inch or centimetre.
fn jfif_dpi(bytes: &[u8]) -> Option<u32> {
    let app0 = bytes.get(2..20)?;
    if app0.get(..2)? != [0xFF, 0xE0] || app0.get(4..9)? != b"JFIF\0" {
        return None;
    }
    let unit = *app0.get(11)?;
    let x = u32::from(u16::from_be_bytes([*app0.get(12)?, *app0.get(13)?]));
    match unit {
        1 if x > 0 => Some(x.min(9_999)),
        2 if x > 0 => Some(((x as f32 * 2.54).round() as u32).clamp(1, 9_999)),
        _ => None,
    }
}

/// A picture's straight RGBA pixels and size from any of the kinds a watermark, Color Match and the
/// Sub View take: PNG, JPEG, BMP, Targa, TIFF or WebP.
pub fn any_picture_rgba(name: &str, bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let bad = || format!("{name} couldn't be read.");
    let checked = |p: Option<(u32, u32, Vec<u8>)>| {
        let (w, h, px) = p.ok_or_else(bad)?;
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS || px.len() != w as usize * h as usize * 4 {
            return Err(bad());
        }
        Ok((w, h, px))
    };
    match bytes {
        [b'B', b'M', ..] => checked(bmp_rgba(bytes)),
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => checked(tiff_rgba(bytes)),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => checked(webp_rgba(bytes)),
        _ if format_of(bytes).is_none() && name.to_ascii_lowercase().ends_with(".tga") => checked(tga_rgba(bytes)),
        _ => picture_rgba(name, bytes)
            .map_err(|_| "Only PNG, JPEG, BMP, Targa, TIFF and WebP pictures can be used.".to_owned()),
    }
}

/// A picture's width, height and straight RGBA pixels.
pub type Picture = (u32, u32, Vec<u8>);

/// A .clip, PSD or PSB document as Color Match takes it (read: its file filter takes them),
/// flattened: straight RGBA and size; none when `bytes` are none of them. Each is read as File ›
/// Open reads it and flattened as exports are.
pub fn document_picture_rgba(name: &str, bytes: &[u8]) -> Option<Result<Picture, String>> {
    Some(document_of(name, bytes)?.map(|d| {
        let r = crate::files::flattened(&d);
        (r.width(), r.height(), crate::files::straight(&r))
    }))
}

/// A .clip, PSD or PSB document flattened as `document_picture_rgba` takes it, as a PNG; none when
/// `bytes` are none of them.
pub fn document_png(name: &str, bytes: &[u8]) -> Option<Result<Vec<u8>, String>> {
    Some(document_of(name, bytes)?.and_then(|d| crate::files::png_bytes(&d)))
}

/// A .clip, PSD or PSB document as File › Open reads it; none when `bytes` are none of them.
fn document_of(name: &str, bytes: &[u8]) -> Option<Result<Document, String>> {
    if crate::clip::is_clip(bytes) {
        Some(crate::clip::read(bytes).map(|d| d.0))
    } else if bytes.starts_with(b"8BPS") {
        Some(read_psd(name, bytes).map(|d| d.0))
    } else {
        None
    }
}

/// A BMP's pixels: 1, 4 or 8 bits through its colour table (8 and 4 bits run-length too), 16 bits
/// (5-5-5, or as its bit fields say), 24 bits, or 32 bits (blue, green, red and alpha, or as its
/// bit fields say); rows bottom up, or top down when its height is negative; the old 12-byte
/// header too (its sizes in 16 bits, its table's colours in 3 bytes). Pixels a run-length file
/// skips are left clear (ours).
fn bmp_rgba(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let u16_at = |i: usize| Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]));
    let u32_at = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let data = u32_at(10)? as usize;
    let head = u32_at(14)? as usize;
    let core = head == 12;
    let (w, h, bits, compression) = if core {
        (i32::from(u16_at(18)?), i32::from(u16_at(20)?), u16_at(24)?, 0)
    } else {
        (u32_at(18)? as i32, u32_at(22)? as i32, u16_at(28)?, u32_at(30)?)
    };
    if !(core || head >= 40) || w <= 0 || h == 0 || (core && !matches!(bits, 1 | 4 | 8 | 24)) {
        return None;
    }
    // run-length files are bottom up
    if matches!(compression, 1 | 2) && h < 0 {
        return None;
    }
    // the bit fields: red, green, blue and alpha masks (after a plain header, or in a longer one)
    let masks: Option<[u32; 4]> = match (compression, bits) {
        (0, 16) => Some([0x7C00, 0x03E0, 0x001F, 0]),
        (0, 1 | 4 | 8 | 24 | 32) | (1, 8) | (2, 4) => None,
        (3 | 6, 16 | 32) => {
            let alpha = if compression == 6 || head >= 56 { u32_at(66).unwrap_or(0) } else { 0 };
            Some([u32_at(54)?, u32_at(58)?, u32_at(62)?, alpha])
        }
        _ => return None,
    };
    let (w, top_down) = (w as u32, h < 0);
    let h = h.unsigned_abs();
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    let row = (w as usize).checked_mul(usize::from(bits))?.div_ceil(32) * 4;
    let colours = match if core { 0 } else { u32_at(46).unwrap_or(0) as usize } {
        0 if bits <= 8 => 1 << bits,
        n => n,
    };
    let (table, step) = (14 + head, if core { 3 } else { 4 });
    let entry = |i: usize| -> Option<[u8; 4]> {
        if i >= colours {
            return None;
        }
        let &[b0, g, r] = b.get(table + i * step..table + i * step + 3)? else { return None };
        Some([r, g, b0, 255])
    };
    // a run-length file's colour numbers, as stored (bottom row first); none where it skips
    let runs = match compression {
        1 | 2 => Some(bmp_runs(b.get(data..)?, w as usize, h as usize, compression == 2)),
        _ => None,
    };
    // a channel's value under its mask, as 0..255
    let field = |v: u32, mask: u32| -> Option<u8> {
        if mask == 0 {
            return None;
        }
        let (shift, width) = (mask.trailing_zeros(), mask.count_ones());
        let top = (1u64 << width) - 1;
        Some(((u64::from((v & mask) >> shift) * 255 + top / 2) / top) as u8)
    };
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h as usize {
        let src = if top_down { y } else { h as usize - 1 - y };
        if let Some(runs) = &runs {
            for x in 0..w as usize {
                let px = match runs.get(src * w as usize + x)? {
                    Some(i) => entry(usize::from(*i))?,
                    None => [0; 4],
                };
                out.extend_from_slice(&px);
            }
            continue;
        }
        let line = b.get(data + src * row..data + src * row + row)?;
        for x in 0..w as usize {
            let px = match (bits, masks) {
                (1 | 4 | 8, _) => {
                    let per = 8 / usize::from(bits);
                    let byte = *line.get(x / per)?;
                    let shift = 8 - usize::from(bits) * (x % per + 1);
                    entry(usize::from(byte >> shift) & ((1 << bits) - 1))?
                }
                (24, _) => {
                    let &[b0, g, r] = line.get(x * 3..x * 3 + 3)? else { return None };
                    [r, g, b0, 255]
                }
                (16 | 32, Some([mr, mg, mb, ma])) => {
                    let v = if bits == 16 {
                        u32::from(u16::from_le_bytes(line.get(x * 2..x * 2 + 2)?.try_into().ok()?))
                    } else {
                        u32::from_le_bytes(line.get(x * 4..x * 4 + 4)?.try_into().ok()?)
                    };
                    let f = |m| field(v, m).unwrap_or(0);
                    [f(mr), f(mg), f(mb), field(v, ma).unwrap_or(255)]
                }
                // the fourth byte is alpha when any pixel has one (ours: always read as alpha)
                (32, None) => {
                    let &[b0, g, r, a] = line.get(x * 4..x * 4 + 4)? else { return None };
                    [r, g, b0, a]
                }
                _ => return None,
            };
            out.extend_from_slice(&px);
        }
    }
    // a file whose alpha is nothing everywhere is opaque
    if bits >= 16 && out.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        out.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
    }
    Some((w, h, out))
}

/// A run-length BMP's colour numbers (`four`: 4 bits a number, two to a byte), `w` × `h`, the bottom
/// row first as stored: counted runs of one byte; escapes ending the row, the picture, jumping
/// ahead, or giving numbers as they are (padded to two bytes); pixels jumped over or never reached
/// are none.
fn bmp_runs(src: &[u8], w: usize, h: usize, four: bool) -> Vec<Option<u8>> {
    let mut out = vec![None; w * h];
    let (mut x, mut y, mut i) = (0usize, 0usize, 0usize);
    let nibble = |byte: u8, k: usize| {
        if !four {
            byte
        } else if k.is_multiple_of(2) {
            byte >> 4
        } else {
            byte & 0x0F
        }
    };
    let mut put = |x: usize, y: usize, v: u8| {
        if x < w
            && let Some(o) = out.get_mut(y * w + x)
        {
            *o = Some(v);
        }
    };
    while let (Some(&n), Some(&v)) = (src.get(i), src.get(i + 1)) {
        i += 2;
        if y >= h {
            break;
        }
        if n > 0 {
            for k in 0..usize::from(n) {
                put(x, y, nibble(v, k));
                x += 1;
            }
            continue;
        }
        match v {
            0 => (x, y) = (0, y + 1),
            1 => break,
            2 => {
                let (Some(&dx), Some(&dy)) = (src.get(i), src.get(i + 1)) else { break };
                i += 2;
                (x, y) = (x + usize::from(dx), y + usize::from(dy));
            }
            n => {
                let n = usize::from(n);
                for k in 0..n {
                    let Some(&byte) = src.get(i + if four { k / 2 } else { k }) else { break };
                    put(x, y, nibble(byte, k));
                    x += 1;
                }
                i += (if four { n.div_ceil(2) } else { n }).next_multiple_of(2);
            }
        }
    }
    out
}

/// A Targa's pixels: true colour (15 / 16, 24 or 32 bits), through its colour map (8 or 16-bit
/// indices into 15 / 16, 24 or 32-bit entries) or grey (8 bits, or 16 with alpha), uncompressed or
/// run-length, any way up or across.
fn tga_rgba(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let id = usize::from(*b.first()?);
    let (map, kind) = (*b.get(1)?, *b.get(2)?);
    let u16_at = |i: usize| Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]));
    let (map_first, map_len, map_bits) = (usize::from(u16_at(3)?), usize::from(u16_at(5)?), *b.get(7)?);
    let (w, h) = (u32::from(u16_at(12)?), u32::from(u16_at(14)?));
    let (bits, desc) = (*b.get(16)?, *b.get(17)?);
    let (mapped, grey) = (matches!(kind, 1 | 9), matches!(kind, 3 | 11));
    let fits = match kind {
        1 | 9 => map == 1 && matches!(bits, 8 | 16) && matches!(map_bits, 15 | 16 | 24 | 32),
        2 | 10 => matches!(bits, 15 | 16 | 24 | 32),
        3 | 11 => matches!(bits, 8 | 16),
        _ => false,
    };
    if !fits || map > 1 {
        return None;
    }
    // 15 / 16 bits: five each of red, green and blue, the top bit alpha when the file says so
    let alpha_bit = desc & 0x0F != 0;
    let colour = |s: &[u8]| -> Option<[u8; 4]> {
        Some(match *s {
            [lo, hi] if !grey => {
                let v = u16::from_le_bytes([lo, hi]);
                let five = |k: u16| ((u32::from((v >> k) & 31) * 255 + 15) / 31) as u8;
                let a = if !alpha_bit || v & 0x8000 != 0 { 255 } else { 0 };
                [five(10), five(5), five(0), a]
            }
            [b0, g, r] => [r, g, b0, 255],
            [b0, g, r, a] => [r, g, b0, a],
            _ => return None,
        })
    };
    let entry = usize::from(map_bits).div_ceil(8);
    let table = 18 + id;
    let n = usize::from(bits).div_ceil(8);
    let mut at = table + if map == 1 { map_len * entry } else { 0 };
    let read = |at: usize| -> Option<[u8; 4]> {
        let s = b.get(at..at + n)?;
        if mapped {
            let i = match *s {
                [i] => usize::from(i),
                [lo, hi] => usize::from(u16::from_le_bytes([lo, hi])),
                _ => return None,
            };
            let k = i.checked_sub(map_first).filter(|k| *k < map_len)?;
            colour(b.get(table + k * entry..table + (k + 1) * entry)?)
        } else if grey {
            Some(match *s {
                [v] => [v, v, v, 255],
                [v, a] => [v, v, v, a],
                _ => return None,
            })
        } else {
            colour(s)
        }
    };
    let count = w as usize * h as usize;
    let mut px: Vec<[u8; 4]> = Vec::with_capacity(count);
    while px.len() < count {
        if kind < 9 {
            px.push(read(at)?);
            at += n;
        } else {
            let head = *b.get(at)?;
            at += 1;
            let run = usize::from(head & 0x7F) + 1;
            if head & 0x80 != 0 {
                let p = read(at)?;
                at += n;
                px.extend(std::iter::repeat_n(p, run.min(count - px.len())));
            } else {
                for _ in 0..run.min(count - px.len()) {
                    px.push(read(at)?);
                    at += n;
                }
            }
        }
    }
    // 16 bits with every alpha bit clear: opaque
    if n == 2 && !grey && px.iter().all(|p| p[3] == 0) {
        px.iter_mut().for_each(|p| p[3] = 255);
    }
    let (top_down, right_to_left) = (desc & 0x20 != 0, desc & 0x10 != 0);
    let mut out = Vec::with_capacity(count * 4);
    for y in 0..h as usize {
        let src = if top_down { y } else { h as usize - 1 - y };
        let line = px.get(src * w as usize..(src + 1) * w as usize)?;
        if right_to_left {
            line.iter().rev().for_each(|p| out.extend_from_slice(p));
        } else {
            line.iter().for_each(|p| out.extend_from_slice(p));
        }
    }
    Some((w, h, out))
}

/// A TIFF's pixels: 8 or 16-bit grey, RGB or RGBA (alpha straight or premultiplied), CMYK (with or
/// without alpha), YCbCr (its chroma shared by blocks of pixels as the file says, made RGB by its
/// coefficients and black and white levels), CIE L*a*b* (with or without alpha), or 8 or 16-bit
/// indices through a colour map; in strips or tiles, the samples together or in separate planes;
/// uncompressed, LZW, Deflate or PackBits, with or without the horizontal predictor, or JPEG
/// (grey, RGB or YCbCr made RGB, or CMYK; the file's shared tables put before each piece); the
/// first picture in the file.
fn tiff_rgba(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let le = b.first()? == &b'I';
    let u16_at = |i: usize| {
        let s = [*b.get(i)?, *b.get(i + 1)?];
        Some(if le { u16::from_le_bytes(s) } else { u16::from_be_bytes(s) })
    };
    let u32_at = |i: usize| {
        let s: [u8; 4] = b.get(i..i + 4)?.try_into().ok()?;
        Some(if le { u32::from_le_bytes(s) } else { u32::from_be_bytes(s) })
    };
    let dir = u32_at(4)? as usize;
    let entries = usize::from(u16_at(dir)?);
    // a tag's values (shorts or longs), read where they are kept
    let values = |kind: u16, count: usize, at: usize| -> Option<Vec<u32>> {
        let size = match kind {
            3 => 2,
            4 => 4,
            _ => return None,
        };
        let from = if size * count <= 4 { at } else { u32_at(at)? as usize };
        (0..count).map(|i| if size == 2 { u16_at(from + i * 2).map(u32::from) } else { u32_at(from + i * 4) }).collect()
    };
    // a tag's bytes (bytes or undefined), read where they are kept
    let bytes_of = |kind: u16, count: usize, at: usize| -> Option<Vec<u8>> {
        if !matches!(kind, 1 | 7) {
            return None;
        }
        let from = if count <= 4 { at } else { u32_at(at)? as usize };
        b.get(from..from.checked_add(count)?).map(<[u8]>::to_vec)
    };
    // a tag's rationals (signed ones too), kept where its offset says
    let rationals = |kind: u16, count: usize, at: usize| -> Option<Vec<f32>> {
        let from = u32_at(at)? as usize;
        let signed = match kind {
            5 => false,
            10 => true,
            _ => return None,
        };
        let number = |v: u32| if signed { v as i32 as f32 } else { v as f32 };
        let over = |v: u32| if signed { (v as i32 as f32).max(1.0) } else { v.max(1) as f32 };
        (0..count).map(|i| Some(number(u32_at(from + i * 8)?) / over(u32_at(from + i * 8 + 4)?))).collect()
    };
    let (mut w, mut h, mut compression, mut photometric, mut samples) = (0, 0, 1, 2, 1);
    // YCbCr: the luma weights, the chroma's blocks (across, down) and the black and white levels
    let (mut weights, mut sub, mut levels) = ([0.299f32, 0.587, 0.114], (2, 2), None::<Vec<f32>>);
    // ITU L*a*b*: the numbers the samples' ends stand for (lightness, a*, b*)
    let mut decode = None::<Vec<f32>>;
    let mut tables: Option<Vec<u8>> = None;
    let (mut offsets, mut counts, mut extra, mut bits) = (Vec::new(), Vec::new(), 0, vec![8]);
    let (mut predictor, mut planar, mut map) = (1, 1, Vec::new());
    let (mut strip_rows, mut tile, mut inks) = (u32::MAX, (0, 0), 1);
    for e in 0..entries {
        let at = dir + 2 + e * 12;
        let (tag, kind, count) = (u16_at(at)?, u16_at(at + 2)?, u32_at(at + 4)? as usize);
        let first = || values(kind, 1, at + 8).and_then(|v| v.first().copied());
        match tag {
            256 => w = first()?,
            257 => h = first()?,
            258 => bits = values(kind, count, at + 8)?,
            259 => compression = first()?,
            262 => photometric = first()?,
            273 | 324 => offsets = values(kind, count, at + 8)?,
            277 => samples = first()?,
            278 => strip_rows = first()?,
            279 | 325 => counts = values(kind, count, at + 8)?,
            284 => planar = first()?,
            317 => predictor = first()?,
            320 => map = values(kind, count.min(3 * 65_536), at + 8)?,
            322 => tile.0 = first()?,
            323 => tile.1 = first()?,
            332 => inks = first()?,
            338 => extra = first()?,
            347 => tables = bytes_of(kind, count, at + 8),
            433 => decode = rationals(kind, 6, at + 8),
            529 => weights = rationals(kind, 3, at + 8)?.try_into().ok()?,
            530 => {
                let v = values(kind, 2, at + 8)?;
                sub = (*v.first()? as usize, *v.get(1)? as usize);
            }
            532 => levels = rationals(kind, 6, at + 8),
            _ => {}
        }
    }
    let n = samples as usize;
    let depth = *bits.first()?;
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    if bits.iter().any(|b| *b != depth) || !(depth == 8 || depth == 16) || !matches!(planar, 1 | 2) {
        return None;
    }
    // CIE L*a*b* (8), its ICC form (9: a* and b* about the middle) and its ITU form (10: each
    // number over a range)
    let (palette, cmyk, jpeg, lab) =
        (photometric == 3, photometric == 5, compression == 7, matches!(photometric, 8..=10));
    // YCbCr inside a JPEG is made RGB by its decoder; outside, here
    let ycc = photometric == 6 && !jpeg;
    let kinds =
        matches!((photometric, n), (0 | 1, 1 | 2) | (2, 3 | 4) | (3, 1) | (5, 4 | 5) | (6, 3) | (8..=10, 1 | 3 | 4));
    if !kinds || offsets.len() != counts.len() {
        return None;
    }
    // the chroma shared by blocks 1, 2 or 4 across and no taller than wide (the public format's)
    let blocky = ycc && sub != (1, 1);
    if ycc && (!matches!(sub.0, 1 | 2 | 4) || !matches!(sub.1, 1 | 2 | 4) || sub.1 > sub.0) {
        return None;
    }
    if (palette && map.len() != 3 << depth)
        || (cmyk && inks != 1)
        || !matches!(compression, 1 | 5 | 7 | 8 | 32946 | 32773)
        || (jpeg && (depth != 8 || planar != 1 || !matches!((photometric, n), (0 | 1, 1) | (2 | 6, 3) | (5, 4))))
        || (blocky && (planar != 1 || predictor != 1))
    {
        return None;
    }
    let size = usize::from(depth == 16) + 1;
    let (wu, hu) = (w as usize, h as usize);
    // the pieces: strips the whole width, or tiles; each plane its own pieces when separate
    let (planes, per) = if planar == 2 { (n, 1) } else { (1, n) };
    // strips with no rows-per-strip number share the rows out evenly (ours)
    let strip_rows =
        if strip_rows == u32::MAX { hu.div_ceil((offsets.len() / planes).max(1)) } else { strip_rows as usize };
    let tiled = tile.0 > 0 && tile.1 > 0;
    let (pw, ph) = if tiled { (tile.0 as usize, tile.1 as usize) } else { (wu, strip_rows.clamp(1, hu)) };
    let (across, down) = (wu.div_ceil(pw), hu.div_ceil(ph));
    if offsets.len() != across.checked_mul(down)?.checked_mul(planes)? || pw.checked_mul(ph)? > MAX_PIXELS as usize {
        return None;
    }
    let mut v = vec![0u32; wu.checked_mul(hu)?.checked_mul(n)?];
    for (k, (o, c)) in offsets.iter().zip(&counts).enumerate() {
        let (plane, at) = (k / (across * down), k % (across * down));
        let (px, py) = (at % across * pw, at / across * ph);
        // a strip's rows (the last one short), a tile's always whole
        let rows = if tiled { ph } else { ph.min(hu - py) };
        // blocks of YCbCr: each its lumas (across, then down) and then its two chromas
        let want = if blocky {
            pw.div_ceil(sub.0) * rows.div_ceil(sub.1) * (sub.0 * sub.1 + 2) * size
        } else {
            pw * per * size * rows
        };
        let piece = b.get(*o as usize..(*o as usize).checked_add(*c as usize)?)?;
        let mut raw = match compression {
            1 => piece.to_vec(),
            5 => lzw(piece, want)?,
            8 | 32946 => miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(piece, want).ok()?,
            7 => jpeg_piece(&jpeg_stream(tables.as_deref(), piece), pw, rows, per)?,
            _ => {
                let mut raw = Vec::with_capacity(want);
                let mut i = 0;
                while i < piece.len() && raw.len() < want {
                    let k = *piece.get(i)? as i8;
                    i += 1;
                    if k >= 0 {
                        let len = k as usize + 1;
                        raw.extend_from_slice(piece.get(i..i + len)?);
                        i += len;
                    } else if k != -128 {
                        raw.extend(std::iter::repeat_n(*piece.get(i)?, (1 - k as isize) as usize));
                        i += 1;
                    }
                }
                raw
            }
        };
        raw.truncate(want);
        if raw.len() < want {
            return None;
        }
        // the samples as numbers: each row's differences added up when the predictor is on
        let mut s: Vec<u32> = if size == 2 {
            raw.as_chunks::<2>()
                .0
                .iter()
                .map(|s| u32::from(if le { u16::from_le_bytes(*s) } else { u16::from_be_bytes(*s) }))
                .collect()
        } else {
            raw.iter().map(|s| u32::from(*s)).collect()
        };
        if blocky {
            s = unblock(&s, pw, rows, sub);
        }
        if predictor == 2 && !jpeg {
            let top = if size == 2 { 0xFFFF } else { 0xFF };
            for line in s.chunks_mut(pw * per) {
                // each sample after the first pixel adds the one a pixel before it
                for i in per..line.len() {
                    if let (Some(&before), Some(now)) = (line.get(i - per), line.get(i)) {
                        let sum = (now + before) & top;
                        if let Some(v) = line.get_mut(i) {
                            *v = sum;
                        }
                    }
                }
            }
        }
        // the piece laid in its place, cut at the picture's edges
        for r in 0..rows.min(hu - py) {
            for x in 0..pw.min(wu - px) {
                for q in 0..per {
                    let into = ((py + r) * wu + px + x) * n + if planar == 2 { plane } else { q };
                    if let (Some(d), Some(&from)) = (v.get_mut(into), s.get((r * pw + x) * per + q)) {
                        *d = from;
                    }
                }
            }
        }
    }
    // 16 bits taken to 8 (rounded)
    let byte = |s: u32| if size == 2 { ((s * 255 + 32_767) / 65_535) as u8 } else { s as u8 };
    let ink = |c: u32, m: u32, y: u32, k: u32| {
        let left = |i: u32| ((255 - u32::from(byte(i))) * (255 - u32::from(byte(k))) + 127) / 255;
        [left(c) as u8, left(m) as u8, left(y) as u8]
    };
    // YCbCr's black and white levels: the file's, else luma from none to the top and chroma about
    // the middle (the public library's: 0, 255, 128 for 8 bits)
    let (top, half) = if size == 2 { (65_535.0, 32_768.0) } else { (255.0, 128.0) };
    let [y0, y1, b0, b1, r0, r1]: [f32; 6] =
        levels.and_then(|l| l.try_into().ok()).unwrap_or([0.0, top, half, top, half, top]);
    let ycc_rgb = |y: u32, cb: u32, cr: u32| {
        let spread = |v: u32, black: f32, white: f32, top: f32| (v as f32 - black) * top / (white - black).max(1.0);
        let (y, cb, cr) = (spread(y, y0, y1, 255.0), spread(cb, b0, b1, 127.0), spread(cr, r0, r1, 127.0));
        let [lr, lg, lb] = weights;
        let r = cr * (2.0 - 2.0 * lr) + y;
        let bl = cb * (2.0 - 2.0 * lb) + y;
        let g = (y - lb * bl - lr * r) / lg.max(1e-6);
        [r, g, bl].map(|c| c.round().clamp(0.0, 255.0) as u8)
    };
    // CIE L*a*b*: lightness 0 to the top for 0 to 100, a* and b* signed; the ICC form's a* and b*
    // about the middle (a 16-bit sample 257 a step); the ITU form's each from its least to its
    // most over the samples' range (the file's, else lightness 0 to 100, a* -85 to 85, b* -75 to
    // 125: the public format's)
    let [l0, l1, a0, a1, bb0, bb1]: [f32; 6] =
        decode.and_then(|d| d.try_into().ok()).unwrap_or([0.0, 100.0, -85.0, 85.0, -75.0, 125.0]);
    let lab_rgb = |l: u32, a: u32, b: u32, grey: bool| {
        let step = if size == 2 { 256.0 } else { 1.0 };
        let signed = |v: u32| if size == 2 { f32::from(v as u16 as i16) / step } else { f32::from(v as u8 as i8) };
        let centred = |v: u32| v as f32 * 255.0 / top - 128.0;
        let over = |v: u32, lo: f32, hi: f32| lo + v as f32 * (hi - lo) / top;
        let lab = match photometric {
            9 => [l as f32 * 100.0 / top, centred(a), centred(b)],
            10 => [over(l, l0, l1), over(a, a0, a1), over(b, bb0, bb1)],
            _ => [l as f32 * 100.0 / top, signed(a), signed(b)],
        };
        // a lightness alone is grey
        let lab = if grey { [lab[0], 0.0, 0.0] } else { lab };
        craftstudiopaint_engine::colormatch::from_lab(lab)
    };
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    for p in v.chunks_exact(n).take(w as usize * h as usize) {
        let grey = |s: u32| if photometric == 0 { 255 - byte(s) } else { byte(s) };
        let (rgb, a) = match *p {
            [i] if palette => {
                let at = |k: usize| map.get((k << depth) + i as usize).map(|c| (c >> 8) as u8);
                ([at(0)?, at(1)?, at(2)?], 255)
            }
            // CMYK: each ink takes its share off the paper's white, black off all three
            [c, m, y, k] if cmyk => (ink(c, m, y, k), 255),
            [c, m, y, k, a] if cmyk => (ink(c, m, y, k), byte(a)),
            [y, cb, cr] if ycc => (ycc_rgb(y, cb, cr), 255),
            [l] if lab => (lab_rgb(l, 0, 0, true), 255),
            [l, a, b] if lab => (lab_rgb(l, a, b, false), 255),
            [l, a, b, al] if lab => (lab_rgb(l, a, b, false), byte(al)),
            [s] => ([grey(s); 3], 255),
            [s, a] => ([grey(s); 3], byte(a)),
            [r, g, bl] => ([byte(r), byte(g), byte(bl)], 255),
            [r, g, bl, a] => ([byte(r), byte(g), byte(bl)], byte(a)),
            _ => return None,
        };
        // premultiplied alpha (extra sample 1) made straight
        let un = |c: u8| {
            if extra == 1 && a > 0 {
                ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
            } else {
                c
            }
        };
        out.extend_from_slice(&[un(rgb[0]), un(rgb[1]), un(rgb[2]), a]);
    }
    (out.len() == w as usize * h as usize * 4).then_some((w, h, out))
}

/// A JPEG inside a TIFF piece made whole: the file's shared tables (less their end marker) before
/// the piece (less its start marker), or the piece alone when the file has none.
fn jpeg_stream(tables: Option<&[u8]>, piece: &[u8]) -> Vec<u8> {
    match (tables, piece.strip_prefix(&[0xFF, 0xD8])) {
        (Some(t), Some(rest)) if t.starts_with(&[0xFF, 0xD8]) && t.ends_with(&[0xFF, 0xD9]) => {
            let mut s = t.get(..t.len() - 2).unwrap_or_default().to_vec();
            s.extend_from_slice(rest);
            s
        }
        _ => piece.to_vec(),
    }
}

/// A TIFF piece's JPEG decoded into `w` × `rows` pixels of `per` samples (1 grey, 3 colour, 4 the
/// CMYK inks), cut or padded to the piece's size.
fn jpeg_piece(stream: &[u8], w: usize, rows: usize, per: usize) -> Option<Vec<u8>> {
    let mut d = jpeg_decoder::Decoder::new(std::io::Cursor::new(stream));
    let mut px = d.decode().ok()?;
    let info = d.info()?;
    let comps = match info.pixel_format {
        jpeg_decoder::PixelFormat::L8 => 1,
        jpeg_decoder::PixelFormat::RGB24 => 3,
        jpeg_decoder::PixelFormat::CMYK32 => {
            // the decoder hands back each sample turned over (255 less it); a TIFF keeps the inks
            // as they are, an Adobe-marked stream turned over already, and its YCCK's black alone
            match adobe_transform(stream) {
                None => px.iter_mut().for_each(|v| *v = 255 - *v),
                Some(2) => {
                    px.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.iter_mut().take(3).for_each(|v| *v = 255 - *v))
                }
                Some(_) => {}
            }
            4
        }
        _ => return None,
    };
    if comps != per {
        return None;
    }
    let (jw, jh) = (usize::from(info.width), usize::from(info.height));
    let across = w.min(jw) * per;
    let mut out = vec![0u8; w.checked_mul(rows)?.checked_mul(per)?];
    for r in 0..rows.min(jh) {
        let from = px.get(r * jw * per..r * jw * per + across)?;
        out.get_mut(r * w * per..r * w * per + across)?.copy_from_slice(from);
    }
    Some(out)
}

/// The colour transform of a JPEG's Adobe marker (0 none, 1 YCbCr, 2 YCCK), when it has one.
fn adobe_transform(stream: &[u8]) -> Option<u8> {
    let mut i = 2;
    while i + 4 <= stream.len() && stream.get(i) == Some(&0xFF) {
        let marker = *stream.get(i + 1)?;
        if marker == 0xDA {
            return None;
        }
        let len = usize::from(u16::from_be_bytes([*stream.get(i + 2)?, *stream.get(i + 3)?]));
        let seg = stream.get(i + 4..i + 2 + len)?;
        if marker == 0xEE && seg.starts_with(b"Adobe") {
            return seg.get(11).copied();
        }
        i += 2 + len;
    }
    None
}

/// YCbCr samples kept in blocks (`sub` pixels across and down share one chroma pair: each block
/// its lumas row by row, then its two chromas) laid out as three samples a pixel for a piece
/// `w` × `rows`.
fn unblock(s: &[u32], w: usize, rows: usize, (bw, bh): (usize, usize)) -> Vec<u32> {
    let mut out = vec![0u32; w * rows * 3];
    let each = bw * bh + 2;
    for (k, block) in s.chunks_exact(each).enumerate() {
        let (bx, by) = (k % w.div_ceil(bw) * bw, k / w.div_ceil(bw) * bh);
        let (Some(&cb), Some(&cr)) = (block.get(bw * bh), block.get(bw * bh + 1)) else { continue };
        for j in 0..bh {
            for i in 0..bw {
                let (x, y) = (bx + i, by + j);
                let at = (y * w + x) * 3;
                if let (true, Some(&luma), Some(px)) =
                    (x < w && y < rows, block.get(j * bw + i), out.get_mut(at..at + 3))
                {
                    px.copy_from_slice(&[luma, cb, cr]);
                }
            }
        }
    }
    out
}

/// A TIFF strip's LZW codes undone (codes from 9 to 12 bits, highest bit first, the next width
/// taken one code early; 256 clears the table, 257 ends), at most `most` bytes.
fn lzw(src: &[u8], most: usize) -> Option<Vec<u8>> {
    // each code's string: the code before it, its last byte, its length
    let mut table: Vec<(u16, u8, u32)> = (0..=255u8).map(|c| (0, c, 1)).collect();
    table.extend([(0, 0, 0), (0, 0, 0)]);
    let mut out = Vec::new();
    let (mut width, mut at, mut prev) = (9usize, 0usize, None::<u16>);
    // the string of `code` added to `out`; its first byte
    let emit = |table: &[(u16, u8, u32)], code: u16, out: &mut Vec<u8>| -> Option<u8> {
        let len = table.get(usize::from(code))?.2 as usize;
        let start = out.len();
        out.resize(start + len, 0);
        let (mut c, mut i) = (code, start + len);
        while i > start {
            let (before, last, _) = *table.get(usize::from(c))?;
            i -= 1;
            *out.get_mut(i)? = last;
            c = before;
        }
        out.get(start).copied()
    };
    while at + width <= src.len() * 8 && out.len() < most {
        let mut code = 0u16;
        for k in at..at + width {
            code = code << 1 | u16::from((src.get(k / 8)? >> (7 - k % 8)) & 1);
        }
        at += width;
        match code {
            256 => {
                table.truncate(258);
                (width, prev) = (9, None);
                continue;
            }
            257 => break,
            _ => {}
        }
        // the code's string out, and the string before it with this one's first byte kept
        let (from, again) = match usize::from(code) {
            c if c < table.len() => (code, false),
            // not in the table yet: the string before and its own first byte again
            c if c == table.len() => (prev?, true),
            _ => return None,
        };
        let first = emit(&table, from, &mut out)?;
        if again {
            out.push(first);
        }
        if let Some(p) = prev.filter(|_| table.len() < 4096) {
            let len = table.get(usize::from(p))?.2 + 1;
            table.push((p, first, len));
        }
        prev = Some(code);
        if table.len() + 1 >= 1 << width && width < 12 {
            width += 1;
        }
    }
    out.truncate(most);
    Some(out)
}

/// A WebP's pixels (lossy or lossless).
fn webp_rgba(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(b)).ok()?;
    let mut buf = vec![0; d.output_buffer_size()?];
    d.read_image(&mut buf).ok()?;
    let (w, h) = d.dimensions();
    let rgba = if d.has_alpha() {
        buf
    } else {
        buf.as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect()
    };
    Some((w, h, rgba))
}

/// A picture's straight RGBA pixels and size (a PNG or a JPEG), to use as it is.
pub fn picture_rgba(name: &str, bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let (doc, id) = match format_of(bytes) {
        Some(Format::Png) => read_png(name, bytes)?,
        Some(Format::Jpeg) => read_jpeg(name, bytes)?,
        _ => return Err("Only PNG and JPEG pictures can be used.".to_owned()),
    };
    let l = doc.layer(id).ok_or("The picture couldn't be read.")?;
    let (w, h) = doc.size();
    let raw = l.pixels.read_rect(l.pixels.bounds());
    let mut out = Vec::with_capacity(raw.len());
    for [r, g, b, a] in raw.as_chunks::<4>().0 {
        let un =
            |v: u8| if *a == 0 { 0 } else { ((u32::from(v) * 255 + u32::from(*a) / 2) / u32::from(*a)).min(255) as u8 };
        out.extend_from_slice(&[un(*r), un(*g), un(*b), *a]);
    }
    Ok((w, h, out))
}

// ---- PSD ----

struct Rd<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let b: &'a [u8] = self.b;
        let s = b.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).and_then(|s| s.first().copied())
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }

    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }

    fn skip(&mut self, n: usize) -> Option<()> {
        self.take(n).map(|_| ())
    }
}

/// How a PSD's pictures are kept: a large-document file's (PSB's) longer lengths, the bits a
/// sample (1 for a bitmap, 8, 16 or 32), the colour mode (0 bitmap, 1 grey, 2 indexed, 3 RGB, 4
/// CMYK, 7 multichannel, 8 duotone, 9 Lab), the channels, an indexed file's colours (256 reds, greens, blues) and the
/// index shown clear.
#[derive(Clone, Copy, Debug)]
struct Kept<'a> {
    big: bool,
    depth: u16,
    mode: u16,
    channels: u16,
    table: &'a [u8],
    clear: Option<u8>,
}

impl Kept<'_> {
    /// A section's or a layer channel's length: 8 bytes in a PSB, else 4.
    fn len(self, rd: &mut Rd) -> Option<usize> {
        if self.big {
            usize::try_from(u64::from_be_bytes(rd.take(8)?.try_into().ok()?)).ok()
        } else {
            rd.u32().map(|n| n as usize)
        }
    }

    /// A packed row's size: 4 bytes in a PSB, else 2.
    fn row(self, rd: &mut Rd) -> Option<usize> {
        if self.big { rd.u32().map(|n| n as usize) } else { rd.u16().map(usize::from) }
    }

    /// Bytes a sample.
    fn size(self) -> usize {
        match self.depth {
            16 => 2,
            32 => 4,
            _ => 1,
        }
    }

    /// A pixel's colour from its channels' samples (`c`: the colour channels in order): grey (and
    /// duotone, kept as grey) as it is; an index through the file's colours; CMYK as each ink left
    /// off the paper's white times black's, the file keeping each ink as how much white is left
    /// (the public format's); Lab with lightness 0..255 for 0..100 and a and b about 128;
    /// multichannel's first three inks as CMYK's three, one alone as grey.
    fn rgb(self, c: [u8; 4]) -> [u8; 3] {
        let [a, b, d, k] = c;
        match self.mode {
            0 | 1 | 8 => [a; 3],
            2 => [0, 256, 512].map(|at| self.table.get(at + usize::from(a)).copied().unwrap_or(0)),
            4 => {
                let f = |v: u8| ((u32::from(v) * u32::from(k) + 127) / 255) as u8;
                [f(a), f(b), f(d)]
            }
            7 => match self.channels {
                1 => [a; 3],
                2 => [a, b, 255],
                _ => [a, b, d],
            },
            9 => craftstudiopaint_engine::colormatch::from_lab([
                f32::from(a) * 100.0 / 255.0,
                f32::from(b) - 128.0,
                f32::from(d) - 128.0,
            ]),
            _ => [a, b, d],
        }
    }

    /// How many colour channels come before the alpha (a multichannel file's all inks).
    fn colours(self) -> usize {
        match self.mode {
            0 | 1 | 2 | 8 => 1,
            4 => 4,
            7 => usize::from(self.channels),
            _ => 3,
        }
    }

    /// A pixel's alpha: its alpha channel's, or none for the index an indexed file shows clear.
    fn alpha(self, first: u8, alpha: u8) -> u8 {
        if self.mode == 2 && self.clear == Some(first) { 0 } else { alpha }
    }
}

/// A 32-bit sample (linear light, 1 the top) as 8 bits: a colour's made sRGB, an alpha's as it is.
fn float_byte(v: f32, colour: bool) -> u8 {
    let v = if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
    let v = if !colour {
        v
    } else if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Additional layer information blocks whose lengths are 8 bytes in a PSB (the public format's).
const LONG_KEYS: [&[u8; 4]; 13] = [
    b"LMsk", b"Lr16", b"Lr32", b"Layr", b"Mt16", b"Mt32", b"Mtrn", b"Alph", b"FMsk", b"lnk2", b"FEid", b"FXid", b"PxSD",
];

/// `count` planes `w` × `h` (8 bits a sample) after their compression word `compression`: raw;
/// PackBits rows (every plane's rows' sizes first); zip of them all; or zip with each row kept as
/// differences from the sample before (32-bit rows as differences byte by byte, each float's four
/// bytes kept a quarter row apart); 16-bit samples taken to 8 (rounded), 32-bit ones too (the
/// first `colours` planes made sRGB). Short data is left clear.
fn planes(
    rd: &mut Rd,
    compression: u16,
    w: usize,
    h: usize,
    count: usize,
    colours: usize,
    kept: Kept,
) -> Option<Vec<Vec<u8>>> {
    let size = kept.size();
    // a bitmap's rows eight pixels a byte
    let row = if kept.depth == 1 { w.div_ceil(8) } else { w.checked_mul(size)? };
    let each = row.checked_mul(h)?;
    let all = each.checked_mul(count)?;
    // (no packing makes more of its bytes than this: a damaged file's sizes make nothing)
    if all > rd.b.len().saturating_sub(rd.at).saturating_mul(1100) {
        return None;
    }
    let mut raw = match compression {
        0 => rd.take(all).map_or_else(|| rd.b.get(rd.at..).unwrap_or_default().to_vec(), <[u8]>::to_vec),
        1 => {
            let mut sizes = Vec::with_capacity(count.checked_mul(h)?);
            for _ in 0..count * h {
                sizes.push(kept.row(rd)?);
            }
            let mut out = Vec::with_capacity(all);
            for s in sizes {
                out.extend(unpack(rd.take(s).unwrap_or_default(), row));
            }
            out
        }
        2 | 3 => {
            let rest = rd.b.get(rd.at..).unwrap_or_default();
            let mut out = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(rest, all).ok()?;
            rd.at = rd.b.len();
            if compression == 3 {
                out.resize(all, 0);
                for line in out.chunks_mut(row.max(1)) {
                    if size == 4 {
                        let mut before = 0u8;
                        for v in line.iter_mut() {
                            before = before.wrapping_add(*v);
                            *v = before;
                        }
                        let shuffled = line.to_vec();
                        for (x, f) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                            for (k, byte) in f.iter_mut().enumerate() {
                                *byte = shuffled.get(k * w + x).copied().unwrap_or(0);
                            }
                        }
                    } else if size == 2 {
                        let mut before = 0u16;
                        for s in line.as_chunks_mut::<2>().0 {
                            before = before.wrapping_add(u16::from_be_bytes(*s));
                            *s = before.to_be_bytes();
                        }
                    } else {
                        let mut before = 0u8;
                        for v in line.iter_mut() {
                            before = before.wrapping_add(*v);
                            *v = before;
                        }
                    }
                }
            }
            out
        }
        _ => return None,
    };
    raw.resize(all, 0);
    if kept.depth == 1 {
        // a bitmap's pixels: each row's first the top bit of its first byte, a set bit black (the
        // public format's)
        let bit = |p: &[u8], x: usize, y: usize| p.get(y * row + x / 8).is_some_and(|b| b & (0x80 >> (x % 8)) != 0);
        return Some(
            raw.chunks(each.max(1))
                .take(count)
                .map(|p| (0..w * h).map(|k| if bit(p, k % w, k / w) { 0 } else { 255 }).collect())
                .collect(),
        );
    }
    Some(
        raw.chunks(each.max(1))
            .take(count)
            .enumerate()
            .map(|(i, p)| {
                if size == 4 {
                    p.as_chunks::<4>().0.iter().map(|s| float_byte(f32::from_be_bytes(*s), i < colours)).collect()
                } else if size == 2 {
                    p.as_chunks::<2>()
                        .0
                        .iter()
                        .map(|s| ((u32::from(u16::from_be_bytes(*s)) * 255 + 32_767) / 65_535) as u8)
                        .collect()
                } else {
                    p.to_vec()
                }
            })
            .collect(),
    )
}

/// A layer mode from its PSD key (the ones we lack as normal).
fn blend_of(key: &[u8]) -> LayerBlend {
    let m = match key {
        b"pass" => return LayerBlend::Through,
        b"dark" => BlendMode::Darken,
        b"mul " => BlendMode::Multiply,
        b"idiv" => BlendMode::ColorBurn,
        b"lbrn" => BlendMode::LinearBurn,
        b"fsub" => BlendMode::Subtract,
        b"lite" => BlendMode::Lighten,
        b"scrn" => BlendMode::Screen,
        b"div " => BlendMode::ColorDodge,
        b"lddg" => BlendMode::Add,
        b"over" => BlendMode::Overlay,
        b"sLit" => BlendMode::SoftLight,
        b"hLit" => BlendMode::HardLight,
        b"diff" => BlendMode::Difference,
        b"vLit" => BlendMode::VividLight,
        b"lLit" => BlendMode::LinearLight,
        b"pLit" => BlendMode::PinLight,
        b"hMix" => BlendMode::HardMix,
        b"smud" => BlendMode::Exclusion,
        b"dkCl" => BlendMode::DarkerColor,
        b"lgCl" => BlendMode::LighterColor,
        b"fdiv" => BlendMode::Divide,
        b"hue " => BlendMode::Hue,
        b"sat " => BlendMode::Saturation,
        b"colr" => BlendMode::Color,
        b"lum " => BlendMode::Brightness,
        _ => BlendMode::Normal,
    };
    LayerBlend::Mode(m)
}

/// PackBits rows into `out` (`len` bytes wanted).
fn unpack(src: &[u8], len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut i = 0;
    while out.len() < len {
        let Some(&n) = src.get(i) else { break };
        i += 1;
        let n = n as i8;
        if n >= 0 {
            let count = n as usize + 1;
            out.extend_from_slice(src.get(i..i + count).unwrap_or_default());
            i += count;
        } else if n != -128 {
            let count = (1 - i16::from(n)) as usize;
            let Some(&v) = src.get(i) else { break };
            i += 1;
            out.extend(std::iter::repeat_n(v, count));
        }
    }
    out.truncate(len);
    out.resize(len, 0);
    out
}

/// One channel's plane (`w` × `h`) from its data (its compression first); `colour` for a colour
/// channel's (not an alpha's or a mask's).
fn plane(data: &[u8], w: usize, h: usize, colour: bool, kept: Kept) -> Option<Vec<u8>> {
    let mut rd = Rd { b: data, at: 0 };
    let compression = rd.u16()?;
    planes(&mut rd, compression, w, h, 1, usize::from(colour), kept)?.pop()
}

/// A PSD layer mask's place (left, top, right, bottom), its value outside it and its flags.
type MaskPlace = ((i32, i32, i32, i32), u8, u8);

/// A layer read from a PSD before its folders are made.
struct Record {
    name: String,
    rect: (i32, i32, i32, i32),
    channels: Vec<(i16, usize)>,
    /// The layer mask's place, its colour outside it and its flags (with a vector mask too: the
    /// vector mask drawn as pixels).
    mask: Option<MaskPlace>,
    /// With a vector mask too, the user's own mask's ("real": channel -3).
    real: Option<MaskPlace>,
    blend: LayerBlend,
    opacity: u8,
    clip: bool,
    flags: u8,
    /// Section divider: 1 open folder, 2 closed folder, 3 a folder's end.
    divider: u32,
    /// The protection flags (none when the record has no `lspf` block).
    locks: u32,
    /// The correction of an adjustment layer.
    adjust: Option<Correction>,
}

/// The correction an adjustment layer's block (`key`, its `data`) stands for, where ours has one:
/// levels, curves, invert, posterize, threshold, colour balance, hue/saturation,
/// brightness/contrast and gradient map.
fn adjustment(key: &[u8], data: &[u8]) -> Option<Correction> {
    let mut d = Rd { b: data, at: 0 };
    let signed = |d: &mut Rd| d.u16().map(|v| f32::from(v as i16));
    match key {
        b"nvrt" => Some(Correction::Reverse),
        b"post" => Some(Correction::Posterize { levels: u32::from(d.u16()?).clamp(2, 20) }),
        b"thrs" => Some(Correction::Binarize { threshold: u32::from(d.u16()?).clamp(1, 255), keep_alpha: true }),
        b"brit" => {
            let (brightness, contrast) = (signed(&mut d)?, signed(&mut d)?);
            Some(Correction::BrightnessContrast {
                brightness: brightness.clamp(-100.0, 100.0),
                contrast: contrast.clamp(-100.0, 100.0),
            })
        }
        b"blnc" => {
            let mut levels = [[0.0f32; 3]; 3];
            for range in &mut levels {
                for v in range.iter_mut() {
                    *v = signed(&mut d)?.clamp(-100.0, 100.0);
                }
            }
            Some(Correction::ColourBalance { levels, keep: d.u8().unwrap_or(1) != 0 })
        }
        b"hue2" => {
            // version, colourise and its three numbers, then the master's hue, saturation, lightness
            d.skip(2 + 2 + 6)?;
            let (hue, saturation, luminosity) = (signed(&mut d)?, signed(&mut d)?, signed(&mut d)?);
            Some(Correction::HueSaturation {
                hue: hue.clamp(-180.0, 180.0),
                saturation: saturation.clamp(-100.0, 100.0),
                luminosity: luminosity.clamp(-100.0, 100.0),
            })
        }
        b"curv" => {
            // points (not a table), version, a bit for each channel given (all, red, green, blue,
            // ...), then each given channel's points: output then input, 0..255
            if d.u8()? != 0 {
                return None;
            }
            d.skip(2)?;
            let given = (u32::from(d.u16()?) << 16) | u32::from(d.u16()?);
            let mut out: [Curve; 4] = std::array::from_fn(|_| Curve::default());
            for bit in 0..32u32 {
                if given & (1 << bit) == 0 {
                    continue;
                }
                let n = d.u16()?;
                let mut pts = Vec::with_capacity(usize::from(n.min(19)));
                for _ in 0..n {
                    let (y, x) = (d.u16()?, d.u16()?);
                    pts.push((f32::from(x.min(255)), f32::from(y.min(255))));
                }
                if let Some(c) = out.get_mut(bit as usize) {
                    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
                    if pts.len() >= 2 {
                        *c = Curve { points: pts };
                    }
                }
            }
            Some(Correction::ToneCurve(out))
        }
        b"levl" => {
            d.skip(2)?;
            let mut out = [Levels::default(); 4];
            for l in &mut out {
                let (floor, ceiling, out_low, out_high) = (d.u16()?, d.u16()?, d.u16()?, d.u16()?);
                // its gamma brightens above 1 (in hundredths): the middle wedge's place it stands for
                let gamma = (f32::from(d.u16()?) / 100.0).clamp(0.1, 9.99);
                *l = Levels {
                    shadow: f32::from(floor.min(255)),
                    middle: 0.5f32.powf(gamma),
                    highlight: f32::from(ceiling.min(255)),
                    out_low: f32::from(out_low.min(255)),
                    out_high: f32::from(out_high.min(255)),
                };
            }
            Some(Correction::Levels(out))
        }
        b"grdm" => {
            // version (1, or 3 with the way it mixes), reversed, dithered, the way, the name, then
            // the colour stops: place (0..4096), middle (%), colour space and four numbers, two
            // spare bytes (the opacity stops and the rest dropped: ours has neither)
            let version = d.u16()?;
            let reversed = d.u8()? != 0;
            d.skip(1)?;
            let mix = if version == 3 {
                match d.take(4)? {
                    b"Perc" => 2,
                    b"Lnr " => 3,
                    _ => 0,
                }
            } else {
                0
            };
            let name = d.u32()? as usize;
            d.skip(name.checked_mul(2)?)?;
            let n = d.u16()?;
            let mut stops = Vec::with_capacity(usize::from(n.min(256)));
            for _ in 0..n {
                let place = (d.u32()?.min(4096) as f32) / 4096.0;
                d.skip(4)?;
                let space = d.u16()?;
                let c = [d.u16()?, d.u16()?, d.u16()?];
                d.skip(4)?;
                stops.push((if reversed { 1.0 - place } else { place }, psd_colour(space, c)));
            }
            if stops.is_empty() {
                return None;
            }
            let mut map = GradientMap::new(stops);
            map.mix = mix;
            Some(Correction::GradientMap(map))
        }
        _ => None,
    }
}

/// A PSD colour (its space and first three numbers, 0..65535) as straight sRGB bytes: RGB, and
/// HSB (hue in 1/65536ths of a turn); any other space reads as grey from its first number.
fn psd_colour(space: u16, [a, b, c]: [u16; 3]) -> [u8; 3] {
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    let unit = |v: u16| f32::from(v) / 65535.0;
    match space {
        0 => [a, b, c].map(|v| byte(unit(v))),
        1 => {
            let (h, s, v) = (unit(a) * 6.0, unit(b), unit(c));
            let f = h.fract();
            let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
            let rgb = match h as u32 % 6 {
                0 => [v, t, p],
                1 => [q, v, p],
                2 => [p, v, t],
                3 => [p, q, v],
                4 => [t, p, v],
                _ => [v, p, q],
            };
            rgb.map(byte)
        }
        _ => [byte(unit(a)); 3],
    }
}

/// A layer's or mask's rectangle (left, top, right, bottom). One no picture has, as a damaged file may
/// hold, is empty: nothing is to be made of its size.
fn psd_rect(rd: &mut Rd) -> Option<(i32, i32, i32, i32)> {
    let (top, left, bottom, right) = (rd.i32()?, rd.i32()?, rd.i32()?, rd.i32()?);
    let (w, h) = (i64::from(right) - i64::from(left), i64::from(bottom) - i64::from(top));
    let fits = w >= 0 && h >= 0 && w.checked_mul(h).is_some_and(|n| n as u64 <= MAX_PIXELS);
    // (far enough off the canvas is no place either: sums on it stay in range)
    let near = [left, top, right, bottom].iter().all(|v| v.unsigned_abs() <= 1 << 24);
    Some(if fits && near { (left, top, right, bottom) } else { (0, 0, 0, 0) })
}

fn record(rd: &mut Rd, kept: Kept) -> Option<Record> {
    let rect = psd_rect(rd)?;
    let n = rd.u16()?;
    let mut channels = Vec::new();
    for _ in 0..n.min(56) {
        let id = rd.u16()? as i16;
        let len = kept.len(rd)?;
        channels.push((id, len));
    }
    rd.skip(4)?;
    let key = rd.take(4)?.to_vec();
    let (opacity, clip, flags) = (rd.u8()?, rd.u8()? != 0, rd.u8()?);
    rd.skip(1)?;
    let extra_len = rd.u32()? as usize;
    let extra = rd.take(extra_len)?;
    let mut ex = Rd { b: extra, at: 0 };
    let mask_len = ex.u32()? as usize;
    let mut m = Rd { b: ex.take(mask_len)?, at: 0 };
    let mask = (|| Some((psd_rect(&mut m)?, m.u8()?, m.u8()?)))();
    // the public format's: the flags' fifth bit puts the masks' parameters next (a byte saying
    // which, then each density a byte, each feather 8); a block of 36 or more then has the user's
    // own mask's flags, colour outside it and place
    let real = (|| {
        let (_, _, flags) = mask?;
        if flags & 0x10 != 0 {
            let which = m.u8()?;
            m.skip([(1, 1), (2, 8), (4, 1), (8, 8)].iter().filter(|(bit, _)| which & bit != 0).map(|b| b.1).sum())?;
        }
        if m.b.len() < m.at + 18 {
            return None;
        }
        let (flags, outside) = (m.u8()?, m.u8()?);
        Some((psd_rect(&mut m)?, outside, flags))
    })();
    let ranges = ex.u32()? as usize;
    ex.skip(ranges)?;
    let nlen = ex.u8()? as usize;
    let mut name = String::from_utf8_lossy(ex.take(nlen)?).into_owned();
    let padded = (nlen + 1).div_ceil(4) * 4;
    ex.skip(padded - nlen - 1)?;
    let mut divider = 0;
    let mut locks = 0;
    let mut adjust = None;
    let mut blend = blend_of(&key);
    while ex.at + 12 <= extra.len() {
        let sig = ex.take(4)?;
        if sig != b"8BIM" && sig != b"8B64" {
            break;
        }
        let k = ex.take(4)?.to_vec();
        let len = if kept.big && LONG_KEYS.iter().any(|l| l.as_slice() == k.as_slice()) {
            kept.len(&mut ex)?
        } else {
            ex.u32()? as usize
        };
        let data = ex.take(len)?;
        let mut d = Rd { b: data, at: 0 };
        match k.as_slice() {
            b"luni" => {
                let count = d.u32().unwrap_or(0) as usize;
                let units: Vec<u16> = (0..count.min(1024)).filter_map(|_| d.u16()).collect();
                let s = String::from_utf16_lossy(&units);
                let s = s.trim_end_matches('\0');
                if !s.is_empty() {
                    name = s.to_owned();
                }
            }
            b"lspf" => locks = d.u32().unwrap_or(0),
            k if adjust.is_none() && adjustment(k, data).is_some() => adjust = adjustment(k, data),
            b"lsct" => {
                divider = d.u32().unwrap_or(0);
                if d.take(4).is_some_and(|s| s == b"8BIM")
                    && let Some(k) = d.take(4)
                {
                    blend = blend_of(k);
                }
            }
            _ => {}
        }
    }
    Some(Record { name, rect, channels, mask, real, blend, opacity, clip, flags, divider, locks, adjust })
}

/// A PSD as a document: its layers, no paper.
pub fn read_psd(name: &str, bytes: &[u8]) -> Result<(Document, LayerId), String> {
    read_psd_within(name, bytes, &Room::any())
}

/// [`read_psd`], refused once it takes more than `room` has.
pub(crate) fn read_psd_within(name: &str, bytes: &[u8], room: &Room) -> Result<(Document, LayerId), String> {
    let no_room = || room.refused().map_or(Ok(()), |why| Err(why.to_owned()));
    let bad = |what: &str| format!("The PSD couldn't be read ({what}).");
    let mut rd = Rd { b: bytes, at: 0 };
    if rd.take(4) != Some(b"8BPS".as_slice()) {
        return Err(bad("not a PSD"));
    }
    // 1 a PSD, 2 a large-document file (PSB: some lengths longer)
    let big = match rd.u16() {
        Some(1) => false,
        Some(2) => true,
        _ => return Err(bad("its version")),
    };
    rd.skip(6).ok_or_else(|| bad("its header"))?;
    let nch = rd.u16().ok_or_else(|| bad("its header"))?;
    let h = rd.u32().ok_or_else(|| bad("its header"))?;
    let w = rd.u32().ok_or_else(|| bad("its header"))?;
    let depth = rd.u16().ok_or_else(|| bad("its header"))?;
    let mode = rd.u16().ok_or_else(|| bad("its header"))?;
    // a bitmap one bit a pixel, every other mode 8, 16 or 32 bits a channel
    if !matches!(depth, 1 | 8 | 16 | 32) || (depth == 1) != (mode == 0) {
        return Err(bad("only 1-bit bitmaps and 8, 16 and 32 bits a channel are read"));
    }
    if !matches!(mode, 0 | 1 | 2 | 3 | 4 | 7 | 8 | 9) {
        return Err(bad("only RGB, CMYK, Lab, greyscale, bitmap, duotone, indexed and multichannel are read"));
    }
    check_size(w, h)?;
    room.canvas(w, h);
    no_room()?;
    let cm = rd.u32().ok_or_else(|| bad("its colours"))? as usize;
    let table = rd.take(cm).ok_or_else(|| bad("its colours"))?;
    if mode == 2 && table.len() < 768 {
        return Err(bad("its colours"));
    }
    // the resolution among its resources
    let res_len = rd.u32().ok_or_else(|| bad("its resources"))? as usize;
    let res = rd.take(res_len).ok_or_else(|| bad("its resources"))?;
    let (mut dpi, mut clear) = (DEFAULT_DPI, None);
    let mut r = Rd { b: res, at: 0 };
    while r.at + 12 <= res.len() {
        if r.take(4) != Some(b"8BIM".as_slice()) {
            break;
        }
        let Some(id) = r.u16() else { break };
        let Some(nlen) = r.u8() else { break };
        let pad = (usize::from(nlen) + 1) % 2;
        if r.skip(usize::from(nlen) + pad).is_none() {
            break;
        }
        let Some(len) = r.u32() else { break };
        let Some(data) = r.take(len as usize) else { break };
        if len % 2 == 1 {
            r.skip(1);
        }
        if id == 1005
            && let Some(fixed) = data.get(..4).and_then(|s| s.try_into().ok()).map(u32::from_be_bytes)
        {
            dpi = ((fixed as f32 / 65536.0).round() as u32).clamp(1, 9_999);
        }
        // an indexed file's colour shown clear
        if id == 1047
            && let Some(i) = data.get(..2).and_then(|s| s.try_into().ok()).map(u16::from_be_bytes)
        {
            clear = u8::try_from(i).ok();
        }
    }
    let kept = Kept { big, depth, mode, channels: nch, table, clear };
    // the layers
    let lmi_len = kept.len(&mut rd).ok_or_else(|| bad("its layers"))?;
    // (of a file cut short in its layers, those that are there)
    let lmi = rd.take(lmi_len).unwrap_or_else(|| {
        let there = rd.b.get(rd.at..).unwrap_or_default();
        rd.at = rd.b.len();
        there
    });
    let mut lr = Rd { b: lmi, at: 0 };
    let mut list: Vec<(Record, Raster, Option<Mask>)> = Vec::new();
    let mut info = kept.len(&mut lr).and_then(|n| lr.take(n).or_else(|| lr.b.get(lr.at..))).unwrap_or_default();
    if info.is_empty() {
        // 16-bit layers are kept in a block of their own after the global mask (the public
        // format's), as are a PSB's at times
        let mask = lr.u32().unwrap_or(0) as usize;
        if lr.skip(mask).is_some() {
            while lr.at + 12 <= lmi.len() {
                let Some(sig) = lr.take(4) else { break };
                if sig != b"8BIM" && sig != b"8B64" {
                    break;
                }
                let Some(k) = lr.take(4) else { break };
                let len = if kept.big && LONG_KEYS.iter().any(|l| l.as_slice() == k) {
                    kept.len(&mut lr)
                } else {
                    lr.u32().map(|n| n as usize)
                };
                let Some(data) = len.and_then(|n| lr.take(n)) else { break };
                if k == b"Lr16".as_slice() || k == b"Lr32".as_slice() || k == b"Layr".as_slice() {
                    info = data;
                    break;
                }
            }
        }
    }
    if !info.is_empty() {
        let mut ir = Rd { b: info, at: 0 };
        let count = ir.u16().map_or(0, |c| (c as i16).unsigned_abs() as usize);
        let mut recs = Vec::new();
        for _ in 0..count.min(10_000) {
            match record(&mut ir, kept) {
                Some(r) => recs.push(r),
                None => break,
            }
        }
        for rec in recs {
            let (left, top, right, bottom) = rec.rect;
            let (lw, lh) = ((right - left).max(0) as usize, (bottom - top).max(0) as usize);
            // (its channels, the canvas they are laid on)
            room.take(0, lw as u64 * lh as u64 * 4 + u64::from(w) * u64::from(h) * 4);
            no_room()?;
            let mut planes: Vec<(i16, Option<Vec<u8>>)> = Vec::new();
            let (mut mask, mut real) = (None, None);
            for &(id, len) in &rec.channels {
                let data = ir.take(len).unwrap_or_default();
                let read = |m: Option<MaskPlace>| {
                    m.and_then(|(rect, outside, flags)| layer_mask(data, rect, outside, flags, (w, h), kept))
                };
                match id {
                    // the layer mask: its own place
                    -2 => mask = read(rec.mask),
                    // with a vector mask too, the user's own mask in its own place
                    -3 => real = read(rec.real),
                    _ => {}
                }
                planes.push((id, if id >= -1 && lw * lh > 0 { plane(data, lw, lh, id >= 0, kept) } else { None }));
            }
            let get = |want: i16| planes.iter().find(|(id, _)| *id == want).and_then(|(_, p)| p.as_ref());
            let mut pic = Raster::new(w, h);
            if planes.iter().any(|(_, p)| p.is_some()) && rec.divider == 0 {
                let mut rgba = vec![0u8; w as usize * h as usize * 4];
                let inks = [get(0), get(1), get(2), get(3)];
                let a_ = get(-1);
                for y in 0..lh {
                    for x in 0..lw {
                        let (cx, cy) = (left + x as i32, top + y as i32);
                        if cx < 0 || cy < 0 || cx >= w as i32 || cy >= h as i32 {
                            continue;
                        }
                        let k = y * lw + x;
                        let v = |p: Option<&Vec<u8>>, d: u8| p.and_then(|p| p.get(k).copied()).unwrap_or(d);
                        let at = (cy as usize * w as usize + cx as usize) * 4;
                        let [r, g, b] = kept.rgb(inks.map(|p| v(p, 0)));
                        if let Some(px) = rgba.get_mut(at..at + 4) {
                            px.copy_from_slice(&[r, g, b, v(a_, 255)]);
                        }
                    }
                }
                pic = raster_from_straight(w, h, &rgba);
            }
            let mask = match (mask, real) {
                (Some(vector), Some(user)) => Some(both_masks(&vector, user)),
                (vector, user) => user.or(vector),
            };
            room.take(pic.held_bytes() + mask.as_ref().map_or(0, |m| m.hidden.held_bytes()), 0);
            no_room()?;
            list.push((rec, pic, mask));
        }
    }
    // folders: an end marker opens a list (read bottom up), its folder record closes it
    let doc0 = Document::new(w, h, dpi);
    let mut next: LayerId = 1;
    let mut stack: Vec<Vec<Layer>> = vec![Vec::new()];
    for (rec, pic, mask) in list {
        let make = |kind: LayerKind, next: &mut LayerId| {
            let mut l = doc0.blank_layer(*next, rec.name.clone(), kind);
            *next += 1;
            l.opacity = f32::from(rec.opacity) / 255.0;
            l.blend = if kind == LayerKind::Folder || rec.blend != LayerBlend::Through {
                rec.blend
            } else {
                LayerBlend::Mode(BlendMode::Normal)
            };
            l.clip = rec.clip;
            l.visible = rec.flags & 2 == 0;
            // pixels or everything protected: the whole layer locked
            l.locked = rec.locks & (crate::files::PSD_LOCK_PIXELS | crate::files::PSD_LOCK_ALL) != 0;
            l.mask = mask.clone();
            l
        };
        match rec.divider {
            3 => stack.push(Vec::new()),
            1 | 2 => {
                let children = if stack.len() > 1 { stack.pop().unwrap_or_default() } else { Vec::new() };
                let mut f = make(LayerKind::Folder, &mut next);
                f.open = rec.divider == 1;
                f.children = children;
                if let Some(top) = stack.last_mut() {
                    top.push(f);
                }
            }
            _ if rec.adjust.is_some() => {
                // an adjustment layer: a correction layer, nothing masked
                let mut l = make(LayerKind::Correction, &mut next);
                l.correction = rec.adjust.clone();
                l.mask = l.mask.take().or_else(|| Some(Mask::clear(w, h)));
                if let Some(top) = stack.last_mut() {
                    top.push(l);
                }
            }
            _ => {
                let mut l = make(LayerKind::Raster, &mut next);
                l.lock_alpha = rec.flags & 1 != 0 || rec.locks & crate::files::PSD_LOCK_ALPHA != 0;
                l.pixels = pic;
                if let Some(top) = stack.last_mut() {
                    top.push(l);
                }
            }
        }
    }
    // unclosed folders' layers go to the top
    while stack.len() > 1 {
        let inner = stack.pop().unwrap_or_default();
        if let Some(top) = stack.last_mut() {
            top.extend(inner);
        }
    }
    let mut layers = stack.pop().unwrap_or_default();
    if layers.is_empty() {
        // no layers: the flattened picture as one
        let mut l = doc0.blank_layer(next, stem(name), LayerKind::Raster);
        l.pixels = composite(&mut rd, w, h, nch, kept).ok_or_else(|| bad("it is cut short"))?;
        layers.push(l);
    }
    let chosen = layers.last().map_or(1, |l| l.id);
    let doc = Document::from_parts(w, h, dpi, Paper::NONE, layers);
    Ok((doc, chosen))
}

/// A layer's mask from its channel's `data`: in place `rect` (left, top, right, bottom) on a canvas
/// `size`, `outside` its value elsewhere; 255 shows, 0 hides; off when its flags' second bit is set
/// (the public format's).
fn layer_mask(
    data: &[u8],
    (left, top, right, bottom): (i32, i32, i32, i32),
    outside: u8,
    flags: u8,
    (w, h): (u32, u32),
    kept: Kept,
) -> Option<Mask> {
    let (mw, mh) = ((right - left).max(0) as usize, (bottom - top).max(0) as usize);
    let shown = if mw * mh > 0 { plane(data, mw, mh, false, kept)? } else { Vec::new() };
    let mut rgba = [0, 0, 0, 255 - outside].repeat(w as usize * h as usize);
    for y in 0..mh {
        for x in 0..mw {
            let (cx, cy) = (left + x as i32, top + y as i32);
            if cx < 0 || cy < 0 || cx >= w as i32 || cy >= h as i32 {
                continue;
            }
            let at = (cy as usize * w as usize + cx as usize) * 4 + 3;
            if let (Some(a), Some(&v)) = (rgba.get_mut(at), shown.get(y * mw + x)) {
                *a = 255 - v;
            }
        }
    }
    Some(Mask { hidden: raster_from_straight(w, h, &rgba), enabled: flags & 2 == 0, linked: true })
}

/// A layer's own mask and its vector mask drawn as pixels as one mask (ours: a layer of ours has
/// one): what either hides is hidden, only the ones on counting; off when both are.
fn both_masks(vector: &Mask, user: Mask) -> Mask {
    match (vector.enabled, user.enabled) {
        (false, true) => return user,
        (true, false) => return vector.clone(),
        _ => {}
    }
    let (w, h) = (user.hidden.width(), user.hidden.height());
    let mut rgba = vec![0u8; w as usize * h as usize * 4];
    for (k, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((k % w.max(1) as usize) as u32, (k / w.max(1) as usize) as u32);
        let shown = |m: &Mask| 255 - u32::from(m.hidden.pixel(x, y)[3]);
        px[3] = (255 - (shown(vector) * shown(&user) + 127) / 255) as u8;
    }
    Mask { hidden: raster_from_straight(w, h, &rgba), enabled: user.enabled, linked: true }
}

/// The flattened picture at the end of a PSD (or PSB): its colour channels, then an alpha when
/// it has one more.
fn composite(rd: &mut Rd, w: u32, h: u32, nch: u16, kept: Kept) -> Option<Raster> {
    let (wu, hu) = (w as usize, h as usize);
    let n = wu * hu;
    let compression = rd.u16()?;
    // every channel's rows are read (their sizes come first, all together); the colours and an
    // alpha used
    let alpha = kept.colours();
    let planes = planes(rd, compression, wu, hu, usize::from(nch).clamp(1, 56), alpha, kept)?;
    let at = |c: usize, k: usize| planes.get(c).and_then(|p| p.get(k).copied());
    let mut rgba = vec![0u8; n * 4];
    for (k, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let c = [0, 1, 2, 3].map(|c| at(c, k).unwrap_or(0));
        let ([r, g, b], [first, ..]) = (kept.rgb(c), c);
        *px = [r, g, b, kept.alpha(first, at(alpha, k).unwrap_or(255))];
    }
    Some(raster_from_straight(w, h, &rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_of(w: u32, h: u32, dpi: Option<u32>, px: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            if let Some(d) = dpi {
                let dpm = (d as f32 / 0.0254).round() as u32;
                enc.set_pixel_dims(Some(png::PixelDimensions { xppu: dpm, yppu: dpm, unit: png::Unit::Meter }));
            }
            let mut wr = enc.write_header().unwrap();
            wr.write_image_data(px).unwrap();
        }
        out
    }

    #[test]
    fn a_png_opens_as_one_layer_named_after_it_at_its_resolution_with_no_paper() {
        // 3 × 2: red, clear, half-clear blue; then three whites
        let px =
            [255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 255, 128, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255];
        let bytes = png_of(3, 2, Some(150), &px);
        assert_eq!(format_of(&bytes), Some(Format::Png));
        let (doc, chosen) = read_png("C:/pics/probe.png", &bytes).unwrap();
        assert_eq!((doc.width, doc.height, doc.dpi, doc.paper.visible), (3, 2, 150, false));
        assert_eq!(doc.layers.len(), 1);
        let l = &doc.layers[0];
        assert_eq!((l.name.as_str(), l.kind, l.id, chosen), ("probe", LayerKind::Raster, 1, 1));
        assert_eq!(l.pixels.pixel(0, 0), [255, 0, 0, 255]);
        assert_eq!(l.pixels.pixel(1, 0), [0, 0, 0, 0]);
        // premultiplied
        assert_eq!(l.pixels.pixel(2, 0), [0, 0, 128, 128]);
        // no resolution: 72 dpi
        let (doc, _) = read_png("x.png", &png_of(3, 2, None, &px)).unwrap();
        assert_eq!(doc.dpi, 72);
        assert!(read_png("x.png", b"\x89PNG\r\n\x1a\nnope").is_err());
    }

    #[test]
    fn our_own_psd_comes_back_with_its_layers_modes_and_folders() {
        let mut d = Document::new(40, 30, 300);
        let base = d.layers[0].id;
        d.layer_mut(base).unwrap().pixels.set_pixel(1, 1, [200, 10, 10, 255]);
        let folder = d.add_above(Some(base), LayerKind::Folder);
        let inner = d.add_above(Some(folder), LayerKind::Raster);
        // move the new layer into the folder
        let moved = d.remove(inner).unwrap();
        d.layer_mut(folder).unwrap().children.push(moved);
        let top = d.add_above(Some(folder), LayerKind::Raster);
        {
            let l = d.layer_mut(top).unwrap();
            l.name = "Top".into();
            l.opacity = 0.6;
            l.blend = LayerBlend::Mode(BlendMode::Multiply);
            l.visible = false;
            l.pixels.set_pixel(5, 6, [0, 0, 100, 100]);
        }
        let bytes = crate::files::psd_bytes(&d);
        assert_eq!(format_of(&bytes), Some(Format::Psd));
        let (back, chosen) = read_psd("ours.psd", &bytes).unwrap();
        assert_eq!((back.width, back.height, back.dpi, back.paper.visible), (40, 30, 300, false));
        // the paper came as a layer of its own at the bottom
        let names: Vec<&str> = back.layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, vec!["Paper", "Layer 1", "Folder 1", "Top"]);
        let f = &back.layers[2];
        assert!(f.is_folder() && f.children.len() == 1);
        let t = &back.layers[3];
        assert_eq!(chosen, t.id);
        assert!((t.opacity - 0.6).abs() < 0.01 && !t.visible);
        assert_eq!(t.blend, LayerBlend::Mode(BlendMode::Multiply));
        assert_eq!(t.pixels.pixel(5, 6), [0, 0, 100, 100]);
        assert_eq!(back.layers[1].pixels.pixel(1, 1), [200, 10, 10, 255]);
        assert!(!t.locked && !t.lock_alpha && !f.locked);
        assert!(read_psd("x", b"8BPS\x00\x02").is_err());
        assert!(read_psd("x", b"nope").is_err());
    }

    /// A 2 x 2 grey PSD whose one layer (no pixels) carries the block `key` with `data`.
    fn adjustment_psd(key: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut rec = Vec::new();
        for v in [0u32, 0, 2, 2] {
            rec.extend_from_slice(&v.to_be_bytes());
        }
        rec.extend_from_slice(&0u16.to_be_bytes());
        rec.extend_from_slice(b"8BIMnorm");
        rec.extend_from_slice(&[255, 0, 8, 0]);
        let mut extra = Vec::new();
        extra.extend_from_slice(&[0; 8]);
        extra.extend_from_slice(&[3, b'A', b'd', b'j']);
        extra.extend_from_slice(b"8BIM");
        extra.extend_from_slice(key);
        let pad = (4 - data.len() % 4) % 4;
        extra.extend_from_slice(&((data.len() + pad) as u32).to_be_bytes());
        extra.extend_from_slice(data);
        extra.extend(std::iter::repeat_n(0, pad));
        rec.extend_from_slice(&(extra.len() as u32).to_be_bytes());
        rec.extend_from_slice(&extra);
        let mut info = 1u16.to_be_bytes().to_vec();
        info.extend_from_slice(&rec);
        let mut lmi = (info.len() as u32).to_be_bytes().to_vec();
        lmi.extend_from_slice(&info);
        lmi.extend_from_slice(&0u32.to_be_bytes());
        let mut out = b"8BPS".to_vec();
        out.extend_from_slice(&[0, 1, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 2, 0, 0, 0, 2, 0, 8, 0, 3]);
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&(lmi.len() as u32).to_be_bytes());
        out.extend_from_slice(&lmi);
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&[128; 12]);
        out
    }

    #[test]
    fn adjustment_layers_open_as_correction_layers() {
        let opened = |key: &[u8; 4], data: &[u8]| {
            let (doc, _) = read_psd("adj.psd", &adjustment_psd(key, data)).unwrap();
            let l = doc.layers.iter().find(|l| l.name == "Adj").unwrap().clone();
            assert_eq!(l.kind, LayerKind::Correction);
            l.correction.unwrap()
        };
        assert_eq!(opened(b"nvrt", &[]), Correction::Reverse);
        assert_eq!(opened(b"post", &[0, 4, 0, 0]), Correction::Posterize { levels: 4 });
        assert_eq!(opened(b"thrs", &[0, 100, 0, 0]), Correction::Binarize { threshold: 100, keep_alpha: true });
        // colour balance: shadows red +20, highlights blue -30, luminosity kept
        let mut cb = Vec::new();
        for v in [20i16, 0, 0, 0, 0, 0, 0, 0, -30] {
            cb.extend_from_slice(&v.to_be_bytes());
        }
        cb.push(1);
        assert_eq!(
            opened(b"blnc", &cb),
            Correction::ColourBalance { levels: [[20.0, 0.0, 0.0], [0.0; 3], [0.0, 0.0, -30.0]], keep: true }
        );
        // hue/saturation: the master's numbers
        let mut hs = vec![0, 2, 0, 0, 0, 0, 0, 25, 0, 0];
        for v in [-40i16, 30, -10] {
            hs.extend_from_slice(&v.to_be_bytes());
        }
        hs.extend_from_slice(&[0; 48]);
        assert_eq!(opened(b"hue2", &hs), Correction::HueSaturation { hue: -40.0, saturation: 30.0, luminosity: -10.0 });
        // levels: the master 10..240 out 5..250 at gamma 2 (brighter: the middle wedge at a
        // quarter), the channels as they were
        let mut lv = vec![0, 2];
        for v in [10u16, 240, 5, 250, 200] {
            lv.extend_from_slice(&v.to_be_bytes());
        }
        for _ in 0..28 {
            for v in [0u16, 255, 0, 255, 100] {
                lv.extend_from_slice(&v.to_be_bytes());
            }
        }
        let Correction::Levels([all, red, ..]) = opened(b"levl", &lv) else { panic!("not levels") };
        assert_eq!((all.shadow, all.highlight, all.out_low, all.out_high), (10.0, 240.0, 5.0, 250.0));
        assert!((all.middle - 0.25).abs() < 1e-6 && (all.gamma() - 0.5).abs() < 1e-3);
        assert!(red.is_identity());
        // gradient map: version 3, mixed linearly, reversed, named "Gm", red at 0 then RGB blue at
        // a quarter and HSB green (hue a third of a turn) at the end, two opacity stops
        let mut gm = vec![0, 3, 1, 0];
        gm.extend_from_slice(b"Lnr ");
        gm.extend_from_slice(&[0, 0, 0, 2, 0, b'G', 0, b'm', 0, 3]);
        for (place, space, c) in
            [(0u32, 0u16, [65535u16, 0, 0]), (1024, 0, [0, 0, 65535]), (4096, 1, [21845, 65535, 65535])]
        {
            gm.extend_from_slice(&place.to_be_bytes());
            gm.extend_from_slice(&50u32.to_be_bytes());
            gm.extend_from_slice(&space.to_be_bytes());
            for v in [c[0], c[1], c[2], 0, 0] {
                gm.extend_from_slice(&v.to_be_bytes());
            }
        }
        gm.extend_from_slice(&[0, 2, 0, 0, 0, 0, 0, 0, 0, 50, 0, 255, 0, 0, 16, 0, 0, 0, 0, 50, 0, 255]);
        gm.extend_from_slice(&[0; 40]);
        let Correction::GradientMap(m) = opened(b"grdm", &gm) else { panic!("not a gradient map") };
        assert_eq!(m.stops, vec![(0.0, [0, 255, 0]), (0.75, [0, 0, 255]), (1.0, [255, 0, 0])]);
        assert_eq!(m.mix, 3);
        // HSB without saturation is grey, and other spaces read as grey from their first number
        assert_eq!(psd_colour(1, [0, 0, 32896]), [128; 3]);
        assert_eq!(psd_colour(8, [65535, 0, 0]), [255; 3]);
        // an ordinary layer stays a raster layer
        let (doc, _) = read_psd("plain.psd", &adjustment_psd(b"luni", &[0, 0, 0, 0])).unwrap();
        assert!(doc.layers.iter().all(|l| l.kind != LayerKind::Correction));
    }

    #[test]
    fn correction_layers_go_out_as_adjustment_layers_and_come_back() {
        let mut levels = [Levels::default(); 4];
        levels[0] = Levels { shadow: 10.0, middle: 0.25, highlight: 240.0, out_low: 5.0, out_high: 250.0 };
        levels[2] = Levels { middle: 0.7, ..Levels::default() };
        let corrections = [
            Correction::Reverse,
            Correction::Posterize { levels: 6 },
            Correction::Binarize { threshold: 90, keep_alpha: true },
            Correction::BrightnessContrast { brightness: 30.0, contrast: -20.0 },
            Correction::ColourBalance { levels: [[10.0, -5.0, 0.0], [0.0; 3], [0.0, 0.0, 40.0]], keep: false },
            Correction::HueSaturation { hue: 90.0, saturation: -50.0, luminosity: 15.0 },
            Correction::Levels(levels),
            Correction::ToneCurve([
                Curve { points: vec![(0.0, 0.0), (64.0, 128.0), (255.0, 255.0)] },
                Curve::default(),
                Curve { points: vec![(0.0, 20.0), (255.0, 200.0)] },
                Curve::default(),
            ]),
            Correction::GradientMap(GradientMap::new(vec![(0.0, [10, 20, 30]), (0.4, [200, 0, 90]), (1.0, [255; 3])])),
            Correction::GradientMap(GradientMap {
                mix: 3,
                ..GradientMap::new(vec![(0.25, [0, 0, 0]), (1.0, [9, 99, 199])])
            }),
            Correction::GradientMap(GradientMap { mix: 0, ..GradientMap::default() }),
        ];
        let mut d = Document::new(16, 16, 72);
        let mut above = Some(d.layers[0].id);
        for c in &corrections {
            above = Some(d.add_correction(above, c.clone()));
        }
        let (back, _) = read_psd("out.psd", &crate::files::psd_bytes(&d)).unwrap();
        let got: Vec<Correction> = back.layers.iter().filter_map(|l| l.correction.clone()).collect();
        assert_eq!(got.len(), corrections.len());
        for (g, want) in got.iter().zip(&corrections) {
            match (g, want) {
                (Correction::Levels(a), Correction::Levels(b)) => {
                    for (x, y) in a.iter().zip(b) {
                        assert_eq!(
                            (x.shadow, x.highlight, x.out_low, x.out_high),
                            (y.shadow, y.highlight, y.out_low, y.out_high)
                        );
                        // the gamma kept to hundredths as the format holds it
                        assert!((1.0 / x.gamma() - 1.0 / y.gamma()).abs() < 0.006, "{} {}", x.gamma(), y.gamma());
                    }
                }
                // places in 4096ths; our own perceptual mix comes back as the format's
                (Correction::GradientMap(a), Correction::GradientMap(b)) => {
                    assert_eq!(a.stops.len(), b.stops.len());
                    for (x, y) in a.stops.iter().zip(&b.stops) {
                        assert!((x.0 - y.0).abs() <= 0.5 / 4096.0 && x.1 == y.1, "{x:?} {y:?}");
                    }
                    assert_eq!(a.mix, if b.mix == 1 { 2 } else { b.mix });
                    assert_eq!(a.correction, b.correction);
                }
                _ => assert_eq!(g, want),
            }
        }
    }

    #[test]
    fn locked_layers_and_folders_come_back_locked() {
        let mut d = Document::new(20, 20, 72);
        let base = d.layers[0].id;
        d.layer_mut(base).unwrap().pixels.set_pixel(1, 1, [200, 10, 10, 255]);
        d.layer_mut(base).unwrap().lock_alpha = true;
        let folder = d.add_above(Some(base), LayerKind::Folder);
        d.layer_mut(folder).unwrap().locked = true;
        let top = d.add_above(Some(folder), LayerKind::Raster);
        d.layer_mut(top).unwrap().locked = true;
        d.layer_mut(top).unwrap().pixels.set_pixel(2, 2, [0, 0, 100, 255]);
        let bytes = crate::files::psd_bytes(&d);
        // each protected layer carries a protection block
        assert_eq!(bytes.windows(8).filter(|w| *w == b"8BIMlspf").count(), 3);
        let (back, _) = read_psd("locks.psd", &bytes).unwrap();
        let named = |n: &str| back.layers.iter().find(|l| l.name == n).unwrap();
        let (b, f, t) = (named("Layer 1"), &back.layers[2], &back.layers[3]);
        assert!(b.lock_alpha && !b.locked);
        assert!(f.is_folder() && f.locked);
        assert!(t.locked && !t.lock_alpha);
    }

    #[test]
    fn packbits_runs_unpack() {
        // 3 literal bytes, then 4 of 9
        assert_eq!(unpack(&[2, 1, 2, 3, 0xFD, 9], 7), vec![1, 2, 3, 9, 9, 9, 9]);
        // short input pads with clear
        assert_eq!(unpack(&[0, 5], 3), vec![5, 0, 0]);
        assert_eq!(format_of(b"CRAFTPNTxxxx"), Some(Format::Project));
        assert_eq!(format_of(b"GIF89a.."), None);
        assert_eq!(stem("dir/My Picture.png"), "My Picture");
    }
}
