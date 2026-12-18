//! The phone layout's dialogs: each the tablet's, drawn smaller until it fits the screen over the
//! phone's ground, the canvas staying where it was, presses and the typing field following it, the
//! edge keyboard keeping its size.

use super::*;

const PHONE: (f32, f32, f32) = (1080.0, 2156.0, 2.056);

fn phone() -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(1080, 2340, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    let (w, h, d) = PHONE;
    r.ui.set_window(&mut r.e, w, h, d, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.frame();
    r
}

fn px_of(r: &mut Rig, hit: Hit) -> [f32; 4] {
    r.frame();
    r.ui.hit_pixels(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown"))
}

fn tap(r: &mut Rig, hit: Hit) {
    let [x, y, w, h] = px_of(r, hit);
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    for phase in [Phase::Down, Phase::Up] {
        r.clock += 0.05;
        let ev = PointerEvent::new(4, phase, PointerKind::Touch, x, y, 1.0, 0.0, r.clock);
        assert!(r.ui.pointer(&mut r.e, &mut r.t, &ev), "{hit:?} not taken");
    }
}

fn near(got: f32, want: f32, by: f32) -> bool {
    (got - want).abs() <= by
}

#[test]
fn a_tablet_dialog_fits_the_phones_screen_and_the_canvas_keeps_its_place() {
    let mut r = phone();
    let (vp, base) = (r.e.viewport(), r.ui.density);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.frame();
    let d = r.ui.dialog.clone().expect("Preferences");
    // the tablet's size at the phone's unit runs past the screen; fitted, it lies within it
    let (w, _) = d.size_on(true);
    assert!(w * base > PHONE.0, "{}", w * base);
    assert!(r.ui.dialog_k < 1.0);
    let rect = d.rect_on(r.ui.area, r.ui.dialog_lift(), true);
    let k = r.ui.density;
    assert!(rect.x * k >= -0.5 && rect.right() * k <= PHONE.0 + 0.5, "{rect:?} at {k}");
    assert!(rect.y * k >= -0.5 && rect.bottom() * k <= PHONE.1 + 0.5, "{rect:?} at {k}");
    assert!(near(rect.right() * k - rect.x * k, PHONE.0, 1.0) || near(rect.h * k, PHONE.1, 1.0), "fills a side");
    assert_eq!(r.e.viewport(), vp, "the canvas stays");
    // its OK takes the press and the unit comes back
    tap(&mut r, Hit::Act(Action::DialogOk));
    r.frame();
    assert!(r.ui.dialog.is_none());
    assert!(near(r.ui.density, base, 1e-4) && r.ui.dialog_k == 1.0);
    assert_eq!(r.e.viewport(), vp);
    // the tablet layout's dialogs are as they were
    let mut t = Rig::tablet(640.0, 1024.0);
    t.ui.act(&mut t.e, &mut t.t, Action::Preferences);
    t.frame();
    assert_eq!(t.ui.dialog_k, 1.0);
}

#[test]
fn a_fitted_dialogs_typing_field_stands_on_its_box() {
    let mut r = phone();
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.frame();
    let id = r.ui.hits.iter().find_map(|(_, h)| match h {
        Hit::Field(f) => Some(*f),
        _ => None,
    });
    let id = id.expect("a field");
    tap(&mut r, Hit::Field(id));
    let f = r.frame().field.expect("typing");
    let [x, y, w, h] = px_of(&mut r, Hit::Field(id));
    // the app's units (dp) to the phone's pixels
    let dp = PHONE.2;
    assert!(near(f.x * dp, x, 1.0) && near(f.y * dp, y, 1.0), "{f:?} against {x} {y}");
    assert!(near(f.w * dp, w, 1.0) && near(f.h * dp, h, 1.0), "{f:?} against {w} {h}");
}

#[test]
fn the_edge_keyboard_keeps_its_size_under_a_fitted_dialog_and_the_phones_ground_fills_the_screen() {
    let mut r = phone();
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    let f = r.frame();
    assert!(r.ui.dialog_k < 1.0);
    let k = r.ui.edge_scale();
    let b = r.ui.edge.button(r.ui.edge_area().scaled(1.0 / k)).scaled(k);
    assert!(near(b.w * r.ui.density, 50.0 * PHONE.2, 0.5), "{}", b.w * r.ui.density);
    // a rectangle of the ground over the whole area under the dialog
    let z = r.ui.zoom() * r.ui.dialog_k;
    let a = r.ui.area;
    let ground = r.ui.theme().colours().bar | 0xFF00_0000;
    assert!(f.shapes.iter().any(|s| matches!(s, Shape::Rect { x, y, w, h, colour, .. }
        if near(*x, a.x * z, 0.01) && near(*y, a.y * z, 0.01) && near(*w, a.w * z, 0.01) && near(*h, a.h * z, 0.01)
            && *colour == ground)));
}
