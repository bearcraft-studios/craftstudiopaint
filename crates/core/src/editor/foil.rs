//! Foil layers: made from the selection, and their colour and finish changed later. (What one is and
//! how it looks as metal is `craftstudiopaint_engine::foil`'s.)

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::{Layer, LayerId};
use craftstudiopaint_engine::foil::{Finish, Stamp, hidden_outside};

use super::Editor;

/// What the foil command is about.
#[derive(Clone, Debug)]
pub enum FoilPlace {
    /// The foil layer already on top of everything: looked at or changed.
    Again(LayerId),
    /// A new one, from the selection.
    New,
    /// Neither: something has to be selected first.
    NothingSelected,
}

impl Editor {
    /// The foil layer that works: the topmost layer of all, when it is one.
    pub fn foil_layer(&self) -> Option<&Layer> {
        self.document.layers.last().filter(|l| l.is_foil())
    }

    /// What the foil command does now. (Read: with a foil layer on top the command opens it again,
    /// nothing selected. GUESS: with something selected too; not measured.)
    pub fn foil_place(&self) -> FoilPlace {
        match self.foil_layer() {
            Some(l) => FoilPlace::Again(l.id),
            None if self.selection.is_some() => FoilPlace::New,
            None => FoilPlace::NothingSelected,
        }
    }

    /// Where the foil is for layer `layer`, or for one about to be made from the selection.
    pub fn foil_stamp(&self, layer: Option<LayerId>) -> Option<Stamp> {
        match layer {
            Some(id) => self.document.layer(id).map(|_| Stamp::Layer(id)),
            None => self.selection.as_ref().map(|s| Stamp::Selection(s.selection.clone())),
        }
    }

    /// A new foil layer on top of everything, showing where the selection is, chosen with its mask to
    /// paint on: one undo step. None with nothing selected.
    pub fn add_foil_layer(&mut self, colour: Rgba, finish: Finish) -> Option<LayerId> {
        let (w, h) = self.canvas_size();
        let hidden = hidden_outside(&self.selection.as_ref()?.selection, w, h);
        self.name_step("New foil layer");
        Some(self.add_with(|e| e.document.add_foil(colour, finish, hidden), true))
    }

    /// Foil layer `id`'s colour and finish: one undo step. False when they are those already or it can't
    /// be changed.
    pub fn set_foil(&mut self, id: LayerId, colour: Rgba, finish: Finish) -> bool {
        let colour = colour.clamped().with_alpha(1.0);
        self.name_step("Foil layer");
        self.edit_document(None, |e| {
            let Some(l) = e.document.layer_mut(id).filter(|l| l.is_foil() && !l.fixed()) else { return false };
            // (a colour as fine as it was read stays when only its 8 bits a channel are set again)
            let recoloured = l.fill.rgb_hex() != colour.rgb_hex();
            if !recoloured && l.foil == Some(finish) {
                return false;
            }
            if recoloured {
                l.fill = colour;
            }
            l.foil = Some(finish);
            true
        })
    }
}

/// A drawing of our own (hills at night) with a moon, stars and a frame selected: for the pictures of
/// the foil window drawn to be looked at.
#[doc(hidden)]
impl Editor {
    pub fn foil_sample(&mut self) {
        let (w, h) = self.canvas_size();
        let (fw, fh) = (w as f32, h as f32);
        let unit = fw.min(fh);
        // a star of `n` points at (x, y), `r` across from its middle: how far inside a pixel is
        let star = |px: f32, py: f32, x: f32, y: f32, r: f32, n: f32| {
            let (dx, dy) = (px - x * fw, py - y * fh);
            let turn = dx.atan2(-dy) * n / std::f32::consts::TAU;
            let to = (turn - turn.round()).abs() * 2.0;
            r * unit * (1.0 - 0.58 * to) - dx.hypot(dy)
        };
        let stamped = |px: f32, py: f32| -> f32 {
            let moon = {
                let far = |x: f32, y: f32| (px - x * fw).hypot(py - y * fh);
                (0.2 * unit - far(0.34, 0.36)).min(far(0.40, 0.31) - 0.165 * unit)
            };
            let stars =
                [(0.62, 0.2, 0.075, 5.0), (0.78, 0.38, 0.05, 5.0), (0.56, 0.44, 0.035, 4.0), (0.86, 0.16, 0.03, 4.0)]
                    .into_iter()
                    .map(|(x, y, r, n)| star(px, py, x, y, r, n))
                    .fold(f32::MIN, f32::max);
            let side = px.min(py).min(fw - px).min(fh - py);
            let frame = (0.012 * unit) - (side - 0.045 * unit).abs();
            moon.max(stars).max(frame)
        };
        let hill = |x: f32, base: f32, tall: f32, waves: f32, from: f32| base - tall * (x * waves + from).sin();
        let picture = craftstudiopaint_engine::raster::Raster::by_tile(w, h, |tx, ty| {
            let side = craftstudiopaint_engine::raster::TILE;
            let mut px = vec![0u8; (side * side * 4) as usize].into_boxed_slice();
            for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (tx * side + i as u32 % side, ty * side + i as u32 / side);
                if x >= w || y >= h {
                    continue;
                }
                let (u, v) = (x as f32 / fw, y as f32 / fh);
                let sky = [26.0 + 90.0 * v, 34.0 + 50.0 * v, 88.0 + 60.0 * v];
                let c = if v > hill(u, 0.86, 0.05, 7.0, 2.0) {
                    [16.0, 34.0, 44.0]
                } else if v > hill(u, 0.74, 0.07, 5.0, 0.4) {
                    [34.0, 62.0, 76.0]
                } else {
                    sky
                };
                *p = [c[0] as u8, c[1] as u8, c[2] as u8, 255];
            }
            Some(px)
        });
        let cover = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| ((stamped(x as f32 + 0.5, y as f32 + 0.5) + 0.5).clamp(0.0, 1.0) * 255.0) as u8)
            .collect();
        let id = self.layer;
        self.edit_document(None, |e| e.document.layer_mut(id).map(|l| l.pixels = picture).is_some());
        self.selection =
            craftstudiopaint_engine::selection::Selection::from_cover(w, h, cover).and_then(super::Selected::new);
        self.changed();
    }
}
