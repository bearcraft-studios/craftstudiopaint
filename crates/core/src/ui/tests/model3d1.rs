//! The object tool on a 3D layer through the interface: what the pointer's buttons do on the canvas.

use super::*;
use crate::modkeys;
use craftstudiopaint_engine::scene3d::{Camera, Primitive, Scene};

fn scene(r: &Rig) -> Scene {
    r.e.scene().cloned().expect("a 3D layer")
}

/// A drag with `buttons` held besides the left; the camera before and after it.
fn dragged(r: &mut Rig, from: Vec2, by: (f32, f32), buttons: u32) -> (Camera, Camera) {
    let before = scene(r).camera;
    r.t.buttons = buttons;
    r.drag((from.x, from.y), (from.x + by.0, from.y + by.1));
    r.t.buttons = 0;
    (before, scene(r).camera)
}

#[test]
fn the_object_tools_buttons_turn_move_and_bring_the_camera_nearer() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.add_primitive(Primitive::Cube);
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Operation").expect("the operation tool") as u8;
    r.click(Hit::Tool(slot));
    assert_eq!(r.t.mode, ToolMode::Operation(0));
    let view = r.e.view();
    // on nothing: a point of the canvas clear of the cube
    let (w, h) = r.e.canvas_size();
    let clear = r.e.to_screen().apply(Vec2::new(w as f32 * 0.12, h as f32 * 0.5));
    let (a, b) = dragged(&mut r, clear, (0.0, 40.0), modkeys::MIDDLE_CLICK);
    assert!((b.focus - a.focus).length() > 1.0 && b.yaw == a.yaw && b.distance == a.distance, "middle: across");
    let (a, b) = dragged(&mut r, clear, (0.0, -40.0), modkeys::RIGHT_CLICK);
    assert!(b.distance < a.distance && b.focus == a.focus, "right, up: nearer");
    let (a, b) = dragged(&mut r, clear, (30.0, 0.0), 0);
    assert!(b.yaw != a.yaw && b.focus == a.focus && b.distance == a.distance, "left: round");
    assert_eq!(r.e.view(), view, "the canvas's own view stays");
    // each drag one step, and the layer added another
    let id = r.e.layer();
    r.e.undo();
    r.e.undo();
    r.e.undo();
    r.e.undo();
    assert!(r.e.document().layer(id).is_none(), "all undone");
}
