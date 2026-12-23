//! 3D layers with the object tool: a press on an object picks it and a drag moves it on the
//! ground's plane (the movement manipulator's "Move on plane"); the root manipulator's arms move
//! it along an axis (red X, green Y, blue Z), its disc turns it about the upright and its square
//! scales it; a drag on nothing turns the camera round its focal point, with the wheel button held
//! it moves the camera across, with the right button nearer or further (read). Each drag is one step. The launcher's camera presets, Focus on editing target and
//! Ground. GUESSES (unmeasured): the handles' look and places, the drags' speeds, the left drag
//! on nothing turning the camera, the step names.

use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::scene3d::{CAMERA_PRESETS, Primitive, Scene, Shot, V3};

use super::{Editor, Snapshot};
use crate::modkeys;

/// Degrees the camera turns a screen unit dragged.
pub const ORBIT_PER_UNIT: f32 = 0.4;
/// How much nearer the camera comes a unit dragged up (a share of its distance).
pub const DOLLY_PER_UNIT: f32 = 0.005;
/// Degrees an object turns a unit dragged across its disc.
pub const TURN_PER_UNIT: f32 = 0.5;
/// How much an object grows a unit dragged up its square (a share of its size).
pub const SCALE_PER_UNIT: f32 = 0.005;
/// The manipulator's arms, screen units.
pub const ARM: f32 = 60.0;
/// How far from a handle a press still takes it, screen units.
pub const HANDLE_REACH: f32 = 9.0;
/// The ground's grid: lines this far apart, this many each side of the middle (units).
pub const GRID_STEP: f32 = 100.0;
pub const GRID_LINES: i32 = 5;

/// What a drag on a 3D layer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grab3d {
    Orbit,
    Pan,
    Dolly,
    /// The picked object along the ground's plane.
    Plane,
    /// The picked object along axis 0 (X), 1 (Y) or 2 (Z).
    Axis(u8),
    /// The picked object turned about the upright.
    Turn,
    /// The picked object scaled evenly.
    Scale,
}

pub(super) struct Drag3d {
    grab: Grab3d,
    layer: LayerId,
    /// The last screen point.
    last: Vec2,
    before: Snapshot,
    moved: bool,
}

/// The ground's grid and the picked object's box and root manipulator on the screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manipulator3d {
    pub grid: Vec<(Vec2, Vec2)>,
    pub edges: Vec<(Vec2, Vec2)>,
    /// The picked object's middle, its arms' ends (X, Y, Z), its disc and its square.
    pub handles: Option<Handles3d>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handles3d {
    pub middle: Vec2,
    pub axes: [Vec2; 3],
    pub turn: Vec2,
    pub scale: Vec2,
}

/// The box's twelve edges by their corners' numbers (bit 0: x, bit 1: y, bit 2: z).
const EDGES: [(usize, usize); 12] =
    [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];

impl Editor {
    /// The chosen layer's space when it is a 3D layer (ours or another app's).
    pub fn scene(&self) -> Option<&Scene> {
        self.document.layer(self.layer).filter(|l| l.kind == LayerKind::Model3D).and_then(|l| l.scene.as_deref())
    }

    /// Whether the chosen layer is a 3D layer whose space can be edited.
    pub fn scene_editable(&self) -> bool {
        self.scene().is_some_and(|s| !s.foreign) && self.document.layer(self.layer).is_some_and(|l| !l.locked)
    }

    /// Changes layer `id`'s space and draws it again (no step).
    fn change_scene(&mut self, id: LayerId, f: impl FnOnce(&mut Scene, u32, u32) -> bool) -> bool {
        let (w, h) = self.canvas_size();
        let Some(s) = self.document.layer_mut(id).and_then(|l| l.scene.as_deref_mut()).filter(|s| !s.foreign) else {
            return false;
        };
        if !f(s, w, h) {
            return false;
        }
        self.document.redraw(id);
        self.mark_changed();
        true
    }

    /// The chosen layer's space changed as one step named `name`.
    fn scene_step(&mut self, name: &'static str, f: impl FnOnce(&mut Scene, u32, u32) -> bool) -> bool {
        if !self.scene_editable() {
            return false;
        }
        self.name_step(name);
        let id = self.layer;
        self.edit_document(None, |e| e.change_scene(id, f))
    }

    /// Layer › New Layer › 3D layer: an empty 3D layer above the chosen one, chosen.
    pub fn add_3d_layer(&mut self) -> LayerId {
        self.name_step("New 3D Layer");
        self.add_with(|e| e.document.add_3d(Some(e.layer), Scene::default()), false)
    }

    /// Primitive `shape` added to the chosen 3D layer, or (another layer chosen) to a new 3D
    /// layer made for it (as a 3D material dropped on another layer does), picked.
    pub fn add_primitive(&mut self, shape: Primitive) -> bool {
        if self.scene_editable() {
            return self.scene_step("Add 3D primitive", |s, _, _| {
                s.add(shape);
                true
            });
        }
        self.name_step("New 3D Layer");
        self.add_with(
            |e| {
                let mut s = Scene::default();
                s.add(shape);
                e.document.add_3d(Some(e.layer), s)
            },
            false,
        );
        true
    }

    /// The launcher's camera angle `k` of the preset list.
    pub fn camera_preset(&mut self, k: usize) -> bool {
        let Some(p) = CAMERA_PRESETS.get(k) else { return false };
        self.scene_step("Camera", |s, _, _| {
            s.camera.apply(p);
            true
        })
    }

    /// The launcher's Focus on editing target: the camera looks at the picked object's middle.
    pub fn focus_on_picked(&mut self) -> bool {
        self.scene_step("Camera", |s, _, _| {
            let Some(o) = s.picked.and_then(|i| s.objects.get(i)) else { return false };
            s.camera.focus = o.middle();
            true
        })
    }

    /// The launcher's Ground: the picked object's lowest point down onto the ground.
    pub fn ground_picked(&mut self) -> bool {
        self.scene_step("Ground", |s, _, _| {
            let Some(o) = s.picked.and_then(|i| s.objects.get_mut(i)) else { return false };
            let low = o.box_corners().iter().map(|c| c.y).fold(f32::INFINITY, f32::min);
            if !low.is_finite() || low.abs() < 1e-4 {
                return false;
            }
            o.position.y -= low;
            true
        })
    }

    /// The Transform category's Position: the picked object's base stands at `p`.
    pub fn set_picked_position(&mut self, p: V3) -> bool {
        self.scene_step("Move 3D object", |s, _, _| {
            let Some(o) = s.picked.and_then(|i| s.objects.get_mut(i)) else { return false };
            o.position = p;
            true
        })
    }

    /// Canvas point `p` on the screen.
    fn canvas_on_screen(&self, p: Vec2) -> Vec2 {
        self.to_screen().apply(p)
    }

    /// The grid, the picked object's box and its manipulator on the screen (none: the chosen
    /// layer isn't a 3D layer of ours).
    pub fn manipulator_3d(&self) -> Option<Manipulator3d> {
        let s = self.scene().filter(|s| !s.foreign)?;
        let (w, h) = self.canvas_size();
        let shot = s.shot(w, h);
        let line =
            |a: V3, b: V3| Some((self.canvas_on_screen(shot.project(a)?), self.canvas_on_screen(shot.project(b)?)));
        let mut out = Manipulator3d::default();
        let half = GRID_STEP * GRID_LINES as f32;
        for k in -GRID_LINES..=GRID_LINES {
            let t = k as f32 * GRID_STEP;
            out.grid.extend(line(V3::new(t, 0.0, -half), V3::new(t, 0.0, half)));
            out.grid.extend(line(V3::new(-half, 0.0, t), V3::new(half, 0.0, t)));
        }
        let Some(o) = s.picked.and_then(|i| s.objects.get(i)) else { return Some(out) };
        let c = o.box_corners();
        for (a, b) in EDGES {
            if let (Some(&a), Some(&b)) = (c.get(a), c.get(b)) {
                out.edges.extend(line(a, b));
            }
        }
        let mid = o.middle();
        if let Some(m) = shot.project(mid) {
            let middle = self.canvas_on_screen(m);
            let d = self.viewport.density.max(0.1);
            let length = ARM * d / self.zoom().max(1e-3) / shot.pixels_per_unit(mid).max(1e-6);
            let arm = |a: V3| shot.project(mid + a * length).map(|q| self.canvas_on_screen(q));
            if let (Some(x), Some(y), Some(z)) =
                (arm(V3::new(1.0, 0.0, 0.0)), arm(V3::new(0.0, 1.0, 0.0)), arm(V3::new(0.0, 0.0, 1.0)))
            {
                let off = ARM * 0.7 * d;
                out.handles = Some(Handles3d {
                    middle,
                    axes: [x, y, z],
                    turn: middle + Vec2::new(off, off),
                    scale: middle + Vec2::new(-off, off),
                });
            }
        }
        Some(out)
    }

    /// A press with the object tool on the chosen 3D layer at screen point `at`, with the
    /// pointer's `buttons` held (see [`modkeys`]): what it takes (none: not a 3D layer of ours).
    pub fn object_press_3d(&mut self, at: Vec2, buttons: u32) -> bool {
        // another app's space can't be edited: the press is taken and nothing moves (GUESS)
        if self.scene().is_some_and(|s| s.foreign) {
            return true;
        }
        if !self.scene_editable() {
            return false;
        }
        self.end_stroke();
        let grab = if buttons & modkeys::MIDDLE_CLICK != 0 {
            Grab3d::Pan
        } else if buttons & modkeys::RIGHT_CLICK != 0 {
            Grab3d::Dolly
        } else if let Some(g) = self.handle_at(at) {
            g
        } else {
            let Some(p) = self.screen_to_canvas(at) else { return false };
            let (w, h) = self.canvas_size();
            let hit = self.scene().and_then(|s| s.pick(w, h, p));
            let id = self.layer;
            if let Some(l) = self.document.layer_mut(id).and_then(|l| l.scene.as_deref_mut()) {
                l.picked = hit;
            }
            self.mark_changed();
            if hit.is_some() { Grab3d::Plane } else { Grab3d::Orbit }
        };
        self.drag3d = Some(Drag3d { grab, layer: self.layer, last: at, before: self.snapshot(), moved: false });
        true
    }

    /// The picked object's handle under screen point `at`.
    fn handle_at(&self, at: Vec2) -> Option<Grab3d> {
        let h = self.manipulator_3d()?.handles?;
        let reach = HANDLE_REACH * self.viewport.density.max(0.1);
        let near = |q: Vec2| (q - at).length() <= reach;
        if near(h.turn) {
            return Some(Grab3d::Turn);
        }
        if near(h.scale) {
            return Some(Grab3d::Scale);
        }
        (0u8..3).find(|&k| h.axes.get(usize::from(k)).copied().is_some_and(near)).map(Grab3d::Axis)
    }

    /// Whether a drag on a 3D layer is going on.
    pub fn dragging_3d(&self) -> bool {
        self.drag3d.is_some()
    }

    /// The drag on a 3D layer goes on to screen point `at`.
    pub fn object_to_3d(&mut self, at: Vec2) -> bool {
        let Some((grab, layer, last)) = self.drag3d.as_ref().map(|d| (d.grab, d.layer, d.last)) else { return false };
        if (at - last).length() < 1e-3 {
            return true;
        }
        let d = self.viewport.density.max(0.1);
        let (dx, dy) = ((at.x - last.x) / d, (at.y - last.y) / d);
        let canvas = (self.screen_to_canvas(last), self.screen_to_canvas(at));
        let changed = self.change_scene(layer, |s, w, h| {
            let shot = s.shot(w, h);
            match grab {
                Grab3d::Orbit => {
                    let right = if s.frame.is_some_and(|f| f.mirror) { -dx } else { dx };
                    s.camera.orbit_by_drag(right, -dy, ORBIT_PER_UNIT);
                }
                Grab3d::Dolly => s.camera.dolly((dy * DOLLY_PER_UNIT).exp()),
                Grab3d::Pan => {
                    let (Some(a), Some(b)) = canvas else { return false };
                    let u = s.camera.units_per_pixel(s.frame_on(w, h).height);
                    let (_, r, up) = shot.basis();
                    s.camera.focus = s.camera.focus + r * (-(b.x - a.x) * u) + up * ((b.y - a.y) * u);
                }
                _ => return move_picked(s, &shot, grab, canvas, dx, dy),
            }
            true
        });
        if let Some(drag) = self.drag3d.as_mut() {
            drag.last = at;
            drag.moved |= changed;
        }
        true
    }

    /// The drag on a 3D layer ends: one step if anything changed.
    pub fn object_release_3d(&mut self) -> bool {
        let Some(d) = self.drag3d.take() else { return false };
        if d.moved {
            let name = match d.grab {
                Grab3d::Orbit | Grab3d::Pan | Grab3d::Dolly => "Camera",
                Grab3d::Plane | Grab3d::Axis(_) => "Move 3D object",
                Grab3d::Turn => "Rotate 3D object",
                Grab3d::Scale => "Scale 3D object",
            };
            self.history.record(d.before, name.to_owned());
            self.edits += 1;
            self.changed();
        }
        true
    }
}

/// The picked object of `s` moved, turned or scaled by a drag from canvas point `canvas.0` to
/// `canvas.1` (`dx`, `dy`: the same in screen units).
fn move_picked(
    s: &mut Scene,
    shot: &Shot,
    grab: Grab3d,
    canvas: (Option<Vec2>, Option<Vec2>),
    dx: f32,
    dy: f32,
) -> bool {
    let Some(o) = s.picked.and_then(|i| s.objects.get_mut(i)) else { return false };
    let (Some(a), Some(b)) = canvas else { return false };
    match grab {
        Grab3d::Plane => {
            let level = o.position.y;
            let hit = |p: Vec2| {
                let (from, way) = shot.ray(p);
                if way.y.abs() < 1e-6 {
                    return None;
                }
                let t = (level - from.y) / way.y;
                (t > 0.0).then(|| from + way * t)
            };
            let (Some(p), Some(q)) = (hit(a), hit(b)) else { return false };
            o.position = o.position + (q - p);
        }
        Grab3d::Axis(k) => {
            let axis = [V3::new(1.0, 0.0, 0.0), V3::new(0.0, 1.0, 0.0), V3::new(0.0, 0.0, 1.0)];
            let Some(&way) = axis.get(usize::from(k)) else { return false };
            let mid = o.middle();
            let (Some(m), Some(e)) = (shot.project(mid), shot.project(mid + way * 10.0)) else { return false };
            let along = e - m;
            let len2 = along.x * along.x + along.y * along.y;
            if len2 < 1e-6 {
                return false;
            }
            let drag = b - a;
            o.position = o.position + way * ((drag.x * along.x + drag.y * along.y) / len2 * 10.0);
        }
        Grab3d::Turn => o.rotation.y += dx * TURN_PER_UNIT,
        Grab3d::Scale => {
            let by = (-dy * SCALE_PER_UNIT).exp();
            let keep = |v: f32| (v * by).clamp(0.001, 1000.0);
            o.scale = V3::new(keep(o.scale.x), keep(o.scale.y), keep(o.scale.z));
        }
        Grab3d::Orbit | Grab3d::Pan | Grab3d::Dolly => return false,
    }
    true
}

#[cfg(test)]
mod tests;
