//! A text typed on a phone with the system's keyboard up: its launcher stays in the part that shows.

use super::super::hits::FieldId;
use super::*;

const D: f32 = 2.05625;
const UPRIGHT: (f32, f32) = (1080.0, 2155.0);
const SIDE: (f32, f32) = (2156.0, 1031.0);
/// The keyboard over the app's foot, upright as measured; on its side about as much of the height.
const KEYS_UPRIGHT: f32 = 840.0;
const KEYS_SIDE: f32 = 600.0;

/// A phone's window with a text begun `y` pixels down its middle.
fn typing_at((w, h): (f32, f32), y: f32) -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(1080, 1080, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    r.ui.set_window(&mut r.e, w, h, D, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.e.select_tool_named("Text");
    r.frame();
    r.click_at(w / 2.0, y);
    assert!(r.e.editing_text().is_some());
    r
}

/// The top and bottom (pixels) of `hit` as the interface stands.
fn span(r: &mut Rig, hit: Hit) -> (f32, f32) {
    r.frame();
    let d = r.ui.density;
    let (b, _) = r.ui.hits.iter().rev().find(|(_, h)| *h == hit).copied().expect("shown");
    (b.y * d, b.bottom() * d)
}

fn text(r: &mut Rig) -> (f32, f32) {
    span(r, Hit::Field(FieldId::CanvasText))
}

/// The launcher (its tick and its cross stand level).
fn launcher(r: &mut Rig) -> (f32, f32) {
    let tick = span(r, Hit::Act(Action::TextDone));
    assert_eq!(tick, span(r, Hit::Act(Action::TextCancel)));
    tick
}

#[test]
fn upright_the_keyboard_leaves_a_text_launcher_that_clears_it() {
    let mut r = typing_at(UPRIGHT, 900.0);
    let before = launcher(&mut r);
    assert!(before.0 > text(&mut r).1);
    r.ui.set_keyboard(&r.e, KEYS_UPRIGHT);
    assert_eq!(launcher(&mut r), before);
}

#[test]
fn on_its_side_the_text_launcher_stays_over_the_keyboard() {
    let foot = SIDE.1 - KEYS_SIDE;
    // room under the text: there
    let mut r = typing_at(SIDE, 100.0);
    r.ui.set_keyboard(&r.e, KEYS_SIDE);
    let (top, bottom) = launcher(&mut r);
    assert!(top > text(&mut r).1 && bottom <= foot, "{top} {bottom}");
    // none under it: over it, as far away
    let mut r = typing_at(SIDE, 330.0);
    let under = launcher(&mut r).0 - text(&mut r).1;
    r.ui.set_keyboard(&r.e, KEYS_SIDE);
    let (top, bottom) = launcher(&mut r);
    let over = text(&mut r).0 - bottom;
    assert!(top >= 0.0 && (over - under).abs() < 0.1, "{top} {over} {under}");
    // the text itself behind the keyboard: at the foot of what shows
    let mut r = typing_at(SIDE, 850.0);
    r.ui.set_keyboard(&r.e, KEYS_SIDE);
    assert!((launcher(&mut r).1 - foot).abs() < 0.1);
    // room neither under nor over it: there too
    let mut r = typing_at(SIDE, 130.0);
    r.ui.set_keyboard(&r.e, 780.0);
    assert!((launcher(&mut r).1 - (SIDE.1 - 780.0)).abs() < 0.1);
}

#[test]
fn a_keyboard_that_comes_and_goes_moves_only_the_text_launcher() {
    let mut r = typing_at(SIDE, 330.0);
    let (canvas, view, field, under) = (r.ui.canvas_rect(), r.e.to_screen(), text(&mut r), launcher(&mut r));
    assert!(under.0 > field.1);
    for _ in 0..2 {
        let rev = r.ui.revision();
        r.ui.set_keyboard(&r.e, KEYS_SIDE);
        assert_ne!(r.ui.revision(), rev);
        assert!(launcher(&mut r).1 < field.0);
        assert_eq!((r.ui.canvas_rect(), r.e.to_screen(), text(&mut r)), (canvas, view, field));
        // the same height again changes nothing
        let rev = r.ui.revision();
        r.ui.set_keyboard(&r.e, KEYS_SIDE);
        assert_eq!(r.ui.revision(), rev);
        r.ui.set_keyboard(&r.e, 0.0);
        assert_eq!(launcher(&mut r), under);
    }
}
