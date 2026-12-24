use craftstudiopaint_engine::document::Document;
use craftstudiopaint_engine::scene3d::{
    CAMERA_PRESETS, Follow, PERSPECTIVE_RANGE, Part, Primitive, Projection, Scene, V3,
};

use super::super::{Control, PropertyRow, find_row, operation_rows, press_button, set_property};
use super::scene_item::*;
use super::{SCENE_CATEGORIES, scene_rows, set_light_way};
use crate::editor::Editor;
use crate::editor::model3d::Pivot;

fn editor(shapes: &[Primitive]) -> Editor {
    let mut e = Editor::new(Document::new(400, 300, 72));
    for s in shapes {
        assert!(e.add_primitive(*s));
    }
    e
}

fn scene(e: &Editor) -> Scene {
    e.scene().cloned().unwrap()
}

/// Sets a row the interface could set.
fn set(e: &mut Editor, id: u32, v: f32) {
    let row = find_row(e, id).unwrap_or_else(|| panic!("row {id} isn't there"));
    assert!(row.enabled, "{} is greyed", row.label);
    set_property(e, id, v);
}

fn value(e: &Editor, id: u32) -> f32 {
    match find_row(e, id).unwrap().control {
        Control::Slider { value, .. } => value,
        c => panic!("{c:?}"),
    }
}

fn greyed(e: &Editor, id: u32) -> bool {
    !find_row(e, id).unwrap().enabled
}

#[test]
fn a_3d_layer_has_the_categories_and_another_layer_none() {
    let mut e = editor(&[Primitive::Cube]);
    let labels = |e: &Editor| operation_rows(e, 0).iter().map(|r| r.label.clone()).collect::<Vec<_>>();
    let is_head = |r: &PropertyRow| (HEAD..HEAD + SCENE_CATEGORIES.len() as u32).contains(&r.item);
    let heads = operation_rows(&e, 0).iter().filter(|r| is_head(r) && r.plus.is_some()).count();
    assert_eq!(heads, SCENE_CATEGORIES.len());
    assert!(labels(&e).iter().any(|l| l == "Directional light 1"), "{:?}", labels(&e));
    // every row's own item, found again by it
    let ids: Vec<u32> = (0..SCENE_CATEGORIES.len()).flat_map(|c| scene_rows(&e, c)).map(|r| r.item).collect();
    let mut one = ids.clone();
    one.sort_unstable();
    one.dedup();
    assert_eq!(one.len(), ids.len());
    assert!(ids.iter().all(|id| find_row(&e, *id).is_some()));
    // nothing picked: no primitive's and no transform's
    let id = e.layer();
    e.choose_in_scene(Part::Objects, 0, true);
    assert!(scene(&e).picked.is_empty(), "added again: let go");
    assert!(scene_rows(&e, 1).is_empty() && scene_rows(&e, 2).is_empty() && !scene_rows(&e, 3).is_empty());
    e.add_layer();
    assert_ne!(e.layer(), id);
    assert!((0..SCENE_CATEGORIES.len()).all(|c| scene_rows(&e, c).is_empty()));
}

#[test]
fn transform_sets_the_place_the_turn_and_the_size() {
    let mut e = editor(&[Primitive::Cube]);
    for (id, v) in [(PLACE_X, 30.0), (PLACE_Y, 40.0), (PLACE_Z, -50.0), (TURN_X, 10.0), (TURN_Y, 20.0), (TURN_Z, -30.0)]
    {
        set(&mut e, id, v);
        assert!((value(&e, id) - v).abs() < 1e-3);
    }
    let o = scene(&e).objects[0].clone();
    assert_eq!((o.position, o.rotation), (V3::new(30.0, 40.0, -50.0), V3::new(10.0, 20.0, -30.0)));
    // the ratio kept at first, then one side alone
    set(&mut e, SCALE_X, 200.0);
    assert_eq!(scene(&e).objects[0].scale, V3::new(2.0, 2.0, 2.0));
    set(&mut e, FIXED_RATIO, 0.0);
    set(&mut e, SCALE_Y, 50.0);
    assert!((scene(&e).objects[0].scale - V3::new(2.0, 0.5, 2.0)).length() < 1e-5);
    press_button(&mut e, RESET_SCALE, 0);
    press_button(&mut e, RESET_TURN, 0);
    press_button(&mut e, GROUND, 0);
    let o = scene(&e).objects[0].clone();
    assert_eq!((o.scale, o.rotation), (V3::new(1.0, 1.0, 1.0), V3::default()));
    assert!((o.position - V3::new(30.0, 0.0, -50.0)).length() < 1e-3);
    // two picked: both by as much, both as many times larger
    e.add_primitive(Primitive::Sphere);
    e.choose_in_scene(Part::Objects, 0, true);
    let (a, b) = (scene(&e).objects[0].position, scene(&e).objects[1].position);
    let main = scene(&e).main().unwrap().position.x;
    set(&mut e, PLACE_X, main + 25.0);
    set(&mut e, FIXED_RATIO, 1.0);
    set(&mut e, SCALE_Z, 300.0);
    let s = scene(&e);
    for (o, was) in s.objects.iter().zip([a, b]) {
        assert!((o.position - was - V3::new(25.0, 0.0, 0.0)).length() < 1e-3);
        assert!((o.scale - V3::new(3.0, 3.0, 3.0)).length() < 1e-3);
    }
}

#[test]
fn the_primitives_rows_are_its_shapes() {
    let mut e = editor(&[Primitive::Prism]);
    set(&mut e, DIVISIONS, 7.0);
    assert_eq!(scene(&e).objects[0].divisions, 7);
    let red = craftstudiopaint_engine::colour::Rgba::new(1.0, 0.0, 0.0, 1.0);
    e.set_colour(red);
    press_button(&mut e, COLOUR, 0);
    assert_eq!(scene(&e).objects[0].colour, red);
    assert!(find_row(&e, FOLLOW).is_none(), "a prism never turns to the camera");
    e.add_primitive(Primitive::Cube);
    assert!(find_row(&e, DIVISIONS).is_none(), "a cube has no divisions");
    e.add_primitive(Primitive::Plane);
    set(&mut e, FOLLOW, 2.0);
    let s = scene(&e);
    assert_eq!(s.objects[2].follow, Follow::Horizontal);
}

#[test]
fn the_cameras_rows_set_it_and_a_locked_one_stays() {
    let mut e = editor(&[Primitive::Cube]);
    for (k, p) in CAMERA_PRESETS.iter().enumerate() {
        set(&mut e, PRESET, k as f32);
        let Control::Choice { selected, .. } = find_row(&e, PRESET).unwrap().control else { panic!("a list") };
        assert_eq!(selected as usize, k, "{}", p.name);
    }
    set(&mut e, ROLL, 15.0);
    assert_eq!(scene(&e).camera.roll, 15.0);
    let focus = scene(&e).camera.focus;
    for (id, v) in [(CAMERA_X, 120.0), (CAMERA_Y, 200.0), (CAMERA_Z, 340.0)] {
        set(&mut e, id, v);
    }
    let c = scene(&e).camera;
    assert!((c.position() - V3::new(120.0, 200.0, 340.0)).length() < 0.1, "{:?}", c.position());
    assert_eq!(c.focus, focus, "round its focal point");
    let at = c.position();
    set(&mut e, FOCUS_X, 33.0);
    let c = scene(&e).camera;
    assert!((c.position() - at).length() < 0.1 && c.focus.x == 33.0, "the camera stays, looking elsewhere");
    // the perspective alone, then linked: what is at the focal point keeps its size
    let size = |e: &Editor| {
        let s = scene(e);
        s.shot(400, 300).pixels_per_unit(s.camera.focus)
    };
    let was = size(&e);
    let far = scene(&e).camera.distance;
    set(&mut e, PERSPECTIVE, 20.0);
    assert!(scene(&e).camera.distance == far && (size(&e) - was).abs() > was * 0.05);
    set(&mut e, LINK, 1.0);
    let was = size(&e);
    set(&mut e, PERSPECTIVE, 60.0);
    assert!(scene(&e).camera.distance != far && (size(&e) - was).abs() < was * 1e-3, "{was} {}", size(&e));
    set_property(&mut e, PERSPECTIVE, 1e9);
    assert!(scene(&e).camera.perspective <= PERSPECTIVE_RANGE.1);
    // in parallel its own scale takes over
    assert!(greyed(&e, PROJECTION_SCALE));
    set(&mut e, PROJECTION, 1.0);
    assert_eq!(scene(&e).camera.projection, Projection::Parallel);
    assert!(greyed(&e, PERSPECTIVE) && !greyed(&e, PROJECTION_SCALE));
    // locked: greyed, and nothing moves it
    press_button(&mut e, LIST, LOCK);
    let c = scene(&e).camera;
    assert!(c.locked && greyed(&e, ROLL) && greyed(&e, PRESET));
    set_property(&mut e, ROLL, 90.0);
    e.camera_preset(0);
    e.focus_on_picked();
    assert_eq!(scene(&e).camera, c);
}

#[test]
fn the_lights_rows_change_the_picture() {
    let mut e = editor(&[Primitive::Sphere]);
    let picture = |e: &Editor| {
        let (w, h) = e.canvas_size();
        let l = e.document().layer(e.layer()).unwrap();
        let mut sum = 0.0f64;
        for y in (0..h).step_by(5) {
            for x in (0..w).step_by(5) {
                sum += l.pixels.pixel(x, y).iter().take(3).map(|c| f64::from(*c)).sum::<f64>();
            }
        }
        sum
    };
    let lit = picture(&e);
    set(&mut e, LIGHT_STRENGTH, 0.0);
    let dim = picture(&e);
    assert!(dim < lit * 0.95, "no directional light: darker ({dim} of {lit})");
    set(&mut e, AMBIENT_STRENGTH, 100.0);
    let bright = picture(&e);
    assert!(bright > dim * 1.05, "more ambient light: brighter ({bright} of {dim})");
    set(&mut e, LIGHT_STRENGTH, 100.0);
    // from above in front, then behind by the ball's button
    assert!(set_light_way(&mut e, 0.0, 0.5, false));
    let front = picture(&e);
    set(&mut e, AMBIENT_STRENGTH, 20.0);
    let front_dim = picture(&e);
    press_button(&mut e, LIGHT_WAY, 0);
    let behind = picture(&e);
    assert!(front >= front_dim && behind < front_dim, "lit from behind: darker ({behind} of {front_dim})");
    let Control::Ball { x, y, front } = find_row(&e, LIGHT_WAY).unwrap().control else { panic!("a ball") };
    assert!(x.abs() < 0.01 && (y - 0.5).abs() < 0.01 && !front, "{x} {y} {front}");
    // not applied: its rows wait
    set(&mut e, LIGHT_ON, 0.0);
    assert!(greyed(&e, LIGHT_STRENGTH) && greyed(&e, AMBIENT_STRENGTH) && !greyed(&e, LIGHT_ON));
}

#[test]
fn a_locked_or_hidden_object_keeps_its_settings() {
    let mut e = editor(&[Primitive::Sphere]);
    let o = LIST_OBJECTS;
    press_button(&mut e, o, LOCK);
    let was = scene(&e).objects[0].clone();
    assert!(was.locked);
    for id in [PLACE_X, SCALE_X, TURN_Y, DIVISIONS] {
        assert!(greyed(&e, id));
        set_property(&mut e, id, 90.0);
    }
    e.reset_picked_3d(true);
    assert!(!e.set_picked_position(V3::new(5.0, 5.0, 5.0)) || scene(&e).objects[0] == was);
    e.delete_picked_3d();
    assert_eq!(scene(&e).objects, [was]);
    press_button(&mut e, o, LOCK);
    press_button(&mut e, o, EYE);
    assert!(greyed(&e, PLACE_X), "hidden: not edited (read)");
    assert!(e.document().layer(e.layer()).unwrap().pixels.is_clear(), "and not drawn");
    assert!(e.undo());
    assert!(scene(&e).objects[0].visible && !greyed(&e, PLACE_X));
}

#[test]
fn the_tools_own_switches_are_no_steps() {
    let mut e = editor(&[Primitive::Cube]);
    let s = scene(&e);
    for id in [SNAP, TOUCH_CAMERA, ADAPT, LINK] {
        set(&mut e, id, 1.0);
    }
    set(&mut e, PIVOT, 2.0);
    let t = e.scene_tools();
    assert!(t.snap && t.touch_camera && t.adapt_view && t.link_perspective && t.pivot == Pivot::Midpoint);
    assert_eq!(scene(&e), s);
    // the one step is the cube's
    assert!(e.undo());
    assert!(e.scene().is_none());
}
