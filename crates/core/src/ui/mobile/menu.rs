//! The phone layout's main menu (measured on the phone, 2.57 px a unit): the whole screen under the
//! edit bar's first button, a title row (the menu's name in the middle; at the top a close button
//! at its right, in a submenu a back arrow with the parent's name at its left), then a row for each
//! line, wide and well apart, groups further apart, scrolling. Its lines are the menus' (`menus`):
//! starting over, Simple Mode, the app's settings and the menu bar's menus less Window.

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
/// The words' sizes and the marks' are ours, fitted to the measured ink (the words 180 px across for
/// "Return to Home", capitals 19 px; the chevron's ink 16 x 30 px, the close button's 37 px).
/// The title row (measured 77 px), its words (capitals 20 px), its close button (ink 37 px, its middle
/// 50 px in from the right), a submenu's back arrow (ink 23 x 41 px, its middle 28 px in) and the
/// parent's name after it (from 66 px in, capitals 16 px).
pub const TITLE: f32 = px(77.0);
const TITLE_TEXT: f32 = px(23.4);
const CLOSE: (f32, f32) = (px(50.0), px(46.0));
const BACK: (f32, f32) = (px(28.0), px(41.0));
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
const WORDS: (f32, f32) = (px(176.0), px(21.9));
const CHEVRON: (f32, f32) = (px(28.5), px(54.0));
const TICK: (f32, f32) = (px(29.0), px(18.0));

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
/// and the menu bar's menus without Window (and without Story, which the measured grade hasn't).
const TOP_LINES: [Top; 11] = [
    Top { label: "Return to Home", icon: Icon::AppLogo, menu: None, action: Some(Action::NotYet) },
    Top { label: "Switch to Simple Mode", icon: Icon::SimpleMode, menu: None, action: Some(Action::SimpleMode(true)) },
    Top { label: "App Settings", icon: Icon::Preferences, menu: None, action: None },
    Top { label: "File", icon: Icon::Open, menu: Some(0), action: None },
    Top { label: "Edit", icon: Icon::PenEdit, menu: Some(1), action: None },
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
            (None, None) => menus::logo_items(),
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

/// The lines shown at `path` (the rows opened from the top list down), the picture of the top line
/// they are under, and the title and the parent's name.
pub fn shown(ui: &Ui, e: &Editor, path: &[u8]) -> (Vec<Item>, Option<Icon>, String, Option<String>) {
    let mut items = top_items(ui, e);
    let mut title = "Menu".to_owned();
    let mut parent = None;
    let mut icon = None;
    for (depth, i) in path.iter().enumerate() {
        // the top lines count without the separator
        let Some(it) = items.get(usize::from(*i)).cloned() else { break };
        if depth == 0 {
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
    item.action.and_then(build::button_key).and_then(build::button_icon).or(top)
}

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

/// The panel in `area`: its title row and its list under it.
pub fn panel(area: R) -> (R, R) {
    let r = R::new(area.x, area.y + TOP.min(area.h), area.w, (area.h - TOP).max(0.0));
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

/// Draws the main menu over everything under its top.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, th: &Theme) {
    let Some(path) = ui.mobile.menu.clone() else { return };
    let (items, top, title, parent) = shown(ui, e, &path);
    let (head, body) = panel(ui.area);
    // the shadow over the screen above it
    let steps = 5;
    for k in 0..steps {
        let h = SHADOW / steps as f32;
        let a = (k + 1) as u32 * 8;
        out.rect_a(R::new(head.x, head.y - SHADOW + k as f32 * h, head.w, h), a << 24, 0.0);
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
    let scroll = ScrollId::MainMenu;
    let offset = super::super::palettes::scroll_list(out, ui, scroll, body, content(&items), th);
    out.clip(body);
    let words = super::super::layout::words_text(WORDS.1);
    for (y, i) in rows(&items) {
        let Some(it) = items.get(i) else { continue };
        let r = R::new(body.x + SIDE, body.y + y - offset, (body.w - 2.0 * SIDE).max(0.0), ROW);
        if r.bottom() < body.y || r.y > body.bottom() {
            continue;
        }
        out.rect(r, row_fill(ui, th, it.enabled));
        let ink = if it.enabled { th.icon } else { th.icon_disabled };
        let text = if it.enabled { th.text } else { th.text_disabled };
        let icon = if path.is_empty() {
            TOP_LINES.iter().find(|t| t.label == it.label).map(|t| t.icon)
        } else {
            picture(it, top)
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
        if !it.sub.is_empty() {
            let (x, side) = CHEVRON;
            out.icon(R::new(r.right() - x - side / 2.0, r.y, side, r.h), Icon::ChevronRight, side, ink);
        }
        out.hit(r, Hit::Act(Action::MainMenuRow(i as u8)));
    }
    out.unclip();
}

impl Ui {
    /// The main menu's button: the menu shown from its top list, or shut.
    pub(crate) fn main_menu(&mut self) {
        self.mobile.menu = if self.mobile.menu.is_some() { None } else { Some(Vec::new()) };
        self.mobile.open = None;
        self.scroll.remove(&ScrollId::MainMenu);
        self.bump();
    }

    /// A row of the main menu: a submenu opened, else its command run and the menu shut at once
    /// (measured).
    pub(crate) fn main_menu_row(&mut self, e: &mut Editor, t: &mut Touches, i: u8) {
        let Some(path) = self.mobile.menu.clone() else { return };
        let (items, ..) = shown(self, e, &path);
        let Some(item) = items.get(usize::from(i)) else { return };
        if !item.enabled {
            return;
        }
        if !item.sub.is_empty() {
            let mut deeper = path;
            deeper.push(i);
            self.mobile.menu = Some(deeper);
            self.scroll.remove(&ScrollId::MainMenu);
            self.bump();
            return;
        }
        self.mobile.menu = None;
        self.bump();
        if let Some(a) = item.action {
            self.act(e, t, a);
        }
    }

    /// The main menu's back arrow: the list above.
    pub(crate) fn main_menu_back(&mut self) {
        if let Some(path) = self.mobile.menu.as_mut() {
            path.pop();
        }
        self.scroll.remove(&ScrollId::MainMenu);
        self.bump();
    }
}
