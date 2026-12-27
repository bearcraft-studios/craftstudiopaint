//! The operation tool's object sub tool (measured): a press on a vector line picks it (its control
//! points, a box round its path and a box with handles round it shown), a picked line's control
//! point is dragged (the line runs straight to it from its neighbours; the point shows green), the
//! box moves, scales (its handles, from the opposite side) and turns (the handle above it) the
//! picked lines, each drag one "Edit vector" step; a press on another layer's drawing picks that
//! layer, and a drag on a raster layer's drawing moves its pixels ("Move").

use std::sync::Arc;

use craftstudiopaint_engine::document::{Document, Layer, LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::rulers::Ruler;
use craftstudiopaint_engine::vector::{self, VectorStroke};

use super::acting::{Act, Target};
use super::layering::Picked;
use super::previewing::Seen;
use super::standing::{Stand, past_edges};
use super::{Editor, Snapshot};

/// How far (interface units) a press may land from a line, a point or a handle and still take it.
pub const OBJECT_REACH: f32 = 8.0;
/// How far above the box's top its turning handle sits, interface units.
pub const OBJECT_TURN: f32 = 30.0;

/// What a drag with the object tool is doing.
#[derive(Clone, Debug)]
pub(super) enum ObjDrag {
    /// Control point `k` of line `line`.
    Point { line: usize, k: usize, from: Vec2 },
    /// The picked lines moved.
    Move { from: Vec2 },
    /// Scaled by handle `h` (0..8 round the box from the top left, as the transform's).
    Scale { h: usize, from: Vec2, bounds: (f32, f32, f32, f32) },
    /// Turned about the box's middle.
    Turn { centre: Vec2, from_angle: f32 },
    /// A raster layer's pixels moved, from the layer as it was.
    Pixels { layer: LayerId, from: Vec2, was: Box<craftstudiopaint_engine::document::Layer> },
    /// Several layers moved together, or a folder with what it holds: from where, the screen point
    /// pressed, how far so far, what stands in for the document when they are many and big, and the view a
    /// placed picture among them was last drawn for.
    Layers {
        from: Vec2,
        pressed: Vec2,
        targets: Vec<Target>,
        by: (i32, i32),
        stand: Option<Box<Stand>>,
        drafted: Option<Seen>,
    },
    /// A perspective ruler's handle dragged, from the ruler as it was (its place among the
    /// layer's rulers).
    Perspective { ruler: usize, grab: PerspectiveGrab, from: Vec2, was: Ruler },
    /// The chosen frame folder's corner or side dragged, from its frames as they were.
    Frame { grab: super::frames::FrameGrab, from: Vec2, was: Box<craftstudiopaint_engine::frames::FrameBorder> },
    /// Select area by dragging: the rectangle from where the press was to where the pointer is
    /// (screen pixels), and how its lines change those picked (the selection mode).
    Area { from: Vec2, to: Vec2, mode: u8 },
}

/// How far a Select area by dragging press may move and still count as a press, screen pixels
/// at density 1 (ours, not measured).
const AREA_CLICK: f32 = 3.0;

/// Which of a perspective ruler's handles is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PerspectiveGrab {
    /// Vanishing point `k` (moved freely).
    Point(usize),
    /// The eye level (moved square to itself).
    Level,
    /// Guide `g`'s white handle (the guide turned about its point).
    GuideTurn(usize),
    /// One of guide `g`'s blue handles (its point slid along it).
    GuideSlide(usize),
    /// The cross (the whole ruler moved).
    Move,
}

/// A perspective ruler's handles on the screen (measured with the object tool): a bullseye on
/// each vanishing point; a half-filled disc where the upright line crosses the eye level with a
/// dot each side; on each guide a white circle at its middle with a blue dot each side and a
/// small diamond off it; the cross that moves the whole ruler.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PerspectiveHandles {
    pub points: Vec<Vec2>,
    pub level: Option<(Vec2, [Vec2; 2])>,
    pub guides: Vec<(Vec2, [Vec2; 2], Vec2)>,
    pub mover: Option<Vec2>,
}

/// The handles' spacing (measured at 150 %: the dots 75 px either side of their circle, the
/// diamond 23 px right and down of it, the cross 67 px up and left of the eye level's disc),
/// interface units.
const PERSPECTIVE_DOT: f32 = 75.0 / 1.5;
const PERSPECTIVE_DIAMOND: f32 = 23.0 / 1.5;
const PERSPECTIVE_MOVER: f32 = 67.0 / 1.5;

/// The object tool's drag under way: what it does, the lines as they were and the document
/// before it.
pub(super) struct ObjectDrag {
    pub(super) kind: ObjDrag,
    pub(super) originals: Vec<(usize, Arc<VectorStroke>)>,
    pub(super) before: Snapshot,
}

impl ObjectDrag {
    /// What the canvas shows in the document's place, while anything does.
    pub(super) fn shown(&self) -> Option<&Document> {
        match &self.kind {
            ObjDrag::Layers { stand, .. } => stand.as_deref().map(Stand::shown),
            _ => None,
        }
    }
}

/// The handles' places round a box, as shares of its width and height from its middle (−1..1),
/// clockwise from the top left (as the transform's).
const HANDLES: [(f32, f32); 8] =
    [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)];

/// What the object tool shows on the canvas (screen pixels): the box's corners (top left, top
/// right, bottom right, bottom left), its turning handle, the box round the paths alone, the
/// picked lines' paths and control points, and which point was last pressed.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectFrame {
    pub corners: [Vec2; 4],
    pub turn: Vec2,
    pub inner: [Vec2; 4],
    pub paths: Vec<Vec<Vec2>>,
    pub points: Vec<Vec2>,
    pub chosen: Option<usize>,
    /// Square marks (a focus and its handle, a speed lines' angle handles) and lines between
    /// marks.
    pub squares: Vec<Vec2>,
    pub links: Vec<(Vec2, Vec2)>,
    /// A lines layer's reference: its path and points drawn blue (measured).
    pub reference: bool,
}

/// How far the box with handles stands off the paths' box, interface units (measured 37 px at
/// 150 %).
pub const OBJECT_MARGIN: f32 = 25.0;

impl Editor {
    /// The lines picked by the object tool.
    pub fn picked(&self) -> Option<&Picked> {
        self.picked.as_ref()
    }

    /// Forgets the picked lines (another tool taken up).
    pub fn unpick(&mut self) {
        if self.picked.take().is_some() {
            self.mark_changed();
        }
        self.comic_unpick();
    }

    fn picked_lines(&self) -> Vec<(usize, Arc<VectorStroke>)> {
        let Some(p) = &self.picked else { return Vec::new() };
        let Some(l) = self.document.layer(p.layer) else { return Vec::new() };
        p.lines.iter().filter_map(|i| l.strokes.get(*i).map(|s| (*i, s.clone()))).collect()
    }

    /// The object tool's box and points on the screen (none when nothing is picked).
    pub fn object_frame(&self) -> Option<ObjectFrame> {
        if self.comic_pick().is_some() {
            return self.comic_frame();
        }
        let lines = self.picked_lines();
        let (x0, y0, x1, y1) = lines.iter().filter_map(|(_, s)| s.bounds()).fold(None, |acc, b| {
            Some(match acc {
                None => b,
                Some((a0, a1, a2, a3)) => (b.0.min(a0), b.1.min(a1), b.2.max(a2), b.3.max(a3)),
            })
        })?;
        let m = self.to_screen();
        let at = |x: f32, y: f32| m.apply(Vec2::new(x, y));
        let inner = [at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)];
        // the outer box stands off the paths' box by a margin on the screen
        let k = OBJECT_MARGIN * self.viewport.density / self.zoom().max(1e-3);
        let corners = [at(x0 - k, y0 - k), at(x1 + k, y0 - k), at(x1 + k, y1 + k), at(x0 - k, y1 + k)];
        let top = (corners[0] + corners[1]) * 0.5;
        let side = corners[1] - corners[2];
        let len = side.length().max(1e-3);
        let turn = top + side * (OBJECT_TURN * self.viewport.density / len);
        let paths = lines.iter().map(|(_, s)| s.path.iter().map(|p| at(p.x, p.y)).collect()).collect();
        let mut points = Vec::new();
        let mut chosen = None;
        let pressed = self.picked.as_ref().and_then(|p| p.point);
        for (li, s) in &lines {
            for (k, i) in s.controls().into_iter().enumerate() {
                if pressed == Some((*li, k)) {
                    chosen = Some(points.len());
                }
                if let Some(p) = s.path.get(i) {
                    points.push(at(p.x, p.y));
                }
            }
        }
        Some(ObjectFrame {
            corners,
            turn,
            inner,
            paths,
            points,
            chosen,
            squares: Vec::new(),
            links: Vec::new(),
            reference: false,
        })
    }

    /// The box round the picked lines with its margin (canvas pixels).
    fn picked_box(&self) -> Option<(f32, f32, f32, f32)> {
        let f = self.object_frame()?;
        let inv = self.to_screen().inverse()?;
        let a = inv.apply(f.corners[0]);
        let b = inv.apply(f.corners[2]);
        Some((a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y)))
    }

    /// How a press on a line changes the lines picked: 0 new, 1 add, 2 remove, 3 toggle (the
    /// object tool's Selection mode, measured).
    pub fn object_select_mode(&self) -> u8 {
        self.object_select
    }

    /// The image material's Tiling "+" open (its direction shown).
    pub fn tiling_open(&self) -> bool {
        self.tiling_open
    }

    pub fn toggle_tiling_open(&mut self) {
        self.tiling_open = !self.tiling_open;
        self.mark_changed();
    }

    /// The texture density's "+" open (the second brush's with `dual`): its scale ratio shown under it.
    pub fn texture_plus_open(&self, dual: bool) -> bool {
        self.texture_plus & (1 << u8::from(dual)) != 0
    }

    pub fn toggle_texture_plus(&mut self, dual: bool) {
        self.texture_plus ^= 1 << u8::from(dual);
        self.mark_changed();
    }

    /// The object tool's "Operation of transparent part" section open (its rows shown).
    pub fn transparent_open(&self) -> bool {
        self.transparent_open
    }

    pub fn toggle_transparent_open(&mut self) {
        self.transparent_open = !self.transparent_open;
        self.mark_changed();
    }

    /// Select area by dragging (measured: off at first): a drag from the chosen layer's clear
    /// part draws a rectangle and picks the lines wholly inside it.
    pub fn object_area(&self) -> bool {
        self.object_area
    }

    pub fn set_object_area(&mut self, on: bool) {
        if on != self.object_area {
            self.object_area = on;
            self.mark_changed();
        }
    }

    /// What Select area by dragging picks: 0 layers, 1 objects in this layer (measured: the
    /// one chosen at first), 2 control points.
    pub fn object_area_of(&self) -> u8 {
        self.object_area_of
    }

    pub fn set_object_area_of(&mut self, of: u8) {
        if of <= 2 && of != self.object_area_of {
            self.object_area_of = of;
            self.mark_changed();
        }
    }

    /// The rectangle being dragged out by Select area by dragging, its two corners in screen
    /// pixels (none when no such drag is under way).
    pub fn object_area_rect(&self) -> Option<(Vec2, Vec2)> {
        match self.object_drag.as_ref().map(|d| &d.kind) {
            Some(ObjDrag::Area { from, to, .. }) => Some((*from, *to)),
            _ => None,
        }
    }

    /// Select area by dragging let go: the chosen vector layer's lines wholly inside the
    /// rectangle `a`–`b` (screen pixels) picked by selection mode `mode`; a press that hardly
    /// moved picks the layer drawn there instead, as a press without the setting does.
    fn object_area_done(&mut self, a: Vec2, b: Vec2, mode: u8) {
        if a.distance(b) < AREA_CLICK * self.viewport.density.max(0.1) {
            if let Some(p) = self.screen_to_canvas(a)
                && let Some(id) = self.document.layer_at(p.x.floor() as i32, p.y.floor() as i32)
                && id != self.layer
            {
                self.select_layer(id);
            }
            self.mark_changed();
            return;
        }
        let (lo, hi) = (Vec2::new(a.x.min(b.x), a.y.min(b.y)), Vec2::new(a.x.max(b.x), a.y.max(b.y)));
        let m = self.to_screen();
        let layer = self.layer;
        let inside: Vec<usize> = self
            .document
            .layer(layer)
            .filter(|l| l.kind == LayerKind::Vector && l.visible)
            .map(|l| {
                l.strokes
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| {
                        !s.path.is_empty()
                            && s.path.iter().all(|p| {
                                let q = m.apply(Vec2::new(p.x, p.y));
                                q.x >= lo.x && q.x <= hi.x && q.y >= lo.y && q.y <= hi.y
                            })
                    })
                    .map(|(i, _)| i)
                    .collect()
            })
            .unwrap_or_default();
        let had: Vec<usize> = self.picked.take().filter(|p| p.layer == layer).map(|p| p.lines).unwrap_or_default();
        let lines: Vec<usize> = match mode {
            0 => inside,
            1 => had.iter().copied().chain(inside.into_iter().filter(|i| !had.contains(i))).collect(),
            2 => had.into_iter().filter(|i| !inside.contains(i)).collect(),
            _ => had
                .iter()
                .copied()
                .filter(|i| !inside.contains(i))
                .chain(inside.iter().copied().filter(|i| !had.contains(i)))
                .collect(),
        };
        self.comic_pick = None;
        self.picked = (!lines.is_empty()).then_some(Picked { layer, lines, point: None });
        self.mark_changed();
    }

    pub fn set_object_select_mode(&mut self, mode: u8) {
        if mode <= 3 && mode != self.object_select {
            self.object_select = mode;
            self.mark_changed();
        }
    }

    /// A press with Ctrl held and a drawing tool in hand (measured): the object tool for the
    /// moment, on vector lines only; true when it took the press.
    pub fn object_press_for_now(&mut self, at: Vec2) -> bool {
        let took = self.object_press_with(at, true);
        self.object_for_now |= took;
        took
    }

    /// Ctrl let go: what the object tool picked for the moment goes (measured).
    pub fn object_for_now_done(&mut self) {
        if std::mem::take(&mut self.object_for_now) {
            self.object_release();
            self.unpick();
        }
    }

    /// A press with the object tool at screen point `at`; true when it took it.
    pub fn object_press(&mut self, at: Vec2) -> bool {
        self.object_press_with(at, false)
    }

    /// A press with the object tool: on the picked lines' points, box and handles, on a line
    /// (picked, or added to or taken from those picked by the selection mode or Shift), else
    /// (unless `lines_only`) the layer drawn there.
    fn object_press_with(&mut self, at: Vec2, lines_only: bool) -> bool {
        self.object_press_on(at, lines_only, !lines_only)
    }

    /// The chosen layers, or the chosen folder, taken along from canvas point `p` (screen point `at`)
    /// when one of them is drawn there.
    fn layers_press(&mut self, at: Vec2, p: Vec2) -> bool {
        // (a frame folder alone: its frames are what the tool works)
        if !self.acts_on_several() || (self.others.is_empty() && self.chosen_frame().is_some()) {
            return false;
        }
        let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
        let free = |id: &LayerId| self.document.layer(*id).is_some_and(|l| l.shows() && !l.fixed());
        let mut chosen = self.document.outermost(&self.selected_layers()).into_iter().filter(free);
        if !chosen.any(|id| self.document.drawn_in(id, x, y)) {
            return false;
        }
        let targets = self.acted_on(Act::Move);
        if targets.is_empty() {
            return false;
        }
        self.unpick();
        let stand = Stand::of(&self.document, &targets).map(Box::new);
        let kind = ObjDrag::Layers { from: p, pressed: at, targets, by: (0, 0), stand, drafted: None };
        self.object_start(kind, Vec::new())
    }

    /// [`Editor::object_press_with`]; `several`: the chosen layers go along together.
    fn object_press_on(&mut self, at: Vec2, lines_only: bool, several: bool) -> bool {
        self.end_stroke();
        self.lay_waiting();
        self.object_drag = None;
        self.comic_drag = None;
        self.key_drag = None;
        let Some(p) = self.screen_to_canvas(at) else { return false };
        let reach_screen = self.handle_reach();
        let reach = reach_screen / self.zoom().max(1e-3);
        // the chosen frame folder's corners and sides dragged, a side's wedge sending it out
        // past the canvas's edge (measured)
        if !lines_only && let Some(grab) = self.frame_handle_at(at) {
            if let super::frames::FrameGrab::Wedge(f, i) = grab {
                self.frame_side_out(f, i);
                return true;
            }
            if let Some(was) = self.chosen_frame().cloned() {
                self.object_drag = Some(ObjectDrag {
                    kind: ObjDrag::Frame { grab, from: p, was: Box::new(was) },
                    originals: Vec::new(),
                    before: self.snapshot(),
                });
                return true;
            }
        }
        // the chosen layer's perspective ruler: a vanishing point, or its eye level, dragged; a
        // point or a guide pressed is picked
        if !lines_only && let Some((ruler, grab, was)) = self.perspective_handle_at(at) {
            match grab {
                PerspectiveGrab::Point(k) => self.perspective_pick(super::perspective::PerspectivePick::Point(k)),
                PerspectiveGrab::GuideTurn(g) | PerspectiveGrab::GuideSlide(g) => {
                    self.perspective_pick(super::perspective::PerspectivePick::Guide(g));
                }
                PerspectiveGrab::Level | PerspectiveGrab::Move => {}
            }
            self.object_drag = Some(ObjectDrag {
                kind: ObjDrag::Perspective { ruler, grab, from: p, was },
                originals: Vec::new(),
                before: self.snapshot(),
            });
            return true;
        }
        if !lines_only {
            self.perspective_unpick();
            // a keyed layer's box: its handles, its frame, its drawing
            if self.key_press(at, p) {
                return true;
            }
        }
        // Shift adds the line pressed (measured), as the selection mode's add does
        let mode = if self.held.0 { 1 } else { self.object_select };
        if mode == 0 && several && self.layers_press(at, p) {
            return true;
        }
        if mode != 0 {
            let layer = self.picked.as_ref().map_or(self.layer, |pk| pk.layer);
            let hit = self
                .document
                .layer(layer)
                .filter(|l| l.kind == LayerKind::Vector && l.visible && !l.keyed)
                .and_then(|l| vector::line_at(&l.strokes, p.x, p.y, reach));
            if let Some(line) = hit {
                let mut lines = self.picked.take().map(|pk| pk.lines).unwrap_or_default();
                let had = lines.contains(&line);
                match (mode, had) {
                    (1, false) | (3, false) => lines.push(line),
                    (2, true) | (3, true) => lines.retain(|i| *i != line),
                    _ => {}
                }
                let picked = (!lines.is_empty()).then_some(Picked { layer, lines, point: None });
                if layer != self.layer {
                    self.select_layer(layer);
                }
                self.picked = picked;
                self.mark_changed();
                return true;
            }
        }
        // the picked lines: a control point, a handle, the turning handle, or inside the box
        if self.comic_pick().is_none()
            && let Some(frame) = self.object_frame()
        {
            let lines = self.picked_lines();
            // the nearest control point within reach
            let mut best: Option<(f32, usize, usize)> = None;
            let mut k_all = 0;
            for (li, s) in &lines {
                for k in 0..s.controls().len() {
                    if let Some(d) = frame.points.get(k_all).map(|q| q.distance(at)).filter(|d| *d <= reach_screen)
                        && best.is_none_or(|b| d < b.0)
                    {
                        best = Some((d, *li, k));
                    }
                    k_all += 1;
                }
            }
            if let Some((_, li, k)) = best {
                if let Some(pk) = self.picked.as_mut() {
                    pk.point = Some((li, k));
                }
                return self.object_start(ObjDrag::Point { line: li, k, from: p }, lines);
            }
            // on a picked line itself: it moves (before the handles, which crowd a thin line)
            if lines.iter().any(|(_, s)| s.distance_to(p.x, p.y) <= reach) {
                return self.object_start(ObjDrag::Move { from: p }, lines);
            }
            if frame.turn.distance(at) <= reach_screen * 1.5 {
                let (x0, y0, x1, y1) = self.picked_box().unwrap_or_default();
                let centre = Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                let d = p - centre;
                return self.object_start(ObjDrag::Turn { centre, from_angle: d.y.atan2(d.x) }, lines);
            }
            for (h, (sx, sy)) in HANDLES.iter().enumerate() {
                let [tl, tr, br, bl] = frame.corners;
                let top = tl + (tr - tl) * ((sx + 1.0) / 2.0);
                let bottom = bl + (br - bl) * ((sx + 1.0) / 2.0);
                if (top + (bottom - top) * ((sy + 1.0) / 2.0)).distance(at) <= reach_screen {
                    let bounds = self.picked_box().unwrap_or_default();
                    return self.object_start(ObjDrag::Scale { h, from: p, bounds }, lines);
                }
            }
            if inside_quad(&frame.corners, at) {
                return self.object_start(ObjDrag::Move { from: p }, lines);
            }
        }
        // a balloon, focus or speed lines or an image material: its points, handles or body
        if !lines_only && let Some(took) = self.comic_object_press(at, p) {
            return took;
        }
        // a line of the chosen vector layer, else of the top vector layer with one there, else
        // the top layer drawn there
        let chosen = self.document.layer(self.layer).filter(|l| l.kind == LayerKind::Vector && l.visible && !l.keyed);
        let hit = chosen
            .and_then(|l| vector::line_at(&l.strokes, p.x, p.y, reach).map(|i| (l.id, i)))
            .or_else(|| self.vector_line_at(p, reach));
        if let Some((layer, line)) = hit {
            if layer != self.layer {
                self.select_layer(layer);
            }
            self.comic_pick = None;
            self.picked = Some(Picked { layer, lines: vec![line], point: None });
            self.mark_changed();
            return true;
        }
        let (px, py) = (p.x.floor() as i32, p.y.floor() as i32);
        let own =
            self.document.layer(self.layer).is_some_and(|l| l.visible && !l.keyed && l.pixels.pixel_at(px, py)[3] > 0);
        // Select area by dragging on (measured): a drag from the chosen layer's clear part draws
        // a rectangle; the lines wholly inside are picked when it is let go
        if !lines_only && !own && self.object_area {
            let mode = if self.held.0 { 1 } else { self.object_select };
            if mode == 0 {
                self.unpick();
            }
            return self.object_start(ObjDrag::Area { from: at, to: at, mode }, Vec::new());
        }
        self.unpick();
        if lines_only {
            return false;
        }
        // the chosen layer's drawing, else the top layer drawn there (it is chosen); a raster
        // layer's drawing is dragged along
        let id = if own { Some(self.layer) } else { self.document.layer_at(px, py) };
        let Some(id) = id else { return false };
        if id != self.layer {
            self.select_layer(id);
        }
        // a layer its keyframes move: its key is dragged, not its pixels
        if self.document.layer(id).is_some_and(|l| l.keyed) {
            self.key_press_drawing(p);
            return true;
        }
        match self.document.layer(id).filter(|l| l.kind == LayerKind::Raster && !l.locked).cloned() {
            Some(was) => self.object_start(ObjDrag::Pixels { layer: id, from: p, was: Box::new(was) }, Vec::new()),
            None => true,
        }
    }

    /// The top shown vector layer's line within `reach` of canvas point `p`.
    fn vector_line_at(&self, p: Vec2, reach: f32) -> Option<(LayerId, usize)> {
        self.document
            .all()
            .into_iter()
            .rev()
            .filter(|l| l.kind == LayerKind::Vector && l.visible && !l.keyed)
            .find_map(|l| vector::line_at(&l.strokes, p.x, p.y, reach).map(|i| (l.id, i)))
    }

    fn object_start(&mut self, kind: ObjDrag, originals: Vec<(usize, Arc<VectorStroke>)>) -> bool {
        self.object_drag = Some(ObjectDrag { kind, originals, before: self.snapshot() });
        true
    }

    /// The object tool's drag goes on to screen point `at`.
    pub fn object_to(&mut self, at: Vec2) {
        if self.key_dragging() {
            self.key_drag_to(at);
            return;
        }
        if self.comic_dragging() {
            self.comic_object_to(at);
            return;
        }
        if let Some(ObjectDrag { kind: ObjDrag::Area { to, .. }, .. }) = self.object_drag.as_mut() {
            *to = at;
            self.mark_changed();
            return;
        }
        let Some(p) = self.screen_to_canvas(at) else { return };
        let Some(d) = self.object_drag.as_ref() else { return };
        if let ObjDrag::Perspective { ruler, grab, from, was } = &d.kind {
            let moved = match *grab {
                PerspectiveGrab::Point(k) => {
                    let to = match was {
                        Ruler::Perspective { points, .. } => points.get(k).map_or(p, |q| *q + (p - *from)),
                        _ => p,
                    };
                    // with the eye level fixed a point on it slides along it
                    was.with_point_moved(k, was.point_drag_to(k, to))
                }
                // a fixed eye level stays where it is
                PerspectiveGrab::Level if was.level_fixed() => was.clone(),
                PerspectiveGrab::Level => {
                    // square to the eye level
                    let way = was.eye_level().map_or(Vec2::new(1.0, 0.0), |(_, u)| u);
                    let d = p - *from;
                    was.with_eye_level_moved(-way.y * d.x + way.x * d.y)
                }
                // with the eye level fixed its point slides along it
                PerspectiveGrab::GuideTurn(g) => was.with_guide_turned(g, p),
                PerspectiveGrab::GuideSlide(g) => match was {
                    Ruler::Perspective { points, guides, .. } => {
                        let vp = guides.get(g).and_then(|(k, _)| points.get(usize::from(*k))).copied().unwrap_or(p);
                        was.with_point_along_guide(g, vp + (p - *from))
                    }
                    _ => was.clone(),
                },
                PerspectiveGrab::Move => was.moved_by(p - *from),
            };
            let id = self.layer;
            if let Some(slot) = self.document.layer_mut(id).and_then(|l| l.rulers.get_mut(*ruler)) {
                *slot = moved;
            }
            self.changed();
            return;
        }
        if let ObjDrag::Frame { grab, from, was } = &d.kind {
            let (grab, delta, was) = (*grab, p - *from, was.clone());
            self.frame_moved(&was, grab, delta);
            return;
        }
        if let ObjDrag::Pixels { from, .. } | ObjDrag::Layers { from, .. } = &d.kind {
            let (dx, dy) = ((p.x - from.x).round() as i32, (p.y - from.y).round() as i32);
            self.waiting.moved = Some((dx, dy));
            (self.moves.1, self.moves.2) = (dx, dy);
            self.changed();
            return;
        }
        let Some(layer) = self.picked.as_ref().map(|x| x.layer) else { return };
        let changed: Vec<(usize, VectorStroke)> = match &d.kind {
            ObjDrag::Point { line, k, from } => d
                .originals
                .iter()
                .filter(|(i, _)| i == line)
                .map(|(i, s)| (*i, s.with_control_moved(*k, p.x - from.x, p.y - from.y)))
                .collect(),
            ObjDrag::Move { from } => {
                let (dx, dy) = (p.x - from.x, p.y - from.y);
                d.originals.iter().map(|(i, s)| (*i, s.mapped(|x, y| (x + dx, y + dy), 1.0))).collect()
            }
            ObjDrag::Scale { h, from, bounds } => {
                let (x0, y0, x1, y1) = *bounds;
                let (sx, sy) = HANDLES.get(*h).copied().unwrap_or((0.0, 0.0));
                // the opposite side stays; this side follows the pointer
                let (ax, ay) = (if sx < 0.0 { x1 } else { x0 }, if sy < 0.0 { y1 } else { y0 });
                let (w, hgt) = ((x1 - x0).max(1e-3), (y1 - y0).max(1e-3));
                let kx = if sx == 0.0 { 1.0 } else { ((w + (p.x - from.x) * sx) / w).max(0.01) };
                let ky = if sy == 0.0 { 1.0 } else { ((hgt + (p.y - from.y) * sy) / hgt).max(0.01) };
                let width = if self.object_thickness { (kx * ky).sqrt() } else { 1.0 };
                d.originals
                    .iter()
                    .map(|(i, s)| (*i, s.mapped(|x, y| (ax + (x - ax) * kx, ay + (y - ay) * ky), width)))
                    .collect()
            }
            ObjDrag::Pixels { .. }
            | ObjDrag::Layers { .. }
            | ObjDrag::Perspective { .. }
            | ObjDrag::Frame { .. }
            | ObjDrag::Area { .. } => Vec::new(),
            ObjDrag::Turn { centre, from_angle } => {
                let v = p - *centre;
                let a = v.y.atan2(v.x) - from_angle;
                let (sn, cs) = a.sin_cos();
                let c = *centre;
                d.originals
                    .iter()
                    .map(|(i, s)| {
                        (
                            *i,
                            s.mapped(
                                |x, y| (c.x + (x - c.x) * cs - (y - c.y) * sn, c.y + (x - c.x) * sn + (y - c.y) * cs),
                                1.0,
                            ),
                        )
                    })
                    .collect()
            }
        };
        if let Some(l) = self.document.layer_mut(layer) {
            for (i, s) in changed {
                if let Some(slot) = l.strokes.get_mut(i) {
                    *slot = Arc::new(s);
                }
            }
        }
        // (drawn with the next frame, however many places the pointer sends until then)
        self.waiting.drawn = Some(layer);
        self.changed();
    }

    /// The layer, or the layers, the object tool drags shown moved by `to` from where they were.
    pub(super) fn lay_move(&mut self, to: (i32, i32)) {
        let seen = self.adjust_seen();
        match self.object_drag.as_mut() {
            Some(ObjectDrag { kind: ObjDrag::Pixels { layer, was, .. }, .. }) => {
                self.document.shift_pixels(*layer, was, to.0, to.1, self.on_mask);
            }
            Some(ObjectDrag { kind: ObjDrag::Layers { targets, by, stand, drafted, .. }, before, .. }) => {
                *by = to;
                if let Some(stand) = stand {
                    stand.lay(&|r, _| r.shifted_shown(to.0, to.1));
                    return;
                }
                // (their pictures alone: what draws them follows when it lifts)
                for t in targets.iter() {
                    let Some(was) = before.document.layer(t.layer) else { continue };
                    let had = self.document.layer(t.layer).map(|l| l.pixels.clone());
                    self.document.shift_pixels(t.layer, was, to.0, to.1, !t.own);
                    // (what of a placed picture lay past the canvas's edge comes in: a draft of it, as
                    // when it is dragged alone)
                    if t.own
                        && past_edges(was)
                        && let (Some(mut m), Some(had), Some(l)) =
                            (was.material.clone(), had, self.document.layer_mut(t.layer))
                    {
                        m.centre = m.centre + Vec2::new(to.0 as f32, to.1 as f32);
                        l.pixels = m.draft(&had, seen.area, seen.shrink);
                        *drafted = Some(seen);
                    }
                }
            }
            _ => {}
        }
    }

    /// The layer whose lines are dragged, as it was before.
    pub(super) fn lines_dragged_was(&self) -> Option<&Layer> {
        let d = self.object_drag.as_ref().filter(|d| !d.originals.is_empty())?;
        d.before.document.layer(self.picked.as_ref()?.layer)
    }

    /// How far the layers dragged together are, when a draft among them was made for another view of the
    /// canvas.
    pub(super) fn moved_draft_is_old(&self) -> Option<(i32, i32)> {
        let Some(ObjectDrag { kind: ObjDrag::Layers { by, drafted: Some(seen), .. }, .. }) = &self.object_drag else {
            return None;
        };
        (*seen != self.adjust_seen()).then_some(*by)
    }

    /// Something else begins while layers are dragged together: they are let go where they are.
    pub(super) fn moved_let_go(&mut self) {
        if !matches!(self.object_drag, Some(ObjectDrag { kind: ObjDrag::Layers { .. }, .. })) {
            return;
        }
        self.lay_waiting();
        match self.object_drag.take() {
            Some(ObjectDrag { kind: ObjDrag::Layers { targets, by: (0, 0), .. }, before, .. }) => {
                targets_put_back(&targets, &before.document, &mut self.document);
                self.mark_changed();
            }
            d => {
                self.object_drag = d;
                self.object_release();
            }
        }
    }

    /// The layers dragged together put into `doc` as they were before.
    pub(super) fn moved_put_back(&self, doc: &mut Document) {
        let Some(ObjectDrag { kind: ObjDrag::Layers { targets, .. }, before, .. }) = &self.object_drag else { return };
        targets_put_back(targets, &before.document, doc);
    }

    /// The layers dragged together let go: moved for good, or, when they were only pressed, the press worked
    /// as one on whatever lies there.
    fn layers_released(&mut self, pressed: Vec2, targets: &[Target], by: (i32, i32), before: Snapshot) {
        if by == (0, 0) {
            targets_put_back(targets, &before.document, &mut self.document);
            self.object_press_on(pressed, false, false);
            self.object_release();
            return;
        }
        for t in targets {
            self.shift_target(&before.document, *t, by.0, by.1);
        }
        self.moves.0 = self.moves.0.wrapping_add(1);
        self.history.record(before, "Move".to_owned());
        self.edits += 1;
        self.changed();
    }

    /// The object tool's drag ends: one undo step when it changed anything.
    pub fn object_release(&mut self) {
        if self.key_dragging() {
            self.key_release();
            return;
        }
        if self.comic_dragging() {
            self.comic_object_release();
            return;
        }
        self.lay_waiting();
        let Some(d) = self.object_drag.take() else { return };
        self.mark_changed();
        if let ObjDrag::Area { from, to, mode } = d.kind {
            self.object_area_done(from, to, mode);
            return;
        }
        if let ObjDrag::Layers { pressed, targets, by, .. } = &d.kind {
            self.layers_released(*pressed, targets, *by, d.before);
            return;
        }
        if d.before.document != self.document {
            // measured: a vector line's changes are "Edit vector", a layer's pixels moved "Move"
            let name = match d.kind {
                ObjDrag::Pixels { .. } => "Move",
                ObjDrag::Perspective { .. } => "Perspective ruler",
                ObjDrag::Frame { .. } => "Edit frame border",
                _ => "Edit vector",
            };
            if matches!(d.kind, ObjDrag::Pixels { .. }) {
                self.moves.0 = self.moves.0.wrapping_add(1);
            }
            self.history.record(d.before, name.to_owned());
            self.edits += 1;
            self.changed();
        }
    }

    /// The chosen layer's perspective ruler's handle under screen point `at`: the ruler's place,
    /// the handle and the ruler as it is.
    fn perspective_handle_at(&self, at: Vec2) -> Option<(usize, PerspectiveGrab, Ruler)> {
        let reach = self.handle_reach();
        let m = self.to_screen();
        let layer = self.document.layer(self.layer)?;
        let (i, r) = layer.rulers.iter().enumerate().find(|(_, r)| matches!(r, Ruler::Perspective { .. }))?;
        let h = self.perspective_handles();
        let near = |q: &Vec2| q.distance(at) <= reach;
        let grab = if let Some(k) = h.points.iter().position(near) {
            Some(PerspectiveGrab::Point(k))
        } else if h.mover.as_ref().is_some_and(near) {
            Some(PerspectiveGrab::Move)
        } else if let Some(g) = h.guides.iter().position(|(c, _, _)| near(c)) {
            Some(PerspectiveGrab::GuideTurn(g))
        } else if let Some(g) = h.guides.iter().position(|(_, dots, _)| dots.iter().any(near)) {
            Some(PerspectiveGrab::GuideSlide(g))
        } else if h.level.as_ref().is_some_and(|(c, dots)| near(c) || dots.iter().any(near)) {
            Some(PerspectiveGrab::Level)
        } else {
            let (o, way) = r.eye_level()?;
            let line = Ruler::Line { a: m.apply(o), b: m.apply(o + way * 100.0) };
            (line.distance(at) <= reach / 2.0).then_some(PerspectiveGrab::Level)
        };
        grab.map(|g| (i, g, r.clone()))
    }

    /// The chosen layer's perspective ruler's handles on the screen (see
    /// [`PerspectiveHandles`]).
    pub fn perspective_handles(&self) -> PerspectiveHandles {
        let m = self.to_screen();
        let density = self.viewport.density.max(0.1);
        let Some(r) = self
            .document
            .layer(self.layer)
            .and_then(|l| l.rulers.iter().find(|r| matches!(r, Ruler::Perspective { .. })))
        else {
            return PerspectiveHandles::default();
        };
        let Ruler::Perspective { points, guides, .. } = r else { return PerspectiveHandles::default() };
        let unit = |v: Vec2| {
            let l = v.length();
            if l > 1e-6 { v * (1.0 / l) } else { Vec2::new(1.0, 0.0) }
        };
        let mut out = PerspectiveHandles { points: points.iter().map(|q| m.apply(*q)).collect(), ..Default::default() };
        // the eye level's handle where the upright line crosses it (between the first two points
        // with three)
        let crossing = r.upright().map(|(o, _)| o).or_else(|| match points.as_slice() {
            [a, b, ..] => Some((*a + *b) * 0.5),
            _ => None,
        });
        if let (Some(c), Some((o, way))) = (crossing, r.eye_level()) {
            let c = m.apply(c);
            let along = unit(m.apply(o + way * 100.0) - m.apply(o)) * (PERSPECTIVE_DOT * density);
            out.level = Some((c, [c - along, c + along]));
            out.mover = Some(c - Vec2::new(PERSPECTIVE_MOVER, PERSPECTIVE_MOVER) * density);
        }
        for (k, g) in guides {
            let Some(vp) = points.get(usize::from(*k)) else { continue };
            let (a, b) = (m.apply(*vp), m.apply(*g));
            let c = (a + b) * 0.5;
            let along = unit(b - a) * (PERSPECTIVE_DOT * density);
            let diamond = c + Vec2::new(PERSPECTIVE_DIAMOND, PERSPECTIVE_DIAMOND) * density;
            out.guides.push((c, [c - along, c + along], diamond));
        }
        out
    }

    /// Whether scaling the picked lines changes their thickness too (the tool settings' row).
    pub fn object_thickness(&self) -> bool {
        self.object_thickness
    }

    pub fn set_object_thickness(&mut self, on: bool) {
        self.object_thickness = on;
        self.mark_changed();
    }

    /// Changes every picked line by `f` as one "Edit vector" step (its colour or size from the
    /// tool settings).
    pub fn edit_picked_lines(&mut self, f: impl Fn(&mut VectorStroke)) -> bool {
        let Some(p) = self.picked.clone() else { return false };
        self.name_step("Edit vector");
        self.edit_document(None, |e| {
            let Some(l) = e.document.layer_mut(p.layer) else { return false };
            let mut changed = false;
            for i in &p.lines {
                if let Some(s) = l.strokes.get_mut(*i) {
                    let mut line = (**s).clone();
                    f(&mut line);
                    if line != **s {
                        *s = Arc::new(line);
                        changed = true;
                    }
                }
            }
            if changed {
                e.document.redraw(p.layer);
            }
            changed
        })
    }

    /// Deletes the picked lines from their layer, its other lines kept, as one "Delete" step;
    /// the picks let go (Edit › Delete with lines picked and nothing selected).
    pub fn delete_picked_lines(&mut self) -> bool {
        let Some(p) = self.picked.clone().filter(|p| !p.lines.is_empty()) else { return false };
        self.name_step("Delete");
        self.edit_document(None, |e| {
            let Some(l) = e.document.layer_mut(p.layer).filter(|l| !l.fixed()) else { return false };
            let before = l.strokes.len();
            let mut i = 0;
            l.strokes.retain(|_| {
                i += 1;
                !p.lines.contains(&(i - 1))
            });
            if l.strokes.len() == before {
                return false;
            }
            e.document.redraw(p.layer);
            e.picked = None;
            true
        })
    }

    /// Whether a drag with the object tool is under way.
    pub fn object_dragging(&self) -> bool {
        self.object_drag.is_some() || self.comic_dragging() || self.key_dragging()
    }
}

/// The pictures and masks of `targets` in `doc` as `was` has them.
fn targets_put_back(targets: &[Target], was: &Document, doc: &mut Document) {
    for t in targets {
        if let (Some(was), Some(l)) = (was.layer(t.layer), doc.layer_mut(t.layer)) {
            l.pixels = was.pixels.clone();
            l.mask.clone_from(&was.mask);
        }
    }
}

/// Whether `p` is inside the four-cornered shape `q`.
pub(super) fn inside_quad(q: &[Vec2; 4], p: Vec2) -> bool {
    let mut sign = 0.0f32;
    for i in 0..4 {
        let (Some(&a), Some(&b)) = (q.get(i), q.get((i + 1) % 4)) else { continue };
        let c = (b - a).cross(p - a);
        if c.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = c.signum();
        } else if c.signum() != sign {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::PenState;
    use craftstudiopaint_engine::document::Document;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(200, 200, 72));
        e.set_viewport(crate::editor::Viewport { width: 200.0, height: 200.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        e
    }

    fn line(e: &mut Editor, from: Vec2, to: Vec2) {
        e.select_tool_named("Pen");
        let pen = |t: f64| PenState::new(1.0, t);
        let a = e.to_screen().apply(from);
        let b = e.to_screen().apply(to);
        e.stroke_begin_as(a, pen(0.0), false);
        for k in 1..=20 {
            e.stroke_to(a.lerp(b, k as f32 / 20.0), pen(f64::from(k) * 0.01));
        }
        e.stroke_end();
    }

    #[test]
    fn a_press_picks_a_vector_line_and_its_box_moves_it() {
        let mut e = editor();
        e.add_vector_layer();
        line(&mut e, Vec2::new(20.0, 100.0), Vec2::new(180.0, 100.0));
        let id = e.layer();
        let m = e.to_screen();
        // a press beside it picks nothing, on it picks it
        assert!(!e.object_press(m.apply(Vec2::new(100.0, 160.0))) || e.picked().is_none());
        assert!(e.object_press(m.apply(Vec2::new(100.0, 101.0))));
        e.object_release();
        assert_eq!(e.picked().map(|p| (p.layer, p.lines.clone())), Some((id, vec![0])));
        let f = e.object_frame().unwrap();
        assert!(f.points.len() >= 2);
        // dragged from inside the box off the line, down 30: the line moves with it, as one step
        let steps = e.history_done();
        assert!(e.object_press(m.apply(Vec2::new(100.0, 115.0))));
        e.object_to(m.apply(Vec2::new(100.0, 145.0)));
        e.object_release();
        let y = e.document().layer(id).unwrap().strokes[0].path[0].y;
        assert!((y - 130.0).abs() < 1.0, "{y}");
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Edit vector"));
        assert!(e.undo());
        let y = e.document().layer(id).unwrap().strokes[0].path[0].y;
        assert!((y - 100.0).abs() < 1.0, "{y}");
    }

    #[test]
    fn a_control_point_dragged_bends_the_line() {
        let mut e = editor();
        e.add_vector_layer();
        line(&mut e, Vec2::new(20.0, 100.0), Vec2::new(180.0, 100.0));
        let id = e.layer();
        let m = e.to_screen();
        assert!(e.object_press(m.apply(Vec2::new(100.0, 100.0))));
        e.object_release();
        // the line's last control point is its end; drag it down 40
        let end = *e.object_frame().unwrap().points.last().unwrap();
        assert!(e.object_press(end));
        e.object_to(end + Vec2::new(0.0, 40.0));
        e.object_release();
        let s = &e.document().layer(id).unwrap().strokes[0];
        let (first, last) = (s.path[0], s.path[s.path.len() - 1]);
        assert!((first.y - 100.0).abs() < 1.0 && (last.y - 140.0).abs() < 1.5, "{} {}", first.y, last.y);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Edit vector"));
        let f = e.object_frame().unwrap();
        assert_eq!(f.chosen, Some(f.points.len() - 1));
    }

    #[test]
    fn several_lines_are_picked_with_shift_or_the_selection_mode() {
        let mut e = editor();
        e.add_vector_layer();
        line(&mut e, Vec2::new(20.0, 60.0), Vec2::new(180.0, 60.0));
        line(&mut e, Vec2::new(20.0, 120.0), Vec2::new(180.0, 120.0));
        line(&mut e, Vec2::new(20.0, 170.0), Vec2::new(180.0, 170.0));
        let m = e.to_screen();
        assert!(e.object_press(m.apply(Vec2::new(100.0, 60.0))));
        e.object_release();
        // Shift adds (measured): one box round both
        e.set_held(true, false);
        assert!(e.object_press(m.apply(Vec2::new(100.0, 120.0))));
        e.set_held(false, false);
        assert_eq!(e.picked().map(|p| p.lines.clone()), Some(vec![0, 1]));
        let f = e.object_frame().unwrap();
        assert!(f.inner[0].y < m.apply(Vec2::new(0.0, 61.0)).y && f.inner[2].y > m.apply(Vec2::new(0.0, 119.0)).y);
        // remove takes one out, toggle turns one over
        e.set_object_select_mode(2);
        assert!(e.object_press(m.apply(Vec2::new(100.0, 60.0))));
        assert_eq!(e.picked().map(|p| p.lines.clone()), Some(vec![1]));
        e.set_object_select_mode(3);
        assert!(e.object_press(m.apply(Vec2::new(100.0, 170.0))));
        assert!(e.object_press(m.apply(Vec2::new(100.0, 120.0))));
        assert_eq!(e.picked().map(|p| p.lines.clone()), Some(vec![2]));
        // the picked lines move together as one step
        e.set_object_select_mode(1);
        assert!(e.object_press(m.apply(Vec2::new(100.0, 60.0))));
        e.set_object_select_mode(0);
        let steps = e.history_done();
        assert!(e.object_press(m.apply(Vec2::new(100.0, 90.0))));
        e.object_to(m.apply(Vec2::new(100.0, 80.0)));
        e.object_release();
        let id = e.layer();
        let ys: Vec<f32> = e.document().layer(id).unwrap().strokes.iter().map(|s| s.path[0].y).collect();
        assert!((ys[0] - 50.0).abs() < 1.0 && (ys[1] - 120.0).abs() < 1.0 && (ys[2] - 160.0).abs() < 1.0, "{ys:?}");
        assert_eq!(e.history_done(), steps + 1);
    }

    #[test]
    fn select_area_by_dragging_picks_the_lines_wholly_inside() {
        use crate::panels::{self, Control, operation_item as op};
        let mut e = editor();
        e.add_vector_layer();
        line(&mut e, Vec2::new(20.0, 60.0), Vec2::new(180.0, 60.0));
        line(&mut e, Vec2::new(20.0, 120.0), Vec2::new(180.0, 120.0));
        line(&mut e, Vec2::new(20.0, 170.0), Vec2::new(180.0, 170.0));
        let m = e.to_screen();
        let at = |x: f32, y: f32| m.apply(Vec2::new(x, y));
        // off at first (measured): a drag from nothing does nothing
        assert!(!e.object_area());
        assert!(!e.object_press(at(10.0, 40.0)));
        assert!(e.object_area_rect().is_none() && e.picked().is_none());
        // the section folded at first; open, its rows with Select area by dragging off and
        // its choices greyed, "Objects in this layer" chosen
        let ids = |e: &Editor| panels::operation_rows(e, 0).iter().map(|r| r.item).collect::<Vec<_>>();
        assert!(!ids(&e).contains(&op::T_AREA));
        panels::toggle_plus(&mut e, op::TRANSPARENT);
        let rows = panels::operation_rows(&e, 0);
        let row = |id| rows.iter().find(|r| r.item == id).unwrap();
        assert_eq!(row(op::T_AREA).control, Control::Toggle { on: false });
        assert!(row(op::T_AREA).enabled && !row(op::T_AREA_OF).enabled);
        assert!(matches!(row(op::T_AREA_OF).control, Control::Radio { selected: 1, .. }));
        assert!(!row(op::T_SWITCH).enabled && row(op::T_CAMERA).under == Some(true));
        assert!(panels::set_property(&mut e, op::T_AREA, 1.0) && e.object_area());
        assert!(panels::find_row(&e, op::T_AREA_OF).unwrap().enabled);
        // on: the drag draws a rectangle; let go, the two lines wholly inside are picked
        assert!(e.object_press(at(10.0, 40.0)));
        e.object_to(at(190.0, 140.0));
        let (a, b) = e.object_area_rect().unwrap();
        assert!(a.distance(at(10.0, 40.0)) < 0.01 && b.distance(at(190.0, 140.0)) < 0.01);
        let steps = e.history_done();
        e.object_release();
        assert!(e.object_area_rect().is_none());
        assert_eq!(e.picked().map(|p| p.lines.clone()), Some(vec![0, 1]));
        assert_eq!(e.history_done(), steps, "picking is not a step");
        // Shift adds the lines inside, as a press does
        e.set_held(true, false);
        assert!(e.object_press(at(10.0, 150.0)));
        e.object_to(at(190.0, 190.0));
        e.object_release();
        e.set_held(false, false);
        assert_eq!(e.picked().map(|p| p.lines.clone()), Some(vec![0, 1, 2]));
        // a line only partly inside is not picked; a new area drops the line picked before
        // (pressed outside its box: inside the box the press moves it)
        e.unpick();
        assert!(e.object_press(at(100.0, 170.0)));
        e.object_release();
        assert_eq!(e.picked().map(|p| p.lines.clone()), Some(vec![2]));
        assert!(e.object_press(at(50.0, 40.0)));
        assert!(e.picked().is_none());
        e.object_to(at(190.0, 190.0));
        e.object_release();
        assert!(e.picked().is_none());
        // the box of picked lines still moves them (a press inside it is not a new area)
        assert!(e.object_press(at(100.0, 60.0)));
        e.object_release();
        assert!(e.object_press(at(100.0, 80.0)));
        assert!(e.object_area_rect().is_none());
        e.object_release();
        // off again, a drag from nothing does nothing
        assert!(panels::set_property(&mut e, op::T_AREA, 0.0) && !e.object_area());
        e.unpick();
        assert!(!e.object_press(at(10.0, 40.0)));
        assert!(e.object_area_rect().is_none());
    }

    #[test]
    fn ctrl_with_a_drawing_tool_picks_a_line_for_the_moment() {
        let mut e = editor();
        e.add_vector_layer();
        line(&mut e, Vec2::new(20.0, 100.0), Vec2::new(180.0, 100.0));
        let m = e.to_screen();
        // on nothing: no layer is picked or moved (measured)
        let id = e.layer();
        assert!(!e.object_press_for_now(m.apply(Vec2::new(100.0, 160.0))));
        assert_eq!(e.layer(), id);
        assert!(e.object_press_for_now(m.apply(Vec2::new(100.0, 100.0))));
        e.object_release();
        assert!(e.picked().is_some());
        // Ctrl let go: the box goes, no step made
        let steps = e.history_done();
        e.object_for_now_done();
        assert!(e.picked().is_none() && e.history_done() == steps);
    }

    #[test]
    fn a_drag_on_a_raster_layers_drawing_moves_it() {
        let mut e = editor();
        let id = e.layer();
        if let Some(l) = e.document.layer_mut(id) {
            for x in 50..60 {
                l.pixels.set_pixel(x, 50, [0, 0, 0, 255]);
            }
        }
        let m = e.to_screen();
        assert!(e.object_press(m.apply(Vec2::new(55.5, 50.5))));
        e.object_to(m.apply(Vec2::new(75.5, 60.5)));
        e.object_release();
        let l = e.document().layer(id).unwrap();
        assert_eq!((l.pixels.pixel(55, 50)[3], l.pixels.pixel(75, 60)[3]), (0, 255));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Move"));
        // a press on nothing picks nothing and moves nothing
        assert!(!e.object_press(m.apply(Vec2::new(150.5, 150.5))));
    }
}
