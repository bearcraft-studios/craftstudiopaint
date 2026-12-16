//! The pop-up sliders held, their knob dragged, Color Gamut's on the shared one, and who leaves
//! the selection layers out.

use super::*;

fn selected(r: &mut Rig) {
    r.e.select_all();
    r.e.shrink_selection(400.0, false, true);
    assert!(r.e.selection().is_some());
}

/// The open dialog's slider pop-up and its value (the width, or Color Gamut's margin).
fn popup_now(r: &Rig) -> (Option<dialog::SliderPopup>, f32) {
    match &r.ui.dialog {
        Some(Dialog::Selection(c)) => (c.popup, c.width),
        Some(Dialog::BlurBorder(w, _, popup)) => (*popup, *w),
        Some(Dialog::ColourGamut(g)) => (g.popup, g.margin),
        d => panic!("{d:?}"),
    }
}

/// The open dialog's corner.
fn corner(r: &Rig) -> (f32, f32) {
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    (d.x, d.y)
}

fn shown(r: &mut Rig, hit: Hit) -> bool {
    r.frame();
    r.ui.hits.iter().any(|h| h.1 == hit)
}

#[test]
fn a_held_greater_than_opens_the_narrow_popup_under_the_press_dragging_its_knob_until_let_go() {
    // read: a press on ">" held 0.5 s without moving more than 5 units opens the hold kind (18
    // units wide, no step buttons) with its left 9 units before the press and its knob level with
    // it, the press then dragging the knob; letting go closes it, the value kept
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    r.ui.act(&mut r.e, &mut r.t, Action::ExpandSelection);
    let (dx, dy) = corner(&r);
    let b = r.rect(Hit::Toggle(ToggleId::WidthPopup));
    let (x, y) = (b.x + b.w / 2.0 + 2.0, b.y + b.h / 2.0 - 3.0);
    r.ev(Phase::Down, x, y);
    r.ui.set_clock(10.0);
    let wake = r.ui.wake_after(&r.e, 10.0).expect("a held press wakes the interface");
    assert!(wake <= 0.5, "{wake}");
    r.ui.set_clock(10.4);
    assert_eq!(popup_now(&r).0, None, "not before half a second");
    let before = r.ui.revision();
    r.ui.set_clock(10.5);
    assert_ne!(r.ui.revision(), before, "redrawn as it opens");
    let p = popup_now(&r).0.expect("the hold kind");
    assert!(p.hold);
    // 1 px is the least: the knob at the track's foot, level with the press
    assert!((p.at.0 - (x - dx - 9.0)).abs() < 1e-3 && (p.at.1 - (y - dy - 68.0)).abs() < 1e-3, "{p:?}");
    // drawn 18 units wide, no step buttons
    assert!(!shown(&mut r, Hit::Toggle(ToggleId::WidthStep(0))));
    let track = r.rect(Hit::Slider(SliderId::WidthPopup));
    assert!(((track.y - dy) - (p.at.1 + 8.0)).abs() < 1e-3 && (track.h - 60.0).abs() < 1e-3, "{track:?}");
    let f = r.frame();
    let panel = f.shapes.iter().any(|s| {
        matches!(s, Shape::Rect { x: px, w, h, .. }
            if (px - (dx + p.at.0)).abs() < 1e-3 && (w - 18.0).abs() < 1e-3 && (h - 76.0).abs() < 1e-3)
    });
    assert!(panel, "an 18 x 76 panel at the popup's corner");
    // the same press drags the knob: half way up the track is half the range
    r.ev(Phase::Move, x, y - 30.0);
    assert_eq!(popup_now(&r).1, 250.0, "1 + 499 / 2, whole");
    r.ev(Phase::Move, x, y - 90.0);
    assert_eq!(popup_now(&r).1, 500.0, "the most at the top");
    r.ev(Phase::Move, x, y - 12.0);
    assert_eq!(popup_now(&r).1, 100.0, "1 + 499 / 5 = 100.8, cut down");
    // let go: closed, the width kept, no tap kind opened by the release
    r.ev(Phase::Up, x, y - 12.0);
    assert_eq!(popup_now(&r), (None, 100.0));
    r.ui.set_clock(12.0);
    assert_eq!(popup_now(&r), (None, 100.0));
    assert!(r.ui.popup_hold.is_none() && r.ui.popup_wake(12.0).is_none(), "nothing held");
}

#[test]
fn a_press_moved_more_than_five_units_opens_the_tap_kind_when_let_go() {
    // read: moving more than 5 units across or down cancels the hold; the tap kind opens on release
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    r.ui.act(&mut r.e, &mut r.t, Action::ShrinkSelection);
    let (dx, dy) = corner(&r);
    let b = r.rect(Hit::Toggle(ToggleId::WidthPopup));
    let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    // five units each way still holds
    r.ev(Phase::Down, x, y);
    r.ev(Phase::Move, x + 5.0, y - 5.0);
    r.ui.set_clock(20.0);
    r.ui.set_clock(20.5);
    assert!(popup_now(&r).0.is_some_and(|p| p.hold && (p.at.0 - (x - dx - 9.0)).abs() < 1e-3), "held");
    r.ev(Phase::Up, x + 5.0, y - 5.0);
    assert_eq!(popup_now(&r).0, None);
    // six across: let go, the tap kind at the release
    r.ev(Phase::Down, x, y);
    r.ev(Phase::Move, x + 6.0, y);
    r.ui.set_clock(30.0);
    r.ui.set_clock(31.0);
    assert_eq!(popup_now(&r).0, None, "the hold cancelled");
    r.ev(Phase::Up, x + 6.0, y);
    let p = popup_now(&r).0.expect("the tap kind");
    assert!(!p.hold && (p.at.0 - (x + 6.0 - dx - 9.0)).abs() < 1e-3 && (p.at.1 - (y - dy - 68.0)).abs() < 1e-3);
    assert!(shown(&mut r, Hit::Toggle(ToggleId::WidthStep(3))), "with its step buttons");
    // a press on ">" (left of the popup) while it is open only closes it (no hold)
    r.ev(Phase::Down, b.x + 3.0, y);
    assert!(r.ui.popup_hold.is_none());
    r.ui.set_clock(40.0);
    r.ui.set_clock(41.0);
    r.ev(Phase::Up, b.x + 3.0, y);
    assert_eq!(popup_now(&r).0, None);
}

#[test]
fn a_step_button_steps_at_its_press_and_repeats_while_held() {
    // read: a step button steps once at its press; held, it repeats after 0.5 s, then every 0.1 s;
    // letting go adds none
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    r.ui.act(&mut r.e, &mut r.t, Action::ExpandSelection);
    r.click(Hit::Toggle(ToggleId::WidthPopup));
    let up = r.find(Hit::Toggle(ToggleId::WidthStep(1))).expect("up one");
    r.ev(Phase::Down, up.0, up.1);
    assert_eq!(popup_now(&r).1, 2.0, "at the press");
    r.ui.set_clock(30.0);
    assert!(r.ui.popup_wake(30.0).is_some_and(|w| (w - 0.5).abs() < 1e-9));
    assert!(r.ui.wake_after(&r.e, 30.0).is_some_and(|w| w <= 0.5));
    r.ui.set_clock(30.45);
    assert_eq!(popup_now(&r).1, 2.0, "nothing more in the first half second");
    r.ui.set_clock(30.5);
    assert_eq!(popup_now(&r).1, 3.0);
    let wake = r.ui.popup_wake(30.5).expect("the next repeat");
    assert!((wake - 0.1).abs() < 1e-6, "{wake}");
    r.ui.set_clock(31.0);
    assert_eq!(popup_now(&r).1, 8.0, "six repeats by a second");
    r.ev(Phase::Up, up.0, up.1);
    r.ui.set_clock(33.0);
    assert_eq!(popup_now(&r).1, 8.0, "let go: no step more");
    // the big step down, held: to the next ten below, then on by tens to the least
    let down = r.find(Hit::Toggle(ToggleId::WidthStep(3))).expect("down ten");
    r.ev(Phase::Down, down.0, down.1);
    assert_eq!(popup_now(&r).1, 1.0, "8 to 0, kept at the least");
    r.ui.set_clock(40.0);
    r.ui.set_clock(45.0);
    r.ev(Phase::Up, down.0, down.1);
    assert_eq!(popup_now(&r).1, 1.0);
}

#[test]
fn a_press_on_the_knob_drags_it_without_a_jump() {
    // read: a press on the knob drags without a jump; on the track elsewhere it jumps there
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    r.ui.act(&mut r.e, &mut r.t, Action::ExpandSelection);
    if let Some(Dialog::Selection(c)) = r.ui.dialog.as_mut() {
        c.width = 250.0;
    }
    r.click(Hit::Toggle(ToggleId::WidthPopup));
    let track = r.rect(Hit::Slider(SliderId::WidthPopup));
    let knob = track.y + (1.0 - 249.0 / 499.0) * track.h;
    let x = track.x + track.w / 2.0;
    r.ev(Phase::Down, x, knob + 4.0);
    assert_eq!(popup_now(&r).1, 250.0, "no jump");
    r.ev(Phase::Move, x, knob + 4.0 - 12.0);
    assert_eq!(popup_now(&r).1, 349.0, "249 + 499 / 5 = 348.8 above the least, cut down");
    r.ev(Phase::Up, x, knob + 4.0 - 12.0);
    assert!(popup_now(&r).0.is_some_and(|p| !p.hold), "the tap kind stays");
    // off the knob: a jump
    r.ev(Phase::Down, x, track.y + 1.0);
    r.ev(Phase::Up, x, track.y + 1.0);
    assert_eq!(popup_now(&r).1, 491.0, "1 + 499 x 59 / 60 = 1 + 490.7, cut down");
}

#[test]
fn colour_gamuts_margin_popup_is_the_shared_slider_held_or_tapped() {
    // read: the same pop-up slider (its step buttons where the others' are, hundredths); held, the
    // hold kind under the press
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::ColourGamut);
    let (dx, dy) = corner(&r);
    let b = r.rect(Hit::Toggle(ToggleId::GamutPopup));
    let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    r.click_at(x, y);
    let p = popup_now(&r).0.expect("the tap kind");
    for (k, top) in [(0u8, 1.0), (1, 31.0), (2, 57.0), (3, 83.0)] {
        let s = r.rect(Hit::Toggle(ToggleId::GamutStep(k)));
        let want = [dx + p.at.0 + 20.0, dy + p.at.1 + top / 1.5, 26.0 / 1.5];
        assert!(
            (s.x - want[0]).abs() < 1e-3 && (s.y - want[1]).abs() < 1e-3 && (s.w - want[2]).abs() < 1e-3,
            "{k}: {s:?} {want:?}"
        );
    }
    let up = r.find(Hit::Toggle(ToggleId::GamutStep(1))).expect("up one");
    r.ev(Phase::Down, up.0, dy + p.at.1 + 40.0 / 1.5);
    assert_eq!(popup_now(&r).1, 11.0, "at the press");
    r.ui.set_clock(5.0);
    r.ui.set_clock(5.6);
    r.ev(Phase::Up, 0.0, 0.0);
    assert_eq!(popup_now(&r).1, 13.0, "two repeats in 0.6 s");
    // closed by a press beside it, then held open
    r.click_at(dx + 4.0, dy + 150.0);
    assert_eq!(popup_now(&r).0, None);
    r.ev(Phase::Down, x, y);
    r.ui.set_clock(8.0);
    r.ui.set_clock(8.5);
    let p = popup_now(&r).0.expect("the hold kind");
    assert!(p.hold && (p.at.0 - (x - dx - 9.0)).abs() < 1e-3, "{p:?}");
    assert!((p.at.1 - (y - dy - 68.0 + 0.13 * 60.0)).abs() < 1e-3, "the knob level with the press: {p:?}");
    r.ev(Phase::Move, x, y - 6.0);
    assert!((popup_now(&r).1 - 23.0).abs() < 1e-4, "13 + 100 / 10, in hundredths: {}", popup_now(&r).1);
    r.ev(Phase::Up, x, y - 6.0);
    assert_eq!(popup_now(&r).0, None);
}

#[test]
fn the_navigator_shows_the_picture_without_the_selection_layers() {
    // read: the Navigator's render asks for no pass laying the selection layers over the picture
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::Navigator);
    r.e.select_all();
    assert!(r.e.to_selection_layer());
    r.e.set_layer_opacity(1.0);
    r.e.flush();
    assert_ne!(r.e.composite().pixel(800, 600), [255; 4], "the canvas shows it");
    assert_eq!(r.e.composite_plain().pixel(800, 600), [255; 4]);
    let f = r.frame();
    assert!(f.shapes.iter().any(|s| matches!(s, Shape::Image { id, .. } if *id == images::NAVIGATOR)));
    let nav = r.ui.image(images::NAVIGATOR, &r.e).expect("the navigator's picture");
    let mid = ((nav.height / 2 * nav.width + nav.width / 2) * 4) as usize;
    assert_eq!(nav.rgba[mid..mid + 4], [255, 255, 255, 255], "the paper, not the selection layer's green");
}
