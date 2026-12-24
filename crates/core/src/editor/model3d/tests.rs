use craftstudiopaint_engine::document::{Document, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::scene3d::{CAMERA_PRESETS, Primitive, Scene, V3};

use super::super::{Editor, Viewport};
use super::{MoveMode, Pivot};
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
        s.picked.clear();
    }
    let mid = on_screen(&e, V3::new(0.0, 50.0, 0.0));
    drag(&mut e, mid, mid + Vec2::new(40.0, 0.0), 0);
    let s = scene(&e);
    assert_eq!(s.picked, [0]);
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
    assert!(scene(&e).picked.is_empty(), "a press on nothing unpicks");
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

/// A cube at the middle and a sphere at its right, nothing picked, seen from above at an angle.
fn two() -> Editor {
    let mut e = editor();
    e.add_primitive(Primitive::Cube);
    e.add_primitive(Primitive::Sphere);
    e.set_picked_position(V3::new(150.0, 0.0, 0.0));
    e.camera_preset(6);
    e.picks(|s| s.picked.clear());
    e
}

fn middle_of(e: &Editor, i: usize) -> Vec2 {
    on_screen(e, scene(e).objects[i].middle())
}

fn tap(e: &mut Editor, at: Vec2, shift: bool) {
    e.set_held(shift, false);
    assert!(e.object_press_3d(at, 0));
    // (a hand's shake is no drag)
    e.object_to_3d(at + Vec2::new(1.5, 1.0));
    e.object_release_3d();
    e.set_held(false, false);
}

#[test]
fn shift_adds_to_the_choice_and_what_is_picked_moves_together() {
    let mut e = two();
    let (cube, ball) = (middle_of(&e, 0), middle_of(&e, 1));
    let steps = e.edits;
    tap(&mut e, cube, false);
    assert_eq!(scene(&e).picked, [0]);
    tap(&mut e, ball, true);
    assert_eq!((scene(&e).picked, e.edits), (vec![0, 1], steps), "choosing is no step");
    tap(&mut e, ball, true);
    tap(&mut e, ball, true);
    assert_eq!(scene(&e).picked, [0, 1], "Shift: beside the other");
    // a drag from one of them takes both, and they stay picked
    let was = scene(&e);
    drag(&mut e, ball, ball + Vec2::new(30.0, 10.0), 0);
    let s = scene(&e);
    let by = s.objects[0].position - was.objects[0].position;
    assert!(by.length() > 5.0 && by.y == 0.0, "{by:?}");
    assert!((s.objects[1].position - was.objects[1].position - by).length() < 1e-3);
    assert_eq!(s.picked, [0, 1]);
    assert!(e.undo());
    assert_eq!(scene(&e).objects, was.objects);
    // Shift on a picked one lets it go; a tap without it picks it alone; Shift on nothing keeps all
    e.picks(|s| s.picked = vec![0, 1]);
    tap(&mut e, ball, true);
    assert_eq!(scene(&e).picked, [0]);
    tap(&mut e, Vec2::new(8.0, 8.0), true);
    assert_eq!(scene(&e).picked, [0]);
    tap(&mut e, ball, false);
    assert_eq!(scene(&e).picked, [1]);
    tap(&mut e, Vec2::new(8.0, 8.0), false);
    assert!(scene(&e).picked.is_empty());
}

#[test]
fn an_object_the_canvas_does_not_pick_is_passed_through() {
    let mut e = two();
    let cube = middle_of(&e, 0);
    e.picks(|s| s.objects[0].selectable = false);
    tap(&mut e, cube, false);
    assert!(scene(&e).picked.is_empty());
}

#[test]
fn every_mode_does_its_own_work_wherever_it_is_dragged() {
    let far = Vec2::new(12.0, 290.0);
    let by = Vec2::new(40.0, -24.0);
    for (k, mode) in MoveMode::ALL.into_iter().enumerate() {
        let mut e = two();
        let cube = middle_of(&e, 0);
        tap(&mut e, cube, false);
        let was = scene(&e);
        e.press_move_mode(k);
        drag(&mut e, far, far + by, 0);
        let s = scene(&e);
        assert_eq!(s.picked, [0], "{mode:?}: a drag from nothing keeps the choice");
        assert_eq!(s.objects[1], was.objects[1], "{mode:?}: the other stays");
        let (o, w, c, v) = (&s.objects[0], &was.objects[0], &s.camera, &was.camera);
        match mode {
            MoveMode::RotateCamera => assert!(c.yaw != v.yaw && c.pitch != v.pitch && c.focus == v.focus),
            MoveMode::MoveCamera => assert!(c.focus != v.focus && c.yaw == v.yaw && c.distance == v.distance),
            MoveMode::CameraInOut => assert!(c.distance < v.distance && c.focus == v.focus),
            MoveMode::MoveOnPlane => {
                // under the pointer all the way: its middle went as far as the pointer
                let went = middle_of(&e, 0) - cube;
                assert!((went - by).length() < 0.5, "{went:?}");
            }
            MoveMode::RotateView | MoveMode::RotatePlane | MoveMode::RotateSpace => {
                assert!(o.rotation != w.rotation, "{mode:?}");
                assert!((o.middle() - w.middle()).length() < 1e-2, "{mode:?}: about its middle");
            }
            MoveMode::SnapMove => {
                assert!(o.position != w.position && o.extent().0.y.abs() < 1e-3, "on the ground: {:?}", o.position);
            }
        }
        if k < 3 {
            assert_eq!(s.objects, was.objects, "{mode:?}");
        } else {
            assert_eq!(s.camera, was.camera, "{mode:?}");
        }
        // one step, and what a tap picks in a mode
        assert!(e.undo());
        assert_eq!((scene(&e).objects, scene(&e).camera), (was.objects, was.camera), "{mode:?}");
        let ball = middle_of(&e, 1);
        tap(&mut e, ball, false);
        assert_eq!(scene(&e).picked, [1], "{mode:?}");
        e.press_move_mode(k);
        assert_eq!(e.scene_tools().mode, None, "{mode:?}: pressed again, off");
    }
}

#[test]
fn turning_on_the_plane_facing_the_camera_follows_the_pointer_round() {
    let mut e = two();
    let cube = middle_of(&e, 0);
    tap(&mut e, cube, false);
    e.press_move_mode(5);
    // a quarter round the cube's middle, clockwise on the screen
    let at = |a: f32| cube + Vec2::new(100.0 * a.to_radians().cos(), 100.0 * a.to_radians().sin());
    let o = scene(&e).objects[0].clone();
    let corner = |e: &Editor| on_screen(e, scene(e).objects[0].box_corners()[0]) - middle_of(e, 0);
    let was = corner(&e);
    assert!(e.object_press_3d(at(0.0), 0));
    for k in 1..=9 {
        e.object_to_3d(at(10.0 * k as f32));
    }
    e.object_release_3d();
    assert!(scene(&e).objects[0].rotation != o.rotation);
    let now = corner(&e);
    // (in perspective the corner's own angle is near a quarter, not exactly)
    let turned = (was.x * now.y - was.y * now.x).atan2(was.x * now.x + was.y * now.y).to_degrees();
    assert!((turned - 90.0).abs() < 25.0, "clockwise by a quarter: {turned}");
}

#[test]
fn snapping_holds_a_side_to_the_next_objects_and_lets_go() {
    let mut e = two();
    // the cube (100 across, its middle at 0) beside a cube at 150: their sides 50 apart
    e.picks(|s| {
        let (cube, place) = (s.objects[0].clone(), s.objects[1].position);
        s.objects[1] = cube;
        s.objects[1].position = place;
        s.picked = vec![0];
    });
    let wide = {
        let (lo, hi) = scene(&e).objects[0].extent();
        hi.x - lo.x
    };
    let touch = 150.0 - wide;
    e.press_move_mode(8);
    assert!(e.scene_tools().snap);
    let h = e.manipulator_3d().unwrap().handles.unwrap();
    let way = (h.axes[0] - h.middle) * (1.0 / (h.axes[0] - h.middle).length());
    let per = (on_screen(&e, V3::new(touch, 50.0, 0.0)) - on_screen(&e, V3::new(0.0, 50.0, 0.0))).length();
    assert!(e.object_press_3d(h.axes[0], 0));
    let mut held = 0;
    let mut last = 0.0f32;
    for k in 1..=(per as i32 + 20) {
        e.object_to_3d(h.axes[0] + way * k as f32);
        let x = scene(&e).objects[0].position.x;
        held += u32::from((x - touch).abs() < 1e-2);
        last = x;
    }
    assert!((8..=18).contains(&held), "held at the other's side for {held} of the pointer's pixels");
    assert!(last > touch + 5.0, "and let go past it: {last}");
    e.object_release_3d();
    // turned off, nothing holds
    assert!(e.undo());
    e.press_move_mode(8);
    assert!(e.object_press_3d(h.axes[0], 0));
    let mut held = 0;
    for k in 1..=(per as i32 + 20) {
        e.object_to_3d(h.axes[0] + way * k as f32);
        held += u32::from((scene(&e).objects[0].position.x - touch).abs() < 1e-2);
    }
    assert!(held <= 1, "{held}");
}

#[test]
fn snap_and_move_sets_an_object_down_on_the_one_under_it() {
    let mut e = two();
    e.picks(|s| {
        s.picked = vec![1];
        s.objects[1].position = V3::new(0.0, 0.0, 0.0);
        s.objects[0].position = V3::new(0.0, 0.0, 0.0);
    });
    let top = scene(&e).objects[0].extent().1.y;
    e.press_move_mode(7);
    let at = Vec2::new(200.0, 150.0);
    assert!(e.object_press_3d(at, 0));
    e.object_to_3d(at + Vec2::new(5.0, 0.0));
    let low = scene(&e).objects[1].extent().0.y;
    assert!((low - top).abs() < 1e-2, "on the cube: {low} of {top}");
    e.object_to_3d(at + Vec2::new(170.0, 0.0));
    assert!(scene(&e).objects[1].extent().0.y.abs() < 1e-2, "past it on the ground");
    e.object_release_3d();
}

#[test]
fn several_turn_and_scale_about_the_pivot_chosen() {
    for (pivot, fixed) in [(Pivot::First, Some(0)), (Pivot::Local, None), (Pivot::Midpoint, None)] {
        let mut e = two();
        e.picks(|s| s.picked = vec![0, 1]);
        e.scene_tools_mut().pivot = pivot;
        let was = scene(&e);
        let far = |s: &Scene| (s.objects[1].middle() - s.objects[0].middle()).length();
        let h = e.manipulator_3d().unwrap().handles.unwrap();
        drag(&mut e, h.turn, h.turn + Vec2::new(60.0, 0.0), 0);
        let s = scene(&e);
        assert!(s.objects.iter().zip(&was.objects).all(|(a, b)| a.rotation != b.rotation), "{pivot:?}");
        assert!((far(&s) - far(&was)).abs() < 1e-2, "{pivot:?}: as far apart");
        for i in 0..2 {
            let went = (s.objects[i].middle() - was.objects[i].middle()).length();
            let stays = pivot == Pivot::Local || fixed == Some(i);
            assert_eq!(went < 1e-2, stays, "{pivot:?}: object {i} went {went}");
        }
        let h = e.manipulator_3d().unwrap().handles.unwrap();
        let was = scene(&e);
        drag(&mut e, h.scale, h.scale + Vec2::new(0.0, -40.0), 0);
        let s = scene(&e);
        let by = s.objects[0].scale.x / was.objects[0].scale.x;
        assert!(by > 1.1 && (s.objects[1].scale.x / was.objects[1].scale.x - by).abs() < 1e-3, "{pivot:?}");
        assert!(if pivot == Pivot::Local { far(&s) < far(&was) * 1.05 } else { far(&s) > far(&was) * 1.05 });
    }
}

#[test]
fn an_undo_in_the_middle_of_a_drag_takes_the_drag_alone() {
    let mut e = two();
    let cube = middle_of(&e, 0);
    let was = scene(&e);
    assert!(e.object_press_3d(cube, 0));
    e.object_to_3d(cube + Vec2::new(30.0, 0.0));
    assert!(scene(&e).objects != was.objects);
    assert!(e.undo());
    assert_eq!(scene(&e).objects, was.objects, "back where the drag began, the step before it kept");
    assert!(!e.dragging_3d());
    assert!(e.redo());
    assert!(scene(&e).objects != was.objects, "and it can come back");
}

#[test]
fn adapting_the_view_looks_at_what_a_tap_picks() {
    let mut e = two();
    e.scene_tools_mut().adapt_view = true;
    let was = scene(&e).camera;
    let ball = middle_of(&e, 1);
    tap(&mut e, ball, false);
    let s = scene(&e);
    assert!((s.camera.focus - s.objects[1].middle()).length() < 1e-3);
    assert_eq!(s.picked, [1]);
    assert!(e.undo());
    assert_eq!(scene(&e).camera, was, "one step");
}

#[test]
fn a_locked_object_and_a_locked_camera_stay() {
    let mut e = two();
    e.picks(|s| {
        s.objects[0].locked = true;
        s.camera.locked = true;
    });
    let was = scene(&e);
    let cube = middle_of(&e, 0);
    let steps = e.edits;
    drag(&mut e, cube, cube + Vec2::new(40.0, 0.0), 0);
    drag(&mut e, Vec2::new(8.0, 8.0), Vec2::new(60.0, 8.0), 0);
    drag(&mut e, Vec2::new(8.0, 8.0), Vec2::new(60.0, 8.0), modkeys::MIDDLE_CLICK);
    let s = scene(&e);
    assert_eq!((s.objects, s.camera), (was.objects, was.camera));
    assert_eq!(e.edits, steps, "and no step for it");
}
