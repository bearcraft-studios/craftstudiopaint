//! The object tool's canvas menu on a perspective ruler: its points picked by presses, Enable
//! snapping to vanishing point, Add guide, Fix eye level and Horizontalize eye level, driven as
//! the apps drive the menu.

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

/// The open canvas menu's lines: words, lit, ticked.
fn menu_lines(r: &Rig) -> Vec<(String, bool, bool)> {
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(CANVAS_MENU), "the canvas's menu is open");
    build::menu_items(&r.ui, &r.e, CANVAS_MENU)
        .into_iter()
        .map(|i| if i.separator { ("-".to_owned(), false, false) } else { (i.label, i.enabled, i.checked) })
        .collect()
}

fn line(v: &[(String, bool, bool)], label: &str) -> (bool, bool) {
    v.iter().find(|(l, ..)| l == label).map(|(_, on, tick)| (*on, *tick)).unwrap_or_else(|| panic!("{label}: {v:?}"))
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

const SNAP: &str = "Enable snapping to vanishing point";

#[test]
fn tools9_the_menu_switches_a_picked_points_snapping_and_adds_guides_to_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    right_shows_menu(&mut r);
    assert!(r.e.create_perspective(2, true));
    take_object(&mut r);
    let m = r.e.to_screen();
    let Ruler::Perspective { points, guides, .. } = ruler(&r) else { panic!() };
    let (w, h) = r.e.document().size();
    let away = m.apply(Vec2::new(w as f32 * 0.4, h as f32 * 0.8));
    // the menu on the ruler with nothing picked: snapping and Add guide greyed, the eye level's
    // lines lit
    right_click(&mut r, m.apply(points[1]));
    let v = menu_lines(&r);
    assert_eq!(line(&v, SNAP), (false, false));
    assert_eq!(line(&v, "Add guide"), (false, false));
    assert_eq!(line(&v, "Fix eye level"), (true, false));
    assert!(line(&v, "Horizontalize eye level").0);
    assert!(line(&v, "Add vanishing point").0, "lit on the ruler");
    r.ui.menu = None;
    // a press on the second point picks it: the menu (even away from the ruler) acts on it
    let at = m.apply(points[1]);
    r.click_at(at.x, at.y);
    assert_eq!(r.e.perspective_picked_points(), vec![1]);
    right_click(&mut r, away);
    let v = menu_lines(&r);
    assert_eq!(line(&v, SNAP), (true, true), "lit, ticked: the point snaps");
    choose(&mut r, SNAP);
    let after = ruler(&r);
    assert!(after.point_flags(1).is_some_and(|f| !f.snap) && after.point_flags(0).is_some_and(|f| f.snap));
    right_click(&mut r, away);
    assert_eq!(line(&menu_lines(&r), SNAP), (true, false));
    choose(&mut r, "Add guide");
    let Ruler::Perspective { guides: now, .. } = ruler(&r) else { panic!() };
    assert_eq!(now.len(), guides.len() + 1);
    let (k, g) = now[guides.len()];
    assert_eq!(k, 1);
    assert!(m.apply(g).distance(away) < 0.5, "through the menu's press");
    // the tool's settings show the ruler's rows while it is picked: Fix eye level switches it
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 0, tab: 1 });
    let fix = Hit::Toggle(ToggleId::Prop(crate::panels::operation_item::PERSPECTIVE_FIX));
    r.click(fix);
    assert!(ruler(&r).level_fixed());
    r.click(fix);
    assert!(!ruler(&r).level_fixed());
    // a press away from the ruler lets the picks go
    r.click_at(away.x, away.y);
    assert!(r.e.perspective_picked_points().is_empty());
}

#[test]
fn tools9_fix_eye_level_holds_the_eye_level_and_horizontalize_levels_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    right_shows_menu(&mut r);
    assert!(r.e.create_perspective(2, true));
    take_object(&mut r);
    let m = r.e.to_screen();
    let Ruler::Perspective { points, .. } = ruler(&r) else { panic!() };
    right_click(&mut r, m.apply(points[0]));
    choose(&mut r, "Fix eye level");
    assert!(ruler(&r).level_fixed());
    right_click(&mut r, m.apply(points[0]));
    assert_eq!(line(&menu_lines(&r), "Fix eye level"), (true, true));
    r.ui.menu = None;
    // a point dragged up slides along the fixed eye level
    let (a, b) = (m.apply(points[0]), m.apply(points[0] + Vec2::new(60.0, -150.0)));
    r.drag((a.x, a.y), (b.x, b.y));
    let Ruler::Perspective { points: moved, .. } = ruler(&r) else { panic!() };
    assert!((moved[0].y - points[0].y).abs() < 0.5, "{moved:?}");
    assert!((moved[0].x - points[0].x - 60.0).abs() < 1.0, "{moved:?}");
    // freed again, the point follows the pointer off the eye level
    right_click(&mut r, m.apply(moved[0]));
    choose(&mut r, "Fix eye level");
    assert!(!ruler(&r).level_fixed());
    let (a, b) = (m.apply(moved[0]), m.apply(moved[0] + Vec2::new(0.0, -150.0)));
    r.drag((a.x, a.y), (b.x, b.y));
    let Ruler::Perspective { points: tilted, .. } = ruler(&r) else { panic!() };
    assert!((tilted[0].y - (points[0].y - 150.0)).abs() < 1.0, "{tilted:?}");
    // Horizontalize eye level: level again, one step
    right_click(&mut r, m.apply(tilted[1]));
    choose(&mut r, "Horizontalize eye level");
    let Ruler::Perspective { points: level, .. } = ruler(&r) else { panic!() };
    assert!((level[0].y - level[1].y).abs() < 1e-2, "{level:?}");
    assert!(r.e.undo());
    let Ruler::Perspective { points: back, .. } = ruler(&r) else { panic!() };
    assert_eq!(back, tilted);
}

/// A group of `n` pens brought in from a file, in hand.
fn pack(r: &mut Rig, n: usize) {
    r.e.select_tool_named("Pen");
    let pen = r.e.tools().sub_tool().clone();
    let subs = (0..n).map(|i| {
        let mut s = pen.clone();
        s.name = format!("P{i}");
        s
    });
    let subs = subs.collect();
    assert!(r.e.tools_mut().add_group("Pack", subs, Some("pack".to_owned())));
}

fn png(colour: [u8; 4]) -> std::sync::Arc<Vec<u8>> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, 20, 20);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(&colour.repeat(400)).unwrap();
    std::sync::Arc::new(out)
}

#[test]
fn each_sub_tool_of_a_group_of_hundreds_has_its_own_picture_icon_and_press() {
    use super::super::images;
    let mut r = Rig::new(LayoutKind::Desktop);
    pack(&mut r, 300);
    let subs = &r.e.tools().group().unwrap().sub_tools;
    let numbers: std::collections::BTreeSet<u64> =
        subs.iter().map(|s| images::sub_tool_picture(images::PREVIEW, s)).collect();
    assert_eq!(numbers.len(), 300, "the 257th had the first one's picture");
    // (no kind's numbers reach the next one's)
    let last = subs.last().unwrap();
    let far = |base| images::sub_tool_picture(base, last);
    assert!(far(images::PREVIEW) < images::SUB_TOOL_ICON && far(images::SUB_TOOL_ICON) < images::CEL_THUMBNAIL);
    // the last row pressed is the last sub tool, not the one 256 above it
    r.frame();
    r.ui.scroll.insert(ScrollId::SubTools, 1e6);
    r.click(Hit::SubTool(299));
    assert_eq!(r.e.tools().sub_tool().name, "P299");
    // its own icon on its group's button, not the other one's
    let group = r.e.tools().tool().unwrap().selected;
    let tool = r.e.tools().current();
    r.e.with_tools_quiet(|set| {
        let subs = &mut set.tools[tool].groups[group].sub_tools;
        subs[299].icon_picture = Some(png([250, 10, 10, 255]));
        subs[299 - 256].icon_picture = Some(png([10, 10, 250, 255]));
    });
    let id = images::sub_tool_picture(images::SUB_TOOL_ICON, r.e.tools().sub_tool());
    let shown = r.frame().shapes.iter().filter(|s| matches!(s, Shape::Image { id: i, .. } if *i == id)).count();
    assert!(shown >= 1, "the icon isn't shown");
    let px = r.ui.images.get(id, &r.e).expect("the icon").rgba;
    let middle = px.len() / 8 * 4 + 2 * (px.len() / 4).isqrt();
    assert_eq!(px.get(middle..middle + 4), Some(&[250, 10, 10, 255][..]));
}

#[test]
fn slow_strokes_pictures_wait_only_while_something_is_held() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let track = r.rect(Hit::Slider(SliderId::BrushSize));
    let (x, y) = (track.x + track.w / 2.0, track.y + track.h / 2.0);
    let held = |r: &mut Rig| {
        r.frame();
        r.ui.images.held
    };
    assert!(!held(&mut r));
    r.ev(Phase::Down, x, y);
    r.ev(Phase::Move, x, y + 20.0);
    assert!(held(&mut r));
    let revision = r.ui.shown_revision(&r.e, &r.t);
    r.ev(Phase::Up, x, y + 20.0);
    // (the app asks for the frame that draws them)
    assert_ne!(r.ui.shown_revision(&r.e, &r.t), revision);
    assert!(!held(&mut r));
}

#[test]
fn a_sub_tool_dragged_onto_another_groups_button_goes_into_that_group() {
    let mut r = Rig::new(LayoutKind::Desktop);
    pack(&mut r, 4);
    let (row, button) = (r.rect(Hit::SubTool(1)), r.rect(Hit::Group(0)));
    r.drag((row.x + 30.0, row.y + row.h / 2.0), (button.x + button.w / 2.0, button.y + button.h / 2.0));
    let t = r.e.tools().tool().unwrap();
    assert_eq!((t.selected, r.e.tools().sub_tool().name.as_str()), (0, "P1"));
    assert_eq!(t.groups[0].selected, t.groups[0].sub_tools.len() - 1);
    let left: Vec<&str> = t.groups.last().unwrap().sub_tools.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(left, ["P0", "P2", "P3"]);
}
