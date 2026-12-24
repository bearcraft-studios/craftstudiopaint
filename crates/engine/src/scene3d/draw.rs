//! Drawing a space into a picture: each object's triangles seen through the camera (cut at a
//! near plane), sorted into the picture's tiles, filled four samples a pixel (Preferences › 3D:
//! multi-sampling on) nearest first, lit by the directional and ambient lights; and the same
//! sight used to pick an object under a point and to cast a ray into the space.

use std::sync::Arc;

use super::{Camera, Frame, Projection, Scene, V3};
use crate::geom::Vec2;
use crate::raster::{Raster, TILE, TILE_BYTES, Tile, next_version};

/// Nothing nearer the camera than this is drawn, units.
const NEAR: f32 = 1.0;
/// Samples across and down a pixel.
const SS: u32 = 2;

/// How a camera maps the space onto a canvas of a given size.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    eye: V3,
    f: V3,
    r: V3,
    u: V3,
    frame: Frame,
    perspective: bool,
    /// Pixels a unit: at depth 1 in perspective, everywhere in parallel.
    k: f32,
}

impl Shot {
    pub fn new(c: &Camera, frame: Frame) -> Shot {
        let (f, r, u) = c.basis();
        // mirrored: right shows on the left
        let r = if frame.mirror { -r } else { r };
        let h = frame.height.max(1.0);
        let perspective = c.projection == Projection::Perspective;
        let k = if perspective {
            let fov = c.perspective.clamp(super::PERSPECTIVE_RANGE.0, super::PERSPECTIVE_RANGE.1).to_radians();
            (h / 2.0) / (fov / 2.0).tan()
        } else {
            h / c.projection_scale.max(1e-3)
        };
        Shot { eye: c.position(), f, r, u, frame, perspective, k }
    }

    /// `p` in the camera's terms: right, up and depth.
    fn view(&self, p: V3) -> V3 {
        let q = p - self.eye;
        V3::new(q.dot(self.r), q.dot(self.u), q.dot(self.f))
    }

    fn screen(&self, v: V3) -> Vec2 {
        let s = if self.perspective { self.k / v.z } else { self.k };
        Vec2::new(self.frame.centre.x + v.x * s, self.frame.centre.y - v.y * s)
    }

    /// Where `p` shows on the canvas (none: behind the camera).
    pub fn project(&self, p: V3) -> Option<Vec2> {
        let v = self.view(p);
        (!self.perspective || v.z >= NEAR).then(|| self.screen(v))
    }

    /// The ray through canvas point `at`: where it starts and its way (one long).
    pub fn ray(&self, at: Vec2) -> (V3, V3) {
        let x = (at.x - self.frame.centre.x) / self.k;
        let y = -(at.y - self.frame.centre.y) / self.k;
        if self.perspective {
            (self.eye, (self.f + self.r * x + self.u * y).unit())
        } else {
            (self.eye + self.r * x + self.u * y, self.f)
        }
    }

    /// How many canvas pixels a unit spans at `p`.
    pub fn pixels_per_unit(&self, p: V3) -> f32 {
        if self.perspective { self.k / self.view(p).z.max(NEAR) } else { self.k }
    }

    /// The camera's way, its right and its up.
    pub fn basis(&self) -> (V3, V3, V3) {
        (self.f, self.r, self.u)
    }
}

/// A triangle on the canvas: its object, corners, depths and normals.
#[derive(Clone, Copy, Debug)]
pub struct ScreenTri {
    pub object: usize,
    pub p: [Vec2; 3],
    pub depth: [f32; 3],
    pub n: [V3; 3],
}

impl ScreenTri {
    /// Twice its area on the canvas, signed (negative: seen from its front).
    fn area(&self) -> f32 {
        let [a, b, c] = self.p;
        edge(a, b, c)
    }

    /// Its weights at `s` (none: outside), and how near it is there (bigger: nearer).
    fn at(&self, s: Vec2, perspective: bool) -> Option<([f32; 3], f32)> {
        let [a, b, c] = self.p;
        let area = edge(a, b, c);
        if area.abs() < 1e-9 {
            return None;
        }
        let w0 = edge(b, c, s) / area;
        let w1 = edge(c, a, s) / area;
        let w2 = 1.0 - w0 - w1;
        if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
            return None;
        }
        let w = [w0, w1, w2];
        let near = if perspective {
            w.iter().zip(self.depth).map(|(w, z)| w / z).sum::<f32>()
        } else {
            -w.iter().zip(self.depth).map(|(w, z)| w * z).sum::<f32>()
        };
        Some((w, near))
    }
}

fn edge(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// Triangle `t` (camera terms and normals) cut at the near plane: none, one or two triangles.
fn clip_near(t: [(V3, V3); 3]) -> Vec<[(V3, V3); 3]> {
    let mut poly: Vec<(V3, V3)> = Vec::with_capacity(4);
    for i in 0..3 {
        let (Some(&a), Some(&b)) = (t.get(i), t.get((i + 1) % 3)) else { continue };
        let (ina, inb) = (a.0.z >= NEAR, b.0.z >= NEAR);
        if ina {
            poly.push(a);
        }
        if ina != inb {
            let s = (NEAR - a.0.z) / (b.0.z - a.0.z);
            poly.push((a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s));
        }
    }
    let Some(&first) = poly.first() else { return Vec::new() };
    poly.windows(2).skip(1).filter_map(|w| Some([first, *w.first()?, *w.get(1)?])).collect()
}

impl Scene {
    pub fn shot(&self, width: u32, height: u32) -> Shot {
        Shot::new(&self.camera, self.frame_on(width, height))
    }

    /// Every shown object's triangles on a canvas of `width` x `height`.
    pub fn screen_tris(&self, width: u32, height: u32) -> Vec<ScreenTri> {
        let shot = self.shot(width, height);
        let mut out = Vec::new();
        for (i, o) in self.objects.iter().enumerate().filter(|(_, o)| o.visible) {
            let m = o.facing(&self.camera).placed_mesh();
            let corner = |k: u32| {
                let k = k as usize;
                Some((shot.view(*m.points.get(k)?), *m.normals.get(k)?))
            };
            for t in &m.tris {
                let (Some(a), Some(b), Some(c)) = (corner(t[0]), corner(t[1]), corner(t[2])) else { continue };
                let parts = if shot.perspective { clip_near([a, b, c]) } else { vec![[a, b, c]] };
                for q in parts {
                    out.push(ScreenTri {
                        object: i,
                        p: q.map(|(v, _)| shot.screen(v)),
                        depth: q.map(|(v, _)| v.z),
                        n: q.map(|(_, n)| n),
                    });
                }
            }
        }
        out
    }

    /// The object drawn at canvas point `at` (the nearest that can be picked on the canvas), on a
    /// canvas of `width` x `height`.
    pub fn pick(&self, width: u32, height: u32, at: Vec2) -> Option<usize> {
        let perspective = self.camera.projection == Projection::Perspective;
        self.screen_tris(width, height)
            .iter()
            .filter(|t| self.objects.get(t.object).is_some_and(|o| o.selectable))
            .filter_map(|t| t.at(at, perspective).map(|(_, near)| (t.object, near)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// The space drawn into a picture of `width` x `height` (premultiplied, clear round it).
    pub fn render(&self, width: u32, height: u32) -> Raster {
        let mut out = Raster::new(width, height);
        let tris = self.screen_tris(width, height);
        let (cols, rows) = out.grid();
        let mut bins: Vec<Vec<u32>> = vec![Vec::new(); (cols * rows) as usize];
        for (i, t) in tris.iter().enumerate() {
            let xs = t.p.map(|p| p.x);
            let ys = t.p.map(|p| p.y);
            let lo = |v: [f32; 3]| v.iter().copied().fold(f32::INFINITY, f32::min);
            let hi = |v: [f32; 3]| v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let (x0, x1, y0, y1) = (lo(xs), hi(xs), lo(ys), hi(ys));
            if x1 < 0.0 || y1 < 0.0 || x0 >= width as f32 || y0 >= height as f32 {
                continue;
            }
            let tile = |v: f32, n: u32| ((v.max(0.0) / TILE as f32) as u32).min(n.saturating_sub(1));
            for ty in tile(y0, rows)..=tile(y1, rows) {
                for tx in tile(x0, cols)..=tile(x1, cols) {
                    if let Some(b) = bins.get_mut((ty * cols + tx) as usize) {
                        b.push(i as u32);
                    }
                }
            }
        }
        let work: Vec<(u32, u32, Vec<u32>)> = bins
            .into_iter()
            .enumerate()
            .filter(|(_, b)| !b.is_empty())
            .map(|(k, b)| (k as u32 % cols, k as u32 / cols, b))
            .collect();
        let lights = self.lit();
        let perspective = self.camera.projection == Projection::Perspective;
        let tiles = crate::par::map(&work, |(tx, ty, bin)| {
            (*tx, *ty, self.fill_tile(*tx, *ty, bin, &tris, &lights, perspective, width, height))
        });
        for (tx, ty, t) in tiles {
            out.set_tile(tx, ty, t.map(Arc::new));
        }
        out
    }

    /// The light on every side alike, and each directional light's way and colour by its strength
    /// (the light source not applied: the objects' plain colours).
    fn lit(&self) -> ([f32; 3], [(V3, [f32; 3]); 2]) {
        let l = &self.light;
        let by = |c: crate::colour::Rgba, k: f32, on: bool| [c.r, c.g, c.b].map(|v| if on { v * k } else { 0.0 });
        if !l.applied {
            return ([1.0; 3], [(V3::default(), [0.0; 3]); 2]);
        }
        let two = &l.second;
        (
            by(l.ambient, l.ambient_intensity, l.ambient_visible),
            [
                (self.light_way(), by(l.colour, l.intensity, l.visible)),
                (self.way_of(two.direction), by(two.colour, two.intensity, two.visible)),
            ],
        )
    }

    /// Tile `tx`, `ty` filled from triangles `bin` of `tris` (none: nothing drawn in it).
    fn fill_tile(
        &self,
        tx: u32,
        ty: u32,
        bin: &[u32],
        tris: &[ScreenTri],
        (amb, lights): &([f32; 3], [(V3, [f32; 3]); 2]),
        perspective: bool,
        width: u32,
        height: u32,
    ) -> Option<Tile> {
        let n = (TILE * SS) as usize;
        let (x0, y0) = ((tx * TILE) as f32, (ty * TILE) as f32);
        let (tw, th) = (width.saturating_sub(tx * TILE).min(TILE), height.saturating_sub(ty * TILE).min(TILE));
        let mut near = vec![f32::NEG_INFINITY; n * n];
        let mut colour = vec![[0.0f32; 3]; n * n];
        let step = 1.0 / SS as f32;
        for t in bin.iter().filter_map(|&i| tris.get(i as usize)) {
            let Some(o) = self.objects.get(t.object) else { continue };
            let back = (t.area() > 0.0) != self.frame.is_some_and(|f| f.mirror);
            let xs = t.p.map(|p| (p.x - x0) / step);
            let ys = t.p.map(|p| (p.y - y0) / step);
            let span = |v: [f32; 3], limit: u32| {
                let lo = v.iter().copied().fold(f32::INFINITY, f32::min).floor().max(0.0) as usize;
                let hi = (v.iter().copied().fold(f32::NEG_INFINITY, f32::max).ceil().max(0.0) as usize)
                    .min((limit * SS) as usize);
                lo..hi
            };
            for sy in span(ys, th) {
                for sx in span(xs, tw) {
                    let s = Vec2::new(x0 + (sx as f32 + 0.5) * step, y0 + (sy as f32 + 0.5) * step);
                    let Some((w, d)) = t.at(s, perspective) else { continue };
                    let k = sy * n + sx;
                    if near.get(k).is_none_or(|&was| d <= was) {
                        continue;
                    }
                    let mut nn = V3::default();
                    for (i, wi) in w.iter().enumerate() {
                        let z = if perspective { t.depth.get(i).copied().unwrap_or(1.0) } else { 1.0 };
                        nn = nn + t.n.get(i).copied().unwrap_or_default() * (wi / z);
                    }
                    let nn = if back { -nn.unit() } else { nn.unit() };
                    let lit = lights.map(|(way, colour)| (nn.dot(way).max(0.0), colour));
                    let base = [o.colour.r, o.colour.g, o.colour.b];
                    let c = [0usize, 1, 2].map(|i| {
                        let b = base.get(i).copied().unwrap_or(0.0);
                        let from: f32 = lit.iter().map(|(k, c)| k * c.get(i).copied().unwrap_or(0.0)).sum();
                        (b * (amb.get(i).copied().unwrap_or(0.0) + from)).clamp(0.0, 1.0)
                    });
                    if let (Some(dn), Some(cc)) = (near.get_mut(k), colour.get_mut(k)) {
                        *dn = d;
                        *cc = c;
                    }
                }
            }
        }
        let mut tile = Tile { px: vec![0; TILE_BYTES].into_boxed_slice(), version: next_version() };
        let mut any = false;
        let share = 1.0 / (SS * SS) as f32;
        for (k, px) in tile.px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (k % TILE as usize, k / TILE as usize);
            let mut sum = [0.0f32; 4];
            for j in 0..SS as usize {
                for i in 0..SS as usize {
                    let s = (y * SS as usize + j) * n + x * SS as usize + i;
                    if near.get(s).is_some_and(|d| d.is_finite())
                        && let Some(c) = colour.get(s)
                    {
                        sum = [sum[0] + c[0], sum[1] + c[1], sum[2] + c[2], sum[3] + 1.0];
                    }
                }
            }
            if sum[3] > 0.0 {
                any = true;
                for (b, v) in px.iter_mut().zip(sum) {
                    *b = (v * share * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        any.then_some(tile)
    }
}
