//! The object tool on balloons, focus and speed lines and image materials (measured): a press on
//! a balloon picks it (its control points, its tails' points, a box round it with handles and a
//! turning handle shown) and a drag on it moves it with its tails and the texts in it; a control
//! point dragged bends the outline there alone (the texts stay); a handle scales it from the
//! opposite side and the turning handle turns it, the texts keeping their place from its middle.
//! Focus lines show their reference's points, the focus (dragged alone: the lines run from it)
//! and a handle setting the first line's direction; speed lines their reference's points and two
//! handles setting the lines' angle (each turning about the other). An image material is dragged
//! by its picture and scaled by its handles, keeping its proportions when the row says so.

use craftstudiopaint_engine::comic::{self, Balloon, StreamKind, Streams};
use craftstudiopaint_engine::document::{Layer, LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::image_layer::ImageMaterial;
use craftstudiopaint_engine::text::TextBox;

use super::object::{OBJECT_MARGIN, OBJECT_TURN, ObjectFrame};
use super::previewing::Seen;
use super::{Editor, Snapshot};

/// How far the speed lines' angle handles stand either side of the reference's middle, interface
/// units (measured: 100 px at 150 %).
pub const SPEED_HANDLE: f32 = 100.0 / 1.5;

/// What the object tool has picked besides vector lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComicPick {
    /// Balloon `index` of balloon layer `layer`, and its point last pressed.
    Balloon { layer: LayerId, index: usize, point: Option<usize> },
    /// A focus or speed lines layer.
    Streams { layer: LayerId },
    /// An image material layer.
    Image { layer: LayerId },
}

impl ComicPick {
    fn layer(self) -> LayerId {
        match self {
            ComicPick::Balloon { layer, .. } | ComicPick::Streams { layer } | ComicPick::Image { layer } => layer,
        }
    }
}

/// What a drag on the picked thing holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    /// A balloon's control point `k` (its outline's, then its tails': see [`balloon_points`]).
    Point(usize),
    /// The whole thing moved.
    Move,
    /// Scaled by handle `h` (0..8 clockwise from the top left).
    Scale(usize),
    /// Turned about the box's middle.
    Turn,
    /// The focus lines' focus.
    Focus,
    /// The focus lines' direction handle.
    Direction,
    /// The speed lines' angle handle: the second (else the first), turning about the other.
    Angle(bool),
    /// Nothing on the canvas: a slider of the image's rows.
    Slider,
}

/// The object tool's drag on a balloon, lines or image (or a slider's of an image's rows): what it holds,
/// where it began (canvas), the layer as it was, the box then, the texts moving with a balloon and the
/// document before.
pub(super) struct ComicDrag {
    grab: Grab,
    from: Vec2,
    was: Box<Layer>,
    bounds: (f32, f32, f32, f32),
    texts: Vec<usize>,
    before: Snapshot,
    /// The layer's picture is a draft, no finer than this shows it.
    draft: Option<Seen>,
}

/// A picked thing's control points, its marks, the links between marks and its paths (canvas).
type PickPoints = (Vec<Vec2>, Vec<Vec2>, Vec<(Vec2, Vec2)>, Vec<Vec<Vec2>>);

/// A drag's map of points, its scales across and down and its turn (radians).
type DragMap = (Box<dyn Fn(Vec2) -> Vec2>, f32, f32, f32);

/// The handles' places round a box as shares from its middle, clockwise from the top left.
const HANDLES: [(f32, f32); 8] =
    [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)];

/// A balloon's control points as the object tool shows them: its outline's, then its tails' (the
/// press first, the tip last).
fn balloon_points(b: &Balloon) -> Vec<Vec2> {
    let mut v = b.controls();
    v.extend(b.tail_controls().into_iter().map(|(_, _, p)| p));
    v
}

/// Balloon `b` with its point `k` (as [`balloon_points`] counts) moved to `to`.
fn balloon_point_moved(b: &Balloon, k: usize, to: Vec2) -> Balloon {
    let n = b.controls().len();
    if k < n {
        return b.with_control_moved(k, to);
    }
    match b.tail_controls().get(k - n) {
        Some(&(t, i, _)) => b.with_tail_point_moved(t, i, to),
        None => b.clone(),
    }
}

/// The middle of a balloon's outline's bounds.
fn middle(b: &Balloon) -> Vec2 {
    b.middle()
}

/// A text's middle (its box's), canvas pixels.
pub(super) fn text_middle(t: &TextBox, dpi: u32) -> Vec2 {
    let [x0, y0, x1, y1] = t.bounds(dpi);
    Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0)
}

/// The bounds of points `pts` (x0, y0, x1, y1).
fn bounds_of(pts: &[Vec2]) -> Option<(f32, f32, f32, f32)> {
    comic::bounds(pts)
}

/// The focus lines' direction handle (measured: on the first line's direction from the focus, as
/// far out as the reference's larger half axis).
fn direction_handle(s: &Streams) -> Vec2 {
    let c = s.focus_point();
    let a = s.first_direction();
    let reach = match bounds_of(&s.outline()) {
        Some((x0, y0, x1, y1)) => ((x1 - x0) / 2.0).max((y1 - y0) / 2.0),
        None => s.radii.x.max(s.radii.y),
    };
    c + Vec2::new(a.cos(), a.sin()) * reach
}

/// The speed lines' reference path (a curve through its points with Make curve, else straight).
fn speed_path(s: &Streams) -> Vec<Vec2> {
    if s.curve { comic::open_spline(&s.points) } else { s.points.clone() }
}

/// The point halfway along polyline `path`.
fn halfway(path: &[Vec2]) -> Vec2 {
    let total: f32 = path.windows(2).map(|w| w.first().zip(w.get(1)).map_or(0.0, |(a, b)| a.distance(*b))).sum();
    let mut left = total / 2.0;
    for w in path.windows(2) {
        let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
        let d = a.distance(*b);
        if left <= d && d > 0.0 {
            return a.lerp(*b, left / d);
        }
        left -= d;
    }
    path.first().copied().unwrap_or(Vec2::ZERO)
}

/// The focus lines' reference points as the object tool shows them (an ellipse's 20).
fn reference_points(s: &Streams) -> Vec<Vec2> {
    if s.kind == StreamKind::Speed || s.points.len() >= 3 {
        s.points.clone()
    } else {
        comic::ellipse_controls(s.centre, s.radii.x.abs(), s.radii.y.abs())
    }
}

impl Editor {
    /// What the object tool has picked besides vector lines: something on the one layer chosen (with another
    /// chosen since, or several, it takes no presses and shows no handles).
    pub fn comic_pick(&self) -> Option<ComicPick> {
        self.comic_pick.filter(|p| p.layer() == self.layer && self.others.is_empty())
    }

    /// Layer `id` is chosen: what was picked on another goes.
    pub(super) fn comic_unpick_others(&mut self, id: LayerId) {
        self.comic_pick = self.comic_pick.filter(|p| p.layer() == id);
    }

    /// Forgets the picked balloon, lines or image.
    pub(super) fn comic_unpick(&mut self) {
        self.comic_object_release();
        if self.comic_pick.take().is_some() {
            self.mark_changed();
        }
    }

    /// The speed lines' angle handles (canvas pixels): either side of the reference's middle
    /// along the lines.
    fn angle_handles(&self, s: &Streams) -> (Vec2, Vec2) {
        let mid = halfway(&speed_path(s));
        let k = SPEED_HANDLE * self.viewport.density / self.zoom().max(1e-3);
        let a = s.settings.angle.to_radians();
        let d = Vec2::new(a.cos(), a.sin()) * k;
        (mid - d, mid + d)
    }

    /// The picked thing's points (canvas): its control points, then its marks (the focus and its
    /// handle, or the angle handles), how many of the first there are and the links between marks.
    fn comic_pick_points(&self, pick: ComicPick) -> PickPoints {
        let Some(l) = self.document.layer(pick.layer()) else { return Default::default() };
        match pick {
            ComicPick::Balloon { index, .. } => {
                let Some(b) = l.balloons.get(index) else { return Default::default() };
                let mut outline = b.outline();
                outline.extend(outline.first().copied());
                let mut paths = vec![outline];
                paths.extend(b.tails.iter().map(|t| comic::tail_path(&t.points, t.bend)));
                (balloon_points(b), Vec::new(), Vec::new(), paths)
            }
            ComicPick::Streams { .. } => {
                let Some(s) = &l.streams else { return Default::default() };
                if s.kind == StreamKind::Speed {
                    let (a, b) = self.angle_handles(s);
                    (s.points.clone(), vec![a, b], vec![(a, b)], vec![speed_path(s)])
                } else {
                    let mut outline = s.outline();
                    outline.extend(outline.first().copied());
                    let (f, h) = (s.focus_point(), direction_handle(s));
                    (reference_points(s), vec![f, h], vec![(f, h)], vec![outline])
                }
            }
            ComicPick::Image { .. } => Default::default(),
        }
    }

    /// The picked thing's box (canvas): round its outline, tails and marks, or an image's corners.
    fn comic_box(&self, pick: ComicPick) -> Option<[Vec2; 4]> {
        let l = self.document.layer(pick.layer())?;
        if let ComicPick::Image { .. } = pick {
            return l.material.as_ref().map(|m| m.corners());
        }
        let (points, marks, _, paths) = self.comic_pick_points(pick);
        let mut all: Vec<Vec2> = paths.into_iter().flatten().collect();
        all.extend(points);
        all.extend(marks);
        let (x0, y0, x1, y1) = bounds_of(&all)?;
        Some([Vec2::new(x0, y0), Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1)])
    }

    /// The object tool's frame for the picked balloon, lines or image (screen pixels).
    pub(super) fn comic_frame(&self) -> Option<ObjectFrame> {
        let pick = self.comic_pick()?;
        let inner = self.comic_box(pick)?;
        let m = self.to_screen();
        let at = |p: Vec2| m.apply(p);
        // a balloon's and lines' box stands off their outline; an image's is its picture's
        let k = if matches!(pick, ComicPick::Image { .. }) {
            0.0
        } else {
            OBJECT_MARGIN * self.viewport.density / self.zoom().max(1e-3)
        };
        let [a, b, c, d] = inner;
        let corners = if k > 0.0 {
            [
                at(Vec2::new(a.x - k, a.y - k)),
                at(Vec2::new(b.x + k, b.y - k)),
                at(Vec2::new(c.x + k, c.y + k)),
                at(Vec2::new(d.x - k, d.y + k)),
            ]
        } else {
            [at(a), at(b), at(c), at(d)]
        };
        let top = (corners[0] + corners[1]) * 0.5;
        let side = corners[1] - corners[2];
        let len = side.length().max(1e-3);
        let turn = top + side * (OBJECT_TURN * self.viewport.density / len);
        let (points, marks, links, paths) = self.comic_pick_points(pick);
        let chosen = match pick {
            ComicPick::Balloon { point, .. } => point,
            _ => None,
        };
        Some(ObjectFrame {
            corners,
            turn,
            inner: if k > 0.0 { [at(a), at(b), at(c), at(d)] } else { corners },
            paths: paths.into_iter().map(|p| p.into_iter().map(at).collect()).collect(),
            points: points.into_iter().map(at).collect(),
            chosen,
            squares: marks.into_iter().map(at).collect(),
            links: links.into_iter().map(|(p, q)| (at(p), at(q))).collect(),
            reference: matches!(pick, ComicPick::Streams { .. }),
        })
    }

    /// The balloon, lines or image a press at canvas point `p` picks: the chosen layer's first,
    /// then the topmost shown one drawn there.
    fn comic_pick_at(&self, p: Vec2) -> Option<ComicPick> {
        let (px, py) = (p.x.floor() as i32, p.y.floor() as i32);
        let drawn = |l: &Layer| px >= 0 && py >= 0 && l.pixels.pixel(px as u32, py as u32)[3] > 0;
        let pick = |l: &Layer| -> Option<ComicPick> {
            if !l.visible || l.fixed() {
                return None;
            }
            match l.kind {
                LayerKind::Balloon => comic::balloon_at(&l.balloons, p).map(|index| ComicPick::Balloon {
                    layer: l.id,
                    index,
                    point: None,
                }),
                LayerKind::Streams if drawn(l) => Some(ComicPick::Streams { layer: l.id }),
                LayerKind::Image if drawn(l) => Some(ComicPick::Image { layer: l.id }),
                _ => None,
            }
        };
        self.document.layer(self.layer).and_then(pick).or_else(|| self.document.all().into_iter().rev().find_map(pick))
    }

    /// A press with the object tool at screen point `at` (canvas `p`) on a balloon, lines or image:
    /// the picked one's points, handles or body, else a new one picked (and dragged when it is
    /// a balloon or an image). None when it isn't one of them.
    pub(super) fn comic_object_press(&mut self, at: Vec2, p: Vec2) -> Option<bool> {
        let reach = self.handle_reach();
        if let (Some(pick), Some(frame)) = (self.comic_pick(), self.comic_frame()) {
            let near = |q: &Vec2| q.distance(at) <= reach;
            let grab = if let Some(k) = frame.points.iter().position(near) {
                if let ComicPick::Balloon { layer, index, .. } = pick {
                    self.comic_pick = Some(ComicPick::Balloon { layer, index, point: Some(k) });
                }
                Some(Grab::Point(k))
            } else if let Some(k) = frame.squares.iter().position(near) {
                let speed = self
                    .document
                    .layer(pick.layer())
                    .and_then(|l| l.streams.as_ref())
                    .is_some_and(|s| s.kind == StreamKind::Speed);
                Some(match (speed, k) {
                    (true, k) => Grab::Angle(k == 1),
                    (false, 0) => Grab::Focus,
                    _ => Grab::Direction,
                })
            } else if frame.turn.distance(at) <= reach * 1.5 {
                Some(Grab::Turn)
            } else if let Some(h) = (0..8).find(|&h| {
                let (sx, sy) = HANDLES.get(h).copied().unwrap_or((0.0, 0.0));
                let [tl, tr, br, bl] = frame.corners;
                let top = tl + (tr - tl) * ((sx + 1.0) / 2.0);
                let bottom = bl + (br - bl) * ((sx + 1.0) / 2.0);
                (top + (bottom - top) * ((sy + 1.0) / 2.0)).distance(at) <= reach
            }) {
                Some(Grab::Scale(h))
            } else if self.comic_pick_at(p).is_some_and(|q| match (q, pick) {
                (ComicPick::Balloon { layer, index, .. }, ComicPick::Balloon { layer: l2, index: i2, .. }) => {
                    layer == l2 && index == i2
                }
                (q, pick) => q.layer() == pick.layer(),
            }) {
                Some(Grab::Move)
            } else {
                None
            };
            if let Some(grab) = grab {
                self.comic_start(grab, p);
                return Some(true);
            }
        }
        let pick = self.comic_pick_at(p)?;
        self.picked = None;
        if pick.layer() != self.layer {
            self.select_layer(pick.layer());
        }
        self.comic_pick = Some(pick);
        self.mark_changed();
        // a balloon or a picture dragged straight away moves (lines are picked first)
        if matches!(pick, ComicPick::Balloon { .. } | ComicPick::Image { .. }) {
            self.comic_start(Grab::Move, p);
        }
        Some(true)
    }

    fn comic_start(&mut self, grab: Grab, from: Vec2) {
        let Some(pick) = self.comic_pick else { return };
        let Some(was) = self.document.layer(pick.layer()).cloned() else { return };
        let bounds = self
            .comic_box(pick)
            .and_then(|q| bounds_of(&q))
            .map(|(x0, y0, x1, y1)| {
                let k = if matches!(pick, ComicPick::Image { .. }) {
                    0.0
                } else {
                    OBJECT_MARGIN * self.viewport.density / self.zoom().max(1e-3)
                };
                (x0 - k, y0 - k, x1 + k, y1 + k)
            })
            .unwrap_or_default();
        // the texts inside the balloon move with it (measured)
        let dpi = self.document.dpi;
        let texts = match pick {
            ComicPick::Balloon { index, .. } => {
                let inside = |t: &TextBox| was.balloons.get(index).is_some_and(|b| b.contains(text_middle(t, dpi)));
                let mut v: Vec<usize> =
                    was.texts.iter().enumerate().filter(|(_, t)| inside(t)).map(|(i, _)| i + 1).collect();
                if was.text.as_ref().is_some_and(inside) {
                    v.push(0);
                }
                v
            }
            _ => Vec::new(),
        };
        let (was, before) = (Box::new(was), self.snapshot());
        self.comic_drag = Some(ComicDrag { grab, from, was, bounds, texts, before, draft: None });
    }

    /// The map a drag to canvas point `p` makes of the box's points: a move, a scale from the
    /// opposite side or a turn about the middle.
    fn drag_map(d: &ComicDrag, p: Vec2) -> Option<DragMap> {
        let (x0, y0, x1, y1) = d.bounds;
        match d.grab {
            Grab::Move => {
                let delta = p - d.from;
                Some((Box::new(move |q| q + delta), 1.0, 1.0, 0.0))
            }
            Grab::Scale(h) => {
                let (sx, sy) = HANDLES.get(h).copied().unwrap_or((0.0, 0.0));
                let (ax, ay) = (if sx < 0.0 { x1 } else { x0 }, if sy < 0.0 { y1 } else { y0 });
                let (w, hgt) = ((x1 - x0).max(1e-3), (y1 - y0).max(1e-3));
                let kx = if sx == 0.0 { 1.0 } else { ((w + (p.x - d.from.x) * sx) / w).max(0.01) };
                let ky = if sy == 0.0 { 1.0 } else { ((hgt + (p.y - d.from.y) * sy) / hgt).max(0.01) };
                Some((Box::new(move |q| Vec2::new(ax + (q.x - ax) * kx, ay + (q.y - ay) * ky)), kx, ky, 0.0))
            }
            Grab::Turn => {
                let c = Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                let (v0, v1) = (d.from - c, p - c);
                let a = v1.y.atan2(v1.x) - v0.y.atan2(v0.x);
                let (sn, cs) = a.sin_cos();
                Some((
                    Box::new(move |q| {
                        let r = q - c;
                        Vec2::new(c.x + r.x * cs - r.y * sn, c.y + r.x * sn + r.y * cs)
                    }),
                    1.0,
                    1.0,
                    a,
                ))
            }
            _ => None,
        }
    }

    /// The object tool's drag on a balloon, lines or image goes on to screen point `at`.
    pub(super) fn comic_object_to(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        let (Some(d), Some(pick)) = (self.comic_drag.as_ref(), self.comic_pick) else { return };
        if d.grab == Grab::Slider {
            return;
        }
        let delta = p - d.from;
        let mut l = (*d.was).clone();
        let map = Self::drag_map(d, p);
        match pick {
            ComicPick::Balloon { index, .. } => {
                let Some(b) = d.was.balloons.get(index) else { return };
                let moved = match (d.grab, &map) {
                    (Grab::Point(k), _) => {
                        let from = balloon_points(b).get(k).copied().unwrap_or(d.from);
                        balloon_point_moved(b, k, from + delta)
                    }
                    (_, Some((f, ..))) => b.mapped(f),
                    _ => b.clone(),
                };
                // the texts in it keep their place from its middle (not when a point is dragged)
                if map.is_some() {
                    let shift = middle(&moved) - middle(b);
                    for &i in &d.texts {
                        let t = if i == 0 { l.text.as_mut() } else { l.texts.get_mut(i - 1) };
                        if let Some(t) = t {
                            t.x += shift.x;
                            t.y += shift.y;
                        }
                    }
                }
                if let Some(slot) = l.balloons.get_mut(index) {
                    *slot = moved;
                }
            }
            ComicPick::Streams { .. } => {
                let Some(was) = d.was.streams.as_ref() else { return };
                let mut s = was.clone();
                match d.grab {
                    Grab::Focus => s.focus = Some(was.focus_point() + delta),
                    Grab::Direction => {
                        let v = p - was.focus_point();
                        s.turn = Some(v.y.atan2(v.x));
                    }
                    Grab::Angle(second) => {
                        let (a, b) = self.angle_handles(was);
                        let (fixed, moving) = if second { (a, b + delta) } else { (b, a + delta) };
                        let v = if second { moving - fixed } else { fixed - moving };
                        s.settings.angle = v.y.atan2(v.x).to_degrees();
                    }
                    Grab::Point(k) => {
                        if s.kind == StreamKind::Focus && s.points.len() < 3 {
                            // the ellipse becomes a curve through its 20 points, the focus kept
                            s.focus = Some(was.focus_point());
                            s.points = reference_points(was);
                        }
                        if let Some(q) = s.points.get_mut(k) {
                            *q = *q + delta;
                        }
                    }
                    _ => {
                        if let Some((f, kx, ky, turn)) = &map {
                            if s.kind == StreamKind::Focus && s.points.len() < 3 && (*turn != 0.0 || kx != ky) {
                                s.focus = Some(was.focus_point());
                                s.points = reference_points(was);
                            }
                            s.focus = s.focus.map(f);
                            s.points = s.points.iter().map(|q| f(*q)).collect();
                            s.centre = f(s.centre);
                            s.radii = Vec2::new(s.radii.x * kx, s.radii.y * ky);
                            if *turn != 0.0 {
                                s.turn = Some(was.first_direction() + turn);
                                s.settings.angle = was.settings.angle + turn.to_degrees();
                            }
                        }
                    }
                }
                l.streams = Some(s);
            }
            ComicPick::Image { .. } => {
                let Some(was) = d.was.material.as_ref() else { return };
                let mut m = was.clone();
                if let Some((f, kx, ky, turn)) = &map {
                    let keep = (was.scale_x - was.scale_y).abs() < 1e-3;
                    // measured: the corner dragged, the proportions kept by the larger change
                    let (kx, ky) = if keep && matches!(d.grab, Grab::Scale(h) if h % 2 == 0) {
                        let k = if (kx - 1.0).abs() >= (ky - 1.0).abs() { *kx } else { *ky };
                        (k, k)
                    } else {
                        (*kx, *ky)
                    };
                    m.scale_x = (was.scale_x * kx).clamp(1.0, 100_000.0);
                    m.scale_y = (was.scale_y * ky).clamp(1.0, 100_000.0);
                    m.angle = was.angle + turn.to_degrees();
                    // the picture's middle follows the map (a scale keeps the opposite side)
                    let (x0, y0, x1, y1) = d.bounds;
                    let c0 = Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                    let anchor = match d.grab {
                        Grab::Scale(h) => {
                            let (sx, sy) = HANDLES.get(h).copied().unwrap_or((0.0, 0.0));
                            Vec2::new(if sx < 0.0 { x1 } else { x0 }, if sy < 0.0 { y1 } else { y0 })
                        }
                        _ => c0,
                    };
                    m.centre = match d.grab {
                        Grab::Scale(_) => Vec2::new(
                            anchor.x + (was.centre.x - anchor.x) * kx,
                            anchor.y + (was.centre.y - anchor.y) * ky,
                        ),
                        _ => f(was.centre),
                    };
                }
                l.material = Some(m);
            }
        }
        let id = l.id;
        if let Some(slot) = self.document.layer_mut(id) {
            // (its picture is as it last showed until the next frame draws it, however many places the
            // pointer sends in between)
            std::mem::swap(&mut l.pixels, &mut slot.pixels);
            *slot = l;
        }
        self.waiting.drawn = Some(id);
        self.changed();
    }

    /// The picture of layer `id` drawn from what was changed of it. That of an image being dragged is a draft,
    /// as fine as the screen shows it: all of it is drawn when it is let go.
    pub(super) fn lay_drawn(&mut self, id: LayerId) {
        let seen = self.adjust_seen();
        let dragged = self.comic_drag.as_mut().filter(|d| d.was.id == id && d.was.kind == LayerKind::Image);
        if let Some(d) = dragged
            && let Some(l) = self.document.layer_mut(id)
            && let Some(m) = &l.material
        {
            l.pixels = m.draft(&l.pixels, seen.area, seen.shrink);
            d.draft = Some(seen);
            return;
        }
        self.document.redraw(id);
    }

    /// The image being dragged, when the draft shown of it was made for another view of the canvas.
    pub(super) fn draft_is_old(&self) -> Option<LayerId> {
        let d = self.comic_drag.as_ref()?;
        (d.draft? != self.adjust_seen()).then_some(d.was.id)
    }

    /// The layer the object tool (or a slider) changes just then, as it was before.
    pub(super) fn dragged_was(&self) -> Option<&Layer> {
        let comic = self.comic_drag.as_ref().map(|d| &*d.was);
        comic.or_else(|| self.lines_dragged_was())
    }

    /// The object tool's drag on a balloon, lines or image ends (or a slider's of an image's rows), its
    /// picture drawn in full: one step when it changed anything.
    pub(super) fn comic_object_release(&mut self) {
        let Some(d) = self.comic_drag.take() else { return };
        let id = d.was.id;
        let waited = self.waiting.drawn.take_if(|w| *w == id).is_some();
        if (waited || d.draft.is_some())
            && let Some(l) = self.document.layer_mut(id)
        {
            // (back where it was, it is as it was)
            let shown = std::mem::replace(&mut l.pixels, d.was.pixels.clone());
            if *l != *d.was {
                l.pixels = shown;
                self.document.redraw(id);
            }
            self.changed();
        }
        if d.before.document != self.document {
            let name = match d.was.kind {
                LayerKind::Image => "Transformation",
                LayerKind::Streams => "Edit lines",
                _ => "Edit balloon",
            };
            self.history.record(d.before, name.to_owned());
            self.edits += 1;
            self.changed();
        }
    }

    /// Whether the object tool is dragging a balloon, lines or image (or a slider an image's rows).
    pub(super) fn comic_dragging(&self) -> bool {
        self.comic_drag.is_some()
    }

    /// A slider of the tool settings is taken hold of: until it is let go, what it changes of an image
    /// material shows as a drag on the canvas does, and is one step together.
    pub(crate) fn slider_taken(&mut self) {
        self.slider_held = true;
    }

    /// The slider held (if any) is let go.
    pub(crate) fn slider_let_go(&mut self) {
        if std::mem::take(&mut self.slider_held) && self.comic_drag.as_ref().is_some_and(|d| d.grab == Grab::Slider) {
            self.comic_object_release();
        }
    }

    /// The chosen image's placing is `m` by the slider held; false when none is.
    pub(super) fn slider_places(&mut self, m: &ImageMaterial) -> bool {
        if !self.slider_held {
            return false;
        }
        let id = self.layer;
        if self.comic_drag.as_ref().is_none_or(|d| d.grab != Grab::Slider || d.was.id != id) {
            self.end_work();
            let Some(was) = self.document.layer(id).cloned().map(Box::new) else { return false };
            let (from, bounds, before) = (Vec2::default(), Default::default(), self.snapshot());
            let texts = Vec::new();
            self.comic_drag = Some(ComicDrag { grab: Grab::Slider, from, was, bounds, texts, before, draft: None });
        }
        if let Some(l) = self.document.layer_mut(id) {
            l.material = Some(m.clone());
        }
        self.waiting.drawn = Some(id);
        self.changed();
        true
    }
}

#[cfg(test)]
mod tests {
    use craftstudiopaint_engine::comic::BalloonShape;
    use craftstudiopaint_engine::document::Document;
    use craftstudiopaint_engine::geom::Vec2;

    use crate::editor::comic::{ComicTool, FOCUS, SPEED, stream_index};
    use crate::editor::{Editor, PenState, Viewport};

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(1600, 1200, 72));
        e.set_viewport(Viewport { width: 1600.0, height: 1200.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        e
    }

    fn screen(e: &Editor, x: f32, y: f32) -> Vec2 {
        e.to_screen().apply(Vec2::new(x, y))
    }

    fn drag(e: &mut Editor, a: Vec2, b: Vec2) {
        let (sa, sb) = (screen(e, a.x, a.y), screen(e, b.x, b.y));
        assert!(e.object_press(sa));
        e.object_to((sa + sb) * 0.5);
        e.object_to(sb);
        e.object_release();
    }

    fn comic_drag(e: &mut Editor, tool: ComicTool, a: Vec2, b: Vec2) {
        let m = e.to_screen();
        assert!(e.comic_begin(m.apply(a), tool));
        e.comic_to(m.apply(b));
        e.comic_release();
    }

    fn type_in(e: &mut Editor, at: Vec2, text: &str) {
        e.select_tool_named("Text");
        let s = screen(e, at.x, at.y);
        e.stroke_begin(s, PenState::new(1.0, 0.0));
        e.stroke_end();
        assert!(e.set_editing_text(text));
        assert!(e.text_commit());
    }

    #[test]
    fn a_balloon_dragged_takes_its_tail_and_text_and_a_point_bends_it_alone() {
        let mut e = editor();
        comic_drag(&mut e, ComicTool::Balloon(2), Vec2::new(200.0, 200.0), Vec2::new(600.0, 450.0));
        let id = e.layer();
        type_in(&mut e, Vec2::new(400.0, 325.0), "Hello");
        let t0 = e.document().layer(id).unwrap().text.clone().unwrap();
        // measured: a press on its fill picks it and a drag moves it, its text along
        drag(&mut e, Vec2::new(300.0, 300.0), Vec2::new(400.0, 360.0));
        let l = e.document().layer(id).unwrap();
        let t1 = l.text.clone().unwrap();
        assert!((t1.x - t0.x - 100.0).abs() < 0.01 && (t1.y - t0.y - 60.0).abs() < 0.01);
        assert!(matches!(l.balloons[0].shape, BalloonShape::Box { .. }));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Edit balloon"));
        // the right point (now at 700, 385) dragged out: the shape a curve, the text staying
        drag(&mut e, Vec2::new(700.0, 385.0), Vec2::new(780.0, 385.0));
        let l = e.document().layer(id).unwrap();
        assert!(matches!(l.balloons[0].shape, BalloonShape::Curve(ref p) if p.len() == 20));
        assert_eq!(l.text.clone().unwrap().x, t1.x);
        let (_, _, x1, _) = craftstudiopaint_engine::comic::bounds(&l.balloons[0].outline()).unwrap();
        assert!((x1 - 780.0).abs() < 1.0, "{x1}");
    }

    #[test]
    fn a_second_text_goes_onto_the_balloon_layer_which_keeps_the_first_ones_name() {
        let mut e = editor();
        comic_drag(&mut e, ComicTool::Balloon(2), Vec2::new(200.0, 200.0), Vec2::new(600.0, 450.0));
        comic_drag(&mut e, ComicTool::Balloon(0), Vec2::new(800.0, 200.0), Vec2::new(1200.0, 450.0));
        let id = e.layer();
        type_in(&mut e, Vec2::new(400.0, 325.0), "Hello");
        type_in(&mut e, Vec2::new(1000.0, 325.0), "World");
        let l = e.document().layer(id).unwrap();
        assert_eq!((l.name.as_str(), l.texts.len()), ("Hello", 1));
        assert_eq!(l.text.as_ref().map(|t| t.text.as_str()), Some("World"));
        // the second balloon dragged takes "World" only
        let w0 = l.text.clone().unwrap().x;
        let h0 = l.texts[0].x;
        drag(&mut e, Vec2::new(900.0, 300.0), Vec2::new(950.0, 300.0));
        let l = e.document().layer(id).unwrap();
        assert!((l.text.clone().unwrap().x - w0 - 50.0).abs() < 0.01);
        assert_eq!(l.texts[0].x, h0);
    }

    #[test]
    fn a_corner_handle_scales_the_balloon_and_its_text_keeps_its_place_from_the_middle() {
        let mut e = editor();
        comic_drag(&mut e, ComicTool::Balloon(2), Vec2::new(200.0, 200.0), Vec2::new(600.0, 450.0));
        let id = e.layer();
        type_in(&mut e, Vec2::new(400.0, 325.0), "Hi");
        let mid0 = e.document().layer(id).unwrap().balloons[0].middle();
        let t0 = e.document().layer(id).unwrap().text.clone().unwrap();
        let s = screen(&e, 300.0, 300.0);
        assert!(e.object_press(s));
        e.object_release();
        let f = e.object_frame().unwrap();
        let br = f.corners[2];
        assert!(e.object_press(br));
        e.object_to(br + Vec2::new(100.0, 60.0));
        e.object_release();
        let l = e.document().layer(id).unwrap();
        let mid1 = l.balloons[0].middle();
        let t1 = l.text.clone().unwrap();
        assert!(mid1.x > mid0.x + 10.0);
        assert!((t1.x - t0.x - (mid1.x - mid0.x)).abs() < 0.01);
        assert!((t1.y - t0.y - (mid1.y - mid0.y)).abs() < 0.01);
    }

    #[test]
    fn focus_lines_show_their_focus_and_handle_and_the_focus_moves_alone() {
        let mut e = editor();
        let s = stream_index(FOCUS, 0).unwrap();
        comic_drag(&mut e, ComicTool::Stream(s), Vec2::new(800.0, 600.0), Vec2::new(1000.0, 720.0));
        let id = e.layer();
        let line = e.document().layer(id).unwrap().streams.as_ref().unwrap().lines(1600, 1200)[0].clone();
        let on = line.from.lerp(line.to, 0.6);
        assert!(e.object_press(screen(&e, on.x, on.y)));
        e.object_release();
        let f = e.object_frame().unwrap();
        assert_eq!((f.points.len(), f.squares.len()), (20, 2));
        assert!(f.squares[0].distance(screen(&e, 800.0, 600.0)) < 0.5);
        // the focus dragged: the ellipse stays
        let to = screen(&e, 880.0, 660.0);
        assert!(e.object_press(f.squares[0]));
        e.object_to(to);
        e.object_release();
        let st = e.document().layer(id).unwrap().streams.clone().unwrap();
        assert_eq!(st.centre, Vec2::new(800.0, 600.0));
        assert!(st.focus.unwrap().distance(Vec2::new(880.0, 660.0)) < 0.5);
    }

    #[test]
    fn a_speed_lines_handle_turns_the_lines_about_the_other_handle() {
        let mut e = editor();
        let s = stream_index(SPEED, 0).unwrap();
        let m = e.to_screen();
        e.comic_begin(m.apply(Vec2::new(800.0, 300.0)), ComicTool::Stream(s));
        e.comic_release();
        e.comic_begin(m.apply(Vec2::new(800.0, 900.0)), ComicTool::Stream(s));
        e.comic_release();
        e.comic_begin(m.apply(Vec2::new(800.0, 900.0)), ComicTool::Stream(s));
        let id = e.layer();
        let line = e.document().layer(id).unwrap().streams.as_ref().unwrap().lines(1600, 1200)[0].clone();
        let on = line.from.lerp(line.to, 0.3);
        assert!(e.object_press(screen(&e, on.x, on.y)));
        e.object_release();
        let f = e.object_frame().unwrap();
        // measured: the handles 100 px either side of the middle; the right one 59 px up turns
        // the lines -16.4 degrees
        let (left, right) = (f.squares[0], f.squares[1]);
        assert!(e.object_press(right));
        e.object_to(right + Vec2::new(0.0, -59.0 / 200.0 * right.distance(left)));
        e.object_release();
        let a = e.document().layer(id).unwrap().streams.as_ref().unwrap().settings.angle;
        assert!((a + 16.4).abs() < 0.3, "{a}");
    }

    #[test]
    fn an_image_material_is_dragged_and_its_corner_scales_it_keeping_its_proportions() {
        let mut e = editor();
        let id = e.layer();
        if let Some(l) = e.document.layer_mut(id) {
            for y in 800..1010 {
                for x in 300..710 {
                    l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        assert!(e.convert_layer_to_image(
            "Picture",
            craftstudiopaint_engine::document::LayerBlend::Mode(craftstudiopaint_engine::subtool::BlendMode::Normal),
            false
        ));
        drag(&mut e, Vec2::new(350.0, 900.0), Vec2::new(450.0, 950.0));
        let m = e.image_material().unwrap().clone();
        assert!((m.centre.x - 605.0).abs() < 0.5 && (m.centre.y - 955.0).abs() < 0.5, "{:?}", m.centre);
        // measured: the corner 100 px further across (and 50 down) makes 124 % both ways
        let f = e.object_frame().unwrap();
        let br = f.corners[2];
        assert!(e.object_press(br));
        e.object_to(br + Vec2::new(100.0, 50.0));
        e.object_release();
        let m = e.image_material().unwrap();
        assert!((m.scale_x - 124.4).abs() < 0.5 && (m.scale_y - m.scale_x).abs() < 1e-3, "{}", m.scale_x);
    }

    /// A picture of stripes, 200 × 150, in the middle of the canvas, which shows a quarter of its size.
    fn placed() -> Editor {
        let mut e = editor();
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        e.fit();
        let mut p = craftstudiopaint_engine::raster::Raster::new(200, 150);
        for (x, y) in (0..200 * 150).map(|i| (i % 200, i / 200)).filter(|(x, y)| (x / 3 + y / 5) % 2 == 0) {
            p.set_pixel(x, y, [200, x as u8, y as u8, 255]);
        }
        assert!(e.import_picture("Picture", p, false));
        e.flush();
        e
    }

    fn drawn_in_full(e: &Editor) -> bool {
        e.document().layer(e.layer()).unwrap().pixels == e.image_material().unwrap().render(1600, 1200)
    }

    #[test]
    fn a_sliders_drag_on_a_picture_is_one_step_and_drawn_in_full_when_let_go() {
        use crate::panels::operation_item::{IMAGE_BUTTONS, ROTATION, SCALE_W};
        use crate::panels::set_property;
        let mut e = placed();
        let steps = e.history_done();
        for (item, values) in [(SCALE_W, [120.0, 180.0, 240.0, 310.0]), (ROTATION, [5.0, 20.0, 31.0, 43.0])] {
            let before = e.document().clone();
            let stamp = |e: &Editor| e.document().layer(e.layer()).unwrap().pixels.stamp();
            e.pressed_anew();
            e.slider_taken();
            for v in values.chunks(2) {
                let was = stamp(&e);
                assert!(set_property(&mut e, item, v[0]) && set_property(&mut e, item, v[1]));
                assert_eq!(stamp(&e), was, "the frame draws it");
                e.flush();
                assert_ne!(stamp(&e), was);
                assert!(!drawn_in_full(&e), "a draft while it is held");
            }
            // (a file kept just then has the layer as it was)
            assert!(e.document_to_keep().layer(e.layer()) == before.layer(e.layer()));
            e.slider_let_go();
            assert!(drawn_in_full(&e));
            assert_eq!(e.history_done(), steps + 1);
            assert_eq!(e.history_names().0.last().map(String::as_str), Some("Transformation"));
            assert!(e.undo() && *e.document() == before && e.redo() && drawn_in_full(&e) && e.undo());
            // slid to and fro to where it was: no step
            e.pressed_anew();
            e.slider_taken();
            let was = if item == SCALE_W { 100.0 } else { 0.0 };
            assert!(set_property(&mut e, item, 50.0));
            e.flush();
            assert!(set_property(&mut e, item, was));
            e.slider_let_go();
            assert!(*e.document() == before && e.history_done() == steps);
            // typed, or a button: at once, a step each
            assert!(set_property(&mut e, item, 77.0) && drawn_in_full(&e) && e.history_done() == steps + 1);
            assert!(set_property(&mut e, IMAGE_BUTTONS, 1.0) && drawn_in_full(&e) && e.history_done() == steps + 2);
            assert!(e.undo() && e.undo() && *e.document() == before);
        }
    }

    #[test]
    fn a_slider_held_while_something_else_is_done_is_let_go_first() {
        use crate::panels::operation_item::SCALE_W;
        use crate::panels::set_property;
        let mut e = placed();
        let (before, steps) = (e.document().clone(), e.history_done());
        e.pressed_anew();
        e.slider_taken();
        assert!(set_property(&mut e, SCALE_W, 150.0));
        e.flush();
        // undone in the middle: back before the drag; what the slider still sends is a step of its own
        assert!(e.undo() && *e.document() == before);
        assert!(set_property(&mut e, SCALE_W, 180.0));
        // the picture pressed meanwhile: a drag of its own
        let at = screen(&e, 800.0, 600.0);
        assert!(e.object_press(at));
        assert!(drawn_in_full(&e) && e.history_done() == steps + 1);
        e.object_to(at + Vec2::new(10.0, 5.0));
        e.slider_let_go();
        assert!(e.comic_dragging(), "the picture is still held");
        e.object_release();
        assert!(drawn_in_full(&e) && e.history_done() == steps + 2);
        assert!(e.undo() && e.undo() && *e.document() == before);
    }
}
