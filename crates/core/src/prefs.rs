//! The preferences the app works by (the Preferences dialog's pages other than the interface's):
//! each with its default as measured and the range it is kept in, read back leniently from the
//! kept settings.

use craftstudiopaint_engine::document::CopyNaming;
use serde_json::{Map, Value, json};

use crate::editor::{MAX_ZOOM_STEP, MIN_ZOOM_STEP, ROTATION_STEP, UNDO_STEPS, ZOOM_STEPS};

/// The rotate commands' step's range, degrees (ours: the field's own isn't measured).
pub const ROTATION_STEP_RANGE: (f32, f32) = (1.0, 360.0);
/// The undo levels' range (ours: the field's own isn't measured).
pub const UNDO_RANGE: (u32, u32) = (1, 999);
/// The most steps the scale list holds (ours).
pub const MAX_ZOOM_LIST: usize = 64;
/// The frame border gutters' range, pixels (ours, as the division tool's own rows).
pub const GUTTER_RANGE: (f32, f32) = (0.0, 1000.0);
/// The temporary tool switch's hold time's range, milliseconds (ours: the field's own isn't
/// measured).
pub const TOOL_HOLD_RANGE: (u32, u32) = (0, 5000);
/// The masked area's opacity's range, percent (ours: the field's own isn't measured).
pub const MASK_OPACITY_RANGE: (u32, u32) = (0, 100);
/// Tools › Options › Minimum drag distance's range and first value (measured: 1 to 10, whole
/// numbers, 3 at first).
pub const MIN_DRAG_RANGE: (u32, u32) = (1, 10);
pub const MIN_DRAG: u32 = 3;

/// Layer/Frame › copy naming's list as it shows its rows, in its order (measured: the name as two
/// quotes then what is added, the third keeps it; its words ours).
pub const COPY_NAMINGS: [&str; 3] = ["\"  \" Copy", "\"  \" 2", "Keep the name"];

/// The copy naming in the list's row `i` (the last row past the end).
pub fn copy_naming(i: usize) -> CopyNaming {
    match i {
        0 => CopyNaming::Copy,
        1 => CopyNaming::Number,
        _ => CopyNaming::Keep,
    }
}

/// The copy naming's words as the list shows them.
pub fn copy_naming_name(naming: CopyNaming) -> &'static str {
    let [copy, number, keep] = COPY_NAMINGS;
    match naming {
        CopyNaming::Copy => copy,
        CopyNaming::Number => number,
        CopyNaming::Keep => keep,
    }
}

/// The copy naming's row in the list.
pub fn copy_naming_index(naming: CopyNaming) -> usize {
    match naming {
        CopyNaming::Copy => 0,
        CopyNaming::Number => 1,
        CopyNaming::Keep => 2,
    }
}

/// File › PNG compression level: how hard a PNG export's picture is packed (the picture stays the
/// same; higher packs smaller, slower).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PngLevel {
    High,
    #[default]
    Mid,
    Low,
}

/// The PNG compression levels as the list names them, in its order (the manual's: high, mid, low;
/// the middle one shown as measured).
pub const PNG_LEVELS: [&str; 3] = ["High", "Mid (recommended)", "Low"];

impl PngLevel {
    /// The level in the list's row `i` (the last row past the end).
    pub fn from_index(i: usize) -> PngLevel {
        match i {
            0 => PngLevel::High,
            1 => PngLevel::Mid,
            _ => PngLevel::Low,
        }
    }

    /// The level's row in the list.
    pub fn index(self) -> usize {
        self as usize
    }

    /// The level's name as the list shows it.
    pub fn name(self) -> &'static str {
        let [high, mid, low] = PNG_LEVELS;
        match self {
            PngLevel::High => high,
            PngLevel::Mid => mid,
            PngLevel::Low => low,
        }
    }
}

/// Ruler/Unit › Length unit: the unit the selection dialogs' widths are shown and typed in (read:
/// px or mm, px at first).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LengthUnit {
    #[default]
    Px,
    Mm,
}

/// The length units as the list names them, in its order (read).
pub const LENGTH_UNITS: [&str; 2] = ["px", "mm"];

impl LengthUnit {
    /// The unit in the list's row `i` (the last row past the end).
    pub fn from_index(i: usize) -> LengthUnit {
        if i == 0 { LengthUnit::Px } else { LengthUnit::Mm }
    }

    /// The unit's row in the list.
    pub fn index(self) -> usize {
        self as usize
    }

    /// The unit's name as the list and the dialogs show it.
    pub fn name(self) -> &'static str {
        let [px, mm] = LENGTH_UNITS;
        match self {
            LengthUnit::Px => px,
            LengthUnit::Mm => mm,
        }
    }

    /// `v` in this unit as pixels at `dpi` dots per inch (read: px = mm x dpi / 25.4).
    pub fn to_px(self, v: f32, dpi: f32) -> f32 {
        match self {
            LengthUnit::Px => v,
            LengthUnit::Mm => v * dpi / 25.4,
        }
    }

    /// `px` pixels in this unit at `dpi` dots per inch.
    pub fn from_px(self, px: f32, dpi: f32) -> f32 {
        match self {
            LengthUnit::Px => px,
            LengthUnit::Mm => px * 25.4 / dpi.max(1.0),
        }
    }
}

/// Ruler/Unit › Text unit: the unit the text tool's sizes and reading lengths are shown and typed
/// in (read: pt or Q, pt at first; kept with the length unit). The sizes themselves stay points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextUnit {
    #[default]
    Pt,
    Q,
}

/// The text units as the list names them, in its order (read).
pub const TEXT_UNITS: [&str; 2] = ["pt", "Q"];

/// Q a point is: 72 points and 101.6 Q (quarter millimetres) an inch (read).
pub const Q_PER_PT: f32 = 101.6 / 72.0;

impl TextUnit {
    /// The unit in the list's row `i` (the last row past the end).
    pub fn from_index(i: usize) -> TextUnit {
        if i == 0 { TextUnit::Pt } else { TextUnit::Q }
    }

    /// The unit's row in the list.
    pub fn index(self) -> usize {
        self as usize
    }

    /// The unit's name as the list and the text tool's rows show it.
    pub fn name(self) -> &'static str {
        let [pt, q] = TEXT_UNITS;
        match self {
            TextUnit::Pt => pt,
            TextUnit::Q => q,
        }
    }

    /// `pt` points in this unit.
    pub fn from_pt(self, pt: f32) -> f32 {
        match self {
            TextUnit::Pt => pt,
            TextUnit::Q => pt * Q_PER_PT,
        }
    }

    /// `v` in this unit as points.
    pub fn to_pt(self, v: f32) -> f32 {
        match self {
            TextUnit::Pt => v,
            TextUnit::Q => v / Q_PER_PT,
        }
    }
}

/// Canvas › Transparency's Color 1 and Color 2 at first: the checker under clear parts, white and
/// `#CCCCCC` (read).
pub const CHECKER: [u32; 2] = [0xFF_FFFF, 0xCC_CCCC];

/// Ruler/Unit's six colours at first, `0xRRGGBB`: the snapping ruler's, the ruler's not snapping,
/// the grid's lines, the grid's divisions, the crop marks' and inner border's, the safe area's
/// (read: kept as ShowSnapColor, ShowNotSnapColor, GridLineColor, GridDivideLineColor,
/// CropFrameColor and SafeFrameColor, #8000FF, #008000, #808080, #C0C0C0, #0000FF and #00B43C when
/// none is kept; measured: the crop marks' well #000080, taken here).
pub const RULER_COLOURS: [u32; 6] = [0x80_00FF, 0x00_8000, 0x80_8080, 0xC0_C0C0, 0x00_0080, 0x00_B43C];
/// Ruler/Unit's opacity of the rulers, grid and crop marks at first, percent (read: OfAlpha 40),
/// and its range (GUESS: the field's own isn't read).
pub const RULER_OPACITY: u32 = 40;
pub const RULER_OPACITY_RANGE: (u32, u32) = (0, 100);

/// The rulers', grid's and crop marks' opacity kept in its range.
pub fn ruler_opacity(percent: u64) -> u32 {
    percent.clamp(u64::from(RULER_OPACITY_RANGE.0), u64::from(RULER_OPACITY_RANGE.1)) as u32
}

/// The preferences, as the app uses them.
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    /// Canvas › Angle › Step: how far View › Rotate Left / Right turn the canvas, degrees.
    pub rotation_step: f32,
    /// Canvas › Scale: the zoom steps of zooming in and out (screen pixels per canvas pixel),
    /// smallest first.
    pub zoom_steps: Vec<f32>,
    /// Performance › Undo levels: how many steps can be undone.
    pub undo_levels: u32,
    /// Performance › Clipboard (the tablet app's): Copy and Cut also put what they took on the
    /// system's clipboard as a picture other apps can paste (read: off at first).
    pub copy_picture: bool,
    /// File › PNG compression level.
    pub png_level: PngLevel,
    /// Layer/Frame › new layer folders start in Through (else Normal; frame border folders are
    /// made Normal either way).
    pub folders_through: bool,
    /// Command › a double click or double tap on the canvas finishes a transform (keeps it).
    pub double_press_finish: bool,
    /// Tools › Temporary tool switch: a tool's key held down at least `tool_hold_ms`
    /// milliseconds switches to its tool only while it is held (the tool before comes back when
    /// it is let go); a shorter press switches for good.
    pub tool_hold: bool,
    pub tool_hold_ms: u32,
    /// Tools › Options › Minimum drag distance: how far (screen pixels times the display's scale,
    /// across and down added) a press on the canvas goes before it drags what it took (read: the
    /// canvas tools' drag start; under a pixel nothing moves, short of the distance only a press
    /// held long enough drags).
    pub min_drag: u32,
    /// Tools › Figure: a double click or double tap (a press on the last point) finishes a line
    /// pressed out point by point (the figures' and rulers' curves, polylines and Bézier
    /// curves, polyline frames); else Enter does (or a polyline frame's first corner).
    pub double_press_shape: bool,
    /// Layer/Frame › Frame border: the gaps a division leaves, pixels, for a line nearer down and
    /// nearer across (the division tool's when its row asks for them).
    pub vertical_gutter: f32,
    pub horizontal_gutter: f32,
    /// Layer/Frame › Mask: the colour (`0xRRGGBB`) and opacity (percent) the masked area shows
    /// in, and whether making a layer mask shows its area.
    pub mask_colour: u32,
    pub mask_opacity: u32,
    pub mask_shown_on_make: bool,
    /// Layer/Frame › Layer: the opacity (percent) a new selection layer starts at (read: 50 at
    /// first; 1 to 100).
    pub selection_opacity: u32,
    /// Tools › Color: drawing or filling with the clear colour on a layer whose transparent pixels
    /// are locked paints opaque white instead (read; off as measured).
    pub transparent_white: bool,
    /// View › Print size: the screen's dots per inch as set in Display resolution settings (none
    /// until it is set there).
    pub display_dpi: Option<f32>,
    /// Layer/Frame › copy naming: how Duplicate Layer and Paste name the copy.
    pub copy_naming: CopyNaming,
    /// The tablet app's layer palette asks before Delete deletes (off once "Do not show again"
    /// is ticked in the question).
    pub ask_delete_layer: bool,
    /// The command bar as changed in Command Bar Settings: its groups of buttons, each button by its
    /// key, left to right (none: the bar as made).
    pub command_bar: Option<Vec<Vec<String>>>,
    /// The phone layout's command bar as changed in Command Bar Settings there, kept the same way (none: as
    /// made, after its way back to the start screen, which stays).
    pub phone_bar: Option<Vec<Vec<String>>>,
    /// The selection launcher as changed in Selection Launcher Settings, kept as the command bar's
    /// (none: the launcher as made).
    pub selection_launcher: Option<Vec<Vec<String>>>,
    /// The tool group palette's "Select with checkbox": each sub tool's row shows a checkbox.
    pub sub_tool_checks: bool,
    /// Modifier Key Settings: what keys held make of a press.
    pub modifier_keys: crate::modkeys::ModifierKeys,
    /// Shortcut Settings: the commands whose keys were changed.
    pub shortcuts: crate::shortcuts::KeyMap,
    /// Pen Pressure Settings: the curve every pen's pressure goes through before the brushes' own.
    pub pen_pressure: craftstudiopaint_engine::curve::Curve,
    /// Ruler/Unit › Length unit (read: px at first).
    pub length_unit: LengthUnit,
    /// Ruler/Unit › Text unit (read: pt at first).
    pub text_unit: TextUnit,
    /// Canvas › Transparency's Color 1 and Color 2, `0xRRGGBB`: the checker's squares under clear
    /// parts of the canvas and the layer thumbnails (read).
    pub checker: [u32; 2],
    /// Ruler/Unit's colours (see [`RULER_COLOURS`]) and the opacity they are drawn at, percent.
    pub ruler_colours: [u32; 6],
    pub ruler_opacity: u32,
    /// The Align/Distribute palette's settings.
    pub align: crate::editor::aligning::AlignSettings,
    /// The others, worked by their rows' numbers.
    pub more: crate::prefs_more::More,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs {
            rotation_step: ROTATION_STEP,
            zoom_steps: ZOOM_STEPS.to_vec(),
            undo_levels: UNDO_STEPS as u32,
            copy_picture: false,
            png_level: PngLevel::Mid,
            folders_through: false,
            double_press_finish: false,
            double_press_shape: true,
            tool_hold: true,
            tool_hold_ms: 500,
            min_drag: MIN_DRAG,
            vertical_gutter: 20.0,
            horizontal_gutter: 50.0,
            mask_colour: 0x00_00FF,
            mask_opacity: 30,
            mask_shown_on_make: false,
            selection_opacity: 50,
            transparent_white: false,
            display_dpi: None,
            copy_naming: CopyNaming::Copy,
            ask_delete_layer: true,
            command_bar: None,
            phone_bar: None,
            selection_launcher: None,
            sub_tool_checks: false,
            modifier_keys: crate::modkeys::ModifierKeys::default(),
            shortcuts: crate::shortcuts::KeyMap::default(),
            pen_pressure: craftstudiopaint_engine::curve::Curve::linear(),
            length_unit: LengthUnit::Px,
            text_unit: TextUnit::Pt,
            checker: CHECKER,
            ruler_colours: RULER_COLOURS,
            ruler_opacity: RULER_OPACITY,
            align: crate::editor::aligning::AlignSettings::default(),
            more: crate::prefs_more::More::default(),
        }
    }
}

/// The temporary tool switch's hold time kept in its range.
pub fn tool_hold_ms(ms: u64) -> u32 {
    ms.clamp(u64::from(TOOL_HOLD_RANGE.0), u64::from(TOOL_HOLD_RANGE.1)) as u32
}

/// Minimum drag distance kept in its range.
pub fn min_drag(n: u64) -> u32 {
    n.clamp(u64::from(MIN_DRAG_RANGE.0), u64::from(MIN_DRAG_RANGE.1)) as u32
}

/// Display resolution settings' range and its arrows' step, dots per inch (measured).
pub const DISPLAY_DPI: (f32, f32) = (50.0, 600.0);
pub const DISPLAY_DPI_STEP: f32 = 0.1;

/// A display resolution inside the range, kept to a tenth of a dot per inch (as it is shown).
pub fn display_dpi(dpi: f32) -> f32 {
    if dpi.is_finite() { ((dpi * 10.0).round() / 10.0).clamp(DISPLAY_DPI.0, DISPLAY_DPI.1) } else { DISPLAY_DPI.0 }
}

/// The screen's own dots per inch: its width in pixels over the width in millimetres it reports.
pub fn screen_dpi(width_px: f32, width_mm: f32) -> Option<f32> {
    (width_px > 0.0 && width_mm > 0.0).then(|| display_dpi(width_px * 25.4 / width_mm))
}

/// A selection layer's first opacity kept in its range (read: the preference's slider 1 to 100).
pub fn selection_opacity(percent: u64) -> u32 {
    percent.clamp(1, 100) as u32
}

/// The masked area's opacity kept in its range.
pub fn mask_opacity(percent: u64) -> u32 {
    percent.clamp(u64::from(MASK_OPACITY_RANGE.0), u64::from(MASK_OPACITY_RANGE.1)) as u32
}

/// A frame border gutter kept in its range, to hundredths as the field shows it (none if not a
/// number).
pub fn gutter(px: f32) -> Option<f32> {
    px.is_finite().then(|| (px.clamp(GUTTER_RANGE.0, GUTTER_RANGE.1) * 100.0).round() / 100.0)
}

/// A rotation step kept in its range, whole degrees as the field takes them (none if not a
/// number).
pub fn rotation_step(degrees: f32) -> Option<f32> {
    degrees.is_finite().then(|| degrees.round().clamp(ROTATION_STEP_RANGE.0, ROTATION_STEP_RANGE.1))
}

/// Undo levels kept in their range.
pub fn undo_levels(n: u64) -> u32 {
    (n.min(u64::from(u32::MAX)) as u32).clamp(UNDO_RANGE.0, UNDO_RANGE.1)
}

/// A zoom step (a scale as a fraction) kept in the zoom's range (none if not a number).
pub fn zoom_step(scale: f32) -> Option<f32> {
    (scale.is_finite() && scale > 0.0).then(|| scale.clamp(MIN_ZOOM_STEP, MAX_ZOOM_STEP))
}

/// A scale list sorted, without repeats (two within 0.01 % of each other are one), each in the
/// zoom's range, at most [`MAX_ZOOM_LIST`] long; the default list if nothing is left.
pub fn zoom_list(steps: impl IntoIterator<Item = f32>) -> Vec<f32> {
    let mut list: Vec<f32> = steps.into_iter().filter_map(zoom_step).collect();
    list.sort_by(f32::total_cmp);
    list.dedup_by(|a, b| (*a - *b).abs() <= *b * 1e-4);
    list.truncate(MAX_ZOOM_LIST);
    if list.is_empty() { ZOOM_STEPS.to_vec() } else { list }
}

/// A scale as the list shows it: a percentage with two decimals (measured: "66.67%", "3.13%").
pub fn zoom_label(scale: f32) -> String {
    format!("{:.2}%", scale * 100.0)
}

/// A percentage typed into the scale field as a scale (none if not a number).
pub fn parse_percent(text: &str) -> Option<f32> {
    crate::numbers::number_in(text, "%").and_then(|p| zoom_step(p as f32 / 100.0))
}

impl Prefs {
    /// The preferences as kept.
    pub fn to_json(&self) -> Value {
        let mut v = json!({
            "rotationStep": self.rotation_step,
            "zoomSteps": self.zoom_steps,
            "undoLevels": self.undo_levels,
            "copyPicture": self.copy_picture,
            "pngLevel": self.png_level.index(),
            "foldersThrough": self.folders_through,
            "doublePressFinish": self.double_press_finish,
            "doublePressShape": self.double_press_shape,
            "toolHold": self.tool_hold,
            "toolHoldMs": self.tool_hold_ms,
            "minDragDistance": self.min_drag,
            "verticalGutter": self.vertical_gutter,
            "horizontalGutter": self.horizontal_gutter,
            "maskColour": self.mask_colour,
            "maskOpacity": self.mask_opacity,
            "maskShownOnMake": self.mask_shown_on_make,
            "selectionLayerOpacity": self.selection_opacity,
            "transparentToWhite": self.transparent_white,
            "displayDpi": self.display_dpi,
            "copyNaming": copy_naming_index(self.copy_naming),
            "askDeleteLayer": self.ask_delete_layer,
            "commandBar": self.command_bar,
            "phoneBar": self.phone_bar,
            "selectionLauncher": self.selection_launcher,
            "subToolChecks": self.sub_tool_checks,
            "lengthUnit": self.length_unit.index(),
            "textUnit": self.text_unit.index(),
            "checkerColours": self.checker,
            "rulerColours": self.ruler_colours,
            "rulerOpacity": self.ruler_opacity,
            "align": self.align.to_json(),
        });
        if let Some(m) = v.as_object_mut() {
            self.more.keep(m);
        }
        // the modifier keys only once changed
        if let (Some(m), Some(keys)) = (v.as_object_mut(), self.modifier_keys.to_json()) {
            m.insert("modifierKeys".into(), keys);
        }
        if let (Some(m), Some(keys)) = (v.as_object_mut(), self.shortcuts.to_json()) {
            m.insert("shortcuts".into(), keys);
        }
        if let (Some(m), Some(curve)) = (v.as_object_mut(), crate::penpressure::to_json(&self.pen_pressure)) {
            m.insert("penPressure".into(), curve);
        }
        v
    }

    /// Kept preferences `v` read back: each one there and readable, kept in its range; the rest
    /// their defaults.
    pub fn from_json(v: &Value) -> Prefs {
        let mut p = Prefs::default();
        let Some(m): Option<&Map<String, Value>> = v.as_object() else { return p };
        p.more = crate::prefs_more::More::kept(m);
        if let Some(s) = m.get("rotationStep").and_then(Value::as_f64).and_then(|d| rotation_step(d as f32)) {
            p.rotation_step = s;
        }
        if let Some(list) = m.get("zoomSteps").and_then(Value::as_array) {
            p.zoom_steps = zoom_list(list.iter().filter_map(Value::as_f64).map(|z| z as f32));
        }
        if let Some(n) = m.get("undoLevels").and_then(Value::as_u64) {
            p.undo_levels = undo_levels(n);
        }
        if let Some(on) = m.get("copyPicture").and_then(Value::as_bool) {
            p.copy_picture = on;
        }
        if let Some(i) = m.get("pngLevel").and_then(Value::as_u64).filter(|i| *i < PNG_LEVELS.len() as u64) {
            p.png_level = PngLevel::from_index(i as usize);
        }
        if let Some(on) = m.get("foldersThrough").and_then(Value::as_bool) {
            p.folders_through = on;
        }
        if let Some(on) = m.get("doublePressFinish").and_then(Value::as_bool) {
            p.double_press_finish = on;
        }
        if let Some(on) = m.get("doublePressShape").and_then(Value::as_bool) {
            p.double_press_shape = on;
        }
        if let Some(on) = m.get("toolHold").and_then(Value::as_bool) {
            p.tool_hold = on;
        }
        if let Some(ms) = m.get("toolHoldMs").and_then(Value::as_u64) {
            p.tool_hold_ms = tool_hold_ms(ms);
        }
        if let Some(n) = m.get("minDragDistance").and_then(Value::as_u64) {
            p.min_drag = min_drag(n);
        }
        if let Some(g) = m.get("verticalGutter").and_then(Value::as_f64).and_then(|g| gutter(g as f32)) {
            p.vertical_gutter = g;
        }
        if let Some(g) = m.get("horizontalGutter").and_then(Value::as_f64).and_then(|g| gutter(g as f32)) {
            p.horizontal_gutter = g;
        }
        if let Some(c) = m.get("maskColour").and_then(Value::as_u64).filter(|c| *c <= 0xFF_FFFF) {
            p.mask_colour = c as u32;
        }
        if let Some(n) = m.get("maskOpacity").and_then(Value::as_u64) {
            p.mask_opacity = mask_opacity(n);
        }
        if let Some(n) = m.get("selectionLayerOpacity").and_then(Value::as_u64) {
            p.selection_opacity = selection_opacity(n);
        }
        if let Some(on) = m.get("transparentToWhite").and_then(Value::as_bool) {
            p.transparent_white = on;
        }
        if let Some(d) = m.get("displayDpi").and_then(Value::as_f64) {
            p.display_dpi = Some(display_dpi(d as f32));
        }
        if let Some(on) = m.get("askDeleteLayer").and_then(Value::as_bool) {
            p.ask_delete_layer = on;
        }
        if let Some(on) = m.get("maskShownOnMake").and_then(Value::as_bool) {
            p.mask_shown_on_make = on;
        }
        if let Some(i) = m.get("copyNaming").and_then(Value::as_u64).filter(|i| *i < COPY_NAMINGS.len() as u64) {
            p.copy_naming = copy_naming(i as usize);
        }
        // the command bar's and the selection launcher's groups: lists of keys (anything else read
        // as the bar as made)
        let bar = |name: &str| -> Option<Vec<Vec<String>>> {
            let keys = |g: &Value| -> Option<Vec<String>> {
                g.as_array()?.iter().map(|k| k.as_str().map(str::to_owned)).collect()
            };
            m.get(name).and_then(Value::as_array)?.iter().map(keys).collect()
        };
        p.command_bar = bar("commandBar");
        p.phone_bar = bar("phoneBar");
        p.selection_launcher = bar("selectionLauncher");
        if let Some(on) = m.get("subToolChecks").and_then(Value::as_bool) {
            p.sub_tool_checks = on;
        }
        if let Some(a) = m.get("align") {
            p.align = crate::editor::aligning::AlignSettings::from_json(a);
        }
        if let Some(keys) = m.get("modifierKeys") {
            p.modifier_keys = crate::modkeys::ModifierKeys::from_json(keys);
        }
        if let Some(keys) = m.get("shortcuts") {
            p.shortcuts = crate::shortcuts::KeyMap::from_json(keys);
        }
        if let Some(curve) = m.get("penPressure") {
            p.pen_pressure = crate::penpressure::from_json(curve);
        }
        if let Some(i) = m.get("lengthUnit").and_then(Value::as_u64).filter(|i| *i < LENGTH_UNITS.len() as u64) {
            p.length_unit = LengthUnit::from_index(i as usize);
        }
        if let Some(i) = m.get("textUnit").and_then(Value::as_u64).filter(|i| *i < TEXT_UNITS.len() as u64) {
            p.text_unit = TextUnit::from_index(i as usize);
        }
        if let Some(c) = m.get("rulerColours").and_then(Value::as_array) {
            for (k, v) in c.iter().take(6).enumerate() {
                if let (Some(slot), Some(v)) = (p.ruler_colours.get_mut(k), v.as_u64().filter(|v| *v <= 0xFF_FFFF)) {
                    *slot = v as u32;
                }
            }
        }
        if let Some(n) = m.get("rulerOpacity").and_then(Value::as_u64) {
            p.ruler_opacity = ruler_opacity(n);
        }
        if let Some(c) = m.get("checkerColours").and_then(Value::as_array) {
            for (k, v) in c.iter().take(2).enumerate() {
                if let (Some(slot), Some(v)) = (p.checker.get_mut(k), v.as_u64().filter(|v| *v <= 0xFF_FFFF)) {
                    *slot = v as u32;
                }
            }
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_with_checkbox_is_kept_off_at_first_and_read_back_leniently() {
        assert!(!Prefs::default().sub_tool_checks);
        let on = Prefs { sub_tool_checks: true, ..Prefs::default() };
        assert_eq!(Prefs::from_json(&on.to_json()), on);
        assert!(!Prefs::from_json(&json!({ "subToolChecks": "yes" })).sub_tool_checks);
        assert!(Prefs::from_json(&json!({ "subToolChecks": true })).sub_tool_checks);
    }

    #[test]
    fn the_command_bar_layout_is_kept_and_read_back_leniently() {
        assert_eq!(Prefs::default().command_bar, None);
        let p = Prefs {
            command_bar: Some(vec![vec!["menu".into(), "touch".into()], vec!["undo".into()]]),
            phone_bar: Some(vec![vec!["save".into(), "new".into()], vec!["undo".into()]]),
            ..Prefs::default()
        };
        assert_eq!(Prefs::from_json(&p.to_json()), p);
        assert_eq!(Prefs::from_json(&Prefs::default().to_json()).command_bar, None);
        // something else there: the bar as made
        assert_eq!(Prefs::from_json(&json!({ "commandBar": [["menu", 3]] })).command_bar, None);
        assert_eq!(Prefs::from_json(&json!({ "commandBar": "menu" })).command_bar, None);
        assert_eq!(Prefs::from_json(&json!({ "commandBar": [] })).command_bar, Some(Vec::new()));
    }

    #[test]
    fn the_selection_launchers_layout_is_kept_apart_from_the_command_bars() {
        assert_eq!(Prefs::default().selection_launcher, None);
        let p = Prefs {
            selection_launcher: Some(vec![vec!["deselect".into(), "crop".into()], vec!["launcherSettings".into()]]),
            ..Prefs::default()
        };
        let back = Prefs::from_json(&p.to_json());
        assert_eq!(back, p);
        assert_eq!(back.command_bar, None, "the command bar as made");
        let json = json!({ "selectionLauncher": [["deselect", false]], "commandBar": [["undo"]] });
        let read = Prefs::from_json(&json);
        assert_eq!(read.selection_launcher, None, "something else there: the launcher as made");
        assert_eq!(read.command_bar, Some(vec![vec!["undo".to_owned()]]));
    }

    #[test]
    fn a_selection_layers_opacity_and_the_clear_colour_as_white_are_kept() {
        // read: 50 at first, its slider 1 to 100; the clear colour as white off as measured
        let p = Prefs::default();
        assert_eq!((p.selection_opacity, p.transparent_white), (50, false));
        let set = Prefs { selection_opacity: 35, transparent_white: true, ..Prefs::default() };
        let back = Prefs::from_json(&set.to_json());
        assert_eq!((back.selection_opacity, back.transparent_white), (35, true));
        let odd = Prefs::from_json(&json!({ "selectionLayerOpacity": 0, "transparentToWhite": 1 }));
        assert_eq!((odd.selection_opacity, odd.transparent_white), (1, false));
        assert_eq!(Prefs::from_json(&json!({ "selectionLayerOpacity": 400 })).selection_opacity, 100);
    }

    #[test]
    fn the_defaults_are_the_measured_ones() {
        let p = Prefs::default();
        assert_eq!(p.rotation_step, 5.0);
        assert_eq!(p.undo_levels, 200);
        assert!(!p.copy_picture);
        assert_eq!(p.png_level.name(), "Mid (recommended)");
        assert!(!p.folders_through);
        assert!(!p.double_press_finish);
        assert!(p.double_press_shape);
        assert_eq!((p.tool_hold, p.tool_hold_ms), (true, 500));
        assert_eq!((p.vertical_gutter, p.horizontal_gutter), (20.0, 50.0));
        assert_eq!((p.mask_colour, p.mask_opacity, p.mask_shown_on_make), (0x0000FF, 30, false));
        assert_eq!((p.copy_naming, COPY_NAMINGS[0]), (CopyNaming::Copy, "\"  \" Copy"));
        assert_eq!((p.text_unit, p.checker), (TextUnit::Pt, [0xFFFFFF, 0xCCCCCC]));
        let shown: Vec<String> = p.zoom_steps.iter().rev().map(|z| zoom_label(*z)).collect();
        assert_eq!(shown.first().map(String::as_str), Some("3200.00%"));
        assert_eq!(shown.get(7).map(String::as_str), Some("66.67%"));
        assert_eq!(shown.last().map(String::as_str), Some("0.78%"));
        assert_eq!(shown.len(), 16);
    }

    #[test]
    fn the_rulers_colours_and_opacity_are_read_ones_at_first_and_kept_leniently() {
        // read: #8000FF, #008000, #808080, #C0C0C0, the crop marks' (measured #000080), #00B43C, 40 %
        let p = Prefs::default();
        assert_eq!(p.ruler_colours, [0x8000FF, 0x008000, 0x808080, 0xC0C0C0, 0x000080, 0x00B43C]);
        assert_eq!(p.ruler_opacity, 40);
        let odd = Prefs::from_json(&json!({ "rulerColours": [0x123456, "x", 0x1_000000], "rulerOpacity": 500 }));
        assert_eq!(odd.ruler_colours[..3], [0x123456, 0x008000, 0x808080]);
        assert_eq!(odd.ruler_opacity, 100);
    }

    #[test]
    fn minimum_drag_distance_is_3_at_first_and_kept_from_1_to_10() {
        // measured: 3 at first, 1 to 10, whole numbers
        assert_eq!(Prefs::default().min_drag, 3);
        assert_eq!(Prefs::from_json(&json!({ "minDragDistance": 0 })).min_drag, 1);
        assert_eq!(Prefs::from_json(&json!({ "minDragDistance": 99 })).min_drag, 10);
        assert_eq!(Prefs::from_json(&json!({ "minDragDistance": 6.5 })).min_drag, 3);
        assert_eq!(Prefs::from_json(&json!({ "minDragDistance": 6 })).min_drag, 6);
    }

    #[test]
    fn kept_preferences_come_back_and_bad_ones_keep_their_defaults() {
        let p = Prefs {
            rotation_step: 15.0,
            zoom_steps: vec![0.5, 1.0, 3.0],
            undo_levels: 40,
            copy_picture: true,
            png_level: PngLevel::High,
            folders_through: true,
            double_press_finish: true,
            double_press_shape: false,
            tool_hold: false,
            tool_hold_ms: 1200,
            min_drag: 7,
            vertical_gutter: 12.5,
            horizontal_gutter: 0.0,
            mask_colour: 0xFF8000,
            mask_opacity: 0,
            mask_shown_on_make: true,
            selection_opacity: 35,
            transparent_white: true,
            copy_naming: CopyNaming::Number,
            display_dpi: Some(198.2),
            ask_delete_layer: false,
            command_bar: Some(vec![vec!["undo".into(), "redo".into()]]),
            phone_bar: Some(vec![vec!["save".into()]]),
            selection_launcher: Some(vec![vec!["crop".into()]]),
            sub_tool_checks: true,
            modifier_keys: crate::modkeys::ModifierKeys::default(),
            shortcuts: crate::shortcuts::KeyMap::from_json(&json!({ "menu:Undo": ["F5", "Ctrl+Z"], "tool:Pen": [] })),
            pen_pressure: craftstudiopaint_engine::curve::Curve::new(&[(0.0, 0.0), (0.5, 0.75), (1.0, 1.0)]),
            length_unit: LengthUnit::Mm,
            text_unit: TextUnit::Q,
            checker: [0x102030, 0xA0B0C0],
            ruler_colours: [1, 2, 3, 4, 5, 0xFF_FFFF],
            ruler_opacity: 0,
            align: crate::editor::aligning::AlignSettings {
                base: crate::editor::aligning::AlignBase::Canvas,
                text_pixels: false,
                paths: true,
            },
            more: crate::prefs_more::More { size_ring: false, undo_gap_ms: 300, ..Default::default() },
        };
        assert_eq!(Prefs::from_json(&p.to_json()), p);
        let keep = Prefs { copy_naming: CopyNaming::Keep, ..Prefs::default() };
        assert_eq!(Prefs::from_json(&keep.to_json()), keep);
        let low = Prefs { png_level: PngLevel::Low, ..Prefs::default() };
        assert_eq!(Prefs::from_json(&low.to_json()).png_level, PngLevel::Low);
        assert_eq!(Prefs::from_json(&json!({ "pngLevel": 7 })).png_level, PngLevel::Mid);
        // out of range kept in it, unreadable ones left at their defaults
        let odd = json!({ "rotationStep": 9000.4, "zoomSteps": [1.0, 1.0, -3.0, 500.0, "x"], "undoLevels": 0 });
        let q = Prefs::from_json(&odd);
        assert_eq!((q.rotation_step, q.undo_levels), (360.0, 1));
        assert_eq!(Prefs::from_json(&json!({ "undoLevels": 5000 })).undo_levels, 999);
        assert_eq!(q.zoom_steps, vec![1.0, MAX_ZOOM_STEP]);
        assert_eq!(Prefs::from_json(&json!({ "zoomSteps": [] })).zoom_steps, ZOOM_STEPS.to_vec());
        assert_eq!(Prefs::from_json(&json!("nothing")), Prefs::default());
        let g = Prefs::from_json(&json!({ "verticalGutter": 5000.0, "horizontalGutter": -3.0 }));
        assert_eq!((g.vertical_gutter, g.horizontal_gutter), (1000.0, 0.0));
        let m = Prefs::from_json(&json!({ "maskColour": 0x1_000000, "maskOpacity": 400 }));
        assert_eq!((m.mask_colour, m.mask_opacity), (0x0000FF, 100));
        assert_eq!(Prefs::from_json(&json!({ "copyNaming": 9 })).copy_naming, CopyNaming::Copy);
        assert_eq!(Prefs::from_json(&json!({ "lengthUnit": 5 })).length_unit, LengthUnit::Px);
        assert_eq!(Prefs::from_json(&json!({ "textUnit": 2 })).text_unit, TextUnit::Pt);
        let c = Prefs::from_json(&json!({ "checkerColours": [0x1_000000, 0x123456, 7] })).checker;
        assert_eq!(c, [0xFFFFFF, 0x123456]);
        // read: 1 pt is 101.6 / 72 Q (25.4 / 72 mm, a Q a quarter millimetre)
        assert!((TextUnit::Q.from_pt(72.0) - 101.6).abs() < 1e-3 && (TextUnit::Q.to_pt(101.6) - 72.0).abs() < 1e-3);
        let (px, mm) = (LengthUnit::Mm.to_px(25.4, 350.0), LengthUnit::Mm.from_px(350.0, 350.0));
        assert!((px - 350.0).abs() < 1e-3 && (mm - 25.4).abs() < 1e-4, "{px} {mm}");
        assert_eq!(Prefs::from_json(&json!({ "toolHoldMs": 99_999 })).tool_hold_ms, 5000);
    }

    #[test]
    fn typed_scales_and_steps_are_read_and_kept_in_range() {
        assert_eq!(parse_percent(" 250 % "), Some(2.5));
        assert_eq!(parse_percent("0.0001"), Some(MIN_ZOOM_STEP));
        assert_eq!(parse_percent("abc"), None);
        assert_eq!(parse_percent("-5"), None);
        assert_eq!(rotation_step(7.6), Some(8.0));
        assert_eq!(rotation_step(0.0), Some(1.0));
        assert_eq!(rotation_step(f32::NAN), None);
        assert_eq!(gutter(20.004), Some(20.0));
        assert_eq!(gutter(f32::NAN), None);
    }
}
