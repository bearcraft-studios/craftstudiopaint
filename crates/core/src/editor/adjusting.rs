//! Colour corrections and filters on the chosen layer: worked on the layer as it was when they
//! began and shown at once (the dialogs' preview), kept as one undo step named after them, or put
//! back.

use craftstudiopaint_engine::adjust::{Correction, histogram};
use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::filters::Filter;
use craftstudiopaint_engine::raster::Raster;

use super::{Editor, Snapshot};

/// A change to a layer's pixels: a colour correction or a filter.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Correction(Correction),
    Filter(Filter),
}

impl Change {
    pub fn name(&self) -> &'static str {
        match self {
            Change::Correction(c) => c.name(),
            Change::Filter(f) => f.name(),
        }
    }
}

/// A change being set in its dialog: the editor before it, the layer and its picture then.
pub(crate) struct Preview {
    before: Snapshot,
    layer: LayerId,
    original: Raster,
    /// A new correction layer is being set (the layer it was made above chosen before it).
    correction_layer: Option<LayerId>,
}

impl Editor {
    /// Whether corrections and filters can be used: the chosen layer is a raster layer that can
    /// be changed (its picture, not its mask).
    pub fn can_adjust(&self) -> bool {
        !self.on_mask && self.document.layer(self.layer).is_some_and(|l| l.kind == LayerKind::Raster && !l.locked)
    }

    /// Begins a change set in a dialog: the layer as it is now is what it works from. False when
    /// none can be made.
    pub fn adjust_begin(&mut self) -> bool {
        if !self.can_adjust() {
            return false;
        }
        self.end_stroke();
        let Some(original) = self.document.layer(self.layer).map(|l| l.pixels.clone()) else { return false };
        self.preview = Some(Preview { before: self.snapshot(), layer: self.layer, original, correction_layer: None });
        true
    }

    /// Begins a new correction layer set in its dialog: the layer made above the chosen one (in
    /// its folder) and chosen, working `correction` on what is under it (measured).
    pub fn correction_layer_begin(&mut self, correction: Correction) -> bool {
        if self.on_mask || self.document.layer(self.layer).is_none() {
            return false;
        }
        self.end_stroke();
        let before = self.snapshot();
        let was = self.layer;
        let id = self.document.add_correction(Some(was), correction);
        self.layer = id;
        let original = Raster::new(1, 1);
        self.preview = Some(Preview { before, layer: id, original, correction_layer: Some(was) });
        self.changed();
        true
    }

    /// A correction layer made at once (one with no dialog): one undo step.
    pub fn add_correction_layer(&mut self, correction: Correction) -> bool {
        let name = correction.name();
        if !self.correction_layer_begin(correction) {
            return false;
        }
        let Some(p) = self.preview.take() else { return false };
        self.history.record(p.before, name.to_owned());
        self.edits += 1;
        self.changed();
        true
    }

    /// Whether a change is being set.
    pub fn adjusting(&self) -> bool {
        self.preview.is_some()
    }

    /// The layer's levels as it was when the change began, for the level correction.
    pub fn adjust_histogram(&self) -> Option<[[u32; 256]; 4]> {
        self.preview.as_ref().map(|p| histogram(&p.original))
    }

    /// Shows `change` worked on the layer as it was (or the layer as it was, with none).
    pub fn adjust_show(&mut self, change: Option<&Change>) {
        let Some(p) = &self.preview else { return };
        if p.correction_layer.is_some() {
            // a correction layer: its correction (none while Preview is off)
            let id = p.layer;
            if let Some(l) = self.document.layer_mut(id) {
                l.correction = match change {
                    Some(Change::Correction(c)) => Some(c.clone()),
                    _ => None,
                };
            }
            self.changed();
            return;
        }
        let pixels = match change {
            Some(c) => self.worked(c, &p.original),
            None => p.original.clone(),
        };
        let id = p.layer;
        if let Some(l) = self.document.layer_mut(id) {
            l.pixels = pixels;
        }
        self.changed();
    }

    /// Keeps what is shown: one undo step named after `change` (nothing when the layer is as it
    /// was).
    pub fn adjust_keep(&mut self, change: &Change) {
        let Some(p) = self.preview.take() else { return };
        if p.correction_layer.is_some() {
            if let (Some(l), Change::Correction(c)) = (self.document.layer_mut(p.layer), change) {
                l.correction = Some(c.clone());
            }
            self.history.record(p.before, change.name().to_owned());
            self.edits += 1;
            self.changed();
            return;
        }
        let same = self.document.layer(p.layer).is_some_and(|l| l.pixels == p.original);
        if same {
            return;
        }
        self.history.record(p.before, change.name().to_owned());
        self.edits += 1;
        self.changed();
    }

    /// Puts the layer back as it was.
    pub fn adjust_cancel(&mut self) {
        let Some(p) = self.preview.take() else { return };
        if let Some(was) = p.correction_layer {
            // the new correction layer goes again
            self.document.remove(p.layer);
            self.layer = was;
            self.changed();
            return;
        }
        if let Some(l) = self.document.layer_mut(p.layer) {
            l.pixels = p.original;
        }
        self.changed();
    }

    /// Works `change` on the chosen layer at once (the corrections and filters with no dialog):
    /// one undo step; false when nothing changed or it can't be used.
    pub fn apply_change(&mut self, change: &Change) -> bool {
        if !self.can_adjust() {
            return false;
        }
        let id = self.layer;
        self.name_step(change.name());
        self.edit_document(None, |e| {
            let Some(before) = e.document.layer(id).map(|l| l.pixels.clone()) else { return false };
            let after = e.worked(change, &before);
            if after == before {
                return false;
            }
            if let Some(l) = e.document.layer_mut(id) {
                l.pixels = after;
            }
            true
        })
    }

    /// `change` worked on `pixels`, inside the selection when there is one.
    fn worked(&self, change: &Change, pixels: &Raster) -> Raster {
        let selection = self.selection.as_ref().map(|s| &s.selection);
        match change {
            Change::Correction(c) => c.apply(pixels, selection),
            Change::Filter(f) => f.apply(pixels, selection),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    #[test]
    fn a_change_shows_as_set_and_is_one_step_when_kept() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        let id = e.layer();
        assert!(e.fill_layer(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x808080)));
        let steps = e.history_done();
        assert!(e.adjust_begin());
        let bright = Change::Correction(Correction::BrightnessContrast { brightness: 50.0, contrast: 0.0 });
        e.adjust_show(Some(&bright));
        assert_eq!(e.document().layer(id).unwrap().pixels.pixel(5, 5), [178, 178, 178, 255]);
        // preview off shows the layer as it was
        e.adjust_show(None);
        assert_eq!(e.document().layer(id).unwrap().pixels.pixel(5, 5), [128, 128, 128, 255]);
        e.adjust_show(Some(&bright));
        e.adjust_keep(&bright);
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Brightness/Contrast"));
        assert!(e.undo());
        assert_eq!(e.document().layer(id).unwrap().pixels.pixel(5, 5), [128, 128, 128, 255]);
        // called off: back as it was, no step
        assert!(e.adjust_begin());
        e.adjust_show(Some(&Change::Correction(Correction::Reverse)));
        e.adjust_cancel();
        assert_eq!(e.document().layer(id).unwrap().pixels.pixel(5, 5), [128, 128, 128, 255]);
        assert!(!e.adjusting());
        // at once, named after it
        assert!(
            e.apply_change(&Change::Filter(Filter::Blur)) || e.apply_change(&Change::Correction(Correction::Reverse))
        );
        assert_eq!(e.document().layer(id).unwrap().pixels.pixel(5, 5), [127, 127, 127, 255]);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Reverse Gradient"));
        // a folder can't be changed
        let f = e.add_folder();
        assert!(e.select_layer(f));
        assert!(!e.can_adjust() && !e.adjust_begin());
    }
}
