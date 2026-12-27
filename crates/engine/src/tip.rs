//! One dab's shape: how much of each pixel round it the tip covers.
//!
//! A hard circle is solid to its rim, faded over the anti-aliasing's width just inside it (none:
//! each pixel in or out by its centre); a soft one is full out to a share of its reach that falls
//! with the hardness, then fades by a quadratic S curve to nothing at its reach, which lies past
//! the rim the softer it is (see [`soft_falloff`]). A dab under two pixels wide is drawn two pixels wide, its
//! coverage scaled by its size; without anti-aliasing it covers the pixels whose middles it covers,
//! however small. A picture tip
//! is read from its picture, scaled so the picture's side is the brush size: a small one, weakly or
//! middling anti-aliased, at four places within each pixel (see [`Shape::fine`]). Either may be squashed
//! by the thickness (across or up and down, before turning) and turned by the angle.
//!
//! A dab is laid a row of pixels at a time ([`Laid`]): the same sums as pixel by pixel
//! ([`Shape::coverage_turned`]), written so that the processor takes several pixels at once, and with the
//! parts of a dab it covers whole or not at all known without working them out.

use crate::geom::{IRect, Vec2};
use crate::materials::{TipField, TipImage};
use crate::rows::{ROW, Row};

/// A dab's shape, ready to rasterise.
#[derive(Clone, Copy, Debug)]
pub struct Shape<'a> {
    /// Half the brush size here, pixels.
    pub radius: f32,
    /// The thickness's share (1: unsquashed).
    pub thickness: f32,
    /// The thickness squashes up and down (else across).
    pub vertical: bool,
    /// Radians, clockwise on the canvas.
    pub angle: f32,
    /// 0..1 (circle only).
    pub hardness: f32,
    /// The anti-aliasing's width, pixels (0: none).
    pub edge: f32,
    pub picture: Option<&'a TipImage>,
    pub flip_x: bool,
    pub flip_y: bool,
    /// A ribbon's piece, ending at the dab's centre.
    pub strip: Option<Strip>,
}

/// A piece of a ribbon: a length of its picture bent along the line between two points of it, each end
/// square to the line there, so that one piece starts where the last ended however the line bends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    /// Where it starts, from where it ends (the dab's centre), canvas pixels.
    pub start: (f32, f32),
    /// The sine and cosine of the line's angle there (the dab's angle is the line's where it ends).
    pub start_way: (f32, f32),
    /// Half its width where it starts and where it ends, pixels.
    pub halves: (f32, f32),
    /// How far along the picture it starts and ends, 0..1.
    pub along: (f32, f32),
    /// The picture's quarter turns: none with its height along the line, its head first and its left on
    /// the right of the way; one with its width along the line, upright on one drawn to the right.
    pub turns: u8,
}

impl Strip {
    /// The same piece `k` times as large.
    pub fn scaled(self, k: f32) -> Self {
        let by = |(a, b): (f32, f32)| (a * k, b * k);
        Self { start: by(self.start), halves: by(self.halves), ..self }
    }

    /// Half its width where it starts and where it ends as it is laid (`least` at the least), each along the
    /// line's right there; the line at its end runs the way of sine `s` and cosine `c`.
    fn sides(&self, s: f32, c: f32, least: f32) -> [(f32, f32); 2] {
        let (s0, c0) = self.start_way;
        let (h0, h1) = (self.halves.0.max(least), self.halves.1.max(least));
        [(-s0 * h0, c0 * h0), (-s * h1, c * h1)]
    }

    /// Where the point (`dx`, `dy`) from its end falls, the line there running the way of sine `s` and
    /// cosine `c`: how far on in the piece (0..1) and how far off the line, -1..1 from its left edge to its
    /// right one; none off the piece. It lies between the four corners its two ends make, its edges straight
    /// from one end to the other (read), however far the line turns in it; where a sharp turn folds it over
    /// itself the fold counts too, under what lies flat.
    fn place(&self, dx: f32, dy: f32, s: f32, c: f32, least: f32) -> Option<(f32, f32)> {
        let cross = |a: (f32, f32), b: (f32, f32)| a.0 * b.1 - a.1 * b.0;
        let from = self.start;
        let p = (dx - from.0, dy - from.1);
        let [w0, w1] = self.sides(s, c, least);
        let w = (w1.0 - w0.0, w1.1 - w0.1);
        // the share t of the way at which the point lies on the line from the left edge to the right one:
        // k + l t + m t² = 0
        let (k, l, m) = (cross(p, w0), cross(p, w) + cross(from, w0), cross(from, w));
        let root = (l * l - 4.0 * k * m).sqrt();
        if root.is_nan() {
            return None;
        }
        // (each written so that it doesn't take two like numbers from each other)
        let flat = if l <= 0.0 { 2.0 * k / (root - l) } else { -(l + root) / (2.0 * m) };
        let folded = if l <= 0.0 { (root - l) / (2.0 * m) } else { -2.0 * k / (l + root) };
        // (the two that meet at an end share it by a hair, so that no pixel there falls between them)
        let hair = 1e-3 / from.0.hypot(from.1).max(1e-3);
        let on = |t: f32| {
            if !(-hair..=1.0 + hair).contains(&t) {
                return None;
            }
            let t = t.clamp(0.0, 1.0);
            let side = (w0.0 + w.0 * t, w0.1 + w.1 * t);
            let off = (p.0 + from.0 * t, p.1 + from.1 * t);
            let off = (off.0 * side.0 + off.1 * side.1) / (side.0 * side.0 + side.1 * side.1);
            (off.abs() <= 1.0).then_some((t, off))
        };
        on(flat).or_else(|| on(folded))
    }

    /// The point of the picture (0..1 across it and down it) `along` it and `off` the line, -1..1 from
    /// its left side to its right.
    fn turned(&self, along: f32, off: f32) -> (f32, f32) {
        let right = 0.5 + off / 2.0;
        match self.turns % 4 {
            0 => (1.0 - right, along),
            1 => (along, right),
            2 => (right, 1.0 - along),
            _ => (1.0 - along, 1.0 - right),
        }
    }

    /// The farthest it reaches from its end left, up, right and down, pixels, the line there running the
    /// way of sine `s` and cosine `c`: to its four corners, as it lies between them.
    fn bounds(&self, s: f32, c: f32) -> [f32; 4] {
        let [w0, w1] = self.sides(s, c, 1.0);
        let mut most = [0.0f32; 4];
        for (at, side) in [(self.start, w0), ((0.0, 0.0), w1)] {
            for (x, y) in [(at.0 - side.0, at.1 - side.1), (at.0 + side.0, at.1 + side.1)] {
                for (m, v) in most.iter_mut().zip([-x, -y, x, y]) {
                    *m = m.max(v);
                }
            }
        }
        most
    }

    /// The picture lies with its height along the line (else its width).
    pub fn upright(&self) -> bool {
        self.turns.is_multiple_of(2)
    }
}

/// The widest anti-aliasing whose small dabs are read at four places a pixel: the middle one's (the strong
/// one's are soft, as fitted).
const MOST_FINE: f32 = 2.6;
/// The weak anti-aliasing's: the whole picture is read however small the dab.
const MOST_WHOLE: f32 = 1.6;

/// How far from a pixel's middle, across and down, the four places lie that a small dab's picture is read
/// at.
const FOUR: [(f32, f32); 4] = [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)];

impl<'a> Shape<'a> {
    /// The copy of the picture a dab of half size `r` is read from at four places in each of its pixels (the
    /// picture's own pixel at each, the four averaged): the whole picture with the weak anti-aliasing, the
    /// smallest copy at least as wide as the dab with the middle one (read: so a small dab of a rough
    /// picture stays rough, its dense specks dense, where a smaller copy is an even grey that a paper on
    /// each dab takes away whole). None where the dab is as large as the picture or larger, and with
    /// another anti-aliasing.
    fn fine(&self, r: f32) -> Option<&'a TipField> {
        if self.edge <= 0.0 || self.edge > MOST_FINE {
            return None;
        }
        self.picture?.finer(2.0 * r, self.edge <= MOST_WHOLE)
    }
}

impl Shape<'_> {
    /// The pixels it may reach, its centre at `at`.
    pub fn area(&self, at: Vec2) -> IRect {
        let Some(p) = &self.strip else { return IRect::around(at, self.reach()) };
        let (s, c) = self.angle.sin_cos();
        let [left, up, right, down] = p.bounds(s, c);
        IRect::new(
            (at.x - left).floor() as i32,
            (at.y - up).floor() as i32,
            (at.x + right).ceil() as i32,
            (at.y + down).ceil() as i32,
        )
    }

    /// How far from its centre the dab may reach, pixels.
    pub fn reach(&self) -> f32 {
        if let Some(p) = &self.strip {
            return p.start.0.hypot(p.start.1) + p.halves.0.max(p.halves.1).max(1.0) + 1.0;
        }
        let r = self.radius.max(1.0);
        let t = if self.thickness.is_finite() { self.thickness.max(1.0) } else { 1.0 };
        // a picture's corners reach out to its diagonal; a soft circle's band past its rim
        let out = if self.picture.is_some() { std::f32::consts::SQRT_2 } else { soft_reach(self.hardness) };
        r * t * out + 1.0
    }

    /// The scale of each axis in the tip's own frame (across, up and down).
    fn scales(&self) -> (f32, f32) {
        let t = if self.thickness.is_finite() && self.thickness > 0.0 { self.thickness.max(0.01) } else { 1.0 };
        if self.vertical { (1.0, 1.0 / t) } else { (1.0 / t, 1.0) }
    }

    /// How much of the pixel whose centre is (`dx`, `dy`) from the dab's centre the dab covers.
    pub fn coverage(&self, dx: f32, dy: f32) -> f32 {
        let (s, c) = self.angle.sin_cos();
        self.coverage_turned(dx, dy, s, c)
    }

    /// [`Shape::coverage`] with the angle's sine `s` and cosine `c` worked out once for the dab.
    pub fn coverage_turned(&self, dx: f32, dy: f32, s: f32, c: f32) -> f32 {
        if !(dx.is_finite() && dy.is_finite() && self.radius.is_finite() && self.radius > 0.0) {
            return 0.0;
        }
        if let (Some(strip), Some(p)) = (&self.strip, self.picture) {
            let Some((tu, tv, footprint, share)) = self.strip_place(strip, p, dx, dy, s, c) else { return 0.0 };
            return p.sample(tu, tv, footprint) * share;
        }
        // a dab under two pixels wide: drawn two pixels wide, its coverage scaled by its size
        // (measured); without anti-aliasing, all or nothing at its own size: a pixel whose middle
        // it covers (measured: a 1 px click between pixels draws nothing, 1.5 to 2.5 px a 2 x 2
        // block; the sand's sub-pixel grains single pixels)
        let (r, area) = if self.radius >= 1.0 || self.edge <= 0.0 { (self.radius, 1.0) } else { (1.0, self.radius) };
        let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
        let (su, sv) = self.scales();
        let (u, v) = (u * su, v * sv);
        let cover = match self.picture {
            None => circle(u, v, su, sv, r, self.hardness, self.edge),
            Some(p) => {
                if let Some(f) = self.fine(r) {
                    // (summed as a row of them is, so that both fall on the same pixels of the picture)
                    let four = FOUR.map(|(x, y)| {
                        let (mu, mv) = (dy * s + x * c + y * s, dy * c + y * c - x * s);
                        let tu = 0.5 + (dx * c + mu) * su / (2.0 * r);
                        let tv = 0.5 + (-dx * s + mv) * sv / (2.0 * r);
                        let (tu, tv) = self.flipped(tu, tv);
                        f.at(tu, tv)
                    });
                    return four.iter().sum::<f32>() * (area / 4.0);
                }
                let (tu, tv) = self.picture_place(u, v, r);
                // anti-aliased, read from the copy as fine as the dab's pixels along its longer side
                // (a squashed picture keeps its crisp rim: measured, the stipple's 30 x 9 px marks);
                // without, the full picture at each pixel's middle, as it is there (measured: the
                // hatching's fine lines still specks in its small preview; the bleeding ink's soft
                // particles leaving its band's edges soft, falling over 12-20 px)
                let footprint = if self.edge > 0.0 { su.min(sv) / (2.0 * r) } else { 0.0 };
                p.sample(tu, tv, footprint)
            }
        };
        cover * area
    }

    /// The tip picture's own tone at the pixel whose centre is (`dx`, `dy`) from the dab's centre
    /// (see [`crate::materials::TipImage::tone`]): none for a circle or a picture of one colour.
    pub fn tone_turned(&self, dx: f32, dy: f32, s: f32, c: f32) -> Option<f32> {
        let p = self.picture.filter(|p| p.has_tone())?;
        if !(dx.is_finite() && dy.is_finite() && self.radius.is_finite() && self.radius > 0.0) {
            return None;
        }
        if let Some(strip) = &self.strip {
            let (tu, tv, ..) = self.strip_place(strip, p, dx, dy, s, c)?;
            return p.tone(tu, tv);
        }
        let r = if self.radius >= 1.0 || self.edge <= 0.0 { self.radius } else { 1.0 };
        let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
        let (su, sv) = self.scales();
        let (tu, tv) = self.picture_place(u * su, v * sv, r);
        p.tone(tu, tv)
    }

    /// Where in the picture (0..1 across it) the point `u`, `v` of the tip's own frame (scaled)
    /// falls, the flips taken into account.
    fn picture_place(&self, u: f32, v: f32, r: f32) -> (f32, f32) {
        self.flipped(0.5 + u / (2.0 * r), 0.5 + v / (2.0 * r))
    }

    fn flipped(&self, u: f32, v: f32) -> (f32, f32) {
        (if self.flip_x { 1.0 - u } else { u }, if self.flip_y { 1.0 - v } else { v })
    }

    /// Where in its picture's square the point (`dx`, `dy`) from a ribbon's end falls, how much of the
    /// square a canvas pixel spans there, and the share of its paint a strip drawn wider than it is keeps
    /// (under two pixels, as a dab is); none off the strip.
    fn strip_place(
        &self,
        strip: &Strip,
        p: &TipImage,
        dx: f32,
        dy: f32,
        s: f32,
        c: f32,
    ) -> Option<(f32, f32, f32, f32)> {
        let least = if self.edge > 0.0 { 1.0 } else { 0.0 };
        let (at, off) = strip.place(dx, dy, s, c, least)?;
        let mix = |(a, b): (f32, f32)| a + (b - a) * at;
        let half = mix(strip.halves);
        let wide = mix((strip.halves.0.max(least), strip.halves.1.max(least)));
        if half <= 0.0 {
            return None;
        }
        let (u, v) = strip.turned(mix(strip.along), off);
        let (u, v) = self.flipped(u, v);
        let (across, down) = p.fills().shares();
        // as fine as the picture's pixels lie along or across the line, the finer of the two
        let longest = 2.0 * self.radius * self.thickness.max(1.0);
        let side = if strip.upright() { across } else { down };
        let footprint = if self.edge > 0.0 { side / longest.max(2.0) } else { 0.0 };
        let (tu, tv) = p.end_to_end(u, v, strip.upright(), footprint);
        Some((tu, tv, footprint, half / wide))
    }
}

/// Added to a number no larger than a few million it leaves no part of a whole: taken away again, what
/// remains is the whole number nearest.
const WHOLES: f32 = 12_582_912.0;

/// What a dab covers of a part of the canvas, as far as is known without working it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Covers {
    Nothing,
    /// Every pixel whole.
    All,
    Some,
}

/// How a shape's coverage is worked out.
#[derive(Clone, Copy, Debug)]
enum How<'a> {
    Nothing,
    /// A soft circle: its reach and the share of that it is full to.
    Soft {
        reach: f32,
        full: f32,
    },
    /// A hard circle and the width of its edge (0: none).
    Hard {
        edge: f32,
    },
    Picture(&'a TipField),
    /// A picture read at four places in each pixel ([`Shape::fine`]).
    Fine(&'a TipField),
    /// A ribbon's piece: pixel by pixel.
    Strip,
}

/// A shape at its place on the canvas, ready to cover rows of pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Laid<'a> {
    pub shape: Shape<'a>,
    pub x: f32,
    pub y: f32,
    pub sin: f32,
    pub cos: f32,
    /// Half its size as it is drawn, and what its coverage is scaled by.
    r: f32,
    area: f32,
    squash: (f32, f32),
    how: How<'a>,
}

/// A row's pixels across a dab, the same for every row of a tile.
pub(crate) struct Across {
    x0: i32,
    step: i32,
    /// How many of the row's numbers are worked out (some past those asked for).
    n: usize,
    /// Each pixel's share of the place in the dab's own frame.
    u: Row,
    v: Row,
}

/// `n` made up to whole groups of pixels.
fn grouped(n: usize) -> usize {
    n.next_multiple_of(8).min(ROW)
}

impl<'a> Shape<'a> {
    /// The shape laid with its centre at (`x`, `y`).
    pub(crate) fn laid(self, x: f32, y: f32) -> Laid<'a> {
        let (sin, cos) = self.angle.sin_cos();
        let whole = self.radius >= 1.0 || self.edge <= 0.0;
        let (r, area) = if whole { (self.radius, 1.0) } else { (1.0, self.radius) };
        let (su, sv) = self.scales();
        let sound = x.is_finite() && y.is_finite() && sin.is_finite() && self.radius.is_finite() && self.radius > 0.0;
        let how = match self.picture {
            _ if !sound => How::Nothing,
            Some(_) if self.strip.is_some() => How::Strip,
            Some(p) => {
                if let Some(f) = self.fine(r) {
                    return Laid { shape: self, x, y, sin, cos, r, area, squash: (su, sv), how: How::Fine(f) };
                }
                let footprint = if self.edge > 0.0 { su.min(sv) / (2.0 * r) } else { 0.0 };
                p.field(footprint).filter(|f| f.side() > 0).map_or(How::Nothing, How::Picture)
            }
            None => {
                let reach = soft_reach(self.hardness) * r;
                let full = 1.3 * hardness_of(self.hardness) - 0.3;
                if (1.0 - full) * reach >= 1.0 {
                    How::Soft { reach, full }
                } else {
                    let edge = if self.edge > 0.0 { self.edge.min(r / su.max(sv).max(1.0)) } else { 0.0 };
                    How::Hard { edge }
                }
            }
        };
        Laid { shape: self, x, y, sin, cos, r, area, squash: (su, sv), how }
    }
}

impl Laid<'_> {
    /// The pixels `x0`, `x0 + step`, ... (`n` of them) of a row.
    pub fn across(&self, x0: i32, step: i32, n: usize) -> Across {
        let n = grouped(n);
        let (mut u, mut v) = ([0.0; ROW], [0.0; ROW]);
        u.iter_mut().zip(&mut v).enumerate().take(n).for_each(|(i, (u, v))| {
            let dx = (x0 + i as i32 * step) as f32 + 0.5 - self.x;
            *u = dx * self.cos;
            *v = -dx * self.sin;
        });
        Across { x0, step, n, u, v }
    }

    /// How much of each pixel `a` of row `y` the dab covers ([`Shape::coverage_turned`], to the bit).
    pub fn row(&self, a: &Across, y: i32, out: &mut Row) {
        let dy = y as f32 + 0.5 - self.y;
        let (us, vs) = (dy * self.sin, dy * self.cos);
        let (su, sv) = self.squash;
        let (r, area) = (self.r, self.area);
        let own = out.iter_mut().zip(&a.u).zip(&a.v).take(a.n);
        let own = own.map(|((o, u), v)| (o, (u + us) * su, (v + vs) * sv));
        match self.how {
            How::Nothing => out.fill(0.0),
            How::Soft { reach, full } => {
                own.for_each(|(o, u, v)| {
                    let x = (u * u + v * v).sqrt() / reach;
                    let t = ((x - full) / (1.0 - full)).clamp(0.0, 1.0);
                    let near = 1.0 - 2.0 * t * t;
                    let far = 2.0 * (1.0 - t) * (1.0 - t);
                    let fall = if t < 0.5 { near } else { far };
                    let c = if x <= full { 1.0 } else { fall };
                    let c = if x < 1.0 { c } else { 0.0 };
                    *o = c * area;
                });
            }
            How::Hard { edge } if edge > 0.0 && su == 1.0 && sv == 1.0 => {
                own.for_each(|(o, u, v)| {
                    let d = (u * u + v * v).sqrt();
                    *o = (-(d - r) / edge).clamp(0.0, 1.0) * area;
                });
            }
            How::Hard { edge } => {
                own.for_each(|(o, u, v)| {
                    let d = (u * u + v * v).sqrt();
                    let (gu, gv) = (su * u, sv * v);
                    let grad = if d > 1e-6 { (gu * gu + gv * gv).sqrt() / d } else { su.max(sv) };
                    let to_rim = (d - r) / grad.max(1e-6);
                    let soft = (-to_rim / edge).clamp(0.0, 1.0);
                    let hard = if to_rim < 0.0 { 1.0 } else { 0.0 };
                    let c = if edge > 0.0 { soft } else { hard };
                    *o = c * area;
                });
            }
            How::Picture(p) => self.picture_row(p, a, us, vs, out),
            How::Fine(p) => self.fine_row(p, a, us, vs, out),
            How::Strip => {
                for (i, o) in out.iter_mut().enumerate().take(a.n) {
                    let dx = (a.x0 + i as i32 * a.step) as f32 + 0.5 - self.x;
                    *o = self.shape.coverage_turned(dx, dy, self.sin, self.cos).max(0.0);
                }
            }
        }
    }

    /// A picture's row: where each pixel falls in the picture, the four of the picture's pixels round
    /// that, and what is between them.
    fn picture_row(&self, p: &TipField, a: &Across, us: f32, vs: f32, out: &mut Row) {
        let side = p.side() as f32;
        let wide = p.side() + 2;
        let across = 2.0 * self.r;
        let (su, sv) = self.squash;
        let (flip_x, flip_y) = (self.shape.flip_x, self.shape.flip_y);
        let n = a.n;
        let (mut tx, mut ty, mut inside) = ([0.0f32; ROW], [0.0f32; ROW], [0.0f32; ROW]);
        let (mut xi, mut yi) = ([0u32; ROW], [0u32; ROW]);
        // a place within the picture, from its first pixel's middle: the whole pixels before it (counted
        // from the clear one round the picture) and the share past them
        let place = |t: f32| {
            let f = (t * side - 0.5).clamp(-0.5, side - 0.5);
            let near = (f + WHOLES) - WHOLES;
            let under = if near > f { near - 1.0 } else { near };
            ((under + 1.0 + WHOLES).to_bits().wrapping_sub(WHOLES.to_bits()), f - under)
        };
        let to = tx.iter_mut().zip(&mut ty).zip(&mut inside).zip(&mut xi).zip(&mut yi);
        to.zip(a.u.iter().zip(&a.v)).take(n).for_each(|(((((tx, ty), inside), xi), yi), (u, v))| {
            let (tu, tv) = (0.5 + (u + us) * su / across, 0.5 + (v + vs) * sv / across);
            let tu = if flip_x { 1.0 - tu } else { tu };
            let tv = if flip_y { 1.0 - tv } else { tv };
            let within = (0.0..=1.0).contains(&tu) & (0.0..=1.0).contains(&tv);
            *inside = if within { 1.0 } else { 0.0 };
            (*xi, *tx) = place(tu);
            (*yi, *ty) = place(tv);
        });
        let mut four = [[0.0f32; ROW]; 4];
        let [a0, b0, a1, b1] = &mut four;
        let px = p.px();
        for ((((a0, b0), a1), b1), (x, y)) in a0.iter_mut().zip(b0).zip(a1).zip(b1).zip(xi.iter().zip(&yi)).take(n) {
            let at = *y as usize * wide + *x as usize;
            if let (Some([a, b]), Some([c, d])) = (
                px.get(at..).and_then(<[f32]>::first_chunk::<2>),
                px.get(at + wide..).and_then(<[f32]>::first_chunk::<2>),
            ) {
                (*a0, *b0, *a1, *b1) = (*a, *b, *c, *d);
            }
        }
        let [a0, b0, a1, b1] = &four;
        let corners = a0.iter().zip(b0).zip(a1.iter().zip(b1));
        let places = tx.iter().zip(&ty).zip(&inside);
        let area = self.area;
        out.iter_mut().zip(corners).zip(places).take(n).for_each(|((o, ((a, b), (c, d))), ((tx, ty), inside))| {
            let top = a + (b - a) * tx;
            let bottom = c + (d - c) * tx;
            *o = (top + (bottom - top) * ty) * inside * area;
        });
    }

    /// A small picture's row: at four places in each pixel the picture's own pixel there, averaged.
    fn fine_row(&self, p: &TipField, a: &Across, us: f32, vs: f32, out: &mut Row) {
        let side = p.side() as f32;
        let wide = p.side() + 2;
        let across = 2.0 * self.r;
        let (su, sv) = self.squash;
        let (flip_x, flip_y) = (self.shape.flip_x, self.shape.flip_y);
        let n = a.n;
        let px = p.px();
        let mut sum = [0.0f32; ROW];
        let mut at = [0u32; ROW];
        for (x, y) in FOUR {
            let (mu, mv) = (us + x * self.cos + y * self.sin, vs + y * self.cos - x * self.sin);
            at.iter_mut().zip(a.u.iter().zip(&a.v)).take(n).for_each(|(at, (u, v))| {
                let (tu, tv) = (0.5 + (u + mu) * su / across, 0.5 + (v + mv) * sv / across);
                let tu = if flip_x { 1.0 - tu } else { tu };
                let tv = if flip_y { 1.0 - tv } else { tv };
                // (counted from the clear pixel round the picture: off it, that one)
                let xi = (tu * side + 1.0).clamp(0.0, side + 1.0) as u32;
                let yi = (tv * side + 1.0).clamp(0.0, side + 1.0) as u32;
                *at = yi * wide as u32 + xi;
            });
            for (sum, at) in sum.iter_mut().zip(&at).take(n) {
                *sum += px.get(*at as usize).copied().unwrap_or(0.0);
            }
        }
        let share = self.area / 4.0;
        out.iter_mut().zip(&sum).take(n).for_each(|(o, sum)| *o = sum * share);
    }

    /// What the dab covers of the pixels `x0`..`x1`, `y0`..`y1` (their middles), as far as is known
    /// without working it out.
    pub fn covers(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> Covers {
        // the outermost pixels' middles from the dab's
        let (l, r) = (x0 as f32 + 0.5 - self.x, (x1 - 1) as f32 + 0.5 - self.x);
        let (t, b) = (y0 as f32 + 0.5 - self.y, (y1 - 1) as f32 + 0.5 - self.y);
        let (su, sv) = self.squash;
        let corners = [(l, t), (r, t), (l, b), (r, b)]
            .map(|(dx, dy)| ((dx * self.cos + dy * self.sin) * su, (-dx * self.sin + dy * self.cos) * sv));
        // (to spare: far more than the sums are ever off by)
        let spare = 0.01 + 1e-4 * self.r;
        match self.how {
            How::Nothing => Covers::Nothing,
            How::Strip => Covers::Some,
            How::Soft { .. } | How::Hard { .. } => {
                let (out, full) = match self.how {
                    How::Soft { reach, full } => (reach, full * reach),
                    How::Hard { edge } => (self.r, self.r - edge * su.max(sv)),
                    _ => (f32::MAX, 0.0),
                };
                let near = l.max(-r).max(0.0).hypot(t.max(-b).max(0.0)) * su.min(sv);
                if near > out + spare {
                    return Covers::Nothing;
                }
                let far = corners.iter().fold(0.0f32, |m, (u, v)| m.max(u.hypot(*v)));
                if far < full - spare && self.area == 1.0 { Covers::All } else { Covers::Some }
            }
            How::Picture(p) | How::Fine(p) => {
                let span = |at: [f32; 4], flip: bool| {
                    let at = at.map(|c| 0.5 + c / (2.0 * self.r)).map(|t| if flip { 1.0 - t } else { t });
                    at.iter().fold((f32::MAX, f32::MIN), |(lo, hi), t| (lo.min(*t), hi.max(*t)))
                };
                let [c0, c1, c2, c3] = corners;
                let (ulo, uhi) = span([c0.0, c1.0, c2.0, c3.0], self.shape.flip_x);
                let (vlo, vhi) = span([c0.1, c1.1, c2.1, c3.1], self.shape.flip_y);
                let side = p.side() as f32;
                // (the four places lie up to 0.36 of a pixel off its middle)
                let off = if matches!(self.how, How::Fine(_)) { 0.18 * su.max(sv) } else { 0.0 };
                let spare = (spare + off) / self.r;
                if uhi < -spare || vhi < -spare || ulo > 1.0 + spare || vlo > 1.0 + spare {
                    return Covers::Nothing;
                }
                // the picture's pixels they are read from (one more each way to spare)
                let from = |lo: f32| ((lo * side - 0.5).floor().max(0.0)) as usize;
                let to = |hi: f32| ((hi * side - 0.5).floor() + 3.0).clamp(0.0, side + 1.0) as usize;
                let (lo, hi) = p.extremes(from(ulo - spare), from(vlo - spare), to(uhi + spare), to(vhi + spare));
                let within = ulo > spare && vlo > spare && uhi < 1.0 - spare && vhi < 1.0 - spare;
                if hi <= 0.0 {
                    Covers::Nothing
                } else if lo >= 1.0 && within && self.area == 1.0 {
                    Covers::All
                } else {
                    Covers::Some
                }
            }
        }
    }
}

/// The hardness 0..1 (the stored 1..100 over 100), anything else hard.
fn hardness_of(hardness: f32) -> f32 {
    if hardness.is_finite() { hardness.clamp(0.0, 1.0) } else { 1.0 }
}

/// How far a soft circle of `hardness` 0..1 reaches, as a share of its radius: half as far again
/// at its softest, falling straight to the rim when hard (measured: the soft airbrush's 150 px
/// clicks at stored hardness 1, 30 and 60 fade to nothing at 1.49, 1.34 and 1.20 times the radius).
pub fn soft_reach(hardness: f32) -> f32 {
    1.5 - 0.5 * hardness_of(hardness)
}

/// A soft circle's strength at `x`, a share of its [`soft_reach`] from its centre: full out to
/// k = 1.3 h - 0.3, then a quadratic S curve, 1 - 2u² over the first half of the rest and 2(1 - u)²
/// over the second, u running 0..1 from k to the reach. Below a hardness of 0.3 / 1.3, k is
/// negative and the centre is already on the curve (0.894 at the softest).
pub fn soft_falloff(hardness: f32, x: f32) -> f32 {
    let k = 1.3 * hardness_of(hardness) - 0.3;
    if x.is_nan() || x >= 1.0 {
        return 0.0;
    }
    if x <= k {
        return 1.0;
    }
    let u = ((x - k) / (1.0 - k)).clamp(0.0, 1.0);
    if u < 0.5 { 1.0 - 2.0 * u * u } else { 2.0 * (1.0 - u) * (1.0 - u) }
}

/// A circle of radius `r` at (`u`, `v`) in its own squashed frame (`su`, `sv` the squash).
///
/// Hard: full to `edge` inside the rim, falling straight to nothing at the rim (the edge never
/// wider than the radius). Soft: its [`soft_falloff`] out to its [`soft_reach`] (the
/// anti-aliasing doesn't change it). A squashed tip's edge is held to its narrow half the same way,
/// so that a thin one is still solid in the middle.
fn circle(u: f32, v: f32, su: f32, sv: f32, r: f32, hardness: f32, edge: f32) -> f32 {
    let d = (u * u + v * v).sqrt();
    let reach = soft_reach(hardness) * r;
    let k = 1.3 * hardness_of(hardness) - 0.3;
    // a fall narrower than a pixel draws as the hard rim with its anti-aliasing
    if (1.0 - k) * reach >= 1.0 {
        return soft_falloff(hardness, d / reach);
    }
    // the distance to the rim in canvas pixels: the squashed distance over its gradient
    let grad = if d > 1e-6 { ((su * u).powi(2) + (sv * v).powi(2)).sqrt() / d } else { su.max(sv) };
    let to_rim = (d - r) / grad.max(1e-6);
    if edge > 0.0 {
        (-to_rim / edge.min(r / su.max(sv).max(1.0))).clamp(0.0, 1.0)
    } else if to_rim < 0.0 {
        1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::{TipPicture, tip, tip_image};

    fn circle_shape(radius: f32, hardness: f32, edge: f32) -> Shape<'static> {
        Shape {
            radius,
            thickness: 1.0,
            vertical: true,
            angle: 0.0,
            hardness,
            edge,
            picture: None,
            flip_x: false,
            flip_y: false,
            strip: None,
        }
    }

    #[test]
    fn a_thin_tip_is_solid_in_its_middle_with_the_widest_edge() {
        // 40 px long, 4 across: the strong edge would reach past its middle from both sides
        let thin = Shape { thickness: 0.1, ..circle_shape(20.0, 1.0, 3.5) };
        assert!(thin.coverage(0.0, 0.0) > 0.99, "{}", thin.coverage(0.0, 0.0));
        assert!(thin.coverage(0.0, 1.0) > 0.0 && thin.coverage(0.0, 2.5) == 0.0);
    }

    #[test]
    fn a_circle_by_hardness_and_anti_aliasing() {
        // no anti-aliasing: in or out by the pixel's centre
        let hard = circle_shape(10.0, 1.0, 0.0);
        assert_eq!(hard.coverage(9.9, 0.0), 1.0);
        assert_eq!(hard.coverage(10.1, 0.0), 0.0);
        // anti-aliased: the measured dabs (a 40 px click) fade straight to nothing at the rim from
        // 1.5, 2.5 and 3.5 px inside it, within 0.03
        for (edge, d, want) in [
            (2.5, 19.5, 0.196),
            (2.5, 18.5, 0.596),
            (2.5, 17.5, 1.0),
            (2.5, 20.0, 0.0),
            (1.5, 19.25, 0.50),
            (1.5, 18.75, 0.85),
            (3.5, 18.25, 0.50),
            (3.5, 17.0, 0.84),
        ] {
            let got = circle_shape(20.0, 1.0, edge).coverage(d, 0.0);
            assert!((got - want).abs() < 0.03, "edge {edge} at {d}: {got} (measured {want})");
        }
        // the edge is never wider than the radius (a 3 px dab: 0.53 measured at every level)
        for edge in [1.5, 2.5, 3.5] {
            let got = circle_shape(1.5, 1.0, edge).coverage(0.5, 0.5);
            assert!((got - 0.53).abs() < 0.02, "{got}");
        }
        // under two pixels: two pixels wide, its coverage scaled by its size (1 px: 0.15, 1.5 px:
        // 0.22, measured); without anti-aliasing all or nothing at its own size (measured: a 1 px
        // click between four pixels draws nothing, a 1.5 px one the 2 x 2 block round it)
        assert!((circle_shape(0.5, 1.0, 2.5).coverage(0.5, 0.5) - 0.15).abs() < 0.01);
        assert!((circle_shape(0.75, 1.0, 2.5).coverage(0.5, 0.5) - 0.22).abs() < 0.01);
        assert_eq!(circle_shape(0.75, 1.0, 0.0).coverage(0.5, 0.5), 1.0);
        assert_eq!(circle_shape(0.5, 1.0, 0.0).coverage(0.5, 0.5), 0.0);
        // a grain under a pixel, without anti-aliasing: the one pixel whose middle it covers
        // (measured: the sand's preview a scatter of single pixels)
        assert_eq!(circle_shape(0.2, 1.0, 0.0).coverage(0.1, -0.1), 1.0);
        assert_eq!(circle_shape(0.2, 1.0, 0.0).coverage(0.5, 0.0), 0.0);
        assert_eq!(circle_shape(3.0, 1.0, 1.0).coverage(f32::NAN, 0.0), 0.0);
    }

    #[test]
    fn a_picture_without_anti_aliasing_keeps_its_fine_lines_when_small() {
        // measured: the hatching's preview a scatter of specks, not a blank row; read at each
        // pixel's middle, the fine lines of a 12 px dab still land on some pixels
        let picture = tip_image(tip::HATCH_FOUR).expect("picture");
        let shape = |edge: f32| Shape {
            radius: 6.0,
            thickness: 1.0,
            vertical: true,
            angle: 0.0,
            hardness: 1.0,
            edge,
            picture: Some(picture),
            flip_x: false,
            flip_y: false,
            strip: None,
        };
        let hits = |edge: f32| {
            let s = shape(edge);
            (-6..6)
                .flat_map(|y| (-6..6).map(move |x| (x, y)))
                .filter(|&(x, y)| s.coverage(x as f32 + 0.5, y as f32 + 0.5) > 0.5)
                .count()
        };
        assert!(hits(0.0) >= 6, "{}", hits(0.0));
    }

    #[test]
    fn a_soft_picture_without_anti_aliasing_keeps_its_soft_rim() {
        // measured: the bleeding ink's band edges (its soft particles, no anti-aliasing) fall over
        // 12-20 px: the picture is read at each pixel's middle as it is there, not all or nothing
        let shape = Shape {
            radius: 50.0,
            thickness: 1.0,
            vertical: true,
            angle: 0.0,
            hardness: 1.0,
            edge: 0.0,
            picture: Some(tip_image(tip::INK_BLOT).expect("picture")),
            flip_x: false,
            flip_y: false,
            strip: None,
        };
        let greys = (0..50).map(|k| shape.coverage(0.5, -(k as f32) - 0.5)).filter(|v| *v > 0.05 && *v < 0.9).count();
        assert!(greys >= 8, "{greys} grey pixels out along the rim");
    }

    #[test]
    fn a_soft_circle_fades_as_measured() {
        // the soft airbrush's 150 px clicks at the first three hardness steps (stored 1, 30, 60),
        // every 5 px out from the middle, as a share of the middle's coverage (within 0.015)
        let measured: [(f32, [f32; 19]); 3] = [
            (
                0.01,
                [
                    1.000, 0.961, 0.919, 0.870, 0.816, 0.756, 0.693, 0.623, 0.546, 0.471, 0.402, 0.339, 0.281, 0.229,
                    0.181, 0.138, 0.101, 0.070, 0.045,
                ],
            ),
            (
                0.30,
                [
                    1.000, 0.992, 0.992, 0.984, 0.962, 0.929, 0.885, 0.829, 0.761, 0.679, 0.589, 0.486, 0.385, 0.295,
                    0.216, 0.149, 0.096, 0.052, 0.022,
                ],
            ),
            (
                0.60,
                [
                    1.000, 0.995, 0.996, 0.997, 0.996, 0.996, 0.996, 0.996, 0.996, 0.989, 0.947, 0.857, 0.722, 0.540,
                    0.340, 0.183, 0.074, 0.010, 0.000,
                ],
            ),
        ];
        for (h, row) in measured {
            let s = circle_shape(75.0, h, 2.5);
            let middle = s.coverage(0.5, 0.0);
            for (k, want) in row.iter().enumerate() {
                let d = 0.5 + 5.0 * k as f32;
                let got = s.coverage(d, 0.0) / middle;
                assert!((got - want).abs() < 0.015, "hardness {h} at {d}: {got} (measured {want})");
            }
            // it reaches past its rim
            assert!(s.reach() >= 75.0 * soft_reach(h));
        }
        // hard: no reach past the rim
        assert_eq!(soft_reach(1.0), 1.0);
    }

    #[test]
    fn a_soft_circle_is_full_to_its_inner_share_then_falls_by_a_quadratic_s() {
        // radius 100: the reach 150 px at hardness 0, 125 at 0.5, 110 at 0.8
        let at = |h: f32, d: f32| circle_shape(100.0, h, 2.5).coverage(d, 0.0);
        let near = |got: f32, want: f32, what: &str| assert!((got - want).abs() < 1e-4, "{what}: {got} (want {want})");
        // hardness 0: never full, 1 - 2 (0.3 / 1.3)² at the centre, a half at 0.35 of the reach
        near(at(0.0, 0.0), 0.893_491, "h 0 centre");
        near(at(0.0, 52.5), 0.5, "h 0 at 0.35");
        near(at(0.0, 75.0), 0.295_858, "h 0 at 0.5");
        near(at(0.0, 149.9), 0.0, "h 0 at its reach");
        assert_eq!(at(0.0, 150.5), 0.0);
        // hardness 0.5: full to 0.35 of the reach, a half at 0.675
        near(at(0.5, 0.0), 1.0, "h 0.5 centre");
        near(at(0.5, 43.0), 1.0, "h 0.5 inside 0.35");
        near(at(0.5, 62.5), 0.893_491, "h 0.5 at 0.5");
        near(at(0.5, 84.375), 0.5, "h 0.5 at 0.675");
        near(at(0.5, 93.75), 0.295_858, "h 0.5 at 0.75");
        assert_eq!(at(0.5, 125.5), 0.0);
        // hardness 0.8: a half at 0.87 of the reach
        near(at(0.8, 95.7), 0.5, "h 0.8 at 0.87");
        // hardness 1: the hard rim, no fall
        assert_eq!(at(1.0, 97.0), 1.0);
        assert_eq!(at(1.0, 100.5), 0.0);
        assert_eq!(circle_shape(100.0, 1.0, 0.0).coverage(99.9, 0.0), 1.0);
        // the curve itself, as a share of the reach
        near(soft_falloff(0.2, 0.0), 0.997_041, "h 0.2 centre");
        near(soft_falloff(0.2, 0.48), 0.5, "h 0.2 at 0.48");
        assert_eq!(soft_falloff(0.5, 1.0), 0.0);
        assert_eq!(soft_falloff(0.5, f32::NAN), 0.0);
    }

    #[test]
    fn thickness_squashes_and_the_angle_turns_it() {
        // half thick up and down: 10 across, 5 up and down
        let flat = Shape { thickness: 0.5, ..circle_shape(10.0, 1.0, 0.0) };
        assert_eq!(flat.coverage(9.0, 0.0), 1.0);
        assert_eq!(flat.coverage(0.0, 6.0), 0.0);
        assert_eq!(flat.coverage(0.0, 4.0), 1.0);
        // across instead
        let narrow = Shape { vertical: false, ..flat };
        assert_eq!((narrow.coverage(6.0, 0.0), narrow.coverage(0.0, 9.0)), (0.0, 1.0));
        // turned a quarter: the long side runs up and down
        let turned = Shape { angle: std::f32::consts::FRAC_PI_2, ..flat };
        assert_eq!((turned.coverage(0.0, 9.0), turned.coverage(6.0, 0.0)), (1.0, 0.0));
        // the anti-aliased edge is measured in canvas pixels along the short side too
        let aa = Shape { edge: 1.0, ..flat };
        assert!((aa.coverage(0.0, 4.5) - 0.5).abs() < 0.02, "{}", aa.coverage(0.0, 4.5));
        assert!(flat.reach() >= 11.0);
    }

    /// A rough picture brought in: blocks of 4 x 4 pixels, solid or clear, a little less than half of it
    /// painted.
    fn rough() -> &'static TipImage {
        let mut r = crate::random::Random::new(11);
        let blocks: Vec<u8> = (0..24 * 24).map(|_| if r.unit() < 0.45 { 255 } else { 0 }).collect();
        let pixels = (0..96 * 96).map(|i| blocks[i / 96 / 4 * 24 + i % 96 / 4]).collect();
        tip_image(crate::materials::add_tip(pixels, "Rough").unwrap()).unwrap()
    }

    #[test]
    fn a_small_dab_of_a_rough_picture_stays_rough() {
        // a dab 3.2 px across, laid at a hundred places: its densest pixel is near solid as a rule, as the
        // picture's specks are, where a small copy of the picture is its even grey (0.45)
        let densest = |edge: f32| {
            let s = Shape { picture: Some(rough()), ..circle_shape(1.6, 1.0, edge) };
            let most = |i: i32| {
                let (x, y) = ((i % 10) as f32 / 10.0, (i / 10) as f32 / 10.0);
                let at = |(a, b): (i32, i32)| s.coverage(a as f32 + 0.5 - x, b as f32 + 0.5 - y);
                (-3..4).flat_map(|b| (-3..4).map(move |a| (a, b))).map(at).fold(0.0, f32::max)
            };
            (0..100).map(most).sum::<f32>() / 100.0
        };
        assert!(densest(1.5) > 0.7, "{}", densest(1.5));
        assert!(densest(2.5) > 0.45, "{}", densest(2.5));
        // the paint it lays is the picture's share of the dab all the same
        let s = Shape { picture: Some(rough()), ..circle_shape(1.6, 1.0, 1.5) };
        let own = rough().pixels().iter().map(|p| f32::from(*p)).sum::<f32>() / 255.0 / (96.0 * 96.0);
        let laid = |i: i32| {
            let (x, y) = ((i % 10) as f32 / 10.0, (i / 10) as f32 / 10.0);
            let at = |(a, b): (i32, i32)| s.coverage(a as f32 + 0.5 - x, b as f32 + 0.5 - y);
            (-3..4).flat_map(|b| (-3..4).map(move |a| (a, b))).map(at).sum::<f32>()
        };
        let mean = (0..100).map(laid).sum::<f32>() / 100.0 / (3.2 * 3.2);
        assert!((mean - own).abs() < 0.05, "{mean} of {own}");
        // a dab wider than the picture is read as before, between its pixels
        let large = Shape { picture: Some(rough()), ..circle_shape(200.0, 1.0, 1.5) };
        assert!(large.fine(200.0).is_none() && s.fine(1.6).is_some());
    }

    #[test]
    fn a_small_dabs_rows_are_its_pixels_to_the_bit() {
        for (edge, angle, thickness, flip, r) in [
            (1.5, 0.0, 1.0, false, 1.6),
            (1.5, 0.7, 0.4, true, 5.3),
            (2.5, 2.1, 1.8, true, 11.0),
            (1.5, 4.0, 1.0, false, 0.4),
        ] {
            let s = Shape { picture: Some(rough()), angle, thickness, flip_x: flip, ..circle_shape(r, 1.0, edge) };
            assert!(s.fine(r.max(1.0)).is_some());
            let (x, y) = (21.37, 19.81);
            let laid = s.laid(x, y);
            let across = laid.across(0, 1, 48);
            let (mut any, mut row) = (0, [0.0; ROW]);
            for j in 0..40 {
                laid.row(&across, j, &mut row);
                for (i, v) in row.iter().enumerate().take(48) {
                    let own = s.coverage(i as f32 + 0.5 - x, j as f32 + 0.5 - y);
                    assert_eq!(v.to_bits(), own.to_bits(), "{edge} {angle} at {i}, {j}: {v} {own}");
                    any += i32::from(own > 0.0);
                    if own > 0.0 {
                        assert_ne!(laid.covers(i as i32, j, i as i32 + 1, j + 1), Covers::Nothing);
                    }
                }
            }
            assert!(any > 0);
        }
    }

    #[test]
    fn a_squashed_picture_keeps_its_crisp_rim() {
        // measured: the stipple's 30 x 9 px marks crisp at their ends (read from the picture as fine
        // as their length, not their width)
        let p = tip_image(tip::STIPPLE).unwrap();
        let s = Shape { picture: Some(p), edge: 1.5, thickness: 0.3, ..circle_shape(15.0, 1.0, 1.5) };
        // along the long side the rim falls within two pixels
        let rim = |dx: f32, dy: f32| {
            let along: Vec<f32> = (0..40).map(|k| s.coverage(dx * k as f32 * 0.5, dy * k as f32 * 0.5)).collect();
            (along.iter().position(|v| *v < 0.9).unwrap_or(0), along.iter().position(|v| *v < 0.1).unwrap_or(0))
        };
        let (a, b) = (rim(1.0, 0.0), rim(0.0, 1.0));
        let (full, none) = if a.0 > b.0 { a } else { b };
        assert!(full > 20 && none - full <= 4, "the rim from {full} to {none} half pixels");
    }

    #[test]
    fn a_picture_tip_is_read_from_its_picture_and_flips() {
        let p = tip_image(tip::INK_SHADE).unwrap();
        let s = Shape { picture: Some(p), edge: 1.0, ..circle_shape(20.0, 1.0, 1.0) };
        // the shade runs from light at the left to dark at the right
        let (left, right) = (s.coverage(-12.0, 0.0), s.coverage(12.0, 0.0));
        assert!(right > left + 0.2, "{left} {right}");
        let flipped = Shape { flip_x: true, ..s };
        assert!((flipped.coverage(-12.0, 0.0) - right).abs() < 0.05);
        assert_eq!(s.coverage(30.0, 30.0), 0.0);
        // no anti-aliasing: the picture as it is at the pixel's middle (not filtered)
        let hard = Shape { edge: 0.0, ..s };
        let v = hard.coverage(3.0, 1.0);
        assert!((v - s.coverage(3.0, 1.0)).abs() < 0.1, "{v}");
        assert_eq!(hard.coverage(30.0, 30.0), 0.0);
    }

    #[test]
    fn a_ribbons_piece_keeps_between_its_corners_however_far_the_line_turns() {
        let id =
            crate::materials::add_tip_picture(TipPicture::from_rgba(64, 64, &[0, 0, 0, 255].repeat(64 * 64)), "Full");
        let at = Vec2::new(60.3, 59.8);
        for (way, turn, length) in (0..12).flat_map(|k| {
            let turns = [-180.0f32, -150.0, -80.0, -30.0, 0.0, 20.0, 75.0, 120.0];
            turns.into_iter().flat_map(move |t| [(k, t, 4.0f32), (k, t, 20.0)])
        }) {
            let from = (way as f32 * 30.0 + 7.0).to_radians();
            let to = from + turn.to_radians();
            let (s, c) = ((from + to) / 2.0).sin_cos();
            let strip = Strip {
                start: (-length * c, -length * s),
                start_way: from.sin_cos(),
                halves: (10.0, 14.0),
                along: (0.2, 0.3),
                turns: 0,
            };
            let shape = Shape {
                picture: id.and_then(tip_image),
                angle: to,
                strip: Some(strip),
                ..circle_shape(14.0, 1.0, 1.0)
            };
            let area = shape.area(at);
            let mut laid = 0;
            for (x, y) in (0..120).flat_map(|y| (0..120).map(move |x| (x, y))) {
                let paint = shape.coverage(x as f32 + 0.5 - at.x, y as f32 + 0.5 - at.y) > 0.0;
                let held = (area.x0..area.x1).contains(&x) && (area.y0..area.y1).contains(&y);
                assert!(held || !paint, "{way} {turn} {length}: {x}, {y} outside {area:?}");
                // no further off the way between its ends than half its width: no point where the line turns
                let (dx, dy) = (x as f32 + 0.5 - at.x, y as f32 + 0.5 - at.y);
                let t = ((dx * strip.start.0 + dy * strip.start.1) / (length * length)).clamp(0.0, 1.0);
                let off = (dx - t * strip.start.0).hypot(dy - t * strip.start.1);
                assert!(!paint || off <= 14.01, "{way} {turn} {length}: {x}, {y} is {off} off");
                laid += i32::from(paint);
            }
            // and all of it between its corners
            let whole = length * 24.0 * (turn.to_radians() / 2.0).cos();
            assert!(laid as f32 > whole * 0.85 - 2.0, "{way} {turn} {length}: {laid} of {whole}");
        }
    }

    #[test]
    fn a_ribbons_piece_lies_between_its_ends_its_picture_turned_by_quarters() {
        // paint in the picture's upper left quarter only, twice as wide as it is tall
        let px: Vec<u8> =
            (0..64 * 128).flat_map(|i| [0, 0, 0, if i % 128 < 64 && i / 128 < 32 { 255 } else { 0 }]).collect();
        let id = crate::materials::add_tip_picture(TipPicture::from_rgba(128, 64, &px), "Upper left").unwrap();
        let strip = |turns: u8| Shape {
            picture: tip_image(id),
            edge: 1.0,
            strip: Some(Strip {
                start: (-40.0, 0.0),
                start_way: (0.0, 1.0),
                halves: (10.0, 10.0),
                along: (0.0, 1.0),
                turns,
            }),
            ..circle_shape(10.0, 1.0, 1.0)
        };
        // of the four quarters of the strip run to the right: which holds the paint (its start or its
        // end, above the line or below it)
        let held = |turns: u8| {
            let at = |x: f32, y: f32| strip(turns).coverage(x, y) > 0.5;
            [at(-30.0, -5.0), at(-10.0, -5.0), at(-30.0, 5.0), at(-10.0, 5.0)]
        };
        assert_eq!(held(1), [true, false, false, false], "upright");
        assert_eq!(held(0), [false, false, true, false], "its left on the right of the way");
        assert_eq!(held(3), [false, false, false, true], "upside down");
        assert_eq!(held(2), [false, true, false, false]);
        // nothing past either end or beside it
        let whole = strip(1);
        for (x, y) in [(1.0, -5.0), (-41.0, -5.0), (-30.0, -11.0)] {
            assert_eq!(whole.coverage(x, y), 0.0, "{x}, {y}");
        }
        assert!(whole.coverage(-39.5, -5.0) > 0.99, "whole to its end");
    }
}
