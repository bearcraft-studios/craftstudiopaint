//! Lines and tones: a layer's picture made into an outline layer, screentone layers by brightness
//! band and a white fill, in a folder of their own.

use crate::fills::{Noise, ToneShape};
use crate::raster::Raster;

/// The line thickness's range (ours: the reference's top isn't measured).
pub const THICKNESS_MAX: u8 = 10;
/// The tone frequency's range in lines per inch (fits the measured slider: 60 fills 0.68 of it).
pub const FREQUENCY_RANGE: (f32, f32) = (5.0, 85.0);

/// The most splits a posterization keeps (measured: presets use 1, 3 and 4; ours: no more).
pub const MAX_SPLITS: usize = 4;

/// A posterization's bands: where the brightness splits (luma 0..255) and each band's tone
/// density in percent, darkest first; the band past the last split is white.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bands {
    count: u8,
    splits: [u8; MAX_SPLITS],
    densities: [u8; MAX_SPLITS],
}

impl Bands {
    /// Bands split at `splits` (1 to `MAX_SPLITS`, kept rising) with `densities` (missing ones
    /// 0; each at most 100).
    pub fn new(splits: &[u8], densities: &[u8]) -> Bands {
        let count = splits.len().clamp(1, MAX_SPLITS);
        let mut b = Bands { count: count as u8, splits: [255; MAX_SPLITS], densities: [0; MAX_SPLITS] };
        let mut lo = 0u8;
        for (k, at) in splits.iter().take(count).enumerate() {
            lo = (*at).max(lo);
            if let Some(s) = b.splits.get_mut(k) {
                *s = lo;
            }
            if let Some(d) = b.densities.get_mut(k) {
                *d = densities.get(k).copied().unwrap_or(0).min(100);
            }
        }
        b
    }

    pub fn splits(&self) -> &[u8] {
        self.splits.get(..usize::from(self.count)).unwrap_or(&[])
    }

    pub fn densities(&self) -> &[u8] {
        self.densities.get(..usize::from(self.count)).unwrap_or(&[])
    }

    /// Split `k` moved to `v`, kept between its neighbours.
    pub fn set_split(&mut self, k: usize, v: u8) {
        let lo = k.checked_sub(1).and_then(|j| self.splits().get(j)).copied().unwrap_or(0);
        let hi = self.splits().get(k + 1).copied().unwrap_or(255);
        if k < usize::from(self.count)
            && let Some(s) = self.splits.get_mut(k)
        {
            *s = v.clamp(lo, hi);
        }
    }

    /// Density `k` set (at most 100).
    pub fn set_density(&mut self, k: usize, d: u8) {
        if k < usize::from(self.count)
            && let Some(x) = self.densities.get_mut(k)
        {
            *x = d.min(100);
        }
    }

    /// The band luma `v` falls in: 0 the darkest (the first density's) to the split count (white).
    pub fn band(&self, v: u8) -> usize {
        self.splits().iter().take_while(|s| v >= **s).count()
    }
}

/// Convert to lines and tones' settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineTone {
    /// Mode: monochrome lines rather than grey ones.
    pub monochrome: bool,
    /// Line thickness, px past the first (0..=`THICKNESS_MAX`).
    pub thickness: u8,
    /// Gray mode: how faint an edge still makes a line (0..=255).
    pub strength: u8,
    /// Gray mode: the edges lined, by the side their lighter pixel faces: up, left, right, down.
    pub directions: [bool; 4],
    /// Monochrome mode: how faint an edge still makes a line (0..=10, two decimals).
    pub line_density: f32,
    /// Monochrome mode: Remove fragments (0..=10, two decimals; kept, its effect not built).
    pub fragments: f32,
    /// Lines found on the posterized picture rather than on its greys.
    pub posterize: bool,
    /// Posterize before extracting's bands (measured: the two pages keep their own).
    pub lines_bands: Bands,
    /// The darkest greys filled black.
    pub black_fill: bool,
    /// Black fill threshold (0..=255): luma at most this, or posterized, a band whose top split
    /// is at most this (measured).
    pub black_threshold: u8,
    /// The Tone tab's tick: tone layers made at all.
    pub tones: bool,
    /// Tones by band rather than one tone over the greys.
    pub tone_posterize: bool,
    /// The tones' bands.
    pub tone_bands: Bands,
    /// Grey fills rather than screentone dots.
    pub grayscale: bool,
    pub shape: ToneShape,
    /// The screen's angle, degrees (0..=360).
    pub angle: f32,
    /// Lines per inch (`FREQUENCY_RANGE`).
    pub frequency: f32,
    /// The noise type's Size and Factor.
    pub noise: Noise,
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
            line_density: 2.0,
            fragments: 6.0,
            posterize: true,
            lines_bands: Bands::new(&[64, 128, 192], &[70, 50, 30]),
            black_fill: true,
            black_threshold: 40,
            tones: true,
            tone_posterize: true,
            tone_bands: Bands::new(&[64, 128, 192], &[70, 50, 30]),
            grayscale: false,
            shape: ToneShape::Circle,
            angle: 45.0,
            frequency: 60.0,
            noise: Noise::default(),
        }
    }
}

impl LineTone {
    /// The settings with every number in its range.
    pub fn clamped(mut self) -> LineTone {
        self.thickness = self.thickness.min(THICKNESS_MAX);
        let two_places = |v: f32, d: f32| if v.is_finite() { (v.clamp(0.0, 10.0) * 100.0).round() / 100.0 } else { d };
        self.line_density = two_places(self.line_density, 2.0);
        self.fragments = two_places(self.fragments, 6.0);
        self.noise = self.noise.clamped();
        self.lines_bands = Bands::new(self.lines_bands.splits(), self.lines_bands.densities());
        self.tone_bands = Bands::new(self.tone_bands.splits(), self.tone_bands.densities());
        self.angle = if self.angle.is_finite() { self.angle.clamp(0.0, 360.0).round() } else { 45.0 };
        let (lo, hi) = FREQUENCY_RANGE;
        self.frequency =
            if self.frequency.is_finite() { (self.frequency.clamp(lo, hi) * 10.0).round() / 10.0 } else { 60.0 };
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
    /// The Lines page's band luma `v` falls in: 0 the darkest to the split count (white).
    pub fn band(&self, v: u8) -> usize {
        self.lines_bands.band(v)
    }

    /// Whether luma `v` is filled black (measured): posterized, pure black and every band whose
    /// top split is at most the threshold (40: grey 0 only; 127: up to 63; 128: up to 127; 200
    /// and 255: up to 191); else every luma at most the threshold (40: greys 0 to 40).
    pub fn black(&self, v: u8) -> bool {
        if !self.black_fill {
            return false;
        }
        if !self.posterize {
            return v <= self.black_threshold;
        }
        v == 0 || self.lines_bands.splits().get(self.band(v)).is_some_and(|top| *top <= self.black_threshold)
    }

    /// The level an edge is measured on: the luma, or posterized, the band's grey from its
    /// density, 255 x (1 - density), the white band 255 and pure black 0 on its own (measured
    /// with four splits at 75 / 50 / 30 / 15 %: edges 64, 51 and 38 deep).
    fn level(&self, v: u8) -> i32 {
        if !self.posterize {
            return i32::from(v);
        }
        if v == 0 {
            return 0;
        }
        self.lines_bands
            .densities()
            .get(self.band(v))
            .map_or(255, |d| (255 * (100 - i32::from(*d).min(100)) + 50) / 100)
    }

    /// How dark (0..255) a Gray mode line is across an edge `d` levels deep (measured: grey
    /// 255 x (1 - d / 85)^2, black from 85 on).
    pub fn gray_line(d: i32) -> u8 {
        let t = (1.0 - d.clamp(0, 85) as f32 / 85.0).powi(2);
        (255.0 - 255.0 * t).round() as u8
    }

    /// Whether an edge `d` levels deep is lined (measured: Gray mode, 3d over 255 - strength;
    /// Monochrome, d at least 11 x (10 - line density), ours between the measured 80 and 95 at 2).
    pub fn edge(&self, d: i32) -> bool {
        if self.monochrome {
            d >= 1 && d as f32 >= 11.0 * (10.0 - self.line_density)
        } else {
            3 * d > 255 - i32::from(self.strength)
        }
    }

    /// The lines over lumas `v` (`w` x `h`), each pixel's darkness 0..255 (measured): Gray mode
    /// marks both pixels of an edge whose lighter side faces a chosen direction, grey by its
    /// depth; Monochrome marks only the lighter pixel, black, whatever the directions. Thickened
    /// by the line thickness and with the black fill.
    pub fn lines(&self, v: &[u8], w: u32, h: u32) -> Vec<u8> {
        let (wi, hi) = (i64::from(w), i64::from(h));
        let at = |x: i64, y: i64| {
            ((0..wi).contains(&x) && (0..hi).contains(&y))
                .then(|| self.level(v.get((y * wi + x) as usize).copied().unwrap_or(255)))
        };
        let mut on: Vec<u8> = (0..hi * wi)
            .map(|i| {
                let (x, y) = (i % wi, i / wi);
                let me = at(x, y).unwrap_or(255);
                let mut a = 0u8;
                for ((dx, dy), chosen) in NEIGHBOURS.iter().zip(self.directions) {
                    if self.monochrome {
                        // the lighter pixel of an edge on any side
                        if at(x + dx, y + dy).is_some_and(|n| self.edge(me - n)) {
                            a = 255;
                        }
                        continue;
                    }
                    if !chosen {
                        continue;
                    }
                    // the darker pixel: its neighbour that way lighter; the lighter one: its
                    // neighbour the other way darker
                    for d in
                        [at(x + dx, y + dy).map(|n| n - me), at(x - dx, y - dy).map(|n| me - n)].into_iter().flatten()
                    {
                        if d > 0 && self.edge(d) {
                            a = a.max(Self::gray_line(d));
                        }
                    }
                }
                a
            })
            .collect();
        for _ in 0..self.thickness {
            let was = on.clone();
            for (i, o) in on.iter_mut().enumerate() {
                let (x, y) = (i as i64 % wi, i as i64 / wi);
                for (dx, dy) in NEIGHBOURS {
                    let (nx, ny) = (x + dx, y + dy);
                    if (0..wi).contains(&nx) && (0..hi).contains(&ny) {
                        *o = (*o).max(was.get((ny * wi + nx) as usize).copied().unwrap_or(0));
                    }
                }
            }
        }
        for (o, l) in on.iter_mut().zip(v) {
            if self.black(*l) {
                *o = 255;
            }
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
        for (i, a) in self.lines(&v, w, h).into_iter().enumerate() {
            if a > 0 {
                let (x, y) = at(i);
                outline.set_pixel(x, y, [0, 0, 0, a]);
            }
        }
        let mut tones = Vec::new();
        if self.tones && self.tone_posterize {
            for (k, d) in self.tone_bands.densities().iter().enumerate() {
                let mut hidden = Raster::new(w, h);
                for (i, l) in v.iter().enumerate() {
                    if self.tone_bands.band(*l) != k {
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
        assert_eq!((s.lines_bands.densities(), s.lines_bands.splits()), (&[70, 50, 30][..], &[64, 128, 192][..]));
        assert_eq!(s.tone_bands, s.lines_bands);
        assert!(s.posterize && s.black_fill && s.tones && s.tone_posterize && !s.grayscale && !s.monochrome);
        assert_eq!((s.shape, s.angle, s.frequency), (ToneShape::Circle, 45.0, 60.0));
        let wild = LineTone {
            thickness: 99,
            tone_bands: Bands::new(&[200, 100, 50], &[120, 50, 0]),
            angle: 500.0,
            frequency: f32::NAN,
            ..s
        }
        .clamped();
        assert_eq!(wild.thickness, 10);
        assert_eq!((wild.tone_bands.densities(), wild.tone_bands.splits()), (&[100, 50, 0][..], &[200, 200, 200][..]));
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
        // measured black fills: posterized, 40 blackens grey 0 only, 127 up to 63, 128 up to
        // 127, 200 and 255 up to 191; not posterized, 40 blackens 0 to 40
        let blacks = |t: u8, posterize: bool| {
            let s = LineTone { black_threshold: t, posterize, ..s };
            (0..=255u8).filter(|v| s.black(*v)).collect::<Vec<_>>()
        };
        assert_eq!(blacks(40, true), vec![0]);
        assert_eq!(blacks(127, true), (0..=63).collect::<Vec<_>>());
        assert_eq!(blacks(128, true), (0..=127).collect::<Vec<_>>());
        assert_eq!(blacks(200, true), (0..=191).collect::<Vec<_>>());
        assert_eq!(blacks(255, true), (0..=191).collect::<Vec<_>>());
        assert_eq!(blacks(40, false), (0..=40).collect::<Vec<_>>());
        assert!(!LineTone { black_fill: false, ..s }.black(0));
    }

    #[test]
    fn bands_take_one_to_four_splits_and_each_page_keeps_its_own() {
        // measured presets: one split (73 on the Lines page, 133 on the Tone page) and four
        let one = Bands::new(&[73], &[50]);
        assert_eq!((one.splits(), one.densities()), (&[73][..], &[50][..]));
        assert_eq!([one.band(72), one.band(73), one.band(255)], [0, 1, 1]);
        let four = Bands::new(&[51, 91, 129, 170, 200], &[75, 50, 30, 15]);
        assert_eq!(four.splits(), &[51, 91, 129, 170]);
        assert_eq!([four.band(50), four.band(100), four.band(169), four.band(170)], [0, 2, 3, 4]);
        // none given: one split at white; a split moved stays between its neighbours
        assert_eq!(Bands::new(&[], &[]).splits(), &[255]);
        let mut b = four;
        b.set_split(1, 200);
        b.set_split(9, 1);
        b.set_density(3, 250);
        assert_eq!((b.splits(), b.densities()), (&[51, 129, 129, 170][..], &[75, 50, 30, 100][..]));
        // the pages' bands apart: the lines follow the Lines page's, the tones the Tone page's
        let s = LineTone {
            lines_bands: Bands::new(&[73], &[50]),
            tone_bands: Bands::new(&[133], &[50]),
            black_fill: false,
            ..LineTone::default()
        };
        let (w, h) = (4u32, 1u32);
        let src = Raster::new(w, h);
        let mut src = src;
        for (x, g) in [100u8, 100, 140, 140].iter().enumerate() {
            src.set_pixel(x as u32, 0, [*g, *g, *g, 255]);
        }
        let parts = s.parts(&src);
        assert_eq!(parts.tones.len(), 1);
        let (density, hidden) = &parts.tones[0];
        assert_eq!(*density, 0.5);
        // 100 is under the Tone page's 133 (its tone shows), 140 over (hidden)
        assert_eq!([hidden.pixel(0, 0)[3], hidden.pixel(3, 0)[3]], [0, 255]);
        // 100 and 140 share the Lines page's upper band: no edge between them
        assert!(s.lines(&[100, 100, 140, 140], w, h).iter().all(|a| *a == 0));
        // one split at 50 %: grey 128 against white, an edge 127 deep: black
        assert_eq!(s.lines(&[60, 60, 140, 140], w, h)[1], 255);
        // four splits: each band at its density's grey
        let f = LineTone { lines_bands: four, ..s };
        assert_eq!(f.level(60), 128);
    }

    #[test]
    fn posterized_edges_are_measured_on_the_bands_density_greys() {
        // measured: four splits at 75 / 50 / 30 / 15 %, strength 128, Gray mode
        let s = LineTone {
            lines_bands: Bands::new(&[52, 91, 128, 168], &[75, 50, 30, 15]),
            strength: 128,
            black_fill: false,
            ..LineTone::default()
        };
        assert_eq!([0, 1, 60, 100, 140, 200].map(|v| s.level(v)), [0, 64, 128, 179, 217, 255]);
        let edge = |a: u8, b: u8| s.lines(&[a, a, b, b], 4, 1);
        // pure black next to grey 1: 64 deep, line 16 (darkness 239) on both pixels
        assert_eq!(edge(0, 1)[1..3], [239, 239]);
        // 75 % | 50 %: 64 deep, 16; 50 % | 30 %: 51 deep, 41 (darkness 214)
        assert_eq!(edge(51, 52)[1..3], [239, 239]);
        assert_eq!(edge(90, 91)[1..3], [214, 214]);
        // 15 % | white: 38 deep, under the cut (3 x 38 < 255 - 128): no line
        assert!(edge(167, 168).iter().all(|a| *a == 0));
        assert!(edge(159, 255).iter().all(|a| *a == 0));
        // 30 % | white and 50 % | white: 76 and 127 deep, near black and black
        assert!(edge(127, 255)[1] >= 250);
        assert_eq!(edge(63, 255)[1], 255);
    }

    #[test]
    fn gray_lines_go_two_pixels_wide_by_depth_and_monochrome_ones_on_the_lighter_side() {
        // five stripes 5 px wide: greys 30, 100, 160, 255 and 100 (the last edge's lighter side
        // faces left)
        let (w, h) = (25, 3);
        let v: Vec<u8> = (0..w * h).map(|i| [30, 100, 160, 255, 100][(i % w / 5) as usize]).collect();
        let s = LineTone { black_fill: false, ..LineTone::default() };
        let row = |a: &[u8]| (0..w as usize).filter(|x| a[w as usize + x] > 0).collect::<Vec<_>>();
        // posterized at 70 / 50 / 30 %: the bands' greys 77, 128, 179 and white, so both pixels
        // of each band edge, 51 deep (darkness 214) up to 76 deep (252)
        let a = s.lines(&v, w, h);
        assert_eq!(row(&a), vec![4, 5, 9, 10, 14, 15, 19, 20]);
        assert_eq!([a[w as usize + 4], a[w as usize + 9], a[w as usize + 14]], [214, 214, 252]);
        assert_eq!(row(&LineTone { thickness: 1, ..s }.lines(&v, w, h))[..4], [3, 4, 5, 6]);
        // the right arrow off: the edges whose lighter side faces right go; the last edge's
        // lighter side faces left
        assert_eq!(row(&LineTone { directions: [true, true, false, true], ..s }.lines(&v, w, h)), vec![19, 20]);
        // not posterized: measured, a line where 3 x depth passes 255 - strength, grey by depth
        // (32 deep: 99 measured, so darkness 156)
        let flat = LineTone { posterize: false, ..s };
        assert_eq!(row(&flat.lines(&v, w, h)), vec![4, 5, 9, 10, 14, 15, 19, 20]);
        assert_eq!(LineTone::gray_line(32), 156);
        assert_eq!([LineTone::gray_line(12), LineTone::gray_line(48), LineTone::gray_line(80)], [67, 207, 254]);
        // measured cut-offs: strength 60 lines 80 deep, not 64; 165 lines 32, not 24; 230
        // lines 12, not 8
        for (st, yes, no) in [(60, 80, 64), (165, 32, 24), (230, 12, 8)] {
            let f = LineTone { strength: st, ..flat };
            assert!(f.edge(yes) && !f.edge(no), "{st}");
        }
        // Monochrome: one black pixel on the lighter side, every side; line density 2 lines 95
        // deep, not 80 (measured: posterized, two-band edges lined, one-band ones not), 10 every
        // edge
        let mono = LineTone { monochrome: true, directions: [false; 4], ..s };
        assert_eq!(row(&mono.lines(&v, w, h)), vec![19]);
        let a = LineTone { line_density: 10.0, ..mono }.lines(&v, w, h);
        assert_eq!(row(&a), vec![5, 10, 15, 19]);
        assert_eq!(a[w as usize + 5], 255);
        let m = LineTone { posterize: false, ..mono };
        assert!(m.edge(95) && !m.edge(80));
        assert!(LineTone { line_density: 10.0, ..m }.edge(2));
        let c = LineTone { line_density: 12.0, fragments: f32::NAN, ..m }.clamped();
        assert_eq!((c.line_density, c.fragments), (10.0, 6.0));
    }
}
