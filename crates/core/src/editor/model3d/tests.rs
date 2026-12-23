use craftstudiopaint_engine::document::{Document, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::scene3d::{CAMERA_PRESETS, Primitive, Scene, V3};

use super::super::{Editor, Viewport};
use crate::modkeys;

fn editor() -> Editor {
    let mut e = Editor::new(Document::new(400, 300, 72));
    e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
    e.actual_size();
    e
}

fn scene(e: &Editor) -> Scene {
    e.scene().cloned().unwrap()
}

fn on_screen(e: &Editor, p: V3) -> Vec2 {
    let (w, h) = e.canvas_size();
    e.to_screen().apply(scene(e).shot(w, h).project(p).unwrap())
}

fn drag(e: &mut Editor, from: Vec2, to: Vec2, buttons: u32) {
    assert!(e.object_press_3d(from, buttons));
    for k in 1..=4 {
        e.object_to_3d(from + (to - from) * (k as f32 / 4.0));
    }
    assert!(e.object_release_3d());
}

#[test]
fn a_primitive_makes_a_3d_layer_drawn_and_one_step() {
    let mut e = editor();
    let before = e.document.all().len();
    assert!(e.add_primitive(Primitive::Cube));
    let l = e.document.layer(e.layer).unwrap();
    assert_eq!((l.kind, l.name.as_str()), (LayerKind::Model3D, "3D layer 1"));
    assert_eq!(e.document.all().len(), before + 1);
    assert!(!l.pixels.is_clear());
    // a second primitive goes onto the same layer
    assert!(e.add_primitive(Primitive::Sphere));
    assert_eq!(scene(&e).objects.len(), 2);
    assert_eq!(e.document.all().len(), before + 1);
    assert!(e.undo());
    assert_eq!(scene(&e).objects.len(), 1);
    // an empty 3D layer from the menu draws nothing
    e.add_3d_layer();
    assert!(e.document.layer(e.layer).unwrap().pixels.is_clear());
}

#[test]
fn a_press_picks_and_a_drag_moves_on_the_ground() {
    let mut e = editor();
    e.add_primitive(Primitive::Cube);
    e.camera_preset(6); // from above at an angle, so the ground is seen
    let id = e.layer;
    if let Some(s) = e.document.layer_mut(id).and_then(|l| l.scene.as_deref_mut()) {
        s.picked = None;
    }
    let mid = on_screen(&e, V3::new(0.0, 50.0, 0.0));
    drag(&mut e, mid, mid + Vec2::new(40.0, 0.0), 0);
    let s = scene(&e);
    assert_eq!(s.picked, Some(0));
    let p = s.objects[0].position;
    assert!(p.y.abs() < 1e-3, "stays on its level: {p:?}");
    assert!(p.x.abs() + p.z.abs() > 5.0, "moved: {p:?}");
    assert!(e.undo());
    assert_eq!(scene(&e).objects[0].position, V3::default());
}

#[test]
fn a_drag_on_nothing_turns_the_camera_and_the_buttons_move_it() {
    let mut e = editor();
    e.add_primitive(Primitive::Cube);
    let cam = scene(&e).camera;
    drag(&mut e, Vec2::new(10.0, 10.0), Vec2::new(60.0, 10.0), 0);
    assert_eq!(scene(&e).picked, None, "a press on nothing unpicks");
    assert!((scene(&e).camera.yaw - (cam.yaw - 50.0 * super::ORBIT_PER_UNIT)).abs() < 1e-3);
    let focus = scene(&e).camera.focus;
    drag(&mut e, Vec2::new(10.0, 10.0), Vec2::new(60.0, 10.0), modkeys::MIDDLE_CLICK);
    assert!((scene(&e).camera.focus - focus).length() > 1.0, "moved across");
    let far = scene(&e).camera.distance;
    drag(&mut e, Vec2::new(10.0, 10.0), Vec2::new(10.0, 60.0), modkeys::RIGHT_CLICK);
    assert!(scene(&e).camera.distance > far, "further");
    // three drags, three steps
    assert!(e.undo() && e.undo() && e.undo());
    assert_eq!(scene(&e).camera, cam);
}

#[test]
fn the_manipulator_moves_turns_and_scales_the_picked_object() {
    let mut e = editor();
    e.add_primitive(Primitive::Cube);
    let h = e.manipulator_3d().unwrap().handles.unwrap();
    assert_eq!(e.manipulator_3d().unwrap().edges.len(), 12);
    // the X arm dragged along itself moves it along X only
    let x = h.axes[0];
    let way = (x - h.middle) * (1.0 / (x - h.middle).length());
    drag(&mut e, x, x + way * 30.0, 0);
    let p = scene(&e).objects[0].position;
    assert!(p.x > 5.0 && p.y.abs() < 1e-3 && p.z.abs() < 1e-3, "{p:?}");
    let h = e.manipulator_3d().unwrap().handles.unwrap();
    drag(&mut e, h.turn, h.turn + Vec2::new(20.0, 0.0), 0);
    assert!((scene(&e).objects[0].rotation.y - 20.0 * super::TURN_PER_UNIT).abs() < 1e-3);
    let h = e.manipulator_3d().unwrap().handles.unwrap();
    drag(&mut e, h.scale, h.scale + Vec2::new(0.0, -40.0), 0);
    assert!(scene(&e).objects[0].scale.x > 1.1);
}

#[test]
fn the_launcher_grounds_focuses_and_takes_presets() {
    let mut e = editor();
    e.add_primitive(Primitive::Sphere);
    let id = e.layer;
    if let Some(s) = e.document.layer_mut(id).and_then(|l| l.scene.as_deref_mut()) {
        s.objects[0].position = V3::new(30.0, 80.0, 0.0);
    }
    assert!(e.ground_picked());
    assert!(scene(&e).objects[0].position.y.abs() < 1e-3);
    assert!(!e.ground_picked(), "already on the ground: no step");
    assert!(e.focus_on_picked());
    assert!((scene(&e).camera.focus - V3::new(30.0, 50.0, 0.0)).length() < 1e-3);
    assert!(e.camera_preset(1));
    assert_eq!(scene(&e).camera.yaw, CAMERA_PRESETS[1].yaw);
    assert!(!e.camera_preset(99));
}

#[test]
fn another_apps_space_is_shown_not_edited() {
    let mut e = editor();
    e.add_primitive(Primitive::Cube);
    let id = e.layer;
    let picture = e.document.layer(id).unwrap().pixels.clone();
    if let Some(l) = e.document.layer_mut(id) {
        l.scene = Some(Box::new(Scene::foreign()));
    }
    e.document.redraw(id);
    assert_eq!(e.document.layer(id).unwrap().pixels, picture, "its picture kept");
    assert!(!e.add_primitive(Primitive::Cube) || e.layer != id, "a primitive goes to a new layer");
    e.layer = id;
    assert!(e.object_press_3d(Vec2::new(200.0, 150.0), 0), "the press is taken");
    assert!(!e.dragging_3d());
    assert!(e.manipulator_3d().is_none());
}
