//! The Quick Access palette: commands, tools and colours gathered in sets, as measured
//! (`measurements/palettes.md` §6 in the workspace, pixels at 150 %): a search field, the sets' tabs,
//! then the set's items in groups split by lines, in one of seven views; Quick Access Settings (the
//! command bar's dialog aimed at it) adds and deletes them.

use serde_json::{Map, Value, json};

use super::Ui;
use super::draw::{Align, Out, R};
use super::hits::{Action, FieldId, Hit, ScrollId};
use super::icons::Icon;
use super::menus::Item;
use super::theme::Theme;
use crate::commands::Command;
use crate::editor::Editor;
use crate::touch::Touches;

/// The search row and the sets' row (measured: the field 34 px, the set tabs 225 x 38 px).
pub const SEARCH_ROW: f32 = 36.0 / 1.5;
pub const SET_ROW: f32 = 42.0 / 1.5;
pub const SET_TAB: (f32, f32) = (224.0 / 1.5, 38.0 / 1.5);
/// A group's line: 1 px `#727272` with 2 px either side (measured: 5 px a group).
pub const GROUP_LINE: f32 = 5.0 / 1.5;
/// The list views' icon (24 px from 6 px in) and words (from 40 px in) (measured).
const LIST_ICON: (f32, f32) = (24.0 / 1.5, 6.0 / 1.5);
const LIST_WORDS: f32 = 40.0 / 1.5;
/// The tiles' icon (measured: 24 px in the small ones, 40 px from Tile medium up).
const TILE_ICON: [f32; 4] = [24.0 / 1.5, 24.0 / 1.5, 40.0 / 1.5, 40.0 / 1.5];

/// How the items show (measured: the view list's seven; List medium as shipped).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum QaView {
    TileVerySmall,
    TileSmall,
    TileMedium,
    TileLarge,
    ListSmall,
    #[default]
    ListMedium,
    ListLarge,
}

impl QaView {
    pub const ALL: [QaView; 7] = [
        QaView::TileVerySmall,
        QaView::TileSmall,
        QaView::TileMedium,
        QaView::TileLarge,
        QaView::ListSmall,
        QaView::ListMedium,
        QaView::ListLarge,
    ];

    /// An item's cell, across and down (measured px at 150 %: Tile very small 36 x 36, small 77 x 75,
    /// medium 134 x 120, large 268 x 240; List small 215 x 36, medium 359 x 60, large 120 down, one
    /// column at 1085 px: GUESS 718 across).
    pub fn cell(self) -> (f32, f32) {
        let px = |w: f32, h: f32| (w / 1.5, h / 1.5);
        match self {
            QaView::TileVerySmall => px(36.0, 36.0),
            QaView::TileSmall => px(77.0, 75.0),
            QaView::TileMedium => px(134.0, 120.0),
            QaView::TileLarge => px(268.0, 240.0),
            QaView::ListSmall => px(215.0, 36.0),
            QaView::ListMedium => px(359.0, 60.0),
            QaView::ListLarge => px(718.0, 120.0),
        }
    }

    fn tile(self) -> Option<usize> {
        match self {
            QaView::TileVerySmall => Some(0),
            QaView::TileSmall => Some(1),
            QaView::TileMedium => Some(2),
            QaView::TileLarge => Some(3),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            QaView::TileVerySmall => "Tile very small",
            QaView::TileSmall => "Tile small",
            QaView::TileMedium => "Tile medium",
            QaView::TileLarge => "Tile large",
            QaView::ListSmall => "List small",
            QaView::ListMedium => "List medium",
            QaView::ListLarge => "List large",
        }
    }

    fn key(self) -> &'static str {
        match self {
            QaView::TileVerySmall => "tileVerySmall",
            QaView::TileSmall => "tileSmall",
            QaView::TileMedium => "tileMedium",
            QaView::TileLarge => "tileLarge",
            QaView::ListSmall => "listSmall",
            QaView::ListMedium => "listMedium",
            QaView::ListLarge => "listLarge",
        }
    }
}

/// What the palette's set tabs, menu and buttons do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QuickAction {
    /// Set `n` shown.
    Set(u8),
    View(QaView),
    /// Tile 4 / 8 / 16 Columns, List 1 / 2 / 3 Columns (none: as many as fit).
    Columns(Option<u8>),
    ShowSearch,
    ShowSets,
    /// How to display set lists: as buttons (false) or a pop-up (true; ours: buttons still).
    SetsPopUp(bool),
    /// Change Order: by a plain drag (false) or with Ctrl held (true, as shipped).
    CtrlDrag(bool),
    CreateSet,
    DuplicateSet,
    DeleteSet,
    /// Quick Access Settings (its menu line and its own item).
    Settings,
    /// The tool in hand and the main colour added to the set shown (ours: the tools' and colours'
    /// lists of the settings aren't built).
    AddTool,
    AddColour,
    /// Search's result `n` (a command) done.
    Found(u16),
    /// The command of button `key` added to the set shown (the phone's main menu's quick access mark).
    AddKey(&'static str),
}

/// A set: its name and its items' keys in groups.
#[derive(Clone, Debug, PartialEq)]
pub struct QaSet {
    pub name: String,
    pub groups: Vec<Vec<String>>,
}

/// The palette's state.
#[derive(Clone, Debug, PartialEq)]
pub struct QuickAccess {
    pub sets: Vec<QaSet>,
    pub current: usize,
    pub view: QaView,
    pub columns: Option<u8>,
    pub show_search: bool,
    pub show_sets: bool,
    pub pop_up_sets: bool,
    pub ctrl_drag: bool,
    pub search: String,
    /// An item dragged along the set: its place and where the pointer is (units).
    pub drag: Option<(usize, (f32, f32))>,
    /// The item chosen while Quick Access Settings shows (its Delete takes it off).
    pub chosen: Option<usize>,
}

/// Quick Access's own items: its settings, the brush size steps (keys of ours).
const SETTINGS_KEY: &str = "quickAccessSettings";
const BRUSH_UP: &str = "brushSizeUp";
const BRUSH_DOWN: &str = "brushSizeDown";
/// A tool's item ("tool:" and its slot's name) and a colour's ("colour:" and its RRGGBB).
const TOOL: &str = "tool:";
const COLOUR: &str = "colour:";
/// A pop-up palette's item ("palette:" and its name) and an option's ("option:" and its key).
const PALETTE: &str = "palette:";
const OPTION: &str = "option:";

/// The Options list (ours; the reference's lists each palette's settings, which aren't all built):
/// the palettes' own commands that no menu line holds, by key, words, picture and what they do.
const OPTIONS: [(&str, &str, Icon, Action); 5] = [
    ("swapColours", "Swap main and sub color", Icon::Swap, Action::SwapColours),
    ("resetSubTool", "Reset sub tool settings", Icon::ResetRotation, Action::AskReset),
    ("registerDefault", "Register sub tool settings as default", Icon::Save, Action::SaveSubToolDefault),
    ("duplicateSubTool", "Duplicate sub tool", Icon::Duplicate, Action::DuplicateSubTool),
    ("subToolProperties", "Sub tool properties", Icon::BarSettings, Action::ToolProperties),
];

/// The options a bar can hold (key, words, picture, what they do): those and the brush size steps.
pub(super) fn options() -> impl Iterator<Item = (&'static str, &'static str, Icon, Action)> {
    let steps = [
        (BRUSH_UP, "Increase brush size", Icon::ZoomIn, Action::Cmd(Command::BrushSizeUp)),
        (BRUSH_DOWN, "Reduce brush size", Icon::ZoomOut, Action::Cmd(Command::BrushSizeDown)),
    ];
    OPTIONS.into_iter().chain(steps)
}

/// The lines Quick Access Settings lists for source `source` (1 Pop-up palettes, 2 Options, 3 Tools,
/// 4 Auto actions, 5 Drawing color): each item's key and its words. Auto actions: none (the app has no
/// auto actions); Drawing color: the main and the sub colour as they are now (ours: the reference opens
/// its colour dialog to choose one).
pub(crate) fn source_lines(ui: &Ui, e: &Editor, source: usize) -> Vec<(String, String)> {
    match source {
        1 => super::layout::Palette::all()
            .into_iter()
            .map(|p| (format!("{PALETTE}{}", p.name()), p.name().to_owned()))
            .collect(),
        2 => OPTIONS.iter().map(|o| (format!("{OPTION}{}", o.0), o.1.to_owned())).collect(),
        3 => super::palettes::SLOTS.iter().map(|s| (format!("{TOOL}{}", s.name), s.name.to_owned())).collect(),
        super::bar_lists::AUTO_ACTIONS => ui.auto.keys(),
        5 => vec![
            (format!("{COLOUR}{:06X}", e.colour().rgb_hex()), "Main color".to_owned()),
            (format!("{COLOUR}{:06X}", e.sub_colour().rgb_hex()), "Sub color".to_owned()),
        ],
        _ => Vec::new(),
    }
}
/// The most sets and items a set (ours).
pub const MOST_SETS: usize = 32;
pub const MOST_ITEMS: usize = 256;

/// The sets as shipped (measured), the lines we have: Set 1 Undo, Redo | Delete, Cut, Copy, Paste |
/// Scale/Rotate, Free Transform, Mesh Transformation | Flip Horizontal, Flip Vertical, Reset Display |
/// Execute/Cancel quick mask | Increase / Reduce brush size | Quick Access Settings; Set 2 Quick Access
/// Settings alone. (Its first line, the release notes, needs the online service: left out.)
pub fn stock_sets() -> Vec<QaSet> {
    let g = |keys: &[&str]| keys.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>();
    vec![
        QaSet {
            name: "Set 1".to_owned(),
            groups: vec![
                g(&["undo", "redo"]),
                g(&["clear", "cut", "copy", "paste"]),
                g(&["scaleRotate", "freeTransform", "meshTransformation"]),
                g(&["flipHorizontal", "flipVertical", "resetDisplay"]),
                g(&["quickMask"]),
                g(&[BRUSH_UP, BRUSH_DOWN]),
                g(&[SETTINGS_KEY]),
            ],
        },
        QaSet { name: "Set 2".to_owned(), groups: vec![g(&[SETTINGS_KEY])] },
    ]
}

impl Default for QuickAccess {
    fn default() -> QuickAccess {
        QuickAccess {
            sets: stock_sets(),
            current: 0,
            view: QaView::ListMedium,
            columns: None,
            show_search: true,
            show_sets: true,
            pop_up_sets: false,
            ctrl_drag: true,
            search: String::new(),
            drag: None,
            chosen: None,
        }
    }
}

/// What an item is: its picture, what it does, its words.
fn item_of(ui: &Ui, e: &Editor, key: &str) -> Option<(Icon, Action, String)> {
    let named = |a: Action| super::tips::text(ui, e, Hit::Act(a)).unwrap_or_default();
    if key == SETTINGS_KEY {
        return Some((Icon::BarSettings, Action::Quick(QuickAction::Settings), "Quick Access Settings".to_owned()));
    }
    if key == BRUSH_UP {
        return Some((Icon::ZoomIn, Action::Cmd(Command::BrushSizeUp), "Increase brush size".to_owned()));
    }
    if key == BRUSH_DOWN {
        return Some((Icon::ZoomOut, Action::Cmd(Command::BrushSizeDown), "Reduce brush size".to_owned()));
    }
    if let Some(name) = key.strip_prefix(TOOL) {
        let slot = super::palettes::SLOTS.iter().position(|s| s.name == name)?;
        let icon = super::palettes::SLOTS.get(slot).map_or(Icon::ToolPen, |s| s.icon);
        return Some((icon, Action::Quick(QuickAction::Found(u16::MAX - slot as u16)), name.to_owned()));
    }
    if let Some(name) = key.strip_prefix(PALETTE) {
        let p = super::layout::Palette::named(name)?;
        return Some((super::palettes::tab_icon(p), Action::TogglePalette(p), name.to_owned()));
    }
    if let Some(k) = key.strip_prefix(OPTION) {
        let o = OPTIONS.iter().find(|o| o.0 == k)?;
        return Some((o.2, o.3, o.1.to_owned()));
    }
    if let Some(name) = super::auto_action::key_name(key) {
        let (_, icon, action) = super::auto_action::button(key)?;
        return Some((icon, action, name.to_owned()));
    }
    if let Some(hex) = key.strip_prefix(COLOUR) {
        let _ = u32::from_str_radix(hex, 16).ok()?;
        return Some((Icon::ColourMain, Action::Nothing, format!("#{hex}")));
    }
    let (icon, action) = super::build::button_named(key)?;
    Some((icon, action, named(action)))
}

/// The set shown's items in their groups.
fn groups(ui: &Ui) -> Vec<Vec<String>> {
    ui.quick.sets.get(ui.quick.current).map(|s| s.groups.clone()).unwrap_or_default()
}

/// The set shown's items for a strip of their pictures: each one's number, picture and what it does, and
/// whether a group's line stands before it.
pub(crate) fn shown_items(ui: &Ui, e: &Editor) -> Vec<(usize, Icon, Action, bool)> {
    let mut n = 0;
    let mut out = Vec::new();
    for (g, group) in groups(ui).iter().enumerate() {
        for (i, key) in group.iter().enumerate() {
            if let Some((icon, action, _)) = item_of(ui, e, key) {
                out.push((n, icon, action, g > 0 && i == 0));
            }
            n += 1;
        }
    }
    out
}

/// How many items stand after the chosen one in its group (none: none is chosen).
pub(crate) fn after_chosen(ui: &Ui) -> Option<usize> {
    let set = ui.quick.sets.get(ui.quick.current)?;
    let (g, i) = locate(&set.groups, ui.quick.chosen?)?;
    set.groups.get(g)?.len().checked_sub(i + 1)
}

/// The commands whose words hold `words` (any case), as Search lists them: the menus' lines with a
/// button of ours.
fn found(ui: &Ui, e: &Editor, words: &str) -> Vec<(Icon, Action, String)> {
    let words = words.trim().to_lowercase();
    if words.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for key in super::build::button_keys() {
        if let Some((icon, a, label)) = item_of(ui, e, key)
            && !label.is_empty()
            && label.to_lowercase().contains(&words)
            && !out.iter().any(|(_, b, _)| *b == a)
        {
            out.push((icon, a, label));
        }
    }
    out
}

/// The phone's (measured, 2.57 px a unit): List medium two across, a row 62 px tall, its picture 46 px
/// from 9 px in, its words from 68 px; the sets' tabs three across.
const PHONE_ROW: f32 = 62.0 / 2.57;
const PHONE_ICON: (f32, f32) = (46.0 / 2.57, 9.0 / 2.57);
const PHONE_WORDS: f32 = 68.0 / 2.57;

/// An item's cell in a palette `w` wide, on a phone or not.
fn cell_in(view: QaView, w: f32, phone: bool) -> (f32, f32) {
    if phone && view == QaView::ListMedium { ((w / 2.0).max(1.0), PHONE_ROW) } else { view.cell() }
}

/// Where the items stand in `r` (the area under the sets): each item's place in the set, its key and
/// cell, and each group's line.
pub(crate) fn place(
    (cw, ch): (f32, f32),
    columns: Option<u8>,
    groups: &[Vec<String>],
    r: R,
) -> (Vec<(usize, String, R)>, Vec<R>) {
    let across = match columns {
        Some(n) => usize::from(n.max(1)),
        None => ((r.w / cw + 1e-3).floor() as usize).max(1),
    };
    let cw = if columns.is_some() { r.w / across as f32 } else { cw };
    let mut items = Vec::new();
    let mut lines = Vec::new();
    let mut y = r.y;
    let mut n = 0;
    for g in groups {
        for (i, key) in g.iter().enumerate() {
            let (col, row) = (i % across, i / across);
            items.push((n, key.clone(), R::new(r.x + col as f32 * cw, y + row as f32 * ch, cw, ch)));
            n += 1;
        }
        y += g.len().div_ceil(across).max(1) as f32 * ch;
        lines.push(R::new(r.x, y + 2.0 / 1.5, r.w, 1.0 / 1.5));
        y += GROUP_LINE;
    }
    (items, lines)
}

/// Draws the Quick Access palette in `r`.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, r: R, th: &Theme) {
    out.rect(r, th.bar);
    let q = ui.quick.clone();
    let phone = ui.mobile_shown();
    let tab_step = if phone { r.w / 3.0 } else { 225.0 / 1.5 };
    let mut rest = r;
    if q.show_search {
        let (row, under) = rest.split_top(SEARCH_ROW);
        rest = under;
        // (measured: the palette's width, 36 px, its glass's middle 18 px in)
        let field = row;
        out.rimmed(field, 0x8A8A8A, th.field, 1.0 / 1.5, 0.0, 0.0);
        out.icon(R::new(field.x, field.y, 36.0 / 1.5, field.h), Icon::Magnifier, 16.0, th.icon);
        let words = R::new(field.x + 37.0 / 1.5, field.y, (field.w - 74.0 / 1.5).max(0.0), field.h);
        let typing = ui.field.as_ref().filter(|f| f.0 == FieldId::QuickSearch).map(|f| f.1.clone());
        match typing.or_else(|| (!q.search.is_empty()).then(|| q.search.clone())) {
            Some(t) => out.text(words, t, super::layout::TEXT, th.text, Align::Left),
            None => out.text(words, "Search all functions", super::layout::TEXT, th.text_dim, Align::Left),
        }
        out.hit(field, Hit::Field(FieldId::QuickSearch));
    }
    let searching = !q.search.trim().is_empty();
    if q.show_sets && !searching {
        let (row, under) = rest.split_top(SET_ROW);
        rest = under;
        out.rect(row, th.list);
        out.rect(R::new(row.x, row.bottom() - 1.0 / 1.5, row.w, 1.0 / 1.5), th.splitter);
        for (i, set) in q.sets.iter().enumerate() {
            let x = row.x + 1.0 / 1.5 + i as f32 * tab_step;
            let tab = R::new(x, row.y + 1.0 / 1.5, tab_step - 1.0 / 1.5, SET_TAB.1);
            if tab.x > row.right() {
                break;
            }
            let fill = if i == q.current { th.chosen_row } else { th.list };
            out.rimmed(tab, th.divider, fill, 1.0 / 1.5, 0.0, 0.0);
            out.text(
                R::new(tab.x + 4.0, tab.y, tab.w - 8.0, tab.h),
                &set.name,
                super::layout::TEXT,
                th.text,
                Align::Left,
            );
            out.hit(tab, Hit::Act(Action::Quick(QuickAction::Set(i as u8))));
        }
    }
    out.clip(rest);
    if searching {
        let list = found(ui, e, &q.search);
        let (cw, ch) = cell_in(QaView::ListMedium, rest.w, phone);
        let across = ((rest.w / cw + 1e-3).floor() as usize).max(1);
        let top = super::palettes::scroll_list(
            out,
            ui,
            ScrollId::QuickAccess,
            rest,
            list.len().div_ceil(across) as f32 * ch,
            th,
        );
        for (n, (icon, a, label)) in list.iter().enumerate() {
            let c = R::new(rest.x + (n % across) as f32 * cw, rest.y + (n / across) as f32 * ch - top, cw, ch);
            item_cell(out, ui, e, QaView::ListMedium, c, *icon, *a, label, th);
            out.hit(c, Hit::Act(Action::Quick(QuickAction::Found(n as u16))));
        }
        out.unclip();
        return;
    }
    let gs = groups(ui);
    let room = if phone { rest.w } else { rest.w - 12.0 / 1.5 };
    let cell = cell_in(q.view, room, phone);
    let (items, lines) = place(cell, q.columns, &gs, R::new(rest.x, rest.y, room, rest.h));
    let content = lines.last().map_or(0.0, |l| l.bottom() + 2.0 / 1.5 - rest.y);
    let top = super::palettes::scroll_list(out, ui, ScrollId::QuickAccess, rest, content, th);
    for line in &lines {
        out.rect(R::new(line.x, line.y - top, line.w, line.h), th.separator);
    }
    for (n, key, c) in &items {
        let c = R::new(c.x, c.y - top, c.w, c.h);
        if c.bottom() < rest.y || c.y > rest.bottom() {
            continue;
        }
        let Some((icon, a, label)) = item_of(ui, e, key) else { continue };
        if q.chosen == Some(*n) && matches!(ui.dialog, Some(super::Dialog::BarSettings(_))) {
            out.rect(c, th.chosen);
        }
        if let Some(hex) = key.strip_prefix(COLOUR).and_then(|h| u32::from_str_radix(h, 16).ok()) {
            out.rect(R::new(c.x + LIST_ICON.1, c.y + (c.h - LIST_ICON.0) / 2.0, LIST_ICON.0, LIST_ICON.0), hex);
        }
        item_cell(out, ui, e, q.view, c, icon, a, &label, th);
        out.hit(c, Hit::QuickItem(*n as u16));
    }
    // an item dragged along the set: a red line where it lands (ours, as a sub tool's)
    if let Some((_, (x, y))) = q.drag
        && let Some((_, _, c)) = items.iter().find(|(_, _, c)| c.contains(x, y + top))
    {
        out.rect(R::new(c.x - 1.0, c.y - top, 2.0, c.h), 0xDC5A5F);
    }
    out.unclip();
}

/// One item: its icon and words as the view lays them, greyed when its command can't be done now
/// (measured: Redo, Paste and the brush size steps greyed).
#[allow(clippy::too_many_arguments)]
fn item_cell(out: &mut Out, ui: &Ui, e: &Editor, view: QaView, c: R, icon: Icon, a: Action, label: &str, th: &Theme) {
    let live = match a {
        Action::Quick(_) | Action::Nothing => true,
        Action::Cmd(Command::BrushSizeUp | Command::BrushSizeDown) => e.tools().op().is_none(),
        a => super::build::command_enabled(ui, e, a),
    };
    let (ink, words) = if live { (th.icon, th.text) } else { (th.icon_disabled, th.text_disabled) };
    match view.tile() {
        Some(t) => {
            let s = TILE_ICON.get(t).copied().unwrap_or(TILE_ICON[0]);
            let words_h = if t == 0 { 0.0 } else { 14.0 };
            let top = c.y + (c.h - s - words_h) / 2.0;
            out.icon(R::new(c.x + (c.w - s) / 2.0, top, s, s), icon, s * 0.75, ink);
            if t > 0 {
                out.text_fitted(
                    R::new(c.x + 2.0, top + s + 2.0, c.w - 4.0, 12.0),
                    label,
                    9.0,
                    words,
                    Align::Centre,
                    c.w - 4.0,
                );
            }
        }
        None => {
            let phone = ui.mobile_shown() && view == QaView::ListMedium;
            let ((s, x), from) = if phone { (PHONE_ICON, PHONE_WORDS) } else { (LIST_ICON, LIST_WORDS) };
            out.icon(R::new(c.x + x, c.y + (c.h - s) / 2.0, s, s), icon, if phone { s } else { s * 0.75 }, ink);
            out.text(
                R::new(c.x + from, c.y, (c.w - from - 4.0).max(0.0), c.h),
                label,
                super::layout::TEXT,
                words,
                Align::Left,
            );
        }
    }
}

/// The palette's menu (measured lines).
pub(crate) fn menu(ui: &Ui) -> Vec<Item> {
    let q = &ui.quick;
    let line = |label: &str, a: Option<QuickAction>, on: bool, ticked: bool| Item {
        label: label.to_owned(),
        keys: "",
        action: a.map(Action::Quick),
        enabled: on && a.is_some(),
        checked: ticked,
        sub: Vec::new(),
        separator: false,
    };
    let sep = || Item {
        label: String::new(),
        keys: "",
        action: None,
        enabled: false,
        checked: false,
        sub: Vec::new(),
        separator: true,
    };
    let sub = |label: &str, sub: Vec<Item>| Item {
        label: label.to_owned(),
        keys: "",
        action: None,
        enabled: true,
        checked: false,
        sub,
        separator: false,
    };
    let mut views: Vec<Item> = Vec::new();
    for (i, v) in QaView::ALL.into_iter().enumerate() {
        if i == 4 {
            views.push(sep());
            for n in [4u8, 8, 16] {
                let tiles = q.view.tile().is_some();
                views.push(line(
                    &format!("Tile {n} Columns"),
                    Some(QuickAction::Columns(Some(n))),
                    tiles,
                    q.columns == Some(n) && q.view.tile().is_some(),
                ));
            }
            views.push(sep());
        }
        views.push(line(v.label(), Some(QuickAction::View(v)), true, q.view == v));
    }
    views.push(sep());
    for n in [1u8, 2, 3] {
        let label = if n == 1 { "List 1 Column".to_owned() } else { format!("List {n} Columns") };
        views.push(line(
            &label,
            Some(QuickAction::Columns(Some(n))),
            true,
            q.columns == Some(n) && q.view.tile().is_none(),
        ));
    }
    vec![
        line("Show search bar", Some(QuickAction::ShowSearch), true, q.show_search),
        sep(),
        line("Create set(N)...", Some(QuickAction::CreateSet), q.sets.len() < MOST_SETS, false),
        line("Duplicate set...", Some(QuickAction::DuplicateSet), q.sets.len() < MOST_SETS, false),
        line("Manage set...", None, false, false),
        line("Delete set...", Some(QuickAction::DeleteSet), q.sets.len() > 1, false),
        sub(
            "Switch the set",
            q.sets
                .iter()
                .enumerate()
                .map(|(i, s)| line(&s.name, Some(QuickAction::Set(i as u8)), true, i == q.current))
                .collect(),
        ),
        line("Display set list(H)", Some(QuickAction::ShowSets), true, q.show_sets),
        sub(
            "How to display set lists",
            vec![
                line("Button", Some(QuickAction::SetsPopUp(false)), true, !q.pop_up_sets),
                line("Pop-up", Some(QuickAction::SetsPopUp(true)), true, q.pop_up_sets),
            ],
        ),
        sep(),
        sub("View", views),
        sub(
            "Change Order(T)",
            vec![
                line("Drag", Some(QuickAction::CtrlDrag(false)), true, !q.ctrl_drag),
                line("Ctrl + Drag", Some(QuickAction::CtrlDrag(true)), true, q.ctrl_drag),
            ],
        ),
        sep(),
        line("Add tool in hand", Some(QuickAction::AddTool), true, false),
        line("Add main color", Some(QuickAction::AddColour), true, false),
        line("Quick Access Settings...", Some(QuickAction::Settings), true, false),
        sep(),
        Item {
            label: "Hide Quick Access palette".to_owned(),
            keys: "",
            action: Some(Action::HidePalette(super::layout::Palette::QuickAccess)),
            enabled: true,
            checked: false,
            sub: Vec::new(),
            separator: false,
        },
    ]
}

impl QuickAccess {
    fn set_mut(&mut self) -> Option<&mut QaSet> {
        self.sets.get_mut(self.current)
    }

    /// `key` added after the chosen item (else at the end of the last group); false when the set is
    /// full.
    pub fn add(&mut self, key: &str) -> bool {
        let chosen = self.chosen;
        let Some(set) = self.set_mut() else { return false };
        if set.groups.iter().map(Vec::len).sum::<usize>() >= MOST_ITEMS {
            return false;
        }
        let at = chosen.and_then(|c| locate(&set.groups, c));
        super::bar_settings::add_button(&mut set.groups, key, at);
        true
    }

    /// The chosen item taken off (`separator`: a line put after it instead).
    pub fn delete_chosen(&mut self, separator: bool) -> bool {
        let Some(c) = self.chosen else { return false };
        let Some(set) = self.sets.get_mut(self.current) else { return false };
        let Some((g, i)) = locate(&set.groups, c) else { return false };
        let done = if separator {
            super::bar_settings::separate_after(&mut set.groups, g, i)
        } else {
            super::bar_settings::delete_button(&mut set.groups, g, i)
        };
        if done && !separator {
            self.chosen = None;
        }
        done
    }

    /// The set shown back as shipped (one of the stock sets), else emptied to its settings' item.
    pub fn restore(&mut self) {
        let stock = stock_sets();
        let Some(set) = self.sets.get_mut(self.current) else { return };
        set.groups = stock
            .into_iter()
            .find(|s| s.name == set.name)
            .map_or_else(|| vec![vec![SETTINGS_KEY.to_owned()]], |s| s.groups);
        self.chosen = None;
    }

    /// The item at place `from` moved to place `to` in the set (both counted through its groups); it
    /// joins the group of the item it lands on.
    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        let Some(set) = self.sets.get_mut(self.current) else { return false };
        let Some((fg, fi)) = locate(&set.groups, from) else { return false };
        let Some(key) = set.groups.get(fg).and_then(|g| g.get(fi)).cloned() else { return false };
        let target = locate(&set.groups, to);
        let Some(group) = set.groups.get_mut(fg) else { return false };
        group.remove(fi);
        match target {
            Some((tg, ti)) => {
                let ti = if tg == fg && ti > fi { ti - 1 } else { ti };
                if let Some(g) = set.groups.get_mut(tg) {
                    g.insert(ti.min(g.len()), key);
                }
            }
            None => {
                if let Some(g) = set.groups.last_mut() {
                    g.push(key);
                }
            }
        }
        set.groups.retain(|g| !g.is_empty());
        true
    }

    /// A new set "Set n" (or a copy of the one shown), shown.
    fn new_set(&mut self, copy: bool) {
        if self.sets.len() >= MOST_SETS {
            return;
        }
        let n = (1..).find(|n| !self.sets.iter().any(|s| s.name == format!("Set {n}"))).unwrap_or(1);
        let groups =
            if copy { self.sets.get(self.current).map(|s| s.groups.clone()).unwrap_or_default() } else { Vec::new() };
        self.sets.push(QaSet { name: format!("Set {n}"), groups });
        self.current = self.sets.len() - 1;
    }

    pub fn to_json(&self) -> Value {
        json!({
            "sets": self.sets.iter().map(|s| json!({"name": s.name, "groups": s.groups})).collect::<Vec<_>>(),
            "current": self.current,
            "view": self.view.key(),
            "columns": self.columns,
            "showSearch": self.show_search,
            "showSets": self.show_sets,
            "popUpSets": self.pop_up_sets,
            "ctrlDrag": self.ctrl_drag,
        })
    }

    pub fn apply_json(&mut self, v: &Value) {
        let sets: Vec<QaSet> = v
            .get("sets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(MOST_SETS)
            .filter_map(|s| {
                let name: String = s.get("name")?.as_str()?.chars().filter(|c| !c.is_control()).take(64).collect();
                let groups = s
                    .get("groups")?
                    .as_array()?
                    .iter()
                    .filter_map(Value::as_array)
                    .map(|g| g.iter().filter_map(Value::as_str).take(MOST_ITEMS).map(str::to_owned).collect::<Vec<_>>())
                    .filter(|g| !g.is_empty())
                    .collect();
                Some(QaSet { name, groups })
            })
            .collect();
        if !sets.is_empty() {
            self.sets = sets;
        }
        self.current =
            v.get("current").and_then(Value::as_u64).map_or(0, |c| c as usize).min(self.sets.len().saturating_sub(1));
        if let Some(view) =
            v.get("view").and_then(Value::as_str).and_then(|k| QaView::ALL.into_iter().find(|x| x.key() == k))
        {
            self.view = view;
        }
        self.columns =
            v.get("columns").and_then(Value::as_u64).filter(|n| matches!(n, 1..=3 | 4 | 8 | 16)).map(|n| n as u8);
        let flag = |k: &str, or: bool| v.get(k).and_then(Value::as_bool).unwrap_or(or);
        self.show_search = flag("showSearch", true);
        self.show_sets = flag("showSets", true);
        self.pop_up_sets = flag("popUpSets", false);
        self.ctrl_drag = flag("ctrlDrag", true);
    }
}

/// Item `n`'s group and place in it.
fn locate(groups: &[Vec<String>], n: usize) -> Option<(usize, usize)> {
    let mut left = n;
    for (g, group) in groups.iter().enumerate() {
        if left < group.len() {
            return Some((g, left));
        }
        left -= group.len();
    }
    None
}

impl Ui {
    /// A Quick Access item let go on: while Quick Access Settings shows it is chosen for its Delete;
    /// else it does what it holds.
    pub(crate) fn quick_press(&mut self, e: &mut Editor, t: &mut Touches, n: u16) {
        let n = usize::from(n);
        if matches!(self.dialog, Some(super::Dialog::BarSettings(ref b)) if b.bar == super::bar_settings::Bar::QuickAccess)
        {
            self.quick.chosen = Some(n);
            return;
        }
        let gs = groups(self);
        let Some(key) = gs.iter().flatten().nth(n).cloned() else { return };
        if let Some(name) = key.strip_prefix(TOOL) {
            let slot = super::palettes::SLOTS.iter().position(|s| s.name == name);
            if let Some(slot) = slot {
                self.press_tool(e, t, slot as u8);
            }
            return;
        }
        if let Some(hex) = key.strip_prefix(COLOUR).and_then(|h| u32::from_str_radix(h, 16).ok()) {
            self.set_colour(e, craftstudiopaint_engine::colour::Rgba::from_rgb_hex(hex));
            return;
        }
        if let Some((_, a, _)) = item_of(self, e, &key) {
            self.act(e, t, a);
        }
    }

    /// The palette's set tabs, menu lines and its own items.
    pub(crate) fn quick_action(&mut self, e: &mut Editor, t: &mut Touches, a: QuickAction) {
        let q = &mut self.quick;
        match a {
            QuickAction::Set(n) => {
                q.current = usize::from(n).min(q.sets.len().saturating_sub(1));
                q.chosen = None;
            }
            QuickAction::View(v) => {
                // a column count stays with its own kind of view
                if v.tile().is_some() != q.view.tile().is_some() {
                    q.columns = None;
                }
                q.view = v;
            }
            QuickAction::Columns(n) => q.columns = if q.columns == n { None } else { n },
            QuickAction::ShowSearch => q.show_search = !q.show_search,
            QuickAction::ShowSets => q.show_sets = !q.show_sets,
            QuickAction::SetsPopUp(p) => q.pop_up_sets = p,
            QuickAction::CtrlDrag(c) => q.ctrl_drag = c,
            QuickAction::CreateSet => q.new_set(false),
            QuickAction::DuplicateSet => q.new_set(true),
            QuickAction::DeleteSet => {
                if q.sets.len() > 1 && q.current < q.sets.len() {
                    q.sets.remove(q.current);
                    q.current = q.current.min(q.sets.len() - 1);
                }
            }
            QuickAction::Settings => {
                self.dialog = Some(super::Dialog::BarSettings(super::bar_settings::BarSettings {
                    bar: super::bar_settings::Bar::QuickAccess,
                    ..Default::default()
                }));
                self.scroll.insert(ScrollId::BarSettings, 0.0);
            }
            QuickAction::AddTool => {
                let slot = usize::from(self.slot);
                if let Some(s) = super::palettes::SLOTS.get(slot) {
                    self.quick.add(&format!("{TOOL}{}", s.name));
                }
            }
            QuickAction::AddColour => {
                let rgb = e.colour().rgb_hex();
                self.quick.add(&format!("{COLOUR}{rgb:06X}"));
            }
            QuickAction::AddKey(k) => {
                self.quick.add(k);
            }
            QuickAction::Found(n) if n > u16::MAX - 64 => {
                let slot = usize::from(u16::MAX - n);
                self.press_tool(e, t, slot as u8);
            }
            QuickAction::Found(n) => {
                let list = found(self, e, &self.quick.search.clone());
                if let Some(a) = list.get(usize::from(n)).map(|x| x.1) {
                    self.act(e, t, a);
                }
            }
        }
    }

    /// The press on the interface moved: a Quick Access item dragged (with Ctrl held, as shipped, or
    /// alone) follows the pointer along the set. True when it does.
    pub(crate) fn quick_follow(&mut self, hit: Hit, start: (f32, f32), x: f32, y: f32, ctrl: bool) -> bool {
        if let Some(d) = self.quick.drag.as_mut() {
            d.1 = (x, y);
            return true;
        }
        let Hit::QuickItem(n) = hit else { return false };
        if (self.quick.ctrl_drag && !ctrl) || (x - start.0).hypot(y - start.1) <= 8.0 {
            return false;
        }
        self.quick.drag = Some((usize::from(n), (x, y)));
        true
    }

    /// The item dragged let go at (`x`, `y`): it goes where the item under the pointer is.
    pub(crate) fn quick_drop(&mut self, d: (usize, (f32, f32)), x: f32, y: f32) {
        let to = self.hits.iter().rev().find_map(|(r, h)| match h {
            Hit::QuickItem(n) if r.contains(x, y) => Some(usize::from(*n)),
            _ => None,
        });
        if let Some(to) = to
            && to != d.0
        {
            self.quick.move_item(d.0, to);
        }
    }

    /// Quick Access Settings' Add, Delete, Add Separator and Restore's Yes for the palette: false when
    /// the dialog is another bar's.
    pub(crate) fn quick_settings(&mut self, e: &Editor, a: Action) -> bool {
        let Some(super::Dialog::BarSettings(b)) = self.dialog.as_ref() else { return false };
        if b.bar != super::bar_settings::Bar::QuickAccess {
            return false;
        }
        match a {
            Action::BarAdd => {
                if let Some(key) = super::bar_settings::quick_adding(self, e, b) {
                    self.quick.add(&key);
                } else if let Some(key) = super::bar_settings::adding(self, e, b) {
                    self.quick.add(key);
                }
            }
            Action::BarDelete => {
                self.quick.delete_chosen(false);
            }
            Action::BarSeparator => {
                self.quick.delete_chosen(true);
            }
            _ => self.quick.restore(),
        }
        true
    }
}

/// Quick Access as kept with the settings.
pub(crate) fn keep(ui: &Ui, m: &mut Map<String, Value>) {
    m.insert("quickAccess".into(), ui.quick.to_json());
}

pub(crate) fn put_back(ui: &mut Ui, v: &Value) {
    if let Some(q) = v.get("quickAccess") {
        ui.quick.apply_json(q);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_views_lay_items_out_as_measured() {
        // List medium (as shipped): 359 x 60 px cells, a group's line 5 px: a group of four wraps to a
        // second row 60 px under, the next group's top 125 px under the group's
        let gs = stock_sets()[0].groups.clone();
        let r = R::new(0.0, 0.0, 1085.0 / 1.5, 1000.0);
        let (items, lines) = place(QaView::ListMedium.cell(), None, &gs, r);
        let px = |v: f32| (v * 1.5).round();
        // undo, redo | clear, cut, copy / paste
        assert_eq!(
            items.iter().map(|i| (px(i.2.x), px(i.2.y))).take(6).collect::<Vec<_>>(),
            vec![(0.0, 0.0), (359.0, 0.0), (0.0, 65.0), (359.0, 65.0), (718.0, 65.0), (0.0, 125.0)]
        );
        assert_eq!(px(lines[0].y), 62.0);
        assert_eq!(px(lines[1].y) - px(lines[0].y), 125.0);
        // List small 41 px a group of one row, Tile small 80, Tile large 245
        for (view, step) in [(QaView::ListSmall, 41.0), (QaView::TileSmall, 80.0), (QaView::TileLarge, 245.0)] {
            let (_, lines) = place(view.cell(), None, &[vec!["a".into()], vec!["b".into()]], r);
            assert_eq!(px(lines[1].y) - px(lines[0].y), step, "{view:?}");
        }
        // a column count shares the width
        let (items, _) =
            place(QaView::TileMedium.cell(), Some(4), &[vec!["a".into(), "b".into()]], R::new(0.0, 0.0, 400.0, 400.0));
        assert_eq!(items[1].2.x, 100.0);
    }

    #[test]
    fn items_are_added_deleted_moved_and_kept() {
        let mut q = QuickAccess::default();
        assert!(q.add("fill"));
        assert_eq!(q.sets[0].groups.last().unwrap().last().unwrap(), "fill");
        q.chosen = Some(0);
        assert!(q.delete_chosen(false));
        assert_eq!(q.sets[0].groups[0], vec!["redo".to_owned()]);
        // redo after cut
        assert!(q.move_item(0, 3));
        assert_eq!(
            q.sets[0].groups[0],
            vec!["clear".to_owned(), "cut".to_owned(), "redo".to_owned(), "copy".to_owned(), "paste".to_owned()]
        );
        q.new_set(true);
        assert_eq!((q.sets.len(), q.current, q.sets[2].name.as_str()), (3, 2, "Set 3"));
        q.view = QaView::TileLarge;
        let mut back = QuickAccess::default();
        back.apply_json(&q.to_json());
        assert_eq!(
            QuickAccess { drag: None, chosen: None, ..back },
            QuickAccess { drag: None, chosen: None, ..q.clone() }
        );
        q.current = 0;
        q.restore();
        assert_eq!(q.sets[0], stock_sets()[0]);
    }

    #[test]
    fn the_stock_items_are_ours_to_draw() {
        for key in stock_sets().iter().flat_map(|s| s.groups.iter().flatten()) {
            assert!(
                [SETTINGS_KEY, BRUSH_UP, BRUSH_DOWN].contains(&key.as_str())
                    || super::super::build::button_named(key).is_some(),
                "{key}"
            );
        }
    }
}
