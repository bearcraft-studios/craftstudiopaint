//! The text unit (pt or Q) on the text tool's rows, and the canvas's transparency colours.

use super::*;
use crate::prefs::TextUnit;
use craftstudiopaint_engine::optools::{OpSettings, TextTool, item as op};

/// The preferences' text unit set to `unit`.
fn text_unit_set(r: &mut Rig, unit: TextUnit) {
    r.e.set_prefs(crate::prefs::Prefs { text_unit: unit, ..r.e.prefs().clone() });
}

/// Slider row `id` of the sub tool in hand: its least, most, value and unit.
fn slider(r: &Rig, id: u32) -> (f32, f32, f32, String) {
    match crate::panels::find_row(&r.e, id).map(|row| row.control) {
        Some(crate::panels::Control::Slider { min, max, value, unit, .. }) => (min, max, value, unit),
        other => panic!("{other:?}"),
    }
}

/// The text tool's settings.
fn text_tool(r: &Rig) -> TextTool {
    match r.e.tools().op() {
        Some(OpSettings::Text(t)) => t.clone(),
        other => panic!("{other:?}"),
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// A text started on the canvas with the text tool, `text` typed in.
fn typed(text: &str) -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Text");
    let c = r.ui.canvas_rect();
    r.click_at(c.x + c.w / 2.0, c.y + c.h / 2.0);
    assert!(r.frame().field.is_some());
    r.ui.set_field_text(&mut r.e, text.into());
    r
}

#[test]
fn the_ruler_pages_text_unit_list_is_live_with_pt_and_q() {
    // read: Ruler/Unit's Text unit offers pt and Q, pt at first; measured place 776, 435, 97 x 38,
    // on the length unit's row
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(dialog::RULER_PAGE)));
    let unit = ChoiceId::Pref(dialog::PREF_TEXT_UNIT);
    let shown = r.ui.dialog.as_ref().map(|d| d.choices(unit));
    assert_eq!(shown, Some((vec!["pt".to_owned(), "Q".to_owned()], Some(0))));
    let b = r.rect(Hit::Choice(unit));
    let l = r.rect(Hit::Choice(ChoiceId::Pref(dialog::PREF_LENGTH_UNIT)));
    assert!(((b.w * 1.5) - 97.0).abs() < 0.01 && ((b.h * 1.5) - 38.0).abs() < 0.01, "{b:?}");
    assert!(((b.x - l.x) * 1.5 - 308.0).abs() < 0.01 && (b.y - l.y).abs() < 0.01, "{b:?} {l:?}");
    r.click(Hit::Choice(unit));
    r.click(Hit::PopupItem(1));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().text_unit, TextUnit::Q);
    // cancelled, nothing changes; kept apart from the length unit
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(dialog::RULER_PAGE)));
    r.click(Hit::Choice(unit));
    r.click(Hit::PopupItem(0));
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!((r.e.prefs().text_unit, r.e.prefs().length_unit), (TextUnit::Q, crate::prefs::LengthUnit::Px));
}

#[test]
fn the_text_tools_size_is_shown_and_typed_in_the_text_unit_from_one_to_a_thousand_points() {
    // read: the Size row's range is 1 to 1000 pt, converted to the text unit (101.6 Q an inch, 72
    // pt); the size itself is kept in points
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Text");
    let (min, max, value, unit) = slider(&r, op::FONT_SIZE);
    assert_eq!((min, max, value, unit.as_str()), (1.0, 1000.0, 30.0, "pt"));
    text_unit_set(&mut r, TextUnit::Q);
    let (min, max, value, unit) = slider(&r, op::FONT_SIZE);
    assert!(near(min, 1.41111) && near(max, 1411.111) && near(value, 42.3333), "{min} {max} {value}");
    assert_eq!(unit, "Q");
    assert!(crate::panels::set_property(&mut r.e, op::FONT_SIZE, 20.0));
    assert!(near(text_tool(&r).size, 20.0 * 72.0 / 101.6), "{}", text_tool(&r).size);
    assert!(near(slider(&r, op::FONT_SIZE).2, 20.0));
    // kept in the row's range
    crate::panels::set_property(&mut r.e, op::FONT_SIZE, 5000.0);
    assert!(near(text_tool(&r).size, 1000.0));
    text_unit_set(&mut r, TextUnit::Pt);
    crate::panels::set_property(&mut r.e, op::FONT_SIZE, 0.5);
    assert_eq!(text_tool(&r).size, 1.0);
    crate::panels::set_property(&mut r.e, op::FONT_SIZE, 1500.0);
    assert_eq!(text_tool(&r).size, 1000.0);
}

#[test]
fn a_typed_texts_size_and_readings_are_shown_and_set_in_the_text_unit() {
    // read: the reading lengths (Adjust reading, the space to the text, the free space) are points
    // shown in the text unit, ranges converted; in hundredths of the unit
    let mut r = typed("Hello");
    text_unit_set(&mut r, TextUnit::Q);
    r.ui.set_field_selection(&mut r.e, 0, 5);
    assert!(crate::panels::set_property(&mut r.e, op::FONT_SIZE, 50.0));
    let size = r.e.editing_text_box().map(|b| b.size_of(0, 5)).expect("a text being typed");
    assert!(near(size, 50.0 * 72.0 / 101.6), "{size}");
    assert!(near(slider(&r, op::FONT_SIZE).2, 50.0));
    let (min, max, value, unit) = slider(&r, op::READING_ADJUST);
    assert!(near(min, -99.99 * 101.6 / 72.0) && near(max, 99.99 * 101.6 / 72.0) && value == 0.0, "{min} {max}");
    assert_eq!(unit, "Q");
    let (min, max, ..) = slider(&r, op::READING_DISTANCE);
    assert!(near(min, -10.0 * 101.6 / 72.0) && near(max, 99.99 * 101.6 / 72.0), "{min} {max}");
    assert!(crate::panels::set_property(&mut r.e, op::READING_ADJUST, 10.004));
    assert!(near(text_tool(&r).reading.adjust, 10.0 * 72.0 / 101.6), "{}", text_tool(&r).reading.adjust);
    assert!(near(slider(&r, op::READING_ADJUST).2, 10.0));
    // past the end: the end (99.99 pt)
    crate::panels::set_property(&mut r.e, op::READING_ADJUST, 500.0);
    assert!(near(text_tool(&r).reading.adjust, 99.99));
    // in points, as before: hundredths of a point
    text_unit_set(&mut r, TextUnit::Pt);
    crate::panels::set_property(&mut r.e, op::READING_ADJUST, 1.234);
    assert_eq!(text_tool(&r).reading.adjust, 1.23);
    assert_eq!(slider(&r, op::READING_ADJUST).3, "pt");
}

#[test]
fn the_canvas_pages_transparency_colours_open_the_colour_dialog_and_are_kept() {
    // read: Color 1 and Color 2 are colour buttons as the mask's area colour is (its press measured:
    // the colour settings dialog), white and #CCCCCC at first, kept as CheckerboardColor01 / 02
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(dialog::CANVAS_PAGE)));
    // measured places: 482 and 797 across, 188 down, 80 x 38, the colour 7 px in
    let (one, two) = (r.rect(Hit::Act(Action::PrefChecker(0))), r.rect(Hit::Act(Action::PrefChecker(1))));
    assert!(((two.x - one.x) * 1.5 - 315.0).abs() < 0.01 && (one.y - two.y).abs() < 0.01, "{one:?} {two:?}");
    assert!((one.w * 1.5 - 80.0).abs() < 0.01 && (one.h * 1.5 - 38.0).abs() < 0.01, "{one:?}");
    let swatch = |f: &UiFrame, well: R| {
        f.shapes.iter().rev().find_map(|s| match s {
            Shape::Rect { x, y, w, colour, .. }
                if ((x - well.x) * 1.5 - 7.0).abs() < 0.01
                    && ((y - well.y) * 1.5 - 7.0).abs() < 0.01
                    && (w * 1.5 - 66.0).abs() < 0.01 =>
            {
                Some(*colour & 0xFF_FFFF)
            }
            _ => None,
        })
    };
    let f = r.frame();
    assert_eq!((swatch(&f, one), swatch(&f, two)), (Some(0xFFFFFF), Some(0xCCCCCC)));
    r.click(Hit::Act(Action::PrefChecker(1)));
    match &mut r.ui.dialog {
        Some(Dialog::ColourPick(c)) => {
            assert_eq!((c.target, c.colour), (crate::ui::ColourTarget::Checker(1), 0xCCCCCC));
            c.colour = 0x336699;
        }
        other => panic!("{other:?}"),
    }
    r.click(Hit::Act(Action::DialogOk));
    assert!(
        matches!(&r.ui.dialog, Some(Dialog::Preferences { live, .. }) if live.prefs.checker == [0xFFFFFF, 0x336699])
    );
    let f = r.frame();
    assert_eq!(swatch(&f, two), Some(0x336699));
    // Cancel in the colour dialog keeps the colour as it was
    r.click(Hit::Act(Action::PrefChecker(0)));
    r.click(Hit::Act(Action::DialogCancel));
    let before = r.e.revision();
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().checker, [0xFFFFFF, 0x336699]);
    // the canvas and the thumbnails drawn again
    assert_ne!(r.e.revision(), before);
    let again = r.e.revision();
    r.e.set_prefs(r.e.prefs().clone());
    assert_eq!(r.e.revision(), again, "nothing changed, nothing drawn again");
}
