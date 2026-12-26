//! Colour corrections: changes to a picture's colours worked out pixel by pixel (as measured):
//!
//! - **Brightness / contrast**: brightness adds levels; contrast steepens or flattens the levels
//!   round the middle (with more contrast the brightness moves what is steepened, with less it
//!   moves the result).
//! - **Hue / saturation / luminosity**: the hue turned (keeping each colour's largest and smallest
//!   channel), the saturation taken towards a grey of the colour's lightness or out towards the
//!   fullest colour of that lightness, the colour mixed towards white or black.
//! - **Posterization**: the levels cut into a few even steps.
//! - **Reverse gradient**: every channel turned over.
//! - **Level correction**: input ends and a middle (a gamma), output ends; for all channels and each.
//! - **Tone curve**: a curve through control points (a clamped quadratic B-spline), for all
//!   channels and each.
//! - **Colour balance**: each channel bent (a gamma) in the shadows, half tones and highlights,
//!   optionally keeping the brightness.
//! - **Binarization**: black or white by the colour's luma against a threshold.
//!
//! Pictures are premultiplied; colours are worked on straight and their opacity kept. Inside a
//! selection the change goes only as far as each pixel is selected.

use crate::blocks::{Part, Plan, Watch, rework, side_for};
use crate::geom::IRect;
use crate::raster::Raster;
use crate::selection::Selection;

/// One channel's (or all channels') level correction, in levels 0..255.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    /// The input level that becomes the darkest output.
    pub shadow: f32,
    /// The middle wedge's place between the shadow and the highlight, 0..1 (0.5: no gamma).
    pub middle: f32,
    /// The input level that becomes the lightest output.
    pub highlight: f32,
    pub out_low: f32,
    pub out_high: f32,
}

impl Default for Levels {
    fn default() -> Levels {
        Levels { shadow: 0.0, middle: 0.5, highlight: 255.0, out_low: 0.0, out_high: 255.0 }
    }
}

impl Levels {
    /// The gamma the middle wedge stands for: its place raised to it gives one half (measured),
    /// in steps of 1/4096, never under 0.1 or over 9.99.
    pub fn gamma(&self) -> f32 {
        let f = if self.middle.is_finite() { self.middle.clamp(1e-6, 1.0 - 1e-6) } else { 0.5 };
        let g = (0.5f32.ln() / f.ln()).clamp(0.1, 9.99);
        (g * 4096.0).round() / 4096.0
    }

    /// Level `v` (0..255) corrected.
    pub fn map(&self, v: f32) -> f32 {
        let span = (self.highlight - self.shadow).max(1e-3);
        let x = ((v - self.shadow) / span).clamp(0.0, 1.0);
        let y = x.powf(self.gamma());
        (self.out_low + y * (self.out_high - self.out_low)).clamp(0.0, 255.0)
    }

    pub fn is_identity(&self) -> bool {
        *self == Levels::default()
    }
}

/// A tone curve: control points (input, output), levels 0..255, sorted by input, the two ends
/// included.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub points: Vec<(f32, f32)>,
}

impl Default for Curve {
    fn default() -> Curve {
        Curve { points: vec![(0.0, 0.0), (255.0, 255.0)] }
    }
}

impl Curve {
    pub fn is_identity(&self) -> bool {
        self.points.len() == 2
            && self.points.first() == Some(&(0.0, 0.0))
            && self.points.last() == Some(&(255.0, 255.0))
    }

    /// The curve drawn through its control points: a clamped quadratic B-spline (measured: each
    /// inner point pulls the curve, which meets the ends and passes the middle of each inner side
    /// of the control polygon), as points along it.
    pub fn path(&self) -> Vec<(f32, f32)> {
        let p = &self.points;
        let n = p.len();
        let mut out = Vec::new();
        if n < 3 {
            out.extend(p.iter().copied());
            return out;
        }
        let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        for i in 1..n - 1 {
            let (Some(&prev), Some(&ctrl), Some(&next)) = (p.get(i - 1), p.get(i), p.get(i + 1)) else { continue };
            let start = if i == 1 { prev } else { mid(prev, ctrl) };
            let end = if i == n - 2 { next } else { mid(ctrl, next) };
            const STEPS: usize = 48;
            for k in 0..=STEPS {
                if k == 0 && i > 1 {
                    continue;
                }
                let t = k as f32 / STEPS as f32;
                let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * (1.0 - t) * t, t * t);
                out.push((a * start.0 + b * ctrl.0 + c * end.0, a * start.1 + b * ctrl.1 + c * end.1));
            }
        }
        out
    }

    /// The curve as a table: the output for each input level.
    pub fn table(&self) -> [u8; 256] {
        let path = self.path();
        let mut t = [0u8; 256];
        for (v, out) in t.iter_mut().enumerate() {
            let x = v as f32;
            // the path's x only grows (control points sorted by input)
            let y = match path.iter().position(|q| q.0 >= x) {
                Some(0) => path.first().map_or(x, |q| q.1),
                Some(i) => {
                    let (Some(a), Some(b)) = (path.get(i - 1), path.get(i)) else { continue };
                    if b.0 - a.0 > 1e-6 { a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0) } else { b.1 }
                }
                None => path.last().map_or(x, |q| q.1),
            };
            *out = level(y);
        }
        t
    }

    /// The most control points a curve holds, the two ends included.
    pub const MAX_POINTS: usize = 32;

    /// Adds a control point at `x` (on the curve as it stands), keeping the order; returns its
    /// index. An input already taken moves that point. A full curve (`MAX_POINTS`) takes no more:
    /// the press adds nothing and gives `None`.
    pub fn add(&mut self, x: f32, y: f32) -> Option<usize> {
        let (x, y) = (x.clamp(0.0, 255.0), y.clamp(0.0, 255.0));
        if let Some(i) = self.points.iter().position(|p| (p.0 - x).abs() < 1.0) {
            if let Some(p) = self.points.get_mut(i) {
                p.1 = y;
            }
            return Some(i);
        }
        let full = self.points.len() >= Self::MAX_POINTS;
        if full {
            return None;
        }
        let i = self.points.iter().position(|p| p.0 > x).unwrap_or(self.points.len());
        self.points.insert(i, (x, y));
        Some(i)
    }

    /// Moves point `i` (the ends only up and down; inner points between their neighbours).
    pub fn move_point(&mut self, i: usize, x: f32, y: f32) {
        let n = self.points.len();
        let lo = if i == 0 { 0.0 } else { self.points.get(i - 1).map_or(0.0, |p| p.0 + 1.0) };
        let hi = if i + 1 >= n { 255.0 } else { self.points.get(i + 1).map_or(255.0, |p| p.0 - 1.0) };
        if let Some(p) = self.points.get_mut(i) {
            p.0 = if i == 0 || i + 1 == n { p.0 } else { x.clamp(lo, hi.max(lo)) };
            p.1 = y.clamp(0.0, 255.0);
        }
    }

    /// Takes an inner point out (the ends stay).
    pub fn remove(&mut self, i: usize) {
        if i > 0 && i + 1 < self.points.len() {
            self.points.remove(i);
        }
    }
}

/// Where in the levels a colour balance acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    Shadow,
    HalfTone,
    Highlight,
}

/// A colour correction with its settings.
#[derive(Clone, Debug, PartialEq)]
pub enum Correction {
    /// Brightness and contrast, −100..100 each.
    BrightnessContrast {
        brightness: f32,
        contrast: f32,
    },
    /// Hue −180..180 degrees, saturation and luminosity −100..100.
    HueSaturation {
        hue: f32,
        saturation: f32,
        luminosity: f32,
    },
    /// Levels 2..20.
    Posterize {
        levels: u32,
    },
    Reverse,
    /// All channels, then red, green, blue.
    Levels([Levels; 4]),
    /// All channels, then red, green, blue.
    ToneCurve([Curve; 4]),
    /// Cyan–red, magenta–green, yellow–blue levels (−100..100) for the shadows, half tones and
    /// highlights; whether the brightness is kept.
    ColourBalance {
        levels: [[f32; 3]; 3],
        keep: bool,
    },
    /// Threshold 1..255; with `keep_alpha` the opacity stays as it was (else it is made whole or
    /// nothing).
    Binarize {
        threshold: u32,
        keep_alpha: bool,
    },
    /// Each pixel's brightness picks a colour along a gradient.
    GradientMap(crate::gradmap::GradientMap),
    /// The colours carried over to a source picture's (Edit › Tonal Correction only).
    ColorMatch(crate::colormatch::ColorMatch),
}

/// A level rounded into 0..255.
fn level(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// A level rounded down into 0..255 (a whole level that lands a hair under stays whole).
fn level_down(v: f32) -> u8 {
    (v + 1e-3).floor().clamp(0.0, 255.0) as u8
}

/// Straight 0..255 colour of a premultiplied pixel.
fn straight(p: [u8; 4]) -> [f32; 3] {
    let a = f32::from(p[3]);
    if a <= 0.0 {
        return [0.0; 3];
    }
    [0, 1, 2].map(|i| (f32::from(p.get(i).copied().unwrap_or(0)) * 255.0 / a).min(255.0))
}

/// A straight colour (0..255) at opacity `a` as a premultiplied pixel.
fn premultiplied(c: [u8; 3], a: u8) -> [u8; 4] {
    let k = |v: u8| ((u32::from(v) * u32::from(a) + 127) / 255) as u8;
    [k(c[0]), k(c[1]), k(c[2]), a]
}

/// The contrast's slope and how its result is rounded: steeper above 0, flatter below; a value
/// half way rounds towards the side of the middle its input was on (measured: 128 → 129 and 126 →
/// 124 at +50).
fn contrast_level(v: f32, brightness: f32, contrast: f32) -> u8 {
    let c = contrast.clamp(-100.0, 100.0);
    let b = brightness.clamp(-100.0, 100.0);
    let (x, side) = if c >= 0.0 {
        let input = v + b;
        if c >= 100.0 {
            return if input >= 128.0 { 255 } else { 0 };
        }
        ((input - 127.5) * 100.0 / (100.0 - c) + 127.5, input)
    } else {
        // the output's ends move in by whole levels (measured: -50 gives 63 ... 192)
        let lo = (127.5 * -c / 100.0).floor();
        let hi = 255.0 - lo;
        (lo + v * (hi - lo) / 255.0 + b, v)
    };
    let r = if side >= 128.0 { (x + 0.5).floor() } else { (x - 0.5).ceil() };
    r.clamp(0.0, 255.0) as u8
}

/// A colour's hue turned by `deg` degrees, keeping its largest and smallest channel (0..1).
fn turn_hue(c: [f32; 3], deg: f32) -> [f32; 3] {
    let [r, g, b] = c;
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    if d <= 1e-6 || deg == 0.0 {
        return c;
    }
    let h = if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    let h = (h + deg / 60.0).rem_euclid(6.0);
    let x = d * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r1, g1, b1) = match h as u32 {
        0 => (d, x, 0.0),
        1 => (x, d, 0.0),
        2 => (0.0, d, x),
        3 => (0.0, x, d),
        4 => (x, 0.0, d),
        _ => (d, 0.0, x),
    };
    [r1 + mn, g1 + mn, b1 + mn]
}

/// The saturation changed by `s` (−100..100), 0..1 colour (measured; see the module's notes):
/// value V the largest channel, saturation S, lightness L = V (1 − S / 2); less saturation moves
/// (S, V) towards (0, L), more towards (1, 2L) as far as V stays within white.
fn saturate(c: [f32; 3], s: f32) -> [f32; 3] {
    let [r, g, b] = c;
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    // greys have no colour to take away or add (measured: 128 stays 128)
    if mx <= 0.0 || s == 0.0 || mx - mn <= 1e-6 {
        return c;
    }
    let sat = (mx - mn) / mx;
    let l = mx * (1.0 - sat / 2.0);
    let (s2, v2) = if s < 0.0 {
        let t = (-s / 100.0).min(1.0);
        (sat * (1.0 - t), mx - t * (mx - l))
    } else {
        let target = 2.0 * l;
        let mut t = (s / 100.0).min(1.0);
        if target > mx {
            t = t.min((1.0 - mx) / (target - mx));
        }
        (sat + t * (1.0 - sat), mx + t * (target - mx))
    };
    let lo = v2 * (1.0 - s2);
    let span = mx - mn;
    let place = |v: f32| if span > 1e-6 { (v - mn) / span } else { 0.0 };
    [r, g, b].map(|v| lo + place(v) * (v2 - lo))
}

/// The luminosity changed by `l` (−1..1), 0..1 colour: darker scales the colour towards black;
/// lighter takes its value (largest channel) towards white and its saturation down by as much,
/// its hue kept (measured: (46, 34, 10) at +50 shows (150, 130, 91), not a mix with white).
fn lighten(c: [f32; 3], l: f32) -> [f32; 3] {
    if l < 0.0 {
        return c.map(|v| v * (1.0 + l));
    }
    let [r, g, b] = c;
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    if mx - mn <= 1e-6 {
        return c.map(|v| v + (1.0 - v) * l);
    }
    let sat = (mx - mn) / mx;
    let (v2, s2) = (mx + (1.0 - mx) * l, sat * (1.0 - l));
    let lo = v2 * (1.0 - s2);
    c.map(|v| lo + (v - mn) / (mx - mn) * (v2 - lo))
}

/// A gamma curve that brings input level `127.5 − d` to the middle.
fn bend(v: f32, d: f32) -> f32 {
    if d == 0.0 {
        return v;
    }
    let f = ((127.5 - d) / 255.0).clamp(0.01, 0.99);
    let g = 0.5f32.ln() / f.ln();
    255.0 * (v / 255.0).clamp(0.0, 1.0).powf(g)
}

impl Correction {
    /// The undo step's name (the menu item's).
    pub fn name(&self) -> &'static str {
        match self {
            Correction::BrightnessContrast { .. } => "Brightness/Contrast",
            Correction::HueSaturation { .. } => "Hue/Saturation/Luminosity",
            Correction::Posterize { .. } => "Posterization",
            Correction::Reverse => "Reverse Gradient",
            Correction::Levels(_) => "Level Correction",
            Correction::ToneCurve(_) => "Tone Curve",
            Correction::ColourBalance { .. } => "Color balance",
            Correction::Binarize { .. } => "Binarization",
            Correction::GradientMap(_) => "Gradient map",
            Correction::ColorMatch(_) => "Color Match",
        }
    }

    /// The colour each brightness level gives, for the corrections that go by a pixel's
    /// brightness alone (the gradient map).
    pub fn by_brightness(&self) -> Option<Vec<[u8; 3]>> {
        match self {
            Correction::GradientMap(m) => Some(m.table()),
            _ => None,
        }
    }

    /// Each channel's table, for the corrections that treat channels apart.
    fn tables(&self) -> Option<[[u8; 256]; 3]> {
        let mut t = [[0u8; 256]; 3];
        for (c, table) in t.iter_mut().enumerate() {
            for (v, out) in table.iter_mut().enumerate() {
                let x = v as f32;
                *out = match self {
                    Correction::BrightnessContrast { brightness, contrast } => {
                        contrast_level(x, *brightness, *contrast)
                    }
                    Correction::Posterize { levels } => {
                        // in 16 bits: the step is how many of the n - 1 boundaries lie below the
                        // level, each step an even share of 65535, back to 8 bits (measured: at
                        // 20 levels 165 gives 161 and 166 gives 175)
                        let n = (*levels).clamp(2, 20);
                        let x = (257 * v as u32).saturating_sub(1);
                        let step = (x * n / 65536).min(n - 1);
                        ((step * 65535 / (n - 1)) >> 8) as u8
                    }
                    Correction::Reverse => 255 - v as u8,
                    Correction::Levels(l) => {
                        let own = l.get(c + 1).map_or(x, |l| l.map(x));
                        level(l.first().map_or(own, |l| l.map(own)))
                    }
                    Correction::ToneCurve(_) => 0,
                    Correction::ColourBalance { levels, keep } => level(balance(x, c, levels, *keep)),
                    Correction::HueSaturation { .. }
                    | Correction::Binarize { .. }
                    | Correction::GradientMap(_)
                    | Correction::ColorMatch(_) => {
                        return None;
                    }
                };
            }
        }
        if let Correction::ToneCurve(curves) = self {
            let all = curves.first().map(Curve::table);
            for (c, table) in t.iter_mut().enumerate() {
                let own = curves.get(c + 1).map(Curve::table);
                for (v, out) in table.iter_mut().enumerate() {
                    let a = own.map_or(v as u8, |o| o.get(v).copied().unwrap_or(0));
                    *out = all.map_or(a, |m| m.get(usize::from(a)).copied().unwrap_or(a));
                }
            }
        }
        Some(t)
    }

    /// A straight colour (0..255) corrected.
    pub fn colour(&self, c: [u8; 3]) -> [u8; 3] {
        if let Correction::GradientMap(m) = self {
            return m.colour_at(crate::gradmap::GradientMap::level_of(c) as f32 / 255.0).map(|v| level(v * 255.0));
        }
        if let Some(t) = self.tables() {
            return [0, 1, 2].map(|i| {
                t.get(i).and_then(|t| t.get(usize::from(c.get(i).copied().unwrap_or(0)))).copied().unwrap_or(0)
            });
        }
        self.pixel_colour(c.map(f32::from))
    }

    /// The corrections that look at a whole colour.
    fn pixel_colour(&self, c: [f32; 3]) -> [u8; 3] {
        match self {
            Correction::HueSaturation { hue, saturation, luminosity } => {
                // the hue, then the luminosity, then the saturation (measured on combined
                // settings: within 2 levels over 128 colours)
                let mut x = c.map(|v| v / 255.0);
                x = turn_hue(x, hue.clamp(-180.0, 180.0));
                x = lighten(x, luminosity.clamp(-100.0, 100.0) / 100.0);
                x = saturate(x, saturation.clamp(-100.0, 100.0));
                // whole levels, rounded down (integer maths, every step truncated)
                x.map(|v| level_down(v * 255.0))
            }
            Correction::Binarize { threshold, .. } => {
                // the grey in whole levels, rounded down; white from the threshold up
                let [wr, wg, wb] = crate::fills::LUMA.map(f64::from);
                let [r, g, b] = c.map(f64::from);
                let grey = ((wr * r + wg * g + wb * b) / 255.0).min(1.0) * 255.0;
                if grey.floor() >= f64::from((*threshold).clamp(1, 255)) { [255; 3] } else { [0; 3] }
            }
            Correction::ColorMatch(m) => m.colour(c.map(level)),
            _ => c.map(level),
        }
    }

    /// `src` corrected (only as far as `selection` selects each pixel, when there is one).
    pub fn apply(&self, src: &Raster, selection: Option<&Selection>) -> Raster {
        self.work(src, selection, None, &Watch::default()).unwrap_or_else(|| src.clone())
    }

    /// As [`Correction::apply`], watched by `watch`: none when it was stopped. With `only`, no more than
    /// what lies in it is corrected.
    pub fn work(
        &self,
        src: &Raster,
        selection: Option<&Selection>,
        only: Option<IRect>,
        watch: &Watch,
    ) -> Option<Raster> {
        let tables = self.tables();
        let by_brightness = self.by_brightness();
        let binarize_alpha = matches!(self, Correction::Binarize { keep_alpha: false, .. });
        let new = |p: [u8; 4]| {
            let c = straight(p);
            let new = match (&tables, &by_brightness) {
                (Some(t), _) => [0, 1, 2].map(|j| {
                    let v = level(c.get(j).copied().unwrap_or(0.0));
                    t.get(j).and_then(|t| t.get(usize::from(v))).copied().unwrap_or(v)
                }),
                (None, Some(b)) => {
                    let lv = crate::gradmap::GradientMap::level_of(c.map(level));
                    b.get(lv).copied().unwrap_or([0; 3])
                }
                (None, None) => self.pixel_colour(c.map(|v| v.round())),
            };
            let a = if binarize_alpha { if p[3] >= 128 { 255 } else { 0 } } else { p[3] };
            premultiplied(new, a)
        };
        let make = |block: IRect, part: &Part| {
            let mut out = part.cut(&part.px, block);
            // (pixels alike mostly lie together: each colour is worked out once in a row)
            let mut last = ([0u8; 4], [0u8; 4]);
            for p in out.as_chunks_mut::<4>().0.iter_mut().filter(|p| p[3] > 0) {
                if *p != last.0 {
                    last = (*p, new(*p));
                }
                *p = last.1;
            }
            out
        };
        let area = selection.map_or(src.bounds(), Selection::bounds).intersect(only.unwrap_or(src.bounds()));
        let plan = Plan { area, selection, side: side_for(0), clear_stays: true };
        rework(src, &plan, watch, |b| b, make)
    }
}

/// Channel `c` (0 red, 1 green, 2 blue) of level `v` through the colour balance.
fn balance(v: f32, c: usize, levels: &[[f32; 3]; 3], keep: bool) -> f32 {
    let get = |r: usize, ch: usize| levels.get(r).and_then(|l| l.get(ch)).copied().unwrap_or(0.0).clamp(-100.0, 100.0);
    if !keep {
        return balance_level(v, get(0, c), get(1, c), get(2, c));
    }
    let mut x = v;
    // shadows: the other channels' black points rise instead (measured: +100 red puts green's
    // and blue's at 99.5)
    let sh = [get(0, 0), get(0, 1), get(0, 2)];
    let top = sh.iter().copied().fold(f32::MIN, f32::max);
    let black = (top - sh.get(c).copied().unwrap_or(0.0)) * 0.995;
    if black > 0.0 {
        x = ((x - black) * 255.0 / (255.0 - black)).max(0.0);
    }
    // half tones
    let mid = [get(1, 0), get(1, 1), get(1, 2)];
    let mean = mid.iter().sum::<f32>() / 3.0;
    x = bend(x, 0.5 * 1.15 * (mid.get(c).copied().unwrap_or(0.0) - mean));
    // highlights
    let hi = [get(2, 0), get(2, 1), get(2, 2)];
    let low = hi.iter().copied().fold(f32::MAX, f32::min);
    let white = 255.0 - (hi.get(c).copied().unwrap_or(0.0) - low) * 0.995;
    if white < 255.0 {
        x = (x * 255.0 / white.max(1.0)).min(255.0);
    }
    x
}

/// Colour balance without keeping the brightness, for one channel's level `v` (0..255) and its
/// shadow `s`, half-tone `m` and highlight `h` numbers: one level from a black point to a white
/// point with its middle at a share of the way, as the level correction draws it. Lowered shadows
/// lift the black point 0.96 a unit and raised highlights lower the white point alike; each
/// number also moves the middle (measured: shadows -100 on red take 128 to 25, highlights +100 take
/// it to 218).
fn balance_level(v: f32, s: f32, m: f32, h: f32) -> f32 {
    let mut share = 0.5 - 0.2 * m / 100.0;
    let (mut black, mut white) = (0.0f32, 255.0f32);
    if h > 0.0 {
        share -= 0.12 * h / 100.0;
        white = (255.0 - 0.96 * h).trunc();
    } else {
        share -= 0.08 * h / 100.0;
    }
    if s > 0.0 {
        share -= 0.08 * s / 100.0;
    } else {
        black = (0.96 * -s).trunc();
        share -= 0.12 * s / 100.0;
    }
    if v <= black {
        return 0.0;
    }
    if v >= white {
        return 255.0;
    }
    // the middle in whole levels, strictly inside, and the gamma that takes it to half (in
    // 4096ths, 0.1..9.99)
    let middle = (black + (white - black) * share).trunc().clamp(black + 1.0, white - 1.0);
    let t = (middle - black) / (white - black);
    let gamma = ((0.5f32.ln() / t.ln()) * 4096.0).round() / 4096.0;
    (255.0 * ((v - black) / (white - black)).powf(gamma.clamp(0.1, 9.99)) + 0.5).trunc()
}

/// How many pixels of `src` have each level, per channel (red, green, blue) and for their mean,
/// for the level correction's histogram (clear pixels left out).
pub fn histogram(src: &Raster) -> [[u32; 256]; 4] {
    let (cols, rows) = src.grid();
    let rows: Vec<u32> = (0..rows).collect();
    let mut h = [[0u32; 256]; 4];
    for row in crate::par::map(&rows, |ty| levels_in_row(src, cols, *ty)) {
        for (all, some) in h.iter_mut().flatten().zip(row.iter().flatten()) {
            *all += some;
        }
    }
    h
}

/// [`histogram`] of the tiles in row `ty`.
fn levels_in_row(src: &Raster, cols: u32, ty: u32) -> Box<[[u32; 256]; 4]> {
    let mut h = Box::new([[0u32; 256]; 4]);
    for tx in 0..cols {
        let Some(tile) = src.tile(tx, ty) else { continue };
        for p in tile.px.read().as_chunks::<4>().0 {
            if p[3] == 0 {
                continue;
            }
            let c = if p[3] == 255 { [p[0], p[1], p[2]] } else { straight(*p).map(level) };
            let m = ((u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2])) / 3) as u8;
            for (h, v) in h.iter_mut().zip([m, c[0], c[1], c[2]]) {
                if let Some(n) = h.get_mut(usize::from(v)) {
                    *n += 1;
                }
            }
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bc(b: f32, c: f32, v: u8) -> u8 {
        Correction::BrightnessContrast { brightness: b, contrast: c }.colour([v; 3])[0]
    }

    #[test]
    fn brightness_and_contrast_as_measured() {
        // brightness adds levels
        assert_eq!([bc(50.0, 0.0, 0), bc(50.0, 0.0, 100), bc(50.0, 0.0, 220)], [50, 150, 255]);
        assert_eq!([bc(-50.0, 0.0, 128), bc(-50.0, 0.0, 255), bc(-50.0, 0.0, 30)], [78, 205, 0]);
        // contrast +50 steepens round the middle (measured 80 → 32, 96 → 64, 126 → 124, 129 → 131)
        assert_eq!([bc(0.0, 50.0, 80), bc(0.0, 50.0, 96), bc(0.0, 50.0, 126), bc(0.0, 50.0, 129)], [32, 64, 124, 131]);
        // −50 flattens to 63 … 192, −100 to 127 / 128, +100 is a step at 128
        assert_eq!([bc(0.0, -50.0, 0), bc(0.0, -50.0, 255)], [63, 192]);
        assert_eq!([bc(0.0, -100.0, 0), bc(0.0, -100.0, 255)], [127, 128]);
        assert_eq!([bc(0.0, 100.0, 127), bc(0.0, 100.0, 128)], [0, 255]);
        // both: brightness first with more contrast, after with less (measured)
        assert!((i32::from(bc(30.0, 40.0, 96)) - 125).abs() <= 1 && (i32::from(bc(30.0, 40.0, 129)) - 180).abs() <= 1);
        assert!(
            (i32::from(bc(-20.0, -30.0, 96)) - 85).abs() <= 1 && (i32::from(bc(-20.0, -30.0, 198)) - 157).abs() <= 1
        );
    }

    fn hsl(h: f32, s: f32, l: f32, c: [u8; 3]) -> [u8; 3] {
        Correction::HueSaturation { hue: h, saturation: s, luminosity: l }.colour(c)
    }

    fn near(a: [u8; 3], b: [u8; 3], tol: i32) -> bool {
        a.iter().zip(b).all(|(x, y)| (i32::from(*x) - i32::from(y)).abs() <= tol)
    }

    #[test]
    fn hue_saturation_luminosity_as_measured() {
        // hue +60: red to yellow, orange to its green
        assert!(near(hsl(60.0, 0.0, 0.0, [255, 0, 0]), [255, 255, 0], 0));
        assert!(near(hsl(60.0, 0.0, 0.0, [200, 150, 100]), [150, 200, 100], 1));
        assert!(near(hsl(-90.0, 0.0, 0.0, [255, 0, 0]), [127, 0, 255], 1));
        assert!(near(hsl(180.0, 0.0, 0.0, [30, 60, 90]), [90, 60, 30], 1));
        assert_eq!(hsl(90.0, 0.0, 0.0, [128, 128, 128]), [128, 128, 128]);
        // less saturation: towards the grey of the colour's lightness (measured)
        assert!(near(hsl(0.0, -50.0, 0.0, [255, 0, 0]), [192, 96, 96], 1));
        assert!(near(hsl(0.0, -50.0, 0.0, [200, 150, 100]), [175, 153, 131], 1));
        assert!(near(hsl(0.0, -50.0, 0.0, [30, 60, 90]), [50, 63, 76], 1));
        assert!(near(hsl(0.0, -100.0, 0.0, [255, 0, 0]), [128, 128, 128], 1));
        // more: out towards the fullest colour of that lightness, V kept within white
        assert!(near(hsl(0.0, 50.0, 0.0, [139, 99, 84]), [180, 88, 54], 2));
        assert!(near(hsl(0.0, 100.0, 0.0, [139, 99, 84]), [223, 60, 0], 2));
        assert!(near(hsl(0.0, 25.0, 0.0, [113, 184, 141]), [97, 212, 142], 2));
        assert!(near(hsl(0.0, 100.0, 0.0, [113, 184, 141]), [58, 255, 135], 2));
        assert!(near(hsl(0.0, 50.0, 0.0, [158, 148, 190]), [145, 111, 255], 2));
        // luminosity mixes towards white or black
        assert!(near(hsl(0.0, 0.0, 50.0, [128, 128, 128]), [191, 191, 191], 1));
        assert!(near(hsl(0.0, 0.0, 50.0, [255, 0, 0]), [255, 127, 127], 1));
        assert!(near(hsl(0.0, 0.0, -50.0, [200, 150, 100]), [100, 75, 50], 1));
        assert_eq!(hsl(0.0, 0.0, 100.0, [30, 60, 90]), [255; 3]);
        assert_eq!(hsl(0.0, 0.0, -100.0, [30, 60, 90]), [0; 3]);
        // lighter: the value up and the saturation down by as much, not a mix with white
        assert!(near(hsl(0.0, 0.0, 50.0, [46, 34, 10]), [150, 130, 91], 1));
        // greys keep under more saturation
        assert_eq!(hsl(0.0, 50.0, 0.0, [128, 128, 128]), [128, 128, 128]);
        // all three: the hue, the luminosity, then the saturation (measured)
        assert!(near(hsl(30.0, 40.0, -20.0, [240, 200, 210]), [255, 161, 130], 2));
        assert!(near(hsl(-45.0, -30.0, 30.0, [255, 0, 0]), [229, 116, 200], 2));
        assert!(near(hsl(-45.0, -30.0, 30.0, [46, 34, 10]), [100, 61, 64], 2));
    }

    #[test]
    fn hue_saturation_luminosity_rounds_down() {
        // luminosity +50 takes grey 128 to 191.5: the level below, as measured
        assert_eq!(hsl(0.0, 0.0, 50.0, [128; 3]), [191; 3]);
        assert_eq!(hsl(0.0, 0.0, 50.0, [255, 0, 0]), [255, 127, 127]);
        assert_eq!(hsl(0.0, 0.0, 50.0, [46, 34, 10]), [150, 130, 91]);
        assert_eq!(hsl(-90.0, 0.0, 0.0, [255, 0, 0]), [127, 0, 255]);
        // whole levels stay whole
        assert_eq!(hsl(60.0, 0.0, 0.0, [200, 150, 100]), [150, 200, 100]);
        assert_eq!(hsl(180.0, 0.0, 0.0, [30, 60, 90]), [90, 60, 30]);
        // the measured saturation patches within a level
        for (s, c, want) in [
            (-50.0, [255, 0, 0], [192, 96, 96]),
            (-50.0, [30, 60, 90], [50, 63, 76]),
            (50.0, [139, 99, 84], [180, 88, 54]),
            (100.0, [139, 99, 84], [223, 60, 0]),
            (25.0, [113, 184, 141], [97, 212, 142]),
            (100.0, [113, 184, 141], [58, 255, 135]),
            (50.0, [158, 148, 190], [145, 111, 255]),
        ] {
            assert!(near(hsl(0.0, s, 0.0, c), want, 1), "{s} {c:?}: {:?} not {want:?}", hsl(0.0, s, 0.0, c));
        }
    }

    #[test]
    fn posterization_reverse_and_binarization_as_measured() {
        let p = |n: u32, v: u8| Correction::Posterize { levels: n }.colour([v; 3])[0];
        assert_eq!([0, 32, 64, 96, 128, 160, 192, 224].map(|v| p(8, v)), [0, 36, 73, 109, 146, 182, 219, 255]);
        assert_eq!([0, 85, 86, 170, 171].map(|v| p(3, v)), [0, 0, 127, 127, 255]);
        assert_eq!([16, 32, 40, 224].map(|v| p(20, v)), [13, 26, 40, 229]);
        // the steps' edges in 16 bits (measured at 20 levels on a grey ramp)
        assert_eq!(
            [115, 165, 166, 179, 217, 230, 243, 255].map(|v| p(20, v)),
            [121, 161, 175, 188, 229, 242, 255, 255]
        );
        assert_eq!(p(1, 200), p(2, 200));
        assert_eq!(Correction::Reverse.colour([0, 128, 255]), [255, 127, 0]);
        let b = |t: u32, c: [u8; 3]| Correction::Binarize { threshold: t, keep_alpha: true }.colour(c)[0];
        assert_eq!([b(127, [126; 3]), b(127, [127; 3])], [0, 255]);
        // the luma decides: red turns white at 215 against 64
        assert_eq!([b(64, [214, 0, 0]), b(64, [215, 0, 0])], [0, 255]);
        assert_eq!([b(127, [0, 255, 0]), b(127, [255, 0, 0])], [255, 0]);
    }

    #[test]
    fn binarization_and_the_grey_expression_take_the_stored_luma_weights() {
        let b = |t: u32, c: [u8; 3]| Correction::Binarize { threshold: t, keep_alpha: true }.colour(c)[0];
        // (8, 214, 0) comes to 127.93 with these weights (128.01 with Rec. 601's): black at 128
        assert_eq!([b(128, [8, 214, 0]), b(127, [8, 214, 0]), b(128, [8, 215, 0])], [0, 255, 255]);
        // greys keep their level: white from their own level up
        assert_eq!([b(127, [127; 3]), b(128, [127; 3]), b(255, [255; 3]), b(1, [0; 3])], [255, 0, 255, 0]);
        // the grey expression reads the same weights, rounded down
        let g = crate::fills::Expression::Grey.apply([8.0 / 255.0, 214.0 / 255.0, 0.0, 1.0]);
        assert_eq!((g[0] * 255.0).round(), 127.0);
    }

    #[test]
    fn levels_as_measured() {
        let l = |lv: Levels, v: u8| {
            Correction::Levels([lv, Levels::default(), Levels::default(), Levels::default()]).colour([v; 3])[0]
        };
        let s = 75.0 * 255.0 / 380.0;
        let shadow = Levels { shadow: s, ..Levels::default() };
        assert!((i32::from(l(shadow, 64)) - 17).abs() <= 1 && (i32::from(l(shadow, 128)) - 97).abs() <= 1);
        let both = Levels { shadow: s, highlight: 255.0 - s, ..Levels::default() };
        assert!((i32::from(l(both, 64)) - 23).abs() <= 1 && (i32::from(l(both, 128)) - 129).abs() <= 1);
        let gamma = Levels { shadow: s, highlight: 255.0 - s, middle: 155.0 / 230.0, ..Levels::default() };
        assert!((i32::from(l(gamma, 128)) - 77).abs() <= 1 && (i32::from(l(gamma, 192)) - 220).abs() <= 1);
        let out = Levels { out_low: 49.0, out_high: 205.0, middle: 150.0 / 380.0, ..Levels::default() };
        assert!((i32::from(l(out, 128)) - 143).abs() <= 1 && (i32::from(l(out, 16)) - 69).abs() <= 1);
        assert_eq!(l(out, 0), 49);
    }

    #[test]
    fn the_levels_gamma_stays_within_a_tenth_and_9_99() {
        let g = |middle: f32| Levels { middle, ..Levels::default() }.gamma();
        assert_eq!(g(0.5), 1.0);
        // the middle wedge near the highlight: x^9.99, near the shadow: x^0.1
        assert!((g(0.98) - 9.99).abs() < 1.0 / 4096.0, "{}", g(0.98));
        assert!((g(0.0001) - 0.1).abs() < 1.0 / 4096.0, "{}", g(0.0001));
        assert_eq!(g(f32::NAN), 1.0);
        let far = Levels { middle: 0.98, ..Levels::default() };
        assert!((far.map(127.5) - 255.0 * 0.5f32.powf(9.99)).abs() < 0.01, "{}", far.map(127.5));
        // in steps of 1/4096
        assert_eq!(g(0.7) * 4096.0, (g(0.7) * 4096.0).round());
    }

    #[test]
    fn the_tone_curve_is_a_quadratic_b_spline_through_its_control_points() {
        let one = Curve { points: vec![(0.0, 0.0), (128.0, 192.0), (255.0, 255.0)] };
        let t = one.table();
        assert!((i32::from(t[128]) - 160).abs() <= 1, "{}", t[128]);
        assert_eq!((t[0], t[255]), (0, 255));
        let two = Curve { points: vec![(0.0, 0.0), (128.0, 192.0), (192.0, 128.0), (255.0, 255.0)] };
        let t = two.table();
        // measured: 128 → 156, 160 → 160, 200 → 168
        for (v, want) in [(128, 156), (160, 160), (200, 168), (64, 89)] {
            assert!((i32::from(t[v]) - want).abs() <= 1, "{v}: {} not {want}", t[v]);
        }
        assert_eq!(Curve::default().table()[77], 77);
        let mut c = Curve::default();
        assert_eq!(c.add(100.0, 150.0), Some(1));
        c.move_point(1, 300.0, 400.0);
        assert_eq!(c.points[1], (254.0, 255.0));
        c.remove(0);
        c.remove(1);
        assert!(c.is_identity());
    }

    #[test]
    fn the_tone_curve_holds_at_most_32_points() {
        let mut c = Curve::default();
        let added: Vec<Option<usize>> = (1..=40).map(|k| c.add(k as f32 * 6.0, 100.0)).collect();
        assert_eq!(c.points.len(), Curve::MAX_POINTS);
        assert_eq!(c.points.len(), 32);
        // the ends and 30 inner points; the 31st new point on is refused
        assert!(added.iter().take(30).all(Option::is_some));
        assert!(added.iter().skip(30).all(Option::is_none));
        assert_eq!(c.points.last(), Some(&(255.0, 255.0)));
        // a full curve still moves a point at an input it already holds
        assert_eq!(c.add(6.0, 20.0), Some(1));
        assert_eq!(c.points[1], (6.0, 20.0));
    }

    #[test]
    fn colour_balance_as_measured() {
        let cb = |levels: [[f32; 3]; 3], keep: bool, v: u8| Correction::ColourBalance { levels, keep }.colour([v; 3]);
        let z = [0.0; 3];
        // half tones without keeping the brightness: one channel bent
        assert!(near(cb([z, [50.0, 0.0, 0.0], z], false, 128), [151, 128, 128], 1));
        assert!(near(cb([z, [100.0, 0.0, 0.0], z], false, 128), [172, 128, 128], 1));
        assert!(near(cb([z, [-50.0, 0.0, 0.0], z], false, 128), [100, 128, 128], 1));
        assert!(near(cb([z, [50.0, 0.0, 0.0], z], false, 32), [53, 32, 32], 1));
        // keeping it: the others bent the other way
        assert!(near(cb([z, [50.0, 0.0, 0.0], z], true, 128), [146, 118, 118], 1));
        assert!(near(cb([z, [30.0, -60.0, 80.0], z], true, 128), [135, 76, 160], 2));
        assert!(near(cb([z, [50.0, 50.0, 0.0], z], true, 128), [137, 137, 107], 2));
        // shadows and highlights without: a gentler bend
        assert!(near(cb([[100.0, 0.0, 0.0], z, z], false, 128), [147, 128, 128], 1));
        assert!(near(cb([z, z, [-100.0, 0.0, 0.0]], false, 128), [106, 128, 128], 1));
        // lowered shadows and raised highlights move the black and white points (measured on a
        // grey ramp: black 96 and white 159, the middle moved)
        let shadows = |v: u8| cb([[-100.0, 0.0, 0.0], z, z], false, v);
        assert!(near(shadows(128), [25, 128, 128], 1) && near(shadows(160), [69, 160, 160], 1));
        assert!(near(shadows(224), [187, 224, 224], 1) && shadows(96)[0] == 0 && shadows(97)[0] <= 1);
        let highlights = |v: u8| cb([z, z, [100.0, 0.0, 0.0]], false, v);
        assert!(near(highlights(128), [218, 128, 128], 1) && near(highlights(64), [132, 64, 64], 1));
        assert_eq!((highlights(159)[0], highlights(158)[0] >= 254), (255, true));
        // with: the other channels' ends move
        assert!(near(cb([[100.0, 0.0, 0.0], z, z], true, 160), [160, 99, 99], 1));
        assert!(near(cb([z, z, [-100.0, 0.0, 0.0]], true, 64), [64, 105, 105], 1));
        assert!(near(cb([z, z, [-50.0, 0.0, 0.0]], true, 128), [128, 159, 159], 1));
    }

    #[test]
    fn corrections_keep_opacity_and_stay_inside_the_selection() {
        let mut r = Raster::new(4, 1);
        r.set_pixel(0, 0, [100, 50, 0, 128]);
        r.set_pixel(1, 0, [200, 100, 0, 255]);
        r.set_pixel(3, 0, [10, 20, 30, 255]);
        let sel = Selection::from_cover(4, 1, vec![255, 255, 0, 0]).unwrap();
        let out = Correction::Reverse.apply(&r, Some(&sel));
        // half transparent: straight (199, 100, 0) reversed (56, 155, 255) at half
        assert_eq!(out.pixel(0, 0)[3], 128);
        assert!(out.pixel(0, 0)[2] >= 127);
        assert_eq!(out.pixel(1, 0), [55, 155, 255, 255]);
        // outside the selection and clear pixels unchanged
        assert_eq!(out.pixel(3, 0), [10, 20, 30, 255]);
        assert_eq!(out.pixel(2, 0), [0; 4]);
        let h = histogram(&r);
        assert_eq!(h[1][200], 1);
        assert_eq!(h[0].iter().sum::<u32>(), 3);
        // binarizing without keeping opacity makes it whole or nothing
        let out = Correction::Binarize { threshold: 127, keep_alpha: false }.apply(&r, None);
        assert_eq!(out.pixel(0, 0)[3], 255);
    }
}
