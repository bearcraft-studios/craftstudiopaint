//! Command Bar Settings (the command bar's last button, and the menus' "Command Bar Settings..."):
//! which commands the list shows, the tree of the menus' lines, Close, the buttons that change the
//! bar, Restore default layout and a note at the foot. The bar takes no new buttons yet, so the
//! buttons that would change it stay greyed.
//!
//! Measured on the tablet app in landscape (2.5 px a unit, from the dialog's top left): 1226 x 1323
//! px, centred under the status bar on whole pixels; the frame and title bar as the tablet's other
//! dialogs; the list's source dropdown 500 x 63 px at 38 x 85, Close 400 x 63 at 788 x 85 (the
//! default's blue); the tree 725 x 975 at 38 x 173 (`#3F3F3F`) with its scroll track always shown
//! (13 px, a pixel inside the tree), rows 64 px tall each over a one-pixel `#222222` line; the
//! bar's buttons 400 x 63 from 210 px down, 75 apart, greyed (`#535353`, words `#989898`); Restore
//! default layout lit at 635; an info square (70 px, `#B2B2B2`) at 43 x 1178 with three lines after
//! it from 137 px in, 34 apart.

use super::Ui;
use super::dialog::{
    ASK_BODY, ASK_BUTTON, ASK_DEFAULT, ASK_DEFAULT_TEXT, ASK_FRAME, ASK_RIM, ASK_TITLE, ASK_TITLE_BOLD, CLOSE_INK,
    TABLET_FRAME, TABLET_TEXT, TABLET_TITLE_TEXT,
};
use super::draw::{Align, GLYPH_SCALE, Out, R};
use super::hits::{Action, ChoiceId, Hit, ScrollId};
use super::icons::Icon;
use super::layout::{DEVICE_LINE, TEXT};
use super::menus::{self, Item};
use super::theme::Theme;
use crate::editor::Editor;

/// The lists the dialog takes commands from (measured, in its dropdown's order).
pub const SOURCES: [&str; 6] =
    ["Menu commands", "Pop-up palettes", "Options", "Tools", "Auto actions", "Drawing color"];

/// Its size, px at 2.5 a unit (measured on the tablet: its frame and title bar included); the
/// desktop's isn't measured: the same in units.
pub const SIZE: (f32, f32) = (1226.0, 1323.0);

/// The tree's rows (measured): 64 px tall, a 65 px pitch (each over its line), from a pixel under
/// the tree's top.
pub const ROW: f32 = 64.0;
pub const PITCH: f32 = 65.0;
/// How far each level down stands further in (measured: an opened menu's lines' chevrons and words
/// 38 px further in than the menus').
pub const INDENT: f32 = 38.0;
/// Where a row's words start (px from the tree's left, before the indent): after a chevron (measured
/// 43 px to the ink), and a line with none (49 px a level down).
pub const WORDS_AFTER_CHEVRON: f32 = 42.0;
pub const WORDS_ALONE: f32 = 10.0;
/// The chevrons' middles (measured: a shut one's ink 13 x 23 px, its middle 24.5 px in; an open
/// one's 23 x 13, 21.5 px in), and the size that draws our chevron's ink 23 px long.
pub const CHEVRON_SHUT: f32 = 24.5;
pub const CHEVRON_OPEN: f32 = 21.5;
pub const CHEVRON_SIZE: f32 = 23.0 / 2.5 / (GLYPH_SCALE * 9.6 / 24.0);
/// The line under a row of a level down starts this far in (measured: 47 px a level down; a menu's
/// own line right across).
pub const LINE_IN: f32 = 9.0;
/// The line between the rows (measured).
pub const TREE_LINE: u32 = 0x222222;
/// The greyed buttons (measured): no rim, their words dim.
pub const GREYED: u32 = 0x535353;
pub const GREYED_TEXT: u32 = 0x989898;
/// The info square (measured).
pub const INFO: u32 = 0xB2B2B2;

/// The note at the foot: what the buttons do, in our words.
pub const NOTE: [&str; 3] = [
    "Pick a command in the list and press [Add] to put it on the",
    "Command Bar, or drag it there. To take a button off, pick it",
    "on the Command Bar and press [Delete].",
];

/// The dialog's state: the list shown, the tree's open lines and the line chosen (each line by its
/// place at each level down).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarSettings {
    pub source: usize,
    pub open: Vec<Vec<u16>>,
    pub chosen: Option<Vec<u16>>,
}

/// One row of the tree as shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub depth: u8,
    pub path: Vec<u16>,
    /// It holds lines of its own (a chevron before it).
    pub parent: bool,
    pub open: bool,
}

impl BarSettings {
    /// List `i` shown from the dropdown: nothing open or chosen in it yet.
    pub fn choose_source(&mut self, i: usize) {
        if i < SOURCES.len() {
            self.source = i;
            self.open.clear();
            self.chosen = None;
        }
    }

    /// A press on `row`: a line holding others opens or shuts, any other is chosen.
    pub fn press(&mut self, row: &Row) {
        if row.parent {
            match self.open.iter().position(|p| *p == row.path) {
                Some(k) => {
                    self.open.remove(k);
                }
                None => self.open.push(row.path.clone()),
            }
        } else {
            self.chosen = Some(row.path.clone());
        }
    }
}

/// A menu's line the tree shows: not a separator, a list of files or documents, or a placeholder.
fn kept(it: &Item) -> bool {
    !it.separator
        && !matches!(it.action, Some(Action::OpenRecent(_) | Action::SwitchDoc(_)))
        && menus::tablet_words(&it.label) != "Recent"
        && !(it.action == Some(Action::Nothing) && it.label.starts_with('('))
}

/// A line's words in the tree (measured: without the "..." of a line that opens a dialog).
pub fn words(label: &str) -> String {
    label.strip_suffix("...").unwrap_or(label).to_owned()
}

fn branch(label: String, sub: Vec<Item>) -> Item {
    Item { label, keys: "", action: None, enabled: true, checked: false, sub, separator: false }
}

/// The commands of list `source` as a tree: the menus' (on the tablet its own menu first, named
/// after the app in capitals as measured; then the menu bar's), none yet from the other lists.
pub(crate) fn tree(ui: &Ui, e: &Editor, source: usize) -> Vec<Item> {
    if source != 0 {
        return Vec::new();
    }
    let mut v = Vec::new();
    if !ui.desktop {
        v.push(branch(crate::APP_NAME.to_uppercase(), super::build::menu_items(ui, e, super::LOGO_MENU)));
    }
    for (i, title) in menus::TITLES.iter().enumerate() {
        let label = if ui.desktop { (*title).to_owned() } else { menus::tablet_words(title) };
        let index = u8::try_from(i).unwrap_or(u8::MAX);
        v.push(branch(label, super::build::menu_items(ui, e, index)));
    }
    v
}

/// The rows a tree shows with lines `open` opened.
pub(crate) fn rows(tree: &[Item], open: &[Vec<u16>]) -> Vec<Row> {
    fn walk(items: &[Item], depth: u8, path: &mut Vec<u16>, open: &[Vec<u16>], out: &mut Vec<Row>) {
        for (i, it) in items.iter().filter(|it| kept(it)).enumerate() {
            path.push(u16::try_from(i).unwrap_or(u16::MAX));
            let parent = !it.sub.is_empty();
            let here: &[u16] = path;
            let is_open = parent && open.iter().any(|p| p.as_slice() == here);
            out.push(Row { label: words(&it.label), depth, path: path.clone(), parent, open: is_open });
            if is_open {
                walk(&it.sub, depth.saturating_add(1), path, open, out);
            }
            path.pop();
        }
    }
    let mut out = Vec::new();
    walk(tree, 0, &mut Vec::new(), open, &mut out);
    out
}

/// The rows dialog `d` shows.
pub(crate) fn shown(ui: &Ui, e: &Editor, d: &BarSettings) -> Vec<Row> {
    rows(&tree(ui, e, d.source), &d.open)
}

/// How a button looks.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Default,
    Lit,
    Greyed,
}

/// Draws the dialog in `r` (see `Dialog::rect_on`).
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, d: &BarSettings, th: &Theme) {
    let tablet = ui.work.app;
    let u = |px: f32| px / 2.5;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + u(x), r.y + u(y), u(w), u(h));
    // one device pixel (the desktop's at 150 %)
    let l = if tablet { DEVICE_LINE } else { 1.0 / 1.5 };
    let ts = if tablet { TABLET_TEXT } else { TEXT };
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, ASK_FRAME);
    let frame = if tablet { TABLET_FRAME } else { 1.0 };
    out.rect(R::new(r.x + frame, r.y + u(60.0), r.w - 2.0 * frame, r.h - u(60.0) - frame), ASK_BODY);
    // the title bold, as the tablet's other dialogs': the words twice, 1.1 px apart
    for dx in [-ASK_TITLE_BOLD / 2.0, ASK_TITLE_BOLD / 2.0] {
        out.text(at(dx, 0.0, SIZE.0, 60.0), "Command Bar Settings", TABLET_TITLE_TEXT, ASK_TITLE, Align::Centre);
    }
    // the close mark (measured: 23 px of ink, its middle 35 px from the right and 25 down)
    let close = at(SIZE.0 - 35.0 - 30.0, 0.0, 60.0, 50.0);
    out.icon(close, Icon::Close, u(23.0) / (GLYPH_SCALE * CLOSE_INK), th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    // the list's source: its words centred left of the chevron (27 px of ink, 22.5 px from the right)
    let source = at(38.0, 85.0, 500.0, 63.0);
    let listing = ui.popup.as_ref().is_some_and(|p| p.choice == ChoiceId::BarSource);
    out.rect(source, ASK_RIM);
    out.rect(source.inset(l), if listing { th.chosen } else { ASK_BUTTON });
    let name = SOURCES.get(d.source).copied().unwrap_or(SOURCES[0]);
    out.text(at(38.0, 85.0, 464.0, 63.0), name, ts, th.text, Align::Centre);
    let chevron = at(538.0 - 22.5 - 20.0, 85.0, 40.0, 63.0);
    out.icon(chevron, Icon::ChevronDown, u(27.0) / (GLYPH_SCALE * 9.6 / 24.0), 0xBFBFBF);
    out.hit(source, Hit::Choice(ChoiceId::BarSource));
    button(out, at(788.0, 85.0, 400.0, 63.0), "Close", Look::Default, Some(Action::DialogCancel), ts, l, th);
    // the tree, its scroll track shown even while everything fits (measured)
    let list = at(38.0, 173.0, 725.0, 975.0);
    out.rect(list, th.list);
    let view = R::new(list.x, list.y + l, list.w - l, list.h - 2.0 * l);
    let track = u(13.0);
    if tablet {
        out.rect(R::new(view.right() - track, view.y, track, view.h), th.scroll_track);
    }
    let rows = shown(ui, e, d);
    let content = rows.len() as f32 * u(PITCH);
    let offset = super::palettes::scroll_list(out, ui, ScrollId::BarSettings, view, content, th);
    let width = view.w - track;
    out.clip(R::new(view.x, view.y, width, view.h));
    for (i, row) in rows.iter().enumerate() {
        let y = view.y + i as f32 * u(PITCH) - offset;
        if y + u(PITCH) < view.y {
            continue;
        }
        if y > view.bottom() {
            break;
        }
        let box_ = R::new(view.x, y, width, u(ROW));
        let indent = u(INDENT) * f32::from(row.depth);
        if d.chosen.as_ref() == Some(&row.path) {
            out.rect(box_, th.chosen_row);
        }
        if row.parent {
            let (icon, mid) =
                if row.open { (Icon::ChevronDown, CHEVRON_OPEN) } else { (Icon::ChevronRight, CHEVRON_SHUT) };
            out.icon(R::new(view.x + indent + u(mid) - u(20.0), y, u(40.0), box_.h), icon, CHEVRON_SIZE, th.text);
        }
        let x = view.x + indent + u(if row.parent { WORDS_AFTER_CHEVRON } else { WORDS_ALONE });
        out.text(R::new(x, y, (box_.right() - x).max(0.0), box_.h), row.label.clone(), ts, th.text, Align::Left);
        // the line under it as far in as the next row's (measured: under an opened menu's name
        // already in by its lines' 47 px; a menu's own line right across)
        let next = rows.get(i + 1).map_or(row.depth, |n| n.depth);
        let line_in = if next == 0 { 0.0 } else { u(LINE_IN + INDENT * f32::from(next)) };
        out.rect(R::new(view.x + line_in, y + u(ROW), width - line_in, l), TREE_LINE);
        out.hit(box_, Hit::BarRow(u16::try_from(i).unwrap_or(u16::MAX)));
    }
    out.unclip();
    // the buttons that change the bar: greyed while it takes no new buttons; Restore default
    // layout lit (the bar stands as it was made)
    for (k, label) in ["Add", "Settings", "Delete", "Add Separator", "Insert into group"].iter().enumerate() {
        let b = at(788.0, 210.0 + 75.0 * k as f32, 400.0, 63.0);
        button(out, b, label, Look::Greyed, None, ts, l, th);
    }
    button(out, at(788.0, 635.0, 400.0, 63.0), "Restore default layout", Look::Lit, Some(Action::Nothing), ts, l, th);
    // the note: an "i" cut out of a rounded square, three lines after it
    out.round(at(43.0, 1178.0, 70.0, 70.0), INFO, u(9.0));
    out.round(at(43.0 + 29.5, 1178.0 + 9.5, 11.0, 11.0), ASK_BODY, u(5.5));
    out.rect(at(43.0 + 30.0, 1178.0 + 25.0, 10.0, 35.0), ASK_BODY);
    for (k, line) in NOTE.iter().enumerate() {
        out.text(at(137.0, 1171.5 + 34.0 * k as f32, 1050.0, 34.0), *line, ts, th.text, Align::Left);
    }
}

/// One of the dialog's buttons: the default's blue, lit, or greyed (no rim, dim words).
#[allow(clippy::too_many_arguments)]
fn button(out: &mut Out, b: R, label: &str, look: Look, action: Option<Action>, ts: f32, l: f32, th: &Theme) {
    match look {
        Look::Greyed => out.rect(b, GREYED),
        Look::Default | Look::Lit => {
            out.rect(b, ASK_RIM);
            out.rect(b.inset(l), if look == Look::Default { ASK_DEFAULT } else { ASK_BUTTON });
        }
    }
    let ink = match look {
        Look::Default => ASK_DEFAULT_TEXT,
        Look::Lit => th.text,
        Look::Greyed => GREYED_TEXT,
    };
    out.text(b, label, ts, ink, Align::Centre);
    if let Some(a) = action {
        out.hit(b, Hit::Act(a));
    }
}
