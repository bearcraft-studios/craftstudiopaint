//! The ruler tool and drawing along rulers (as measured): a ruler is dragged out on the chosen
//! layer (a straight ruler between the press and the release, a symmetry ruler's line through
//! them), a curve ruler pressed out point by point (a double press ends it), an ellipse figure
//! ruler dragged out in its box and then turned by the pointer until a press fixes it; they show
//! as thin lilac lines (thin black while being made); a stroke started within about 50 screen
//! pixels of a straight, curve or ellipse ruler is drawn along it (View › Snap › Snap to rulers),
//! and every stroke on a layer with a symmetry ruler is drawn again in each of its copies.

use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::rulers::{MAX_LINES, Ruler};
use craftstudiopaint_engine::stroke::Dab;

use super::Editor;

/// How near (screen pixels at 150 %) a stroke must start to a ruler to follow it (measured: 48
/// snapped, 55 didn't).
pub const SNAP_REACH: f32 = 50.0 / 1.5;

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
pub const SYMMETRY: u8 = 7;
/// How near (screen pixels) a press must land on a curve ruler's last point to end it (the second
/// press of a double press).
pub const CURVE_END_REACH: f32 = 4.0;

/// A ruler being made over several presses: a curve ruler's points so far, or a figure ruler's
/// ellipse turned by the pointer until a press fixes it (the pointer's angle round its middle
/// when it was let go).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RulerMaking {
    Curve(Vec<Vec2>),
    Turning { ellipse: Ruler, from_angle: f32 },
}

/// What shows of a ruler being made (canvas): the points pressed so far and the line through
/// them on to the pointer, or the ellipse with a cross at its middle.
#[derive(Clone, Debug, PartialEq)]
pub enum RulerSketch {
    Curve { points: Vec<Vec2>, path: Vec<Vec2> },
    Ellipse { centre: Vec2, path: Vec<Vec2> },
}

/// A ruler being dragged out: its kind, where it was pressed and where the pointer is (canvas).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RulerDrag {
    pub kind: u8,
    pub from: Vec2,
    pub to: Vec2,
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

    /// A ruler of kind `kind` starts at screen point `at` (false: the kind isn't built, or the
    /// layer takes none). A curve ruler takes another point (or, pressed on its last point,
    /// ends); a figure ruler being turned is fixed.
    pub fn ruler_begin(&mut self, at: Vec2, kind: u8) -> bool {
        if !matches!(kind, LINEAR | CURVE | FIGURE | SYMMETRY) || self.document.layer(self.layer).is_none() {
            return false;
        }
        let Some(p) = self.screen_to_canvas(at) else { return false };
        self.end_stroke();
        match (kind, self.ruler_making.take()) {
            (CURVE, Some(RulerMaking::Curve(mut points))) => {
                let last = points.last().map(|q| self.to_screen().apply(*q));
                if last.is_some_and(|q| q.distance(at) <= CURVE_END_REACH * self.viewport.density.max(0.1)) {
                    // a double press: the curve is done
                    self.ruler_add(Ruler::Curve { points }, CURVE);
                } else {
                    points.push(p);
                    self.ruler_making = Some(RulerMaking::Curve(points));
                }
            }
            (CURVE, _) => self.ruler_making = Some(RulerMaking::Curve(vec![p])),
            (FIGURE, Some(RulerMaking::Turning { ellipse, .. })) => {
                self.ruler_add(ellipse, FIGURE);
            }
            _ => self.ruler_drag = Some(RulerDrag { kind, from: p, to: p }),
        }
        self.mark_changed();
        true
    }

    /// A curve ruler being made is done (Enter): kept when it has two points or more.
    pub fn ruler_curve_done(&mut self) -> bool {
        match self.ruler_making.take() {
            Some(RulerMaking::Curve(points)) if points.len() >= 2 => self.ruler_add(Ruler::Curve { points }, CURVE),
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
            (Some(RulerMaking::Turning { ellipse: Ruler::Ellipse { centre, angle, .. }, from_angle }), Some(p)) => {
                let d = p - *centre;
                if d.length() > 1e-3 {
                    *angle = d.y.atan2(d.x) - *from_angle;
                }
                self.mark_changed();
            }
            (Some(RulerMaking::Curve(_)), _) => self.mark_changed(),
            _ => {}
        }
    }

    /// `ruler` goes on the chosen layer as one step named after its kind.
    fn ruler_add(&mut self, ruler: Ruler, kind: u8) -> bool {
        let before = self.snapshot();
        let Some(layer) = self.document.layer_mut(self.layer) else { return false };
        layer.rulers.push(ruler);
        let name = RULER_KINDS.get(usize::from(kind)).copied().unwrap_or("Ruler");
        self.history.record(before, name.to_owned());
        self.edits += 1;
        self.changed();
        true
    }

    /// The ellipse inscribed in the box from `a` to `b`, upright.
    fn ellipse_in(a: Vec2, b: Vec2) -> Ruler {
        Ruler::Ellipse {
            centre: (a + b) * 0.5,
            radii: Vec2::new((b.x - a.x).abs() / 2.0, (b.y - a.y).abs() / 2.0),
            angle: 0.0,
        }
    }

    /// What shows of a ruler being made over several presses (canvas).
    pub fn ruler_sketch(&self) -> Option<RulerSketch> {
        if let Some(d) = self.ruler_drag.filter(|d| d.kind == FIGURE) {
            let e = Editor::ellipse_in(d.from, d.to);
            return Some(RulerSketch::Ellipse { centre: (d.from + d.to) * 0.5, path: e.path() });
        }
        match &self.ruler_making {
            Some(RulerMaking::Curve(points)) => {
                let mut through = points.clone();
                through.extend(self.hover);
                let path = if through.len() >= 2 { Ruler::Curve { points: through }.path() } else { Vec::new() };
                Some(RulerSketch::Curve { points: points.clone(), path })
            }
            Some(RulerMaking::Turning { ellipse, .. }) => {
                Some(RulerSketch::Ellipse { centre: ellipse.ends().0, path: ellipse.path() })
            }
            None => None,
        }
    }

    pub fn ruler_to(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        if let Some(d) = self.ruler_drag.as_mut() {
            d.to = p;
            self.mark_changed();
        }
    }

    /// The ruler being dragged out (or made over several presses) is called off.
    pub fn ruler_cancel(&mut self) -> bool {
        let had = self.ruler_drag.take().is_some() | self.ruler_making.take().is_some();
        if had {
            self.mark_changed();
        }
        had
    }

    /// The ruler is let go: it goes on the chosen layer as an undo step named after its kind
    /// (a press without a drag makes none).
    pub fn ruler_end(&mut self) -> bool {
        let Some(d) = self.ruler_drag.take() else { return false };
        self.mark_changed();
        if d.from.distance(d.to) < 1.0 {
            return false;
        }
        let ruler = match d.kind {
            SYMMETRY => Ruler::Symmetry { a: d.from, b: d.to, lines: self.ruler_lines, mirror: self.ruler_mirror },
            FIGURE => {
                // measured: let go, the ellipse turns with the pointer until a press fixes it
                let e = Editor::ellipse_in(d.from, d.to);
                let centre = (d.from + d.to) * 0.5;
                let v = d.to - centre;
                self.ruler_making = Some(RulerMaking::Turning { ellipse: e, from_angle: v.y.atan2(v.x) });
                return false;
            }
            _ => Ruler::Line { a: d.from, b: d.to },
        };
        self.ruler_add(ruler, d.kind)
    }

    /// The rulers to show (canvas): the chosen layer's, and the one being dragged out.
    pub fn rulers_shown(&self) -> Vec<Ruler> {
        let mut out = self.document.layer(self.layer).map_or(Vec::new(), |l| l.rulers.clone());
        if let Some(d) = self.ruler_drag {
            match d.kind {
                SYMMETRY => {
                    out.push(Ruler::Symmetry { a: d.from, b: d.to, lines: self.ruler_lines, mirror: self.ruler_mirror })
                }
                FIGURE => {}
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
            .filter(|(d, _)| *d <= reach)
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, r)| r)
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
        let free = canvas(&e, 150.0, 70.0);
        assert!(px.pixel(free.x as u32, free.y as u32)[3] > 0);
        // undone, the ruler goes
        e.undo();
        e.undo();
        e.undo();
        assert!(e.rulers_shown().is_empty());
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
        assert!(px.pixel(a.x as u32, a.y as u32)[3] > 0);
        assert!(px.pixel(b.x as u32, b.y as u32)[3] > 0, "the mirror image");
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
        let near = rulers[0].nearest(canvas(&e, top.x + 20.0, top.y)).0;
        assert!(px.pixel(near.x as u32, near.y as u32)[3] > 0);
    }
}
