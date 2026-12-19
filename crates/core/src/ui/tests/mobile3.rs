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
    // the tablet's size at the phone's unit runs past the screen; fitted, it lies within it, in its
    // narrow form with the page list at the top (larger than the wide one would be fitted)
    let (w, _) = d.size_on(true);
    assert!(w * base > PHONE.0, "{}", w * base);
    let wide = PHONE.0 / (w * base);
    assert!(r.ui.dialog_k < 1.0 && r.ui.dialog_k > wide + 0.1, "{} against {wide}", r.ui.dialog_k);
    assert!(r.ui.hits.iter().any(|(_, h)| *h == Hit::Choice(ChoiceId::PrefsPage)), "the page list");
    let rect = d.rect_on(r.ui.area, r.ui.dialog_lift(), true);
    let k = r.ui.density;
    assert!(rect.x * k >= -0.5 && rect.right() * k <= PHONE.0 + 0.5, "{rect:?} at {k}");
    assert!(rect.y * k >= -0.5 && rect.bottom() * k <= PHONE.1 + 0.5, "{rect:?} at {k}");
    assert!(near(rect.right() * k - rect.x * k, PHONE.0, 1.0) || near(rect.h * k, PHONE.1, 1.0), "fills a side");
    assert_eq!(r.e.viewport(), vp, "the canvas stays");
    // a press in it that leaves it open (its page list) keeps the canvas where it was too
    tap(&mut r, Hit::Choice(ChoiceId::PrefsPage));
    assert!(r.ui.dialog.is_some() && r.ui.dialog_k < 1.0);
    assert_eq!(r.e.viewport(), vp, "the canvas stays under a press in the dialog");
    r.ui.popup = None;
    r.frame();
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

/// Blur border, measured on the phone: a full page, its box, its ">" and Cancel / OK where measured.
#[test]
fn blur_border_is_a_full_page_on_the_phone_with_its_parts_where_measured() {
    let mut r = phone();
    r.ui.dialog = Some(Dialog::BlurBorder(1.0, crate::prefs::LengthUnit::Px, None));
    r.frame();
    assert_eq!(r.ui.dialog_k, 1.0, "laid out for the phone, not fitted");
    let by = 1.5;
    let [x, y, w, h] = px_of(&mut r, Hit::Field(FieldId::DialogAmount));
    assert!(near(x, 757.0, by) && near(y, 102.0, by) && near(w, 211.0, by) && near(h, 64.0, by), "{x} {y} {w} {h}");
    let [x, y, w, h] = px_of(&mut r, Hit::Toggle(ToggleId::WidthPopup));
    assert!(near(x + w / 2.0, 1008.0, by) && near(y + h / 2.0, 134.0, by), "{x} {y}");
    for (hit, left) in [(Hit::Act(Action::DialogCancel), 39.0), (Hit::Act(Action::DialogOk), 553.0)] {
        // (the close button takes Cancel too: the foot's is the lower)
        let b =
            r.ui.hits
                .iter()
                .rev()
                .filter(|(_, h)| *h == hit)
                .map(|(b, _)| *b)
                .fold(None, |m: Option<R>, b| Some(m.map_or(b, |m| if b.y > m.y { b } else { m })));
        let b = b.expect("a button");
        let d = r.ui.density;
        let [x, y, w, h] = [b.x * d, b.y * d, b.w * d, b.h * d];
        assert!(
            near(x, left, by) && near(w, 488.0, by) && near(y + h, 2156.0 - 39.0, by) && near(h, 72.0, by),
            "{hit:?} {x} {y} {w} {h}"
        );
    }
    // the tablet layout keeps the tablet's dialog
    let mut t = Rig::tablet(1280.0, 800.0);
    t.ui.dialog = Some(Dialog::BlurBorder(1.0, crate::prefs::LengthUnit::Px, None));
    t.frame();
    assert!(!super::super::mobile::page::shows(&t.ui, t.ui.dialog.as_ref().expect("a dialog")));
}

#[test]
fn the_pop_up_slider_is_twice_the_tablets_and_stands_by_its_button_whatever_the_press() {
    let mut r = phone();
    r.ui.dialog = Some(Dialog::BlurBorder(1.0, crate::prefs::LengthUnit::Px, None));
    tap(&mut r, Hit::Toggle(ToggleId::WidthPopup));
    let (open, _) = r.ui.dialog.as_ref().and_then(|d| d.slider_popup()).expect("its pop-up");
    let open = open.expect("open");
    let d = r.ui.density;
    let a = r.ui.area;
    assert_eq!(open.scale, 2.0);
    // the tap kind: 76 units across (195 px), its left 120 px before the ">"'s middle (measured 886 for
    // a ">" at 1006)
    let left = (a.x + open.at.0) * d;
    assert!(near(left, 1008.0 - 120.0, 1.5), "{left}");
    let panel = super::super::dialog::WIDTH_POPUP.0 * open.scale * d;
    assert!(near(panel, 76.0 * PX_UNIT, 1.0), "{panel}");
    // its track a press drags: the width follows
    let [x, y, w, h] = px_of(&mut r, Hit::Slider(SliderId::WidthPopup));
    assert!(x > left && x + w < left + panel, "{x} {w}");
    let before = r.ui.dialog.as_ref().and_then(|d| d.width_place());
    for (phase, yy) in [(Phase::Down, y + h * 0.9), (Phase::Move, y + h * 0.5), (Phase::Up, y + h * 0.5)] {
        r.clock += 0.05;
        let ev = PointerEvent::new(6, phase, PointerKind::Touch, x + w / 2.0, yy, 1.0, 0.0, r.clock);
        r.ui.pointer(&mut r.e, &mut r.t, &ev);
    }
    assert_ne!(r.ui.dialog.as_ref().and_then(|d| d.width_place()), before);
    // pressed again: closed
    tap(&mut r, Hit::Toggle(ToggleId::WidthPopup));
    assert_eq!(r.ui.dialog.as_ref().and_then(|d| d.slider_popup()).and_then(|p| p.0), None);
}

/// The measured phone's pixels a unit.
const PX_UNIT: f32 = super::super::mobile::PX;

#[test]
fn expand_and_shrink_are_full_pages_with_their_type_buttons_where_measured() {
    for shrink in [false, true] {
        let mut r = phone();
        r.ui.dialog = Some(Dialog::selection_change(shrink));
        r.frame();
        assert_eq!(r.ui.dialog_k, 1.0);
        // measured on Expand's: two 103 px squares, the round one from 930 px, 192 px down
        let [x, y, w, h] = px_of(&mut r, Hit::Toggle(ToggleId::DialogRound(true)));
        assert!(near(x, 930.0, 1.5) && near(y, 192.0, 1.5) && near(w, 103.0, 1.0) && near(h, 103.0, 1.0), "{x} {y}");
        tap(&mut r, Hit::Toggle(ToggleId::DialogRound(true)));
        assert!(matches!(&r.ui.dialog, Some(Dialog::Selection(c)) if c.round));
        // Shrink's edge (GUESS: its own row under the type)
        assert_eq!(r.ui.hit_pixels(Hit::Toggle(ToggleId::DialogEdge)).is_some(), shrink);
    }
}
