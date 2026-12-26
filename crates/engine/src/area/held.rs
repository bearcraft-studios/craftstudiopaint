//! A brush's paint held by the lines of the reference layers ("Do not cross lines of reference
//! layer"): each dab is painted only where a small fill pressed at its centre would reach, no wider than
//! the dab, so its paint stops at the lines on the side the pen is on (the official help). A line with
//! a gap in it within the dab lets the paint round it, as it would a fill.
//!
//! GUESSES (the help doesn't say): a dab whose centre lies on a line paints that line's own pixels
//! alone; a dab off the canvas starts from the nearest pixel on it; a spray's particles are all held by the
//! spray's middle; the kept part's edge isn't smoothed (the paint's own edge is).
//!
//! What was looked at is kept for the next dab: the reference layers' tiles, and for each colour a dab
//! started on which of their pixels are about that colour, 64 to a word. So a dab costs a few rows of words.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{At, Bits, Grid, NONE, Near, SIDE, Source, all_alike, along, darker_on, straight, widen};
use crate::flood::{ScaleMode, brightness, tolerance_margin};
use crate::geom::{Affine, IRect, Vec2};
use crate::raster::{TILE, TILE_BYTES, Tile, next_version};
use crate::subtool::AntiOverflow;

/// For how many colours started on it is kept which pixels are about them.
const COLOURS: usize = 8;

/// The reference layers' lines, holding a stroke's paint.
pub struct Fence {
    source: Arc<dyn Source + Send + Sync>,
    grid: Grid,
    limit: i32,
    /// How far past the lines (or short of them) the paint goes.
    scaling: Option<(f32, ScaleMode)>,
    looked: Mutex<Looked>,
}

impl std::fmt::Debug for Fence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (w, h) = (self.grid.w, self.grid.h);
        f.debug_struct("Fence").field("size", &(w, h)).field("limit", &self.limit).finish_non_exhaustive()
    }
}

/// Which of a tile's pixels are about each colour started on, the last used last.
type ByColour = Vec<([i32; 4], HashMap<At, Arc<Bits>>)>;

#[derive(Default)]
struct Looked {
    tiles: HashMap<At, Option<Arc<Tile>>>,
    alike: ByColour,
    /// Which pixels the one left of them, right of, above and below them joins as an area grows onto its
    /// lines' darkest pixels.
    darker: HashMap<At, Arc<[Bits; 4]>>,
}

/// The pixels one dab may paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    x0: i32,
    y0: i32,
    rows: Rows,
}

impl Side {
    /// The memory it holds.
    pub fn bytes(&self) -> usize {
        size_of_val(self.rows.px.as_slice())
    }

    /// Whether it may paint pixel (`x`, `y`).
    #[inline]
    pub fn has(&self, x: i32, y: i32) -> bool {
        let (Ok(x), Ok(y)) = (usize::try_from(x - self.x0), usize::try_from(y - self.y0)) else { return false };
        let word = x / SIDE;
        word < self.rows.words && self.rows.px.get(y * self.rows.words + word).is_some_and(|w| w >> (x % SIDE) & 1 == 1)
    }
}

impl Fence {
    /// The lines of `source` as `o` reads them.
    pub fn new(source: Arc<dyn Source + Send + Sync>, o: &AntiOverflow) -> Fence {
        let (w, h) = source.size();
        let grid =
            Grid { w: w as usize, h: h as usize, cols: w.div_ceil(TILE) as usize, rows: h.div_ceil(TILE) as usize };
        let by = o.scaling.pixels();
        Fence {
            source,
            grid,
            limit: i32::from(tolerance_margin(if o.tolerance.is_finite() { o.tolerance } else { 0.0 })),
            scaling: (o.scaling_on && by != 0.0).then_some((by, o.scale_mode)),
            looked: Mutex::default(),
        }
    }

    // (never held while several tiles are worked out at once, nor while the source works its own out)
    fn looked(&self) -> MutexGuard<'_, Looked> {
        self.looked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn want(&self, at: &[At]) {
        let new: Vec<At> = {
            let looked = self.looked();
            at.iter().filter(|t| !looked.tiles.contains_key(t)).copied().collect()
        };
        if new.is_empty() {
            return;
        }
        let asked: Vec<(u32, u32)> = new.iter().map(|(x, y)| (*x as u32, *y as u32)).collect();
        let got = self.source.tiles(&asked);
        self.looked().tiles.extend(new.into_iter().zip(got));
    }

    fn px(&self, x: usize, y: usize) -> [u8; 4] {
        let at = (x / SIDE, y / SIDE);
        self.want(&[at]);
        let looked = self.looked();
        let tile = looked.tiles.get(&at).and_then(Option::as_ref);
        tile.and_then(|t| t.px.as_chunks::<4>().0.get((y % SIDE) * SIDE + x % SIDE)).copied().unwrap_or([0; 4])
    }

    /// The pixels of the tiles at `at` about the colour `seed`.
    fn alike(&self, seed: [i32; 4], at: &[At]) -> Vec<Arc<Bits>> {
        self.want(at);
        let (mut known, new) = {
            let mut looked = self.looked();
            let known = match looked.alike.iter().position(|(c, _)| *c == seed) {
                Some(i) => looked.alike.remove(i).1,
                None => HashMap::new(),
            };
            let new: Vec<(At, Option<Arc<Tile>>)> = at
                .iter()
                .filter(|t| !known.contains_key(t))
                .map(|t| (*t, looked.tiles.get(t).cloned().flatten()))
                .collect();
            (known, new)
        };
        let made =
            crate::par::map(&new, |(at, tile)| Arc::new(all_alike(self.grid, *at, tile.as_deref(), seed, self.limit)));
        known.extend(new.iter().map(|(at, _)| *at).zip(made));
        let out = at.iter().map(|t| known.get(t).cloned().unwrap_or_else(|| Arc::new(NONE))).collect();
        let mut looked = self.looked();
        if looked.alike.len() >= COLOURS {
            looked.alike.remove(0);
        }
        looked.alike.push((seed, known));
        out
    }

    /// For the tiles at `at`, which pixels the one left of them, right of, above and below them joins.
    fn darker(&self, at: &[At]) -> Vec<Arc<[Bits; 4]>> {
        self.want(&self.grid.round(at.iter().copied(), 1));
        let new: Vec<(At, Vec<Option<Arc<Tile>>>)> = {
            let looked = self.looked();
            at.iter()
                .filter(|t| !looked.darker.contains_key(t))
                .map(|t| (*t, five(*t).iter().map(|q| q.and_then(|q| looked.tiles.get(&q)?.clone())).collect()))
                .collect()
        };
        let made = crate::par::map(&new, |(at, tiles)| Arc::new(darker_of(self.grid, *at, tiles)));
        let mut looked = self.looked();
        looked.darker.extend(new.into_iter().map(|(at, _)| at).zip(made));
        at.iter().map(|t| looked.darker.get(t).cloned().unwrap_or_else(|| Arc::new([NONE; 4]))).collect()
    }

    /// The pixels a dab at `centre` reaching `reach` pixels may paint; none when nothing there holds it.
    pub fn side(&self, centre: Vec2, reach: f32) -> Option<Side> {
        let grid = self.grid;
        let canvas = IRect::from_size(grid.w as u32, grid.h as u32);
        if IRect::around(centre, reach).intersect(canvas).is_empty() {
            return None;
        }
        // (an area kept short of its lines looks for those just past the dab too)
        let back = self.scaling.map_or(0.0, |(by, _)| (-by).max(0.0));
        let part = IRect::around(centre, reach + back).intersect(canvas);
        let (x0, y0) = (part.x0 as usize, part.y0 as usize);
        let (x1, y1) = (part.x1 as usize, part.y1 as usize);
        let first = x0 / SIDE;
        let words = x1.div_ceil(SIDE) - first;
        let at: Vec<At> =
            (y0 / SIDE..y1.div_ceil(SIDE)).flat_map(|y| (first..first + words).map(move |x| (x, y))).collect();
        let on = |v: f32, side: usize| (v.max(0.0) as usize).min(side.saturating_sub(1));
        let seed = (on(centre.x, grid.w), on(centre.y, grid.h));
        let alike = self.alike(straight(self.px(seed.0, seed.1)), &at);
        let gather = |bits: &dyn Fn(usize) -> Option<Bits>| {
            let mut out = Rows::none(words, y1 - y0);
            for (k, (tx, ty)) in at.iter().enumerate() {
                let Some(bits) = bits(k) else { continue };
                for (y, row) in bits.iter().enumerate() {
                    if let Some(o) = (ty * SIDE + y).checked_sub(y0).and_then(|y| out.row_mut(y).get_mut(tx - first)) {
                        *o = *row;
                    }
                }
            }
            out
        };
        let alike = gather(&|k| alike.get(k).map(|b| **b));
        // the dab's reach
        let mut disc = Rows::none(words, y1 - y0);
        let r = reach + 1.0;
        for y in 0..y1 - y0 {
            let dy = (y + y0) as f32 + 0.5 - centre.y;
            let half = r * r - dy * dy;
            if half < 0.0 {
                continue;
            }
            let half = half.sqrt();
            let from = ((centre.x - half - 0.5).ceil().max(x0 as f32)) as usize;
            let to = ((centre.x + half + 0.5).floor().clamp(0.0, x1 as f32)) as usize;
            run(disc.row_mut(y), from - first * SIDE, to.saturating_sub(first * SIDE));
        }
        let mut open = disc.clone();
        open.with(&alike, |a, b| a & b);
        if back == 0.0 && open == disc {
            return None;
        }
        let mut area = Rows::none(words, y1 - y0);
        if let Some(sy) = seed.1.checked_sub(y0).filter(|y| *y < y1 - y0)
            && let Some(sx) = seed.0.checked_sub(first * SIDE)
        {
            if let Some(w) = area.row_mut(sy).get_mut(sx / SIDE) {
                *w = 1 << (sx % SIDE) & open.row(sy).get(sx / SIDE).copied().unwrap_or(0);
            }
            spread(&mut area, &open, sy);
        }
        match self.scaling {
            Some((by, mode)) if by < 0.0 => {
                let mut wall = Rows::none(words, y1 - y0);
                for y in 0..y1 - y0 {
                    run(wall.row_mut(y), x0 - first * SIDE, x1 - first * SIDE);
                }
                // (within the dab all it doesn't reach; round it what isn't of its colour)
                wall.with(&alike, |a, b| a & !b);
                let mut left = disc.clone();
                left.with(&area, |a, b| a & !b);
                wall.with(&left, |a, b| a | b);
                let near = Near::new(-by, mode != ScaleMode::Rectangle, grid.w.max(grid.h));
                area.with(&grown(&wall, &near), |a, b| a & !b);
            }
            Some((by, ScaleMode::Darkest)) => {
                let ways = self.darker(&at);
                let ways = [0, 1, 2, 3].map(|d| gather(&|k| ways.get(k).and_then(|w| w.get(d)).copied()));
                onto_darkest(&mut area, &disc, &ways, by.round().max(1.0) as usize);
            }
            Some((by, mode)) => {
                let near = Near::new(by + 1e-3, mode == ScaleMode::Round, grid.w.max(grid.h));
                area = grown(&area, &near);
                area.with(&disc, |a, b| a & b);
            }
            None => {}
        }
        if area == disc {
            return None;
        }
        Some(Side { x0: i32::try_from(first * SIDE).unwrap_or(i32::MAX), y0: part.y0, rows: area })
    }

    /// The lines within `margin` pixels of the path through `points`, for a vector line to keep: it is
    /// laid again without the reference layers, which may be changed or gone by then.
    pub fn kept(&self, points: &[Vec2], margin: f32) -> Held {
        let canvas = IRect::from_size(self.grid.w as u32, self.grid.h as u32);
        let mut at: BTreeSet<At> = BTreeSet::new();
        let mut last = IRect::EMPTY;
        let mut near = |p: Vec2| {
            let b = IRect::around(p, margin).intersect(canvas);
            if b.is_empty() {
                return;
            }
            let side = SIDE as i32;
            let tiles = IRect::new(b.x0 / side, b.y0 / side, (b.x1 - 1) / side + 1, (b.y1 - 1) / side + 1);
            if tiles != last {
                last = tiles;
                at.extend(
                    (tiles.y0..tiles.y1).flat_map(|y| (tiles.x0..tiles.x1).map(move |x| (x as usize, y as usize))),
                );
            }
        };
        points.first().into_iter().for_each(|p| near(*p));
        for w in points.windows(2) {
            let [a, b] = w else { continue };
            let steps = (a.distance(*b) / (SIDE as f32 / 2.0)).ceil().clamp(1.0, 1e5) as usize;
            (1..=steps).for_each(|k| near(a.lerp(*b, k as f32 / steps as f32)));
        }
        let at: Vec<At> = at.into_iter().collect();
        self.want(&at);
        let looked = self.looked();
        let tiles = at.iter().filter_map(|t| {
            let tile = looked.tiles.get(t)?.as_ref().filter(|t| !t.is_clear())?;
            Some(((t.0 as u32, t.1 as u32), tile.clone()))
        });
        Held::new((self.grid.w as u32, self.grid.h as u32), tiles.collect(), Affine::IDENTITY)
    }
}

/// Tile `at` and those left of, right of, above and below it.
fn five(at: At) -> [Option<At>; 5] {
    let (x, y) = at;
    [Some(at), x.checked_sub(1).map(|x| (x, y)), Some((x + 1, y)), y.checked_sub(1).map(|y| (x, y)), Some((x, y + 1))]
}

/// The pixels of tile `at` that the one left of them, right of, above and below them joins (see
/// [`darker_on`]), as places of the pixels joining them: `tiles` the tile and its neighbours as [`five`] has
/// them.
fn darker_of(grid: Grid, at: At, tiles: &[Option<Arc<Tile>>]) -> [Bits; 4] {
    let (x0, y0) = ((at.0 * SIDE) as isize, (at.1 * SIDE) as isize);
    let side = SIDE as isize;
    // the pixel `x`, `y` from the tile's corner, none off the canvas
    let px = |x: isize, y: isize| -> Option<[u8; 4]> {
        if x0 + x < 0 || y0 + y < 0 || x0 + x >= grid.w as isize || y0 + y >= grid.h as isize {
            return None;
        }
        let of = match (x < 0, x >= side, y < 0, y >= side) {
            (true, ..) => 1,
            (_, true, ..) => 2,
            (_, _, true, _) => 3,
            (.., true) => 4,
            _ => 0,
        };
        let i = (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize;
        let tile = tiles.get(of).and_then(Option::as_ref);
        Some(tile.and_then(|t| t.px.as_chunks::<4>().0.get(i)).copied().unwrap_or([0; 4]))
    };
    [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(dx, dy)| {
        let mut out = NONE;
        for (y, row) in out.iter_mut().enumerate() {
            for x in 0..SIDE {
                let (x, y) = (x as isize, y as isize);
                let (Some(from), Some(to)) = (px(x, y), px(x + dx, y + dy)) else { continue };
                let past = px(x + 2 * dx, y + 2 * dy);
                let joins = (from == to && past.is_none_or(|q| q == to)) || darker_on(from, to, past);
                *row |= u64::from(joins) << x;
            }
        }
        out
    })
}

/// Some rows of pixels, `words` times 64 each, the lowest bit leftmost.
#[derive(Clone, Debug, PartialEq)]
struct Rows {
    words: usize,
    px: Vec<u64>,
}

impl Rows {
    fn none(words: usize, rows: usize) -> Rows {
        Rows { words, px: vec![0; words * rows] }
    }

    fn rows(&self) -> usize {
        self.px.len().checked_div(self.words).unwrap_or(0)
    }

    fn row(&self, y: usize) -> &[u64] {
        self.px.get(y * self.words..(y + 1) * self.words).unwrap_or(&[])
    }

    fn row_mut(&mut self, y: usize) -> &mut [u64] {
        self.px.get_mut(y * self.words..(y + 1) * self.words).unwrap_or(&mut [])
    }

    fn with(&mut self, other: &Rows, f: impl Fn(u64, u64) -> u64) {
        self.px.iter_mut().zip(&other.px).for_each(|(a, b)| *a = f(*a, *b));
    }
}

/// Pixels `from`..`to` of a row set.
fn run(row: &mut [u64], from: usize, to: usize) {
    for (k, w) in row.iter_mut().enumerate() {
        let (a, b) = (from.max(k * SIDE), to.min((k + 1) * SIDE));
        if a < b {
            *w |= (u64::MAX >> (SIDE - (b - a))) << (a - k * SIDE);
        }
    }
}

/// `on` spread along its row through the pixels of `open` joined to it.
fn along_row(on: &mut [u64], open: &[u64]) {
    let mut last = 0;
    for (o, p) in on.iter_mut().zip(open) {
        *o = along((*o | last >> (SIDE - 1)) & p, *p);
        last = *o;
    }
    last = 0;
    for (o, p) in on.iter_mut().zip(open).rev() {
        *o = along((*o | last << (SIDE - 1)) & p, *p);
        last = *o;
    }
}

/// `on` (some pixels of row `from`) spread through the pixels of `open` joined to it.
fn spread(on: &mut Rows, open: &Rows, from: usize) {
    let rows = open.rows();
    let mut look = vec![false; rows];
    let ask = |look: &mut [bool], y: usize| {
        for y in [y.wrapping_sub(1), y + 1] {
            if let Some(l) = look.get_mut(y) {
                *l = true;
            }
        }
    };
    along_row(on.row_mut(from), open.row(from));
    ask(&mut look, from);
    let mut row = vec![0u64; open.words];
    let mut more = true;
    while more {
        more = false;
        for y in (0..rows).chain((0..rows).rev()) {
            if !look.get_mut(y).is_some_and(std::mem::take) {
                continue;
            }
            row.copy_from_slice(on.row(y));
            for beside in [y.checked_sub(1), Some(y + 1)].into_iter().flatten() {
                row.iter_mut().zip(on.row(beside)).for_each(|(a, b)| *a |= b);
            }
            row.iter_mut().zip(open.row(y)).for_each(|(a, b)| *a &= b);
            if row == on.row(y) {
                continue;
            }
            along_row(&mut row, open.row(y));
            on.row_mut(y).copy_from_slice(&row);
            ask(&mut look, y);
            more = true;
        }
    }
}

/// The pixels as near one of `on` as `near` says.
fn grown(on: &Rows, near: &Near) -> Rows {
    let rows = on.rows();
    let mut out = Rows::none(on.words, rows);
    let mut row = vec![0u64; on.words];
    for y in 0..rows {
        if on.row(y).iter().all(|w| *w == 0) {
            continue;
        }
        row.copy_from_slice(on.row(y));
        let mut wide = 0;
        for (dy, dx) in near.across.iter().enumerate().rev() {
            while wide < *dx {
                // each pixel is a run of 2 wide + 1 already: moved by no more, no hole is left
                let s = (*dx - wide).min(2 * wide + 1).min(SIDE - 1);
                widen(&mut row, s);
                wide += s;
            }
            for to in [y.checked_sub(dy), Some(y + dy)].into_iter().flatten() {
                out.row_mut(to).iter_mut().zip(&row).for_each(|(a, b)| *a |= b);
            }
        }
    }
    out
}

/// `area` grown within `most`, `steps` pixels at the furthest, the way `ways` (left, right, up and down)
/// say each pixel's neighbour joins it.
fn onto_darkest(area: &mut Rows, most: &Rows, ways: &[Rows; 4], steps: usize) {
    let [left, right, up, down] = ways;
    let mut front = area.clone();
    for _ in 0..steps {
        let mut next = Rows::none(area.words, area.rows());
        for y in 0..area.rows() {
            let from = front.row(y);
            if from.iter().all(|w| *w == 0) {
                continue;
            }
            let of = |way: &Rows, k: usize| from.get(k).copied().unwrap_or(0) & way.row(y).get(k).copied().unwrap_or(0);
            for (k, w) in next.row_mut(y).iter_mut().enumerate() {
                *w |= of(left, k) >> 1 | of(left, k + 1) << (SIDE - 1) | of(right, k) << 1;
                if k > 0 {
                    *w |= of(right, k - 1) >> (SIDE - 1);
                }
            }
            for (way, to) in [(up, y.checked_sub(1)), (down, Some(y + 1))] {
                let Some(to) = to else { continue };
                next.row_mut(to).iter_mut().enumerate().for_each(|(k, w)| *w |= of(way, k));
            }
        }
        next.with(most, |a, b| a & b);
        next.with(area, |a, b| a & !b);
        if next.px.iter().all(|w| *w == 0) {
            return;
        }
        area.with(&next, |a, b| a | b);
        front = next;
    }
}

/// The lines a vector line's paint is held by, kept with it: the reference layers' tiles round it as they
/// were when it was drawn, and where they lie now (they move with the line).
#[derive(Clone, Debug)]
pub struct Held {
    size: (u32, u32),
    /// By column and row, none clear.
    tiles: Arc<BTreeMap<(u32, u32), Arc<Tile>>>,
    place: Affine,
}

impl PartialEq for Held {
    fn eq(&self, o: &Held) -> bool {
        let place = |a: Affine| [a.a, a.b, a.c, a.d, a.e, a.f].map(f32::to_bits);
        let same = |a: &Arc<Tile>, b: &Arc<Tile>| Arc::ptr_eq(a, b) || a.px == b.px;
        self.size == o.size
            && place(self.place) == place(o.place)
            && (Arc::ptr_eq(&self.tiles, &o.tiles)
                || (self.tiles.len() == o.tiles.len()
                    && self.tiles.iter().zip(&*o.tiles).all(|(a, b)| a.0 == b.0 && same(a.1, b.1))))
    }
}

// (its numbers are compared by their bits)
impl Eq for Held {}

impl Held {
    /// `tiles` (by column and row) of a canvas of `size` pixels, moved to `place` since.
    pub fn new(size: (u32, u32), tiles: BTreeMap<(u32, u32), Arc<Tile>>, place: Affine) -> Held {
        // (a plain move, a mirroring or a quarter turn stays one past rounding: its pixels stay whole)
        // (and no minus nought: they are compared by their bits)
        let near = |v: f32| if (v - v.round()).abs() < 1e-4 && v.abs() < 1.5 { v.round() + 0.0 } else { v };
        let p = if place.is_finite() { place } else { Affine::IDENTITY };
        let place = Affine { a: near(p.a), b: near(p.b), c: near(p.c), d: near(p.d), e: p.e + 0.0, f: p.f + 0.0 };
        Held { size, tiles: Arc::new(tiles), place }
    }

    /// The canvas they were on, pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn tiles(&self) -> impl Iterator<Item = ((u32, u32), &Arc<Tile>)> {
        self.tiles.iter().map(|(at, t)| (*at, t))
    }

    /// Where they lie now, from where they were.
    pub fn place(&self) -> Affine {
        self.place
    }

    /// Moved with a line by `f`, the line lying from `lo` to `hi` (a bend is taken as the flat map nearest
    /// it there).
    pub fn moved(&self, f: impl Fn(Vec2) -> Vec2, lo: Vec2, hi: Vec2) -> Held {
        let (w, h) = ((hi.x - lo.x).max(100.0), (hi.y - lo.y).max(100.0));
        let o = f(lo);
        let x = (f(lo + Vec2::new(w, 0.0)) - o) * (1.0 / w);
        let y = (f(lo + Vec2::new(0.0, h)) - o) * (1.0 / h);
        let turn = Affine { a: x.x, b: x.y, c: y.x, d: y.y, e: 0.0, f: 0.0 };
        // (its own rounding taken off before the corner is put back, however far off the line lies)
        let turn = Held::new(self.size, BTreeMap::new(), turn).place;
        let at = turn.apply(lo);
        let by = Affine { e: o.x - at.x, f: o.y - at.y, ..turn };
        let mut out = Held::new(self.size, BTreeMap::new(), self.place.then(by));
        out.tiles = self.tiles.clone();
        out
    }

    /// With each tile `other` has too, just alike at the same place, shared with it.
    pub fn sharing(mut self, other: &Held) -> Held {
        let tiles = Arc::make_mut(&mut self.tiles);
        for (at, t) in tiles.iter_mut() {
            if let Some(o) = other.tiles.get(at)
                && !Arc::ptr_eq(o, t)
                && o.px == t.px
            {
                *t = o.clone();
            }
        }
        self
    }

    /// With `other`'s where it has none, when they lie alike (else as it is).
    pub fn joined(&self, other: &Held) -> Held {
        let mut out = self.clone();
        if (self.size, self.place) == (other.size, other.place) && !Arc::ptr_eq(&self.tiles, &other.tiles) {
            let tiles = Arc::make_mut(&mut out.tiles);
            for (at, t) in &*other.tiles {
                tiles.entry(*at).or_insert_with(|| t.clone());
            }
        }
        out
    }

    /// As a picture on a canvas of `width` × `height` pixels.
    pub fn on(self: &Arc<Held>, width: u32, height: u32) -> Arc<dyn Source + Send + Sync> {
        Arc::new(Placed { held: self.clone(), size: (width, height), back: self.place.inverse() })
    }
}

/// Kept lines where they lie now.
struct Placed {
    held: Arc<Held>,
    size: (u32, u32),
    /// From there back to where they were (none: they were pressed flat, there is nothing of them).
    back: Option<Affine>,
}

impl Source for Placed {
    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn tiles(&self, at: &[(u32, u32)]) -> Vec<Option<Arc<Tile>>> {
        if self.held.place == Affine::IDENTITY {
            return at.iter().map(|t| self.held.tiles.get(t).cloned()).collect();
        }
        let Some(back) = self.back else { return vec![None; at.len()] };
        crate::par::map(at, |t| self.moved(*t, back))
    }
}

impl Placed {
    /// The tile at `at`, each pixel taken from where it was: the pixel there, or (turned or resized) the most
    /// opaque of those it covers, the darkest of them, so that a thin line keeps whole.
    fn moved(&self, at: (u32, u32), back: Affine) -> Option<Arc<Tile>> {
        let (x0, y0) = ((at.0 * TILE) as f32, (at.1 * TILE) as f32);
        let side = SIDE as f32;
        let corners =
            [(0.0, 0.0), (side, 0.0), (0.0, side), (side, side)].map(|(x, y)| back.apply(Vec2::new(x0 + x, y0 + y)));
        let least = corners.iter().fold(Vec2::new(f32::MAX, f32::MAX), |m, p| Vec2::new(m.x.min(p.x), m.y.min(p.y)));
        let most = corners.iter().fold(Vec2::new(f32::MIN, f32::MIN), |m, p| Vec2::new(m.x.max(p.x), m.y.max(p.y)));
        let touches = |(tx, ty): &(u32, u32)| {
            let (x, y) = ((tx * TILE) as f32, (ty * TILE) as f32);
            x <= most.x + 1.0 && y <= most.y + 1.0 && x + side >= least.x - 1.0 && y + side >= least.y - 1.0
        };
        if !self.held.tiles.keys().any(touches) {
            return None;
        }
        let square = [back.a, back.b, back.c, back.d].iter().all(|v| [0.0, 1.0].contains(&v.abs()));
        let across = back.a.hypot(back.b).max(back.c.hypot(back.d));
        let looks = if square { 0 } else { across.ceil().clamp(1.0, 8.0) as usize };
        let steps: Vec<f32> = match looks {
            0 => vec![0.0],
            n => (0..=n).map(|k| k as f32 / n as f32 - 0.5).collect(),
        };
        let mut last = None;
        let mut look = |p: Vec2| -> [u8; 4] {
            if !(p.x >= 0.0 && p.y >= 0.0 && p.x < 1e9 && p.y < 1e9) {
                return [0; 4];
            }
            let (x, y) = (p.x as u32, p.y as u32);
            let t = (x / TILE, y / TILE);
            let tile = match last {
                Some((was, tile)) if was == t => tile,
                _ => self.held.tiles.get(&t),
            };
            last = Some((t, tile));
            let i = ((y % TILE) * TILE + x % TILE) as usize;
            tile.and_then(|t| t.px.as_chunks::<4>().0.get(i)).copied().unwrap_or([0; 4])
        };
        let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
        let mut any = false;
        for (i, o) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (x0 + (i % SIDE) as f32 + 0.5, y0 + (i / SIDE) as f32 + 0.5);
            for dy in &steps {
                for dx in &steps {
                    let p = look(back.apply(Vec2::new(x + dx, y + dy)));
                    if p[3] > o[3] || (p[3] == o[3] && p[3] > 0 && p != *o && brightness(p) < brightness(*o)) {
                        *o = p;
                    }
                }
            }
            any |= o[3] > 0;
        }
        any.then(|| Arc::new(Tile { px: px.into(), version: next_version() }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::Raster;
    use crate::subtool::Length;

    const INK: [u8; 4] = [0, 0, 0, 255];

    fn on() -> AntiOverflow {
        AntiOverflow { on: true, ..AntiOverflow::off() }
    }

    /// A 200 × 160 canvas with an upright line at x = 100, two pixels wide, whole.
    fn wall() -> Raster {
        let mut r = Raster::new(200, 160);
        for y in 0..160 {
            r.set_pixel(100, y, INK);
            r.set_pixel(101, y, INK);
        }
        r
    }

    fn fence(r: &Raster, o: &AntiOverflow) -> Fence {
        Fence::new(Arc::new(r.clone()), o)
    }

    /// What `side` lets through as its pixels, row by row (all of the canvas when nothing holds).
    fn let_through(f: &Fence, at: (f32, f32), reach: f32) -> Vec<bool> {
        let side = f.side(Vec2::new(at.0, at.1), reach);
        let (w, h) = (f.grid.w as i32, f.grid.h as i32);
        (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| side.as_ref().is_none_or(|s| s.has(x, y)))
            .collect()
    }

    /// The same found a pixel at a time, from what the setting says.
    fn slowly(r: &Raster, o: &AntiOverflow, at: (f32, f32), reach: f32) -> Vec<bool> {
        let (w, h) = (r.width() as usize, r.height() as usize);
        let limit = i32::from(tolerance_margin(o.tolerance));
        let px = |i: usize| r.pixel((i % w) as u32, (i / w) as u32);
        let clamp = |v: f32, n: usize| (v.max(0.0) as usize).min(n - 1);
        let seed = clamp(at.1, h) * w + clamp(at.0, w);
        let colour = straight(px(seed));
        let far = |i: usize| ((i % w) as f32 + 0.5 - at.0).hypot((i / w) as f32 + 0.5 - at.1);
        let disc = |i: usize| far(i) <= reach + 1.0;
        let alike = |i: usize| super::super::alike(px(i), colour, limit);
        let beside = |i: usize| {
            let (x, y) = (i % w, i / w);
            let mut out = Vec::new();
            if x > 0 {
                out.push((i - 1, (x > 1).then(|| i - 2)));
            }
            if x + 1 < w {
                out.push((i + 1, (x + 2 < w).then_some(i + 2)));
            }
            if y > 0 {
                out.push((i - w, (y > 1).then(|| i - 2 * w)));
            }
            if y + 1 < h {
                out.push((i + w, (y + 2 < h).then_some(i + 2 * w)));
            }
            out
        };
        let mut area = vec![false; w * h];
        let mut todo = Vec::new();
        if disc(seed) {
            area[seed] = true;
            todo.push(seed);
        }
        while let Some(i) = todo.pop() {
            for (j, _) in beside(i) {
                if !area[j] && disc(j) && alike(j) {
                    area[j] = true;
                    todo.push(j);
                }
            }
        }
        let by = if o.scaling_on { o.scaling.pixels() } else { 0.0 };
        let gap = |i: usize, j: usize| {
            let (dx, dy) = ((i % w).abs_diff(j % w) as f32, (i / w).abs_diff(j / w) as f32);
            if o.scale_mode == ScaleMode::Rectangle { dx.max(dy) } else { dx.hypot(dy) }
        };
        if by < 0.0 {
            let part = IRect::around(Vec2::new(at.0, at.1), reach - by).intersect(r.bounds());
            let in_part = |i: usize| {
                let (x, y) = ((i % w) as i32, (i / w) as i32);
                x >= part.x0 && x < part.x1 && y >= part.y0 && y < part.y1
            };
            let wall: Vec<usize> = (0..w * h).filter(|&i| in_part(i) && ((disc(i) && !area[i]) || !alike(i))).collect();
            return (0..w * h).map(|i| area[i] && !wall.iter().any(|&j| gap(i, j) <= -by)).collect();
        }
        if by > 0.0 && o.scale_mode == ScaleMode::Darkest {
            for _ in 0..by.round().max(1.0) as usize {
                let was = area.clone();
                for i in (0..w * h).filter(|&i| was[i]) {
                    for (j, past) in beside(i) {
                        if !was[j] && disc(j) && darker_on(px(i), px(j), past.map(px)) {
                            area[j] = true;
                        }
                    }
                }
            }
        } else if by > 0.0 {
            let from: Vec<usize> = (0..w * h).filter(|&i| area[i]).collect();
            return (0..w * h).map(|i| disc(i) && from.iter().any(|&j| gap(i, j) <= by + 1e-3)).collect();
        }
        area
    }

    /// Only what lies within the dab matters: outside it nothing is painted anyway.
    fn same_within(a: &[bool], b: &[bool], w: usize, at: (f32, f32), reach: f32) -> bool {
        a.iter().zip(b).enumerate().all(|(i, (a, b))| {
            let far = ((i % w) as f32 + 0.5 - at.0).hypot((i / w) as f32 + 0.5 - at.1);
            far > reach + 1.0 || a == b
        })
    }

    #[test]
    fn a_dab_stays_on_the_side_of_the_line_its_centre_is_on() {
        let f = fence(&wall(), &on());
        let s = f.side(Vec2::new(90.0, 80.0), 30.0).unwrap();
        assert!(s.has(90, 80) && s.has(99, 80) && s.has(70, 80));
        assert!(!s.has(100, 80) && !s.has(101, 80) && !s.has(102, 80) && !s.has(110, 80));
        // from the other side the other way round
        let s = f.side(Vec2::new(110.0, 80.0), 30.0).unwrap();
        assert!(s.has(102, 80) && s.has(120, 80) && !s.has(101, 80) && !s.has(95, 80));
        // nothing near holds nothing
        assert!(f.side(Vec2::new(40.0, 80.0), 30.0).is_none());
        // on the line, the line alone
        let s = f.side(Vec2::new(100.5, 80.0), 30.0).unwrap();
        assert!(s.has(100, 80) && s.has(101, 70) && !s.has(99, 80) && !s.has(102, 80));
    }

    #[test]
    fn paint_goes_round_a_line_only_through_a_gap_within_the_dab() {
        let mut r = wall();
        for y in 60..64 {
            r.set_pixel(100, y, [0; 4]);
            r.set_pixel(101, y, [0; 4]);
        }
        let f = fence(&r, &on());
        assert!(f.side(Vec2::new(90.0, 80.0), 30.0).unwrap().has(105, 80));
        assert!(!f.side(Vec2::new(90.0, 110.0), 30.0).unwrap().has(105, 110));
    }

    #[test]
    fn a_dab_is_held_as_a_pixel_by_pixel_look_says() {
        // lines every way, some broken, of several opacities, over a few tiles
        let mut r = Raster::new(200, 160);
        let mut rng = crate::random::Random::new(7);
        for _ in 0..26 {
            let (x, y) = (rng.unit() * 200.0, rng.unit() * 160.0);
            let (dx, dy) = (rng.unit() * 2.0 - 1.0, rng.unit() * 2.0 - 1.0);
            let v = [60, 160, 230, 255][(rng.unit() * 3.99) as usize];
            for k in 0..(rng.unit() * 120.0) as i32 {
                let (px, py) = (x + dx * k as f32, y + dy * k as f32);
                if px >= 0.0 && py >= 0.0 && k % 37 != 0 {
                    r.set_pixel(px as u32, py as u32, [0, 0, 0, v]);
                    if k % 3 == 0 {
                        r.set_pixel(px as u32 + 1, py as u32, [0, 0, 0, v / 2]);
                    }
                }
            }
        }
        let scaling = [
            (false, 0.0, ScaleMode::Round),
            (true, 3.0, ScaleMode::Round),
            (true, 2.0, ScaleMode::Rectangle),
            (true, 4.0, ScaleMode::Darkest),
            (true, -2.0, ScaleMode::Round),
            (true, -3.0, ScaleMode::Rectangle),
        ];
        // how many dabs a line held, by scaling and by tolerance (few reach a line of the opacity a high
        // tolerance asks for, so not for each pair)
        let (mut by_scaling, mut by_tolerance) = ([0; 6], [0; 3]);
        for (i, (scaling_on, by, scale_mode)) in scaling.into_iter().enumerate() {
            for (j, tolerance) in [0.0, 10.0, 60.0].into_iter().enumerate() {
                let o = AntiOverflow { tolerance, scaling_on, scaling: Length::px(by), scale_mode, ..on() };
                let f = fence(&r, &o);
                for _ in 0..8 {
                    let at = (rng.unit() * 210.0 - 5.0, rng.unit() * 170.0 - 5.0);
                    let reach = 4.0 + rng.unit() * 28.0;
                    let (fast, slow) = (let_through(&f, at, reach), slowly(&r, &o, at, reach));
                    assert!(same_within(&fast, &slow, 200, at, reach), "{o:?} at {at:?} reaching {reach}");
                    if !same_within(&slow, &vec![true; slow.len()], 200, at, reach) {
                        by_scaling[i] += 1;
                        by_tolerance[j] += 1;
                    }
                }
            }
        }
        assert!(by_scaling.iter().chain(&by_tolerance).all(|n| *n > 0), "{by_scaling:?} {by_tolerance:?}");
    }

    #[test]
    fn the_kept_lines_hold_a_dab_as_the_layers_did_and_move_with_it() {
        let f = fence(&wall(), &on());
        let path = [Vec2::new(80.0, 40.0), Vec2::new(80.0, 120.0)];
        let held = Arc::new(f.kept(&path, 40.0));
        assert!(held.tiles().count() > 0);
        let again = |h: &Arc<Held>| Fence::new(h.on(200, 160), &on());
        let at = Vec2::new(90.0, 80.0);
        assert_eq!(again(&held).side(at, 25.0), f.side(at, 25.0));
        // moved by whole pixels: the line moves with it
        let by = Vec2::new(-13.0, 20.0);
        let moved = Arc::new(held.moved(|p| p + by, Vec2::new(80.0, 40.0), Vec2::new(80.0, 120.0)));
        let s = again(&moved).side(at + by, 25.0).unwrap();
        assert!(s.has(86, 100) && !s.has(87, 100) && !s.has(92, 100));
        // mirrored, and back again, it is as it was
        let flip = |p: Vec2| Vec2::new(200.0 - p.x, p.y);
        let flipped = Arc::new(held.moved(flip, path[0], path[1]));
        let s = again(&flipped).side(Vec2::new(110.0, 80.0), 25.0).unwrap();
        assert!(s.has(100, 80) && !s.has(99, 80) && !s.has(90, 80));
        assert_eq!(flipped.moved(flip, flip(path[1]), flip(path[0])), *held);
    }

    #[test]
    fn a_turned_or_shrunk_line_still_holds() {
        let f = fence(&wall(), &on());
        let path = [Vec2::new(80.0, 40.0), Vec2::new(80.0, 120.0)];
        let held = f.kept(&path, 60.0);
        let about = Vec2::new(100.0, 80.0);
        for (angle, scale) in [(0.3f32, 1.0f32), (0.785, 1.0), (1.2, 0.4), (0.0, 0.3), (0.5, 2.5)] {
            let turn = Affine::translate(about * -1.0)
                .then(Affine::rotate(angle))
                .then(Affine::scale(scale))
                .then(Affine::translate(about));
            let moved = Arc::new(held.moved(|p| turn.apply(p), path[0], path[1]));
            let fence = Fence::new(moved.on(200, 160), &on());
            let (here, there) = (turn.apply(Vec2::new(92.0, 80.0)), turn.apply(Vec2::new(110.0, 80.0)));
            let s = fence.side(here, 24.0 * scale).unwrap();
            assert!(s.has(here.x as i32, here.y as i32), "{angle} {scale}");
            assert!(!s.has(there.x as i32, there.y as i32), "{angle} {scale}");
        }
    }

    #[test]
    fn kept_tiles_just_alike_are_shared() {
        let path = [Vec2::new(80.0, 40.0), Vec2::new(80.0, 120.0)];
        let a = fence(&wall(), &on()).kept(&path, 40.0);
        let b = fence(&wall(), &on()).kept(&path, 40.0);
        assert_eq!(a, b);
        let shared = b.sharing(&a);
        assert!(shared.tiles().zip(a.tiles()).all(|(x, y)| Arc::ptr_eq(x.1, y.1)));
    }
}
