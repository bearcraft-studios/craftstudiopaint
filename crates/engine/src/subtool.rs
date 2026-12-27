//! A drawing sub tool's settings, category by category, as sub tool files keep them: brush size,
//! ink, colour jitter, anti-aliasing, brush tip, spraying effect, stroke, texture, watercolour
//! edge, starting and ending, correction, erase, anti-overflow, and the second (dual) brush. Every
//! enumeration keeps the number the files store (`code`), and every number its stored unit (sizes
//! in pixels, percentages as 0..100, angles in degrees).

use crate::dynamics::Effector;

/// The brush size's limits, pixels.
pub const MIN_SIZE: f32 = 0.1;
pub const MAX_SIZE: f32 = 2000.0;
/// The stabilization's highest value.
pub const MAX_STABILIZATION: u8 = 100;

/// What kind of tool a sub tool is (the kind its file names).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolKind {
    /// Brush-type drawing (brushes, airbrushes, blending, decorations, chalky pencils).
    Brush,
    /// Pen-type drawing (pens, pencils).
    Pen,
    Eraser,
}

impl ToolKind {
    pub fn code(self) -> i32 {
        match self {
            ToolKind::Brush => 10,
            ToolKind::Pen => 11,
            ToolKind::Eraser => 12,
        }
    }
}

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

    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn from_code(c: i32) -> AntiAliasing {
        match c {
            0 => AntiAliasing::None,
            1 => AntiAliasing::Weak,
            3 => AntiAliasing::Strong,
            _ => AntiAliasing::Middle,
        }
    }

    /// The width of a hard stamp's blended edge, pixels, inside its rim: the stamp fades from full
    /// at this far inside the rim to nothing at the rim (measured: 1.5, 2.5 and 3.5 px; never more
    /// than the stamp's radius). 0 for none: each pixel is in or out by its centre.
    pub fn edge_width(self) -> f32 {
        match self {
            AntiAliasing::None => 0.0,
            AntiAliasing::Weak => 1.5,
            AntiAliasing::Middle => 2.5,
            AntiAliasing::Strong => 3.5,
        }
    }
}

/// How a stroke's colour goes onto the layer (the brush's blending mode).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlendMode {
    Normal,
    Darken,
    Multiply,
    ColorBurn,
    LinearBurn,
    Subtract,
    DarkerColor,
    Lighten,
    Screen,
    ColorDodge,
    GlowDodge,
    Add,
    AddGlow,
    LighterColor,
    Overlay,
    SoftLight,
    HardLight,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Brightness,
    /// Removes what is there.
    Erase,
    Dissolve,
    /// Goes under what is there.
    Background,
    /// The stroke's opacity becomes the pixel's.
    ReplaceAlpha,
    BlackBurn,
    WhiteBurn,
    /// Only where the stroke is more opaque than what is there.
    CompareDensity,
    /// Erases down to the stroke's leftover opacity.
    EraseCompare,
    Divide,
}

impl BlendMode {
    /// Every mode, in the stored numbers' order.
    pub const ALL: [BlendMode; 36] = [
        BlendMode::Normal,
        BlendMode::Darken,
        BlendMode::Multiply,
        BlendMode::ColorBurn,
        BlendMode::LinearBurn,
        BlendMode::Subtract,
        BlendMode::DarkerColor,
        BlendMode::Lighten,
        BlendMode::Screen,
        BlendMode::ColorDodge,
        BlendMode::GlowDodge,
        BlendMode::Add,
        BlendMode::AddGlow,
        BlendMode::LighterColor,
        BlendMode::Overlay,
        BlendMode::SoftLight,
        BlendMode::HardLight,
        BlendMode::VividLight,
        BlendMode::LinearLight,
        BlendMode::PinLight,
        BlendMode::HardMix,
        BlendMode::Difference,
        BlendMode::Exclusion,
        BlendMode::Hue,
        BlendMode::Saturation,
        BlendMode::Color,
        BlendMode::Brightness,
        BlendMode::Erase,
        BlendMode::Dissolve,
        BlendMode::Background,
        BlendMode::ReplaceAlpha,
        BlendMode::BlackBurn,
        BlendMode::WhiteBurn,
        BlendMode::CompareDensity,
        BlendMode::EraseCompare,
        BlendMode::Divide,
    ];

    /// The stored number (30 is a layer folder's "through", never a brush's).
    pub fn code(self) -> i32 {
        let i = BlendMode::ALL.iter().position(|m| *m == self).unwrap_or(0) as i32;
        if i >= 30 { i + 1 } else { i }
    }

    pub fn from_code(c: i32) -> BlendMode {
        let i = if c > 30 {
            c - 1
        } else if c == 30 {
            0
        } else {
            c
        };
        usize::try_from(i).ok().and_then(|i| BlendMode::ALL.get(i)).copied().unwrap_or(BlendMode::Normal)
    }

    pub fn name(self) -> &'static str {
        match self {
            BlendMode::Normal => "Normal",
            BlendMode::Darken => "Darken",
            BlendMode::Multiply => "Multiply",
            BlendMode::ColorBurn => "Color burn",
            BlendMode::LinearBurn => "Linear burn",
            BlendMode::Subtract => "Subtract",
            BlendMode::DarkerColor => "Darker color",
            BlendMode::Lighten => "Lighten",
            BlendMode::Screen => "Screen",
            BlendMode::ColorDodge => "Color dodge",
            BlendMode::GlowDodge => "Glow dodge",
            BlendMode::Add => "Add",
            BlendMode::AddGlow => "Add (Glow)",
            BlendMode::LighterColor => "Lighter color",
            BlendMode::Overlay => "Overlay",
            BlendMode::SoftLight => "Soft light",
            BlendMode::HardLight => "Hard light",
            BlendMode::VividLight => "Vivid light",
            BlendMode::LinearLight => "Linear light",
            BlendMode::PinLight => "Pin light",
            BlendMode::HardMix => "Hard mix",
            BlendMode::Difference => "Difference",
            BlendMode::Exclusion => "Exclusion",
            BlendMode::Hue => "Hue",
            BlendMode::Saturation => "Saturation",
            BlendMode::Color => "Color",
            BlendMode::Brightness => "Brightness",
            BlendMode::Erase => "Erase",
            BlendMode::Dissolve => "Dissolve",
            BlendMode::Background => "Background",
            BlendMode::ReplaceAlpha => "Replace alpha",
            BlendMode::BlackBurn => "Black burn",
            BlendMode::WhiteBurn => "White burn",
            BlendMode::CompareDensity => "Compare density",
            BlendMode::EraseCompare => "Erase (compare)",
            BlendMode::Divide => "Divide",
        }
    }
}

/// How the brush mixes its colour with what is on the layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColourMixing {
    None,
    /// Mixes with every colour the brush passes over (the colour it carries).
    Blend,
    /// Mixes only with the colour under it, which runs along the stroke.
    RunningColour,
    /// Lays the mixed colour over the layer like paint.
    Smear,
}

impl ColourMixing {
    pub const ALL: [ColourMixing; 4] =
        [ColourMixing::None, ColourMixing::Blend, ColourMixing::RunningColour, ColourMixing::Smear];

    /// The stored on/off flag and mode.
    pub fn codes(self) -> (i32, i32) {
        match self {
            ColourMixing::None => (0, 0),
            ColourMixing::Blend => (1, 0),
            ColourMixing::RunningColour => (1, 1),
            ColourMixing::Smear => (1, 2),
        }
    }

    pub fn from_codes(on: i32, mode: i32) -> ColourMixing {
        match (on, mode) {
            (0, _) => ColourMixing::None,
            (_, 1) => ColourMixing::RunningColour,
            (_, 2) => ColourMixing::Smear,
            _ => ColourMixing::Blend,
        }
    }

    /// Whether dabs paint straight onto the layer (opacity and the blending mode don't apply).
    pub fn paints_directly(self) -> bool {
        matches!(self, ColourMixing::Blend | ColourMixing::RunningColour)
    }
}

/// The gap between dabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gap {
    /// The interval setting, a percentage of the dab's size.
    Fixed,
    Wide,
    Normal,
    Narrow,
}

impl Gap {
    pub const ALL: [Gap; 4] = [Gap::Fixed, Gap::Wide, Gap::Normal, Gap::Narrow];

    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn from_code(c: i32) -> Gap {
        match c {
            0 => Gap::Fixed,
            1 => Gap::Wide,
            3 => Gap::Narrow,
            _ => Gap::Normal,
        }
    }

    /// The gap as a share of a hard dab's size for the automatic settings (measured: wide 12 %,
    /// normal 8 %, narrow 4 %, never under [`AUTO_MIN_STEP`]); soft tips space them wider (see
    /// [`soft_gap_factor`]).
    pub fn automatic_share(self) -> Option<f32> {
        match self {
            Gap::Fixed => None,
            Gap::Wide => Some(0.12),
            Gap::Normal => Some(0.08),
            Gap::Narrow => Some(0.04),
        }
    }
}

/// How much wider a round tip of `hardness` (1..100) spaces its dabs at the automatic gaps than a
/// hard one: 3.5 - 2.5 x the hardness's share, flat at 3 below hardness 20 (it meets the measured
/// periods of a 150 px soft tip's dabs at 100, 95, 60, 30 and 1 exactly). The fixed gap isn't
/// widened.
pub fn soft_gap_factor(hardness: f32) -> f32 {
    let h = if hardness.is_finite() { hardness.clamp(1.0, 100.0) } else { 100.0 };
    3.5 - 2.5 * (h / 100.0).max(0.2)
}

/// The share of a soft round tip's widened automatic gap its density follows when adjusted by the
/// gap: the widening counted at [`SOFT_DENSITY_WIDENING`] of itself (measured: the soft airbrush's
/// 150 px clicks at hardness 1 and the normal gap lay 0.673 of the brush density at their middle
/// whatever the density, where three times the 24 % gap would lay 0.72; its line peaks at 0.622, as
/// that lower density at the measured spacing lays it). Hard tips follow their gap whole.
pub fn soft_density_share(hardness: f32) -> f32 {
    let f = soft_gap_factor(hardness);
    (1.0 + (f - 1.0) * SOFT_DENSITY_WIDENING) / f
}

/// How much of a soft tip's widened gap its density counts (fitted on the soft airbrush's clicks at
/// densities 20, 50, 80 and 100: 0.663-0.684 of the density each, 0.673 on average).
pub const SOFT_DENSITY_WIDENING: f32 = 0.9;

/// "Adjust brush density by gap": each dab's density is the brush density times three times the
/// gap's share of the dab's size, never more than the brush density (measured at densities 20 to
/// 100 and every gap: a hard 150 px tip at density 50 lays 0.06, 0.12, 0.15 and 0.18 at gaps of 4,
/// 8, 10 and 12 %).
pub const DENSITY_PER_GAP: f32 = 3.0;

/// The stored hardness of the tool settings' five hardness steps (measured).
pub const HARDNESS_STEPS: [f32; 5] = [1.0, 30.0, 60.0, 95.0, 100.0];

/// Which of the five hardness steps (0..4) a stored hardness shows as: the first whose stored
/// value reaches it (measured: 15 shows as the second, 45 the third, 80 the fourth).
pub fn hardness_step(hardness: f32) -> usize {
    let h = if hardness.is_finite() { hardness } else { 100.0 };
    HARDNESS_STEPS.iter().position(|s| h <= *s + 1e-3).unwrap_or(HARDNESS_STEPS.len() - 1)
}

/// The smallest step between dabs at any gap, pixels (measured at the normal gap: a small brush's
/// dabs are a pixel apart; fitted at the fixed gaps: the bristle blender's, the smudge's and the
/// dry-brush ink's rows, whose tiny gaps would otherwise lay dozens of dabs a pixel).
pub const AUTO_MIN_STEP: f32 = 1.0;

/// Which picture of a multi-picture tip each dab takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Repeat {
    /// In order, again and again.
    Repeat,
    /// In order, then back.
    Reverse,
    /// In order, then the last one on.
    NoRepeat,
    Random,
    /// In order once, then nothing.
    Once,
    /// Each picture once in a random order, then nothing.
    RandomOnce,
}

impl Repeat {
    pub const ALL: [Repeat; 6] =
        [Repeat::Repeat, Repeat::Reverse, Repeat::NoRepeat, Repeat::Random, Repeat::Once, Repeat::RandomOnce];

    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn from_code(c: i32) -> Repeat {
        usize::try_from(c).ok().and_then(|i| Repeat::ALL.get(i)).copied().unwrap_or(Repeat::Repeat)
    }
}

/// Flipping a picture tip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flip {
    Off,
    On,
    Random,
    /// When the repeat method runs back.
    OnReversed,
}

impl Flip {
    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn from_code(c: i32) -> Flip {
        match c {
            1 => Flip::On,
            2 => Flip::Random,
            3 => Flip::OnReversed,
            _ => Flip::Off,
        }
    }
}

/// How a paper texture works on the paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureMode {
    Normal,
    Multiply,
    Subtract,
    Compare,
    Outline,
    Overlay,
    ColorDodge,
    ColorBurn,
    HardMix,
    Height,
}

impl TextureMode {
    pub const ALL: [TextureMode; 10] = [
        TextureMode::Normal,
        TextureMode::Multiply,
        TextureMode::Subtract,
        TextureMode::Compare,
        TextureMode::Outline,
        TextureMode::Overlay,
        TextureMode::ColorDodge,
        TextureMode::ColorBurn,
        TextureMode::HardMix,
        TextureMode::Height,
    ];

    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn from_code(c: i32) -> TextureMode {
        usize::try_from(c).ok().and_then(|i| TextureMode::ALL.get(i)).copied().unwrap_or(TextureMode::Normal)
    }
}

/// How the second brush's mask combines with the main one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DualMode {
    Normal,
    Multiply,
    AddGlow,
    Subtract,
    Darken,
    Lighten,
    Screen,
    Overlay,
    ColorDodge,
    ColorBurn,
    LinearBurn,
    HardMix,
    LinearHeight,
}

impl DualMode {
    pub const ALL: [DualMode; 13] = [
        DualMode::Normal,
        DualMode::Multiply,
        DualMode::AddGlow,
        DualMode::Subtract,
        DualMode::Darken,
        DualMode::Lighten,
        DualMode::Screen,
        DualMode::Overlay,
        DualMode::ColorDodge,
        DualMode::ColorBurn,
        DualMode::LinearBurn,
        DualMode::HardMix,
        DualMode::LinearHeight,
    ];

    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn from_code(c: i32) -> DualMode {
        usize::try_from(c).ok().and_then(|i| DualMode::ALL.get(i)).copied().unwrap_or(DualMode::Multiply)
    }
}

/// How the starting and ending lengths are given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InOutKind {
    /// In pixels.
    Length,
    /// As a share of the stroke's length.
    Percent,
    /// From the start down to the minimum, then held (no ending).
    Fade,
}

impl InOutKind {
    pub fn code(self) -> i32 {
        self as i32
    }

    pub fn from_code(c: i32) -> InOutKind {
        match c {
            1 => InOutKind::Percent,
            2 => InOutKind::Fade,
            _ => InOutKind::Length,
        }
    }
}

/// How the stabilization follows the speed ("adjust by speed"'s two buttons, in their order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StabilizationMode {
    /// More smoothing when drawing slowly (only below a stabilization of 30). The default.
    MoreWhenSlow,
    /// Less smoothing when drawing fast, so quick lines don't lag.
    LessWhenFast,
}

impl StabilizationMode {
    /// The stored number (measured: 1, the left button and the default, increases the smoothing
    /// when drawing slowly; 0 reduces it when drawing quickly).
    pub fn code(self) -> i32 {
        match self {
            StabilizationMode::MoreWhenSlow => 1,
            StabilizationMode::LessWhenFast => 0,
        }
    }

    pub fn from_code(c: i32) -> StabilizationMode {
        if c == 0 { StabilizationMode::LessWhenFast } else { StabilizationMode::MoreWhenSlow }
    }
}

/// Which colour the colour jitter changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JitterTarget {
    Both,
    Main,
    Sub,
}

impl JitterTarget {
    pub fn from_code(c: i32) -> JitterTarget {
        match c {
            0 => JitterTarget::Both,
            2 => JitterTarget::Sub,
            _ => JitterTarget::Main,
        }
    }

    pub fn code(self) -> i32 {
        self as i32
    }
}

/// Speed against quality for big brushes: how large the cells are that a stroke is worked on (see
/// `paint::coarse`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Quality {
    High,
    Medium,
    Low,
    Automatic,
}

impl Quality {
    pub fn from_code(c: i32) -> Quality {
        match c {
            1 => Quality::Medium,
            2 => Quality::Low,
            3 => Quality::Automatic,
            _ => Quality::High,
        }
    }

    pub fn code(self) -> i32 {
        self as i32
    }
}

/// A length with its stored unit: pixels, or tens of pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Length {
    pub value: f32,
    /// Ten pixels a unit (the files' unit 2).
    pub tens: bool,
}

impl Length {
    pub const fn px(value: f32) -> Length {
        Length { value, tens: false }
    }

    pub const fn tens(value: f32) -> Length {
        Length { value, tens: true }
    }

    /// The length in pixels (not a number: 0).
    pub fn pixels(self) -> f32 {
        let v = if self.tens { self.value * 10.0 } else { self.value };
        if v.is_finite() { v } else { 0.0 }
    }
}

/// Where a tip's angle comes from, besides its set angle (bits as stored).
pub mod direction {
    /// Always set.
    pub const BASE: u32 = 0x3;
    /// The way the pen leans.
    pub const PEN_DIRECTION: u32 = 0x10;
    /// The pen's turn about its own axis.
    pub const PEN_ROTATION: u32 = 0x20;
    /// The way the line runs.
    pub const LINE: u32 = 0x40;
    pub const RANDOM: u32 = 0x80;
    /// A particle: the tip's own angle (the whole spray's direction).
    pub const WHOLE_SPRAY: u32 = 0x100;
    /// A particle: toward the spray's centre.
    pub const TOWARD_CENTRE: u32 = 0x200;
}

/// The tip's angle and what turns it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Direction {
    /// Degrees, 0..360.
    pub angle: f32,
    /// Bits of [`direction`].
    pub sources: u32,
    /// The random turn's strength, 0..100.
    pub random: f32,
}

impl Direction {
    pub const NONE: Direction = Direction { angle: 0.0, sources: direction::BASE, random: 100.0 };
}

/// One of a tip's pictures (an index into [`crate::materials`]).
pub type TipPicture = u16;
/// A paper texture (an index into [`crate::materials`]).
pub type Paper = u16;

/// The brush tip.
#[derive(Clone, Debug, PartialEq)]
pub struct BrushTip {
    /// The pictures (none: a circle).
    pub pictures: Vec<TipPicture>,
    /// The file it came from names pictures none of which could be read ([`BrushTip::is_missing`]).
    pub unread: bool,
    /// 1..100 (circle only).
    pub hardness: f32,
    /// How far the tip is squashed, percent.
    pub thickness: f32,
    pub thickness_effector: Effector,
    /// The thickness squashes the tip up and down (else across).
    pub vertical: bool,
    pub direction: Direction,
    pub flip_horizontal: Flip,
    pub flip_vertical: Flip,
    /// Brush density: each dab's own opacity, 1..100.
    pub flow: f32,
    pub flow_effector: Effector,
    /// Lowers each dab's density as the dabs crowd, keeping the stroke about as dense.
    pub adjust_flow_by_gap: bool,
}

impl BrushTip {
    pub fn round() -> BrushTip {
        BrushTip {
            pictures: Vec::new(),
            unread: false,
            hardness: 100.0,
            thickness: 100.0,
            thickness_effector: Effector::off(),
            vertical: true,
            direction: Direction::NONE,
            flip_horizontal: Flip::Off,
            flip_vertical: Flip::Off,
            flow: 100.0,
            flow_effector: Effector::off(),
            adjust_flow_by_gap: false,
        }
    }

    /// Its pictures couldn't be read and none took their place: it draws with a circle, and its row says so.
    pub fn is_missing(&self) -> bool {
        self.unread && self.pictures.is_empty()
    }

    pub fn is_circle(&self) -> bool {
        self.pictures.is_empty()
    }
}

/// The spraying effect: each dab scatters particles over the brush's size.
#[derive(Clone, Debug, PartialEq)]
pub struct Spray {
    pub on: bool,
    /// The particle size, pixels (when linked to the brush size: at the brush's set size, growing
    /// and shrinking with each dab's size, as measured).
    pub size: Length,
    pub size_effector: Effector,
    pub size_linked: bool,
    /// Particles a dab, 1..16.
    pub density: f32,
    pub density_effector: Effector,
    /// -100 (toward the rim) .. 100 (packed in the middle).
    pub bias: f32,
    pub direction: Direction,
    /// The same scatter every time.
    pub fixed: bool,
}

impl Spray {
    pub fn off() -> Spray {
        Spray {
            on: false,
            size: Length::px(2.0),
            size_effector: Effector::off(),
            size_linked: false,
            density: 5.0,
            density_effector: Effector::off(),
            bias: 0.0,
            direction: Direction { angle: 0.0, sources: 0x1, random: 100.0 },
            fixed: false,
        }
    }
}

/// The stroke category: the gap between dabs and how they're laid.
#[derive(Clone, Debug, PartialEq)]
pub struct StrokeSettings {
    pub gap: Gap,
    /// The fixed gap, percent of the dab's size.
    pub interval: f32,
    pub interval_effector: Effector,
    /// Dabs keep coming while the pen stays still.
    pub continuous: bool,
    /// The velocity input is smoothed.
    pub adjust_velocity: bool,
    /// The tip's picture bends along the stroke.
    pub ribbon: bool,
    pub repeat: Repeat,
    /// Overlapping dabs combine by the darker, not by stacking.
    pub darken_tips: bool,
}

impl StrokeSettings {
    pub fn normal() -> StrokeSettings {
        StrokeSettings {
            gap: Gap::Normal,
            interval: 10.0,
            interval_effector: Effector::off(),
            continuous: false,
            adjust_velocity: true,
            ribbon: false,
            repeat: Repeat::Repeat,
            darken_tips: false,
        }
    }
}

/// A paper texture over the paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    pub paper: Option<Paper>,
    /// 0..100.
    pub density: f32,
    pub density_effector: Effector,
    pub invert: bool,
    pub emphasize: bool,
    /// Percent.
    pub scale: f32,
    /// Degrees.
    pub rotation: f32,
    /// -100..100 each.
    pub brightness: f32,
    pub contrast: f32,
    pub mode: TextureMode,
    /// Applied to each dab (else once over the stroke).
    pub per_dab: bool,
}

impl Texture {
    pub fn none() -> Texture {
        Texture {
            paper: None,
            density: 50.0,
            density_effector: Effector::off(),
            invert: false,
            emphasize: false,
            scale: 100.0,
            rotation: 0.0,
            brightness: 0.0,
            contrast: 0.0,
            mode: TextureMode::Normal,
            per_dab: false,
        }
    }
}

/// The ink category.
#[derive(Clone, Debug, PartialEq)]
pub struct Ink {
    /// The stroke's most opacity, 0..100.
    pub opacity: f32,
    pub opacity_effector: Effector,
    pub blend: BlendMode,
    pub mixing: ColourMixing,
    /// Mixes as the eye sees colour (else in plain RGB).
    pub perceptual: bool,
    /// 0..4, with perceptual mixing.
    pub brightness_correction: u8,
    /// How much of the brush's colour (against the picked-up colour), 0..100.
    pub paint_amount: f32,
    pub paint_amount_effector: Effector,
    /// How much of the brush's opacity, 0..100.
    pub paint_density: f32,
    pub paint_density_effector: Effector,
    /// How far the picked-up colour lasts, 0..100.
    pub colour_stretch: f32,
    /// Running colour: the smoother blending.
    pub high_quality_blur: bool,
    /// Running colour: the blur's width is set (else it follows the brush size).
    pub fixed_blur: bool,
    pub blur: Length,
    pub blur_effector: Effector,
}

impl Ink {
    pub fn plain() -> Ink {
        Ink {
            opacity: 100.0,
            opacity_effector: Effector::off(),
            blend: BlendMode::Normal,
            mixing: ColourMixing::None,
            perceptual: false,
            brightness_correction: 0,
            paint_amount: 50.0,
            paint_amount_effector: Effector::off(),
            paint_density: 50.0,
            paint_density_effector: Effector::off(),
            colour_stretch: 10.0,
            high_quality_blur: false,
            fixed_blur: false,
            blur: Length::px(5.0),
            blur_effector: Effector::off(),
        }
    }
}

/// Colour jitter: the colour changing dab by dab or stroke by stroke.
#[derive(Clone, Debug, PartialEq)]
pub struct ColourJitter {
    pub per_dab: bool,
    /// Degrees.
    pub hue: f32,
    pub hue_effector: Effector,
    /// Percent each.
    pub saturation: f32,
    pub saturation_effector: Effector,
    pub luminosity: f32,
    pub luminosity_effector: Effector,
    /// How far toward the sub colour, percent.
    pub sub_colour: f32,
    pub sub_colour_effector: Effector,
    pub per_stroke: bool,
    pub stroke_hue: f32,
    pub stroke_saturation: f32,
    pub stroke_luminosity: f32,
    pub stroke_sub_colour: f32,
    pub target: JitterTarget,
}

impl ColourJitter {
    pub fn off() -> ColourJitter {
        let jitter = Effector::random(-1.0);
        ColourJitter {
            per_dab: false,
            hue: 0.0,
            hue_effector: jitter.clone(),
            saturation: 0.0,
            saturation_effector: jitter.clone(),
            luminosity: 0.0,
            luminosity_effector: jitter,
            sub_colour: 0.0,
            sub_colour_effector: Effector::off(),
            per_stroke: false,
            stroke_hue: 0.0,
            stroke_saturation: 0.0,
            stroke_luminosity: 0.0,
            stroke_sub_colour: 0.0,
            target: JitterTarget::Main,
        }
    }

    pub fn is_on(&self) -> bool {
        self.per_dab || self.per_stroke
    }
}

/// The watercolour edge: paint gathering at the stroke's rim.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterEdge {
    pub on: bool,
    pub width: Length,
    /// The vivid style (strength and vividness, else opacity and darkness).
    pub vivid: bool,
    /// 0..100 each.
    pub opacity: f32,
    pub darkness: f32,
    pub strength: f32,
    pub vividness: f32,
    /// Worked out once the stroke ends.
    pub after_stroke: bool,
    pub blur: Length,
}

impl WaterEdge {
    pub fn off() -> WaterEdge {
        WaterEdge {
            on: false,
            width: Length::px(3.0),
            vivid: false,
            opacity: 20.0,
            darkness: 0.0,
            strength: 100.0,
            vividness: 50.0,
            after_stroke: false,
            blur: Length::px(0.0),
        }
    }
}

/// The settings starting and ending can drive (their stored numbers).
pub mod target {
    pub const TEXTURE_DENSITY: u32 = 112;
    pub const SIZE: u32 = 1001;
    pub const FLOW: u32 = 1021;
    pub const INTERVAL: u32 = 1041;
    pub const THICKNESS: u32 = 1051;
    pub const PAINT_AMOUNT: u32 = 1082;
    pub const PAINT_DENSITY: u32 = 1084;
    pub const BLUR: u32 = 1093;
    pub const SUB_COLOUR: u32 = 1100;
    pub const HUE: u32 = 1104;
    pub const SATURATION: u32 = 1106;
    pub const LUMINOSITY: u32 = 1108;
    pub const PARTICLE_SIZE: u32 = 1132;
    pub const PARTICLE_DENSITY: u32 = 1134;
    /// Added to a target for the second brush's copy.
    pub const DUAL: u32 = 50000;
    /// All of them, in the stored order.
    pub const ALL: [u32; 21] = [
        112, 1001, 1021, 1041, 1051, 1082, 1084, 1093, 1100, 1104, 1106, 1108, 1132, 1134, 50112, 51001, 51021, 51041,
        51051, 51132, 51134,
    ];
}

/// Starting and ending: settings growing from a minimum at the stroke's start and falling to one at
/// its end.
#[derive(Clone, Debug, PartialEq)]
pub struct StartEnd {
    /// Each target's on and minimum (0..100), by [`target`] number.
    pub targets: Vec<(u32, bool, f32)>,
    pub kind: InOutKind,
    pub start: bool,
    pub start_length: Length,
    /// Percent of the stroke.
    pub start_percent: f32,
    pub end: bool,
    pub end_length: Length,
    pub end_percent: f32,
    /// Weaker on slow strokes.
    pub by_speed: bool,
}

impl StartEnd {
    pub fn off() -> StartEnd {
        StartEnd {
            targets: target::ALL.iter().map(|&t| (t, false, 0.0)).collect(),
            kind: InOutKind::Length,
            start: true,
            start_length: Length::px(20.0),
            start_percent: 30.0,
            end: true,
            end_length: Length::px(20.0),
            end_percent: 30.0,
            by_speed: true,
        }
    }

    /// Target `id`'s minimum (0..1) when it is ticked.
    pub fn target(&self, id: u32) -> Option<f32> {
        self.targets.iter().find(|t| t.0 == id && t.1).map(|t| (t.2 / 100.0).clamp(0.0, 1.0))
    }

    pub fn any_target(&self) -> bool {
        self.targets.iter().any(|t| t.1)
    }

    pub fn set_target(&mut self, id: u32, on: bool, min: f32) {
        match self.targets.iter_mut().find(|t| t.0 == id) {
            Some(t) => *t = (id, on, min),
            None => self.targets.push((id, on, min)),
        }
    }
}

/// The correction category.
#[derive(Clone, Debug, PartialEq)]
pub struct Correction {
    pub sharp_corners: bool,
    /// 0..100.
    pub stabilization: u8,
    pub by_speed: bool,
    pub mode: StabilizationMode,
    pub post: bool,
    /// 2..100 (the files keep any number).
    pub post_strength: f32,
    pub post_by_speed: bool,
    pub post_by_scale: bool,
    pub post_bezier: bool,
    /// How far a line carries on as pressure falls, 0..10.
    pub taper: f32,
    pub snap: bool,
    pub vector_magnet: bool,
    pub magnet_power: f32,
}

impl Correction {
    pub fn default_pen() -> Correction {
        Correction {
            sharp_corners: false,
            stabilization: 6,
            by_speed: true,
            mode: StabilizationMode::MoreWhenSlow,
            post: false,
            post_strength: 10.0,
            post_by_speed: true,
            post_by_scale: true,
            post_bezier: false,
            taper: 4.0,
            snap: true,
            vector_magnet: false,
            magnet_power: 30.0,
        }
    }
}

/// The erase category (the vector rows matter only on vector layers).
#[derive(Clone, Debug, PartialEq)]
pub struct EraseSettings {
    pub vector_eraser: bool,
    /// 0 touched areas, 1 up to intersection, 2 whole line.
    pub vector_kind: i32,
    pub refer_all_layers: bool,
    pub all_layers: bool,
}

impl EraseSettings {
    pub fn off() -> EraseSettings {
        EraseSettings { vector_eraser: false, vector_kind: 0, refer_all_layers: true, all_layers: false }
    }
}

/// The anti-overflow category: the paint kept inside the reference layer's lines, the area found as
/// a fill finds it.
#[derive(Clone, Debug, PartialEq)]
pub struct AntiOverflow {
    /// Do not cross lines of reference layer.
    pub on: bool,
    pub vector_path: bool,
    /// 0..100.
    pub tolerance: f32,
    pub scaling_on: bool,
    pub scaling: Length,
    pub scale_mode: crate::flood::ScaleMode,
}

impl AntiOverflow {
    /// Off, the rest as the files keep it unchanged.
    pub fn off() -> AntiOverflow {
        AntiOverflow {
            on: false,
            vector_path: false,
            tolerance: 10.0,
            scaling_on: false,
            scaling: Length::px(10.0),
            scale_mode: crate::flood::ScaleMode::Darkest,
        }
    }
}

/// The second brush, whose stroke masks the main one's.
#[derive(Clone, Debug, PartialEq)]
pub struct DualBrush {
    pub on: bool,
    pub mode: DualMode,
    pub apply_rgb: bool,
    /// Pixels (when linked to the main size: at the main's set size, the two changed together).
    pub size: Length,
    pub size_effector: Effector,
    pub size_linked: bool,
    pub anti_aliasing: AntiAliasing,
    pub tip: BrushTip,
    pub spray: Spray,
    pub stroke: StrokeSettings,
    pub texture: Texture,
}

impl DualBrush {
    pub fn off() -> DualBrush {
        DualBrush {
            on: false,
            mode: DualMode::Multiply,
            apply_rgb: false,
            size: Length::px(30.0),
            size_effector: Effector::off(),
            size_linked: false,
            anti_aliasing: AntiAliasing::Middle,
            tip: BrushTip { adjust_flow_by_gap: true, vertical: false, ..BrushTip::round() },
            spray: Spray { density: 1.0, ..Spray::off() },
            stroke: StrokeSettings::normal(),
            texture: Texture::none(),
        }
    }
}

/// A drawing sub tool's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct BrushSettings {
    pub kind: ToolKind,
    /// The brush size: the tip's diameter.
    pub size: Length,
    pub size_effector: Effector,
    /// The size holds on the screen whatever the zoom.
    pub size_on_screen: bool,
    pub at_least_one_pixel: bool,
    pub ink: Ink,
    pub jitter: ColourJitter,
    pub anti_aliasing: AntiAliasing,
    pub quality: Quality,
    pub tip: BrushTip,
    pub spray: Spray,
    pub stroke: StrokeSettings,
    pub texture: Texture,
    pub water_edge: WaterEdge,
    pub start_end: StartEnd,
    pub correction: Correction,
    pub erase: EraseSettings,
    pub overflow: AntiOverflow,
    pub dual: DualBrush,
    /// The settings shown in the tool settings palette, by item number, in order.
    pub shown: Vec<u32>,
}

impl BrushSettings {
    /// A plain hard round pen of `size` pixels, nothing else on.
    pub fn round(size: f32) -> BrushSettings {
        BrushSettings {
            kind: ToolKind::Pen,
            size: Length::px(size),
            size_effector: Effector::off(),
            size_on_screen: false,
            at_least_one_pixel: false,
            ink: Ink::plain(),
            jitter: ColourJitter::off(),
            anti_aliasing: AntiAliasing::Middle,
            quality: Quality::High,
            tip: BrushTip::round(),
            spray: Spray::off(),
            stroke: StrokeSettings::normal(),
            texture: Texture::none(),
            water_edge: WaterEdge::off(),
            start_end: StartEnd::off(),
            correction: Correction { stabilization: 0, ..Correction::default_pen() },
            erase: EraseSettings::off(),
            overflow: AntiOverflow::off(),
            dual: DualBrush::off(),
            shown: vec![item::SIZE, item::OPACITY, item::ANTI_ALIASING, item::STABILIZATION],
        }
    }

    /// The brush size in pixels, within its limits.
    pub fn size_px(&self) -> f32 {
        let s = self.size.pixels();
        if s > 0.0 { s.clamp(MIN_SIZE, MAX_SIZE) } else { MIN_SIZE }
    }

    /// Sets the brush size in pixels (kept in pixels from then on).
    pub fn set_size_px(&mut self, px: f32) {
        if px.is_finite() {
            let before = self.size_px();
            self.size = Length::px(px.clamp(MIN_SIZE, MAX_SIZE));
            // sizes linked to the brush size change with it (measured: they keep their pixels at
            // the set size)
            let k = if before > 0.0 { self.size_px() / before } else { 1.0 };
            if (k - 1.0).abs() > 1e-6 && k.is_finite() {
                let scale = |l: &mut Length| l.value = (l.value * k).clamp(MIN_SIZE, MAX_SIZE);
                if self.dual.size_linked {
                    scale(&mut self.dual.size);
                }
                if self.dual.spray.size_linked {
                    scale(&mut self.dual.spray.size);
                }
                if self.spray.size_linked {
                    scale(&mut self.spray.size);
                }
            }
        }
    }

    pub fn erases(&self) -> bool {
        matches!(self.ink.blend, BlendMode::Erase | BlendMode::EraseCompare)
    }

    /// The settings as a stroke drawn with them looks at a zoom of `k` (every length, the
    /// particles', the second brush's, the edge's, the blurs', the start and end's and the paper's
    /// scale, `k` times); shares of the size stay as they are.
    pub fn zoomed(&self, k: f32) -> BrushSettings {
        let mut s = self.clone();
        if !(k.is_finite() && k > 0.0) || (k - 1.0).abs() < 1e-6 {
            return s;
        }
        let len = |l: &mut Length| l.value = (l.value * k).clamp(MIN_SIZE, MAX_SIZE);
        // linked sizes are kept as pixels at the set size too, so all of them go
        len(&mut s.size);
        len(&mut s.spray.size);
        len(&mut s.dual.size);
        len(&mut s.dual.spray.size);
        let plain = |l: &mut Length| l.value = (l.value * k).max(0.0);
        plain(&mut s.water_edge.width);
        plain(&mut s.water_edge.blur);
        plain(&mut s.ink.blur);
        if s.start_end.kind == InOutKind::Length {
            plain(&mut s.start_end.start_length);
            plain(&mut s.start_end.end_length);
        }
        s.texture.scale *= k;
        s.dual.texture.scale *= k;
        s
    }
}

/// The tool settings palette's item numbers (as the shown list keeps them).
pub mod item {
    pub const OPACITY: u32 = 10;
    pub const ANTI_ALIASING: u32 = 20;
    pub const BLEND_MODE: u32 = 30;
    pub const STABILIZATION: u32 = 40;
    pub const STABILIZATION_BY_SPEED: u32 = 41;
    pub const STABILIZATION_MODE: u32 = 42;
    pub const TAPER: u32 = 50;
    pub const TEXTURE: u32 = 100;
    pub const TEXTURE_MODE: u32 = 102;
    pub const TEXTURE_DENSITY: u32 = 110;
    pub const TEXTURE_EMPHASIZE: u32 = 114;
    /// The texture's scale ratio, shown under the texture density's "+" (measured: the pencil's
    /// 2-Scale ratio, folded under its 2-Texture density on the tablet and the desktop).
    pub const TEXTURE_SCALE: u32 = 120;
    pub const TEXTURE_ROTATION: u32 = 121;
    pub const SIZE: u32 = 1000;
    pub const SIZE_ON_SCREEN: u32 = 1002;
    pub const AT_LEAST_ONE_PIXEL: u32 = 1003;
    pub const FLOW: u32 = 1020;
    pub const HARDNESS: u32 = 1030;
    pub const GAP: u32 = 1040;
    pub const INTERVAL: u32 = 1042;
    pub const CONTINUOUS: u32 = 1043;
    pub const THICKNESS: u32 = 1050;
    pub const THICKNESS_DIRECTION: u32 = 1052;
    pub const ANGLE: u32 = 1060;
    pub const PARTICLE_ANGLE: u32 = 1061;
    pub const REPEAT: u32 = 1071;
    pub const MIXING: u32 = 1080;
    pub const PAINT_AMOUNT: u32 = 1081;
    pub const PAINT_DENSITY: u32 = 1083;
    pub const COLOUR_STRETCH: u32 = 1085;
    pub const BLUR_QUALITY: u32 = 1091;
    pub const BLUR: u32 = 1092;
    pub const SUB_COLOUR: u32 = 1101;
    pub const JITTER: u32 = 1102;
    pub const HUE: u32 = 1103;
    pub const SATURATION: u32 = 1105;
    pub const LUMINOSITY: u32 = 1107;
    pub const SPRAY: u32 = 1130;
    pub const PARTICLE_SIZE: u32 = 1131;
    pub const PARTICLE_DENSITY: u32 = 1133;
    pub const SPRAY_BIAS: u32 = 1135;
    pub const PARTICLE_DIRECTION: u32 = 1136;
    pub const POST_CORRECTION: u32 = 1151;
    pub const TARGETS: u32 = 1162;
    pub const STARTING: u32 = 1171;
    pub const ENDING: u32 = 1181;
    pub const SHARP_ANGLES: u32 = 1190;
    pub const WATER_EDGE: u32 = 1201;
    pub const WATER_EDGE_WIDTH: u32 = 1202;
    pub const WATER_EDGE_OPACITY: u32 = 1203;
    pub const WATER_EDGE_DARKNESS: u32 = 1204;
    pub const WATER_EDGE_BLUR: u32 = 1205;
    pub const WATER_EDGE_STRENGTH: u32 = 1207;
    pub const WATER_EDGE_VIVIDNESS: u32 = 1208;
    pub const VECTOR_ERASER: u32 = 1210;
    pub const REFER_ALL_LAYERS: u32 = 1211;
    pub const ERASE_ALL_LAYERS: u32 = 1220;
    pub const SNAPPING: u32 = 1230;
    pub const VECTOR_MAGNET: u32 = 1241;
    pub const REFER_LAYER: u32 = 1250;
    pub const PER_STROKE: u32 = 1270;
    pub const STROKE_HUE: u32 = 1271;
    pub const STROKE_SATURATION: u32 = 1272;
    pub const STROKE_LUMINOSITY: u32 = 1273;
    pub const STROKE_SUB_COLOUR: u32 = 1274;
    pub const JITTER_TARGET: u32 = 1280;
    pub const BRUSH_SHAPE: u32 = 1900;
    pub const DUAL: u32 = 1910;
    pub const DUAL_MODE: u32 = 1911;
    // (an anti-overflow brush's: the fill tools' own numbers)
    pub const OVERFLOW_VECTOR_PATH: u32 = 5020;
    pub const OVERFLOW_AREA_SCALING: u32 = 5111;
    pub const OVERFLOW_SCALING_MODE: u32 = 5112;
    pub const OVERFLOW_TOLERANCE: u32 = 5120;
    pub const DUAL_TEXTURE: u32 = 50100;
    pub const DUAL_TEXTURE_MODE: u32 = 50102;
    pub const DUAL_TEXTURE_DENSITY: u32 = 50110;
    pub const DUAL_TEXTURE_EMPHASIZE: u32 = 50114;
    pub const DUAL_TEXTURE_SCALE: u32 = 50120;
    pub const DUAL_TEXTURE_ROTATION: u32 = 50121;
    pub const DUAL_SIZE: u32 = 51000;
    pub const DUAL_FLOW: u32 = 51020;
    pub const DUAL_SPRAY: u32 = 51130;
    pub const DUAL_PARTICLE_SIZE: u32 = 51131;
    pub const DUAL_PARTICLE_DENSITY: u32 = 51133;
    pub const DUAL_SPRAY_BIAS: u32 = 51135;
    pub const DUAL_PARTICLE_DIRECTION: u32 = 51136;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardness_steps_gaps_and_density_by_gap_follow_the_measurements() {
        // the five steps store 1, 30, 60, 95, 100; typed values show as the first step reaching them
        assert_eq!(HARDNESS_STEPS, [1.0, 30.0, 60.0, 95.0, 100.0]);
        let shown: Vec<usize> = [1.0, 15.0, 30.0, 45.0, 60.0, 80.0, 95.0, 100.0].map(hardness_step).to_vec();
        assert_eq!(shown, vec![0, 1, 1, 2, 2, 3, 3, 4]);
        // the automatic gaps of a hard tip, and how a soft one widens them (dab periods of a
        // 150 px tip at the normal gap: 12.0, 13.5, about 24, 33 and 36 px)
        assert_eq!(
            [Gap::Wide, Gap::Normal, Gap::Narrow].map(|g| g.automatic_share()),
            [Some(0.12), Some(0.08), Some(0.04)]
        );
        for (h, period) in [(100.0, 12.0), (95.0, 13.5), (60.0, 24.0), (30.0, 33.0), (1.0, 36.0)] {
            let ours = 150.0 * 0.08 * soft_gap_factor(h);
            assert!((ours - period).abs() < 0.6, "{h}: {ours} vs {period}");
        }
        assert_eq!(soft_gap_factor(f32::NAN), 1.0);
        // flat at 3 up to hardness 20, then a straight line down to 1 at 100
        for (h, f) in [(1.0, 3.0), (10.0, 3.0), (20.0, 3.0), (30.0, 2.75), (45.0, 2.375), (80.0, 1.5), (97.0, 1.075)] {
            assert!((soft_gap_factor(h) - f).abs() < 1e-5, "{h}: {} vs {f}", soft_gap_factor(h));
        }
    }

    #[test]
    fn stored_numbers_round_trip() {
        for m in BlendMode::ALL {
            assert_eq!(BlendMode::from_code(m.code()), m);
        }
        // the numbers the defaults use
        assert_eq!((BlendMode::Multiply.code(), BlendMode::Erase.code(), BlendMode::ReplaceAlpha.code()), (2, 27, 31));
        assert_eq!((BlendMode::HardMix.code(), BlendMode::Divide.code()), (20, 36));
        assert_eq!(BlendMode::from_code(30), BlendMode::Normal);
        assert_eq!(BlendMode::from_code(999), BlendMode::Normal);
        for a in AntiAliasing::ALL {
            assert_eq!(AntiAliasing::from_code(a.code()), a);
        }
        for g in Gap::ALL {
            assert_eq!(Gap::from_code(g.code()), g);
        }
        for m in ColourMixing::ALL {
            let (on, mode) = m.codes();
            assert_eq!(ColourMixing::from_codes(on, mode), m);
        }
        for m in TextureMode::ALL {
            assert_eq!(TextureMode::from_code(m.code()), m);
        }
        for m in DualMode::ALL {
            assert_eq!(DualMode::from_code(m.code()), m);
        }
        for r in Repeat::ALL {
            assert_eq!(Repeat::from_code(r.code()), r);
        }
        assert_eq!(StabilizationMode::from_code(1), StabilizationMode::MoreWhenSlow);
        assert_eq!(InOutKind::from_code(2), InOutKind::Fade);
    }

    #[test]
    fn lengths_and_sizes() {
        // unit 2 is ten pixels a unit: a size of 1.2 is 12 px
        assert_eq!(Length::tens(1.2).pixels(), 12.0);
        assert_eq!(Length::px(f32::NAN).pixels(), 0.0);
        let mut b = BrushSettings::round(10.0);
        assert_eq!(b.size_px(), 10.0);
        b.set_size_px(1e9);
        assert_eq!(b.size_px(), MAX_SIZE);
        b.set_size_px(f32::NAN);
        assert_eq!(b.size_px(), MAX_SIZE);
        b.size = Length::px(0.0);
        assert_eq!(b.size_px(), MIN_SIZE);
    }

    #[test]
    fn zoomed_settings_take_every_length_down() {
        let mut b = BrushSettings::round(200.0);
        b.spray.size = Length::px(20.0);
        b.dual.size = Length::px(50.0);
        b.water_edge.width = Length::px(4.0);
        b.texture.scale = 30.0;
        let z = b.zoomed(0.1);
        assert!((z.size_px() - 20.0).abs() < 1e-4 && (z.spray.size.pixels() - 2.0).abs() < 1e-4);
        assert!((z.dual.size.pixels() - 5.0).abs() < 1e-4 && (z.water_edge.width.pixels() - 0.4).abs() < 1e-4);
        assert!((z.texture.scale - 3.0).abs() < 1e-4);
        // shares of the size and the rest stay
        assert_eq!(z.stroke, b.stroke);
        assert_eq!(b.zoomed(1.0), b);
    }

    #[test]
    fn starting_and_ending_targets() {
        let mut s = StartEnd::off();
        assert_eq!(s.targets.len(), 21);
        assert!(!s.any_target() && s.target(target::SIZE).is_none());
        s.set_target(target::SIZE, true, 80.0);
        assert_eq!(s.target(target::SIZE), Some(0.8));
        assert!(s.any_target());
    }
}
