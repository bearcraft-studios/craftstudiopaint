//! Layer comps: named records of which layers show, to go back to later (the official help: which
//! layers are visible, and whether their masks show and are linked; never opacity, blending, place
//! or effects). They are the document's own, so its file and its undo hold them.

use crate::document::{Document, Layer, LayerId, PAPER};
use std::collections::HashSet;
use std::sync::Arc;

/// What a file's record of a layer has set beside the bits read here, for a layer it never recorded
/// (measured: every record of the known files has them set).
pub const RECORD_BITS: u32 = 0x660;

/// How one layer looks in a comp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub visible: bool,
    /// Whether its mask shows, and moves with it (none: it had no mask, or the file didn't say).
    pub mask: Option<bool>,
    pub linked: Option<bool>,
    /// The other bits of a file's record, kept as they were read.
    pub bits: u32,
    /// It came after the comp was made: how it shows there was the palette's switch's to say.
    pub later: bool,
}

impl Look {
    fn of(visible: bool, mask: Option<&crate::document::Mask>) -> Look {
        Look { visible, mask: mask.map(|m| m.enabled), linked: mask.map(|m| m.linked), bits: RECORD_BITS, later: false }
    }

    fn same(&self, o: &Look) -> bool {
        (self.visible, self.mask, self.linked) == (o.visible, o.mask, o.linked)
    }
}

/// How the layers look, the paper first, then bottom to top (a folder after what it holds, as the
/// files list them).
pub type Looks = Vec<(LayerId, Look)>;

/// A named record of how the layers look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerComp {
    /// Its number, which no other comp has.
    pub id: u128,
    pub name: String,
    pub looks: Looks,
}

/// The comp applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub id: u128,
    /// How the layers looked once it was applied: while they still do, it is the one shown.
    pub then: Looks,
    /// How they looked before a comp was applied.
    pub last: Looks,
}

/// A document's comps, in the palette's order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayerComps {
    pub list: Vec<LayerComp>,
    pub applied: Option<Applied>,
}

impl LayerComps {
    pub fn get(&self, id: u128) -> Option<&LayerComp> {
        self.list.iter().find(|c| c.id == id)
    }

    pub fn index(&self, id: u128) -> Option<usize> {
        self.list.iter().position(|c| c.id == id)
    }

    /// The name a new comp takes: the next free number.
    pub fn fresh_name(&self) -> String {
        let taken = |n: &String| self.list.iter().any(|c| c.name == *n);
        (1..).map(|n| format!("Layer Comp {n}")).find(|n| !taken(n)).unwrap_or_default()
    }
}

fn same(a: &Looks, b: &Looks) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.0 == b.0 && a.1.same(&b.1))
}

fn each<'a>(layers: &'a [Layer], f: &mut impl FnMut(&'a Layer)) {
    for l in layers {
        each(&l.children, f);
        f(l);
    }
}

impl Document {
    /// How the layers look now.
    pub fn looks(&self) -> Looks {
        let mut out = Vec::new();
        if self.paper.present {
            out.push((PAPER, Look::of(self.paper.visible, None)));
        }
        each(&self.layers, &mut |l| out.push((l.id, Look::of(l.visible, l.mask.as_ref()))));
        out
    }

    /// The comp shown: the one applied, until a layer is made, deleted, shown or hidden since.
    pub fn comp_shown(&self) -> Option<u128> {
        let a = self.comps.applied.as_ref()?;
        (self.comps.get(a.id).is_some() && same(&a.then, &self.looks())).then_some(a.id)
    }

    /// Whether what comp `id` was made of is gone: none of its own layers is left.
    pub fn comp_gone(&self, id: u128) -> bool {
        let Some(c) = self.comps.get(id) else { return true };
        let own = |(i, l): &(LayerId, Look)| *i != PAPER && !l.later;
        !self.layers.is_empty() && !c.looks.iter().any(|r| own(r) && self.layer(r.0).is_some())
    }

    fn take_looks(&mut self, looks: &Looks) {
        for (id, look) in looks {
            if *id == PAPER {
                self.paper.visible = look.visible;
                continue;
            }
            let Some(l) = self.layer_mut(*id) else { continue };
            l.visible = look.visible;
            if let Some(m) = l.mask.as_mut() {
                m.enabled = look.mask.unwrap_or(m.enabled);
                m.linked = look.linked.unwrap_or(m.linked);
            }
        }
    }

    /// The layers shown as comp `id` has them; what they looked like before is kept. False when there
    /// is no such comp or it is shown already.
    pub fn apply_comp(&mut self, id: u128) -> bool {
        let shown = self.comp_shown();
        let Some(looks) = self.comps.get(id).map(|c| c.looks.clone()).filter(|_| shown != Some(id)) else {
            return false;
        };
        // (from comp to comp: what is gone back to stays what was there before the first)
        let last = match (&self.comps.applied, shown) {
            (Some(a), Some(_)) => a.last.clone(),
            _ => self.looks(),
        };
        self.take_looks(&looks);
        let then = self.looks();
        Arc::make_mut(&mut self.comps).applied = Some(Applied { id, then, last });
        true
    }

    /// The first comp named `name` applied; false when there is none, or it is shown already.
    pub fn apply_comp_named(&mut self, name: &str) -> bool {
        let id = self.comps.list.iter().find(|c| c.name == name).map(|c| c.id);
        id.is_some_and(|id| self.apply_comp(id))
    }

    /// The layers shown as they were before a comp was applied; false when none is.
    pub fn leave_comp(&mut self) -> bool {
        if self.comp_shown().is_none() {
            return false;
        }
        let Some(a) = Arc::make_mut(&mut self.comps).applied.take() else { return false };
        self.take_looks(&a.last);
        true
    }

    /// The comp before or after the one shown (none shown: the last or the first, GUESS).
    pub fn comp_beside(&self, forward: bool) -> Option<u128> {
        let list = &self.comps.list;
        let at = match (self.comp_shown().and_then(|id| self.comps.index(id)), forward) {
            (Some(i), true) => i + 1,
            (Some(i), false) => i.checked_sub(1)?,
            (None, true) => 0,
            (None, false) => list.len().checked_sub(1)?,
        };
        list.get(at).map(|c| c.id)
    }

    /// A comp of how the layers look now, last in the list; it is the one shown (GUESS).
    pub fn add_comp(&mut self, id: u128, name: String) {
        let looks = self.looks();
        let comps = Arc::make_mut(&mut self.comps);
        comps.list.push(LayerComp { id, name, looks: looks.clone() });
        comps.applied = Some(Applied { id, then: looks.clone(), last: looks });
    }

    /// Comp `id` made over with how the layers look now: it becomes the one shown (the official help).
    pub fn save_comp(&mut self, id: u128) -> bool {
        let mut looks = self.looks();
        let Some(i) = self.comps.index(id) else { return false };
        let comps = Arc::make_mut(&mut self.comps);
        let Some(c) = comps.list.get_mut(i) else { return false };
        for (l, look) in &mut looks {
            if let Some((_, was)) = c.looks.iter().find(|(o, _)| o == l) {
                look.bits = was.bits;
            }
        }
        c.looks.clone_from(&looks);
        comps.applied = Some(Applied { id, then: looks.clone(), last: looks });
        true
    }

    /// Comp `id` given `name`; false when it has it, or the name is empty.
    pub fn rename_comp(&mut self, id: u128, name: &str) -> bool {
        let name = name.trim();
        let Some(i) = self.comps.index(id) else { return false };
        if name.is_empty() || self.comps.list.get(i).is_none_or(|c| c.name == name) {
            return false;
        }
        if let Some(c) = Arc::make_mut(&mut self.comps).list.get_mut(i) {
            name.clone_into(&mut c.name);
        }
        true
    }

    /// The comps `ids` taken out; how the layers look stays.
    pub fn delete_comps(&mut self, ids: &[u128]) -> bool {
        if !self.comps.list.iter().any(|c| ids.contains(&c.id)) {
            return false;
        }
        let comps = Arc::make_mut(&mut self.comps);
        comps.list.retain(|c| !ids.contains(&c.id));
        if comps.applied.as_ref().is_some_and(|a| ids.contains(&a.id)) {
            comps.applied = None;
        }
        true
    }

    /// A copy of comp `of` under it, with number `id`.
    pub fn duplicate_comp(&mut self, of: u128, id: u128) -> bool {
        let Some((i, mut c)) = self.comps.index(of).zip(self.comps.get(of).cloned()) else { return false };
        let taken = |n: &String| self.comps.list.iter().any(|c| c.name == *n);
        let first = format!("{} Copy", c.name);
        let more = (2..).map(|n| format!("{first} {n}"));
        c.name = std::iter::once(first.clone()).chain(more).find(|n| !taken(n)).unwrap_or_default();
        c.id = id;
        Arc::make_mut(&mut self.comps).list.insert(i + 1, c);
        true
    }

    /// The comps `ids` moved, together and in their order, to before the one now at `to`.
    pub fn move_comps(&mut self, ids: &[u128], to: usize) -> bool {
        let to = to.min(self.comps.list.len());
        let (moved, mut rest): (Vec<_>, Vec<_>) = self.comps.list.iter().cloned().partition(|c| ids.contains(&c.id));
        let at = self.comps.list.iter().take(to).filter(|c| !ids.contains(&c.id)).count();
        rest.splice(at..at, moved);
        if rest == self.comps.list {
            return false;
        }
        Arc::make_mut(&mut self.comps).list = rest;
        true
    }

    /// Layers the comps don't have yet put into every one, visible there or not (the palette's switch).
    pub fn follow_comps(&mut self, visible: bool) {
        if self.comps.list.is_empty() {
            return;
        }
        let now = self.looks();
        let lacks = |c: &LayerComp| {
            let has: HashSet<LayerId> = c.looks.iter().map(|l| l.0).collect();
            now.iter().filter(|(id, _)| !has.contains(id)).copied().collect::<Looks>()
        };
        let missing: Vec<Looks> = self.comps.list.iter().map(lacks).collect();
        if missing.iter().all(Vec::is_empty) {
            return;
        }
        for (c, m) in Arc::make_mut(&mut self.comps).list.iter_mut().zip(missing) {
            c.looks.extend(m.into_iter().map(|(id, l)| (id, Look { visible, later: true, ..l })));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{LayerKind, Mask};

    /// Three layers, "Layer 1" to "Layer 3" bottom to top, all shown.
    fn three() -> (Document, [LayerId; 3]) {
        let mut d = Document::new(8, 8, 72);
        let a = d.layers[0].id;
        let (b, c) = (d.add_layer(), d.add_layer());
        (d, [a, b, c])
    }

    fn show(d: &mut Document, id: LayerId, on: bool) {
        d.layer_mut(id).unwrap().visible = on;
    }

    fn shown(d: &Document) -> Vec<bool> {
        d.layers.iter().map(|l| l.visible).collect()
    }

    #[test]
    fn a_comp_brings_back_which_layers_show_and_nothing_else() {
        let (mut d, [a, b, c]) = three();
        d.layer_mut(b).unwrap().mask = Some(Mask::clear(8, 8));
        show(&mut d, c, false);
        d.paper.visible = false;
        d.add_comp(1, "One".into());
        // everything changed since
        show(&mut d, a, false);
        show(&mut d, c, true);
        d.paper.visible = true;
        let l = d.layer_mut(b).unwrap();
        (l.opacity, l.mask.as_mut().unwrap().enabled, l.mask.as_mut().unwrap().linked) = (0.5, false, false);
        assert!(d.apply_comp(1));
        assert_eq!((shown(&d), d.paper.visible), (vec![true, true, false], false));
        let l = d.layer(b).unwrap();
        assert_eq!((l.mask.as_ref().unwrap().enabled, l.mask.as_ref().unwrap().linked), (true, true));
        assert!((l.opacity - 0.5).abs() < 1e-6, "opacity is no part of a comp");
        assert!(!d.apply_comp(1), "shown already");
    }

    #[test]
    fn going_back_brings_what_was_there_before_the_first_comp() {
        let (mut d, [a, b, _]) = three();
        d.add_comp(1, "One".into());
        show(&mut d, a, false);
        d.add_comp(2, "Two".into());
        show(&mut d, b, false);
        assert_eq!(d.comp_shown(), None, "a layer hidden by hand is no comp's look");
        assert!(d.apply_comp(1) && d.apply_comp(2));
        assert_eq!((d.comp_shown(), shown(&d)), (Some(2), vec![false, true, true]));
        assert!(d.leave_comp());
        assert_eq!((d.comp_shown(), shown(&d)), (None, vec![false, false, true]));
        assert!(!d.leave_comp());
    }

    #[test]
    fn a_new_layer_or_a_deleted_one_leaves_the_comp() {
        let (mut d, [_, _, c]) = three();
        d.add_comp(1, "One".into());
        assert_eq!(d.comp_shown(), Some(1));
        let n = d.add_layer();
        assert_eq!(d.comp_shown(), None);
        assert!(d.delete(n));
        assert_eq!(d.comp_shown(), Some(1));
        assert!(d.delete(c));
        assert_eq!(d.comp_shown(), None);
        assert!(d.apply_comp(1), "a layer gone since is passed over");
        assert_eq!(d.comp_shown(), Some(1));
    }

    #[test]
    fn added_layers_show_in_every_comp_as_the_switch_said_then() {
        let (mut d, _) = three();
        d.add_comp(1, "One".into());
        d.add_comp(2, "Two".into());
        d.add_layer();
        d.follow_comps(true);
        d.add_layer();
        d.follow_comps(false);
        d.follow_comps(true);
        assert!(d.apply_comp(2));
        assert_eq!(shown(&d), [true, true, true, true, false]);
        assert!(d.comps.list.iter().all(|c| c.looks.len() == 6));
    }

    #[test]
    fn saved_over_renamed_copied_moved_and_deleted() {
        let (mut d, [a, ..]) = three();
        assert_eq!(d.comps.fresh_name(), "Layer Comp 1");
        d.add_comp(1, d.comps.fresh_name());
        d.add_comp(2, d.comps.fresh_name());
        Arc::make_mut(&mut d.comps).list[0].looks[1].1.bits = 0x40;
        show(&mut d, a, false);
        assert!(d.save_comp(1) && !d.save_comp(9));
        assert_eq!(d.comp_shown(), Some(1));
        assert_eq!((d.comps.list[0].looks[1].1.visible, d.comps.list[0].looks[1].1.bits), (false, 0x40));
        assert!(d.rename_comp(2, " Night ") && !d.rename_comp(2, "Night") && !d.rename_comp(2, " "));
        assert!(d.duplicate_comp(2, 3) && d.duplicate_comp(2, 4));
        let names = |d: &Document| d.comps.list.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&d), ["Layer Comp 1", "Night", "Night Copy 2", "Night Copy"]);
        assert!(d.move_comps(&[1, 4], 4));
        assert_eq!(names(&d), ["Night", "Night Copy", "Layer Comp 1", "Night Copy 2"]);
        assert!(!d.move_comps(&[1, 4], 3), "there already");
        assert!(d.move_comps(&[3], 0));
        assert_eq!(names(&d), ["Night Copy", "Night", "Layer Comp 1", "Night Copy 2"]);
        assert!(d.delete_comps(&[1, 3]) && !d.delete_comps(&[1]));
        assert_eq!((names(&d), d.comp_shown()), (vec!["Night".to_owned(), "Night Copy 2".into()], None));
    }

    #[test]
    fn the_next_and_the_previous_stop_at_the_ends() {
        let (mut d, [a, ..]) = three();
        assert_eq!((d.comp_beside(true), d.comp_beside(false)), (None, None));
        d.add_comp(1, "One".into());
        d.add_comp(2, "Two".into());
        assert_eq!((d.comp_beside(true), d.comp_beside(false)), (None, Some(1)));
        show(&mut d, a, false);
        assert_eq!((d.comp_beside(true), d.comp_beside(false)), (Some(1), Some(2)));
    }

    #[test]
    fn a_comp_whose_layers_are_all_gone_is_told() {
        let (mut d, ids) = three();
        d.add_comp(1, "One".into());
        d.add_above(None, LayerKind::Raster);
        d.follow_comps(true);
        assert!(!d.comp_gone(1));
        for id in ids {
            assert!(d.delete(id));
        }
        assert!(d.comp_gone(1));
        assert!(d.apply_comp(1), "it still says how the ones added since show");
    }

    #[test]
    fn a_folder_comes_after_what_it_holds_and_a_cut_canvas_keeps_the_comps() {
        let mut d = Document::new(8, 8, 72);
        let first = d.layers[0].id;
        let f = d.add_above(Some(first), LayerKind::Folder);
        let mut l = d.layers.remove(0);
        l.visible = false;
        d.layer_mut(f).unwrap().children.push(l);
        assert_eq!(d.looks().iter().map(|l| l.0).collect::<Vec<_>>(), [PAPER, first, f]);
        d.add_comp(1, "One".into());
        let cut = d.cropped(crate::geom::IRect::new(0, 0, 4, 4));
        assert_eq!((cut.comps.list.len(), cut.comp_shown()), (1, Some(1)));
        assert_eq!(crate::canvas::turned(&d, crate::canvas::Turn::Clockwise).comps, d.comps);
    }
}
