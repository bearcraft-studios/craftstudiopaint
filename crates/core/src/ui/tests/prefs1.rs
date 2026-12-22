//! The Preferences' further settings (`prefs_more`): each worked on its page changes what the app does,
//! on the dialog's OK alone, and is kept. (The places are the measured ones; GUESSES: the ranges, the
//! size dragged from nothing, the ring's look.)

use super::*;
use crate::prefs::Prefs;
use crate::prefs_more::*;
use crate::touch::HeldKeys;
use crate::ui::dialog::{CANVAS_PAGE, FILE_PAGE, PERFORMANCE_PAGE, TOOLS_PAGE};

fn open(r: &mut Rig, page: u8) {
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(page)));
}

fn type_in(r: &mut Rig, id: FieldId, text: &str) {
    r.click(Hit::Field(id));
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

/// The brush size after a drag with Ctrl and Alt from (x, y) by (dx, dy), and whether a ring of that
/// size showed at the press meanwhile.
fn drag_size(r: &mut Rig, dx: f32, dy: f32) -> (f32, bool) {
    let c = r.ui.layout_frame().canvas;
    let (x, y) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
    r.t.set_keys(&mut r.e, HeldKeys { ctrl: true, alt: true, ..HeldKeys::default() });
    r.ev(Phase::Down, x, y);
    r.ev(Phase::Move, x + dx, y + dy);
    let size = r.e.settings().size_px();
    let wide = size * r.e.zoom() / 2.0;
    let ring = r.frame().shapes.iter().any(|s| {
        matches!(s, Shape::Ring { x: rx, y: ry, r: rr, .. }
            if (rx - x).abs() < 0.01 && (ry - y).abs() < 0.01 && (rr - wide).abs() < 0.01)
    });
    r.ev(Phase::Up, x + dx, y + dy);
    r.t.set_keys(&mut r.e, HeldKeys::default());
    (size, ring)
}

#[test]
fn the_size_dragged_starts_where_asked_and_shows_its_ring_while_asked() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.set_brush_size(40.0);
    let zoom = r.e.zoom();
    let (size, ring) = drag_size(&mut r, 30.0, 0.0);
    assert!((size - (40.0 + 30.0 / zoom)).abs() < 0.01, "from the size in hand: {size}");
    assert!(ring, "its ring at the press");
    assert!(
        !r.frame()
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Ring { r: rr, .. } if (rr - size * zoom / 2.0).abs() < 0.01))
    );
    // both off, on the dialog's OK: from nothing, the pointer at the brush's edge, no ring
    open(&mut r, TOOLS_PAGE);
    r.click(Hit::Toggle(ToggleId::Pref(SIZE_FROM_NOW)));
    r.click(Hit::Toggle(ToggleId::Pref(SIZE_RING)));
    assert!(r.e.prefs().more.size_from_now, "nothing until OK");
    r.click(Hit::Act(Action::DialogOk));
    r.e.set_brush_size(40.0);
    let (size, ring) = drag_size(&mut r, 30.0, 40.0);
    assert!((size - 100.0 / zoom).abs() < 0.01, "twice the way: {size}");
    assert!(!ring);
    // Cancel leaves them
    open(&mut r, TOOLS_PAGE);
    r.click(Hit::Toggle(ToggleId::Pref(SIZE_RING)));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(!r.e.prefs().more.size_ring);
}

#[test]
fn two_fingers_stop_at_the_scale_lists_ends_unless_told_not_to() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.set_prefs(Prefs { zoom_steps: vec![0.5, 1.0, 2.0], ..r.e.prefs().clone() });
    let pinch = |r: &mut Rig, scale: f32| {
        let c = r.e.view_centre();
        r.e.two_fingers(c, craftstudiopaint_engine::geom::Vec2::ZERO, scale, 0.0);
        r.e.zoom()
    };
    let c = r.e.view_centre();
    r.e.zoom_to(1.0, c);
    assert!((pinch(&mut r, 9.0) - 2.0).abs() < 1e-4);
    assert!((pinch(&mut r, 0.01) - 0.5).abs() < 1e-4);
    // a canvas already past the list's end comes back, and goes no further
    r.e.zoom_to(0.1, c);
    assert!((pinch(&mut r, 0.5) - 0.1).abs() < 1e-4);
    assert!((pinch(&mut r, 3.0) - 0.3).abs() < 1e-4);
    open(&mut r, CANVAS_PAGE);
    r.click(Hit::Toggle(ToggleId::Pref(ZOOM_LIMIT)));
    r.click(Hit::Act(Action::DialogOk));
    r.e.zoom_to(1.0, c);
    assert!((pinch(&mut r, 5.0) - 5.0).abs() < 1e-3);
}

#[test]
fn undo_steps_join_within_the_time_set_and_go_past_the_memory_allowed() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let (a, b) = (r.e.history_names().0.len(), {
        r.e.add_layer();
        r.e.add_layer();
        r.e.history_names().0.len()
    });
    assert_eq!(b, a + 2, "each its own step at first");
    open(&mut r, PERFORMANCE_PAGE);
    type_in(&mut r, FieldId::Pref(UNDO_GAP), "5000");
    type_in(&mut r, FieldId::Pref(MEMORY_SHARE), "40");
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!((r.e.prefs().more.undo_gap_ms, r.e.prefs().more.memory_share), (5000, 40));
    let layers = r.e.document().layers.len();
    r.e.add_layer();
    r.e.add_layer();
    assert_eq!(r.e.history_names().0.len(), b, "soon after the step before: one with it");
    assert!(r.e.undo());
    assert_eq!(r.e.document().layers.len(), layers - 1, "one undo takes all of it back");
    // the memory: under the share nothing goes; past it the oldest do, never the last
    r.e.set_prefs(Prefs { more: More { undo_gap_ms: 0, ..r.e.prefs().more.clone() }, ..r.e.prefs().clone() });
    for _ in 0..8 {
        r.e.add_layer();
    }
    let steps = r.e.history_names().0.len();
    r.e.mind_memory(40);
    assert_eq!(r.e.history_names().0.len(), steps);
    r.e.mind_memory(41);
    let fewer = r.e.history_names().0.len();
    assert!(fewer < steps && fewer >= steps - steps / 2, "{steps} {fewer}");
    for _ in 0..50 {
        r.e.mind_memory(90);
    }
    assert_eq!(r.e.history_names().0.len(), 1);
    // and they come back as kept
    assert_eq!(Prefs::from_json(&r.e.prefs().to_json()), *r.e.prefs());
}

#[test]
fn the_handles_are_as_large_as_chosen_drawn_and_taken() {
    use crate::ui::export_watermark::{CORNER, TURN, hit_frame};
    let mut r = Rig::new(LayoutKind::Desktop);
    assert!(r.e.fill_layer(craftstudiopaint_engine::colour::Rgba::BLACK) && r.e.transform_begin((false, false)));
    let discs = |r: &mut Rig| -> Vec<f32> {
        let shapes = r.frame().shapes;
        let handle = |s: &Shape| match s {
            Shape::Disc { r, colour, .. } if *colour & 0xFF_FFFF == 0x52A3D9 => Some(*r),
            _ => None,
        };
        shapes.iter().filter_map(handle).collect()
    };
    let middle = discs(&mut r);
    assert_eq!(middle.len(), 8);
    r.e.transform_cancel();
    open(&mut r, TOOLS_PAGE);
    let list = ChoiceId::Pref(HANDLE_SIZE);
    let shown = r.ui.dialog.as_ref().map(|d| d.choices(list));
    assert_eq!(shown, Some((vec!["Small".into(), "Medium".into(), "Large".into()], Some(1))));
    r.click(Hit::Choice(list));
    r.click(Hit::PopupItem(2));
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.e.transform_begin((false, false)));
    let large = discs(&mut r);
    assert!(large.iter().zip(&middle).all(|(a, b)| (a / b - 1.5).abs() < 1e-3), "{large:?} {middle:?}");
    // a press off the middle size's corner is on the large one's
    let f = [(0.0, 0.0), (200.0, 0.0), (200.0, 100.0), (0.0, 100.0)];
    assert_eq!(hit_frame(&f, (-9.5, -9.5), false, true, 1.0), Some(TURN));
    assert_eq!(hit_frame(&f, (-9.5, -9.5), false, true, 1.5), Some(CORNER));
    assert_eq!(r.e.handle_scale(), 1.5);
}

#[test]
fn the_straight_line_of_a_key_held_shows_as_it_is_dragged_while_asked() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let drag = |r: &mut Rig| {
        let c = r.ui.layout_frame().canvas;
        let (x, y) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
        r.t.set_keys(&mut r.e, HeldKeys { shift: true, ..HeldKeys::default() });
        r.ev(Phase::Down, x, y);
        r.ev(Phase::Move, x + 60.0, y + 20.0);
        let shown = r.e.ruler_sketch().is_some();
        let steps = r.e.history_names().0.len();
        r.ev(Phase::Up, x + 60.0, y + 20.0);
        r.t.set_keys(&mut r.e, HeldKeys::default());
        (shown, r.e.history_names().0.len() - steps)
    };
    assert_eq!(drag(&mut r), (true, 1));
    open(&mut r, TOOLS_PAGE);
    r.click(Hit::Toggle(ToggleId::Pref(LINE_PREVIEW)));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(drag(&mut r), (false, 1), "laid all the same");
}

#[test]
fn the_tools_and_file_pages_rows_are_worked_on_their_pages() {
    let mut r = Rig::new(LayoutKind::Desktop);
    open(&mut r, TOOLS_PAGE);
    r.click(Hit::Toggle(ToggleId::Pref(TAPER_ENDS)));
    r.ui.scroll.insert(ScrollId::Preferences, 1000.0);
    type_in(&mut r, FieldId::Pref(SHAPE_TIME), "1.5");
    r.click(Hit::Toggle(ToggleId::Pref(HOLD_SHAPE)));
    r.click(Hit::Act(Action::PreferencesPage(FILE_PAGE)));
    type_in(&mut r, FieldId::Pref(RECOVERY_MINUTES), "5");
    r.click(Hit::Toggle(ToggleId::Pref(RECOVERY_EACH)));
    r.ui.scroll.insert(ScrollId::Preferences, 600.0);
    r.click(Hit::Toggle(ToggleId::Pref(SAVE_PAGE_LEFT)));
    r.click(Hit::Toggle(ToggleId::Pref(PAGE_TABS)));
    r.click(Hit::Act(Action::DialogOk));
    let m = &r.e.prefs().more;
    assert_eq!((m.taper_ends, m.hold_shape, m.shape_ms), (true, false, 1500));
    assert_eq!((m.recovery, m.recovery_minutes, m.recovery_each), (true, 5, true));
    assert_eq!((m.save_page_left, m.page_tabs), (true, false));
}

/// Preferences › Touch gestures' "Let fingers use tools" works (it was a picture of a ticked box): in the
/// tablet's workspace, where the command bar has the switch too, and in Simple Mode, which has no other
/// (its Preferences are the phone's pages: the same settings, see `mobile4`).
#[test]
fn preferences_touch_gestures_turns_the_fingers_tools_off_and_on() {
    use crate::ui::dialog::TOUCH_PAGE;
    let page = |r: &mut Rig| {
        r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
        r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(TOUCH_PAGE));
        r.frame();
    };
    for mut r in [Rig::tablet(1280.0, 800.0), simple_rig()] {
        assert!(r.t.settings.finger_drawing);
        page(&mut r);
        r.click(Hit::Toggle(ToggleId::FingerTools));
        // nothing until OK
        assert!(r.t.settings.finger_drawing);
        r.click(Hit::Act(Action::DialogOk));
        assert!(!r.t.settings.finger_drawing);
        // opened again it shows unticked: Cancel leaves it, a tick and OK turns them on again
        page(&mut r);
        r.click(Hit::Toggle(ToggleId::FingerTools));
        r.click(Hit::Act(Action::DialogCancel));
        assert!(!r.t.settings.finger_drawing);
        page(&mut r);
        r.click(Hit::Toggle(ToggleId::FingerTools));
        r.click(Hit::Act(Action::DialogOk));
        assert!(r.t.settings.finger_drawing);
    }
}
