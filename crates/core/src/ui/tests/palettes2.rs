//! The Timeline palette moved like the others: floated, docked, closed and shown again, kept, put back
//! to the foot by Reset to Default; everything in it working wherever it stands.

use super::super::animation::AnimAction;
use super::super::docking::{Dragged, Spot, spot_at};
use super::super::timeline;
use super::*;

/// A press at `from`, moved in steps to `to`, let go there (units).
fn drag(r: &mut Rig, from: (f32, f32), to: (f32, f32)) {
    r.ev(Phase::Down, from.0, from.1);
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        r.ev(Phase::Move, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
    }
    r.ev(Phase::Up, to.0, to.1);
    r.frame();
}

/// A rig with an animation work made through New, its Timeline palette shown at the foot.
fn rig() -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::NewKind(5)));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::TimelinePalette));
    r.frame();
    assert!(r.ui.work.shows(Palette::Timeline) && r.ui.layout_frame().timeline.h > 0.0, "at the foot first");
    r
}

/// Frame `n` (from 0) on the ruler as it shows now: where a press lands.
fn ruler_at(r: &mut Rig, n: u32) -> (f32, f32) {
    let ruler = r.rect(Hit::TimelineRuler);
    let w = timeline::FRAME_W;
    (timeline::frame_x(ruler.x, n, w, 0.0) + w / 2.0, ruler.y + ruler.h / 2.0)
}

/// Whether a press on the ruler and a button of the palette still do their work.
fn works(r: &mut Rig) {
    let at = ruler_at(r, 4);
    r.click_at(at.0, at.1);
    assert_eq!(r.e.current_frame(), Some(4), "the ruler shows the frame pressed");
    r.click(Hit::Act(Action::Anim(AnimAction::GoStart)));
    assert_eq!(r.e.current_frame(), Some(0), "its button steps to the start");
}

#[test]
fn the_timeline_floats_from_the_foot_works_there_and_docks_back_to_the_foot() {
    let mut r = rig();
    let before = r.ui.layout_frame();
    let tab = r.find(Hit::FootTab).expect("its tab at the foot");
    drag(&mut r, tab, (700.0, 300.0));
    assert_eq!(r.ui.work.find_float(Palette::Timeline), Some((0, 0)));
    assert!(r.ui.work.foot.tabs.is_empty() && r.ui.work.shows(Palette::Timeline));
    let after = r.ui.layout_frame();
    assert_eq!(after.timeline.h, 0.0, "the foot gives its room back");
    assert!(after.canvas.h > before.canvas.h);
    works(&mut r);
    // closed, then shown again from the Window menu's line where it was
    let (x, y) = (r.ui.work.floats[0].x, r.ui.work.floats[0].y);
    let close = r.find(Hit::FloatClose(0)).expect("its close button");
    r.click_at(close.0, close.1);
    assert!(!r.ui.work.shows(Palette::Timeline));
    assert!(
        !menus::items(8, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui))
            .iter()
            .find(|i| i.label == "Timeline(X)")
            .unwrap()
            .checked
    );
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::TimelinePalette));
    assert!(r.ui.work.shows(Palette::Timeline));
    assert_eq!((r.ui.work.floats[0].x, r.ui.work.floats[0].y), (x, y));
    // its window dragged by its title bar to the canvas window's foot docks it there
    let title = r.find(Hit::FloatTitle(0)).expect("its title bar");
    let c = r.ui.canvas_rect();
    drag(&mut r, title, (c.x + c.w / 2.0, c.bottom() - 20.0));
    assert!(r.ui.work.floats.is_empty(), "{:?}", r.ui.work.floats);
    assert_eq!(r.ui.work.foot.tabs, vec![Palette::Timeline]);
    assert!(r.ui.layout_frame().timeline.h > 0.0);
    works(&mut r);
}

#[test]
fn the_timeline_docks_in_a_booth_of_the_dock_and_works_there() {
    let mut r = rig();
    let tab = r.find(Hit::FootTab).expect("its tab at the foot");
    let layer = r.find(Hit::Tab { side: Side::Right, col: 1, booth: 1, tab: 0 }).expect("the Layer palette's tab");
    drag(&mut r, tab, (layer.0 + 60.0, layer.1));
    let (side, col, booth, _) = r.ui.work.find(Palette::Timeline).expect("docked");
    assert_eq!((side, col, booth), (Side::Right, 1, 1));
    assert!(r.ui.work.foot.tabs.is_empty() && r.ui.work.foot.all.is_empty(), "nothing left at the foot");
    assert!(r.ui.work.shows(Palette::Timeline), "in front there");
    assert_eq!(r.ui.layout_frame().timeline.h, 0.0);
    works(&mut r);
    // hidden from the Window menu, shown again in its booth
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::TimelinePalette));
    assert!(!r.ui.work.shows(Palette::Timeline));
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::TimelinePalette));
    assert_eq!(r.ui.work.find(Palette::Timeline).map(|f| (f.0, f.1, f.2)), Some((Side::Right, 1, 1)));
}

#[test]
fn reset_to_default_brings_the_timeline_back_to_the_foot() {
    let mut r = rig();
    let tab = r.find(Hit::FootTab).expect("its tab at the foot");
    drag(&mut r, tab, (700.0, 300.0));
    assert!(r.ui.work.find_float(Palette::Timeline).is_some());
    r.ui.act(&mut r.e, &mut r.t, Action::ResetLayout);
    assert!(r.ui.work.floats.is_empty());
    assert!(!r.ui.work.shows(Palette::Timeline), "hidden at the foot as shipped");
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::TimelinePalette));
    assert!(r.ui.layout_frame().timeline.h > 0.0, "shown at the foot");
}

#[test]
fn only_the_timeline_goes_to_the_foot() {
    let mut r = rig();
    r.frame();
    let f = r.ui.layout_frame();
    let (x, y) = (f.timeline.x + f.timeline.w / 2.0, f.timeline.y + f.timeline.h / 2.0);
    let spot = |r: &Rig, d: Dragged| spot_at(&r.ui, d, x, y).map(|s| s.0);
    assert_eq!(spot(&r, Dragged::Palette(Palette::Timeline)), Some(Spot::Foot));
    assert_ne!(spot(&r, Dragged::Palette(Palette::Layer)), Some(Spot::Foot));
    assert_ne!(spot(&r, Dragged::Booth { side: Side::Right, col: 1, booth: 1 }), Some(Spot::Foot));
}
