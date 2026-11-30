//! Scale / rotate / flip of a layer's pixels (Edit › Transform, as measured): the drawn part (or
//! the selected part) is taken off, mapped through a scale about its box's middle, a turn
//! (clockwise for a positive angle) and a move, resampled, and laid back over what stayed.
//!
//! The box is the part's bounds; the scale is a ratio across and down (negative mirrors), the
//! angle degrees. The free modes (free transform, distort, skew, perspective) place the box's four
//! corners anywhere instead, the pixels following them by a projective map (measured: straight
//! lines stay straight).

use crate::geom::{Affine, IRect, Vec2};
use crate::raster::Raster;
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
    /// Bicubic, each pixel the mean of four samples (shrinking keeps more).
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
        let b = src.painted_bounds();
        let bounds = (!b.is_empty()).then_some([b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32]);
        return (src.clone(), Raster::new(src.width(), src.height()), bounds);
    };
    let mut taken = Raster::new(src.width(), src.height());
    let mut rest = src.clone();
    let area = sel.bounds();
    let mut bounds = IRect::EMPTY;
    for y in area.y0.max(0)..area.y1.min(src.height() as i32) {
        for x in area.x0.max(0)..area.x1.min(src.width() as i32) {
            let k = u32::from(sel.at(x, y));
            if k == 0 {
                continue;
            }
            let p = src.pixel(x as u32, y as u32);
            if p[3] == 0 {
                continue;
            }
            let part = |v: u8| ((u32::from(v) * k + 127) / 255) as u8;
            let off = |v: u8| v - part(v);
            taken.set_pixel(x as u32, y as u32, p.map(part));
            rest.set_pixel(x as u32, y as u32, p.map(off));
            bounds = bounds.union(IRect::new(x, y, x + 1, y + 1));
        }
    }
    rest.drop_clear_tiles();
    let b = (!bounds.is_empty()).then_some([bounds.x0 as f32, bounds.y0 as f32, bounds.x1 as f32, bounds.y1 as f32]);
    (taken, rest, b)
}

/// `taken` placed by `p` and laid over `rest` (both the canvas's size).
pub fn place(taken: &Raster, rest: &Raster, p: &Placement, interp: Interp) -> Raster {
    let mut out = rest.clone();
    let Some(inv) = p.projective().and_then(|h| h.inverse()) else { return out };
    let (w, h) = (rest.width() as i32, rest.height() as i32);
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
    // smaller than it was (the quad's area against the box's)
    let area = |c: [Vec2; 4]| {
        let [p0, p1, p2, p3] = c;
        let a = [(p0, p1), (p1, p2), (p2, p3), (p3, p0)].iter().map(|(u, v)| u.x * v.y - v.x * u.y).sum::<f32>();
        (a / 2.0).abs()
    };
    let shrink = area(corners) < area(p.box_corners());
    for y in (y0.floor() as i32 - 2).max(0)..((y1.ceil() as i32 + 2).min(h)) {
        for x in (x0.floor() as i32 - 2).max(0)..((x1.ceil() as i32 + 2).min(w)) {
            let s = if interp == Interp::Average && shrink {
                let mut acc = [0.0f32; 4];
                for (dx, dy) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
                    let Some(q) = inv.apply(Vec2::new(x as f32 + 0.5 + dx, y as f32 + 0.5 + dy)) else { continue };
                    let v = src.sample(q.x - 0.5, q.y - 0.5, Interp::Bicubic);
                    for (a, b) in acc.iter_mut().zip(v) {
                        *a += b / 4.0;
                    }
                }
                acc
            } else {
                let Some(q) = inv.apply(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)) else { continue };
                src.sample(q.x - 0.5, q.y - 0.5, if interp == Interp::Average { Interp::Bicubic } else { interp })
            };
            let a = s[3].clamp(0.0, 255.0);
            if a < 0.5 {
                continue;
            }
            let src_px = [s[0].clamp(0.0, a), s[1].clamp(0.0, a), s[2].clamp(0.0, a), a].map(|v| v / 255.0);
            let was = out.pixel(x as u32, y as u32).map(|v| f32::from(v) / 255.0);
            let k = 1.0 - src_px[3];
            let over =
                [0, 1, 2, 3].map(|i| src_px.get(i).copied().unwrap_or(0.0) + was.get(i).copied().unwrap_or(0.0) * k);
            out.set_pixel(x as u32, y as u32, over.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
        }
    }
    out.drop_clear_tiles();
    out
}

/// The taken pixels inside their box, read once (premultiplied, as floats).
struct Grid {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    px: Vec<[f32; 4]>,
}

impl Grid {
    fn of(r: &Raster, from: [f32; 4]) -> Grid {
        let (x0, y0) = (from[0].floor() as i32, from[1].floor() as i32);
        let (x1, y1) = (from[2].ceil() as i32, from[3].ceil() as i32);
        let (w, h) = ((x1 - x0).max(0), (y1 - y0).max(0));
        let mut px = Vec::with_capacity((w * h) as usize);
        for y in y0..y1 {
            for x in x0..x1 {
                let inside = x >= 0 && y >= 0 && (x as u32) < r.width() && (y as u32) < r.height();
                let p = if inside { r.pixel(x as u32, y as u32) } else { [0; 4] };
                px.push(p.map(f32::from));
            }
        }
        Grid { x0, y0, w, h, px }
    }

    fn at(&self, x: i32, y: i32) -> [f32; 4] {
        let (u, v) = (x - self.x0, y - self.y0);
        if u < 0 || v < 0 || u >= self.w || v >= self.h {
            return [0.0; 4];
        }
        self.px.get((v * self.w + u) as usize).copied().unwrap_or([0.0; 4])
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

/// Catmull-Rom weights for the four pixels round a point `t` (0..1) past the second.
fn cubic_weights(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [-0.5 * t3 + t2 - 0.5 * t, 1.5 * t3 - 2.5 * t2 + 1.0, -1.5 * t3 + 2.0 * t2 + 0.5 * t, 0.5 * t3 - 0.5 * t2]
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
