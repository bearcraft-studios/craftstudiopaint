//! The phone layout's menus as sheets (measured on the phone, 2.57 px a unit): a title row (the
//! menu's name in the middle; at the top a close button at its right, in a submenu a back arrow with
//! the parent's name at its left), then a row for each line, wide and well apart, groups further
//! apart, scrolling. The main menu fills the screen under the edit bar's first button, its lines the
//! menus' (`menus`: starting over, Simple Mode, the app's settings and the menu bar's menus less
//! Window), each with its picture and, a command, its quick access mark. A palette's menu fills the
//! screen over the palette, from the top down to the palette, its rows without pictures; the
//! canvas's menu the whole screen (GUESS: not captured).

use super::super::Ui;
use super::super::build;
use super::super::draw::{Align, Out, R};
use super::super::hits::{Action, Hit, ScrollId};
use super::super::icons::Icon;
use super::super::menus::{self, Item};
use super::super::theme::{Theme, ThemeKind};
use super::px;
use crate::editor::Editor;
use crate::touch::Touches;

/// The panel's top under the area's (measured: 79 px, the edit bar's menu button showing over it), a
/// shadow fading up over what shows there (13 px).
pub const TOP: f32 = px(79.0);
const SHADOW: f32 = px(13.0);
/// The words' sizes and the marks' are ours, fitted on the phone to the measured ink (the words 181 px across for
/// "Return to Home", capitals 19 px; the chevron's ink 16 x 30 px, the close button's 37 px).
/// The title row (measured 77 px), its words (capitals 20 px), its close button (ink 37 px, its middle
/// 50 px in from the right), a submenu's back arrow (ink 23 x 41 px, its middle 28 px in) and the
/// parent's name after it (from 66 px in, capitals 16 px).
pub const TITLE: f32 = px(77.0);
const TITLE_TEXT: f32 = px(24.7);
const CLOSE: (f32, f32) = (px(50.0), px(46.0));
const BACK: (f32, f32) = (px(28.0), px(72.0));
const PARENT: (f32, f32) = (px(66.0), px(18.7));
/// The rows (measured: 77 px tall, 27 px in from either side, 26 px apart and 51 px between groups,
/// the first 27 px under the title row): the picture's middle 88 px into the row (50 px of ink), the
/// words from 176 px (capitals 19 px), the submenu's chevron's middle 28.5 px in from the row's right
/// (ink 16 x 30 px), a tick's middle 29 px in.
pub const ROW: f32 = px(77.0);
pub const SIDE: f32 = px(27.0);
pub const GAP: f32 = px(26.0);
pub const GROUP_GAP: f32 = px(51.0);
const PICTURE: (f32, f32) = (px(88.0), px(50.0));
const WORDS: (f32, f32) = (px(176.0), px(25.7));
const CHEVRON: (f32, f32) = (px(28.5), px(54.0));
const TICK: (f32, f32) = (px(29.0), px(18.0));

/// The quick access mark at a command's right (measured: its ink 47 x 44 px, its middle 36 px in from
/// the row's right): Quick Access's picture with a plus on a solid square at its upper right.
const QUICK: (f32, f32) = (px(36.0), px(32.0));
const QUICK_BADGE: f32 = px(17.0);
/// A palette's menu's shadow over the palette's strip under it (measured: 13 px fading).
const SHADOW_UNDER: f32 = px(13.0);

/// A menu shown as a sheet: the main menu (none) or another menu (a palette's, the canvas's) and the
/// rows opened from its top list down.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sheet {
    pub menu: Option<u8>,
    pub path: Vec<u8>,
}

impl Sheet {
    /// The main menu's top list.
    pub fn main() -> Sheet {
        Sheet::default()
    }

    /// Menu `menu`'s lines (`build::menu_items`).
    pub fn of(menu: u8) -> Sheet {
        Sheet { menu: Some(menu), path: Vec::new() }
    }
}

/// The menus that open as sheets in the phone layout: the palettes' and the canvas's.
pub fn as_sheet(menu: u8) -> bool {
    use super::super::{
        ALIGN_MENU, APPROX_MENU, AUTO_MENU, BLEND_MENU, CANVAS_MENU, COLOUR_SET_MENU, COMPS_MENU, DOC_MENU, GROUP_MENU,
        HISTORY_MENU, INFO_MENU, LAYER_MENU, MATERIAL_MENU, QUICK_MENU, SEARCH_MENU, SETTINGS_MENU, SUB_MENU,
    };
    let materials = super::super::layout::MATERIAL_PALETTES.len() as u8;
    matches!(
        menu,
        GROUP_MENU
            | SETTINGS_MENU
            | LAYER_MENU
            | SUB_MENU
            | HISTORY_MENU
            | COLOUR_SET_MENU
            | BLEND_MENU
            | APPROX_MENU
            | INFO_MENU
            | CANVAS_MENU
            | DOC_MENU
            | QUICK_MENU
            | ALIGN_MENU
            | AUTO_MENU
            | COMPS_MENU
            | SEARCH_MENU
    ) || (MATERIAL_MENU..MATERIAL_MENU + materials).contains(&menu)
}

/// The light theme's rows as measured (a greyed one a shade darker); the dark one's from its theme.
const ROW_LIGHT: u32 = 0xF5F5F5;
const GREYED_ROW_LIGHT: u32 = 0xEBEBEB;

/// A top line of the main menu: its words, its picture and what it opens or does.
struct Top {
    label: &'static str,
    icon: Icon,
    /// The menu bar's menu it opens (none: [`Top::action`] or the app's settings).
    menu: Option<usize>,
    action: Option<Action>,
}

/// The top list as shipped (measured): Return to Home and Switch to Simple Mode, then App Settings
/// and the menu bar's menus without Window. Story after Edit, as on the menu bar (the measured grade
/// hasn't Story: its place and picture GUESS).
const TOP_LINES: [Top; 12] = [
    Top { label: "Return to Home", icon: Icon::AppLogo, menu: None, action: Some(Action::NotYet) },
    Top { label: "Switch to Simple Mode", icon: Icon::SimpleMode, menu: None, action: Some(Action::SimpleMode(true)) },
    Top { label: "App Settings", icon: Icon::AppMark, menu: None, action: None },
    Top { label: "File", icon: Icon::Open, menu: Some(0), action: None },
    Top { label: "Edit", icon: Icon::PenEdit, menu: Some(1), action: None },
    Top { label: "Story", icon: Icon::FramePanels, menu: Some(2), action: None },
    Top { label: "Animation", icon: Icon::Timeline, menu: Some(3), action: None },
    Top { label: "Layer", icon: Icon::TabLayer, menu: Some(4), action: None },
    Top { label: "Select", icon: Icon::SelectRectangle, menu: Some(5), action: None },
    Top { label: "View", icon: Icon::Grid, menu: Some(6), action: None },
    Top { label: "Filter", icon: Icon::GaussianBlur, menu: Some(7), action: None },
    Top { label: "Help", icon: Icon::Question, menu: Some(9), action: None },
];

/// The top list's lines with their submenus, a group's first line after a separator (measured: the
/// first two, then the rest).
pub fn top_items(ui: &Ui, e: &Editor) -> Vec<Item> {
    let mut v = Vec::new();
    for (i, top) in TOP_LINES.iter().enumerate() {
        if i == 2 {
            v.push(Item { separator: true, ..line("", None) });
        }
        let sub = match (top.menu, top.action) {
            (Some(m), _) => build::menu_items(ui, e, m as u8),
            (None, None) => menus::phone_app_items(),
            _ => Vec::new(),
        };
        let enabled = top.action.is_some() || sub.iter().any(|s| s.enabled);
        v.push(Item { sub, enabled, ..line(top.label, top.action) });
    }
    v
}

fn line(label: &str, action: Option<Action>) -> Item {
    Item { label: label.to_owned(), keys: "", action, enabled: true, checked: false, sub: Vec::new(), separator: false }
}

/// The lines `sheet` shows (the rows opened from its top list down), the picture of the main menu's
/// top line they are under, and the title and the parent's name.
pub fn shown(ui: &Ui, e: &Editor, sheet: &Sheet) -> (Vec<Item>, Option<Icon>, String, Option<String>) {
    let mut items = match sheet.menu {
        None => top_items(ui, e),
        Some(m) => build::menu_items(ui, e, m),
    };
    let mut title = if sheet.menu == Some(super::super::DOC_MENU) { "Canvases" } else { "Menu" }.to_owned();
    let mut parent = None;
    let mut icon = None;
    for (depth, i) in sheet.path.iter().enumerate() {
        // the top lines count without the separator
        let Some(it) = items.get(usize::from(*i)).cloned() else { break };
        if depth == 0 && sheet.menu.is_none() {
            icon = TOP_LINES.iter().find(|t| t.label == it.label).map(|t| t.icon);
        }
        parent = Some(title);
        title = it.label.clone();
        items = it.sub;
    }
    (items, icon, title, parent)
}

/// A line's own picture: the command bar's for its action where it has one, else the top line's.
fn picture(item: &Item, top: Option<Icon>) -> Option<Icon> {
    let own = PICTURES.iter().find(|p| p.0 == item.label).map(|p| p.1);
    own.or_else(|| item.action.and_then(build::button_key).and_then(build::button_icon)).or(top)
}

/// The File menu's lines whose picture isn't their button's (the kinds measured: a page with a clock, a
/// stack of pages, a picture being saved, a folder being left).
const PICTURES: [(&str, Icon); 11] = [
    ("Create new from device storage...", Icon::New),
    ("Recent", Icon::PageClock),
    ("Save Duplicate", Icon::Duplicate),
    ("Export to photo library", Icon::SavePicture),
    ("Export (Single Layer)", Icon::Duplicate),
    ("Flatten and save to device storage", Icon::OpenOut),
    ("Export multiple pages", Icon::OpenOut),
    ("Export animation", Icon::OpenOut),
    ("Special Export", Icon::OpenOut),
    ("Timelapse", Icon::OpenOut),
    ("File operation/Share...", Icon::OpenOut),
];

/// Each row's place in the list's content (from its top) and its line's place among the items.
pub fn rows(items: &[Item]) -> Vec<(f32, usize)> {
    let mut y = SIDE;
    let mut out = Vec::new();
    let mut group = false;
    for (i, it) in items.iter().enumerate() {
        if it.separator {
            group = !out.is_empty();
            continue;
        }
        if group {
            y += GROUP_GAP - GAP;
            group = false;
        }
        out.push((y, i));
        y += ROW + GAP;
    }
    out
}

/// The list's content's height.
fn content(items: &[Item]) -> f32 {
    rows(items).last().map_or(0.0, |(y, _)| y + ROW + SIDE)
}

/// Where `sheet` shows: its title row and its list under it. The main menu under the edit bar's first
/// button; a palette's menu from the area's top down to the popped up palette; the canvas's the whole
/// area.
pub fn panel(ui: &Ui, sheet: &Sheet) -> (R, R) {
    let area = ui.area;
    let f = super::frame_of(ui);
    let r = match sheet.menu {
        // (on the phone's side beside the edit bar, the screen's whole height: measured)
        None if f.side && !ui.mobile.work_only => {
            R::new(f.canvas.x, area.y, (area.right() - f.canvas.x).max(1.0), area.h)
        }
        None => R::new(area.x, area.y + TOP.min(area.h), area.w, (area.h - TOP).max(0.0)),
        Some(m) if ![super::super::CANVAS_MENU, super::super::DOC_MENU].contains(&m) && ui.popped_any() => {
            let popup = f.popup;
            if f.side {
                // (on the phone's side all the palette leaves of the screen: measured)
                let r = R::new(area.x, area.y, (popup.x - area.x).max(1.0), area.h);
                return r.split_top(TITLE.min(r.h));
            }
            R::new(area.x, area.y, area.w, (popup.y - area.y).max(TITLE))
        }
        Some(_) => area,
    };
    r.split_top(TITLE.min(r.h))
}

fn row_fill(ui: &Ui, th: &Theme, enabled: bool) -> u32 {
    match (ui.theme, enabled) {
        (ThemeKind::Light, true) => ROW_LIGHT,
        (ThemeKind::Light, false) => GREYED_ROW_LIGHT,
        (ThemeKind::Dark, true) => th.bar,
        (ThemeKind::Dark, false) => th.header,
    }
}

/// A shadow `h` tall fading away from the panel's edge at `edge`, upward (`up`) or down.
fn shadow(out: &mut Out, x: f32, w: f32, edge: f32, h: f32, up: bool) {
    let steps = 5;
    let step = h / steps as f32;
    for k in 0..steps {
        // the darkest next to the panel
        let a = (steps - k) as u32 * 8;
        let y = if up { edge - (k + 1) as f32 * step } else { edge + k as f32 * step };
        out.rect_a(R::new(x, y, w, step), a << 24, 0.0);
    }
}

/// Draws the sheet shown over everything under its top.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, th: &Theme) {
    let Some(sheet) = ui.mobile.menu.clone() else { return };
    let main = sheet.menu.is_none();
    let (items, top, title, parent) = shown(ui, e, &sheet);
    let (head, body) = panel(ui, &sheet);
    if main {
        // the shadow over the screen above it
        shadow(out, head.x, head.w, head.y, SHADOW, true);
    } else if body.bottom() < ui.area.bottom() - 1.0 {
        // over the palette under it
        shadow(out, head.x, head.w, body.bottom(), SHADOW_UNDER, false);
    }
    out.hit(R::new(head.x, head.y, head.w, head.h + body.h), Hit::Block);
    out.rect(head, th.bar);
    let size = super::super::layout::words_text(TITLE_TEXT);
    out.text(head, title, size, th.text, Align::Centre);
    match parent {
        None => {
            let (right, ink) = CLOSE;
            let b = R::new(head.right() - right - head.h / 2.0, head.y, head.h, head.h);
            out.icon(b, Icon::Close, ink, th.icon);
            out.hit(b, Hit::Act(Action::MainMenu));
        }
        Some(name) => {
            let (x, ink) = BACK;
            let b = R::new(head.x + x - ink / 2.0, head.y, ink, head.h);
            out.icon(b, Icon::ChevronLeft, ink, th.icon);
            let (from, words) = PARENT;
            let named = R::new(head.x + from, head.y, head.w / 3.0, head.h);
            out.text(named, name, super::super::layout::words_text(words), th.text, Align::Left);
            out.hit(R::new(head.x, head.y, from + head.w / 4.0, head.h), Hit::Act(Action::MainMenuBack));
        }
    }
    out.rect(body, th.list);
    if main
        && super::frame_of(ui).side
        && let Some((last, above)) = sheet.path.split_last()
    {
        // (on the phone's side the list above stays at the left, its row lit: measured)
        let (left, right) = body.split_left(body.w / 2.0);
        let above = Sheet { path: above.to_vec(), ..sheet.clone() };
        let (rows, top, ..) = shown(ui, e, &above);
        list(out, ui, th, left, &rows, &above, top, Some(usize::from(*last)));
        list(out, ui, th, right, &items, &sheet, top, None);
    } else {
        list(out, ui, th, body, &items, &sheet, top, None);
    }
    super::late_bars(out, ui);
}

/// The rows `items` of `sheet` in `body`; `lit`: they are the list above, this row of it open.
#[allow(clippy::too_many_arguments)]
fn list(
    out: &mut Out,
    ui: &mut Ui,
    th: &Theme,
    body: R,
    items: &[Item],
    sheet: &Sheet,
    top: Option<Icon>,
    lit: Option<usize>,
) {
    let main = sheet.menu.is_none();
    let scroll = if lit.is_some() { ScrollId::MenuBeside } else { ScrollId::MainMenu };
    let offset = super::super::palettes::scroll_list(out, ui, scroll, body, content(items), th);
    out.clip(body);
    let words = super::super::layout::words_text(WORDS.1);
    for (y, i) in rows(items) {
        let Some(it) = items.get(i) else { continue };
        let r = R::new(body.x + SIDE, body.y + y - offset, (body.w - 2.0 * SIDE).max(0.0), ROW);
        if r.bottom() < body.y || r.y > body.bottom() {
            continue;
        }
        let fill = if lit == Some(i) { th.chosen_row } else { row_fill(ui, th, it.enabled) };
        out.rect(r, fill);
        let ink = if it.enabled { th.icon } else { th.icon_disabled };
        let text = if it.enabled { th.text } else { th.text_disabled };
        let icon = match (main, sheet.path.is_empty()) {
            (false, _) => None,
            (true, true) => TOP_LINES.iter().find(|t| t.label == it.label).map(|t| t.icon),
            (true, false) => picture(it, top),
        };
        let (px_in, side) = PICTURE;
        if let Some(icon) = icon {
            out.icon(R::new(r.x + px_in - side / 2.0, r.y, side, r.h), icon, side, ink);
        }
        if it.checked {
            let (x, side) = TICK;
            out.icon(R::new(r.x + x - side / 2.0, r.y, side, r.h), Icon::MenuTick, side, ink);
        }
        let (from, _) = WORDS;
        let label = menus::tablet_words(&it.label);
        out.text(
            R::new(r.x + from, r.y, (r.w - from - 2.0 * CHEVRON.0).max(0.0), r.h),
            label,
            words,
            text,
            Align::Left,
        );
        let press = if lit.is_some() { Action::MainMenuBeside(i as u8) } else { Action::MainMenuRow(i as u8) };
        out.hit(r, Hit::Act(press));
        if !it.sub.is_empty() {
            let (x, side) = CHEVRON;
            out.icon(R::new(r.right() - x - side / 2.0, r.y, side, r.h), Icon::ChevronRight, side, ink);
        } else if main && lit.is_none() {
            // the mark puts the command in Quick Access's set shown (as the reference); a command without
            // a button of ours says it isn't available yet
            let add = it.action.and_then(build::button_key);
            let action =
                add.map_or(Action::NotYet, |k| Action::Quick(super::super::quick_access::QuickAction::AddKey(k)));
            quick_mark(out, r, ink, row_fill(ui, th, it.enabled), action);
        }
    }
    out.unclip();
}

/// A command row's quick access mark at the right of `r`, doing `action`.
fn quick_mark(out: &mut Out, r: R, ink: u32, fill: u32, action: Action) {
    let (right, side) = QUICK;
    let (cx, cy) = (r.right() - right, r.y + r.h / 2.0);
    let b = QUICK_BADGE;
    out.icon(R::new(cx - side / 2.0 - b / 4.0, cy - side / 2.0 + b / 4.0, side, side), Icon::QuickAccess, side, ink);
    let badge = R::new(cx + side / 2.0 - b * 0.75, cy - side / 2.0 - b / 4.0, b, b);
    out.round(badge, ink, b * 0.15);
    let (long, thick) = (b * 0.62, b * 0.16);
    out.rect(badge.centred(long, thick), fill);
    out.rect(badge.centred(thick, long), fill);
    out.hit(R::new(cx - side, r.y, 2.0 * side, r.h), Hit::Act(action));
}

impl Ui {
    /// The main menu's button (and a sheet's close button): the main menu shown from its top list
    /// (the palette popped up put away), or the sheet shown shut.
    pub(crate) fn main_menu(&mut self) {
        if self.mobile.menu.take().is_none() {
            self.mobile.menu = Some(Sheet::main());
            self.palette_away();
        }
        self.scroll.remove(&ScrollId::MainMenu);
        self.bump();
    }

    /// Menu `menu` (a palette's, the canvas's) shown as a sheet.
    pub(crate) fn open_sheet(&mut self, menu: u8) {
        self.menu = None;
        self.popup = None;
        self.mobile.menu = Some(Sheet::of(menu));
        self.scroll.remove(&ScrollId::MainMenu);
        self.bump();
    }

    /// A row of the main menu: a submenu opened, else its command run and the menu shut at once
    /// (measured).
    pub(crate) fn main_menu_row(&mut self, e: &mut Editor, t: &mut Touches, i: u8) {
        let Some(sheet) = self.mobile.menu.clone() else { return };
        let (items, ..) = shown(self, e, &sheet);
        let Some(item) = items.get(usize::from(i)) else { return };
        if !item.enabled {
            return;
        }
        if !item.sub.is_empty() {
            let mut deeper = sheet;
            deeper.path.push(i);
            self.mobile.menu = Some(deeper);
            // (the list it was pressed in stays where it was, should it show beside)
            if let Some(off) = self.scroll.remove(&ScrollId::MainMenu) {
                self.scroll.insert(ScrollId::MenuBeside, off);
            }
            self.bump();
            return;
        }
        self.mobile.menu = None;
        self.bump();
        if let Some(a) = item.action {
            self.act(e, t, a);
        }
    }

    /// A row of the list above, shown beside the one open.
    pub(crate) fn main_menu_beside(&mut self, e: &mut Editor, t: &mut Touches, i: u8) {
        let off = self.scroll.get(&ScrollId::MenuBeside).copied();
        self.main_menu_back();
        if let Some(off) = off {
            self.scroll.insert(ScrollId::MainMenu, off);
        }
        self.main_menu_row(e, t, i);
    }

    /// The back arrow: the list above.
    pub(crate) fn main_menu_back(&mut self) {
        if let Some(sheet) = self.mobile.menu.as_mut() {
            sheet.path.pop();
        }
        self.scroll.remove(&ScrollId::MainMenu);
        self.bump();
    }
}
