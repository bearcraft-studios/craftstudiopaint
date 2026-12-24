//! What layers that aren't painted show, and the effects that change how a layer shows:
//!
//! - **Fill layers** show one colour everywhere (their mask says where).
//! - **Gradient layers** show a gradient along a line: colour stops from its start to its end,
//!   straight across (a line) or round its start (a circle), and past its ends either the end
//!   colours, the gradient again, the gradient mirrored, or nothing.
//! - **Layer colour** shows a layer's pixels in two colours by their brightness: dark ones in the
//!   layer colour, light ones in its sub colour, their opacity kept (measured: the colour plus
//!   (sub − colour) × the pixel's luma; the default colour (62, 140, 236) and white).
//! - **Tone** (screentone) turns a layer's darkness into black dots on a screen of its frequency
//!   (lines per inch at the document's resolution) and angle: a pixel is inked where the dot of
//!   its screen cell covers it, nothing elsewhere (measured: binary dots, black, the rest clear).
//!   Its darkness weighs red 28, green 77 and blue 151 parts in 256 (measured on pure red, green
//!   and blue: 0.892, 0.699 and 0.403 inked); round dots meet as a checkerboard at half and turn
//!   into round holes past it.
//!
//! - **Border** (edge) draws a band of a colour round a layer's drawn pixels, under them: a pixel
//!   is covered by T + 1.5 − D (clamped to 0..1), D its distance to the nearest drawn pixel and T
//!   the thickness (measured at 1, 3 and 10).
//! - **Expression colour** shows a layer in colour, in grey (each pixel its luma) or in black and
//!   white (black where the luma is under a threshold, white elsewhere, clear where the opacity is
//!   under another; measured).
//!
//! Pixels here are premultiplied 0..1.

use std::sync::{Arc, LazyLock, Mutex};

use crate::blend::Px;
use crate::colour::Rgba;
use crate::curve::Curve;

/// The layer colour effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerColour {
    pub on: bool,
    /// What dark pixels show as.
    pub main: Rgba,
    /// What light pixels show as.
    pub sub: Rgba,
}

/// The layer colour a layer starts with (measured: (62, 140, 236)) and its sub colour (white).
pub const LAYER_COLOUR: Rgba = Rgba::new(62.0 / 255.0, 140.0 / 255.0, 236.0 / 255.0, 1.0);

impl Default for LayerColour {
    fn default() -> LayerColour {
        LayerColour { on: false, main: LAYER_COLOUR, sub: Rgba::WHITE }
    }
}

impl LayerColour {
    /// A premultiplied pixel shown in the layer colour (when on).
    pub fn apply(&self, px: Px) -> Px {
        let a = px[3];
        if !self.on || a <= 0.0 {
            return px;
        }
        let [r, g, b] = [px[0] / a, px[1] / a, px[2] / a].map(|v| v.clamp(0.0, 1.0));
        let t = luma(r, g, b);
        let mix = |m: f32, s: f32| (m + (s - m) * t).clamp(0.0, 1.0) * a;
        [mix(self.main.r, self.sub.r), mix(self.main.g, self.sub.g), mix(self.main.b, self.sub.b), a]
    }
}

/// The weights of red, green and blue in a colour's brightness (a hair off Rec. 601's
/// 0.299 / 0.587 / 0.114).
pub const LUMA: [f32; 3] = [0.298912, 0.586611, 0.114478];

/// A colour's brightness, 0..1 (the luma the layer colour and tone read).
pub fn luma(r: f32, g: f32, b: f32) -> f32 {
    let [wr, wg, wb] = LUMA;
    wr * r + wg * g + wb * b
}

/// The shape a gradient spreads in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GradientShape {
    /// Straight across, along the line from its start to its end.
    Line,
    /// Round its start, reaching its end at the line's length.
    Circle,
    /// Round its start in an ellipse: one radius the line's length along the line, the other
    /// that times the gradient's `thickness`, across it.
    Ellipse,
}

/// What a gradient shows past its ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GradientEdge {
    /// The gradient again.
    Repeat,
    /// The gradient mirrored, back and forth.
    Reflect,
    /// The end colours, on and on.
    Extend,
    /// Nothing.
    Nothing,
}

/// The mixing rate curve a stop runs to the next one by when it has none of its own: slow away
/// from each colour, quick between them.
pub const MIX_CURVE: [(f32, f32); 4] = [(0.0, 0.0), (0.25, 0.1), (0.75, 0.9), (1.0, 1.0)];

static STANDARD_MIX: LazyLock<Curve> = LazyLock::new(|| Curve::new(&MIX_CURVE));

/// How many gradient layers' tables [`Gradient::layer_ramp`] keeps (the last ones asked for).
const KEPT_RAMPS: usize = 8;

/// The gradient layers' tables kept, newest first, each with the settings' key it was worked out
/// for.
type KeptRamps = Vec<(u64, Arc<Vec<Px>>)>;
static LAYER_RAMPS: LazyLock<Mutex<KeptRamps>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// One colour stop of a gradient: where along it (0..1), its colour (with its opacity) and, when
/// ticked, its own mixing rate curve: how far the colour has gone towards the next stop's (up) at
/// each share of the way there (across); without one [`MIX_CURVE`].
#[derive(Clone, Debug, PartialEq)]
pub struct GradientStop {
    pub at: f32,
    pub colour: Rgba,
    pub curve: Option<Curve>,
}

impl GradientStop {
    /// A stop at `at` in `colour`, on the standard mixing rate curve.
    pub fn new(at: f32, colour: Rgba) -> GradientStop {
        GradientStop { at, colour, curve: None }
    }
}

/// The mixing modes ([`crate::gradmap::MIX_MODES`]) and the brightness correction a gradient
/// starts with (Perceptual, High).
pub const GRADIENT_MIX: u8 = 1;
pub const GRADIENT_CORRECTION: u8 = 3;

/// A gradient layer's settings. Between neighbouring stops the colour moves by the first one's
/// mixing rate curve, mixed by the mixing mode; the opacity moves by the curve too, and a clear
/// stop lends no colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    /// In order of where they are.
    pub stops: Vec<GradientStop>,
    /// The line it runs along, canvas pixels.
    pub start: (f32, f32),
    pub end: (f32, f32),
    pub shape: GradientShape,
    pub edge: GradientEdge,
    /// An ellipse's radius across its line over the one along it (1 for the other shapes).
    pub thickness: f32,
    /// How colours mix between stops ([`crate::gradmap::MIX_MODES`]).
    pub mix: u8,
    /// The brightness correction Perceptual mixing takes ([`crate::gradmap::CORRECTIONS`]).
    pub correction: u8,
}

impl Gradient {
    /// A gradient from `from` to `to` down the middle of a `width` × `height` canvas, from its top
    /// to its bottom (measured: what a new gradient layer starts with, the main drawing colour to
    /// the sub one).
    pub fn new_layer(from: Rgba, to: Rgba, width: u32, height: u32) -> Gradient {
        let x = width as f32 / 2.0;
        Gradient {
            stops: vec![GradientStop::new(0.0, from.clamped()), GradientStop::new(1.0, to.clamped())],
            start: (x, 0.0),
            end: (x, height as f32),
            shape: GradientShape::Line,
            edge: GradientEdge::Extend,
            thickness: 1.0,
            mix: GRADIENT_MIX,
            correction: GRADIENT_CORRECTION,
        }
    }

    /// The colour at the centre of pixel (`x`, `y`), premultiplied.
    pub fn at(&self, x: u32, y: u32) -> Px {
        match self.place(x, y) {
            Some(t) => {
                let c = self.colour_at(t);
                [c.r * c.a, c.g * c.a, c.b * c.a, c.a]
            }
            None => [0.0; 4],
        }
    }

    /// A gradient layer's colours at its places ([`Gradient::layer_places`]), premultiplied, for
    /// [`Gradient::at_on`]: worked out once for each setting and kept (the last few layers'), so
    /// every tile of a long gradient reads the one table.
    pub fn layer_ramp(&self) -> Arc<Vec<Px>> {
        let key = self.key();
        let mut kept = LAYER_RAMPS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = kept.iter().position(|(k, _)| *k == key) {
            let found = kept.remove(i);
            let ramp = found.1.clone();
            kept.insert(0, found);
            return ramp;
        }
        let ramp = Arc::new(self.ramp_of(self.layer_places()));
        kept.insert(0, (key, ramp.clone()));
        kept.truncate(KEPT_RAMPS);
        ramp
    }

    /// A gradient layer's colour at the centre of pixel (`x`, `y`), premultiplied, read off its
    /// table ([`Gradient::layer_ramp`]) as the layer shows it.
    pub fn layer_at(&self, x: u32, y: u32) -> Px {
        self.at_on(&self.layer_ramp(), x, y)
    }

    /// The colours at `n` places (two at least) from its start to its end, premultiplied.
    pub fn ramp_of(&self, n: usize) -> Vec<Px> {
        let n = n.max(2);
        (0..n)
            .map(|i| {
                let c = self.colour_at(i as f32 / (n - 1) as f32);
                [c.r * c.a, c.g * c.a, c.b * c.a, c.a]
            })
            .collect()
    }

    /// How long it runs, pixels: from its start to its end (an ellipse: its longer radius).
    fn reach(&self) -> f32 {
        let len = (self.end.0 - self.start.0).hypot(self.end.1 - self.start.1);
        let len = if self.shape == GradientShape::Ellipse { len * self.thickness.max(1.0) } else { len };
        if len.is_finite() { len } else { 0.0 }
    }

    /// How many places the gradient tool works its colours out at (read: its length rounded, five
    /// at least).
    pub fn tool_places(&self) -> usize {
        (self.reach().round() as usize).clamp(5, 1 << 16)
    }

    /// How many places a gradient layer works its colours out at (read: its length rounded, two at
    /// least).
    pub fn layer_places(&self) -> usize {
        (self.reach().round() as usize).clamp(2, 1 << 16)
    }

    /// [`Gradient::at`] read off `ramp` (from [`Gradient::ramp`]), between its two places.
    pub fn at_on(&self, ramp: &[Px], x: u32, y: u32) -> Px {
        self.at_point(ramp, x as f32 + 0.5, y as f32 + 0.5)
    }

    /// [`Gradient::at_on`] at canvas point (`px`, `py`).
    pub fn at_point(&self, ramp: &[Px], px: f32, py: f32) -> Px {
        let Some(t) = self.place_at(px, py) else { return [0.0; 4] };
        let Some(last) = ramp.len().checked_sub(1) else { return [0.0; 4] };
        let f = t.clamp(0.0, 1.0) * last as f32;
        let i = (f.floor() as usize).min(last.saturating_sub(1));
        let (Some(a), Some(b)) = (ramp.get(i), ramp.get(i + 1).or(ramp.get(i))) else { return [0.0; 4] };
        let k = (f - i as f32).clamp(0.0, 1.0);
        let mut out = [0.0; 4];
        for ((o, x), y) in out.iter_mut().zip(a).zip(b) {
            *o = x + (y - x) * k;
        }
        out
    }

    /// How far along (0..1, past the ends as the edge says) the centre of pixel (`x`, `y`) is;
    /// None where nothing shows.
    fn place(&self, x: u32, y: u32) -> Option<f32> {
        self.place_at(x as f32 + 0.5, y as f32 + 0.5)
    }

    /// How far along canvas point (`px`, `py`) is (see [`Gradient::place`]).
    fn place_at(&self, px: f32, py: f32) -> Option<f32> {
        let (dx, dy) = (self.end.0 - self.start.0, self.end.1 - self.start.1);
        let len2 = dx * dx + dy * dy;
        let t = if len2 <= 1e-6 {
            0.0
        } else {
            match self.shape {
                GradientShape::Line => ((px - self.start.0) * dx + (py - self.start.1) * dy) / len2,
                GradientShape::Circle => (px - self.start.0).hypot(py - self.start.1) / len2.sqrt(),
                // the offset turned onto the line and across it, over each radius (at least 1)
                GradientShape::Ellipse => {
                    let len = len2.sqrt();
                    let (ox, oy) = (px - self.start.0, py - self.start.1);
                    let (u, v) = ((ox * dx + oy * dy) / len, (oy * dx - ox * dy) / len);
                    let thick = if self.thickness.is_finite() { self.thickness.max(0.0) } else { 1.0 };
                    (u / len.max(1.0)).hypot(v / (len * thick).max(1.0))
                }
            }
        };
        Some(match self.edge {
            GradientEdge::Extend => t.clamp(0.0, 1.0),
            GradientEdge::Repeat => t.rem_euclid(1.0),
            GradientEdge::Reflect => {
                let m = t.rem_euclid(2.0);
                if m > 1.0 { 2.0 - m } else { m }
            }
            GradientEdge::Nothing if !(0.0..=1.0).contains(&t) => return None,
            GradientEdge::Nothing => t,
        })
    }

    /// The colour `t` (0..1) of the way along.
    pub fn colour_at(&self, t: f32) -> Rgba {
        let (Some(first), Some(last)) = (self.stops.first(), self.stops.last()) else { return Rgba::TRANSPARENT };
        if t <= first.at {
            return first.colour;
        }
        for w in self.stops.windows(2) {
            if let [a, b] = w
                && t <= b.at
            {
                let span = (b.at - a.at).max(1e-6);
                let u = ((t - a.at) / span).clamp(0.0, 1.0);
                let k = a.curve.as_ref().unwrap_or(&STANDARD_MIX).eval(u);
                return mix_stops(a.colour, b.colour, k, self.mix, self.correction);
            }
        }
        last.colour
    }

    /// A number standing for the settings (for knowing when to work the layer out again).
    pub fn key(&self) -> u64 {
        let mut k: u64 = 0xcbf2_9ce4_8422_2325;
        let mut add = |v: u32| {
            for b in v.to_le_bytes() {
                k ^= u64::from(b);
                k = k.wrapping_mul(0x0100_0000_01b3);
            }
        };
        for s in &self.stops {
            add(s.at.to_bits());
            add(u32::from_le_bytes(s.colour.premultiplied_bytes()));
            for p in s.curve.as_ref().map_or(&[][..], |c| c.points()) {
                add(p.0.to_bits());
                add(p.1.to_bits());
            }
            add(u32::from(s.curve.is_some()));
        }
        add(u32::from(self.mix) << 8 | u32::from(self.correction));
        for v in [self.start.0, self.start.1, self.end.0, self.end.1, self.thickness] {
            add(v.to_bits());
        }
        add(self.shape as u32);
        add(self.edge as u32);
        k
    }
}

/// The dots a tone draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToneShape {
    Circle,
    /// Squares along the screen, never turned into holes: dark tones leave thin light lines.
    Square,
    /// Squares along the picture's sides (diamonds on the screen), their ink not the density:
    /// small ones stay small, then they meet as a checkerboard (measured 15 %: 5 % inked).
    Diamond,
    /// Lines across the screen's angle.
    Line,
    /// Bands along both of the screen's axes, leaving square holes.
    Cross,
    /// Ellipses √2 times as long as they are wide, along the screen; light ellipses past half.
    Ellipse,
    /// Grains scattered at random, as big as the noise's size (ours: the reference's grain isn't
    /// measured).
    Noise,
    /// Picture dots, upright along the screen, each with its own share of ink
    /// ([`crate::tone_pictures`]): a spiky ball, six spokes, a star, a rounded pentagon, notched
    /// and plain five-petal flowers (round, mid, thin), four-leaf clovers (round, thin), a fat and
    /// a thin four-pointed star, a heart, a club and a spade.
    Burst,
    Asterisk,
    Star,
    Bloom,
    BlossomRound,
    BlossomMid,
    BlossomThin,
    FlowerRound,
    FlowerMid,
    FlowerThin,
    CloverRound,
    CloverThin,
    ThrowingStar,
    Sparkle,
    Heart,
    Club,
    Spade,
}

impl ToneShape {
    /// The dot types in the list's order.
    pub const ALL: [ToneShape; 24] = [
        ToneShape::Circle,
        ToneShape::Square,
        ToneShape::Diamond,
        ToneShape::Line,
        ToneShape::Cross,
        ToneShape::Ellipse,
        ToneShape::Noise,
        ToneShape::Burst,
        ToneShape::Asterisk,
        ToneShape::Star,
        ToneShape::Bloom,
        ToneShape::BlossomRound,
        ToneShape::BlossomMid,
        ToneShape::BlossomThin,
        ToneShape::FlowerRound,
        ToneShape::FlowerMid,
        ToneShape::FlowerThin,
        ToneShape::CloverRound,
        ToneShape::CloverThin,
        ToneShape::ThrowingStar,
        ToneShape::Sparkle,
        ToneShape::Heart,
        ToneShape::Club,
        ToneShape::Spade,
    ];

    /// The name the list shows.
    pub fn name(self) -> &'static str {
        match self {
            ToneShape::Circle => "Circle",
            ToneShape::Square => "Square",
            ToneShape::Diamond => "Diamond",
            ToneShape::Line => "Line",
            ToneShape::Cross => "Cross",
            ToneShape::Ellipse => "Ellipse",
            ToneShape::Noise => "Noise",
            ToneShape::Burst => "Burst",
            ToneShape::Asterisk => "Asterisk",
            ToneShape::Star => "Star",
            ToneShape::Bloom => "Bloom",
            ToneShape::BlossomRound => "Blossom (round)",
            ToneShape::BlossomMid => "Blossom (mid)",
            ToneShape::BlossomThin => "Blossom (thin)",
            ToneShape::FlowerRound => "Flower (round)",
            ToneShape::FlowerMid => "Flower (mid)",
            ToneShape::FlowerThin => "Flower (thin)",
            ToneShape::CloverRound => "Clover (round)",
            ToneShape::CloverThin => "Clover (thin)",
            ToneShape::ThrowingStar => "Throwing star",
            ToneShape::Sparkle => "Sparkle",
            ToneShape::Heart => "Heart",
            ToneShape::Club => "Club",
            ToneShape::Spade => "Spade",
        }
    }

    /// The word a project file keeps it by.
    pub fn id(self) -> &'static str {
        match self {
            ToneShape::Circle => "circle",
            ToneShape::Square => "square",
            ToneShape::Diamond => "diamond",
            ToneShape::Line => "line",
            ToneShape::Cross => "cross",
            ToneShape::Ellipse => "ellipse",
            ToneShape::Noise => "noise",
            ToneShape::Burst => "burst",
            ToneShape::Asterisk => "asterisk",
            ToneShape::Star => "star",
            ToneShape::Bloom => "bloom",
            ToneShape::BlossomRound => "blossom-round",
            ToneShape::BlossomMid => "blossom-mid",
            ToneShape::BlossomThin => "blossom-thin",
            ToneShape::FlowerRound => "flower-round",
            ToneShape::FlowerMid => "flower-mid",
            ToneShape::FlowerThin => "flower-thin",
            ToneShape::CloverRound => "clover-round",
            ToneShape::CloverThin => "clover-thin",
            ToneShape::ThrowingStar => "throwing-star",
            ToneShape::Sparkle => "sparkle",
            ToneShape::Heart => "heart",
            ToneShape::Club => "club",
            ToneShape::Spade => "spade",
        }
    }

    /// The dot type a project file's word names (circles for any other).
    pub fn from_id(id: &str) -> ToneShape {
        ToneShape::ALL.into_iter().find(|s| s.id() == id).unwrap_or(ToneShape::Circle)
    }

    /// Which picture shape this is ([`crate::tone_pictures`]), if it is one: they follow Noise in
    /// the list.
    pub fn picture(self) -> Option<usize> {
        let at = ToneShape::ALL.iter().position(|s| *s == self)?;
        at.checked_sub(7)
    }

    /// The share of a cell inked at darkness `ink` (0..1): the darkness itself, but for the
    /// diamonds, which start small and catch up at half (measured 15 / 50 / 60 / 85 %: .050,
    /// .476, .697, .953).
    pub fn cover(self, ink: f32) -> f32 {
        let ink = ink.clamp(0.0, 1.0);
        match self {
            ToneShape::Diamond if ink <= 0.5 => 2.0 * ink * ink,
            ToneShape::Diamond => 1.0 - 2.0 * (1.0 - ink) * (1.0 - ink),
            _ => ink,
        }
    }
}

/// A noise tone's grain: its size and how strongly the grains scatter (measured: 50 and 1000
/// in a stock preset, Size 10..1000 and Factor 0..1000).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    pub size: f32,
    pub factor: f32,
}

/// The noise's size and factor ranges (measured) and what they start with (measured in a preset).
pub const NOISE_SIZE_RANGE: (f32, f32) = (10.0, 1000.0);
pub const NOISE_FACTOR_RANGE: (f32, f32) = (0.0, 1000.0);

impl Default for Noise {
    fn default() -> Noise {
        Noise { size: 50.0, factor: 1000.0 }
    }
}

impl Noise {
    /// The noise with both numbers whole and in range (finite or the start values).
    pub fn clamped(self) -> Noise {
        let d = Noise::default();
        let fit = |v: f32, (lo, hi): (f32, f32), d: f32| if v.is_finite() { v.clamp(lo, hi).round() } else { d };
        Noise { size: fit(self.size, NOISE_SIZE_RANGE, d.size), factor: fit(self.factor, NOISE_FACTOR_RANGE, d.factor) }
    }

    /// The darkness (0..1) past which the pixel at (`u`, `v`) (grain units) turns black: each
    /// grain's own, scattered about the middle by the factor (ours).
    pub fn threshold(&self, u: f32, v: f32) -> f32 {
        let (gx, gy) = (u.floor() as i64 as u64, v.floor() as i64 as u64);
        let mut h = gx.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ gy.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        h ^= h >> 29;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 32;
        let r = (h >> 40) as f32 / (1u64 << 24) as f32;
        let k = (self.factor / NOISE_FACTOR_RANGE.1).clamp(0.0, 1.0);
        (0.5 + (r - 0.5) * k).clamp(0.0, 1.0)
    }
}

/// A layer's tone (screentone) effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    /// Screen lines per inch.
    pub frequency: f32,
    /// The screen's angle, degrees.
    pub angle: f32,
    pub shape: ToneShape,
    /// The grain when the shape is noise.
    pub noise: Noise,
    /// Where the screen starts, in the layer's pixels: moving the layer's drawing moves it along,
    /// so the dots stay with the drawing.
    pub origin: (i32, i32),
    /// Reflect layer opacity: the layer's opacity scales the tone's density and screens its
    /// opacity (smaller dots, every pixel black, white or clear), the layer then put on whole;
    /// off, the tone is faded by the opacity as any layer is (measured, on at first).
    pub reflect_opacity: bool,
}

/// The densities at which each pixel of an 8 × 8 tile turns black when the screen is three pixels
/// or finer (measured on a black-to-clear gradient: circles at 45°, 60 lines per inch, 72 dpi).
const SMALL_SCREEN: [[f32; 8]; 8] = [
    [0.941, 0.424, 0.173, 0.800, 0.992, 0.396, 0.141, 0.769],
    [0.184, 0.573, 0.925, 0.486, 0.235, 0.616, 0.894, 0.443],
    [0.059, 0.690, 0.996, 0.361, 0.106, 0.741, 0.996, 0.314],
    [0.812, 0.506, 0.251, 0.631, 0.863, 0.533, 0.278, 0.663],
    [0.973, 0.376, 0.129, 0.753, 0.957, 0.412, 0.157, 0.788],
    [0.220, 0.596, 0.878, 0.455, 0.200, 0.584, 0.906, 0.475],
    [0.094, 0.722, 0.996, 0.329, 0.078, 0.706, 0.996, 0.349],
    [0.843, 0.549, 0.294, 0.675, 0.827, 0.518, 0.267, 0.643],
];

/// The squared step (whole pixels across and down) up to which a circle screen draws the 8 × 8
/// pattern: a period of 3 px (measured: 3.5 px cells at 45° step 2 px and draw it, 3.6 px cells
/// step 3 px and draw dots).
const SMALL_SCREEN_STEP: i64 = 9;

/// What a new tone starts with (measured: 60 lines per inch, a density of 40 %, circles at 45°).
pub const TONE_FREQUENCY: f32 = 60.0;
pub const TONE_DENSITY: f32 = 0.4;
pub const TONE_ANGLE: f32 = 45.0;

impl Default for Tone {
    fn default() -> Tone {
        Tone {
            frequency: TONE_FREQUENCY,
            angle: TONE_ANGLE,
            shape: ToneShape::Circle,
            noise: Noise::default(),
            origin: (0, 0),
            reflect_opacity: true,
        }
    }
}

impl Tone {
    /// The pixel at (`x`, `y`) of a layer at `dpi` turned into the tone's ink alone: black where
    /// its cell's dot covers it (the dot as big as the pixel is dark, times its opacity), else
    /// nothing.
    pub fn apply(&self, px: Px, x: u32, y: u32, dpi: u32) -> Px {
        let a = px[3];
        if a <= 0.0 {
            return [0.0; 4];
        }
        let [r, g, b] = [px[0] / a, px[1] / a, px[2] / a].map(|v| v.clamp(0.0, 1.0));
        let ink = tone_darkness(r, g, b) * a;
        if ink > 0.0 && self.covers(ink, x, y, dpi) { [0.0, 0.0, 0.0, 1.0] } else { [0.0; 4] }
    }

    /// The pixel at (`x`, `y`) of a layer at `dpi` and `opacity` (0..1) as the tone shows it: its
    /// ink black where the dot of its darkness times its opacity and the layer's covers it, the
    /// rest white where a dot of its opacity times the layer's covers it (all of it when both are
    /// full), else clear; every pixel black, white or clear (measured: at layer opacity 50 % the
    /// ink about halves and half the layer stays opaque, in white round patches about the dots;
    /// at 100 % the layer's white stays opaque white).
    pub fn apply_at(&self, px: Px, x: u32, y: u32, dpi: u32, opacity: f32) -> Px {
        let k = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 1.0 };
        let a0 = px[3];
        let a = a0 * k;
        if a <= 0.0 {
            return [0.0; 4];
        }
        let [r, g, b] = [px[0] / a0, px[1] / a0, px[2] / a0].map(|v| v.clamp(0.0, 1.0));
        let ink = tone_darkness(r, g, b) * a;
        if ink > 0.0 && self.covers(ink, x, y, dpi) {
            return [0.0, 0.0, 0.0, 1.0];
        }
        if a >= 1.0 - 1e-6 || self.covers(a, x, y, dpi) { [1.0; 4] } else { [0.0; 4] }
    }

    /// Whether the dot of density `ink` (0..1) covers pixel (`x`, `y`) of a layer at `dpi`.
    fn covers(&self, ink: f32, x: u32, y: u32, dpi: u32) -> bool {
        // the pixel from the screen's start
        let (x, y) = (i64::from(x) - i64::from(self.origin.0), i64::from(y) - i64::from(self.origin.1));
        let freq = if self.frequency.is_finite() { self.frequency.clamp(1.0, 1000.0) } else { TONE_FREQUENCY };
        let raw = dpi.max(1) as f32 / freq;
        // a screen of three pixels or finer, once its step is rounded to whole pixels: the
        // measured 8 × 8 pattern (circles at 45°, 60 lines per inch from 72 to 210 dpi: each pixel
        // black past its own density, every pixel black or clear)
        if self.shape == ToneShape::Circle && {
            let (dx, dy) = screen_step(raw, self.angle);
            dx * dx + dy * dy <= SMALL_SCREEN_STEP
        } {
            let t = SMALL_SCREEN
                .get(y.rem_euclid(8) as usize)
                .and_then(|r| r.get(x.rem_euclid(8) as usize))
                .copied()
                .unwrap_or(0.5);
            return ink > t;
        }
        let (s, c) = self.angle.to_radians().sin_cos();
        let (px_, py_) = (x as f32 + 0.5, y as f32 + 0.5);
        // noise: grains a 25th of the size across (ours), turned with the angle
        if self.shape == ToneShape::Noise {
            let grain = (self.noise.size / 25.0).max(1.0);
            let (u, v) = ((px_ * c + py_ * s) / grain, (-px_ * s + py_ * c) / grain);
            return ink > self.noise.threshold(u, v);
        }
        // where the pixel sits in its screen cell
        let (dx, dy) = screen_step(raw.max(2.0), self.angle);
        let place = screen_place(dx, dy, x, y);
        if let Some(kind) = self.shape.picture() {
            let (u, v, q) = place;
            let (fu, fv) = (u as f32 / q as f32 - 0.5, v as f32 / q as f32 - 0.5);
            return crate::tone_pictures::black(kind, ink, fu, fv);
        }
        let threshold = dot_threshold(self.shape, place);
        let cell = dx * dx + dy * dy;
        if cell <= WHOLE_PIXEL_CELLS {
            // a small cell: as many of its pixels black as its share of the density, to the
            // nearest whole pixel, darkest first
            let want = (cell as f32 * self.shape.cover(ink)).round() as usize;
            screen_rank((dx, dy, self.shape), threshold, place) < want
        } else {
            ink > threshold
        }
    }

    pub fn key(&self) -> u64 {
        let noise = if self.shape == ToneShape::Noise {
            (u64::from(self.noise.size.to_bits()) << 16) ^ (u64::from(self.noise.factor.to_bits()) << 7)
        } else {
            0
        };
        let origin = (u64::from(self.origin.0 as u32) << 20) ^ (u64::from(self.origin.1 as u32) << 40);
        (u64::from(self.frequency.to_bits()) << 32)
            ^ u64::from(self.angle.to_bits())
            ^ ((self.shape as u64) << 56)
            ^ noise
            ^ origin.rotate_left(3)
            ^ (u64::from(self.reflect_opacity) << 63)
    }
}

/// How dark a colour is to a tone, 0..1: red, green and blue weigh 28, 77 and 151 parts in 256
/// (measured), so pure blue inks least.
pub fn tone_darkness(r: f32, g: f32, b: f32) -> f32 {
    (1.0 - (28.0 * r + 77.0 * g + 151.0 * b) / 256.0).clamp(0.0, 1.0)
}

/// The screen's step from one cell to the next, rounded to whole pixels across and down from
/// `period` pixels at `angle` degrees, so the cells land on whole pixels: the period and angle
/// used move slightly from those asked (60 lines per inch at 350 dpi, 45°: 4 px across and down,
/// 5.657 px apart). Never shorter than a pixel.
pub fn screen_step(period: f32, angle: f32) -> (i64, i64) {
    let (s, c) = if angle.is_finite() { angle.to_radians().sin_cos() } else { (0.0, 1.0) };
    let p = if period.is_finite() { period.clamp(1.0, 1e6) } else { 1.0 };
    let (dx, dy) = ((p * c).round() as i64, (p * s).round() as i64);
    if dx == 0 && dy == 0 { (1, 0) } else { (dx, dy) }
}

/// Where the centre of pixel (`x`, `y`) sits in its cell of a screen stepping (`dx`, `dy`)
/// ([`screen_step`]): along the screen and across it in whole parts of `q` (the cell's middle at
/// q/2), and `q`. Worked out in whole numbers so every cell is drawn alike.
fn screen_place(dx: i64, dy: i64, x: i64, y: i64) -> (i64, i64, i64) {
    // twice the pixel centre, so the sums stay whole
    let (nx, ny) = (2 * x + 1, 2 * y + 1);
    let q = (2 * (dx * dx + dy * dy)).max(1);
    ((nx * dx + ny * dy).rem_euclid(q), (ny * dx - nx * dy).rem_euclid(q), q)
}

/// The darkness past which a pixel at `place` ([`screen_place`]) in its cell turns black.
fn dot_threshold(shape: ToneShape, (u, v, q): (i64, i64, i64)) -> f32 {
    let (fu, fv) = (u as f32 / q as f32 - 0.5, v as f32 / q as f32 - 0.5);
    match shape {
        ToneShape::Line | ToneShape::Noise => fv.abs() * 2.0,
        ToneShape::Square => (2.0 * fu.abs().max(fv.abs())).powi(2),
        ToneShape::Cross => 1.0 - (2.0 * fu.abs().max(fv.abs())).powi(2),
        // a diamond of half-width s holds 2 s² of the cell, as `cover` asks at darkness s
        ToneShape::Diamond => fu.abs() + fv.abs(),
        ToneShape::Ellipse => {
            // ellipses √2 times as long as wide, from the middle up to half, then light ones
            // shrinking to the corners; a pixel goes with the nearer of the two
            let (au, av) = (fu.abs(), fv.abs());
            let e = |u: f32, v: f32| {
                std::f32::consts::PI * (u * u / std::f32::consts::SQRT_2 + v * v * std::f32::consts::SQRT_2)
            };
            let (mid, corner) = (e(au, av), e(0.5 - au, 0.5 - av));
            if mid <= corner { mid.min(0.5) } else { (1.0 - corner).max(0.5) }
        }
        // circles (the picture dots are drawn by their own shapes and never come here)
        _ => {
            // round dots grow from the cell's middle up to half, where they meet corner to
            // corner as a checkerboard (the diamond joining the sides' middles); past half the
            // corners' round holes shrink alike (measured)
            let (au, av) = (fu.abs(), fv.abs());
            if au + av <= 0.5 { diamond_disc(fu.hypot(fv)) } else { 1.0 - diamond_disc((0.5 - au).hypot(0.5 - av)) }
        }
    }
}

/// The share of a 1 × 1 cell covered by a disc of radius `r` about its middle, cut by the
/// diamond joining the middles of its sides: π r² until the disc reaches the diamond, a half at
/// the diamond's corners.
fn diamond_disc(r: f32) -> f32 {
    let h = 0.25 * std::f32::consts::SQRT_2;
    let r = r.clamp(0.0, 0.5);
    let disc = std::f32::consts::PI * r * r;
    if r <= h {
        return disc;
    }
    // the four caps past the diamond's sides
    let cap = r * r * (h / r).acos() - h * (r * r - h * h).sqrt();
    (disc - 4.0 * cap).clamp(0.0, 0.5)
}

/// Screens whose cells hold up to this many pixels have their dots matched in whole pixels.
const WHOLE_PIXEL_CELLS: i64 = 400;

/// A screen (its step and dot shape) and its cell's pixels in the order they turn black: their
/// thresholds and places (along * q + across).
type ScreenOrder = ((i64, i64, ToneShape), Vec<(f32, i64)>);

// (const already: the lint misreads the Android target's thread locals)
#[allow(clippy::missing_const_for_thread_local)]
mod per_thread {
    thread_local! {
        /// The last screen's order, kept while the same screen is drawn.
        pub(super) static SCREEN_ORDER: std::cell::RefCell<Option<super::ScreenOrder>> =
            const { std::cell::RefCell::new(None) };
    }
}

use per_thread::SCREEN_ORDER;

/// How many of its cell's pixels turn black before the one at `place` with `threshold` (ties in
/// the order of their places).
fn screen_rank(screen: (i64, i64, ToneShape), threshold: f32, place: (i64, i64, i64)) -> usize {
    let (dx, dy, shape) = screen;
    let key = place.0 * place.2 + place.1;
    SCREEN_ORDER.with(|order| {
        let mut order = order.borrow_mut();
        if order.as_ref().is_none_or(|(s, _)| *s != screen) {
            // a cell's worth of pixels: the n x n square holds every place n times over
            let n = (dx * dx + dy * dy).clamp(1, WHOLE_PIXEL_CELLS) as u32;
            let mut seen = std::collections::HashSet::new();
            let mut list = Vec::new();
            for y in 0..n {
                for x in 0..n {
                    let at = screen_place(dx, dy, i64::from(x), i64::from(y));
                    if seen.insert(at.0 * at.2 + at.1) {
                        list.push((dot_threshold(shape, at), at.0 * at.2 + at.1));
                    }
                }
            }
            list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            *order = Some((screen, list));
        }
        let list = order.as_ref().map_or(&[][..], |(_, l)| l.as_slice());
        list.partition_point(|(t, k)| t.total_cmp(&threshold).then(k.cmp(&key)).is_lt())
    })
}

/// The border effect: a band round the layer's drawn pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub on: bool,
    /// Pixels, 1..250 (3 at first, measured).
    pub thickness: f32,
    pub colour: Rgba,
}

/// The border's thickness limits and what it starts with (measured).
pub const BORDER_MIN: f32 = 1.0;
pub const BORDER_MAX: f32 = 250.0;
pub const BORDER_THICKNESS: f32 = 3.0;

impl Default for Border {
    fn default() -> Border {
        Border { on: false, thickness: BORDER_THICKNESS, colour: Rgba::WHITE }
    }
}

impl Border {
    /// How far past the drawn pixels the band can reach, whole pixels.
    pub fn reach(&self) -> u32 {
        (self.thickness.clamp(BORDER_MIN, BORDER_MAX) + 1.5).ceil() as u32
    }

    /// How much of a pixel `distance` pixels (centre to centre) from the nearest drawn one the
    /// band covers.
    pub fn cover(&self, distance: f32) -> f32 {
        (self.thickness.clamp(BORDER_MIN, BORDER_MAX) + 1.5 - distance).clamp(0.0, 1.0)
    }

    pub fn key(&self) -> u64 {
        if !self.on {
            return 0;
        }
        (u64::from(self.thickness.to_bits()) << 32)
            ^ u64::from(u32::from_le_bytes(self.colour.premultiplied_bytes()))
            ^ 1
    }
}

/// How a layer's colours show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Expression {
    #[default]
    Colour,
    Grey,
    /// Black where the luma is under `threshold`, white elsewhere; nothing where the opacity is
    /// under `alpha` (both 0..255, 128 at first, measured). `black` and `white` show each half
    /// (both on at first); a half switched off shows clear.
    Mono {
        threshold: u8,
        alpha: u8,
        black: bool,
        white: bool,
    },
}

/// The black and white expression's thresholds at first (measured).
pub const MONO_THRESHOLD: u8 = 128;

impl Expression {
    /// The list's names, in order (measured).
    pub const NAMES: [&'static str; 3] = ["Color", "Gray", "Monochrome"];

    pub fn index(self) -> usize {
        match self {
            Expression::Colour => 0,
            Expression::Grey => 1,
            Expression::Mono { .. } => 2,
        }
    }

    pub fn from_index(i: usize) -> Expression {
        match i {
            1 => Expression::Grey,
            2 => Expression::Mono { threshold: MONO_THRESHOLD, alpha: MONO_THRESHOLD, black: true, white: true },
            _ => Expression::Colour,
        }
    }

    /// A premultiplied pixel as the expression shows it.
    pub fn apply(&self, px: Px) -> Px {
        let a = px[3];
        if a <= 0.0 || *self == Expression::Colour {
            return px;
        }
        let [r, g, b] = [px[0] / a, px[1] / a, px[2] / a].map(|v| v.clamp(0.0, 1.0));
        // the luma in whole levels, rounded down (measured: (220, 30, 30) shows as 86); a grey is
        // itself, to the nearest level: a half clear one, a hair under its level once its colour
        // is held times its opacity, would show a level darker, and come out so at every save
        let level = if r == g && g == b { (r * 255.0).round() } else { (luma(r, g, b) * 255.0 + 1e-3).floor() };
        let l = level / 255.0;
        match self {
            Expression::Colour => px,
            Expression::Grey => [l * a, l * a, l * a, a],
            Expression::Mono { threshold, alpha, black, white } => {
                if a * 255.0 < f32::from(*alpha) - 1e-3 {
                    return [0.0; 4];
                }
                let dark = l * 255.0 < f32::from(*threshold) - 1e-3;
                match (dark, *black, *white) {
                    (true, true, _) => [0.0, 0.0, 0.0, 1.0],
                    (false, _, true) => [1.0; 4],
                    _ => [0.0; 4],
                }
            }
        }
    }

    /// The colour drawn in `c` onto a layer that stores the expression's colours for good: grey
    /// keeps its brightness in whole levels (rounded), black and white draws black as dense as
    /// the colour is dark.
    pub fn stored_colour(&self, c: Rgba) -> Rgba {
        let y = luma(c.r, c.g, c.b).clamp(0.0, 1.0);
        match self {
            Expression::Colour => c,
            Expression::Grey => {
                let v = (y * 255.0 + 0.5).floor() / 255.0;
                Rgba::new(v, v, v, c.a)
            }
            Expression::Mono { .. } => Rgba::new(0.0, 0.0, 0.0, c.a * (1.0 - y)),
        }
    }

    pub fn key(&self) -> u64 {
        match self {
            Expression::Colour => 0,
            Expression::Grey => 1,
            Expression::Mono { threshold, alpha, black, white } => {
                2 | u64::from(*threshold) << 8
                    | u64::from(*alpha) << 16
                    | u64::from(*black) << 24
                    | u64::from(*white) << 25
            }
        }
    }
}

/// `a` to `b`, `k` of the way by their mixing rate curve: the opacity moves by `k`; a clear end
/// lends no colour (the other end's shows all the way), else the colours mix by mixing mode `mix`
/// and brightness correction `correction`.
fn mix_stops(a: Rgba, b: Rgba, k: f32, mix: u8, correction: u8) -> Rgba {
    let alpha = a.a + (b.a - a.a) * k;
    let rgb = |c: Rgba| [c.r, c.g, c.b];
    let [r, g, bl] = if a.a <= 0.0 && b.a <= 0.0 {
        return Rgba::TRANSPARENT;
    } else if a.a <= 0.0 {
        rgb(b)
    } else if b.a <= 0.0 || k <= 0.0 || rgb(a) == rgb(b) {
        rgb(a)
    } else if k >= 1.0 {
        rgb(b)
    } else {
        crate::gradmap::mix_by(mix, correction, rgb(a), rgb(b), k)
    };
    Rgba::new(r, g, bl, alpha)
}

/// Convert to drawing color: every drawn pixel of `target` takes colour `rgb` (`0xRRGGBB`), its
/// opacity kept; with `selection`, as far as each pixel is selected. True when a pixel changed.
pub fn to_colour(
    target: &mut crate::raster::Raster,
    rgb: u32,
    selection: Option<&crate::selection::Selection>,
) -> bool {
    use crate::raster::TILE;
    let c = [(rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF];
    let (cols, rows) = target.grid();
    let mut changed = false;
    for ty in 0..rows {
        for tx in 0..cols {
            let Some(tile) = target.tile(tx, ty) else { continue };
            let mut px = tile.px.clone();
            let mut any = false;
            for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                if p[3] == 0 {
                    continue;
                }
                let i = i as u32;
                let (x, y) = (tx * TILE + i % TILE, ty * TILE + i / TILE);
                let s = selection.map_or(1.0, |s| s.amount(x as i32, y as i32));
                if s <= 0.0 {
                    continue;
                }
                let a = u32::from(p[3]);
                for (v, want) in p.iter_mut().zip(c) {
                    // premultiplied: the colour at the pixel's opacity
                    let want = ((want * a + 127) / 255) as f32;
                    let was = f32::from(*v);
                    let now = (was + (want - was) * s).round().clamp(0.0, 255.0) as u8;
                    any |= now != *v;
                    *v = now;
                }
            }
            if any && let Some(t) = target.tile_mut(tx, ty) {
                t.px = px;
                changed = true;
            }
        }
    }
    changed
}

/// Convert brightness to opacity: every drawn pixel turns black, its opacity scaled down by how
/// light it was ([`LUMA`], the new opacity rounded: white goes clear, black keeps its opacity;
/// measured: a full (255, 50, 100) became black at 138 / 255); with `selection`, as far as each
/// pixel is selected (measured: outside it nothing changes). True when a pixel changed.
pub fn brightness_to_opacity(
    target: &mut crate::raster::Raster,
    selection: Option<&crate::selection::Selection>,
) -> bool {
    use crate::raster::TILE;
    let (cols, rows) = target.grid();
    let mut changed = false;
    for ty in 0..rows {
        for tx in 0..cols {
            let Some(tile) = target.tile(tx, ty) else { continue };
            let mut px = tile.px.clone();
            let mut any = false;
            for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                if p[3] == 0 {
                    continue;
                }
                let i = i as u32;
                let (x, y) = (tx * TILE + i % TILE, ty * TILE + i / TILE);
                let s = selection.map_or(1.0, |s| s.amount(x as i32, y as i32));
                if s <= 0.0 {
                    continue;
                }
                // premultiplied: the luma at the pixel's opacity, taken off that opacity
                let luma = luma(f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
                let alpha = (f32::from(p[3]) - luma).max(0.0);
                let want = [0.0, 0.0, 0.0, alpha];
                for (v, want) in p.iter_mut().zip(want) {
                    let was = f32::from(*v);
                    let now = (was + (want - was) * s).round().clamp(0.0, 255.0) as u8;
                    any |= now != *v;
                    *v = now;
                }
            }
            if any && let Some(t) = target.tile_mut(tx, ty) {
                t.px = px;
                changed = true;
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    #[test]
    fn brightness_to_opacity_turns_pixels_black_as_opaque_as_they_were_dark() {
        use crate::raster::Raster;
        use crate::selection::Selection;
        let mut r = Raster::new(70, 2);
        r.set_pixel(0, 0, [255, 50, 100, 255]);
        r.set_pixel(1, 0, [255, 255, 255, 255]);
        r.set_pixel(2, 0, [0, 0, 0, 200]);
        r.set_pixel(3, 0, [64, 64, 64, 128]);
        r.set_pixel(69, 1, [255, 50, 100, 255]);
        let mut cover = vec![255u8; 140];
        cover[139] = 0;
        let sel = Selection::from_cover(70, 2, cover).expect("a selection");
        assert!(super::brightness_to_opacity(&mut r, Some(&sel)));
        // the measured colour: black at 138 (over white it shows 117 grey, as measured)
        assert_eq!(r.pixel(0, 0), [0, 0, 0, 138]);
        assert_eq!(255 - (255 * 138 + 127) / 255, 117);
        // white goes clear, black keeps its opacity, a half-clear grey half its own
        assert_eq!(r.pixel(1, 0), [0, 0, 0, 0]);
        assert_eq!(r.pixel(2, 0), [0, 0, 0, 200]);
        assert_eq!(r.pixel(3, 0), [0, 0, 0, 64]);
        // outside the selection nothing changes
        assert_eq!(r.pixel(69, 1), [255, 50, 100, 255]);
        // black already: nothing more to change
        let mut b = Raster::new(4, 4);
        b.set_pixel(1, 1, [0, 0, 0, 255]);
        assert!(!super::brightness_to_opacity(&mut b, None));
        // the brightness takes the stored luma weights: (0, 0, 232) is 26.56 bright, so 228.44
        // is left (the rounder 0.114 blue gave 26.45 and 229)
        b.set_pixel(2, 2, [0, 0, 232, 255]);
        assert!(super::brightness_to_opacity(&mut b, None));
        assert_eq!(b.pixel(2, 2), [0, 0, 0, 228]);
    }

    #[test]
    fn convert_to_drawing_color_keeps_each_pixels_opacity_and_the_selection() {
        use crate::raster::Raster;
        use crate::selection::Selection;
        let mut r = Raster::new(70, 2);
        r.set_pixel(0, 0, [10, 20, 30, 255]);
        r.set_pixel(1, 0, [40, 40, 40, 128]);
        r.set_pixel(69, 1, [0, 0, 0, 51]);
        assert!(super::to_colour(&mut r, 0xFF8000, None));
        // the colour taken, premultiplied by each pixel's own opacity; clear pixels stay clear
        assert_eq!(r.pixel(0, 0), [255, 128, 0, 255]);
        assert_eq!(r.pixel(1, 0), [128, 64, 0, 128]);
        assert_eq!(r.pixel(69, 1), [51, 26, 0, 51]);
        assert_eq!(r.pixel(2, 0), [0, 0, 0, 0]);
        // again: nothing changes
        assert!(!super::to_colour(&mut r, 0xFF8000, None));
        // a selection: the left pixel only (the half-selected one halfway)
        let mut cover = vec![0u8; 140];
        cover[0] = 255;
        cover[1] = 128;
        let sel = Selection::from_cover(70, 2, cover).expect("a selection");
        assert!(super::to_colour(&mut r, 0x0000FF, Some(&sel)));
        assert_eq!(r.pixel(0, 0), [0, 0, 255, 255]);
        assert_eq!(r.pixel(1, 0), [64, 32, 64, 128]);
        assert_eq!(r.pixel(69, 1), [51, 26, 0, 51]);
    }

    use super::*;

    #[test]
    fn the_gradient_tool_works_its_colours_out_at_its_length_in_places() {
        // read: as many places as the drag is long in pixels, five at least (an ellipse: its longer
        // radius)
        let g = |end: (f32, f32), shape: GradientShape, thickness: f32| Gradient {
            stops: vec![GradientStop::new(0.0, Rgba::BLACK), GradientStop::new(1.0, Rgba::WHITE)],
            start: (0.0, 0.0),
            end,
            shape,
            edge: GradientEdge::Extend,
            thickness,
            mix: 0,
            correction: GRADIENT_CORRECTION,
        };
        assert_eq!(g((300.0, 400.0), GradientShape::Line, 1.0).tool_places(), 500);
        assert_eq!(g((3.0, 4.0), GradientShape::Circle, 1.0).tool_places(), 5);
        assert_eq!(g((2.0, 0.0), GradientShape::Line, 1.0).tool_places(), 5);
        assert_eq!(g((100.4, 0.0), GradientShape::Ellipse, 2.0).tool_places(), 201);
        let short = g((10.0, 0.0), GradientShape::Line, 1.0);
        let ramp = short.ramp_of(short.tool_places());
        assert_eq!(ramp.len(), 10);
        assert!((ramp[9][0] - 1.0).abs() < 1e-6 && ramp[0][0].abs() < 1e-6);
    }

    #[test]
    fn a_gradient_layer_works_its_colours_out_at_its_length_in_places() {
        // read: a gradient layer's table has as many places as it is long, two at least (the
        // tool's five at least)
        let g = |end: (f32, f32)| Gradient {
            stops: vec![GradientStop::new(0.0, Rgba::BLACK), GradientStop::new(1.0, Rgba::WHITE)],
            start: (0.0, 0.0),
            end,
            shape: GradientShape::Line,
            edge: GradientEdge::Extend,
            thickness: 1.0,
            mix: 0,
            correction: GRADIENT_CORRECTION,
        };
        assert_eq!(g((0.0, 0.0)).layer_places(), 2);
        assert_eq!(g((1.4, 0.0)).layer_places(), 2);
        assert_eq!(g((2.6, 0.0)).layer_places(), 3);
        assert_eq!(g((300.0, 400.0)).layer_places(), 500);
        // a layer 2 px long has two places: its colours go straight from one end to the other,
        // not by the stops' S-shaped curve (a quarter of the way: 0.25, the curve's about 0.18)
        let short = g((2.0, 0.0));
        assert_eq!(short.layer_ramp().len(), 2);
        let p = short.layer_at(0, 0);
        assert!((p[0] - 0.25).abs() < 1e-4, "{p:?}");
        assert!((short.at(0, 0)[0] - 0.25).abs() > 0.05);
        // the table is worked out once and kept for each setting; a changed gradient gets its own
        let long = g((1000.0, 0.0));
        let (a, b) = (long.layer_ramp(), long.layer_ramp());
        assert!(Arc::ptr_eq(&a, &b) && a.len() == 1000);
        let other = Gradient { end: (999.0, 0.0), ..long.clone() };
        assert_eq!(other.layer_ramp().len(), 999);
        // a long layer's table reads as the gradient does
        for x in [0u32, 250, 499, 998] {
            let (w, r) = (long.at(x, 0), long.layer_at(x, 0));
            assert!((0..4).all(|k| (w[k] - r[k]).abs() < 2e-3), "{x}: {w:?} {r:?}");
        }
    }

    #[test]
    fn gradients_mix_by_their_stops_curves_and_mixing_mode() {
        let g = |stops: Vec<GradientStop>, mix: u8| Gradient {
            stops,
            start: (0.0, 0.0),
            end: (1.0, 0.0),
            shape: GradientShape::Line,
            edge: GradientEdge::Extend,
            thickness: 1.0,
            mix,
            correction: GRADIENT_CORRECTION,
        };
        let level = |c: Rgba| (c.r * 255.0).round() as i32;
        let black_white = || vec![GradientStop::new(0.0, Rgba::BLACK), GradientStop::new(1.0, Rgba::WHITE)];
        // Standard: the standard curve's S (64 -> 45, 128 -> 128, 192 -> 211 on the map, measured)
        let standard = g(black_white(), 0);
        for (v, want) in [(64, 45), (128, 128), (192, 211)] {
            let got = level(standard.colour_at(v as f32 / 255.0));
            assert!((got - want).abs() <= 1, "standard {v}: {got}, want {want}");
        }
        // Perceptual, High (what a gradient starts with): as the measured map (128 -> 57)
        let perceptual = g(black_white(), GRADIENT_MIX);
        for (v, want) in [(96, 22), (128, 57), (192, 163)] {
            let got = level(perceptual.colour_at(v as f32 / 255.0));
            assert!((got - want).abs() <= 1, "perceptual {v}: {got}, want {want}");
        }
        // a stop's own curve: flat at 0 holds its colour to the next stop
        let mut held = black_white();
        held[0].curve = Some(Curve::new(&[(0.0, 0.0), (1.0, 0.0)]));
        assert_eq!(level(g(held, 0).colour_at(0.9)), 0);
        // a straight curve mixes straight
        let mut straight = black_white();
        straight[0].curve = Some(Curve::linear());
        assert_eq!(level(g(straight, 0).colour_at(0.25)), 64);
        // a clear stop lends no colour, its opacity still moves (black to clear white, measured
        // half way: black at half opacity)
        let to_clear = vec![GradientStop::new(0.0, Rgba::BLACK), GradientStop::new(1.0, Rgba::WHITE.with_alpha(0.0))];
        let c = g(to_clear, GRADIENT_MIX).colour_at(0.5);
        assert!(c.r < 1e-4 && (c.a - 0.5).abs() < 1e-4, "{c:?}");
        // else the colours mix as they are, whatever their opacity
        let half_red = vec![
            GradientStop::new(0.0, Rgba::new(1.0, 0.0, 0.0, 0.5)),
            GradientStop::new(1.0, Rgba::new(0.0, 0.0, 1.0, 1.0)),
        ];
        let c = g(half_red, 0).colour_at(0.5);
        assert!((c.r - 0.5).abs() < 1e-3 && (c.b - 0.5).abs() < 1e-3 && (c.a - 0.75).abs() < 1e-3, "{c:?}");
        // the ramp reads as the gradient does, and the curve and mode change its key
        let ramp = standard.ramp_of(256);
        for x in [0u32, 7, 9] {
            let s = Gradient { end: (10.0, 0.0), ..standard.clone() };
            let (a, b) = (s.at(x, 0), s.at_on(&ramp, x, 0));
            assert!((0..4).all(|k| (a[k] - b[k]).abs() < 2e-3), "{x}: {a:?} {b:?}");
        }
        assert_ne!(standard.key(), perceptual.key());
    }

    fn bytes(p: Px) -> [u8; 4] {
        p.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    #[test]
    fn layer_colour_shows_pixels_by_their_brightness_as_measured() {
        let lc = LayerColour { on: true, ..LayerColour::default() };
        // grey 160, the green and the blue of the measurement, opaque
        for (c, want) in [
            ([160u8, 160, 160], [183u8, 212, 248]),
            ([90, 200, 80], [178, 209, 247]),
            ([40, 100, 210], [133, 182, 243]),
        ] {
            let px = [c[0], c[1], c[2]].map(|v| f32::from(v) / 255.0);
            let got = bytes(lc.apply([px[0], px[1], px[2], 1.0]));
            for i in 0..3 {
                assert!((i16::from(got[i]) - i16::from(want[i])).abs() <= 1, "{c:?}: {got:?} vs {want:?}");
            }
        }
        // its opacity kept (grey 160 at half: (219, 234, 252) over white, measured)
        let half = lc.apply([160.0 / 255.0 * 0.5, 160.0 / 255.0 * 0.5, 160.0 / 255.0 * 0.5, 0.5]);
        let over_white = [0, 1, 2].map(|i| ((half[i] + (1.0 - half[3])) * 255.0).round() as i16);
        for (got, want) in over_white.into_iter().zip([219, 234, 252]) {
            assert!((got - want).abs() <= 1, "{over_white:?}");
        }
        // off: unchanged
        assert_eq!(LayerColour::default().apply([0.2, 0.3, 0.4, 1.0]), [0.2, 0.3, 0.4, 1.0]);
    }

    #[test]
    fn a_new_gradient_runs_down_the_canvas_from_the_main_colour_to_the_sub() {
        let blue = Rgba::from_rgb_hex(0x2864D2);
        let g = Gradient::new_layer(blue, Rgba::WHITE, 1600, 1200);
        assert_eq!(g.start, (800.0, 0.0));
        assert_eq!(g.end, (800.0, 1200.0));
        assert_eq!(bytes(g.at(1500, 0)), [40, 100, 210, 255]);
        assert_eq!(bytes(g.at(10, 1199)), [255, 255, 255, 255]);
        // half way mixed perceptually, darker than straight (148), as the measured map
        let mid = bytes(g.at(0, 600));
        assert!(mid[0] < 130 && mid[2] > 200 && mid[3] == 255, "{mid:?}");
        // edges: repeat, reflect and nothing past the end; a circle round its start
        let mut e = Gradient { start: (0.0, 0.0), end: (100.0, 0.0), ..g.clone() };
        e.edge = GradientEdge::Repeat;
        assert_eq!(bytes(e.at(110, 0))[0], bytes(e.at(10, 0))[0]);
        e.edge = GradientEdge::Reflect;
        assert_eq!(bytes(e.at(189, 0))[0], bytes(e.at(10, 0))[0]);
        e.edge = GradientEdge::Nothing;
        assert_eq!(e.at(150, 0), [0.0; 4]);
        e.shape = GradientShape::Circle;
        assert_eq!(bytes(e.at(0, 49)), bytes(e.at(49, 0)));
        assert_ne!(g.key(), e.key());
    }

    #[test]
    fn an_ellipse_gradient_reaches_its_end_on_two_radii_turned_by_its_line() {
        // black to white, round (50, 50): 40 px along a line at 30°, half that across it
        let stops = vec![GradientStop::new(0.0, Rgba::BLACK), GradientStop::new(1.0, Rgba::WHITE)];
        let (c, s) = (30f32.to_radians().cos(), 30f32.to_radians().sin());
        let g = Gradient {
            stops,
            start: (50.0, 50.0),
            end: (50.0 + 40.0 * c, 50.0 + 40.0 * s),
            shape: GradientShape::Ellipse,
            edge: GradientEdge::Nothing,
            thickness: 0.5,
            mix: 0,
            correction: GRADIENT_CORRECTION,
        };
        // the pixel whose centre is at offset (u, v) along and across the line
        let at = |u: f32, v: f32| {
            let (x, y) = (50.0 + u * c - v * s - 0.5, 50.0 + u * s + v * c - 0.5);
            g.at(x.round() as u32, y.round() as u32)
        };
        let grey = |p: Px| p[0] / p[3].max(1e-6);
        // half way out on either radius is the same grey; the same distance across is past the end
        assert!((grey(at(20.0, 0.0)) - 0.5).abs() < 0.05, "{:?}", at(20.0, 0.0));
        assert!((grey(at(0.0, 10.0)) - 0.5).abs() < 0.05, "{:?}", at(0.0, 10.0));
        assert!((grey(at(-20.0, 0.0)) - grey(at(0.0, -10.0))).abs() < 0.05);
        assert_eq!(at(0.0, 30.0), [0.0; 4]);
        assert!(at(30.0, 0.0)[3] > 0.99);
        // the radius across is at least a pixel
        let flat = Gradient { thickness: 0.0, start: (50.0, 50.0), end: (90.0, 50.0), ..g.clone() };
        assert!(flat.at(70, 50)[3] > 0.99 && flat.at(70, 52)[3] == 0.0);
        assert_ne!(Gradient { thickness: 0.25, ..g.clone() }.key(), g.key());
    }

    #[test]
    fn a_noise_tone_scatters_grains_by_its_size_and_factor() {
        let half = [0.5, 0.5, 0.5, 1.0];
        let noise = |size: f32, factor: f32| Tone {
            shape: ToneShape::Noise,
            angle: 0.0,
            noise: Noise { size, factor },
            ..Tone::default()
        };
        let black = |t: &Tone, px: Px| {
            (0..64).flat_map(|y| (0..64).map(move |x| (x, y))).filter(|(x, y)| t.apply(px, *x, *y, 72)[3] > 0.0).count()
        };
        // factor at its most: a half-dark grey about half black, scattered
        let full = black(&noise(50.0, 1000.0), half);
        assert!((1600..2500).contains(&full), "{full}");
        // factor 0: every grain at the middle, so 60 % dark is all black and 40 % none
        let flat = noise(50.0, 0.0);
        assert_eq!((black(&flat, [0.4, 0.4, 0.4, 1.0]), black(&flat, [0.6, 0.6, 0.6, 1.0])), (4096, 0));
        // size 100: grains 4 px across, every pixel of one alike
        let big = noise(100.0, 1000.0);
        for (gx, gy) in [(0, 0), (4, 8), (12, 4)] {
            let first = big.apply(half, gx, gy, 72)[3];
            assert!((0..4).all(|k| big.apply(half, gx + k, gy + 3 - k, 72)[3] == first));
        }
        // numbers out of range come back in it, and the key tells noises apart
        assert_eq!(Noise { size: 5000.0, factor: f32::NAN }.clamped(), Noise { size: 1000.0, factor: 1000.0 });
        assert_eq!(Noise { size: 1.0, factor: -3.0 }.clamped(), Noise { size: 10.0, factor: 0.0 });
        assert_ne!(noise(50.0, 1000.0).key(), noise(60.0, 1000.0).key());
        assert_ne!(noise(50.0, 1000.0).key(), Tone::default().key());
    }

    #[test]
    fn a_tone_turns_darkness_into_black_dots() {
        let t = Tone::default();
        // a 40 % grey (the new tone layer's fill) at 600 dpi: cells of 10 px, about 40 % inked
        let grey = 1.0 - TONE_DENSITY;
        let mut inked = 0;
        for y in 0..200 {
            for x in 0..200 {
                let p = t.apply([grey, grey, grey, 1.0], x, y, 600);
                assert!(p == [0.0; 4] || p == [0.0, 0.0, 0.0, 1.0]);
                inked += usize::from(p[3] > 0.0);
            }
        }
        let share = inked as f32 / 40_000.0;
        assert!((share - 0.4).abs() < 0.03, "{share}");
        // white and clear pixels draw nothing; black draws everywhere
        assert_eq!(t.apply([1.0; 4], 3, 3, 600), [0.0; 4]);
        assert_eq!(t.apply([0.0; 4], 3, 3, 600), [0.0; 4]);
        assert_eq!(t.apply([0.0, 0.0, 0.0, 1.0], 3, 3, 600), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn round_dots_meet_as_a_checkerboard_at_half_then_turn_into_round_holes() {
        // 10 lines per inch at 600 dpi, 45°: 42 px steps, cells big enough to draw by threshold
        let t10 = Tone { frequency: 10.0, ..Tone::default() };
        let at10 = |d: f32, x: u32, y: u32| t10.apply([1.0 - d, 1.0 - d, 1.0 - d, 1.0], x, y, 600)[3] > 0.0;
        // the ink share is the density at 15, 50, 60 and 85 % (measured .146, .500, .609, .859)
        for d in [0.15, 0.5, 0.6, 0.85] {
            let n = (0..168 * 168).filter(|i| at10(d, i % 168, i / 168)).count();
            let share = n as f32 / (168.0 * 168.0);
            assert!((share - d).abs() < 0.01, "{d}: {share}");
        }
        // at half a checkerboard of 42 px squares along the picture: each pixel the opposite of
        // the one a square on (only the edges' pixels may differ)
        let same = (0..168 * 168).filter(|i| at10(0.5, i % 168, i / 168) == at10(0.5, i % 168 + 42, i / 168)).count();
        assert!(same < 168 * 168 / 25, "{same}");
        // past half the holes are round: as far from a corner in any direction, the same threshold
        for r in [0.1_f32, 0.2, 0.3] {
            let ts: Vec<f32> = [0.0_f32, 20.0, 45.0, 70.0]
                .iter()
                .map(|a| {
                    let (s, c) = a.to_radians().sin_cos();
                    let (fu, fv) = (0.5 - r * c, 0.5 - r * s);
                    let q = 1 << 20;
                    dot_threshold(
                        ToneShape::Circle,
                        (((fu + 0.5) * q as f32) as i64, ((fv + 0.5) * q as f32) as i64, q),
                    )
                })
                .collect();
            assert!(ts.iter().all(|v| (v - ts[0]).abs() < 1e-3 && *v > 0.5), "{r}: {ts:?}");
        }
        // a disc inside the diamond covers π r²; reaching the diamond's corners, half the cell
        assert!((diamond_disc(0.5) - 0.5).abs() < 1e-5);
        assert!((diamond_disc(0.2) - std::f32::consts::PI * 0.04).abs() < 1e-6);
    }

    #[test]
    fn each_dot_type_inks_its_share_in_its_shape() {
        // 10 lines per inch at 600 dpi, 45°: cells big enough to draw by threshold
        let share = |shape: ToneShape, d: f32| {
            let t = Tone { frequency: 10.0, shape, ..Tone::default() };
            let g = 1.0 - d;
            (0..168 * 168).filter(|i| t.apply([g, g, g, 1.0], i % 168, i / 168, 600)[3] > 0.0).count() as f32
                / (168.0 * 168.0)
        };
        // measured at 15 / 50 / 60 / 85 %
        let measured: [(ToneShape, [f32; 4], f32); 4] = [
            (ToneShape::Square, [0.153, 0.493, 0.601, 0.841], 0.015),
            (ToneShape::Diamond, [0.050, 0.476, 0.697, 0.953], 0.03),
            (ToneShape::Cross, [0.159, 0.507, 0.600, 0.850], 0.015),
            (ToneShape::Ellipse, [0.148, 0.496, 0.654, 0.858], 0.06),
        ];
        for (shape, want, near) in measured {
            for (d, w) in [0.15, 0.5, 0.6, 0.85].into_iter().zip(want) {
                let got = share(shape, d);
                assert!((got - w).abs() < near, "{shape:?} {d}: {got} (measured {w})");
            }
        }
        // squares never turn into holes: at 85 % the cell's middle inked, its sides' middles light
        let mid = |shape: ToneShape, fu: f32, fv: f32| {
            let q = 1 << 20;
            dot_threshold(shape, (((fu + 0.5) * q as f32) as i64, ((fv + 0.5) * q as f32) as i64, q))
        };
        assert!(mid(ToneShape::Square, 0.0, 0.0) < 0.85 && mid(ToneShape::Square, 0.49, 0.0) > 0.85);
        // the cross is the square turned inside out
        assert!(mid(ToneShape::Cross, 0.0, 0.0) > 0.99 && mid(ToneShape::Cross, 0.49, 0.1) < 0.1);
        // small cells keep the diamonds' own share
        assert!((ToneShape::Diamond.cover(0.15) - 0.045).abs() < 1e-6);
        // the list, and the words files keep them by
        assert_eq!(
            ToneShape::ALL[..7].iter().map(|s| s.name()).collect::<Vec<_>>(),
            ["Circle", "Square", "Diamond", "Line", "Cross", "Ellipse", "Noise"]
        );
        assert_eq!((ToneShape::ALL.len(), ToneShape::ALL[23].name(), ToneShape::Noise.picture()), (24, "Spade", None));
        assert_eq!((ToneShape::Burst.picture(), ToneShape::Spade.picture()), (Some(0), Some(16)));
        for s in ToneShape::ALL {
            assert_eq!(ToneShape::from_id(s.id()), s);
        }
        assert_eq!(ToneShape::from_id("?"), ToneShape::Circle);
    }

    #[test]
    fn picture_dots_ink_their_measured_shares() {
        // 10 lines per inch at 600 dpi, 45°: a 168 px square holds eight whole cells
        let share = |shape: ToneShape, d: f32| {
            let t = Tone { frequency: 10.0, shape, ..Tone::default() };
            let g = 1.0 - d;
            (0..168 * 168).filter(|i| t.apply([g, g, g, 1.0], i % 168, i / 168, 600)[3] > 0.0).count() as f32
                / (168.0 * 168.0)
        };
        // measured at 15 / 50 / 60 / 85 %
        let measured: [(ToneShape, [f32; 4]); 17] = [
            (ToneShape::Burst, [0.064, 0.515, 0.587, 0.877]),
            (ToneShape::Asterisk, [0.068, 0.589, 0.656, 0.870]),
            (ToneShape::Star, [0.035, 0.673, 0.761, 0.933]),
            (ToneShape::Bloom, [0.081, 0.500, 0.532, 0.845]),
            (ToneShape::BlossomRound, [0.081, 0.502, 0.533, 0.847]),
            (ToneShape::BlossomMid, [0.070, 0.528, 0.590, 0.866]),
            (ToneShape::BlossomThin, [0.078, 0.536, 0.595, 0.850]),
            (ToneShape::FlowerRound, [0.081, 0.500, 0.535, 0.844]),
            (ToneShape::FlowerMid, [0.069, 0.531, 0.595, 0.868]),
            (ToneShape::FlowerThin, [0.062, 0.598, 0.662, 0.880]),
            (ToneShape::CloverRound, [0.072, 0.573, 0.617, 0.861]),
            (ToneShape::CloverThin, [0.089, 0.516, 0.552, 0.829]),
            (ToneShape::ThrowingStar, [0.062, 0.568, 0.632, 0.882]),
            (ToneShape::Sparkle, [0.044, 0.657, 0.732, 0.916]),
            (ToneShape::Heart, [0.058, 0.559, 0.635, 0.889]),
            (ToneShape::Club, [0.071, 0.524, 0.558, 0.866]),
            (ToneShape::Spade, [0.068, 0.506, 0.586, 0.874]),
        ];
        for (shape, want) in measured {
            for (d, w) in [0.15, 0.5, 0.6, 0.85].into_iter().zip(want) {
                let got = share(shape, d);
                assert!((got - w).abs() < 0.015, "{shape:?} {d}: {got} (measured {w})");
            }
            // darker greys never ink less within each side of half
            let s: Vec<f32> = [0.05, 0.15, 0.3, 0.45].map(|d| share(shape, d)).to_vec();
            assert!(s.windows(2).all(|w| w[0] < w[1]), "{shape:?} {s:?}");
        }
        // light shapes: one a cell at 60 % (at the corners, the middles all black), two at 85 %
        let t = |shape| Tone { frequency: 10.0, shape, ..Tone::default() };
        let px = |d: f32, x: u32, y: u32| t(ToneShape::Heart).apply([1.0 - d, 1.0 - d, 1.0 - d, 1.0], x, y, 600)[3];
        // the cell middles sit at whole multiples of 42 px across and down with an odd sum
        assert_eq!((px(0.15, 42, 0), px(0.15, 0, 0)), (1.0, 0.0));
        assert_eq!((px(0.6, 42, 0), px(0.6, 0, 0)), (1.0, 0.0));
        assert_eq!((px(0.85, 42, 0), px(0.85, 0, 0)), (0.0, 0.0));
        // the heart turns with the 45° screen: its point, the ink reaching farthest down and to
        // the left of the middle at (42, 84), lies on that diagonal, not straight down
        let dark: Vec<(f32, f32)> = (0..42 * 42)
            .map(|i| (i % 42 + 21, i / 42 + 63))
            .filter(|&(x, y)| px(0.15, x, y) > 0.0)
            .map(|(x, y)| (x as f32 + 0.5 - 42.0, y as f32 + 0.5 - 84.0))
            .collect();
        let far = dark.iter().max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0))).copied().unwrap_or_default();
        assert!(far.0 < -3.0 && far.1 > 3.0, "{far:?}");
    }

    #[test]
    fn the_screen_starts_where_the_layer_moved_it() {
        // a tone moved 7 px right and 3 down draws each pixel as the unmoved one 7 left, 3 up
        let t = Tone { frequency: 10.0, ..Tone::default() };
        let moved = Tone { origin: (7, -3), ..t };
        let g = [0.6, 0.6, 0.6, 1.0];
        for (x, y) in [(10, 10), (40, 33), (0, 0), (5, 90)] {
            assert_eq!(moved.apply(g, x + 7, y + 100 - 3, 600), t.apply(g, x, y + 100, 600), "{x}, {y}");
        }
        // the small screen's tile moves too
        let small = Tone { origin: (3, 5), ..Tone::default() };
        for (x, y) in [(0, 0), (4, 9), (11, 2)] {
            assert_eq!(small.apply(g, x + 3, y + 5, 72), Tone::default().apply(g, x, y, 72));
        }
        assert_ne!(moved.key(), t.key());
    }

    #[test]
    fn a_tone_weighs_blue_most_and_red_least() {
        // measured on pure red, green and blue: 0.892, 0.699 and 0.403 inked
        assert!((tone_darkness(1.0, 0.0, 0.0) - 0.891).abs() < 0.002);
        assert!((tone_darkness(0.0, 1.0, 0.0) - 0.699).abs() < 0.002);
        assert!((tone_darkness(0.0, 0.0, 1.0) - 0.410).abs() < 0.002);
        assert_eq!((tone_darkness(1.0, 1.0, 1.0), tone_darkness(0.0, 0.0, 0.0)), (0.0, 1.0));
        let t = Tone { frequency: 10.0, ..Tone::default() };
        let share =
            |p: Px| (0..120 * 120).filter(|i| t.apply(p, i % 120, i / 120, 600)[3] > 0.0).count() as f32 / 14400.0;
        assert!((share([1.0, 0.0, 0.0, 1.0]) - 0.891).abs() < 0.02);
        assert!((share([0.0, 0.0, 1.0, 1.0]) - 0.410).abs() < 0.02);
    }

    #[test]
    fn the_layer_opacity_shrinks_the_dots_and_screens_the_white() {
        // measured at 10 lines per inch, 600 dpi, circles: the black share in grey squares of
        // densities 15 / 50 / 60 / 85 % and the opaque (black and white) share, at layer opacity
        // 100, 50 and 25 %; every pixel black, white or clear
        let t = Tone { frequency: 10.0, ..Tone::default() };
        let shares = |d: f32, k: f32| {
            let (mut black, mut opaque) = (0usize, 0usize);
            for i in 0..120 * 120u32 {
                let p = t.apply_at([1.0 - d, 1.0 - d, 1.0 - d, 1.0], i % 120, i / 120, 600, k);
                assert!(p == [0.0, 0.0, 0.0, 1.0] || p == [1.0; 4] || p == [0.0; 4], "{p:?}");
                black += usize::from(p == [0.0, 0.0, 0.0, 1.0]);
                opaque += usize::from(p[3] > 0.0);
            }
            (black as f32 / 14400.0, opaque as f32 / 14400.0)
        };
        let measured = [
            (1.0, [0.141, 0.500, 0.612, 0.860], [1.0; 4]),
            (0.5, [0.071, 0.241, 0.293, 0.405], [0.499, 0.502, 0.498, 0.501]),
            (0.25, [0.036, 0.116, 0.142, 0.202], [0.235, 0.245, 0.235, 0.246]),
        ];
        for (k, inks, opaques) in measured {
            for ((d, ink), op) in [0.15, 0.5, 0.6, 0.85].into_iter().zip(inks).zip(opaques) {
                let (b, o) = shares(d, k);
                assert!((b - ink).abs() < 0.03, "density {d} at {k}: black {b}, measured {ink}");
                assert!((o - op).abs() < 0.03, "density {d} at {k}: opaque {o}, measured {op}");
            }
        }
        // the ink alone is the same dots as at full opacity, and a clear pixel stays clear
        let grey = [0.5, 0.5, 0.5, 1.0];
        assert!((0..400).all(|i| (t.apply_at(grey, i % 20, i / 20, 600, 1.0) == [0.0, 0.0, 0.0, 1.0])
            == (t.apply(grey, i % 20, i / 20, 600)[3] > 0.0)));
        assert_eq!(t.apply_at([0.0; 4], 3, 3, 600, 1.0), [0.0; 4]);
        assert_eq!(t.apply_at(grey, 3, 3, 600, 0.0), [0.0; 4]);
    }

    #[test]
    fn the_screen_lands_on_whole_pixels() {
        // 60 lines per inch at 350 dpi, 45°: 5.833 px asked, cells 4 px across and 4 down
        assert_eq!(screen_step(350.0 / 60.0, 45.0), (4, 4));
        assert_eq!(screen_step(10.0, 0.0), (10, 0));
        assert_eq!(screen_step(0.1, 45.0), (1, 1));
        assert_eq!(screen_step(0.1, 10.0), (1, 0));
        let t = Tone::default();
        let grey = 1.0 - TONE_DENSITY;
        let at = |x: u32, y: u32| t.apply([grey, grey, grey, 1.0], x, y, 350)[3] > 0.0;
        let mut inked = 0;
        for y in 4..100 {
            for x in 0..100 {
                // every cell alike: the same pixel one step on along and across the screen
                assert_eq!(at(x, y), at(x + 4, y + 4), "{x}, {y}");
                assert_eq!(at(x, y), at(x + 4, y - 4), "{x}, {y}");
                inked += usize::from(at(x, y));
            }
        }
        let share = inked as f32 / 9600.0;
        assert!((share - 0.4).abs() < 0.05, "{share}");
    }

    #[test]
    fn small_cells_ink_whole_pixels_for_their_density() {
        // 60 lines per inch at 350 dpi, 45°: 32 pixels a cell, so a 32 x 32 square holds 32 cells
        for shape in [ToneShape::Circle, ToneShape::Line] {
            let t = Tone { shape, ..Tone::default() };
            for k in 0..=32 {
                let ink = ((k as f32 + 0.3) / 32.0).min(1.0);
                let grey = 1.0 - ink;
                let inked =
                    (0..32 * 32).filter(|i| t.apply([grey, grey, grey, 1.0], i % 32, i / 32, 350)[3] > 0.0).count();
                let want = (32.0 * ink).round() as usize * 32;
                assert_eq!(inked, want, "{shape:?} {k}");
            }
        }
    }

    #[test]
    fn a_screen_of_three_pixels_or_finer_uses_the_measured_pattern() {
        // 60 lines per inch at 72 dpi (the firework's tone): each pixel of the 8 × 8 tile black
        // past its own density, as measured on a gradient (the measured pixels below)
        let t = Tone::default();
        let at = |a: f32, x: u32, y: u32| t.apply([0.0, 0.0, 0.0, a], x, y, 72)[3] > 0.0;
        // a 40 % black: the pixels with the lowest densities black, the rest clear
        assert!(!at(0.4, 0, 0) && !at(0.4, 2, 2) && at(0.4, 0, 2));
        let share = |a: f32| (0..64).filter(|k| at(a, k % 8, k / 8)).count() as f32 / 64.0;
        assert!((share(0.5) - 0.5).abs() < 0.08, "{}", share(0.5));
        assert_eq!(share(1.0), 1.0);
        assert_eq!(share(0.02), 0.0);
        // the pattern holds while the step rounds to 2 px at 45° (cells up to 3.5 px: 144 to
        // 210 dpi, measured), and real dots take over at 3 px steps (216 and 240 dpi, measured)
        let grey = |d: f32| [1.0 - d, 1.0 - d, 1.0 - d, 1.0];
        let like_tile = |dpi: u32, d: f32| {
            (0..256u32).all(|k| {
                let (x, y) = (k % 16, k / 16);
                (t.apply(grey(d), x, y, dpi)[3] > 0.0) == (t.apply(grey(d), x, y, 72)[3] > 0.0)
            })
        };
        for dpi in [144, 160, 180, 200, 210] {
            assert!([0.3, 0.5, 0.7].iter().all(|&d| like_tile(dpi, d)), "{dpi}");
        }
        for dpi in [216, 240] {
            assert!(![0.3, 0.5, 0.7].iter().all(|&d| like_tile(dpi, d)), "{dpi}");
        }
    }

    #[test]
    fn the_border_covers_by_distance_and_expressions_recolour_as_measured() {
        let b = Border { on: true, ..Border::default() };
        // thickness 3: 3 px whole, the fourth half; a corner pixel at 4.24 a quarter
        assert_eq!([1.0, 3.0, 4.0, 5.0].map(|d| b.cover(d)), [1.0, 1.0, 0.5, 0.0]);
        assert!((b.cover(18f32.sqrt()) - 0.257).abs() < 0.01);
        assert_eq!(b.reach(), 5);
        let ten = Border { thickness: 10.0, ..b };
        assert_eq!([10.0, 11.0, 12.0].map(|d| ten.cover(d)), [1.0, 0.5, 0.0]);
        assert_eq!(Border { thickness: 900.0, ..b }.reach(), 252);
        assert_ne!(b.key(), Border::default().key());
        // grey: the luma, rounded down (red (220, 30, 30) → 86)
        let red = [220.0 / 255.0, 30.0 / 255.0, 30.0 / 255.0, 1.0];
        assert_eq!(bytes(Expression::Grey.apply(red)), [86, 86, 86, 255]);
        // a grey stays as it is, whatever its opacity
        for a in 1..=255u8 {
            for v in 0..=a {
                let px = [v, v, v, a].map(|c| f32::from(c) / 255.0);
                let shown = bytes(Expression::Grey.apply(px));
                assert!(shown[0].abs_diff(v) == 0 && shown[3] == a, "{v} at {a} shows as {shown:?}");
            }
        }
        let mono = Expression::from_index(2);
        assert_eq!(bytes(mono.apply(red)), [0, 0, 0, 255]);
        assert_eq!(bytes(mono.apply([0.9, 0.9, 0.9, 1.0])), [255; 4]);
        // under the opacity threshold: nothing; over it: whole
        assert_eq!(mono.apply([0.0, 0.0, 0.0, 0.4]), [0.0; 4]);
        assert_eq!(bytes(mono.apply([0.0, 0.0, 0.0, 0.6])), [0, 0, 0, 255]);
        assert_eq!(Expression::Colour.apply(red), red);
        assert_eq!(Expression::from_index(mono.index()), mono);
    }

    #[test]
    fn monochrome_shows_only_the_halves_switched_on() {
        let red = [220.0 / 255.0, 30.0 / 255.0, 30.0 / 255.0, 1.0];
        let light = [0.9, 0.9, 0.9, 1.0];
        let mono = Expression::from_index(2);
        assert_eq!(mono, Expression::Mono { threshold: 128, alpha: 128, black: true, white: true });
        let (threshold, alpha) = (MONO_THRESHOLD, MONO_THRESHOLD);
        let no_white = Expression::Mono { threshold, alpha, black: true, white: false };
        let no_black = Expression::Mono { threshold, alpha, black: false, white: true };
        // White off: the dark red still shows black, the light grey shows clear
        assert_eq!(bytes(no_white.apply(red)), [0, 0, 0, 255]);
        assert_eq!(no_white.apply(light), [0.0; 4]);
        // Black off: the other way round
        assert_eq!(no_black.apply(red), [0.0; 4]);
        assert_eq!(bytes(no_black.apply(light)), [255; 4]);
        // under the opacity threshold both stay clear
        assert_eq!(no_black.apply([0.9, 0.9, 0.9, 0.4]), [0.0; 4]);
        let keys = [mono.key(), no_white.key(), no_black.key()];
        assert!(keys[0] != keys[1] && keys[1] != keys[2] && keys[0] != keys[2], "{keys:?}");
        assert_eq!(no_white.index(), 2);
    }
}
