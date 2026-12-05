//! Edit › Transform › Scale/Rotate (and the flips, and the selection launcher's scale/rotate):
//! the chosen layer's drawing (or the selected part of it) in a box with handles, scaled, turned
//! and moved by dragging them or by the tool settings' numbers, shown as it goes, kept as one
//! undo step (Enter or ✓) or put back (Esc or ✕), as measured. The free modes move the box's
//! corners one by one (measured): free transform anywhere, distort along a side, skew a whole side
//! along itself, perspective a side's two corners opposite ways.

use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::transform::{self, Interp, Mesh, Placement};

use super::{Editor, Snapshot};

/// The undo step's name (measured).
pub const STEP: &str = "Scale/Rotate";
pub const MESH_STEP: &str = "Mesh Transformation";

/// The Reference point list's points, across and down the box (0 to 1 from its top left), in the
/// list's measured order: Center, Top left, Top right, Bottom right, Bottom left, Top, Left,
/// Right, Bottom; Free position (the "+" dragged) follows them.
pub const REFERENCE_POINTS: [(f32, f32); 9] =
    [(0.5, 0.5), (0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.5, 0.0), (0.0, 0.5), (1.0, 0.5), (0.5, 1.0)];
/// The list's names, Free position last (measured).
pub const REFERENCE_NAMES: [&str; 10] = [
    "Center",
    "Top left",
    "Top right",
    "Bottom right",
    "Bottom left",
    "Top",
    "Left",
    "Right",
    "Bottom",
    "Free position",
];

/// How far (screen pixels at 150 %: about 12) a press may land from a handle and still take it;
/// how far above the box's top the turning handle sits (measured 45 px).
const REACH: f32 = 9.0;
pub const TURN_HANDLE: f32 = 30.0;
/// How soon (seconds) and how near (interface units) a second press must follow the first to be a
/// double press, which finishes a transform when the preferences ask (ours: the usual double click
/// time; not measured).
const DOUBLE_PRESS: f64 = 0.5;
const DOUBLE_REACH: f32 = 16.0;

/// The transform's modes, in the tool settings' measured order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransformMode {
    #[default]
    ScaleRotate,
    Scale,
    Rotate,
    Free,
    Distort,
    Skew,
    Perspective,
}

impl TransformMode {
    pub const ALL: [TransformMode; 7] = [
        TransformMode::ScaleRotate,
        TransformMode::Scale,
        TransformMode::Rotate,
        TransformMode::Free,
        TransformMode::Distort,
        TransformMode::Skew,
        TransformMode::Perspective,
    ];
    pub const NAMES: [&'static str; 7] =
        ["Scale/Rotate", "Scale", "Rotate", "Free Transform", "Distort", "Skew", "Perspective"];

    /// The mode Edit › Transform's line `k` (`Action::Transform(k)`) starts in: Scale... (8),
    /// Rotate... (9), Free Transform... to Perspective... (3 to 6); None keeps Scale/Rotate (0 and
    /// the flips, 1 and 2).
    pub fn of_menu(k: u8) -> Option<TransformMode> {
        match k {
            8 => Some(TransformMode::Scale),
            9 => Some(TransformMode::Rotate),
            3..=6 => TransformMode::ALL.get(usize::from(k)).copied(),
            _ => None,
        }
    }

    /// Whether its turning handle shows (measured: Scale's box has none above its top).
    pub fn turns(self) -> bool {
        self != TransformMode::Scale
    }

    /// Whether its handles move the corners one by one.
    pub fn free(self) -> bool {
        matches!(self, TransformMode::Free | TransformMode::Distort | TransformMode::Skew | TransformMode::Perspective)
    }

    /// The undo step's name.
    pub fn step(self) -> &'static str {
        match self {
            TransformMode::Free => "Free Transform",
            TransformMode::Distort => "Distort",
            TransformMode::Skew => "Skew",
            TransformMode::Perspective => "Perspective",
            _ => STEP,
        }
    }
}

/// What a press took.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    /// One of the eight handles (0 top left, then clockwise: top, top right, right, bottom
    /// right, bottom, bottom left, left), where it was pressed (canvas).
    Handle(usize, Placement, Vec2),
    /// The turning handle, or outside the box: turns about the reference point `about` (canvas),
    /// pressed `start` degrees round it.
    Turn { start: f32, was: Placement, about: Vec2 },
    /// Inside the box: moves it.
    Move { from: Vec2, was: Placement },
    /// The reference point (the "+"): moves it alone (where it was, where it was pressed; canvas).
    Pivot { was: Vec2, from: Vec2 },
    /// The ring under the box: turns the box alone round its middle `mid` (canvas), pressed
    /// `start` degrees round it, the box then at `was` degrees.
    Ring { start: f32, was: f32, mid: Vec2 },
    /// A mesh's point (its index, where it was, where it was pressed).
    MeshPoint(usize, Vec2, Vec2),
    /// Inside a mesh, off its points: the whole mesh moves (from where the pointer last was).
    MeshAll(Vec2),
}

/// A transform under way.
pub(crate) struct Transforming {
    before: Snapshot,
    layer: LayerId,
    taken: Raster,
    rest: Raster,
    pub(crate) placement: Placement,
    pub(crate) interp: Interp,
    pub(crate) keep_aspect: bool,
    pub(crate) mode: TransformMode,
    /// Mesh Transformation's points (none for the other transforms).
    pub(crate) mesh: Option<Mesh>,
    grab: Option<Grab>,
    /// The last press on the canvas (its time and screen point), for a double press.
    last_press: Option<(f64, Vec2)>,
    /// The changes Ctrl+Z takes back inside the transform (the oldest first), and those Ctrl+Y
    /// puts back (the last taken back last).
    undo: Vec<Stage>,
    redo: Vec<Stage>,
    /// The transform as the press being held found it.
    pressed: Option<Stage>,
    /// The reference point, across and down the box (0 to 1 from its top left; the middle at
    /// first): what turning, and scaling with Alt held, go about (measured).
    pivot: (f32, f32),
    /// The box when the ring under it has turned it (canvas corners: its top left, top right,
    /// bottom right, bottom left); none while it is the picture's own.
    frame: Option<[Vec2; 4]>,
    /// The drawn pixels' outline (each row's outer pixel corners, where they were).
    outline: Vec<Vec2>,
}

/// Where a transform stood: its placement, its mesh and its reference point.
#[derive(Clone, PartialEq)]
struct Stage {
    placement: Placement,
    mesh: Option<Mesh>,
    pivot: (f32, f32),
    frame: Option<[Vec2; 4]>,
}

impl Transforming {
    fn stage(&self) -> Stage {
        Stage { placement: self.placement, mesh: self.mesh.clone(), pivot: self.pivot, frame: self.frame }
    }

    /// The box's corners on the canvas: top left, top right, bottom right, bottom left.
    fn corners(&self) -> [Vec2; 4] {
        match &self.mesh {
            Some(mesh) => {
                let last = mesh.points.len().saturating_sub(1);
                let corner = |i: usize| mesh.points.get(i).copied().unwrap_or(Vec2::ZERO);
                [corner(0), corner(mesh.cols - 1), corner(last), corner(last + 1 - mesh.cols)]
            }
            None => self.frame.unwrap_or_else(|| self.placement.corners()),
        }
    }

    /// The smallest box at `angle` degrees round the drawn pixels as they are placed now
    /// (measured: the ring's box).
    fn fitted(&self, angle: f32) -> Option<[Vec2; 4]> {
        let h = self.placement.projective()?;
        let (sin, cos) = angle.to_radians().sin_cos();
        let (u, v) = (Vec2::new(cos, sin), Vec2::new(-sin, cos));
        let dot = |a: Vec2, b: Vec2| a.x * b.x + a.y * b.y;
        let (mut a0, mut a1, mut b0, mut b1) = (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
        for q in self.outline.iter().filter_map(|q| h.apply(*q)) {
            let (a, b) = (dot(q, u), dot(q, v));
            (a0, a1, b0, b1) = (a0.min(a), a1.max(a), b0.min(b), b1.max(b));
        }
        let at = |a: f32, b: f32| u * a + v * b;
        (a0 <= a1 && b0 <= b1).then(|| [at(a0, b0), at(a1, b0), at(a1, b1), at(a0, b1)])
    }

    /// The reference point on the canvas.
    fn pivot_point(&self) -> Vec2 {
        box_point(&self.corners(), self.pivot)
    }

    /// A change made from `was`: it can be taken back, and what could be put back is gone.
    fn record(&mut self, was: Stage) {
        if was != self.stage() {
            self.undo.push(was);
            self.redo.clear();
        }
    }

    /// Back to stage `s` (a free mode keeps its corners).
    fn restore(&mut self, s: Stage) {
        self.placement = s.placement;
        self.mesh = s.mesh;
        self.pivot = s.pivot;
        self.frame = s.frame;
        if self.mode.free() && self.placement.quad.is_none() {
            self.placement.quad = Some(self.placement.corners());
        }
        self.grab = None;
        self.pressed = None;
    }
}

/// Each handle's place on the box: across and down, −1, 0 or 1 from the middle.
const HANDLES: [(f32, f32); 8] =
    [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)];

impl Editor {
    /// Starts a transform of the chosen layer (the selected part when something is selected),
    /// mirrored across or down when asked; false when there is nothing to transform.
    pub fn transform_begin(&mut self, mirror: (bool, bool)) -> bool {
        if self.transform.is_some() {
            return true;
        }
        let ok = self.document.layer(self.layer).is_some_and(|l| l.kind == LayerKind::Raster && !l.locked);
        if !ok || self.on_mask {
            return false;
        }
        self.end_stroke();
        self.job = None;
        let sel = self.selection.as_ref().map(|s| s.selection.clone());
        let Some(pixels) = self.document.layer(self.layer).map(|l| l.pixels.clone()) else { return false };
        let (taken, rest, bounds) = transform::split(&pixels, sel.as_ref());
        let Some(from) = bounds else { return false };
        let mut placement = Placement::new(from);
        if mirror.0 {
            placement.scale.0 = -1.0;
        }
        if mirror.1 {
            placement.scale.1 = -1.0;
        }
        let drawn = outline(&taken, from);
        let before = self.snapshot();
        self.transform = Some(Transforming {
            before,
            layer: self.layer,
            taken,
            rest,
            placement,
            interp: Interp::default(),
            keep_aspect: true,
            mode: TransformMode::ScaleRotate,
            mesh: None,
            grab: None,
            last_press: None,
            undo: Vec::new(),
            redo: Vec::new(),
            pressed: None,
            pivot: (0.5, 0.5),
            frame: None,
            outline: drawn,
        });
        self.show_transform();
        true
    }

    /// Whether a transform is under way.
    pub fn transforming(&self) -> bool {
        self.transform.is_some()
    }

    /// The transform's placement and settings.
    pub fn transform_state(&self) -> Option<(Placement, Interp, bool)> {
        self.transform.as_ref().map(|t| (t.placement, t.interp, t.keep_aspect))
    }

    /// Starts Mesh Transformation of the chosen layer (4 × 4 points over its drawing, measured).
    pub fn transform_begin_mesh(&mut self) -> bool {
        if self.transform.is_some() || !self.transform_begin((false, false)) {
            return false;
        }
        if let Some(t) = self.transform.as_mut() {
            t.mesh = Some(Mesh::new(t.placement.from, 4, 4));
        }
        self.show_transform();
        true
    }

    /// The mesh being bent, if Mesh Transformation is under way.
    pub fn transform_mesh(&self) -> Option<&Mesh> {
        self.transform.as_ref().and_then(|t| t.mesh.as_ref())
    }

    /// A new number of mesh points across and down (the points start again, evenly spread).
    pub fn set_mesh_points(&mut self, cols: usize, rows: usize) {
        if let Some(t) = self.transform.as_mut()
            && t.mesh.is_some()
        {
            let was = t.stage();
            t.mesh = Some(Mesh::new(t.placement.from, cols, rows));
            t.record(was);
            self.show_transform();
        }
    }

    /// The mesh's points on the screen (screen pixels), with its size.
    pub fn transform_mesh_screen(&self) -> Option<(usize, usize, Vec<Vec2>)> {
        let m = self.transform_mesh()?;
        let s = self.to_screen();
        Some((m.cols, m.rows, m.points.iter().map(|p| s.apply(*p)).collect()))
    }

    /// The transform's mode.
    pub fn transform_mode(&self) -> Option<TransformMode> {
        self.transform.as_ref().map(|t| t.mode)
    }

    /// Changes the transform's mode (a free mode takes the box's corners where they are now).
    pub fn set_transform_mode(&mut self, mode: TransformMode) {
        if let Some(t) = self.transform.as_mut() {
            t.mode = mode;
            if mode.free() {
                // the free modes move the picture's own corners (ours: a turned box is dropped)
                t.frame = None;
            }
            if mode.free() && t.placement.quad.is_none() {
                t.placement.quad = Some(t.placement.corners());
            }
        }
    }

    /// The layer shown as the transform stands.
    fn show_transform(&mut self) {
        let Some(t) = &self.transform else { return };
        let pixels = match &t.mesh {
            Some(m) => transform::place_mesh(&t.taken, &t.rest, t.placement.from, m, t.interp),
            None => transform::place(&t.taken, &t.rest, &t.placement, t.interp),
        };
        let id = t.layer;
        if let Some(l) = self.document.layer_mut(id) {
            l.pixels = pixels;
        }
        self.changed();
    }

    /// Changes the transform's placement and settings (`f`), shown at once.
    pub fn transform_set(&mut self, f: impl FnOnce(&mut Placement, &mut Interp, &mut bool)) {
        let Some(t) = self.transform.as_mut() else { return };
        let was = t.stage();
        f(&mut t.placement, &mut t.interp, &mut t.keep_aspect);
        let s = &mut t.placement.scale;
        // never squashed to nothing
        for v in [&mut s.0, &mut s.1] {
            if v.abs() < 0.01 {
                *v = 0.01f32.copysign(*v);
            }
        }
        t.record(was);
        self.show_transform();
    }

    /// Ctrl+Z inside a transform: its last change taken back (measured: a drag of the picture or
    /// of its reference point; with none left the transform stays as it is). False when there was
    /// none.
    pub fn transform_undo(&mut self) -> bool {
        let Some(t) = self.transform.as_mut() else { return false };
        let Some(was) = t.undo.pop() else { return false };
        let now = t.stage();
        t.redo.push(now);
        t.restore(was);
        self.show_transform();
        true
    }

    /// Ctrl+Y inside a transform: the change last taken back put back (measured).
    pub fn transform_redo(&mut self) -> bool {
        let Some(t) = self.transform.as_mut() else { return false };
        let Some(next) = t.redo.pop() else { return false };
        let now = t.stage();
        t.undo.push(now);
        t.restore(next);
        self.show_transform();
        true
    }

    /// Whether a transform under way has a change to take back and one to put back.
    pub(crate) fn transform_steps(&self) -> Option<(bool, bool)> {
        self.transform.as_ref().map(|t| (!t.undo.is_empty(), !t.redo.is_empty()))
    }

    /// Keeps the transform as one undo step.
    pub fn transform_commit(&mut self) -> bool {
        let Some(t) = self.transform.take() else { return false };
        let unchanged = match &t.mesh {
            Some(m) => m.is_identity(t.placement.from),
            None => t.placement.is_identity(),
        };
        if unchanged {
            // nothing changed: the layer as it was
            let was = t.before.document.layer(t.layer).map(|b| b.pixels.clone());
            if let (Some(was), Some(l)) = (was, self.document.layer_mut(t.layer)) {
                l.pixels = was;
            }
            self.changed();
            return false;
        }
        // a selection moves with the pixels it held (its border shows where they went)
        let step = if t.mesh.is_some() { MESH_STEP } else { t.mode.step() };
        self.history.record(t.before, step.to_owned());
        if let Some(sel) = self.selection.take() {
            let blank = Raster::new(self.document.width, self.document.height);
            let held = selection_raster(&sel.selection);
            let moved = match &t.mesh {
                Some(m) => transform::place_mesh(&held, &blank, t.placement.from, m, t.interp),
                None => transform::place(&held, &blank, &t.placement, t.interp),
            };
            let (w, h) = self.canvas_size();
            let cover: Vec<u8> =
                (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| moved.pixel(x, y)[3]).collect();
            self.selection =
                craftstudiopaint_engine::selection::Selection::from_cover(w, h, cover).and_then(super::Selected::new);
        }
        self.edits += 1;
        self.changed();
        true
    }

    /// Puts the layer back as it was.
    pub fn transform_cancel(&mut self) -> bool {
        let Some(t) = self.transform.take() else { return false };
        let id = t.layer;
        if let (Some(was), Some(l)) =
            (t.before.document.layer(id).map(|l| l.pixels.clone()), self.document.layer_mut(id))
        {
            l.pixels = was;
        }
        self.changed();
        true
    }

    /// The box's corners and the turning handle on the screen (screen pixels): top left, top
    /// right, bottom right, bottom left, then the turning handle.
    pub fn transform_frame(&self) -> Option<([Vec2; 4], Vec2)> {
        let t = self.transform.as_ref()?;
        let m = self.to_screen();
        let c = t.corners().map(|p| m.apply(p));
        let top = (c[0] + c[1]) * 0.5;
        let side = c[1] - c[2];
        let len = side.length().max(1e-3);
        let turn = top + side * (TURN_HANDLE * self.viewport().density / len);
        Some((c, turn))
    }

    /// The reference point on the screen (screen pixels): the "+" (the box's middle unless dragged).
    pub fn transform_pivot(&self) -> Option<Vec2> {
        let t = self.transform.as_ref()?;
        Some(self.to_screen().apply(t.pivot_point()))
    }

    /// The Reference point list's choice: which of `REFERENCE_POINTS` the "+" stands on, else
    /// Free position (`REFERENCE_POINTS.len()`); none outside a transform.
    pub fn transform_reference(&self) -> Option<usize> {
        let t = self.transform.as_ref()?;
        let on = |(u, v): &(f32, f32)| (u - t.pivot.0).abs() < 1e-4 && (v - t.pivot.1).abs() < 1e-4;
        Some(REFERENCE_POINTS.iter().position(on).unwrap_or(REFERENCE_POINTS.len()))
    }

    /// The Reference point list chosen: the "+" goes to that point of the box, a change Ctrl+Z
    /// inside the transform takes back like its drag (ours: Free position leaves it where it is).
    pub fn set_transform_reference(&mut self, i: usize) {
        let Some(t) = self.transform.as_mut() else { return };
        let Some(uv) = REFERENCE_POINTS.get(i).copied() else { return };
        if t.pivot != uv {
            let was = t.stage();
            t.pivot = uv;
            t.record(was);
        }
    }

    /// The ring under the box on the screen (screen pixels): as far under the bottom's middle as the
    /// turning handle is over the top's (measured 45 px both); none for the free modes and a mesh.
    pub fn transform_ring(&self) -> Option<Vec2> {
        let t = self.transform.as_ref()?;
        if t.mode.free() || t.mesh.is_some() {
            return None;
        }
        let (c, _) = self.transform_frame()?;
        let bottom = (c[2] + c[3]) * 0.5;
        let side = c[2] - c[1];
        let len = side.length().max(1e-3);
        Some(bottom + side * (TURN_HANDLE * self.viewport().density / len))
    }

    /// A press at screen point `at` while transforming: the reference point, a handle, the turning
    /// handle, inside the box (moves) or outside it (turns).
    pub(super) fn transform_press(&mut self, at: Vec2) {
        let Some((corners, turn)) = self.transform_frame() else { return };
        let Some(p) = self.screen_to_canvas(at) else { return };
        let ring = self.transform_ring();
        let mesh_pts: Option<Vec<(Vec2, Vec2)>> = self.transform_mesh().map(|m| {
            let s = self.to_screen();
            m.points.iter().map(|q| (s.apply(*q), *q)).collect()
        });
        let Some(t) = self.transform.as_mut() else { return };
        t.pressed = Some(t.stage());
        let reach = REACH * self.viewport.density.max(0.1) * 1.5;
        let handle_at = |i: usize| {
            let (sx, sy) = HANDLES.get(i).copied().unwrap_or((0.0, 0.0));
            let [tl, tr, br, bl] = corners;
            let top = tl + (tr - tl) * ((sx + 1.0) / 2.0);
            let bottom = bl + (br - bl) * ((sx + 1.0) / 2.0);
            top + (bottom - top) * ((sy + 1.0) / 2.0)
        };
        let was = t.placement;
        let mode = t.mode;
        let about = t.pivot_point();
        let pivot_screen = self.to_screen().apply(about);
        let Some(t) = self.transform.as_mut() else { return };
        if let Some(pts) = mesh_pts {
            // a mesh: its nearest point within reach, else inside it the whole mesh moves
            let near = pts
                .iter()
                .enumerate()
                .map(|(i, (screen, q))| (i, screen.distance(at), *q))
                .filter(|(_, d, _)| *d <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            t.grab = match near {
                Some((i, _, q)) => Some(Grab::MeshPoint(i, q, p)),
                None if inside(&corners, at) => Some(Grab::MeshAll(p)),
                None => None,
            };
            return;
        }
        let turning = Grab::Turn { start: angle_round(about, p), was, about };
        t.grab = if pivot_screen.distance(at) <= reach {
            // measured: a press on the "+" drags the point alone
            Some(Grab::Pivot { was: about, from: p })
        } else if mode == TransformMode::Rotate || (mode != TransformMode::Scale && turn.distance(at) <= reach) {
            Some(turning)
        } else if ring.is_some_and(|r| r.distance(at) <= reach) {
            // measured: the ring turns the box alone, round its middle
            let c = t.corners();
            let mid = box_point(&c, (0.5, 0.5));
            let was = angle_round(Vec2::ZERO, c[1] - c[0]);
            Some(Grab::Ring { start: angle_round(mid, p), was, mid })
        } else if let Some(i) = (0..8).find(|i| handle_at(*i).distance(at) <= reach) {
            Some(Grab::Handle(i, was, p))
        } else if inside(&corners, at) || mode == TransformMode::Scale {
            Some(Grab::Move { from: p, was })
        } else {
            Some(turning)
        };
    }

    /// A press or a tap at screen point `at` at `time` (seconds) while transforming: true when it is
    /// a double press's second and the preferences finish a transform with one (it is kept, one
    /// undo step).
    pub(crate) fn transform_double_press(&mut self, at: Vec2, time: f64) -> bool {
        let on = self.prefs.double_press_finish;
        let reach = DOUBLE_REACH * self.viewport.density.max(0.1);
        let Some(t) = self.transform.as_mut() else { return false };
        let soon = |when: f64| (0.0..=DOUBLE_PRESS).contains(&(time - when));
        let double = t.last_press.is_some_and(|(when, from)| soon(when) && from.distance(at) <= reach);
        if on && double {
            return self.transform_commit();
        }
        t.last_press = time.is_finite().then_some((time, at));
        false
    }

    /// The pointer moves on to screen point `at` while a transform's press is held.
    pub(super) fn transform_drag(&mut self, at: Vec2) {
        // a press dragged away isn't the first of a double press
        let reach = DOUBLE_REACH * self.viewport.density.max(0.1);
        if let Some(t) = self.transform.as_mut()
            && t.last_press.is_some_and(|(_, from)| from.distance(at) > reach)
        {
            t.last_press = None;
        }
        let Some(p) = self.screen_to_canvas(at) else { return };
        let Some(t) = self.transform.as_mut() else { return };
        let Some(grab) = t.grab else { return };
        let keep = t.keep_aspect;
        let mode = t.mode;
        let alt = self.held.1;
        if let Grab::Pivot { was, from } = grab {
            if let Some(uv) = box_coords(&t.corners(), was + (p - from), t.pivot) {
                t.pivot = uv;
            }
            return;
        }
        if let Grab::Ring { start, was, mid } = grab {
            if let Some(f) = t.fitted(was + angle_round(mid, p) - start) {
                t.frame = Some(f);
            }
            return;
        }
        let about = t.pivot_point();
        // the turned box as the press found it moves, turns and scales with the picture
        let frame = t.pressed.as_ref().and_then(|s| s.frame);
        match grab {
            Grab::MeshPoint(i, was, from) => {
                if let Some(q) = t.mesh.as_mut().and_then(|m| m.points.get_mut(i)) {
                    *q = was + (p - from);
                }
                self.show_transform();
                return;
            }
            Grab::MeshAll(last) => {
                if let Some(m) = t.mesh.as_mut() {
                    for q in &mut m.points {
                        *q = *q + (p - last);
                    }
                }
                t.grab = Some(Grab::MeshAll(p));
                self.show_transform();
                return;
            }
            _ => {}
        }
        let next = match grab {
            Grab::Move { from, was } if frame.is_some() => {
                t.frame = frame.map(|f| f.map(|c| c + (p - from)));
                match was.quad {
                    Some(q) => Placement { quad: Some(q.map(|c| c + (p - from))), ..was },
                    None => Placement { offset: was.offset + (p - from), ..was },
                }
            }
            Grab::Move { from, was } => match was.quad {
                Some(q) => Placement { quad: Some(q.map(|c| c + (p - from))), ..was },
                None => Placement { offset: was.offset + (p - from), ..was },
            },
            Grab::Turn { start, was, about } => {
                // turned about the reference point, by the pointer's angle round it (measured)
                let turn = angle_round(about, p) - start;
                let (sin, cos) = turn.to_radians().sin_cos();
                let round = |v: Vec2| {
                    let d = v - about;
                    about + Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos)
                };
                t.frame = frame.map(|f| f.map(round));
                match was.quad {
                    Some(q) => Placement { quad: Some(q.map(round)), ..was },
                    None => {
                        let c = was.centre();
                        let a = was.angle + turn;
                        Placement {
                            angle: (a + 180.0).rem_euclid(360.0) - 180.0,
                            offset: round(c + was.offset) - c,
                            ..was
                        }
                    }
                }
            }
            Grab::Handle(i, was, _) if frame.is_some() && !mode.free() => {
                // a turned box scales along its own sides: the picture may slant
                let f = frame.unwrap_or_else(|| was.corners());
                match scaled_in_frame(f, was.corners(), i, p, keep, alt.then_some(about)) {
                    Some((f, q)) => {
                        t.frame = Some(f);
                        Placement { quad: Some(q), ..was }
                    }
                    None => was,
                }
            }
            Grab::Handle(i, was, from) => match was.quad {
                Some(q) => Placement { quad: Some(moved_corners(mode, q, i, p - from)), ..was },
                None if alt => scaled_about(was, i, p, keep, about),
                None => scaled_by_handle(was, i, p, keep),
            },
            // taken above
            Grab::MeshPoint(..) | Grab::MeshAll(_) | Grab::Pivot { .. } | Grab::Ring { .. } => return,
        };
        t.placement = next;
        self.show_transform();
    }

    /// The press lets go.
    pub(super) fn transform_release(&mut self) {
        if let Some(t) = self.transform.as_mut() {
            t.grab = None;
            // a drag that moved something is a change Ctrl+Z takes back
            if let Some(was) = t.pressed.take() {
                t.record(was);
            }
        }
    }

    /// Whether a transform's press is held.
    pub(super) fn transform_held(&self) -> bool {
        self.transform.as_ref().is_some_and(|t| t.grab.is_some())
    }
}

/// The corners `q` (top left, top right, bottom right, bottom left) after handle `i` is dragged by
/// `d` in a free mode (measured):
/// - free transform: a corner goes with the pointer; a side handle moves both its corners;
/// - distort: a corner slides along whichever of its sides points most nearly the drag's way;
/// - skew: that whole side slides along itself;
/// - perspective: that side's two corners slide opposite ways;
/// - in distort, skew and perspective a side handle slides its side along itself.
pub(crate) fn moved_corners(mode: TransformMode, q: [Vec2; 4], i: usize, d: Vec2) -> [Vec2; 4] {
    let mut out = q;
    let get = |k: usize| q.get(k % 4).copied().unwrap_or(Vec2::ZERO);
    let unit = |v: Vec2| {
        let l = v.length();
        if l > 1e-6 { v * (1.0 / l) } else { Vec2::ZERO }
    };
    let dot = |a: Vec2, b: Vec2| a.x * b.x + a.y * b.y;
    let mut shift = |k: usize, by: Vec2| {
        if let Some(c) = out.get_mut(k % 4) {
            *c = *c + by;
        }
    };
    if i.is_multiple_of(2) {
        // a corner: 0, 2, 4, 6 are corners 0..3
        let k = i / 2;
        if mode == TransformMode::Free {
            shift(k, d);
            return out;
        }
        // its two sides, to the next corner and to the one before
        let (next, prev) = ((k + 1) % 4, (k + 3) % 4);
        let (u1, u2) = (unit(get(next) - get(k)), unit(get(prev) - get(k)));
        let (t1, t2) = (dot(d, u1), dot(d, u2));
        let (u, t, other) = if t1.abs() >= t2.abs() { (u1, t1, next) } else { (u2, t2, prev) };
        let by = u * t;
        match mode {
            TransformMode::Skew => {
                shift(k, by);
                shift(other, by);
            }
            TransformMode::Perspective => {
                shift(k, by);
                shift(other, by * -1.0);
            }
            _ => shift(k, by),
        }
    } else {
        // a side: 1 top (0, 1), 3 right (1, 2), 5 bottom (2, 3), 7 left (3, 0)
        let a = i / 2;
        let b = (a + 1) % 4;
        let by = if mode == TransformMode::Free {
            d
        } else {
            let u = unit(get(b) - get(a));
            u * dot(d, u)
        };
        shift(a, by);
        shift(b, by);
    }
    out
}

/// The selection as a raster's opacity (to move it as the pixels move).
fn selection_raster(s: &craftstudiopaint_engine::selection::Selection) -> Raster {
    let (w, h) = s.size();
    let mut r = Raster::new(w, h);
    let b = s.bounds();
    for y in b.y0.max(0)..b.y1 {
        for x in b.x0.max(0)..b.x1 {
            let v = s.at(x, y);
            if v > 0 {
                r.set_pixel(x as u32, y as u32, [v, v, v, v]);
            }
        }
    }
    r
}

/// The angle (degrees) of canvas point `p` round the box's middle as placed.
/// The angle (degrees) of `p` round `c`.
fn angle_round(c: Vec2, p: Vec2) -> f32 {
    (p.y - c.y).atan2(p.x - c.x).to_degrees()
}

/// The point at `(u, v)` across and down the box with corners `c` (top left, top right, bottom
/// right, bottom left).
pub(crate) fn box_point(c: &[Vec2; 4], (u, v): (f32, f32)) -> Vec2 {
    let [c0, c1, c2, c3] = *c;
    (c0 * (1.0 - u) + c1 * u) * (1.0 - v) + (c3 * (1.0 - u) + c2 * u) * v
}

/// Where canvas point `p` lies across and down the box with corners `c` (`box_point` undone,
/// starting from `guess`); None for a box squashed flat.
pub(crate) fn box_coords(c: &[Vec2; 4], p: Vec2, guess: (f32, f32)) -> Option<(f32, f32)> {
    let [c0, c1, c2, c3] = *c;
    let (mut u, mut v) = guess;
    for _ in 0..12 {
        let f = box_point(c, (u, v)) - p;
        let du = (c1 - c0) * (1.0 - v) + (c2 - c3) * v;
        let dv = (c3 - c0) * (1.0 - u) + (c2 - c1) * u;
        let det = du.x * dv.y - du.y * dv.x;
        if det.abs() < 1e-6 {
            return None;
        }
        u -= (f.x * dv.y - f.y * dv.x) / det;
        v -= (du.x * f.y - du.y * f.x) / det;
        if f.length() < 1e-4 {
            break;
        }
    }
    (u.is_finite() && v.is_finite()).then_some((u, v))
}

/// Whether `p` lies inside the quadrilateral `c` (in order round).
fn inside(c: &[Vec2; 4], p: Vec2) -> bool {
    let mut sign = 0.0f32;
    for i in 0..4 {
        let (Some(a), Some(b)) = (c.get(i), c.get((i + 1) % 4)) else { return false };
        let cross = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if cross.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    true
}

/// The placement after handle `i` is dragged to canvas point `p` (measured: the opposite side
/// stays put; with the aspect kept a side handle scales both ways, the other way about the
/// middle).
fn scaled_by_handle(was: Placement, i: usize, p: Vec2, keep: bool) -> Placement {
    let (sx, sy) = HANDLES.get(i).copied().unwrap_or((0.0, 0.0));
    let [x0, y0, x1, y1] = was.from;
    let (hw, hh) = (((x1 - x0) / 2.0).max(0.5), ((y1 - y0) / 2.0).max(0.5));
    let (sin, cos) = was.angle.to_radians().sin_cos();
    let centre = was.centre() + was.offset;
    // the pointer in the box's own frame (turned back), from its middle
    let d = p - centre;
    let u = Vec2::new(d.x * cos + d.y * sin, -d.x * sin + d.y * cos);
    // the opposite side stays where it is: the handle's side runs from it to the pointer
    let (ax, ay) = (-sx * hw * was.scale.0, -sy * hh * was.scale.1);
    let mut scale = was.scale;
    if sx != 0.0 {
        scale.0 = (u.x - ax) / (2.0 * sx * hw);
    }
    if sy != 0.0 {
        scale.1 = (u.y - ay) / (2.0 * sy * hh);
    }
    if keep {
        let (rx, ry) = (scale.0 / was.scale.0, scale.1 / was.scale.1);
        let r = match (sx != 0.0, sy != 0.0) {
            (true, false) => rx,
            (false, true) => ry,
            _ if (rx.abs() - 1.0).abs() >= (ry.abs() - 1.0).abs() => rx,
            _ => ry,
        };
        scale = (was.scale.0 * r, was.scale.1 * r);
    }
    // the middle sits half way from the kept side (a side not held stays centred)
    let mid = Vec2::new(
        if sx != 0.0 { ax + sx * hw * scale.0 } else { 0.0 },
        if sy != 0.0 { ay + sy * hh * scale.1 } else { 0.0 },
    );
    let moved = Vec2::new(mid.x * cos - mid.y * sin, mid.x * sin + mid.y * cos);
    Placement { scale, offset: was.offset + moved, ..was }
}

/// The drawn pixels' outline in `r` within `from`: each row's first and last drawn pixel's outer
/// corners (enough for the smallest box at any angle round them).
fn outline(r: &Raster, from: [f32; 4]) -> Vec<Vec2> {
    let [x0, y0, x1, y1] = from.map(|v| v.max(0.0) as u32);
    let mut out = Vec::new();
    for y in y0..y1 {
        let mut drawn = (x0..x1).filter(|x| r.pixel(*x, y)[3] > 0);
        let Some(first) = drawn.next() else { continue };
        let last = drawn.next_back().unwrap_or(first);
        let (fy, a, b) = (y as f32, first as f32, last as f32 + 1.0);
        out.extend([Vec2::new(a, fy), Vec2::new(a, fy + 1.0), Vec2::new(b, fy), Vec2::new(b, fy + 1.0)]);
    }
    out
}

/// The turned box `f` and the picture's corners `q` after handle `i` is dragged to `p`: along the
/// box's own sides, from the opposite side (a side handle with the aspect kept: both ways about
/// the middle) or, with Alt held, about the reference point `about`.
fn scaled_in_frame(
    f: [Vec2; 4],
    q: [Vec2; 4],
    i: usize,
    p: Vec2,
    keep: bool,
    about: Option<Vec2>,
) -> Option<([Vec2; 4], [Vec2; 4])> {
    let (sx, sy) = HANDLES.get(i).copied()?;
    let [c0, c1, _, c3] = f;
    let (w, h) = ((c1 - c0).length(), (c3 - c0).length());
    if w < 0.5 || h < 0.5 {
        return None;
    }
    let (u, v) = ((c1 - c0) * (1.0 / w), (c3 - c0) * (1.0 / h));
    let mid = box_point(&f, (0.5, 0.5));
    let dot = |a: Vec2, b: Vec2| a.x * b.x + a.y * b.y;
    let local = |a: Vec2| (dot(a - mid, u), dot(a - mid, v));
    let (hw, hh) = (w / 2.0, h / 2.0);
    let (px, py) = local(p);
    let (ax, ay) = about.map_or((-sx * hw, -sy * hh), local);
    let ratio = |to: f32, from: f32| if from.abs() > 0.5 { to / from } else { 1.0 };
    let mut rx = if sx != 0.0 { ratio(px - ax, sx * hw - ax) } else { 1.0 };
    let mut ry = if sy != 0.0 { ratio(py - ay, sy * hh - ay) } else { 1.0 };
    if keep {
        let r = match (sx != 0.0, sy != 0.0) {
            (true, false) => rx,
            (false, true) => ry,
            _ if (rx.abs() - 1.0).abs() >= (ry.abs() - 1.0).abs() => rx,
            _ => ry,
        };
        (rx, ry) = (r, r);
    }
    let floor = |r: f32| if r.abs() < 0.01 { 0.01f32.copysign(r) } else { r };
    let (rx, ry) = (floor(rx), floor(ry));
    let apply = |a: Vec2| {
        let (x, y) = local(a);
        mid + u * (ax + (x - ax) * rx) + v * (ay + (y - ay) * ry)
    };
    Some((f.map(apply), q.map(apply)))
}

/// The box scaled by handle `i` dragged to `p` with Alt held: about the reference point `about`
/// (measured: the handle follows the pointer, the point stays, Keep aspect ratio scaling both ways
/// alike).
fn scaled_about(was: Placement, i: usize, p: Vec2, keep: bool, about: Vec2) -> Placement {
    let (sx, sy) = HANDLES.get(i).copied().unwrap_or((0.0, 0.0));
    let [x0, y0, x1, y1] = was.from;
    let (hw, hh) = (((x1 - x0) / 2.0).max(0.5), ((y1 - y0) / 2.0).max(0.5));
    let (sin, cos) = was.angle.to_radians().sin_cos();
    let centre = was.centre() + was.offset;
    // in the box's own frame (turned back), from its middle
    let back = |v: Vec2| Vec2::new(v.x * cos + v.y * sin, -v.x * sin + v.y * cos);
    let (u, q) = (back(p - centre), back(about - centre));
    let handle = Vec2::new(sx * hw * was.scale.0, sy * hh * was.scale.1);
    let ratio = |to: f32, from: f32| if from.abs() > 0.5 { to / from } else { 1.0 };
    let (mut rx, mut ry) = (
        if sx != 0.0 { ratio(u.x - q.x, handle.x - q.x) } else { 1.0 },
        if sy != 0.0 { ratio(u.y - q.y, handle.y - q.y) } else { 1.0 },
    );
    if keep {
        let r = match (sx != 0.0, sy != 0.0) {
            (true, false) => rx,
            (false, true) => ry,
            _ if (rx.abs() - 1.0).abs() >= (ry.abs() - 1.0).abs() => rx,
            _ => ry,
        };
        (rx, ry) = (r, r);
    }
    let floor = |s: f32| if s.abs() < 0.01 { 0.01f32.copysign(s) } else { s };
    let scale = (floor(was.scale.0 * rx), floor(was.scale.1 * ry));
    let (rx, ry) = (scale.0 / was.scale.0, scale.1 / was.scale.1);
    // the middle moves so that the reference point stays
    let mid = Vec2::new(q.x * (1.0 - rx), q.y * (1.0 - ry));
    let moved = Vec2::new(mid.x * cos - mid.y * sin, mid.x * sin + mid.y * cos);
    Placement { scale, offset: was.offset + moved, ..was }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::colour::Rgba;
    use craftstudiopaint_engine::document::Document;

    fn boxed() -> Editor {
        let mut e = Editor::new(Document::new(400, 300, 72));
        e.select_all();
        e.shrink_selection(100.0, false, true);
        e.fill_layer(Rgba::BLACK);
        e.deselect();
        e
    }

    #[test]
    fn handles_scale_from_the_opposite_side_and_the_aspect_is_kept() {
        // a 200 × 100 box from (100, 100)
        let was = Placement::new([100.0, 100.0, 300.0, 200.0]);
        // the right handle 40 px right, the aspect kept: both ways 1.2, the left side put, the
        // height about the middle (measured)
        let p = scaled_by_handle(was, 3, Vec2::new(340.0, 150.0), true);
        assert!((p.scale.0 - 1.2).abs() < 1e-3 && (p.scale.1 - 1.2).abs() < 1e-3, "{p:?}");
        let c = p.corners();
        assert!((c[0].x - 100.0).abs() < 1e-3 && (c[1].x - 340.0).abs() < 1e-3);
        assert!((c[0].y - 90.0).abs() < 1e-3 && (c[3].y - 210.0).abs() < 1e-3, "{c:?}");
        // free: across only
        let q = scaled_by_handle(was, 3, Vec2::new(340.0, 150.0), false);
        assert!((q.scale.0 - 1.2).abs() < 1e-3 && (q.scale.1 - 1.0).abs() < 1e-3);
        // the bottom right corner, free: both, the top left put
        let r = scaled_by_handle(was, 4, Vec2::new(500.0, 300.0), false);
        assert!((r.scale.0 - 2.0).abs() < 1e-3 && (r.scale.1 - 2.0).abs() < 1e-3);
        assert!((r.corners()[0].x - 100.0).abs() < 1e-3 && (r.corners()[0].y - 100.0).abs() < 1e-3);
    }

    #[test]
    fn a_transform_shows_as_it_goes_and_is_one_step_when_kept() {
        let mut e = boxed();
        let id = e.layer();
        let steps = e.history_done();
        assert!(e.transform_begin((false, false)));
        assert!(e.transforming());
        // moved by the numbers: a half turn
        e.transform_set(|p, _, _| p.angle = 180.0);
        e.transform_set(|p, _, _| p.offset = Vec2::new(0.0, 50.0));
        let l = e.document().layer(id).unwrap();
        assert_eq!(l.pixels.painted_bounds(), craftstudiopaint_engine::geom::IRect::new(100, 150, 300, 250));
        assert!(e.transform_commit());
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(STEP));
        // cancelled: back as it was, no step
        assert!(e.transform_begin((true, false)));
        e.transform_cancel();
        assert_eq!(e.history_done(), steps + 1);
        assert!(e.undo());
        assert_eq!(e.document().layer(id).unwrap().pixels.painted_bounds().y0, 100);
        // nothing drawn: nothing to transform
        let mut empty = Editor::new(Document::new(50, 50, 72));
        assert!(!empty.transform_begin((false, false)));
    }

    #[test]
    fn ctrl_z_inside_a_transform_takes_back_its_last_change() {
        use crate::editor::PenState;
        // canvas points, pressed where they show
        let drag = |e: &mut Editor, from: (f32, f32), to: (f32, f32), time: f64| {
            let s = e.to_screen();
            assert!(e.stroke_begin(s.apply(Vec2::new(from.0, from.1)), PenState::new(1.0, time)));
            e.stroke_to(s.apply(Vec2::new(to.0, to.1)), PenState::new(1.0, time + 0.1));
            e.stroke_end();
        };
        let mut e = boxed();
        e.set_viewport(crate::editor::Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        let id = e.layer();
        let top = |e: &Editor| e.document().layer(id).unwrap().pixels.painted_bounds().y0;
        let steps = e.history_done();
        assert!(e.can_undo());
        assert!(e.transform_begin((false, false)));
        // nothing changed yet: nothing to take back, and the transform stays (measured)
        assert!(!e.can_undo() && !e.can_redo());
        assert!(!e.undo() && e.transforming() && top(&e) == 100);
        // two drags inside the box (off the "+"), a press that moved nothing isn't a change
        drag(&mut e, (230.0, 150.0), (230.0, 200.0), 1.0);
        drag(&mut e, (230.0, 200.0), (230.0, 230.0), 2.0);
        drag(&mut e, (230.0, 230.0), (230.0, 230.0), 3.0);
        assert_eq!(top(&e), 180);
        // measured: each Ctrl+Z the last drag back, the transform still under way; none left, it stays
        assert!(e.undo() && e.transforming() && top(&e) == 150);
        assert!(e.undo() && top(&e) == 100);
        assert!(!e.can_undo() && !e.undo() && e.transforming() && top(&e) == 100);
        assert_eq!(e.history_done(), steps);
        // measured: Ctrl+Y puts the drag back; a new change drops what could still be put back
        assert!(e.can_redo() && e.redo() && top(&e) == 150);
        e.transform_set(|p, _, _| p.offset = p.offset + Vec2::new(0.0, 10.0));
        assert!(!e.can_redo() && !e.redo() && top(&e) == 160);
        assert!(e.undo() && top(&e) == 150);
        // measured: kept, the whole transform one step, taken back and put back as one
        assert!(e.transform_commit());
        assert_eq!(e.history_done(), steps + 1);
        assert!(e.undo() && !e.transforming() && top(&e) == 100);
        assert!(e.redo() && top(&e) == 150);
        // a mesh's drags alike
        assert!(e.transform_begin_mesh());
        let was = e.transform_mesh().cloned();
        e.set_mesh_points(5, 5);
        assert!(e.undo() && e.transform_mesh().cloned() == was);
    }

    #[test]
    fn the_reference_point_list_puts_the_plus_on_the_box_and_shows_where_it_stands() {
        use crate::editor::PenState;
        use crate::panels::{Control, property_rows, set_property, transform_item::REFERENCE};
        let mut e = boxed();
        e.set_viewport(crate::editor::Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        let at =
            |e: &Editor, x: f32, y: f32| e.transform_pivot().unwrap().distance(e.to_screen().apply(Vec2::new(x, y)));
        let shown = |e: &Editor| {
            property_rows(e).into_iter().find(|r| r.item == REFERENCE).map(|r| match r.control {
                Control::Choice { options, selected } => (options.len(), selected),
                _ => (0, u32::MAX),
            })
        };
        assert_eq!(e.transform_reference(), None);
        assert!(e.transform_begin((false, false)));
        // measured: Center at first, ten points in the list
        assert_eq!((e.transform_reference(), shown(&e)), (Some(0), Some((10, 0))));
        // the box 100..300 x 100..200: Top left on its corner, Bottom on its bottom's middle
        assert!(set_property(&mut e, REFERENCE, 1.0));
        assert!(at(&e, 100.0, 100.0) < 0.01 && shown(&e) == Some((10, 1)));
        e.set_transform_reference(8);
        assert!(at(&e, 200.0, 200.0) < 0.01);
        // Free position leaves it; Ctrl+Z inside the transform takes the choice back
        e.set_transform_reference(9);
        assert_eq!(e.transform_reference(), Some(8));
        assert!(e.undo() && at(&e, 100.0, 100.0) < 0.01);
        // the "+" dragged off the nine points: Free position
        let s = e.to_screen();
        assert!(e.stroke_begin(s.apply(Vec2::new(100.0, 100.0)), PenState::new(1.0, 1.0)));
        e.stroke_to(s.apply(Vec2::new(130.0, 120.0)), PenState::new(1.0, 1.1));
        e.stroke_end();
        assert_eq!((e.transform_reference(), shown(&e)), (Some(9), Some((10, 9))));
    }

    #[test]
    fn the_reference_point_drags_alone_and_turning_and_alt_scaling_go_about_it() {
        use crate::editor::PenState;
        let drag = |e: &mut Editor, from: (f32, f32), to: (f32, f32), time: f64| {
            let s = e.to_screen();
            assert!(e.stroke_begin(s.apply(Vec2::new(from.0, from.1)), PenState::new(1.0, time)));
            e.stroke_to(s.apply(Vec2::new(to.0, to.1)), PenState::new(1.0, time + 0.1));
            e.stroke_end();
        };
        let mut e = boxed();
        e.set_viewport(crate::editor::Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        let id = e.layer();
        let bounds = |e: &Editor| {
            let b = e.document().layer(id).unwrap().pixels.painted_bounds();
            [b.x0, b.y0, b.x1, b.y1].map(|v| v as i64)
        };
        // within the interpolation's soft edge
        let near = |a: [i64; 4], b: [i64; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 3);
        let at =
            |e: &Editor, x: f32, y: f32| e.transform_pivot().unwrap().distance(e.to_screen().apply(Vec2::new(x, y)));
        assert!(e.transform_begin((false, false)));
        let was = bounds(&e);
        // the "+" at the box's middle; measured: a press on it drags the point alone, a change
        assert!(at(&e, 200.0, 150.0) < 0.01);
        drag(&mut e, (200.0, 150.0), (100.0, 100.0), 1.0);
        assert!(at(&e, 100.0, 100.0) < 0.01 && bounds(&e) == was);
        assert!(e.undo() && at(&e, 200.0, 150.0) < 0.01);
        assert!(e.redo() && at(&e, 100.0, 100.0) < 0.01);
        // measured: dragged outside the box it turns about the point, by the pointer's angle round
        // it: a quarter turn about the box's top left
        drag(&mut e, (350.0, 100.0), (100.0, 350.0), 2.0);
        assert!(near(bounds(&e), [0, 100, 100, 300]), "{:?}", bounds(&e));
        assert!(at(&e, 100.0, 100.0) < 0.01);
        assert!(e.undo() && bounds(&e) == was);
        // the turning handle alike: a half turn about the point
        let handle = e.transform_frame().unwrap().1;
        let handle = e.screen_to_canvas(handle).unwrap();
        drag(&mut e, (handle.x, handle.y), (200.0 - handle.x, 200.0 - handle.y), 3.0);
        assert!(near(bounds(&e), [0, 0, 100, 100]), "{:?}", bounds(&e));
        assert!(e.undo());
        // the right handle: plain, the left side stays and the height grows about the middle;
        // measured: with Alt held, about the point
        drag(&mut e, (300.0, 150.0), (400.0, 150.0), 4.0);
        assert!(near(bounds(&e), [100, 75, 400, 225]), "{:?}", bounds(&e));
        assert!(e.undo());
        e.set_held(false, true);
        drag(&mut e, (300.0, 150.0), (400.0, 150.0), 5.0);
        e.set_held(false, false);
        assert!(near(bounds(&e), [100, 100, 400, 250]), "{:?}", bounds(&e));
        assert!(at(&e, 100.0, 100.0) < 0.01);
        // the point goes with the box when the picture moves (ours)
        assert!(e.undo());
        drag(&mut e, (250.0, 180.0), (260.0, 190.0), 6.0);
        assert!(at(&e, 110.0, 110.0) < 0.01);
    }

    #[test]
    fn the_ring_turns_the_box_alone_and_a_turned_box_scales_along_its_sides() {
        use crate::editor::PenState;
        let drag = |e: &mut Editor, from: Vec2, to: Vec2, time: f64| {
            let s = e.to_screen();
            assert!(e.stroke_begin(s.apply(from), PenState::new(1.0, time)));
            e.stroke_to(s.apply(to), PenState::new(1.0, time + 0.1));
            e.stroke_end();
        };
        let mut e = boxed();
        e.set_viewport(crate::editor::Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        let id = e.layer();
        let pixels = |e: &Editor| e.document().layer(id).unwrap().pixels.painted_bounds();
        let canvas = |e: &Editor, p: Vec2| e.screen_to_canvas(p).unwrap();
        let sides = |e: &Editor| {
            let c = e.transform_frame().unwrap().0.map(|p| canvas(e, p));
            ((c[1] - c[0]).length(), (c[3] - c[0]).length(), c)
        };
        assert!(e.transform_begin((false, false)));
        let was = pixels(&e);
        // measured: under the bottom's middle as far as the turning handle is over the top's
        let ring = canvas(&e, e.transform_ring().unwrap());
        assert!((ring.x - 200.0).abs() < 0.01 && ring.y > 200.0);
        // dragged an eighth of a turn round the box's middle: the box turns, the picture stays
        // (measured); the smallest box at that angle round the 200 x 100 drawing is
        // (200 + 100) / sqrt 2 each way
        let mid = Vec2::new(200.0, 150.0);
        let r = ring - mid;
        let (sn, cs) = (-45f32).to_radians().sin_cos();
        drag(&mut e, ring, mid + Vec2::new(r.x * cs - r.y * sn, r.x * sn + r.y * cs), 1.0);
        assert_eq!(pixels(&e), was);
        let (w, h, c) = sides(&e);
        assert!((w - 212.13).abs() < 1.5 && (h - 212.13).abs() < 1.5, "{w} {h}");
        assert!(c[1].y < c[0].y && c[1].x > c[0].x);
        // measured: a change Ctrl+Z takes back and Ctrl+Y puts back
        assert!(e.undo() && (sides(&e).0 - 200.0).abs() < 0.01);
        assert!(e.redo() && (sides(&e).0 - w).abs() < 0.01);
        // the turned box's right handle dragged out half its width: box and picture 1.5 times
        // along its sides, from its left side (the aspect kept)
        let right = (c[1] + c[2]) * 0.5;
        let out = (c[1] - c[0]) * 0.5;
        drag(&mut e, right, right + out, 2.0);
        let (w2, h2, _) = sides(&e);
        assert!((w2 - 1.5 * w).abs() < 1.5 && (h2 - 1.5 * h).abs() < 1.5, "{w2} {h2}");
        let q = e.transform_state().unwrap().0.quad.unwrap();
        assert!(((q[1] - q[0]).length() - 300.0).abs() < 1.0 && ((q[3] - q[0]).length() - 150.0).abs() < 1.0);
        // the aspect not kept: only across the turned box, so the picture slants
        assert!(e.undo());
        e.transform_set(|_, _, keep| *keep = false);
        drag(&mut e, right, right + out, 3.0);
        let (w3, h3, _) = sides(&e);
        assert!((w3 - 1.5 * w).abs() < 1.5 && (h3 - h).abs() < 1.5, "{w3} {h3}");
        let q = e.transform_state().unwrap().0.quad.unwrap();
        let (a, b) = (q[1] - q[0], q[3] - q[0]);
        assert!((a.x * b.x + a.y * b.y).abs() / (a.length() * b.length()) > 0.1);
        // the free modes move the picture's own corners: the turned box is dropped (ours)
        e.set_transform_mode(TransformMode::Free);
        assert!(e.transform_ring().is_none());
        let (_, _, c) = sides(&e);
        assert!(c.iter().zip(q).all(|(p, q)| p.distance(q) < 0.05));
    }

    #[test]
    fn a_box_point_is_found_again_from_where_it_lies() {
        let c = [Vec2::new(10.0, 20.0), Vec2::new(210.0, 40.0), Vec2::new(190.0, 160.0), Vec2::new(0.0, 120.0)];
        for uv in [(0.5, 0.5), (0.0, 0.0), (1.0, 1.0), (0.2, 0.9), (-0.5, 1.5)] {
            let p = box_point(&c, uv);
            let back = box_coords(&c, p, (0.5, 0.5)).unwrap();
            assert!((back.0 - uv.0).abs() < 1e-3 && (back.1 - uv.1).abs() < 1e-3, "{uv:?} {back:?}");
        }
        assert_eq!(box_coords(&[Vec2::ZERO; 4], Vec2::new(1.0, 1.0), (0.5, 0.5)), None);
    }

    #[test]
    fn a_double_press_finishes_a_transform_when_the_preferences_ask() {
        use crate::editor::PenState;
        let press = |e: &mut Editor, x: f32, time: f64| {
            let on = e.stroke_begin(Vec2::new(x, 150.0), PenState::new(1.0, time));
            e.stroke_end();
            on
        };
        let mut e = boxed();
        let steps = e.history_done();
        // off (the default): a double press is two presses
        assert!(e.transform_begin((false, false)));
        e.transform_set(|p, _, _| p.offset = Vec2::new(0.0, 50.0));
        assert!(press(&mut e, 200.0, 1.0) && press(&mut e, 200.0, 1.2));
        assert!(e.transforming());
        // on: too slow, or too far apart, is no double press
        e.set_prefs(crate::prefs::Prefs { double_press_finish: true, ..e.prefs().clone() });
        assert!(press(&mut e, 200.0, 2.0) && press(&mut e, 200.0, 2.6));
        assert!(press(&mut e, 260.0, 2.8));
        assert!(e.transforming());
        // a press dragged away and back isn't the first of one
        assert!(e.stroke_begin(Vec2::new(200.0, 150.0), PenState::new(1.0, 3.0)));
        e.stroke_to(Vec2::new(240.0, 150.0), PenState::new(1.0, 3.1));
        e.stroke_to(Vec2::new(200.0, 150.0), PenState::new(1.0, 3.2));
        e.stroke_end();
        assert!(press(&mut e, 200.0, 3.3));
        assert!(e.transforming());
        // a double press: kept, one step, and the second press draws nothing
        assert!(!press(&mut e, 205.0, 3.6));
        assert!(!e.transforming());
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.document().layer(e.layer()).unwrap().pixels.painted_bounds().y0, 150);
    }

    #[test]
    fn the_free_modes_move_the_corners_as_measured() {
        let q = [Vec2::new(0.0, 0.0), Vec2::new(370.0, 0.0), Vec2::new(370.0, 310.0), Vec2::new(0.0, 310.0)];
        let near = |a: Vec2, b: Vec2| a.distance(b) < 1e-3;
        // free transform: a corner goes with the pointer, a side carries both its corners
        let f = moved_corners(TransformMode::Free, q, 0, Vec2::new(86.0, 56.0));
        assert!(near(f[0], Vec2::new(86.0, 56.0)) && near(f[1], q[1]));
        let f = moved_corners(TransformMode::Free, q, 3, Vec2::new(56.0, 42.0));
        assert!(near(f[1], Vec2::new(426.0, 42.0)) && near(f[2], Vec2::new(426.0, 352.0)));
        // distort: the corner slides along the side nearest the drag's way, alone
        let d = moved_corners(TransformMode::Distort, q, 0, Vec2::new(86.0, 56.0));
        assert!(near(d[0], Vec2::new(86.0, 0.0)) && near(d[1], q[1]));
        let d = moved_corners(TransformMode::Distort, q, 4, Vec2::new(20.0, 60.0));
        assert!(near(d[2], Vec2::new(370.0, 370.0)));
        // a side slides along itself in distort, skew and perspective
        for m in [TransformMode::Distort, TransformMode::Skew, TransformMode::Perspective] {
            let d = moved_corners(m, q, 3, Vec2::new(56.0, 42.0));
            assert!(near(d[1], Vec2::new(370.0, 42.0)) && near(d[2], Vec2::new(370.0, 352.0)), "{m:?}");
        }
        // skew: the corner's side slides whole; perspective: its corners go opposite ways
        let s = moved_corners(TransformMode::Skew, q, 0, Vec2::new(86.0, 56.0));
        assert!(near(s[0], Vec2::new(86.0, 0.0)) && near(s[1], Vec2::new(456.0, 0.0)));
        let p = moved_corners(TransformMode::Perspective, q, 0, Vec2::new(86.0, 56.0));
        assert!(near(p[0], Vec2::new(86.0, 0.0)) && near(p[1], Vec2::new(284.0, 0.0)));
    }

    #[test]
    fn a_free_transform_is_kept_as_its_own_step() {
        let mut e = boxed();
        assert!(e.transform_begin((false, false)));
        e.set_transform_mode(TransformMode::Free);
        let q = e.transform_state().unwrap().0.quad.unwrap();
        e.transform_set(|p, _, _| {
            if let Some(c) = p.quad.as_mut() {
                c[0] = c[0] + Vec2::new(10.0, 8.0);
            }
        });
        assert!(e.transform_state().unwrap().0.quad.unwrap()[0].distance(q[0] + Vec2::new(10.0, 8.0)) < 1e-3);
        assert!(e.transform_commit());
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Free Transform"));
    }

    #[test]
    fn a_mesh_transformation_bends_the_drawing_and_is_its_own_step() {
        let mut e = boxed();
        assert!(e.transform_begin_mesh());
        let m = e.transform_mesh().unwrap();
        assert_eq!((m.cols, m.rows), (4, 4));
        // nothing moved: kept, it makes no step
        e.set_mesh_points(5, 3);
        assert_eq!(e.transform_mesh().map(|m| (m.cols, m.rows)), Some((5, 3)));
        if let Some(m) = e.transform.as_mut().and_then(|t| t.mesh.as_mut()) {
            for q in &mut m.points {
                *q = *q + Vec2::new(30.0, 0.0);
            }
        }
        e.show_transform();
        assert!(e.transform_commit());
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(MESH_STEP));
        // the drawing moved right with the mesh
        let px = &e.document().layer(e.layer()).unwrap().pixels;
        assert_eq!(px.pixel(110, 150)[3], 0);
        assert_eq!(px.pixel(320, 150)[3], 255);
    }
}
