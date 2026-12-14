//! Modifier Key Settings as the reference lays it out (its rows, their lists, Refine), and the
//! mouse's other buttons on the interface, driven as the apps drive them.

use super::*;
use crate::modkeys::{self, Kind, Process, TempTool};

/// The dialog opened (a tool's page or the general one): where it stands.
fn open(r: &mut Rig, tool_page: bool) -> R {
    r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeys(tool_page));
    r.frame();
    r.ui.dialog.as_ref().map(|d| d.rect_in(r.ui.area, r.ui.dialog_lift())).expect("open")
}

/// The words shown.
fn texts(r: &mut Rig) -> Vec<String> {
    r.frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Whether two rectangles (x, y, w, h) are the same to a hundredth of a unit.
fn near(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)].iter().all(|(p, q)| (p - q).abs() < 0.01)
}

/// The lines of the list `hit` opens and the one lit; the list closed again.
fn list(r: &mut Rig, hit: Hit) -> (Vec<String>, Option<String>) {
    r.click(hit);
    let p = r.ui.popup.take().expect("its list");
    let lit = p.selected.and_then(|i| p.items.get(i)).cloned();
    (p.items, lit)
}

fn choose(r: &mut Rig, hit: Hit, label: &str) {
    r.click(hit);
    let p = r.ui.popup.as_ref().expect("its list");
    let i = p.items.iter().position(|it| it == label).unwrap_or_else(|| panic!("{label} not in {:?}", p.items));
    r.click(Hit::PopupItem(i as u16));
}

#[test]
fn modifier_key_settings_is_laid_out_as_read() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let d = open(&mut r, true);
    // the client area 690 x 530 with its frame and title bar
    assert!(near((0.0, 0.0, d.w, d.h), (0.0, 0.0, 696.0, 557.0)), "{d:?}");
    let mut at = |hit: Hit| {
        let b = r.rect(hit);
        (b.x - d.x - 3.0, b.y - d.y - 24.0, b.w, b.h)
    };
    // OK, Cancel and Reset down the top right
    assert!(near(at(Hit::Act(Action::DialogOk)), (600.0, 10.0, 80.0, 25.0)));
    assert!(near(at(Hit::Act(Action::DialogCancel)), (600.0, 40.0, 80.0, 25.0)));
    assert!(near(at(Hit::Act(Action::ModifierKeysReset)), (600.0, 80.0, 80.0, 25.0)));
    // the pages at the left, the tool's button beside them
    assert!(near(at(Hit::Act(Action::ModifierKeysPage(false))), (10.0, 25.0, 180.0, 16.0)));
    assert!(near(at(Hit::Act(Action::ModifierKeysPage(true))), (10.0, 55.0, 180.0, 16.0)));
    assert!(near(at(Hit::Act(Action::ModifierKeysDetail(modifier_keys::SELECT_TOOL))), (300.0, 20.0, 200.0, 25.0)));
    // Refine's six boxes in a row at 125
    let boxes: Vec<_> = modkeys::REFINE_BOXES.iter().map(|b| at(Hit::Act(Action::ModifierKeysRefine(*b)))).collect();
    let want = [(10.0, 65.0), (80.0, 65.0), (150.0, 65.0), (220.0, 65.0), (290.0, 65.0), (360.0, 120.0)];
    for (b, (x, w)) in boxes.iter().zip(want) {
        assert!(near(*b, (x, 125.0, w, 16.0)), "{b:?}");
    }
    // the rows' list, its first row at its top
    let rows = modifier_keys::list_rect(d);
    assert!(near((rows.x - d.x - 3.0, rows.y - d.y - 24.0, rows.w, rows.h), (15.0, 145.0, 660.0, 180.0)));
    let first = r.rect(Hit::Choice(ChoiceId::AdjustList(0)));
    assert!(rows.contains(first.x, first.y) && first.y < rows.y + modifier_keys::ROW);
    // the words as read: the rows' labels, the boxes', the processes' (Output above Input)
    let words = texts(&mut r);
    for w in [
        "Ctrl:",
        "Alt:",
        "Ctrl+Alt:",
        "Shift:",
        "Ctrl+Shift:",
        "Refine",
        "Mouse",
        "Pen/Gesture",
        "Output process",
        "Input process",
        "General settings",
        "Tool-specific settings",
    ] {
        assert!(words.iter().any(|t| t == w), "{w} not among {words:?}");
    }
    let y_of = |r: &mut Rig, w: &str| {
        r.frame().shapes.iter().find_map(|s| match s {
            Shape::Text { text, y, .. } if text == w => Some(*y),
            _ => None,
        })
    };
    assert!(y_of(&mut r, "Output process") < y_of(&mut r, "Input process"));
}

#[test]
fn refine_narrows_the_rows_and_greys_its_boxes() {
    let mut r = Rig::new(LayoutKind::Desktop);
    open(&mut r, false);
    let row = |r: &mut Rig, i: usize| r.find(Hit::Choice(ChoiceId::AdjustList(i as u8))).is_some();
    let refine = |b: u32| Hit::Act(Action::ModifierKeysRefine(b));
    // nothing ticked: the rows from Ctrl's; the last (the third side button) scrolled to
    assert!(row(&mut r, 0) && !row(&mut r, 30));
    r.ui.scroll.insert(ScrollId::ModifierKeys, 10_000.0);
    assert!(row(&mut r, 30) && !row(&mut r, 0));
    // Space: its eight rows alone; Mouse and Pen/Gesture greyed
    r.click(refine(modkeys::SPACE));
    assert!(row(&mut r, 7) && !row(&mut r, 0) && !row(&mut r, 15));
    assert!(r.find(refine(modkeys::MOUSE)).is_none() && r.find(refine(modkeys::PEN_GESTURE)).is_none());
    assert!(r.find(refine(modkeys::CTRL)).is_some());
    assert!(texts(&mut r).iter().any(|t| t == "Ctrl+Space:"));
    // Pen/Gesture alone: the pen's and fingers' six; the other boxes greyed
    r.click(refine(modkeys::SPACE));
    r.click(refine(modkeys::PEN_GESTURE));
    assert!((25..31).all(|i| row(&mut r, i)) && !row(&mut r, 23) && !row(&mut r, 0));
    assert!(r.find(refine(modkeys::CTRL)).is_none());
    let words = texts(&mut r);
    for w in ["Tail switch:", "Single Swipe:", "Long press:", "Side button 1:", "Side button 3:"] {
        assert!(words.iter().any(|t| t == w), "{w}");
    }
}

#[test]
fn a_rows_kind_and_settings_set_what_it_does() {
    let mut r = Rig::new(LayoutKind::Desktop);
    open(&mut r, false);
    let kinds = |i: usize| Hit::Choice(ChoiceId::AdjustList(i as u8));
    let details = |i: usize| Hit::Act(Action::ModifierKeysDetail(i as u8));
    let wheel = 15;
    let right = 23;
    // the detail dialog's lines and the ones ticked
    let detail = |r: &mut Rig| -> (Vec<String>, Vec<String>) {
        r.frame();
        match r.ui.dialog.as_ref() {
            Some(Dialog::ModifierKeys(m)) => {
                let lines = m.detail_lines();
                let ticked = m.detail.as_ref().map_or(Vec::new(), |d| d.ticked.clone());
                let on = lines.iter().zip(&ticked).filter(|(_, t)| **t).map(|(n, _)| n.clone()).collect();
                (lines, on)
            }
            _ => (Vec::new(), Vec::new()),
        }
    };
    // the wheel (Mouse ticked): None or a view action, the view actions in the reference's order
    r.click(Hit::Act(Action::ModifierKeysRefine(modkeys::MOUSE)));
    let (lines, lit) = list(&mut r, kinds(wheel));
    assert_eq!(lines, ["None", "View operation"].map(String::from));
    assert_eq!(lit.as_deref(), Some("View operation"));
    r.click(details(wheel));
    let (lines, on) = detail(&mut r);
    assert_eq!(lines.first().map(String::as_str), Some("Zoom in by up and zoom out by down"));
    assert_eq!(lines.get(1).map(String::as_str), Some("Zoom Out by up and zoom in by down"));
    assert_eq!(on, ["Zoom in by up and zoom out by down"]);
    let scroll = lines.iter().position(|l| l == "Scroll vertically").unwrap() as u16;
    r.click(Hit::Act(Action::ModifierKeysDetailItem(scroll)));
    r.click(Hit::Act(Action::ModifierKeysDetailAnswer(true)));
    // the right button (scrolled to): a menu, the brush size or another tool; made Show Menu, its
    // Settings greyed
    r.ui.scroll.insert(ScrollId::ModifierKeys, 10_000.0);
    let (lines, lit) = list(&mut r, kinds(right));
    assert_eq!(lines, ["None", "Show Menu", "Change brush size", "Change tool temporarily"].map(String::from));
    assert_eq!(lit.as_deref(), Some("Change tool temporarily"));
    r.click(details(right));
    assert_eq!(detail(&mut r).1, ["Eyedropper"]);
    r.click(Hit::Act(Action::ModifierKeysDetailAnswer(false)));
    choose(&mut r, kinds(right), "Show Menu");
    assert!(r.find(details(right)).is_none());
    r.click(Hit::Act(Action::DialogOk));
    let keys = &r.e.prefs().modifier_keys;
    assert_eq!(keys.process(None, modkeys::WHEEL), Process::View(3));
    assert_eq!(keys.process(None, modkeys::RIGHT_CLICK), Process::ShowMenu);
    // a tool's page: a row with none of its own shows "General"; the auto select tool's Ctrl shows
    // both its extras, joined by a comma
    open(&mut r, true);
    if let Some(Dialog::ModifierKeys(m)) = r.ui.dialog.as_mut() {
        m.kind = Kind { input: 50, output: 20, range: 0 };
    }
    let words = texts(&mut r);
    assert!(words.iter().any(|t| t == "Interlock selection and image, Switch referring multiple layers"), "{words:?}");
    assert!(words.iter().any(|t| t == "General"));
    // its Ctrl's kind made General: the general setting (none) applies again
    choose(&mut r, kinds(0), "General");
    r.click(Hit::Act(Action::DialogOk));
    let auto = Some(Kind { input: 50, output: 20, range: 0 });
    assert!(r.e.prefs().modifier_keys.all(auto, modkeys::CTRL).is_empty());
    assert_eq!(r.e.prefs().modifier_keys.process(auto, modkeys::CTRL), Process::None);
}

#[test]
fn the_mouses_other_buttons_leave_the_interface_alone() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let slot = r.ui.slot;
    // the right button on the tool palette: taken, nothing done
    r.t.buttons = modkeys::RIGHT_CLICK;
    let (x, y) = r.find(Hit::Tool(4)).expect("the tool palette");
    assert!(r.click_at(x, y));
    assert_eq!(r.ui.slot, slot);
    // on the canvas: the eyedropper, nothing drawn
    r.e.set_colour(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x102030));
    let c = r.ui.canvas_rect();
    let m = (c.x + c.w / 2.0, c.y + c.h / 2.0);
    r.drag(m, (m.0 + 30.0, m.1));
    assert!(!r.e.can_undo());
    assert_eq!(r.e.colour().rgb_hex(), 0xFFFFFF);
    // the right button given a tool for the moment: the hand moves the canvas
    let mut p = r.e.prefs().clone();
    p.modifier_keys.replace(None, modkeys::RIGHT_CLICK, &[Process::Tool(TempTool::Hand)]);
    r.e.set_prefs(p);
    let before = r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::ZERO);
    r.drag(m, (m.0 + 30.0, m.1));
    let after = r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::ZERO);
    assert!((after.x - before.x - 30.0).abs() < 0.5);
    // let go: the left button picks the tool again
    r.t.buttons = 0;
    r.click(Hit::Tool(4));
    assert_ne!(r.ui.slot, slot);
}
