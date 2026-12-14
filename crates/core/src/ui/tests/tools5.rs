//! Modifier Key Settings' tool tree (Select tool and Change tool temporarily) and a row keeping
//! each kind's values apart, driven as the apps drive them.

use super::*;
use crate::modkeys::{self, Kind, Line, Process, TempTool, ToolRef};

fn open(r: &mut Rig, tool_page: bool) {
    r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeys(tool_page));
    r.frame();
}

fn dialog(r: &mut Rig) -> &mut modifier_keys::ModifierKeysDialog {
    match r.ui.dialog.as_mut() {
        Some(Dialog::ModifierKeys(m)) => m,
        other => panic!("{other:?}"),
    }
}

const OK: Hit = Hit::Act(Action::ModifierKeysDetailAnswer(true));
const CANCEL: Hit = Hit::Act(Action::ModifierKeysDetailAnswer(false));

fn item(i: usize) -> Hit {
    Hit::Act(Action::ModifierKeysDetailItem(i as u16))
}

fn opener(i: usize) -> Hit {
    Hit::Act(Action::ModifierKeysDetailOpen(i as u16))
}

/// The tree's first row named `name` (at depth `depth`).
fn row(r: &mut Rig, name: &str, depth: u8) -> usize {
    dialog(r).tree.iter().position(|t| t.name == name && t.depth == depth).unwrap_or_else(|| panic!("{name}"))
}

/// The tree scrolled so its row `i` shows (it must be shown).
fn scroll_to(r: &mut Rig, i: usize) {
    let shown = dialog(r).tree_shown();
    let n = shown.iter().position(|j| *j == i).unwrap_or_else(|| panic!("row {i} not shown"));
    r.ui.scroll.insert(ScrollId::ModifierKeysTools, n as f32 * modifier_keys::PICKER_ROW);
}

/// The names of the tree's rows ticked.
fn ticked(r: &mut Rig) -> Vec<String> {
    let m = dialog(r);
    let d = m.detail.as_ref().expect("a detail dialog up");
    m.tree.iter().zip(&d.ticked).filter(|(_, t)| **t).map(|(row, _)| row.name.clone()).collect()
}

/// Line `label` of the list `hit` opens chosen.
fn choose(r: &mut Rig, hit: Hit, label: &str) {
    r.click(hit);
    let p = r.ui.popup.as_ref().expect("its list");
    let i = p.items.iter().position(|it| it == label).unwrap_or_else(|| panic!("{label} not in {:?}", p.items));
    r.click(Hit::PopupItem(i as u16));
}

#[test]
fn the_tool_tree_shows_tools_groups_and_sub_tools_and_select_tool_takes_a_sub_tool() {
    let mut r = Rig::new(LayoutKind::Desktop);
    open(&mut r, true);
    r.click(Hit::Act(Action::ModifierKeysDetail(modifier_keys::SELECT_TOOL)));
    let tree = dialog(&mut r).tree.clone();
    // every tool of the palette at the top, its groups under it, their sub tools under them
    let pen = row(&mut r, "Pen", 0);
    assert_eq!(pen, 0, "the pen first (the downloads not built)");
    let first_group = &r.e.tools().tools[r.e.tools().find("Pen").unwrap()].groups[0];
    assert_eq!(tree[1].name, first_group.name);
    assert_eq!((tree[1].depth, tree[1].opens), (1, true));
    assert_eq!(tree[2].name, first_group.sub_tools[0].name);
    assert_eq!((tree[2].depth, tree[2].opens), (2, false));
    assert!(tree.iter().all(|t| t.depth > 0 || t.opens), "every tool opens");
    let tools: Vec<&str> = tree.iter().filter(|t| t.depth == 0).map(|t| t.name.as_str()).collect();
    assert_eq!(tools.len(), 19, "{tools:?}");
    assert!(tools.contains(&"Selection area") && tools.contains(&"Eyedropper") && !tools.contains(&"Liquify"));
    // the tools open at first, the groups closed: no sub tool of a group shows, save the page's
    // tool's own (the pencil's, chosen, its group opened to show it)
    let pencil = r.e.tools().sub_tool().name.clone();
    assert_eq!(ticked(&mut r), vec![pencil.clone()]);
    let shown = dialog(&mut r).tree_shown();
    assert!(!shown.contains(&2), "the pen's sub tools hidden");
    assert!(shown.contains(&1), "the pen's groups shown");
    let lasso = row(&mut r, "Lasso", 2);
    assert!(!shown.contains(&lasso));
    // Select tool takes sub tools alone: a tool's row or a group's isn't chosen
    let selection = row(&mut r, "Selection area", 0);
    scroll_to(&mut r, selection);
    assert!(r.find(item(selection)).is_none(), "a tool can't be chosen");
    assert!(!dialog(&mut r).choosable(selection) && !dialog(&mut r).choosable(selection + 1));
    // its group opened: the lasso shows and is taken
    scroll_to(&mut r, selection + 1);
    r.click(opener(selection + 1));
    assert!(dialog(&mut r).tree_shown().contains(&lasso));
    scroll_to(&mut r, lasso);
    r.click(item(lasso));
    assert_eq!(ticked(&mut r), ["Lasso"]);
    // closed again: hidden, still chosen
    scroll_to(&mut r, selection + 1);
    r.click(opener(selection + 1));
    assert!(!dialog(&mut r).tree_shown().contains(&lasso));
    r.click(OK);
    assert_eq!(dialog(&mut r).kind, Kind { input: 31, output: 20, range: 0 });
    assert_eq!(dialog(&mut r).tool, "Lasso");
    // a tool closed hides its groups and their sub tools
    r.click(Hit::Act(Action::ModifierKeysDetail(modifier_keys::SELECT_TOOL)));
    let all = dialog(&mut r).tree_shown().len();
    scroll_to(&mut r, 0);
    r.click(opener(0));
    let groups = r.e.tools().tools[r.e.tools().find("Pen").unwrap()].groups.len();
    assert_eq!(dialog(&mut r).tree_shown().len(), all - groups);
    r.click(CANCEL);
    assert_eq!(dialog(&mut r).tool, "Lasso");
}

#[test]
fn change_tool_temporarily_takes_a_tool_a_group_or_a_sub_tool_of_the_tree() {
    let mut r = Rig::new(LayoutKind::Desktop);
    open(&mut r, false);
    let middle = modkeys::ROWS.iter().position(|k| *k == modkeys::MIDDLE_CLICK).unwrap() as u8;
    r.ui.scroll.insert(ScrollId::ModifierKeys, 10_000.0);
    choose(&mut r, Hit::Choice(ChoiceId::AdjustList(middle)), "Change tool temporarily");
    // any row: a tool, a group, a sub tool; ours greys those it can't take for the moment
    let brush = row(&mut r, "Brush", 0);
    assert!(dialog(&mut r).choosable(brush) && dialog(&mut r).choosable(brush + 1));
    let figure = row(&mut r, "Figure", 0);
    assert!(!dialog(&mut r).choosable(figure + 1), "a figure's sub tool: not ours for the moment");
    let (hand, eyedropper) = (row(&mut r, "Hand", 1), row(&mut r, "Eyedropper", 0));
    assert!(dialog(&mut r).choosable(hand) && dialog(&mut r).choosable(eyedropper));
    // the brush's first group chosen: the row takes it, named by it
    let group = r.e.tools().tools[r.e.tools().find("Brush").unwrap()].groups[0].name.clone();
    scroll_to(&mut r, brush + 1);
    r.click(item(brush + 1));
    assert_eq!(ticked(&mut r), vec![group.clone()]);
    r.click(OK);
    let set = dialog(&mut r).keys.all(None, modkeys::MIDDLE_CLICK);
    let [Process::Tool(t @ TempTool::Named(_))] = set[..] else { panic!("{set:?}") };
    let want = ToolRef { tool: "Brush".into(), group: Some(group.clone()), sub: None };
    assert_eq!(dialog(&mut r).keys.named_of(t), Some(&want));
    assert_eq!(dialog(&mut r).keys.name_of(Process::Tool(t)), group);
    assert!(r.frame().shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if *text == group)));
    // its Settings opens the tree on that row again
    r.click(Hit::Act(Action::ModifierKeysDetail(middle)));
    assert_eq!(ticked(&mut r), vec![group.clone()]);
    r.click(CANCEL);
    // the eraser tool's own row is the shipped settings' (the tail switch's), ticked as such
    let tail = modkeys::ROWS.iter().position(|k| *k == modkeys::TAIL_SWITCH).unwrap() as u8;
    r.click(Hit::Act(Action::ModifierKeysDetail(tail)));
    assert_eq!(ticked(&mut r), ["Eraser"]);
    assert_eq!(dialog(&mut r).tree.iter().position(|t| t.name == "Eraser"), Some(row(&mut r, "Eraser", 0)));
    r.click(CANCEL);
    // OK keeps it, and it is read back
    r.click(Hit::Act(Action::DialogOk));
    let keys = r.e.prefs().modifier_keys.clone();
    let back = crate::prefs::Prefs::from_json(&r.e.prefs().to_json()).modifier_keys;
    assert_eq!(back, keys.tidied());
    let set = back.all(None, modkeys::MIDDLE_CLICK);
    let [Process::Tool(t)] = set[..] else { panic!("{set:?}") };
    assert_eq!(back.named_of(t), Some(&want));
}

#[test]
fn a_row_keeps_each_kinds_values_apart_while_the_dialog_is_open() {
    let mut r = Rig::new(LayoutKind::Desktop);
    open(&mut r, true);
    let auto = Kind { input: 50, output: 20, range: 0 };
    dialog(&mut r).kind = auto;
    let ctrl = Hit::Choice(ChoiceId::AdjustList(0));
    let shipped = vec![Process::Aux(310), Process::Aux(400)];
    // Ctrl's extras made the hand for the moment
    choose(&mut r, ctrl, "Change tool temporarily");
    assert!(ticked(&mut r).is_empty(), "nothing of that kind held yet");
    let hand = row(&mut r, "Hand", 1);
    scroll_to(&mut r, hand);
    r.click(item(hand));
    r.click(OK);
    assert_eq!(dialog(&mut r).keys.all(Some(auto), modkeys::CTRL), vec![Process::Tool(TempTool::Hand)]);
    // Tool aux. operation again: its dialog opens with the extras the row held
    choose(&mut r, ctrl, "Tool aux. operation");
    let (lines, on) = {
        let m = dialog(&mut r);
        let lines = m.detail_lines();
        let on: Vec<String> = lines
            .iter()
            .zip(&m.detail.as_ref().expect("up").ticked)
            .filter(|(_, t)| **t)
            .map(|(n, _)| n.clone())
            .collect();
        (lines, on)
    };
    assert_eq!(lines.len(), 5);
    assert_eq!(on, ["Interlock selection and image", "Switch referring multiple layers"]);
    // cancelled: the row still the hand's
    r.click(CANCEL);
    assert_eq!(dialog(&mut r).keys.all(Some(auto), modkeys::CTRL), vec![Process::Tool(TempTool::Hand)]);
    // made None, then the tool again: the hand still ticked; the extras again: as they were
    choose(&mut r, ctrl, "None");
    assert_eq!(dialog(&mut r).keys.all(Some(auto), modkeys::CTRL), vec![Process::Off]);
    choose(&mut r, ctrl, "Change tool temporarily");
    assert_eq!(ticked(&mut r), ["Hand"]);
    r.click(CANCEL);
    choose(&mut r, ctrl, "Tool aux. operation");
    r.click(OK);
    assert_eq!(dialog(&mut r).keys.all(Some(auto), modkeys::CTRL), shipped);
    // each page keeps its own: the general page's Ctrl holds nothing of the extras
    assert!(dialog(&mut r).held_of(modkeys::CTRL, Line::Tool).contains(&Process::Tool(TempTool::Hand)));
    dialog(&mut r).tool_page = false;
    assert!(dialog(&mut r).held_of(modkeys::CTRL, Line::Tool).is_empty());
    // Reset forgets them
    dialog(&mut r).tool_page = true;
    r.click(Hit::Act(Action::ModifierKeysReset));
    r.click(Hit::Act(Action::ModifierKeysResetAnswer(true)));
    assert!(dialog(&mut r).kept.is_empty());
}
