//! Modifier Key Settings (File › Modifier Key Settings..., Ctrl+Shift+Alt+Y, and the tool group
//! palette's menu): the general settings or a tool's own, a row a combination of keys, buttons or
//! the wheel, each with a list of what it can do and, for an extra, another tool or a view action,
//! which one; Refine's boxes narrow the rows; Reset, OK and Cancel.
//!
//! - **As read from the reference's layout:** a client area of 690 x 530 units; OK, Cancel and Reset
//!   down the top right; General settings and Tool-specific settings at the left; Tool (its button
//!   "---" until a tool is chosen), Output process and Input process beside them; "Refine" over six
//!   boxes (Ctrl, Shift, Alt, Space, Mouse, Pen/Gesture); the rows' list; a box at the foot with an
//!   icon and the help. The rows, their labels, their lists' lines and Refine's rules are the
//!   reference's (see `modkeys`); a Mac names Ctrl "Cmd" and Alt "Opt".
//! - A tool's page shows one kind of tool: the one chosen under Tool (the sub tool in hand's when
//!   opened from the tool group palette's menu, GUESS), or the one its Output process and Input
//!   process lists make (as read: every output process, then the inputs that one takes). A row it
//!   has no setting of its own for shows "General" with the general setting's names dimmed.
//! - **The detail dialogs, as read:** choosing Tool aux. operation, View operation or Change tool
//!   temporarily in a row's list, or pressing its "Settings", opens a dialog over this one: the
//!   extras as check boxes (several at once), the view actions as round buttons (one), the tools
//!   in a tree (one; Select tool opens the same tree). OK is greyed until one is ticked; OK sets
//!   the row, Cancel leaves it as it was.
//! - **The tool tree, as read:** every tool, its groups and their sub tools; the tools and groups
//!   open and close, the tools open at first. Select tool takes a sub tool alone; Change tool
//!   temporarily any row (a tool, a group or a sub tool).
//! - **A row keeps each kind's values apart** while the dialog is open (read): a kind chosen again
//!   opens its dialog with what it held.
//! - Reset asks first (the reference asks), then puts every setting back as shipped; nothing is
//!   kept until OK.
//! - **GUESS (not read):** the rows' height and columns, the help's words (our own), the
//!   question's words and look, the tree's look (indents, openers), our tools without groups
//!   listing their sub tools under them, the rows ours can't take for the moment (the figure,
//!   comic, ruler and correct line tools' and the move and operation tools themselves) greyed,
//!   the detail dialogs centred over this one.

use super::Ui;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, Hit, ScrollId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use crate::editor::Editor;
use crate::modkeys::{self, Kind, Line, ModifierKeys, Process, ROWS, TempTool, ToolRef};
use crate::touch::ToolMode;

/// Its size, units: the reference's client area, 690 x 530, with its frame and title bar (6
/// across and 27 down, as two measured dialogs have them).
pub const SIZE: (f32, f32) = (696.0, 557.0);
/// Where the client area starts in it: inside the frame, under the title bar.
pub const CLIENT: (f32, f32) = (3.0, 24.0);
/// The rows' height and the list's columns: the label, the kind's list, the "Settings" button
/// (GUESS: their sizes come from code not read).
pub const ROW: f32 = 24.0;
pub const LABEL_W: f32 = 168.0;
pub const KIND_W: f32 = 190.0;
pub const SETTINGS_W: f32 = 70.0;
/// The lists' numbers: a row's kind list is its row's place in [`ROWS`]; the Output process and
/// Input process lists are [`OUTPUT_LIST`] and [`INPUT_LIST`]. [`SELECT_TOOL`] stands for Select
/// tool where a row's number would (its tool list).
pub const OUTPUT_LIST: u8 = 101;
pub const INPUT_LIST: u8 = 102;
pub const SELECT_TOOL: u8 = 100;
/// The detail dialog for extras and view actions (read, units): 420 across; OK and Cancel 80 x 24
/// at the top right, 10 in and 5 apart; its lines from (10, 10), 16 tall, 30 apart, 300 across
/// beside the buttons and 380 below them; 10 below the last line or below Cancel.
pub const DETAIL_W: f32 = 420.0;
pub const DETAIL_BUTTON: (f32, f32) = (80.0, 24.0);
pub const DETAIL_LINE: f32 = 16.0;
pub const DETAIL_STEP: f32 = 30.0;
/// The tool list's dialog (read: the client 350 x 390, the list 10, 10 to 250, 380, OK and Cancel
/// 80 x 25 at 260, 10 and 260, 40).
pub const PICKER: (f32, f32) = (350.0, 390.0);
/// The tool tree's rows' height and a level's indent (GUESS).
pub const PICKER_ROW: f32 = 24.0;
pub const PICKER_INDENT: f32 = 16.0;
/// The question before Reset (our own words).
pub const RESET_TEXT: &str = "Put every modifier key back as it first was? Changes made here are lost.";
/// The help at the foot (our own words).
pub const HELP: [&str; 4] = [
    "Choose what each key, mouse button, pen button or the wheel does while it is held.",
    "A tool's own settings come before the general ones; tools with the same input and",
    "output processes share them.",
    "Tick keys or inputs under Refine to show only the rows that use them.",
];

/// The dialog as it is being changed.
#[derive(Clone, Debug, PartialEq)]
pub struct ModifierKeysDialog {
    /// The settings as changed here (OK keeps them).
    pub keys: ModifierKeys,
    /// Showing a tool's own settings (else the general ones).
    pub tool_page: bool,
    /// The tool tree Select tool and Change tool temporarily choose from.
    pub tree: Vec<TreeRow>,
    /// The tool page's kind and the tool it shows by.
    pub kind: Kind,
    pub tool: String,
    /// Refine's boxes ticked (the keys' bits, `modkeys::MOUSE`, `modkeys::PEN_GESTURE`).
    pub refine: u32,
    /// Reset asked: the question shows over the dialog until it is answered.
    pub asking: bool,
    /// A detail dialog over this one, until it is answered.
    pub detail: Option<Detail>,
    /// What a row held of a kind it no longer shows, while the dialog is open (read: a row keeps
    /// each kind's values apart): the page, the row's keys, the kind and its values.
    pub kept: Vec<(Option<Kind>, u32, Line, Vec<Process>)>,
}

/// What a tool tree's row takes for the moment (Change tool temporarily).
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// One of ours that isn't the tool set's: the view tools, the eyedropper, the layer picker,
    /// the object tool, the eraser (the tool).
    Fixed(TempTool),
    /// The tool set's tool, group or sub tool.
    Set(ToolRef),
}

/// A row of the tool tree.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeRow {
    pub name: String,
    /// 0 a tool, 1 its group (or a sub tool of one of our tools without groups), 2 a group's sub
    /// tool.
    pub depth: u8,
    /// A tool or a group: it opens and closes (read).
    pub opens: bool,
    /// A sub tool's kind: what Select tool takes (read: a sub tool alone).
    pub kind: Option<Kind>,
    /// What Change tool temporarily takes from it (read: any row; none: ours can't take it for the
    /// moment, GUESS).
    pub target: Option<Target>,
}

/// A detail dialog: which extras, view action or tool a row takes, or the page's tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Detail {
    /// The row it sets, by its place in [`ROWS`] (none: Select tool, the page's tool).
    pub row: Option<u8>,
    /// What it chooses: extras (several at once), a view action or a tool.
    pub line: Line,
    /// Which of its lines are ticked (the tool tree: its rows).
    pub ticked: Vec<bool>,
    /// The tool tree's rows open.
    pub open: Vec<bool>,
}

impl Detail {
    /// Its title (the reference's).
    pub fn title(&self) -> &'static str {
        match (self.row, self.line) {
            (None, _) => "Select tool",
            (_, Line::Aux) => "Setting for tool aux. operation",
            (_, Line::View) => "Setting for view operation",
            _ => "Settings for \"Change tool temporarily\"",
        }
    }

    /// Whether it is the tool list (else the lines of check boxes or round buttons).
    pub fn picker(&self) -> bool {
        self.row.is_none() || self.line == Line::Tool
    }

    /// Its size, units: its client area with the frame and title bar (6 across, 27 down).
    pub fn size(&self) -> (f32, f32) {
        let (w, h) = if self.picker() {
            PICKER
        } else {
            // read: each line takes its step, the last one's gap included, then 10; never shorter
            // than the buttons and 10 under them
            let lines = 10.0 + self.ticked.len() as f32 * DETAIL_STEP + 10.0;
            (DETAIL_W, lines.max(10.0 + 2.0 * DETAIL_BUTTON.1 + 5.0 + 10.0))
        };
        (w + 2.0 * CLIENT.0, h + CLIENT.1 + CLIENT.0)
    }

    /// Line `i`'s rectangle in its client area (read: 300 across beside the buttons, 380 below).
    pub fn line_rect(i: usize) -> (f32, f32, f32, f32) {
        let y = 10.0 + i as f32 * DETAIL_STEP;
        let beside = y <= 10.0 + 2.0 * DETAIL_BUTTON.1 + 5.0;
        (10.0, y, if beside { 300.0 } else { 380.0 }, DETAIL_LINE)
    }
}

impl ModifierKeysDialog {
    /// The dialog over `e`'s settings, on the tool page (for the sub tool in hand, the pointer
    /// working as `mode`) or the general one.
    pub fn open(e: &Editor, mode: ToolMode, tool_page: bool) -> ModifierKeysDialog {
        let tree = tree(e);
        let hand = modkeys::kind_in_hand(e, mode);
        let (kind, tool) = match hand {
            Some(k) => (k, name_in_hand(e, mode)),
            None => tree
                .iter()
                .find_map(|r| r.kind.map(|k| (k, r.name.clone())))
                .unwrap_or((Kind { input: 11, output: 11, range: 0 }, String::new())),
        };
        ModifierKeysDialog {
            keys: e.prefs().modifier_keys.clone(),
            tool_page,
            tree,
            kind,
            tool,
            refine: 0,
            asking: false,
            detail: None,
            kept: Vec::new(),
        }
    }

    /// Reset's question answered yes: every setting as shipped, nothing kept of other kinds.
    pub fn reset(&mut self) {
        self.keys = ModifierKeys::default();
        self.kept.clear();
    }

    /// The kind the page shows (none: the general page).
    fn page_kind(&self) -> Option<Kind> {
        self.tool_page.then_some(self.kind)
    }

    /// What row `keys` shows: its settings, and whether they are the page's own (a tool page's
    /// row without any shows the general settings).
    pub fn shown(&self, keys: u32) -> (Vec<Process>, bool) {
        let own = self.keys.all(self.page_kind(), keys);
        if self.tool_page && own.is_empty() {
            return (self.keys.all(None, keys), false);
        }
        (own, true)
    }

    /// The line row `keys`'s list lights.
    pub fn line(&self, keys: u32) -> Line {
        let (set, own) = self.shown(keys);
        if !own {
            return Line::Zero;
        }
        set.first().and_then(|p| p.line()).unwrap_or(Line::Zero)
    }

    /// What row `keys` shows as its kind: the lit line's name, or the kind of a setting the lists
    /// don't offer (a tool's reserved use).
    pub fn kind_text(&self, keys: u32) -> &'static str {
        let (set, own) = self.shown(keys);
        match set.first() {
            Some(p) if own && p.line().is_none() => p.kind_name(self.tool_page),
            _ => self.line(keys).name(self.tool_page),
        }
    }

    /// The rows Refine leaves showing, by their place in [`ROWS`].
    pub fn rows(&self) -> Vec<usize> {
        (0..ROWS.len()).filter(|i| ROWS.get(*i).is_some_and(|k| modkeys::refined(self.refine, *k))).collect()
    }

    /// Refine's box of bits `bits` ticked or unticked (not while it is greyed).
    pub fn refine_toggle(&mut self, bits: u32) {
        if self.refine & bits == bits {
            self.refine &= !bits;
        } else if modkeys::refine_enabled(self.refine, bits) {
            self.refine |= bits;
        }
    }

    /// List `list`'s lines and the one lit: a row's kinds, or the Output process or Input process
    /// list.
    pub fn choices(&self, list: u8) -> (Vec<String>, Option<usize>) {
        let now = modkeys::processes_of(self.kind);
        let name = |n: &u8| modkeys::process_name(*n).unwrap_or("---").to_owned();
        if list == OUTPUT_LIST {
            let outputs: Vec<u8> = modkeys::PROCESSES.iter().map(|(o, _)| *o).collect();
            let lit = now.and_then(|(_, o)| outputs.iter().position(|x| *x == o));
            return (outputs.iter().map(name).collect(), lit);
        }
        if list == INPUT_LIST {
            let Some((input, output)) = now else { return (Vec::new(), None) };
            let inputs = modkeys::inputs_of(output);
            return (inputs.iter().map(name).collect(), inputs.iter().position(|x| *x == input));
        }
        let Some(keys) = ROWS.get(usize::from(list)).copied() else { return (Vec::new(), None) };
        let now = self.line(keys);
        let lines = modkeys::lines(keys, self.page_kind());
        (lines.iter().map(|l| l.name(self.tool_page).to_owned()).collect(), lines.iter().position(|l| *l == now))
    }

    /// Line `i` of list `list` chosen: a row's kind (one that asks which opens its dialog, the row
    /// unchanged until it is answered), or an output or input process (the page's kind made by
    /// them; the tool no longer shown, GUESS).
    pub fn choose(&mut self, list: u8, i: usize) {
        let now = modkeys::processes_of(self.kind);
        if list == OUTPUT_LIST {
            let Some((output, inputs)) = modkeys::PROCESSES.get(i).copied() else { return };
            // the input kept when the output takes it, else the output's first (GUESS)
            let input = now.map(|(i, _)| i).filter(|i| inputs.contains(i)).or(inputs.first().copied());
            if let Some(input) = input {
                self.set_kind(modkeys::kind_of(input, output));
            }
            return;
        }
        if list == INPUT_LIST {
            let Some((_, output)) = now else { return };
            if let Some(input) = modkeys::inputs_of(output).get(i).copied() {
                self.set_kind(modkeys::kind_of(input, output));
            }
            return;
        }
        let Some(keys) = ROWS.get(usize::from(list)).copied() else { return };
        let page = self.page_kind();
        let Some(line) = modkeys::lines(keys, page).get(i).copied() else { return };
        if line.detailed() {
            self.open_detail(Some(list), line);
            return;
        }
        if line == self.line(keys) && self.shown(keys).1 {
            return;
        }
        let with = match line {
            Line::Off => vec![Process::Off],
            Line::ShowMenu => vec![Process::ShowMenu],
            Line::BrushSize => vec![Process::BrushSize],
            _ => Vec::new(),
        };
        self.set_row(keys, &with);
    }

    /// Row `keys` of the page made `with`, what it held of its kind before kept apart (read).
    fn set_row(&mut self, keys: u32, with: &[Process]) {
        let page = self.page_kind();
        let (set, own) = self.shown(keys);
        let line = self.line(keys);
        if own && line.detailed() {
            self.kept.retain(|(p, k, l, _)| !(*p == page && *k == keys && *l == line));
            self.kept.push((page, keys, line, set));
        }
        self.keys.replace(page, keys, with);
    }

    /// What row `keys` holds of kind `line`: its values when it shows that kind, else what it held
    /// of it while the dialog has been open (read: a row keeps each kind's values apart).
    pub fn held_of(&self, keys: u32, line: Line) -> Vec<Process> {
        let (set, own) = self.shown(keys);
        if own && self.line(keys) == line {
            return set;
        }
        let page = self.page_kind();
        self.kept
            .iter()
            .find(|(p, k, l, _)| *p == page && *k == keys && *l == line)
            .map_or(Vec::new(), |(.., v)| v.clone())
    }

    /// The page's kind made `k` by its processes' lists (the tool chosen no longer shown, GUESS).
    fn set_kind(&mut self, k: Kind) {
        if k != self.kind {
            self.kind = k;
            self.tool.clear();
        }
    }

    /// The tool tree's row a tool for the moment stands on (the first, when several do).
    fn tree_row_of(&self, t: TempTool) -> Option<usize> {
        let want = match self.keys.named_of(t) {
            Some(r) => Target::Set(r.clone()),
            None => Target::Fixed(t),
        };
        self.tree.iter().position(|r| r.target.as_ref() == Some(&want))
    }

    /// The tool tree's rows open at first (read: the tools), and the rows over `shown` too so it
    /// can be seen (GUESS).
    fn tree_open(&self, shown: Option<usize>) -> Vec<bool> {
        let mut open: Vec<bool> = self.tree.iter().map(|r| r.opens && r.depth == 0).collect();
        if let Some(i) = shown {
            let mut depth = self.tree.get(i).map_or(0, |r| r.depth);
            for j in (0..i).rev() {
                let Some(r) = self.tree.get(j) else { break };
                if r.depth < depth {
                    if let Some(o) = open.get_mut(j) {
                        *o = true;
                    }
                    depth = r.depth;
                }
            }
        }
        open
    }

    /// The detail dialog opened for row `row` (none: Select tool's tool tree) choosing `line`'s:
    /// what the row holds of that kind ticked (kept apart from its other kinds', read).
    pub fn open_detail(&mut self, row: Option<u8>, line: Line) {
        let one = |n: usize, i: Option<usize>| (0..n).map(|j| Some(j) == i).collect::<Vec<bool>>();
        let n = self.tree.len();
        let (line, ticked, open) = match row {
            None => {
                // the page's tool's row: the sub tool of its name and kind, else the first of its kind
                let of_kind = |r: &TreeRow| r.kind == Some(self.kind);
                let i = self
                    .tree
                    .iter()
                    .position(|r| of_kind(r) && r.name == self.tool)
                    .or_else(|| self.tree.iter().position(of_kind));
                (Line::Tool, one(n, i), self.tree_open(i))
            }
            Some(row) => {
                let Some(keys) = ROWS.get(usize::from(row)).copied() else { return };
                if !line.detailed() {
                    return;
                }
                let held = self.held_of(keys, line);
                if line == Line::Tool {
                    let i = held.iter().find_map(|p| match p {
                        Process::Tool(t) => self.tree_row_of(*t),
                        _ => None,
                    });
                    (line, one(n, i), self.tree_open(i))
                } else {
                    let ticked: Vec<bool> =
                        modkeys::details(line, self.page_kind()).iter().map(|p| held.contains(p)).collect();
                    (line, ticked, Vec::new())
                }
            }
        };
        self.detail = Some(Detail { row, line, ticked, open });
    }

    /// The detail dialog's lines' names (the tool tree: its rows', every one).
    pub fn detail_lines(&self) -> Vec<String> {
        let Some(d) = self.detail.as_ref() else { return Vec::new() };
        if d.picker() {
            return self.tree.iter().map(|r| r.name.clone()).collect();
        }
        modkeys::details(d.line, self.page_kind()).iter().map(|p| self.keys.name_of(*p)).collect()
    }

    /// Whether the tool tree's row `i` can be chosen (read: Select tool a sub tool alone; Change
    /// tool temporarily any row, ours those it can take for the moment).
    pub fn choosable(&self, i: usize) -> bool {
        let Some(r) = self.tree.get(i) else { return false };
        match self.detail.as_ref().map(|d| d.row) {
            Some(None) => r.kind.is_some(),
            Some(Some(_)) => r.target.is_some(),
            None => false,
        }
    }

    /// The tool tree's rows shown: those whose every row over them is open.
    pub fn tree_shown(&self) -> Vec<usize> {
        let Some(d) = self.detail.as_ref() else { return Vec::new() };
        let mut out = Vec::new();
        // the depth under which rows are hidden (a closed row's)
        let mut hidden: Option<u8> = None;
        for (i, r) in self.tree.iter().enumerate() {
            if let Some(h) = hidden {
                if r.depth > h {
                    continue;
                }
                hidden = None;
            }
            out.push(i);
            if r.opens && !d.open.get(i).copied().unwrap_or(false) {
                hidden = Some(r.depth);
            }
        }
        out
    }

    /// The tool tree's row `i` opened or closed (one that opens).
    pub fn detail_open(&mut self, i: usize) {
        let opens = self.tree.get(i).is_some_and(|r| r.opens);
        if let Some(o) = self.detail.as_mut().and_then(|d| d.open.get_mut(i))
            && opens
        {
            *o = !*o;
        }
    }

    /// The detail dialog's line `i` pressed: ticked or unticked (extras), else the one chosen (a
    /// tree's row only when it can be).
    pub fn detail_tick(&mut self, i: usize) {
        let picker = self.detail.as_ref().is_some_and(Detail::picker);
        if picker && !self.choosable(i) {
            return;
        }
        let Some(d) = self.detail.as_mut() else { return };
        if i >= d.ticked.len() {
            return;
        }
        if d.row.is_some() && d.line.several() {
            if let Some(t) = d.ticked.get_mut(i) {
                *t = !*t;
            }
        } else {
            for (n, t) in d.ticked.iter_mut().enumerate() {
                *t = n == i;
            }
        }
    }

    /// Whether the detail dialog's OK is lit (read: once one is ticked).
    pub fn detail_ok(&self) -> bool {
        self.detail.as_ref().is_some_and(|d| d.ticked.iter().any(|t| *t))
    }

    /// The detail dialog answered: OK (when lit) sets its row to what is ticked, in the list's
    /// order, or the page's tool; Cancel leaves them as they were.
    pub fn detail_answer(&mut self, ok: bool) {
        if ok && !self.detail_ok() {
            return;
        }
        let Some(d) = self.detail.take() else { return };
        if !ok {
            return;
        }
        let chosen = |n: usize| d.ticked.get(n).copied().unwrap_or(false);
        let row = (0..d.ticked.len()).find(|n| chosen(*n)).and_then(|n| self.tree.get(n)).cloned();
        let Some(r) = d.row else {
            // Select tool: the sub tool's kind and name
            if let Some((k, name)) = row.and_then(|r| r.kind.map(|k| (k, r.name))) {
                self.kind = k;
                self.tool = name;
            }
            return;
        };
        let Some(keys) = ROWS.get(usize::from(r)).copied() else { return };
        let with: Vec<Process> = if d.line == Line::Tool {
            let tool = match row.and_then(|r| r.target) {
                Some(Target::Fixed(t)) => Some(t),
                Some(Target::Set(r)) => self.keys.intern(r),
                None => None,
            };
            tool.map(Process::Tool).into_iter().collect()
        } else {
            modkeys::details(d.line, self.page_kind())
                .into_iter()
                .enumerate()
                .filter(|(n, _)| chosen(*n))
                .map(|(_, p)| p)
                .collect()
        };
        if !with.is_empty() {
            self.set_row(keys, &with);
        }
    }
}

/// The tool tree, as the reference makes it (read): each tool of our palette, then its groups,
/// then their sub tools; our tools without groups list their sub tools under them (GUESS); the
/// downloads and liquify, not built, are left out.
pub fn tree(e: &Editor) -> Vec<TreeRow> {
    use super::palettes::{CORRECT_SUBS, OPERATION_SUBS, SLOTS};
    use crate::editor::{comic, figures, frames, rulers};
    let mut out: Vec<TreeRow> = Vec::new();
    let row = |name: &str, depth: u8, opens: bool, kind: Option<Kind>, target: Option<Target>| TreeRow {
        name: name.to_owned(),
        depth,
        opens,
        kind,
        target,
    };
    // one of our tools without groups: its row, then its sub tools' (each with its kind and what
    // it takes for the moment)
    let modes = |out: &mut Vec<TreeRow>, tool: &str, own: Option<TempTool>, subs: Vec<(String, ToolMode)>| {
        out.push(row(tool, 0, true, None, own.map(Target::Fixed)));
        for (name, mode) in subs {
            let target = match mode {
                ToolMode::Hand => Some(TempTool::Hand),
                ToolMode::Rotate => Some(TempTool::Rotate),
                ToolMode::Zoom => Some(TempTool::ZoomIn),
                ToolMode::Eyedropper => Some(TempTool::Eyedropper),
                ToolMode::Operation(0) => Some(TempTool::Object),
                ToolMode::Operation(_) => Some(TempTool::SelectLayer),
                _ => None,
            };
            out.push(row(&name, 1, false, modkeys::kind_in_hand(e, mode), target.map(Target::Fixed)));
        }
    };
    fn named(list: &[&str], mode: fn(u8) -> ToolMode) -> Vec<(String, ToolMode)> {
        list.iter().enumerate().map(|(i, n)| ((*n).to_owned(), mode(i as u8))).collect()
    }
    for slot in SLOTS.iter() {
        match (slot.tool, slot.mode) {
            (Some(name), _) => {
                let Some(t) = e.tools().tools.iter().find(|t| t.name == name) else { continue };
                let tool = |group: Option<&str>, sub: Option<&str>| {
                    // the eraser tool itself is the shipped settings' (ours by its own name)
                    if name == "Eraser" && group.is_none() {
                        return Target::Fixed(TempTool::Eraser);
                    }
                    Target::Set(ToolRef {
                        tool: t.name.clone(),
                        group: group.map(str::to_owned),
                        sub: sub.map(str::to_owned),
                    })
                };
                out.push(row(slot.name, 0, true, None, Some(tool(None, None))));
                for g in &t.groups {
                    out.push(row(&g.name, 1, true, None, Some(tool(Some(&g.name), None))));
                    for s in &g.sub_tools {
                        let target = tool(Some(&g.name), Some(&s.name));
                        out.push(row(&s.name, 2, false, Some(modkeys::sub_tool_kind(s)), Some(target)));
                    }
                }
            }
            (None, ToolMode::Operation(_)) => {
                let subs = OPERATION_SUBS.iter().map(|s| s.0).collect::<Vec<_>>();
                modes(&mut out, slot.name, None, named(&subs, ToolMode::Operation));
            }
            (None, ToolMode::Figure(_)) => {
                modes(&mut out, slot.name, None, named(&figures::FIGURE_SUBS, ToolMode::Figure))
            }
            (None, ToolMode::Balloon(_)) => {
                let mut subs = named(&comic::BALLOON_SUBS, ToolMode::Balloon);
                subs.extend(named(&frames::FRAME_SUBS, ToolMode::Frame));
                let streams = comic::STREAM_SUBS.iter().map(|s| s.1).collect::<Vec<_>>();
                subs.extend(named(&streams, ToolMode::Stream));
                modes(&mut out, slot.name, None, subs);
            }
            (None, ToolMode::Ruler(_)) => {
                modes(&mut out, slot.name, None, named(&rulers::RULER_KINDS, ToolMode::Ruler))
            }
            (None, ToolMode::Correct(_)) => {
                let subs = CORRECT_SUBS.iter().map(|s| s.0).collect::<Vec<_>>();
                modes(&mut out, slot.name, None, named(&subs, ToolMode::Correct));
            }
            (None, ToolMode::Hand) => {
                let subs = [("Hand", ToolMode::Hand), ("Rotate", ToolMode::Rotate), ("Zoom", ToolMode::Zoom)];
                modes(&mut out, slot.name, None, subs.iter().map(|(n, m)| ((*n).to_owned(), *m)).collect());
            }
            (None, ToolMode::Eyedropper) => {
                let subs = vec![("Obtain display color".to_owned(), ToolMode::Eyedropper)];
                modes(&mut out, slot.name, Some(TempTool::Eyedropper), subs);
            }
            (None, ToolMode::Liquify) => {
                modes(&mut out, slot.name, None, vec![("Liquify".to_owned(), ToolMode::Liquify)]);
            }
            _ => {}
        }
    }
    out
}

/// The sub tool in hand's name, the pointer working as `mode`.
fn name_in_hand(e: &Editor, mode: ToolMode) -> String {
    use super::palettes::{CORRECT_SUBS, OPERATION_SUBS};
    use crate::editor::{comic, figures, frames, rulers};
    let at = |list: &[&str], i: u8| list.get(usize::from(i)).copied().unwrap_or("").to_owned();
    match mode {
        ToolMode::Draw => e.tools().sub_tool().name.clone(),
        ToolMode::Hand => "Hand".to_owned(),
        ToolMode::Rotate => "Rotate".to_owned(),
        ToolMode::Zoom => "Zoom".to_owned(),
        ToolMode::Eyedropper => "Obtain display color".to_owned(),
        ToolMode::Liquify => "Liquify".to_owned(),
        ToolMode::Ruler(i) => at(&rulers::RULER_KINDS, i),
        ToolMode::Figure(i) => at(&figures::FIGURE_SUBS, i),
        ToolMode::Frame(i) => at(&frames::FRAME_SUBS, i),
        ToolMode::Balloon(i) => at(&comic::BALLOON_SUBS, i),
        ToolMode::Stream(i) => comic::STREAM_SUBS.get(usize::from(i)).map_or(String::new(), |s| s.1.to_owned()),
        ToolMode::Operation(i) => OPERATION_SUBS.get(usize::from(i)).map_or(String::new(), |s| s.0.to_owned()),
        ToolMode::Correct(i) => CORRECT_SUBS.get(usize::from(i)).map_or(String::new(), |s| s.0.to_owned()),
    }
}

/// The client area's rectangle (`x`, `y`, `w`, `h` in the reference's layout units) in dialog `r`.
pub fn client(r: R, x: f32, y: f32, w: f32, h: f32) -> R {
    R::new(r.x + CLIENT.0 + x, r.y + CLIENT.1 + y, w, h)
}

/// The rows' list in dialog `r` (the reference's: 15, 145 to 675, 325).
pub fn list_rect(r: R) -> R {
    client(r, 15.0, 145.0, 660.0, 180.0)
}

/// Draws the dialog in `r` (`ui`: its rows scroll; none, they show from the top).
pub fn draw(out: &mut Out, r: R, d: &ModifierKeysDialog, th: &Theme, ui: Option<&mut Ui>) {
    let at = |x: f32, y: f32, w: f32, h: f32| client(r, x, y, w, h);
    out.hit(r, Hit::Block);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    let (title, _) = r.split_top(CLIENT.1);
    out.rect(title, th.header);
    out.system_words(title, "Modifier Key Settings", TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    let mac = modkeys::MAC;
    // OK, Cancel and Reset down the top right
    super::adjust::button(out, at(600.0, 10.0, 80.0, 25.0), "OK", Some(Action::DialogOk), true, th);
    super::adjust::button(out, at(600.0, 40.0, 80.0, 25.0), "Cancel", Some(Action::DialogCancel), false, th);
    super::adjust::button(out, at(600.0, 80.0, 80.0, 25.0), "Reset", Some(Action::ModifierKeysReset), false, th);
    // the pages: two round buttons
    for (y, name, tool) in [(25.0, "General settings", false), (55.0, "Tool-specific settings", true)] {
        let b = at(10.0, y, 180.0, 16.0);
        let c = (b.x + 7.0, b.y + 8.0);
        out.disc(c.0, c.1, 6.5, th.list);
        out.ring(c.0, c.1, 6.5, th.separator, 1.0);
        if d.tool_page == tool {
            out.disc(c.0, c.1, 3.5, th.text);
        }
        out.text(R::new(b.x + 20.0, b.y, b.w - 20.0, b.h), name, TEXT, th.text, Align::Left);
        out.hit(b, Hit::Act(Action::ModifierKeysPage(tool)));
    }
    // the tool and its processes (greyed on the general page)
    let ink = if d.tool_page { th.text } else { th.text_disabled };
    out.text(at(195.0, 20.0, 100.0, 25.0), "Tool", TEXT, ink, Align::Left);
    let pick = at(300.0, 20.0, 200.0, 25.0);
    out.round(pick, th.field, 2.0);
    let shown = if d.tool_page && !d.tool.is_empty() { d.tool.as_str() } else { "---" };
    out.text(R::new(pick.x + 6.0, pick.y, pick.w - 12.0, pick.h), shown, TEXT, ink, Align::Centre);
    if d.tool_page {
        out.hit(pick, Hit::Act(Action::ModifierKeysDetail(SELECT_TOOL)));
    }
    // the kind's processes: lists of every output process and the inputs it takes
    let (output, input) =
        if d.tool_page { (modkeys::output_name(d.kind), modkeys::input_name(d.kind)) } else { ("---", "---") };
    for (y, label, name, list) in
        [(50.0, "Output process", output, OUTPUT_LIST), (80.0, "Input process", input, INPUT_LIST)]
    {
        out.text(at(195.0, y, 100.0, 25.0), label, TEXT, ink, Align::Left);
        let b = at(300.0, y, 200.0, 25.0);
        out.round(b, th.field, 2.0);
        out.text(R::new(b.x + 6.0, b.y, b.w - 26.0, b.h), name, TEXT, ink, Align::Left);
        out.icon(R::new(b.right() - 20.0, b.y, 18.0, b.h), Icon::ChevronDown, 12.0, th.icon);
        if d.tool_page {
            out.hit(b, Hit::Choice(ChoiceId::AdjustList(list)));
        }
    }
    // Refine and its six boxes
    out.text(at(10.0, 105.0, 50.0, 16.0), "Refine", TEXT, th.text, Align::Left);
    let boxes = [(10.0, 65.0), (80.0, 65.0), (150.0, 65.0), (220.0, 65.0), (290.0, 65.0), (360.0, 120.0)];
    for (bits, (x, w)) in modkeys::REFINE_BOXES.into_iter().zip(boxes) {
        let name = match bits {
            modkeys::MOUSE => "Mouse",
            modkeys::PEN_GESTURE => "Pen/Gesture",
            k => modkeys::key_name(k, mac),
        };
        let on = d.refine & bits == bits;
        let lit = on || modkeys::refine_enabled(d.refine, bits);
        let b = at(x, 125.0, w, 16.0);
        let tick = R::new(b.x + 1.0, b.y + 1.0, 14.0, 14.0);
        out.rect(tick, th.list);
        out.outline(tick, th.separator, 1.0, 0.0);
        if on {
            out.icon(tick, Icon::Check, 12.0, th.text);
        }
        let ink = if lit { th.text } else { th.text_disabled };
        out.text(R::new(b.x + 20.0, b.y, b.w - 20.0, b.h), name, TEXT, ink, Align::Left);
        if lit {
            out.hit(b, Hit::Act(Action::ModifierKeysRefine(bits)));
        }
    }
    // the rows
    let list = list_rect(r);
    out.rect(list, th.list);
    out.outline(list, th.splitter, 1.0, 0.0);
    let rows = d.rows();
    let content = rows.len() as f32 * ROW;
    let view = list.inset(1.0);
    let mut ui = ui;
    let offset = match ui.as_deref_mut() {
        Some(ui) => super::palettes::scroll_list(out, ui, ScrollId::ModifierKeys, view, content, th),
        None => 0.0,
    };
    out.clip(view);
    for (n, row) in rows.iter().enumerate() {
        let y = view.y + n as f32 * ROW - offset;
        if y + ROW < view.y || y > view.bottom() {
            continue;
        }
        let Some(keys) = ROWS.get(*row).copied() else { continue };
        let (set, own) = d.shown(keys);
        out.text(R::new(view.x + 8.0, y, LABEL_W - 12.0, ROW), modkeys::label(keys, mac), TEXT, th.text, Align::Left);
        let kind = R::new(view.x + LABEL_W, y + 2.0, KIND_W, ROW - 4.0);
        out.round(kind, th.field, 2.0);
        out.text(R::new(kind.x + 6.0, kind.y, kind.w - 26.0, kind.h), d.kind_text(keys), TEXT, th.text, Align::Left);
        out.icon(R::new(kind.right() - 20.0, kind.y, 18.0, kind.h), Icon::ChevronDown, 12.0, th.icon);
        out.hit(kind, Hit::Choice(ChoiceId::AdjustList(*row as u8)));
        // what it does: its names joined by commas (the reference's), and "Settings" to choose
        let names: Vec<String> =
            set.iter().filter(|p| p.line().is_some_and(Line::detailed)).map(|p| d.keys.name_of(*p)).collect();
        let settings = R::new(view.right() - SETTINGS_W - 18.0, y + 2.0, SETTINGS_W, ROW - 4.0);
        let field_x = kind.right() + 8.0;
        let ink = if own { th.text } else { th.text_disabled };
        out.text(
            R::new(field_x, y, (settings.x - field_x - 6.0).max(0.0), ROW),
            names.join(", "),
            TEXT,
            ink,
            Align::Left,
        );
        let detailed = own && d.line(keys).detailed();
        out.rect(settings, th.button_rim);
        out.rect(settings.inset(1.0 / 1.5), th.field);
        let ink = if detailed { th.text } else { th.text_disabled };
        out.text(settings, "Settings", TEXT, ink, Align::Centre);
        if detailed {
            out.hit(settings, Hit::Act(Action::ModifierKeysDetail(*row as u8)));
        }
    }
    out.unclip();
    // the help: a box at the foot with an icon
    let help = at(15.0, 335.0, 660.0, 190.0);
    out.outline(help, th.separator, 1.0, 0.0);
    out.icon(at(25.0, 345.0, 32.0, 32.0), Icon::TabInformation, 24.0, th.icon);
    for (i, line) in HELP.iter().enumerate() {
        out.text(at(65.0, 340.0 + i as f32 * 20.0, 590.0, 20.0), *line, TEXT, th.text, Align::Left);
    }
    if d.asking {
        // the question over the dialog, which waits for it
        out.hit(r, Hit::Block);
        let q = r.centred(420.0, 116.0);
        out.rect_a(R::new(q.x + 3.0, q.y + 3.0, q.w, q.h), 0x5000_0000, 2.0);
        out.rect(q, th.bar);
        out.outline(q, th.menu_rim, 1.0, 0.0);
        out.text(R::new(q.x + 16.0, q.y + 16.0, q.w - 32.0, 44.0), RESET_TEXT, TEXT, th.text, Align::Left);
        let no = R::new(q.right() - 96.0, q.bottom() - 37.0, 80.0, 25.0);
        let yes = R::new(no.x - 88.0, no.y, 80.0, 25.0);
        super::adjust::button(out, yes, "OK", Some(Action::ModifierKeysResetAnswer(true)), true, th);
        super::adjust::button(out, no, "Cancel", Some(Action::ModifierKeysResetAnswer(false)), false, th);
    }
    if let Some(detail) = d.detail.as_ref() {
        // the dialog under it waits
        out.hit(r, Hit::Block);
        draw_detail(out, detail_rect(r, detail), d, detail, th, ui);
    }
}

/// Where a detail dialog stands over dialog `r` (centred, GUESS).
pub fn detail_rect(r: R, detail: &Detail) -> R {
    let (w, h) = detail.size();
    r.centred(w, h)
}

/// A detail dialog's line `i` (the tool tree: its row).
fn item(i: usize) -> Hit {
    Hit::Act(Action::ModifierKeysDetailItem(u16::try_from(i).unwrap_or(u16::MAX)))
}

/// Draws detail dialog `detail` of dialog `d` in `r`.
fn draw_detail(out: &mut Out, r: R, d: &ModifierKeysDialog, detail: &Detail, th: &Theme, ui: Option<&mut Ui>) {
    let at = |x: f32, y: f32, w: f32, h: f32| client(r, x, y, w, h);
    out.hit(r, Hit::Block);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    let (title, _) = r.split_top(CLIENT.1);
    out.rect(title, th.header);
    out.system_words(title, detail.title(), TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::ModifierKeysDetailAnswer(false)));
    let ok = d.detail_ok().then_some(Action::ModifierKeysDetailAnswer(true));
    let cancel = Some(Action::ModifierKeysDetailAnswer(false));
    let names = d.detail_lines();
    if detail.picker() {
        // OK and Cancel at the right, the list at the left (read)
        super::adjust::button(out, at(260.0, 10.0, 80.0, 25.0), "OK", ok, true, th);
        super::adjust::button(out, at(260.0, 40.0, 80.0, 25.0), "Cancel", cancel, false, th);
        let list = at(10.0, 10.0, 240.0, 370.0);
        out.rect(list, th.list);
        out.outline(list, th.splitter, 1.0, 0.0);
        let view = list.inset(1.0);
        let shown = d.tree_shown();
        let content = shown.len() as f32 * PICKER_ROW;
        let offset = match ui {
            Some(ui) => super::palettes::scroll_list(out, ui, ScrollId::ModifierKeysTools, view, content, th),
            None => 0.0,
        };
        out.clip(view);
        for (n, i) in shown.iter().copied().enumerate() {
            let row = R::new(view.x, view.y + n as f32 * PICKER_ROW - offset, view.w, PICKER_ROW);
            let (Some(t), Some(name)) = (d.tree.get(i), names.get(i)) else { continue };
            if row.bottom() < view.y || row.y > view.bottom() {
                continue;
            }
            if detail.ticked.get(i).copied().unwrap_or(false) {
                out.rect(row, th.chosen_row);
            }
            // indented by its depth; a tool or group with its opener (GUESS: the look)
            let x = row.x + 4.0 + f32::from(t.depth) * PICKER_INDENT;
            let opener = R::new(x, row.y, PICKER_INDENT, row.h);
            if t.opens {
                let open = detail.open.get(i).copied().unwrap_or(false);
                let icon = if open { Icon::ChevronDown } else { Icon::ChevronRight };
                out.icon(opener, icon, 10.0, th.icon);
            }
            // read: a row that can neither be chosen nor opened drawn otherwise (greyed, GUESS)
            let choosable = d.choosable(i);
            let ink = if choosable || t.opens { th.text } else { th.text_disabled };
            let text = R::new(opener.right() + 2.0, row.y, (row.right() - opener.right() - 10.0).max(0.0), row.h);
            out.text(text, name.clone(), TEXT, ink, Align::Left);
            if choosable {
                out.hit(R::new(opener.right(), row.y, (row.right() - opener.right()).max(0.0), row.h), item(i));
            }
            if t.opens {
                out.hit(opener, Hit::Act(Action::ModifierKeysDetailOpen(i as u16)));
            }
        }
        out.unclip();
        return;
    }
    // OK over Cancel at the top right, 10 in, 5 apart (read)
    let (bw, bh) = DETAIL_BUTTON;
    super::adjust::button(out, at(DETAIL_W - 10.0 - bw, 10.0, bw, bh), "OK", ok, true, th);
    super::adjust::button(out, at(DETAIL_W - 10.0 - bw, 10.0 + bh + 5.0, bw, bh), "Cancel", cancel, false, th);
    // the lines: check boxes for extras, round buttons for a view action
    for (i, name) in names.iter().enumerate() {
        let (x, y, w, h) = Detail::line_rect(i);
        let b = at(x, y, w, h);
        let on = detail.ticked.get(i).copied().unwrap_or(false);
        if detail.line.several() {
            let tick = R::new(b.x + 1.0, b.y + 1.0, 14.0, 14.0);
            out.rect(tick, th.list);
            out.outline(tick, th.separator, 1.0, 0.0);
            if on {
                out.icon(tick, Icon::Check, 12.0, th.text);
            }
        } else {
            let c = (b.x + 7.0, b.y + 8.0);
            out.disc(c.0, c.1, 6.5, th.list);
            out.ring(c.0, c.1, 6.5, th.separator, 1.0);
            if on {
                out.disc(c.0, c.1, 3.5, th.text);
            }
        }
        out.text(R::new(b.x + 20.0, b.y, b.w - 20.0, b.h), name.clone(), TEXT, th.text, Align::Left);
        out.hit(b, item(i));
    }
}
