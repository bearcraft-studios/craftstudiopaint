//! The brushes that mix their colour with the layer's: what they pick up and carry, and how a dab of theirs
//! goes onto the stroke's working copy of the layer.
//!
//! A wide dab lies on a million pixels, and what the brush carries after it must be known before the next
//! one is laid. So under a wide dab ([`THIN_FROM`]) the brush looks at a thin copy of the canvas, one pixel
//! in each 4 × 4 or 8 × 8, painted along with it: thousands of pixels still, whose average is within a
//! fraction of a level of all of theirs. The dabs themselves then wait, and each tile takes its own of them
//! at once. In the same way the running colour's blur, over a wide radius, is worked out for small squares
//! of the canvas and drawn out between them.

use std::sync::{Arc, OnceLock};

use super::planes::{Grid, Held, Place, Planes, SIDE, Slot, TILE_PX, opened, part, part_mut};
use super::stamp::{Reach, Stamp};
use super::{Look, SPREAD_PX, StrokePaint, grow};
use crate::blend::{self, Px};
use crate::geom::{IRect, Vec2};
use crate::raster::{Raster, TILE};
use crate::rows::{self, Four, ROW, Row};
use crate::stroke::{Dab, SprayDisc};
use crate::subtool::{ColourMixing, DualMode};
use crate::tip::{Covers, Shape};

/// How far round a spray's middle its paint is picked up, a share of the spray's size without its
/// chance (fitted: the stipple's marks 0.78 at full pressure, 0.70 at a quarter, as measured).
pub(super) const SPRAY_PICK_REACH: f32 = 0.85;

/// How a colour-mixing brush's opacity holds its paint, and its paper over the whole stroke: the paint
/// builds no further than the pixel's strongest dab's opacity to this power, times what the paper leaves
/// to it (fitted on the wet-in-wet's lines, whose paper leaves 0.89: its opacity's 0.33, 0.55, 0.78 and
/// 1 lay 0.45, 0.73, 0.84 and 0.95, here 0.48, 0.65, 0.80 and 0.93).
pub(super) const MIXING_OPACITY_POWER: f32 = 0.6;

/// The running colour: how far its carried colour follows what lies under the brush, in brush sizes
/// at a colour stretch of 50 (the length grows as stretch / (1 - stretch)).
const RUN_FOLLOW: f32 = 0.48;

/// From half this wide on, pixels, a dab picks up from the thin copy of the canvas...
pub(super) const THIN_FROM: f32 = 128.0;
/// ...of one pixel in 4 × 4, and from here on one in 8 × 8...
const THINNER_FROM: f32 = 512.0;
/// ...which also serves dabs down to this many of its pixels from their middle to their rim.
const THIN_LEAST: f32 = 32.0;

/// Past half this wide, pixels, all the pixels under a smearing dab count, else (but for a small one) every
/// other one.
pub(super) const SMEAR_ALL_PAST: f32 = 256.0;

/// The widest blur worked out for each pixel, pixels: a wider one for squares of 2, 4 or 8 a side, a
/// twenty-fifth of it at most.
const BLUR_BY_PIXEL: usize = 50;

/// How much of each pixel's colour the running colour takes from the carried one at a colour
/// stretch (0..1): none without stretch, 0.74 at 50 and 0.93 at 100 (measured), straight between.
pub(super) fn run_keep(stretch: f32) -> f32 {
    let s = if stretch.is_finite() { stretch.clamp(0.0, 1.0) } else { 0.0 };
    if s <= 0.5 { 1.48 * s } else { 0.74 + 0.38 * (s - 0.5) }
}

/// The running colour's share of the brush's colour in a perceptual mix for an amount of paint
/// (0..1) and a colour stretch (0..1): measured over white at amounts 40, 80 and 100 (0.672, 0.91,
/// 0.954, no different at stretches 0 and 50), straight between; at a stretch of 100 less (0.762
/// of it at 40, 0.903 at 80), growing in from 50.
pub(super) fn running_amount(amount: f32, stretch: f32) -> f32 {
    const MEASURED: [(f32, f32); 4] = [(0.0, 0.0), (0.4, 0.672), (0.8, 0.91), (1.0, 0.954)];
    let a = if amount.is_finite() { amount.clamp(0.0, 1.0) } else { 0.0 };
    let s = if stretch.is_finite() { stretch.clamp(0.0, 1.0) } else { 0.0 };
    let mut t = 0.954;
    for w in MEASURED.windows(2) {
        if let [(x0, y0), (x1, y1)] = *w
            && a <= x1
        {
            t = y0 + (y1 - y0) * (a - x0) / (x1 - x0);
            break;
        }
    }
    let at_full = 0.621 + 0.3525 * a;
    let w = ((s - 0.5) / 0.5).clamp(0.0, 1.0);
    t * (1.0 - w * (1.0 - at_full))
}

/// The amount of paint a blending brush lays as it shows: the share of a perceptual mix (measured
/// at amounts 20, 50 and 80 over white, straight between).
pub(super) fn shown_amount(amount: f32) -> f32 {
    const MEASURED: [(f32, f32); 5] = [(0.0, 0.0), (0.2, 0.373), (0.5, 0.817), (0.8, 0.966), (1.0, 1.0)];
    let a = if amount.is_finite() { amount.clamp(0.0, 1.0) } else { 0.0 };
    for w in MEASURED.windows(2) {
        if let [(x0, y0), (x1, y1)] = *w
            && a <= x1
        {
            return y0 + (y1 - y0) * (a - x0) / (x1 - x0);
        }
    }
    1.0
}

/// How a dab mixes the brush's colour with a colour picked up.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mixing {
    brush: [f32; 3],
    amount: f32,
    /// The dab's density of paint.
    density: f32,
    perceptual: bool,
    correction: u8,
}

impl Mixing {
    /// `source` mixed with the brush's colour; `base`: the opacity the paint picks up besides the colour's
    /// own (blending: the stroke's own paint under the dab).
    fn paint(&self, source: Px, base: f32) -> Px {
        let rgb = if source[3] > 1e-4 {
            blend::mix(blend::straight(source), self.brush, self.amount, self.perceptual, self.correction)
        } else {
            self.brush
        };
        let a0 = source[3].max(base);
        let alpha = a0 + (1.0 - a0) * self.density;
        [rgb[0] * alpha, rgb[1] * alpha, rgb[2] * alpha, alpha]
    }
}

/// What a dab of a brush that mixes colours lays.
#[derive(Clone, Debug)]
pub(super) enum Paint {
    /// (another brush's dab)
    None,
    /// Blending: one paint for the whole dab, the paint on the brush.
    One(Px),
    /// The running colour: each pixel's own.
    Each(Arc<Running>),
}

/// The running colour's paint: the layer (as it was before the stroke) blurred, each pixel's colour mixed
/// with the carried one by the stretch (measured: 0.74 at 50, 0.93 at 100), then with the brush's.
#[derive(Debug)]
pub(super) struct Running {
    carried: Px,
    keep: f32,
    mixing: Mixing,
    /// The dab's pixels, its blur's radius and passes.
    area: IRect,
    radius: usize,
    passes: usize,
    under: OnceLock<Under>,
}

/// How the picture blurred by `radius` pixels is worked out: 0 not at all (there is no blur), 1 for each pixel,
/// else for squares of so many pixels a side.
fn blurred_by(radius: usize) -> usize {
    match radius {
        0 => 0,
        r if r < BLUR_BY_PIXEL => 1,
        r if r < 2 * BLUR_BY_PIXEL => 2,
        r if r < 4 * BLUR_BY_PIXEL => 4,
        _ => 8,
    }
}

/// The memory what lies under a running colour's dab on `area` takes at the most, its blur's radius `blur`.
pub(super) fn under_bytes(area: IRect, blur: f32) -> usize {
    let radius = blur.max(0.0).round() as usize;
    let squares = |side: u32, q: usize| (side as usize + 2 * radius) / q + 2;
    let px = match blurred_by(radius) {
        0 => 0,
        1 => area.width() as usize * area.height() as usize,
        q => squares(area.width(), q) * squares(area.height(), q),
    };
    px * size_of::<Px>()
}

/// What lies under a running colour's dab.
#[derive(Debug)]
enum Under {
    /// The layer as it was, not blurred.
    Layer,
    /// Blurred, for each pixel of the dab's (row by row, each channel its own).
    Pixels([Vec<f32>; 4]),
    /// The paint itself for squares of the canvas.
    Squares(Squares),
}

/// A smooth picture known at the middles of the canvas's squares of `q` × `q` pixels.
#[derive(Debug)]
struct Squares {
    q: usize,
    /// The first square, across and down, and how many.
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    px: [Vec<f32>; 4],
}

/// Where a place between the middles of a line of squares falls: the one before it and the share past it.
fn between(at: f32, n: usize) -> (usize, f32) {
    let last = n.saturating_sub(1) as f32;
    let at = at.clamp(0.0, last);
    let i = (at as usize).min(n.saturating_sub(2));
    (i, at - i as f32)
}

impl Squares {
    /// The picture at canvas row `y`, from pixel `x` on, `n` of them.
    fn row(&self, x: i32, y: i32, n: usize, out: &mut Four) {
        let q = self.q as f32;
        let place = |v: i32, from: i32| (v as f32 + 0.5) / q - from as f32 - 0.5;
        let (j, down) = between(place(y, self.y), self.h);
        let w = self.w;
        // the squares' own line at this height, as far as the row needs it
        let (first, _) = between(place(x, self.x), w);
        let mut line = [0.0f32; ROW + 2];
        let next = |k: usize| k.saturating_add(1).min(w.saturating_sub(1));
        for (to, px) in out.iter_mut().zip(&self.px) {
            let above = px.get(j * w..(j + 1) * w).unwrap_or(&[]);
            let below = px.get((j + 1).min(self.h.saturating_sub(1)) * w..).unwrap_or(&[]);
            let some = above.iter().zip(below).skip(first);
            line.iter_mut().zip(some).for_each(|(o, (a, b))| *o = a + (b - a) * down);
            for (i, o) in to.iter_mut().enumerate().take(n) {
                let (k, along) = between(place(x + i as i32, self.x), w);
                let at = |k: usize| line.get(k.saturating_sub(first)).copied().unwrap_or(0.0);
                let (a, b) = (at(k), at(next(k)));
                *o = a + (b - a) * along;
            }
        }
    }
}

/// The parts of a line of squares a blur takes in round each one's middle: from, to, each as the squares
/// before it and the share past them.
fn reaches(first: i32, n: usize, q: usize, radius: usize, from: i32, to: i32) -> Vec<[(usize, f32); 2]> {
    let (side, r) = (q as f32, radius as f32 + 0.5);
    let start = first as f32 * side;
    let place = |v: f32| {
        let at = ((v.clamp(from as f32, to as f32) - start) / side).clamp(0.0, n as f32);
        let i = (at as usize).min(n.saturating_sub(1));
        (i, at - i as f32)
    };
    (0..n)
        .map(|k| {
            let middle = start + (k as f32 + 0.5) * side;
            [place(middle - r), place(middle + r)]
        })
        .collect()
}

/// `f` on each strip of columns of a picture `w` wide: its first column and its rows. (A sum down a column is
/// the column's own, so the threads share the strips out; and a strip's rows stay at hand.)
fn by_strips(a: &mut [Px], w: usize, much: bool, f: impl Fn(usize, &mut [&mut [Px]]) + Sync) {
    const STRIP: usize = 256;
    let mut strips: Vec<(usize, Vec<&mut [Px]>)> = (0..w).step_by(STRIP).map(|x| (x, Vec::new())).collect();
    for row in a.chunks_mut(w.max(1)) {
        strips.iter_mut().zip(row.chunks_mut(STRIP)).for_each(|(strip, part)| strip.1.push(part));
    }
    crate::par::each_mut(&mut strips, much, |(x, rows)| f(*x, rows));
}

/// `sum` and `more` together, and `sum` without `less`.
#[inline]
fn plus(sum: Px, more: &Px) -> Px {
    let ([a, b, c, d], [e, f, g, h]) = (sum, *more);
    [a + e, b + f, c + g, d + h]
}

#[inline]
fn minus(sum: Px, less: &Px) -> Px {
    let ([a, b, c, d], [e, f, g, h]) = (sum, *less);
    [a - e, b - f, c - g, d - h]
}

/// A picture `w` wide blurred as [`super::box_blur`] blurs each of its channels, to the bit.
pub(super) fn blur_pixels(a: &mut [Px], w: usize, radius: usize, passes: usize) {
    if radius == 0 || w == 0 {
        return;
    }
    let much = a.len() as u64 >= SPREAD_PX;
    let norm = 1.0 / (2 * radius + 1) as f32;
    let mut b = vec![[0.0f32; 4]; a.len()];
    for _ in 0..passes {
        let mut lines: Vec<(&[Px], &mut [Px])> = a.chunks(w).zip(b.chunks_mut(w)).collect();
        crate::par::each_mut(&mut lines, much, |(from, to)| {
            let mut sum = from.iter().take(radius + 1).fold([0.0; 4], plus);
            for (i, o) in to.iter_mut().enumerate() {
                *o = sum.map(|v| v * norm);
                sum = plus(sum, from.get(i + radius + 1).unwrap_or(&[0.0; 4]));
                sum = minus(sum, i.checked_sub(radius).and_then(|k| from.get(k)).unwrap_or(&[0.0; 4]));
            }
        });
        let b = b.as_flattened();
        by_strips(a, w, much, |x, rows| {
            let n = rows.first().map_or(0, |r| r.len());
            let line = |y: usize| b.get((y * w + x) * 4..(y * w + x + n) * 4);
            let none = vec![0.0f32; n * 4];
            let mut sums = none.clone();
            for from in (0..=radius).map_while(line) {
                sums.iter_mut().zip(from).for_each(|(s, v)| *s += v);
            }
            for (y, to) in rows.iter_mut().enumerate() {
                let new = line(y + radius + 1).unwrap_or(&none);
                let old = y.checked_sub(radius).and_then(line).unwrap_or(&none);
                let sums = sums.iter_mut().zip(new).zip(old);
                to.as_flattened_mut().iter_mut().zip(sums).for_each(|(o, ((s, new), old))| {
                    *o = *s * norm;
                    *s = *s + new - old;
                });
            }
        });
    }
}

/// A field of squares, `w` a row, blurred as [`super::box_blur`] blurs pixels, `passes` times: across (`along`:
/// each square's reach), then down.
fn blur_squares(
    a: &mut [Px],
    w: usize,
    along: &[[(usize, f32); 2]],
    down: &[[(usize, f32); 2]],
    norm: f32,
    passes: usize,
) {
    let much = a.len() as u64 >= SPREAD_PX / 4;
    // the sum up to a place between two squares, `a` before it and `b` after
    let upto = |a: Px, b: &Px, t: f32| plus(a, &minus(*b, &a).map(|v| v * t));
    for _ in 0..passes {
        let mut rows: Vec<&mut [Px]> = a.chunks_mut(w.max(1)).collect();
        crate::par::each_mut(&mut rows, much, |row| {
            let mut sums = Vec::with_capacity(row.len() + 2);
            let mut sum = [0.0; 4];
            sums.push(sum);
            for v in row.iter() {
                sum = plus(sum, v);
                sums.push(sum);
            }
            sums.push([0.0; 4]);
            let at = |(i, t): (usize, f32)| match sums.get(i..).and_then(<[Px]>::first_chunk::<2>) {
                Some([a, b]) => upto(*a, b, t),
                None => [0.0; 4],
            };
            for (o, [from, to]) in row.iter_mut().zip(along) {
                *o = minus(at(*to), &at(*from)).map(|v| v * norm);
            }
        });
        by_strips(a, w, much, |_, rows| {
            let n = rows.first().map_or(0, |r| r.len());
            let mut columns = vec![[0.0f32; 4]; n * (rows.len() + 1)];
            for (y, row) in rows.iter().enumerate() {
                let (above, rest) = columns.split_at_mut((y + 1) * n);
                let above = above.get(y * n..).unwrap_or(&[]);
                rest.iter_mut().zip(above).zip(row.iter()).for_each(|((s, a), v)| *s = plus(*a, v));
            }
            let line = |i: usize| columns.get(i * n..(i + 1) * n).unwrap_or(&[]);
            for (row, [from, to]) in rows.iter_mut().zip(down) {
                let (f0, f1, t0, t1) = (line(from.0), line(from.0 + 1), line(to.0), line(to.0 + 1));
                let ends = f0.iter().zip(f1).zip(t0.iter().zip(t1));
                row.iter_mut().zip(ends).for_each(|(o, ((f0, f1), (t0, t1)))| {
                    *o = minus(upto(*t0, t1, to.1), &upto(*f0, f1, from.1)).map(|v| v * norm);
                });
            }
        });
    }
}

/// A picture's channels, each its own, by its rows of `w`.
type Lines<'a> = Vec<[&'a mut [f32]; 4]>;

fn lines_of(px: &mut [Vec<f32>; 4], w: usize) -> Lines<'_> {
    let [a, b, c, d] = px.each_mut().map(|c| c.chunks_mut(w.max(1)));
    a.zip(b).zip(c).zip(d).map(|(((a, b), c), d)| [a, b, c, d]).collect()
}

/// A layer's averages over the canvas's squares of a few pixels, each tile's worked out when first asked
/// for and kept for the stroke.
#[derive(Debug)]
pub(super) struct Averages {
    /// A square's side, and how many a tile has across.
    q: usize,
    per: usize,
    cols: u32,
    tiles: Vec<OnceLock<Vec<Px>>>,
}

impl Averages {
    pub fn new(of: &Raster, q: usize) -> Averages {
        let (cols, rows) = of.grid();
        let q = q.clamp(1, SIDE);
        Averages { q, per: SIDE / q, cols, tiles: (0..cols * rows).map(|_| OnceLock::new()).collect() }
    }

    /// Tile `tx`, `ty`'s squares, row by row (none where it is clear). A packed tile stays so: this is all that
    /// is asked of it.
    pub fn tile(&self, of: &Raster, tx: u32, ty: u32) -> &[Px] {
        if tx >= self.cols {
            return &[];
        }
        let Some(kept) = self.tiles.get((ty * self.cols + tx) as usize) else { return &[] };
        kept.get_or_init(|| {
            let Some(tile) = of.tile(tx, ty).map(|t| t.px.read()) else { return Vec::new() };
            // (the pixels past the canvas's edges are no part of it)
            let on = |edge: u32, t: u32| (edge.saturating_sub(t * TILE) as usize).min(SIDE);
            let (wide, high) = (on(of.width(), tx), on(of.height(), ty));
            let mut out = vec![[0.0; 4]; self.per * self.per];
            for (y, row) in tile.as_chunks::<4>().0.chunks(SIDE).enumerate().take(high) {
                let to = out.get_mut(y / self.q * self.per..).unwrap_or(&mut []);
                for (o, part) in to.iter_mut().zip(row.get(..wide).unwrap_or(&[]).chunks(self.q)) {
                    for px in part {
                        for (o, v) in o.iter_mut().zip(px) {
                            *o += f32::from(*v);
                        }
                    }
                }
            }
            for (k, o) in out.iter_mut().enumerate() {
                let count = |i: usize, most: usize| (i * self.q + self.q).min(most).saturating_sub(i * self.q);
                let n = count(k % self.per, wide) * count(k / self.per, high);
                *o = o.map(|v| v / (n.max(1) as f32 * 255.0));
            }
            out
        })
    }

    /// The squares from (`x`, `y`) on, `n` of a row of them.
    fn row(&self, of: &Raster, x: i32, y: i32, n: usize, mut put: impl FnMut(usize, Px)) {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else { return };
        let mut k = 0;
        while k < n {
            let (tx, i) = ((x + k) / self.per, (x + k) % self.per);
            let some = (self.per - i).min(n - k);
            let tile = self.tile(of, tx as u32, (y / self.per) as u32);
            for (o, px) in tile.iter().skip(y % self.per * self.per + i).take(some).enumerate() {
                put(k + o, *px);
            }
            k += some;
        }
    }
}

impl Look {
    /// The averages of the layer as it was over squares of `q` (2, 4 or 8) pixels.
    fn averages(&self, q: usize) -> &Averages {
        let [two, four, eight] = &*self.averages;
        let kept = match q {
            0..=2 => two,
            3..=4 => four,
            _ => eight,
        };
        kept.get_or_init(|| Averages::new(&self.before, q.next_power_of_two().clamp(2, 8)))
    }

    /// The working copy of the layer in tile `at`, before anything is painted there.
    pub fn started(&self, at: Place) -> Slot {
        let mut out = vec![0.0; TILE_PX * 4];
        let on = at.rect();
        let mut px: Four = [[0.0; ROW]; 4];
        for j in 0..SIDE {
            if at.grid.step == 1 {
                let Some(tile) = self.before.tile(at.tx, at.ty) else { break };
                rows::apart(tile.pixels().get(j * SIDE..(j + 1) * SIDE).unwrap_or(&[]), &mut px);
            } else {
                self.thin_row(at.grid.step, on.x0, on.y0 + j as i32, SIDE, &mut px);
            }
            for (c, from) in px.iter().enumerate() {
                part_mut(&mut out, c, 0, j, SIDE).copy_from_slice(from);
            }
        }
        Some(Arc::new(out))
    }

    /// The layer as it was at a thin grid's pixels from (`x`, `y`) on: their squares' averages.
    fn thin_row(&self, step: i32, x: i32, y: i32, n: usize, out: &mut Four) {
        *out = [[0.0; ROW]; 4];
        self.averages(step.max(1) as usize).row(&self.before, x, y, n, |k, px| {
            for (o, v) in out.iter_mut().zip(px) {
                if let Some(o) = o.get_mut(k) {
                    *o = v;
                }
            }
        });
    }

    /// The layer as it was over `area` blurred by `radius` pixels (row by row, premultiplied, each channel its
    /// own).
    fn blurred_before(&self, area: IRect, radius: usize, passes: usize) -> [Vec<f32>; 4] {
        let ext = grow(area, radius as i32).intersect(self.before.bounds());
        let (w, h) = (ext.width() as usize, ext.height() as usize);
        let much = (w * h) as u64 >= SPREAD_PX;
        let mut own = vec![[0.0f32; 4]; w * h];
        let mut rows: Vec<_> = (ext.y0..ext.y1).zip(own.chunks_mut(w.max(1))).collect();
        crate::par::each_mut(&mut rows, much, |(y, row)| {
            let (ty, j) = (*y as u32 / TILE, *y as usize % SIDE);
            let mut x = ext.x0 as usize;
            let mut rest = std::mem::take(row);
            while !rest.is_empty() {
                let i = x % SIDE;
                let (part, more) = rest.split_at_mut((SIDE - i).min(rest.len()));
                if let Some(tile) = self.before.tile(x as u32 / TILE, ty) {
                    let from = tile.pixels().iter().skip(j * SIDE + i);
                    part.iter_mut().zip(from).for_each(|(o, p)| *o = p.map(|v| f32::from(v) / 255.0));
                }
                x += part.len();
                rest = more;
            }
        });
        blur_pixels(&mut own, w, radius, passes);
        let (dx, dy) = ((area.x0 - ext.x0) as usize, (area.y0 - ext.y0) as usize);
        let (across, down) = (area.width() as usize, area.height() as usize);
        let mut out = [(); 4].map(|()| vec![0.0f32; across * down]);
        for (y, [r, g, b, a]) in lines_of(&mut out, across).into_iter().enumerate() {
            let from = own.get((y + dy) * w + dx..).unwrap_or(&[]);
            let to = r.iter_mut().zip(g).zip(b).zip(a);
            to.zip(from).for_each(|((((r, g), b), a), p)| [*r, *g, *b, *a] = *p);
        }
        out
    }

    /// The running colour's paint `r` for squares of `q` pixels: the layer blurred, then mixed.
    fn squares(&self, r: &Running, q: usize) -> Squares {
        let ext = grow(r.area, r.radius as i32).intersect(self.before.bounds());
        let side = q as i32;
        let (x, y) = (ext.x0.div_euclid(side), ext.y0.div_euclid(side));
        let (w, h) = (((ext.x1 + side - 1) / side - x) as usize, ((ext.y1 + side - 1) / side - y) as usize);
        let much = (w * h) as u64 >= SPREAD_PX / 4;
        let mut own = vec![[0.0f32; 4]; w * h];
        let averages = self.averages(q);
        let mut rows: Vec<_> = (y..).zip(own.chunks_mut(w.max(1))).collect();
        crate::par::each_mut(&mut rows, much, |(y, row)| {
            averages.row(&self.before, x, *y, w, |k, v| {
                if let Some(o) = row.get_mut(k) {
                    *o = v;
                }
            });
        });
        let along = reaches(x, w, q, r.radius, ext.x0, ext.x1);
        let down = reaches(y, h, q, r.radius, ext.y0, ext.y1);
        let norm = q as f32 / (2 * r.radius + 1) as f32;
        blur_squares(&mut own, w, &along, &down, norm, r.passes);
        let mut px = [(); 4].map(|()| vec![0.0f32; w * h]);
        let mut rows: Vec<_> = own.chunks(w.max(1)).zip(lines_of(&mut px, w)).collect();
        crate::par::each_mut(&mut rows, much, |(from, [red, green, blue, alpha])| {
            let to = red.iter_mut().zip(green.iter_mut()).zip(blue.iter_mut()).zip(alpha.iter_mut());
            for ((((red, green), blue), alpha), blurred) in to.zip(from.iter()) {
                [*red, *green, *blue, *alpha] = r.mixing.paint(blend::lerp4(*blurred, r.carried, r.keep), 0.0);
            }
        });
        Squares { q, x, y, w, h, px }
    }

    /// Lays a colour-mixing brush's dab onto tile `at` of the working copy; whether it reached any of it.
    ///
    /// Each pixel goes toward the dab's paint by its coverage (times the second brush's mask), or, blending
    /// tips by darkening, takes its paint from its strongest dab, the weaker ones after it adding nothing
    /// (fitted: the crayon's and pastel's lines, whose ink stays within their strongest dabs' at every
    /// pressure). The paint builds no further than the pixel's strongest dab's opacity lets it, as any
    /// stroke's (fitted: the wet-in-wet's lines at four pressures lay 0.45, 0.73, 0.84 and 0.95 where its
    /// opacity's dynamics give 0.33, 0.55, 0.78 and 1; the fine gouache's opacity at random, its strongest
    /// dab near 1 everywhere, holds nothing), never taking away paint already there.
    pub fn mix(&self, stamp: &Stamp, reach: &Reach, at: Place, held: &mut Held) -> bool {
        let (mut v, mut hit) = ([0.0; ROW], [0.0; ROW]);
        let Some(first) = (reach.on.y0..reach.on.y1).find(|&y| reach.row(y, &mut v, Some(&mut hit))) else {
            return false;
        };
        let (n, i) = reach.columns();
        if held.work.is_none() {
            held.work = self.started(at);
        }
        // (the second brush's colours blend with the paint, and only its shape's own mode is a mask)
        let masked = self.has.dual && !(self.dual_rgb && self.s.dual.mode != DualMode::Normal);
        let second = if self.has.dual { held.dual.clone() } else { None };
        let seconds = if self.dual_rgb { held.dual_colours.clone() } else { None };
        let work = opened(&mut held.work, 4);
        let mut most = self.has.alpha.then(|| opened(&mut held.alpha, 1));
        let mut cap = self.has.cap.then(|| opened(&mut held.cap, 1));
        let mut density = self.has.density.then(|| opened(&mut held.density, 1));
        let one = match stamp.paint {
            Paint::One(p) => p.map(|c| [c; ROW]),
            _ => [[0.0; ROW]; 4],
        };
        let mut paint = one;
        let mut last = None;
        for gy in first..reach.on.y1 {
            if gy > first && !reach.row(gy, &mut v, Some(&mut hit)) {
                continue;
            }
            let j = gy.rem_euclid(SIDE as i32) as usize;
            if masked {
                let none = [0.0; ROW];
                let over = part(&second, 0, i, j, n).unwrap_or(none.get(..n).unwrap_or(&[]));
                rows::dualled(self.s.dual.mode, v.get_mut(..n).unwrap_or(&mut []), over);
                v.iter_mut().zip(&hit).for_each(|(v, h)| *v *= h);
            }
            if let Paint::Each(r) = &stamp.paint {
                r.row(self, reach.on.x0, gy, n, &mut last, &mut paint);
            }
            if let Some(second) = part(&second, 0, i, j, n).filter(|_| self.dual_rgb) {
                if matches!(stamp.paint, Paint::One(_)) {
                    paint = one;
                }
                for (k, second) in second.iter().enumerate().filter(|(_, s)| **s > 0.0) {
                    let own = paint.each_ref().map(|c| c.get(k).copied().unwrap_or(0.0));
                    let a = own[3];
                    if a > 1e-6 {
                        let [r, g, b] =
                            self.with_second(blend::straight(own), 1.0, &seconds, j * SIDE + i + k, *second);
                        for (c, v) in paint.iter_mut().zip([r * a, g * a, b * a]) {
                            if let Some(c) = c.get_mut(k) {
                                *c = v;
                            }
                        }
                    }
                }
            }
            // how far each pixel goes toward the paint, and whether it goes at all
            v.iter_mut().for_each(|v| *v = v.clamp(0.0, 1.0));
            if let Some(most) = most.as_deref_mut() {
                let most = part_mut(most, 0, i, j, n);
                if self.s.stroke.darken_tips {
                    most.iter_mut().zip(&mut v).for_each(|(most, v)| {
                        let (was, k) = (*most, *v);
                        let share = (k - was) / (1.0 - was).max(1e-6);
                        *v = if k > was { share } else { 0.0 };
                        *most = if k > was { k } else { was };
                    });
                } else {
                    // a paper over the whole stroke and the watercolour edge work on what the stroke built up
                    most.iter_mut().zip(&v).for_each(|(a, k)| *a += k * (1.0 - *a));
                }
            }
            let laid = &v;
            if let Some(density) = density.as_deref_mut() {
                let own = stamp.density;
                part_mut(density, 0, i, j, n).iter_mut().zip(laid).for_each(|(d, k)| {
                    *d = if *k > 0.0 { d.max(own) } else { *d };
                });
            }
            let [p0, p1, p2, p3] = &paint;
            // the opacity first: past what holds it, the pixel's paint is thinned to that
            let mut thin = [1.0f32; ROW];
            let alpha = part_mut(work, 3, i, j, n);
            if let Some(cap) = cap.as_deref_mut() {
                let own = stamp.opacity;
                let cap = part_mut(cap, 0, i, j, n);
                let all = alpha.iter_mut().zip(p3).zip(laid).zip(cap).zip(&mut thin);
                all.for_each(|((((w, p), k), cap), thin)| {
                    let now = if *k > 0.0 { cap.max(own) } else { *cap };
                    let out = *w + (p - *w) * k;
                    let limit = now.max(*w);
                    let over = (out > limit) & (out > 1e-6);
                    *thin = if over { limit / out } else { 1.0 };
                    *w = if over { limit } else { out };
                    *cap = now;
                });
            } else {
                alpha.iter_mut().zip(p3).zip(laid).for_each(|((w, p), k)| *w += (p - *w) * k);
            }
            for (c, p) in [p0, p1, p2].into_iter().enumerate() {
                let all = part_mut(work, c, i, j, n).iter_mut().zip(p).zip(laid).zip(&thin);
                all.for_each(|(((w, p), k), thin)| *w = (*w + (p - *w) * k) * thin);
            }
        }
        true
    }

    /// The dab's own round shape as it looks for colour, every `step`-th pixel standing for the square round
    /// it (its rim as soft as that is wide).
    pub fn picking(shape: Shape<'static>, step: i32) -> Shape<'static> {
        let wide = step.max(1) as f32;
        let radius = shape.radius + (wide - 1.0) / 2.0;
        Shape { picture: None, hardness: 1.0, edge: wide, strip: None, radius, ..shape }
    }
}

impl Running {
    /// The memory it takes at the most, once what lies under it is worked out.
    pub fn bytes(&self) -> usize {
        under_bytes(self.area, self.radius as f32)
    }

    /// Works out what lies under the dab, if that wasn't yet; from how many pixels, or squares of them.
    pub fn prepare(&self, look: &Look) -> u64 {
        if self.under.get().is_none() {
            // (worked out by several threads, which may meet it again meanwhile: not while it is held)
            let made = match blurred_by(self.radius) {
                0 => Under::Layer,
                1 => Under::Pixels(look.blurred_before(self.area, self.radius, self.passes)),
                q => Under::Squares(look.squares(self, q)),
            };
            let _ = self.under.set(made);
        }
        match self.under.get() {
            Some(Under::Pixels([px, ..])) => px.len() as u64,
            Some(Under::Squares(s)) => (s.w * s.h) as u64,
            _ => 0,
        }
    }

    /// The paint at canvas row `y` from pixel `x` on, `n` pixels; `last` the colour last mixed and what it
    /// made (a plain ground is mixed once).
    fn row(&self, look: &Look, x: i32, y: i32, n: usize, last: &mut Option<(Px, Px)>, out: &mut Four) {
        self.prepare(look);
        let mut under: Four = [[0.0; ROW]; 4];
        match self.under.get() {
            Some(Under::Squares(s)) => {
                s.row(x, y, n, out);
                return;
            }
            Some(Under::Pixels(px)) => {
                let from = (y - self.area.y0) as usize * self.area.width() as usize + (x - self.area.x0) as usize;
                for (c, px) in under.iter_mut().zip(px) {
                    c.iter_mut().zip(px.iter().skip(from).take(n)).for_each(|(c, v)| *c = *v);
                }
            }
            _ => {
                let (tx, ty) = (x as u32 / TILE, y as u32 / TILE);
                if let Some(tile) = look.before.tile(tx, ty) {
                    let from = (y as usize % SIDE) * SIDE + x as usize % SIDE;
                    rows::apart(tile.pixels().get(from..from + n).unwrap_or(&[]), &mut under);
                }
            }
        }
        for k in 0..n {
            let source =
                blend::lerp4(under.each_ref().map(|c| c.get(k).copied().unwrap_or(0.0)), self.carried, self.keep);
            let paint = match *last {
                Some((from, made)) if from.map(f32::to_bits) == source.map(f32::to_bits) => made,
                _ => self.mixing.paint(source, 0.0),
            };
            *last = Some((source, paint));
            for (c, v) in out.iter_mut().zip(paint) {
                if let Some(c) = c.get_mut(k) {
                    *c = v;
                }
            }
        }
    }
}

/// How far round its middle dab `dab` picks its paint up, pixels.
fn picks_from(dab: &Dab) -> f32 {
    dab.spray.map_or(dab.radius, |d| d.radius * SPRAY_PICK_REACH)
}

/// One pixel in how many, each way, a dab picking up from `radius` round it wants looked at.
fn thin_step(radius: f32) -> i32 {
    if radius >= THINNER_FROM { 8 } else { 4 }
}

/// Whether `dab` picks up from the thin copy of the canvas as it is, one pixel in `step` each way.
pub(super) fn looks_thin(dab: &Dab, step: i32) -> bool {
    let radius = picks_from(dab);
    radius >= THIN_FROM && step >= thin_step(radius) && radius >= THIN_LEAST * step as f32
}

/// The paint on a colour-mixing brush, and where and for which spray it was picked up.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Carried {
    /// (premultiplied) and where it was last picked up.
    on: Option<(Px, f32, f32)>,
    /// The spray whose paint was last picked up, and that paint (its particles share it).
    shared: Option<(SprayDisc, Px)>,
}

impl StrokePaint {
    /// What dab `dab`, which reaches `area`, lays.
    pub(super) fn paint_of(&mut self, dab: &Dab, area: IRect) -> Paint {
        let ink = &self.look.s.ink;
        let running = ink.mixing == ColourMixing::RunningColour;
        let stretch = (ink.colour_stretch / 100.0).clamp(0.0, 1.0);
        let mixing = Mixing {
            brush: [dab.colour.r, dab.colour.g, dab.colour.b],
            // the amount of paint as it shows (measured: the mixes laid with no stretch over white sit
            // where a perceptual mix at 0.373, 0.817 and 0.966 does for amounts 20, 50 and 80, within
            // 2.5 levels; straight between); the running colour's own (measured too: `running_amount`)
            amount: if running { running_amount(dab.paint_amount, stretch) } else { shown_amount(dab.paint_amount) },
            density: dab.paint_density,
            perceptual: ink.perceptual,
            // (the running colour's mixes measured as plain perceptual ones, the brightness correction
            // set to the middle level)
            correction: if running { 0 } else { ink.brightness_correction },
        };
        let passes = if ink.high_quality_blur { 3 } else { 1 };
        // a spray's particles share one paint, picked up once under the whole spray (measured: the
        // stipple's marks each about as dark as the others, never darker where they cross, lighter
        // where the band holds less paint)
        let shared = match (dab.spray, self.carried.shared) {
            (Some(d), Some((k, c))) if d == k => Some(c),
            _ => None,
        };
        let carried = shared.unwrap_or_else(|| {
            let at = match dab.spray {
                Some(d) => Dab { x: d.x, y: d.y, radius: picks_from(dab), thickness: 1.0, picture: None, ..*dab },
                None => *dab,
            };
            let carried = self.pick_up(&at, running, stretch, &mixing);
            self.carried.shared = dab.spray.map(|d| (d, carried));
            carried
        });
        if !running {
            return Paint::One(carried);
        }
        Paint::Each(Arc::new(Running {
            carried,
            keep: run_keep(stretch),
            mixing,
            area,
            radius: dab.blur.max(0.0).round() as usize,
            passes,
            under: OnceLock::new(),
        }))
    }

    /// The paint on a colour-mixing brush after dab `dab` picks up what lies under it.
    fn pick_up(&mut self, dab: &Dab, running: bool, stretch: f32, mixing: &Mixing) -> Px {
        // blending: what lies under the dab as the layer was before the stroke (the stroke's own
        // paint isn't picked up again), mixed with the brush's colour, is where the paint heads;
        // the paint on the brush starts as the colour under the first dab and follows that over a
        // length set by the colour stretch and the amount (fitted to fourteen measured strokes:
        // (0.8 + 0.052 × stretch) × (1 - amount)^1.9 brush sizes; 4.3 levels off on average)
        // (both read the layer as it was before the stroke: measured, the stroke's own paint isn't
        // picked up again)
        // the opacity blending picks up does count the stroke's own paint (measured on a clear layer:
        // the gouache's single dab lays its density times its flow, its line builds to 0.91 at a
        // density of 60)
        let (under, picked) = self.look_under(dab, !running);
        let size = (dab.radius * 2.0).max(1.0);
        let reach = if running {
            // the running colour carries what it picked up over 0.48 brush sizes at a stretch of 50,
            // never letting go at 100 and at once at 0 (measured: the red carried into white and
            // white into red at the band's edges)
            RUN_FOLLOW * size * stretch / (1.0 - stretch).max(1e-4)
        } else {
            size * (0.8 + 5.2 * stretch) * (1.0 - dab.paint_amount.clamp(0.0, 1.0)).powf(1.9)
        };
        let follow = |moved: f32| if reach > 1e-3 { 1.0 - (-moved / reach).exp() } else { 1.0 };
        let carried = match self.carried.on {
            // the first dab: the colour under it, as far towards the paint as half a dab goes
            None if !running => blend::lerp4(under, mixing.paint(under, picked), follow(dab.radius)),
            None => under,
            Some((c, cx, cy)) if !running => {
                let moved = (dab.x - cx).hypot(dab.y - cy);
                blend::lerp4(c, mixing.paint(under, picked), follow(moved))
            }
            Some((c, cx, cy)) => {
                let moved = (dab.x - cx).hypot(dab.y - cy);
                blend::lerp4(c, under, follow(moved))
            }
        };
        self.carried.on = Some((carried, dab.x, dab.y));
        carried
    }

    /// The average, weighted by the dab's shape, of the layer as it was under it, and (`own`) of the opacity
    /// there now, the stroke's own paint counted.
    fn look_under(&mut self, dab: &Dab, own: bool) -> (Px, f32) {
        // (every other pixel of a big dab is enough)
        let step = if dab.radius > 24.0 { 2 } else { 1 };
        let shape = self.look.shape(dab);
        if !(dab.radius >= THIN_FROM && self.thin_for(dab.radius, own)) {
            if own {
                self.settle();
            }
            let laid = Look::picking(shape, 1);
            let area = IRect::around(Vec2::new(dab.x, dab.y), laid.reach()).intersect(self.look.before.bounds());
            let across = |n: u32| u64::from(n.div_ceil(step as u32));
            self.work.looked += across(area.width()) * across(area.height());
            let work = |tx: i32, ty: i32| self.planes.held(tx, ty).map(|h| &h.work);
            return average(&self.look.before, &laid, dab, step, |tx, ty| if own { work(tx, ty) } else { None });
        }
        let Some(thin) = &self.thin else { return ([0.0; 4], 0.0) };
        let grid = thin.grid;
        let shape = Look::picking(shape, grid.step);
        let laid = shape.laid(dab.x, dab.y);
        let area = IRect::around(Vec2::new(dab.x, dab.y), shape.reach()).intersect(self.look.before.bounds());
        let on = grid.within(area);
        self.work.looked += u64::from(on.width()) * u64::from(on.height());
        let (mut sum, mut picked, mut weight) = ([0.0f32; 4], 0.0f32, 0.0f32);
        let (mut cover, mut px): (Row, Four) = ([0.0; ROW], [[0.0; ROW]; 4]);
        let mut x = on.x0;
        while x < on.x1 {
            let i = x.rem_euclid(SIDE as i32) as usize;
            let n = (SIDE - i).min((on.x1 - x) as usize);
            let across = laid.across(grid.at(x), grid.step, n);
            for y in on.y0..on.y1 {
                laid.row(&across, grid.at(y), &mut cover);
                let cover = cover.get(..n).unwrap_or(&[]);
                self.look.thin_row(grid.step, x, y, n, &mut px);
                let dot = |a: &[f32]| a.iter().zip(cover).fold(0.0f32, |s, (v, c)| s + v * c);
                for (s, c) in sum.iter_mut().zip(&px) {
                    *s += dot(c);
                }
                weight += cover.iter().sum::<f32>();
                if own {
                    let j = y.rem_euclid(SIDE as i32) as usize;
                    let held = thin.held(x.div_euclid(SIDE as i32), y.div_euclid(SIDE as i32));
                    let [_, _, _, was] = &px;
                    picked += dot(held.and_then(|h| part(&h.work, 3, i, j, n)).unwrap_or(was));
                }
            }
            x += n as i32;
        }
        if weight > 0.0 { (sum.map(|v| v / weight), picked / weight) } else { ([0.0; 4], 0.0) }
    }

    /// Sees to a thin copy of the canvas for a dab of `radius`, with (`own`) what the stroke has painted of it;
    /// false when it is to look at the canvas itself.
    fn thin_for(&mut self, radius: f32, own: bool) -> bool {
        let step = thin_step(radius);
        match self.thin.as_ref().map(|t| t.grid.step) {
            Some(own) if own >= step => return radius >= THIN_LEAST * own as f32,
            _ => {}
        }
        self.thin = Some(if own {
            self.settle();
            self.planes.thinned(&self.look.before, step, |at| self.look.started(at))
        } else {
            Planes::new(&self.look.before, Grid::thin(step))
        });
        true
    }
}

/// The average of the picture `of` under the dab, weighted by its shape `shape` (premultiplied), every pixel
/// counted: a wide dab lies over most of its tiles whole, and those are summed up as they are.
pub(super) fn average_of_all(of: &Raster, shape: &Shape<'static>, dab: &Dab) -> Px {
    let area = IRect::around(Vec2::new(dab.x, dab.y), shape.reach()).intersect(of.bounds());
    if area.is_empty() {
        return [0.0; 4];
    }
    let side = SIDE as i32;
    let tiles = |from: i32, to: i32| from.div_euclid(side)..=(to - 1).div_euclid(side);
    let laid = shape.laid(dab.x, dab.y);
    let (mut sum, mut weight) = ([0.0f64; 4], 0.0f64);
    let (mut cover, mut px): (Row, Four) = ([0.0; ROW], [[0.0; ROW]; 4]);
    for (tx, ty) in tiles(area.y0, area.y1).flat_map(|ty| tiles(area.x0, area.x1).map(move |tx| (tx, ty))) {
        let on = IRect::new(tx * side, ty * side, (tx + 1) * side, (ty + 1) * side).intersect(area);
        let covers = laid.covers(on.x0, on.y0, on.x1, on.y1);
        if covers == Covers::Nothing {
            continue;
        }
        let n = on.width() as usize;
        let from = on.x0.rem_euclid(side) as usize;
        let tile = of.tile(tx as u32, ty as u32).map(|t| t.px.look());
        let tile = tile.as_ref().map(|t| t.as_chunks::<4>().0);
        let row = |y: i32| {
            let from = y.rem_euclid(side) as usize * SIDE + from;
            tile.and_then(|t| t.get(from..from + n))
        };
        if covers == Covers::All {
            weight += n as f64 * f64::from(on.height());
            for some in (on.y0..on.y1).filter_map(row) {
                sum.iter_mut().zip(rows::sums(some)).for_each(|(s, v)| *s += f64::from(v) / 255.0);
            }
            continue;
        }
        let across = laid.across(on.x0, 1, n);
        for y in on.y0..on.y1 {
            laid.row(&across, y, &mut cover);
            let cover = cover.get(..n).unwrap_or(&[]);
            weight += f64::from(cover.iter().sum::<f32>());
            if let Some(some) = row(y) {
                rows::apart(some, &mut px);
                for (s, c) in sum.iter_mut().zip(&px) {
                    *s += f64::from(c.iter().zip(cover).fold(0.0f32, |s, (v, c)| s + v * c));
                }
            }
        }
    }
    if weight > 0.0 { sum.map(|v| (v / weight) as f32) } else { [0.0; 4] }
}

/// The average of the picture `of` under the dab, weighted by its shape `shape` (premultiplied), every
/// `step`-th pixel; and that of the opacity of what `over` holds by tile, the picture's where it holds nothing.
pub(super) fn average<'a>(
    of: &Raster,
    shape: &Shape<'static>,
    dab: &Dab,
    step: usize,
    over: impl Fn(i32, i32) -> Option<&'a Slot>,
) -> (Px, f32) {
    let area = IRect::around(Vec2::new(dab.x, dab.y), shape.reach()).intersect(of.bounds());
    if area.is_empty() {
        return ([0.0; 4], 0.0);
    }
    // each part of a row that lies in one tile
    let mut parts = Vec::new();
    let mut x = area.x0;
    let laid = shape.laid(dab.x, dab.y);
    while x < area.x1 {
        let end = ((x.div_euclid(SIDE as i32) + 1) * SIDE as i32).min(area.x1);
        let n = ((end - x) as usize).div_ceil(step);
        parts.push((x, n, laid.across(x, step as i32, n)));
        x += (n * step) as i32;
    }
    let (mut sum, mut picked, mut weight) = ([0.0f32; 4], 0.0f32, 0.0f32);
    let mut cover = [0.0; ROW];
    let clear = [0u8; 4];
    for y in (area.y0..area.y1).step_by(step) {
        let (ty, j) = (y.div_euclid(SIDE as i32), y.rem_euclid(SIDE as i32) as usize);
        for (x, n, across) in &parts {
            laid.row(across, y, &mut cover);
            let (tx, i) = (x.div_euclid(SIDE as i32), x.rem_euclid(SIDE as i32) as usize);
            let tile = of.tile(tx as u32, ty as u32).map_or(&[][..], |t| t.pixels());
            let own = over(tx, ty).and_then(|s| part(s, 3, 0, j, SIDE));
            for (k, c) in cover.iter().enumerate().take(*n).filter(|(_, c)| **c > 0.0) {
                let at = i + k * step;
                let px = tile.get(j * SIDE + at).unwrap_or(&clear).map(|v| f32::from(v) / 255.0);
                for (s, v) in sum.iter_mut().zip(px) {
                    *s += v * c;
                }
                picked += own.and_then(|o| o.get(at)).copied().unwrap_or(px[3]) * c;
                weight += c;
            }
        }
    }
    if weight > 0.0 { (sum.map(|v| v / weight), picked / weight) } else { ([0.0; 4], 0.0) }
}
