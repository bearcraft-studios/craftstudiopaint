//! Colour corrections on the chosen layers (each by itself) and filters on the one chosen layer: worked
//! on them as they were when they began and shown at once (the dialogs' preview), kept as one undo step named after them, or put
//! back.

use craftstudiopaint_engine::adjust::{Correction, histogram};
use craftstudiopaint_engine::blocks::Watch;
use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::filters::Filter;
use craftstudiopaint_engine::geom::{IRect, Vec2};
use craftstudiopaint_engine::raster::Raster;

use super::acting::Act;
use super::previewing::{Base, Seen, Worker};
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

    /// Whether it goes to all the layers chosen (a colour correction does; GUESS: a filter works on the one
    /// chosen layer).
    pub fn several(&self) -> bool {
        matches!(self, Change::Correction(_))
    }
}

/// A change being set in its dialog: the editor before it, the layers it is worked on.
pub(crate) struct Preview {
    before: Snapshot,
    /// The correction layer being set, else the chosen one.
    layer: LayerId,
    /// The layers it is worked on (none for a correction layer's: nothing is worked out for it).
    on: Vec<Worked>,
    /// A new correction layer is being set (the layer it was made above chosen before it).
    correction_layer: Option<LayerId>,
    /// A correction layer's correction being changed (what it was).
    editing: Option<Correction>,
}

/// A layer a change is worked on: its picture before, and what works the changes out.
struct Worked {
    layer: LayerId,
    original: Raster,
    worker: Worker,
}

/// The step making a correction layer (measured: "New brightness/contrast layer", "New Gradient
/// map layer"; the others' names weren't seen and follow the first).
pub fn new_layer_step(c: &Correction) -> String {
    match c {
        Correction::GradientMap(_) => "New Gradient map layer".to_owned(),
        _ => format!("New {} layer", c.name().to_lowercase()),
    }
}

/// The step changing a correction layer's settings (measured: "Edit Brightness/Contrast layer").
pub fn edit_layer_step(c: &Correction) -> String {
    format!("Edit {} layer", c.name())
}

impl Editor {
    /// Whether filters can be used: the chosen layer is a raster layer that can
    /// be changed (its picture, not its mask).
    pub fn can_adjust(&self) -> bool {
        !self.on_mask && self.document.layer(self.layer).is_some_and(|l| l.kind == LayerKind::Raster && !l.fixed())
    }

    /// Begins a change set in a dialog: the layer as it is now is what it works from. False when
    /// none can be made.
    pub fn adjust_begin(&mut self) -> bool {
        self.adjust_begin_as(false)
    }

    /// [`Editor::adjust_begin`], on all the layers chosen when `several` ([`Change::several`]).
    pub fn adjust_begin_as(&mut self, several: bool) -> bool {
        if self.adjust_on(several).is_empty() {
            return false;
        }
        self.end_work();
        let one = |id: LayerId| {
            let base = self.adjust_base(id)?;
            Some(Worked { layer: id, original: base.pixels.clone(), worker: Worker::new(base) })
        };
        let on: Vec<Worked> = self.adjust_on(several).into_iter().filter_map(one).collect();
        self.preview =
            Some(Preview { before: self.snapshot(), layer: self.layer, on, correction_layer: None, editing: None });
        true
    }

    /// Begins changing correction layer `id`'s settings in its dialog (a double press on its
    /// picture: measured); its correction as it is.
    pub fn correction_edit_begin(&mut self, id: LayerId) -> Option<Correction> {
        let c = self.document.layer(id).filter(|l| l.kind == LayerKind::Correction && !l.locked)?.correction.clone()?;
        self.end_work();
        if id != self.layer {
            self.select_layer(id);
        }
        let before = self.snapshot();
        self.preview =
            Some(Preview { before, layer: id, on: Vec::new(), correction_layer: Some(id), editing: Some(c.clone()) });
        Some(c)
    }

    /// Begins a new correction layer set in its dialog: the layer made above the chosen one (in
    /// its folder) and chosen, working `correction` on what is under it (measured).
    pub fn correction_layer_begin(&mut self, correction: Correction) -> bool {
        self.end_work();
        let before = self.snapshot();
        let was = self.layer;
        let id = self.document.add_correction(Some(was), correction);
        self.layer = id;
        // (the chosen layer's mask being worked on, or the paper chosen, doesn't stand in its way)
        self.on_mask = false;
        self.preview = Some(Preview { before, layer: id, on: Vec::new(), correction_layer: Some(was), editing: None });
        self.changed();
        true
    }

    /// A correction layer made at once (one with no dialog): one undo step.
    pub fn add_correction_layer(&mut self, correction: Correction) -> bool {
        let name = new_layer_step(&correction);
        if !self.correction_layer_begin(correction) {
            return false;
        }
        let Some(p) = self.preview.take() else { return false };
        self.history.record(p.before, name);
        self.edits += 1;
        self.changed();
        true
    }

    /// The layers a change being set shows its work on, and their pictures before (none for a correction
    /// layer's: its picture isn't touched).
    pub(super) fn adjusted(&self) -> impl Iterator<Item = (LayerId, &Raster)> {
        self.preview.iter().flat_map(|p| &p.on).map(|w| (w.layer, &w.original))
    }

    /// Whether a change is being set.
    pub fn adjusting(&self) -> bool {
        self.preview.is_some()
    }

    /// The layers' levels as they were when the change began (all of them together), for the level
    /// correction.
    pub fn adjust_histogram(&self) -> Option<[[u32; 256]; 4]> {
        let p = self.preview.as_ref()?;
        let mut all = [[0u32; 256]; 4];
        for h in p.on.iter().map(|w| histogram(&w.original)) {
            for (a, b) in all.iter_mut().flatten().zip(h.iter().flatten()) {
                *a = a.saturating_add(*b);
            }
        }
        Some(all)
    }

    /// The layers a change is worked on: the chosen one, or all those chosen when `several`.
    fn adjust_on(&self, several: bool) -> Vec<LayerId> {
        if several {
            self.acted_on(Act::Correct).into_iter().map(|t| t.layer).collect()
        } else {
            self.can_adjust().then_some(self.layer).into_iter().collect()
        }
    }

    /// Layer `id` as changes are worked on it.
    fn adjust_base(&self, id: LayerId) -> Option<Base> {
        let l = self.document.layer(id)?;
        let selection = self.selection.as_ref().map(|s| s.selection.clone());
        Some(Base { pixels: l.pixels.clone(), selection, locked: l.lock_alpha })
    }

    /// The part of the canvas on the screen, and how many of its pixels go across one of the screen's.
    pub(super) fn adjust_seen(&self) -> Seen {
        let (w, h) = self.canvas_size();
        let whole = IRect::new(0, 0, w as i32, h as i32);
        let vp = self.viewport;
        let shrink = 1.0 / self.zoom().max(1e-3);
        let shrink = if shrink.is_finite() { shrink.clamp(1.0, 64.0) as u32 } else { 1 };
        let Some(m) = self.to_screen().inverse() else { return Seen { area: whole, shrink } };
        let corners = [(0.0, 0.0), (vp.width, 0.0), (0.0, vp.height), (vp.width, vp.height)]
            .map(|(x, y)| m.apply(Vec2::new(x, y)));
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in corners {
            (x0, y0, x1, y1) = (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y));
        }
        // (a number too big for a whole one is the biggest there is)
        let area = IRect::new(x0.floor() as i32, y0.floor() as i32, x1.ceil() as i32, y1.ceil() as i32);
        Seen { area: area.intersect(whole), shrink }
    }

    /// Whether changes to the chosen layers are worked out at once, on a canvas this small.
    pub fn adjusts_at_once(&self) -> bool {
        self.adjust_base(self.layer).is_none_or(|b| b.at_once())
    }

    /// Shows `change` worked on the layer as it was (or the layer as it was, with none). On a big canvas
    /// it is worked out meanwhile and shows with [`Editor::adjust_follow`]: the newest change asked for
    /// alone, what is on the screen first.
    pub fn adjust_show(&mut self, change: Option<&Change>) {
        let seen = self.adjust_seen();
        let Some(p) = &mut self.preview else { return };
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
        let ask = |w: &mut Worked| match change {
            Some(c) => w.worker.ask(c, seen),
            None => {
                w.worker.rest();
                Some(w.original.clone())
            }
        };
        let pixels = p.on.iter_mut().filter_map(|w| Some((w.layer, ask(w)?))).collect();
        self.adjust_put(pixels);
    }

    /// `pixels` shown as the layers being changed.
    fn adjust_put(&mut self, pixels: Vec<(LayerId, Raster)>) {
        for (id, pixels) in pixels {
            if let Some(l) = self.document.layer_mut(id) {
                l.pixels = pixels;
                self.changed();
            }
        }
    }

    /// Shows what was worked out since the last call; whether anything was.
    pub fn adjust_follow(&mut self) -> bool {
        if !self.adjust_working() {
            return false;
        }
        let seen = self.adjust_seen();
        let on = self.preview.iter_mut().flat_map(|p| &mut p.on);
        let new: Vec<(LayerId, Raster)> = on.filter_map(|w| Some((w.layer, w.worker.follow(seen)?))).collect();
        let any = !new.is_empty();
        self.adjust_put(new);
        any
    }

    /// Whether a change is being worked out.
    pub fn adjust_working(&self) -> bool {
        self.preview.iter().flat_map(|p| &p.on).any(|w| w.worker.working())
    }

    /// How much of the change being worked out is done, 0..1.
    pub fn adjust_done(&self) -> f32 {
        let on = self.preview.iter().flat_map(|p| &p.on);
        let (n, done) = on.fold((0.0, 0.0), |(n, done), w| (n + 1.0, done + w.worker.done()));
        if n > 0.0 { done / n } else { 1.0 }
    }

    /// Whether `change` can be kept without waiting for it.
    pub fn adjust_ready(&self, change: &Change) -> bool {
        self.preview.iter().flat_map(|p| &p.on).all(|w| w.worker.made(change).is_some())
    }

    /// Keeps `change` (waiting for it when it isn't worked out yet): one undo step named after it
    /// (nothing when the layers are as they were).
    pub fn adjust_keep(&mut self, change: &Change) {
        let seen = self.adjust_seen();
        let on = self.preview.iter_mut().flat_map(|p| &mut p.on);
        let whole = on.filter_map(|w| Some((w.layer, w.worker.wait(change, seen)?))).collect();
        self.adjust_put(whole);
        let Some(p) = self.preview.take() else { return };
        if p.correction_layer.is_some() {
            if let (Some(l), Change::Correction(c)) = (self.document.layer_mut(p.layer), change) {
                l.correction = Some(c.clone());
            }
            let name = match (&p.editing, change) {
                (Some(was), Change::Correction(c)) if was == c => return,
                (Some(_), Change::Correction(c)) => edit_layer_step(c),
                (None, Change::Correction(c)) => new_layer_step(c),
                _ => change.name().to_owned(),
            };
            self.history.record(p.before, name);
            self.edits += 1;
            self.changed();
            return;
        }
        let same = |w: &Worked| self.document.layer(w.layer).is_none_or(|l| l.pixels == w.original);
        if p.on.iter().all(same) {
            return;
        }
        self.history.record(p.before, change.name().to_owned());
        self.edits += 1;
        self.changed();
    }

    /// Puts the layers back as they were.
    pub fn adjust_cancel(&mut self) {
        let Some(p) = self.preview.take() else { return };
        if let Some(c) = p.editing {
            // a correction layer being changed: its settings back
            if let Some(l) = self.document.layer_mut(p.layer) {
                l.correction = Some(c);
            }
            self.changed();
            return;
        }
        if let Some(was) = p.correction_layer {
            // the new correction layer goes again
            self.document.remove(p.layer);
            self.layer = was;
            self.on_mask = p.before.on_mask;
            self.changed();
            return;
        }
        for w in p.on {
            if let Some(l) = self.document.layer_mut(w.layer) {
                l.pixels = w.original;
            }
        }
        self.changed();
    }

    /// Works `change` on the chosen layer (a correction on all those chosen) at once (the corrections and
    /// filters with no dialog): one undo step; false when nothing changed or it can't be used.
    pub fn apply_change(&mut self, change: &Change) -> bool {
        if self.adjust_on(change.several()).is_empty() {
            return false;
        }
        self.name_step(change.name());
        self.edit_document(None, |e| {
            let mut changed = false;
            for id in e.adjust_on(change.several()) {
                let Some(base) = e.adjust_base(id) else { continue };
                let Some(after) = base.worked(change, None, &Watch::default()) else { continue };
                if after != base.pixels
                    && let Some(l) = e.document.layer_mut(id)
                {
                    l.pixels = after;
                    changed = true;
                }
            }
            changed
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    #[test]
    fn filters_keep_the_opacity_of_a_layer_with_locked_transparency() {
        let mut e = Editor::new(Document::new(32, 32, 72));
        let id = e.layer();
        for x in 8..24 {
            for y in 0..32 {
                e.document.layer_mut(id).unwrap().pixels.set_pixel(x, y, [0, 0, 128, 128]);
            }
        }
        assert!(e.toggle_layer_flag(crate::editor::LayerFlag::LockAlpha));
        // Perlin clouds fill the layer opaque unless its transparency is locked
        let clouds = Change::Filter(Filter::Perlin {
            scale: 8.0,
            amplitude: 1.0,
            attenuation: 0.4,
            repeat: 4.0,
            offset: (0.0, 0.0),
        });
        assert!(e.apply_change(&clouds));
        let px = |e: &Editor, x, y| e.document().layer(id).unwrap().pixels.pixel(x, y);
        assert_eq!(px(&e, 2, 5), [0; 4]);
        assert_eq!(px(&e, 12, 5)[3], 128);
        assert!(px(&e, 12, 5)[0] == px(&e, 12, 5)[1] && px(&e, 12, 5)[0] <= 128);
        // a blur keeps the band's edges as opaque as they were
        assert!(e.apply_change(&Change::Filter(Filter::Gaussian { strength: 20.0 })));
        assert_eq!((px(&e, 7, 5)[3], px(&e, 8, 5)[3], px(&e, 23, 5)[3], px(&e, 24, 5)[3]), (0, 128, 128, 0));
        // a distortion's pixel left clear turns white at the opacity it had: (8, 0) lies 34480
        // steps out, past the lens's reach of 1.5 × 21845 (where (8, 1), at 32767, reads itself)
        use craftstudiopaint_engine::distort::Distortion;
        let lens = Distortion::FishEye { distortion: 100.0, area: Default::default() };
        assert!(e.apply_change(&Change::Filter(Filter::Distort(lens))));
        assert_eq!(px(&e, 8, 0), [128; 4]);
    }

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

    #[test]
    fn a_correction_layer_is_made_with_a_mask_or_the_paper_chosen() {
        let fifty = Correction::BrightnessContrast { brightness: 50.0, contrast: 0.0 };
        for paper in [false, true] {
            let mut e = Editor::new(Document::new(64, 64, 72));
            if paper {
                assert!(e.select_paper());
            } else {
                assert!(e.add_mask() && e.on_mask());
            }
            // called off: as it was
            assert!(e.correction_layer_begin(fifty.clone()), "paper {paper}");
            e.adjust_cancel();
            assert_eq!((e.document().layers.len(), e.on_mask()), (1, !paper));
            assert!(e.correction_layer_begin(fifty.clone()));
            e.adjust_keep(&Change::Correction(fifty.clone()));
            assert_eq!(e.document().layers.len(), 2);
            assert_eq!(e.document().layer(e.layer()).map(|l| l.kind), Some(LayerKind::Correction));
        }
    }

    #[test]
    fn a_correction_layer_is_changed_after_it_was_made() {
        let mut e = Editor::new(Document::new(64, 64, 72));
        assert!(e.fill_layer(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x808080)));
        let fifty = Correction::BrightnessContrast { brightness: 50.0, contrast: 0.0 };
        assert!(e.correction_layer_begin(fifty.clone()));
        let id = e.layer();
        e.adjust_keep(&Change::Correction(fifty.clone()));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("New brightness/contrast layer"));
        let pixel = |e: &Editor| craftstudiopaint_engine::compose::pixel(e.document(), 5, 5);
        assert!((pixel(&e)[0] - 178.0 / 255.0).abs() < 1.5 / 255.0);
        // opened again with its settings (measured), changed to 20 and kept: one "Edit" step
        e.select_layer(e.document().layers[0].id);
        assert_eq!(e.correction_edit_begin(id), Some(fifty.clone()));
        assert_eq!(e.layer(), id);
        let twenty = Change::Correction(Correction::BrightnessContrast { brightness: 20.0, contrast: 0.0 });
        e.adjust_show(Some(&twenty));
        e.adjust_keep(&twenty);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Edit Brightness/Contrast layer"));
        assert!((pixel(&e)[0] - 148.0 / 255.0).abs() < 1.5 / 255.0);
        // called off: the settings as they were, no step
        let steps = e.history_done();
        assert!(e.correction_edit_begin(id).is_some());
        e.adjust_show(Some(&Change::Correction(Correction::Reverse)));
        e.adjust_cancel();
        assert_eq!(e.document().layer(id).and_then(|l| l.correction.clone()), twenty_correction());
        assert_eq!(e.history_done(), steps);
        // undo takes the change back
        assert!(e.undo());
        assert_eq!(e.document().layer(id).and_then(|l| l.correction.clone()), Some(fifty));
        // a gradient map layer: named as measured
        let map = Correction::GradientMap(craftstudiopaint_engine::gradmap::GradientMap::default());
        assert!(e.correction_layer_begin(map.clone()));
        e.adjust_keep(&Change::Correction(map));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("New Gradient map layer"));
        assert!(e.document().layer(e.layer()).is_some_and(|l| l.name == "Gradient map 1"));
    }

    fn twenty_correction() -> Option<Correction> {
        Some(Correction::BrightnessContrast { brightness: 20.0, contrast: 0.0 })
    }
}
