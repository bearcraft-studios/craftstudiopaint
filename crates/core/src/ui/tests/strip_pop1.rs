//! A folded dock's icon opening its palette alone, the menus a held finger opens, and Merge with layer
//! below where those and Simple Mode have it.

use craftstudiopaint_engine::document::Mask;

use super::super::{ICON_MENU, LAYER_MENU, layers, simple};
use super::*;

const LAYER: Hit = Hit::StripIcon { side: Side::Right, col: 0, booth: 1, tab: 0 };
const HISTORY: Hit = Hit::StripIcon { side: Side::Right, col: 0, booth: 1, tab: 2 };
const MERGE: Action = Action::Layer(LayerAction::MergeDown);

fn finger(r: &mut Rig, phase: Phase, (x, y): (f32, f32)) {
    r.clock += 0.01;
    let ev = PointerEvent::new(1, phase, PointerKind::Touch, x, y, 1.0, 0.0, r.clock);
    if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
        r.t.handle(&mut r.e, ev);
    }
    r.frame();
}

fn tap(r: &mut Rig, hit: Hit) {
    let at = r.find(hit).unwrap_or_else(|| panic!("{hit:?}"));
    finger(r, Phase::Down, at);
    finger(r, Phase::Up, at);
}

/// A finger held on `hit` until its menu opens (the app reading the frame when it is told to), let go.
fn hold(r: &mut Rig, hit: Hit) {
    let at = r.find(hit).unwrap_or_else(|| panic!("{hit:?}"));
    finger(r, Phase::Down, at);
    let wake = r.ui.wake_after(&r.e, r.clock).expect("it asks to be read again");
    assert!((0.45..=0.51).contains(&wake), "{wake}");
    assert!(!r.ui.held_menu(&mut r.e, r.clock + wake - 0.05));
    r.clock += wake + 0.001;
    assert!(r.ui.held_menu(&mut r.e, r.clock));
    finger(r, Phase::Up, at);
}

/// Presses the open menu's line `label`.
fn line(r: &mut Rig, label: &str) {
    let menu = r.ui.menu.expect("a menu").menu;
    let items = build::menu_items(&r.ui, &r.e, menu);
    let i = items.iter().position(|i| i.label == label).unwrap_or_else(|| panic!("{label}"));
    assert!(items[i].enabled, "{label}");
    tap(r, Hit::MenuItem(i as u8, None));
}

fn tablet() -> Rig {
    Rig::tablet(1024.0, 640.0)
}

#[test]
fn a_strips_icon_opens_its_palette_alone_once_set_to_a_pop_up() {
    let mut r = tablet();
    let canvas = r.ui.canvas_rect();
    // as shipped the whole dock opens beside its icons (measured), and shuts again
    tap(&mut r, LAYER);
    assert!(r.ui.work.shows(Palette::Layer) && r.ui.canvas_rect().w < canvas.w);
    assert!(r.find(Hit::Tab { side: Side::Right, col: 0, booth: 1, tab: 2 }).is_some());
    tap(&mut r, LAYER);
    // the icon's own menu, by a held finger: its two lines, the first ticked
    hold(&mut r, LAYER);
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(ICON_MENU));
    let ticks: Vec<bool> = build::menu_items(&r.ui, &r.e, ICON_MENU).iter().map(|i| i.checked).collect();
    assert_eq!(ticks, [true, false]);
    line(&mut r, "Display palette as pop-up");
    // now Layer alone beside the strip: the dock stays folded, the canvas as wide as before
    tap(&mut r, LAYER);
    assert!(r.ui.work.shows(Palette::Layer) && r.ui.work.right[0].collapsed);
    assert_eq!(r.ui.canvas_rect(), canvas);
    assert!(!r.ui.hits.iter().any(|(_, h)| matches!(h, Hit::Tab { side: Side::Right, .. })), "no other palette's tab");
    let win = r.ui.pop_at.expect("its place");
    let icon = r.rect(LAYER);
    assert!(win.right() <= icon.x && win.bottom() <= r.ui.area.bottom() && win.w > 280.0, "{win:?} {icon:?}");
    // it works: a new layer made in it, and it stays open
    let layers = r.e.document().layers.len();
    tap(&mut r, Hit::Act(Action::Layer(LayerAction::NewLayer)));
    assert_eq!((r.e.document().layers.len(), r.ui.work.pop), (layers + 1, Some(Palette::Layer)));
    // a list in it closes before it does
    tap(&mut r, Hit::Choice(ChoiceId::LayerBlend));
    assert!(r.ui.popup.is_some());
    let out = (canvas.x + 40.0, canvas.y + 300.0);
    finger(&mut r, Phase::Down, out);
    finger(&mut r, Phase::Up, out);
    assert!(r.ui.popup.is_none() && r.ui.work.pop.is_some());
    // another icon of the booth: that one in its stead; the same icon again closes it
    tap(&mut r, HISTORY);
    assert_eq!(r.ui.work.pop, Some(Palette::History));
    assert!(!r.ui.work.shows(Palette::Layer));
    tap(&mut r, HISTORY);
    assert_eq!(r.ui.work.pop, None);
    // a press outside closes it and draws nothing
    tap(&mut r, LAYER);
    let edits = r.e.edits();
    finger(&mut r, Phase::Down, out);
    finger(&mut r, Phase::Up, out);
    assert!(r.ui.work.pop.is_none() && !r.ui.work.shows(Palette::Layer) && r.e.edits() == edits);
}

#[test]
fn the_window_menu_sets_a_booths_icons_to_pop_ups_and_it_is_kept() {
    let mut r = tablet();
    let label = |r: &Rig| {
        let lines = super::super::strip_pop::booth_lines(&r.ui.work);
        lines.into_iter().find(|l| l.0 == Palette::Layer).expect("its booth's line")
    };
    assert_eq!(label(&r), (Palette::Layer, "Layer / Layer Properties / ...".to_owned(), false));
    r.ui.act(&mut r.e, &mut r.t, Action::PopUp(Palette::Layer, true));
    assert!(label(&r).2);
    let window = super::super::menus::TITLES.iter().position(|t| *t == "Window").expect("the Window menu") as u8;
    let dock = build::menu_items(&r.ui, &r.e, window).into_iter().find(|i| i.label == "Palette dock").expect("it");
    let said: Vec<&str> = dock.sub.iter().map(|i| i.label.as_str()).collect();
    assert!(said.contains(&"Display Layer / Layer Properties / ... as tab"), "{said:?}");
    assert!(said.contains(&"Display Tool as pop-up"), "{said:?}");
    // kept with the layout; the pop-up open now isn't
    tap(&mut r, LAYER);
    let kept = crate::settings::workspace_json(&r.ui.work);
    let mut back = r.ui.work.clone();
    (back.as_pop_up, back.pop) = (Vec::new(), None);
    crate::settings::apply_workspace(&mut back, &kept);
    // (the four hidden in that booth go with it: shown later, they open the same way)
    let hidden = [Palette::AutoAction, Palette::AlignDistribute, Palette::LayerSearch, Palette::LayerComps];
    assert_eq!(back.as_pop_up, [&[Palette::Layer, Palette::LayerProperty, Palette::History][..], &hidden].concat());
    assert_eq!(back.pop, None);
    // back to the whole dock
    r.ui.act(&mut r.e, &mut r.t, Action::PopUp(Palette::History, false));
    tap(&mut r, LAYER);
    assert!(!r.ui.work.right[0].collapsed && r.ui.work.pop.is_none());
}

#[test]
fn a_material_button_and_a_desktops_folded_dock_pop_up_too() {
    let mut r = tablet();
    let button = Hit::Act(Action::ShowMaterial(8));
    let canvas = r.ui.canvas_rect();
    hold(&mut r, button);
    line(&mut r, "Display palette as pop-up");
    tap(&mut r, button);
    assert!(r.ui.work.shows(Palette::Material(8)) && r.ui.work.right[0].collapsed);
    assert_eq!(r.ui.canvas_rect(), canvas);
    tap(&mut r, button);
    assert!(!r.ui.work.shows(Palette::Material(8)));
    // the desktop: the dock folded beside its strip, the right button on the icon
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Collapse { side: Side::Right, col: 1 });
    assert!(r.ui.work.right[1].collapsed);
    let icon = Hit::StripIcon { side: Side::Right, col: 1, booth: 1, tab: 0 };
    let (x, y) = r.find(icon).expect("Layer's icon");
    r.t.buttons = crate::modkeys::RIGHT_CLICK;
    r.ev(Phase::Down, x, y);
    r.ev(Phase::Up, x, y);
    r.t.buttons = 0;
    line(&mut r, "Display palette as pop-up");
    r.click(icon);
    assert!(r.ui.work.shows(Palette::Layer) && r.ui.work.right[1].collapsed);
    // the tabs on the window's strip do as the icons: the same one closes it, the Navigator's, its booth
    // not set so, opens the dock
    let tab = |booth| Hit::Tab { side: Side::Right, col: 1, booth, tab: 0 };
    r.click(tab(1));
    assert!(r.ui.work.pop.is_none() && r.ui.work.right[1].collapsed);
    r.click(tab(1));
    assert_eq!(r.ui.work.pop, Some(Palette::Layer));
    r.click(tab(0));
    assert!(!r.ui.work.right[1].collapsed && r.ui.work.pop.is_none());
}

#[test]
fn a_finger_held_on_a_layer_opens_the_menu_with_merge_with_layer_below() {
    let mut r = tablet();
    let one = r.e.layer();
    let two = r.e.add_layer();
    r.e.add_layer();
    tap(&mut r, LAYER);
    hold(&mut r, Hit::LayerRow(two));
    assert_eq!((r.ui.menu.map(|m| m.menu), r.e.layer()), (Some(LAYER_MENU), two));
    line(&mut r, "Merge with layer below");
    assert!(r.e.document().layer(two).is_none() && r.e.layer() == one);
    assert_eq!(r.e.document().layers.len(), 2);
    // a finger moved before that scrolls the list, and a short press only chooses
    let at = r.find(Hit::LayerRow(one)).expect("its row");
    finger(&mut r, Phase::Down, at);
    finger(&mut r, Phase::Move, (at.0, at.1 + 20.0));
    assert!(!r.ui.held_menu(&mut r.e, r.clock + 5.0) && r.ui.menu.is_none());
    finger(&mut r, Phase::Up, (at.0, at.1 + 20.0));
}

#[test]
fn merging_onto_a_layer_with_a_mask_asks_what_becomes_of_the_mask() {
    for keep in [false, true] {
        let mut r = tablet();
        let one = r.e.layer();
        assert!(r.e.add_mask());
        let two = r.e.add_layer();
        r.ui.act(&mut r.e, &mut r.t, MERGE);
        assert!(matches!(r.ui.dialog, Some(Dialog::MergeMaskAsk)) && r.e.document().layer(two).is_some());
        tap(&mut r, Hit::Act(Action::DialogCancel));
        assert!(r.ui.dialog.is_none() && r.e.document().layer(two).is_some());
        r.ui.act(&mut r.e, &mut r.t, MERGE);
        r.frame();
        tap(&mut r, Hit::Act(if keep { Action::DialogDiscard } else { Action::DialogOk }));
        assert!(r.ui.dialog.is_none() && r.e.document().layer(two).is_none());
        let mask: Option<&Mask> = r.e.document().layer(one).and_then(|l| l.mask.as_ref());
        assert_eq!(mask.is_some(), keep);
    }
}

#[test]
fn simple_modes_layer_settings_merge_with_the_layer_below() {
    let mut r = simple_rig();
    let one = r.e.layer();
    let two = r.e.add_layer();
    r.ui.card = simple::Card::Layer;
    r.frame();
    let row = |r: &Rig| simple::layer_rows(&r.e).into_iter().find(|c| c.words == "Merge with Layer Below");
    assert_eq!(row(&r).expect("the row").hit, Some(Hit::Act(MERGE)));
    // the card scrolls to it
    let (x, y) = r.find(Hit::Act(Action::Clear)).expect("the card");
    r.drag((x, y), (x, y - 160.0));
    r.click(Hit::Act(MERGE));
    assert!(r.e.document().layer(two).is_none() && r.e.layer() == one);
    // greyed with the layer below hidden
    let three = r.e.add_layer();
    r.e.set_layer_visible(one, false);
    assert_eq!((r.e.layer(), row(&r).expect("the row").hit), (three, None));
    r.e.set_layer_visible(one, true);
    // the strip's list: every shown layer's picture on a new one
    let lines = simple::layer_menu();
    let add = lines.iter().find(|l| l.0 == "Add merged layer").and_then(|l| l.1).expect("it works");
    let n = layers::layer_panel(&r.e).rows.len();
    r.ui.act(&mut r.e, &mut r.t, add);
    assert_eq!(layers::layer_panel(&r.e).rows.len(), n + 1);
}
