//! An export's watermark: a picture laid over what goes out as an image material layer would be,
//! at an opacity in 256 steps and in a blend mode, placed, scaled and turned, alone or tiled as an
//! image material's tiles are; and the export's noise pattern.

use std::sync::Arc;

use serde_json::{Value, json};

use craftstudiopaint_engine::blend::layer_over;
use craftstudiopaint_engine::document::LAYER_MODES;
pub use craftstudiopaint_engine::image_layer::{TileDirection, TileMethod};
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::subtool::BlendMode;

/// The watermark's picture: its file's name and bytes (kept by their hash between launches) and
/// its pixels (straight RGBA, `width` x `height`).
#[derive(Clone, Debug)]
pub struct WatermarkPicture {
    /// The bytes' hash, naming the file kept.
    pub key: String,
    pub name: String,
    pub bytes: Arc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

impl PartialEq for WatermarkPicture {
    /// The same file (by its bytes' hash and name).
    fn eq(&self, other: &WatermarkPicture) -> bool {
        self.key == other.key && self.name == other.name && (self.width, self.height) == (other.width, other.height)
    }
}

impl WatermarkPicture {
    /// A picture from a file's bytes (the kinds `imports::any_picture_rgba` reads).
    pub fn read(name: &str, bytes: Vec<u8>) -> Result<WatermarkPicture, String> {
        let (width, height, rgba) = crate::imports::any_picture_rgba(name, &bytes)?;
        if width == 0 || height == 0 {
            return Err("The picture is empty.".to_owned());
        }
        Ok(WatermarkPicture {
            key: key_of(&bytes),
            name: name.to_owned(),
            bytes: Arc::new(bytes),
            width,
            height,
            rgba: Arc::new(rgba),
        })
    }
}

/// A file's bytes' hash (FNV-1a, 64 bits), as hex.
pub fn key_of(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The Tiling mode list: an image material's tile methods, in its order (the list's place is the
/// layer's method).
pub const TILE_MODES: [(TileMethod, &str); 3] =
    [(TileMethod::Repeat, "Repeat"), (TileMethod::Reverse, "Reverse"), (TileMethod::Flip, "Flip")];
/// The Tiling direction list, an image material's directions in its order.
pub const TILE_DIRECTIONS: [(TileDirection, &str); 3] = [
    (TileDirection::Both, "Vertical and horizontal"),
    (TileDirection::Across, "Horizontal"),
    (TileDirection::Down, "Vertical"),
];

/// The watermark's settings (kept as the settings file keeps them: opacity in 256ths, the
/// composition a layer blend mode, the centre a share of the output, the scale across and down as
/// ratios, the rotation, the tiling as flags, Apply to the cover).
#[derive(Clone, Debug, PartialEq)]
pub struct Watermark {
    /// Laid over the export (the Watermark check; off at first).
    pub on: bool,
    pub picture: Option<WatermarkPicture>,
    /// Percent, 0..=100 as the field shows it; laid at [`Watermark::level`] 256ths (100 % at first).
    pub opacity: u8,
    /// Normal at first.
    pub blend: BlendMode,
    /// Tiled as an image material's tiles are (the Tiling check), how, and which way.
    pub tiling: bool,
    pub mode: TileMethod,
    pub direction: TileDirection,
    /// Degrees, clockwise on the picture.
    pub rotation: f32,
    /// Percent of the picture's own size, across and down (100 at first).
    pub scale: (f32, f32),
    /// Where its middle stands: shares of the output's width and height from its top left.
    pub position: (f32, f32),
    /// Laid on the cover pages too (on at first; the app has no pages yet).
    pub apply_cover: bool,
}

impl Default for Watermark {
    fn default() -> Watermark {
        Watermark {
            on: false,
            picture: None,
            opacity: 100,
            blend: BlendMode::Normal,
            tiling: false,
            mode: TileMethod::Repeat,
            direction: TileDirection::Both,
            rotation: 0.0,
            scale: (100.0, 100.0),
            position: (0.5, 0.5),
            apply_cover: true,
        }
    }
}

/// The 256ths a whole percent of opacity is kept and laid at (a percent of 2.56, rounded down).
pub fn level_of(percent: u8) -> u32 {
    ((f64::from(percent.min(100)) * 256.0 / 100.0 + 1e-8).floor() as u32).min(256)
}

/// The whole percent a kept level shows (ours: to the nearest).
pub fn percent_of(level: u32) -> u8 {
    ((f64::from(level.min(256)) * 100.0 / 256.0).round() as u32).min(100) as u8
}

impl Watermark {
    /// Its opacity in 256ths.
    pub fn level(&self) -> u32 {
        level_of(self.opacity)
    }

    /// The scale a picture `pw` x `ph` first takes in an output `ow` x `oh`: as it is unless it is
    /// larger both ways, then shrunk until it covers the output one way (the larger of the two
    /// ratios).
    pub fn first_scale(pw: u32, ph: u32, ow: u32, oh: u32) -> f32 {
        if pw == 0 || ph == 0 {
            return 100.0;
        }
        let (rx, ry) = (f64::from(ow) / f64::from(pw), f64::from(oh) / f64::from(ph));
        let k = rx.max(ry);
        if k < 1.0 { ((k + 1e-8) * 100.0) as f32 } else { 100.0 }
    }

    /// The picture placed as it first is in an output `out` (pixels across, down): in the middle,
    /// unturned, at its first scale.
    pub fn place(&mut self, out: (u32, u32)) {
        let s = self.picture.as_ref().map_or(100.0, |p| Watermark::first_scale(p.width, p.height, out.0, out.1));
        (self.rotation, self.scale, self.position) = (0.0, (s, s), (0.5, 0.5));
    }

    /// Reset transformation: placed as it first was in an output `out` (read: the place kept when
    /// the picture was first laid, in the middle at its first scale, unturned; its tiling, opacity
    /// and blend left as they are).
    pub fn reset_transform(&mut self, out: (u32, u32)) {
        self.place(out);
    }

    /// Whether it lays anything (ticked, with a picture, not fully clear).
    pub fn shows(&self) -> bool {
        self.on && self.level() > 0 && self.picture.as_ref().is_some_and(|p| p.width > 0 && p.height > 0)
    }

    /// The tiling as kept: none 0; the mode 0 (Repeat), 0x10 (Reverse) or 0x20 (Flip) with the
    /// direction 3 (both), 2 (across) or 1 (down).
    pub fn tiling_flags(&self) -> u32 {
        if !self.tiling {
            return 0;
        }
        let mode = match self.mode {
            TileMethod::Repeat => 0,
            TileMethod::Reverse => 0x10,
            TileMethod::Flip => 0x20,
        };
        let way = match self.direction {
            TileDirection::Both => 3,
            TileDirection::Across => 2,
            TileDirection::Down => 1,
        };
        mode | way
    }

    /// The tiling from its kept flags.
    pub fn set_tiling_flags(&mut self, f: u32) {
        self.tiling = f != 0;
        if f == 0 {
            return;
        }
        self.mode = if f & 0x20 != 0 {
            TileMethod::Flip
        } else if f & 0x10 != 0 {
            TileMethod::Reverse
        } else {
            TileMethod::Repeat
        };
        self.direction = match f & 3 {
            2 => TileDirection::Across,
            1 => TileDirection::Down,
            _ => TileDirection::Both,
        };
    }

    /// The picture's corners in an output `out` (pixels): top left, top right, bottom right,
    /// bottom left, as placed.
    pub fn corners(&self, out: (u32, u32)) -> [(f32, f32); 4] {
        let Some(p) = self.picture.as_ref() else { return [(0.0, 0.0); 4] };
        let (hw, hh) = (p.width as f32 * self.scale.0 / 200.0, p.height as f32 * self.scale.1 / 200.0);
        let (cx, cy) = (self.position.0 * out.0 as f32, self.position.1 * out.1 as f32);
        let (s, c) = self.rotation.to_radians().sin_cos();
        [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)].map(|(x, y)| (cx + x * c - y * s, cy + x * s + y * c))
    }

    /// Laid over `r` (premultiplied, the export's picture at its output size).
    pub fn lay(&self, r: &mut Raster) {
        let out = (r.width(), r.height());
        self.lay_at(r, out);
    }

    /// Laid over `r`, the export's picture drawn smaller or larger than its output size `out`
    /// (the settings page's preview).
    pub fn lay_at(&self, r: &mut Raster, out: (u32, u32)) {
        let Some(pic) = self.picture.as_ref().filter(|_| self.shows()) else { return };
        let (ow, oh) = (r.width(), r.height());
        let k = if out.0 > 0 { ow as f32 / out.0 as f32 } else { 1.0 };
        let fine = |v: f32| if v.is_finite() { v } else { 100.0 };
        let (sx, sy) =
            ((fine(self.scale.0) / 100.0).clamp(0.001, 100.0), (fine(self.scale.1) / 100.0).clamp(0.001, 100.0));
        let (pw, ph) = (pic.width as f32, pic.height as f32);
        let (cx, cy) = (self.position.0 * ow as f32, self.position.1 * oh as f32);
        let turn = if self.rotation.is_finite() { self.rotation } else { 0.0 };
        let (s, c) = turn.to_radians().sin_cos();
        let alpha = self.level() as f32 / 256.0;
        let across = self.tiling && self.direction != TileDirection::Down;
        let down = self.tiling && self.direction != TileDirection::Across;
        let (mirror_x, mirror_y) = match self.mode {
            TileMethod::Repeat => (false, false),
            TileMethod::Reverse => (true, true),
            TileMethod::Flip if self.direction == TileDirection::Down => (false, true),
            TileMethod::Flip => (true, false),
        };
        for y in 0..oh {
            for x in 0..ow {
                // the pixel's middle in the picture's own pixels, from its top left
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let mut u = (dx * c + dy * s) / (sx * k) + pw / 2.0;
                let mut v = (-dx * s + dy * c) / (sy * k) + ph / 2.0;
                if across {
                    u = wrap(u, pw, mirror_x);
                }
                if down {
                    v = wrap(v, ph, mirror_y);
                }
                if !(0.0..pw).contains(&u) || !(0.0..ph).contains(&v) {
                    continue;
                }
                let [sr, sg, sb, sa] = sample(pic, u, v, self.tiling);
                if sa <= 0.0 {
                    continue;
                }
                let dst = r.pixel(x, y).map(|b| f32::from(b) / 255.0);
                let out = layer_over(self.blend, dst, [sr, sg, sb], sa * alpha, false);
                r.set_pixel(x, y, out.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
            }
        }
    }

    /// As kept with the settings and presets (the picture by its kept file's key and name).
    pub fn json(&self) -> Value {
        let picture = self.picture.as_ref().map(|p| json!({ "key": p.key, "name": p.name }));
        json!({
            "usewatermark": self.on,
            "opacity": self.level(),
            "composition": LAYER_MODES.iter().position(|m| *m == self.blend).unwrap_or(0),
            "centerpointx": self.position.0,
            "centerpointy": self.position.1,
            "scalex": self.scale.0 / 100.0,
            "scaley": self.scale.1 / 100.0,
            "rotation": self.rotation,
            "tiling": self.tiling_flags(),
            "applycover": self.apply_cover,
            "picture": picture,
        })
    }

    /// Read back as kept (`picture`: the kept file of a key, none when it's gone).
    pub fn from_json(v: &Value, picture: impl Fn(&str, &str) -> Option<WatermarkPicture>) -> Watermark {
        let d = Watermark::default();
        let num = |k: &str| v.get(k).and_then(Value::as_f64).filter(|n| n.is_finite());
        let flag = |k: &str, or: bool| v.get(k).and_then(Value::as_bool).unwrap_or(or);
        let mut w = Watermark {
            on: flag("usewatermark", d.on),
            picture: v.get("picture").and_then(|p| {
                let key = p.get("key")?.as_str()?;
                let name = p.get("name")?.as_str()?;
                key.chars().all(|c| c.is_ascii_hexdigit()).then(|| picture(key, name)).flatten()
            }),
            opacity: num("opacity").map_or(d.opacity, |l| percent_of(l.clamp(0.0, 256.0) as u32)),
            blend: v
                .get("composition")
                .and_then(Value::as_u64)
                .and_then(|i| LAYER_MODES.get(i as usize).copied())
                .unwrap_or(d.blend),
            rotation: num("rotation").map_or(d.rotation, |a| a.clamp(-3600.0, 3600.0) as f32),
            scale: (
                num("scalex").map_or(d.scale.0, |s| (s * 100.0).clamp(0.1, 100_000.0) as f32),
                num("scaley").map_or(d.scale.1, |s| (s * 100.0).clamp(0.1, 100_000.0) as f32),
            ),
            position: (
                num("centerpointx").map_or(d.position.0, |p| p.clamp(-10.0, 10.0) as f32),
                num("centerpointy").map_or(d.position.1, |p| p.clamp(-10.0, 10.0) as f32),
            ),
            apply_cover: flag("applycover", d.apply_cover),
            ..d
        };
        w.set_tiling_flags(v.get("tiling").and_then(Value::as_u64).unwrap_or(0) as u32);
        w
    }
}

/// `t` brought into one tile `period` long: tiles side by side, every other one mirrored when
/// `mirror`.
fn wrap(t: f32, period: f32, mirror: bool) -> f32 {
    if period <= 0.0 {
        return t;
    }
    let n = (t / period).floor();
    let f = t - n * period;
    if mirror && (n as i64).rem_euclid(2) == 1 { (period - f).clamp(0.0, period * 0.999_999) } else { f }
}

/// The picture at (`x`, `y`) of its own pixels, between its four nearest (premultiplied while
/// mixed; tiled, an edge's neighbours are the next tile's), as straight colour and its opacity,
/// all 0..1.
fn sample(p: &WatermarkPicture, x: f32, y: f32, tiled: bool) -> [f32; 4] {
    let (w, h) = (p.width as i64, p.height as i64);
    let (fx, fy) = (x - 0.5, y - 0.5);
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let at = |ix: i64, iy: i64| {
        let (ix, iy) =
            if tiled { (ix.rem_euclid(w), iy.rem_euclid(h)) } else { (ix.clamp(0, w - 1), iy.clamp(0, h - 1)) };
        let i = (iy * w + ix) as usize * 4;
        let px = p.rgba.get(i..i + 4).and_then(|s| <[u8; 4]>::try_from(s).ok()).unwrap_or([0; 4]);
        let a = f32::from(px[3]) / 255.0;
        [f32::from(px[0]) / 255.0 * a, f32::from(px[1]) / 255.0 * a, f32::from(px[2]) / 255.0 * a, a]
    };
    let (x0, y0) = (x0 as i64, y0 as i64);
    let mut out = [0.0f32; 4];
    for (ix, iy, k) in [
        (x0, y0, (1.0 - tx) * (1.0 - ty)),
        (x0 + 1, y0, tx * (1.0 - ty)),
        (x0, y0 + 1, (1.0 - tx) * ty),
        (x0 + 1, y0 + 1, tx * ty),
    ] {
        for (o, v) in out.iter_mut().zip(at(ix, iy)) {
            *o += v * k;
        }
    }
    let [r, g, b, a] = out;
    if a <= 1e-6 { [0.0; 4] } else { [(r / a).min(1.0), (g / a).min(1.0), (b / a).min(1.0), a.min(1.0)] }
}

/// The export's noise pattern (kept beside the watermark: on, its strength). Ours: a fine grain of
/// colour that keeps each pixel's luminance, as strong as Strength says (0 at first, the most at
/// 100), the same grain for the same picture size.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Noise {
    pub on: bool,
    /// The Strength field's whole percent, 1..=100 once set (read); 0 at first (kept as nothing:
    /// its field shows 1, ours lays none).
    pub strength: u8,
}

impl Noise {
    /// The strength as it is kept: a hundredth of the field's percent (read: `intensity`, a
    /// fraction).
    pub fn intensity(&self) -> f64 {
        f64::from(self.strength.min(100)) / 100.0
    }

    /// The field's percent of a kept intensity (one over 1 kept as a percent before: taken as it is).
    pub fn strength_of(intensity: f64) -> u8 {
        if !intensity.is_finite() || intensity <= 0.0 {
            return 0;
        }
        let percent = if intensity > 1.0 { intensity } else { intensity * 100.0 };
        percent.round().min(100.0) as u8
    }
}

/// The most a channel moves at Strength 100, in 255ths (ours).
pub const NOISE_MOST: f32 = 24.0;

impl Noise {
    /// Laid over `r` (premultiplied): each pixel's colour moved by a grain that adds up to no
    /// change of luminance (0.299, 0.587, 0.114), clear parts left clear.
    pub fn apply(&self, r: &mut Raster) {
        if !self.on || self.strength == 0 {
            return;
        }
        let k = NOISE_MOST * f32::from(self.strength.min(100)) / 100.0;
        for y in 0..r.height() {
            for x in 0..r.width() {
                let [cr, cg, cb, a] = r.pixel(x, y).map(f32::from);
                if a <= 0.0 {
                    continue;
                }
                let (n1, n2) = (grain(x, y, 1), grain(x, y, 2));
                // two directions with no luminance: red against green, blue against both
                let d = [n1 * 0.587 - n2 * 0.114 * 0.5, -n1 * 0.299 - n2 * 0.114 * 0.5, n2 * (0.299 + 0.587) * 0.5];
                let a1 = a / 255.0;
                let out = [cr + d[0] * k * a1, cg + d[1] * k * a1, cb + d[2] * k * a1, a];
                r.set_pixel(x, y, out.map(|v| v.round().clamp(0.0, a) as u8));
            }
        }
    }
}

/// A grain value in -1..1 for pixel (`x`, `y`) (a hash: the same each time).
fn grain(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 32_767.5 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4 x 2 picture: its left half opaque red, its right half opaque blue.
    fn halves() -> WatermarkPicture {
        let mut rgba = Vec::new();
        for _ in 0..2 {
            for x in 0..4 {
                rgba.extend_from_slice(if x < 2 { &[255, 0, 0, 255] } else { &[0, 0, 255, 255] });
            }
        }
        WatermarkPicture {
            key: "0".into(),
            name: "mark.png".into(),
            bytes: Arc::new(Vec::new()),
            width: 4,
            height: 2,
            rgba: Arc::new(rgba),
        }
    }

    fn white(w: u32, h: u32) -> Raster {
        let mut r = Raster::new(w, h);
        for y in 0..h {
            for x in 0..w {
                r.set_pixel(x, y, [255; 4]);
            }
        }
        r
    }

    fn mark() -> Watermark {
        Watermark { on: true, picture: Some(halves()), ..Watermark::default() }
    }

    #[test]
    fn a_watermark_lies_in_the_middle_at_its_opacity_in_256ths_and_size() {
        let mut r = white(20, 10);
        Watermark { opacity: 50, ..mark() }.lay(&mut r);
        // 4 x 2 in the middle (8..12, 4..6): red over white at 128/256 is (255, 128, 128)
        assert_eq!(r.pixel(8, 4), [255, 128, 128, 255]);
        assert_eq!(r.pixel(11, 5), [128, 128, 255, 255]);
        // 1 % is 2/256: (255, 253, 253), not a hundredth's 252
        let mut r1 = white(20, 10);
        Watermark { opacity: 1, ..mark() }.lay(&mut r1);
        assert_eq!(r1.pixel(8, 4), [255, 253, 253, 255]);
        assert_eq!((r.pixel(7, 4), r.pixel(12, 5), r.pixel(9, 3)), ([255; 4], [255; 4], [255; 4]));
        // twice the size: 8 x 4 from (6, 3); off, nothing; no picture, nothing
        let mut r = white(20, 10);
        Watermark { scale: (200.0, 200.0), ..mark() }.lay(&mut r);
        assert_eq!((r.pixel(6, 3), r.pixel(13, 6), r.pixel(5, 3)), ([255, 0, 0, 255], [0, 0, 255, 255], [255; 4]));
        let mut r = white(20, 10);
        Watermark { on: false, ..mark() }.lay(&mut r);
        Watermark { picture: None, ..mark() }.lay(&mut r);
        assert!((0..20).all(|x| r.pixel(x, 5) == [255; 4]));
        // opacity kept in 256ths: a percent of 2.56 rounded down; shown back to the nearest
        assert_eq!((level_of(100), level_of(50), level_of(33), level_of(1), level_of(0)), (256, 128, 84, 2, 0));
        assert_eq!((percent_of(256), percent_of(84), percent_of(2), percent_of(300)), (100, 33, 1, 100));
        // at first: off, 100 %, Normal, untiled, unturned, 100 % both ways, on the covers too
        let d = Watermark::default();
        assert_eq!((d.on, d.opacity, d.level(), d.blend, d.tiling_flags()), (false, 100, 256, BlendMode::Normal, 0));
        assert_eq!((d.rotation, d.scale, d.apply_cover), (0.0, (100.0, 100.0), true));
    }

    #[test]
    fn a_picture_larger_than_the_output_both_ways_first_covers_it() {
        // 2000 x 4000 in 1000 x 1000: the larger ratio, a half (covers across, overflows down)
        assert!((Watermark::first_scale(2000, 4000, 1000, 1000) - 50.0).abs() < 1e-3);
        // larger one way only, or smaller: as it is
        assert_eq!(Watermark::first_scale(2000, 500, 1000, 1000), 100.0);
        assert_eq!(Watermark::first_scale(200, 300, 1000, 1000), 100.0);
        let mut w = Watermark { picture: Some(halves()), rotation: 30.0, position: (0.1, 0.2), ..mark() };
        w.place((2, 1));
        assert!((w.scale.0 - 50.0).abs() < 1e-3 && w.scale.0 == w.scale.1);
        assert_eq!((w.rotation, w.position), (0.0, (0.5, 0.5)));
    }

    #[test]
    fn a_watermark_moves_turns_blends_and_tiles_as_an_image_material() {
        // at the top left quarter's middle
        let mut r = white(20, 10);
        Watermark { position: (0.25, 0.25), ..mark() }.lay(&mut r);
        assert_eq!((r.pixel(3, 1), r.pixel(6, 2)), ([255, 0, 0, 255], [0, 0, 255, 255]));
        // a quarter turn clockwise: its left (red) half on top, 2 x 4
        let mut r = white(20, 10);
        Watermark { rotation: 90.0, ..mark() }.lay(&mut r);
        assert_eq!((r.pixel(9, 3), r.pixel(10, 6), r.pixel(8, 5)), ([255, 0, 0, 255], [0, 0, 255, 255], [255; 4]));
        // multiplied over a grey: red times grey
        let mut r = Raster::new(20, 10);
        for x in 0..20 {
            for y in 0..10 {
                r.set_pixel(x, y, [128, 128, 128, 255]);
            }
        }
        Watermark { blend: BlendMode::Multiply, ..mark() }.lay(&mut r);
        assert_eq!(r.pixel(8, 4), [128, 0, 0, 255]);
        // tiled both ways: every pixel covered, in the picture's period of 4 across
        let mut r = white(20, 10);
        Watermark { tiling: true, ..mark() }.lay(&mut r);
        assert!((0..10).all(|y| (0..20).all(|x| r.pixel(x, y) != [255; 4])));
        assert!((0..20).all(|x| r.pixel(x, 0) == r.pixel((x + 4) % 20, 7)));
        // Reverse: the tiles beside the middle one start with its own last colour
        let mut r = white(20, 10);
        Watermark { tiling: true, mode: TileMethod::Reverse, ..mark() }.lay(&mut r);
        assert_eq!(
            (r.pixel(11, 5), r.pixel(12, 5), r.pixel(15, 5)),
            ([0, 0, 255, 255], [0, 0, 255, 255], [255, 0, 0, 255])
        );
        // Flip mirrors across only; down only, it mirrors down (a picture red on top, blue under)
        let mut r = white(20, 10);
        Watermark { tiling: true, mode: TileMethod::Flip, ..mark() }.lay(&mut r);
        assert_eq!((r.pixel(12, 5), r.pixel(12, 7)), ([0, 0, 255, 255], [0, 0, 255, 255]));
        let turned = WatermarkPicture {
            width: 2,
            height: 4,
            rgba: Arc::new([[255, 0, 0, 255]; 4].into_iter().chain([[0, 0, 255, 255]; 4]).flatten().collect()),
            ..halves()
        };
        let mut r = white(10, 20);
        let down = Watermark { picture: Some(turned), tiling: true, mode: TileMethod::Flip, ..mark() };
        Watermark { direction: TileDirection::Down, ..down.clone() }.lay(&mut r);
        // the middle tile 8..12 down is red then blue; the one under it starts blue
        assert_eq!(
            (r.pixel(5, 8), r.pixel(5, 11), r.pixel(5, 12)),
            ([255, 0, 0, 255], [0, 0, 255, 255], [0, 0, 255, 255])
        );
        assert_eq!(r.pixel(1, 9), [255; 4]);
        // across only: the rows above and below untouched
        let mut r = white(20, 10);
        Watermark { tiling: true, direction: TileDirection::Across, ..mark() }.lay(&mut r);
        assert!((0..20).all(|x| r.pixel(x, 4) != [255; 4] && r.pixel(x, 2) == [255; 4]));
        // laid on a preview half the output's size: the same place at half the size
        let mut r = white(10, 5);
        mark().lay_at(&mut r, (20, 10));
        assert_eq!((r.pixel(4, 2), r.pixel(5, 2), r.pixel(3, 2)), ([255, 0, 0, 255], [0, 0, 255, 255], [255; 4]));
    }

    #[test]
    fn the_tiling_is_kept_as_flags_and_the_watermark_reads_back() {
        let mut w = Watermark { tiling: true, mode: TileMethod::Reverse, direction: TileDirection::Across, ..mark() };
        assert_eq!(w.tiling_flags(), 0x12);
        for (mode, m) in [(TileMethod::Repeat, 0), (TileMethod::Reverse, 0x10), (TileMethod::Flip, 0x20)] {
            for (dir, d) in [(TileDirection::Both, 3), (TileDirection::Across, 2), (TileDirection::Down, 1)] {
                (w.mode, w.direction) = (mode, dir);
                assert_eq!(w.tiling_flags(), m | d);
                let mut back = Watermark::default();
                back.set_tiling_flags(m | d);
                assert_eq!((back.tiling, back.mode, back.direction), (true, mode, dir));
            }
        }
        w.tiling = false;
        assert_eq!(w.tiling_flags(), 0);
        let w = Watermark {
            opacity: 33,
            blend: BlendMode::Screen,
            rotation: -15.0,
            scale: (50.0, 75.0),
            position: (0.25, 0.75),
            apply_cover: false,
            tiling: true,
            mode: TileMethod::Flip,
            direction: TileDirection::Down,
            ..mark()
        };
        let v = w.json();
        assert_eq!(
            (v["opacity"].as_u64(), v["tiling"].as_u64(), v["scalex"].as_f64()),
            (Some(84), Some(0x21), Some(0.5))
        );
        let back = Watermark::from_json(&v, |key, _| (key == "0").then(halves));
        assert_eq!(back, w);
        // a picture whose file is gone: none
        assert_eq!(Watermark::from_json(&v, |_, _| None).picture, None);
    }

    #[test]
    fn the_noise_pattern_keeps_luminance_and_grows_with_its_strength() {
        let grey = |r: &Raster| {
            let mut s = 0.0f32;
            for y in 0..r.height() {
                for x in 0..r.width() {
                    let [a, b, c, _] = r.pixel(x, y).map(f32::from);
                    s += 0.299 * a + 0.587 * b + 0.114 * c;
                }
            }
            s / (r.width() * r.height()) as f32
        };
        let mut base = Raster::new(32, 32);
        for y in 0..32 {
            for x in 0..32 {
                base.set_pixel(x, y, [120, 130, 140, 255]);
            }
        }
        let moved = |strength: u8| {
            let mut r = base.clone();
            Noise { on: true, strength }.apply(&mut r);
            let mut most = 0u8;
            for y in 0..32 {
                for x in 0..32 {
                    let (a, b) = (r.pixel(x, y), base.pixel(x, y));
                    most = most.max((0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0));
                }
            }
            (r, most)
        };
        let (weak, w) = moved(20);
        let (strong, s) = moved(100);
        assert!(w > 0 && s > w && s <= NOISE_MOST.ceil() as u8, "{w} {s}");
        assert!((grey(&strong) - grey(&base)).abs() < 0.6 && (grey(&weak) - grey(&base)).abs() < 0.6);
        // the same each time; off or at nothing, untouched
        assert_eq!(moved(100).0, strong);
        let mut r = base.clone();
        Noise { on: false, strength: 100 }.apply(&mut r);
        Noise { on: true, strength: 0 }.apply(&mut r);
        assert_eq!(r, base);
    }
}
