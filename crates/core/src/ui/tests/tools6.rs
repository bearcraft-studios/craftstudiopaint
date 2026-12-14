//! A press set to Show Menu opening the canvas's menu, and what its lines do, driven as the apps
//! drive them.

use super::*;
use crate::editor::transforming::TransformMode;
use crate::modkeys::{self, Process};

/// The right button set to Show Menu.
fn right_shows_menu(r: &mut Rig) {
    let mut p = r.e.prefs().clone();
    p.modifier_keys.replace(None, modkeys::RIGHT_CLICK, &[Process::ShowMenu]);
    r.e.set_prefs(p);
}

/// A right click at `at` (the button let go after).
fn right_click(r: &mut Rig, at: (f32, f32)) {
    r.t.buttons = modkeys::RIGHT_CLICK;
    r.click_at(at.0, at.1);
    r.t.buttons = 0;
}

/// The open canvas menu's lines' words (separators as "-").
fn lines(r: &Rig) -> Vec<String> {
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(CANVAS_MENU), "the canvas's menu is open");
    build::menu_items(&r.ui, &r.e, CANVAS_MENU)
        .into_iter()
        .map(|i| if i.separator { "-".to_owned() } else { i.label })
        .collect()
}

/// Line `label` of the open canvas menu chosen.
fn choose(r: &mut Rig, label: &str) {
    let items = build::menu_items(&r.ui, &r.e, CANVAS_MENU);
    let i = items.iter().position(|i| i.label == label).unwrap_or_else(|| panic!("{label} isn't a line"));
    r.click(Hit::MenuItem(i as u8, None));
}

fn middle(r: &Rig) -> (f32, f32) {
    let c = r.ui.canvas_rect();
    (c.x + c.w / 2.0, c.y + c.h / 2.0)
}

#[test]
fn tools6_show_menu_opens_the_canvas_menu_where_the_press_was() {
    let mut r = Rig::new(LayoutKind::Desktop);
    right_shows_menu(&mut r);
    let m = middle(&r);
    right_click(&mut r, m);
    // nothing drawn; the menu's top left corner at the press
    assert!(!r.e.can_undo());
    let open = r.ui.menu.expect("a menu");
    assert_eq!((open.anchor.x, open.anchor.bottom()), m);
    assert_eq!(
        lines(&r),
        [
            "Undo",
            "Redo",
            "-",
            "Cut",
            "Copy",
            "Paste",
            "Paste to shown position",
            "Delete",
            "Fill",
            "-",
            "Scale/Rotate...",
            "Free Transform(D)...",
            "-",
            "Select All"
        ]
    );
    // its lines do what the Edit menu's do: Select All selects the canvas
    choose(&mut r, "Select All");
    assert!(r.ui.menu.is_none());
    assert!(r.e.selection().is_some());
    // the tablet app's words leave the letter out
    let mut t = Rig::tablet(1280.0, 800.0);
    right_shows_menu(&mut t);
    let m = middle(&t);
    right_click(&mut t, m);
    assert!(lines(&t).iter().any(|l| l == "Free Transform..."));
}

#[test]
fn tools6_the_canvas_menu_while_transforming_changes_the_mode_and_flips() {
    let mut r = Rig::new(LayoutKind::Desktop);
    right_shows_menu(&mut r);
    let m = middle(&r);
    r.drag((m.0 - 80.0, m.1 - 40.0), (m.0 + 80.0, m.1 + 40.0));
    r.ui.act(&mut r.e, &mut r.t, Action::Transform(0));
    assert!(r.e.transforming());
    right_click(&mut r, m);
    assert_eq!(
        lines(&r),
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
    choose(&mut r, "Distort...");
    assert_eq!(r.e.transform_mode(), Some(TransformMode::Distort));
    right_click(&mut r, m);
    choose(&mut r, "Scale/Rotate...");
    assert_eq!(r.e.transform_mode(), Some(TransformMode::ScaleRotate));
    right_click(&mut r, m);
    choose(&mut r, "Flip Horizontal...");
    // mirrored: the picture's top left corner now right of its top right
    assert!(r.e.transform_state().is_some_and(|(p, _, _)| p.corners()[0].x > p.corners()[1].x));
    right_click(&mut r, m);
    choose(&mut r, "OK(F)");
    assert!(!r.e.transforming());
}

#[test]
fn tools6_the_canvas_menu_while_bending_a_mesh_is_short() {
    let mut r = Rig::new(LayoutKind::Desktop);
    right_shows_menu(&mut r);
    let m = middle(&r);
    r.drag((m.0 - 80.0, m.1 - 40.0), (m.0 + 80.0, m.1 + 40.0));
    r.ui.act(&mut r.e, &mut r.t, Action::Transform(7));
    assert!(r.e.transform_mesh().is_some());
    right_click(&mut r, m);
    assert_eq!(lines(&r), ["Undo", "Redo", "-", "OK(F)", "Cancel"]);
    choose(&mut r, "Cancel");
    assert!(!r.e.transforming());
}

/// The chosen layer's pixel's opacity at canvas pixel (x, y).
fn opacity(r: &Rig, x: u32, y: u32) -> u8 {
    r.e.document().layer(r.e.layer()).map_or(0, |l| l.pixels.pixel(x, y)[3])
}

#[test]
fn tools6_ctrl_drags_the_selection_with_its_pixels_as_one_step() {
    use crate::touch::HeldKeys;
    use craftstudiopaint_engine::geom::Vec2;
    let mut r = Rig::new(LayoutKind::Desktop);
    take_sub(&mut r.e, "Selection area", "Rectangle");
    let m = r.e.to_screen();
    let s = |x: f32, y: f32| {
        let p = m.apply(Vec2::new(x, y));
        (p.x, p.y)
    };
    // a rectangle selected and filled
    r.drag(s(100.0, 100.0), s(300.0, 200.0));
    r.ui.act(&mut r.e, &mut r.t, Action::Fill);
    let b0 = r.e.selection().expect("a selection").bounds;
    assert!(opacity(&r, 120, 120) > 0 && opacity(&r, 380, 240) == 0);
    // Ctrl held (as shipped: Interlock selection and image), a drag (from outside it: where it
    // starts doesn't count)
    r.t.set_keys(&mut r.e, HeldKeys { ctrl: true, ..HeldKeys::default() });
    r.drag(s(500.0, 400.0), s(600.0, 450.0));
    r.t.set_keys(&mut r.e, HeldKeys::default());
    let b1 = r.e.selection().expect("still a selection").bounds;
    assert_eq!((b1.x0 - b0.x0, b1.y0 - b0.y0, b1.x1 - b0.x1, b1.y1 - b0.y1), (100, 50, 100, 50));
    assert_eq!(opacity(&r, 120, 120), 0, "the place the pixels left is empty");
    assert!(opacity(&r, 380, 240) > 0, "the pixels went with the selection");
    assert!(!r.e.transforming());
    // one step takes both back
    assert!(r.e.undo());
    assert!(opacity(&r, 120, 120) > 0 && opacity(&r, 380, 240) == 0);
    assert_eq!(r.e.selection().map(|s| s.bounds), Some(b0));
    // with nothing selected a Ctrl drag selects as usual, nothing moved
    r.ui.act(&mut r.e, &mut r.t, Action::Deselect);
    r.t.set_keys(&mut r.e, HeldKeys { ctrl: true, ..HeldKeys::default() });
    r.drag(s(500.0, 400.0), s(600.0, 500.0));
    r.t.set_keys(&mut r.e, HeldKeys::default());
    assert!(opacity(&r, 120, 120) > 0 && opacity(&r, 550, 450) == 0);
    assert!(r.e.selection().is_some_and(|s| s.bounds != b0));
}
