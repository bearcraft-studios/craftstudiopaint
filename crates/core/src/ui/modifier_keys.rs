//! Modifier Key Settings (File › Modifier Key Settings..., Ctrl+Shift+Alt+Y, and the tool group
//! palette's menu): the general settings or a tool's own, each of the four keys' fifteen
//! combinations with what it does, a list to change it, Reset, OK and Cancel.
//!
//! - Its parts' names are the reference's control names (General settings, Tool-specific
//!   settings, Tool, Select tool, Input process, Output process, the keys' columns, Reset).
//! - A tool's page shows the kind of the tool chosen under Select tool (the sub tool in hand's
//!   when opened from the tool group palette's menu, GUESS); a combination it has no setting of its
//!   own for shows the general one's, dimmed. Changing it gives the tool's kind its own.
//! - Reset asks first (the reference asks), then puts every setting back as shipped; nothing is
//!   kept until OK.
//! - **GUESS (not measured):** its size and layout, the combinations' order, the lists' lines, the
//!   question's words and look; the mouse's and pen's rows (Mouse, Pen/Gesture) aren't shown.

use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, Hit};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use crate::editor::Editor;
use crate::modkeys::{self, COMBINATIONS, Kind, ModifierKeys, Process};
use crate::touch::ToolMode;

/// Its size, units (GUESS).
pub const SIZE: (f32, f32) = (620.0, 600.0);
/// The pages' list's width, the rows' height and the keys' columns' width (GUESS).
pub const PAGES_W: f32 = 160.0;
pub const ROW: f32 = 26.0;
pub const KEY_W: f32 = 46.0;
/// The Select tool list's number (the combinations' rows are 0 to 14).
pub const TOOL_LIST: u8 = 100;
/// The question before Reset (our own words).
pub const RESET_TEXT: &str = "Put every modifier key back as it first was? Changes made here are lost.";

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
    /// Reset asked: the question shows over the dialog until it is answered.
    pub asking: bool,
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
        ModifierKeysDialog { keys: e.prefs().modifier_keys.clone(), tool_page, tools, kind, tool, asking: false }
    }

    /// The kind the page shows (none: the general page).
    fn page_kind(&self) -> Option<Kind> {
        self.tool_page.then_some(self.kind)
    }

    /// What combination `keys` shows: its setting, and whether it is the page's own (a tool page's
    /// combination without one shows the general setting).
    pub fn shown(&self, keys: u32) -> (Process, bool) {
        match self.page_kind() {
            Some(k) => match self.keys.own(Some(k), keys) {
                Some(p) => (p, true),
                None => (self.keys.general(keys).unwrap_or(Process::None), false),
            },
            None => (self.keys.general(keys).unwrap_or(Process::None), true),
        }
    }

    /// List `list`'s lines and the one lit: a combination's processes, or Select tool's tools.
    pub fn choices(&self, list: u8) -> (Vec<String>, Option<usize>) {
        if list == TOOL_LIST {
            let names = self.tools.iter().map(|(n, _)| n.clone()).collect();
            return (names, self.tools.iter().position(|(_, k)| *k == self.kind));
        }
        let Some(keys) = COMBINATIONS.get(usize::from(list)) else { return (Vec::new(), None) };
        let options = modkeys::choices(self.page_kind());
        let now = self.shown(*keys).0;
        (options.iter().map(|p| p.name().to_owned()).collect(), options.iter().position(|p| *p == now))
    }

    /// Line `i` of list `list` chosen.
    pub fn choose(&mut self, list: u8, i: usize) {
        if list == TOOL_LIST {
            if let Some((name, k)) = self.tools.get(i) {
                self.kind = *k;
                self.tool = name.clone();
            }
            return;
        }
        let (Some(keys), Some(p)) =
            (COMBINATIONS.get(usize::from(list)), modkeys::choices(self.page_kind()).get(i).copied())
        else {
            return;
        };
        self.keys.set(self.page_kind(), *keys, p);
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

/// Where the combinations' rows start, under the dialog's top (GUESS): after the tool's three
/// lines on its page.
fn grid_top(d: &ModifierKeysDialog) -> f32 {
    if d.tool_page { 24.0 + 12.0 + 3.0 * 28.0 + 8.0 } else { 24.0 + 12.0 }
}

/// Draws the dialog in `r`.
pub fn draw(out: &mut Out, r: R, d: &ModifierKeysDialog, th: &Theme) {
    out.hit(r, Hit::Block);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    let (title, body) = r.split_top(24.0);
    out.rect(title, th.header);
    out.text(title, "Modifier Key Settings", TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    let body = body.inset(12.0);
    // the pages
    let pages = R::new(body.x, body.y, PAGES_W, 2.0 * ROW + 2.0);
    out.rect(pages, th.list);
    out.outline(pages, th.splitter, 1.0, 0.0);
    for (i, (name, tool)) in [("General settings", false), ("Tool-specific settings", true)].into_iter().enumerate() {
        let row = R::new(pages.x + 1.0, pages.y + 1.0 + i as f32 * ROW, pages.w - 2.0, ROW);
        if d.tool_page == tool {
            out.rect(row, th.chosen_row);
        }
        out.text(R::new(row.x + 8.0, row.y, row.w - 12.0, row.h), name, TEXT, th.text, Align::Left);
        out.hit(row, Hit::Act(Action::ModifierKeysPage(tool)));
    }
    let x = body.x + PAGES_W + 12.0;
    let w = body.right() - x;
    let line = |out: &mut Out, y: f32, label: &str, value: &str| {
        out.text(R::new(x, y, 110.0, 24.0), label, TEXT, th.text, Align::Right);
        out.text(R::new(x + 118.0, y, w - 118.0 - 116.0, 24.0), value, TEXT, th.text, Align::Left);
    };
    if d.tool_page {
        line(out, body.y, "Tool:", &d.tool);
        let pick = R::new(body.right() - 110.0, body.y, 110.0, 24.0);
        out.round(pick, th.field, 2.0);
        out.text(pick, "Select tool", TEXT, th.text, Align::Centre);
        out.hit(pick, Hit::Choice(ChoiceId::AdjustList(TOOL_LIST)));
        line(out, body.y + 28.0, "Input process:", modkeys::input_name(d.kind));
        line(out, body.y + 56.0, "Output process:", modkeys::output_name(d.kind));
    }
    // the keys' columns, then what each combination does
    let top = r.y + grid_top(d);
    for (i, name) in ["Ctrl", "Shift", "Alt", "Space"].iter().enumerate() {
        out.text(R::new(x + i as f32 * KEY_W, top, KEY_W, 22.0), *name, TEXT, th.text_dim, Align::Centre);
    }
    let settings_x = x + 4.0 * KEY_W + 6.0;
    out.text(R::new(settings_x, top, w, 22.0), "Settings", TEXT, th.text_dim, Align::Left);
    let bits = [modkeys::CTRL, modkeys::SHIFT, modkeys::ALT, modkeys::SPACE];
    for (row, keys) in COMBINATIONS.iter().enumerate() {
        let y = top + 22.0 + row as f32 * ROW;
        if row % 2 == 1 {
            out.rect(R::new(x, y, w, ROW), th.list);
        }
        for (i, b) in bits.iter().enumerate() {
            if keys & b != 0 {
                out.icon(R::new(x + i as f32 * KEY_W, y, KEY_W, ROW), Icon::Check, 13.0, th.text);
            }
        }
        let (p, own) = d.shown(*keys);
        let cell = R::new(settings_x, y + 2.0, body.right() - settings_x, ROW - 4.0);
        out.round(cell, th.field, 2.0);
        let ink = if own { th.text } else { th.text_disabled };
        out.text(R::new(cell.x + 6.0, cell.y, cell.w - 26.0, cell.h), p.name(), TEXT, ink, Align::Left);
        out.icon(R::new(cell.right() - 20.0, cell.y, 18.0, cell.h), Icon::ChevronDown, 12.0, th.icon);
        out.hit(cell, Hit::Choice(ChoiceId::AdjustList(row as u8)));
    }
    // Reset at the left, OK and Cancel at the right
    let by = body.bottom() - 25.0;
    super::adjust::button(out, R::new(body.x, by, 80.0, 25.0), "Reset", Some(Action::ModifierKeysReset), false, th);
    let cancel = R::new(body.right() - 80.0, by, 80.0, 25.0);
    super::adjust::button(out, R::new(cancel.x - 88.0, by, 80.0, 25.0), "OK", Some(Action::DialogOk), true, th);
    super::adjust::button(out, cancel, "Cancel", Some(Action::DialogCancel), false, th);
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
}
