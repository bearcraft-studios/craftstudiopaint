//! Filters: changes that look at each pixel's neighbours (as measured):
//!
//! - **Blur**: a 3 × 3 binomial (1 2 1 across and down); **blur (strong)**: (1 2 2 2 1) / 8 across
//!   and down; both rounded down.
//! - **Gaussian blur**: a gaussian of σ = strength / √(2 ln 255) (about 0.3 × the strength; the
//!   strength at least 2).
//! - **Motion blur**: an even (or a tapering) smear along a direction, 5 × the strength pixels long,
//!   centred on the pixel or behind or ahead of it.
//! - **Radial blur**: a smear along the line to its centre (the canvas's middle unless one is set),
//!   0.018 × the strength × the distance from it long.
//! - **Sharpen**: each pixel's colour pushed away from its drawn neighbours' (by a quarter of the
//!   difference from each, or 0.8 of it for **sharpen more**), rounded down; clear neighbours and
//!   those off the picture lend no colour.
//! - **Unsharp mask**: each channel pushed from its gaussian blur (σ as the gaussian blur's at the
//!   radius) by the strength / 100 (the push cut to whole levels), only where it differs from the
//!   blur by more than the threshold (fitted to the measured pixels within a level).
//! - **Adjust line width**: the drawn pixels grown or thinned by half the scale (rounded half up)
//!   on every side, hard edged, new pixels taking the colour of the drawing next to them.
//! - **Mosaic**: blocks the whole part of the size across, each the plain mean of its pixels'
//!   colours (a clear pixel counting as white) and opacities, rounded down.
//! - **Perlin noise**: octaves of gradient noise, their sum divided by the sum of their gains.
//! - **Distortions** (`crate::distort`): each pixel of the selection's box copied from another.
//!
//! Filters work on premultiplied pixels; inside a selection the change goes only as far as each
//! pixel is selected. Off the picture's edges the edge pixels repeat.

use crate::blocks::{Part, Plan, Watch, around, rework, side_for};
pub use crate::distort::Distortion;
use crate::geom::IRect;
use crate::raster::Raster;
use crate::selection::Selection;

/// Which way a motion blur smears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Both,
    Forward,
    Backward,
}

/// A filter with its settings.
#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    Blur,
    BlurStrong,
    /// Strength 0..200 (0 to 2 alike).
    Gaussian {
        strength: f32,
    },
    /// Strength (1..100), angle in degrees (clockwise on the screen), which way, and whether the
    /// smear tapers (Smooth) rather than being even (Box).
    Motion {
        strength: f32,
        angle: f32,
        direction: Direction,
        smooth: bool,
    },
    /// Strength (1..20), which way (towards or away from the centre), tapering, and the centre
    /// (in the picture's pixels; the picture's middle when none is set).
    Radial {
        strength: f32,
        direction: Direction,
        smooth: bool,
        centre: Option<(f32, f32)>,
    },
    Sharpen,
    SharpenMore,
    /// Radius, strength and threshold, each 0..255.
    Unsharp {
        radius: f32,
        strength: f32,
        threshold: f32,
    },
    /// Thicken (else thin) by `scale` (1..20) pixels across; `at_least_one` keeps every line at
    /// least a pixel wide.
    LineWidth {
        thicken: bool,
        scale: f32,
        at_least_one: bool,
    },
    /// Blocks the whole part of `size` (0.2..280) pixels across and down from the top left corner,
    /// each the mean of its pixels.
    Mosaic {
        size: f32,
    },
    /// Pinch, Twirl, Ripple, ZigZag and Polar coordinates over the selection's box.
    Distort(Distortion),
    /// Opaque grey clouds over the whole layer, whatever was on it: `repeat` layers of gradient
    /// noise (1..8), the first with cells `scale` pixels across (1..500), each next one half as
    /// wide and `attenuation` (0..1) as strong, their sum over the sum of their strengths,
    /// `amplitude` (0..2) about the middle grey, moved by `offset` pixels (-1000..1000).
    Perlin {
        scale: f32,
        amplitude: f32,
        attenuation: f32,
        repeat: f32,
        offset: (f32, f32),
    },
}

impl Filter {
    /// The undo step's name (the menu item's).
    pub fn name(&self) -> &'static str {
        match self {
            Filter::Blur => "Blur",
            Filter::BlurStrong => "Blur (strong)",
            Filter::Gaussian { .. } => "Gaussian blur",
            Filter::Motion { .. } => "Motion blur",
            Filter::Radial { .. } => "Radial blur",
            Filter::Sharpen => "Sharpen",
            Filter::SharpenMore => "Sharpen more",
            Filter::Unsharp { .. } => "Unsharp mask",
            Filter::LineWidth { .. } => "Adjust line width",
            Filter::Mosaic { .. } => "Mosaic",
            Filter::Perlin { .. } => "Perlin noise",
            Filter::Distort(d) => d.name(),
        }
    }

    /// `src` filtered (only as far as `selection` selects each pixel, when there is one).
    pub fn apply(&self, src: &Raster, selection: Option<&Selection>) -> Raster {
        self.work(src, selection, None, &Watch::default()).unwrap_or_else(|| src.clone())
    }

    /// As [`Filter::apply`], watched by `watch`: none when it was stopped. With `only`, no more than what
    /// lies in it is filtered.
    pub fn work(
        &self,
        src: &Raster,
        selection: Option<&Selection>,
        only: Option<IRect>,
        watch: &Watch,
    ) -> Option<Raster> {
        if src.is_clear() && !matches!(self, Filter::Perlin { .. }) {
            return Some(src.clone());
        }
        if let Filter::Distort(d) = self {
            return d.work(src, selection, false, only, watch);
        }
        let area = selection.map_or(src.bounds(), Selection::bounds).intersect(only.unwrap_or(src.bounds()));
        let plan = |reach: usize| Plan { area, selection, side: side_for(reach), clear_stays: true };
        // `make` run on a block and the pixels up to `reach` off it, its result cut to the block
        let near = |reach: usize, make: &(dyn Fn(&Image) -> Vec<u8> + Sync)| {
            let make = |block: IRect, part: &Part| part.cut(&make(&Image::of(part)), block);
            rework(src, &plan(reach), watch, |b| around(b, reach), make)
        };
        let mut r = match self {
            Filter::Blur => near(1, &|img| img.kernel(&[1, 2, 1], 4)),
            Filter::BlurStrong => near(2, &|img| img.kernel(&[1, 2, 2, 2, 1], 8)),
            Filter::Gaussian { strength } => {
                let blur = Blur::of(gaussian_sigma(strength.clamp(2.0, 200.0)));
                let make = |block: IRect, part: &Part| {
                    let level = |v: f32| v.round().clamp(0.0, 255.0) as u8;
                    blur.of_block(part, block).iter().flat_map(|p| p.map(level)).collect()
                };
                rework(src, &plan(blur.reach()), watch, |b| around(b, blur.reach()), make)
            }
            Filter::Unsharp { radius, strength, threshold } => {
                let sigma = gaussian_sigma(radius.clamp(0.0, 255.0));
                let (amount, threshold) = (strength.clamp(0.0, 255.0) / 100.0, threshold.clamp(0.0, 255.0));
                if sigma <= 0.0 || amount <= 0.0 {
                    return Some(src.clone());
                }
                let blur = Blur::of(sigma);
                // each channel pushed from its blur by `amount` × the difference, where that differs by
                // more than the threshold (measured)
                let make = |block: IRect, part: &Part| {
                    let mut out = part.cut(&part.px, block);
                    for (p, b) in out.as_chunks_mut::<4>().0.iter_mut().zip(blur.of_block(part, block)) {
                        for (o, b) in p.iter_mut().zip(b) {
                            let v = f32::from(*o);
                            let d = v - b;
                            if d.abs() > threshold {
                                *o = (v + (amount * d).trunc()).clamp(0.0, 255.0) as u8;
                            }
                        }
                    }
                    out
                };
                rework(src, &plan(blur.reach()), watch, |b| around(b, blur.reach()), make)
            }
            Filter::Motion { strength, angle, direction, smooth } => {
                let len = 5.0 * strength.clamp(1.0, 100.0);
                let a = angle.to_radians();
                let to = (a.cos() * len, a.sin() * len);
                let taps = Taps::new(tap_count(len), *direction, *smooth);
                let reads = |b: IRect| smear_reads(b, *direction, |_, _| to);
                let make = |b: IRect, part: &Part| taps.everywhere(&Edged::of(part, reads(b)), b, to);
                rework(src, &plan(200), watch, reads, make)
            }
            Filter::Radial { strength, direction, smooth, centre } => {
                let middle = (src.width() as f32 / 2.0, src.height() as f32 / 2.0);
                let (cx, cy) = centre.filter(|(x, y)| x.is_finite() && y.is_finite()).unwrap_or(middle);
                let k = RADIAL_PER_STRENGTH * strength.clamp(1.0, 20.0);
                let to = |x: f32, y: f32| ((x - cx) * k, (y - cy) * k);
                let reads = |b: IRect| smear_reads(b, *direction, to);
                let make = |b: IRect, part: &Part| smear(&Edged::of(part, reads(b)), b, *direction, *smooth, to);
                rework(src, &plan(200), watch, reads, make)
            }
            Filter::Sharpen => near(1, &|img| img.sharpen(0.25)),
            Filter::SharpenMore => near(1, &|img| img.sharpen(0.8)),
            Filter::LineWidth { thicken, scale, at_least_one } => {
                let steps = line_width_steps(*scale);
                near(steps, &|img| img.line_width(*thicken, steps, *at_least_one))
            }
            Filter::Mosaic { size } => {
                let size = size.clamp(0.2, 280.0).floor() as i32;
                if size < 2 || area.is_empty() {
                    return Some(src.clone());
                }
                let cells = Cells::of(src, area, size, watch)?;
                // (paint reaches into an empty block from the rest of its cell)
                let plan = Plan { clear_stays: false, ..plan(0) };
                rework(src, &plan, watch, |_| IRect::EMPTY, |block, _| cells.block(block))
            }
            // its own way, above
            Filter::Distort(_) => return Some(src.clone()),
            Filter::Perlin { scale, amplitude, attenuation, repeat, offset } => {
                let clouds = Clouds {
                    scale: scale.clamp(1.0, 500.0),
                    amplitude: amplitude.clamp(0.0, 2.0),
                    attenuation: attenuation.clamp(0.0, 1.0),
                    repeat: repeat.clamp(1.0, 8.0).round() as u32,
                    offset: (offset.0.clamp(-1000.0, 1000.0), offset.1.clamp(-1000.0, 1000.0)),
                };
                let plan = Plan { clear_stays: false, ..plan(0) };
                rework(src, &plan, watch, |_| IRect::EMPTY, |block, _| clouds.block(block))
            }
        }?;
        r.drop_clear_tiles();
        Some(r)
    }

    /// The same filter for a picture a `k`th as wide and high, to show on a screen what it comes to; none
    /// for the ones a smaller picture can't show (or that are as quick on the whole).
    pub fn scaled(&self, k: u32) -> Option<Filter> {
        let k = k.max(1) as f32;
        let point = |c: Option<(f32, f32)>| c.map(|(x, y)| (x / k, y / k));
        let f = match *self {
            Filter::Gaussian { strength } if strength / k >= 2.0 => Filter::Gaussian { strength: strength / k },
            Filter::Motion { strength, angle, direction, smooth } if strength / k >= 1.0 => {
                Filter::Motion { strength: strength / k, angle, direction, smooth }
            }
            Filter::Radial { strength, direction, smooth, centre } => {
                Filter::Radial { strength, direction, smooth, centre: point(centre) }
            }
            Filter::Unsharp { radius, strength, threshold } if radius / k >= 2.0 => {
                Filter::Unsharp { radius: radius / k, strength, threshold }
            }
            Filter::Perlin { scale, amplitude, attenuation, repeat, offset } if scale / k >= 4.0 => {
                let offset = (offset.0 / k, offset.1 / k);
                Filter::Perlin { scale: scale / k, amplitude, attenuation, repeat, offset }
            }
            Filter::Distort(d) => Filter::Distort(d.scaled(k)),
            _ => return None,
        };
        Some(f)
    }
}

/// `filtered` with the opacity of `original` (a picture of the same size) kept pixel by pixel, its colours
/// as they came out: a layer whose transparency is locked.
pub fn with_alpha_of(filtered: &Raster, original: &Raster) -> Raster {
    let plan = Plan { area: filtered.bounds(), selection: None, side: 256, clear_stays: false };
    let make = |block: IRect, part: &Part| {
        let mut out = part.cut(&part.px, block);
        for (n, o) in out.as_chunks_mut::<4>().0.iter_mut().zip(original.read_rect(block).as_chunks::<4>().0) {
            if n[3] == o[3] {
                continue;
            }
            // the filtered colour, straight, at the original opacity
            *n = if n[3] == 0 {
                [0, 0, 0, o[3]]
            } else {
                let k = f32::from(o[3]) / f32::from(n[3]);
                let c = |v: u8| (f32::from(v) * k).round().clamp(0.0, f32::from(o[3])) as u8;
                [c(n[0]), c(n[1]), c(n[2]), o[3]]
            };
        }
        out
    };
    let mut r = rework(filtered, &plan, &Watch::default(), |b| b, make).unwrap_or_else(|| filtered.clone());
    r.drop_clear_tiles();
    r
}

/// How long a radial blur's smear is per strength, as a share of the pixel's distance from the
/// centre.
pub const RADIAL_PER_STRENGTH: f32 = 0.018;

/// The σ of the gaussian blur at `strength` (or the unsharp mask at its radius): the weights fall
/// to 1/255 of the centre's at that distance, so σ = strength / √(2 ln 255), about 0.3004 × it.
pub fn gaussian_sigma(strength: f32) -> f32 {
    strength / (2.0 * 255f32.ln()).sqrt()
}

/// The steps Adjust line width grows or thins by: half the scale (1..20), rounded half up.
pub fn line_width_steps(scale: f32) -> usize {
    (scale.clamp(1.0, 20.0) * 0.5 + 0.5).floor() as usize
}

/// A premultiplied pixel's straight colour, 0..255 each; white for a clear one.
fn straight(p: &[u8]) -> [f32; 3] {
    let a = f32::from(p.get(3).copied().unwrap_or(0));
    if a <= 0.0 {
        return [255.0; 3];
    }
    [0, 1, 2].map(|c| (f32::from(p.get(c).copied().unwrap_or(0)) * 255.0 / a).round().min(255.0))
}

/// The ways a cell's corner can lean (unit lengths).
const LEANS: [(f32, f32); 8] = [
    (1.0, 0.0),
    (-1.0, 0.0),
    (0.0, 1.0),
    (0.0, -1.0),
    (std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2),
    (-std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2),
    (std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2),
    (-std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2),
];

/// Gradient noise along a row, cells one across: nothing at the whole numbers, within -1..1, smooth
/// between, the same each time for a seed. A cell's corners are looked up once for all its pixels.
struct Noise {
    seed: u32,
    cell_y: i32,
    fy: f32,
    down: f32,
    /// The cell last asked for and which way its corners lean (upper left, right, lower left, right).
    cell: Option<(i32, [(f32, f32); 4])>,
}

/// From one cell to the next, smoothly.
fn ease(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

impl Noise {
    fn row(y: f32, seed: u32) -> Noise {
        let top = y.floor();
        Noise { seed, cell_y: top as i32, fy: y - top, down: ease(y - top), cell: None }
    }

    fn at(&mut self, x: f32) -> f32 {
        let left = x.floor();
        let (fx, cell_x) = (x - left, left as i32);
        let leans = match self.cell {
            Some((c, leans)) if c == cell_x => leans,
            _ => {
                let leans = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                    let (x, y) = (cell_x.wrapping_add(dx), self.cell_y.wrapping_add(dy));
                    let pick = crate::random::pixel_hash(x, y, self.seed) * 8.0;
                    LEANS.get(pick as usize).copied().unwrap_or((1.0, 0.0))
                });
                self.cell = Some((cell_x, leans));
                leans
            }
        };
        // how far along a corner's lean the point is
        let corner = |(lean_x, lean_y): (f32, f32), dx: f32, dy: f32| lean_x * (fx - dx) + lean_y * (self.fy - dy);
        let across = ease(fx);
        let upper = corner(leans[0], 0.0, 0.0) * (1.0 - across) + corner(leans[1], 1.0, 0.0) * across;
        let lower = corner(leans[2], 0.0, 1.0) * (1.0 - across) + corner(leans[3], 1.0, 1.0) * across;
        (upper * (1.0 - self.down) + lower * self.down) * std::f32::consts::SQRT_2
    }
}

/// Perlin noise's settings, each in its range.
struct Clouds {
    scale: f32,
    amplitude: f32,
    attenuation: f32,
    repeat: u32,
    offset: (f32, f32),
}

impl Clouds {
    /// Opaque greys: `repeat` layers of gradient noise, the first with cells `scale` pixels across, each
    /// next one half as wide and `attenuation` as strong, their sum over the sum of their strengths,
    /// `amplitude` about the middle grey (rounded down), moved by `offset` pixels.
    fn block(&self, block: IRect) -> Vec<u8> {
        let mut out = Vec::with_capacity(block.width() as usize * block.height() as usize * 4);
        for y in block.y0..block.y1 {
            let mut at_y = (y as f32 + self.offset.1) / self.scale;
            let mut layers: Vec<Noise> = (0..self.repeat)
                .map(|layer| {
                    let row = Noise::row(at_y, layer);
                    at_y *= 2.0;
                    row
                })
                .collect();
            for x in block.x0..block.x1 {
                let mut at_x = (x as f32 + self.offset.0) / self.scale;
                let (mut sum, mut gain, mut gains) = (0.0f32, 1.0f32, 0.0f32);
                for layer in &mut layers {
                    sum += gain * layer.at(at_x);
                    gains += gain;
                    gain *= self.attenuation;
                    at_x *= 2.0;
                }
                let v = self.amplitude * sum / gains.max(1e-6);
                let grey = ((0.5 * v + 0.5) * 255.0).floor().clamp(0.0, 255.0) as u8;
                out.extend([grey, grey, grey, 255]);
            }
        }
        out
    }
}

/// The mosaic's blocks (cells) over an area: `size` pixels across and down from the picture's top left
/// corner, each the plain mean of its pixels' straight colours (a clear pixel counting as white) and of
/// their opacities, rounded down; one cut by the picture's edge is of what is there.
struct Cells {
    size: i32,
    /// The first cell's column and row, and how many there are across.
    x0: i32,
    y0: i32,
    across: usize,
    means: Vec<[u8; 4]>,
}

impl Cells {
    fn of(src: &Raster, area: IRect, size: i32, watch: &Watch) -> Option<Cells> {
        let (x0, y0) = (area.x0 / size, area.y0 / size);
        let (x1, y1) = ((area.x1 - 1) / size + 1, (area.y1 - 1) / size + 1);
        let rows: Vec<i32> = (y0..y1).collect();
        watch.more(rows.len());
        let means = crate::par::map(&rows, |row| {
            if watch.stopped() {
                return Vec::new();
            }
            let part = Part::read(src, IRect::new(x0 * size, row * size, x1 * size, (row + 1) * size));
            // (red, green, blue, opacity, pixels)
            let mut sums = vec![[0u32; 5]; (x1 - x0) as usize];
            for line in part.px.chunks((part.w * 4).max(4)) {
                for (cell, s) in line.chunks(size as usize * 4).zip(sums.iter_mut()) {
                    for p in cell.as_chunks::<4>().0 {
                        let [r, g, b] = if p[3] == 255 { [p[0], p[1], p[2]] } else { straight(p).map(|v| v as u8) };
                        for (s, v) in s.iter_mut().zip([r, g, b, p[3]]) {
                            *s += u32::from(v);
                        }
                    }
                    s[4] += (cell.len() / 4) as u32;
                }
            }
            watch.step();
            let mean = |s: &[u32; 5]| {
                let n = s[4].max(1);
                let [r, g, b, a] = [s[0], s[1], s[2], s[3]].map(|s| (s / n).min(255) as u8);
                let pm = |v: u8| (f32::from(v) * f32::from(a) / 255.0).round() as u8;
                [pm(r), pm(g), pm(b), a]
            };
            sums.iter().map(mean).collect::<Vec<_>>()
        });
        (!watch.stopped()).then(|| Cells { size, x0, y0, across: (x1 - x0) as usize, means: means.concat() })
    }

    fn block(&self, block: IRect) -> Vec<u8> {
        let mut out = Vec::with_capacity(block.width() as usize * block.height() as usize * 4);
        for y in block.y0..block.y1 {
            let row = (y / self.size - self.y0) as usize * self.across;
            let row = self.means.get(row..row + self.across).unwrap_or(&[]);
            for x in block.x0..block.x1 {
                out.extend(row.get((x / self.size - self.x0) as usize).copied().unwrap_or([0; 4]));
            }
        }
        out
    }
}

/// A part of a picture as premultiplied bytes, row by row: its edges are the picture's, or lie further off
/// the pixels asked for than a filter reaches.
struct Image<'a> {
    w: usize,
    h: usize,
    px: &'a [u8],
}

impl<'a> Image<'a> {
    fn of(part: &'a Part) -> Image<'a> {
        Image { w: part.w, h: part.h, px: &part.px }
    }

    fn at(&self, x: isize, y: isize, c: usize) -> f32 {
        let x = x.clamp(0, self.w as isize - 1) as usize;
        let y = y.clamp(0, self.h as isize - 1) as usize;
        f32::from(self.px.get((y * self.w + x) * 4 + c).copied().unwrap_or(0))
    }

    /// A separable integer kernel (the same across and down) over `norm` each way, rounded down; the edge
    /// pixels repeat.
    fn kernel(&self, k: &[u32], norm: u32) -> Vec<u8> {
        let (r, w) = (k.len() / 2, self.w.max(1));
        let mut across: Vec<[u32; 4]> = Vec::with_capacity(self.w * self.h);
        let mut line: Vec<&[u8; 4]> = Vec::with_capacity(self.w + 2 * r);
        for row in self.px.chunks(w * 4) {
            let row = row.as_chunks::<4>().0;
            let (Some(first), Some(last)) = (row.first(), row.last()) else { continue };
            line.clear();
            line.extend(std::iter::repeat_n(first, r).chain(row).chain(std::iter::repeat_n(last, r)));
            across.extend(line.windows(k.len()).map(|near| {
                let mut s = [0u32; 4];
                for (p, kv) in near.iter().zip(k) {
                    for (s, v) in s.iter_mut().zip(p.iter()) {
                        *s += kv * u32::from(*v);
                    }
                }
                s
            }));
        }
        let mut out = Vec::with_capacity(self.px.len());
        let mut sums = vec![[0u32; 4]; self.w];
        for y in 0..self.h {
            sums.fill([0; 4]);
            for (i, kv) in k.iter().enumerate() {
                let from = (y + i).saturating_sub(r).min(self.h - 1) * self.w;
                for (s, p) in sums.iter_mut().zip(across.get(from..from + self.w).unwrap_or(&[])) {
                    for (s, v) in s.iter_mut().zip(p) {
                        *s += kv * v;
                    }
                }
            }
            out.extend(sums.iter().flat_map(|s| s.map(|v| (v / (norm * norm)).min(255) as u8)));
        }
        out
    }

    /// Each pixel's straight colour pushed from its drawn neighbours' by `k` × (it × their count −
    /// their sum), rounded down: clear neighbours and those off the picture lend nothing. The
    /// opacity is pushed from all four neighbours' alike (the edge pixels repeating).
    fn sharpen(&self, k: f32) -> Vec<u8> {
        let (w, h) = (self.w as isize, self.h as isize);
        let mut out = vec![0u8; self.w * self.h * 4];
        let pixel = |x: isize, y: isize| {
            let i = (y as usize * self.w + x as usize) * 4;
            self.px.get(i..i + 4).unwrap_or(&[0; 4])
        };
        for y in 0..h {
            for x in 0..w {
                let a = self.at(x, y, 3);
                let around = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
                let na: f32 = around.iter().map(|(nx, ny)| self.at(*nx, *ny, 3)).sum();
                // (a hair over, so a level the sums land on stays whole)
                let alpha = (a + k * (4.0 * a - na) + 1e-3).floor().clamp(0.0, 255.0);
                if alpha <= 0.0 {
                    continue;
                }
                let here = straight(pixel(x, y));
                let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
                for (nx, ny) in around {
                    if nx < 0 || ny < 0 || nx >= w || ny >= h || pixel(nx, ny).get(3).is_none_or(|a| *a == 0) {
                        continue;
                    }
                    for (s, v) in sum.iter_mut().zip(straight(pixel(nx, ny))) {
                        *s += v;
                    }
                    n += 1.0;
                }
                let i = (y as usize * self.w + x as usize) * 4;
                for c in 0..3 {
                    let (v, s) = (here.get(c).copied().unwrap_or(0.0), sum.get(c).copied().unwrap_or(0.0));
                    let colour = (v * (1.0 + k * n) - k * s + 1e-3).floor().clamp(0.0, 255.0);
                    if let Some(o) = out.get_mut(i + c) {
                        *o = (colour * alpha / 255.0).round() as u8;
                    }
                }
                if let Some(o) = out.get_mut(i + 3) {
                    *o = alpha as u8;
                }
            }
        }
        out
    }

    /// The drawn (not clear) pixels grown or thinned by `r` pixels on every side.
    fn line_width(&self, thicken: bool, r: usize, at_least_one: bool) -> Vec<u8> {
        let (w, h) = (self.w, self.h);
        let mut px = self.px.to_vec();
        // (nothing grows or thins where all is drawn, or none)
        let ink = self.px.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
        if ink == 0 || ink == w * h {
            return px;
        }
        let drawn = |px: &[u8], x: usize, y: usize| px.get((y * w + x) * 4 + 3).is_some_and(|a| *a > 0);
        for step in 0..r {
            // a cross, then a square, in turn: an octagon close to a disc
            let diag = step % 2 == 1;
            let mut next = px.clone();
            for y in 0..h {
                for x in 0..w {
                    let here = drawn(&px, x, y);
                    if here == thicken {
                        continue;
                    }
                    let mut found: Option<usize> = None;
                    let mut any_clear = false;
                    for (dx, dy) in NEIGHBOURS.iter().filter(|(dx, dy)| diag || *dx == 0 || *dy == 0) {
                        let (nx, ny) = (x as isize + dx, y as isize + dy);
                        if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                            continue;
                        }
                        let (nx, ny) = (nx as usize, ny as usize);
                        if drawn(&px, nx, ny) {
                            found.get_or_insert((ny * w + nx) * 4);
                        } else {
                            any_clear = true;
                        }
                    }
                    let i = (y * w + x) * 4;
                    if thicken {
                        if let Some(j) = found {
                            let src: [u8; 4] = [0, 1, 2, 3].map(|c| px.get(j + c).copied().unwrap_or(0));
                            if let Some(o) = next.get_mut(i..i + 4) {
                                o.copy_from_slice(&src);
                            }
                        }
                    } else if any_clear {
                        // a pixel that would leave its line empty stays when asked
                        let alone = at_least_one && found.is_none();
                        if !alone && let Some(o) = next.get_mut(i..i + 4) {
                            o.fill(0);
                        }
                    }
                }
            }
            px = next;
        }
        px
    }
}

const NEIGHBOURS: [(isize, isize); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];

/// A pixel's four channels, unrounded.
type Px = [f32; 4];

/// `s` with `k` × `p` added.
fn add(s: &mut Px, p: &Px, k: f32) {
    for (s, v) in s.iter_mut().zip(p) {
        *s += k * v;
    }
}

/// A gaussian blur: exact for small ones, three box blurs for big ones.
enum Blur {
    /// The weights from one end to the other.
    Kernel(Vec<f32>),
    /// The boxes' radii.
    Boxes([usize; 3]),
}

impl Blur {
    /// The blur of `sigma` pixels.
    fn of(sigma: f32) -> Blur {
        // exact up to σ 4: the measured strength 6 line peaks at the exact kernel's 56 (three
        // boxes would give 51)
        if sigma <= 4.0 {
            let r = (3.0 * sigma).ceil() as isize;
            let mut k: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
            let sum: f32 = k.iter().sum();
            for v in &mut k {
                *v /= sum;
            }
            return Blur::Kernel(k);
        }
        // three box blurs of these widths make a gaussian of sigma
        let n = 3.0;
        let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
        let mut wl = ideal.floor() as i32;
        if wl % 2 == 0 {
            wl -= 1;
        }
        let wu = wl + 2;
        let m = ((12.0 * sigma * sigma - n * (wl * wl) as f32 - 4.0 * n * wl as f32 - 3.0 * n)
            / (-4.0 * wl as f32 - 4.0))
            .round() as i32;
        Blur::Boxes([0, 1, 2].map(|i| ((if i < m { wl } else { wu } - 1) / 2).max(0) as usize))
    }

    /// How far off a pixel it reads.
    fn reach(&self) -> usize {
        match self {
            Blur::Kernel(k) => k.len() / 2,
            Blur::Boxes(r) => r.iter().sum(),
        }
    }

    /// `block` of the picture blurred, `part` holding what it reads: every pass across first (each row of
    /// the part on its own, only the block's columns kept), then every pass down.
    fn of_block(&self, part: &Part, block: IRect) -> Vec<Px> {
        let (left, wide) = ((block.x0 - part.at.x0).max(0) as usize, block.width() as usize);
        let mut lines: Vec<Px> = Vec::with_capacity(wide * part.h);
        let (mut line, mut next) = (vec![[0.0f32; 4]; part.w], vec![[0.0f32; 4]; part.w]);
        for row in part.px.chunks((part.w * 4).max(4)) {
            for (to, p) in line.iter_mut().zip(row.as_chunks::<4>().0) {
                *to = p.map(f32::from);
            }
            match self {
                Blur::Kernel(k) => {
                    kernel_line(&line, &mut next, k);
                    std::mem::swap(&mut line, &mut next);
                }
                Blur::Boxes(radii) => {
                    for r in radii {
                        box_line(&line, &mut next, *r);
                        std::mem::swap(&mut line, &mut next);
                    }
                }
            }
            lines.extend_from_slice(line.get(left..left + wide).unwrap_or(&[]));
        }
        let mut next = vec![[0.0f32; 4]; lines.len()];
        match self {
            Blur::Kernel(k) => {
                kernel_down(&lines, &mut next, wide, k);
                std::mem::swap(&mut lines, &mut next);
            }
            Blur::Boxes(radii) => {
                for r in radii {
                    box_down(&lines, &mut next, wide, *r);
                    std::mem::swap(&mut lines, &mut next);
                }
            }
        }
        let top = (block.y0 - part.at.y0).max(0) as usize * wide;
        lines.truncate(top + wide * block.height() as usize);
        lines.drain(..top.min(lines.len()));
        lines
    }
}

/// One pass of a kernel along a line; at the picture's edges the kernel is cut there and the rest weighed
/// whole again.
fn kernel_line(from: &[Px], to: &mut [Px], k: &[f32]) {
    let r = k.len() / 2;
    for (x, o) in to.iter_mut().enumerate() {
        let (cut, first) = (r.saturating_sub(x), x.saturating_sub(r));
        let (mut s, mut used) = ([0.0; 4], 0.0);
        for (kv, p) in k.iter().skip(cut).zip(from.get(first..).unwrap_or(&[])) {
            add(&mut s, p, *kv);
            used += kv;
        }
        *o = s.map(|v| if used > 0.0 { v / used } else { 0.0 });
    }
}

/// As [`kernel_line`], down lines `wide` pixels long.
fn kernel_down(from: &[Px], to: &mut [Px], wide: usize, k: &[f32]) {
    let (r, wide) = (k.len() / 2, wide.max(1));
    for (y, out) in to.chunks_mut(wide).enumerate() {
        out.fill([0.0; 4]);
        let mut used = 0.0;
        for (kv, line) in k.iter().skip(r.saturating_sub(y)).zip(from.chunks(wide).skip(y.saturating_sub(r))) {
            for (s, p) in out.iter_mut().zip(line) {
                add(s, p, *kv);
            }
            used += kv;
        }
        for s in out {
            *s = s.map(|v| if used > 0.0 { v / used } else { 0.0 });
        }
    }
}

/// How many of `n` pixels in a line a box of radius `r` round pixel `i` covers.
fn covered(i: usize, r: usize, n: usize) -> f32 {
    ((i + r).min(n.saturating_sub(1)) + 1 - i.saturating_sub(r)) as f32
}

/// One box blur pass of radius `r` along a line (a running sum); at the picture's edges the mean of the
/// pixels the box still covers.
fn box_line(from: &[Px], to: &mut [Px], r: usize) {
    let mut s = [0.0; 4];
    for p in from.iter().take(r) {
        add(&mut s, p, 1.0);
    }
    for (i, o) in to.iter_mut().enumerate() {
        if let Some(p) = from.get(i + r) {
            add(&mut s, p, 1.0);
        }
        if let Some(p) = i.checked_sub(r + 1).and_then(|k| from.get(k)) {
            add(&mut s, p, -1.0);
        }
        let n = covered(i, r, from.len());
        *o = s.map(|v| v / n);
    }
}

/// As [`box_line`], down lines `wide` pixels long.
fn box_down(from: &[Px], to: &mut [Px], wide: usize, r: usize) {
    let wide = wide.max(1);
    let lines = from.len() / wide;
    let mut sums = vec![[0.0f32; 4]; wide];
    let line = |i: usize| from.get(i * wide..(i + 1) * wide).unwrap_or(&[]);
    for i in 0..r.min(lines) {
        for (s, p) in sums.iter_mut().zip(line(i)) {
            add(s, p, 1.0);
        }
    }
    for (i, out) in to.chunks_mut(wide).enumerate() {
        for (s, p) in sums.iter_mut().zip(line(i + r)) {
            add(s, p, 1.0);
        }
        if let Some(gone) = i.checked_sub(r + 1) {
            for (s, p) in sums.iter_mut().zip(line(gone)) {
                add(s, p, -1.0);
            }
        }
        let n = covered(i, r, lines);
        for (o, s) in out.iter_mut().zip(&sums) {
            *o = s.map(|v| v / n);
        }
    }
}

/// A part of a picture with room past the picture's edges, where the edge pixels repeat.
struct Edged {
    at: IRect,
    w: usize,
    px: Vec<[u8; 4]>,
}

impl Edged {
    /// `rect` of the picture, `part` holding what lies in the picture of it.
    fn of(part: &Part, rect: IRect) -> Edged {
        let (left, right) = (part.at.x0 - rect.x0, rect.x1 - part.at.x1);
        let mut px = Vec::with_capacity(rect.width() as usize * rect.height() as usize);
        for y in rect.y0..rect.y1 {
            let row = (y.clamp(part.at.y0, part.at.y1 - 1) - part.at.y0) as usize * part.w * 4;
            let row = part.px.get(row..row + part.w * 4).unwrap_or(&[]).as_chunks::<4>().0;
            let (first, last) = (row.first().unwrap_or(&[0; 4]), row.last().unwrap_or(&[0; 4]));
            px.extend(std::iter::repeat_n(first, left.max(0) as usize));
            px.extend_from_slice(row);
            px.extend(std::iter::repeat_n(last, right.max(0) as usize));
        }
        Edged { at: rect, w: rect.width() as usize, px }
    }

    /// `n` pixels of row `y` from `x` on.
    fn row(&self, x: i32, y: i32, n: usize) -> &[[u8; 4]] {
        let i = (y - self.at.y0) as usize * self.w + (x - self.at.x0) as usize;
        self.px.get(i..i + n).unwrap_or(&[])
    }

    /// The four pixels round (`x`, `y`) mixed by how near they are (pixel centres at whole numbers).
    fn sample(&self, x: f32, y: f32) -> Px {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let mut s = [0.0; 4];
        for (y, down) in [(y0 as i32, 1.0 - fy), (y0 as i32 + 1, fy)] {
            let &[a, b] = self.row(x0 as i32, y, 2) else { continue };
            for ((s, a), b) in s.iter_mut().zip(a).zip(b) {
                *s += (f32::from(a) * (1.0 - fx) + f32::from(b) * fx) * down;
            }
        }
        s
    }
}

/// The ends of a smear, in shares of its length off the pixel: centred on it, or behind or ahead.
fn smear_ends(direction: Direction) -> (f32, f32) {
    match direction {
        Direction::Both => (-0.5, 0.5),
        Direction::Forward => (0.0, 1.0),
        Direction::Backward => (-1.0, 0.0),
    }
}

/// What the smears of `block`'s pixels read, each as long and leaning as `to` says there (evenly over the
/// block, or more the further it is from a middle).
fn smear_reads(block: IRect, direction: Direction, to: impl Fn(f32, f32) -> (f32, f32)) -> IRect {
    let (t0, t1) = smear_ends(direction);
    let mut all = around(block, 2);
    for (x, y) in [(block.x0, block.y0), (block.x1, block.y0), (block.x0, block.y1), (block.x1, block.y1)] {
        let (x, y) = (x as f32, y as f32);
        let (dx, dy) = to(x, y);
        for t in [t0, t1] {
            let (x, y) = ((x + dx * t).floor() as i32, (y + dy * t).floor() as i32);
            all = all.union(IRect::new(x - 2, y - 2, x + 4, y + 4));
        }
    }
    all
}

/// Where a smear is read: shares of its length off the pixel and how much each counts, and all of them
/// together.
struct Taps(Vec<(f32, f32)>, f32);

/// How many places a smear `len` pixels long is read at.
fn tap_count(len: f32) -> usize {
    (len.ceil() as usize).clamp(2, 256)
}

impl Taps {
    fn new(n: usize, direction: Direction, smooth: bool) -> Taps {
        let (t0, t1) = smear_ends(direction);
        let tap = |k: usize| {
            let t = t0 + (t1 - t0) * (k as f32 + 0.5) / n as f32;
            let weight = if smooth { 1.0 - ((t - (t0 + t1) / 2.0) / ((t1 - t0) / 2.0)).abs() * 0.9 } else { 1.0 };
            (t, weight)
        };
        let taps: Vec<_> = (0..n).map(tap).collect();
        let all = taps.iter().map(|t| t.1).sum();
        Taps(taps, all)
    }

    /// `block` smeared alike everywhere by (`dx`, `dy`): the picture moved by each tap, all of them mixed.
    fn everywhere(&self, img: &Edged, block: IRect, (dx, dy): (f32, f32)) -> Vec<u8> {
        let wide = block.width() as usize;
        let mut sums = vec![[0.0f32; 4]; wide * block.height() as usize];
        for (t, weight) in &self.0 {
            let (x, y) = (dx * t, dy * t);
            let (left, top) = (x.floor(), y.floor());
            let (fx, fy) = (x - left, y - top);
            for (down, share) in [(top as i32, 1.0 - fy), (top as i32 + 1, fy)] {
                let (wa, wb) = (weight * share * (1.0 - fx), weight * share * fx);
                if share <= 0.0 {
                    continue;
                }
                for (y, out) in (block.y0..).zip(sums.chunks_mut(wide.max(1))) {
                    let row = img.row(block.x0 + left as i32, y + down, wide + 1);
                    for ((s, a), b) in out.iter_mut().zip(row).zip(row.get(1..).unwrap_or(&[])) {
                        for ((s, a), b) in s.iter_mut().zip(a).zip(b) {
                            *s += f32::from(*a) * wa + f32::from(*b) * wb;
                        }
                    }
                }
            }
        }
        sums.iter().flat_map(|s| s.map(|v| (v / self.1).round().clamp(0.0, 255.0) as u8)).collect()
    }
}

/// `block` with each pixel the mean of what lies along `to(x, y)` from it (the smear's full length and
/// direction there).
fn smear(
    img: &Edged,
    block: IRect,
    direction: Direction,
    smooth: bool,
    to: impl Fn(f32, f32) -> (f32, f32),
) -> Vec<u8> {
    let mut out = Vec::with_capacity(block.width() as usize * block.height() as usize * 4);
    // (a smear of each length worked out once)
    let mut taps: Vec<Option<Taps>> = (0..=256).map(|_| None).collect();
    for y in block.y0..block.y1 {
        for x in block.x0..block.x1 {
            let (at_x, at_y) = (x as f32, y as f32);
            let (dx, dy) = to(at_x, at_y);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1.0 {
                out.extend(img.row(x, y, 1).first().copied().unwrap_or([0; 4]));
                continue;
            }
            let n = tap_count(len);
            let Some(slot) = taps.get_mut(n) else { continue };
            let taps = slot.get_or_insert_with(|| Taps::new(n, direction, smooth));
            let mut sum = [0.0f32; 4];
            for (t, weight) in &taps.0 {
                add(&mut sum, &img.sample(at_x + dx * t, at_y + dy * t), *weight);
            }
            out.extend(sum.map(|v| (v / taps.1).round().clamp(0.0, 255.0) as u8));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient_noise(x: f32, y: f32, seed: u32) -> f32 {
        Noise::row(y, seed).at(x)
    }

    /// A black opaque picture with a white dot at (8, 8), a white edge from x 24 and a white line
    /// along row 30.
    fn probe() -> Raster {
        let mut r = Raster::new(48, 40);
        for y in 0..40 {
            for x in 0..48 {
                let white = (x, y) == (8, 8) || x >= 24 || y == 30;
                r.set_pixel(x, y, if white { [255; 4] } else { [0, 0, 0, 255] });
            }
        }
        r
    }

    fn row(r: &Raster, y: u32, xs: std::ops::Range<u32>) -> Vec<u8> {
        xs.map(|x| r.pixel(x, y)[0]).collect()
    }

    fn col(r: &Raster, x: u32, ys: std::ops::Range<u32>) -> Vec<u8> {
        ys.map(|y| r.pixel(x, y)[0]).collect()
    }

    #[test]
    fn the_unsharp_mask_matches_the_measured_edges() {
        // measured on a step from 96 to 160 (radius 5, strength 100): 94 87 73 | 184 170 163
        let mut r = Raster::new(128, 8);
        for y in 0..8 {
            for x in 0..128 {
                let v = if x < 64 { 96 } else { 160 };
                r.set_pixel(x, y, [v, v, v, 255]);
            }
        }
        let f = Filter::Unsharp { radius: 5.0, strength: 100.0, threshold: 0.0 };
        let out = f.apply(&r, None);
        let row: Vec<i32> = (61..67).map(|x| i32::from(out.pixel(x, 4)[0])).collect();
        for (got, want) in row.iter().zip([94, 87, 73, 184, 170, 163]) {
            assert!((got - want).abs() <= 1, "{row:?}");
        }
        // a threshold above the difference: nothing changes
        let none = Filter::Unsharp { radius: 5.0, strength: 100.0, threshold: 40.0 }.apply(&r, None);
        assert_eq!(none.pixel(63, 4), r.pixel(63, 4));
        // radius 0 or strength 0: nothing
        assert_eq!(
            Filter::Unsharp { radius: 0.0, strength: 100.0, threshold: 0.0 }.apply(&r, None).pixel(63, 4),
            r.pixel(63, 4)
        );
        assert_eq!(
            Filter::Unsharp { radius: 5.0, strength: 0.0, threshold: 0.0 }.apply(&r, None).pixel(63, 4),
            r.pixel(63, 4)
        );
        assert_eq!(f.name(), "Unsharp mask");
    }

    #[test]
    fn blurs_as_measured() {
        let b = Filter::Blur.apply(&probe(), None);
        assert_eq!(row(&b, 8, 6..11), [0, 31, 63, 31, 0]);
        assert_eq!(row(&b, 7, 6..11), [0, 15, 31, 15, 0]);
        assert_eq!(row(&b, 15, 21..26), [0, 0, 63, 191, 255]);
        assert_eq!(col(&b, 4, 28..33), [0, 63, 127, 63, 0]);
        let s = Filter::BlurStrong.apply(&probe(), None);
        assert_eq!(row(&s, 8, 5..12), [0, 7, 15, 15, 15, 7, 0]);
        assert_eq!(row(&s, 6, 5..12), [0, 3, 7, 7, 7, 3, 0]);
        assert_eq!(row(&s, 15, 21..27), [0, 31, 95, 159, 223, 255]);
    }

    #[test]
    fn gaussian_blur_as_measured() {
        // a 1 px line: strength 6 (sigma 1.8) and 3 (0.9), the least (0.6)
        let line = |strength: f32| col(&Filter::Gaussian { strength }.apply(&probe(), None), 4, 25..36);
        let near = |a: Vec<u8>, b: [u8; 11]| a.iter().zip(b).all(|(x, y)| (i32::from(*x) - i32::from(y)).abs() <= 2);
        assert!(near(line(6.0), [1, 4, 14, 30, 48, 56, 48, 30, 14, 4, 1]), "{:?}", line(6.0));
        assert!(near(line(3.0), [0, 0, 0, 9, 60, 112, 60, 9, 0, 0, 0]), "{:?}", line(3.0));
        assert_eq!(line(0.0), line(2.0));
        assert!(near(line(1.0), [0, 0, 0, 0, 42, 169, 42, 0, 0, 0, 0]), "{:?}", line(1.0));
        // big ones by box passes keep the total and spread wide
        let big = Filter::Gaussian { strength: 60.0 }.apply(&probe(), None);
        assert!(big.pixel(23, 15)[0] > 100 && big.pixel(23, 15)[0] < 160);
        // at the picture's edge the kernel is cut and the rest weighed whole: a white first
        // column on black keeps only the share its own weights give it (not the edge repeated)
        let mut r = Raster::new(16, 4);
        for y in 0..4 {
            for x in 0..16 {
                r.set_pixel(x, y, if x == 0 { [255; 4] } else { [0, 0, 0, 255] });
            }
        }
        let k: Vec<f32> = (0..=6).map(|i: i32| (-(i * i) as f32 / (2.0 * 1.8 * 1.8)).exp()).collect();
        let own = k[0] / k.iter().sum::<f32>();
        let edge = f32::from(Filter::Gaussian { strength: 6.0 }.apply(&r, None).pixel(0, 2)[0]);
        assert!((edge - 255.0 * own).abs() <= 1.5, "{edge} vs {}", 255.0 * own);
        // a flat picture stays flat to its edges, small or big blur
        let mut flat = Raster::new(30, 20);
        for y in 0..20 {
            for x in 0..30 {
                flat.set_pixel(x, y, [90, 90, 90, 255]);
            }
        }
        for strength in [3.0, 60.0] {
            let f = Filter::Gaussian { strength }.apply(&flat, None);
            assert_eq!((f.pixel(0, 0), f.pixel(29, 19)), ([90, 90, 90, 255], [90, 90, 90, 255]));
        }
    }

    #[test]
    fn gaussian_sigma_is_the_strength_over_root_two_ln_255() {
        // strength 20 is σ 6.008, three box passes of 11, 13 and 13 px (σ 6.0 would take 11, 11
        // and 13): a 1 px line spreads to these levels beside its middle
        let mut r = Raster::new(80, 60);
        for y in 0..60 {
            for x in 0..80 {
                r.set_pixel(x, y, if x == 40 { [255; 4] } else { [0, 0, 0, 255] });
            }
        }
        let b = Filter::Gaussian { strength: 20.0 }.apply(&r, None);
        let right: Vec<u8> = (41..48).map(|x| b.pixel(x, 30)[0]).collect();
        let left: Vec<u8> = (33..40).rev().map(|x| b.pixel(x, 30)[0]).collect();
        assert_eq!(right, [15, 15, 14, 13, 12, 11, 9]);
        assert_eq!(left, right);
        assert!((gaussian_sigma(100.0) - 30.038_66).abs() < 1e-3, "{}", gaussian_sigma(100.0));
        // below the least strength, the least
        let line = |strength: f32| col(&Filter::Gaussian { strength }.apply(&probe(), None), 4, 25..36);
        assert_eq!(line(0.5), line(2.0));
    }

    #[test]
    fn motion_and_radial_blur_smear_as_measured() {
        // strength 2: 10 px long, centred, across
        let m = Filter::Motion { strength: 2.0, angle: 0.0, direction: Direction::Both, smooth: false }
            .apply(&probe(), None);
        let r = row(&m, 8, 2..15);
        assert!(r.iter().filter(|v| **v > 0).count() >= 9 && r.iter().all(|v| *v < 40), "{r:?}");
        assert_eq!(col(&m, 8, 6..11)[0], 0);
        // at 45 degrees the smear runs down to the right (clockwise on the screen)
        let d = Filter::Motion { strength: 2.0, angle: 45.0, direction: Direction::Both, smooth: false }
            .apply(&probe(), None);
        assert!(d.pixel(10, 10)[0] > 0 && d.pixel(10, 6)[0] == 0);
        let rad = Filter::Radial { strength: 5.0, direction: Direction::Both, smooth: false, centre: None }
            .apply(&probe(), None);
        assert_ne!(rad, probe());
    }

    #[test]
    fn a_radial_blur_smears_0_018_of_the_distance_per_strength() {
        // one white pixel 100 px right of the middle of a 300 px row: at strength 20 the pixels
        // whose 0.36 × distance smear reaches it light, about 36 px of them
        let mut r = Raster::new(300, 1);
        for x in 0..300 {
            r.set_pixel(x, 0, if x == 250 { [255; 4] } else { [0, 0, 0, 255] });
        }
        let out =
            Filter::Radial { strength: 20.0, direction: Direction::Both, smooth: false, centre: None }.apply(&r, None);
        let lit: Vec<u32> = (0..300).filter(|x| out.pixel(*x, 0)[0] > 0).collect();
        let (first, last) = (lit.first().copied().unwrap(), lit.last().copied().unwrap());
        assert!((233..=236).contains(&first) && (270..=274).contains(&last), "{first}..{last}");
        // strength stays within 1..20
        let over =
            Filter::Radial { strength: 100.0, direction: Direction::Both, smooth: false, centre: None }.apply(&r, None);
        assert_eq!(over, out);
        // a centre set at x 50: the pixel now 200 px out is reached from about 220 to 294
        let moved =
            Filter::Radial { strength: 20.0, direction: Direction::Both, smooth: false, centre: Some((50.0, 0.5)) }
                .apply(&r, None);
        let lit: Vec<u32> = (0..300).filter(|x| moved.pixel(*x, 0)[0] > 0).collect();
        let (first, last) = (lit.first().copied().unwrap(), lit.last().copied().unwrap());
        assert!((217..=222).contains(&first) && (291..=297).contains(&last), "{first}..{last}");
        // the middle set as the centre draws as no centre does
        let mid =
            Filter::Radial { strength: 20.0, direction: Direction::Both, smooth: false, centre: Some((150.0, 0.5)) };
        assert_eq!(mid.apply(&r, None), out);
    }

    #[test]
    fn sharpen_as_measured() {
        let mut r = Raster::new(8, 3);
        for y in 0..3 {
            for x in 0..8 {
                let v = if x < 4 { 128 } else { 64 };
                r.set_pixel(x, y, [v, v, v, 255]);
            }
        }
        assert_eq!(row(&Filter::Sharpen.apply(&r, None), 1, 2..6), [128, 144, 48, 64]);
        assert_eq!(row(&Filter::SharpenMore.apply(&r, None), 1, 2..6), [128, 179, 12, 64]);
    }

    #[test]
    fn sharpen_takes_no_colour_from_clear_pixels() {
        // an opaque grey band on a clear layer, its edge pixels half clear: no light rim, the
        // half-clear edge as opaque as it was
        let mut r = Raster::new(12, 3);
        for y in 0..3 {
            r.set_pixel(3, y, [64, 64, 64, 128]);
            for x in 4..8 {
                r.set_pixel(x, y, [128, 128, 128, 255]);
            }
            r.set_pixel(8, y, [64, 64, 64, 128]);
        }
        for f in [Filter::Sharpen, Filter::SharpenMore] {
            let out = f.apply(&r, None);
            assert_eq!(out.pixel(5, 1), [128, 128, 128, 255]);
            assert_eq!(out.pixel(4, 1)[3], 255);
            assert_eq!(out.pixel(1, 1), [0; 4]);
        }
        let out = Filter::Sharpen.apply(&r, None);
        assert_eq!(out.pixel(3, 1), [64, 64, 64, 128]);
        assert_eq!(out.pixel(4, 1), [128, 128, 128, 255]);
    }

    #[test]
    fn line_width_grows_and_thins_drawn_pixels() {
        let mut r = Raster::new(30, 10);
        for y in 0..10 {
            for x in 10..20 {
                r.set_pixel(x, y, [200, 20, 20, 255]);
            }
        }
        let span = |r: &Raster| {
            let xs: Vec<u32> = (0..30).filter(|x| r.pixel(*x, 5)[3] > 0).collect();
            (xs.first().copied(), xs.last().copied())
        };
        let thick = |s: f32| Filter::LineWidth { thicken: true, scale: s, at_least_one: false }.apply(&r, None);
        let thin = |s: f32| Filter::LineWidth { thicken: false, scale: s, at_least_one: false }.apply(&r, None);
        // scale 2 → a pixel each side, 5 → three; the new pixels the line's colour
        assert_eq!(span(&thick(2.0)), (Some(9), Some(20)));
        assert_eq!(span(&thick(5.0)), (Some(7), Some(22)));
        assert_eq!(thick(2.0).pixel(9, 5), [200, 20, 20, 255]);
        assert_eq!(span(&thin(1.0)), (Some(11), Some(18)));
        assert_eq!(span(&thin(5.0)), (Some(13), Some(16)));
        // half the scale rounded half up: 2.2 a pixel, 3 two
        assert_eq!(span(&thick(2.2)), (Some(9), Some(20)));
        assert_eq!(span(&thick(3.0)), (Some(8), Some(21)));
        assert_eq!([0.0, 1.0, 2.9, 3.0, 20.0, 99.0].map(line_width_steps), [1, 1, 1, 2, 10, 10]);
        // an opaque picture doesn't change
        assert_eq!(Filter::LineWidth { thicken: true, scale: 4.0, at_least_one: false }.apply(&probe(), None), probe());
    }

    #[test]
    fn mosaic_blocks_take_their_mean() {
        // a ramp of opaque greys, 10 a column
        let mut r = Raster::new(8, 4);
        for y in 0..4 {
            for x in 0..8u8 {
                r.set_pixel(u32::from(x), y, [x * 10, x * 10, x * 10, 255]);
            }
        }
        // blocks of 4: (0 + 10 + 20 + 30) / 4 and (40 + 50 + 60 + 70) / 4, on every row
        let m = Filter::Mosaic { size: 4.0 }.apply(&r, None);
        assert_eq!(row(&m, 0, 0..8), [15, 15, 15, 15, 55, 55, 55, 55]);
        assert_eq!(row(&m, 3, 0..8), [15, 15, 15, 15, 55, 55, 55, 55]);
        assert_eq!(m.pixel(5, 2), [55, 55, 55, 255]);
        // blocks of 3: the last is cut by the edge, the mean of its two columns
        let m = Filter::Mosaic { size: 3.0 }.apply(&r, None);
        assert_eq!(row(&m, 1, 0..8), [10, 10, 10, 40, 40, 40, 65, 65]);
        // a pixel a block changes nothing; a block past the picture is its whole mean (35)
        assert_eq!(row(&Filter::Mosaic { size: 1.0 }.apply(&r, None), 2, 0..8), row(&r, 2, 0..8));
        assert_eq!(row(&Filter::Mosaic { size: 1000.0 }.apply(&r, None), 2, 0..8), [35; 8]);
        // the whole part of the size: 3.9 makes blocks of 3
        assert_eq!(row(&Filter::Mosaic { size: 3.9 }.apply(&r, None), 1, 0..8), [10, 10, 10, 40, 40, 40, 65, 65]);
        // one opaque red and one clear pixel: the clear one counts as white, means rounded down
        // (255, 127, 127 at 127)
        let mut r = Raster::new(2, 1);
        r.set_pixel(0, 0, [255, 0, 0, 255]);
        let m = Filter::Mosaic { size: 2.0 }.apply(&r, None);
        assert_eq!(m.pixel(0, 0), [127, 63, 63, 127]);
        assert_eq!(m.pixel(1, 0), [127, 63, 63, 127]);
        // half the block clear: half as opaque, the white mixed in
        let mut r = Raster::new(2, 2);
        r.set_pixel(0, 0, [200, 0, 0, 255]);
        r.set_pixel(0, 1, [200, 0, 0, 255]);
        let m = Filter::Mosaic { size: 2.0 }.apply(&r, None);
        assert_eq!(m.pixel(1, 1), [113, 63, 63, 127]);
        assert_eq!(Filter::Mosaic { size: 2.0 }.name(), "Mosaic");
    }

    #[test]
    fn perlin_noise_makes_smooth_grey_clouds() {
        let clear = Raster::new(128, 96);
        let noise = |amplitude: f32, attenuation: f32, repeat: f32, offset: (f32, f32)| {
            Filter::Perlin { scale: 32.0, amplitude, attenuation, repeat, offset }.apply(&clear, None)
        };
        let (one, four) = (noise(1.0, 0.5, 1.0, (0.0, 0.0)), noise(1.0, 0.5, 4.0, (0.0, 0.0)));
        // opaque greys over the whole layer, clear as it was
        let all: Vec<[u8; 4]> =
            (0..96).flat_map(|y| (0..128).map(move |x| (x, y))).map(|(x, y)| one.pixel(x, y)).collect();
        assert_eq!(all.len(), 128 * 96);
        assert!(all.iter().all(|p| p[3] == 255 && p[0] == p[1] && p[1] == p[2]));
        // the cells' corners are the middle grey (rounded down), whatever the finer layers add
        for (x, y) in [(0, 0), (32, 0), (64, 32), (96, 64)] {
            assert_eq!((one.pixel(x, y)[0], four.pixel(x, y)[0]), (127, 127));
        }
        // between them it swings both ways, by small steps (noise a pixel wide steps by up to 255)
        let (low, high) = all.iter().fold((255u8, 0u8), |(l, h), p| (l.min(p[0]), h.max(p[0])));
        assert!(low < 110 && high > 146, "{low} {high}");
        let step = (0..96)
            .flat_map(|y| {
                let r = row(&one, y, 0..128);
                r.windows(2).map(|w| w.first().copied().unwrap_or(0).abs_diff(w.last().copied().unwrap_or(0))).max()
            })
            .max()
            .unwrap_or(255);
        assert!(step <= 36, "{step}");
        // no amplitude: the middle grey everywhere
        assert!(row(&noise(0.0, 0.5, 4.0, (0.0, 0.0)), 7, 0..128).iter().all(|g| *g == 127));
        // the layers' sum over the sum of their strengths: two even layers are their mean
        let even = noise(1.0, 1.0, 2.0, (0.0, 0.0));
        for (x, y) in [(5, 7), (20, 40), (77, 13), (100, 90), (51, 66)] {
            let (u, v) = (x as f32 / 32.0, y as f32 / 32.0);
            let mean = (gradient_noise(u, v, 0) + gradient_noise(2.0 * u, 2.0 * v, 1)) / 2.0;
            let want = ((0.5 * mean + 0.5) * 255.0).floor();
            assert!((f32::from(even.pixel(x, y)[0]) - want).abs() <= 1.0, "{x}, {y}");
        }
        // many even layers never push past the first's swing
        let many = noise(1.0, 1.0, 8.0, (0.0, 0.0));
        assert!((0..96).all(|y| row(&many, y, 0..128).iter().all(|g| (1..255).contains(g))));
        // the finer layers change the picture; attenuated to nothing they leave the first alone
        assert_ne!(row(&four, 5, 0..128), row(&one, 5, 0..128));
        assert_eq!(row(&noise(1.0, 0.0, 4.0, (0.0, 0.0)), 5, 0..128), row(&one, 5, 0..128));
        // the offset moves the clouds by its pixels
        let moved = noise(1.0, 0.5, 1.0, (5.0, 3.0));
        assert_eq!(row(&moved, 10, 0..100), row(&one, 13, 5..105));
        // the same settings give the same picture
        assert_eq!(row(&noise(1.0, 0.5, 4.0, (0.0, 0.0)), 50, 0..128), row(&four, 50, 0..128));
        assert_eq!(
            Filter::Perlin { scale: 1.0, amplitude: 1.0, attenuation: 0.5, repeat: 1.0, offset: (0.0, 0.0) }.name(),
            "Perlin noise"
        );
    }

    #[test]
    fn filters_stay_inside_the_selection() {
        let mut cover = vec![0u8; 48 * 40];
        for y in 0..40 {
            for x in 0..12 {
                cover[y * 48 + x] = 255;
            }
        }
        let sel = Selection::from_cover(48, 40, cover).unwrap();
        let b = Filter::Blur.apply(&probe(), Some(&sel));
        assert_eq!(b.pixel(8, 7)[0], 31);
        assert_eq!(row(&b, 15, 21..26), [0, 0, 0, 255, 255]);
    }
}
