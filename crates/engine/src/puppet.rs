//! Puppet warp: a mesh of triangles over the drawing (its drawn pixels, the area widened by the
//! expansion), pins on the mesh's points; moving pins bends the mesh as rigidly as it can, each
//! triangle carrying its pixels by its own straight-line map.
//!
//! Known: the mesh is triangles over each outline of the drawing (holes inside it counted in),
//! widened by a number of pixels, the largest triangle a share of the part's area set by the
//! density (Low / Standard / High), pins on it (one to a place), a pin's turn (held, or found by
//! the fit), the areas round the pins drawn in an order of their own, a fit by two linear solves
//! kept from precomputed terms, the widening round. Ours: the square cells the triangles come
//! from, the widening by the true distance on whole pixels (its corners' arcs not cut into ten
//! chords a circle), the as-rigid-as-possible fit by alternating rotations and positions, a held
//! turn holding the pin's point and its neighbours, a triangle's area being its nearest pin's, the
//! bilinear read.

use std::collections::HashMap;

use crate::geom::Vec2;
use crate::raster::Raster;

/// The largest triangle's share of its part's area at Low, Standard and High density, and the
/// least that largest area may be, px² (read).
pub const DENSITY_AREA: [f32; 3] = [0.02, 0.004, 0.002];
pub const LEAST_AREA: f32 = 5.0;
/// The most blocks a drawing's shape is worked out on (ours: a larger drawing takes coarser ones).
const MOST_BLOCKS: f32 = 1_000_000.0;

/// The side (px) of the square cells, two triangles each, over a part of the drawing `area` px²
/// in size at `density`: each triangle as large as the density lets it be, a share of the part's
/// area and never under 5 px² (read), so a part gets about as many triangles whatever its size.
/// The square cells themselves are ours.
pub fn cell_side(area: f32, density: usize) -> f32 {
    let share = DENSITY_AREA.get(density).copied().unwrap_or(DENSITY_AREA[1]);
    (2.0 * (share * area).max(LEAST_AREA)).sqrt()
}
/// The densities' names, in the list's order.
pub const DENSITY_NAMES: [&str; 3] = ["Low", "Standard", "High"];

/// A pin: the mesh point it holds, where it takes that point, and the turn (degrees, clockwise on
/// the screen) it holds the mesh at there; none leaves the turn to the fit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    pub point: usize,
    pub to: Vec2,
    pub turn: Option<f32>,
}

impl Pin {
    /// A pin taking `point` to `to`, its turn left to the fit.
    pub fn at(point: usize, to: Vec2) -> Pin {
        Pin { point, to, turn: None }
    }
}

/// (cos, sin) of `deg` degrees.
fn unit_turn(deg: f32) -> (f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    (c, s)
}

/// The mesh: its points where they rest and its triangles (three points each, turning the same
/// way round).
#[derive(Clone, Debug, PartialEq)]
pub struct PuppetMesh {
    pub rest: Vec<Vec2>,
    pub tris: Vec<[usize; 3]>,
    /// Each point's neighbours along the triangles' sides.
    pub near: Vec<Vec<usize>>,
}

impl PuppetMesh {
    /// The mesh over the drawn pixels of `taken` inside box `from`: the drawing's shape (holes
    /// inside its outline counted in, an outline being meshed whole: read), widened by `expand`
    /// px, each separate part covered by square cells of its own size, each split in two
    /// triangles. Empty when nothing is drawn.
    pub fn over(taken: &Raster, from: [f32; 4], density: usize, expand: f32) -> PuppetMesh {
        let empty = PuppetMesh { rest: Vec::new(), tris: Vec::new(), near: Vec::new() };
        let [x0, y0, x1, y1] = from;
        let expand = if expand.is_finite() { expand.max(0.0) } else { 0.0 };
        // (the box may reach off the canvas, as far as the drawing does)
        let (px0, py0) = (i64::from(x0.floor() as i32), i64::from(y0.floor() as i32));
        let (px1, py1) = (i64::from(x1.ceil() as i32), i64::from(y1.ceil() as i32));
        if px0 >= px1 || py0 >= py1 {
            return empty;
        }
        // the shape on blocks of `b` px (one pixel each unless the drawing is large), with room
        // round it for the expansion; the grid's top left at (ox, oy)
        let pad = expand.ceil() as i64 + 1;
        let (span_x, span_y) = (px1 - px0 + 2 * pad, py1 - py0 + 2 * pad);
        let b = ((span_x as f32 * span_y as f32 / MOST_BLOCKS).sqrt().ceil() as i64).max(1);
        let (ox, oy) = (px0 - pad, py0 - pad);
        let mut g = Blocks::new((span_x + b - 1) / b, (span_y + b - 1) / b, false);
        for y in py0..py1 {
            for x in px0..px1 {
                if taken.pixel_at(x as i32, y as i32)[3] > 0 {
                    g.set((x - ox) / b, (y - oy) / b, true);
                }
            }
        }
        if !g.cells.contains(&true) {
            return empty;
        }
        // what the outside can't reach is inside an outline
        let mut outside = Blocks::new(g.w, g.h, false);
        let mut todo: Vec<(i64, i64)> = Vec::new();
        for bx in 0..g.w {
            todo.extend([(bx, 0), (bx, g.h - 1)]);
        }
        for by in 0..g.h {
            todo.extend([(0, by), (g.w - 1, by)]);
        }
        while let Some((bx, by)) = todo.pop() {
            if g.get(bx, by) != Some(false) || outside.get(bx, by) != Some(false) {
                continue;
            }
            outside.set(bx, by, true);
            todo.extend([(bx + 1, by), (bx - 1, by), (bx, by + 1), (bx, by - 1)]);
        }
        for (s, o) in g.cells.iter_mut().zip(&outside.cells) {
            *s = !*o;
        }
        // widened round (read: round joins), the blocks within `expand` px of the shape (GUESS:
        // the true distance, not the joins' ten-a-circle chords)
        if expand > 0.0 {
            widen(&mut g, expand / b as f32);
        }
        // the separate parts (touching at a corner counts), each meshed on its own (read: each
        // outline is)
        let mut seen = Blocks::new(g.w, g.h, false);
        let mut parts: Vec<Vec<(i64, i64)>> = Vec::new();
        for by in 0..g.h {
            for bx in 0..g.w {
                if g.get(bx, by) != Some(true) || seen.get(bx, by) != Some(false) {
                    continue;
                }
                let mut blocks = Vec::new();
                let mut todo = vec![(bx, by)];
                seen.set(bx, by, true);
                while let Some((cx, cy)) = todo.pop() {
                    blocks.push((cx, cy));
                    for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                        let (nx, ny) = (cx + dx, cy + dy);
                        if g.get(nx, ny) == Some(true) && seen.get(nx, ny) == Some(false) {
                            seen.set(nx, ny, true);
                            todo.push((nx, ny));
                        }
                    }
                }
                parts.push(blocks);
            }
        }
        let mut rest = Vec::new();
        let mut tris = Vec::new();
        for blocks in &parts {
            // the part's cells: as large as its area lets them be, from its top left
            let side = cell_side((blocks.len() as i64 * b * b) as f32, density);
            let left = blocks.iter().map(|q| q.0).min().unwrap_or(0) * b + ox;
            let top = blocks.iter().map(|q| q.1).min().unwrap_or(0) * b + oy;
            let cell = |v: i64, from: i64| ((v - from) as f32 / side).floor() as i64;
            let mut kept = std::collections::BTreeSet::new();
            for (bx, by) in blocks {
                let (ax, ay) = (bx * b + ox, by * b + oy);
                for cy in cell(ay, top)..=cell(ay + b, top) {
                    for cx in cell(ax, left)..=cell(ax + b, left) {
                        // a cell the block only touches at its far side isn't kept
                        let (sx, sy) = (left as f32 + cx as f32 * side, top as f32 + cy as f32 * side);
                        if sx < (ax + b) as f32 && sy < (ay + b) as f32 {
                            kept.insert((cy, cx));
                        }
                    }
                }
            }
            let mut index: HashMap<(i64, i64), usize> = HashMap::new();
            let mut point = |gx: i64, gy: i64, rest: &mut Vec<Vec2>| {
                *index.entry((gx, gy)).or_insert_with(|| {
                    rest.push(Vec2::new(left as f32 + gx as f32 * side, top as f32 + gy as f32 * side));
                    rest.len() - 1
                })
            };
            for (cy, cx) in kept {
                let tl = point(cx, cy, &mut rest);
                let tr = point(cx + 1, cy, &mut rest);
                let br = point(cx + 1, cy + 1, &mut rest);
                let bl = point(cx, cy + 1, &mut rest);
                tris.push([tl, tr, br]);
                tris.push([tl, br, bl]);
            }
        }
        let mut near = vec![Vec::new(); rest.len()];
        for t in &tris {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                for (p, q) in [(a, b), (b, a)] {
                    if let Some(list) = near.get_mut(p)
                        && !list.contains(&q)
                    {
                        list.push(q);
                    }
                }
            }
        }
        PuppetMesh { rest, tris, near }
    }

    /// The mesh's point nearest canvas point `p` (as the mesh rests or, with `now`, as it is now).
    pub fn nearest(&self, now: &[Vec2], p: Vec2) -> Option<(usize, f32)> {
        now.iter().enumerate().map(|(i, q)| (i, q.distance(p))).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Whether canvas point `p` lies on the mesh as it is now (`now`).
    pub fn covers(&self, now: &[Vec2], p: Vec2) -> bool {
        self.tris.iter().any(|t| {
            let g = |i: usize| now.get(i).copied().unwrap_or(Vec2::ZERO);
            barycentric(p, g(t[0]), g(t[1]), g(t[2])).is_some()
        })
    }

    /// The points' places with the pins held, from `start` (the places a moment ago, or the
    /// rest): none pinned keeps the rest, one moves the whole mesh with it (turned about it by
    /// its held turn), more bend it as rigidly as they can in `iterations` rounds of best
    /// rotations and positions, a held turn holding the rotation at its point and its neighbours.
    pub fn solve(&self, pins: &[Pin], start: &[Vec2], iterations: usize) -> Vec<Vec2> {
        let n = self.rest.len();
        let rest = |i: usize| self.rest.get(i).copied().unwrap_or(Vec2::ZERO);
        match pins {
            [] => return self.rest.clone(),
            [pin] => {
                let o = rest(pin.point);
                let (c, s) = unit_turn(pin.turn.unwrap_or(0.0));
                return self
                    .rest
                    .iter()
                    .map(|p| {
                        let d = *p - o;
                        pin.to + Vec2::new(c * d.x - s * d.y, s * d.x + c * d.y)
                    })
                    .collect();
            }
            _ => {}
        }
        let mut q: Vec<Vec2> = if start.len() == n { start.to_vec() } else { self.rest.clone() };
        let mut fixed = vec![false; n];
        let mut held: Vec<Option<(f32, f32)>> = vec![None; n];
        for pin in pins {
            if let (Some(f), Some(p)) = (fixed.get_mut(pin.point), q.get_mut(pin.point)) {
                *f = true;
                *p = pin.to;
            }
            if let Some(deg) = pin.turn {
                let r = unit_turn(deg);
                let ring = self.near.get(pin.point).map_or(&[][..], |v| v.as_slice());
                for &k in std::iter::once(&pin.point).chain(ring) {
                    if let Some(h) = held.get_mut(k) {
                        *h = Some(r);
                    }
                }
            }
        }
        let mut turn = vec![(1.0f32, 0.0f32); n];
        for _ in 0..iterations {
            // each point's best rotation from its sides as they rest to as they are now (a held
            // turn kept)
            for (i, r) in turn.iter_mut().enumerate() {
                *r = match held.get(i).copied().flatten() {
                    Some(h) => h,
                    None => self.fitted(&q, i),
                };
            }
            // the positions that best keep each side turned by its ends' rotations
            for _ in 0..4 {
                for i in 0..n {
                    if fixed.get(i).copied().unwrap_or(true) {
                        continue;
                    }
                    let list = self.near.get(i).map_or(&[][..], |v| v.as_slice());
                    if list.is_empty() {
                        continue;
                    }
                    let ri = turn.get(i).copied().unwrap_or((1.0, 0.0));
                    let mut sum = Vec2::ZERO;
                    for &j in list {
                        let rj = turn.get(j).copied().unwrap_or((1.0, 0.0));
                        let (c, s) = ((ri.0 + rj.0) / 2.0, (ri.1 + rj.1) / 2.0);
                        let e = rest(i) - rest(j);
                        sum = sum
                            + q.get(j).copied().unwrap_or(Vec2::ZERO)
                            + Vec2::new(c * e.x - s * e.y, s * e.x + c * e.y);
                    }
                    if let Some(p) = q.get_mut(i) {
                        *p = sum * (1.0 / list.len() as f32);
                    }
                }
            }
        }
        q
    }

    /// The best rotation (cos, sin) at point `i` from its sides as they rest to as they are at
    /// `now`.
    fn fitted(&self, now: &[Vec2], i: usize) -> (f32, f32) {
        let rest = |k: usize| self.rest.get(k).copied().unwrap_or(Vec2::ZERO);
        let at = |k: usize| now.get(k).copied().unwrap_or(Vec2::ZERO);
        let (mut a, mut b) = (0.0f32, 0.0f32);
        for &j in self.near.get(i).map_or(&[][..], |v| v.as_slice()) {
            let e = rest(i) - rest(j);
            let f = at(i) - at(j);
            a += e.x * f.x + e.y * f.y;
            b += e.x * f.y - e.y * f.x;
        }
        let l = (a * a + b * b).sqrt();
        if l > 1e-9 { (a / l, b / l) } else { (1.0, 0.0) }
    }

    /// The turn (degrees, clockwise on the screen, −180 to 180) the mesh has at point `i` as it is
    /// at `now`: what a pin there whose turn is left to the fit shows.
    pub fn turn_at(&self, now: &[Vec2], i: usize) -> f32 {
        let (c, s) = self.fitted(now, i);
        s.atan2(c).to_degrees()
    }

    /// The order the triangles are drawn in, the first over the rest: each triangle belongs to the
    /// pin nearest its middle (as the mesh rests), and the pins' areas go in the order `depth`
    /// gives them (lower first; pins given by their points' places at rest); among one pin's area,
    /// and with no pins, the triangles' own order.
    pub fn draw_order(&self, pins: &[(Vec2, i32)]) -> Vec<usize> {
        let rest = |k: usize| self.rest.get(k).copied().unwrap_or(Vec2::ZERO);
        let mut order: Vec<(i32, usize)> = self
            .tris
            .iter()
            .enumerate()
            .map(|(k, t)| {
                let mid = (rest(t[0]) + rest(t[1]) + rest(t[2])) * (1.0 / 3.0);
                let depth =
                    pins.iter().min_by(|a, b| a.0.distance(mid).total_cmp(&b.0.distance(mid))).map_or(0, |(_, d)| *d);
                (depth, k)
            })
            .collect();
        order.sort();
        order.into_iter().map(|(_, k)| k).collect()
    }
}

/// A value per block of a `w` x `h` grid, row by row (none off it).
struct Blocks<T> {
    w: i64,
    h: i64,
    cells: Vec<T>,
}

impl<T: Copy> Blocks<T> {
    fn new(w: i64, h: i64, fill: T) -> Blocks<T> {
        Blocks { w, h, cells: vec![fill; (w.max(0) * h.max(0)) as usize] }
    }

    fn get(&self, x: i64, y: i64) -> Option<T> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return None;
        }
        self.cells.get((y * self.w + x) as usize).copied()
    }

    fn set(&mut self, x: i64, y: i64, v: T) {
        if x >= 0
            && y >= 0
            && x < self.w
            && y < self.h
            && let Some(c) = self.cells.get_mut((y * self.w + x) as usize)
        {
            *c = v;
        }
    }
}

/// The squared distance (in steps) from each place of a row to the nearest place `f` holds 0, `f`
/// being 0 there and huge elsewhere (or the squared distances found so far across): the lower
/// envelope of the parabolas rising from each place.
fn squared_distances(f: &[f64]) -> Vec<f64> {
    // the envelope's parabolas: where each rises from, its floor there, where it starts to lead
    let mut env: Vec<(usize, f64, f64)> = Vec::new();
    for (q, &fq) in f.iter().enumerate() {
        let lift = |p: usize, fp: f64| fp + (p * p) as f64;
        let mut start = f64::NEG_INFINITY;
        while let Some(&(p, fp, from)) = env.last() {
            start = (lift(q, fq) - lift(p, fp)) / (2.0 * (q - p) as f64);
            if start <= from && env.len() > 1 {
                env.pop();
            } else {
                break;
            }
        }
        env.push((q, fq, start));
    }
    let mut k = 0;
    (0..f.len())
        .map(|q| {
            while env.get(k + 1).is_some_and(|e| e.2 < q as f64) {
                k += 1;
            }
            let (p, fp, _) = env.get(k).copied().unwrap_or((q, 0.0, 0.0));
            let d = q as f64 - p as f64;
            d * d + fp
        })
        .collect()
}

/// The shape on `g` widened by `reach` blocks round: every block whose middle is within `reach` of
/// a shape block's middle.
fn widen(g: &mut Blocks<bool>, reach: f32) {
    const FAR: f64 = 1e30;
    let (w, h) = (g.w.max(1) as usize, g.h.max(0) as usize);
    let start: Vec<f64> = g.cells.iter().map(|s| if *s { 0.0 } else { FAR }).collect();
    let rows: Vec<f64> = start.chunks(w).flat_map(squared_distances).collect();
    let cols: Vec<Vec<f64>> =
        (0..w).map(|x| squared_distances(&rows.iter().skip(x).step_by(w).copied().collect::<Vec<f64>>())).collect();
    let most = f64::from(reach) * f64::from(reach);
    for (i, s) in g.cells.iter_mut().enumerate() {
        let (x, y) = (i % w, i / w);
        *s = y < h && cols.get(x).and_then(|c| c.get(y)).is_some_and(|v| *v <= most);
    }
}

/// The weights of `p` between triangle `a`, `b`, `c` (none outside it, or for a flat one).
fn barycentric(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> Option<(f32, f32, f32)> {
    let det = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
    if det.abs() < 1e-9 {
        return None;
    }
    let u = ((b.y - c.y) * (p.x - c.x) + (c.x - b.x) * (p.y - c.y)) / det;
    let v = ((c.y - a.y) * (p.x - c.x) + (a.x - c.x) * (p.y - c.y)) / det;
    let w = 1.0 - u - v;
    let e = -1e-4;
    (u >= e && v >= e && w >= e).then_some((u, v, w))
}

/// `taken` carried by the mesh from its rest to `now`, laid over `rest` (each canvas pixel once,
/// the first triangle over it giving it, in `order`: the triangles' indices, see
/// `PuppetMesh::draw_order`; their own order when it doesn't name each once).
pub fn place_puppet(taken: &Raster, rest: &Raster, mesh: &PuppetMesh, now: &[Vec2], order: &[usize]) -> Raster {
    place_puppet_in(taken, rest, mesh, now, order, false)
}

/// As [`place_puppet`]; with `whole`, what lands off the canvas is kept there.
pub fn place_puppet_in(
    taken: &Raster,
    rest: &Raster,
    mesh: &PuppetMesh,
    now: &[Vec2],
    order: &[usize],
    whole: bool,
) -> Raster {
    let mut out = rest.clone();
    let (left, top, right, foot) = crate::transform::area(rest, whole);
    let g = |v: &[Vec2], i: usize| v.get(i).copied().unwrap_or(Vec2::ZERO);
    let mut done = std::collections::HashSet::new();
    let own: Vec<usize> = (0..mesh.tris.len()).collect();
    let order = if order.len() == mesh.tris.len() { order } else { &own };
    for t in order.iter().filter_map(|k| mesh.tris.get(*k)) {
        let (a, b, c) = (g(now, t[0]), g(now, t[1]), g(now, t[2]));
        let (sa, sb, sc) = (g(&mesh.rest, t[0]), g(&mesh.rest, t[1]), g(&mesh.rest, t[2]));
        let lo = Vec2::new(a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y));
        let hi = Vec2::new(a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y));
        if !(lo.x.is_finite() && lo.y.is_finite() && hi.x.is_finite() && hi.y.is_finite()) {
            continue;
        }
        for y in (lo.y.floor() as i32).max(top)..((hi.y.ceil() as i32).saturating_add(1).min(foot)) {
            for x in (lo.x.floor() as i32).max(left)..((hi.x.ceil() as i32).saturating_add(1).min(right)) {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let Some((u, v, k)) = barycentric(p, a, b, c) else { continue };
                if !done.insert((x, y)) {
                    continue;
                }
                let s = sa * u + sb * v + sc * k;
                let px = bilinear(taken, s.x - 0.5, s.y - 0.5);
                let alpha = px[3].clamp(0.0, 255.0);
                if alpha < 0.5 {
                    continue;
                }
                let src = [px[0].clamp(0.0, alpha), px[1].clamp(0.0, alpha), px[2].clamp(0.0, alpha), alpha]
                    .map(|v| v / 255.0);
                let was = out.pixel_at(x, y).map(|v| f32::from(v) / 255.0);
                let keep = 1.0 - src[3];
                let over = [0, 1, 2, 3]
                    .map(|i| src.get(i).copied().unwrap_or(0.0) + was.get(i).copied().unwrap_or(0.0) * keep);
                out.set_pixel_at(x, y, over.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
            }
        }
    }
    out.drop_clear_tiles();
    out
}

/// `r` read between pixel centres at (x, y), premultiplied (off the picture clear).
fn bilinear(r: &Raster, x: f32, y: f32) -> [f32; 4] {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |ix: i32, iy: i32| r.pixel_at(ix, iy).map(f32::from);
    let (ix, iy) = (x0 as i32, y0 as i32);
    let (a, b, c, d) = (at(ix, iy), at(ix + 1, iy), at(ix, iy + 1), at(ix + 1, iy + 1));
    let mut out = [0.0; 4];
    for (i, o) in out.iter_mut().enumerate() {
        let g = |p: [f32; 4]| p.get(i).copied().unwrap_or(0.0);
        let top = g(a) + (g(b) - g(a)) * fx;
        let bottom = g(c) + (g(d) - g(c)) * fx;
        *o = top + (bottom - top) * fy;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 300 x 200 canvas with a black bar x 50..250, y 90..110.
    fn bar() -> Raster {
        let mut r = Raster::new(300, 200);
        for y in 90..110 {
            for x in 50..250 {
                r.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        r
    }

    /// The triangles' areas.
    fn areas(m: &PuppetMesh) -> Vec<f32> {
        m.tris
            .iter()
            .map(|t| {
                let (a, b, c) = (m.rest[t[0]], m.rest[t[1]], m.rest[t[2]]);
                ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs() / 2.0
            })
            .collect()
    }

    #[test]
    fn the_triangles_are_the_densitys_share_of_the_drawings_area() {
        let r = bar();
        let from = [50.0, 90.0, 250.0, 110.0];
        // the bar's 4000 px²: each triangle 0.02 of it at Low, 0.004 at Standard, 0.002 at High
        for (density, share) in DENSITY_AREA.iter().enumerate() {
            let m = PuppetMesh::over(&r, from, density, 0.0);
            let want = share * 4000.0;
            assert!(areas(&m).iter().all(|a| (a / want - 1.0).abs() < 0.002), "{density} {:?}", areas(&m));
        }
        // Low: 12.6 px cells, 16 across and 2 down, over the bar and nothing else
        let m = PuppetMesh::over(&r, from, 0, 0.0);
        assert_eq!(m.tris.len(), 16 * 2 * 2);
        assert!(m.covers(&m.rest, Vec2::new(60.0, 100.0)) && m.covers(&m.rest, Vec2::new(249.5, 109.5)));
        assert!(!m.covers(&m.rest, Vec2::new(150.0, 150.0)));
        // a bar twice as long and wide: as many triangles, each four times as large
        let mut big = Raster::new(600, 400);
        for y in 180..220 {
            for x in 100..500 {
                big.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        let twice = PuppetMesh::over(&big, [100.0, 180.0, 500.0, 220.0], 0, 0.0);
        assert_eq!(twice.tris.len(), m.tris.len());
        assert!(areas(&twice).iter().all(|a| (a / 320.0 - 1.0).abs() < 0.002));
        // never under 5 px²: a dot at High
        let mut dot = Raster::new(20, 20);
        for y in 5..8 {
            for x in 5..8 {
                dot.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        let d = PuppetMesh::over(&dot, [5.0, 5.0, 8.0, 8.0], 2, 0.0);
        assert!(!d.tris.is_empty() && areas(&d).iter().all(|a| (a - LEAST_AREA).abs() < 0.01), "{:?}", areas(&d));
        // nothing drawn, no mesh
        assert!(PuppetMesh::over(&Raster::new(50, 50), [0.0, 0.0, 50.0, 50.0], 1, 0.0).tris.is_empty());
    }

    #[test]
    fn the_expansion_widens_round() {
        // one block widened by 10: every block whose middle is within 10 of it, as a circle (the
        // 317 places within 10 of a point), so 8 across and 5 down (9.4 away) is in, 8 and 7
        // (10.6) out, 10 straight along in and 11 out
        let mut g = Blocks::new(31, 31, false);
        g.set(15, 15, true);
        widen(&mut g, 10.0);
        assert_eq!(g.cells.iter().filter(|s| **s).count(), 317);
        for (x, y, on) in
            [(23, 20, true), (20, 23, true), (22, 22, true), (23, 22, false), (25, 15, true), (26, 15, false)]
        {
            assert_eq!(g.get(x, y), Some(on), "{x} {y}");
        }
        // a 3 x 1 bar widened by 2.5: its ends rounded (the corner block 2 across and 2 down out)
        let mut g = Blocks::new(11, 7, false);
        for x in 4..7 {
            g.set(x, 3, true);
        }
        widen(&mut g, 2.5);
        let got = [(2, 1), (3, 1), (5, 1), (2, 3), (1, 3), (2, 5)].map(|(x, y)| g.get(x, y) == Some(true));
        assert_eq!(got, [false, true, true, true, false, false]);
    }

    #[test]
    fn an_outline_is_meshed_whole_each_part_on_its_own_and_widened_by_the_expansion() {
        // a square ring: its hole meshed too
        let mut ring = Raster::new(150, 150);
        for y in 20..120 {
            for x in 20..120 {
                if !(30..110).contains(&x) || !(30..110).contains(&y) {
                    ring.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        let m = PuppetMesh::over(&ring, [20.0, 20.0, 120.0, 120.0], 1, 0.0);
        assert!(m.covers(&m.rest, Vec2::new(70.0, 70.0)));
        // a 100 px square and a 10 px one apart: each triangle a share of its own part's area
        // (200 px² and, at least, 5 px² at Low)
        let mut two = Raster::new(300, 120);
        for y in 0..100 {
            for x in 0..100 {
                two.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        for y in 0..10 {
            for x in 200..210 {
                two.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        let m = PuppetMesh::over(&two, [0.0, 0.0, 210.0, 100.0], 0, 0.0);
        let (big, small): (Vec<f32>, Vec<f32>) = areas(&m).into_iter().partition(|a| *a > 100.0);
        assert_eq!(big.len(), 5 * 5 * 2);
        assert!(big.iter().all(|a| (a - 200.0).abs() < 0.01) && small.iter().all(|a| (a - 5.0).abs() < 0.01));
        assert!(!m.covers(&m.rest, Vec2::new(150.0, 5.0)));
        // the bar widened by 20 px: the mesh reaches 15 px under it, not 25
        let wide = PuppetMesh::over(&bar(), [50.0, 90.0, 250.0, 110.0], 0, 20.0);
        assert!(wide.covers(&wide.rest, Vec2::new(150.0, 125.0)));
        assert!(!wide.covers(&wide.rest, Vec2::new(150.0, 160.0)));
    }

    #[test]
    fn pins_move_the_mesh_whole_or_bend_it_keeping_its_sides() {
        let r = bar();
        let m = PuppetMesh::over(&r, [50.0, 90.0, 250.0, 110.0], 0, 0.0);
        let (left, _) = m.nearest(&m.rest, Vec2::new(50.0, 90.0)).unwrap();
        let (right, _) = m.nearest(&m.rest, Vec2::new(250.0, 90.0)).unwrap();
        // none: as it rests; one: the whole mesh goes with it
        assert_eq!(m.solve(&[], &m.rest, 10), m.rest);
        let one = m.solve(&[Pin::at(right, m.rest[right] + Vec2::new(0.0, 30.0))], &m.rest, 10);
        assert!(one.iter().zip(&m.rest).all(|(a, b)| (*a - *b).distance(Vec2::new(0.0, 30.0)) < 1e-4));
        // the left end held, the right end turned up round it: the bar swings stiffly, its
        // middle half way up, its length kept within a few per cent
        let d = m.rest[right].x - m.rest[left].x;
        let to = m.rest[left] + Vec2::new(d * 0.866, -d * 0.5);
        let bent = m.solve(&[Pin::at(left, m.rest[left]), Pin::at(right, to)], &m.rest, 300);
        let (mid, _) = m.nearest(&m.rest, Vec2::new(50.0 + d / 2.0, 90.0)).unwrap();
        assert!(bent[mid].y < 70.0, "{:?}", bent[mid]);
        let len = bent[left].distance(bent[mid]) + bent[mid].distance(bent[right]);
        assert!((len / d - 1.0).abs() < 0.05, "{len} {d}");
        // the sides turn with it: the point under the held end leans the way the bar turned
        let (below, _) = m.nearest(&m.rest, Vec2::new(50.0, 106.0)).unwrap();
        let lean = bent[below] - bent[left];
        assert!(lean.x > 3.0 && lean.y > 10.0, "{lean:?}");
    }

    #[test]
    fn the_picture_follows_the_mesh() {
        let r = bar();
        let blank = Raster::new(300, 200);
        let m = PuppetMesh::over(&r, [50.0, 90.0, 250.0, 110.0], 1, 0.0);
        // at rest: the same picture
        let same = place_puppet(&r, &blank, &m, &m.rest, &[]);
        assert_eq!(same.painted_bounds(), r.painted_bounds());
        assert_eq!(same.pixel(100, 100), [0, 0, 0, 255]);
        // moved 20 px down whole: the bar 20 px lower
        let down: Vec<Vec2> = m.rest.iter().map(|p| *p + Vec2::new(0.0, 20.0)).collect();
        let moved = place_puppet(&r, &blank, &m, &down, &[]);
        assert_eq!(moved.pixel(100, 100)[3], 0);
        assert_eq!(moved.pixel(100, 120), [0, 0, 0, 255]);
    }

    #[test]
    fn a_pins_held_turn_turns_the_mesh_round_it() {
        let r = bar();
        let m = PuppetMesh::over(&r, [50.0, 90.0, 250.0, 110.0], 0, 0.0);
        let (left, _) = m.nearest(&m.rest, Vec2::new(50.0, 90.0)).unwrap();
        let (right, _) = m.nearest(&m.rest, Vec2::new(250.0, 90.0)).unwrap();
        // at rest, no turn anywhere
        assert!(m.turn_at(&m.rest, left).abs() < 1e-3);
        // one pin holding a quarter turn: the whole mesh turned about it, clockwise on the screen
        let one = m.solve(&[Pin { point: left, to: m.rest[left], turn: Some(90.0) }], &m.rest, 10);
        let (was, d) = (m.rest[right] - m.rest[left], one[right] - one[left]);
        assert!(d.x.abs() < 1e-3 && (d.y - was.x).abs() < 1e-3, "{d:?}");
        assert!((m.turn_at(&one, left) - 90.0).abs() < 0.01 && (m.turn_at(&one, right) - 90.0).abs() < 0.01);
        // both ends held where they are: left to the fit the bar stays straight; the left pin
        // holding an eighth of a turn, the bar leaves it going down
        let pins = |turn| [Pin { point: left, to: m.rest[left], turn }, Pin::at(right, m.rest[right])];
        let free = m.solve(&pins(None), &m.rest, 200);
        let held = m.solve(&pins(Some(45.0)), &m.rest, 200);
        let (near, _) = m.nearest(&m.rest, Vec2::new(82.0, 90.0)).unwrap();
        assert!(free[near].distance(m.rest[near]) < 0.5, "{:?}", free[near]);
        assert!(held[near].y > m.rest[near].y + 8.0, "{:?} {:?}", held[near], m.rest[near]);
        assert!(m.turn_at(&held, left) > 20.0, "{}", m.turn_at(&held, left));
    }

    #[test]
    fn the_pins_areas_are_drawn_in_their_order() {
        // two squares, red at x 0..20 and blue at 40..60, each a pin's area
        let sq = |x: f32| [Vec2::new(x, 0.0), Vec2::new(x + 20.0, 0.0), Vec2::new(x + 20.0, 20.0), Vec2::new(x, 20.0)];
        let rest: Vec<Vec2> = sq(0.0).into_iter().chain(sq(40.0)).collect();
        let m = PuppetMesh {
            rest: rest.clone(),
            tris: vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]],
            near: vec![Vec::new(); 8],
        };
        let mut r = Raster::new(80, 30);
        for y in 0..20 {
            for x in 0..20 {
                r.set_pixel(x, y, [255, 0, 0, 255]);
                r.set_pixel(x + 40, y, [0, 0, 255, 255]);
            }
        }
        let blank = Raster::new(80, 30);
        // the blue square laid over the red one
        let now: Vec<Vec2> = rest.iter().map(|p| if p.x >= 40.0 { *p - Vec2::new(40.0, 0.0) } else { *p }).collect();
        let red_first = m.draw_order(&[(rest[0], 0), (rest[4], 1)]);
        let blue_first = m.draw_order(&[(rest[0], 1), (rest[4], 0)]);
        assert_eq!((red_first.as_slice(), blue_first.as_slice()), (&[0, 1, 2, 3][..], &[2, 3, 0, 1][..]));
        assert_eq!(place_puppet(&r, &blank, &m, &now, &red_first).pixel(10, 10), [255, 0, 0, 255]);
        assert_eq!(place_puppet(&r, &blank, &m, &now, &blue_first).pixel(10, 10), [0, 0, 255, 255]);
        // no pins: the triangles' own order
        assert_eq!(m.draw_order(&[]), vec![0, 1, 2, 3]);
    }
}
