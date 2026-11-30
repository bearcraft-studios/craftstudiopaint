//! The ruler tool and drawing along rulers (as measured): a ruler is dragged out on the chosen
//! layer (a straight ruler between the press and the release, a symmetry ruler's line through
//! them), shown as a thin lilac line; a stroke started within about 50 screen pixels of a straight
//! ruler is drawn along its line (View › Snap › Snap to rulers), and every stroke on a layer with
//! a symmetry ruler is drawn again in each of its copies.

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
pub const SYMMETRY: u8 = 7;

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
    /// layer takes none).
    pub fn ruler_begin(&mut self, at: Vec2, kind: u8) -> bool {
        if !matches!(kind, LINEAR | SYMMETRY) || self.document.layer(self.layer).is_none() {
            return false;
        }
        let Some(p) = self.screen_to_canvas(at) else { return false };
        self.end_stroke();
        self.ruler_drag = Some(RulerDrag { kind, from: p, to: p });
        self.mark_changed();
        true
    }

    pub fn ruler_to(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        if let Some(d) = self.ruler_drag.as_mut() {
            d.to = p;
            self.mark_changed();
        }
    }

    /// The ruler being dragged out is called off.
    pub fn ruler_cancel(&mut self) {
        if self.ruler_drag.take().is_some() {
            self.mark_changed();
        }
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
            _ => Ruler::Line { a: d.from, b: d.to },
        };
        let before = self.snapshot();
        let Some(layer) = self.document.layer_mut(self.layer) else { return false };
        layer.rulers.push(ruler);
        let name = RULER_KINDS.get(usize::from(d.kind)).copied().unwrap_or("Ruler");
        self.history.record(before, name.to_owned());
        self.changed();
        true
    }

    /// The rulers to show (canvas): the chosen layer's, and the one being dragged out.
    pub fn rulers_shown(&self) -> Vec<Ruler> {
        let mut out = self.document.layer(self.layer).map_or(Vec::new(), |l| l.rulers.clone());
        if let Some(d) = self.ruler_drag {
            out.push(match d.kind {
                SYMMETRY => Ruler::Symmetry { a: d.from, b: d.to, lines: self.ruler_lines, mirror: self.ruler_mirror },
                _ => Ruler::Line { a: d.from, b: d.to },
            });
        }
        out
    }

    /// The straight ruler of the chosen layer a stroke starting at screen point `at` follows.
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
            .filter(|r| matches!(r, Ruler::Line { .. }))
            .map(|r| {
                let (a, b) = r.ends();
                (Ruler::Line { a: m.apply(a), b: m.apply(b) }.distance(at), *r)
            })
            .filter(|(d, _)| *d <= reach)
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, r)| r)
    }

    /// The chosen layer's symmetry ruler, if it has one (its last).
    pub(super) fn symmetry_for(&self) -> Option<Ruler> {
        self.document.layer(self.layer)?.rulers.iter().rev().find(|r| matches!(r, Ruler::Symmetry { .. })).copied()
    }

    /// Screen point `at` taken onto ruler `r`'s line (on the screen).
    pub(super) fn onto_ruler(&self, r: &Ruler, at: Vec2) -> Vec2 {
        let m = self.to_screen();
        let (a, b) = r.ends();
        Ruler::Line { a: m.apply(a), b: m.apply(b) }.project(at)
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
        assert!(!e.ruler_begin(Vec2::new(10.0, 10.0), 1));
    }
}
