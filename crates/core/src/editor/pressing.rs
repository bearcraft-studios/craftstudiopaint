//! Presses that end what is pressed out point by point (figures, curve rulers, frames, balloons, focus and
//! speed lines, the polyline selection): a double press on its last point, or a press on its first. A mouse
//! presses the same spot twice; a finger or a pen lands beside it, so theirs reach further (ours).

use craftstudiopaint_engine::geom::Vec2;

use super::Editor;
use crate::touch::PointerKind;

/// How soon a press must follow another to be its second (seconds), and how far from it a finger's and a
/// pen's may land (interface units).
const SOON: f64 = 0.5;
const FINGER_AGAIN: f32 = 24.0;
const PEN_AGAIN: f32 = 12.0;
/// How near the first point a finger's press closes a shape.
const FINGER_FIRST: f32 = 16.0;

/// The press under way.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Press {
    last: Option<(f64, Vec2)>,
    finger: bool,
    /// How far from the last point it still ends what is being pressed out, when it is a double press's
    /// second.
    again: f32,
}

impl Editor {
    /// A pointer of `kind` pressed at screen point `at`, `time` (seconds), before the tool in hand has it.
    pub(crate) fn pressed(&mut self, at: Vec2, time: f64, kind: PointerKind) {
        let most = match kind {
            PointerKind::Touch => FINGER_AGAIN,
            PointerKind::Pen => PEN_AGAIN,
            PointerKind::Mouse => 0.0,
        };
        let far = most * self.viewport.density.max(0.1);
        let again = self
            .press
            .last
            .is_some_and(|(when, from)| (0.0..=SOON).contains(&(time - when)) && from.distance(at) <= far);
        self.press =
            Press { last: Some((time, at)), finger: kind == PointerKind::Touch, again: if again { most } else { 0.0 } };
    }

    /// How near (screen pixels) this press must land on the last point to end what is being pressed out,
    /// where a mouse's must within `base` interface units.
    pub(super) fn last_reach(&self, base: f32) -> f32 {
        base.max(self.press.again) * self.viewport.density.max(0.1)
    }

    /// [`Self::last_reach`] for the first point, a press on which closes a shape.
    pub(super) fn first_reach(&self, base: f32) -> f32 {
        base.max(if self.press.finger { FINGER_FIRST } else { 0.0 }) * self.viewport.density.max(0.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::figures::CONTINUOUS;
    use craftstudiopaint_engine::document::Document;

    /// The continuous curve's points pressed by `kind` at 1 s apart, then the last one again `apart` units
    /// beside it and `later` seconds on: whether the line is laid.
    fn ended(kind: PointerKind, apart: f32, later: f64) -> bool {
        let mut e = Editor::new(Document::new(800, 800, 72));
        e.set_viewport(crate::editor::Viewport { width: 800.0, height: 800.0, density: 3.0, insets: [0.0; 4] });
        let steps = e.history_done();
        let mut press = |at: Vec2, time: f64| {
            e.pressed(at, time, kind);
            e.figure_begin(at, CONTINUOUS);
            e.ruler_end();
        };
        press(Vec2::new(200.0, 200.0), 1.0);
        press(Vec2::new(400.0, 300.0), 2.0);
        press(Vec2::new(600.0, 200.0), 3.0);
        press(Vec2::new(600.0 + apart * 3.0, 200.0), 3.0 + later);
        e.history_done() > steps
    }

    #[test]
    fn a_double_tap_beside_the_last_point_ends_a_curve() {
        // a finger's second tap lands up to a fingertip away
        assert!(ended(PointerKind::Touch, 0.0, 0.2) && ended(PointerKind::Touch, 20.0, 0.2));
        assert!(ended(PointerKind::Pen, 10.0, 0.2));
        // a point of its own: later, or further
        assert!(!ended(PointerKind::Touch, 20.0, 0.9));
        assert!(!ended(PointerKind::Touch, 40.0, 0.2) && !ended(PointerKind::Pen, 20.0, 0.2));
        // a mouse's as measured, however long after
        assert!(ended(PointerKind::Mouse, 3.0, 0.2) && !ended(PointerKind::Mouse, 8.0, 0.2));
        assert!(ended(PointerKind::Mouse, 3.0, 2.0));
    }
}
