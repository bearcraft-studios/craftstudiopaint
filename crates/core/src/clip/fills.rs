//! A `.clip` fill or gradient layer: its settings blob (big-endian: u32 length, u32 2, then
//! sections each a name's length, the UTF-16 name and its words), its picture never stored (a
//! fill's unstored blocks its colour). Read from files the app saved:
//! - the stops' section: its length (24 + 28 a stop), its header's size (24; 16 in older files),
//!   28, the stop count, 16, then (not in older files) 1 and 3, then each stop (red, green, blue and
//!   opacity, each its byte four times; where its colour comes from: 0 its own, 1 the main drawing
//!   colour, 2 the sub; where it stands in 32768ths; a 0 word);
//! - the line's section: three words (0, 0, 1), then doubles 100, 100, 0, the line's start and end
//!   (layer pixels);
//! - the last section: u32 20, u32 1 for a fill (0 a gradient), the fill's colour's three words,
//!   a word 1.
//!
//! Ours writes a fill's blob as the app's with the colour set, a gradient's from its stops and
//! line (GUESS: its shape, its edge, its mixing and the line section's first five numbers as the
//! app writes a straight gradient's at first).

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::fills::{Gradient, GradientStop};
use craftstudiopaint_engine::geom::Vec2;

/// A fill layer's blob as the app wrote one (its colour (51, 102, 204), opaque).
const SAVED: &str = concat!(
    "0000012c000000020000000d0047007200610064006100740069006f006e004400610074006100000050000000180000",
    "001c000000020000001000000001000000033333333366666666ccccccccffffffff000000010000000000000000ffff",
    "ffffffffffffffffffffffffffff000000020000800000000000000000100047007200610064006100740069006f006e",
    "00530065007400740069006e006700000000000000000000000140590000000000004059000000000000000000000000",
    "00004089000000000000000000000000000040890000000000004092c000000000000000001700470072006100640061",
    "00740069006f006e00530065007400740069006e00670041006400640030003000300031000000140000000133333333",
    "66666666cccccccc00000001",
);

/// A gradient layer's blob as the app wrote one (six stops from grey to cream, its line from
/// (301.6, 98.1) to (602.8, 998.9)).
#[cfg(test)]
const SAVED_GRADIENT: &str = concat!(
    "0000019c000000020000000d0047007200610064006100740069006f006e0044006100740061000000c0000000180000",
    "001c00000006000000100000000100000003737373737373737373737373ffffffff0000000000000000000000005656",
    "56563f3f3f3f3c3c3c3cffffffff0000000000000c8d000000004f4f4f4f2525252525252525ffffffff000000000000",
    "191900000000d1d1d1d17a7a7a7a6b6b6b6bffffffff000000000000404000000000fcfcfcfcdcdcdcdcb9b9b9b9ffff",
    "ffff00000000000070f100000000fffffffffcfcfcfcebebebebffffffff000000000000800000000000000000100047",
    "007200610064006100740069006f006e00530065007400740069006e0067000000000000000000000001405900000000",
    "0000405900000000000000000000000000004072da3abf30d7e540588789e0335bf84082d657f96a39ac408f3741bf46",
    "7c4d000000170047007200610064006100740069006f006e00530065007400740069006e006700410064006400300030",
    "00300031000000140000000000000000000000000000000000000001",
);

/// The saved blob's colour words: each channel's byte four times.
const SAVED_COLOUR: [u32; 3] = [0x3333_3333, 0x6666_6666, 0xCCCC_CCCC];

fn hex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| s.get(2 * i..2 * i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect()
}

/// A colour channel's word (its byte four times).
pub(super) fn word(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u32 * 0x0101_0101
}

/// The blob of a fill layer of `colour`: the saved one, its colour words replaced.
pub(super) fn blob(colour: Rgba) -> Vec<u8> {
    let mut out = hex(SAVED);
    let old: Vec<u8> = SAVED_COLOUR.iter().flat_map(|w| w.to_be_bytes()).collect();
    let new: Vec<u8> = [colour.r, colour.g, colour.b].iter().flat_map(|v| word(*v).to_be_bytes()).collect();
    let mut at = 0;
    while let Some(k) = out.get(at..).and_then(|rest| rest.windows(old.len()).position(|w| w == old.as_slice())) {
        let start = at + k;
        if let Some(slot) = out.get_mut(start..start + new.len()) {
            slot.copy_from_slice(&new);
        }
        at = start + new.len();
    }
    out
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn be_f64(b: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

fn utf16(out: &mut Vec<u8>, name: &str) {
    let units: Vec<u16> = name.encode_utf16().collect();
    out.extend_from_slice(&(units.len() as u32).to_be_bytes());
    for u in units {
        out.extend_from_slice(&u.to_be_bytes());
    }
}

/// Where section `name`'s words start in `b`.
fn section(b: &[u8], name: &str) -> Option<usize> {
    let mut named = (name.encode_utf16().count() as u32).to_be_bytes().to_vec();
    named.extend(name.encode_utf16().flat_map(u16::to_be_bytes));
    Some(b.windows(named.len()).position(|w| w == named.as_slice())? + named.len())
}

/// The gradient of a gradient layer's blob, its line moved by `offset` (none for a fill's, or a
/// blob not laid out so).
pub(super) fn gradient(b: &[u8], offset: Vec2) -> Option<Gradient> {
    let last = section(b, "GradationSettingAdd0001")?;
    if be32(b, last + 4)? != 0 {
        return None;
    }
    let (first, size, count) = stops_at(b)?;
    let channel = |w: u32| f32::from((w >> 24) as u8) / 255.0;
    let mut stops = Vec::with_capacity(count);
    for k in 0..count {
        let w = |i: usize| be32(b, first + k * size + 4 * i);
        let colour = Rgba::new(channel(w(0)?), channel(w(1)?), channel(w(2)?), channel(w(3)?));
        let place = (w(5)? as f32 / 32768.0).clamp(0.0, 1.0);
        stops.push(GradientStop::new(place, colour));
    }
    let line = section(b, "GradationSetting")?;
    let d = |i: usize| be_f64(b, line + 12 + 8 * i).filter(|v| v.is_finite()).map(|v| v as f32);
    let (x0, y0, x1, y1) = (d(3)? + offset.x, d(4)? + offset.y, d(5)? + offset.x, d(6)? + offset.y);
    let mut g = Gradient::new_layer(Rgba::BLACK, Rgba::WHITE, 2, 2);
    g.stops = stops;
    g.start = (x0, y0);
    g.end = (x1, y1);
    Some(g)
}

/// Where a blob's stops stand: the first one's place, a stop's size and how many. Their section:
/// its length, its header's size (24; 16 in older files: read), a stop's size, the count, then the
/// rest of the header.
fn stops_at(b: &[u8]) -> Option<(usize, usize, usize)> {
    let data = section(b, "GradationData")?;
    let (header, size, count) =
        (be32(b, data + 4)? as usize, be32(b, data + 8)? as usize, be32(b, data + 12)? as usize);
    ((16..=64).contains(&header) && (28..=256).contains(&size) && (1..=256).contains(&count)).then_some((
        data + 4 + header,
        size,
        count,
    ))
}

/// A fill layer's blob as `old` (one the file read held) with its colour set to `colour`: the last
/// section's colour words, and those of a stop that held the old colour; the rest as it was. None
/// when `old` isn't laid out as the app lays one out.
pub(super) fn patched(old: &[u8], colour: Rgba) -> Option<Vec<u8>> {
    let last = section(old, "GradationSettingAdd0001")? + 8;
    let was = old.get(last..last + 12)?;
    let new: Vec<u8> = [colour.r, colour.g, colour.b].iter().flat_map(|v| word(*v).to_be_bytes()).collect();
    let mut places = vec![last];
    if let Some((first, size, count)) = stops_at(old) {
        places.extend((0..count).map(|k| first + k * size).filter(|at| old.get(*at..at + 12) == Some(was)));
    }
    let mut out = old.to_vec();
    for at in places {
        out.get_mut(at..at + 12)?.copy_from_slice(&new);
    }
    Some(out)
}

/// Whether blob `b` holds something this app's gradients don't: anything but its stops' colours
/// and places and its line set otherwise than the app sets a straight gradient's at first (its
/// shape, its edge, how it mixes, a stop taking the drawing colour).
pub(super) fn unread(b: &[u8]) -> bool {
    let plain = || -> Option<bool> {
        let data = section(b, "GradationData")?;
        let (first, size, count) = stops_at(b)?;
        let header = (be32(b, data + 16)? == 16)
            && (first < data + 28 || (be32(b, data + 20)? == 1 && be32(b, data + 24)? == 3));
        let mut stops = size == 28;
        for k in 0..count {
            // where its colour comes from (0: its own) and the stop's last word (0)
            stops &= be32(b, first + k * size + 16)? == 0 && be32(b, first + k * size + 24)? == 0;
        }
        let line = section(b, "GradationSetting")?;
        let words = be32(b, line)? == 0 && be32(b, line + 4)? == 0 && be32(b, line + 8)? == 1;
        let numbers = be_f64(b, line + 12)? == 100.0 && be_f64(b, line + 20)? == 100.0 && be_f64(b, line + 28)? == 0.0;
        Some(header && stops && words && numbers)
    };
    plain() != Some(true)
}

/// The blob of a gradient layer of `g` (its line on the layer, not moved).
pub(super) fn gradient_blob(g: &Gradient) -> Vec<u8> {
    let mut body = 2u32.to_be_bytes().to_vec();
    utf16(&mut body, "GradationData");
    let n = g.stops.len() as u32;
    for w in [24 + 28 * n, 24, 28, n, 0x10, 1, 3] {
        body.extend_from_slice(&w.to_be_bytes());
    }
    for s in &g.stops {
        let place = (s.at.clamp(0.0, 1.0) * 32768.0).round() as u32;
        let c = s.colour;
        for w in [word(c.r), word(c.g), word(c.b), word(c.a), 0, place, 0] {
            body.extend_from_slice(&w.to_be_bytes());
        }
    }
    utf16(&mut body, "GradationSetting");
    for w in [0u32, 0, 1] {
        body.extend_from_slice(&w.to_be_bytes());
    }
    let (s, e) = (g.start, g.end);
    for v in [100.0, 100.0, 0.0, f64::from(s.0), f64::from(s.1), f64::from(e.0), f64::from(e.1)] {
        body.extend_from_slice(&f64::to_be_bytes(v));
    }
    utf16(&mut body, "GradationSettingAdd0001");
    for w in [20u32, 0, 0, 0, 0, 1] {
        body.extend_from_slice(&w.to_be_bytes());
    }
    let mut out = ((body.len() + 4) as u32).to_be_bytes().to_vec();
    out.extend(body);
    out
}

/// The colour of a fill layer's blob (none for a gradient's, or a blob not laid out so).
pub(super) fn colour(b: &[u8]) -> Option<Rgba> {
    let name: Vec<u8> = "GradationSettingAdd0001".encode_utf16().flat_map(u16::to_be_bytes).collect();
    let at = b.windows(name.len()).position(|w| w == name.as_slice())? + name.len();
    let w = |k: usize| -> Option<u32> { Some(u32::from_be_bytes(b.get(at + 4 * k..at + 4 * k + 4)?.try_into().ok()?)) };
    if w(1)? != 1 {
        return None;
    }
    let c = |k: usize| w(k).map(|v| f32::from((v >> 24) as u8) / 255.0);
    Some(Rgba::new(c(2)?, c(3)?, c(4)?, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fill_layers_blob_is_the_apps_with_its_colour() {
        assert_eq!(blob(Rgba::from_rgb_hex(0x3366CC)), hex(SAVED));
        let ours = blob(Rgba::from_rgb_hex(0xFF8000));
        assert_eq!(ours.len(), hex(SAVED).len());
        assert_eq!(colour(&ours).map(Rgba::rgb_hex), Some(0xFF8000));
        assert_eq!(colour(&hex(SAVED)).map(Rgba::rgb_hex), Some(0x3366CC));
        // a gradient's (its last section's switch 0) isn't a fill
        let mut gradient = hex(SAVED);
        let name: Vec<u8> = "GradationSettingAdd0001".encode_utf16().flat_map(u16::to_be_bytes).collect();
        let at = gradient.windows(name.len()).position(|w| w == name.as_slice()).unwrap() + name.len();
        gradient[at + 4..at + 8].copy_from_slice(&0u32.to_be_bytes());
        assert_eq!(colour(&gradient), None);
    }

    #[test]
    fn a_gradient_layers_blob_reads_as_its_stops_and_line_and_is_written_as_the_app_writes_it() {
        let saved = hex(SAVED_GRADIENT);
        assert_eq!(colour(&saved), None);
        let g = gradient(&saved, Vec2::ZERO).unwrap();
        assert_eq!(g.stops.len(), 6);
        let at: Vec<f32> = g.stops.iter().map(|s| s.at).collect();
        assert!((at[1] - 3213.0 / 32768.0).abs() < 1e-6 && (at[5] - 1.0).abs() < 1e-6, "{at:?}");
        assert_eq!(g.stops[0].colour.rgb_hex(), 0x737373);
        assert_eq!(g.stops[3].colour.rgb_hex(), 0xD17A6B);
        assert!((g.start.0 - 301.6).abs() < 0.1 && (g.end.1 - 998.9).abs() < 0.1);
        // ours byte for byte the app's, but for the line's ends (kept in single precision)
        let ours = gradient_blob(&g);
        assert_eq!(ours.len(), saved.len());
        let ends = section(&saved, "GradationSetting").unwrap() + 12 + 24;
        assert_eq!(ours[..ends], saved[..ends]);
        assert_eq!(ours[ends + 32..], saved[ends + 32..]);
        let back = gradient(&ours, Vec2::ZERO).unwrap();
        assert!((back.start.0 - g.start.0).abs() < 1e-3 && (back.end.1 - g.end.1).abs() < 1e-3);
        // a fill's isn't a gradient
        assert!(gradient(&hex(SAVED), Vec2::ZERO).is_none());
    }
}
