//! Puppet warp: a mesh of triangles over the drawing (its drawn pixels, the area widened by the
//! expansion), pins on the mesh's points; moving pins bends the mesh as rigidly as it can, each
//! triangle carrying its pixels by its own straight-line map.
//!
//! Known: the mesh is triangles, its density Low / Standard / High, the area widened by a number
//! of pixels, pins on it (one to a place), a pin's turn (held, or found by the fit), the areas
//! round the pins drawn in an order of their own, a rigid fit kept from precomputed terms. Ours:
//! the triangles' size per density, the square cells they come from, the as-rigid-as-possible fit
//! by alternating rotations and positions, a held turn holding the pin's point and its neighbours,
//! a triangle's area being its nearest pin's, the bilinear read.

use std::collections::HashMap;

use crate::geom::Vec2;
use crate::raster::Raster;

/// The cells' side (px) at Low, Standard and High density (ours).
pub const DENSITY_STEPS: [f32; 3] = [48.0, 28.0, 16.0];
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
    /// The mesh over the drawn pixels of `taken` inside box `from`: square cells of the density's
    /// side holding a drawn pixel, widened by `expand` px (whole cells), each split in two
    /// triangles. Empty when nothing is drawn.
    pub fn over(taken: &Raster, from: [f32; 4], density: usize, expand: f32) -> PuppetMesh {
        let step = DENSITY_STEPS.get(density).copied().unwrap_or(28.0);
        let [x0, y0, x1, y1] = from;
        let (w, h) = (taken.width() as i32, taken.height() as i32);
        let (ox, oy) = (x0.floor(), y0.floor());
        let cols = (((x1 - ox) / step).ceil() as i32).max(1);
        let rows = (((y1 - oy) / step).ceil() as i32).max(1);
        // the cells holding a drawn pixel
        let mut drawn = vec![false; (cols * rows) as usize];
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                if taken.pixel(x as u32, y as u32)[3] > 0 {
                    let (cx, cy) = (((x as f32 - ox) / step) as i32, ((y as f32 - oy) / step) as i32);
                    if let Some(c) = drawn.get_mut((cy * cols + cx) as usize) {
                        *c = true;
                    }
                }
            }
        }
        // widened by whole cells, past the box when the expansion reaches there
        let k = (expand.max(0.0) / step).ceil() as i32;
        let is_drawn = |cx: i32, cy: i32| {
            (0..cols).contains(&cx) && (0..rows).contains(&cy) && drawn.get((cy * cols + cx) as usize) == Some(&true)
        };
        let mut kept = Vec::new();
        for cy in -k..rows + k {
            for cx in -k..cols + k {
                let near = (cy - k..=cy + k).any(|y| (cx - k..=cx + k).any(|x| is_drawn(x, y)));
                if near {
                    kept.push((cx, cy));
                }
            }
        }
        let mut index: HashMap<(i32, i32), usize> = HashMap::new();
        let mut rest = Vec::new();
        let mut at = |gx: i32, gy: i32, rest: &mut Vec<Vec2>| {
            *index.entry((gx, gy)).or_insert_with(|| {
                rest.push(Vec2::new(ox + gx as f32 * step, oy + gy as f32 * step));
                rest.len() - 1
            })
        };
        let mut tris = Vec::new();
        for (cx, cy) in kept {
            let tl = at(cx, cy, &mut rest);
            let tr = at(cx + 1, cy, &mut rest);
            let br = at(cx + 1, cy + 1, &mut rest);
            let bl = at(cx, cy + 1, &mut rest);
            tris.push([tl, tr, br]);
            tris.push([tl, br, bl]);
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
    let mut out = rest.clone();
    let (w, h) = (rest.width() as i32, rest.height() as i32);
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
        for y in (lo.y.floor() as i32).max(0)..((hi.y.ceil() as i32 + 1).min(h)) {
            for x in (lo.x.floor() as i32).max(0)..((hi.x.ceil() as i32 + 1).min(w)) {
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
                let was = out.pixel(x as u32, y as u32).map(|v| f32::from(v) / 255.0);
                let keep = 1.0 - src[3];
                let over = [0, 1, 2, 3]
                    .map(|i| src.get(i).copied().unwrap_or(0.0) + was.get(i).copied().unwrap_or(0.0) * keep);
                out.set_pixel(x as u32, y as u32, over.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
            }
        }
    }
    out.drop_clear_tiles();
    out
}

/// `r` read between pixel centres at (x, y), premultiplied (off the picture clear).
fn bilinear(r: &Raster, x: f32, y: f32) -> [f32; 4] {
    let (w, h) = (r.width() as i32, r.height() as i32);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |ix: i32, iy: i32| {
        if ix < 0 || iy < 0 || ix >= w || iy >= h { [0.0; 4] } else { r.pixel(ix as u32, iy as u32).map(f32::from) }
    };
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

    #[test]
    fn the_mesh_covers_the_drawing_and_widens_by_the_expansion() {
        let r = bar();
        let m = PuppetMesh::over(&r, [50.0, 90.0, 250.0, 110.0], 2, 0.0);
        // 16 px cells: 13 across, 2 down, two triangles each
        assert_eq!(m.tris.len(), 13 * 2 * 2);
        assert!(m.covers(&m.rest, Vec2::new(60.0, 100.0)) && m.covers(&m.rest, Vec2::new(249.5, 109.5)));
        assert!(!m.covers(&m.rest, Vec2::new(150.0, 150.0)));
        // widened by 20 px: two cells more each way at 16 px
        let wide = PuppetMesh::over(&r, [50.0, 90.0, 250.0, 110.0], 2, 20.0);
        assert!(wide.covers(&wide.rest, Vec2::new(150.0, 125.0)) && wide.tris.len() > m.tris.len());
        // lower densities, fewer triangles; nothing drawn, no mesh
        assert!(PuppetMesh::over(&r, [50.0, 90.0, 250.0, 110.0], 0, 0.0).tris.len() < m.tris.len());
        assert!(PuppetMesh::over(&Raster::new(50, 50), [0.0, 0.0, 50.0, 50.0], 1, 0.0).tris.is_empty());
    }

    #[test]
    fn pins_move_the_mesh_whole_or_bend_it_keeping_its_sides() {
        let r = bar();
        let m = PuppetMesh::over(&r, [50.0, 90.0, 250.0, 110.0], 2, 0.0);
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
        let m = PuppetMesh::over(&r, [50.0, 90.0, 250.0, 110.0], 2, 0.0);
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
