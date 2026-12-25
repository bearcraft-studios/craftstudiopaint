//! The tools in hand: tools, their groups and sub tools, each sub tool's current settings and the
//! ones "reset to default" brings back, and which is chosen. Each tool remembers its chosen group
//! and each group its chosen sub tool.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::defaults::{self, ToolDef};
use crate::optools::{self, OpSettings};
use crate::subtool::{BrushSettings, Correction, ToolKind};

/// A sub tool of one's own's brush size, pixels (GUESS: the reference's new tool's size not known).
pub const CUSTOM_SIZE: f32 = 10.0;

/// Which sub tool one is, wherever it stands: no two have the same number as long as the app runs. One
/// moved keeps its own, a copy is another sub tool and gets the next (so cloning gives a new one). It says
/// nothing of what the sub tool is like: any two compare equal.
#[derive(Debug)]
pub struct SubToolId(u64);

impl SubToolId {
    pub fn number(&self) -> u64 {
        self.0
    }
}

impl Default for SubToolId {
    fn default() -> SubToolId {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        SubToolId(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl Clone for SubToolId {
    fn clone(&self) -> SubToolId {
        SubToolId::default()
    }
}

impl PartialEq for SubToolId {
    fn eq(&self, _: &SubToolId) -> bool {
        true
    }
}

/// A sub tool: its name, its settings now, and its default settings; a tool that lays no strokes
/// (selection, fill, gradient, text) keeps its own settings beside them.
#[derive(Clone, Debug, PartialEq)]
pub struct SubTool {
    pub id: SubToolId,
    pub name: String,
    /// The default sub tool it was made from (its own name for a default one): copies and renamed
    /// ones are kept by it.
    pub origin: String,
    /// The colour its icon is drawn on (`0xRRGGBB`), if one was set.
    pub icon_colour: Option<u32>,
    /// The sub tool file it was brought in from (the key the app keeps the file under), if any.
    pub kept: Option<String>,
    pub settings: BrushSettings,
    /// An icon of its own (a PNG's bytes), as a file brought in may give it.
    pub icon_picture: Option<std::sync::Arc<Vec<u8>>>,
    pub initial: BrushSettings,
    pub op: Option<OpSettings>,
    pub op_initial: Option<OpSettings>,
    /// Its settings as they were when it was locked (none: not locked): changes stay possible, and
    /// the next time it is chosen they go back to these.
    pub locked: Option<Box<Locked>>,
}

/// A locked sub tool's settings, as they were when it was locked.
#[derive(Clone, Debug, PartialEq)]
pub struct Locked {
    pub settings: BrushSettings,
    pub op: Option<OpSettings>,
}

impl SubTool {
    pub fn is_locked(&self) -> bool {
        self.locked.is_some()
    }

    /// Locks it at its settings now, or unlocks it.
    pub fn set_locked(&mut self, on: bool) {
        self.locked = on.then(|| Box::new(Locked { settings: self.settings.clone(), op: self.op.clone() }));
    }

    /// A sub tool of one's own (Create custom tool): a plain hard round brush of `kind` (the
    /// official guide: a new tool starts as a plain round brush), made from no default (its origin
    /// is empty).
    pub fn custom(name: &str, kind: ToolKind) -> SubTool {
        let mut settings = BrushSettings::round(CUSTOM_SIZE);
        settings.kind = kind;
        settings.correction = Correction::default_pen();
        SubTool {
            id: SubToolId::default(),
            name: name.to_owned(),
            origin: String::new(),
            icon_colour: None,
            icon_picture: None,
            kept: None,
            initial: settings.clone(),
            settings,
            op: None,
            op_initial: None,
            locked: None,
        }
    }

    /// One of one's own (made by Create custom tool, not from a default or a file).
    pub fn is_custom(&self) -> bool {
        self.origin.is_empty() && self.kept.is_none() && self.op.is_none()
    }

    /// A locked sub tool's settings back to how they were when it was locked.
    fn back_to_locked(&mut self) {
        if let Some(l) = &self.locked {
            self.settings.clone_from(&l.settings);
            self.op.clone_from(&l.op);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolGroup {
    pub name: String,
    /// The name of the default group it started as (empty for one brought in from a file): a
    /// renamed group is still known by it.
    pub origin: String,
    pub sub_tools: Vec<SubTool>,
    pub selected: usize,
    /// The key of the tool group file or brush file it was brought in from (none: one of ours).
    pub file: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    /// The key that chooses it (tools may share one: pressing it again goes on to the next).
    pub key: char,
    pub groups: Vec<ToolGroup>,
    pub selected: usize,
}

impl Tool {
    pub fn group(&self) -> Option<&ToolGroup> {
        self.groups.get(self.selected)
    }

    /// Where its sub tool `sub` of a group called `group` stands: the group's and its own place (two groups
    /// may have one name, as a file brought in twice gives: the one that holds it).
    pub fn place_of(&self, group: &str, sub: &str) -> Option<(usize, usize)> {
        let mut named = self.groups.iter().enumerate().filter(|(_, g)| g.name == group);
        named.find_map(|(i, g)| Some((i, g.sub_tools.iter().position(|s| s.name == sub)?)))
    }
}

impl ToolGroup {
    pub fn sub_tool(&self) -> Option<&SubTool> {
        self.sub_tools.get(self.selected)
    }
}

/// Every tool, and the one in hand.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSet {
    pub tools: Vec<Tool>,
    current: usize,
    /// Settings handed out when a list is empty (never, with the defaults).
    fallback: SubTool,
    /// Choosing a sub tool here doesn't count as the user choosing it (a locked one keeps its
    /// changes): the choices are being walked through to read or write every sub tool.
    quiet: bool,
}

impl ToolSet {
    /// Our default tools (the drawing tools, then the selection, fill, gradient and text tools),
    /// the pencil in hand.
    pub fn defaults() -> ToolSet {
        let mut set = ToolSet::from_defs(defaults::TOOLS, defaults::START_TOOL);
        for t in optools::tools() {
            let subs = |defs: Vec<optools::OpSubToolDef>| -> Vec<SubTool> {
                defs.into_iter()
                    .map(|s| {
                        let carried = s.carrier.unwrap_or_else(optools::carrier);
                        SubTool {
                            id: SubToolId::default(),
                            name: s.name.to_owned(),
                            origin: s.name.to_owned(),
                            icon_colour: None,
                            icon_picture: None,
                            kept: None,
                            initial: carried.clone(),
                            settings: carried,
                            op_initial: Some(s.settings.clone()),
                            op: Some(s.settings),
                            locked: None,
                        }
                    })
                    .collect()
            };
            let group = |name: &str, selected: usize, sub_tools: Vec<SubTool>| ToolGroup {
                name: name.to_owned(),
                origin: name.to_owned(),
                selected,
                sub_tools,
                file: None,
            };
            let mut groups = vec![group(t.group, t.selected, subs(t.sub_tools))];
            groups.extend(t.more.into_iter().map(|(name, defs)| group(name, 0, subs(defs))));
            set.tools.push(Tool { name: t.name.to_owned(), key: t.key, selected: 0, groups });
        }
        set
    }

    pub fn from_defs(defs: &[ToolDef], current: usize) -> ToolSet {
        let tools: Vec<Tool> = defs
            .iter()
            .map(|t| Tool {
                name: t.name.to_owned(),
                key: t.key,
                selected: t.selected,
                groups: t
                    .groups
                    .iter()
                    .map(|g| ToolGroup {
                        name: g.name.to_owned(),
                        origin: g.name.to_owned(),
                        selected: g.selected,
                        file: None,
                        sub_tools: g
                            .sub_tools
                            .iter()
                            .map(|s| {
                                let settings = (s.settings)();
                                SubTool {
                                    id: SubToolId::default(),
                                    name: s.name.to_owned(),
                                    origin: s.name.to_owned(),
                                    icon_colour: None,
                                    icon_picture: None,
                                    kept: None,
                                    initial: settings.clone(),
                                    settings,
                                    op: None,
                                    op_initial: None,
                                    locked: None,
                                }
                            })
                            .collect(),
                    })
                    .collect(),
            })
            .collect();
        let current = current.min(tools.len().saturating_sub(1));
        let round = BrushSettings::round(10.0);
        ToolSet {
            tools,
            current,
            fallback: SubTool {
                id: SubToolId::default(),
                name: String::new(),
                origin: String::new(),
                icon_colour: None,
                icon_picture: None,
                kept: None,
                initial: round.clone(),
                settings: round,
                op: None,
                op_initial: None,
                locked: None,
            },
            quiet: false,
        }
    }

    /// The tool in hand's index.
    pub fn current(&self) -> usize {
        self.current
    }

    pub fn tool(&self) -> Option<&Tool> {
        self.tools.get(self.current)
    }

    pub fn group(&self) -> Option<&ToolGroup> {
        self.tool().and_then(Tool::group)
    }

    /// The sub tool in hand.
    pub fn sub_tool(&self) -> &SubTool {
        self.group().and_then(ToolGroup::sub_tool).unwrap_or(&self.fallback)
    }

    fn sub_tool_mut(&mut self) -> &mut SubTool {
        let found = self
            .tools
            .get_mut(self.current)
            .and_then(|t| t.groups.get_mut(t.selected))
            .and_then(|g| g.sub_tools.get_mut(g.selected));
        match found {
            Some(s) => s,
            None => &mut self.fallback,
        }
    }

    /// The settings in hand.
    pub fn settings(&self) -> &BrushSettings {
        &self.sub_tool().settings
    }

    pub fn settings_mut(&mut self) -> &mut BrushSettings {
        &mut self.sub_tool_mut().settings
    }

    /// The sub tool in hand's own settings when it lays no strokes.
    pub fn op(&self) -> Option<&OpSettings> {
        self.sub_tool().op.as_ref()
    }

    pub fn op_mut(&mut self) -> Option<&mut OpSettings> {
        self.sub_tool_mut().op.as_mut()
    }

    /// While on, choosing a sub tool doesn't count as the user choosing it: a locked one keeps
    /// its changes (for walking through every sub tool to read or write their settings).
    pub fn set_quiet(&mut self, on: bool) {
        self.quiet = on;
    }

    /// The sub tool in hand was just chosen: a locked one's settings go back to how they were when
    /// it was locked (the official guide: changes stay possible, the next choice brings them back).
    fn chosen(&mut self) {
        if !self.quiet {
            self.sub_tool_mut().back_to_locked();
        }
    }

    /// Takes tool `i` in hand (with the group and sub tool it last had).
    pub fn select_tool(&mut self, i: usize) -> bool {
        if i < self.tools.len() && i != self.current {
            self.current = i;
            self.chosen();
            true
        } else {
            false
        }
    }

    /// Chooses group `i` of the tool in hand.
    pub fn select_group(&mut self, i: usize) -> bool {
        match self.tools.get_mut(self.current) {
            Some(t) if i < t.groups.len() && i != t.selected => {
                t.selected = i;
                self.chosen();
                true
            }
            _ => false,
        }
    }

    /// Chooses sub tool `i` of the group in hand.
    pub fn select_sub_tool(&mut self, i: usize) -> bool {
        let g = self.tools.get_mut(self.current).and_then(|t| t.groups.get_mut(t.selected));
        match g {
            Some(g) if i < g.sub_tools.len() && i != g.selected => {
                g.selected = i;
                self.chosen();
                true
            }
            _ => false,
        }
    }

    /// The tool `key` chooses: the next one after the tool in hand that has it, round again.
    pub fn select_by_key(&mut self, key: char) -> bool {
        let key = key.to_ascii_uppercase();
        let n = self.tools.len();
        let next = (1..=n).map(|k| (self.current + k) % n).find(|&i| self.tools.get(i).is_some_and(|t| t.key == key));
        match next {
            Some(i) if i != self.current => {
                self.current = i;
                self.chosen();
                true
            }
            _ => false,
        }
    }

    /// The tool called `name`.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.tools.iter().position(|t| t.name == name)
    }

    /// The sub tool in hand's settings back to its defaults.
    pub fn reset_sub_tool(&mut self) {
        let s = self.sub_tool_mut();
        s.settings = s.initial.clone();
        s.op.clone_from(&s.op_initial);
    }

    /// The sub tool in hand's settings become its defaults.
    pub fn save_as_default(&mut self) {
        let s = self.sub_tool_mut();
        s.initial = s.settings.clone();
        s.op_initial.clone_from(&s.op);
    }

    fn group_mut(&mut self) -> Option<&mut ToolGroup> {
        self.tools.get_mut(self.current).and_then(|t| t.groups.get_mut(t.selected))
    }

    /// `base` if no sub tool of the group in hand has that name, else `base 2`, `base 3`...
    pub fn free_name(&self, base: &str) -> String {
        let taken = |n: &str| self.group().is_some_and(|g| g.sub_tools.iter().any(|s| s.name == n));
        let base = base.trim();
        let base = if base.is_empty() { "Tool" } else { base };
        if !taken(base) {
            return base.to_owned();
        }
        (2..).map(|i| format!("{base} {i}")).find(|n| !taken(n)).unwrap_or_default()
    }

    /// A copy of the sub tool in hand called `name` (made free in its group) at the end of its
    /// group, chosen (measured); its settings now are the copy's defaults too.
    pub fn duplicate_sub_tool(&mut self, name: &str, icon_colour: Option<u32>) -> bool {
        let Some(i) = self.group().map(|g| g.selected) else { return false };
        self.duplicate_sub_tool_at(i, name, icon_colour)
    }

    /// A copy of the group in hand's sub tool `i` called `name` (made free in its group) at the end
    /// of its group, chosen; as [`Self::duplicate_sub_tool`] does for the one in hand.
    pub fn duplicate_sub_tool_at(&mut self, i: usize, name: &str, icon_colour: Option<u32>) -> bool {
        let Some(mut copy) = self.group().and_then(|g| g.sub_tools.get(i)).cloned() else { return false };
        copy.name = self.free_name(name);
        copy.icon_colour = icon_colour;
        // ours: a copy starts unlocked
        copy.locked = None;
        let Some(g) = self.group_mut() else { return false };
        g.sub_tools.push(copy);
        g.selected = g.sub_tools.len() - 1;
        true
    }

    /// Sub tool `sub` (brought in from a file) at the end of the group in hand, chosen, its name
    /// made free there (measured); when the group in hand holds another sort of sub tool (it lays no
    /// strokes, or `sub` lays none), at the end of the first one that holds its sort, taken in hand.
    pub fn add_sub_tool(&mut self, mut sub: SubTool) -> bool {
        if !self.take_place_for(&sub) {
            return false;
        }
        sub.name = self.free_name(&sub.name);
        let Some(g) = self.group_mut() else { return false };
        g.sub_tools.push(sub);
        g.selected = g.sub_tools.len() - 1;
        true
    }

    /// Takes a group for `sub` in hand: the one in hand when its sub tools are of its sort, else the
    /// first of the first tool whose sub tools are (a drawing tool's by its kind). False when none is.
    fn take_place_for(&mut self, sub: &SubTool) -> bool {
        let sorted = |s: &SubTool| match (&s.op, &sub.op) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same_sort(b),
            _ => false,
        };
        if self.group().is_some_and(|g| g.sub_tools.iter().all(sorted)) {
            return true;
        }
        let (kind, draws) = (sub.settings.kind, sub.op.is_none());
        let first =
            |g: &ToolGroup| g.sub_tools.first().is_some_and(|s| sorted(s) && (!draws || s.settings.kind == kind));
        let Some((t, g)) = self.tools.iter().enumerate().find_map(|(t, tool)| {
            // (a drawing tool by its first group: the tool is of that kind)
            let groups = if draws { tool.groups.get(..1).unwrap_or_default() } else { &tool.groups };
            groups.iter().position(first).map(|g| (t, g))
        }) else {
            return false;
        };
        self.current = t;
        if !draws && let Some(tool) = self.tools.get_mut(t) {
            tool.selected = g;
        }
        true
    }

    /// Moves the group in hand's sub tool `from` to the end of the tool's group `group`, its name made
    /// free there; it is chosen there. False when that group holds another sort of sub tool, or the
    /// group in hand would be left without any.
    pub fn move_sub_tool_to_group(&mut self, from: usize, group: usize) -> bool {
        let Some(t) = self.tools.get_mut(self.current) else { return false };
        let here = t.selected;
        let Some(sub) = t.groups.get(here).filter(|g| g.sub_tools.len() > 1).and_then(|g| g.sub_tools.get(from)) else {
            return false;
        };
        let alike = |s: &SubTool| match (&s.op, &sub.op) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same_sort(b),
            _ => false,
        };
        if group == here || !t.groups.get(group).is_some_and(|g| g.sub_tools.iter().all(alike)) {
            return false;
        }
        let Some(g) = t.groups.get_mut(here) else { return false };
        let mut sub = g.sub_tools.remove(from);
        if g.selected >= from {
            g.selected = g.selected.saturating_sub(1);
        }
        t.selected = group;
        sub.name = self.free_name(&sub.name);
        let Some(g) = self.group_mut() else { return false };
        g.sub_tools.push(sub);
        g.selected = g.sub_tools.len() - 1;
        self.chosen();
        true
    }

    /// A group `name` holding `subs`, brought in from file `file`, at the end of the tool in
    /// hand's groups (the first tool whose sub tools are of the first one's kind when the tool in
    /// hand lays no strokes), chosen with its first sub tool; each sub tool's name made free in
    /// the tool (measured: a number after it, the first free from 2). False when no tool takes it.
    pub fn add_group(&mut self, name: &str, subs: Vec<SubTool>, file: Option<String>) -> bool {
        if !subs.first().is_some_and(|s| self.take_place_for(s)) {
            return false;
        }
        let Some(tool) = self.tools.get_mut(self.current) else { return false };
        let mut subs = subs;
        for k in 0..subs.len() {
            let taken = |n: &str, subs: &[SubTool]| {
                tool.groups.iter().any(|g| g.sub_tools.iter().any(|s| s.name == n))
                    || subs.iter().take(k).any(|s| s.name == n)
            };
            let Some(base) = subs.get(k).map(|s| s.name.trim().to_owned()) else { continue };
            let base = if base.is_empty() { "Tool".to_owned() } else { base };
            let free = if taken(&base, &subs) {
                (2..).map(|i| format!("{base} {i}")).find(|n| !taken(n, &subs)).unwrap_or_default()
            } else {
                base
            };
            if let Some(s) = subs.get_mut(k) {
                s.name = free;
            }
        }
        let name = if name.trim().is_empty() { "Tool group" } else { name.trim() };
        tool.groups.push(ToolGroup {
            name: name.chars().take(64).collect(),
            origin: String::new(),
            sub_tools: subs,
            selected: 0,
            file,
        });
        tool.selected = tool.groups.len() - 1;
        true
    }

    /// The group in hand renamed `name` (its spaces at the ends dropped, at most 64 characters);
    /// a name another group of the tool has takes the first free number after it (ours, as a sub
    /// tool's copy). False when the name is empty or the same.
    pub fn rename_group(&mut self, name: &str) -> bool {
        let name: String = name.trim().chars().filter(|c| !c.is_control()).take(64).collect();
        let Some(t) = self.tools.get_mut(self.current) else { return false };
        let at = t.selected;
        if name.is_empty() || t.groups.get(at).is_none_or(|g| g.name == name) {
            return false;
        }
        let taken = |n: &str| t.groups.iter().enumerate().any(|(i, g)| i != at && g.name == n);
        let free = if taken(&name) {
            (2..).map(|i| format!("{name} {i}")).find(|n| !taken(n)).unwrap_or_default()
        } else {
            name
        };
        let Some(g) = t.groups.get_mut(at) else { return false };
        g.name = free;
        true
    }

    /// Whether the group in hand can be deleted: its tool keeps another (ours: a tool always keeps
    /// a group).
    pub fn can_delete_group(&self) -> bool {
        self.tool().is_some_and(|t| t.groups.len() > 1)
    }

    /// The group in hand and its sub tools taken out of its tool (never the tool's last group); the
    /// group before it is chosen, the next one when it was the first (ours, as a sub tool's delete
    /// chooses the one above).
    pub fn delete_group(&mut self) -> bool {
        if !self.can_delete_group() {
            return false;
        }
        let Some(t) = self.tools.get_mut(self.current) else { return false };
        if t.selected >= t.groups.len() {
            return false;
        }
        t.groups.remove(t.selected);
        t.selected = t.selected.saturating_sub(1).min(t.groups.len() - 1);
        self.chosen();
        true
    }

    /// The group in hand's sub tools `which` (indices) locked at their settings now, or unlocked.
    pub fn lock_sub_tools(&mut self, which: &[usize], on: bool) -> bool {
        let Some(g) = self.group_mut() else { return false };
        let mut changed = false;
        for i in which {
            if let Some(s) = g.sub_tools.get_mut(*i)
                && s.is_locked() != on
            {
                s.set_locked(on);
                changed = true;
            }
        }
        changed
    }

    /// The sub tool in hand taken out of its group (never its last one); the one above it is
    /// chosen (measured).
    pub fn delete_sub_tool(&mut self) -> bool {
        let Some(g) = self.group_mut() else { return false };
        if g.sub_tools.len() < 2 || g.selected >= g.sub_tools.len() {
            return false;
        }
        g.sub_tools.remove(g.selected);
        g.selected = g.selected.saturating_sub(1).min(g.sub_tools.len() - 1);
        self.chosen();
        true
    }

    /// The group in hand's sub tools `which` (indices) taken out of it at once, never all of them;
    /// the nearest one left above the one in hand is chosen, else the first one left (as one
    /// delete chooses the one above).
    pub fn delete_sub_tools(&mut self, which: &[usize]) -> bool {
        let Some(g) = self.group_mut() else { return false };
        let n = g.sub_tools.len();
        let gone = |i: usize| which.contains(&i);
        let count = (0..n).filter(|i| gone(*i)).count();
        if count == 0 || count >= n {
            return false;
        }
        let keep_above = (0..=g.selected.min(n - 1)).rev().find(|i| !gone(*i));
        g.selected = keep_above.map_or(0, |i| (0..i).filter(|k| !gone(*k)).count());
        let mut k = 0;
        g.sub_tools.retain(|_| {
            k += 1;
            !gone(k - 1)
        });
        self.chosen();
        true
    }

    /// Moves the group in hand's sub tool `from` to stand before the one now at `to` (`to` past the
    /// end: last); it is chosen.
    pub fn move_sub_tool(&mut self, from: usize, to: usize) -> bool {
        let Some(g) = self.group_mut() else { return false };
        let n = g.sub_tools.len();
        // another sub tool than the one in hand is chosen by it
        let other = from != g.selected;
        if from >= n || to > n || to == from || to == from + 1 {
            if from < n {
                g.selected = from;
                if other {
                    self.chosen();
                }
            }
            return false;
        }
        let s = g.sub_tools.remove(from);
        let at = if to > from { to - 1 } else { to };
        g.sub_tools.insert(at, s);
        g.selected = at;
        if other {
            self.chosen();
        }
        true
    }

    /// The tool in hand's default groups (by its name) and each one's default sub tools' names:
    /// what Add from default offers (none for a tool that isn't one of ours).
    pub fn default_sub_tools(&self) -> Vec<(String, Vec<String>)> {
        let Some(name) = self.tool().map(|t| t.name.clone()) else { return Vec::new() };
        ToolSet::defaults().tools.into_iter().find(|t| t.name == name).map_or(Vec::new(), |t| {
            t.groups.into_iter().map(|g| (g.name, g.sub_tools.into_iter().map(|s| s.name).collect())).collect()
        })
    }

    /// Add from default: a fresh copy of the tool in hand's default sub tool `sub` of its default
    /// group `group` (as [`Self::default_sub_tools`] lists them) at the end of the group in hand,
    /// chosen, its name made free there.
    pub fn add_default_sub_tool(&mut self, group: usize, sub: usize) -> bool {
        let Some(name) = self.tool().map(|t| t.name.clone()) else { return false };
        let defaults = ToolSet::defaults();
        let Some(mut copy) = defaults
            .tools
            .iter()
            .find(|t| t.name == name)
            .and_then(|t| t.groups.get(group))
            .and_then(|g| g.sub_tools.get(sub))
            .cloned()
        else {
            return false;
        };
        copy.name = self.free_name(&copy.name);
        let Some(g) = self.group_mut() else { return false };
        g.sub_tools.push(copy);
        g.selected = g.sub_tools.len() - 1;
        true
    }

    /// Create custom tool: a sub tool of one's own of `kind` called `name` (made free) with icon
    /// colour `icon_colour` at the end of the group in hand, chosen; false when the group in hand
    /// lays no strokes (ours: only drawing sub tools are made).
    pub fn create_sub_tool(&mut self, name: &str, kind: ToolKind, icon_colour: Option<u32>) -> bool {
        if !self.group().is_some_and(|g| g.sub_tools.iter().all(|s| s.op.is_none())) {
            return false;
        }
        let mut sub = SubTool::custom(&self.free_name(name), kind);
        sub.icon_colour = icon_colour;
        let Some(g) = self.group_mut() else { return false };
        g.sub_tools.push(sub);
        g.selected = g.sub_tools.len() - 1;
        true
    }

    /// The sub tool in hand's name (made free in its group) and icon colour.
    pub fn set_properties(&mut self, name: &str, icon_colour: Option<u32>) -> bool {
        let now = self.sub_tool().name.clone();
        let name = if name.trim() == now { now } else { self.free_name(name) };
        let s = self.sub_tool_mut();
        let changed = s.name != name || s.icon_colour != icon_colour;
        s.name = name;
        s.icon_colour = icon_colour;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subtool::{AntiAliasing, BlendMode, ColourMixing, Gap, StabilizationMode, TextureMode, ToolKind};

    fn named<'a>(set: &'a ToolSet, tool: &str, sub: &str) -> &'a BrushSettings {
        let t = &set.tools[set.find(tool).unwrap()];
        &t.groups.iter().flat_map(|g| &g.sub_tools).find(|s| s.name == sub).unwrap().settings
    }

    #[test]
    fn a_sub_tool_keeps_its_number_where_it_goes_and_a_copy_has_another() {
        let mut set = ToolSet::defaults();
        assert!(set.select_tool(set.find("Pen").unwrap()) || set.tool().unwrap().name == "Pen");
        let ids = |set: &ToolSet| -> Vec<u64> {
            let subs = set.tools.iter().flat_map(|t| &t.groups).flat_map(|g| &g.sub_tools);
            subs.map(|s| s.id.number()).collect()
        };
        let mut had = std::collections::BTreeSet::new();
        assert!(ids(&set).into_iter().all(|id| had.insert(id)), "two of the defaults have one number");
        // moved along its list
        let first = set.group().unwrap().sub_tools[0].id.number();
        assert!(set.move_sub_tool(0, 3));
        assert_eq!(set.sub_tool().id.number(), first);
        // copied, made, added from the defaults and deleted, over and over: never a number again
        for k in 0..5 {
            for step in 0..3 {
                assert!(match step {
                    0 => set.duplicate_sub_tool("Copy", None),
                    1 => set.create_sub_tool("Mine", ToolKind::Pen, None),
                    _ => set.add_default_sub_tool(0, 0),
                });
                assert!(had.insert(set.sub_tool().id.number()), "round {k}, step {step}: a number used before");
                assert!(set.delete_sub_tool());
            }
        }
        // (what it is like is all two are compared by)
        assert_eq!(ToolSet::defaults(), ToolSet::defaults());
    }

    #[test]
    fn default_names_are_their_groups_own_and_every_setting_in_its_range() {
        let set = ToolSet::defaults();
        let whole = |v: f32| v == v.round();
        let mut n = 0;
        for t in &set.tools {
            for g in &t.groups {
                let mut names: Vec<&str> = g.sub_tools.iter().map(|s| s.name.as_str()).collect();
                names.sort_unstable();
                names.dedup();
                assert_eq!(names.len(), g.sub_tools.len(), "{} / {}: a name twice", t.name, g.name);
                for sub in g.sub_tools.iter().filter(|s| s.op.is_none()) {
                    let s = &sub.settings;
                    let name = &sub.name;
                    assert!(!name.trim().is_empty());
                    assert!(
                        s.size.pixels() >= crate::subtool::MIN_SIZE && s.size.pixels() <= crate::subtool::MAX_SIZE,
                        "{name}"
                    );
                    // the numbers sub tool files keep whole are whole (moved only to whole numbers)
                    for (what, v, lo, hi) in [
                        ("opacity", s.ink.opacity, 0.0, 100.0),
                        ("paint amount", s.ink.paint_amount, 0.0, 100.0),
                        ("paint density", s.ink.paint_density, 0.0, 100.0),
                        ("colour stretch", s.ink.colour_stretch, 0.0, 100.0),
                        ("hardness", s.tip.hardness, 1.0, 100.0),
                        ("thickness", s.tip.thickness, 1.0, 1000.0),
                        ("density", s.tip.flow, 1.0, 100.0),
                        ("particle density", s.spray.density, 1.0, 16.0),
                        ("spray deviation", s.spray.bias, -100.0, 100.0),
                        ("texture density", s.texture.density, 0.0, 100.0),
                        ("watercolour edge opacity", s.water_edge.opacity, 0.0, 100.0),
                        ("taper", s.correction.taper, 0.0, 10.0),
                        ("post correction", s.correction.post_strength, 0.0, 100.0),
                        ("second density", s.dual.tip.flow, 1.0, 100.0),
                    ] {
                        assert!(whole(v) && (lo..=hi).contains(&v), "{name}: {what} {v}");
                    }
                    assert!((0.0..=360.0).contains(&s.tip.direction.angle), "{name}");
                    assert!(s.correction.stabilization <= crate::subtool::MAX_STABILIZATION);
                    for (_, _, min) in &s.start_end.targets {
                        assert!(whole(*min) && (0.0..=100.0).contains(min), "{name}");
                    }
                    n += 1;
                }
            }
        }
        assert_eq!(n, 77);
    }

    #[test]
    fn the_spatter_throws_drops_the_smallest_most_often() {
        // as stored: five drop pictures, the first once, the second twice ... the fifth five times
        let set = ToolSet::defaults();
        let s = named(&set, "Airbrush", "Spatter");
        use crate::materials::tip;
        let count = |id: u16| s.tip.pictures.iter().filter(|&&p| p == id).count();
        assert_eq!(s.tip.pictures.len(), 15);
        let drops = [tip::SPATTER_A, tip::SPATTER_B, tip::SPATTER_C, tip::SPATTER_D, tip::SPATTER_E];
        for (k, id) in drops.into_iter().enumerate() {
            assert_eq!(count(id), k + 1);
        }
    }

    #[test]
    fn sub_tools_are_copied_deleted_moved_and_renamed_in_their_group() {
        let mut set = ToolSet::defaults();
        let n = set.group().unwrap().sub_tools.len();
        let first = set.sub_tool().name.clone();
        // a copy goes last, chosen, with a free name and the same settings
        assert!(set.duplicate_sub_tool(&first, Some(0xE03030)));
        let g = set.group().unwrap();
        assert_eq!((g.sub_tools.len(), g.selected), (n + 1, n));
        assert_eq!(set.sub_tool().name, format!("{first} 2"));
        assert_eq!(set.sub_tool().origin, first);
        assert_eq!(set.sub_tool().icon_colour, Some(0xE03030));
        assert_eq!(set.sub_tool().settings, set.group().unwrap().sub_tools[0].settings);
        assert!(set.duplicate_sub_tool(&first, None));
        assert_eq!(set.sub_tool().name, format!("{first} 3"));
        // deleting chooses the one above
        assert!(set.delete_sub_tool());
        assert_eq!(set.group().unwrap().selected, n);
        // moving the last to the top
        assert!(set.move_sub_tool(n, 0));
        let g = set.group().unwrap();
        assert_eq!((g.selected, g.sub_tools[0].name.as_str()), (0, format!("{first} 2").as_str()));
        // dropped where it already is: nothing moves
        assert!(!set.move_sub_tool(0, 1) && !set.move_sub_tool(0, 0) && !set.move_sub_tool(99, 0));
        // renamed to a taken name: made free
        assert!(set.set_properties(&first, None));
        assert_eq!(set.sub_tool().name, format!("{first} 3"));
        // a group's last sub tool stays
        while set.group().unwrap().sub_tools.len() > 1 {
            assert!(set.delete_sub_tool());
        }
        assert!(!set.delete_sub_tool());
    }

    #[test]
    fn several_sub_tools_are_deleted_at_once_and_any_one_copied() {
        // the Sketch group: Pencil, Mechanical pencil, Charcoal, Crayon, Pastel, Chalk (or as many)
        let mut set = ToolSet::defaults();
        let names =
            |set: &ToolSet| -> Vec<String> { set.group().unwrap().sub_tools.iter().map(|s| s.name.clone()).collect() };
        let before = names(&set);
        let n = before.len();
        assert!(n >= 4, "{before:?}");
        // the third chosen, the second and third ticked: both go, the first (above) chosen
        assert!(set.select_sub_tool(2));
        assert!(set.delete_sub_tools(&[1, 2]));
        let after = names(&set);
        assert_eq!(after.len(), n - 2);
        assert_eq!(after[0], before[0]);
        assert_eq!(after[1], before[3]);
        assert_eq!(set.group().unwrap().selected, 0);
        // the first chosen and ticked with the next: the first left is chosen
        let mut set = ToolSet::defaults();
        assert!(set.delete_sub_tools(&[0, 1]));
        assert_eq!(set.group().unwrap().selected, 0);
        assert_eq!(names(&set)[0], before[2]);
        // a chosen one not ticked stays chosen where it now stands
        let mut set = ToolSet::defaults();
        assert!(set.select_sub_tool(3));
        assert!(set.delete_sub_tools(&[0, 2]));
        assert_eq!(set.sub_tool().name, before[3]);
        // never all of them, never none, indices past the end ignored
        let mut set = ToolSet::defaults();
        let all: Vec<usize> = (0..n).collect();
        assert!(!set.delete_sub_tools(&all));
        assert!(!set.delete_sub_tools(&[]));
        assert!(!set.delete_sub_tools(&[n + 3]));
        assert_eq!(names(&set), before);
        // a copy of any sub tool of the group, last and chosen, named free
        assert!(set.duplicate_sub_tool_at(1, &before[1], None));
        let g = set.group().unwrap();
        assert_eq!((g.sub_tools.len(), g.selected), (n + 1, n));
        assert_eq!(set.sub_tool().name, format!("{} 2", before[1]));
        assert_eq!(set.sub_tool().settings, set.group().unwrap().sub_tools[1].settings);
        assert!(!set.duplicate_sub_tool_at(n + 5, "x", None));
    }

    #[test]
    fn the_app_starts_with_the_pencil_and_each_tool_remembers_its_choice() {
        let mut set = ToolSet::defaults();
        assert_eq!((set.tool().unwrap().name.as_str(), set.sub_tool().name.as_str()), ("Sketch", "Pencil"));
        let names: Vec<&str> = set.tools.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Pen",
                "Sketch",
                "Brush",
                "Eraser",
                "Airbrush",
                "Decoration",
                "Blend",
                "Selection area",
                "Fill",
                "Gradient",
                "Text",
                "Auto select"
            ]
        );
        // the drawing tools carry no settings of their own; the others do, reset with the rest
        assert!(set.op().is_none());
        assert!(set.select_by_key('G') && set.tool().unwrap().name == "Fill" && set.op().is_some());
        assert!(set.select_by_key('G') && set.tool().unwrap().name == "Gradient");
        if let Some(crate::optools::OpSettings::Gradient(g)) = set.op_mut() {
            g.opacity = 40.0;
        }
        set.reset_sub_tool();
        assert!(matches!(set.op(), Some(crate::optools::OpSettings::Gradient(g)) if g.opacity == 100.0));
        assert!(set.select_tool(0));
        assert_eq!(set.sub_tool().name, "G-pen");
        assert!(set.select_sub_tool(2));
        assert!(set.select_tool(3));
        assert_eq!(set.sub_tool().name, "Hard");
        set.select_tool(0);
        assert_eq!(set.sub_tool().name, "Mapping pen");
        assert!(!set.select_sub_tool(99) && !set.select_group(5) && !set.select_tool(99));
        // the brush starts on its watercolour group's round brush
        set.select_tool(2);
        assert_eq!(
            (set.group().unwrap().name.as_str(), set.sub_tool().name.as_str()),
            ("Watercolor", "Round watercolour")
        );
    }

    #[test]
    fn a_key_goes_round_the_tools_that_share_it() {
        let mut set = ToolSet::defaults();
        assert!(set.select_by_key('p'));
        assert_eq!(set.tool().unwrap().name, "Pen");
        assert!(set.select_by_key('P'));
        assert_eq!(set.tool().unwrap().name, "Sketch");
        set.select_by_key('B');
        assert_eq!(set.tool().unwrap().name, "Brush");
        set.select_by_key('B');
        assert_eq!(set.tool().unwrap().name, "Airbrush");
        set.select_by_key('E');
        assert_eq!(set.tool().unwrap().name, "Eraser");
        assert!(!set.select_by_key('E') && !set.select_by_key('Q'));
    }

    #[test]
    fn reset_and_save_as_default() {
        let mut set = ToolSet::defaults();
        let first = set.settings().size_px();
        set.settings_mut().set_size_px(77.0);
        set.reset_sub_tool();
        assert_eq!(set.settings().size_px(), first);
        set.settings_mut().set_size_px(33.0);
        set.save_as_default();
        set.settings_mut().set_size_px(5.0);
        set.reset_sub_tool();
        assert_eq!(set.settings().size_px(), 33.0);
    }

    #[test]
    fn the_defaults_carry_their_settings_numbers() {
        let set = ToolSet::defaults();
        // our defaults: the facts' numbers, each moved by up to 3 % (none at nothing or an end)
        let near = |ours: f32, fact: f32| (ours / fact - 1.0).abs() <= 0.03 + 1e-6;
        // the pen: 10 px, pressure from nothing (and tilt), middle anti-aliasing, stabilization 6
        let g = named(&set, "Pen", "G-pen");
        assert!(near(g.size_px(), 10.0));
        assert_eq!((g.anti_aliasing, g.correction.stabilization), (AntiAliasing::Middle, 6));
        assert!(g.size_effector.uses(crate::dynamics::PRESSURE) && g.size_effector.pressure_min == 0.0);
        assert!(near(g.size_effector.tilt_max, 1.5));
        assert_eq!(
            (g.kind, g.correction.mode, g.correction.taper),
            (ToolKind::Pen, StabilizationMode::MoreWhenSlow, 4.0)
        );
        assert_eq!(g.shown, vec![1000, 10, 20, 40, 41, 42, 1241]);
        // the pencil: opacity 90 from pressure, a three-picture tip, a paper at 10 %, a second brush
        let p = named(&set, "Sketch", "Pencil");
        assert!(near(p.ink.opacity, 90.0) && near(p.texture.scale, 10.0) && p.tip.pictures.len() == 3);
        assert!(p.dual.on && p.texture.per_dab && p.texture.mode == TextureMode::Subtract);
        // the hard eraser: 30 px, erasing, stabilization 2
        let e = named(&set, "Eraser", "Hard");
        assert!(near(e.size_px(), 30.0));
        assert_eq!((e.ink.blend, e.correction.stabilization), (BlendMode::Erase, 2));
        // the watercolour round brush multiplies, with a watercolour edge
        let w = named(&set, "Brush", "Round watercolour");
        assert!(near(w.size_px(), 80.0));
        assert_eq!((w.ink.blend, w.water_edge.on), (BlendMode::Multiply, true));
        // the blender carries colour, with no paint of its own
        let b = named(&set, "Blend", "Blend");
        assert_eq!((b.ink.mixing, b.ink.paint_amount, b.ink.paint_density), (ColourMixing::Blend, 0.0, 0.0));
        let blur = named(&set, "Blend", "Blur");
        assert_eq!(blur.ink.mixing, ColourMixing::RunningColour);
        // the airbrush's spray: particles linked to the size
        let spray = named(&set, "Airbrush", "Spray");
        assert!(spray.spray.on && spray.spray.size_linked && near(spray.size_px(), 200.0));
        // a size kept in tens of pixels
        let ground = named(&set, "Pen", "Scratchy pen");
        assert!(ground.size.tens && near(ground.size_px(), 12.0));
        assert_eq!(named(&set, "Pen", "Fineliner").stroke.gap, Gap::Normal);
        // every sub tool has a name and something to show
        for t in &set.tools {
            for g in &t.groups {
                assert!(!g.sub_tools.is_empty());
                for s in &g.sub_tools {
                    let shown = s.op.as_ref().map_or(s.settings.shown.len(), |o| o.shown().len());
                    assert!(!s.name.is_empty() && shown > 0, "{}", s.name);
                    assert_eq!((&s.settings, &s.op), (&s.initial, &s.op_initial));
                }
            }
        }
    }

    #[test]
    fn a_group_brought_in_goes_after_the_tools_groups_with_free_names() {
        let mut set = ToolSet::defaults();
        let first = set.sub_tool().clone();
        let groups = set.tool().map_or(0, |t| t.groups.len());
        let copy = |name: &str| SubTool { name: name.to_owned(), ..first.clone() };
        let one = first.name.clone();
        assert!(set.add_group("Brought", vec![copy(&one), copy("Fresh"), copy("Fresh")], Some("key".into())));
        let t = set.tool().unwrap();
        assert_eq!(t.groups.len(), groups + 1);
        assert_eq!(t.selected, groups);
        let g = set.group().unwrap();
        assert_eq!((g.name.as_str(), g.selected, g.file.as_deref()), ("Brought", 0, Some("key")));
        // a name the tool has already takes the first free number (measured: " 2", then " 3")
        let names: Vec<&str> = g.sub_tools.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, [format!("{one} 2").as_str(), "Fresh", "Fresh 2"]);
        assert!(set.add_group("Again", vec![copy(&one)], None));
        assert_eq!(set.sub_tool().name, format!("{one} 3"));
        // nothing to bring in: nothing
        assert!(!set.add_group("Empty", Vec::new(), None));
    }

    #[test]
    fn a_group_is_renamed_and_deleted_but_a_tool_keeps_one() {
        let mut set = ToolSet::defaults();
        let tool = set.find("Decoration").unwrap();
        assert!(set.select_tool(tool) || set.current() == tool);
        let names = |set: &ToolSet| set.tool().unwrap().groups.iter().map(|g| g.name.clone()).collect::<Vec<_>>();
        let before = names(&set);
        assert!(before.len() > 2, "the decoration tool has groups to delete");
        assert!(set.select_group(1));
        let origin = set.group().unwrap().origin.clone();
        assert_eq!(origin, before[1]);
        // renamed: the name trimmed, its origin kept; the same name or an empty one changes nothing
        assert!(set.rename_group("  Inking  "));
        assert_eq!(set.group().unwrap().name, "Inking");
        assert_eq!(set.group().unwrap().origin, origin);
        assert!(!set.rename_group("Inking") && !set.rename_group("   "));
        // another group's name takes a number
        assert!(set.select_group(0));
        assert!(set.rename_group("Inking"));
        assert_eq!(set.group().unwrap().name, "Inking 2");
        // deleting the group in hand chooses the one before it (the next when it was the first)
        assert!(set.select_group(1));
        let n = before.len();
        assert!(set.delete_group());
        let t = set.tool().unwrap();
        assert_eq!((t.groups.len(), t.selected), (n - 1, 0));
        assert!(!t.groups.iter().any(|g| g.origin == origin));
        assert!(set.delete_group());
        assert_eq!(set.tool().unwrap().selected, 0);
        // down to one group: it stays
        while set.can_delete_group() {
            assert!(set.delete_group());
        }
        assert_eq!(set.tool().unwrap().groups.len(), 1);
        assert!(!set.delete_group());
    }

    /// Within a hundredth of each other.
    fn close(a: f32, b: f32) -> bool {
        (a / b - 1.0).abs() < 0.01
    }

    #[test]
    fn a_locked_sub_tool_takes_its_locked_settings_back_when_chosen_again() {
        let mut set = ToolSet::defaults();
        let first = set.group().unwrap().selected;
        let size = set.settings().size_px();
        assert!(set.lock_sub_tools(&[first], true));
        assert!(set.sub_tool().is_locked() && !set.lock_sub_tools(&[first], true));
        // changes stay possible while it is in hand
        set.settings_mut().set_size_px(size * 2.0);
        assert!(close(set.settings().size_px(), size * 2.0));
        // another sub tool and back: the locked settings again
        let other = (first + 1) % set.group().unwrap().sub_tools.len();
        assert!(set.select_sub_tool(other));
        assert!(close(set.group().unwrap().sub_tools[first].settings.size_px(), size * 2.0));
        assert!(set.select_sub_tool(first));
        assert!(close(set.settings().size_px(), size));
        // another tool and back too
        set.settings_mut().set_size_px(size * 3.0);
        let t = set.current();
        assert!(set.select_tool((t + 1) % set.tools.len()));
        assert!(set.select_tool(t));
        assert!(close(set.settings().size_px(), size));
        // walked through quietly (reading every sub tool's settings), the changes stay
        set.settings_mut().set_size_px(size * 3.0);
        set.set_quiet(true);
        assert!(set.select_sub_tool(other) && set.select_sub_tool(first));
        set.set_quiet(false);
        assert!(close(set.settings().size_px(), size * 3.0));
        // unlocked, the changes stay
        assert!(set.lock_sub_tools(&[first], false));
        assert!(set.select_sub_tool(other) && set.select_sub_tool(first));
        assert!(close(set.settings().size_px(), size * 3.0));
        // a copy of a locked sub tool starts unlocked (ours)
        assert!(set.lock_sub_tools(&[first], true));
        let name = set.sub_tool().name.clone();
        assert!(set.duplicate_sub_tool(&name, None));
        assert!(!set.sub_tool().is_locked());
    }

    #[test]
    fn add_from_default_and_create_custom_tool_add_to_the_end_of_the_group_in_hand() {
        let mut set = ToolSet::defaults();
        assert!(set.select_tool(set.find("Pen").unwrap()) || set.tool().unwrap().name == "Pen");
        let groups = set.default_sub_tools();
        let first = groups[0].1[0].clone();
        let fresh = ToolSet::defaults();
        let pen = fresh.tools.iter().find(|t| t.name == "Pen").unwrap();
        let default_size = pen.groups[0].sub_tools[0].settings.size_px();
        // the one in hand changed; added from the defaults: a fresh copy, at the end, chosen, named free
        set.settings_mut().set_size_px(default_size * 3.0);
        let n = set.group().unwrap().sub_tools.len();
        assert!(set.add_default_sub_tool(0, 0));
        let g = set.group().unwrap();
        assert_eq!((g.sub_tools.len(), g.selected), (n + 1, n));
        assert_eq!(set.sub_tool().name, format!("{first} 2"));
        assert_eq!(set.sub_tool().origin, first);
        assert!(close(set.settings().size_px(), default_size));
        assert!(!set.add_default_sub_tool(99, 0) && !set.add_default_sub_tool(0, 99));
        // a tool of one's own: a plain round brush of the kind asked for
        assert!(set.create_sub_tool("Mine", ToolKind::Brush, Some(0x112233)));
        let s = set.sub_tool();
        assert_eq!((s.name.as_str(), s.settings.kind, s.icon_colour), ("Mine", ToolKind::Brush, Some(0x112233)));
        assert!(s.is_custom() && close(s.settings.size_px(), CUSTOM_SIZE) && s.settings.tip.is_circle());
        assert!(set.create_sub_tool("Mine", ToolKind::Eraser, None));
        assert_eq!(set.sub_tool().name, "Mine 2");
        // none in a tool laying no strokes
        assert!(set.select_tool(set.find("Fill").unwrap()));
        assert!(!set.create_sub_tool("Mine", ToolKind::Pen, None));
        assert!(!set.sub_tool().is_custom());
    }
}
