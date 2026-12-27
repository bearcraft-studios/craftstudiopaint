//! The stand-in tool panels both interfaces draw (until the real palettes are laid out from their
//! measurements): the tools, the chosen tool's groups and sub tools, and the chosen sub tool's
//! settings as the tool settings palette shows them (the sub tool's own list of shown items).
//!
//! The core decides every row: its label, its control and range, its value; the interfaces draw
//! them and hand changes back as [`set_property`].

use craftstudiopaint_engine::materials::{self, PAPER_NAMES, paper};
use craftstudiopaint_engine::subtool::{
    AntiAliasing, BlendMode, BrushSettings, ColourMixing, Gap, HARDNESS_STEPS, JitterTarget, MAX_SIZE, MIN_SIZE,
    Repeat, StabilizationMode, Texture, TextureMode, hardness_step, item,
};

use craftstudiopaint_engine::flood::{GAP_STEPS, MAX_GAP, MIN_GAP, ScaleMode, gap_cells};
use craftstudiopaint_engine::fonts;
use craftstudiopaint_engine::optools::{EdgeProcess, GradientForm, OpSettings, Refer, TextColour, item as op};
use craftstudiopaint_engine::selection::SelectMode;
use craftstudiopaint_engine::text::TextAlign;
use craftstudiopaint_engine::transform::{Interp, Placement};

use crate::editor::Editor;
use crate::editor::transforming::{MESH_DRAGS, MESH_PICKS, REFERENCE_NAMES, TransformMode};
use crate::prefs::TextUnit;
use crate::ui::icons::Icon;

mod keyrows;
mod scenerows;

pub use keyrows::{is_key_row, key_colour};
use keyrows::{key_row_of, key_rows, set_key_row};
pub use scenerows::{SCENE_CATEGORIES, is_scene_row, scene_item, scene_rows, set_light_way};
use scenerows::{folded_rows, press_scene_button, scene_row, set_scene_row};

/// The panel's width, interface units (on the screen's right).
pub const PANEL_WIDTH: f32 = 280.0;
/// A list row's and a property row's height, interface units.
pub const ROW_HEIGHT: f32 = 30.0;
pub const PROPERTY_HEIGHT: f32 = 44.0;
/// The share of the panel's height the tool panel takes (the layer panel has the rest).
pub const TOOL_SHARE: f32 = 0.55;
/// A layer row's height and how far each folder level indents it, interface units.
pub const LAYER_ROW_HEIGHT: f32 = 40.0;
pub const LAYER_INDENT: f32 = 14.0;
/// The panel's colours, `0xRRGGBB` (stand-ins).
pub const BACKGROUND: u32 = 0x3F3F3F;
pub const SELECTED: u32 = 0x4A6EA8;
pub const DIVIDER: u32 = 0x2C2C2C;

/// The panel's fixed numbers and colours, for an interface to read once.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PanelLayout {
    pub width: f32,
    pub row_height: f32,
    pub property_height: f32,
    pub tool_share: f32,
    pub layer_row_height: f32,
    pub layer_indent: f32,
    pub background: u32,
    pub selected: u32,
    pub divider: u32,
}

/// The panel's fixed numbers and colours.
#[uniffi::export]
pub fn panel_layout() -> PanelLayout {
    PanelLayout {
        width: PANEL_WIDTH,
        row_height: ROW_HEIGHT,
        property_height: PROPERTY_HEIGHT,
        tool_share: TOOL_SHARE,
        layer_row_height: LAYER_ROW_HEIGHT,
        layer_indent: LAYER_INDENT,
        background: BACKGROUND,
        selected: SELECTED,
        divider: DIVIDER,
    }
}

/// Where the logarithm of a log slider whose range starts at 0 begins: 0 itself sits at the track's
/// left (measured on stabilization, 0..100, on the tablet and the desktop: 2, 5 and 10 fill 40, 61
/// and 76 px of the desktop's 128 px track, 5 fills 99 of the tablet's 208; a logarithm from 0.3165
/// to 0.3269 fits them all).
pub const LOG_FROM_ZERO: f32 = 0.32;

/// The bottom of a log slider's logarithm: its own least value, or `LOG_FROM_ZERO` for one from 0.
fn log_bottom(min: f32, max: f32, log: bool) -> Option<f32> {
    let bottom = if min > 0.0 { min } else { LOG_FROM_ZERO };
    (log && max > bottom).then_some(bottom)
}

/// Where `value` sits along a slider row's track, 0..1 (a log slider by its value's logarithm).
#[uniffi::export]
pub fn slider_position(min: f32, max: f32, log: bool, value: f32) -> f32 {
    if !(min.is_finite() && max.is_finite() && value.is_finite()) || max <= min {
        return 0.0;
    }
    let v = value.clamp(min, max);
    let t = match log_bottom(min, max, log) {
        Some(b) if v <= b => 0.0,
        Some(b) => (v / b).ln() / (max / b).ln(),
        None => (v - min) / (max - min),
    };
    t.clamp(0.0, 1.0)
}

/// The value at `position` (0..1) along a slider row's track, to its step.
#[uniffi::export]
pub fn slider_value(min: f32, max: f32, step: f32, log: bool, position: f32) -> f32 {
    if !(min.is_finite() && max.is_finite()) || max <= min {
        return min;
    }
    let t = if position.is_finite() { position.clamp(0.0, 1.0) } else { 0.0 };
    let v = match log_bottom(min, max, log) {
        // a range from 0: the track's left end is 0 itself
        Some(_) if t <= 0.0 => min,
        Some(b) => b * (max / b).powf(t),
        None => min + (max - min) * t,
    };
    let v = if step.is_finite() && step > 0.0 { (v / step).round() * step } else { v };
    v.clamp(min, max)
}

/// A name in a list, and whether it is the chosen one.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PanelItem {
    pub name: String,
    pub selected: bool,
}

/// The tools, the tool in hand's groups and the chosen group's sub tools.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ToolPanel {
    pub tools: Vec<PanelItem>,
    pub groups: Vec<PanelItem>,
    pub sub_tools: Vec<PanelItem>,
}

/// A property row's control.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum Control {
    /// A number between `min` and `max` in steps of `step` (a log slider for sizes), shown with
    /// `unit`.
    Slider {
        min: f32,
        max: f32,
        step: f32,
        value: f32,
        unit: String,
        log: bool,
    },
    Toggle {
        on: bool,
    },
    Choice {
        options: Vec<String>,
        selected: u32,
    },
    /// A row of icon buttons, one chosen.
    Buttons {
        icons: Vec<Icon>,
        selected: u32,
    },
    /// Icon buttons each on or off.
    Flags {
        icons: Vec<Icon>,
        on: Vec<bool>,
    },
    /// Cells lit up to a level, and the number they stand for (typed after the arrow).
    Levels {
        cells: u32,
        lit: u32,
        value: f32,
    },
    /// A gradient's look: its colours along it (`0xAARRGGBB`, evenly spaced).
    Gradient {
        /// Its nodes' places (0..1) and colours (`0xAARRGGBB`), and the chosen one.
        places: Vec<f32>,
        node_colours: Vec<u32>,
        chosen: u32,
        colours: Vec<u32>,
    },
    /// Colour swatches (`0xRRGGBB`), one chosen.
    Swatches {
        colours: Vec<u32>,
        selected: u32,
    },
    /// Radio buttons a line each, one chosen; those in `off` greyed (not built).
    Radio {
        options: Vec<String>,
        selected: u32,
        off: Vec<u32>,
    },
    /// The label alone (a heading over the rows after it).
    Label,
    /// A 3D layer's object list row: its picture, whether it is chosen, shown (none: always), locked
    /// and can be picked on the canvas (none: never could).
    Entry {
        icon: Icon,
        picked: bool,
        shown: Option<bool>,
        locked: bool,
        selectable: Option<bool>,
    },
    /// The ball a light's direction is dragged on: where the light comes from, right and up of the
    /// ball's middle (-1..1), from the front or from behind.
    Ball {
        x: f32,
        y: f32,
        front: bool,
    },
}

/// A keyed setting's key button (the official help): its key at the frame shown, whole or of only
/// some of the row's parts (none: neither), the colour it is drawn in, and whether the row has keys
/// before and after that frame to go to.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct KeyMark {
    pub whole: bool,
    pub part: bool,
    pub colour: u32,
    pub before: bool,
    pub after: bool,
}

/// A row of the tool settings panel: the item it shows, its label and its control.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PropertyRow {
    pub item: u32,
    pub label: String,
    pub control: Control,
    /// The checkbox before the label that turns the setting on (none: it has none).
    pub check: Option<bool>,
    /// Greyed when false (off, or not something the app does yet).
    pub enabled: bool,
    /// A "+" before the row showing the rows under it (open or not); none: it has none.
    pub plus: Option<bool>,
    /// A row under a "+" row, on its tree line (the last one under it or not).
    pub under: Option<bool>,
    /// The key button at its right (none: it has none).
    pub key: Option<KeyMark>,
}

impl PropertyRow {
    fn new(item: u32, label: &str, control: Control) -> PropertyRow {
        PropertyRow {
            item,
            label: label.to_owned(),
            control,
            check: None,
            enabled: true,
            plus: None,
            under: None,
            key: None,
        }
    }

    fn keyed(self, key: KeyMark) -> PropertyRow {
        PropertyRow { key: Some(key), ..self }
    }

    fn plus(self, open: bool) -> PropertyRow {
        PropertyRow { plus: Some(open), ..self }
    }

    fn under(self, last: bool) -> PropertyRow {
        PropertyRow { under: Some(last), ..self }
    }

    fn checked(self, on: bool) -> PropertyRow {
        PropertyRow { check: Some(on), enabled: on, ..self }
    }

    fn greyed(self) -> PropertyRow {
        PropertyRow { enabled: false, ..self }
    }

    /// Greyed when `grey`.
    fn greyed_if(self, grey: bool) -> PropertyRow {
        PropertyRow { enabled: self.enabled && !grey, ..self }
    }

    /// Whether the row shows a slider (such rows stand taller in the mouse sizes).
    pub fn has_slider(&self) -> bool {
        matches!(self.control, Control::Slider { .. })
    }
}

/// The panel's lists as they stand.
pub fn tool_panel(e: &Editor) -> ToolPanel {
    let set = e.tools();
    let tools = set
        .tools
        .iter()
        .enumerate()
        .map(|(i, t)| PanelItem { name: t.name.clone(), selected: i == set.current() })
        .collect();
    let (groups, sub_tools) = match set.tool() {
        Some(t) => {
            let groups =
                t.groups.iter().enumerate().map(|(i, g)| PanelItem { name: g.name.clone(), selected: i == t.selected });
            let subs = t.group().map_or(Vec::new(), |g| {
                g.sub_tools
                    .iter()
                    .enumerate()
                    .map(|(i, s)| PanelItem { name: s.name.clone(), selected: i == g.selected })
                    .collect()
            });
            (groups.collect(), subs)
        }
        None => (Vec::new(), Vec::new()),
    };
    ToolPanel { tools, groups, sub_tools }
}

/// The colour jitter's dab-by-dab hue amount reaches this far either way, degrees.
pub const JITTER_HUE: f32 = 360.0;
/// Its saturation and luminosity amounts reach this far either way, percent.
pub const JITTER_SHADE: f32 = 100.0;

fn slider(min: f32, max: f32, step: f32, value: f32, unit: &str) -> Control {
    Control::Slider { min, max, step, value: value.clamp(min, max), unit: unit.to_owned(), log: false }
}

/// A slider whose track runs by the value's logarithm (measured: brush and particle sizes,
/// thickness, the fixed interval, starting and ending lengths, stabilization).
pub(crate) fn log_slider(min: f32, max: f32, step: f32, value: f32, unit: &str) -> Control {
    Control::Slider { min, max, step, value: value.clamp(min, max), unit: unit.to_owned(), log: true }
}

fn choice<T: Copy + PartialEq>(all: &[T], now: T, name: impl Fn(T) -> &'static str) -> Control {
    Control::Choice {
        options: all.iter().map(|v| name(*v).to_owned()).collect(),
        selected: all.iter().position(|v| *v == now).unwrap_or(0) as u32,
    }
}

const AA_NAMES: [&str; 4] = ["None", "Weak", "Middle", "Strong"];
const GAP_NAMES: [&str; 4] = ["Fixed", "Wide", "Normal", "Narrow"];
const MIXING_NAMES: [&str; 4] = ["None", "Blend", "Running color", "Smear"];
const REPEAT_NAMES: [&str; 6] = ["Repeat", "Reverse", "No repeat", "Random", "Once", "Random once"];
const TEXTURE_MODE_NAMES: [&str; 10] = [
    "Normal",
    "Multiply",
    "Subtract",
    "Compare",
    "Outline",
    "Overlay",
    "Color dodge",
    "Color burn",
    "Hard mix",
    "Height",
];
const STAB_MODE_NAMES: [&str; 2] = ["More when slow", "Less when fast"];
/// The hardness control's five steps.
const HARDNESS_STEP_NAMES: [&str; 5] = ["1", "2", "3", "4", "5"];
const TARGET_NAMES: [&str; 3] = ["Main and sub", "Main", "Sub"];
const VECTOR_ERASER_NAMES: [&str; 4] = ["Off", "Touched areas", "Up to crossing", "Whole line"];

/// The paper list: none, our papers, then the papers brought in with sub tool files.
/// Whether row `id` picks a paper texture ("None" first).
pub(crate) fn is_paper_choice(id: u32) -> bool {
    id == item::TEXTURE || id == item::DUAL_TEXTURE
}

fn paper_choice(t: &Texture) -> Control {
    let added = materials::added_papers();
    let mut options = vec!["None".to_owned()];
    options.extend(PAPER_NAMES.iter().map(|n| (*n).to_owned()));
    options.extend(added.iter().map(|(_, n)| n.clone()));
    let selected = match t.paper {
        None => 0,
        Some(p) if p >= materials::ADDED => {
            added.iter().position(|(i, _)| *i == p).map_or(0, |k| (paper::COUNT + 1 + k) as u32)
        }
        Some(p) => u32::from(p) + 1,
    };
    Control::Choice { options, selected }
}

/// The row for `id` with the settings `s`, if it is one this panel knows.
pub(crate) fn palette_row(id: u32, s: &BrushSettings) -> Option<PropertyRow> {
    let (label, control) = match id {
        item::SIZE => (
            "Brush size",
            Control::Slider {
                min: MIN_SIZE,
                max: MAX_SIZE,
                step: 0.1,
                value: s.size_px(),
                unit: "px".into(),
                log: true,
            },
        ),
        item::OPACITY => ("Opacity", slider(0.0, 100.0, 1.0, s.ink.opacity, "%")),
        item::ANTI_ALIASING => (
            "Anti-aliasing",
            choice(&AntiAliasing::ALL, s.anti_aliasing, |a| AA_NAMES.get(a.code() as usize).copied().unwrap_or("")),
        ),
        item::BLEND_MODE => ("Blending mode", choice(&BlendMode::ALL, s.ink.blend, BlendMode::name)),
        item::STABILIZATION => {
            ("Stabilization", log_slider(0.0, 100.0, 1.0, f32::from(s.correction.stabilization), ""))
        }
        item::STABILIZATION_BY_SPEED => ("Adjust by speed", Control::Toggle { on: s.correction.by_speed }),
        item::STABILIZATION_MODE => (
            "Stabilization mode",
            choice(&[StabilizationMode::MoreWhenSlow, StabilizationMode::LessWhenFast], s.correction.mode, |m| {
                if m == StabilizationMode::MoreWhenSlow { STAB_MODE_NAMES[0] } else { STAB_MODE_NAMES[1] }
            }),
        ),
        item::TAPER => ("Taper", slider(0.0, 10.0, 1.0, s.correction.taper, "")),
        item::TEXTURE => ("Texture", paper_choice(&s.texture)),
        item::TEXTURE_DENSITY => ("Texture density", slider(1.0, 100.0, 1.0, s.texture.density, "")),
        item::SIZE_ON_SCREEN => ("Size on screen", Control::Toggle { on: s.size_on_screen }),
        item::FLOW => ("Brush density", slider(1.0, 100.0, 1.0, s.tip.flow, "")),
        item::HARDNESS => (
            "Hardness",
            Control::Choice {
                options: HARDNESS_STEP_NAMES.iter().map(|n| (*n).to_owned()).collect(),
                selected: hardness_step(s.tip.hardness) as u32,
            },
        ),
        item::GAP => {
            ("Gap", choice(&Gap::ALL, s.stroke.gap, |g| GAP_NAMES.get(g.code() as usize).copied().unwrap_or("")))
        }
        item::INTERVAL => ("Interval", log_slider(0.1, 2000.0, 0.1, s.stroke.interval, "%")),
        item::CONTINUOUS => ("Continuous spraying", Control::Toggle { on: s.stroke.continuous }),
        item::THICKNESS => ("Thickness", log_slider(1.0, 1000.0, 1.0, s.tip.thickness, "%")),
        item::THICKNESS_DIRECTION => (
            "Direction",
            Control::Choice {
                options: vec!["Horizontal".into(), "Vertical".into()],
                selected: u32::from(s.tip.vertical),
            },
        ),
        item::ANGLE => ("Angle", slider(0.0, 360.0, 1.0, s.tip.direction.angle, "°")),
        item::PARTICLE_ANGLE | item::PARTICLE_DIRECTION => {
            ("Particle direction", slider(0.0, 360.0, 1.0, s.spray.direction.angle, "°"))
        }
        item::REPEAT => (
            "Repeat method",
            choice(&Repeat::ALL, s.stroke.repeat, |r| REPEAT_NAMES.get(r.code() as usize).copied().unwrap_or("")),
        ),
        item::MIXING => (
            "Color mixing",
            choice(&ColourMixing::ALL, s.ink.mixing, |m| {
                MIXING_NAMES.get(ColourMixing::ALL.iter().position(|x| *x == m).unwrap_or(0)).copied().unwrap_or("")
            }),
        ),
        item::PAINT_AMOUNT => ("Amount of paint", slider(0.0, 100.0, 1.0, s.ink.paint_amount, "")),
        item::PAINT_DENSITY => ("Density of paint", slider(0.0, 100.0, 1.0, s.ink.paint_density, "")),
        item::COLOUR_STRETCH => ("Color stretch", slider(0.0, 100.0, 1.0, s.ink.colour_stretch, "")),
        item::BLUR_QUALITY => (
            "Blending quality",
            Control::Choice {
                options: vec!["Normal".into(), "High quality".into()],
                selected: u32::from(s.ink.high_quality_blur),
            },
        ),
        item::BLUR => ("Intensity of blur", slider(0.0, 200.0, 0.1, s.ink.blur.pixels(), "px")),
        item::JITTER => ("Change tip color", Control::Toggle { on: s.jitter.per_dab }),
        // the dab-by-dab amounts go below zero too (a sub tool may carry a negative one)
        item::HUE => ("Hue", slider(-JITTER_HUE, JITTER_HUE, 1.0, s.jitter.hue, "°")),
        item::SATURATION => ("Saturation", slider(-JITTER_SHADE, JITTER_SHADE, 1.0, s.jitter.saturation, "%")),
        item::LUMINOSITY => ("Luminosity", slider(-JITTER_SHADE, JITTER_SHADE, 1.0, s.jitter.luminosity, "%")),
        item::SPRAY => ("Spraying effect", Control::Toggle { on: s.spray.on }),
        item::PARTICLE_SIZE => (
            "Particle size",
            log_slider(0.1, 2000.0, 0.1, s.spray.size.pixels(), if s.spray.size_linked { "%" } else { "px" }),
        ),
        item::PARTICLE_DENSITY => ("Particle density", slider(1.0, 16.0, 1.0, s.spray.density, "")),
        item::SPRAY_BIAS => ("Spray deviation", slider(-100.0, 100.0, 1.0, s.spray.bias, "")),
        item::POST_CORRECTION => (
            "Post correction",
            slider(0.0, 100.0, 1.0, if s.correction.post { s.correction.post_strength } else { 0.0 }, ""),
        ),
        item::WATER_EDGE => ("Watercolor edge", Control::Toggle { on: s.water_edge.on }),
        item::WATER_EDGE_WIDTH => ("Edge width", slider(1.0, 20.0, 0.1, s.water_edge.width.pixels(), "px")),
        item::WATER_EDGE_OPACITY => ("Edge opacity", slider(0.0, 100.0, 1.0, s.water_edge.opacity, "")),
        item::WATER_EDGE_DARKNESS => ("Edge darkness", slider(0.0, 100.0, 1.0, s.water_edge.darkness, "")),
        item::WATER_EDGE_BLUR => ("Edge blur", slider(0.0, 50.0, 0.1, s.water_edge.blur.pixels(), "px")),
        item::WATER_EDGE_STRENGTH => ("Edge strength", slider(0.0, 100.0, 1.0, s.water_edge.strength, "")),
        item::WATER_EDGE_VIVIDNESS => ("Edge vividness", slider(0.0, 100.0, 1.0, s.water_edge.vividness, "")),
        item::VECTOR_ERASER => (
            "Vector eraser",
            Control::Choice {
                options: VECTOR_ERASER_NAMES.iter().map(|n| (*n).to_owned()).collect(),
                selected: if s.erase.vector_eraser { (s.erase.vector_kind.clamp(0, 2) + 1) as u32 } else { 0 },
            },
        ),
        item::ERASE_ALL_LAYERS => ("Erase all layers", Control::Toggle { on: s.erase.all_layers }),
        item::VECTOR_MAGNET => ("Vector magnet", Control::Toggle { on: s.correction.vector_magnet }),
        item::JITTER_TARGET => (
            "Change",
            choice(&[JitterTarget::Both, JitterTarget::Main, JitterTarget::Sub], s.jitter.target, |t| {
                TARGET_NAMES.get(t.code() as usize).copied().unwrap_or("")
            }),
        ),
        item::DUAL_TEXTURE => ("2 - Texture", paper_choice(&s.dual.texture)),
        item::DUAL_TEXTURE_DENSITY => ("2 - Texture density", slider(1.0, 100.0, 1.0, s.dual.texture.density, "")),
        item::DUAL_SIZE => (
            "2 - Brush size",
            log_slider(0.1, 2000.0, 0.1, s.dual.size.pixels(), if s.dual.size_linked { "%" } else { "px" }),
        ),
        item::DUAL_FLOW => ("2 - Brush density", slider(1.0, 100.0, 1.0, s.dual.tip.flow, "")),
        item::DUAL_SPRAY => ("2 - Spraying effect", Control::Toggle { on: s.dual.spray.on }),
        item::DUAL_PARTICLE_SIZE => {
            ("2 - Particle size", log_slider(0.1, 2000.0, 0.1, s.dual.spray.size.pixels(), "px"))
        }
        item::DUAL_PARTICLE_DENSITY => ("2 - Particle density", slider(1.0, 16.0, 1.0, s.dual.spray.density, "")),
        item::DUAL_SPRAY_BIAS => ("2 - Spray deviation", slider(-100.0, 100.0, 1.0, s.dual.spray.bias, "")),
        item::DUAL_PARTICLE_DIRECTION => {
            ("2 - Particle direction", slider(0.0, 360.0, 1.0, s.dual.spray.direction.angle, "°"))
        }
        _ => return None,
    };
    // (a picture's edge is its own)
    let idle = id == item::HARDNESS && !s.tip.is_circle();
    Some(PropertyRow::new(id, label, control).greyed_if(idle))
}

fn buttons(icons: &[Icon], selected: usize) -> Control {
    Control::Buttons { icons: icons.to_vec(), selected: selected as u32 }
}

const AA_ICONS: [Icon; 4] = [Icon::AaNone, Icon::AaWeak, Icon::AaMiddle, Icon::AaStrong];

/// A `0xRRGGBB` of `c`.
fn rgb(c: craftstudiopaint_engine::colour::Rgba) -> u32 {
    c.rgb_hex()
}

/// The rows of a tool that lays no strokes.
fn op_rows(op: &OpSettings, e: &Editor) -> Vec<PropertyRow> {
    // a text being typed shows its own list (measured)
    let shown = match op {
        OpSettings::Text(_) if e.editing_text_box().is_some() => {
            craftstudiopaint_engine::optools::TextTool::editing_shown()
        }
        _ => op.shown(),
    };
    op_rows_of(op, e, shown)
}

/// Rows `shown` of a tool that lays no strokes, in that order (the ones it has).
pub(crate) fn op_rows_of(op: &OpSettings, e: &Editor, shown: Vec<u32>) -> Vec<PropertyRow> {
    shown
        .into_iter()
        .filter_map(|id| {
            let row = match (op, id) {
                (OpSettings::Select(s), op::SELECT_MODE) => PropertyRow::new(
                    id,
                    "Selection mode",
                    buttons(&[Icon::SelNew, Icon::SelAdd, Icon::SelRemove, Icon::SelIntersect], s.mode.code() as usize),
                ),
                (OpSettings::Fill(f), op::SELECT_MODE) => PropertyRow::new(
                    id,
                    "Selection mode",
                    buttons(&[Icon::SelNew, Icon::SelAdd, Icon::SelRemove, Icon::SelIntersect], f.mode.code() as usize),
                ),
                (OpSettings::Select(s), op::ASPECT) => {
                    PropertyRow::new(id, "Aspect type", buttons(&[Icon::AspectRatio, Icon::AspectLength], 0))
                        .checked(s.fixed_aspect)
                }
                (OpSettings::Select(s), op::ADJUST_ANGLE) => {
                    PropertyRow::new(id, "Adjust angle after fixed", Control::Toggle { on: s.adjust_angle }).greyed()
                }
                (OpSettings::Select(s), op::MAGNETIC) => {
                    PropertyRow::new(id, "Magnetic lasso", Control::Toggle { on: s.magnetic })
                }
                // its strength's five cells (measured three lit; the others' reach not measured)
                (OpSettings::Select(_), op::MAGNET_LEVEL) => {
                    PropertyRow::new(id, "", Control::Levels { cells: 5, lit: 3, value: 3.0 }).greyed()
                }
                (OpSettings::Select(s), op::MAGNET_VECTOR) => {
                    PropertyRow::new(id, "Snap to vector paths", Control::Toggle { on: s.magnet_vectors })
                }
                // the selection pens: their brush's size, tip, density and stabilization
                (OpSettings::Select(_), item::SIZE | item::HARDNESS | item::FLOW | item::STABILIZATION) => {
                    return palette_row(id, e.settings());
                }
                (OpSettings::Select(s), op::LASSO_MODE) => PropertyRow::new(
                    id,
                    "Lasso selection mode",
                    buttons(&[Icon::LassoSingle, Icon::LassoMulti], usize::from(s.lasso_multi)),
                ),
                (OpSettings::Select(s), item::ANTI_ALIASING) => {
                    PropertyRow::new(id, "Anti-aliasing", buttons(&AA_ICONS, s.anti_aliasing.code() as usize))
                }
                // the target colour's list isn't built: shown greyed with what it starts on
                (OpSettings::Fill(_), op::TARGET_COLOUR) => PropertyRow::new(
                    id,
                    "Target color",
                    Control::Choice { options: vec!["Clear and part clear".to_owned()], selected: 0 },
                )
                .greyed(),
                (OpSettings::Select(_), op::TARGET_COLOUR) => PropertyRow::new(
                    id,
                    "Target color",
                    Control::Choice { options: vec!["Closed areas but clear".to_owned()], selected: 0 },
                )
                .greyed(),
                // Shrink selection's settings, fixed as they start (not yet settable)
                (OpSettings::Select(_), op::CLOSE_GAP) => PropertyRow::new(
                    id,
                    "Close gap",
                    Control::Levels { cells: GAP_STEPS.len() as u32, lit: gap_cells(2.0) as u32, value: 2.0 },
                )
                .checked(true)
                .greyed(),
                (OpSettings::Select(_), op::TOLERANCE) => {
                    PropertyRow::new(id, "Tolerance", slider(0.0, 100.0, 0.1, 0.0, "")).greyed()
                }
                (OpSettings::Select(_), op::AREA_SCALING) => {
                    PropertyRow::new(id, "Area scaling", slider(-100.0, 100.0, 1.0, 10.0, "px")).checked(false).greyed()
                }
                (OpSettings::Select(_), op::REFER_MULTIPLE) => PropertyRow::new(
                    id,
                    "Refer multiple",
                    buttons(&[Icon::ReferAll, Icon::ReferReference, Icon::ReferSelected, Icon::ReferFolder], 0),
                )
                .checked(true)
                .greyed(),
                (OpSettings::Select(_), op::VECTOR_PATH) => {
                    PropertyRow::new(id, "Fill up to vector path", Control::Toggle { on: false }).greyed()
                }
                (OpSettings::Select(_), op::FILL_ANTI_ALIASING) => {
                    PropertyRow::new(id, "Anti-aliasing", Control::Toggle { on: false }).greyed()
                }
                (OpSettings::Fill(f), op::LASSO_MODE) => PropertyRow::new(
                    id,
                    "Lasso selection mode",
                    buttons(&[Icon::LassoSingle, Icon::LassoMulti], usize::from(f.lasso_multi)),
                ),
                (OpSettings::Fill(f), item::SIZE) => {
                    PropertyRow::new(id, "Brush Size", slider(1.0, 1000.0, 0.1, f.size, ""))
                }
                (OpSettings::Fill(f), op::CONNECTED) => {
                    PropertyRow::new(id, "Apply to connected pixels only", Control::Toggle { on: f.connected })
                }
                (OpSettings::Fill(f), op::CLOSE_GAP) => PropertyRow::new(
                    id,
                    "Close gap",
                    Control::Levels {
                        cells: GAP_STEPS.len() as u32,
                        lit: gap_cells(f.close_gap) as u32,
                        value: f.close_gap,
                    },
                )
                .checked(f.close_gap_on),
                (OpSettings::Fill(f), op::TOLERANCE) => {
                    PropertyRow::new(id, "Tolerance", slider(0.0, 100.0, 0.1, f.tolerance, ""))
                }
                (OpSettings::Fill(f), op::AREA_SCALING) => {
                    PropertyRow::new(id, "Area scaling", slider(-MAX_SCALING, MAX_SCALING, 1.0, f.scaling, "px"))
                        .checked(f.scaling_on)
                }
                (OpSettings::Fill(f), op::REFER_MULTIPLE) => PropertyRow::new(
                    id,
                    "Refer multiple",
                    buttons(
                        &[Icon::ReferAll, Icon::ReferReference, Icon::ReferSelected, Icon::ReferFolder],
                        Refer::ALL.iter().position(|r| *r == f.refer).unwrap_or(0),
                    ),
                )
                .checked(f.refer_multiple),
                (OpSettings::Fill(f), op::VECTOR_PATH) => {
                    PropertyRow::new(id, "Fill up to vector path", Control::Toggle { on: f.vector_path })
                }
                (OpSettings::Fill(f), item::OPACITY) => {
                    PropertyRow::new(id, "Opacity", slider(0.0, 100.0, 1.0, f.opacity, ""))
                }
                (OpSettings::Fill(f), op::FILL_ANTI_ALIASING) => {
                    PropertyRow::new(id, "Anti-aliasing", Control::Toggle { on: f.anti_aliasing })
                }
                // the freeform gradient's: what becomes of black and clear edge pixels, and its
                // output curve (its graph not built: the row only names it)
                (OpSettings::Fill(f), op::BLACK) => PropertyRow::new(id, "Black", freeform_choice(f.black)),
                (OpSettings::Fill(f), op::TRANSPARENT) => {
                    PropertyRow::new(id, "Transparent color", freeform_choice(f.transparent))
                }
                (OpSettings::Fill(_), op::BLEND_GRAPH) => PropertyRow::new(id, "Output Settings", Control::Label),
                (OpSettings::Gradient(g), op::GRADIENT) => {
                    let (main, sub) = (e.colour(), e.sub_colour());
                    let grad = g.gradient(main, sub, (0.0, 0.0), (1.0, 0.0));
                    let argb = |c: craftstudiopaint_engine::colour::Rgba| {
                        ((c.a.clamp(0.0, 1.0) * 255.0).round() as u32) << 24 | c.rgb_hex()
                    };
                    let colours = (0..64).map(|i| argb(grad.colour_at(i as f32 / 63.0))).collect();
                    let places = g.nodes.iter().map(|n| n.at).collect();
                    let node_colours = g.nodes.iter().map(|n| argb(n.resolve(main, sub))).collect();
                    let chosen = u32::try_from(g.node).unwrap_or(0);
                    PropertyRow::new(id, "", Control::Gradient { colours, places, node_colours, chosen })
                }
                (OpSettings::Gradient(g), op::SHAPE) => PropertyRow::new(
                    id,
                    "Shape",
                    buttons(
                        &[Icon::GradLine, Icon::GradCircle, Icon::GradEllipse],
                        [GradientForm::Line, GradientForm::Circle, GradientForm::Ellipse]
                            .iter()
                            .position(|f| *f == g.form)
                            .unwrap_or(0),
                    ),
                ),
                (OpSettings::Gradient(g), op::EDGE) => PropertyRow::new(
                    id,
                    "Edge process",
                    buttons(
                        &[Icon::EdgeNone, Icon::EdgeRepeat, Icon::EdgeReverse, Icon::EdgeNotDraw],
                        EdgeProcess::ALL.iter().position(|x| *x == g.edge).unwrap_or(0),
                    ),
                ),
                (OpSettings::Gradient(g), op::SNAP_ANGLE) => {
                    PropertyRow::new(id, "Snap angle", slider(1.0, 180.0, 1.0, g.snap_step, "°")).checked(g.snap)
                }
                (OpSettings::Gradient(g), op::WHERE) => PropertyRow::new(
                    id,
                    "Where to create",
                    Control::Choice {
                        options: vec!["Draw on editing layer".into(), "Create gradient layer".into()],
                        selected: u32::from(g.new_layer),
                    },
                ),
                (OpSettings::Gradient(g), item::OPACITY) => {
                    PropertyRow::new(id, "Opacity", slider(0.0, 100.0, 1.0, g.opacity, ""))
                }
                (OpSettings::Gradient(g), item::BLEND_MODE) => {
                    PropertyRow::new(id, "Blending mode", choice(&BlendMode::ALL, g.blend, BlendMode::name))
                }
                (OpSettings::LassoFill(t), op::MAGNETIC) => {
                    PropertyRow::new(id, "Magnetic lasso", Control::Toggle { on: t.magnetic }).greyed()
                }
                (OpSettings::LassoFill(t), op::LASSO_MODE) => PropertyRow::new(
                    id,
                    "Lasso selection mode",
                    buttons(&[Icon::LassoSingle, Icon::LassoMulti], usize::from(t.lasso_multi)),
                ),
                (OpSettings::LassoFill(t), item::OPACITY) => {
                    PropertyRow::new(id, "Opacity", slider(0.0, 100.0, 1.0, t.opacity, ""))
                }
                (OpSettings::LassoFill(t), item::BLEND_MODE) => {
                    PropertyRow::new(id, "Blending mode", choice(&BlendMode::ALL, t.blend, BlendMode::name)).greyed()
                }
                (OpSettings::LassoFill(t), item::ANTI_ALIASING) => {
                    PropertyRow::new(id, "Anti-aliasing", buttons(&AA_ICONS, t.anti_aliasing.code() as usize))
                }
                (OpSettings::LassoFill(t), item::STABILIZATION) => {
                    PropertyRow::new(id, "Stabilization", log_slider(0.0, 100.0, 1.0, f32::from(t.stabilization), ""))
                }
                (OpSettings::Text(_), op::APPLY_TO) => {
                    PropertyRow::new(id, "Apply to", buttons(&[Icon::ToolText, Icon::Border], 0)).greyed()
                }
                (OpSettings::Text(t), op::DRAG) => PropertyRow::new(
                    id,
                    "Drag",
                    Control::Choice {
                        options: TEXT_DRAG_NAMES.iter().map(|n| (*n).to_owned()).collect(),
                        selected: u32::from(t.drag.min(2)),
                    },
                ),
                (OpSettings::Text(_), op::TEXT_SELECT_MODE) => {
                    PropertyRow::new(id, "Selection mode", buttons(&[Icon::SelNew, Icon::SelAdd, Icon::Invert], 0))
                }
                (OpSettings::Text(_), op::FONT) => {
                    let name = fonts::chosen(&text_font(e)).info.display();
                    PropertyRow::new(id, "Font", Control::Choice { options: vec![name], selected: 0 })
                }
                // in the preferences' text unit (read: 1 to 1000 pt, converted)
                (OpSettings::Text(t), op::FONT_SIZE) => {
                    let unit = e.prefs().text_unit;
                    PropertyRow::new(
                        id,
                        "Size",
                        Control::Slider {
                            min: unit.from_pt(TEXT_SIZE_MIN),
                            max: unit.from_pt(TEXT_SIZE_MAX),
                            step: 0.1,
                            // while a text is typed, its own (as the rows then show it)
                            value: unit.from_pt(e.editing_text_box().map_or(t.size, |b| {
                                let (from, to) = e.text_selection().unwrap_or((0, 0));
                                b.size_of(from, to)
                            })),
                            unit: unit.name().into(),
                            log: true,
                        },
                    )
                }
                (OpSettings::Text(t), op::STYLE) => PropertyRow::new(
                    id,
                    "Style",
                    Control::Flags {
                        icons: vec![Icon::Bold, Icon::Italic, Icon::Underline, Icon::Strike],
                        on: {
                            // while a text is typed: the selected characters' styles (nothing
                            // selected: the whole text's)
                            let tool = [t.bold, t.italic, t.underline, t.strike];
                            (0..4u8)
                                .map(|i| {
                                    e.text_style_on(i).unwrap_or(tool.get(usize::from(i)).copied().unwrap_or(false))
                                })
                                .collect()
                        },
                    },
                ),
                (OpSettings::Text(t), op::ALIGNMENT) => PropertyRow::new(
                    id,
                    "Alignment",
                    buttons(
                        &[Icon::AlignLeft, Icon::AlignCentre, Icon::AlignRight],
                        usize::from(e.editing_text_box().map_or(t.alignment, |b| b.align.code())),
                    ),
                ),
                // while a text is typed: whether it is a box its lines wrap in (measured: a dragged
                // box ticks it; off, the lines run as typed)
                (OpSettings::Text(t), op::WRAP) => {
                    let row = PropertyRow::new(
                        id,
                        "Wrap text at frame",
                        Control::Toggle { on: e.editing_text_box().map_or(t.wrap, |b| b.frame_size().is_some()) },
                    );
                    // a text round a circle wraps nowhere
                    if text_circular(e, t) { row.greyed() } else { row }
                }
                // under Wrap text at frame (measured: four buttons, live once it is ticked)
                (OpSettings::Text(_), op::JUSTIFY) => {
                    let b = e.editing_text_box();
                    let row = PropertyRow::new(
                        id,
                        "Justify",
                        Control::Buttons {
                            icons: vec![Icon::JustifyLeft, Icon::JustifyCentre, Icon::JustifyRight, Icon::JustifyAll],
                            selected: b.and_then(|b| b.justify).map_or(u32::MAX, u32::from),
                        },
                    );
                    // live in a box across (not built down the page)
                    if b.is_some_and(|b| b.frame_size().is_some() && !b.vertical) { row } else { row.greyed() }
                }
                (OpSettings::Text(_), op::TEXT_ANTI_ALIASING) => {
                    PropertyRow::new(id, "Anti-aliasing", Control::Choice { options: vec!["On".into()], selected: 0 })
                        .greyed()
                }
                (OpSettings::Text(_), op::TEXT_LIST) => {
                    PropertyRow::new(id, "", Control::Choice { options: vec!["Text list".into()], selected: 0 })
                }
                // the Reading rows: the selected characters' reading (while a text is typed), else
                // the look new readings take
                (OpSettings::Text(t), op::READING..=op::READING_SPACE_VALUE) => reading_row(e, t, id)?,
                (OpSettings::Text(t), op::CIRCULAR) => {
                    PropertyRow::new(id, "Circular text", Control::Toggle { on: text_circular(e, t) })
                }
                // under Circular text (live while it is on): the radius, the direction, spaced evenly
                (OpSettings::Text(t), op::CIRCLE_RADIUS | op::CIRCLE_DIRECTION | op::CIRCLE_EVEN) => {
                    let c = e.editing_text_box().and_then(|b| b.circle);
                    let (radius, clockwise, even) =
                        c.map_or((t.radius, t.clockwise, t.even), |c| (c.r(), c.clockwise, c.even));
                    let row = match id {
                        op::CIRCLE_RADIUS => PropertyRow::new(
                            id,
                            "Radius",
                            Control::Slider {
                                min: craftstudiopaint_engine::text::CIRCLE_MIN,
                                max: craftstudiopaint_engine::text::CIRCLE_MAX,
                                step: 0.1,
                                value: radius,
                                unit: String::new(),
                                log: true,
                            },
                        ),
                        op::CIRCLE_DIRECTION => PropertyRow::new(
                            id,
                            "Direction",
                            Control::Choice {
                                options: CIRCLE_DIRECTION_NAMES.iter().map(|n| (*n).to_owned()).collect(),
                                selected: u32::from(!clockwise),
                            },
                        ),
                        _ => PropertyRow::new(id, "Space evenly", Control::Toggle { on: even }),
                    };
                    if text_circular(e, t) { row } else { row.greyed() }
                }
                (OpSettings::Text(t), op::DIRECTION) => PropertyRow::new(
                    id,
                    "Text direction",
                    buttons(
                        &[Icon::TextHorizontal, Icon::TextVertical],
                        usize::from(e.editing_text_box().map_or(t.vertical, |b| b.vertical)),
                    ),
                ),
                (OpSettings::Text(t), op::TEXT_COLOUR) => PropertyRow::new(
                    id,
                    "Text color",
                    Control::Swatches {
                        colours: vec![rgb(e.colour()), rgb(e.sub_colour()), rgb(t.own)],
                        selected: match t.colour {
                            TextColour::Main => 0,
                            TextColour::Sub => 1,
                            TextColour::Own => 2,
                        },
                    },
                ),
                (OpSettings::Text(_), op::TEXT_MODE) => {
                    PropertyRow::new(id, "Mode", Control::Choice { options: vec!["Scale/Rotate".into()], selected: 0 })
                        .greyed()
                }
                (OpSettings::Text(t), op::KEEP_ASPECT) => {
                    PropertyRow::new(id, "Keep aspect ratio", Control::Toggle { on: t.keep_aspect }).greyed()
                }
                _ => return None,
            };
            Some(row)
        })
        .collect()
}

/// How far (px) a fill's area may grow or shrink.
const MAX_SCALING: f32 = 20.0;

/// The freeform gradient's choices for black and clear edge pixels, in their stored order.
pub const FREEFORM_CHOICES: [&str; 3] = ["Do not include", "Include", "Replace with drawing color"];

fn freeform_choice(v: u8) -> Control {
    Control::Choice {
        options: FREEFORM_CHOICES.iter().map(|s| (*s).to_owned()).collect(),
        selected: u32::from(v.min(2)),
    }
}

/// Sets item `id` of a tool that lays no strokes to `value` (a slider's number, a toggle's 0 or
/// 1, a choice's or button's index).
fn set_op(op: &mut OpSettings, id: u32, value: f32, text_unit: TextUnit) -> bool {
    let on = value >= 0.5;
    let index = value.round().max(0.0) as usize;
    match (op, id) {
        (OpSettings::Select(s), op::SELECT_MODE) => s.mode = SelectMode::from_code(index as i32),
        (OpSettings::Select(s), op::LASSO_MODE) => s.lasso_multi = index == 1,
        (OpSettings::Select(s), op::MAGNETIC) => s.magnetic = value >= 0.5,
        (OpSettings::Select(s), op::MAGNET_VECTOR) => s.magnet_vectors = value >= 0.5,
        (OpSettings::Select(s), op::INTERLOCK) => s.interlock = on,
        (OpSettings::Select(s), op::START_CENTRE) => s.start_centre = on,
        (OpSettings::Select(s), item::ANTI_ALIASING) => s.anti_aliasing = AntiAliasing::from_code(index as i32),
        (OpSettings::Select(_), op::ASPECT) => {}
        (OpSettings::Fill(f), op::CONNECTED) => f.connected = on,
        (OpSettings::Fill(f), op::SELECT_MODE) => f.mode = SelectMode::from_code(index as i32),
        (OpSettings::Fill(f), op::LASSO_MODE) => f.lasso_multi = index == 1,
        (OpSettings::Fill(f), item::SIZE) => f.size = value.clamp(1.0, 1000.0),
        (OpSettings::Fill(f), op::CLOSE_GAP) => f.close_gap = value.clamp(MIN_GAP, MAX_GAP),
        (OpSettings::Fill(f), op::TOLERANCE) => f.tolerance = value.clamp(0.0, 100.0),
        (OpSettings::Fill(f), op::AREA_SCALING) => f.scaling = value.clamp(-MAX_SCALING, MAX_SCALING).round(),
        (OpSettings::Fill(f), op::SCALING_MODE) => f.scale_mode = ScaleMode::from_code(index as i32),
        (OpSettings::Fill(f), op::REFER_MULTIPLE) => f.refer = Refer::ALL.get(index).copied().unwrap_or(Refer::All),
        (OpSettings::Fill(f), op::VECTOR_PATH) => f.vector_path = on,
        (OpSettings::Fill(f), item::OPACITY) => f.opacity = value.clamp(0.0, 100.0).round(),
        (OpSettings::Fill(f), op::FILL_ANTI_ALIASING) => f.anti_aliasing = on,
        (OpSettings::Fill(f), op::BLACK) => f.black = index.min(2) as u8,
        (OpSettings::Fill(f), op::TRANSPARENT) => f.transparent = index.min(2) as u8,
        (OpSettings::Gradient(g), op::SHAPE) => {
            // the ellipse isn't built: it stays as it was
            g.form = match index {
                0 => GradientForm::Line,
                1 => GradientForm::Circle,
                _ => return false,
            }
        }
        (OpSettings::Gradient(g), op::EDGE) => {
            g.edge = EdgeProcess::ALL.get(index).copied().unwrap_or(EdgeProcess::NoRepeat)
        }
        (OpSettings::Gradient(g), op::SNAP_ANGLE) => g.snap_step = value.clamp(1.0, 180.0).round(),
        (OpSettings::Gradient(g), op::WHERE) => g.new_layer = index == 1,
        (OpSettings::Gradient(g), item::OPACITY) => g.opacity = value.clamp(0.0, 100.0).round(),
        (OpSettings::Gradient(g), item::BLEND_MODE) => {
            g.blend = BlendMode::ALL.get(index).copied().unwrap_or(BlendMode::Normal)
        }
        (OpSettings::Text(t), op::FONT_SIZE) => t.size = text_size(value, text_unit),
        (OpSettings::Text(t), op::ALIGNMENT) => t.alignment = index.min(2) as u8,
        (OpSettings::Text(t), op::DRAG) => t.drag = index.min(2) as u8,
        (OpSettings::Text(t), op::WRAP) => t.wrap = on,
        (OpSettings::Text(t), op::DIRECTION) => t.vertical = index == 1,
        (OpSettings::Text(t), op::CIRCULAR) => t.circular = on,
        (OpSettings::Text(t), op::CIRCLE_RADIUS) => {
            t.radius = value.clamp(craftstudiopaint_engine::text::CIRCLE_MIN, craftstudiopaint_engine::text::CIRCLE_MAX)
        }
        (OpSettings::Text(t), op::CIRCLE_DIRECTION) => t.clockwise = index == 0,
        (OpSettings::Text(t), op::CIRCLE_EVEN) => t.even = on,
        (OpSettings::Text(t), op::READING_SIZE..=op::READING_SPACE_VALUE) => {
            set_reading_row(&mut t.reading, id, value, text_unit)
        }
        (OpSettings::Text(t), op::TEXT_COLOUR) => {
            t.colour = match index {
                0 => TextColour::Main,
                1 => TextColour::Sub,
                _ => TextColour::Own,
            }
        }
        (OpSettings::Text(_), op::FONT | op::TEXT_SELECT_MODE) => {}
        (OpSettings::LassoFill(t), op::LASSO_MODE) => t.lasso_multi = index == 1,
        (OpSettings::LassoFill(t), item::OPACITY) => t.opacity = value.clamp(0.0, 100.0).round(),
        (OpSettings::LassoFill(t), item::ANTI_ALIASING) => t.anti_aliasing = AntiAliasing::from_code(index as i32),
        (OpSettings::LassoFill(t), item::STABILIZATION) => t.stabilization = value.clamp(0.0, 100.0).round() as u8,
        _ => return false,
    }
    true
}

/// Turns the checkbox of row `id` on or off.
pub fn set_check(e: &mut Editor, id: u32, on: bool) -> bool {
    if crate::detail::set_check(e, id, on) {
        return true;
    }
    if (comic_item::BALLOON..comic_item::STREAM_END).contains(&id) {
        return set_comic_check(e, id, on);
    }
    if (correct_item::SIMPLIFY..=correct_item::LAST).contains(&id) {
        return set_correct_check(e, id, on);
    }
    if id == operation_item::TILING && e.image_material().is_some() {
        return e.edit_image_material(|m| m.tiling = on);
    }
    let Some(op) = e.tools_mut().op_mut() else { return false };
    match (op, id) {
        (OpSettings::Select(s), op::ASPECT) => s.fixed_aspect = on,
        (OpSettings::Fill(f), op::CLOSE_GAP) => f.close_gap_on = on,
        (OpSettings::Fill(f), op::AREA_SCALING) => f.scaling_on = on,
        (OpSettings::Fill(f), op::REFER_MULTIPLE) => f.refer_multiple = on,
        (OpSettings::Gradient(g), op::SNAP_ANGLE) => g.snap = on,
        _ => return false,
    }
    true
}

/// Button `i` of row `id` pressed: a button chosen, a flag turned over, a level cell's value set.
pub fn press_button(e: &mut Editor, id: u32, i: u8) -> bool {
    let Some(row) = find_row(e, id).filter(|r| r.enabled) else { return false };
    if is_scene_row(id) {
        return press_scene_button(e, id, i);
    }
    // a key button (the official help): the key before, the key here set or taken away, the key after
    if row.key.is_some()
        && let Some(keys) = key_row_of(id)
    {
        return match i {
            0 => e.go_to_key_of(&[keys], false),
            1 => e.toggle_row_key(keys, true),
            _ => e.go_to_key_of(&[keys], true),
        };
    }
    match &row.control {
        // a lines tool's disarray: a quarter a cell from none (measured: 25 % lights two)
        Control::Levels { .. }
            if (comic_item::STREAM..comic_item::STREAM_END).contains(&id)
                && comic_item::is_disarray((id - comic_item::STREAM) % 32) =>
        {
            set_property(e, id, f32::from(i) * 25.0)
        }
        Control::Levels { .. } => match GAP_STEPS.get(i as usize) {
            Some(v) => set_property(e, id, *v),
            None => false,
        },
        // the transform's buttons: set back, mirror across or down, keep, call off
        Control::Buttons { .. } if id == transform_item::BUTTONS => {
            match i {
                // Puppet warp's three: set back, keep, call off
                0 if e.transform_puppet().is_some() => e.transform_puppet_reset(),
                1 if e.transform_puppet().is_some() => {
                    e.transform_commit();
                }
                2 if e.transform_puppet().is_some() => {
                    e.transform_cancel();
                }
                0 if e.transform_mesh().is_some() => {
                    let (cols, rows) = e.transform_mesh().map_or((4, 4), |m| (m.cols, m.rows));
                    e.set_mesh_points(cols, rows);
                }
                0 => e.transform_set(|p, _, _| *p = Placement::new(p.from)),
                // at the centre of rotation
                1 => e.transform_flip(false),
                2 => e.transform_flip(true),
                3 => {
                    e.transform_commit();
                }
                _ => {
                    e.transform_cancel();
                }
            }
            true
        }
        Control::Buttons { .. } | Control::Swatches { .. } => set_property(e, id, f32::from(i)),
        // a paper's trash beside its button (the tablet app's): the paper taken off (option 0)
        Control::Choice { .. } if is_paper_choice(id) => set_property(e, id, f32::from(i)),
        Control::Radio { .. } if id == correct_item::PROCESS => {
            e.set_point_process(i);
            true
        }
        Control::Radio { .. } if id == correct_item::WIDTH_OPERATION || id == correct_item::REDRAW_FIX => {
            set_property(e, id, f32::from(i))
        }
        // the text's styles: each turns over (on the text being typed, and the tool's for the next)
        Control::Flags { on, .. } if id == op::STYLE => {
            let now = on.get(usize::from(i)).copied().unwrap_or(false);
            // the selected characters (nothing selected: the whole text)
            if e.editing_text_box().is_some() {
                e.set_text_style(i, !now);
            }
            // a style set on selected characters stays theirs alone
            if e.text_selection().is_some_and(|(a, b)| a != b) {
                return true;
            }
            if let Some(OpSettings::Text(t)) = e.tools_mut().op_mut() {
                match i {
                    0 => t.bold = !now,
                    1 => t.italic = !now,
                    2 => t.underline = !now,
                    _ => t.strike = !now,
                }
            }
            true
        }
        _ => false,
    }
}

/// What a drag with the text tool does (measured list).
const TEXT_DRAG_NAMES: [&str; 3] = ["Create text box", "Select text", "None"];

/// Circular text's directions (the stored codes' order: 0 clockwise).
const CIRCLE_DIRECTION_NAMES: [&str; 2] = ["Clockwise", "Counter-clockwise"];

/// Whether the text being typed is set round a circle (none typed: whether the tool sets new
/// texts round one).
fn text_circular(e: &Editor, t: &craftstudiopaint_engine::optools::TextTool) -> bool {
    e.editing_text_box().map_or(t.circular, |b| b.circle.is_some())
}

/// The Reading position's and Reading space's choices, in their stored order.
pub const READING_POSITION_NAMES: [&str; 3] = ["Align to start", "Align to center", "Align to end"];
pub const READING_SPACE_NAMES: [&str; 4] = ["Even 1", "Even 2", "Even 3", "Free"];

/// The reading the Reading rows show: while a text is typed the one over its selected characters
/// (or at the caret), else the look new readings take.
fn shown_reading(e: &Editor, t: &craftstudiopaint_engine::optools::TextTool) -> craftstudiopaint_engine::text::Reading {
    let (from, to) = e.text_selection().unwrap_or((0, 0));
    e.editing_text_box().and_then(|b| b.reading_at(from, to)).cloned().unwrap_or_else(|| t.reading.clone())
}

/// Reading row `id` of the text tool.
fn reading_row(e: &Editor, t: &craftstudiopaint_engine::optools::TextTool, id: u32) -> Option<PropertyRow> {
    use craftstudiopaint_engine::text::{
        READING_ADJUST, READING_GAP_MAX, READING_GAP_MIN, READING_SIZE_MAX, READING_SIZE_MIN,
    };
    let r = shown_reading(e, t);
    // lengths in points shown in the preferences' text unit (read)
    let unit = e.prefs().text_unit;
    let points = |min: f32, max: f32, value: f32| Control::Slider {
        min: unit.from_pt(min),
        max: unit.from_pt(max),
        step: 0.01,
        value: unit.from_pt(value),
        unit: unit.name().into(),
        log: false,
    };
    let names = |all: &[&str], selected: usize| Control::Choice {
        options: all.iter().map(|n| (*n).to_owned()).collect(),
        selected: selected.min(all.len().saturating_sub(1)) as u32,
    };
    Some(match id {
        // a button opening the selected characters' reading (live with characters selected)
        op::READING => {
            let row =
                PropertyRow::new(id, "", Control::Choice { options: vec!["Reading setting".into()], selected: 0 });
            if e.editing_reading().is_some() { row } else { row.greyed() }
        }
        op::READING_SIZE => PropertyRow::new(
            id,
            "Reading size (%)",
            Control::Slider {
                min: READING_SIZE_MIN,
                max: READING_SIZE_MAX,
                step: 1.0,
                value: r.size,
                unit: String::new(),
                log: false,
            },
        ),
        op::READING_POSITION => {
            PropertyRow::new(id, "Reading position", names(&READING_POSITION_NAMES, usize::from(r.align)))
        }
        op::READING_ADJUST => PropertyRow::new(id, "Adjust reading", points(-READING_ADJUST, READING_ADJUST, r.adjust)),
        op::READING_DISTANCE => PropertyRow::new(
            id,
            "Space between reading and main text",
            points(READING_GAP_MIN, READING_GAP_MAX, r.distance),
        ),
        op::READING_SPACE => {
            let k = usize::from(craftstudiopaint_engine::text::Reading::spacing_to_tool(r.spacing)) - 1;
            PropertyRow::new(id, "Reading space", names(&READING_SPACE_NAMES, k))
        }
        op::READING_SPACE_VALUE => {
            // live with Free spacing alone
            let row = PropertyRow::new(id, "", points(READING_GAP_MIN, READING_GAP_MAX, r.space));
            if r.spacing & 3 == 0 { row } else { row.greyed() }
        }
        _ => return None,
    })
}

/// Sets Reading row `id` of reading `r` to `value` (a slider's number, a choice's index); its
/// lengths come in `unit`, in hundredths of it, and are kept as points.
fn set_reading_row(r: &mut craftstudiopaint_engine::text::Reading, id: u32, value: f32, unit: TextUnit) {
    use craftstudiopaint_engine::text::{
        READING_ADJUST, READING_GAP_MAX, READING_GAP_MIN, READING_SIZE_MAX, READING_SIZE_MIN,
    };
    let index = value.round().max(0.0) as usize;
    let length = |lo: f32, hi: f32| {
        let v = value.clamp(unit.from_pt(lo), unit.from_pt(hi));
        unit.to_pt((v * 100.0).round() / 100.0).clamp(lo, hi)
    };
    match id {
        op::READING_SIZE => r.size = value.clamp(READING_SIZE_MIN, READING_SIZE_MAX).round(),
        op::READING_POSITION => r.align = index.min(2) as u8,
        op::READING_ADJUST => r.adjust = length(-READING_ADJUST, READING_ADJUST),
        op::READING_DISTANCE => r.distance = length(READING_GAP_MIN, READING_GAP_MAX),
        op::READING_SPACE => {
            r.spacing = craftstudiopaint_engine::text::Reading::spacing_from_tool(index.min(3) as u8 + 1)
        }
        op::READING_SPACE_VALUE => r.space = length(READING_GAP_MIN, READING_GAP_MAX),
        _ => {}
    }
}

/// The text tool's Size row's range, points (read: 1 to 1000 pt, shown in the text unit).
pub const TEXT_SIZE_MIN: f32 = 1.0;
pub const TEXT_SIZE_MAX: f32 = 1000.0;

/// The Size row's number `v`, in `unit`, as the points a text is set in (kept in the row's range).
fn text_size(v: f32, unit: TextUnit) -> f32 {
    unit.to_pt(v).clamp(TEXT_SIZE_MIN, TEXT_SIZE_MAX)
}

pub(crate) fn texture_mode(m: TextureMode) -> Control {
    choice(&TextureMode::ALL, m, |m| TEXTURE_MODE_NAMES.get(m.code() as usize).copied().unwrap_or(""))
}

/// The text tool's rows that take a font and a direction (for the apps' snapshots).
pub const TEXT_FONT: u32 = op::FONT;
pub const TEXT_DIRECTION: u32 = op::DIRECTION;

/// The text tool's font (a face's PostScript name; empty: the system's text font), or the one of
/// the text being typed.
pub fn text_font(e: &Editor) -> String {
    if let Some(b) = e.editing_text_box() {
        let (from, to) = e.text_selection().unwrap_or((0, 0));
        return b.font_of(from, to).to_owned();
    }
    match e.tools().op() {
        Some(OpSettings::Text(t)) => t.font.clone(),
        _ => String::new(),
    }
}

/// Sets the text tool's font to the face called `postscript` (the text being typed's alone while
/// one is typed).
pub fn set_text_font(e: &mut Editor, postscript: &str) -> bool {
    if e.editing_text_box().is_some() {
        // the selected characters alone (measured), or the whole text
        let (from, to) = e.text_selection().unwrap_or((0, 0));
        return e.style_editing_text(|b| b.set_font(from, to, postscript));
    }
    match e.tools_mut().op_mut() {
        Some(OpSettings::Text(t)) => {
            t.font = postscript.to_owned();
            true
        }
        _ => false,
    }
}

/// The sub tool in hand's settings, as its shown items list them.
pub fn property_rows(e: &Editor) -> Vec<PropertyRow> {
    if e.transforming() {
        return transform_rows(e);
    }
    if let Some(op) = e.tools().op() {
        return op_rows(op, e);
    }
    let s = e.settings();
    // the palette's own rows, then any the advanced settings' eyes added
    let mut rows: Vec<PropertyRow> =
        s.shown.iter().filter_map(|&id| palette_row(id, s).or_else(|| crate::detail::listed_row(e, id))).collect();
    // every sub tool can at least be sized
    if !rows.iter().any(|r| r.item == item::SIZE) {
        rows.extend(palette_row(item::SIZE, s));
    }
    fold_plus_rows(e, rows)
}

/// The rows shown under another's "+" (measured: the texture's scale ratio under its density, the
/// second brush's alike; a press on the "+" shows or hides it, the same in every sub tool).
const PLUS_ROWS: [(u32, u32); 2] =
    [(item::TEXTURE_DENSITY, item::TEXTURE_SCALE), (item::DUAL_TEXTURE_DENSITY, item::DUAL_TEXTURE_SCALE)];

/// `rows` with each "+" row's own row right after it folded under it: the "+" row marked open or
/// shut, the row under it kept only while it is open. A row shown without its "+" row stays as it is.
fn fold_plus_rows(e: &Editor, rows: Vec<PropertyRow>) -> Vec<PropertyRow> {
    let mut out = Vec::with_capacity(rows.len());
    let mut rows = rows.into_iter().peekable();
    while let Some(row) = rows.next() {
        let child = PLUS_ROWS.iter().find(|(parent, _)| *parent == row.item).map(|&(_, child)| child);
        match child {
            Some(child) if rows.peek().is_some_and(|r| r.item == child) => {
                let open = e.texture_plus_open(row.item == item::DUAL_TEXTURE_DENSITY);
                out.push(row.plus(open));
                if let Some(under) = rows.next().filter(|_| open) {
                    out.push(under.under(true));
                }
            }
            _ => out.push(row),
        }
    }
    out
}

/// Row `id` as the tool settings show it, else as the advanced settings do (or the ruler tool's).
pub fn find_row(e: &Editor, id: u32) -> Option<PropertyRow> {
    if is_scene_row(id) {
        return scene_row(e, id);
    }
    if (ruler_item::LINES..=ruler_item::LAST).contains(&id) {
        return (0..8).flat_map(|k| ruler_rows(e, k)).find(|r| r.item == id);
    }
    if (operation_item::TRANSPARENT..=operation_item::LAST).contains(&id) {
        return operation_rows(e, 0).into_iter().find(|r| r.item == id);
    }
    if (correct_item::PROCESS..=correct_item::LAST).contains(&id) {
        return correct_rows(e, e.correct_sub()).into_iter().find(|r| r.item == id);
    }
    if (frame_item::DRAW..=frame_item::LAST).contains(&id) {
        return (0..4).flat_map(|k| frame_rows(e, k)).find(|r| r.item == id);
    }
    if (comic_item::BALLOON..comic_item::BALLOON_END).contains(&id) {
        return balloon_rows(e, ((id - comic_item::BALLOON) / 16) as u8).into_iter().find(|r| r.item == id);
    }
    if (comic_item::STREAM..comic_item::STREAM_END).contains(&id) {
        return stream_rows(e, ((id - comic_item::STREAM) / 32) as u8).into_iter().find(|r| r.item == id);
    }
    if (figure_item::BASE..figure_item::END).contains(&id) {
        return figure_rows(e, figure_item::sub_of(id)).into_iter().find(|r| r.item == id);
    }
    if (liquify_item::SIZE..=liquify_item::LAST).contains(&id) {
        return liquify_rows(e).into_iter().find(|r| r.item == id);
    }
    property_rows(e).into_iter().find(|r| r.item == id).or_else(|| crate::detail::find(e, id))
}

/// The figure tool's rows: sub tool k's row r is `BASE + 16 k + r`.
pub mod figure_item {
    pub const BASE: u32 = 9600;
    pub const END: u32 = BASE + 16 * 8;
    pub const SIZE: u32 = 0;
    pub const OPACITY: u32 = 1;
    pub const ANTI_ALIASING: u32 = 2;
    pub const SHAPE: u32 = 3;
    pub const MAGNET: u32 = 4;
    pub const START_END: u32 = 5;
    pub const LINE_FILL: u32 = 6;
    pub const CLOSE: u32 = 7;
    pub const CURVE: u32 = 8;
    pub const SHARP: u32 = 9;
    pub const ROUND: u32 = 10;
    pub const ASPECT: u32 = 11;
    pub const ADJUST: u32 = 12;
    pub const FIGURE: u32 = 13;
    pub const CORNERS: u32 = 14;

    /// Sub tool `sub`'s row `row`.
    pub fn id(sub: u8, row: u32) -> u32 {
        BASE + 16 * u32::from(sub) + row
    }

    /// The sub tool a row belongs to.
    pub fn sub_of(id: u32) -> u8 {
        (id.saturating_sub(BASE) / 16).min(7) as u8
    }
}

/// Figure sub tool `sub`'s rows, as measured: a line's brush size, opacity, anti-aliasing (and
/// greyed: brush shape, vector magnet, starting and ending); the curves' Line/Fill (lines only),
/// Close line and the continuous curve's Curve; the figures' Adjust angle after fixed, the
/// polygon's corners.
pub fn figure_rows(e: &Editor, sub: u8) -> Vec<PropertyRow> {
    use crate::editor::figures as f;
    use figure_item::*;
    let s = e.figure_settings();
    let Some(t) = s.subs.get(usize::from(sub)).copied() else { return Vec::new() };
    let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let row = |r: u32| id(sub, r);
    let line_fill = || {
        PropertyRow::new(row(LINE_FILL), "Line/Fill", Control::Choice { options: names(&["Create line"]), selected: 0 })
            .greyed()
    };
    let close = || PropertyRow::new(row(CLOSE), "Close line", Control::Toggle { on: t.close });
    let aspect = || PropertyRow::new(row(ASPECT), "Aspect type", Control::Toggle { on: false }).greyed();
    let adjust = || PropertyRow::new(row(ADJUST), "Adjust angle after fixed", Control::Toggle { on: t.adjust_angle });
    let brush = |rows: &mut Vec<PropertyRow>, shape: bool| {
        rows.push(PropertyRow::new(row(SIZE), "Brush Size", slider(0.1, 2000.0, 0.1, t.size, "")));
        rows.push(PropertyRow::new(row(OPACITY), "Opacity", slider(1.0, 100.0, 1.0, t.opacity, "")));
        rows.push(PropertyRow::new(
            row(ANTI_ALIASING),
            "Anti-aliasing",
            buttons(&AA_ICONS, t.anti_aliasing.code() as usize),
        ));
        if shape {
            rows.push(
                PropertyRow::new(
                    row(SHAPE),
                    "Brush shape",
                    Control::Choice { options: names(&["Round"]), selected: 0 },
                )
                .greyed(),
            );
        }
    };
    let mut rows = Vec::new();
    match sub {
        f::STRAIGHT | f::BEND => {
            brush(&mut rows, true);
            rows.push(PropertyRow::new(row(MAGNET), "Vector magnet", Control::Toggle { on: false }).greyed());
            rows.push(
                PropertyRow::new(
                    row(START_END),
                    "Starting and ending",
                    Control::Choice { options: names(&["None"]), selected: 0 },
                )
                .greyed(),
            );
        }
        f::POLYLINE => {
            rows.extend([line_fill(), close()]);
            brush(&mut rows, true);
        }
        f::CONTINUOUS | f::BEZIER => {
            rows.push(line_fill());
            let curve = if sub == f::BEZIER { crate::editor::rulers::CURVE_BEZIER } else { s.curve };
            let r = PropertyRow::new(
                row(CURVE),
                "Curve",
                Control::Choice { options: names(&crate::editor::rulers::CURVES), selected: u32::from(curve) },
            );
            rows.push(if sub == f::BEZIER { r.greyed() } else { r });
            rows.push(close());
            brush(&mut rows, true);
            if sub == f::BEZIER {
                rows.push(PropertyRow::new(row(SHARP), "Sharp angles", Control::Toggle { on: false }).greyed());
            }
        }
        f::RECTANGLE => {
            rows.push(PropertyRow::new(row(ROUND), "Roundness of corner", Control::Toggle { on: false }).greyed());
            rows.extend([line_fill(), aspect(), adjust()]);
            brush(&mut rows, true);
        }
        f::ELLIPSE => {
            rows.extend([line_fill(), aspect(), adjust()]);
            brush(&mut rows, true);
        }
        _ => {
            rows.push(
                PropertyRow::new(
                    row(FIGURE),
                    "Figure",
                    Control::Choice { options: names(&crate::editor::rulers::FIGURES), selected: 2 },
                )
                .greyed(),
            );
            rows.push(PropertyRow::new(
                row(CORNERS),
                "Number of corners",
                slider(
                    f32::from(craftstudiopaint_engine::rulers::MIN_CORNERS),
                    f32::from(craftstudiopaint_engine::rulers::MAX_CORNERS),
                    1.0,
                    f32::from(s.corners),
                    "",
                ),
            ));
            rows.push(PropertyRow::new(row(ROUND), "Roundness of corner", Control::Toggle { on: false }).greyed());
            rows.extend([line_fill(), aspect(), adjust()]);
            brush(&mut rows, false);
        }
    }
    rows
}

/// Sets a figure sub tool's row `id` to `value`.
fn set_figure(e: &mut Editor, item: u32, value: f32) -> bool {
    use figure_item::*;
    let sub = sub_of(item);
    let row = item.saturating_sub(BASE) % 16;
    let on = value >= 0.5;
    let index = value.round().max(0.0) as usize;
    e.edit_figure_settings(|s| {
        let curve = &mut s.curve;
        let corners = &mut s.corners;
        let Some(t) = s.subs.get_mut(usize::from(sub)) else { return };
        match row {
            SIZE => t.size = value,
            OPACITY => t.opacity = value.round(),
            ANTI_ALIASING => t.anti_aliasing = craftstudiopaint_engine::subtool::AntiAliasing::from_code(index as i32),
            CLOSE => t.close = on,
            ADJUST => t.adjust_angle = on,
            CURVE => *curve = index.min(crate::editor::rulers::CURVES.len() - 1) as u8,
            CORNERS => *corners = value.round().clamp(0.0, 255.0) as u8,
            _ => {}
        }
    })
}

/// The correct line tool's rows.
pub mod correct_item {
    pub const PROCESS: u32 = 9400;
    /// The Simplify and Connect vector line tools' rows (the official manual's Edit line rows).
    pub const SIMPLIFY: u32 = 9401;
    pub const SMOOTH_CORNER: u32 = 9402;
    pub const WHOLE_LINE: u32 = 9403;
    pub const CONNECT: u32 = 9404;
    pub const DIFFERENT: u32 = 9405;
    pub const DUST: u32 = 9406;
    pub const SIZE: u32 = 9407;
    /// The Pinch vector line tool's rows.
    pub const PINCH_LEVEL: u32 = 9408;
    pub const PINCH_PRESSURE: u32 = 9409;
    pub const PINCH_AREA: u32 = 9410;
    pub const PINCH_ADD: u32 = 9411;
    pub const PINCH_ALL: u32 = 9412;
    pub const PINCH_SYMMETRY: u32 = 9413;
    /// The Adjust line width tool's rows.
    pub const WIDTH_OPERATION: u32 = 9414;
    pub const WIDTH_THICKEN: u32 = 9415;
    pub const WIDTH_NARROW: u32 = 9416;
    pub const WIDTH_SCALE_UP: u32 = 9417;
    pub const WIDTH_SCALE_DOWN: u32 = 9418;
    pub const WIDTH_FIX: u32 = 9419;
    pub const WIDTH_WHOLE: u32 = 9420;
    pub const WIDTH_ADD: u32 = 9421;
    pub const WIDTH_RANGE: u32 = 9422;
    pub const WIDTH_SIZE: u32 = 9423;
    /// The Redraw vector line tool's rows.
    pub const REDRAW_FIX: u32 = 9424;
    pub const REDRAW_ALL: u32 = 9425;
    pub const REDRAW_SIMPLIFY: u32 = 9426;
    /// Adjust line width's "At least 1 pixel" (raster layers' Narrow).
    pub const WIDTH_AT_LEAST_ONE: u32 = 9427;
    /// Redraw vector line's "Connect line".
    pub const REDRAW_CONNECT: u32 = 9428;
    /// Redraw vector line width's brush size.
    pub const REDRAW_WIDTH_SIZE: u32 = 9429;
    /// Pinch vector line's Fix end.
    pub const PINCH_FIX: u32 = 9430;
    /// Pinch vector line's Connect line.
    pub const PINCH_CONNECT: u32 = 9431;
    /// Redraw vector line width's brush size by the pen's pressure.
    pub const REDRAW_WIDTH_PRESSURE: u32 = 9432;
    pub const LAST: u32 = REDRAW_WIDTH_PRESSURE;
}

/// The liquify tool's rows.
pub mod liquify_item {
    pub const SIZE: u32 = 9750;
    pub const MODE: u32 = 9751;
    pub const STRENGTH: u32 = 9752;
    pub const HARDNESS: u32 = 9753;
    pub const ANTI_ALIAS: u32 = 9754;
    pub const LAST: u32 = ANTI_ALIAS;
}

/// The liquify tool's rows, as its shown list stores them (brush size, mode, strength, hardness,
/// then the fifth: anti-aliasing by the names' order, ours).
pub fn liquify_rows(e: &Editor) -> Vec<PropertyRow> {
    use craftstudiopaint_engine::liquify::LiquifyMode;
    use liquify_item::*;
    let l = e.liquify();
    let (lo, hi) = crate::editor::liquifying::SIZE_RANGE;
    let names = LiquifyMode::NAMES.iter().map(|s| (*s).to_owned()).collect();
    let mode = LiquifyMode::ALL.iter().position(|m| *m == l.mode).unwrap_or(0) as u32;
    vec![
        PropertyRow::new(SIZE, "Brush size", log_slider(lo, hi, 0.1, l.size, "")),
        PropertyRow::new(MODE, "Mode", Control::Choice { options: names, selected: mode }),
        PropertyRow::new(STRENGTH, "Strength", slider(1.0, 100.0, 1.0, l.strength, "")),
        PropertyRow::new(HARDNESS, "Hardness", slider(1.0, 100.0, 1.0, l.hardness, "")),
        PropertyRow::new(ANTI_ALIAS, "Anti-aliasing", Control::Toggle { on: l.anti_alias }),
    ]
}

/// A liquify row set.
fn set_liquify_row(e: &mut Editor, id: u32, value: f32) -> bool {
    use craftstudiopaint_engine::liquify::LiquifyMode;
    use liquify_item::*;
    let mut l = e.liquify();
    match id {
        SIZE => l.size = value,
        MODE => l.mode = LiquifyMode::ALL.get(value.round().max(0.0) as usize).copied().unwrap_or_default(),
        STRENGTH => l.strength = value,
        HARDNESS => l.hardness = value,
        ANTI_ALIAS => l.anti_alias = value >= 0.5,
        _ => return false,
    }
    e.set_liquify(l);
    true
}

/// The correct line sub tool `sub`'s rows: the control point tool's processes as radio buttons
/// (measured); the Simplify and Connect vector line tools' rows in their stored order (Simplify,
/// Smooth corner, Process whole line, then Delete short lines, or Connect lines and its
/// different-properties box; then the size); the Pinch vector line tool's in the stored settings'
/// order (level and its pressure, area, adding points, every layer, the symmetry ruler).
pub fn correct_rows(e: &Editor, sub: u8) -> Vec<PropertyRow> {
    use crate::editor::correct::{PINCH_SUB, SIMPLIFY_SUB};
    use correct_item::*;
    let radio = |id: u32, names: &[&str], selected: u8| {
        let options = names.iter().map(|s| (*s).to_owned()).collect();
        PropertyRow::new(id, "", Control::Radio { options, selected: u32::from(selected), off: Vec::new() })
    };
    if sub == PINCH_SUB {
        let s = e.pinch();
        let (lo, hi) = crate::editor::correct::LINE_FIX_LEVELS;
        let (min, max) = (craftstudiopaint_engine::subtool::MIN_SIZE, craftstudiopaint_engine::subtool::MAX_SIZE);
        return vec![
            radio(PINCH_FIX, &crate::editor::correct::FIX_ENDS, s.fix_end),
            PropertyRow::new(
                PINCH_LEVEL,
                "Pinch level",
                slider(f32::from(lo), f32::from(hi), 1.0, f32::from(s.level), ""),
            ),
            PropertyRow::new(PINCH_PRESSURE, "Pressure", Control::Toggle { on: s.pressure }).under(true),
            PropertyRow::new(PINCH_AREA, "Area", log_slider(min, max, 0.1, s.area, "px")),
            PropertyRow::new(PINCH_ADD, "Add control points", Control::Toggle { on: s.add_points }),
            PropertyRow::new(PINCH_ALL, "Edit all layers", Control::Toggle { on: s.all_layers }),
            PropertyRow::new(PINCH_CONNECT, "Connect line", Control::Toggle { on: s.connect })
                .greyed_if(s.fix_end == craftstudiopaint_engine::vector::FIX_BOTH_ENDS),
            PropertyRow::new(PINCH_SYMMETRY, "Snap to symmetry ruler", Control::Toggle { on: s.symmetry }),
        ];
    }
    let (min, max) = (craftstudiopaint_engine::subtool::MIN_SIZE, craftstudiopaint_engine::subtool::MAX_SIZE);
    if sub == crate::editor::correct::WIDTH_SUB {
        // the operation and each one's amount (greyed unless chosen; Narrow's "At least 1
        // pixel" under it, for raster layers), the whole line, the taper and the brush
        let s = e.line_width();
        let px = |v: f32| log_slider(0.01, max, 0.01, v, "px");
        let amount = |id: u32, name: &str, c: Control, op: u8| {
            PropertyRow::new(id, name, c).under(true).greyed_if(s.operation != op)
        };
        return vec![
            radio(WIDTH_OPERATION, &crate::editor::correct::WIDTH_OPERATIONS, s.operation),
            amount(WIDTH_THICKEN, "Thicken", px(s.thicken), 0),
            amount(WIDTH_NARROW, "Narrow", px(s.narrow), 1),
            amount(WIDTH_AT_LEAST_ONE, "At least 1 pixel", Control::Toggle { on: s.at_least_one }, 1),
            amount(WIDTH_SCALE_UP, "Scale up width", slider(1.0, 10.0, 0.01, s.scale_up, ""), 2),
            amount(WIDTH_SCALE_DOWN, "Scale down width", slider(0.01, 1.0, 0.01, s.scale_down, ""), 3),
            amount(WIDTH_FIX, "Fix width", px(s.fixed), 4),
            PropertyRow::new(WIDTH_WHOLE, "Process whole line", Control::Toggle { on: s.whole_line }),
            PropertyRow::new(WIDTH_ADD, "Add control point and correct", Control::Toggle { on: s.add_points }),
            PropertyRow::new(WIDTH_RANGE, "Smoothening range", log_slider(0.1, max, 0.1, s.smooth_range, "px"))
                .under(true)
                .greyed_if(!s.add_points),
            PropertyRow::new(WIDTH_SIZE, "Brush size", log_slider(min, max, 0.1, s.size, "px")),
        ];
    }
    if sub == crate::editor::correct::REDRAW_WIDTH_SUB {
        let (min, max) = (craftstudiopaint_engine::subtool::MIN_SIZE, craftstudiopaint_engine::subtool::MAX_SIZE);
        let s = e.redraw_width();
        return vec![
            PropertyRow::new(REDRAW_WIDTH_SIZE, "Brush size", log_slider(min, max, 0.1, s.size, "px")),
            PropertyRow::new(REDRAW_WIDTH_PRESSURE, "Pressure", Control::Toggle { on: s.pressure }).under(true),
        ];
    }
    if sub == crate::editor::correct::REDRAW_SUB {
        let s = e.redraw();
        let (lo, hi) = crate::editor::correct::LINE_FIX_LEVELS;
        return vec![
            radio(REDRAW_FIX, &crate::editor::correct::FIX_ENDS, s.fix_end),
            PropertyRow::new(REDRAW_ALL, "All layers", Control::Toggle { on: s.all_layers }),
            PropertyRow::new(REDRAW_CONNECT, "Connect line", Control::Toggle { on: s.connect })
                .greyed_if(s.fix_end == craftstudiopaint_engine::vector::FIX_BOTH_ENDS),
            PropertyRow::new(
                REDRAW_SIMPLIFY,
                "Simplify",
                slider(f32::from(lo), f32::from(hi), 1.0, f32::from(s.level), ""),
            )
            .checked(s.simplify),
        ];
    }
    if sub == 0 {
        return vec![PropertyRow::new(
            PROCESS,
            "",
            Control::Radio {
                options: crate::editor::correct::POINT_PROCESSES.iter().map(|s| (*s).to_owned()).collect(),
                selected: u32::from(e.point_process()),
                off: Vec::new(),
            },
        )];
    }
    let s = e.line_fix(sub);
    let (lo, hi) = crate::editor::correct::LINE_FIX_LEVELS;
    let level = |v: u8| slider(f32::from(lo), f32::from(hi), 1.0, f32::from(v), "");
    let mut rows = vec![
        PropertyRow::new(SIMPLIFY, "Simplify", level(s.level)).checked(s.simplify),
        PropertyRow::new(SMOOTH_CORNER, "Smooth corner", Control::Toggle { on: s.smooth_corner }),
        PropertyRow::new(WHOLE_LINE, "Process whole line", Control::Toggle { on: s.whole_line }),
    ];
    if sub == SIMPLIFY_SUB {
        rows.push(
            PropertyRow::new(DUST, "Delete short lines", log_slider(0.1, 1000.0, 0.1, s.dust_size, "px"))
                .checked(s.dust),
        );
    } else {
        rows.push(PropertyRow::new(CONNECT, "Connect lines", level(s.connect_level)).checked(s.connect));
        rows.push(
            PropertyRow::new(DIFFERENT, "Connect lines with different properties", Control::Toggle { on: s.different })
                .under(true)
                .greyed_if(!s.connect),
        );
    }
    let (min, max) = (craftstudiopaint_engine::subtool::MIN_SIZE, craftstudiopaint_engine::subtool::MAX_SIZE);
    rows.push(PropertyRow::new(SIZE, "Brush size", log_slider(min, max, 0.1, s.size, "px")));
    rows
}

/// Sets the Simplify or Connect vector line tool's row `id`.
fn set_correct(e: &mut Editor, id: u32, value: f32) -> bool {
    use correct_item::*;
    let level = value.round().clamp(0.0, 255.0) as u8;
    if (PINCH_LEVEL..=PINCH_SYMMETRY).contains(&id) || id == PINCH_FIX || id == PINCH_CONNECT {
        let mut p = e.pinch();
        match id {
            PINCH_FIX => p.fix_end = level,
            PINCH_LEVEL => p.level = level,
            PINCH_PRESSURE => p.pressure = value >= 0.5,
            PINCH_AREA => p.area = value,
            PINCH_ADD => p.add_points = value >= 0.5,
            PINCH_ALL => p.all_layers = value >= 0.5,
            PINCH_CONNECT => p.connect = value >= 0.5,
            _ => p.symmetry = value >= 0.5,
        }
        e.set_pinch(p);
        return true;
    }
    if (WIDTH_OPERATION..=WIDTH_SIZE).contains(&id) || id == WIDTH_AT_LEAST_ONE {
        let mut s = e.line_width();
        match id {
            WIDTH_OPERATION => s.operation = level,
            WIDTH_THICKEN => s.thicken = value,
            WIDTH_NARROW => s.narrow = value,
            WIDTH_SCALE_UP => s.scale_up = value,
            WIDTH_SCALE_DOWN => s.scale_down = value,
            WIDTH_FIX => s.fixed = value,
            WIDTH_WHOLE => s.whole_line = value >= 0.5,
            WIDTH_ADD => s.add_points = value >= 0.5,
            WIDTH_RANGE => s.smooth_range = value,
            WIDTH_AT_LEAST_ONE => s.at_least_one = value >= 0.5,
            _ => s.size = value,
        }
        e.set_line_width(s);
        return true;
    }
    if id == REDRAW_WIDTH_SIZE || id == REDRAW_WIDTH_PRESSURE {
        let s = e.redraw_width();
        let s = if id == REDRAW_WIDTH_SIZE {
            crate::editor::correct::RedrawWidth { size: value, ..s }
        } else {
            crate::editor::correct::RedrawWidth { pressure: value >= 0.5, ..s }
        };
        e.set_redraw_width(s);
        return true;
    }
    if (REDRAW_FIX..=REDRAW_SIMPLIFY).contains(&id) || id == REDRAW_CONNECT {
        let mut s = e.redraw();
        match id {
            REDRAW_FIX => s.fix_end = level,
            REDRAW_ALL => s.all_layers = value >= 0.5,
            REDRAW_CONNECT => s.connect = value >= 0.5,
            _ => s.level = level,
        }
        e.set_redraw(s);
        return true;
    }
    let sub = e.correct_sub();
    let mut s = e.line_fix(sub);
    match id {
        SIMPLIFY => s.level = level,
        SMOOTH_CORNER => s.smooth_corner = value >= 0.5,
        WHOLE_LINE => s.whole_line = value >= 0.5,
        CONNECT => s.connect_level = level,
        DIFFERENT => s.different = value >= 0.5,
        DUST => s.dust_size = value,
        SIZE => s.size = value,
        _ => return false,
    }
    e.set_line_fix(sub, s);
    true
}

/// Turns the Simplify or Connect vector line tool's box `id` on or off.
fn set_correct_check(e: &mut Editor, id: u32, on: bool) -> bool {
    use correct_item::*;
    if id == REDRAW_SIMPLIFY {
        let s = e.redraw();
        e.set_redraw(crate::editor::correct::Redraw { simplify: on, ..s });
        return true;
    }
    let sub = e.correct_sub();
    let mut s = e.line_fix(sub);
    match id {
        SIMPLIFY => s.simplify = on,
        CONNECT => s.connect = on,
        DUST => s.dust = on,
        _ => return false,
    }
    e.set_line_fix(sub, s);
    true
}

/// The ruler tool's rows (measured, per sub tool).
pub mod ruler_item {
    pub const LINES: u32 = 9200;
    pub const MIRROR: u32 = 9201;
    pub const ON_LAYER: u32 = 9202;
    pub const SCALE: u32 = 9203;
    pub const CURVE: u32 = 9204;
    pub const SNAP_ANGLE: u32 = 9205;
    pub const CLOSE: u32 = 9206;
    pub const FIGURE: u32 = 9207;
    pub const PROCESS: u32 = 9208;
    pub const ROUNDNESS: u32 = 9209;
    pub const ASPECT: u32 = 9210;
    pub const ADJUST_ANGLE: u32 = 9211;
    pub const CURVE_KIND: u32 = 9212;
    pub const CORNERS: u32 = 9213;
    pub const PERSPECTIVE_LAYER: u32 = 9214;
    pub const CHANGE_TYPE: u32 = 9215;
    pub const FISHEYE: u32 = 9216;
    pub const SPECIAL: u32 = 9217;
    pub const SPECIAL_CURVE: u32 = 9218;
    pub const KEEP_ASPECT: u32 = 9219;
    pub const ASPECT_W: u32 = 9220;
    pub const ASPECT_H: u32 = 9221;
    pub const SPECIAL_ADJUST: u32 = 9222;
    pub const LAST: u32 = 9222;
}

/// The ruler tool's sub tool `kind`'s rows (measured): the symmetry ruler's number of lines and
/// line symmetry work; the rest show as measured, greyed until built.
pub fn ruler_rows(e: &Editor, kind: u8) -> Vec<PropertyRow> {
    use ruler_item::*;
    let (lines, mirror) = e.symmetry_settings();
    let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let on_layer = |on: bool| PropertyRow::new(ON_LAYER, "Create at editing layer", Control::Toggle { on }).greyed();
    let snap = PropertyRow::new(SNAP_ANGLE, "Snap angle", slider(1.0, 180.0, 1.0, 45.0, "")).checked(false).greyed();
    match kind {
        0 => vec![
            on_layer(true),
            PropertyRow::new(SCALE, "Scale", Control::Choice { options: names(&["mm"]), selected: 0 })
                .checked(false)
                .greyed(),
            PropertyRow::new(CURVE, "Curve", Control::Choice { options: names(&["Straight line"]), selected: 0 })
                .greyed(),
            snap,
        ],
        1 => vec![
            on_layer(true),
            PropertyRow::new(
                CURVE_KIND,
                "Curve",
                Control::Choice {
                    options: names(&crate::editor::rulers::CURVES),
                    selected: u32::from(e.ruler_shapes().curve),
                },
            ),
            PropertyRow::new(CLOSE, "Close line", Control::Toggle { on: false }).greyed(),
        ],
        // measured: dragged out in its box, turned by the pointer once let go
        2 => {
            let s = e.ruler_shapes();
            let mut rows = vec![
                on_layer(true),
                PropertyRow::new(
                    FIGURE,
                    "Figure",
                    Control::Choice { options: names(&crate::editor::rulers::FIGURES), selected: u32::from(s.figure) },
                ),
            ];
            if s.figure == crate::editor::rulers::FIGURE_POLYGON {
                rows.push(PropertyRow::new(
                    CORNERS,
                    "Number of corners",
                    slider(
                        f32::from(craftstudiopaint_engine::rulers::MIN_CORNERS),
                        f32::from(craftstudiopaint_engine::rulers::MAX_CORNERS),
                        1.0,
                        f32::from(s.corners),
                        "",
                    ),
                ));
            }
            rows.extend([
                PropertyRow::new(ROUNDNESS, "Roundness of corner", slider(0.0, 100.0, 1.0, 0.0, "")).greyed(),
                PropertyRow::new(ASPECT, "Aspect type", Control::Toggle { on: false }).greyed(),
                PropertyRow::new(ADJUST_ANGLE, "Adjust angle after fixed", Control::Toggle { on: true }).greyed(),
            ]);
            rows
        }
        6 => vec![
            PropertyRow::new(
                PROCESS,
                "Process",
                Control::Choice {
                    options: names(&crate::editor::rulers::PERSPECTIVE_PROCESSES),
                    selected: u32::from(e.ruler_shapes().process),
                },
            ),
            PropertyRow::new(CHANGE_TYPE, "Change perspective type", Control::Toggle { on: true }).greyed(),
            PropertyRow::new(FISHEYE, "Add fisheye", Control::Toggle { on: false }).greyed(),
            PropertyRow::new(
                PERSPECTIVE_LAYER,
                "Create at editing layer",
                Control::Toggle { on: e.ruler_shapes().perspective_on_layer },
            ),
        ],
        // the special ruler's rows in their stored order, each greyed where its kind takes none
        4 => {
            use crate::editor::rulers::{
                ASPECT_RATE, SPECIAL_CONCENTRIC, SPECIAL_CURVES, SPECIAL_KINDS, SPECIAL_MULTI_CURVE,
                SPECIAL_PARALLEL_CURVE, SPECIAL_RADIAL_CURVE,
            };
            let s = e.ruler_shapes();
            let curved = matches!(s.special, SPECIAL_PARALLEL_CURVE | SPECIAL_MULTI_CURVE | SPECIAL_RADIAL_CURVE);
            let circle = s.special == SPECIAL_CONCENTRIC;
            let rate = |id: u32, name: &str, v: f32| {
                PropertyRow::new(id, name, slider(ASPECT_RATE.0, ASPECT_RATE.1, 0.01, v, ""))
                    .greyed_if(!(circle && s.keep_aspect))
            };
            vec![
                PropertyRow::new(
                    SPECIAL,
                    "Special ruler",
                    Control::Choice { options: names(&SPECIAL_KINDS), selected: u32::from(s.special) },
                ),
                PropertyRow::new(
                    SPECIAL_CURVE,
                    "Curve",
                    Control::Choice { options: names(&SPECIAL_CURVES), selected: u32::from(s.special_curve) },
                )
                .greyed_if(!curved),
                PropertyRow::new(KEEP_ASPECT, "Keep aspect ratio", Control::Toggle { on: s.keep_aspect })
                    .greyed_if(!circle),
                rate(ASPECT_W, "W", s.aspect.0),
                rate(ASPECT_H, "H", s.aspect.1),
                PropertyRow::new(SPECIAL_ADJUST, "Adjust angle after fixed", Control::Toggle { on: s.adjust_angle })
                    .greyed_if(!circle),
                // for a parallel line or a concentric circle turned after; not built (greyed)
                snap,
                on_layer(true),
            ]
        }
        // the guide sub tool shows no settings
        5 => Vec::new(),
        7 => vec![
            PropertyRow::new(LINES, "Number of lines", slider(2.0, 20.0, 1.0, f32::from(lines), "")),
            // greyed (still ticked) for an odd count, which only turns (measured)
            PropertyRow::new(MIRROR, "Line symmetry", Control::Toggle { on: mirror }).greyed_if(lines % 2 == 1),
            snap,
            on_layer(true),
        ],
        _ => vec![on_layer(true)],
    }
}

/// The frame border tools' rows (measured).
pub mod frame_item {
    pub const DRAW: u32 = 9500;
    pub const HOW: u32 = 9501;
    pub const RASTER: u32 = 9502;
    pub const FILL: u32 = 9503;
    pub const ASPECT: u32 = 9504;
    pub const SIZE: u32 = 9505;
    pub const ANTI_ALIASING: u32 = 9506;
    pub const SHAPE: u32 = 9507;
    pub const CURVE: u32 = 9508;
    pub const SHARP: u32 = 9509;
    pub const POST: u32 = 9510;
    pub const DIVISION: u32 = 9511;
    pub const PREFERENCES: u32 = 9512;
    pub const VERTICAL: u32 = 9513;
    pub const HORIZONTAL: u32 = 9514;
    pub const LAST: u32 = 9514;
}

/// Frame border sub tool `sub`'s rows (measured): the frame makers' draw border, how to add,
/// raster layer, fill inside, brush size (the line's width) and the division's two gutters work;
/// the rest show as measured, greyed until built.
pub fn frame_rows(e: &Editor, sub: u8) -> Vec<PropertyRow> {
    use frame_item::*;
    let s = e.frame_settings();
    let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    if sub == crate::editor::frames::DIVIDE || sub == crate::editor::frames::DIVIDE_FOLDER {
        return vec![
            PropertyRow::new(
                DIVISION,
                "Shape of division",
                Control::Choice { options: names(&["Straight line"]), selected: 0 },
            )
            .greyed(),
            PropertyRow::new(
                PREFERENCES,
                "Space of frame border in Preferences",
                Control::Toggle { on: s.prefs_gutters },
            ),
            // greyed while the Preferences' gutters are taken (ours)
            PropertyRow::new(VERTICAL, "Vertical gutter", slider(0.0, 1000.0, 1.0, s.vertical_gutter, ""))
                .greyed_if(s.prefs_gutters),
            PropertyRow::new(HORIZONTAL, "Horizontal gutter", slider(0.0, 1000.0, 1.0, s.horizontal_gutter, ""))
                .greyed_if(s.prefs_gutters),
        ];
    }
    let mut rows = vec![
        PropertyRow::new(DRAW, "Draw border", Control::Toggle { on: s.draw }),
        PropertyRow::new(
            HOW,
            "How to add",
            Control::Choice {
                options: names(&["Create a new folder", "Add to selected folder"]),
                selected: u32::from(!s.new_folder),
            },
        ),
        PropertyRow::new(RASTER, "Raster layer", Control::Toggle { on: s.raster }),
        PropertyRow::new(FILL, "Fill inside the frame", Control::Toggle { on: s.fill }),
    ];
    match sub {
        crate::editor::frames::RECTANGLE => {
            rows.push(PropertyRow::new(ASPECT, "Aspect type", Control::Toggle { on: false }).greyed());
        }
        crate::editor::frames::POLYLINE => rows.push(
            PropertyRow::new(CURVE, "Curve", Control::Choice { options: names(&["Polyline"]), selected: 0 }).greyed(),
        ),
        _ => {}
    }
    rows.push(PropertyRow::new(
        SIZE,
        "Brush Size",
        slider(0.1, craftstudiopaint_engine::frames::MAX_WIDTH, 0.1, s.width, ""),
    ));
    rows.push(
        PropertyRow::new(ANTI_ALIASING, "Anti-aliasing", Control::Choice { options: names(&["None"]), selected: 0 })
            .greyed(),
    );
    if sub == crate::editor::frames::PEN {
        rows.push(PropertyRow::new(SHARP, "Sharp angles", Control::Toggle { on: true }).greyed());
        rows.push(PropertyRow::new(POST, "Post correction", Control::Toggle { on: true }).greyed());
    } else {
        rows.push(
            PropertyRow::new(SHAPE, "Brush shape", Control::Choice { options: names(&["Square"]), selected: 0 })
                .greyed(),
        );
    }
    rows
}

fn set_frame(e: &mut Editor, id: u32, value: f32) -> bool {
    let mut s = e.frame_settings();
    let on = value >= 0.5;
    match id {
        frame_item::DRAW => s.draw = on,
        frame_item::HOW => s.new_folder = value < 0.5,
        frame_item::RASTER => s.raster = on,
        frame_item::FILL => s.fill = on,
        frame_item::SIZE => s.width = value,
        frame_item::VERTICAL => s.vertical_gutter = value.round(),
        frame_item::HORIZONTAL => s.horizontal_gutter = value.round(),
        frame_item::PREFERENCES => s.prefs_gutters = on,
        _ => return false,
    }
    e.set_frame_settings(s);
    true
}

/// The comic tool's balloon and lines rows: balloon sub tool s's row r is `BALLOON + 16 s + r`,
/// lines sub tool s's row r is `STREAM + 32 s + r`.
pub mod comic_item {
    pub const BALLOON: u32 = 9800;
    pub const BALLOON_END: u32 = BALLOON + 16 * 8;
    pub const STREAM: u32 = 10_000;
    pub const STREAM_END: u32 = STREAM + 32 * 14;
    // a balloon's rows
    pub const LINE_COLOUR: u32 = 0;
    pub const FILL_COLOUR: u32 = 1;
    pub const HOW: u32 = 2;
    pub const TONING: u32 = 3;
    pub const FIGURE: u32 = 4;
    pub const CORNERS: u32 = 5;
    pub const ROUND: u32 = 6;
    pub const SIZE: u32 = 7;
    pub const ANTI_ALIASING: u32 = 8;
    pub const SHAPE: u32 = 9;
    pub const CURVE: u32 = 10;
    pub const STABILIZATION: u32 = 11;
    pub const BEND: u32 = 12;
    pub const TAIL_WIDTH: u32 = 13;
    // a lines tool's rows
    pub const DEST: u32 = 0;
    pub const S_TONING: u32 = 1;
    pub const MAKE_CURVE: u32 = 2;
    pub const ANGLE: u32 = 3;
    pub const S_SIZE: u32 = 4;
    pub const GAP_ANGLE: u32 = 5;
    pub const GAP_DISTANCE: u32 = 6;
    pub const GAP: u32 = 7;
    pub const GROUP: u32 = 8;
    pub const LENGTH: u32 = 9;
    pub const EXTEND: u32 = 10;
    pub const BASE: u32 = 11;
    pub const START_GAP: u32 = 12;
    pub const JAG: u32 = 13;
    pub const TAPER: u32 = 14;
    pub const FILL: u32 = 15;
    // the rows under a lines tool's "+" (measured: the disarrays, the groups' gap, the ends)
    pub const SIZE_DISARRAY: u32 = 16;
    pub const GAP_DISARRAY: u32 = 17;
    pub const GROUP_DISARRAY: u32 = 18;
    pub const GROUP_GAP: u32 = 19;
    pub const LENGTH_DISARRAY: u32 = 20;
    pub const TAPER_START: u32 = 21;
    pub const TAPER_END: u32 = 22;
    // the uneven reference's (measured: Number 2..200, Height 1..10000)
    pub const JAG_NUMBER: u32 = 23;
    pub const JAG_HEIGHT: u32 = 24;

    /// Whether lines row `r` is a disarray's cells.
    pub fn is_disarray(r: u32) -> bool {
        matches!(r, SIZE_DISARRAY | GAP_DISARRAY | GROUP_DISARRAY | LENGTH_DISARRAY)
    }
}

/// The rows under lines row `r`'s "+" (measured), none when it has none.
fn stream_under(r: u32) -> &'static [u32] {
    use comic_item::*;
    match r {
        S_SIZE => &[SIZE_DISARRAY],
        GAP_DISTANCE | GAP => &[GAP_DISARRAY],
        GROUP => &[GROUP_DISARRAY, GROUP_GAP],
        LENGTH => &[LENGTH_DISARRAY],
        TAPER => &[TAPER_START, TAPER_END],
        JAG => &[JAG_NUMBER, JAG_HEIGHT],
        _ => &[],
    }
}

/// A disarray's cells (measured: five, lit up to its share in quarters and one, 25 % two).
fn disarray_cells(item: u32, share: Option<f32>, last: bool) -> PropertyRow {
    let v = share.unwrap_or(0.0).clamp(0.0, 1.0);
    PropertyRow::new(
        item,
        "Disarray",
        Control::Levels { cells: 5, lit: (v * 4.0).round() as u32 + 1, value: v * 100.0 },
    )
    .checked(share.is_some())
    .under(last)
}

/// The bit keeping whether lines row `r`'s "+" is open (the gap by distance shares the gap's).
fn plus_bit(r: u32) -> u32 {
    1 << if r == comic_item::GAP_DISTANCE { comic_item::GAP } else { r }
}

/// Opens or closes the rows under lines row `id`'s "+" (in every lines tool, measured).
pub fn toggle_plus(e: &mut Editor, id: u32) {
    if let Some(&(parent, _)) = PLUS_ROWS.iter().find(|(parent, _)| *parent == id) {
        e.toggle_texture_plus(parent == item::DUAL_TEXTURE_DENSITY);
        return;
    }
    if id == operation_item::TILING {
        e.toggle_tiling_open();
        return;
    }
    if id == operation_item::TRANSPARENT {
        e.toggle_transparent_open();
        return;
    }
    if id == operation_item::KEY_TRANSFORM {
        e.toggle_key_rows_open();
        return;
    }
    if is_scene_row(id) {
        e.scene_tools_mut().open ^= 1 << (id - scene_item::HEAD).min(7);
        return;
    }
    if (comic_item::STREAM..comic_item::STREAM_END).contains(&id) {
        let r = (id - comic_item::STREAM) % 32;
        e.comic_settings_mut().open ^= plus_bit(r);
    }
}

/// Which rows each lines sub tool shows, in order (measured).
const STREAM_ROWS: [&[u32]; 14] = {
    use comic_item::*;
    [
        // flash pattern, flash, dense flash, sea urchin flash, firework
        &[DEST, MAKE_CURVE, S_SIZE, GAP_ANGLE, GAP_DISTANCE, LENGTH, START_GAP, JAG, TAPER],
        &[DEST, S_TONING, FILL, MAKE_CURVE, S_SIZE, GAP_ANGLE, GAP_DISTANCE, LENGTH, START_GAP, TAPER],
        &[DEST, S_TONING, FILL, MAKE_CURVE, S_SIZE, GAP_ANGLE, GAP_DISTANCE, LENGTH, TAPER],
        &[DEST, FILL, MAKE_CURVE, S_SIZE, GAP_ANGLE, GAP_DISTANCE, LENGTH, START_GAP, JAG],
        &[DEST, S_TONING, FILL, MAKE_CURVE, S_SIZE, GAP_ANGLE, GAP_DISTANCE, LENGTH, START_GAP, TAPER],
        // scattered, dark (curved), dense, brightness, burst focus lines
        &[DEST, MAKE_CURVE, S_SIZE, GAP_ANGLE, GAP_DISTANCE, GROUP, START_GAP],
        &[DEST, MAKE_CURVE, S_SIZE, GAP_ANGLE, GAP_DISTANCE, GROUP, START_GAP],
        &[DEST, MAKE_CURVE, S_SIZE, GAP_ANGLE, GAP_DISTANCE, START_GAP, JAG],
        &[DEST, S_SIZE, GAP_ANGLE, GAP_DISTANCE, LENGTH, START_GAP, TAPER],
        &[DEST, S_TONING, S_SIZE, GAP_ANGLE, GAP_DISTANCE, LENGTH, START_GAP, TAPER],
        // scattered, dark speed lines, gloom, rain
        &[DEST, MAKE_CURVE, ANGLE, S_SIZE, GAP, GROUP, LENGTH, EXTEND, BASE, START_GAP, TAPER],
        &[DEST, MAKE_CURVE, ANGLE, S_SIZE, GAP, GROUP, LENGTH, EXTEND, BASE, START_GAP, TAPER],
        &[DEST, MAKE_CURVE, ANGLE, S_SIZE, GAP, START_GAP, TAPER],
        &[DEST, MAKE_CURVE, ANGLE, S_SIZE, GAP, LENGTH, EXTEND, START_GAP, TAPER],
    ]
};

/// Balloon sub tool `sub`'s rows (measured): line and fill colours, how to add, toning, the
/// figure with its corners' roundness, the line's width and anti-aliasing work; the brush shape
/// shows greyed. A tail's: how to bend and its width.
pub fn balloon_rows(e: &Editor, sub: u8) -> Vec<PropertyRow> {
    use crate::editor::comic::{TAIL, THOUGHT_TAIL};
    use comic_item::*;
    let id = |r: u32| BALLOON + 16 * u32::from(sub) + r;
    let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let c = e.comic_settings();
    if sub == TAIL || sub == THOUGHT_TAIL {
        let t = c
            .tails
            .get(usize::from(sub == THOUGHT_TAIL))
            .copied()
            .unwrap_or(crate::editor::comic::ComicSettings::default().tails[0]);
        return vec![
            PropertyRow::new(
                id(BEND),
                "How to bend",
                Control::Choice {
                    options: names(&["Straight line", "Polyline", "Spline"]),
                    selected: u32::from(t.bend.code()),
                },
            ),
            PropertyRow::new(id(TAIL_WIDTH), "Width of tail", slider(0.1, 1000.0, 0.1, t.width, "")),
        ];
    }
    let Some(b) = c.balloons.get(usize::from(sub)) else { return Vec::new() };
    let swatches =
        |from: crate::editor::comic::ColourFrom, own: craftstudiopaint_engine::colour::Rgba| Control::Swatches {
            colours: vec![rgb(e.colour()), rgb(e.sub_colour()), rgb(own)],
            selected: from.index() as u32,
        };
    let mut rows = vec![
        PropertyRow::new(id(LINE_COLOUR), "Line color", swatches(b.line_colour, b.own_line)),
        PropertyRow::new(id(FILL_COLOUR), "Fill color", swatches(b.fill_colour, b.own_fill)),
        PropertyRow::new(
            id(HOW),
            "How to add",
            Control::Choice {
                options: names(&["Create new layer", "Add to selected layer"]),
                selected: u32::from(b.add_to_selected),
            },
        ),
        PropertyRow::new(id(TONING), "Toning", Control::Toggle { on: b.toning }),
    ];
    match sub {
        // the box balloons' figure (measured: rectangle chosen, its corners rounded)
        0 | 1 | 4 => {
            rows.push(PropertyRow::new(
                id(FIGURE),
                "Figure",
                buttons(&[Icon::FigureRect, Icon::FigureEllipse, Icon::FigurePolygon], usize::from(b.figure.min(2))),
            ));
            if b.figure == 2 {
                rows.push(PropertyRow::new(
                    id(CORNERS),
                    "Number of corners",
                    slider(3.0, 64.0, 1.0, b.corners as f32, ""),
                ));
            }
            if b.figure != 1 {
                rows.push(
                    PropertyRow::new(
                        id(ROUND),
                        "Roundness of corner",
                        slider(0.0, 100.0, 0.1, b.round.unwrap_or(100.0), ""),
                    )
                    .checked(b.round.is_some()),
                );
            }
        }
        2 => rows.push(PropertyRow::new(
            id(FIGURE),
            "Figure",
            buttons(&[Icon::FigureRect, Icon::FigureEllipse, Icon::FigurePolygon], usize::from(b.figure.min(2))),
        )),
        3 => rows.push(PropertyRow::new(
            id(CURVE),
            "Curve",
            Control::Choice { options: names(&crate::editor::rulers::CURVES), selected: u32::from(b.curve) },
        )),
        _ => {}
    }
    let unit = if b.mm { "mm" } else { "" };
    rows.push(PropertyRow::new(id(SIZE), "Brush Size", log_slider(0.1, 1000.0, 0.1, b.size, unit)));
    rows.push(PropertyRow::new(
        id(ANTI_ALIASING),
        "Anti-aliasing",
        buttons(&AA_ICONS, usize::from(b.anti_aliasing.min(3))),
    ));
    rows.push(
        PropertyRow::new(id(SHAPE), "Brush shape", Control::Choice { options: vec![String::new()], selected: 0 })
            .greyed(),
    );
    if sub == crate::editor::comic::BALLOON_PEN {
        rows.push(PropertyRow::new(id(STABILIZATION), "Stabilization", log_slider(0.0, 100.0, 1.0, 4.0, "")).greyed());
    }
    rows
}

/// Lines sub tool `sub`'s rows (its place in `STREAM_SUBS`; measured): the destination, size,
/// gaps by angle or distance, groups, length, extending, reference position, the gap from it, the
/// uneven reference, starting and ending and the middle's fill.
pub fn stream_rows(e: &Editor, sub: u8) -> Vec<PropertyRow> {
    use comic_item::*;
    use craftstudiopaint_engine::comic::StreamKind;
    let id = |r: u32| STREAM + 32 * u32::from(sub) + r;
    let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let Some(t) = e.comic_settings().streams.get(usize::from(sub)) else { return Vec::new() };
    let s = &t.settings;
    let speed = t.kind == StreamKind::Speed;
    let which = if speed { "speed line" } else { "focus line" };
    let stream_row = |r: u32| match r {
        DEST => PropertyRow::new(
            id(r),
            "Destination layer",
            Control::Choice {
                options: vec![
                    "Draw on editing layer".into(),
                    format!("Always create {which} layer"),
                    format!("Draw on {which} layer"),
                ],
                selected: u32::from(t.destination.min(2)),
            },
        ),
        S_TONING => PropertyRow::new(id(r), "Toning", Control::Toggle { on: t.toning }),
        MAKE_CURVE => PropertyRow::new(id(r), "Make curve", Control::Toggle { on: t.make_curve }),
        ANGLE => PropertyRow::new(id(r), "Angle", slider(-360.0, 360.0, 0.1, s.angle, "")),
        S_SIZE => PropertyRow::new(id(r), "Brush Size", log_slider(0.1, 1000.0, 0.1, s.size, "")),
        GAP_ANGLE => PropertyRow::new(
            id(r),
            "Gap of line (angle)",
            slider(0.1, 90.0, 0.1, if s.gap_by_angle { s.gap } else { 2.0 }, ""),
        )
        .checked(s.gap_by_angle),
        GAP_DISTANCE => PropertyRow::new(
            id(r),
            "Gap of line (distance)",
            slider(0.1, 1000.0, 0.1, if s.gap_by_angle { 10.0 } else { s.gap }, ""),
        )
        .checked(!s.gap_by_angle),
        GAP => PropertyRow::new(id(r), "Gap of line", slider(0.1, 1000.0, 0.1, s.gap, "")),
        GROUP => PropertyRow::new(id(r), "Grouping", slider(1.0, 100.0, 1.0, s.group.map_or(5.0, |g| g.0), ""))
            .checked(s.group.is_some()),
        LENGTH => PropertyRow::new(id(r), "Length", slider(1.0, 10_000.0, 1.0, s.length, "")),
        EXTEND => PropertyRow::new(id(r), "Extend lines", Control::Toggle { on: s.extend }),
        BASE => PropertyRow::new(
            id(r),
            "Reference position",
            Control::Choice {
                options: if speed {
                    names(&["Starting point", "Middle point", "Ending point"])
                } else {
                    names(&["Inner side", "Middle point", "Outer side"])
                },
                selected: u32::from(s.base.code()),
            },
        ),
        START_GAP => PropertyRow::new(
            id(r),
            "Gap from reference position",
            slider(0.0, 10_000.0, 1.0, s.start_disarray.unwrap_or(if speed { 50.0 } else { 100.0 }), ""),
        )
        .checked(s.start_disarray.is_some()),
        JAG => PropertyRow::new(id(r), "Uneven reference position", Control::Toggle { on: s.jag.is_some() }),
        TAPER => PropertyRow::new(
            id(r),
            "Starting and ending",
            Control::Choice {
                options: names(&["None", "Brush Size"]),
                selected: u32::from(s.taper_in.is_some() || s.taper_out.is_some()),
            },
        ),
        _ => {
            PropertyRow::new(id(FILL), "Fill center", slider(0.0, 100.0, 1.0, s.fill.map_or(100.0, |f| f * 100.0), ""))
                .checked(s.fill.is_some())
        }
    };
    let open = e.comic_settings().open;
    let group = s.group.unwrap_or((5.0, Some(0.25), 8.0));
    let under_row = |r: u32, last: bool| match r {
        SIZE_DISARRAY => disarray_cells(id(r), s.size_disarray, last),
        GAP_DISARRAY => disarray_cells(id(r), s.gap_disarray, last),
        GROUP_DISARRAY => {
            let row = disarray_cells(id(r), group.1, last);
            if s.group.is_some() { row } else { row.greyed() }
        }
        LENGTH_DISARRAY => disarray_cells(id(r), s.length_disarray, last),
        GROUP_GAP => {
            let row = PropertyRow::new(id(r), "Gap", slider(0.0, 100.0, 1.0, group.2, "")).under(last);
            if s.group.is_some() { row } else { row.greyed() }
        }
        TAPER_START => {
            PropertyRow::new(id(r), "Starting", slider(0.0, 100.0, 0.1, s.taper_in.unwrap_or(0.2) * 100.0, ""))
                .checked(s.taper_in.is_some())
                .under(last)
        }
        // measured: the number's bar straight, the height's logarithmic
        JAG_NUMBER | JAG_HEIGHT => {
            let (n, h) = s.jag.unwrap_or((24, 100.0));
            let row = if r == JAG_NUMBER {
                PropertyRow::new(id(r), "Number", slider(2.0, 200.0, 1.0, n as f32, ""))
            } else {
                PropertyRow::new(id(r), "Height", log_slider(1.0, 10_000.0, 1.0, h, ""))
            }
            .under(last);
            if s.jag.is_some() { row } else { row.greyed() }
        }
        _ => PropertyRow::new(id(r), "Ending", slider(0.0, 100.0, 0.1, s.taper_out.unwrap_or(0.2) * 100.0, ""))
            .checked(s.taper_out.is_some())
            .under(last),
    };
    let mut rows = Vec::new();
    for &r in STREAM_ROWS.get(usize::from(sub)).copied().unwrap_or(&[]) {
        let under = stream_under(r);
        if under.is_empty() {
            rows.push(stream_row(r));
            continue;
        }
        let shown = open & plus_bit(r) != 0;
        rows.push(stream_row(r).plus(shown));
        if shown {
            for (k, &u) in under.iter().enumerate() {
                rows.push(under_row(u, k + 1 == under.len()));
            }
        }
    }
    rows
}

/// Sets comic row `id` to `value`.
fn set_comic(e: &mut Editor, id: u32, value: f32) -> bool {
    use comic_item::*;
    use craftstudiopaint_engine::comic::{BasePoint, TailBend};
    let on = value >= 0.5;
    let index = value.round().max(0.0) as usize;
    if (BALLOON..BALLOON_END).contains(&id) {
        let (sub, r) = (((id - BALLOON) / 16) as u8, (id - BALLOON) % 16);
        let c = e.comic_settings_mut();
        if sub == crate::editor::comic::TAIL || sub == crate::editor::comic::THOUGHT_TAIL {
            let Some(t) = c.tails.get_mut(usize::from(sub == crate::editor::comic::THOUGHT_TAIL)) else { return false };
            match r {
                BEND => t.bend = TailBend::from_code(index.min(2) as u8),
                TAIL_WIDTH => t.width = value.clamp(0.1, 1000.0),
                _ => return false,
            }
            return true;
        }
        let Some(b) = c.balloons.get_mut(usize::from(sub)) else { return false };
        match r {
            LINE_COLOUR => b.line_colour = crate::editor::comic::ColourFrom::from_index(index),
            FILL_COLOUR => b.fill_colour = crate::editor::comic::ColourFrom::from_index(index),
            HOW => b.add_to_selected = index == 1,
            TONING => b.toning = on,
            FIGURE => b.figure = index.min(2) as u8,
            CORNERS => b.corners = value.round().clamp(3.0, 64.0) as u32,
            ROUND => b.round = Some(value.clamp(0.0, 100.0)),
            SIZE => b.size = value.clamp(0.1, 1000.0),
            ANTI_ALIASING => b.anti_aliasing = index.min(3) as u8,
            CURVE => b.curve = index.min(crate::editor::rulers::CURVES.len() - 1) as u8,
            _ => return false,
        }
        return true;
    }
    let (sub, r) = (((id - STREAM) / 32) as usize, (id - STREAM) % 32);
    let Some(t) = e.comic_settings_mut().streams.get_mut(sub) else { return false };
    let s = &mut t.settings;
    let share = Some((value / 100.0).clamp(0.0, 1.0));
    match r {
        DEST => t.destination = index.min(2) as u8,
        S_TONING => t.toning = on,
        MAKE_CURVE => t.make_curve = on,
        SIZE_DISARRAY => s.size_disarray = share,
        GAP_DISARRAY => s.gap_disarray = share,
        LENGTH_DISARRAY => s.length_disarray = share,
        GROUP_DISARRAY | GROUP_GAP => {
            let Some(g) = s.group.as_mut() else { return false };
            if r == GROUP_GAP {
                g.2 = value.round().clamp(0.0, 100.0);
            } else {
                g.1 = share;
            }
        }
        TAPER_START => s.taper_in = share,
        TAPER_END => s.taper_out = share,
        JAG_NUMBER | JAG_HEIGHT => {
            let Some(j) = s.jag.as_mut() else { return false };
            if r == JAG_NUMBER {
                j.0 = value.round().clamp(2.0, 200.0) as u32;
            } else {
                j.1 = value.round().clamp(1.0, 10_000.0);
            }
        }
        ANGLE => s.angle = value.clamp(-360.0, 360.0),
        S_SIZE => s.size = value.clamp(0.1, 1000.0),
        GAP_ANGLE => {
            s.gap_by_angle = true;
            s.gap = value.clamp(0.1, 90.0);
        }
        GAP_DISTANCE => {
            s.gap_by_angle = false;
            s.gap = value.clamp(0.1, 1000.0);
        }
        GAP => s.gap = value.clamp(0.1, 1000.0),
        GROUP => {
            let (_, d, g) = s.group.unwrap_or((5.0, Some(0.25), 8.0));
            s.group = Some((value.round().clamp(1.0, 100.0), d, g));
        }
        LENGTH => s.length = value.clamp(1.0, 10_000.0),
        EXTEND => s.extend = on,
        BASE => s.base = BasePoint::from_code(index.min(2) as u8),
        START_GAP => s.start_disarray = Some(value.clamp(0.0, 10_000.0)),
        JAG => s.jag = on.then(|| s.jag.unwrap_or((24, 100.0))),
        TAPER => {
            if index == 0 {
                (s.taper_in, s.taper_out) = (None, None);
            } else if s.taper_in.is_none() && s.taper_out.is_none() {
                (s.taper_in, s.taper_out) = (Some(0.2), Some(0.2));
            }
        }
        FILL => s.fill = Some((value / 100.0).clamp(0.0, 1.0)),
        _ => return false,
    }
    true
}

/// Turns a comic row's checkbox on or off.
fn set_comic_check(e: &mut Editor, id: u32, on: bool) -> bool {
    use comic_item::*;
    if (BALLOON..BALLOON_END).contains(&id) {
        let (sub, r) = (((id - BALLOON) / 16) as usize, (id - BALLOON) % 16);
        let Some(b) = e.comic_settings_mut().balloons.get_mut(sub) else { return false };
        if r != ROUND {
            return false;
        }
        b.round = on.then(|| b.round.unwrap_or(100.0));
        return true;
    }
    if !(STREAM..STREAM_END).contains(&id) {
        return false;
    }
    let (sub, r) = (((id - STREAM) / 32) as usize, (id - STREAM) % 32);
    let Some(t) = e.comic_settings_mut().streams.get_mut(sub) else { return false };
    let s = &mut t.settings;
    match r {
        GAP_ANGLE if on && !s.gap_by_angle => {
            s.gap_by_angle = true;
            s.gap = 2.0;
        }
        GAP_DISTANCE if on && s.gap_by_angle => {
            s.gap_by_angle = false;
            s.gap = 10.0;
        }
        GAP_ANGLE | GAP_DISTANCE => {}
        GROUP => s.group = on.then(|| s.group.unwrap_or((5.0, Some(0.25), 8.0))),
        START_GAP => s.start_disarray = on.then(|| s.start_disarray.unwrap_or(100.0)),
        SIZE_DISARRAY => s.size_disarray = on.then(|| s.size_disarray.unwrap_or(0.5)),
        GAP_DISARRAY => s.gap_disarray = on.then(|| s.gap_disarray.unwrap_or(0.5)),
        LENGTH_DISARRAY => s.length_disarray = on.then(|| s.length_disarray.unwrap_or(0.5)),
        GROUP_DISARRAY => {
            let Some(g) = s.group.as_mut() else { return false };
            g.1 = on.then(|| g.1.unwrap_or(0.25));
        }
        TAPER_START => s.taper_in = on.then(|| s.taper_in.unwrap_or(0.2)),
        TAPER_END => s.taper_out = on.then(|| s.taper_out.unwrap_or(0.2)),
        FILL => s.fill = on.then(|| s.fill.unwrap_or(1.0)),
        _ => return false,
    }
    true
}

/// The operation tool's rows (measured, per sub tool and what is picked).
pub mod operation_item {
    pub const TRANSPARENT: u32 = 9300;
    pub const SELECTABLE: u32 = 9301;
    pub const SELECTION_MODE: u32 = 9302;
    pub const MAIN_COLOUR: u32 = 9303;
    pub const SUB_COLOUR: u32 = 9304;
    pub const SIZE: u32 = 9305;
    pub const SHAPE: u32 = 9306;
    pub const THICKNESS: u32 = 9307;
    pub const MODE: u32 = 9308;
    pub const FRAME_SNAP: u32 = 9309;
    pub const FRAME_GUTTERS: u32 = 9310;
    pub const FRAME_DRAW: u32 = 9311;
    pub const FRAME_LINES: u32 = 9312;
    // an image material layer's placing (measured rows)
    pub const IMAGE_BUTTONS: u32 = 9313;
    pub const IMAGE_MODE: u32 = 9314;
    pub const IMAGE_CENTRE: u32 = 9315;
    pub const SCALE_W: u32 = 9316;
    pub const SCALE_H: u32 = 9317;
    pub const KEEP_ASPECT: u32 = 9318;
    pub const ROTATION: u32 = 9319;
    pub const POSITION: u32 = 9320;
    pub const TILING: u32 = 9321;
    pub const TILING_DIRECTION: u32 = 9322;
    // the rows in "Operation of transparent part" (measured)
    pub const T_SWITCH: u32 = 9323;
    pub const T_OPERATE: u32 = 9324;
    pub const T_3D: u32 = 9325;
    pub const T_PARALLEL: u32 = 9326;
    pub const T_AREA: u32 = 9327;
    pub const T_AREA_OF: u32 = 9328;
    pub const T_MOVE: u32 = 9329;
    pub const T_ALL: u32 = 9330;
    pub const T_CAMERA: u32 = 9331;
    // a perspective ruler's rows (measured)
    pub const PERSPECTIVE_SNAP: u32 = 9332;
    pub const PERSPECTIVE_FIX: u32 = 9333;
    pub const PERSPECTIVE_FISHEYE: u32 = 9334;
    // a keyed layer's keys (the official help's rows): the whole transform, where it stands, its
    // scale, its turn, its centre of rotation, its opacity
    pub const KEY_TRANSFORM: u32 = 9335;
    pub const KEY_PLACE: u32 = 9336;
    pub const KEY_PLACE_X: u32 = 9337;
    pub const KEY_PLACE_Y: u32 = 9338;
    pub const KEY_SCALE: u32 = 9339;
    pub const KEY_SCALE_W: u32 = 9340;
    pub const KEY_SCALE_H: u32 = 9341;
    pub const KEY_ASPECT: u32 = 9342;
    pub const KEY_TURN: u32 = 9343;
    pub const KEY_CENTRE: u32 = 9344;
    pub const KEY_CENTRE_X: u32 = 9345;
    pub const KEY_CENTRE_Y: u32 = 9346;
    pub const KEY_OPACITY: u32 = 9347;
    pub const LAST: u32 = 9347;
}

/// The object sub tool's rows (measured): its two folded sections and the selection mode; with a
/// vector line picked, the line's main colour (a press gives it the main colour), sub colour,
/// brush size (it changes the picked lines), brush shape, whether scaling changes the lines'
/// thickness, and the mode. The select layer sub tool shows none.
pub fn operation_rows(e: &Editor, sub: u8) -> Vec<PropertyRow> {
    use operation_item::*;
    if sub != 0 {
        return Vec::new();
    }
    let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let mut rows = vec![
        PropertyRow::new(
            TRANSPARENT,
            "",
            Control::Choice { options: names(&["Operation of transparent part"]), selected: 0 },
        )
        .plus(e.transparent_open()),
    ];
    // its rows (measured, with their ticks); only Select area by dragging and its "Objects in
    // this layer", and a keyed layer moved from inside its box, are built
    if e.transparent_open() {
        let tick = |id, label: &str, on: bool| PropertyRow::new(id, label, Control::Toggle { on }).under(false);
        let area = e.object_area();
        rows.extend([
            tick(T_SWITCH, "Switch to a different layer", true).greyed(),
            PropertyRow::new(T_OPERATE, "Operate object by dragging:", Control::Label).under(false),
            tick(T_3D, "Use 3D layer", true).greyed(),
            tick(T_PARALLEL, "Set direction of parallel line ruler", false).greyed(),
            tick(T_AREA, "Select area by dragging", area),
            PropertyRow::new(
                T_AREA_OF,
                "",
                Control::Radio {
                    options: names(&["Layer", "Objects in this layer", "Control point"]),
                    selected: u32::from(e.object_area_of()),
                    off: vec![0, 2],
                },
            )
            .under(false)
            .greyed_if(!area),
            PropertyRow::new(T_MOVE, "Move within transformation frame by dragging:", Control::Label).under(false),
            tick(T_ALL, "Enable on all layers", e.object_move_all()),
            tick(T_CAMERA, "Enable for 2D camera folders only", true).under(true).greyed(),
        ]);
    }
    rows.extend([
        PropertyRow::new(SELECTABLE, "", Control::Choice { options: names(&["Selectable object"]), selected: 0 })
            .greyed(),
        PropertyRow::new(
            SELECTION_MODE,
            "Selection mode",
            Control::Buttons {
                icons: vec![Icon::SelNew, Icon::SelAdd, Icon::SelRemove, Icon::SelIntersect],
                selected: u32::from(e.object_select_mode()),
            },
        ),
    ]);
    // a layer its keyframes move: its keys at the frame shown
    if let Some(keys) = key_rows(e) {
        rows.extend(keys);
        return rows;
    }
    // a 3D layer of ours: its categories
    if let Some(scene) = folded_rows(e) {
        rows.extend(scene);
        return rows;
    }
    // an image material layer chosen (measured): its placing
    if let Some(m) = e.image_material() {
        let keep = (m.scale_x - m.scale_y).abs() < 1e-3;
        rows.extend([
            PropertyRow::new(
                IMAGE_BUTTONS,
                "",
                Control::Buttons {
                    icons: vec![Icon::ResetRotation, Icon::FlipHorizontal, Icon::FlipVertical],
                    selected: u32::MAX,
                },
            ),
            PropertyRow::new(IMAGE_MODE, "Mode", Control::Choice { options: names(&["Scale/Rotate"]), selected: 0 })
                .greyed(),
            PropertyRow::new(
                IMAGE_CENTRE,
                "Center of rotation",
                Control::Choice { options: names(&["Center"]), selected: 0 },
            )
            .greyed(),
            PropertyRow::new(SCALE_W, "Scale ratio W", slider(1.0, 1000.0, 1.0, m.scale_x, "")),
            PropertyRow::new(SCALE_H, "Scale ratio H", slider(1.0, 1000.0, 1.0, m.scale_y, "")),
            PropertyRow::new(KEEP_ASPECT, "Keep aspect ratio", Control::Toggle { on: keep }),
            PropertyRow::new(ROTATION, "Rotation angle", slider(-360.0, 360.0, 0.1, m.angle, "")),
            PropertyRow::new(
                POSITION,
                "Adjust position",
                Control::Choice { options: names(&["Free position"]), selected: 0 },
            )
            .greyed(),
            // measured: Tiling ticked or not with its three ways of repeating, and under its "+"
            // the direction's three buttons
            PropertyRow::new(
                TILING,
                "Tiling",
                Control::Buttons {
                    icons: vec![Icon::EdgeRepeat, Icon::EdgeReverse, Icon::FlipHorizontal],
                    selected: m.tile_method as u32,
                },
            )
            .checked(m.tiling)
            .plus(e.tiling_open()),
        ]);
        if e.tiling_open() {
            let row = PropertyRow::new(
                TILING_DIRECTION,
                "Tiling direction",
                Control::Buttons {
                    icons: vec![Icon::Expand, Icon::FlipHorizontal, Icon::FlipVertical],
                    selected: m.tile_direction as u32,
                },
            )
            .under(true);
            rows.push(if m.tiling { row } else { row.greyed() });
        }
        return rows;
    }
    // a frame folder chosen (measured): its frames' settings
    if let Some(f) = e.chosen_frame() {
        rows.extend([
            PropertyRow::new(FRAME_SNAP, "Snap to other frame borders", Control::Toggle { on: true }).greyed(),
            PropertyRow::new(
                FRAME_GUTTERS,
                "Keep gutters aligned",
                Control::Choice { options: names(&["Horizontal & vertical"]), selected: 0 },
            )
            .greyed(),
            PropertyRow::new(FRAME_DRAW, "Draw border", Control::Toggle { on: f.draw }),
            PropertyRow::new(
                MAIN_COLOUR,
                "Main color",
                Control::Swatches { colours: vec![rgb(f.colour)], selected: 0 },
            ),
            PropertyRow::new(SUB_COLOUR, "Sub color", Control::Swatches { colours: vec![0xFFFFFF], selected: 0 })
                .greyed(),
            PropertyRow::new(FRAME_LINES, "Snap lines to selected frame borders", Control::Toggle { on: true })
                .greyed(),
            PropertyRow::new(
                SIZE,
                "Brush Size",
                slider(0.1, craftstudiopaint_engine::frames::MAX_WIDTH, 0.1, f.width, ""),
            ),
            PropertyRow::new(SHAPE, "Brush shape", Control::Choice { options: names(&["Square"]), selected: 0 })
                .greyed(),
        ]);
        return rows;
    }
    // the chosen layer's perspective ruler, a point or guide of it picked (measured rows; Fix eye
    // level live, the Grid's buttons not built)
    if !e.perspective_picked_points().is_empty() {
        let fixed = e.perspective_level_fixed() == Some(true);
        rows.extend([
            PropertyRow::new(PERSPECTIVE_SNAP, "Snap lines to selected rulers", Control::Toggle { on: true }).greyed(),
            PropertyRow::new(PERSPECTIVE_FIX, "Fix eye level", Control::Toggle { on: fixed }),
            PropertyRow::new(PERSPECTIVE_FISHEYE, "Fisheye perspective", Control::Toggle { on: false }).greyed(),
        ]);
        return rows;
    }
    let line = e.picked().and_then(|p| {
        e.document().layer(p.layer).and_then(|l| p.lines.first().and_then(|i| l.strokes.get(*i))).cloned()
    });
    if let Some(line) = line {
        rows.push(PropertyRow::new(
            MAIN_COLOUR,
            "Main color",
            Control::Swatches { colours: vec![rgb(line.colour)], selected: 0 },
        ));
        rows.push(
            PropertyRow::new(SUB_COLOUR, "Sub color", Control::Swatches { colours: vec![rgb(line.sub)], selected: 0 })
                .greyed(),
        );
        rows.push(PropertyRow::new(
            SIZE,
            "Brush Size",
            slider(
                craftstudiopaint_engine::subtool::MIN_SIZE,
                craftstudiopaint_engine::subtool::MAX_SIZE,
                0.1,
                line.settings.size_px(),
                "",
            ),
        ));
        rows.push(
            PropertyRow::new(SHAPE, "Brush shape", Control::Choice { options: vec![String::new()], selected: 0 })
                .greyed(),
        );
        rows.push(PropertyRow::new(
            THICKNESS,
            "Adjust line thickness when scaling",
            Control::Toggle { on: e.object_thickness() },
        ));
        rows.push(
            PropertyRow::new(
                MODE,
                "Mode",
                Control::Choice { options: names(&["Move control points & Scale/Rotate"]), selected: 0 },
            )
            .greyed(),
        );
    }
    rows
}

fn set_operation(e: &mut Editor, id: u32, value: f32) -> bool {
    if (operation_item::KEY_TRANSFORM..=operation_item::KEY_OPACITY).contains(&id) {
        return set_key_row(e, id, value);
    }
    // an image material layer's placing: the scale keeping its ratio when both are alike
    if (operation_item::IMAGE_BUTTONS..=operation_item::TILING_DIRECTION).contains(&id) && e.image_material().is_some()
    {
        return match id {
            operation_item::SCALE_W | operation_item::SCALE_H => e.edit_image_material(|m| {
                let keep = (m.scale_x - m.scale_y).abs() < 1e-3;
                let v = value.clamp(1.0, 1000.0);
                if id == operation_item::SCALE_W {
                    m.scale_x = v
                } else {
                    m.scale_y = v
                }
                if keep {
                    (m.scale_x, m.scale_y) = (v, v);
                }
            }),
            operation_item::ROTATION => e.edit_image_material(|m| m.angle = value.clamp(-360.0, 360.0)),
            operation_item::KEEP_ASPECT => e.edit_image_material(|m| {
                if value >= 0.5 {
                    m.scale_y = m.scale_x;
                }
            }),
            operation_item::IMAGE_BUTTONS => e.edit_image_material(|m| match value.round() as i32 {
                0 => m.angle = 0.0,
                1 => m.flip_x = !m.flip_x,
                _ => m.flip_y = !m.flip_y,
            }),
            operation_item::TILING => e.edit_image_material(|m| {
                m.tile_method =
                    craftstudiopaint_engine::image_layer::TileMethod::from_index(value.round().clamp(0.0, 2.0) as u8);
            }),
            operation_item::TILING_DIRECTION => e.edit_image_material(|m| {
                m.tile_direction = craftstudiopaint_engine::image_layer::TileDirection::from_index(
                    value.round().clamp(0.0, 2.0) as u8,
                );
            }),
            _ => false,
        };
    }
    match id {
        operation_item::T_AREA => {
            e.set_object_area(value >= 0.5);
            true
        }
        operation_item::T_ALL => {
            e.set_object_move_all(value >= 0.5);
            true
        }
        operation_item::T_AREA_OF => {
            e.set_object_area_of(value.round().clamp(0.0, 2.0) as u8);
            true
        }
        operation_item::SELECTION_MODE => {
            e.set_object_select_mode(value.round().clamp(0.0, 3.0) as u8);
            true
        }
        operation_item::FRAME_DRAW => e.edit_chosen_frame(|f| f.draw = value >= 0.5),
        operation_item::PERSPECTIVE_FIX => {
            e.perspective_level_fixed() == Some(value >= 0.5) || e.perspective_fix_level()
        }
        operation_item::MAIN_COLOUR if e.chosen_frame().is_some() => {
            let c = e.colour();
            e.edit_chosen_frame(|f| f.colour = c)
        }
        operation_item::SIZE if e.chosen_frame().is_some() => e.edit_chosen_frame(|f| f.width = value),
        operation_item::MAIN_COLOUR => {
            let c = e.colour();
            e.edit_picked_lines(|l| l.colour = c)
        }
        operation_item::SIZE => e.edit_picked_lines(|l| {
            let mut s = (*l.settings).clone();
            s.set_size_px(value);
            l.settings = std::sync::Arc::new(s);
        }),
        operation_item::THICKNESS => {
            e.set_object_thickness(value >= 0.5);
            true
        }
        _ => false,
    }
}

fn set_ruler(e: &mut Editor, id: u32, value: f32) -> bool {
    let (lines, mirror) = e.symmetry_settings();
    let mut s = e.ruler_shapes();
    let index = value.round().clamp(0.0, 255.0) as u8;
    match id {
        ruler_item::LINES => e.set_symmetry_settings(value.round().clamp(2.0, 20.0) as u8, mirror),
        ruler_item::MIRROR => e.set_symmetry_settings(lines, value >= 0.5),
        ruler_item::CURVE_KIND => {
            s.curve = index;
            e.set_ruler_shapes(s);
        }
        ruler_item::FIGURE => {
            s.figure = index;
            e.set_ruler_shapes(s);
        }
        ruler_item::CORNERS => {
            s.corners = index;
            e.set_ruler_shapes(s);
        }
        ruler_item::PERSPECTIVE_LAYER => {
            s.perspective_on_layer = value >= 0.5;
            e.set_ruler_shapes(s);
        }
        ruler_item::PROCESS => {
            s.process = index;
            e.set_ruler_shapes(s);
        }
        ruler_item::SPECIAL => {
            s.special = index;
            e.set_ruler_shapes(s);
        }
        ruler_item::SPECIAL_CURVE => {
            s.special_curve = index;
            e.set_ruler_shapes(s);
        }
        ruler_item::KEEP_ASPECT => {
            s.keep_aspect = value >= 0.5;
            e.set_ruler_shapes(s);
        }
        ruler_item::ASPECT_W => {
            s.aspect.0 = value;
            e.set_ruler_shapes(s);
        }
        ruler_item::ASPECT_H => {
            s.aspect.1 = value;
            e.set_ruler_shapes(s);
        }
        ruler_item::SPECIAL_ADJUST => {
            s.adjust_angle = value >= 0.5;
            e.set_ruler_shapes(s);
        }
        _ => return false,
    }
    true
}

/// Sets item `id` as a kept setting comes back: the advanced settings' own rows whether or not
/// they are enabled now (their switch may come later in the list), the rest as a press would.
pub fn set_kept(e: &mut Editor, id: u32, value: f32) -> bool {
    let advanced = (8000..8200).contains(&id) || matches!(id, item::TEXTURE_SCALE | item::DUAL_TEXTURE_SCALE);
    if advanced { crate::detail::set(e, id, value) } else { set_property(e, id, value) }
}

/// Sets item `id` of the sub tool in hand to `value` (a slider's number, a toggle's 0 or 1, a
/// choice's index). False when the item isn't one this panel knows.
pub fn set_property(e: &mut Editor, id: u32, value: f32) -> bool {
    // only the rows the sub tool shows (or the advanced settings do), when they can be changed
    if !value.is_finite() || !find_row(e, id).is_some_and(|r| r.enabled) {
        return false;
    }
    if (8000..8200).contains(&id) {
        return crate::detail::set(e, id, value);
    }
    if is_scene_row(id) {
        return set_scene_row(e, id, value);
    }
    if (ruler_item::LINES..=ruler_item::LAST).contains(&id) {
        return set_ruler(e, id, value);
    }
    if (figure_item::BASE..figure_item::END).contains(&id) {
        return set_figure(e, id, value);
    }
    if (operation_item::TRANSPARENT..=operation_item::LAST).contains(&id) {
        return set_operation(e, id, value);
    }
    if (correct_item::SIMPLIFY..=correct_item::LAST).contains(&id) {
        return set_correct(e, id, value);
    }
    if (frame_item::DRAW..=frame_item::LAST).contains(&id) {
        return set_frame(e, id, value);
    }
    if (comic_item::BALLOON..comic_item::STREAM_END).contains(&id) {
        return set_comic(e, id, value);
    }
    if (liquify_item::SIZE..=liquify_item::LAST).contains(&id) {
        return set_liquify_row(e, id, value);
    }
    if e.transforming() {
        return set_transform(e, id, value);
    }
    // the text tool's sizes and reading lengths come in the preferences' text unit (read)
    let text_unit = e.prefs().text_unit;
    // while a text is typed, wrapping at its frame is its own (measured)
    // a justify button pressed again lets it go (the lines as aligned)
    if e.editing_text_box().is_some() && id == op::JUSTIFY {
        let k = value.round().clamp(0.0, 3.0) as u8;
        return e.style_editing_text(|t| t.justify = if t.justify == Some(k) { None } else { Some(k) });
    }
    if e.editing_text_box().is_some() && id == op::WRAP {
        return e.set_editing_text_wrap(value >= 0.5);
    }
    // while a text is typed, its circle is its own (as its direction is)
    if e.editing_text_box().is_some() && id == op::CIRCULAR {
        return e.set_editing_text_circular(value >= 0.5);
    }
    // while a text is typed, the Reading rows change the readings over the selected characters
    // (nothing selected: the one at the caret); with none there, the look new readings take
    if (op::READING_SIZE..=op::READING_SPACE_VALUE).contains(&id) {
        let (from, to) = e.text_selection().unwrap_or((0, 0));
        let run = e.editing_text_box().and_then(|t| t.reading_at(from, to)).map(|r| (r.start, r.end()));
        if let Some((a, b)) = run {
            let (a, b) = if from == to { (a, b) } else { (from, to) };
            return e.style_editing_text(|t| {
                t.change_readings(a, b, |r| set_reading_row(r, id, value, text_unit));
            });
        }
    }
    if e.editing_text_box().is_some() && matches!(id, op::CIRCLE_RADIUS | op::CIRCLE_DIRECTION | op::CIRCLE_EVEN) {
        let (min, max) = (craftstudiopaint_engine::text::CIRCLE_MIN, craftstudiopaint_engine::text::CIRCLE_MAX);
        return e.edit_editing_text_circle(|c| match id {
            op::CIRCLE_RADIUS => c.radius = value.clamp(min, max),
            // the start and the end change places (the text keeps to its stretch)
            op::CIRCLE_DIRECTION => c.set_clockwise(value.round() == 0.0),
            _ => c.even = value >= 0.5,
        });
    }
    // while a text is typed, its size, alignment and direction change on it alone (measured)
    if e.editing_text_box().is_some() && matches!(id, op::FONT_SIZE | op::ALIGNMENT | op::DIRECTION) {
        let index = value.round().max(0.0) as usize;
        let (from, to) = e.text_selection().unwrap_or((0, 0));
        return e.style_editing_text(|b| match id {
            // the selected characters alone (measured), or the whole text
            op::FONT_SIZE => b.set_size(from, to, text_size(value, text_unit)),
            op::ALIGNMENT => b.align = TextAlign::from_code(index.min(2) as u8),
            _ => b.vertical = index == 1,
        });
    }
    if let Some(op) = e.tools_mut().op_mut() {
        // the selection pens' brush rows are set as a brush's
        let pen = matches!(op, OpSettings::Select(s) if s.shape == craftstudiopaint_engine::optools::SelectShape::Pen);
        if !(pen && matches!(id, item::SIZE | item::HARDNESS | item::FLOW | item::STABILIZATION)) {
            return set_op(op, id, value, text_unit);
        }
    }
    let on = value >= 0.5;
    let index = value.round().max(0.0) as usize;
    let pick = |all: &[_]| all.get(index).copied();
    let s = e.tools_mut().settings_mut();
    let unit = |v: f32, lo: f32, hi: f32| v.clamp(lo, hi);
    match id {
        item::SIZE => s.set_size_px(value),
        item::OPACITY => s.ink.opacity = unit(value, 0.0, 100.0),
        item::ANTI_ALIASING => s.anti_aliasing = AntiAliasing::from_code(index as i32),
        item::BLEND_MODE => s.ink.blend = BlendMode::ALL.get(index).copied().unwrap_or(BlendMode::Normal),
        item::STABILIZATION => s.correction.stabilization = unit(value, 0.0, 100.0).round() as u8,
        item::STABILIZATION_BY_SPEED => s.correction.by_speed = on,
        item::STABILIZATION_MODE => {
            s.correction.mode =
                if index == 0 { StabilizationMode::MoreWhenSlow } else { StabilizationMode::LessWhenFast }
        }
        item::TAPER => s.correction.taper = unit(value, 0.0, 10.0),
        item::TEXTURE => s.texture.paper = paper_pick(index),
        item::TEXTURE_DENSITY => s.texture.density = unit(value, 1.0, 100.0),
        item::TEXTURE_SCALE => s.texture.scale = unit(value, 1.0, 1000.0),
        item::SIZE_ON_SCREEN => s.size_on_screen = on,
        item::FLOW => s.tip.flow = unit(value, 1.0, 100.0),
        item::HARDNESS => {
            s.tip.hardness = HARDNESS_STEPS.get(index.min(4) as usize).copied().unwrap_or(100.0);
        }
        item::GAP => s.stroke.gap = Gap::from_code(index as i32),
        item::INTERVAL => s.stroke.interval = unit(value, 0.1, 2000.0),
        item::CONTINUOUS => s.stroke.continuous = on,
        item::THICKNESS => s.tip.thickness = unit(value, 1.0, 1000.0).round(),
        item::THICKNESS_DIRECTION => s.tip.vertical = on,
        item::ANGLE => s.tip.direction.angle = unit(value, 0.0, 360.0),
        item::PARTICLE_ANGLE | item::PARTICLE_DIRECTION => s.spray.direction.angle = unit(value, 0.0, 360.0),
        item::REPEAT => s.stroke.repeat = Repeat::from_code(index as i32),
        item::MIXING => s.ink.mixing = pick(&ColourMixing::ALL).unwrap_or(ColourMixing::None),
        item::PAINT_AMOUNT => s.ink.paint_amount = unit(value, 0.0, 100.0),
        item::PAINT_DENSITY => s.ink.paint_density = unit(value, 0.0, 100.0),
        item::COLOUR_STRETCH => s.ink.colour_stretch = unit(value, 0.0, 100.0),
        item::BLUR_QUALITY => s.ink.high_quality_blur = on,
        item::BLUR => {
            s.ink.fixed_blur = true;
            s.ink.blur = craftstudiopaint_engine::subtool::Length::px(unit(value, 0.0, 200.0));
        }
        item::JITTER => s.jitter.per_dab = on,
        item::HUE => s.jitter.hue = unit(value, -JITTER_HUE, JITTER_HUE),
        item::SATURATION => s.jitter.saturation = unit(value, -JITTER_SHADE, JITTER_SHADE),
        item::LUMINOSITY => s.jitter.luminosity = unit(value, -JITTER_SHADE, JITTER_SHADE),
        item::SPRAY => s.spray.on = on,
        item::PARTICLE_SIZE => {
            s.spray.size.value = unit(value, 0.1, 2000.0) / if s.spray.size.tens { 10.0 } else { 1.0 }
        }
        item::PARTICLE_DENSITY => s.spray.density = unit(value, 1.0, 16.0).round(),
        item::SPRAY_BIAS => s.spray.bias = unit(value, -100.0, 100.0),
        item::POST_CORRECTION => {
            s.correction.post = value > 0.0;
            if value > 0.0 {
                s.correction.post_strength = unit(value, 1.0, 100.0);
            }
        }
        item::WATER_EDGE => s.water_edge.on = on,
        item::WATER_EDGE_WIDTH => {
            s.water_edge.width = craftstudiopaint_engine::subtool::Length::px(unit(value, 1.0, 20.0))
        }
        item::WATER_EDGE_OPACITY => s.water_edge.opacity = unit(value, 0.0, 100.0),
        item::WATER_EDGE_DARKNESS => s.water_edge.darkness = unit(value, 0.0, 100.0),
        item::WATER_EDGE_BLUR => {
            s.water_edge.blur = craftstudiopaint_engine::subtool::Length::px(unit(value, 0.0, 50.0))
        }
        item::WATER_EDGE_STRENGTH => s.water_edge.strength = unit(value, 0.0, 100.0),
        item::WATER_EDGE_VIVIDNESS => s.water_edge.vividness = unit(value, 0.0, 100.0),
        item::VECTOR_ERASER => {
            s.erase.vector_eraser = index > 0;
            if index > 0 {
                s.erase.vector_kind = (index.min(3) - 1) as i32;
            }
        }
        item::ERASE_ALL_LAYERS => s.erase.all_layers = on,
        item::VECTOR_MAGNET => s.correction.vector_magnet = on,
        item::JITTER_TARGET => s.jitter.target = JitterTarget::from_code(index as i32),
        item::DUAL_TEXTURE => s.dual.texture.paper = paper_pick(index),
        item::DUAL_TEXTURE_DENSITY => s.dual.texture.density = unit(value, 1.0, 100.0),
        item::DUAL_TEXTURE_SCALE => s.dual.texture.scale = unit(value, 1.0, 1000.0),
        item::DUAL_SIZE => s.dual.size.value = unit(value, 0.1, 2000.0) / if s.dual.size.tens { 10.0 } else { 1.0 },
        item::DUAL_FLOW => s.dual.tip.flow = unit(value, 1.0, 100.0),
        item::DUAL_SPRAY => s.dual.spray.on = on,
        item::DUAL_PARTICLE_SIZE => {
            s.dual.spray.size.value = unit(value, 0.1, 2000.0) / if s.dual.spray.size.tens { 10.0 } else { 1.0 }
        }
        item::DUAL_PARTICLE_DENSITY => s.dual.spray.density = unit(value, 1.0, 16.0).round(),
        item::DUAL_SPRAY_BIAS => s.dual.spray.bias = unit(value, -100.0, 100.0),
        item::DUAL_PARTICLE_DIRECTION => s.dual.spray.direction.angle = unit(value, 0.0, 360.0),
        _ => return false,
    }
    true
}

fn paper_pick(index: usize) -> Option<u16> {
    if index > 0 && index <= paper::COUNT {
        return Some((index - 1) as u16);
    }
    materials::added_papers().get(index.checked_sub(paper::COUNT + 1)?).map(|(i, _)| *i)
}

/// The rows the tool settings show while a transform is under way (measured order).
pub mod transform_item {
    pub const BUTTONS: u32 = 9100;
    pub const MODE: u32 = 9101;
    pub const REFERENCE: u32 = 9102;
    pub const VECTOR_WIDTH: u32 = 9103;
    pub const KEEP_ORIGINAL: u32 = 9104;
    pub const SCALE_W: u32 = 9105;
    pub const SCALE_H: u32 = 9106;
    pub const KEEP_ASPECT: u32 = 9107;
    pub const ANGLE: u32 = 9108;
    pub const ADJUST: u32 = 9109;
    pub const INTERP: u32 = 9110;
    pub const MESH_COLS: u32 = 9111;
    pub const MESH_ROWS: u32 = 9112;
    pub const MESH_TAP: u32 = 9113;
    pub const MESH_DRAG: u32 = 9114;
    pub const DRAG_MODE: u32 = 9115;
    pub const PUPPET_DENSITY: u32 = 9116;
    pub const PUPPET_EXPAND: u32 = 9117;
    pub const PUPPET_SHOW: u32 = 9118;
    pub const PUPPET_CLICK: u32 = 9119;
    pub const PUPPET_TAP: u32 = 9120;
    pub const PUPPET_DRAG: u32 = 9121;
    pub const PIN_AUTO: u32 = 9122;
    pub const PIN_ANGLE: u32 = 9123;
    pub const PIN_ORDER: u32 = 9124;
}

/// The transform's rows: its buttons, mode, reference point, the vector option (not built:
/// greyed), Keep original image, the scale across and down with the aspect kept, the angle, where
/// it may go (greyed) and how it resamples (measured); a mesh's and Puppet warp's own. (The
/// resource also lists Enable snapping after Keep original image; no measured list shows it.)
fn transform_rows(e: &Editor) -> Vec<PropertyRow> {
    use transform_item::*;
    let Some((p, interp, keep)) = e.transform_state() else { return Vec::new() };
    let names = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let keep_original = e.transform_keep_original().unwrap_or(false);
    if let Some((density, expand, show, delete)) = e.transform_puppet() {
        // Puppet warp's rows, in the names' order (their places not measured: ours); the pin's
        // turn rows only with one pin chosen, Order with any
        use crate::editor::transforming::{PUPPET_CLICKS, PUPPET_EXPAND_MOST};
        let [_, _, _, pin_tap, pin_drag] = e.mesh_modes();
        let turn = e.transform_pin_turn();
        let (angle, auto) = turn.unwrap_or((0.0, true));
        return vec![
            PropertyRow::new(
                BUTTONS,
                "",
                Control::Buttons { icons: vec![Icon::ResetRotation, Icon::Check, Icon::Close], selected: u32::MAX },
            ),
            PropertyRow::new(KEEP_ORIGINAL, "Keep original image", Control::Toggle { on: keep_original }),
            PropertyRow::new(
                PUPPET_DENSITY,
                "Mesh density",
                Control::Choice {
                    options: names(&craftstudiopaint_engine::puppet::DENSITY_NAMES),
                    selected: density as u32,
                },
            ),
            PropertyRow::new(PUPPET_EXPAND, "Expansion", slider(0.0, PUPPET_EXPAND_MOST, 1.0, expand, "px")),
            PropertyRow::new(PUPPET_SHOW, "Show mesh", Control::Toggle { on: show }),
            PropertyRow::new(
                PUPPET_CLICK,
                "Click pin",
                Control::Choice { options: names(&PUPPET_CLICKS), selected: u32::from(delete) },
            ),
            // the four selection modes each (buttons measured on the mesh's rows: ours a list)
            PropertyRow::new(
                PUPPET_TAP,
                "Select pins (tap)",
                Control::Choice { options: names(&MESH_PICKS), selected: u32::from(pin_tap) },
            ),
            PropertyRow::new(
                PUPPET_DRAG,
                "Select pins (drag)",
                Control::Choice { options: names(&MESH_PICKS), selected: u32::from(pin_drag) },
            ),
            grey_if(PropertyRow::new(PIN_AUTO, "Correct pin rotation", Control::Toggle { on: auto }), turn.is_none()),
            grey_if(
                PropertyRow::new(PIN_ANGLE, "Rotation angle", slider(-180.0, 180.0, 0.1, angle, "")),
                turn.is_none(),
            ),
            grey_if(
                PropertyRow::new(
                    PIN_ORDER,
                    "Order",
                    Control::Buttons {
                        icons: vec![Icon::ChevronsUp, Icon::ChevronUp, Icon::ChevronDown, Icon::ChevronsDown],
                        selected: u32::MAX,
                    },
                ),
                !e.transform_pins_chosen(),
            ),
        ];
    }
    if let Some(m) = e.transform_mesh() {
        let [tap, drag, drag_mode, _, _] = e.mesh_modes();
        // Mesh Transformation's rows (measured)
        let smooth = interp != Interp::Nearest;
        return vec![
            PropertyRow::new(
                BUTTONS,
                "",
                Control::Buttons {
                    icons: vec![
                        Icon::ResetRotation,
                        Icon::FlipHorizontal,
                        Icon::FlipVertical,
                        Icon::Check,
                        Icon::Close,
                    ],
                    selected: u32::MAX,
                },
            ),
            // measured live: what the mesh turns and flips about (on the box round its points: ours)
            PropertyRow::new(
                REFERENCE,
                "Reference point",
                Control::Choice {
                    options: names(&REFERENCE_NAMES),
                    selected: e.transform_reference().unwrap_or(0) as u32,
                },
            ),
            PropertyRow::new(VECTOR_WIDTH, "Change vector width", Control::Toggle { on: true }).greyed(),
            PropertyRow::new(KEEP_ORIGINAL, "Keep original image", Control::Toggle { on: keep_original }),
            PropertyRow::new(MESH_COLS, "Horizontal grid points", slider(2.0, 30.0, 1.0, m.cols as f32, "")),
            PropertyRow::new(MESH_ROWS, "Vertical grid points", slider(2.0, 30.0, 1.0, m.rows as f32, "")),
            // the tap's and the drag's selection modes, the drag mode (four buttons each measured:
            // ours a list)
            PropertyRow::new(
                MESH_TAP,
                "Select grid points (tap)",
                Control::Choice { options: names(&MESH_PICKS), selected: u32::from(tap) },
            ),
            PropertyRow::new(
                MESH_DRAG,
                "Select grid points (drag)",
                Control::Choice { options: names(&MESH_PICKS), selected: u32::from(drag) },
            ),
            PropertyRow::new(
                DRAG_MODE,
                "Drag mode",
                Control::Choice { options: names(&MESH_DRAGS), selected: u32::from(drag_mode) },
            ),
            PropertyRow::new(
                INTERP,
                "Interpolation method",
                Control::Choice {
                    options: names(&["Smooth (oversampling)", "Hard edges (nearest neighbor)"]),
                    selected: u32::from(!smooth),
                },
            ),
        ];
    }
    // the corners placed one by one: the scale, the aspect and the angle no longer apply
    let free = p.quad.is_some();
    vec![
        PropertyRow::new(
            BUTTONS,
            "",
            Control::Buttons {
                icons: vec![Icon::ResetRotation, Icon::FlipHorizontal, Icon::FlipVertical, Icon::Check, Icon::Close],
                selected: u32::MAX,
            },
        ),
        PropertyRow::new(
            MODE,
            "Mode",
            Control::Choice {
                options: names(&[
                    "Scale/Rotate",
                    "Scale",
                    "Rotate",
                    "Free Transform",
                    "Distort",
                    "Skew",
                    "Perspective",
                ]),
                selected: TransformMode::ALL.iter().position(|m| Some(*m) == e.transform_mode()).unwrap_or(0) as u32,
            },
        ),
        // measured: the ten points in this order (ours: a "+" dragged off them shows Free position)
        PropertyRow::new(
            REFERENCE,
            "Reference point",
            Control::Choice { options: names(&REFERENCE_NAMES), selected: e.transform_reference().unwrap_or(0) as u32 },
        ),
        PropertyRow::new(VECTOR_WIDTH, "Change vector width", Control::Toggle { on: true }).greyed(),
        PropertyRow::new(KEEP_ORIGINAL, "Keep original image", Control::Toggle { on: keep_original }),
        grey_if(
            PropertyRow::new(SCALE_W, "Scale ratio W", slider(-1000.0, 1000.0, 1.0, (p.scale.0 * 100.0).round(), "")),
            free,
        ),
        grey_if(PropertyRow::new(SCALE_H, "H", slider(-1000.0, 1000.0, 1.0, (p.scale.1 * 100.0).round(), "")), free),
        grey_if(PropertyRow::new(KEEP_ASPECT, "Keep aspect ratio", Control::Toggle { on: keep }), free),
        grey_if(PropertyRow::new(ANGLE, "Rotation angle", slider(-360.0, 360.0, 0.1, p.angle, "")), free),
        PropertyRow::new(
            ADJUST,
            "Adjust position",
            Control::Choice { options: names(&["Canvas", "Free position"]), selected: 1 },
        )
        .greyed(),
        PropertyRow::new(
            INTERP,
            "Interpolation method",
            Control::Choice {
                options: names(&["Smooth edges", "Hard edges", "Clear edges", "High accuracy"]),
                selected: Interp::ALL.iter().position(|i| *i == interp).unwrap_or(2) as u32,
            },
        ),
    ]
}

fn grey_if(r: PropertyRow, off: bool) -> PropertyRow {
    if off { r.greyed() } else { r }
}

/// A transform row set: the scale across or down (percent; the other follows with the aspect
/// kept), the angle, the aspect kept, the resampling.
fn set_transform(e: &mut Editor, id: u32, value: f32) -> bool {
    use transform_item::*;
    match id {
        // typed: about the reference point (the centre for rotating and resizing)
        SCALE_W | SCALE_H => {
            let Some((p, _, keep)) = e.transform_state() else { return false };
            let v = (value / 100.0).clamp(-10.0, 10.0);
            let (now, other) = if id == SCALE_W { (p.scale.0, p.scale.1) } else { (p.scale.1, p.scale.0) };
            let follow = if keep && now.abs() > 1e-6 { other * v / now } else { other };
            e.transform_scale_to(if id == SCALE_W { (v, follow) } else { (follow, v) });
        }
        ANGLE => e.transform_angle_to(value.clamp(-360.0, 360.0)),
        MODE => {
            let m = TransformMode::ALL.get(value.round().max(0.0) as usize).copied().unwrap_or_default();
            e.set_transform_mode(m);
        }
        KEEP_ASPECT => e.transform_set(|_, _, keep| *keep = value >= 0.5),
        REFERENCE => e.set_transform_reference(value.round().max(0.0) as usize),
        INTERP if e.transform_mesh().is_some() => {
            e.transform_set(|_, i, _| *i = if value >= 0.5 { Interp::Nearest } else { Interp::Bilinear })
        }
        PUPPET_DENSITY => e.set_transform_puppet(Some(value.round().max(0.0) as usize), None, None, None),
        PUPPET_EXPAND => e.set_transform_puppet(None, Some(value), None, None),
        PUPPET_SHOW => e.set_transform_puppet(None, None, Some(value >= 0.5), None),
        PUPPET_CLICK => e.set_transform_puppet(None, None, None, Some(value >= 0.5)),
        KEEP_ORIGINAL => e.set_transform_keep_original(value >= 0.5),
        PIN_AUTO => e.set_transform_pin_turn(None, Some(value >= 0.5)),
        PIN_ANGLE => e.set_transform_pin_turn(Some(value), None),
        PIN_ORDER => e.transform_pin_order(value.round().max(0.0) as usize),
        MESH_TAP | MESH_DRAG | DRAG_MODE | PUPPET_TAP | PUPPET_DRAG => {
            let k = match id {
                MESH_TAP => 0,
                MESH_DRAG => 1,
                DRAG_MODE => 2,
                PUPPET_TAP => 3,
                _ => 4,
            };
            e.set_mesh_mode(k, value.round().clamp(0.0, 3.0) as u8);
        }
        MESH_COLS | MESH_ROWS => {
            let (cols, rows) = e.transform_mesh().map_or((4, 4), |m| (m.cols, m.rows));
            let n = value.round().clamp(2.0, 30.0) as usize;
            if id == MESH_COLS { e.set_mesh_points(n, rows) } else { e.set_mesh_points(cols, n) }
        }
        INTERP => e.transform_set(|_, i, _| {
            *i = Interp::ALL.get(value.round().max(0.0) as usize).copied().unwrap_or_default()
        }),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Viewport;
    use craftstudiopaint_engine::document::Document;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(200, 100, 72));
        e.set_viewport(Viewport { width: 800.0, height: 600.0, density: 1.0, insets: [0.0; 4] });
        e
    }

    #[test]
    fn the_fills_area_scaling_reaches_twenty_pixels_each_way() {
        let mut e = editor();
        e.select_tool_named("Fill");
        let scaling = |e: &Editor| match e.tools().op() {
            Some(OpSettings::Fill(f)) => f.scaling,
            _ => f32::NAN,
        };
        assert!(set_property(&mut e, op::AREA_SCALING, 50.0));
        assert_eq!(scaling(&e), 20.0);
        assert!(set_property(&mut e, op::AREA_SCALING, -30.0));
        assert_eq!(scaling(&e), -20.0);
        assert!(set_property(&mut e, op::AREA_SCALING, 7.0));
        assert_eq!(scaling(&e), 7.0);
    }

    #[test]
    fn the_uneven_reference_shows_its_number_and_height_under_its_plus() {
        use comic_item::*;
        let mut e = editor();
        let sub = crate::editor::comic::STREAM_SUBS.iter().position(|(_, n)| *n == "Dense focus lines").unwrap() as u32;
        let labels = |e: &Editor| stream_rows(e, sub as u8).iter().map(|r| r.label.clone()).collect::<Vec<_>>();
        assert!(
            labels(&e).contains(&"Uneven reference position".to_owned()) && !labels(&e).contains(&"Number".to_owned())
        );
        toggle_plus(&mut e, STREAM + 32 * sub + JAG);
        let l = labels(&e);
        let at = l.iter().position(|x| x == "Uneven reference position").unwrap();
        assert_eq!(&l[at + 1..at + 3], &["Number".to_owned(), "Height".to_owned()]);
        // measured: 2..200 and 1..10000, whole numbers
        assert!(set_property(&mut e, STREAM + 32 * sub + JAG_NUMBER, 999.0));
        assert!(set_property(&mut e, STREAM + 32 * sub + JAG_HEIGHT, 300.4));
        assert_eq!(e.comic_settings().streams[sub as usize].settings.jag, Some((200, 300.0)));
        assert!(set_property(&mut e, STREAM + 32 * sub + JAG_NUMBER, 0.0));
        assert_eq!(e.comic_settings().streams[sub as usize].settings.jag.map(|j| j.0), Some(2));
    }

    #[test]
    fn the_lines_plus_rows_open_together_and_their_cells_set_quarters() {
        use comic_item::*;
        let mut e = editor();
        // scattered speed lines (sub 10): the rows measured, each "+" closed at first
        let labels = |e: &Editor, sub: u8| stream_rows(e, sub).iter().map(|r| r.label.clone()).collect::<Vec<_>>();
        assert!(!labels(&e, 10).contains(&"Disarray".to_owned()));
        let size = STREAM + 32 * 10 + S_SIZE;
        assert_eq!(find_row(&e, size).and_then(|r| r.plus), Some(false));
        // Make curve works now
        let curve = STREAM + 32 * 10 + MAKE_CURVE;
        assert!(find_row(&e, curve).is_some_and(|r| r.enabled));
        assert!(set_property(&mut e, curve, 1.0) && e.comic_settings().streams[10].make_curve);
        // opened in one tool, open in the others (measured: shared)
        for r in [S_SIZE, GAP, GROUP, LENGTH, TAPER] {
            toggle_plus(&mut e, STREAM + 32 * 10 + r);
        }
        assert_eq!(
            labels(&e, 10),
            [
                "Destination layer",
                "Make curve",
                "Angle",
                "Brush Size",
                "Disarray",
                "Gap of line",
                "Disarray",
                "Grouping",
                "Disarray",
                "Gap",
                "Length",
                "Disarray",
                "Extend lines",
                "Reference position",
                "Gap from reference position",
                "Starting and ending",
                "Starting",
                "Ending"
            ]
        );
        assert!(labels(&e, 5).iter().filter(|l| *l == "Disarray").count() == 3);
        // the cells: lit = disarray / 25 % + 1, a cell pressed sets its quarter
        e.comic_settings_mut().streams[10].settings.size_disarray = Some(0.5);
        let cells = STREAM + 32 * 10 + SIZE_DISARRAY;
        let lit = |e: &Editor| match find_row(e, cells).map(|r| r.control) {
            Some(Control::Levels { lit, .. }) => lit,
            _ => 0,
        };
        assert_eq!(lit(&e), 3);
        assert!(press_button(&mut e, cells, 1));
        assert_eq!((e.comic_settings().streams[10].settings.size_disarray, lit(&e)), (Some(0.25), 2));
        // ticked off, the share goes; the group's gap and the ends set their own numbers
        assert!(set_check(&mut e, cells, false) && e.comic_settings().streams[10].settings.size_disarray.is_none());
        e.comic_settings_mut().streams[10].settings.group = Some((3.0, Some(0.25), 4.0));
        assert!(set_property(&mut e, STREAM + 32 * 10 + GROUP_GAP, 6.0));
        // a row ticked off can't be set until it is ticked
        e.comic_settings_mut().streams[10].settings.taper_out = None;
        assert!(!set_property(&mut e, STREAM + 32 * 10 + TAPER_END, 35.0));
        assert!(set_check(&mut e, STREAM + 32 * 10 + TAPER_END, true));
        assert!(set_property(&mut e, STREAM + 32 * 10 + TAPER_END, 35.0));
        let s = &e.comic_settings().streams[10].settings;
        assert_eq!(s.group.map(|g| g.2), Some(6.0));
        assert!((s.taper_out.unwrap_or(0.0) - 0.35).abs() < 1e-6);
        // the last row under a "+" ends its tree line
        let rows = stream_rows(&e, 10);
        assert_eq!(rows.iter().filter(|r| r.under == Some(true)).count(), 5);
        toggle_plus(&mut e, size);
        assert_eq!(find_row(&e, size).and_then(|r| r.plus), Some(false));
    }

    #[test]
    fn the_lists_show_the_tools_groups_and_sub_tools_with_the_choice() {
        let mut e = editor();
        let p = tool_panel(&e);
        assert_eq!(p.tools.len(), 12);
        assert!(p.tools[1].selected && p.tools[1].name == "Sketch");
        assert_eq!(p.groups.len(), 1);
        assert_eq!(p.sub_tools.iter().filter(|s| s.selected).count(), 1);
        e.tools_mut().select_tool(2);
        let p = tool_panel(&e);
        assert_eq!(p.groups.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Watercolor", "Thick paint"]);
        assert!(p.sub_tools[0].selected && p.sub_tools.len() == 11);
    }

    #[test]
    fn the_rows_follow_the_sub_tools_shown_items() {
        let mut e = editor();
        e.select_tool_named("Pen");
        let rows = property_rows(&e);
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        // the pen's own list: size, opacity, anti-aliasing, stabilization and its two options, and the
        // vector magnet
        assert_eq!(
            labels,
            [
                "Brush size",
                "Opacity",
                "Anti-aliasing",
                "Stabilization",
                "Adjust by speed",
                "Stabilization mode",
                "Vector magnet"
            ]
        );
        // the G-pen's size: 10 px moved within 3 % (our defaults)
        let size = e.settings().size_px();
        assert!((size / 10.0 - 1.0).abs() <= 0.03, "{size}");
        assert_eq!(
            rows[0].control,
            Control::Slider { min: MIN_SIZE, max: MAX_SIZE, step: 0.1, value: size, unit: "px".into(), log: true }
        );
        assert_eq!(
            rows[2].control,
            Control::Choice { options: AA_NAMES.iter().map(|s| s.to_string()).collect(), selected: 2 }
        );
        // every default sub tool has rows, each with a label
        let tools = e.tools().clone();
        for (t, tool) in tools.tools.iter().enumerate() {
            for (g, group) in tool.groups.iter().enumerate() {
                for s in 0..group.sub_tools.len() {
                    let set = e.tools_mut();
                    set.select_tool(t);
                    set.select_group(g);
                    set.select_sub_tool(s);
                    let rows = property_rows(&e);
                    // a brush can be sized; a gradient's bar alone has no label
                    assert!(e.tools().op().is_some() || rows.iter().any(|r| r.item == item::SIZE));
                    assert!(
                        rows.iter().all(|r| !r.label.is_empty() || matches!(r.item, op::GRADIENT | op::MAGNET_LEVEL))
                    );
                    assert!(!rows.is_empty());
                }
            }
        }
    }

    #[test]
    fn stabilization_runs_by_its_logarithm_from_zero_as_measured() {
        // measured on the desktop and the tablet: 2, 5 and 10 fill 40, 61 and 76 px of the desktop's
        // 128 px track, 5 fills 99 px of the tablet's 208 (a slider's rim floor(cells t) px after its
        // left one); 0 at the far left, 100 at the far right
        let e = editor();
        let row = property_rows(&e).into_iter().find(|r| r.item == item::STABILIZATION).expect("stabilization");
        let &Control::Slider { min, max, step, log, .. } = &row.control else { panic!("{:?}", row.control) };
        assert!((min, max, step, log) == (0.0, 100.0, 1.0, true), "{:?}", row.control);
        let t = |v: f32| slider_position(min, max, log, v);
        for (v, desktop, tablet) in [(2.0, 40.0, None), (5.0, 61.0, Some(99.0)), (10.0, 76.0, None)] {
            assert_eq!((t(v) * 128.0).floor(), desktop, "{v}: {}", t(v));
            if let Some(n) = tablet {
                assert_eq!((t(v) * 208.0).floor(), n, "{v}: {}", t(v));
            }
        }
        assert_eq!((t(0.0), t(100.0)), (0.0, 1.0));
        // dragged: the left end is 0, the right 100, every value back where it fills
        assert_eq!(slider_value(min, max, step, log, 0.0), 0.0);
        assert_eq!(slider_value(min, max, step, log, 1.0), 100.0);
        for v in [1.0, 2.0, 5.0, 10.0, 18.0, 50.0] {
            assert_eq!(slider_value(min, max, step, log, t(v)), v);
        }
        // a log slider from a value of its own keeps its logarithm from there
        assert!((slider_position(1.0, 1000.0, true, 30.0) - 30f32.ln() / 1000f32.ln()).abs() < 1e-6);
        assert_eq!(slider_value(1.0, 1000.0, 1.0, true, 0.0), 1.0);
    }

    #[test]
    fn the_pencils_texture_density_folds_its_scale_ratio_under_its_plus() {
        // measured (the tablet's and the desktop's default pencil): Brush Size, Opacity, 2-Texture,
        // 2-Texture density with a shut "+", Stabilization; no texture mode row. The "+" shows
        // "2-Scale ratio" (30) under the density; pressed again it folds away
        let mut e = editor();
        assert_eq!(e.settings().shown, [1000, 10, 50100, 50110, 50120, 40], "the start's pencil");
        let items = |e: &Editor| property_rows(e).iter().map(|r| (r.item, r.plus, r.under)).collect::<Vec<_>>();
        let (density, scale) = (item::DUAL_TEXTURE_DENSITY, item::DUAL_TEXTURE_SCALE);
        assert_eq!(
            items(&e),
            [
                (item::SIZE, None, None),
                (item::OPACITY, None, None),
                (item::DUAL_TEXTURE, None, None),
                (density, Some(false), None),
                (item::STABILIZATION, None, None)
            ]
        );
        assert!(!property_rows(&e).iter().any(|r| r.label.contains("Texture mode")));
        toggle_plus(&mut e, density);
        assert_eq!(
            items(&e)[3..],
            [(density, Some(true), None), (scale, None, Some(true)), (item::STABILIZATION, None, None)]
        );
        let row = property_rows(&e).into_iter().find(|r| r.item == scale).expect("the scale ratio");
        assert_eq!(row.label, "2-Scale ratio");
        match row.control {
            // the reference's 30, ours within 3 % (our defaults); its track by the logarithm
            // (measured on the tablet: 30 fills 194-296 px of the 194-402 px track)
            Control::Slider { min, max, value, log, .. } => {
                assert!((min, max) == (1.0, 1000.0) && (value / 30.0 - 1.0).abs() <= 0.03, "{value}");
                assert!(log, "a log slider");
                let filled = slider_position(min, max, log, 30.0) * 209.0;
                assert!((filled - 103.0).abs() < 1.0, "30 fills {filled} px of 209");
            }
            c => panic!("{c:?}"),
        }
        assert!(set_property(&mut e, scale, 45.0));
        assert_eq!(e.settings().dual.texture.scale, 45.0);
        assert!(set_property(&mut e, scale, 5000.0) && e.settings().dual.texture.scale == 1000.0);
        // kept by the editor for every sub tool (ours), the main texture's "+" apart
        assert!(!e.texture_plus_open(false) && e.texture_plus_open(true));
        toggle_plus(&mut e, density);
        assert_eq!(items(&e).len(), 5);
        assert!(find_row(&e, scale).is_some_and(|r| r.enabled), "still set from the advanced settings");
        // a scale ratio shown without its density stays a row of its own
        e.tools_mut().settings_mut().shown = vec![1000, 50120];
        assert_eq!(items(&e), [(item::SIZE, None, None), (scale, None, None)]);
        // the texture mode is still the advanced settings' row, shown when its eye is lit
        let mode = crate::detail::item::DUAL_TEXTURE_MODE;
        assert!(crate::detail::toggle_shown(&mut e, mode));
        let row = property_rows(&e).into_iter().find(|r| r.item == mode).expect("the texture mode");
        assert_eq!(row.label, "2-Texture mode");
        assert!(set_property(&mut e, mode, 1.0));
        assert_eq!(e.settings().dual.texture.mode.code(), 1);
    }

    #[test]
    fn slider_tracks_map_both_ways() {
        assert_eq!(slider_position(0.0, 100.0, false, 25.0), 0.25);
        assert_eq!(slider_value(0.0, 100.0, 1.0, false, 0.256), 26.0);
        // a log track: each tenfold the same way along
        let p = slider_position(0.1, 1000.0, true, 10.0);
        assert!((p - 0.5).abs() < 1e-5, "{p}");
        assert!((slider_value(0.1, 1000.0, 0.1, true, 0.5) - 10.0).abs() < 1e-3);
        assert_eq!(slider_value(1.0, 16.0, 1.0, false, 2.0), 16.0);
        assert_eq!(slider_position(5.0, 5.0, false, 5.0), 0.0);
        assert_eq!(slider_value(0.0, 10.0, 1.0, false, f32::NAN), 0.0);
    }

    #[test]
    fn colour_jitter_amounts_reach_below_zero() {
        let mut e = editor();
        e.select_tool_named("Pen");
        let range = |e: &Editor, id: u32| match palette_row(id, e.settings()).map(|r| r.control) {
            Some(Control::Slider { min, max, value, .. }) => (min, max, value),
            other => panic!("{other:?}"),
        };
        assert!(set_property(&mut e, item::JITTER, 1.0));
        assert!(set_property(&mut e, item::HUE, -5.0));
        assert!(set_property(&mut e, item::SATURATION, -100.0));
        assert!(set_property(&mut e, item::LUMINOSITY, -250.0));
        let j = &e.settings().jitter;
        assert_eq!((j.hue, j.saturation, j.luminosity), (-5.0, -100.0, -100.0));
        assert_eq!(range(&e, item::HUE), (-360.0, 360.0, -5.0));
        assert_eq!(range(&e, item::SATURATION), (-100.0, 100.0, -100.0));
        assert_eq!(range(&e, item::LUMINOSITY), (-100.0, 100.0, -100.0));
        assert!(set_property(&mut e, item::HUE, 400.0) && e.settings().jitter.hue == 360.0);
    }

    #[test]
    fn setting_a_row_changes_the_sub_tool() {
        let mut e = editor();
        e.select_tool_named("Pen");
        assert!(set_property(&mut e, item::SIZE, 25.0));
        assert!(set_property(&mut e, item::OPACITY, 40.0));
        assert!(set_property(&mut e, item::ANTI_ALIASING, 0.0));
        assert!(set_property(&mut e, item::STABILIZATION, 250.0));
        assert!(set_property(&mut e, item::STABILIZATION_BY_SPEED, 0.0));
        let s = e.settings();
        assert_eq!((s.size_px(), s.ink.opacity, s.anti_aliasing), (25.0, 40.0, AntiAliasing::None));
        assert_eq!((s.correction.stabilization, s.correction.by_speed), (100, false));
        // items it doesn't show are set through the advanced settings (enabled there: the pen's
        // hardness, its tip being a circle); not numbers and unknown items are refused
        assert!(set_property(&mut e, item::HARDNESS, 1.0));
        assert_eq!(e.settings().tip.hardness, 30.0);
        // a tip that is a picture has no hardness: its row is greyed
        e.tools_mut().settings_mut().tip.pictures = vec![craftstudiopaint_engine::materials::tip::PENCIL_SIDE];
        let row = palette_row(item::HARDNESS, e.settings()).expect("a row");
        assert!(!row.enabled && !set_property(&mut e, item::HARDNESS, 2.0));
        e.tools_mut().settings_mut().tip.pictures.clear();
        assert!(palette_row(item::HARDNESS, e.settings()).is_some_and(|r| r.enabled));
        assert!(!set_property(&mut e, item::SIZE, f32::NAN));
        assert!(!set_property(&mut e, 99_999, 1.0));
        // the blender's own rows
        e.select_tool_named("Blend");
        assert!(set_property(&mut e, item::COLOUR_STRETCH, 55.0));
        assert_eq!(e.settings().ink.colour_stretch, 55.0);
        // the round watercolour's paper
        e.select_tool_named("Brush");
        assert!(set_property(&mut e, item::TEXTURE, 0.0));
        assert_eq!(e.settings().texture.paper, None);
        assert!(set_property(&mut e, item::TEXTURE, 3.0));
        assert_eq!(e.settings().texture.paper, Some(2));
    }
}
