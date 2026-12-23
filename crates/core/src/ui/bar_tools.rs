//! Tools, tool groups and sub tools as buttons of the command bar and the selection launcher: dragged
//! there from the Tool palette and the Tool Group palette (the guide: without opening Command Bar
//! Settings; a sub tool the same way), or taken from the settings' Tools list. A press takes the tool in
//! hand; its button is lit while it is.
//!
//! Each is kept by its names (`subTool:Pen<tab>Pen<tab>G-pen`), so it holds when the lists are put in
//! another order; a renamed one is followed, a deleted one's button stays, greyed, until taken off.

use std::collections::BTreeSet;
use std::sync::Mutex;

use super::Ui;
use super::bar_settings::{self, Bar, BarDrag};
use super::build;
use super::draw::{Out, R};
use super::hits::{Action, Hit};
use super::icons::Icon;
use super::layout::Palette;
use super::menus::Item;
use super::palettes::{self, SLOTS};
use super::theme::Theme;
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
}

/// `key` as long as the app runs (the bars' buttons and commands hold their keys so); none past
/// [`MOST`] different ones.
fn lasting(key: &str) -> Option<&'static str> {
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
        palettes::group_icon(group, of_tool(tool)?)
    } else {
        let (tool, rest) = key.strip_prefix(SUB)?.split_once(BETWEEN)?;
        rest.split_once(BETWEEN)?;
        of_tool(tool)?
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
        let t = tools.iter().position(|t| plain(&t.name) == tool)?;
        let g = tools.get(t)?.groups.iter().position(|g| plain(&g.name) == group)?;
        return Some(Named::Group(t, g));
    }
    let (tool, rest) = key.strip_prefix(SUB)?.split_once(BETWEEN)?;
    let (group, sub) = rest.split_once(BETWEEN)?;
    let t = tools.iter().position(|t| plain(&t.name) == tool)?;
    let groups = &tools.get(t)?.groups;
    let within = |g: usize| groups.get(g)?.sub_tools.iter().position(|s| plain(&s.name) == sub).map(|s| (g, s));
    let home = groups.iter().position(|g| plain(&g.name) == group).and_then(within);
    let (g, s) = home.or_else(|| (0..groups.len()).find_map(within))?;
    Some(Named::Sub(t, g, s))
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
        None => false,
    }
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
        v.push(line(s.name, Some(key), groups.unwrap_or_default()));
    }
    v
}

/// The names of the tool, group and sub tool in hand, as their buttons are kept by.
pub(crate) fn names_in_hand(e: &Editor) -> [String; 3] {
    let set = e.tools();
    let (tool, group) = (set.tool().map(|t| plain(&t.name)), set.group().map(|g| plain(&g.name)));
    [tool.unwrap_or_default(), group.unwrap_or_default(), plain(&set.sub_tool().name)]
}

/// The sub tool or the group in hand was renamed (its names were `before`): its buttons follow.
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
        selection_launcher: bar(&p.selection_launcher),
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

    /// The press on a Tool palette button or a tool group's (`hit`) moved to (`x`, `y`): it follows the
    /// pointer, for the command bar to take. `ready`: it went far enough (a finger held it first).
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
            _ => None,
        };
        let Some(key) = key else { return false };
        self.bar_tool = Some(BarDrag { key, label: label(key).to_owned(), at: (x, y) });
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
        Some(BarDrag { key, label: label(key).to_owned(), at: (x, y) })
    }

    /// A tool dragged let go at (`x`, `y`): on the command bar its button goes there (from its place on
    /// it, when it has one). False elsewhere.
    pub(crate) fn bar_tool_drop(&mut self, e: &mut Editor, key: &str, x: f32, y: f32) -> bool {
        let Some((g, i, _)) = build::bar_drop_at(self, e, Bar::Command, R::default(), x, y) else { return false };
        let mut layout = Bar::Command.layout(self.desktop, self.mobile_shown(), e.prefs());
        bar_settings::place_button(&mut layout, key, g, i);
        e.set_prefs(Bar::Command.keep(e.prefs(), Some(layout)));
        e.mark_settings_changed();
        true
    }
}

/// Draws a tool dragged towards the command bar: its name at the pointer, a red line on the bar where
/// it will land (ours, as a line dragged from Command Bar Settings).
pub(super) fn draw_drag(out: &mut Out, ui: &Ui, e: &Editor, th: &Theme) {
    let Some(d) = ui.bar_tool.clone().or_else(|| ui.sub_tool_out(e)) else { return };
    let line = build::bar_drop_at(ui, e, Bar::Command, R::default(), d.at.0, d.at.1).map(|l| l.2);
    build::bar_drag_marks(out, &d, ui.layout_frame().command_bar, line, th);
}
