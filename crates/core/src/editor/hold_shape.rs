//! A stroke held still at its end, the pen still down, becomes the figure it looks like (Preferences
//! › Tools › Shape assist): a line, a polyline, an arc, an ellipse or a polygon, laid with the same
//! brush as one undo step, the stroke itself gone; the pen then does nothing until it lifts. Not a
//! stroke along a ruler, or one that sprays while it is held. (GUESSES: how still and how long a stroke
//! must be, that the figure keeps the stroke's mean pressure, and that it doesn't follow the pen on.)

use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::rulers::Ruler;
use craftstudiopaint_engine::shapefind::{self, Shape, ShapeKind};
use craftstudiopaint_engine::stroke::Sample;

use super::figures::FigureLine;
use super::{Editor, PenState};

/// How far (interface units) the pen may move and still be held still, and the shortest stroke that
/// becomes a figure.
const STILL: f32 = 3.0;
const SHORTEST: f32 = 30.0;
/// The most points kept of a stroke (it is thinned beyond them).
const MOST_POINTS: usize = 8192;

/// A stroke as it goes on: where the pen last came to rest (screen pixels) and since when, its path
/// (canvas pixels), its pressure summed, and whether it was looked at where it rests.
#[derive(Clone, Debug)]
pub(super) struct Held {
    at: Vec2,
    since: f64,
    path: Vec<Vec2>,
    pressure: f64,
    samples: u32,
    looked: bool,
}

impl Editor {
    /// The stroke just begun may become a figure: watched from here on.
    pub(super) fn watch_hold(&mut self) {
        let plain = self.stroke.as_ref().is_some_and(|s| {
            s.snap.is_none() && s.aim.is_none() && !s.snap_grid && !s.engine.settings().stroke.continuous
        });
        let held = Held {
            at: Vec2::new(f32::MAX, f32::MAX),
            since: f64::MAX,
            path: Vec::new(),
            pressure: 0.0,
            samples: 0,
            looked: false,
        };
        self.held_stroke = (plain && self.prefs.more.hold_shape).then_some(held);
    }

    /// The stroke goes on to screen point `at`.
    pub(super) fn follow_hold(&mut self, at: Vec2, pen: PenState) {
        if self.stroke.is_none() || !at.is_finite() {
            return;
        }
        let still = STILL * self.viewport.density.max(0.1);
        let Some(p) = self.screen_to_canvas(at) else { return };
        let Some(h) = self.held_stroke.as_mut() else { return };
        if h.at.distance(at) > still {
            (h.at, h.since, h.looked) = (at, pen.time, false);
        }
        if h.path.len() >= MOST_POINTS {
            let mut k = 0;
            h.path.retain(|_| {
                k += 1;
                k % 2 == 1
            });
        }
        h.path.push(p);
        if pen.pressure.is_finite() {
            h.pressure += f64::from(pen.pressure);
            h.samples += 1;
        }
    }

    /// Whether a stroke under way may still become a figure where the pen rests.
    pub(super) fn awaits_hold(&self) -> bool {
        self.stroke.is_some() && self.held_stroke.as_ref().is_some_and(|h| !h.looked)
    }

    /// Time passes with the pen down: held still long enough, the stroke becomes its figure.
    pub(super) fn tick_hold(&mut self, time: f64) {
        let wait = f64::from(self.prefs.more.shape_ms) / 1000.0;
        if !self.awaits_hold() {
            return;
        }
        let Some(h) = self.held_stroke.as_mut().filter(|h| time - h.since >= wait) else { return };
        h.looked = true;
        let long: f32 = h.path.iter().zip(h.path.iter().skip(1)).map(|(a, b)| a.distance(*b)).sum();
        if long < SHORTEST * self.viewport.density.max(0.1) / self.view.zoom().max(1e-3) {
            return;
        }
        let Some(shape) = shapefind::recognise(&h.path).into_iter().next() else { return };
        let pressure = if h.samples > 0 { (h.pressure / f64::from(h.samples)) as f32 } else { 1.0 };
        self.lay_shape(&shape, pressure);
    }

    /// The stroke under way gone, `shape` laid in its place with its brush, pressed evenly.
    fn lay_shape(&mut self, shape: &Shape, pressure: f32) {
        let path = shape.outline();
        let Some(&first) = path.first() else { return };
        let start = self.to_screen().apply(first);
        let pen = PenState { pressure, tilt: f32::NAN, azimuth: f32::NAN, twist: 0.0, time: 0.0 };
        self.cancel_stroke();
        if !self.stroke_begin_as(start, pen, false) {
            return;
        }
        self.held_stroke = None;
        let Some(stroke) = self.stroke.as_mut() else { return };
        // laid as it is, whatever ruler runs near; a vector layer keeps it as the figure's line
        (stroke.snap, stroke.aim, stroke.snap_grid) = (None, None, false);
        stroke.figure = ruler_of(shape).map(|r| FigureLine::of(&r));
        let (mut time, mut last) = (0.0f64, first);
        for p in path.into_iter().skip(1) {
            let steps = (last.distance(p).ceil() as usize).clamp(1, 1 << 16);
            for k in 1..=steps {
                let at = last.lerp(p, k as f32 / steps as f32);
                time += 0.001;
                let Some(stroke) = self.stroke.as_mut() else { return };
                let dabs = stroke.engine.add(Sample::new(at.x, at.y, pressure, time));
                self.paint_dabs(&dabs);
            }
            last = p;
        }
        self.stroke_end();
    }
}

/// The figure's ruler, for the control points its line keeps on a vector layer (an arc keeps a pen's
/// line).
fn ruler_of(shape: &Shape) -> Option<Ruler> {
    match shape.kind {
        ShapeKind::Arc => None,
        ShapeKind::Line => match shape.nodes.as_slice() {
            [a, b] => Some(Ruler::Line { a: *a, b: *b }),
            _ => None,
        },
        ShapeKind::Ellipse | ShapeKind::Circle => {
            let (centre, a, b) = shape.ellipse_frame();
            let radii = Vec2::new(a.length(), b.length());
            Some(Ruler::Ellipse { centre, radii, angle: a.y.atan2(a.x) })
        }
        _ => Some(Ruler::Polyline { points: shape.outline() }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Viewport;
    use craftstudiopaint_engine::document::{Document, LayerKind};

    fn pen(pressure: f32, time: f64) -> PenState {
        PenState { pressure, tilt: f32::NAN, azimuth: f32::NAN, twist: 0.0, time }
    }

    /// A plain 6 px pen on a canvas shown at 100 %.
    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(400, 300, 72));
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        e.zoom_to(1.0, Vec2::new(200.0, 150.0));
        *e.tools_mut().settings_mut() = craftstudiopaint_engine::subtool::BrushSettings::round(6.0);
        e
    }

    /// Draws through `points` (canvas), a sample every 10 ms from 0 s, the pen left down; when it
    /// came to rest.
    fn draw(e: &mut Editor, points: &[Vec2]) -> f64 {
        let m = e.to_screen();
        let mut t = 0.0;
        for (i, p) in points.iter().enumerate() {
            t = i as f64 * 0.01;
            if i == 0 {
                assert!(e.stroke_begin_as(m.apply(*p), pen(0.5, t), true));
            } else {
                e.stroke_to(m.apply(*p), pen(0.5, t));
            }
        }
        t
    }

    fn wobbly_line() -> Vec<Vec2> {
        (0..=40).map(|i| Vec2::new(50.0 + i as f32 * 5.0, 100.0 + if i % 2 == 0 { 2.0 } else { -2.0 })).collect()
    }

    fn round(r: f32) -> Vec<Vec2> {
        let at = |i: i32| i as f32 / 60.0 * std::f32::consts::TAU;
        (0..=60).map(|i| Vec2::new(200.0 + r * at(i).cos(), 150.0 + r * 0.6 * at(i).sin())).collect()
    }

    fn painted(e: &mut Editor, x: u32, y: u32) -> bool {
        e.flush();
        e.document().layers[0].pixels.pixel(x, y)[3] > 128
    }

    #[test]
    fn a_stroke_held_still_becomes_its_figure_in_one_step() {
        let mut e = editor();
        let t = draw(&mut e, &wobbly_line());
        assert!(e.wants_ticks());
        e.tick(t + 0.6);
        assert!(e.stroking() && !e.can_undo(), "not yet");
        e.tick(t + 0.75);
        assert!(!e.stroking() && e.can_undo() && !e.wants_ticks());
        // straight from its start to its end, the detours gone
        for x in [60, 120, 245] {
            assert!(painted(&mut e, x, 102) && !painted(&mut e, x, 107) && !painted(&mut e, x, 96), "{x}");
        }
        // the pen does nothing more until it lifts, and one undo takes it all back
        let m = e.to_screen();
        e.stroke_to(m.apply(Vec2::new(300.0, 250.0)), pen(0.5, t + 1.0));
        e.stroke_end();
        assert!(!painted(&mut e, 300, 250));
        e.undo();
        assert!(e.document().layers[0].pixels.is_clear() && !e.can_undo());
    }

    #[test]
    fn a_stroke_that_moves_on_lifts_or_is_short_stays_as_drawn() {
        // lifted before the time, then held long: a plain stroke
        let mut e = editor();
        let t = draw(&mut e, &wobbly_line());
        e.tick(t + 0.5);
        e.stroke_end();
        e.tick(t + 2.0);
        let lifted = e.document().layers[0].pixels.clone();
        // the time counts from where it last came to rest
        let mut e = editor();
        let t = draw(&mut e, &wobbly_line());
        e.tick(t + 0.5);
        let m = e.to_screen();
        e.stroke_to(m.apply(Vec2::new(250.0, 140.0)), pen(0.5, t + 0.6));
        e.tick(t + 1.2);
        assert!(e.stroking());
        e.cancel_stroke();
        // turned off, or too short to mean one
        let mut p = e.prefs().clone();
        p.more.hold_shape = false;
        e.set_prefs(p);
        let t = draw(&mut e, &wobbly_line());
        assert!(!e.wants_ticks());
        e.tick(t + 5.0);
        e.stroke_end();
        assert!(e.document().layers[0].pixels == lifted);
        let mut e = editor();
        let t = draw(&mut e, &[Vec2::new(50.0, 50.0), Vec2::new(60.0, 52.0), Vec2::new(68.0, 50.0)]);
        e.tick(t + 1.0);
        assert!(e.stroking() && !e.wants_ticks(), "looked at once where it rests");
    }

    #[test]
    fn a_round_stroke_on_a_vector_layer_keeps_an_ellipse() {
        let mut e = editor();
        e.add_vector_layer();
        let t = draw(&mut e, &round(80.0));
        e.tick(t + 1.0);
        let id = e.layer();
        let l = e.document().layer(id).unwrap();
        assert_eq!((l.kind, l.strokes.len()), (LayerKind::Vector, 1));
        assert_eq!(l.strokes[0].curve, craftstudiopaint_engine::vector::CurveKind::Spline);
        assert!(!e.wants_ticks());
    }
}
