//! Edit › Tonal Correction › Color Match (measured and fitted): a picture's colours carried over
//! to a source picture's.
//!
//! - With "Maintain brightness" (the default) each pixel keeps its CIE Lab lightness and its a, b
//!   are moved by the linear map that takes the picture's a, b mean and covariance onto the
//!   source's (the closed form A = Σt^-½ (Σt^½ Σs Σt^½)^½ Σt^-½; median 1–2 levels off the
//!   measured pixels).
//! - Without it each pixel takes the source's colour at the same rank of lightness (Oklab L over
//!   the whole picture, ties at their lowest rank; median 2–3 levels).
//! - Intensity mixes the result into the picture (0–100; not measured: a straight mix).
//!
//! The sources offered at first are our own pictures, drawn here from numbers; more come from
//! files (kept as 256 × 192 copies, as measured).

use crate::raster::{Raster, TILE};

/// A source picture: its name and colours, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<[u8; 3]>,
}

/// The size a picture from a file is kept at (measured: 256 × 192).
pub const KEPT_SIZE: (u32, u32) = (256, 192);

/// How many steps of rank the colours are kept in.
const RANKS: usize = 256;

/// What a picture's colours come to: the mean and covariance of their a, b (CIE Lab), their
/// colours by rank of lightness and how many lie under each lightness level (Oklab L, 256
/// levels).
#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    pub mean: [f32; 2],
    /// The covariance's three numbers: aa, ab, bb.
    pub cov: [f32; 3],
    pub by_rank: Vec<[u8; 3]>,
    pub below: Vec<f32>,
}

/// A Color Match as set: what each colour becomes.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorMatch {
    pub keep_brightness: bool,
    /// 0..100.
    pub intensity: f32,
    /// The a, b map (row by row) and the two means.
    pub map: [f32; 4],
    pub from_mean: [f32; 2],
    pub to_mean: [f32; 2],
    /// The picture's share of pixels under each lightness level, and the source's colours by rank.
    pub below: Vec<f32>,
    pub by_rank: Vec<[u8; 3]>,
}

fn to_linear(v: u8) -> f32 {
    let c = f32::from(v) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let v = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

const WHITE: [f32; 3] = [0.950_47, 1.0, 1.088_83];

fn lab_f(t: f32) -> f32 {
    if t > 216.0 / 24389.0 { t.cbrt() } else { (24389.0 / 27.0 * t + 16.0) / 116.0 }
}

fn lab_f_inv(f: f32) -> f32 {
    let t = f * f * f;
    if t > 216.0 / 24389.0 { t } else { (116.0 * f - 16.0) * 27.0 / 24389.0 }
}

/// A colour's CIE Lab (D65).
pub fn lab(c: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(to_linear);
    let x = 0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b;
    let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175 * b;
    let z = 0.019_333_9 * r + 0.119_192 * g + 0.950_304_1 * b;
    let [fx, fy, fz] = [x / WHITE[0], y / WHITE[1], z / WHITE[2]].map(lab_f);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// A CIE Lab colour back as sRGB (out of range clamped).
pub fn from_lab(l: [f32; 3]) -> [u8; 3] {
    let fy = (l[0] + 16.0) / 116.0;
    let fx = fy + l[1] / 500.0;
    let fz = fy - l[2] / 200.0;
    let [x, y, z] = [lab_f_inv(fx) * WHITE[0], lab_f_inv(fy) * WHITE[1], lab_f_inv(fz) * WHITE[2]];
    let r = 3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z;
    let g = -0.969_266 * x + 1.876_010_8 * y + 0.041_556 * z;
    let b = 0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z;
    [r, g, b].map(to_srgb)
}

/// A colour's Oklab lightness as a level 0..255.
pub fn ok_level(c: [u8; 3]) -> usize {
    let [r, g, b] = c.map(to_linear);
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let ok = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    (ok * 255.0).round().clamp(0.0, 255.0) as usize
}

/// What `colours` come to (see [`Stats`]); none when there are none.
pub fn stats(colours: &[[u8; 3]]) -> Option<Stats> {
    if colours.is_empty() {
        return None;
    }
    let n = colours.len() as f64;
    let labs: Vec<[f32; 3]> = colours.iter().map(|c| lab(*c)).collect();
    let (mut ma, mut mb) = (0.0f64, 0.0f64);
    for l in &labs {
        ma += f64::from(l[1]);
        mb += f64::from(l[2]);
    }
    let (ma, mb) = (ma / n, mb / n);
    let (mut aa, mut ab, mut bb) = (0.0f64, 0.0f64, 0.0f64);
    for l in &labs {
        let (da, db) = (f64::from(l[1]) - ma, f64::from(l[2]) - mb);
        aa += da * da;
        ab += da * db;
        bb += db * db;
    }
    let mut ranked: Vec<(usize, [u8; 3])> = colours.iter().map(|c| (ok_level(*c), *c)).collect();
    ranked.sort_by_key(|(l, _)| *l);
    let by_rank = (0..RANKS)
        .map(|k| {
            let i = ((k as f64 + 0.5) / RANKS as f64 * ranked.len() as f64) as usize;
            ranked.get(i.min(ranked.len() - 1)).map_or([0; 3], |(_, c)| *c)
        })
        .collect();
    let mut counts = [0u32; 256];
    for (l, _) in &ranked {
        if let Some(c) = counts.get_mut(*l) {
            *c += 1;
        }
    }
    let mut below = Vec::with_capacity(256);
    let mut acc = 0u32;
    for c in counts {
        below.push((f64::from(acc) / n) as f32);
        acc += c;
    }
    Some(Stats {
        mean: [ma as f32, mb as f32],
        cov: [(aa / n) as f32, (ab / n) as f32, (bb / n) as f32],
        by_rank,
        below,
    })
}

/// The most colours looked at in a layer: more don't change what they come to.
const MOST_COLOURS: usize = 1 << 19;

/// The colours of `r`'s painted pixels (straight); of a big layer's, one in so many all over it.
pub fn colours_of(r: &Raster) -> Vec<[u8; 3]> {
    let mut out = Vec::new();
    let tiles = r.tiles_in(r.bounds()).filter(|(tx, ty)| r.tile(*tx, *ty).is_some()).count();
    // (an odd step: a tile's rows aren't read at the same places)
    let step = (tiles * (TILE * TILE) as usize).div_ceil(MOST_COLOURS).max(1) | 1;
    for (tx, ty) in r.tiles_in(r.bounds()) {
        let Some(tile) = r.tile(tx, ty) else { continue };
        for p in tile.px.read().as_chunks::<4>().0.iter().step_by(step) {
            let a = u32::from(p[3]);
            if a == 0 {
                continue;
            }
            out.push([0, 1, 2].map(|i| ((u32::from(p.get(i).copied().unwrap_or(0)) * 255 + a / 2) / a).min(255) as u8));
        }
    }
    out
}

/// A symmetric 2 × 2 matrix (aa, ab, bb) to the power ½ (`inverse`: −½), kept positive.
fn sqrt2(m: [f32; 3], inverse: bool) -> [f32; 3] {
    let eps = 1e-3;
    let [a, b, c] = [m[0] + eps, m[1], m[2] + eps];
    let det = (a * c - b * b).max(1e-9);
    let s = det.sqrt();
    let t = (a + c + 2.0 * s).max(1e-9).sqrt();
    let r = [(a + s) / t, b / t, (c + s) / t];
    if !inverse {
        return r;
    }
    let d = (r[0] * r[2] - r[1] * r[1]).max(1e-12);
    [r[2] / d, -r[1] / d, r[0] / d]
}

/// Symmetric (aa, ab, bb) times symmetric: a full 2 × 2 (row by row).
fn mul(x: [f32; 4], y: [f32; 4]) -> [f32; 4] {
    [x[0] * y[0] + x[1] * y[2], x[0] * y[1] + x[1] * y[3], x[2] * y[0] + x[3] * y[2], x[2] * y[1] + x[3] * y[3]]
}

fn full(s: [f32; 3]) -> [f32; 4] {
    [s[0], s[1], s[1], s[2]]
}

impl ColorMatch {
    /// The match of a picture (`from`) onto a source (`to`).
    pub fn new(from: &Stats, to: &Stats, keep_brightness: bool, intensity: f32) -> ColorMatch {
        // A = Σt^-½ (Σt^½ Σs Σt^½)^½ Σt^-½
        let half = sqrt2(from.cov, false);
        let inv_half = sqrt2(from.cov, true);
        let inner = mul(mul(full(half), full(to.cov)), full(half));
        let inner_sym = [inner[0], (inner[1] + inner[2]) / 2.0, inner[3]];
        let map = mul(mul(full(inv_half), full(sqrt2(inner_sym, false))), full(inv_half));
        ColorMatch {
            keep_brightness,
            intensity: intensity.clamp(0.0, 100.0),
            map,
            from_mean: from.mean,
            to_mean: to.mean,
            below: from.below.clone(),
            by_rank: to.by_rank.clone(),
        }
    }

    /// What colour `c` becomes.
    pub fn colour(&self, c: [u8; 3]) -> [u8; 3] {
        let new = if self.keep_brightness {
            let [l, a, b] = lab(c);
            let (da, db) = (a - self.from_mean[0], b - self.from_mean[1]);
            let [m0, m1, m2, m3] = self.map;
            from_lab([l, m0 * da + m1 * db + self.to_mean[0], m2 * da + m3 * db + self.to_mean[1]])
        } else {
            let rank = self.below.get(ok_level(c)).copied().unwrap_or(0.0);
            let k = ((rank * self.by_rank.len() as f32) as usize).min(self.by_rank.len().saturating_sub(1));
            self.by_rank.get(k).copied().unwrap_or(c)
        };
        let t = self.intensity / 100.0;
        [0, 1, 2].map(|i| {
            let (a, b) = (f32::from(c.get(i).copied().unwrap_or(0)), f32::from(new.get(i).copied().unwrap_or(0)));
            (a + (b - a) * t).round().clamp(0.0, 255.0) as u8
        })
    }
}

/// `src` (straight RGBA rows) shrunk or stretched to `w` × `h` by averaging (a picture from a
/// file kept as a source).
pub fn resized(width: u32, height: u32, rgba: &[u8], w: u32, h: u32) -> Vec<[u8; 3]> {
    let mut out = Vec::with_capacity(w as usize * h as usize);
    for y in 0..h {
        for x in 0..w {
            let (x0, x1) = (x * width / w, ((x + 1) * width / w).max(x * width / w + 1).min(width));
            let (y0, y1) = (y * height / h, ((y + 1) * height / h).max(y * height / h + 1).min(height));
            let mut acc = [0u32; 3];
            let mut n = 0u32;
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let i = (yy as usize * width as usize + xx as usize) * 4;
                    if let Some(p) = rgba.get(i..i + 3) {
                        for (a, v) in acc.iter_mut().zip(p) {
                            *a += u32::from(*v);
                        }
                        n += 1;
                    }
                }
            }
            out.push(acc.map(|a| (a / n.max(1)) as u8));
        }
    }
    out
}

/// Our own source pictures (drawn from numbers: bands of colour with a soft wave), offered first.
pub fn our_pictures() -> Vec<Picture> {
    // name, three colours from top to bottom
    const SETS: [(&str, [[u8; 3]; 3]); 8] = [
        ("Dusk", [[54, 40, 110], [214, 98, 120], [250, 196, 120]]),
        ("Sea", [[10, 40, 90], [30, 120, 170], [200, 230, 235]]),
        ("Forest", [[20, 50, 25], [70, 120, 50], [190, 210, 140]]),
        ("Autumn", [[90, 30, 20], [200, 90, 30], [240, 200, 110]]),
        ("Lavender", [[70, 50, 110], [150, 120, 200], [235, 220, 245]]),
        ("Sepia", [[50, 35, 25], [140, 105, 75], [235, 215, 185]]),
        ("Neon", [[30, 10, 60], [220, 40, 180], [60, 230, 230]]),
        ("Grey", [[25, 25, 25], [120, 120, 120], [235, 235, 235]]),
    ];
    let (w, h) = (64u32, 48u32);
    SETS.iter()
        .map(|(name, c)| {
            let mut rgb = Vec::with_capacity((w * h) as usize);
            for y in 0..h {
                for x in 0..w {
                    let wave = 0.08 * ((x as f32) * 0.25).sin();
                    let t = (y as f32 / (h - 1) as f32 + wave).clamp(0.0, 1.0) * 2.0;
                    let [c0, c1, c2] = *c;
                    let (a, b, k) = if t < 1.0 { (c0, c1, t) } else { (c1, c2, t - 1.0) };
                    let mix = |p: u8, q: u8| (f32::from(p) + (f32::from(q) - f32::from(p)) * k).round() as u8;
                    rgb.push([mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])]);
                }
            }
            Picture { name: (*name).to_owned(), width: w, height: h, rgb }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lab_goes_there_and_back() {
        for c in [[0, 0, 0], [255, 255, 255], [200, 30, 90], [12, 140, 250]] {
            let back = from_lab(lab(c));
            assert!((0..3).all(|i| (i32::from(back[i]) - i32::from(c[i])).abs() <= 1), "{c:?} {back:?}");
        }
        assert!((lab([255, 255, 255])[0] - 100.0).abs() < 0.05);
    }

    #[test]
    fn keeping_brightness_moves_the_colours_onto_the_sources_and_keeps_lightness() {
        // a two-colour picture onto a two-colour source (as measured: each pixel's lightness kept,
        // its a, b carried to the source's spread)
        let picture: Vec<[u8; 3]> = [[200, 40, 40], [40, 40, 200]].repeat(50);
        let source: Vec<[u8; 3]> = [[40, 160, 40], [200, 200, 40]].repeat(50);
        let (from, to) = (stats(&picture).unwrap(), stats(&source).unwrap());
        let m = ColorMatch::new(&from, &to, true, 100.0);
        let out = m.colour([200, 40, 40]);
        assert!((lab(out)[0] - lab([200, 40, 40])[0]).abs() < 1.5);
        // the result's a, b now lie on the source's (both source colours have a < 0 or b > 0)
        let [_, a, b] = lab(out);
        assert!(a < 0.0 || b > 30.0, "{out:?}");
        // the map carries the picture's spread onto the source's: A Σt Aᵀ = Σs
        let a = m.map;
        let st = full(from.cov);
        let ast = mul(a, st);
        let got = mul(ast, [a[0], a[2], a[1], a[3]]);
        let want = full(to.cov);
        for i in 0..4 {
            assert!((got[i] - want[i]).abs() < 0.02 * (1.0 + want[i].abs()), "{got:?} {want:?}");
        }
        // intensity 0: nothing changes
        assert_eq!(ColorMatch::new(&from, &to, true, 0.0).colour([200, 40, 40]), [200, 40, 40]);
    }

    #[test]
    fn without_brightness_each_pixel_takes_the_sources_colour_at_its_rank() {
        // measured: a two-colour source gives its dark colour to the darker half
        let picture: Vec<[u8; 3]> = (0..100).map(|i| [i as u8 * 2, i as u8 * 2, i as u8 * 2]).collect();
        let source: Vec<[u8; 3]> = [[20, 20, 120], [250, 240, 100]].repeat(50);
        let m = ColorMatch::new(&stats(&picture).unwrap(), &stats(&source).unwrap(), false, 100.0);
        assert_eq!(m.colour([20, 20, 20]), [20, 20, 120]);
        assert_eq!(m.colour([190, 190, 190]), [250, 240, 100]);
        assert_eq!(our_pictures().len(), 8);
        assert_eq!(
            resized(2, 2, &[0, 0, 0, 255, 100, 100, 100, 255, 0, 0, 0, 255, 100, 100, 100, 255], 1, 1),
            [[50, 50, 50]]
        );
    }
}
