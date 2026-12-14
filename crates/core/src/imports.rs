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
fn raster_from_straight(w: u32, h: u32, rgba: &[u8]) -> Raster {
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

// ---- PNG ----

/// A PNG as a document: one raster layer named after the file `name`, no paper.
pub fn read_png(name: &str, bytes: &[u8]) -> Result<(Document, LayerId), String> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = d.read_info().map_err(|e| format!("The PNG couldn't be read ({e})."))?;
    let (w, h) = (reader.info().width, reader.info().height);
    check_size(w, h)?;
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
    let mut d = jpeg_decoder::Decoder::new(std::io::Cursor::new(bytes));
    let px = d.decode().map_err(|e| format!("The JPEG couldn't be read ({e})."))?;
    let info = d.info().ok_or("The JPEG couldn't be read.")?;
    let (w, h) = (u32::from(info.width), u32::from(info.height));
    check_size(w, h)?;
    let n = w as usize * h as usize;
    let mut rgba = vec![0u8; n * 4];
    let get = |k: usize| px.get(k).copied().unwrap_or(0);
    for (i, out) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *out = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => [get(i * 3), get(i * 3 + 1), get(i * 3 + 2), 255],
            jpeg_decoder::PixelFormat::L8 => [get(i), get(i), get(i), 255],
            jpeg_decoder::PixelFormat::L16 => [get(i * 2), get(i * 2), get(i * 2), 255],
            jpeg_decoder::PixelFormat::CMYK32 => {
                // stored inverted by the decoder's convention: plain ink amounts
                let (c, m, y, k) = (get(i * 4), get(i * 4 + 1), get(i * 4 + 2), get(i * 4 + 3));
                let f = |v: u8| ((u16::from(v) * u16::from(k)) / 255) as u8;
                [f(c), f(m), f(y), 255]
            }
        };
    }
    let dpi = jfif_dpi(bytes).unwrap_or(DEFAULT_DPI);
    let mut layer = Document::new(w, h, dpi).blank_layer(1, stem(name), LayerKind::Raster);
    layer.pixels = raster_from_straight(w, h, &rgba);
    Ok((Document::from_parts(w, h, dpi, Paper::NONE, vec![layer]), 1))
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

/// A picture's straight RGBA pixels and size from any of the kinds a watermark takes: PNG, JPEG,
/// BMP, Targa, TIFF or WebP.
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

/// A BMP's pixels: uncompressed 24 or 32 bits (rows bottom up, or top down when its height is
/// negative), or 8 bits through its colour table.
fn bmp_rgba(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let u16_at = |i: usize| Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]));
    let u32_at = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let data = u32_at(10)? as usize;
    let head = u32_at(14)? as usize;
    let w = u32_at(18)? as i32;
    let h = u32_at(22)? as i32;
    let bits = u16_at(28)?;
    let compression = u32_at(30)?;
    if w <= 0 || h == 0 || !(compression == 0 || (compression == 3 && bits == 32)) {
        return None;
    }
    let (w, top_down) = (w as u32, h < 0);
    let h = h.unsigned_abs();
    let row = (w as usize * usize::from(bits)).div_ceil(32) * 4;
    let colours = u32_at(46).unwrap_or(0) as usize;
    let table = 14 + head;
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h as usize {
        let src = if top_down { y } else { h as usize - 1 - y };
        let line = b.get(data + src * row..data + src * row + row)?;
        match bits {
            24 => {
                for [b0, g, r] in line.as_chunks::<3>().0.iter().take(w as usize) {
                    out.extend_from_slice(&[*r, *g, *b0, 255]);
                }
            }
            // the fourth byte is alpha when any pixel has one (ours: always read as alpha)
            32 => {
                for [b0, g, r, a] in line.as_chunks::<4>().0.iter().take(w as usize) {
                    out.extend_from_slice(&[*r, *g, *b0, *a]);
                }
            }
            8 => {
                for i in line.iter().take(w as usize).map(|v| usize::from(*v)) {
                    if colours != 0 && i >= colours {
                        return None;
                    }
                    let &[b0, g, r] = b.get(table + i * 4..table + i * 4 + 3)? else { return None };
                    out.extend_from_slice(&[r, g, b0, 255]);
                }
            }
            _ => return None,
        }
    }
    // a 32-bit file with no alpha at all is opaque
    if bits == 32 && out.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        out.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
    }
    Some((w, h, out))
}

/// A Targa's pixels: true colour (24 or 32 bits), uncompressed or run-length, either way up.
fn tga_rgba(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let id = usize::from(*b.first()?);
    let (map, kind) = (*b.get(1)?, *b.get(2)?);
    let w = u32::from(u16::from_le_bytes([*b.get(12)?, *b.get(13)?]));
    let h = u32::from(u16::from_le_bytes([*b.get(14)?, *b.get(15)?]));
    let (bits, desc) = (*b.get(16)?, *b.get(17)?);
    if map != 0 || !(kind == 2 || kind == 10) || !(bits == 24 || bits == 32) {
        return None;
    }
    let n = usize::from(bits / 8);
    let mut at = 18 + id;
    let count = w as usize * h as usize;
    let mut px: Vec<[u8; 4]> = Vec::with_capacity(count);
    let read = |at: usize| -> Option<[u8; 4]> {
        match *b.get(at..at + n)? {
            [b0, g, r] => Some([r, g, b0, 255]),
            [b0, g, r, a] => Some([r, g, b0, a]),
            _ => None,
        }
    };
    while px.len() < count {
        if kind == 2 {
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
    let top_down = desc & 0x20 != 0;
    let mut out = Vec::with_capacity(count * 4);
    for y in 0..h as usize {
        let src = if top_down { y } else { h as usize - 1 - y };
        for p in px.get(src * w as usize..(src + 1) * w as usize)? {
            out.extend_from_slice(p);
        }
    }
    Some((w, h, out))
}

/// A TIFF's pixels: 8-bit grey, RGB or RGBA (alpha straight or premultiplied), in strips,
/// uncompressed or PackBits, the first picture in the file.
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
    let (mut w, mut h, mut compression, mut photometric, mut samples) = (0, 0, 1, 2, 1);
    let (mut offsets, mut counts, mut extra, mut bits) = (Vec::new(), Vec::new(), 0, vec![8]);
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
            273 => offsets = values(kind, count, at + 8)?,
            277 => samples = first()?,
            279 => counts = values(kind, count, at + 8)?,
            338 => extra = first()?,
            _ => {}
        }
    }
    let n = samples as usize;
    if w == 0 || h == 0 || bits.iter().any(|b| *b != 8) || !(compression == 1 || compression == 32773) {
        return None;
    }
    if !matches!((photometric, n), (0 | 1, 1 | 2) | (2, 3 | 4)) || offsets.len() != counts.len() {
        return None;
    }
    let mut raw = Vec::with_capacity(w as usize * h as usize * n);
    for (o, c) in offsets.iter().zip(&counts) {
        let strip = b.get(*o as usize..(*o as usize).checked_add(*c as usize)?)?;
        if compression == 1 {
            raw.extend_from_slice(strip);
        } else {
            let mut i = 0;
            while i < strip.len() {
                let k = *strip.get(i)? as i8;
                i += 1;
                if k >= 0 {
                    let len = k as usize + 1;
                    raw.extend_from_slice(strip.get(i..i + len)?);
                    i += len;
                } else if k != -128 {
                    raw.extend(std::iter::repeat_n(*strip.get(i)?, (1 - k as isize) as usize));
                    i += 1;
                }
            }
        }
    }
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    for p in raw.chunks_exact(n).take(w as usize * h as usize) {
        let grey = |v: u8| if photometric == 0 { 255 - v } else { v };
        let (rgb, a) = match *p {
            [v] => ([grey(v); 3], 255),
            [v, a] => ([grey(v); 3], a),
            [r, g, bl] => ([r, g, bl], 255),
            [r, g, bl, a] => ([r, g, bl], a),
            _ => return None,
        };
        // premultiplied alpha (extra sample 1) made straight
        let un = |v: u8| {
            if extra == 1 && a > 0 {
                ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
            } else {
                v
            }
        };
        out.extend_from_slice(&[un(rgb[0]), un(rgb[1]), un(rgb[2]), a]);
    }
    (out.len() == w as usize * h as usize * 4).then_some((w, h, out))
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

/// A picture's straight RGBA pixels and size (a PNG or a JPEG), to use as it is (a Color Match
/// source).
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

/// One channel's plane (`w` × `h`) from its data (its compression first).
fn plane(data: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    let mut rd = Rd { b: data, at: 0 };
    let n = w * h;
    match rd.u16()? {
        0 => {
            let mut p = rd.take(n).map_or_else(|| data.get(2..).unwrap_or_default().to_vec(), <[u8]>::to_vec);
            p.resize(n, 0);
            Some(p)
        }
        1 => {
            let mut sizes = Vec::with_capacity(h);
            for _ in 0..h {
                sizes.push(rd.u16()? as usize);
            }
            let mut p = Vec::with_capacity(n);
            for s in sizes {
                let row = rd.take(s).unwrap_or_default();
                p.extend(unpack(row, w));
            }
            p.resize(n, 0);
            Some(p)
        }
        // zip-compressed channels: not read (left clear)
        _ => None,
    }
}

/// A layer read from a PSD before its folders are made.
struct Record {
    name: String,
    rect: (i32, i32, i32, i32),
    channels: Vec<(i16, usize)>,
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

fn record(rd: &mut Rd) -> Option<Record> {
    let (top, left, bottom, right) = (rd.i32()?, rd.i32()?, rd.i32()?, rd.i32()?);
    let n = rd.u16()?;
    let mut channels = Vec::new();
    for _ in 0..n.min(56) {
        let id = rd.u16()? as i16;
        let len = rd.u32()? as usize;
        channels.push((id, len));
    }
    rd.skip(4)?;
    let key = rd.take(4)?.to_vec();
    let (opacity, clip, flags) = (rd.u8()?, rd.u8()? != 0, rd.u8()?);
    rd.skip(1)?;
    let extra_len = rd.u32()? as usize;
    let extra = rd.take(extra_len)?;
    let mut ex = Rd { b: extra, at: 0 };
    let mask = ex.u32()? as usize;
    ex.skip(mask)?;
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
        let len = ex.u32()? as usize;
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
    Some(Record {
        name,
        rect: (left, top, right, bottom),
        channels,
        blend,
        opacity,
        clip,
        flags,
        divider,
        locks,
        adjust,
    })
}

/// A PSD as a document: its layers, no paper.
pub fn read_psd(name: &str, bytes: &[u8]) -> Result<(Document, LayerId), String> {
    let bad = |what: &str| format!("The PSD couldn't be read ({what}).");
    let mut rd = Rd { b: bytes, at: 0 };
    if rd.take(4) != Some(b"8BPS".as_slice()) {
        return Err(bad("not a PSD"));
    }
    if rd.u16() != Some(1) {
        return Err(bad("a large-document file"));
    }
    rd.skip(6).ok_or_else(|| bad("its header"))?;
    let nch = rd.u16().ok_or_else(|| bad("its header"))?;
    let h = rd.u32().ok_or_else(|| bad("its header"))?;
    let w = rd.u32().ok_or_else(|| bad("its header"))?;
    let depth = rd.u16().ok_or_else(|| bad("its header"))?;
    let mode = rd.u16().ok_or_else(|| bad("its header"))?;
    if depth != 8 {
        return Err(bad("only 8 bits a channel are read"));
    }
    if mode != 3 && mode != 1 {
        return Err(bad("only RGB and greyscale are read"));
    }
    check_size(w, h)?;
    let grey = mode == 1;
    let cm = rd.u32().ok_or_else(|| bad("its colours"))? as usize;
    rd.skip(cm).ok_or_else(|| bad("its colours"))?;
    // the resolution among its resources
    let res_len = rd.u32().ok_or_else(|| bad("its resources"))? as usize;
    let res = rd.take(res_len).ok_or_else(|| bad("its resources"))?;
    let mut dpi = DEFAULT_DPI;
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
    }
    // the layers
    let lmi_len = rd.u32().ok_or_else(|| bad("its layers"))? as usize;
    let lmi = rd.take(lmi_len).unwrap_or_default();
    let mut lr = Rd { b: lmi, at: 0 };
    let mut list: Vec<(Record, Raster)> = Vec::new();
    if let Some(info_len) = lr.u32().filter(|n| *n > 0) {
        let info = lr.take(info_len as usize).unwrap_or_default();
        let mut ir = Rd { b: info, at: 0 };
        let count = ir.u16().map_or(0, |c| (c as i16).unsigned_abs() as usize);
        let mut recs = Vec::new();
        for _ in 0..count.min(10_000) {
            match record(&mut ir) {
                Some(r) => recs.push(r),
                None => break,
            }
        }
        for rec in recs {
            let (left, top, right, bottom) = rec.rect;
            let (lw, lh) = ((right - left).max(0) as usize, (bottom - top).max(0) as usize);
            let mut planes: Vec<(i16, Option<Vec<u8>>)> = Vec::new();
            for &(id, len) in &rec.channels {
                let data = ir.take(len).unwrap_or_default();
                // the layer mask's channel has its own size: not read
                planes.push((id, if id >= -1 && lw * lh > 0 { plane(data, lw, lh) } else { None }));
            }
            let get = |want: i16| planes.iter().find(|(id, _)| *id == want).and_then(|(_, p)| p.as_ref());
            let mut pic = Raster::new(w, h);
            if lw * lh > 0 && rec.divider == 0 {
                let mut rgba = vec![0u8; w as usize * h as usize * 4];
                let (r_, g_, b_) = if grey { (get(0), get(0), get(0)) } else { (get(0), get(1), get(2)) };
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
                        if let Some(px) = rgba.get_mut(at..at + 4) {
                            px.copy_from_slice(&[v(r_, 0), v(g_, 0), v(b_, 0), v(a_, 255)]);
                        }
                    }
                }
                pic = raster_from_straight(w, h, &rgba);
            }
            list.push((rec, pic));
        }
    }
    // folders: an end marker opens a list (read bottom up), its folder record closes it
    let doc0 = Document::new(w, h, dpi);
    let mut next: LayerId = 1;
    let mut stack: Vec<Vec<Layer>> = vec![Vec::new()];
    for (rec, pic) in list {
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
                l.mask = Some(Mask::clear(w, h));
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
        l.pixels = composite(&mut rd, w, h, nch, grey).unwrap_or_else(|| Raster::new(w, h));
        layers.push(l);
    }
    let chosen = layers.last().map_or(1, |l| l.id);
    let doc = Document::from_parts(w, h, dpi, Paper::NONE, layers);
    Ok((doc, chosen))
}

/// The flattened picture at the end of a PSD.
fn composite(rd: &mut Rd, w: u32, h: u32, nch: u16, grey: bool) -> Option<Raster> {
    let (wu, hu) = (w as usize, h as usize);
    let n = wu * hu;
    let compression = rd.u16()?;
    let channels = usize::from(nch).min(5);
    let planes: Vec<Vec<u8>> = match compression {
        0 => (0..channels).map(|_| rd.take(n).map(<[u8]>::to_vec).unwrap_or_else(|| vec![0; n])).collect(),
        1 => {
            let mut sizes = Vec::with_capacity(channels * hu);
            for _ in 0..channels * hu {
                sizes.push(rd.u16()? as usize);
            }
            let mut planes = Vec::new();
            for c in 0..channels {
                let mut p = Vec::with_capacity(n);
                for row in 0..hu {
                    let s = sizes.get(c * hu + row).copied().unwrap_or(0);
                    p.extend(unpack(rd.take(s).unwrap_or_default(), wu));
                }
                planes.push(p);
            }
            planes
        }
        _ => return None,
    };
    let at = |c: usize, k: usize| planes.get(c).and_then(|p| p.get(k).copied());
    let mut rgba = vec![0u8; n * 4];
    for (k, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *px = if grey {
            let g = at(0, k).unwrap_or(0);
            [g, g, g, at(1, k).unwrap_or(255)]
        } else {
            [at(0, k).unwrap_or(0), at(1, k).unwrap_or(0), at(2, k).unwrap_or(0), at(3, k).unwrap_or(255)]
        };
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
