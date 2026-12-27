//! 3D layers with the object tool. A press on an object picks it (with Shift, or the selection mode
//! "add", beside the others) and a drag moves it along the ground. The **root manipulator**'s arms
//! move what is picked along an axis (red X, green Y, blue Z), its disc turns it about the upright
//! and its square scales it. The **movement manipulator**'s modes ([`MoveMode`], read) make every
//! drag on the canvas theirs until pressed again; dragged itself, a mode's button does its work
//! without taking it up (read). A drag on nothing turns the camera round its focal point; the wheel
//! button moves it across, the right button nearer or further (read); two fingers move, pinch and
//! roll it where "Adjust camera with touch gestures" is on (read; off at first). The **object
//! launcher**'s commands, the settings' and the object list's changes. Each drag is one step.
//!
//! GUESSES (unmeasured): the handles' look and places, the drags' speeds, the left drag on nothing
//! turning the camera, the step names, how each turning mode turns (see [`Grab3d`]), what Snap and
//! move and Snap to 3D models hold to, a press in a mode picking only when it doesn't move, several
//! objects turned and scaled about the first at first.

use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::scene3d::{CAMERA_PRESETS, Object3D, Part, Primitive, SCALE_RANGE, Scene, Shot, V3};

use super::{Edit, Editor, Snapshot};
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
/// The same for a finger: a target 44 units across, the nearest handle taking it.
pub const FINGER_REACH: f32 = 22.0;
/// A press that moves less than this is a tap, screen units.
const TAP: f32 = 3.0;
/// How near an object's side comes to another's before it holds to it, screen units.
pub const SNAP_REACH: f32 = 8.0;
/// The ground's grid: lines this far apart, this many each side of the middle (units).
pub const GRID_STEP: f32 = 100.0;
pub const GRID_LINES: i32 = 5;

/// What a drag on a 3D layer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grab3d {
    Orbit,
    Pan,
    Dolly,
    /// Two fingers: the camera moved, brought nearer and rolled at once.
    Fingers,
    /// The picked objects along the ground's plane.
    Plane,
    /// The picked objects on the plane facing the camera (read).
    View,
    /// The picked objects along axis 0 (X), 1 (Y) or 2 (Z).
    Axis(u8),
    /// Along the ground, set down on it or on the object under them.
    Snap,
    /// The picked objects turned about the upright.
    Turn,
    /// Turned as the camera sees them: across about its up, up and down about its right.
    Tumble,
    /// Turned on the plane facing the camera, round their middle.
    Spin,
    /// The picked objects scaled evenly.
    Scale,
}

impl Grab3d {
    fn step(self) -> &'static str {
        match self {
            Grab3d::Orbit | Grab3d::Pan | Grab3d::Dolly | Grab3d::Fingers => "Camera",
            Grab3d::Plane | Grab3d::View | Grab3d::Axis(_) | Grab3d::Snap => "Move 3D object",
            Grab3d::Turn | Grab3d::Tumble | Grab3d::Spin => "Rotate 3D object",
            Grab3d::Scale => "Scale 3D object",
        }
    }
}

/// The movement manipulator's modes, in its buttons' order (read).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveMode {
    RotateCamera,
    MoveCamera,
    CameraInOut,
    MoveOnPlane,
    RotateView,
    RotatePlane,
    RotateSpace,
    SnapMove,
}

impl MoveMode {
    pub const ALL: [MoveMode; 8] = [
        MoveMode::RotateCamera,
        MoveMode::MoveCamera,
        MoveMode::CameraInOut,
        MoveMode::MoveOnPlane,
        MoveMode::RotateView,
        MoveMode::RotatePlane,
        MoveMode::RotateSpace,
        MoveMode::SnapMove,
    ];

    fn grab(self) -> Grab3d {
        match self {
            MoveMode::RotateCamera => Grab3d::Orbit,
            MoveMode::MoveCamera => Grab3d::Pan,
            MoveMode::CameraInOut => Grab3d::Dolly,
            MoveMode::MoveOnPlane => Grab3d::View,
            MoveMode::RotateView => Grab3d::Tumble,
            MoveMode::RotatePlane => Grab3d::Spin,
            MoveMode::RotateSpace => Grab3d::Turn,
            MoveMode::SnapMove => Grab3d::Snap,
        }
    }
}

/// What several picked objects turn and scale about ("Pivot point for multiple objects").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pivot {
    #[default]
    First,
    /// Each about its own middle.
    Local,
    Midpoint,
}

impl Pivot {
    pub const ALL: [Pivot; 3] = [Pivot::First, Pivot::Local, Pivot::Midpoint];

    pub fn name(self) -> &'static str {
        match self {
            Pivot::First => "First selected",
            Pivot::Local => "Local pivots",
            Pivot::Midpoint => "Midpoint",
        }
    }
}

/// How the object tool works on 3D layers: the app's, whichever document is open.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneTools {
    /// The movement manipulator's mode, while one is on.
    pub mode: Option<MoveMode>,
    /// Its "Snap to 3D models".
    pub snap: bool,
    /// The tool settings' categories unfolded, a bit each (see `panels::scene_item`).
    pub open: u8,
    /// The rows their eyes keep from the tool settings.
    pub hidden: Vec<u32>,
    pub fixed_ratio: bool,
    /// "Link camera advancing/retreating".
    pub link_perspective: bool,
    /// "Adapt view to object".
    pub adapt_view: bool,
    /// "Adjust camera with touch gestures" (read: to be turned on first).
    pub touch_camera: bool,
    pub pivot: Pivot,
}

impl Default for SceneTools {
    fn default() -> SceneTools {
        SceneTools {
            mode: None,
            snap: false,
            open: 1,
            hidden: Vec::new(),
            fixed_ratio: true,
            link_perspective: false,
            adapt_view: false,
            touch_camera: false,
            pivot: Pivot::First,
        }
    }
}

pub(super) struct Drag3d {
    grab: Grab3d,
    layer: LayerId,
    /// The last screen point.
    last: Vec2,
    before: Snapshot,
    /// It went further than a tap.
    begun: bool,
    moved: bool,
    /// What the press stands for when it doesn't move: picking what is there, beside the others
    /// or alone.
    tap: Option<(Option<usize>, bool)>,
    /// How far the objects stand from where the pointer took them, held to something.
    held_off: V3,
}

/// The ground's grid and the picked object's box and root manipulator on the screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manipulator3d {
    pub grid: Vec<(Vec2, Vec2)>,
    pub edges: Vec<(Vec2, Vec2)>,
    /// What is picked's middle, its arms' ends (X, Y, Z), its disc and its square.
    pub handles: Option<Handles3d>,
    /// Round the picked objects' boxes: the top left and bottom right.
    pub bounds: Option<(Vec2, Vec2)>,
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
        let was = s.clone();
        if !f(s, w, h) || *s == was {
            return false;
        }
        self.document.redraw(id);
        self.mark_changed();
        true
    }

    /// The chosen layer's space changed as one step named `name`.
    pub(crate) fn scene_step(&mut self, name: &'static str, f: impl FnOnce(&mut Scene, u32, u32) -> bool) -> bool {
        if !self.scene_editable() {
            return false;
        }
        self.name_step(name);
        let id = self.layer;
        self.edit_document(None, |e| e.change_scene(id, f))
    }

    /// The same for setting `item` of the tool settings: a drag of its slider is one step.
    pub fn scene_set(&mut self, item: u32, name: &'static str, f: impl FnOnce(&mut Scene, u32, u32) -> bool) -> bool {
        if !self.scene_editable() {
            return false;
        }
        self.name_step(name);
        let id = self.layer;
        self.edit_document(Some(Edit::Scene(id, item, self.presses)), |e| e.change_scene(id, f))
    }

    /// The interface was pressed: a slider dragged from here is a step of its own.
    pub fn pressed_anew(&mut self) {
        self.presses = self.presses.wrapping_add(1);
        self.slider_let_go();
    }

    pub fn scene_tools(&self) -> &SceneTools {
        &self.scene_tools
    }

    pub fn scene_tools_mut(&mut self) -> &mut SceneTools {
        self.mark_changed();
        &mut self.scene_tools
    }

    /// The movement manipulator's button `k` pressed: its mode taken up, or let go when it was on;
    /// the last one, Snap to 3D models, turned over beside it (read).
    pub fn press_move_mode(&mut self, k: usize) {
        let t = self.scene_tools_mut();
        match MoveMode::ALL.get(k) {
            Some(&m) => t.mode = (t.mode != Some(m)).then_some(m),
            None => t.snap = !t.snap,
        }
    }

    /// Changes what is picked (no step, nothing drawn again).
    fn picks(&mut self, f: impl FnOnce(&mut Scene)) {
        let id = self.layer;
        if let Some(s) = self.document.layer_mut(id).and_then(|l| l.scene.as_deref_mut()) {
            f(s);
        }
        self.mark_changed();
    }

    /// The object list's `part` chosen, or its object `i`, alone or beside the others (Shift).
    pub fn choose_in_scene(&mut self, part: Part, i: usize, add: bool) {
        self.end_work();
        self.picks(|s| match part {
            Part::Objects if add => s.pick_too(i),
            Part::Objects => s.pick_only(i),
            _ => s.part = part,
        });
    }

    /// The launcher's next (or previous) object of the list picked, round from its end.
    pub fn pick_next_3d(&mut self, forward: bool) -> bool {
        let Some((n, now)) = self.scene().filter(|s| !s.foreign).map(|s| (s.objects.len(), s.picked.last().copied()))
        else {
            return false;
        };
        if n == 0 {
            return false;
        }
        let to = match (now, forward) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        self.choose_in_scene(Part::Objects, to, false);
        true
    }

    /// Whether objects of a 3D layer are picked that can be taken away.
    pub fn deletes_3d(&self) -> bool {
        self.scene_editable() && self.scene().is_some_and(|s| s.part == Part::Objects && !s.picked.is_empty())
    }

    /// The picked objects taken away (the locked ones stay).
    pub fn delete_picked_3d(&mut self) -> bool {
        self.scene_step("Delete 3D object", |s, _, _| s.delete_picked())
    }

    /// The launcher's Reset scale (the picked objects as large as they were made) and Reset
    /// rotation.
    pub fn reset_picked_3d(&mut self, scale: bool) -> bool {
        self.scene_step(if scale { "Scale 3D object" } else { "Rotate 3D object" }, |s, _, _| {
            s.each_picked(|o| {
                if scale {
                    o.scale = V3::new(1.0, 1.0, 1.0);
                } else {
                    o.rotation = V3::default();
                }
            })
        })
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
            if !s.camera.locked {
                s.camera.apply(p);
            }
            true
        })
    }

    /// The launcher's Focus on editing target: the camera looks at the picked objects' middle.
    pub fn focus_on_picked(&mut self) -> bool {
        self.scene_step("Camera", |s, _, _| {
            let Some(m) = pivot_of(s, Pivot::Midpoint).filter(|_| !s.camera.locked) else { return false };
            s.camera.focus = m;
            true
        })
    }

    /// The launcher's Ground: each picked object's lowest point down onto the ground.
    pub fn ground_picked(&mut self) -> bool {
        self.scene_step("Ground", |s, _, _| {
            let c = s.camera.clone();
            s.each_picked(|o| {
                let low = o.facing(&c).extent().0.y;
                if low.is_finite() && low.abs() >= 1e-4 {
                    o.position.y -= low;
                }
            })
        })
    }

    /// The Transform category's Position: the object picked last stands at `p`, the others moved
    /// with it.
    pub fn set_picked_position(&mut self, p: V3) -> bool {
        self.scene_step("Move 3D object", |s, _, _| {
            let Some(by) = s.main().map(|o| p - o.position) else { return false };
            s.each_picked(|o| o.position = o.position + by)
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
        let corners: Vec<[V3; 8]> = s.picked_objects().map(|o| o.box_corners()).collect();
        for c in &corners {
            for (a, b) in EDGES {
                if let (Some(&a), Some(&b)) = (c.get(a), c.get(b)) {
                    out.edges.extend(line(a, b));
                }
            }
        }
        out.bounds = corners.iter().flatten().filter_map(|c| shot.project(*c)).fold(None, |b, q| {
            let q = self.canvas_on_screen(q);
            let (lo, hi) = b.unwrap_or((q, q));
            Some((Vec2::new(lo.x.min(q.x), lo.y.min(q.y)), Vec2::new(hi.x.max(q.x), hi.y.max(q.y))))
        });
        let Some(mid) = pivot_of(s, self.scene_tools.pivot) else { return Some(out) };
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
        self.object_release_3d();
        let mut tap = None;
        let mut before = None;
        let grab = if buttons & modkeys::MIDDLE_CLICK != 0 {
            Grab3d::Pan
        } else if buttons & modkeys::RIGHT_CLICK != 0 {
            Grab3d::Dolly
        } else if let Some(g) = self.handle_at(at) {
            g
        } else {
            let Some(p) = self.screen_to_canvas(at) else { return false };
            let (w, h) = self.canvas_size();
            let (hit, already) = self.scene().map_or((None, false), |s| {
                let hit = s.pick(w, h, p);
                (hit, hit.is_some_and(|i| s.picked.contains(&i)))
            });
            let adding = self.held.0 || self.object_select == 1;
            let mode = self.scene_tools.mode;
            if mode.is_some() || already {
                tap = Some((hit, adding));
            } else {
                before = self.tap_3d(hit, adding);
            }
            match mode {
                Some(m) => m.grab(),
                None if hit.is_some() => Grab3d::Plane,
                None => Grab3d::Orbit,
            }
        };
        self.begin_3d(grab, at, before, tap);
        true
    }

    /// A drag from the movement manipulator's button `k` itself: its mode's work, the mode in use
    /// staying (read).
    pub fn move_mode_drag(&mut self, k: usize, at: Vec2) -> bool {
        let Some(m) = MoveMode::ALL.get(k).filter(|_| self.scene_editable()) else { return false };
        self.end_work();
        self.begin_3d(m.grab(), at, None, None);
        true
    }

    /// `before`: how things were, when the press itself changed something to be undone with it.
    fn begin_3d(&mut self, grab: Grab3d, at: Vec2, before: Option<Snapshot>, tap: Option<(Option<usize>, bool)>) {
        let moved = before.is_some();
        self.drag3d = Some(Drag3d {
            grab,
            layer: self.layer,
            last: at,
            before: before.unwrap_or_else(|| self.snapshot()),
            begun: false,
            moved,
            tap,
            held_off: V3::default(),
        });
    }

    /// A tap at object `hit` (none: at nothing): picked alone, or `adding` it beside the others or
    /// letting it go; nothing there lets all go (GUESS: not while adding). Where the view adapts to
    /// the object (read), the camera's focal point goes to it: what was before that.
    fn tap_3d(&mut self, hit: Option<usize>, adding: bool) -> Option<Snapshot> {
        self.picks(|s| match hit {
            Some(i) if adding => s.pick_too(i),
            Some(i) => s.pick_only(i),
            None if adding => {}
            None => {
                s.picked.clear();
                s.part = Part::Objects;
            }
        });
        hit.filter(|_| self.scene_tools.adapt_view)?;
        let (before, id) = (self.snapshot(), self.layer);
        self.change_scene(id, |s, _, _| {
            let Some(m) = pivot_of(s, Pivot::Midpoint).filter(|_| !s.camera.locked) else { return false };
            s.camera.focus = m;
            true
        })
        .then_some(before)
    }

    /// The picked objects' handle nearest screen point `at`, within a finger's or a pen's reach.
    fn handle_at(&self, at: Vec2) -> Option<Grab3d> {
        let h = self.manipulator_3d()?.handles?;
        let reach = if self.finger { FINGER_REACH } else { HANDLE_REACH * self.handle_scale() };
        let reach = reach * self.viewport.density.max(0.1);
        let [x, y, z] = h.axes;
        [
            (h.turn, Grab3d::Turn),
            (h.scale, Grab3d::Scale),
            (x, Grab3d::Axis(0)),
            (y, Grab3d::Axis(1)),
            (z, Grab3d::Axis(2)),
        ]
        .into_iter()
        .map(|(q, g)| ((q - at).length(), g))
        // (a finger on the objects' middle drags them: it is nearer than any handle's)
        .filter(|(far, _)| *far <= reach && (!self.finger || *far < (h.middle - at).length()))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, g)| g)
    }

    /// Whether a drag on a 3D layer is going on.
    pub fn dragging_3d(&self) -> bool {
        self.drag3d.is_some()
    }

    /// The drag on a 3D layer goes on to screen point `at`.
    pub fn object_to_3d(&mut self, at: Vec2) -> bool {
        let d = self.viewport.density.max(0.1);
        let Some(drag) = self.drag3d.as_mut() else { return false };
        drag.begun |= (at - drag.last).length() >= TAP * d;
        if !drag.begun || (at - drag.last).length() < 1e-3 {
            return true;
        }
        let (grab, layer, last, mut held_off) = (drag.grab, drag.layer, drag.last, drag.held_off);
        let by = ((at.x - last.x) / d, (at.y - last.y) / d);
        let (Some(a), Some(b)) = (self.screen_to_canvas(last), self.screen_to_canvas(at)) else { return true };
        let pivot = self.scene_tools.pivot;
        let snap = self.scene_tools.snap.then(|| SNAP_REACH * d / self.zoom().max(1e-3));
        let changed = self.change_scene(layer, |s, w, h| match grab {
            Grab3d::Orbit | Grab3d::Pan | Grab3d::Dolly | Grab3d::Fingers => move_camera(s, grab, (a, b), by, (w, h)),
            _ => move_picked(s, &Moving { shot: s.shot(w, h), grab, a, b, by, pivot, snap }, &mut held_off),
        });
        if let Some(drag) = self.drag3d.as_mut() {
            drag.last = at;
            drag.moved |= changed;
            drag.held_off = held_off;
        }
        true
    }

    /// Whether two fingers on the canvas move the 3D layer's camera rather than the canvas.
    pub fn fingers_move_camera(&self) -> bool {
        self.scene_tools.touch_camera && self.scene_editable() && self.scene().is_some_and(|s| !s.camera.locked)
    }

    /// Two fingers about screen point `at` went `way` on, spread `scale` times and turned by `turn`
    /// (radians, clockwise): the camera moves across, comes nearer and rolls with them, until they
    /// lift ([`Editor::fingers_lift_3d`]).
    pub fn camera_fingers(&mut self, at: Vec2, way: Vec2, scale: f32, turn: f32) {
        if !self.drag3d.as_ref().is_some_and(|d| d.grab == Grab3d::Fingers) {
            self.end_work();
            self.begin_3d(Grab3d::Fingers, at, None, None);
        }
        let Some(layer) = self.drag3d.as_ref().map(|d| d.layer) else { return };
        let (Some(a), Some(b)) = (self.screen_to_canvas(at), self.screen_to_canvas(at + way)) else { return };
        // (a canvas shown mirrored turns the other way)
        let m = self.to_screen();
        let (o, x, y) = (m.apply(Vec2::ZERO), m.apply(Vec2::new(1.0, 0.0)), m.apply(Vec2::new(0.0, 1.0)));
        let (x, y) = (x - o, y - o);
        let shown_mirrored = x.x * y.y - x.y * y.x < 0.0;
        let changed = self.change_scene(layer, |s, w, h| {
            move_camera(s, Grab3d::Pan, (a, b), (0.0, 0.0), (w, h));
            if scale.is_finite() && scale > 1e-3 {
                s.camera.dolly(1.0 / scale);
                s.camera.projection_scale = (s.camera.projection_scale / scale).clamp(1.0, 1_000_000.0);
            }
            let mirrored = shown_mirrored != s.frame.is_some_and(|f| f.mirror);
            let roll = s.camera.roll + if mirrored { -turn } else { turn }.to_degrees();
            s.camera.roll = (roll + 180.0).rem_euclid(360.0) - 180.0;
            true
        });
        if let Some(d) = self.drag3d.as_mut() {
            d.moved |= changed;
        }
    }

    /// The two fingers that moved the camera are up: one step.
    pub fn fingers_lift_3d(&mut self) {
        if self.drag3d.as_ref().is_some_and(|d| d.grab == Grab3d::Fingers) {
            self.object_release_3d();
        }
    }

    /// The fingers' drag was a tap: the camera goes back to where it was, no step.
    pub fn fingers_tapped_3d(&mut self) {
        if let Some(d) = self.drag3d.take_if(|d| d.grab == Grab3d::Fingers)
            && d.moved
        {
            self.restore(d.before);
        }
    }

    /// The drag on a 3D layer ends: one step if anything changed.
    pub fn object_release_3d(&mut self) -> bool {
        let Some(d) = self.drag3d.take() else { return false };
        let mut before = d.moved.then_some(d.before);
        // (a press that only turned the view to what it picked)
        let mut name = if d.begun || d.grab == Grab3d::Fingers { d.grab.step() } else { "Camera" };
        if let Some((hit, adding)) = d.tap.filter(|_| !d.begun)
            && let Some(was) = self.tap_3d(hit, adding)
        {
            before = Some(was);
            name = "Camera";
        }
        if let Some(before) = before {
            self.history.record(before, name.to_owned());
            self.edits += 1;
            self.changed();
        }
        true
    }
}

/// The point the picked objects turn and scale about, and their manipulator's middle (none picked:
/// none).
fn pivot_of(s: &Scene, pivot: Pivot) -> Option<V3> {
    let middles: Vec<V3> = s.picked_objects().map(|o| o.middle()).collect();
    let first = *middles.first()?;
    if pivot == Pivot::First {
        return Some(first);
    }
    Some(middles.iter().fold(V3::default(), |a, m| a + *m) * (1.0 / middles.len() as f32))
}

/// The camera of `s` moved by a drag between two canvas points, `by` in screen units, on a canvas of
/// that size; false when it is locked.
fn move_camera(s: &mut Scene, grab: Grab3d, (a, b): (Vec2, Vec2), (dx, dy): (f32, f32), (w, h): (u32, u32)) -> bool {
    if s.camera.locked {
        return false;
    }
    match grab {
        Grab3d::Orbit => {
            let right = if s.frame.is_some_and(|f| f.mirror) { -dx } else { dx };
            s.camera.orbit_by_drag(right, -dy, ORBIT_PER_UNIT);
        }
        Grab3d::Dolly => {
            let by = (dy * DOLLY_PER_UNIT).exp();
            s.camera.dolly(by);
            // (in parallel nothing grows by coming nearer: its view does, GUESS)
            if s.camera.projection == craftstudiopaint_engine::scene3d::Projection::Parallel {
                s.camera.projection_scale = (s.camera.projection_scale * by).clamp(1.0, 1_000_000.0);
            }
        }
        _ => {
            let u = s.camera.units_per_pixel(s.frame_on(w, h).height);
            let (_, r, up) = s.shot(w, h).basis();
            s.camera.focus = s.camera.focus + r * (-(b.x - a.x) * u) + up * ((b.y - a.y) * u);
        }
    }
    true
}

/// A drag of the picked objects: its sight, its canvas points, how far it went in screen units, what
/// they turn about and how near they hold to others (canvas pixels).
struct Moving {
    shot: Shot,
    grab: Grab3d,
    a: Vec2,
    b: Vec2,
    by: (f32, f32),
    pivot: Pivot,
    snap: Option<f32>,
}

/// The picked objects of `s` moved, turned or scaled by `m`; `off`: how far they stand from where
/// the pointer took them, held to something.
fn move_picked(s: &mut Scene, m: &Moving, off: &mut V3) -> bool {
    let Some(mid) = pivot_of(s, m.pivot) else { return false };
    let (shot, a, b, (dx, dy)) = (&m.shot, m.a, m.b, m.by);
    let mirror = if s.frame.is_some_and(|f| f.mirror) { -1.0 } else { 1.0 };
    let (f, r, u) = s.camera.basis();
    // which ways it may hold to others
    let mut free = V3::new(1.0, 1.0, 1.0);
    let way = match m.grab {
        Grab3d::Plane | Grab3d::Snap => {
            free.y = 0.0;
            let level = s.picked.first().and_then(|i| s.objects.get(*i)).map_or(0.0, |o| o.position.y);
            let hit = |p: Vec2| {
                let (from, way) = shot.ray(p);
                if way.y.abs() < 1e-6 {
                    return None;
                }
                let t = (level - from.y) / way.y;
                (t > 0.0).then(|| from + way * t)
            };
            let (Some(p), Some(q)) = (hit(a), hit(b)) else { return false };
            q - p
        }
        Grab3d::View => {
            let unit = 1.0 / shot.pixels_per_unit(mid).max(1e-6);
            let (_, right, up) = shot.basis();
            right * ((b.x - a.x) * unit) - up * ((b.y - a.y) * unit)
        }
        Grab3d::Axis(k) => {
            let axis = [V3::new(1.0, 0.0, 0.0), V3::new(0.0, 1.0, 0.0), V3::new(0.0, 0.0, 1.0)];
            let Some(&way) = axis.get(usize::from(k)) else { return false };
            free = way;
            let (Some(p), Some(e)) = (shot.project(mid), shot.project(mid + way * 10.0)) else { return false };
            let along = e - p;
            let len2 = along.x * along.x + along.y * along.y;
            if len2 < 1e-6 {
                return false;
            }
            let drag = b - a;
            way * ((drag.x * along.x + drag.y * along.y) / len2 * 10.0)
        }
        Grab3d::Turn => return turn_picked(s, V3::new(0.0, 1.0, 0.0), dx * mirror * TURN_PER_UNIT, m.pivot, mid),
        Grab3d::Tumble => {
            let across = turn_picked(s, u, dx * mirror * TURN_PER_UNIT, m.pivot, mid);
            return turn_picked(s, r, dy * TURN_PER_UNIT, m.pivot, mid) || across;
        }
        Grab3d::Spin => {
            let Some(c) = shot.project(mid) else { return false };
            let (p, q) = (a - c, b - c);
            let by = (p.x * q.y - p.y * q.x).atan2(p.x * q.x + p.y * q.y);
            return turn_picked(s, f, by.to_degrees() * mirror, m.pivot, mid);
        }
        Grab3d::Scale => {
            let by = (-dy * SCALE_PER_UNIT).exp();
            let alone = m.pivot == Pivot::Local || s.picked.len() < 2;
            let keep = |v: f32| (v * by).clamp(SCALE_RANGE.0, SCALE_RANGE.1);
            return s.each_picked(|o| {
                o.scale = V3::new(keep(o.scale.x), keep(o.scale.y), keep(o.scale.z));
                if !alone {
                    o.position = mid + (o.position - mid) * by;
                }
            });
        }
        Grab3d::Orbit | Grab3d::Pan | Grab3d::Dolly | Grab3d::Fingers => return false,
    };
    // where the pointer has them, then where they hold
    let back = way - *off;
    if !s.each_picked(|o| o.position = o.position + back) {
        return false;
    }
    *off = match (m.grab, m.snap) {
        (Grab3d::Snap, _) => set_down(s),
        (_, Some(reach)) => beside(s, reach / shot.pixels_per_unit(mid).max(1e-6)).times(free),
        _ => V3::default(),
    };
    let to = *off;
    s.each_picked(|o| o.position = o.position + to)
}

/// The picked objects turned about the space's `axis` through `mid` (or each through its own
/// middle).
fn turn_picked(s: &mut Scene, axis: V3, degrees: f32, pivot: Pivot, mid: V3) -> bool {
    let alone = pivot == Pivot::Local || s.picked.len() < 2;
    s.each_picked(|o: &mut Object3D| {
        let about = if alone { o.middle() } else { mid };
        o.turn_about(axis, degrees);
        o.position = about + (o.position - about).turned(axis, degrees);
    })
}

/// A box in the space: its lowest corner and its highest.
type Box3 = (V3, V3);

/// The box round the picked objects, and each other shown object's.
fn boxes(s: &Scene) -> Option<(Box3, Vec<Box3>)> {
    let low = |a: V3, b: V3| V3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
    let high = |a: V3, b: V3| V3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z));
    let ours = s.picked_objects().map(|o| o.extent()).reduce(|p, q| (low(p.0, q.0), high(p.1, q.1)))?;
    let others = s
        .objects
        .iter()
        .enumerate()
        .filter(|(i, o)| o.visible && !s.picked.contains(i))
        .map(|(_, o)| o.facing(&s.camera).extent());
    Some((ours, others.collect()))
}

/// How far down (or up) the picked objects go to stand on the highest object under their middle, or
/// on the ground.
fn set_down(s: &Scene) -> V3 {
    let Some(((lo, hi), others)) = boxes(s) else { return V3::default() };
    let (x, z) = ((lo.x + hi.x) / 2.0, (lo.z + hi.z) / 2.0);
    let under = |b: &&(V3, V3)| (b.0.x..=b.1.x).contains(&x) && (b.0.z..=b.1.z).contains(&z);
    let top = others.iter().filter(under).map(|b| b.1.y).fold(0.0, f32::max);
    V3::new(0.0, top - lo.y, 0.0)
}

/// How far the picked objects go for a side of theirs to meet another's (or the ground) within
/// `reach` units, each way by itself.
fn beside(s: &Scene, reach: f32) -> V3 {
    let Some(((lo, hi), others)) = boxes(s) else { return V3::default() };
    V3::new(
        nearest([lo.x, hi.x], others.iter().flat_map(|b| [b.0.x, b.1.x]), reach),
        nearest([lo.y, hi.y], others.iter().flat_map(|b| [b.0.y, b.1.y]).chain([0.0]), reach),
        nearest([lo.z, hi.z], others.iter().flat_map(|b| [b.0.z, b.1.z]), reach),
    )
}

/// The shortest way from one of `ours` to one of `theirs`, no longer than `reach` (none: 0).
fn nearest(ours: [f32; 2], theirs: impl Iterator<Item = f32>, reach: f32) -> f32 {
    theirs
        .flat_map(|t| ours.map(|o| t - o))
        .filter(|by| by.abs() <= reach)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests;
