//! Lines and tones: a layer's picture made into an outline layer, screentone layers by brightness
//! band and a white fill, in a folder of their own.

use crate::fills::ToneShape;

/// The line thickness's range (ours: the reference's top isn't measured).
pub const THICKNESS_MAX: u8 = 10;
/// The tone frequency's range in lines per inch (fits the measured slider: 60 fills 0.68 of it).
pub const FREQUENCY_RANGE: (f32, f32) = (5.0, 85.0);

/// Convert to lines and tones' settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineTone {
    /// Mode: monochrome lines rather than grey ones.
    pub monochrome: bool,
    /// Line thickness, px past the first (0..=`THICKNESS_MAX`).
    pub thickness: u8,
    /// How faint an edge still makes a line (0..=255).
    pub strength: u8,
    /// Which neighbours an edge is looked for at: up, left, right, down.
    pub directions: [bool; 4],
    /// Lines found on the posterized picture rather than on its greys.
    pub posterize: bool,
    /// The tones' densities in percent, darkest band first.
    pub densities: [u8; 3],
    /// Where the brightness bands split (luma 0..255), darkest first.
    pub splits: [u8; 3],
    /// The darkest greys filled black.
    pub black_fill: bool,
    /// Black fill threshold (0..=255).
    pub black_threshold: u8,
    /// The Tone tab's tick: tone layers made at all.
    pub tones: bool,
    /// Tones by band rather than one tone over the greys.
    pub tone_posterize: bool,
    /// Grey fills rather than screentone dots.
    pub grayscale: bool,
    pub shape: ToneShape,
    /// The screen's angle, degrees (0..=360).
    pub angle: f32,
    /// Lines per inch (`FREQUENCY_RANGE`).
    pub frequency: f32,
}

impl Default for LineTone {
    /// Measured: Gray, line thickness 0, strength 165, all four directions, posterized before
    /// extracting at 70 / 50 / 30 over bands split at 64 / 128 / 192, black fill threshold 40 (on);
    /// tones on, posterized, not grayscale, circles at 45°, 60.0 lines per inch.
    fn default() -> LineTone {
        LineTone {
            monochrome: false,
            thickness: 0,
            strength: 165,
            directions: [true; 4],
            posterize: true,
            densities: [70, 50, 30],
            splits: [64, 128, 192],
            black_fill: true,
            black_threshold: 40,
            tones: true,
            tone_posterize: true,
            grayscale: false,
            shape: ToneShape::Circle,
            angle: 45.0,
            frequency: 60.0,
        }
    }
}

impl LineTone {
    /// The settings with every number in its range.
    pub fn clamped(mut self) -> LineTone {
        self.thickness = self.thickness.min(THICKNESS_MAX);
        self.densities = self.densities.map(|d| d.min(100));
        self.angle = if self.angle.is_finite() { self.angle.clamp(0.0, 360.0).round() } else { 45.0 };
        let (lo, hi) = FREQUENCY_RANGE;
        self.frequency =
            if self.frequency.is_finite() { (self.frequency.clamp(lo, hi) * 10.0).round() / 10.0 } else { 60.0 };
        let mut s = self.splits;
        s[1] = s[1].max(s[0]);
        s[2] = s[2].max(s[1]);
        self.splits = s;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_start_as_measured_and_clamp_into_range() {
        let s = LineTone::default();
        assert_eq!((s.thickness, s.strength, s.black_threshold), (0, 165, 40));
        assert_eq!((s.densities, s.splits), ([70, 50, 30], [64, 128, 192]));
        assert!(s.posterize && s.black_fill && s.tones && s.tone_posterize && !s.grayscale && !s.monochrome);
        assert_eq!((s.shape, s.angle, s.frequency), (ToneShape::Circle, 45.0, 60.0));
        let wild = LineTone {
            thickness: 99,
            densities: [120, 50, 0],
            splits: [200, 100, 50],
            angle: 500.0,
            frequency: f32::NAN,
            ..s
        }
        .clamped();
        assert_eq!((wild.thickness, wild.densities, wild.splits), (10, [100, 50, 0], [200, 200, 200]));
        assert_eq!((wild.angle, wild.frequency), (360.0, 60.0));
        assert_eq!(LineTone { frequency: 1.0, ..s }.clamped().frequency, 5.0);
    }
}
