//! The layer palette's own menu, the length unit and the selection dialogs in it.

use super::*;
use crate::prefs::LengthUnit;

/// A menu's lines as words ("-" a separator).
fn words(items: &[menus::Item]) -> Vec<String> {
    items.iter().map(|i| if i.separator { "-".to_owned() } else { i.label.clone() }).collect()
}

#[test]
fn the_layer_palettes_menu_ends_the_layer_menus_lines_at_flatten_image_and_letters_its_own() {
    // measured (`l_pal_menu`): the Layer menu's lines down to Flatten image, no Layer Order or Change
    // Selected Layer, then the thumbnails, the bars and the palettes, five of them with letters
    let r = Rig::new(LayoutKind::Desktop);
    let menu = build::menu_items(&r.ui, &r.e, crate::ui::LAYER_MENU);
    let lines = words(&menu);
    let flatten = lines.iter().position(|l| l == "Flatten image").expect("Flatten image");
    let tail: Vec<&str> = lines[flatten..].iter().map(String::as_str).collect();
    assert_eq!(
        tail,
        [
            "Flatten image",
            "-",
            "Thumbnail size",
            "Thumbnail display settings",
            "Show properties bar(K)",
            "Show command bar",
            "Set command bar below list(Q)",
            "-",
            "Hide Layer palette",
            "Show Layer Properties palette",
            "Show History palette",
            "Show Search Layer palette(F)",
            "Show Animation cels palette",
            "Show Align/Distribute palette(1)",
            "Show Layer Comps palette(2)",
            "Show Auto Action palette",
        ]
    );
    // the Layer menu's own letters kept, its keys left out
    for l in ["New Correction Layer(J)", "Delete layers(B)", "Convert Layer(H)...", "Merge visible to new layer(X)"] {
        assert!(lines.iter().any(|x| x == l), "{l}");
    }
    assert!(menu.iter().all(|i| i.keys.is_empty()), "no keys");
    // the Layer menu itself keeps its last two lines
    let layer = menus::TITLES.iter().position(|t| *t == "Layer").expect("Layer");
    let own = words(&build::menu_items(&r.ui, &r.e, layer as u8));
    assert!(own.iter().any(|l| l == "Layer Order") && own.iter().any(|l| l == "Change Selected Layer(I)"));
    // the tablet's lines carry no letters
    let t = Rig::tablet(1280.0, 800.0);
    let lines = words(&build::menu_items(&t.ui, &t.e, crate::ui::LAYER_MENU));
    for l in ["Show properties bar", "Set command bar below list", "Show Search Layer palette", "Flatten image"] {
        assert!(lines.iter().any(|x| x == l), "tablet: {l} in {lines:?}");
    }
    assert!(!lines.iter().any(|l| l == "Layer Order" || l.ends_with(')')), "tablet: {lines:?}");
}

/// A selection to change (all but a 400 px border).
fn selected(r: &mut Rig) {
    r.e.select_all();
    r.e.shrink_selection(400.0, false, true);
    assert!(r.e.selection().is_some());
}

/// The words drawn in the last frame.
fn texts(r: &mut Rig) -> Vec<String> {
    r.frame()
        .shapes
        .iter()
        .filter_map(|s| if let Shape::Text { text, .. } = s { Some(text.clone()) } else { None })
        .collect()
}

/// The words Blur border's dialog draws from its label on: the label, the number, the unit.
fn dialog_words(r: &mut Rig) -> Vec<String> {
    texts(r).into_iter().skip_while(|t| t != "Strength").collect()
}

/// The preferences' length unit set to `unit`.
fn unit_set(r: &mut Rig, unit: LengthUnit) {
    r.e.set_prefs(crate::prefs::Prefs { length_unit: unit, ..r.e.prefs().clone() });
}

/// Types `text` into the open dialog's width.
fn typed(r: &mut Rig, text: &str) {
    r.click(Hit::Field(FieldId::DialogAmount));
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

#[test]
fn the_ruler_pages_length_unit_list_is_live_with_px_and_mm() {
    // read: Ruler/Unit's Length unit offers px and mm, px at first; measured place 468, 435, 98 x 38
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(dialog::RULER_PAGE)));
    let unit = ChoiceId::Pref(dialog::PREF_LENGTH_UNIT);
    let shown = r.ui.dialog.as_ref().map(|d| d.choices(unit));
    assert_eq!(shown, Some((vec!["px".to_owned(), "mm".to_owned()], Some(0))));
    let b = r.rect(Hit::Choice(unit));
    assert!(((b.w * 1.5) - 98.0).abs() < 0.01 && ((b.h * 1.5) - 38.0).abs() < 0.01, "{b:?}");
    r.click(Hit::Choice(unit));
    r.click(Hit::PopupItem(1));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().length_unit, LengthUnit::Mm);
    // cancelled, nothing changes
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(dialog::RULER_PAGE)));
    r.click(Hit::Choice(unit));
    r.click(Hit::PopupItem(0));
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!(r.e.prefs().length_unit, LengthUnit::Mm);
}

#[test]
fn blur_border_shows_and_takes_millimetres_in_the_length_unit() {
    // read: 0.1 to 10 mm in hundredths, 0.5 mm at first, "mm" beside the box; px = mm x dpi / 25.4;
    // a kept width shown in the preferences' unit
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    unit_set(&mut r, LengthUnit::Mm);
    r.ui.act(&mut r.e, &mut r.t, Action::BlurBorder);
    assert_eq!(r.ui.dialog, Some(Dialog::BlurBorder(0.5, LengthUnit::Mm, None)));
    assert_eq!(dialog_words(&mut r)[1..], ["0.50", "mm"]);
    for (text, kept) in [("0.05", 0.1), ("12", 10.0), ("1.234", 1.23), ("2", 2.0)] {
        typed(&mut r, text);
        assert_eq!(r.ui.dialog, Some(Dialog::BlurBorder(kept, LengthUnit::Mm, None)), "{text}");
    }
    r.click(Hit::Act(Action::DialogOk));
    r.ui.act(&mut r.e, &mut r.t, Action::BlurBorder);
    assert_eq!(r.ui.dialog, Some(Dialog::BlurBorder(2.0, LengthUnit::Mm, None)), "kept");
    r.click(Hit::Act(Action::DialogCancel));
    // in px: 2 mm at 72 dpi is 5.67 px
    unit_set(&mut r, LengthUnit::Px);
    r.ui.act(&mut r.e, &mut r.t, Action::BlurBorder);
    assert_eq!(r.ui.dialog, Some(Dialog::BlurBorder(5.67, LengthUnit::Px, None)));
    assert_eq!(dialog_words(&mut r)[1..], ["5.67", "px"]);
}

#[test]
fn expand_and_shrink_take_millimetres_keep_their_own_values_and_work_in_pixels() {
    // read: 0.01 to 10 mm in hundredths, 0.5 mm at first; each dialog's values kept; px = mm x dpi /
    // 25.4 (72 dpi here: 2 mm is 5.67 px)
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    let mut twin = Rig::new(LayoutKind::Desktop);
    selected(&mut twin);
    unit_set(&mut r, LengthUnit::Mm);
    r.ui.act(&mut r.e, &mut r.t, Action::ExpandSelection);
    let open = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::Selection(c)) => (c.width, c.unit, c.round, c.at_edge),
        d => panic!("{d:?}"),
    };
    assert_eq!(open(&r), (0.5, LengthUnit::Mm, false, true));
    assert!(texts(&mut r).iter().any(|t| t == "mm"));
    for (text, kept) in [("0.001", 0.01), ("25", 10.0), ("2.345", 2.35), ("2", 2.0)] {
        typed(&mut r, text);
        assert_eq!(open(&r).0, kept, "{text}");
    }
    r.click(Hit::Toggle(ToggleId::DialogRound(true)));
    r.click(Hit::Act(Action::DialogOk));
    assert!(twin.e.expand_selection(2.0 * 72.0 / 25.4, true));
    let cover = |r: &Rig| r.e.selection().map(|s| s.selection.cover().to_vec()).expect("selected");
    assert!(cover(&r) == cover(&twin), "grown by 2 mm in pixels");
    // kept, Shrink its own (its first values)
    r.ui.act(&mut r.e, &mut r.t, Action::ExpandSelection);
    assert_eq!(open(&r), (2.0, LengthUnit::Mm, true, true));
    r.click(Hit::Act(Action::DialogCancel));
    r.ui.act(&mut r.e, &mut r.t, Action::ShrinkSelection);
    assert_eq!(open(&r), (0.5, LengthUnit::Mm, false, true));
    r.click(Hit::Toggle(ToggleId::DialogEdge));
    r.click(Hit::Act(Action::DialogOk));
    assert!(twin.e.shrink_selection(0.5 * 72.0 / 25.4, false, false));
    assert!(cover(&r) == cover(&twin), "shrunk by 0.5 mm in pixels");
    // in px the kept widths shown in whole pixels (2 mm: 5.67 rounded up)
    unit_set(&mut r, LengthUnit::Px);
    r.ui.act(&mut r.e, &mut r.t, Action::ExpandSelection);
    assert_eq!(open(&r), (6.0, LengthUnit::Px, true, true));
    assert!(texts(&mut r).iter().any(|t| t == "6"));
    r.click(Hit::Act(Action::DialogCancel));
    r.ui.act(&mut r.e, &mut r.t, Action::ShrinkSelection);
    assert_eq!(open(&r), (1.0, LengthUnit::Px, false, false));
}

#[test]
fn expand_and_shrink_are_laid_out_as_read_and_measured() {
    // read: the resources' rectangles at 3 across and 24 down; measured on Expand's dialog (its box
    // at 128, 34, 65 x 25; OK at 263, 34; the corner buttons 40 units square from 133, 74)
    for (shrink, size, field, ok, cancel, corners) in [
        (false, (364.0, 136.0), [128.0, 34.0, 65.0, 25.0], 263.0, 64.0, [133.0, 183.0]),
        (true, (364.0, 156.0), [118.0, 34.0, 65.0, 25.0], 258.0, 64.0, [123.0, 173.0]),
    ] {
        let mut r = Rig::new(LayoutKind::Desktop);
        selected(&mut r);
        let act = if shrink { Action::ShrinkSelection } else { Action::ExpandSelection };
        r.ui.act(&mut r.e, &mut r.t, act);
        let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
        assert_eq!((d.w, d.h), size);
        let near = |q: R, want: [f32; 4]| {
            let got = [q.x - d.x, q.y - d.y, q.w, q.h];
            assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-3), "{shrink}: {got:?} {want:?}");
        };
        near(r.rect(Hit::Field(FieldId::DialogAmount)), field);
        near(r.rect(Hit::Act(Action::DialogOk)), [ok, 34.0, 80.0, 25.0]);
        near(r.rect(Hit::Act(Action::DialogCancel)), [ok, cancel, 80.0, 25.0]);
        for (x, round) in corners.into_iter().zip([false, true]) {
            near(r.rect(Hit::Toggle(ToggleId::DialogRound(round))), [x, 74.0, 40.0, 40.0]);
        }
        let edge = r.ui.hits.iter().find(|(_, h)| *h == Hit::Toggle(ToggleId::DialogEdge)).map(|h| h.0);
        assert_eq!(edge.map(|q| (q.x - d.x, q.y - d.y + 2.0)), shrink.then_some((13.0, 129.0)));
        let words = texts(&mut r);
        let width = if shrink { "Shrinking width:" } else { "Expansion width:" };
        assert!(words.iter().any(|t| t == width) && words.iter().any(|t| t == "px"), "{words:?}");
    }
}

/// The open dialog's width pop-up (units from the dialog's corner) and width.
fn popup_now(r: &Rig) -> (Option<(f32, f32)>, f32) {
    match &r.ui.dialog {
        Some(Dialog::Selection(c)) => (c.popup.map(|p| p.at), c.width),
        Some(Dialog::BlurBorder(w, _, popup)) => (popup.map(|p| p.at), *w),
        d => panic!("{d:?}"),
    }
}

#[test]
fn the_width_popup_opens_by_the_release_slides_linearly_and_steps_to_whole_steps() {
    // read (the tap kind): 38 x 76 units, its track 60 long from 8 down; it opens with its left 9
    // units before the release point and its knob level with it; the track linear in whole steps,
    // the most at the top; the step buttons go to the next whole step (Expand in px by 10 and 1); a
    // press beside it closes it
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    r.ui.act(&mut r.e, &mut r.t, Action::ExpandSelection);
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    let b = r.rect(Hit::Toggle(ToggleId::WidthPopup));
    assert!(((b.x - d.x) - 203.0).abs() < 1e-3 && ((b.y - d.y) - 34.0).abs() < 1e-3, "{b:?}");
    r.click(Hit::Toggle(ToggleId::WidthPopup));
    let (cx, cy) = (b.x + b.w / 2.0 - d.x, b.y + b.h / 2.0 - d.y);
    let (popup, _) = popup_now(&r);
    let (left, top) = popup.expect("opened");
    // 1 px is the least: the knob at the track's foot, level with the release
    assert!((left - (cx - 9.0)).abs() < 1e-3 && (top - (cy - 68.0)).abs() < 1e-3, "{left} {top}");
    let track = r.rect(Hit::Slider(SliderId::WidthPopup));
    assert!(((track.y - d.y) - (top + 8.0)).abs() < 1e-3 && (track.h - 60.0).abs() < 1e-3, "{track:?}");
    let x = track.x + track.w / 2.0;
    r.drag((x, track.y + track.h * 0.5), (x, track.y + track.h * 0.25));
    assert_eq!(popup_now(&r).1, 375.0, "1 + 499 x 3/4, whole");
    assert!(texts(&mut r).iter().any(|t| t == "375"), "the box follows");
    for (k, want) in [(0u8, 380.0), (1, 381.0), (2, 380.0), (3, 370.0), (3, 360.0)] {
        r.click(Hit::Toggle(ToggleId::WidthStep(k)));
        assert_eq!(popup_now(&r).1, want, "step {k}");
    }
    r.click_at(d.x + 4.0, d.bottom() - 4.0);
    assert_eq!(popup_now(&r), (None, 360.0), "closed by a press beside it");
    // opened again at the width: the knob still level with the release
    r.click(Hit::Toggle(ToggleId::WidthPopup));
    let (_, top) = popup_now(&r).0.expect("opened");
    assert!((top - (cy - 68.0 + 359.0 / 499.0 * 60.0)).abs() < 1e-3, "{top}");
    // Blur border in mm: hundredths, by 1 and 0.1 mm; in px by 10 and 1 px (GUESS)
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    unit_set(&mut r, LengthUnit::Mm);
    r.ui.act(&mut r.e, &mut r.t, Action::BlurBorder);
    r.click(Hit::Toggle(ToggleId::WidthPopup));
    for (k, want) in [(0u8, 1.0), (1, 1.1), (3, 1.0), (2, 0.9)] {
        r.click(Hit::Toggle(ToggleId::WidthStep(k)));
        assert!((popup_now(&r).1 - want).abs() < 1e-4, "step {k}: {}", popup_now(&r).1);
    }
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    unit_set(&mut r, LengthUnit::Px);
    r.ui.act(&mut r.e, &mut r.t, Action::BlurBorder);
    r.click(Hit::Toggle(ToggleId::WidthPopup));
    for (k, want) in [(0u8, 10.0), (1, 11.0), (3, 10.0)] {
        r.click(Hit::Toggle(ToggleId::WidthStep(k)));
        assert!((popup_now(&r).1 - want).abs() < 1e-4, "step {k}: {}", popup_now(&r).1);
    }
}
