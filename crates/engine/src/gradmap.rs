//! The gradient map (a tonal correction and a correction layer): each pixel's brightness picks a
//! colour along a gradient, its opacity kept.
//!
//! Measured on a grey ramp and 128 colour patches through a black-to-white map (every mode and
//! brightness correction): the brightness is the pixel's Rec. 601 luma; between two colours the
//! map moves by an S-shaped weight. "Standard" mixes the two in sRGB, "Linear (Photoshop
//! compatible)" in linear light, the two perceptual modes by Oklab (the colours' lightness moving
//! by the weight); "Perceptual" weighs darker, as much as its brightness correction says (Off
//! darkest, Highest lightest), the others ignore the correction. The weights are the measured
//! ones (every 8 levels, within a level of the measured ramps). A stop with its own mixing rate curve
//! moves to the next by that curve instead, mixed as the gradients' stops are (the same table
//! builder serves the gradient tool, fill layers and the map).

use crate::blend::{from_oklab, oklab};
use crate::curve::Curve;

/// The mixing modes, in the measured order.
pub const MIX_MODES: [&str; 4] =
    ["Standard", "Perceptual", "Perceptual (Photoshop compatible)", "Linear (Photoshop compatible)"];
/// The brightness corrections, in the measured order.
pub const CORRECTIONS: [&str; 5] = ["Off", "Low", "Medium", "High", "Highest"];
/// What a new map starts with (measured: Perceptual, High).
pub const MIX_DEFAULT: u8 = 1;
pub const CORRECTION_DEFAULT: u8 = 3;

/// The weight from one colour to the next at every 8th level (and 255), as measured: the S-shaped
/// one, and the perceptual mode's for each brightness correction.
const STANDARD: [f32; 33] = [
    0.0000, 0.0118, 0.0275, 0.0471, 0.0667, 0.0902, 0.1176, 0.1451, 0.1765, 0.2078, 0.2431, 0.2784, 0.3216, 0.3608,
    0.4078, 0.4549, 0.5020, 0.5529, 0.6000, 0.6431, 0.6863, 0.7255, 0.7608, 0.7961, 0.8275, 0.8588, 0.8863, 0.9137,
    0.9373, 0.9569, 0.9725, 0.9882, 1.0000,
];
const PERCEPTUAL: [[f32; 33]; 5] = [
    [
        0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0672, 0.0672, 0.0847, 0.0969, 0.1149,
        0.1286, 0.1448, 0.1684, 0.1957, 0.2264, 0.2645, 0.3092, 0.3562, 0.4091, 0.4676, 0.5243, 0.5897, 0.6534, 0.7187,
        0.7826, 0.8452, 0.9037, 0.9581, 1.0000,
    ],
    [
        0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0672, 0.0847, 0.0969, 0.1149, 0.1286, 0.1496,
        0.1684, 0.1957, 0.2264, 0.2645, 0.3092, 0.3523, 0.4017, 0.4495, 0.5032, 0.5590, 0.6133, 0.6698, 0.7252, 0.7794,
        0.8297, 0.8792, 0.9280, 0.9702, 1.0000,
    ],
    [
        0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0672, 0.0672, 0.0847, 0.1067, 0.1221, 0.1448, 0.1638, 0.1867,
        0.2178, 0.2520, 0.2891, 0.3329, 0.3753, 0.4239, 0.4712, 0.5208, 0.5727, 0.6234, 0.6731, 0.7219, 0.7699, 0.8172,
        0.8607, 0.9037, 0.9401, 0.9761, 1.0000,
    ],
    [
        0.0000, 0.0000, 0.0000, 0.0000, 0.0000, 0.0672, 0.0847, 0.0969, 0.1149, 0.1344, 0.1543, 0.1776, 0.2002, 0.2308,
        0.2645, 0.3012, 0.3446, 0.3904, 0.4349, 0.4819, 0.5278, 0.5761, 0.6234, 0.6698, 0.7155, 0.7604, 0.8015, 0.8452,
        0.8822, 0.9189, 0.9491, 0.9791, 1.0000,
    ],
    [
        0.0000, 0.0000, 0.0000, 0.0000, 0.0672, 0.0847, 0.0969, 0.1149, 0.1398, 0.1591, 0.1867, 0.2134, 0.2393, 0.2727,
        0.3092, 0.3485, 0.3904, 0.4386, 0.4819, 0.5278, 0.5727, 0.6201, 0.6633, 0.7058, 0.7476, 0.7889, 0.8266, 0.8638,
        0.8975, 0.9280, 0.9581, 0.9821, 1.0000,
    ],
];

/// `table` read at share `u` (0..1) of the way, between its points.
fn weigh(table: &[f32; 33], u: f32) -> f32 {
    let p = if u.is_finite() { u.clamp(0.0, 1.0) * 255.0 } else { 0.0 };
    let k = ((p / 8.0) as usize).min(31);
    let x0 = (k * 8) as f32;
    let x1 = if k == 31 { 255.0 } else { x0 + 8.0 };
    let (a, b) = (table.get(k).copied().unwrap_or(0.0), table.get(k + 1).copied().unwrap_or(1.0));
    a + (b - a) * ((p - x0) / (x1 - x0)).clamp(0.0, 1.0)
}

/// Where `table` reaches weight `w`: the share of the way (0..1) it is read at there (the table
/// only grows).
fn unweigh(table: &[f32; 33], w: f32) -> f32 {
    let w = if w.is_finite() { w.clamp(0.0, 1.0) } else { 0.0 };
    for k in 0..32 {
        let (a, b) = (table.get(k).copied().unwrap_or(0.0), table.get(k + 1).copied().unwrap_or(1.0));
        if w <= b {
            let x0 = (k * 8) as f32;
            let x1 = if k == 31 { 255.0 } else { x0 + 8.0 };
            let f = if b > a { ((w - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 };
            return (x0 + f * (x1 - x0)) / 255.0;
        }
    }
    1.0
}

/// Colours `a` and `b` (straight sRGB, 0..1) mixed by mixing mode `mix` (`MIX_MODES`) and, for
/// Perceptual, brightness correction `correction` (`CORRECTIONS`), `w` (0..1) of the way from `a`
/// to `b` as a mixing rate curve gives it. The modes mix as the map's do; Perceptual's measured
/// weights stand for the standard curve's, so `w` is read back to its place on that curve first.
pub fn mix_by(mix: u8, correction: u8, a: [f32; 3], b: [f32; 3], w: f32) -> [f32; 3] {
    let w = if w.is_finite() { w.clamp(0.0, 1.0) } else { 0.0 };
    let lerp = |x: [f32; 3], y: [f32; 3], w: f32| {
        let [x0, x1, x2] = x;
        let [y0, y1, y2] = y;
        [x0 + (y0 - x0) * w, x1 + (y1 - x1) * w, x2 + (y2 - x2) * w]
    };
    let out = match mix {
        0 => lerp(a, b, w),
        3 => lerp(a.map(to_linear), b.map(to_linear), w).map(to_srgb),
        1 => {
            let table = PERCEPTUAL.get(usize::from(correction)).unwrap_or(&STANDARD);
            from_oklab(lerp(oklab(a), oklab(b), weigh(table, unweigh(&STANDARD, w))))
        }
        _ => from_oklab(lerp(oklab(a), oklab(b), w)),
    };
    out.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 })
}

fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// A gradient map: its colours along it (place 0..1 and a straight sRGB colour, in order), each
/// one's own mixing rate curve to the next when ticked, how it mixes between them and its brightness
/// correction.
#[derive(Clone, Debug, PartialEq)]
pub struct GradientMap {
    pub stops: Vec<(f32, [u8; 3])>,
    /// Alongside `stops`: a stop's own mixing rate curve (none: the standard S).
    pub curves: Vec<Option<Curve>>,
    pub mix: u8,
    pub correction: u8,
}

impl Default for GradientMap {
    /// Black to white, Perceptual, High (as the dialog opens: measured).
    fn default() -> GradientMap {
        GradientMap::new(vec![(0.0, [0, 0, 0]), (1.0, [255, 255, 255])])
    }
}

impl GradientMap {
    /// A map through `stops` with the default mixing and correction.
    pub fn new(stops: Vec<(f32, [u8; 3])>) -> GradientMap {
        let mut m = GradientMap { stops, curves: Vec::new(), mix: MIX_DEFAULT, correction: CORRECTION_DEFAULT };
        m.tidy();
        m
    }

    /// The stops kept in order and within 0..1, at least one, each with its curve (or none).
    pub fn tidy(&mut self) {
        for s in &mut self.stops {
            s.0 = if s.0.is_finite() { s.0.clamp(0.0, 1.0) } else { 0.0 };
        }
        self.curves.resize(self.stops.len(), None);
        let mut both: Vec<_> = self.stops.drain(..).zip(self.curves.drain(..)).collect();
        both.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
        (self.stops, self.curves) = both.into_iter().unzip();
        if self.stops.is_empty() {
            self.stops.push((0.0, [0, 0, 0]));
            self.curves.push(None);
        }
        self.mix = self.mix.min(3);
        self.correction = self.correction.min(4);
    }

    /// The weight from one colour to the next at share `u` of the way between them.
    fn weight(&self, u: f32) -> f32 {
        match self.mix {
            1 => weigh(PERCEPTUAL.get(usize::from(self.correction)).unwrap_or(&STANDARD), u),
            _ => weigh(&STANDARD, u),
        }
    }

    /// Stop `i`'s own mixing rate curve, if ticked.
    pub fn curve(&self, i: usize) -> Option<&Curve> {
        self.curves.get(i).and_then(Option::as_ref)
    }

    /// The map turned end for end: each stretch's curve turned with it, onto the stop now starting
    /// it (as the gradient tool's Flip).
    pub fn flip(&mut self) {
        self.curves.resize(self.stops.len(), None);
        let turned: Vec<Option<Curve>> = self
            .curves
            .iter()
            .map(|c| {
                c.as_ref().map(|c| {
                    let pts: Vec<(f32, f32)> = c.points().iter().rev().map(|&(x, y)| (1.0 - x, 1.0 - y)).collect();
                    Curve::new(&pts)
                })
            })
            .collect();
        for s in &mut self.stops {
            s.0 = 1.0 - s.0;
        }
        self.stops.reverse();
        let n = self.stops.len();
        self.curves =
            (0..n).map(|i| (n - 1 - i).checked_sub(1).and_then(|j| turned.get(j).cloned()).flatten()).collect();
    }

    /// The colour at place `t` (0..1) along the map, straight 0..1.
    pub fn colour_at(&self, t: f32) -> [f32; 3] {
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        let unit = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
        let (Some(first), Some(last)) = (self.stops.first(), self.stops.last()) else { return [0.0; 3] };
        if t <= first.0 {
            return unit(first.1);
        }
        if t >= last.0 {
            return unit(last.1);
        }
        let i = self.stops.iter().rposition(|s| s.0 <= t).unwrap_or(0);
        let (Some(a), Some(b)) = (self.stops.get(i), self.stops.get(i + 1)) else { return unit(last.1) };
        let span = b.0 - a.0;
        let u = if span > 1e-6 { (t - a.0) / span } else { 1.0 };
        let (ca, cb) = (unit(a.1), unit(b.1));
        // a stop's own curve: mixed as the gradients' stops are
        if let Some(c) = self.curve(i) {
            return mix_by(self.mix, self.correction, ca, cb, c.eval(u));
        }
        let w = self.weight(u);
        let lerp = |x: [f32; 3], y: [f32; 3]| {
            let [x0, x1, x2] = x;
            let [y0, y1, y2] = y;
            [x0 + (y0 - x0) * w, x1 + (y1 - x1) * w, x2 + (y2 - x2) * w]
        };
        match self.mix {
            0 => lerp(ca, cb),
            3 => lerp(ca.map(to_linear), cb.map(to_linear)).map(to_srgb),
            _ => from_oklab(lerp(oklab(ca), oklab(cb))),
        }
    }

    /// The colour every brightness level (0..255) maps to.
    pub fn table(&self) -> Vec<[u8; 3]> {
        (0..256)
            .map(|v| self.colour_at(v as f32 / 255.0).map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8))
            .collect()
    }

    /// A straight colour's brightness level (Rec. 601 luma, measured), 0..255.
    pub fn level_of(c: [u8; 3]) -> usize {
        let l = 0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2]);
        l.round().clamp(0.0, 255.0) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(m: &GradientMap, v: u8) -> u8 {
        m.table().get(GradientMap::level_of([v, v, v])).map_or(0, |c| c[0])
    }

    #[test]
    fn black_to_white_maps_greys_as_measured_in_every_mode() {
        // (mode, correction, [(in, out)]) read from the reference's ramps
        type Case = (u8, u8, &'static [(u8, u8)]);
        let cases: [Case; 9] = [
            (1, 3, &[(48, 2), (64, 5), (96, 22), (128, 57), (160, 107), (192, 163), (224, 216), (240, 238)]),
            (0, 3, &[(16, 7), (32, 17), (64, 45), (96, 82), (128, 128), (192, 211), (240, 248)]),
            (0, 0, &[(16, 7), (64, 45), (128, 128), (192, 211)]),
            (1, 0, &[(96, 3), (128, 15), (160, 48), (192, 106), (224, 184)]),
            (1, 1, &[(128, 28), (192, 132)]),
            (1, 2, &[(128, 43), (192, 150)]),
            (1, 4, &[(128, 69), (192, 173)]),
            (2, 3, &[(32, 1), (64, 16), (96, 51), (128, 100), (192, 199), (240, 246)]),
            (3, 3, &[(32, 74), (64, 116), (128, 188), (192, 235), (240, 252)]),
        ];
        for (mix, correction, pairs) in cases {
            let m = GradientMap { mix, correction, ..GradientMap::default() };
            for (v, want) in pairs {
                let got = grey(&m, *v);
                let tol = if mix == 3 { 3 } else { 1 };
                assert!(got.abs_diff(*want) <= tol, "mode {mix} correction {correction}: {v} → {got}, measured {want}");
            }
        }
    }

    #[test]
    fn a_stops_own_curve_moves_its_stretch_and_turns_with_a_flip() {
        // black to white, Standard: a flat curve at 0 holds black all the way, a straight one mixes
        // straight, the second stop's curve (the last) is never used
        let mut m = GradientMap { mix: 0, ..GradientMap::default() };
        assert_eq!(m.curves, [None, None]);
        let standard = grey(&m, 64);
        m.curves[0] = Some(Curve::new(&[(0.0, 0.0), (1.0, 0.0)]));
        assert_eq!(grey(&m, 128), 0);
        m.curves[0] = Some(Curve::linear());
        assert_eq!(grey(&m, 64), 64);
        assert!(standard < 60, "the S is slower at first: {standard}");
        m.curves[0] = None;
        m.curves[1] = Some(Curve::new(&[(0.0, 0.0), (1.0, 0.0)]));
        assert_eq!(grey(&m, 64), standard);
        // a curve kept with its stop when the stops are sorted
        let mut three = GradientMap::new(vec![(1.0, [0, 0, 255]), (0.0, [255, 0, 0]), (0.5, [0, 255, 0])]);
        assert_eq!(three.curves.len(), 3);
        three.stops = vec![(0.5, [0, 255, 0]), (0.0, [255, 0, 0]), (1.0, [0, 0, 255])];
        three.curves = vec![Some(Curve::linear()), None, None];
        three.tidy();
        assert_eq!(three.curves, [None, Some(Curve::linear()), None]);
        // flipped: a curve rising fast at the start turned onto the stop now starting its stretch
        let fast = Curve::new(&[(0.0, 0.0), (0.2, 0.8), (1.0, 1.0)]);
        let mut f = GradientMap { mix: 0, ..GradientMap::default() };
        f.curves[0] = Some(fast.clone());
        let before = f.colour_at(0.2)[0];
        f.flip();
        assert_eq!(f.stops, [(0.0, [255, 255, 255]), (1.0, [0, 0, 0])]);
        assert!(f.curves[0].is_some() && f.curves[1].is_none());
        let after = f.colour_at(0.8)[0];
        assert!((before - after).abs() < 0.01, "{before} {after}");
    }

    #[test]
    fn colours_go_by_their_luma_and_the_ends_hold() {
        let m = GradientMap { mix: 0, ..GradientMap::default() };
        // measured: pure red sits where grey 76 does, pure blue at 29 (Rec. 601)
        assert_eq!((GradientMap::level_of([255, 0, 0]), GradientMap::level_of([0, 0, 255])), (76, 29));
        assert_eq!(m.colour_at(0.0), [0.0; 3]);
        assert_eq!(m.colour_at(1.0), [1.0; 3]);
        // three colours: the middle one shows at its place, a stop out of order is sorted
        let mut three = GradientMap::new(vec![(1.0, [0, 0, 255]), (0.0, [255, 0, 0]), (0.5, [0, 255, 0])]);
        three.mix = 0;
        assert_eq!(three.colour_at(0.5), [0.0, 1.0, 0.0]);
        let c = three.colour_at(0.25);
        assert!(c[0] > 0.0 && c[1] > 0.0 && c[2] == 0.0);
    }
}
