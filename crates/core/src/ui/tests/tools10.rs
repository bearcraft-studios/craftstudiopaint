//! The object tool's canvas menu on a perspective ruler, continued: Add vanishing point's extra
//! point at the menu's press, Delete taking nothing while the ruler's points are picked, and a
//! guide turned on a fixed eye level sliding its point along it.

use super::*;
use crate::modkeys::{self, Process};
use craftstudiopaint_engine::rulers::Ruler;

/// The right button set to Show Menu, for every tool and for the object tool.
fn right_shows_menu(r: &mut Rig) {
    let mut p = r.e.prefs().clone();
    p.modifier_keys.replace(None, modkeys::RIGHT_CLICK, &[Process::ShowMenu]);
    let object = modkeys::kind_in_hand(&r.e, ToolMode::Operation(0));
    p.modifier_keys.replace(object, modkeys::RIGHT_CLICK, &[Process::ShowMenu]);
    r.e.set_prefs(p);
}

fn right_click(r: &mut Rig, at: Vec2) {
    r.t.buttons = modkeys::RIGHT_CLICK;
    r.click_at(at.x, at.y);
    r.t.buttons = 0;
}

/// Whether the open canvas menu's line `label` is lit.
fn lit(r: &Rig, label: &str) -> bool {
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(CANVAS_MENU), "the canvas's menu is open");
    build::menu_items(&r.ui, &r.e, CANVAS_MENU)
        .into_iter()
        .find(|i| i.label == label)
        .unwrap_or_else(|| panic!("{label} isn't a line"))
        .enabled
}

fn choose(r: &mut Rig, label: &str) {
    let items = build::menu_items(&r.ui, &r.e, CANVAS_MENU);
    let i = items.iter().position(|i| i.label == label).unwrap_or_else(|| panic!("{label} isn't a line"));
    r.click(Hit::MenuItem(i as u8, None));
}

fn take_object(r: &mut Rig) {
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Operation").expect("the operation tool") as u8;
    r.click(Hit::Tool(slot));
    assert_eq!(r.t.mode, ToolMode::Operation(0));
}

fn ruler(r: &Rig) -> Ruler {
    r.e.document()
        .layer(r.e.layer())
        .and_then(|l| l.rulers.iter().find(|q| matches!(q, Ruler::Perspective { .. })).cloned())
        .expect("the ruler")
}

fn alpha(r: &Rig, x: u32, y: u32) -> u8 {
    r.e.document().layer(r.e.layer()).map_or(0, |l| l.pixels.pixel(x, y)[3])
}

#[test]
fn tools10_add_vanishing_point_puts_an_extra_point_at_the_press_and_delete_spares_the_layer() {
    let mut r = Rig::new(LayoutKind::Desktop);
    right_shows_menu(&mut r);
    assert!(r.e.create_perspective(2, true));
    r.e.fill_layer(Rgba::BLACK);
    take_object(&mut r);
    let m = r.e.to_screen();
    let Ruler::Perspective { points, guides, .. } = ruler(&r) else { panic!() };
    let (w, h) = r.e.document().size();
    let spot = Vec2::new(w as f32 * 0.3, h as f32 * 0.75);
    let away = m.apply(spot);
    // the second point picked: the menu away from the ruler is the ruler's, Add vanishing point lit
    let at = m.apply(points[1]);
    r.click_at(at.x, at.y);
    right_click(&mut r, away);
    assert!(lit(&r, "Add vanishing point"));
    let steps = r.e.history_done();
    choose(&mut r, "Add vanishing point");
    assert_eq!(r.e.history_done(), steps + 1, "one step");
    let added = ruler(&r);
    assert_eq!(added.perspective_type(), 2, "the ruler's type stays");
    let Ruler::Perspective { points: now, guides: g, .. } = &added else { panic!() };
    assert_eq!(now.len(), 3);
    assert!(m.apply(now[2]).distance(away) < 0.5, "at the menu's press: {:?}", now[2]);
    assert_eq!(g.len(), guides.len() + 2);
    assert!(g.iter().skip(guides.len()).all(|(k, _)| *k == 2));
    // Delete with the point picked and nothing selected takes nothing
    let (x, y) = (spot.x as u32, spot.y as u32);
    assert_eq!(alpha(&r, x, y), 255);
    r.ui.menu = None;
    r.ui.act(&mut r.e, &mut r.t, Action::Clear);
    assert_eq!(alpha(&r, x, y), 255, "the layer kept");
    assert_eq!(r.e.history_done(), steps + 1);
    // the picks let go: Delete clears the layer
    let off = m.apply(Vec2::new(w as f32 * 0.9, h as f32 * 0.1));
    r.click_at(off.x, off.y);
    assert!(!r.e.perspective_has_picks());
    r.ui.act(&mut r.e, &mut r.t, Action::Clear);
    assert_eq!(alpha(&r, x, y), 0);
}

#[test]
fn tools10_a_guide_turned_on_a_fixed_eye_level_slides_its_point_along_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    right_shows_menu(&mut r);
    assert!(r.e.create_perspective(2, true));
    take_object(&mut r);
    let m = r.e.to_screen();
    let Ruler::Perspective { points, guides, .. } = ruler(&r) else { panic!() };
    let (k, through) = guides[0];
    assert_eq!(k, 0);
    right_click(&mut r, m.apply(points[0]));
    choose(&mut r, "Fix eye level");
    assert!(ruler(&r).level_fixed());
    r.ui.menu = None;
    // the guide's white circle (halfway along it) dragged: the point slides along the eye level
    // to where the line from the guide's own point through the pointer meets it
    let handle = (points[0] + through) * 0.5;
    let to = handle + Vec2::new(-40.0, 30.0);
    let (a, b) = (m.apply(handle), m.apply(to));
    r.drag((a.x, a.y), (b.x, b.y));
    let Ruler::Perspective { points: moved, guides: kept, .. } = ruler(&r) else { panic!() };
    let want = Ruler::meeting(through, to, points[0], points[1]).expect("they meet");
    assert!(moved[0].distance(want) < 2.0, "{moved:?} {want:?}");
    assert!((moved[0].y - points[0].y).abs() < 1e-3, "on the eye level");
    assert_eq!(moved[1], points[1]);
    assert_eq!(kept[0], (k, through), "the guide keeps its own point");
}
