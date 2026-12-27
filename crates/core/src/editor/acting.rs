//! Which layers a change acts on: with several layers chosen each of them, with a folder what it
//! holds. The one place that says so, for liquify, the transforms (the flips, the free modes, the mesh
//! and Puppet warp too), the moves, Delete, Fill and the colour corrections. Painting stays on the one
//! chosen layer, and so do the filters.
//!
//! What can't be changed is passed over, the rest changed: a locked layer (a locked folder with all it
//! holds), one its keyframes move, and a hidden one chosen beside others (inside a folder that is moved
//! or transformed a hidden layer goes along, so that it still fits when shown again).

use craftstudiopaint_engine::document::{Layer, LayerId, LayerKind};

use super::Editor;

/// A kind of change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Liquify,
    /// Scale/Rotate, the flips, the free modes, the mesh.
    Transform,
    /// Puppet warp: painted pictures alone.
    Bend,
    Move,
    Clear,
    Fill,
    /// A colour correction.
    Correct,
}

impl Act {
    /// Whether it changes what a chosen folder holds.
    fn enters_folders(self) -> bool {
        // GUESS: a folder is never filled (each of its layers would hide the ones under it)
        self != Act::Fill
    }

    /// Whether a hidden layer in a folder goes along.
    fn takes_hidden(self) -> bool {
        matches!(self, Act::Transform | Act::Bend | Act::Move)
    }
}

/// A layer changed: its own picture (or what draws it), its mask, or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub layer: LayerId,
    pub own: bool,
    pub mask: bool,
}

impl Editor {
    /// Whether more than one layer is chosen, or a folder: a change goes to all of them.
    pub(crate) fn acts_on_several(&self) -> bool {
        !self.others.is_empty() || self.document.layer(self.layer).is_some_and(Layer::is_folder)
    }

    /// What `act` changes now, bottom first as the tree has them; nothing when nothing chosen can be.
    pub(crate) fn acted_on(&self, act: Act) -> Vec<Target> {
        let chosen = self.selected_layers();
        // the chosen layer's mask being worked on, unlinked: the mask alone
        if self.on_mask
            && let Some(l) = self.document.layer(self.layer)
            && let Some(m) = &l.mask
        {
            let alone = !m.linked || matches!(act, Act::Clear | Act::Fill);
            if act == Act::Correct || l.fixed() || (act == Act::Liquify && !l.shows()) {
                return Vec::new();
            }
            if alone {
                return vec![Target { layer: l.id, own: false, mask: true }];
            }
        }
        let several = chosen.len() > 1;
        let mut out = Vec::new();
        for id in self.document.outermost(&chosen) {
            let Some(l) = self.document.layer(id) else { continue };
            // (one hidden layer chosen by itself can be corrected and transformed)
            if !l.shows() && (several || matches!(act, Act::Liquify | Act::Clear | Act::Fill)) {
                continue;
            }
            // GUESS: what lies in a locked folder outside the choice stays free
            self.reach(l, act, &mut out);
        }
        out
    }

    /// Layer `l` and what it holds, as far as `act` changes them.
    fn reach(&self, l: &Layer, act: Act, out: &mut Vec<Target>) {
        if l.fixed() {
            return;
        }
        if l.is_folder() {
            if !act.enters_folders() {
                return;
            }
            let had = out.len();
            for c in l.children.iter().filter(|c| c.shows() || act.takes_hidden()) {
                self.reach(c, act, out);
            }
            // nothing in it goes along: its mask doesn't either
            if out.len() == had && l.frame.is_none() {
                return;
            }
        }
        let t = self.changes(l, act);
        if t.own || t.mask {
            out.push(t);
        }
    }

    /// What `act` changes of layer `l` itself.
    fn changes(&self, l: &Layer, act: Act) -> Target {
        // with a selection a transform takes the painted pixels in it alone (GUESS: lines, texts and the
        // masks stay whole where they are)
        let part = self.selection.is_some();
        let linked = l.mask.as_ref().is_some_and(|m| m.linked);
        let raster = l.kind == LayerKind::Raster;
        let everywhere = l.covers_all() || l.kind == LayerKind::Correction;
        let (own, mask) = match act {
            // (a frame folder's mask is drawn from its frames)
            Act::Liquify => (raster, linked && (raster || everywhere || (l.is_folder() && l.frame.is_none()))),
            Act::Transform | Act::Bend => {
                let shapes = act == Act::Transform && !part;
                let draws = l.kind.drawn() && l.kind != LayerKind::Model3D;
                let own = raster
                    || (shapes
                        && (draws || l.frame.is_some() || (l.kind == LayerKind::Gradient && l.gradient.is_some())));
                (own, linked && !part && (own || everywhere || (l.is_folder() && l.frame.is_none())))
            }
            // (3D: GUESS, its space isn't moved with the others)
            Act::Move => {
                let own = !l.is_folder() || l.frame.is_some();
                (own && l.kind != LayerKind::Model3D, linked && l.kind != LayerKind::Model3D)
            }
            Act::Clear => (raster || (l.kind == LayerKind::Vector && !part), false),
            Act::Fill | Act::Correct => (raster, false),
        };
        Target { layer: l.id, own, mask }
    }

    /// Whether `act` has anything to change in what is chosen: what greys its commands.
    pub fn can_act(&self, act: Act) -> bool {
        !self.acted_on(act).is_empty()
    }
}
