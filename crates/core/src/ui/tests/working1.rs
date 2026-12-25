//! A correction or filter on a big canvas: worked out while the interface goes on.

use super::super::adjust::AdjustKind;
use super::*;
use craftstudiopaint_engine::filters::{Direction, Filter};
use craftstudiopaint_engine::raster::Raster;

fn act(r: &mut Rig, a: Action) {
    r.ui.act(&mut r.e, &mut r.t, a);
}

/// A 1600 x 1200 canvas with stripes on it.
fn striped() -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    let mut d = Document::new(1600, 1200, 72);
    for y in 100..1100 {
        for x in (100..1500).filter(|x| x / 40 % 2 == 0) {
            d.layers[0].pixels.set_pixel(x, y, [0, 90, 180, 255]);
        }
    }
    r.e = Editor::new(d);
    r.e.set_viewport(r.ui.viewport());
    r.frame();
    r
}

fn picture(r: &Rig) -> Raster {
    r.e.document().layer(r.e.layer()).unwrap().pixels.clone()
}

fn set(r: &mut Rig, value: f32) {
    let Some(Dialog::Adjust(a)) = r.ui.dialog.as_mut() else { panic!("no dialog") };
    a.values[0] = value;
    r.ui.adjust_preview(&mut r.e);
}

#[test]
fn a_filter_is_worked_out_meanwhile_and_its_ok_waits_for_it() {
    let mut r = striped();
    let (was, steps) = (picture(&r), r.e.history_done());
    act(&mut r, Action::Adjust(AdjustKind::Motion));
    if let Some(Dialog::Adjust(a)) = r.ui.dialog.as_mut() {
        a.options[0] = 0;
    }
    // the slider dragged: no value of it is worked out on the way
    for v in 2..=40 {
        set(&mut r, v as f32);
    }
    assert!(r.e.adjust_working() && picture(&r) == was);
    let Some(Dialog::Adjust(a)) = &r.ui.dialog else { panic!("no dialog") };
    let want = a.change();
    act(&mut r, Action::DialogOk);
    assert!(matches!(r.ui.dialog, Some(Dialog::Working(_))) && r.e.history_done() == steps);
    // an app looks again soon
    assert!(r.ui.wake_after(&r.e, r.clock).is_some_and(|w| w <= 0.05));
    let before = r.ui.shown_revision(&r.e, &r.t);
    r.clock += 0.05;
    r.ui.set_clock(r.clock);
    r.ui.follow_work(&mut r.e, &mut r.t, r.clock);
    assert_ne!(r.ui.shown_revision(&r.e, &r.t), before);
    // everything is held; its box with Cancel comes after a moment, an Enter changes nothing
    assert!(r.find(Hit::Act(Action::DialogCancel)).is_none());
    let c = r.ui.canvas_rect();
    assert!(r.click_at(c.x + 100.0, c.y + 100.0));
    act(&mut r, Action::DialogOk);
    r.clock += 0.5;
    r.ui.set_clock(r.clock);
    assert!(matches!(r.ui.dialog, Some(Dialog::Working(_))));
    assert!(r.find(Hit::Act(Action::DialogCancel)).is_some());
    r.worked();
    assert!(r.ui.dialog.is_none() && !r.e.adjusting());
    assert_eq!(r.e.history_done(), steps + 1);
    let crate::editor::Change::Filter(f) = want else { panic!("{want:?}") };
    assert!(matches!(f, Filter::Motion { strength: 40.0, .. }), "{f:?}");
    assert!(picture(&r) == f.apply(&was, None));
    assert!(r.e.undo() && picture(&r) == was);
}

#[test]
fn a_filter_called_off_while_its_ok_waits_leaves_the_layer() {
    let mut r = striped();
    let (was, steps) = (picture(&r), r.e.history_done());
    act(&mut r, Action::Adjust(AdjustKind::Radial));
    act(&mut r, Action::DialogOk);
    assert!(matches!(r.ui.dialog, Some(Dialog::Working(_))));
    r.clock += 0.5;
    r.ui.set_clock(r.clock);
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none() && !r.e.adjusting() && picture(&r) == was);
    assert_eq!(r.e.history_done(), steps);
    // one with no dialog waits, and is called off, just so
    act(&mut r, Action::Adjust(AdjustKind::Blur));
    assert!(matches!(r.ui.dialog, Some(Dialog::Working(_))) && r.e.history_done() == steps);
    act(&mut r, Action::DialogCancel);
    assert!(picture(&r) == was);
    act(&mut r, Action::Adjust(AdjustKind::Blur));
    r.worked();
    assert_eq!(r.e.history_done(), steps + 1);
    assert!(picture(&r) == Filter::Blur.apply(&was, None));
}

#[test]
fn every_correction_and_filter_leaves_the_interface_free() {
    use AdjustKind as A;
    for kind in [
        A::BrightnessContrast,
        A::HueSaturation,
        A::Posterize,
        A::Levels,
        A::ToneCurve,
        A::ColourBalance,
        A::GradientMap,
        A::Gaussian,
        A::Motion,
        A::Radial,
        A::UnsharpMask,
        A::Mosaic,
        A::PerlinNoise,
        A::Wave,
        A::Twirl,
    ] {
        let mut r = striped();
        let was = picture(&r);
        act(&mut r, Action::Adjust(kind));
        let Some(Dialog::Adjust(a)) = &r.ui.dialog else { panic!("{kind:?}") };
        let change = a.change();
        assert!(picture(&r) == was, "{kind:?} was worked out on the spot");
        r.worked();
        let want = match &change {
            crate::editor::Change::Correction(c) => c.apply(&was, None),
            crate::editor::Change::Filter(f) => f.apply(&was, None),
        };
        assert!(picture(&r) == want, "{kind:?}");
        // Preview off, then on: there already
        r.e.adjust_show(None);
        assert!(picture(&r) == was);
        r.e.adjust_show(Some(&change));
        assert!(picture(&r) == want && !r.e.adjust_working(), "{kind:?}");
        act(&mut r, Action::DialogOk);
        assert!(r.ui.dialog.is_none(), "{kind:?}: nothing to wait for");
    }
}

#[test]
fn what_is_on_the_screen_shows_first() {
    let mut r = striped();
    let was = picture(&r);
    assert!(r.e.adjust_begin());
    // zoomed in: the part on the screen alone, as it will be
    r.e.zoom_to(6.0, r.e.view_centre());
    // (slow enough over all of it that its first part is seen on its own)
    let f = Filter::Radial { strength: 10.0, direction: Direction::Both, smooth: false, centre: None };
    let all = f.apply(&was, None);
    let change = crate::editor::Change::Filter(f);
    r.e.adjust_show(Some(&change));
    while !r.e.adjust_follow() {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let mut middle = r.e.to_screen().inverse().unwrap().apply(r.e.view_centre());
    (middle.x, middle.y) = (middle.x.floor(), middle.y.floor());
    let shown = picture(&r);
    for dx in -40..40 {
        let (x, y) = ((middle.x as i32 + dx) as u32, middle.y as u32);
        assert_eq!(shown.pixel(x, y), all.pixel(x, y));
    }
    assert!(shown != all && !r.e.adjust_ready(&change), "the rest comes after");
    assert_eq!(shown.pixel(130, 130), was.pixel(130, 130));
    r.e.adjust_keep(&change);
    assert!(picture(&r) == all);
}
