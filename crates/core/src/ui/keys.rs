//! What a key does: the commands and tools with the keys they have now (as set in Shortcut Settings,
//! else the ones the app comes with), and those keys in the menus.
//!
//! A command's name (as its changed keys are kept by): a palette's, an option's and a tool's is its
//! button's on the command bar (`palette:`, `option:`, `tool:`, ...); any other's is `menu:` and the
//! action it does, so it holds when the menus are put in another order (an action renamed: its old name
//! goes to `shortcuts::FORMER`). A key has one command. Tools may share a key: pressed again it goes on
//! to the next of them, and held it takes its tool for the moment.
//!
//! The keys the app comes with are the menus', the commands' and the tools' own tables', read off by
//! asking them about every key there is. Measured: which tools have which letter. GUESSES: a command
//! greyed in its menu does nothing by its key either; a pop-up palette with no button showing opens
//! where the pointer is.

use std::sync::OnceLock;

use super::bar_tools::{self, lasting};
use super::draw::R;
use super::hits::Action;
use super::layer_comps::{self, CompDo};
use super::menus::{self, Item};
use super::{Ui, bar_lists, bar_settings, palettes, workspaces};
use crate::commands::{self, Command};
use crate::editor::Editor;
use crate::layers::LayerAction;
use crate::shortcuts::{KeyMap, Keys, names};
use crate::touch::{ToolMode, Touches};

const MENU: &str = "menu:";
/// The letters of the tools that don't draw, and of their sub tools with one of their own (measured).
const LETTERS: [(&str, char); 10] = [
    ("tool:Liquify", 'J'),
    ("subTool:Operation\tOperation\tObject", 'O'),
    ("subTool:Operation\tOperation\tSelect layer", 'D'),
    ("tool:Figure", 'U'),
    ("tool:Comic", 'T'),
    ("tool:Ruler", 'U'),
    ("tool:Correct line", 'Y'),
    ("subTool:Move\tMove\tHand", 'H'),
    ("subTool:Move\tMove\tRotate", 'R'),
    ("tool:Eyedropper", 'I'),
];
/// The commands with a key, or that can have one, that none of the lists have a line for: they follow the
/// options.
const MORE: [(&str, Action); 8] = [
    ("Switch to transparent color", Action::ClearColour),
    ("Change layer color", Action::Layer(LayerAction::LayerColour)),
    // (the reference has a command for each of these; where its lists have them: GUESS)
    (layer_comps::words(CompDo::Previous), Action::Comps(CompDo::Previous)),
    (layer_comps::words(CompDo::Next), Action::Comps(CompDo::Next)),
    (layer_comps::words(CompDo::Save), Action::Comps(CompDo::Save)),
    (layer_comps::words(CompDo::Add), Action::Comps(CompDo::Add)),
    (layer_comps::words(CompDo::Delete), Action::Comps(CompDo::Delete)),
    (layer_comps::words(CompDo::ShowAdded), Action::Comps(CompDo::ShowAdded)),
];
/// The modifiers in the order a command's keys are listed (Ctrl, Shift, Alt).
const HELD: [(bool, bool, bool); 8] = [
    (false, false, false),
    (true, false, false),
    (false, true, false),
    (false, false, true),
    (false, true, true),
    (true, true, false),
    (true, false, true),
    (true, true, true),
];

/// The name of the command `a` does (none: nothing that can have a key).
pub(crate) fn id_of(a: Action) -> Option<&'static str> {
    match a {
        // (a workspace of one's own is only known by its place in a list that changes)
        Action::Nothing | Action::NotYet | Action::WorkspaceLoad(workspaces::Which::Own(_)) => None,
        Action::TakeTool(key) => Some(key),
        _ => bar_lists::key(a).or_else(|| lasting(&format!("{MENU}{a:?}"))),
    }
}

/// The key the app comes with for each command, its name and what it does.
fn made() -> &'static [(Keys, &'static str, Action)] {
    static MADE: OnceLock<Vec<(Keys, &'static str, Action)>> = OnceLock::new();
    MADE.get_or_init(|| {
        let mut all = Vec::new();
        for name in names() {
            for (ctrl, shift, alt) in HELD {
                let action = menus::shortcut(&name, ctrl, shift, alt).or_else(|| command_of(&name, ctrl, shift, alt));
                let id = action.and_then(id_of);
                if let (Some(a), Some(id), Some(keys)) = (action, id, Keys::new(&name, ctrl, shift, alt)) {
                    all.push((keys, id, a));
                }
            }
        }
        all
    })
}

/// The names of the commands and tools the app has a key for.
#[cfg(test)]
pub(crate) fn names_made() -> impl Iterator<Item = &'static str> {
    made().iter().map(|m| m.1).chain(LETTERS.iter().map(|l| l.0))
}

/// The view's and the brush size's commands by their keys (the pen's and the eraser's are their tools').
fn command_of(name: &str, ctrl: bool, shift: bool, alt: bool) -> Option<Action> {
    let c = commands::shortcut(name, ctrl, shift, alt)?;
    (!matches!(c, Command::Pen | Command::Eraser)).then_some(Action::Cmd(c))
}

/// The letter tool `id` comes with.
fn letter(e: &Editor, id: &str) -> Option<char> {
    let own = id.strip_prefix("tool:").and_then(|name| e.tools().tools.iter().find(|t| t.name == name));
    own.map(|t| t.key).or_else(|| LETTERS.iter().find(|l| l.0 == id).map(|l| l.1))
}

/// The keys the app comes with for command `id`.
pub(crate) fn made_for(e: &Editor, id: &str) -> Vec<Keys> {
    if bar_tools::is_tool(id) {
        let key = letter(e, id).and_then(|c| Keys::new(&c.to_string(), false, false, false));
        return key.into_iter().collect();
    }
    made().iter().filter(|m| m.1 == id).map(|m| m.0.clone()).collect()
}

/// Command `id`'s keys with `map`'s changes.
pub(crate) fn keys_of(e: &Editor, map: &KeyMap, id: &str) -> Vec<Keys> {
    map.get(id).map_or_else(|| made_for(e, id), <[Keys]>::to_vec)
}

/// The tools with `keys`, in the Tool palette's order, a tool before its groups and sub tools.
fn tools_with(e: &Editor, map: &KeyMap, keys: &Keys) -> Vec<&'static str> {
    let of_slots = palettes::SLOTS.iter().filter_map(|s| lasting(&format!("tool:{}", s.name)));
    let made = of_slots.chain(LETTERS.iter().map(|l| l.0).filter(|id| !id.starts_with("tool:")));
    let made = made.filter(|id| map.get(id).is_none() && made_for(e, id).contains(keys));
    let changed = map.iter().filter(|(id, k)| bar_tools::is_tool(id) && k.contains(keys));
    let mut all: Vec<_> = made
        .chain(changed.filter_map(|(id, _)| lasting(id)))
        .filter_map(|id| Some((bar_tools::slot_of(e, id)?, id.matches('\t').count(), id)))
        .collect();
    all.sort_unstable();
    all.into_iter().map(|t| t.2).collect()
}

/// The commands and tools that would lose `keys` to command `id`: a command's keys are its alone, tools
/// share theirs among themselves.
pub(crate) fn owners(e: &Editor, map: &KeyMap, keys: &Keys, id: &str) -> Vec<&'static str> {
    let made = made().iter().filter(|m| m.0 == *keys && map.get(m.1).is_none()).map(|m| m.1);
    let changed = map.iter().filter(|(i, k)| !bar_tools::is_tool(i) && k.contains(keys));
    let mut all: Vec<_> = made.chain(changed.filter_map(|(i, _)| lasting(i))).collect();
    if !bar_tools::is_tool(id) {
        all.extend(tools_with(e, map, keys));
    }
    all.retain(|i| *i != id);
    all
}

/// Shortcut Settings' list `source` as a tree: Command Bar Settings' own, the pop-up palettes under a
/// line of theirs (measured), and the options followed by [`MORE`].
pub(crate) fn tree(ui: &Ui, e: &Editor, source: usize) -> Vec<Item> {
    let mut lines = bar_settings::tree(ui, e, source);
    if source == bar_lists::PALETTES {
        return vec![bar_settings::branch("Show/hide pop-up palettes".to_owned(), lines)];
    }
    if source == bar_lists::OPTIONS {
        let more = MORE
            .iter()
            .map(|(label, a)| Item { action: Some(*a), ..bar_settings::branch((*label).to_owned(), Vec::new()) });
        lines.extend(more);
    }
    lines
}

/// The line of command `id` in `items` or under them: its words, and whether it can be used now.
fn line_of(items: &[Item], id: &str) -> Option<(String, Action, bool)> {
    items.iter().find_map(|it| {
        if let Some(a) = it.action.filter(|a| id_of(*a) == Some(id)) {
            return Some((bar_settings::words(&it.label), a, it.enabled));
        }
        line_of(&it.sub, id).map(|(words, a, on)| (words, a, on && it.enabled))
    })
}

/// What command `id` does and whether it can be done now (none: there is no such command any more).
fn action_of(ui: &Ui, e: &Editor, id: &str) -> Option<(Action, bool)> {
    if !id.starts_with(MENU) {
        return bar_lists::button(id).map(|b| (b.2, true));
    }
    let more = MORE.iter().find(|m| id_of(m.1) == Some(id)).map(|m| (m.1, true));
    more.or_else(|| line_of(&bar_settings::tree(ui, e, 0), id).map(|(_, a, on)| (a, on)))
}

/// Command `id` in words.
pub(crate) fn label(ui: &Ui, e: &Editor, id: &str) -> String {
    if bar_tools::is_tool(id) {
        return bar_tools::label(id).to_owned();
    }
    if !id.starts_with(MENU) {
        return bar_lists::button(id).and_then(|b| bar_lists::words(b.2)).unwrap_or_else(|| id.to_owned());
    }
    let more = MORE.iter().find(|m| id_of(m.1) == Some(id)).map(|m| m.0.to_owned());
    more.or_else(|| line_of(&bar_settings::tree(ui, e, 0), id).map(|l| menus::tablet_words(&l.0)))
        .unwrap_or_else(|| id.strip_prefix(MENU).unwrap_or(id).to_owned())
}

/// The command `keys` give, a tool's keys left to [`Ui::later_key`]: what it does, or nothing while it
/// is greyed.
fn command(ui: &Ui, e: &Editor, keys: &Keys) -> Option<Option<Action>> {
    let map = &e.prefs().shortcuts;
    let mut changed = map.iter().filter(|(id, k)| !bar_tools::is_tool(id) && k.contains(keys));
    if let Some((a, on)) = changed.find_map(|(id, _)| action_of(ui, e, id)) {
        return Some(on.then_some(a));
    }
    if tools_with(e, map, keys).iter().any(|id| map.get(id).is_some()) {
        return None;
    }
    let a = menus::shortcut(keys.key(), keys.ctrl, keys.shift, keys.alt)?;
    id_of(a).is_none_or(|id| map.get(id).is_none()).then_some(Some(a))
}

/// The menus' lines with the keys set for them (those as made keep the menus' own words for them).
pub(crate) fn show_keys(e: &Editor, items: &mut [Item]) {
    let map = &e.prefs().shortcuts;
    if map.is_empty() {
        return;
    }
    for it in items {
        show_keys(e, &mut it.sub);
        if let Some(keys) = it.action.and_then(id_of).and_then(|id| map.get(id)) {
            it.keys = keys.first().and_then(|k| lasting(&k.text())).unwrap_or("");
        }
    }
}

/// A tool's key held down: since when (seconds), and what was in hand before it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ToolHold {
    keys: Keys,
    since: f64,
    slot: u8,
    mode_sub: u8,
    comic_group: u8,
    /// The group and each group's sub tool of the tool the key took, as they were.
    taken: Option<(usize, usize, Vec<usize>)>,
}

impl Ui {
    /// A key of the menus' and the other commands' pressed with nothing typed and no dialog open.
    pub(crate) fn command_key(&mut self, e: &mut Editor, t: &mut Touches, keys: &Keys) -> bool {
        let Some(a) = command(self, e, keys) else { return false };
        if let Some(a) = a {
            self.act(e, t, a);
            if matches!(a, Action::PopPalette(_)) {
                self.pop_from = Some(self.pointer_at);
            }
        }
        true
    }

    /// A key the interface didn't take, pressed at `now` (seconds): the next tool that has it, else the
    /// view's and the brush size's commands. True when it did something.
    pub(crate) fn later_key(&mut self, e: &mut Editor, t: &mut Touches, keys: &Keys, now: f64) -> bool {
        if self.tool_key_down(e, t, keys, now) {
            return true;
        }
        let Some(a) = command_of(keys.key(), keys.ctrl, keys.shift, keys.alt) else { return false };
        if id_of(a).is_some_and(|id| e.prefs().shortcuts.get(id).is_some()) {
            return false;
        }
        self.act(e, t, a);
        true
    }

    /// A tool's key pressed: the next tool that has it in hand, and the press kept while the key is
    /// down; the key already held pressed again (the system repeating it) is taken and does nothing more.
    fn tool_key_down(&mut self, e: &mut Editor, t: &mut Touches, keys: &Keys, now: f64) -> bool {
        if self.tool_hold.as_ref().is_some_and(|h| h.keys == *keys) {
            return true;
        }
        let list = tools_with(e, &e.prefs().shortcuts, keys);
        let next = match list.iter().rposition(|id| bar_tools::in_hand(self, e, id)) {
            Some(i) => (i + 1) % list.len().max(1),
            // the next one down the Tool palette from the tool in hand, else the first
            None => list.iter().position(|id| bar_tools::slot_of(e, id) > Some(self.slot)).unwrap_or(0),
        };
        let Some(id) = list.get(next) else { return false };
        let taken = bar_tools::engine_tool(e, id).and_then(|i| {
            let tool = e.tools().tools.get(i)?;
            Some((i, tool.selected, tool.groups.iter().map(|g| g.selected).collect()))
        });
        self.tool_hold = Some(ToolHold {
            keys: keys.clone(),
            since: now,
            slot: self.slot,
            mode_sub: self.mode_sub,
            comic_group: self.comic_group,
            taken,
        });
        self.take_bar_tool(e, t, id);
        self.bump();
        true
    }

    /// Key `name` let go at `now` (seconds): a tool's key held at least the preferences' hold time with
    /// the temporary switch on gives back what was in hand before it. True when it did.
    pub(crate) fn tool_key_up(&mut self, e: &mut Editor, t: &mut Touches, name: &str, now: f64) -> bool {
        let Some(h) = self.tool_hold.take_if(|h| h.keys.key().eq_ignore_ascii_case(name)) else { return false };
        let p = e.prefs();
        if !p.tool_hold || now - h.since < f64::from(p.tool_hold_ms) / 1000.0 {
            return false;
        }
        // the sub tools of the tool the key took, then the tool before it
        if let Some((i, group, subs)) = h.taken
            && e.tools().current() == i
        {
            let shown = e.tools().tool().map_or(0, |x| x.selected);
            if let Some(sub) = subs.get(shown) {
                e.tools_mut().select_sub_tool(*sub);
            }
            e.tools_mut().select_group(group);
        }
        self.press_tool(e, t, h.slot);
        if palettes::slot_mode(h.slot) != ToolMode::Draw {
            self.comic_group = h.comic_group;
            self.mode_sub = h.mode_sub;
            t.mode = self.sub_mode(h.mode_sub);
            e.set_correct_tool(if let ToolMode::Correct(s) = t.mode { Some(s) } else { None });
            e.hold_liquify(t.mode == ToolMode::Liquify);
        }
        self.bump();
        true
    }

    /// Where a pop-up palette opened by its key hangs from, with no button of it showing.
    pub(crate) fn popped_from(&self) -> Option<R> {
        self.pop_from.map(|(x, y)| R::new(x, y, 0.0, 0.0))
    }
}
