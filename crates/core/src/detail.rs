//! The advanced tool settings: every setting of the sub tool in hand, category by category, each
//! row with whether the tool settings palette shows it (its eye).
//!
//! The rows the tool settings palette already knew keep their item numbers (the ones the sub
//! tools' shown lists hold); the rest have numbers of our own from 8000 up.

use craftstudiopaint_engine::subtool::{
    BrushSettings, ColourMixing, DualMode, Flip, InOutKind, Length, Quality, Spray, StrokeSettings, Texture, ToolKind,
    item as shown, target,
};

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
    pub const SCALE: u32 = 8072;
    pub const ROTATION: u32 = 8073;
    pub const BRIGHTNESS: u32 = 8074;
    pub const CONTRAST: u32 = 8075;
    pub const PER_PLOT: u32 = 8076;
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
    pub const DUAL_SCALE: u32 = 8132;
    pub const DUAL_ROTATION: u32 = 8133;
    pub const DUAL_BRIGHTNESS: u32 = 8134;
    pub const DUAL_CONTRAST: u32 = 8135;
    pub const DUAL_PER_PLOT: u32 = 8136;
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
        p(shown::TEXTURE_MODE),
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
        p(shown::DUAL_TEXTURE_MODE),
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

/// The item a row's eye puts in the shown list (the palette's own form of the same setting).
pub fn shown_item(id: u32) -> u32 {
    match id {
        WATER_EDGE => shown::WATER_EDGE,
        POST => shown::POST_CORRECTION,
        MAGNET => shown::VECTOR_MAGNET,
        MIXING => shown::MIXING,
        other => other,
    }
}

/// Whether the drawing sub tool in hand's settings are being shown (not a tool laying no strokes,
/// not a transform under way).
fn drawing(e: &Editor) -> bool {
    e.tools().op().is_none() && !e.transforming()
}

/// Category `c`'s rows for the sub tool in hand (none for a tool laying no strokes).
pub fn rows(e: &Editor, c: usize) -> Vec<DetailRow> {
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

/// Row `id` of any category, if the sub tool in hand is a drawing one.
pub fn find(e: &Editor, id: u32) -> Option<PropertyRow> {
    if !drawing(e) || !all_items().any(|i| i == id) {
        return None;
    }
    row(id, e.settings(), &e.tools().sub_tool().initial)
}

/// The category holding item `id`.
pub fn category_of(id: u32) -> Option<usize> {
    LAYOUT.iter().position(|l| l.iter().any(|p| p.0 == id))
}

fn slider(min: f32, max: f32, step: f32, value: f32) -> Control {
    Control::Slider { min, max, step, value: value.clamp(min, max), unit: String::new(), log: false }
}

fn list(options: &[&str], selected: usize) -> Control {
    Control::Choice { options: options.iter().map(|o| (*o).to_owned()).collect(), selected: selected as u32 }
}

fn toggle(on: bool) -> Control {
    Control::Toggle { on }
}

fn new_row(id: u32, label: &str, control: Control) -> PropertyRow {
    PropertyRow { item: id, label: label.to_owned(), control, check: None, enabled: true }
}

const FLIP_NAMES: [&str; 4] = ["None", "Flip", "Random", "Flip on reversed strokes"];
const MIXING_NAMES: [&str; 3] = ["Blend", "Running color", "Smear"];
const MIXING_MODE_NAMES: [&str; 2] = ["Standard", "Perceptual"];
const BRIGHTNESS_NAMES: [&str; 5] = ["None", "Low", "Medium", "High", "Highest"];
const QUALITY_NAMES: [&str; 4] =
    ["High quality (default)", "Medium quality (faster)", "Low quality (fastest)", "Automatic"];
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
            new_row(id, &n("Interval"), slider(0.1, 300.0, 0.1, st.interval)),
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
        SCALE | DUAL_SCALE => new_row(id, &n("Scale ratio"), slider(1.0, 1000.0, 1.0, t.scale)),
        ROTATION | DUAL_ROTATION => new_row(id, &n("Rotation angle"), slider(0.0, 360.0, 1.0, t.rotation)),
        BRIGHTNESS | DUAL_BRIGHTNESS => new_row(id, &n("Brightness"), slider(-100.0, 100.0, 1.0, t.brightness)),
        CONTRAST | DUAL_CONTRAST => new_row(id, &n("Contrast"), slider(-100.0, 100.0, 1.0, t.contrast)),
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
        QUALITY => new_row(id, "Speed and Quality", list(&QUALITY_NAMES, s.quality.code() as usize)),
        PRESETS => grey(new_row(id, "Current brush shape", list(&["(none)"], 0)), false),
        TIP_SHAPE => new_row(
            id,
            "Tip shape",
            Control::Choice {
                options: tip_names(!initial.tip.pictures.is_empty()),
                selected: u32::from(!s.tip.pictures.is_empty()),
            },
        ),
        shown::HARDNESS => grey(panels::palette_row(id, s)?, s.tip.pictures.is_empty()),
        shown::THICKNESS | shown::THICKNESS_DIRECTION | shown::ANGLE | shown::FLOW => panels::palette_row(id, s)?,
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
        shown::TEXTURE_DENSITY | shown::TEXTURE_MODE => grey(panels::palette_row(id, s)?, s.texture.paper.is_some()),
        INVERT | EMPHASIZE | SCALE | ROTATION | BRIGHTNESS | CONTRAST | PER_PLOT => {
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
        DUAL_THICKNESS => grey(new_row(id, "2-Thickness", slider(1.0, 200.0, 1.0, s.dual.tip.thickness)), dual),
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
        shown::DUAL_TEXTURE_DENSITY | shown::DUAL_TEXTURE_MODE => {
            grey(panels::palette_row(id, s)?, dual && s.dual.texture.paper.is_some())
        }
        DUAL_INVERT | DUAL_EMPHASIZE | DUAL_SCALE | DUAL_ROTATION | DUAL_BRIGHTNESS | DUAL_CONTRAST | DUAL_PER_PLOT => {
            grey(texture_rows(id, &s.dual.texture, true)?, dual)
        }
        WATER_EDGE => {
            let mut r = new_row(id, "Watercolor edge", slider(0.1, 100.0, 0.1, s.water_edge.width.pixels()));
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
            let control = if percent { slider(0.1, 100.0, 0.1, v) } else { slider(1.0, 5000.0, 1.0, v) };
            let mut r = with_check(new_row(id, "Starting", control), s.start_end.start);
            if s.start_end.kind == InOutKind::Fade {
                r.enabled = s.start_end.start;
            }
            r
        }
        END => {
            let percent = s.start_end.kind == InOutKind::Percent;
            let v = if percent { s.start_end.end_percent } else { s.start_end.end_length.pixels() };
            let control = if percent { slider(0.1, 100.0, 0.1, v) } else { slider(1.0, 5000.0, 1.0, v) };
            let mut r = with_check(new_row(id, "Ending", control), s.start_end.end);
            if s.start_end.kind == InOutKind::Fade {
                r.check = Some(false);
                r.enabled = false;
            }
            r
        }
        BY_SPEED => new_row(id, "Starting and ending by speed", toggle(s.start_end.by_speed)),
        // anti-overflow: shown as measured, not something our brushes do yet
        REFER_LAYER => grey(new_row(id, "Do not cross lines of reference layer", toggle(false)), false),
        VECTOR_PATH => grey(new_row(id, "Fill up to vector path", toggle(false)), false),
        TOLERANCE => grey(new_row(id, "Tolerance", slider(0.0, 100.0, 1.0, 0.0)), false),
        AREA_SCALING => grey(with_check(new_row(id, "Area scaling", slider(0.0, 100.0, 0.1, 10.0)), false), false),
        SCALING_MODE => grey(new_row(id, "Scaling mode", list(&SCALING_NAMES, 2)), false),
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
        QUALITY => s.quality = Quality::from_code(index.min(3) as i32),
        TIP_SHAPE => s.tip.pictures = if index == 1 { initial_tip } else { Vec::new() },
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
        DUAL_THICKNESS => s.dual.tip.thickness = unit(value, 1.0, 200.0),
        DUAL_DIRECTION => s.dual.tip.vertical = on,
        DUAL_ANGLE => s.dual.tip.direction.angle = unit(value, 0.0, 360.0),
        DUAL_FLIP_H => s.dual.tip.flip_horizontal = flip(index),
        DUAL_FLIP_V => s.dual.tip.flip_vertical = flip(index),
        DUAL_ADJUST_FLOW => s.dual.tip.adjust_flow_by_gap = on,
        DUAL_SPRAY_LINK => s.dual.spray.size_linked = on,
        DUAL_GAP => s.dual.stroke.gap = craftstudiopaint_engine::subtool::Gap::from_code(index as i32),
        DUAL_INTERVAL => s.dual.stroke.interval = unit(value, 0.1, 300.0),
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
        _ => return false,
    }
    true
}

/// Turns row `id`'s checkbox on or off (colour mixing, the watercolour edge, post correction, the
/// vector magnet, starting, ending).
pub fn set_check(e: &mut Editor, id: u32, on: bool) -> bool {
    if !drawing(e) || !matches!(id, MIXING | WATER_EDGE | POST | MAGNET | START | END) {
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
        _ => s.start_end.end = on,
    }
    true
}

/// Turns row `id`'s eye over: the tool settings palette shows it or stops showing it, in the
/// advanced settings' order among the rows it shows.
pub fn toggle_shown(e: &mut Editor, id: u32) -> bool {
    if find(e, id).is_none() {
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
}
