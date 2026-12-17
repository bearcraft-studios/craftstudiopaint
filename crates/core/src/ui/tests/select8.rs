//! Minimum drag distance on the Tools page, the selection layers' rows and the Quick Mask's mark,
//! the selection dialogs' boxes in two decimals, the Ruler/Unit page's colours on the grid and rulers,
//! the export settings' pop-up sliders held.

use super::*;

/// Preferences open on its Tools page.
fn tools_page(r: &mut Rig) {
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(dialog::TOOLS_PAGE)));
}

/// Minimum drag distance's pop-up open and the distance, in the open Preferences.
fn drag_now(r: &Rig) -> (bool, u32) {
    match &r.ui.dialog {
        Some(Dialog::Preferences { live, .. }) => (live.drag_popup.is_some(), live.prefs.min_drag),
        d => panic!("{d:?}"),
    }
}

/// Types `text` into the field `id`.
fn typed(r: &mut Rig, id: FieldId, text: &str) {
    r.click(Hit::Field(id));
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

#[test]
fn the_tools_pages_minimum_drag_distance_is_typed_from_1_to_10_and_kept() {
    // measured: 3 at first, 1 to 10, whole numbers; its box at 633, 248, 98 x 37 (150 %)
    let mut r = Rig::new(LayoutKind::Desktop);
    tools_page(&mut r);
    let id = FieldId::Pref(dialog::PREF_MIN_DRAG);
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.field(id)).as_deref(), Some("3"));
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    let b = r.rect(Hit::Field(id));
    let got = [(b.x - d.x) * 1.5, (b.y - d.y) * 1.5, b.w * 1.5, b.h * 1.5];
    assert!(got.iter().zip([633.0, 248.0, 98.0, 37.0]).all(|(a, w)| (a - w).abs() < 0.01), "{got:?}");
    let words: Vec<String> = r
        .frame()
        .shapes
        .iter()
        .filter_map(|s| if let Shape::Text { text, colour, .. } = s { Some((text.clone(), *colour)) } else { None })
        .filter(|(t, _)| t == "Minimum drag length:")
        .map(|(t, c)| format!("{t} {c:08X}"))
        .collect();
    assert_eq!(words.len(), 1, "drawn once, live: {words:?}");
    for (text, kept) in [("7", 7), ("40", 10), ("0", 1), ("4.6", 5), ("x", 5)] {
        typed(&mut r, id, text);
        assert_eq!(drag_now(&r).1, kept, "{text}");
    }
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().min_drag, 5);
    // cancelled, nothing changes
    tools_page(&mut r);
    typed(&mut r, id, "9");
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!(r.e.prefs().min_drag, 5);
}

#[test]
fn minimum_drag_distances_pop_up_slider_steps_slides_and_holds() {
    // read: its ">" the selection dialogs' kind; its button's record 10 and 1 (GUESS: the steps)
    let mut r = Rig::new(LayoutKind::Desktop);
    tools_page(&mut r);
    let more = r.rect(Hit::Toggle(ToggleId::WidthPopup));
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    let got = [(more.x - d.x) * 1.5, (more.y - d.y) * 1.5, more.w * 1.5, more.h * 1.5];
    assert!(got.iter().zip([738.5, 248.0, 37.5, 37.0]).all(|(a, w)| (a - w).abs() < 0.01), "{got:?}");
    r.click(Hit::Toggle(ToggleId::WidthPopup));
    assert_eq!(drag_now(&r), (true, 3));
    // the steps: the next whole big step up (3 to 10), the small ones, the least kept
    for (k, want) in [(0u8, 10), (1, 10), (2, 9), (3, 1), (1, 2)] {
        r.click(Hit::Toggle(ToggleId::WidthStep(k)));
        assert_eq!(drag_now(&r), (true, want), "step {k}");
    }
    // the track's top the most (half a unit under it already 9: read, whole steps cut down), its
    // foot the least
    let t = r.rect(Hit::Slider(SliderId::WidthPopup));
    r.click_at(t.x + t.w / 2.0, t.y + 0.5);
    assert_eq!(drag_now(&r).1, 9);
    r.click_at(t.x + t.w / 2.0, t.bottom() - 0.5);
    assert_eq!(drag_now(&r).1, 1);
    r.click_at(t.x + t.w / 2.0, t.y + 0.01);
    assert_eq!(drag_now(&r).1, 10);
    r.click_at(t.x + t.w / 2.0, t.bottom() - 0.5);
    assert_eq!(drag_now(&r).1, 1);
    // a press beside it closes it
    r.click_at(more.x - 150.0, more.y + 2.0);
    assert_eq!(drag_now(&r), (false, 1));
    // held half a second: the hold kind, closed on letting go, the value kept
    let (x, y) = (more.x + more.w / 2.0, more.y + more.h / 2.0);
    r.ev(Phase::Down, x, y);
    r.ui.set_clock(40.0);
    r.ui.set_clock(40.5);
    assert!(drag_now(&r).0, "the hold kind");
    r.ev(Phase::Up, x, y);
    assert_eq!(drag_now(&r), (false, 1));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().min_drag, 1);
}

#[test]
fn the_quick_masks_row_shows_its_opacity_alone_and_its_mark_in_magenta() {
    // measured (phone): "50 %" with no mode's name, the mode box empty, the mark #BC32A3
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_all();
    r.ui.act(&mut r.e, &mut r.t, Action::QuickMask);
    assert!(r.e.quick_mask_on());
    r.ui.show_palette(&mut r.e, Palette::Layer);
    let f = r.frame();
    let texts: Vec<&str> = f
        .shapes
        .iter()
        .filter_map(|s| if let Shape::Text { text, .. } = s { Some(text.as_str()) } else { None })
        .collect();
    assert!(texts.contains(&"50 %") && !texts.iter().any(|t| t.starts_with("50 % ")), "{texts:?}");
    let marks: Vec<u32> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Glyph { icon: Icon::ToSelectionLayer, colour, .. } => Some(colour & 0xFF_FFFF),
            _ => None,
        })
        .collect();
    assert!(marks.contains(&super::palettes::QUICK_MASK_MARK), "{marks:X?}");
    // the mode box takes no press
    assert!(!r.ui.hits.iter().any(|h| h.1 == Hit::Choice(ChoiceId::LayerBlend)));
    // an ordinary selection layer's mark in the icons' colour
    r.ui.act(&mut r.e, &mut r.t, Action::QuickMask);
    assert!(r.e.to_selection_layer());
    let f = r.frame();
    assert!(!f.shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: Icon::ToSelectionLayer, colour, .. }
        if colour & 0xFF_FFFF == super::palettes::QUICK_MASK_MARK)));
}

#[test]
fn expand_shows_whole_pixels_and_millimetres_in_two_decimals() {
    // measured: Expand's "1"; the boxes with decimals show them all
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_all();
    r.e.shrink_selection(400.0, false, true);
    r.ui.act(&mut r.e, &mut r.t, Action::ExpandSelection);
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.field(FieldId::DialogAmount)).as_deref(), Some("1"));
    r.click(Hit::Act(Action::DialogCancel));
    r.e.set_prefs(crate::prefs::Prefs { length_unit: crate::prefs::LengthUnit::Mm, ..r.e.prefs().clone() });
    r.ui.act(&mut r.e, &mut r.t, Action::ExpandSelection);
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.field(FieldId::DialogAmount)).as_deref(), Some("0.50"));
    r.click(Hit::Act(Action::DialogCancel));
    r.ui.act(&mut r.e, &mut r.t, Action::BlurBorder);
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.field(FieldId::DialogAmount)).as_deref(), Some("0.50"));
}

#[test]
fn the_ruler_pages_six_colours_and_opacity_are_live_and_kept() {
    // read: colour buttons as the mask's area colour, #8000FF, #008000, #808080, #C0C0C0, the crop
    // marks' (measured #000080) and #00B43C, at 40 %; measured places
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(dialog::RULER_PAGE)));
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    let f = r.frame();
    for (k, (x, y, h, ..)) in dialog::RULER_WELLS.into_iter().enumerate() {
        let well = r.rect(Hit::Act(Action::PrefRulerColour(k as u8)));
        let got = [(well.x - d.x) * 1.5, (well.y - d.y) * 1.5, well.w * 1.5, well.h * 1.5];
        assert!(got.iter().zip([x, y, 80.0, h]).all(|(a, b)| (a - b).abs() < 0.01), "{k}: {got:?}");
        let shown = f.shapes.iter().rev().find_map(|s| match s {
            Shape::Rect { x, y, w, colour, .. }
                if ((x - well.x) * 1.5 - 7.0).abs() < 0.01
                    && ((y - well.y) * 1.5 - 7.0).abs() < 0.01
                    && (w * 1.5 - 66.0).abs() < 0.01 =>
            {
                Some(*colour & 0xFF_FFFF)
            }
            _ => None,
        });
        assert_eq!(shown, Some(crate::prefs::RULER_COLOURS[k]), "{k}");
    }
    let id = FieldId::Pref(dialog::PREF_RULER_OPACITY);
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.field(id)).as_deref(), Some("40"));
    // a well opens the colour settings dialog; OK keeps the colour, Cancel not
    r.click(Hit::Act(Action::PrefRulerColour(2)));
    match &mut r.ui.dialog {
        Some(Dialog::ColourPick(c)) => {
            assert_eq!((c.target, c.colour), (crate::ui::ColourTarget::RulerColour(2), 0x808080));
            c.colour = 0x336699;
        }
        other => panic!("{other:?}"),
    }
    r.click(Hit::Act(Action::DialogOk));
    r.click(Hit::Act(Action::PrefRulerColour(0)));
    r.click(Hit::Act(Action::DialogCancel));
    typed(&mut r, id, "75 %");
    r.click(Hit::Act(Action::DialogOk));
    let p = r.e.prefs();
    assert_eq!((p.ruler_colours[0], p.ruler_colours[2], p.ruler_opacity), (0x8000FF, 0x336699, 75));
}

#[test]
fn the_grid_and_the_rulers_are_drawn_in_the_ruler_pages_colours() {
    // measured: the grid's lines and divisions in its colours at 40 %; read: the rulers in the
    // snapping ruler's colour, the ruler's not snapping with snapping off (GUESS: View › Snap to
    // rulers for a linear ruler)
    let mut r = Rig::new(LayoutKind::Desktop);
    let lines = |r: &mut Rig, colour: u32| {
        let f = r.frame();
        f.shapes.iter().filter(|s| matches!(s, Shape::Line { colour: c, .. } if *c == colour)).count()
    };
    r.ui.act(&mut r.e, &mut r.t, Action::Grid);
    assert!(lines(&mut r, 0x6680_8080) > 0);
    let mut p = r.e.prefs().clone();
    p.ruler_colours[2] = 0x123456;
    p.ruler_opacity = 100;
    r.e.set_prefs(p);
    assert!(lines(&mut r, 0xFF12_3456) > 0 && lines(&mut r, 0x6680_8080) == 0);
    r.ui.act(&mut r.e, &mut r.t, Action::Grid);
    // a linear ruler: the snapping colour, then the other with snapping off
    r.e.set_prefs(crate::prefs::Prefs { ruler_opacity: 40, ..r.e.prefs().clone() });
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Ruler").unwrap() as u8;
    r.click(Hit::Tool(slot));
    r.click(Hit::SubTool(0));
    assert_eq!(r.t.mode, ToolMode::Ruler(0));
    let c = r.ui.canvas_rect();
    r.drag((c.x + 200.0, c.y + 150.0), (c.x + 500.0, c.y + 150.0));
    assert_eq!(r.e.rulers_shown().len(), 1);
    assert!(lines(&mut r, 0x6680_00FF) > 0 && lines(&mut r, 0x6600_8000) == 0);
    r.ui.act(&mut r.e, &mut r.t, Action::SnapRulers);
    assert!(lines(&mut r, 0x6600_8000) > 0 && lines(&mut r, 0x6680_00FF) == 0);
}

/// The export settings open on a 1600 x 1200 canvas's file of `kind`.
fn export_settings(kind: FileKind) -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.replace_document(Document::new(1600, 1200, 72));
    r.ui.act(&mut r.e, &mut r.t, Action::Export(kind));
    r.ui.take_requests();
    r.ui.export_chosen(&r.e, "p", "/x/p", kind);
    r
}

/// The export settings' open pop-up (whether the hold kind), the width in pixels and the quality.
fn export_now(r: &Rig) -> (Option<bool>, u32, u8) {
    let Some(Dialog::ExportSettings(x)) = &r.ui.dialog else { panic!("{:?}", r.ui.dialog) };
    let width = if let crate::files::OutputSize::Pixels(w, _) = x.options.size { w } else { 0 };
    (x.popup.map(|(_, p)| p.hold), width, x.options.quality)
}

#[test]
fn an_export_boxs_held_button_opens_the_hold_kind_dragging_its_knob() {
    // read: the same kind of button as the selection dialogs': held 0.5 s the hold kind opens
    // under the press (no step buttons), the value read again at the knob's pixel, the same press
    // dragging the knob, closed when let go with the value kept
    use crate::ui::export_popup::{OPEN, STEP, WIDTH};
    let mut r = export_settings(FileKind::Png);
    r.click(Hit::Toggle(ToggleId::Export(dialog::EXPORT_PIXELS)));
    assert_eq!(export_now(&r).1, 1600);
    let b = r.rect(Hit::Toggle(ToggleId::Export(OPEN + WIDTH)));
    let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    r.ev(Phase::Down, x, y);
    r.ui.set_clock(20.0);
    r.ui.set_clock(20.4);
    assert_eq!(export_now(&r).0, None, "not yet");
    r.ui.set_clock(20.5);
    // 1600 of 16 to 16000 stands 54.05 px down a 60 px track, read at 54: 16 + 15984 / 10
    let (held, width, _) = export_now(&r);
    assert_eq!((held, width), (Some(true), 1614));
    assert!(r.find(Hit::Toggle(ToggleId::Export(STEP))).is_none(), "no step buttons");
    let track = r.rect(Hit::Slider(SliderId::ExportPopup));
    r.ev(Phase::Move, x, track.y + track.h / 2.0);
    let width = export_now(&r).1;
    assert!(width.abs_diff(8008) <= 2, "half way: {width}");
    r.ev(Phase::Up, x, track.y + track.h / 2.0);
    assert_eq!(export_now(&r), (None, width, export_now(&r).2), "closed, the value kept");
    // let go sooner: the tap kind
    r.ev(Phase::Down, x, y);
    r.ui.set_clock(30.0);
    r.ui.set_clock(30.2);
    r.ev(Phase::Up, x, y);
    assert_eq!(export_now(&r).0, Some(false));
}

#[test]
fn an_export_boxs_step_button_steps_at_its_press_and_repeats_while_held() {
    // read: at the press, again after 0.5 s and then every 0.1 s
    use crate::ui::export_popup::{OPEN, STEP, WIDTH};
    let mut r = export_settings(FileKind::Png);
    r.click(Hit::Toggle(ToggleId::Export(dialog::EXPORT_PIXELS)));
    r.click(Hit::Toggle(ToggleId::Export(OPEN + WIDTH)));
    let b = r.rect(Hit::Toggle(ToggleId::Export(STEP + 1)));
    let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    r.ev(Phase::Down, x, y);
    assert_eq!(export_now(&r).1, 1601, "at the press");
    r.ui.set_clock(10.0);
    r.ui.set_clock(10.4);
    assert_eq!(export_now(&r).1, 1601);
    r.ui.set_clock(10.5);
    assert_eq!(export_now(&r).1, 1602);
    r.ui.set_clock(10.7);
    assert_eq!(export_now(&r).1, 1604);
    r.ev(Phase::Up, x, y);
    assert_eq!(export_now(&r).1, 1604, "not again when let go");
}

#[test]
fn a_press_on_an_export_pop_ups_knob_drags_it_without_a_jump() {
    // read: the knob 12 units across: a press on it leaves the value, its drag goes on from there
    use crate::ui::export_popup::{OPEN, QUALITY};
    let mut r = export_settings(FileKind::Jpeg);
    typed(&mut r, FieldId::Adjust(0), "50");
    assert_eq!(export_now(&r).2, 50);
    r.click(Hit::Toggle(ToggleId::Export(OPEN + QUALITY)));
    let track = r.rect(Hit::Slider(SliderId::ExportPopup));
    let knob = track.y + (1.0 - 49.0 / 99.0) * track.h;
    r.ev(Phase::Down, track.x + track.w / 2.0, knob + 4.0);
    assert_eq!(export_now(&r).2, 50, "no jump");
    r.ev(Phase::Move, track.x + track.w / 2.0, knob + 4.0 - 60.0 * 20.0 / 99.0);
    assert!(export_now(&r).2.abs_diff(70) <= 1, "{:?}", export_now(&r));
    r.ev(Phase::Up, track.x + track.w / 2.0, knob + 4.0 - 60.0 * 20.0 / 99.0);
}
