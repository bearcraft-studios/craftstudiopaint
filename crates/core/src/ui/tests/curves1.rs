//! The curves' points edited by the mouse, the pen and a finger, in every window that has a curve.

use super::super::adjust::{AdjustKind, CURVE, MIX_GRAPH};
use super::super::mobile;
use super::*;
use craftstudiopaint_engine::dynamics::{PRESSURE, TILT, VELOCITY};
use craftstudiopaint_engine::subtool::item::SIZE;

const KINDS: [PointerKind; 3] = [PointerKind::Touch, PointerKind::Pen, PointerKind::Mouse];

/// Nine points close together, as shared brushes have them.
const CLOSE: [(f32, f32); 9] = [
    (0.0, 0.0),
    (0.05, 0.25),
    (0.2, 0.27),
    (0.25, 0.44),
    (0.45, 0.48),
    (0.47, 0.65),
    (0.7, 0.75),
    (0.75, 0.93),
    (1.0, 1.0),
];

/// A small screen upright, too low for the window: its list scrolls.
fn phone() -> Rig {
    let (w, h, px) = (338.0, 400.0, 2.1333);
    let mut r = Rig {
        e: Editor::new(Document::new(240, 400, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    r.ui.set_window(&mut r.e, w * px, h * px, px / mobile::UNIT_DP, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.frame();
    r
}

fn send(r: &mut Rig, kind: PointerKind, phase: Phase, (x, y): (f32, f32)) {
    r.clock += 0.01;
    let d = r.ui.density;
    let ev = PointerEvent::new(5, phase, kind, x * d, y * d, 1.0, 0.0, r.clock);
    assert!(r.ui.pointer(&mut r.e, &mut r.t, &ev), "{kind:?} {phase:?} at {x} {y} isn't the interface's");
    r.frame();
}

/// Presses at `from` and drags to `to`, units.
fn drag(r: &mut Rig, kind: PointerKind, from: (f32, f32), to: (f32, f32)) {
    r.frame();
    send(r, kind, Phase::Down, from);
    for k in 1..=10 {
        let t = k as f32 / 10.0;
        send(r, kind, Phase::Move, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    send(r, kind, Phase::Up, to);
    r.clock += 1.0;
    r.ui.set_clock(r.clock);
}

/// The size's dynamics open, pressure, tilt and velocity on, each curve the close points.
fn dynamics(mut r: Rig) -> Rig {
    r.e.select_tool_named("Pen");
    let f = &mut r.e.tools_mut().settings_mut().size_effector;
    f.available |= PRESSURE | TILT | VELOCITY;
    f.on |= PRESSURE | TILT | VELOCITY;
    r.ui.dynamics = Some(SIZE);
    for input in [PRESSURE, TILT, VELOCITY] {
        assert!(crate::detail::set_dynamics_curve(&mut r.e, SIZE, input, &CLOSE));
    }
    r.frame();
    r
}

fn points(r: &Rig, input: u32) -> Vec<(f32, f32)> {
    r.e.settings().size_effector.curve(input).points().to_vec()
}

/// The whole graph of `s`, and where (`x`, `y`) of it (0..1 across and up) stands.
fn graph(r: &mut Rig, s: SliderId) -> R {
    r.frame();
    r.ui.graph_of(s).expect("the graph")
}

fn on(g: R, (x, y): (f32, f32)) -> (f32, f32) {
    (g.x + g.w * x, g.bottom() - g.h * y)
}

fn close_to(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.02 && (a.1 - b.1).abs() < 0.02
}

#[test]
fn a_settings_dynamics_curves_are_edited_by_mouse_pen_and_finger() {
    let rigs: [fn() -> Rig; 3] = [|| Rig::new(LayoutKind::Desktop), || Rig::tablet(1280.0, 800.0), phone];
    for (which, rig) in rigs.into_iter().enumerate() {
        for kind in KINDS {
            for (k, input) in [PRESSURE, TILT, VELOCITY].into_iter().enumerate() {
                let what = format!("rig {which}, {kind:?}, curve {k}");
                let mut r = dynamics(rig());
                if which == 2 {
                    r.ui.scroll_to(ScrollId::Dynamics, [0.0, 1000.0, 1000.0][k]);
                }
                let s = SliderId::DynCurve(SIZE, input);
                let g = graph(&mut r, s);
                // the point under the press moves, up and across, the others stay
                drag(&mut r, kind, on(g, CLOSE[4]), on(g, (0.4, 0.3)));
                let now = points(&r, input);
                assert_eq!(now.len(), 9, "{what}: {now:?}");
                assert!(close_to(now[4], (0.4, 0.3)), "{what}: {now:?}");
                assert!((0..9).filter(|i| *i != 4).all(|i| now[i] == CLOSE[i]), "{what}: {now:?}");
                // an end, from outside the graph's side: up and down only
                let g = graph(&mut r, s);
                let (x, y) = on(g, (0.0, 0.0));
                drag(&mut r, kind, (x - 5.0, y + 4.0), on(g, (0.2, 0.15)));
                let now = points(&r, input);
                assert!(now.len() == 9 && now[0].0 == 0.0 && close_to(now[0], (0.0, 0.15)), "{what}: {now:?}");
                // a press on a free place adds a point, which goes on with the pointer (across: a
                // finger up and down there scrolls the small screen's list)
                drag(&mut r, kind, on(g, (0.6, 0.15)), on(g, (0.52, 0.16)));
                let now = points(&r, input);
                assert!(now.len() == 10 && close_to(now[6], (0.52, 0.16)), "{what}: {now:?}");
                // pulled well off the graph it goes
                drag(&mut r, kind, on(g, now[6]), (on(g, now[6]).0, g.bottom() + 58.0));
                assert_eq!(points(&r, input).len(), 9, "{what}");
                // the other curves were never touched
                for other in [PRESSURE, TILT, VELOCITY] {
                    assert!(other == input || points(&r, other) == CLOSE, "{what}");
                }
                assert_eq!(r.ui.dynamics, Some(SIZE), "{what}: the window closed");
            }
        }
    }
}

#[test]
fn a_dynamics_curve_takes_sixteen_points() {
    let mut r = dynamics(Rig::new(LayoutKind::Desktop));
    crate::detail::set_dynamics_curve(&mut r.e, SIZE, PRESSURE, &[(0.0, 0.0), (1.0, 1.0)]);
    let s = SliderId::DynCurve(SIZE, PRESSURE);
    let g = graph(&mut r, s);
    for i in 0..20 {
        let at = on(g, (0.04 + 0.046 * i as f32, if i % 2 == 0 { 0.2 } else { 0.8 }));
        drag(&mut r, PointerKind::Pen, at, at);
    }
    assert_eq!(points(&r, PRESSURE).len(), 16);
}

#[test]
fn a_finger_beside_a_curves_points_scrolls_the_small_screens_list() {
    let mut r = dynamics(phone());
    let g = graph(&mut r, SliderId::DynCurve(SIZE, PRESSURE));
    let (content, view) = r.ui.extents[&ScrollId::Dynamics];
    assert!(content > view, "it all fits: {content} in {view}");
    let was = r.ui.scroll.get(&ScrollId::Dynamics).copied().unwrap_or(0.0);
    let from = on(g, (0.9, 0.3));
    drag(&mut r, PointerKind::Touch, from, (from.0, from.1 - 40.0));
    assert_eq!(points(&r, PRESSURE), CLOSE);
    assert!(r.ui.scroll.get(&ScrollId::Dynamics).copied().unwrap_or(0.0) > was + 20.0);
}

#[test]
fn a_press_called_off_lets_go_of_its_point() {
    let mut r = dynamics(Rig::new(LayoutKind::Desktop));
    let g = graph(&mut r, SliderId::DynCurve(SIZE, PRESSURE));
    send(&mut r, PointerKind::Touch, Phase::Down, on(g, CLOSE[2]));
    r.ui.pointer_lost(&mut r.e, &mut r.t, 5);
    r.frame();
    drag(&mut r, PointerKind::Pen, on(g, CLOSE[6]), on(g, (0.65, 0.7)));
    let now = points(&r, PRESSURE);
    assert_eq!(now[2], CLOSE[2]);
    assert!(close_to(now[6], (0.65, 0.7)), "{now:?}");
}

#[test]
fn the_other_curves_points_are_taken_moved_and_pulled_off_the_same_way() {
    for kind in KINDS {
        // the tone curve
        let mut r = Rig::new(LayoutKind::Desktop);
        r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::ToneCurve));
        let tone = |r: &Rig| match r.ui.dialog.as_ref() {
            Some(Dialog::Adjust(a)) => a.curves[0].points.iter().map(|p| (p.0 / 255.0, p.1 / 255.0)).collect(),
            _ => Vec::new(),
        };
        edited(&mut r, kind, SliderId::Adjust(CURVE), &tone);
        // the gradient map's mixing rate curve
        let mut r = Rig::new(LayoutKind::Desktop);
        r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::GradientMap));
        if let Some(Dialog::Adjust(a)) = r.ui.dialog.as_mut() {
            a.node = 0;
            a.toggle_mix_curve();
            a.map.curves[0] = Some(craftstudiopaint_engine::curve::Curve::linear());
        }
        let mixed = |r: &Rig| match r.ui.dialog.as_ref() {
            Some(Dialog::Adjust(a)) => a.mix_curve().map_or(Vec::new(), <[(f32, f32)]>::to_vec),
            _ => Vec::new(),
        };
        edited(&mut r, kind, SliderId::Adjust(MIX_GRAPH), &mixed);
        // the pen pressure's
        let mut r = Rig::new(LayoutKind::Desktop);
        use super::super::pen_pressure::PressureAction as P;
        r.ui.act(&mut r.e, &mut r.t, Action::PenPressure(P::Open));
        r.ui.act(&mut r.e, &mut r.t, Action::PenPressure(P::Graph));
        let pressure = |r: &Rig| r.ui.pen_pressure.as_ref().map_or(Vec::new(), |p| p.points.clone());
        edited(&mut r, kind, SliderId::PenPressure, &pressure);
    }
}

/// A straight line's graph `s`: points added beside each other, the second moved, then pulled off.
fn edited(r: &mut Rig, kind: PointerKind, s: SliderId, points: &dyn Fn(&Rig) -> Vec<(f32, f32)>) {
    let what = format!("{kind:?} {s:?}");
    let g = graph(r, s);
    assert_eq!(points(r).len(), 2, "{what}");
    // (the second a finger's reach and a little from the first)
    let (a, b) = ((0.4, 0.5), (0.4 + 20.0 / g.w, 0.5));
    for p in [a, b] {
        drag(r, kind, on(g, p), on(g, p));
    }
    assert_eq!(points(r).len(), 4, "{what}: {:?}", points(r));
    // between them, nearer the second: that one moves
    let from = (0.4 + 12.0 / g.w, 0.5);
    drag(r, kind, on(g, from), on(g, (0.6, 0.8)));
    let now = points(r);
    assert!(now.len() == 4 && close_to(now[1], a) && close_to(now[2], (0.6, 0.8)), "{what}: {now:?}");
    let at = on(g, now[2]);
    drag(r, kind, at, (at.0, g.y - 58.0));
    let now = points(r);
    assert!(now.len() == 3 && close_to(now[1], a), "{what}: {now:?}");
}
