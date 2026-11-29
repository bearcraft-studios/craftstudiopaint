//! A document: one canvas of a size and resolution, its paper, and its layers bottom to top, some
//! of them folders holding more layers.
//!
//! A layer has a blending mode (a folder may also pass through), an opacity, and flags: hidden,
//! clipped to the layer under it, locked, its transparent pixels locked, a reference layer, a draft
//! layer. It may have a mask. A copy is cheap (the pictures share their tiles), which is how undo
//! keeps its steps.

use crate::colour::Rgba;
use crate::raster::Raster;
use crate::subtool::BlendMode;

/// The canvas's size limits, pixels each way.
pub const MIN_SIDE: u32 = 1;
pub const MAX_SIDE: u32 = 30_000;

/// A new document's canvas: pixels and pixels per inch.
pub const DEFAULT_SIZE: (u32, u32) = (2894, 4093);
pub const DEFAULT_DPI: u32 = 350;

/// How deep folders may nest.
pub const MAX_DEPTH: usize = 32;

/// A layer's id, unique within its document.
pub type LayerId = u64;

/// The blending modes a layer can take, as the layer palette lists them (measured).
pub const LAYER_MODES: [BlendMode; 28] = [
    BlendMode::Normal,
    BlendMode::Darken,
    BlendMode::Multiply,
    BlendMode::ColorBurn,
    BlendMode::LinearBurn,
    BlendMode::Subtract,
    BlendMode::Lighten,
    BlendMode::Screen,
    BlendMode::ColorDodge,
    BlendMode::GlowDodge,
    BlendMode::Add,
    BlendMode::AddGlow,
    BlendMode::Overlay,
    BlendMode::SoftLight,
    BlendMode::HardLight,
    BlendMode::Difference,
    BlendMode::VividLight,
    BlendMode::LinearLight,
    BlendMode::PinLight,
    BlendMode::HardMix,
    BlendMode::Exclusion,
    BlendMode::DarkerColor,
    BlendMode::LighterColor,
    BlendMode::Divide,
    BlendMode::Hue,
    BlendMode::Saturation,
    BlendMode::Color,
    BlendMode::Brightness,
];

/// What a layer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayerKind {
    Raster,
    Folder,
}

/// How a layer goes onto what is under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayerBlend {
    /// A folder's layers go straight onto what is under the folder, as if it weren't there.
    Through,
    Mode(BlendMode),
}

impl LayerBlend {
    /// The stored number (through is 30).
    pub fn code(self) -> i32 {
        match self {
            LayerBlend::Through => 30,
            LayerBlend::Mode(m) => m.code(),
        }
    }

    pub fn from_code(c: i32) -> LayerBlend {
        if c == 30 { LayerBlend::Through } else { LayerBlend::Mode(BlendMode::from_code(c)) }
    }

    pub fn name(self) -> &'static str {
        match self {
            LayerBlend::Through => "Through",
            LayerBlend::Mode(m) => m.name(),
        }
    }
}

/// A layer mask: what it hides, as the coverage of a picture (clear hides nothing), and whether
/// it is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub hidden: Raster,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    pub kind: LayerKind,
    pub visible: bool,
    /// 0..1.
    pub opacity: f32,
    pub blend: LayerBlend,
    /// Shown only where the layer under it (the first not clipped) has paint.
    pub clip: bool,
    /// Can't be changed.
    pub locked: bool,
    /// Painting keeps each pixel's opacity: nothing goes on where it is clear.
    pub lock_alpha: bool,
    /// The layer the fill and selection tools may look at instead of the one being edited.
    pub reference: bool,
    /// Left out of exports and of what the tools look at.
    pub draft: bool,
    /// A folder shows its layers in the layer palette.
    pub open: bool,
    /// A raster layer's picture (a folder's stays clear).
    pub pixels: Raster,
    pub mask: Option<Mask>,
    /// A folder's layers, bottom to top.
    pub children: Vec<Layer>,
}

impl Layer {
    fn new(id: LayerId, name: String, kind: LayerKind, width: u32, height: u32) -> Layer {
        Layer {
            id,
            name,
            kind,
            visible: true,
            opacity: 1.0,
            blend: if kind == LayerKind::Folder { LayerBlend::Through } else { LayerBlend::Mode(BlendMode::Normal) },
            clip: false,
            locked: false,
            lock_alpha: false,
            reference: false,
            draft: false,
            open: true,
            pixels: Raster::new(width, height),
            mask: None,
            children: Vec::new(),
        }
    }

    pub fn is_folder(&self) -> bool {
        self.kind == LayerKind::Folder
    }

    /// Whether strokes can go onto this layer (or its mask): a visible, unlocked raster layer.
    pub fn paintable(&self) -> bool {
        self.kind == LayerKind::Raster && self.visible && !self.locked
    }
}

/// The paper under the layers: a plain colour, shown or hidden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub colour: Rgba,
    pub visible: bool,
}

/// Where a layer sits: its folder (none: the top level) and its place among its neighbours,
/// counted from the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub parent: Option<LayerId>,
    pub index: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub paper: Paper,
    /// Bottom to top.
    pub layers: Vec<Layer>,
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

    /// The canvas's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// A new layer of `kind`, not yet placed, named with the next free number ("Layer n",
    /// "Folder n").
    fn make(&mut self, kind: LayerKind) -> Layer {
        let id = self.next_id;
        self.next_id += 1;
        let prefix = if kind == LayerKind::Folder { "Folder" } else { "Layer" };
        let mut names = Vec::new();
        visit(&self.layers, 0, &mut |_, l| names.push(l.name.clone()));
        let n = (1..).find(|n| !names.contains(&format!("{prefix} {n}"))).unwrap_or(1);
        Layer::new(id, format!("{prefix} {n}"), kind, self.width, self.height)
    }

    /// Adds a clear raster layer at the very top; returns its id.
    pub fn add_layer(&mut self) -> LayerId {
        let layer = self.make(LayerKind::Raster);
        let id = layer.id;
        self.layers.push(layer);
        id
    }

    /// Adds a new layer of `kind` just above `above` (in its folder; at the top when there is no
    /// such layer); returns its id.
    pub fn add_above(&mut self, above: Option<LayerId>, kind: LayerKind) -> LayerId {
        let layer = self.make(kind);
        let id = layer.id;
        // never deeper than the folders may nest
        let place = above.and_then(|a| self.place(a)).filter(|p| self.depth_of(p.parent) < MAX_DEPTH);
        match place.and_then(|p| self.list_mut(p.parent).map(|list| (p, list))) {
            Some((p, list)) => {
                let at = (p.index + 1).min(list.len());
                list.insert(at, layer);
            }
            None => self.layers.push(layer),
        }
        id
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        find(&self.layers, id)
    }

    pub fn layer_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        find_mut(&mut self.layers, id)
    }

    /// Where layer `id` sits.
    pub fn place(&self, id: LayerId) -> Option<Place> {
        fn go(list: &[Layer], parent: Option<LayerId>, id: LayerId) -> Option<Place> {
            for (index, l) in list.iter().enumerate() {
                if l.id == id {
                    return Some(Place { parent, index });
                }
                if let Some(p) = go(&l.children, Some(l.id), id) {
                    return Some(p);
                }
            }
            None
        }
        go(&self.layers, None, id)
    }

    /// How many folders hold the folder `parent` (0 for the top level).
    fn depth_of(&self, parent: Option<LayerId>) -> usize {
        let mut depth = 0;
        let mut at = parent;
        while let Some(id) = at {
            depth += 1;
            at = self.place(id).and_then(|p| p.parent);
            if depth > MAX_DEPTH {
                break;
            }
        }
        depth
    }

    /// The list of layers in folder `parent` (none: the top level).
    fn list_mut(&mut self, parent: Option<LayerId>) -> Option<&mut Vec<Layer>> {
        match parent {
            None => Some(&mut self.layers),
            Some(id) => self.layer_mut(id).filter(|l| l.is_folder()).map(|l| &mut l.children),
        }
    }

    /// Every layer, top first as the layer palette lists them, with how deep in folders each is;
    /// a closed folder's layers are left out.
    pub fn listed(&self) -> Vec<(usize, &Layer)> {
        fn go<'a>(list: &'a [Layer], depth: usize, out: &mut Vec<(usize, &'a Layer)>) {
            for l in list.iter().rev() {
                out.push((depth, l));
                if l.is_folder() && l.open {
                    go(&l.children, depth + 1, out);
                }
            }
        }
        let mut out = Vec::new();
        go(&self.layers, 0, &mut out);
        out
    }

    /// Every layer, bottom first, folders before their layers.
    pub fn all(&self) -> Vec<&Layer> {
        let mut out = Vec::new();
        visit(&self.layers, 0, &mut |_, l| out.push(l));
        out
    }

    /// How many raster layers there are.
    pub fn raster_count(&self) -> usize {
        self.all().iter().filter(|l| l.kind == LayerKind::Raster).count()
    }

    /// Takes layer `id` (and, a folder, its layers) out; returns it. The last raster layer stays.
    pub fn remove(&mut self, id: LayerId) -> Option<Layer> {
        let place = self.place(id)?;
        let rasters_in = {
            let l = self.layer(id)?;
            let mut n = usize::from(l.kind == LayerKind::Raster);
            visit(&l.children, 0, &mut |_, c| n += usize::from(c.kind == LayerKind::Raster));
            n
        };
        if rasters_in >= self.raster_count() {
            return None;
        }
        let list = self.list_mut(place.parent)?;
        (place.index < list.len()).then(|| list.remove(place.index))
    }

    /// Moves layer `id` one place up (`up`) or down among its neighbours: into an open folder it
    /// meets (at that folder's bottom or top), and out of its own folder past the folder's end.
    pub fn shift(&mut self, id: LayerId, up: bool) -> bool {
        let Some(place) = self.place(id) else { return false };
        let len = self.list_mut(place.parent).map_or(0, |l| l.len());
        let at_end = if up { place.index + 1 >= len } else { place.index == 0 };
        if at_end {
            // out of its folder, just above or below the folder
            let Some(folder) = place.parent else { return false };
            let Some(fplace) = self.place(folder) else { return false };
            let Some(layer) =
                self.list_mut(place.parent).filter(|l| place.index < l.len()).map(|l| l.remove(place.index))
            else {
                return false;
            };
            return match self.list_mut(fplace.parent) {
                Some(list) => {
                    let at = if up { fplace.index + 1 } else { fplace.index };
                    list.insert(at.min(list.len()), layer);
                    true
                }
                None => false,
            };
        }
        let other = if up { place.index + 1 } else { place.index - 1 };
        let moving_is_folder = self.layer(id).is_some_and(|l| l.is_folder());
        let folder_depth_ok = |d: &Document, folder: LayerId| !moving_is_folder || d.depth_of(Some(folder)) < MAX_DEPTH;
        let neighbour_folder = self
            .list_mut(place.parent)
            .and_then(|l| l.get(other))
            .filter(|n| n.is_folder() && n.open)
            .map(|n| n.id)
            .filter(|f| folder_depth_ok(self, *f));
        match neighbour_folder {
            Some(folder) => {
                let Some(layer) = self.list_mut(place.parent).map(|l| l.remove(place.index)) else { return false };
                let Some(children) = self.list_mut(Some(folder)) else { return false };
                if up {
                    children.insert(0, layer);
                } else {
                    children.push(layer);
                }
                true
            }
            None => {
                if let Some(list) = self.list_mut(place.parent) {
                    list.swap(place.index, other);
                }
                true
            }
        }
    }
}

/// `f` on every layer of `list` (bottom first, folders before their layers) with its depth.
fn visit<'a>(list: &'a [Layer], depth: usize, f: &mut dyn FnMut(usize, &'a Layer)) {
    for l in list {
        f(depth, l);
        visit(&l.children, depth + 1, f);
    }
}

fn find(list: &[Layer], id: LayerId) -> Option<&Layer> {
    for l in list {
        if l.id == id {
            return Some(l);
        }
        if let Some(found) = find(&l.children, id) {
            return Some(found);
        }
    }
    None
}

fn find_mut(list: &mut [Layer], id: LayerId) -> Option<&mut Layer> {
    for l in list {
        if l.id == id {
            return Some(l);
        }
        if let Some(found) = find_mut(&mut l.children, id) {
            return Some(found);
        }
    }
    None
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
        assert_eq!(l.blend, LayerBlend::Mode(BlendMode::Normal));
        assert!(!l.clip && !l.locked && !l.lock_alpha && !l.reference && !l.draft && l.mask.is_none());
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

    #[test]
    fn folders_hold_layers_and_layers_move_in_and_out() {
        let mut d = Document::new(64, 64, 72);
        let one = d.layers[0].id;
        let folder = d.add_above(Some(one), LayerKind::Folder);
        let f = d.layer(folder).unwrap();
        assert_eq!((f.name.as_str(), f.blend, f.is_folder()), ("Folder 1", LayerBlend::Through, true));
        // a layer added above the folder, then moved down into it
        let two = d.add_above(Some(folder), LayerKind::Raster);
        assert_eq!(d.place(two), Some(Place { parent: None, index: 2 }));
        assert!(d.shift(two, false));
        assert_eq!(d.place(two), Some(Place { parent: Some(folder), index: 0 }));
        // a new layer above a layer in the folder goes into the folder
        let three = d.add_above(Some(two), LayerKind::Raster);
        assert_eq!(d.place(three), Some(Place { parent: Some(folder), index: 1 }));
        // listed top first, the folder's layers under it, deeper
        let listed: Vec<(usize, &str)> = d.listed().into_iter().map(|(depth, l)| (depth, l.name.as_str())).collect();
        assert_eq!(listed, vec![(0, "Folder 1"), (1, "Layer 3"), (1, "Layer 2"), (0, "Layer 1")]);
        // a closed folder hides its layers from the list
        d.layer_mut(folder).unwrap().open = false;
        assert_eq!(d.listed().len(), 2);
        d.layer_mut(folder).unwrap().open = true;
        // up past the folder's top: out, just above it
        assert!(d.shift(three, true));
        assert_eq!(d.place(three), Some(Place { parent: None, index: 2 }));
        // down past the bottom of the list: nothing
        assert!(!d.shift(one, false));
        // removing the folder takes its layer; the last raster layer always stays
        assert_eq!(d.remove(folder).map(|l| l.children.len()), Some(1));
        assert!(d.remove(three).is_some());
        assert!(d.remove(one).is_none());
        assert_eq!(d.raster_count(), 1);
    }

    #[test]
    fn blends_keep_their_stored_numbers() {
        assert_eq!(LayerBlend::from_code(30), LayerBlend::Through);
        for m in LAYER_MODES {
            assert_eq!(LayerBlend::from_code(LayerBlend::Mode(m).code()), LayerBlend::Mode(m));
        }
        assert_eq!(LayerBlend::Mode(BlendMode::Divide).code(), 36);
        assert_eq!(LAYER_MODES.len(), 28);
    }
}
