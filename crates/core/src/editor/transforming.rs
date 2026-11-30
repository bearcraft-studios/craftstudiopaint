//! Edit › Transform › Scale/Rotate (and the flips, and the selection launcher's scale/rotate):
//! the chosen layer's drawing (or the selected part of it) in a box with handles, scaled, turned
//! and moved by dragging them or by the tool settings' numbers, shown as it goes, kept as one
//! undo step (Enter or ✓) or put back (Esc or ✕), as measured.

use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::transform::{self, Interp, Placement};

use super::{Editor, Snapshot};

/// The undo step's name (measured).
pub const STEP: &str = "Scale/Rotate";

/// How far (screen pixels at 150 %: about 12) a press may land from a handle and still take it;
/// how far above the box's top the turning handle sits (measured 45 px).
const REACH: f32 = 9.0;
pub const TURN_HANDLE: f32 = 30.0;

/// What a press took.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    /// One of the eight handles (0 top left, then clockwise: top, top right, right, bottom
    /// right, bottom, bottom left, left).
    Handle(usize, Placement),
    /// The turning handle, or outside the box: turns about the middle.
    Turn { start: f32, was: Placement },
    /// Inside the box: moves it.
    Move { from: Vec2, was: Placement },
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
    grab: Option<Grab>,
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
        let before = self.snapshot();
        self.transform = Some(Transforming {
            before,
            layer: self.layer,
            taken,
            rest,
            placement,
            interp: Interp::default(),
            keep_aspect: true,
            grab: None,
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

    /// The layer shown as the transform stands.
    fn show_transform(&mut self) {
        let Some(t) = &self.transform else { return };
        let pixels = transform::place(&t.taken, &t.rest, &t.placement, t.interp);
        let id = t.layer;
        if let Some(l) = self.document.layer_mut(id) {
            l.pixels = pixels;
        }
        self.changed();
    }

    /// Changes the transform's placement and settings (`f`), shown at once.
    pub fn transform_set(&mut self, f: impl FnOnce(&mut Placement, &mut Interp, &mut bool)) {
        let Some(t) = self.transform.as_mut() else { return };
        f(&mut t.placement, &mut t.interp, &mut t.keep_aspect);
        let s = &mut t.placement.scale;
        // never squashed to nothing
        for v in [&mut s.0, &mut s.1] {
            if v.abs() < 0.01 {
                *v = 0.01f32.copysign(*v);
            }
        }
        self.show_transform();
    }

    /// Keeps the transform as one undo step.
    pub fn transform_commit(&mut self) -> bool {
        let Some(t) = self.transform.take() else { return false };
        if t.placement.is_identity() {
            // nothing changed: the layer as it was
            let was = t.before.document.layer(t.layer).map(|b| b.pixels.clone());
            if let (Some(was), Some(l)) = (was, self.document.layer_mut(t.layer)) {
                l.pixels = was;
            }
            self.changed();
            return false;
        }
        // a selection moves with the pixels it held (its border shows where they went)
        self.history.record(t.before, STEP.to_owned());
        if let Some(sel) = self.selection.take() {
            let moved = transform::place(
                &selection_raster(&sel.selection),
                &Raster::new(self.document.width, self.document.height),
                &t.placement,
                t.interp,
            );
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
        let c = t.placement.corners().map(|p| m.apply(p));
        let top = (c[0] + c[1]) * 0.5;
        let side = c[1] - c[2];
        let len = side.length().max(1e-3);
        let turn = top + side * (TURN_HANDLE * self.viewport().density / len);
        Some((c, turn))
    }

    /// A press at screen point `at` while transforming: a handle, the turning handle, inside the
    /// box (moves) or outside it (turns).
    pub(super) fn transform_press(&mut self, at: Vec2) {
        let Some((corners, turn)) = self.transform_frame() else { return };
        let Some(p) = self.screen_to_canvas(at) else { return };
        let Some(t) = self.transform.as_mut() else { return };
        let reach = REACH * self.viewport.density.max(0.1) * 1.5;
        let handle_at = |i: usize| {
            let (sx, sy) = HANDLES.get(i).copied().unwrap_or((0.0, 0.0));
            let [tl, tr, br, bl] = corners;
            let top = tl + (tr - tl) * ((sx + 1.0) / 2.0);
            let bottom = bl + (br - bl) * ((sx + 1.0) / 2.0);
            top + (bottom - top) * ((sy + 1.0) / 2.0)
        };
        let was = t.placement;
        t.grab = if turn.distance(at) <= reach {
            Some(Grab::Turn { start: angle_of(was, p), was })
        } else if let Some(i) = (0..8).find(|i| handle_at(*i).distance(at) <= reach) {
            Some(Grab::Handle(i, was))
        } else if inside(&corners, at) {
            Some(Grab::Move { from: p, was })
        } else {
            Some(Grab::Turn { start: angle_of(was, p), was })
        };
    }

    /// The pointer moves on to screen point `at` while a transform's press is held.
    pub(super) fn transform_drag(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        let Some(t) = self.transform.as_mut() else { return };
        let Some(grab) = t.grab else { return };
        let keep = t.keep_aspect;
        let next = match grab {
            Grab::Move { from, was } => Placement { offset: was.offset + (p - from), ..was },
            Grab::Turn { start, was } => {
                let a = was.angle + (angle_of(was, p) - start);
                Placement { angle: (a + 180.0).rem_euclid(360.0) - 180.0, ..was }
            }
            Grab::Handle(i, was) => scaled_by_handle(was, i, p, keep),
        };
        t.placement = next;
        self.show_transform();
    }

    /// The press lets go.
    pub(super) fn transform_release(&mut self) {
        if let Some(t) = self.transform.as_mut() {
            t.grab = None;
        }
    }

    /// Whether a transform's press is held.
    pub(super) fn transform_held(&self) -> bool {
        self.transform.as_ref().is_some_and(|t| t.grab.is_some())
    }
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
fn angle_of(pl: Placement, p: Vec2) -> f32 {
    let c = pl.centre() + pl.offset;
    (p.y - c.y).atan2(p.x - c.x).to_degrees()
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
}
