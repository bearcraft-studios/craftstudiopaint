//! Materials put on the canvas from the material palettes: a picture as an image material layer
//! where it was let go (measured: centred on that point, the layer named as the material), a tone as
//! a tone layer over the whole canvas.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::LayerKind;
use craftstudiopaint_engine::fills::Tone;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::image_layer::ImageMaterial;
use craftstudiopaint_engine::raster::Raster;

use super::Editor;

/// A material's name as a layer's: no control characters, at most 256 characters (ours).
fn layer_name(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(256).collect()
}

impl Editor {
    /// Picture material `picture` called `name` placed as a new image material layer right above the
    /// chosen one, chosen, its middle at canvas point `centre` (tiled over the whole canvas with
    /// `tiling`). One "Paste Material" step. False for an empty picture.
    pub fn place_picture(&mut self, name: &str, picture: Raster, centre: Vec2, tiling: bool) -> bool {
        self.put_picture(name, picture, centre, tiling, 1.0, "Paste Material")
    }

    /// Picture `picture` of a file or photo called `name` brought in as a new image material layer right
    /// above the chosen one, chosen, in the middle of the canvas: as it is, or shrunk to fit inside when it
    /// is larger (GUESS), or `tiling` over the whole canvas at its own size. One "Import Image" step.
    pub fn import_picture(&mut self, name: &str, picture: Raster, tiling: bool) -> bool {
        let (w, h) = self.canvas_size();
        let (w, h) = (w as f32, h as f32);
        let fit = (w / picture.width().max(1) as f32).min(h / picture.height().max(1) as f32).min(1.0);
        let scale = if tiling { 1.0 } else { fit };
        self.put_picture(name, picture, Vec2::new(w / 2.0, h / 2.0), tiling, scale, "Import Image")
    }

    /// `picture` as a new image material layer, its middle at `centre`, drawn at `scale` (1: as it is).
    fn put_picture(
        &mut self,
        name: &str,
        picture: Raster,
        centre: Vec2,
        tiling: bool,
        scale: f32,
        step: &'static str,
    ) -> bool {
        if picture.width() == 0 || picture.height() == 0 || !(centre.x.is_finite() && centre.y.is_finite()) {
            return false;
        }
        self.end_work();
        let name = layer_name(name);
        let x = centre.x - picture.width() as f32 / 2.0;
        let y = centre.y - picture.height() as f32 / 2.0;
        let mut material = ImageMaterial::new(picture, x, y);
        material.tiling = tiling;
        (material.scale_x, material.scale_y) = (scale * 100.0, scale * 100.0);
        self.name_step(step);
        self.add_with(
            |e| {
                let id = e.document.add_above(Some(e.layer), LayerKind::Image);
                if let Some(l) = e.document.layer_mut(id) {
                    l.material = Some(material);
                    if !name.trim().is_empty() {
                        l.name = name;
                    }
                }
                e.document.redraw(id);
                id
            },
            false,
        );
        true
    }

    /// Tone material `tone` at `density` (0..1) called `name` placed as a new tone layer right above
    /// the chosen one (a fill of the density's grey with the tone on and a mask, as a new tone layer
    /// is), chosen with its mask to paint on. One "Paste Material" step.
    pub fn place_tone(&mut self, name: &str, tone: Tone, density: f32) -> bool {
        if !density.is_finite() {
            return false;
        }
        self.end_work();
        let name = layer_name(name);
        let grey = 1.0 - density.clamp(0.0, 1.0);
        self.name_step("Paste Material");
        self.add_with(
            |e| {
                let id = e.document.add_fill(Some(e.layer), Rgba::new(grey, grey, grey, 1.0));
                if let Some(l) = e.document.layer_mut(id) {
                    l.tone = Some(tone);
                    if !name.trim().is_empty() {
                        l.name = name;
                    }
                }
                e.document.redraw(id);
                id
            },
            true,
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_placed_centred_where_it_was_let_go() {
        let mut e = Editor::new(craftstudiopaint_engine::document::Document::new(400, 300, 72));
        let mut pic = Raster::new(40, 20);
        pic.set_pixel(0, 0, [255, 0, 0, 255]);
        assert!(e.place_picture("Star", pic, Vec2::new(100.0, 80.0), false));
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!((l.kind, l.name.as_str()), (LayerKind::Image, "Star"));
        let m = l.material.as_ref().unwrap();
        assert_eq!((m.centre.x, m.centre.y, m.tiling), (100.0, 80.0, false));
        assert!(e.can_undo());
        assert!(!e.place_picture("Nowhere", Raster::new(4, 4), Vec2::new(f32::NAN, 0.0), false));
    }

    #[test]
    fn a_tone_is_a_tone_layer_of_its_density() {
        let mut e = Editor::new(craftstudiopaint_engine::document::Document::new(400, 300, 72));
        let tone = Tone { frequency: 42.5, ..Tone::default() };
        assert!(e.place_tone("Dot 42.5 lpi 30 %", tone, 0.3));
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!(l.kind, LayerKind::Fill);
        assert_eq!(l.tone.map(|t| t.frequency), Some(42.5));
        assert!((l.fill.r - 0.7).abs() < 1e-6 && l.mask.is_some());
    }
}
