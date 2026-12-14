//! Modifier Key Settings' detail dialogs (a row's extras, view action or tool for the moment, and
//! Select tool's list) and its Output process and Input process lists, driven as the apps drive
//! them.

use super::*;
use crate::modkeys::{self, Kind, Process, TempTool};

/// The dialog opened on a tool's page (or the general one).
fn open(r: &mut Rig, tool_page: bool) -> R {
    r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeys(tool_page));
    r.frame();
    r.ui.dialog.as_ref().map(|d| d.rect_in(r.ui.area, r.ui.dialog_lift())).expect("open")
}

fn dialog(r: &mut Rig) -> &mut modifier_keys::ModifierKeysDialog {
    match r.ui.dialog.as_mut() {
        Some(Dialog::ModifierKeys(m)) => m,
        other => panic!("{other:?}"),
    }
}

/// The detail dialog's lines and the ones ticked (none up: nothing).
fn detail(r: &mut Rig) -> (Vec<String>, Vec<String>) {
    r.frame();
    let m = dialog(r);
    let lines = m.detail_lines();
    let ticked = m.detail.as_ref().map_or(Vec::new(), |d| d.ticked.clone());
    let on = lines.iter().zip(&ticked).filter(|(_, t)| **t).map(|(n, _)| n.clone()).collect();
    (lines, on)
}

/// The detail dialog's rectangle on the screen.
fn detail_rect(r: &mut Rig, d: R) -> R {
    let m = dialog(r);
    let detail = m.detail.as_ref().expect("a detail dialog up");
    modifier_keys::detail_rect(d, detail)
}

/// Where `hit` stands in client area `c`'s units (x, y, w, h).
fn at(r: &mut Rig, c: R, hit: Hit) -> (f32, f32, f32, f32) {
    let b = r.rect(hit);
    (b.x - c.x - 3.0, b.y - c.y - 24.0, b.w, b.h)
}

fn near(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)].iter().all(|(p, q)| (p - q).abs() < 0.01)
}

/// Line `label` of the list `hit` opens chosen.
fn choose(r: &mut Rig, hit: Hit, label: &str) {
    r.click(hit);
    let p = r.ui.popup.as_ref().expect("its list");
    let i = p.items.iter().position(|it| it == label).unwrap_or_else(|| panic!("{label} not in {:?}", p.items));
    r.click(Hit::PopupItem(i as u16));
}

/// The lines of the list `hit` opens and the one lit; the list closed again.
fn list(r: &mut Rig, hit: Hit) -> (Vec<String>, Option<String>) {
    r.click(hit);
    let p = r.ui.popup.take().expect("its list");
    let lit = p.selected.and_then(|i| p.items.get(i)).cloned();
    (p.items, lit)
}

const OK: Hit = Hit::Act(Action::ModifierKeysDetailAnswer(true));
const CANCEL: Hit = Hit::Act(Action::ModifierKeysDetailAnswer(false));

fn item(i: usize) -> Hit {
    Hit::Act(Action::ModifierKeysDetailItem(i as u16))
}

#[test]
fn a_rows_extras_are_check_boxes_taking_several_at_once_laid_out_as_read() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let d = open(&mut r, true);
    let auto = Kind { input: 50, output: 20, range: 0 };
    dialog(&mut r).kind = auto;
    // Ctrl's kind chosen again: its dialog opens over this one, titled as read, the shipped two
    // ticked, nothing changed yet
    choose(&mut r, Hit::Choice(ChoiceId::AdjustList(0)), "Tool aux. operation");
    let (lines, on) = detail(&mut r);
    assert_eq!(
        lines,
        [
            "Add to selection",
            "Remove from selection",
            "Select from selection",
            "Interlock selection and image",
            "Switch referring multiple layers"
        ]
        .map(String::from)
    );
    assert_eq!(on, ["Interlock selection and image", "Switch referring multiple layers"]);
    assert_eq!(dialog(&mut r).detail.as_ref().map(|x| x.title()), Some("Setting for tool aux. operation"));
    // its size: 420 across; 10 + 30 a line + 10 down (five lines: 170), with frame and title
    let c = detail_rect(&mut r, d);
    assert!(near((0.0, 0.0, c.w, c.h), (0.0, 0.0, 426.0, 197.0)), "{c:?}");
    // OK over Cancel at the top right; the lines 16 tall, 30 apart, 300 across beside the buttons
    // and 380 below them
    assert!(near(at(&mut r, c, OK), (330.0, 10.0, 80.0, 24.0)));
    assert!(near(at(&mut r, c, CANCEL), (330.0, 39.0, 80.0, 24.0)));
    assert!(near(at(&mut r, c, item(0)), (10.0, 10.0, 300.0, 16.0)));
    assert!(near(at(&mut r, c, item(1)), (10.0, 40.0, 300.0, 16.0)));
    assert!(near(at(&mut r, c, item(2)), (10.0, 70.0, 380.0, 16.0)));
    assert!(near(at(&mut r, c, item(4)), (10.0, 130.0, 380.0, 16.0)));
    // the dialog under it waits: its OK isn't pressable
    let (x, y) = r.find(Hit::Act(Action::DialogOk)).expect("drawn");
    r.click_at(x, y);
    assert!(dialog(&mut r).detail.is_some());
    // both unticked: OK greyed
    r.click(item(3));
    r.click(item(4));
    assert!(r.find(OK).is_none());
    // two others ticked at once: OK sets the row to both, in the list's order
    r.click(item(2));
    r.click(item(0));
    assert_eq!(detail(&mut r).1, ["Add to selection", "Select from selection"]);
    r.click(OK);
    assert!(dialog(&mut r).detail.is_none());
    assert_eq!(dialog(&mut r).keys.all(Some(auto), modkeys::CTRL), vec![Process::Aux(200), Process::Aux(202)]);
    let words: Vec<String> = r
        .frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(words.iter().any(|t| t == "Add to selection, Select from selection"), "{words:?}");
    // its Settings opens it again; Cancel leaves the row as it was, and so does Esc
    r.click(Hit::Act(Action::ModifierKeysDetail(0)));
    r.click(item(0));
    r.click(CANCEL);
    r.click(Hit::Act(Action::ModifierKeysDetail(0)));
    r.click(item(2));
    assert!(r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false));
    assert!(r.ui.dialog.is_some(), "Esc closes the detail dialog alone");
    assert_eq!(dialog(&mut r).keys.all(Some(auto), modkeys::CTRL), vec![Process::Aux(200), Process::Aux(202)]);
    // Enter is its OK
    r.click(Hit::Act(Action::ModifierKeysDetail(0)));
    r.click(item(1));
    assert!(r.ui.key(&mut r.e, &mut r.t, "Enter", false, false, false));
    assert!(dialog(&mut r).detail.is_none());
    let three = vec![Process::Aux(200), Process::Aux(201), Process::Aux(202)];
    assert_eq!(dialog(&mut r).keys.all(Some(auto), modkeys::CTRL), three);
    // OK keeps them
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().modifier_keys.processes(Some(auto), modkeys::CTRL), three);
}

#[test]
fn a_view_action_is_one_of_round_buttons_and_a_tool_one_of_a_list() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let d = open(&mut r, false);
    r.click(Hit::Act(Action::ModifierKeysRefine(modkeys::MOUSE)));
    let wheel = 15;
    let middle = 24;
    // the wheel's: seven round buttons, the shipped zoom chosen; 10 + 7 x 30 + 10 down
    r.click(Hit::Act(Action::ModifierKeysDetail(wheel)));
    assert_eq!(dialog(&mut r).detail.as_ref().map(|x| x.title()), Some("Setting for view operation"));
    let c = detail_rect(&mut r, d);
    assert!(near((0.0, 0.0, c.w, c.h), (0.0, 0.0, 426.0, 257.0)), "{c:?}");
    let (lines, on) = detail(&mut r);
    assert_eq!(lines.len(), 7);
    assert_eq!(on, ["Zoom in by up and zoom out by down"]);
    // another pressed: it alone is chosen
    r.click(item(4));
    assert_eq!(detail(&mut r).1, ["Rotate"]);
    r.click(OK);
    assert_eq!(dialog(&mut r).keys.all(None, modkeys::WHEEL), vec![Process::View(2)]);
    // the middle button (nothing as shipped; scrolled to): Change tool temporarily chosen opens the
    // tool list, laid out as read, none chosen, OK greyed
    r.ui.scroll.insert(ScrollId::ModifierKeys, 10_000.0);
    choose(&mut r, Hit::Choice(ChoiceId::AdjustList(middle)), "Change tool temporarily");
    assert_eq!(dialog(&mut r).detail.as_ref().map(|x| x.title()), Some("Settings for \"Change tool temporarily\""));
    let c = detail_rect(&mut r, d);
    assert!(near((0.0, 0.0, c.w, c.h), (0.0, 0.0, 356.0, 417.0)), "{c:?}");
    assert!(r.find(OK).is_none());
    assert!(near(at(&mut r, c, CANCEL), (260.0, 40.0, 80.0, 25.0)));
    let (lines, on) = detail(&mut r);
    assert_eq!(lines.len(), dialog(&mut r).tree.len());
    assert!(on.is_empty());
    // Cancel: the row is as it was (nothing), not "Change tool temporarily"
    r.click(CANCEL);
    assert!(dialog(&mut r).keys.all(None, modkeys::MIDDLE_CLICK).is_empty());
    assert_eq!(dialog(&mut r).kind_text(modkeys::MIDDLE_CLICK), "None");
    // again, the hand chosen (one at a time): the row takes it
    choose(&mut r, Hit::Choice(ChoiceId::AdjustList(middle)), "Change tool temporarily");
    let tree = dialog(&mut r).tree.clone();
    let hand = tree.iter().position(|t| t.name == "Hand" && t.depth == 1).unwrap();
    let zoom = tree.iter().position(|t| t.name == "Zoom" && t.depth == 1).unwrap();
    r.ui.scroll.insert(ScrollId::ModifierKeysTools, 10_000.0);
    r.click(item(zoom));
    r.click(item(hand));
    assert_eq!(detail(&mut r).1, ["Hand"]);
    assert!(near(at(&mut r, c, OK), (260.0, 10.0, 80.0, 25.0)));
    r.click(OK);
    assert_eq!(dialog(&mut r).keys.all(None, modkeys::MIDDLE_CLICK), vec![Process::Tool(TempTool::Hand)]);
    assert_eq!(dialog(&mut r).kind_text(modkeys::MIDDLE_CLICK), "Change tool temporarily");
}

#[test]
fn select_tool_and_the_process_lists_set_the_pages_kind() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let d = open(&mut r, true);
    // Select tool: the same list dialog, titled as read, the tool in hand's line chosen
    r.click(Hit::Act(Action::ModifierKeysDetail(modifier_keys::SELECT_TOOL)));
    assert_eq!(dialog(&mut r).detail.as_ref().map(|x| x.title()), Some("Select tool"));
    let c = detail_rect(&mut r, d);
    assert!(near((0.0, 0.0, c.w, c.h), (0.0, 0.0, 356.0, 417.0)), "{c:?}");
    let (lines, on) = detail(&mut r);
    assert_eq!(on.len(), 1);
    let lasso = lines.iter().position(|l| l == "Lasso").expect("the lasso listed");
    // its group opened and the tree scrolled to it
    if let Some(d) = dialog(&mut r).detail.as_mut() {
        d.open[lasso - 1] = true;
    }
    let shown = dialog(&mut r).tree_shown().iter().position(|i| *i == lasso).expect("shown");
    r.ui.scroll.insert(ScrollId::ModifierKeysTools, shown as f32 * modifier_keys::PICKER_ROW);
    r.click(item(lasso));
    r.click(OK);
    assert_eq!(dialog(&mut r).kind, Kind { input: 31, output: 20, range: 0 });
    assert_eq!(dialog(&mut r).tool, "Lasso");
    // its processes as the reference names them: every output process, then the inputs it takes
    let output = Hit::Choice(ChoiceId::AdjustList(modifier_keys::OUTPUT_LIST));
    let input = Hit::Choice(ChoiceId::AdjustList(modifier_keys::INPUT_LIST));
    let (outputs, lit) = list(&mut r, output);
    assert_eq!(outputs.len(), 36);
    assert_eq!(&outputs[..3], ["Direct draw", "Closed area fill", "Remove dust"].map(String::from));
    assert_eq!(lit.as_deref(), Some("Selection area"));
    let (inputs, lit) = list(&mut r, input);
    assert_eq!(inputs, ["Figure", "Continuous curve", "Fill", "Lasso", "Brush", "Unit curve"].map(String::from));
    assert_eq!(lit.as_deref(), Some("Lasso"));
    // Fill: the auto select's kind; the tool no longer shown
    choose(&mut r, input, "Fill");
    assert_eq!(dialog(&mut r).kind, Kind { input: 50, output: 20, range: 0 });
    assert!(dialog(&mut r).tool.is_empty());
    // Direct draw keeps the fill: a fill's kind; the zoom takes only itself
    choose(&mut r, output, "Direct draw");
    assert_eq!(dialog(&mut r).kind, Kind { input: 50, output: 50, range: 0 });
    choose(&mut r, output, "Zoom");
    assert_eq!(dialog(&mut r).kind, Kind { input: 1, output: 1, range: 0 });
    assert_eq!(list(&mut r, input).0, ["Zoom"]);
    // the general page: the lists greyed
    r.click(Hit::Act(Action::ModifierKeysPage(false)));
    assert!(r.find(output).is_none() && r.find(input).is_none());
}
