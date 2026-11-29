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
                groups: vec![ToolGroup { name: t.group.to_owned(), selected: t.selected, sub_tools }],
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
                        sub_tools: g
                            .sub_tools
                            .iter()
                            .map(|s| {
                                let settings = (s.settings)();
                                SubTool {
                                    name: s.name.to_owned(),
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
    fn the_app_starts_with_the_pencil_and_each_tool_remembers_its_choice() {
        let mut set = ToolSet::defaults();
        assert_eq!((set.tool().unwrap().name.as_str(), set.sub_tool().name.as_str()), ("Pencil", "Pencil"));
        let names: Vec<&str> = set.tools.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Pen",
                "Pencil",
                "Brush",
                "Eraser",
                "Airbrush",
                "Decoration",
                "Blend",
                "Selection area",
                "Fill",
                "Gradient",
                "Text"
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
            ("Watercolour", "Round watercolour")
        );
    }

    #[test]
    fn a_key_goes_round_the_tools_that_share_it() {
        let mut set = ToolSet::defaults();
        assert!(set.select_by_key('p'));
        assert_eq!(set.tool().unwrap().name, "Pen");
        assert!(set.select_by_key('P'));
        assert_eq!(set.tool().unwrap().name, "Pencil");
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
        set.settings_mut().set_size_px(77.0);
        set.reset_sub_tool();
        assert_eq!(set.settings().size_px(), 10.0);
        set.settings_mut().set_size_px(33.0);
        set.save_as_default();
        set.settings_mut().set_size_px(5.0);
        set.reset_sub_tool();
        assert_eq!(set.settings().size_px(), 33.0);
    }

    #[test]
    fn the_defaults_carry_their_settings_numbers() {
        let set = ToolSet::defaults();
        // the pen: 10 px, pressure from nothing (and tilt), middle anti-aliasing, stabilization 6
        let g = named(&set, "Pen", "G-pen");
        assert_eq!((g.size_px(), g.anti_aliasing, g.correction.stabilization), (10.0, AntiAliasing::Middle, 6));
        assert!(g.size_effector.uses(crate::dynamics::PRESSURE) && g.size_effector.pressure_min == 0.0);
        assert!((g.size_effector.tilt_max - 1.5).abs() < 1e-6);
        assert_eq!(
            (g.kind, g.correction.mode, g.correction.taper),
            (ToolKind::Pen, StabilizationMode::MoreWhenSlow, 4.0)
        );
        assert_eq!(g.shown, vec![1000, 10, 20, 40, 41, 42, 1241]);
        // the pencil: opacity 90 from pressure, a three-picture tip, a paper at 10 %, a second brush
        let p = named(&set, "Pencil", "Pencil");
        assert_eq!((p.ink.opacity, p.tip.pictures.len(), p.texture.scale), (90.0, 3, 10.0));
        assert!(p.dual.on && p.texture.per_dab && p.texture.mode == TextureMode::Subtract);
        // the hard eraser: 30 px, erasing, stabilization 2
        let e = named(&set, "Eraser", "Hard");
        assert_eq!((e.size_px(), e.ink.blend, e.correction.stabilization), (30.0, BlendMode::Erase, 2));
        // the watercolour round brush multiplies, with a watercolour edge
        let w = named(&set, "Brush", "Round watercolour");
        assert_eq!((w.ink.blend, w.water_edge.on, w.size_px()), (BlendMode::Multiply, true, 80.0));
        // the blender carries colour, with no paint of its own
        let b = named(&set, "Blend", "Blend");
        assert_eq!((b.ink.mixing, b.ink.paint_amount, b.ink.paint_density), (ColourMixing::Blend, 0.0, 0.0));
        let blur = named(&set, "Blend", "Blur");
        assert_eq!(blur.ink.mixing, ColourMixing::RunningColour);
        // the airbrush's spray: particles linked to the size
        let spray = named(&set, "Airbrush", "Spray");
        assert!(spray.spray.on && spray.spray.size_linked && spray.size_px() == 200.0);
        // a size kept in tens of pixels
        let ground = named(&set, "Pen", "Scratchy pen");
        assert_eq!(ground.size_px(), 12.0);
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
}
