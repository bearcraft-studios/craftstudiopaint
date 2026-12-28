//! New's Add to presets and its presets added, as read from the tablet app's interface resource
//! and library (5.2.1): the illustration's dialog layout (a 410 x 205 client: the name, the items'
//! group, OK over Cancel), its first name "Preset" (numbered while taken), the items ticked kept
//! from one OK to the next (Resolution alone at first), OK's checks (an empty name, a name the
//! app's presets have, a name taken: asked whether to save over it, Change name back to the name)
//! and the delete button's question; a preset added holds its size and the items ticked.

use super::super::new_presets::{self, AddPreset, CanvasPreset, ITEM_NAMES, PresetAsk};
use super::*;

fn type_in(r: &mut Rig, id: FieldId, text: &str) {
    r.click(Hit::Field(id));
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

fn pick(r: &mut Rig, list: ChoiceId, i: u16) {
    r.click(Hit::Choice(list));
    r.click(Hit::PopupItem(i));
    assert!(r.ui.popup.is_none(), "{list:?} closed");
}

fn new_of(r: &Rig) -> &dialog::NewCanvas {
    match r.ui.dialog.as_ref() {
        Some(Dialog::NewCanvas(n)) => n,
        d => panic!("{d:?}"),
    }
}

/// Words `text` drawn with their middle inside `b`, and their colour.
fn words_in(shapes: &[Shape], b: R, text: &str) -> Option<u32> {
    shapes.iter().rev().find_map(|s| match s {
        Shape::Text { x, y, w, h, text: t, colour, .. }
            if t == text
                && x + w / 2.0 > b.x
                && x + w / 2.0 < b.right()
                && y + h / 2.0 > b.y
                && y + h / 2.0 < b.bottom() =>
        {
            Some(colour & 0xFF_FFFF)
        }
        _ => None,
    })
}

fn drawn(r: &mut Rig) -> Vec<String> {
    r.frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

const ADD: Hit = Hit::Toggle(ToggleId::NewPreset(new_presets::ADD));
const DELETE: Hit = Hit::Toggle(ToggleId::NewPreset(new_presets::DELETE));
fn tick(k: usize) -> Hit {
    Hit::Toggle(ToggleId::NewPreset(new_presets::TICK + k as u8))
}

fn shown(r: &mut Rig, hit: Hit) -> bool {
    r.frame();
    r.ui.hits.iter().any(|(_, h)| *h == hit)
}

#[test]
fn new_dialogs_add_to_presets_opens_as_read_and_its_preset_holds_the_size_and_the_items_ticked() {
    for tablet in [true, false] {
        let mut r = if tablet { Rig::tablet(640.0, 984.8) } else { Rig::new(LayoutKind::Desktop) };
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        let text = r.ui.theme().colours().text & 0xFF_FFFF;
        // the values: 1000 x 500 px at 300 dpi, no paper, Gray
        type_in(&mut r, FieldId::DialogWidth, "1000");
        type_in(&mut r, FieldId::DialogHeight, "500");
        type_in(&mut r, FieldId::DialogDpi, "300");
        r.click(Hit::Toggle(ToggleId::DialogPaper));
        pick(&mut r, ChoiceId::NewExpression, 1);
        assert!(!shown(&mut r, DELETE), "the delete button greyed while the box names none added ({tablet})");
        // Add to presets: "Preset", Resolution alone ticked (read)
        r.click(ADD);
        let first = AddPreset { name: "Preset".into(), items: new_presets::FIRST_TICKS };
        assert_eq!(new_of(&r).user.add, Some(first), "{tablet}");
        assert_eq!(new_presets::FIRST_TICKS, [true, false, false, false, false, false]);
        // its window centred on New's, the client's views at their read places
        let lift = r.ui.dialog_lift();
        let over = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, lift, tablet)).expect("New");
        let (page, (cx, cy)) = new_presets::page_rect(over, tablet);
        let want = if tablet { (420.4, 234.2) } else { (416.0, 232.0) };
        assert!((page.w - want.0).abs() < 1e-3 && (page.h - want.1).abs() < 1e-3, "{page:?} ({tablet})");
        assert!(((page.x + page.w / 2.0) - (over.x + over.w / 2.0)).abs() < 0.5, "centred across");
        let client = |v: [f32; 4]| R::new(page.x + cx + v[0], page.y + cy + v[1], v[2] - v[0], v[3] - v[1]);
        let near = |a: R, b: R| (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3 && (a.w - b.w).abs() < 1e-3;
        for (hit, view, what) in [
            (Hit::Field(FieldId::DialogName), new_presets::NAME_BOX, "the name's box (115, 10)-(300, 35)"),
            (Hit::Act(Action::DialogOk), new_presets::OK, "OK (320, 10)-(400, 35)"),
            (Hit::Act(Action::DialogCancel), new_presets::CANCEL, "Cancel (320, 40)-(400, 65)"),
        ] {
            let got = r.rect(hit);
            assert!(near(got, client(view)), "{what}: {got:?} ({tablet})");
        }
        assert_eq!(new_presets::NAME_BOX, [115.0, 10.0, 300.0, 35.0]);
        assert_eq!(new_presets::OK, [320.0, 10.0, 400.0, 35.0]);
        assert_eq!(new_presets::CANCEL, [320.0, 40.0, 400.0, 65.0]);
        for (k, view) in new_presets::ITEM_VIEWS.iter().enumerate() {
            let got = r.rect(tick(k));
            let v = client(*view);
            assert!((got.x - v.x).abs() < 1e-3 && (got.y - v.y).abs() < 1e-3, "item {k}: {got:?} {v:?}");
        }
        assert_eq!(
            new_presets::ITEM_VIEWS,
            [
                [40.0, 90.0, 160.0, 106.0],
                [40.0, 110.0, 160.0, 126.0],
                [150.0, 90.0, 290.0, 106.0],
                [150.0, 110.0, 300.0, 126.0],
                [25.0, 140.0, 225.0, 156.0],
                [25.0, 160.0, 275.0, 176.0],
            ]
        );
        let words = drawn(&mut r);
        for w in ["Add to presets", "Preset name:", "Items to be included in preset", "Canvas setting", "Preset"]
            .into_iter()
            .chain(ITEM_NAMES)
        {
            assert!(words.iter().any(|t| t == w), "{w} drawn ({tablet})");
        }
        let shapes = r.frame().shapes;
        assert_eq!(words_in(&shapes, r.rect(Hit::Field(FieldId::DialogName)), "Preset"), Some(text));
        // New's own buttons under it take no press
        let preset_box = r.ui.hits.iter().find(|(_, h)| *h == Hit::Choice(ChoiceId::NewPreset)).map(|h| h.0);
        let preset_box = preset_box.expect("New's preset box under it");
        let under = draw::Out::hit_at(&r.ui.hits, preset_box.x + 4.0, preset_box.y + 4.0).map(|h| h.1);
        assert_eq!(under, Some(Hit::Block), "{tablet}");
        // Paper color ticked too, a name typed, OK
        r.click(tick(new_presets::PAPER));
        type_in(&mut r, FieldId::DialogName, "Mine");
        assert_eq!(new_of(&r).user.add.as_ref().map(|a| a.name.as_str()), Some("Mine"));
        assert!(new_of(&r).name.starts_with("Illustration"), "New's own name kept");
        r.click(Hit::Act(Action::DialogOk));
        let n = new_of(&r);
        assert!(n.user.add.is_none(), "closed");
        let items = [true, true, false, false, false, false];
        assert_eq!(n.user.kept.list.iter().map(|p| (p.name.as_str(), p.items)).collect::<Vec<_>>(), [("Mine", items)]);
        assert_eq!(n.user.kept.ticks, items, "the ticks kept");
        assert_eq!(r.ui.new_presets, n.user.kept, "kept by the app at once ({tablet})");
        // the box names it; the delete button lit
        let preset_box = r.rect(Hit::Choice(ChoiceId::NewPreset));
        assert_eq!(words_in(&r.frame().shapes, preset_box, "Mine"), Some(text), "{tablet}");
        assert!(shown(&mut r, DELETE), "delete lit");
        // listed after the app's, lit
        r.click(Hit::Choice(ChoiceId::NewPreset));
        let listed = r.ui.popup.as_ref().map(|p| (p.items.len(), p.items.last().cloned(), p.selected));
        assert_eq!(listed, Some((16, Some("Mine".to_owned()), Some(15))), "{tablet}");
        // UXGA: the app's values, delete greyed
        r.click(Hit::PopupItem(7));
        let n = new_of(&r);
        assert_eq!((n.width, n.height, n.dpi, n.paper, n.expression), (1600, 1200, 72, false, 1));
        assert!(!shown(&mut r, DELETE), "delete greyed with UXGA");
        // Color, then Mine: its size and the items it holds (resolution and paper), the expression
        // colour left as it is
        pick(&mut r, ChoiceId::NewExpression, 0);
        pick(&mut r, ChoiceId::NewPreset, 15);
        let n = new_of(&r);
        assert_eq!((n.width, n.height, n.dpi, n.paper, n.expression), (1000, 500, 300, false, 0), "{tablet}");
        assert_eq!(words_in(&r.frame().shapes, preset_box, "Mine"), Some(text), "named again");
        // the next Add: "Preset" (free), the ticks as last kept; Cancel adds nothing
        r.click(ADD);
        assert_eq!(new_of(&r).user.add, Some(AddPreset { name: "Preset".into(), items }), "{tablet}");
        r.click(Hit::Act(Action::DialogCancel));
        assert!(new_of(&r).user.add.is_none());
        assert_eq!(new_of(&r).user.kept.list.len(), 1);
        // OK makes the canvas; the next New lists the preset and names it
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!((r.e.canvas_size(), r.e.document().dpi), ((1000, 500), 300));
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        let preset_box = r.rect(Hit::Choice(ChoiceId::NewPreset));
        assert_eq!(words_in(&r.frame().shapes, preset_box, "Mine"), Some(text), "kept ({tablet})");
        assert_eq!(new_of(&r).preset_names().len(), 16);
    }
}

#[test]
fn a_preset_in_a_length_unit_keeps_its_lengths_and_without_resolution_takes_the_dialogs() {
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    // Postcard: 100 x 148 mm at 350 dpi; held without the resolution
    pick(&mut r, ChoiceId::NewPreset, 11);
    r.click(ADD);
    r.click(tick(new_presets::RESOLUTION));
    type_in(&mut r, FieldId::DialogName, "Card");
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(new_of(&r).user.kept.list.first().map(|p| p.items), Some([false; 6]));
    // at 72 dpi in px, then Card: millimetres again, their pixels at 72 dpi
    pick(&mut r, ChoiceId::NewPreset, 7);
    pick(&mut r, ChoiceId::NewPreset, 15);
    let n = new_of(&r);
    assert_eq!((n.unit, n.dpi, n.width, n.height), (dialog::NEW_UNIT_MM, 72, 283, 420));
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.field(FieldId::DialogWidth)), Some("100.00".to_owned()));
    let p = n.user.kept.list.first().cloned().expect("Card");
    assert!(p.agrees(n), "it names it");
    // a preset that doesn't hold paper leaves it
    let mut m = n.clone();
    m.paper = !m.paper;
    assert!(p.agrees(&m), "paper not held: still agrees");
    let held = CanvasPreset { items: [false, true, false, false, false, false], ..p.clone() };
    assert!(!held.agrees(&m), "paper held: not");
}

#[test]
fn add_to_presets_asks_for_a_name_refuses_the_apps_and_asks_before_saving_over_one() {
    for tablet in [true, false] {
        let mut r = if tablet { Rig::tablet(640.0, 984.8) } else { Rig::new(LayoutKind::Desktop) };
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        r.click(ADD);
        // no name: said over the dialogs, which come back
        type_in(&mut r, FieldId::DialogName, "  ");
        r.click(Hit::Act(Action::DialogOk));
        let said = |r: &Rig| match &r.ui.dialog {
            Some(Dialog::Message(m)) => m.clone(),
            d => panic!("{d:?}"),
        };
        assert_eq!(said(&r), new_presets::empty_name_text(), "{tablet}");
        r.click(Hit::Act(Action::DialogOk));
        assert!(new_of(&r).user.add.is_some(), "back to Add to presets ({tablet})");
        // one of the app's names: refused
        type_in(&mut r, FieldId::DialogName, "UXGA (1600 x 1200px)");
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!(said(&r), new_presets::stock_name_text());
        r.click(Hit::Act(Action::DialogOk));
        // Mine added at 1600 x 1200
        type_in(&mut r, FieldId::DialogName, "Mine");
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!(new_of(&r).user.kept.list.len(), 1);
        // 800 px wide, Add, the same name: asked first
        type_in(&mut r, FieldId::DialogWidth, "800");
        r.click(ADD);
        assert_eq!(new_of(&r).user.add.as_ref().map(|a| a.name.as_str()), Some("Preset"), "Mine taken: not first");
        type_in(&mut r, FieldId::DialogName, "Mine");
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!(new_of(&r).user.ask, Some(PresetAsk::Overwrite(0)), "{tablet}");
        let line = new_presets::overwrite_text("Mine");
        assert!(drawn(&mut r).contains(&line), "the question drawn");
        for b in ["Change name", "Cancel", "Save"] {
            assert!(drawn(&mut r).iter().any(|t| t == b), "{b} ({tablet})");
        }
        // Change name: back to the name, ready for typing, all of it chosen
        r.click(Hit::Act(Action::DialogDiscard));
        let n = new_of(&r);
        assert!(n.user.ask.is_none() && n.user.add.is_some());
        assert_eq!(r.ui.field, Some((FieldId::DialogName, "Mine".to_owned())), "{tablet}");
        r.ui.field_done(&mut r.e, true);
        // asked again; Cancel: back to the dialog, nothing saved
        r.click(Hit::Act(Action::DialogOk));
        r.click(Hit::Act(Action::DialogCancel));
        let n = new_of(&r);
        assert!(n.user.ask.is_none() && n.user.add.is_some(), "Cancel back to the dialog");
        assert_eq!(n.user.kept.list.first().map(|p| p.width), Some(1600));
        // Save: the new values in its place, the dialog closed
        r.click(Hit::Act(Action::DialogOk));
        r.click(Hit::Act(Action::DialogOk));
        let n = new_of(&r);
        assert!(n.user.ask.is_none() && n.user.add.is_none(), "{tablet}");
        assert_eq!(n.user.kept.list.iter().map(|p| (p.name.as_str(), p.width)).collect::<Vec<_>>(), [("Mine", 800)]);
        assert_eq!(r.ui.new_presets.list.len(), 1);
    }
}

#[test]
fn new_dialogs_delete_button_asks_then_deletes_the_preset_the_box_names() {
    for tablet in [true, false] {
        let mut r = if tablet { Rig::tablet(640.0, 984.8) } else { Rig::new(LayoutKind::Desktop) };
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        for (name, w) in [("One", "900"), ("Two", "700")] {
            type_in(&mut r, FieldId::DialogWidth, w);
            r.click(ADD);
            type_in(&mut r, FieldId::DialogName, name);
            r.click(Hit::Act(Action::DialogOk));
        }
        // One chosen, delete: asked
        pick(&mut r, ChoiceId::NewPreset, 15);
        r.click(DELETE);
        assert_eq!(new_of(&r).user.ask, Some(PresetAsk::Delete(0)), "{tablet}");
        assert!(drawn(&mut r).contains(&new_presets::delete_text("One")), "the question drawn");
        // Cancel keeps it
        r.click(Hit::Act(Action::DialogCancel));
        assert_eq!(new_of(&r).user.kept.list.len(), 2);
        assert!(r.ui.dialog.is_some(), "New still open");
        // OK deletes it; Two stays, the box names what the values match (none: Custom)
        r.click(DELETE);
        r.click(Hit::Act(Action::DialogOk));
        let n = new_of(&r);
        assert_eq!(n.user.kept.list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Two"], "{tablet}");
        assert_eq!(r.ui.new_presets.list.len(), 1, "kept at once");
        assert_eq!(n.preset(), None, "Custom");
        assert!(!shown(&mut r, DELETE), "greyed");
        // Two chosen and deleted: none left
        pick(&mut r, ChoiceId::NewPreset, 15);
        r.click(DELETE);
        r.click(Hit::Act(Action::DialogOk));
        assert!(new_of(&r).user.kept.list.is_empty());
        assert_eq!(new_of(&r).preset_names().len(), dialog::NEW_PRESETS.len());
    }
}

#[test]
fn the_tablet_apps_preset_list_lists_the_apps_under_default_and_the_ones_added_under_user_preset() {
    // read: the illustration's stock presets in a "Default" category, the ones added in "User
    // preset"; GUESS: drawn as the working profiles' headings (the phone's list shows "Default" so)
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    let box_r = r.rect(Hit::Choice(ChoiceId::NewPreset));
    r.click(Hit::Choice(ChoiceId::NewPreset));
    let item = |r: &mut Rig, i: u16| r.rect(Hit::PopupItem(i));
    let first = item(&mut r, 0);
    let words = |r: &mut Rig, t: &str| -> Option<R> {
        r.frame().shapes.iter().rev().find_map(|s| match s {
            Shape::Text { text, x, y, w, h, .. } if text == t => Some(R::new(*x, *y, *w, *h)),
            _ => None,
        })
    };
    let heading = words(&mut r, "Default").expect("Default");
    let pitch = 50.0 * super::super::layout::DEVICE_LINE;
    assert!((first.y - box_r.bottom() - pitch - 2.0 * super::super::layout::DEVICE_LINE).abs() < 1e-3, "{first:?}");
    assert!(
        heading.y + heading.h / 2.0 > box_r.bottom() && heading.y + heading.h / 2.0 < first.y,
        "a row over the first"
    );
    assert!(words(&mut r, "User preset").is_none(), "none added: no heading");
    let indent = |r: &mut Rig, t: &str, h: R| words(r, t).map(|w| w.x - h.x);
    let under = indent(&mut r, "SVGA (800 x 600px)", heading).expect("SVGA");
    assert!(
        (under - 23.0 * super::super::layout::DEVICE_LINE).abs() < 0.05,
        "the rows under it 23 px further in: {under}"
    );
    r.click(Hit::PopupItem(0));
    // one added: its heading over it, after the app's
    r.click(ADD);
    type_in(&mut r, FieldId::DialogName, "Mine");
    r.click(Hit::Act(Action::DialogOk));
    r.click(Hit::Choice(ChoiceId::NewPreset));
    let mine = item(&mut r, 15);
    let last = item(&mut r, 14);
    let user = words(&mut r, "User preset").expect("User preset");
    assert!((mine.y - last.y - 2.0 * pitch).abs() < 1e-3, "a heading row between");
    assert!(user.y > last.bottom() - 0.5 && user.y + user.h < mine.y + 0.5, "{user:?}");
}

#[test]
fn new_presets_first_name_counts_up_and_kept_presets_read_back() {
    let n = dialog::NewCanvas::sized("x".into(), 640, 480, 150);
    let p = |name: &str| CanvasPreset::of(name.into(), new_presets::FIRST_TICKS, &n);
    assert_eq!(new_presets::first_name(&[]), "Preset");
    assert_eq!(new_presets::first_name(&["Preset"]), "Preset 2");
    assert_eq!(new_presets::first_name(&["Preset", "Preset 2", "Preset 4"]), "Preset 3");
    let kept = new_presets::NewPresets {
        list: vec![p("A"), CanvasPreset { unit: 0, lengths: Some([5.5, 4.25]), ..p("B") }],
        ticks: [true, false, true, false, false, true],
        ..Default::default()
    };
    let json = new_presets::presets_json(&kept).expect("kept");
    assert_eq!(new_presets::presets_of(&json), kept);
    assert_eq!(new_presets::presets_json(&new_presets::NewPresets::default()), None, "nothing to keep");
    // what can't be read is left out; one preset to a name
    let odd = serde_json::json!({ "list": [{ "name": "" }, json["list"][0], json["list"][0], 7] });
    assert_eq!(new_presets::presets_of(&odd).list.len(), 1);
    assert_eq!(new_presets::presets_of(&odd).ticks, new_presets::FIRST_TICKS);
}
