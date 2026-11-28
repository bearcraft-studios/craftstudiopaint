//! One dab's shape: how much of each pixel round it the tip covers.
//!
//! A circle is solid out to its hardness's share of its radius and fades smoothly beyond, its rim
//! blended over the anti-aliasing's width (none: each pixel in or out by its centre). A picture tip
//! is read from its picture, scaled so the picture's side is the brush size. Either may be squashed
//! by the thickness (across or up and down, before turning) and turned by the angle.

use crate::materials::TipImage;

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
    /// A ribbon's slice: where along the picture the centre falls (0..1) and how far along the
    /// line the slice reaches either side (pixels).
    pub slice: Option<(f32, f32)>,
}

impl Shape<'_> {
    /// How far from its centre the dab may reach, pixels.
    pub fn reach(&self) -> f32 {
        let r = self.radius.max(0.5);
        let t = if self.thickness.is_finite() { self.thickness.max(1.0) } else { 1.0 };
        // a picture's corners reach out to its diagonal
        let corner = if self.picture.is_some() { std::f32::consts::SQRT_2 } else { 1.0 };
        r * t * corner + self.edge + 1.0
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
        // a dab under a pixel wide covers part of one pixel
        let (r, area) = if self.radius < 0.5 { (0.5, (self.radius * 2.0).powi(2)) } else { (self.radius, 1.0) };
        let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
        let (su, sv) = self.scales();
        let (u, v) = (u * su, v * sv);
        let cover = match self.picture {
            None => circle(u, v, su, sv, r, self.hardness, self.edge),
            Some(p) => {
                let mut tu = 0.5 + u / (2.0 * r);
                if let Some((u0, reach)) = self.slice {
                    // a strip across the line, its picture read on from where the last left off
                    let along = dx * c + dy * s;
                    if along.abs() > reach {
                        return 0.0;
                    }
                    tu = (u0 + along / (2.0 * r)).rem_euclid(1.0);
                }
                let mut tv = 0.5 + v / (2.0 * r);
                if self.flip_x {
                    tu = 1.0 - tu;
                }
                if self.flip_y {
                    tv = 1.0 - tv;
                }
                let footprint = su.max(sv) / (2.0 * r);
                let a = p.sample(tu, tv, footprint);
                if self.edge > 0.0 {
                    a
                } else if a >= 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
        };
        cover * area
    }
}

/// A circle of radius `r` at (`u`, `v`) in its own squashed frame (`su`, `sv` the squash).
fn circle(u: f32, v: f32, su: f32, sv: f32, r: f32, hardness: f32, edge: f32) -> f32 {
    let d = (u * u + v * v).sqrt();
    // the distance to the rim in canvas pixels: the squashed distance over its gradient
    let grad = if d > 1e-6 { ((su * su * u).powi(2) + (sv * sv * v).powi(2)).sqrt() / d } else { su.max(sv) };
    let to_rim = (d - r) / grad.max(1e-6);
    let rim = if edge > 0.0 {
        (-to_rim / edge + 0.5).clamp(0.0, 1.0)
    } else if to_rim <= 0.0 {
        1.0
    } else {
        0.0
    };
    if rim <= 0.0 {
        return 0.0;
    }
    let h = if hardness.is_finite() { hardness.clamp(0.0, 1.0) } else { 1.0 };
    let soft = if h >= 1.0 {
        1.0
    } else {
        let rho = d / r;
        if rho <= h {
            1.0
        } else {
            let t = ((rho - h) / (1.0 - h).max(1e-6)).clamp(0.0, 1.0);
            1.0 - t * t * (3.0 - 2.0 * t)
        }
    };
    rim * soft
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::{tip, tip_image};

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
            slice: None,
        }
    }

    #[test]
    fn a_circle_by_hardness_and_anti_aliasing() {
        // no anti-aliasing: in or out by the pixel's centre
        let hard = circle_shape(10.0, 1.0, 0.0);
        assert_eq!(hard.coverage(9.9, 0.0), 1.0);
        assert_eq!(hard.coverage(10.1, 0.0), 0.0);
        // anti-aliased: half at the rim, over the edge's width
        assert!((circle_shape(10.0, 1.0, 1.0).coverage(10.0, 0.0) - 0.5).abs() < 1e-5);
        assert!(circle_shape(10.0, 1.0, 2.5).coverage(10.5, 0.0) > 0.0);
        assert_eq!(circle_shape(10.0, 1.0, 1.0).coverage(10.5, 0.0), 0.0);
        // soft: fading from the solid middle out
        let soft = circle_shape(10.0, 0.5, 0.0);
        assert_eq!(soft.coverage(2.0, 0.0), 1.0);
        let mid = soft.coverage(7.5, 0.0);
        assert!(mid > 0.4 && mid < 0.6, "{mid}");
        // a dab under a pixel wide covers part of one pixel
        assert!((circle_shape(0.25, 1.0, 1.0).coverage(0.0, 0.0) - 0.25).abs() < 1e-5);
        assert_eq!(circle_shape(3.0, 1.0, 1.0).coverage(f32::NAN, 0.0), 0.0);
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
        // the anti-aliased rim is measured in canvas pixels along the short side too
        let aa = Shape { edge: 1.0, ..flat };
        assert!((aa.coverage(0.0, 5.0) - 0.5).abs() < 0.02, "{}", aa.coverage(0.0, 5.0));
        assert!(flat.reach() >= 11.0);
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
        // no anti-aliasing: in or out
        let hard = Shape { edge: 0.0, ..s };
        let v = hard.coverage(3.0, 1.0);
        assert!(v == 0.0 || v == 1.0);
        // a ribbon's strip: nothing beyond its reach along the line
        let strip = Shape { slice: Some((0.5, 2.0)), ..s };
        assert_eq!(strip.coverage(3.0, 0.0), 0.0);
        assert!((strip.coverage(1.0, 0.0) - s.coverage(1.0, 0.0)).abs() < 1e-4);
    }
}
