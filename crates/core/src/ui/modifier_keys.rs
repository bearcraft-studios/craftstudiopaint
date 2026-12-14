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
//!   in a list (one; Select tool opens the same list). OK is greyed until one is ticked; OK sets
//!   the row, Cancel leaves it as it was.
//! - Reset asks first (the reference asks), then puts every setting back as shipped; nothing is
//!   kept until OK.
//! - **GUESS (not read):** the rows' height and columns, the help's words (our own), the
//!   question's words and look, the tool list's look (the reference's is a tree of every tool and
//!   sub tool; ours lists our tools for the moment, or our kinds), the detail dialogs centred over
//!   this one.

use super::Ui;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, Hit, ScrollId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use crate::editor::Editor;
use crate::modkeys::{self, Kind, Line, ModifierKeys, Process, ROWS};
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
/// The tool list's rows' height (GUESS).
pub const PICKER_ROW: f32 = 24.0;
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
    /// The tools Select tool lists, one line a kind (ours: the first sub tool of that kind, after
    /// its tool's name).
    pub tools: Vec<(String, Kind)>,
    /// The tool page's kind and the tool it shows by.
    pub kind: Kind,
    pub tool: String,
    /// Refine's boxes ticked (the keys' bits, `modkeys::MOUSE`, `modkeys::PEN_GESTURE`).
    pub refine: u32,
    /// Reset asked: the question shows over the dialog until it is answered.
    pub asking: bool,
    /// A detail dialog over this one, until it is answered.
    pub detail: Option<Detail>,
}

/// A detail dialog: which extras, view action or tool a row takes, or the page's tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Detail {
    /// The row it sets, by its place in [`ROWS`] (none: Select tool, the page's tool).
    pub row: Option<u8>,
    /// What it chooses: extras (several at once), a view action or a tool.
    pub line: Line,
    /// Which of its lines are ticked.
    pub ticked: Vec<bool>,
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
        let tools = listed(e);
        let hand = modkeys::kind_in_hand(e, mode);
        let (kind, tool) = match hand {
            Some(k) => (k, name_in_hand(e, mode)),
            None => {
                tools.first().map_or((Kind { input: 11, output: 11, range: 0 }, String::new()), |t| (t.1, t.0.clone()))
            }
        };
        ModifierKeysDialog {
            keys: e.prefs().modifier_keys.clone(),
            tool_page,
            tools,
            kind,
            tool,
            refine: 0,
            asking: false,
            detail: None,
        }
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
        self.keys.replace(page, keys, &with);
    }

    /// The page's kind made `k` by its processes' lists (the tool chosen no longer shown, GUESS).
    fn set_kind(&mut self, k: Kind) {
        if k != self.kind {
            self.kind = k;
            self.tool.clear();
        }
    }

    /// The detail dialog opened for row `row` (none: Select tool's tool list) choosing `line`'s:
    /// what the row holds of it ticked (a row of another kind: nothing ticked).
    pub fn open_detail(&mut self, row: Option<u8>, line: Line) {
        let ticked = match row {
            None => self.tools.iter().map(|(_, k)| *k == self.kind).collect(),
            Some(row) => {
                let Some(keys) = ROWS.get(usize::from(row)).copied() else { return };
                if !line.detailed() {
                    return;
                }
                let (set, own) = self.shown(keys);
                let now = own && self.line(keys) == line;
                modkeys::details(line, self.page_kind()).iter().map(|p| now && set.contains(p)).collect()
            }
        };
        self.detail = Some(Detail { row, line: if row.is_none() { Line::Tool } else { line }, ticked });
    }

    /// The detail dialog's lines' names.
    pub fn detail_lines(&self) -> Vec<String> {
        let Some(d) = self.detail.as_ref() else { return Vec::new() };
        match d.row {
            None => self.tools.iter().map(|(n, _)| n.clone()).collect(),
            Some(_) => modkeys::details(d.line, self.page_kind()).iter().map(|p| p.name().to_owned()).collect(),
        }
    }

    /// The detail dialog's line `i` pressed: ticked or unticked (extras), else the one chosen.
    pub fn detail_tick(&mut self, i: usize) {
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
        match d.row {
            None => {
                if let Some((name, k)) = self.tools.iter().enumerate().find(|(n, _)| chosen(*n)).map(|(_, t)| t.clone())
                {
                    self.kind = k;
                    self.tool = name;
                }
            }
            Some(row) => {
                let Some(keys) = ROWS.get(usize::from(row)).copied() else { return };
                let page = self.page_kind();
                let with: Vec<Process> = modkeys::details(d.line, page)
                    .into_iter()
                    .enumerate()
                    .filter(|(n, _)| chosen(*n))
                    .map(|(_, p)| p)
                    .collect();
                self.keys.replace(page, keys, &with);
            }
        }
    }
}

/// Every tool our palette has, by kind (the first sub tool of each kind, in the palette's order).
pub fn listed(e: &Editor) -> Vec<(String, Kind)> {
    use super::palettes::{CORRECT_SUBS, OPERATION_SUBS, SLOTS};
    use crate::editor::{comic, figures, frames, rulers};
    let mut out: Vec<(String, Kind)> = Vec::new();
    let mut add = |tool: &str, sub: &str, k: Option<Kind>| {
        if let Some(k) = k
            && !out.iter().any(|(_, o)| *o == k)
        {
            out.push((format!("{tool}: {sub}"), k));
        }
    };
    for slot in SLOTS.iter() {
        match (slot.tool, slot.mode) {
            (Some(name), _) => {
                let Some(t) = e.tools().tools.iter().find(|t| t.name == name) else { continue };
                for s in t.groups.iter().flat_map(|g| g.sub_tools.iter()) {
                    add(slot.name, &s.name, Some(modkeys::sub_tool_kind(s)));
                }
            }
            (None, ToolMode::Operation(_)) => {
                for (i, (sub, _)) in OPERATION_SUBS.iter().enumerate() {
                    add(slot.name, sub, modkeys::kind_in_hand(e, ToolMode::Operation(i as u8)));
                }
            }
            (None, ToolMode::Figure(_)) => {
                for (i, sub) in figures::FIGURE_SUBS.iter().enumerate() {
                    add(slot.name, sub, modkeys::kind_in_hand(e, ToolMode::Figure(i as u8)));
                }
            }
            (None, ToolMode::Balloon(_)) => {
                for (i, sub) in comic::BALLOON_SUBS.iter().enumerate() {
                    add(slot.name, sub, modkeys::kind_in_hand(e, ToolMode::Balloon(i as u8)));
                }
                for (i, sub) in frames::FRAME_SUBS.iter().enumerate() {
                    add(slot.name, sub, modkeys::kind_in_hand(e, ToolMode::Frame(i as u8)));
                }
                for (i, (_, sub)) in comic::STREAM_SUBS.iter().enumerate() {
                    add(slot.name, sub, modkeys::kind_in_hand(e, ToolMode::Stream(i as u8)));
                }
            }
            (None, ToolMode::Ruler(_)) => {
                for (i, sub) in rulers::RULER_KINDS.iter().enumerate() {
                    add(slot.name, sub, modkeys::kind_in_hand(e, ToolMode::Ruler(i as u8)));
                }
            }
            (None, ToolMode::Correct(_)) => {
                for (i, (sub, _)) in CORRECT_SUBS.iter().enumerate() {
                    add(slot.name, sub, modkeys::kind_in_hand(e, ToolMode::Correct(i as u8)));
                }
            }
            (None, ToolMode::Hand) => {
                for (sub, mode) in [("Hand", ToolMode::Hand), ("Rotate", ToolMode::Rotate), ("Zoom", ToolMode::Zoom)] {
                    add(slot.name, sub, modkeys::kind_in_hand(e, mode));
                }
            }
            (None, ToolMode::Eyedropper) => add(slot.name, "Obtain display color", modkeys::kind_in_hand(e, slot.mode)),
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
    out.text(title, "Modifier Key Settings", TEXT, th.text_dim, Align::Centre);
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
        let names: Vec<&str> = set.iter().filter(|p| p.line().is_some_and(Line::detailed)).map(|p| p.name()).collect();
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

/// Draws detail dialog `detail` of dialog `d` in `r`.
fn draw_detail(out: &mut Out, r: R, d: &ModifierKeysDialog, detail: &Detail, th: &Theme, ui: Option<&mut Ui>) {
    let at = |x: f32, y: f32, w: f32, h: f32| client(r, x, y, w, h);
    out.hit(r, Hit::Block);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    let (title, _) = r.split_top(CLIENT.1);
    out.rect(title, th.header);
    out.text(title, detail.title(), TEXT, th.text_dim, Align::Centre);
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
        let content = names.len() as f32 * PICKER_ROW;
        let offset = match ui {
            Some(ui) => super::palettes::scroll_list(out, ui, ScrollId::ModifierKeysTools, view, content, th),
            None => 0.0,
        };
        out.clip(view);
        for (i, name) in names.iter().enumerate() {
            let row = R::new(view.x, view.y + i as f32 * PICKER_ROW - offset, view.w, PICKER_ROW);
            if row.bottom() < view.y || row.y > view.bottom() {
                continue;
            }
            if detail.ticked.get(i).copied().unwrap_or(false) {
                out.rect(row, th.chosen_row);
            }
            out.text(R::new(row.x + 8.0, row.y, row.w - 16.0, row.h), name.clone(), TEXT, th.text, Align::Left);
            out.hit(row, Hit::Act(Action::ModifierKeysDetailItem(i as u8)));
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
        out.hit(b, Hit::Act(Action::ModifierKeysDetailItem(i as u8)));
    }
}
