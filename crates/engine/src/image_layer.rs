//! Image material layers (Layer › Convert Layer to an image material layer, measured): the layer
//! keeps its picture as it was and draws it placed: moved, scaled across and down by their own
//! ratios, turned about its middle and flipped, the picture itself never changed by them; tiled,
//! it repeats over the whole canvas.
//!
//! It is drawn tile by tile, several at once ([`Placed`]): in full, or as a draft while it is dragged, no
//! finer than the screen shows it.

use std::sync::{Arc, OnceLock};

use crate::geom::{IRect, Vec2};
use crate::raster::{Px, Raster, Reading, TILE, TILE_BYTES, Tile, next_version};
use crate::rows::nearest;

/// A tile's side.
const SIDE: usize = TILE as usize;
/// How many canvas pixels each way a draft draws alike where the screen doesn't show it, at least.
const UNSEEN: u32 = 8;

/// An image material: its picture and how it is placed on the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageMaterial {
    pub picture: Raster,
    /// Where the picture's middle stands, canvas pixels.
    pub centre: Vec2,
    /// Its scale across and down, percent (measured rows: "Scale ratio" W and H).
    pub scale_x: f32,
    pub scale_y: f32,
    /// Its turn, degrees clockwise (measured row: "Rotation angle").
    pub angle: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    /// Tiling (measured): on, how the tiles repeat and which way.
    pub tiling: bool,
    pub tile_method: TileMethod,
    pub tile_direction: TileDirection,
}

/// How tiles repeat (measured: Repeat, Reverse, Flip).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileMethod {
    /// Every tile the same.
    #[default]
    Repeat,
    /// Every other tile mirrored, across and down.
    Reverse,
    /// Every other tile mirrored across (down when tiling only down).
    Flip,
}

/// Which way tiles repeat (measured: vertical and horizontal, horizontal, vertical).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileDirection {
    #[default]
    Both,
    Across,
    Down,
}

impl TileMethod {
    pub fn from_index(i: u8) -> TileMethod {
        match i {
            1 => TileMethod::Reverse,
            2 => TileMethod::Flip,
            _ => TileMethod::Repeat,
        }
    }
}

impl TileDirection {
    pub fn from_index(i: u8) -> TileDirection {
        match i {
            1 => TileDirection::Across,
            2 => TileDirection::Down,
            _ => TileDirection::Both,
        }
    }
}

impl ImageMaterial {
    /// A material of `picture` standing with its top left at (`x`, `y`), as it was.
    pub fn new(picture: Raster, x: f32, y: f32) -> ImageMaterial {
        let centre = Vec2::new(x + picture.width() as f32 / 2.0, y + picture.height() as f32 / 2.0);
        ImageMaterial {
            picture,
            centre,
            scale_x: 100.0,
            scale_y: 100.0,
            angle: 0.0,
            flip_x: false,
            flip_y: false,
            tiling: false,
            tile_method: TileMethod::Repeat,
            tile_direction: TileDirection::Both,
        }
    }

    /// The map from the picture's pixels (its middle at the origin) to the canvas.
    fn forward(&self, p: Vec2) -> Vec2 {
        let sx = self.scale_x / 100.0 * if self.flip_x { -1.0 } else { 1.0 };
        let sy = self.scale_y / 100.0 * if self.flip_y { -1.0 } else { 1.0 };
        let (s, c) = self.angle.to_radians().sin_cos();
        let q = Vec2::new(p.x * sx, p.y * sy);
        Vec2::new(self.centre.x + q.x * c - q.y * s, self.centre.y + q.x * s + q.y * c)
    }

    /// The placed picture's corners on the canvas (top left, top right, bottom right, bottom left).
    pub fn corners(&self) -> [Vec2; 4] {
        let (hw, hh) = (self.picture.width() as f32 / 2.0, self.picture.height() as f32 / 2.0);
        [Vec2::new(-hw, -hh), Vec2::new(hw, -hh), Vec2::new(hw, hh), Vec2::new(-hw, hh)].map(|p| self.forward(p))
    }

    /// The placed picture on a clear `width` × `height` raster (premultiplied, bilinear); tiled,
    /// over the whole canvas.
    pub fn render(&self, width: u32, height: u32) -> Raster {
        self.render_over(&Raster::new(1, 1), width, height)
    }

    /// The same, `had` being what is drawn anew: the tiles that come out as they were there are its own, so
    /// that nobody has to look at them again.
    pub fn render_over(&self, had: &Raster, width: u32, height: u32) -> Raster {
        let mut out = Raster::new(width, height);
        if let Some(p) = Placed::of(self, width, height) {
            p.lay(had, &mut out, |_, _| 1);
        }
        out
    }

    /// The placed picture in place of what `had` shows while it is dragged: each `shrink` pixels across and
    /// down alike (the power of two within it), as the screen that shows `area` doesn't tell them apart, and
    /// coarser where it doesn't show it.
    pub fn draft(&self, had: &Raster, area: IRect, shrink: u32) -> Raster {
        let fine = 1 << shrink.clamp(1, TILE).ilog2();
        let mut out = had.clone();
        let Some(p) = Placed::of(self, had.width(), had.height()) else {
            return Raster::new(had.width(), had.height());
        };
        let seen = |tx: u32, ty: u32| !tile_rect(tx, ty).intersect(area).is_empty();
        p.lay(had, &mut out, |tx, ty| if seen(tx, ty) { fine } else { fine.max(UNSEEN) });
        out
    }
}

/// The canvas pixels tile `tx`, `ty` covers.
fn tile_rect(tx: u32, ty: u32) -> IRect {
    let (x, y, side) = ((tx * TILE) as i32, (ty * TILE) as i32, TILE as i32);
    IRect::new(x, y, x + side, y + side)
}

/// Where a point falls between two of the picture's columns (or rows): the one before it and the one after
/// it (-1: off the picture), and how far it is from the first to the second.
#[derive(Clone, Copy, Debug)]
struct Between {
    a: i32,
    b: i32,
    f: f32,
}

const NOWHERE: Between = Between { a: -1, b: -1, f: 0.0 };

/// The picture across, or down.
struct Axis {
    /// Its pixels.
    len: f32,
    tiled: bool,
    /// Tiled: the tiles go on along it, and every other one is mirrored.
    repeats: bool,
    mirrors: bool,
}

impl Axis {
    /// Where the point `t` from the picture's edge falls.
    fn at(&self, mut t: f32) -> Between {
        if self.tiled {
            let i = (t / self.len).floor();
            if !self.repeats && i != 0.0 {
                return NOWHERE;
            }
            t -= i * self.len;
            if self.mirrors && (i as i64).rem_euclid(2) == 1 {
                t = self.len - t;
            }
        }
        // the pixels' middles at whole numbers
        let u = t - 0.5;
        if !(u >= -1.0 && u <= self.len) {
            return NOWHERE;
        }
        let i = u.floor() as i32;
        let n = self.len as i32;
        let held = |k: i32| {
            if self.tiled {
                // tiles meet without a seam: their edges' neighbours are the next tile's
                k.rem_euclid(n)
            } else if (0..n).contains(&k) {
                k
            } else {
                -1
            }
        };
        Between { a: held(i), b: held(i + 1), f: u - i as f32 }
    }
}

/// One of the picture's tiles, looked at: all of one colour, or its pixels row by row.
#[derive(Clone, Copy)]
enum Look<'s> {
    Flat([f32; 4]),
    Pixels(&'s [[u8; 4]]),
}

/// Which of the picture's tiles (by column and row) the last pixel was read from.
type Near<'s> = (i32, i32, Look<'s>);

const NOT_YET: Near<'static> = (-1, -1, Look::Flat([0.0; 4]));

/// The pixels of a row of the picture either side of each place in a row of the canvas.
struct Line {
    /// Which row (-1: off the picture, all clear).
    row: i32,
    sides: [[[f32; 4]; 2]; SIDE],
}

/// A pixel between four, `fx` across and `fy` down.
#[inline]
fn blended(top: &[[f32; 4]; 2], bottom: &[[f32; 4]; 2], fx: f32, fy: f32) -> [u8; 4] {
    let mut px = [0.0f32; 4];
    let ([a, b], [c, d]) = (top, bottom);
    for (t, w) in [(a, (1.0 - fx) * (1.0 - fy)), (b, fx * (1.0 - fy)), (c, (1.0 - fx) * fy), (d, fx * fy)] {
        for (o, v) in px.iter_mut().zip(t) {
            *o += v * w;
        }
    }
    if px[3] > 0.0 { px.map(|v| nearest(v) as u8) } else { [0; 4] }
}

/// An image material being drawn on a canvas: all that is the same for each of its pixels.
struct Placed<'a> {
    picture: &'a Raster,
    /// Its tiles, row by row, each read once it is needed.
    tiles: Vec<OnceLock<Reading<'a>>>,
    across: Axis,
    down: Axis,
    centre: Vec2,
    scale: Vec2,
    /// Its turn's sine and cosine.
    turn: (f32, f32),
    /// The canvas's size, and the pixels of it drawn on.
    size: (u32, u32),
    area: IRect,
}

impl<'a> Placed<'a> {
    /// None: it is nowhere on the canvas, or its scale nothing.
    fn of(m: &'a ImageMaterial, width: u32, height: u32) -> Option<Placed<'a>> {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for p in m.corners() {
            (x0, y0, x1, y1) = (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y));
        }
        if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
            return None;
        }
        let whole = IRect::from_size(width, height);
        let touched = IRect::new(x0.floor() as i32, y0.floor() as i32, x1.ceil() as i32, y1.ceil() as i32);
        let area = if m.tiling { whole } else { touched.intersect(whole) };
        let sx = m.scale_x / 100.0 * if m.flip_x { -1.0 } else { 1.0 };
        let sy = m.scale_y / 100.0 * if m.flip_y { -1.0 } else { 1.0 };
        if area.is_empty() || sx.abs() < 1e-6 || sy.abs() < 1e-6 {
            return None;
        }
        let only_down = m.tile_direction == TileDirection::Down;
        let (mirrors_across, mirrors_down) = match m.tile_method {
            TileMethod::Repeat => (false, false),
            TileMethod::Reverse => (true, true),
            TileMethod::Flip => (!only_down, only_down),
        };
        let axis = |len: u32, repeats, mirrors| Axis { len: len as f32, tiled: m.tiling, repeats, mirrors };
        let (cols, rows) = m.picture.grid();
        Some(Placed {
            picture: &m.picture,
            tiles: (0..cols * rows).map(|_| OnceLock::new()).collect(),
            across: axis(m.picture.width(), !only_down, mirrors_across),
            down: axis(m.picture.height(), m.tile_direction != TileDirection::Across, mirrors_down),
            centre: m.centre,
            scale: Vec2::new(sx, sy),
            turn: m.angle.to_radians().sin_cos(),
            size: (width, height),
            area,
        })
    }

    /// The picture's tile at column `tx`, row `ty`.
    fn look(&self, tx: u32, ty: u32) -> Look<'_> {
        let clear = Look::Flat([0.0; 4]);
        let Some(tile) = self.picture.tile(tx, ty) else { return clear };
        if let Some(c) = tile.px.colour() {
            return Look::Flat(c.map(f32::from));
        }
        let read = self.tiles.get((ty * self.picture.grid().0 + tx) as usize);
        read.map_or(clear, |r| Look::Pixels(r.get_or_init(|| tile.px.look()).as_chunks().0))
    }

    /// One of the picture's pixels, clear off it.
    #[inline]
    fn texel<'s>(&'s self, x: i32, y: i32, near: &mut Near<'s>) -> [f32; 4] {
        if x < 0 || y < 0 {
            return [0.0; 4];
        }
        let (tx, ty) = (x / TILE as i32, y / TILE as i32);
        if (near.0, near.1) != (tx, ty) {
            *near = (tx, ty, self.look(tx as u32, ty as u32));
        }
        match near.2 {
            Look::Flat(c) => c,
            Look::Pixels(px) => {
                let at = (y as usize % SIDE) * SIDE + x as usize % SIDE;
                px.get(at).map_or([0.0; 4], |p| p.map(f32::from))
            }
        }
    }

    /// Reads row `row` of the picture either side of each of `cols`, unless `line` is that row.
    fn read_line(&self, row: i32, cols: &[Between], line: &mut Line) {
        if line.row == row {
            return;
        }
        line.row = row;
        let (mut near_a, mut near_b) = (NOT_YET, NOT_YET);
        for ([a, b], c) in line.sides.iter_mut().zip(cols) {
            *a = self.texel(c.a, row, &mut near_a);
            *b = self.texel(c.b, row, &mut near_b);
        }
    }

    /// Tile `tx`, `ty` of the canvas, each `k` × `k` of its pixels alike; none when nothing is there.
    fn tile(&self, tx: u32, ty: u32, k: usize) -> Option<Box<[u8]>> {
        let here = tile_rect(tx, ty);
        if here.intersect(self.area).is_empty() {
            return None;
        }
        // where the canvas ends within the tile
        let (on_w, on_h) = ((self.size.0 - tx * TILE) as usize, (self.size.1 - ty * TILE) as usize);
        let (on_w, on_h) = (on_w.min(SIDE), on_h.min(SIDE));
        // the pixel of the canvas each `k` of them are drawn as
        let drawn = |i: usize, on: usize| (i * k + k / 2).min(on - 1) as i32;
        let n = on_w.div_ceil(k);
        let (sin, cos) = self.turn;
        let upright = sin == 0.0 && cos == 1.0;
        let half = Vec2::new(self.across.len / 2.0, self.down.len / 2.0);
        // each column's share of the way back to the picture: its columns themselves while it stands upright
        let mut cols = [NOWHERE; SIDE];
        let mut ways = [None; SIDE];
        for (i, (col, way)) in cols.iter_mut().zip(&mut ways).take(n).enumerate() {
            let x = here.x0 + drawn(i, on_w);
            if x < self.area.x0 || x >= self.area.x1 {
                continue;
            }
            let d = x as f32 + 0.5 - self.centre.x;
            if upright {
                *col = self.across.at(d / self.scale.x + half.x);
            } else {
                *way = Some((d * cos, -d * sin));
            }
        }
        let clear = || Line { row: -1, sides: [[[0.0; 4]; 2]; SIDE] };
        let (mut top, mut bottom) = (clear(), clear());
        let mut near = NOT_YET;
        let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
        let mut any = false;
        let rows = px.as_chunks_mut::<4>().0.chunks_mut(SIDE * k).take(on_h.div_ceil(k));
        for (j, block) in rows.enumerate() {
            let y = here.y0 + drawn(j, on_h);
            if y < self.area.y0 || y >= self.area.y1 {
                continue;
            }
            let d = y as f32 + 0.5 - self.centre.y;
            let mut line = [[0u8; 4]; SIDE];
            if upright {
                let v = self.down.at(d / self.scale.y + half.y);
                if v.a < 0 && v.b < 0 {
                    continue;
                }
                // (drawn larger, the next row lies between the same two, or one of them is its other)
                if (top.row != v.a && bottom.row == v.a) || (bottom.row != v.b && top.row == v.b) {
                    std::mem::swap(&mut top, &mut bottom);
                }
                let across = cols.get(..n).unwrap_or(&[]);
                self.read_line(v.a, across, &mut top);
                self.read_line(v.b, across, &mut bottom);
                for (((p, c), t), b) in line.iter_mut().zip(across).zip(&top.sides).zip(&bottom.sides) {
                    *p = blended(t, b, c.f, v.f);
                }
            } else {
                let (dx, dy) = (d * sin, d * cos);
                for (p, way) in line.iter_mut().zip(&ways).take(n) {
                    let Some((wx, wy)) = way else { continue };
                    let u = self.across.at((wx + dx) / self.scale.x + half.x);
                    let v = self.down.at((wy + dy) / self.scale.y + half.y);
                    if (u.a < 0 && u.b < 0) || (v.a < 0 && v.b < 0) {
                        continue;
                    }
                    let t = [self.texel(u.a, v.a, &mut near), self.texel(u.b, v.a, &mut near)];
                    let b = [self.texel(u.a, v.b, &mut near), self.texel(u.b, v.b, &mut near)];
                    *p = blended(&t, &b, u.f, v.f);
                }
            }
            if line.iter().all(|p| p[3] == 0) {
                continue;
            }
            any = true;
            let (first, more) = block.split_at_mut(SIDE);
            for (alike, p) in first.get_mut(..on_w).unwrap_or(&mut []).chunks_mut(k).zip(&line) {
                alike.fill(*p);
            }
            for row in more.chunks_mut(SIDE).take(on_h - j * k - 1) {
                row.copy_from_slice(first);
            }
        }
        any.then_some(px)
    }

    /// Draws it on `out`, tile by tile, `k` telling how many pixels each way are to be alike there. A tile
    /// that comes out as `had` has it is that one.
    fn lay(&self, had: &Raster, out: &mut Raster, k: impl Fn(u32, u32) -> u32 + Sync) {
        let drawn = |tx, ty| !tile_rect(tx, ty).intersect(self.area).is_empty();
        let at: Vec<_> =
            out.tiles_in(out.bounds()).filter(|&(tx, ty)| drawn(tx, ty) || out.tile(tx, ty).is_some()).collect();
        let made = crate::par::map(&at, |&(tx, ty)| {
            let k = k(tx, ty);
            let px = self.tile(tx, ty, k as usize)?;
            if let Some(same) = had.tile(tx, ty).filter(|t| *t.px.read() == *px) {
                return Some(Arc::clone(same));
            }
            // (a draft is gone with the next: not worth packing)
            let px = if k > 1 { Px::open(px) } else { Px::from(px) };
            Some(Arc::new(Tile { px, version: next_version() }))
        });
        for ((tx, ty), tile) in at.into_iter().zip(made) {
            out.set_tile(tx, ty, tile);
        }
    }
}

/// The picture drawn one pixel after the other: what [`Placed`] is checked and timed against.
#[cfg(test)]
impl ImageMaterial {
    /// The canvas point `p` back in the picture's pixels (none where the scale is nothing).
    fn back(&self, p: Vec2) -> Option<Vec2> {
        let sx = self.scale_x / 100.0 * if self.flip_x { -1.0 } else { 1.0 };
        let sy = self.scale_y / 100.0 * if self.flip_y { -1.0 } else { 1.0 };
        if sx.abs() < 1e-6 || sy.abs() < 1e-6 {
            return None;
        }
        let (s, c) = self.angle.to_radians().sin_cos();
        let d = p - self.centre;
        let q = Vec2::new(d.x * c + d.y * s, -d.x * s + d.y * c);
        Some(Vec2::new(q.x / sx, q.y / sy))
    }

    /// The picture pixel a point `q` of the picture's own space (its middle at the origin, its
    /// pixels' corners at whole numbers from its top left) falls on, tiled: the tile's own point,
    /// mirrored for every other tile as the method says (none outside the tiles shown).
    fn tiled(&self, u: f32, v: f32) -> Option<(f32, f32)> {
        let (pw, ph) = (self.picture.width() as f32, self.picture.height() as f32);
        if !self.tiling || pw < 1.0 || ph < 1.0 {
            return Some((u, v));
        }
        let (i, j) = ((u / pw).floor(), (v / ph).floor());
        let across = self.tile_direction != TileDirection::Down;
        let down = self.tile_direction != TileDirection::Across;
        if (!across && i != 0.0) || (!down && j != 0.0) {
            return None;
        }
        let (mut lu, mut lv) = (u - i * pw, v - j * ph);
        let odd = |k: f32| (k as i64).rem_euclid(2) == 1;
        let (mx, my) = match self.tile_method {
            TileMethod::Repeat => (false, false),
            TileMethod::Reverse => (odd(i), odd(j)),
            TileMethod::Flip if self.tile_direction == TileDirection::Down => (false, odd(j)),
            TileMethod::Flip => (odd(i), false),
        };
        if mx {
            lu = pw - lu;
        }
        if my {
            lv = ph - lv;
        }
        Some((lu, lv))
    }

    /// The placed picture worked out one pixel after the other.
    pub(crate) fn render_by_pixel(&self, width: u32, height: u32) -> Raster {
        let mut r = Raster::new(width, height);
        let cs = self.corners();
        let (x0, y0, x1, y1) =
            cs.iter().fold((f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY), |a, p| {
                (a.0.min(p.x), a.1.min(p.y), a.2.max(p.x), a.3.max(p.y))
            });
        if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
            return r;
        }
        let (x0, y0, x1, y1) = if self.tiling { (0.0, 0.0, width as f32, height as f32) } else { (x0, y0, x1, y1) };
        let (pw, ph) = (self.picture.width() as f32, self.picture.height() as f32);
        let texel = |x: i32, y: i32| -> [f32; 4] {
            // tiles meet without a seam: their edges' neighbours are the next tile's
            let (x, y) = if self.tiling { (x.rem_euclid(pw as i32), y.rem_euclid(ph as i32)) } else { (x, y) };
            if x < 0 || y < 0 || x >= pw as i32 || y >= ph as i32 {
                return [0.0; 4];
            }
            self.picture.pixel(x as u32, y as u32).map(f32::from)
        };
        for y in (y0.floor().max(0.0) as u32)..(y1.ceil().max(0.0) as u32).min(height) {
            for x in (x0.floor().max(0.0) as u32)..(x1.ceil().max(0.0) as u32).min(width) {
                let Some(q) = self.back(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)) else { continue };
                let Some((tu, tv)) = self.tiled(q.x + pw / 2.0, q.y + ph / 2.0) else { continue };
                // the picture's pixel coordinates, its top left at 0
                let (u, v) = (tu - 0.5, tv - 0.5);
                if u < -1.0 || v < -1.0 || u > pw || v > ph {
                    continue;
                }
                let (ix, iy) = (u.floor() as i32, v.floor() as i32);
                let (fx, fy) = (u - ix as f32, v - iy as f32);
                let mut px = [0.0f32; 4];
                for (dx, dy, w) in
                    [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)]
                {
                    let t = texel(ix + dx, iy + dy);
                    for (o, v) in px.iter_mut().zip(t) {
                        *o += v * w;
                    }
                }
                if px[3] > 0.0 {
                    r.set_pixel(x, y, px.map(|v| v.round().clamp(0.0, 255.0) as u8));
                }
            }
        }
        r.drop_clear_tiles();
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Raster {
        let mut p = Raster::new(20, 10);
        for y in 0..10 {
            for x in 0..20 {
                p.set_pixel(x, y, [255, 0, 0, 255]);
            }
        }
        p
    }

    #[test]
    fn tiled_it_repeats_over_the_canvas_as_measured() {
        // a 20 × 10 picture red on its left half, blue on its right, placed at (5, 5)
        let mut p = Raster::new(20, 10);
        for y in 0..10 {
            for x in 0..20 {
                p.set_pixel(x, y, if x < 10 { [255, 0, 0, 255] } else { [0, 0, 255, 255] });
            }
        }
        let mut m = ImageMaterial::new(p, 5.0, 5.0);
        m.tiling = true;
        let r = m.render(100, 60);
        // repeat: the next tile across starts at x 25, the one down at y 15, the one before at -15
        assert_eq!(r.pixel(27, 7), [255, 0, 0, 255]);
        assert_eq!(r.pixel(37, 17), [0, 0, 255, 255]);
        assert_eq!(r.pixel(2, 2), [0, 0, 255, 255]);
        // reverse and flip: the next tile across mirrored
        m.tile_method = TileMethod::Flip;
        let r = m.render(100, 60);
        assert_eq!(r.pixel(27, 7), [0, 0, 255, 255]);
        assert_eq!(r.pixel(47, 7), [255, 0, 0, 255]);
        // one row only: nothing above or below it
        m.tile_method = TileMethod::Repeat;
        m.tile_direction = TileDirection::Across;
        let r = m.render(100, 60);
        assert_eq!(r.pixel(27, 7), [255, 0, 0, 255]);
        assert_eq!(r.pixel(27, 30)[3], 0);
        // half the size: half-sized tiles
        m.tile_direction = TileDirection::Both;
        m.scale_x = 50.0;
        m.scale_y = 50.0;
        let r = m.render(100, 60);
        let reds = (0..100).filter(|x| r.pixel(*x, 10) == [255, 0, 0, 255]).count();
        assert!((45..=55).contains(&reds), "{reds}");
    }

    #[test]
    fn placed_as_it_was_it_draws_the_same_and_scaled_it_grows_about_its_middle() {
        let m = ImageMaterial::new(square(), 30.0, 40.0);
        let r = m.render(100, 100);
        assert_eq!(r.pixel(30, 40), [255, 0, 0, 255]);
        assert_eq!(r.pixel(49, 49), [255, 0, 0, 255]);
        assert_eq!(r.pixel(50, 40)[3], 0);
        let big = ImageMaterial { scale_x: 200.0, ..m.clone() };
        let r = big.render(100, 100);
        // twice as wide about its middle (40, 45): from 20 to 60
        assert_eq!(r.pixel(21, 45)[3], 255);
        assert_eq!(r.pixel(58, 45)[3], 255);
        assert_eq!(r.pixel(18, 45)[3], 0);
        // turned a quarter: as tall as it was wide
        let turned = ImageMaterial { angle: 90.0, ..m };
        let cs = turned.corners();
        let height = cs.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max)
            - cs.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        assert!((height - 20.0).abs() < 1e-3);
    }

    /// A picture `w` × `h` no two pixels of which are alike for long, some of it clear and some half so, one
    /// of its tiles of a single colour.
    fn picture(w: u32, h: u32) -> Raster {
        let mut p = Raster::new(w, h);
        let mut r = 0x2545_F491u32;
        for y in 0..h {
            for x in 0..w {
                r ^= r << 13;
                r ^= r >> 17;
                r ^= r << 5;
                let a = match (x / 9 + y / 7) % 4 {
                    0 => 0,
                    1 => r >> 24,
                    _ => 255,
                };
                let c = |s: u32| (((r >> s) & 0xFF) * a / 255) as u8;
                if a > 0 {
                    p.set_pixel(x, y, [c(0), c(8), c(16), a as u8]);
                }
            }
        }
        if w > TILE && h > TILE {
            p.set_tile(1, 0, Some(Arc::new(Tile { px: Px::flat([90, 40, 10, 200]), version: next_version() })));
        }
        p
    }

    /// `picture` with its tiles packed.
    fn packed(picture: &Raster) -> Raster {
        let mut p = Raster::new(picture.width(), picture.height());
        for (tx, ty) in p.tiles_in(p.bounds()).collect::<Vec<_>>() {
            let px = picture.tile(tx, ty).map(|t| Px::packed(Box::from(&*t.px.read())));
            p.set_tile(tx, ty, px.map(|px| Arc::new(Tile { px, version: next_version() })));
        }
        p
    }

    /// Placings of all sorts: smaller, larger, mirrored, turned, stretched, past the canvas's edges, tiled
    /// each way.
    fn placings(p: &Raster) -> Vec<ImageMaterial> {
        let at = |x: f32, y: f32| ImageMaterial::new(p.clone(), x, y);
        let sized = |m: ImageMaterial, x: f32, y: f32| ImageMaterial { scale_x: x, scale_y: y, ..m };
        let mut all = vec![
            at(10.0, 20.0),
            at(-37.0, 41.0),
            at(10.25, 20.6),
            sized(at(3.0, 5.0), 37.0, 37.0),
            sized(at(3.5, 5.0), 250.0, 250.0),
            sized(at(-300.0, 60.0), 830.0, 61.5),
            sized(at(40.0, 40.0), 1.0, 1.0),
            sized(at(40.0, 40.0), 100_000.0, 100_000.0),
            sized(at(0.0, 0.0), 0.0, 50.0),
            at(5000.0, 0.0),
            at(f32::NAN, 0.0),
        ];
        for (k, m) in all.clone().into_iter().enumerate() {
            all.push(ImageMaterial { flip_x: true, flip_y: k % 2 == 0, ..m.clone() });
            all.push(ImageMaterial { angle: [90.0, 17.3, -181.0, 360.0][k % 4], flip_y: k % 3 == 0, ..m });
        }
        for method in [TileMethod::Repeat, TileMethod::Reverse, TileMethod::Flip] {
            for direction in [TileDirection::Both, TileDirection::Across, TileDirection::Down] {
                let tiled =
                    ImageMaterial { tiling: true, tile_method: method, tile_direction: direction, ..all[2].clone() };
                all.push(ImageMaterial { angle: 31.0, ..sized(tiled.clone(), 45.0, 80.0) });
                all.push(ImageMaterial { flip_x: true, ..sized(tiled.clone(), 210.0, 33.0) });
                all.push(tiled);
            }
        }
        all
    }

    #[test]
    fn drawn_tile_by_tile_it_is_what_it_is_pixel_after_pixel() {
        let p = picture(150, 100);
        for p in [p.clone(), packed(&p), picture(1, 1), picture(64, 7)] {
            for m in placings(&p) {
                let (got, want) = (m.render(300, 210), m.render_by_pixel(300, 210));
                let at = (0..300 * 210).map(|i| (i % 300, i / 300)).find(|&(x, y)| got.pixel(x, y) != want.pixel(x, y));
                let shown = ImageMaterial { picture: Raster::new(1, 1), ..m };
                assert_eq!(at, None, "{shown:?}");
                assert!(got == want);
            }
        }
    }

    #[test]
    fn drawn_anew_the_tiles_that_stay_as_they_were_are_the_same_ones() {
        // a picture of one colour made wider: what it covered before stays, tile for tile
        let mut p = Raster::new(400, 300);
        for (tx, ty) in p.tiles_in(p.bounds()).collect::<Vec<_>>() {
            p.set_tile(tx, ty, Some(Arc::new(Tile { px: Px::flat([9, 90, 200, 255]), version: next_version() })));
        }
        let m = ImageMaterial::new(p, 100.0, 100.0);
        let was = m.render(1000, 800);
        let m = ImageMaterial { scale_x: 150.0, ..m };
        let now = m.render_over(&was, 1000, 800);
        assert!(now == m.render_by_pixel(1000, 800));
        let same =
            |t: &(u32, u32)| was.tile(t.0, t.1).is_some_and(|w| now.tile(t.0, t.1).is_some_and(|n| Arc::ptr_eq(w, n)));
        let kept = now.tiles_in(now.bounds()).filter(same).count();
        assert!(kept >= 6, "{kept}");
        // another canvas's: nothing of it is where it was, nor kept
        assert!(m.render_over(&was, 90, 640) == m.render_by_pixel(90, 640));
    }

    #[test]
    fn a_draft_shows_the_picture_where_it_is_now_as_fine_as_the_screen() {
        let p = picture(150, 100);
        for m in placings(&p) {
            let had = ImageMaterial::new(p.clone(), 100.0, 90.0).render(300, 210);
            let full = m.render_by_pixel(300, 210);
            let area = IRect::new(70, 0, 180, 100);
            // seen pixel for pixel: there it is the picture itself
            let d = m.draft(&had, area, 1);
            for (x, y) in (0..300 * 210).map(|i| (i % 300, i / 300)) {
                let k = if (64..192).contains(&x) && y < 128 { 1 } else { UNSEEN };
                let at = |i: u32, side: u32| {
                    let t = i / TILE * TILE;
                    t + ((i - t) / k * k + k / 2).min((side - t).min(TILE) - 1)
                };
                assert_eq!(d.pixel(x, y), full.pixel(at(x, 300), at(y, 210)), "{x} {y}");
            }
            // from further off, each 4 x 4 pixels alike; nothing of where it was remains
            let d = m.draft(&d, IRect::from_size(300, 210), 7);
            for (x, y) in (0..300 * 210).map(|i| (i % 300, i / 300)) {
                let at = |i: u32, side: u32| (i / 4 * 4 + 2).min(side - 1);
                assert_eq!(d.pixel(x, y), full.pixel(at(x, 300), at(y, 210)), "{x} {y}");
            }
            // and drawn in full over it, nothing of the draft
            assert!(m.render_over(&d, 300, 210) == full);
        }
    }

    #[test]
    #[ignore = "timed"]
    fn how_long_a_picture_takes_to_draw() {
        use std::time::Instant;
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        for (w, h, scale) in [(6000, 4000, 50.0), (1300, 700, 230.0), (1300, 700, 700.0)] {
            let mut m = ImageMaterial::new(picture(w, h), 1500.0 - w as f32 / 2.0, 2000.0 - h as f32 / 2.0);
            (m.scale_x, m.scale_y) = (scale, scale);
            for angle in [0.0, 20.0] {
                m.angle = angle;
                let t = Instant::now();
                let want = m.render_by_pixel(3000, 4000);
                let one_by_one = ms(t);
                let mut full = f64::MAX;
                let mut draft = f64::MAX;
                for _ in 0..5 {
                    let t = Instant::now();
                    let got = m.render_over(&want, 3000, 4000);
                    full = full.min(ms(t));
                    let t = Instant::now();
                    m.draft(&got, got.bounds(), 2);
                    draft = draft.min(ms(t));
                }
                println!(
                    "{w}x{h} at {scale} %, turned {angle}: pixel by pixel {one_by_one:.0} ms, in full {full:.1}, a draft {draft:.1}"
                );
                assert!(full * 4.0 < one_by_one && draft * 8.0 < one_by_one);
            }
        }
    }
}
