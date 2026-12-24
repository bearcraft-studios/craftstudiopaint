//! The figure tool's direct draw sub tools (as measured): a straight line dragged out; a curve
//! dragged out and then bent by the pointer (a quadratic Bézier with the pointer as its control
//! point) until a press fixes it; a polyline, a continuous curve (a spline, straight pieces, or a
//! quadratic or cubic Bézier) and a Bézier curve pressed out point by point (a double press or
//! Enter ends them, Close line closes them); a rectangle, an ellipse and a polygon dragged out in
//! their box, the ellipse and the polygon then turned by the pointer until a press fixes them
//! (Adjust angle after fixed). Each lays one stroke in the main colour with the sub tool's brush
//! (3 px, opacity 100, anti-aliasing middle at first) on the chosen layer (a vector line on a
//! vector layer), as one step named "Figure/Direct draw/<sub tool>".
//!
//! The figures are made by the ruler tool's machinery (`editor::rulers`): what would become a
//! ruler is laid as a stroke instead.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::LayerKind;
use craftstudiopaint_engine::geom::{IRect, Vec2};
use craftstudiopaint_engine::paint::StrokePaint;
use craftstudiopaint_engine::rulers::Ruler;
use craftstudiopaint_engine::stroke::{Sample, StrokeEngine};
use craftstudiopaint_engine::subtool::{AntiAliasing, BlendMode, BrushSettings};
use craftstudiopaint_engine::vector::{CurveKind, VectorStroke};

use super::rulers::{
    CURVE, CURVE_BEZIER, CURVE_POLYLINE, CURVE_SPLINE, FIGURE, FIGURE_ELLIPSE, FIGURE_POLYGON, FIGURE_RECTANGLE,
    LINEAR, RulerShapes,
};
use super::{Editor, Stroke, find_target};

/// The direct draw group's sub tools, in the measured order.
pub const FIGURE_SUBS: [&str; 8] =
    ["Straight line", "Curve", "Polyline", "Continuous curve", "Bezier curve", "Rectangle", "Ellipse", "Polygon"];
pub const STRAIGHT: u8 = 0;
pub const BEND: u8 = 1;
pub const POLYLINE: u8 = 2;
pub const CONTINUOUS: u8 = 3;
pub const BEZIER: u8 = 4;
pub const RECTANGLE: u8 = 5;
pub const ELLIPSE: u8 = 6;
pub const POLYGON: u8 = 7;
/// Not a figure sub tool: a straight line laid with the drawing sub tool in hand (a modifier
/// key's extra, see `Editor::straight_line_begin`).
pub const IN_HAND: u8 = u8::MAX;

/// The tool's and group's names, as its steps are named.
pub const TOOL: &str = "Figure";
pub const GROUP: &str = "Direct draw";

/// One direct draw sub tool's settings (measured: 3 px, opacity 100, anti-aliasing middle, Close
/// line off, Adjust angle after fixed on for the ellipse and the polygon).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FigureSub {
    pub size: f32,
    pub opacity: f32,
    pub anti_aliasing: AntiAliasing,
    pub close: bool,
    pub adjust_angle: bool,
}

/// The direct draw sub tools' settings, the continuous curve's curve (measured: spline) and the
/// polygon's corners (stored: 6).
#[derive(Clone, Debug, PartialEq)]
pub struct FigureSettings {
    pub subs: [FigureSub; 8],
    pub curve: u8,
    pub corners: u8,
}

impl Default for FigureSettings {
    fn default() -> FigureSettings {
        let sub = |adjust_angle| FigureSub {
            size: 3.0,
            opacity: 100.0,
            anti_aliasing: AntiAliasing::Middle,
            close: false,
            adjust_angle,
        };
        let mut subs = [sub(false); 8];
        for k in [ELLIPSE, POLYGON] {
            if let Some(s) = subs.get_mut(usize::from(k)) {
                *s = sub(true);
            }
        }
        FigureSettings { subs, curve: CURVE_SPLINE, corners: craftstudiopaint_engine::rulers::DEFAULT_CORNERS }
    }
}

/// The line a figure lays on a vector layer: its curve kind, the points it is made through (its
/// control points; none: found along the line as a pen's are) and whether they are corners.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FigureLine {
    pub curve: CurveKind,
    pub points: Vec<Vec2>,
    pub corners: bool,
}

impl FigureLine {
    /// The line figure `ruler` lays: a straight line, a polyline, a rectangle and a polygon
    /// straight pieces through their corners; a continuous curve a spline through its points; an
    /// ellipse a spline; a curve (and a continuous curve of quadratic pieces) quadratic through
    /// its ends and the middles of its neighbouring control points; a Bézier curve cubic through
    /// its anchors.
    pub fn of(ruler: &Ruler) -> FigureLine {
        let (curve, points, corners) = match ruler {
            Ruler::Line { a, b } => (CurveKind::Polyline, vec![*a, *b], true),
            Ruler::Polyline { points } => (CurveKind::Polyline, points.clone(), true),
            Ruler::Polygon { .. } => (CurveKind::Polyline, ruler.path(), true),
            Ruler::Curve { points } => (CurveKind::Spline, points.clone(), false),
            Ruler::Ellipse { .. } => (CurveKind::Spline, Vec::new(), false),
            Ruler::Bezier { anchors } => (CurveKind::Cubic, anchors.iter().map(|a| a.0).collect(), false),
            Ruler::Quadratic { points } => {
                let n = points.len();
                let mut through: Vec<Vec2> = points.first().copied().into_iter().collect();
                for i in 1..n.saturating_sub(2) {
                    if let (Some(a), Some(b)) = (points.get(i), points.get(i + 1)) {
                        through.push((*a + *b) * 0.5);
                    }
                }
                through.extend(points.last().copied().filter(|_| n >= 2));
                (CurveKind::Quadratic, through, false)
            }
            _ => (CurveKind::Quadratic, Vec::new(), false),
        };
        FigureLine { curve, points, corners }
    }

    /// Gives `line` (laid along the figure) its kind and, when the figure has points, those
    /// points as its control points (the samples of its path at them, in order), corners when
    /// the figure's are.
    pub fn shape(&self, line: &mut VectorStroke) {
        line.curve = self.curve;
        if self.points.len() < 2 || line.path.len() < 2 {
            return;
        }
        let last = line.path.len() - 1;
        let mut from = 0usize;
        let mut at = Vec::with_capacity(self.points.len());
        for q in &self.points {
            let d = |i: usize| line.path.get(i).map_or(f32::INFINITY, |p| (p.x - q.x).hypot(p.y - q.y));
            // the first sample on it from the last found, else the nearest from there on
            let i = (from..=last)
                .find(|i| d(*i) <= 1e-2)
                .unwrap_or_else(|| (from..=last).min_by(|a, b| d(*a).total_cmp(&d(*b))).unwrap_or(from));
            at.push(i);
            from = i;
        }
        line.pins = at.into_iter().filter(|i| *i != 0 && *i != last).collect();
        line.pins.dedup();
        line.corners = if self.corners { line.pins.clone() } else { Vec::new() };
        line.fitted = true;
    }
}

/// The figure kind (as the ruler tool's) sub tool `sub` is made as.
pub fn figure_kind(sub: u8) -> u8 {
    match sub {
        STRAIGHT | BEND => LINEAR,
        POLYLINE | CONTINUOUS | BEZIER => CURVE,
        _ => FIGURE,
    }
}

impl Editor {
    pub fn figure_settings(&self) -> &FigureSettings {
        &self.figure_settings
    }

    /// Changes the direct draw sub tools' settings by `f`.
    pub fn edit_figure_settings(&mut self, f: impl FnOnce(&mut FigureSettings)) -> bool {
        let before = self.figure_settings.clone();
        f(&mut self.figure_settings);
        let s = &mut self.figure_settings;
        s.corners =
            s.corners.clamp(craftstudiopaint_engine::rulers::MIN_CORNERS, craftstudiopaint_engine::rulers::MAX_CORNERS);
        s.curve = s.curve.min(CURVE_BEZIER);
        for sub in &mut s.subs {
            sub.size = if sub.size.is_finite() { sub.size.clamp(0.1, 2000.0) } else { 3.0 };
            sub.opacity = if sub.opacity.is_finite() { sub.opacity.clamp(1.0, 100.0) } else { 100.0 };
        }
        let changed = self.figure_settings != before;
        if changed {
            self.mark_changed();
        }
        changed
    }

    /// The shapes sub tool `sub` makes (its curve and figure, as the ruler tool's settings).
    pub(super) fn figure_shapes(&self, sub: u8) -> RulerShapes {
        let curve = match sub {
            POLYLINE => CURVE_POLYLINE,
            BEZIER => CURVE_BEZIER,
            _ => self.figure_settings.curve,
        };
        let figure = match sub {
            RECTANGLE => FIGURE_RECTANGLE,
            POLYGON => FIGURE_POLYGON,
            _ => FIGURE_ELLIPSE,
        };
        RulerShapes { curve, figure, corners: self.figure_settings.corners, ..RulerShapes::default() }
    }

    /// Whether figure sub tool `sub` is turned by the pointer once dragged out.
    pub(super) fn figure_turns(&self, sub: u8) -> bool {
        self.figure_settings.subs.get(usize::from(sub)).is_some_and(|s| s.adjust_angle)
    }

    /// Figure sub tool `sub` pressed at screen point `at` (false: the chosen layer can't be drawn
    /// on). A curve being bent is fixed by the press; a curve being pressed out takes a point.
    pub fn figure_begin(&mut self, at: Vec2, sub: u8) -> bool {
        let paintable = self
            .document
            .layer(self.layer)
            .is_some_and(|l| if self.on_mask && l.mask.is_some() { l.mask_paintable() } else { l.paintable() });
        if !paintable {
            return false;
        }
        if let Some((a, b)) = self.bending() {
            // measured: the press fixes the bend where the pointer is
            let Some(c) = self.screen_to_canvas(at) else { return false };
            self.ruler_cancel();
            self.figure_lay(Ruler::Quadratic { points: vec![a, c, b] }, BEND);
            return true;
        }
        self.ruler_begin_as(at, figure_kind(sub), Some(sub))
    }

    /// Ruler `ruler` made by figure sub tool `sub` laid as a stroke on the chosen layer: one
    /// step named after the sub tool.
    pub(super) fn figure_lay(&mut self, ruler: Ruler, sub: u8) -> bool {
        self.figure = None;
        if sub == IN_HAND {
            // a straight line with the sub tool in hand's brush, named as its strokes are (on a
            // vector layer a line of one straight piece through its ends)
            let Ruler::Line { a, b } = ruler else { return false };
            let (settings, name) = (self.settings().clone(), self.tool_step_name());
            return self.lay_line(&[a, b], settings, name, FigureLine::of(&ruler));
        }
        let Some(s) = self.figure_settings.subs.get(usize::from(sub)).copied() else { return false };
        let mut path = match &ruler {
            Ruler::Line { a, b } => vec![*a, *b],
            r => r.path(),
        };
        let open = matches!(
            ruler,
            Ruler::Polyline { .. } | Ruler::Curve { .. } | Ruler::Quadratic { .. } | Ruler::Bezier { .. }
        );
        if open && s.close && path.len() > 2 {
            path.extend(path.first().copied());
        }
        let mut settings = BrushSettings::round(s.size);
        settings.anti_aliasing = s.anti_aliasing;
        settings.ink.opacity = s.opacity;
        let name = format!("{TOOL}/{GROUP}/{}", FIGURE_SUBS.get(usize::from(sub)).copied().unwrap_or(""));
        self.lay_line(&path, settings, name, FigureLine::of(&ruler))
    }

    /// A stroke laid along `path` (canvas pixels) with `settings` in the main colour on the chosen
    /// layer (or its mask), as a pen held evenly would lay it: one step named `name`; on a vector
    /// layer a line shaped as `figure` says.
    pub(super) fn lay_line(
        &mut self,
        path: &[Vec2],
        settings: BrushSettings,
        name: String,
        figure: FigureLine,
    ) -> bool {
        self.end_stroke();
        if path.len() < 2 {
            return false;
        }
        let Some(target) = self.document.layer(self.layer) else { return false };
        let on_mask = self.on_mask && target.mask.is_some();
        if !(if on_mask { target.mask_paintable() } else { target.paintable() }) {
            return false;
        }
        let kind = target.kind;
        let mut settings = settings;
        let colour = if on_mask {
            // the mask keeps what it hides: drawing on it shows
            settings.ink.blend = BlendMode::Erase;
            Rgba::BLACK
        } else {
            self.colour
        };
        let layer = self.layer;
        self.strokes = self.strokes.wrapping_add(1);
        let seed = self.strokes.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let engine = StrokeEngine::new(&settings, colour, self.sub_colour, self.zoom(), seed).unstabilized();
        let Some(pixels) = find_target(&self.document, layer, on_mask) else { return false };
        let mut paint = StrokePaint::new(pixels, &settings, colour, seed as u32);
        paint.lock_alpha(target.lock_alpha && !on_mask);
        paint.select(self.selection.as_ref().map(|s| s.selection.clone()));
        let erasing = matches!(settings.ink.blend, BlendMode::Erase | BlendMode::EraseCompare);
        if on_mask || kind != LayerKind::Vector || !erasing {
            paint.hold(self.fence_for(&settings.overflow));
        }
        let before = self.snapshot();
        let copies = self.symmetry_for();
        self.stroke = Some(Stroke {
            engine,
            paint,
            layer,
            on_mask,
            kind,
            tail: IRect::EMPTY,
            before,
            snap: None,
            copies,
            aim: None,
            snap_grid: false,
            grid_on: None,
            name: Some(name),
            figure: Some(figure),
        });
        // the path walked a pixel at a time, as an even hand
        let mut time = 0.0f64;
        let mut last: Option<Vec2> = None;
        for p in path {
            let steps = last.map_or(1, |q| (q.distance(*p).ceil() as usize).max(1));
            for k in 1..=steps {
                let at = match last {
                    Some(q) => q + (*p - q) * (k as f32 / steps as f32),
                    None => *p,
                };
                time += 0.001;
                let Some(stroke) = self.stroke.as_mut() else { return false };
                let dabs = stroke.engine.add(Sample::new(at.x, at.y, 1.0, time));
                self.paint_dabs(&dabs);
                if last.is_none() {
                    break;
                }
            }
            last = Some(*p);
        }
        self.stroke_end();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Viewport;
    use craftstudiopaint_engine::document::Document;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(200, 100, 72));
        e.set_viewport(Viewport { width: 200.0, height: 100.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        e
    }

    fn press(e: &mut Editor, sub: u8, from: (f32, f32), to: (f32, f32)) {
        let at = |e: &Editor, p: (f32, f32)| e.to_screen().apply(Vec2::new(p.0, p.1));
        let a = at(e, from);
        assert!(e.figure_begin(a, sub));
        let b = at(e, to);
        e.ruler_to(b);
        e.ruler_end();
    }

    #[test]
    fn a_straight_line_is_laid_3_px_wide_as_one_named_step() {
        let mut e = editor();
        let id = e.layer();
        press(&mut e, STRAIGHT, (20.0, 50.0), (180.0, 50.0));
        let l = e.document().layer(id).unwrap();
        // measured: 3 px across, anti-aliased, no taper at the ends
        let column: Vec<u8> = (44..57).map(|y| l.pixels.pixel(100, y)[3]).collect();
        let solid = column.iter().filter(|a| **a > 150).count();
        assert!((2..=3).contains(&solid), "{column:?}");
        assert!(l.pixels.pixel(22, 50)[3] > 150 && l.pixels.pixel(178, 50)[3] > 150);
        assert!(l.pixels.pixel(100, 40)[3] == 0 && l.pixels.pixel(10, 50)[3] == 0);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Figure/Direct draw/Straight line"));
        assert!(e.undo() && e.document().layer(id).unwrap().pixels.is_clear());
    }

    #[test]
    fn a_curve_bends_to_the_pointer_and_figures_lay_their_outline() {
        let mut e = editor();
        let id = e.layer();
        // dragged out, then a press fixes the bend: a quadratic Bézier through the middle of the
        // pointer and the chord (measured)
        press(&mut e, BEND, (20.0, 80.0), (180.0, 80.0));
        assert!(e.bending().is_some() && e.document().layer(id).unwrap().pixels.is_clear());
        let c = e.to_screen().apply(Vec2::new(100.0, 20.0));
        assert!(e.figure_begin(c, BEND));
        e.ruler_end();
        let l = e.document().layer(id).unwrap();
        assert!(l.pixels.pixel(100, 50)[3] > 150, "the apex halfway to the pointer");
        assert!(l.pixels.pixel(100, 80)[3] == 0 && l.pixels.pixel(100, 20)[3] == 0);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Figure/Direct draw/Curve"));
        // a rectangle: fixed as it is let go (Adjust angle after fixed off)
        let id2 = e.add_layer();
        press(&mut e, RECTANGLE, (40.0, 20.0), (160.0, 80.0));
        let l = e.document().layer(id2).unwrap();
        assert!(l.pixels.pixel(100, 20)[3] > 100 && l.pixels.pixel(40, 50)[3] > 100 && l.pixels.pixel(100, 50)[3] == 0);
        // an ellipse turns with the pointer until a press fixes it
        let id3 = e.add_layer();
        press(&mut e, ELLIPSE, (40.0, 20.0), (160.0, 80.0));
        assert!(e.document().layer(id3).unwrap().pixels.is_clear() && e.ruler_making());
        let fix = e.to_screen().apply(Vec2::new(160.0, 80.0));
        assert!(e.figure_begin(fix, ELLIPSE));
        e.ruler_end();
        let l = e.document().layer(id3).unwrap();
        assert!(l.pixels.pixel(40, 50)[3] > 100 && l.pixels.pixel(100, 50)[3] == 0);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Figure/Direct draw/Ellipse"));
    }

    #[test]
    fn a_polyline_is_pressed_out_and_closed_on_a_vector_layer_as_a_line() {
        let mut e = editor();
        let v = e.add_vector_layer();
        e.edit_figure_settings(|s| s.subs[usize::from(POLYLINE)].close = true);
        let at = |e: &Editor, x: f32, y: f32| e.to_screen().apply(Vec2::new(x, y));
        for (x, y) in [(20.0, 20.0), (180.0, 20.0), (100.0, 90.0)] {
            let p = at(&e, x, y);
            assert!(e.figure_begin(p, POLYLINE));
            e.ruler_end();
        }
        // a double press on the last point ends it
        let p = at(&e, 100.0, 90.0);
        e.figure_begin(p, POLYLINE);
        e.ruler_end();
        let l = e.document().layer(v).unwrap();
        assert_eq!(l.strokes.len(), 1, "one vector line");
        // closed: the side back to the start drawn too
        assert!(l.pixels.pixel(60, 55)[3] > 100, "the closing side");
        assert!(!e.ruler_making());
        // straight pieces through its three points (closed: back to the first), each a corner
        let s = &l.strokes[0];
        assert_eq!(s.curve, CurveKind::Polyline);
        let at = |i: usize| (s.path[i].x.round(), s.path[i].y.round());
        let c = s.controls();
        assert_eq!(
            c.iter().map(|i| at(*i)).collect::<Vec<_>>(),
            [(20.0, 20.0), (180.0, 20.0), (100.0, 90.0), (20.0, 20.0)]
        );
        assert_eq!(s.corners, c[1..3]);
    }

    #[test]
    fn a_straight_line_with_the_sub_tool_in_hand_is_one_straight_piece_on_a_vector_layer() {
        let mut e = editor();
        let v = e.add_vector_layer();
        let ruler = Ruler::Line { a: Vec2::new(20.0, 30.0), b: Vec2::new(150.0, 70.0) };
        assert!(e.figure_lay(ruler, IN_HAND));
        let s = e.document().layer(v).unwrap().strokes.last().unwrap().clone();
        assert!(s.fitted && s.curve == CurveKind::Polyline && s.controls().len() == 2);
    }

    #[test]
    fn figures_lay_lines_of_their_kind_through_their_points() {
        let mut e = editor();
        let v = e.add_vector_layer();
        let last = |e: &Editor| e.document().layer(v).unwrap().strokes.last().unwrap().clone();
        let ends = |s: &VectorStroke| {
            s.controls().iter().map(|i| (s.path[*i].x.round(), s.path[*i].y.round())).collect::<Vec<_>>()
        };
        // a straight line: straight pieces, its two ends its only control points
        press(&mut e, STRAIGHT, (20.0, 50.0), (180.0, 50.0));
        let s = last(&e);
        assert!(s.fitted && s.curve == CurveKind::Polyline);
        assert_eq!(ends(&s), [(20.0, 50.0), (180.0, 50.0)]);
        // a rectangle: straight pieces through its four corners, back to the first
        press(&mut e, RECTANGLE, (40.0, 20.0), (160.0, 80.0));
        let s = last(&e);
        assert_eq!(s.curve, CurveKind::Polyline);
        assert_eq!(s.controls().len(), 5);
        assert_eq!(s.corners.len(), 3);
        // a curve: quadratic, through its two ends
        press(&mut e, BEND, (20.0, 80.0), (180.0, 80.0));
        let c = e.to_screen().apply(Vec2::new(100.0, 20.0));
        assert!(e.figure_begin(c, BEND));
        e.ruler_end();
        let s = last(&e);
        assert!(s.fitted && s.curve == CurveKind::Quadratic);
        assert_eq!(ends(&s), [(20.0, 80.0), (180.0, 80.0)]);
        // an ellipse: a spline, its control points found along it
        press(&mut e, ELLIPSE, (40.0, 20.0), (160.0, 80.0));
        let fix = e.to_screen().apply(Vec2::new(160.0, 80.0));
        assert!(e.figure_begin(fix, ELLIPSE));
        e.ruler_end();
        let s = last(&e);
        assert!(!s.fitted && s.curve == CurveKind::Spline);
        // the lines kind by kind (a continuous curve as its curve setting says)
        let r = |points: &[(f32, f32)]| points.iter().map(|p| Vec2::new(p.0, p.1)).collect::<Vec<_>>();
        let pts = r(&[(0.0, 0.0), (10.0, 0.0), (20.0, 10.0), (30.0, 0.0)]);
        assert_eq!(FigureLine::of(&Ruler::Curve { points: pts.clone() }).curve, CurveKind::Spline);
        assert_eq!(FigureLine::of(&Ruler::Polyline { points: pts.clone() }).curve, CurveKind::Polyline);
        let b = FigureLine::of(&Ruler::Bezier { anchors: pts.iter().map(|p| (*p, *p)).collect() });
        assert_eq!((b.curve, b.points.len(), b.corners), (CurveKind::Cubic, 4, false));
        // quadratic pieces run through the first point, the middles of the control points
        // between and the last
        let q = FigureLine::of(&Ruler::Quadratic { points: pts });
        assert_eq!(q.curve, CurveKind::Quadratic);
        assert_eq!(q.points, r(&[(0.0, 0.0), (15.0, 5.0), (30.0, 0.0)]));
        // a pen's stroke is quadratic, its control points found along it
        let mut e = editor();
        let v = e.add_vector_layer();
        let a = e.to_screen().apply(Vec2::new(20.0, 30.0));
        let b = e.to_screen().apply(Vec2::new(120.0, 40.0));
        assert!(e.stroke_begin(a, crate::editor::PenState::new(1.0, 0.0)));
        e.stroke_to(b, crate::editor::PenState::new(1.0, 0.1));
        e.stroke_end();
        let l = e.document().layer(v).unwrap();
        assert!(l.strokes.iter().all(|s| s.curve == CurveKind::Quadratic && !s.fitted) && !l.strokes.is_empty());
    }
}
