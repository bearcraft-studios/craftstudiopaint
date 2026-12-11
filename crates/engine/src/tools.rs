//! The tools in hand: tools, their groups and sub tools, each sub tool's current settings and the
//! ones "reset to default" brings back, and which is chosen. Each tool remembers its chosen group
//! and each group its chosen sub tool.

use crate::defaults::{self, ToolDef};
use crate::optools::{self, OpSettings};
use crate::subtool::BrushSettings;

/// A sub tool: its name, its settings now, and its default settings; a tool that lays no strokes
/// (selection, fill, gradient, text) keeps its own settings beside them.
#[derive(Clone, Debug, PartialEq)]
pub struct SubTool {
    pub name: String,
    /// The default sub tool it was made from (its own name for a default one): copies and renamed
    /// ones are kept by it.
    pub origin: String,
    /// The colour its icon is drawn on (`0xRRGGBB`), if one was set.
    pub icon_colour: Option<u32>,
    /// The sub tool file it was brought in from (the key the app keeps the file under), if any.
    pub kept: Option<String>,
    pub settings: BrushSettings,
    pub initial: BrushSettings,
    pub op: Option<OpSettings>,
    pub op_initial: Option<OpSettings>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolGroup {
    pub name: String,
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
}

impl ToolSet {
    /// Our default tools (the drawing tools, then the selection, fill, gradient and text tools),
    /// the pencil in hand.
    pub fn defaults() -> ToolSet {
        let mut set = ToolSet::from_defs(defaults::TOOLS, defaults::START_TOOL);
        for t in optools::tools() {
            let sub_tools = t
                .sub_tools
                .into_iter()
                .map(|s| {
                    let carried = s.carrier.unwrap_or_else(optools::carrier);
                    SubTool {
                        name: s.name.to_owned(),
                        origin: s.name.to_owned(),
                        icon_colour: None,
                        kept: None,
                        initial: carried.clone(),
                        settings: carried,
                        op_initial: Some(s.settings.clone()),
                        op: Some(s.settings),
                    }
                })
                .collect();
            set.tools.push(Tool {
                name: t.name.to_owned(),
                key: t.key,
                selected: 0,
                groups: vec![ToolGroup { name: t.group.to_owned(), selected: t.selected, sub_tools, file: None }],
            });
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
                        selected: g.selected,
                        file: None,
                        sub_tools: g
                            .sub_tools
                            .iter()
                            .map(|s| {
                                let settings = (s.settings)();
                                SubTool {
                                    name: s.name.to_owned(),
                                    origin: s.name.to_owned(),
                                    icon_colour: None,
                                    kept: None,
                                    initial: settings.clone(),
                                    settings,
                                    op: None,
                                    op_initial: None,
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
                name: String::new(),
                origin: String::new(),
                icon_colour: None,
                kept: None,
                initial: round.clone(),
                settings: round,
                op: None,
                op_initial: None,
            },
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

    /// Takes tool `i` in hand (with the group and sub tool it last had).
    pub fn select_tool(&mut self, i: usize) -> bool {
        if i < self.tools.len() && i != self.current {
            self.current = i;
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
        let Some(g) = self.group_mut() else { return false };
        g.sub_tools.push(copy);
        g.selected = g.sub_tools.len() - 1;
        true
    }

    /// Sub tool `sub` (brought in from a file) at the end of the group in hand, chosen, its name
    /// made free there (measured); when the tool in hand lays no strokes, at the end of the first
    /// group of the first tool of its kind, that tool taken in hand.
    pub fn add_sub_tool(&mut self, mut sub: SubTool) -> bool {
        let draws = self.group().is_some_and(|g| g.sub_tools.iter().all(|s| s.op.is_none()));
        if !draws {
            let kind = sub.settings.kind;
            let Some(t) = self.tools.iter().position(|t| {
                t.groups
                    .first()
                    .and_then(|g| g.sub_tools.first())
                    .is_some_and(|s| s.op.is_none() && s.settings.kind == kind)
            }) else {
                return false;
            };
            self.current = t;
        }
        sub.name = self.free_name(&sub.name);
        let Some(g) = self.group_mut() else { return false };
        g.sub_tools.push(sub);
        g.selected = g.sub_tools.len() - 1;
        true
    }

    /// A group `name` holding `subs`, brought in from file `file`, at the end of the tool in
    /// hand's groups (the first tool whose sub tools are of the first one's kind when the tool in
    /// hand lays no strokes), chosen with its first sub tool; each sub tool's name made free in
    /// the tool (measured: a number after it, the first free from 2). False when no tool takes it.
    pub fn add_group(&mut self, name: &str, subs: Vec<SubTool>, file: Option<String>) -> bool {
        let Some(kind) = subs.first().map(|s| s.settings.kind) else { return false };
        let draws = self.group().is_some_and(|g| g.sub_tools.iter().all(|s| s.op.is_none()));
        if !draws {
            let Some(t) = self.tools.iter().position(|t| {
                t.groups
                    .first()
                    .and_then(|g| g.sub_tools.first())
                    .is_some_and(|s| s.op.is_none() && s.settings.kind == kind)
            }) else {
                return false;
            };
            self.current = t;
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
        tool.groups.push(ToolGroup { name: name.chars().take(64).collect(), sub_tools: subs, selected: 0, file });
        tool.selected = tool.groups.len() - 1;
        true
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
        true
    }

    /// Moves the group in hand's sub tool `from` to stand before the one now at `to` (`to` past the
    /// end: last); it is chosen.
    pub fn move_sub_tool(&mut self, from: usize, to: usize) -> bool {
        let Some(g) = self.group_mut() else { return false };
        let n = g.sub_tools.len();
        if from >= n || to > n || to == from || to == from + 1 {
            if from < n {
                g.selected = from;
            }
            return false;
        }
        let s = g.sub_tools.remove(from);
        let at = if to > from { to - 1 } else { to };
        g.sub_tools.insert(at, s);
        g.selected = at;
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
}
