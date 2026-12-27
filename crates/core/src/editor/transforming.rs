//! Edit › Transform › Scale/Rotate (and the flips, and the selection launcher's scale/rotate):
//! the chosen layers' drawings, a chosen folder's (or the selected part of them), in one box with handles, scaled, turned
//! and moved by dragging them or by the tool settings' numbers, shown as it goes, kept as one
//! undo step (Enter or ✓) or put back (Esc or ✕), as measured. The free modes move the box's
//! corners one by one (measured): free transform anywhere, distort along a side, skew a whole side
//! along itself, perspective a side's two corners opposite ways.

use craftstudiopaint_engine::carry::{Linear, carry};
use craftstudiopaint_engine::compose::compose_layers;
use craftstudiopaint_engine::document::{Document, Layer, LayerId, LayerKind, shown_part};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::puppet::{self, PuppetMesh};
use craftstudiopaint_engine::raster::{Raster, TILE_BYTES};
use craftstudiopaint_engine::transform::{self, Interp, Mesh, Placement};

use super::acting::{Act, Target};
use super::previewing::Seen;
use super::snapping;
use super::standing::{Stand, past_edges};
use super::{Editor, Snapshot};
use crate::ui::export_watermark;

/// The undo step's name (measured).
pub const STEP: &str = "Scale/Rotate";
pub const MESH_STEP: &str = "Mesh Transformation";
pub const PUPPET_STEP: &str = "Puppet warp";
/// What a press on a pin does (Click pin, in the row's order).
pub const PUPPET_CLICKS: [&str; 2] = ["Select pin", "Delete pin"];
/// Puppet warp's expansion at first and its most (px; ours).
pub const PUPPET_EXPAND: f32 = 10.0;
pub const PUPPET_EXPAND_MOST: f32 = 200.0;
/// The rigid fit's rounds while a pin is dragged and when it lets go (ours).
const PUPPET_ROUNDS: (usize, usize) = (30, 200);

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

/// How far (screen pixels at 150 %: about 12) a press may land from the reference point, the ring,
/// a mesh's or a pin's point and still take it; how far above the box's top the turning handle
/// sits (measured 45 px).
const REACH: f32 = 9.0;
/// How far round the frame's drawn parts (units) the hit test looks at all; a press farther off is
/// off the frame at once (read: the area last drawn, widened 30 each way).
const DRAWN_REACH: f32 = 30.0;
/// The canvas's handle (0 top left, then clockwise) of each of the shared frame test's: its
/// corners (top left, top right, bottom right, bottom left), then its sides (top, right, bottom,
/// left).
const FRAME_HANDLES: [usize; 8] = [0, 2, 4, 6, 1, 3, 5, 7];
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
    /// Inside the box, on a side or (with Alt) off it: moves it, by whole canvas pixels when
    /// `whole` (pressed inside or on a side without Alt: read).
    Move { from: Vec2, was: Placement, whole: bool },
    /// The reference point (the "+"): moves it alone (where it was, where it was pressed; canvas).
    Pivot { was: Vec2, from: Vec2 },
    /// The ring under the box: turns the box alone round its middle `mid` (canvas), pressed
    /// `start` degrees round it, the box then at `was` degrees.
    Ring { start: f32, was: f32, mid: Vec2 },
    /// A mesh's chosen points, moved together from where they were at the press (`mesh_was`),
    /// pressed at this canvas point.
    MeshPoints(Vec2),
    /// Inside a mesh, off its points: the whole mesh moves (from where the pointer last was).
    MeshAll(Vec2),
    /// Drag segment: the cell between four grid points (its top left point's column and row)
    /// moves, pressed at this canvas point.
    MeshCell(usize, usize, Vec2),
    /// Select grid points: a rectangle dragged from this screen point.
    MeshRect(Vec2),
    /// Puppet warp's chosen pins, moved together from where they were at the press (`mesh_was`),
    /// pressed at this canvas point.
    PuppetPins(Vec2),
    /// The one chosen pin's turning knob: pin `k` turned by the pointer's angle round it (screen
    /// degrees) from `start`, its turn then `was`.
    PinTurn { k: usize, start: f32, was: f32 },
    /// A mesh's turning handle: its points (where they were at the press, `mesh_was`) turned about
    /// the reference point `about` (canvas) by the pointer's angle round it from `start`, the mesh
    /// then turned `was` degrees.
    MeshTurn { start: f32, was: f32, about: Vec2 },
}

/// A Puppet warp pin: the mesh point it holds, where it takes it, whether it is chosen, its turn
/// (degrees, clockwise on the screen) and whether that turn is corrected as the mesh moves (found
/// by the fit) or held, and its place in the drawing order (lower over higher).
#[derive(Clone, Debug, PartialEq)]
struct PinAt {
    point: usize,
    to: Vec2,
    chosen: bool,
    angle: f32,
    auto: bool,
    depth: i32,
}

/// Puppet warp under way: its mesh, its points' places now, the pins; the density (0 Low, 1
/// Standard, 2 High), the expansion (px), the mesh shown, a press on a pin deleting it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Puppet {
    mesh: PuppetMesh,
    now: Vec<Vec2>,
    pins: Vec<PinAt>,
    density: usize,
    expand: f32,
    show: bool,
    delete: bool,
}

impl Puppet {
    /// The pins held, the mesh bent to them in `rounds` rounds; the pins whose turn is corrected
    /// take the turn the mesh has at them.
    fn solve(&mut self, rounds: usize) {
        let pins: Vec<puppet::Pin> = self
            .pins
            .iter()
            .map(|p| puppet::Pin { point: p.point, to: p.to, turn: (!p.auto).then_some(p.angle) })
            .collect();
        self.now = self.mesh.solve(&pins, &self.now, rounds);
        for p in &mut self.pins {
            if p.auto {
                p.angle = self.mesh.turn_at(&self.now, p.point);
            }
        }
    }

    /// The triangles' drawing order: each pin's area in the pins' order.
    fn order(&self) -> Vec<usize> {
        let pins: Vec<(Vec2, i32)> =
            self.pins.iter().map(|p| (self.mesh.rest.get(p.point).copied().unwrap_or(Vec2::ZERO), p.depth)).collect();
        self.mesh.draw_order(&pins)
    }

    /// Pins `hit` chosen by selection mode `mode` (as `pick_points`).
    fn pick(&mut self, hit: &[usize], mode: u8) {
        let mut chosen: Vec<bool> = self.pins.iter().map(|p| p.chosen).collect();
        pick_points(&mut chosen, hit, mode);
        for (p, c) in self.pins.iter_mut().zip(chosen) {
            p.chosen = c;
        }
    }

    /// The one chosen pin, when exactly one is.
    fn only_chosen(&self) -> Option<usize> {
        let mut chosen = self.pins.iter().enumerate().filter(|(_, p)| p.chosen).map(|(k, _)| k);
        match (chosen.next(), chosen.next()) {
            (Some(k), None) => Some(k),
            _ => None,
        }
    }
}

/// How far (interface units) the turning knob of the one chosen pin sits from it (ours).
pub const PIN_KNOB: f32 = 26.0;

/// How a tap or a dragged rectangle chooses grid points (in the rows' order): a new choice, added
/// to it, taken from it, turned over.
pub const MESH_PICKS: [&str; 4] = ["New selection", "Add to selection", "Remove from selection", "Toggle selection"];
/// What a drag inside a mesh off its points does (in the row's order).
pub const MESH_DRAGS: [&str; 3] = ["Drag entire area", "Drag segment", "Select grid points"];
/// What a press where a pin can't be added says (ours, in our words): a finer mesh may help,
/// except at the finest.
pub const PIN_THERE: &str = "There is already a pin here. Delete it, or change the mesh density to add one.";
pub const PIN_THERE_FINEST: &str = "There is already a pin here. Delete it to add one in its place.";

/// A transform under way.
pub(crate) struct Transforming {
    before: Snapshot,
    /// The pictures it places, all by the one placement.
    parts: Vec<Part>,
    /// What the canvas shows in the document's place while several big layers go along.
    stand: Option<Stand>,
    /// The view a placed picture among them was last drawn for.
    drafted: Option<Seen>,
    /// All the parts' drawn pixels in one picture (Puppet warp's mesh covers it).
    shape: Option<Raster>,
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
    /// The mesh's chosen grid points (one each), and where its points were at the press.
    mesh_sel: Vec<bool>,
    mesh_was: Vec<Vec2>,
    /// Select grid points' rectangle being dragged (screen points: where it started, where it is).
    mesh_rect: Option<(Vec2, Vec2)>,
    /// Puppet warp (none for the other transforms).
    puppet: Option<Puppet>,
    /// Keep original image: the drawing also stays where it was, under the transformed one.
    keep_original: bool,
    /// How far (degrees, 0 to 360) a mesh has been turned by its handle since its points were set.
    mesh_angle: f32,
    /// Something to tell the user about the last press (shown once, then gone).
    notice: Option<String>,
    /// The lines the box or handle being dragged has snapped to (canvas pixels).
    guides: Vec<snapping::Guide>,
    /// While a turn has snapped to a parallel ruler: the point turned about and the ruler's angle
    /// (canvas pixels, degrees).
    angle_guide: Option<(Vec2, f32)>,
    /// What the drag under way snaps to, gathered at its first move (read: gathered again only
    /// when the view changes).
    snap_cache: Option<snapping::Targets>,
    /// Where and when the press being held went down (screen point, seconds), and whether a press
    /// inside has begun its move (it waits until the pointer has gone far enough or been held
    /// long enough).
    held_from: Option<(Vec2, f64)>,
    moving: bool,
}

/// One picture a transform places.
struct Part {
    layer: LayerId,
    what: What,
    /// What is taken along, and what stays under it.
    taken: Raster,
    rest: Raster,
}

/// What a part is of its layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    /// Its painted pixels.
    Painted,
    /// The picture of what it keeps (lines, a text, a balloon, a placed picture, frames), which goes along
    /// itself when the transform is kept.
    Drawn,
    /// A gradient's ends: no picture.
    Gradient,
    /// Its mask; `shown`: kept as what it shows instead of what it hides, so that what comes in from past
    /// the canvas is hidden as the mask's surroundings are.
    Mask { shown: bool },
}

/// How much a mask shows of each pixel from how much it hides, or the other way round.
fn turned_over(mask: &Raster) -> Raster {
    Raster::by_tile(mask.width(), mask.height(), |tx, ty| {
        let was = mask.tile(tx, ty).map(|t| t.px.read());
        let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
        for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            p[3] = 255 - was.as_ref().and_then(|w| w.get(i * 4 + 3)).copied().unwrap_or(0);
        }
        px.iter().any(|v| *v != 0).then_some(px)
    })
}

/// `p` for the box `from` instead of its own: every point still goes where it did. None when a corner of
/// it would go past the horizon.
fn over(p: &Placement, from: [f32; 4]) -> Option<Placement> {
    let mut out = Placement { from, ..*p };
    if p.quad.is_some() {
        let h = p.projective()?;
        let [a, b, c, d] = out.box_corners().map(|q| h.apply(q));
        let quad = [a?, b?, c?, d?];
        out.quad = Some(quad);
        // (folded over where the box itself isn't)
        let way = |q: &[Vec2; 4]| (q[1] - q[0]).cross(q[2] - q[0]).signum();
        let near = quad.iter().all(|q| q.is_finite() && q.x.abs() < 1e6 && q.y.abs() < 1e6);
        return (near && Some(way(&quad)) == p.quad.as_ref().map(way)).then_some(out);
    }
    let c = out.centre();
    out.offset = p.map().apply(c) - c;
    Some(out)
}

/// Where a transform stood: its placement, its mesh and its reference point.
#[derive(Clone, PartialEq)]
struct Stage {
    placement: Placement,
    mesh: Option<Mesh>,
    pivot: (f32, f32),
    frame: Option<[Vec2; 4]>,
    mesh_sel: Vec<bool>,
    puppet: Option<Puppet>,
    keep_original: bool,
    mesh_angle: f32,
}

impl Transforming {
    /// `taken` where the transform stands, laid over `under`; `whole`: with what lands off the canvas. A
    /// mask is placed whole, not only what of it lies in the box.
    fn placed(&self, taken: &Raster, under: &Raster, mask: bool, whole: bool) -> Raster {
        match (&self.puppet, &self.mesh) {
            (Some(pp), _) => puppet::place_puppet_in(taken, under, &pp.mesh, &pp.now, &pp.order(), whole),
            (None, Some(m)) => transform::place_mesh_in(taken, under, self.placement.from, m, self.interp, whole),
            (None, None) => {
                let canvas = [0.0, 0.0, taken.width() as f32, taken.height() as f32];
                let p = mask.then(|| over(&self.placement, canvas)).flatten().unwrap_or(self.placement);
                transform::place_in(taken, under, &p, self.interp, whole)
            }
        }
    }

    /// Where the transform takes canvas point `p`.
    fn takes(&self, p: Vec2) -> Vec2 {
        let Some(m) = &self.mesh else {
            return self.placement.projective().and_then(|h| h.apply(p)).unwrap_or(p);
        };
        let [x0, y0, x1, y1] = self.placement.from;
        let (w, h) = ((x1 - x0).max(1e-3), (y1 - y0).max(1e-3));
        let (u, v) = ((p.x - x0) / w, (p.y - y0) / h);
        let (iu, iv) = (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
        // (past the mesh's edge as the box as a whole goes)
        let by = self.linear();
        m.map(iu, iv) + by.right * ((u - iu) * w) + by.down * ((v - iv) * h)
    }

    /// What it does to sizes and turns.
    fn linear(&self) -> Linear {
        let to = if self.mesh.is_some() { self.corners() } else { self.placement.corners() };
        Linear::of(self.placement.from, to)
    }

    /// Part `p` laid on its layer of `doc` as the transform stands, for the screen that shows `seen`; none:
    /// for good, what a layer keeps carried along and its picture drawn from that.
    fn lay(&self, p: &Part, doc: &mut Document, seen: Option<Seen>) {
        let kept = seen.is_none();
        let Some(was) = self.before.document.layer(p.layer) else { return };
        let dpi = doc.dpi;
        let frame = was.frame.is_some();
        match p.what {
            What::Gradient => {
                if let Some(l) = doc.layer_mut(p.layer) {
                    l.gradient.clone_from(&was.gradient);
                    carry(l, &|q| self.takes(q), self.linear(), dpi);
                }
            }
            What::Drawn if kept => {
                let Some(l) = doc.layer_mut(p.layer) else { return };
                let mut own = Layer { children: std::mem::take(&mut l.children), ..was.clone() };
                own.mask.clone_from(&l.mask);
                carry(&mut own, &|q| self.takes(q), self.linear(), dpi);
                if self.keep_original {
                    // (GUESS: a text, a placed picture, frames and focus lines are one of a kind: they go along)
                    own.strokes.splice(0..0, was.strokes.iter().cloned());
                    own.balloons.splice(0..0, was.balloons.iter().cloned());
                }
                *l = own;
                if frame { doc.refresh_frame(p.layer) } else { doc.redraw(p.layer) }
            }
            // (drawn again from its frames)
            What::Mask { .. } if kept && frame => {}
            What::Mask { shown } => {
                let under = if self.keep_original { &p.taken } else { &p.rest };
                let now = self.placed(&p.taken, under, true, false);
                if let Some(m) = doc.layer_mut(p.layer).and_then(|l| l.mask.as_mut()) {
                    m.hidden = if shown { turned_over(&now) } else { now };
                }
            }
            What::Painted | What::Drawn => {
                // (what of a placed picture lies past the canvas's edge comes in: a draft of it)
                if let Some(seen) = seen.filter(|_| past_edges(was))
                    && let Some(l) = doc.layer_mut(p.layer)
                {
                    let mut own = was.clone();
                    carry(&mut own, &|q| self.takes(q), self.linear(), dpi);
                    if let Some(m) = &own.material {
                        l.pixels = m.draft(&l.pixels, seen.area, seen.shrink);
                    }
                    return;
                }
                // Keep original image: laid over the layer as it was, not over what the drawing left (what
                // is one of a kind goes along instead)
                let doubles = p.what == What::Painted || !was.strokes.is_empty() || !was.balloons.is_empty();
                let under = if self.keep_original && doubles { &was.pixels } else { &p.rest };
                let now = self.placed(&p.taken, under, false, kept);
                if let Some(l) = doc.layer_mut(p.layer) {
                    l.pixels = now;
                }
            }
        }
    }

    /// The layers of `doc` it worked on as they were before.
    fn put_back(&self, doc: &mut Document) {
        for p in &self.parts {
            let (Some(was), Some(l)) = (self.before.document.layer(p.layer), doc.layer_mut(p.layer)) else { continue };
            match p.what {
                What::Painted | What::Drawn => l.pixels = was.pixels.clone(),
                What::Gradient => l.gradient.clone_from(&was.gradient),
                What::Mask { .. } => l.mask.clone_from(&was.mask),
            }
        }
    }

    /// What the canvas shows in the document's place, while anything does.
    pub(super) fn shown(&self) -> Option<&Document> {
        self.stand.as_ref().filter(|_| !self.keep_original).map(Stand::shown)
    }

    /// The layers it works on.
    fn layers(&self) -> Vec<LayerId> {
        self.parts.iter().map(|p| p.layer).collect()
    }

    fn stage(&self) -> Stage {
        Stage {
            placement: self.placement,
            mesh: self.mesh.clone(),
            pivot: self.pivot,
            frame: self.frame,
            mesh_sel: self.mesh_sel.clone(),
            puppet: self.puppet.clone(),
            keep_original: self.keep_original,
            mesh_angle: self.mesh_angle,
        }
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

    /// The box the reference point is placed on: the transform's box, or for a mesh the
    /// upright box round its points (ours).
    fn pivot_box(&self) -> [Vec2; 4] {
        match &self.mesh {
            Some(m) => {
                let (mut lo, mut hi) = (Vec2::new(f32::MAX, f32::MAX), Vec2::new(f32::MIN, f32::MIN));
                for q in &m.points {
                    lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
                    hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
                }
                [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)]
            }
            None => self.corners(),
        }
    }

    /// The reference point on the canvas.
    fn pivot_point(&self) -> Vec2 {
        box_point(&self.pivot_box(), self.pivot)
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
        self.mesh_sel = s.mesh_sel;
        self.puppet = s.puppet;
        self.keep_original = s.keep_original;
        self.mesh_angle = s.mesh_angle;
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
    /// Starts a transform of the chosen layers, a folder with what it holds (the selected part when
    /// something is selected), mirrored across or down when asked; false when there is nothing to
    /// transform.
    pub fn transform_begin(&mut self, mirror: (bool, bool)) -> bool {
        self.transform_begin_as(mirror, Act::Transform)
    }

    /// The pictures of `targets` a transform takes along, the box round them and
    /// their outline.
    #[allow(clippy::type_complexity)]
    fn transform_parts(&self, targets: &[Target]) -> Option<(Vec<Part>, [f32; 4], Vec<Vec2>)> {
        let sel = self.selection.as_ref().map(|s| s.selection.clone());
        let mut parts = Vec::new();
        let mut boxes: Vec<[f32; 4]> = Vec::new();
        let mut drawn = Vec::new();
        for t in targets {
            let Some(l) = self.document.layer(t.layer) else { continue };
            let (w, h) = (l.pixels.width(), l.pixels.height());
            let layer = l.id;
            if t.own && l.kind == LayerKind::Gradient {
                parts.push(Part { layer, what: What::Gradient, taken: Raster::new(w, h), rest: Raster::new(w, h) });
            } else if t.own {
                let (taken, rest, bounds) = transform::split(&l.pixels, sel.as_ref());
                let what = if l.kind == LayerKind::Raster { What::Painted } else { What::Drawn };
                // (frames without a line of their own go by what they hold open)
                let bounds = bounds.or_else(|| {
                    let b = shown_part(&l.mask.as_ref().filter(|_| l.frame.is_some())?.hidden, None);
                    (!b.is_empty()).then_some([b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32])
                });
                if let Some(b) = bounds {
                    boxes.push(b);
                    if l.shows() || targets.len() == 1 {
                        drawn.extend(outline(&taken, b));
                    }
                    parts.push(Part { layer, what, taken, rest });
                } else {
                    continue;
                }
            }
            if let Some(m) = l.mask.as_ref().filter(|_| t.mask) {
                // a mask of its own (being worked on, or a fill's): the part it shows is what goes along
                let alone = !t.own || l.covers_all();
                if alone && !l.is_folder() || targets.len() == 1 && !t.own {
                    if m.hidden.is_clear() {
                        continue;
                    }
                    let b = shown_part(&m.hidden, None);
                    if !b.is_empty() {
                        let b = [b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32];
                        boxes.push(b);
                        drawn.extend([
                            Vec2::new(b[0], b[1]),
                            Vec2::new(b[2], b[1]),
                            Vec2::new(b[2], b[3]),
                            Vec2::new(b[0], b[3]),
                        ]);
                    }
                }
                // hidden round its edges: hidden past them too
                let ends = [(0, 0), (w.max(1) - 1, 0), (0, h.max(1) - 1), (w.max(1) - 1, h.max(1) - 1)];
                let shown = ends.iter().filter(|(x, y)| m.hidden.pixel(*x, *y)[3] > 127).count() > 2;
                let taken = if shown { turned_over(&m.hidden) } else { m.hidden.clone() };
                parts.push(Part { layer, what: What::Mask { shown }, taken, rest: Raster::new(w, h) });
            }
        }
        // (the hidden ones' too: what lies outside the box isn't placed)
        let from = boxes.into_iter().reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
        Some((parts, from, drawn))
    }

    fn transform_begin_as(&mut self, mirror: (bool, bool), act: Act) -> bool {
        if self.transform.is_some() {
            return true;
        }
        if !self.can_act(act) {
            return false;
        }
        self.end_work();
        self.job = None;
        let targets = self.acted_on(act);
        let Some((parts, from, drawn)) = self.transform_parts(&targets) else { return false };
        let mut placement = Placement::new(from);
        if mirror.0 {
            placement.scale.0 = -1.0;
        }
        if mirror.1 {
            placement.scale.1 = -1.0;
        }
        let before = self.snapshot();
        let stand = if self.selection.is_none() { Stand::of(&self.document, &targets) } else { None };
        self.transform = Some(Transforming {
            before,
            parts,
            stand,
            drafted: None,
            shape: None,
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
            mesh_sel: Vec::new(),
            mesh_was: Vec::new(),
            mesh_rect: None,
            puppet: None,
            keep_original: false,
            mesh_angle: 0.0,
            notice: None,
            guides: Vec::new(),
            angle_guide: None,
            snap_cache: None,
            held_from: None,
            moving: false,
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
            t.mesh_sel = vec![false; 16];
        }
        self.show_transform();
        true
    }

    /// Starts Puppet warp on the chosen layer: a mesh over its drawing at Standard density, widened
    /// by the expansion, no pins yet.
    pub fn transform_begin_puppet(&mut self) -> bool {
        if self.transform.is_some() || !self.transform_begin_as((false, false), Act::Bend) {
            return false;
        }
        let (w, h, dpi) = (self.document.width, self.document.height, self.document.dpi);
        if let Some(t) = self.transform.as_mut() {
            let painted: Vec<&Raster> = t.parts.iter().filter(|p| p.what == What::Painted).map(|p| &p.taken).collect();
            let shape = match painted.as_slice() {
                [only] => (*only).clone(),
                [] => t.parts.first().map_or_else(|| Raster::new(w, h), |p| p.taken.clone()),
                several => {
                    let one = |(i, r): (usize, &&Raster)| {
                        let mut l = Layer::new(i as LayerId, String::new(), LayerKind::Raster, w, h);
                        l.pixels = (*r).clone();
                        l
                    };
                    compose_layers(&several.iter().enumerate().map(one).collect::<Vec<_>>(), w, h, dpi)
                }
            };
            let mesh = PuppetMesh::over(&shape, t.placement.from, 1, PUPPET_EXPAND);
            t.shape = Some(shape);
            let now = mesh.rest.clone();
            t.puppet = Some(Puppet {
                mesh,
                now,
                pins: Vec::new(),
                density: 1,
                expand: PUPPET_EXPAND,
                show: true,
                delete: false,
            });
        }
        self.show_transform();
        true
    }

    /// Puppet warp's density (0 Low, 1 Standard, 2 High), expansion (px), whether its mesh shows
    /// and whether a press on a pin deletes it; none for the other transforms.
    pub fn transform_puppet(&self) -> Option<(usize, f32, bool, bool)> {
        let pp = self.transform.as_ref()?.puppet.as_ref()?;
        Some((pp.density, pp.expand, pp.show, pp.delete))
    }

    /// Puppet warp's settings changed (`None` keeps one): a new density or expansion makes the
    /// mesh again, each pin on the new point nearest where its point rested; a change Ctrl+Z takes
    /// back.
    pub fn set_transform_puppet(
        &mut self,
        density: Option<usize>,
        expand: Option<f32>,
        show: Option<bool>,
        delete: Option<bool>,
    ) {
        let Some(t) = self.transform.as_mut() else { return };
        let was = t.stage();
        let (Some(taken), from) = (&t.shape, t.placement.from) else { return };
        let Some(pp) = t.puppet.as_mut() else { return };
        let density = density.map_or(pp.density, |d| d.min(puppet::DENSITY_AREA.len() - 1));
        let expand = expand
            .map_or(pp.expand, |e| if e.is_finite() { e.round().clamp(0.0, PUPPET_EXPAND_MOST) } else { pp.expand });
        if (density, expand) != (pp.density, pp.expand) {
            let mesh = PuppetMesh::over(taken, from, density, expand);
            let rest = |i: usize| pp.mesh.rest.get(i).copied().unwrap_or(Vec2::ZERO);
            let mut pins: Vec<PinAt> = Vec::new();
            for pin in &pp.pins {
                if let Some((j, _)) = mesh.nearest(&mesh.rest, rest(pin.point))
                    && !pins.iter().any(|q| q.point == j)
                {
                    pins.push(PinAt { point: j, ..pin.clone() });
                }
            }
            pp.now = mesh.rest.clone();
            pp.mesh = mesh;
            pp.pins = pins;
            pp.density = density;
            pp.expand = expand;
            pp.solve(PUPPET_ROUNDS.1);
        }
        pp.show = show.unwrap_or(pp.show);
        pp.delete = delete.unwrap_or(pp.delete);
        t.record(was);
        self.show_transform();
    }

    /// Puppet warp's pins all taken away (the tool settings' reset): the mesh at rest.
    pub fn transform_puppet_reset(&mut self) {
        let Some(t) = self.transform.as_mut() else { return };
        let was = t.stage();
        let Some(pp) = t.puppet.as_mut() else { return };
        pp.pins.clear();
        pp.now = pp.mesh.rest.clone();
        t.record(was);
        self.show_transform();
    }

    /// Puppet warp on the screen (screen pixels): the mesh's sides (none while it is hidden) and
    /// the pins, chosen or not.
    #[allow(clippy::type_complexity)]
    pub fn transform_puppet_screen(&self) -> Option<(Vec<(Vec2, Vec2)>, Vec<(Vec2, bool)>)> {
        let pp = self.transform.as_ref()?.puppet.as_ref()?;
        let s = self.to_screen();
        let at = |i: usize| s.apply(pp.now.get(i).copied().unwrap_or(Vec2::ZERO));
        let mut sides = Vec::new();
        if pp.show {
            for (i, list) in pp.mesh.near.iter().enumerate() {
                sides.extend(list.iter().filter(|j| **j > i).map(|j| (at(i), at(*j))));
            }
        }
        let pins = pp.pins.iter().map(|p| (at(p.point), p.chosen));
        Some((sides, pins.collect()))
    }

    /// The one chosen pin's turning knob on the screen (screen pixels: the pin, the knob), the
    /// knob `PIN_KNOB` units from the pin, straight above it at no turn and going round with it
    /// (ours); none unless exactly one pin is chosen.
    pub fn transform_pin_knob(&self) -> Option<(Vec2, Vec2)> {
        let pp = self.transform.as_ref()?.puppet.as_ref()?;
        let pin = pp.pins.get(pp.only_chosen()?)?;
        let at = self.to_screen().apply(pp.now.get(pin.point).copied().unwrap_or(pin.to));
        let (sin, cos) = pin.angle.to_radians().sin_cos();
        let r = PIN_KNOB * self.viewport.density.max(0.1);
        Some((at, at + Vec2::new(sin, -cos) * r))
    }

    /// The one chosen pin's turn (degrees) and whether it is corrected as the mesh moves; none
    /// unless exactly one pin is chosen (the rows are greyed then).
    pub fn transform_pin_turn(&self) -> Option<(f32, bool)> {
        let pp = self.transform.as_ref()?.puppet.as_ref()?;
        let pin = pp.pins.get(pp.only_chosen()?)?;
        Some((pin.angle, pin.auto))
    }

    /// Whether any pin is chosen (the Order buttons work on them).
    pub fn transform_pins_chosen(&self) -> bool {
        self.transform.as_ref().and_then(|t| t.puppet.as_ref()).is_some_and(|pp| pp.pins.iter().any(|p| p.chosen))
    }

    /// The one chosen pin's turn typed (`angle`, degrees: held from then on) or its correction
    /// turned on or off (`auto`): the mesh bent again, a change Ctrl+Z takes back.
    pub fn set_transform_pin_turn(&mut self, angle: Option<f32>, auto: Option<bool>) {
        let Some(t) = self.transform.as_mut() else { return };
        let was = t.stage();
        let Some(pp) = t.puppet.as_mut() else { return };
        let Some(k) = pp.only_chosen() else { return };
        if let Some(pin) = pp.pins.get_mut(k) {
            if let Some(a) = angle.filter(|a| a.is_finite()) {
                // a turn typed is held (ours)
                pin.angle = (a.clamp(-360.0, 360.0) + 180.0).rem_euclid(360.0) - 180.0;
                pin.auto = false;
            }
            if let Some(on) = auto {
                pin.auto = on;
            }
        }
        pp.solve(PUPPET_ROUNDS.1);
        t.record(was);
        self.show_transform();
    }

    /// Puppet warp's Order button `k` (0 to 3, in the row's order): the chosen pins' areas drawn
    /// to the front, one forward, one backward or to the back, the rest keeping their order.
    pub fn transform_pin_order(&mut self, k: usize) {
        let Some(t) = self.transform.as_mut() else { return };
        let was = t.stage();
        let Some(pp) = t.puppet.as_mut() else { return };
        let mut list: Vec<usize> = (0..pp.pins.len()).collect();
        list.sort_by_key(|i| pp.pins.get(*i).map_or(0, |p| p.depth));
        let chosen = |i: usize| pp.pins.get(i).is_some_and(|p| p.chosen);
        match k {
            0 => list.sort_by_key(|i| !chosen(*i)),
            3 => list.sort_by_key(|i| chosen(*i)),
            1 => {
                for n in 1..list.len() {
                    if let (Some(&a), Some(&b)) = (list.get(n - 1), list.get(n))
                        && chosen(b)
                        && !chosen(a)
                    {
                        list.swap(n - 1, n);
                    }
                }
            }
            _ => {
                for n in (1..list.len()).rev() {
                    if let (Some(&a), Some(&b)) = (list.get(n - 1), list.get(n))
                        && chosen(a)
                        && !chosen(b)
                    {
                        list.swap(n - 1, n);
                    }
                }
            }
        }
        for (d, i) in list.into_iter().enumerate() {
            if let Some(p) = pp.pins.get_mut(i) {
                p.depth = d as i32;
            }
        }
        t.record(was);
        self.show_transform();
    }

    /// Keep original image: whether the drawing also stays where it was.
    pub fn transform_keep_original(&self) -> Option<bool> {
        self.transform.as_ref().map(|t| t.keep_original)
    }

    /// Keep original image turned on or off: a change Ctrl+Z takes back.
    pub fn set_transform_keep_original(&mut self, on: bool) {
        let Some(t) = self.transform.as_mut() else { return };
        let was = t.stage();
        t.keep_original = on;
        t.record(was);
        self.show_transform();
    }

    /// What the last press while transforming has to tell the user (once).
    pub fn take_notice(&mut self) -> Option<String> {
        self.transform.as_mut().and_then(|t| t.notice.take())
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
            let mesh = Mesh::new(t.placement.from, cols, rows);
            t.mesh_sel = vec![false; mesh.points.len()];
            t.mesh = Some(mesh);
            t.mesh_angle = 0.0;
            t.record(was);
            self.show_transform();
        }
    }

    /// Mesh Transformation's Select grid points (tap) and (drag) modes (`MESH_PICKS`), its drag
    /// mode (`MESH_DRAGS`), and Puppet warp's Select pins (tap) and (drag) modes (`MESH_PICKS`),
    /// kept while the app runs (ours).
    pub fn mesh_modes(&self) -> [u8; 5] {
        self.mesh_modes
    }

    /// One of the mesh's modes chosen: `k` 0 the tap's, 1 the drag's, 2 the drag mode, 3 the
    /// pins' tap's, 4 the pins' drag's.
    pub fn set_mesh_mode(&mut self, k: usize, v: u8) {
        let most = u8::try_from(if k == 2 { MESH_DRAGS.len() } else { MESH_PICKS.len() }).unwrap_or(1) - 1;
        if let Some(m) = self.mesh_modes.get_mut(k) {
            *m = v.min(most);
        }
    }

    /// The mesh's chosen grid points (one each, in the points' order).
    pub fn transform_mesh_chosen(&self) -> Option<&[bool]> {
        self.transform.as_ref().filter(|t| t.mesh.is_some()).map(|t| t.mesh_sel.as_slice())
    }

    /// Select grid points' rectangle while it is dragged (screen points: where it started, where
    /// the pointer is).
    pub fn transform_mesh_rect(&self) -> Option<(Vec2, Vec2)> {
        self.transform.as_ref().and_then(|t| t.mesh_rect)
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

    /// The layer to be shown as the transform stands, at the next frame.
    fn show_transform(&mut self) {
        self.waiting.transform = true;
        self.changed();
    }

    /// Whether a placed picture shows as a draft made for another view of the canvas.
    pub(super) fn transform_draft_is_old(&self) -> bool {
        self.transform.as_ref().and_then(|t| t.drafted).is_some_and(|seen| seen != self.adjust_seen())
    }

    /// The transform laid on its layers; `kept`: for good, with what lands off the canvas. Shown only, and
    /// with many big layers, it is laid on what stands in for the document instead.
    pub(super) fn lay_transform(&mut self, kept: bool) {
        let seen = (!kept).then(|| self.adjust_seen());
        let Some(mut t) = self.transform.take() else { return };
        match t.stand.take() {
            Some(mut stand) if !kept && !t.keep_original => {
                let blank = Raster::new(self.document.width, self.document.height);
                stand.lay(&|r, mask| t.placed(r, &blank, mask, false));
                t.stand = Some(stand);
            }
            stand => {
                t.stand = stand;
                for p in &t.parts {
                    t.lay(p, &mut self.document, seen);
                }
                let drafts = |p: &Part| t.before.document.layer(p.layer).is_some_and(past_edges);
                t.drafted = seen.filter(|_| t.parts.iter().any(drafts));
            }
        }
        self.transform = Some(t);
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

    /// The tool settings' scale typed (across and down, 1 the picture's own size): about the
    /// reference point, the centre for rotating and resizing (the point stays where it is). A box
    /// the ring has turned follows the picture.
    pub fn transform_scale_to(&mut self, scale: (f32, f32)) {
        let floor = |s: f32| if s.abs() < 0.01 { 0.01f32.copysign(s) } else { s };
        let scale = (floor(scale.0), floor(scale.1));
        self.transform_change(|t| {
            if t.placement.quad.is_none() {
                let about = t.pivot_point();
                t.placement = rescaled_about(t.placement, scale, about);
            }
        });
    }

    /// The tool settings' rotation angle typed (degrees): turned about the reference point, the
    /// centre for rotating and resizing.
    pub fn transform_angle_to(&mut self, angle: f32) {
        self.transform_change(|t| {
            if t.placement.quad.is_none() {
                let about = t.pivot_point();
                t.placement = turned_about(t.placement, angle, about);
            }
        });
    }

    /// The tool settings' Flip Horizontal (or, `down`, Flip Vertical): mirrored at the centre of
    /// rotation, along the picture's own sides (corners placed one by one across the canvas's, and
    /// a mesh's points across the canvas's about its reference point: ours).
    pub fn transform_flip(&mut self, down: bool) {
        self.transform_change(|t| {
            // Puppet warp: nothing (ours)
            if t.puppet.is_some() {
                return;
            }
            let about = t.pivot_point();
            let mirror =
                |q: Vec2| if down { Vec2::new(q.x, 2.0 * about.y - q.y) } else { Vec2::new(2.0 * about.x - q.x, q.y) };
            if let Some(m) = t.mesh.as_mut() {
                for q in &mut m.points {
                    *q = mirror(*q);
                }
            } else if let Some(q) = t.placement.quad.as_mut() {
                *q = q.map(mirror);
            } else {
                let s = t.placement.scale;
                let scale = if down { (s.0, -s.1) } else { (-s.0, s.1) };
                t.placement = rescaled_about(t.placement, scale, about);
            }
        });
    }

    /// A change of the placement or mesh made by `f`: a turned box follows the picture, the change
    /// is one Ctrl+Z inside the transform takes back, shown at once.
    fn transform_change(&mut self, f: impl FnOnce(&mut Transforming)) {
        let Some(t) = self.transform.as_mut() else { return };
        let was = t.stage();
        let before = t.placement;
        f(t);
        if let (Some(frame), None) = (t.frame, &t.mesh) {
            t.frame = followed(frame, &before, &t.placement);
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
        let Some(t) = self.transform.as_ref() else { return false };
        let unchanged = match (&t.puppet, &t.mesh) {
            (Some(pp), _) => pp.now == pp.mesh.rest,
            (None, Some(m)) => m.is_identity(t.placement.from),
            (None, None) => t.placement.is_identity(),
        };
        if !unchanged {
            self.lay_transform(true);
        }
        let Some(t) = self.transform.take() else { return false };
        if unchanged {
            // nothing changed: the layers as they were
            t.put_back(&mut self.document);
            self.changed();
            return false;
        }
        // a selection moves with the pixels it held (its border shows where they went)
        let step = match (&t.puppet, &t.mesh) {
            (Some(_), _) => PUPPET_STEP,
            (None, Some(_)) => MESH_STEP,
            (None, None) => t.mode.step(),
        };
        self.history.record(t.before, step.to_owned());
        if let Some(sel) = self.selection.take() {
            let blank = Raster::new(self.document.width, self.document.height);
            let held = selection_raster(&sel.selection);
            let moved = match (&t.puppet, &t.mesh) {
                (Some(pp), _) => puppet::place_puppet(&held, &blank, &pp.mesh, &pp.now, &pp.order()),
                (None, Some(m)) => transform::place_mesh(&held, &blank, t.placement.from, m, t.interp),
                (None, None) => transform::place(&held, &blank, &t.placement, t.interp),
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

    /// Puts the layers back as they were.
    pub fn transform_cancel(&mut self) -> bool {
        let Some(t) = self.transform.take() else { return false };
        t.put_back(&mut self.document);
        self.changed();
        true
    }

    /// The document as a file or the recovery data keeps it. A transform under way or a filter being set
    /// isn't in it: its layers are kept as they were before, as calling it off leaves it (what it shows is the
    /// document's only once it is confirmed, which counts as a change to save). Nor is what the object tool
    /// or the gradient tool drags just then, whose picture may be a draft.
    pub(crate) fn document_to_keep(&self) -> craftstudiopaint_engine::document::Document {
        let mut d = self.document.clone();
        if let Some(t) = &self.transform {
            t.put_back(&mut d);
        }
        self.moved_put_back(&mut d);
        for (id, was) in self.adjusted() {
            if let Some(l) = d.layer_mut(id) {
                l.pixels = was.clone();
            }
        }
        if let Some(was) = self.dragged_was()
            && let Some(l) = d.layer_mut(was.id)
        {
            l.clone_from(was);
        }
        self.without_dragged_gradient(&mut d);
        d.lapse = self.lapse().beside();
        d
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
        if t.mode.free() || t.mesh.is_some() || t.puppet.is_some() {
            return None;
        }
        let (c, _) = self.transform_frame()?;
        let bottom = (c[2] + c[3]) * 0.5;
        let side = c[2] - c[1];
        let len = side.length().max(1e-3);
        Some(bottom + side * (TURN_HANDLE * self.viewport().density / len))
    }

    /// A press at screen point `at` at `time` (seconds) while transforming: what it takes to drag
    /// (`transform_grab`); one that takes nothing (a choice changed, a pin deleted) is a change at
    /// once.
    pub(super) fn transform_press(&mut self, at: Vec2, time: f64) {
        self.transform_grab(at);
        if let Some(t) = self.transform.as_mut() {
            t.held_from = Some((at, time));
            t.moving = false;
            if t.grab.is_none()
                && let Some(was) = t.pressed.take()
            {
                t.record(was);
            }
        }
    }

    /// What a press at screen point `at` takes: the reference point, a handle, the turning handle,
    /// inside the box (moves) or outside it (turns); a mesh's points, Puppet warp's pins.
    fn transform_grab(&mut self, at: Vec2) {
        let Some((corners, turn)) = self.transform_frame() else { return };
        let Some(p) = self.screen_to_canvas(at) else { return };
        let ring = self.transform_ring();
        let mesh_pts: Option<Vec<(Vec2, Vec2)>> = self.transform_mesh().map(|m| {
            let s = self.to_screen();
            m.points.iter().map(|q| (s.apply(*q), *q)).collect()
        });
        let knob = self.transform_pin_knob();
        let size = self.handle_scale();
        let [_, _, _, pin_tap, _] = self.mesh_modes;
        let Some(t) = self.transform.as_mut() else { return };
        t.pressed = Some(t.stage());
        t.guides.clear();
        t.angle_guide = None;
        t.snap_cache = None;
        let reach = REACH * size * self.viewport.density.max(0.1) * 1.5;
        let was = t.placement;
        let mode = t.mode;
        let about = t.pivot_point();
        let view = self.to_screen();
        let pivot_screen = view.apply(about);
        let Some(t) = self.transform.as_mut() else { return };
        if let Some(pp) = t.puppet.as_mut() {
            // Puppet warp: the one chosen pin's knob turns it; a press on a pin chooses it as the
            // tap's selection mode says (or deletes it when the row says so) and drags the chosen
            // pins; on the mesh elsewhere a pin is added there and dragged (none where one already
            // is: the user is told); off the mesh a rectangle chooses pins
            let near = pp
                .pins
                .iter()
                .enumerate()
                .map(|(k, pin)| (k, view.apply(pp.now.get(pin.point).copied().unwrap_or(Vec2::ZERO)).distance(at)))
                .filter(|(_, d)| *d <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let turning = knob.filter(|(_, k)| k.distance(at) <= reach).zip(pp.only_chosen());
            t.grab = match (turning, near) {
                (Some(((pin, _), k)), _) => {
                    let was = pp.pins.get(k).map_or(0.0, |p| p.angle);
                    Some(Grab::PinTurn { k, start: angle_round(pin, at), was })
                }
                (None, Some((k, _))) if pp.delete => {
                    if k < pp.pins.len() {
                        pp.pins.remove(k);
                    }
                    pp.solve(PUPPET_ROUNDS.1);
                    None
                }
                (None, Some((k, _))) => {
                    // New selection: a chosen pin keeps the choice (ours: so a group drags
                    // together)
                    let on = pp.pins.get(k).is_some_and(|p| p.chosen);
                    if pin_tap != 0 || !on {
                        pp.pick(&[k], pin_tap);
                    }
                    pp.pins.get(k).is_some_and(|p| p.chosen).then_some(Grab::PuppetPins(p))
                }
                (None, None) if pp.mesh.covers(&pp.now, p) => match pp.mesh.nearest(&pp.now, p) {
                    Some((i, _)) if !pp.pins.iter().any(|q| q.point == i) => {
                        // a new pin, chosen alone, its turn the mesh's there, its area behind the
                        // others' (ours)
                        let depth = pp.pins.iter().map(|q| q.depth + 1).max().unwrap_or(0);
                        let angle = pp.mesh.turn_at(&pp.now, i);
                        let to = pp.now.get(i).copied().unwrap_or(p);
                        pp.pins.iter_mut().for_each(|q| q.chosen = false);
                        pp.pins.push(PinAt { point: i, to, chosen: true, angle, auto: true, depth });
                        Some(Grab::PuppetPins(p))
                    }
                    _ => {
                        // a pin is there already: a finer mesh might give this place a point
                        // of its own, except at the finest
                        t.notice = Some(if pp.density + 1 < puppet::DENSITY_AREA.len() {
                            PIN_THERE.to_owned()
                        } else {
                            PIN_THERE_FINEST.to_owned()
                        });
                        None
                    }
                },
                (None, None) => {
                    t.mesh_rect = Some((at, at));
                    Some(Grab::MeshRect(at))
                }
            };
            t.mesh_was = pp.pins.iter().map(|pin| pin.to).collect();
            return;
        }
        if let Some(pts) = mesh_pts {
            // a mesh: its nearest point within reach is chosen as the tap's selection mode says and
            // the chosen points move together; off the points the drag mode says what happens
            let [tap, _, drag, _, _] = self.mesh_modes;
            let near = pts
                .iter()
                .enumerate()
                .map(|(i, (screen, _))| (i, screen.distance(at)))
                .filter(|(_, d)| *d <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            t.mesh_was = pts.iter().map(|(_, q)| *q).collect();
            let cols = t.mesh.as_ref().map_or(0, |m| m.cols);
            t.grab = match near {
                Some((i, _)) => {
                    pick_points(&mut t.mesh_sel, &[i], tap);
                    t.mesh_sel.get(i).copied().unwrap_or(false).then_some(Grab::MeshPoints(p))
                }
                // off the points: the "+" dragged alone, the turning handle turning the mesh about
                // it (the same 45-degree Shift steps as the box)
                None if pivot_screen.distance(at) <= reach => Some(Grab::Pivot { was: about, from: p }),
                None if turn.distance(at) <= reach => {
                    Some(Grab::MeshTurn { start: angle_round(about, p), was: t.mesh_angle, about })
                }
                None if drag == 2 => {
                    t.mesh_rect = Some((at, at));
                    Some(Grab::MeshRect(at))
                }
                None if drag == 1 => mesh_cell(&pts, cols, at).map(|(c, r)| Grab::MeshCell(c, r, p)),
                None if inside(&corners, at) => Some(Grab::MeshAll(p)),
                None => None,
            };
            return;
        }
        let turning = Grab::Turn { start: angle_round(about, p), was, about };
        let alt = self.held.1;
        let finger = self.finger;
        let unit = 1.0 / self.viewport.density.max(0.1);
        t.grab = if pivot_screen.distance(at) <= reach {
            // measured: a press on the "+" drags the point alone
            Some(Grab::Pivot { was: about, from: p })
        } else if mode == TransformMode::Rotate {
            Some(turning)
        } else if ring.is_some_and(|r| r.distance(at) <= reach) {
            // measured: the ring turns the box alone, round its middle
            let c = t.corners();
            let mid = box_point(&c, (0.5, 0.5));
            let was = angle_round(Vec2::ZERO, c[1] - c[0]);
            Some(Grab::Ring { start: angle_round(mid, p), was, mid })
        } else {
            // the frame's own hit test (read), in units: off the parts it draws (widened 30 each
            // way) nothing is looked at; else the knob, the corners, the sides' handles (each by
            // its grip, a finger's wider), a side's band or inside (a move), the band outside (a
            // turn); Scale has no knob and its outside moves (ours)
            let f = corners.map(|c| (c.x * unit, c.y * unit));
            let q = (at.x * unit, at.y * unit);
            let scale = mode == TransformMode::Scale;
            let drawn =
                corners.into_iter().chain([Some(pivot_screen), ring, (!scale).then_some(turn)].into_iter().flatten());
            let far = DRAWN_REACH + export_watermark::SQUARE * size / 2.0;
            let near =
                drawn.map(|c| (c.x * unit, c.y * unit)).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, c| {
                    [b[0].min(c.0), b[1].min(c.1), b[2].max(c.0), b[3].max(c.1)]
                });
            let near = q.0 >= near[0] - far && q.0 <= near[2] + far && q.1 >= near[1] - far && q.1 <= near[3] + far;
            let kind = if near { export_watermark::hit_frame(&f, q, finger, !scale, size) } else { None };
            match kind {
                Some(k) if (export_watermark::CORNER..export_watermark::TURN).contains(&k) => {
                    let i = FRAME_HANDLES.get(usize::from(k - export_watermark::CORNER)).copied().unwrap_or(0);
                    Some(Grab::Handle(i, was, p))
                }
                // inside or on a side's band: the object tool's move by whole pixels, with Alt the
                // frame's own move (read)
                Some(export_watermark::MOVE) => Some(Grab::Move { from: p, was, whole: !alt }),
                // the knob and the band outside turn, Alt or not; anywhere else turns without
                // Alt and moves with it (read)
                Some(_) if !scale => Some(turning),
                None if !alt && !scale => Some(turning),
                _ => Some(Grab::Move { from: p, was, whole: false }),
            }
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

    /// The pointer moves on to screen point `at` at `time` (seconds) while a transform's press is
    /// held.
    pub(super) fn transform_drag(&mut self, at: Vec2, time: f64) {
        // a press dragged away isn't the first of a double press
        let reach = DOUBLE_REACH * self.viewport.density.max(0.1);
        if let Some(t) = self.transform.as_mut()
            && t.last_press.is_some_and(|(_, from)| from.distance(at) > reach)
        {
            t.last_press = None;
        }
        if !self.transform_drag_starts(at, time) {
            return;
        }
        let Some(p) = self.screen_to_canvas(at) else { return };
        let shift = self.held.0;
        // with Shift a move keeps to eight ways on the screen (and snaps only along a straight
        // way across or down: GUESS)
        let mut ways = (true, true);
        let p = match self.transform.as_ref().and_then(|t| t.grab) {
            Some(Grab::Move { from, .. }) if shift => {
                let a = self.to_screen().apply(from);
                let d = eight_ways(at - a);
                ways = (d.y == 0.0, d.x == 0.0);
                self.screen_to_canvas(a + d).unwrap_or(p)
            }
            _ => p,
        };
        // what the box or a handle snaps to, unless Ctrl lets it go (read)
        let snap = match self.transform.as_ref() {
            Some(t) if self.snapping_now() && t.mesh.is_none() && t.puppet.is_none() => {
                Some((t.snap_cache.clone().unwrap_or_else(|| self.snap_targets(&t.layers())), self.snap_reach()))
            }
            _ => None,
        };
        // the angle a turn snaps to (a parallel ruler's), unless Ctrl lets it go (read)
        let turn_ref = self.transform.as_ref().and_then(|_| self.turn_reference(self.layer));
        let objects = self.snapping.objects;
        let view = self.to_screen();
        let Some(t) = self.transform.as_mut() else { return };
        if let Some((targets, _)) = &snap {
            t.snap_cache = Some(targets.clone());
        }
        let Some(grab) = t.grab else { return };
        let keep = t.keep_aspect;
        let mode = t.mode;
        let alt = self.held.1;
        if let Grab::Pivot { was, from } = grab {
            if let Some(uv) = box_coords(&t.pivot_box(), was + (p - from), t.pivot) {
                t.pivot = uv;
            }
            return;
        }
        if let Grab::Ring { start, was, mid } = grab {
            // with Shift the box's angle in 45-degree steps (ours, as the picture's turn)
            let angle = was + angle_round(mid, p) - start;
            let angle = if shift { snap_45(angle) } else { angle };
            if let Some(f) = t.fitted(angle) {
                t.frame = Some(f);
            }
            return;
        }
        let about = t.pivot_point();
        // the turned box as the press found it moves, turns and scales with the picture
        let frame = t.pressed.as_ref().and_then(|s| s.frame);
        t.guides.clear();
        t.angle_guide = None;
        // a handle's point goes to the nearest line within reach (the box's other corners are no
        // target here: read); a side handle, or a corner with the aspect kept, keeps to the line it
        // moves along and goes where that line meets one (read). In the free modes a corner goes
        // only to the lines through the box's other three corners as the press found them and onto
        // the perspective rulers' lines through them, a side as the other modes' handles do, both
        // as points (read)
        let p = match (grab, &snap) {
            (Grab::Handle(i, was, _), Some((targets, reach))) if mode.free() => {
                let targets = if i % 2 == 0 {
                    let q = was.quad.unwrap_or_else(|| was.corners());
                    let others: Vec<Vec2> = q.iter().enumerate().filter(|(k, _)| k * 2 != i).map(|(_, c)| *c).collect();
                    snapping::corner_targets(targets, &others, objects)
                } else {
                    targets.clone()
                };
                let (d, guides) = snapping::snap_box(&targets, [p.x, p.y, p.x, p.y], *reach, (true, true));
                t.guides = guides;
                p + d
            }
            (Grab::Handle(i, was, _), Some((targets, reach))) => {
                // where the box's corners go with the handle dragged to `q` (as below)
                let placed = |q: Vec2| match (frame, was.quad) {
                    (Some(f), _) => scaled_in_frame(f, was.corners(), i, q, keep, alt.then_some(about)).map(|r| r.0),
                    (None, Some(_)) => None,
                    (None, None) if alt => Some(scaled_about(was, i, q, keep, about).corners()),
                    (None, None) => Some(scaled_by_handle(was, i, q, keep).corners()),
                };
                let handle = |c: &[Vec2; 4], k: usize| {
                    let (sx, sy) = HANDLES.get(k % 8).copied().unwrap_or((0.0, 0.0));
                    box_point(c, ((sx + 1.0) / 2.0, (sy + 1.0) / 2.0))
                };
                let along = placed(p).and_then(|c| {
                    let q = handle(&c, i);
                    let from = if i % 2 == 0 && alt { about } else { handle(&c, i + 4) };
                    (i % 2 == 1 || keep).then_some((q, q - from)).filter(|(_, d)| d.length() > 1e-3)
                });
                let (d, guides) = match along {
                    Some((q, dir)) => {
                        let (d, guides) = snapping::snap_along(targets, q, dir, *reach);
                        (if d == Vec2::ZERO { Vec2::ZERO } else { q + d - p }, guides)
                    }
                    None => snapping::snap_box(targets, [p.x, p.y, p.x, p.y], *reach, (true, true)),
                };
                t.guides = guides;
                p + d
            }
            _ => p,
        };
        match grab {
            Grab::MeshPoints(from) => {
                if let Some(m) = t.mesh.as_mut() {
                    for ((q, was), on) in m.points.iter_mut().zip(&t.mesh_was).zip(&t.mesh_sel) {
                        if *on {
                            *q = *was + (p - from);
                        }
                    }
                }
                self.show_transform();
                return;
            }
            Grab::MeshCell(c, r, from) => {
                if let Some(m) = t.mesh.as_mut() {
                    let cols = m.cols;
                    for k in [r * cols + c, r * cols + c + 1, (r + 1) * cols + c, (r + 1) * cols + c + 1] {
                        if let (Some(q), Some(was)) = (m.points.get_mut(k), t.mesh_was.get(k)) {
                            *q = *was + (p - from);
                        }
                    }
                }
                self.show_transform();
                return;
            }
            Grab::MeshRect(start) => {
                t.mesh_rect = Some((start, at));
                return;
            }
            Grab::PuppetPins(from) => {
                if let Some(pp) = t.puppet.as_mut() {
                    for (pin, was) in pp.pins.iter_mut().zip(&t.mesh_was) {
                        if pin.chosen {
                            pin.to = *was + (p - from);
                        }
                    }
                    pp.solve(PUPPET_ROUNDS.0);
                }
                self.show_transform();
                return;
            }
            Grab::PinTurn { k, start, was } => {
                // turned by the pointer's angle round the pin, with Shift in 45-degree steps (as
                // the box turns); a turned pin holds its turn (ours)
                if let Some(pp) = t.puppet.as_mut()
                    && let Some(centre) =
                        pp.pins.get(k).map(|q| view.apply(pp.now.get(q.point).copied().unwrap_or(q.to)))
                {
                    let a = was + angle_round(centre, at) - start;
                    let a = if shift { snap_45(a) } else { a };
                    if let Some(pin) = pp.pins.get_mut(k) {
                        pin.angle = (a + 180.0).rem_euclid(360.0) - 180.0;
                        pin.auto = false;
                    }
                    pp.solve(PUPPET_ROUNDS.0);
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
            Grab::MeshTurn { start, was, about } => {
                // the mesh's whole turn goes round 0 to 360; with Shift in 45-degree steps
                let a = (was + angle_round(about, p) - start).rem_euclid(360.0);
                let a = if shift { snap_45(a) } else { a };
                // without Shift to a parallel ruler's angle within reach (read)
                let a = match turn_ref.filter(|_| !shift).and_then(|r| snapping::snap_turn(a, r).map(|s| (s, r))) {
                    Some((s, r)) => {
                        t.angle_guide = Some((about, r));
                        s.rem_euclid(360.0)
                    }
                    None => a,
                };
                let (sin, cos) = (a - was).to_radians().sin_cos();
                if let Some(m) = t.mesh.as_mut() {
                    for (q, w) in m.points.iter_mut().zip(&t.mesh_was) {
                        let d = *w - about;
                        *q = about + Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos);
                    }
                }
                t.mesh_angle = a;
                self.show_transform();
                return;
            }
            _ => {}
        }
        let next = match grab {
            Grab::Move { from, was, whole } => {
                // by whole pixels: the pointer's canvas place and the press's each rounded, half
                // away from zero (read)
                let d = if whole {
                    Vec2::new(p.x.round() - from.x.round(), p.y.round() - from.y.round())
                } else {
                    p - from
                };
                if let Some(f) = frame {
                    t.frame = Some(f.map(|c| c + d));
                }
                match was.quad {
                    Some(q) => Placement { quad: Some(q.map(|c| c + d)), ..was },
                    None => Placement { offset: was.offset + d, ..was },
                }
            }
            Grab::Turn { start, was, about } => {
                // turned about the reference point, by the pointer's angle round it (measured);
                // with Shift the picture's whole angle goes in 45-degree steps (corners placed one
                // by one: the turn itself, ours)
                let turn = angle_round(about, p) - start;
                let turn = match (shift, was.quad) {
                    (false, _) => turn,
                    (true, Some(_)) => snap_45(turn),
                    (true, None) => snap_45(was.angle + turn) - was.angle,
                };
                // without Shift the picture's whole angle goes to a parallel ruler's within reach
                // (read; corners placed one by one: the turn itself, as with Shift), a guide at the
                // ruler's angle through the point turned about
                let base = if was.quad.is_some() { 0.0 } else { was.angle };
                let turn =
                    match turn_ref.filter(|_| !shift).and_then(|r| snapping::snap_turn(base + turn, r).map(|s| (s, r)))
                    {
                        Some((s, r)) => {
                            t.angle_guide = Some((about, r));
                            s - base
                        }
                        None => turn,
                    };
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
            Grab::MeshPoints(_)
            | Grab::MeshAll(_)
            | Grab::MeshCell(..)
            | Grab::MeshRect(_)
            | Grab::PuppetPins(_)
            | Grab::PinTurn { .. }
            | Grab::MeshTurn { .. }
            | Grab::Pivot { .. }
            | Grab::Ring { .. } => return,
        };
        // a moved box: its sides and middle, across and down, go to the nearest lines (read)
        let next = match (grab, &snap) {
            (Grab::Move { .. }, Some((targets, reach))) => {
                let corners = match (frame.and(t.frame), next.quad) {
                    (Some(f), _) => f,
                    (None, Some(q)) => q,
                    (None, None) => next.corners(),
                };
                let (d, guides) = snapping::snap_box(targets, snapping::bounds(&corners), *reach, ways);
                t.guides = guides;
                t.frame = t.frame.map(|f| f.map(|c| c + d));
                match next.quad {
                    Some(q) => Placement { quad: Some(q.map(|c| c + d)), ..next },
                    None => Placement { offset: next.offset + d, ..next },
                }
            }
            _ => next,
        };
        t.placement = next;
        self.show_transform();
    }

    /// The lines snapped to while the box or a handle is dragged, as View › Snap › Show guides
    /// when snapping shows them (screen pixels, each line's two ends; none when it is off).
    pub fn transform_snap_guides(&self) -> Vec<(Vec2, Vec2)> {
        let Some(t) = self.transform.as_ref() else { return Vec::new() };
        if !self.snapping.guides {
            return Vec::new();
        }
        let s = self.to_screen();
        let mut out: Vec<(Vec2, Vec2)> = t
            .guides
            .iter()
            .map(|g| {
                let (a, b) = if g.down {
                    (Vec2::new(g.at, g.from), Vec2::new(g.at, g.to))
                } else {
                    (Vec2::new(g.from, g.at), Vec2::new(g.to, g.at))
                };
                (s.apply(a), s.apply(b))
            })
            .collect();
        // a turn snapped to a ruler: its angle through the point turned about, across the view
        // (read)
        if let Some((c, deg)) = t.angle_guide {
            let (sin, cos) = deg.to_radians().sin_cos();
            let (a, b) = (s.apply(c), s.apply(c + Vec2::new(cos, sin)));
            let vp = self.viewport;
            out.extend(snapping::across_box(a, b - a, vp.width, vp.height));
        }
        out
    }

    /// The press lets go.
    pub(super) fn transform_release(&mut self) {
        // Select grid points: the points inside the rectangle chosen as the drag's selection mode
        // says; Puppet warp's pins inside it chosen anew
        let pins: Option<Vec<Vec2>> =
            self.transform_puppet_screen().map(|(_, pins)| pins.into_iter().map(|(q, _)| q).collect());
        let screen = pins.or_else(|| self.transform_mesh_screen().map(|(_, _, pts)| pts));
        let [_, pick, _, _, pin_pick] = self.mesh_modes;
        let mut bent = false;
        if let Some(t) = self.transform.as_mut() {
            // a pin let go, or turned: the mesh fitted more closely
            if let (Some(Grab::PuppetPins(_) | Grab::PinTurn { .. }), Some(pp)) = (t.grab, t.puppet.as_mut()) {
                pp.solve(PUPPET_ROUNDS.1);
                bent = true;
            }
            if let (Some((a, b)), Some(pts)) = (t.mesh_rect.take(), screen) {
                let (lo, hi) = (Vec2::new(a.x.min(b.x), a.y.min(b.y)), Vec2::new(a.x.max(b.x), a.y.max(b.y)));
                let hit: Vec<usize> = (0..pts.len())
                    .filter(|i| {
                        pts.get(*i).is_some_and(|q| (lo.x..=hi.x).contains(&q.x) && (lo.y..=hi.y).contains(&q.y))
                    })
                    .collect();
                // the pins inside chosen as the pins' drag mode says, the grid points as theirs
                match t.puppet.as_mut() {
                    Some(pp) => pp.pick(&hit, pin_pick),
                    None => pick_points(&mut t.mesh_sel, &hit, pick),
                }
            }
            t.grab = None;
            t.held_from = None;
            t.moving = false;
            t.guides.clear();
            t.angle_guide = None;
            t.snap_cache = None;
            // a drag that moved something is a change Ctrl+Z takes back
            if let Some(was) = t.pressed.take() {
                t.record(was);
            }
        }
        // (what was left to the frames while it was dragged is read anew)
        self.mark_changed();
        if bent {
            self.show_transform();
        }
    }

    /// Whether the pointer at screen point `at` at `time` (seconds) drags what the press held
    /// took (read): nothing within 1 screen pixel of the press (across and down added), unless a
    /// move inside is snapping; a press inside or on a side's band without Alt (the move by whole
    /// pixels) waits as the watermark's frame does, with Minimum drag distance for its distance
    /// ([`canvas_drag_starts`]), and then drags from the press. A mesh's and Puppet warp's drags
    /// go as they were (ours).
    fn transform_drag_starts(&mut self, at: Vec2, time: f64) -> bool {
        let unit = 1.0 / self.viewport.density.max(0.1);
        let snapping = self.snapping_now();
        let x = self.prefs.min_drag as f32;
        let Some(t) = self.transform.as_mut() else { return true };
        let (Some(grab), Some((from, when)), None, None) = (t.grab, t.held_from, &t.mesh, &t.puppet) else {
            return true;
        };
        let whole = matches!(grab, Grab::Move { whole: true, .. });
        if whole && !t.moving {
            if !canvas_drag_starts((from.x * unit, from.y * unit), (at.x * unit, at.y * unit), time - when, x) {
                return false;
            }
            t.moving = true;
        }
        let d = (at.x - from.x).abs() + (at.y - from.y).abs();
        d >= 1.0 || (whole && snapping)
    }

    /// Whether a transform's press is held.
    pub(super) fn transform_held(&self) -> bool {
        self.transform.as_ref().is_some_and(|t| t.grab.is_some())
    }
}

/// Whether a press at `from` with the pointer now at `to` (units: screen pixels over the display's
/// scale), held `held` seconds, has become a drag on the canvas, drags starting at `x` units
/// (read: the canvas tools' drag start is the watermark frame's, [`export_watermark::drag_starts`],
/// with the tool manager's distance, Preferences › Tool › Minimum drag distance, for its 3): under
/// a unit nothing; from `x` a drag; between, once the time held (milliseconds) times the way gone
/// times [`export_watermark::DRAG_HOLD`] reaches `x`.
pub(crate) fn canvas_drag_starts(from: (f32, f32), to: (f32, f32), held: f64, x: f32) -> bool {
    let d = (to.0 - from.0).abs() + (to.1 - from.1).abs();
    if d.is_nan() || d < export_watermark::DRAG_START.0 {
        return false;
    }
    d >= x || held.max(0.0) * 1000.0 * f64::from(d) * export_watermark::DRAG_HOLD >= f64::from(x)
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

/// An angle (degrees) taken round to 0..360 and then to the nearest multiple of 45 (Shift while
/// turning).
fn snap_45(a: f32) -> f32 {
    ((a.rem_euclid(360.0) / 45.0 + 0.5).floor() * 45.0).rem_euclid(360.0)
}

/// A drag `d` (screen pixels) kept to the nearest of eight ways (Shift while moving): within 22.5
/// degrees of across or down it keeps that part alone, between them both parts are the mean of
/// their sizes, each keeping its sign.
fn eight_ways(d: Vec2) -> Vec2 {
    let (ax, ay) = (d.x.abs(), d.y.abs());
    let t = 22.5f32.to_radians().tan();
    if ay < ax * t {
        Vec2::new(d.x, 0.0)
    } else if ax <= ay * t {
        Vec2::new(0.0, d.y)
    } else {
        let m = (ax + ay) / 2.0;
        Vec2::new(m.copysign(d.x), m.copysign(d.y))
    }
}

/// Grid points `hit` chosen in `sel` by selection mode `mode` (0 a new choice, 1 added, 2 taken
/// away, 3 turned over).
fn pick_points(sel: &mut [bool], hit: &[usize], mode: u8) {
    if mode == 0 {
        sel.iter_mut().for_each(|s| *s = false);
    }
    for &i in hit {
        if let Some(s) = sel.get_mut(i) {
            *s = match mode {
                2 => false,
                3 => !*s,
                _ => true,
            };
        }
    }
}

/// The cell (its top left point's column and row) of a mesh `cols` points across, its points on
/// the screen `pts` (with their canvas places), that screen point `at` lies in.
fn mesh_cell(pts: &[(Vec2, Vec2)], cols: usize, at: Vec2) -> Option<(usize, usize)> {
    let rows = pts.len().checked_div(cols)?;
    let pt = |c: usize, r: usize| pts.get(r * cols + c).map(|(s, _)| *s);
    (0..rows.saturating_sub(1)).flat_map(|r| (0..cols.saturating_sub(1)).map(move |c| (c, r))).find(|&(c, r)| {
        match (pt(c, r), pt(c + 1, r), pt(c + 1, r + 1), pt(c, r + 1)) {
            (Some(a), Some(b), Some(d), Some(e)) => inside(&[a, b, d, e], at),
            _ => false,
        }
    })
}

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
pub(super) fn scaled_by_handle(was: Placement, i: usize, p: Vec2, keep: bool) -> Placement {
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
        let r = kept_ratio((sx, sy), (scale.0 / was.scale.0, scale.1 / was.scale.1), (x1 - x0, y1 - y0));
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

/// The one ratio a handle at `(sx, sy)` (−1, 0 or 1 across and down) scales both ways by with the
/// aspect kept, of its ratios across and down `(rx, ry)` (read): a side handle's own; a corner's
/// across when the box's own width is more than its height (`(w, h)`, unscaled), else down.
fn kept_ratio((sx, sy): (f32, f32), (rx, ry): (f32, f32), (w, h): (f32, f32)) -> f32 {
    match (sx != 0.0, sy != 0.0) {
        (true, false) => rx,
        (false, true) => ry,
        _ if w > h => rx,
        _ => ry,
    }
}

/// The drawn pixels' outline in `r` within `from`: each row's first and last drawn pixel's outer
/// corners (enough for the smallest box at any angle round them).
fn outline(r: &Raster, from: [f32; 4]) -> Vec<Vec2> {
    let [x0, y0, x1, y1] = from.map(|v| v as i32);
    let mut out = Vec::new();
    for y in y0..y1 {
        let mut drawn = (x0..x1).filter(|x| r.pixel_at(*x, y)[3] > 0);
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
        // the box's own sides as they are now stand for the ones it was made with (GUESS)
        let r = kept_ratio((sx, sy), (rx, ry), (w, h));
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

/// `was` with its scale set to `scale` about canvas point `about`, along the picture's own turned
/// sides: the point stays where it is.
fn rescaled_about(was: Placement, scale: (f32, f32), about: Vec2) -> Placement {
    let (sin, cos) = was.angle.to_radians().sin_cos();
    let d = about - (was.centre() + was.offset);
    // the point in the box's own frame (turned back), from its middle
    let q = Vec2::new(d.x * cos + d.y * sin, -d.x * sin + d.y * cos);
    let ratio = |to: f32, from: f32| if from.abs() > 1e-6 { to / from } else { 1.0 };
    let (rx, ry) = (ratio(scale.0, was.scale.0), ratio(scale.1, was.scale.1));
    let mid = Vec2::new(q.x * (1.0 - rx), q.y * (1.0 - ry));
    let moved = Vec2::new(mid.x * cos - mid.y * sin, mid.x * sin + mid.y * cos);
    Placement { scale, offset: was.offset + moved, ..was }
}

/// `was` turned to `angle` degrees about canvas point `about` (the point stays where it is).
fn turned_about(was: Placement, angle: f32, about: Vec2) -> Placement {
    let (sin, cos) = (angle - was.angle).to_radians().sin_cos();
    let c = was.centre();
    let d = c + was.offset - about;
    let at = about + Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos);
    Placement { angle, offset: at - c, ..was }
}

/// A turned box's corners `f` carried along as the picture goes from `before` to `after` (a
/// mirrored box keeps its corners' order round); none when either folds flat.
fn followed(f: [Vec2; 4], before: &Placement, after: &Placement) -> Option<[Vec2; 4]> {
    let back = before.projective()?.inverse()?;
    let on = after.projective()?;
    let g = f.map(|c| back.apply(c).and_then(|q| on.apply(q)));
    let [Some(a), Some(b), Some(c), Some(d)] = g else { return None };
    let cross = (b.x - a.x) * (d.y - a.y) - (b.y - a.y) * (d.x - a.x);
    Some(if cross < 0.0 { [b, a, d, c] } else { [a, b, c, d] })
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
        let r = kept_ratio((sx, sy), (rx, ry), (x1 - x0, y1 - y0));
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
        e.flush();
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
        let top = |e: &mut Editor| {
            e.flush();
            e.document().layer(id).unwrap().pixels.painted_bounds().y0
        };
        let steps = e.history_done();
        assert!(e.can_undo());
        assert!(e.transform_begin((false, false)));
        // nothing changed yet: nothing to take back, and the transform stays (measured)
        assert!(!e.can_undo() && !e.can_redo());
        assert!(!e.undo() && e.transforming() && top(&mut e) == 100);
        // two drags inside the box (off the "+"), a press that moved nothing isn't a change
        drag(&mut e, (230.0, 150.0), (230.0, 200.0), 1.0);
        drag(&mut e, (230.0, 200.0), (230.0, 230.0), 2.0);
        drag(&mut e, (230.0, 230.0), (230.0, 230.0), 3.0);
        assert_eq!(top(&mut e), 180);
        // measured: each Ctrl+Z the last drag back, the transform still under way; none left, it stays
        assert!(e.undo() && e.transforming() && top(&mut e) == 150);
        assert!(e.undo() && top(&mut e) == 100);
        assert!(!e.can_undo() && !e.undo() && e.transforming() && top(&mut e) == 100);
        assert_eq!(e.history_done(), steps);
        // measured: Ctrl+Y puts the drag back; a new change drops what could still be put back
        assert!(e.can_redo() && e.redo() && top(&mut e) == 150);
        e.transform_set(|p, _, _| p.offset = p.offset + Vec2::new(0.0, 10.0));
        assert!(!e.can_redo() && !e.redo() && top(&mut e) == 160);
        assert!(e.undo() && top(&mut e) == 150);
        // measured: kept, the whole transform one step, taken back and put back as one
        assert!(e.transform_commit());
        assert_eq!(e.history_done(), steps + 1);
        assert!(e.undo() && !e.transforming() && top(&mut e) == 100);
        assert!(e.redo() && top(&mut e) == 150);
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
        let bounds = |e: &mut Editor| {
            e.flush();
            let b = e.document().layer(id).unwrap().pixels.painted_bounds();
            [b.x0, b.y0, b.x1, b.y1].map(|v| v as i64)
        };
        // within the interpolation's soft edge
        let near = |a: [i64; 4], b: [i64; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 3);
        let at =
            |e: &Editor, x: f32, y: f32| e.transform_pivot().unwrap().distance(e.to_screen().apply(Vec2::new(x, y)));
        assert!(e.transform_begin((false, false)));
        let was = bounds(&mut e);
        // the "+" at the box's middle; measured: a press on it drags the point alone, a change
        assert!(at(&e, 200.0, 150.0) < 0.01);
        drag(&mut e, (200.0, 150.0), (100.0, 100.0), 1.0);
        assert!(at(&e, 100.0, 100.0) < 0.01 && bounds(&mut e) == was);
        assert!(e.undo() && at(&e, 200.0, 150.0) < 0.01);
        assert!(e.redo() && at(&e, 100.0, 100.0) < 0.01);
        // measured: dragged outside the box it turns about the point, by the pointer's angle round
        // it: a quarter turn about the box's top left
        drag(&mut e, (350.0, 100.0), (100.0, 350.0), 2.0);
        assert!(near(bounds(&mut e), [0, 100, 100, 300]), "{:?}", bounds(&mut e));
        assert!(at(&e, 100.0, 100.0) < 0.01);
        assert!(e.undo() && bounds(&mut e) == was);
        // the turning handle alike: a half turn about the point
        let handle = e.transform_frame().unwrap().1;
        let handle = e.screen_to_canvas(handle).unwrap();
        drag(&mut e, (handle.x, handle.y), (200.0 - handle.x, 200.0 - handle.y), 3.0);
        assert!(near(bounds(&mut e), [0, 0, 100, 100]), "{:?}", bounds(&mut e));
        assert!(e.undo());
        // the right handle: plain, the left side stays and the height grows about the middle;
        // measured: with Alt held, about the point
        drag(&mut e, (300.0, 150.0), (400.0, 150.0), 4.0);
        assert!(near(bounds(&mut e), [100, 75, 400, 225]), "{:?}", bounds(&mut e));
        assert!(e.undo());
        e.set_held(false, true);
        drag(&mut e, (300.0, 150.0), (400.0, 150.0), 5.0);
        e.set_held(false, false);
        assert!(near(bounds(&mut e), [100, 100, 400, 250]), "{:?}", bounds(&mut e));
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
        let pixels = |e: &mut Editor| {
            e.flush();
            e.document().layer(id).unwrap().pixels.painted_bounds()
        };
        let canvas = |e: &Editor, p: Vec2| e.screen_to_canvas(p).unwrap();
        let sides = |e: &Editor| {
            let c = e.transform_frame().unwrap().0.map(|p| canvas(e, p));
            ((c[1] - c[0]).length(), (c[3] - c[0]).length(), c)
        };
        assert!(e.transform_begin((false, false)));
        let was = pixels(&mut e);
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
        assert_eq!(pixels(&mut e), was);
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
    fn typed_angles_scales_and_flips_go_about_the_reference_point() {
        use crate::panels::{press_button, set_property, transform_item::*};
        let mut e = boxed();
        e.set_viewport(crate::editor::Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        let id = e.layer();
        let bounds = |e: &mut Editor| {
            e.flush();
            let b = e.document().layer(id).unwrap().pixels.painted_bounds();
            [b.x0, b.y0, b.x1, b.y1].map(|v| v as i64)
        };
        let near = |a: [i64; 4], b: [i64; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 2);
        let pivot = |e: &Editor| e.screen_to_canvas(e.transform_pivot().unwrap()).unwrap();
        assert!(e.transform_begin((false, false)));
        // the box 100..300 x 100..200, the point on its top left: a typed quarter turn goes about it
        assert!(set_property(&mut e, REFERENCE, 1.0));
        assert!(set_property(&mut e, ANGLE, 90.0));
        assert!(near(bounds(&mut e), [0, 100, 100, 300]), "{:?}", bounds(&mut e));
        assert!(pivot(&e).distance(Vec2::new(100.0, 100.0)) < 0.01);
        // a change Ctrl+Z inside the transform takes back
        assert!(e.undo() && near(bounds(&mut e), [100, 100, 300, 200]));
        // typed 150 % across (the aspect kept): the top left stays
        assert!(set_property(&mut e, SCALE_W, 150.0));
        assert!(near(bounds(&mut e), [100, 100, 400, 250]), "{:?}", bounds(&mut e));
        assert!(e.undo());
        // the point on the bottom's middle: 50 % down only grows up to it
        e.set_transform_reference(8);
        e.transform_set(|_, _, keep| *keep = false);
        assert!(set_property(&mut e, SCALE_H, 50.0));
        assert!(near(bounds(&mut e), [100, 150, 300, 200]), "{:?}", bounds(&mut e));
        assert!(e.undo());
        // flipped at the centre of rotation: down about the top's middle, across about the left
        e.set_transform_reference(5);
        assert!(press_button(&mut e, BUTTONS, 2));
        assert!(near(bounds(&mut e), [100, 0, 300, 100]), "{:?}", bounds(&mut e));
        assert!(e.undo());
        e.set_transform_reference(7);
        e.transform_flip(false);
        assert!(near(bounds(&mut e), [300, 100, 400, 200]), "{:?}", bounds(&mut e));
        // the middle (as before): a flip stays where it was
        assert!(e.undo());
        e.set_transform_reference(0);
        e.transform_flip(false);
        assert!(near(bounds(&mut e), [100, 100, 300, 200]) && e.transform_state().unwrap().0.scale.0 < 0.0);
        // corners placed one by one flip about the point too
        assert!(e.undo());
        e.set_transform_mode(TransformMode::Free);
        e.set_transform_reference(1);
        e.transform_flip(true);
        assert!(near(bounds(&mut e), [100, 0, 300, 100]), "{:?}", bounds(&mut e));
    }

    #[test]
    fn with_shift_turning_snaps_the_angle_to_45_degrees_and_moving_keeps_to_eight_ways() {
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
        let bounds = |e: &mut Editor| {
            e.flush();
            let b = e.document().layer(id).unwrap().pixels.painted_bounds();
            [b.x0, b.y0, b.x1, b.y1].map(|v| v as i64)
        };
        let angle = |e: &Editor| e.transform_state().unwrap().0.angle;
        let mid = Vec2::new(200.0, 150.0);
        let round = |deg: f32| {
            let (s, c) = deg.to_radians().sin_cos();
            mid + Vec2::new(c, s) * 140.0
        };
        assert!(e.transform_begin((false, false)));
        // outside the box, turned 50 degrees round the middle: plain 50, with Shift 45
        drag(&mut e, round(0.0), round(50.0), 1.0);
        assert!((angle(&e) - 50.0).abs() < 0.05, "{}", angle(&e));
        assert!(e.undo());
        e.set_held(true, false);
        drag(&mut e, round(0.0), round(50.0), 2.0);
        assert!((angle(&e) - 45.0).abs() < 0.05, "{}", angle(&e));
        assert!(e.undo());
        // the box's whole angle snaps, not the turn: 10 typed, then 30 more is 45 (not 55)
        crate::panels::set_property(&mut e, crate::panels::transform_item::ANGLE, 10.0);
        drag(&mut e, round(0.0), round(30.0), 3.0);
        assert!((angle(&e) - 45.0).abs() < 0.05, "{}", angle(&e));
        // 66 more from there: 111, the nearest step 90
        drag(&mut e, round(0.0), round(66.0), 4.0);
        assert!((angle(&e) - 90.0).abs() < 0.05, "{}", angle(&e));
        assert!(e.undo() && e.undo() && e.undo());
        assert!(angle(&e).abs() < 0.05);
        // moving inside the box with Shift: (50, 10) keeps across, (40, 30) a diagonal of 35
        let was = bounds(&mut e);
        drag(&mut e, Vec2::new(230.0, 160.0), Vec2::new(280.0, 170.0), 5.0);
        assert_eq!(bounds(&mut e), [was[0] + 50, was[1], was[2] + 50, was[3]]);
        assert!(e.undo());
        drag(&mut e, Vec2::new(230.0, 160.0), Vec2::new(270.0, 190.0), 6.0);
        assert_eq!(bounds(&mut e), [was[0] + 35, was[1] + 35, was[2] + 35, was[3] + 35]);
        assert!(e.undo());
        // (10, 50) keeps down
        drag(&mut e, Vec2::new(230.0, 160.0), Vec2::new(240.0, 210.0), 7.0);
        assert_eq!(bounds(&mut e), [was[0], was[1] + 50, was[2], was[3] + 50]);
        // the ring's box alike (ours): turned 50 degrees, it stands at 45
        assert!(e.undo());
        let ring = e.screen_to_canvas(e.transform_ring().unwrap()).unwrap();
        let r = ring - mid;
        let (sn, cs) = 50f32.to_radians().sin_cos();
        drag(&mut e, ring, mid + Vec2::new(r.x * cs - r.y * sn, r.x * sn + r.y * cs), 8.0);
        let c = e.transform_frame().unwrap().0;
        let side = c[1] - c[0];
        assert!((side.y.atan2(side.x).to_degrees() - 45.0).abs() < 0.05, "{side:?}");
        e.set_held(false, false);
        assert_eq!(eight_ways(Vec2::new(-40.0, 30.0)), Vec2::new(-35.0, 35.0));
        assert_eq!(snap_45(-30.0), 315.0);
        assert_eq!(snap_45(22.4), 0.0);
    }

    #[test]
    fn a_meshs_grid_points_are_chosen_by_tap_and_drag_and_move_together() {
        use crate::editor::PenState;
        use crate::panels::{set_property, transform_item::*};
        let drag = |e: &mut Editor, from: Vec2, to: Vec2, time: f64| {
            let s = e.to_screen();
            assert!(e.stroke_begin(s.apply(from), PenState::new(1.0, time)));
            e.stroke_to(s.apply(to), PenState::new(1.0, time + 0.1));
            e.stroke_end();
        };
        let mut e = boxed();
        e.set_viewport(crate::editor::Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        assert!(e.transform_begin_mesh());
        let pt = |e: &Editor, i: usize| e.transform_mesh().unwrap().points[i];
        let chosen = |e: &Editor| {
            e.transform_mesh_chosen()
                .unwrap()
                .iter()
                .enumerate()
                .filter(|(_, c)| **c)
                .map(|(i, _)| i)
                .collect::<Vec<_>>()
        };
        let (p0, p1) = (pt(&e, 0), pt(&e, 1));
        // New selection (as at first): a press takes that point alone and drags it
        drag(&mut e, p0, p0 + Vec2::new(5.0, 0.0), 1.0);
        assert_eq!(chosen(&e), vec![0]);
        assert!(pt(&e, 0).distance(p0 + Vec2::new(5.0, 0.0)) < 0.01 && pt(&e, 1) == p1);
        // Add to selection: the next press adds its point, and both move together
        assert!(set_property(&mut e, MESH_TAP, 1.0));
        drag(&mut e, p1, p1 + Vec2::new(0.0, 10.0), 2.0);
        assert_eq!(chosen(&e), vec![0, 1]);
        assert!(pt(&e, 0).distance(p0 + Vec2::new(5.0, 10.0)) < 0.01);
        assert!(pt(&e, 1).distance(p1 + Vec2::new(0.0, 10.0)) < 0.01);
        // Ctrl+Z takes the drag back with its choice
        assert!(e.undo() && chosen(&e) == vec![0]);
        // Toggle selection: a press on a chosen point lets it go and moves nothing
        assert!(set_property(&mut e, MESH_TAP, 3.0));
        let q0 = pt(&e, 0);
        drag(&mut e, q0, q0 + Vec2::new(20.0, 0.0), 3.0);
        assert!(chosen(&e).is_empty() && pt(&e, 0) == q0);
        // Drag mode Select grid points: a rectangle round the top row's middle two points chooses
        // them as the drag's mode says (New selection)
        assert!(set_property(&mut e, DRAG_MODE, 2.0));
        drag(&mut e, Vec2::new(150.0, 90.0), Vec2::new(250.0, 120.0), 4.0);
        assert_eq!(chosen(&e), vec![1, 2]);
        assert!(e.transform_mesh_rect().is_none());
        // Drag segment: the cell pressed (off its points and the "+") moves its four points
        assert!(set_property(&mut e, DRAG_MODE, 1.0));
        let before = e.transform_mesh().unwrap().points.clone();
        drag(&mut e, Vec2::new(185.0, 160.0), Vec2::new(195.0, 160.0), 5.0);
        let after = &e.transform_mesh().unwrap().points;
        let moved: Vec<usize> = (0..16).filter(|i| after[*i] != before[*i]).collect();
        assert_eq!(moved, vec![5, 6, 9, 10]);
        // the modes stay as chosen
        assert_eq!(e.mesh_modes(), [3, 0, 1, 0, 0]);
    }

    #[test]
    fn puppet_warps_pins_bend_the_drawing_round_the_held_ones() {
        use crate::editor::PenState;
        use crate::panels::{set_property, transform_item::*};
        let drag = |e: &mut Editor, from: (f32, f32), to: (f32, f32), time: f64| {
            let s = e.to_screen();
            assert!(e.stroke_begin(s.apply(Vec2::new(from.0, from.1)), PenState::new(1.0, time)));
            e.stroke_to(s.apply(Vec2::new(to.0, to.1)), PenState::new(1.0, time + 0.1));
            e.stroke_end();
        };
        let mut e = boxed();
        e.set_viewport(crate::editor::Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        let id = e.layer();
        let ink = |e: &mut Editor, x: u32, y: u32| {
            e.flush();
            e.document().layer(id).unwrap().pixels.pixel(x, y)[3]
        };
        let pins = |e: &Editor| e.transform_puppet_screen().unwrap().1;
        let steps = e.history_done();
        assert!(e.transform_begin_puppet());
        assert_eq!(e.transform_puppet(), Some((1, super::PUPPET_EXPAND, true, false)));
        // a tap on the drawing puts a pin there; one at the right dragged 50 down: the drawing
        // turns down round the first, which holds
        drag(&mut e, (110.0, 150.0), (110.0, 150.0), 1.0);
        assert_eq!(pins(&e).len(), 1);
        drag(&mut e, (290.0, 150.0), (290.0, 200.0), 2.0);
        assert_eq!(pins(&e).len(), 2);
        assert!(ink(&mut e, 110, 150) > 128 && ink(&mut e, 270, 230) > 128 && ink(&mut e, 290, 110) < 128);
        // Ctrl+Z inside takes the drag back
        assert!(e.undo() && ink(&mut e, 290, 110) > 128 && ink(&mut e, 270, 230) == 0);
        assert!(e.redo());
        // no second pin where one is: a press there drags that pin
        drag(&mut e, (110.0, 150.0), (110.0, 150.0), 3.0);
        assert_eq!(pins(&e).len(), 2);
        // Click pin: Delete pin; a tap on a pin takes it away
        assert!(set_property(&mut e, PUPPET_CLICK, 1.0));
        drag(&mut e, (110.0, 150.0), (110.0, 150.0), 4.0);
        assert_eq!(pins(&e).len(), 1);
        assert!(e.undo() && pins(&e).len() == 2);
        // a drag begun off the mesh chooses the pins inside its rectangle
        assert!(set_property(&mut e, PUPPET_CLICK, 0.0));
        drag(&mut e, (5.0, 5.0), (395.0, 295.0), 5.0);
        assert!(pins(&e).iter().all(|(_, on)| *on));
        // a higher density: more triangles, the pins kept
        let sides = e.transform_puppet_screen().unwrap().0.len();
        assert!(set_property(&mut e, PUPPET_DENSITY, 2.0));
        assert!(e.transform_puppet_screen().unwrap().0.len() > sides && pins(&e).len() == 2);
        // kept as one step
        assert!(e.transform_commit());
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(PUPPET_STEP));
        assert!(e.undo() && ink(&mut e, 290, 110) > 128);
    }

    /// Presses and drags at canvas points (pressed where they show), for the Puppet warp tests.
    fn puppet_drag(e: &mut Editor, from: (f32, f32), to: (f32, f32), time: f64) {
        use crate::editor::PenState;
        let s = e.to_screen();
        assert!(e.stroke_begin(s.apply(Vec2::new(from.0, from.1)), PenState::new(1.0, time)));
        e.stroke_to(s.apply(Vec2::new(to.0, to.1)), PenState::new(1.0, time + 0.1));
        e.stroke_end();
    }

    fn puppet_boxed() -> Editor {
        let mut e = boxed();
        e.set_viewport(crate::editor::Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        assert!(e.transform_begin_puppet());
        e
    }

    #[test]
    fn puppet_warps_pins_are_chosen_as_the_tap_and_drag_modes_say() {
        use crate::panels::{set_property, transform_item::*};
        let mut e = puppet_boxed();
        let chosen = |e: &Editor| e.transform_puppet_screen().unwrap().1.iter().map(|(_, on)| *on).collect::<Vec<_>>();
        let first = |e: &Editor| e.transform_puppet_screen().unwrap().1[0].0;
        puppet_drag(&mut e, (110.0, 150.0), (110.0, 150.0), 1.0);
        puppet_drag(&mut e, (290.0, 150.0), (290.0, 150.0), 2.0);
        // a new pin is chosen alone
        assert_eq!(chosen(&e), [false, true]);
        // Add to selection: a tap adds the first
        assert!(set_property(&mut e, PUPPET_TAP, 1.0));
        puppet_drag(&mut e, (110.0, 150.0), (110.0, 150.0), 3.0);
        assert_eq!(chosen(&e), [true, true]);
        // Remove from selection: a press lets the first go and drags nothing
        assert!(set_property(&mut e, PUPPET_TAP, 2.0));
        let was = first(&e);
        puppet_drag(&mut e, (110.0, 150.0), (110.0, 170.0), 4.0);
        assert_eq!(chosen(&e), [false, true]);
        assert!(first(&e).distance(was) < 0.01);
        // the choice is a change Ctrl+Z takes back
        assert!(e.undo() && chosen(&e) == [true, true]);
        // Toggle selection: a tap turns the second over
        assert!(set_property(&mut e, PUPPET_TAP, 3.0));
        puppet_drag(&mut e, (290.0, 150.0), (290.0, 150.0), 5.0);
        assert_eq!(chosen(&e), [true, false]);
        // a rectangle from off the mesh: Toggle round both turns each over, Remove round the right
        // one lets it go
        assert!(set_property(&mut e, PUPPET_DRAG, 3.0));
        puppet_drag(&mut e, (5.0, 5.0), (395.0, 295.0), 6.0);
        assert_eq!(chosen(&e), [false, true]);
        assert!(set_property(&mut e, PUPPET_DRAG, 2.0));
        puppet_drag(&mut e, (250.0, 5.0), (395.0, 295.0), 7.0);
        assert_eq!(chosen(&e), [false, false]);
        assert_eq!(e.mesh_modes(), [0, 0, 0, 3, 2]);
    }

    #[test]
    fn a_puppet_pins_turn_is_corrected_or_held_and_its_knob_turns_it() {
        use crate::editor::PenState;
        use crate::panels::{property_rows, set_property, transform_item::*};
        let mut e = puppet_boxed();
        let id = e.layer();
        let rows = |e: &Editor| {
            property_rows(e)
                .into_iter()
                .filter(|r| [PIN_AUTO, PIN_ANGLE, PIN_ORDER].contains(&r.item))
                .map(|r| r.enabled)
                .collect::<Vec<_>>()
        };
        // the drawing pushed out past the box's right side
        let beyond = |e: &mut Editor| {
            e.flush();
            let px = &e.document().layer(id).unwrap().pixels;
            (302..380).flat_map(|x| (40..260).map(move |y| (x, y))).filter(|(x, y)| px.pixel(*x, *y)[3] > 128).count()
        };
        // no pin chosen: the turn rows and Order greyed
        assert_eq!(rows(&e), [false, false, false]);
        puppet_drag(&mut e, (110.0, 150.0), (110.0, 150.0), 1.0);
        puppet_drag(&mut e, (290.0, 150.0), (290.0, 150.0), 2.0);
        // one chosen: its turn the mesh's there (none), corrected as the mesh moves
        assert_eq!(rows(&e), [true, true, true]);
        let (a, auto) = e.transform_pin_turn().unwrap();
        assert!(auto && a.abs() < 1e-3, "{a}");
        assert_eq!(beyond(&mut e), 0);
        // typed 60: held, the area round the pin turns and the box's corner swings out
        assert!(set_property(&mut e, PIN_ANGLE, 60.0));
        assert_eq!(e.transform_pin_turn(), Some((60.0, false)));
        assert!(beyond(&mut e) > 20, "{}", beyond(&mut e));
        assert!(e.undo() && beyond(&mut e) == 0 && e.transform_pin_turn().is_some_and(|(a, on)| on && a.abs() < 1e-3));
        assert!(e.redo() && beyond(&mut e) > 20);
        // corrected again: the turn the fit finds, the drawing back as it was
        assert!(set_property(&mut e, PIN_AUTO, 1.0));
        let (a, auto) = e.transform_pin_turn().unwrap();
        assert!(auto && a.abs() < 0.5, "{a}");
        assert!(beyond(&mut e) <= 2, "{}", beyond(&mut e));
        // the knob above the pin dragged a quarter turn round it, clockwise: the pin turned 90
        // and held
        let (pin, knob) = e.transform_pin_knob().unwrap();
        let r = knob.distance(pin);
        assert!((knob.x - pin.x).abs() < 1.0 && knob.y < pin.y && (r - PIN_KNOB).abs() < 1.0);
        let turn = |e: &mut Editor, to: Vec2, time: f64| {
            assert!(e.stroke_begin(knob, PenState::new(1.0, time)));
            e.stroke_to(to, PenState::new(1.0, time + 0.1));
            e.stroke_end();
        };
        turn(&mut e, pin + Vec2::new(r, 0.0), 3.0);
        let (a, auto) = e.transform_pin_turn().unwrap();
        assert!(!auto && (a - 90.0).abs() < 1.0, "{a}");
        // with Shift in 45-degree steps: 50 stands at 45
        assert!(e.undo());
        e.set_held(true, false);
        let (s, c) = 50f32.to_radians().sin_cos();
        turn(&mut e, pin + Vec2::new(s, -c) * r, 4.0);
        e.set_held(false, false);
        let (a, _) = e.transform_pin_turn().unwrap();
        assert!((a - 45.0).abs() < 0.01, "{a}");
        // two chosen: the turn rows greyed, Order not
        assert!(set_property(&mut e, PUPPET_TAP, 1.0));
        puppet_drag(&mut e, (110.0, 150.0), (110.0, 150.0), 5.0);
        assert_eq!(rows(&e), [false, false, true]);
        assert_eq!(e.transform_pin_knob(), None);
    }

    #[test]
    fn puppet_warps_order_moves_the_chosen_pins_areas_and_a_taken_place_is_told() {
        use crate::panels::{press_button, set_property, transform_item::*};
        let mut e = puppet_boxed();
        let order = |e: &Editor| {
            let pp = e.transform.as_ref().unwrap().puppet.as_ref().unwrap();
            let mut k: Vec<usize> = (0..pp.pins.len()).collect();
            k.sort_by_key(|i| pp.pins[*i].depth);
            k
        };
        // three pins, each new one's area behind the others
        for (i, x) in [110.0, 200.0, 290.0].into_iter().enumerate() {
            puppet_drag(&mut e, (x, 150.0), (x, 150.0), i as f64);
        }
        assert_eq!(order(&e), [0, 1, 2]);
        // the last (chosen) to the front
        assert!(press_button(&mut e, PIN_ORDER, 0));
        assert_eq!(order(&e), [2, 0, 1]);
        // the first chosen alone: one backward, then one forward
        puppet_drag(&mut e, (110.0, 150.0), (110.0, 150.0), 4.0);
        assert!(press_button(&mut e, PIN_ORDER, 2));
        assert_eq!(order(&e), [2, 1, 0]);
        assert!(press_button(&mut e, PIN_ORDER, 1));
        assert_eq!(order(&e), [2, 0, 1]);
        // the last to the back, a change Ctrl+Z takes back
        puppet_drag(&mut e, (290.0, 150.0), (290.0, 150.0), 5.0);
        assert!(press_button(&mut e, PIN_ORDER, 3));
        assert_eq!(order(&e), [0, 1, 2]);
        assert!(e.undo() && order(&e) == [2, 0, 1]);
        // at Low density a press off a pin whose nearest mesh point holds it adds none: the user
        // is told once, the finer densities named
        let mut e = puppet_boxed();
        assert!(set_property(&mut e, PUPPET_DENSITY, 0.0));
        puppet_drag(&mut e, (110.0, 150.0), (110.0, 150.0), 1.0);
        assert_eq!(e.take_notice(), None);
        // pressed just past the pin's reach (on a slant, within its own cell), nearer its mesh
        // point than any other
        let s = e.to_screen();
        let k = s.apply(Vec2::new(1.0, 0.0)).distance(s.apply(Vec2::ZERO));
        let off = (REACH * 1.5 / k + 2.0) / std::f32::consts::SQRT_2;
        let (pin, press) = {
            let pp = e.transform.as_ref().unwrap().puppet.as_ref().unwrap();
            let pin = pp.now[pp.pins[0].point];
            let press = pin + Vec2::new(off, off);
            assert_eq!(pp.mesh.nearest(&pp.now, press).map(|(i, _)| i), Some(pp.pins[0].point), "{k}");
            (pin, press)
        };
        assert!(press.distance(pin) > REACH * 1.5 / k);
        puppet_drag(&mut e, (press.x, press.y), (press.x, press.y), 2.0);
        assert_eq!(e.transform_puppet_screen().unwrap().1.len(), 1);
        assert_eq!(e.take_notice().as_deref(), Some(PIN_THERE));
        assert_eq!(e.take_notice(), None);
    }

    #[test]
    fn keep_original_image_leaves_the_drawing_where_it_was_too() {
        use crate::panels::{set_property, transform_item::*};
        let mut e = boxed();
        let id = e.layer();
        let bounds = |e: &mut Editor| {
            e.flush();
            let b = e.document().layer(id).unwrap().pixels.painted_bounds();
            [b.x0, b.y0, b.x1, b.y1]
        };
        assert!(e.transform_begin((false, false)));
        assert_eq!(e.transform_keep_original(), Some(false));
        assert!(set_property(&mut e, KEEP_ORIGINAL, 1.0));
        e.transform_set(|p, _, _| p.offset = Vec2::new(0.0, 80.0));
        assert_eq!(bounds(&mut e), [100, 100, 300, 280]);
        // a change Ctrl+Z takes back: then the drawing goes from where it was
        assert!(e.undo() && e.undo() && e.transform_keep_original() == Some(false));
        e.transform_set(|p, _, _| p.offset = Vec2::new(0.0, 80.0));
        assert_eq!(bounds(&mut e), [100, 180, 300, 280]);
        // kept: one step with both
        assert!(set_property(&mut e, KEEP_ORIGINAL, 1.0));
        assert!(e.transform_commit());
        assert_eq!(bounds(&mut e), [100, 100, 300, 280]);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(STEP));
        // Puppet warp's and the mesh's rows are live too
        assert!(e.transform_begin_puppet());
        assert!(set_property(&mut e, KEEP_ORIGINAL, 1.0));
        e.transform_cancel();
        assert!(e.transform_begin_mesh());
        assert!(set_property(&mut e, KEEP_ORIGINAL, 1.0));
    }

    #[test]
    fn a_meshs_handle_turns_it_about_its_reference_point() {
        use crate::panels::{property_rows, set_property, transform_item::*};
        let mut e = boxed();
        e.set_viewport(crate::editor::Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        assert!(e.transform_begin_mesh());
        let pt = |e: &Editor, i: usize| e.transform_mesh().unwrap().points[i];
        let near = |a: Vec2, b: Vec2| a.distance(b) < 0.05;
        let round = |c: Vec2, d: Vec2, deg: f32| {
            let (s, k) = deg.to_radians().sin_cos();
            c + Vec2::new(d.x * k - d.y * s, d.x * s + d.y * k)
        };
        // its Reference point list is live, at Center: the middle of the box round its points
        let row = property_rows(&e).into_iter().find(|r| r.item == REFERENCE).unwrap();
        assert!(row.enabled);
        let pivot = |e: &Editor| e.screen_to_canvas(e.transform_pivot().unwrap()).unwrap();
        assert!(near(pivot(&e), Vec2::new(200.0, 150.0)));
        // the turning handle above the top's middle dragged a quarter turn round the "+": every
        // point goes round it (clockwise on the screen)
        let handle = e.screen_to_canvas(e.transform_frame().unwrap().1).unwrap();
        let mid = Vec2::new(200.0, 150.0);
        puppet_drag(
            &mut e,
            (handle.x, handle.y),
            (round(mid, handle - mid, 90.0).x, round(mid, handle - mid, 90.0).y),
            1.0,
        );
        assert!(near(pt(&e, 0), Vec2::new(250.0, 50.0)), "{:?}", pt(&e, 0));
        assert!(near(pt(&e, 15), Vec2::new(150.0, 250.0)), "{:?}", pt(&e, 15));
        // a change Ctrl+Z takes back
        assert!(e.undo() && near(pt(&e, 0), Vec2::new(100.0, 100.0)));
        // with Shift the mesh's whole turn in 45-degree steps: 50 stands at 45
        e.set_held(true, false);
        let to = round(mid, handle - mid, 50.0);
        puppet_drag(&mut e, (handle.x, handle.y), (to.x, to.y), 2.0);
        e.set_held(false, false);
        let want = round(mid, Vec2::new(-100.0, -50.0), 45.0);
        assert!(near(pt(&e, 0), want), "{:?} {want:?}", pt(&e, 0));
        assert!(e.undo());
        // on Top left: turned about the box's top left, and flipped about it
        assert!(set_property(&mut e, REFERENCE, 1.0));
        assert!(near(pivot(&e), Vec2::new(100.0, 100.0)));
        let corner = Vec2::new(100.0, 100.0);
        let to = round(corner, handle - corner, 90.0);
        puppet_drag(&mut e, (handle.x, handle.y), (to.x, to.y), 3.0);
        assert!(near(pt(&e, 15), Vec2::new(0.0, 300.0)), "{:?}", pt(&e, 15));
        assert!(e.undo());
        e.transform_flip(false);
        assert!(near(pt(&e, 15), Vec2::new(-100.0, 200.0)), "{:?}", pt(&e, 15));
    }

    #[test]
    fn a_meshs_flips_mirror_its_points_about_its_middle() {
        let mut e = boxed();
        assert!(e.transform_begin_mesh());
        let first = |e: &Editor| e.transform_mesh().unwrap().points[0];
        if let Some(m) = e.transform.as_mut().and_then(|t| t.mesh.as_mut()) {
            m.points[0] = Vec2::new(120.0, 110.0);
        }
        e.transform_flip(false);
        // the mesh 100..300 x 100..200: about x = 200
        assert!(first(&e).distance(Vec2::new(280.0, 110.0)) < 0.01, "{:?}", first(&e));
        e.transform_flip(true);
        assert!(first(&e).distance(Vec2::new(280.0, 190.0)) < 0.01, "{:?}", first(&e));
        assert!(e.undo() && first(&e).distance(Vec2::new(280.0, 110.0)) < 0.01);
        let px = |e: &Editor| e.document().layer(e.layer()).unwrap().pixels.pixel(110, 150)[3];
        assert!(e.transform_commit());
        assert_eq!(px(&e), 255);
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
        // a press dragged away and back isn't the first of one (back within a pixel of the press
        // the box stays where the drag took it: the drag is taken back with Ctrl+Z)
        assert!(e.stroke_begin(Vec2::new(200.0, 150.0), PenState::new(1.0, 3.0)));
        e.stroke_to(Vec2::new(240.0, 150.0), PenState::new(1.0, 3.1));
        e.stroke_to(Vec2::new(200.0, 150.0), PenState::new(1.0, 3.2));
        e.stroke_end();
        assert!(e.transform_undo());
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

    /// What a press at screen point `at` takes, let go at once.
    fn took(e: &mut Editor, at: Vec2) -> String {
        e.transform_press(at, 0.0);
        let g = e.transform.as_ref().and_then(|t| t.grab);
        e.transform_release();
        match g {
            Some(Grab::Handle(i, ..)) => format!("handle {i}"),
            Some(Grab::Move { whole: true, .. }) => "move".into(),
            Some(Grab::Move { whole: false, .. }) => "free move".into(),
            Some(Grab::Turn { .. }) => "turn".into(),
            Some(Grab::Pivot { .. }) => "pivot".into(),
            Some(Grab::Ring { .. }) => "ring".into(),
            _ => "other".into(),
        }
    }

    #[test]
    fn the_frame_takes_presses_by_its_handles_grips_and_its_sides_bands_and_alt_moves_off_it() {
        use crate::editor::Viewport;
        let mut e = boxed();
        // two screen pixels a unit: grips and bands go by units (read)
        e.set_viewport(Viewport { width: 800.0, height: 600.0, density: 2.0, insets: [0.0; 4] });
        assert!(e.transform_begin((false, false)));
        let (c, knob) = e.transform_frame().unwrap();
        let (x, y) = (Vec2::new(2.0, 0.0), Vec2::new(0.0, 2.0));
        // each handle's point takes it (the canvas's order: top left, then clockwise)
        let mids = [
            c[0],
            (c[0] + c[1]) * 0.5,
            c[1],
            (c[1] + c[2]) * 0.5,
            c[2],
            (c[2] + c[3]) * 0.5,
            c[3],
            (c[3] + c[0]) * 0.5,
        ];
        for (i, m) in mids.iter().enumerate() {
            assert_eq!(took(&mut e, *m), format!("handle {i}"));
        }
        assert_eq!(took(&mut e, knob), "turn");
        // a mouse's or a pen's grip: an upright square, 4.5 + 4 units each way from the handle
        assert_eq!(took(&mut e, c[2] + x * 8.0 + y * 8.0), "handle 4");
        assert_eq!(took(&mut e, c[2] + x * 12.0), "turn");
        assert_eq!(took(&mut e, c[2] - x * 12.0 - y * 12.0), "move");
        // a finger's: 25 more away from the frame, 4 more into it
        e.set_finger(true);
        assert_eq!(took(&mut e, c[2] + x * 25.0 + y * 20.0), "handle 4");
        assert_eq!(took(&mut e, c[2] - x * 12.0 - y * 12.0), "move");
        e.set_finger(false);
        // a side away from its handle: within 5 units of it a move, inside too; outside it a turn
        let side = c[1] + (c[2] - c[1]) * 0.25;
        assert_eq!(took(&mut e, side + x * 4.0), "move");
        assert_eq!(took(&mut e, side - x * 10.0), "move");
        assert_eq!(took(&mut e, side + x * 10.0), "turn");
        assert_eq!(took(&mut e, side + x * 60.0), "turn");
        // with Alt inside, on a side's band and off the frame it moves; the band outside and the
        // knob still turn, a handle is still taken
        e.set_held(false, true);
        assert_eq!(took(&mut e, side - x * 10.0), "free move");
        assert_eq!(took(&mut e, side + x * 4.0), "free move");
        assert_eq!(took(&mut e, side + x * 10.0), "turn");
        assert_eq!(took(&mut e, side + x * 60.0), "free move");
        assert_eq!(took(&mut e, c[0] - x * 300.0), "free move");
        assert_eq!(took(&mut e, knob), "turn");
        assert_eq!(took(&mut e, c[2]), "handle 4");
        // Scale has no knob: off the frame it moves (ours)
        e.set_held(false, false);
        e.set_transform_mode(TransformMode::Scale);
        assert_eq!(took(&mut e, side + x * 60.0), "free move");
        assert_eq!(took(&mut e, side + x * 4.0), "move");
        // a turned frame: a mouse's grip stays upright on the screen, a finger's turns with it
        e.set_transform_mode(TransformMode::ScaleRotate);
        e.transform_angle_to(45.0);
        let (c, _) = e.transform_frame().unwrap();
        let out = (c[2] - c[0]) * (1.0 / (c[2] - c[0]).length());
        assert_eq!(took(&mut e, c[2] + x * 8.0), "handle 4");
        assert_eq!(took(&mut e, c[2] + out * 2.0 * 11.5), "turn");
        e.set_finger(true);
        assert_eq!(took(&mut e, c[2] + out * 2.0 * 11.5), "handle 4");
    }

    #[test]
    fn a_press_inside_moves_by_whole_pixels_and_with_alt_by_the_pointers_way() {
        use crate::editor::{PenState, Viewport};
        let mut e = boxed();
        e.set_viewport(Viewport { width: 800.0, height: 600.0, density: 2.0, insets: [0.0; 4] });
        assert!(e.transform_begin((false, false)));
        // no snapping in the way
        e.set_ctrl(true);
        let (c, _) = e.transform_frame().unwrap();
        let from = (c[0] + c[2]) * 0.5 + Vec2::new(60.0, 13.0);
        let to = from + Vec2::new(11.0, 7.0);
        let (pa, pb) = (e.screen_to_canvas(from).unwrap(), e.screen_to_canvas(to).unwrap());
        assert!((pb.x - pa.x).fract().abs() > 0.05 && (pb.y - pa.y).fract().abs() > 0.05);
        let off = |e: &Editor| e.transform_state().unwrap().0.offset;
        let drag = |e: &mut Editor, time: f64| {
            assert!(e.stroke_begin(from, PenState::new(1.0, time)));
            e.stroke_to(to, PenState::new(1.0, time + 0.1));
            e.stroke_end();
        };
        let was = off(&e);
        drag(&mut e, 10.0);
        let d = off(&e) - was;
        assert_eq!((d.x, d.y), (pb.x.round() - pa.x.round(), pb.y.round() - pa.y.round()));
        // with Alt the frame's own move: the pointer's way as it is
        e.set_held(false, true);
        let was = off(&e);
        drag(&mut e, 20.0);
        let d = off(&e) - was;
        assert!((d.x - (pb.x - pa.x)).abs() < 1e-3 && (d.y - (pb.y - pa.y)).abs() < 1e-3, "{d:?}");
    }

    #[test]
    fn a_press_inside_waits_for_the_minimum_drag_distance_set() {
        // measured: Preferences › Tool › Minimum drag distance, 3 at first, 1 to 10; read: the
        // canvas tools' drag start at that many units (the time test against it too)
        use crate::editor::{PenState, Viewport};
        assert!(canvas_drag_starts((0.0, 0.0), (2.0, 1.0), 0.0, 3.0));
        assert!(!canvas_drag_starts((0.0, 0.0), (2.0, 1.0), 0.0, 6.0));
        assert!(!canvas_drag_starts((0.0, 0.0), (4.0, 0.0), 0.2, 6.0));
        assert!(canvas_drag_starts((0.0, 0.0), (4.0, 0.0), 0.26, 6.0));
        assert!(canvas_drag_starts((0.0, 0.0), (1.0, 0.0), 0.0, 1.0));
        assert!(!canvas_drag_starts((0.0, 0.0), (0.9, 0.0), 100.0, 1.0));
        let mut e = boxed();
        e.set_viewport(Viewport { width: 800.0, height: 600.0, density: 2.0, insets: [0.0; 4] });
        e.set_prefs(crate::prefs::Prefs { min_drag: 6, ..e.prefs().clone() });
        assert!(e.transform_begin((false, false)));
        e.set_ctrl(true);
        let (c, _) = e.transform_frame().unwrap();
        let mid = (c[0] + c[2]) * 0.5 + Vec2::new(60.0, 13.0);
        let off = |e: &Editor| e.transform_state().unwrap().0.offset;
        let x = |px: f32| Vec2::new(px, 0.0);
        // 3.5 units at once: moved with 3, not with 6; 6.5 units: it moves
        let was = off(&e);
        assert!(e.stroke_begin(mid, PenState::new(1.0, 1.0)));
        e.stroke_to(mid + x(7.0), PenState::new(1.0, 1.01));
        assert_eq!(off(&e), was);
        e.stroke_to(mid + x(13.0), PenState::new(1.0, 1.02));
        assert_ne!(off(&e), was);
        e.stroke_end();
        // 1 at the least: two units and a half move at once (with 3 they wait)
        e.set_prefs(crate::prefs::Prefs { min_drag: 1, ..e.prefs().clone() });
        let was = off(&e);
        assert!(e.stroke_begin(mid, PenState::new(1.0, 5.0)));
        e.stroke_to(mid + x(5.0), PenState::new(1.0, 5.0));
        assert_ne!(off(&e), was);
        e.stroke_end();
    }

    #[test]
    fn a_press_inside_moves_once_far_enough_or_held_long_enough_and_the_rest_after_a_pixel() {
        use crate::editor::{PenState, Viewport};
        let mut e = boxed();
        // two screen pixels a unit: the drag starts at 1 and 3 units (read: 1 and 3 times the
        // display's scale)
        e.set_viewport(Viewport { width: 800.0, height: 600.0, density: 2.0, insets: [0.0; 4] });
        assert!(e.transform_begin((false, false)));
        e.set_ctrl(true);
        let (c, _) = e.transform_frame().unwrap();
        // inside, away from the reference point
        let mid = (c[0] + c[2]) * 0.5 + Vec2::new(60.0, 13.0);
        let off = |e: &Editor| e.transform_state().unwrap().0.offset;
        let whole = |e: &Editor, a: Vec2, b: Vec2| {
            let (pa, pb) = (e.screen_to_canvas(a).unwrap(), e.screen_to_canvas(b).unwrap());
            Vec2::new(pb.x.round() - pa.x.round(), pb.y.round() - pa.y.round())
        };
        let x = |px: f32| Vec2::new(px, 0.0);
        // 2 units at once: not yet; held 50 ms there (2 x 50 x 0.006 = 0.6): not yet
        let was = off(&e);
        assert!(e.stroke_begin(mid, PenState::new(1.0, 1.0)));
        e.stroke_to(mid + x(4.0), PenState::new(1.0, 1.05));
        assert_eq!(off(&e), was);
        // held 300 ms (3.6): it moves, by whole pixels from the press
        e.stroke_to(mid + x(4.0), PenState::new(1.0, 1.3));
        let d = whole(&e, mid, mid + x(4.0));
        assert!(d.x >= 1.0);
        assert_eq!(off(&e), was + d);
        // and goes on from there at once
        e.stroke_to(mid + x(5.0), PenState::new(1.0, 1.31));
        assert_eq!(off(&e), was + whole(&e, mid, mid + x(5.0)));
        e.stroke_end();
        // 2.5 units held 100 ms (1.5): not yet; 3.5 units: at once
        let was = off(&e);
        assert!(e.stroke_begin(mid, PenState::new(1.0, 5.0)));
        e.stroke_to(mid + x(5.0), PenState::new(1.0, 5.1));
        assert_eq!(off(&e), was);
        e.stroke_to(mid + x(7.0), PenState::new(1.0, 5.11));
        assert_eq!(off(&e), was + whole(&e, mid, mid + x(7.0)));
        e.stroke_end();
        // under a unit, held however long: never
        let was = off(&e);
        assert!(e.stroke_begin(mid, PenState::new(1.0, 9.0)));
        e.stroke_to(mid + Vec2::new(1.0, 0.9), PenState::new(1.0, 19.0));
        assert_eq!(off(&e), was);
        e.stroke_end();
        // with Alt the frame's own move: from a screen pixel at once, by the pointer's way
        e.set_held(false, true);
        let was = off(&e);
        assert!(e.stroke_begin(mid, PenState::new(1.0, 20.0)));
        e.stroke_to(mid + x(0.8), PenState::new(1.0, 20.0));
        assert_eq!(off(&e), was);
        e.stroke_to(mid + x(2.0), PenState::new(1.0, 20.0));
        let (pa, pb) = (e.screen_to_canvas(mid).unwrap(), e.screen_to_canvas(mid + x(2.0)).unwrap());
        assert!((off(&e) - was - (pb - pa)).length() < 1e-3, "{:?}", off(&e) - was);
        e.stroke_end();
        e.set_held(false, false);
        // a handle: nothing within a screen pixel of the press, then it scales
        let (c, _) = e.transform_frame().unwrap();
        let scale = |e: &Editor| e.transform_state().unwrap().0.scale;
        let was = scale(&e);
        assert!(e.stroke_begin(c[2], PenState::new(1.0, 30.0)));
        e.stroke_to(c[2] + Vec2::new(0.5, 0.4), PenState::new(1.0, 30.0));
        assert_eq!(scale(&e), was);
        e.stroke_to(c[2] + x(6.0), PenState::new(1.0, 30.0));
        assert!(scale(&e).0 > was.0);
        e.stroke_end();
    }

    #[test]
    fn a_kept_corner_scales_by_the_ratio_along_the_boxs_longer_side() {
        // a 200 x 100 box from (100, 100), its bottom right corner dragged 20 px right (1.1 across)
        // and 50 down (1.5 down): across leads, the box being wider than tall (read)
        let wide = Placement::new([100.0, 100.0, 300.0, 200.0]);
        let p = scaled_by_handle(wide, 4, Vec2::new(320.0, 250.0), true);
        assert!((p.scale.0 - 1.1).abs() < 1e-3 && (p.scale.1 - 1.1).abs() < 1e-3, "{p:?}");
        // 100 x 200: down leads, though across went farther; a square too
        let tall = Placement::new([100.0, 100.0, 200.0, 300.0]);
        let p = scaled_by_handle(tall, 4, Vec2::new(250.0, 320.0), true);
        assert!((p.scale.0 - 1.1).abs() < 1e-3 && (p.scale.1 - 1.1).abs() < 1e-3, "{p:?}");
        let square = Placement::new([100.0, 100.0, 200.0, 200.0]);
        let p = scaled_by_handle(square, 4, Vec2::new(250.0, 210.0), true);
        assert!((p.scale.0 - 1.1).abs() < 1e-3 && (p.scale.1 - 1.1).abs() < 1e-3, "{p:?}");
        // about the reference point (Alt) the same
        let p = scaled_about(wide, 4, Vec2::new(320.0, 250.0), true, Vec2::new(100.0, 100.0));
        assert!((p.scale.0 - 1.1).abs() < 1e-3 && (p.scale.1 - 1.1).abs() < 1e-3, "{p:?}");
        // a turned box by its own sides
        let f = [Vec2::new(100.0, 100.0), Vec2::new(300.0, 100.0), Vec2::new(300.0, 200.0), Vec2::new(100.0, 200.0)];
        let (g, _) = scaled_in_frame(f, f, 4, Vec2::new(320.0, 250.0), true, None).unwrap();
        assert!(g[2].distance(Vec2::new(320.0, 210.0)) < 1e-2, "{g:?}");
        // a side handle keeps its own way
        let p = scaled_by_handle(wide, 5, Vec2::new(250.0, 250.0), true);
        assert!((p.scale.0 - 1.5).abs() < 1e-3 && (p.scale.1 - 1.5).abs() < 1e-3, "{p:?}");
    }
}
