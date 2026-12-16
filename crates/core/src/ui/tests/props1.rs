//! Edit › Canvas Properties: the project settings dialog in its change layout for the open canvas,
//! as read from the tablet app's library and interface resource (5.2.1): the New dialog's frame
//! titled "Canvas Properties", no file name or preset rows, the unit's row and the canvas block
//! higher, the template's row hidden for an illustration; OK changes the canvas in one step.

use super::super::icons::Icon;
use super::*;

fn type_in(r: &mut Rig, id: FieldId, text: &str) {
    r.click(Hit::Field(id));
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

/// Every word drawn, and every picture.
fn drawn(r: &mut Rig) -> (Vec<String>, Vec<Icon>) {
    let shapes = r.frame().shapes;
    let words = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect();
    let icons = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Glyph { icon, .. } => Some(*icon),
            _ => None,
        })
        .collect();
    (words, icons)
}

#[test]
fn canvas_properties_is_the_new_dialogs_change_layout_with_the_canvas_values() {
    // read (the project settings dialog, resource 227: New's layout 1, the change layout 34): the
    // change layout has no file name, save-to or preset rows; its unit row 55 units higher (70
    // against 125), its canvas block from 50 higher (105 against 155) to the same foot, Record
    // timelapse where New's is. The builder hides the project kinds' list and its label for Canvas
    // Properties (the phone's capture shows none either). The canvas panel hides the template's row
    // when a project is changed (its "Delete border lines for printing" only for the comic settings)
    let p = super::super::layout::DEVICE_LINE;
    for tablet in [true, false] {
        let mut r = if tablet { Rig::tablet(640.0, 984.8) } else { Rig::new(LayoutKind::Desktop) };
        // the Edit menu's line is live
        let edit = menus::items(1, &r.e, r.ui.work.kind, !tablet, &menus::FileInfo::default());
        let line = edit.iter().find(|i| i.action == Some(Action::CanvasProperties));
        assert!(line.is_some_and(|i| i.enabled && i.label.starts_with("Canvas Properties")), "{tablet}: {line:?}");
        // New's places first
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        let new_unit = r.rect(Hit::Choice(ChoiceId::NewUnit));
        let new_width = r.rect(Hit::Field(FieldId::DialogWidth));
        let new_paper = r.rect(Hit::Toggle(ToggleId::DialogPaper));
        let new_profile = r.rect(Hit::Choice(ChoiceId::WorkingProfile));
        let new_timelapse = r.rect(Hit::Choice(ChoiceId::NewTimelapse));
        let (words, icons) = drawn(&mut r);
        assert!(words.iter().any(|w| w == "Template") && icons.contains(&Icon::FrameDivide), "New's {tablet}");
        r.click(Hit::Act(Action::DialogCancel));
        // the open canvas's values
        let (w, h) = r.e.canvas_size();
        r.ui.act(&mut r.e, &mut r.t, Action::CanvasProperties);
        match r.ui.dialog.as_ref() {
            Some(d @ Dialog::NewCanvas(n)) => {
                assert_eq!(d.title(), "Canvas Properties");
                assert!(n.properties);
                assert_eq!((n.width, n.height, n.dpi, n.paper, n.expression), (w, h, r.e.document().dpi, true, 0));
                assert_eq!(d.field(FieldId::DialogWidth), w.to_string());
            }
            d => panic!("{d:?}"),
        }
        let (words, icons) = drawn(&mut r);
        // (the size list's own Custom stays)
        for gone in ["New", "File name:", "Preset:", "Template"] {
            assert!(!words.iter().any(|w| w == gone), "{tablet}: {gone} drawn");
        }
        for shown in ["Canvas Properties", "Unit:", "Width:", "Paper color", "Record timelapse:"] {
            assert!(words.iter().any(|w| w == shown), "{tablet}: {shown} missing");
        }
        assert!(!words.iter().any(|w| w == "Project:"), "{tablet}: the project row hidden");
        assert!(!icons.contains(&Icon::FrameDivide), "{tablet}: no kinds");
        // no kind's picture in the dialog over its unit row
        let d = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, r.ui.dialog_lift(), tablet)).expect("open");
        let unit_top = r.rect(Hit::Choice(ChoiceId::NewUnit)).y;
        let kinds = r.frame().shapes.into_iter().filter(|s| {
            matches!(s, Shape::Glyph { icon, x, y, .. }
                if dialog::NEW_KINDS.contains(icon) && *x > d.x && *x < d.right() && *y > d.y && *y < unit_top)
        });
        assert_eq!(kinds.count(), 0, "{tablet}");
        assert!(
            r.find(Hit::Field(FieldId::DialogName)).is_none() && r.find(Hit::Choice(ChoiceId::NewPreset)).is_none()
        );
        // the unit 55 units higher (the tablet's on whole pixels: 138 px), the block's rows 50
        let unit = r.rect(Hit::Choice(ChoiceId::NewUnit));
        let up = if tablet { 138.0 * p } else { 55.0 };
        assert!((new_unit.y - unit.y - up).abs() < 1e-3 && unit.x == new_unit.x, "{tablet}: {new_unit:?} {unit:?}");
        for (was, hit) in [
            (new_width, Hit::Field(FieldId::DialogWidth)),
            (new_paper, Hit::Toggle(ToggleId::DialogPaper)),
            (new_profile, Hit::Choice(ChoiceId::WorkingProfile)),
        ] {
            let now = r.rect(hit);
            assert!((was.y - now.y - 50.0).abs() < 1e-3 && was.x == now.x, "{tablet} {hit:?}: {was:?} {now:?}");
        }
        assert_eq!(r.rect(Hit::Choice(ChoiceId::NewTimelapse)), new_timelapse, "{tablet}: the timelapse stays");
    }
}

#[test]
fn canvas_properties_ok_changes_the_open_canvas_in_one_step() {
    // the size from the middle (GUESS, as Change Canvas Size's first reference point), the
    // resolution with the pixels kept (GUESS), the basic expression colour and the paper; one
    // "Canvas Properties" step (GUESS: the command's name) that Undo takes back whole; Cancel, or
    // OK with nothing changed, makes no step
    for tablet in [true, false] {
        let mut r = if tablet { Rig::tablet(640.0, 984.8) } else { Rig::new(LayoutKind::Desktop) };
        let (w, h) = r.e.canvas_size();
        let dpi = r.e.document().dpi;
        let steps = r.e.history_done();
        r.ui.act(&mut r.e, &mut r.t, Action::CanvasProperties);
        type_in(&mut r, FieldId::DialogWidth, "900");
        r.click(Hit::Act(Action::DialogCancel));
        assert!(r.ui.dialog.is_none());
        assert_eq!((r.e.canvas_size(), r.e.history_done()), ((w, h), steps), "{tablet}: Cancel");
        r.ui.act(&mut r.e, &mut r.t, Action::CanvasProperties);
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!(r.e.history_done(), steps, "{tablet}: nothing changed");
        // a stroke across the canvas's middle stays across the middle
        let a = r.e.to_screen().apply(Vec2::new(w as f32 / 2.0 - 30.0, h as f32 / 2.0));
        let b = r.e.to_screen().apply(Vec2::new(w as f32 / 2.0 + 30.0, h as f32 / 2.0));
        r.drag((a.x, a.y), (b.x, b.y));
        let steps = r.e.history_done();
        let ink = |r: &Rig, x: u32, y: u32| r.e.document().layers.iter().any(|l| l.pixels.pixel(x, y)[3] > 0);
        assert!(ink(&r, w / 2, h / 2), "{tablet}: the dot");
        r.ui.act(&mut r.e, &mut r.t, Action::CanvasProperties);
        type_in(&mut r, FieldId::DialogWidth, &(w + 200).to_string());
        type_in(&mut r, FieldId::DialogHeight, &(h - 100).to_string());
        type_in(&mut r, FieldId::DialogDpi, "300");
        r.click(Hit::Toggle(ToggleId::DialogPaper));
        r.click(Hit::Choice(ChoiceId::NewExpression));
        r.click(Hit::PopupItem(1));
        r.click(Hit::Act(Action::DialogOk));
        assert!(r.ui.dialog.is_none(), "{tablet}");
        let d = r.e.document();
        assert_eq!((d.width, d.height, d.dpi), (w + 200, h - 100, 300), "{tablet}");
        assert_eq!((d.basic.index(), d.paper.visible), (1, false), "{tablet}");
        assert!(ink(&r, (w + 200) / 2, (h - 100) / 2), "{tablet}: the dot still in the middle");
        assert_eq!(r.e.history_done(), steps + 1, "{tablet}: one step");
        assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Canvas Properties"));
        // the dialog opens again with the new values
        r.ui.act(&mut r.e, &mut r.t, Action::CanvasProperties);
        assert!(
            matches!(r.ui.dialog.as_ref(), Some(Dialog::NewCanvas(n))
                if (n.width, n.dpi, n.paper, n.expression) == (w + 200, 300, false, 1)),
            "{tablet}: {:?}",
            r.ui.dialog
        );
        r.click(Hit::Act(Action::DialogCancel));
        r.e.undo();
        let d = r.e.document();
        assert_eq!((d.width, d.height, d.dpi, d.basic.index(), d.paper.visible), (w, h, dpi, 0, true), "{tablet}");
    }
}
