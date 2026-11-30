//! The layer palette's work beyond one layer: several layers selected at once, layers dragged to
//! a new place, the layer under a press picked, merging, rasterizing, masks made from the
//! selection and worked into their layers.

use craftstudiopaint_engine::document::{Drop, LayerId, LayerKind, Mask};
use craftstudiopaint_engine::raster::Raster;

use super::Editor;

/// The vector lines the object tool has picked: their layer and their places in its list.
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    pub layer: LayerId,
    pub lines: Vec<usize>,
    /// The control point last pressed (its line and number), shown green (measured).
    pub point: Option<(usize, usize)>,
}

impl Editor {
    // ---- several layers selected ----

    /// The layers selected: the chosen one and the others selected with it, bottom first as the
    /// tree has them.
    pub fn selected_layers(&self) -> Vec<LayerId> {
        self.document
            .all()
            .into_iter()
            .map(|l| l.id)
            .filter(|id| *id == self.layer || self.others.contains(id))
            .collect()
    }

    /// Whether layer `id` is selected (the chosen one or one selected with it).
    pub fn is_selected(&self, id: LayerId) -> bool {
        id == self.layer || self.others.contains(&id)
    }

    /// Adds layer `id` to the layers selected, or takes it out (a press with Ctrl); the chosen
    /// layer stays chosen (taken out, the last one selected is chosen instead).
    pub fn toggle_selected(&mut self, id: LayerId) -> bool {
        if self.document.layer(id).is_none() {
            return false;
        }
        if id == self.layer {
            let Some(next) = self.others.pop() else { return false };
            self.layer = next;
            self.on_mask = false;
        } else if let Some(i) = self.others.iter().position(|o| *o == id) {
            self.others.remove(i);
        } else {
            self.others.push(id);
        }
        self.changed();
        true
    }

    /// Selects every listed layer from the chosen one to `id` (a press with Shift); `id` becomes
    /// the chosen one.
    pub fn select_range(&mut self, id: LayerId) -> bool {
        let listed: Vec<LayerId> = self.document.listed().into_iter().map(|(_, l)| l.id).collect();
        let (Some(a), Some(b)) = (listed.iter().position(|x| *x == self.layer), listed.iter().position(|x| *x == id))
        else {
            return false;
        };
        let (lo, hi) = (a.min(b), a.max(b));
        self.others = listed.get(lo..=hi).unwrap_or(&[]).iter().copied().filter(|x| *x != id).collect();
        self.layer = id;
        self.on_mask = false;
        self.changed();
        true
    }

    // ---- moving and picking ----

    /// Moves layer `id` beside `target` or into folder `target` (a row dragged in the layer
    /// palette), as one step.
    pub fn move_layer_to(&mut self, id: LayerId, target: LayerId, drop: Drop) -> bool {
        self.name_step("Move Layer");
        self.edit_document(None, |e| e.document.move_to(id, target, drop))
    }

    /// The top shown layer with something drawn at canvas point `at` chosen (the select layer
    /// tool); false when there is none or it is chosen already.
    pub fn pick_layer_at(&mut self, at: craftstudiopaint_engine::geom::Vec2) -> bool {
        if !at.is_finite() {
            return false;
        }
        match self.document.layer_at(at.x.floor() as i32, at.y.floor() as i32) {
            Some(id) if id != self.layer || !self.others.is_empty() => self.select_layer(id),
            _ => false,
        }
    }

    // ---- merging ----

    /// Whether the chosen layer can be merged with the one under it: there is one, shown, and
    /// neither is locked or a folder's own row under a correction (measured: greyed with the
    /// layer below hidden).
    pub fn can_merge_down(&self) -> bool {
        let d = &self.document;
        let Some(l) = d.layer(self.layer) else { return false };
        d.below(self.layer).is_some_and(|b| {
            b.visible
                && !b.locked
                && !l.locked
                && !matches!(b.kind, LayerKind::Correction)
                && l.kind != LayerKind::Correction
        })
    }

    /// The chosen layer merged into the one under it: one layer named after the lower, 100 %
    /// Normal, looking as the two did (measured).
    pub fn merge_down(&mut self) -> bool {
        if !self.can_merge_down() {
            return false;
        }
        let Some(lower) = self.document.below(self.layer).map(|l| l.id) else { return false };
        let ids = [lower, self.layer];
        self.name_step("Merge with layer below");
        self.edit_document(None, |e| {
            let done = e.document.merge(&ids, lower, false);
            if done {
                e.layer = lower;
                e.on_mask = false;
                e.others.clear();
            }
            done
        })
    }

    /// Whether several layers are selected to merge.
    pub fn can_merge_selected(&self) -> bool {
        self.selected_layers().len() > 1
    }

    /// The layers selected merged into one named after the chosen layer, in its place (measured).
    pub fn merge_selected(&mut self) -> bool {
        let ids = self.selected_layers();
        if ids.len() < 2 {
            return false;
        }
        let keep = self.layer;
        self.name_step("Merge selected layers");
        self.edit_document(None, |e| {
            let done = e.document.merge(&ids, keep, false);
            if done {
                e.on_mask = false;
                e.others.clear();
            }
            done
        })
    }

    /// Every shown layer and the paper merged into one named after the chosen layer, 100 %
    /// Normal; the hidden layers stay (measured).
    pub fn merge_visible(&mut self) -> bool {
        let shown: Vec<LayerId> = self.document.layers.iter().filter(|l| l.visible).map(|l| l.id).collect();
        // the merged layer takes the place of the chosen one's top folder (or the top shown one)
        let mut top = self.layer;
        while let Some(parent) = self.document.place(top).and_then(|p| p.parent) {
            top = parent;
        }
        let keep = if shown.contains(&top) { top } else { shown.last().copied().unwrap_or(top) };
        let name = self.document.layer(self.layer).filter(|_| keep == top).map(|l| l.name.clone());
        self.name_step("Merge visible layers");
        self.edit_document(None, |e| {
            if !e.document.merge(&shown, keep, true) {
                return false;
            }
            if let (Some(n), Some(l)) = (name, e.document.layer_mut(keep)) {
                l.name = n;
            }
            e.layer = keep;
            e.on_mask = false;
            e.others.clear();
            true
        })
    }

    // ---- converting ----

    /// The chosen layer made a raster layer of what it shows (Layer › Rasterize).
    pub fn rasterize_layer(&mut self) -> bool {
        let id = self.layer;
        self.name_step("Rasterize");
        self.edit_document(None, |e| e.document.rasterize(id))
    }

    /// Whether the chosen layer can be rasterized (a layer drawn from shapes, or with effects).
    pub fn can_rasterize(&self) -> bool {
        self.document.layer(self.layer).is_some_and(|l| {
            let effects = l.tone.is_some()
                || l.colour.on
                || l.border.on
                || l.expression != craftstudiopaint_engine::fills::Expression::Colour;
            !matches!(l.kind, LayerKind::Folder | LayerKind::Correction) && (l.kind != LayerKind::Raster || effects)
        })
    }

    // ---- masks ----

    /// The chosen layer's mask worked into it and taken away (Layer › Apply mask to layer).
    pub fn apply_mask(&mut self) -> bool {
        let id = self.layer;
        self.name_step("Apply mask to layer");
        self.edit_document(None, |e| {
            let done = e.document.apply_mask(id);
            if done {
                e.on_mask = false;
            }
            done
        })
    }

    /// A mask hiding what is outside the selection (`outside`), or what is inside it, on the
    /// chosen layer (Layer › Layer Mask); with nothing selected, outside hides everything and
    /// inside nothing (the manual). An existing mask is replaced.
    pub fn mask_selection(&mut self, outside: bool) -> bool {
        let (w, h) = self.canvas_size();
        let cover: Option<Vec<u8>> = self.selection.as_ref().map(|s| s.selection.cover().to_vec());
        self.name_step(if outside { "Mask Outside Selection" } else { "Mask Selection" });
        self.edit_document(None, |e| {
            let Some(l) = e.document.layer_mut(e.layer) else { return false };
            if l.locked {
                return false;
            }
            let mut hidden = Raster::new(w, h);
            let hide = |inside: u8| if outside { 255 - inside } else { inside };
            match &cover {
                Some(c) => {
                    for y in 0..h {
                        for x in 0..w {
                            let a = hide(c.get((y * w + x) as usize).copied().unwrap_or(0));
                            if a > 0 {
                                hidden.set_pixel(x, y, [0, 0, 0, a]);
                            }
                        }
                    }
                }
                None if outside => {
                    for (tx, ty) in hidden.tiles_in(hidden.bounds()).collect::<Vec<_>>() {
                        if let Some(t) = hidden.tile_mut(tx, ty) {
                            for p in t.px.as_chunks_mut::<4>().0 {
                                *p = [0, 0, 0, 255];
                            }
                        }
                    }
                }
                None => {}
            }
            hidden.drop_clear_tiles();
            l.mask = Some(Mask { hidden, enabled: true });
            e.on_mask = true;
            true
        })
    }

    /// Whether the chosen layer's masked area is shown tinted.
    pub fn show_mask_area(&self) -> bool {
        self.show_mask_area
    }

    /// Shows the masked area tinted, or stops (a view setting: no step).
    pub fn set_show_mask_area(&mut self, on: bool) {
        if self.show_mask_area != on {
            self.show_mask_area = on;
            self.changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;
    use craftstudiopaint_engine::geom::Vec2;

    #[test]
    fn layers_are_selected_together_by_ctrl_and_shift() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let one = e.layer();
        let two = e.add_layer();
        let three = e.add_layer();
        assert_eq!(e.selected_layers(), vec![three]);
        assert!(e.toggle_selected(one));
        assert_eq!(e.selected_layers(), vec![one, three]);
        assert!(e.toggle_selected(one) && e.selected_layers() == vec![three]);
        assert!(e.select_range(one));
        assert_eq!((e.layer(), e.selected_layers()), (one, vec![one, two, three]));
        // a plain press chooses one again
        assert!(e.select_layer(two));
        assert_eq!(e.selected_layers(), vec![two]);
    }

    #[test]
    fn a_dragged_layer_lands_above_below_or_into_a_folder() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let one = e.layer();
        let folder = e.add_folder();
        let two = e.add_layer();
        assert!(e.move_layer_to(two, folder, Drop::Into));
        assert_eq!(e.document().place(two).map(|p| p.parent), Some(Some(folder)));
        // a folder can't go into itself
        assert!(!e.move_layer_to(folder, two, Drop::Above));
        assert!(e.move_layer_to(two, one, Drop::Below));
        let names: Vec<&str> = e.document().listed().iter().map(|(_, l)| l.name.as_str()).collect();
        assert_eq!(names, vec!["Folder 1", "Layer 1", "Layer 2"]);
        assert!(e.undo());
        assert_eq!(e.document().place(two).map(|p| p.parent), Some(Some(folder)));
    }

    #[test]
    fn the_layer_with_paint_under_a_press_is_picked() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let one = e.layer();
        let two = e.add_layer();
        // paint a dot on the first layer only
        e.select_layer(one);
        if let Some(l) = e.document.layer_mut(one) {
            l.pixels.set_pixel(10, 10, [0, 0, 0, 255]);
        }
        e.select_layer(two);
        assert!(e.pick_layer_at(Vec2::new(10.5, 10.5)));
        assert_eq!(e.layer(), one);
        // nothing drawn there: nothing picked
        assert!(!e.pick_layer_at(Vec2::new(40.0, 40.0)));
        assert_eq!(e.layer(), one);
    }

    #[test]
    fn a_mask_is_made_from_the_selection_and_worked_into_the_layer() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let id = e.layer();
        if let Some(l) = e.document.layer_mut(id) {
            for x in 0..64 {
                l.pixels.set_pixel(x, 5, [255, 0, 0, 255]);
            }
        }
        // nothing selected: outside hides everything, inside nothing
        assert!(e.mask_selection(true));
        assert_eq!(e.document().layer(id).and_then(|l| l.mask.as_ref()).map(|m| m.hidden.pixel(3, 3)[3]), Some(255));
        assert!(e.mask_selection(false));
        assert!(e.document().layer(id).and_then(|l| l.mask.as_ref()).is_some_and(|m| m.hidden.is_clear()));
        // hide the left half and apply: the line's left half goes, the mask with it
        if let Some(m) = e.document.layer_mut(id).and_then(|l| l.mask.as_mut()) {
            for x in 0..32 {
                m.hidden.set_pixel(x, 5, [0, 0, 0, 255]);
            }
        }
        assert!(e.apply_mask());
        let l = e.document().layer(id).unwrap();
        assert!(l.mask.is_none() && !e.on_mask());
        assert_eq!((l.pixels.pixel(10, 5)[3], l.pixels.pixel(50, 5)[3]), (0, 255));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Apply mask to layer"));
    }

    fn dot(e: &mut Editor, id: LayerId, x: u32, colour: [u8; 4]) {
        if let Some(l) = e.document.layer_mut(id) {
            l.pixels.set_pixel(x, 5, colour);
        }
    }

    #[test]
    fn merging_keeps_the_look_names_the_right_layer_and_is_one_step() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let one = e.layer();
        dot(&mut e, one, 5, [0, 0, 0, 255]);
        e.set_layer_opacity(0.7);
        let two = e.add_layer();
        dot(&mut e, two, 5, [255, 0, 0, 255]);
        dot(&mut e, two, 9, [255, 0, 0, 255]);
        e.set_layer_opacity(0.5);
        let before = craftstudiopaint_engine::compose::pixel(e.document(), 5, 5);
        assert!(e.can_merge_down() && e.merge_down());
        // the lower's name, 100 % Normal, the same look (measured)
        let l = e.document().layer(one).unwrap();
        assert_eq!((l.name.as_str(), l.opacity, e.layer(), e.document().layers.len()), ("Layer 1", 1.0, one, 1));
        let after = craftstudiopaint_engine::compose::pixel(e.document(), 5, 5);
        for (a, b) in before.iter().zip(after) {
            assert!((a - b).abs() < 2.0 / 255.0, "{before:?} {after:?}");
        }
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Merge with layer below"));
        assert!(e.undo() && e.document().layers.len() == 2);
        // merge selected: the chosen layer's name
        e.select_layer(one);
        assert!(e.toggle_selected(two) && e.merge_selected());
        assert_eq!(e.document().layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), vec!["Layer 1"]);
        assert!(e.undo());
        // merge visible: the paper goes into it, a hidden layer stays
        let three = e.add_layer();
        e.set_layer_visible(one, false);
        e.select_layer(two);
        assert!(e.merge_visible());
        let names: Vec<&str> = e.document().layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, vec!["Layer 1", "Layer 2"]);
        assert!(!e.document().paper.visible && e.document().layer(three).is_none());
        assert_eq!(e.document().layer(two).unwrap().pixels.pixel(30, 30), [255, 255, 255, 255]);
    }

    #[test]
    fn a_hidden_layer_below_cant_be_merged_into() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let one = e.layer();
        e.add_layer();
        e.set_layer_visible(one, false);
        assert!(!e.can_merge_down() && !e.merge_down());
    }

    #[test]
    fn a_vector_layer_is_rasterized_keeping_its_picture() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        e.add_vector_layer();
        assert!(e.can_rasterize());
        let id = e.layer();
        if let Some(l) = e.document.layer_mut(id) {
            l.pixels.set_pixel(3, 3, [0, 0, 0, 255]);
        }
        assert!(e.rasterize_layer());
        let l = e.document().layer(id).unwrap();
        assert_eq!((l.kind, l.pixels.pixel(3, 3)[3]), (LayerKind::Raster, 255));
        assert!(!e.can_rasterize());
    }
}
