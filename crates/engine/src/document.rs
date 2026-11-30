//! A document: one canvas of a size and resolution, its paper, and its layers bottom to top, some
//! of them folders holding more layers.
//!
//! A layer is a raster layer (painted pixels), a vector layer (strokes kept as paths, its pixels
//! drawn from them), a fill layer (one colour), a gradient layer, a text layer, or a folder. It has
//! a blending mode (a folder may also pass through), an opacity, and flags: hidden, clipped to the
//! layer under it, locked, its transparent pixels locked, a reference layer, a draft layer. It may
//! have a mask, a layer colour and a tone effect. A copy is cheap (the pictures share their tiles,
//! the vector strokes are shared), which is how undo keeps its steps.

use std::sync::Arc;

use crate::colour::Rgba;
use crate::fills::{Border, Expression, Gradient, LayerColour, TONE_DENSITY, Tone};
use crate::geom::IRect;
use crate::raster::Raster;
use crate::subtool::BlendMode;
use crate::text::TextBox;
use crate::vector::VectorStroke;

/// The canvas's size limits, pixels each way.
pub const MIN_SIDE: u32 = 1;
pub const MAX_SIDE: u32 = 30_000;

/// A new document's canvas: pixels and pixels per inch (measured: the new canvas dialog's and
/// the first canvas's 1600 × 1200 at 72 dpi).
pub const DEFAULT_SIZE: (u32, u32) = (1600, 1200);
pub const DEFAULT_DPI: u32 = 72;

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
    /// Strokes kept as paths; its pixels are drawn from them.
    Vector,
    /// One colour everywhere (its mask says where).
    Fill,
    Gradient,
    /// A block of text; its pixels are drawn from it.
    Text,
    /// A colour correction worked on everything under it (in its folder).
    Correction,
}

impl LayerKind {
    /// A short name of the kind, as the stand-in panel shows it.
    pub fn name(self) -> &'static str {
        match self {
            LayerKind::Raster => "raster",
            LayerKind::Folder => "folder",
            LayerKind::Vector => "vector",
            LayerKind::Fill => "fill",
            LayerKind::Gradient => "gradient",
            LayerKind::Correction => "correction",
            LayerKind::Text => "text",
        }
    }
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
    /// A raster layer's picture; a vector or text layer's drawn from its strokes or text (a
    /// folder's, a fill's and a gradient's stay clear).
    pub pixels: Raster,
    pub mask: Option<Mask>,
    /// A folder's layers, bottom to top.
    pub children: Vec<Layer>,
    /// Shows the layer in two colours by brightness (when on).
    pub colour: LayerColour,
    /// Turns the layer's darkness into screentone dots.
    pub tone: Option<Tone>,
    /// A band round the layer's drawn pixels.
    pub border: Border,
    /// How the layer's colours show (colour, grey, black and white).
    pub expression: Expression,
    /// A fill layer's colour.
    pub fill: Rgba,
    /// A gradient layer's gradient.
    pub gradient: Option<Gradient>,
    /// A vector layer's strokes, bottom to top.
    pub strokes: Vec<Arc<VectorStroke>>,
    /// A correction layer's correction.
    pub correction: Option<crate::adjust::Correction>,
    /// Its rulers (strokes on it follow them).
    pub rulers: Vec<crate::rulers::Ruler>,
    /// A text layer's text.
    pub text: Option<TextBox>,
}

impl Layer {
    fn new(id: LayerId, name: String, kind: LayerKind, width: u32, height: u32) -> Layer {
        Layer {
            id,
            name,
            kind,
            visible: true,
            opacity: 1.0,
            blend: LayerBlend::Mode(BlendMode::Normal),
            clip: false,
            locked: false,
            lock_alpha: false,
            reference: false,
            draft: false,
            open: true,
            pixels: Raster::new(width, height),
            mask: None,
            children: Vec::new(),
            colour: LayerColour::default(),
            tone: None,
            border: Border::default(),
            expression: Expression::default(),
            fill: Rgba::WHITE,
            gradient: None,
            strokes: Vec::new(),
            correction: None,
            rulers: Vec::new(),
            text: None,
        }
    }

    pub fn is_folder(&self) -> bool {
        self.kind == LayerKind::Folder
    }

    /// Whether strokes can go onto this layer: a visible, unlocked raster or vector layer.
    pub fn paintable(&self) -> bool {
        matches!(self.kind, LayerKind::Raster | LayerKind::Vector) && self.visible && !self.locked
    }

    /// Whether strokes can go onto this layer's mask: any visible, unlocked layer with one.
    pub fn mask_paintable(&self) -> bool {
        self.mask.is_some() && self.visible && !self.locked
    }

    /// Whether the layer shows something everywhere (a fill or a gradient), not only where it
    /// has pixels.
    pub fn covers_all(&self) -> bool {
        matches!(self.kind, LayerKind::Fill | LayerKind::Gradient)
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

    /// A document from its parts (a file read back): the next new layer's id after the highest
    /// there; sizes kept within the limits.
    pub fn from_parts(width: u32, height: u32, dpi: u32, paper: Paper, layers: Vec<Layer>) -> Document {
        let mut top = 0;
        visit(&layers, 0, &mut |_, l| top = top.max(l.id));
        Document {
            width: width.clamp(MIN_SIDE, MAX_SIDE),
            height: height.clamp(MIN_SIDE, MAX_SIDE),
            dpi: dpi.max(1),
            paper,
            layers,
            next_id: top + 1,
        }
    }

    /// A clear layer of `kind` named `name` with id `id`, the document's size, as a file reads
    /// one back (its other settings to be filled in).
    pub fn blank_layer(&self, id: LayerId, name: String, kind: LayerKind) -> Layer {
        Layer::new(id, name, kind, self.width, self.height)
    }

    /// The canvas cut to `rect` (its size kept within the limits): every layer's pictures and
    /// mask cut alike, and what is kept as shapes (vector strokes, gradients, text) moved with it.
    pub fn cropped(&self, rect: IRect) -> Document {
        fn cut(list: &[Layer], rect: IRect) -> Vec<Layer> {
            let (dx, dy) = (rect.x0 as f32, rect.y0 as f32);
            list.iter()
                .map(|l| {
                    let mut l = l.clone();
                    l.pixels = l.pixels.cropped(rect);
                    if let Some(m) = l.mask.as_mut() {
                        m.hidden = m.hidden.cropped(rect);
                    }
                    for s in &mut l.strokes {
                        let s = Arc::make_mut(s);
                        for p in &mut s.path {
                            p.x -= dx;
                            p.y -= dy;
                        }
                    }
                    if let Some(g) = l.gradient.as_mut() {
                        g.start = (g.start.0 - dx, g.start.1 - dy);
                        g.end = (g.end.0 - dx, g.end.1 - dy);
                    }
                    if let Some(t) = l.text.as_mut() {
                        t.x -= dx;
                        t.y -= dy;
                    }
                    l.children = cut(&l.children, rect);
                    l
                })
                .collect()
        }
        let (w, h) = (rect.width().max(1), rect.height().max(1));
        Document::from_parts(w, h, self.dpi, self.paper, cut(&self.layers, rect))
    }

    /// The canvas's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// A new layer of `kind`, not yet placed, named with the next free number ("Layer n" for
    /// raster and vector layers, "Folder n", "Fill n", "Gradient n"; measured).
    fn make(&mut self, kind: LayerKind) -> Layer {
        let id = self.next_id;
        self.next_id += 1;
        let prefix = match kind {
            LayerKind::Folder => "Folder",
            LayerKind::Fill => "Fill",
            LayerKind::Gradient => "Gradient",
            LayerKind::Correction => "Correction",
            LayerKind::Raster | LayerKind::Vector | LayerKind::Text => "Layer",
        };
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
        // never deeper than the folders may nest
        self.place_above(above, layer)
    }

    /// Puts `layer` just above `above` (as [`Document::add_above`] places a new one); its id.
    fn place_above(&mut self, above: Option<LayerId>, layer: Layer) -> LayerId {
        let id = layer.id;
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

    /// Adds a fill layer of `colour` above `above`, with a mask showing all of it (measured: a
    /// new fill layer comes with its mask).
    pub fn add_fill(&mut self, above: Option<LayerId>, colour: Rgba) -> LayerId {
        let mut l = self.make(LayerKind::Fill);
        l.fill = colour.clamped().with_alpha(1.0);
        l.mask = Some(Mask { hidden: Raster::new(self.width, self.height), enabled: true });
        self.place_above(above, l)
    }

    /// Adds a gradient layer from `main` to `sub` down the canvas above `above`, with a mask
    /// (measured).
    pub fn add_gradient(&mut self, above: Option<LayerId>, main: Rgba, sub: Rgba) -> LayerId {
        let mut l = self.make(LayerKind::Gradient);
        l.gradient = Some(Gradient::new_layer(main, sub, self.width, self.height));
        l.mask = Some(Mask { hidden: Raster::new(self.width, self.height), enabled: true });
        self.place_above(above, l)
    }

    /// Adds a tone layer above `above`: a fill layer of the tone's density (40 % grey) with the
    /// tone effect on, and a mask (measured: named as a fill layer).
    pub fn add_tone(&mut self, above: Option<LayerId>) -> LayerId {
        let grey = 1.0 - TONE_DENSITY;
        let id = self.add_fill(above, Rgba::new(grey, grey, grey, 1.0));
        if let Some(l) = self.layer_mut(id) {
            l.tone = Some(Tone::default());
        }
        id
    }

    /// Adds a correction layer working `correction` above `above`, named after it with the next
    /// free number, with a mask (measured: "Brightness/Contrast 1").
    pub fn add_correction(&mut self, above: Option<LayerId>, correction: crate::adjust::Correction) -> LayerId {
        let mut l = self.make(LayerKind::Correction);
        let mut names = Vec::new();
        visit(&self.layers, 0, &mut |_, x| names.push(x.name.clone()));
        let base = correction.name();
        let n = (1..).find(|n| !names.contains(&format!("{base} {n}"))).unwrap_or(1);
        l.name = format!("{base} {n}");
        l.correction = Some(correction);
        l.mask = Some(Mask { hidden: Raster::new(self.width, self.height), enabled: true });
        self.place_above(above, l)
    }

    /// Adds a text layer of `text` above `above`, named by what it says; its pixels drawn.
    pub fn add_text(&mut self, above: Option<LayerId>, text: TextBox) -> LayerId {
        let mut l = self.make(LayerKind::Text);
        l.name = text.name();
        l.pixels = text.render(self.width, self.height, self.dpi);
        l.text = Some(text);
        self.place_above(above, l)
    }

    /// Draws a vector or text layer's pixels again from its strokes or text.
    pub fn redraw(&mut self, id: LayerId) {
        let (w, h, dpi) = (self.width, self.height, self.dpi);
        if let Some(l) = self.layer_mut(id) {
            match l.kind {
                LayerKind::Vector => l.pixels = crate::vector::render(&l.strokes, w, h),
                LayerKind::Text => {
                    if let Some(t) = &l.text {
                        l.pixels = t.render(w, h, dpi);
                    }
                }
                _ => {}
            }
        }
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
        assert_eq!((d.width, d.height, d.dpi), (1600, 1200, 72));
        assert_eq!(d.paper, Paper { colour: Rgba::WHITE, visible: true });
        assert_eq!(d.layers.len(), 1);
        let l = &d.layers[0];
        assert_eq!((l.name.as_str(), l.visible, l.opacity), ("Layer 1", true, 1.0));
        assert_eq!(l.blend, LayerBlend::Mode(BlendMode::Normal));
        assert!(!l.clip && !l.locked && !l.lock_alpha && !l.reference && !l.draft && l.mask.is_none());
        assert!(l.pixels.is_clear() && l.pixels.width() == 1600);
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
        // a new folder is Normal (measured), not passing through
        assert_eq!((f.name.as_str(), f.blend, f.is_folder()), ("Folder 1", LayerBlend::Mode(BlendMode::Normal), true));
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
    fn layers_of_every_kind_take_their_names_and_fills_and_gradients_their_masks() {
        let mut d = Document::new(64, 64, 72);
        let one = d.layers[0].id;
        let vector = d.add_above(Some(one), LayerKind::Vector);
        let fill = d.add_fill(Some(vector), Rgba::BLACK);
        let gradient = d.add_gradient(Some(fill), Rgba::BLACK, Rgba::WHITE);
        let tone = d.add_tone(Some(gradient));
        let names: Vec<&str> = d.listed().into_iter().map(|(_, l)| l.name.as_str()).collect();
        // measured: a vector layer counts as a layer, a tone layer as a fill
        assert_eq!(names, vec!["Fill 2", "Gradient 1", "Fill 1", "Layer 2", "Layer 1"]);
        for id in [fill, gradient, tone] {
            let l = d.layer(id).unwrap();
            assert!(l.mask.as_ref().is_some_and(|m| m.enabled && m.hidden.is_clear()));
            assert!(l.covers_all() && !l.paintable() && l.mask_paintable());
        }
        assert!(d.layer(tone).unwrap().tone.is_some() && d.layer(fill).unwrap().tone.is_none());
        assert!(d.layer(vector).unwrap().paintable());
        let grey = d.layer(tone).unwrap().fill;
        assert!((grey.r - 0.6).abs() < 1e-6 && grey.r == grey.b && grey.a == 1.0, "{grey:?}");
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
