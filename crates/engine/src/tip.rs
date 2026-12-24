//! One dab's shape: how much of each pixel round it the tip covers.
//!
//! A hard circle is solid to its rim, faded over the anti-aliasing's width just inside it (none:
//! each pixel in or out by its centre); a soft one is full out to a share of its reach that falls
//! with the hardness, then fades by a quadratic S curve to nothing at its reach, which lies past
//! the rim the softer it is (see [`soft_falloff`]). A dab under two pixels wide is drawn two pixels wide, its
//! coverage scaled by its size; without anti-aliasing it covers the pixels whose middles it covers,
//! however small. A picture tip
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
                let Some((tu, tv)) = self.picture_place(dx, dy, s, c, u, v, r) else { return 0.0 };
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
        let r = if self.radius >= 1.0 || self.edge <= 0.0 { self.radius } else { 1.0 };
        let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
        let (su, sv) = self.scales();
        let (tu, tv) = self.picture_place(dx, dy, s, c, u * su, v * sv, r)?;
        p.tone(tu, tv)
    }

    /// Where in the picture (0..1 across it) the point `u`, `v` of the tip's own frame (scaled)
    /// falls, a ribbon's strip and the flips taken into account; none beyond a strip's reach.
    #[allow(clippy::too_many_arguments)]
    fn picture_place(&self, dx: f32, dy: f32, s: f32, c: f32, u: f32, v: f32, r: f32) -> Option<(f32, f32)> {
        let mut tu = 0.5 + u / (2.0 * r);
        if let Some((u0, reach)) = self.slice {
            // a strip across the line, its picture read on from where the last left off
            let along = dx * c + dy * s;
            if along.abs() > reach {
                return None;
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
        Some((tu, tv))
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
            slice: None,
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
            slice: None,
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
        // a ribbon's strip: nothing beyond its reach along the line
        let strip = Shape { slice: Some((0.5, 2.0)), ..s };
        assert_eq!(strip.coverage(3.0, 0.0), 0.0);
        assert!((strip.coverage(1.0, 0.0) - s.coverage(1.0, 0.0)).abs() < 1e-4);
    }
}
