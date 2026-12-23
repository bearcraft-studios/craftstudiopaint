//! Scale / rotate / flip of a layer's pixels (Edit › Transform, as measured): the drawn part (or
//! the selected part) is taken off, mapped through a scale about its box's middle, a turn
//! (clockwise for a positive angle) and a move, resampled, and laid back over what stayed.
//!
//! The box is the part's bounds; the scale is a ratio across and down (negative mirrors), the
//! angle degrees. The free modes (free transform, distort, skew, perspective) place the box's four
//! corners anywhere instead, the pixels following them by a projective map (measured: straight
//! lines stay straight).

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::geom::{Affine, IRect, Vec2};
use crate::raster::{Raster, TILE, Tile, next_version};
use crate::selection::Selection;

/// How pixels are taken when resampled (the transform's Interpolation method, measured list:
/// smooth edges (bilinear), hard edges (nearest neighbor), clear edges (bicubic, the first),
/// high accuracy (average colors)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Interp {
    Bilinear,
    Nearest,
    #[default]
    Bicubic,
    /// Each pixel the mean of what it covers of the picture, its edge pixels weighed by the part
    /// covered: enlarging by a whole factor copies each pixel to a block (measured).
    Average,
}

impl Interp {
    pub const ALL: [Interp; 4] = [Interp::Bilinear, Interp::Nearest, Interp::Bicubic, Interp::Average];
}

/// A transform's settings: the box it started from (canvas pixels), its scale across and down,
/// its turn in degrees, its move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub from: [f32; 4],
    pub scale: (f32, f32),
    pub angle: f32,
    pub offset: Vec2,
    /// The corners placed one by one (top left, top right, bottom right, bottom left), when a free
    /// mode has moved them; the scale, angle and offset then no longer apply.
    pub quad: Option<[Vec2; 4]>,
}

impl Placement {
    pub fn new(from: [f32; 4]) -> Placement {
        Placement { from, scale: (1.0, 1.0), angle: 0.0, offset: Vec2::ZERO, quad: None }
    }

    /// The box's middle as it started.
    pub fn centre(&self) -> Vec2 {
        let [x0, y0, x1, y1] = self.from;
        Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0)
    }

    /// From where the pixels were to where they go.
    pub fn map(&self) -> Affine {
        let c = self.centre();
        Affine::translate(Vec2::new(-c.x, -c.y))
            .then(Affine { a: self.scale.0, d: self.scale.1, ..Affine::IDENTITY })
            .then(Affine::rotate(self.angle.to_radians()))
            .then(Affine::translate(c + self.offset))
    }

    /// The box's corners where they go: top left, top right, bottom right, bottom left.
    pub fn corners(&self) -> [Vec2; 4] {
        if let Some(q) = self.quad {
            return q;
        }
        let [x0, y0, x1, y1] = self.from;
        let m = self.map();
        [Vec2::new(x0, y0), Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1)].map(|p| m.apply(p))
    }

    pub fn is_identity(&self) -> bool {
        match self.quad {
            Some(q) => q == Placement::new(self.from).corners(),
            None => self.scale == (1.0, 1.0) && self.angle.rem_euclid(360.0) == 0.0 && self.offset == Vec2::ZERO,
        }
    }

    /// The box's corners where they started.
    pub fn box_corners(&self) -> [Vec2; 4] {
        let [x0, y0, x1, y1] = self.from;
        [Vec2::new(x0, y0), Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1)]
    }

    /// From where the pixels were to where they go, as a projective map (an affine one when the
    /// corners weren't placed one by one); none when the corners fold over.
    pub fn projective(&self) -> Option<Homography> {
        match self.quad {
            Some(q) => Homography::between(self.box_corners(), q),
            None => Some(Homography::of(self.map())),
        }
    }
}

/// A projective map of the plane: (x, y) ↦ ((a x + b y + c) / w, (d x + e y + f) / w) with
/// w = g x + h y + 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Homography([f64; 8]);

impl Homography {
    /// The affine map `m` as one.
    pub fn of(m: Affine) -> Homography {
        Homography([m.a, m.c, m.e, m.b, m.d, m.f, 0.0, 0.0].map(f64::from))
    }

    /// The map taking the four points `from` to the four points `to` (none when three of either
    /// lie on a line).
    pub fn between(from: [Vec2; 4], to: [Vec2; 4]) -> Option<Homography> {
        let mut a = [[0.0f64; 9]; 8];
        for (k, (p, q)) in from.iter().zip(to.iter()).enumerate() {
            let (x, y, u, v) = (f64::from(p.x), f64::from(p.y), f64::from(q.x), f64::from(q.y));
            if let Some(row) = a.get_mut(2 * k) {
                *row = [x, y, 1.0, 0.0, 0.0, 0.0, -x * u, -y * u, u];
            }
            if let Some(row) = a.get_mut(2 * k + 1) {
                *row = [0.0, 0.0, 0.0, x, y, 1.0, -x * v, -y * v, v];
            }
        }
        // Gaussian elimination with partial pivoting
        let at = |r: &[f64; 9], i: usize| r.get(i).copied().unwrap_or(0.0);
        for col in 0..8 {
            let pivot = (col..8).max_by(|i, j| {
                let (ai, aj) =
                    (a.get(*i).map_or(0.0, |r| at(r, col).abs()), a.get(*j).map_or(0.0, |r| at(r, col).abs()));
                ai.total_cmp(&aj)
            })?;
            a.swap(col, pivot);
            let row = *a.get(col)?;
            let lead = at(&row, col);
            if lead.abs() < 1e-9 {
                return None;
            }
            for (r, other) in a.iter_mut().enumerate() {
                let f = at(other, col) / lead;
                if r != col && f != 0.0 {
                    for (o, v) in other.iter_mut().zip(row.iter()) {
                        *o -= f * v;
                    }
                }
            }
        }
        let mut h = [0.0f64; 8];
        for (i, v) in h.iter_mut().enumerate() {
            let r = a.get(i)?;
            *v = at(r, 8) / at(r, i);
        }
        h.iter().all(|v| v.is_finite()).then_some(Homography(h))
    }

    /// Where point `p` goes (none past the horizon).
    pub fn apply(&self, p: Vec2) -> Option<Vec2> {
        let [a, b, c, d, e, f, g, h] = self.0;
        let (x, y) = (f64::from(p.x), f64::from(p.y));
        let w = g * x + h * y + 1.0;
        if w.abs() < 1e-9 {
            return None;
        }
        let q = Vec2::new(((a * x + b * y + c) / w) as f32, ((d * x + e * y + f) / w) as f32);
        (q.x.is_finite() && q.y.is_finite()).then_some(q)
    }

    /// The pixels round where `part` goes; none when the horizon runs through it.
    fn reach(&self, part: Area) -> Option<Area> {
        let [.., g, h] = self.0;
        let (x0, y0, x1, y1) = (part.0 as f32, part.1 as f32, part.2 as f32, part.3 as f32);
        let corners = [Vec2::new(x0, y0), Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1)];
        let w = corners.map(|c| g * f64::from(c.x) + h * f64::from(c.y) + 1.0);
        if !(w.iter().all(|w| *w > 1e-6) || w.iter().all(|w| *w < -1e-6)) {
            return None;
        }
        let [a, b, c, d] = corners.map(|c| self.apply(c));
        around(&[a?, b?, c?, d?])
    }

    /// The map back.
    pub fn inverse(&self) -> Option<Homography> {
        let [a, b, c, d, e, f, g, h] = self.0;
        // the adjugate of [[a b c] [d e f] [g h 1]], scaled so its last entry is 1
        let m = [
            e - f * h,
            c * h - b,
            b * f - c * e,
            f * g - d,
            a - c * g,
            c * d - a * f,
            d * h - e * g,
            b * g - a * h,
            a * e - b * d,
        ];
        let [m0, m1, m2, m3, m4, m5, m6, m7, last] = m;
        if last.abs() < 1e-12 {
            return None;
        }
        let inv = [m0, m1, m2, m3, m4, m5, m6, m7].map(|v| v / last);
        inv.iter().all(|v| v.is_finite()).then_some(Homography(inv))
    }
}

/// The part of `src` a transform takes (as far as `selection` selects each pixel, or all of it)
/// and what stays; and the box of what is taken (none when nothing is).
pub fn split(src: &Raster, selection: Option<&Selection>) -> (Raster, Raster, Option<[f32; 4]>) {
    let Some(sel) = selection else {
        // all of it, what lies off the canvas too
        let b = src.whole_bounds();
        let bounds = (!b.is_empty()).then_some([b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32]);
        return (src.clone(), Raster::new(src.width(), src.height()), bounds);
    };
    let mut taken = Raster::new(src.width(), src.height());
    let mut rest = src.clone();
    let mut bounds = IRect::EMPTY;
    let at: Vec<(u32, u32)> = src.tiles_in(sel.bounds()).filter(|(tx, ty)| src.tile(*tx, *ty).is_some()).collect();
    let parts = crate::par::map(&at, |(tx, ty)| split_tile(src.tile(*tx, *ty)?, &sel.tile(*tx, *ty)?));
    for ((tx, ty), part) in at.into_iter().zip(parts) {
        let Some((on, off, b)) = part else { continue };
        taken.set_tile(tx, ty, Some(Arc::new(on)));
        rest.set_tile(tx, ty, Some(Arc::new(off)));
        let (left, top) = ((tx * TILE) as i32, (ty * TILE) as i32);
        bounds = bounds.union(IRect::new(b.x0 + left, b.y0 + top, b.x1 + left, b.y1 + top));
    }
    rest.drop_clear_tiles();
    let b = (!bounds.is_empty()).then_some([bounds.x0 as f32, bounds.y0 as f32, bounds.x1 as f32, bounds.y1 as f32]);
    (taken, rest, b)
}

/// What [`split`] takes of one tile (`chosen` says how much of each pixel), what stays of it, and the
/// box of what is taken in it; none when nothing is.
fn split_tile(tile: &Tile, chosen: &[u8]) -> Option<(Tile, Tile, IRect)> {
    let (mut on, mut off) = (Tile::transparent(), Tile { px: tile.px.clone(), version: next_version() });
    let mut bounds = IRect::EMPTY;
    let pixels = on.px.as_chunks_mut::<4>().0.iter_mut().zip(off.px.as_chunks_mut::<4>().0);
    for (i, ((on, off), k)) in pixels.zip(chosen).enumerate() {
        if *k == 0 || off[3] == 0 {
            continue;
        }
        *on = off.map(|v| ((u32::from(v) * u32::from(*k) + 127) / 255) as u8);
        for (off, on) in off.iter_mut().zip(&*on) {
            *off -= *on;
        }
        let (x, y) = ((i as u32 % TILE) as i32, (i as u32 / TILE) as i32);
        bounds = bounds.union(IRect::new(x, y, x + 1, y + 1));
    }
    (!bounds.is_empty()).then_some((on, off, bounds))
}

/// Where a placed picture is worked out: (x0, y0, x1, y1).
pub(crate) type Area = (i32, i32, i32, i32);

/// The canvas `r` covers; or, for a transform kept (`whole`), its size on every side of it too, so
/// that what is placed past the edges is kept there.
pub(crate) fn area(r: &Raster, whole: bool) -> Area {
    let (w, h) = (r.width() as i32, r.height() as i32);
    if whole { (-w, -h, 2 * w, 2 * h) } else { (0, 0, w, h) }
}

/// `taken` placed by `p` and laid over `rest` (both the canvas's size).
pub fn place(taken: &Raster, rest: &Raster, p: &Placement, interp: Interp) -> Raster {
    place_in(taken, rest, p, interp, false)
}

/// As [`place`]; with `whole`, what lands off the canvas is kept there.
pub fn place_in(taken: &Raster, rest: &Raster, p: &Placement, interp: Interp, whole: bool) -> Raster {
    let Some(inv) = p.projective().and_then(|h| h.inverse()) else { return rest.clone() };
    let Some((x0, y0, x1, y1)) = around(&p.corners()) else { return rest.clone() };
    let reach = (x0.saturating_sub(2), y0.saturating_sub(2), x1.saturating_add(2), y1.saturating_add(2));
    let src = Grid::of(taken, p.from);
    // moved by whole pixels alone: each comes over as it is
    let steps = (p.quad.is_none() && p.scale == (1.0, 1.0) && p.angle == 0.0)
        .then_some(p.offset)
        .filter(|o| o.x.fract() == 0.0 && o.y.fract() == 0.0 && o.x.abs() < 1e6 && o.y.abs() < 1e6)
        .map(|o| (o.x as i32, o.y as i32));
    lay(rest, area(rest, whole), &[reach], |part, _, put| {
        // (past the horizon of a shape pulled inside out the picture would show again)
        let (left, top, right, foot) = clip(part, reach);
        if let Some((dx, dy)) = steps {
            if !src.empty((left - dx, top - dy, right - dx, foot - dy)) {
                for (x, y) in (top..foot).flat_map(|y| (left..right).map(move |x| (x, y))) {
                    put(x, y, src.at(x - dx, y - dy));
                }
            }
            return;
        }
        // nothing where this tile comes from
        if inv.reach((left, top, right, foot)).is_some_and(|r| src.empty(r)) {
            return;
        }
        for (x, y) in (top..foot).flat_map(|y| (left..right).map(move |x| (x, y))) {
            let s = if interp == Interp::Average {
                // the pixel's footprint on the picture: the box round its corners mapped back
                let (mut u0, mut v0, mut u1, mut v1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for (cx, cy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let Some(q) = inv.apply(Vec2::new(x as f32 + cx, y as f32 + cy)) else { continue };
                    (u0, v0, u1, v1) = (u0.min(q.x), v0.min(q.y), u1.max(q.x), v1.max(q.y));
                }
                src.area_mean(u0, v0, u1, v1)
            } else {
                let Some(q) = inv.apply(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)) else { continue };
                src.sample(q.x - 0.5, q.y - 0.5, interp)
            };
            put(x, y, s);
        }
    })
}

/// The whole pixels round `points` (none when one is no number).
pub(crate) fn around(points: &[Vec2]) -> Option<Area> {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for c in points {
        x0 = x0.min(c.x);
        y0 = y0.min(c.y);
        x1 = x1.max(c.x);
        y1 = y1.max(c.y);
    }
    let all = x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite();
    all.then(|| (x0.floor() as i32, y0.floor() as i32, x1.ceil() as i32, y1.ceil() as i32))
}

/// What of `a` lies in `b`.
fn clip(a: Area, b: Area) -> Area {
    (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3))
}

/// Lays pixels over `rest`, each tile (`within` alone) worked out on its own, several at once: `one`
/// gets the part to fill, which of `boxes` reach it (in their order) and what puts a premultiplied
/// colour (0..255) on a pixel, called once a pixel at most. Only the tiles the boxes reach are looked
/// at, and only those something is put on change.
pub(crate) fn lay(
    rest: &Raster,
    within: Area,
    boxes: &[Area],
    one: impl Fn(Area, &[usize], &mut dyn FnMut(i32, i32, [f32; 4])) + Sync,
) -> Raster {
    let side = TILE as i32;
    let mut tiles: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    for (i, b) in boxes.iter().enumerate() {
        let b = clip(*b, within);
        if b.0 >= b.2 || b.1 >= b.3 {
            continue;
        }
        for ty in b.1.div_euclid(side)..=(b.3 - 1).div_euclid(side) {
            for tx in b.0.div_euclid(side)..=(b.2 - 1).div_euclid(side) {
                tiles.entry((ty, tx)).or_default().push(i);
            }
        }
    }
    let tiles: Vec<_> = tiles.into_iter().collect();
    let made = crate::par::map(&tiles, |((ty, tx), here)| {
        let (left, top) = (tx * side, ty * side);
        let under = rest.tile_at(*tx, *ty);
        let mut new: Vec<Option<[u8; 4]>> = Vec::new();
        one(clip((left, top, left + side, top + side), within), here, &mut |x, y, s| {
            let a = s[3].clamp(0.0, 255.0);
            if a < 0.5 {
                return;
            }
            let i = ((y - top) * side + x - left) as usize;
            let src = [s[0].clamp(0.0, a), s[1].clamp(0.0, a), s[2].clamp(0.0, a), a].map(|v| v / 255.0);
            let was = under.as_ref().and_then(|t| t.px.as_chunks::<4>().0.get(i)).copied().unwrap_or([0; 4]);
            let was = was.map(|v| f32::from(v) / 255.0);
            let k = 1.0 - src[3];
            let over =
                [0, 1, 2, 3].map(|i| src.get(i).copied().unwrap_or(0.0) + was.get(i).copied().unwrap_or(0.0) * k);
            if new.is_empty() {
                new.resize((side * side) as usize, None);
            }
            if let Some(n) = new.get_mut(i) {
                *n = Some(over.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
            }
        });
        new
    });
    let mut out = rest.clone();
    let (w, h) = (rest.width() as i32, rest.height() as i32);
    for (((ty, tx), _), new) in tiles.iter().zip(made) {
        let (left, top) = (tx * side, ty * side);
        let inside = left >= 0 && top >= 0 && left + side <= w && top + side <= h;
        if inside && !new.is_empty() {
            let Some(tile) = out.tile_mut(*tx as u32, *ty as u32) else { continue };
            for (p, n) in tile.px.as_chunks_mut::<4>().0.iter_mut().zip(new) {
                *p = n.unwrap_or(*p);
            }
            continue;
        }
        for (i, n) in new.iter().enumerate() {
            if let Some(n) = n {
                out.set_pixel_at(left + i as i32 % side, top + i as i32 / side, *n);
            }
        }
    }
    out.drop_clear_tiles();
    out
}

/// A mesh over the box (Mesh Transformation, as measured: 4 × 4 points at first): its points row
/// by row, where they are now. The picture follows a smooth curve through the points (moving one
/// bends the cells round it a little, as measured), not straight cells.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub cols: usize,
    pub rows: usize,
    pub points: Vec<Vec2>,
}

/// The most points a mesh has across or down.
pub const MAX_MESH: usize = 30;

impl Mesh {
    /// `cols` × `rows` points spread evenly over box `from`.
    pub fn new(from: [f32; 4], cols: usize, rows: usize) -> Mesh {
        let (cols, rows) = (cols.clamp(2, MAX_MESH), rows.clamp(2, MAX_MESH));
        let [x0, y0, x1, y1] = from;
        let points = (0..rows)
            .flat_map(|r| {
                (0..cols).map(move |c| {
                    Vec2::new(
                        x0 + (x1 - x0) * c as f32 / (cols - 1) as f32,
                        y0 + (y1 - y0) * r as f32 / (rows - 1) as f32,
                    )
                })
            })
            .collect();
        Mesh { cols, rows, points }
    }

    /// Point (`c`, `r`) of the grid within its edges.
    fn get(&self, c: isize, r: isize) -> Vec2 {
        let (cols, rows) = (self.cols as isize, self.rows as isize);
        self.points.get((r.clamp(0, rows - 1) * cols + c.clamp(0, cols - 1)) as usize).copied().unwrap_or(Vec2::ZERO)
    }

    /// Point (`c`, `r`); past an edge, carried on in a straight line from the last two.
    fn at(&self, c: isize, r: isize) -> Vec2 {
        let (cols, rows) = (self.cols as isize, self.rows as isize);
        let cc = c.clamp(0, cols - 1);
        let rr = r.clamp(0, rows - 1);
        let mut p = self.get(cc, rr);
        if c < 0 {
            p = p + (self.get(0, rr) - self.get(1, rr)) * (-c) as f32;
        } else if c >= cols {
            p = p + (self.get(cols - 1, rr) - self.get(cols - 2, rr)) * (c - cols + 1) as f32;
        }
        if r < 0 {
            p = p + (self.get(cc, 0) - self.get(cc, 1)) * (-r) as f32;
        } else if r >= rows {
            p = p + (self.get(cc, rows - 1) - self.get(cc, rows - 2)) * (r - rows + 1) as f32;
        }
        p
    }

    /// Where box point (`u`, `v`) (0..1 across and down) goes.
    pub fn map(&self, u: f32, v: f32) -> Vec2 {
        let gu = u.clamp(0.0, 1.0) * (self.cols - 1) as f32;
        let gv = v.clamp(0.0, 1.0) * (self.rows - 1) as f32;
        let i = (gu.floor() as isize).min(self.cols as isize - 2);
        let j = (gv.floor() as isize).min(self.rows as isize - 2);
        let (t, s) = (gu - i as f32, gv - j as f32);
        let across = |r: isize| catmull(self.at(i - 1, r), self.at(i, r), self.at(i + 1, r), self.at(i + 2, r), t);
        catmull(across(j - 1), across(j), across(j + 1), across(j + 2), s)
    }

    /// Whether every point is where it started on box `from`.
    pub fn is_identity(&self, from: [f32; 4]) -> bool {
        let start = Mesh::new(from, self.cols, self.rows);
        self.points.iter().zip(&start.points).all(|(a, b)| a.distance(*b) < 1e-3)
    }
}

/// The Catmull-Rom curve through `b` and `c` (with `a` and `d` beside them) at `t`.
fn catmull(a: Vec2, b: Vec2, c: Vec2, d: Vec2, t: f32) -> Vec2 {
    let (t2, t3) = (t * t, t * t * t);
    let wa = -0.5 * t3 + t2 - 0.5 * t;
    let wb = 1.5 * t3 - 2.5 * t2 + 1.0;
    let wc = -1.5 * t3 + 2.0 * t2 + 0.5 * t;
    let wd = 0.5 * t3 - 0.5 * t2;
    a * wa + b * wb + c * wc + d * wd
}

/// Where `p` lies in the quad `q` (corners top left, top right, bottom right, bottom left) as a
/// bilinear blend (u across, v down), if it lies in it.
fn inside_bilinear(p: Vec2, q: [Vec2; 4]) -> Option<(f32, f32)> {
    let [a, b, c, d] = q;
    let cross = |x: Vec2, y: Vec2| x.x * y.y - x.y * y.x;
    let (e, f, g, h) = (b - a, d - a, a - b + c - d, p - a);
    let (k2, k1, k0) = (cross(g, f), cross(e, f) + cross(h, g), cross(h, e));
    let v = if k2.abs() < 1e-6 {
        if k1.abs() < 1e-9 {
            return None;
        }
        -k0 / k1
    } else {
        let w = k1 * k1 - 4.0 * k0 * k2;
        if w < 0.0 {
            return None;
        }
        let w = w.sqrt();
        let (v1, v2) = ((-k1 - w) / (2.0 * k2), (-k1 + w) / (2.0 * k2));
        if (-1e-4..=1.0 + 1e-4).contains(&v1) { v1 } else { v2 }
    };
    let (dx, dy) = (e.x + g.x * v, e.y + g.y * v);
    let u = if dx.abs() >= dy.abs() { (h.x - f.x * v) / dx } else { (h.y - f.y * v) / dy };
    let ok = |x: f32| (-1e-4..=1.0 + 1e-4).contains(&x);
    (u.is_finite() && v.is_finite() && ok(u) && ok(v)).then_some((u.clamp(0.0, 1.0), v.clamp(0.0, 1.0)))
}

/// `taken` (inside box `from`) bent by `mesh` and laid over `rest`: each cell cut into small quads
/// followed one by one.
pub fn place_mesh(taken: &Raster, rest: &Raster, from: [f32; 4], mesh: &Mesh, interp: Interp) -> Raster {
    place_mesh_in(taken, rest, from, mesh, interp, false)
}

/// As [`place_mesh`]; with `whole`, what lands off the canvas is kept there.
pub fn place_mesh_in(
    taken: &Raster,
    rest: &Raster,
    from: [f32; 4],
    mesh: &Mesh,
    interp: Interp,
    whole: bool,
) -> Raster {
    const SPLIT: usize = 8;
    let (nu, nv) = ((mesh.cols - 1) * SPLIT, (mesh.rows - 1) * SPLIT);
    let fine: Vec<Vec2> = (0..=nv)
        .flat_map(|b| (0..=nu).map(move |a| (a, b)))
        .map(|(a, b)| mesh.map(a as f32 / nu as f32, b as f32 / nv as f32))
        .collect();
    let at = |a: usize, b: usize| fine.get(b * (nu + 1) + a).copied().unwrap_or(Vec2::ZERO);
    let src = Grid::of(taken, from);
    let [x0, y0, x1, y1] = from;
    let use_interp = if interp == Interp::Average { Interp::Bicubic } else { interp };
    let quad = |i: usize| {
        let (a, b) = (i % nu, i / nu);
        [at(a, b), at(a + 1, b), at(a + 1, b + 1), at(a, b + 1)]
    };
    let boxes: Vec<Area> = (0..nu * nv).map(|i| reached(&quad(i))).collect();
    lay(rest, area(rest, whole), &boxes, |part, cells, put| {
        let mut done = Done::new(part);
        for i in cells {
            let (a, b, q) = (i % nu, i / nu, quad(*i));
            done.each_left(boxes.get(*i).copied().unwrap_or(part), |x, y| {
                let Some((u, v)) = inside_bilinear(Vec2::new(x as f32 + 0.5, y as f32 + 0.5), q) else {
                    return false;
                };
                let (su, sv) = ((a as f32 + u) / nu as f32, (b as f32 + v) / nv as f32);
                put(x, y, src.sample(x0 + (x1 - x0) * su - 0.5, y0 + (y1 - y0) * sv - 0.5, use_interp));
                true
            });
        }
    })
}

/// The pixels a cell with corners `points` may reach (none when one is no number).
pub(crate) fn reached(points: &[Vec2]) -> Area {
    around(points).map_or((0, 0, 0, 0), |(x0, y0, x1, y1)| (x0, y0, x1.saturating_add(1), y1.saturating_add(1)))
}

/// Which pixels of a tile's part a cell has taken: the first to reach one keeps it.
pub(crate) struct Done {
    part: Area,
    taken: Vec<bool>,
}

impl Done {
    pub(crate) fn new(part: Area) -> Done {
        Done { part, taken: vec![false; ((part.2 - part.0) * (part.3 - part.1)) as usize] }
    }

    /// `f` for each pixel of `within` none has taken; those it says yes to are.
    pub(crate) fn each_left(&mut self, within: Area, mut f: impl FnMut(i32, i32) -> bool) {
        let p = self.part;
        for y in within.1.max(p.1)..within.3.min(p.3) {
            for x in within.0.max(p.0)..within.2.min(p.2) {
                let i = ((y - p.1) * (p.2 - p.0) + x - p.0) as usize;
                if let Some(t) = self.taken.get_mut(i)
                    && !*t
                {
                    *t = f(x, y);
                }
            }
        }
    }
}

/// The taken pixels inside their box (premultiplied), its tiles shared with the picture.
struct Grid {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    /// The first tile's column and row, and how many there are across.
    first: (i32, i32),
    cols: i32,
    tiles: Vec<Option<Arc<Tile>>>,
}

impl Grid {
    fn of(r: &Raster, from: [f32; 4]) -> Grid {
        let side = TILE as i32;
        let (x0, y0) = (from[0].floor() as i32, from[1].floor() as i32);
        let (x1, y1) = (from[2].ceil() as i32, from[3].ceil() as i32);
        let (w, h) = (x1.saturating_sub(x0).max(0), y1.saturating_sub(y0).max(0));
        let first = (x0.div_euclid(side), y0.div_euclid(side));
        let (cols, rows) = if w > 0 && h > 0 {
            ((x1 - 1).div_euclid(side) - first.0 + 1, (y1 - 1).div_euclid(side) - first.1 + 1)
        } else {
            (0, 0)
        };
        let at = (0..rows).flat_map(|r| (0..cols).map(move |c| (c, r)));
        let tiles = at.map(|(tx, ty)| r.tile_at(first.0 + tx, first.1 + ty)).collect();
        Grid { x0, y0, w, h, first, cols, tiles }
    }

    fn at(&self, x: i32, y: i32) -> [f32; 4] {
        let (u, v) = (x.wrapping_sub(self.x0), y.wrapping_sub(self.y0));
        if u < 0 || v < 0 || u >= self.w || v >= self.h {
            return [0.0; 4];
        }
        let side = TILE as i32;
        let (tx, ty) = (x.div_euclid(side) - self.first.0, y.div_euclid(side) - self.first.1);
        let tile = self.tiles.get((ty * self.cols + tx) as usize).and_then(Option::as_ref);
        let i = (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize;
        tile.and_then(|t| t.px.as_chunks::<4>().0.get(i)).map_or([0.0; 4], |p| p.map(f32::from))
    }

    /// Whether nothing is painted in or right round (what a sample at its edge reads) `part`.
    fn empty(&self, part: Area) -> bool {
        let side = TILE as i32;
        let (x0, y0) = (part.0.saturating_sub(4).max(self.x0), part.1.saturating_sub(4).max(self.y0));
        let (x1, y1) = (part.2.saturating_add(4).min(self.x0 + self.w), part.3.saturating_add(4).min(self.y0 + self.h));
        if x0 >= x1 || y0 >= y1 {
            return true;
        }
        let (c0, c1) = (x0.div_euclid(side) - self.first.0, (x1 - 1).div_euclid(side) - self.first.0);
        let (r0, r1) = (y0.div_euclid(side) - self.first.1, (y1 - 1).div_euclid(side) - self.first.1);
        (r0..=r1)
            .flat_map(|r| (c0..=c1).map(move |c| (c, r)))
            .all(|(c, r)| self.tiles.get((r * self.cols + c) as usize).is_none_or(Option::is_none))
    }

    /// The mean over the box from (`u0`, `v0`) to (`u1`, `v1`) (pixels span whole numbers to the
    /// next), each pixel weighed by the part of it inside; clear outside the taken box.
    fn area_mean(&self, u0: f32, v0: f32, u1: f32, v1: f32) -> [f32; 4] {
        let size = (u1 - u0) * (v1 - v0);
        if !(size.is_finite() && size > 1e-9) {
            return [0.0; 4];
        }
        let mut out = [0.0; 4];
        let (ix0, ix1) = ((u0.floor() as i32).max(self.x0), (u1.ceil() as i32).min(self.x0 + self.w));
        let (iy0, iy1) = ((v0.floor() as i32).max(self.y0), (v1.ceil() as i32).min(self.y0 + self.h));
        for iy in iy0..iy1 {
            let ky = (v1.min(iy as f32 + 1.0) - v0.max(iy as f32)).max(0.0);
            for ix in ix0..ix1 {
                let k = ky * (u1.min(ix as f32 + 1.0) - u0.max(ix as f32)).max(0.0);
                if k > 0.0 {
                    for (o, c) in out.iter_mut().zip(self.at(ix, iy)) {
                        *o += c * k;
                    }
                }
            }
        }
        out.map(|v| v / size)
    }

    /// The value at (x, y), pixel centres at whole numbers; clear outside the box.
    fn sample(&self, x: f32, y: f32, interp: Interp) -> [f32; 4] {
        if !(x.is_finite() && y.is_finite()) {
            return [0.0; 4];
        }
        match interp {
            Interp::Nearest => self.at(x.round() as i32, y.round() as i32),
            Interp::Bilinear => {
                let (fx, fy) = (x.floor(), y.floor());
                let (tx, ty) = (x - fx, y - fy);
                let (ix, iy) = (fx as i32, fy as i32);
                let mut out = [0.0; 4];
                for (dx, dy, k) in
                    [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)]
                {
                    for (o, v) in out.iter_mut().zip(self.at(ix + dx, iy + dy)) {
                        *o += v * k;
                    }
                }
                out
            }
            Interp::Bicubic | Interp::Average => {
                // (Average reaches here only from the mesh, which samples points)
                let (fx, fy) = (x.floor(), y.floor());
                let (tx, ty) = (x - fx, y - fy);
                let (ix, iy) = (fx as i32, fy as i32);
                let wx = cubic_weights(tx);
                let wy = cubic_weights(ty);
                let mut out = [0.0; 4];
                for (j, ky) in wy.iter().enumerate() {
                    for (i, kx) in wx.iter().enumerate() {
                        let v = self.at(ix + i as i32 - 1, iy + j as i32 - 1);
                        for (o, c) in out.iter_mut().zip(v) {
                            *o += c * kx * ky;
                        }
                    }
                }
                out
            }
        }
    }
}

/// Cubic convolution weights (the kernel's a = −1, measured: a lone black pixel on white
/// enlarged twice reads 53, 188 and 233 a quarter and three quarters of a pixel off) for the four
/// pixels round a point `t` (0..1) past the second.
fn cubic_weights(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [-t3 + 2.0 * t2 - t, t3 - 2.0 * t2 + 1.0, -t3 + t2 + t, t3 - t2]
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- one pixel after another over the whole box, as it was: what the tiles are checked against ----

    fn place_in_singly(taken: &Raster, rest: &Raster, p: &Placement, interp: Interp, whole: bool) -> Raster {
        let mut out = rest.clone();
        let Some(inv) = p.projective().and_then(|h| h.inverse()) else { return out };
        let (left, top, right, foot) = area(rest, whole);
        let corners = p.corners();
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for c in corners {
            x0 = x0.min(c.x);
            y0 = y0.min(c.y);
            x1 = x1.max(c.x);
            y1 = y1.max(c.y);
        }
        if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
            return out;
        }
        let src = Grid::of(taken, p.from);
        for y in (y0.floor() as i32).saturating_sub(2).max(top)..((y1.ceil() as i32).saturating_add(2).min(foot)) {
            for x in (x0.floor() as i32).saturating_sub(2).max(left)..((x1.ceil() as i32).saturating_add(2).min(right))
            {
                let s = if interp == Interp::Average {
                    // the pixel's footprint on the picture: the box round its corners mapped back
                    let (mut u0, mut v0, mut u1, mut v1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                    for (cx, cy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                        let Some(q) = inv.apply(Vec2::new(x as f32 + cx, y as f32 + cy)) else { continue };
                        (u0, v0, u1, v1) = (u0.min(q.x), v0.min(q.y), u1.max(q.x), v1.max(q.y));
                    }
                    src.area_mean(u0, v0, u1, v1)
                } else {
                    let Some(q) = inv.apply(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)) else { continue };
                    src.sample(q.x - 0.5, q.y - 0.5, interp)
                };
                let a = s[3].clamp(0.0, 255.0);
                if a < 0.5 {
                    continue;
                }
                let src_px = [s[0].clamp(0.0, a), s[1].clamp(0.0, a), s[2].clamp(0.0, a), a].map(|v| v / 255.0);
                let was = out.pixel_at(x, y).map(|v| f32::from(v) / 255.0);
                let k = 1.0 - src_px[3];
                let over = [0, 1, 2, 3]
                    .map(|i| src_px.get(i).copied().unwrap_or(0.0) + was.get(i).copied().unwrap_or(0.0) * k);
                out.set_pixel_at(x, y, over.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
            }
        }
        out.drop_clear_tiles();
        out
    }

    fn place_mesh_in_singly(
        taken: &Raster,
        rest: &Raster,
        from: [f32; 4],
        mesh: &Mesh,
        interp: Interp,
        whole: bool,
    ) -> Raster {
        const SPLIT: usize = 8;
        let mut out = rest.clone();
        let (left, top, right, foot) = area(rest, whole);
        let (nu, nv) = ((mesh.cols - 1) * SPLIT, (mesh.rows - 1) * SPLIT);
        let fine: Vec<Vec2> = (0..=nv)
            .flat_map(|b| (0..=nu).map(move |a| (a, b)))
            .map(|(a, b)| mesh.map(a as f32 / nu as f32, b as f32 / nv as f32))
            .collect();
        let at = |a: usize, b: usize| fine.get(b * (nu + 1) + a).copied().unwrap_or(Vec2::ZERO);
        let src = Grid::of(taken, from);
        let [x0, y0, x1, y1] = from;
        let mut done = std::collections::HashSet::new();
        let use_interp = if interp == Interp::Average { Interp::Bicubic } else { interp };
        for b in 0..nv {
            for a in 0..nu {
                let q = [at(a, b), at(a + 1, b), at(a + 1, b + 1), at(a, b + 1)];
                let (mut lx, mut ly, mut hx, mut hy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for c in q {
                    lx = lx.min(c.x);
                    ly = ly.min(c.y);
                    hx = hx.max(c.x);
                    hy = hy.max(c.y);
                }
                if !(lx.is_finite() && ly.is_finite() && hx.is_finite() && hy.is_finite()) {
                    continue;
                }
                for y in (ly.floor() as i32).max(top)..((hy.ceil() as i32).saturating_add(1).min(foot)) {
                    for x in (lx.floor() as i32).max(left)..((hx.ceil() as i32).saturating_add(1).min(right)) {
                        if done.contains(&(x, y)) {
                            continue;
                        }
                        let Some((u, v)) = inside_bilinear(Vec2::new(x as f32 + 0.5, y as f32 + 0.5), q) else {
                            continue;
                        };
                        done.insert((x, y));
                        let (su, sv) = ((a as f32 + u) / nu as f32, (b as f32 + v) / nv as f32);
                        let s = src.sample(x0 + (x1 - x0) * su - 0.5, y0 + (y1 - y0) * sv - 0.5, use_interp);
                        let alpha = s[3].clamp(0.0, 255.0);
                        if alpha < 0.5 {
                            continue;
                        }
                        let src_px = [s[0].clamp(0.0, alpha), s[1].clamp(0.0, alpha), s[2].clamp(0.0, alpha), alpha]
                            .map(|v| v / 255.0);
                        let was = out.pixel_at(x, y).map(|v| f32::from(v) / 255.0);
                        let k = 1.0 - src_px[3];
                        let over = [0, 1, 2, 3]
                            .map(|i| src_px.get(i).copied().unwrap_or(0.0) + was.get(i).copied().unwrap_or(0.0) * k);
                        out.set_pixel_at(x, y, over.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
                    }
                }
            }
        }
        out.drop_clear_tiles();
        out
    }

    #[test]
    fn a_placement_worked_out_by_the_tile_is_the_one_worked_out_pixel_by_pixel() {
        let (w, h) = (300, 230);
        let mut taken = Raster::new(w, h);
        let mut rest = Raster::new(w, h);
        for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
            if (x as i32 - 90).pow(2) + (y as i32 - 80).pow(2) < 60 * 60 || (x > 250 && y > 200) {
                let a = 40 + (x * 7 + y * 3) % 216;
                taken.set_pixel(x, y, [(a / 2) as u8, (a * (x % 5) / 4) as u8, a as u8, a as u8]);
            }
            if y % 90 < 20 {
                rest.set_pixel(x, y, [0, (y % 90) as u8 * 5, 90, 128 + (x % 128) as u8]);
            }
        }
        // (some of it off the canvas's edge)
        let taken = taken.shifted(-45, -30);
        let b = taken.whole_bounds();
        let from = [b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32];
        let p = Placement::new(from);
        let quad = |c: [(f32, f32); 4]| Some(c.map(|(x, y)| Vec2::new(x, y)));
        let all = [
            Placement { offset: Vec2::new(37.0, -12.0), ..p },
            Placement { offset: Vec2::new(-200.0, 140.0), ..p },
            Placement { offset: Vec2::new(3.5, 0.25), ..p },
            Placement { scale: (1.7, 0.6), angle: 33.0, offset: Vec2::new(60.0, 10.0), ..p },
            Placement { scale: (-0.3, 0.2), ..p },
            Placement { quad: quad([(10.0, 20.0), (250.0, 60.0), (190.0, 210.0), (30.0, 150.0)]), ..p },
            Placement { quad: quad([(10.0, 20.0), (400.0, -60.0), (190.0, 100.0), (-90.0, 350.0)]), ..p },
        ];
        for p in &all {
            for interp in [Interp::Nearest, Interp::Bilinear, Interp::Bicubic, Interp::Average] {
                for whole in [false, true] {
                    let (a, b) =
                        (place_in(&taken, &rest, p, interp, whole), place_in_singly(&taken, &rest, p, interp, whole));
                    assert!(a == b, "{p:?} {interp:?} {whole}");
                }
            }
        }
        let mut m = Mesh::new(from, 4, 4);
        m.points[5] = m.points[5] + Vec2::new(40.0, 25.0);
        m.points[15] = m.points[15] + Vec2::new(-90.0, 60.0);
        for interp in [Interp::Nearest, Interp::Bilinear, Interp::Bicubic] {
            for whole in [false, true] {
                let a = place_mesh_in(&taken, &rest, from, &m, interp, whole);
                assert!(a == place_mesh_in_singly(&taken, &rest, from, &m, interp, whole), "{interp:?} {whole}");
            }
        }
    }

    #[test]
    fn a_moved_picture_changes_only_the_tiles_it_comes_to() {
        // two specks far apart on a big canvas, over a picture that covers it
        let mut taken = Raster::new(4000, 4000);
        taken.set_pixel(100, 100, [255; 4]);
        taken.set_pixel(3900, 3900, [255; 4]);
        let mut rest = Raster::new(4000, 4000);
        for (tx, ty) in rest.tiles_in(rest.bounds()).collect::<Vec<_>>() {
            rest.tile_mut(tx, ty).unwrap().px.fill(77);
        }
        let from = [100.0, 100.0, 3901.0, 3901.0];
        for p in [
            Placement { offset: Vec2::new(30.0, 0.0), ..Placement::new(from) },
            Placement { scale: (0.9, 0.9), angle: 5.0, ..Placement::new(from) },
        ] {
            let out = place(&taken, &rest, &p, Interp::Bicubic);
            let changed =
                out.tiles_in(out.bounds()).filter(|t| out.tile_version(t.0, t.1) != rest.tile_version(t.0, t.1));
            let n = changed.count();
            assert!((2..=8).contains(&n), "{n} tiles changed");
        }
    }

    fn boxed() -> Raster {
        let mut r = Raster::new(100, 80);
        for y in 20..40 {
            for x in 10..30 {
                r.set_pixel(x, y, [200, 20, 20, 255]);
            }
        }
        r
    }

    #[test]
    fn a_layer_scales_turns_and_flips_about_its_box() {
        let r = boxed();
        let (taken, rest, b) = split(&r, None);
        let from = b.expect("drawn");
        assert_eq!(from, [10.0, 20.0, 30.0, 40.0]);
        assert!(rest.is_clear());
        // the same placement leaves it as it was
        let same = place(&taken, &rest, &Placement::new(from), Interp::Nearest);
        assert_eq!(same.painted_bounds(), IRect::new(10, 20, 30, 40));
        // twice across about the middle (20): 0 … 40
        let wide = Placement { scale: (2.0, 1.0), ..Placement::new(from) };
        let out = place(&taken, &rest, &wide, Interp::Nearest);
        assert_eq!(out.painted_bounds(), IRect::new(0, 20, 40, 40));
        // a quarter turn clockwise: 20 tall, 20 wide about (20, 30)
        let turned = Placement { angle: 90.0, ..Placement::new(from) };
        let c = turned.corners();
        assert!((c[0].x - 30.0).abs() < 1e-3 && (c[0].y - 20.0).abs() < 1e-3, "{c:?}");
        // mirrored: the colours land the other way round, the box the same
        let mut half = boxed();
        for y in 20..40 {
            for x in 20..30 {
                half.set_pixel(x, y, [20, 20, 200, 255]);
            }
        }
        let (t2, r2, b2) = split(&half, None);
        let flip = Placement { scale: (-1.0, 1.0), ..Placement::new(b2.expect("drawn")) };
        let out = place(&t2, &r2, &flip, Interp::Nearest);
        assert_eq!((out.pixel(12, 25)[2], out.pixel(27, 25)[0]), (200, 200));
        // moved
        let moved = Placement { offset: Vec2::new(5.0, 3.0), ..Placement::new(from) };
        assert_eq!(place(&taken, &rest, &moved, Interp::Bicubic).painted_bounds(), IRect::new(15, 23, 35, 43));
    }

    /// [`split`] as it was, a pixel at a time.
    fn split_singly(src: &Raster, sel: &Selection) -> (Raster, Raster, Option<[f32; 4]>) {
        let (mut taken, mut rest) = (Raster::new(src.width(), src.height()), src.clone());
        let mut b = IRect::EMPTY;
        for (x, y) in (0..src.height()).flat_map(|y| (0..src.width()).map(move |x| (x, y))) {
            let (k, p) = (u32::from(sel.at(x as i32, y as i32)), src.pixel(x, y));
            if k == 0 || p[3] == 0 {
                continue;
            }
            let part = |v: u8| ((u32::from(v) * k + 127) / 255) as u8;
            taken.set_pixel(x, y, p.map(part));
            rest.set_pixel(x, y, p.map(|v| v - part(v)));
            b = b.union(IRect::new(x as i32, y as i32, x as i32 + 1, y as i32 + 1));
        }
        rest.drop_clear_tiles();
        let b = (!b.is_empty()).then_some([b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32]);
        (taken, rest, b)
    }

    #[test]
    fn a_selections_part_is_taken_by_the_tile_and_is_what_it_was_pixel_by_pixel() {
        let (w, h) = (200, 150);
        let mut src = Raster::new(w, h);
        for (x, y) in (0..h).flat_map(|y| (60..w).map(move |x| (x, y))).filter(|(x, y)| (x * y) % 5 > 0) {
            let a = ((x * 7 + y * 3) % 256) as u8;
            src.set_pixel(x, y, [a / 2, a, a / 3, a]);
        }
        src.set_pixel_at(-5, 10, [9, 9, 9, 255]);
        let v = Vec2::new;
        for sel in [
            Selection::ellipse(w, h, v(50.3, 20.7), v(150.2, 140.1), true),
            Selection::all(w, h),
            Selection::none(w, h),
            Selection::rectangle(w, h, v(0.0, 0.0), v(50.0, 150.0), false),
            // a canvas of another size
            Selection::all(90, 70),
        ] {
            let was = split_singly(&src, &sel);
            let before = crate::raster::SINGLY.with(std::cell::Cell::get);
            let now = split(&src, Some(&sel));
            assert_eq!(crate::raster::SINGLY.with(std::cell::Cell::get), before, "no pixel one by one");
            assert!(now == was, "{:?} for {:?}", now.2, was.2);
        }
    }

    #[test]
    fn a_selection_takes_only_its_part() {
        let r = boxed();
        let mut cover = vec![0u8; 100 * 80];
        for y in 0..80 {
            for x in 0..20 {
                cover[y * 100 + x] = 255;
            }
        }
        let sel = Selection::from_cover(100, 80, cover).unwrap();
        let (taken, rest, b) = split(&r, Some(&sel));
        assert_eq!(b, Some([10.0, 20.0, 20.0, 40.0]));
        assert_eq!((rest.pixel(15, 25)[3], rest.pixel(25, 25)[3]), (0, 255));
        assert_eq!(taken.pixel(15, 25), [200, 20, 20, 255]);
        let p = Placement { offset: Vec2::new(0.0, 30.0), ..Placement::new([10.0, 20.0, 20.0, 40.0]) };
        let out = place(&taken, &rest, &p, Interp::Bilinear);
        assert_eq!((out.pixel(15, 55)[3], out.pixel(15, 25)[3], out.pixel(25, 25)[3]), (255, 0, 255));
        // bicubic and averaged sampling keep a flat colour flat
        let half = Placement { scale: (0.5, 0.5), ..Placement::new([10.0, 20.0, 20.0, 40.0]) };
        let small = place(&taken, &rest, &half, Interp::Average);
        assert_eq!(small.pixel(15, 30), [200, 20, 20, 255]);
    }

    #[test]
    fn average_is_an_area_mean_and_bicubic_a_sharp_cubic() {
        let resample = |r: &Raster, w: u32, h: u32, interp: Interp| {
            let mut p = Placement::new([0.0, 0.0, r.width() as f32, r.height() as f32]);
            let (w_, h_) = (w as f32, h as f32);
            p.quad = Some([Vec2::new(0.0, 0.0), Vec2::new(w_, 0.0), Vec2::new(w_, h_), Vec2::new(0.0, h_)]);
            place(r, &Raster::new(w, h), &p, interp)
        };
        // a 1 px checkerboard with a lone magenta pixel, enlarged twice: each pixel an exact 2 x 2
        // block, no blending at any edge
        let mut r = Raster::new(12, 12);
        for y in 0..12 {
            for x in 0..12 {
                let v = if (x + y) % 2 == 0 { 0 } else { 255 };
                r.set_pixel(x, y, [v, v, v, 255]);
            }
        }
        r.set_pixel(5, 5, [255, 0, 255, 255]);
        let big = resample(&r, 24, 24, Interp::Average);
        for y in 0..24 {
            for x in 0..24 {
                assert_eq!(big.pixel(x, y), r.pixel(x / 2, y / 2), "{x}, {y}");
            }
        }
        // shrunk to a third: each pixel the mean of the 3 x 3 it covers (5 dark of 9, or 4)
        let small = resample(&r, 4, 4, Interp::Average);
        assert_eq!(small.pixel(0, 0)[0], (255.0f32 * 4.0 / 9.0).round() as u8);
        assert_eq!(small.pixel(1, 0)[0], (255.0f32 * 5.0 / 9.0).round() as u8);
        // halved: a 1 px checkerboard averages to a flat half
        let flat = resample(&r, 6, 6, Interp::Average);
        for (x, y) in [(0, 0), (1, 0), (4, 1), (5, 5), (3, 4)] {
            assert!((i16::from(flat.pixel(x, y)[0]) - 128).abs() <= 1, "{x}, {y}: {:?}", flat.pixel(x, y));
        }
        // clear edges: a lone black pixel on white enlarged twice reads 53 a quarter pixel off
        // its middle, 188 three quarters off along one side, 233 along both (measured)
        let mut lone = Raster::new(8, 8);
        for y in 0..8 {
            for x in 0..8 {
                lone.set_pixel(x, y, [255, 255, 255, 255]);
            }
        }
        lone.set_pixel(4, 4, [0, 0, 0, 255]);
        let cubic = resample(&lone, 16, 16, Interp::Bicubic);
        let near = |x: u32, y: u32, want: i16| (i16::from(cubic.pixel(x, y)[0]) - want).abs() <= 1;
        assert!(near(8, 8, 53) && near(9, 9, 53), "{:?}", cubic.pixel(8, 8));
        assert!(near(10, 8, 188) && near(8, 10, 188), "{:?}", cubic.pixel(10, 8));
        assert!(near(10, 10, 233), "{:?}", cubic.pixel(10, 10));
    }

    #[test]
    fn four_corners_placed_anywhere_map_the_pixels_projectively() {
        let from = [Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0), Vec2::new(100.0, 80.0), Vec2::new(0.0, 80.0)];
        // the measured free transform: the top left corner pulled in
        let to = [Vec2::new(86.0, 56.0), Vec2::new(370.0, 0.0), Vec2::new(370.0, 309.0), Vec2::new(0.0, 309.0)];
        let h = Homography::between(from, to).unwrap();
        for (a, b) in from.iter().zip(to.iter()) {
            assert!(h.apply(*a).unwrap().distance(*b) < 1e-3);
        }
        // straight lines stay straight: three points of a line map onto one line
        let on = |t: f32| h.apply(Vec2::new(10.0 + 70.0 * t, 10.0 + 55.0 * t)).unwrap();
        let (p, q, r) = (on(0.0), on(0.5), on(1.0));
        let cross = (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
        assert!(cross.abs() < 1e-2, "{cross}");
        // and back
        let inv = h.inverse().unwrap();
        assert!(inv.apply(on(0.3)).unwrap().distance(Vec2::new(31.0, 26.5)) < 1e-2);
        // folded corners have no map
        assert!(Homography::between(from, [Vec2::ZERO; 4]).is_none());
        // an affine placement as one
        let pl = Placement { angle: 30.0, ..Placement::new([0.0, 0.0, 100.0, 80.0]) };
        let ha = pl.projective().unwrap();
        assert!(ha.apply(Vec2::new(100.0, 0.0)).unwrap().distance(pl.corners()[1]) < 1e-3);
    }

    #[test]
    fn a_placed_quad_lays_the_pixels_inside_it() {
        let mut src = Raster::new(64, 64);
        for y in 8..24 {
            for x in 8..24 {
                src.set_pixel(x, y, [255, 0, 0, 255]);
            }
        }
        let (taken, rest, b) = split(&src, None);
        let from = b.unwrap();
        let mut p = Placement::new(from);
        p.quad = Some([Vec2::new(30.0, 30.0), Vec2::new(60.0, 32.0), Vec2::new(58.0, 60.0), Vec2::new(32.0, 58.0)]);
        assert!(!p.is_identity());
        let out = place(&taken, &rest, &p, Interp::Bilinear);
        assert_eq!(out.pixel(45, 45)[3], 255);
        assert_eq!(out.pixel(15, 15)[3], 0);
        assert_eq!(out.pixel(29, 50)[3], 0);
        assert!(out.pixel(31, 50)[3] > 0 && out.pixel(31, 50)[3] < 255, "the slanted edge half covered");
        // the corners where they started: nothing moves
        p.quad = Some(p.box_corners());
        assert!(p.is_identity());
    }

    #[test]
    fn a_mesh_starts_flat_and_bends_smoothly_round_a_moved_point() {
        let from = [0.0, 0.0, 300.0, 300.0];
        let mut m = Mesh::new(from, 4, 4);
        assert_eq!(m.points.len(), 16);
        assert!(m.is_identity(from));
        // untouched, it maps the box onto itself
        for (u, v) in [(0.0, 0.0), (0.37, 0.81), (1.0, 1.0), (0.5, 0.25)] {
            assert!(m.map(u, v).distance(Vec2::new(300.0 * u, 300.0 * v)) < 1e-3, "{u} {v}");
        }
        // an inner point moved: the curve goes through it, and the far corner stays
        m.points[2 * 4 + 1] = Vec2::new(140.0, 230.0);
        assert!(m.map(1.0 / 3.0, 2.0 / 3.0).distance(Vec2::new(140.0, 230.0)) < 1e-3);
        assert!(m.map(1.0, 0.0).distance(Vec2::new(300.0, 0.0)) < 1e-3);
        // the next cell over bends a little, not straight (as measured)
        let far = m.map(0.83, 2.0 / 3.0);
        let d = far.distance(Vec2::new(249.0, 200.0));
        assert!(d > 0.05 && d < 10.0, "{d}");
        assert!(!m.is_identity(from));
    }

    #[test]
    fn a_bent_mesh_lays_the_pixels_where_its_points_went() {
        let mut src = Raster::new(64, 64);
        for y in 0..64 {
            for x in 0..32 {
                src.set_pixel(x, y, [0, 0, 255, 255]);
            }
        }
        let (taken, rest, b) = split(&src, None);
        let from = b.unwrap();
        let flat = Mesh::new(from, 4, 4);
        let same = place_mesh(&taken, &rest, from, &flat, Interp::Nearest);
        assert_eq!(same.pixel(10, 10), src.pixel(10, 10));
        assert_eq!(same.pixel(40, 10)[3], 0);
        // the whole mesh moved right by 20: the picture with it
        let moved = Mesh { points: flat.points.iter().map(|p| *p + Vec2::new(20.0, 0.0)).collect(), ..flat.clone() };
        let out = place_mesh(&taken, &rest, from, &moved, Interp::Nearest);
        assert_eq!(out.pixel(10, 10)[3], 0);
        assert_eq!(out.pixel(40, 10)[3], 255);
    }
}
