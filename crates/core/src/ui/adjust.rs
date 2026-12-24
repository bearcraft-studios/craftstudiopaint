//! The colour correction and filter dialogs (Edit › Tonal Correction, Filter): their settings,
//! drawn as measured (a dark title bar, a frame, number fields over slider tracks with a wedge,
//! OK, Cancel, Preview at the right), moved by their title bar, and what they change.
//!
//! The change shows on the canvas as it is set while Preview is on (the editor works it on the
//! layer as it was when the dialog opened); OK keeps it as one undo step, Cancel puts the layer
//! back.

use std::sync::Arc;

use craftstudiopaint_engine::adjust::{Correction, Curve, Levels};
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::curve::Curve as EngineCurve;
use craftstudiopaint_engine::distort::{Area, Waves};
use craftstudiopaint_engine::filters::{Direction, Distortion, Filter};
use craftstudiopaint_engine::gradmap::{self, GradientMap};
use craftstudiopaint_engine::optools::{GradientNode, GradientTool, NodeColour};

use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, SliderId, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use crate::editor::Change;

/// The corrections and filters a menu item starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AdjustKind {
    BrightnessContrast,
    HueSaturation,
    Posterize,
    Reverse,
    Levels,
    ToneCurve,
    ColourBalance,
    Binarize,
    GradientMap,
    Blur,
    BlurStrong,
    Gaussian,
    Motion,
    Radial,
    Sharpen,
    SharpenMore,
    LineWidth,
    UnsharpMask,
    ColorMatch,
    Mosaic,
    PerlinNoise,
    Pinch,
    Twirl,
    Ripple,
    ZigZag,
    Polar,
    Curved,
    FishEye,
    Wave,
    Geometric,
    Panorama,
}

impl AdjustKind {
    /// Whether a press on the canvas sets its centre (shown by a mark there).
    pub fn takes_centre(self) -> bool {
        matches!(
            self,
            AdjustKind::Radial
                | AdjustKind::Pinch
                | AdjustKind::Twirl
                | AdjustKind::Ripple
                | AdjustKind::Curved
                | AdjustKind::FishEye
                | AdjustKind::Geometric
                | AdjustKind::Panorama
        )
    }

    /// Whether it opens a dialog (else it works at once).
    pub fn has_dialog(self) -> bool {
        !matches!(
            self,
            AdjustKind::Reverse
                | AdjustKind::Blur
                | AdjustKind::BlurStrong
                | AdjustKind::Sharpen
                | AdjustKind::SharpenMore
        )
    }

    /// The dialog's title (the menu item's name).
    pub fn title(self) -> &'static str {
        match self {
            AdjustKind::BrightnessContrast => "Brightness/Contrast",
            AdjustKind::HueSaturation => "Hue/Saturation/Luminosity",
            AdjustKind::Posterize => "Posterization",
            AdjustKind::Reverse => "Reverse Gradient",
            AdjustKind::Levels => "Level Correction",
            AdjustKind::ToneCurve => "Tone Curve",
            AdjustKind::ColourBalance => "Color balance",
            AdjustKind::Binarize => "Binarization",
            AdjustKind::GradientMap => "Gradient map",
            AdjustKind::Blur => "Blur",
            AdjustKind::BlurStrong => "Blur (strong)",
            AdjustKind::Gaussian => "Gaussian blur",
            AdjustKind::Motion => "Motion blur",
            AdjustKind::Radial => "Radial blur",
            AdjustKind::Sharpen => "Sharpen",
            AdjustKind::SharpenMore => "Sharpen more",
            AdjustKind::LineWidth => "Adjust line width",
            AdjustKind::UnsharpMask => "Unsharp mask",
            AdjustKind::ColorMatch => "Color Match",
            AdjustKind::Mosaic => "Mosaic",
            AdjustKind::PerlinNoise => "Perlin noise",
            AdjustKind::Pinch => "Pinch",
            AdjustKind::Twirl => "Twirl",
            AdjustKind::Ripple => "Ripple",
            AdjustKind::ZigZag => "ZigZag",
            AdjustKind::Polar => "Polar coordinates",
            AdjustKind::Curved => "Curved surface",
            AdjustKind::FishEye => "Fish-eye lens",
            AdjustKind::Wave => "Wave",
            AdjustKind::Geometric => "Geometric distortion",
            AdjustKind::Panorama => "Convert to Panorama",
        }
    }

    /// The dialog's window size, units (its title bar and frame included; measured at 150 %).
    pub fn size(self) -> (f32, f32) {
        let px = |w: f32, h: f32| (w / 1.5, h / 1.5);
        match self {
            AdjustKind::BrightnessContrast => px(488.0, 209.0),
            AdjustKind::HueSaturation => px(728.0, 288.0),
            AdjustKind::Posterize => px(456.0, 159.0),
            AdjustKind::Levels => px(582.0, 446.0),
            AdjustKind::ToneCurve => px(623.0, 554.0),
            AdjustKind::ColourBalance => px(756.0, 429.0),
            AdjustKind::Binarize => px(569.0, 162.0),
            AdjustKind::Gaussian => px(906.0, 159.0),
            AdjustKind::Motion => px(906.0, 296.0),
            AdjustKind::Radial => px(906.0, 216.0),
            AdjustKind::LineWidth => px(906.0, 206.0),
            AdjustKind::GradientMap => px(771.0, 711.0),
            // measured: 570 × 288 px
            AdjustKind::UnsharpMask => px(570.0, 288.0),
            // measured: 729 × 547 px
            AdjustKind::ColorMatch => px(729.0, 547.0),
            // ours (not measured): the size of the filters' dialogs with one number
            AdjustKind::Mosaic => px(906.0, 159.0),
            // ours (not measured): five more rows of 80 px under the first
            AdjustKind::PerlinNoise => px(906.0, 559.0),
            // ours (not measured): a row of 80 px for each number past the first, 44 px a list
            AdjustKind::Polar => px(906.0, 159.0),
            AdjustKind::Pinch | AdjustKind::FishEye => px(906.0, 363.0),
            AdjustKind::Curved => px(906.0, 487.0),
            AdjustKind::Wave => px(906.0, 727.0),
            AdjustKind::Twirl | AdjustKind::Ripple => px(906.0, 443.0),
            AdjustKind::ZigZag | AdjustKind::Panorama => px(906.0, 319.0),
            AdjustKind::Geometric => px(906.0, 239.0),
            _ => px(456.0, 159.0),
        }
    }

    /// Its index among the dialogs (where each was last moved to is kept by it).
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A number setting: its label, range, value at first and the decimals it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub start: f32,
    pub decimals: usize,
}

const fn num(label: &'static str, min: f32, max: f32, start: f32, decimals: usize) -> Number {
    Number { label, min, max, start, decimals }
}

/// A distortion's area radius (% of the selection box's shorter side) and its ellipse's lean.
const RADIUS: Number = num("Radius:", 0.0, 100.0, 50.0, 2);
const SHAPE: Number = num("Shape:", -0.9, 0.9, 0.0, 2);

/// The number settings of each dialog, in order (measured: names, ranges, values at first).
pub fn numbers(kind: AdjustKind) -> &'static [Number] {
    const BC: [Number; 2] = [num("Brightness:", -100.0, 100.0, 0.0, 0), num("Contrast:", -100.0, 100.0, 0.0, 0)];
    const HSL: [Number; 3] = [
        num("Hue:", -180.0, 180.0, 0.0, 0),
        num("Saturation:", -100.0, 100.0, 0.0, 0),
        num("Luminosity(V):", -100.0, 100.0, 0.0, 0),
    ];
    const POSTER: [Number; 1] = [num("Levels(N):", 2.0, 20.0, 8.0, 0)];
    const BIN: [Number; 1] = [num("Threshold(A):", 1.0, 255.0, 127.0, 0)];
    const GAUSS: [Number; 1] = [num("Strength:", 2.0, 200.0, 6.0, 2)];
    const MOTION: [Number; 2] = [num("Strength:", 1.0, 100.0, 10.0, 2), num("Angle(D):", -180.0, 180.0, 0.0, 0)];
    const RADIAL: [Number; 1] = [num("Strength:", 1.0, 20.0, 5.0, 2)];
    const WIDTH: [Number; 1] = [num("Scale(V):", 1.0, 20.0, 2.0, 2)];
    const MAP: [Number; 1] = [num("Position:", 0.0, 100.0, 0.0, 0)];
    // measured: each 0 … 255, 0 at first
    const UNSHARP: [Number; 3] = [
        num("Radius:", 0.0, 255.0, 0.0, 0),
        num("Strength:", 0.0, 255.0, 0.0, 0),
        num("Threshold:", 0.0, 255.0, 0.0, 0),
    ];
    // measured: Intensity 100
    const MATCH: [Number; 1] = [num("Intensity:", 0.0, 100.0, 100.0, 0)];
    // the tiles' side in pixels, its whole part used (two decimals shown, measured)
    const MOSAIC: [Number; 1] = [num("Tile size:", 0.2, 280.0, 14.1, 2)];
    // the widest cells' side in pixels, the swing about the middle grey, how much of it each finer
    // layer keeps, the layers, the clouds moved in pixels
    const PERLIN: [Number; 6] = [
        num("Scale:", 1.0, 500.0, 50.0, 2),
        num("Amplitude:", 0.0, 2.0, 1.0, 2),
        num("Attenuation(R):", 0.0, 1.0, 0.4, 2),
        num("Repetition:", 1.0, 8.0, 4.0, 0),
        num("Offset X:", -1000.0, 1000.0, 0.0, 0),
        num("Offset Y:", -1000.0, 1000.0, 0.0, 0),
    ];
    // the distortions' ranges and values at first as the filters set them up (labels ours)
    // (each with a centre: its radius in % and shape last, for its area)
    const PINCH: [Number; 3] = [num("Strength:", -100.0, 100.0, 50.0, 2), RADIUS, SHAPE];
    const TWIRL: [Number; 4] =
        [num("Twist:", -900.0, 900.0, 90.0, 2), num("Tension:", 0.1, 4.0, 2.0, 2), RADIUS, SHAPE];
    const RIPPLE: [Number; 4] = [
        num("Rotation:", 0.0, 180.0, 5.0, 2),
        num("Waves:", 0.1, 30.0, 5.0, 2),
        num("Radius:", 0.1, 100.0, 50.0, 2),
        SHAPE,
    ];
    const CURVED: [Number; 4] = [
        num("Strength:", -100.0, 100.0, 50.0, 2),
        num("Angle:", -180.0, 180.0, 0.0, 2),
        num("Radius:", 0.1, 100.0, 50.0, 2),
        SHAPE,
    ];
    const FISH_EYE: [Number; 3] = [num("Distortion:", 0.0, 100.0, 50.0, 2), RADIUS, SHAPE];
    // the waves added up, their shortest and longest lengths (% of the box's longer side), least
    // and most heights (% of its shorter side), the share across and down
    const WAVE: [Number; 7] = [
        num("Number of waves:", 1.0, 20.0, 1.0, 0),
        num("Wavelength min:", 0.1, 100.0, 10.0, 2),
        num("Wavelength max:", 0.1, 100.0, 40.0, 2),
        num("Amplitude min:", 0.1, 100.0, 10.0, 2),
        num("Amplitude max:", 0.1, 100.0, 40.0, 2),
        num("Horizontal:", 0.0, 100.0, 100.0, 2),
        num("Vertical:", 0.0, 100.0, 100.0, 2),
    ];
    // the lens's bend (above 0 bulging) and the zoom in %, whole
    const GEOMETRIC: [Number; 2] = [num("Distortion:", -1.0, 1.0, 0.5, 2), num("Scale ratio:", 10.0, 500.0, 200.0, 0)];
    // how far it flattens, the direction in whole degrees and the zoom in %, whole
    const PANORAMA: [Number; 3] = [
        num("Distortion:", 0.0, 100.0, 50.0, 2),
        num("Angle:", -90.0, 90.0, 0.0, 0),
        num("Scale ratio:", 10.0, 500.0, 150.0, 0),
    ];
    const ZIGZAG: [Number; 3] =
        [num("Angle:", 0.0, 180.0, 0.0, 2), num("Wave height:", 0.0, 200.0, 10.0, 2), num("Waves:", 1.0, 20.0, 5.0, 2)];
    match kind {
        AdjustKind::ColorMatch => &MATCH,
        AdjustKind::GradientMap => &MAP,
        AdjustKind::BrightnessContrast => &BC,
        AdjustKind::HueSaturation => &HSL,
        AdjustKind::Posterize => &POSTER,
        AdjustKind::Binarize => &BIN,
        AdjustKind::Gaussian => &GAUSS,
        AdjustKind::Motion => &MOTION,
        AdjustKind::Radial => &RADIAL,
        AdjustKind::LineWidth => &WIDTH,
        AdjustKind::UnsharpMask => &UNSHARP,
        AdjustKind::Mosaic => &MOSAIC,
        AdjustKind::PerlinNoise => &PERLIN,
        AdjustKind::Pinch => &PINCH,
        AdjustKind::Twirl => &TWIRL,
        AdjustKind::Ripple => &RIPPLE,
        AdjustKind::ZigZag => &ZIGZAG,
        AdjustKind::Curved => &CURVED,
        AdjustKind::FishEye => &FISH_EYE,
        AdjustKind::Wave => &WAVE,
        AdjustKind::Geometric => &GEOMETRIC,
        AdjustKind::Panorama => &PANORAMA,
        _ => &[],
    }
}

/// A dialog's lists (beside the channel list): their label and items.
pub(super) fn options(kind: AdjustKind) -> &'static [(&'static str, &'static [&'static str])] {
    const BLUR: [(&str, &[&str]); 2] =
        [("Direction:", &["Both directions", "Forward", "Backward"]), ("Mode(H):", &["Box", "Smooth"])];
    const WIDTH: [(&str, &[&str]); 1] = [("Process:", &["Thicken", "Narrow"])];
    // three methods (the captions ours)
    const POLAR: [(&str, &[&str]); 1] = [("Method:", &["Rectangular to polar", "Polar to rectangular", "Spherize"])];
    const AREA: [(&str, &[&str]); 1] = [("Area:", &["Entire selection", "Specify area"])];
    const CURVED: [(&str, &[&str]); 2] =
        [("Method:", &["Sphere", "Cylinder"]), ("Area:", &["Entire selection", "Specify area"])];
    const WAVE: [(&str, &[&str]); 2] =
        [("Type:", &["Sine", "Triangle", "Square"]), ("Edges:", &["Wrap around", "Repeat edge pixels"])];
    match kind {
        AdjustKind::Motion | AdjustKind::Radial => &BLUR,
        AdjustKind::LineWidth => &WIDTH,
        AdjustKind::Polar => &POLAR,
        AdjustKind::Pinch | AdjustKind::Twirl | AdjustKind::Ripple | AdjustKind::FishEye => &AREA,
        AdjustKind::Curved => &CURVED,
        AdjustKind::Wave => &WAVE,
        _ => &[],
    }
}

/// The check box a dialog has besides Preview, and whether it starts ticked.
pub(super) fn check(kind: AdjustKind) -> Option<(&'static str, bool)> {
    match kind {
        AdjustKind::ColourBalance => Some(("Keep brightness(V)", true)),
        AdjustKind::Binarize => Some(("Leave transparency(U)", false)),
        AdjustKind::LineWidth => Some(("At least 1 pixel(R)", false)),
        AdjustKind::ColorMatch => Some(("Maintain brightness(L)", true)),
        _ => None,
    }
}

/// The channel list of the level correction and the tone curve.
pub const CHANNELS: [&str; 4] = ["RGB", "Red", "Green", "Blue"];
/// The colour balance's ranges and its colour pairs.
pub const RANGES: [&str; 3] = ["Shadow", "Half tone(D)", "Highlight"];
const PAIRS: [(&str, &str); 3] = [("Cyan", "Red"), ("Magenta", "Green"), ("Yellow", "Blue")];

/// Slider ids inside a dialog: the numbers by their index, then these.
pub const WEDGE: u8 = 10;
pub const CURVE: u8 = 20;
/// The gradient map's bar (its nodes dragged, a press between them adding one).
pub const MAP_BAR: u8 = 30;
/// Edit gradient's mixing rate curve graph (its points dragged, a press elsewhere adding one).
pub const MIX_GRAPH: u8 = 31;

/// The most points a mixing rate curve holds (as a tone curve).
pub const MIX_POINTS: usize = 32;

/// The gradient map's sets of our own gradients: each a name and its gradients' names and colours
/// (place, `0xRRGGBB`).
type MapPreset = (&'static str, &'static [(f32, u32)]);
pub const MAP_SETS: [(&str, &[MapPreset]); 2] = [
    (
        "Shades",
        &[
            ("Ember", &[(0.0, 0x2A0B0B), (0.55, 0xB8452E), (1.0, 0xFFE9C8)]),
            ("Moss", &[(0.0, 0x10220F), (0.55, 0x6E9A3A), (1.0, 0xF2F7C9)]),
            ("Tide", &[(0.0, 0x0B1730), (0.55, 0x2F8C9A), (1.0, 0xE6FBFF)]),
            ("Plum", &[(0.0, 0x1E0F2E), (0.55, 0x8A4FA8), (1.0, 0xFBE6FF)]),
            ("Sepia", &[(0.0, 0x24170D), (0.55, 0x9C7350), (1.0, 0xFFF4E0)]),
            ("Slate", &[(0.0, 0x111418), (0.55, 0x66727F), (1.0, 0xF4F7FA)]),
        ],
    ),
    (
        "Glows",
        &[
            ("Sunrise", &[(0.0, 0x301040), (0.4, 0xE0505A), (0.75, 0xFFB347), (1.0, 0xFFF6D8)]),
            ("Night sky", &[(0.0, 0x05071A), (0.5, 0x23407A), (1.0, 0x9FD3FF)]),
            ("Neon", &[(0.0, 0x0A0014), (0.5, 0xFF2E9A), (1.0, 0x5CF2FF)]),
            ("Fire", &[(0.0, 0x000000), (0.35, 0x8A0E00), (0.7, 0xFF8A00), (1.0, 0xFFFFC0)]),
        ],
    ),
];

/// An open correction or filter dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct AdjustDialog {
    pub kind: AdjustKind,
    pub values: Vec<f32>,
    pub preview: bool,
    /// The dialog's own check box (see [`check`]).
    pub check: bool,
    /// The level correction's and tone curve's channel (0 all).
    pub channel: usize,
    pub levels: [Levels; 4],
    pub curves: [Curve; 4],
    /// The colour balance's range (0 shadow, 1 half tone, 2 highlight) and each range's levels.
    pub range: usize,
    pub balance: [[f32; 3]; 3],
    /// The lists' choices (the gradient map's third: its set of gradients).
    pub options: [usize; 3],
    /// The gradient map's gradient, its node worked on and what each node's colour is (0 the
    /// main drawing colour, 1 the sub, 2 a colour of its own).
    pub map: GradientMap,
    pub node: usize,
    pub node_kinds: Vec<u8>,
    /// The layer's histogram as it was (the level correction's).
    pub histogram: Option<Arc<[[u32; 256]; 4]>>,
    /// The tone curve's point being dragged.
    pub grab: Option<usize>,
    /// Moved this far from where it opens (by its title bar).
    pub at: (f32, f32),
    /// Color Match's source pictures and what they and the layer come to (the chosen source is
    /// `options[0]`).
    pub sources: Option<Arc<MatchSources>>,
    /// The gradient tool's nodes, when the dialog is its Edit gradient (opened from its bar's
    /// Advanced Settings...): the map and node kinds then only show them.
    pub tool: Option<Box<ToolGradient>>,
    /// The gradient map's eyedropper on: the next press outside the dialog gives the node worked
    /// on the colour there.
    pub dropper: bool,
    /// The radial blur's centre on the canvas (canvas pixels; the canvas's middle when none):
    /// a press outside the dialog sets it.
    pub centre: Option<(f32, f32)>,
    /// The wave filter's seed (0..32767), drawn again by Regenerate.
    pub seed: u32,
}

/// The gradient tool's settings worked on in Edit gradient, and the drawing colours its nodes
/// show.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolGradient {
    pub g: GradientTool,
    pub main: Rgba,
    pub sub: Rgba,
}

/// Color Match's source pictures, each with what its colours come to, and the layer's.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchSources {
    pub pictures: Vec<craftstudiopaint_engine::colormatch::Picture>,
    pub stats: Vec<Option<craftstudiopaint_engine::colormatch::Stats>>,
    pub layer: Option<craftstudiopaint_engine::colormatch::Stats>,
}

impl MatchSources {
    pub fn new(
        pictures: Vec<craftstudiopaint_engine::colormatch::Picture>,
        layer: Option<craftstudiopaint_engine::colormatch::Stats>,
    ) -> MatchSources {
        let stats = pictures.iter().map(|p| craftstudiopaint_engine::colormatch::stats(&p.rgb)).collect();
        MatchSources { pictures, stats, layer }
    }
}

/// Color Match's grid of sources (measured at 150 %: three across in a 539 × 331 px box, cells
/// 175 × 105 px, pictures 128 × 85 px), units.
pub const MATCH_GRID: (f32, f32, f32, f32) = (17.0 / 1.5, 156.0 / 1.5, 539.0 / 1.5, 331.0 / 1.5);
pub const MATCH_CELL: (f32, f32) = (175.0 / 1.5, 105.0 / 1.5);
pub const MATCH_PICTURE: (f32, f32) = (128.0 / 1.5, 85.0 / 1.5);

impl AdjustDialog {
    pub fn new(kind: AdjustKind, at: (f32, f32), histogram: Option<[[u32; 256]; 4]>) -> AdjustDialog {
        AdjustDialog {
            kind,
            values: numbers(kind).iter().map(|n| n.start).collect(),
            preview: true,
            check: check(kind).is_some_and(|c| c.1),
            channel: 0,
            levels: [Levels::default(); 4],
            curves: [Curve::default(), Curve::default(), Curve::default(), Curve::default()],
            range: 1,
            balance: [[0.0; 3]; 3],
            options: [0, 0, 0],
            map: GradientMap::default(),
            node: 0,
            node_kinds: vec![2, 2],
            histogram: histogram.map(Arc::new),
            grab: None,
            at,
            sources: None,
            tool: None,
            dropper: false,
            centre: None,
            seed: 0,
        }
    }

    /// Edit gradient on the gradient tool's settings `g`, its nodes in `main` and `sub`.
    pub fn for_tool(g: GradientTool, main: Rgba, sub: Rgba) -> AdjustDialog {
        let mut d = AdjustDialog::new(AdjustKind::GradientMap, (0.0, 0.0), None);
        d.tool = Some(Box::new(ToolGradient { g, main, sub }));
        d.sync_tool();
        d
    }

    /// The dialog's title.
    pub fn title(&self) -> &'static str {
        if self.tool.is_some() { "Edit gradient" } else { self.kind.title() }
    }

    /// The map, node kinds and node worked on shown from the gradient tool's nodes (Edit
    /// gradient).
    fn sync_tool(&mut self) {
        let Some(t) = self.tool.as_deref() else { return };
        let bytes = |c: Rgba| {
            let h = c.rgb_hex();
            [(h >> 16) as u8, (h >> 8) as u8, h as u8]
        };
        self.map.stops = t.g.nodes.iter().map(|n| (n.at, bytes(n.resolve(t.main, t.sub)))).collect();
        self.map.curves = t.g.nodes.iter().map(|n| n.curve.clone()).collect();
        self.node_kinds =
            t.g.nodes
                .iter()
                .map(|n| match n.colour {
                    NodeColour::Main => 0,
                    NodeColour::Sub => 1,
                    NodeColour::Own(_) => 2,
                })
                .collect();
        self.node = t.g.node;
        self.map.mix = t.g.mix;
        self.map.correction = t.g.correction;
    }

    /// The gradient tool's node worked on, in Edit gradient.
    fn tool_node(&self) -> Option<&GradientNode> {
        let t = self.tool.as_deref()?;
        t.g.nodes.get(t.g.node)
    }

    /// Whether the node worked on can take a mixing rate curve: all but the last node (it starts no
    /// stretch), the gradient tool's and the gradient map's own.
    pub fn mix_curve_live(&self) -> bool {
        match self.tool.as_deref() {
            Some(t) => t.g.node + 1 < t.g.nodes.len(),
            None => self.kind == AdjustKind::GradientMap && self.node + 1 < self.map.stops.len(),
        }
    }

    /// The node worked on's mixing rate curve's points when ticked.
    pub fn mix_curve(&self) -> Option<&[(f32, f32)]> {
        match self.tool.as_deref() {
            Some(_) => self.tool_node().and_then(|n| n.curve.as_ref()).map(|c| c.points()),
            None => self.map.curve(self.node).map(|c| c.points()),
        }
    }

    /// The node worked on's curve slot: the gradient tool's node's or the map's stop's.
    fn curve_slot(&mut self) -> Option<&mut Option<EngineCurve>> {
        match self.tool.as_deref_mut() {
            Some(t) => t.g.nodes.get_mut(t.g.node).map(|n| &mut n.curve),
            None => {
                self.map.curves.resize(self.map.stops.len(), None);
                self.map.curves.get_mut(self.node)
            }
        }
    }

    /// Mixing rate curve ticked or unticked on the node worked on: ticked it starts as the
    /// standard curve.
    pub fn toggle_mix_curve(&mut self) {
        if !self.mix_curve_live() {
            return;
        }
        if let Some(c) = self.curve_slot() {
            *c = match c {
                Some(_) => None,
                None => Some(EngineCurve::new(&craftstudiopaint_engine::fills::MIX_CURVE)),
            };
        }
    }

    /// The node worked on's mixing rate curve pressed or dragged at (`x`, `y`) of its graph
    /// (0..1, up): a point near the first press taken, else one added there; the point then
    /// follows, kept between its neighbours, the two ends at their sides.
    fn mix_curve_drag(&mut self, x: f32, y: f32) {
        let grab = self.grab;
        let Some(slot) = self.curve_slot() else { return };
        let Some(c) = slot.as_ref() else { return };
        let mut pts = c.points().to_vec();
        let Some(i) = drag_point(&mut pts, grab, x, y) else { return };
        *slot = Some(EngineCurve::new(&pts));
        self.grab = Some(i);
    }

    /// The dialog opened again on a correction layer's settings (a double press on it).
    pub fn from_correction(c: &Correction, at: (f32, f32)) -> AdjustDialog {
        let kind = match c {
            Correction::BrightnessContrast { .. } => AdjustKind::BrightnessContrast,
            Correction::HueSaturation { .. } => AdjustKind::HueSaturation,
            Correction::Posterize { .. } => AdjustKind::Posterize,
            Correction::Reverse => AdjustKind::Reverse,
            Correction::Levels(_) => AdjustKind::Levels,
            Correction::ToneCurve(_) => AdjustKind::ToneCurve,
            Correction::ColourBalance { .. } => AdjustKind::ColourBalance,
            Correction::Binarize { .. } => AdjustKind::Binarize,
            Correction::GradientMap(_) => AdjustKind::GradientMap,
            Correction::ColorMatch(_) => AdjustKind::ColorMatch,
        };
        let mut d = AdjustDialog::new(kind, at, None);
        match c {
            Correction::BrightnessContrast { brightness, contrast } => d.values = vec![*brightness, *contrast],
            Correction::HueSaturation { hue, saturation, luminosity } => {
                d.values = vec![*hue, *saturation, *luminosity];
            }
            Correction::Posterize { levels } => d.values = vec![*levels as f32],
            Correction::Levels(l) => d.levels = *l,
            Correction::ToneCurve(c) => d.curves = c.clone(),
            Correction::ColourBalance { levels, keep } => {
                d.balance = *levels;
                d.check = *keep;
            }
            Correction::Binarize { threshold, keep_alpha } => {
                d.values = vec![*threshold as f32];
                d.check = *keep_alpha;
            }
            Correction::GradientMap(m) => {
                d.map = m.clone();
                d.node_kinds = vec![2; m.stops.len()];
            }
            Correction::Reverse | Correction::ColorMatch(_) => {}
        }
        d
    }

    /// Color Match's page (measured): Source with Image chosen (Gradient greyed: not built),
    /// Intensity's slider with its value, Maintain brightness, the grid of source pictures (the
    /// chosen one's cell lit) with the add and delete buttons under it.
    fn draw_match(&self, out: &mut Out, r: R, slider_right: f32, th: &Theme, field: Option<FieldId>) {
        let top = r.y + 30.0;
        out.text(R::new(r.x + 10.7, top + 5.0, 70.0, 20.0), "Source:", TEXT, th.text, Align::Left);
        let seg = R::new(r.x + 91.3, top + 5.0, slider_right - r.x - 91.3, 29.3);
        let (img, grad) = seg.split_left(seg.w / 2.0);
        out.rect(img, th.chosen);
        out.text(R::new(img.x + 2.0, img.y, img.w, img.h), "Image", TEXT, th.text, Align::Left);
        out.rect(grad, th.field);
        out.text(R::new(grad.x + 2.0, grad.y, grad.w, grad.h), "Gradient", TEXT, th.text_disabled, Align::Left);
        // Intensity: the slider, its value with spin arrows, then the check box
        let y = top + 44.0;
        out.text(R::new(r.x + 10.7, y, 70.0, 20.0), "Intensity:", TEXT, th.text, Align::Left);
        let track = R::new(r.x + 96.7, y + 5.0, 90.0, 10.0);
        let n = numbers(self.kind).first().copied();
        let t = n.map_or(1.0, |n| (self.value(0) - n.min) / (n.max - n.min).max(1e-3));
        slider(out, track, t, 0, th);
        value_field(
            out,
            R::new(track.right() + 6.0, y - 2.0, 34.0, 22.0),
            self.field(0),
            FieldId::Adjust(0),
            field,
            th,
        );
        spin(out, R::new(track.right() + 41.0, y - 2.0, 12.0, 22.0), 0, th);
        if let Some((label, _)) = check(self.kind) {
            checkbox(out, r.x + 247.3, y + 1.0, self.check, label, ToggleId::AdjustCheck, th);
        }
        // the grid of pictures
        let (gx, gy, gw, gh) = MATCH_GRID;
        let grid = R::new(r.x + gx, r.y + gy, gw, gh);
        out.rect(grid, th.list);
        let Some(s) = self.sources.as_ref() else { return };
        let (cw, ch) = MATCH_CELL;
        let (pw, ph) = MATCH_PICTURE;
        out.clip(grid);
        for (i, p) in s.pictures.iter().enumerate() {
            let cell =
                R::new(grid.x + 2.0 + (i % 3) as f32 * cw, grid.y + 1.0 + (i / 3) as f32 * ch, cw - 2.0, ch - 2.0);
            if cell.y > grid.bottom() {
                break;
            }
            if i == self.options[0] {
                out.rect(cell, th.chosen);
            }
            let pic = R::new(cell.x + (cell.w - pw) / 2.0, cell.y + (cell.h - ph) / 2.0, pw, ph);
            // the picture in 16 × 12 blocks of its colours
            let (bx, by) = (16u32, 12u32);
            for yy in 0..by {
                for xx in 0..bx {
                    let sx = (xx * p.width / bx + p.width / (2 * bx)).min(p.width.saturating_sub(1));
                    let sy = (yy * p.height / by + p.height / (2 * by)).min(p.height.saturating_sub(1));
                    let c = p.rgb.get((sy * p.width + sx) as usize).copied().unwrap_or([0; 3]);
                    let rgb = u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]);
                    let block = R::new(
                        pic.x + xx as f32 * pic.w / bx as f32,
                        pic.y + yy as f32 * pic.h / by as f32,
                        pic.w / bx as f32 + 0.3,
                        pic.h / by as f32 + 0.3,
                    );
                    out.rect(block, rgb);
                }
            }
            out.hit(cell, Hit::Act(Action::MatchSource(i as u8)));
        }
        out.unclip();
        // under the grid: add a picture from a file, delete the chosen one
        let foot = grid.bottom() + 6.0;
        let add = R::new(grid.right() - 48.0, foot, 20.0, 20.0);
        let del = R::new(grid.right() - 22.0, foot, 20.0, 20.0);
        out.icon(add, Icon::Open, 16.0, th.icon);
        out.hit(add, Hit::Act(Action::MatchAdd));
        out.icon(del, Icon::Delete, 16.0, th.icon);
        out.hit(del, Hit::Act(Action::MatchDelete));
    }

    /// The gradient map's node `i`'s place and colour.
    fn map_stop(&self) -> Option<(f32, [u8; 3])> {
        self.map.stops.get(self.node).copied()
    }

    /// The next (or the previous) node worked on.
    pub fn map_next(&mut self, next: bool) {
        if let Some(t) = self.tool.as_deref_mut() {
            let n = t.g.nodes.len().max(1);
            t.g.node = if next { (t.g.node + 1).min(n - 1) } else { t.g.node.saturating_sub(1) };
            return self.sync_tool();
        }
        let n = self.map.stops.len();
        if n > 0 {
            self.node = if next { (self.node + 1).min(n - 1) } else { self.node.saturating_sub(1) };
        }
    }

    /// The gradient turned end for end.
    pub fn map_flip(&mut self) {
        if let Some(t) = self.tool.as_deref_mut() {
            t.g.flip();
            return self.sync_tool();
        }
        self.map.flip();
        self.node_kinds.reverse();
        self.node = self.map.stops.len().saturating_sub(1).saturating_sub(self.node);
    }

    /// The node worked on taken away (two stay at least).
    pub fn map_delete(&mut self) {
        if let Some(t) = self.tool.as_deref_mut() {
            t.g.delete_node(t.g.node);
            return self.sync_tool();
        }
        if self.map.stops.len() > 2 && self.node < self.map.stops.len() {
            self.map.stops.remove(self.node);
            if self.node < self.map.curves.len() {
                self.map.curves.remove(self.node);
            }
            if self.node < self.node_kinds.len() {
                self.node_kinds.remove(self.node);
            }
            self.node = self.node.min(self.map.stops.len() - 1);
        }
    }

    /// Gradient `i` of the set shown taken.
    pub fn map_preset(&mut self, i: usize) {
        let set = MAP_SETS.get(self.options[2]).map_or(&[][..], |s| s.1);
        let Some((_, stops)) = set.get(i) else { return };
        if let Some(t) = self.tool.as_deref_mut() {
            // the gradient's own colours, solid
            let colour = |c: u32| {
                let [r, g, b] = rgb(c);
                Rgba::new(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 1.0)
            };
            t.g.nodes = stops.iter().map(|(at, c)| GradientNode::new(*at, 1.0, NodeColour::Own(colour(*c)))).collect();
            t.g.node = 0;
            return self.sync_tool();
        }
        let (mix, correction) = (self.map.mix, self.map.correction);
        self.map = GradientMap::new(stops.iter().map(|(at, c)| (*at, rgb(*c))).collect());
        self.map.mix = mix;
        self.map.correction = correction;
        self.node_kinds = vec![2; self.map.stops.len()];
        self.node = 0;
    }

    /// Whether the node worked on has a colour of its own (Specified color): its swatch and
    /// eyedropper are live only then.
    pub fn own_colour(&self) -> bool {
        self.node_kinds.get(self.node).copied().unwrap_or(2) == 2
    }

    /// The colour the node worked on shows, `0xRRGGBB`.
    pub fn map_shown(&self) -> u32 {
        self.map_stop().map_or(0, |(_, c)| u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]))
    }

    /// The node worked on takes `hex` as a colour of its own (Specified color: from the colour
    /// settings dialog or the eyedropper).
    pub fn map_specify(&mut self, hex: u32) {
        if let Some(t) = self.tool.as_deref_mut() {
            if let Some(n) = t.g.nodes.get_mut(t.g.node) {
                n.colour = NodeColour::Own(Rgba::from_rgb_hex(hex & 0xFF_FFFF));
            }
            return self.sync_tool();
        }
        if let Some(s) = self.map.stops.get_mut(self.node) {
            s.1 = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8];
        }
        if let Some(k) = self.node_kinds.get_mut(self.node) {
            *k = 2;
        }
    }

    /// The node worked on takes colour `c`, being of `kind` (main, sub, its own: Specified color
    /// keeps the colour it shows, `c` left unused).
    pub fn map_colour(&mut self, kind: u8, c: [u8; 3]) {
        if let Some(t) = self.tool.as_deref_mut() {
            // Specified color keeps the colour the node shows
            if let Some(n) = t.g.nodes.get_mut(t.g.node) {
                n.colour = match kind {
                    0 => NodeColour::Main,
                    1 => NodeColour::Sub,
                    _ => NodeColour::Own(n.resolve(t.main, t.sub)),
                };
            }
            return self.sync_tool();
        }
        if let Some(s) = self.map.stops.get_mut(self.node)
            && kind < 2
        {
            s.1 = c;
        }
        if let Some(k) = self.node_kinds.get_mut(self.node) {
            *k = kind.min(2);
        }
    }

    /// The gradient tool's node being dragged, pulled well under the bar: taken away (two stay),
    /// the drag then holding nothing.
    pub fn map_drop(&mut self) {
        if let (Some(t), Some(i)) = (self.tool.as_deref_mut(), self.grab)
            && i < t.g.nodes.len()
            && t.g.delete_node(i)
        {
            self.grab = Some(usize::MAX);
            self.sync_tool();
        }
    }

    /// The node near share `t` of the bar (or a new one there, its colour the gradient's there):
    /// its index.
    fn map_grab(&mut self, t: f32) -> usize {
        let near = self
            .map
            .stops
            .iter()
            .enumerate()
            .map(|(i, s)| (i, (s.0 - t).abs()))
            .filter(|(_, d)| *d < 0.02)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        if let Some(i) = near {
            return i;
        }
        let c = self.map.colour_at(t).map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
        let at = self.map.stops.iter().position(|s| s.0 > t).unwrap_or(self.map.stops.len());
        self.map.stops.insert(at, (t, c));
        self.map.curves.resize(self.map.stops.len() - 1, None);
        self.map.curves.insert(at, None);
        self.node_kinds.insert(at.min(self.node_kinds.len()), 2);
        at
    }

    fn value(&self, i: usize) -> f32 {
        self.values.get(i).copied().unwrap_or(0.0)
    }

    /// What the dialog's settings change.
    pub fn change(&self) -> Change {
        let v = |i| self.value(i);
        // a distortion's area: its radius and shape from number `r`, which from list `list`
        let area = |r: usize, list: usize| Area {
            centre: self.centre,
            specify: self.options.get(list) == Some(&1),
            radius: v(r),
            shape: v(r + 1),
        };
        match self.kind {
            AdjustKind::BrightnessContrast => {
                Change::Correction(Correction::BrightnessContrast { brightness: v(0), contrast: v(1) })
            }
            AdjustKind::HueSaturation => {
                Change::Correction(Correction::HueSaturation { hue: v(0), saturation: v(1), luminosity: v(2) })
            }
            AdjustKind::Posterize => Change::Correction(Correction::Posterize { levels: v(0).round() as u32 }),
            AdjustKind::Reverse => Change::Correction(Correction::Reverse),
            AdjustKind::Levels => Change::Correction(Correction::Levels(self.levels)),
            AdjustKind::ToneCurve => Change::Correction(Correction::ToneCurve(self.curves.clone())),
            AdjustKind::ColourBalance => {
                Change::Correction(Correction::ColourBalance { levels: self.balance, keep: self.check })
            }
            AdjustKind::Binarize => {
                Change::Correction(Correction::Binarize { threshold: v(0).round() as u32, keep_alpha: self.check })
            }
            AdjustKind::GradientMap => Change::Correction(Correction::GradientMap(self.map.clone())),
            AdjustKind::ColorMatch => {
                let s = self.sources.as_ref();
                let to = s.and_then(|s| s.stats.get(self.options[0]).cloned().flatten());
                match (s.and_then(|s| s.layer.as_ref()), to) {
                    (Some(from), Some(to)) => Change::Correction(Correction::ColorMatch(
                        craftstudiopaint_engine::colormatch::ColorMatch::new(from, &to, self.check, v(0)),
                    )),
                    // nothing to match (a clear layer, no source): as it is
                    _ => Change::Correction(Correction::Levels([Levels::default(); 4])),
                }
            }
            AdjustKind::Blur => Change::Filter(Filter::Blur),
            AdjustKind::BlurStrong => Change::Filter(Filter::BlurStrong),
            AdjustKind::Gaussian => Change::Filter(Filter::Gaussian { strength: v(0) }),
            AdjustKind::Motion => Change::Filter(Filter::Motion {
                strength: v(0),
                angle: v(1),
                direction: direction(self.options[0]),
                smooth: self.options[1] == 1,
            }),
            AdjustKind::Radial => Change::Filter(Filter::Radial {
                strength: v(0),
                direction: direction(self.options[0]),
                smooth: self.options[1] == 1,
                centre: self.centre,
            }),
            AdjustKind::Sharpen => Change::Filter(Filter::Sharpen),
            AdjustKind::SharpenMore => Change::Filter(Filter::SharpenMore),
            AdjustKind::LineWidth => Change::Filter(Filter::LineWidth {
                thicken: self.options[0] == 0,
                scale: v(0),
                at_least_one: self.check,
            }),
            AdjustKind::UnsharpMask => {
                Change::Filter(Filter::Unsharp { radius: v(0), strength: v(1), threshold: v(2) })
            }
            AdjustKind::Mosaic => Change::Filter(Filter::Mosaic { size: v(0) }),
            AdjustKind::PerlinNoise => Change::Filter(Filter::Perlin {
                scale: v(0),
                amplitude: v(1),
                attenuation: v(2),
                repeat: v(3),
                offset: (v(4), v(5)),
            }),
            AdjustKind::Pinch => {
                Change::Filter(Filter::Distort(Distortion::Pinch { strength: v(0), area: area(1, 0) }))
            }
            AdjustKind::Twirl => {
                Change::Filter(Filter::Distort(Distortion::Twirl { twist: v(0), tension: v(1), area: area(2, 0) }))
            }
            AdjustKind::Ripple => {
                Change::Filter(Filter::Distort(Distortion::Ripple { rotation: v(0), waves: v(1), area: area(2, 0) }))
            }
            AdjustKind::ZigZag => {
                Change::Filter(Filter::Distort(Distortion::ZigZag { angle: v(0), height: v(1), waves: v(2) }))
            }
            AdjustKind::Polar => Change::Filter(Filter::Distort(Distortion::Polar { method: self.options[0] })),
            AdjustKind::Curved => Change::Filter(Filter::Distort(Distortion::Curved {
                strength: v(0),
                cylinder: self.options[0] == 1,
                angle: v(1),
                area: area(2, 1),
            })),
            AdjustKind::FishEye => {
                Change::Filter(Filter::Distort(Distortion::FishEye { distortion: v(0), area: area(1, 0) }))
            }
            AdjustKind::Wave => Change::Filter(Filter::Distort(Distortion::Wave(Waves {
                shape: self.options[0],
                count: v(0),
                length: (v(1), v(2)),
                height: (v(3), v(4)),
                ratio: (v(5), v(6)),
                repeat_edge: self.options[1] == 1,
                seed: self.seed,
            }))),
            AdjustKind::Geometric => Change::Filter(Filter::Distort(Distortion::Geometric {
                distortion: v(0),
                scale: v(1),
                centre: self.centre,
            })),
            AdjustKind::Panorama => Change::Filter(Filter::Distort(Distortion::Panorama {
                distortion: v(0),
                angle: v(1),
                scale: v(2),
                centre: self.centre,
            })),
        }
    }

    /// Number `i` (or, in the colour balance, the range's level `i`) set, kept in its range.
    pub fn set(&mut self, i: usize, v: f32) {
        if !v.is_finite() {
            return;
        }
        if let Some(t) = self.tool.as_deref_mut() {
            // the node's place (kept between its neighbours) or its opacity, percent
            let k = t.g.node;
            if i == 0 {
                t.g.move_node(k, v.round() / 100.0);
            } else if let Some(n) = t.g.nodes.get_mut(k) {
                n.opacity = (v.round() / 100.0).clamp(0.0, 1.0);
            }
            return self.sync_tool();
        }
        if self.kind == AdjustKind::GradientMap {
            // the node's place, percent, kept between its neighbours
            let n = self.node;
            let lo = n.checked_sub(1).and_then(|j| self.map.stops.get(j)).map_or(0.0, |s| s.0);
            let hi = self.map.stops.get(n + 1).map_or(1.0, |s| s.0);
            if let Some(s) = self.map.stops.get_mut(n) {
                s.0 = (v.round() / 100.0).clamp(lo, hi);
            }
            return;
        }
        if self.kind == AdjustKind::ColourBalance {
            if let Some(l) = self.balance.get_mut(self.range).and_then(|b| b.get_mut(i)) {
                *l = v.round().clamp(-100.0, 100.0);
            }
            return;
        }
        let Some(n) = numbers(self.kind).get(i) else { return };
        let scale = 10f32.powi(n.decimals as i32);
        if let Some(x) = self.values.get_mut(i) {
            *x = ((v * scale).round() / scale).clamp(n.min, n.max);
        }
    }

    /// Number `i`'s value as its field shows it.
    pub fn field(&self, i: usize) -> String {
        if let (Some(t), 1) = (self.tool.as_deref(), i) {
            return format!("{:.0}", t.g.nodes.get(t.g.node).map_or(0.0, |n| n.opacity * 100.0));
        }
        if self.kind == AdjustKind::GradientMap {
            return format!("{:.0}", self.map_stop().map_or(0.0, |s| s.0 * 100.0));
        }
        if self.kind == AdjustKind::ColourBalance {
            let v = self.balance.get(self.range).and_then(|b| b.get(i)).copied().unwrap_or(0.0);
            return format!("{v:.0}");
        }
        let d = numbers(self.kind).get(i).map_or(0, |n| n.decimals);
        format!("{:.*}", d, self.value(i))
    }

    /// A step of the spin arrows on number `i`.
    pub fn spin(&mut self, i: usize, up: bool) {
        let sign = if up { 1.0 } else { -1.0 };
        if self.kind == AdjustKind::ColourBalance {
            let now = self.balance.get(self.range).and_then(|b| b.get(i)).copied().unwrap_or(0.0);
            self.set(i, now + sign);
            return;
        }
        if self.kind == AdjustKind::GradientMap {
            let now = self.map_stop().map_or(0.0, |s| s.0 * 100.0);
            self.set(i, now + sign);
            return;
        }
        // a whole step, also on the two-decimal numbers
        self.set(i, self.value(i) + sign);
    }

    /// Slider `id` dragged to `t` (0..1 along its track; for the tone curve, `t` and `u` the graph's
    /// across and up, 0..1).
    pub fn slide(&mut self, id: u8, t: f32, u: f32) {
        if id == MIX_GRAPH {
            return self.mix_curve_drag(t, u);
        }
        if id == MAP_BAR
            && let Some(tg) = self.tool.as_deref_mut()
        {
            match self.grab {
                None => self.grab = Some(tg.g.grab_node(t, 0.02, tg.main, tg.sub)),
                Some(i) if i < tg.g.nodes.len() => tg.g.move_node(i, t),
                Some(_) => {}
            }
            return self.sync_tool();
        }
        if id == MAP_BAR {
            let i = match self.grab {
                Some(i) => i,
                None => {
                    let i = self.map_grab(t);
                    self.grab = Some(i);
                    self.node = i;
                    i
                }
            };
            self.node = i;
            self.set(0, t * 100.0);
            return;
        }
        if id == CURVE {
            let (x, y) = (t * 255.0, u * 255.0);
            let Some(curve) = self.curves.get_mut(self.channel) else { return };
            let i = match self.grab {
                Some(i) => i,
                None => {
                    // a point near the press is taken, else one is added there (none on a full
                    // curve: the press does nothing)
                    let near = curve.points.iter().position(|p| (p.0 - x).abs() < 8.0 && (p.1 - y).abs() < 12.0);
                    let Some(i) = near.or_else(|| curve.add(x, y)) else { return };
                    self.grab = Some(i);
                    i
                }
            };
            curve.move_point(i, x, y);
            return;
        }
        if id >= WEDGE {
            let level = (t * 255.0).clamp(0.0, 255.0);
            let Some(l) = self.levels.get_mut(self.channel) else { return };
            match id - WEDGE {
                0 => l.shadow = level.min(l.highlight - 2.0),
                1 => {
                    let span = (l.highlight - l.shadow).max(1.0);
                    l.middle = ((level - l.shadow) / span).clamp(0.01, 0.99);
                }
                2 => l.highlight = level.max(l.shadow + 2.0),
                3 => l.out_low = level,
                _ => l.out_high = level,
            }
            return;
        }
        let i = usize::from(id);
        let (min, max) = if self.kind == AdjustKind::ColourBalance {
            (-100.0, 100.0)
        } else {
            numbers(self.kind).get(i).map_or((0.0, 1.0), |n| (n.min, n.max))
        };
        self.set(i, min + t.clamp(0.0, 1.0) * (max - min));
    }

    pub fn toggle(&mut self, id: ToggleId) {
        match id {
            ToggleId::AdjustPreview => self.preview = !self.preview,
            // Edit gradient's and the gradient map's one check: the node's mixing rate curve
            ToggleId::AdjustCheck if self.tool.is_some() || self.kind == AdjustKind::GradientMap => {
                self.toggle_mix_curve()
            }
            ToggleId::AdjustCheck => self.check = !self.check,
            ToggleId::AdjustRange(r) => self.range = usize::from(r).min(2),
            _ => {}
        }
    }

    pub fn choices(&self, id: ChoiceId) -> (Vec<String>, Option<usize>) {
        let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        match id {
            ChoiceId::AdjustList(0) if self.kind == AdjustKind::GradientMap => {
                (names(&gradmap::MIX_MODES), Some(usize::from(self.map.mix)))
            }
            ChoiceId::AdjustList(1) if self.kind == AdjustKind::GradientMap => {
                (names(&gradmap::CORRECTIONS), Some(usize::from(self.map.correction)))
            }
            ChoiceId::AdjustList(2) if self.kind == AdjustKind::GradientMap => {
                (MAP_SETS.iter().map(|s| s.0.to_owned()).collect(), Some(self.options[2]))
            }
            ChoiceId::AdjustList(0) if matches!(self.kind, AdjustKind::Levels | AdjustKind::ToneCurve) => {
                (CHANNELS.iter().map(|s| (*s).to_owned()).collect(), Some(self.channel))
            }
            ChoiceId::AdjustList(i) => {
                let list = options(self.kind).get(usize::from(i)).map_or(&[][..], |o| o.1);
                (list.iter().map(|s| (*s).to_owned()).collect(), self.options.get(usize::from(i)).copied())
            }
            _ => (Vec::new(), None),
        }
    }

    pub fn choose(&mut self, id: ChoiceId, i: usize) {
        if let ChoiceId::AdjustList(n) = id {
            if self.kind == AdjustKind::GradientMap {
                match n {
                    0 => self.map.mix = i.min(3) as u8,
                    1 => self.map.correction = i.min(4) as u8,
                    _ => self.options[2] = i.min(MAP_SETS.len() - 1),
                }
                if let Some(t) = self.tool.as_deref_mut() {
                    (t.g.mix, t.g.correction) = (self.map.mix, self.map.correction);
                }
            } else if matches!(self.kind, AdjustKind::Levels | AdjustKind::ToneCurve) && n == 0 {
                self.channel = i.min(3);
            } else if let Some(o) = self.options.get_mut(usize::from(n)) {
                *o = i;
            }
        }
    }

    /// The tone curve back to straight (all channels); the wave filter's waves drawn again (a
    /// new seed, the next of a fixed run of them).
    pub fn reset(&mut self) {
        if self.kind == AdjustKind::Wave {
            self.seed = ((self.seed + 1).wrapping_mul(214_013).wrapping_add(2_531_011) >> 16) & 32767;
            return;
        }
        self.curves = [Curve::default(), Curve::default(), Curve::default(), Curve::default()];
        self.grab = None;
    }

    /// The window's rectangle: centred on `area` (the app's window) half a title bar above its
    /// middle, as the other dialogs (measured: the brightness and contrast dialog's top 623 px down
    /// a 1492 px window at 150 %), then moved by `at`.
    pub fn rect(&self, area: R, lift: f32) -> R {
        let (w, h) = self.kind.size();
        let r = area.centred(w, h);
        R::new(r.x + self.at.0, (r.y - lift).max(area.y) + self.at.1, w, h)
    }

    /// Moved back where all of it lies in `area` (a phone's, ours: the dialog may have been moved with the
    /// phone held the other way).
    pub fn keep_in(&mut self, area: R, lift: f32) {
        let r = self.rect(area, lift);
        let x = r.x.min(area.right() - r.w).max(area.x);
        let y = r.y.min(area.bottom() - r.h).max(area.y);
        self.at = (self.at.0 + x - r.x, self.at.1 + y - r.y);
    }

    /// The tone curve's graph inside window `r`.
    pub fn graph(r: R) -> R {
        R::new(r.x + 94.0 / 1.5, r.y + 98.0 / 1.5, 371.0 / 1.5, 414.0 / 1.5)
    }

    /// The level correction's histogram and the wedges' track inside window `r`.
    pub fn histogram_track(r: R) -> R {
        R::new(r.x + 34.0 / 1.5, r.y + 122.0 / 1.5, 380.0 / 1.5, 190.0 / 1.5)
    }

    /// Draws the dialog over `area` (everything else held), placed in it (see [`AdjustDialog::rect`]).
    pub fn draw(&self, out: &mut Out, area: R, lift: f32, th: &Theme, field: Option<FieldId>) {
        // with the gradient map's eyedropper on, a press outside the dialog takes the colour
        // there; the radial blur's sets its centre
        out.hit(area, if self.dropper || self.kind.takes_centre() { Hit::PickScreen } else { Hit::Block });
        let r = self.rect(area, lift);
        out.hit(r, Hit::Block);
        out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
        out.rect(r, th.header);
        let (title, _) = r.split_top(24.0);
        out.system_words(title, self.title(), TEXT, th.text_dim, Align::Centre);
        out.hit(title, Hit::DialogMove);
        let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
        out.icon(close, Icon::Close, 12.0, th.icon);
        out.hit(close, Hit::Act(Action::DialogCancel));
        // the frame (2 units) round the body
        let body = R::new(r.x + 2.0, r.y + 24.0, r.w - 4.0, r.h - 26.0);
        out.rect(body, th.bar);
        // the buttons' column: OK, Cancel, Preview, and Auto adjust or Reset
        let bx = r.right() - 8.7 - 80.0;
        let top = r.y + 30.0;
        button(out, R::new(bx, top, 80.0, 19.3), "OK", Some(Action::DialogOk), true, th);
        button(out, R::new(bx, top + 25.3, 80.0, 19.3), "Cancel", Some(Action::DialogCancel), false, th);
        // the gradient map's dialog has no Preview box (measured: it shows as set)
        if self.kind != AdjustKind::GradientMap {
            checkbox(out, bx, top + 53.0, self.preview, "Preview", ToggleId::AdjustPreview, th);
        }
        match self.kind {
            AdjustKind::BrightnessContrast | AdjustKind::Levels => {
                button(out, R::new(bx, top + 81.3, 80.0, 19.3), "Auto adjust", None, false, th);
            }
            AdjustKind::ToneCurve => {
                button(out, R::new(bx, top + 81.3, 80.0, 19.3), "Reset", Some(Action::AdjustReset), false, th);
            }
            // (ours: placed as the tone curve's Reset)
            AdjustKind::Wave => {
                button(out, R::new(bx, top + 81.3, 80.0, 19.3), "Regenerate", Some(Action::AdjustReset), false, th);
            }
            _ => {}
        }
        let slider_right = bx - 12.7;
        match self.kind {
            AdjustKind::GradientMap => self.draw_map(out, r, th, field),
            AdjustKind::ColorMatch => self.draw_match(out, r, slider_right, th, field),
            AdjustKind::Levels => self.draw_levels(out, r, th),
            AdjustKind::ToneCurve => self.draw_curve(out, r, th),
            AdjustKind::ColourBalance => self.draw_balance(out, r, th, field),
            _ => {
                let right = slider_right;
                let list_row = |out: &mut Out, k: usize, y: f32, label_w: f32| {
                    let Some((label, list)) = options(self.kind).get(k) else { return };
                    // the label from the frame's edge, the list from 56 units (measured)
                    out.text(R::new(r.x + 6.0, y, label_w + 10.0, 22.0), *label, TEXT, th.text, Align::Left);
                    let d = R::new(r.x + 6.0 + label_w, y, right - (r.x + 6.0 + label_w), 22.0);
                    let chosen = self.options.get(k).and_then(|i| list.get(*i)).copied().unwrap_or("");
                    dropdown(out, d, chosen, ChoiceId::AdjustList(k as u8), th);
                };
                let mut y = top;
                if self.kind == AdjustKind::LineWidth {
                    // its Process list first (measured)
                    list_row(out, 0, y, 50.0);
                    y += 30.0;
                }
                for (i, n) in numbers(self.kind).iter().enumerate() {
                    // the field 120 px across, 26 px short of the spinner's middle (measured at 150 %
                    // in the brightness, hue and posterization dialogs alike)
                    let fw = 80.0;
                    let spin_x = right - 14.0;
                    let f = R::new(spin_x - 9.3 - fw, y, fw, 25.3);
                    out.text(R::new(r.x + 9.3, y, f.x - r.x - 12.0, f.h), n.label, TEXT, th.text, Align::Left);
                    value_field(out, f, self.field(i), FieldId::Adjust(i as u8), field, th);
                    spin(out, R::new(spin_x, y, 14.0, f.h), i as u8, th);
                    let track = R::new(r.x + 14.7, f.bottom() + 7.3, right - (r.x + 14.7), 9.3);
                    let t = if n.max > n.min { (self.value(i) - n.min) / (n.max - n.min) } else { 0.0 };
                    slider(out, track, t, i as u8, th);
                    y += 53.3;
                }
                if self.kind != AdjustKind::LineWidth {
                    // Direction and Mode under the numbers, the list from the label's end (measured;
                    // the distortions' lists alike, ours)
                    for k in 0..options(self.kind).len() {
                        list_row(out, k, y - 2.7, 50.0);
                        y += 29.3;
                    }
                }
                if let Some((label, _)) = check(self.kind) {
                    // (measured: the binarization's and line width's boxes 5-7 px lower than the
                    // last row's track plus its gap)
                    checkbox(out, r.x + 9.3, y, self.check, label, ToggleId::AdjustCheck, th);
                }
            }
        }
    }

    /// The gradient map's dialog (measured, 771 × 711 px at 150 %): the bar with its nodes, the
    /// mixing mode and brightness correction, the node's arrows, flip and delete, its place and
    /// colour, the set of gradients, the gradient tool's node's mixing rate curve (the map's
    /// greyed).
    fn draw_map(&self, out: &mut Out, r: R, th: &Theme, field: Option<FieldId>) {
        let u = |px: f32| px / 1.5;
        let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + u(x), r.y + u(y), u(w), u(h));
        // the bar, its nodes under it (the one worked on lit)
        let bar = at(26.0, 52.0, 585.0, 44.0);
        match self.tool.as_deref() {
            // the tool's gradient over a checkerboard (its clear parts showing it)
            Some(t) => {
                let grad = t.g.gradient(t.main, t.sub, (0.0, 0.0), (1.0, 0.0));
                let colours: Vec<u32> = (0..96)
                    .map(|i| {
                        let c = grad.colour_at(i as f32 / 95.0);
                        ((c.a.clamp(0.0, 1.0) * 255.0).round() as u32) << 24 | c.rgb_hex()
                    })
                    .collect();
                super::palettes::gradient_bar(out, bar, &colours, th);
            }
            None => map_bar(out, bar, &self.map),
        }
        out.outline(bar, th.button_rim, 0.7, 0.0);
        for (i, s) in self.map.stops.iter().enumerate() {
            let x = bar.x + s.0 * bar.w;
            wedge(out, x, bar.bottom() + 1.0, if i == self.node { 0xFFFFFF } else { th.icon });
        }
        out.hit(R::new(bar.x - 4.0, bar.y, bar.w + 8.0, bar.h + 10.0), Hit::Slider(SliderId::Adjust(MAP_BAR)));
        // the mixing mode and brightness correction
        out.text(at(18.0, 120.0, 125.0, 35.0), "Mixing mode:", TEXT, th.text, Align::Right);
        let mix = gradmap::MIX_MODES.get(usize::from(self.map.mix)).copied().unwrap_or("");
        dropdown(out, at(146.0, 120.0, 231.0, 35.0), mix, ChoiceId::AdjustList(0), th);
        // measured: the label runs on under its list
        let size = super::layout::words_text(TEXT - 1.0);
        out.text(at(18.0, 166.0, 160.0, 34.0), "Brightness correction:", size, th.text, Align::Left);
        let bc = gradmap::CORRECTIONS.get(usize::from(self.map.correction)).copied().unwrap_or("");
        let perceptual = self.map.mix == 1;
        dropdown(out, at(146.0, 166.0, 231.0, 34.0), bc, ChoiceId::AdjustList(1), th);
        if !perceptual {
            out.rect_a(at(146.0, 166.0, 231.0, 34.0), 0x6040_4040, 0.0);
        }
        // the node's arrows, flip and delete
        let n = self.map.stops.len();
        let icon = |out: &mut Out, x: f32, i: Icon, a: Action, on: bool| {
            let b = at(x - 14.0, 120.0, 28.0, 36.0);
            out.icon(b, i, 15.0, if on { th.icon } else { th.icon_disabled });
            if on {
                out.hit(b, Hit::Act(a));
            }
        };
        icon(out, 486.0, Icon::ChevronLeft, Action::MapNode(false), self.node > 0);
        icon(out, 524.0, Icon::ChevronRight, Action::MapNode(true), self.node + 1 < n);
        icon(out, 561.0, Icon::FlipHorizontal, Action::MapFlip, true);
        icon(out, 598.0, Icon::Delete, Action::MapDelete, n > 2);
        // the node's place
        out.text(at(430.0, 172.0, 82.0, 36.0), "Position:", TEXT, th.text, Align::Right);
        value_field(out, at(521.0, 172.0, 119.0, 36.0), self.field(0), FieldId::Adjust(0), field, th);
        out.icon(at(656.0, 172.0, 20.0, 36.0), Icon::ChevronRight, 12.0, th.icon_disabled);
        // the gradient tool's: the node's opacity under it (measured, 45 px lower)
        if self.tool.is_some() {
            out.text(at(430.0, 217.0, 82.0, 36.0), "Opacity:", TEXT, th.text, Align::Right);
            value_field(out, at(521.0, 217.0, 119.0, 36.0), self.field(1), FieldId::Adjust(1), field, th);
            out.icon(at(656.0, 217.0, 20.0, 36.0), Icon::ChevronRight, 12.0, th.icon_disabled);
        }
        // the gradient sets
        group(out, at(18.0, 228.0, 359.0, 452.0), "Gradient set", th);
        let Some(set) = MAP_SETS.get(self.options[2]).or(MAP_SETS.first()).copied() else { return };
        dropdown(out, at(34.0, 248.0, 291.0, 36.0), set.0, ChoiceId::AdjustList(2), th);
        out.icon(at(332.0, 248.0, 28.0, 36.0), Icon::Wrench, 14.0, th.icon_disabled);
        let list = at(34.0, 292.0, 278.0, 328.0);
        out.rect(list, th.list);
        for (i, (name, stops)) in set.1.iter().enumerate() {
            let row = R::new(list.x, list.y + i as f32 * u(36.0), list.w, u(35.0));
            if row.bottom() > list.bottom() {
                break;
            }
            let m = GradientMap::new(stops.iter().map(|(p, c)| (*p, rgb(*c))).collect());
            map_bar(out, R::new(row.x, row.y, row.w * 0.8, row.h), &m);
            let w = super::build::text_width(name, TEXT) + 8.0;
            let chip = R::new(row.right() - w - 2.0, row.y + 4.0, w, row.h - 8.0);
            out.rect_a(chip, 0xB040_4040, 0.0);
            out.text(chip, *name, TEXT, th.text, Align::Centre);
            out.hit(row, Hit::Act(Action::MapPreset(i as u8)));
        }
        out.icon(at(332.0, 296.0, 28.0, 28.0), Icon::ChevronUp, 13.0, th.icon_disabled);
        out.icon(at(332.0, 334.0, 28.0, 28.0), Icon::ChevronDown, 13.0, th.icon_disabled);
        // the node's colour: the main or sub drawing colour or one of its own
        out.text(at(440.0, 262.0, 73.0, 36.0), "Color:", TEXT, th.text, Align::Right);
        let kind = self.node_kinds.get(self.node).copied().unwrap_or(2);
        for (k, (label, y)) in
            [("Main drawing color", 280.0), ("Sub drawing color", 311.0), ("Specified color", 343.0)].iter().enumerate()
        {
            let cx = r.x + u(533.0);
            let cy = r.y + u(*y);
            out.disc(cx, cy, 7.3, th.field);
            out.ring(cx, cy, 7.3, th.button_rim, 0.7);
            if usize::from(kind) == k {
                out.disc(cx, cy, 3.3, th.text);
            }
            let w = super::build::text_width(label, TEXT) + 4.0;
            out.text(R::new(cx + 11.0, cy - 10.0, w, 20.0), *label, TEXT, th.text, Align::Left);
            out.hit(R::new(cx - 8.0, cy - 10.0, w + 20.0, 20.0), Hit::Act(Action::MapColour(k as u8)));
        }
        // the swatch opens the colour settings dialog on the node's colour; the eyedropper (lit
        // while on) takes the next press's colour outside the dialog; both greyed, the swatch
        // empty, while the node takes the main or sub colour (measured)
        let own = kind == 2;
        let swatch = at(551.0, 362.0, 119.0, 36.0);
        out.rect(swatch, th.button_rim);
        out.rect(swatch.inset(2.0), if own { self.map_shown() } else { th.field });
        out.hit(swatch, Hit::Act(Action::MapSpecify));
        let dropper = at(678.0, 362.0, 38.0, 36.0);
        if self.dropper && own {
            out.rect(dropper, th.segment_chosen);
        }
        out.icon(dropper, Icon::ToolEyedropper, 14.0, if own { th.icon } else { th.icon_disabled });
        out.hit(dropper, Hit::Act(Action::MapDropper));
        // the mixing rate curve: the node's (greyed on the last node); ticked, its graph shows it
        // on a quarter grid, its points' line blue, the curve white (measured)
        let live = self.mix_curve_live();
        let points = self.mix_curve();
        let words = if live { th.text } else { th.text_disabled };
        let check = at(395.0, 410.0, 21.0, 21.0);
        out.rect(check, th.field);
        out.outline(check, th.button_rim, 0.7, 0.0);
        if points.is_some() {
            out.icon(check, Icon::Check, 13.0, words);
        }
        out.text(at(421.0, 402.0, 160.0, 36.0), "Mixing rate curve", TEXT, words, Align::Left);
        if live {
            out.hit(R::new(check.x - 2.0, check.y - 3.0, u(190.0), check.h + 6.0), Hit::Toggle(ToggleId::AdjustCheck));
        }
        let graph = at(483.0, 444.0, 265.0, 220.0);
        out.outline(graph, th.separator, 0.7, 0.0);
        let on = live && points.is_some();
        let words = if on { th.text } else { th.text_disabled };
        for (label, x, y) in [("Right color", 396.0, 444.0), ("Output", 425.0, 540.0), ("Left color", 408.0, 640.0)] {
            out.text(at(x, y, 80.0, 24.0), label, TEXT, words, Align::Left);
        }
        for (label, x) in [("Left node", 483.0), ("Position", 582.0), ("Right node", 660.0)] {
            out.text(at(x, 664.0, 90.0, 24.0), label, TEXT, words, Align::Left);
        }
        let Some(pts) = points.filter(|_| on) else { return };
        for k in 1..4 {
            let (x, y) = (graph.x + graph.w * k as f32 / 4.0, graph.y + graph.h * k as f32 / 4.0);
            out.line(x, graph.y, x, graph.bottom(), th.separator, 0.7);
            out.line(graph.x, y, graph.right(), y, th.separator, 0.7);
        }
        let to = |p: (f32, f32)| (graph.x + p.0 * graph.w, graph.bottom() - p.1 * graph.h);
        for w in pts.windows(2) {
            if let [a, b] = w {
                let (p, q) = (to(*a), to(*b));
                out.line(p.0, p.1, q.0, q.1, 0x8080FF, 0.7);
            }
        }
        let curve = EngineCurve::new(pts);
        let steps = 64;
        for i in 0..steps {
            let (x0, x1) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
            let (p, q) = (to((x0, curve.eval(x0))), to((x1, curve.eval(x1))));
            out.line(p.0, p.1, q.0, q.1, 0xFFFFFF, 1.3);
        }
        for (i, p) in pts.iter().enumerate() {
            let (x, y) = to(*p);
            let colour = if self.grab == Some(i) { 0xFF8080 } else { 0x9C9CFF };
            out.rect(R::new(x - 3.0, y - 3.0, 6.0, 6.0), colour);
        }
        out.hit(
            R::new(graph.x - 4.0, graph.y - 4.0, graph.w + 8.0, graph.h + 8.0),
            Hit::Slider(SliderId::Adjust(MIX_GRAPH)),
        );
    }

    fn draw_levels(&self, out: &mut Out, r: R, th: &Theme) {
        let name = CHANNELS.get(self.channel).copied().unwrap_or("RGB");
        dropdown(out, R::new(r.x + 8.0, r.y + 30.7, 99.3, 24.0), name, ChoiceId::AdjustList(0), th);
        group(out, R::new(r.x + 8.0, r.y + 69.3, 278.7, 164.7), "Input", th);
        let hb = AdjustDialog::histogram_track(r);
        out.rect(hb, 0xFFFFFF);
        if let Some(h) = &self.histogram {
            // black bars, the tallest reaching the top
            let bins = h.get(self.channel).map_or(&[0u32; 256][..], |b| &b[..]);
            let top = bins.iter().copied().max().unwrap_or(0).max(1) as f32;
            let bw = hb.w / 256.0;
            for (i, n) in bins.iter().enumerate() {
                if *n == 0 {
                    continue;
                }
                let bh = (*n as f32 / top * hb.h).max(0.7);
                out.rect(R::new(hb.x + i as f32 * bw, hb.bottom() - bh, bw.max(0.7), bh), 0x000000);
            }
        }
        let l = self.levels.get(self.channel).copied().unwrap_or_default();
        let track = R::new(hb.x, hb.bottom() + 2.0, hb.w, 10.0);
        let at = |v: f32| track.x + v / 255.0 * track.w;
        let mid = l.shadow + l.middle * (l.highlight - l.shadow);
        for (k, v) in [l.shadow, mid, l.highlight].into_iter().enumerate() {
            wedge(out, at(v), track.y + 2.0, th.icon);
            out.hit(R::new(at(v) - 6.0, track.y, 12.0, 12.0), Hit::Slider(SliderId::Adjust(WEDGE + k as u8)));
        }
        group(out, R::new(r.x + 8.0, r.y + 248.0, 278.7, 28.7), "Output", th);
        let bar = R::new(hb.x, r.y + 266.0, hb.w, 9.3);
        // black to white in steps
        for s in 0..128 {
            let g = (s * 255 / 127) as u32;
            out.rect(R::new(bar.x + s as f32 * bar.w / 128.0, bar.y, bar.w / 128.0 + 0.3, bar.h), g << 16 | g << 8 | g);
        }
        for (k, v) in [l.out_low, l.out_high].into_iter().enumerate() {
            wedge(out, at(v), bar.bottom() + 2.0, th.icon);
            out.hit(R::new(at(v) - 6.0, bar.bottom(), 12.0, 12.0), Hit::Slider(SliderId::Adjust(WEDGE + 3 + k as u8)));
        }
    }

    fn draw_curve(&self, out: &mut Out, r: R, th: &Theme) {
        let name = CHANNELS.get(self.channel).copied().unwrap_or("RGB");
        dropdown(out, R::new(r.x + 8.0, r.y + 30.7, 80.0, 24.0), name, ChoiceId::AdjustList(0), th);
        let g = AdjustDialog::graph(r);
        out.rect(g, th.bar);
        out.outline(R::new(g.x - 0.7, g.y - 0.7, g.w + 1.4, g.h + 1.4), th.splitter, 0.7, 0.0);
        for k in 1..4 {
            let x = g.x + g.w * k as f32 / 4.0;
            let y = g.y + g.h * k as f32 / 4.0;
            out.line(x, g.y, x, g.bottom(), 0xC8C8C8, 0.7);
            out.line(g.x, y, g.right(), y, 0xC8C8C8, 0.7);
        }
        out.text(R::new(r.x, g.y - 6.0, g.x - r.x - 2.0, 14.0), "255", TEXT, th.text, Align::Right);
        out.text(R::new(r.x, g.y + g.h / 2.0 - 7.0, g.x - r.x - 2.0, 14.0), "Output", TEXT, th.text, Align::Right);
        out.text(R::new(r.x, g.bottom() - 8.0, g.x - r.x - 2.0, 14.0), "0", TEXT, th.text, Align::Right);
        let foot = R::new(g.x, g.bottom() + 2.0, g.w, 14.0);
        out.text(foot, "0", TEXT, th.text, Align::Left);
        out.text(foot, "Input", TEXT, th.text, Align::Centre);
        out.text(foot, "255", TEXT, th.text, Align::Right);
        let to = |p: (f32, f32)| (g.x + p.0 / 255.0 * g.w, g.bottom() - p.1 / 255.0 * g.h);
        if let Some(c) = self.curves.get(self.channel) {
            // the control polygon, thin blue; the curve; the points
            for w in c.points.windows(2) {
                if let [a, b] = w {
                    let (p, q) = (to(*a), to(*b));
                    out.line(p.0, p.1, q.0, q.1, 0x8080FF, 0.7);
                }
            }
            let path = c.path();
            for w in path.windows(2) {
                if let [a, b] = w {
                    let (p, q) = (to(*a), to(*b));
                    out.line(p.0, p.1, q.0, q.1, 0xFFFFFF, 1.3);
                }
            }
            for (i, p) in c.points.iter().enumerate() {
                let (x, y) = to(*p);
                let colour = if self.grab == Some(i) { 0xFF8080 } else { 0x9C9CFF };
                out.rect(R::new(x - 3.0, y - 3.0, 6.0, 6.0), colour);
            }
        }
        out.hit(R::new(g.x - 4.0, g.y - 4.0, g.w + 8.0, g.h + 8.0), Hit::Slider(SliderId::Adjust(CURVE)));
    }

    fn draw_balance(&self, out: &mut Out, r: R, th: &Theme, field: Option<FieldId>) {
        let u = |px: f32| px / 1.5;
        group(out, R::new(r.x + 8.0, r.y + 37.3, 388.0, 148.0), "Color balance", th);
        out.text(R::new(r.x + u(51.0), r.y + 51.3, u(90.0), 23.3), "Color level:", TEXT, th.text, Align::Left);
        let levels = self.balance.get(self.range).copied().unwrap_or_default();
        for (i, x) in [207.0, 314.0, 420.0].into_iter().enumerate() {
            let f = R::new(r.x + u(x), r.y + 51.3, u(98.0), 23.3);
            value_field(out, f, self.field(i), FieldId::Adjust(i as u8), field, th);
        }
        for (i, (left, right)) in PAIRS.iter().enumerate() {
            let y = r.y + [90.0, 125.3, 160.0].get(i).copied().unwrap_or(90.0);
            out.text(R::new(r.x + 8.0, y - 6.0, 56.0, 20.0), *left, TEXT, th.text, Align::Right);
            let track = R::new(r.x + 72.0, y, 258.7, 8.0);
            let t = (levels.get(i).copied().unwrap_or(0.0) + 100.0) / 200.0;
            slider(out, track, t, i as u8, th);
            out.text(R::new(track.right() + 9.3, y - 6.0, 50.0, 20.0), *right, TEXT, th.text, Align::Left);
        }
        group(out, R::new(r.x + 8.0, r.y + 201.3, 388.0, 75.3), "Gradient balance", th);
        for (i, name) in RANGES.iter().enumerate() {
            let cx = r.x + [34.0, 159.3, 284.0].get(i).copied().unwrap_or(34.0);
            let cy = r.y + 224.7;
            out.disc(cx, cy, 7.3, th.field);
            out.ring(cx, cy, 7.3, th.button_rim, 0.7);
            if self.range == i {
                out.disc(cx, cy, 3.3, th.text);
            }
            let w = super::build::text_width(name, TEXT) + 4.0;
            out.text(R::new(cx + 11.0, cy - 10.0, w, 20.0), *name, TEXT, th.text, Align::Left);
            out.hit(R::new(cx - 8.0, cy - 10.0, w + 20.0, 20.0), Hit::Toggle(ToggleId::AdjustRange(i as u8)));
        }
        if let Some((label, _)) = check(self.kind) {
            checkbox(out, r.x + 26.7, r.y + 249.3, self.check, label, ToggleId::AdjustCheck, th);
        }
    }
}

fn direction(i: usize) -> Direction {
    match i {
        1 => Direction::Forward,
        2 => Direction::Backward,
        _ => Direction::Both,
    }
}

/// A button: the default one in the chosen blue with its rim (measured), the others grey; none
/// greyed (a button not built).
pub(super) fn button(out: &mut Out, r: R, label: &str, action: Option<Action>, default: bool, th: &Theme) {
    out.rect(r, if default { th.default_button_rim } else { th.button_rim });
    out.rect(r.inset(1.0 / 1.5), if default { th.default_button } else { th.field });
    let colour = if action.is_some() { th.text } else { th.text_disabled };
    out.text(r, label, TEXT, colour, Align::Centre);
    if let Some(a) = action {
        out.hit(r, Hit::Act(a));
    }
}

pub(super) fn checkbox(out: &mut Out, x: f32, y: f32, on: bool, label: &str, id: ToggleId, th: &Theme) {
    let b = R::new(x, y, 14.0, 14.0);
    out.rect(b, th.field);
    out.outline(b, th.button_rim, 0.7, 0.0);
    if on {
        out.icon(b, Icon::Check, 13.0, th.text);
    }
    let w = super::build::text_width(label, TEXT) + 4.0;
    out.text(R::new(x + 18.0, y - 3.0, w, 20.0), label, TEXT, th.text, Align::Left);
    out.hit(R::new(x - 2.0, y - 3.0, w + 22.0, 20.0), Hit::Toggle(id));
}

pub(super) fn value_field(out: &mut Out, r: R, text: String, id: FieldId, typing: Option<FieldId>, th: &Theme) {
    out.rect(r, th.button_rim);
    out.rect(r.inset(1.0 / 1.5), th.field);
    if typing != Some(id) {
        out.text(R::new(r.x + 4.0, r.y, r.w - 9.0, r.h), text, TEXT, th.text, Align::Right);
    }
    out.hit(r, Hit::Field(id));
}

fn spin(out: &mut Out, r: R, i: u8, th: &Theme) {
    let (up, down) = r.split_top(r.h / 2.0);
    out.icon(up, Icon::ChevronUp, 14.0, th.icon);
    out.icon(down, Icon::ChevronDown, 14.0, th.icon);
    out.hit(up, Hit::Spin(SliderId::Adjust(i), true));
    out.hit(down, Hit::Spin(SliderId::Adjust(i), false));
}

/// A slider track with the wedge under it at `t` (0..1).
fn slider(out: &mut Out, track: R, t: f32, i: u8, th: &Theme) {
    out.rect(track, th.button_rim);
    out.rect(track.inset(1.0 / 1.5), th.field);
    let x = track.x + t.clamp(0.0, 1.0) * track.w;
    wedge(out, x, track.bottom() + 1.0, th.icon);
    out.hit(R::new(track.x - 4.0, track.y - 4.0, track.w + 8.0, track.h + 12.0), Hit::Slider(SliderId::Adjust(i)));
}

/// `0xRRGGBB` as a colour's three channels.
fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// A gradient map drawn along `r` (in thin steps).
fn map_bar(out: &mut Out, r: R, m: &GradientMap) {
    let steps = 96;
    let w = r.w / steps as f32;
    for s in 0..steps {
        let c = m.colour_at((s as f32 + 0.5) / steps as f32).map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u32);
        out.rect(R::new(r.x + s as f32 * w, r.y, w + 0.4, r.h), c[0] << 16 | c[1] << 8 | c[2]);
    }
}

/// A small ^ pointing up at (x, y).
pub(super) fn wedge(out: &mut Out, x: f32, y: f32, colour: u32) {
    out.line(x - 4.0, y + 4.0, x, y, colour, 1.0);
    out.line(x, y, x + 4.0, y + 4.0, colour, 1.0);
}

fn dropdown(out: &mut Out, r: R, text: &str, id: ChoiceId, th: &Theme) {
    out.rect(r, th.button_rim);
    out.rect(r.inset(1.0 / 1.5), th.field);
    out.text(R::new(r.x, r.y, r.w - 18.0, r.h), text, TEXT, th.text, Align::Centre);
    out.icon(R::new(r.right() - 20.0, r.y, 18.0, r.h), Icon::ChevronDown, 14.0, th.icon);
    out.hit(r, Hit::Choice(id));
}

/// A group's frame with its title on its top line.
pub(super) fn group(out: &mut Out, r: R, title: &str, th: &Theme) {
    out.outline(r, th.separator, 0.7, 0.0);
    let w = super::build::text_width(title, TEXT) + 8.0;
    out.rect(R::new(r.x + 6.0, r.y - 8.0, w, 16.0), th.bar);
    out.text(R::new(r.x + 10.0, r.y - 8.0, w, 16.0), title, TEXT, th.text, Align::Left);
}

/// A curve's points `pts` (0..1, in order) pressed or dragged at (`x`, `y`): the point `grab` held,
/// else one near the press (8 / 255 across, 12 / 255 up) taken, else one added there (at most
/// [`MIX_POINTS`]); it then follows, kept between its neighbours, the two ends at their sides.
/// The point's index, none when the press does nothing.
pub(crate) fn drag_point(pts: &mut Vec<(f32, f32)>, grab: Option<usize>, x: f32, y: f32) -> Option<usize> {
    let i = match grab {
        Some(i) if i < pts.len() => i,
        Some(_) => return None,
        None => {
            let near = pts.iter().position(|p| (p.0 - x).abs() < 8.0 / 255.0 && (p.1 - y).abs() < 12.0 / 255.0);
            match near {
                Some(i) => i,
                None if pts.len() < MIX_POINTS => {
                    let at = pts.iter().position(|p| p.0 > x).unwrap_or(pts.len());
                    pts.insert(at, (x, y));
                    at
                }
                None => return None,
            }
        }
    };
    let last = pts.len().saturating_sub(1);
    let gap = 1.0 / 255.0;
    let lo = if i == 0 { 0.0 } else { i.checked_sub(1).and_then(|j| pts.get(j)).map_or(0.0, |p| p.0 + gap) };
    let hi = if i == last { 1.0 } else { pts.get(i + 1).map_or(1.0, |p| p.0 - gap) };
    if let Some(p) = pts.get_mut(i) {
        let x = if i == 0 {
            0.0
        } else if i == last {
            1.0
        } else {
            x.clamp(lo, hi.max(lo))
        };
        *p = (x, y.clamp(0.0, 1.0));
    }
    Some(i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_gradient_ticks_and_drags_a_nodes_mixing_rate_curve() {
        let stock = craftstudiopaint_engine::optools::stock_gradients();
        let take = |name: &str| stock.iter().find(|(n, _)| *n == name).map(|(_, g)| g.clone());
        // a preset with a stored curve shows it ticked
        let Some(sky) = take("Blue sky") else { return };
        let shown = AdjustDialog::for_tool(sky, Rgba::BLACK, Rgba::WHITE);
        assert_eq!(shown.mix_curve().map(<[(f32, f32)]>::len), Some(4));
        let Some(g) = take("Rainbow") else { return };
        let last = g.nodes.len() - 1;
        let mut d = AdjustDialog::for_tool(g, Rgba::BLACK, Rgba::WHITE);
        // as the tool shows it: Perceptual, High
        assert_eq!((d.map.mix, d.map.correction), (1, 3));
        // the first node: the check live, unticked
        assert!(d.mix_curve_live() && d.mix_curve().is_none());
        // ticked: the standard curve (measured: four points, an S)
        d.toggle(ToggleId::AdjustCheck);
        assert_eq!(d.mix_curve(), Some(&craftstudiopaint_engine::fills::MIX_CURVE[..]));
        // a press away from the points adds one, which then follows the pointer
        d.slide(MIX_GRAPH, 0.5, 0.2);
        assert_eq!(d.mix_curve().map(<[(f32, f32)]>::len), Some(5));
        d.slide(MIX_GRAPH, 0.6, 0.3);
        assert_eq!(d.mix_curve().and_then(|p| p.get(2).copied()), Some((0.6, 0.3)));
        // kept between its neighbours
        d.slide(MIX_GRAPH, 0.9, 0.3);
        assert!(d.mix_curve().and_then(|p| p.get(2)).is_some_and(|p| p.0 < 0.75));
        d.grab = None;
        // an end point moves up and down only
        d.slide(MIX_GRAPH, 0.01, 0.02);
        d.slide(MIX_GRAPH, 0.2, 0.4);
        assert_eq!(d.mix_curve().and_then(|p| p.first().copied()), Some((0.0, 0.4)));
        d.grab = None;
        // the tool's node takes it, and its gradient moves by it
        let curve = d.tool.as_ref().and_then(|t| t.g.nodes[0].curve.clone());
        assert_eq!(curve.map(|c| c.points().len()), Some(5));
        // the mixing mode chosen goes to the tool
        d.choose(ChoiceId::AdjustList(0), 0);
        assert_eq!(d.tool.as_ref().map(|t| t.g.mix), Some(0));
        // unticked, the standard curve again
        d.toggle(ToggleId::AdjustCheck);
        assert!(d.mix_curve().is_none());
        // the last node starts no stretch: greyed, a press does nothing
        if let Some(t) = d.tool.as_deref_mut() {
            t.g.node = last;
        }
        d.toggle(ToggleId::AdjustCheck);
        assert!(!d.mix_curve_live() && d.mix_curve().is_none());
    }

    #[test]
    fn the_gradient_maps_own_nodes_take_a_mixing_rate_curve() {
        // the map's dialog (not the tool's): the check live on every node but the last; ticked the
        // standard curve, dragged as Edit gradient's; the map moves by it and keeps it in its
        // correction; a flip turns it, a node taken away takes its curve along
        let mut d = AdjustDialog::new(AdjustKind::GradientMap, (0.0, 0.0), None);
        d.map.mix = 0;
        assert!(d.mix_curve_live() && d.mix_curve().is_none());
        d.toggle(ToggleId::AdjustCheck);
        assert_eq!(d.mix_curve(), Some(&craftstudiopaint_engine::fills::MIX_CURVE[..]));
        // the middle points pulled flat to the bottom: black holds most of the way
        let before = d.map.colour_at(0.5)[0];
        d.slide(MIX_GRAPH, 0.25, 0.1);
        d.slide(MIX_GRAPH, 0.25, 0.0);
        d.grab = None;
        d.slide(MIX_GRAPH, 0.75, 0.9);
        d.slide(MIX_GRAPH, 0.75, 0.0);
        d.grab = None;
        let after = d.map.colour_at(0.5)[0];
        assert!(after < before - 0.2, "{before} -> {after}");
        let Change::Correction(Correction::GradientMap(m)) = d.change() else { panic!("a gradient map") };
        assert_eq!(m.curve(0).map(|c| c.points().len()), Some(4));
        // a node added in the middle: no curve of its own, the first keeps its own
        d.slide(MAP_BAR, 0.5, 0.0);
        d.grab = None;
        assert_eq!((d.map.stops.len(), d.map.curves.len()), (3, 3));
        assert!(d.map.curves[0].is_some() && d.map.curves[1].is_none());
        // the last node: greyed
        d.node = 2;
        assert!(!d.mix_curve_live());
        d.toggle(ToggleId::AdjustCheck);
        assert!(d.map.curves[2].is_none());
        // flipped: the first stretch's curve now on the node starting the last stretch
        d.map_flip();
        assert!(d.map.curves[1].is_some() && d.map.curves[0].is_none());
        // that node taken away: its curve with it
        d.node = 1;
        d.map_delete();
        assert_eq!(d.map.curves, [None, None]);
        // unticked again: no curve
        d.node = 0;
        d.toggle(ToggleId::AdjustCheck);
        d.toggle(ToggleId::AdjustCheck);
        assert!(d.mix_curve().is_none());
    }

    #[test]
    fn dialogs_start_as_measured_and_keep_their_numbers_in_range() {
        let mut d = AdjustDialog::new(AdjustKind::BrightnessContrast, (0.0, 0.0), None);
        assert_eq!(d.values, vec![0.0, 0.0]);
        assert!(d.preview);
        d.set(0, 250.0);
        assert_eq!(d.field(0), "100");
        d.slide(1, 0.25, 0.0);
        assert_eq!(d.value(1), -50.0);
        assert_eq!(
            d.change(),
            Change::Correction(Correction::BrightnessContrast { brightness: 100.0, contrast: -50.0 })
        );
        let g = AdjustDialog::new(AdjustKind::Gaussian, (0.0, 0.0), None);
        assert_eq!(g.field(0), "6.00");
        // the mosaic's one number: blocks of 14.1 px at first, 0.2 to 280, in the filters' dialog
        let mut m = AdjustDialog::new(AdjustKind::Mosaic, (0.0, 0.0), None);
        assert_eq!((AdjustKind::Mosaic.title(), AdjustKind::Mosaic.has_dialog()), ("Mosaic", true));
        assert_eq!(
            numbers(AdjustKind::Mosaic).iter().map(|n| (n.label, n.min, n.max)).collect::<Vec<_>>(),
            [("Tile size:", 0.2, 280.0)]
        );
        assert_eq!(m.field(0), "14.10");
        assert_eq!(m.change(), Change::Filter(Filter::Mosaic { size: 14.1 }));
        m.set(0, 5000.0);
        assert_eq!(m.field(0), "280.00");
        assert_eq!(m.change(), Change::Filter(Filter::Mosaic { size: 280.0 }));
        // the blurs' and line width's strengths
        let ranges = |k: AdjustKind| numbers(k).iter().map(|n| (n.min, n.max, n.start)).collect::<Vec<_>>();
        assert_eq!(ranges(AdjustKind::Motion), [(1.0, 100.0, 10.0), (-180.0, 180.0, 0.0)]);
        assert_eq!(ranges(AdjustKind::Radial), [(1.0, 20.0, 5.0)]);
        // 0 typed into the gaussian's strength keeps 2 (measured)
        assert_eq!(ranges(AdjustKind::Gaussian), [(2.0, 200.0, 6.0)]);
        assert_eq!(ranges(AdjustKind::LineWidth), [(1.0, 20.0, 2.0)]);
        assert_eq!(AdjustKind::Mosaic.size(), AdjustKind::Gaussian.size());
        // the Perlin noise's six numbers, a row each
        let mut clouds = AdjustDialog::new(AdjustKind::PerlinNoise, (0.0, 0.0), None);
        assert_eq!((AdjustKind::PerlinNoise.title(), AdjustKind::PerlinNoise.has_dialog()), ("Perlin noise", true));
        assert_eq!(
            numbers(AdjustKind::PerlinNoise).iter().map(|n| (n.label, n.min, n.max)).collect::<Vec<_>>(),
            [
                ("Scale:", 1.0, 500.0),
                ("Amplitude:", 0.0, 2.0),
                ("Attenuation(R):", 0.0, 1.0),
                ("Repetition:", 1.0, 8.0),
                ("Offset X:", -1000.0, 1000.0),
                ("Offset Y:", -1000.0, 1000.0)
            ]
        );
        assert_eq!((0..6).map(|i| clouds.field(i)).collect::<Vec<_>>(), ["50.00", "1.00", "0.40", "4", "0", "0"]);
        let perlin = |repeat: f32, down: f32| {
            Change::Filter(Filter::Perlin {
                scale: 50.0,
                amplitude: 1.0,
                attenuation: 0.4,
                repeat,
                offset: (0.0, down),
            })
        };
        assert_eq!(clouds.change(), perlin(4.0, 0.0));
        clouds.set(3, 99.0);
        clouds.set(5, -250.0);
        assert_eq!(clouds.change(), perlin(8.0, -250.0));
        assert_eq!(AdjustKind::PerlinNoise.size(), (906.0 / 1.5, 559.0 / 1.5));
        // the distortions: their ranges and first values as the filters set them up
        let spans = |k: AdjustKind| numbers(k).iter().map(|n| (n.min, n.max, n.start)).collect::<Vec<_>>();
        let (radius, shape) = ((0.0, 100.0, 50.0), (-0.9, 0.9, 0.0));
        assert_eq!(spans(AdjustKind::Pinch), [(-100.0, 100.0, 50.0), radius, shape]);
        assert_eq!(spans(AdjustKind::Twirl), [(-900.0, 900.0, 90.0), (0.1, 4.0, 2.0), radius, shape]);
        assert_eq!(spans(AdjustKind::Ripple), [(0.0, 180.0, 5.0), (0.1, 30.0, 5.0), (0.1, 100.0, 50.0), shape]);
        assert_eq!(spans(AdjustKind::ZigZag), [(0.0, 180.0, 0.0), (0.0, 200.0, 10.0), (1.0, 20.0, 5.0)]);
        assert!(spans(AdjustKind::Polar).is_empty());
        let mut pinch = AdjustDialog::new(AdjustKind::Pinch, (0.0, 0.0), None);
        assert_eq!((pinch.field(0), AdjustKind::Pinch.has_dialog()), ("50.00".to_owned(), true));
        pinch.set(0, -500.0);
        let whole = Area::default();
        assert_eq!(
            pinch.change(),
            Change::Filter(Filter::Distort(Distortion::Pinch { strength: -100.0, area: whole }))
        );
        // the area: specified with its radius and shape, round the centre pressed
        assert_eq!(pinch.choices(ChoiceId::AdjustList(0)).0.len(), 2);
        pinch.choose(ChoiceId::AdjustList(0), 1);
        pinch.set(2, 2.0);
        pinch.centre = Some((10.0, 20.0));
        let area = Area { centre: Some((10.0, 20.0)), specify: true, radius: 50.0, shape: 0.9 };
        assert_eq!(pinch.change(), Change::Filter(Filter::Distort(Distortion::Pinch { strength: -100.0, area })));
        assert!(
            [AdjustKind::Pinch, AdjustKind::Twirl, AdjustKind::Ripple, AdjustKind::Radial]
                .iter()
                .all(|k| k.takes_centre())
                && !AdjustKind::ZigZag.takes_centre()
        );
        let mut twirl = AdjustDialog::new(AdjustKind::Twirl, (0.0, 0.0), None);
        twirl.set(1, 0.0);
        assert_eq!(
            twirl.change(),
            Change::Filter(Filter::Distort(Distortion::Twirl { twist: 90.0, tension: 0.1, area: whole }))
        );
        // the curved surface, fish-eye lens and wave as the filters set them up
        assert_eq!(spans(AdjustKind::Curved), [(-100.0, 100.0, 50.0), (-180.0, 180.0, 0.0), (0.1, 100.0, 50.0), shape]);
        assert_eq!(spans(AdjustKind::FishEye), [(0.0, 100.0, 50.0), radius, shape]);
        let (ten, forty, all) = ((0.1, 100.0, 10.0), (0.1, 100.0, 40.0), (0.0, 100.0, 100.0));
        assert_eq!(spans(AdjustKind::Wave), [(1.0, 20.0, 1.0), ten, forty, ten, forty, all, all]);
        let mut curved = AdjustDialog::new(AdjustKind::Curved, (0.0, 0.0), None);
        curved.choose(ChoiceId::AdjustList(0), 1);
        curved.choose(ChoiceId::AdjustList(1), 1);
        let area = Area { specify: true, ..whole };
        assert_eq!(
            curved.change(),
            Change::Filter(Filter::Distort(Distortion::Curved { strength: 50.0, cylinder: true, angle: 0.0, area }))
        );
        let fish = AdjustDialog::new(AdjustKind::FishEye, (0.0, 0.0), None);
        assert_eq!(
            fish.change(),
            Change::Filter(Filter::Distort(Distortion::FishEye { distortion: 50.0, area: whole }))
        );
        let mut wave = AdjustDialog::new(AdjustKind::Wave, (0.0, 0.0), None);
        assert_eq!((wave.field(0), wave.choices(ChoiceId::AdjustList(1)).0.len()), ("1".to_owned(), 2));
        assert_eq!(wave.change(), Change::Filter(Filter::Distort(Distortion::Wave(Waves::default()))));
        // Regenerate: another seed each press
        wave.reset();
        let first = wave.seed;
        wave.reset();
        assert!(first != 0 && wave.seed != first && wave.seed <= 32767);
        assert!(
            AdjustKind::Curved.takes_centre() && AdjustKind::FishEye.takes_centre() && !AdjustKind::Wave.takes_centre()
        );
        // the geometric distortion and the panorama: a centre, whole zooms (and angle)
        assert_eq!(spans(AdjustKind::Geometric), [(-1.0, 1.0, 0.5), (10.0, 500.0, 200.0)]);
        assert_eq!(spans(AdjustKind::Panorama), [(0.0, 100.0, 50.0), (-90.0, 90.0, 0.0), (10.0, 500.0, 150.0)]);
        let mut lens = AdjustDialog::new(AdjustKind::Geometric, (0.0, 0.0), None);
        lens.set(1, 123.4);
        lens.centre = Some((3.0, 4.0));
        assert_eq!(
            (lens.field(1), lens.change()),
            (
                "123".to_owned(),
                Change::Filter(Filter::Distort(Distortion::Geometric {
                    distortion: 0.5,
                    scale: 123.0,
                    centre: Some((3.0, 4.0))
                }))
            )
        );
        let mut pano = AdjustDialog::new(AdjustKind::Panorama, (0.0, 0.0), None);
        pano.set(1, -120.0);
        assert_eq!(
            pano.change(),
            Change::Filter(Filter::Distort(Distortion::Panorama {
                distortion: 50.0,
                angle: -90.0,
                scale: 150.0,
                centre: None
            }))
        );
        assert!(AdjustKind::Geometric.takes_centre() && AdjustKind::Panorama.takes_centre());
        let mut polar = AdjustDialog::new(AdjustKind::Polar, (0.0, 0.0), None);
        assert_eq!(polar.choices(ChoiceId::AdjustList(0)).0.len(), 3);
        assert_eq!(polar.change(), Change::Filter(Filter::Distort(Distortion::Polar { method: 0 })));
        polar.choose(ChoiceId::AdjustList(0), 2);
        assert_eq!(polar.change(), Change::Filter(Filter::Distort(Distortion::Polar { method: 2 })));
        assert_eq!(
            [AdjustKind::Ripple, AdjustKind::ZigZag].map(|k| (k.title(), k.size().1 * 1.5)),
            [("Ripple", 443.0), ("ZigZag", 319.0)]
        );
        let p = AdjustDialog::new(AdjustKind::Posterize, (0.0, 0.0), None);
        assert_eq!(p.field(0), "8");
        let mut b = AdjustDialog::new(AdjustKind::Binarize, (0.0, 0.0), None);
        assert_eq!(b.field(0), "127");
        b.set(0, 0.0);
        assert_eq!(b.field(0), "1");
        // the dialogs' sizes as measured
        assert_eq!(AdjustKind::BrightnessContrast.size(), (488.0 / 1.5, 209.0 / 1.5));
        assert!(!AdjustKind::Reverse.has_dialog() && AdjustKind::Motion.has_dialog());
    }

    #[test]
    fn the_gradient_map_dialog_edits_its_nodes_and_takes_our_gradients() {
        let mut d = AdjustDialog::new(AdjustKind::GradientMap, (0.0, 0.0), None);
        // black to white, Perceptual, High (measured)
        assert_eq!(d.change(), Change::Correction(Correction::GradientMap(GradientMap::default())));
        assert_eq!(d.choices(ChoiceId::AdjustList(0)).1, Some(1));
        assert_eq!(d.choices(ChoiceId::AdjustList(1)).1, Some(3));
        // a press on the bar between the nodes adds one there, dragged it moves
        d.slide(MAP_BAR, 0.5, 0.0);
        assert_eq!((d.map.stops.len(), d.node, d.field(0)), (3, 1, "50".to_owned()));
        d.slide(MAP_BAR, 0.3, 0.0);
        d.grab = None;
        assert_eq!(d.field(0), "30");
        // its colour: the main drawing colour
        d.map_colour(0, [255, 0, 0]);
        assert_eq!(d.map.stops[1].1, [255, 0, 0]);
        // the place typed is kept between its neighbours
        d.set(0, 120.0);
        assert_eq!(d.field(0), "100");
        d.map_next(false);
        assert_eq!(d.node, 0);
        d.map_flip();
        assert_eq!((d.map.stops[0].1, d.map.stops[2].1, d.node), ([255, 255, 255], [0, 0, 0], 2));
        d.map_delete();
        assert_eq!(d.map.stops.len(), 2);
        d.map_delete();
        assert_eq!(d.map.stops.len(), 2);
        // our own gradients, the mixing mode kept
        d.choose(ChoiceId::AdjustList(0), 0);
        d.choose(ChoiceId::AdjustList(2), 1);
        d.map_preset(0);
        assert_eq!((d.map.stops.len(), d.map.mix), (4, 0));
        // opened again from a layer's map, as it was
        let again = AdjustDialog::from_correction(&Correction::GradientMap(d.map.clone()), (0.0, 0.0));
        assert_eq!(again.change(), d.change());
        let bc = Correction::BrightnessContrast { brightness: 50.0, contrast: -10.0 };
        assert_eq!(AdjustDialog::from_correction(&bc, (0.0, 0.0)).change(), Change::Correction(bc));
    }

    #[test]
    fn the_colour_balance_keeps_a_level_set_per_range() {
        let mut d = AdjustDialog::new(AdjustKind::ColourBalance, (0.0, 0.0), None);
        assert!(d.check && d.range == 1);
        d.set(0, 50.0);
        d.toggle(ToggleId::AdjustRange(0));
        assert_eq!(d.field(0), "0");
        d.spin(2, false);
        assert_eq!(d.balance, [[0.0, 0.0, -1.0], [50.0, 0.0, 0.0], [0.0; 3]]);
    }

    #[test]
    fn level_wedges_and_curve_points_follow_the_pointer() {
        let mut d = AdjustDialog::new(AdjustKind::Levels, (0.0, 0.0), None);
        d.slide(WEDGE, 0.2, 0.0);
        d.slide(WEDGE + 2, 0.8, 0.0);
        assert_eq!((d.levels[0].shadow, d.levels[0].highlight), (51.0, 204.0));
        // the middle wedge sits between the ends
        d.slide(WEDGE + 1, 0.5, 0.0);
        assert!((d.levels[0].middle - 0.5).abs() < 1e-3);
        d.choose(ChoiceId::AdjustList(0), 2);
        d.slide(WEDGE + 4, 0.5, 0.0);
        assert_eq!(d.levels[2].out_high, 127.5);
        let mut c = AdjustDialog::new(AdjustKind::ToneCurve, (0.0, 0.0), None);
        c.slide(CURVE, 0.5, 0.75);
        assert_eq!(c.curves[0].points.len(), 3);
        c.slide(CURVE, 0.6, 0.8);
        assert_eq!(c.curves[0].points[1], (153.0, 204.0));
        c.grab = None;
        c.reset();
        assert!(c.curves[0].is_identity());
    }
}
