//! Presses that end what is pressed out point by point (figures, curve rulers, frames, balloons, focus and
//! speed lines, the polyline selection): a double press on its last point, or a press on its first. A mouse
//! presses the same spot twice; a finger or a pen lands beside it, so theirs reach further (ours).

use craftstudiopaint_engine::geom::Vec2;

use super::Editor;
use super::frames::CLOSE_REACH;
use crate::touch::PointerKind;

/// How soon a press must follow another to be its second (seconds), and how far from it a finger's and a
/// pen's may land (interface units).
const SOON: f64 = 0.5;
const FINGER_AGAIN: f32 = 24.0;
const PEN_AGAIN: f32 = 12.0;
/// How near the first point a finger's and a pen's press closes a shape (a pen's seen to 7 units off).
const FINGER_FIRST: f32 = 16.0;
const PEN_FIRST: f32 = 10.0;

/// How far a pointer goes on from where it came down before it drags, interface units: a finger's tap rolls.
const FINGER_SLACK: f32 = 10.0;
const SLACK: f32 = 3.0;

/// The press under way.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Press {
    last: Option<(f64, Vec2)>,
    finger: bool,
    /// How near the first point it closes a shape, at the least.
    near: f32,
    /// How far from the last point it still ends what is being pressed out, when it is a double press's
    /// second.
    again: f32,
    /// It is a double press's second, whatever made it.
    twice: bool,
    /// Where it came down (screen), once it laid a point that goes with it: the first one of a line (`true`),
    /// which its drag leaves for a second, or a later one.
    laid: Option<(Vec2, bool)>,
}

impl Editor {
    /// A pointer of `kind` pressed at screen point `at`, `time` (seconds), before the tool in hand has it.
    pub(crate) fn pressed(&mut self, at: Vec2, time: f64, kind: PointerKind) {
        let most = match kind {
            PointerKind::Touch => FINGER_AGAIN,
            PointerKind::Pen => PEN_AGAIN,
            PointerKind::Mouse => 0.0,
        };
        let far = |most: f32| most * self.viewport.density.max(0.1);
        let soon = |most: f32| {
            let last = self.press.last;
            last.is_some_and(|(when, from)| (0.0..=SOON).contains(&(time - when)) && from.distance(at) <= far(most))
        };
        self.press = Press {
            last: Some((time, at)),
            finger: kind == PointerKind::Touch,
            near: match kind {
                PointerKind::Touch => FINGER_FIRST,
                PointerKind::Pen => PEN_FIRST,
                PointerKind::Mouse => 0.0,
            },
            again: if soon(most) { most } else { 0.0 },
            twice: soon(most.max(CLOSE_REACH)),
            laid: None,
        };
        // a finger or a pen isn't anywhere between two presses: where one was before is no place to go on to
        if kind != PointerKind::Mouse {
            self.hover = None;
        }
    }

    /// Whether this press is a double press's second (one nobody told the time of is taken as such).
    pub(super) fn pressed_twice(&self) -> bool {
        self.press.twice || self.press.last.is_none()
    }

    /// How far (screen pixels) the pointer goes on from where it came down before it drags.
    pub(super) fn slack(&self) -> f32 {
        (if self.press.finger { FINGER_SLACK } else { SLACK }) * self.viewport.density.max(0.1)
    }

    /// The press at screen point `at` laid a point of a line, its `first` or a later one: it goes with the
    /// pointer until that lifts.
    pub(super) fn point_laid(&mut self, at: Vec2, first: bool) {
        self.press.laid = Some((at, first));
    }

    /// Whether a point laid goes with the pointer.
    pub(super) fn point_held(&self) -> bool {
        self.press.laid.is_some()
    }

    /// The pointer lifts: the point stays where it is.
    pub(super) fn point_let_go(&mut self) {
        self.press.laid = None;
    }

    /// Where among `points` the pointer, now at `p` (screen point `at`), puts the point its press laid.
    pub(super) fn point_goes(&mut self, points: &mut Vec<Vec2>, p: Vec2, at: Vec2) {
        let slack = self.slack();
        match &mut self.press.laid {
            Some((from, first @ true)) if from.distance(at) > slack => {
                *first = false;
                points.push(p);
            }
            Some((_, false)) => {
                if let Some(last) = points.last_mut() {
                    *last = p;
                }
            }
            _ => {}
        }
    }

    /// The last point of what is being laid point by point (a figure, a ruler, a frame, a balloon, lines) is
    /// taken back; true when something was.
    pub fn take_point_back(&mut self) -> bool {
        let back = self.comic_point_back() || self.ruler_point_back() || self.frame_point_back();
        if back {
            self.press.laid = None;
            self.mark_changed();
        }
        back
    }

    /// Whether [`Editor::take_point_back`] has a point to take.
    pub(super) fn lays_points(&self) -> bool {
        self.comic_lays_points() || self.ruler_lays_points() || self.frame_lays_points()
    }

    /// How near (screen pixels) this press must land on the last point to end what is being pressed out,
    /// where a mouse's must within `base` interface units.
    pub(super) fn last_reach(&self, base: f32) -> f32 {
        base.max(self.press.again) * self.viewport.density.max(0.1)
    }

    /// [`Self::last_reach`] for the first point, a press on which closes a shape.
    pub(super) fn first_reach(&self, base: f32) -> f32 {
        base.max(self.press.near) * self.viewport.density.max(0.1)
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
