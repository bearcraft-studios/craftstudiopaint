//! The layer palette's work beyond one layer: several layers selected at once, layers dragged to
//! a new place, the layer under a press picked, merging, rasterizing, masks made from the
//! selection and worked into their layers.

use craftstudiopaint_engine::document::{Drop, Layer, LayerId, LayerKind, Mask};
use craftstudiopaint_engine::raster::Raster;

use super::Editor;

/// The paper's row's name, and the layer the paper merged into takes (measured).
pub const PAPER_NAME: &str = "Paper";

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

    /// The layers a drag of layer `id`'s row takes along: all those chosen when it is one of them, else it
    /// alone; the outermost, bottom first.
    pub fn dragged_layers(&self, id: LayerId) -> Vec<LayerId> {
        if self.is_selected(id) { self.document.outermost(&self.selected_layers()) } else { vec![id] }
    }

    /// Moves layer `id`, and with it the others chosen when it is one of them, beside `target` or into
    /// folder `target` in their order (a row dragged in the layer palette), as one step.
    pub fn move_layer_to(&mut self, id: LayerId, target: LayerId, drop: Drop) -> bool {
        let ids = self.dragged_layers(id);
        self.name_step("Move Layer");
        self.edit_document(None, |e| e.document.move_all(&ids, target, drop))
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
    /// layer below hidden); both drafts or neither, both selection layers or neither, neither the
    /// Quick Mask (read). With only the paper under it, the paper is the one under it (measured).
    pub fn can_merge_down(&self) -> bool {
        let d = &self.document;
        let Some(l) = d.layer(self.layer) else { return false };
        let quick = |id: LayerId| self.quick_mask.is_some_and(|(q, _)| q == id);
        // (read: hidden layers and folders with nothing in them can't be merged)
        let empty = |l: &Layer| l.is_folder() && l.children.is_empty();
        if !l.visible || empty(l) {
            return false;
        }
        if self.paper_below() {
            // GUESSES: greyed with the paper hidden or locked, as a layer below would be
            return d.paper.shows()
                && !d.paper.locked
                && !l.locked
                && l.kind != LayerKind::Correction
                && !l.draft
                && !l.selection
                && !quick(l.id);
        }
        d.below(self.layer).is_some_and(|b| {
            b.visible
                && !empty(b)
                && !b.locked
                && !l.locked
                && !matches!(b.kind, LayerKind::Correction)
                && l.kind != LayerKind::Correction
                && b.draft == l.draft
                && b.selection == l.selection
                && !quick(b.id)
                && !quick(l.id)
        })
    }

    /// Whether merging down has to ask first what becomes of the lower layer's mask: worked into its
    /// picture, or kept over the two (read).
    pub fn merge_asks_mask(&self) -> bool {
        self.can_merge_down()
            && !self.paper_below()
            && !self.on_selection_layer()
            && self
                .document
                .below(self.layer)
                .is_some_and(|b| b.frame.is_none() && b.mask.as_ref().is_some_and(|m| m.enabled))
    }

    /// The chosen layer merged into the one under it, that one's mask worked into its picture (see
    /// [`Editor::merge_down_keeping`]).
    pub fn merge_down(&mut self) -> bool {
        self.merge_down_keeping(false)
    }

    /// The chosen layer merged into the one under it: one layer named after the lower, at 100 % in the
    /// lower's mode, looking as the two did (measured, both Normal; see
    /// [`craftstudiopaint_engine::document::Document::merge_down`]); the lower's mask kept with `keep_mask`. Two selection layers make one selection layer,
    /// the lower's, its pixels the two's selected areas together (read: they may be merged; GUESS
    /// how: each at its full opacity, the lower's opacity and colour kept).
    pub fn merge_down_keeping(&mut self, keep_mask: bool) -> bool {
        if !self.can_merge_down() {
            return false;
        }
        self.name_step("Merge with layer below");
        // over the paper: the two one raster layer named "Paper", 100 % Normal, the paper's
        // colour under the drawing, the paper's row gone; one step (measured)
        if self.paper_below() {
            let id = self.layer;
            return self.edit_document(None, |e| {
                if !e.document.merge(&[id], id, true) {
                    return false;
                }
                if let Some(l) = e.document.layer_mut(id) {
                    l.name = PAPER_NAME.to_owned();
                }
                e.on_mask = false;
                e.others.clear();
                true
            });
        }
        let Some(lower) = self.document.below(self.layer).map(|l| l.id) else { return false };
        if self.on_selection_layer() {
            let upper = self.layer;
            return self.edit_document(None, |e| {
                let Some(top) = e.document.layer(upper).map(|l| l.pixels.clone()) else { return false };
                let Some(l) = e.document.layer_mut(lower) else { return false };
                let (w, h) = (l.pixels.width(), l.pixels.height());
                for y in 0..h.min(top.height()) {
                    for x in 0..w.min(top.width()) {
                        let (a, b) = (u32::from(top.pixel(x, y)[3]), u32::from(l.pixels.pixel(x, y)[3]));
                        if a > 0 {
                            // the two areas together, as one over the other
                            let both = a + (b * (255 - a) + 127) / 255;
                            l.pixels.set_pixel(x, y, [0, 0, 0, both.min(255) as u8]);
                        }
                    }
                }
                let _ = e.document.remove(upper);
                e.layer = lower;
                e.on_mask = false;
                e.others.clear();
                true
            });
        }
        let upper = self.layer;
        self.edit_document(None, |e| {
            let done = e.document.merge_down(upper, keep_mask);
            if done {
                e.layer = lower;
                e.on_mask = false;
                e.others.clear();
            }
            done
        })
    }

    /// Whether nothing but the paper is under the chosen layer (the lowest layer at the top level,
    /// a paper there).
    fn paper_below(&self) -> bool {
        self.document.paper.present
            && self.document.place(self.layer).is_some_and(|p| p.parent.is_none() && p.index == 0)
    }

    /// The layers selected that show (read: Merge selected layers leaves the hidden ones hidden).
    fn merging_selected(&self) -> Vec<LayerId> {
        let shown = |id: &LayerId| self.document.layer(*id).is_some_and(|l| l.visible);
        self.selected_layers().into_iter().filter(shown).collect()
    }

    /// Whether several layers are selected to merge.
    pub fn can_merge_selected(&self) -> bool {
        self.merging_selected().len() > 1
    }

    /// The layers selected merged into one named after the chosen layer, in its place (measured); the
    /// hidden ones stay as they are, and the merged one is neither locked nor a draft nor a reference
    /// layer (read). With the chosen one hidden, the topmost shown takes its part (GUESS).
    pub fn merge_selected(&mut self) -> bool {
        let ids = self.merging_selected();
        let Some(&top) = ids.last().filter(|_| ids.len() > 1) else { return false };
        let keep = if ids.contains(&self.layer) { self.layer } else { top };
        self.name_step("Merge selected layers");
        self.edit_document(None, |e| {
            let done = e.document.merge(&ids, keep, false);
            if done {
                if let Some(l) = e.document.layer_mut(keep) {
                    (l.locked, l.draft, l.reference) = (false, false, false);
                }
                e.layer = keep;
                e.on_mask = false;
                e.others.clear();
            }
            done
        })
    }

    /// Whether Merge visible layers can be used (read): the chosen layer shown with its folders,
    /// neither a draft nor a selection layer, and at least two shown layers (the paper one) that
    /// are neither.
    pub fn can_merge_visible(&self) -> bool {
        let d = &self.document;
        let Some(l) = d.layer(self.layer) else { return false };
        let mut up = Some(self.layer);
        while let Some(id) = up {
            if !d.layer(id).is_some_and(|l| l.visible) {
                return false;
            }
            up = d.place(id).and_then(|p| p.parent);
        }
        !l.draft && !l.selection && merged_visible(d).len() + usize::from(d.paper.shows()) >= 2
    }

    /// Every shown layer and the paper merged into one named after the chosen layer, 100 %
    /// Normal; the hidden layers stay (measured), and the drafts and selection layers stay
    /// where they are, unmerged (read).
    pub fn merge_visible(&mut self) -> bool {
        if !self.can_merge_visible() {
            return false;
        }
        let shown = merged_visible(&self.document);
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

    /// Whether the chosen layer's picture can go into the layer under it.
    pub fn can_transfer_down(&self) -> bool {
        !self.on_mask && self.document.can_transfer_down(self.layer)
    }

    /// The chosen layer's picture moved into the layer under it, drawn there as it showed; the
    /// layer stays, empty (Layer › Transfer To Lower Layer: measured).
    pub fn transfer_down(&mut self) -> bool {
        if !self.can_transfer_down() {
            return false;
        }
        let id = self.layer;
        self.name_step("Transfer To Lower Layer");
        self.edit_document(None, |e| e.document.transfer_down(id))
    }

    /// The layers selected put into a new folder where the topmost of them was; the folder
    /// chosen (Layer › Create folder and insert layer: measured).
    pub fn group_selected(&mut self) -> bool {
        let ids = self.selected_layers();
        self.name_step("Create folder and insert layer");
        self.edit_document(None, |e| match e.document.group(&ids) {
            Some(folder) => {
                e.new_folder_blend(folder);
                e.layer = folder;
                e.on_mask = false;
                e.others.clear();
                true
            }
            None => false,
        })
    }

    /// A new layer of what every shown layer and the paper show, above the chosen one, named
    /// after it ("Layer 2 2") and chosen; the layers stay (measured).
    pub fn merge_visible_to_new(&mut self) -> bool {
        let above = self.layer;
        self.name_step("Merge visible to new layer");
        self.edit_document(None, |e| match e.document.merge_visible_to_new(above) {
            Some(id) => {
                e.layer = id;
                e.on_mask = false;
                e.others.clear();
                true
            }
            None => false,
        })
    }

    /// Every shown layer and the paper made one layer "Layer 1"; hidden layers and the paper's
    /// row go (Layer › Flatten image: measured).
    pub fn flatten(&mut self) -> bool {
        self.name_step("Flatten image");
        self.edit_document(None, |e| {
            e.layer = e.document.flatten();
            e.on_mask = false;
            e.others.clear();
            true
        })
    }

    // ---- showing one layer alone ----

    /// Whether layer `id` is the only one shown: every layer but it, its folders and its own
    /// layers hidden, and the paper.
    fn shown_alone(&self, id: LayerId) -> bool {
        let d = &self.document;
        d.layer(id).is_some_and(|l| l.visible)
            && !d.paper.shows()
            && d.all().into_iter().all(|l| !l.visible || d.is_within(id, l.id) || d.is_within(l.id, id))
    }

    /// Alt and a press on layer `id`'s eye (measured): only that layer shows (its folders too),
    /// every other one and the paper hidden, what showed before remembered; on the layer shown
    /// alone, what showed before comes back. Not an undo step.
    pub fn show_alone(&mut self, id: LayerId) -> bool {
        if self.document.layer(id).is_none() {
            return false;
        }
        if self.shown_alone(id) {
            let (layers, paper) = match self.alone.take() {
                Some(was) => was,
                None => (self.document.all().iter().map(|l| (l.id, true)).collect(), true),
            };
            for (l, shown) in layers {
                self.set_layer_visible(l, shown);
            }
            self.set_paper_visible(paper);
            return true;
        }
        if self.alone.is_none() {
            let layers = self.document.all().iter().map(|l| (l.id, l.visible)).collect();
            self.alone = Some((layers, self.document.paper.visible));
        }
        let all: Vec<LayerId> = self.document.all().iter().map(|l| l.id).collect();
        for l in all {
            if self.document.is_within(l, id) {
                if l == id {
                    self.set_layer_visible(l, true);
                }
            } else {
                let folder_of_it = self.document.is_within(id, l);
                self.set_layer_visible(l, folder_of_it);
            }
        }
        self.set_paper_visible(false);
        true
    }

    // ---- converting ----

    /// Whether the chosen layer is a folder to ungroup.
    pub fn can_ungroup(&self) -> bool {
        self.document.layer(self.layer).is_some_and(|l| l.is_folder() && l.frame.is_none())
    }

    /// Layer › Ungroup Layer Folder: the chosen folder's layers take its place and the folder
    /// goes; its top layer is chosen (measured).
    pub fn ungroup_folder(&mut self) -> bool {
        if !self.can_ungroup() {
            return false;
        }
        self.name_step("Ungroup Layer Folder");
        let under = self.document.below(self.layer).map(|l| l.id);
        self.edit_document(None, |e| match e.document.ungroup(e.layer) {
            Some(ids) => {
                // (an empty one leaves nothing to choose: the layer that stood under it, else the top)
                let next = ids.first().copied().or(under).filter(|id| e.document.layer(*id).is_some());
                e.layer = next
                    .or_else(|| e.document.layers.last().map(|l| l.id))
                    .unwrap_or(craftstudiopaint_engine::document::PAPER);
                e.others.retain(|id| e.document.layer(*id).is_some());
                e.on_mask = false;
                true
            }
            None => false,
        })
    }

    /// Whether Layer › Hide all visible draft layers would change anything: a draft layer shows, or
    /// some it hid are still hidden to show again (measured: greyed in a document with no draft
    /// layer).
    pub fn can_hide_drafts(&self) -> bool {
        let doc = &self.document;
        doc.all().iter().any(|l| l.draft && l.visible)
            || self.drafts_hidden.iter().any(|id| doc.layer(*id).is_some_and(|l| l.draft && !l.visible))
    }

    /// Layer › Hide all visible draft layers: every draft layer shown is hidden; used again while
    /// some it hid are still hidden, it shows those again instead (draft layers hidden before stay
    /// hidden). Not an undo step, as showing and hiding aren't. False when nothing changed.
    pub fn hide_visible_drafts(&mut self) -> bool {
        let doc = &self.document;
        let back: Vec<LayerId> = std::mem::take(&mut self.drafts_hidden)
            .into_iter()
            .filter(|id| doc.layer(*id).is_some_and(|l| l.draft && !l.visible))
            .collect();
        if !back.is_empty() {
            for id in back {
                self.set_layer_visible(id, true);
            }
            return true;
        }
        let shown: Vec<LayerId> = doc.all().into_iter().filter(|l| l.draft && l.visible).map(|l| l.id).collect();
        for id in &shown {
            self.set_layer_visible(*id, false);
        }
        self.drafts_hidden = shown;
        !self.drafts_hidden.is_empty()
    }

    /// Layer › Layer Settings › Change Layer Name...: the chosen layer called `name` (measured: one
    /// undo step). False when the name is the same or empty (ours: an empty name keeps the old one).
    /// The Quick Mask's layer ends Quick Mask first (read: it becomes an ordinary selection layer).
    pub fn rename_layer(&mut self, name: &str) -> bool {
        let id = self.layer;
        let name: String = name.chars().filter(|c| !c.is_control()).collect();
        if name.trim().is_empty() || self.document.layer(id).is_none_or(|l| l.name == name) {
            return false;
        }
        self.name_step("Change Layer Name");
        self.edit_document(None, move |e| {
            e.quick_mask_to_selection_layer(id);
            let old = e.document.layer(id).map(|l| l.name.clone()).unwrap_or_default();
            // a cel renamed: the timelines follow (the official help)
            e.cel_renamed(id, &old, &name);
            e.document.layer_mut(id).map(|l| l.name = name).is_some()
        })
    }

    /// Layer › Delete layers › Empty layers (`empty`: those with nothing on them) or Hidden layers
    /// (those not shown); the last raster layer stays.
    pub fn delete_layers(&mut self, empty: bool) -> bool {
        self.name_step(if empty { "Delete empty layers" } else { "Delete hidden layers" });
        self.edit_document(None, |e| {
            let doomed: Vec<LayerId> = e
                .document
                .all()
                .into_iter()
                .filter(|l| {
                    if empty {
                        let blank = match l.kind {
                            craftstudiopaint_engine::document::LayerKind::Raster => l.pixels.whole_bounds().is_empty(),
                            craftstudiopaint_engine::document::LayerKind::Vector => l.strokes.is_empty(),
                            craftstudiopaint_engine::document::LayerKind::Text => {
                                l.text.as_ref().is_none_or(|t| t.text.trim().is_empty())
                            }
                            craftstudiopaint_engine::document::LayerKind::Folder => l.children.is_empty(),
                            _ => false,
                        };
                        blank && l.frame.is_none()
                    } else {
                        !l.visible
                    }
                })
                .map(|l| l.id)
                .collect();
            let mut any = false;
            for id in doomed {
                any |= e.document.remove(id).is_some();
            }
            if any && e.document.layer(e.layer).is_none() {
                e.layer = e.document.listed().first().map_or(0, |(_, l)| l.id);
                e.on_mask = false;
            }
            any
        })
    }

    /// Layer › Layer Order › Top or Bottom: the chosen layer to the top or the bottom of its own
    /// list.
    pub fn layer_to_end(&mut self, top: bool) -> bool {
        self.name_step("Move Layer");
        self.edit_document(None, |e| e.document.to_end(e.layer, top))
    }

    /// Whether the chosen layer can go up (`up`) or down in its own list.
    pub fn can_order(&self, up: bool) -> bool {
        let Some(place) = self.document.place(self.layer) else { return false };
        let len = match place.parent {
            None => self.document.layers.len(),
            Some(p) => self.document.layer(p).map_or(0, |f| f.children.len()),
        };
        if up { place.index + 1 < len } else { place.index > 0 }
    }

    /// Layer › Change Selected Layer › Layer Above or Layer Below (Alt+] and Alt+[): the next row
    /// of the layer palette's list chosen.
    pub fn choose_next_layer(&mut self, above: bool) -> bool {
        let listed: Vec<LayerId> = self.document.listed().into_iter().map(|(_, l)| l.id).collect();
        let Some(i) = listed.iter().position(|id| *id == self.layer) else { return false };
        let j = if above { i.checked_sub(1) } else { Some(i + 1) };
        match j.and_then(|j| listed.get(j)) {
            Some(id) => {
                self.layer = *id;
                self.on_mask = false;
                self.changed();
                true
            }
            None => false,
        }
    }

    /// Layer › Convert Layer...: the chosen layer as a raster layer named `name`, its colours
    /// expressed as `expression`, put on by `blend`; `keep` leaves the layer as it was and
    /// converts a copy above it (measured rows).
    pub fn convert_layer(
        &mut self,
        name: &str,
        expression: craftstudiopaint_engine::fills::Expression,
        blend: craftstudiopaint_engine::document::LayerBlend,
        keep: bool,
    ) -> bool {
        let name: String = name.chars().filter(|c| !c.is_control()).take(256).collect();
        self.converting(keep, |e, id| match e.document.layer_mut(id) {
            Some(l) => {
                if !name.trim().is_empty() {
                    l.name = name;
                }
                l.expression = expression;
                if !l.is_folder() {
                    l.blend = blend;
                }
                true
            }
            None => false,
        })
    }

    /// The chosen layer (a copy of it when `keep`), rasterized, changed by `convert`: one step in all; as it
    /// was when that can't be done.
    fn converting(&mut self, keep: bool, convert: impl FnOnce(&mut Editor, LayerId) -> bool) -> bool {
        if self.document.layer(self.layer).is_none() {
            return false;
        }
        self.end_work();
        let before = self.snapshot();
        let naming = self.prefs.copy_naming;
        self.name_step("Convert Layer");
        let done = self.edit_document(None, |e| {
            if keep {
                e.layer = e.document.duplicate(e.layer, naming).unwrap_or(e.layer);
                e.others.clear();
                e.on_mask = false;
            }
            let id = e.layer;
            if e.can_rasterize() {
                e.document.rasterize(id);
            }
            convert(e, id)
        });
        if !done {
            self.restore(before);
        }
        done
    }

    /// Layer › Convert to lines and tones...: the chosen layer made into a folder above it of
    /// its outline, its tones by brightness band and a white fill, the layer hidden and the folder
    /// chosen (measured); one undo step.
    /// Convert to lines and tones' Preview: the conversion with `s` shown over the layers as
    /// they were before it (`None`: the layers as they were), the folder chosen while shown; no
    /// undo step.
    pub fn lines_and_tones_show(&mut self, s: Option<&craftstudiopaint_engine::linetone::LineTone>) {
        self.end_stroke();
        if let Some(before) = self.line_tone_before.take() {
            self.restore(before);
        }
        if let Some(s) = s {
            self.end_work();
            let before = self.snapshot();
            if let Some(id) = self.document.add_lines_and_tones(self.layer, s) {
                self.layer = id;
                self.on_mask = false;
                self.line_tone_before = Some(before);
            }
        }
        self.changed();
    }

    pub fn convert_to_lines_and_tones(&mut self, s: &craftstudiopaint_engine::linetone::LineTone) -> bool {
        self.end_work();
        // a preview shown is taken back first: the conversion is made from the layers as they were
        if let Some(shown) = self.line_tone_before.take() {
            self.restore(shown);
        }
        let before = self.snapshot();
        let Some(id) = self.document.add_lines_and_tones(self.layer, s) else { return false };
        self.layer = id;
        self.on_mask = false;
        self.history.record(before, "Convert to lines and tones".to_owned());
        self.edits += 1;
        self.changed();
        true
    }

    /// Layer › Convert Layer to a vector layer: the chosen layer's lines traced into vector lines
    /// (measured: along their middles, their widths kept, in black with the measured vector
    /// settings' defaults), named `name` with `blend`; a copy of it first when `keep`.
    pub fn convert_layer_to_vector(
        &mut self,
        name: &str,
        blend: craftstudiopaint_engine::document::LayerBlend,
        keep: bool,
        trace_settings: &craftstudiopaint_engine::trace::TraceSettings,
        anti_aliasing: craftstudiopaint_engine::subtool::AntiAliasing,
        black: bool,
    ) -> bool {
        use craftstudiopaint_engine::stroke::PathPoint;
        use craftstudiopaint_engine::subtool::BrushSettings;
        use craftstudiopaint_engine::trace::trace;
        use craftstudiopaint_engine::vector::VectorStroke;
        use std::sync::Arc;
        self.converting(keep, |e, id| {
            let Some(l) = e.document.layer(id).filter(|l| !l.is_folder()) else { return false };
            // not all in black: the lines take the layer's ink colour (ours: its painted pixels'
            // mean)
            let colour = if black { craftstudiopaint_engine::colour::Rgba::BLACK } else { ink_colour(&l.pixels) };
            let strokes: Vec<Arc<VectorStroke>> = trace(&l.pixels, trace_settings)
                .into_iter()
                .map(|t| {
                    let widest = t.points.iter().map(|p| p.1 * 2.0).fold(1.0f32, f32::max);
                    let mut settings = BrushSettings::round(widest);
                    // measured: the conversion's anti-aliasing (None at first)
                    settings.anti_aliasing = anti_aliasing;
                    let path: Vec<PathPoint> = t
                        .points
                        .iter()
                        .enumerate()
                        .map(|(i, (p, half))| PathPoint {
                            x: p.x,
                            y: p.y,
                            pressure: 1.0,
                            tilt: 1.0,
                            azimuth: 0.0,
                            twist: 0.0,
                            time: i as f64 * 0.01,
                            speed: 0.0,
                            scale: (half * 2.0 / widest).clamp(0.05, 1.0),
                            opacity: 1.0,
                        })
                        .collect();
                    let pins = (0..path.len()).collect();
                    Arc::new(VectorStroke {
                        path,
                        pins,
                        corners: Vec::new(),
                        fitted: false,
                        settings: Arc::new(settings),
                        // measured: Export all in black at first
                        colour,
                        sub: craftstudiopaint_engine::colour::Rgba::WHITE,
                        zoom: 1.0,
                        seed: 0,
                        // traced lines are splines
                        curve: craftstudiopaint_engine::vector::CurveKind::Spline,
                        held: None,
                    })
                })
                .collect();
            let name: String = name.chars().filter(|c| !c.is_control()).take(256).collect();
            let Some(l) = e.document.layer_mut(id) else { return false };
            l.kind = LayerKind::Vector;
            l.strokes = strokes;
            if !name.trim().is_empty() {
                l.name = name;
            }
            l.blend = blend;
            e.document.redraw(id);
            true
        })
    }

    /// Layer › Convert Layer to an image material layer: the chosen layer's picture kept as it is
    /// (cut to what is painted) and drawn placed where it was, named `name` with `blend`; a copy
    /// of it first when `keep` (measured: the image material mark, its placing rows).
    pub fn convert_layer_to_image(
        &mut self,
        name: &str,
        blend: craftstudiopaint_engine::document::LayerBlend,
        keep: bool,
    ) -> bool {
        self.converting(keep, |e, id| {
            let Some(l) = e.document.layer(id).filter(|l| !l.is_folder()) else { return false };
            let b = l.pixels.painted_bounds();
            if b.is_empty() {
                return false;
            }
            let picture = l.pixels.cropped(b);
            let material = craftstudiopaint_engine::image_layer::ImageMaterial::new(picture, b.x0 as f32, b.y0 as f32);
            let name: String = name.chars().filter(|c| !c.is_control()).take(256).collect();
            let Some(l) = e.document.layer_mut(id) else { return false };
            l.kind = LayerKind::Image;
            l.material = Some(material);
            if !name.trim().is_empty() {
                l.name = name;
            }
            l.blend = blend;
            e.document.redraw(id);
            true
        })
    }

    /// The chosen image material layer's placing changed by `f` (its rows), as one step (all that a slider
    /// held changes together).
    pub fn edit_image_material(
        &mut self,
        f: impl FnOnce(&mut craftstudiopaint_engine::image_layer::ImageMaterial),
    ) -> bool {
        let id = self.layer;
        let Some(mut m) = self.document.layer(id).and_then(|l| l.material.clone()) else { return false };
        let before = m.clone();
        f(&mut m);
        if m == before {
            return false;
        }
        if self.slider_places(&m) {
            return true;
        }
        self.name_step("Transformation");
        self.edit_document(None, |e| {
            if let Some(l) = e.document.layer_mut(id) {
                l.material = Some(m);
            }
            e.document.redraw(id);
            true
        })
    }

    /// The chosen layer's image material (its picture and placing), when it is one.
    pub fn image_material(&self) -> Option<&craftstudiopaint_engine::image_layer::ImageMaterial> {
        self.document.layer(self.layer).and_then(|l| l.material.as_ref())
    }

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

    /// Whether the chosen layer's expression colour can be stored for good: an unlocked raster
    /// layer showing grey or black and white as a preview.
    pub fn can_keep_expression(&self) -> bool {
        self.document.layer(self.layer).is_some_and(|l| {
            l.kind == LayerKind::Raster
                && !l.locked
                && !l.expression_kept
                && l.expression != craftstudiopaint_engine::fills::Expression::Colour
        })
    }

    /// The chosen layer's expression colour stored in its pixels for good (Layer Property's Apply
    /// expression color of preview); what is drawn on it from then on takes that expression's
    /// colour.
    pub fn keep_expression(&mut self) -> bool {
        if !self.can_keep_expression() {
            return false;
        }
        let id = self.layer;
        self.name_step("Apply expression color of preview");
        self.edit_document(None, |e| e.document.keep_expression(id))
    }

    // ---- masks ----

    /// Whether [`Editor::apply_mask`] can: an unlocked layer with a mask and a picture of its own to work it into.
    pub fn can_apply_mask(&self) -> bool {
        self.document.layer(self.layer).is_some_and(|l| {
            l.mask.is_some() && !l.locked && !matches!(l.kind, LayerKind::Folder | LayerKind::Correction)
        })
    }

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
            if l.fixed() {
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
            l.mask = Some(Mask { hidden, enabled: true, linked: true });
            e.on_mask = true;
            true
        }) && self.mask_made()
    }

    /// Turns the link between the chosen layer and its mask on or off (a press on the mark
    /// between their thumbnails, or Layer › Layer Mask › Link Mask to Layer: measured).
    pub fn toggle_mask_link(&mut self, id: LayerId) -> bool {
        self.name_step("Switch link for mask");
        self.edit_document(None, |e| match e.document.layer_mut(id).and_then(|l| l.mask.as_mut()) {
            Some(m) => {
                m.linked = !m.linked;
                true
            }
            None => false,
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

/// The top layers Merge visible layers merges (read): the shown ones that are neither drafts nor
/// selection layers.
fn merged_visible(d: &craftstudiopaint_engine::document::Document) -> Vec<LayerId> {
    d.layers.iter().filter(|l| l.visible && !l.draft && !l.selection).map(|l| l.id).collect()
}

/// The mean colour of a picture's painted pixels (those at least half covered), black when none.
fn ink_colour(picture: &craftstudiopaint_engine::raster::Raster) -> craftstudiopaint_engine::colour::Rgba {
    let b = picture.painted_bounds();
    let mut sum = [0.0f64; 3];
    let mut n = 0.0f64;
    for y in b.y0.max(0)..b.y1.max(0) {
        for x in b.x0.max(0)..b.x1.max(0) {
            let [r, g, bl, a] = picture.pixel(x as u32, y as u32);
            if a >= 128 {
                // straight colour from the premultiplied pixel
                let k = 255.0 / f64::from(a);
                sum[0] += f64::from(r) * k;
                sum[1] += f64::from(g) * k;
                sum[2] += f64::from(bl) * k;
                n += 1.0;
            }
        }
    }
    if n == 0.0 {
        return craftstudiopaint_engine::colour::Rgba::BLACK;
    }
    let c = |v: f64| ((v / n) / 255.0).clamp(0.0, 1.0) as f32;
    craftstudiopaint_engine::colour::Rgba::new(c(sum[0]), c(sum[1]), c(sum[2]), 1.0)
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
        assert!(!e.document().paper.present && e.document().layer(three).is_none());
        assert_eq!(e.document().layer(two).unwrap().pixels.pixel(30, 30), [255, 255, 255, 255]);
    }

    #[test]
    fn transfer_to_lower_layer_keeps_the_look_and_leaves_the_layer_empty() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let one = e.layer();
        dot(&mut e, one, 5, [0, 0, 0, 255]);
        let two = e.add_layer();
        dot(&mut e, two, 9, [0, 0, 255, 255]);
        e.set_layer_opacity(0.5);
        let before = craftstudiopaint_engine::compose::pixel(e.document(), 9, 5);
        assert!(e.can_transfer_down() && e.transfer_down());
        // the look the same (measured), the upper empty with its opacity and name, still chosen
        let after = craftstudiopaint_engine::compose::pixel(e.document(), 9, 5);
        for (a, b) in before.iter().zip(after) {
            assert!((a - b).abs() < 2.0 / 255.0, "{before:?} {after:?}");
        }
        let (l1, l2) = (e.document().layer(one).unwrap(), e.document().layer(two).unwrap());
        assert!(l2.pixels.is_clear() && l2.opacity == 0.5 && l2.name == "Layer 2" && e.layer() == two);
        assert_eq!((l1.pixels.pixel(9, 5)[3], l1.opacity), (128, 1.0));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Transfer To Lower Layer"));
        // nothing under the bottom layer: greyed (measured: the paper isn't a layer to go into)
        e.select_layer(one);
        assert!(!e.can_transfer_down() && !e.transfer_down());
    }

    #[test]
    fn create_folder_and_insert_layer_puts_the_selected_layers_in_a_new_folder() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let one = e.layer();
        let two = e.add_layer();
        let three = e.add_layer();
        // one layer: the folder takes its place, the folder chosen (measured)
        e.select_layer(two);
        assert!(e.group_selected());
        let folder = e.layer();
        let names: Vec<(usize, &str)> = e.document().listed().iter().map(|(d, l)| (*d, l.name.as_str())).collect();
        assert_eq!(names, vec![(0, "Layer 3"), (0, "Folder 1"), (1, "Layer 2"), (0, "Layer 1")]);
        assert_eq!(e.document().layer(folder).map(|l| l.is_folder()), Some(true));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Create folder and insert layer"));
        assert!(e.undo());
        // two selected apart: one folder at the topmost's place holding both in order (measured)
        e.select_layer(three);
        assert!(e.toggle_selected(one) && e.group_selected());
        let names: Vec<(usize, &str)> = e.document().listed().iter().map(|(d, l)| (*d, l.name.as_str())).collect();
        assert_eq!(names, vec![(0, "Folder 1"), (1, "Layer 3"), (1, "Layer 1"), (0, "Layer 2")]);
    }

    #[test]
    fn merge_visible_to_new_layer_and_flatten_image_as_measured() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let one = e.layer();
        dot(&mut e, one, 5, [0, 0, 0, 255]);
        let two = e.add_layer();
        dot(&mut e, two, 9, [255, 0, 0, 255]);
        let three = e.add_layer();
        dot(&mut e, three, 12, [0, 0, 255, 255]);
        e.set_layer_visible(three, false);
        e.select_layer(two);
        assert!(e.merge_visible_to_new());
        // "Layer 2 2" right above the chosen layer, the paper in it, the others staying
        let new = e.layer();
        let names: Vec<&str> = e.document().listed().iter().map(|(_, l)| l.name.as_str()).collect();
        assert_eq!(names, vec!["Layer 3", "Layer 2 2", "Layer 2", "Layer 1"]);
        let l = e.document().layer(new).unwrap();
        assert_eq!(
            (l.pixels.pixel(30, 30), l.pixels.pixel(9, 5), l.pixels.pixel(12, 5)),
            ([255, 255, 255, 255], [255, 0, 0, 255], [255, 255, 255, 255])
        );
        assert!(e.document().paper.present);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Merge visible to new layer"));
        // flatten: one "Layer 1", the hidden layer and the paper's row gone (measured)
        assert!(e.flatten());
        let d = e.document();
        assert_eq!(d.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), vec!["Layer 1"]);
        assert!(!d.paper.present && !d.paper.shows());
        assert_eq!(d.layers[0].pixels.pixel(12, 5), [255, 255, 255, 255]);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Flatten image"));
        assert!(e.undo() && e.document().paper.present && e.document().layers.len() == 4);
    }

    #[test]
    fn alt_on_an_eye_shows_one_layer_alone_and_puts_back_what_showed() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let one = e.layer();
        let two = e.add_layer();
        let three = e.add_layer();
        e.set_layer_visible(one, false);
        let steps = e.history_done();
        assert!(e.show_alone(two));
        let shown = |e: &Editor| e.document().all().iter().map(|l| l.visible).collect::<Vec<_>>();
        assert_eq!((shown(&e), e.document().paper.visible), (vec![false, true, false], false));
        // another layer's eye meanwhile: that one alone
        assert!(e.show_alone(three));
        assert_eq!(shown(&e), vec![false, false, true]);
        // again on the one shown alone: what showed before (layer 1 hidden) comes back
        assert!(e.show_alone(three));
        assert_eq!((shown(&e), e.document().paper.visible), (vec![false, true, true], true));
        // no undo step (measured)
        assert_eq!(e.history_done(), steps);
    }

    #[test]
    fn an_unlinked_mask_stays_while_its_layer_moves() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let id = e.layer();
        dot(&mut e, id, 10, [0, 0, 0, 255]);
        assert!(e.add_mask());
        if let Some(m) = e.document.layer_mut(id).and_then(|l| l.mask.as_mut()) {
            m.hidden.set_pixel(30, 30, [0, 0, 0, 255]);
        }
        assert!(e.toggle_mask_link(id));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Switch link for mask"));
        let was = e.document().layer(id).cloned().unwrap();
        // the layer worked on: only its picture moves
        assert!(e.edit_mask(false));
        e.document.shift_pixels(id, &was, 5, 0, false);
        let l = e.document().layer(id).unwrap();
        let m = l.mask.as_ref().unwrap();
        assert_eq!((l.pixels.pixel(15, 5)[3], m.hidden.pixel(30, 30)[3]), (255, 255));
        // the mask worked on: only the mask moves (the picture stays where it went)
        e.document.shift_pixels(id, &was, 5, 0, true);
        let l = e.document().layer(id).unwrap();
        let m = l.mask.as_ref().unwrap();
        assert_eq!((l.pixels.pixel(15, 5)[3], m.hidden.pixel(35, 30)[3], m.hidden.pixel(30, 30)[3]), (255, 255, 0));
        // linked again: both move together, and a tone's screen with them
        assert!(e.toggle_mask_link(id));
        e.document.layer_mut(id).unwrap().tone = Some(craftstudiopaint_engine::fills::Tone::default());
        let was = e.document().layer(id).cloned().unwrap();
        e.document.shift_pixels(id, &was, 0, 5, false);
        let l = e.document().layer(id).unwrap();
        let m = l.mask.as_ref().unwrap();
        assert_eq!((l.pixels.pixel(15, 10)[3], m.hidden.pixel(35, 35)[3]), (255, 255));
        assert_eq!(l.tone.map(|t| t.origin), Some((0, 5)));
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

    #[test]
    fn the_layer_menus_leftovers_work_as_measured() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let one = e.layer();
        // a folder ungrouped: its layer takes its place and is chosen (measured)
        assert!(e.group_selected());
        let folder = e.layer();
        assert!(e.can_ungroup());
        assert!(e.ungroup_folder());
        assert!(e.document().layer(folder).is_none());
        assert_eq!(e.layer(), one);
        assert_eq!(e.document().place(one).map(|p| p.parent), Some(None));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Ungroup Layer Folder"));
        assert!(!e.can_ungroup());
        // order: the bottom layer to the top and back
        let two = e.add_layer();
        let three = e.add_layer();
        assert!(e.select_layer(one));
        assert!(e.can_order(true) && !e.can_order(false));
        assert!(e.layer_to_end(true));
        assert_eq!(e.document().layers.last().map(|l| l.id), Some(one));
        assert!(e.layer_to_end(false));
        assert_eq!(e.document().layers.first().map(|l| l.id), Some(one));
        assert!(!e.layer_to_end(false));
        // the layer above and below in the list
        assert!(e.choose_next_layer(true));
        assert_eq!(e.layer(), two);
        assert!(e.choose_next_layer(false) && e.layer() == one);
        // empty layers deleted (the last raster layer stays); hidden ones deleted
        assert!(e.delete_layers(true));
        assert_eq!(e.document().all().len(), 1, "every layer was empty: one is left");
        let four = e.add_layer();
        let _ = (three, four);
        let id = e.layer();
        assert!(e.set_layer_visible(id, false));
        assert!(e.delete_layers(false));
        assert!(e.document().layer(id).is_none());
    }

    #[test]
    fn hide_all_visible_draft_layers_hides_them_and_shows_them_again() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let plain = e.layer();
        let drafts = [e.add_layer(), e.add_layer(), e.add_layer()];
        for id in drafts {
            if let Some(l) = e.document.layer_mut(id) {
                l.draft = true;
            }
        }
        // a draft layer hidden before stays hidden throughout
        assert!(e.set_layer_visible(drafts[2], false));
        let steps = e.history_done();
        let shown = |e: &Editor| {
            [plain, drafts[0], drafts[1], drafts[2]].map(|id| e.document().layer(id).is_some_and(|l| l.visible))
        };
        assert!(e.hide_visible_drafts());
        assert_eq!(shown(&e), [true, false, false, false]);
        // again: the ones it hid come back
        assert!(e.hide_visible_drafts());
        assert_eq!(shown(&e), [true, true, true, false]);
        // one shown by hand meanwhile: the rest come back
        assert!(e.hide_visible_drafts());
        assert!(e.set_layer_visible(drafts[0], true));
        assert!(e.hide_visible_drafts());
        assert_eq!(shown(&e), [true, true, true, false]);
        // no undo steps
        assert_eq!(e.history_done(), steps);
        // nothing to hide
        let mut none = Editor::new(Document::new(64, 64, 72));
        assert!(!none.hide_visible_drafts());
    }

    #[test]
    fn a_selection_comes_from_a_layers_opaque_parts_and_a_layer_converts() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let id = e.layer();
        if let Some(l) = e.document.layer_mut(id) {
            for y in 10..20 {
                for x in 10..30 {
                    l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        assert!(e.selection_from_layer(craftstudiopaint_engine::selection::SelectMode::New));
        let b = e.selection().unwrap().bounds;
        assert_eq!((b.x0, b.y0, b.x1, b.y1), (10, 10, 30, 20));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Create Selection"));
        // taken away again: nothing left
        assert!(e.selection_from_layer(craftstudiopaint_engine::selection::SelectMode::Remove));
        assert!(e.selection().is_none());
        // converted, the layer kept: a grey copy named as asked above it
        let n = e.document().all().len();
        assert!(e.convert_layer(
            "Converted",
            craftstudiopaint_engine::fills::Expression::Grey,
            craftstudiopaint_engine::document::LayerBlend::Mode(craftstudiopaint_engine::subtool::BlendMode::Multiply),
            true,
        ));
        assert_eq!(e.document().all().len(), n + 1);
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!(l.name, "Converted");
        assert_eq!(l.expression, craftstudiopaint_engine::fills::Expression::Grey);
        // converted to a vector layer: its bar traced into one line along its middle, as wide
        assert!(e.convert_layer_to_vector(
            "Traced",
            craftstudiopaint_engine::document::LayerBlend::Mode(craftstudiopaint_engine::subtool::BlendMode::Normal),
            false,
            &craftstudiopaint_engine::trace::TraceSettings::default(),
            craftstudiopaint_engine::subtool::AntiAliasing::None,
            true,
        ));
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!((l.kind, l.name.as_str(), l.strokes.len()), (LayerKind::Vector, "Traced", 1));
        let s = &l.strokes[0];
        assert!(s.path.iter().all(|p| (p.y - 15.0).abs() < 1.5), "{:?}", s.path);
        assert!((9.0..=13.0).contains(&s.settings.size_px()), "{}", s.settings.size_px());
        // traced lines are splines
        assert_eq!(s.curve, craftstudiopaint_engine::vector::CurveKind::Spline);
        assert!(l.pixels.pixel(20, 15)[3] == 255 && l.pixels.pixel(20, 30)[3] == 0);
        assert!(e.undo() && e.document().layer(e.layer()).is_some_and(|l| l.kind != LayerKind::Vector));
        // converted to an image material layer: the same picture, placed; its rows scale it
        assert!(e.convert_layer_to_image(
            "Picture",
            craftstudiopaint_engine::document::LayerBlend::Mode(craftstudiopaint_engine::subtool::BlendMode::Normal),
            false,
        ));
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!((l.kind, l.name.as_str()), (LayerKind::Image, "Picture"));
        assert_eq!((l.pixels.pixel(10, 10)[3], l.pixels.pixel(29, 19)[3], l.pixels.pixel(31, 15)[3]), (255, 255, 0));
        use crate::panels::{operation_item, set_property};
        assert!(set_property(&mut e, operation_item::SCALE_W, 150.0));
        let m = e.image_material().unwrap();
        // the ratio kept: both 150 %, about the middle (20, 15): from 5 to 35 across
        assert_eq!((m.scale_x, m.scale_y), (150.0, 150.0));
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!((l.pixels.pixel(6, 15)[3], l.pixels.pixel(33, 15)[3], l.pixels.pixel(3, 15)[3]), (255, 255, 0));
        assert!(set_property(&mut e, operation_item::IMAGE_BUTTONS, 1.0));
        assert!(e.image_material().unwrap().flip_x);
        // tiled (measured): ticked, its way of repeating, and its direction under its "+"
        assert!(crate::panels::set_check(&mut e, operation_item::TILING, true));
        assert!(set_property(&mut e, operation_item::TILING, 2.0));
        let rows = |e: &Editor| crate::panels::operation_rows(e, 0).iter().map(|r| r.label.clone()).collect::<Vec<_>>();
        assert!(!rows(&e).contains(&"Tiling direction".to_owned()));
        crate::panels::toggle_plus(&mut e, operation_item::TILING);
        assert!(rows(&e).contains(&"Tiling direction".to_owned()));
        assert!(set_property(&mut e, operation_item::TILING_DIRECTION, 1.0));
        let m = e.image_material().unwrap();
        assert!(m.tiling);
        assert_eq!(
            (m.tile_method, m.tile_direction),
            (
                craftstudiopaint_engine::image_layer::TileMethod::Flip,
                craftstudiopaint_engine::image_layer::TileDirection::Across
            )
        );
        // the tiles reach the canvas's far side
        assert!(e.document().layer(e.layer()).is_some_and(|l| l.pixels.pixel(1, 15)[3] == 255));
        // kept in the project file
        let bytes = crate::files::project_bytes(e.document(), e.layer());
        let (doc, _) = crate::files::read_project(&bytes).unwrap();
        let back = doc.all().into_iter().find(|l| l.kind == LayerKind::Image).unwrap();
        assert_eq!(back.material.as_ref(), e.image_material());
        assert_eq!(back.pixels.pixel(6, 15)[3], 255);
    }

    #[test]
    fn a_mask_is_worked_only_into_a_layer_with_a_picture() {
        use craftstudiopaint_engine::adjust::Correction;
        let mut e = Editor::new(Document::new(64, 64, 72));
        assert!(!e.can_apply_mask());
        assert!(e.add_mask() && e.can_apply_mask() && e.apply_mask());
        // a correction layer comes with a mask, a folder may have one
        assert!(e.add_correction_layer(Correction::Reverse) && e.document().layer(e.layer()).unwrap().mask.is_some());
        assert!(!e.can_apply_mask() && !e.apply_mask());
        e.add_folder();
        assert!(e.add_mask() && !e.can_apply_mask() && !e.apply_mask());
    }

    #[test]
    fn a_layer_converts_in_one_step_and_not_at_all_when_it_cant() {
        use craftstudiopaint_engine::document::LayerBlend;
        use craftstudiopaint_engine::subtool::{AntiAliasing, BlendMode};
        let blend = LayerBlend::Mode(BlendMode::Normal);
        let convert = |e: &mut Editor, kind: usize, keep: bool| match kind {
            0 => e.convert_layer("C", craftstudiopaint_engine::fills::Expression::Colour, blend, keep),
            1 => e.convert_layer_to_vector("C", blend, keep, &Default::default(), AntiAliasing::None, true),
            _ => e.convert_layer_to_image("C", blend, keep),
        };
        for kind in 0..3 {
            for keep in [false, true] {
                let mut e = Editor::new(Document::new(200, 100, 72));
                e.add_text_layer("Words");
                e.flush();
                let (before, steps) = (e.document().clone(), e.history_done());
                assert!(convert(&mut e, kind, keep), "{kind} {keep}");
                assert_eq!(e.history_done(), steps + 1, "{kind} {keep}");
                assert!(e.undo());
                assert_eq!(e.document().layers, before.layers, "{kind} {keep}: one Undo brings the text back");
            }
        }
        // nothing on it to make a picture of: no copy, no step
        let mut e = Editor::new(Document::new(64, 64, 72));
        assert!(!convert(&mut e, 2, true));
        assert_eq!((e.document().layers.len(), e.can_undo()), (1, false));
    }

    #[test]
    fn new_folders_pass_through_when_the_preference_asks() {
        use craftstudiopaint_engine::document::LayerBlend;
        let mut e = Editor::new(Document::new(64, 64, 72));
        let blend = |e: &Editor, id| e.document().layer(id).map(|l| l.blend);
        // off (the default): Normal, as measured
        let plain = e.add_folder();
        assert_ne!(blend(&e, plain), Some(LayerBlend::Through));
        e.set_prefs(crate::prefs::Prefs { folders_through: true, ..e.prefs().clone() });
        let through = e.add_folder();
        assert_eq!(blend(&e, through), Some(LayerBlend::Through));
        // one step: undone, the folder goes
        assert!(e.undo());
        assert!(e.document().layer(through).is_none());
        // a folder made round the chosen layers too
        let one = e.add_layer();
        e.select_layer(one);
        assert!(e.group_selected());
        assert_eq!(blend(&e, e.layer()), Some(LayerBlend::Through));
        assert_eq!(e.document().layer(e.layer()).map(|l| l.is_folder()), Some(true));
    }

    #[test]
    fn convert_to_lines_and_tones_chooses_the_new_folder_and_undoes_in_one_step() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let layer = e.layer();
        let s = craftstudiopaint_engine::linetone::LineTone::default();
        assert!(e.convert_to_lines_and_tones(&s));
        let folder = e.layer();
        assert_ne!(folder, layer);
        assert_eq!(e.document().layer(folder).map(|l| l.children.len()), Some(5));
        assert_eq!(e.document().layer(layer).map(|l| l.visible), Some(false));
        assert!(e.undo());
        assert!(e.document().layer(folder).is_none());
        assert_eq!(e.document().layer(layer).map(|l| l.visible), Some(true));
        // a folder isn't converted
        assert!(e.convert_to_lines_and_tones(&s));
        assert!(!e.convert_to_lines_and_tones(&s));
    }
}
