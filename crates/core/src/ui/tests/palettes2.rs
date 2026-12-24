//! The Timeline palette moved like the others: floated, docked, closed and shown again, kept, put back
//! to the foot by Reset to Default; everything in it working wherever it stands.

use super::super::animation::AnimAction;
use super::super::docking::{Dragged, Spot, spot_at};
use super::super::quick_access::QuickAction;
use super::super::timeline;
use super::*;
use craftstudiopaint_engine::colour::Rgba;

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

/// Quick Access Settings open on its source `source`, line `line` chosen, Add pressed; the dialog shut.
fn add_from(r: &mut Rig, source: usize, line: usize) -> bool {
    use super::super::bar_settings::{Bar, BarSettings};
    r.ui.act(&mut r.e, &mut r.t, Action::Quick(QuickAction::Settings));
    let Some(Dialog::BarSettings(b)) = r.ui.dialog.as_mut() else { panic!("the dialog") };
    assert_eq!(b.bar, Bar::QuickAccess);
    b.choose_source(source);
    b.chosen = Some(vec![line as u16]);
    let b: BarSettings = b.clone();
    let before = r.ui.quick.sets[0].groups.iter().map(Vec::len).sum::<usize>();
    let lit = super::super::bar_settings::quick_adding(&r.ui, &r.e, &b).is_some();
    r.ui.act(&mut r.e, &mut r.t, Action::BarAdd);
    r.ui.dialog = None;
    let after = r.ui.quick.sets[0].groups.iter().map(Vec::len).sum::<usize>();
    assert_eq!(after == before + 1, lit, "Add adds exactly when it is lit");
    lit
}

/// The last item of the set shown, pressed on the palette.
fn press_last(r: &mut Rig) -> String {
    let n = r.ui.quick.sets[0].groups.iter().map(Vec::len).sum::<usize>() - 1;
    let key = r.ui.quick.sets[0].groups.iter().flatten().last().cloned().expect("an item");
    r.ui.quick_press(&mut r.e, &mut r.t, n as u16);
    key
}

#[test]
fn quick_access_settings_adds_from_every_source_and_each_item_does_its_thing() {
    use super::super::bar_settings::SOURCES;
    use super::super::layout::Palette as P;
    let mut r = Rig::new(LayoutKind::Desktop);
    // every source lists lines (the auto actions: `auto1`)
    for s in [1, 2, 3, 4, 5] {
        assert!(!super::super::quick_access::source_lines(&r.ui, &r.e, s).is_empty(), "{}", SOURCES[s]);
    }
    // an auto action: played when its item is pressed
    let count = r.e.document().all().len();
    assert!(add_from(&mut r, 4, 1));
    assert!(press_last(&mut r).starts_with("autoAction:"));
    assert_eq!(r.e.document().all().len(), count + 1);
    r.e.undo();
    // a pop-up palette: the History palette, hidden, shows when its item is pressed
    let at = P::all().iter().position(|p| *p == P::History).expect("listed");
    r.ui.hide_palette(&mut r.e, P::History);
    assert!(add_from(&mut r, 1, at));
    assert_eq!(press_last(&mut r), "palette:History");
    assert!(r.ui.work.shows(P::History));
    // an option: swap the colours
    r.e.set_colour(Rgba::from_rgb_hex(0x112233));
    r.e.set_sub_colour(Rgba::from_rgb_hex(0x445566));
    assert!(add_from(&mut r, 2, 0));
    assert_eq!(press_last(&mut r), "option:swapColours");
    assert_eq!((r.e.colour().rgb_hex(), r.e.sub_colour().rgb_hex()), (0x445566, 0x112233));
    // a tool: the Eraser
    let eraser = super::super::palettes::SLOTS.iter().position(|s| s.name == "Eraser").expect("a slot");
    assert!(add_from(&mut r, 3, eraser));
    press_last(&mut r);
    assert_eq!(usize::from(r.ui.slot), eraser);
    // a drawing colour: the main one now, taken back after another is drawn with
    r.e.set_colour(Rgba::from_rgb_hex(0x336699));
    assert!(add_from(&mut r, 5, 0));
    r.e.set_colour(Rgba::from_rgb_hex(0x000001));
    assert_eq!(press_last(&mut r), "colour:336699");
    assert_eq!(r.e.colour().rgb_hex(), 0x336699);
    // all of them kept with the settings
    let json = r.ui.quick.to_json();
    let mut back = super::super::quick_access::QuickAccess::default();
    back.apply_json(&json);
    assert_eq!(back.sets, r.ui.quick.sets);
}
