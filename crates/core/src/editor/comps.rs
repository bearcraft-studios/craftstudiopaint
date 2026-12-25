//! The layer comps, each change to them or to what they show one undo step (`engine::comps` does it).

use craftstudiopaint_engine::comps::LayerComps;
use std::hash::{BuildHasher, Hasher, RandomState};

use super::Editor;

/// A number no other comp has.
fn fresh_id() -> u128 {
    let one = || u128::from(RandomState::new().build_hasher().finish());
    (one() << 64) | one()
}

impl Editor {
    pub fn comps(&self) -> &LayerComps {
        &self.document.comps
    }

    /// The comp shown (none: the last document state).
    pub fn comp_shown(&self) -> Option<u128> {
        self.document.comp_shown()
    }

    /// Whether layers made from now on show in the comps there are.
    pub fn comps_show_added(&self) -> bool {
        self.comps_show_added
    }

    pub fn set_comps_show_added(&mut self, on: bool) {
        self.comps_show_added = on;
        self.mark_changed();
    }

    pub fn apply_comp(&mut self, id: u128) -> bool {
        self.name_step("Apply Layer Comp");
        self.edit_document(None, |e| e.document.apply_comp(id))
    }

    /// Back to how the layers looked before a comp was applied.
    pub fn leave_comp(&mut self) -> bool {
        self.name_step("Last Document State");
        self.edit_document(None, |e| e.document.leave_comp())
    }

    /// The previous or the next comp applied.
    pub fn step_comp(&mut self, forward: bool) -> bool {
        self.document.comp_beside(forward).is_some_and(|id| self.apply_comp(id))
    }

    /// A new comp of how the layers look now, named with the next free number; its number.
    pub fn add_comp(&mut self) -> u128 {
        let id = fresh_id();
        self.name_step("Add Layer Comp");
        self.edit_document(None, |e| {
            let name = e.document.comps.fresh_name();
            e.document.add_comp(id, name);
            true
        });
        id
    }

    pub fn save_comp(&mut self, id: u128) -> bool {
        self.name_step("Save Layer Comp");
        self.edit_document(None, |e| e.document.save_comp(id))
    }

    pub fn rename_comp(&mut self, id: u128, name: &str) -> bool {
        self.name_step("Rename Layer Comp");
        self.edit_document(None, |e| e.document.rename_comp(id, name))
    }

    pub fn delete_comps(&mut self, ids: &[u128]) -> bool {
        self.name_step("Delete Layer Comp");
        self.edit_document(None, |e| e.document.delete_comps(ids))
    }

    /// Copies of comps `ids`, each under its own; their numbers.
    pub fn duplicate_comps(&mut self, ids: &[u128]) -> Vec<u128> {
        let mut made = Vec::new();
        self.name_step("Duplicate Layer Comp");
        self.edit_document(None, |e| {
            for of in ids {
                let id = fresh_id();
                if e.document.duplicate_comp(*of, id) {
                    made.push(id);
                }
            }
            !made.is_empty()
        });
        made
    }

    pub fn move_comps(&mut self, ids: &[u128], to: usize) -> bool {
        self.name_step("Move Layer Comp");
        self.edit_document(None, |e| e.document.move_comps(ids, to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(16, 16, 72));
        e.add_layer();
        e
    }

    fn shown(e: &Editor) -> Vec<bool> {
        e.document().layers.iter().map(|l| l.visible).collect()
    }

    #[test]
    fn each_change_to_the_comps_is_one_step_back() {
        let mut e = editor();
        let steps = e.history_done();
        let one = e.add_comp();
        let top = e.layer();
        assert!(e.set_layer_visible(top, false));
        let two = e.add_comp();
        assert_eq!((e.history_done(), e.comps().list.len()), (steps + 2, 2));
        assert!(e.apply_comp(one));
        assert_eq!((shown(&e), e.comp_shown()), (vec![true, true], Some(one)));
        assert!(e.undo());
        assert_eq!((shown(&e), e.comp_shown()), (vec![true, false], Some(two)));
        assert!(e.redo());
        assert_eq!(shown(&e), [true, true]);
        assert!(!e.apply_comp(one) && e.history_done() == steps + 3, "shown already: no step");
        assert!(e.rename_comp(one, "Day") && e.undo());
        assert_eq!(e.comps().list[0].name, "Layer Comp 1");
        assert!(e.move_comps(&[two], 0) && e.delete_comps(&[one, two]) && e.undo());
        assert_eq!(e.comps().list.iter().map(|c| c.id).collect::<Vec<_>>(), [two, one]);
        let made = e.duplicate_comps(&[two, one]);
        assert_eq!((made.len(), e.comps().list.len()), (2, 4));
        assert!(e.undo() && e.comps().list.len() == 2);
    }

    #[test]
    fn the_previous_and_the_next_are_reached_in_the_lists_order() {
        let mut e = editor();
        assert!(!e.step_comp(true) && !e.step_comp(false));
        let ids: Vec<u128> = (0..3)
            .map(|k| {
                let (low, top) = (e.document().layers[0].id, e.document().layers[1].id);
                e.set_layer_visible(low, k != 1);
                e.set_layer_visible(top, k != 2);
                e.add_comp()
            })
            .collect();
        assert!(!e.step_comp(true) && e.step_comp(false));
        assert_eq!(e.comp_shown(), Some(ids[1]));
        assert!(e.step_comp(false) && !e.step_comp(false) && e.step_comp(true));
        assert_eq!(e.comp_shown(), Some(ids[1]));
        assert!(e.leave_comp() && !e.leave_comp());
        assert_eq!(shown(&e), [true, false], "as it was before the first was applied");
    }

    #[test]
    fn a_layer_made_shows_in_the_comps_as_the_switch_says() {
        let mut e = editor();
        assert!(e.comps_show_added(), "as shipped (GUESS)");
        let id = e.add_comp();
        e.add_layer();
        assert_eq!(e.comp_shown(), None, "the last document state again");
        e.set_comps_show_added(false);
        e.add_layer();
        assert!(e.apply_comp(id));
        assert_eq!(shown(&e), [true, true, true, false]);
        // undone past the layers' making, the comp is as it was
        while e.history_done() > 0 && e.document().layers.len() > 2 {
            assert!(e.undo());
        }
        assert!(e.comps().list.iter().all(|c| c.looks.len() == 3));
    }
}
