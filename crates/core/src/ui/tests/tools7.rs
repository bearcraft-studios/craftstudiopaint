//! Edit › Transform's words and the object tool's canvas menus, driven as the apps drive the
//! menus.

use super::*;
use crate::modkeys::{self, Process};
use crate::ui::canvas_menu::words;

/// Edit › Transform's lines as the desktop's menus hold them: each line's name, its access letter
/// and whether it opens more ("..."); `None` a separator.
const TRANSFORM_LINES: [Option<(&str, char, bool)>; 18] = [
    Some(("Scale/Rotate", 's', true)),
    Some(("Scale", 'e', true)),
    Some(("Rotate", 'r', true)),
    None,
    Some(("Free Transform", 'd', true)),
    Some(("Distort", 'i', true)),
    Some(("Skew", 'p', true)),
    Some(("Perspective", 't', true)),
    None,
    Some(("Flip Horizontal", 'h', true)),
    Some(("Flip Vertical", 'v', true)),
    None,
    Some(("Mesh Transformation", 'm', true)),
    None,
    Some(("Puppet warp", 'p', true)),
    None,
    Some(("OK", 'f', true)),
    Some(("Cancel", 'c', true)),
];

/// Edit › Transform's lines as shown (separators as "-"), and whether each is lit.
fn transform_lines(e: &Editor, desktop: bool) -> Vec<(String, bool)> {
    let edit = menus::items(1, e, LayoutKind::Desktop, desktop, &menus::FileInfo::default());
    let transform = edit.into_iter().find(|i| i.label == "Transform").expect("Edit › Transform");
    transform
        .sub
        .into_iter()
        .map(|i| if i.separator { ("-".to_owned(), false) } else { (i.label, i.enabled) })
        .collect()
}

#[test]
fn tools7_edit_transforms_lines_read_with_their_letters_and_dots() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.fill_layer(Rgba::BLACK);
    let want: Vec<String> =
        TRANSFORM_LINES.iter().map(|l| l.map_or("-".to_owned(), |(name, key, more)| words(name, key, more))).collect();
    let shown: Vec<String> = transform_lines(&r.e, true).into_iter().map(|(l, _)| l).collect();
    assert_eq!(shown, want);
    // the four that differ from their names
    for l in ["Free Transform(D)...", "Skew(P)...", "OK(F)...", "Cancel..."] {
        assert!(shown.iter().any(|s| s == l), "{l}");
    }
    // OK and Cancel are greyed until a transform is under way, and lit while it is
    let lit = |r: &Rig, l: &str| transform_lines(&r.e, true).into_iter().find(|(s, _)| s == l).map(|(_, on)| on);
    assert_eq!((lit(&r, "OK(F)..."), lit(&r, "Cancel...")), (Some(false), Some(false)));
    r.ui.act(&mut r.e, &mut r.t, Action::Transform(3));
    assert!(r.e.transforming());
    assert_eq!((lit(&r, "OK(F)..."), lit(&r, "Cancel...")), (Some(true), Some(true)));
    assert_eq!(lit(&r, "Free Transform(D)..."), Some(false));
    // they still keep and call off
    let edit = menus::items(1, &r.e, LayoutKind::Desktop, true, &menus::FileInfo::default());
    let ok = edit.iter().flat_map(|i| i.sub.iter()).find(|i| i.label == "OK(F)...").and_then(|i| i.action);
    assert_eq!(ok, Some(Action::TransformOk));
    r.ui.act(&mut r.e, &mut r.t, Action::TransformCancel);
    assert!(!r.e.transforming());
    // the tablet app's words leave the letters out
    let tablet: Vec<String> = transform_lines(&r.e, false).into_iter().map(|(l, _)| l).collect();
    assert!(tablet.iter().all(|l| !l.contains('(')), "{tablet:?}");
    for l in ["Free Transform...", "Skew...", "OK...", "Cancel...", "Puppet warp..."] {
        assert!(tablet.iter().any(|s| s == l), "{l}: {tablet:?}");
    }
}

/// The right button set to Show Menu, for every tool and for the object tool (whose own setting
/// for it is "the tool's own use" as shipped).
fn right_shows_menu(r: &mut Rig) {
    let mut p = r.e.prefs().clone();
    p.modifier_keys.replace(None, modkeys::RIGHT_CLICK, &[Process::ShowMenu]);
    let object = modkeys::kind_in_hand(&r.e, ToolMode::Operation(0));
    p.modifier_keys.replace(object, modkeys::RIGHT_CLICK, &[Process::ShowMenu]);
    r.e.set_prefs(p);
}

/// A right click at screen point `at` (the button let go after).
fn right_click(r: &mut Rig, at: Vec2) {
    r.t.buttons = modkeys::RIGHT_CLICK;
    r.click_at(at.x, at.y);
    r.t.buttons = 0;
}

/// The open canvas menu's lines' words (separators as "-") and whether each is lit.
fn menu_lines(r: &Rig) -> Vec<(String, bool)> {
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(CANVAS_MENU), "the canvas's menu is open");
    build::menu_items(&r.ui, &r.e, CANVAS_MENU)
        .into_iter()
        .map(|i| if i.separator { ("-".to_owned(), false) } else { (i.label, i.enabled) })
        .collect()
}

fn words_of(v: &[(String, bool)]) -> Vec<&str> {
    v.iter().map(|(l, _)| l.as_str()).collect()
}

fn lit(v: &[(String, bool)], label: &str) -> bool {
    v.iter().find(|(l, _)| l == label).unwrap_or_else(|| panic!("{label} isn't a line")).1
}

/// Line `label` of the open canvas menu chosen.
fn choose(r: &mut Rig, label: &str) {
    let items = build::menu_items(&r.ui, &r.e, CANVAS_MENU);
    let i = items.iter().position(|i| i.label == label).unwrap_or_else(|| panic!("{label} isn't a line"));
    r.click(Hit::MenuItem(i as u8, None));
}

/// The operation tool's object sub tool taken.
fn take_object(r: &mut Rig) {
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Operation").expect("the operation tool") as u8;
    r.click(Hit::Tool(slot));
    assert_eq!(r.t.mode, ToolMode::Operation(0));
}

/// The edit lines after a menu's own: Undo, Redo, then Cut to Delete.
const EDIT_TAIL: [&str; 9] = ["-", "Undo", "Redo", "-", "Cut", "Copy", "Paste", "Paste to shown position", "Delete"];

#[test]
fn tools7_the_object_tools_menu_works_on_the_vector_line_under_the_press() {
    let mut r = Rig::new(LayoutKind::Desktop);
    right_shows_menu(&mut r);
    r.click(Hit::Act(Action::Layer(LayerAction::NewVector)));
    let id = r.e.layer();
    let s = |r: &Rig, x: f32, y: f32| r.e.to_screen().apply(Vec2::new(x, y));
    // a straight line of the figure tool: its ends its only control points
    let (a, b) = (s(&r, 100.0, 700.0), s(&r, 900.0, 700.0));
    assert!(r.e.figure_begin(a, crate::editor::figures::STRAIGHT));
    r.e.ruler_to(b);
    r.e.ruler_end();
    take_object(&mut r);
    let on = s(&r, 500.0, 700.0);
    r.click_at(on.x, on.y);
    assert_eq!(r.e.picked().map(|p| p.lines.clone()), Some(vec![0]));
    let stroke = |r: &Rig, i: usize| r.e.document().layer(id).and_then(|l| l.strokes.get(i).cloned()).expect("a line");
    let points = |r: &Rig| stroke(r, 0).controls().len();
    // the line's place farthest from its control points (on the screen)
    let m = r.e.to_screen();
    let line = stroke(&r, 0);
    let screen = |q: &craftstudiopaint_engine::stroke::PathPoint| m.apply(Vec2::new(q.x, q.y));
    let controls = line.controls();
    let far = line
        .path
        .iter()
        .map(|q| {
            let d = controls.iter().filter_map(|c| line.path.get(*c)).map(|c| screen(c).distance(screen(q)));
            (screen(q), d.fold(f32::MAX, f32::min))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("a path");
    let reach = crate::editor::object::OBJECT_REACH * r.e.viewport().density;
    assert!(far.1 > reach * 2.0, "a place between the points ({} px)", far.1);
    let p = far.0;
    // the menu there: the control point lines first (read), Add lit, the others greyed (no point
    // there)
    right_click(&mut r, p);
    let v = menu_lines(&r);
    let mut want = vec!["Add control point", "Delete control point(V)", "Switch corner", "Split line(D)"];
    want.extend(EDIT_TAIL);
    assert_eq!(words_of(&v), want);
    assert!(lit(&v, "Add control point"));
    assert!(!lit(&v, "Delete control point(V)") && !lit(&v, "Switch corner") && !lit(&v, "Split line(D)"));
    // added there, as the control point tool's press adds one: one step
    let n = points(&r);
    let steps = r.e.history_done();
    choose(&mut r, "Add control point");
    assert!(r.ui.menu.is_none());
    assert_eq!(points(&r), n + 1);
    assert_eq!(r.e.history_done(), steps + 1);
    // on the new point: the other three lit; its corner switched, then the line split there
    right_click(&mut r, p);
    let v = menu_lines(&r);
    assert!(lit(&v, "Delete control point(V)") && lit(&v, "Switch corner") && lit(&v, "Split line(D)"));
    let before = stroke(&r, 0);
    choose(&mut r, "Switch corner");
    assert!(*stroke(&r, 0) != *before, "the corner switched");
    right_click(&mut r, p);
    choose(&mut r, "Split line(D)");
    assert_eq!(r.e.document().layer(id).map(|l| l.strokes.len()), Some(2));
    // both parts stay picked
    assert_eq!(r.e.picked().map(|p| p.lines.clone()), Some(vec![0, 1]));
    // back to one line, its point deleted again
    assert!(r.e.undo());
    assert_eq!(r.e.document().layer(id).map(|l| l.strokes.len()), Some(1));
    right_click(&mut r, p);
    choose(&mut r, "Delete control point(V)");
    assert_eq!(points(&r), n);
    // off the line: the four greyed, the edit lines as the Edit menu's
    let off = s(&r, 500.0, 300.0);
    right_click(&mut r, off);
    let v = menu_lines(&r);
    assert!(v.iter().take(4).all(|(_, on)| !on));
    assert!(lit(&v, "Undo") && lit(&v, "Delete"));
    r.ui.menu = None;
    // with the pen in hand the plain menu
    r.click(Hit::Tool(1));
    right_click(&mut r, p);
    assert_eq!(menu_lines(&r).first().map(|(l, _)| l.as_str()), Some("Undo"));
}

#[test]
fn tools7_the_object_tools_menu_on_a_perspective_ruler_deletes_and_fixes_where_pressed() {
    use craftstudiopaint_engine::rulers::Ruler;
    let mut r = Rig::new(LayoutKind::Desktop);
    right_shows_menu(&mut r);
    assert!(r.e.create_perspective(1, true));
    take_object(&mut r);
    let ruler = |r: &Rig| {
        r.e.document()
            .layer(r.e.layer())
            .and_then(|l| l.rulers.iter().find(|q| matches!(q, Ruler::Perspective { .. })).cloned())
            .expect("the ruler")
    };
    let Ruler::Perspective { points, guides, .. } = ruler(&r) else { panic!("not a perspective ruler") };
    let m = r.e.to_screen();
    let vp = m.apply(points[0]);
    // on the vanishing point: the ruler's lines (read), with their letters
    right_click(&mut r, vp);
    let v = menu_lines(&r);
    let mut want = vec![
        "Add vanishing point",
        "Delete vanishing point",
        "Add guide",
        "Delete guide(M)",
        "Fix vanishing point(K)",
        "Infinitize(L)",
        "Enable snapping to vanishing point",
        "-",
        "Fix eye level",
        "Horizontalize eye level",
    ];
    want.extend(EDIT_TAIL);
    assert_eq!(words_of(&v), want);
    assert!(lit(&v, "Delete vanishing point") && lit(&v, "Fix vanishing point(K)"));
    assert!(!lit(&v, "Delete guide(M)") && !lit(&v, "Add vanishing point"));
    // fixed there (one step)
    choose(&mut r, "Fix vanishing point(K)");
    let Ruler::Perspective { flags, .. } = ruler(&r) else { panic!("not a perspective ruler") };
    assert!(flags.points.first().is_some_and(|f| f.fixed), "{flags:?}");
    // on a guide, halfway out from the point: Delete guide takes that guide away
    let (k, g) = guides[0];
    let on = m.apply(points[usize::from(k)] + (g - points[usize::from(k)]) * 0.7);
    right_click(&mut r, on);
    let v = menu_lines(&r);
    assert!(lit(&v, "Delete guide(M)") && !lit(&v, "Delete vanishing point"));
    choose(&mut r, "Delete guide(M)");
    let Ruler::Perspective { guides: left, .. } = ruler(&r) else { panic!("not a perspective ruler") };
    assert_eq!(left.len(), guides.len() - 1);
    // away from the ruler (a raster layer): the plain menu
    let away = m.apply(Vec2::new(100.0, 100.0));
    right_click(&mut r, away);
    assert_eq!(menu_lines(&r).first().map(|(l, _)| l.as_str()), Some("Undo"));
}

#[test]
fn tools7_the_object_tools_menu_on_a_frame_border_greys_its_point_lines() {
    let mut r = Rig::new(LayoutKind::Desktop);
    right_shows_menu(&mut r);
    r.e.new_frame_folder("Frame 1", true, 3.0);
    assert!(r.e.chosen_frame().is_some());
    take_object(&mut r);
    let c = r.ui.canvas_rect();
    let middle = Vec2::new(c.x + c.w / 2.0, c.y + c.h / 2.0) * r.ui.density;
    right_click(&mut r, middle);
    let v = menu_lines(&r);
    let mut want = vec!["Add control point", "Delete control point(V)", "Switch corner"];
    want.extend(EDIT_TAIL);
    assert_eq!(words_of(&v), want);
    assert!(v.iter().take(3).all(|(_, on)| !on));
}

#[test]
fn tools7_puppet_warps_canvas_menu_has_no_modes() {
    let mut r = Rig::new(LayoutKind::Desktop);
    right_shows_menu(&mut r);
    r.e.fill_layer(Rgba::BLACK);
    r.ui.act(&mut r.e, &mut r.t, Action::Transform(10));
    assert!(r.e.transform_puppet().is_some());
    let c = r.ui.canvas_rect();
    let middle = Vec2::new(c.x + c.w / 2.0, c.y + c.h / 2.0) * r.ui.density;
    right_click(&mut r, middle);
    assert_eq!(words_of(&menu_lines(&r)), ["Undo", "Redo", "-", "OK(F)", "Cancel"]);
}
