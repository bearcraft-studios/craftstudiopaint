//! Fingers, palms, the pen and the mouse down together, on the interface and the canvas: sequences of
//! events replayed through the session, as the apps send them.

use super::*;
use crate::{LayoutKind, Session};
use Phase::{Cancel, Down, Move, Up};
use PointerKind::{Mouse, Pen, Touch};

type At = (f32, f32);
/// One pointer's part: what it is, which, what it does and where.
type Part = (PointerKind, u64, Phase, At);

/// A session and its events, 10 ms apart; the interface is read after each, as the apps do.
struct Replay {
    s: std::sync::Arc<Session>,
    /// Well past the session's own clock, so that only the events' times count.
    time: f64,
    /// The middle of the canvas, on the screen.
    mid: At,
}

impl Replay {
    fn tablet() -> Replay {
        let s = Session::for_app(LayoutKind::Tablet, false);
        s.set_viewport(1280.0, 800.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        let f = s.ui_frame();
        let mid = (f.canvas_x + f.canvas_w / 2.0, f.canvas_y + f.canvas_h / 2.0);
        Replay { s, time: 1000.0, mid }
    }

    /// The canvas's middle, moved.
    fn on(&self, dx: f32, dy: f32) -> At {
        (self.mid.0 + dx, self.mid.1 + dy)
    }

    /// A place on the interface where a press holds something and changes nothing.
    fn palette(&self) -> At {
        self.s.with_ui(|ui, _, _| {
            let middle = |r: &R| (r.x + r.w / 2.0, r.y + r.h / 2.0);
            let plain = |at: At| {
                let over = draw::Out::hit_at(&ui.hits, at.0, at.1).map(|h| h.1);
                matches!(over, Some(Hit::Block | Hit::Scroll(_)))
            };
            ui.hits.iter().map(|(r, _)| middle(r)).find(|at| plain(*at)).expect("a palette's ground")
        })
    }

    fn send(&mut self, (kind, id, phase, at): Part, pressure: f32, radius: f32) {
        self.time += 0.01;
        self.s.pointer(PointerEvent::new(id, phase, kind, at.0, at.1, pressure, radius, self.time));
        self.s.ui_revision();
    }

    fn play(&mut self, parts: &[Part]) {
        for part in parts {
            self.send(*part, 1.0, 0.0);
        }
    }

    /// A line across the canvas's middle, `dy` below it.
    fn line(&mut self, kind: PointerKind, id: u64, dy: f32) {
        let (a, b, c) = (self.on(-60.0, dy), self.on(0.0, dy), self.on(60.0, dy));
        self.play(&[(kind, id, Down, a), (kind, id, Move, b), (kind, id, Move, c), (kind, id, Up, c)]);
    }

    fn steps(&self) -> usize {
        self.s.with_editor(|e| e.history_done())
    }

    /// The opacity (0..255) of each canvas pixel painted within 6 screen pixels of `at`.
    fn painted(&self, at: At) -> Vec<u8> {
        self.s.with_editor(|e| {
            e.flush();
            let c = |dx, dy| e.screen_to_canvas(Vec2::new(at.0 + dx, at.1 + dy)).expect("on the canvas");
            let (a, b) = (c(-6.0, -6.0), c(6.0, 6.0));
            let most = |x, y| e.document().layers.iter().map(|l| l.pixels.pixel(x, y)[3]).max().unwrap_or(0);
            let row = |y| (a.x as u32..b.x as u32).map(move |x| most(x, y));
            (a.y as u32..b.y as u32).flat_map(row).filter(|v| *v > 0).collect()
        })
    }

    /// Painted canvas pixels within 6 screen pixels of `at`.
    fn ink(&self, at: At) -> usize {
        self.painted(at).len()
    }
}

#[test]
fn the_pen_and_a_finger_draw_while_a_thumb_rests_on_a_palette() {
    for kind in [Pen, Touch] {
        let mut r = Replay::tablet();
        let palette = r.palette();
        r.play(&[(Touch, 1, Down, palette)]);
        r.line(kind, 2, 0.0);
        assert_eq!(r.steps(), 1, "{kind:?}");
        assert!(r.ink(r.on(0.0, 0.0)) > 0, "{kind:?}");
        r.play(&[(Touch, 1, Up, palette)]);
        r.line(kind, 1, 40.0);
        assert_eq!(r.steps(), 2, "{kind:?}");
    }
}

#[test]
fn a_stroke_lifted_while_another_finger_is_on_a_palette_is_not_joined_to_the_next() {
    let mut r = Replay::tablet();
    let palette = r.palette();
    let (a, b) = (r.on(-100.0, -60.0), r.on(-60.0, -60.0));
    r.play(&[(Touch, 1, Down, a), (Touch, 1, Move, b), (Touch, 2, Down, palette), (Touch, 1, Up, b)]);
    r.play(&[(Touch, 2, Up, palette)]);
    assert_eq!(r.steps(), 1);
    let (c, d) = (r.on(60.0, 60.0), r.on(100.0, 60.0));
    r.play(&[(Touch, 1, Down, c), (Touch, 1, Move, d), (Touch, 1, Up, d)]);
    assert_eq!(r.steps(), 2);
    assert!(r.ink(r.on(80.0, 60.0)) > 0);
    assert_eq!(r.ink(r.on(0.0, 0.0)), 0, "a line from the first stroke to the second");
}

#[test]
fn a_pinch_with_a_third_finger_on_a_palette_leaves_no_ghost_finger() {
    let mut r = Replay::tablet();
    let palette = r.palette();
    let (a, b) = (r.on(-50.0, 0.0), r.on(50.0, 0.0));
    let (c, d) = (r.on(-90.0, 0.0), r.on(90.0, 0.0));
    r.play(&[(Touch, 0, Down, a), (Touch, 1, Down, b), (Touch, 0, Move, c), (Touch, 1, Move, d)]);
    r.play(&[(Touch, 2, Down, palette), (Touch, 0, Up, c), (Touch, 1, Up, d), (Touch, 2, Up, palette)]);
    assert_eq!(r.steps(), 0);
    let was = r.s.view_map();
    r.line(Touch, 0, 0.0);
    assert_eq!(r.steps(), 1);
    assert_eq!(r.s.view_map(), was, "one finger draws, it doesn't move the canvas");
}

#[test]
fn palms_beside_the_pen_neither_undo_its_stroke_nor_move_the_canvas() {
    // the hand's two contacts land after the pen, before it, or one each way
    for before in 0..=2_usize {
        let mut r = Replay::tablet();
        r.line(Pen, 9, -80.0);
        r.time += 1.0;
        let was = r.s.view_map();
        let palms = [(Touch, 3, Down, r.on(120.0, 100.0)), (Touch, 4, Down, r.on(170.0, 120.0))];
        r.play(&palms[..before]);
        r.play(&[(Pen, 9, Down, r.on(-60.0, 0.0)), (Pen, 9, Move, r.on(-20.0, 0.0))]);
        r.play(&palms[before..]);
        let slid = (Touch, 4, r.on(230.0, 160.0));
        r.play(&[(slid.0, slid.1, Move, slid.2), (Pen, 9, Move, r.on(0.0, 0.0))]);
        r.play(&[(Touch, 3, Up, r.on(120.0, 100.0)), (slid.0, slid.1, Up, slid.2)]);
        // and a quick tap of both
        r.play(&[(Touch, 3, Down, r.on(120.0, 100.0)), (Touch, 4, Down, r.on(170.0, 120.0))]);
        r.play(&[(Touch, 3, Up, r.on(120.0, 100.0)), (Touch, 4, Up, r.on(170.0, 120.0))]);
        r.play(&[(Pen, 9, Move, r.on(60.0, 0.0)), (Pen, 9, Up, r.on(60.0, 0.0))]);
        // the hand set down once more as the pen lifts
        r.play(&[(Touch, 3, Down, r.on(120.0, 100.0)), (Touch, 4, Down, r.on(170.0, 120.0))]);
        r.play(&[(Touch, 3, Up, r.on(120.0, 100.0)), (Touch, 4, Up, r.on(170.0, 120.0))]);
        assert_eq!(r.steps(), 2, "{before} before");
        assert!(r.ink(r.on(40.0, 0.0)) > 0, "{before} before: the rest of the stroke");
        assert_eq!(r.s.view_map(), was, "{before} before");
        // a moment later two fingers undo as ever
        r.time += 0.3;
        r.play(&[(Touch, 3, Down, r.on(0.0, 0.0)), (Touch, 4, Down, r.on(50.0, 0.0))]);
        r.play(&[(Touch, 3, Up, r.on(0.0, 0.0)), (Touch, 4, Up, r.on(50.0, 0.0))]);
        assert_eq!(r.steps(), 1, "{before} before");
    }
}

#[test]
fn palms_on_the_canvas_while_the_pen_is_on_a_palette_undo_nothing() {
    let mut r = Replay::tablet();
    let palette = r.palette();
    r.line(Pen, 9, 0.0);
    r.time += 1.0;
    let (a, b) = (r.on(120.0, 100.0), r.on(170.0, 120.0));
    r.play(&[(Pen, 9, Down, palette), (Touch, 3, Down, a), (Touch, 4, Down, b)]);
    r.play(&[(Touch, 3, Up, a), (Touch, 4, Up, b), (Pen, 9, Up, palette)]);
    assert_eq!(r.steps(), 1);
}

#[test]
fn a_finger_the_system_calls_off_makes_no_tap() {
    let mut r = Replay::tablet();
    r.line(Pen, 9, 0.0);
    r.time += 1.0;
    let (a, b) = (r.on(120.0, 100.0), r.on(170.0, 120.0));
    r.play(&[(Touch, 3, Down, a), (Touch, 4, Down, b), (Touch, 3, Cancel, a), (Touch, 4, Up, b)]);
    assert_eq!(r.steps(), 1);
}

#[test]
fn a_palm_presses_nothing_on_the_interface() {
    let mut r = Replay::tablet();
    let palette = r.palette();
    r.send((Touch, 1, Down, palette), 1.0, crate::touch::PALM_RADIUS + 5.0);
    assert!(!r.s.with_ui(|ui, _, _| ui.pressed()));
    r.send((Touch, 1, Up, palette), 1.0, crate::touch::PALM_RADIUS + 5.0);
    // the pen takes a palette over from a thumb resting there
    r.play(&[(Touch, 1, Down, palette), (Pen, 9, Down, palette)]);
    assert!(r.s.with_ui(|ui, _, _| ui.press.is_some_and(|p| p.id == 9)));
    r.play(&[(Touch, 1, Up, palette), (Pen, 9, Up, palette)]);
    assert!(!r.s.with_ui(|ui, _, _| ui.pressed()));
}

#[test]
fn where_fingers_dont_draw_a_palm_that_slid_doesnt_take_the_pen_for_the_hand() {
    let mut r = Replay::tablet();
    r.s.set_gesture_settings(crate::GestureSettings { finger_drawing: false, ..r.s.gesture_settings() });
    r.play(&[(Touch, 3, Down, r.on(120.0, 100.0)), (Touch, 3, Move, r.on(150.0, 100.0))]);
    let was = r.s.view_map();
    r.line(Pen, 9, 0.0);
    assert_eq!(r.steps(), 1);
    assert_eq!(r.s.view_map(), was);
}

#[test]
fn a_pointer_whose_lift_never_came_keeps_its_stroke_and_starts_afresh() {
    let mut r = Replay::tablet();
    // the same finger lands again with no lift between
    r.play(&[(Touch, 1, Down, r.on(-100.0, -60.0)), (Touch, 1, Move, r.on(-60.0, -60.0))]);
    r.play(&[(Touch, 1, Down, r.on(60.0, 60.0)), (Touch, 1, Move, r.on(100.0, 60.0))]);
    r.play(&[(Touch, 1, Up, r.on(100.0, 60.0))]);
    assert_eq!(r.steps(), 2);
    assert_eq!(r.ink(r.on(0.0, 0.0)), 0);
    // the window lost the focus with the mouse down
    r.play(&[(Mouse, 0, Down, r.on(-60.0, 20.0)), (Mouse, 0, Move, r.on(0.0, 20.0))]);
    r.s.pointer_lost(0);
    assert_eq!(r.steps(), 3);
    assert!(r.ink(r.on(-30.0, 20.0)) > 0);
    let palette = r.palette();
    r.play(&[(Mouse, 0, Down, palette)]);
    r.s.pointer_lost(0);
    assert!(!r.s.with_ui(|ui, _, _| ui.pressed()));
}

#[test]
fn a_pen_lifting_with_no_pressure_leaves_no_blot() {
    let ends = |last: f32, x: f32| {
        let mut r = Replay::tablet();
        // a pen whose size follows the pressure (a pencil's grain leaves a few specks at any)
        assert!(r.s.with_editor(|e| e.select_tool_named("Pen")));
        r.send((Pen, 9, Down, r.on(-60.0, 0.0)), 0.3, 0.0);
        r.send((Pen, 9, Move, r.on(0.0, 0.0)), 0.3, 0.0);
        r.send((Pen, 9, Move, r.on(50.0, 0.0)), 0.1, 0.0);
        r.send((Pen, 9, Up, r.on(60.0, 0.0)), last, 0.0);
        // (added up: the thinnest line touches as many pixels as one twice as wide)
        r.painted(r.on(x, 0.0)).iter().map(|v| f32::from(*v) / 255.0).sum::<f32>()
    };
    // the line reaches the pen's last point, the thinner the lighter it lifted: 2.9 and 25 pixels' ink; with
    // no pressure left it ends where the mean pressure does, short of a sample that had none
    let (none, light, full) = (ends(0.0, 60.0), ends(0.1, 60.0), ends(1.0, 60.0));
    assert!(none <= light && light > 0.0 && light * 2.0 < full, "{none} {light} {full}");
    let before = ends(0.0, 40.0);
    assert!(before > 0.0, "{before}");
}

#[test]
fn a_ruler_called_off_stays_where_it_was_dragged() {
    let mut r = Replay::tablet();
    r.s.with_ui(|_, _, t| t.mode = ToolMode::Ruler(0));
    r.play(&[(Mouse, 0, Down, r.on(-60.0, 0.0)), (Mouse, 0, Move, r.on(60.0, 0.0)), (Mouse, 0, Cancel, (0.0, 0.0))]);
    let end = r.s.with_editor(|e| e.screen_to_canvas(Vec2::new(r.mid.0 + 60.0, r.mid.1)).unwrap());
    let rulers: Vec<_> = r.s.with_editor(|e| e.document().layers.iter().flat_map(|l| l.rulers.clone()).collect());
    let Some(craftstudiopaint_engine::rulers::Ruler::Line { b, .. }) = rulers.first() else { panic!("{rulers:?}") };
    assert!(b.distance(end) < 1.0, "{b:?} {end:?}");
}

#[test]
fn ctrl_q_on_a_tablets_keyboard_asks_for_no_quit() {
    let quits = |desktop: bool| {
        let s = Session::for_app(LayoutKind::Tablet, desktop);
        s.set_viewport(1280.0, 800.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        s.key("Q".to_owned(), true, false, false);
        s.take_requests().iter().any(|r| matches!(r, UiRequest::Quit))
    };
    assert!(quits(true) && !quits(false));
}
