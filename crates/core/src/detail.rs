//! The advanced tool settings: every setting of the sub tool in hand, category by category, each
//! row with whether the tool settings palette shows it (its eye).
//!
//! The rows the tool settings palette already knew keep their item numbers (the ones the sub
//! tools' shown lists hold); the rest have numbers of our own from 8000 up.

use craftstudiopaint_engine::curve::Curve;
use craftstudiopaint_engine::dynamics::{self, Effector};
use craftstudiopaint_engine::optools::{OpSettings, SelectShape, item as op};
use craftstudiopaint_engine::subtool::{
    BrushSettings, ColourMixing, DualMode, Flip, InOutKind, Length, Quality, Spray, StrokeSettings, Texture,
    TextureMode, ToolKind, item as shown, target,
};

use serde_json::{Value, json};

use crate::editor::Editor;
use crate::panels::{self, Control, PropertyRow};

/// The categories in the measured order, and whether each is indented under the one before.
pub const CATEGORIES: [(&str, bool); 19] = [
    ("Brush Size", false),
    ("Ink", false),
    ("Color Jitter", false),
    ("Anti-aliasing", false),
    ("Brush shape", false),
    ("Brush tip", true),
    ("Spraying effect", true),
    ("Stroke", true),
    ("Texture", true),
    ("2 - Brush shape", false),
    ("2 - Brush tip", true),
    ("2 - Spraying effect", true),
    ("2 - Stroke", true),
    ("2 - Texture", true),
    ("Watercolor edge", false),
    ("Erase", false),
    ("Correction", false),
    ("Starting and ending", false),
    ("Anti-overflow", false),
];

/// Our own numbers for the rows no shown list names.
pub mod item {
    pub const AT_LEAST_ONE_PIXEL: u32 = 8000;
    pub const MIXING: u32 = 8010;
    pub const MIXING_MODE: u32 = 8011;
    pub const BRIGHTNESS_CORRECTION: u32 = 8012;
    pub const SUB_COLOUR: u32 = 8020;
    pub const PER_STROKE: u32 = 8021;
    pub const STROKE_HUE: u32 = 8022;
    pub const STROKE_SATURATION: u32 = 8023;
    pub const STROKE_LUMINOSITY: u32 = 8024;
    pub const STROKE_SUB_COLOUR: u32 = 8025;
    pub const QUALITY: u32 = 8030;
    pub const PRESETS: u32 = 8035;
    pub const TIP_SHAPE: u32 = 8040;
    pub const FLIP_H: u32 = 8041;
    pub const FLIP_V: u32 = 8042;
    pub const ADJUST_FLOW: u32 = 8043;
    pub const SPRAY_LINK: u32 = 8050;
    pub const ADJUST_VELOCITY: u32 = 8060;
    pub const RIBBON: u32 = 8061;
    pub const DARKEN_TIPS: u32 = 8062;
    pub const INVERT: u32 = 8070;
    pub const EMPHASIZE: u32 = 8071;
    /// The scale ratios are the shown lists' own items (under the density's "+").
    pub const SCALE: u32 = craftstudiopaint_engine::subtool::item::TEXTURE_SCALE;
    pub const ROTATION: u32 = 8073;
    pub const BRIGHTNESS: u32 = 8074;
    pub const CONTRAST: u32 = 8075;
    pub const PER_PLOT: u32 = 8076;
    pub const TEXTURE_MODE: u32 = 8077;
    pub const DUAL: u32 = 8100;
    pub const DUAL_MODE: u32 = 8101;
    pub const DUAL_RGB: u32 = 8102;
    pub const DUAL_LINK: u32 = 8103;
    pub const DUAL_AA: u32 = 8104;
    pub const DUAL_TIP_SHAPE: u32 = 8109;
    pub const DUAL_HARDNESS: u32 = 8110;
    pub const DUAL_THICKNESS: u32 = 8111;
    pub const DUAL_DIRECTION: u32 = 8112;
    pub const DUAL_ANGLE: u32 = 8113;
    pub const DUAL_FLIP_H: u32 = 8114;
    pub const DUAL_FLIP_V: u32 = 8115;
    pub const DUAL_ADJUST_FLOW: u32 = 8116;
    pub const DUAL_SPRAY_LINK: u32 = 8117;
    pub const DUAL_GAP: u32 = 8120;
    pub const DUAL_INTERVAL: u32 = 8121;
    pub const DUAL_CONTINUOUS: u32 = 8122;
    pub const DUAL_RIBBON: u32 = 8123;
    pub const DUAL_REPEAT: u32 = 8124;
    pub const DUAL_DARKEN: u32 = 8125;
    pub const DUAL_INVERT: u32 = 8130;
    pub const DUAL_EMPHASIZE: u32 = 8131;
    pub const DUAL_SCALE: u32 = craftstudiopaint_engine::subtool::item::DUAL_TEXTURE_SCALE;
    pub const DUAL_ROTATION: u32 = 8133;
    pub const DUAL_BRIGHTNESS: u32 = 8134;
    pub const DUAL_CONTRAST: u32 = 8135;
    pub const DUAL_PER_PLOT: u32 = 8136;
    pub const DUAL_TEXTURE_MODE: u32 = 8137;
    pub const WATER_EDGE: u32 = 8140;
    pub const WATER_STYLE: u32 = 8141;
    pub const WATER_AFTER: u32 = 8142;
    pub const REFER_ALL: u32 = 8150;
    pub const SHARP: u32 = 8160;
    pub const POST: u32 = 8161;
    pub const POST_BY_SPEED: u32 = 8162;
    pub const POST_BY_SCALE: u32 = 8163;
    pub const POST_BEZIER: u32 = 8164;
    pub const SNAP: u32 = 8165;
    pub const MAGNET: u32 = 8166;
    pub const TARGETS: u32 = 8170;
    pub const HOW: u32 = 8171;
    pub const START: u32 = 8172;
    pub const END: u32 = 8173;
    pub const BY_SPEED: u32 = 8174;
    pub const REFER_LAYER: u32 = 8180;
    pub const VECTOR_PATH: u32 = 8181;
    pub const TOLERANCE: u32 = 8182;
    pub const AREA_SCALING: u32 = 8183;
    pub const SCALING_MODE: u32 = 8184;
}

use item::*;

/// A row's place: its item, a separator line above it (a new group), joined to the row above by
/// the tree line.
type Place = (u32, bool, bool);

const fn p(id: u32) -> Place {
    (id, false, false)
}
/// Under the row before, joined to it.
const fn b(id: u32) -> Place {
    (id, false, true)
}
/// A new group of rows.
const fn s(id: u32) -> Place {
    (id, true, false)
}

/// Each category's rows in the measured order.
const LAYOUT: [&[Place]; 19] = [
    &[p(shown::SIZE), b(shown::SIZE_ON_SCREEN), b(AT_LEAST_ONE_PIXEL)],
    &[
        p(shown::OPACITY),
        p(shown::BLEND_MODE),
        s(MIXING),
        p(shown::PAINT_AMOUNT),
        p(shown::PAINT_DENSITY),
        p(shown::COLOUR_STRETCH),
        p(shown::BLUR_QUALITY),
        p(shown::BLUR),
        s(MIXING_MODE),
        b(BRIGHTNESS_CORRECTION),
    ],
    &[
        p(shown::JITTER),
        b(shown::HUE),
        b(shown::SATURATION),
        b(shown::LUMINOSITY),
        b(SUB_COLOUR),
        s(PER_STROKE),
        b(STROKE_HUE),
        b(STROKE_SATURATION),
        b(STROKE_LUMINOSITY),
        b(STROKE_SUB_COLOUR),
        s(shown::JITTER_TARGET),
    ],
    &[p(shown::ANTI_ALIASING), p(QUALITY)],
    &[p(PRESETS)],
    &[
        p(TIP_SHAPE),
        p(shown::HARDNESS),
        s(shown::THICKNESS),
        b(shown::THICKNESS_DIRECTION),
        s(shown::ANGLE),
        s(FLIP_H),
        p(FLIP_V),
        s(shown::FLOW),
        b(ADJUST_FLOW),
    ],
    &[
        p(shown::SPRAY),
        p(shown::PARTICLE_SIZE),
        b(SPRAY_LINK),
        p(shown::PARTICLE_DENSITY),
        p(shown::SPRAY_BIAS),
        p(shown::PARTICLE_DIRECTION),
    ],
    &[
        p(shown::GAP),
        b(shown::INTERVAL),
        s(shown::CONTINUOUS),
        s(ADJUST_VELOCITY),
        s(RIBBON),
        p(shown::REPEAT),
        s(DARKEN_TIPS),
    ],
    &[
        p(shown::TEXTURE),
        p(shown::TEXTURE_DENSITY),
        b(INVERT),
        b(EMPHASIZE),
        b(SCALE),
        b(ROTATION),
        b(BRIGHTNESS),
        b(CONTRAST),
        p(TEXTURE_MODE),
        b(PER_PLOT),
    ],
    &[p(DUAL), b(DUAL_MODE), b(DUAL_RGB), s(shown::DUAL_SIZE), b(DUAL_LINK), s(DUAL_AA)],
    &[
        p(DUAL_TIP_SHAPE),
        p(DUAL_HARDNESS),
        s(DUAL_THICKNESS),
        b(DUAL_DIRECTION),
        s(DUAL_ANGLE),
        s(DUAL_FLIP_H),
        p(DUAL_FLIP_V),
        s(shown::DUAL_FLOW),
        b(DUAL_ADJUST_FLOW),
    ],
    &[
        p(shown::DUAL_SPRAY),
        p(shown::DUAL_PARTICLE_SIZE),
        b(DUAL_SPRAY_LINK),
        p(shown::DUAL_PARTICLE_DENSITY),
        p(shown::DUAL_SPRAY_BIAS),
        p(shown::DUAL_PARTICLE_DIRECTION),
    ],
    &[p(DUAL_GAP), b(DUAL_INTERVAL), s(DUAL_CONTINUOUS), s(DUAL_RIBBON), p(DUAL_REPEAT), s(DUAL_DARKEN)],
    &[
        p(shown::DUAL_TEXTURE),
        p(shown::DUAL_TEXTURE_DENSITY),
        b(DUAL_INVERT),
        b(DUAL_EMPHASIZE),
        b(DUAL_SCALE),
        b(DUAL_ROTATION),
        b(DUAL_BRIGHTNESS),
        b(DUAL_CONTRAST),
        p(DUAL_TEXTURE_MODE),
        b(DUAL_PER_PLOT),
    ],
    &[
        p(WATER_EDGE),
        p(WATER_STYLE),
        p(shown::WATER_EDGE_OPACITY),
        p(shown::WATER_EDGE_DARKNESS),
        p(shown::WATER_EDGE_STRENGTH),
        p(shown::WATER_EDGE_VIVIDNESS),
        p(WATER_AFTER),
        b(shown::WATER_EDGE_BLUR),
    ],
    &[p(shown::VECTOR_ERASER), b(REFER_ALL), s(shown::ERASE_ALL_LAYERS)],
    &[
        p(SHARP),
        s(shown::STABILIZATION),
        b(shown::STABILIZATION_BY_SPEED),
        b(shown::STABILIZATION_MODE),
        s(POST),
        b(POST_BY_SPEED),
        b(POST_BY_SCALE),
        b(POST_BEZIER),
        s(shown::TAPER),
        s(SNAP),
        s(MAGNET),
    ],
    &[p(TARGETS), b(HOW), b(START), b(END), b(BY_SPEED)],
    &[p(REFER_LAYER), s(VECTOR_PATH), s(TOLERANCE), s(AREA_SCALING), b(SCALING_MODE)],
];

/// A row of the advanced settings.
#[derive(Clone, Debug, PartialEq)]
pub struct DetailRow {
    pub row: PropertyRow,
    /// The tool settings palette shows it (its eye open).
    pub shown: bool,
    /// A separator line above it.
    pub separated: bool,
    /// Joined to the row above by the tree line.
    pub branch: bool,
}

/// Our numbers for rows a sub tool file's shown list names otherwise, and the list's own numbers.
/// (Those numbers run in the order of the files' settings columns, and stand in 25 packs' lists where
/// the advanced settings have the row; the texture mode's and Emphasize density's a little less sure.)
const LISTED: [(u32, u32); 31] = [
    (WATER_EDGE, shown::WATER_EDGE),
    (POST, shown::POST_CORRECTION),
    (MAGNET, shown::VECTOR_MAGNET),
    (MIXING, shown::MIXING),
    (AT_LEAST_ONE_PIXEL, shown::AT_LEAST_ONE_PIXEL),
    (SUB_COLOUR, shown::SUB_COLOUR),
    (PER_STROKE, shown::PER_STROKE),
    (STROKE_HUE, shown::STROKE_HUE),
    (STROKE_SATURATION, shown::STROKE_SATURATION),
    (STROKE_LUMINOSITY, shown::STROKE_LUMINOSITY),
    (STROKE_SUB_COLOUR, shown::STROKE_SUB_COLOUR),
    (PRESETS, shown::BRUSH_SHAPE),
    (EMPHASIZE, shown::TEXTURE_EMPHASIZE),
    (ROTATION, shown::TEXTURE_ROTATION),
    (TEXTURE_MODE, shown::TEXTURE_MODE),
    (DUAL, shown::DUAL),
    (DUAL_MODE, shown::DUAL_MODE),
    (DUAL_EMPHASIZE, shown::DUAL_TEXTURE_EMPHASIZE),
    (DUAL_ROTATION, shown::DUAL_TEXTURE_ROTATION),
    (DUAL_TEXTURE_MODE, shown::DUAL_TEXTURE_MODE),
    (REFER_ALL, shown::REFER_ALL_LAYERS),
    (SHARP, shown::SHARP_ANGLES),
    (SNAP, shown::SNAPPING),
    (TARGETS, shown::TARGETS),
    (START, shown::STARTING),
    (END, shown::ENDING),
    (REFER_LAYER, shown::REFER_LAYER),
    (VECTOR_PATH, shown::OVERFLOW_VECTOR_PATH),
    (TOLERANCE, shown::OVERFLOW_TOLERANCE),
    (AREA_SCALING, shown::OVERFLOW_AREA_SCALING),
    (SCALING_MODE, shown::OVERFLOW_SCALING_MODE),
];

/// The item a row's eye puts in the shown list (the files' own number for the same setting).
pub fn shown_item(id: u32) -> u32 {
    LISTED.iter().find(|(ours, _)| *ours == id).map_or(id, |(_, listed)| *listed)
}

/// The row of the advanced settings a shown list's item `id` names.
pub fn listed_row(e: &Editor, id: u32) -> Option<PropertyRow> {
    find(e, LISTED.iter().find(|(_, listed)| *listed == id).map_or(id, |(ours, _)| *ours))
}

/// Whether the drawing sub tool in hand's settings are being shown (not a tool laying no strokes,
/// not a transform under way).
fn drawing(e: &Editor) -> bool {
    e.tools().op().is_none() && !e.transforming()
}

/// A selection sub tool's category: its name and its rows.
type Section = (&'static str, &'static [Place]);

const SELECTION: Section = ("Selection", &[p(op::SELECT_MODE), p(op::INTERLOCK)]);
const SELECT_AA: Section = ("Anti-aliasing", &[p(shown::ANTI_ALIASING)]);

/// The rectangle's and ellipse's categories (the order the manual lists them in).
const SELECT_SHAPE: [Section; 5] = [
    SELECTION,
    ("Figure", &[p(op::ASPECT)]),
    ("Shape operation", &[p(op::START_CENTRE), p(op::ADJUST_ANGLE), b(op::ROTATE_SNAP)]),
    SELECT_AA,
    ("Correction", &[p(op::ENABLE_SNAP)]),
];

/// The lasso's and magnetic lasso's.
const SELECT_LASSO: [Section; 4] = [
    SELECTION,
    ("Lasso", &[p(op::MAGNETIC), b(op::MAGNET_LEVEL), b(op::MAGNET_VECTOR), s(op::LASSO_MODE)]),
    SELECT_AA,
    ("Correction", &[p(shown::STABILIZATION), b(shown::STABILIZATION_BY_SPEED), s(op::ENABLE_SNAP)]),
];

/// The polyline's.
const SELECT_POLYLINE: [Section; 3] = [SELECTION, SELECT_AA, ("Correction", &[p(op::ENABLE_SNAP)])];

/// The selection sub tool in hand's categories (none for the selection pens, Shrink selection or
/// another tool).
fn select_sections(e: &Editor) -> Option<&'static [Section]> {
    if e.transforming() {
        return None;
    }
    match e.tools().op()? {
        OpSettings::Select(s) => match s.shape {
            SelectShape::Rectangle | SelectShape::Ellipse => Some(&SELECT_SHAPE),
            SelectShape::Lasso => Some(&SELECT_LASSO),
            SelectShape::Polyline => Some(&SELECT_POLYLINE),
            SelectShape::Pen | SelectShape::Shrink => None,
        },
        _ => None,
    }
}

/// The snap angle's steps (degrees) and the one stored (45).
const SNAP_STEPS: [&str; 8] =
    ["1 degree", "5 degree", "10 degree", "15 degree", "30 degree", "45 degree", "60 degree", "90 degree"];

/// Row `id` of the selection sub tool in hand: its own, or as the tool settings show it.
fn select_row(e: &Editor, id: u32) -> Option<PropertyRow> {
    let Some(OpSettings::Select(t)) = e.tools().op() else { return None };
    Some(match id {
        op::INTERLOCK => new_row(id, "Interlock selection and image", toggle(t.interlock)),
        op::START_CENTRE => new_row(id, "Start from center", toggle(t.start_centre)),
        // as stored, greyed as the setting they serve is (not built)
        op::ROTATE_SNAP => grey(new_row(id, "Snap angle", list(&SNAP_STEPS, 5)), false),
        op::ENABLE_SNAP => grey(new_row(id, "Enable snapping", toggle(true)), false),
        shown::STABILIZATION => grey(new_row(id, "Stabilization", log_slider(0.0, 100.0, 1.0, 6.0)), false),
        shown::STABILIZATION_BY_SPEED => grey(new_row(id, "Adjust by speed", toggle(false)), false),
        _ => return crate::panels::op_rows_of(e.tools().op()?, e, vec![id]).pop(),
    })
}

/// The sub tool in hand's categories: each one's name and whether it is indented under the one
/// before.
pub fn categories(e: &Editor) -> Vec<(&'static str, bool)> {
    match select_sections(e) {
        Some(sections) => sections.iter().map(|s| (s.0, false)).collect(),
        None => CATEGORIES.to_vec(),
    }
}

/// The selection tools' rows the tool settings palette doesn't show at first (kept with the
/// rest of a sub tool's settings).
pub fn select_items() -> impl Iterator<Item = u32> {
    [op::INTERLOCK, op::START_CENTRE].into_iter()
}

/// Category `c`'s rows for the sub tool in hand (none for a tool laying no strokes and having no
/// categories of its own).
pub fn rows(e: &Editor, c: usize) -> Vec<DetailRow> {
    if let Some(sections) = select_sections(e) {
        let Some(section) = sections.get(c) else { return Vec::new() };
        // each shape's own list (the stored lists: the magnet's level shown with the magnetic
        // lasso's row even while the palette folds it away)
        let mut shown = e.tools().op().map(OpSettings::shown).unwrap_or_default();
        if shown.contains(&op::MAGNETIC) {
            shown.push(op::MAGNET_LEVEL);
        }
        return section
            .1
            .iter()
            .filter_map(|&(id, separated, branch)| {
                let row = select_row(e, id)?;
                Some(DetailRow { shown: shown.contains(&id), row, separated, branch })
            })
            .collect();
    }
    let Some(layout) = LAYOUT.get(c) else { return Vec::new() };
    if !drawing(e) {
        return Vec::new();
    }
    let s = e.settings();
    let initial = &e.tools().sub_tool().initial;
    layout
        .iter()
        .filter_map(|&(id, separated, branch)| {
            let row = row(id, s, initial)?;
            Some(DetailRow { shown: s.shown.contains(&shown_item(id)), row, separated, branch })
        })
        .collect()
}

/// Every item of every category, in order.
pub fn all_items() -> impl Iterator<Item = u32> {
    LAYOUT.iter().flat_map(|l| l.iter().map(|p| p.0))
}

/// Row `id` of any category, if the sub tool in hand is a drawing one or a selection one with
/// categories.
pub fn find(e: &Editor, id: u32) -> Option<PropertyRow> {
    if let Some(sections) = select_sections(e) {
        return sections.iter().any(|s| s.1.iter().any(|p| p.0 == id)).then(|| select_row(e, id)).flatten();
    }
    if !drawing(e) || !all_items().any(|i| i == id) {
        return None;
    }
    row(id, e.settings(), &e.tools().sub_tool().initial)
}

/// The category holding item `id`.
pub fn category_of(id: u32) -> Option<usize> {
    LAYOUT.iter().position(|l| l.iter().any(|p| p.0 == id))
}

/// The category holding item `id` for the sub tool in hand, and its name ("Show category").
pub fn heading_of(e: &Editor, id: u32) -> Option<(usize, &'static str)> {
    match select_sections(e) {
        Some(sections) => {
            sections.iter().enumerate().find(|(_, s)| s.1.iter().any(|p| p.0 == id)).map(|(c, s)| (c, s.0))
        }
        None => category_of(id).and_then(|c| CATEGORIES.get(c).map(|x| (c, x.0))),
    }
}

fn slider(min: f32, max: f32, step: f32, value: f32) -> Control {
    Control::Slider { min, max, step, value: value.clamp(min, max), unit: String::new(), log: false }
}

/// A slider read by the value's logarithm (measured: thickness, the fixed interval, lengths).
fn log_slider(min: f32, max: f32, step: f32, value: f32) -> Control {
    Control::Slider { min, max, step, value: value.clamp(min, max), unit: String::new(), log: true }
}

fn list(options: &[&str], selected: usize) -> Control {
    Control::Choice { options: options.iter().map(|o| (*o).to_owned()).collect(), selected: selected as u32 }
}

fn toggle(on: bool) -> Control {
    Control::Toggle { on }
}

fn new_row(id: u32, label: &str, control: Control) -> PropertyRow {
    PropertyRow {
        item: id,
        label: label.to_owned(),
        control,
        check: None,
        enabled: true,
        plus: None,
        under: None,
        key: None,
    }
}

const FLIP_NAMES: [&str; 4] = ["None", "Flip", "Random", "Flip on reversed strokes"];
const MIXING_NAMES: [&str; 3] = ["Blend", "Running color", "Smear"];
const MIXING_MODE_NAMES: [&str; 2] = ["Standard", "Perceptual"];
const BRIGHTNESS_NAMES: [&str; 5] = ["None", "Low", "Medium", "High", "Highest"];
const QUALITY_NAMES: [&str; 4] =
    ["Automatic", "High quality (default)", "Medium quality (faster)", "Low quality (fastest)"];
/// The qualities as the row lists them (their stored numbers go from the high one to the automatic).
const QUALITIES: [Quality; 4] = [Quality::Automatic, Quality::High, Quality::Medium, Quality::Low];
const DUAL_MODE_NAMES: [&str; 13] = [
    "Normal",
    "Multiply",
    "Add (Glow)",
    "Subtract",
    "Darken",
    "Lighten",
    "Screen",
    "Overlay",
    "Color dodge",
    "Color burn",
    "Linear burn",
    "Hard mix",
    "Height (Linear)",
];
const AA_NAMES: [&str; 4] = ["None", "Weak", "Middle", "Strong"];
const GAP_NAMES: [&str; 4] = ["Fixed", "Wide", "Normal", "Narrow"];
const REPEAT_NAMES: [&str; 6] = ["Repeat", "Reverse", "No repeat", "Random", "Once", "Random once"];
const HOW_NAMES: [&str; 3] = ["Specify length", "By percentage", "Fade"];
const STYLE_NAMES: [&str; 2] = ["Standard", "Vivid"];
const SCALING_NAMES: [&str; 3] = ["Round", "Rectangle", "To darkest pixel"];
const SCALING_MODES: [craftstudiopaint_engine::flood::ScaleMode; 3] = {
    use craftstudiopaint_engine::flood::ScaleMode;
    [ScaleMode::Round, ScaleMode::Rectangle, ScaleMode::Darkest]
};

/// Where `mode` stands among them (as [`SCALING_MODES`]).
fn scaling_place(mode: craftstudiopaint_engine::flood::ScaleMode) -> usize {
    SCALING_MODES.iter().position(|m| *m == mode).unwrap_or(0)
}

/// The starting and ending targets in the measured order, with their names.
pub const TARGETS_LIST: [(u32, &str); 20] = [
    (target::SIZE, "Brush Size"),
    (target::FLOW, "Brush density"),
    (target::INTERVAL, "Gap"),
    (target::THICKNESS, "Thickness"),
    (target::PARTICLE_SIZE, "Particle size"),
    (target::PARTICLE_DENSITY, "Particle density"),
    (target::TEXTURE_DENSITY, "Texture density"),
    (target::PAINT_AMOUNT, "Amount of paint"),
    (target::PAINT_DENSITY, "Density of paint"),
    (target::HUE, "Hue"),
    (target::SATURATION, "Saturation"),
    (target::LUMINOSITY, "Luminosity"),
    (target::SUB_COLOUR, "Blend with sub color"),
    (target::SIZE + target::DUAL, "2-Brush Size"),
    (target::FLOW + target::DUAL, "2-Brush density"),
    (target::INTERVAL + target::DUAL, "2-Gap"),
    (target::THICKNESS + target::DUAL, "2-Thickness"),
    (target::PARTICLE_SIZE + target::DUAL, "2-Particle size"),
    (target::PARTICLE_DENSITY + target::DUAL, "2-Particle density"),
    (target::TEXTURE_DENSITY + target::DUAL, "2-Texture density"),
];

/// The starting and ending list's look: the targets on, by name ("None" when none).
fn targets_label(s: &BrushSettings) -> String {
    let on: Vec<&str> =
        TARGETS_LIST.iter().filter(|(id, _)| s.start_end.target(*id).is_some()).map(|(_, n)| *n).collect();
    if on.is_empty() { "None".to_owned() } else { on.join(", ") }
}

fn grey(mut r: PropertyRow, on: bool) -> PropertyRow {
    if !on {
        r.enabled = false;
    }
    r
}

fn with_check(mut r: PropertyRow, on: bool) -> PropertyRow {
    r.check = Some(on);
    r.enabled = on;
    r
}

/// The rows a second brush's spray, stroke and texture share with the main one's.
fn spray_rows(id: u32, sp: &Spray, dual: bool) -> Option<PropertyRow> {
    let n = |l: &str| if dual { format!("2-{l}") } else { l.to_owned() };
    let on = sp.on;
    Some(match id {
        SPRAY_LINK | DUAL_SPRAY_LINK => grey(new_row(id, &n("Brush Size"), toggle(sp.size_linked)), on),
        _ => return None,
    })
}

fn stroke_rows(id: u32, st: &StrokeSettings, dual: bool) -> Option<PropertyRow> {
    let n = |l: &str| if dual { format!("2-{l}") } else { l.to_owned() };
    Some(match id {
        DUAL_GAP => new_row(id, &n("Gap"), list(&GAP_NAMES, st.gap.code() as usize)),
        DUAL_INTERVAL => grey(
            new_row(id, &n("Interval"), log_slider(0.1, 2000.0, 0.1, st.interval)),
            st.gap == craftstudiopaint_engine::subtool::Gap::Fixed,
        ),
        DUAL_CONTINUOUS => new_row(id, &n("Continuous spraying"), toggle(st.continuous)),
        ADJUST_VELOCITY => new_row(id, "Correct velocity input", toggle(st.adjust_velocity)),
        RIBBON | DUAL_RIBBON => new_row(id, &n("Ribbon"), toggle(st.ribbon)),
        DUAL_REPEAT => new_row(id, &n("Repeat method"), list(&REPEAT_NAMES, st.repeat.code() as usize)),
        DARKEN_TIPS | DUAL_DARKEN => new_row(id, &n("Blend brush tips with Darken"), toggle(st.darken_tips)),
        _ => return None,
    })
}

fn texture_rows(id: u32, t: &Texture, dual: bool) -> Option<PropertyRow> {
    let n = |l: &str| if dual { format!("2-{l}") } else { l.to_owned() };
    let on = t.paper.is_some();
    let r = match id {
        INVERT | DUAL_INVERT => new_row(id, &n("Invert texture"), toggle(t.invert)),
        EMPHASIZE | DUAL_EMPHASIZE => new_row(id, &n("Emphasize density"), toggle(t.emphasize)),
        // its track by the value's logarithm (measured on the tablet: 30 fills 103 px of the 209 px
        // track, as ln 30 / ln 1000 does)
        SCALE | DUAL_SCALE => new_row(id, &n("Scale ratio"), log_slider(1.0, 1000.0, 1.0, t.scale)),
        ROTATION | DUAL_ROTATION => new_row(id, &n("Rotation angle"), slider(0.0, 360.0, 1.0, t.rotation)),
        BRIGHTNESS | DUAL_BRIGHTNESS => new_row(id, &n("Brightness"), slider(-100.0, 100.0, 1.0, t.brightness)),
        CONTRAST | DUAL_CONTRAST => new_row(id, &n("Contrast"), slider(-100.0, 100.0, 1.0, t.contrast)),
        TEXTURE_MODE | DUAL_TEXTURE_MODE => new_row(id, &n("Texture mode"), panels::texture_mode(t.mode)),
        PER_PLOT | DUAL_PER_PLOT => new_row(id, &n("Apply by each plot"), toggle(t.per_dab)),
        _ => return None,
    };
    Some(grey(r, on))
}

/// Row `id` with the settings `s` (`initial`: the sub tool's defaults, for its tip pictures).
fn row(id: u32, s: &BrushSettings, initial: &BrushSettings) -> Option<PropertyRow> {
    let mixing = s.ink.mixing != ColourMixing::None;
    let running = s.ink.mixing == ColourMixing::RunningColour;
    let dual = s.dual.on;
    let brushy = s.kind == ToolKind::Brush;
    let eraser = s.kind == ToolKind::Eraser || s.erases();
    let edge = s.water_edge.on && brushy;
    let tip_names = |has: bool| {
        if has { vec!["Circle".to_owned(), "Material".to_owned()] } else { vec!["Circle".to_owned()] }
    };
    let r = match id {
        // rows the palette knows, labelled and enabled as the advanced settings show them
        shown::SIZE => panels::palette_row(id, s).map(|r| PropertyRow { label: "Brush Size".into(), ..r })?,
        shown::SIZE_ON_SCREEN => new_row(id, "Specify by size on screen", toggle(s.size_on_screen)),
        AT_LEAST_ONE_PIXEL => new_row(id, "At least 1 pixel", toggle(s.at_least_one_pixel)),
        shown::OPACITY => grey(panels::palette_row(id, s)?, !s.ink.mixing.paints_directly()),
        shown::BLEND_MODE => grey(panels::palette_row(id, s)?, !s.ink.mixing.paints_directly()),
        MIXING => with_check(
            new_row(
                id,
                "Color mixing",
                list(&MIXING_NAMES, ColourMixing::ALL.iter().position(|m| *m == s.ink.mixing).unwrap_or(1).max(1) - 1),
            ),
            mixing,
        ),
        shown::PAINT_AMOUNT | shown::COLOUR_STRETCH => grey(panels::palette_row(id, s)?, mixing),
        shown::PAINT_DENSITY => grey(panels::palette_row(id, s)?, s.ink.mixing.paints_directly()),
        shown::BLUR_QUALITY | shown::BLUR => grey(panels::palette_row(id, s)?, running),
        MIXING_MODE => new_row(id, "Mixing mode", list(&MIXING_MODE_NAMES, usize::from(s.ink.perceptual))),
        BRIGHTNESS_CORRECTION => grey(
            new_row(
                id,
                "Brightness correction",
                list(&BRIGHTNESS_NAMES, usize::from(s.ink.brightness_correction.min(4))),
            ),
            s.ink.perceptual,
        ),
        shown::JITTER => new_row(id, "Change brush tip color", toggle(s.jitter.per_dab)),
        shown::HUE | shown::SATURATION | shown::LUMINOSITY => grey(panels::palette_row(id, s)?, s.jitter.per_dab),
        SUB_COLOUR => {
            grey(new_row(id, "Blend with sub color", slider(0.0, 100.0, 1.0, s.jitter.sub_colour)), s.jitter.per_dab)
        }
        PER_STROKE => new_row(id, "Randomize per stroke", toggle(s.jitter.per_stroke)),
        STROKE_HUE => grey(new_row(id, "Hue", slider(0.0, 360.0, 1.0, s.jitter.stroke_hue)), s.jitter.per_stroke),
        STROKE_SATURATION => {
            grey(new_row(id, "Saturation", slider(0.0, 100.0, 1.0, s.jitter.stroke_saturation)), s.jitter.per_stroke)
        }
        STROKE_LUMINOSITY => {
            grey(new_row(id, "Luminosity", slider(0.0, 100.0, 1.0, s.jitter.stroke_luminosity)), s.jitter.per_stroke)
        }
        STROKE_SUB_COLOUR => grey(
            new_row(id, "Blend with sub color", slider(0.0, 100.0, 1.0, s.jitter.stroke_sub_colour)),
            s.jitter.per_stroke,
        ),
        shown::JITTER_TARGET => panels::palette_row(id, s).map(|r| PropertyRow { label: "Change:".into(), ..r })?,
        shown::ANTI_ALIASING => panels::palette_row(id, s)?,
        // (the brushes that lay their mixed colours straight on the layer are always worked whole)
        QUALITY => grey(
            new_row(
                id,
                "Speed and Quality",
                list(&QUALITY_NAMES, QUALITIES.iter().position(|q| *q == s.quality).unwrap_or(0)),
            ),
            !s.ink.mixing.paints_directly(),
        ),
        PRESETS => grey(new_row(id, "Current brush shape", list(&["(none)"], 0)), false),
        TIP_SHAPE => new_row(
            id,
            "Tip shape",
            Control::Choice {
                options: tip_names(!initial.tip.pictures.is_empty()),
                selected: u32::from(!s.tip.pictures.is_empty()),
            },
        ),
        shown::HARDNESS | shown::THICKNESS | shown::THICKNESS_DIRECTION | shown::ANGLE | shown::FLOW => {
            panels::palette_row(id, s)?
        }
        FLIP_H => grey(
            new_row(id, "Flip horizontal", list(&FLIP_NAMES, s.tip.flip_horizontal.code() as usize)),
            !s.tip.pictures.is_empty(),
        ),
        FLIP_V => grey(
            new_row(id, "Flip vertical", list(&FLIP_NAMES, s.tip.flip_vertical.code() as usize)),
            !s.tip.pictures.is_empty(),
        ),
        ADJUST_FLOW => new_row(id, "Adjust brush density by gap", toggle(s.tip.adjust_flow_by_gap)),
        shown::SPRAY => new_row(id, "Spraying effect", toggle(s.spray.on)),
        shown::PARTICLE_SIZE | shown::PARTICLE_DENSITY | shown::SPRAY_BIAS | shown::PARTICLE_DIRECTION => {
            let r = panels::palette_row(id, s)?;
            let label = if id == shown::PARTICLE_DIRECTION { "Direction of particle".into() } else { r.label.clone() };
            grey(PropertyRow { label, ..r }, s.spray.on)
        }
        SPRAY_LINK => spray_rows(id, &s.spray, false)?,
        shown::GAP => panels::palette_row(id, s)?,
        shown::INTERVAL => {
            grey(panels::palette_row(id, s)?, s.stroke.gap == craftstudiopaint_engine::subtool::Gap::Fixed)
        }
        shown::CONTINUOUS | shown::REPEAT => panels::palette_row(id, s)?,
        ADJUST_VELOCITY | RIBBON | DARKEN_TIPS => stroke_rows(id, &s.stroke, false)?,
        shown::TEXTURE => panels::palette_row(id, s)?,
        shown::TEXTURE_DENSITY => grey(panels::palette_row(id, s)?, s.texture.paper.is_some()),
        INVERT | EMPHASIZE | SCALE | ROTATION | BRIGHTNESS | CONTRAST | TEXTURE_MODE | PER_PLOT => {
            texture_rows(id, &s.texture, false)?
        }
        DUAL => new_row(id, "Dual brush", toggle(dual)),
        DUAL_MODE => grey(new_row(id, "Mode", list(&DUAL_MODE_NAMES, s.dual.mode.code() as usize)), dual),
        DUAL_RGB => grey(new_row(id, "Apply RGB value", toggle(s.dual.apply_rgb)), dual),
        shown::DUAL_SIZE => grey(
            panels::palette_row(id, s).map(|r| PropertyRow { label: "2-Brush Size".into(), ..r })?,
            dual && !s.dual.size_linked,
        ),
        DUAL_LINK => grey(new_row(id, "Link to main brush size", toggle(s.dual.size_linked)), dual),
        DUAL_AA => grey(new_row(id, "2-Anti-aliasing", list(&AA_NAMES, s.dual.anti_aliasing.code() as usize)), dual),
        DUAL_TIP_SHAPE => grey(
            new_row(
                id,
                "2-Tip shape",
                Control::Choice {
                    options: tip_names(!initial.dual.tip.pictures.is_empty()),
                    selected: u32::from(!s.dual.tip.pictures.is_empty()),
                },
            ),
            dual,
        ),
        DUAL_HARDNESS => grey(
            new_row(
                id,
                "2-Hardness",
                Control::Choice {
                    options: ["1", "2", "3", "4", "5"].iter().map(|n| (*n).to_owned()).collect(),
                    selected: craftstudiopaint_engine::subtool::hardness_step(s.dual.tip.hardness) as u32,
                },
            ),
            dual && s.dual.tip.pictures.is_empty(),
        ),
        DUAL_THICKNESS => grey(new_row(id, "2-Thickness", log_slider(1.0, 1000.0, 1.0, s.dual.tip.thickness)), dual),
        DUAL_DIRECTION => {
            grey(new_row(id, "2-Direction", list(&["Horizontal", "Vertical"], usize::from(s.dual.tip.vertical))), dual)
        }
        DUAL_ANGLE => grey(new_row(id, "2-Angle", slider(0.0, 360.0, 1.0, s.dual.tip.direction.angle)), dual),
        DUAL_FLIP_H => grey(
            new_row(id, "2-Flip horizontal", list(&FLIP_NAMES, s.dual.tip.flip_horizontal.code() as usize)),
            dual && !s.dual.tip.pictures.is_empty(),
        ),
        DUAL_FLIP_V => grey(
            new_row(id, "2-Flip vertical", list(&FLIP_NAMES, s.dual.tip.flip_vertical.code() as usize)),
            dual && !s.dual.tip.pictures.is_empty(),
        ),
        shown::DUAL_FLOW => grey(panels::palette_row(id, s)?, dual),
        DUAL_ADJUST_FLOW => {
            grey(new_row(id, "2-Adjust brush density by gap", toggle(s.dual.tip.adjust_flow_by_gap)), dual)
        }
        shown::DUAL_SPRAY => grey(new_row(id, "2-Spraying effect", toggle(s.dual.spray.on)), dual),
        shown::DUAL_PARTICLE_SIZE
        | shown::DUAL_PARTICLE_DENSITY
        | shown::DUAL_SPRAY_BIAS
        | shown::DUAL_PARTICLE_DIRECTION => grey(panels::palette_row(id, s)?, dual && s.dual.spray.on),
        DUAL_SPRAY_LINK => grey(spray_rows(id, &s.dual.spray, true)?, dual),
        DUAL_GAP | DUAL_INTERVAL | DUAL_CONTINUOUS | DUAL_RIBBON | DUAL_REPEAT | DUAL_DARKEN => {
            grey(stroke_rows(id, &s.dual.stroke, true)?, dual)
        }
        shown::DUAL_TEXTURE => grey(panels::palette_row(id, s)?, dual),
        shown::DUAL_TEXTURE_DENSITY => grey(panels::palette_row(id, s)?, dual && s.dual.texture.paper.is_some()),
        DUAL_INVERT | DUAL_EMPHASIZE | DUAL_SCALE | DUAL_ROTATION | DUAL_BRIGHTNESS | DUAL_CONTRAST
        | DUAL_TEXTURE_MODE | DUAL_PER_PLOT => grey(texture_rows(id, &s.dual.texture, true)?, dual),
        WATER_EDGE => {
            let mut r = new_row(id, "Watercolor edge", slider(1.0, 20.0, 0.1, s.water_edge.width.pixels()));
            r.check = Some(s.water_edge.on);
            r.enabled = edge;
            if !brushy {
                r.check = Some(false);
            }
            r
        }
        WATER_STYLE => grey(new_row(id, "Style", list(&STYLE_NAMES, usize::from(s.water_edge.vivid))), edge),
        shown::WATER_EDGE_OPACITY | shown::WATER_EDGE_DARKNESS => {
            let r = panels::palette_row(id, s)?;
            let label = if id == shown::WATER_EDGE_OPACITY { "Opacity" } else { "Darkness" };
            grey(PropertyRow { label: label.into(), ..r }, edge && !s.water_edge.vivid)
        }
        shown::WATER_EDGE_STRENGTH | shown::WATER_EDGE_VIVIDNESS => {
            let r = panels::palette_row(id, s)?;
            let label = if id == shown::WATER_EDGE_STRENGTH { "Strength" } else { "Vividness" };
            grey(PropertyRow { label: label.into(), ..r }, edge && s.water_edge.vivid)
        }
        WATER_AFTER => grey(new_row(id, "Process after brush stroke", toggle(s.water_edge.after_stroke)), edge),
        shown::WATER_EDGE_BLUR => grey(
            panels::palette_row(id, s).map(|r| PropertyRow { label: "Blurring width".into(), ..r })?,
            edge && s.water_edge.after_stroke,
        ),
        shown::VECTOR_ERASER => grey(panels::palette_row(id, s)?, eraser),
        REFER_ALL => grey(
            new_row(id, "Refer all layers", toggle(s.erase.refer_all_layers)),
            eraser && s.erase.vector_eraser && s.erase.vector_kind == 1,
        ),
        shown::ERASE_ALL_LAYERS => {
            grey(panels::palette_row(id, s).map(|r| PropertyRow { label: "Erase on all layers".into(), ..r })?, eraser)
        }
        SHARP => new_row(id, "Sharp angles", toggle(s.correction.sharp_corners)),
        shown::STABILIZATION | shown::STABILIZATION_BY_SPEED => panels::palette_row(id, s)?,
        shown::STABILIZATION_MODE => grey(panels::palette_row(id, s)?, s.correction.by_speed),
        POST => with_check(
            new_row(id, "Post correction", slider(1.0, 100.0, 1.0, s.correction.post_strength)),
            s.correction.post,
        ),
        POST_BY_SPEED => grey(new_row(id, "Adjust by speed", toggle(s.correction.post_by_speed)), s.correction.post),
        POST_BY_SCALE => grey(new_row(id, "Adjust by scale", toggle(s.correction.post_by_scale)), s.correction.post),
        POST_BEZIER => grey(new_row(id, "Bezier curve", toggle(s.correction.post_bezier)), s.correction.post),
        shown::TAPER => panels::palette_row(id, s)?,
        SNAP => new_row(id, "Enable snapping", toggle(s.correction.snap)),
        MAGNET => {
            // vector layers only: kept, but not something our strokes use yet
            let mut r = new_row(id, "Vector magnet", slider(1.0, 100.0, 1.0, s.correction.magnet_power));
            r.check = Some(s.correction.vector_magnet);
            r.enabled = s.correction.vector_magnet;
            r
        }
        TARGETS => {
            let mut options = vec![targets_label(s)];
            for (t, name) in TARGETS_LIST {
                let on = s.start_end.target(t).is_some();
                options.push(format!("{} {name}", if on { "✓" } else { "  " }));
            }
            new_row(id, "Starting and ending", Control::Choice { options, selected: 0 })
        }
        HOW => new_row(id, "How to specify", list(&HOW_NAMES, s.start_end.kind.code() as usize)),
        START => {
            let percent = s.start_end.kind == InOutKind::Percent;
            let v = if percent { s.start_end.start_percent } else { s.start_end.start_length.pixels() };
            let control = if percent { slider(0.1, 100.0, 0.1, v) } else { log_slider(1.0, 5000.0, 1.0, v) };
            let mut r = with_check(new_row(id, "Starting", control), s.start_end.start);
            if s.start_end.kind == InOutKind::Fade {
                r.enabled = s.start_end.start;
            }
            r
        }
        END => {
            let percent = s.start_end.kind == InOutKind::Percent;
            let v = if percent { s.start_end.end_percent } else { s.start_end.end_length.pixels() };
            let control = if percent { slider(0.1, 100.0, 0.1, v) } else { log_slider(1.0, 5000.0, 1.0, v) };
            let mut r = with_check(new_row(id, "Ending", control), s.start_end.end);
            if s.start_end.kind == InOutKind::Fade {
                r.check = Some(false);
                r.enabled = false;
            }
            r
        }
        BY_SPEED => new_row(id, "Starting and ending by speed", toggle(s.start_end.by_speed)),
        // anti-overflow: greyed while it is off (the look measured; the tolerance then at nought)
        REFER_LAYER => new_row(id, "Do not cross lines of reference layer", toggle(s.overflow.on)),
        VECTOR_PATH => grey(new_row(id, "Fill up to vector path", toggle(s.overflow.vector_path)), s.overflow.on),
        TOLERANCE => {
            let v = if s.overflow.on { s.overflow.tolerance } else { 0.0 };
            grey(new_row(id, "Tolerance", slider(0.0, 100.0, 1.0, v)), s.overflow.on)
        }
        AREA_SCALING => {
            let o = &s.overflow;
            let row = new_row(id, "Area scaling", slider(0.0, 100.0, 0.1, o.scaling.pixels()));
            grey(with_check(row, o.scaling_on), o.on)
        }
        SCALING_MODE => {
            let o = &s.overflow;
            grey(new_row(id, "Scaling mode", list(&SCALING_NAMES, scaling_place(o.scale_mode))), o.on && o.scaling_on)
        }
        _ => return None,
    };
    Some(r)
}

/// Sets row `id` (one of ours, or one the palette knows) to `value` (a slider's number, a toggle's
/// 0 or 1, a list's index), whether or not it is enabled now. False when it isn't a row here.
pub fn set(e: &mut Editor, id: u32, value: f32) -> bool {
    if !value.is_finite() || !drawing(e) {
        return false;
    }
    let initial_tip = e.tools().sub_tool().initial.tip.pictures.clone();
    let initial_dual = e.tools().sub_tool().initial.dual.tip.pictures.clone();
    let on = value >= 0.5;
    let index = value.round().max(0.0) as usize;
    let unit = |v: f32, lo: f32, hi: f32| v.clamp(lo, hi);
    let flip = |i: usize| Flip::from_code(i.min(3) as i32);
    let s = e.tools_mut().settings_mut();
    match id {
        AT_LEAST_ONE_PIXEL => s.at_least_one_pixel = on,
        MIXING => {
            if s.ink.mixing != ColourMixing::None {
                s.ink.mixing = ColourMixing::ALL.get(index.min(2) + 1).copied().unwrap_or(ColourMixing::Blend);
            }
        }
        MIXING_MODE => s.ink.perceptual = index == 1,
        BRIGHTNESS_CORRECTION => s.ink.brightness_correction = index.min(4) as u8,
        SUB_COLOUR => s.jitter.sub_colour = unit(value, 0.0, 100.0),
        PER_STROKE => s.jitter.per_stroke = on,
        STROKE_HUE => s.jitter.stroke_hue = unit(value, 0.0, 360.0),
        STROKE_SATURATION => s.jitter.stroke_saturation = unit(value, 0.0, 100.0),
        STROKE_LUMINOSITY => s.jitter.stroke_luminosity = unit(value, 0.0, 100.0),
        STROKE_SUB_COLOUR => s.jitter.stroke_sub_colour = unit(value, 0.0, 100.0),
        QUALITY => s.quality = QUALITIES.get(index.min(3)).copied().unwrap_or(s.quality),
        TIP_SHAPE => {
            s.tip.pictures = if index == 1 { initial_tip } else { Vec::new() };
            s.tip.unread = false;
        }
        FLIP_H => s.tip.flip_horizontal = flip(index),
        FLIP_V => s.tip.flip_vertical = flip(index),
        ADJUST_FLOW => s.tip.adjust_flow_by_gap = on,
        SPRAY_LINK => s.spray.size_linked = on,
        ADJUST_VELOCITY => s.stroke.adjust_velocity = on,
        RIBBON => s.stroke.ribbon = on,
        DARKEN_TIPS => s.stroke.darken_tips = on,
        INVERT => s.texture.invert = on,
        EMPHASIZE => s.texture.emphasize = on,
        SCALE => s.texture.scale = unit(value, 1.0, 1000.0),
        ROTATION => s.texture.rotation = unit(value, 0.0, 360.0),
        BRIGHTNESS => s.texture.brightness = unit(value, -100.0, 100.0),
        CONTRAST => s.texture.contrast = unit(value, -100.0, 100.0),
        TEXTURE_MODE => s.texture.mode = TextureMode::from_code(index as i32),
        PER_PLOT => s.texture.per_dab = on,
        DUAL => s.dual.on = on,
        DUAL_MODE => s.dual.mode = DualMode::from_code(index.min(12) as i32),
        DUAL_RGB => s.dual.apply_rgb = on,
        DUAL_LINK => s.dual.size_linked = on,
        DUAL_AA => s.dual.anti_aliasing = craftstudiopaint_engine::subtool::AntiAliasing::from_code(index as i32),
        DUAL_TIP_SHAPE => s.dual.tip.pictures = if index == 1 { initial_dual } else { Vec::new() },
        DUAL_HARDNESS => {
            s.dual.tip.hardness =
                craftstudiopaint_engine::subtool::HARDNESS_STEPS.get(index.min(4)).copied().unwrap_or(100.0)
        }
        DUAL_THICKNESS => s.dual.tip.thickness = unit(value, 1.0, 1000.0).round(),
        DUAL_DIRECTION => s.dual.tip.vertical = on,
        DUAL_ANGLE => s.dual.tip.direction.angle = unit(value, 0.0, 360.0),
        DUAL_FLIP_H => s.dual.tip.flip_horizontal = flip(index),
        DUAL_FLIP_V => s.dual.tip.flip_vertical = flip(index),
        DUAL_ADJUST_FLOW => s.dual.tip.adjust_flow_by_gap = on,
        DUAL_SPRAY_LINK => s.dual.spray.size_linked = on,
        DUAL_GAP => s.dual.stroke.gap = craftstudiopaint_engine::subtool::Gap::from_code(index as i32),
        DUAL_INTERVAL => s.dual.stroke.interval = unit(value, 0.1, 2000.0),
        DUAL_CONTINUOUS => s.dual.stroke.continuous = on,
        DUAL_RIBBON => s.dual.stroke.ribbon = on,
        DUAL_REPEAT => s.dual.stroke.repeat = craftstudiopaint_engine::subtool::Repeat::from_code(index as i32),
        DUAL_DARKEN => s.dual.stroke.darken_tips = on,
        DUAL_INVERT => s.dual.texture.invert = on,
        DUAL_EMPHASIZE => s.dual.texture.emphasize = on,
        DUAL_SCALE => s.dual.texture.scale = unit(value, 1.0, 1000.0),
        DUAL_ROTATION => s.dual.texture.rotation = unit(value, 0.0, 360.0),
        DUAL_BRIGHTNESS => s.dual.texture.brightness = unit(value, -100.0, 100.0),
        DUAL_CONTRAST => s.dual.texture.contrast = unit(value, -100.0, 100.0),
        DUAL_TEXTURE_MODE => s.dual.texture.mode = TextureMode::from_code(index as i32),
        DUAL_PER_PLOT => s.dual.texture.per_dab = on,
        WATER_EDGE => s.water_edge.width = Length::px(unit(value, 0.1, 100.0)),
        WATER_STYLE => s.water_edge.vivid = index == 1,
        WATER_AFTER => s.water_edge.after_stroke = on,
        REFER_ALL => s.erase.refer_all_layers = on,
        SHARP => s.correction.sharp_corners = on,
        POST => s.correction.post_strength = unit(value, 1.0, 100.0),
        POST_BY_SPEED => s.correction.post_by_speed = on,
        POST_BY_SCALE => s.correction.post_by_scale = on,
        POST_BEZIER => s.correction.post_bezier = on,
        SNAP => s.correction.snap = on,
        MAGNET => s.correction.magnet_power = unit(value, 1.0, 100.0),
        TARGETS => {
            // the list's first line is its look; each other line turns its target over
            if let Some((t, _)) = index.checked_sub(1).and_then(|i| TARGETS_LIST.get(i)) {
                let now = s.start_end.targets.iter().find(|x| x.0 == *t).copied();
                let (was, min) = now.map_or((false, 0.0), |x| (x.1, x.2));
                s.start_end.set_target(*t, !was, min);
            }
        }
        HOW => s.start_end.kind = InOutKind::from_code(index.min(2) as i32),
        START | END => {
            let percent = s.start_end.kind == InOutKind::Percent;
            let (len, pct) = if id == START {
                (&mut s.start_end.start_length, &mut s.start_end.start_percent)
            } else {
                (&mut s.start_end.end_length, &mut s.start_end.end_percent)
            };
            if percent {
                *pct = unit(value, 0.1, 100.0);
            } else {
                *len = Length::px(unit(value, 1.0, 5000.0));
            }
        }
        BY_SPEED => s.start_end.by_speed = on,
        REFER_LAYER => s.overflow.on = on,
        VECTOR_PATH => s.overflow.vector_path = on,
        TOLERANCE => s.overflow.tolerance = unit(value, 0.0, 100.0),
        AREA_SCALING => s.overflow.scaling = Length::px(unit(value, 0.0, 100.0)),
        SCALING_MODE => {
            if let Some(m) = SCALING_MODES.get(index) {
                s.overflow.scale_mode = *m;
            }
        }
        _ => return false,
    }
    true
}

/// Turns row `id`'s checkbox on or off (colour mixing, the watercolour edge, post correction, the
/// vector magnet, starting, ending, anti-overflow's area scaling).
pub fn set_check(e: &mut Editor, id: u32, on: bool) -> bool {
    if !drawing(e) || !matches!(id, MIXING | WATER_EDGE | POST | MAGNET | START | END | AREA_SCALING) {
        return false;
    }
    let s = e.tools_mut().settings_mut();
    match id {
        MIXING => {
            s.ink.mixing = match (on, s.ink.mixing) {
                (false, _) => ColourMixing::None,
                (true, ColourMixing::None) => ColourMixing::Blend,
                (true, m) => m,
            }
        }
        WATER_EDGE => s.water_edge.on = on && s.kind == ToolKind::Brush,
        POST => s.correction.post = on,
        MAGNET => s.correction.vector_magnet = on,
        START => s.start_end.start = on,
        AREA_SCALING => s.overflow.scaling_on = on,
        _ => s.start_end.end = on,
    }
    true
}

/// The dynamics (an effector) of setting `id`, if it has a dynamics button.
pub fn effector(s: &BrushSettings, id: u32) -> Option<&Effector> {
    Some(match id {
        shown::SIZE => &s.size_effector,
        shown::OPACITY => &s.ink.opacity_effector,
        shown::FLOW => &s.tip.flow_effector,
        shown::THICKNESS => &s.tip.thickness_effector,
        shown::INTERVAL => &s.stroke.interval_effector,
        shown::PARTICLE_SIZE => &s.spray.size_effector,
        shown::PARTICLE_DENSITY => &s.spray.density_effector,
        shown::TEXTURE_DENSITY => &s.texture.density_effector,
        shown::PAINT_AMOUNT => &s.ink.paint_amount_effector,
        shown::PAINT_DENSITY => &s.ink.paint_density_effector,
        shown::BLUR => &s.ink.blur_effector,
        shown::HUE => &s.jitter.hue_effector,
        shown::SATURATION => &s.jitter.saturation_effector,
        shown::LUMINOSITY => &s.jitter.luminosity_effector,
        SUB_COLOUR => &s.jitter.sub_colour_effector,
        shown::DUAL_SIZE => &s.dual.size_effector,
        shown::DUAL_FLOW => &s.dual.tip.flow_effector,
        DUAL_THICKNESS => &s.dual.tip.thickness_effector,
        DUAL_INTERVAL => &s.dual.stroke.interval_effector,
        shown::DUAL_PARTICLE_SIZE => &s.dual.spray.size_effector,
        shown::DUAL_PARTICLE_DENSITY => &s.dual.spray.density_effector,
        shown::DUAL_TEXTURE_DENSITY => &s.dual.texture.density_effector,
        _ => return None,
    })
}

fn effector_mut(s: &mut BrushSettings, id: u32) -> Option<&mut Effector> {
    Some(match id {
        shown::SIZE => &mut s.size_effector,
        shown::OPACITY => &mut s.ink.opacity_effector,
        shown::FLOW => &mut s.tip.flow_effector,
        shown::THICKNESS => &mut s.tip.thickness_effector,
        shown::INTERVAL => &mut s.stroke.interval_effector,
        shown::PARTICLE_SIZE => &mut s.spray.size_effector,
        shown::PARTICLE_DENSITY => &mut s.spray.density_effector,
        shown::TEXTURE_DENSITY => &mut s.texture.density_effector,
        shown::PAINT_AMOUNT => &mut s.ink.paint_amount_effector,
        shown::PAINT_DENSITY => &mut s.ink.paint_density_effector,
        shown::BLUR => &mut s.ink.blur_effector,
        shown::HUE => &mut s.jitter.hue_effector,
        shown::SATURATION => &mut s.jitter.saturation_effector,
        shown::LUMINOSITY => &mut s.jitter.luminosity_effector,
        SUB_COLOUR => &mut s.jitter.sub_colour_effector,
        shown::DUAL_SIZE => &mut s.dual.size_effector,
        shown::DUAL_FLOW => &mut s.dual.tip.flow_effector,
        DUAL_THICKNESS => &mut s.dual.tip.thickness_effector,
        DUAL_INTERVAL => &mut s.dual.stroke.interval_effector,
        shown::DUAL_PARTICLE_SIZE => &mut s.dual.spray.size_effector,
        shown::DUAL_PARTICLE_DENSITY => &mut s.dual.spray.density_effector,
        shown::DUAL_TEXTURE_DENSITY => &mut s.dual.texture.density_effector,
        _ => return None,
    })
}

/// The dynamics popup's inputs in the measured order: pen pressure, tilt, velocity, random.
pub const INPUTS: [(u32, &str); 4] = [
    (dynamics::PRESSURE, "Pen pressure"),
    (dynamics::TILT, "Tilt"),
    (dynamics::VELOCITY, "Velocity"),
    (dynamics::RANDOM, "Random"),
];

/// The dynamics popup's numbers: each input's minimum and tilt's maximum, in percent (minimums
/// 0..100, random's -100..100, tilt's maximum 100..500).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DynNumber {
    Min(u32),
    TiltMax,
}

impl DynNumber {
    pub fn range(self) -> (f32, f32) {
        match self {
            DynNumber::Min(dynamics::RANDOM) => (-100.0, 100.0),
            DynNumber::Min(_) => (0.0, 100.0),
            DynNumber::TiltMax => (100.0, 100.0 * dynamics::MAX_TILT_MAX),
        }
    }

    /// Its value now (percent).
    pub fn value(self, f: &Effector) -> f32 {
        100.0
            * match self {
                DynNumber::Min(dynamics::PRESSURE) => f.pressure_min,
                DynNumber::Min(dynamics::TILT) => f.tilt_min,
                DynNumber::Min(dynamics::VELOCITY) => f.velocity_min,
                DynNumber::Min(_) => f.random_min,
                DynNumber::TiltMax => f.tilt_max,
            }
    }
}

/// Turns input `input` of setting `id`'s dynamics on or off (only an input it may use).
pub fn set_dynamics_input(e: &mut Editor, id: u32, input: u32, on: bool) -> bool {
    if !drawing(e) || effector(e.settings(), id).is_none_or(|f| f.available & input == 0) {
        return false;
    }
    let Some(f) = effector_mut(e.tools_mut().settings_mut(), id) else { return false };
    if on {
        f.on |= input;
    } else {
        f.on &= !input;
    }
    true
}

/// Sets one of setting `id`'s dynamics numbers (percent, kept within its range).
pub fn set_dynamics_number(e: &mut Editor, id: u32, n: DynNumber, value: f32) -> bool {
    if !value.is_finite() || !drawing(e) || effector(e.settings(), id).is_none() {
        return false;
    }
    let (lo, hi) = n.range();
    let v = value.clamp(lo, hi) / 100.0;
    let Some(f) = effector_mut(e.tools_mut().settings_mut(), id) else { return false };
    match n {
        DynNumber::Min(dynamics::PRESSURE) => f.pressure_min = v,
        DynNumber::Min(dynamics::TILT) => f.tilt_min = v,
        DynNumber::Min(dynamics::VELOCITY) => f.velocity_min = v,
        DynNumber::Min(_) => f.random_min = v,
        DynNumber::TiltMax => f.tilt_max = v,
    }
    true
}

/// Sets the curve setting `id`'s dynamics go by for `input` (pressure, tilt or velocity).
pub fn set_dynamics_curve(e: &mut Editor, id: u32, input: u32, points: &[(f32, f32)]) -> bool {
    if !drawing(e) || effector(e.settings(), id).is_none() {
        return false;
    }
    let Some(f) = effector_mut(e.tools_mut().settings_mut(), id) else { return false };
    *f.curve_mut(input) = Curve::new(points);
    true
}

/// The inputs that go by a curve.
pub const CURVED: [u32; 3] = [dynamics::PRESSURE, dynamics::TILT, dynamics::VELOCITY];

/// A setting's dynamics curves as kept, in the order of [`CURVED`]: each its points, or 0 for the one a
/// setting starts with.
pub fn curves_kept(f: &Effector) -> [Value; 3] {
    let start = Effector::off();
    CURVED.map(|input| {
        let c = f.curve(input);
        if c == start.curve(input) {
            return json!(0);
        }
        json!(c.points().iter().map(|p| [p.0, p.1]).collect::<Vec<_>>())
    })
}

/// Setting `id`'s dynamics curves put back from what [`curves_kept`] kept (one that isn't there or can't
/// be read stays as it is).
pub fn set_curves_kept(e: &mut Editor, id: u32, kept: [Option<&Value>; 3]) {
    let start = Effector::off();
    for (input, v) in CURVED.into_iter().zip(kept) {
        let Some(v) = v else { continue };
        if v.as_u64() == Some(0) {
            set_dynamics_curve(e, id, input, start.curve(input).points());
            continue;
        }
        let number = |v: Option<&Value>| v.and_then(Value::as_f64).filter(|x| x.is_finite()).map(|x| x as f32);
        let points: Vec<(f32, f32)> = v
            .as_array()
            .into_iter()
            .flatten()
            .take(MOST_POINTS)
            .filter_map(|p| Some((number(p.get(0))?, number(p.get(1))?)))
            .collect();
        if points.len() >= 2 {
            set_dynamics_curve(e, id, input, &points);
        }
    }
}

/// The most points a kept curve is read with (a brush file's may have more than are added by hand).
const MOST_POINTS: usize = 256;

/// A setting's dynamics as kept: the inputs on (only those it may use) and the numbers (pressure,
/// tilt, velocity and random minimums, tilt's maximum, as shares), each within its range.
pub fn set_dynamics_kept(e: &mut Editor, id: u32, on: u32, numbers: [Option<f32>; 5]) -> bool {
    if !drawing(e) || effector(e.settings(), id).is_none() {
        return false;
    }
    let Some(f) = effector_mut(e.tools_mut().settings_mut(), id) else { return false };
    f.on = on & f.available;
    let [p, t, v, r, m] = numbers;
    f.pressure_min = p.unwrap_or(f.pressure_min);
    f.tilt_min = t.unwrap_or(f.tilt_min);
    f.velocity_min = v.unwrap_or(f.velocity_min);
    f.random_min = r.unwrap_or(f.random_min);
    f.tilt_max = m.unwrap_or(f.tilt_max);
    *f = f.clone().clamped();
    true
}

/// The ▶ menu's lines (measured): where a row's value is copied to.
pub const COPY_TO: [&str; 3] =
    ["Copy to all tools within this group", "Copy to all tools within this tool", "Copy to all tools"];

/// A row's value as a number its setter takes back (a slider's value, a toggle's 0 or 1, a list's
/// index), and its checkbox.
pub fn row_value(r: &PropertyRow) -> (Option<f32>, Option<bool>) {
    let v = match &r.control {
        Control::Slider { value, .. } | Control::Levels { value, .. } => Some(*value),
        Control::Toggle { on } => Some(f32::from(u8::from(*on))),
        Control::Choice { selected, .. } | Control::Buttons { selected, .. } | Control::Swatches { selected, .. } => {
            Some(*selected as f32)
        }
        Control::Flags { .. }
        | Control::Gradient { .. }
        | Control::Radio { .. }
        | Control::Label
        | Control::Entry { .. }
        | Control::Ball { .. } => None,
    };
    (v, r.check)
}

/// Row `id`'s value (and checkbox, and dynamics) copied from the sub tool in hand to every other
/// drawing sub tool of its group (`scope` 0), its tool (1) or all tools (2); the one in hand stays
/// chosen. How many took it.
pub fn copy_value(e: &mut Editor, id: u32, scope: usize) -> usize {
    // only between drawing sub tools (a selection sub tool's rows not copied: not built)
    if !drawing(e) {
        return 0;
    }
    let Some(row) = find(e, id) else { return 0 };
    let (value, check) = row_value(&row);
    let dynamics = effector(e.settings(), id).cloned();
    let set = e.tools();
    let (tool, group) = (set.current(), set.tool().map_or(0, |t| t.selected));
    let chosen: Vec<(usize, Vec<usize>)> =
        set.tools.iter().map(|t| (t.selected, t.groups.iter().map(|g| g.selected).collect())).collect();
    let mut places = Vec::new();
    for (ti, t) in set.tools.iter().enumerate() {
        for (gi, g) in t.groups.iter().enumerate() {
            for (si, s) in g.sub_tools.iter().enumerate() {
                let here = ti == tool && gi == group && si == g.selected;
                let inside = match scope {
                    0 => ti == tool && gi == group,
                    1 => ti == tool,
                    _ => true,
                };
                if inside && !here && s.op.is_none() {
                    places.push((ti, gi, si));
                }
            }
        }
    }
    let mut n = 0;
    for (ti, gi, si) in places {
        e.with_tools_quiet(|set| {
            set.select_tool(ti);
            if let Some(t) = set.tools.get_mut(ti) {
                t.selected = gi;
                if let Some(g) = t.groups.get_mut(gi) {
                    g.selected = si;
                }
            }
        });
        let mut took = false;
        if let Some(on) = check {
            took |= set_check(e, id, on) || crate::panels::set_check(e, id, on);
        }
        if let Some(v) = value {
            took |= crate::panels::set_kept(e, id, v);
        }
        if let Some(f) = &dynamics {
            set_dynamics_kept(
                e,
                id,
                f.on,
                [Some(f.pressure_min), Some(f.tilt_min), Some(f.velocity_min), Some(f.random_min), Some(f.tilt_max)],
            );
            for input in CURVED {
                set_dynamics_curve(e, id, input, f.curve(input).points());
            }
        }
        n += usize::from(took);
    }
    e.with_tools_quiet(|set| {
        for (t, (g, subs)) in set.tools.iter_mut().zip(&chosen) {
            t.selected = *g;
            for (group, s) in t.groups.iter_mut().zip(subs) {
                group.selected = *s;
            }
        }
        set.select_tool(tool);
    });
    e.mark_changed();
    n
}

/// Starting and ending target `t`: whether it is on and its minimum (percent).
pub fn target_state(s: &BrushSettings, t: u32) -> (bool, f32) {
    s.start_end.targets.iter().find(|x| x.0 == t).map_or((false, 0.0), |x| (x.1, x.2))
}

/// Turns starting and ending target `t` on or off, or sets its minimum (percent, 0..100).
pub fn set_target(e: &mut Editor, t: u32, on: Option<bool>, min: Option<f32>) -> bool {
    if !drawing(e) || !TARGETS_LIST.iter().any(|x| x.0 == t) {
        return false;
    }
    let (was_on, was_min) = target_state(e.settings(), t);
    let min = min.filter(|m| m.is_finite()).map_or(was_min, |m| m.clamp(0.0, 100.0));
    e.tools_mut().settings_mut().start_end.set_target(t, on.unwrap_or(was_on), min);
    true
}

/// Turns row `id`'s eye over: the tool settings palette shows it or stops showing it, in the
/// advanced settings' order among the rows it shows.
pub fn toggle_shown(e: &mut Editor, id: u32) -> bool {
    // a 3D layer's rows have a list of their own
    if crate::panels::is_scene_row(id) {
        let hidden = &mut e.scene_tools_mut().hidden;
        match hidden.iter().position(|x| *x == id) {
            Some(i) => {
                hidden.remove(i);
            }
            None => hidden.push(id),
        }
        return true;
    }
    // a selection sub tool's eyes are its shape's own list (not changed here)
    if !drawing(e) || find(e, id).is_none() {
        return false;
    }
    let key = shown_item(id);
    let order: Vec<u32> = all_items().map(shown_item).collect();
    let rank = |x: u32| order.iter().position(|o| *o == x).unwrap_or(usize::MAX);
    let s = e.tools_mut().settings_mut();
    if let Some(i) = s.shown.iter().position(|x| *x == key) {
        s.shown.remove(i);
    } else {
        let at = s.shown.iter().position(|x| rank(*x) > rank(key) && rank(*x) != usize::MAX).unwrap_or(s.shown.len());
        s.shown.insert(at, key);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    fn editor() -> Editor {
        Editor::new(Document::new(200, 200, 72))
    }

    #[test]
    fn every_category_has_rows_and_every_row_its_category() {
        let e = editor();
        for (c, (name, _)) in CATEGORIES.iter().enumerate() {
            assert!(!rows(&e, c).is_empty(), "{name}");
        }
        // every row of the layout is drawn for a drawing sub tool, once
        let all: Vec<u32> = all_items().collect();
        let mut seen = std::collections::HashSet::new();
        for id in &all {
            assert!(seen.insert(*id), "{id} twice");
            assert!(find(&e, *id).is_some(), "{id} has no row");
            assert_eq!(rows(&e, category_of(*id).unwrap()).iter().filter(|r| r.row.item == *id).count(), 1);
        }
        assert_eq!(CATEGORIES.iter().filter(|c| c.1).count(), 8);
    }

    #[test]
    fn the_quality_row_sets_the_quality_it_names() {
        let mut e = editor();
        let names = ["Automatic", "High quality (default)", "Medium quality (faster)", "Low quality (fastest)"];
        let all = [Quality::Automatic, Quality::High, Quality::Medium, Quality::Low];
        for (i, (name, quality)) in names.into_iter().zip(all).enumerate() {
            assert!(set(&mut e, QUALITY, i as f32));
            assert_eq!(e.settings().quality, quality);
            let Control::Choice { options, selected } = find(&e, QUALITY).unwrap().control else { panic!() };
            assert_eq!(options.get(selected as usize).map(String::as_str), Some(name));
        }
        // the brushes that mix colours take it only when they smear
        for mixing in [ColourMixing::None, ColourMixing::Smear, ColourMixing::Blend, ColourMixing::RunningColour] {
            e.tools_mut().settings_mut().ink.mixing = mixing;
            let takes = matches!(mixing, ColourMixing::None | ColourMixing::Smear);
            assert_eq!(find(&e, QUALITY).unwrap().enabled, takes, "{mixing:?}");
        }
    }

    /// The tool settings' labels for a sub tool whose list is `list`, in order.
    fn labels(list: &[u32]) -> Vec<String> {
        let mut e = editor();
        e.tools_mut().settings_mut().shown = list.to_vec();
        crate::panels::property_rows(&e).into_iter().map(|r| r.label).collect()
    }

    #[test]
    fn every_number_brush_makers_lists_hold_has_its_row_in_the_tool_settings() {
        // three lists as real files have them (numbers alone): none of their rows left out
        assert_eq!(
            labels(&[1000, 1003, 10, 30, 20, 1030, 1020, 1201, 1205, 40, 1241, 1162, 1171, 1181]),
            [
                "Brush size",
                "At least 1 pixel",
                "Opacity",
                "Blending mode",
                "Anti-aliasing",
                "Hardness",
                "Brush density",
                "Watercolor edge",
                "Edge blur",
                "Stabilization",
                "Vector magnet",
                "Starting and ending",
                "Starting",
                "Ending"
            ]
        );
        assert_eq!(
            labels(&[1000, 1002, 1003, 30, 20, 1220, 1250, 5020, 5120, 5111, 5112])[5..],
            [
                "Erase all layers",
                "Do not cross lines of reference layer",
                "Fill up to vector path",
                "Tolerance",
                "Area scaling",
                "Scaling mode"
            ]
        );
        assert_eq!(
            labels(&[1000, 1900, 100, 110, 114, 121, 102, 1910, 1911, 1190, 40, 50, 1230, 1241]),
            [
                "Brush size",
                "Current brush shape",
                "Texture",
                "Texture density",
                "Emphasize density",
                "Rotation angle",
                "Texture mode",
                "Dual brush",
                "Mode",
                "Sharp angles",
                "Stabilization",
                "Taper",
                "Enable snapping",
                "Vector magnet"
            ]
        );
        assert_eq!(labels(&[1000, 1102, 1101, 1270, 1271, 1272, 1273, 1274, 1211]).len(), 9);
        // no number stands for two rows, and none for a row the palette has a form of its own for
        for (i, (ours, listed)) in LISTED.iter().enumerate() {
            assert!(LISTED[i + 1..].iter().all(|(o, l)| o != ours && l != listed), "{ours} {listed}");
            assert_eq!(shown_item(*ours), *listed);
            assert!(all_items().any(|a| a == *ours), "{ours}");
            assert_eq!(labels(&[1000, *listed]).len(), 2, "{listed}");
        }
    }

    #[test]
    fn a_listed_rows_eye_is_lit_and_turns_the_files_own_number_off_and_on() {
        let mut e = editor();
        e.tools_mut().settings_mut().shown = vec![1000, 40, 1230, 1162];
        let lit = |e: &Editor, id: u32| {
            rows(e, category_of(id).expect("a category")).iter().any(|r| r.row.item == id && r.shown)
        };
        assert!(lit(&e, SNAP) && lit(&e, TARGETS) && !lit(&e, SHARP));
        assert!(toggle_shown(&mut e, SNAP) && toggle_shown(&mut e, SHARP));
        assert_eq!(e.settings().shown, [1000, 1190, 40, 1162]);
        assert!(!lit(&e, SNAP) && lit(&e, SHARP));
        // its row in the tool settings changes the setting
        let row = crate::panels::property_rows(&e).into_iter().find(|r| r.label == "Sharp angles").expect("the row");
        let was = e.settings().correction.sharp_corners;
        assert!(crate::panels::set_property(&mut e, row.item, if was { 0.0 } else { 1.0 }));
        assert_ne!(e.settings().correction.sharp_corners, was);
    }

    #[test]
    fn the_anti_overflow_rows_change_the_settings_and_grey_while_it_is_off() {
        let mut e = editor();
        let on = |e: &Editor| {
            [REFER_LAYER, VECTOR_PATH, TOLERANCE, AREA_SCALING, SCALING_MODE].map(|id| find(e, id).unwrap().enabled)
        };
        assert_eq!(on(&e), [true, false, false, false, false]);
        use crate::panels::{set_check, set_property};
        assert!(!set_property(&mut e, TOLERANCE, 30.0));
        assert!(set_property(&mut e, REFER_LAYER, 1.0));
        // (a row with a tick of its own is greyed until it is ticked)
        assert_eq!(on(&e), [true, true, true, false, false]);
        assert!(set_check(&mut e, AREA_SCALING, true));
        assert_eq!(on(&e), [true; 5]);
        assert!(set_property(&mut e, VECTOR_PATH, 1.0) && set_property(&mut e, TOLERANCE, 30.0));
        assert!(set_property(&mut e, AREA_SCALING, 2.5) && set_property(&mut e, SCALING_MODE, 1.0));
        let o = e.settings().overflow.clone();
        assert!(o.on && o.vector_path && o.scaling_on);
        assert_eq!((o.tolerance, o.scaling.pixels()), (30.0, 2.5));
        assert_eq!(o.scale_mode, craftstudiopaint_engine::flood::ScaleMode::Rectangle);
        // in the tool settings palette too, under the files' own numbers
        e.tools_mut().settings_mut().shown = vec![1000, 1250, 5120];
        let row = crate::panels::property_rows(&e).into_iter().find(|r| r.label == "Tolerance").unwrap();
        assert!(row.enabled && set_property(&mut e, row.item, 12.0));
        assert_eq!(e.settings().overflow.tolerance, 12.0);
    }

    #[test]
    fn rows_change_the_settings_and_grey_with_their_switches() {
        let mut e = editor();
        // spraying off greys its rows; on, they take values that reach the settings
        assert!(crate::panels::set_property(&mut e, shown::SPRAY, 0.0));
        let size = find(&e, shown::PARTICLE_SIZE).unwrap();
        assert!(!size.enabled);
        assert!(crate::panels::set_property(&mut e, shown::SPRAY, 1.0));
        assert!(find(&e, shown::PARTICLE_SIZE).unwrap().enabled);
        assert!(set(&mut e, SCALE, 250.0));
        assert_eq!(e.settings().texture.scale, 250.0);
        assert!(set(&mut e, DUAL, 1.0) && e.settings().dual.on);
        assert!(set(&mut e, DUAL_MODE, 3.0));
        assert_eq!(e.settings().dual.mode, DualMode::Subtract);
        // colour mixing: the check turns it on (Blend first), the list picks the kind
        assert!(set_check(&mut e, MIXING, true));
        assert_eq!(e.settings().ink.mixing, ColourMixing::Blend);
        set(&mut e, MIXING, 2.0);
        assert_eq!(e.settings().ink.mixing, ColourMixing::Smear);
        set_check(&mut e, MIXING, false);
        assert_eq!(e.settings().ink.mixing, ColourMixing::None);
        // the targets' list turns a target over and names it
        set(&mut e, TARGETS, 1.0);
        assert!(e.settings().start_end.target(target::SIZE).is_some());
        let Control::Choice { options, .. } = find(&e, TARGETS).unwrap().control else { panic!() };
        assert_eq!(options[0], "Brush Size");
        set(&mut e, TARGETS, 1.0);
        assert!(e.settings().start_end.target(target::SIZE).is_none());
        // odd input does nothing
        assert!(!set(&mut e, SCALE, f32::NAN));
        assert!(!set(&mut e, 123_456, 1.0));
    }

    #[test]
    fn an_eye_shows_a_row_in_the_tool_settings_in_the_advanced_order() {
        let mut e = editor();
        let before = crate::panels::property_rows(&e).len();
        assert!(!rows(&e, 8).iter().any(|r| r.row.item == SCALE && r.shown));
        assert!(toggle_shown(&mut e, SCALE));
        let rows_now = crate::panels::property_rows(&e);
        assert_eq!(rows_now.len(), before + 1);
        assert!(rows_now.iter().any(|r| r.item == SCALE && r.label == "Scale ratio"));
        assert!(rows(&e, 8).iter().any(|r| r.row.item == SCALE && r.shown));
        // a row the palette has its own form of shows in that form
        toggle_shown(&mut e, POST);
        assert!(e.settings().shown.contains(&shown::POST_CORRECTION));
        // and off again
        toggle_shown(&mut e, SCALE);
        toggle_shown(&mut e, POST);
        assert_eq!(crate::panels::property_rows(&e).len(), before);
    }

    #[test]
    fn the_dynamics_of_a_setting_take_inputs_and_minimums() {
        let mut e = editor();
        e.select_tool_named("Pen");
        assert!(effector(e.settings(), shown::SIZE).is_some());
        assert!(effector(e.settings(), shown::ANTI_ALIASING).is_none());
        assert!(set_dynamics_input(&mut e, shown::OPACITY, dynamics::PRESSURE, true));
        assert!(e.settings().ink.opacity_effector.uses(dynamics::PRESSURE));
        assert!(set_dynamics_number(&mut e, shown::OPACITY, DynNumber::Min(dynamics::PRESSURE), 40.0));
        assert_eq!(e.settings().ink.opacity_effector.pressure_min, 0.4);
        assert!(set_dynamics_number(&mut e, shown::OPACITY, DynNumber::TiltMax, 900.0));
        assert_eq!(e.settings().ink.opacity_effector.tilt_max, dynamics::MAX_TILT_MAX);
        assert!(set_dynamics_input(&mut e, shown::OPACITY, dynamics::PRESSURE, false));
        assert!(!e.settings().ink.opacity_effector.is_on());
        assert!(!set_dynamics_number(&mut e, shown::ANTI_ALIASING, DynNumber::TiltMax, 200.0));
        assert!(!set_dynamics_number(&mut e, shown::SIZE, DynNumber::TiltMax, f32::NAN));
    }

    #[test]
    fn a_settings_curves_are_kept_and_unreadable_ones_change_nothing() {
        let mut e = editor();
        e.select_tool_named("Pen");
        let id = shown::OPACITY;
        let points = [(0.0, 0.2), (0.5, 0.9), (1.0, 1.0)];
        assert!(set_dynamics_curve(&mut e, id, dynamics::VELOCITY, &points));
        assert!(!set_dynamics_curve(&mut e, shown::ANTI_ALIASING, dynamics::VELOCITY, &points));
        for input in [dynamics::PRESSURE, dynamics::TILT] {
            let start = Effector::off();
            assert!(set_dynamics_curve(&mut e, id, input, start.curve(input).points()));
        }
        let kept = curves_kept(&e.settings().ink.opacity_effector);
        assert_eq!((&kept[0], &kept[1]), (&json!(0), &json!(0)));
        // back to how it starts, then as kept
        set_curves_kept(&mut e, id, [None, None, Some(&json!(0))]);
        assert_eq!(e.settings().ink.opacity_effector.velocity_curve, Curve::falling());
        let [p, t, v] = &kept;
        set_curves_kept(&mut e, id, [Some(p), Some(t), Some(v)]);
        assert_eq!(e.settings().ink.opacity_effector.velocity_curve.points(), points);
        for bad in [json!([]), json!("x"), json!([[1]]), json!([[0, "a"], [1, null]]), json!(7), json!(null)] {
            set_curves_kept(&mut e, id, [Some(&bad), Some(&bad), Some(&bad)]);
            assert_eq!(e.settings().ink.opacity_effector.velocity_curve.points(), points, "{bad}");
        }
    }

    #[test]
    fn a_rows_value_is_copied_to_the_other_sub_tools_of_its_group() {
        let mut e = editor();
        e.select_tool_named("Pen");
        let first = e.tools().group().unwrap().selected;
        set(&mut e, AT_LEAST_ONE_PIXEL, 1.0);
        let n = copy_value(&mut e, AT_LEAST_ONE_PIXEL, 0);
        let g = e.tools().group().unwrap();
        assert_eq!(n, g.sub_tools.len() - 1);
        assert!(g.sub_tools.iter().all(|s| s.settings.at_least_one_pixel));
        // the one in hand stays chosen; other tools keep theirs
        assert_eq!(g.selected, first);
        e.select_tool_named("Brush");
        assert!(!e.settings().at_least_one_pixel);
    }

    /// The Selection area tool's sub tool `sub` in hand (0 the lasso, 1 the rectangle, 3 the
    /// polyline, 7 the magnetic lasso).
    fn selecting(sub: usize) -> Editor {
        let mut e = editor();
        assert!(e.select_tool_named("Selection area"));
        e.tools_mut().select_sub_tool(sub);
        e
    }

    fn names(e: &Editor) -> Vec<&'static str> {
        categories(e).iter().map(|c| c.0).collect()
    }

    fn items(e: &Editor, c: usize) -> Vec<u32> {
        rows(e, c).iter().map(|r| r.row.item).collect()
    }

    #[test]
    fn tools8_the_selection_tools_have_their_own_categories_and_rows() {
        let e = selecting(1);
        assert_eq!(names(&e), ["Selection", "Figure", "Shape operation", "Anti-aliasing", "Correction"]);
        assert_eq!(items(&e, 0), [op::SELECT_MODE, op::INTERLOCK]);
        assert_eq!(items(&e, 2), [op::START_CENTRE, op::ADJUST_ANGLE, op::ROTATE_SNAP]);
        assert_eq!(items(&e, 3), [shown::ANTI_ALIASING]);
        // the eyes: the shape's own list (Selection mode on, Interlock off)
        let sel = rows(&e, 0);
        assert!(sel[0].shown && !sel[1].shown);
        assert_eq!(sel[1].row.label, "Interlock selection and image");
        assert_eq!(sel[1].row.control, Control::Toggle { on: false });
        // a heading for Show category
        assert_eq!(heading_of(&e, op::INTERLOCK), Some((0, "Selection")));
        let lasso = selecting(0);
        assert_eq!(names(&lasso), ["Selection", "Lasso", "Anti-aliasing", "Correction"]);
        assert_eq!(items(&lasso, 1), [op::MAGNETIC, op::MAGNET_LEVEL, op::MAGNET_VECTOR, op::LASSO_MODE]);
        // the stored list's eyes: 3700, 3701 and 3600 on, Snap to vector paths off
        let eyes: Vec<bool> = rows(&lasso, 1).iter().map(|r| r.shown).collect();
        assert_eq!(eyes, [true, true, false, true]);
        assert_eq!(names(&selecting(7)), names(&lasso));
        assert_eq!(names(&selecting(3)), ["Selection", "Anti-aliasing", "Correction"]);
        // a drawing sub tool keeps the brush's categories; the pens have none of their own
        assert_eq!(categories(&editor()), CATEGORIES.to_vec());
        assert_eq!(categories(&selecting(4)), CATEGORIES.to_vec());
        assert!(rows(&selecting(4), 0).is_empty());
    }

    #[test]
    fn tools8_interlock_set_in_the_advanced_settings_interlocks_every_press() {
        use crate::touch::{HeldKeys, ToolMode};
        let mut e = selecting(1);
        let none = HeldKeys::default();
        assert!(!crate::modkeys::interlocks(&e, ToolMode::Draw, none));
        // the row is the advanced settings' own: set through the panel as a press sets it
        assert!(crate::panels::set_property(&mut e, op::INTERLOCK, 1.0));
        assert_eq!(find(&e, op::INTERLOCK).map(|r| r.control), Some(Control::Toggle { on: true }));
        assert!(crate::modkeys::interlocks(&e, ToolMode::Draw, none));
        // its eye is the shape's list's (not turned here), and the palette doesn't show it
        assert!(!toggle_shown(&mut e, op::INTERLOCK));
        assert!(!crate::panels::property_rows(&e).iter().any(|r| r.item == op::INTERLOCK));
        // greyed rows take nothing; off again
        assert!(!crate::panels::set_property(&mut e, op::ENABLE_SNAP, 0.0));
        assert!(crate::panels::set_property(&mut e, op::INTERLOCK, 0.0));
        assert!(!crate::modkeys::interlocks(&e, ToolMode::Draw, none));
    }
}
