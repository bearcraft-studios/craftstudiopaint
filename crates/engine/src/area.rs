//! The area a fill or auto select finds, worked out tile by tile from the pixel pressed: only the
//! tiles it reaches are looked at (and, for a picture of several layers, worked out). A tile's 64 rows
//! are kept as 64 bits each, so spreading, thickening and thinning go by whole rows.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use crate::flood::{FillSettings, MAX_GAP, MIN_GAP, ScaleMode, brightness, tolerance_margin};
use crate::geom::IRect;
use crate::raster::{Raster, TILE, Tile};

mod held;
pub use held::{Fence, Held, Side};

const SIDE: usize = TILE as usize;
/// A tile's pixels, a bit each: row by row, the lowest bit leftmost.
type Bits = [u64; SIDE];
const NONE: Bits = [0; SIDE];

/// A picture a fill looks at, handed out by the tile.
pub trait Source: Sync {
    fn size(&self) -> (u32, u32);
    /// The tiles at `at` (column, row), in that order; none where nothing is.
    fn tiles(&self, at: &[(u32, u32)]) -> Vec<Option<Arc<Tile>>>;
}

impl Source for Raster {
    fn size(&self) -> (u32, u32) {
        (self.width(), self.height())
    }

    fn tiles(&self, at: &[(u32, u32)]) -> Vec<Option<Arc<Tile>>> {
        at.iter().map(|(tx, ty)| self.tile(*tx, *ty).cloned()).collect()
    }
}

/// How much of each pixel an area covers (0..255), only the tiles it reaches kept.
#[derive(Clone, Debug)]
pub struct Cover {
    width: u32,
    height: u32,
    /// By row and column, each `TILE` × `TILE` bytes row by row, none all 0.
    tiles: BTreeMap<(u32, u32), Arc<[u8]>>,
}

impl Cover {
    /// From a list row by row; none when its length doesn't fit.
    pub fn from_rows(width: u32, height: u32, rows: &[u8]) -> Option<Cover> {
        if rows.len() != width as usize * height as usize {
            return None;
        }
        let mut tiles = BTreeMap::new();
        let wide = (width as usize).max(1);
        for (ty, band) in rows.chunks(wide * SIDE).enumerate() {
            for tx in 0..wide.div_ceil(SIDE) {
                let part = |row: &'_ [u8]| -> std::ops::Range<usize> { tx * SIDE..((tx + 1) * SIDE).min(row.len()) };
                if band.chunks(wide).all(|row| row.get(part(row)).is_none_or(|p| p.iter().all(|v| *v == 0))) {
                    continue;
                }
                let mut px = vec![0u8; SIDE * SIDE];
                for (to, row) in px.chunks_mut(SIDE).zip(band.chunks(wide)) {
                    for (a, b) in to.iter_mut().zip(row.get(part(row)).unwrap_or(&[])) {
                        *a = *b;
                    }
                }
                tiles.insert((ty as u32, tx as u32), px.into());
            }
        }
        Some(Cover { width, height, tiles })
    }

    /// From a list row by row of what `part` of the canvas holds (inside it); none when its length
    /// doesn't fit. Only the tiles `part` touches are gone through.
    pub fn from_part(width: u32, height: u32, part: IRect, rows: &[u8]) -> Option<Cover> {
        let whole = IRect::from_size(width, height);
        if part.intersect(whole) != part || rows.len() != part.width() as usize * part.height() as usize {
            return None;
        }
        let mut tiles = BTreeMap::new();
        if part.is_empty() {
            return Some(Cover { width, height, tiles });
        }
        let (x0, y0, across) = (part.x0 as usize, part.y0 as usize, part.width() as usize);
        for tx in x0 / SIDE..(x0 + across).div_ceil(SIDE) {
            let (from, to) = (x0.max(tx * SIDE), (x0 + across).min((tx + 1) * SIDE));
            let mut row = rows.chunks(across).enumerate().map(|(k, r)| (y0 + k, r)).peekable();
            while let Some((y, _)) = row.peek() {
                let ty = y / SIDE;
                let mut px = vec![0u8; SIDE * SIDE];
                let mut any = 0;
                while let Some((y, r)) = row.next_if(|(y, _)| y / SIDE == ty) {
                    let at = (y % SIDE) * SIDE + from % SIDE;
                    let of = r.get(from - x0..to - x0).unwrap_or(&[]);
                    for (a, b) in px.get_mut(at..at + of.len()).unwrap_or(&mut []).iter_mut().zip(of) {
                        *a = *b;
                        any |= *b;
                    }
                }
                if any != 0 {
                    tiles.insert((ty as u32, tx as u32), px.into());
                }
            }
        }
        Some(Cover { width, height, tiles })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The tiles it reaches, by column and row.
    pub fn tiles(&self) -> impl Iterator<Item = ((u32, u32), &[u8])> {
        self.tiles.iter().map(|((ty, tx), px)| ((*tx, *ty), &**px))
    }

    /// The whole list, row by row.
    pub fn to_rows(&self) -> Vec<u8> {
        let wide = self.width as usize;
        let mut out = vec![0u8; wide * self.height as usize];
        for ((ty, tx), px) in &self.tiles {
            let x0 = *tx as usize * SIDE;
            for (y, row) in px.chunks(SIDE).enumerate() {
                let from = (*ty as usize * SIDE + y) * wide;
                let part = out.get_mut(from + x0..from + (x0 + SIDE).min(wide)).unwrap_or(&mut []);
                for (a, b) in part.iter_mut().zip(row) {
                    *a = *b;
                }
            }
        }
        out
    }
}

/// The canvas in tiles.
#[derive(Clone, Copy)]
struct Grid {
    w: usize,
    h: usize,
    cols: usize,
    rows: usize,
}

/// A tile's column and row.
type At = (usize, usize);

impl Grid {
    /// The pixels of tile `at` that are on the canvas.
    fn canvas(&self, at: At) -> Bits {
        let mut out = NONE;
        let wide = self.w.saturating_sub(at.0 * SIDE);
        let row = if wide >= SIDE { u64::MAX } else { (1u64 << wide) - 1 };
        for r in out.iter_mut().take(self.h.saturating_sub(at.1 * SIDE)) {
            *r = row;
        }
        out
    }

    /// The tiles within `k` of any of `at`, those included.
    fn round(&self, at: impl IntoIterator<Item = At>, k: usize) -> Vec<At> {
        let mut out = BTreeSet::new();
        for (tx, ty) in at {
            for y in ty.saturating_sub(k)..(ty + k + 1).min(self.rows) {
                for x in tx.saturating_sub(k)..(tx + k + 1).min(self.cols) {
                    out.insert((x, y));
                }
            }
        }
        out.into_iter().collect()
    }
}

/// Some of the canvas's pixels; the tiles with none of them may be left out.
#[derive(Default)]
struct Pixels(HashMap<At, Box<Bits>>);

impl Pixels {
    fn at(&self, at: At) -> Bits {
        self.0.get(&at).map_or(NONE, |b| **b)
    }

    fn add(&mut self, at: At, bits: &Bits) {
        if *bits != NONE {
            let to = self.0.entry(at).or_insert_with(|| Box::new(NONE));
            to.iter_mut().zip(bits).for_each(|(a, b)| *a |= b);
        }
    }

    fn has(&self, x: usize, y: usize) -> bool {
        self.0.get(&(x / SIDE, y / SIDE)).and_then(|b| b.get(y % SIDE)).is_some_and(|row| row >> (x % SIDE) & 1 == 1)
    }

    fn set(&mut self, x: usize, y: usize) {
        let to = self.0.entry((x / SIDE, y / SIDE)).or_insert_with(|| Box::new(NONE));
        if let Some(row) = to.get_mut(y % SIDE) {
            *row |= 1 << (x % SIDE);
        }
    }

    /// The pixels right beside these, across and down, in tile `at` (some of these among them).
    fn beside(&self, at: At) -> Bits {
        let own = self.at(at);
        let mut out = NONE;
        let up = if at.1 > 0 { self.at((at.0, at.1 - 1)) } else { NONE };
        let left = if at.0 > 0 { self.at((at.0 - 1, at.1)) } else { NONE };
        let (down, right) = (self.at((at.0, at.1 + 1)), self.at((at.0 + 1, at.1)));
        let row = |b: &Bits, y: usize| b.get(y).copied().unwrap_or(0);
        for (y, o) in out.iter_mut().enumerate() {
            let r = row(&own, y);
            let above = if y == 0 { row(&up, SIDE - 1) } else { row(&own, y - 1) };
            let below = if y + 1 == SIDE { row(&down, 0) } else { row(&own, y + 1) };
            *o = r << 1 | r >> 1 | row(&left, y) >> 63 | row(&right, y) << 63 | above | below;
        }
        out
    }
}

fn and(a: &Bits, b: &Bits) -> Bits {
    let mut out = *a;
    out.iter_mut().zip(b).for_each(|(a, b)| *a &= b);
    out
}

fn less(a: &Bits, b: &Bits) -> Bits {
    let mut out = *a;
    out.iter_mut().zip(b).for_each(|(a, b)| *a &= !b);
    out
}

/// The places of a tile's pixels, across and down in it.
fn each(bits: Bits) -> impl Iterator<Item = (usize, usize)> {
    bits.into_iter().enumerate().flat_map(|(y, mut row)| {
        std::iter::from_fn(move || {
            (row != 0).then(|| {
                let x = row.trailing_zeros() as usize;
                row &= row - 1;
                (x, y)
            })
        })
    })
}

/// `on` spread along its row through the pixels of `open` joined to it.
fn along(on: u64, open: u64) -> u64 {
    let (mut up, mut down) = (on & open, on & open);
    let (mut p, mut q) = (open, open);
    for s in [1, 2, 4, 8, 16, 32] {
        up |= p & (up << s);
        p &= p << s;
        down |= q & (down >> s);
        q &= q >> s;
    }
    up | down
}

/// `on` spread through the pixels of `open` joined to it within the tile.
fn within_tile(on: &mut Bits, open: &Bits) {
    loop {
        let was = *on;
        let mut last = 0;
        for (o, p) in on.iter_mut().zip(open) {
            *o = along((*o | last) & p, *p);
            last = *o;
        }
        last = 0;
        for (o, p) in on.iter_mut().zip(open).rev() {
            *o = along((*o | last) & p, *p);
            last = *o;
        }
        if *on == was {
            return;
        }
    }
}

/// The pixels joined (across and down) to `seed` among those `open` gives for the tiles asked for
/// (asked once each, a whole ring of them together), until `stop` says so of a tile's pixels: then
/// what was found so far, and true.
fn joined(
    grid: Grid,
    seed: (usize, usize),
    mut open: impl FnMut(&[At]) -> Vec<Bits>,
    stop: impl Fn(At, &Bits) -> bool,
) -> (Pixels, bool) {
    let mut got = Pixels::default();
    let mut opens = Pixels::default();
    let mut asked = BTreeSet::new();
    let mut next = Pixels::default();
    next.set(seed.0, seed.1);
    while !next.0.is_empty() {
        let now = std::mem::take(&mut next);
        let new: Vec<At> = now.0.keys().filter(|at| asked.insert(**at)).copied().collect();
        for (at, bits) in new.iter().zip(open(&new)) {
            opens.add(*at, &bits);
        }
        for (at, seeds) in now.0 {
            let (p, was) = (opens.at(at), got.at(at));
            let mut on = was;
            on.iter_mut().zip(seeds.iter().zip(&p)).for_each(|(o, (s, p))| *o |= s & p);
            if on == was {
                continue;
            }
            within_tile(&mut on, &p);
            got.add(at, &on);
            if stop(at, &on) {
                return (got, true);
            }
            let fresh = less(&on, &was);
            let (tx, ty) = at;
            let mut hand = |to: At, f: &dyn Fn(usize) -> u64| {
                let mut bits = NONE;
                bits.iter_mut().enumerate().for_each(|(y, r)| *r = f(y));
                next.add(to, &bits);
            };
            let row = |y: usize| fresh.get(y).copied().unwrap_or(0);
            if tx > 0 {
                hand((tx - 1, ty), &|y| (row(y) & 1) << 63);
            }
            if tx + 1 < grid.cols {
                hand((tx + 1, ty), &|y| row(y) >> 63);
            }
            if ty > 0 {
                hand((tx, ty - 1), &|y| if y + 1 == SIDE { row(0) } else { 0 });
            }
            if ty + 1 < grid.rows {
                hand((tx, ty + 1), &|y| if y == 0 { row(SIDE - 1) } else { 0 });
            }
        }
    }
    (got, false)
}

/// The places within a distance of a pixel: how far across they go at each step up or down.
struct Near {
    across: Vec<usize>,
}

impl Near {
    /// No further than `limit` pixels: straight-line (`round`) or the larger of across and down;
    /// never past `most`.
    fn new(limit: f32, round: bool, most: usize) -> Near {
        let far = |dx: usize, dy: usize| {
            if round { ((dx * dx + dy * dy) as f32).sqrt() } else { dx.max(dy) as f32 }
        };
        let mut across = Vec::new();
        let mut dx = (limit.clamp(0.0, most as f32).ceil() as usize).min(most);
        for dy in 0..=most {
            if far(0, dy) > limit {
                break;
            }
            while dx > 0 && far(dx, dy) > limit {
                dx -= 1;
            }
            across.push(dx);
        }
        Near { across }
    }

    /// How many tiles away it reaches.
    fn tiles(&self) -> usize {
        self.across.len().saturating_sub(1).div_ceil(SIDE)
    }

    /// The pixels of tile `at` this near any pixel `of` gives by the tile.
    fn to(&self, grid: Grid, at: At, of: impl Fn(At) -> Bits) -> Bits {
        let mut out = NONE;
        let (k, reach) = (self.tiles(), self.across.len().saturating_sub(1));
        let words = 2 * k + 1;
        for ny in 0..words {
            let Some(ty) = (at.1 + ny).checked_sub(k).filter(|y| *y < grid.rows) else { continue };
            let cells: Vec<Bits> = (0..words)
                .map(|nx| (at.0 + nx).checked_sub(k).filter(|x| *x < grid.cols).map_or(NONE, |tx| of((tx, ty))))
                .collect();
            if cells.iter().all(|c| *c == NONE) {
                continue;
            }
            for y in 0..SIDE {
                // this row's place in the tile's own rows
                let sy = (ny * SIDE + y) as isize - (k * SIDE) as isize;
                if sy < -(reach as isize) || sy >= (SIDE + reach) as isize {
                    continue;
                }
                let mut row: Vec<u64> = cells.iter().map(|c| c.get(y).copied().unwrap_or(0)).collect();
                if row.iter().all(|v| *v == 0) {
                    continue;
                }
                let mut wide = 0;
                for (dy, dx) in self.across.iter().enumerate().rev() {
                    while wide < *dx {
                        // each pixel is a run of 2 wide + 1 already: moved by no more, no hole is left
                        let s = (*dx - wide).min(2 * wide + 1).min(SIDE - 1);
                        widen(&mut row, s);
                        wide += s;
                    }
                    let mid = row.get(k).copied().unwrap_or(0);
                    for y in [sy - dy as isize, sy + dy as isize] {
                        if let Some(o) = usize::try_from(y).ok().and_then(|y| out.get_mut(y)) {
                            *o |= mid;
                        }
                    }
                }
            }
        }
        out
    }
}

/// A row's pixels joined by themselves moved `s` (1..=63) both ways.
fn widen(row: &mut [u64], s: usize) {
    let mut left = 0;
    for i in 0..row.len() {
        let right = row.get(i + 1).copied().unwrap_or(0);
        if let Some(v) = row.get_mut(i) {
            let own = *v;
            *v = own | own << s | own >> s | left >> (SIDE - s) | right << (SIDE - s);
            left = own;
        }
    }
}

/// A straight pixel, its opacity last.
fn straight(p: [u8; 4]) -> [i32; 4] {
    let a = i32::from(p[3]);
    let c = |v: u8| if a == 0 { 0 } else { ((i32::from(v) * 255 + a / 2) / a).min(255) };
    [c(p[0]), c(p[1]), c(p[2]), a]
}

/// Whether pixel `p` is of about the colour `seed` (a straight pixel): no channel further from it than
/// `limit`, or both about clear.
fn alike(p: [u8; 4], seed: [i32; 4], limit: i32) -> bool {
    let p = straight(p);
    (seed[3] <= limit && p[3] <= limit) || p.iter().zip(seed).all(|(a, b)| (a - b).abs() <= limit)
}

/// The pixels of tile `at` of a picture on `grid` (none: clear) that are [`alike`] `seed`.
fn all_alike(grid: Grid, at: At, tile: Option<&Tile>, seed: [i32; 4], limit: i32) -> Bits {
    let is = |p: [u8; 4]| alike(p, seed, limit);
    let mut out = grid.canvas(at);
    match tile {
        Some(tile) => {
            let (mut last, mut last_is) = ([0; 4], is([0; 4]));
            for (row, px) in out.iter_mut().zip(tile.px.read().as_chunks::<4>().0.chunks(SIDE)) {
                let mut bits = 0u64;
                for (x, p) in px.iter().enumerate() {
                    if *p != last {
                        (last, last_is) = (*p, is(*p));
                    }
                    bits |= u64::from(last_is) << x;
                }
                *row &= bits;
            }
        }
        None if !is([0; 4]) => out = NONE,
        None => {}
    }
    out
}

/// Whether the pixel `to`, beside an area's pixel `from`, joins it as the area grows onto its lines'
/// darkest pixels: at least as opaque and at least as dark; one just like it unless the pixel `past` it
/// (none: off the canvas) is lighter or clearer.
fn darker_on(from: [u8; 4], to: [u8; 4], past: Option<[u8; 4]>) -> bool {
    if to[3] < from[3] || brightness(to) > brightness(from) + 1e-6 {
        return false;
    }
    to != from || past.is_none_or(|q| q[3] >= to[3] && brightness(q) <= brightness(to) + 1e-6)
}

/// What was looked at so far.
struct Look<'a, S> {
    source: &'a S,
    grid: Grid,
    seed: [i32; 4],
    limit: i32,
    /// How near a wall counts as wall, to close the gaps.
    thick: Option<Near>,
    tiles: HashMap<At, Option<Arc<Tile>>>,
    /// The pixels of about the colour pressed, and those of them far enough from the walls.
    similar: HashMap<At, Box<Bits>>,
    open: HashMap<At, Box<Bits>>,
}

impl<S: Source> Look<'_, S> {
    fn want(&mut self, at: &[At]) {
        let new: Vec<At> = at.iter().filter(|t| !self.tiles.contains_key(t)).copied().collect();
        let asked: Vec<(u32, u32)> = new.iter().map(|(x, y)| (*x as u32, *y as u32)).collect();
        self.tiles.extend(new.iter().copied().zip(self.source.tiles(&asked)));
    }

    fn px(&mut self, x: usize, y: usize) -> [u8; 4] {
        let at = (x / SIDE, y / SIDE);
        if !self.tiles.contains_key(&at) {
            self.want(&[at]);
        }
        let i = (y % SIDE) * SIDE + x % SIDE;
        let tile = self.tiles.get(&at).and_then(Option::as_ref);
        tile.and_then(|t| t.px.as_chunks::<4>().0.get(i)).copied().unwrap_or([0; 4])
    }

    fn want_similar(&mut self, at: &[At]) {
        let new: Vec<At> = at.iter().filter(|t| !self.similar.contains_key(t)).copied().collect();
        self.want(&new);
        let found = crate::par::map(&new, |at| {
            let tile = self.tiles.get(at).and_then(Option::as_deref);
            Box::new(all_alike(self.grid, *at, tile, self.seed, self.limit))
        });
        self.similar.extend(new.into_iter().zip(found));
    }

    fn similar(&self, at: At) -> Bits {
        self.similar.get(&at).map_or(NONE, |b| **b)
    }

    fn want_open(&mut self, at: &[At]) {
        let new: Vec<At> = at.iter().filter(|t| !self.open.contains_key(t)).copied().collect();
        let k = self.thick.as_ref().map_or(0, Near::tiles);
        self.want_similar(&self.grid.round(new.iter().copied(), k));
        let found = crate::par::map(&new, |at| {
            let own = self.similar(*at);
            Box::new(match &self.thick {
                Some(n) if own != NONE => {
                    less(&own, &n.to(self.grid, *at, |q| less(&self.grid.canvas(q), &self.similar(q))))
                }
                _ => own,
            })
        });
        self.open.extend(new.into_iter().zip(found));
    }

    fn open(&self, at: At) -> Bits {
        self.open.get(&at).map_or(NONE, |b| **b)
    }

    /// The pixels joined to `seed` with the gaps closed, back out to the lines again.
    fn area(&mut self, seed: (usize, usize), reach: Option<f32>, narrow: bool) -> Pixels {
        let grid = self.grid;
        let home = (seed.0 / SIDE, seed.1 / SIDE);
        self.want_open(&[home]);
        let starts_open = self.open(home).get(seed.1 % SIDE).is_some_and(|r| r >> (seed.0 % SIDE) & 1 == 1);
        let all = |_: At, _: &Bits| false;
        let similar = |look: &mut Self, at: &[At]| {
            look.want_similar(at);
            at.iter().map(|t| look.similar(*t)).collect::<Vec<_>>()
        };
        let Some(reach) = reach.filter(|_| starts_open) else {
            return joined(grid, seed, |at| similar(self, at), all).0;
        };
        let core = joined(
            grid,
            seed,
            |at| {
                self.want_open(at);
                at.iter().map(|t| self.open(*t)).collect()
            },
            all,
        )
        .0;
        let back = Near::new(reach + 0.5, true, grid.w.max(grid.h));
        let mut area = joined(
            grid,
            seed,
            |at| {
                self.want_similar(at);
                crate::par::map(at, |t| {
                    let own = self.similar(*t);
                    if own == core.at(*t) { own } else { and(&own, &back.to(grid, *t, |q| core.at(q))) }
                })
            },
            all,
        )
        .0;
        if narrow {
            self.add_slivers(&mut area);
        }
        area
    }

    /// Adds the slivers closing the gaps left out: of what else is of the colour, each part joined
    /// to the area that has no pixel far enough from the walls (a dead end, a sharp corner; not the
    /// far side of a closed gap, which is left as soon as such a pixel is met).
    fn add_slivers(&mut self, area: &mut Pixels) {
        let grid = self.grid;
        let edge = grid.round(area.0.keys().copied(), 1);
        self.want_similar(&edge);
        let (mut wide, mut narrow) = (Pixels::default(), Pixels::default());
        for at in edge {
            let starts = less(&and(&area.beside(at), &self.similar(at)), &area.at(at));
            for (x, y) in each(starts) {
                let seed = (at.0 * SIDE + x, at.1 * SIDE + y);
                if wide.has(seed.0, seed.1) || narrow.has(seed.0, seed.1) {
                    continue;
                }
                // (what it meets of a part already told wide makes it wide as well)
                let look = std::cell::RefCell::new(&mut *self);
                let (part, met) = joined(
                    grid,
                    seed,
                    |at| {
                        let mut look = look.borrow_mut();
                        look.want_open(at);
                        at.iter().map(|t| less(&look.similar(*t), &area.at(*t))).collect()
                    },
                    |t, on| and(on, &look.borrow().open(t)) != NONE || and(on, &wide.at(t)) != NONE,
                );
                let to = if met { &mut wide } else { &mut narrow };
                part.0.iter().for_each(|(t, bits)| to.add(*t, bits));
            }
        }
        narrow.0.iter().for_each(|(t, bits)| area.add(*t, bits));
    }

    /// `area` grown (or shrunk) by `by` pixels.
    fn scaled(&mut self, area: Pixels, by: f32, mode: ScaleMode) -> Pixels {
        let grid = self.grid;
        let most = grid.w.max(grid.h);
        let mut out = Pixels::default();
        if by < 0.0 {
            let near = Near::new(-by, mode != ScaleMode::Rectangle, most);
            let at: Vec<At> = area.0.keys().copied().collect();
            let kept = crate::par::map(&at, |t| {
                less(&area.at(*t), &near.to(grid, *t, |q| less(&grid.canvas(q), &area.at(q))))
            });
            at.iter().zip(kept).for_each(|(t, bits)| out.add(*t, &bits));
            return out;
        }
        if mode != ScaleMode::Darkest {
            let near = Near::new(by + 1e-3, mode == ScaleMode::Round, most);
            let at = grid.round(area.0.keys().copied(), near.tiles());
            let grown = crate::par::map(&at, |t| {
                let canvas = grid.canvas(*t);
                if area.at(*t) == canvas { canvas } else { and(&canvas, &near.to(grid, *t, |q| area.at(q))) }
            });
            at.iter().zip(grown).for_each(|(t, bits)| out.add(*t, &bits));
            return out;
        }
        // onto the lines' darkest pixels, from the area's edge
        let mut out = area;
        let mut front = Vec::new();
        for at in out.0.keys() {
            let own = out.at(*at);
            // (the pixels with one beside them that isn't in the area)
            let outside = Pixels(
                grid.round([*at], 1).into_iter().map(|q| (q, Box::new(less(&grid.canvas(q), &out.at(q))))).collect(),
            );
            front.extend(each(and(&own, &outside.beside(*at))).map(|(x, y)| (at.0 * SIDE + x, at.1 * SIDE + y)));
        }
        for _ in 0..by.round().max(1.0) as usize {
            let mut next = Vec::new();
            for &(x, y) in &front {
                let from = self.px(x, y);
                let mut look = |to: (usize, usize), past: Option<(usize, usize)>| {
                    if !out.has(to.0, to.1) && self.joins(from, to, past) {
                        out.set(to.0, to.1);
                        next.push(to);
                    }
                };
                if x > 0 {
                    look((x - 1, y), (x > 1).then(|| (x - 2, y)));
                }
                if x + 1 < grid.w {
                    look((x + 1, y), (x + 2 < grid.w).then_some((x + 2, y)));
                }
                if y > 0 {
                    look((x, y - 1), (y > 1).then(|| (x, y - 2)));
                }
                if y + 1 < grid.h {
                    look((x, y + 1), (y + 2 < grid.h).then_some((x, y + 2)));
                }
            }
            if next.is_empty() {
                break;
            }
            front = next;
        }
        out
    }

    /// Whether the pixel at `to`, beside the area's pixel `from`, joins it (see [`darker_on`]).
    fn joins(&mut self, from: [u8; 4], to: (usize, usize), past: Option<(usize, usize)>) -> bool {
        let to = self.px(to.0, to.1);
        let past = past.map(|q| self.px(q.0, q.1));
        darker_on(from, to, past)
    }
}

/// [`crate::flood::region`].
pub fn region(source: &impl Source, x: u32, y: u32, s: &FillSettings) -> Option<Cover> {
    let (w, h) = source.size();
    if x >= w || y >= h {
        return None;
    }
    let grid = Grid { w: w as usize, h: h as usize, cols: w.div_ceil(TILE) as usize, rows: h.div_ceil(TILE) as usize };
    let most = grid.w.max(grid.h);
    let reach = s.close_gap.filter(|g| g.is_finite() && *g > 0.0).map(|g| g.clamp(MIN_GAP, MAX_GAP) / 2.0);
    let mut look = Look {
        source,
        grid,
        seed: [0; 4],
        limit: i32::from(tolerance_margin(s.tolerance)),
        thick: reach.map(|r| Near::new(r, true, most)),
        tiles: HashMap::new(),
        similar: HashMap::new(),
        open: HashMap::new(),
    };
    let seed = (x as usize, y as usize);
    look.seed = straight(look.px(seed.0, seed.1));
    if let Some(c) = s.skip
        && look.seed[3] > 0
        && look.seed.iter().zip(c).all(|(a, b)| *a == i32::from(b))
    {
        return None;
    }
    let mut area = if s.connected {
        look.area(seed, reach, s.narrow)
    } else {
        let at = grid.round([(0, 0)], grid.cols.max(grid.rows));
        look.want_similar(&at);
        let mut all = Pixels::default();
        at.iter().for_each(|t| all.add(*t, &look.similar(*t)));
        all
    };
    if let Some((by, mode)) = s.scaling.filter(|(by, _)| by.is_finite() && *by != 0.0) {
        area = look.scaled(area, by, mode);
    }
    Some(cover_of(grid, &area, s.smooth))
}

/// `area` as a cover, its edge smoothed when asked: a soft rim just outside it, half at most, by how
/// much of it is round each pixel.
fn cover_of(grid: Grid, area: &Pixels, smooth: bool) -> Cover {
    let whole: Arc<[u8]> = vec![255u8; SIDE * SIDE].into();
    let near = Near::new(1.0, false, 1);
    let mut tiles = BTreeMap::new();
    for at in grid.round(area.0.keys().copied(), usize::from(smooth)) {
        let own = area.at(at);
        let rim = if smooth { less(&and(&grid.canvas(at), &near.to(grid, at, |q| area.at(q))), &own) } else { NONE };
        if own == NONE && rim == NONE {
            continue;
        }
        let key = (at.1 as u32, at.0 as u32);
        if own.iter().all(|r| *r == u64::MAX) {
            tiles.insert(key, whole.clone());
            continue;
        }
        let mut px = vec![0u8; SIDE * SIDE];
        for (x, y) in each(own) {
            if let Some(v) = px.get_mut(y * SIDE + x) {
                *v = 255;
            }
        }
        for (x, y) in each(rim) {
            let (cx, cy) = (at.0 * SIDE + x, at.1 * SIDE + y);
            let mut n = 0u32;
            for ny in cy.saturating_sub(1)..=cy + 1 {
                for nx in cx.saturating_sub(1)..=cx + 1 {
                    n += u32::from(area.has(nx, ny));
                }
            }
            if let Some(v) = px.get_mut(y * SIDE + x) {
                *v = ((n * 255 + 8) / 16).min(128) as u8;
            }
        }
        tiles.insert(key, px.into());
    }
    Cover { width: grid.w as u32, height: grid.h as u32, tiles }
}
