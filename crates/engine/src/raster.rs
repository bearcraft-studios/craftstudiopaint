//! A pixel layer's picture: premultiplied RGBA bytes in square tiles, only the painted ones kept.
//!
//! Tiles are shared between copies (an undo step, a duplicated drawing) and copied on the first
//! change. Each change stamps the tile with a new version, unique across the process, so the
//! renderer can tell which tiles to send to the GPU again without keeping them itself.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::geom::IRect;

mod px;
mod rest;

pub use px::{Flats, Px, Reading, lost_tiles, most_open, open_bytes, set_most_open};
pub use rest::{Grid, Rest};

/// A tile's side in pixels.
pub const TILE: u32 = 64;
/// Bytes in a tile.
pub const TILE_BYTES: usize = (TILE * TILE * 4) as usize;
/// Bytes in a row of a tile.
const ROW_BYTES: usize = TILE as usize * 4;
/// How far off its edges a picture keeps what was moved there, pixels.
pub const OFF_REACH: i32 = 32_768;

/// What lies off a picture's edges, in tiles by column and row (below 0 to its left and over it). A
/// tile the edge runs through holds only what is past the edge.
type Off = BTreeMap<(i32, i32), Arc<Tile>>;

static NEXT_VERSION: AtomicU64 = AtomicU64::new(1);

#[cfg(test)]
thread_local! {
    /// How many pixels were read or set one at a time on this thread (the tests').
    pub(crate) static SINGLY: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A new version stamp, never 0 (0 stands for "no tile").
pub fn next_version() -> u64 {
    NEXT_VERSION.fetch_add(1, Ordering::Relaxed)
}

/// One tile: `TILE` × `TILE` premultiplied RGBA pixels, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    /// (open or packed: see [`Px`])
    pub px: Px,
    /// Stamped on every change (see [`next_version`]).
    pub version: u64,
}

impl Tile {
    pub fn transparent() -> Tile {
        Tile { px: Px::flat([0; 4]), version: next_version() }
    }

    /// Its pixels' bytes, row by row.
    pub(crate) fn pixels(&self) -> &[[u8; 4]] {
        self.px.as_chunks().0
    }

    pub(crate) fn pixels_mut(&mut self) -> &mut [[u8; 4]] {
        self.px.as_chunks_mut().0
    }

    /// Whether every pixel is fully transparent.
    pub fn is_clear(&self) -> bool {
        match self.px.colour() {
            Some(c) => c[3] == 0,
            None => self.px.read().as_chunks::<4>().0.iter().all(|p| p[3] == 0),
        }
    }
}

/// A picture of `width` × `height` pixels in tiles, and what was moved off its edges (kept, never
/// shown, so that it can be moved back).
#[derive(Clone, Debug)]
pub struct Raster {
    width: u32,
    height: u32,
    cols: u32,
    rows: u32,
    tiles: Arc<Vec<Option<Arc<Tile>>>>,
    /// Stamped whenever any tile on the picture may have changed (see [`next_version`]); what lies off its edges
    /// is never shown and leaves it alone.
    stamp: u64,
    off: Option<Arc<Off>>,
    /// Which tiles changed lately.
    changes: Arc<Changes>,
}

/// The changes a small picture remembers at least, once it had as many; twice as many at most (16 KB). A
/// bigger one remembers as many as it has tiles, so that a stroke of a brush wider than the window, which
/// changes thousands of them in one frame, never has the whole canvas looked through again.
const CHANGES_KEPT: usize = 512;

/// A picture's latest changes: from the stamp it had before them, each one's stamp after it (they
/// only grow) and its tile. A copy goes on from what it was copied with, so a stamp found here is one
/// this very picture had.
#[derive(Clone, Debug)]
struct Changes {
    from: u64,
    list: Vec<(u64, u32)>,
}

impl Changes {
    fn none_since(stamp: u64) -> Arc<Changes> {
        Arc::new(Changes { from: stamp, list: Vec::new() })
    }
}

impl PartialEq for Raster {
    fn eq(&self, other: &Raster) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.tiles.iter().zip(other.tiles.iter()).all(|(a, b)| match (a, b) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a.px == b.px,
                (Some(t), None) | (None, Some(t)) => t.is_clear(),
            })
            && same_off(self.off.as_deref(), other.off.as_deref())
    }
}

fn same_off(a: Option<&Off>, b: Option<&Off>) -> bool {
    let covers = |a: Option<&Off>, b: Option<&Off>| {
        a.into_iter().flatten().all(|(at, t)| match b.and_then(|b| b.get(at)) {
            Some(o) => Arc::ptr_eq(t, o) || t.px == o.px,
            None => t.is_clear(),
        })
    };
    covers(a, b) && covers(b, a)
}

impl Raster {
    /// A clear picture (at least one pixel each way).
    pub fn new(width: u32, height: u32) -> Raster {
        let (width, height) = (width.max(1), height.max(1));
        let (cols, rows) = (width.div_ceil(TILE), height.div_ceil(TILE));
        let stamp = next_version();
        Raster {
            width,
            height,
            cols,
            rows,
            tiles: Arc::new(vec![None; (cols * rows) as usize]),
            stamp,
            changes: Changes::none_since(stamp),
            off: None,
        }
    }

    /// Tile `i` changed: the picture has `stamp` from now on.
    fn changed(&mut self, i: usize, stamp: u64) {
        self.stamp = stamp;
        let kept = CHANGES_KEPT.max(self.tiles.len());
        let changes = Arc::make_mut(&mut self.changes);
        if changes.list.len() >= 2 * kept {
            changes.from = changes.list.get(kept - 1).map_or(changes.from, |c| c.0);
            changes.list.drain(..kept);
        }
        changes.list.push((stamp, i as u32));
    }

    /// The tiles that may have changed since this picture had `stamp` (some more than once); none
    /// when it can't tell: it never had it, or too long ago.
    pub fn changed_since(&self, stamp: u64) -> Option<impl Iterator<Item = (u32, u32)> + '_> {
        let Changes { from, list } = &*self.changes;
        let first = if stamp == *from { 0 } else { list.binary_search_by_key(&stamp, |c| c.0).ok()? + 1 };
        let cols = self.cols;
        list.get(first..).map(|l| l.iter().map(move |&(_, i)| (i % cols, i / cols)))
    }

    /// A number that changes whenever any of its shown tiles may have: two alike, nothing did.
    pub fn stamp(&self) -> u64 {
        self.stamp
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Tiles across and down.
    pub fn grid(&self) -> (u32, u32) {
        (self.cols, self.rows)
    }

    fn slot(&self, tx: u32, ty: u32) -> Option<usize> {
        (tx < self.cols && ty < self.rows).then_some((ty * self.cols + tx) as usize)
    }

    /// The tile at column `tx`, row `ty`, if it was ever painted.
    pub fn tile(&self, tx: u32, ty: u32) -> Option<&Arc<Tile>> {
        self.slot(tx, ty).and_then(|i| self.tiles.get(i)).and_then(Option::as_ref)
    }

    /// The tile's version, 0 for none.
    pub fn tile_version(&self, tx: u32, ty: u32) -> u64 {
        self.tile(tx, ty).map_or(0, |t| t.version)
    }

    /// The tile at `tx`, `ty` to change: made clear if there was none, copied if shared, and
    /// stamped with a new version. None outside the picture.
    pub fn tile_mut(&mut self, tx: u32, ty: u32) -> Option<&mut Tile> {
        let i = self.slot(tx, ty)?;
        let slot = Arc::make_mut(&mut self.tiles).get_mut(i)?;
        let tile = Arc::make_mut(slot.get_or_insert_with(|| Arc::new(Tile::transparent())));
        let version = next_version();
        tile.version = version;
        self.changed(i, version);
        // (looked up again: the change was noted in between; nobody else has it by now)
        Arc::make_mut(&mut self.tiles).get_mut(i)?.as_mut().map(Arc::make_mut)
    }

    /// Puts `tile` (or none) at `tx`, `ty`, as another picture of the same size had it.
    pub fn set_tile(&mut self, tx: u32, ty: u32, tile: Option<Arc<Tile>>) {
        let Some(i) = self.slot(tx, ty) else { return };
        // the very tile it has: nothing changed
        match (self.tiles.get(i), &tile) {
            (Some(None), None) => return,
            (Some(Some(had)), Some(new)) if Arc::ptr_eq(had, new) => return,
            _ => {}
        }
        if let Some(slot) = Arc::make_mut(&mut self.tiles).get_mut(i) {
            *slot = tile;
            self.changed(i, next_version());
        }
    }

    /// Tile `i` (row by row) taken out, to be worked on beside others: [`Raster::hand_back`] puts it back,
    /// which must follow whatever became of the work.
    pub(crate) fn lend(&mut self, i: usize) -> Option<Arc<Tile>> {
        Arc::make_mut(&mut self.tiles).get_mut(i).and_then(Option::take)
    }

    /// Puts back tile `i`, `changed` or as it was lent.
    pub(crate) fn hand_back(&mut self, i: usize, mut tile: Option<Arc<Tile>>, changed: bool) {
        let version = if changed { next_version() } else { 0 };
        // (a tile shared with another picture is that picture's, version and all)
        if let Some(own) = tile.as_mut().filter(|_| changed).and_then(Arc::get_mut) {
            own.version = version;
        }
        if let Some(slot) = Arc::make_mut(&mut self.tiles).get_mut(i) {
            *slot = tile;
            if changed {
                self.changed(i, version);
            }
        }
    }

    /// The bytes of the tiles this picture holds (as [`Raster::bytes_not_in`] counts them).
    pub fn held_bytes(&self) -> u64 {
        self.bytes_not_in(&Raster::new(self.width, self.height))
    }

    /// The bytes the tiles take that this picture holds and `other` doesn't share at the same places, open
    /// or packed as they are now (one tile standing at many, as in an even fill, counts once a run of them).
    pub fn bytes_not_in(&self, other: &Raster) -> u64 {
        // what lies off the edges, kept to come back
        let off = self.off_tiles().filter(|(at, t)| {
            let there = other.off.as_deref().and_then(|o| o.get(at));
            !there.is_some_and(|o| Arc::ptr_eq(o, t))
        });
        let off = off.map(|(_, t)| t.px.held()).sum::<u64>();
        if Arc::ptr_eq(&self.tiles, &other.tiles) {
            return off;
        }
        let same_grid = (self.cols, self.rows) == (other.cols, other.rows);
        let mut last: Option<&Arc<Tile>> = None;
        let own = self.tiles.iter().enumerate().filter_map(|(i, t)| {
            let t = t.as_ref()?;
            if last.replace(t).is_some_and(|l| Arc::ptr_eq(l, t)) {
                return None;
            }
            let there = other.tiles.get(i).filter(|_| same_grid).and_then(Option::as_ref);
            (!there.is_some_and(|o| Arc::ptr_eq(o, t))).then(|| t.px.held())
        });
        off + own.sum::<u64>()
    }

    /// The pixel at `x`, `y` (premultiplied), clear outside the picture.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        #[cfg(test)]
        SINGLY.with(|n| n.set(n.get() + 1));
        let Some(tile) = self.tile(x / TILE, y / TILE) else { return [0; 4] };
        if let Some(c) = tile.px.colour() {
            return c;
        }
        let at = (((y % TILE) * TILE + x % TILE) * 4) as usize;
        match tile.px.get(at..at + 4) {
            Some(&[r, g, b, a]) => [r, g, b, a],
            _ => [0; 4],
        }
    }

    /// Sets the pixel at `x`, `y` (premultiplied); nothing outside the picture.
    pub fn set_pixel(&mut self, x: u32, y: u32, px: [u8; 4]) {
        #[cfg(test)]
        SINGLY.with(|n| n.set(n.get() + 1));
        if x >= self.width || y >= self.height {
            return;
        }
        let Some(tile) = self.tile_mut(x / TILE, y / TILE) else { return };
        let at = (((y % TILE) * TILE + x % TILE) * 4) as usize;
        if let Some(p) = tile.px.get_mut(at..at + 4) {
            p.copy_from_slice(&px);
        }
    }

    /// The pixel at `x`, `y` wherever it lies, on the picture or off its edges (premultiplied).
    pub fn pixel_at(&self, x: i32, y: i32) -> [u8; 4] {
        if self.holds(x, y) {
            return self.pixel(x as u32, y as u32);
        }
        let side = TILE as i32;
        let Some(tile) = self.off.as_ref().and_then(|o| o.get(&(x.div_euclid(side), y.div_euclid(side)))) else {
            return [0; 4];
        };
        let at = ((y.rem_euclid(side) * side + x.rem_euclid(side)) * 4) as usize;
        match tile.px.get(at..at + 4) {
            Some(&[r, g, b, a]) => [r, g, b, a],
            _ => [0; 4],
        }
    }

    /// The tile at column `tx`, row `ty` wherever it lies, on the picture or off its edges, each of its
    /// pixels as [`Raster::pixel_at`] has it.
    pub fn tile_at(&self, tx: i32, ty: i32) -> Option<Arc<Tile>> {
        let side = TILE as i32;
        let (x0, y0) = (tx.checked_mul(side)?, ty.checked_mul(side)?);
        let on = if tx >= 0 && ty >= 0 { self.tile(tx as u32, ty as u32) } else { None };
        let off = self.off.as_ref().and_then(|o| o.get(&(tx, ty)));
        let last = self.holds(x0 + side - 1, y0 + side - 1);
        if on.is_none() || (last && x0 >= 0 && y0 >= 0) {
            // (a tile the edge runs through holds off the edge only what is past it)
            return on.or(off).cloned();
        }
        let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
        for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *p = self.pixel_at(x0 + i as i32 % side, y0 + i as i32 / side);
        }
        Some(Arc::new(Tile { px: px.into(), version: next_version() }))
    }

    /// A picture whose tiles `make` gives (by column and row; none: nothing there), several worked
    /// out at once.
    pub fn by_tile(width: u32, height: u32, make: impl Fn(u32, u32) -> Option<Box<[u8]>> + Sync) -> Raster {
        let mut out = Raster::new(width, height);
        let at: Vec<(u32, u32)> = out.tiles_in(out.bounds()).collect();
        for ((tx, ty), px) in at.iter().zip(crate::par::map(&at, |(tx, ty)| make(*tx, *ty).map(Px::from))) {
            if let Some(px) = px {
                out.set_tile(*tx, *ty, Some(Arc::new(Tile { px, version: next_version() })));
            }
        }
        out
    }

    /// Puts the tiles `make` gives in place of those `rect` touches, packed as they are made, several at
    /// once: it is told the column, the row and the tile there now, and gives none where that one stays. One
    /// tile stands for all of a flat colour, none where nothing is.
    pub fn lay_packed(&mut self, rect: IRect, make: impl Fn(u32, u32, Option<&Tile>) -> Option<Box<[u8]>> + Sync) {
        let at: Vec<(u32, u32)> = self.tiles_in(rect).collect();
        let made = crate::par::map(&at, |&(tx, ty)| make(tx, ty, self.tile(tx, ty).map(|t| &**t)).map(Px::packed));
        let mut flats = Flats::default();
        for ((tx, ty), px) in at.into_iter().zip(made) {
            if let Some(px) = px {
                self.set_tile(tx, ty, flats.tile(px));
            }
        }
    }

    /// Sets the pixel at `x`, `y` wherever it lies; nothing past [`OFF_REACH`].
    pub fn set_pixel_at(&mut self, x: i32, y: i32, px: [u8; 4]) {
        if self.holds(x, y) {
            self.set_pixel(x as u32, y as u32, px);
            return;
        }
        if !self.reaches(i64::from(x), i64::from(y)) {
            return;
        }
        let side = TILE as i32;
        let off = Arc::make_mut(self.off.get_or_insert_with(Arc::default));
        let slot = off.entry((x.div_euclid(side), y.div_euclid(side)));
        let tile = Arc::make_mut(slot.or_insert_with(|| Arc::new(Tile::transparent())));
        tile.version = next_version();
        let at = ((y.rem_euclid(side) * side + x.rem_euclid(side)) * 4) as usize;
        if let Some(p) = tile.px.get_mut(at..at + 4) {
            p.copy_from_slice(&px);
        }
    }

    fn holds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height
    }

    /// Whether what is moved to `x`, `y` is still kept.
    fn reaches(&self, x: i64, y: i64) -> bool {
        let far = i64::from(OFF_REACH);
        x >= -far && y >= -far && x < i64::from(self.width) + far && y < i64::from(self.height) + far
    }

    /// The tiles lying off the edges, by column and row.
    pub fn off_tiles(&self) -> impl Iterator<Item = ((i32, i32), &Arc<Tile>)> {
        self.off.iter().flat_map(|o| o.iter().map(|(at, t)| (*at, t)))
    }

    /// Puts `tile` off the edges at column `tx`, row `ty`, as another picture of the same size had it.
    pub fn set_off_tile(&mut self, tx: i32, ty: i32, tile: Tile) {
        let side = i64::from(TILE);
        if self.reaches(i64::from(tx) * side, i64::from(ty) * side) {
            Arc::make_mut(self.off.get_or_insert_with(Arc::default)).insert((tx, ty), Arc::new(tile));
        }
    }

    /// This picture in place of `had`, the same one before it was made anew: the tiles that are as they were
    /// are `had`'s own, so that only the others count as changed.
    pub fn in_place_of(self, had: &Raster) -> Raster {
        if (self.width, self.height) != (had.width, had.height) {
            return self;
        }
        let at: Vec<(u32, u32)> = self.tiles_in(self.bounds()).collect();
        let same = crate::par::map(&at, |&(tx, ty)| match (had.tile(tx, ty), self.tile(tx, ty)) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a.px == b.px,
            (Some(t), None) | (None, Some(t)) => t.is_clear(),
        });
        let mut out = had.clone();
        for ((tx, ty), _) in at.into_iter().zip(same).filter(|(_, same)| !same) {
            out.set_tile(tx, ty, self.tile(tx, ty).cloned());
        }
        out.off = self.off;
        out
    }

    /// Lets go of what lies off the edges.
    pub fn drop_off(&mut self) {
        self.off = None;
    }

    /// Takes what `other` (a picture of the same size) keeps off its edges, in place of its own: for
    /// a picture made anew from `other`'s shown part.
    pub fn keep_off_of(&mut self, other: &Raster) {
        if (self.width, self.height) == (other.width, other.height) {
            self.off.clone_from(&other.off);
        }
    }

    /// Whether nothing is painted.
    pub fn is_clear(&self) -> bool {
        self.tiles.iter().flatten().all(|t| t.is_clear())
    }

    /// Clears everything.
    pub fn clear(&mut self) {
        *self = Raster::new(self.width, self.height);
    }

    /// Makes every pixel that changed since `before` (a picture of the same size) whole, as a
    /// black-and-white layer keeps them: one that gained opacity turns fully opaque in its own
    /// colour, one that lost some turns clear (measured: a soft dab on such a layer draws a solid
    /// disc as wide as its faintest edge, every pixel black, white or clear). True when a pixel
    /// changed.
    pub fn make_changes_whole(&mut self, before: &Raster) -> bool {
        if (self.width, self.height) != (before.width, before.height) {
            return false;
        }
        let mut changed = false;
        for ty in 0..self.rows {
            for tx in 0..self.cols {
                let now = self.tile(tx, ty);
                let was = before.tile(tx, ty);
                let differs = match (now, was) {
                    (Some(a), Some(b)) => !Arc::ptr_eq(a, b) && a.px != b.px,
                    (Some(t), None) => !t.is_clear(),
                    _ => false,
                };
                if !differs {
                    continue;
                }
                let old = was.map(|t| t.px.clone());
                let Some(tile) = self.tile_mut(tx, ty) else { continue };
                for (i, p) in tile.px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let a0 = old.as_ref().and_then(|o| o.get(i * 4 + 3)).copied().unwrap_or(0);
                    let a = p[3];
                    if a > a0 && a < 255 {
                        // its colour kept, at full opacity
                        let k = 255.0 / f32::from(a);
                        for c in p.iter_mut().take(3) {
                            *c = (f32::from(*c) * k).round().min(255.0) as u8;
                        }
                        p[3] = 255;
                        changed = true;
                    } else if a < a0 && a > 0 {
                        *p = [0; 4];
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// Lets go of tiles that are fully transparent.
    pub fn drop_clear_tiles(&mut self) {
        let clear = |t: &Option<Arc<Tile>>| t.as_ref().is_some_and(|t| t.is_clear());
        let gone: Vec<usize> = self.tiles.iter().enumerate().filter(|(_, t)| clear(t)).map(|(i, _)| i).collect();
        for i in gone {
            if let Some(slot) = Arc::make_mut(&mut self.tiles).get_mut(i) {
                *slot = None;
                self.changed(i, next_version());
            }
        }
    }

    /// The whole picture.
    pub fn bounds(&self) -> IRect {
        IRect::from_size(self.width, self.height)
    }

    /// The tiles `rect` touches, as (column, row), clipped to the picture.
    pub fn tiles_in(&self, rect: IRect) -> impl Iterator<Item = (u32, u32)> + use<> {
        let r = rect.intersect(self.bounds());
        let (t0x, t0y) = ((r.x0.max(0) as u32) / TILE, (r.y0.max(0) as u32) / TILE);
        let (t1x, t1y) =
            if r.is_empty() { (t0x, t0y) } else { ((r.x1 as u32).div_ceil(TILE), (r.y1 as u32).div_ceil(TILE)) };
        (t0y..t1y).flat_map(move |ty| (t0x..t1x).map(move |tx| (tx, ty)))
    }

    /// The pixels inside `rect` (clipped to the picture), row by row, premultiplied.
    pub fn read_rect(&self, rect: IRect) -> Vec<u8> {
        let r = rect.intersect(self.bounds());
        let wide = r.width() as usize * 4;
        let mut out = vec![0u8; wide * r.height() as usize];
        let side = TILE as i32;
        for (tx, ty) in self.tiles_in(r) {
            let Some(tile) = self.tile(tx, ty).map(|t| t.px.read()) else { continue };
            let (left, top) = ((tx * TILE) as i32, (ty * TILE) as i32);
            let (x0, x1) = (r.x0.max(left), r.x1.min(left + side));
            for y in r.y0.max(top)..r.y1.min(top + side) {
                let from = (((y - top) * side + x0 - left) * 4) as usize;
                let to = (y - r.y0) as usize * wide + (x0 - r.x0) as usize * 4;
                let len = (x1 - x0) as usize * 4;
                if let (Some(a), Some(b)) = (out.get_mut(to..to + len), tile.get(from..from + len)) {
                    a.copy_from_slice(b);
                }
            }
        }
        out
    }

    /// The part inside `rect` as a picture of its own (`rect`'s size): what this one keeps off its
    /// edges shows where `rect` reaches it.
    pub fn cropped(&self, rect: IRect) -> Raster {
        self.moved_onto(rect.width().max(1), rect.height().max(1), -rect.x0, -rect.y0, false)
    }

    /// The same picture moved by whole pixels (`dx`, `dy`); what goes off it is kept there, and what
    /// was off it comes back.
    pub fn shifted(&self, dx: i32, dy: i32) -> Raster {
        self.placed(self.width, self.height, dx, dy)
    }

    /// The same for a picture only shown so: without what lies off its edges.
    pub fn shifted_shown(&self, dx: i32, dy: i32) -> Raster {
        self.moved_onto(self.width, self.height, dx, dy, false)
    }

    /// Everything of this picture on one of `width` × `height`, moved by whole pixels (`dx`, `dy`),
    /// nothing of it lost: what doesn't fit is kept off the edges.
    pub fn placed(&self, width: u32, height: u32, dx: i32, dy: i32) -> Raster {
        self.moved_onto(width, height, dx, dy, true)
    }

    /// [`Raster::placed`]; unless `keep`, without what doesn't fit.
    fn moved_onto(&self, width: u32, height: u32, dx: i32, dy: i32, keep: bool) -> Raster {
        let mut out = Raster::new(width, height);
        if (dx, dy) == (0, 0) && (out.width, out.height) == (self.width, self.height) {
            let mut same = self.clone();
            if !keep {
                same.drop_off();
            }
            return same;
        }
        let mut made = Moved { off: HashMap::new(), w: i64::from(out.width), h: i64::from(out.height) };
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        let (dx, dy) = (i64::from(dx), i64::from(dy));
        let side = i64::from(TILE);
        // what comes onto it a tile at a time, several at once; what lies off its edges then by rows
        out = self.moved_tiles(out.width, out.height, dx, dy);
        let stays = |x0: i64, y0: i64, right: i64, foot: i64| {
            let (x, y, right, foot) = (x0 + dx, y0 + dy, right + dx, foot + dy);
            !keep || (x >= 0 && y >= 0 && right <= i64::from(out.width) && foot <= i64::from(out.height))
        };
        for ty in 0..self.rows {
            for tx in 0..self.cols {
                let (x0, y0) = (i64::from(tx) * side, i64::from(ty) * side);
                if stays(x0, y0, (x0 + side).min(w), (y0 + side).min(h)) {
                    continue;
                }
                let Some(tile) = self.tile(tx, ty).map(|t| t.px.read()) else { continue };
                for (y, row) in (y0..h).zip(tile.as_chunks::<ROW_BYTES>().0) {
                    let inside = ((w - x0).min(side) * 4) as usize;
                    made.lay(x0 + dx, y + dy, row.get(..inside).unwrap_or(row));
                }
            }
        }
        for ((tx, ty), tile) in self.off_tiles() {
            let (x0, y0) = (i64::from(tx) * side, i64::from(ty) * side);
            if stays(x0, y0, x0 + side, y0 + side) {
                continue;
            }
            for (y, row) in (y0..).zip(tile.px.read().as_chunks::<ROW_BYTES>().0) {
                // (only what is past the edge: the rest of such a tile is the picture's)
                let from = if (0..h).contains(&y) && x0 >= 0 { (w - x0).clamp(0, side) } else { 0 };
                made.lay(x0 + from + dx, y + dy, row.get((from * 4) as usize..).unwrap_or(&[]));
            }
        }
        for ((tx, ty), px) in made.off {
            out.set_off_tile(tx, ty, Tile { px: px.into(), version: next_version() });
        }
        out
    }

    /// What of the picture, on it and off its edges, comes onto one of `width` × `height` when it is moved by
    /// whole pixels (`dx`, `dy`).
    fn moved_tiles(&self, width: u32, height: u32, dx: i64, dy: i64) -> Raster {
        let side = i64::from(TILE);
        Raster::by_tile(width, height, |tx, ty| {
            let (left, top) = (i64::from(tx) * side, i64::from(ty) * side);
            // the part of this picture that lands on the tile
            let (x0, x1) = (left - dx, (left + side).min(width.into()) - dx);
            let (y0, y1) = (top - dy, (top + side).min(height.into()) - dy);
            let mut px: Option<Box<[u8]>> = None;
            for (fx, fy) in (y0.div_euclid(side)..=(y1 - 1).div_euclid(side))
                .flat_map(|fy| (x0.div_euclid(side)..=(x1 - 1).div_euclid(side)).map(move |fx| (fx, fy)))
            {
                let (Ok(cx), Ok(cy)) = (i32::try_from(fx), i32::try_from(fy)) else { continue };
                let Some(tile) = self.tile_at(cx, cy) else { continue };
                let tile = tile.px.read();
                let to = px.get_or_insert_with(|| vec![0; TILE_BYTES].into_boxed_slice());
                let (a, b) = (x0.max(fx * side), x1.min((fx + 1) * side));
                let bytes = ((b - a) * 4) as usize;
                for y in y0.max(fy * side)..y1.min((fy + 1) * side) {
                    let from = (((y.rem_euclid(side)) * side + a.rem_euclid(side)) * 4) as usize;
                    let at = (((y + dy - top) * side + a + dx - left) * 4) as usize;
                    if let (Some(to), Some(row)) = (to.get_mut(at..at + bytes), tile.get(from..from + bytes)) {
                        to.copy_from_slice(row);
                    }
                }
            }
            px.filter(|p| p.iter().any(|v| *v != 0))
        })
    }

    /// The smallest rectangle holding everything painted, on the picture and off its edges.
    pub fn whole_bounds(&self) -> IRect {
        let mut out = self.painted_bounds();
        let side = TILE as i32;
        for ((tx, ty), tile) in self.off_tiles() {
            for (i, p) in tile.px.read().as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = (tx * side + i as i32 % side, ty * side + i as i32 / side);
                if p[3] > 0 && !self.holds(x, y) {
                    out = out.union(IRect::new(x, y, x + 1, y + 1));
                }
            }
        }
        out
    }

    /// The smallest rectangle holding every painted pixel, empty when nothing is.
    pub fn painted_bounds(&self) -> IRect {
        let mut out = IRect::EMPTY;
        for ty in 0..self.rows {
            for tx in 0..self.cols {
                let Some(tile) = self.tile(tx, ty) else { continue };
                // (a tile inside what is found adds nothing to it)
                let (left, top, side) = ((tx * TILE) as i32, (ty * TILE) as i32, TILE as i32);
                let whole = IRect::new(left, top, left + side, top + side);
                if out.union(whole) == out {
                    continue;
                }
                for (i, p) in tile.px.read().as_chunks::<4>().0.iter().enumerate() {
                    if p[3] > 0 {
                        let (x, y) = (
                            (tx * TILE) as i32 + (i as u32 % TILE) as i32,
                            (ty * TILE) as i32 + (i as u32 / TILE) as i32,
                        );
                        out = out.union(IRect::new(x, y, x + 1, y + 1));
                    }
                }
            }
        }
        out.intersect(self.bounds())
    }
}

/// The tiles off the edges of a picture `w` × `h`, being laid row by row.
struct Moved {
    off: HashMap<(i32, i32), Vec<u8>>,
    w: i64,
    h: i64,
}

impl Moved {
    /// Lays those of `row`'s pixels from (`x`, `y`) on that lie off the edges; clear ones change nothing.
    fn lay(&mut self, mut x: i64, y: i64, mut row: &[u8]) {
        let side = i64::from(TILE);
        let ty = y.div_euclid(side);
        while !row.is_empty() {
            // as far as the tile goes, and no further than the picture's edge
            let tx = x.div_euclid(side);
            let mut end = (tx + 1) * side;
            if x < self.w {
                end = end.min(self.w);
            }
            let bytes = ((end - x) as usize * 4).min(row.len());
            let (part, rest) = row.split_at(bytes);
            let at = ((y.rem_euclid(side) * side + x.rem_euclid(side)) * 4) as usize;
            if part.iter().any(|v| *v != 0) {
                let on = x >= 0 && x < self.w && y >= 0 && y < self.h;
                if !on
                    && let (Ok(tx), Ok(ty)) = (i32::try_from(tx), i32::try_from(ty))
                    && let Some(to) =
                        self.off.entry((tx, ty)).or_insert_with(|| vec![0; TILE_BYTES]).get_mut(at..at + bytes)
                {
                    to.copy_from_slice(part);
                }
            }
            x = end;
            row = rest;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of `w` × `h` whose every pixel tells its place.
    fn told(w: u32, h: u32) -> Raster {
        let mut r = Raster::new(w, h);
        for y in 0..h {
            for x in 0..w {
                r.set_pixel(x, y, [x as u8, y as u8, 7, 255]);
            }
        }
        r
    }

    #[test]
    fn a_picture_moved_a_tile_at_a_time_is_as_pixel_by_pixel() {
        let mut r = told(200, 150);
        for (x, y) in (0..150).flat_map(|y| (60..135).map(move |x| (x, y))) {
            r.set_pixel(x, y, [0; 4]);
        }
        // and one that holds paint off its edges already, on a tile the edge runs through too
        let beyond = r.shifted(90, -40);
        for (r, (dx, dy)) in [&r, &beyond].into_iter().flat_map(|r| {
            let by = [(1, 0), (64, -64), (-70, 33), (130, 149), (-199, -1), (7, 90), (200, 0), (0, -500)];
            by.map(|by| (r, by))
        }) {
            let (moved, shown) = (r.shifted(dx, dy), r.shifted_shown(dx, dy));
            for (x, y) in (0..150).flat_map(|y| (0..200).map(move |x| (x, y))) {
                let want = r.pixel_at(x - dx, y - dy);
                assert_eq!((moved.pixel_at(x, y), shown.pixel_at(x, y)), (want, want), "{x}, {y} by {dx}, {dy}");
            }
            // what lies off is kept, once and nowhere else; nothing of it in the one only shown
            assert!(moved.shifted(-dx, -dy) == *r, "{dx}, {dy}: back whole");
            assert!(shown.off_tiles().next().is_none());
            for (x, y) in (-560..400).step_by(13).flat_map(|y| (-300..500).step_by(7).map(move |x| (x, y))) {
                assert_eq!(moved.pixel_at(x, y), r.pixel_at(x - dx, y - dy), "off it at {x}, {y} by {dx}, {dy}");
            }
        }
    }

    #[test]
    fn a_part_is_cut_and_read_by_rows_as_pixel_by_pixel() {
        let mut r = told(200, 150);
        for (x, y) in [(3, 4), (64, 64), (199, 149)] {
            r.set_pixel(x, y, [0; 4]);
        }
        let moved = r.shifted(-70, 33);
        for r in [&r, &moved] {
            for rect in [
                IRect::new(0, 0, 200, 150),
                IRect::new(10, 20, 75, 149),
                IRect::new(-90, -10, 40, 90),
                IRect::new(150, 100, 420, 300),
                IRect::new(64, 64, 65, 65),
                IRect::new(-500, 0, -400, 10),
            ] {
                let before = SINGLY.with(std::cell::Cell::get);
                let (cut, read) = (r.cropped(rect), r.read_rect(rect));
                assert_eq!(SINGLY.with(std::cell::Cell::get), before, "no pixel looked at one by one");
                assert_eq!(cut.off_tiles().count(), 0);
                for (x, y) in (rect.y0..rect.y1).flat_map(|y| (rect.x0..rect.x1).map(move |x| (x, y))) {
                    let p = cut.pixel((x - rect.x0) as u32, (y - rect.y0) as u32);
                    assert_eq!(p, r.pixel_at(x, y), "{rect:?} {x} {y}");
                }
                let b = rect.intersect(r.bounds());
                let one_by_one: Vec<u8> = (b.y0..b.y1)
                    .flat_map(|y| (b.x0..b.x1).map(move |x| (x, y)))
                    .flat_map(|(x, y)| r.pixel(x as u32, y as u32))
                    .collect();
                assert!(read == one_by_one, "{rect:?}");
            }
            // and a tile wherever it lies
            for (tx, ty) in (-3..6).flat_map(|ty| (-3..6).map(move |tx| (tx, ty))) {
                let t = r.tile_at(tx, ty);
                for i in 0..64 * 64 {
                    let p = t.as_ref().map_or([0; 4], |t| t.px.as_chunks::<4>().0[i as usize]);
                    assert_eq!(p, r.pixel_at(tx * 64 + i % 64, ty * 64 + i / 64), "{tx} {ty} {i}");
                }
            }
        }
    }

    #[test]
    fn what_moves_off_a_picture_comes_back_whole() {
        let r = told(100, 70);
        for (dx, dy) in [(30, 0), (-41, 13), (99, -69), (300, 300), (-5000, 64), (-64, -64), (1, 1)] {
            let there = r.shifted(dx, dy);
            let back = there.shifted(-dx, -dy);
            assert!(back == r, "{dx} {dy}");
            assert_eq!(back.off_tiles().count(), 0, "{dx} {dy}: nothing is left off it");
            // what shows is where it was moved to, the rest off the edges
            for (x, y) in [(0, 0), (99, 69), (50, 30), (64, 64), (63, 63)] {
                assert_eq!(there.pixel_at(x + dx, y + dy), r.pixel(x as u32, y as u32), "{dx} {dy} {x} {y}");
            }
            assert_eq!(there.whole_bounds(), IRect::new(dx, dy, 100 + dx, 70 + dy));
        }
        // in steps, as several drags do, over both edges
        let mut walked = r.clone();
        for (dx, dy) in [(80, 10), (-130, 40), (7, -90), (43, 40)] {
            walked = walked.shifted(dx, dy);
        }
        assert!(walked == r);
        // two pictures that show the same but keep different things off their edges aren't the same
        let mut bare = r.shifted(30, 0);
        bare.drop_off();
        assert!(bare != r.shifted(30, 0) && r.shifted(30, 0) != bare);
    }

    #[test]
    fn paint_laid_after_a_move_stays_with_what_came_back() {
        let mut m = told(100, 70).shifted(60, 0);
        m.set_pixel(5, 5, [9, 9, 9, 255]);
        let back = m.shifted(-60, 0);
        assert_eq!(back.pixel(99, 5), [99, 5, 7, 255]);
        assert_eq!(back.pixel_at(-55, 5), [9, 9, 9, 255]);
        // a wider picture shows what was off this one, a cut one too
        let wide = m.placed(200, 70, 0, 0);
        assert_eq!((wide.pixel(159, 9), wide.off_tiles().count()), ([99, 9, 7, 255], 0));
        assert_eq!(m.cropped(IRect::new(90, 0, 170, 70)).pixel(69, 9), [99, 9, 7, 255]);
        // far past anything kept: gone, no crash
        assert!(m.shifted(i32::MAX, i32::MIN).whole_bounds().is_empty());
        let mut far = Raster::new(8, 8);
        far.set_pixel_at(i32::MIN, 3, [1; 4]);
        far.set_pixel_at(-3, 9, [1; 4]);
        assert_eq!((far.pixel_at(i32::MIN, 3), far.pixel_at(-3, 9)), ([0; 4], [1; 4]));
    }

    #[test]
    fn a_picture_holds_the_tiles_a_copy_no_longer_shares() {
        let mut r = Raster::new(200, 200);
        for at in [0, 70, 140] {
            r.set_pixel(at, at, [255; 4]);
        }
        let blank = Raster::new(1, 1);
        assert_eq!(r.bytes_not_in(&blank), 3 * TILE_BYTES as u64);
        let mut next = r.clone();
        assert_eq!(r.bytes_not_in(&next), 0);
        next.set_pixel(70, 71, [255; 4]);
        assert_eq!((r.bytes_not_in(&next), next.bytes_not_in(&r)), (TILE_BYTES as u64, TILE_BYTES as u64));
        next.clear();
        assert_eq!((r.bytes_not_in(&next), next.bytes_not_in(&r)), (3 * TILE_BYTES as u64, 0));
        // what lies off its edges counts too, once a copy has it no more
        let mut off = r.clone();
        off.set_off_tile(-1, 0, Tile { px: vec![255; TILE_BYTES].into(), version: 1 });
        assert_eq!((off.bytes_not_in(&r), off.bytes_not_in(&off.clone())), (TILE_BYTES as u64, 0));
        // one tile at every place
        let one = r.tile(0, 0).cloned();
        for i in 0..16 {
            next.set_tile(i % 4, i / 4, one.clone());
        }
        assert_eq!(next.bytes_not_in(&blank), TILE_BYTES as u64);
    }

    #[test]
    fn a_picture_moves_by_whole_pixels() {
        let mut r = Raster::new(100, 100);
        r.set_pixel(10, 20, [1, 2, 3, 255]);
        r.set_pixel(99, 99, [9, 9, 9, 255]);
        let m = r.shifted(70, -5);
        assert_eq!((m.pixel(80, 15), m.pixel(10, 20)), ([1, 2, 3, 255], [0; 4]));
        // off the picture: gone
        assert!(m.painted_bounds() == IRect::new(80, 15, 81, 16));
    }

    #[test]
    fn a_picture_tells_the_tiles_changed_since_a_stamp_it_had_and_no_other_s() {
        let since = |r: &Raster, stamp: u64| {
            r.changed_since(stamp).map(|t| {
                let mut t: Vec<_> = t.collect();
                t.sort_unstable();
                t.dedup();
                t
            })
        };
        let mut a = Raster::new(64 * 40, 64 * 40);
        let start = a.stamp();
        a.set_pixel(70, 10, [1, 1, 1, 255]);
        let one = a.stamp();
        a.set_pixel(10, 200, [1, 1, 1, 255]);
        assert_eq!(since(&a, a.stamp()), Some(vec![]));
        assert_eq!(since(&a, one), Some(vec![(0, 3)]));
        assert_eq!(since(&a, start), Some(vec![(0, 3), (1, 0)]));
        // the tile it has set again: no change
        let (stamp, tile) = (a.stamp(), a.tile(1, 0).cloned());
        a.set_tile(1, 0, tile);
        a.set_tile(5, 5, None);
        assert_eq!(a.stamp(), stamp);
        // a copy goes its own way: neither knows the other's stamps, both the one they parted at
        let mut b = a.clone();
        b.set_pixel(0, 0, [1, 1, 1, 255]);
        a.set_pixel(130, 0, [1, 1, 1, 255]);
        assert_eq!((since(&a, b.stamp()), since(&b, a.stamp())), (None, None));
        assert_eq!((since(&a, stamp), since(&b, stamp)), (Some(vec![(2, 0)]), Some(vec![(0, 0)])));
        // cleared tiles let go of are told; cleared as a whole it is another picture
        a.set_pixel(130, 0, [0; 4]);
        let stamp = a.stamp();
        a.drop_clear_tiles();
        assert_eq!(since(&a, stamp), Some(vec![(2, 0)]));
        let stamp = a.stamp();
        a.clear();
        assert_eq!(since(&a, stamp), None);
        // long ago is forgotten, the latest are not, and what is kept is bounded
        let start = a.stamp();
        let mut stamps = Vec::new();
        let kept = CHANGES_KEPT.max(a.tiles.len());
        for i in 0..3 * kept as u32 {
            a.set_pixel((i % 40) * 64, (i / 40 % 40) * 64, [1 + (i / 1600) as u8, 1, 1, 255]);
            stamps.push(a.stamp());
            assert!(a.changes.list.len() <= 2 * kept);
        }
        assert_eq!(since(&a, start), None);
        assert_eq!(since(&a, stamps[3 * kept - 1 - kept]).map(|t| t.len()), Some(kept));
    }

    #[test]
    fn tiles_are_shared_until_changed_and_stamped_on_change() {
        let mut a = Raster::new(100, 70);
        assert_eq!(a.grid(), (2, 2));
        assert!(a.is_clear());
        a.tile_mut(1, 1).unwrap().px[0..4].copy_from_slice(&[10, 20, 30, 255]);
        assert_eq!(a.pixel(64, 64), [10, 20, 30, 255]);
        let v = a.tile_version(1, 1);
        let mut b = a.clone();
        assert!(Arc::ptr_eq(a.tile(1, 1).unwrap(), b.tile(1, 1).unwrap()));
        b.tile_mut(1, 1).unwrap().px[0] = 99;
        // the copy changed alone, with a new stamp
        assert_eq!(a.pixel(64, 64)[0], 10);
        assert_eq!(b.pixel(64, 64)[0], 99);
        assert!(b.tile_version(1, 1) > v);
        assert_eq!(a.tile_version(0, 0), 0);
        assert!(a.tile_mut(2, 0).is_none());
    }

    #[test]
    fn a_big_picture_tells_all_that_one_frame_of_a_wide_brush_changed() {
        // every tile of a 5000 x 7000 page changed since: each told, not the whole picture looked over
        let mut r = Raster::new(5000, 7000);
        let was = r.stamp();
        let n = r.tiles.len();
        for i in 0..n {
            let mut tile = r.lend(i);
            Arc::make_mut(tile.get_or_insert_with(|| Arc::new(Tile::transparent()))).px[3] = 9;
            r.hand_back(i, tile, true);
        }
        let mut told: Vec<(u32, u32)> = r.changed_since(was).expect("told").collect();
        told.sort_unstable();
        told.dedup();
        assert_eq!(told.len(), n);
        // one lent and handed back as it was: no change, its version its own
        let (stamp, version) = (r.stamp(), r.tile_version(0, 0));
        assert!(version > was);
        let tile = r.lend(0);
        r.hand_back(0, tile, false);
        assert_eq!((r.stamp(), r.tile_version(0, 0)), (stamp, version));
    }

    #[test]
    fn changed_pixels_turn_whole_and_the_rest_stay() {
        let mut was = Raster::new(130, 70);
        was.set_pixel(1, 1, [40, 40, 40, 128]);
        was.set_pixel(2, 1, [100, 100, 100, 200]);
        was.set_pixel(3, 1, [10, 10, 10, 60]);
        let mut now = was.clone();
        // painted on: 128 -> 192 grey; erased: 200 -> 100; untouched: 60; new in another tile: 1
        now.set_pixel(1, 1, [96, 96, 96, 192]);
        now.set_pixel(2, 1, [50, 50, 50, 100]);
        now.set_pixel(100, 5, [0, 0, 0, 1]);
        assert!(now.make_changes_whole(&was));
        assert_eq!(now.pixel(1, 1), [128, 128, 128, 255]);
        assert_eq!(now.pixel(2, 1), [0; 4]);
        assert_eq!(now.pixel(3, 1), [10, 10, 10, 60]);
        assert_eq!(now.pixel(100, 5), [0, 0, 0, 255]);
        // nothing changed since: nothing to do
        let again = now.clone();
        assert!(!now.make_changes_whole(&again));
        assert!(!now.make_changes_whole(&Raster::new(10, 10)));
    }

    #[test]
    fn tiles_in_a_rect_and_reading_it_back() {
        let r = Raster::new(200, 100);
        let tiles: Vec<_> = r.tiles_in(IRect::new(60, 10, 130, 70)).collect();
        assert_eq!(tiles, vec![(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)]);
        assert_eq!(r.tiles_in(IRect::new(-50, -50, -1, -1)).count(), 0);
        assert_eq!(r.tiles_in(IRect::new(190, 90, 400, 400)).collect::<Vec<_>>(), vec![(2, 1), (3, 1)]);
        assert_eq!(r.read_rect(IRect::new(195, 95, 300, 300)).len(), 5 * 5 * 4);
    }

    #[test]
    fn clear_tiles_are_dropped_and_painted_bounds_found() {
        let mut r = Raster::new(130, 130);
        r.tile_mut(0, 0);
        r.tile_mut(1, 1).unwrap().px[((3 * TILE + 5) * 4 + 3) as usize] = 255;
        assert_eq!(r.painted_bounds(), IRect::new(69, 67, 70, 68));
        r.drop_clear_tiles();
        assert!(r.tile(0, 0).is_none() && r.tile(1, 1).is_some());
        assert!(Raster::new(10, 10).painted_bounds().is_empty());
    }
}
