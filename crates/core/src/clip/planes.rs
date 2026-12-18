//! Gray and black-and-white pictures in a `.clip` file: a gray layer's blocks are its opacity
//! plane then its gray plane (a byte a pixel each); a black-and-white layer's full-size blocks are
//! two planes of one bit a pixel (32 bytes a row, the first pixel the high bit), opacity then the
//! value (read: 0 black, 1 white), its smaller levels gray. Read from files the app saved in gray
//! and black-and-white documents.

use craftstudiopaint_engine::fills::Expression;
use craftstudiopaint_engine::raster::Raster;

use super::{ALPHA_BLOCK, BLOCK, block_row, blocks_of};

/// A gray block unpacked: its opacity plane, then its gray plane.
pub(super) const GRAY_BLOCK: usize = ALPHA_BLOCK * 2;
/// A black-and-white block unpacked: its opacity bits, then its value bits.
pub(super) const MONO_BLOCK: usize = (BLOCK * BLOCK / 8 * 2) as usize;
const MONO_PLANE: usize = MONO_BLOCK / 2;

/// A premultiplied pixel as layer expression `e` shows it, straight, in whole levels: its gray
/// (or black or white) and opacity.
fn shown(e: Expression, [r, g, b, a]: [u8; 4]) -> (u8, u8) {
    let f = |v: u8| f32::from(v) / 255.0;
    let [sr, _, _, sa] = e.apply([f(r), f(g), f(b), f(a)]);
    if sa <= 0.0 {
        return (0, 0);
    }
    let a8 = (sa * 255.0).round().clamp(0.0, 255.0) as u8;
    let gray = ((sr / sa) * 255.0).round().clamp(0.0, 255.0) as u8;
    (gray, a8)
}

/// A gray layer's blocks (`e` its expression): opacity, then gray (straight); none where nothing
/// is painted.
pub(super) fn gray_blocks(r: &Raster, e: Expression) -> Vec<Option<Vec<u8>>> {
    blocks_of(r, |bx, by| {
        let mut data = vec![0u8; GRAY_BLOCK];
        if let Some(g) = data.get_mut(ALPHA_BLOCK..) {
            g.fill(255);
        }
        let mut any = false;
        for y in 0..BLOCK {
            for (x0, row) in block_row(r, bx, by, y) {
                for (x, &px) in (x0..).zip(row) {
                    if px.get(3) == Some(&0) {
                        continue;
                    }
                    let (gray, a) = shown(e, px);
                    if a == 0 {
                        continue;
                    }
                    any = true;
                    let k = (y * BLOCK + x) as usize;
                    if let Some(s) = data.get_mut(k) {
                        *s = a;
                    }
                    if let Some(s) = data.get_mut(ALPHA_BLOCK + k) {
                        *s = gray;
                    }
                }
            }
        }
        any.then_some(data)
    })
}

/// A black-and-white layer's full-size blocks (`e` its expression): a bit where it shows, then a
/// bit where it shows white.
pub(super) fn mono_blocks(r: &Raster, e: Expression) -> Vec<Option<Vec<u8>>> {
    blocks_of(r, |bx, by| {
        let mut data = vec![0u8; MONO_BLOCK];
        let mut any = false;
        for y in 0..BLOCK {
            for (x0, row) in block_row(r, bx, by, y) {
                for (x, &px) in (x0..).zip(row) {
                    if px.get(3) == Some(&0) {
                        continue;
                    }
                    let (gray, a) = shown(e, px);
                    if a < 128 {
                        continue;
                    }
                    any = true;
                    let byte = (y * BLOCK / 8 + x / 8) as usize;
                    let bit = 0x80u8 >> (x % 8);
                    if let Some(s) = data.get_mut(byte) {
                        *s |= bit;
                    }
                    if gray >= 128
                        && let Some(s) = data.get_mut(MONO_PLANE + byte)
                    {
                        *s |= bit;
                    }
                }
            }
        }
        any.then_some(data)
    })
}

/// Lays a gray picture's blocks (`bw` blocks a row) on `r` from (`x0`, `y0`), as gray pixels.
pub(super) fn put_gray(r: &mut Raster, blocks: &[Option<Vec<u8>>], bw: u32, x0: i64, y0: i64) {
    let (w, h) = (i64::from(r.width()), i64::from(r.height()));
    for (k, b) in blocks.iter().enumerate() {
        let Some(data) = b else { continue };
        let (bx, by) = (k as u32 % bw, k as u32 / bw);
        for y in 0..BLOCK {
            for x in 0..BLOCK {
                let i = (y * BLOCK + x) as usize;
                let Some(&a) = data.get(i) else { continue };
                if a == 0 {
                    continue;
                }
                let (cx, cy) = (x0 + i64::from(bx * BLOCK + x), y0 + i64::from(by * BLOCK + y));
                if cx < 0 || cy < 0 || cx >= w || cy >= h {
                    continue;
                }
                let g = data.get(ALPHA_BLOCK + i).copied().unwrap_or(0);
                let pre = ((u16::from(g) * u16::from(a) + 127) / 255) as u8;
                r.set_pixel(cx as u32, cy as u32, [pre, pre, pre, a]);
            }
        }
    }
}

/// Lays a black-and-white picture's blocks (`bw` blocks a row) on `r` from (`x0`, `y0`).
pub(super) fn put_mono(r: &mut Raster, blocks: &[Option<Vec<u8>>], bw: u32, x0: i64, y0: i64) {
    let (w, h) = (i64::from(r.width()), i64::from(r.height()));
    for (k, b) in blocks.iter().enumerate() {
        let Some(data) = b else { continue };
        let (bx, by) = (k as u32 % bw, k as u32 / bw);
        for y in 0..BLOCK {
            for x in 0..BLOCK {
                let byte = (y * BLOCK / 8 + x / 8) as usize;
                let bit = 0x80u8 >> (x % 8);
                if data.get(byte).is_none_or(|v| v & bit == 0) {
                    continue;
                }
                let (cx, cy) = (x0 + i64::from(bx * BLOCK + x), y0 + i64::from(by * BLOCK + y));
                if cx < 0 || cy < 0 || cx >= w || cy >= h {
                    continue;
                }
                let white = data.get(MONO_PLANE + byte).is_some_and(|v| v & bit != 0);
                let v = if white { 255 } else { 0 };
                r.set_pixel(cx as u32, cy as u32, [v, v, v, 255]);
            }
        }
    }
}
