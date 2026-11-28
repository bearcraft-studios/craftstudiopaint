//! A document: one canvas of a size and resolution, its paper, and its raster layers bottom to top.
//!
//! A copy is cheap (the layers' pictures share their tiles), which is how undo keeps its steps.

use crate::colour::Rgba;
use crate::raster::Raster;

/// The canvas's size limits, pixels each way.
pub const MIN_SIDE: u32 = 1;
pub const MAX_SIDE: u32 = 30_000;

/// A new document's canvas: pixels and pixels per inch.
pub const DEFAULT_SIZE: (u32, u32) = (2894, 4093);
pub const DEFAULT_DPI: u32 = 350;

/// A layer's id, unique within its document.
pub type LayerId = u64;

/// A layer of pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct RasterLayer {
    pub id: LayerId,
    pub name: String,
    pub visible: bool,
    /// 0..1.
    pub opacity: f32,
    pub pixels: Raster,
}

/// The paper under the layers: a plain colour, shown or hidden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub colour: Rgba,
    pub visible: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub paper: Paper,
    /// Bottom to top.
    pub layers: Vec<RasterLayer>,
    next_id: LayerId,
}

impl Document {
    /// A new document of `width` × `height` pixels (kept within the limits): white paper and one
    /// clear layer, "Layer 1".
    pub fn new(width: u32, height: u32, dpi: u32) -> Document {
        let (width, height) = (width.clamp(MIN_SIDE, MAX_SIDE), height.clamp(MIN_SIDE, MAX_SIDE));
        let mut d = Document {
            width,
            height,
            dpi: dpi.max(1),
            paper: Paper { colour: Rgba::WHITE, visible: true },
            layers: Vec::new(),
            next_id: 1,
        };
        d.add_layer();
        d
    }

    /// Adds a clear layer at the top, named "Layer <n>" with the next free number; returns its id.
    pub fn add_layer(&mut self) -> LayerId {
        let id = self.next_id;
        self.next_id += 1;
        let n = (1..).find(|n| !self.layers.iter().any(|l| l.name == format!("Layer {n}"))).unwrap_or(1);
        self.layers.push(RasterLayer {
            id,
            name: format!("Layer {n}"),
            visible: true,
            opacity: 1.0,
            pixels: Raster::new(self.width, self.height),
        });
        id
    }

    pub fn layer(&self, id: LayerId) -> Option<&RasterLayer> {
        self.layers.iter().find(|l| l.id == id)
    }

    pub fn layer_mut(&mut self, id: LayerId) -> Option<&mut RasterLayer> {
        self.layers.iter_mut().find(|l| l.id == id)
    }

    /// The canvas's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_document_has_white_paper_and_one_clear_layer() {
        let d = Document::new(DEFAULT_SIZE.0, DEFAULT_SIZE.1, DEFAULT_DPI);
        assert_eq!((d.width, d.height, d.dpi), (2894, 4093, 350));
        assert_eq!(d.paper, Paper { colour: Rgba::WHITE, visible: true });
        assert_eq!(d.layers.len(), 1);
        let l = &d.layers[0];
        assert_eq!((l.name.as_str(), l.visible, l.opacity), ("Layer 1", true, 1.0));
        assert!(l.pixels.is_clear() && l.pixels.width() == 2894);
    }

    #[test]
    fn layers_take_the_next_free_number_and_sizes_their_limits() {
        let mut d = Document::new(0, 99_999, 0);
        assert_eq!((d.width, d.height, d.dpi), (MIN_SIDE, MAX_SIDE, 1));
        let two = d.add_layer();
        assert_eq!(d.layer(two).unwrap().name, "Layer 2");
        d.layers.remove(0);
        let again = d.add_layer();
        assert_eq!(d.layer(again).unwrap().name, "Layer 1");
        assert!(d.layer_mut(999).is_none());
    }
}
