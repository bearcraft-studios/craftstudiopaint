//! Fingers on the canvas and on the interface, in both layouts.

use super::*;

/// One finger event at screen point (x, y), `t` seconds into the session, as the session hands it on.
fn finger(r: &mut Rig, phase: Phase, (x, y): (f32, f32), t: f64) {
    let ev = PointerEvent::new(7, phase, PointerKind::Touch, x, y, 1.0, 0.0, t);
    if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
        r.t.handle(&mut r.e, ev);
    }
}

#[test]
fn a_finger_held_on_the_canvas_picks_its_colour_in_every_layout_and_one_held_on_a_palette_never_does() {
    let on_a_tablet = |kind: LayoutKind| {
        let mut r = Rig::tablet(1280.0, 800.0);
        r.ui.act(&mut r.e, &mut r.t, Action::Layout(kind));
        r
    };
    let rigs = [
        on_a_tablet(LayoutKind::Tablet),
        on_a_tablet(LayoutKind::Desktop),
        Rig::new(LayoutKind::Tablet),
        Rig::new(LayoutKind::Desktop),
    ];
    for (k, mut r) in rigs.into_iter().enumerate() {
        // black in hand, the white paper under the finger
        r.frame();
        assert_eq!(r.e.colour().rgb_hex(), 0);
        let done = r.e.history_done();
        let c = r.e.view_centre();
        finger(&mut r, Phase::Down, (c.x, c.y), 1.0);
        assert!(!r.t.hold(&mut r.e, 1.4), "rig {k}");
        assert!(r.t.hold(&mut r.e, 1.5), "rig {k}");
        finger(&mut r, Phase::Up, (c.x, c.y), 1.7);
        assert_eq!((r.e.colour().rgb_hex(), r.e.history_done()), (0xFF_FFFF, done), "rig {k}");
        // on the tool palette: the canvas has no finger to hold
        r.e.set_colour(Rgba::BLACK);
        let button = r.find(Hit::Tool(4)).expect("the eraser's button");
        finger(&mut r, Phase::Down, button, 3.0);
        assert!(r.t.hold_in(3.0).is_none() && !r.t.hold(&mut r.e, 4.0), "rig {k}");
        finger(&mut r, Phase::Up, button, 4.1);
        assert_eq!(r.e.colour().rgb_hex(), 0, "rig {k}");
    }
}
