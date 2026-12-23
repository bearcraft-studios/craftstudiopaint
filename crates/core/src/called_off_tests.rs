//! A touch the system calls off, as Android tells it: one finger at the screen's corner for all that was
//! down. The numbers are those the Android app gives: the device's times 256 and the pointer's.

use std::sync::Arc;

use craftstudiopaint_engine::geom::Vec2;

use crate::touch::{Phase, PointerKind};
use crate::ui::layout::LayoutKind;
use crate::{CALLED_OFF, PointerSample, Session};

const PEN: u64 = 5 << 8;
const HAND: u64 = 3 << 8;

fn tablet() -> Arc<Session> {
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.set_viewport(2560.0, 1600.0, 2.0, 0.0, 0.0, 0.0, 0.0);
    s.with_editor(|e| e.select_tool_named("Pen"));
    let _ = s.ui_frame();
    s
}

fn sample(id: u64, phase: Phase, at: Vec2) -> PointerSample {
    let kind = if id == PEN { PointerKind::Pen } else { PointerKind::Touch };
    let (x, y) = (at.x, at.y);
    PointerSample { id, phase, kind, x, y, pressure: 0.6, radius: 4.0, tilt: f32::NAN, azimuth: f32::NAN, age: 0.0 }
}

/// The canvas's middle on the screen, `x`, `y` pixels aside.
fn at(s: &Session, x: f32, y: f32) -> Vec2 {
    let (w, h) = s.with_editor(|e| e.canvas_size());
    s.with_editor(|e| e.to_screen().apply(Vec2::new(w as f32 / 2.0, h as f32 / 2.0))) + Vec2::new(x, y)
}

/// How many steps there are to undo.
fn steps(s: &Session) -> u32 {
    s.with_editor(|e| {
        let mut n = 0;
        while e.can_undo() {
            e.undo();
            n += 1;
        }
        (0..n).for_each(|_| _ = e.redo());
        n
    })
}

fn down(s: &Session, id: u64) -> bool {
    s.look(|st| st.touches.owns(id))
}

#[test]
fn a_touch_called_off_leaves_no_finger_down() {
    let s = tablet();
    let zoom = |s: &Session| {
        let to = s.with_editor(|e| e.to_screen());
        to.apply(Vec2::new(100.0, 0.0)).distance(to.apply(Vec2::ZERO))
    };
    for (id, x) in [(HAND, -100.0), (HAND + 1, 100.0), (HAND + 2, 200.0)] {
        s.pointer_report(vec![sample(id, Phase::Down, at(&s, x, 0.0))]);
    }
    s.touch_called_off();
    for id in 0..3 {
        assert!(!down(&s, HAND + id), "finger {id}");
    }
    assert!(!s.look(|st| st.touches.moving_canvas()));
    // so the next finger is the only one: moving it zooms nothing
    let was = zoom(&s);
    s.pointer_report(vec![sample(HAND + 1, Phase::Down, at(&s, 50.0, 0.0))]);
    s.pointer_report(vec![sample(HAND + 1, Phase::Move, at(&s, 400.0, 0.0))]);
    assert_eq!(zoom(&s), was);
    s.pointer_report(vec![sample(HAND + 1, Phase::Up, at(&s, 400.0, 0.0))]);
}

#[test]
fn a_palm_coming_down_beside_the_pen_neither_ends_nor_cuts_its_stroke() {
    let s = tablet();
    s.pointer_report(vec![sample(PEN, Phase::Down, at(&s, -200.0, 0.0))]);
    s.pointer_report(vec![sample(PEN, Phase::Move, at(&s, -150.0, 0.0))]);
    // each time the other device tells of itself the system calls off what was down
    for k in 0..6 {
        s.touch_called_off();
        let phase = if k == 0 { Phase::Down } else { Phase::Move };
        s.pointer_report(vec![sample(HAND, phase, at(&s, 0.0, 300.0))]);
        s.touch_called_off();
        assert!(s.with_editor(|e| e.stroking()), "after {k}");
        s.pointer_report(vec![sample(PEN, Phase::Move, at(&s, -100.0 + 50.0 * k as f32, 0.0))]);
    }
    s.pointer_report(vec![sample(PEN, Phase::Up, at(&s, 160.0, 0.0))]);
    assert!(!s.with_editor(|e| e.stroking()));
    assert_eq!(steps(&s), 1, "one stroke");
    assert!(s.look(|st| st.called_off.is_none() && st.pens.is_empty()));
}

#[test]
fn a_pen_that_tells_nothing_more_once_called_off_keeps_its_stroke() {
    let s = tablet();
    s.pointer_report(vec![sample(PEN, Phase::Down, at(&s, -200.0, 0.0))]);
    s.pointer_report(vec![sample(PEN, Phase::Move, at(&s, 100.0, 0.0))]);
    s.touch_called_off();
    let now = s.look(|st| st.called_off).unwrap();
    assert!(s.with_editor(|e| e.stroking()));
    let wake = s.ui_wake_after();
    assert!(wake > 0.0 && wake <= CALLED_OFF, "the app looks again by itself: {wake}");
    s.with(|st| st.fingers_held(now + CALLED_OFF / 2.0));
    assert!(s.with_editor(|e| e.stroking()));
    s.with(|st| st.fingers_held(now + CALLED_OFF + 0.001));
    assert!(!s.with_editor(|e| e.stroking()) && !down(&s, PEN));
    assert_eq!(steps(&s), 1, "kept");
    // the next stroke is its own
    s.pointer_report(vec![sample(PEN, Phase::Down, at(&s, -200.0, 50.0))]);
    s.pointer_report(vec![sample(PEN, Phase::Move, at(&s, 100.0, 50.0))]);
    s.pointer_report(vec![sample(PEN, Phase::Up, at(&s, 100.0, 50.0))]);
    assert_eq!(steps(&s), 2);
}
