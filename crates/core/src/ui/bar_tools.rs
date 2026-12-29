//! Tools, tool groups and sub tools as buttons of the command bar and the selection launcher: dragged
//! there from the Tool palette and the Tool Group palette (the guide: without opening Command Bar
//! Settings; a sub tool the same way), or taken from the settings' Tools list. A press takes the tool in
//! hand; its button is lit while it is.
//!
//! Each is kept by its names (`subTool:Pen<tab>Pen<tab>G-pen`), so it holds when the lists are put in
//! another order; a renamed one is followed, a deleted one's button stays, greyed, until taken off.

use std::collections::BTreeSet;
use std::sync::Mutex;

use super::bar_settings::{self, Bar, BarDrag};
use super::build;
use super::draw::{Out, R};
use super::hits::{Action, Hit};
use super::icons::Icon;
use super::layout::Palette;
use super::menus::Item;
use super::palettes::{self, SLOTS};
use super::theme::Theme;
use super::{Dialog, OVERFLOW_MENU, Press, Ui};
use crate::editor::Editor;
use crate::touch::{ToolMode, Touches};

const TOOL: &str = "tool:";
const GROUP: &str = "toolGroup:";
const SUB: &str = "subTool:";
const BETWEEN: char = '\t';
/// The longest key taken from a kept layout, and the most different ones (ours).
const LONGEST: usize = 1024;
const MOST: usize = 4096;

/// What a button's key names, as the tools stand now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Named {
    /// A Tool palette button.
    Slot(u8),
    /// A tool's group, by their places.
    Group(usize, usize),
    /// A group's sub tool, by their places.
    Sub(usize, usize, usize),
    /// A group, or a sub tool in it, of a tool that doesn't draw (Operation, Figure, Ruler, Comic, ...),
    /// by its Tool palette button and their places.
    Other(u8, u8, Option<u8>),
}

/// The Tool palette button named `name` whose tool doesn't draw.
fn other_slot(name: &str) -> Option<u8> {
    SLOTS.iter().position(|s| s.name == name && s.mode != ToolMode::Draw).map(|i| i as u8)
}

/// What a key's names stand for among the tools that don't draw, and its picture (as the Tool Group
/// palette's).
fn other(tool: &str, group: &str, sub: Option<&str>) -> Option<(Named, Icon)> {
    let slot = other_slot(tool)?;
    let groups = palettes::slot_groups(slot);
    let g = groups.iter().position(|g| g.0 == group)?;
    let Some(sub) = sub else {
        let icon = if palettes::is_comic(palettes::slot_mode(slot)) {
            palettes::comic_group_icon(g as u8)
        } else {
            SLOTS.get(usize::from(slot))?.icon
        };
        return Some((Named::Other(slot, g as u8, None), icon));
    };
    let subs = &groups.get(g)?.1;
    let s = subs.iter().position(|s| s.0 == sub)?;
    Some((Named::Other(slot, g as u8, Some(s as u8)), subs.get(s)?.1))
}

/// `key` as long as the app runs (the bars' buttons and commands hold their keys so); none past
/// [`MOST`] different ones.
pub(super) fn lasting(key: &str) -> Option<&'static str> {
    static KEYS: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut keys = KEYS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(k) = keys.get(key) {
        return Some(k);
    }
    if key.len() > LONGEST || keys.len() >= MOST {
        return None;
    }
    let k: &'static str = Box::leak(key.to_owned().into_boxed_str());
    keys.insert(k);
    Some(k)
}

/// A name as it stands in a key.
fn plain(name: &str) -> String {
    name.replace(BETWEEN, " ")
}

fn slot_key(slot: u8) -> Option<&'static str> {
    let s = SLOTS.get(usize::from(slot)).filter(|s| s.tool.is_some() || s.mode != ToolMode::Draw)?;
    lasting(&format!("{TOOL}{}", s.name))
}

fn group_key(tool: &str, group: &str) -> Option<&'static str> {
    lasting(&format!("{GROUP}{}{BETWEEN}{}", plain(tool), plain(group)))
}

fn sub_key(tool: &str, group: &str, sub: &str) -> Option<&'static str> {
    lasting(&format!("{SUB}{}{BETWEEN}{}{BETWEEN}{}", plain(tool), plain(group), plain(sub)))
}

/// The button `key` names (none: not a tool's key): its lasting key, its picture (its tool's, or its
/// group's own) and what it does.
pub(crate) fn button(key: &str) -> Option<(&'static str, Icon, Action)> {
    let of_tool = |name: &str| SLOTS.iter().find(|s| s.tool == Some(name)).map(|s| s.icon);
    let icon = if let Some(name) = key.strip_prefix(TOOL) {
        SLOTS.iter().find(|s| s.name == name && (s.tool.is_some() || s.mode != ToolMode::Draw))?.icon
    } else if let Some(names) = key.strip_prefix(GROUP) {
        let (tool, group) = names.split_once(BETWEEN)?;
        match of_tool(tool) {
            Some(icon) => palettes::group_icon(group, icon),
            None => other(tool, group, None)?.1,
        }
    } else {
        let (tool, rest) = key.strip_prefix(SUB)?.split_once(BETWEEN)?;
        let (group, sub) = rest.split_once(BETWEEN)?;
        match of_tool(tool) {
            Some(icon) => icon,
            None => other(tool, group, Some(sub))?.1,
        }
    };
    let key = lasting(key)?;
    Some((key, icon, Action::TakeTool(key)))
}

/// The words of the button `key` (its tip and its line): the tool's, the group's or the sub tool's name.
pub(crate) fn label(key: &str) -> &str {
    let names = key.split_once(':').map_or(key, |k| k.1);
    names.rsplit(BETWEEN).next().unwrap_or(names)
}

/// What `key` names now; a sub tool moved to another of its tool's groups is found there.
fn named(e: &Editor, key: &str) -> Option<Named> {
    let tools = &e.tools().tools;
    if let Some(name) = key.strip_prefix(TOOL) {
        return SLOTS.iter().position(|s| s.name == name).map(|i| Named::Slot(i as u8));
    }
    if let Some(names) = key.strip_prefix(GROUP) {
        let (tool, group) = names.split_once(BETWEEN)?;
        let Some(t) = tools.iter().position(|t| plain(&t.name) == tool) else {
            return other(tool, group, None).map(|o| o.0);
        };
        let g = tools.get(t)?.groups.iter().position(|g| plain(&g.name) == group)?;
        return Some(Named::Group(t, g));
    }
    let (tool, rest) = key.strip_prefix(SUB)?.split_once(BETWEEN)?;
    let (group, sub) = rest.split_once(BETWEEN)?;
    let Some(t) = tools.iter().position(|t| plain(&t.name) == tool) else {
        return other(tool, group, Some(sub)).map(|o| o.0);
    };
    let groups = &tools.get(t)?.groups;
    let within = |g: usize| groups.get(g)?.sub_tools.iter().position(|s| plain(&s.name) == sub).map(|s| (g, s));
    let home = groups.iter().position(|g| plain(&g.name) == group).and_then(within);
    let (g, s) = home.or_else(|| (0..groups.len()).find_map(within))?;
    Some(Named::Sub(t, g, s))
}

/// Whether `key` names a tool, a tool group or a sub tool.
pub(crate) fn is_tool(key: &str) -> bool {
    [TOOL, GROUP, SUB].iter().any(|k| key.starts_with(k))
}

/// The Tool palette button the tool of `key` stands under (none: it is gone).
pub(crate) fn slot_of(e: &Editor, key: &str) -> Option<u8> {
    match named(e, key)? {
        Named::Slot(i) | Named::Other(i, ..) => Some(i),
        Named::Group(t, _) | Named::Sub(t, ..) => e.tools().tools.get(t).map(|t| palettes::slot_of_tool(&t.name)),
    }
}

/// The drawing tool `key` takes, by its place among them (none: one that doesn't draw).
pub(crate) fn engine_tool(e: &Editor, key: &str) -> Option<usize> {
    match named(e, key)? {
        Named::Slot(i) => {
            let name = SLOTS.get(usize::from(i))?.tool?;
            e.tools().tools.iter().position(|t| t.name == name)
        }
        Named::Group(t, _) | Named::Sub(t, ..) => Some(t),
        Named::Other(..) => None,
    }
}

/// Whether the tool of `key` is still there.
pub(crate) fn there(e: &Editor, key: &str) -> bool {
    named(e, key).is_some()
}

/// Whether the tool of `key` is the one in hand (its button lit, as the Tool palette's).
pub(crate) fn in_hand(ui: &Ui, e: &Editor, key: &str) -> bool {
    let set = e.tools();
    let drawing = palettes::slot_mode(ui.slot) == ToolMode::Draw;
    let group = |t: usize, g: usize| drawing && set.current() == t && set.tool().is_some_and(|x| x.selected == g);
    match named(e, key) {
        Some(Named::Slot(i)) => ui.slot == i,
        Some(Named::Group(t, g)) => group(t, g),
        Some(Named::Sub(t, g, s)) => group(t, g) && set.group().is_some_and(|x| x.selected == s),
        Some(Named::Other(slot, g, s)) => {
            let its_group = !palettes::is_comic(palettes::slot_mode(slot)) || ui.comic_group == g;
            ui.slot == slot && its_group && s.is_none_or(|s| ui.mode_sub == s)
        }
        None => false,
    }
}

/// The key of the tool in hand with its group and sub tool (its button's alone when they have none).
pub(crate) fn hand_key(ui: &Ui, e: &Editor) -> Option<&'static str> {
    if palettes::slot_mode(ui.slot) == ToolMode::Draw {
        let [tool, group, sub] = names_in_hand(e);
        return sub_key(&tool, &group, &sub);
    }
    let groups = palettes::slot_groups(ui.slot);
    let g = if palettes::is_comic(palettes::slot_mode(ui.slot)) { usize::from(ui.comic_group) } else { 0 };
    let sub = groups.get(g).and_then(|(group, subs)| {
        let name = &subs.get(usize::from(ui.mode_sub))?.0;
        sub_key(SLOTS.get(usize::from(ui.slot))?.name, group, name)
    });
    sub.or_else(|| slot_key(ui.slot))
}

/// The colour a sub tool's icon stands on, when it was given one (as on the Tool palette).
pub(crate) fn tile(e: &Editor, key: &str) -> Option<u32> {
    match named(e, key)? {
        Named::Sub(t, g, s) => e.tools().tools.get(t)?.groups.get(g)?.sub_tools.get(s)?.icon_colour,
        _ => None,
    }
}

/// The Tools list of Command Bar Settings: the Tool palette's tools, under each its groups, under each
/// its sub tools (GUESS: how the list is ordered); every line can be put on the bar.
pub(crate) fn lines(e: &Editor) -> Vec<Item> {
    let line = |label: &str, key: Option<&'static str>, sub: Vec<Item>| Item {
        label: label.to_owned(),
        keys: "",
        action: Some(key.map_or(Action::Nothing, Action::TakeTool)),
        enabled: true,
        checked: false,
        sub,
        separator: false,
    };
    let mut v = Vec::new();
    for (i, s) in SLOTS.iter().enumerate() {
        let Some(key) = slot_key(i as u8) else { continue };
        let tool = s.tool.and_then(|name| e.tools().tools.iter().find(|t| t.name == name));
        let groups = tool.map(|t| {
            let subs = |g: &craftstudiopaint_engine::tools::ToolGroup| {
                g.sub_tools.iter().map(|s| line(&s.name, sub_key(&t.name, &g.name, &s.name), Vec::new())).collect()
            };
            t.groups.iter().map(|g| line(&g.name, group_key(&t.name, &g.name), subs(g))).collect()
        });
        let others = || {
            let subs = |g: &str, subs: &[(String, Icon)]| {
                subs.iter().map(|(name, _)| line(name, sub_key(s.name, g, name), Vec::new())).collect()
            };
            let groups = palettes::slot_groups(i as u8);
            groups.iter().map(|(g, list)| line(g, group_key(s.name, g), subs(g, list))).collect()
        };
        v.push(line(s.name, Some(key), groups.unwrap_or_else(others)));
    }
    v
}

/// The names of the tool, group and sub tool in hand, as their buttons are kept by.
pub(crate) fn names_in_hand(e: &Editor) -> [String; 3] {
    let set = e.tools();
    let (tool, group) = (set.tool().map(|t| plain(&t.name)), set.group().map(|g| plain(&g.name)));
    [tool.unwrap_or_default(), group.unwrap_or_default(), plain(&set.sub_tool().name)]
}

/// The sub tool or the group in hand was renamed (its names were `before`): its buttons and its shortcuts follow.
pub(crate) fn follow_names(e: &mut Editor, before: &[String; 3]) {
    let after = names_in_hand(e);
    if after == *before {
        return;
    }
    let [tool, group, sub] = before;
    let own = format!("{SUB}{tool}{BETWEEN}{group}{BETWEEN}{sub}");
    let whole = format!("{GROUP}{tool}{BETWEEN}{group}");
    let within = format!("{SUB}{tool}{BETWEEN}{group}{BETWEEN}");
    let now = |key: &String| -> String {
        let [t, g, s] = &after;
        if *key == own {
            format!("{SUB}{t}{BETWEEN}{g}{BETWEEN}{s}")
        } else if *key == whole {
            format!("{GROUP}{t}{BETWEEN}{g}")
        } else if let Some(other) = key.strip_prefix(&within) {
            format!("{SUB}{t}{BETWEEN}{g}{BETWEEN}{other}")
        } else {
            key.clone()
        }
    };
    let bar = |kept: &Option<Vec<Vec<String>>>| -> Option<Vec<Vec<String>>> {
        kept.as_ref().map(|k| k.iter().map(|g| g.iter().map(now).collect()).collect())
    };
    let p = e.prefs();
    let next = crate::prefs::Prefs {
        command_bar: bar(&p.command_bar),
        phone_bar: bar(&p.phone_bar),
        selection_launcher: bar(&p.selection_launcher),
        shortcuts: p.shortcuts.renamed(now),
        ..p.clone()
    };
    if next != *p {
        e.set_prefs(next);
        e.mark_settings_changed();
    }
}

impl Ui {
    /// A tool's button on a bar pressed: that tool (and its group and sub tool) in hand.
    pub(crate) fn take_bar_tool(&mut self, e: &mut Editor, t: &mut Touches, key: &str) {
        let (tool, group, sub) = match named(e, key) {
            Some(Named::Slot(i)) => return self.press_tool(e, t, i),
            Some(Named::Group(tool, group)) => (tool, group, None),
            Some(Named::Sub(tool, group, sub)) => (tool, group, Some(sub)),
            Some(Named::Other(slot, group, sub)) => {
                self.press_tool(e, t, slot);
                self.activate(e, t, Hit::Group(group.into()));
                if let Some(sub) = sub {
                    self.activate(e, t, Hit::SubTool(sub.into()));
                }
                return;
            }
            None => return,
        };
        let Some(name) = e.tools().tools.get(tool).map(|t| t.name.clone()) else { return };
        self.press_tool(e, t, palettes::slot_of_tool(&name));
        e.tools_mut().select_group(group);
        if let Some(sub) = sub {
            e.tools_mut().select_sub_tool(sub);
        }
        self.sub_ticks.1.clear();
    }

    /// The press on a Tool palette button, a tool group's or a sub tool of a tool that doesn't draw
    /// (`hit`) moved to (`x`, `y`): it follows the pointer, for the command bar to take. `ready`: it went
    /// far enough (a finger held it first). (A drawing tool's sub tool moves along its list: `reorder`.)
    pub(crate) fn bar_tool_follow(&mut self, e: &Editor, hit: Hit, ready: bool, x: f32, y: f32) -> bool {
        if let Some(d) = self.bar_tool.as_mut() {
            d.at = (x, y);
            return true;
        }
        if !ready || self.simple || self.mobile_shown() {
            return false;
        }
        let key = match hit {
            Hit::Tool(i) => slot_key(i),
            Hit::Group(i) if palettes::slot_mode(self.slot) == ToolMode::Draw => {
                e.tools().tool().and_then(|t| t.groups.get(usize::from(i)).and_then(|g| group_key(&t.name, &g.name)))
            }
            Hit::Group(i) => {
                let groups = palettes::slot_groups(self.slot);
                let tool = SLOTS.get(usize::from(self.slot));
                groups.get(usize::from(i)).zip(tool).and_then(|(g, s)| group_key(s.name, g.0))
            }
            Hit::SubTool(i) if palettes::slot_mode(self.slot) != ToolMode::Draw => {
                let mut groups = palettes::slot_groups(self.slot);
                let comic = palettes::is_comic(palettes::slot_mode(self.slot));
                let at = if comic { usize::from(self.comic_group) } else { 0 };
                let group = (at < groups.len()).then(|| groups.swap_remove(at));
                group
                    .zip(SLOTS.get(usize::from(self.slot)))
                    .and_then(|((g, subs), s)| subs.get(usize::from(i)).and_then(|(name, _)| sub_key(s.name, g, name)))
            }
            _ => None,
        };
        let Some(key) = key else { return false };
        self.bar_tool = Some(BarDrag { key, label: label(key).to_owned(), at: (x, y), from: None });
        true
    }

    /// The sub tool dragged along its list as the command bar takes it, once the pointer has left the
    /// Tool Group palette.
    pub(crate) fn sub_tool_out(&self, e: &Editor) -> Option<BarDrag> {
        let (i, x, y) = self.reorder?;
        if self.simple || self.mobile_shown() {
            return None;
        }
        let room = super::docking::room_of(self, Palette::ToolGroup)?;
        if room.contains(x, y) {
            return None;
        }
        let (t, g) = (e.tools().tool()?, e.tools().group()?);
        let key = sub_key(&t.name, &g.name, &g.sub_tools.get(i)?.name)?;
        Some(BarDrag { key, label: label(key).to_owned(), at: (x, y), from: None })
    }

    /// The bar whose buttons move by dragging them now: the one Command Bar Settings is about while it
    /// shows, else the command bar (none under another dialog, in Simple Mode or on the phone).
    fn moving_bar(&self) -> Option<Bar> {
        if self.simple || self.mobile_shown() {
            return None;
        }
        match &self.dialog {
            Some(Dialog::BarSettings(b)) => Some(b.bar),
            Some(_) => None,
            None => Some(Bar::Command),
        }
    }

    /// Whether `r` is the command bar or one of its buttons, all as tall as it (but for the rounding a
    /// button's rectangle takes as it is cut to the bar).
    fn of_command_bar(&self, r: R) -> bool {
        let bar = self.layout_frame().command_bar;
        (r.y - bar.y).abs() < 0.01 && (r.h - bar.h).abs() < 0.01
    }

    /// Whether what takes a press at `at` is the command bar itself: its ground or one of its buttons
    /// (greyed ones too), not something lying over it.
    pub(super) fn on_command_bar(&self, at: (f32, f32)) -> bool {
        let bar = self.layout_frame().command_bar;
        let top = Out::hit_at(&self.hits, at.0, at.1);
        self.moving_bar() == Some(Bar::Command)
            && self.dialog.is_none()
            && bar.contains(at.0, at.1)
            && top.is_some_and(|(r, h)| {
                self.of_command_bar(r) && h != Hit::MenuTitle(OVERFLOW_MENU) && h != Hit::Backdrop
            })
    }

    /// Press `p` on a bar's button moved to (`x`, `y`), far enough: the button follows the pointer.
    /// `ready`: Ctrl is held (read) or the button was held still first (ours: for a finger and a pen);
    /// while the bar's settings show it follows at once (read).
    pub(crate) fn bar_button_follow(&mut self, e: &Editor, p: &Press, ready: bool, x: f32, y: f32) -> bool {
        let Some(bar) = self.moving_bar() else { return false };
        let picking = matches!(p.hit, Hit::BarButton(..));
        // (by where the press was taken: the Save button's list, open now, lies over the bar)
        let own = self.dialog.is_none() && self.of_command_bar(p.rect);
        if !(picking || (ready && own)) {
            return false;
        }
        let Some((_, _, b)) = build::bar_button_at(self, e, bar, p.start.0, p.start.1) else { return false };
        // (the Save button's list opened by the press closes)
        self.menu = None;
        self.tip = None;
        self.refresh_tip();
        let label = build::button_words(self, e, &b);
        self.bar_tool = Some(BarDrag { key: b.key, label, at: (x, y), from: Some(bar) });
        true
    }

    /// A button dragged let go at (`x`, `y`): on its bar it goes there (from its place on it, when it has
    /// one); one lifted from the bar and let go well off it is taken away (ours: the bar's own height
    /// further), nearer it stays. False when a tool from a palette is let go off the bar.
    pub(crate) fn bar_tool_drop(&mut self, e: &mut Editor, d: &BarDrag, x: f32, y: f32) -> bool {
        let bar = d.from.unwrap_or(Bar::Command);
        let was = bar.layout(self.desktop, self.mobile_shown(), e.prefs());
        let mut layout = was.clone();
        if let Some((g, i, _)) = build::bar_drop_at(self, e, bar, R::default(), x, y) {
            bar_settings::place_button(&mut layout, d.key, g, i);
        } else if d.from.is_none() {
            return false;
        } else if build::bar_rect(self, e, bar).is_none_or(|r| !r.inset(-r.h).contains(x, y)) {
            bar_settings::take_button(&mut layout, d.key);
        }
        if layout != was {
            self.keep_bar(e, bar, layout);
        }
        true
    }

    /// `bar` kept as `layout`; nothing on it is chosen for the settings' Delete any more.
    pub(super) fn keep_bar(&mut self, e: &mut Editor, bar: Bar, layout: Vec<Vec<String>>) {
        if let Some(Dialog::BarSettings(b)) = self.dialog.as_mut() {
            b.button = None;
        }
        e.set_prefs(bar.keep(e.prefs(), Some(layout)));
        e.mark_settings_changed();
        self.bump();
    }
}

/// A command bar button's own menu (read: Delete, and the bar's menu opens its settings; both in one:
/// ours); the bar's ground has the settings alone.
pub(super) fn bar_menu(ui: &Ui) -> Vec<Item> {
    let line = |label: &str, action: Action| Item {
        label: label.to_owned(),
        keys: "",
        action: Some(action),
        enabled: true,
        checked: false,
        sub: Vec::new(),
        separator: false,
    };
    let delete = ui.bar_menu_of.map(|(g, i)| line("Delete", Action::BarTakeOff(g, i)));
    delete.into_iter().chain([line("Command Bar Settings...", Action::BarSettings)]).collect()
}

/// Draws a tool dragged towards the command bar, or a bar's button on its way: its name at the pointer, a
/// red line on the bar where it will land (ours, as a line dragged from Command Bar Settings).
pub(super) fn draw_drag(out: &mut Out, ui: &Ui, e: &Editor, th: &Theme) {
    let Some(d) = ui.bar_tool.clone().or_else(|| ui.sub_tool_out(e)) else { return };
    let to = d.from.unwrap_or(Bar::Command);
    let line = build::bar_drop_at(ui, e, to, R::default(), d.at.0, d.at.1).map(|l| l.2);
    build::bar_drag_marks(out, &d, build::bar_rect(ui, e, to).unwrap_or_default(), line, th);
}
