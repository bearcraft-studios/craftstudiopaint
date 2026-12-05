//! Lines and tones: a layer's picture made into an outline layer, screentone layers by brightness
//! band and a white fill, in a folder of their own.

use crate::fills::ToneShape;
use crate::raster::Raster;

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

/// Rec. 601 luma (0..255) of a premultiplied pixel seen over white (measured: the bands follow
/// it; (255, 128, 128) is 166).
pub fn luma(px: [u8; 4]) -> u8 {
    let over = |c: u8| (u32::from(c) + 255 - u32::from(px[3])).min(255);
    let [r, g, b] = [over(px[0]), over(px[1]), over(px[2])];
    ((299 * r + 587 * g + 114 * b + 500) / 1000).min(255) as u8
}

/// A picture worked out for lines and tones: the outline's pixels and each tone's density
/// (0..1) with its mask (hidden where the tone doesn't show), the darkest first.
pub struct Parts {
    pub outline: Raster,
    pub tones: Vec<(f32, Raster)>,
}

/// The four neighbours an edge is looked for at: up, left, right, down.
const NEIGHBOURS: [(i64, i64); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];

impl LineTone {
    /// The band luma `v` falls in: 0 the darkest (the first density's tone) to 3 (white).
    pub fn band(&self, v: u8) -> usize {
        self.splits.iter().take_while(|s| v >= **s).count()
    }

    /// Whether luma `v` is filled black (ours: v x 20 under the threshold; measured only that 40
    /// blackens greys 0 and 1 and not 2).
    pub fn black(&self, v: u8) -> bool {
        self.black_fill && u32::from(v) * 20 < u32::from(self.black_threshold)
    }

    /// Where the lines go over lumas `v` (`w` x `h`): a pixel whose neighbour in a chosen
    /// direction is darker, by a band when posterized before extracting, else by more than
    /// 256 - strength greys (ours); thickened by the line thickness and with the black fill.
    pub fn lines(&self, v: &[u8], w: u32, h: u32) -> Vec<bool> {
        let (wi, hi) = (i64::from(w), i64::from(h));
        let at = |x: i64, y: i64| v.get((y * wi + x) as usize).copied().unwrap_or(255);
        let level = |l: u8| if self.posterize { self.band(l) as i32 * 64 } else { i32::from(l) };
        let gap = if self.posterize { 1 } else { 256 - i32::from(self.strength) };
        let mut on: Vec<bool> = (0..hi * wi)
            .map(|i| {
                let (x, y) = (i % wi, i / wi);
                let me = level(at(x, y));
                NEIGHBOURS.iter().zip(self.directions).any(|((dx, dy), chosen)| {
                    let (nx, ny) = (x + dx, y + dy);
                    chosen && (0..wi).contains(&nx) && (0..hi).contains(&ny) && me - level(at(nx, ny)) >= gap
                })
            })
            .collect();
        for _ in 0..self.thickness {
            let was = on.clone();
            for (i, o) in on.iter_mut().enumerate() {
                let (x, y) = (i as i64 % wi, i as i64 / wi);
                *o = *o
                    || NEIGHBOURS.iter().any(|(dx, dy)| {
                        let (nx, ny) = (x + dx, y + dy);
                        (0..wi).contains(&nx)
                            && (0..hi).contains(&ny)
                            && was.get((ny * wi + nx) as usize).copied().unwrap_or(false)
                    });
            }
        }
        for (o, l) in on.iter_mut().zip(v) {
            *o = *o || self.black(*l);
        }
        on
    }

    /// `src` worked out: its outline in black and its tones' masks (measured: by band, the
    /// darkest at the first density; ours without posterization: one full tone shown by each
    /// pixel's darkness; none without the Tone tab's tick).
    pub fn parts(&self, src: &Raster) -> Parts {
        let (w, h) = (src.width(), src.height());
        let v: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| luma(src.pixel(x, y)))).collect();
        let at = |i: usize| ((i as u32) % w.max(1), (i as u32) / w.max(1));
        let mut outline = Raster::new(w, h);
        for (i, on) in self.lines(&v, w, h).into_iter().enumerate() {
            if on {
                let (x, y) = at(i);
                outline.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        let mut tones = Vec::new();
        if self.tones && self.tone_posterize {
            for (k, d) in self.densities.iter().enumerate() {
                let mut hidden = Raster::new(w, h);
                for (i, l) in v.iter().enumerate() {
                    if self.band(*l) != k {
                        let (x, y) = at(i);
                        hidden.set_pixel(x, y, [0, 0, 0, 255]);
                    }
                }
                tones.push((f32::from(*d) / 100.0, hidden));
            }
        } else if self.tones {
            let mut hidden = Raster::new(w, h);
            for (i, l) in v.iter().enumerate() {
                let (x, y) = at(i);
                hidden.set_pixel(x, y, [0, 0, 0, *l]);
            }
            tones.push((1.0, hidden));
        }
        Parts { outline, tones }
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

    #[test]
    fn bands_follow_the_luma_as_measured_and_black_fills_only_the_darkest() {
        let s = LineTone::default();
        // measured: (255, 128, 128) fell in the 30 % band, (0, 128, 128) in the 50 %, greys 2
        // and 30 in the 70 %, 192 and up white; black only at greys 0 and 1
        assert_eq!(luma([255, 128, 128, 255]), 166);
        assert_eq!(luma([0, 128, 128, 255]), 90);
        assert_eq!(luma([0, 0, 0, 0]), 255);
        let band = |c: [u8; 4]| s.band(luma(c));
        assert_eq!([band([255, 128, 128, 255]), band([0, 128, 128, 255]), band([2, 2, 2, 255])], [2, 1, 0]);
        assert_eq!([s.band(30), s.band(63), s.band(64), s.band(191), s.band(192), s.band(255)], [0, 0, 1, 2, 3, 3]);
        assert_eq!([s.black(0), s.black(1), s.black(2), s.black(30)], [true, true, false, false]);
        assert!(!LineTone { black_fill: false, ..s }.black(0));
    }

    #[test]
    fn lines_go_one_pixel_wide_on_the_lighter_side_of_each_band_edge() {
        // four stripes 5 px wide: greys 30, 100, 160, 255
        let (w, h) = (20, 3);
        let v: Vec<u8> = (0..w * h).map(|i| [30, 100, 160, 255][(i % w / 5) as usize]).collect();
        let s = LineTone { black_fill: false, ..LineTone::default() };
        let row = |on: &[bool]| (0..w as usize).filter(|x| on.get(w as usize + x) == Some(&true)).collect::<Vec<_>>();
        assert_eq!(row(&s.lines(&v, w, h)), vec![5, 10, 15]);
        assert_eq!(row(&LineTone { thickness: 1, ..s }.lines(&v, w, h)), vec![4, 5, 6, 9, 10, 11, 14, 15, 16]);
        // the left arrow off: no neighbour to the left is looked at
        assert_eq!(row(&LineTone { directions: [true, false, true, true], ..s }.lines(&v, w, h)), Vec::<usize>::new());
        // without posterizing, only gaps over 256 - strength greys (165: 91 and more)
        assert_eq!(row(&LineTone { posterize: false, ..s }.lines(&v, w, h)), vec![15]);
    }
}
