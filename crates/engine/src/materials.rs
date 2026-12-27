//! The brush tip pictures and paper textures: our own, drawn here procedurally the first time
//! each is used. Tips are greyscale squares (white = paint) with smaller copies for small dabs;
//! papers are greyscale squares that tile without seams (white = where paint holds).

use std::f32::consts::{PI, TAU};
use std::sync::{Mutex, OnceLock, PoisonError};

/// A tip picture's side, pixels.
pub const TIP_SIZE: usize = 128;
/// The longest side a tip picture is kept at, pixels: ours are smaller, one brought in is scaled down
/// to it.
pub const MOST_TIP_SIDE: usize = 512;
/// The side of a plain paper, pixels.
const PAPER_SIZE: usize = 256;
/// The most pixels a paper's side may have.
pub const MOST_PAPER_SIDE: usize = 4096;

/// The tip pictures, by index (a sub tool's tip lists these).
pub mod tip {
    pub const PENCIL_A: u16 = 0;
    pub const PENCIL_B: u16 = 1;
    pub const PENCIL_C: u16 = 2;
    pub const ROUGH_LINE: u16 = 3;
    pub const FLAT_BRISTLE: u16 = 4;
    pub const SOFT_BLOT: u16 = 5;
    pub const SOFT_BLOT_B: u16 = 6;
    pub const SPLASH_A: u16 = 7;
    pub const SPLASH_B: u16 = 8;
    pub const SPLASH_C: u16 = 9;
    pub const SPLASH_D: u16 = 10;
    pub const BRUSH_PEN_A: u16 = 11;
    pub const BRUSH_PEN_B: u16 = 12;
    pub const DRY_STREAK: u16 = 13;
    pub const INK_SHADE: u16 = 14;
    pub const INK_BLOT: u16 = 15;
    pub const GOUACHE: u16 = 16;
    pub const INKED_NIB: u16 = 17;
    pub const FINE_BRISTLE: u16 = 18;
    pub const OIL_A: u16 = 19;
    pub const OIL_B: u16 = 20;
    pub const STIPPLE: u16 = 21;
    pub const BLENDER_BLOT: u16 = 22;
    pub const CHARCOAL_A: u16 = 23;
    pub const CHARCOAL_B: u16 = 24;
    pub const CHALK: u16 = 25;
    pub const COLOUR_PENCIL: u16 = 26;
    pub const SPATTER_A: u16 = 27;
    pub const SPATTER_B: u16 = 28;
    pub const SPATTER_C: u16 = 29;
    pub const SPATTER_D: u16 = 30;
    pub const SPATTER_E: u16 = 31;
    pub const NOISE: u16 = 32;
    pub const SPRAY_BLEED: u16 = 33;
    pub const BLOTCHES: u16 = 34;
    pub const FIBRE: u16 = 35;
    pub const SPARKLE: u16 = 36;
    pub const SOFT_GLOW: u16 = 37;
    pub const FEATHER: u16 = 38;
    pub const PETAL: u16 = 39;
    pub const LEAF_A: u16 = 40;
    pub const LEAF_B: u16 = 41;
    pub const LEAF_C: u16 = 42;
    pub const GRASS: u16 = 43;
    pub const CLOUD: u16 = 44;
    pub const STONE_A: u16 = 45;
    pub const STONE_B: u16 = 46;
    pub const STONE_C: u16 = 47;
    pub const STONE_D: u16 = 48;
    pub const CRACK: u16 = 49;
    pub const GAUZE: u16 = 50;
    pub const HATCH_ONE: u16 = 51;
    pub const HATCH_FOUR: u16 = 52;
    pub const HATCH_SOFT: u16 = 53;
    pub const SOOT: u16 = 54;
    pub const STAR: u16 = 55;
    pub const DASH: u16 = 56;
    pub const WAVE: u16 = 57;
    pub const JAGGED: u16 = 58;
    pub const FALLEN_A: u16 = 59;
    pub const FALLEN_B: u16 = 60;
    pub const FALLEN_C: u16 = 61;
    pub const GRASS_B: u16 = 62;
    pub const BLEED_HALO: u16 = 63;
    pub const SPLASH_E: u16 = 64;
    pub const FEATHER_B: u16 = 65;
    pub const FEATHER_C: u16 = 66;
    pub const FEATHER_D: u16 = 67;
    pub const PENCIL_SIDE: u16 = 68;
    /// How many there are.
    pub const COUNT: usize = 69;
}

/// The papers, by index.
pub mod paper {
    pub const WATERCOLOUR: u16 = 0;
    pub const ROUGH: u16 = 1;
    pub const FINE_GRAIN: u16 = 2;
    pub const DRAWING: u16 = 3;
    pub const COARSE: u16 = 4;
    pub const SAND: u16 = 5;
    pub const IMPASTO: u16 = 6;
    pub const CLOUD_A: u16 = 7;
    pub const CLOUD_B: u16 = 8;
    pub const CANVAS: u16 = 9;
    pub const COUNT: usize = 10;
}

/// Each tip picture's name, as the interfaces show it.
pub const TIP_NAMES: [&str; tip::COUNT] = [
    "Pencil grain 1",
    "Pencil grain 2",
    "Pencil grain 3",
    "Rough line",
    "Flat bristles",
    "Soft blot",
    "Soft blot 2",
    "Splash 1",
    "Splash 2",
    "Splash 3",
    "Splash 4",
    "Brush pen 1",
    "Brush pen 2",
    "Dry streak",
    "Ink shade",
    "Ink blot",
    "Gouache",
    "Inked nib",
    "Fine bristles",
    "Oil 1",
    "Oil 2",
    "Stipple",
    "Blender blot",
    "Charcoal 1",
    "Charcoal 2",
    "Chalk",
    "Coloured pencil",
    "Spatter 1",
    "Spatter 2",
    "Spatter 3",
    "Spatter 4",
    "Spatter 5",
    "Noise",
    "Spray bleed",
    "Blotches",
    "Fibre",
    "Sparkle",
    "Soft glow",
    "Feather 1",
    "Petal",
    "Leaf 1",
    "Leaf 2",
    "Leaf 3",
    "Grass",
    "Cloud",
    "Stone 1",
    "Stone 2",
    "Stone 3",
    "Stone 4",
    "Crack",
    "Gauze",
    "Hatching",
    "Cross-hatching",
    "Soft hatching",
    "Soot",
    "Star",
    "Dash",
    "Wave",
    "Jagged",
    "Fallen leaf 1",
    "Fallen leaf 2",
    "Fallen leaf 3",
    "Grass 2",
    "Bleed halo",
    "Splash 5",
    "Feather 2",
    "Feather 3",
    "Feather 4",
    "Pencil side",
];

/// Each paper's name.
pub const PAPER_NAMES: [&str; paper::COUNT] = [
    "Watercolour paper",
    "Rough paper",
    "Fine grain",
    "Drawing paper",
    "Coarse",
    "Sand",
    "Impasto",
    "Clouds 1",
    "Clouds 2",
    "Canvas",
];

/// A tip picture and its smaller copies (each half the last, down to one pixel), and for a picture of
/// several tones where between the main and the sub colour each pixel lies, for one of colours of its
/// own those.
#[derive(Debug)]
pub struct TipImage {
    levels: Vec<(usize, Vec<u8>)>,
    /// Each copy laid out for reading rows of pixels, made the first time one is read so.
    fields: Vec<OnceLock<TipField>>,
    tone: Option<Vec<u8>>,
    colours: Option<Vec<u8>>,
    fills: Fills,
    /// Brought in: small dabs of it are read as [`TipImage::finer`] says. Our own pictures were drawn to lay
    /// the measured lines read from their copies alone.
    brought: bool,
}

/// The side of the squares a [`TipField`] knows the least and the most of, pixels.
const FIELD_BLOCK: usize = 8;

/// One size of a tip's picture as 0..1 numbers with a clear pixel all round, and how light and dark each
/// small square of it gets: a dab's rows of pixels are read from it, and a part of a dab where the
/// picture holds nothing (or all of its paint) is known without reading it.
#[derive(Debug)]
pub(crate) struct TipField {
    side: usize,
    px: Vec<f32>,
    /// The least and the most of each square, row by row.
    blocks: Vec<(f32, f32)>,
}

impl TipField {
    fn new(side: usize, pixels: &[u8]) -> TipField {
        let wide = side + 2;
        let mut px = vec![0.0; wide * wide];
        for (to, from) in px.chunks_mut(wide).skip(1).zip(pixels.chunks(side.max(1))) {
            for (o, v) in to.iter_mut().skip(1).zip(from) {
                *o = f32::from(*v) / 255.0;
            }
        }
        let across = wide.div_ceil(FIELD_BLOCK);
        let mut blocks = vec![(1.0f32, 0.0f32); across * across];
        for (y, row) in px.chunks(wide).enumerate() {
            for (x, part) in row.chunks(FIELD_BLOCK).enumerate() {
                if let Some(b) = blocks.get_mut(y / FIELD_BLOCK * across + x) {
                    *b = part.iter().fold(*b, |(lo, hi), v| (lo.min(*v), hi.max(*v)));
                }
            }
        }
        TipField { side, px, blocks }
    }

    /// The picture's side here, pixels.
    pub fn side(&self) -> usize {
        self.side
    }

    /// The numbers row by row, `side + 2` a row, the first and last row and column clear.
    pub fn px(&self) -> &[f32] {
        &self.px
    }

    /// The picture's own pixel at `u`, `v` (0..1 across it; 0 off it).
    pub fn at(&self, u: f32, v: f32) -> f32 {
        let last = (self.side + 1) as f32;
        let place = |t: f32| (t * self.side as f32 + 1.0).clamp(0.0, last) as usize;
        self.px.get(place(v) * (self.side + 2) + place(u)).copied().unwrap_or(0.0)
    }

    /// The least and the most of the pixels from (`x0`, `y0`) to (`x1`, `y1`), both counted in, as
    /// [`TipField::px`] places them: no more than the least, no less than the most.
    pub fn extremes(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> (f32, f32) {
        let across = (self.side + 2).div_ceil(FIELD_BLOCK);
        let rows = self.blocks.chunks(across).take(y1 / FIELD_BLOCK + 1).skip(y0 / FIELD_BLOCK);
        rows.flat_map(|r| r.iter().take(x1 / FIELD_BLOCK + 1).skip(x0 / FIELD_BLOCK))
            .fold((1.0, 0.0), |(lo, hi), b| (b.0.min(lo), b.1.max(hi)))
    }
}

impl TipImage {
    fn with_tone(pixels: Vec<u8>, tone: Option<Vec<u8>>, fills: Fills) -> TipImage {
        let mut t = TipImage { fills, ..TipImage::new(pixels) };
        let n = t.side();
        t.tone = tone.filter(|v| v.len() == n * n);
        t
    }

    fn of(p: TipPicture) -> TipImage {
        let mut t = TipImage { brought: true, ..TipImage::with_tone(p.paint, p.tone, p.fills) };
        let n = t.side();
        t.colours = p.colours.filter(|v| v.len() == n * n * 3);
        t
    }

    /// The full-size picture's side, pixels.
    pub fn side(&self) -> usize {
        self.levels.first().map_or(0, |(n, _)| *n)
    }

    /// How much of its square the picture itself fills.
    pub fn fills(&self) -> Fills {
        self.fills
    }

    /// Where in the square (0..1 across it) the point `u`, `v` of the picture itself (0..1 across the
    /// part it fills) falls, for a ribbon laying it end to end down its height (`down`) or its width, read
    /// from the copy whose pixels are about `footprint` of the square's width each: held off its ends, so
    /// that nothing of the empty square beyond them shows where one picture follows another.
    pub fn end_to_end(&self, u: f32, v: f32, down: bool, footprint: f32) -> (f32, f32) {
        let (w, h) = self.fills.shares();
        let n = self.levels.get(self.level_of(footprint)).map_or(1, |l| l.0.max(1)) as f32;
        let held = |t: f32, share: f32| {
            let off = (if share < 1.0 { 1.0 } else { 0.5 } / (n * share.max(1e-3))).min(0.5);
            t.clamp(off, 1.0 - off)
        };
        let (u, v) = if down { (u, held(v, h)) } else { (held(u, w), v) };
        (0.5 + (u - 0.5) * w, 0.5 + (v - 0.5) * h)
    }

    /// Whether the picture holds its own two tones.
    pub fn has_tone(&self) -> bool {
        self.tone.is_some()
    }

    /// The picture's own tone at `u`, `v` (0..1 across it; bilinear): 0 where its dark parts lie,
    /// painted in the main colour, 1 where its light parts lie, painted in the sub colour; none for
    /// a picture of one colour, painted in the main colour throughout.
    pub fn tone(&self, u: f32, v: f32) -> Option<f32> {
        self.tone.as_ref().map(|px| bilinear(px, self.side(), 1, 0, u, v))
    }

    /// The picture's own colour at `u`, `v` (red, green and blue, 0..1): none for a picture painted in
    /// the drawing colours.
    pub fn colour(&self, u: f32, v: f32) -> Option<[f32; 3]> {
        self.colours.as_ref().map(|px| [0, 1, 2].map(|k| bilinear(px, self.side(), 3, k, u, v)))
    }

    /// The full-size picture's paint, tone and colours one after the other, and how many planes they are:
    /// one of paint alone, two with a tone, five with colours too.
    pub fn all_planes(&self) -> (usize, Vec<u8>) {
        let mut all = self.pixels().to_vec();
        let tone = self.tone.as_deref().unwrap_or_default();
        all.extend_from_slice(tone);
        match (&self.colours, tone.is_empty()) {
            (Some(c), false) => {
                all.extend_from_slice(c);
                (5, all)
            }
            (_, false) => (2, all),
            (_, true) => (1, all),
        }
    }

    /// A picture's paint, row by row (a square of any side).
    fn new(pixels: Vec<u8>) -> TipImage {
        let mut levels = vec![(square_side(pixels.len()).unwrap_or(0), pixels)];
        while let Some((n, px)) = levels.last()
            && *n > 1
        {
            let h = n / 2;
            let mut down = vec![0u8; h * h];
            if n % 2 == 1 {
                let whole: Vec<f32> = px.iter().map(|&p| f32::from(p) / 255.0).collect();
                down = to_bytes(&stretched(&whole, (*n, *n), (h, h)));
            } else {
                for y in 0..h {
                    for x in 0..h {
                        let at = |dx: usize, dy: usize| {
                            u32::from(px.get((2 * y + dy) * n + 2 * x + dx).copied().unwrap_or(0))
                        };
                        if let Some(d) = down.get_mut(y * h + x) {
                            *d = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                        }
                    }
                }
            }
            levels.push((h, down));
        }
        let fields = levels.iter().map(|_| OnceLock::new()).collect();
        TipImage { levels, fields, tone: None, colours: None, fills: Fills::default(), brought: false }
    }

    /// The copy read for pixels that are about `footprint` of the picture's width each.
    fn level_of(&self, footprint: f32) -> usize {
        let want = if footprint.is_finite() && footprint > 0.0 { (1.0 / footprint).max(1.0) } else { f32::MAX };
        let last = self.levels.len().saturating_sub(1);
        self.levels.iter().position(|(n, _)| (*n as f32) <= want * 1.5).unwrap_or(last)
    }

    /// The copy [`TipImage::sample`] reads for `footprint`, laid out for reading rows.
    pub(crate) fn field(&self, footprint: f32) -> Option<&TipField> {
        let k = self.level_of(footprint);
        let (side, px) = self.levels.get(k)?;
        self.fields.get(k).map(|f| f.get_or_init(|| TipField::new(*side, px)))
    }

    /// The whole picture (`whole`), or the smallest copy of it at least `across` pixels wide, laid out for
    /// reading rows: none when even the whole one is narrower, and for one of our own pictures.
    pub(crate) fn finer(&self, across: f32, whole: bool) -> Option<&TipField> {
        if !self.brought {
            return None;
        }
        let k = self.levels.iter().take_while(|(n, _)| *n as f32 >= across).count().checked_sub(1)?;
        let k = if whole { 0 } else { k };
        let (side, px) = self.levels.get(k)?;
        self.fields.get(k).map(|f| f.get_or_init(|| TipField::new(*side, px)))
    }

    /// The picture at `u`, `v` (0..1 across it), read from the copy whose pixels are about
    /// `footprint` of the picture's width each (bilinear; 0 outside).
    pub fn sample(&self, u: f32, v: f32, footprint: f32) -> f32 {
        if !(u.is_finite() && v.is_finite()) || !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
            return 0.0;
        }
        let (n, px) = self.levels.get(self.level_of(footprint)).map_or((0, &[][..]), |(n, p)| (*n, &p[..]));
        if n == 0 {
            return 0.0;
        }
        let (fx, fy) = (u * n as f32 - 0.5, v * n as f32 - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let at = |x: f32, y: f32| -> f32 {
            if x < 0.0 || y < 0.0 || x >= n as f32 || y >= n as f32 {
                return 0.0;
            }
            px.get(y as usize * n + x as usize).map_or(0.0, |&p| f32::from(p) / 255.0)
        };
        let top = at(x0, y0) + (at(x0 + 1.0, y0) - at(x0, y0)) * tx;
        let bottom = at(x0, y0 + 1.0) + (at(x0 + 1.0, y0 + 1.0) - at(x0, y0 + 1.0)) * tx;
        top + (bottom - top) * ty
    }

    /// The full-size picture, row by row.
    pub fn pixels(&self) -> &[u8] {
        self.levels.first().map_or(&[], |(_, p)| &p[..])
    }
}

/// The side of a square of `len` pixels: none when they make no square.
fn square_side(len: usize) -> Option<usize> {
    let side = (len as f64).sqrt().round() as usize;
    (side > 0 && side * side == len).then_some(side)
}

/// Part `k` of `step` of the pixels of a square of side `n`, at `u`, `v` (0..1 across it).
fn bilinear(px: &[u8], n: usize, step: usize, k: usize, u: f32, v: f32) -> f32 {
    if n == 0 {
        return 0.0;
    }
    let place = |t: f32| {
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.5 };
        (t * n as f32 - 0.5).clamp(0.0, (n - 1) as f32)
    };
    let (fx, fy) = (place(u), place(v));
    let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(n - 1), (y0 + 1).min(n - 1));
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let at = |x: usize, y: usize| px.get((y * n + x) * step + k).map_or(0.0, |&p| f32::from(p) / 255.0);
    let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * tx;
    let bottom = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * tx;
    top + (bottom - top) * ty
}

/// A paper texture that tiles: its own width and height, and how many canvas pixels its width covers
/// at 100 % (a paper known only by a smaller picture of it covers more than it has).
#[derive(Debug)]
pub struct PaperImage {
    size: (usize, usize),
    across: f32,
    pixels: Vec<u8>,
    /// The picture's mean value, 0..1.
    mean: f32,
}

impl PaperImage {
    /// A square paper from its pixels, row by row: none unless they make a square.
    pub fn new(pixels: Vec<u8>) -> Option<PaperImage> {
        let side = square_side(pixels.len()).filter(|n| *n <= MOST_PAPER_SIDE)?;
        Some(PaperImage::made((side, side), side as f32, pixels))
    }

    fn of(p: PaperPicture) -> PaperImage {
        PaperImage::made((p.width, p.height), p.across, p.pixels)
    }

    fn made(size: (usize, usize), across: f32, pixels: Vec<u8>) -> PaperImage {
        let sum: u64 = pixels.iter().map(|&p| u64::from(p)).sum();
        let mean = sum as f64 / pixels.len().max(1) as f64 / 255.0;
        PaperImage { size, across, pixels, mean: mean as f32 }
    }

    /// The picture's mean value, 0..1: what an emphasised texture is drawn apart about.
    pub fn mean(&self) -> f32 {
        self.mean
    }

    /// The paper's width and height, pixels.
    pub fn size(&self) -> (usize, usize) {
        self.size
    }

    /// How many canvas pixels its width covers at 100 %.
    pub fn across(&self) -> f32 {
        self.across
    }

    /// The paper at (`x`, `y`), canvas pixels at 100 %, wrapping round, bilinear.
    pub fn sample(&self, x: f32, y: f32) -> f32 {
        if !(x.is_finite() && y.is_finite()) {
            return 1.0;
        }
        let (w, h) = (self.size.0 as i64, self.size.1 as i64);
        if w == 0 || h == 0 {
            return 1.0;
        }
        let k = w as f32 / self.across;
        let (fx, fy) = (x * k - 0.5, y * k - 0.5);
        let (x0, y0) = (whole_under(fx), whole_under(fy));
        let (tx, ty) = (fx - x0, fy - y0);
        let at = |x: i64, y: i64| -> f32 {
            let i = (y.rem_euclid(h) * w + x.rem_euclid(w)) as usize;
            self.pixels.get(i).map_or(1.0, |&p| f32::from(p) / 255.0)
        };
        let (ix, iy) = (x0 as i64, y0 as i64);
        let top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * tx;
        let bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * tx;
        top + (bottom - top) * ty
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

/// `v.floor()`, without the library call it is on processors without its own instruction.
#[inline]
fn whole_under(v: f32) -> f32 {
    if v.abs() >= 8_388_608.0 {
        // (it has no part of a whole left)
        return v;
    }
    let t = v as i32 as f32;
    if t > v { t - 1.0 } else { t }
}

static TIPS: [OnceLock<TipImage>; tip::COUNT] = [const { OnceLock::new() }; tip::COUNT];
static PAPERS: [OnceLock<PaperImage>; paper::COUNT] = [const { OnceLock::new() }; paper::COUNT];

/// Tip picture `id`, drawn the first time it is asked for (none past the last); a picture brought
/// in with a sub tool file from [`ADDED`] on.
pub fn tip_image(id: u16) -> Option<&'static TipImage> {
    if id >= ADDED {
        return made(&ADDED_TIPS, id);
    }
    let slot = TIPS.get(usize::from(id))?;
    Some(slot.get_or_init(|| TipImage::with_tone(draw_tip(id), draw_tone(id), drawn_fills(id))))
}

/// Paper `id`, drawn the first time it is asked for (from [`ADDED`] on: one brought in).
pub fn paper_image(id: u16) -> Option<&'static PaperImage> {
    if id >= ADDED {
        return made(&ADDED_PAPERS, id);
    }
    let slot = PAPERS.get(usize::from(id))?;
    Some(slot.get_or_init(|| {
        let (side, pixels) = draw_paper(id);
        PaperImage::made((side, side), side as f32, pixels)
    }))
}

// ---- pictures brought in with sub tool files ----

/// The first number of a tip picture or paper brought in with a sub tool file (ours come first).
pub const ADDED: u16 = 0x8000;
/// The most pictures of each kind brought in while the app runs.
const MOST_ADDED: usize = 4096;

/// How much of a tip picture's square its own frame fills, across and down, in thousandths (the longer
/// side all of it): a ribbon lays the frame end to end, whatever lies empty beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fills {
    across: u16,
    down: u16,
}

impl Default for Fills {
    fn default() -> Fills {
        Fills { across: 1000, down: 1000 }
    }
}

impl Fills {
    /// Of a picture `width` times as wide as it is tall (a square of anything that is no such number).
    pub fn wide(width: f32) -> Fills {
        if !(width.is_finite() && width > 0.0) {
            return Fills::default();
        }
        let part = |share: f32| (share * 1000.0).round().clamp(1.0, 1000.0) as u16;
        Fills { across: part(width), down: part(1.0 / width) }
    }

    fn of(w: usize, h: usize) -> Fills {
        Fills::wide(w as f32 / h.max(1) as f32)
    }

    /// Its width over its height; none for a square.
    pub fn width(self) -> Option<f32> {
        (self != Fills::default()).then(|| f32::from(self.across) / f32::from(self.down.max(1)))
    }

    /// The shares of the square it fills, across and down.
    pub fn shares(self) -> (f32, f32) {
        (f32::from(self.across) / 1000.0, f32::from(self.down) / 1000.0)
    }
}

/// A tip picture to bring in: a square of paint (255 = all of it); for one of several tones where
/// between the main colour (0) and the sub colour (255) each pixel lies; for one with colours of its
/// own those (red, green, blue).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TipPicture {
    pub side: usize,
    pub paint: Vec<u8>,
    pub tone: Option<Vec<u8>>,
    pub colours: Option<Vec<u8>>,
    pub fills: Fills,
}

/// A paper to bring in, row by row, 255 where paint holds, and how many canvas pixels its width covers
/// at 100 %.
#[derive(Clone, Debug, PartialEq)]
pub struct PaperPicture {
    pub width: usize,
    pub height: usize,
    pub across: f32,
    pub pixels: Vec<u8>,
}

/// A visible pixel this light (of 255) or lighter makes a picture one of several tones.
const LIGHT: u32 = 30;
/// A visible pixel whose red, green and blue differ by this much or more makes it one of colours.
const COLOURED: u8 = 24;

/// How light a colour (red, green, blue) is: a coloured picture's tone where only two colours are laid.
pub fn luma([r, g, b]: [u8; 3]) -> u8 {
    ((299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000) as u8
}

impl TipPicture {
    /// One of paint alone: none unless it makes a square of at most [`MOST_TIP_SIDE`].
    pub fn plain(paint: Vec<u8>) -> Option<TipPicture> {
        let side = square_side(paint.len()).filter(|n| *n <= MOST_TIP_SIDE)?;
        Some(TipPicture { side, paint, tone: None, colours: None, fills: Fills::default() })
    }

    /// A picture of paint alone (`w` x `h`, 255 = all of it), fitted into the square with its sides in
    /// proportion: a small one each pixel a block, a large one scaled down.
    pub fn from_paint(w: usize, h: usize, paint: &[u8]) -> TipPicture {
        let side = tip_side(w.max(h));
        let src: Vec<f32> = paint.iter().map(|&p| f32::from(p) / 255.0).collect();
        let paint = to_bytes(&fitted(&src, w, h, side));
        TipPicture { side, paint, tone: None, colours: None, fills: Fills::of(w, h) }
    }

    /// A picture's straight RGBA pixels as a sub tool file's materials have them: the paint is where it
    /// is opaque, its dark parts the main colour's and its light parts the sub colour's (measured: a
    /// tip drawn light on clear paints in the sub colour), one of colours keeps its own.
    pub fn from_rgba(w: usize, h: usize, rgba: &[u8]) -> TipPicture {
        let px = rgba.as_chunks::<4>().0;
        let seen = || px.iter().take(w * h).filter(|p| p[3] > 20);
        let coloured = seen().any(|p| p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]) >= COLOURED);
        let toned = coloured || seen().any(|p| u32::from(luma([p[0], p[1], p[2]])) >= LIGHT);
        let side = tip_side(w.max(h));
        let part = |of: &dyn Fn(&[u8; 4]) -> f32| {
            let src: Vec<f32> = px.iter().take(w * h).map(of).collect();
            fitted(&src, w, h, side)
        };
        let alpha = |p: &[u8; 4]| f32::from(p[3]) / 255.0;
        let paint = part(&alpha);
        // (a part of a pixel's paint weighs its colour: a clear pixel's says nothing)
        let share = |v: Vec<f32>| -> Vec<u8> {
            to_bytes(&v.iter().zip(&paint).map(|(v, a)| if *a > 0.0 { v / a } else { 0.0 }).collect::<Vec<_>>())
        };
        let colours: Option<Vec<u8>> = coloured.then(|| {
            let planes =
                [0usize, 1, 2].map(|k| share(part(&|p| alpha(p) * f32::from(p.get(k).copied().unwrap_or(0)) / 255.0)));
            let [r, g, b] = &planes;
            r.iter().zip(g).zip(b).flat_map(|((r, g), b)| [*r, *g, *b]).collect()
        });
        let tone = match &colours {
            Some(c) => Some(c.as_chunks::<3>().0.iter().map(|p| luma(*p)).collect()),
            None => toned.then(|| share(part(&|p| alpha(p) * f32::from(luma([p[0], p[1], p[2]])) / 255.0))),
        };
        TipPicture { side, paint: to_bytes(&paint), tone, colours, fills: Fills::of(w, h) }
    }

    /// From its paint, tone and colours one after the other, as [`TipImage::all_planes`] gives them (one
    /// plane, two, or five).
    pub fn from_planes(planes: usize, all: Vec<u8>) -> Option<TipPicture> {
        let side = square_side(all.len().checked_div(planes)?)?;
        let mut p = TipPicture {
            side,
            paint: Vec::new(),
            tone: (planes >= 2).then(Vec::new),
            colours: (planes >= 5).then(Vec::new),
            fills: Fills::default(),
        };
        p.put(all);
        p.is_whole().then_some(p)
    }

    fn is_whole(&self) -> bool {
        let n = self.side * self.side;
        self.side > 0
            && self.side <= MOST_TIP_SIDE
            && self.paint.len() == n
            && self.tone.as_ref().is_none_or(|t| t.len() == n)
            && self.colours.as_ref().is_none_or(|c| c.len() == n * 3)
    }
}

impl PaperPicture {
    /// A picture of how far paint holds (`w` x `h`), scaled down when it is larger than a paper is kept.
    fn of(w: usize, h: usize, held: &[f32]) -> PaperPicture {
        let most = w.max(h);
        let (nw, nh) = if most > KEPT_PAPER_SIDE {
            let to = |v: usize| (v * KEPT_PAPER_SIDE).div_ceil(most).max(1);
            (to(w), to(h))
        } else {
            (w, h)
        };
        let pixels = if (nw, nh) == (w, h) { to_bytes(held) } else { to_bytes(&stretched(held, (w, h), (nw, nh))) };
        PaperPicture { width: nw, height: nh, across: w as f32, pixels }
    }

    /// From a brush file's pattern (`w` x `h` RGBA pixels): paint holds where it is light or clear, less
    /// where it is dark and opaque.
    pub fn from_pattern(w: usize, h: usize, rgba: &[u8]) -> PaperPicture {
        let held: Vec<f32> = coverage(w, h, rgba).into_iter().map(|c| 1.0 - c).collect();
        PaperPicture::of(w, h, &held)
    }

    /// From a sub tool file's material picture (drawn dark on clear): paint holds where it is dark and
    /// opaque, none where it is clear (measured: the papers' strokes follow the pictures' opaque parts).
    pub fn from_material(w: usize, h: usize, rgba: &[u8]) -> PaperPicture {
        PaperPicture::of(w, h, &coverage(w, h, rgba))
    }

    fn is_whole(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.width.max(self.height) <= MOST_PAPER_SIDE
            && self.pixels.len() == self.width * self.height
            && self.across.is_finite()
            && self.across >= 1.0
    }
}

/// The longest side a brush file's pattern is kept at.
const KEPT_PAPER_SIDE: usize = 2048;

/// The side a tip picture brought in is kept at: its own longer side up to the most kept, a small one's
/// a whole number of times it, so that its pixels stay the crisp blocks they are.
fn tip_side(longest: usize) -> usize {
    match longest {
        0 => 1,
        n if n >= TIP_SIZE => n.min(MOST_TIP_SIDE),
        n => n * TIP_SIZE.div_ceil(n),
    }
}

/// A picture brought in: what it was made from until it is first asked for, then its image (kept for as
/// long as the app runs, as our own pictures are); its name; its pixels' fingerprint (the same picture
/// brought in again takes the same number).
struct Added<P, T: 'static> {
    from: Option<Packed<P>>,
    image: Option<&'static T>,
    make: fn(P) -> T,
    name: String,
    print: u64,
}

/// A picture nobody has asked for yet, its pixels packed: of hundreds of brushes brought in few are
/// drawn with.
struct Packed<P> {
    /// The picture without its pixels.
    bare: P,
    pixels: Vec<u8>,
}

/// A picture whose pixels can be taken out of it and put back.
trait Pixels {
    fn take(&mut self) -> Vec<u8>;
    /// Its pixels back, as `take` gave them.
    fn put(&mut self, pixels: Vec<u8>);
}

impl Pixels for TipPicture {
    fn take(&mut self) -> Vec<u8> {
        let mut all = std::mem::take(&mut self.paint);
        for part in [&mut self.tone, &mut self.colours].into_iter().flatten() {
            all.append(part);
        }
        all
    }

    fn put(&mut self, mut pixels: Vec<u8>) {
        let n = self.side * self.side;
        for (part, len) in [(&mut self.colours, n * 3), (&mut self.tone, n)] {
            if let Some(p) = part {
                *p = pixels.split_off(pixels.len().saturating_sub(len));
            }
        }
        self.paint = pixels;
    }
}

impl Pixels for PaperPicture {
    fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.pixels)
    }

    fn put(&mut self, pixels: Vec<u8>) {
        self.pixels = pixels;
    }
}

impl<P: Pixels> Packed<P> {
    fn of(mut p: P) -> Packed<P> {
        let pixels = miniz_oxide::deflate::compress_to_vec(&p.take(), 1);
        Packed { bare: p, pixels }
    }

    fn whole(self) -> P {
        let mut p = self.bare;
        p.put(miniz_oxide::inflate::decompress_to_vec(&self.pixels).unwrap_or_default());
        p
    }
}

static ADDED_TIPS: Mutex<Vec<Added<TipPicture, TipImage>>> = Mutex::new(Vec::new());
static ADDED_PAPERS: Mutex<Vec<Added<PaperPicture, PaperImage>>> = Mutex::new(Vec::new());

/// The image of picture `id` of those brought in, made now when it is asked for the first time.
fn made<P: Pixels, T>(list: &Mutex<Vec<Added<P, T>>>, id: u16) -> Option<&'static T> {
    let mut list = list.lock().unwrap_or_else(PoisonError::into_inner);
    let a = list.get_mut(usize::from(id.checked_sub(ADDED)?))?;
    if a.image.is_none() {
        let image = (a.make)(a.from.take()?.whole());
        a.image = Some(Box::leak(Box::new(image)));
    }
    a.image
}

fn name_of<P, T>(list: &Mutex<Vec<Added<P, T>>>, id: u16) -> Option<String> {
    let list = list.lock().unwrap_or_else(PoisonError::into_inner);
    list.get(usize::from(id.checked_sub(ADDED)?)).map(|a| a.name.clone())
}

/// A fingerprint of `parts` (FNV-1a), each told apart from the next.
fn fingerprint(parts: &[&[u8]]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for p in parts {
        for b in (p.len() as u64).to_le_bytes().iter().chain(p.iter()) {
            h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

fn add<P: Pixels, T>(list: &Mutex<Vec<Added<P, T>>>, from: P, print: u64, name: &str, make: fn(P) -> T) -> Option<u16> {
    let mut list = list.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(i) = list.iter().position(|a| a.print == print) {
        return u16::try_from(i).ok().map(|i| ADDED + i);
    }
    if list.len() >= MOST_ADDED {
        return None;
    }
    let name = name.chars().filter(|c| !c.is_control()).take(64).collect();
    list.push(Added { from: Some(Packed::of(from)), image: None, make, name, print });
    u16::try_from(list.len() - 1).ok().map(|i| ADDED + i)
}

/// A tip picture of paint alone brought in (a square of coverage, 255 = paint): its number, the same one
/// for the same picture (none when there are too many).
pub fn add_tip(pixels: Vec<u8>, name: &str) -> Option<u16> {
    add_tip_picture(TipPicture::plain(pixels)?, name)
}

/// A tip picture brought in, with its tones or colours: its number.
pub fn add_tip_picture(p: TipPicture, name: &str) -> Option<u16> {
    if !p.is_whole() {
        return None;
    }
    let none: &[u8] = &[];
    let shape = p.fills.width().map_or([0; 4], f32::to_le_bytes);
    let print =
        fingerprint(&[&p.paint, p.tone.as_deref().unwrap_or(none), p.colours.as_deref().unwrap_or(none), &shape]);
    add(&ADDED_TIPS, p, print, name, TipImage::of)
}

/// A square paper brought in (any side up to [`MOST_PAPER_SIDE`], row by row, 255 where paint holds),
/// a canvas pixel each at 100 %: its number.
pub fn add_paper(pixels: Vec<u8>, name: &str) -> Option<u16> {
    let side = square_side(pixels.len())?;
    add_paper_picture(PaperPicture { width: side, height: side, across: side as f32, pixels }, name)
}

/// A paper of any width and height brought in: its number.
pub fn add_paper_picture(p: PaperPicture, name: &str) -> Option<u16> {
    if !p.is_whole() {
        return None;
    }
    let print = fingerprint(&[&p.pixels, &p.width.to_le_bytes(), &p.across.to_le_bytes()]);
    add(&ADDED_PAPERS, p, print, name, PaperImage::of)
}

/// The papers brought in so far: their numbers and names, in the order they came.
pub fn added_papers() -> Vec<(u16, String)> {
    let list = ADDED_PAPERS.lock().unwrap_or_else(PoisonError::into_inner);
    list.iter().enumerate().filter_map(|(i, a)| Some((ADDED + u16::try_from(i).ok()?, a.name.clone()))).collect()
}

/// A tip picture's name: ours, or the one it was brought in with.
pub fn tip_name(id: u16) -> String {
    if id >= ADDED {
        return name_of(&ADDED_TIPS, id).unwrap_or_default();
    }
    TIP_NAMES.get(usize::from(id)).map(|n| (*n).to_owned()).unwrap_or_default()
}

/// A paper's name: ours, or the one it was brought in with.
pub fn paper_name(id: u16) -> String {
    if id >= ADDED {
        return name_of(&ADDED_PAPERS, id).unwrap_or_default();
    }
    PAPER_NAMES.get(usize::from(id)).map(|n| (*n).to_owned()).unwrap_or_default()
}

/// Straight RGBA pixels (`w` × `h`, rows from the top) as a coverage: opaque dark is paint, light
/// or clear is none (a tip drawn black on clear, or dark on white, reads the same).
fn coverage(w: usize, h: usize, rgba: &[u8]) -> Vec<f32> {
    (0..w * h)
        .map(|i| match rgba.get(i * 4..i * 4 + 4) {
            Some(&[r, g, b, a]) => {
                let luma = (0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)) / 255.0;
                f32::from(a) / 255.0 * (1.0 - luma)
            }
            _ => 0.0,
        })
        .collect()
}

/// `src` (`w` × `h`) fitted whole into a square of side `n`, its sides in proportion, centred; each
/// pixel the mean of what it covers (outside the picture counts as nothing).
fn fitted(src: &[f32], w: usize, h: usize, n: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; n * n];
    if w == 0 || h == 0 || n == 0 {
        return out;
    }
    let step = w.max(h) as f32 / n as f32;
    let (sx, sy) = (step, step);
    // (whole pixels, so that a picture kept at its own size stays crisp)
    let (ox, oy) = (((n as f32 - w as f32 / sx) / 2.0).floor(), ((n as f32 - h as f32 / sy) / 2.0).floor());
    for y in 0..n {
        for x in 0..n {
            // the source rectangle this pixel covers
            let (x0, x1) = ((x as f32 - ox) * sx, (x as f32 + 1.0 - ox) * sx);
            let (y0, y1) = ((y as f32 - oy) * sy, (y as f32 + 1.0 - oy) * sy);
            let mut sum = 0.0f32;
            let mut yy = y0.floor().max(0.0);
            while yy < y1.min(h as f32) {
                let hy = (yy + 1.0).min(y1) - yy.max(y0);
                let mut xx = x0.floor().max(0.0);
                while xx < x1.min(w as f32) {
                    let wx = (xx + 1.0).min(x1) - xx.max(x0);
                    sum += src.get(yy as usize * w + xx as usize).copied().unwrap_or(0.0) * (wx * hy).max(0.0);
                    xx += 1.0;
                }
                yy += 1.0;
            }
            if let Some(o) = out.get_mut(y * n + x) {
                *o = sum / (sx * sy).max(1e-6);
            }
        }
    }
    out
}

fn to_bytes(v: &[f32]) -> Vec<u8> {
    v.iter().map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8).collect()
}

/// `src` (`w` x `h`) as a picture of another size, stretched over it, each pixel the mean of what it
/// covers.
fn stretched(src: &[f32], (w, h): (usize, usize), (nw, nh): (usize, usize)) -> Vec<f32> {
    // the pixels of `from` each of `to` covers, and how much of each
    let shares = |from: usize, to: usize| -> Vec<Vec<(usize, f32)>> {
        let step = from as f32 / to.max(1) as f32;
        (0..to)
            .map(|i| {
                let (a, b) = (i as f32 * step, (i as f32 + 1.0) * step);
                (a.floor() as usize..(b.ceil() as usize).min(from))
                    .map(|k| (k, (((k + 1) as f32).min(b) - (k as f32).max(a)).max(0.0) / step))
                    .collect()
            })
            .collect()
    };
    let (across, down) = (shares(w, nw), shares(h, nh));
    let mut out = Vec::with_capacity(nw * nh);
    for ys in &down {
        for xs in &across {
            let row = |y: usize| xs.iter().map(|(x, s)| src.get(y * w + x).copied().unwrap_or(0.0) * s).sum::<f32>();
            out.push(ys.iter().map(|(y, s)| row(*y) * s).sum());
        }
    }
    out
}

// ---- drawing the tips ----

/// The crack's square's side, pixels: a big brush lays its thin strip.
const CRACK_SIDE: usize = 4 * TIP_SIZE;

/// The frames of our own pictures that lie along a line: upright strips, the line running down them, as
/// wide for their height as the ones they stand for (measured); the rest square.
fn drawn_fills(id: u16) -> Fills {
    match id {
        tip::CRACK => Fills::wide(0.183),
        tip::DASH => Fills::wide(0.31),
        tip::WAVE => Fills::wide(0.39),
        tip::JAGGED => Fills::wide(0.625),
        _ => Fills::default(),
    }
}

/// [`field`] within the frame of `id` alone (0..1 across it and down it), nothing beside it.
fn strip(id: u16, n: usize, f: impl Fn(f32, f32) -> f32) -> Vec<u8> {
    let (w, h) = drawn_fills(id).shares();
    field(n, |x, y| {
        let (x, y) = (0.5 + (x - 0.5) / w, 0.5 + (y - 0.5) / h);
        if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) { f(x, y) } else { 0.0 }
    })
}

fn draw_tip(id: u16) -> Vec<u8> {
    use tip::*;
    match id {
        PENCIL_B => pencil_lead(),
        PENCIL_A | PENCIL_C => {
            // nearly solid with a faint grain, the rim soft from 0.6 of the way out: the paper over it
            // gives the grain (measured: the pictures solid through their middle third; the pencil's
            // line through its rough paper 0.77 at its middle and 3.68 summed across, no holes)
            let seed = 11 + u32::from(id) * 13;
            field(TIP_SIZE, |x, y| {
                let edge = smooth((1.0 - radius(x, y)) * 2.5);
                let n = fbm(x * 14.0, y * 14.0, 14, 3, seed);
                edge * (0.9 + 0.1 * contrast(n, 2.2))
            })
        }
        PENCIL_SIDE => pencil_side(),
        ROUGH_LINE => field(TIP_SIZE, |x, y| {
            // a line down the middle, its edges and its paint uneven, the foot meeting the head
            let edge = |seed: u32| 0.3 + (fbm(0.5, y * 14.0, 14, 3, seed) - 0.5) * 0.3;
            let inside = if x < 0.5 { edge(19) - (0.5 - x) } else { edge(23) - (x - 0.5) };
            smooth(inside * 16.0) * (0.7 + 0.3 * fbm(x * 20.0, y * 20.0, 20, 2, 3))
        }),
        FINE_BRISTLE => field(TIP_SIZE, |x, y| {
            // an upright oval 0.72 as wide as tall, solid to half way out, its rim soft, faint hairs
            // down it (measured: the fine gouache's picture 52 x 72, solid inside, a mean of 0.5 over
            // its frame)
            let (dx, dy) = ((x - 0.5) * 2.0 / 0.72, (y - 0.5) * 2.0);
            let e = (dx * dx + dy * dy).sqrt() + (fbm(x * 6.0, y * 6.0, 6, 3, 9) - 0.5) * 0.12;
            let hairs = 0.88 + 0.12 * (x * 24.0 + fbm(x * 6.0, y * 2.0, 6, 2, 9) * 5.0).sin();
            smooth((1.0 - e) * 3.0) * hairs
        }),
        FLAT_BRISTLE | OIL_A | OIL_B => {
            let (hairs, seed) = match id {
                FLAT_BRISTLE => (48.0, 5),
                OIL_A => (36.0, 21),
                _ => (60.0, 27),
            };
            field(TIP_SIZE, |x, y| {
                let across = (x - 0.5).abs() * 2.0;
                let along = (y - 0.5).abs() * 2.0;
                let wobble = fbm(x * 6.0, y * 2.0, 6, 2, seed) * 5.0;
                let h = 0.5 + 0.5 * (x * hairs + wobble).sin();
                let body = smooth((1.0 - across) * 4.0) * smooth((1.0 - along) * 2.0);
                body * (0.3 + 0.7 * h)
            })
        }
        SOFT_BLOT => {
            // solid to a third of the way out, then a long soft fall to nothing at 0.9 (measured: the soft
            // bloom's picture 0.85 inside, 0.56 at half way, 0.14 at 0.7, a mean of 0.30)
            field(TIP_SIZE, |x, y| {
                let n = fbm(x * 4.0, y * 4.0, 4, 4, 46);
                0.85 * smooth((0.95 - radius(x, y) - (n - 0.5) * 0.6) * 1.8) * (0.85 + 0.3 * n)
            })
        }
        BLEED_HALO => {
            // full and soft far out, falling late (measured: the bleeding ink's second picture 0.85
            // inside, 0.57 at 0.7 of its reach, 0.32 at 0.8, nothing past 0.95; its reach fitted to the
            // measured stroke, the second brush covering it nearly to its rim: 1.4 times as far)
            field(TIP_SIZE, |x, y| {
                let n = fbm(x * 4.0, y * 4.0, 4, 4, 113);
                let r = radius(x, y);
                let reach = r / 1.4;
                let fall = smooth((1.04 - reach - (n - 0.5) * 0.2) * 2.5) * smooth((1.0 - r) * 8.0);
                0.9 * (1.0 - 0.3 * reach) * fall * (0.85 + 0.3 * n)
            })
        }
        SOFT_BLOT_B | BLENDER_BLOT => {
            let seed = 41 + u32::from(id);
            field(TIP_SIZE, |x, y| {
                let n = fbm(x * 4.0, y * 4.0, 4, 4, seed);
                let r = radius(x, y) + (n - 0.5) * 0.4;
                smooth((1.0 - r) * 1.8) * (0.75 + 0.25 * n)
            })
        }
        // the splatter wash's pictures (measured: three pale clouds of paint and one splash of drops,
        // the second brush a dense cloud; each one's share of its square holding paint, the paint's
        // spread there, its width over its height and how its paint falls from its middle)
        SPLASH_A => wash(&Wash {
            seed: 301,
            wide: 0.77,
            share: 0.45,
            spread: [0.024, 0.043, 0.086, 0.192, 0.314, 0.404, 0.545, 0.694],
            middle: 0.7,
            rings: 0.5,
        }),
        SPLASH_B => {
            // drops of every size round a crowded middle, their insides solid
            let drops = scatter_points(52, 70);
            let raw: Vec<f32> = (0..TIP_SIZE * TIP_SIZE)
                .map(|i| {
                    let (x, y) = (
                        ((i % TIP_SIZE) as f32 + 0.5) / TIP_SIZE as f32,
                        ((i / TIP_SIZE) as f32 + 0.5) / TIP_SIZE as f32,
                    );
                    drops.iter().enumerate().fold(0.0f32, |acc, (k, &(cx, cy, r))| {
                        let r = r * if k % 9 == 0 { 1.9 } else { 0.55 };
                        let (cx, cy) = (0.5 + (cx - 0.5) * 1.15, 0.53 + (cy - 0.5) * 1.15);
                        // ranked by how deep inside a drop the pixel lies
                        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() / r;
                        acc.max(1.0 - d)
                    })
                })
                .collect();
            spread_inside(&raw, 0.108, &[0.024, 0.067, 0.2, 0.51, 1.0, 1.0, 1.0, 1.0])
        }
        SPLASH_C => wash(&Wash {
            seed: 307,
            wide: 1.0,
            share: 0.58,
            spread: [0.024, 0.067, 0.149, 0.329, 0.596, 0.69, 0.831, 0.953],
            middle: 1.0,
            rings: 0.2,
        }),
        SPLASH_D => wash(&Wash {
            seed: 311,
            wide: 1.3,
            share: 0.445,
            spread: [0.024, 0.047, 0.09, 0.157, 0.235, 0.31, 0.424, 0.631],
            middle: 0.0,
            rings: 0.7,
        }),
        SPLASH_E => wash(&Wash {
            seed: 313,
            wide: 1.23,
            share: 0.344,
            spread: [0.024, 0.18, 0.337, 0.463, 0.58, 0.663, 0.804, 0.949],
            middle: 0.8,
            rings: 0.0,
        }),
        BRUSH_PEN_A | BRUSH_PEN_B => {
            let seed = 61 + u32::from(id);
            field(TIP_SIZE, move |x, y| {
                // a drop shape, round at the bottom and pointed at the top, with fine hairs
                let (dx, dy) = (x - 0.5, y - 0.55);
                let w = 0.42 * (1.0 - (-dy * 1.6).max(0.0)).max(0.0);
                let inside = 1.0 - dx.abs() / w.max(1e-3);
                let bottom = 1.0 - (dy / 0.4).max(0.0);
                let hairs = 0.8 + 0.2 * (x * 70.0 + fbm(x * 8.0, y * 3.0, 8, 2, seed) * 4.0).sin();
                smooth(inside * 4.0) * smooth(bottom * 4.0) * hairs
            })
        }
        DRY_STREAK => field(TIP_SIZE, |x, y| {
            // a flat oval 0.64 as tall as wide, its rim soft over the last quarter, faint streaks along
            // it (measured: the dry-brush ink's picture 190 x 121, 0.65 in its middle third, 0.56-0.74;
            // its line at 59 px 33 px across, 29.3 summed). The streaks lay 0.93 of that (fitted: its
            // lines pressed at 0.75 down to 0.25 laid 1.01 to 1.18 times the measured ink at the
            // thumbnail's 0.65, its paper taking a fixed share off each of its many dabs)
            let (dx, dy) = ((x - 0.5) * 2.0, (y - 0.5) * 2.0 / 0.637);
            let r = (dx * dx + dy * dy).sqrt();
            let streaks = 0.93 * (0.45 + 0.4 * contrast(fbm(x * 3.0, y * 40.0, 3, 3, 71), 1.5));
            smooth((1.0 - r) * 4.0) * streaks.clamp(0.0, 1.0)
        }),
        INK_SHADE => field(TIP_SIZE, |x, y| {
            let edge = smooth((1.0 - radius(x, y) - (fbm(x * 6.0, y * 6.0, 6, 3, 73) - 0.5) * 0.3) * 5.0);
            edge * (0.35 + 0.65 * x)
        }),
        INK_BLOT => field(TIP_SIZE, |x, y| {
            // a mottled blot, its rim ragged and soft, a little above its middle (measured: the
            // bleeding ink's picture 0.87 inside, its rim falling over the last quarter of its
            // radius; its band's edges falling over 12-20 px, the band 4 px above the line)
            let n = fbm(x * 5.0, y * 5.0, 5, 4, 79);
            let mottle = 0.72 + 0.3 * fbm(x * 12.0, y * 12.0, 12, 2, 81);
            mottle * smooth((0.88 - radius(x, y + 0.04) - (n - 0.5) * 0.45) * 2.5)
        }),
        GOUACHE => field(TIP_SIZE, |x, y| {
            // a ragged blot, solid inside (measured: the gouache's single dab lays its density
            // times its flow, evenly; read without anti-aliasing as it is at each pixel)
            let n = fbm(x * 4.0, y * 4.0, 4, 4, 83);
            let r = radius(x, y) + (n - 0.5) * 0.55;
            smooth((0.92 - r) * 12.0)
        }),
        INKED_NIB => field(TIP_SIZE, |x, y| {
            let n = fbm(x * 9.0, y * 9.0, 9, 2, 89);
            smooth((1.0 - radius(x, y) - (n - 0.5) * 0.12) * 10.0)
        }),
        STIPPLE => field(TIP_SIZE, |x, y| {
            // a solid blob out to the picture's edges, its rim ragged and crisp (measured: the
            // stipple's marks crisp, opaque ovals; the picture filled to about three quarters)
            let r = radius(x, y) - (value_noise(x * 9.0, y * 9.0, 9, 91) - 0.5) * 0.16;
            smooth((0.99 - r) * TIP_SIZE as f32 / 2.5)
        }),
        COLOUR_PENCIL => {
            // a faint grain over the whole round with sparse dark specks, laid onto the measured
            // spread of the coloured pencil's picture (a tenth of it over half, most of it under 0.3)
            let n = TIP_SIZE;
            let grain = sum(&[(noise(n, (22, 22), 109), 0.75), (noise(n, (44, 44), 110), 0.25)]);
            let r = |i: usize| radius(((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / n as f32);
            let within: Vec<f32> = grain.iter().enumerate().filter(|(i, _)| r(*i) < 0.97).map(|(_, v)| *v).collect();
            let at = [0.0, 10.0, 25.0, 50.0, 75.0, 90.0, 99.0, 100.0];
            let mut laid = onto(&within, &at, &[0.0, 0.06, 0.10, 0.17, 0.29, 0.55, 0.96, 1.0]).into_iter();
            (0..n * n)
                .map(|i| {
                    if r(i) >= 0.97 {
                        return 0;
                    }
                    let v = f32::from(laid.next().unwrap_or(0)) * smooth((0.99 - r(i)) * 30.0);
                    v.round() as u8
                })
                .collect()
        }
        CHARCOAL_A | CHARCOAL_B | CHALK => {
            let (seed, block) = match id {
                CHARCOAL_A => (101, 0.0),
                CHARCOAL_B => (103, 0.2),
                CHALK => (107, 0.35),
                _ => (109, 0.0),
            };
            field(TIP_SIZE, move |x, y| {
                let n = fbm(x * 6.0, y * 6.0, 6, 4, seed);
                let round = 1.0 - radius(x, y);
                let square = 1.0 - ((x - 0.5).abs() * 2.0).max((y - 0.5).abs() * 2.0);
                let shape = round * (1.0 - block) + square * block;
                let edge = smooth((shape - 0.05 + (n - 0.5) * 0.4) * 5.0);
                edge * contrast(fbm(x * 30.0, y * 30.0, 30, 3, seed + 1), 2.0).max(0.2)
            })
        }
        SPATTER_A | SPATTER_B | SPATTER_C | SPATTER_D | SPATTER_E => {
            // one drop, from a big one to a speck, a little uneven and drawn out, now and then a
            // speck beside it (measured: the spatter's marks single small drops, a few pixels of a
            // 20 px particle, the smallest the most often)
            let k = i32::from(id - SPATTER_A);
            let seed = 131 + u32::from(id);
            let r = [0.3f32, 0.22, 0.16, 0.11, 0.075].get(k as usize).copied().unwrap_or(0.075);
            let stretch = 1.0 + 0.35 * hash(k, 1, seed);
            let turn = hash(k, 2, seed) * PI;
            let (c, sn) = (turn.cos(), turn.sin());
            let side = (0.5 + (r + 0.08) * c, 0.5 + (r + 0.08) * sn, r * 0.22);
            field(TIP_SIZE, move |x, y| {
                let (dx, dy) = (x - 0.5, y - 0.5);
                let (u, v) = ((dx * c + dy * sn) / stretch, -dx * sn + dy * c);
                let a = (dy.atan2(dx) * 3.0 + hash(k, 3, seed) * TAU).sin() * 0.06;
                let d = (u * u + v * v).sqrt() / (r * (1.0 + a));
                let speck = ((x - side.0).powi(2) + (y - side.1).powi(2)).sqrt() / side.2;
                smooth((1.0 - d) * r * PX * 0.8 + 0.5).max(if k < 3 { smooth((1.0 - speck) * 4.0) } else { 0.0 })
            })
        }
        NOISE => field(TIP_SIZE, |x, y| {
            let edge = smooth((1.0 - radius(x, y)) * 2.0);
            edge * if hash((x * 128.0) as i32, (y * 128.0) as i32, 137) > 0.6 { 1.0 } else { 0.0 }
        }),
        SPRAY_BLEED => field(TIP_SIZE, |x, y| {
            // a soft blot of fine specks, dense and dark in the middle, thinning out to its edge
            // (measured: the bleed spray's marks speckled blots, a pixel or two a speck)
            let r = radius(x, y) + (fbm(x * 3.0, y * 3.0, 3, 3, 139) - 0.5) * 0.35;
            let body = (1.0 - r).clamp(0.0, 1.0).powf(1.6);
            let grain =
                hash((x * 128.0) as i32, (y * 128.0) as i32, 141) * 0.6 + fbm(x * 24.0, y * 24.0, 24, 2, 143) * 0.4;
            smooth((body * 0.95 - grain) * 6.0) * (0.45 + 0.55 * body)
        }),
        BLOTCHES => {
            // a loose cluster of faint blotches, each mottled with a darker rim where its paint
            // dried, laid onto the measured share and spread (the bristle blender's picture: 0.59
            // of its square holding paint, half of it under 0.15, none past 0.62, 1.12 as wide as
            // tall)
            let blots = scatter_points(157, 11);
            let raw: Vec<f32> = (0..TIP_SIZE * TIP_SIZE)
                .map(|i| {
                    let (x, y) = (
                        ((i % TIP_SIZE) as f32 + 0.5) / TIP_SIZE as f32,
                        ((i / TIP_SIZE) as f32 + 0.5) / TIP_SIZE as f32,
                    );
                    let wobble = (fbm(x * 5.0, y * 5.0, 5, 3, 159) - 0.5) * 0.9;
                    let depth = blots.iter().fold(0.0f32, |acc, &(cx, cy, r)| {
                        let (dx, dy) = ((x - (0.5 + (cx - 0.5) * 1.3)) / 1.12, y - (0.5 + (cy - 0.5) * 1.2));
                        let d = (dx * dx + dy * dy).sqrt() / (r * 2.2 + 0.03) + wobble;
                        acc.max(1.0 - d)
                    });
                    let mottle = fbm(x * 9.0, y * 9.0, 9, 3, 161);
                    let rim = (-((depth - 0.12) / 0.08).powi(2)).exp();
                    depth.max(0.0) * (0.6 + 0.4 * mottle) + if depth > 0.0 { 0.25 * rim } else { 0.0 }
                })
                .collect();
            spread_inside(&raw, 0.593, &[0.024, 0.039, 0.075, 0.153, 0.267, 0.388, 0.525, 0.624])
        }
        FIBRE => field(TIP_SIZE, |x, y| {
            let fibres = 0.5 + 0.5 * (y * 50.0 + fbm(x * 4.0, y * 4.0, 4, 3, 151) * 8.0).sin();
            smooth((1.0 - radius(x, y)) * 1.5) * (0.4 + 0.6 * fibres)
        }),
        SPARKLE => field(TIP_SIZE, |x, y| {
            let (dx, dy) = (x - 0.5, y - 0.5);
            let r = (dx * dx + dy * dy).sqrt() * 2.0;
            // four long rays as thin all along as a hair, fading from a small bright middle, and four
            // faint short ones between them, hardly a glow (measured: the row's sparkles, rays about
            // a pixel wide and bright only near the middle)
            let ray =
                |along: f32, across: f32| (-(across / 0.022).powi(2)).exp() * (1.0 - along * 2.0).max(0.0).powf(1.6);
            let long = ray(dx.abs(), dy) + ray(dy.abs(), dx);
            let (u, v) = {
                let k = std::f32::consts::FRAC_1_SQRT_2;
                ((dx + dy) * k, (dx - dy) * k)
            };
            let short = 0.5 * (ray(u.abs() * 2.2, v) + ray(v.abs() * 2.2, u));
            (long + short + (1.0 - r).max(0.0).powf(4.0) * 0.08 + (1.0 - r * 7.0).max(0.0)).min(1.0)
        }),
        SOFT_GLOW => field(TIP_SIZE, |x, y| (1.0 - radius(x, y)).max(0.0).powf(1.8)),
        FEATHER | FEATHER_B | FEATHER_C | FEATHER_D => feather(&match id {
            // four solid feathers, each a slim curved vane on its quill with a few splits in its edge,
            // laid to the measured share of its square and drawn as long as measured (the feathers'
            // pictures: solid, 0.30, 0.22, 0.19 and 0.26 of their squares, 2.5, 3.4, 2.3 and 2.7 times
            // as long as wide; one curled across, three upright)
            FEATHER => Feather {
                foot: (0.86, 0.04),
                bend: (0.66, 1.1),
                tip: (0.03, 0.8),
                share: 0.30,
                rise: 0.35,
                cap: 0.2,
                quill: 0.1,
                seed: 401,
            },
            FEATHER_B => Feather {
                foot: (0.66, 0.02),
                bend: (0.22, 0.5),
                tip: (0.6, 0.98),
                share: 0.22,
                rise: 0.12,
                cap: 0.12,
                quill: 0.06,
                seed: 409,
            },
            FEATHER_C => Feather {
                foot: (0.8, 0.03),
                bend: (0.55, 0.62),
                tip: (0.26, 0.97),
                share: 0.19,
                rise: 0.3,
                cap: 0.2,
                quill: 0.32,
                seed: 419,
            },
            _ => Feather {
                foot: (0.28, 0.03),
                bend: (0.86, 0.38),
                tip: (0.52, 0.97),
                share: 0.26,
                rise: 0.2,
                cap: 0.15,
                quill: 0.1,
                seed: 431,
            },
        }),
        PETAL => field(TIP_SIZE, |x, y| {
            // a petal, notched at its broad end, shaded: pale at its foot, three quarters at most
            // (measured: the petals' marks see-through, never solid)
            let (dx, dy) = ((x - 0.5) / 0.32, (y - 0.5) / 0.45);
            let notch = if dy < -0.6 { (dx.abs() * 3.0).min(1.0) } else { 1.0 };
            let shade = 0.3 + 0.5 * smooth(1.0 - y * 1.1) + 0.1 * fbm(x * 6.0, y * 6.0, 6, 2, 157);
            smooth((1.0 - (dx * dx + dy * dy).sqrt()) * 6.0) * notch * shade
        }),
        LEAF_A | LEAF_B | LEAF_C => {
            // a bunch of rounded leaves fanned out round a gap, each apart from the next, their rims
            // ragged, solid (measured: the leaves' pictures four to six oval leaves splayed like a
            // hand, their feet apart, no stems showing, solid shapes even drawn small; in a preview
            // row narrow leaves with dark gaps between them)
            let k = usize::from(id - LEAF_A);
            let seed = 211 + k as u32 * 17;
            let count = [5i32, 4, 6].get(k).copied().unwrap_or(5);
            let turn = hash(0, 0, seed) * TAU;
            let fan = [4.4f32, 3.9, 5.0].get(k).copied().unwrap_or(4.4);
            let (hx, hy) = (0.5 + (hash(0, 5, seed) - 0.5) * 0.06, 0.5 + (hash(0, 6, seed) - 0.5) * 0.06);
            let leaves: Vec<Leaf> = (0..count)
                .map(|i| {
                    let along = i as f32 / (count - 1).max(1) as f32 - 0.5;
                    let angle = turn + fan * along + (hash(i, 2, seed) - 0.5) * 0.35;
                    let length = 0.27 + 0.1 * hash(i, 3, seed);
                    // (the leaves' ink a line 0.97-1.02 of the reference's on the canvas)
                    let width = length * (0.44 + 0.1 * hash(i, 4, seed));
                    let (c, sn) = (angle.cos(), angle.sin());
                    let foot = 0.09 + 0.03 * hash(i, 6, seed);
                    Leaf { x: hx + c * foot, y: hy + sn * foot, angle, length, width, seed: seed + i as u32 * 7 }
                })
                .collect();
            field(TIP_SIZE, move |x, y| leaves.iter().fold(0.0f32, |acc, l| acc.max(l.cover(x, y))))
        }
        FALLEN_A | FALLEN_B | FALLEN_C => {
            let leaf = fallen_leaf(id);
            field(TIP_SIZE, move |x, y| leaf(x, y).0)
        }
        GRASS | GRASS_B => {
            // a tuft: blades widest about their middle, pointed at both ends, of many heights from
            // a shared foot, leaning and bending, gaps between (measured: the grass's marks tufts of
            // narrow pointed blades, their feet tapering, no straight cut)
            // (the second picture three small tufts along its foot, short blades: measured, its
            // picture sparse, a twentieth of its square painted; in a preview row clumps with gaps)
            let (seed, n, short) = if id == GRASS { (163, 14, false) } else { (229, 15, true) };
            field(TIP_SIZE, move |x, y| {
                (0..n).fold(0.0f32, |acc, i| {
                    let foot = if short {
                        0.2 + 0.28 * (i % 3) as f32 + 0.08 * (hash(i, 1, seed) - 0.5)
                    } else {
                        0.32 + 0.36 * hash(i, 1, seed)
                    };
                    let lean = (hash(i, 2, seed) - 0.5) * if short { 0.16 } else { 0.6 }
                        + (foot - 0.5) * if short { 0.1 } else { 0.7 };
                    let top =
                        if short { 0.5 + 0.22 * hash(i, 3, seed) } else { 0.06 + 0.45 * hash(i, 3, seed).powf(0.8) };
                    let bottom = 0.86 + 0.1 * hash(i, 4, seed);
                    if y < top || y > bottom {
                        return acc;
                    }
                    let t = (bottom - y) / (bottom - top);
                    let cx = foot + lean * t * t;
                    let w = (0.01 + 0.01 * hash(i, 5, seed)) * (PI * t).sin().powf(0.7);
                    acc.max(smooth((w - (x - cx).abs()) * PX + 0.5))
                })
            })
        }
        CLOUD => {
            // a heap of soft puffs filling most of its square, brighter where they pile up, laid onto
            // the measured share and spread (the cloud's picture: 0.69 of its square holding paint,
            // half of it over 0.39, at most 0.89)
            let puffs = scatter_points(167, 9);
            let raw: Vec<f32> = (0..TIP_SIZE * TIP_SIZE)
                .map(|i| {
                    let (x, y) = (
                        ((i % TIP_SIZE) as f32 + 0.5) / TIP_SIZE as f32,
                        ((i / TIP_SIZE) as f32 + 0.5) / TIP_SIZE as f32,
                    );
                    let heap = puffs.iter().fold(0.0f32, |acc, &(cx, cy, r)| {
                        let (cx, cy) = (0.5 + (cx - 0.5) * 1.1, 0.5 + (cy - 0.5) * 1.1);
                        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() / (0.17 + r * 1.6);
                        acc + (1.0 - d * d).max(0.0)
                    });
                    let n = fbm(x * 4.0, y * 4.0, 4, 5, 169);
                    let body = smooth((1.0 - radius(x, y) * 0.92 + (n - 0.5) * 0.5) * 1.4);
                    body * (0.35 + 0.65 * (heap * 0.6).min(1.0)) * (0.7 + 0.3 * n)
                })
                .collect();
            spread_inside(&raw, 0.693, &[0.024, 0.063, 0.157, 0.392, 0.667, 0.784, 0.867, 0.886])
        }
        STONE_A | STONE_B | STONE_C | STONE_D => {
            let pieces = rubble(id);
            field(TIP_SIZE, move |x, y| pieces(x, y).0)
        }
        CRACK => {
            // a crack running down the strip, its foot meeting its head, and twigs off it to both sides
            let path = |y: f32| 0.5 + (fbm(y * 9.0, 0.5, 9, 3, 181) - 0.5) * 0.8;
            let tall = 1.0 / 0.183;
            strip(CRACK, CRACK_SIDE, move |x, y| {
                let main = smooth((1.0 - (x - path(y)).abs() / 0.035) * 2.0);
                let twigs = (0..11).map(|k| {
                    let from = (k as f32 + 0.5 + 0.7 * (hash(k, 3, 183) - 0.5)) / 11.0;
                    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                    let (dx, dy) = (side * (0.2 + 0.16 * hash(k, 5, 183)), 0.5 * (hash(k, 7, 183) - 0.35));
                    let (px, py) = (x - path(from), (y - from) * tall);
                    let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                    let off = (px - dx * t).hypot(py - dy * t);
                    smooth((1.0 - off / (0.03 * (1.0 - 0.6 * t))) * 2.0)
                });
                twigs.fold(main, f32::max)
            })
        }
        GAUZE | HATCH_ONE | HATCH_FOUR | HATCH_SOFT => {
            // short fine strokes laid side by side in a round patch with a ragged edge: one way
            // (hatching), four ways (cross-hatching, the soft one sparser and broken), or a fine
            // woven mesh (gauze); hard, each pixel all or nothing (measured: their marks crisp
            // specks drawn small without anti-aliasing), spaced so each lays the reference's ink a
            // line (the gauze, hatching and cross-hatching 0.99-1.0 on the canvas, the soft
            // cross-hatching's preview row the same)
            let (ways, spacing, width, broken, seed): (&[f32], f32, f32, f32, u32) = match id {
                GAUZE => (&[0.15, 0.15 + PI / 2.0], 0.096, 0.0068, 0.3, 191),
                HATCH_ONE => (&[0.3], 0.0651, 0.0078, 0.38, 193),
                HATCH_FOUR => (&[0.0, PI / 4.0, PI / 2.0, 3.0 * PI / 4.0], 0.0575, 0.01, 0.4, 197),
                _ => (&[0.2, 0.2 + PI / 4.0, 0.2 + PI / 2.0, 0.2 + 3.0 * PI / 4.0], 0.0975, 0.0068, 0.6, 199),
            };
            field(TIP_SIZE, move |x, y| {
                let ragged = (fbm(x * 6.0, y * 6.0, 6, 3, seed) - 0.5) * 0.25;
                if radius(x, y) > 0.9 + ragged {
                    return 0.0;
                }
                ways.iter().enumerate().fold(0.0f32, |acc, (w, &a)| {
                    let (c, sn) = (a.cos(), a.sin());
                    let (u, v) = ((x - 0.5) * c + (y - 0.5) * sn, -(x - 0.5) * sn + (y - 0.5) * c);
                    let row = (v / spacing).round();
                    let off = v - row * spacing;
                    // each line broken into strokes of its own lengths
                    let r = row as i32 + 64;
                    let piece = ((u + 1.0) * (5.0 + 3.0 * hash(r, w as i32, seed))).floor() as i32;
                    if hash(r * 31 + piece, w as i32 + 7, seed) < broken {
                        return acc;
                    }
                    let wobble = (fbm(u * 8.0 + row, row * 0.37, 8, 2, seed + w as u32) - 0.5) * 0.008;
                    if (off - wobble).abs() <= width * 0.5 { 1.0 } else { acc }
                })
            })
        }
        SOOT => field(TIP_SIZE, |x, y| {
            // solid in the middle, its grain thinning out toward a ragged rim
            let r = radius(x, y) + (fbm(x * 5.0, y * 5.0, 5, 3, 193) - 0.5) * 0.2;
            let grain = hash((x * 128.0) as i32, (y * 128.0) as i32, 195);
            let keep = 1.0 - smooth((r - 0.4) / 0.42);
            if grain < keep * 0.97 { 1.0 } else { 0.0 }
        }),
        STAR => field(TIP_SIZE, |x, y| {
            // the star nearly as wide as the tip, its points rounded off a little so that they keep
            // their ink to their ends (measured: a star's box 0.975 of its size where it is over
            // 0.3 of its paint, the biggest 58-59 px across at a size of 60), its outline's box in
            // the middle
            let (outer, inner, round) = (0.512, 0.2108, 0.008);
            let mid_y = 0.5 + outer * (1.0 - (PI / 5.0).cos()) / 2.0;
            let corners: Vec<(f32, f32)> = (0..10)
                .map(|i| {
                    let a = i as f32 / 10.0 * TAU - PI / 2.0;
                    let r = if i % 2 == 0 { outer } else { inner };
                    (0.5 + a.cos() * r, mid_y + a.sin() * r)
                })
                .collect();
            // a crisp edge, so the thin points keep their length
            let (d, inside) = polygon(&corners, x, y);
            let signed = if inside { d } else { -d };
            smooth((signed + round) * 200.0)
        }),
        // (each to the measured proportions: the dash 0.56 of the strip's width and 0.52 of its height,
        // the wave's line 0.14 of the width thick swinging 0.43 of it either side once down the strip,
        // the zigzag's one tooth 0.14 of it across)
        DASH => strip(DASH, TIP_SIZE, |x, y| {
            smooth((0.28 - (x - 0.5).abs()) * 24.0) * smooth((0.26 - (y - 0.5).abs()) * 64.0)
        }),
        WAVE => strip(WAVE, TIP_SIZE, |x, y| {
            let mid = 0.5 + 0.43 * (y * TAU).sin();
            let slope = 0.43 * TAU * 0.39 * (y * TAU).cos();
            smooth((0.07 - (x - mid).abs() / slope.hypot(1.0)) * 40.0 + 0.5)
        }),
        JAGGED => strip(JAGGED, TIP_SIZE, |x, y| {
            let mid = 0.5 + 0.39 * (1.0 - 4.0 * (y - 0.5).abs());
            smooth((0.07 - (x - mid).abs()) * 40.0 + 0.5)
        }),
        _ => field(TIP_SIZE, |x, y| smooth((1.0 - radius(x, y)) * 8.0)),
    }
}

// ---- drawing the papers ----

/// The shares of a paper's pixels (percent) its spread is given at.
const SPREAD_AT: [f32; 15] = [0.0, 2.0, 5.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 95.0, 98.0, 100.0];

/// Each paper's side (pixels: a whole repeat at 100 %) and spread (its value at each share of its
/// pixels in [`SPREAD_AT`], where paint holds), as measured on the papers we match: a fine grain of a
/// pixel or two at the scales the brushes use them, mostly where paint doesn't hold (the watercolour
/// paper's middle value 0.19), so a light stroke breaks up into specks. The watercolour paper repeats
/// every 1000 px (measured: 280 px at 28 %), the coarse one every 250 (112.5 at 45 %).
const PAPERS_MEASURED: [(usize, [f32; 15]); paper::COUNT] = [
    (1000, [0.0, 0.039, 0.059, 0.082, 0.114, 0.141, 0.169, 0.192, 0.22, 0.251, 0.286, 0.345, 0.396, 0.459, 0.792]),
    (1000, [0.0, 0.012, 0.027, 0.055, 0.106, 0.165, 0.224, 0.29, 0.361, 0.443, 0.541, 0.667, 0.757, 0.843, 0.988]),
    (1000, [0.0, 0.149, 0.31, 0.431, 0.545, 0.608, 0.659, 0.698, 0.733, 0.769, 0.804, 0.851, 0.886, 0.925, 1.0]),
    (1000, [0.031, 0.298, 0.384, 0.467, 0.565, 0.631, 0.686, 0.729, 0.765, 0.796, 0.827, 0.851, 0.867, 0.882, 0.922]),
    (250, [0.161, 0.227, 0.275, 0.325, 0.396, 0.451, 0.494, 0.537, 0.576, 0.624, 0.682, 0.761, 0.824, 0.878, 0.973]),
    (1000, [0.075, 0.173, 0.173, 0.18, 0.208, 0.239, 0.275, 0.31, 0.353, 0.4, 0.455, 0.537, 0.6, 0.678, 0.98]),
    (1000, [0.0, 0.247, 0.314, 0.365, 0.431, 0.486, 0.533, 0.576, 0.624, 0.675, 0.725, 0.792, 0.843, 0.898, 1.0]),
    (250, [0.427, 0.584, 0.616, 0.647, 0.682, 0.706, 0.725, 0.741, 0.761, 0.776, 0.796, 0.824, 0.843, 0.867, 0.953]),
    (250, [0.188, 0.475, 0.522, 0.561, 0.608, 0.643, 0.675, 0.702, 0.729, 0.761, 0.796, 0.843, 0.878, 0.914, 1.0]),
    (1000, [0.0, 0.0, 0.004, 0.016, 0.075, 0.145, 0.216, 0.298, 0.388, 0.498, 0.624, 0.769, 0.839, 0.894, 1.0]),
];

/// Our papers: each one's grain drawn as noise of its own size and direction, then laid onto the
/// measured spread by rank (the darkest pixel the darkest value).
fn draw_paper(id: u16) -> (usize, Vec<u8>) {
    use paper::*;
    let Some(&(n, spread)) = PAPERS_MEASURED.get(usize::from(id)) else {
        return (PAPER_SIZE, vec![255; PAPER_SIZE * PAPER_SIZE]);
    };
    let field: Vec<f32> = match id {
        // a fine network of light specks
        WATERCOLOUR => sum(&[(octaves(n, (100, 100), 3, 0.7, 211), 1.0), (noise(n, (400, 400), 215), 0.6)]),
        // light worms round dark cells
        ROUGH => {
            let worms: Vec<f32> =
                octaves(n, (83, 83), 2, 0.6, 217).iter().map(|v| 1.0 - (2.0 * v - 1.0).abs()).collect();
            sum(&[(worms, 1.0), (noise(n, (333, 333), 219), 0.3)])
        }
        // a light fine grain with dark pits
        FINE_GRAIN => sum(&[(noise(n, (167, 167), 221), 1.0), (noise(n, (400, 400), 223), 0.45)]),
        // light, mottled
        DRAWING => sum(&[(octaves(n, (80, 80), 3, 0.8, 227), 1.0), (noise(n, (400, 400), 228), 0.25)]),
        // short ridges across, lit from above, over a fine grain (measured on the paper we match:
        // the grain holding 5 px across, 2 down, its finest part's spread 0.09)
        COARSE => {
            let h = octaves(n, (20, 48), 2, 0.55, 229);
            let lit = emboss(&h, n, 1);
            sum(&[(h, 0.6), (lit, 0.4), (noise(n, (125, 250), 231), 0.6)])
        }
        // a very fine grain drawn out across, bands of rows alternating
        SAND => {
            let bands: Vec<f32> = noise(n, (200, 250), 236)
                .iter()
                .enumerate()
                .map(|(i, v)| if (i / n) % 6 < 3 { *v } else { 0.0 })
                .collect();
            sum(&[(noise(n, (400, 500), 233), 1.0), (noise(n, (800, 1000), 235), 0.4), (bands, 0.2)])
        }
        // crinkled ridges, lit from above
        IMPASTO => {
            let h = octaves(n, (57, 80), 3, 0.6, 239);
            let lit = emboss(&h, n, 2);
            sum(&[(h, 0.4), (lit, 0.6)])
        }
        // soft clouds
        CLOUD_A => octaves(n, (16, 16), 4, 0.6, 251),
        // clouds under a grain of single pixels
        CLOUD_B => {
            let grain: Vec<f32> = (0..n * n).map(|i| hash((i % n) as i32, (i / n) as i32, 259)).collect();
            sum(&[(octaves(n, (16, 16), 4, 0.55, 257), 1.0), (grain, 0.4)])
        }
        // short threads across and down, woven: in a checker of cells one lies across, the next down,
        // light along its middle, dark at its sides, thinning at its ends
        CANVAS => {
            let cells = 34.0;
            let weave: Vec<f32> = (0..n * n)
                .map(|i| {
                    let x = ((i % n) as f32 + 0.5) / n as f32 * cells;
                    let y = ((i / n) as f32 + 0.5) / n as f32 * cells;
                    let (cx, cy) = (x.floor(), y.floor());
                    let (u, v) = (x - cx, y - cy);
                    let (side, along) = if (cx as i32 + cy as i32) % 2 == 0 { (v, u) } else { (u, v) };
                    (0.5 - 0.5 * (side * TAU).cos()).powi(2) * (along * PI).sin().max(0.0).powf(0.3)
                })
                .collect();
            sum(&[(weave, 0.6), (octaves(n, (125, 125), 2, 0.5, 263), 0.6), (noise(n, (333, 333), 265), 0.3)])
        }
        _ => vec![1.0; n * n],
    };
    (n, onto_spread(&field, &spread))
}

// ---- helpers ----

/// Value noise over an `n` x `n` tile of `cells` (across, down) lattice cells, repeating with the
/// tile, smoothly between the lattice's points.
fn noise(n: usize, cells: (i32, i32), seed: u32) -> Vec<f32> {
    let (px, py) = (cells.0.max(1), cells.1.max(1));
    let at = |i: i32, j: i32| hash(i.rem_euclid(px), j.rem_euclid(py), seed);
    let axis = |k: usize, p: i32| {
        let t = (k as f32 + 0.5) * p as f32 / n as f32;
        let i = t.floor();
        (i as i32, smooth(t - i))
    };
    let xs: Vec<(i32, f32)> = (0..n).map(|x| axis(x, px)).collect();
    let mut out = Vec::with_capacity(n * n);
    for y in 0..n {
        let (j, fy) = axis(y, py);
        for &(i, fx) in &xs {
            let top = at(i, j) + (at(i + 1, j) - at(i, j)) * fx;
            let bottom = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * fx;
            out.push(top + (bottom - top) * fy);
        }
    }
    out
}

/// `count` layers of [`noise`], each with twice the last one's cells and `gain` of its weight,
/// averaged by their weights.
fn octaves(n: usize, cells: (i32, i32), count: u32, gain: f32, seed: u32) -> Vec<f32> {
    let mut layers = Vec::new();
    let mut weight = 1.0;
    for o in 0..count {
        let k = 1 << o;
        layers.push((noise(n, (cells.0 * k, cells.1 * k), seed.wrapping_add(o * 7919)), weight));
        weight *= gain;
    }
    let total: f32 = layers.iter().map(|l| l.1).sum();
    sum(&layers).into_iter().map(|v| v / total.max(1e-6)).collect()
}

/// The weighted sum of fields of the same size.
fn sum(layers: &[(Vec<f32>, f32)]) -> Vec<f32> {
    let len = layers.iter().map(|l| l.0.len()).max().unwrap_or(0);
    let mut out = vec![0.0f32; len];
    for (field, w) in layers {
        for (o, v) in out.iter_mut().zip(field) {
            *o += v * w;
        }
    }
    out
}

/// A height field (`n` x `n`, wrapping round) lit from the top left: the slope toward the light
/// over `d` pixels either side, round a half grey.
fn emboss(h: &[f32], n: usize, d: usize) -> Vec<f32> {
    let at = |x: usize, y: usize| h.get(y % n * n + x % n).copied().unwrap_or(0.0);
    (0..n * n)
        .map(|i| {
            let (x, y) = (i % n + n, i / n + n);
            0.5 + 4.0 * (at(x - d, y) - at(x + d, y) + at(x, y - d) - at(x, y + d))
        })
        .collect()
}

/// A field laid onto a paper's spread by rank (see [`onto`]), given at [`SPREAD_AT`].
fn onto_spread(field: &[f32], spread: &[f32; 15]) -> Vec<u8> {
    onto(field, &SPREAD_AT, spread)
}

/// A field laid onto a spread by rank: each value goes where its share of the field's pixels
/// falls in the spread (`values` at the shares `at`, percent, straight between), as grey bytes.
fn onto(field: &[f32], at: &[f32], values: &[f32]) -> Vec<u8> {
    const BINS: usize = 4096;
    let (lo, hi) = field.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let span = (hi - lo).max(1e-9);
    let bin = |v: f32| (((v - lo) / span * BINS as f32) as usize).min(BINS - 1);
    let mut counts = vec![0usize; BINS];
    for &v in field {
        if let Some(c) = counts.get_mut(bin(v)) {
            *c += 1;
        }
    }
    let total = field.len().max(1) as f32;
    let mut below = 0usize;
    let value: Vec<u8> = counts
        .iter()
        .map(|&c| {
            let share = (below as f32 + c as f32 / 2.0) / total * 100.0;
            below += c;
            let k = at.iter().rposition(|&s| s <= share).unwrap_or(0).min(at.len().saturating_sub(2));
            let (Some(&s0), Some(&s1), Some(&v0), Some(&v1)) =
                (at.get(k), at.get(k + 1), values.get(k), values.get(k + 1))
            else {
                return 0;
            };
            let t = ((share - s0) / (s1 - s0).max(1e-6)).clamp(0.0, 1.0);
            ((v0 + (v1 - v0) * t).clamp(0.0, 1.0) * 255.0).round() as u8
        })
        .collect();
    field.iter().map(|&v| value.get(bin(v)).copied().unwrap_or(0)).collect()
}

/// Where tip picture `id` holds its own two tones (see [`TipImage::tone`]): none for a picture of
/// one colour.
fn draw_tone(id: u16) -> Option<Vec<u8>> {
    use tip::*;
    match id {
        FALLEN_A | FALLEN_B | FALLEN_C => {
            let leaf = fallen_leaf(id);
            Some(field(TIP_SIZE, move |x, y| leaf(x, y).1))
        }
        STONE_A | STONE_B | STONE_C | STONE_D => {
            let pieces = rubble(id);
            Some(field(TIP_SIZE, move |x, y| pieces(x, y).1))
        }
        _ => None,
    }
}

/// Fallen leaf picture `id` at (`x`, `y`): how much of the pixel the leaf covers, and its tone there
/// (1 its light fill, 0 its dark lines: the outline, the midrib, the side veins and the stalk).
/// Measured: the fallen leaves' pictures opaque leaves, a light fill (about seven eighths of each)
/// inside dark lines; drawn on the canvas the lines in the drawing colour and the fill light, a leaf
/// over another hiding it; in a preview row a light leaf with darker lines; 8 to 26 px across in a
/// row of the same brush, so the pictures hold leaves of several sizes (broad: the biggest marks 26
/// x 19 and 21 x 25 px).
fn fallen_leaf(id: u16) -> impl Fn(f32, f32) -> (f32, f32) {
    let (width, sharp, lobes, scale) = match id.wrapping_sub(tip::FALLEN_A) {
        0 => (0.33f32, 1.6f32, 0.0f32, 1.0f32),
        1 => (0.36, 1.2, 0.025, 0.68),
        _ => (0.3, 2.2, 0.0, 0.44),
    };
    let (c, sn) = (PI / 5.0f32).sin_cos();
    move |x, y| {
        // the leaf's frame: along it from the stalk (0) to the tip (1), across it
        let (dx, dy) = ((x - 0.5) / scale, (y - 0.5) / scale);
        let px = PX * scale;
        let (u0, v) = (dx * sn + dy * c, -dx * c + dy * sn);
        let u = (u0 + 0.4) / 0.78;
        let stalk = if u < 0.0 && u > -0.07 { smooth((0.012 - v.abs()) * px + 0.5) } else { 0.0 };
        if !(0.0..=1.0).contains(&u) {
            return (stalk, 0.0);
        }
        let half = width * (u * PI).sin().max(0.0).powf(0.7) * (1.0 - u).powf(sharp * 0.25)
            + lobes * (u * 7.0 * PI).sin().abs() * (u * PI).sin();
        let edge = half - v.abs();
        if edge < -0.01 {
            return (stalk, 0.0);
        }
        let inside = smooth(edge * px + 0.5);
        let outline = 1.0 - smooth((edge - FALLEN_OUTLINE / scale.sqrt()) * px + 0.5);
        let midrib = smooth((0.005 - v.abs()) * px + 0.5) * smooth((0.9 - u) * 20.0);
        // side veins: fine lines leaving the midrib toward the tip, every so often, short of the rim
        let vein_u = u - v.abs() * 0.9;
        let phase = (vein_u * 7.0).fract();
        let along = if vein_u > 0.05 && vein_u < 0.85 { 1.0 } else { 0.0 };
        let off = (phase - 0.5).abs() / 7.0 * 0.78 / 1.81f32.sqrt();
        let vein = smooth((0.004 - off) * px + 0.5) * smooth((edge - 0.02) * 40.0) * along;
        let cover = inside.max(stalk);
        let fill = inside * (1.0 - outline.max(midrib).max(vein));
        (cover, if cover > 0.0 { (fill / cover).clamp(0.0, 1.0) } else { 0.0 })
    }
}

/// The fallen leaves' outline's width, in a picture's 0..1 (a little over a pixel).
const FALLEN_OUTLINE: f32 = 0.009;

/// The rubble's lines' width, in a picture's 0..1.
const RUBBLE_LINE: f32 = 0.011;

/// How far apart a plank's grain lines lie, in a picture's 0..1.
const RUBBLE_GRAIN: f32 = 0.06;

/// A piece of rubble: a box turned by `angle` round (`x`, `y`), `long` along and `wide` across
/// (half sizes, in the picture's 0..1), its corners worn round by `wear`, its rim chipped; a plank
/// (`wood`) has grain along it and splintered ends, a stone its top face's edge and a crack.
struct Block {
    x: f32,
    y: f32,
    angle: f32,
    long: f32,
    wide: f32,
    wear: f32,
    wood: bool,
    seed: u32,
}

impl Block {
    /// How much of the pixel at (`x`, `y`) the piece covers, and its tone there (1 its light face,
    /// 0 its dark lines).
    fn sample(&self, x: f32, y: f32) -> (f32, f32) {
        let (c, s) = (self.angle.cos(), self.angle.sin());
        let (dx, dy) = (x - self.x, y - self.y);
        let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
        let r = self.wear.min(self.wide);
        let (qx, qy) = (u.abs() - (self.long - r), v.abs() - (self.wide - r));
        let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
        // chipped all round; a plank's ends splintered
        let end = if self.wood { smooth((u.abs() / self.long - 0.8) * 5.0) } else { 0.0 };
        let chip = (fbm(u * 11.0 + 5.0, v * 11.0 + 5.0, 64, 3, self.seed) - 0.5) * (0.025 + 0.1 * end);
        let d = -(out + chip);
        if d < -0.02 {
            return (0.0, 0.0);
        }
        let cover = smooth(d * PX + 0.5);
        let rim = 1.0 - smooth((d - RUBBLE_LINE) * PX + 0.5);
        let line = |off: f32, w: f32| smooth((w - off) * PX + 0.5);
        let inner = if self.wood {
            // grain lines along the plank, wavering, broken here and there
            let g = v / RUBBLE_GRAIN + (fbm(u * 7.0 + 2.0, 1.5, 64, 2, self.seed + 1) - 0.5) * 0.9;
            let off = (g - g.round()).abs() * RUBBLE_GRAIN;
            let whole = smooth((fbm(u * 6.0 + 9.0, g.round() * 3.0, 64, 2, self.seed + 2) - 0.42) * 7.0);
            line(off, RUBBLE_LINE * 0.6) * whole
        } else {
            // the top face's edge along the block, and a crack down its side
            let edge =
                line((v - self.wide * 0.25).abs(), RUBBLE_LINE * 0.7) * smooth((self.long * 0.9 - u.abs()) * 40.0);
            let at = self.long * (hash(0, 1, self.seed) - 0.5) * 1.2
                + v * (hash(0, 2, self.seed) - 0.5)
                + (fbm(v * 15.0 + 4.0, 0.5, 64, 2, self.seed + 3) - 0.5) * 0.04;
            let crack = line((u - at).abs(), RUBBLE_LINE * 0.6) * if v > self.wide * 0.25 { 1.0 } else { 0.0 };
            edge.max(crack)
        };
        (cover, if cover > 0.0 { 1.0 - rim.max(inner) } else { 0.0 })
    }
}

/// Rubble picture `id` at (`x`, `y`): how much of the pixel its pieces cover, and the tone there.
/// Measured (the pictures, looked at for their numbers): four pictures wider than tall (2.3, 2.7,
/// 1.64 and 1.5 times), pieces holding 0.42, 0.45, 0.46 and 0.30 of their frame, light faces inside
/// dark lines (about a sixth of the opaque pixels); bricks and blocks of stone and planks of wood.
/// In a preview row (dabs 18 px across, as far apart) the pieces show as light slabs with dark
/// specks, 16-19 px long and 5-7 px wide, and a few small chips: a picture's main piece nearly its
/// whole width. Ours: a row of three bricks, a long block with a chip, one long plank, broken
/// slats.
fn rubble(id: u16) -> impl Fn(f32, f32) -> (f32, f32) {
    let k = id.wrapping_sub(tip::STONE_A);
    let seed = 401 + u32::from(k) * 13;
    let b = |i: u32, x: f32, y: f32, angle: f32, long: f32, wide: f32, wood: bool| Block {
        x,
        y,
        angle,
        long,
        wide,
        wear: if wood { 0.004 } else { 0.02 },
        wood,
        seed: seed + i * 31,
    };
    let pieces: Vec<Block> = match k {
        0 => vec![
            b(0, 0.19, 0.5, 0.0, 0.15, 0.15, false),
            b(1, 0.5, 0.49, 0.02, 0.15, 0.15, false),
            b(2, 0.81, 0.5, -0.02, 0.15, 0.145, false),
            b(3, 0.62, 0.69, 0.5, 0.025, 0.02, false),
        ],
        1 => vec![b(0, 0.46, 0.5, 0.05, 0.42, 0.15, false), b(1, 0.93, 0.62, 0.6, 0.04, 0.035, false)],
        2 => vec![b(0, 0.5, 0.5, 0.36, 0.48, 0.15, true)],
        _ => vec![
            b(0, 0.3, 0.42, -0.25, 0.26, 0.06, true),
            b(1, 0.72, 0.58, 0.35, 0.24, 0.065, true),
            b(2, 0.5, 0.66, -0.9, 0.12, 0.05, true),
        ],
    };
    move |x, y| {
        // a piece over another hides it
        let (cover, light) = pieces.iter().fold((0.0f32, 0.0f32), |(c, l), p| {
            let (pc, pt) = p.sample(x, y);
            (pc + c * (1.0 - pc), pt * pc + l * (1.0 - pc))
        });
        (cover, if cover > 0.0 { (light / cover).clamp(0.0, 1.0) } else { 0.0 })
    }
}

/// A square greyscale picture of side `n` from `f` over 0..1 × 0..1 (pixel centres).
/// A cloud of paint for a wash picture.
struct Wash {
    seed: u32,
    /// Its width over its height.
    wide: f32,
    /// The share of the picture's square holding paint.
    share: f32,
    /// The paint's values at 0, 10, 25, 50, 75, 90, 99 and 100 % of the pixels holding it.
    spread: [f32; 8],
    /// How much denser its middle is than its rim (0: as dense throughout).
    middle: f32,
    /// How strongly the paint gathers in thin lines where the water dried.
    rings: f32,
}

/// A wash picture: a cloud with a ragged rim, a mottled inside and a line or two where its water
/// dried, laid by rank onto its measured spread.
fn wash(w: &Wash) -> Vec<u8> {
    let n = TIP_SIZE;
    let (sx, sy) = if w.wide >= 1.0 { (1.0, 1.0 / w.wide) } else { (w.wide, 1.0) };
    let raw: Vec<f32> = (0..n * n)
        .map(|i| {
            let (x, y) = (((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / n as f32);
            let (dx, dy) = ((x - 0.5) / sx, (y - 0.5) / sy);
            let rim = fbm(x * 3.0, y * 3.0, 3, 4, w.seed) - 0.5;
            let r = 2.0 * (dx * dx + dy * dy).sqrt() + rim * 0.7;
            let shape = smooth((1.0 - r) * 1.6);
            let mottle = fbm(x * 7.0, y * 7.0, 7, 4, w.seed + 1);
            let dried = fbm(x * 4.0, y * 4.0, 4, 3, w.seed + 2);
            let line = (-((dried - 0.5) / 0.035).powi(2)).exp() + (-((r - 0.78) / 0.05).powi(2)).exp();
            shape * (1.0 + w.middle * (1.0 - r).max(0.0)) * (0.55 + 0.45 * mottle)
                + w.rings * 0.35 * line * shape.sqrt()
        })
        .collect();
    spread_inside(&raw, w.share, &w.spread)
}

/// A field's top `share` of pixels laid by rank onto `spread` (its values at 0, 10, 25, 50, 75, 90,
/// 99 and 100 % of them), the rest clear.
fn spread_inside(raw: &[f32], share: f32, spread: &[f32; 8]) -> Vec<u8> {
    let out = 100.0 * (1.0 - share.clamp(0.001, 1.0));
    let at: Vec<f32> = std::iter::once(0.0)
        .chain(std::iter::once(out - 0.001))
        .chain([0.0, 10.0, 25.0, 50.0, 75.0, 90.0, 99.0, 100.0].iter().map(|k| out + k * share))
        .collect();
    let values: Vec<f32> = [0.0, 0.0].iter().chain(spread.iter()).copied().collect();
    onto(raw, &at, &values)
}

fn field(n: usize, f: impl Fn(f32, f32) -> f32) -> Vec<u8> {
    let mut out = vec![0u8; n * n];
    for (k, px) in out.iter_mut().enumerate() {
        let (i, j) = (k % n, k / n);
        let v = f((i as f32 + 0.5) / n as f32, (j as f32 + 0.5) / n as f32);
        *px = (if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 } * 255.0).round() as u8;
    }
    out
}

/// The mechanical pencil's lead (the pencil's second picture): a pebble in a frame 58/71 as wide as
/// tall, its outline uneven, its mass leaning to one side, two small holes, the rim soft over the
/// last quarter (measured: 58 x 71, solid through 0.86 of its middle third with a hole there, a
/// tenth of it at 0.35; two holes, 59 and 19 px; its mass 0.55 of the way across; its paint 0.45
/// of its frame). It carries a little more paint than measured, 0.53, which the lines need
/// (measured: the mechanical pencil's line 2.99 summed across, 0.777 at its middle, its column
/// sums spread 9.2 %).
fn pencil_lead() -> Vec<u8> {
    let half_w = 29.0 / 71.0;
    field(TIP_SIZE, |x, y| {
        // the frame's own units, -1..1 across and down
        let (u, v) = ((x - 0.5) / half_w, (y - 0.5) / 0.5);
        let (du, dv) = ((u - 0.15) / 0.8, (v - 0.04) / 0.92);
        let uneven = fbm(x * 3.0, y * 3.0, 3, 2, 5) - 0.5;
        let e = (du.abs().powi(3) + dv.abs().powi(3)).cbrt() / 1.04 + 0.45 * uneven;
        let body = smooth((1.0 - e) * 4.0);
        let frame = smooth((1.0 - u.abs()) * 20.0) * smooth((1.0 - v.abs()) * 20.0);
        // a hole of `r` frame pixels at (cu, cv), three quarters clear
        let hole = |cu: f32, cv: f32, r: f32| {
            let d = (((u - cu) * 29.0).powi(2) + ((v - cv) * 35.5).powi(2)).sqrt();
            1.0 - 0.75 * smooth((r - d) / 2.0 + 0.5)
        };
        body * frame * hole(-0.12, 0.08, 4.3) * hole(0.35, -0.5, 2.5)
    })
}

/// The pencil's side: a patch of coarse grain in a frame 0.38 as wide as tall, below the frame's
/// middle, about 0.62 of it solid and the rest clear, thinning toward its foot, the picture its
/// second brush lays when the pen leans (measured: 31 x 81, its paint from 26 to 73 down and across the whole width, 0.62
/// through its middle third, half of it solid and half clear; its rows 0.61 to 0.62 down to six
/// tenths of the way, then 0.57, 0.51, 0.47, 0.39).
fn pencil_side() -> Vec<u8> {
    let n = TIP_SIZE;
    let (x0, x1, y0, y1) = (25.0 / 81.0, 56.0 / 81.0, 0.32, 0.91);
    // (the seed whose rows come nearest the measured ones)
    let grain = |x: f32, y: f32| fbm(x * 20.0, y * 20.0, 20, 3, 32);
    let at = |k: usize| (((k % n) as f32 + 0.5) / n as f32, ((k / n) as f32 + 0.5) / n as f32);
    // the grain's values inside the patch, in order, to cut it at a share
    let mut inside: Vec<f32> =
        (0..n * n).map(at).filter(|&(x, y)| x > x0 && x < x1 && y > y0 && y < y1).map(|(x, y)| grain(x, y)).collect();
    inside.sort_by(f32::total_cmp);
    let cut = |share: f32| {
        let k = ((1.0 - share) * inside.len() as f32) as usize;
        inside.get(k.min(inside.len().saturating_sub(1))).copied().unwrap_or(0.5)
    };
    let edge = 1.5 / n as f32;
    field(n, |x, y| {
        let frame =
            smooth((x - x0) / edge) * smooth((x1 - x) / edge) * smooth((y - y0) / edge) * smooth((y1 - y) / edge);
        let down = ((y - y0) / (y1 - y0)).clamp(0.0, 1.0);
        let share = 0.62 - 0.55 * (down - 0.55).max(0.0);
        frame * smooth((grain(x, y) - cut(share)) * 40.0 + 0.5)
    })
}

/// Distance from the centre, 1 at the inscribed circle.
fn radius(x: f32, y: f32) -> f32 {
    ((x - 0.5).powi(2) + (y - 0.5).powi(2)).sqrt() * 2.0
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn contrast(v: f32, k: f32) -> f32 {
    ((v - 0.5) * k + 0.5).clamp(0.0, 1.0)
}

/// A hash of a lattice point to 0..1.
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    crate::random::pixel_hash(x, y, seed)
}

/// Value noise on a lattice that repeats every `period` cells (so a picture of it tiles).
fn value_noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (smooth(x - xi as f32), smooth(y - yi as f32));
    let p = period.max(1);
    let at = |i: i32, j: i32| hash(i.rem_euclid(p), j.rem_euclid(p), seed);
    let top = at(xi, yi) + (at(xi + 1, yi) - at(xi, yi)) * fx;
    let bottom = at(xi, yi + 1) + (at(xi + 1, yi + 1) - at(xi, yi + 1)) * fx;
    top + (bottom - top) * fy
}

/// Fractal value noise: `octaves` layers, each at twice the frequency (and period) of the last.
fn fbm(x: f32, y: f32, period: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm, mut f) = (0.0, 0.5, 0.0, 1.0f32);
    for o in 0..octaves {
        sum += amp * value_noise(x * f, y * f, period * f as i32, seed.wrapping_add(o * 7919));
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    sum / norm
}

/// Drops scattered round the middle: (x, y, radius), all in 0..1.
fn scatter_points(seed: u32, count: i32) -> Vec<(f32, f32, f32)> {
    (0..count)
        .map(|i| {
            let a = hash(i, 1, seed) * TAU;
            let d = hash(i, 2, seed).sqrt() * 0.38;
            (0.5 + a.cos() * d, 0.5 + a.sin() * d, 0.02 + 0.07 * hash(i, 3, seed).powi(2))
        })
        .collect()
}

/// One pixel of a tip picture, in its 0..1 coordinates, times the 1.5 a soft edge spans.
const PX: f32 = TIP_SIZE as f32 / 1.5;

/// A feather: its quill's foot, the point its spine bends towards and its tip (a quadratic curve,
/// in the picture's 0..1 coordinates), the share of the square its vane fills, how far along it its
/// vane reaches its full width and how far from its tip it starts to round off (shares of the vane's
/// length), how much of the spine is bare quill, and its seed.
struct Feather {
    foot: (f32, f32),
    bend: (f32, f32),
    tip: (f32, f32),
    share: f32,
    rise: f32,
    cap: f32,
    quill: f32,
    seed: u32,
}

/// A solid feather: a vane either side of its curved spine, widening from the quill and keeping its
/// width to a round end, one side wider, a few splits in its edge; its width found so that it fills
/// its share of the square.
fn feather(f: &Feather) -> Vec<u8> {
    const N: usize = 64;
    let spine: Vec<(f32, f32)> = (0..=N)
        .map(|k| {
            let t = k as f32 / N as f32;
            let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
            (a * f.foot.0 + b * f.bend.0 + c * f.tip.0, a * f.foot.1 + b * f.bend.1 + c * f.tip.1)
        })
        .collect();
    // each pixel's place against the spine: how far along (0 foot, 1 tip), how far off, which side
    let n = TIP_SIZE;
    let places: Vec<(f32, f32)> = (0..n * n)
        .map(|i| {
            let (x, y) = (((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / n as f32);
            let mut best = (f32::MAX, 0.0f32, 0.0f32);
            for (k, w) in spine.windows(2).enumerate() {
                let (Some(&(ax, ay)), Some(&(bx, by))) = (w.first(), w.get(1)) else { continue };
                let (dx, dy) = (bx - ax, by - ay);
                let len2 = (dx * dx + dy * dy).max(1e-9);
                let u = (((x - ax) * dx + (y - ay) * dy) / len2).clamp(0.0, 1.0);
                let (px, py) = (x - ax - dx * u, y - ay - dy * u);
                let d2 = px * px + py * py;
                if d2 < best.0 {
                    let side = if dx * py - dy * px >= 0.0 { 1.0 } else { -1.0 };
                    best = (d2, (k as f32 + u) / N as f32, side * d2.sqrt());
                }
            }
            (best.1, best.2)
        })
        .collect();
    let cover = |width: f32| -> Vec<f32> {
        places
            .iter()
            .map(|&(t, off)| {
                // the vane: none on the bare quill, widening over its rise, round over its cap
                let along = ((t - f.quill) / (1.0 - f.quill).max(1e-3)).clamp(0.0, 1.0);
                let grow = (along / f.rise.max(1e-3)).clamp(0.0, 1.0).sqrt();
                let over = (along - (1.0 - f.cap)).max(0.0) / f.cap.max(1e-3);
                let profile = if t < f.quill { 0.0 } else { grow * (1.0 - over * over).max(0.0).sqrt() };
                let side = if off >= 0.0 { 1.0 } else { 0.8 };
                // splits: thin wedges cut into the edge at a slant, a few each side
                let k = (along * 9.0 + if off >= 0.0 { 0.0 } else { 0.5 }).fract();
                let split = hash((along * 9.0) as i32, i32::from(off >= 0.0), f.seed) > 0.55 && k < 0.12;
                let reach = width * profile * side * if split { 0.45 } else { 1.0 };
                let vane = smooth((reach - off.abs()) * PX * 0.75);
                let quill = smooth((0.012 - off.abs()) * PX * 0.75) * if t < 0.97 { 1.0 } else { 0.0 };
                vane.max(quill)
            })
            .collect()
    };
    let filled = |c: &[f32]| c.iter().filter(|&&v| v > 0.5).count() as f32 / c.len().max(1) as f32;
    let (mut lo, mut hi) = (0.01f32, 0.5f32);
    for _ in 0..18 {
        let mid = (lo + hi) / 2.0;
        if filled(&cover(mid)) < f.share {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    cover((lo + hi) / 2.0).iter().map(|&v| (v.clamp(0.0, 1.0) * 255.0).round() as u8).collect()
}

/// A leaf of a cluster: from its foot (`x`, `y`) along `angle` (radians, 0 to the right, y down).
struct Leaf {
    x: f32,
    y: f32,
    angle: f32,
    length: f32,
    width: f32,
    seed: u32,
}

impl Leaf {
    /// How much of the pixel at (`x`, `y`) the leaf covers: an oval widest past its middle, its tip
    /// rounded, its rim ragged, its edge a pixel soft.
    fn cover(&self, x: f32, y: f32) -> f32 {
        let (c, s) = (self.angle.cos(), self.angle.sin());
        let (dx, dy) = (x - self.x, y - self.y);
        let u = (dx * c + dy * s) / self.length;
        let v = -dx * s + dy * c;
        if !(0.0..=1.0).contains(&u) {
            return 0.0;
        }
        let side = if v < 0.0 { 0.0 } else { 3.0 };
        let ragged = 1.0 + 0.3 * (fbm(u * 9.0 + 1.0, side, 64, 2, self.seed) - 0.5);
        let half = self.width * 0.5 * (u * PI).sin().powf(0.6) * (0.88 + 0.24 * u) * ragged;
        smooth((half - v.abs()) * PX + 0.5)
    }
}

/// The distance from (`x`, `y`) to the nearest edge of the polygon `corners`, and whether the
/// point is inside it.
fn polygon(corners: &[(f32, f32)], x: f32, y: f32) -> (f32, bool) {
    let mut inside = false;
    let mut best = f32::MAX;
    let n = corners.len();
    for i in 0..n {
        let (Some(&a), Some(&b)) = (corners.get(i), corners.get((i + 1) % n)) else { continue };
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let len2 = (ex * ex + ey * ey).max(1e-12);
        let t = (((x - a.0) * ex + (y - a.1) * ey) / len2).clamp(0.0, 1.0);
        let (px, py) = (a.0 + ex * t - x, a.1 + ey * t - y);
        best = best.min((px * px + py * py).sqrt());
    }
    (best, inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_splatter_wash_pictures_hold_the_measured_paint() {
        // measured on the pictures we match: each one's share of its square holding paint, the
        // paint's middle value there and its spread
        for (id, share, middle) in [
            (tip::SPLASH_A, 0.452, 0.192),
            (tip::SPLASH_B, 0.108, 0.51),
            (tip::SPLASH_C, 0.581, 0.329),
            (tip::SPLASH_D, 0.445, 0.157),
            (tip::SPLASH_E, 0.344, 0.463),
        ] {
            let px = tip_image(id).unwrap().pixels().to_vec();
            let mut inside: Vec<f32> = px.iter().map(|&v| f32::from(v) / 255.0).filter(|&v| v > 0.02).collect();
            inside.sort_by(f32::total_cmp);
            let got = inside.len() as f32 / px.len() as f32;
            let mid = inside[inside.len() / 2];
            assert!((got - share).abs() < 0.02, "picture {id}: {got} of it holds paint, measured {share}");
            assert!((mid - middle).abs() < 0.04, "picture {id}: its paint's middle {mid}, measured {middle}");
        }
        // the splash of drops: their insides solid
        let drops = tip_image(tip::SPLASH_B).unwrap().pixels();
        assert!(drops.iter().filter(|&&v| v == 255).count() > 300);
    }

    #[test]
    fn sparkle_rays_are_thin_all_along() {
        // measured: the sparkles' rays about a pixel wide at the row's scale (a 29 px sparkle there),
        // bright near the middle and fading out, not widening wedges
        let px = tip_image(tip::SPARKLE).unwrap().pixels();
        let n = TIP_SIZE;
        let at = |x: usize, y: usize| px[y * n + x] as f32 / 255.0;
        let mid = n / 2;
        // the ray's width (pixels above half its peak) across the horizontal ray at two places
        let width = |x: usize| {
            let peak = (mid - 8..mid + 8).map(|y| at(x, y)).fold(0.0, f32::max);
            (0..n).filter(|&y| at(x, y) > peak / 2.0).count() as f32 / n as f32
        };
        let (near, far) = (width(mid + n / 8), width(mid + n * 3 / 8));
        assert!(near < 0.06 && far < 0.06 && (near - far).abs() <= 2.0 / n as f32, "widths {near} {far}");
        // bright near the middle, faint near its end
        assert!(at(mid + n / 8, mid) > 3.0 * at(mid + n * 3 / 8, mid), "the ray fades out");
        // the paint the whole picture holds (0.046 with widening rays, 0.039 now)
        let ink = px.iter().map(|&v| v as f32 / 255.0).sum::<f32>() / (n * n) as f32;
        assert!(ink < 0.042, "ink {ink}");
    }

    #[test]
    fn the_blotches_cloud_and_feathers_hold_the_measured_paint() {
        // measured on the pictures we match: each one's share of its square holding paint and the
        // paint's middle value there (the bristle blender's faint blotches, the cloud's soft heap)
        for (id, share, middle) in [(tip::BLOTCHES, 0.593, 0.153), (tip::CLOUD, 0.693, 0.392)] {
            let px = tip_image(id).unwrap().pixels().to_vec();
            let mut inside: Vec<f32> = px.iter().map(|&v| f32::from(v) / 255.0).filter(|&v| v > 0.02).collect();
            inside.sort_by(f32::total_cmp);
            let got = inside.len() as f32 / px.len() as f32;
            let mid = inside[inside.len() / 2];
            assert!((got - share).abs() < 0.02, "picture {id}: {got} of it holds paint, measured {share}");
            assert!((mid - middle).abs() < 0.04, "picture {id}: its paint's middle {mid}, measured {middle}");
            // the blotches never past 0.62 (measured: at most 0.624)
            if id == tip::BLOTCHES {
                assert!(inside[inside.len() - 1] < 0.64);
            }
        }
        // the four feathers: solid, each filling its measured share of the square and as long against
        // its width as measured (4 standard deviations along its longest axis over across it: 2.49,
        // 3.35, 2.33, 2.69); was 2.74, 2.14, 2.47, 1.82, fat leaves that the tip's 1.52 stretch made
        // squat on the canvas (its marks 1.43 times as long as wide, the reference's 2.27)
        for (id, share, long) in [
            (tip::FEATHER, 0.30, 2.49),
            (tip::FEATHER_B, 0.22, 3.35),
            (tip::FEATHER_C, 0.19, 2.33),
            (tip::FEATHER_D, 0.26, 2.69),
        ] {
            let image = tip_image(id).unwrap();
            let px = image.pixels();
            let held = px.iter().filter(|&&v| v > 127).count() as f32 / px.len() as f32;
            let solid = px.iter().filter(|&&v| v == 255).count() as f32 / px.len() as f32;
            assert!((held - share).abs() < 0.02, "feather {id}: {held} of its square, measured {share}");
            assert!(solid > 0.8 * held, "feather {id} solid: {solid} of {held}");
            let n = TIP_SIZE;
            let pts: Vec<(f32, f32)> =
                (0..n * n).filter(|&i| px[i] > 127).map(|i| ((i % n) as f32, (i / n) as f32)).collect();
            let m = pts.len() as f32;
            let (mx, my) = (pts.iter().map(|p| p.0).sum::<f32>() / m, pts.iter().map(|p| p.1).sum::<f32>() / m);
            let (mut xx, mut yy, mut xy) = (0.0f32, 0.0f32, 0.0f32);
            for &(x, y) in &pts {
                xx += (x - mx) * (x - mx) / m;
                yy += (y - my) * (y - my) / m;
                xy += (x - mx) * (y - my) / m;
            }
            let (tr, det) = (xx + yy, xx * yy - xy * xy);
            let disc = (tr * tr / 4.0 - det).max(0.0).sqrt();
            let ratio = ((tr / 2.0 + disc) / (tr / 2.0 - disc)).sqrt();
            assert!((ratio - long).abs() < 0.25, "feather {id}: {ratio} as long as wide, measured {long}");
        }
    }

    #[test]
    fn the_coarse_paper_has_the_measured_grain() {
        // measured on the paper we match: its grain holding 5 px across (correlation 0.5) and 2 down,
        // its finest part against its neighbours 0.05
        let p = paper_image(paper::COARSE).unwrap();
        let n = p.size().0;
        let v: Vec<f32> = p.pixels().iter().map(|&b| f32::from(b) / 255.0).collect();
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32;
        let corr = |dx: usize, dy: usize| {
            let mut sum = 0.0;
            for y in 0..n {
                for x in 0..n {
                    sum += (v[y * n + x] - mean) * (v[((y + dy) % n) * n + (x + dx) % n] - mean);
                }
            }
            sum / (n * n) as f32 / var
        };
        let across = (1..20).find(|&d| corr(d, 0) < 0.5).unwrap_or(20);
        let down = (1..20).find(|&d| corr(0, d) < 0.5).unwrap_or(20);
        assert!((4..=6).contains(&across) && down <= 2, "across {across}, down {down}");
        // the finest part: each pixel less its neighbours' mean
        let mut fine = 0.0;
        for y in 0..n {
            for x in 0..n {
                let at = |dx: usize, dy: usize| v[((y + dy) % n) * n + (x + dx) % n];
                let around = (at(1, 0) + at(n - 1, 0) + at(0, 1) + at(0, n - 1)) / 4.0;
                fine += (at(0, 0) - around).powi(2);
            }
        }
        let fine = (fine / (n * n) as f32).sqrt();
        assert!(fine > 0.035, "the finest grain {fine}");
    }

    /// A tip's mean, and the radius (a share of half its side) holding 99 % of its ink.
    fn mean_and_reach(id: u16) -> (f32, f32) {
        let px = tip_image(id).unwrap().pixels().to_vec();
        let n = TIP_SIZE;
        let mut by_r: Vec<(f32, f32)> = (0..n * n)
            .map(|i| {
                let (x, y) = (((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / n as f32);
                (radius(x, y), f32::from(px[i]) / 255.0)
            })
            .collect();
        by_r.sort_by(|a, b| a.0.total_cmp(&b.0));
        let total: f32 = by_r.iter().map(|p| p.1).sum();
        let mut sum = 0.0;
        let reach = by_r.iter().find(|p| {
            sum += p.1;
            sum >= 0.99 * total
        });
        (total / (n * n) as f32, reach.map_or(0.0, |p| p.0))
    }

    #[test]
    fn the_blots_and_the_fine_bristles_hold_their_measured_ink() {
        // measured on the pictures they stand for (their means; the blots' reaches fitted to the
        // measured strokes)
        // the soft blot's fall: 0.56 at half way, 0.14 at 0.7 (measured)
        let ring = |id: u16, r0: f32| {
            let px = tip_image(id).unwrap().pixels().to_vec();
            let n = TIP_SIZE;
            let (mut sum, mut count) = (0.0, 0.0);
            for (i, p) in px.iter().enumerate() {
                let r = radius(((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / n as f32);
                if (r0..r0 + 0.1).contains(&r) {
                    sum += f32::from(*p) / 255.0;
                    count += 1.0;
                }
            }
            sum / count
        };
        let (half, out) = (ring(tip::SOFT_BLOT, 0.5), ring(tip::SOFT_BLOT, 0.7));
        assert!((half - 0.56).abs() < 0.08 && (out - 0.14).abs() < 0.07, "soft blot {half} {out}");
        // the ink blot's rim soft and wide (fitted to the bleeding ink's band edges, falling over
        // 12-20 px): solid only within half its square, gone by 0.9
        let (mean, reach) = mean_and_reach(tip::INK_BLOT);
        assert!(mean > 0.24 && mean < 0.45 && (0.75..0.98).contains(&reach), "ink blot {mean} {reach}");
        let (inner, rim) = (ring(tip::INK_BLOT, 0.2), ring(tip::INK_BLOT, 0.7));
        assert!(inner > 0.7 && rim > 0.05 && rim < 0.45, "ink blot {inner} {rim}");
        let (mean, reach) = mean_and_reach(tip::BLEED_HALO);
        assert!(mean > 0.44 && reach > 0.9, "bleed halo {mean} {reach}");
        // the fine bristles an upright oval 0.72 as wide as tall
        let px = tip_image(tip::FINE_BRISTLE).unwrap().pixels().to_vec();
        let n = TIP_SIZE;
        let across = (0..n).filter(|x| px[n / 2 * n + x] > 128).count() as f32;
        let down = (0..n).filter(|y| px[y * n + n / 2] > 128).count() as f32;
        assert!((across / down - 0.72).abs() < 0.08, "{across} x {down}");
    }

    #[test]
    fn the_fallen_leaves_are_solid_leaves_of_three_sizes() {
        // measured (the fallen leaves' preview row): solid leaves, 8 to 26 px across in one row: our
        // pictures hold leaves of three sizes
        let n = TIP_SIZE;
        let stats = |id: u16| {
            let px = tip_image(id).unwrap().pixels().to_vec();
            let inked: Vec<f32> = px.iter().filter(|v| **v > 40).map(|v| f32::from(*v) / 255.0).collect();
            let rows: Vec<usize> = (0..n).filter(|y| (0..n).any(|x| px[y * n + x] > 128)).collect();
            let span = rows.last().copied().unwrap_or(0).saturating_sub(rows.first().copied().unwrap_or(0));
            (inked.iter().sum::<f32>() / inked.len().max(1) as f32, span as f32 / n as f32)
        };
        let (a, b, c) = (stats(tip::FALLEN_A), stats(tip::FALLEN_B), stats(tip::FALLEN_C));
        for (mean, _) in [a, b, c] {
            assert!(mean > 0.7, "solid: {mean}");
        }
        assert!(a.1 > 0.5 && (b.1 / a.1 - 0.68).abs() < 0.12 && (c.1 / a.1 - 0.44).abs() < 0.1, "{a:?} {b:?} {c:?}");
    }

    #[test]
    fn the_fallen_leaves_hold_a_light_fill_inside_dark_lines() {
        // measured (their pictures): opaque leaves, a light fill about seven eighths of each (0.83 to
        // 0.87) inside dark lines (0.11 to 0.13); the other pictures one colour
        for id in [tip::FALLEN_A, tip::FALLEN_B, tip::FALLEN_C] {
            let t = tip_image(id).unwrap();
            assert!(t.has_tone());
            let n = TIP_SIZE;
            let (mut fill, mut lines) = (0usize, 0usize);
            for y in 0..n {
                for x in 0..n {
                    if t.pixels()[y * n + x] < 230 {
                        continue;
                    }
                    let tone = t.tone((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32).unwrap();
                    if tone >= 0.5 { fill += 1 } else { lines += 1 }
                }
            }
            let share = lines as f32 / (fill + lines) as f32;
            assert!((0.08..=0.17).contains(&share), "{id}: lines {share}");
        }
        assert!(!tip_image(tip::LEAF_A).unwrap().has_tone() && !tip_image(tip::INK_BLOT).unwrap().has_tone());
        assert_eq!(tip_image(tip::INK_BLOT).unwrap().tone(0.5, 0.5), None);
    }

    /// The columns and rows of tip picture `id` holding paint (a pixel over half), as shares of its
    /// side, and the share of its painted pixels that are its dark lines.
    fn spans_and_lines(id: u16) -> (f32, f32, f32) {
        let t = tip_image(id).unwrap();
        let n = TIP_SIZE;
        let (mut cols, mut rows) = (vec![false; n], vec![false; n]);
        let (mut fill, mut lines) = (0usize, 0usize);
        for (k, &p) in t.pixels().iter().enumerate() {
            if p < 128 {
                continue;
            }
            let (x, y) = (k % n, k / n);
            if let Some(c) = cols.get_mut(x) {
                *c = true;
            }
            if let Some(r) = rows.get_mut(y) {
                *r = true;
            }
            let tone = t.tone((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32).unwrap_or(1.0);
            if tone >= 0.5 { fill += 1 } else { lines += 1 }
        }
        let span = |v: &[bool]| {
            let first = v.iter().position(|&b| b).unwrap_or(0);
            let last = v.iter().rposition(|&b| b).unwrap_or(0);
            (last + 1 - first) as f32 / n as f32
        };
        (span(&cols), span(&rows), lines as f32 / (fill + lines).max(1) as f32)
    }

    #[test]
    fn the_rubble_is_light_slabs_inside_dark_lines_nearly_as_long_as_the_picture() {
        // measured: light faces inside dark lines (about a sixth of the painted pixels); in a preview
        // row the pieces 16-19 px long and 5-7 px across in 18 px dabs, some chips beside them
        for id in [tip::STONE_A, tip::STONE_B, tip::STONE_C, tip::STONE_D] {
            assert!(tip_image(id).unwrap().has_tone(), "{id}");
            let (across, down, lines) = spans_and_lines(id);
            assert!((0.08..=0.3).contains(&lines), "{id}: lines {lines}");
            assert!(across > 0.8, "{id}: across {across}");
            if id != tip::STONE_C {
                assert!(down < across * 0.75, "{id}: {down} down, {across} across");
            }
        }
    }

    #[test]
    fn the_leaves_stand_apart_round_a_bare_middle() {
        // measured: four to six oval leaves splayed like a hand, their feet apart (no stems)
        for id in [tip::LEAF_A, tip::LEAF_B, tip::LEAF_C] {
            let t = tip_image(id).unwrap();
            let mid = TIP_SIZE / 2;
            assert!(t.pixels()[mid * TIP_SIZE + mid] < 32, "{id}");
            let (across, down, _) = spans_and_lines(id);
            assert!(across > 0.5 && down > 0.5, "{id}: {across} x {down}");
        }
    }

    #[test]
    fn the_second_grass_picture_is_three_short_tufts() {
        // measured: the second picture sparse, short blades in a few small tufts along its foot
        let t = tip_image(tip::GRASS_B).unwrap();
        let n = TIP_SIZE;
        let painted = |x: usize, y0: usize, y1: usize| (y0..y1).any(|y| t.pixels()[y * n + x] > 128);
        assert!((0..n).all(|x| !painted(x, 0, n * 2 / 5)), "the top bare");
        let runs = (0..n).filter(|&x| painted(x, 0, n) && (x == 0 || !painted(x - 1, 0, n))).count();
        assert!(runs >= 3, "{runs} tufts");
    }

    #[test]
    fn every_tip_is_drawn_with_paint_in_it_and_ink_off_its_corners() {
        for id in 0..tip::COUNT as u16 {
            let t = tip_image(id).unwrap();
            let px = t.pixels();
            assert_eq!(px.len(), t.side() * t.side());
            let painted = px.iter().filter(|&&p| p > 32).count();
            assert!(painted > 40, "tip {id} ({}) is nearly empty: {painted}", TIP_NAMES[id as usize]);
            // no paint in the very corners, so a turned tip has no square edges
            assert!(px[0] < 40 && px[px.len() - 1] < 40, "tip {id}");
        }
        assert!(tip_image(tip::COUNT as u16).is_none());
    }

    #[test]
    fn the_mechanical_pencils_lead_is_shaped_as_measured() {
        // measured: a frame 58 x 71, 0.86 through its middle third with a hole there (a tenth of it
        // at 0.35), its mass 0.55 of the way across, 0.45 of its frame painted (ours 0.53: the lines
        // need it); before, a round even picture: no holes, its mass in the middle
        let px: Vec<f32> = tip_image(tip::PENCIL_B).unwrap().pixels().iter().map(|&p| f32::from(p) / 255.0).collect();
        let n = TIP_SIZE;
        let at = |x: usize, y: usize| px[y * n + x];
        let fw = (n as f32 * 58.0 / 71.0).round() as usize;
        let fx0 = (n - fw) / 2;
        let outside = (0..n)
            .flat_map(|y| (0..fx0).chain(fx0 + fw..n).map(move |x| (x, y)))
            .map(|(x, y)| at(x, y))
            .fold(0.0, f32::max);
        assert!(outside < 0.05, "paint outside its frame: {outside}");
        let across = (fx0..fx0 + fw).filter(|&x| (0..n).any(|y| at(x, y) > 0.1)).count() as f32 / fw as f32;
        let down = (0..n).filter(|&y| (fx0..fx0 + fw).any(|x| at(x, y) > 0.1)).count() as f32 / n as f32;
        // (measured: paint across all of it, thinly at one side; ours over 0.78 of it)
        assert!(across > 0.75 && down > 0.9, "{across} across, {down} down");
        let frame: Vec<(usize, usize)> = (0..n).flat_map(|y| (fx0..fx0 + fw).map(move |x| (x, y))).collect();
        let mass: f32 = frame.iter().map(|&(x, y)| at(x, y)).sum();
        let mean = mass / frame.len() as f32;
        assert!((mean - 0.53).abs() < 0.04, "its frame's mean {mean}");
        let lean = frame.iter().map(|&(x, y)| at(x, y) * (x - fx0) as f32).sum::<f32>() / mass / fw as f32;
        assert!(lean > 0.53 && lean < 0.62, "its mass {lean} of the way across");
        let mut mid: Vec<f32> = (n / 3..2 * n / 3)
            .flat_map(|y| (fx0 + fw / 3..fx0 + 2 * fw / 3).map(move |x| (x, y)))
            .map(|(x, y)| at(x, y))
            .collect();
        let m = mid.iter().sum::<f32>() / mid.len() as f32;
        mid.sort_by(f32::total_cmp);
        assert!((m - 0.86).abs() < 0.06, "its middle third {m}");
        assert!(mid[mid.len() / 10] < 0.5, "no hole in its middle third: {}", mid[mid.len() / 10]);
    }

    #[test]
    fn the_pencils_side_is_a_coarse_grain_as_measured() {
        // measured: a frame 31 x 81, its paint across the whole width and from 26 to 73 down, 0.62
        // through the frame's middle third, half of it solid and half clear (a tenth of it at 0, half
        // at 1), 0.61 at its head and 0.39 at its foot
        let px: Vec<f32> =
            tip_image(tip::PENCIL_SIDE).unwrap().pixels().iter().map(|&p| f32::from(p) / 255.0).collect();
        let n = TIP_SIZE;
        let at = |x: usize, y: usize| px[y * n + x];
        let painted = |x: usize, y: usize| at(x, y) > 0.1;
        let across: Vec<usize> = (0..n).filter(|&x| (0..n).any(|y| painted(x, y))).collect();
        let down: Vec<usize> = (0..n).filter(|&y| (0..n).any(|x| painted(x, y))).collect();
        let (x0, x1, y0, y1) = (across[0], across[across.len() - 1], down[0], down[down.len() - 1]);
        let wide = (x1 - x0 + 1) as f32 / n as f32;
        let (top, foot) = (y0 as f32 / n as f32, (y1 + 1) as f32 / n as f32);
        assert!((wide - 30.0 / 81.0).abs() < 0.03, "{wide} as wide as the square");
        assert!((top - 26.0 / 81.0).abs() < 0.03 && (foot - 74.0 / 81.0).abs() < 0.03, "{top}..{foot}");
        // the frame's middle third (the frame 31/81 of the square wide, centred)
        let (fx0, fw) = ((n as f32 * (1.0 - 31.0 / 81.0) / 2.0) as usize, (n as f32 * 31.0 / 81.0) as usize);
        let mut mid: Vec<f32> = Vec::new();
        for y in n / 3..2 * n / 3 {
            for x in fx0 + fw / 3..fx0 + 2 * fw / 3 {
                mid.push(at(x, y));
            }
        }
        let mean = mid.iter().sum::<f32>() / mid.len() as f32;
        mid.sort_by(f32::total_cmp);
        assert!((mean - 0.62).abs() < 0.06, "its middle third {mean}");
        assert!(mid[mid.len() / 10] < 0.05 && mid[mid.len() / 2] > 0.95, "solid and clear, not grey");
        let band = |k: usize| {
            let (a, b) = (y0 + (y1 + 1 - y0) * k / 10, y0 + (y1 + 1 - y0) * (k + 1) / 10);
            (a..b).flat_map(|y| (x0..=x1).map(move |x| (x, y))).map(|(x, y)| at(x, y)).sum::<f32>()
                / ((b - a) * (x1 + 1 - x0)) as f32
        };
        let rows: Vec<f32> = (0..10).map(band).collect();
        let measured = [0.61, 0.61, 0.59, 0.64, 0.62, 0.61, 0.57, 0.51, 0.47, 0.39];
        let off = rows.iter().zip(measured).map(|(r, m)| (r - m).abs()).sum::<f32>() / 10.0;
        assert!(off < 0.08, "its rows {rows:?}, measured {measured:?}");
        assert!(rows[9] < 0.75 * rows[..4].iter().sum::<f32>() / 4.0, "thinning toward its foot: {rows:?}");
    }

    #[test]
    fn the_spray_pictures_lay_as_little_ink_as_measured() {
        let ink =
            |id: u16| tip_image(id).map_or(0.0, |t| t.pixels().iter().map(|&p| f32::from(p) / 255.0).sum::<f32>());
        let whole = (TIP_SIZE * TIP_SIZE) as f32;
        // the spatter's drops: one each, from a big one to a speck (measured: specks a few pixels of
        // a 20 px particle), the first at most a third of the picture
        let drops = [tip::SPATTER_A, tip::SPATTER_B, tip::SPATTER_C, tip::SPATTER_D, tip::SPATTER_E].map(ink);
        assert!(drops.windows(2).all(|w| w[0] > w[1]), "{drops:?}");
        assert!(drops[0] < whole / 3.0 && drops[4] < whole / 40.0, "{drops:?}");
        // the bleed spray's blot is fine specks: well under half of its disc painted
        let disc = whole * std::f32::consts::PI / 4.0;
        assert!(ink(tip::SPRAY_BLEED) < disc * 0.4, "{}", ink(tip::SPRAY_BLEED) / disc);
        // the grass's blades taper to their feet: the picture's last rows nearly empty
        for id in [tip::GRASS, tip::GRASS_B] {
            let px = tip_image(id).map(|t| t.pixels().to_vec()).unwrap_or_default();
            let row = |y: usize| px[y * TIP_SIZE..(y + 1) * TIP_SIZE].iter().filter(|&&p| p > 128).count();
            assert!(row(TIP_SIZE - 2) <= 2, "{id}: {}", row(TIP_SIZE - 2));
            assert!((40..90).any(|y| row(y) > 4), "{id}");
        }
        // the leaves: solid broad leaves round a foot, a good part of the picture painted
        for id in [tip::LEAF_A, tip::LEAF_B, tip::LEAF_C] {
            let painted = ink(id) / whole;
            assert!((0.12..0.6).contains(&painted), "{id}: {painted}");
        }
    }

    #[test]
    fn tips_read_back_at_any_size_and_zero_outside() {
        let t = tip_image(tip::SOFT_GLOW).unwrap();
        assert!(t.sample(0.5, 0.5, 1.0 / 128.0) > 0.9);
        // a small dab reads a smaller copy: softer, but still paint in the middle
        let small = t.sample(0.5, 0.5, 1.0 / 4.0);
        assert!(small > 0.2 && small < t.sample(0.5, 0.5, 1.0 / 128.0), "{small}");
        assert_eq!(t.sample(-0.1, 0.5, 0.01), 0.0);
        assert_eq!(t.sample(f32::NAN, 0.5, 0.01), 0.0);
        assert!(t.sample(0.98, 0.5, 0.01) < 0.05);
    }

    #[test]
    fn papers_tile_and_vary() {
        for id in 0..paper::COUNT as u16 {
            let p = paper_image(id).unwrap();
            let n = p.size().0;
            assert_eq!(p.pixels().len(), n * n);
            let (lo, hi) = p.pixels().iter().fold((255u8, 0u8), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            assert!(hi - lo > 80, "paper {id} is flat: {lo}..{hi}");
            // the same a whole tile along
            assert!((p.sample(3.3, 7.7) - p.sample(3.3 + n as f32, 7.7 - n as f32)).abs() < 1e-5);
        }
        assert!(paper_image(paper::COUNT as u16).is_none());
        assert_eq!(TIP_NAMES.len(), tip::COUNT);
    }

    #[test]
    fn pictures_brought_in_take_numbers_after_ours_and_keep_their_shape() {
        // a tall black shape on clear (as a tip picture's thumbnail is), 20 x 40
        let (w, h) = (20usize, 40usize);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                rgba[(y * w + x) * 4 + 3] = 255;
            }
        }
        let tip = TipPicture::from_rgba(w, h, &rgba).paint;
        // (a small picture's pixels as whole blocks: four across each)
        assert_eq!(tip.len(), 160 * 160);
        // fitted in proportion: the middle column painted top to bottom, the sides clear
        let at = |x: usize, y: usize| tip[y * 160 + x];
        assert!(at(80, 0) > 250 && at(80, 159) > 250 && at(40, 80) > 250 && at(119, 80) > 250);
        assert!(at(39, 80) == 0 && at(120, 80) == 0);
        // dark on white reads the same as dark on clear
        let mut white = vec![255u8; 4 * 4 * 4];
        white[..4].copy_from_slice(&[0, 0, 0, 255]);
        let c = coverage(4, 4, &white);
        assert!((c[0] - 1.0).abs() < 1e-6 && c[1].abs() < 1e-6);
        let id = add_tip(tip.clone(), "Tall").unwrap();
        assert!(id >= ADDED);
        assert_eq!(add_tip(tip, "Again"), Some(id), "the same picture keeps its number");
        assert_eq!(tip_name(id), "Tall");
        assert!(tip_image(id).unwrap().sample(0.5, 0.5, 1.0 / 128.0) > 0.99);
        assert!(add_tip(vec![0; 10], "wrong size").is_none());
        // a paper: paint holds where the picture is light
        let mut checker = vec![0u8; 8 * 8 * 4];
        for i in 0..64 {
            let dark = (i % 8 + i / 8) % 2 == 0;
            checker[i * 4..i * 4 + 4].copy_from_slice(if dark { &[0, 0, 0, 255] } else { &[255, 255, 255, 255] });
        }
        let paper = PaperPicture::from_pattern(8, 8, &checker).pixels;
        assert_eq!(paper.len(), 64, "at its own size");
        assert!(paper[0] == 0 && paper[1] == 255, "{} {}", paper[0], paper[1]);
        let pid = add_paper(paper, "Checks").unwrap();
        assert!(paper_image(pid).is_some() && added_papers().iter().any(|(i, n)| *i == pid && n == "Checks"));
        assert_eq!(paper_name(pid), "Checks");
        assert!(tip_image(ADDED + 4000).is_none());
    }

    #[test]
    fn a_picture_brought_in_keeps_its_own_detail() {
        // lines a pixel wide, two pixels apart, 300 x 150: at 128 a side they ran into one grey
        let (w, h) = (300usize, 150usize);
        let rgba: Vec<u8> = (0..w * h).flat_map(|i| [0, 0, 0, if i % w % 2 == 0 { 255 } else { 0 }]).collect();
        let id = add_tip_picture(TipPicture::from_rgba(w, h, &rgba), "Fine lines").unwrap();
        let t = tip_image(id).unwrap();
        assert_eq!(t.side(), 300);
        let row = |x: usize| t.pixels()[150 * 300 + x];
        assert!((0..300).all(|x| row(x) == if x % 2 == 0 { 255 } else { 0 }));
        assert_eq!((t.pixels()[74 * 300], t.pixels()[75 * 300], t.pixels()[225 * 300]), (0, 255, 0));
        // its smaller copies stay as dark (sides that don't halve evenly among them)
        assert!((t.sample(0.5, 0.5, 1.0 / 9.0) - 0.5).abs() < 0.03, "{}", t.sample(0.5, 0.5, 1.0 / 9.0));
        // a larger one comes down to the most kept
        assert_eq!(TipPicture::from_paint(2000, 1000, &vec![255; 2_000_000]).side, MOST_TIP_SIDE);
        assert!(add_tip(vec![0; 600 * 600], "too large").is_none());
    }

    #[test]
    fn light_parts_and_colours_of_a_picture_are_kept() {
        // left half black, right half white, a clear row at the foot: the white part paints too, in the
        // sub colour (it came in as nothing)
        let picture = |right: [u8; 4]| -> Vec<u8> {
            (0..200 * 200)
                .flat_map(|i| match (i % 200 < 100, i / 200 < 199) {
                    (_, false) => [255, 255, 255, 0],
                    (true, _) => [0, 0, 0, 255],
                    (false, _) => right,
                })
                .collect()
        };
        let two = TipPicture::from_rgba(200, 200, &picture([255, 255, 255, 255]));
        assert!(two.colours.is_none());
        let id = add_tip_picture(two, "Two tones").unwrap();
        let t = tip_image(id).unwrap();
        assert!(t.sample(0.25, 0.5, 0.0) > 0.99 && t.sample(0.75, 0.5, 0.0) > 0.99);
        assert_eq!((t.tone(0.25, 0.5), t.tone(0.75, 0.5), t.colour(0.75, 0.5)), (Some(0.0), Some(1.0), None));
        // black alone: one colour, no tones
        assert!(TipPicture::from_rgba(200, 200, &picture([9, 9, 9, 200])).tone.is_none());
        // a picture of colours keeps them
        let red = add_tip_picture(TipPicture::from_rgba(200, 200, &picture([200, 20, 30, 255])), "Red").unwrap();
        let c = tip_image(red).unwrap().colour(0.75, 0.5).unwrap();
        assert!((c[0] - 200.0 / 255.0).abs() < 0.01 && (c[1] - 20.0 / 255.0).abs() < 0.01, "{c:?}");
        assert!(id != red);
    }

    #[test]
    fn a_paper_keeps_its_size_and_proportion_and_says_how_much_it_covers() {
        // a paper of 4 x 2 pixels repeats every 4 across and every 2 down
        let on = [255, 255, 0, 0, 0, 0, 255, 255];
        let p = PaperPicture { width: 4, height: 2, across: 4.0, pixels: on.to_vec() };
        let small = paper_image(add_paper_picture(p, "Checks 4 x 2").unwrap()).unwrap();
        for y in 0..6 {
            for x in 0..12 {
                let want = f32::from(on[y % 2 * 4 + x % 4]) / 255.0;
                assert_eq!(small.sample(x as f32 + 0.5, y as f32 + 0.5), want, "{x} {y}");
            }
        }
        // a small picture of a paper 100 px across: each of its pixels covers ten
        let pixels: Vec<u8> = (0..100).map(|i| if i % 10 < 5 { 255 } else { 0 }).collect();
        let p = PaperPicture { width: 10, height: 10, across: 100.0, pixels };
        let wide = paper_image(add_paper_picture(p, "Wide").unwrap()).unwrap();
        assert_eq!((wide.sample(25.0, 40.0), wide.sample(75.0, 40.0), wide.sample(125.0, 940.0)), (1.0, 0.0, 1.0));
        assert!(add_paper_picture(PaperPicture { width: 3, height: 3, across: 3.0, pixels: vec![0; 8] }, "").is_none());
    }

    #[test]
    fn the_star_is_as_wide_as_its_tip() {
        // measured: the stars' biggest 58-59 px across at a size of 60
        let Some(t) = tip_image(tip::STAR) else { panic!("no star") };
        let n = TIP_SIZE;
        let px = t.pixels();
        let (mut x0, mut x1, mut y0, mut y1) = (n, 0, n, 0);
        for y in 0..n {
            for x in 0..n {
                if px[y * n + x] > 127 {
                    (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
                }
            }
        }
        let wide = (x1 + 1 - x0) as f32 / n as f32;
        assert!(wide > 0.95, "{wide}");
        // its outline's box in the middle, top to bottom
        let mid = (y0 + y1 + 1) as f32 / 2.0 / n as f32;
        assert!((mid - 0.5).abs() < 0.02, "{mid}");
    }
}
