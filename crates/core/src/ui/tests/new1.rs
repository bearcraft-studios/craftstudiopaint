//! The New dialog's Unit and Record timelapse lists: the units it lists with the canvas's size
//! shown in each, and the timelapse's choices, as read from the dialog's strings in the tablet
//! app's interface resource (the same in both versions read).

use super::*;

/// The New dialog's width and height fields as shown, and the pixels OK would make.
fn sides(r: &Rig) -> (String, String, u32, u32) {
    match r.ui.dialog.as_ref() {
        Some(d @ Dialog::NewCanvas(n)) => {
            (d.field(FieldId::DialogWidth), d.field(FieldId::DialogHeight), n.width, n.height)
        }
        d => panic!("{d:?}"),
    }
}

fn pick(r: &mut Rig, list: ChoiceId, i: u16) {
    r.click(Hit::Choice(list));
    r.click(Hit::PopupItem(i));
    assert!(r.ui.popup.is_none(), "{list:?} closed");
}

fn type_in(r: &mut Rig, id: FieldId, text: &str) {
    r.click(Hit::Field(id));
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

/// Words `text` drawn inside `b`, and their colour.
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

#[test]
fn the_new_dialogs_unit_list_shows_the_size_in_each_unit_it_lists_and_keeps_the_pixels() {
    // read (the New dialog's strings in the tablet app's interface resource, the same in 5.1.4 and
    // 5.2.1): the Unit list cm, mm, in, px, pt, px at first (measured); the length table's counts to
    // the inch: cm 2.54, mm 25.4, inch 1, point 72; other units than px to hundredths (the dialog's
    // range messages give them so)
    for tablet in [true, false] {
        let mut r = if tablet { Rig::tablet(640.0, 984.8) } else { Rig::new(LayoutKind::Desktop) };
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        let text = r.ui.theme().colours().text & 0xFF_FFFF;
        let unit = r.rect(Hit::Choice(ChoiceId::NewUnit));
        assert_eq!(words_in(&r.frame().shapes, unit, "px"), Some(text), "px, lit ({tablet})");
        r.click(Hit::Choice(ChoiceId::NewUnit));
        let listed = r.ui.popup.as_ref().map(|p| (p.items.clone(), p.selected));
        let want: Vec<String> = ["cm", "mm", "in", "px", "pt"].iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(listed, Some((want, Some(3))), "{tablet}");
        r.click(Hit::PopupItem(0));
        // 1600 x 1200 px at 72 dpi in centimetres, the pixels kept
        assert_eq!(sides(&r), ("56.44".into(), "42.33".into(), 1600, 1200), "{tablet}");
        assert_eq!(words_in(&r.frame().shapes, unit, "cm"), Some(text), "cm in the box");
        let width = r.rect(Hit::Field(FieldId::DialogWidth));
        assert_eq!(words_in(&r.frame().shapes, width, "56.44"), Some(text), "the field shows it");
        // a typed length kept as typed, its pixels at the resolution
        type_in(&mut r, FieldId::DialogWidth, "10");
        assert_eq!(sides(&r), ("10.00".into(), "42.33".into(), 283, 1200));
        // another resolution keeps the lengths
        pick(&mut r, ChoiceId::DialogDpi, 2);
        assert_eq!(sides(&r), ("10.00".into(), "42.33".into(), 1181, 5000));
        // the other units show the same lengths; px the pixels again
        for (k, w, h) in
            [(1, "100.00", "423.33"), (2, "3.94", "16.67"), (4, "283.46", "1200.00"), (0, "10.00", "42.33")]
        {
            pick(&mut r, ChoiceId::NewUnit, k);
            assert_eq!(sides(&r), (w.into(), h.into(), 1181, 5000), "unit {k}");
        }
        pick(&mut r, ChoiceId::NewUnit, 3);
        assert_eq!(sides(&r), ("1181".into(), "5000".into(), 1181, 5000));
        r.click(Hit::Act(Action::DialogSwap));
        assert_eq!(sides(&r), ("5000".into(), "1181".into(), 5000, 1181));
        // a named size in millimetres: its own, a typed resolution keeping them
        pick(&mut r, ChoiceId::NewUnit, 1);
        pick(&mut r, ChoiceId::DialogSize, 3);
        assert_eq!(sides(&r), ("210.00".into(), "297.00".into(), 2480, 3508), "A4 at 300 dpi");
        type_in(&mut r, FieldId::DialogDpi, "350");
        assert_eq!(sides(&r), ("210.00".into(), "297.00".into(), 2894, 4093), "A4 at 350 dpi");
        // a typed length past the canvas's limit shows the limit's
        type_in(&mut r, FieldId::DialogHeight, "5000");
        let limit = craftstudiopaint_engine::document::MAX_SIDE;
        assert_eq!(sides(&r), ("210.00".into(), "2177.14".into(), 2894, limit));
        type_in(&mut r, FieldId::DialogHeight, "297");
        // OK: the canvas in pixels, the unit kept for the next New
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!((r.e.canvas_size(), r.e.document().dpi), ((2894, 4093), 350));
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        assert_eq!(sides(&r), ("210.00".into(), "297.00".into(), 2894, 4093), "the next New in mm");
    }
}

#[test]
fn the_tablet_apps_new_dialog_unit_and_timelapse_lists_open_as_its_others() {
    // GUESS (neither captured open): as New's size and resolution lists (measured): the panel from
    // the box's left rim, 2 px wider, rows 50 px apart from 2 px in, the chosen lit 3 px in and a
    // pixel in from its row, the box rimmed white while it shows. Read: Unit's five units (the box
    // 1438-1562 px, measured); Record timelapse's Off, Prioritize quality, Prioritize file size
    // (its words and Off lit, measured in `75-new`); only Off is ours: the others say so over the
    // dialog, which comes back
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let text = r.ui.theme().colours().text & 0xFF_FFFF;
    let d = r.ui.dialog.as_ref().expect("the dialog").rect_on(r.ui.area, 0.0, true);
    let unit = r.rect(Hit::Choice(ChoiceId::NewUnit));
    let across = |b: R| (((b.x - d.x) * 2.5).round(), ((b.right() - d.x) * 2.5).round());
    assert_eq!(across(unit), (1438.0, 1563.0), "the unit's box as measured");
    for (list, rows, lit) in [(ChoiceId::NewUnit, 5.0, 3.0), (ChoiceId::NewTimelapse, 3.0, 0.0)] {
        let b = r.rect(Hit::Choice(list));
        r.click(Hit::Choice(list));
        let shapes = r.frame().shapes;
        let w = (b.w * 2.5).round();
        let at = |x: f32, y: f32| {
            draw::colour_at(&shapes, b.x + (x + 0.5) / 2.5, b.bottom() + (y + 0.5) / 2.5, 0xFFFFFF) & 0xFF_FFFF
        };
        let foot = 2.0 + 50.0 * rows + 1.0;
        let row = 2.0 + 50.0 * lit;
        for (x, y, want, what) in [
            (0.0, 20.0, 0x383838, "the left rim"),
            (w + 1.0, 20.0, 0x383838, "the right rim, 2 px past the box's"),
            (w, 20.0, 0x3F3F3F, "inside it"),
            (20.0, foot, 0x383838, "the foot's rim"),
            (20.0, foot - 1.0, 0x3F3F3F, "over it"),
            (20.0, row, 0x3F3F3F, "the chosen row's first pixel"),
            (20.0, row + 1.0, 0x606A80, "the chosen row lit"),
            (2.0, row + 20.0, 0x3F3F3F, "beside it"),
            (3.0, row + 20.0, 0x606A80, "3 px in"),
            (0.0, -20.0, 0xFFFFFF, "the box rimmed white"),
        ] {
            assert_eq!(at(x, y), want, "{list:?}: {what} ({x}, {y})");
        }
        r.click(Hit::PopupItem(0));
    }
    // Record timelapse's words and Off lit, as measured
    let b = r.rect(Hit::Choice(ChoiceId::NewTimelapse));
    let shapes = r.frame().shapes;
    assert_eq!(words_in(&shapes, b, "Off"), Some(text), "Off lit");
    let lit = shapes.iter().any(
        |s| matches!(s, Shape::Text { text: t, colour, .. } if t == "Record timelapse:" && colour & 0xFF_FFFF == text),
    );
    assert!(lit, "Record timelapse: lit");
    // its list's words; another than Off not built, said over the dialog
    r.click(Hit::Choice(ChoiceId::NewTimelapse));
    let listed = r.ui.popup.as_ref().map(|p| (p.items.clone(), p.selected));
    let want: Vec<String> = dialog::NEW_TIMELAPSE.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(listed, Some((want, Some(0))));
    assert_eq!(dialog::NEW_TIMELAPSE, ["Off", "Prioritize quality", "Prioritize file size"]);
    r.click(Hit::PopupItem(2));
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m == NOT_YET), "{:?}", r.ui.dialog);
    r.click(Hit::Act(Action::DialogOk));
    assert!(matches!(&r.ui.dialog, Some(Dialog::NewCanvas(_))), "{:?}", r.ui.dialog);
}
