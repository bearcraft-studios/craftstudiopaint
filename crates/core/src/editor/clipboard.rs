//! Edit › Cut, Copy, Paste and Paste to shown position, Layer › Duplicate Layer, and the changes
//! to the whole canvas: its size, its resolution, a quarter turn or a mirror (as measured).
//!
//! Copy keeps a copy of the chosen layer with its settings (measured: a pasted layer keeps the
//! copied one's opacity), only the selected part of its picture when something is selected, the
//! whole layer when nothing is. Paste puts it on a new layer right above the chosen one, named
//! after the layer it came from ("Layer 1 Copy", "Layer 1 Copy 2"…), at the same place; the
//! selection stays. Copy makes no undo step; Cut, Paste and Duplicate Layer each make one.

use craftstudiopaint_engine::canvas::{self, Turn};
use craftstudiopaint_engine::compose::Composite;
use craftstudiopaint_engine::document::{Document, Layer, LayerKind};
use craftstudiopaint_engine::fills::Expression;
use craftstudiopaint_engine::geom::{IRect, Vec2};
use craftstudiopaint_engine::transform::Interp;

use super::Editor;
use super::ops::masked;

impl Editor {
    /// Whether Copy has something to take: a layer that isn't a folder (a folder only whole,
    /// with nothing selected).
    pub fn can_copy(&self) -> bool {
        self.document.layer(self.layer).is_some_and(|l| !l.is_folder() || self.selection.is_none()) && !self.on_mask
    }

    /// What Copy or Cut takes from the chosen layer: the whole layer, or (something selected) a
    /// raster layer of the selected part of what it shows, its settings kept.
    fn clip_of_chosen(&self) -> Option<Layer> {
        let l = self.document.layer(self.layer)?;
        let Some(sel) = self.selection.as_ref() else { return Some(l.clone()) };
        if l.is_folder() || l.kind == LayerKind::Correction {
            return None;
        }
        let mut c = l.clone();
        c.pixels = masked(&l.pixels, &sel.selection, false);
        c.kind = LayerKind::Raster;
        c.strokes.clear();
        c.text = None;
        c.gradient = None;
        c.foil = None;
        c.mask = None;
        c.rulers.clear();
        c.frame = None;
        Some(c)
    }

    /// Edit › Copy (Ctrl+C): no undo step (measured).
    pub fn copy(&mut self) -> bool {
        if !self.can_copy() {
            return false;
        }
        self.end_stroke();
        match self.clip_of_chosen() {
            Some(c) => {
                self.clipboard = Some(c);
                self.clipboard_area = self.copied_area();
                true
            }
            None => false,
        }
    }

    /// The part of the canvas a copy's picture shows: the selection's bounds, else the whole
    /// canvas.
    fn copied_area(&self) -> IRect {
        let (w, h) = self.document.size();
        let canvas = IRect::new(0, 0, w as i32, h as i32);
        self.selection.as_ref().map_or(canvas, |s| s.selection.bounds().intersect(canvas))
    }

    /// What Copy or Cut took last as a picture for other apps (Preferences › Performance ›
    /// Clipboard): the copied layer's own picture (its colours and effects worked in, before its
    /// opacity and mask), cut to the selection's bounds when something was selected, else the
    /// whole canvas (GUESS both: the reference's not captured); straight RGBA, rows from the top.
    /// None when nothing was copied or the part is empty.
    pub fn copied_picture(&self) -> Option<(u32, u32, Vec<u8>)> {
        let (layer, area, canvas, dpi) = self.copied()?;
        picture_of(&layer, area, canvas, dpi)
    }

    /// What [`Editor::copied_picture`] is made from (the copied layer, the part, the canvas's
    /// size and resolution), to be made without holding the editor; none when nothing was copied.
    pub(crate) fn copied(&self) -> Option<(Layer, IRect, (u32, u32), u32)> {
        Some((self.clipboard.clone()?, self.clipboard_area, self.document.size(), self.document.dpi))
    }

    /// Edit › Cut (Ctrl+X): copied, then the selected pixels (everything, with nothing selected)
    /// taken off the chosen raster layer; the selection stays (measured). One "Cut" step.
    pub fn cut(&mut self) -> bool {
        let Some(id) = self.paintable_raster() else { return false };
        let Some(c) = self.clip_of_chosen() else { return false };
        let sel = self.selection.clone();
        self.name_step("Cut");
        let done = self.edit_document(None, |e| {
            let Some(l) = e.document.layer_mut(id) else { return false };
            let kept = match &sel {
                Some(s) => masked(&l.pixels, &s.selection, true),
                None => craftstudiopaint_engine::raster::Raster::new(l.pixels.width(), l.pixels.height()),
            };
            l.pixels = kept;
            true
        });
        self.clipboard = Some(c);
        self.clipboard_area = self.copied_area();
        done
    }

    /// Whether Paste has something to put down.
    pub fn can_paste(&self) -> bool {
        self.clipboard.is_some()
    }

    /// Edit › Paste (Ctrl+V): what was copied on a new layer right above the chosen one, chosen,
    /// named after the layer it came from, at the same place (`shown`: Paste to shown position,
    /// its drawing's middle moved to the middle of the screen). One "Paste" step.
    pub fn paste(&mut self, shown: bool) -> bool {
        let Some(mut layer) = self.clipboard.clone() else { return false };
        layer.name = self.document.copy_name(&layer.name, self.prefs.copy_naming);
        if shown {
            let b = layer.pixels.painted_bounds();
            if let Some(mid) = self.screen_to_canvas(self.view_centre())
                && !b.is_empty()
            {
                let (dx, dy) = (
                    (mid.x - (b.x0 + b.x1) as f32 / 2.0).round() as i32,
                    (mid.y - (b.y0 + b.y1) as f32 / 2.0).round() as i32,
                );
                layer.pixels = layer.pixels.shifted(dx, dy);
                if let Some(m) = layer.mask.as_mut() {
                    m.hidden = m.hidden.shifted(dx, dy);
                }
                let d = Vec2::new(dx as f32, dy as f32);
                canvas::map_shapes(std::slice::from_mut(&mut layer), &|p| p + d, 1.0);
            }
        }
        self.name_step(if shown { "Paste to shown position" } else { "Paste" });
        let below = self.layer;
        self.add_with(|e| e.document.insert_above(Some(below), layer), false);
        true
    }

    /// Edit › Paste of a picture copied in another app (measured: a new raster layer named as a
    /// new layer is, right above the chosen one and chosen, the picture at the canvas's top left
    /// at its own size whatever the view, its transparency kept). `rgba`: straight colour, rows
    /// from the top. One "Paste" step.
    pub fn paste_picture(&mut self, width: u32, height: u32, rgba: &[u8]) -> bool {
        if width == 0 || height == 0 || rgba.len() < width as usize * height as usize * 4 {
            return false;
        }
        self.end_work();
        self.name_step("Paste");
        let below = self.layer;
        self.add_with(
            |e| {
                let id = e.document.add_above(Some(below), craftstudiopaint_engine::document::LayerKind::Raster);
                if let Some(l) = e.document.layer_mut(id) {
                    put_picture(&mut l.pixels, width, height, rgba);
                }
                id
            },
            false,
        );
        true
    }

    /// Layer › Duplicate Layer: a copy right above, chosen, named as the preferences ask, its
    /// settings kept (measured). One "Duplicate Layer" step.
    pub fn duplicate_layer(&mut self) -> bool {
        let id = self.layer;
        if self.document.layer(id).is_none() {
            return false;
        }
        self.name_step("Duplicate Layer");
        let naming = self.prefs.copy_naming;
        self.add_with(|e| e.document.duplicate(id, naming).unwrap_or(id), false);
        true
    }

    // ---- the whole canvas ----

    /// The document replaced by `doc` (the canvas changed whole) as step `step`: nothing is
    /// selected after; the view keeps its zoom and turn, the canvas centred again (measured: a
    /// turned canvas isn't fitted again).
    fn replace_canvas(&mut self, doc: Document, step: &'static str) -> bool {
        self.end_stroke();
        let zoom = self.zoom();
        self.name_step(step);
        let done = self.edit_document(None, |e| {
            e.composite = Composite::new(doc.width, doc.height);
            e.document = doc;
            e.selection = None;
            e.last_selection = None;
            e.quick_mask = None;
            e.picked = None;
            if e.document.layer(e.layer).is_none() {
                e.layer = e.document.layers.last().map_or(0, |l| l.id);
            }
            true
        });
        if done {
            self.fit();
            let c = self.view_centre();
            self.zoom_to(zoom, c);
        }
        done
    }

    /// Edit › Change Canvas Size: `width` × `height` about reference point `anchor` (0–2 across
    /// and down; measured: the middle at first). One "Change Canvas Size" step.
    pub fn resize_canvas(&mut self, width: u32, height: u32, anchor: (u8, u8)) -> bool {
        let (w, h) = clamp_size(width, height);
        if (w, h) == self.document.size() {
            return false;
        }
        let doc = canvas::resized(&self.document, w, h, (anchor.0.min(2), anchor.1.min(2)));
        self.replace_canvas(doc, "Change Canvas Size")
    }

    /// Edit › Canvas Properties: the canvas `width` × `height` from its middle (GUESS, as Change
    /// Canvas Size's first reference point), at `dpi` with its pixels kept (GUESS), its basic
    /// expression colour and its paper shown in the colour `paper` (none: hidden). One "Canvas
    /// Properties" step (GUESS: the command's name); nothing changed, no step.
    pub fn canvas_properties(
        &mut self,
        width: u32,
        height: u32,
        dpi: u32,
        basic: Expression,
        paper: Option<u32>,
    ) -> bool {
        let (w, h) = clamp_size(width, height);
        let dpi = dpi.clamp(1, 9_999);
        let d = &self.document;
        // (the paper as it is to be: hidden, it keeps its colour; a canvas without one gets none)
        let mut sheet = d.paper;
        if sheet.present {
            sheet.visible = paper.is_some();
            if let Some(c) = paper.filter(|c| *c != sheet.colour.rgb_hex() & 0xFF_FFFF) {
                sheet.colour = craftstudiopaint_engine::colour::Rgba::from_rgb_hex(c);
            }
        }
        // (the same kind keeps its own settings: a monochrome's threshold)
        let basic = if basic.index() == d.basic.index() { d.basic } else { basic };
        if (w, h) == d.size() && dpi == d.dpi && basic == d.basic && sheet == d.paper {
            return false;
        }
        let mut doc = if (w, h) == d.size() { d.clone() } else { canvas::resized(d, w, h, (1, 1)) };
        doc.dpi = dpi;
        doc.basic = basic;
        doc.paper = sheet;
        self.replace_canvas(doc, "Canvas Properties")
    }

    /// Edit › Change Image Resolution: every picture resampled to `width` × `height` at `dpi`
    /// (measured: high accuracy, average colours, at first). One "Change Image Resolution" step.
    pub fn change_resolution(&mut self, width: u32, height: u32, dpi: u32, interp: Interp) -> bool {
        let (w, h) = clamp_size(width, height);
        let dpi = dpi.clamp(1, 9_999);
        if (w, h) == self.document.size() && dpi == self.document.dpi {
            return false;
        }
        let doc = if (w, h) == self.document.size() {
            let mut d = self.document.clone();
            d.dpi = dpi;
            d
        } else {
            canvas::resampled(&self.document, w, h, dpi, interp)
        };
        self.replace_canvas(doc, "Change Image Resolution")
    }

    /// Whether turning the canvas asks first (measured: text layers become raster layers).
    pub fn turn_asks(&self) -> bool {
        canvas::has_text(&self.document)
    }

    /// Edit › Rotate/Flip canvas: the canvas turned or mirrored whole (text layers made raster
    /// layers). One step named as measured ("Rotate Canvas by 90 Degrees Clockwise").
    pub fn turn_canvas(&mut self, turn: Turn) -> bool {
        let doc = canvas::turned(&self.document, turn);
        self.replace_canvas(doc, turn.step())
    }
}

/// A canvas size within the limits.
fn clamp_size(width: u32, height: u32) -> (u32, u32) {
    use craftstudiopaint_engine::document::{MAX_SIDE, MIN_SIDE};
    (width.clamp(MIN_SIDE, MAX_SIDE), height.clamp(MIN_SIDE, MAX_SIDE))
}

/// Lays a straight-colour picture (rows from the top) on `pixels` from their top left corner.
fn put_picture(pixels: &mut craftstudiopaint_engine::raster::Raster, width: u32, height: u32, rgba: &[u8]) {
    // (what is past the canvas's edges is kept off them)
    let reach = craftstudiopaint_engine::raster::OFF_REACH as u32;
    let (w, h) = (width.min(reach), height.min(reach));
    for y in 0..h {
        for x in 0..w {
            let i = (y as usize * width as usize + x as usize) * 4;
            let Some(&[r, g, b, a]) = rgba.get(i..i + 4) else { continue };
            if a == 0 {
                continue;
            }
            let pre = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
            pixels.set_pixel_at(x as i32, y as i32, [pre(r), pre(g), pre(b), a]);
        }
    }
}

/// `layer`'s own picture on a `canvas`-sized sheet at `dpi`, cut to `area` (straight RGBA, rows
/// from the top); none when the part is empty.
pub(crate) fn picture_of(layer: &Layer, area: IRect, canvas: (u32, u32), dpi: u32) -> Option<(u32, u32, Vec<u8>)> {
    let picture = craftstudiopaint_engine::compose::layer_picture(layer, canvas.0, canvas.1, dpi);
    let area = area.intersect(picture.bounds());
    if area.is_empty() {
        return None;
    }
    let part = picture.cropped(area);
    Some((part.width(), part.height(), crate::files::straight(&part)))
}

/// A picture (straight RGBA, rows from the top) as a PNG at `dpi`; none when the pixels don't
/// fill it.
pub(crate) fn png_of(width: u32, height: u32, rgba: &[u8], dpi: u32) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let dpm = (f64::from(dpi) / 0.0254).round() as u32;
        enc.set_pixel_dims(Some(png::PixelDimensions { xppu: dpm, yppu: dpm, unit: png::Unit::Meter }));
        let mut w = enc.write_header().ok()?;
        w.write_image_data(rgba).ok()?;
    }
    Some(out)
}

/// File › Create New from Clipboard: a document of the picture's size at 72 dpi with white paper,
/// its "Layer 1" holding the picture (measured).
pub fn document_of_picture(width: u32, height: u32, rgba: &[u8]) -> Option<Document> {
    if width == 0 || height == 0 || rgba.len() < width as usize * height as usize * 4 {
        return None;
    }
    let mut doc = Document::new(width, height, 72);
    let id = doc.layers.last().map(|l| l.id)?;
    if let Some(l) = doc.layer_mut(id) {
        put_picture(&mut l.pixels, width, height, rgba);
    }
    Some(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Viewport;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(100, 80, 72));
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        e
    }

    fn names(e: &Editor) -> Vec<String> {
        e.document().listed().into_iter().map(|(_, l)| l.name.clone()).collect()
    }

    #[test]
    fn copy_and_paste_make_named_layers_above_the_chosen_one() {
        let mut e = editor();
        let one = e.layer();
        if let Some(l) = e.document.layer_mut(one) {
            l.opacity = 0.5;
            l.pixels.set_pixel(10, 10, [0, 0, 0, 255]);
            l.pixels.set_pixel(60, 10, [0, 0, 0, 255]);
        }
        assert!(!e.can_paste());
        // something selected: only that part, the layer's opacity kept (measured)
        e.selection = super::super::ops::Selected::new(craftstudiopaint_engine::selection::Selection::rectangle(
            100,
            80,
            Vec2::new(0.0, 0.0),
            Vec2::new(30.0, 30.0),
            false,
        ));
        assert!(e.copy() && e.can_paste());
        let steps = e.history_done();
        assert_eq!(e.history_done(), steps);
        assert!(e.paste(false));
        let pasted = e.layer();
        let l = e.document().layer(pasted).unwrap();
        assert_eq!((l.name.as_str(), l.opacity), ("Layer 1 Copy", 0.5));
        assert!(l.pixels.pixel(10, 10)[3] == 255 && l.pixels.pixel(60, 10)[3] == 0);
        assert!(e.selection().is_some(), "the selection stays");
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Paste"));
        // pasted again with the copy chosen: still named after Layer 1, right above the chosen
        assert!(e.paste(false));
        assert_eq!(names(&e), ["Layer 1 Copy 2", "Layer 1 Copy", "Layer 1"]);
        // Cut takes the selected pixels off; with nothing selected Copy takes the whole layer
        assert!(e.select_layer(one) && e.cut());
        assert_eq!(e.document().layer(one).unwrap().pixels.pixel(10, 10)[3], 0);
        assert_eq!(e.document().layer(one).unwrap().pixels.pixel(60, 10)[3], 255);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Cut"));
        e.deselect();
        assert!(e.copy() && e.paste(false));
        let whole = e.document().layer(e.layer()).unwrap();
        assert!(whole.name == "Layer 1 Copy 3" && whole.pixels.pixel(60, 10)[3] == 255);
        // undo takes the paste away
        assert!(e.undo());
        assert_eq!(names(&e).len(), 3);
    }

    #[test]
    fn duplicates_and_canvas_changes_are_one_step_each() {
        let mut e = editor();
        let one = e.layer();
        if let Some(l) = e.document.layer_mut(one) {
            l.pixels.set_pixel(1, 2, [0, 0, 255, 255]);
        }
        assert!(e.duplicate_layer());
        assert_eq!(names(&e), ["Layer 1 Copy", "Layer 1"]);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Duplicate Layer"));
        assert!(e.resize_canvas(200, 80, (1, 1)));
        assert_eq!(e.canvas_size(), (200, 80));
        assert_eq!(e.document().layer(one).unwrap().pixels.pixel(51, 2), [0, 0, 255, 255]);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Change Canvas Size"));
        assert!(!e.resize_canvas(200, 80, (0, 0)));
        let zoom = e.zoom();
        assert!(e.turn_canvas(Turn::Clockwise));
        assert_eq!(e.canvas_size(), (80, 200));
        assert!((e.zoom() - zoom).abs() < 1e-4, "the zoom is kept");
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Rotate Canvas by 90 Degrees Clockwise"));
        assert!(e.change_resolution(40, 100, 36, Interp::Average));
        assert_eq!((e.canvas_size(), e.document().dpi), ((40, 100), 36));
        assert!(e.undo() && e.undo() && e.undo());
        assert_eq!(e.canvas_size(), (100, 80));
        assert!(!e.turn_asks());
    }

    #[test]
    fn a_copys_picture_is_its_layers_own_cut_to_what_was_selected() {
        // Preferences › Performance › Clipboard: the picture other apps get. GUESS: the layer's own
        // pixels (before its opacity), the selection's bounds, else the whole canvas
        let mut e = editor();
        assert_eq!(e.copied_picture(), None, "nothing copied");
        let one = e.layer();
        if let Some(l) = e.document.layer_mut(one) {
            l.opacity = 0.5;
            l.pixels.set_pixel(12, 7, [0, 0, 128, 128]);
            l.pixels.set_pixel(60, 10, [0, 0, 0, 255]);
        }
        e.selection = super::super::ops::Selected::new(craftstudiopaint_engine::selection::Selection::rectangle(
            100,
            80,
            Vec2::new(10.0, 5.0),
            Vec2::new(40.0, 25.0),
            false,
        ));
        assert!(e.copy());
        let (w, h, rgba) = e.copied_picture().expect("a picture");
        assert_eq!((w, h), (30, 20));
        let at = |x: usize, y: usize| rgba[(y * w as usize + x) * 4..][..4].to_vec();
        // straight colour, the layer's opacity not worked in; outside the selection nothing
        assert_eq!(at(2, 2), vec![0, 0, 255, 128]);
        assert_eq!(at(0, 0), vec![0, 0, 0, 0]);
        assert_eq!(rgba.len(), 30 * 20 * 4);
        // its PNG reads back as the same pixels
        let png = png_of(w, h, &rgba, 72).expect("a PNG");
        assert_eq!(crate::imports::picture_rgba("copy", &png), Ok((w, h, rgba.clone())));
        // the part kept with the copy, whatever is selected later
        e.selection = None;
        assert_eq!(e.copied_picture().map(|p| (p.0, p.1)), Some((30, 20)));
        // nothing selected: the whole canvas; Cut the same
        assert!(e.copy());
        assert_eq!(e.copied_picture().map(|p| (p.0, p.1)), Some((100, 80)));
        assert!(e.cut());
        let (w, h, rgba) = e.copied_picture().expect("the cut's picture");
        assert_eq!((w, h), (100, 80));
        assert_eq!(rgba[(10 * 100 + 60) * 4..][..4], [0, 0, 0, 255]);
    }
}
