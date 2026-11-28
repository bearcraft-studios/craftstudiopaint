//! A round tip and the stamps it lays along a stroke.
//!
//! This is the part of a drawing sub tool's settings the first pen and eraser use: the brush size
//! and how pen pressure sets it, the opacity, the tip's hardness, the anti-aliasing level, the gap
//! between stamps and the stabilization. The full sub tool model (every category of settings)
//! grows from here.
//!
//! The pen's samples are stabilized (the stroke follows the pen with a lag that the end of the
//! stroke catches up), then stamps are laid along the stabilized path, one every `spacing` of the
//! stamp's diameter there.

use crate::geom::Vec2;

/// The brush size's limits, pixels.
pub const MIN_SIZE: f32 = 0.1;
pub const MAX_SIZE: f32 = 2000.0;

/// The stabilization's highest value.
pub const MAX_STABILIZATION: u32 = 100;

/// How a stamp's edge is smoothed into the pixels round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AntiAliasing {
    /// Each pixel is in or out, by its centre.
    None,
    Weak,
    Middle,
    Strong,
}

impl AntiAliasing {
    pub const ALL: [AntiAliasing; 4] =
        [AntiAliasing::None, AntiAliasing::Weak, AntiAliasing::Middle, AntiAliasing::Strong];

    /// The width of the stamp's blended edge, pixels: 0 for none.
    pub fn edge_width(self) -> f32 {
        match self {
            AntiAliasing::None => 0.0,
            AntiAliasing::Weak => 1.0,
            AntiAliasing::Middle => 1.5,
            AntiAliasing::Strong => 2.5,
        }
    }
}

/// A round tip's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundTip {
    /// The brush size: the stamp's diameter at full pressure, pixels.
    pub size: f32,
    /// Whether pen pressure sets the size, from `size_min` of it at no pressure to all of it at
    /// full pressure.
    pub size_pressure: bool,
    /// 0..1.
    pub size_min: f32,
    /// The stroke's opacity, 0..1: the most it covers, however often it crosses itself.
    pub opacity: f32,
    /// How much of the stamp is solid before its edge fades, 0..1 (1: hard).
    pub hardness: f32,
    pub anti_aliasing: AntiAliasing,
    /// The gap between stamps, as a fraction of a stamp's diameter.
    pub spacing: f32,
    /// How much the stroke lags behind the pen to smooth it, 0..=`MAX_STABILIZATION`.
    pub stabilization: u32,
}

impl RoundTip {
    /// The pen: a hard round tip of 10 px whose size follows the pressure from nothing.
    pub const PEN: RoundTip = RoundTip {
        size: 10.0,
        size_pressure: true,
        size_min: 0.0,
        opacity: 1.0,
        hardness: 1.0,
        anti_aliasing: AntiAliasing::Middle,
        spacing: 0.1,
        stabilization: 6,
    };

    /// The eraser: a hard round tip of 30 px whose size follows the pressure from nothing.
    pub const ERASER: RoundTip = RoundTip {
        size: 30.0,
        size_pressure: true,
        size_min: 0.0,
        opacity: 1.0,
        hardness: 1.0,
        anti_aliasing: AntiAliasing::Middle,
        spacing: 0.1,
        stabilization: 2,
    };

    /// The same settings with every number within its range (not a number: the pen's).
    pub fn clamped(self) -> RoundTip {
        let unit = |v: f32, fallback: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { fallback };
        RoundTip {
            size: if self.size.is_finite() { self.size.clamp(MIN_SIZE, MAX_SIZE) } else { RoundTip::PEN.size },
            size_min: unit(self.size_min, 0.0),
            opacity: unit(self.opacity, 1.0),
            hardness: unit(self.hardness, 1.0),
            spacing: if self.spacing.is_finite() { self.spacing.clamp(0.01, 2.0) } else { RoundTip::PEN.spacing },
            stabilization: self.stabilization.min(MAX_STABILIZATION),
            ..self
        }
    }

    /// A stamp's diameter at `pressure` (0..1).
    pub fn diameter_at(&self, pressure: f32) -> f32 {
        let size = if self.size.is_finite() { self.size.clamp(MIN_SIZE, MAX_SIZE) } else { RoundTip::PEN.size };
        if self.size_pressure { size * pressure_factor(self.size_min, pressure) } else { size }
    }
}

impl Default for RoundTip {
    fn default() -> RoundTip {
        RoundTip::PEN
    }
}

/// A setting that follows the pressure: `min` of it at no pressure, all of it at full pressure,
/// in a straight line between.
pub fn pressure_factor(min: f32, pressure: f32) -> f32 {
    let m = if min.is_finite() { min.clamp(0.0, 1.0) } else { 0.0 };
    let p = if pressure.is_finite() { pressure.clamp(0.0, 1.0) } else { 1.0 };
    m + (1.0 - m) * p
}

/// One input sample in canvas pixels, pressure 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
}

impl Sample {
    fn at(self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }

    fn lerp(self, other: Sample, t: f32) -> Sample {
        Sample {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
            pressure: self.pressure + (other.pressure - self.pressure) * t,
        }
    }

    fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.pressure.is_finite()
    }
}

/// One stamp: its centre (canvas pixels) and radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dab {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

/// How much of a pixel whose centre is `dist` from a stamp's centre the stamp covers, 0..1: a disc
/// of `radius`, solid out to `hardness` of it and fading smoothly beyond, its edge blended over
/// `edge` pixels (0: the pixel's centre decides).
pub fn coverage(dist: f32, radius: f32, hardness: f32, edge: f32) -> f32 {
    if !(dist.is_finite() && radius.is_finite()) {
        return 0.0;
    }
    // a stamp under a pixel wide covers part of one pixel
    let (r, scale) = if radius < 0.5 { (0.5, (radius * 2.0).max(0.0).powi(2)) } else { (radius, 1.0) };
    let rim = if edge > 0.0 {
        ((r - dist) / edge + 0.5).clamp(0.0, 1.0)
    } else if dist <= r {
        1.0
    } else {
        0.0
    };
    let h = if hardness.is_finite() { hardness.clamp(0.0, 1.0) } else { 1.0 };
    let soft = if h >= 1.0 {
        1.0
    } else {
        let inner = r * h;
        if dist <= inner {
            1.0
        } else {
            let t = ((dist - inner) / (r - inner).max(1e-6)).clamp(0.0, 1.0);
            1.0 - t * t * (3.0 - 2.0 * t)
        }
    };
    rim * soft * scale
}

/// Lays stamps along a stroke as its samples come in.
#[derive(Clone, Debug)]
pub struct StrokeBuilder {
    tip: RoundTip,
    /// The stabilized pen, where the path has reached.
    smoothed: Option<Sample>,
    /// Distance along the path since the last stamp.
    since_dab: f32,
    last_raw: Option<Sample>,
}

impl StrokeBuilder {
    pub fn new(tip: RoundTip) -> StrokeBuilder {
        StrokeBuilder { tip: tip.clamped(), smoothed: None, since_dab: 0.0, last_raw: None }
    }

    pub fn tip(&self) -> &RoundTip {
        &self.tip
    }

    /// How far each sample pulls the stabilized pen toward it, 0..1 (1: no lag).
    pub fn follow(&self) -> f32 {
        1.0 / (1.0 + self.tip.stabilization as f32 / 4.0)
    }

    /// Takes the next sample and returns the stamps it lays. The first sample lays one at once.
    pub fn add(&mut self, s: Sample) -> Vec<Dab> {
        if !s.is_finite() {
            return Vec::new();
        }
        self.last_raw = Some(s);
        let Some(from) = self.smoothed else {
            self.smoothed = Some(s);
            self.since_dab = 0.0;
            return vec![self.dab(s)];
        };
        let to = from.lerp(s, self.follow());
        self.smoothed = Some(to);
        self.walk(from, to)
    }

    /// The stroke ends: the stabilized pen catches up with the last sample.
    pub fn finish(&mut self) -> Vec<Dab> {
        match (self.smoothed, self.last_raw) {
            (Some(from), Some(to)) if from.at().distance(to.at()) > 1e-3 => {
                self.smoothed = Some(to);
                self.walk(from, to)
            }
            _ => Vec::new(),
        }
    }

    fn dab(&self, s: Sample) -> Dab {
        Dab { x: s.x, y: s.y, radius: self.tip.diameter_at(s.pressure) / 2.0 }
    }

    /// Stamps from `from` to `to`, one every spacing of the stamp's diameter there.
    fn walk(&mut self, from: Sample, to: Sample) -> Vec<Dab> {
        let mut out = Vec::new();
        let length = from.at().distance(to.at());
        if !(length.is_finite() && length > 0.0) {
            return out;
        }
        let mut at = 0.0;
        // bounded: each step moves on at least a quarter pixel
        for _ in 0..1_000_000 {
            let here = from.lerp(to, at / length);
            let step = (self.tip.spacing * self.tip.diameter_at(here.pressure)).max(0.25);
            let next = at + (step - self.since_dab);
            if next > length {
                self.since_dab += length - at;
                break;
            }
            at = next;
            self.since_dab = 0.0;
            out.push(self.dab(from.lerp(to, at / length)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(tip: RoundTip) -> RoundTip {
        RoundTip { size_pressure: false, stabilization: 0, ..tip }
    }

    #[test]
    fn pressure_sets_the_size_from_its_minimum() {
        let pen = RoundTip { size: 20.0, size_min: 0.25, ..RoundTip::PEN };
        assert!((pen.diameter_at(1.0) - 20.0).abs() < 1e-4);
        assert!((pen.diameter_at(0.0) - 5.0).abs() < 1e-4);
        assert!((pen.diameter_at(0.5) - 12.5).abs() < 1e-4);
        assert_eq!(flat(pen).diameter_at(0.1), 20.0);
        assert_eq!(pressure_factor(0.5, f32::NAN), 1.0);
        assert_eq!(RoundTip { size: 1e9, ..RoundTip::PEN }.diameter_at(1.0), MAX_SIZE);
    }

    #[test]
    fn settings_are_kept_within_their_ranges() {
        let wild = RoundTip {
            size: f32::NAN,
            size_min: 3.0,
            opacity: -1.0,
            hardness: f32::INFINITY,
            spacing: 0.0,
            stabilization: 900,
            ..RoundTip::PEN
        }
        .clamped();
        assert_eq!(
            (wild.size, wild.size_min, wild.opacity, wild.hardness, wild.spacing, wild.stabilization),
            (RoundTip::PEN.size, 1.0, 0.0, 1.0, 0.01, MAX_STABILIZATION)
        );
    }

    #[test]
    fn stamps_are_spaced_by_a_tenth_of_their_size() {
        let mut s = StrokeBuilder::new(flat(RoundTip { size: 50.0, ..RoundTip::PEN }));
        let mut dabs = s.add(Sample { x: 0.0, y: 0.0, pressure: 1.0 });
        dabs.extend(s.add(Sample { x: 100.0, y: 0.0, pressure: 1.0 }));
        // 50 px stamps every 5 px: one at 0, then 20 more up to 100
        assert_eq!(dabs.len(), 21);
        assert!((dabs[1].x - 5.0).abs() < 1e-3 && (dabs[20].x - 100.0).abs() < 1e-2);
        // the rest of the gap carries on into the next segment
        let more = s.add(Sample { x: 107.0, y: 0.0, pressure: 1.0 });
        assert_eq!(more.len(), 1);
        assert!((more[0].x - 105.0).abs() < 1e-2, "{more:?}");
    }

    #[test]
    fn stabilization_lags_and_the_end_catches_up() {
        let tip = RoundTip { stabilization: 40, size_pressure: false, ..RoundTip::PEN };
        let mut s = StrokeBuilder::new(tip);
        assert!((s.follow() - 1.0 / 11.0).abs() < 1e-6);
        s.add(Sample { x: 0.0, y: 0.0, pressure: 1.0 });
        let mid = s.add(Sample { x: 110.0, y: 0.0, pressure: 1.0 });
        assert!(mid.last().unwrap().x <= 10.0 + 1e-3);
        let end = s.finish();
        assert!(end.last().unwrap().x > 109.0);
        assert!(s.finish().is_empty());
        assert!(s.add(Sample { x: f32::NAN, y: 0.0, pressure: 1.0 }).is_empty());
        // no stabilization: the stroke is where the pen is
        let mut plain = StrokeBuilder::new(flat(RoundTip::PEN));
        plain.add(Sample { x: 0.0, y: 0.0, pressure: 1.0 });
        assert!(plain.add(Sample { x: 50.0, y: 0.0, pressure: 1.0 }).last().unwrap().x > 49.0);
    }

    #[test]
    fn coverage_by_hardness_and_anti_aliasing() {
        // no anti-aliasing: in or out by the pixel's centre
        assert_eq!(coverage(9.9, 10.0, 1.0, 0.0), 1.0);
        assert_eq!(coverage(10.1, 10.0, 1.0, 0.0), 0.0);
        // anti-aliased: half at the rim, over the edge's width
        assert!((coverage(10.0, 10.0, 1.0, 1.0) - 0.5).abs() < 1e-6);
        assert!(coverage(10.5, 10.0, 1.0, 2.5) > 0.0 && coverage(10.5, 10.0, 1.0, 1.0) == 0.0);
        // soft: fading from the solid middle out
        assert_eq!(coverage(2.0, 10.0, 0.5, 0.0), 1.0);
        let mid = coverage(7.5, 10.0, 0.5, 0.0);
        assert!(mid > 0.4 && mid < 0.6, "{mid}");
        // a stamp under a pixel wide
        assert!((coverage(0.0, 0.25, 1.0, 1.0) - 0.25).abs() < 1e-6);
        assert_eq!(coverage(f32::NAN, 3.0, 1.0, 1.0), 0.0);
    }
}
