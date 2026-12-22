//! A pixel layer's picture: premultiplied RGBA bytes in square tiles, only the painted ones kept.
//!
//! Tiles are shared between copies (an undo step, a duplicated drawing) and copied on the first
//! change. Each change stamps the tile with a new version, unique across the process, so the
//! renderer can tell which tiles to send to the GPU again without keeping them itself.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::geom::IRect;

/// A tile's side in pixels.
pub const TILE: u32 = 64;
/// Bytes in a tile.
pub const TILE_BYTES: usize = (TILE * TILE * 4) as usize;

static NEXT_VERSION: AtomicU64 = AtomicU64::new(1);

/// A new version stamp, never 0 (0 stands for "no tile").
pub fn next_version() -> u64 {
    NEXT_VERSION.fetch_add(1, Ordering::Relaxed)
}

/// One tile: `TILE` × `TILE` premultiplied RGBA pixels, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub px: Box<[u8]>,
    /// Stamped on every change (see [`next_version`]).
    pub version: u64,
}

impl Tile {
    pub fn transparent() -> Tile {
        Tile { px: vec![0; TILE_BYTES].into_boxed_slice(), version: next_version() }
    }

    /// Whether every pixel is fully transparent.
    pub fn is_clear(&self) -> bool {
        self.px.as_chunks::<4>().0.iter().all(|p| p[3] == 0)
    }
}

/// A picture of `width` × `height` pixels in tiles.
#[derive(Clone, Debug)]
pub struct Raster {
    width: u32,
    height: u32,
    cols: u32,
    rows: u32,
    tiles: Arc<Vec<Option<Arc<Tile>>>>,
    /// Stamped whenever any tile may have changed (see [`next_version`]).
    stamp: u64,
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
    }
}

impl Raster {
    /// A clear picture (at least one pixel each way).
    pub fn new(width: u32, height: u32) -> Raster {
        let (width, height) = (width.max(1), height.max(1));
        let (cols, rows) = (width.div_ceil(TILE), height.div_ceil(TILE));
        Raster { width, height, cols, rows, tiles: Arc::new(vec![None; (cols * rows) as usize]), stamp: next_version() }
    }

    /// A number that changes whenever any of its tiles may have: two alike, nothing did.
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
        tile.version = next_version();
        self.stamp = tile.version;
        Some(tile)
    }

    /// Puts `tile` (or none) at `tx`, `ty`, as another picture of the same size had it.
    pub fn set_tile(&mut self, tx: u32, ty: u32, tile: Option<Arc<Tile>>) {
        if let Some(i) = self.slot(tx, ty)
            && let Some(slot) = Arc::make_mut(&mut self.tiles).get_mut(i)
        {
            *slot = tile;
            self.stamp = next_version();
        }
    }

    /// The pixel at `x`, `y` (premultiplied), clear outside the picture.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let Some(tile) = self.tile(x / TILE, y / TILE) else { return [0; 4] };
        let at = (((y % TILE) * TILE + x % TILE) * 4) as usize;
        match tile.px.get(at..at + 4) {
            Some(&[r, g, b, a]) => [r, g, b, a],
            _ => [0; 4],
        }
    }

    /// Sets the pixel at `x`, `y` (premultiplied); nothing outside the picture.
    pub fn set_pixel(&mut self, x: u32, y: u32, px: [u8; 4]) {
        if x >= self.width || y >= self.height {
            return;
        }
        let Some(tile) = self.tile_mut(x / TILE, y / TILE) else { return };
        let at = (((y % TILE) * TILE + x % TILE) * 4) as usize;
        if let Some(p) = tile.px.get_mut(at..at + 4) {
            p.copy_from_slice(&px);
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
        if self.tiles.iter().flatten().any(|t| t.is_clear()) {
            self.stamp = next_version();
            for slot in Arc::make_mut(&mut self.tiles).iter_mut() {
                if slot.as_ref().is_some_and(|t| t.is_clear()) {
                    *slot = None;
                }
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
        let mut out = Vec::with_capacity(r.width() as usize * r.height() as usize * 4);
        for y in r.y0..r.y1 {
            for x in r.x0..r.x1 {
                out.extend_from_slice(&self.pixel(x as u32, y as u32));
            }
        }
        out
    }

    /// The part inside `rect` as a picture of its own (`rect`'s size; what lies off this picture
    /// clear).
    pub fn cropped(&self, rect: IRect) -> Raster {
        let (w, h) = (rect.width().max(1), rect.height().max(1));
        let mut out = Raster::new(w, h);
        let inside = rect.intersect(self.bounds());
        for y in inside.y0..inside.y1 {
            for x in inside.x0..inside.x1 {
                let p = self.pixel(x as u32, y as u32);
                if p != [0; 4] {
                    out.set_pixel((x - rect.x0) as u32, (y - rect.y0) as u32, p);
                }
            }
        }
        out
    }

    /// The same picture moved by whole pixels (`dx`, `dy`); what goes off it is lost.
    pub fn shifted(&self, dx: i32, dy: i32) -> Raster {
        let mut out = Raster::new(self.width, self.height);
        for ty in 0..self.rows {
            for tx in 0..self.cols {
                let Some(tile) = self.tile(tx, ty) else { continue };
                for (i, p) in tile.px.as_chunks::<4>().0.iter().enumerate() {
                    if p[3] == 0 && p[..3] == [0, 0, 0] {
                        continue;
                    }
                    let x = (tx * TILE + i as u32 % TILE) as i32 + dx;
                    let y = (ty * TILE + i as u32 / TILE) as i32 + dy;
                    if x >= 0 && y >= 0 {
                        out.set_pixel(x as u32, y as u32, *p);
                    }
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
                for (i, p) in tile.px.as_chunks::<4>().0.iter().enumerate() {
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

#[cfg(test)]
mod tests {
    use super::*;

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
