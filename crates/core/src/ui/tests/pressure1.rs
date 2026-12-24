//! Pen Pressure Settings: the window over the canvas, the curve it makes of the strokes drawn, and what
//! that curve does to a pen's strokes (and not to a mouse's or a finger's).

use super::*;
use crate::penpressure;
use crate::prefs::Prefs;
use crate::ui::pen_pressure::PressureAction as P;
use craftstudiopaint_engine::curve::Curve;

fn press(r: &mut Rig, a: P) {
    r.click(Hit::Act(Action::PenPressure(a)));
}

/// A stroke across the canvas by `kind`, pressed as `pressure` says along it (0..1).
fn stroke(r: &mut Rig, kind: PointerKind, row: f32, pressure: impl Fn(f32) -> f32) {
    let c = r.ui.canvas_rect();
    for i in 0..=30 {
        let k = i as f32 / 30.0;
        let phase = match i {
            0 => Phase::Down,
            30 => Phase::Up,
            _ => Phase::Move,
        };
        r.clock += 0.01;
        let (x, y) = (c.x + 80.0 + 400.0 * k, c.bottom() - 60.0 - row);
        let ev = PointerEvent::new(3, phase, kind, x, y, pressure(k), 0.0, r.clock);
        if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
            r.t.handle(&mut r.e, ev);
        }
    }
    r.clock += 1.0;
}

/// The picture after one stroke by `kind` with the preferences' `curve`.
fn drawn(curve: Curve, kind: PointerKind, pressure: impl Fn(f32) -> f32) -> Vec<u8> {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.set_prefs(Prefs { pen_pressure: curve, ..r.e.prefs().clone() });
    // (a pen whose size follows the pressure)
    assert!(crate::commands::run(&mut r.e, Command::Pen));
    stroke(&mut r, kind, 0.0, pressure);
    r.e.flush();
    let picture = r.e.composite();
    picture.read_rect(picture.bounds())
}

/// Pressed harder as it goes.
fn swelling(k: f32) -> f32 {
    0.1 + 0.8 * k
}

#[test]
fn the_curve_changes_a_pens_strokes_as_pressing_so_would_and_no_other_pointers() {
    let soft = Curve::new(&[(0.0, 0.0), (0.2, 0.6), (1.0, 1.0)]);
    let plain = drawn(Curve::linear(), PointerKind::Pen, swelling);
    let curved = drawn(soft.clone(), PointerKind::Pen, swelling);
    assert!(plain != curved, "the curve does nothing");
    // the very stroke of a pen pressed as the curve has it
    let by_hand = soft.clone();
    assert!(drawn(Curve::linear(), PointerKind::Pen, move |k| by_hand.eval(swelling(k))) == curved);
    // a mouse tells full pressure, a pen without pressure too: the curve's end isn't put on them
    let half = Curve::new(&[(0.0, 0.0), (1.0, 0.4)]);
    for kind in [PointerKind::Mouse, PointerKind::Touch, PointerKind::Pen] {
        assert!(drawn(half.clone(), kind, |_| 1.0) == drawn(Curve::linear(), kind, |_| 1.0), "{kind:?}");
    }
    // (a pen that does tell one gets it at full pressure)
    let full = |k: f32| if k < 0.1 { 0.9 } else { 1.0 };
    assert!(drawn(half, PointerKind::Pen, full) != drawn(Curve::linear(), PointerKind::Pen, full));
}

#[test]
fn the_window_makes_a_curve_of_the_strokes_and_done_keeps_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let file = build::menu_items(&r.ui, &r.e, 0);
    let line = file.iter().find(|i| i.label == "Pen Pressure Settings(J)...").expect("its line");
    assert!(line.enabled && line.action == Some(Action::PenPressure(P::Open)));
    r.ui.act(&mut r.e, &mut r.t, Action::PenPressure(P::Open));
    // as measured at 100 %: its size and its buttons from its corner
    let title = r.rect(Hit::PenPressureMove);
    assert_eq!((title.w, title.h), (505.0, 24.0));
    let at = |r: &mut Rig, a: P| {
        let q = r.rect(Hit::Act(Action::PenPressure(a)));
        (q.x - title.x, q.y - title.y, q.w, q.h)
    };
    assert_eq!(at(&mut r, P::Check), (353.0, 34.0, 140.0, 45.0));
    assert_eq!(at(&mut r, P::Reset), (353.0, 114.0, 140.0, 25.0));
    assert!(r.find(Hit::Act(Action::PenPressure(P::Done))).is_none());
    // nothing drawn yet: checked, the setting is as it was, and it says so
    press(&mut r, P::Check);
    assert!(r.ui.pen_pressure.as_ref().is_some_and(|p| p.untold && p.checking && p.curve().is_linear()));
    press(&mut r, P::Back);
    // the canvas draws under it, each stroke a step of its own
    assert!(!r.e.can_undo());
    let light = |k: f32| 0.25 + 0.1 * k;
    stroke(&mut r, PointerKind::Pen, 0.0, light);
    stroke(&mut r, PointerKind::Pen, 40.0, light);
    assert!(r.e.can_undo());
    press(&mut r, P::Check);
    let made = r.ui.pen_pressure.as_ref().expect("open").curve();
    assert!((made.eval(0.3) - 0.5).abs() < 0.03, "{}", made.eval(0.3));
    assert_eq!(at(&mut r, P::Stronger), (33.0, 99.0, 140.0, 25.0));
    assert_eq!(at(&mut r, P::Lighter), (183.0, 99.0, 140.0, 25.0));
    // tried at once, kept only by Done
    assert_eq!(r.t.trial.as_ref().map(|t| t.curve.clone()), Some(made.clone()));
    assert!(r.e.prefs().pen_pressure.is_linear());
    let before = r.e.setting_changes();
    press(&mut r, P::Stronger);
    assert!(r.t.trial.as_ref().expect("tried").curve.eval(0.3) > made.eval(0.3) + 0.02);
    press(&mut r, P::Lighter);
    let kept = r.ui.pen_pressure.as_ref().expect("open").curve();
    assert!((0..=20).all(|k| (kept.eval(k as f32 / 20.0) - made.eval(k as f32 / 20.0)).abs() < 1e-3));
    press(&mut r, P::Done);
    assert!(r.ui.pen_pressure.is_none() && r.t.trial.is_none());
    assert_eq!(r.e.prefs().pen_pressure, kept);
    assert_ne!(r.e.setting_changes(), before, "it isn't kept between launches");
    let back = Prefs::from_json(&r.e.prefs().to_json());
    assert_eq!(back.pen_pressure, kept);
    // opened again it starts from what is kept; Reset to default and Done put it back
    r.ui.act(&mut r.e, &mut r.t, Action::PenPressure(P::Open));
    assert_eq!(r.ui.pen_pressure.as_ref().map(|p| p.curve()), Some(kept));
    press(&mut r, P::Reset);
    press(&mut r, P::Done);
    assert!(r.e.prefs().pen_pressure.is_linear());
    assert!(r.e.prefs().to_json().get("penPressure").is_none());
}

#[test]
fn the_graph_is_dragged_by_hand_and_cancel_keeps_nothing() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::PenPressure(P::Open));
    let graph = Hit::Slider(SliderId::PenPressure);
    assert!(r.find(graph).is_none());
    press(&mut r, P::Graph);
    let g = r.rect(graph);
    assert_eq!((g.w, g.h), (202.0, 176.0));
    // strokes drawn, then the graph dragged: what the graph has is checked
    stroke(&mut r, PointerKind::Pen, 0.0, |_| 0.25);
    r.drag((g.x + g.w * 0.5, g.y + g.h * 0.5), (g.x + g.w * 0.5, g.y + g.h * 0.1));
    let points = r.ui.pen_pressure.as_ref().expect("open").points.clone();
    assert_eq!(points.len(), 3);
    assert!((points[1].0 - 0.5).abs() < 0.01 && (points[1].1 - 0.9).abs() < 0.01, "{points:?}");
    press(&mut r, P::Check);
    let p = r.ui.pen_pressure.clone().expect("open");
    assert_eq!(p.points, points);
    assert!(!p.untold && p.grab.is_none());
    // moved by its title
    let title = r.rect(Hit::PenPressureMove);
    r.drag((title.x + 60.0, title.y + 10.0), (title.x + 90.0, title.y + 50.0));
    let moved = r.rect(Hit::PenPressureMove);
    assert!((moved.x - title.x - 30.0).abs() < 1e-3 && (moved.y - title.y - 40.0).abs() < 1e-3);
    // Esc calls it off: nothing kept, the strokes as before
    assert!(r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false));
    assert!(r.ui.pen_pressure.is_none() && r.t.trial.is_none());
    assert!(r.e.prefs().pen_pressure.is_linear());
    // with nothing open Esc is nobody's again
    assert!(!r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false));
}

#[test]
fn every_layout_opens_it_and_a_narrow_screen_shows_all_of_it() {
    // the tablet's own menu, and the phone's App Settings
    let line = |items: Vec<menus::Item>| {
        let it = items.into_iter().find(|i| i.label == "Pen Pressure Settings...").expect("its line");
        assert!(it.enabled && it.action == Some(Action::PenPressure(P::Open)));
    };
    line(menus::logo_items());
    line(menus::phone_app_items());
    let phones = [(360.0, 780.0), (412.0, 915.0), (780.0, 360.0)].map(|size| (size, true));
    for ((w, h), phone) in phones.into_iter().chain([((780.0, 360.0), false), ((1280.0, 800.0), false)]) {
        let mut r = Rig::tablet(w, h);
        if phone {
            r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
        }
        assert_eq!(r.ui.mobile_shown(), phone);
        r.ui.act(&mut r.e, &mut r.t, Action::PenPressure(P::Open));
        // (a phone's hits are in units larger than the pixels it is pressed by)
        let tap = |r: &mut Rig, a: P| {
            r.frame();
            let [x, y, w, h] = r.ui.hit_pixels(Hit::Act(Action::PenPressure(a))).expect("it shows");
            assert!(r.click_at(x + w / 2.0, y + h / 2.0));
        };
        tap(&mut r, P::Graph);
        tap(&mut r, P::Check);
        let area = r.ui.area;
        for hit in [P::Done, P::Back, P::Cancel, P::Stronger, P::Lighter, P::Graph]
            .map(|a| Hit::Act(Action::PenPressure(a)))
            .into_iter()
            .chain([Hit::Slider(SliderId::PenPressure)])
        {
            let q = r.rect(hit);
            let whole = q.x >= area.x && q.y >= area.y && q.right() <= area.right() && q.bottom() <= area.bottom();
            assert!(whole, "{w} x {h}, phone {phone}: {hit:?} at {q:?} in {area:?}");
        }
        let back = r.rect(Hit::Act(Action::PenPressure(P::Back)));
        let words = build::text_width("Back to previous screen", layout::TEXT);
        assert!(w > h || words + 4.0 <= back.w, "{w} x {h}: {words} of words in {back:?}");
        // Stronger at the left on every one, as measured
        let [stronger, lighter] = [P::Stronger, P::Lighter].map(|a| r.rect(Hit::Act(Action::PenPressure(a))));
        assert!(stronger.right() < lighter.x && stronger.y == lighter.y, "{w} x {h}: {stronger:?}, {lighter:?}");
        // the graph takes a press on every one
        let [x, y, w, h] = r.ui.hit_pixels(Hit::Slider(SliderId::PenPressure)).expect("the graph");
        assert!(r.click_at(x + w * 0.5, y + h * 0.1));
        assert_eq!(r.ui.pen_pressure.as_ref().map(|p| p.points.len()), Some(3));
        tap(&mut r, P::Cancel);
        assert!(r.ui.pen_pressure.is_none());
    }
    assert_eq!(penpressure::said(&Curve::linear()), "straight");
}
