//! The ruler tool and drawing along rulers (as measured): a ruler is dragged out on the chosen
//! layer (a straight ruler between the press and the release, a symmetry ruler's line through
//! them), a curve ruler pressed out point by point (a spline through them, or straight pieces;
//! a cubic Bézier's anchors pressed and dragged out to their handles; a double press ends it), a
//! figure ruler (an ellipse, a rectangle or a polygon) dragged out in its box and then turned by
//! the pointer until a press fixes it, a perspective ruler's vanishing point where two dragged
//! guides meet; they show as thin lilac lines (thin black while being made); a stroke started
//! within about 50 screen pixels of a straight, curve or figure ruler is drawn along it (View ›
//! Snap › Snap to rulers), every stroke on a layer with a perspective ruler runs toward the
//! vanishing point (or across or down) its first heading is nearest, and every stroke on a layer
//! with a symmetry ruler is drawn again in each of its copies.

use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::rulers::{DEFAULT_CORNERS, MAX_CORNERS, MAX_LINES, MIN_CORNERS, Ruler};
use craftstudiopaint_engine::stroke::Dab;

use super::Editor;

/// How near (screen pixels at 100 %, times the display's scale) a stroke must start to a ruler
/// to follow it, strictly inside (measured at 150 %: 48 snapped, 55 didn't).
pub const SNAP_REACH: f32 = 32.0;
/// A stroke on a perspective ruler's layer is held at its start until the pen is this far from
/// it (interface units) or this long (seconds) has passed since pen-down, whichever comes first;
/// then its way is chosen from its heading.
pub const AIM_REACH: f32 = 32.0;
pub const AIM_TIME: f64 = 0.2;

/// The ruler kinds the tool makes (its sub tools in the measured order; the ones not built yet
/// make nothing).
pub const RULER_KINDS: [&str; 8] = [
    "Linear ruler",
    "Curve ruler",
    "Figure ruler",
    "Ruler pen",
    "Special ruler",
    "Guide",
    "Perspective ruler",
    "Symmetrical ruler",
];
/// The built ones' places in that list.
pub const LINEAR: u8 = 0;
pub const CURVE: u8 = 1;
pub const FIGURE: u8 = 2;
pub const SPECIAL: u8 = 4;
pub const GUIDE: u8 = 5;
pub const PERSPECTIVE: u8 = 6;
pub const SYMMETRY: u8 = 7;
/// The curve ruler's curves (measured list) and the figure ruler's figures, in order; the ones
/// each starts with (measured).
pub const CURVES: [&str; 4] = ["Polyline", "Spline", "Quadratic Bezier", "Cubic Bezier"];
pub const CURVE_POLYLINE: u8 = 0;
pub const CURVE_SPLINE: u8 = 1;
pub const CURVE_QUADRATIC: u8 = 2;
pub const CURVE_BEZIER: u8 = 3;
pub const FIGURES: [&str; 3] = ["Rectangle", "Ellipse", "Polygon"];
/// The special ruler sub tool's kinds (the list as the interface names them; parallel line at
/// first) and the ways its points make a curve (spline at first).
pub const SPECIAL_KINDS: [&str; 7] =
    ["Parallel line", "Parallel curve", "Multiple curve", "Radial line", "Radial curve", "Concentric circle", "Guide"];
pub const SPECIAL_PARALLEL: u8 = 0;
pub const SPECIAL_PARALLEL_CURVE: u8 = 1;
pub const SPECIAL_MULTI_CURVE: u8 = 2;
pub const SPECIAL_RADIAL: u8 = 3;
pub const SPECIAL_RADIAL_CURVE: u8 = 4;
pub const SPECIAL_CONCENTRIC: u8 = 5;
pub const SPECIAL_GUIDE: u8 = 6;
pub const SPECIAL_CURVES: [&str; 3] = ["Straight line", "Spline", "Quadratic Bezier"];
/// The concentric circle's width and height rates' range when its aspect is kept (ours).
pub const ASPECT_RATE: (f32, f32) = (0.1, 10.0);
/// The layer the guide sub tool puts its guides on (made when there is none).
pub const GUIDE_LAYER: &str = "Guide";
pub const FIGURE_RECTANGLE: u8 = 0;
pub const FIGURE_ELLIPSE: u8 = 1;
pub const FIGURE_POLYGON: u8 = 2;
/// The perspective ruler sub tool's processes (measured list): a press adds or takes away a
/// vanishing point or a guide, fixes a vanishing point in place (or frees it) or sends it to
/// infinity.
pub const PERSPECTIVE_PROCESSES: [&str; 6] =
    ["Add vanishing point", "Delete vanishing point", "Add guide", "Delete guide", "Fix vanishing point", "Infinitize"];
pub const PROCESS_ADD_POINT: u8 = 0;
pub const PROCESS_DELETE_POINT: u8 = 1;
pub const PROCESS_ADD_GUIDE: u8 = 2;
pub const PROCESS_DELETE_GUIDE: u8 = 3;
pub const PROCESS_FIX_POINT: u8 = 4;
pub const PROCESS_INFINITIZE: u8 = 5;

/// How near (screen pixels) a press must land on a curve ruler's last point to end it (the second
/// press of a double press).
pub const CURVE_END_REACH: f32 = 4.0;

/// A ruler being made over several presses: a curve ruler's points so far, a Bézier's anchors
/// (the last one's handle still being dragged out or not), a figure ruler turned by the pointer
/// until a press fixes it (the pointer's angle round its middle when it was let go), or a
/// perspective ruler's first guide waiting for the second.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RulerMaking {
    Curve(Vec<Vec2>),
    Bezier {
        anchors: Vec<(Vec2, Vec2)>,
        dragging: bool,
    },
    Turning {
        ellipse: Ruler,
        from_angle: f32,
    },
    Guide(Vec2, Vec2),
    /// The figure tool's curve: its ends dragged out, bent by the pointer until a press.
    Bend(Vec2, Vec2),
    /// A special ruler's curve pressed out point by point (a radial curve's centre first).
    Special {
        centre: Option<Vec2>,
        points: Vec<Vec2>,
    },
}

/// What shows of a ruler being made (canvas): the points pressed so far and the line through
/// them on to the pointer, a Bézier's anchors with their handles, the figure with a cross at its
/// middle, or a perspective guide's line running on without end.
#[derive(Clone, Debug, PartialEq)]
pub enum RulerSketch {
    Curve { points: Vec<Vec2>, path: Vec<Vec2> },
    Bezier { anchors: Vec<(Vec2, Vec2)>, path: Vec<Vec2> },
    Ellipse { centre: Vec2, path: Vec<Vec2> },
    Guide { a: Vec2, b: Vec2 },
}

/// A ruler being dragged out: its kind, where it was pressed and where the pointer is (canvas).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RulerDrag {
    pub kind: u8,
    pub from: Vec2,
    pub to: Vec2,
}

/// The curve and figure rulers' settings (measured defaults: spline, ellipse, six corners), and
/// whether a perspective ruler goes on the chosen layer (else a new one: measured off).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulerShapes {
    pub curve: u8,
    pub figure: u8,
    pub corners: u8,
    pub perspective_on_layer: bool,
    /// The perspective ruler sub tool's process (see [`PERSPECTIVE_PROCESSES`]).
    pub process: u8,
    /// The special ruler sub tool's kind (see [`SPECIAL_KINDS`]) and curve (see
    /// [`SPECIAL_CURVES`]); a concentric circle's aspect kept (off at first) at its width and
    /// height rates (1 : 1), and whether it is turned by the pointer once dragged out (on).
    pub special: u8,
    pub special_curve: u8,
    pub keep_aspect: bool,
    pub aspect: (f32, f32),
    pub adjust_angle: bool,
}

impl Default for RulerShapes {
    fn default() -> RulerShapes {
        RulerShapes {
            curve: CURVE_SPLINE,
            figure: FIGURE_ELLIPSE,
            corners: DEFAULT_CORNERS,
            perspective_on_layer: false,
            process: PROCESS_ADD_POINT,
            special: SPECIAL_PARALLEL,
            special_curve: craftstudiopaint_engine::rulers::CURVE_SPLINE,
            keep_aspect: false,
            aspect: (1.0, 1.0),
            adjust_angle: true,
        }
    }
}

impl Editor {
    /// Whether strokes snap to rulers (View › Snap › Snap to rulers, on at first).
    pub fn snap_rulers(&self) -> bool {
        self.snap_rulers
    }

    pub fn set_snap_rulers(&mut self, on: bool) {
        self.snap_rulers = on;
        self.mark_changed();
    }

    /// The symmetry ruler's settings: how many lines, line symmetry.
    pub fn symmetry_settings(&self) -> (u8, bool) {
        (self.ruler_lines, self.ruler_mirror)
    }

    pub fn set_symmetry_settings(&mut self, lines: u8, mirror: bool) {
        self.ruler_lines = lines.clamp(2, MAX_LINES);
        self.ruler_mirror = mirror;
        self.mark_changed();
    }

    /// The curve and figure rulers' settings.
    pub fn ruler_shapes(&self) -> RulerShapes {
        self.ruler_shapes
    }

    pub fn set_ruler_shapes(&mut self, s: RulerShapes) {
        let s = RulerShapes {
            curve: s.curve.min(CURVE_BEZIER),
            figure: s.figure.min(FIGURE_POLYGON),
            corners: s.corners.clamp(MIN_CORNERS, MAX_CORNERS),
            process: s.process.min(PERSPECTIVE_PROCESSES.len() as u8 - 1),
            special: s.special.min(SPECIAL_GUIDE),
            special_curve: s.special_curve.min(SPECIAL_CURVES.len() as u8 - 1),
            aspect: (
                if s.aspect.0.is_finite() { s.aspect.0.clamp(ASPECT_RATE.0, ASPECT_RATE.1) } else { 1.0 },
                if s.aspect.1.is_finite() { s.aspect.1.clamp(ASPECT_RATE.0, ASPECT_RATE.1) } else { 1.0 },
            ),
            ..s
        };
        if s != self.ruler_shapes {
            // a curve being made the other way (or another special ruler) is dropped
            if s.curve != self.ruler_shapes.curve
                || s.special != self.ruler_shapes.special
                || s.special_curve != self.ruler_shapes.special_curve
            {
                self.ruler_making = None;
            }
            self.ruler_shapes = s;
            self.mark_changed();
        }
    }

    /// A ruler of kind `kind` starts at screen point `at` (false: the kind isn't built, or the
    /// layer takes none). A curve ruler takes another point (or, pressed on its last point,
    /// ends); a figure ruler being turned is fixed.
    pub fn ruler_begin(&mut self, at: Vec2, kind: u8) -> bool {
        self.ruler_begin_as(at, kind, None)
    }

    /// As [`Editor::ruler_begin`], for the ruler tool (`figure` none) or figure sub tool `figure`
    /// (what it makes is laid as a stroke).
    pub(super) fn ruler_begin_as(&mut self, at: Vec2, kind: u8, figure: Option<u8>) -> bool {
        if !matches!(kind, LINEAR | CURVE | FIGURE | SPECIAL | GUIDE | PERSPECTIVE | SYMMETRY)
            || self.document.layer(self.layer).is_none()
            || (kind == SPECIAL && self.ruler_shapes.special == SPECIAL_MULTI_CURVE)
        {
            return false;
        }
        let Some(p) = self.screen_to_canvas(at) else { return false };
        self.end_stroke();
        // another tool's half-made ruler or figure goes
        if self.figure != figure {
            self.ruler_making = None;
            self.ruler_drag = None;
        }
        self.figure = figure;
        let reach = self.last_reach(CURVE_END_REACH);
        let m = self.to_screen();
        let bezier = self.shapes().curve == CURVE_BEZIER;
        match (kind, self.ruler_making.take()) {
            (CURVE, Some(RulerMaking::Bezier { mut anchors, .. })) if bezier => {
                let on_last = anchors.last().is_some_and(|q| m.apply(q.0).distance(at) <= reach);
                if on_last && self.prefs.double_press_shape {
                    // a double press: done at the last anchor (measured)
                    self.ruler_add(Ruler::Bezier { anchors }, CURVE);
                } else if on_last {
                    // the preferences leave the double press alone: the line runs on (ours)
                    self.ruler_making = Some(RulerMaking::Bezier { anchors, dragging: false });
                } else {
                    anchors.push((p, p));
                    self.ruler_making = Some(RulerMaking::Bezier { anchors, dragging: true });
                }
            }
            (CURVE, _) if bezier => {
                self.ruler_making = Some(RulerMaking::Bezier { anchors: vec![(p, p)], dragging: true });
            }
            (CURVE, Some(RulerMaking::Curve(mut points))) => {
                let on_last = points.last().is_some_and(|q| m.apply(*q).distance(at) <= reach);
                if on_last && self.prefs.double_press_shape {
                    // a double press: the curve is done
                    let r = self.curve_of(points);
                    self.ruler_add(r, CURVE);
                } else if on_last {
                    // the preferences leave the double press alone: the line runs on (ours)
                    self.ruler_making = Some(RulerMaking::Curve(points));
                } else {
                    points.push(p);
                    self.ruler_making = Some(RulerMaking::Curve(points));
                    self.point_laid(at, false);
                }
            }
            (CURVE, _) => {
                self.ruler_making = Some(RulerMaking::Curve(vec![p]));
                self.point_laid(at, true);
            }
            (FIGURE | SPECIAL, Some(RulerMaking::Turning { ellipse, .. })) => {
                self.ruler_add(ellipse, kind);
            }
            // a special ruler's curve: a radial curve's centre, then its points; a double press
            // on the last point ends it
            (SPECIAL, Some(RulerMaking::Special { centre, mut points }))
                if matches!(self.ruler_shapes.special, SPECIAL_PARALLEL_CURVE | SPECIAL_RADIAL_CURVE) =>
            {
                let last = points.last().copied().or(centre);
                let on_last = last.is_some_and(|q| m.apply(q).distance(at) <= reach) && !points.is_empty();
                if on_last && self.prefs.double_press_shape && points.len() >= 2 {
                    self.special_curve_done(centre, points);
                } else {
                    if !on_last {
                        points.push(p);
                        self.point_laid(at, false);
                    }
                    self.ruler_making = Some(RulerMaking::Special { centre, points });
                }
            }
            (SPECIAL, _) if self.ruler_shapes.special == SPECIAL_PARALLEL_CURVE => {
                self.ruler_making = Some(RulerMaking::Special { centre: None, points: vec![p] });
                self.point_laid(at, true);
            }
            (SPECIAL, _) if self.ruler_shapes.special == SPECIAL_RADIAL_CURVE => {
                self.ruler_making = Some(RulerMaking::Special { centre: Some(p), points: Vec::new() });
            }
            (PERSPECTIVE, Some(g @ RulerMaking::Guide(..))) => {
                self.ruler_making = Some(g);
                self.ruler_drag = Some(RulerDrag { kind, from: p, to: p });
            }
            // a press on a vanishing point or a guide takes it away (measured by the manual)
            (PERSPECTIVE, _) if matches!(self.ruler_shapes.process, PROCESS_DELETE_POINT | PROCESS_DELETE_GUIDE) => {
                let point = self.ruler_shapes.process == PROCESS_DELETE_POINT;
                self.perspective_take_away(at, point);
                return false;
            }
            // a press on a vanishing point fixes it (or frees it), or sends it to infinity
            (PERSPECTIVE, _) if matches!(self.ruler_shapes.process, PROCESS_FIX_POINT | PROCESS_INFINITIZE) => {
                let fix = self.ruler_shapes.process == PROCESS_FIX_POINT;
                self.perspective_point_switch(at, fix);
                return false;
            }
            (PERSPECTIVE, _) if self.ruler_shapes.process > PROCESS_INFINITIZE => return false,
            _ => self.ruler_drag = Some(RulerDrag { kind, from: p, to: p }),
        }
        self.mark_changed();
        true
    }

    /// The curve and figure shapes in use: the figure sub tool's when one is making, else the
    /// ruler tool's.
    pub(super) fn shapes(&self) -> RulerShapes {
        match self.figure {
            Some(sub) => self.figure_shapes(sub),
            None => self.ruler_shapes,
        }
    }

    /// The ends of the figure tool's curve being bent, when one is.
    pub fn bending(&self) -> Option<(Vec2, Vec2)> {
        match self.ruler_making {
            Some(RulerMaking::Bend(a, b)) => Some((a, b)),
            _ => None,
        }
    }

    /// The curve ruler of `points` the curve setting makes (straight pieces or a spline).
    fn curve_of(&self, points: Vec<Vec2>) -> Ruler {
        match self.shapes().curve {
            CURVE_POLYLINE => Ruler::Polyline { points },
            CURVE_QUADRATIC => Ruler::Quadratic { points },
            _ => Ruler::Curve { points },
        }
    }

    /// A special ruler's curve pressed out is done: kept with two points or more (a parallel
    /// curve, or a radial curve about `centre`).
    fn special_curve_done(&mut self, centre: Option<Vec2>, points: Vec<Vec2>) -> bool {
        if points.len() < 2 {
            return false;
        }
        let curve = self.ruler_shapes.special_curve;
        let r = match centre {
            Some(centre) => Ruler::RadialCurve { centre, points, curve },
            None => Ruler::ParallelCurve { points, curve },
        };
        self.ruler_add(r, SPECIAL)
    }

    /// The concentric circle special ruler dragged out from its middle `from` to `to`: its half
    /// widths the drag's across and down (with the aspect kept, the width and height rates scaled
    /// to cover the drag), upright.
    fn concentric_in(&self, from: Vec2, to: Vec2) -> Ruler {
        let s = self.ruler_shapes;
        let (dx, dy) = ((to.x - from.x).abs(), (to.y - from.y).abs());
        let radii = if s.keep_aspect {
            let (w, h) = s.aspect;
            let k = (dx / w).max(dy / h);
            Vec2::new(w * k, h * k)
        } else {
            Vec2::new(dx, dy)
        };
        Ruler::Concentric { centre: from, radii, angle: 0.0 }
    }

    /// The special ruler (or the guide sub tool's guide) a drag from `d.from` to `d.to` makes,
    /// laid as one step (a concentric circle first turned by the pointer when Adjust angle after
    /// fixed is on; a radial line wants only a press).
    fn special_end(&mut self, d: RulerDrag) -> bool {
        let kind = if d.kind == GUIDE { SPECIAL_GUIDE } else { self.ruler_shapes.special };
        let moved = d.from.distance(d.to) >= 1.0;
        let r = match kind {
            SPECIAL_RADIAL => Ruler::Radial { centre: d.from },
            _ if !moved => return false,
            SPECIAL_PARALLEL => Ruler::Parallel { a: d.from, b: d.to },
            SPECIAL_GUIDE => {
                let v = d.to - d.from;
                Ruler::Guide { at: d.to, across: v.x.abs() >= v.y.abs() }
            }
            SPECIAL_CONCENTRIC => {
                let r = self.concentric_in(d.from, d.to);
                if self.ruler_shapes.adjust_angle {
                    let v = d.to - d.from;
                    self.ruler_making = Some(RulerMaking::Turning { ellipse: r, from_angle: v.y.atan2(v.x) });
                    return false;
                }
                r
            }
            _ => return false,
        };
        if d.kind == GUIDE {
            return self.guide_add(r);
        }
        self.ruler_add(r, SPECIAL)
    }

    /// The guide sub tool's guide goes on the layer named [`GUIDE_LAYER`] (a new one right above
    /// the paper when there is none; the chosen layer stays chosen), one step "Guide".
    fn guide_add(&mut self, r: Ruler) -> bool {
        let before = self.snapshot();
        let found = self.document.all().iter().find(|l| l.name == GUIDE_LAYER).map(|l| l.id);
        let id = match found {
            Some(id) => id,
            None => {
                let id = self.document.add_layer_at_bottom();
                if let Some(l) = self.document.layer_mut(id) {
                    l.name = GUIDE_LAYER.to_owned();
                }
                id
            }
        };
        let Some(l) = self.document.layer_mut(id) else { return false };
        l.rulers.push(r);
        self.history.record(before, "Guide".to_owned());
        self.edits += 1;
        self.changed();
        true
    }

    /// A curve ruler being made is done (Enter): kept when it has two points or more.
    pub fn ruler_curve_done(&mut self) -> bool {
        if let Some(RulerMaking::Special { centre, points }) = self.ruler_making.clone() {
            if points.len() < 2 {
                return false;
            }
            self.ruler_making = None;
            return self.special_curve_done(centre, points);
        }
        match self.ruler_making.take() {
            Some(RulerMaking::Curve(points)) if points.len() >= 2 => {
                let r = self.curve_of(points);
                self.ruler_add(r, CURVE)
            }
            Some(RulerMaking::Bezier { anchors, .. }) if anchors.len() >= 2 => {
                self.ruler_add(Ruler::Bezier { anchors }, CURVE)
            }
            Some(other) => {
                self.ruler_making = Some(other);
                false
            }
            None => false,
        }
    }

    /// Whether a ruler is being made over several presses.
    pub fn ruler_making(&self) -> bool {
        self.ruler_making.is_some()
    }

    /// The figure ruler being turned follows the pointer at canvas point `p` (its hover).
    pub(super) fn ruler_hover(&mut self, p: Option<Vec2>) {
        match (&mut self.ruler_making, p) {
            (
                Some(RulerMaking::Turning {
                    ellipse:
                        Ruler::Ellipse { centre, angle, .. }
                        | Ruler::Polygon { centre, angle, .. }
                        | Ruler::Concentric { centre, angle, .. },
                    from_angle,
                }),
                Some(p),
            ) => {
                let d = p - *centre;
                if d.length() > 1e-3 {
                    *angle = d.y.atan2(d.x) - *from_angle;
                }
                self.mark_changed();
            }
            (
                Some(
                    RulerMaking::Curve(_)
                    | RulerMaking::Bezier { .. }
                    | RulerMaking::Bend(..)
                    | RulerMaking::Special { .. },
                ),
                _,
            ) => self.mark_changed(),
            _ => {}
        }
    }

    /// `ruler` goes on the chosen layer as one step named after its kind.
    fn ruler_add(&mut self, ruler: Ruler, kind: u8) -> bool {
        // the figure tool lays it as a stroke instead
        if let Some(sub) = self.figure.take() {
            return self.figure_lay(ruler, sub);
        }
        let before = self.snapshot();
        let Some(layer) = self.document.layer_mut(self.layer) else { return false };
        layer.rulers.push(ruler);
        let name = RULER_KINDS.get(usize::from(kind)).copied().unwrap_or("Ruler");
        self.history.record(before, name.to_owned());
        self.edits += 1;
        self.changed();
        true
    }

    /// A perspective ruler goes in: onto the chosen layer when it asks for one or already has a
    /// perspective ruler, else onto a new layer "Perspective ruler n" right above the paper,
    /// chosen (measured). One step.
    pub fn perspective_add(&mut self, ruler: Ruler, on_layer: bool) -> bool {
        self.end_work();
        let before = self.snapshot();
        let has = self
            .document
            .layer(self.layer)
            .and_then(|l| l.rulers.iter().position(|r| matches!(r, Ruler::Perspective { .. })));
        match has {
            Some(i) => {
                if let Some(slot) = self.document.layer_mut(self.layer).and_then(|l| l.rulers.get_mut(i)) {
                    *slot = ruler;
                }
            }
            None if on_layer && self.document.layer(self.layer).is_some() => {
                if let Some(l) = self.document.layer_mut(self.layer) {
                    l.rulers.push(ruler);
                }
            }
            None => {
                let id = self.document.add_layer_at_bottom();
                let names: Vec<String> = self.document.all().iter().map(|l| l.name.clone()).collect();
                let n = (1..).find(|n| !names.contains(&format!("Perspective ruler {n}"))).unwrap_or(1);
                if let Some(l) = self.document.layer_mut(id) {
                    l.name = format!("Perspective ruler {n}");
                    l.rulers.push(ruler);
                }
                self.layer = id;
                self.on_mask = false;
            }
        }
        self.history.record(before, "Perspective ruler".to_owned());
        self.edits += 1;
        self.changed();
        true
    }

    /// The chosen layer's perspective ruler replaced by `r` (none: taken away) as one step.
    fn perspective_replace_with(&mut self, r: Option<Ruler>, name: &str) -> bool {
        let before = self.snapshot();
        let Some(l) = self.document.layer_mut(self.layer) else { return false };
        let Some(i) = l.rulers.iter().position(|x| matches!(x, Ruler::Perspective { .. })) else { return false };
        match r {
            Some(r) => {
                if l.rulers.get(i) == Some(&r) {
                    return false;
                }
                if let Some(slot) = l.rulers.get_mut(i) {
                    *slot = r;
                }
            }
            None => {
                l.rulers.remove(i);
            }
        }
        self.history.record(before, name.to_owned());
        self.edits += 1;
        self.changed();
        true
    }

    pub(super) fn perspective_replace(&mut self, r: Ruler, name: &str) -> bool {
        self.perspective_replace_with(Some(r), name)
    }

    /// The chosen layer's perspective ruler loses the vanishing point (`point`) or the guide
    /// under screen point `at` (a one-point ruler losing its point goes).
    pub(super) fn perspective_take_away(&mut self, at: Vec2, point: bool) -> bool {
        let reach = self.handle_reach();
        let m = self.to_screen();
        let Some(r) = self
            .document
            .layer(self.layer)
            .and_then(|l| l.rulers.iter().find(|r| matches!(r, Ruler::Perspective { .. })))
            .cloned()
        else {
            return false;
        };
        let Ruler::Perspective { points, guides, .. } = &r else { return false };
        if point {
            let Some(k) = points.iter().position(|q| m.apply(*q).distance(at) <= reach) else { return false };
            return self.perspective_replace_with(r.without_point(k), "Perspective ruler");
        }
        let near = guides.iter().position(|(k, g)| {
            let Some(vp) = points.get(usize::from(*k)) else { return false };
            let (a, b) = (m.apply(*vp), m.apply(*g));
            let d = b - a;
            let len2 = d.x * d.x + d.y * d.y;
            if len2 < 1e-6 {
                return false;
            }
            // on the guide's ray from its point
            let t = ((at - a).x * d.x + (at - a).y * d.y) / len2;
            t >= 0.0 && (a + d * t).distance(at) <= reach
        });
        let Some(g) = near else { return false };
        self.perspective_replace(r.without_guide(g), "Perspective ruler")
    }

    /// The chosen layer's perspective ruler's vanishing point under screen point `at` fixed in
    /// place or freed again (`fix`), or sent to infinity (its way: see [`Ruler::infinite_way`]);
    /// one step "Perspective ruler".
    pub(super) fn perspective_point_switch(&mut self, at: Vec2, fix: bool) -> bool {
        let reach = self.handle_reach();
        let m = self.to_screen();
        let Some(r) = self
            .document
            .layer(self.layer)
            .and_then(|l| l.rulers.iter().find(|r| matches!(r, Ruler::Perspective { .. })))
            .cloned()
        else {
            return false;
        };
        let Ruler::Perspective { points, .. } = &r else { return false };
        let Some(k) = points.iter().position(|q| m.apply(*q).distance(at) <= reach) else { return false };
        let way = r.infinite_way(k);
        let changed = r.with_point_flags(k, |f| {
            if fix {
                f.fixed = !f.fixed;
            } else if f.infinite.is_none() {
                f.infinite = way;
            }
        });
        self.perspective_replace(changed, "Perspective ruler")
    }

    /// The stroke tool's snap toggles for a perspective ruler's ways (all on at first): one
    /// point: its point, the eye level, the upright; two: each point, the upright; three: each
    /// point.
    pub fn perspective_toggles(&self) -> [bool; 3] {
        self.perspective_toggles
    }

    /// Snap toggle `i` (0..3) turned on or off.
    pub fn set_perspective_toggle(&mut self, i: usize, on: bool) {
        if let Some(t) = self.perspective_toggles.get_mut(i) {
            *t = on;
            self.mark_changed();
        }
    }

    /// Only snap toggle `i` on (the exclusive snap commands).
    pub fn perspective_toggle_only(&mut self, i: usize) {
        if i < 3 {
            self.perspective_toggles = [i == 0, i == 1, i == 2];
            self.mark_changed();
        }
    }

    /// Layer › Ruler/Frame › Create Perspective Ruler: a perspective ruler of `points` vanishing
    /// points as measured, on a new layer (or the chosen one).
    pub fn create_perspective(&mut self, points: u8, new_layer: bool) -> bool {
        let (w, h) = self.document.size();
        self.perspective_add(Ruler::perspective(points.clamp(1, 3), w, h), !new_layer)
    }

    /// The figure the figure ruler makes in the box from `a` to `b`, upright.
    fn figure_in(&self, a: Vec2, b: Vec2) -> Ruler {
        let centre = (a + b) * 0.5;
        let radii = Vec2::new((b.x - a.x).abs() / 2.0, (b.y - a.y).abs() / 2.0);
        let shapes = self.shapes();
        match shapes.figure {
            FIGURE_RECTANGLE => Ruler::Polygon { centre, radii, angle: 0.0, corners: 4, rect: true },
            FIGURE_POLYGON => Ruler::Polygon { centre, radii, angle: 0.0, corners: shapes.corners, rect: false },
            _ => Ruler::Ellipse { centre, radii, angle: 0.0 },
        }
    }

    /// What shows of a ruler being made over several presses (canvas).
    pub fn ruler_sketch(&self) -> Option<RulerSketch> {
        if let Some(d) = self.ruler_drag.filter(|d| d.kind == FIGURE) {
            let e = self.figure_in(d.from, d.to);
            return Some(RulerSketch::Ellipse { centre: (d.from + d.to) * 0.5, path: e.path() });
        }
        if let Some(d) = self.ruler_drag.filter(|d| d.kind == PERSPECTIVE) {
            return Some(RulerSketch::Guide { a: d.from, b: d.to });
        }
        if let Some(d) =
            self.ruler_drag.filter(|d| d.kind == SPECIAL && self.ruler_shapes.special == SPECIAL_CONCENTRIC)
        {
            let e = self.concentric_in(d.from, d.to);
            return Some(RulerSketch::Ellipse { centre: d.from, path: e.path() });
        }
        // the figure tool's line being dragged out
        // (the straight line of a key held only while Preferences shows it)
        let shown = self.prefs.more.line_preview || self.figure != Some(super::figures::IN_HAND);
        if let Some(d) = self.ruler_drag.filter(|d| d.kind == LINEAR && self.figure.is_some() && shown) {
            return Some(RulerSketch::Curve { points: Vec::new(), path: vec![d.from, d.to] });
        }
        match &self.ruler_making {
            Some(RulerMaking::Curve(points)) => {
                let mut through = points.clone();
                through.extend(self.hover.filter(|_| !self.point_held()));
                let path = if through.len() >= 2 { self.curve_of(through).path() } else { Vec::new() };
                Some(RulerSketch::Curve { points: points.clone(), path })
            }
            Some(RulerMaking::Bezier { anchors, dragging }) => {
                let mut through = anchors.clone();
                if !dragging && let Some(h) = self.hover {
                    through.push((h, h));
                }
                let path = if through.len() >= 2 { Ruler::Bezier { anchors: through }.path() } else { Vec::new() };
                Some(RulerSketch::Bezier { anchors: anchors.clone(), path })
            }
            Some(RulerMaking::Turning { ellipse, .. }) => {
                Some(RulerSketch::Ellipse { centre: ellipse.ends().0, path: ellipse.path() })
            }
            Some(RulerMaking::Guide(a, b)) => Some(RulerSketch::Guide { a: *a, b: *b }),
            Some(RulerMaking::Special { centre, points }) => {
                let mut through = points.clone();
                through.extend(self.hover.filter(|_| !points.is_empty() && !self.point_held()));
                let curve = self.ruler_shapes.special_curve;
                let path = craftstudiopaint_engine::rulers::special_curve_path(&through, curve);
                let path = if through.len() >= 2 { path } else { Vec::new() };
                Some(RulerSketch::Curve { points: centre.iter().chain(points.iter()).copied().collect(), path })
            }
            Some(RulerMaking::Bend(a, b)) => {
                let c = self.hover.unwrap_or((*a + *b) * 0.5);
                let path = Ruler::Quadratic { points: vec![*a, c, *b] }.path();
                Some(RulerSketch::Curve { points: vec![*a, *b], path })
            }
            None => None,
        }
    }

    pub fn ruler_to(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        if let Some(d) = self.ruler_drag.as_mut() {
            d.to = p;
            self.mark_changed();
        } else if let Some(RulerMaking::Bezier { anchors, dragging: true }) = self.ruler_making.as_mut()
            && let Some(last) = anchors.last_mut()
        {
            last.1 = p;
            self.mark_changed();
        } else if self.point_held()
            && let Some(mut making) = self.ruler_making.take()
        {
            if let RulerMaking::Curve(points) | RulerMaking::Special { points, .. } = &mut making {
                self.point_goes(points, p, at);
            }
            self.ruler_making = Some(making);
            self.mark_changed();
        }
    }

    pub(super) fn ruler_lays_points(&self) -> bool {
        matches!(
            self.ruler_making,
            Some(RulerMaking::Curve(_) | RulerMaking::Bezier { .. } | RulerMaking::Special { .. })
        )
    }

    /// The last point of a curve being laid (a ruler's, a figure's) is taken back; false when none is.
    pub(super) fn ruler_point_back(&mut self) -> bool {
        let left = match self.ruler_making.as_mut() {
            Some(RulerMaking::Curve(points)) => {
                points.pop();
                !points.is_empty()
            }
            Some(RulerMaking::Bezier { anchors, dragging }) => {
                anchors.pop();
                *dragging = false;
                !anchors.is_empty()
            }
            Some(RulerMaking::Special { centre, points }) => {
                points.pop().is_some() && (centre.is_some() || !points.is_empty())
            }
            _ => return false,
        };
        if !left {
            self.ruler_making = None;
        }
        true
    }

    /// The ruler being dragged out (or made over several presses) is called off.
    pub fn ruler_cancel(&mut self) -> bool {
        let had = self.ruler_drag.take().is_some() | self.ruler_making.take().is_some();
        self.figure = None;
        if had {
            self.mark_changed();
        }
        had
    }

    /// The ruler is let go: it goes on the chosen layer as an undo step named after its kind
    /// (a press without a drag makes none).
    pub fn ruler_end(&mut self) -> bool {
        self.point_let_go();
        // a Bézier anchor's handle is set: the next press makes the next anchor
        if let Some(RulerMaking::Bezier { dragging, .. }) = self.ruler_making.as_mut() {
            *dragging = false;
            self.mark_changed();
            return false;
        }
        let Some(d) = self.ruler_drag.take() else { return false };
        self.mark_changed();
        if matches!(d.kind, SPECIAL | GUIDE) {
            return self.special_end(d);
        }
        if d.from.distance(d.to) < 1.0 {
            return false;
        }
        let ruler = match d.kind {
            SYMMETRY => Ruler::Symmetry { a: d.from, b: d.to, lines: self.ruler_lines, mirror: self.ruler_mirror },
            FIGURE => {
                // measured: let go, the figure turns with the pointer until a press fixes it
                // (the figure tool's rectangle is fixed at once: Adjust angle after fixed off)
                let e = self.figure_in(d.from, d.to);
                if let Some(sub) = self.figure
                    && !self.figure_turns(sub)
                {
                    return self.ruler_add(e, FIGURE);
                }
                let centre = (d.from + d.to) * 0.5;
                let v = d.to - centre;
                self.ruler_making = Some(RulerMaking::Turning { ellipse: e, from_angle: v.y.atan2(v.x) });
                return false;
            }
            PERSPECTIVE if self.ruler_shapes.process == PROCESS_ADD_GUIDE => {
                // a guide along the drag, to the vanishing point it points at
                let Some(base) = self
                    .document
                    .layer(self.layer)
                    .and_then(|l| l.rulers.iter().find(|r| matches!(r, Ruler::Perspective { .. })))
                    .cloned()
                else {
                    return false;
                };
                let r = base.with_guide_along(d.from, d.to);
                return self.perspective_replace(r, "Perspective ruler");
            }
            PERSPECTIVE => {
                // the first guide waits for the second; where they meet is the vanishing point
                // (added to the chosen layer's perspective ruler, else a new one)
                let Some(RulerMaking::Guide(a, b)) = self.ruler_making.take() else {
                    self.ruler_making = Some(RulerMaking::Guide(d.from, d.to));
                    return false;
                };
                let base = self
                    .document
                    .layer(self.layer)
                    .and_then(|l| l.rulers.iter().find(|r| matches!(r, Ruler::Perspective { .. })))
                    .cloned()
                    .unwrap_or(Ruler::new_perspective(Vec::new(), Vec::new()));
                let Some(r) = base.with_vanishing_point((a, b), (d.from, d.to)) else { return false };
                let on_layer = self.ruler_shapes.perspective_on_layer;
                return self.perspective_add(r, on_layer);
            }
            // the figure tool's curve: bent by the pointer until a press (measured)
            _ if self.figure == Some(super::figures::BEND) => {
                self.ruler_making = Some(RulerMaking::Bend(d.from, d.to));
                return false;
            }
            _ => Ruler::Line { a: d.from, b: d.to },
        };
        self.ruler_add(ruler, d.kind)
    }

    /// The rulers to show (canvas): the chosen layer's, every layer's guides, and the one being
    /// dragged out.
    pub fn rulers_shown(&self) -> Vec<Ruler> {
        let mut out = self.document.layer(self.layer).map_or(Vec::new(), |l| l.rulers.clone());
        for l in self.document.all() {
            if l.id != self.layer {
                out.extend(l.rulers.iter().filter(|r| matches!(r, Ruler::Guide { .. })).cloned());
            }
        }
        if let Some(d) = self.ruler_drag {
            match d.kind {
                SPECIAL | GUIDE => {
                    let kind = if d.kind == GUIDE { SPECIAL_GUIDE } else { self.ruler_shapes.special };
                    let v = d.to - d.from;
                    match kind {
                        SPECIAL_PARALLEL if v.length() >= 1.0 => out.push(Ruler::Parallel { a: d.from, b: d.to }),
                        SPECIAL_GUIDE if v.length() >= 1.0 => {
                            out.push(Ruler::Guide { at: d.to, across: v.x.abs() >= v.y.abs() })
                        }
                        SPECIAL_RADIAL => out.push(Ruler::Radial { centre: d.from }),
                        _ => {}
                    }
                }
                SYMMETRY => {
                    out.push(Ruler::Symmetry { a: d.from, b: d.to, lines: self.ruler_lines, mirror: self.ruler_mirror })
                }
                FIGURE | PERSPECTIVE => {}
                _ if self.figure.is_some() => {}
                _ => out.push(Ruler::Line { a: d.from, b: d.to }),
            }
        }
        out
    }

    /// The ruler of the chosen layer (straight, curve or ellipse) a stroke starting at screen
    /// point `at` follows, as it shows on the screen.
    pub(super) fn ruler_for(&self, at: Vec2) -> Option<Ruler> {
        if !self.snap_rulers {
            return None;
        }
        let m = self.to_screen();
        let reach = SNAP_REACH * self.viewport.density.max(0.1);
        self.document
            .layer(self.layer)?
            .rulers
            .iter()
            .filter(|r| r.snaps())
            .map(|r| {
                let on_screen = r.mapped(|p| m.apply(p));
                (on_screen.nearest(at).1, on_screen)
            })
            .filter(|(d, _)| *d < reach)
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, r)| r)
    }

    /// Whether strokes snap to guides, special rulers and perspective rulers (View › Snap › Snap
    /// to special rulers, on at first).
    pub fn snap_special(&self) -> bool {
        self.snap_special
    }

    pub fn set_snap_special(&mut self, on: bool) {
        self.snap_special = on;
        self.mark_changed();
    }

    /// The guide (on any layer) a stroke starting at screen point `at` keeps to: the nearest within
    /// the snapping reach, as it shows on the screen; when snapping to special rulers is on.
    pub(super) fn guide_for(&self, at: Vec2) -> Option<Ruler> {
        if !self.snap_special {
            return None;
        }
        let m = self.to_screen();
        let reach = SNAP_REACH * self.viewport.density.max(0.1);
        self.document
            .all()
            .iter()
            .flat_map(|l| l.rulers.iter())
            .filter(|r| matches!(r, Ruler::Guide { .. }))
            .map(|r| {
                let on_screen = r.mapped(|p| m.apply(p));
                (on_screen.nearest(at).1, on_screen)
            })
            .filter(|(d, _)| *d < reach)
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, r)| r)
    }

    /// The line (or curve) a stroke starting at screen point `at` follows on the chosen layer's
    /// special rulers, on the screen: the first of them in the order parallel line, parallel
    /// curve, radial line, radial curve, concentric circle takes it, however far it starts; when
    /// snapping to special rulers is on.
    pub(super) fn special_for(&self, at: Vec2) -> Option<Ruler> {
        if !self.snap_special {
            return None;
        }
        let m = self.to_screen();
        let rulers = &self.document.layer(self.layer)?.rulers;
        (0..5).find_map(|rank| {
            rulers.iter().find(|r| r.special_rank() == Some(rank))?.mapped(|p| m.apply(p)).special_guide(at)
        })
    }

    /// The chosen layer's perspective ruler as it shows on the screen (every stroke on its layer
    /// takes one of its ways), when snapping to special rulers is on (Snap to ruler doesn't
    /// count: only special rulers' or the grid's switch makes the perspective snap, and its ways
    /// want the special rulers').
    pub(super) fn perspective_for(&self) -> Option<Ruler> {
        if !self.snap_special {
            return None;
        }
        let m = self.to_screen();
        self.document
            .layer(self.layer)?
            .rulers
            .iter()
            .find(|r| matches!(r, Ruler::Perspective { .. }))
            .map(|r| r.mapped(|p| m.apply(p)))
    }

    /// The straight line a stroke from screen point `start` heading to `now` takes on perspective
    /// ruler `r` (on the screen), the pen held `held` seconds: along the way nearest its heading
    /// (measured); none until it has gone [`AIM_REACH`] or been held [`AIM_TIME`] (and moved at
    /// all).
    pub(super) fn perspective_line(&self, r: &Ruler, start: Vec2, now: Vec2, held: f64) -> Option<Ruler> {
        let d = now - start;
        let len = d.length();
        if (len < AIM_REACH * self.viewport.density.max(0.1) && held < AIM_TIME) || len < 1e-3 {
            return None;
        }
        let way = r.perspective_way_with(start, d * (1.0 / len), self.perspective_toggles)?;
        Some(Ruler::Line { a: start, b: start + way * 100.0 })
    }

    /// The chosen layer's symmetry ruler, if it has one (its last).
    pub(super) fn symmetry_for(&self) -> Option<Ruler> {
        self.document.layer(self.layer)?.rulers.iter().rev().find(|r| matches!(r, Ruler::Symmetry { .. })).cloned()
    }

    /// Screen point `at` taken onto ruler `r` (as it shows on the screen).
    pub(super) fn onto_ruler(&self, r: &Ruler, at: Vec2) -> Vec2 {
        r.nearest(at).0
    }
}

/// `dabs` with each copy a symmetry ruler makes of them (the first copy is the stroke itself).
pub(super) fn with_copies(ruler: Option<&Ruler>, dabs: &[Dab]) -> Vec<Dab> {
    let Some(r) = ruler else { return dabs.to_vec() };
    let copies = r.copies();
    let mut out = Vec::with_capacity(dabs.len() * copies.len().max(1));
    for c in &copies {
        for d in dabs {
            let (p, angle) = r.place(*c, Vec2::new(d.x, d.y), d.angle);
            let (v, _) = r.place(*c, Vec2::new(d.x + d.dx, d.y + d.dy), 0.0);
            let mut m = *d;
            m.x = p.x;
            m.y = p.y;
            m.angle = angle;
            m.dx = v.x - p.x;
            m.dy = v.y - p.y;
            if let Some(disc) = m.spray.as_mut() {
                let (q, _) = r.place(*c, Vec2::new(disc.x, disc.y), 0.0);
                (disc.x, disc.y) = (q.x, q.y);
            }
            if c.mirror {
                m.flip_x = !m.flip_x;
            }
            out.push(m);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{PenState, Viewport};
    use craftstudiopaint_engine::document::Document;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(400, 300, 72));
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        e.reset_display();
        e
    }

    /// A stroke through `pts` with the pen read every 2 px along the way.
    fn dense_stroke(e: &mut Editor, pts: &[(f32, f32)]) {
        let mut out = vec![pts[0]];
        for w in pts.windows(2) {
            let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
            let n = (a.distance(b) / 2.0).ceil().max(1.0) as usize;
            out.extend((1..=n).map(|k| {
                let p = a + (b - a) * (k as f32 / n as f32);
                (p.x, p.y)
            }));
        }
        stroke(e, &out);
    }

    fn stroke(e: &mut Editor, pts: &[(f32, f32)]) {
        let mut t = 0.0;
        e.stroke_begin(Vec2::new(pts[0].0, pts[0].1), PenState::new(1.0, t));
        for p in &pts[1..] {
            t += 0.01;
            e.stroke_to(Vec2::new(p.0, p.1), PenState::new(1.0, t));
        }
        e.stroke_end();
        e.flush();
    }

    /// The canvas point under screen point (x, y).
    fn canvas(e: &Editor, x: f32, y: f32) -> Vec2 {
        e.screen_to_canvas(Vec2::new(x, y)).unwrap()
    }

    #[test]
    fn a_stroke_takes_a_ruler_only_strictly_inside_32_dp() {
        let mut e = editor();
        assert!(e.ruler_begin(Vec2::new(50.0, 100.0), LINEAR));
        e.ruler_to(Vec2::new(350.0, 100.0));
        assert!(e.ruler_end());
        let mid = canvas(&e, 200.0, 100.0);
        // at 150 %: 48 screen pixels
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.5, insets: [0.0; 4] });
        let on = e.to_screen().apply(mid);
        let snaps = |off: f32| e.ruler_for(Vec2::new(on.x, on.y + off)).is_some();
        assert!(snaps(0.0) && snaps(47.0) && snaps(-47.0));
        assert!(!snaps(48.5) && !snaps(49.0) && !snaps(-49.0));
    }

    #[test]
    fn a_straight_ruler_is_dragged_out_and_strokes_started_near_it_follow_it() {
        let mut e = editor();
        assert!(e.ruler_begin(Vec2::new(50.0, 100.0), LINEAR));
        e.ruler_to(Vec2::new(350.0, 100.0));
        assert_eq!(e.rulers_shown().len(), 1);
        assert!(e.ruler_end());
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Linear ruler"));
        // a wavy stroke starting 20 px off it is drawn along it
        stroke(&mut e, &[(100.0, 80.0), (150.0, 70.0), (200.0, 130.0), (250.0, 90.0)]);
        let px = e.document().layer(e.layer()).unwrap().pixels.clone();
        let on = canvas(&e, 175.0, 100.0);
        let off = canvas(&e, 150.0, 70.0);
        assert!(px.pixel(on.x as u32, on.y as u32)[3] > 0);
        assert_eq!(px.pixel(off.x as u32, off.y as u32)[3], 0);
        // one started far from it draws freely; with snapping off it does too
        e.set_snap_rulers(false);
        stroke(&mut e, &[(100.0, 90.0), (150.0, 70.0)]);
        let px = e.document().layer(e.layer()).unwrap().pixels.clone();
        // (the pencil's paper may leave the very pixel bare: any paint round it)
        let free = canvas(&e, 145.0, 72.0);
        let painted = (-3i32..=3)
            .any(|dy| (-3i32..=3).any(|dx| px.pixel((free.x as i32 + dx) as u32, (free.y as i32 + dy) as u32)[3] > 0));
        assert!(painted);
        // undone, the ruler goes
        e.undo();
        e.undo();
        e.undo();
        assert!(e.rulers_shown().is_empty());
    }

    #[test]
    fn a_quick_stroke_round_an_ellipse_ruler_keeps_to_it() {
        let mut e = editor();
        let (mid, radii) = (canvas(&e, 200.0, 150.0), Vec2::new(100.0, 100.0));
        let ring = Ruler::Ellipse { centre: mid, radii, angle: 0.0 };
        let id = e.layer();
        e.document.layer_mut(id).expect("layer").rulers.push(ring);
        // five samples over half the ring, 45 degrees apart
        let m = e.to_screen();
        let on: Vec<(f32, f32)> = (0..5)
            .map(|k| {
                let a = (k as f32 * 45.0).to_radians();
                let p = m.apply(Vec2::new(mid.x + 100.0 * a.cos(), mid.y + 100.0 * a.sin()));
                (p.x, p.y)
            })
            .collect();
        stroke(&mut e, &on);
        let px = e.document().layer(e.layer()).unwrap().pixels.clone();
        // half way between two samples the ring runs 7.6 px outside the straight line
        let painted = |r: f32| {
            let a = 67.5f32.to_radians();
            let (x, y) = (mid.x + r * a.cos(), mid.y + r * a.sin());
            (-1i32..=1).any(|dy| (-1i32..=1).any(|dx| px.pixel((x as i32 + dx) as u32, (y as i32 + dy) as u32)[3] > 0))
        };
        assert!(painted(100.0));
    }

    #[test]
    fn a_symmetry_ruler_draws_each_stroke_mirrored() {
        let mut e = editor();
        e.ruler_begin(Vec2::new(200.0, 20.0), SYMMETRY);
        e.ruler_to(Vec2::new(200.0, 280.0));
        e.ruler_end();
        stroke(&mut e, &[(120.0, 150.0), (160.0, 150.0)]);
        let px = e.document().layer(e.layer()).unwrap().pixels.clone();
        let (a, b) = (canvas(&e, 140.0, 150.0), canvas(&e, 260.0, 150.0));
        // (the pencil's paper may leave the very pixel bare: any paint round it)
        let painted = |p: Vec2| {
            (-3i32..=3)
                .any(|dy| (-3i32..=3).any(|dx| px.pixel((p.x as i32 + dx) as u32, (p.y as i32 + dy) as u32)[3] > 0))
        };
        assert!(painted(a));
        assert!(painted(b), "the mirror image");
        // a press without a drag makes no ruler; kinds not built make none
        assert!(e.ruler_begin(Vec2::new(10.0, 10.0), LINEAR));
        assert!(!e.ruler_end());
        assert!(!e.ruler_begin(Vec2::new(10.0, 10.0), 3));
    }

    fn press(e: &mut Editor, kind: u8, x: f32, y: f32) {
        assert!(e.ruler_begin(Vec2::new(x, y), kind));
        e.ruler_to(Vec2::new(x, y));
        e.ruler_end();
    }

    #[test]
    fn a_curve_ruler_is_pressed_out_and_ended_by_a_double_press() {
        let mut e = editor();
        press(&mut e, CURVE, 50.0, 100.0);
        press(&mut e, CURVE, 150.0, 200.0);
        e.hover_at(Some(Vec2::new(250.0, 100.0)));
        // while made: its points and the curve on to the pointer, no ruler yet
        match e.ruler_sketch() {
            Some(RulerSketch::Curve { points, path }) => assert!(points.len() == 2 && path.len() > 2),
            other => panic!("{other:?}"),
        }
        assert!(e.rulers_shown().is_empty() && e.ruler_making());
        press(&mut e, CURVE, 250.0, 100.0);
        press(&mut e, CURVE, 350.0, 200.0);
        // with the preferences' double press off it isn't the end: Enter is
        e.set_prefs(crate::prefs::Prefs { double_press_shape: false, ..e.prefs().clone() });
        press(&mut e, CURVE, 350.5, 200.0);
        assert!(e.ruler_making());
        assert!(matches!(e.ruler_sketch(), Some(RulerSketch::Curve { points, .. }) if points.len() == 4));
        e.set_prefs(crate::prefs::Prefs { double_press_shape: true, ..e.prefs().clone() });
        // the double press's second press, on the last point: done, one step
        press(&mut e, CURVE, 350.5, 200.0);
        assert!(!e.ruler_making());
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Curve ruler"));
        let rulers = e.rulers_shown();
        assert!(matches!(&rulers[..], [Ruler::Curve { points }] if points.len() == 4));
        // a wavy stroke started near it follows the curve (measured)
        let wavy: Vec<(f32, f32)> = (0..=16)
            .map(|k| (60.0 + 5.0 * k as f32, 110.0 + 5.0 * k as f32 + if k % 2 == 0 { 12.0 } else { -12.0 }))
            .collect();
        stroke(&mut e, &wavy);
        let px = e.document().layer(e.layer()).unwrap().pixels.clone();
        let on = e.screen_to_canvas(e.to_screen().apply(rulers[0].path()[12])).unwrap();
        let off = canvas(&e, 100.0, 120.0);
        assert!(px.pixel(on.x as u32, on.y as u32)[3] > 0);
        assert_eq!(px.pixel(off.x as u32, off.y as u32)[3], 0);
        // Esc calls one being made off
        press(&mut e, CURVE, 10.0, 10.0);
        assert!(e.ruler_cancel() && !e.ruler_making());
    }

    #[test]
    fn a_perspective_rulers_strokes_run_toward_its_point_across_or_down() {
        let mut e = editor();
        assert!(e.create_perspective(1, true));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Perspective ruler"));
        let layer = e.document().layer(e.layer()).expect("layer").clone();
        assert_eq!(layer.name, "Perspective ruler 1");
        // right above the paper (measured)
        assert_eq!(e.document().layers.first().map(|l| l.id), Some(layer.id));
        // the point is the canvas's middle: a stroke from up left heading roughly to it runs
        // straight at it; one roughly across runs across
        let vp = e.to_screen().apply(Vec2::new(200.0, 150.0));
        let start = vp + Vec2::new(-120.0, -60.0);
        stroke(&mut e, &[(start.x, start.y), (start.x + 30.0, start.y + 20.0), (start.x + 80.0, start.y + 35.0)]);
        let px = e.document().layer(e.layer()).unwrap().pixels.clone();
        let on = canvas(&e, start.x + 50.0, start.y + 25.0);
        let off = canvas(&e, start.x + 50.0, start.y + 25.0 + 12.0);
        assert!(px.pixel(on.x as u32, on.y as u32)[3] > 0, "along the line to the point");
        assert_eq!(px.pixel(off.x as u32, off.y as u32)[3], 0);
        stroke(&mut e, &[(60.0, 250.0), (100.0, 255.0), (160.0, 262.0)]);
        let px = e.document().layer(e.layer()).unwrap().pixels.clone();
        // (the pencil's paper leaves gaps: some ink along the line there)
        let across = canvas(&e, 150.0, 250.0);
        assert!((0..20u32).any(|k| px.pixel(across.x as u32 - 10 + k, across.y as u32)[3] > 0), "across");
        // two dragged guides make a vanishing point on a new layer when none is chosen
        let mut e = editor();
        for (a, b) in [((50.0, 250.0), (150.0, 200.0)), ((50.0, 50.0), (150.0, 90.0))] {
            assert!(e.ruler_begin(Vec2::new(a.0, a.1), PERSPECTIVE));
            e.ruler_to(Vec2::new(b.0, b.1));
            e.ruler_end();
        }
        let r = e.document().layer(e.layer()).and_then(|l| l.rulers.first().cloned());
        assert!(matches!(r, Some(Ruler::Perspective { ref points, .. }) if points.len() == 1), "{r:?}");
        // the object tool drags its vanishing point (one step)
        let Some(Ruler::Perspective { points, .. }) = r else { return };
        let vp = e.to_screen().apply(points[0]);
        assert_eq!(e.perspective_handles().points.len(), 1);
        assert!(e.object_press(vp));
        e.object_to(vp + Vec2::new(-20.0, 10.0));
        e.object_release();
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Perspective ruler"));
        let moved = e.document().layer(e.layer()).and_then(|l| l.rulers.first().cloned());
        let Some(Ruler::Perspective { points: after, .. }) = moved else { panic!() };
        assert!(e.to_screen().apply(after[0]).distance(vp + Vec2::new(-20.0, 10.0)) < 0.5);
    }

    #[test]
    fn polyline_and_bezier_curve_rulers_and_polygon_figures_are_made() {
        let mut e = editor();
        e.set_ruler_shapes(RulerShapes { curve: CURVE_POLYLINE, ..RulerShapes::default() });
        press(&mut e, CURVE, 50.0, 50.0);
        press(&mut e, CURVE, 150.0, 120.0);
        press(&mut e, CURVE, 250.0, 50.0);
        press(&mut e, CURVE, 250.5, 50.0);
        assert!(matches!(e.rulers_shown().last(), Some(Ruler::Polyline { points }) if points.len() == 3));
        // the Bézier: anchors pressed and dragged to their handles, a double press ends it
        e.set_ruler_shapes(RulerShapes { curve: CURVE_BEZIER, ..RulerShapes::default() });
        for (a, h) in [((50.0, 200.0), (100.0, 160.0)), ((250.0, 250.0), (300.0, 290.0))] {
            assert!(e.ruler_begin(Vec2::new(a.0, a.1), CURVE));
            e.ruler_to(Vec2::new(h.0, h.1));
            e.ruler_end();
        }
        assert!(matches!(e.ruler_sketch(), Some(RulerSketch::Bezier { ref anchors, .. }) if anchors.len() == 2));
        assert!(e.ruler_begin(Vec2::new(250.5, 250.0), CURVE));
        e.ruler_end();
        assert!(matches!(e.rulers_shown().last(), Some(Ruler::Bezier { anchors }) if anchors.len() == 2));
        // a hexagon dragged out and fixed where it was let go
        e.set_ruler_shapes(RulerShapes { figure: FIGURE_POLYGON, ..RulerShapes::default() });
        assert!(e.ruler_begin(Vec2::new(100.0, 100.0), FIGURE));
        e.ruler_to(Vec2::new(200.0, 200.0));
        e.ruler_end();
        assert!(e.ruler_begin(Vec2::new(200.0, 200.0), FIGURE));
        e.ruler_end();
        assert!(matches!(e.rulers_shown().last(), Some(Ruler::Polygon { corners: 6, rect: false, .. })));
    }

    #[test]
    fn a_figure_ruler_is_dragged_out_turned_and_fixed() {
        let mut e = editor();
        assert!(e.ruler_begin(Vec2::new(100.0, 100.0), FIGURE));
        e.ruler_to(Vec2::new(300.0, 200.0));
        // while dragged: the ellipse inscribed in the box, a cross at its middle (measured)
        match e.ruler_sketch() {
            Some(RulerSketch::Ellipse { centre, .. }) => assert!(centre.distance(canvas(&e, 200.0, 150.0)) < 0.5),
            other => panic!("{other:?}"),
        }
        assert!(!e.ruler_end());
        assert!(e.ruler_making());
        // the pointer turns it a quarter; a press fixes it
        e.hover_at(Some(Vec2::new(200.0 - 50.0, 150.0 + 100.0)));
        assert!(e.ruler_begin(Vec2::new(150.0, 250.0), FIGURE));
        e.ruler_end();
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Figure ruler"));
        let rulers = e.rulers_shown();
        let Some(Ruler::Ellipse { radii, angle, .. }) = rulers.first() else { panic!("{rulers:?}") };
        let (w, h) =
            (canvas(&e, 300.0, 0.0).x - canvas(&e, 100.0, 0.0).x, canvas(&e, 0.0, 200.0).y - canvas(&e, 0.0, 100.0).y);
        assert!((radii.x - w / 2.0).abs() < 0.5 && (radii.y - h / 2.0).abs() < 0.5);
        assert!((angle - std::f32::consts::FRAC_PI_2).abs() < 0.05, "{angle}");
        // a stroke started near it follows it round
        let top = e.to_screen().apply(rulers[0].nearest(canvas(&e, 200.0, 40.0)).0);
        stroke(&mut e, &[(top.x + 5.0, top.y + 3.0), (top.x + 30.0, top.y - 10.0)]);
        let px = e.document().layer(e.layer()).unwrap().pixels.clone();
        // the pencil's grainy paper leaves pixels bare: its ink, wherever it lies, along the ruler
        let (mut inked, mut off) = (0, 0);
        for y in 0..px.height() {
            for x in 0..px.width() {
                if px.pixel(x, y)[3] > 0 {
                    inked += 1;
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    off += usize::from(rulers[0].nearest(p).0.distance(p) > 8.0);
                }
            }
        }
        assert!(inked > 0 && off * 10 <= inked, "{inked} {off}");
    }
    #[test]
    fn a_perspective_rulers_handles_turn_slide_and_move_it_and_the_processes_take_away_and_add() {
        let mut e = editor();
        e.actual_size();
        assert!(e.create_perspective(2, false));
        let persp = |e: &Editor| {
            e.document()
                .layer(e.layer())
                .and_then(|l| l.rulers.iter().find(|r| matches!(r, Ruler::Perspective { .. })).cloned())
        };
        let h = e.perspective_handles();
        // measured: two bullseyes, the eye level's disc with a dot each side, four guides each
        // with a white circle, two dots and a diamond, and the cross
        assert_eq!((h.points.len(), h.guides.len()), (2, 4));
        assert!(h.level.is_some() && h.mover.is_some());
        let (c, dots) = h.level.unwrap();
        assert!((dots[1].distance(c) - 50.0).abs() < 0.01, "75 px at 150 %");
        // the cross moves it all
        let before = persp(&e).unwrap();
        let mover = h.mover.unwrap();
        assert!(e.object_press(mover));
        e.object_to(mover + Vec2::new(10.0, 5.0));
        e.object_release();
        assert_eq!(persp(&e).unwrap(), before.moved_by(Vec2::new(10.0, 5.0)));
        assert!(e.undo());
        // a guide's white circle turns the guide about its point; its blue dot slides the point
        let (circle, gdots, _) = e.perspective_handles().guides[0];
        assert!(e.object_press(circle));
        e.object_to(circle + Vec2::new(0.0, 30.0));
        e.object_release();
        let Some(Ruler::Perspective { points, guides, .. }) = persp(&e) else { panic!() };
        let Some(Ruler::Perspective { points: p0, guides: g0, .. }) = Some(before.clone()) else { panic!() };
        assert_eq!(points, p0);
        assert!(guides[0].1.distance(g0[0].1) > 20.0 && guides[1] == g0[1]);
        assert!(e.undo());
        assert!(e.object_press(gdots[0]));
        e.object_to(gdots[0] + Vec2::new(-40.0, 0.0));
        e.object_release();
        let Some(Ruler::Perspective { points, guides, .. }) = persp(&e) else { panic!() };
        // the point slid along its guide: still on the line through the guide's point
        let (vp, g) = (points[0], guides[0].1);
        let on = Ruler::Line { a: p0[0], b: g0[0].1 };
        assert!(on.distance(vp) < 0.01 && vp.distance(p0[0]) > 5.0 && g == g0[0].1);
        assert!(e.undo());
        // Delete vanishing point: two points become one, a lone point's ruler goes
        e.set_ruler_shapes(RulerShapes { process: PROCESS_DELETE_POINT, ..e.ruler_shapes() });
        let vp1 = e.to_screen().apply(p0[1]);
        assert!(!e.ruler_begin(vp1, PERSPECTIVE));
        let Some(Ruler::Perspective { points, guides, .. }) = persp(&e) else { panic!() };
        assert!(points.len() == 1 && guides.len() == 2 && guides.iter().all(|(k, _)| *k == 0));
        // Delete guide: a press on one
        e.set_ruler_shapes(RulerShapes { process: PROCESS_DELETE_GUIDE, ..e.ruler_shapes() });
        let on_guide = e.to_screen().apply((points[0] + guides[0].1) * 0.5);
        e.ruler_begin(on_guide, PERSPECTIVE);
        let Some(Ruler::Perspective { guides, .. }) = persp(&e) else { panic!() };
        assert_eq!(guides.len(), 1);
        // Add guide: a drag pointing at the point
        e.set_ruler_shapes(RulerShapes { process: PROCESS_ADD_GUIDE, ..e.ruler_shapes() });
        let vp = points[0];
        let (a, b) =
            (e.to_screen().apply(vp + Vec2::new(100.0, 100.0)), e.to_screen().apply(vp + Vec2::new(60.0, 60.0)));
        assert!(e.ruler_begin(a, PERSPECTIVE));
        e.ruler_to(b);
        e.ruler_end();
        let Some(Ruler::Perspective { guides, .. }) = persp(&e) else { panic!() };
        assert_eq!(guides.len(), 2);
        assert_eq!(guides[1], (0, vp + Vec2::new(100.0, 100.0)));
        e.set_ruler_shapes(RulerShapes { process: PROCESS_DELETE_POINT, ..e.ruler_shapes() });
        let only = e.to_screen().apply(vp);
        e.ruler_begin(only, PERSPECTIVE);
        assert!(persp(&e).is_none());
    }

    fn special_kind(e: &mut Editor, kind: u8) {
        let s = e.ruler_shapes();
        e.set_ruler_shapes(RulerShapes { special: kind, ..s });
    }

    fn drag(e: &mut Editor, kind: u8, a: (f32, f32), b: (f32, f32)) -> bool {
        assert!(e.ruler_begin(Vec2::new(a.0, a.1), kind));
        e.ruler_to(Vec2::new(b.0, b.1));
        e.ruler_end()
    }

    /// Whether the chosen layer has paint within 3 px of screen point (x, y).
    fn painted(e: &Editor, x: f32, y: f32) -> bool {
        let px = &e.document().layer(e.layer()).unwrap().pixels;
        let p = canvas(e, x, y);
        (-3i32..=3).any(|dy| (-3i32..=3).any(|dx| px.pixel((p.x as i32 + dx) as u32, (p.y as i32 + dy) as u32)[3] > 0))
    }

    #[test]
    fn the_special_ruler_starts_as_a_parallel_line_with_a_spline_curve() {
        let mut e = editor();
        let s = e.ruler_shapes();
        assert_eq!(
            (s.special, s.special_curve, s.keep_aspect, s.aspect, s.adjust_angle),
            (0, 1, false, (1.0, 1.0), true)
        );
        let rows = crate::panels::ruler_rows(&e, SPECIAL);
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Special ruler",
                "Curve",
                "Keep aspect ratio",
                "W",
                "H",
                "Adjust angle after fixed",
                "Snap angle",
                "Create at editing layer"
            ]
        );
        // a parallel line takes no curve; a parallel curve does; the aspect only for a circle
        assert!(!rows[1].enabled && !rows[2].enabled);
        special_kind(&mut e, SPECIAL_PARALLEL_CURVE);
        assert!(crate::panels::ruler_rows(&e, SPECIAL)[1].enabled);
        special_kind(&mut e, SPECIAL_CONCENTRIC);
        assert!(crate::panels::set_property(&mut e, crate::panels::ruler_item::KEEP_ASPECT, 1.0));
        assert!(crate::panels::set_property(&mut e, crate::panels::ruler_item::ASPECT_H, 0.5));
        assert_eq!(e.ruler_shapes().aspect, (1.0, 0.5));
        assert!(crate::panels::set_property(&mut e, crate::panels::ruler_item::ASPECT_W, 50.0));
        assert_eq!(e.ruler_shapes().aspect.0, ASPECT_RATE.1);
        // the guide sub tool shows nothing; the multiple curve isn't built
        assert!(crate::panels::ruler_rows(&e, GUIDE).is_empty());
        special_kind(&mut e, SPECIAL_MULTI_CURVE);
        assert!(!e.ruler_begin(Vec2::new(10.0, 10.0), SPECIAL));
    }

    #[test]
    fn a_parallel_line_ruler_takes_every_stroke_at_its_angle() {
        let mut e = editor();
        // dragged at 30° (down the screen to the right)
        assert!(drag(&mut e, SPECIAL, (100.0, 100.0), (186.6, 150.0)));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Special ruler"));
        assert!(matches!(e.rulers_shown().last(), Some(Ruler::Parallel { .. })));
        // a stroke far from it runs at 30° from its own start
        stroke(&mut e, &[(50.0, 150.0), (100.0, 140.0), (150.0, 150.0), (200.0, 160.0)]);
        assert!(painted(&e, 125.0, 193.3));
        assert!(!painted(&e, 150.0, 150.0));
        // with Snap to special rulers off, strokes go free
        e.set_snap_special(false);
        stroke(&mut e, &[(250.0, 50.0), (300.0, 50.0)]);
        assert!(painted(&e, 280.0, 50.0));
        e.set_snap_special(true);
        // a straight ruler near the start comes first
        assert!(drag(&mut e, LINEAR, (200.0, 250.0), (380.0, 250.0)));
        stroke(&mut e, &[(220.0, 240.0), (300.0, 230.0)]);
        assert!(painted(&e, 280.0, 250.0) && !painted(&e, 300.0, 230.0));
    }

    #[test]
    fn a_radial_line_ruler_is_one_press_and_strokes_run_through_its_centre() {
        let mut e = editor();
        special_kind(&mut e, SPECIAL_RADIAL);
        // a press without a drag makes it
        assert!(drag(&mut e, SPECIAL, (200.0, 150.0), (200.0, 150.0)));
        assert!(matches!(e.rulers_shown().last(), Some(Ruler::Radial { .. })));
        stroke(&mut e, &[(300.0, 150.0), (350.0, 130.0), (380.0, 160.0)]);
        assert!(painted(&e, 360.0, 150.0));
        assert!(!painted(&e, 350.0, 130.0));
    }

    #[test]
    fn a_concentric_ruler_is_dragged_from_its_middle_then_turned() {
        let mut e = editor();
        special_kind(&mut e, SPECIAL_CONCENTRIC);
        let s = e.ruler_shapes();
        e.set_ruler_shapes(RulerShapes { adjust_angle: false, ..s });
        assert!(drag(&mut e, SPECIAL, (200.0, 150.0), (250.0, 175.0)));
        let Some(Ruler::Concentric { radii, angle, .. }) = e.rulers_shown().last().cloned() else { panic!() };
        let want = canvas(&e, 250.0, 175.0) - canvas(&e, 200.0, 150.0);
        assert!(radii.distance(want) < 0.1 && angle == 0.0, "{radii:?} {want:?}");
        // a stroke from twice as far follows the ellipse twice the size: from 0 to about 85 deg
        // round, looked at away from its ends (where it tapers away)
        dense_stroke(&mut e, &[(300.0, 150.0), (295.0, 185.0), (255.0, 205.0), (205.0, 212.0)]);
        let seen: Vec<(u16, bool)> = (0..=90)
            .step_by(5)
            .map(|deg: u16| {
                let (sn, cs) = f32::from(deg).to_radians().sin_cos();
                (deg, painted(&e, 200.0 + 100.0 * cs, 150.0 + 50.0 * sn))
            })
            .collect();
        assert!(seen.iter().filter(|(deg, _)| (25..=70).contains(deg)).all(|(_, on)| *on), "{seen:?}");
        assert!(!painted(&e, 295.0, 185.0), "{seen:?}");
        // Adjust angle after fixed (on at first): let go, it turns with the pointer until a press
        e.set_ruler_shapes(RulerShapes { adjust_angle: true, ..s });
        e.undo();
        e.undo();
        assert!(!drag(&mut e, SPECIAL, (200.0, 150.0), (250.0, 150.0)));
        assert!(e.ruler_making());
        e.hover_at(Some(Vec2::new(200.0, 200.0)));
        press(&mut e, SPECIAL, 200.0, 200.0);
        let Some(Ruler::Concentric { angle, .. }) = e.rulers_shown().last().cloned() else { panic!() };
        assert!((angle - std::f32::consts::FRAC_PI_2).abs() < 1e-3, "{angle}");
        // with the aspect kept, the rates scaled to cover the drag
        e.set_ruler_shapes(RulerShapes { adjust_angle: false, keep_aspect: true, aspect: (2.0, 1.0), ..s });
        assert!(drag(&mut e, SPECIAL, (100.0, 100.0), (110.0, 140.0)));
        let Some(Ruler::Concentric { radii, .. }) = e.rulers_shown().last().cloned() else { panic!() };
        let down = canvas(&e, 110.0, 140.0).y - canvas(&e, 100.0, 100.0).y;
        assert!((radii.x / radii.y - 2.0).abs() < 1e-3 && (radii.y - down).abs() < 0.1, "{radii:?}");
    }

    #[test]
    fn a_parallel_curve_is_pressed_out_and_strokes_follow_it_offset() {
        let mut e = editor();
        special_kind(&mut e, SPECIAL_PARALLEL_CURVE);
        let s = e.ruler_shapes();
        e.set_ruler_shapes(RulerShapes { special_curve: 0, ..s });
        press(&mut e, SPECIAL, 50.0, 100.0);
        press(&mut e, SPECIAL, 150.0, 100.0);
        press(&mut e, SPECIAL, 150.0, 250.0);
        assert!(e.ruler_making() && e.rulers_shown().is_empty());
        assert!(matches!(e.ruler_sketch(), Some(RulerSketch::Curve { points, .. }) if points.len() == 3));
        // a double press on the last point ends it
        press(&mut e, SPECIAL, 150.0, 250.0);
        assert!(!e.ruler_making());
        assert!(
            matches!(e.rulers_shown().last(), Some(Ruler::ParallelCurve { points, curve: 0 }) if points.len() == 3)
        );
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Special ruler"));
        // 30 px outside: along y 70, round the corner, down x 180
        dense_stroke(&mut e, &[(100.0, 70.0), (140.0, 65.0), (175.0, 80.0), (185.0, 150.0)]);
        assert!(painted(&e, 120.0, 70.0) && painted(&e, 171.2, 78.8) && painted(&e, 180.0, 130.0));
    }

    #[test]
    fn a_radial_curve_takes_its_centre_then_its_points() {
        let mut e = editor();
        special_kind(&mut e, SPECIAL_RADIAL_CURVE);
        press(&mut e, SPECIAL, 200.0, 150.0);
        press(&mut e, SPECIAL, 250.0, 150.0);
        press(&mut e, SPECIAL, 300.0, 170.0);
        assert!(matches!(e.ruler_sketch(), Some(RulerSketch::Curve { points, .. }) if points.len() == 3));
        // Enter ends it too
        assert!(e.ruler_curve_done());
        let Some(Ruler::RadialCurve { centre, points, curve: 1 }) = e.rulers_shown().last().cloned() else { panic!() };
        assert!(centre.distance(canvas(&e, 200.0, 150.0)) < 1e-3 && points.len() == 2);
        // a stroke starting on the curve's own start follows the curve itself
        stroke(&mut e, &[(250.0, 150.0), (280.0, 150.0), (300.0, 175.0)]);
        assert!(painted(&e, 300.0, 170.0));
    }

    #[test]
    fn the_guide_sub_tool_lays_guides_on_a_guide_layer_strokes_on_any_layer_keep_to() {
        let mut e = editor();
        let chosen = e.layer();
        // a drag mostly across makes a guide across through where it was let go
        assert!(drag(&mut e, GUIDE, (50.0, 120.0), (150.0, 125.0)));
        assert_eq!(e.layer(), chosen);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Guide"));
        let guide_layers: Vec<_> = e.document().all().iter().filter(|l| l.name == GUIDE_LAYER).map(|l| l.id).collect();
        assert_eq!(guide_layers.len(), 1);
        assert!(matches!(e.rulers_shown().last(), Some(Ruler::Guide { across: true, .. })));
        // a second goes on the same layer, down this time
        assert!(drag(&mut e, GUIDE, (300.0, 50.0), (305.0, 150.0)));
        assert_eq!(e.document().all().iter().filter(|l| l.name == GUIDE_LAYER).count(), 1);
        assert!(matches!(e.rulers_shown().last(), Some(Ruler::Guide { across: false, .. })));
        // a stroke started 10 px off keeps to it; one started far from it goes free
        stroke(&mut e, &[(100.0, 115.0), (200.0, 105.0)]);
        assert!(painted(&e, 150.0, 125.0) && !painted(&e, 200.0, 105.0));
        stroke(&mut e, &[(100.0, 250.0), (200.0, 240.0)]);
        assert!(painted(&e, 190.0, 241.0));
        // the special ruler's own guide kind goes on the chosen layer
        special_kind(&mut e, SPECIAL_GUIDE);
        assert!(drag(&mut e, SPECIAL, (10.0, 10.0), (12.0, 90.0)));
        let l = e.document().layer(chosen).unwrap();
        assert!(matches!(l.rulers.last(), Some(Ruler::Guide { across: false, .. })));
    }

    #[test]
    fn the_perspective_processes_fix_a_point_and_send_one_to_infinity() {
        let mut e = editor();
        assert!(e.create_perspective(2, false));
        let persp = |e: &Editor| {
            e.document()
                .layer(e.layer())
                .and_then(|l| l.rulers.iter().find(|r| matches!(r, Ruler::Perspective { .. })).cloned())
                .unwrap()
        };
        let first = e.perspective_handles().points[0];
        // Fix vanishing point: a press fixes it, a second frees it
        e.set_ruler_shapes(RulerShapes { process: PROCESS_FIX_POINT, ..e.ruler_shapes() });
        assert!(!e.ruler_begin(first, PERSPECTIVE));
        assert!(persp(&e).point_flags(0).is_some_and(|f| f.fixed));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Perspective ruler"));
        let fixed = persp(&e);
        assert_eq!(fixed.with_point_moved(0, Vec2::new(1.0, 1.0)), fixed);
        assert!(!e.ruler_begin(first, PERSPECTIVE));
        assert!(persp(&e).point_flags(0).is_some_and(|f| !f.fixed));
        // Infinitize: the point's way is its first guide's from then on
        e.set_ruler_shapes(RulerShapes { process: PROCESS_INFINITIZE, ..e.ruler_shapes() });
        let way = persp(&e).infinite_way(0);
        assert!(!e.ruler_begin(first, PERSPECTIVE));
        assert_eq!(persp(&e).point_flags(0).and_then(|f| f.infinite), way);
        // a press off every point does nothing
        let steps = e.history_names().0.len();
        assert!(!e.ruler_begin(Vec2::new(200.0, 20.0), PERSPECTIVE));
        assert_eq!(e.history_names().0.len(), steps);
    }

    #[test]
    fn the_perspective_snap_toggles_limit_a_strokes_ways() {
        let mut e = editor();
        assert!(e.create_perspective(2, false));
        assert_eq!(e.perspective_toggles(), [true; 3]);
        let r = e.perspective_for().unwrap();
        let (a, b) = (e.perspective_handles().points[0], e.perspective_handles().points[1]);
        let start = (a + b) * 0.5 + Vec2::new(0.0, 60.0);
        let toward_a = start + (a - start) * 0.5;
        let way = |e: &Editor| {
            let Some(Ruler::Line { a: p, b: q }) = e.perspective_line(&r, start, toward_a, 0.0) else { panic!() };
            (q - p) * (1.0 / q.distance(p))
        };
        let unit = |v: Vec2| v * (1.0 / v.length());
        assert!(way(&e).distance(unit(a - start)) < 1e-3);
        // only the second point's toggle on: every stroke toward the second point
        e.perspective_toggle_only(1);
        assert_eq!(e.perspective_toggles(), [false, true, false]);
        assert!(way(&e).distance(unit(b - start)) < 1e-3 || way(&e).distance(unit(start - b)) < 1e-3);
        e.set_perspective_toggle(0, true);
        assert!(way(&e).distance(unit(a - start)) < 1e-3);
        // the way waits for 32 px of travel or 200 ms held, whichever comes first
        let near = start + unit(a - start) * 31.0;
        assert!(e.perspective_line(&r, start, near, 0.19).is_none());
        assert!(e.perspective_line(&r, start, near, 0.2).is_some());
        assert!(e.perspective_line(&r, start, start + unit(a - start) * 32.5, 0.0).is_some());
        assert!(e.perspective_line(&r, start, start, 1.0).is_none());
    }

    #[test]
    fn a_perspective_ruler_snaps_with_snapping_to_special_rulers() {
        let mut e = editor();
        assert!(e.create_perspective(2, false));
        // Snap to ruler doesn't count
        e.set_snap_rulers(false);
        assert!(e.perspective_for().is_some());
        e.set_snap_rulers(true);
        e.set_snap_special(false);
        assert!(e.perspective_for().is_none());
    }
}
