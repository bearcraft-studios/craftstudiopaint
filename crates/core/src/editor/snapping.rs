//! Snapping while a transform's box is moved or a handle dragged (the transform's own switch on:
//! Enable snapping, a row no measured list shows; Ctrl held lets it go for the moment): across
//! and down on their own, the box's sides and middle (or the handle's point) go to the nearest
//! line within reach: the sides and middles of the canvas (View › Snap › Snap to canvas
//! edge/inner border) and of other objects in view (Snap to objects: image materials, vector
//! lines, texts, balloons), the guides (Snap to special rulers), the grid's lines (Snap to grid,
//! the grid shown). The layer's rulers (Snap to rulers) take the box's points, or the handle, onto
//! them when nearer than those lines. A side handle, or a corner with the aspect kept, keeps to its
//! line and goes where that line meets the nearest of them, or crosses a ruler. In the free modes a
//! corner goes only to the lines through the box's other corners (Snap to objects) and onto the
//! perspective rulers' lines through them (Snap to special rulers). A turn snaps the box's angle
//! to a parallel line ruler's (Snap to special rulers). While snapped, guides show the lines (Show
//! guides when snapping), each from the moved box to the box it went to, a mark round a ruler's
//! point, or for a turn the ruler's angle through the point turned about; the guides and the grid
//! show none.

use craftstudiopaint_engine::document::{Layer, LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::rulers::{Ruler, special_curve_path};

use super::Editor;

/// How near (screen pixels at a density of 1) a side, a middle or a handle must come to a line to
/// go to it (read: 7, rounded after scaling to the screen).
pub const SNAP_REACH: f32 = 7.0;
/// The guides' colour and width (GUESS: the colour read as the three bytes in this order; the
/// width ours).
pub const GUIDE_COLOUR: u32 = 0xF5780C;
pub const GUIDE_WIDTH: f32 = 1.0;
/// How near (degrees) a turned box's angle must come to a parallel ruler's (or the ruler's + 180)
/// to go to it, and the band either side of a right angle from it that goes to the right angle
/// (read: within 5; from 85 to 95).
pub const TURN_REACH: f32 = 5.0;
pub const TURN_SQUARE: (f32, f32) = (85.0, 95.0);
/// How far across the mark round a point a ruler snap went to is, in reaches (read: 15 screen
/// pixels, the reach 7).
const MARK: f32 = 15.0 / SNAP_REACH;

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
    /// Points (a free mode's box's other corners): the lines through them both ways.
    pub points: Vec<Vec2>,
    /// Boxes (x0, y0, x1, y1): their sides and middles both ways.
    pub boxes: Vec<[f32; 4]>,
    /// Lines down (x values) and across (y values) on their own: the guides (View › Snap › Snap to
    /// special rulers), showing no guide line when snapped to.
    pub values: (Vec<f32>, Vec<f32>),
    /// The grid: the step between its lines and the point they start from.
    pub grid: Option<(f32, Vec2)>,
    /// Rulers (straight, curve and figure) the box's points or a handle go onto (View › Snap ›
    /// Snap to rulers).
    pub rulers: Vec<Ruler>,
    /// Half-lines (a start and a way) the box's points or a handle go onto after the rulers: a
    /// free mode's corner's perspective lines ([`perspective_rays`]).
    pub rays: Vec<(Vec2, Vec2)>,
    /// The perspective rulers whose lines through the box's other corners a free mode's corner
    /// goes onto (View › Snap › Snap to special rulers).
    pub perspective: Vec<Ruler>,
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
    /// each the points' lines, then the boxes' sides and middles, then the lines on their own
    /// (the guides), then the grid (read).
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
            for &t in if down { &self.values.0 } else { &self.values.1 } {
                take(t, None);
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
/// Then, both ways free, a ruler nearer than what the lines gave takes it (read): the box's nine
/// points (corners, sides' middles, middle) tried, the nearest point on a ruler to any of them
/// strictly within the reach, or within the shift the lines found both ways when that is less (a
/// way with none counting the reach), moves the box there, a mark round the point; then a
/// half-line nearer still the same way (GUESS: the same mark).
pub(crate) fn snap_box(t: &Targets, b: [f32; 4], reach: f32, ways: (bool, bool)) -> (Vec2, Vec<Guide>) {
    let x = if ways.0 { t.nearest(true, &[b[0], b[2], (b[0] + b[2]) / 2.0], reach) } else { None };
    let y = if ways.1 { t.nearest(false, &[b[1], b[3], (b[1] + b[3]) / 2.0], reach) } else { None };
    if ways == (true, true) && !(t.rulers.is_empty() && t.rays.is_empty()) {
        let mid = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let pts: Vec<Vec2> =
            [b[0], mid.0, b[2]].into_iter().flat_map(|x| [b[1], mid.1, b[3]].map(|y| Vec2::new(x, y))).collect();
        let best = ruler_reach(x, y, reach);
        let ruled = onto_rulers(&t.rulers, &pts, best);
        let best = ruled.map_or(best, |(d, _)| d.length());
        if let Some((d, q)) = onto_rays(&t.rays, &pts, best).or(ruled) {
            return (d, mark(q, reach));
        }
    }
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

/// A point `q` kept to the line through it along `dir`, snapped (read): the nearest line down the
/// canvas within reach of its x and the nearest across within reach of its y are each met along
/// the line; a meeting is taken only when it moves the point less than the reach the other way,
/// and of two the one moving it less that other way (the line across on a tie). The shift and
/// the guide.
pub(crate) fn snap_along(t: &Targets, q: Vec2, dir: Vec2, reach: f32) -> (Vec2, Vec<Guide>) {
    // where the line meets the nearest line down the canvas (by x) and across it (by y)
    let (x, y) = (t.nearest(true, &[q.x], reach), t.nearest(false, &[q.y], reach));
    // a ruler crossed by the line nearer than those found takes it (read)
    if let Some((d, c)) = along_rulers(&t.rulers, q, dir, ruler_reach(x, y, reach)) {
        return (d, mark(c, reach));
    }
    let by_x =
        x.filter(|_| dir.x.abs() > 1e-6).map(|s| (s, dir * (s.shift / dir.x))).filter(|(_, m)| m.y.abs() < reach);
    let by_y =
        y.filter(|_| dir.y.abs() > 1e-6).map(|s| (s, dir * (s.shift / dir.y))).filter(|(_, m)| m.x.abs() < reach);
    let (down, (s, m)) = match (by_x, by_y) {
        (Some(a), Some(b)) if a.1.y.abs() < b.1.x.abs() => (true, a),
        (_, Some(b)) => (false, b),
        (Some(a), None) => (true, a),
        (None, None) => return (Vec2::ZERO, Vec::new()),
    };
    let to = q + m;
    let guides = match s.span {
        Some((lo, hi)) if down => vec![Guide { down: true, at: s.at, from: lo.min(to.y), to: hi.max(to.y) }],
        Some((lo, hi)) => vec![Guide { down: false, at: s.at, from: lo.min(to.x), to: hi.max(to.x) }],
        None => Vec::new(),
    };
    (m, guides)
}

/// How near a ruler must be to win over the lines found (read): the reach, or the length of the
/// shift those found across and down, a way with none counting the reach, when that is less.
fn ruler_reach(x: Option<Snapped>, y: Option<Snapped>, reach: f32) -> f32 {
    let way = |s: Option<Snapped>| s.map_or(reach, |s| s.shift.abs());
    reach.min(way(x).hypot(way(y)))
}

/// The nearest point on any of `rulers` to any of `pts`, strictly nearer than `best` (read: each
/// ruler in turn tried with every point, the first found on a tie): the shift to it and the point.
pub(crate) fn onto_rulers(rulers: &[Ruler], pts: &[Vec2], best: f32) -> Option<(Vec2, Vec2)> {
    let mut best = best;
    let mut found = None;
    for r in rulers {
        for p in pts {
            let (q, d) = r.nearest(*p);
            if d < best {
                best = d;
                found = Some((q - *p, q));
            }
        }
    }
    found
}

/// The nearest point on any of the half-lines `rays` (each a start and a way) to any of `pts`,
/// strictly nearer than `best` (read: a point behind a start goes to the start; each half-line in
/// turn tried with every point, the first found on a tie): the shift to it and the point.
pub(crate) fn onto_rays(rays: &[(Vec2, Vec2)], pts: &[Vec2], best: f32) -> Option<(Vec2, Vec2)> {
    let mut best = best;
    let mut found = None;
    for &(o, way) in rays {
        let len2 = way.dot(way);
        for p in pts {
            let t = (*p - o).dot(way);
            let q = if t <= 0.0 || len2 < 1e-12 { o } else { o + way * (t / len2) };
            let d = q.distance(*p);
            if d < best {
                best = d;
                found = Some((q - *p, q));
            }
        }
    }
    found
}

/// The lines a perspective ruler `r` takes a free mode's corner onto, through another corner `c`
/// (read): from each vanishing point whose snap is on the line from it through `c` and on, one
/// way only; a point at infinity's own way through `c` both ways; while their switches are on,
/// square to the eye level through `c` (one and two points) and along it (one point), both ways.
/// Each as a start and a way.
pub(crate) fn perspective_rays(r: &Ruler, c: Vec2) -> Vec<(Vec2, Vec2)> {
    let Ruler::Perspective { points, flags, .. } = r else { return Vec::new() };
    let kind = r.perspective_type();
    let mut out = Vec::new();
    let both = |out: &mut Vec<(Vec2, Vec2)>, d: Vec2| {
        out.push((c, d));
        out.push((c, d * -1.0));
    };
    for (k, vp) in points.iter().enumerate() {
        let f = flags.points.get(k).copied().unwrap_or_default();
        match f.infinite {
            _ if !f.snap => {}
            Some(a) => both(&mut out, Vec2::new(a.cos(), a.sin())),
            None => out.push((*vp, c - *vp)),
        }
    }
    let level = r.eye_level().map_or(Vec2::new(1.0, 0.0), |(_, u)| u);
    if matches!(kind, 1 | 2) && flags.upright {
        both(&mut out, Vec2::new(-level.y, level.x));
    }
    if kind == 1 && flags.level {
        both(&mut out, level);
    }
    out
}

/// What a free mode's corner snaps to (read): the lines through the box's `others` corners
/// across and down when Snap to objects is on (`objects`), and onto `t`'s perspective rulers'
/// lines through them ([`perspective_rays`]); nothing else (not the canvas, the grid, the guides
/// or the rulers).
pub(crate) fn corner_targets(t: &Targets, others: &[Vec2], objects: bool) -> Targets {
    Targets {
        points: if objects { others.to_vec() } else { Vec::new() },
        rays: t.perspective.iter().flat_map(|r| others.iter().flat_map(move |c| perspective_rays(r, *c))).collect(),
        ..Targets::default()
    }
}

/// Where the line through `q` along `dir` crosses any of `rulers`, the crossing nearest `q` and
/// strictly nearer than `best` (read): the shift to it and the point.
pub(crate) fn along_rulers(rulers: &[Ruler], q: Vec2, dir: Vec2, best: f32) -> Option<(Vec2, Vec2)> {
    let len = dir.length();
    if len < 1e-9 {
        return None;
    }
    let u = dir * (1.0 / len);
    // where q + t u meets a + k (b - a): t along the line, k along the piece
    let meet = |a: Vec2, b: Vec2| {
        let w = b - a;
        let den = u.x * w.y - u.y * w.x;
        let (dx, dy) = (a.x - q.x, a.y - q.y);
        if den.abs() > 1e-9 { Some(((dx * w.y - dy * w.x) / den, (dx * u.y - dy * u.x) / den)) } else { None }
    };
    let mut best = best;
    let mut found = None;
    for r in rulers {
        // a straight ruler's line runs on past its points; the others' pieces end
        let pieces: Vec<(Vec2, Vec2, bool)> = match r {
            Ruler::Line { a, b } => vec![(*a, *b, true)],
            _ => {
                r.path().windows(2).filter_map(|s| if let [a, b] = s { Some((*a, *b, false)) } else { None }).collect()
            }
        };
        for (a, b, endless) in pieces {
            let Some((t, k)) = meet(a, b) else { continue };
            if (endless || (0.0..=1.0).contains(&k)) && t.abs() < best {
                best = t.abs();
                found = Some((u * t, q + u * t));
            }
        }
    }
    found
}

/// A mark round a point a ruler snap went to (read: 15 screen pixels across, the reach being 7;
/// GUESS: a cross), as guides.
fn mark(q: Vec2, reach: f32) -> Vec<Guide> {
    let h = reach * MARK / 2.0;
    vec![
        Guide { down: true, at: q.x, from: q.y - h, to: q.y + h },
        Guide { down: false, at: q.y, from: q.x - h, to: q.x + h },
    ]
}

/// An angle (degrees) taken into −180 (out) .. 180 (in).
fn half_turn(a: f32) -> f32 {
    180.0 - (180.0 - a).rem_euclid(360.0)
}

/// A line's angle (degrees) taken into −90 (out) .. 90 (in), as a parallel ruler's is read for
/// turning.
pub(crate) fn fold_90(a: f32) -> f32 {
    90.0 - (90.0 - a).rem_euclid(180.0)
}

/// A box's angle `a` (degrees) snapped to reference angle `r` (−90 .. 90) (read): to `r` within 5
/// degrees, to `r` + 180 within 5 of that, to `r` ± 90 (the side it is on) from 85 to 95 degrees
/// away; none farther. The angle comes back in −180 .. 180.
pub(crate) fn snap_turn(a: f32, r: f32) -> Option<f32> {
    let d = half_turn(a - r);
    let m = d.abs();
    if m < TURN_REACH {
        Some(r)
    } else if 180.0 - m < TURN_REACH {
        Some(half_turn(r + 180.0))
    } else if m > TURN_SQUARE.0 && m < TURN_SQUARE.1 {
        Some(half_turn(if d > 0.0 { r + 90.0 } else { r - 90.0 }))
    } else {
        None
    }
}

/// The endless line through `p` along `v` as it crosses the box `w` x `h` from (0, 0): its two
/// ends there (none when it misses it).
pub(crate) fn across_box(p: Vec2, v: Vec2, w: f32, h: f32) -> Option<(Vec2, Vec2)> {
    let (mut lo, mut hi) = (f32::NEG_INFINITY, f32::INFINITY);
    for (o, d, size) in [(p.x, v.x, w), (p.y, v.y, h)] {
        if d.abs() < 1e-9 {
            if o < 0.0 || o > size {
                return None;
            }
            continue;
        }
        let (a, b) = ((0.0 - o) / d, (size - o) / d);
        lo = lo.max(a.min(b));
        hi = hi.min(a.max(b));
    }
    (lo.is_finite() && hi.is_finite() && lo < hi).then(|| (p + v * lo, p + v * hi))
}

/// The boxes Snap to objects takes from layer `l` (canvas pixels, x0, y0, x1, y1) (read): an
/// image material's placed picture; each vector line (GUESS: round its path); a text's box in
/// whole pixels outward (GUESS: those with something typed); a balloon layer's balloons (GUESS:
/// round their outlines and tails) and texts. A raster layer's drawing, a fill's, a gradient's,
/// focus and speed lines and a frame folder's borders give none.
fn object_boxes(l: &Layer, dpi: u32) -> Vec<[f32; 4]> {
    let tuple = |b: (f32, f32, f32, f32)| [b.0, b.1, b.2, b.3];
    let texts = || {
        l.text.iter().chain(&l.texts).filter(|t| !t.text.is_empty()).map(|t| {
            let [x0, y0, x1, y1] = t.bounds(dpi);
            [x0.floor(), y0.floor(), x1.ceil(), y1.ceil()]
        })
    };
    match l.kind {
        LayerKind::Image => l.material.iter().map(|m| bounds(&m.corners())).collect(),
        LayerKind::Vector => l.strokes.iter().filter_map(|s| s.bounds()).map(tuple).collect(),
        LayerKind::Text => texts().collect(),
        LayerKind::Balloon => l
            .balloons
            .iter()
            .filter_map(|b| {
                let mut pts = b.outline();
                pts.extend(b.tails.iter().flat_map(|t| t.points.iter().copied()));
                craftstudiopaint_engine::comic::bounds(&pts).map(tuple)
            })
            .chain(texts())
            .collect(),
        _ => Vec::new(),
    }
}

/// The layers shown (each with every folder holding it), bottom first, folders before their
/// layers.
fn shown_layers<'a>(layers: &'a [Layer], out: &mut Vec<&'a Layer>) {
    for l in layers.iter().filter(|l| l.visible) {
        out.push(l);
        shown_layers(&l.children, out);
    }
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

    /// The canvas the view shows (x0, y0, x1, y1): the upright box round the screen's corners.
    pub(crate) fn view_box(&self) -> Option<[f32; 4]> {
        let back = self.to_screen().inverse()?;
        let (w, h) = (self.viewport.width, self.viewport.height);
        let corners = [Vec2::ZERO, Vec2::new(w, 0.0), Vec2::new(w, h), Vec2::new(0.0, h)].map(|p| back.apply(p));
        Some(bounds(&corners))
    }

    /// What a transform of layers `own` snaps to as View › Snap says: the canvas's box; the boxes
    /// of the objects on the other layers shown (with their folders) and of the parallel and radial
    /// curve special rulers on the layers shown that overlap the view (read; see `object_boxes`); the grid's lines (its divisions too, as strokes snap: GUESS) while it
    /// shows; a free mode's box's corners are added by the drag.
    pub(crate) fn snap_targets(&self, own: &[LayerId]) -> Targets {
        let mut t = Targets::default();
        let doc = &self.document;
        if self.snapping.canvas {
            t.boxes.push([0.0, 0.0, doc.width as f32, doc.height as f32]);
        }
        if self.snapping.objects {
            let view = self.view_box();
            let in_view = |b: &[f32; 4]| view.is_none_or(|v| b[0] < v[2] && b[2] > v[0] && b[1] < v[3] && b[3] > v[1]);
            let mut shown = Vec::new();
            shown_layers(&doc.layers, &mut shown);
            for l in &shown {
                // the curved special rulers' curves (parallel and radial curves) as boxes (read;
                // GUESS: the transformed layer's too, as its guides are)
                let curves = l.rulers.iter().filter_map(|r| match r {
                    Ruler::ParallelCurve { points, curve } | Ruler::RadialCurve { points, curve, .. } => {
                        Some(bounds(&special_curve_path(points, *curve)))
                    }
                    _ => None,
                });
                t.boxes.extend(curves.filter(|b| b.iter().all(|v| v.is_finite())).filter(in_view));
            }
            for l in shown.into_iter().filter(|l| !own.contains(&l.id)) {
                t.boxes.extend(object_boxes(l, doc.dpi).into_iter().filter(in_view));
            }
        }
        if self.snap_grid && self.grid.shown {
            let step = self.grid.gap / self.grid.divisions.max(1) as f32;
            let (x, y) = self.grid.start(doc.width, doc.height);
            t.grid = Some((step, Vec2::new(x, y)));
        }
        // the guides on the shown layers, each a line down or across on its own (read: the special
        // rulers' guides with their snapping on; GUESS: every guide, the transformed layer's too)
        if self.snap_special {
            let mut shown = Vec::new();
            shown_layers(&doc.layers, &mut shown);
            for r in shown.iter().flat_map(|l| l.rulers.iter()) {
                match r {
                    Ruler::Guide { at, across: true } => t.values.1.push(at.y),
                    Ruler::Guide { at, across: false } => t.values.0.push(at.x),
                    _ => {}
                }
            }
        }
        // the rulers strokes on the layer follow (read: those that apply to the layer worked on;
        // GUESS: ours act on their own layer alone)
        let rulers = || own.iter().filter_map(|id| doc.layer(*id)).flat_map(|l| l.rulers.iter());
        if self.snap_rulers {
            t.rulers.extend(rulers().filter(|r| r.snaps()).cloned());
        }
        // the perspective rulers a free mode's corner takes lines from (read: those that apply to
        // the layer, Snap to special rulers on; GUESS: as the rulers, the layer's own)
        if self.snap_special {
            t.perspective.extend(rulers().filter(|r| matches!(r, Ruler::Perspective { .. })).cloned());
        }
        t
    }

    /// The angle (degrees, −90 .. 90) a turn of layer `own` snaps to (read): a parallel line
    /// ruler's, the last on the layer (the rulers its strokes follow: GUESS, ours act on their own
    /// layer alone), while it shows, Snap to special rulers is on and snapping isn't let go.
    pub(crate) fn turn_reference(&self, own: LayerId) -> Option<f32> {
        if !self.snapping_now() || !self.snap_special {
            return None;
        }
        let l = self.document.layer(own).filter(|l| l.visible)?;
        l.rulers.iter().rev().find_map(|r| match r {
            Ruler::Parallel { a, b } if a.distance(*b) > 1e-6 => {
                Some(fold_90((b.y - a.y).atan2(b.x - a.x).to_degrees()))
            }
            _ => None,
        })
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
    /// middle, where the reference point takes the press), held a second so that a short move
    /// starts: the guides shown while it was held.
    fn drag(e: &mut Editor, from: (f32, f32), to: (f32, f32), time: f64) -> Vec<(Vec2, Vec2)> {
        let s = e.to_screen();
        assert!(e.stroke_begin(s.apply(Vec2::new(from.0, from.1)), PenState::new(1.0, time)));
        e.stroke_to(s.apply(Vec2::new(to.0, to.1)), PenState::new(1.0, time + 1.0));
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
        assert_eq!(e.snap_targets(&[id]).boxes, [[320.0, 40.0, 380.0, 90.0]]);
        let g = drag(&mut e, (150.0, 130.0), (167.0, 130.0), 1.0);
        assert_eq!(placed(&e), [120.0, 100.0, 320.0, 200.0]);
        assert!(same(&g, &[line(&e, (320.0, 40.0), (320.0, 200.0))]), "{g:?}");
        // hidden, or Snap to objects off: not snapped to
        e.set_snap_objects(false);
        assert!(e.snap_targets(&[id]).boxes.is_empty());
        e.set_snap_objects(true);
        e.document.layer_mut(9999).unwrap().visible = false;
        assert!(e.snap_targets(&[id]).boxes.is_empty());
        // a handle: the top right corner dragged to (350, 104), the aspect free, takes no other
        // corner's line in Scale/Rotate (read)
        let mut e = boxed();
        e.set_snap_canvas(false);
        e.transform_set(|_, _, keep| *keep = false);
        assert!(drag(&mut e, (300.0, 100.0), (350.0, 104.0), 1.0).is_empty());
        assert_eq!(placed(&e), [100.0, 104.0, 350.0, 200.0]);
    }

    #[test]
    fn a_free_corner_goes_to_the_other_corners_and_the_perspective_lines_through_them_alone() {
        use crate::editor::transforming::TransformMode;
        let free = || {
            let mut e = boxed();
            e.set_transform_mode(TransformMode::Free);
            e
        };
        // the top right corner dragged to (350, 104) goes level with the top left one (Snap to
        // objects), a guide between them
        let mut e = free();
        let g = drag(&mut e, (300.0, 100.0), (350.0, 104.0), 1.0);
        assert_eq!(placed(&e), [100.0, 100.0, 350.0, 200.0]);
        assert!(same(&g, &[line(&e, (100.0, 100.0), (350.0, 100.0))]), "{g:?}");
        // Snap to objects off: where it is dragged
        let mut e = free();
        e.set_snap_objects(false);
        let corner = |e: &Editor, k: usize| e.transform_state().unwrap().0.corners()[k];
        assert!(drag(&mut e, (300.0, 100.0), (350.0, 104.0), 1.0).is_empty());
        assert!(corner(&e, 1).distance(Vec2::new(350.0, 104.0)) < 1e-3);
        // nothing else: 3 px inside the canvas's right side it stays (a side handle there goes to it)
        let mut e = free();
        assert!(drag(&mut e, (300.0, 100.0), (397.0, 150.0), 1.0).is_empty());
        assert!(corner(&e, 1).distance(Vec2::new(397.0, 150.0)) < 1e-3);
        let mut e = free();
        drag(&mut e, (300.0, 150.0), (397.0, 150.0), 1.0);
        assert!((corner(&e, 1).x - 400.0).abs() < 1e-3);
        // a one-point perspective ruler at (0, 0) on the layer (its level and upright ways off):
        // the bottom right corner dragged to (296, 304) goes onto the line from it through the top
        // left corner, a mark round the point (Snap to special rulers)
        let with_ruler = |special: bool| {
            let mut e = free();
            e.set_snap_objects(false);
            e.set_snap_special(special);
            let id = e.layer();
            let r = Ruler::new_perspective(vec![Vec2::ZERO], Vec::new()).with_extra_ways(false, false);
            e.document.layer_mut(id).unwrap().rulers.push(r);
            e
        };
        let mut e = with_ruler(true);
        let g = drag(&mut e, (300.0, 200.0), (296.0, 304.0), 1.0);
        assert!(corner(&e, 2).distance(Vec2::new(300.0, 300.0)) < 1e-3, "{:?}", corner(&e, 2));
        assert_eq!(g.len(), 2);
        // Snap to special rulers off: where it is dragged
        let mut e = with_ruler(false);
        assert!(drag(&mut e, (300.0, 200.0), (296.0, 304.0), 1.0).is_empty());
        assert!(corner(&e, 2).distance(Vec2::new(296.0, 304.0)) < 1e-3);
    }

    #[test]
    fn snap_to_objects_takes_the_curved_special_rulers_boxes() {
        let mut e = boxed();
        e.set_snap_canvas(false);
        let id = e.layer();
        let curve = vec![Vec2::new(20.0, 30.0), Vec2::new(60.0, 50.0), Vec2::new(90.0, 40.0)];
        let rulers = &mut e.document.layer_mut(id).unwrap().rulers;
        rulers.push(Ruler::ParallelCurve { points: curve.clone(), curve: 0 });
        rulers.push(Ruler::RadialCurve { centre: Vec2::new(200.0, 150.0), points: curve, curve: 0 });
        rulers.push(Ruler::Parallel { a: Vec2::ZERO, b: Vec2::new(10.0, 10.0) });
        assert_eq!(e.snap_targets(&[id]).boxes, [[20.0, 30.0, 90.0, 50.0]; 2]);
        // a moved box's left side 3 px from the curves' right: there
        drag(&mut e, (150.0, 130.0), (143.0, 130.0), 1.0);
        assert_eq!(placed(&e), [90.0, 100.0, 290.0, 200.0]);
        e.set_snap_objects(false);
        assert!(e.snap_targets(&[id]).boxes.is_empty());
    }

    #[test]
    fn a_perspective_rulers_lines_run_from_its_points_and_square_to_and_along_its_eye_level() {
        let c = Vec2::new(100.0, 100.0);
        let one = Ruler::new_perspective(vec![Vec2::new(200.0, 50.0)], Vec::new());
        let rays = perspective_rays(&one, c);
        // from the point through c and on; then square to the eye level and along it, both ways
        assert_eq!(rays[0], (Vec2::new(200.0, 50.0), Vec2::new(-100.0, 50.0)));
        let ways: Vec<(f32, f32)> = rays[1..].iter().map(|(o, d)| (o.distance(c), d.x.abs() + d.y.abs())).collect();
        assert_eq!(ways, [(0.0, 1.0); 4]);
        assert!(rays[1].1.x.abs() < 1e-6 && rays[1].1.y == 1.0 && rays[2].1.y == -1.0);
        assert!(rays[3].1 == Vec2::new(1.0, 0.0) && rays[4].1 == Vec2::new(-1.0, 0.0));
        // their switches off, a point's snap off: none; a point at infinity: its way both ways
        let off = one.with_extra_ways(false, false);
        assert_eq!(perspective_rays(&off, c).len(), 1);
        let off = off.with_point_flags(0, |f| f.snap = false);
        assert!(perspective_rays(&off, c).is_empty());
        let far = one.with_extra_ways(false, false).with_point_flags(0, |f| f.infinite = Some(0.0));
        assert_eq!(perspective_rays(&far, c), [(c, Vec2::new(1.0, 0.0)), (c, Vec2::new(-1.0, 0.0))]);
        // three points: one from each, nothing square to or along the level
        let three =
            Ruler::new_perspective(vec![Vec2::ZERO, Vec2::new(400.0, 0.0), Vec2::new(200.0, 900.0)], Vec::new());
        assert_eq!(perspective_rays(&three, c).len(), 3);
        // a half-line: a point behind its start goes to the start
        let ray = [(Vec2::ZERO, Vec2::new(1.0, 1.0))];
        assert_eq!(onto_rays(&ray, &[Vec2::new(-3.0, -4.0)], 7.0), Some((Vec2::new(3.0, 4.0), Vec2::ZERO)));
        assert_eq!(onto_rays(&ray, &[Vec2::new(4.0, 2.0)], 7.0), Some((Vec2::new(-1.0, 1.0), Vec2::new(3.0, 3.0))));
        assert_eq!(onto_rays(&ray, &[Vec2::new(-3.0, -4.0)], 5.0), None);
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
    fn a_turn_goes_to_a_parallel_rulers_angle_with_a_guide_through_the_point_turned_about() {
        // the angles taken (read): within 5 of the ruler's, of the ruler's + 180, 85..95 from it
        assert_eq!(snap_turn(27.0, 30.0), Some(30.0));
        assert_eq!(snap_turn(34.9, 30.0), Some(30.0));
        assert_eq!(snap_turn(24.0, 30.0), None);
        assert_eq!(snap_turn(-148.0, 30.0), Some(-150.0));
        assert_eq!(snap_turn(118.0, 30.0), Some(120.0));
        assert_eq!(snap_turn(-58.0, 30.0), Some(-60.0));
        assert_eq!(snap_turn(126.0, 30.0), None);
        assert_eq!((fold_90(210.0), fold_90(-90.0), fold_90(90.0), fold_90(-100.0)), (30.0, 90.0, 90.0, 80.0));
        // a ruler at 30 degrees on the layer; the box turned about its middle by a drag round it
        let ruled = || {
            let mut e = boxed();
            let (sin, cos) = 30f32.to_radians().sin_cos();
            let ruler =
                Ruler::Parallel { a: Vec2::new(50.0, 50.0), b: Vec2::new(50.0 + 100.0 * cos, 50.0 + 100.0 * sin) };
            let id = e.layer();
            e.document.layer_mut(id).unwrap().rulers.push(ruler);
            e
        };
        let round = |deg: f32| {
            let (sin, cos) = deg.to_radians().sin_cos();
            (200.0 + 150.0 * cos, 150.0 + 150.0 * sin)
        };
        let angle = |e: &Editor| e.transform_state().unwrap().0.angle;
        // turned 27: at 30, a guide at 30 degrees through the middle across the view
        let mut e = ruled();
        let g = drag(&mut e, (350.0, 150.0), round(27.0), 1.0);
        assert!((angle(&e) - 30.0).abs() < 1e-3, "{}", angle(&e));
        let c = e.to_screen().apply(Vec2::new(200.0, 150.0));
        assert_eq!(g.len(), 1, "{g:?}");
        let (a, b) = g[0];
        let u = (b - a) * (1.0 / (b - a).length());
        assert!(((u.y).atan2(u.x).to_degrees() - 30.0).abs() < 1e-2, "{g:?}");
        assert!(((c - a).x * u.y - (c - a).y * u.x).abs() < 1e-2, "{g:?}");
        for q in [a, b] {
            let edge = [q.x, q.y, 400.0 - q.x, 300.0 - q.y].iter().fold(f32::MAX, |m, v| m.min(v.abs()));
            assert!(edge < 1e-2 && (-1e-2..=400.01).contains(&q.x) && (-1e-2..=300.01).contains(&q.y), "{g:?}");
        }
        // turned 118: square to it, at 120
        let mut e = ruled();
        drag(&mut e, (350.0, 150.0), round(118.0), 1.0);
        assert!((angle(&e) - 120.0).abs() < 1e-3, "{}", angle(&e));
        // turned 27, Ctrl held, Snap to special rulers off, no ruler: as turned; Shift: 45
        for off in 0..4 {
            let mut e = if off == 2 { boxed() } else { ruled() };
            match off {
                0 => e.set_ctrl(true),
                1 => e.set_snap_special(false),
                3 => e.held.0 = true,
                _ => {}
            }
            let g = drag(&mut e, (350.0, 150.0), round(27.0), 1.0);
            assert!(g.is_empty(), "{off} {g:?}");
            let want = if off == 3 { 45.0 } else { 27.0 };
            assert!((angle(&e) - want).abs() < 1e-3, "{off} {}", angle(&e));
        }
    }

    #[test]
    fn snap_to_objects_takes_vector_lines_texts_and_balloons_shown_in_the_view() {
        use craftstudiopaint_engine::comic::{Balloon, BalloonShape};
        let mut e = Editor::new(Document::new(400, 300, 72));
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        e.set_snap_canvas(false);
        let raster = e.layer();
        e.select_all();
        e.shrink_selection(100.0, false, true);
        e.fill_layer(Rgba::BLACK);
        e.deselect();
        // a vector line from (20, 30) to (60, 50)
        let vector = e.add_vector_layer();
        e.select_tool_named("Pen");
        let s = e.to_screen();
        let (a, b) = (s.apply(Vec2::new(20.0, 30.0)), s.apply(Vec2::new(60.0, 50.0)));
        e.stroke_begin_as(a, PenState::new(1.0, 0.0), false);
        for k in 1..=20 {
            e.stroke_to(a.lerp(b, k as f32 / 20.0), PenState::new(1.0, f64::from(k) * 0.01));
        }
        e.stroke_end();
        let line = e.document.layer(vector).unwrap().strokes[0].bounds().unwrap();
        let line = [line.0, line.1, line.2, line.3];
        assert!(line[0] < 25.0 && line[2] > 55.0, "{line:?}");
        // a text, its box in whole pixels outward
        let text = e.add_text_layer("Snap");
        let tb = e.document.layer(text).unwrap().text.as_ref().unwrap().bounds(72);
        let tb = [tb[0].floor(), tb[1].floor(), tb[2].ceil(), tb[3].ceil()];
        // a balloon layer's balloon (its tail too)
        let mut balloons = e.document.layer(raster).unwrap().clone();
        balloons.id = 9001;
        balloons.kind = LayerKind::Balloon;
        let mut balloon = Balloon::new(
            BalloonShape::Box {
                from: Vec2::new(250.0, 200.0),
                to: Vec2::new(330.0, 260.0),
                round: 0.0,
                ellipse: false,
            },
            2.0,
            Rgba::BLACK,
            Rgba::WHITE,
        );
        balloon.tails.push(craftstudiopaint_engine::comic::Tail {
            points: vec![Vec2::new(290.0, 260.0), Vec2::new(300.0, 285.0)],
            bend: craftstudiopaint_engine::comic::TailBend::Straight,
            width: 10.0,
            thought: false,
        });
        balloons.balloons.push(balloon);
        e.document.layers.push(balloons.clone());
        let round = [250.0, 200.0, 330.0, 285.0];
        assert_eq!(e.snap_targets(&[raster]).boxes, vec![line, tb, round]);
        // the layer being transformed, the raster layer's drawing: none
        assert_eq!(e.snap_targets(&[vector]).boxes, vec![tb, round]);
        // in a hidden folder, or hidden: none
        e.document.layers.pop();
        let mut folder = balloons.clone();
        folder.id = 9002;
        folder.kind = LayerKind::Folder;
        folder.balloons.clear();
        folder.visible = false;
        folder.children = vec![balloons];
        e.document.layers.push(folder);
        e.document.layer_mut(text).unwrap().visible = false;
        assert_eq!(e.snap_targets(&[raster]).boxes, vec![line]);
        e.document.layer_mut(text).unwrap().visible = true;
        e.document.layer_mut(9002).unwrap().visible = true;
        assert_eq!(e.snap_targets(&[raster]).boxes, vec![line, tb, round]);
        // Snap to objects off: none
        e.set_snap_objects(false);
        assert!(e.snap_targets(&[raster]).boxes.is_empty());
        // out of the view (zoomed in on the top left): not taken
        e.set_snap_objects(true);
        e.zoom_to(e.zoom() * 8.0, e.to_screen().apply(Vec2::ZERO));
        let v = e.view_box().unwrap();
        assert!(v[2] < 60.0 && v[3] < 40.0, "{v:?}");
        let boxes = e.snap_targets(&[raster]).boxes;
        assert!(boxes.contains(&line) && !boxes.contains(&round), "{boxes:?}");
    }

    #[test]
    fn a_corner_with_the_aspect_kept_snaps_along_its_diagonal() {
        // the bottom right corner dragged to (395, 251): along the diagonal to where it meets the
        // canvas's right side, (400, 250); a guide down that side
        let mut e = boxed();
        let g = drag(&mut e, (300.0, 200.0), (395.0, 251.0), 1.0);
        assert_eq!(placed(&e), [100.0, 100.0, 400.0, 250.0]);
        assert!(same(&g, &[line(&e, (400.0, 0.0), (400.0, 300.0))]), "{g:?}");
        // to (380, 296): the box wider than tall, its across ratio leads (read): the corner at
        // (380, 240), the canvas's sides too far along the diagonal: left there
        let mut e = boxed();
        let g = drag(&mut e, (300.0, 200.0), (380.0, 296.0), 1.0);
        assert!(g.is_empty(), "{g:?}");
        assert_eq!(placed(&e), [100.0, 100.0, 380.0, 240.0]);
        // the line taken: across before down only when it moves the point less the other way
        let t = Targets { boxes: vec![[0.0, 0.0, 400.0, 300.0]], ..Targets::default() };
        let (d, _) = snap_along(&t, Vec2::new(398.0, 297.0), Vec2::new(2.0, 1.0), 7.0);
        assert_eq!(d, Vec2::new(2.0, 1.0));
        let (d, _) = snap_along(&t, Vec2::new(398.0, 299.5), Vec2::new(2.0, 1.0), 7.0);
        assert_eq!(d, Vec2::new(1.0, 0.5));
        // straight down the line: only the lines across meet it
        let (d, _) = snap_along(&t, Vec2::new(203.0, 296.0), Vec2::new(0.0, 1.0), 7.0);
        assert_eq!(d, Vec2::new(0.0, 4.0));
    }

    #[test]
    fn the_nearest_line_within_reach_wins_points_before_boxes_before_the_grid() {
        let t = Targets {
            points: vec![Vec2::new(103.0, 40.0)],
            boxes: vec![[0.0, 0.0, 400.0, 300.0], [96.0, 10.0, 150.0, 20.0]],
            grid: Some((25.0, Vec2::ZERO)),
            ..Targets::default()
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

    #[test]
    fn the_layers_rulers_take_the_box_and_the_handles_when_nearer_than_the_lines() {
        // a straight ruler across the canvas at a slant, through (0, 40) and (400, 0): the moved
        // box's top left corner dragged 3 px under it goes onto it (the nearest of its nine
        // points), a mark round the point
        let mut e = boxed();
        e.set_snap_canvas(false);
        let id = e.layer();
        let ruler = Ruler::Line { a: Vec2::new(0.0, 40.0), b: Vec2::new(400.0, 0.0) };
        e.document.layer_mut(id).unwrap().rulers.push(ruler.clone());
        // the corner to (50, 38): the ruler at x 50 is at y 35, its nearest point 3 / sqrt 1.01 away
        let g = drag(&mut e, (150.0, 130.0), (100.0, 68.0), 1.0);
        let c = e.transform_state().unwrap().0.corners()[0];
        assert!(ruler.nearest(c).1 < 0.01, "{c:?}");
        assert_eq!(g.len(), 2, "{g:?}");
        // Snap to rulers off: where it was dragged
        let mut e = boxed();
        e.set_snap_canvas(false);
        e.document.layer_mut(id).unwrap().rulers.push(ruler.clone());
        e.set_snap_rulers(false);
        assert!(drag(&mut e, (150.0, 130.0), (100.0, 68.0), 1.0).is_empty());
        assert_eq!(placed(&e), [50.0, 38.0, 250.0, 138.0]);
        // a line nearer both ways wins: the canvas's left side 1 px off and its top 0.5
        let t = Targets {
            boxes: vec![[0.0, 0.0, 400.0, 300.0]],
            rulers: vec![Ruler::Line { a: Vec2::new(-2.0, 0.0), b: Vec2::new(-2.0, 100.0) }],
            ..Targets::default()
        };
        let (d, _) = snap_box(&t, [1.0, 0.5, 51.0, 50.5], 7.0, (true, true));
        assert_eq!(d, Vec2::new(-1.0, -0.5));
        // one way found only: the ruler 3 away wins over a side 1 away
        let (d, g) = snap_box(&t, [1.0, 20.5, 51.0, 70.5], 7.0, (true, true));
        assert_eq!((d, g.len()), (Vec2::new(-3.0, 0.0), 2));
        // kept straight by Shift: the lines alone
        let (d, _) = snap_box(&t, [1.0, 20.5, 51.0, 70.5], 7.0, (true, false));
        assert_eq!(d, Vec2::new(-1.0, 0.0));
        // a handle kept to its line goes where the line crosses a ruler: the right handle along
        // across meets a curve ruler of straight pieces
        let t = Targets {
            rulers: vec![Ruler::Polyline { points: vec![Vec2::new(305.0, 100.0), Vec2::new(305.0, 200.0)] }],
            ..Targets::default()
        };
        let (d, g) = snap_along(&t, Vec2::new(301.0, 150.0), Vec2::new(1.0, 0.0), 7.0);
        assert!((d - Vec2::new(4.0, 0.0)).length() < 1e-4 && g.len() == 2, "{d:?}");
        // past the piece's end: none
        let (d, _) = snap_along(&t, Vec2::new(301.0, 250.0), Vec2::new(1.0, 0.0), 7.0);
        assert_eq!(d, Vec2::ZERO);
        // a free corner onto the nearest point
        let (d, _) = snap_box(&t, [301.0, 150.0, 301.0, 150.0], 7.0, (true, true));
        assert!((d - Vec2::new(4.0, 0.0)).length() < 1e-4, "{d:?}");
    }

    #[test]
    fn guides_are_lines_down_and_across_after_the_boxes_and_before_the_grid() {
        // a guide down at x 52 and one across at y 37
        let mut e = boxed();
        e.set_snap_canvas(false);
        let id = e.layer();
        let l = e.document.layer_mut(id).unwrap();
        l.rulers.push(Ruler::Guide { at: Vec2::new(52.0, 0.0), across: false });
        l.rulers.push(Ruler::Guide { at: Vec2::new(0.0, 37.0), across: true });
        // the box's left side dragged to 54 and its top to 40: onto them, no guide line shown
        let g = drag(&mut e, (150.0, 130.0), (104.0, 70.0), 1.0);
        assert!(g.is_empty(), "{g:?}");
        assert_eq!(placed(&e), [52.0, 37.0, 252.0, 137.0]);
        // Snap to special rulers off: where it was dragged
        let mut e = boxed();
        e.set_snap_canvas(false);
        let l = e.document.layer_mut(id).unwrap();
        l.rulers.push(Ruler::Guide { at: Vec2::new(52.0, 0.0), across: false });
        e.set_snap_special(false);
        drag(&mut e, (150.0, 130.0), (104.0, 70.0), 1.0);
        assert_eq!(placed(&e), [54.0, 40.0, 254.0, 140.0]);
        // a box's side as near as a guide wins; a guide as near as the grid wins
        let t = Targets {
            boxes: vec![[50.0, 0.0, 60.0, 10.0]],
            values: (vec![48.0, 75.0], vec![]),
            grid: Some((25.0, Vec2::ZERO)),
            ..Targets::default()
        };
        assert_eq!(t.nearest(true, &[49.0], 7.0).unwrap().at, 50.0);
        let s = t.nearest(true, &[76.0], 7.0).unwrap();
        assert_eq!((s.at, s.span), (75.0, None));
    }
}
