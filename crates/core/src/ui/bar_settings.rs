//! Command Bar Settings (the command bar's last button, and the menus' "Command Bar Settings..."):
//! which commands the list shows, the tree of the menus' lines, Close, the buttons that change the
//! bar, Restore default layout and a note at the foot. While it shows, a press on a bar button
//! chooses it: Delete takes it off and Add Separator puts a line after it; Restore default layout
//! puts the bar back as made; the bar as changed is kept in the preferences. Add, or a command line
//! dragged from the tree onto the bar, puts a command our pictures draw, or a tool, a tool group or a
//! sub tool from the Tools list, on it. Its buttons' settings
//! and groups are not built yet (those buttons stay greyed). The same dialog, titled Selection
//! Launcher Settings (the launcher's last button, View's line), does all of it for the selection
//! launcher, kept apart in the preferences.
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
use super::dialog::{CLOSE_INK, TABLET_FRAME, TABLET_TEXT, ask_look};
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

/// The Tools list's place among [`SOURCES`].
pub const TOOLS: usize = 3;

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
/// The tree's chevrons, px (measured: a shut one's ink 13 x 23 px, its middle 24.5 px in; an open
/// one's 23 x 13, 21.5 px in; fitted pixel for pixel): two strokes `[width, reach, past]` 2.4 px
/// wide at 45 degrees, reaching 10.75 px each way from the tip, each running on 1 px past it.
pub const CHEVRON: [f32; 3] = [2.4, 10.75, 1.0];
/// A shut chevron's feet and tip, px in from the row's left, and its middle under the row's top.
pub const CHEVRON_SHUT: (f32, f32, f32) = (18.25, 29.0, 31.5);
/// An open chevron's middle, px in, and its feet and tip under the row's top.
pub const CHEVRON_OPEN: (f32, f32, f32) = (21.5, 28.25, 39.0);
/// The tablet's list boxes' chevron, px for a box 63 px tall (measured in the New dialog's lists and
/// this dialog's source list: 27 x 15 px of ink halfway down the box; fitted pixel for pixel): two
/// strokes `[width, reach, past, tip]` 2.9 px wide at 45 degrees, reaching 12.47 px up and out from
/// the tip, each running on 1.31 px past it, the tip 5.79 px under the ink's middle. A shorter box's
/// is as much smaller (the timelapse list's, 50 px tall: 21 x 12 px of ink).
pub const LIST_CHEVRON: [f32; 4] = [2.9, 12.47, 1.31, 5.79];
/// The box height [`LIST_CHEVRON`] is measured in, and its middle's distance from the box's right
/// edge, px (measured).
pub const LIST_CHEVRON_BOX: [f32; 2] = [63.0, 22.5];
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
/// The title's size (measured: capitals 24 px, stems 4 px, the words 343 px across, so lighter and
/// smaller than the other dialogs' titles): our face set once with capitals 24 px.
pub const TITLE_TEXT: f32 = 24.0 / 2.5 / 0.733;
/// The close mark's middle, px from the dialog's right and top (measured: its 23 px of ink on whole
/// pixels, 1847-1869 x 201-223 with the dialog at 667 x 187).
pub const CLOSE_MID: (f32, f32) = (34.5, 25.5);
/// The dropdown's and the buttons' corners, px (measured: the corner pixel a quarter lit, its two
/// neighbours most of the way, with a rim or without).
pub const CORNER: f32 = 2.25;
/// The fill's corners in the rim, px (measured: the pixel inside the corner's two neighbours 60 %
/// fill).
pub const CORNER_IN: f32 = 1.5;
/// Where the note's first line's box starts, px under the dialog's top (measured: the lines'
/// baselines 1199, 1233 and 1267 px under it, x-height 15 px).
pub const NOTE_TOP: f32 = 1173.5;

/// The info mark's square's corners, px at its measured 70 px (fitted to the tablet's pixels: 15.25 px,
/// the same in Command Bar Settings and the New dialog; ours were 9).
pub const INFO_CORNER: f32 = 15.25;

/// The info mark in the square `b` (measured 70 px at 2.5 a unit, `#B2B2B2`): an "i" cut out of it in
/// `cut`, the dialog's grey under it: its dot 11 px round from 29.5 px in and 9.5 down, its stem 10 x
/// 35 px from 30 in and 25 down.
pub(crate) fn info_mark(out: &mut Out, b: R, cut: u32, th: &Theme) {
    let k = b.w / 70.0;
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(b.x + x * k, b.y + y * k, w * k, h * k);
    out.round(b, th.pick(INFO, th.icon), INFO_CORNER * k);
    out.round(at(29.5, 9.5, 11.0, 11.0), cut, 5.5 * k);
    out.rect(at(30.0, 25.0, 10.0, 35.0), cut);
}

/// The note at the foot: what the buttons do, in our words.
pub const NOTE: [&str; 3] = [
    "Pick a command in the list and press [Add] to put it on the",
    "Command Bar, or drag it there. To take a button off, pick it",
    "on the Command Bar and press [Delete].",
];

/// The note for the selection launcher (ours, as the command bar's).
pub const LAUNCHER_NOTE: [&str; 3] = [
    "Pick a command in the list and press [Add] to put it on the",
    "Selection Launcher, or drag it there. To take a button off,",
    "pick it on the Selection Launcher and press [Delete].",
];

/// The note for Quick Access (ours, as the command bar's).
pub const QUICK_NOTE: [&str; 3] = [
    "Pick a command in the list and press [Add] to put it in the",
    "Quick Access palette's set. To take one off, pick it in the",
    "palette and press [Delete].",
];

/// The bar the dialog changes: the command bar, or the selection launcher (the tablet app names
/// one dialog's titles for both, with Quick Access).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bar {
    #[default]
    Command,
    Launcher,
    /// The phone's command bar, kept apart from the other layouts' (they come with other buttons).
    Phone,
    /// The Quick Access palette's set shown (read: the same dialog, titled Quick Access Settings; its
    /// sets are the palette's own, `super::quick_access`).
    QuickAccess,
}

impl Bar {
    /// The dialog's title for this bar.
    pub fn title(self) -> &'static str {
        match self {
            Bar::Command | Bar::Phone => "Command Bar Settings",
            Bar::Launcher => "Selection Launcher Settings",
            Bar::QuickAccess => "Quick Access Settings",
        }
    }

    /// The bar as kept in the preferences (none: as made).
    pub fn kept(self, p: &crate::prefs::Prefs) -> Option<&[Vec<String>]> {
        match self {
            Bar::Command => p.command_bar.as_deref(),
            Bar::Phone => p.phone_bar.as_deref(),
            Bar::Launcher => p.selection_launcher.as_deref(),
            Bar::QuickAccess => None,
        }
    }

    /// Preferences `p` with this bar kept as `layout` (none: as made).
    pub fn keep(self, p: &crate::prefs::Prefs, layout: Option<Vec<Vec<String>>>) -> crate::prefs::Prefs {
        match self {
            Bar::Command => crate::prefs::Prefs { command_bar: layout, ..p.clone() },
            Bar::Phone => crate::prefs::Prefs { phone_bar: layout, ..p.clone() },
            Bar::Launcher => crate::prefs::Prefs { selection_launcher: layout, ..p.clone() },
            Bar::QuickAccess => p.clone(),
        }
    }

    /// This bar's groups of buttons as shown.
    pub(crate) fn groups(
        self,
        desktop: bool,
        phone: bool,
        p: &crate::prefs::Prefs,
    ) -> Vec<Vec<super::build::CommandButton>> {
        match self {
            Bar::Command => super::build::command_groups(desktop, self.kept(p)),
            Bar::Phone => super::build::phone_groups(desktop, self.kept(p), p.command_bar.as_deref()),
            Bar::Launcher => super::build::launcher_groups(self.kept(p), phone),
            // (a set may hold a command twice: nothing to leave out)
            Bar::QuickAccess => Vec::new(),
        }
    }

    /// This bar's layout as shown, each button by its key.
    pub fn layout(self, desktop: bool, phone: bool, p: &crate::prefs::Prefs) -> Vec<Vec<String>> {
        self.groups(desktop, phone, p).iter().map(|g| g.iter().map(|b| b.key.to_owned()).collect()).collect()
    }

    /// The bar's name in Restore default layout's question (read: the question names the bar it
    /// asks about).
    pub fn name(self) -> &'static str {
        match self {
            Bar::Command | Bar::Phone => "Command Bar",
            Bar::Launcher => "Selection Launcher",
            Bar::QuickAccess => "Quick Access",
        }
    }

    /// Preferences `p` with this bar back as it was at first (none: it is). The phone's is kept as shipped,
    /// or what was added to the other layouts' bar would come back.
    pub fn restored(self, p: &crate::prefs::Prefs) -> Option<crate::prefs::Prefs> {
        if self == Bar::Phone {
            let first = vec![super::build::PHONE_KEYS.iter().map(|k| (*k).to_owned()).collect()];
            return (p.phone_bar.as_ref() != Some(&first)).then(|| self.keep(p, Some(first)));
        }
        self.kept(p).is_some().then(|| self.keep(p, None))
    }
}

/// Restore default layout's question about `bar` (read: it asks first and puts the bar back only
/// on Yes; the buttons added go, the rest go back to their places; the words ours).
pub fn restore_lines(bar: Bar) -> [String; 2] {
    [
        format!("Put the {} back as it was at first?", bar.name()),
        "Buttons added are taken off and the rest go back to their places.".to_owned(),
    ]
}

/// The question's box in dialog `r` (ours: the dialog's colours, centred on it) and its Yes and No
/// buttons (read: a Yes / No box, Yes first; GUESS the default).
pub(crate) fn restore_rects(r: R) -> (R, [R; 2]) {
    let b = R::new(r.x + (r.w - 400.0) / 2.0, r.y + (r.h - 112.0) / 2.0, 400.0, 112.0);
    let button = |k: f32| R::new(b.right() - 176.0 + k * 88.0, b.bottom() - 36.0, 80.0, 24.0);
    (b, [button(0.0), button(1.0)])
}

/// Draws a question (`lines`, Yes and No) over the dialog `r`; nothing under it takes a press.
pub(crate) fn draw_question(out: &mut Out, r: R, lines: &[String], th: &Theme) {
    out.hit(r, Hit::Block);
    let (b, buttons) = restore_rects(r);
    out.rect_a(R::new(b.x + 3.0, b.y + 3.0, b.w, b.h), 0x5000_0000, 2.0);
    let look = ask_look(th);
    out.rect(b, look.body);
    out.outline(b, look.rim, 1.0, 0.0);
    out.hit(b, Hit::Block);
    for (k, line) in lines.iter().enumerate() {
        out.text(R::new(b.x + 16.0, b.y + 14.0 + 22.0 * k as f32, b.w - 32.0, 20.0), line, TEXT, th.text, Align::Left);
    }
    for ((label, action, yes), at) in
        [("Yes", Action::DialogOk, true), ("No", Action::DialogCancel, false)].into_iter().zip(buttons)
    {
        out.round(at, if yes { look.default } else { look.button }, 2.0);
        if th.is_light() {
            // (white on the light grey: its rim tells it is a button)
            out.outline(at, look.rim, 1.0, 2.0);
        }
        out.text(at, label, TEXT, if yes { look.default_text } else { th.text }, Align::Centre);
        out.hit(at, Hit::Act(action));
    }
}

/// The dialog's state: the list shown, the tree's open lines and the line chosen (each line by its
/// place at each level down).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarSettings {
    /// The bar it changes.
    pub bar: Bar,
    pub source: usize,
    pub open: Vec<Vec<u16>>,
    pub chosen: Option<Vec<u16>>,
    /// The bar's button chosen (pressed on the bar while the dialog shows): its group and its place.
    pub button: Option<(u8, u8)>,
    /// A tree line being dragged onto the bar (the note says a command can be dragged there).
    pub drag: Option<BarDrag>,
    /// Restore default layout's question showing (Yes: the bar as made; No: as it is).
    pub restore_ask: bool,
}

/// A button dragged to a bar: its key, its words, where the pointer is, and the bar it was on (none: from
/// the tree or a palette).
#[derive(Clone, Debug, PartialEq)]
pub struct BarDrag {
    pub key: &'static str,
    pub label: String,
    pub at: (f32, f32),
    pub from: Option<Bar>,
}

/// The key of the button Add would put on the bar: the chosen line's command, when our pictures draw
/// it and the bar doesn't hold it yet.
pub(crate) fn adding(ui: &Ui, e: &Editor, d: &BarSettings) -> Option<&'static str> {
    line_key(ui, e, d, d.chosen.as_ref()?)
}

/// The key of the button tree line `path` would put on the bar (Add, or dragged there): its command,
/// when our pictures draw it and the bar doesn't hold it yet.
pub(crate) fn line_key(ui: &Ui, e: &Editor, d: &BarSettings, path: &[u16]) -> Option<&'static str> {
    // (Quick Access's other lists are its own: `quick_adding`)
    if d.bar == Bar::QuickAccess && d.source != 0 {
        return None;
    }
    let key = super::build::button_key(item(&tree(ui, e, d.source), path)?.action?)?;
    let groups = d.bar.groups(ui.desktop, ui.mobile_shown(), e.prefs());
    (!groups.iter().flatten().any(|b| b.key == key)).then_some(key)
}

/// The line at `path` (its place at each level down) of a tree as [`rows`] shows it.
pub(crate) fn item<'a>(tree: &'a [Item], path: &[u16]) -> Option<&'a Item> {
    let mut items = tree;
    let mut found = None;
    for &k in path {
        let it = items.iter().filter(|it| kept(it)).nth(usize::from(k))?;
        items = &it.sub;
        found = Some(it);
    }
    found
}

/// The bar's `layout` with `key` added after group `g`'s button `i` (`at`), else at the end of its
/// last group (a group of its own on an empty bar).
pub fn add_button(layout: &mut Vec<Vec<String>>, key: &str, at: Option<(usize, usize)>) {
    match at.filter(|(g, i)| layout.get(*g).is_some_and(|group| *i < group.len())) {
        Some((g, i)) => {
            if let Some(group) = layout.get_mut(g) {
                group.insert(i + 1, key.to_owned());
            }
        }
        None => match layout.last_mut() {
            Some(last) => last.push(key.to_owned()),
            None => layout.push(vec![key.to_owned()]),
        },
    }
}

/// The bar's `layout` with `key` put in group `g` at place `i` (its end at most), else at the end of
/// its last group (a group of its own on an empty bar): where a dragged line lands.
pub fn insert_button(layout: &mut Vec<Vec<String>>, key: &str, g: usize, i: usize) {
    match layout.get_mut(g) {
        Some(group) => group.insert(i.min(group.len()), key.to_owned()),
        None => add_button(layout, key, None),
    }
}

/// The bar's `layout` with `key` at group `g`'s place `i`, taken from its place when the bar holds it
/// already (a group left empty dropped): where a dragged tool lands.
pub fn place_button(layout: &mut Vec<Vec<String>>, key: &str, g: usize, mut i: usize) {
    if let Some((from, at)) = place_of(layout, key)
        && let Some(group) = layout.get_mut(from)
    {
        group.remove(at);
        if from == g && at < i {
            i -= 1;
        }
    }
    insert_button(layout, key, g, i);
    layout.retain(|group| !group.is_empty());
}

/// Where `key` stands on the bar: its group and its place in it.
fn place_of(layout: &[Vec<String>], key: &str) -> Option<(usize, usize)> {
    layout.iter().enumerate().find_map(|(g, group)| Some((g, group.iter().position(|k| k == key)?)))
}

/// The bar's `layout` without `key` (one dragged off it).
pub fn take_button(layout: &mut Vec<Vec<String>>, key: &str) {
    if let Some((g, i)) = place_of(layout, key) {
        delete_button(layout, g, i);
    }
}

/// The bar's `layout` (groups of keys) without group `g`'s button `i`, a group left empty dropped;
/// whether it changed.
pub fn delete_button(layout: &mut Vec<Vec<String>>, g: usize, i: usize) -> bool {
    let Some(group) = layout.get_mut(g) else { return false };
    if i >= group.len() {
        return false;
    }
    group.remove(i);
    if group.is_empty() {
        layout.remove(g);
    }
    true
}

/// The bar's `layout` with a line after group `g`'s button `i` (the group split there); nothing
/// after a group's last button (a line stands there already); whether it changed.
pub fn separate_after(layout: &mut Vec<Vec<String>>, g: usize, i: usize) -> bool {
    let Some(group) = layout.get_mut(g) else { return false };
    if i + 1 >= group.len() {
        return false;
    }
    let rest = group.split_off(i + 1);
    layout.insert(g + 1, rest);
    true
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

    /// A press on `row`: a line holding others opens or shuts, any other is chosen; a tool or a tool
    /// group with others under it does both (it goes on the bar itself).
    pub fn press(&mut self, row: &Row) {
        if row.parent && self.source == TOOLS {
            self.chosen = Some(row.path.clone());
        }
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

pub(crate) fn branch(label: String, sub: Vec<Item>) -> Item {
    Item { label, keys: "", action: None, enabled: true, checked: false, sub, separator: false }
}

/// The commands of list `source` as a tree: the menus' (on the tablet its own menu first, named
/// after the app in capitals as measured; then the menu bar's), the tools with their groups and sub
/// tools, the other lists' (`bar_lists`).
pub(crate) fn tree(ui: &Ui, e: &Editor, source: usize) -> Vec<Item> {
    if source == TOOLS {
        return super::bar_tools::lines(e);
    }
    if source != 0 {
        return super::bar_lists::lines(ui, e, source);
    }
    let mut v = Vec::new();
    if !ui.desktop {
        v.push(branch(crate::APP_NAME.to_uppercase(), super::build::menu_items(ui, e, super::LOGO_MENU)));
    }
    for (i, title) in menus::TITLES.iter().enumerate() {
        let label = if ui.desktop { (*title).to_owned() } else { menus::tablet_words(title) };
        let index = u8::try_from(i).unwrap_or(u8::MAX);
        let mut lines = super::build::menu_items(ui, e, index);
        // (Palette dock's lines for the docks as they are now have no button to add: ours)
        for line in &mut lines {
            line.sub.retain(|s| !matches!(s.action, Some(Action::PopUp(..))));
        }
        v.push(branch(label, lines));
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
    if d.bar == Bar::QuickAccess && d.source != 0 {
        // the other lists are flat: one line for each item (`quick_access::source_lines`)
        let lines = super::quick_access::source_lines(ui, e, d.source).into_iter().map(|(_, label)| Item {
            label,
            keys: "",
            action: Some(Action::Nothing),
            enabled: true,
            checked: false,
            sub: Vec::new(),
            separator: false,
        });
        return rows(&lines.collect::<Vec<_>>(), &d.open);
    }
    rows(&tree(ui, e, d.source), &d.open)
}

/// The key Quick Access Settings' Add would put in the set from one of its other lists (pop-up
/// palettes, options, tools, the drawing colours): the chosen line's item.
pub(crate) fn quick_adding(ui: &Ui, e: &Editor, d: &BarSettings) -> Option<String> {
    if d.bar != Bar::QuickAccess || d.source == 0 {
        return None;
    }
    let at = usize::from(*d.chosen.as_ref()?.first()?);
    super::quick_access::source_lines(ui, e, d.source).into_iter().nth(at).map(|l| l.0)
}

/// What the dialog's buttons can do now: Add (a line chosen whose command our pictures draw and the bar
/// lacks), Delete (one of the bar's buttons chosen), Add Separator (one that isn't its group's last).
pub(crate) fn lit(ui: &Ui, e: &Editor, d: &BarSettings) -> [bool; 3] {
    let adds = adding(ui, e, d).is_some() || quick_adding(ui, e, d).is_some() || super::bar_lists::chooses(d);
    let after = if d.bar == Bar::QuickAccess {
        super::quick_access::after_chosen(ui)
    } else {
        let groups = d.bar.groups(ui.desktop, ui.mobile_shown(), e.prefs());
        d.button.and_then(|(g, i)| groups.get(usize::from(g))?.len().checked_sub(usize::from(i) + 1))
    };
    [adds, after.is_some(), after.is_some_and(|n| n > 0)]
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
    let colours = ask_look(th);
    out.rect(r, colours.frame);
    let frame = if tablet { TABLET_FRAME } else { 1.0 };
    out.rect(R::new(r.x + frame, r.y + u(60.0), r.w - 2.0 * frame, r.h - u(60.0) - frame), colours.body);
    // the title once, lighter than the other dialogs' bold ones (measured)
    out.text(at(0.0, 0.0, SIZE.0, 60.0), d.bar.title(), TITLE_TEXT, colours.title, Align::Centre);
    // the close mark (measured: 23 px of ink)
    let close = at(SIZE.0 - CLOSE_MID.0 - 30.0, CLOSE_MID.1 - 25.0, 60.0, 50.0);
    out.icon(close, Icon::Close, u(23.0) / (GLYPH_SCALE * CLOSE_INK), th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    // the list's source: its words centred left of the chevron (27 px of ink, 22.5 px from the right)
    let source = at(38.0, 85.0, 500.0, 63.0);
    let listing = ui.popup.as_ref().is_some_and(|p| p.choice == ChoiceId::BarSource);
    // (the fill's corners in the rim: the tablet's as measured, the desktop's the rim's less its width)
    let inner = if tablet { u(CORNER_IN) } else { u(CORNER) - l };
    out.round(source, colours.rim, u(CORNER));
    // (the tablet's lit while listing by `build::light_list_box`, as measured)
    out.round(source.inset(l), if listing && !tablet { th.chosen } else { colours.button }, inner);
    let name = SOURCES.get(d.source).copied().unwrap_or(SOURCES[0]);
    out.text(at(38.0, 85.0, 464.0, 63.0), name, ts, th.text, Align::Centre);
    if tablet {
        list_chevron(
            out,
            source.right() - u(LIST_CHEVRON_BOX[1]),
            source.y + source.h / 2.0,
            1.0,
            th.pick(0xBFBFBF, th.icon),
        );
    } else {
        let mark = at(538.0 - 22.5 - 20.0, 85.0, 40.0, 63.0);
        out.icon(mark, Icon::ChevronDown, u(27.0) / (GLYPH_SCALE * 9.6 / 24.0), th.pick(0xBFBFBF, th.icon));
    }
    out.hit(source, Hit::Choice(ChoiceId::BarSource));
    button(out, at(788.0, 85.0, 400.0, 63.0), "Close", Look::Default, Some(Action::DialogCancel), ts, (l, inner), th);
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
            chevron(out, view.x + indent, y, row.open, th.text);
        }
        let x = view.x + indent + u(if row.parent { WORDS_AFTER_CHEVRON } else { WORDS_ALONE });
        out.text(R::new(x, y, (box_.right() - x).max(0.0), box_.h), row.label.clone(), ts, th.text, Align::Left);
        // the line under it as far in as the next row's (measured: under an opened menu's name
        // already in by its lines' 47 px; a menu's own line right across)
        let next = rows.get(i + 1).map_or(row.depth, |n| n.depth);
        let line_in = if next == 0 { 0.0 } else { u(LINE_IN + INDENT * f32::from(next)) };
        out.rect(R::new(view.x + line_in, y + u(ROW), width - line_in, l), th.pick(TREE_LINE, th.divider));
        out.hit(box_, Hit::BarRow(u16::try_from(i).unwrap_or(u16::MAX)));
    }
    out.unclip();
    // the buttons that change the bar: Add lit with a line chosen whose command our pictures draw and
    // the bar lacks; Delete and Add Separator lit with a bar button chosen (Add Separator not after a
    // group's last); the rest greyed (not built); Restore default layout lit (measured lit with the bar
    // as made)
    let [adds, deletes, splits] = lit(ui, e, d);
    let looks = [
        (Some(Action::BarAdd), adds),
        (None, false),
        (Some(Action::BarDelete), deletes),
        (Some(Action::BarSeparator), splits),
        (None, false),
    ];
    let labels = ["Add", "Settings", "Delete", "Add Separator", "Insert into group"];
    for (k, (label, (action, lit))) in labels.iter().zip(looks).enumerate() {
        let b = at(788.0, 210.0 + 75.0 * k as f32, 400.0, 63.0);
        let (look, action) = if lit { (Look::Lit, action) } else { (Look::Greyed, None) };
        button(out, b, label, look, action, ts, (l, inner), th);
    }
    button(
        out,
        at(788.0, 635.0, 400.0, 63.0),
        "Restore default layout",
        Look::Lit,
        Some(Action::BarRestore),
        ts,
        (l, inner),
        th,
    );
    // the note: an "i" cut out of a rounded square, three lines after it
    info_mark(out, at(43.0, 1178.0, 70.0, 70.0), colours.body, th);
    let note = match d.bar {
        Bar::Launcher => &LAUNCHER_NOTE,
        Bar::QuickAccess => &QUICK_NOTE,
        Bar::Command | Bar::Phone => &NOTE,
    };
    for (k, line) in note.iter().enumerate() {
        out.text(at(137.0, NOTE_TOP + 34.0 * k as f32, 1050.0, 34.0), *line, ts, th.text, Align::Left);
    }
    if d.restore_ask {
        draw_question(out, r, &restore_lines(d.bar), th);
    }
}

/// A tree row's chevron, the row's left at `left` and its top at `top`: pointing at the words while
/// shut, down while open (measured: thin strokes meeting in a fuller corner).
fn chevron(out: &mut Out, left: f32, top: f32, open: bool, ink: u32) {
    let u = |px: f32| px / 2.5;
    let [width, reach, past] = CHEVRON;
    let (w, r, o) = (u(width), u(reach), u(past) * std::f32::consts::FRAC_1_SQRT_2);
    if open {
        let (mid, feet, tip) = CHEVRON_OPEN;
        let (cx, feet, tip) = (left + u(mid), top + u(feet), top + u(tip));
        out.line(cx - r, feet, cx + o, tip + o, ink, w);
        out.line(cx - o, tip + o, cx + r, feet, ink, w);
    } else {
        let (feet, tip, mid) = CHEVRON_SHUT;
        let (feet, tip, mid) = (left + u(feet), left + u(tip), top + u(mid));
        out.line(feet, mid - r, tip + o, mid + o, ink, w);
        out.line(tip + o, mid - o, feet, mid + r, ink, w);
    }
}

/// A list box's chevron (see [`LIST_CHEVRON`]): its ink's middle at `cx`, `cy`, `scale` of the measured
/// size.
pub(crate) fn list_chevron(out: &mut Out, cx: f32, cy: f32, scale: f32, ink: u32) {
    let u = |px: f32| px / 2.5 * scale;
    let [width, reach, past, tip] = LIST_CHEVRON;
    let (w, r, o, tip) = (u(width), u(reach), u(past) * std::f32::consts::FRAC_1_SQRT_2, cy + u(tip));
    out.line(cx - r, tip - r, cx + o, tip + o, ink, w);
    out.line(cx + r, tip - r, cx - o, tip + o, ink, w);
}

/// One of the dialog's buttons: the default's blue, lit, or greyed (no rim, dim words).
#[allow(clippy::too_many_arguments)]
fn button(out: &mut Out, b: R, label: &str, look: Look, action: Option<Action>, ts: f32, line: (f32, f32), th: &Theme) {
    let corner = CORNER / 2.5;
    let (l, inner) = line;
    let colours = ask_look(th);
    match look {
        Look::Greyed => out.round(b, th.pick(GREYED, th.tablet_greyed), corner),
        Look::Default | Look::Lit => {
            out.round(b, colours.rim, corner);
            out.round(b.inset(l), if look == Look::Default { colours.default } else { colours.button }, inner);
        }
    }
    let ink = match look {
        Look::Default => colours.default_text,
        Look::Lit => th.text,
        Look::Greyed => th.pick(GREYED_TEXT, th.text_disabled),
    };
    out.text(b, label, ts, ink, Align::Centre);
    if let Some(a) = action {
        out.hit(b, Hit::Act(a));
    }
}
