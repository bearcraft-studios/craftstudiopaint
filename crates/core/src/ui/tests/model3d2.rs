//! The object tool on a 3D layer through the interface of the desktop, the tablet and the phone: its
//! two bars (the movement manipulator and the object launcher), its categories in the tool settings and
//! the advanced settings, and fingers moving the camera.

use super::super::draw3d::{LAUNCHER_BUTTONS, MOVE_BUTTONS, TOUCH_PITCH, TOUCH_REACH, places};
use super::*;
use crate::editor::model3d::MoveMode;
use crate::panels::scene_item::*;
use crate::panels::{self, SCENE_CATEGORIES};
use craftstudiopaint_engine::scene3d::{CAMERA_PRESETS, Part, Primitive, Scene, V3};

fn scene(r: &Rig) -> Scene {
    r.e.scene().cloned().expect("a 3D layer")
}

/// A cube (picked) beside a sphere, the object tool in hand.
fn with_objects(mut r: Rig) -> Rig {
    r.e.add_primitive(Primitive::Sphere);
    r.e.set_picked_position(V3::new(140.0, 0.0, 0.0));
    r.e.add_primitive(Primitive::Cube);
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Operation").expect("the operation tool") as u8;
    r.ui.take_slot(&mut r.e, &mut r.t, slot);
    r.frame();
    assert_eq!(r.t.mode, ToolMode::Operation(0));
    r
}

fn phone() -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(1080, 2340, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    r.ui.set_window(&mut r.e, 1080.0, 2156.0, 2.056, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.frame();
    assert!(r.ui.mobile_shown());
    r
}

fn every() -> [(&'static str, Rig); 3] {
    [("desktop", Rig::new(LayoutKind::Desktop)), ("tablet", Rig::tablet(1280.0, 800.0)), ("phone", phone())]
        .map(|(n, r)| (n, with_objects(r)))
}

/// Finger `id` at (x, y) screen pixels, `at` seconds on.
fn finger(r: &mut Rig, id: u64, phase: Phase, (x, y): (f32, f32), on: f64) {
    r.clock += on;
    let ev = PointerEvent::new(id, phase, PointerKind::Touch, x, y, 1.0, 0.0, r.clock);
    if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
        r.t.handle(&mut r.e, ev);
    }
}

/// Two fingers from (a, b) to (c, d), screen pixels, in eight steps.
fn two_fingers(r: &mut Rig, from: [(f32, f32); 2], to: [(f32, f32); 2]) {
    finger(r, 1, Phase::Down, from[0], 0.3);
    finger(r, 2, Phase::Down, from[1], 0.01);
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        for i in 0..2 {
            let (a, b) = (from[i], to[i]);
            finger(r, i as u64 + 1, Phase::Move, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), 0.01);
        }
        // (as before each picture: both where they are now)
        r.t.settle(&mut r.e);
    }
    finger(r, 1, Phase::Up, to[0], 0.05);
    finger(r, 2, Phase::Up, to[1], 0.01);
}

fn middle(r: R) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

#[test]
fn the_bars_stand_over_and_under_the_picked_object_on_every_interface() {
    for (name, mut r) in every() {
        let canvas = r.ui.canvas_rect();
        let (modes, launcher, pitch) = places(&r.ui, &r.e, canvas).expect(name);
        let launcher = launcher.expect("under the picked cube");
        let m = r.e.manipulator_3d().expect("shown");
        let (lo, hi) = m.bounds.expect("picked");
        let d = r.ui.density;
        assert!(modes.bottom() < lo.y / d && launcher.y > hi.y / d, "{name}: {modes:?} {launcher:?} {lo:?} {hi:?}");
        for bar in [modes, launcher] {
            assert!(bar.x >= canvas.x && bar.right() <= canvas.right() + 0.01, "{name}: {bar:?} in {canvas:?}");
        }
        let mid = (lo.x + hi.x) / 2.0 / d;
        assert!((launcher.x + launcher.w / 2.0 - mid).abs() < 0.5, "{name}: centred under it");
        // every button is there, and where fingers press as large as they need
        let touch = name != "desktop";
        assert_eq!(pitch, if touch { TOUCH_PITCH } else { build::LAUNCHER_PITCH }, "{name}");
        let hits = (0..MOVE_BUTTONS.len()).map(|k| Hit::Move3d(k as u8)).chain(
            LAUNCHER_BUTTONS
                .iter()
                .map(|b| if b.0 == PRESET { Hit::Choice(ChoiceId::Prop(PRESET)) } else { Hit::PropButton(b.0, 0) }),
        );
        for hit in hits {
            let q = r.rect(hit);
            let least = if touch { (TOUCH_PITCH, TOUCH_REACH) } else { (build::LAUNCHER_PITCH, build::LAUNCHER_H) };
            assert!(q.w >= least.0 - 0.01 && q.h >= least.1 - 0.01, "{name}: {hit:?} {q:?}");
        }
        // View > Object Launcher(3): the launcher goes, the movement manipulator stays
        r.ui.act(&mut r.e, &mut r.t, Action::ObjectLauncher);
        assert!(r.find(Hit::PropButton(GROUND, 0)).is_none() && r.find(Hit::Move3d(0)).is_some(), "{name}");
    }
}

#[test]
fn the_bars_never_lie_over_each_other_nor_out_of_the_canvas_window() {
    let mut r = with_objects(phone());
    let canvas = r.ui.canvas_rect();
    for at in [(0.0, 0.0), (0.0, 900.0), (0.0, -900.0), (900.0, 0.0), (-900.0, 100.0)] {
        r.e.set_picked_position(V3::new(at.0, at.1, 0.0));
        let Some((a, Some(b), _)) = places(&r.ui, &r.e, canvas) else { continue };
        assert!(a.bottom() <= b.y, "{at:?}: {a:?} {b:?}");
        for q in [a, b] {
            assert!(q.y >= canvas.y - 0.01 && q.bottom() <= canvas.bottom(), "{at:?}: {q:?} in {canvas:?}");
            assert!(q.x >= canvas.x - 0.01 && q.right() <= canvas.right() + 0.01, "{at:?}: {q:?} in {canvas:?}");
        }
    }
}

#[test]
fn a_mode_goes_on_and_off_and_its_button_dragged_works_at_once() {
    for (name, mut r) in every() {
        let d = r.ui.density;
        let press = |r: &mut Rig, k: u8, by: Option<(f32, f32)>| {
            let (x, y) = middle(r.rect(Hit::Move3d(k)));
            let (x, y) = (x * d, y * d);
            finger(r, 5, Phase::Down, (x, y), 0.4);
            if let Some(by) = by {
                for i in 1..=6 {
                    let t = i as f32 / 6.0;
                    finger(r, 5, Phase::Move, (x + by.0 * d * t, y + by.1 * d * t), 0.02);
                }
            }
            let by = by.unwrap_or_default();
            finger(r, 5, Phase::Up, (x + by.0 * d, y + by.1 * d), 0.05);
        };
        press(&mut r, 3, None);
        assert_eq!(r.e.scene_tools().mode, Some(MoveMode::MoveOnPlane), "{name}");
        // dragged itself, "Rotate camera" turns the camera, the mode on staying
        let was = scene(&r);
        press(&mut r, 0, Some((60.0, 0.0)));
        assert_eq!(r.e.scene_tools().mode, Some(MoveMode::MoveOnPlane), "{name}");
        let now = scene(&r);
        let turned = was.camera.yaw - now.camera.yaw;
        assert!((turned - 60.0 * crate::editor::model3d::ORBIT_PER_UNIT).abs() < 0.05, "{name}: turned {turned}");
        assert_eq!(now.objects, was.objects, "{name}");
        // one step
        assert!(r.e.undo());
        assert_eq!(scene(&r).camera, was.camera, "{name}");
        // pressed again the mode ends; Snap to 3D models is on beside it
        press(&mut r, 3, None);
        press(&mut r, 8, None);
        assert_eq!((r.e.scene_tools().mode, r.e.scene_tools().snap), (None, true), "{name}");
    }
}

#[test]
fn the_launcher_works_on_every_interface() {
    for (name, mut r) in every() {
        let d = r.ui.density;
        let tap = |r: &mut Rig, hit: Hit| {
            let (x, y) = middle(r.rect(hit));
            finger(r, 5, Phase::Down, (x * d, y * d), 0.4);
            finger(r, 5, Phase::Up, (x * d, y * d), 0.05);
        };
        assert_eq!(scene(&r).picked, [1], "{name}: the cube");
        tap(&mut r, Hit::PropButton(PREVIOUS, 0));
        assert_eq!(scene(&r).picked, [0], "{name}");
        tap(&mut r, Hit::PropButton(NEXT, 0));
        assert_eq!(scene(&r).picked, [1], "{name}");
        tap(&mut r, Hit::PropButton(NEXT, 0));
        assert_eq!(scene(&r).picked, [0], "{name}: round from the end");
        // the sphere up, turned and stretched; put back by the launcher
        r.e.scene_step("Test", |s, _, _| {
            s.each_picked(|o| {
                o.position.y = 70.0;
                o.scale = V3::new(2.0, 1.0, 1.0);
                o.rotation = V3::new(0.0, 30.0, 0.0);
            })
        });
        for b in [RESET_SCALE, RESET_TURN, GROUND, CENTRE] {
            tap(&mut r, Hit::PropButton(b, 0));
        }
        let s = scene(&r);
        let o = &s.objects[0];
        assert_eq!((o.scale, o.rotation), (V3::new(1.0, 1.0, 1.0), V3::default()), "{name}");
        assert!(o.extent().0.y.abs() < 1e-3, "{name}: on the ground");
        assert!((s.camera.focus - o.middle()).length() < 1e-3, "{name}: looked at");
        // the camera's list from its button
        tap(&mut r, Hit::Choice(ChoiceId::Prop(PRESET)));
        let k = CAMERA_PRESETS.len() - 1;
        tap(&mut r, Hit::PopupItem(k as u16));
        assert_eq!(scene(&r).camera.preset(), Some(k), "{name}");
        // the Object list: the advanced settings at that category, every object on it
        tap(&mut r, Hit::PropButton(SHOW_LIST, 0));
        assert_eq!(r.ui.advanced.map(|a| a.category), Some(0), "{name}");
        r.frame();
        for k in 0..6 {
            assert!(r.find(Hit::PropButton(LIST + k, CHOOSE)).is_some(), "{name}: row {k}");
        }
        assert!(r.find(Hit::AdvancedCategory(SCENE_CATEGORIES.len() as u8 - 1)).is_some(), "{name}");
    }
}

#[test]
fn the_tool_settings_fold_the_categories_and_a_drag_of_a_slider_is_one_step() {
    for (name, mut r) in every() {
        if name == "phone" {
            // (its settings pop up: the rows are the same ones, `tablet_setting_row`)
            continue;
        }
        for c in 1..4 {
            let head = panels::find_row(&r.e, HEAD + c).expect("a category");
            assert_eq!(head.plus, Some(false), "{name}: {c} folded at first");
        }
        r.e.scene_tools_mut().open = 1 << 2;
        // (behind its neighbour's tab at first)
        r.ui.show_palette(&mut r.e, Palette::ToolSettings);
        let slider = Hit::Slider(SliderId::Prop(PLACE_X));
        let mut seen = r.find(slider).is_some();
        for _ in 0..12 {
            if seen {
                break;
            }
            r.ui.scroll_by(ScrollId::Settings, 40.0);
            seen = r.find(slider).is_some();
        }
        let list = (r.ui.extents.get(&ScrollId::Settings).copied(), r.ui.scroll.get(&ScrollId::Settings).copied());
        let rows = panels::operation_rows(&r.e, 0).iter().map(|r| r.label.clone()).collect::<Vec<_>>();
        assert!(seen, "{name}: Position X's slider, the list {list:?}: {rows:?}");
        let was = scene(&r).objects[1].position;
        let q = r.rect(slider);
        let y = q.y + q.h / 2.0;
        // two drags of one slider: two steps
        r.drag((q.x + q.w * 0.5, y), (q.x + q.w * 0.6, y));
        let first = scene(&r).objects[1].position;
        r.drag((q.x + q.w * 0.6, y), (q.x + q.w * 0.7, y));
        let second = scene(&r).objects[1].position;
        assert!(was.x < first.x && first.x < second.x, "{name}: {was:?} {first:?} {second:?}");
        assert!(r.e.undo());
        assert_eq!(scene(&r).objects[1].position, first, "{name}: the second drag alone undone");
        assert!(r.e.undo());
        assert_eq!(scene(&r).objects[1].position, was, "{name}");
    }
}

#[test]
fn the_object_list_chooses_hides_and_locks_and_shift_adds() {
    let mut r = with_objects(Rig::new(LayoutKind::Desktop));
    r.click(Hit::PropButton(SHOW_LIST, 0));
    // the window moved off the bars isn't needed: it lies over them
    r.click(Hit::PropButton(LIST_OBJECTS, CHOOSE));
    assert_eq!(scene(&r).picked, [0]);
    r.t.keys.shift = true;
    r.click(Hit::PropButton(LIST_OBJECTS + 1, CHOOSE));
    r.t.keys.shift = false;
    assert_eq!(scene(&r).picked, [0, 1], "Shift chooses both");
    r.click(Hit::PropButton(LIST_OBJECTS, EYE));
    r.click(Hit::PropButton(LIST_OBJECTS + 1, LOCK));
    let s = scene(&r);
    assert!(!s.objects[0].visible && s.objects[1].locked);
    r.click(Hit::PropButton(LIST, CHOOSE));
    assert_eq!(scene(&r).part, Part::Camera);
    r.click(Hit::PropButton(LIST + 3, CHOOSE));
    assert_eq!(scene(&r).part, Part::Light(1));
    // the Light source category is the second light's then, its ball dragged to the upper left
    r.click(Hit::PropButton(LIST + 3, EYE));
    r.click(Hit::AdvancedCategory(4));
    let ball = r.rect(Hit::Slider(SliderId::LightWay));
    let (x, y) = middle(ball);
    r.drag((x, y), (x - ball.w * 0.3, y - ball.h * 0.3));
    let s = scene(&r);
    let (_, right, up) = s.camera.basis();
    let w = s.way_of(s.light.second.direction);
    assert!((w.dot(right) + 0.6).abs() < 0.02 && (w.dot(up) - 0.6).abs() < 0.02, "{w:?}");
    // a row's eye takes it out of the tool settings alone
    r.click(Hit::AdvancedEye(LIGHT_ON));
    r.e.scene_tools_mut().open = 1 << 4;
    let ids: Vec<u32> = panels::operation_rows(&r.e, 0).iter().map(|x| x.item).collect();
    assert!(ids.contains(&LIGHT_STRENGTH) && !ids.contains(&LIGHT_ON), "{ids:?}");
}

#[test]
fn two_fingers_move_the_camera_once_turned_on_and_the_canvas_before() {
    for (name, mut r) in every() {
        if name == "desktop" {
            continue;
        }
        let (c, d) = (r.ui.canvas_rect(), r.ui.density);
        let at = |x: f32, y: f32| ((c.x + c.w * x) * d, (c.y + c.h * y) * d);
        // (clear of the bars over and under the cube)
        let from = [at(0.2, 0.8), at(0.2, 0.9)];
        let (camera, view) = (scene(&r).camera, r.e.view());
        // off at first (read): the canvas moves
        two_fingers(&mut r, from, [at(0.4, 0.8), at(0.4, 0.9)]);
        assert!(scene(&r).camera == camera && r.e.view() != view, "{name}: the canvas");
        r.e.scene_tools_mut().touch_camera = true;
        let view = r.e.view();
        // across: the space follows the fingers
        let (w, h) = r.e.canvas_size();
        let shown = |r: &Rig| r.e.to_screen().apply(scene(r).shot(w, h).project(camera.focus).expect("in front"));
        let p = shown(&r);
        let by = at(0.4, 0.8).0 - at(0.2, 0.8).0;
        two_fingers(&mut r, from, [at(0.4, 0.8), at(0.4, 0.9)]);
        let went = shown(&r) - p;
        assert!((went.x - by).abs() < by * 0.05 && went.y.abs() < by * 0.05, "{name}: {went:?} for {by}");
        assert_eq!(r.e.view(), view, "{name}: the canvas stays");
        assert!(r.e.undo());
        assert_eq!(scene(&r).camera, camera, "{name}: one step");
        // apart: nearer; turned: rolled
        two_fingers(&mut r, from, [at(0.2, 0.75), at(0.2, 0.95)]);
        let near = scene(&r).camera.distance / camera.distance;
        // (less what they went before it counted as a pinch)
        assert!((0.45..0.65).contains(&near), "{name}: twice as far apart, {near} as far away");
        assert!(r.e.undo());
        assert_eq!(scene(&r).camera, camera, "{name}");
        let (a, b) = (from[0], from[1]);
        let (m, half) = ((a.1 + b.1) / 2.0, (b.1 - a.1) / 2.0);
        let (s, k) = (30.0f32.to_radians().sin() * half, 30.0f32.to_radians().cos() * half);
        two_fingers(&mut r, from, [(a.0 + s, m - k), (a.0 - s, m + k)]);
        let roll = scene(&r).camera.roll - camera.roll;
        assert!((roll.abs() - 30.0).abs() < 6.0, "{name}: rolled {roll}");
        // what stood right of the middle went down: clockwise, as the fingers
        let side = |r: &Rig| {
            let shot = scene(r).shot(w, h);
            let to = |p: V3| r.e.to_screen().apply(shot.project(p).expect("in front"));
            to(camera.focus + camera.basis().1 * 20.0) - to(camera.focus)
        };
        assert!(side(&r).y > 0.0, "{name}: {:?}", side(&r));
        assert!(r.e.undo());
        // a two-finger tap still undoes the step before
        r.e.set_picked_position(V3::new(0.0, 0.0, 77.0));
        finger(&mut r, 1, Phase::Down, from[0], 0.5);
        finger(&mut r, 2, Phase::Down, from[1], 0.01);
        finger(&mut r, 1, Phase::Up, from[0], 0.05);
        finger(&mut r, 2, Phase::Up, from[1], 0.01);
        assert!(scene(&r).objects[1].position.z.abs() < 1e-3, "{name}: undone");
        assert_eq!(scene(&r).camera, camera, "{name}");
    }
}

#[test]
fn one_finger_moves_an_object_and_turns_the_camera_beside_it() {
    for (name, mut r) in every() {
        if name == "desktop" {
            continue;
        }
        r.e.camera_preset(6);
        let d = r.ui.density;
        let (w, h) = r.e.canvas_size();
        let to = r.e.to_screen();
        // the cube, let go first
        r.e.choose_in_scene(Part::Objects, 1, true);
        let on = to.apply(scene(&r).shot(w, h).project(scene(&r).objects[1].middle()).expect("in front"));
        let was = scene(&r);
        let go = |r: &mut Rig, p: Vec2, by: f32| {
            finger(r, 1, Phase::Down, (p.x, p.y), 0.5);
            for k in 1..=8 {
                finger(r, 1, Phase::Move, (p.x + by * d * k as f32 / 8.0, p.y), 0.02);
            }
            finger(r, 1, Phase::Up, (p.x + by * d, p.y), 0.05);
        };
        go(&mut r, on, 40.0);
        let s = scene(&r);
        assert_eq!(s.picked, [1], "{name}: the cube");
        assert!((s.objects[1].position - was.objects[1].position).length() > 5.0, "{name}");
        assert_eq!((s.objects[1].position.y, &s.camera), (0.0, &was.camera), "{name}: along the ground");
        assert!(r.e.undo());
        assert_eq!(scene(&r).objects, was.objects, "{name}: one step");
        let c = r.ui.canvas_rect();
        go(&mut r, Vec2::new((c.x + c.w * 0.1) * d, (c.y + c.h * 0.9) * d), 40.0);
        let s = scene(&r);
        assert!(s.camera.yaw != was.camera.yaw && s.objects == was.objects, "{name}: the camera turned");
    }
}

#[test]
fn delete_takes_the_picked_objects_and_the_layer_stays() {
    let mut r = with_objects(Rig::new(LayoutKind::Desktop));
    let id = r.e.layer();
    // with another tool in hand nothing goes, the picture neither
    let picture = |r: &Rig| r.e.document().layer(id).map(|l| l.pixels.is_clear());
    let mode = r.ui.mode_sub;
    r.ui.mode_sub = 1;
    r.ui.act(&mut r.e, &mut r.t, Action::Clear);
    assert_eq!((scene(&r).objects.len(), picture(&r)), (2, Some(false)));
    r.ui.mode_sub = mode;
    r.ui.act(&mut r.e, &mut r.t, Action::Clear);
    let s = scene(&r);
    assert_eq!((s.objects.len(), s.objects[0].shape), (1, Primitive::Sphere));
    r.ui.act(&mut r.e, &mut r.t, Action::Clear);
    assert_eq!((scene(&r).objects.len(), picture(&r)), (1, Some(false)), "nothing picked: nothing goes");
    assert_eq!(r.e.layer(), id);
    assert!(r.e.undo());
    assert_eq!(scene(&r).objects.len(), 2);
}
