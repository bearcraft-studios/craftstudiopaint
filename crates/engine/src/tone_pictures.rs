//! Picture dots for tones: fixed shapes (stars, hearts, flowers and more) drawn upright along the
//! screen. Under half they are dark shapes in each cell's middle; from half they are light shapes
//! on dark at the cells' corners, and from [`PAIRS_FROM`] at the middles too. Each shape has its
//! own share of ink at 15, 50, 60 and 85 % (measured at 10 lines per inch, 600 dpi), and its size
//! at any darkness follows from those: as wide as the darkness under 15 %, then eased between the
//! measured sizes. A light shape at darkness d is as big as the dark one at 1 − d.

use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};
use std::sync::OnceLock;

/// How many picture shapes there are.
pub const COUNT: usize = 17;

/// Each shape's measured share of ink at 15, 50, 60 and 85 %, in the list's order.
const INK: [[f32; 4]; COUNT] = [
    [0.064, 0.515, 0.587, 0.877],
    [0.068, 0.589, 0.656, 0.870],
    [0.035, 0.673, 0.761, 0.933],
    [0.081, 0.500, 0.532, 0.845],
    [0.081, 0.502, 0.533, 0.847],
    [0.070, 0.528, 0.590, 0.866],
    [0.078, 0.536, 0.595, 0.850],
    [0.081, 0.500, 0.535, 0.844],
    [0.069, 0.531, 0.595, 0.868],
    [0.062, 0.598, 0.662, 0.880],
    [0.072, 0.573, 0.617, 0.861],
    [0.089, 0.516, 0.552, 0.829],
    [0.062, 0.568, 0.632, 0.882],
    [0.044, 0.657, 0.732, 0.916],
    [0.058, 0.559, 0.635, 0.889],
    [0.071, 0.524, 0.558, 0.866],
    [0.068, 0.506, 0.586, 0.874],
];

/// From this darkness on, the light shapes sit at the cells' middles as well as their corners
/// (seen at 85 %, not at 60 %; the darkness between is ours).
pub const PAIRS_FROM: f32 = 0.75;

/// Angles the outline is kept at, and the grid a cell is sampled on for the sizes.
const ANGLES: usize = 256;
const GRID: usize = 128;

/// A shape's outline as its reach from the middle at each angle (box half-width 1), and the
/// sizes at which a cell's pixels near its middle are covered, smallest first.
pub(crate) struct Picture {
    reach: [f32; ANGLES],
    order: Vec<f32>,
}

impl Picture {
    fn new(kind: usize) -> Picture {
        let mut reach = [0.0; ANGLES];
        for (i, r) in reach.iter_mut().enumerate() {
            let a = TAU * i as f32 / ANGLES as f32;
            let (s, c) = a.sin_cos();
            // the farthest point inside along the ray, in steps of 1/200
            *r = (1..=300).rev().map(|k| k as f32 * 1.5 / 300.0).find(|&r| inside(kind, r * c, -r * s)).unwrap_or(0.0);
        }
        let mut p = Picture { reach, order: Vec::new() };
        let mut order = Vec::with_capacity(GRID * GRID / 2);
        for j in 0..GRID {
            for i in 0..GRID {
                let (u, v) = ((i as f32 + 0.5) / GRID as f32 - 0.5, (j as f32 + 0.5) / GRID as f32 - 0.5);
                if u.abs() + v.abs() <= 0.5 {
                    order.push(p.size_at(u, v));
                }
            }
        }
        order.sort_by(f32::total_cmp);
        p.order = order;
        p
    }

    /// The size (box half-width, cell widths) at which the shape covers the point (`u`, `v`)
    /// from its middle (`v` down).
    fn size_at(&self, u: f32, v: f32) -> f32 {
        let r = u.hypot(v);
        if r <= 0.0 {
            return 0.0;
        }
        let a = (-v).atan2(u).rem_euclid(TAU) / TAU * ANGLES as f32;
        let i = a.floor() as usize % ANGLES;
        let f = a - a.floor();
        let at = |k: usize| self.reach.get(k % ANGLES).copied().unwrap_or(1.0);
        let reach = at(i) * (1.0 - f) + at(i + 1) * f;
        r / reach.max(1e-6)
    }

    /// The size at which the shape covers `share` of a cell.
    fn size_for(&self, share: f32) -> f32 {
        let k = (share * (GRID * GRID) as f32).round();
        if k < 1.0 {
            return 0.0;
        }
        self.order.get((k as usize).min(self.order.len()) - 1).copied().unwrap_or(0.0)
    }
}

fn pictures() -> &'static [Picture] {
    static ALL: OnceLock<Vec<Picture>> = OnceLock::new();
    ALL.get_or_init(|| (0..COUNT).map(Picture::new).collect())
}

/// The share of a cell a dark shape covers at darkness `x` (0..0.5): its measured shares at
/// 15 % and (as the light shapes of 60 % and 50 % show) at 40 and 50 %, the shape's width eased
/// between them.
fn dark_share(ink: &[f32; 4], x: f32) -> f32 {
    let [i15, i50, i60, _] = *ink;
    let points = [(0.0, 0.0), (0.15, i15), (0.4, 1.0 - i60), (0.5, 1.0 - i50)];
    let x = x.clamp(0.0, 0.5);
    for w in points.windows(2) {
        let [(x0, s0), (x1, s1)] = [w.first(), w.get(1)].map(|p| p.copied().unwrap_or((0.5, 1.0 - i50)));
        if x <= x1 {
            let f = (x - x0) / (x1 - x0);
            let r = s0.sqrt() + (s1.sqrt() - s0.sqrt()) * f;
            return r * r;
        }
    }
    1.0 - i50
}

/// Whether the pixel at (`u`, `v`) in its screen cell (cell widths from the middle, -0.5..0.5,
/// `v` across the screen) is black for picture shape `kind` at darkness `ink`.
pub(crate) fn black(kind: usize, ink: f32, u: f32, v: f32) -> bool {
    let (Some(p), Some(m)) = (pictures().get(kind), INK.get(kind)) else {
        return false;
    };
    // the nearer of the cell's middle and its corners
    let middle = u.abs() + v.abs() <= 0.5;
    let (lu, lv) = if middle { (u, v) } else { (u - 0.5f32.copysign(u), v - 0.5f32.copysign(v)) };
    let size = p.size_at(lu, lv);
    if ink < 0.5 {
        middle && size <= p.size_for(dark_share(m, ink))
    } else if ink < PAIRS_FROM {
        middle || size > p.size_for(dark_share(m, 1.0 - ink))
    } else {
        // two light shapes a cell: each sized so the cell keeps the measured share at 85 %
        let k = (1.0 - m[3]) / 2.0 / m[0].max(1e-3);
        size > p.size_for(dark_share(m, 1.0 - ink) * k)
    }
}

/// Whether (`x`, `y`) (box half-widths from the middle, `y` down) is inside picture shape `kind`.
fn inside(kind: usize, x: f32, y: f32) -> bool {
    let r = x.hypot(y);
    // the angle, upward positive
    let a = (-y).atan2(x);
    let up = PI / 2.0;
    match kind {
        // a ball of ten short spikes
        0 => {
            let f = off_axis(10, a, up) / (PI / 10.0);
            r <= 0.74 + 0.26 * (1.0 - f).powf(2.2)
        }
        // six rounded spokes
        1 => (0..6).any(|k| {
            let s = (45.0 + 60.0 * k as f32).to_radians();
            segment_distance((x, y), (0.84 * s.cos(), -0.84 * s.sin())) <= 0.16
        }),
        // a five-pointed star, a point up
        2 => r <= star_reach(off_axis(5, a, up), 5, 0.42),
        // a rounded pentagon
        3 => r <= 0.86 + 0.14 * (5.0 * off_axis(5, a, up)).cos(),
        // five petals, notched (4..6) or plain (7..9), round to thin
        4..=9 => {
            let (r0, e) = match (kind - 4) % 3 {
                0 => (0.62, 0.5),
                1 => (0.45, 0.9),
                _ => (0.3, 1.5),
            };
            let f = off_axis(5, a, up);
            let mut reach = r0 + (1.0 - r0) * (2.5 * f).cos().abs().powf(e);
            if kind <= 6 {
                reach -= 0.2 * (-(f / 0.09).powi(2)).exp();
            }
            r <= reach
        }
        // four leaves on the diagonals, round or thin
        10 | 11 => {
            let (r0, e, notch) = if kind == 10 { (0.55, 0.45, 0.12) } else { (0.3, 1.1, 0.0) };
            let f = off_axis(4, a, PI / 4.0);
            r <= r0 + (1.0 - r0) * (2.0 * f).cos().abs().powf(e) - notch * (-(f / 0.12).powi(2)).exp()
        }
        // four points on the diagonals: a fat one with almost straight sides, a thin curved one
        12 | 13 => {
            let k = if kind == 12 { 0.8 } else { 0.5 };
            let (p, q) = ((x - y) * FRAC_1_SQRT_2, (x + y) * FRAC_1_SQRT_2);
            p.abs().powf(k) + q.abs().powf(k) <= 1.0
        }
        // a heart, its point down
        14 => heart(x * 1.12, -y * 1.12 + 0.12),
        // three round leaves on a stem
        15 => {
            [(0.0, -0.48), (-0.48, 0.08), (0.48, 0.08)].iter().any(|&(cx, cy)| (x - cx).hypot(y - cy) <= 0.37)
                || x.hypot(y + 0.05) <= 0.3
                || in_triangle((x, y), (0.0, 0.1), (-0.3, 0.95), (0.3, 0.95))
        }
        // a heart upside down on a stem
        16 => heart(x * 1.12, y * 1.12 + 0.32) || in_triangle((x, y), (0.0, 0.35), (-0.3, 0.95), (0.3, 0.95)),
        _ => false,
    }
}

/// The angle from the nearest of `n` axes, the first at `start` (radians, -π/n..π/n).
fn off_axis(n: u32, a: f32, start: f32) -> f32 {
    let k = TAU / n as f32;
    (a - start + k / 2.0).rem_euclid(k) - k / 2.0
}

/// How far a straight-sided star of `n` points (reach 1, inner corners at `inner`) reaches at
/// `f` radians from a point's axis.
fn star_reach(f: f32, n: u32, inner: f32) -> f32 {
    let half = PI / n as f32;
    let (s, c) = f.abs().sin_cos();
    let (ex, ey) = (inner * half.cos() - 1.0, inner * half.sin());
    // where the ray at f meets the side from the point (1, 0) to the inner corner
    ey / (c * ey - s * ex)
}

fn segment_distance((px, py): (f32, f32), (bx, by): (f32, f32)) -> f32 {
    let t = ((px * bx + py * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    (px - t * bx).hypot(py - t * by)
}

fn in_triangle(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let side =
        |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1);
    let (d1, d2, d3) = (side(p, a, b), side(p, b, c), side(p, c, a));
    !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
}

/// The heart curve (x² + y² − 1)³ ≤ x² y³, `y` up.
fn heart(x: f32, y: f32) -> bool {
    (x * x + y * y - 1.0).powi(3) - x * x * y.powi(3) <= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_fit_their_box_and_grow_with_their_share() {
        for kind in 0..COUNT {
            let p = &pictures()[kind];
            // every outline reaches out at every angle and stays near its box
            assert!(p.reach.iter().all(|&r| r > 0.05 && r <= 1.5), "{kind}");
            // more share, bigger shape
            let sizes: Vec<f32> = [0.01, 0.05, 0.1, 0.2, 0.3, 0.45].map(|s| p.size_for(s)).to_vec();
            assert!(sizes.windows(2).all(|w| w[0] < w[1]), "{kind}: {sizes:?}");
            assert_eq!(p.size_for(0.0), 0.0);
        }
        // the dark share passes through the measured points
        let m = &INK[14];
        assert!((dark_share(m, 0.15) - 0.058).abs() < 1e-6);
        assert!((dark_share(m, 0.4) - (1.0 - 0.635)).abs() < 1e-6);
        assert!((dark_share(m, 0.5) - (1.0 - 0.559)).abs() < 1e-6);
        // under 15 % the width follows the darkness: a quarter of the share at half the darkness
        assert!((dark_share(m, 0.075) - 0.058 / 4.0).abs() < 1e-6);
    }

    #[test]
    fn the_star_points_up_and_the_heart_down() {
        let (star, heart) = (&pictures()[2], &pictures()[14]);
        // the star reaches farthest straight up and at 72° steps from it
        let at = |p: &Picture, deg: f32| p.reach[((deg / 360.0 * ANGLES as f32).round() as usize) % ANGLES];
        assert!(at(star, 90.0) > 0.95 && at(star, 162.0) > 0.95 && at(star, 126.0) < 0.5);
        // the heart's point is at the bottom, its notch at the top
        assert!(at(heart, 270.0) > at(heart, 90.0) + 0.15);
    }
}
