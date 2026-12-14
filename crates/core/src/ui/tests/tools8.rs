//! The selection tools' advanced settings (Interlock selection and image, Start from center) and
//! Delete with the object tool's lines picked, driven as the apps drive them.

use super::*;
use craftstudiopaint_engine::optools::{OpSettings, item as op};

/// The Selection area tool's rectangle in hand.
fn take_rectangle(r: &mut Rig) {
    assert!(r.e.select_tool_named("Selection area"));
    r.e.tools_mut().select_sub_tool(1);
}

fn select_tool(r: &Rig) -> craftstudiopaint_engine::optools::SelectTool {
    match r.e.tools().op() {
        Some(OpSettings::Select(s)) => s.clone(),
        other => panic!("not a selection sub tool: {other:?}"),
    }
}

#[test]
fn tools8_the_advanced_settings_show_a_selection_tools_categories_and_set_its_interlock() {
    let mut r = Rig::new(LayoutKind::Desktop);
    take_rectangle(&mut r);
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 0, tab: 1 });
    r.click(Hit::Act(Action::Advanced));
    r.frame();
    let categories = r.ui.hits.iter().filter(|h| matches!(h.1, Hit::AdvancedCategory(_))).count();
    assert_eq!(categories, 5, "Selection, Figure, Shape operation, Anti-aliasing, Correction");
    // Selection: Interlock selection and image, its eye off, a press turns it on
    r.click(Hit::AdvancedCategory(0));
    assert!(r.find(Hit::AdvancedEye(op::INTERLOCK)).is_some());
    assert!(!select_tool(&r).interlock);
    r.click(Hit::Toggle(ToggleId::Prop(op::INTERLOCK)));
    assert!(select_tool(&r).interlock);
    // with it on, a drag inside a selection moves the selection and its pixels without Ctrl
    r.click(Hit::Act(Action::AdvancedClose));
    r.e.fill_layer(Rgba::BLACK);
    let at = |r: &Rig, x: f32, y: f32| r.e.to_screen().apply(Vec2::new(x, y));
    r.e.select_all();
    let (a, b) = (at(&r, 100.0, 100.0), at(&r, 140.0, 100.0));
    r.drag((a.x, a.y), (b.x, b.y));
    assert!(r.e.selection().is_some());
    assert!(r.e.document().layer(r.e.layer()).is_some_and(|l| l.pixels.pixel(5, 5)[3] == 0), "the pixels moved");
    // Shape operation: Start from center
    r.click(Hit::Act(Action::Advanced));
    r.click(Hit::AdvancedCategory(2));
    r.click(Hit::Toggle(ToggleId::Prop(op::START_CENTRE)));
    assert!(select_tool(&r).start_centre);
    // the brush's categories again with a drawing sub tool
    r.e.select_tool_named("Pen");
    r.frame();
    let n = r.ui.hits.iter().filter(|h| matches!(h.1, Hit::AdvancedCategory(_))).count();
    assert!(n > 5, "{n}");
}

#[test]
fn tools8_delete_with_lines_picked_deletes_those_lines_alone() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Act(Action::Layer(LayerAction::NewVector)));
    let id = r.e.layer();
    let s = |r: &Rig, x: f32, y: f32| r.e.to_screen().apply(Vec2::new(x, y));
    // two straight lines of the figure tool
    for y in [400.0, 700.0] {
        let (a, b) = (s(&r, 100.0, y), s(&r, 900.0, y));
        assert!(r.e.figure_begin(a, crate::editor::figures::STRAIGHT));
        r.e.ruler_to(b);
        r.e.ruler_end();
    }
    let lines = |r: &Rig| r.e.document().layer(id).map_or(0, |l| l.strokes.len());
    assert_eq!(lines(&r), 2);
    // the second picked with the object tool
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Operation").expect("the operation tool") as u8;
    r.click(Hit::Tool(slot));
    let on = s(&r, 500.0, 700.0);
    r.click_at(on.x, on.y);
    assert_eq!(r.e.picked().map(|p| p.lines.clone()), Some(vec![1]));
    let kept = r.e.document().layer(id).and_then(|l| l.strokes.first().cloned()).expect("a line");
    // Edit › Delete: that line alone, one step, the picks let go
    let steps = r.e.history_done();
    r.ui.act(&mut r.e, &mut r.t, Action::Clear);
    assert_eq!(lines(&r), 1);
    assert_eq!(r.e.document().layer(id).and_then(|l| l.strokes.first().cloned()), Some(kept));
    assert_eq!(r.e.history_done(), steps + 1);
    assert!(r.e.picked().is_none());
    // back with undo; nothing picked, Delete clears the layer as before
    assert!(r.e.undo());
    assert_eq!(lines(&r), 2);
    r.ui.act(&mut r.e, &mut r.t, Action::Clear);
    assert_eq!(lines(&r), 0);
}

#[test]
fn tools8_the_canvas_menu_while_bending_a_mesh_is_the_transforms_with_its_modes_greyed() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let mut p = r.e.prefs().clone();
    p.modifier_keys.replace(None, crate::modkeys::RIGHT_CLICK, &[crate::modkeys::Process::ShowMenu]);
    r.e.set_prefs(p);
    let c = r.ui.canvas_rect();
    let m = (c.x + c.w / 2.0, c.y + c.h / 2.0);
    r.drag((m.0 - 80.0, m.1 - 40.0), (m.0 + 80.0, m.1 + 40.0));
    r.ui.act(&mut r.e, &mut r.t, Action::Transform(7));
    assert!(r.e.transform_mesh().is_some());
    r.t.buttons = crate::modkeys::RIGHT_CLICK;
    r.click_at(m.0, m.1);
    r.t.buttons = 0;
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(CANVAS_MENU), "the canvas's menu is open");
    let items = build::menu_items(&r.ui, &r.e, CANVAS_MENU);
    let words: Vec<&str> = items.iter().map(|i| if i.separator { "-" } else { i.label.as_str() }).collect();
    assert_eq!(
        words,
        [
            "Undo",
            "Redo",
            "-",
            "Scale/Rotate...",
            "Scale...",
            "Rotate...",
            "-",
            "Free Transform(D)...",
            "Distort...",
            "Skew(P)...",
            "Perspective...",
            "-",
            "Flip Horizontal...",
            "Flip Vertical...",
            "-",
            "OK(F)",
            "Cancel"
        ]
    );
    // the modes and flips greyed (leaving the mesh: not built); OK and Cancel lit
    let lit: Vec<&str> = items.iter().filter(|i| i.enabled).map(|i| i.label.as_str()).collect();
    assert!(lit.iter().all(|l| ["Undo", "Redo", "OK(F)", "Cancel"].contains(l)), "{lit:?}");
    assert!(lit.contains(&"OK(F)") && lit.contains(&"Cancel"));
    let i = items.iter().position(|i| i.label == "Cancel").unwrap();
    r.click(Hit::MenuItem(i as u8, None));
    assert!(!r.e.transforming());
}
