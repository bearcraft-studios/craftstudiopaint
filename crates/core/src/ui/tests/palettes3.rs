//! The Window menu's palette lines: each shows its palette, in every layout.

use super::*;
use crate::ui::animation::AnimAction;

/// The app in layout `kind`: the desktop app, a tablet, a phone.
fn app(kind: LayoutKind) -> Rig {
    let mut r = match kind {
        LayoutKind::Desktop => Rig::new(LayoutKind::Desktop),
        LayoutKind::Tablet => Rig::tablet(1133.0, 744.0),
        LayoutKind::Mobile => Rig::tablet(393.0, 852.0),
    };
    if kind == LayoutKind::Mobile {
        r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    }
    r.frame();
    r
}

/// The Window menu's palette lines that can be chosen: their words, what they do and their tick.
fn lines(r: &Rig) -> Vec<(String, Action, bool)> {
    fn gather(items: Vec<menus::Item>, out: &mut Vec<(String, Action, bool)>) {
        for i in items {
            if let Some(a @ (Action::TogglePalette(_) | Action::Anim(AnimAction::TimelinePalette))) = i.action {
                out.push((i.label, a, i.checked));
            }
            gather(i.sub, out);
        }
    }
    let window = menus::TITLES.iter().position(|t| *t == "Window").expect("the Window menu") as u8;
    let mut out = Vec::new();
    gather(build::menu_items(&r.ui, &r.e, window), &mut out);
    out
}

/// A finger's press and lift at (`x`, `y`) pixels of a phone; whether the interface took it.
fn tap(r: &mut Rig, x: f32, y: f32) -> bool {
    r.frame();
    let mut took = false;
    for phase in [Phase::Down, Phase::Up] {
        r.clock += 0.05;
        let ev = PointerEvent::new(3, phase, PointerKind::Touch, x, y, 1.0, 0.0, r.clock);
        if phase == Phase::Down || took {
            took = r.ui.pointer(&mut r.e, &mut r.t, &ev);
        }
        if !took {
            r.t.handle(&mut r.e, ev);
        }
    }
    took
}

fn ticked(r: &Rig, a: Action) -> bool {
    lines(r).into_iter().find(|l| l.1 == a).expect("its line").2
}

/// Where palette `p` stands on the screen, its tab row with it (none: nowhere).
fn room(r: &mut Rig, p: Palette) -> Option<R> {
    r.frame();
    if r.ui.mobile_shown() {
        return (r.ui.popped_up() == Some(p)).then(|| super::super::mobile::frame_of(&r.ui).popup);
    }
    let f = r.ui.layout_frame();
    if r.ui.work.find_foot(p).is_some() {
        return Some(f.timeline);
    }
    let (side, c, b, _) = r.ui.work.find(p)?;
    let (col, at) = match side {
        Side::Left => (r.ui.work.left.get(usize::from(c))?, f.left.get(usize::from(c))?.0),
        Side::Right => (r.ui.work.right.get(usize::from(c))?, f.right.get(usize::from(c))?.0),
    };
    if col.collapsed {
        return None;
    }
    layout::booths(col, at, &r.ui.work.metrics()).get(usize::from(b)).map(|b| b.0)
}

#[test]
fn every_palette_line_of_the_window_menu_shows_its_palette_and_hides_it() {
    for kind in [LayoutKind::Desktop, LayoutKind::Tablet, LayoutKind::Mobile] {
        let all = lines(&app(kind));
        assert_eq!(all.len(), Palette::all().len(), "{kind:?}: a line a palette");
        for (label, a, _) in all {
            let p = match a {
                Action::TogglePalette(p) => p,
                _ => Palette::Timeline,
            };
            let mut r = app(kind);
            if ticked(&r, a) {
                r.ui.act(&mut r.e, &mut r.t, a);
            }
            assert!(!ticked(&r, a), "{kind:?}: {label} hidden");
            r.ui.act(&mut r.e, &mut r.t, a);
            assert!(ticked(&r, a) && r.ui.palette_shows(p), "{kind:?}: {label} chosen, nothing shows");
            // on the screen, with room for something, beside the canvas or (the phone's) over it
            let at = room(&mut r, p).unwrap_or_else(|| panic!("{kind:?}: {label} is nowhere"));
            let (w, h) = r.ui.window;
            assert!(at.w >= 30.0 && at.h >= 60.0, "{kind:?}: {label} in {at:?}");
            assert!(at.x >= 0.0 && at.y >= 0.0 && at.right() <= w + 0.5 && at.bottom() <= h + 0.5, "{label} in {at:?}");
            let middle = (at.x + at.w / 2.0, at.y + at.h / 2.0);
            assert!(draw::Out::hit_at(&r.ui.hits, middle.0, middle.1).is_some(), "{kind:?}: {label} isn't drawn");
            // its own controls
            let its = match p {
                Palette::Navigator => Some(Action::FitNavigator),
                Palette::SubView => Some(Action::SubImport),
                _ => None,
            };
            if let Some(its) = its {
                assert!(r.find(Hit::Act(its)).is_some(), "{kind:?}: {label} without {its:?}");
            }
            r.ui.act(&mut r.e, &mut r.t, a);
            assert!(!ticked(&r, a) && !r.ui.palette_shows(p), "{kind:?}: {label} hidden again");
        }
    }
}

#[test]
fn the_navigator_opens_over_the_tablets_layers_and_leaves_no_empty_group_on_the_strip() {
    let mut r = app(LayoutKind::Tablet);
    let layers = Hit::StripIcon { side: Side::Right, col: 0, booth: 1, tab: 0 };
    let first = r.rect(layers);
    let before = r.ui.work.clone();
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::Navigator));
    // its icon over the layers', the two palettes in the dock together
    let its = r.rect(Hit::StripIcon { side: Side::Right, col: 0, booth: 0, tab: 0 });
    assert!(its.bottom() < r.rect(layers).y);
    assert!(r.ui.work.shows(Palette::Navigator) && r.ui.work.shows(Palette::Layer));
    let (navigator, layer) = (room(&mut r, Palette::Navigator).unwrap(), room(&mut r, Palette::Layer).unwrap());
    assert!(
        (navigator.h - 228.0).abs() < 0.5 && navigator.bottom() < layer.y && layer.h > 200.0,
        "{navigator:?} {layer:?}"
    );
    // hidden and the dock shut: the strip as it was
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::Navigator));
    r.click(Hit::Collapse { side: Side::Right, col: 0 });
    assert_eq!(r.ui.work, before);
    assert_eq!(r.rect(layers), first);
}

#[test]
fn a_phones_palette_without_a_button_goes_as_the_others_do() {
    let mut r = app(LayoutKind::Mobile);
    let history = Action::TogglePalette(Palette::History);
    r.ui.act(&mut r.e, &mut r.t, history);
    assert_eq!((r.ui.mobile.open, r.ui.popped_up()), (None, Some(Palette::History)));
    // a palette bar button's in its stead
    let [x, y, w, h] = r.ui.hit_pixels(Hit::Act(Action::BarPalette(1))).expect("its button");
    assert!(tap(&mut r, x + w / 2.0, y + h / 2.0));
    assert_eq!((r.ui.mobile.open, r.ui.popped_up()), (Some(1), Some(Palette::Layer)));
    // one with a button lights it
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::ColourWheel));
    assert_eq!((r.ui.mobile.open, r.ui.popped_up()), (Some(4), Some(Palette::ColourWheel)));
    r.ui.act(&mut r.e, &mut r.t, history);
    // a press on the canvas puts it away
    r.frame();
    let (c, k) = (super::super::mobile::frame_of(&r.ui).canvas, r.ui.density);
    tap(&mut r, (c.x + c.w / 2.0) * k, (c.y + 80.0) * k);
    assert_eq!(r.ui.popped_up(), None);
}
