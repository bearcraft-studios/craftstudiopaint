//! Commands played in a row (an auto action): however many there are, they are one undo step. And what a
//! recording takes from the canvas: how far a layer was moved.

use craftstudiopaint_engine::document::LayerKind;

use super::{Editor, Snapshot};

/// How things were before the commands being played.
#[derive(Clone, Debug)]
pub(super) struct Before {
    state: Snapshot,
    /// The history's count of steps, and the document's of edits, then.
    made: u64,
    edits: u64,
}

impl Editor {
    /// Commands are played from here on, up to [`Editor::run_end`].
    pub(crate) fn run_begin(&mut self) {
        self.end_work();
        self.last_edit = None;
        self.run_before =
            Some(Box::new(Before { state: self.snapshot(), made: self.history.made(), edits: self.edits }));
    }

    /// The commands played are done: one undo step called `name`, when they changed anything.
    pub(crate) fn run_end(&mut self, name: &str) -> bool {
        let Some(b) = self.run_before.take() else { return false };
        self.end_work();
        self.last_edit = None;
        if self.history.made() == b.made && self.edits == b.edits {
            return false;
        }
        self.history.join(b.state, b.made, name);
        self.changed();
        true
    }

    /// Steps are taken back while commands are played (one waiting for its settings), or another document
    /// comes in: what was played stays the steps it is, for joined it would take older ones along.
    pub(super) fn run_parted(&mut self) {
        self.run_before = None;
    }

    /// How many times a layer's drawing was moved by hand, and how far the last time (canvas pixels).
    pub(crate) fn moves(&self) -> (u32, i32, i32) {
        self.moves
    }

    /// The chosen layer moved by `dx`, `dy` canvas pixels, as the object tool moves its drawing. False
    /// when it can't be: locked, a folder, or moved by its keyframes.
    pub(crate) fn move_layer_by(&mut self, dx: i32, dy: i32) -> bool {
        let id = self.layer;
        let Some(was) = self.document.layer(id).filter(|l| !l.locked && !l.keyed && !l.is_folder()).cloned() else {
            return false;
        };
        self.name_step("Move");
        self.edit_document(None, |e| {
            if was.kind == LayerKind::Raster {
                e.document.shift_pixels(id, &was, dx, dy, e.on_mask)
            } else {
                e.document.shift_whole(id, dx, dy)
            }
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::colour::Rgba;
    use craftstudiopaint_engine::document::Document;

    #[test]
    fn commands_played_in_a_row_are_one_step() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        e.add_layer();
        let (steps, first) = (e.history_done(), e.layer());
        e.run_begin();
        e.add_layer();
        e.fill_layer(Rgba::new(1.0, 0.0, 0.0, 1.0));
        e.set_layer_opacity(0.5);
        assert!(e.run_end("Three things"));
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Three things"));
        let made = e.layer();
        assert!(e.undo());
        assert!(e.document().layer(made).is_none() && e.layer() == first, "one undo takes all of it back");
        assert!(e.redo());
        assert_eq!(e.document().layer(made).map(|l| l.opacity), Some(0.5));
        // the opacity set again after is a step of its own
        e.set_layer_opacity(0.7);
        assert_eq!(e.history_done(), steps + 2);
        // nothing done: no step
        e.run_begin();
        assert!(!e.run_end("Nothing"));
        assert_eq!(e.history_done(), steps + 2);
    }

    #[test]
    fn steps_taken_back_as_commands_are_played_take_no_older_ones_along() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        e.add_layer();
        e.fill_layer(Rgba::new(1.0, 0.0, 0.0, 1.0));
        let steps = e.history_done();
        e.run_begin();
        e.add_layer();
        e.add_layer();
        assert!(e.undo() && e.undo());
        e.add_layer();
        assert!(!e.run_end("Three things"));
        assert_eq!(e.history_done(), steps + 1, "the steps from before are all there");
        assert!(e.undo());
        assert_eq!(e.history_done(), steps);
    }

    #[test]
    fn a_layer_moves_by_a_distance() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let id = e.add_layer();
        e.fill_layer(Rgba::new(1.0, 0.0, 0.0, 1.0));
        assert!(e.move_layer_by(10, 0));
        let at = |e: &Editor, x: i32| e.document().layer(id).map(|l| l.pixels.pixel_at(x, 5)[3]);
        assert_eq!(at(&e, 5), Some(0));
        assert!(at(&e, 15).is_some_and(|a| a > 0));
        e.undo();
        assert!(at(&e, 5).is_some_and(|a| a > 0));
        assert!(e.set_layer_locked_for_test());
        assert!(!e.move_layer_by(10, 0), "a locked layer stays");
    }

    impl Editor {
        fn set_layer_locked_for_test(&mut self) -> bool {
            let id = self.layer;
            self.document.layer_mut(id).map(|l| l.locked = true).is_some()
        }
    }
}
