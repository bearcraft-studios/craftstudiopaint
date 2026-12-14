//! An export's watermark: a picture laid over what goes out, at an opacity and in a blend mode,
//! placed, scaled and turned, alone or tiled across the picture.

use std::sync::Arc;

use craftstudiopaint_engine::blend::layer_over;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::subtool::BlendMode;

/// The watermark's picture: its file's name and its pixels (straight RGBA, `width` x `height`).
#[derive(Clone, Debug)]
pub struct WatermarkPicture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

impl PartialEq for WatermarkPicture {
    /// The same picture read once (compared by its pixels' store, not byte by byte).
    fn eq(&self, other: &WatermarkPicture) -> bool {
        self.name == other.name
            && (self.width, self.height) == (other.width, other.height)
            && Arc::ptr_eq(&self.rgba, &other.rgba)
    }
}

/// How tiles follow one another (the stored commands' "repeat" and "revert"; ours: their names).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TileMode {
    /// Each tile as the picture is.
    #[default]
    Repeat,
    /// Every other tile mirrored, so neighbours meet edge to edge.
    Reverse,
}

/// Which way the tiles run (the stored commands' "horizontal" and "vertical"; ours: both too).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TileDirection {
    #[default]
    Both,
    Horizontal,
    Vertical,
}

pub const TILE_MODES: [(TileMode, &str); 2] = [(TileMode::Repeat, "Repeat"), (TileMode::Reverse, "Reverse")];
pub const TILE_DIRECTIONS: [(TileDirection, &str); 3] = [
    (TileDirection::Both, "Horizontal and vertical"),
    (TileDirection::Horizontal, "Horizontal"),
    (TileDirection::Vertical, "Vertical"),
];

/// The watermark's settings (the stored keys: opacity, the composition, the centre, the scale, the
/// rotation, the tiling; the starting values ours).
#[derive(Clone, Debug, PartialEq)]
pub struct Watermark {
    /// Laid over the export (the Watermark check).
    pub on: bool,
    pub picture: Option<WatermarkPicture>,
    /// Percent, 0..=100 (a whole number, as stored).
    pub opacity: u8,
    pub blend: BlendMode,
    /// Tiled across the picture (the Tiling check), how, and which way.
    pub tiling: bool,
    pub mode: TileMode,
    pub direction: TileDirection,
    /// Degrees, clockwise on the picture.
    pub rotation: f32,
    /// Percent of the picture's own size.
    pub scale: f32,
    /// Where its middle stands: shares of the output's width and height from its top left.
    pub position: (f32, f32),
}

impl Default for Watermark {
    fn default() -> Watermark {
        Watermark {
            on: false,
            picture: None,
            opacity: 100,
            blend: BlendMode::Normal,
            tiling: false,
            mode: TileMode::Repeat,
            direction: TileDirection::Both,
            rotation: 0.0,
            scale: 100.0,
            position: (0.5, 0.5),
        }
    }
}

impl Watermark {
    /// Reset transformation: the turn, the scale and the place back to their start.
    pub fn reset_transform(&mut self) {
        let d = Watermark::default();
        (self.rotation, self.scale, self.position) = (d.rotation, d.scale, d.position);
    }

    /// Whether it lays anything (ticked, with a picture, not fully clear).
    pub fn shows(&self) -> bool {
        self.on && self.opacity > 0 && self.picture.as_ref().is_some_and(|p| p.width > 0 && p.height > 0)
    }

    /// Laid over `r` (premultiplied, the export's picture at its output size).
    pub fn lay(&self, r: &mut Raster) {
        let Some(pic) = self.picture.as_ref().filter(|_| self.shows()) else { return };
        let scale = if self.scale.is_finite() { self.scale } else { 100.0 };
        let k = (scale / 100.0).clamp(0.001, 100.0);
        let (pw, ph) = (pic.width as f32 * k, pic.height as f32 * k);
        let (ow, oh) = (r.width(), r.height());
        let (cx, cy) = (self.position.0 * ow as f32, self.position.1 * oh as f32);
        let turn = if self.rotation.is_finite() { self.rotation } else { 0.0 };
        let (s, c) = turn.to_radians().sin_cos();
        let alpha = f32::from(self.opacity.min(100)) / 100.0;
        let across = self.tiling && self.direction != TileDirection::Vertical;
        let down = self.tiling && self.direction != TileDirection::Horizontal;
        let mirror = self.mode == TileMode::Reverse;
        for y in 0..oh {
            for x in 0..ow {
                // the pixel's middle in the picture's own frame, from its top left
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let mut u = dx * c + dy * s + pw / 2.0;
                let mut v = -dx * s + dy * c + ph / 2.0;
                if across {
                    u = wrap(u, pw, mirror);
                }
                if down {
                    v = wrap(v, ph, mirror);
                }
                if !(0.0..pw).contains(&u) || !(0.0..ph).contains(&v) {
                    continue;
                }
                let [sr, sg, sb, sa] = sample(pic, u / k, v / k);
                if sa <= 0.0 {
                    continue;
                }
                let dst = r.pixel(x, y).map(|b| f32::from(b) / 255.0);
                let out = layer_over(self.blend, dst, [sr, sg, sb], sa * alpha, false);
                r.set_pixel(x, y, out.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
            }
        }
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
/// mixed), as straight colour and its opacity, all 0..1.
fn sample(p: &WatermarkPicture, x: f32, y: f32) -> [f32; 4] {
    let (w, h) = (p.width as i64, p.height as i64);
    let (fx, fy) = (x - 0.5, y - 0.5);
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let at = |ix: i64, iy: i64| {
        let i = (iy.clamp(0, h - 1) * w + ix.clamp(0, w - 1)) as usize * 4;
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
        WatermarkPicture { name: "mark.png".into(), width: 4, height: 2, rgba: Arc::new(rgba) }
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
    fn a_watermark_lies_in_the_middle_at_its_opacity_and_size() {
        let mut r = white(20, 10);
        Watermark { opacity: 50, ..mark() }.lay(&mut r);
        // 4 x 2 in the middle (8..12, 4..6): red over white at half is (255, 128, 128)
        assert_eq!(r.pixel(8, 4), [255, 128, 128, 255]);
        assert_eq!(r.pixel(11, 5), [128, 128, 255, 255]);
        assert_eq!((r.pixel(7, 4), r.pixel(12, 5), r.pixel(9, 3)), ([255; 4], [255; 4], [255; 4]));
        // twice the size: 8 x 4 from (6, 3); off, nothing; no picture, nothing
        let mut r = white(20, 10);
        Watermark { scale: 200.0, ..mark() }.lay(&mut r);
        assert_eq!((r.pixel(6, 3), r.pixel(13, 6), r.pixel(5, 3)), ([255, 0, 0, 255], [0, 0, 255, 255], [255; 4]));
        let mut r = white(20, 10);
        Watermark { on: false, ..mark() }.lay(&mut r);
        Watermark { picture: None, ..mark() }.lay(&mut r);
        assert!((0..20).all(|x| r.pixel(x, 5) == [255; 4]));
    }

    #[test]
    fn a_watermark_moves_turns_blends_and_tiles() {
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
        // mirrored: the tiles beside the middle one start with its own last colour
        let mut r = white(20, 10);
        Watermark { tiling: true, mode: TileMode::Reverse, ..mark() }.lay(&mut r);
        assert_eq!(
            (r.pixel(11, 5), r.pixel(12, 5), r.pixel(15, 5)),
            ([0, 0, 255, 255], [0, 0, 255, 255], [255, 0, 0, 255])
        );
        // across only: the rows above and below untouched
        let mut r = white(20, 10);
        Watermark { tiling: true, direction: TileDirection::Horizontal, ..mark() }.lay(&mut r);
        assert!((0..20).all(|x| r.pixel(x, 4) != [255; 4] && r.pixel(x, 2) == [255; 4]));
        // reset: the turn, scale and place back
        let mut w = Watermark { rotation: 30.0, scale: 50.0, position: (0.1, 0.9), ..mark() };
        w.reset_transform();
        assert_eq!((w.rotation, w.scale, w.position), (0.0, 100.0, (0.5, 0.5)));
    }
}
