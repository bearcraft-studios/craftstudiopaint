//! Modifier Key Settings: what keys held down, the mouse's other buttons, its wheel, a pen's buttons
//! and a finger's swipe and long press make of a press on the canvas.
//!
//! - **Two kinds of setting.** The general settings hold for every tool (Space moves the view and
//!   its combinations zoom and turn it, Ctrl + Shift picks a layer). A tool's own settings come
//!   first; a combination it has none for takes the general one, and a tool's own "None" keeps the
//!   general one off.
//! - **A tool's settings are by its kind,** not by its name: how it takes the pointer (its input
//!   process), what it makes (its output process) and, for a few, what it works over (a third
//!   code). Every sub tool of a kind shares them.
//! - **What a combination can do:** nothing, another tool for as long as it is held (the view
//!   tools, the eyedropper, the layer picker, the object tool, the eraser), one or more of the tool's
//!   own extras (a straight line, adding to or taking from a selection, ...), a view action (the
//!   wheel's), showing a menu or a drag that changes the brush size.
//! - **The defaults** are the reference's shipped defaults, taken from its plain defaults file: 84
//!   settings, the general one first, every combination and its process as stored (the processes'
//!   numbers are the file's).
//! - **The dialog's rows, their labels, what each row's list offers and Refine's boxes** are the
//!   reference's, read: see [`ROWS`], [`label`], [`lines`] and [`refined`].
//! - **The processes' names and pairs** are the reference's, read: every output process with the
//!   input processes it takes ([`PROCESSES`]), and the codes a pair makes ([`kind_of`]).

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
/// The four keys.
pub const KEYS: u32 = SHIFT | CTRL | ALT | SPACE;
/// The other inputs' bits, as the reference names them: the mouse's right and middle buttons and
/// its wheel, a pen's tail switch (its eraser end) and side buttons, a finger's single swipe and
/// long press.
pub const RIGHT_CLICK: u32 = 0x100;
pub const MIDDLE_CLICK: u32 = 0x200;
pub const WHEEL: u32 = 0x1000;
pub const TAIL_SWITCH: u32 = 0x2000;
pub const SINGLE_SWIPE: u32 = 0x4000;
pub const LONG_PRESS: u32 = 0x8000;
pub const SIDE_BUTTON_1: u32 = 0x10000;
pub const SIDE_BUTTON_2: u32 = 0x20000;
pub const SIDE_BUTTON_3: u32 = 0x40000;
/// Refine's Mouse box (the wheel and the right and middle buttons) and Pen/Gesture box (the
/// pen's and a finger's inputs).
pub const MOUSE: u32 = RIGHT_CLICK | MIDDLE_CLICK | WHEEL;
pub const PEN_GESTURE: u32 = TAIL_SWITCH | SINGLE_SWIPE | LONG_PRESS | SIDE_BUTTON_1 | SIDE_BUTTON_2 | SIDE_BUTTON_3;
/// The inputs a row holds alone (all but the wheel, which takes keys).
const POINTER: u32 = RIGHT_CLICK | MIDDLE_CLICK | PEN_GESTURE;
const SIDE_BUTTONS: u32 = SIDE_BUTTON_1 | SIDE_BUTTON_2 | SIDE_BUTTON_3;

/// A Mac names Ctrl "Cmd" and Alt "Opt" (the reference's dialog: Shift stays Shift).
pub const MAC: bool = cfg!(target_os = "macos");

/// The dialog's rows, in the reference's order: each of no input, Space and the wheel, first
/// without Shift then with it, alone (none for no input), with Ctrl, with Alt, with Ctrl + Alt;
/// then the inputs taken alone.
pub const ROWS: [u32; 31] = [
    CTRL,
    ALT,
    CTRL | ALT,
    SHIFT,
    SHIFT | CTRL,
    SHIFT | ALT,
    SHIFT | CTRL | ALT,
    SPACE,
    SPACE | CTRL,
    SPACE | ALT,
    SPACE | CTRL | ALT,
    SPACE | SHIFT,
    SPACE | SHIFT | CTRL,
    SPACE | SHIFT | ALT,
    SPACE | SHIFT | CTRL | ALT,
    WHEEL,
    WHEEL | CTRL,
    WHEEL | ALT,
    WHEEL | CTRL | ALT,
    WHEEL | SHIFT,
    WHEEL | SHIFT | CTRL,
    WHEEL | SHIFT | ALT,
    WHEEL | SHIFT | CTRL | ALT,
    RIGHT_CLICK,
    MIDDLE_CLICK,
    TAIL_SWITCH,
    SINGLE_SWIPE,
    LONG_PRESS,
    SIDE_BUTTON_1,
    SIDE_BUTTON_2,
    SIDE_BUTTON_3,
];

/// A key's name (`mac`: the Mac's names).
pub fn key_name(key: u32, mac: bool) -> &'static str {
    match key {
        CTRL if mac => "Cmd",
        CTRL => "Ctrl",
        SHIFT => "Shift",
        ALT if mac => "Opt",
        ALT => "Alt",
        _ => "Space",
    }
}

/// An input's name, as the reference names it (none for a combination of Ctrl, Shift and Alt
/// alone).
pub fn input_label(keys: u32) -> Option<&'static str> {
    let names = [
        (SPACE, "Space"),
        (RIGHT_CLICK, "Right click"),
        (MIDDLE_CLICK, "Middle click"),
        (WHEEL, "Mouse wheel"),
        (TAIL_SWITCH, "Tail switch"),
        (SINGLE_SWIPE, "Single Swipe"),
        (LONG_PRESS, "Long press"),
        (SIDE_BUTTON_1, "Side button 1"),
        (SIDE_BUTTON_2, "Side button 2"),
        (SIDE_BUTTON_3, "Side button 3"),
    ];
    names.iter().find(|(b, _)| keys & b != 0).map(|(_, n)| *n)
}

/// A row's label, as the reference makes it: Ctrl, Shift and Alt held before the input, joined
/// by "+", and a colon ("Ctrl+Shift+Alt+Space:", "Right click:").
pub fn label(keys: u32, mac: bool) -> String {
    let mut parts: Vec<&str> =
        [CTRL, SHIFT, ALT].into_iter().filter(|k| keys & k != 0).map(|k| key_name(k, mac)).collect();
    parts.extend(input_label(keys));
    format!("{}:", parts.join("+"))
}

/// Whether Refine's ticked boxes (`refine`: the bits of the keys ticked, [`MOUSE`] and
/// [`PEN_GESTURE`]) show row `keys`, as the reference narrows its list: nothing ticked shows every
/// row; a row of keys (or the wheel and keys) shows when it holds every key ticked, with Mouse
/// ticked only the wheel's; the mouse's buttons and the pen's and fingers' inputs show only with no
/// key ticked and their own box ticked.
pub fn refined(refine: u32, keys: u32) -> bool {
    if refine == 0 {
        return true;
    }
    let (mouse, pen, ticked) = (refine & WHEEL != 0, refine & PEN_GESTURE != 0, refine & KEYS);
    if keys & POINTER != 0 {
        let own = if pen { keys & PEN_GESTURE != 0 } else { mouse && keys & (RIGHT_CLICK | MIDDLE_CLICK) != 0 };
        return ticked == 0 && own;
    }
    !pen && !(mouse && keys & WHEEL == 0) && keys & ticked == ticked
}

/// Refine's six boxes, in the dialog's order.
pub const REFINE_BOXES: [u32; 6] = [CTRL, SHIFT, ALT, SPACE, MOUSE, PEN_GESTURE];

/// Whether Refine's box `bit` can be ticked with `refine` ticked (the reference's: Pen/Gesture
/// ticked greys the other five; else Space ticked greys Mouse and Pen/Gesture, Mouse ticked greys
/// Space and Pen/Gesture).
pub fn refine_enabled(refine: u32, bit: u32) -> bool {
    if refine & PEN_GESTURE != 0 {
        return bit == PEN_GESTURE;
    }
    if refine & SPACE != 0 {
        return !matches!(bit, MOUSE | PEN_GESTURE);
    }
    if refine & WHEEL != 0 {
        return !matches!(bit, SPACE | PEN_GESTURE);
    }
    true
}

/// The pointer's inputs held at a press, as a shell can tell them: the mouse's right and middle
/// buttons, a pen's eraser end (its tail switch) and its side buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct PointerButtons {
    pub right: bool,
    pub middle: bool,
    pub tail_switch: bool,
    pub side_1: bool,
    pub side_2: bool,
    pub side_3: bool,
}

impl PointerButtons {
    /// Their bits.
    pub fn mask(self) -> u32 {
        [
            (self.right, RIGHT_CLICK),
            (self.middle, MIDDLE_CLICK),
            (self.tail_switch, TAIL_SWITCH),
            (self.side_1, SIDE_BUTTON_1),
            (self.side_2, SIDE_BUTTON_2),
            (self.side_3, SIDE_BUTTON_3),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .fold(0, |m, (_, b)| m | b)
    }
}

/// A tool taken for as long as the keys are held (read: any tool, group or sub tool of the tool
/// tree; the shipped settings hold both tools, the eraser and the eyedropper, and sub tools).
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
    /// A tool, group or sub tool of the tool set, by its place in [`ModifierKeys::named`].
    Named(u16),
}

/// A tool of the tool set, one of its groups or one of that group's sub tools, by their names (the
/// reference keeps a node's id; ours have none, GUESS).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ToolRef {
    pub tool: String,
    pub group: Option<String>,
    pub sub: Option<String>,
}

impl ToolRef {
    /// Its name as a row shows it: the sub tool's, else the group's, else the tool's.
    pub fn name(&self) -> &str {
        self.sub.as_deref().or(self.group.as_deref()).unwrap_or(&self.tool)
    }
}

/// The most tools, groups and sub tools kept for the moment (ours).
const NAMED_MAX: usize = 512;

impl TempTool {
    /// The tools a combination can take that aren't the tool set's, in the dialog's list's order
    /// (ours).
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

    /// Its name (the default sub tool's; a tool set's one is named by [`ModifierKeys::name_of`]).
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
            TempTool::Named(_) => "---",
        }
    }

    /// As kept: its place in [`TempTool::ALL`], or a tool set's after them.
    fn index(self) -> u32 {
        match self {
            TempTool::Named(i) => TempTool::ALL.len() as u32 + u32::from(i),
            t => TempTool::ALL.iter().position(|a| *a == t).unwrap_or(0) as u32,
        }
    }

    fn from_index(v: u32) -> Option<TempTool> {
        match v.checked_sub(TempTool::ALL.len() as u32) {
            Some(i) => Some(TempTool::Named(u16::try_from(i).ok()?)),
            None => TempTool::ALL.get(v as usize).copied(),
        }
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
    /// The view moved (the wheel's): see [`view_name`].
    View(u8),
    /// Shows a menu (not built: the press does nothing, GUESS).
    ShowMenu,
    /// Shows a palette (named, never offered by the reference's lists).
    ShowPalette,
    /// A drag changes the brush size.
    BrushSize,
    /// Kept for the tool's own use (the object tool's right button, the light table's): the general
    /// setting doesn't apply.
    Reserved,
    /// A tool's own "None": nothing, the general setting not applied (the text tool's single
    /// swipe, the liquify tool's long press).
    Off,
    /// Kept as read: any other type and value.
    Other(u32, u32),
}

/// The file's process types (the reference's numbers, read): an extra, a tool, the view, a menu,
/// a palette, the brush size, the tool's own, a tool's own "None".
const TYPE_AUX: u32 = 1;
const TYPE_TOOL: u32 = 2;
const TYPE_VIEW: u32 = 4;
const TYPE_MENU: u32 = 8;
const TYPE_PALETTE: u32 = 16;
const TYPE_SIZE: u32 = 64;
const TYPE_RESERVED: u32 = 0x10000;
const TYPE_OFF: u32 = 0x20000;

impl Process {
    /// As kept: the file's type and value (a tool by its place in [`TempTool::ALL`]).
    fn code(self) -> (u32, u32) {
        match self {
            Process::None => (0, 0),
            Process::Aux(v) => (TYPE_AUX, u32::from(v)),
            Process::Tool(t) => (TYPE_TOOL, t.index()),
            Process::View(v) => (TYPE_VIEW, u32::from(v)),
            Process::ShowMenu => (TYPE_MENU, 0),
            Process::ShowPalette => (TYPE_PALETTE, 0),
            Process::BrushSize => (TYPE_SIZE, 0),
            Process::Reserved => (TYPE_RESERVED, 0),
            Process::Off => (TYPE_OFF, 0),
            Process::Other(t, v) => (t, v),
        }
    }

    fn from_code(t: u32, v: u32) -> Option<Process> {
        Some(match t {
            0 => Process::None,
            TYPE_AUX => Process::Aux(u16::try_from(v).ok()?),
            TYPE_TOOL => Process::Tool(TempTool::from_index(v)?),
            TYPE_VIEW => Process::View(u8::try_from(v).ok()?),
            TYPE_MENU => Process::ShowMenu,
            TYPE_PALETTE => Process::ShowPalette,
            TYPE_SIZE => Process::BrushSize,
            TYPE_RESERVED => Process::Reserved,
            TYPE_OFF => Process::Off,
            _ => Process::Other(t, v),
        })
    }

    /// Its name in the dialog.
    pub fn name(self) -> &'static str {
        match self {
            Process::None | Process::Off => "None",
            Process::Aux(v) => aux_name(v),
            Process::Tool(t) => t.name(),
            Process::View(v) => view_name(v),
            Process::ShowMenu => "Show Menu",
            Process::ShowPalette => "Show palette",
            Process::BrushSize => "Change brush size",
            Process::Reserved => "Reserved process",
            Process::Other(..) => "Other process",
        }
    }

    /// The line of a row's list it is (none: one the lists don't offer).
    pub fn line(self) -> Option<Line> {
        Some(match self {
            Process::None => Line::Zero,
            Process::Off => Line::Off,
            Process::Aux(_) => Line::Aux,
            Process::Tool(_) => Line::Tool,
            Process::View(_) => Line::View,
            Process::ShowMenu => Line::ShowMenu,
            Process::BrushSize => Line::BrushSize,
            Process::ShowPalette | Process::Reserved | Process::Other(..) => return None,
        })
    }

    /// The name of its kind, as a row's list shows it (`tool_page`: a tool's own page).
    pub fn kind_name(self, tool_page: bool) -> &'static str {
        match self {
            Process::ShowPalette => "Show palette",
            Process::Reserved => "Reserved process",
            Process::Other(..) => "Other",
            p => p.line().map_or("Other", |l| l.name(tool_page)),
        }
    }
}

/// A line of a row's list: a kind of process, as the reference's lists offer them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// "None" on the general page; "General" on a tool's (the general setting applies).
    Zero,
    /// A tool's page only: "None" (nothing, the general setting not applied).
    Off,
    /// "Tool aux. operation": the tool's extras.
    Aux,
    /// "Change tool temporarily".
    Tool,
    /// "View operation" (the wheel's).
    View,
    /// "Show Menu".
    ShowMenu,
    /// "Change brush size".
    BrushSize,
}

impl Line {
    /// Its name (`tool_page`: on a tool's own page).
    pub fn name(self, tool_page: bool) -> &'static str {
        match self {
            Line::Zero if tool_page => "General",
            Line::Zero | Line::Off => "None",
            Line::Aux => "Tool aux. operation",
            Line::Tool => "Change tool temporarily",
            Line::View => "View operation",
            Line::ShowMenu => "Show Menu",
            Line::BrushSize => "Change brush size",
        }
    }

    /// Whether choosing it asks which one (the reference's detail dialog: an extra, a tool, a
    /// view action).
    pub fn detailed(self) -> bool {
        matches!(self, Line::Aux | Line::Tool | Line::View)
    }

    /// Whether its dialog takes several at once (read: the extras are check boxes; a view action
    /// is one of round buttons, a tool one of a list).
    pub fn several(self) -> bool {
        self == Line::Aux
    }
}

/// The wheel's view actions, in the reference's detail list's order: zoom in by up, zoom out by
/// up, the two one-step pairs, rotate, scroll up and down, scroll across.
pub const VIEW_ORDER: [u8; 7] = [1, 5, 6, 7, 2, 3, 4];

/// What row `keys`'s list offers on the general page (`page` none) or tool kind `page`'s, as the
/// reference's lists do: "None" (on a tool's page "General", then "None"), then by the row's input:
/// the wheel a view operation; the right and middle buttons and the tail switch a menu, the brush
/// size and another tool; a swipe or long press another tool; a side button a menu and another
/// tool; keys alone the tool's extras (on a tool's page with any), the brush size and another tool.
/// The brush size is offered on the general page and for the kinds whose input takes it; a
/// kind's extras are its processes' (see [`extras`]).
pub fn lines(keys: u32, page: Option<Kind>) -> Vec<Line> {
    let mut v = vec![Line::Zero];
    if page.is_some() {
        v.push(Line::Off);
    }
    let size = page.is_none_or(takes_brush_size);
    if keys & WHEEL != 0 {
        v.push(Line::View);
    } else if keys & (RIGHT_CLICK | MIDDLE_CLICK | TAIL_SWITCH) != 0 {
        v.push(Line::ShowMenu);
        if size {
            v.push(Line::BrushSize);
        }
        v.push(Line::Tool);
    } else if keys & (SINGLE_SWIPE | LONG_PRESS) != 0 {
        v.push(Line::Tool);
    } else if keys & SIDE_BUTTONS != 0 {
        v.push(Line::ShowMenu);
        v.push(Line::Tool);
    } else {
        if page.is_some_and(|k| !extras(k).is_empty()) {
            v.push(Line::Aux);
        }
        if size {
            v.push(Line::BrushSize);
        }
        v.push(Line::Tool);
    }
    v
}

/// What line `line` asks to choose from: kind `page`'s extras, the tools taken for the moment
/// (ours, GUESS) or the view actions (the reference's order); none for the others.
pub fn details(line: Line, page: Option<Kind>) -> Vec<Process> {
    match line {
        Line::Aux => page.map_or(Vec::new(), |k| extras(k).into_iter().map(Process::Aux).collect()),
        Line::Tool => TempTool::ALL.iter().map(|t| Process::Tool(*t)).collect(),
        Line::View => VIEW_ORDER.iter().map(|v| Process::View(*v)).collect(),
        _ => Vec::new(),
    }
}

/// The extras kind `k` offers, as the reference gathers them: those of its input process, its
/// output process and its third code's process together, in ascending order.
pub fn extras(k: Kind) -> Vec<u16> {
    let mut out: Vec<u16> =
        [k.input, k.output, k.range].iter().flat_map(|c| process_extras(*c).iter().copied()).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The extras a process offers (read: each process's own list), by its code (which code is which
/// process is by the processes' names and the shipped settings).
fn process_extras(code: u16) -> &'static [u16] {
    match code {
        // the zoom tool, the brushes, the copy stamp, the dot pen
        1 => &[1],
        10..=12 => &[100],
        13 => &[100, 110],
        14 => &[100],
        // a selection
        20 => &[200, 201, 202, 310],
        // a shape dragged out, a gradient
        30 | 52 => &[210],
        40 => &[330],
        // the layer picker and the object tool
        42 | 45 => &[318, 319, 320, 321],
        // the fills and remove dust
        50 | 51 | 53 => &[400],
        70 => &[1000, 1001],
        80 => &[500, 501, 502, 503, 504, 505, 506],
        92 => &[700, 701, 702, 703, 704, 705],
        100 => &[800, 801],
        110 => &[810, 811],
        120 => &[100, 900],
        _ => &[],
    }
}

/// Whether kind `k`'s input takes a drag changing the brush size (read: the brushes, the copy
/// stamp, a line, the pinch and line width redraw, liquify always; a shape dragged out and a
/// polyline only when they draw, make a frame or a balloon; the others never).
pub fn takes_brush_size(k: Kind) -> bool {
    match k.input {
        10..=13 | 32 | 82 | 84 | 120 => true,
        30 | 33 => k.output == k.input || matches!(k.output, 60 | 61),
        _ => false,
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
    /// The tool set's tools, groups and sub tools the settings take for the moment
    /// ([`TempTool::Named`]).
    pub named: Vec<ToolRef>,
}

impl Default for ModifierKeys {
    fn default() -> ModifierKeys {
        ModifierKeys {
            common: COMMON.to_vec(),
            tools: TOOLS.iter().map(|(k, e)| (*k, e.to_vec())).collect(),
            named: Vec::new(),
        }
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
    (TAIL_SWITCH, Process::Tool(TempTool::Eraser)),
    (SIDE_BUTTON_1, Process::Tool(TempTool::Eraser)),
    (SINGLE_SWIPE, Process::Tool(TempTool::Hand)),
    (CTRL | SHIFT, Process::Tool(TempTool::SelectLayer)),
    (RIGHT_CLICK, Process::Tool(TempTool::Eyedropper)),
    (LONG_PRESS, Process::Tool(TempTool::Eyedropper)),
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
    (kind(45, 45, 0), &[EYE, (SHIFT, Process::Aux(320)), (RIGHT_CLICK, Process::Reserved)]),
    (kind(34, 42, 0), PICK_LAYERS),
    (kind(31, 42, 0), PICK_LAYERS),
    (kind(33, 42, 0), PICK_LAYERS),
    (kind(70, 70, 0), &[EYE, OBJECT, (SINGLE_SWIPE, Process::Off), (SHIFT, Process::Aux(1001))]),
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
            (RIGHT_CLICK, Process::Reserved),
            (MIDDLE_CLICK, Process::Reserved),
        ],
    ),
    (
        kind(110, 110, 0),
        &[
            (SHIFT, Process::Aux(810)),
            (ALT, Process::Aux(811)),
            (RIGHT_CLICK, Process::Reserved),
            (MIDDLE_CLICK, Process::Reserved),
        ],
    ),
    (kind(120, 120, 0), &[OBJECT, STRAIGHT, (ALT, Process::Aux(900)), SIZE, (LONG_PRESS, Process::Off)]),
];

impl ModifierKeys {
    /// What `keys` held do with a tool of `kind` (none: a tool with no kind of its own): the
    /// tool's own setting for exactly those keys (its own "None" doing nothing), else the general
    /// one, else nothing.
    pub fn process(&self, kind: Option<Kind>, keys: u32) -> Process {
        if keys == 0 {
            return Process::None;
        }
        match self.own(kind, keys) {
            Some(Process::Off) => Process::None,
            Some(p) => p,
            None => self.general(keys).unwrap_or(Process::None),
        }
    }

    /// Everything `keys` do with a tool of `kind`: its own settings for them, else the general
    /// ones (a combination may hold several extras at once).
    pub fn processes(&self, kind: Option<Kind>, keys: u32) -> Vec<Process> {
        let own = kind.map_or(Vec::new(), |k| self.all(Some(k), keys));
        if own.is_empty() { self.all(None, keys) } else { own }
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

    /// Every setting page `page` (none: the general page, else a kind's own) holds for `keys`,
    /// in order.
    pub fn all(&self, page: Option<Kind>, keys: u32) -> Vec<Process> {
        let entries = match page {
            None => Some(&self.common),
            Some(k) => self.tools.iter().find(|(t, _)| *t == k).map(|(_, e)| e),
        };
        entries.map_or(Vec::new(), |e| e.iter().filter(|(m, _)| *m == keys).map(|(_, p)| *p).collect())
    }

    /// The settings page `page` holds for `keys` made `with` (empty: none of its own; on a tool's
    /// page the general setting then applies).
    pub fn replace(&mut self, page: Option<Kind>, keys: u32, with: &[Process]) {
        let Some(entries) = self.entries_mut(page) else { return };
        entries.retain(|(m, _)| *m != keys);
        entries.extend(with.iter().map(|p| (keys, *p)));
    }

    /// Sets what `keys` do: for every tool (`kind` none) or for tools of `kind` (their own,
    /// before the general one; a kind with no settings yet gets them).
    pub fn set(&mut self, kind: Option<Kind>, keys: u32, process: Process) {
        let Some(entries) = self.entries_mut(kind) else { return };
        match entries.iter_mut().find(|(m, _)| *m == keys) {
            Some(entry) => entry.1 = process,
            None => entries.push((keys, process)),
        }
    }

    /// The general settings (`page` none) or kind `page`'s own (made when it has none yet).
    fn entries_mut(&mut self, page: Option<Kind>) -> Option<&mut Entries> {
        let Some(k) = page else { return Some(&mut self.common) };
        let i = match self.tools.iter().position(|(t, _)| *t == k) {
            Some(i) => i,
            None => {
                self.tools.push((k, Vec::new()));
                self.tools.len() - 1
            }
        };
        self.tools.get_mut(i).map(|(_, e)| e)
    }

    /// The tool set's tool, group or sub tool `r` as a tool for the moment (the one kept already
    /// when there is; none when too many are kept).
    pub fn intern(&mut self, r: ToolRef) -> Option<TempTool> {
        let i = match self.named.iter().position(|n| *n == r) {
            Some(i) => i,
            None if self.named.len() < NAMED_MAX => {
                self.named.push(r);
                self.named.len() - 1
            }
            None => return None,
        };
        u16::try_from(i).ok().map(TempTool::Named)
    }

    /// The tool set's tool, group or sub tool `t` stands for, if it is one.
    pub fn named_of(&self, t: TempTool) -> Option<&ToolRef> {
        match t {
            TempTool::Named(i) => self.named.get(usize::from(i)),
            _ => None,
        }
    }

    /// Process `p`'s name in the dialog (a tool set's tool, group or sub tool by its own name).
    pub fn name_of(&self, p: Process) -> String {
        match p {
            Process::Tool(t @ TempTool::Named(_)) => self.named_of(t).map_or("---", ToolRef::name).to_owned(),
            p => p.name().to_owned(),
        }
    }

    /// The same settings with only the tool set's tools for the moment that a setting holds, in
    /// the order the settings first hold them.
    pub fn tidied(&self) -> ModifierKeys {
        let mut out = ModifierKeys { common: Vec::new(), tools: Vec::new(), named: Vec::new() };
        let keep = |e: &Entries, out_named: &mut Vec<ToolRef>| -> Entries {
            e.iter()
                .filter_map(|(m, p)| {
                    let Process::Tool(t @ TempTool::Named(_)) = *p else { return Some((*m, *p)) };
                    let r = self.named_of(t)?;
                    let i = match out_named.iter().position(|n| n == r) {
                        Some(i) => i,
                        None => {
                            out_named.push(r.clone());
                            out_named.len() - 1
                        }
                    };
                    Some((*m, Process::Tool(TempTool::Named(u16::try_from(i).ok()?))))
                })
                .collect()
        };
        out.common = keep(&self.common, &mut out.named);
        for (k, e) in &self.tools {
            let e = keep(e, &mut out.named);
            out.tools.push((*k, e));
        }
        out
    }

    /// As kept: only when changed from the defaults (none: the defaults). Each setting a list of
    /// `[keys, type, value]`; the tool set's tools for the moment as `[tool, group, sub tool]`.
    pub fn to_json(&self) -> Option<Value> {
        let tidy = self.tidied();
        if tidy == ModifierKeys::default() {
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
            tidy.tools.iter().map(|(k, e)| json!({ "kind": [k.input, k.output, k.range], "keys": list(e) })).collect();
        let mut v = json!({ "common": list(&tidy.common), "tools": tools });
        if !tidy.named.is_empty()
            && let Some(m) = v.as_object_mut()
        {
            let named: Vec<Value> = tidy.named.iter().map(|r| json!([r.tool, r.group, r.sub])).collect();
            m.insert("named".into(), Value::Array(named));
        }
        Some(v)
    }

    /// Kept settings read back leniently: what can't be read is left out; nothing readable gives
    /// the defaults.
    pub fn from_json(v: &Value) -> ModifierKeys {
        // the tool set's tools for the moment: a name, then a group's and a sub tool's or nothing
        let named: Vec<ToolRef> = v
            .get("named")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(NAMED_MAX)
            .map(|r| {
                let s = |i: usize| r.get(i).and_then(Value::as_str).map(|s| s.chars().take(256).collect::<String>());
                ToolRef { tool: s(0).unwrap_or_default(), group: s(1), sub: s(2) }
            })
            .collect();
        let entries = |v: Option<&Value>| -> Option<Entries> {
            let list = v?.as_array()?;
            Some(
                list.iter()
                    .take(64)
                    .filter_map(|e| {
                        let a = e.as_array()?;
                        let n = |i: usize| a.get(i).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
                        let (m, t, v) = (n(0)?, n(1)?, n(2)?);
                        match Process::from_code(t, v)? {
                            // one of the tool set's that isn't kept (or has no name): left out
                            Process::Tool(TempTool::Named(i))
                                if named.get(usize::from(i)).is_none_or(|r| r.tool.is_empty()) =>
                            {
                                None
                            }
                            p => Some((m, p)),
                        }
                    })
                    .collect(),
            )
        };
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
        ModifierKeys { common, tools, named }.tidied()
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
        ToolMode::Liquify => Some(kind(120, 120, 0)),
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
            // stored: the freeform gradient's input 50, output 54
            FillKind::Freeform => kind(50, 54, 0),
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
/// way only the general settings' view tools and Show Menu count (the transform takes the other
/// keys; its menu is the canvas's while transforming).
pub fn held(e: &Editor, mode: ToolMode, keys: HeldKeys) -> Process {
    held_by(e, mode, mask(keys))
}

/// [`held`] for the inputs `m` (the keys' bits and the pointer's buttons'), the pointer working as
/// `mode`.
pub fn held_by(e: &Editor, mode: ToolMode, m: u32) -> Process {
    let table = &e.prefs().modifier_keys;
    if e.transforming() {
        return match table.general(m) {
            Some(
                p @ (Process::Tool(TempTool::Hand | TempTool::Rotate | TempTool::ZoomIn | TempTool::ZoomOut)
                | Process::View(_)
                | Process::ShowMenu),
            ) => p,
            _ => Process::None,
        };
    }
    table.process(kind_in_hand(e, mode), m)
}

/// What the wheel turned with `keys` held does (with `shift` from the wheel's own event), the
/// pointer working as `mode`.
pub fn wheel(e: &Editor, mode: ToolMode, keys: HeldKeys, shift: bool) -> Process {
    held_by(e, mode, mask(keys) | if shift { SHIFT } else { 0 } | WHEEL)
}

/// The extra "Straight line" (a drawing tool's Shift).
pub const STRAIGHT_LINE: u16 = 100;
/// The extra "Switch referring multiple layers" (a fill's Shift).
pub const REFER_SWITCH: u16 = 400;
/// The extra "Interlock selection and image" (the selection tools' Ctrl as shipped).
pub const INTERLOCK: u16 = 310;

/// The extra process `p` is, if it is one.
pub fn extra(p: Process) -> Option<u16> {
    match p {
        Process::Aux(v) => Some(v),
        _ => None,
    }
}

/// The control point tool's process an extra stands for (500 Move control points to 506 Split
/// line: the tool's own processes 0 to 6), if it is one.
pub fn point_process(p: Process) -> Option<u8> {
    match p {
        Process::Aux(v @ 500..=506) => u8::try_from(v - 500).ok(),
        _ => None,
    }
}

/// Whether `keys` held switch a fill's "refer multiple" for its press (the extra "Switch
/// referring multiple layers", among the combination's extras), the pointer working as `mode`.
pub fn switches_refer(e: &Editor, mode: ToolMode, keys: HeldKeys) -> bool {
    let m = mask(keys);
    if m == 0 || e.transforming() {
        return false;
    }
    e.prefs().modifier_keys.processes(kind_in_hand(e, mode), m).contains(&Process::Aux(REFER_SWITCH))
}

/// Whether `keys` held make a selection tool's press interlock the selection and the picture
/// (the extra "Interlock selection and image" among the combination's extras), the pointer
/// working as `mode`; or every press of a selection sub tool whose own Interlock setting is on.
pub fn interlocks(e: &Editor, mode: ToolMode, keys: HeldKeys) -> bool {
    if e.transforming() {
        return false;
    }
    if mode == ToolMode::Draw && matches!(e.tools().op(), Some(OpSettings::Select(s)) if s.interlock) {
        return true;
    }
    let m = mask(keys);
    if m == 0 {
        return false;
    }
    e.prefs().modifier_keys.processes(kind_in_hand(e, mode), m).contains(&Process::Aux(INTERLOCK))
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

/// The tools' processes as the reference names them, by its own numbers for them, 1 to 46 (read:
/// a tool's input and output process are each one of these).
pub const PROCESS_NAMES: [&str; 46] = [
    "Direct draw",
    "Zoom",
    "Hand",
    "Rotate",
    "Brush",
    "Pen",
    "Eraser",
    "Selection area",
    "Closed selection",
    "Figure",
    "Lasso",
    "Unit curve",
    "Continuous curve",
    "Simple rectangle",
    "Move layer",
    "Eyedropper",
    "Select layer",
    "Object",
    "Fill",
    "Closed area fill",
    "Gradient",
    "Create frame",
    "Create balloon",
    "Balloon tail",
    "Create text",
    "Control point",
    "Edit line",
    "Pinch line",
    "Redraw",
    "Redraw line width",
    "Adjust line width",
    "Create ruler",
    "Create special ruler",
    "Perspective ruler",
    "Create a symmetrical ruler",
    "Cut border",
    "Copy stamp",
    "Remove dust",
    "Dust selection",
    "Dot pen",
    "Focus lines",
    "Speed lines",
    "Light table",
    "Freeform gradient",
    "Edit timeline",
    "Liquify",
];

/// Process number `n`'s name (none outside 1 to 46).
pub fn process_name(n: u8) -> Option<&'static str> {
    PROCESS_NAMES.get(usize::from(n).checked_sub(1)?).copied()
}

/// Every output process with the input processes it takes, in the reference's order (read: the
/// table its Output process and Input process lists are filled from).
pub const PROCESSES: [(u8, &[u8]); 36] = [
    (1, &[5, 6, 7, 10, 13, 12, 11, 19, 40]),
    (20, &[10, 13, 11, 5, 12]),
    (38, &[10, 13, 11, 5, 12]),
    (44, &[19]),
    (8, &[10, 13, 19, 11, 5, 12]),
    (9, &[10, 13, 11, 5, 12]),
    (39, &[10, 13, 11, 5, 12]),
    (2, &[2]),
    (3, &[3]),
    (4, &[4]),
    (16, &[16]),
    (15, &[15]),
    (17, &[14, 13, 11]),
    (18, &[18]),
    (21, &[21]),
    (22, &[10, 13, 11, 5]),
    (25, &[25]),
    (23, &[10, 13, 5]),
    (24, &[24]),
    (26, &[26]),
    (27, &[14, 13, 11, 5]),
    (28, &[28]),
    (29, &[29]),
    (31, &[14, 13, 11, 5]),
    (30, &[30]),
    (32, &[10, 13, 12, 11, 5]),
    (33, &[33]),
    (34, &[34]),
    (35, &[35]),
    (36, &[36]),
    (37, &[37]),
    (41, &[10, 13, 5]),
    (42, &[12, 13, 5]),
    (46, &[46]),
    (43, &[43]),
    (45, &[45]),
];

/// The input processes output process `output` takes (none: not one of [`PROCESSES`]).
pub fn inputs_of(output: u8) -> &'static [u8] {
    PROCESSES.iter().find(|(o, _)| *o == output).map_or(&[], |(_, i)| *i)
}

/// The kind an input and an output process make: the settings' codes, as the reference maps them
/// (read).
pub fn kind_of(input: u8, output: u8) -> Kind {
    let from = match input {
        5 => 10,
        6 => 11,
        7 => 12,
        10 => 30,
        11 => 31,
        12 => 32,
        13 => 33,
        14 => 34,
        19 => 50,
        40 => 14,
        _ => 0,
    };
    // a process that is both the input and the output; one that is the output alone; one that
    // also has a third code
    let both = |c: u16| kind(c, c, 0);
    let out = |c: u16| kind(from, c, 0);
    match output {
        1 => kind(from, from, 0),
        2 => both(1),
        3 => both(2),
        4 => both(3),
        8 => out(20),
        9 => kind(from, 20, 51),
        15 => both(40),
        16 => both(41),
        17 => out(42),
        18 => both(45),
        20 => kind(from, 51, 51),
        21 => both(52),
        22 => out(60),
        23 => out(61),
        24 => both(62),
        25 => both(70),
        26 => both(80),
        27 => out(81),
        28 => both(82),
        29 => both(85),
        30 => both(84),
        31 => out(83),
        32 => out(90),
        33 => both(91),
        34 => both(92),
        35 => both(93),
        36 => both(63),
        37 => both(13),
        38 => kind(from, 53, 53),
        39 => kind(from, 20, 53),
        41 => out(64),
        42 => out(65),
        43 => both(100),
        44 => out(54),
        45 => both(110),
        46 => both(120),
        _ => kind(from, 0, 0),
    }
}

/// Kind `k`'s input and output process (none: no pair of [`PROCESSES`] makes it).
pub fn processes_of(k: Kind) -> Option<(u8, u8)> {
    PROCESSES.iter().find_map(|(o, ins)| ins.iter().find(|i| kind_of(**i, *o) == k).map(|i| (*i, *o)))
}

/// Kind `k`'s input process's name, as the reference names it.
pub fn input_name(k: Kind) -> &'static str {
    processes_of(k).and_then(|(i, _)| process_name(i)).unwrap_or("---")
}

/// Kind `k`'s output process's name, as the reference names it.
pub fn output_name(k: Kind) -> &'static str {
    processes_of(k).and_then(|(_, o)| process_name(o)).unwrap_or("---")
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

    #[test]
    fn the_dialogs_rows_and_labels_are_the_references() {
        // 31 rows: the keys, Space, the wheel (each without Shift then with it), then the inputs
        // taken alone
        assert_eq!(ROWS.len(), 31);
        assert_eq!(&ROWS[..4], &[CTRL, ALT, CTRL | ALT, SHIFT]);
        assert_eq!(ROWS[7], SPACE);
        assert_eq!(ROWS[15], WHEEL);
        assert_eq!(ROWS[19], WHEEL | SHIFT);
        assert_eq!(
            &ROWS[23..],
            &[
                RIGHT_CLICK,
                MIDDLE_CLICK,
                TAIL_SWITCH,
                SINGLE_SWIPE,
                LONG_PRESS,
                SIDE_BUTTON_1,
                SIDE_BUTTON_2,
                SIDE_BUTTON_3
            ]
        );
        let mut each = ROWS.to_vec();
        each.sort_unstable();
        each.dedup();
        assert_eq!(each.len(), 31, "no row twice");
        // labels: Ctrl, Shift, Alt before the input, joined by "+", a colon after; a Mac's Cmd and Opt
        assert_eq!(label(SPACE | SHIFT | CTRL | ALT, false), "Ctrl+Shift+Alt+Space:");
        assert_eq!(label(SHIFT | WHEEL, false), "Shift+Mouse wheel:");
        assert_eq!(label(CTRL | ALT, false), "Ctrl+Alt:");
        assert_eq!(label(RIGHT_CLICK, false), "Right click:");
        assert_eq!(label(SIDE_BUTTON_3, false), "Side button 3:");
        assert_eq!(label(CTRL | ALT | SHIFT, true), "Cmd+Shift+Opt:");
        assert_eq!((key_name(CTRL, true), key_name(ALT, true), key_name(SHIFT, true)), ("Cmd", "Opt", "Shift"));
    }

    #[test]
    fn each_rows_list_offers_what_the_reference_offers() {
        use Line::*;
        let pen = Some(kind(11, 11, 0));
        let hand = Some(kind(2, 2, 0));
        // the general page: keys alone the brush size and a tool; the wheel a view action
        assert_eq!(lines(ALT, None), vec![Zero, BrushSize, Tool]);
        assert_eq!(lines(SHIFT | WHEEL, None), vec![Zero, View]);
        assert_eq!(lines(RIGHT_CLICK, None), vec![Zero, ShowMenu, BrushSize, Tool]);
        assert_eq!(lines(TAIL_SWITCH, None), vec![Zero, ShowMenu, BrushSize, Tool]);
        assert_eq!(lines(SINGLE_SWIPE, None), vec![Zero, Tool]);
        assert_eq!(lines(LONG_PRESS, None), vec![Zero, Tool]);
        assert_eq!(lines(SIDE_BUTTON_2, None), vec![Zero, ShowMenu, Tool]);
        // a tool's page: "General" then "None"; the pen's extras and its brush size
        assert_eq!(lines(SHIFT, pen), vec![Zero, Off, Aux, BrushSize, Tool]);
        assert_eq!(lines(SHIFT, hand), vec![Zero, Off, Tool]);
        assert_eq!(Zero.name(true), "General");
        assert_eq!(Zero.name(false), "None");
        assert_eq!(Off.name(true), "None");
        // the view actions in the reference's order
        let views: Vec<_> = details(View, None).iter().map(|p| p.name()).collect();
        assert_eq!(views.first().copied(), Some("Zoom in by up and zoom out by down"));
        assert_eq!(views.get(1).copied(), Some("Zoom Out by up and zoom in by down"));
        assert_eq!(views.get(4).copied(), Some("Rotate"));
        assert_eq!(views.len(), 7);
        assert_eq!(details(Aux, pen), vec![Process::Aux(STRAIGHT_LINE)]);
        // a kind's extras: its input's, output's and third code's together, ascending
        assert_eq!(extras(kind(30, 20, 0)), vec![200, 201, 202, 210, 310]);
        assert_eq!(extras(kind(50, 20, 0)), vec![200, 201, 202, 310, 400]);
        assert_eq!(extras(kind(120, 120, 0)), vec![100, 900]);
        assert!(extras(kind(2, 2, 0)).is_empty());
        // the brush size: a shape dragged out only when it draws, frames or makes a balloon
        assert!(takes_brush_size(kind(30, 30, 0)) && takes_brush_size(kind(30, 60, 0)));
        assert!(!takes_brush_size(kind(30, 20, 0)) && !takes_brush_size(kind(14, 14, 0)));
        assert!(takes_brush_size(kind(32, 51, 51)) && takes_brush_size(kind(33, 61, 0)));
        assert!(details(Tool, None).contains(&Process::Tool(TempTool::Eraser)));
        // a process's kind as the lists name it
        assert_eq!(Process::Reserved.kind_name(true), "Reserved process");
        assert_eq!(Process::Off.kind_name(true), "None");
        assert_eq!(Process::None.kind_name(true), "General");
        assert_eq!(Process::Other(32, 0).kind_name(false), "Other");
    }

    #[test]
    fn the_pointers_inputs_are_named_and_kept_as_read() {
        let d = ModifierKeys::default();
        // the general setting: right click and long press the eyedropper, a finger's swipe the
        // hand, the tail switch and the first side button the eraser, the middle button nothing
        assert_eq!(d.process(None, RIGHT_CLICK), Process::Tool(TempTool::Eyedropper));
        assert_eq!(d.process(None, LONG_PRESS), Process::Tool(TempTool::Eyedropper));
        assert_eq!(d.process(None, SINGLE_SWIPE), Process::Tool(TempTool::Hand));
        assert_eq!(d.process(None, TAIL_SWITCH), Process::Tool(TempTool::Eraser));
        assert_eq!(d.process(None, SIDE_BUTTON_1), Process::Tool(TempTool::Eraser));
        assert_eq!(d.process(None, MIDDLE_CLICK), Process::None);
        // the text tool's own "None" keeps the swipe from the hand; the object tool keeps its right
        // button
        let text = Some(kind(70, 70, 0));
        assert_eq!(d.own(text, SINGLE_SWIPE), Some(Process::Off));
        assert_eq!(d.process(text, SINGLE_SWIPE), Process::None);
        assert_eq!(d.process(Some(kind(45, 45, 0)), RIGHT_CLICK), Process::Reserved);
        // the shells' buttons as bits
        let b = PointerButtons { right: true, side_2: true, ..PointerButtons::default() };
        assert_eq!(b.mask(), RIGHT_CLICK | SIDE_BUTTON_2);
        assert_eq!(PointerButtons { tail_switch: true, ..PointerButtons::default() }.mask(), TAIL_SWITCH);
        // a combination holding two extras: both, in order; replaced, the general one again
        let mut k = ModifierKeys::default();
        let auto = Some(kind(50, 20, 0));
        assert_eq!(k.processes(auto, CTRL), vec![Process::Aux(310), Process::Aux(REFER_SWITCH)]);
        k.replace(auto, CTRL, &[]);
        assert_eq!(k.processes(auto, CTRL), Vec::<Process>::new());
        assert_eq!(k.processes(text, SPACE), vec![Process::Tool(TempTool::Hand)]);
        k.replace(None, SPACE, &[Process::ShowMenu]);
        assert_eq!(k.all(None, SPACE), vec![Process::ShowMenu]);
        // the new types kept and read back
        k.replace(Some(kind(11, 11, 0)), RIGHT_CLICK, &[Process::Off]);
        let again = ModifierKeys::from_json(&k.to_json().expect("changed"));
        assert_eq!(again, k);
        assert_eq!(point_process(Process::Aux(503)), Some(3));
        assert_eq!(point_process(Process::Aux(100)), None);
    }

    #[test]
    fn the_processes_are_named_and_paired_as_read() {
        // the names by the reference's numbers
        assert_eq!(process_name(1), Some("Direct draw"));
        assert_eq!(process_name(19), Some("Fill"));
        assert_eq!(process_name(46), Some("Liquify"));
        assert_eq!((process_name(0), process_name(47)), (None, None));
        // the table: 36 output processes, none twice, Direct draw first with the nine drawing inputs
        let mut outputs: Vec<u8> = PROCESSES.iter().map(|(o, _)| *o).collect();
        outputs.sort_unstable();
        outputs.dedup();
        assert_eq!(outputs.len(), 36);
        assert_eq!(inputs_of(1), &[5, 6, 7, 10, 13, 12, 11, 19, 40]);
        assert_eq!(inputs_of(17), &[14, 13, 11]);
        assert!(inputs_of(5).is_empty(), "Brush is an input alone");
        // a pair makes the settings' codes
        assert_eq!(kind_of(5, 1), kind(10, 10, 0));
        assert_eq!(kind_of(40, 1), kind(14, 14, 0));
        assert_eq!(kind_of(19, 8), kind(50, 20, 0));
        assert_eq!(kind_of(11, 9), kind(31, 20, 51));
        assert_eq!(kind_of(10, 39), kind(30, 20, 53));
        assert_eq!(kind_of(14, 17), kind(34, 42, 0));
        assert_eq!(kind_of(19, 44), kind(50, 54, 0));
        assert_eq!(kind_of(12, 42), kind(32, 65, 0));
        assert_eq!(kind_of(16, 16), kind(41, 41, 0));
        assert_eq!(kind_of(37, 37), kind(13, 13, 0));
        // every shipped kind is a pair of the table's (and of ours in hand), named back
        let ours = [kind(2, 2, 0), kind(3, 3, 0), kind(41, 41, 0)];
        for k in TOOLS.iter().map(|(k, _)| *k).chain(ours) {
            let (i, o) = processes_of(k).unwrap_or_else(|| panic!("{k:?}"));
            assert_eq!(kind_of(i, o), k);
            assert!(inputs_of(o).contains(&i));
        }
        let names = |k: Kind| (input_name(k), output_name(k));
        assert_eq!(names(kind(11, 11, 0)), ("Pen", "Direct draw"));
        assert_eq!(names(kind(30, 20, 0)), ("Figure", "Selection area"));
        assert_eq!(names(kind(34, 42, 0)), ("Simple rectangle", "Select layer"));
        assert_eq!(names(kind(10, 61, 0)), ("Brush", "Create balloon"));
        assert_eq!(names(kind(40, 40, 0)), ("Move layer", "Move layer"));
        assert_eq!(names(kind(99, 99, 0)), ("---", "---"));
    }

    #[test]
    fn a_tool_set_tool_for_the_moment_is_kept_named_and_read_back() {
        let mut k = ModifierKeys::default();
        let marker = ToolRef { tool: "Pen".into(), group: Some("Marker".into()), sub: Some("Fine".into()) };
        let brush = ToolRef { tool: "Brush".into(), group: None, sub: None };
        let a = k.intern(marker.clone()).expect("kept");
        let b = k.intern(brush.clone()).expect("kept");
        // one entry each, the same one again for the same sub tool
        assert_eq!(k.intern(marker.clone()), Some(a));
        assert_ne!(a, b);
        assert_eq!(k.named_of(a), Some(&marker));
        assert_eq!(k.name_of(Process::Tool(a)), "Fine");
        assert_eq!(k.name_of(Process::Tool(b)), "Brush");
        assert_eq!(k.name_of(Process::Tool(TempTool::Hand)), "Hand");
        // only the ones a setting holds are written; read back the same
        k.replace(None, ALT, &[Process::Tool(b)]);
        let v = k.to_json().expect("changed");
        let named = v.get("named").and_then(Value::as_array).map(Vec::len);
        assert_eq!(named, Some(1), "the marker isn't held: left out");
        let back = ModifierKeys::from_json(&v);
        assert_eq!(back.process(None, ALT), Process::Tool(TempTool::Named(0)));
        assert_eq!(back.named_of(TempTool::Named(0)), Some(&brush));
        assert_eq!(back, k.tidied());
        // nothing held of them: as the defaults, nothing kept
        k.replace(None, ALT, &[]);
        assert_eq!(k.to_json(), None);
        // one that names no kept entry is left out when read
        let odd = json!({ "common": [[4, 2, 8], [8, 2, 0], [1, 2, 9]], "named": [["Pen", null, null]], "tools": [] });
        let read = ModifierKeys::from_json(&odd);
        assert_eq!(read.common, vec![(ALT, Process::Tool(TempTool::Named(0))), (SPACE, Process::Tool(TempTool::Hand))]);
        assert_eq!(read.named.len(), 1);
    }

    #[test]
    fn refine_narrows_the_rows_as_the_reference_does() {
        let shown = |refine: u32| ROWS.iter().filter(|k| refined(refine, **k)).count();
        assert_eq!(shown(0), 31);
        // Shift: every row holding Shift (four of keys, four with Space, four with the wheel)
        assert_eq!(shown(SHIFT), 12);
        assert!(refined(SHIFT, SHIFT | CTRL) && !refined(SHIFT, CTRL) && !refined(SHIFT, RIGHT_CLICK));
        // Mouse: the wheel's eight and the two buttons; with Ctrl the wheel's four with Ctrl
        assert_eq!(shown(MOUSE), 10);
        assert_eq!(shown(MOUSE | CTRL), 4);
        assert!(!refined(MOUSE, TAIL_SWITCH) && refined(MOUSE, MIDDLE_CLICK));
        // Pen/Gesture: the six
        assert_eq!(shown(PEN_GESTURE), 6);
        assert!(refined(PEN_GESTURE, LONG_PRESS) && !refined(PEN_GESTURE, WHEEL));
        // Space: the eight Space rows
        assert_eq!(shown(SPACE), 8);
        // the boxes greyed
        assert!(!refine_enabled(PEN_GESTURE, CTRL) && refine_enabled(PEN_GESTURE, PEN_GESTURE));
        assert!(!refine_enabled(SPACE, MOUSE) && !refine_enabled(SPACE, PEN_GESTURE) && refine_enabled(SPACE, ALT));
        assert!(!refine_enabled(MOUSE, SPACE) && refine_enabled(MOUSE | SHIFT, CTRL));
        assert!(REFINE_BOXES.iter().all(|b| refine_enabled(0, *b)));
    }
}
