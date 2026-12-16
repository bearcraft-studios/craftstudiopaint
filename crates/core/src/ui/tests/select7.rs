//! The text unit (pt or Q) on the text tool's rows, the canvas's transparency colours, Merge with layer
//! below over the paper and a held pop-up slider that never moved.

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

#[test]
fn merge_with_layer_below_over_the_paper_makes_one_raster_layer_named_paper() {
    // measured: with only the paper under the layer, Merge with layer below works: one ordinary
    // raster layer named "Paper", 100 % Normal, the paper's colour under the drawing, the paper's
    // row gone, one undo step; Transfer To Lower Layer greyed there
    use craftstudiopaint_engine::document::{LayerBlend, LayerKind};
    use craftstudiopaint_engine::subtool::BlendMode;
    let mut d = Document::new(64, 64, 72);
    let one = d.layers.first().map(|l| l.id).expect("the first layer");
    if let Some(l) = d.layer_mut(one) {
        l.pixels.set_pixel(10, 10, [255, 0, 0, 255]);
        l.opacity = 0.5;
    }
    let mut e = Editor::new(d);
    assert!(e.document().paper.shows() && e.layer() == one);
    assert!(e.can_merge_down() && !e.can_transfer_down());
    let steps = e.history_names().0.len();
    assert!(e.merge_down());
    let d = e.document();
    let l = d.layer(one).expect("the merged layer");
    assert_eq!((l.name.as_str(), l.kind, l.opacity), ("Paper", LayerKind::Raster, 1.0));
    assert_eq!(l.blend, LayerBlend::Mode(BlendMode::Normal));
    assert!(!d.paper.present && d.layers.len() == 1);
    // the paper's white under the half-opaque red, opaque everywhere
    let p = l.pixels.pixel(10, 10);
    assert!(p[0] == 255 && (127..=128).contains(&p[1]) && p[3] == 255, "{p:?}");
    assert_eq!(l.pixels.pixel(40, 40), [255, 255, 255, 255]);
    assert_eq!(e.history_names().0.len(), steps + 1);
    assert_eq!(e.history_names().0.last().map(String::as_str), Some("Merge with layer below"));
    assert!(e.undo() && e.document().paper.present);
    assert_eq!(e.document().layer(one).map(|l| l.name.as_str()), Some("Layer 1"));
    // GUESSES: greyed with the paper hidden; above another layer, as before (its own below)
    assert!(e.set_paper_visible(false));
    assert!(!e.can_merge_down());
    assert!(e.set_paper_visible(true));
    let two = e.add_layer();
    assert_eq!(e.layer(), two);
    e.set_layer_visible(one, false);
    assert!(!e.can_merge_down(), "the layer below hidden");
}

#[test]
fn a_held_greater_than_that_never_moved_reads_the_value_again_from_the_knobs_pixel() {
    // measured: the hold kind opened and let go without a move took the value the knob's pixel
    // gives (2340 became 2310): here 37 of 1-500 sits 55.67 px up a 60 px track, read at 56
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_all();
    r.e.shrink_selection(400.0, false, true);
    r.ui.act(&mut r.e, &mut r.t, Action::ExpandSelection);
    r.click(Hit::Field(FieldId::DialogAmount));
    r.ui.set_field_text(&mut r.e, "37".into());
    r.ui.field_done(&mut r.e, true);
    let width = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::Selection(c)) => (c.popup.is_some(), c.width),
        d => panic!("{d:?}"),
    };
    assert_eq!(width(&r), (false, 37.0));
    let b = r.rect(Hit::Toggle(ToggleId::WidthPopup));
    let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    r.ev(Phase::Down, x, y);
    r.ui.set_clock(50.0);
    r.ui.set_clock(50.5);
    assert_eq!(width(&r), (true, 34.0), "1 + 499 x 4 / 60, cut down");
    r.ev(Phase::Up, x, y);
    assert_eq!(width(&r), (false, 34.0));
    // a value on a whole pixel stays: 500 at the top, 1 at the foot
    for v in ["500", "1"] {
        r.click(Hit::Field(FieldId::DialogAmount));
        r.ui.set_field_text(&mut r.e, v.into());
        r.ui.field_done(&mut r.e, true);
        r.ev(Phase::Down, x, y);
        r.ui.set_clock(60.0);
        r.ui.set_clock(60.5);
        r.ev(Phase::Up, x, y);
        assert_eq!(width(&r).1.to_string(), v);
    }
}
