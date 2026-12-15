//! Snapping while a transform's box is moved or a handle dragged (the transform's own switch on:
//! Enable snapping, a row no measured list shows; Ctrl held lets it go for the moment): across
//! and down on their own, the box's sides and middle (or the handle's point) go to the nearest
//! line within reach: lines through the box's other handles, the sides and middles of the canvas
//! (View › Snap › Snap to canvas edge/inner border) and of other image materials (Snap to
//! objects), the grid's lines (Snap to grid, the grid shown). While snapped, guides show the lines
//! (Show guides when snapping), each from the moved box to the box it went to; the grid shows
//! none.

use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;

use super::Editor;

/// How near (screen pixels at a density of 1) a side, a middle or a handle must come to a line to
/// go to it (read: 7, rounded after scaling to the screen).
pub const SNAP_REACH: f32 = 7.0;
/// The guides' colour and width (GUESS: the colour read as the three bytes in this order; the
/// width ours).
pub const GUIDE_COLOUR: u32 = 0xF5780C;
pub const GUIDE_WIDTH: f32 = 1.0;

/// View › Snap's switches the transform reads, its own Enable snapping (no row shown), and Ctrl held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapSwitches {
    /// The transform's Enable snapping (GUESS: on at first; its row is not shown, no measured row
    /// list having it).
    pub transform: bool,
    /// View › Snap › Snap to canvas edge/inner border (measured: on at first).
    pub canvas: bool,
    /// View › Snap › Show guides when snapping (measured: on at first).
    pub guides: bool,
    /// View › Snap › Snap to objects (read in the resource; GUESS: on at first).
    pub objects: bool,
    /// Ctrl held now (snapping let go for the moment: read).
    pub ctrl: bool,
}

impl Default for SnapSwitches {
    fn default() -> SnapSwitches {
        SnapSwitches { transform: true, canvas: true, guides: true, objects: true, ctrl: false }
    }
}

/// A line snapped to: down the canvas (at x = `at`) or across it (at y = `at`), drawn from `from`
/// to `to` the other way (canvas pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub down: bool,
    pub at: f32,
    pub from: f32,
    pub to: f32,
}

/// What the transform snaps to.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Targets {
    /// Points (the box's other handles): the lines through them both ways.
    pub points: Vec<Vec2>,
    /// Boxes (x0, y0, x1, y1): their sides and middles both ways.
    pub boxes: Vec<[f32; 4]>,
    /// The grid: the step between its lines and the point they start from.
    pub grid: Option<(f32, Vec2)>,
}

/// A line found one way: how far to shift, the line, and the stretch the other way of what it
/// belongs to (none for the grid's lines, which show no guide).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Snapped {
    pub shift: f32,
    pub at: f32,
    pub span: Option<(f32, f32)>,
}

impl Targets {
    /// The line nearest any of `values` one way (`down`: x values to lines down the canvas),
    /// strictly nearer than `reach`; the first found on a tie, the values in their order and for
    /// each the points' lines, then the boxes' sides and middles, then the grid (read).
    pub fn nearest(&self, down: bool, values: &[f32], reach: f32) -> Option<Snapped> {
        let mut best = reach;
        let mut found = None;
        for &v in values.iter().filter(|v| v.is_finite()) {
            let mut take = |t: f32, span: Option<(f32, f32)>| {
                let d = (t - v).abs();
                if d < best {
                    best = d;
                    found = Some(Snapped { shift: t - v, at: t, span });
                }
            };
            for p in &self.points {
                let (t, o) = if down { (p.x, p.y) } else { (p.y, p.x) };
                take(t, Some((o, o)));
            }
            for b in &self.boxes {
                let (lo, hi, olo, ohi) = if down { (b[0], b[2], b[1], b[3]) } else { (b[1], b[3], b[0], b[2]) };
                for t in [lo, hi, (lo + hi) / 2.0] {
                    take(t, Some((olo, ohi)));
                }
            }
            if let Some((step, o)) = self.grid
                && step.is_finite()
                && step > 0.0
            {
                let o = if down { o.x } else { o.y };
                take(o + ((v - o) / step).round() * step, None);
            }
        }
        found
    }
}

/// The upright box round `pts` (x0, y0, x1, y1).
pub(crate) fn bounds(pts: &[Vec2]) -> [f32; 4] {
    pts.iter().fold([f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY], |b, p| {
        [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)]
    })
}

/// A box (x0, y0, x1, y1) snapped both ways: the shift and the guides (from the box to what it
/// went to, the box as shifted). `ways` says which ways may snap (across, down).
pub(crate) fn snap_box(t: &Targets, b: [f32; 4], reach: f32, ways: (bool, bool)) -> (Vec2, Vec<Guide>) {
    let x = if ways.0 { t.nearest(true, &[b[0], b[2], (b[0] + b[2]) / 2.0], reach) } else { None };
    let y = if ways.1 { t.nearest(false, &[b[1], b[3], (b[1] + b[3]) / 2.0], reach) } else { None };
    let shift = Vec2::new(x.map_or(0.0, |s| s.shift), y.map_or(0.0, |s| s.shift));
    let mut guides = Vec::new();
    if let Some(Snapped { at, span: Some((lo, hi)), .. }) = x {
        guides.push(Guide { down: true, at, from: lo.min(b[1] + shift.y), to: hi.max(b[3] + shift.y) });
    }
    if let Some(Snapped { at, span: Some((lo, hi)), .. }) = y {
        guides.push(Guide { down: false, at, from: lo.min(b[0] + shift.x), to: hi.max(b[2] + shift.x) });
    }
    (shift, guides)
}

impl Editor {
    /// View › Snap's switches the transform reads and its own Enable snapping.
    pub fn snap_switches(&self) -> SnapSwitches {
        self.snapping
    }

    /// The transform's Enable snapping turned on or off.
    pub fn set_transform_snap(&mut self, on: bool) {
        self.snapping.transform = on;
        self.mark_changed();
    }

    /// View › Snap › Snap to canvas edge/inner border turned on or off.
    pub fn set_snap_canvas(&mut self, on: bool) {
        self.snapping.canvas = on;
        self.mark_changed();
    }

    /// View › Snap › Show guides when snapping turned on or off.
    pub fn set_snap_guides(&mut self, on: bool) {
        self.snapping.guides = on;
        self.mark_changed();
    }

    /// View › Snap › Snap to objects turned on or off.
    pub fn set_snap_objects(&mut self, on: bool) {
        self.snapping.objects = on;
        self.mark_changed();
    }

    /// Ctrl held or let go (from the app's keys).
    pub fn set_ctrl(&mut self, held: bool) {
        self.snapping.ctrl = held;
    }

    /// Whether a transform's drag snaps now: its Enable snapping on and Ctrl not held (read).
    pub(crate) fn snapping_now(&self) -> bool {
        self.snapping.transform && !self.snapping.ctrl
    }

    /// How near (canvas pixels) a line must be to snap to: 7 screen pixels at the screen's density,
    /// rounded (read).
    pub(crate) fn snap_reach(&self) -> f32 {
        let s = self.to_screen();
        let scale = s.apply(Vec2::new(1.0, 0.0)).distance(s.apply(Vec2::ZERO));
        let px = (SNAP_REACH * self.viewport.density.max(0.1)).round();
        if scale.is_finite() && scale > 1e-6 { px / scale } else { px }
    }

    /// What a transform of layer `own` snaps to as View › Snap says: the canvas's box, other
    /// image materials' boxes (GUESS: those shown, upright round their corners), the grid's
    /// lines (its divisions too, as strokes snap: GUESS) while it shows; the box's handles are
    /// added by the drag.
    pub(crate) fn snap_targets(&self, own: LayerId) -> Targets {
        let mut t = Targets::default();
        let doc = &self.document;
        if self.snapping.canvas {
            t.boxes.push([0.0, 0.0, doc.width as f32, doc.height as f32]);
        }
        if self.snapping.objects {
            for l in doc.all() {
                if l.kind == LayerKind::Image
                    && l.id != own
                    && l.visible
                    && let Some(m) = &l.material
                {
                    t.boxes.push(bounds(&m.corners()));
                }
            }
        }
        if self.snap_grid && self.grid.shown {
            let step = self.grid.gap / self.grid.divisions.max(1) as f32;
            let (x, y) = self.grid.start(doc.width, doc.height);
            t.grid = Some((step, Vec2::new(x, y)));
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{PenState, Viewport};
    use craftstudiopaint_engine::colour::Rgba;
    use craftstudiopaint_engine::document::Document;

    /// A 400 x 300 canvas with a 200 x 100 black box from (100, 100), being transformed.
    fn boxed() -> Editor {
        let mut e = Editor::new(Document::new(400, 300, 72));
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        e.select_all();
        e.shrink_selection(100.0, false, true);
        e.fill_layer(Rgba::BLACK);
        e.deselect();
        assert!(e.transform_begin((false, false)));
        e
    }

    /// A drag between canvas points (pressed and let go where they show; a box is pressed off its
    /// middle, where the reference point takes the press): the guides shown while it was held.
    fn drag(e: &mut Editor, from: (f32, f32), to: (f32, f32), time: f64) -> Vec<(Vec2, Vec2)> {
        let s = e.to_screen();
        assert!(e.stroke_begin(s.apply(Vec2::new(from.0, from.1)), PenState::new(1.0, time)));
        e.stroke_to(s.apply(Vec2::new(to.0, to.1)), PenState::new(1.0, time + 0.1));
        let guides = e.transform_snap_guides();
        e.stroke_end();
        assert!(e.transform_snap_guides().is_empty());
        guides
    }

    /// The box as placed (x0, y0, x1, y1), to a hundredth of a pixel.
    fn placed(e: &Editor) -> [f32; 4] {
        bounds(&e.transform_state().unwrap().0.corners()).map(|v| (v * 100.0).round() / 100.0)
    }

    /// Whether two lists of guides are the same to a hundredth of a pixel.
    fn same(a: &[(Vec2, Vec2)], b: &[(Vec2, Vec2)]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.0.distance(q.0) < 0.01 && p.1.distance(q.1) < 0.01)
    }

    /// A guide between canvas points, as the screen shows it.
    fn line(e: &Editor, a: (f32, f32), b: (f32, f32)) -> (Vec2, Vec2) {
        let s = e.to_screen();
        (s.apply(Vec2::new(a.0, a.1)), s.apply(Vec2::new(b.0, b.1)))
    }

    #[test]
    fn a_moved_box_goes_to_the_canvass_sides_and_middle_within_seven_screen_pixels() {
        let e = boxed();
        let s = e.to_screen();
        let scale = s.apply(Vec2::new(1.0, 0.0)).distance(s.apply(Vec2::ZERO));
        assert!((e.snap_reach() * scale - 7.0).abs() < 1e-3, "{}", e.snap_reach());
        assert_eq!(
            e.snap_switches(),
            SnapSwitches { transform: true, canvas: true, guides: true, objects: true, ctrl: false }
        );
        // its left side 4 px from the canvas's: there, a guide down the canvas's height
        let mut e = boxed();
        let g = drag(&mut e, (150.0, 130.0), (54.0, 160.0), 1.0);
        assert_eq!(placed(&e), [0.0, 130.0, 200.0, 230.0]);
        assert!(same(&g, &[line(&e, (0.0, 0.0), (0.0, 300.0))]), "{g:?}");
        // its middle a few px off the canvas's both ways: back on it, a guide each way
        let mut e = boxed();
        let g = drag(&mut e, (150.0, 130.0), (153.0, 128.0), 1.0);
        assert_eq!(placed(&e), [100.0, 100.0, 300.0, 200.0]);
        assert!(same(&g, &[line(&e, (200.0, 0.0), (200.0, 300.0)), line(&e, (0.0, 150.0), (400.0, 150.0))]), "{g:?}");
        // 30 px across: free across, still on the middle down
        let mut e = boxed();
        let g = drag(&mut e, (150.0, 130.0), (180.0, 130.0), 1.0);
        assert_eq!(placed(&e), [130.0, 100.0, 330.0, 200.0]);
        assert!(same(&g, &[line(&e, (0.0, 150.0), (400.0, 150.0))]), "{g:?}");
        // Ctrl held, Enable snapping off or Snap to canvas edge off: where it is dragged
        for off in [0, 1, 2] {
            let mut e = boxed();
            match off {
                0 => e.set_ctrl(true),
                1 => e.set_transform_snap(false),
                _ => e.set_snap_canvas(false),
            }
            assert!(drag(&mut e, (150.0, 130.0), (54.0, 160.0), 1.0).is_empty());
            assert_eq!(placed(&e), [4.0, 130.0, 204.0, 230.0], "{off}");
        }
        // Show guides when snapping off: snapped, nothing shown
        let mut e = boxed();
        e.set_snap_guides(false);
        assert!(drag(&mut e, (150.0, 130.0), (54.0, 160.0), 1.0).is_empty());
        assert_eq!(placed(&e), [0.0, 130.0, 200.0, 230.0]);
    }

    #[test]
    fn the_grid_other_image_materials_and_the_boxs_other_corners_are_snapped_to() {
        // the grid (25 px lines) while it shows and Snap to grid is on: no guide
        let mut e = boxed();
        e.set_snap_canvas(false);
        assert!(drag(&mut e, (150.0, 130.0), (153.0, 130.0), 1.0).is_empty());
        assert_eq!(placed(&e), [103.0, 100.0, 303.0, 200.0]);
        e.set_snap_grid(true);
        e.set_grid_shown(true);
        assert!(drag(&mut e, (150.0, 130.0), (148.0, 130.0), 3.0).is_empty());
        assert_eq!(placed(&e), [100.0, 100.0, 300.0, 200.0]);
        // another image material's side (its upright box 320..380 x 40..90): a guide from it to
        // the moved box
        let mut e = boxed();
        e.set_snap_canvas(false);
        let id = e.layer();
        let mut pic = craftstudiopaint_engine::raster::Raster::new(60, 50);
        pic.set_pixel(0, 0, [0, 0, 0, 255]);
        let mut layer = e.document.layer(id).unwrap().clone();
        layer.id = 9999;
        layer.kind = LayerKind::Image;
        layer.material = Some(craftstudiopaint_engine::image_layer::ImageMaterial::new(pic, 320.0, 40.0));
        e.document.layers.push(layer);
        assert_eq!(e.snap_targets(id).boxes, [[320.0, 40.0, 380.0, 90.0]]);
        let g = drag(&mut e, (150.0, 130.0), (167.0, 130.0), 1.0);
        assert_eq!(placed(&e), [120.0, 100.0, 320.0, 200.0]);
        assert!(same(&g, &[line(&e, (320.0, 40.0), (320.0, 200.0))]), "{g:?}");
        // hidden, or Snap to objects off: not snapped to
        e.set_snap_objects(false);
        assert!(e.snap_targets(id).boxes.is_empty());
        e.set_snap_objects(true);
        e.document.layer_mut(9999).unwrap().visible = false;
        assert!(e.snap_targets(id).boxes.is_empty());
        // a handle: the top right corner dragged to (350, 104), the aspect free, goes level with
        // the top left one (a guide between them)
        let mut e = boxed();
        e.set_snap_canvas(false);
        e.transform_set(|_, _, keep| *keep = false);
        let g = drag(&mut e, (300.0, 100.0), (350.0, 104.0), 1.0);
        assert_eq!(placed(&e), [100.0, 100.0, 350.0, 200.0]);
        assert!(same(&g, &[line(&e, (100.0, 100.0), (350.0, 100.0))]), "{g:?}");
    }

    #[test]
    fn view_snaps_show_guides_and_snap_to_canvas_edge_are_live() {
        use crate::ui::hits::Action;
        use crate::ui::layout::LayoutKind;
        let mut e = boxed();
        let mut ui = crate::ui::Ui::new(LayoutKind::Desktop, true);
        let mut touches = crate::touch::Touches::default();
        let snap = |e: &Editor| {
            let files = crate::ui::menus::FileInfo::default();
            let view = crate::ui::menus::items(6, e, LayoutKind::Desktop, true, &files);
            let sub = view.into_iter().find(|i| i.label == "Snap").map(|i| i.sub).unwrap_or_default();
            sub.into_iter()
                .filter(|i| i.label.starts_with("Show guides") || i.label.starts_with("Snap to canvas"))
                .map(|i| (i.label, i.enabled, i.checked, i.action))
                .collect::<Vec<_>>()
        };
        let both = |on: (bool, bool)| {
            vec![
                ("Show guides when snapping".to_owned(), true, on.0, Some(Action::SnapGuides)),
                ("Snap to canvas edge/inner border".to_owned(), true, on.1, Some(Action::SnapCanvas)),
            ]
        };
        // live, on at first (measured)
        assert_eq!(snap(&e), both((true, true)));
        ui.act(&mut e, &mut touches, Action::SnapGuides);
        assert_eq!((snap(&e), e.snap_switches().guides), (both((false, true)), false));
        ui.act(&mut e, &mut touches, Action::SnapCanvas);
        assert_eq!((snap(&e), e.snap_switches().canvas), (both((false, false)), false));
    }

    #[test]
    fn the_nearest_line_within_reach_wins_points_before_boxes_before_the_grid() {
        let t = Targets {
            points: vec![Vec2::new(103.0, 40.0)],
            boxes: vec![[0.0, 0.0, 400.0, 300.0], [96.0, 10.0, 150.0, 20.0]],
            grid: Some((25.0, Vec2::ZERO)),
        };
        // 100 is 3 from the point's line, 4 from the box's side, 0 from the grid: the grid's
        let s = t.nearest(true, &[100.0], 7.0).unwrap();
        assert_eq!((s.shift, s.at, s.span), (0.0, 100.0, None));
        // 104: the point's line (1 away) over the box's 96 and the grid's 100
        let s = t.nearest(true, &[104.0], 7.0).unwrap();
        assert_eq!((s.shift, s.at, s.span), (-1.0, 103.0, Some((40.0, 40.0))));
        // a box's middle, (96 + 150) / 2 = 123, its guide across the box's own height
        let s = t.nearest(true, &[122.5], 0.6).unwrap();
        assert_eq!((s.at, s.span), (123.0, Some((10.0, 20.0))));
        // strictly within reach: 7 away is too far
        assert_eq!(
            Targets { boxes: vec![[0.0, 0.0, 400.0, 300.0]], ..Targets::default() }.nearest(true, &[7.0], 7.0),
            None
        );
        // the values in their order on a tie: the first value's line
        let only = Targets { boxes: vec![[0.0, 0.0, 400.0, 300.0]], ..Targets::default() };
        assert_eq!(only.nearest(false, &[2.0, 298.0], 7.0).map(|s| s.at), Some(0.0));
    }
}
