//! Several layers chosen, and folders, from the interface: rows dragged together, what is greyed, and the
//! size sliders with the liquify tool in hand.

use craftstudiopaint_engine::document::LayerId;
use craftstudiopaint_engine::geom::IRect;

use super::super::build::{self, command_enabled};
use super::super::{LAYER_MENU, menus};
use super::*;

const LAYER: Hit = Hit::StripIcon { side: Side::Right, col: 0, booth: 1, tab: 0 };

fn event(r: &mut Rig, kind: PointerKind, phase: Phase, (x, y): (f32, f32)) {
    r.clock += 0.01;
    let ev = PointerEvent::new(1, phase, kind, x, y, 1.0, 0.0, r.clock);
    if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
        r.t.handle(&mut r.e, ev);
    }
    r.frame();
}

/// Four layers, the first three to be chosen, and a folder on top.
fn four(r: &mut Rig) -> ([LayerId; 3], LayerId, LayerId) {
    let a = r.e.layer();
    let b = r.e.add_layer();
    let c = r.e.add_layer();
    let other = r.e.add_layer();
    let f = r.e.add_folder();
    r.e.select_layer(b);
    assert!(r.e.toggle_selected(a) && r.e.toggle_selected(c));
    ([a, b, c], other, f)
}

fn held(r: &Rig, f: LayerId) -> Vec<LayerId> {
    r.e.document().layer(f).unwrap().children.iter().map(|l| l.id).collect()
}

fn top(r: &Rig) -> Vec<LayerId> {
    r.e.document().layers.iter().map(|l| l.id).collect()
}

/// Drags row `from` to `to` with a `kind` of pointer (a finger holds it first).
fn drag_row(r: &mut Rig, kind: PointerKind, from: (f32, f32), to: (f32, f32)) {
    event(r, kind, Phase::Down, from);
    if kind == PointerKind::Touch {
        r.clock += 0.6;
        assert!(r.ui.held_menu(&mut r.e, r.clock), "its menu opens while it is held");
        assert_eq!(r.ui.menu.map(|m| m.menu), Some(LAYER_MENU));
    }
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        event(r, kind, Phase::Move, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    assert!(r.ui.menu.is_none() && r.ui.layer_drag.is_some(), "{kind:?}");
    event(r, kind, Phase::Up, to);
    assert!(r.ui.layer_drag.is_none() && r.ui.menu.is_none());
}

#[test]
fn the_rows_chosen_are_dragged_into_a_folder_and_out_together() {
    for kind in [PointerKind::Mouse, PointerKind::Pen, PointerKind::Touch] {
        let mut r = Rig::tablet(1024.0, 900.0);
        let at = r.find(LAYER).unwrap();
        event(&mut r, PointerKind::Touch, Phase::Down, at);
        event(&mut r, PointerKind::Touch, Phase::Up, at);
        let ([a, b, c], other, f) = four(&mut r);
        let steps = r.e.history_done();
        let from = r.find(Hit::LayerRow(b)).unwrap();
        let to = r.find(Hit::LayerRow(f)).unwrap();
        drag_row(&mut r, kind, from, to);
        assert_eq!(held(&r, f), vec![a, b, c], "{kind:?}: all of them, in their order");
        assert_eq!((top(&r), r.e.history_done()), (vec![other, f], steps + 1));
        assert_eq!(r.e.selected_layers(), vec![a, b, c], "they stay chosen");
        assert!(r.e.undo());
        assert_eq!((held(&r, f), top(&r)), (vec![], vec![a, b, c, other, f]));
        assert!(r.e.redo());
        assert_eq!(held(&r, f), vec![a, b, c]);
        // and out again, under the lowest
        let from = r.find(Hit::LayerRow(c)).unwrap();
        let last = r.rect(Hit::LayerRow(other));
        drag_row(&mut r, kind, from, (last.x + last.w / 2.0, last.bottom() - 2.0));
        assert_eq!((held(&r, f), top(&r)), (vec![], vec![a, b, c, other, f]), "{kind:?}");
        assert_eq!(r.e.history_done(), steps + 2);
        // a row not chosen goes alone
        let from = r.find(Hit::LayerRow(other)).unwrap();
        let to = r.find(Hit::LayerRow(f)).unwrap();
        drag_row(&mut r, kind, from, to);
        assert_eq!(held(&r, f), vec![other]);
    }
}

#[test]
fn a_folders_transform_is_greyed_only_when_nothing_in_it_can_be_changed() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let id = r.e.layer();
    for (x, y) in (300..360).flat_map(|y| (200..300).map(move |x| (x, y))) {
        r.e.document_for_test().layer_mut(id).unwrap().pixels.set_pixel(x, y, [0, 0, 0, 255]);
    }
    let f = r.e.add_folder();
    let on = |r: &Rig, a: Action| {
        let bar = command_enabled(&r.ui, &r.e, a);
        fn find(items: &[menus::Item], a: &Action) -> Option<bool> {
            items.iter().find_map(|i| if i.action.as_ref() == Some(a) { Some(i.enabled) } else { find(&i.sub, a) })
        }
        let menu = find(&build::menu_items(&r.ui, &r.e, 1), &a);
        assert!(menu.is_none_or(|m| m == bar), "{a:?}: the menu's line as the button");
        bar
    };
    // an empty folder: nothing to change
    assert_eq!(r.e.layer(), f);
    assert!(!on(&r, Action::Transform(0)) && !on(&r, Action::Clear));
    // the layer put in: the button works, and its box goes round what the folder holds
    assert!(r.e.move_layer_to(id, f, craftstudiopaint_engine::document::Drop::Into));
    assert!(r.e.select_layer(f));
    for a in [Action::Transform(0), Action::Transform(3), Action::Transform(7), Action::Transform(10), Action::Clear] {
        assert!(on(&r, a), "{a:?}");
    }
    r.ui.act(&mut r.e, &mut r.t, Action::Transform(0));
    assert!(r.e.transforming());
    r.e.transform_set(|p, _, _| p.offset = Vec2::new(50.0, 0.0));
    assert!(r.e.transform_commit());
    let there = |r: &Rig| r.e.document().layer(id).unwrap().pixels.painted_bounds();
    assert_eq!(there(&r), IRect::new(250, 300, 350, 360));
    // a locked layer and a free one chosen: still on; the locked one alone: greyed
    let free = r.e.add_layer();
    assert!(r.e.select_layer(id) && r.e.toggle_layer_flag(crate::editor::LayerFlag::Lock));
    assert!(!on(&r, Action::Transform(0)) && !on(&r, Action::Fill));
    assert!(r.e.toggle_selected(free));
    assert!(on(&r, Action::Transform(0)) && on(&r, Action::Fill));
    assert!(r.e.select_layer(f));
    assert!(!on(&r, Action::Transform(0)), "all it holds is locked");
}

#[test]
fn the_size_sliders_are_the_liquify_tools_own_while_it_is_in_hand() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Tool(1));
    let brush = r.e.settings().size_px();
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Liquify").unwrap() as u8;
    r.click(Hit::Tool(slot));
    assert_eq!(r.t.mode, ToolMode::Liquify);
    // the slider stands where the tool's own size is
    assert_eq!(r.e.tool_size(), r.e.liquify().size);
    let track = r.rect(Hit::Slider(SliderId::BrushSize));
    let x = track.x + track.w / 2.0;
    r.drag((x, track.y + track.h / 2.0), (x, track.y + track.h * 0.3));
    let large = r.e.liquify().size;
    assert!(large > 100.0 && r.e.settings().size_px() == brush, "{large}");
    // a drag on the canvas now reaches as far as it says, at the next press
    let id = r.e.layer();
    let reach = |r: &mut Rig, size: f32| {
        r.e.set_tool_size(size);
        let l = r.e.document_for_test().layer_mut(id).unwrap();
        l.pixels = craftstudiopaint_engine::raster::Raster::new(1600, 1200);
        for (x, y) in (100..1100).flat_map(|y| (790..810).map(move |x| (x, y))) {
            l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
        }
        let was = l.pixels.clone();
        drag_canvas(r, &[(700.0, 600.0), (760.0, 600.0), (860.0, 600.0)]);
        let now = &r.e.document().layer(id).unwrap().pixels;
        (0..1200u32).filter(|y| (700..900).step_by(3).any(|x| now.pixel(x, *y) != was.pixel(x, *y))).count()
    };
    let (small, wide) = (reach(&mut r, 80.0), reach(&mut r, 800.0));
    assert!(small > 20 && small <= 90 && wide > small * 3, "{small} and {wide} rows changed");
    // the size keys, the presets and the largest size are its too
    r.e.set_tool_size(20.0);
    assert!(
        r.ui.key(&mut r.e, &mut r.t, "]", false, false, false) || crate::commands::run(&mut r.e, Command::BrushSizeUp)
    );
    assert!(r.e.liquify().size > 20.0 && r.e.settings().size_px() == brush);
    let track = r.rect(Hit::Slider(SliderId::BrushSize));
    r.drag((x, track.y + track.h / 2.0), (x, track.y - 10.0));
    assert!(r.e.liquify().size > 1500.0, "{}", r.e.liquify().size);
    // the pen again: the brush's own size, as it was
    r.click(Hit::Tool(1));
    assert_eq!((r.e.tool_size(), r.e.settings().size_px()), (brush, brush));
}
