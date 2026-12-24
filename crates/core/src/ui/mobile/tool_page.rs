//! The phone layout's tool pages (measured on the phone, 2.57 px a unit): a press on the tool in hand
//! opens "Select tool" over the whole screen, the tools two across down the left in their groups, a
//! divider, the tool's sub tool palette at the right and a wide Close; a press on a tool or a sub tool
//! takes it and the page stays; a press on the sub tool in hand again opens "Edit tool properties",
//! the sub tool's settings as the Tool Settings palette shows them, over the same ground.

use super::super::Ui;
use super::super::draw::{Out, R};
use super::super::hits::{Action, Hit, ScrollId};
use super::super::layout::Palette;
use super::super::palettes::{self, SLOTS};
use super::super::theme::Theme;
use super::form;
use super::px;
use crate::editor::Editor;
use crate::touch::{ToolMode, Touches};

/// Which tool page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolPage {
    /// Select tool: the tools and the tool's sub tools.
    Select,
    /// Edit tool properties: the sub tool in hand's settings.
    Properties,
}

/// The room between the title bar and the panels (measured 40 px), and between the panels and Close
/// (66 px).
pub const TOP: f32 = px(40.0);
pub const OVER_CLOSE: f32 = px(66.0);
/// The tools' column: 40 px in, 156 px wide, two cells 78 px across, rows 75.5 px apart, a 3 px line
/// after each group (measured; the rows 75, 75.5 and 75 px in the three groups).
pub const COLUMN: (f32, f32) = (px(40.0), px(156.0));
pub const CELL: (f32, f32) = (px(78.0), px(75.5));
pub const GROUP_LINE: f32 = px(3.0);
/// The tool in hand's box (measured 72 px, its rim 1 px `#AEAEAE`, from 2 px under the row's top).
pub const CHOSEN: f32 = px(72.0);
const CHOSEN_DOWN: f32 = px(2.0);
const CHOSEN_RIM: u32 = 0xAEAEAE;
/// The tools' icons (their ink about 45 px: GUESS the size, as the edit bar's).
const ICON: f32 = px(48.0);
/// The divider between the column and the sub tools (measured 51 px; its mark three dots in the
/// middle: GUESS their size, 5 px dots 9 px apart).
pub const DIVIDER: f32 = px(51.0);
const DOT: f32 = px(5.0);
const DOT_STEP: f32 = px(14.0);

/// The page's parts in `a`: the tools' column, the sub tools' panel (or the settings' panel, the
/// whole width inside the sides) and the divider between.
pub fn panels(a: R) -> (R, R, R) {
    let (close_h, side, _) = form::FOOT;
    let top = a.y + form::TITLE + TOP;
    let bottom = a.bottom() - side - close_h - OVER_CLOSE;
    let h = (bottom - top).max(1.0);
    let (in_x, w) = COLUMN;
    let column = R::new(a.x + in_x, top, w.min(a.w / 3.0), h);
    let divider = R::new(column.right(), top, DIVIDER, h);
    let subs = R::new(divider.right(), top, (a.right() - in_x - divider.right()).max(1.0), h);
    (column, divider, subs)
}

/// The settings' panel of Edit tool properties.
pub fn settings_panel(a: R) -> R {
    let (column, _, subs) = panels(a);
    R::new(column.x, column.y, (subs.right() - column.x).max(1.0), column.h)
}

/// The cell of tool slot `i` in `column` (its row counted with the lines of the groups above it).
pub fn cell(column: R, i: usize) -> R {
    let (w, h) = CELL;
    let mut y = column.y;
    let mut k = 0;
    for (j, s) in SLOTS.iter().enumerate() {
        if j == i {
            break;
        }
        k += 1;
        if s.group_end {
            // a group's odd last tool keeps its row to itself
            y += (k as f32 / 2.0).ceil() * h + GROUP_LINE;
            k = 0;
        }
    }
    let row = (k / 2) as f32;
    R::new(column.x + (k % 2) as f32 * w, y + row * h, w, h)
}

/// How many sub tools stand side by side in `w` (measured: two in 793 px, six in 1867).
pub(crate) fn cells_across(w: f32) -> usize {
    ((w / px(300.0)) as usize).max(2)
}

/// Draws the tool page shown, over everything under the main menu.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, t: &Touches, th: &Theme) {
    let Some(page) = ui.mobile.tool_page else { return };
    let a = ui.area;
    let lk = form::look(ui.theme, th);
    let (title, close) = match page {
        ToolPage::Select => ("Select tool", Hit::Act(Action::ToolPage(0))),
        ToolPage::Properties => ("Edit tool properties", Hit::Act(Action::ToolPage(1))),
    };
    form::ground(out, a, title, close, th);
    form::foot(out, a, &[("Close", close)], &lk, th);
    if page == ToolPage::Properties {
        let from = out.shapes.len();
        palettes::draw(out, ui, e, t, Palette::ToolSettings, settings_panel(a), th);
        super::small_words(&mut out.shapes, from);
        super::late_bars(out, ui);
        return;
    }
    let (column, divider, subs) = panels(a);
    out.rect(column, th.list);
    // on the phone's side they don't fit: they scroll, a bar at the right (measured)
    let content = cell(column, SLOTS.len().saturating_sub(1)).bottom() - column.y;
    let off = palettes::scroll_list(out, ui, ScrollId::Tools, column, content, th);
    out.clip(column);
    let column = R { y: column.y - off, ..column };
    for (i, s) in SLOTS.iter().enumerate() {
        let c = cell(column, i);
        if s.group_end && i + 1 < SLOTS.len() {
            // the line under the group's last row
            let below = cell(column, i + 1);
            out.rect(R::new(column.x, below.y - GROUP_LINE, column.w, GROUP_LINE), th.splitter);
        }
        if ui.slot == i as u8 {
            let b = R::new(c.x + (c.w - CHOSEN) / 2.0, c.y + CHOSEN_DOWN, CHOSEN, CHOSEN.min(c.h));
            out.rimmed(b, CHOSEN_RIM, th.chosen_row, 1.0 / ui.density.max(0.01), 0.0, 0.0);
        }
        // (downloads isn't built: greyed, no press)
        let live = s.tool.is_some() || s.mode != ToolMode::Draw;
        out.icon(c, s.icon, ICON, if live { th.icon } else { th.icon_disabled });
        if live {
            out.hit(c, Hit::Tool(i as u8));
        }
    }
    out.unclip();
    let (cx, cy) = (divider.x + divider.w / 2.0, divider.y + divider.h / 2.0);
    for k in [-1.0, 0.0, 1.0] {
        out.round(R::new(cx - DOT / 2.0, cy + k * DOT_STEP - DOT / 2.0, DOT, DOT), th.icon, DOT / 2.0);
    }
    palettes::draw(out, ui, e, t, Palette::ToolGroup, subs, th);
    super::late_bars(out, ui);
}

/// Where a sub tool dragged to `x`, `y` lands among the cells: before the one whose left half holds `x`
/// in the line at `y`, after the line's last past its middle, after them all under them.
pub(crate) fn cell_slot(hits: &[(R, Hit)], x: f32, y: f32) -> usize {
    let mut cells: Vec<(usize, R)> = hits
        .iter()
        .filter_map(|(r, h)| if let Hit::SubTool(i) = h { Some((usize::from(*i), *r)) } else { None })
        .collect();
    cells.sort_by_key(|(i, _)| *i);
    for (k, (i, r)) in cells.iter().enumerate() {
        if y >= r.bottom() {
            continue;
        }
        let last = cells.get(k + 1).is_none_or(|(_, n)| n.y > r.y + r.h / 2.0);
        if x < r.x + r.w / 2.0 {
            return *i;
        } else if last {
            return i + 1;
        }
    }
    cells.last().map_or(0, |(i, _)| i + 1)
}

impl Ui {
    /// The sub tools show in the phone's cells two across (Select tool: measured).
    pub(crate) fn tool_cells(&self) -> bool {
        self.mobile_shown() && self.mobile.tool_page == Some(ToolPage::Select)
    }

    /// A tool page button: 0 shuts the pages, 1 Select tool (Edit tool properties' Close goes back to
    /// it: GUESS), 2 Edit tool properties.
    pub(crate) fn tool_page(&mut self, k: u8) {
        self.mobile.tool_page = match k {
            1 => Some(ToolPage::Select),
            2 => Some(ToolPage::Properties),
            _ => None,
        };
        self.bump();
    }

    /// The system's back over a tool page: Edit tool properties goes back to Select tool, Select tool
    /// shuts (ours). False when no tool page shows.
    pub(crate) fn tool_page_back(&mut self) -> bool {
        match self.mobile.tool_page {
            Some(ToolPage::Properties) => self.tool_page(1),
            Some(ToolPage::Select) => self.tool_page(0),
            None => return false,
        }
        true
    }

    /// A press on sub tool `i` on Select tool: the one in hand pressed again opens Edit tool
    /// properties (measured) and is true; any other press is the palette's.
    pub(crate) fn tool_page_again(&mut self, e: &Editor, i: u16) -> bool {
        if self.mobile.tool_page != Some(ToolPage::Select) {
            return false;
        }
        let held = if palettes::slot_mode(self.slot) == ToolMode::Draw {
            e.tools().tool().and_then(|tool| tool.groups.get(tool.selected)).map(|g| g.selected)
        } else {
            Some(usize::from(self.mode_sub))
        };
        if held != Some(usize::from(i)) {
            return false;
        }
        self.tool_page(2);
        true
    }
}
