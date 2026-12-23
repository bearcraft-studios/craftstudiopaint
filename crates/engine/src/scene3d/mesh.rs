//! The primitives' shapes, made here: triangles over points, each point with its normal (flat
//! faces repeat their corners with the face's normal; round sides share smooth normals).

use std::f32::consts::{PI, TAU};

use super::{Primitive, V3};

/// Half a primitive's size, units (a primitive is 100 across).
const HALF: f32 = 50.0;
/// Sides from which a prism's side is drawn smooth (a cylinder) rather than faceted (GUESS).
const SMOOTH_FROM: u32 = 12;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub points: Vec<V3>,
    pub normals: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
}

impl Mesh {
    /// Primitive `shape` of `divisions` (clamped to its range) in its own terms: standing on the
    /// ground (`y` 0) round the upright through the origin.
    pub fn of(shape: Primitive, divisions: u32) -> Mesh {
        let (lo, hi) = shape.divisions_range();
        let n = divisions.clamp(lo, hi);
        let mut m = Mesh::default();
        match shape {
            Primitive::Cube => {
                let c = |x: f32, y: f32, z: f32| V3::new(x * HALF, HALF + y * HALF, z * HALF);
                // each face's corners counter-clockwise seen from outside
                let faces = [
                    [c(-1., -1., 1.), c(1., -1., 1.), c(1., 1., 1.), c(-1., 1., 1.)],
                    [c(1., -1., -1.), c(-1., -1., -1.), c(-1., 1., -1.), c(1., 1., -1.)],
                    [c(1., -1., 1.), c(1., -1., -1.), c(1., 1., -1.), c(1., 1., 1.)],
                    [c(-1., -1., -1.), c(-1., -1., 1.), c(-1., 1., 1.), c(-1., 1., -1.)],
                    [c(-1., 1., 1.), c(1., 1., 1.), c(1., 1., -1.), c(-1., 1., -1.)],
                    [c(-1., -1., -1.), c(1., -1., -1.), c(1., -1., 1.), c(-1., -1., 1.)],
                ];
                for f in faces {
                    m.face(&f);
                }
            }
            Primitive::Sphere => {
                let rings = (n / 2).max(2);
                let centre = V3::new(0.0, HALF, 0.0);
                for i in 0..=rings {
                    let lat = PI * i as f32 / rings as f32;
                    for j in 0..=n {
                        let lon = TAU * j as f32 / n as f32;
                        let d = V3::new(lat.sin() * lon.sin(), lat.cos(), lat.sin() * lon.cos());
                        m.points.push(centre + d * HALF);
                        m.normals.push(d);
                    }
                }
                let row = n + 1;
                for i in 0..rings {
                    for j in 0..n {
                        let (a, b) = (i * row + j, (i + 1) * row + j);
                        // the poles' rows each lose the triangle that would close up on them
                        if i + 1 < rings {
                            m.tris.push([a, b, b + 1]);
                        }
                        if i > 0 {
                            m.tris.push([a, b + 1, a + 1]);
                        }
                    }
                }
            }
            Primitive::Prism => {
                let ring = |y: f32| corners(n, y);
                let (bottom, top) = (ring(0.0), ring(2.0 * HALF));
                let mut b = bottom.clone();
                b.reverse();
                m.face(&b);
                m.face(&top);
                if n >= SMOOTH_FROM {
                    let base = m.points.len() as u32;
                    for k in 0..=n as usize {
                        let a = TAU * k as f32 / n as f32;
                        let d = V3::new(a.sin(), 0.0, a.cos());
                        m.points.extend([d * HALF, d * HALF + V3::new(0.0, 2.0 * HALF, 0.0)]);
                        m.normals.extend([d, d]);
                    }
                    for k in 0..n {
                        let (p, q) = (base + 2 * k, base + 2 * k + 2);
                        m.tris.extend([[p, q, q + 1], [p, q + 1, p + 1]]);
                    }
                } else {
                    for k in 0..n as usize {
                        let k2 = (k + 1) % n as usize;
                        if let (Some(&a), Some(&b), Some(&c), Some(&d)) =
                            (bottom.get(k), bottom.get(k2), top.get(k2), top.get(k))
                        {
                            m.face(&[a, b, c, d]);
                        }
                    }
                }
            }
            Primitive::Pyramid => {
                let mut base = corners(n, 0.0);
                let apex = V3::new(0.0, 2.0 * HALF, 0.0);
                for k in 0..base.len() {
                    if let (Some(&a), Some(&b)) = (base.get(k), base.get((k + 1) % base.len())) {
                        m.face(&[a, b, apex]);
                    }
                }
                base.reverse();
                m.face(&base);
            }
            Primitive::Plane => {
                let c = |x: f32, y: f32| V3::new(x * HALF, HALF + y * HALF, 0.0);
                m.face(&[c(-1., -1.), c(1., -1.), c(1., 1.), c(-1., 1.)]);
            }
            Primitive::Polygon => {
                let ring: Vec<V3> = (0..n)
                    .map(|k| {
                        let a = TAU * k as f32 / n as f32;
                        V3::new(-a.sin() * HALF, HALF + a.cos() * HALF, 0.0)
                    })
                    .collect();
                m.face(&ring);
            }
        }
        m
    }

    /// A shape's box in its own terms (its lowest and highest corner).
    pub fn bounds_of(shape: Primitive) -> (V3, V3) {
        match shape {
            Primitive::Plane | Primitive::Polygon => (V3::new(-HALF, 0.0, 0.0), V3::new(HALF, 2.0 * HALF, 0.0)),
            _ => (V3::new(-HALF, 0.0, -HALF), V3::new(HALF, 2.0 * HALF, HALF)),
        }
    }

    /// A flat convex face over `corners` (counter-clockwise seen from outside), as a fan.
    fn face(&mut self, corners: &[V3]) {
        let (Some(&a), Some(&b), Some(&c)) = (corners.first(), corners.get(1), corners.get(2)) else { return };
        let n = (b - a).cross(c - a).unit();
        let base = self.points.len() as u32;
        for p in corners {
            self.points.push(*p);
            self.normals.push(n);
        }
        for k in 1..corners.len().saturating_sub(1) as u32 {
            self.tris.push([base, base + k, base + k + 1]);
        }
    }
}

/// `n` corners round the upright at height `y`, radius half a primitive, counter-clockwise seen
/// from above; a flat side facing the front.
fn corners(n: u32, y: f32) -> Vec<V3> {
    let start = PI / n.max(1) as f32;
    (0..n)
        .map(|k| {
            let a = start + TAU * k as f32 / n as f32;
            V3::new(a.sin() * HALF, y, a.cos() * HALF)
        })
        .collect()
}
