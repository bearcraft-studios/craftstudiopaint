//! Modifier Key Settings: what keys held down make of a press on the canvas.
//!
//! - **Two kinds of setting.** The general settings hold for every tool (Space moves the view and
//!   its combinations zoom and turn it, Ctrl + Shift picks a layer). A tool's own settings come
//!   first; a combination it has none for takes the general one.
//! - **A tool's settings are by its kind,** not by its name: how it takes the pointer (its input
//!   process), what it makes (its output process) and, for a few, what it works over (a third
//!   code). Every sub tool of a kind shares them.
//! - **What a combination can do:** nothing, another tool for as long as the keys are held (the
//!   view tools, the eyedropper, the layer picker, the object tool), one of the tool's own extras
//!   (a straight line, adding to or taking from a selection, ...) or a drag that changes the brush
//!   size.
//! - **The defaults** are the reference's shipped defaults, taken from its plain defaults file: 84
//!   settings, the general one first, every combination and its process as stored (the processes'
//!   numbers are the file's). The pointer buttons' and the wheel's entries are kept as read.

use craftstudiopaint_engine::optools::{FillKind, OpSettings, SelectShape};
use craftstudiopaint_engine::subtool::ToolKind;
use craftstudiopaint_engine::tools::SubTool;
use serde_json::{Value, json};

use crate::editor::Editor;
use crate::touch::{HeldKeys, ToolMode};

/// The keys' bits in a combination (as the defaults file numbers them).
pub const SHIFT: u32 = 1;
pub const CTRL: u32 = 2;
pub const ALT: u32 = 4;
pub const SPACE: u32 = 8;
/// The pointer's own inputs the general settings name (kept as read; no input of ours reaches
/// them yet). GUESS from the general setting's tools (what each bit is isn't
/// known): a mouse's right button takes the eyedropper, its middle button the hand, its wheel
/// zooms (with Shift: turns), a pen's eraser end the eraser.
pub const RIGHT_BUTTON: u32 = 0x100;
pub const MIDDLE_BUTTON: u32 = 0x4000;
pub const WHEEL: u32 = 0x1000;
pub const PEN_ERASER: u32 = 0x2000;

/// The four keys' fifteen combinations, as the dialog lists them (ours: one key, then two, three
/// and four, each in the columns' order Ctrl, Shift, Alt, Space; the reference's order not measured).
pub const COMBINATIONS: [u32; 15] = [
    CTRL,
    SHIFT,
    ALT,
    SPACE,
    CTRL | SHIFT,
    CTRL | ALT,
    CTRL | SPACE,
    SHIFT | ALT,
    SHIFT | SPACE,
    ALT | SPACE,
    CTRL | SHIFT | ALT,
    CTRL | SHIFT | SPACE,
    CTRL | ALT | SPACE,
    SHIFT | ALT | SPACE,
    CTRL | SHIFT | ALT | SPACE,
];

/// A tool taken for as long as the keys are held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TempTool {
    Hand,
    Rotate,
    ZoomIn,
    ZoomOut,
    Eyedropper,
    SelectLayer,
    Object,
    Eraser,
}

impl TempTool {
    /// The tools a combination can take, in the dialog's list's order (ours).
    pub const ALL: [TempTool; 8] = [
        TempTool::Hand,
        TempTool::Rotate,
        TempTool::ZoomIn,
        TempTool::ZoomOut,
        TempTool::Eyedropper,
        TempTool::SelectLayer,
        TempTool::Object,
        TempTool::Eraser,
    ];

    /// Its name (the default sub tool's).
    pub fn name(self) -> &'static str {
        match self {
            TempTool::Hand => "Hand",
            TempTool::Rotate => "Rotate",
            TempTool::ZoomIn => "Zoom In",
            TempTool::ZoomOut => "Zoom Out",
            TempTool::Eyedropper => "Eyedropper",
            TempTool::SelectLayer => "Select layer",
            TempTool::Object => "Object",
            TempTool::Eraser => "Eraser",
        }
    }

    fn index(self) -> u32 {
        TempTool::ALL.iter().position(|t| *t == self).unwrap_or(0) as u32
    }
}

/// What a combination does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Process {
    /// Nothing: the press is the tool's as without the keys.
    None,
    /// One of the tool's own extras, numbered as the defaults file numbers them (see
    /// [`aux_name`]).
    Aux(u16),
    /// Another tool while the keys are held.
    Tool(TempTool),
    /// The view moved (the wheel's): 1 zooms in turned up and out turned down, 2 turns the canvas.
    View(u8),
    /// A drag changes the brush size.
    BrushSize,
    /// Kept as read: the pointer buttons' own processes (the file's type and value).
    Other(u32, u32),
}

/// The file's process types: an extra, a tool, the view, the brush size.
const TYPE_AUX: u32 = 1;
const TYPE_TOOL: u32 = 2;
const TYPE_VIEW: u32 = 4;
const TYPE_SIZE: u32 = 64;

impl Process {
    /// As kept: the file's type and value (a tool by its place in [`TempTool::ALL`]).
    fn code(self) -> (u32, u32) {
        match self {
            Process::None => (0, 0),
            Process::Aux(v) => (TYPE_AUX, u32::from(v)),
            Process::Tool(t) => (TYPE_TOOL, t.index()),
            Process::View(v) => (TYPE_VIEW, u32::from(v)),
            Process::BrushSize => (TYPE_SIZE, 0),
            Process::Other(t, v) => (t, v),
        }
    }

    fn from_code(t: u32, v: u32) -> Option<Process> {
        Some(match t {
            0 => Process::None,
            TYPE_AUX => Process::Aux(u16::try_from(v).ok()?),
            TYPE_TOOL => Process::Tool(*TempTool::ALL.get(v as usize)?),
            TYPE_VIEW => Process::View(u8::try_from(v).ok()?),
            TYPE_SIZE => Process::BrushSize,
            _ => Process::Other(t, v),
        })
    }

    /// Its name in the dialog.
    pub fn name(self) -> &'static str {
        match self {
            Process::None => "None",
            Process::Aux(v) => aux_name(v),
            Process::Tool(t) => t.name(),
            Process::View(v) => view_name(v),
            Process::Other(..) => "Other process",
            Process::BrushSize => "Change brush size",
        }
    }
}

/// A tool extra's name, by the number the defaults file gives it (each number's name as the
/// reference names it; an unknown number is "Other process").
pub fn aux_name(v: u16) -> &'static str {
    match v {
        1 => "Switch scaling up and down",
        100 => "Straight line",
        110 => "Specify reference point",
        200 | 318 | 1000 => "Add to selection",
        201 => "Remove from selection",
        202 => "Select from selection",
        210 => "Start from center",
        310 => "Interlock selection and image",
        319 => "Toggle selection",
        320 | 1001 => "Toggle selection (add to selection by dragging)",
        321 => "Deselect",
        330 => "Keep original image",
        400 => "Switch referring multiple layers",
        500 => "Move control points",
        501 => "Add control point",
        502 => "Delete control point",
        503 => "Switch corner",
        504 => "Adjust line width",
        505 => "Adjust opacity",
        506 => "Split line",
        700 => "Add vanishing point",
        701 => "Delete vanishing point",
        702 => "Add guide line",
        703 => "Delete guide line",
        704 => "Fix vanishing point",
        705 => "Infinitize",
        800 => "Switch moving/rotating",
        801 => "Switch center point motion by clicking",
        810 => "Switch frame step",
        811 => "Switch previous/next",
        900 => "Flip liquify mode",
        _ => "Other process",
    }
}

/// A view action's name (the wheel's), by its number in the defaults file (read as the extras').
pub fn view_name(v: u8) -> &'static str {
    match v {
        1 => "Zoom in by up and zoom out by down",
        2 => "Rotate",
        3 => "Scroll vertically",
        4 => "Scroll horizontally",
        5 => "Zoom Out by up and zoom in by down",
        6 => "Scale up one size in the upper side/Scale down one size in the lower side",
        7 => "Scale down one size in the upper side/Scale up one size in the lower side",
        _ => "Other process",
    }
}

/// A tool's kind: its input process, output process and third code (the defaults file's numbers).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Kind {
    pub input: u16,
    pub output: u16,
    pub range: u16,
}

const fn kind(input: u16, output: u16, range: u16) -> Kind {
    Kind { input, output, range }
}

/// The combinations a setting holds, each with what it does.
pub type Entries = Vec<(u32, Process)>;

/// Every modifier key setting.
#[derive(Clone, Debug, PartialEq)]
pub struct ModifierKeys {
    /// The general settings.
    pub common: Entries,
    /// The tools' own, by kind.
    pub tools: Vec<(Kind, Entries)>,
}

impl Default for ModifierKeys {
    fn default() -> ModifierKeys {
        ModifierKeys { common: COMMON.to_vec(), tools: TOOLS.iter().map(|(k, e)| (*k, e.to_vec())).collect() }
    }
}

const EYE: (u32, Process) = (ALT, Process::Tool(TempTool::Eyedropper));
const OBJECT: (u32, Process) = (CTRL, Process::Tool(TempTool::Object));
const SIZE: (u32, Process) = (CTRL | ALT, Process::BrushSize);
const STRAIGHT: (u32, Process) = (SHIFT, Process::Aux(100));
const REFER: (u32, Process) = (SHIFT, Process::Aux(400));

/// The general settings (the defaults file's first).
const COMMON: [(u32, Process); 12] = [
    (SPACE, Process::Tool(TempTool::Hand)),
    (CTRL | SPACE, Process::Tool(TempTool::ZoomIn)),
    (ALT | SPACE, Process::Tool(TempTool::ZoomOut)),
    (SHIFT | SPACE, Process::Tool(TempTool::Rotate)),
    (PEN_ERASER, Process::Tool(TempTool::Eraser)),
    (0x10000, Process::Tool(TempTool::Eraser)),
    (MIDDLE_BUTTON, Process::Tool(TempTool::Hand)),
    (CTRL | SHIFT, Process::Tool(TempTool::SelectLayer)),
    (RIGHT_BUTTON, Process::Tool(TempTool::Eyedropper)),
    (0x8000, Process::Tool(TempTool::Eyedropper)),
    (WHEEL, Process::View(1)),
    (SHIFT | WHEEL, Process::View(2)),
];

/// The drawing tools' (brush, pen and eraser kinds).
const DRAW: &[(u32, Process)] = &[EYE, OBJECT, STRAIGHT, SIZE];
/// The selection tools' (and those making a selection).
const SELECT: &[(u32, Process)] = &[
    (SHIFT, Process::Aux(200)),
    (ALT, Process::Aux(201)),
    (SHIFT | ALT, Process::Aux(202)),
    (CTRL, Process::Aux(310)),
];
const SELECT_SIZE: &[(u32, Process)] = &[
    (SHIFT, Process::Aux(200)),
    (ALT, Process::Aux(201)),
    (SHIFT | ALT, Process::Aux(202)),
    (CTRL, Process::Aux(310)),
    SIZE,
];
const EYE_OBJECT: &[(u32, Process)] = &[EYE, OBJECT];
const EYE_OBJECT_SIZE: &[(u32, Process)] = &[EYE, OBJECT, SIZE];
const EYE_OBJECT_REFER: &[(u32, Process)] = &[EYE, OBJECT, REFER];
const EYE_OBJECT_SIZE_REFER: &[(u32, Process)] = &[EYE, OBJECT, SIZE, REFER];
const OBJECT_ONLY: &[(u32, Process)] = &[OBJECT];
const OBJECT_SIZE: &[(u32, Process)] = &[OBJECT, SIZE];
const PICK_LAYERS: &[(u32, Process)] = &[(SHIFT, Process::Aux(320)), (ALT, Process::Aux(321))];

/// The tools' own (the defaults file's other 83, in its order).
const TOOLS: [(Kind, &[(u32, Process)]); 83] = [
    (kind(1, 1, 0), &[(ALT, Process::Aux(1))]),
    (kind(10, 10, 0), DRAW),
    (kind(11, 11, 0), DRAW),
    (kind(12, 12, 0), DRAW),
    (kind(13, 13, 0), &[OBJECT, STRAIGHT, (ALT, Process::Aux(110)), SIZE]),
    (kind(14, 14, 0), &[EYE, OBJECT, STRAIGHT]),
    (kind(30, 30, 0), EYE_OBJECT_SIZE),
    (kind(31, 31, 0), EYE_OBJECT),
    (kind(32, 32, 0), EYE_OBJECT_SIZE),
    (kind(33, 33, 0), EYE_OBJECT_SIZE),
    (kind(30, 20, 0), SELECT),
    (kind(30, 20, 51), SELECT),
    (kind(30, 20, 53), SELECT),
    (kind(31, 20, 0), SELECT),
    (kind(31, 20, 51), SELECT),
    (kind(31, 20, 53), SELECT),
    (kind(32, 20, 0), SELECT_SIZE),
    (kind(32, 20, 51), SELECT_SIZE),
    (kind(32, 20, 53), SELECT_SIZE),
    (kind(33, 20, 0), SELECT),
    (kind(33, 20, 51), SELECT),
    (kind(33, 20, 53), SELECT),
    (kind(10, 20, 0), SELECT_SIZE),
    (kind(10, 20, 51), SELECT_SIZE),
    (kind(10, 20, 53), SELECT_SIZE),
    // the auto select tools' (Ctrl twice: the first counts)
    (
        kind(50, 20, 0),
        &[
            (SHIFT, Process::Aux(200)),
            (ALT, Process::Aux(201)),
            (SHIFT | ALT, Process::Aux(202)),
            (CTRL, Process::Aux(310)),
            (CTRL, Process::Aux(400)),
        ],
    ),
    (kind(50, 50, 0), EYE_OBJECT_REFER),
    (kind(30, 51, 51), EYE_OBJECT_REFER),
    (kind(31, 51, 51), EYE_OBJECT_REFER),
    (kind(33, 51, 51), EYE_OBJECT_REFER),
    (kind(32, 51, 51), EYE_OBJECT_REFER),
    (kind(10, 51, 51), EYE_OBJECT_SIZE_REFER),
    (kind(30, 53, 53), EYE_OBJECT_REFER),
    (kind(31, 53, 53), EYE_OBJECT_REFER),
    (kind(33, 53, 53), EYE_OBJECT_REFER),
    (kind(32, 53, 53), EYE_OBJECT_REFER),
    (kind(10, 53, 53), EYE_OBJECT_SIZE_REFER),
    (kind(52, 52, 0), EYE_OBJECT),
    (kind(40, 40, 0), &[(ALT, Process::Aux(330))]),
    (kind(45, 45, 0), &[EYE, (SHIFT, Process::Aux(320)), (RIGHT_BUTTON, Process::Other(0x10000, 0))]),
    (kind(34, 42, 0), PICK_LAYERS),
    (kind(31, 42, 0), PICK_LAYERS),
    (kind(33, 42, 0), PICK_LAYERS),
    (kind(70, 70, 0), &[EYE, OBJECT, (MIDDLE_BUTTON, Process::Other(0x20000, 0)), (SHIFT, Process::Aux(1001))]),
    (kind(30, 60, 0), EYE_OBJECT_SIZE),
    (kind(31, 60, 0), EYE_OBJECT_SIZE),
    (kind(33, 60, 0), EYE_OBJECT_SIZE),
    (kind(10, 60, 0), EYE_OBJECT_SIZE),
    (kind(30, 61, 0), EYE_OBJECT_SIZE),
    (kind(33, 61, 0), EYE_OBJECT_SIZE),
    (kind(10, 61, 0), EYE_OBJECT_SIZE),
    (kind(62, 62, 0), OBJECT_ONLY),
    (
        kind(80, 80, 0),
        &[OBJECT, (SHIFT, Process::Aux(501)), (ALT, Process::Aux(502)), (SHIFT | ALT, Process::Aux(503))],
    ),
    (kind(34, 81, 0), OBJECT_ONLY),
    (kind(31, 81, 0), OBJECT_ONLY),
    (kind(33, 81, 0), OBJECT_ONLY),
    (kind(10, 81, 0), OBJECT_SIZE),
    (kind(82, 82, 0), OBJECT_SIZE),
    (kind(85, 85, 0), OBJECT_ONLY),
    (kind(34, 83, 0), OBJECT_ONLY),
    (kind(31, 83, 0), OBJECT_ONLY),
    (kind(33, 83, 0), OBJECT_ONLY),
    (kind(10, 83, 0), OBJECT_SIZE),
    (kind(84, 84, 0), OBJECT_SIZE),
    (kind(30, 90, 0), OBJECT_ONLY),
    (kind(33, 90, 0), OBJECT_ONLY),
    (kind(32, 90, 0), OBJECT_ONLY),
    (kind(31, 90, 0), OBJECT_ONLY),
    (kind(10, 90, 0), &[OBJECT, STRAIGHT]),
    (kind(91, 91, 0), OBJECT_ONLY),
    (kind(92, 92, 0), OBJECT_ONLY),
    (kind(63, 63, 0), OBJECT_ONLY),
    (kind(93, 93, 0), OBJECT_ONLY),
    (kind(30, 64, 0), EYE_OBJECT),
    (kind(33, 64, 0), EYE_OBJECT),
    (kind(10, 64, 0), EYE_OBJECT),
    (kind(32, 65, 0), EYE_OBJECT),
    (kind(33, 65, 0), EYE_OBJECT),
    (kind(10, 65, 0), EYE_OBJECT),
    (kind(50, 54, 0), EYE_OBJECT_REFER),
    (
        kind(100, 100, 0),
        &[
            (ALT, Process::Aux(800)),
            (CTRL, Process::Aux(801)),
            (RIGHT_BUTTON, Process::Other(0x10000, 0)),
            (0x200, Process::Other(0x10000, 0)),
        ],
    ),
    (
        kind(110, 110, 0),
        &[
            (SHIFT, Process::Aux(810)),
            (ALT, Process::Aux(811)),
            (RIGHT_BUTTON, Process::Other(0x10000, 0)),
            (0x200, Process::Other(0x10000, 0)),
        ],
    ),
    (kind(120, 120, 0), &[OBJECT, STRAIGHT, (ALT, Process::Aux(900)), SIZE, (0x8000, Process::Other(0x20000, 0))]),
];

impl ModifierKeys {
    /// What `keys` held do with a tool of `kind` (none: a tool with no kind of its own): the
    /// tool's own setting for exactly those keys, else the general one, else nothing.
    pub fn process(&self, kind: Option<Kind>, keys: u32) -> Process {
        if keys == 0 {
            return Process::None;
        }
        self.own(kind, keys).or_else(|| self.general(keys)).unwrap_or(Process::None)
    }

    /// The tool's own setting for `keys`, if it has one.
    pub fn own(&self, kind: Option<Kind>, keys: u32) -> Option<Process> {
        let k = kind?;
        let (_, entries) = self.tools.iter().find(|(t, _)| *t == k)?;
        entries.iter().find(|(m, _)| *m == keys).map(|(_, p)| *p)
    }

    /// The general setting for `keys`, if there is one.
    pub fn general(&self, keys: u32) -> Option<Process> {
        self.common.iter().find(|(m, _)| *m == keys).map(|(_, p)| *p)
    }

    /// Sets what `keys` do: for every tool (`kind` none) or for tools of `kind` (their own,
    /// before the general one; a kind with no settings yet gets them).
    pub fn set(&mut self, kind: Option<Kind>, keys: u32, process: Process) {
        let entries = match kind {
            None => &mut self.common,
            Some(k) => match self.tools.iter().position(|(t, _)| *t == k) {
                Some(i) => match self.tools.get_mut(i) {
                    Some((_, e)) => e,
                    None => return,
                },
                None => {
                    self.tools.push((k, Vec::new()));
                    match self.tools.last_mut() {
                        Some((_, e)) => e,
                        None => return,
                    }
                }
            },
        };
        match entries.iter_mut().find(|(m, _)| *m == keys) {
            Some(entry) => entry.1 = process,
            None => entries.push((keys, process)),
        }
    }

    /// As kept: only when changed from the defaults (none: the defaults). Each setting a list of
    /// `[keys, type, value]`.
    pub fn to_json(&self) -> Option<Value> {
        if *self == ModifierKeys::default() {
            return None;
        }
        let list = |e: &Entries| -> Vec<Value> {
            e.iter()
                .map(|(m, p)| {
                    let (t, v) = p.code();
                    json!([m, t, v])
                })
                .collect()
        };
        let tools: Vec<Value> =
            self.tools.iter().map(|(k, e)| json!({ "kind": [k.input, k.output, k.range], "keys": list(e) })).collect();
        Some(json!({ "common": list(&self.common), "tools": tools }))
    }

    /// Kept settings read back leniently: what can't be read is left out; nothing readable gives
    /// the defaults.
    pub fn from_json(v: &Value) -> ModifierKeys {
        fn entries(v: Option<&Value>) -> Option<Entries> {
            let list = v?.as_array()?;
            Some(
                list.iter()
                    .take(64)
                    .filter_map(|e| {
                        let a = e.as_array()?;
                        let n = |i: usize| a.get(i).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
                        let (m, t, v) = (n(0)?, n(1)?, n(2)?);
                        Some((m, Process::from_code(t, v)?))
                    })
                    .collect(),
            )
        }
        let Some(common) = entries(v.get("common")) else { return ModifierKeys::default() };
        let tools = v
            .get("tools")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(256)
            .filter_map(|t| {
                let k = t.get("kind")?.as_array()?;
                let n = |i: usize| k.get(i).and_then(Value::as_u64).and_then(|n| u16::try_from(n).ok());
                Some((kind(n(0)?, n(1)?, n(2)?), entries(t.get("keys"))?))
            })
            .collect();
        ModifierKeys { common, tools }
    }
}

/// The bits of the keys held.
pub fn mask(keys: HeldKeys) -> u32 {
    (if keys.shift { SHIFT } else { 0 })
        | (if keys.ctrl { CTRL } else { 0 })
        | (if keys.alt { ALT } else { 0 })
        | (if keys.space { SPACE } else { 0 })
}

/// The kind of the sub tool in hand, the pointer working as `mode` (none: one with no kind).
pub fn kind_in_hand(e: &Editor, mode: ToolMode) -> Option<Kind> {
    use crate::editor::{comic, correct, figures, frames};
    let by = |list: &[(&str, Kind)], name: &str| list.iter().find(|(n, _)| *n == name).map(|(_, k)| *k);
    match mode {
        ToolMode::Draw => Some(sub_tool_kind(e.tools().sub_tool())),
        ToolMode::Hand => Some(kind(2, 2, 0)),
        ToolMode::Rotate => Some(kind(3, 3, 0)),
        ToolMode::Zoom => Some(kind(1, 1, 0)),
        ToolMode::Eyedropper => Some(kind(41, 41, 0)),
        ToolMode::Operation(0) => Some(kind(45, 45, 0)),
        ToolMode::Operation(_) => Some(kind(34, 42, 0)),
        ToolMode::Ruler(k) => {
            by(&RULER_KINDS, crate::editor::rulers::RULER_KINDS.get(usize::from(k)).copied().unwrap_or(""))
        }
        ToolMode::Figure(s) => by(&FIGURE_KINDS, figures::FIGURE_SUBS.get(usize::from(s)).copied().unwrap_or("")),
        ToolMode::Correct(s) => match s {
            0 => Some(kind(80, 80, 0)),
            correct::PINCH_SUB => Some(kind(82, 82, 0)),
            correct::SIMPLIFY_SUB | correct::CONNECT_SUB => Some(kind(10, 81, 0)),
            correct::WIDTH_SUB => Some(kind(10, 83, 0)),
            correct::REDRAW_SUB => Some(kind(85, 85, 0)),
            correct::REDRAW_WIDTH_SUB => Some(kind(84, 84, 0)),
            _ => None,
        },
        ToolMode::Frame(s) => by(&FRAME_KINDS, frames::FRAME_SUBS.get(usize::from(s)).copied().unwrap_or("")),
        ToolMode::Balloon(s) => by(&BALLOON_KINDS, comic::BALLOON_SUBS.get(usize::from(s)).copied().unwrap_or("")),
        ToolMode::Stream(s) => {
            let (group, name) = comic::STREAM_SUBS.get(usize::from(s)).copied().unwrap_or((comic::FLASH, ""));
            Some(match group {
                comic::SPEED => kind(33, 65, 0),
                _ if name == "Dark focus lines (curved)" => kind(33, 64, 0),
                _ => kind(30, 64, 0),
            })
        }
    }
}

/// A tool set's sub tool's kind (a drawing, selection, fill, gradient or text one).
pub fn sub_tool_kind(s: &SubTool) -> Kind {
    match &s.op {
        Some(OpSettings::Select(s)) => match s.shape {
            SelectShape::Rectangle | SelectShape::Ellipse => kind(30, 20, 0),
            SelectShape::Lasso => kind(31, 20, 0),
            SelectShape::Polyline => kind(33, 20, 0),
            SelectShape::Pen => kind(10, 20, 0),
            SelectShape::Shrink => kind(31, 20, 51),
        },
        Some(OpSettings::Fill(f)) => match f.kind {
            FillKind::Press => kind(50, 50, 0),
            FillKind::Enclose => kind(31, 51, 51),
            FillKind::Leftover => kind(10, 51, 51),
            FillKind::Select => kind(50, 20, 0),
        },
        Some(OpSettings::LassoFill(_)) => kind(31, 31, 0),
        Some(OpSettings::Gradient(_)) => kind(52, 52, 0),
        Some(OpSettings::Text(_)) => kind(70, 70, 0),
        None => match s.settings.kind {
            ToolKind::Brush => kind(10, 10, 0),
            ToolKind::Pen => kind(11, 11, 0),
            ToolKind::Eraser => kind(12, 12, 0),
        },
    }
}

/// The default sub tools' kinds, by name (the defaults' tool database).
const RULER_KINDS: [(&str, Kind); 8] = [
    ("Linear ruler", kind(32, 90, 0)),
    ("Curve ruler", kind(33, 90, 0)),
    ("Figure ruler", kind(30, 90, 0)),
    ("Ruler pen", kind(10, 90, 0)),
    ("Special ruler", kind(91, 91, 0)),
    ("Guide", kind(91, 91, 0)),
    ("Perspective ruler", kind(92, 92, 0)),
    ("Symmetrical ruler", kind(93, 93, 0)),
];
const FIGURE_KINDS: [(&str, Kind); 8] = [
    ("Straight line", kind(32, 32, 0)),
    ("Curve", kind(32, 32, 0)),
    ("Polyline", kind(33, 33, 0)),
    ("Continuous curve", kind(33, 33, 0)),
    ("Bezier curve", kind(33, 33, 0)),
    ("Rectangle", kind(30, 30, 0)),
    ("Ellipse", kind(30, 30, 0)),
    ("Polygon", kind(30, 30, 0)),
];
const FRAME_KINDS: [(&str, Kind); 5] = [
    ("Rectangle frame", kind(30, 60, 0)),
    ("Polyline frame", kind(33, 60, 0)),
    ("Frame border pen", kind(10, 60, 0)),
    ("Divide frame border", kind(63, 63, 0)),
    ("Divide frame folder", kind(63, 63, 0)),
];
const BALLOON_KINDS: [(&str, Kind); 8] = [
    ("Rounded balloon", kind(30, 61, 0)),
    ("Rough rounded balloon", kind(30, 61, 0)),
    ("Ellipse balloon", kind(30, 61, 0)),
    ("Curve balloon", kind(33, 61, 0)),
    ("Rectangle balloon", kind(30, 61, 0)),
    ("Balloon pen", kind(10, 61, 0)),
    ("Balloon tail", kind(62, 62, 0)),
    ("Thought balloon tail", kind(62, 62, 0)),
];

/// What a press does with `keys` held, the pointer working as `mode`. While a transform is under
/// way only the general settings' view tools count (the transform takes the other keys).
pub fn held(e: &Editor, mode: ToolMode, keys: HeldKeys) -> Process {
    let table = &e.prefs().modifier_keys;
    let m = mask(keys);
    if e.transforming() {
        return match table.general(m) {
            Some(p @ Process::Tool(TempTool::Hand | TempTool::Rotate | TempTool::ZoomIn | TempTool::ZoomOut)) => p,
            _ => Process::None,
        };
    }
    table.process(kind_in_hand(e, mode), m)
}

/// Shift and Alt as the editor takes them with `keys` held (adding to, taking from and keeping
/// the overlap of a selection; picking more objects): from the setting's extra when the keys have
/// one; otherwise the keys as they are (a shape squared by Shift, a transform's Alt).
pub fn shift_alt(e: &Editor, mode: ToolMode, keys: HeldKeys) -> (bool, bool) {
    if e.transforming() {
        return (keys.shift, keys.alt);
    }
    let table = &e.prefs().modifier_keys;
    let m = mask(keys);
    let set = table.own(kind_in_hand(e, mode), m).or_else(|| table.general(m));
    match set {
        Some(Process::Aux(200 | 318 | 319 | 320 | 1000 | 1001)) => (true, false),
        Some(Process::Aux(201 | 321)) => (false, true),
        Some(Process::Aux(202)) => (true, true),
        // set to something else: neither
        Some(_) => (false, false),
        None => (keys.shift, keys.alt),
    }
}

/// Words for a kind's processes (ours; the reference's names for them aren't known): what it
/// takes and what it makes.
pub fn input_name(k: Kind) -> &'static str {
    match k.input {
        1 => "Click",
        2 | 40 => "Drag",
        3 => "Turn",
        10..=14 => "Freehand",
        30 => "Shape",
        31 => "Lasso",
        32 => "Line",
        33 => "Polyline",
        34 | 41 | 50 => "Click",
        45 => "Object",
        52 => "Drag",
        62 => "Balloon tail",
        63 => "Cut border",
        70 => "Text",
        80 => "Control point",
        82 => "Pinch line",
        84 => "Redraw line width",
        85 => "Redraw",
        91 => "Special ruler",
        92 => "Perspective ruler",
        93 => "Symmetrical ruler",
        100 => "Light table",
        110 => "Edit timeline",
        120 => "Liquify",
        _ => "Other",
    }
}

pub fn output_name(k: Kind) -> &'static str {
    match k.output {
        1 => "Zoom",
        2 => "Hand",
        3 => "Rotate",
        10 => "Brush",
        11 => "Pen",
        12 => "Eraser",
        13 => "Copy stamp",
        14 => "Dot pen",
        20 => "Selection",
        30 | 32 | 33 => "Direct draw",
        31 => "Lasso fill",
        40 => "Move layer",
        41 => "Eyedropper",
        42 => "Select layer",
        45 => "Object",
        50 => "Fill",
        51 => "Closed area fill",
        52 => "Gradient",
        53 => "Remove dust",
        54 => "Freeform gradient",
        60 => "Frame border",
        61 => "Balloon",
        62 => "Balloon tail",
        63 => "Cut border",
        64 => "Focus lines",
        65 => "Speed lines",
        70 => "Text",
        80 => "Control point",
        81 => "Edit line",
        82 => "Pinch line",
        83 => "Adjust line width",
        84 => "Redraw line width",
        85 => "Redraw",
        90 => "Ruler",
        91 => "Special ruler",
        92 => "Perspective ruler",
        93 => "Symmetrical ruler",
        100 => "Light table",
        110 => "Edit timeline",
        120 => "Liquify",
        _ => "Other",
    }
}

/// The processes a combination can be given in the dialog: nothing, the tools, the brush size
/// and, on a tool's page, the extras its kind has in the defaults (GUESS: the reference's list
/// not known).
pub fn choices(kind: Option<Kind>) -> Vec<Process> {
    let mut v = vec![Process::None];
    v.extend(TempTool::ALL.iter().filter(|t| **t != TempTool::Eraser).map(|t| Process::Tool(*t)));
    v.push(Process::BrushSize);
    if let Some(k) = kind
        && let Some((_, entries)) = TOOLS.iter().find(|(t, _)| *t == k)
    {
        for (_, p) in entries.iter() {
            if matches!(p, Process::Aux(_)) && !v.contains(p) {
                v.push(*p);
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    fn keys(m: u32) -> HeldKeys {
        HeldKeys { shift: m & SHIFT != 0, ctrl: m & CTRL != 0, alt: m & ALT != 0, space: m & SPACE != 0 }
    }

    #[test]
    fn the_defaults_are_the_shipped_files_settings() {
        let d = ModifierKeys::default();
        // the general one and 83 tools' own, no kind twice
        assert_eq!(d.common.len(), 12);
        assert_eq!(d.tools.len(), 83);
        let mut kinds: Vec<Kind> = d.tools.iter().map(|(k, _)| *k).collect();
        kinds.dedup();
        assert_eq!(kinds.len(), 83);
        let all: usize = d.tools.iter().map(|(_, e)| e.len()).sum::<usize>() + d.common.len();
        assert_eq!(all, 244, "every combination the file holds");
        // the general: Space the hand, with Ctrl zoom in, with Alt out, with Shift turn; Ctrl + Shift
        // the layer picker
        assert_eq!(d.process(None, SPACE), Process::Tool(TempTool::Hand));
        assert_eq!(d.process(None, CTRL | SPACE), Process::Tool(TempTool::ZoomIn));
        assert_eq!(d.process(None, ALT | SPACE), Process::Tool(TempTool::ZoomOut));
        assert_eq!(d.process(None, SHIFT | SPACE), Process::Tool(TempTool::Rotate));
        assert_eq!(d.process(None, CTRL | SHIFT), Process::Tool(TempTool::SelectLayer));
        assert_eq!(d.process(None, ALT), Process::None);
        // a pen: Alt the eyedropper, Ctrl the object tool, Shift a straight line, Ctrl + Alt the size;
        // the rest the general's
        let pen = Some(kind(11, 11, 0));
        assert_eq!(d.process(pen, ALT), Process::Tool(TempTool::Eyedropper));
        assert_eq!(d.process(pen, CTRL), Process::Tool(TempTool::Object));
        assert_eq!(d.process(pen, SHIFT), Process::Aux(100));
        assert_eq!(d.process(pen, CTRL | ALT), Process::BrushSize);
        assert_eq!(d.process(pen, SPACE), Process::Tool(TempTool::Hand));
        assert_eq!(d.process(pen, CTRL | SHIFT), Process::Tool(TempTool::SelectLayer));
        // a selection: Shift adds, Alt takes away, both keep the overlap, Ctrl takes the picture along
        let lasso = Some(kind(31, 20, 0));
        assert_eq!(d.process(lasso, SHIFT), Process::Aux(200));
        assert_eq!(d.process(lasso, ALT), Process::Aux(201));
        assert_eq!(d.process(lasso, SHIFT | ALT), Process::Aux(202));
        assert_eq!(d.process(lasso, CTRL), Process::Aux(310));
        // the auto select's first Ctrl counts
        assert_eq!(d.process(Some(kind(50, 20, 0)), CTRL), Process::Aux(310));
        // the zoom tool's Alt flips it
        assert_eq!(d.process(Some(kind(1, 1, 0)), ALT), Process::Aux(1));
        // the extras' names (as the reference names them)
        assert_eq!(Process::Aux(100).name(), "Straight line");
        assert_eq!(Process::Aux(320).name(), "Toggle selection (add to selection by dragging)");
        assert_eq!(Process::Aux(810).name(), "Switch frame step");
        assert_eq!(Process::Aux(999).name(), "Other process");
        assert_eq!(Process::View(2).name(), "Rotate");
        // no combination: nothing
        assert_eq!(d.process(pen, 0), Process::None);
        assert_eq!(d.process(pen, CTRL | SHIFT | ALT | SPACE), Process::None);
    }

    #[test]
    fn a_tools_own_setting_comes_before_the_general_one_and_is_kept() {
        let mut d = ModifierKeys::default();
        let pen = Some(kind(11, 11, 0));
        d.set(pen, SPACE, Process::Tool(TempTool::Rotate));
        d.set(None, CTRL | SHIFT, Process::None);
        d.set(Some(kind(2, 2, 0)), ALT, Process::Tool(TempTool::ZoomOut));
        assert_eq!(d.process(pen, SPACE), Process::Tool(TempTool::Rotate));
        assert_eq!(d.process(Some(kind(10, 10, 0)), SPACE), Process::Tool(TempTool::Hand));
        assert_eq!(d.process(pen, CTRL | SHIFT), Process::None);
        assert_eq!(d.process(Some(kind(2, 2, 0)), ALT), Process::Tool(TempTool::ZoomOut));
        // kept: only when changed, read back the same
        assert_eq!(ModifierKeys::default().to_json(), None);
        let v = d.to_json().expect("changed");
        assert_eq!(ModifierKeys::from_json(&v), d);
        // odd values left out, nothing readable: the defaults
        let odd = json!({ "common": [[8, 2, 99], [4, 2, 4], "x"], "tools": [{ "kind": [11, 11], "keys": [] }] });
        let read = ModifierKeys::from_json(&odd);
        assert_eq!(read.common, vec![(ALT, Process::Tool(TempTool::Eyedropper))]);
        assert!(read.tools.is_empty());
        assert_eq!(ModifierKeys::from_json(&json!("nothing")), ModifierKeys::default());
    }

    #[test]
    fn the_sub_tool_in_hand_has_its_kind() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        assert!(e.select_tool_named("Pen"));
        assert_eq!(kind_in_hand(&e, ToolMode::Draw), Some(kind(11, 11, 0)));
        assert!(e.select_tool_named("Eraser"));
        assert_eq!(kind_in_hand(&e, ToolMode::Draw), Some(kind(12, 12, 0)));
        assert!(e.select_tool_named("Selection area"));
        // the lasso first, as measured
        assert_eq!(kind_in_hand(&e, ToolMode::Draw), Some(kind(31, 20, 0)));
        assert!(e.select_tool_named("Text"));
        assert_eq!(kind_in_hand(&e, ToolMode::Draw), Some(kind(70, 70, 0)));
        assert_eq!(kind_in_hand(&e, ToolMode::Figure(5)), Some(kind(30, 30, 0)));
        assert_eq!(kind_in_hand(&e, ToolMode::Ruler(3)), Some(kind(10, 90, 0)));
        assert_eq!(kind_in_hand(&e, ToolMode::Operation(1)), Some(kind(34, 42, 0)));
        assert_eq!(kind_in_hand(&e, ToolMode::Correct(0)), Some(kind(80, 80, 0)));
        assert_eq!(kind_in_hand(&e, ToolMode::Correct(6)), Some(kind(84, 84, 0)));
        // with a pen in hand, the keys' processes
        assert!(e.select_tool_named("Pen"));
        assert_eq!(held(&e, ToolMode::Draw, keys(ALT)), Process::Tool(TempTool::Eyedropper));
        assert_eq!(shift_alt(&e, ToolMode::Draw, keys(ALT)), (false, false));
        assert!(e.select_tool_named("Selection area"));
        assert_eq!(shift_alt(&e, ToolMode::Draw, keys(SHIFT | ALT)), (true, true));
        // a figure's Shift has no setting: the key as it is (squares the shape)
        assert_eq!(shift_alt(&e, ToolMode::Figure(5), keys(SHIFT)), (true, false));
    }
}
