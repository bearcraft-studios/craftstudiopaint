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
use crate::raster::{Raster, TILE};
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

/// The paper's place where a layer's id is wanted (the paper chosen in the layer palette): no
/// layer has it, their ids start at 1.
pub const PAPER: LayerId = 0;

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
    /// Comic balloons (and the text typed into one); its pixels are drawn from them.
    Balloon,
    /// Focus or speed lines; its pixels are drawn from their reference and settings.
    Streams,
    /// An image material: a picture kept as it was, drawn placed (moved, scaled, turned).
    Image,
    /// A 3D space (objects, a camera, lights); its pixels are drawn from it.
    Model3D,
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
            LayerKind::Balloon => "balloon",
            LayerKind::Streams => "lines",
            LayerKind::Image => "image",
            LayerKind::Model3D => "3d",
        }
    }

    /// Whether the layer's pixels are drawn from what it keeps (lines, text, balloons, focus
    /// and speed lines) rather than painted.
    pub fn drawn(self) -> bool {
        matches!(
            self,
            LayerKind::Vector
                | LayerKind::Text
                | LayerKind::Balloon
                | LayerKind::Streams
                | LayerKind::Image
                | LayerKind::Model3D
        )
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

/// A layer mask: what it hides, as the coverage of a picture (clear hides nothing), whether it is
/// on, and whether it moves with its layer (linked) or on its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub hidden: Raster,
    pub enabled: bool,
    pub linked: bool,
}

/// Those of `list` not in `moving`, in their order.
fn staying_of(list: &[LayerId], moving: &[LayerId]) -> Vec<LayerId> {
    list.iter().copied().filter(|id| !moving.contains(id)).collect()
}

/// The box of the canvas a mask (`hidden`: how much of each pixel it hides) shows, of `pixels` only
/// where they are drawn.
pub fn shown_part(hidden: &Raster, pixels: Option<&Raster>) -> IRect {
    let side = TILE as i32;
    let mut out = IRect::EMPTY;
    let canvas = hidden.bounds();
    for (tx, ty) in hidden.tiles_in(canvas) {
        let ink = pixels.map(|p| p.tile(tx, ty));
        if matches!(ink, Some(None)) {
            continue;
        }
        let ink = ink.flatten();
        let over = hidden.tile(tx, ty);
        let (left, top) = (tx as i32 * side, ty as i32 * side);
        let tile = IRect::new(left, top, left + side, top + side).intersect(canvas);
        if ink.is_none() && over.is_none() {
            out = out.union(tile);
            continue;
        }
        let (ink, over) = (ink.map(|t| t.px.read()), over.map(|t| t.px.read()));
        for y in tile.y0..tile.y1 {
            for x in tile.x0..tile.x1 {
                let a = (((y - top) * side + x - left) * 4 + 3) as usize;
                let alpha = |t: &crate::raster::Reading| t.get(a).copied().unwrap_or(0);
                if ink.as_ref().is_none_or(|t| alpha(t) > 0) && over.as_ref().is_none_or(|t| alpha(t) < 255) {
                    out = out.union(IRect::new(x, y, x + 1, y + 1));
                }
            }
        }
    }
    out
}

fn each_picture(layers: &mut [Layer], f: &mut impl FnMut(&mut Raster)) {
    for l in layers {
        l.each_picture(f);
        each_picture(&mut l.children, f);
    }
}

impl Mask {
    /// A mask showing everything, on and linked (as a new mask starts).
    pub fn clear(width: u32, height: u32) -> Mask {
        Mask { hidden: Raster::new(width, height), enabled: true, linked: true }
    }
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
    /// A selection layer: a selection kept as a layer (its pixels' opacity), shown in its layer
    /// colour.
    pub selection: bool,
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
    /// The expression's colours stored in the pixels for good (else only shown so).
    pub expression_kept: bool,
    /// A fill layer's colour.
    pub fill: Rgba,
    /// A foil layer's finish: a fill layer whose window shows it as metal (see [`crate::foil`]).
    pub foil: Option<crate::foil::Finish>,
    /// A gradient layer's gradient; none while it is being dragged out: its own pixels show then.
    pub gradient: Option<Gradient>,
    /// A vector layer's strokes, bottom to top.
    pub strokes: Vec<Arc<VectorStroke>>,
    /// A correction layer's correction.
    pub correction: Option<crate::adjust::Correction>,
    /// Its rulers (strokes on it follow them).
    pub rulers: Vec<crate::rulers::Ruler>,
    /// A text layer's text (a balloon layer's: the one typed last).
    pub text: Option<TextBox>,
    /// A balloon layer's other texts, each in its own balloon (measured: more than one text goes
    /// onto a balloon layer, typed into its balloons one by one).
    pub texts: Vec<TextBox>,
    /// A frame folder's frames (its mask their insides, its pixels their border lines, drawn over
    /// what it holds).
    pub frame: Option<crate::frames::FrameBorder>,
    /// A balloon layer's balloons, bottom to top.
    pub balloons: Vec<crate::comic::Balloon>,
    /// A focus or speed lines layer's lines.
    pub streams: Option<crate::comic::Streams>,
    /// An image material layer's picture and placing.
    pub material: Option<crate::image_layer::ImageMaterial>,
    /// A 3D layer's space.
    pub scene: Option<Box<crate::scene3d::Scene>>,
    /// Its palette colour (`0xRRGGBB`): the layer palette marks its row with it (none: no colour).
    pub palette: Option<u32>,
    /// Its palette colour shows on the folder holding it, and over the canvas.
    pub palette_in_folder: bool,
    pub palette_on_canvas: bool,
    /// An animation folder: its layers are cels, shown one at a time as the timeline says.
    pub anim_folder: bool,
    /// A cel the timeline doesn't show at the frame shown (worked out from the animation by
    /// [`Document::show_frame`], never set by hand).
    pub cel_hidden: bool,
    /// The map its keyframes draw its picture through at the frame shown (none: it stands where it
    /// is), worked out with the frame as `cel_hidden` is. Its own pixels are never moved.
    pub moved: Option<crate::geom::Affine>,
    /// Its keyframes, or its folder's, are on: it can't be drawn on (the official help; measured: a
    /// pencil and a padlock on its row). Worked out with the frame.
    pub keyed: bool,
    /// Shown half see-through, while another layer's picture before its keys is drawn on (the
    /// screen's alone, as `skin`).
    pub faint: bool,
    /// Shown as an onion skin round the cel shown (only while the editor works the picture out for
    /// the screen: [`Document::lay_skins`]).
    pub skin: Option<crate::animation::Skin>,
}

/// How see-through the other layers are while a keyed layer is edited (the official help:
/// semi-transparent; GUESS: half, from its picture).
pub const FAINT: f32 = 0.5;

/// The palette colours offered (measured: red, orange, yellow, green, blue and purple).
pub const PALETTE_COLOURS: [(&str, u32); 6] = [
    ("Red", 0xFF5A5A),
    ("Orange", 0xFFAA82),
    ("Yellow", 0xFFFF82),
    ("Green", 0x96FF96),
    ("Blue", 0x7878FF),
    ("Purple", 0xC878FF),
];

impl Layer {
    /// Hands the layer's own pictures to `f`, not those of the layers in it.
    pub fn each_picture(&mut self, f: &mut impl FnMut(&mut Raster)) {
        f(&mut self.pixels);
        if let Some(m) = &mut self.mask {
            f(&mut m.hidden);
        }
        if let Some(m) = &mut self.material {
            f(&mut m.picture);
        }
    }

    /// The colour drawn onto the layer in `c`: once its expression is stored for good, that
    /// expression's own colour.
    pub fn drawing_colour(&self, c: Rgba) -> Rgba {
        if self.expression_kept { self.expression.stored_colour(c) } else { c }
    }

    pub fn new(id: LayerId, name: String, kind: LayerKind, width: u32, height: u32) -> Layer {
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
            selection: false,
            open: true,
            pixels: Raster::new(width, height),
            mask: None,
            children: Vec::new(),
            colour: LayerColour::default(),
            tone: None,
            border: Border::default(),
            expression: Expression::default(),
            expression_kept: false,
            fill: Rgba::WHITE,
            foil: None,
            gradient: None,
            strokes: Vec::new(),
            correction: None,
            rulers: Vec::new(),
            text: None,
            texts: Vec::new(),
            frame: None,
            balloons: Vec::new(),
            streams: None,
            material: None,
            scene: None,
            palette: None,
            palette_in_folder: false,
            palette_on_canvas: false,
            anim_folder: false,
            cel_hidden: false,
            moved: None,
            keyed: false,
            faint: false,
            skin: None,
        }
    }

    /// Whether the layer shows: its eye open and, a cel, shown at the frame shown.
    pub fn shows(&self) -> bool {
        self.visible && !self.cel_hidden
    }

    /// Whether it can't be changed: locked, or following its keyframes.
    pub fn fixed(&self) -> bool {
        self.locked || self.keyed
    }

    /// The opacity it shows at.
    pub fn shown_opacity(&self) -> f32 {
        self.opacity.clamp(0.0, 1.0) * if self.faint { FAINT } else { 1.0 }
    }

    pub fn is_folder(&self) -> bool {
        self.kind == LayerKind::Folder
    }

    /// The palette colour its row shows: its own, or for a folder without one the topmost one among
    /// what it holds set to show in its folder (the official help: a folder's own colour stays).
    pub fn shown_palette(&self) -> Option<u32> {
        if self.palette.is_some() || !self.is_folder() {
            return self.palette;
        }
        fn topmost(layers: &[Layer]) -> Option<u32> {
            layers.iter().rev().find_map(|l| {
                l.palette
                    .filter(|_| l.palette_in_folder)
                    .or_else(|| if l.is_folder() { topmost(&l.children) } else { None })
            })
        }
        topmost(&self.children)
    }

    /// Whether strokes can go onto this layer: a visible, unlocked raster or vector layer (a cel
    /// only while the timeline shows it, a keyed layer only while its keys are set aside: the
    /// official help).
    pub fn paintable(&self) -> bool {
        matches!(self.kind, LayerKind::Raster | LayerKind::Vector) && self.shows() && !self.fixed()
    }

    /// Whether strokes can go onto this layer's mask: any visible, unlocked layer with one.
    pub fn mask_paintable(&self) -> bool {
        self.mask.is_some() && self.shows() && !self.fixed()
    }

    /// Whether the layer shows something everywhere (a fill or a gradient), not only where it
    /// has pixels.
    pub fn covers_all(&self) -> bool {
        matches!(self.kind, LayerKind::Fill | LayerKind::Gradient)
    }
}

/// The paper under the layers: a plain colour, shown or hidden; a document may have none (an
/// opened picture, or one flattened or merged with its paper: no paper row).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub colour: Rgba,
    pub visible: bool,
    pub present: bool,
    /// Locked by the lock flag while it is chosen: it can't be deleted (its colour field greyed).
    pub locked: bool,
}

impl Paper {
    /// White paper, shown.
    pub const WHITE: Paper = Paper { colour: Rgba::WHITE, visible: true, present: true, locked: false };
    /// No paper at all.
    pub const NONE: Paper = Paper { colour: Rgba::WHITE, visible: false, present: false, locked: false };

    /// Whether the paper shows under the layers.
    pub fn shows(&self) -> bool {
        self.present && self.visible
    }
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
    /// The basic expression colour: new raster and vector layers are expressed so (the official
    /// help; colour unless the canvas was made otherwise).
    pub basic: Expression,
    /// An animation work's timelines (none: an illustration).
    pub animation: Option<crate::animation::Animation>,
    /// What the file it was read from keeps for saving it back in its own format (what this app
    /// doesn't read carried through); the format's reader and writer alone know what it holds.
    pub kept: Option<Kept>,
    /// Its layer comps (one copy shared by its undo steps).
    pub comps: std::sync::Arc<crate::comps::LayerComps>,
    /// What goes to its file and comes back from it with the document, but is no part of what is
    /// drawn (the canvas's time-lapse); the app takes it out as it opens the document.
    pub lapse: Option<Beside>,
}

/// Something kept beside a document (see [`Document::lapse`]), which only the one who put it there
/// can read. Two documents are alike whatever lies beside them.
#[derive(Clone)]
pub struct Beside(pub std::sync::Arc<dyn std::any::Any + Send + Sync>);

impl std::fmt::Debug for Beside {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Beside(..)")
    }
}

impl PartialEq for Beside {
    fn eq(&self, _: &Beside) -> bool {
        true
    }
}

/// A file's own data kept with a document read from it (see [`Document::kept`]): shared, never
/// changed; two are the same only when they are one.
#[derive(Clone)]
pub struct Kept {
    pub file: std::sync::Arc<dyn std::any::Any + Send + Sync>,
    /// The canvas was cut, resized, resampled, turned or mirrored since the file was read: what the
    /// file holds that this app doesn't read no longer fits it.
    pub reshaped: bool,
}

impl Kept {
    /// The data of a file just read.
    pub fn new(file: std::sync::Arc<dyn std::any::Any + Send + Sync>) -> Kept {
        Kept { file, reshaped: false }
    }

    /// The same for a document whose canvas changed its shape.
    pub fn reshaped(&self) -> Kept {
        Kept { reshaped: true, ..self.clone() }
    }
}

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Kept(..)")
    }
}

impl PartialEq for Kept {
    fn eq(&self, other: &Kept) -> bool {
        std::sync::Arc::ptr_eq(&self.file, &other.file) && self.reshaped == other.reshaped
    }
}

impl Document {
    /// The bytes of the pictures (layers', masks' and image materials') this document holds and
    /// `other` doesn't share, each layer against the same one there.
    pub fn bytes_not_in(&self, other: &Document) -> u64 {
        fn each<'a>(layers: &'a [Layer], f: &mut impl FnMut(&'a Layer)) {
            for l in layers {
                f(l);
                each(&l.children, f);
            }
        }
        fn own(a: &Raster, b: Option<&Raster>) -> u64 {
            b.map_or_else(|| a.bytes_not_in(&Raster::new(1, 1)), |b| a.bytes_not_in(b))
        }
        let mut there = std::collections::HashMap::new();
        each(&other.layers, &mut |l| {
            there.insert(l.id, l);
        });
        let mut total = 0;
        each(&self.layers, &mut |l| {
            let o = there.get(&l.id).copied();
            total += own(&l.pixels, o.map(|o| &o.pixels));
            if let Some(m) = &l.mask {
                total += own(&m.hidden, o.and_then(|o| o.mask.as_ref()).map(|m| &m.hidden));
            }
            if let Some(m) = &l.material {
                total += own(&m.picture, o.and_then(|o| o.material.as_ref()).map(|m| &m.picture));
            }
        });
        total
    }
}

impl Document {
    /// Hands every picture its layers hold to `f`: their pixels, their masks and image layers' own pictures.
    pub fn each_picture(&mut self, f: &mut impl FnMut(&mut Raster)) {
        each_picture(&mut self.layers, f);
    }

    /// The palette colour laid over the canvas: the uppermost shown layer's set to show its colour
    /// there (the official help: only the uppermost one's shows).
    pub fn canvas_palette(&self) -> Option<u32> {
        fn topmost(layers: &[Layer]) -> Option<u32> {
            layers.iter().rev().filter(|l| l.visible).find_map(|l| {
                l.palette
                    .filter(|_| l.palette_on_canvas)
                    .or_else(|| if l.is_folder() { topmost(&l.children) } else { None })
            })
        }
        topmost(&self.layers)
    }

    /// A new document of `width` × `height` pixels (kept within the limits): white paper and one
    /// clear layer, "Layer 1".
    pub fn new(width: u32, height: u32, dpi: u32) -> Document {
        Document::expressed(width, height, dpi, Expression::Colour)
    }

    /// A new document whose basic expression colour is `basic`: its first layer, as every raster
    /// and vector layer added later, expressed so.
    pub fn expressed(width: u32, height: u32, dpi: u32, basic: Expression) -> Document {
        let (width, height) = (width.clamp(MIN_SIDE, MAX_SIDE), height.clamp(MIN_SIDE, MAX_SIDE));
        let mut d = Document {
            width,
            height,
            dpi: dpi.max(1),
            paper: Paper::WHITE,
            layers: Vec::new(),
            next_id: 1,
            basic,
            animation: None,
            kept: None,
            lapse: None,
            comps: std::sync::Arc::default(),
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
            basic: Expression::Colour,
            animation: None,
            kept: None,
            lapse: None,
            comps: std::sync::Arc::default(),
        }
    }

    /// A clear layer of `kind` named `name` with id `id`, the document's size, as a file reads
    /// one back (its other settings to be filled in).
    pub fn blank_layer(&self, id: LayerId, name: String, kind: LayerKind) -> Layer {
        Layer::new(id, name, kind, self.width, self.height)
    }

    /// The canvas cut to `rect` (its size kept within the limits; a rect reaching past the
    /// canvas grows it, showing there what the layers keep off its edges): every layer's pictures and
    /// mask cut alike, and what is kept as shapes (vector strokes, gradients, text, rulers, frames)
    /// moved with it.
    pub fn cropped(&self, rect: IRect) -> Document {
        fn cut(list: &[Layer], rect: IRect) -> Vec<Layer> {
            list.iter()
                .map(|l| {
                    let mut l = l.clone();
                    l.pixels = l.pixels.cropped(rect);
                    if let Some(m) = l.mask.as_mut() {
                        m.hidden = m.hidden.cropped(rect);
                    }
                    l.children = cut(&l.children, rect);
                    l
                })
                .collect()
        }
        let (dx, dy) = (rect.x0 as f32, rect.y0 as f32);
        let (w, h) = (rect.width().max(1), rect.height().max(1));
        let mut layers = cut(&self.layers, rect);
        let shift = |p: crate::geom::Vec2| crate::geom::Vec2::new(p.x - dx, p.y - dy);
        crate::canvas::map_shapes(&mut layers, &shift, 1.0);
        crate::canvas::map_spaces(&mut layers, (self.width, self.height), &shift, 1.0);
        let mut out = Document::from_parts(w, h, self.dpi, self.paper, layers);
        out.basic = self.basic;
        out.kept = self.kept.as_ref().map(Kept::reshaped);
        out.comps = self.comps.clone();
        // an animation's timelines stay, its output frame moved with the cut
        out.animation = self.animation.clone().map(|mut a| {
            a.frame = a.frame.map(|f| IRect {
                x0: f.x0 - rect.x0,
                y0: f.y0 - rect.y0,
                x1: f.x1 - rect.x0,
                y1: f.y1 - rect.y0,
            });
            a.follow_canvas(&|p| crate::geom::Vec2::new(p.x - dx, p.y - dy), false, false);
            a
        });
        // a frame folder's mask and line drawn again for the new edges
        let mut frames = Vec::new();
        visit(&out.layers, 0, &mut |_, l| {
            if l.frame.is_some() {
                frames.push(l.id);
            }
        });
        for id in frames {
            out.refresh_frame(id);
        }
        // grown: lines, text and balloons that ran off the old edges are drawn on into the new part
        let old = IRect::new(-rect.x0, -rect.y0, self.width as i32 - rect.x0, self.height as i32 - rect.y0);
        if old.intersect(IRect::from_size(w, h)) != IRect::from_size(w, h) {
            let drawn: Vec<LayerId> =
                out.all().into_iter().filter(|l| l.kind.drawn() && l.frame.is_none()).map(|l| l.id).collect();
            for id in drawn {
                let Some(was) = out.layer(id).map(|l| l.pixels.clone()) else { continue };
                out.redraw(id);
                let Some(l) = out.layer_mut(id) else { continue };
                // (what already showed stays as it was drawn)
                let kept = old.intersect(was.bounds());
                for y in kept.y0..kept.y1 {
                    for x in kept.x0..kept.x1 {
                        let p = was.pixel_at(x, y);
                        if l.pixels.pixel_at(x, y) != p {
                            l.pixels.set_pixel_at(x, y, p);
                        }
                    }
                }
                l.pixels.drop_clear_tiles();
            }
        }
        // what the keys move stands by the new canvas
        out.show_frame();
        out
    }

    /// The name a copy of a layer named `base` takes as `naming` asks (measured: pasting and
    /// Duplicate Layer): "<base> Copy", then "<base> Copy 2", "<base> Copy 3" while those are
    /// taken; or "<base> 2", "<base> 3"; or `base` itself.
    pub fn copy_name(&self, base: &str, naming: CopyNaming) -> String {
        let mut names = Vec::new();
        visit(&self.layers, 0, &mut |_, l| names.push(l.name.clone()));
        match naming {
            CopyNaming::Copy => {
                let first = format!("{base} Copy");
                if !names.contains(&first) {
                    return first;
                }
                (2..).map(|n| format!("{base} Copy {n}")).find(|n| !names.contains(n)).unwrap_or(first)
            }
            CopyNaming::Number => {
                (2..).map(|n| format!("{base} {n}")).find(|n| !names.contains(n)).unwrap_or_else(|| format!("{base} 2"))
            }
            CopyNaming::Keep => base.to_owned(),
        }
    }

    /// `layer` (a copy of one, or one from elsewhere) given this document's next ids, its
    /// folder's layers too, its pictures fitted to the canvas, and put just above `above`; its id.
    pub fn insert_above(&mut self, above: Option<LayerId>, mut layer: Layer) -> LayerId {
        fn renumber(l: &mut Layer, next: &mut LayerId) {
            l.id = *next;
            *next += 1;
            for c in &mut l.children {
                renumber(c, next);
            }
        }
        fn fit(l: &mut Layer, w: u32, h: u32) {
            if (l.pixels.width(), l.pixels.height()) != (w, h) {
                l.pixels = l.pixels.placed(w, h, 0, 0);
            }
            if let Some(m) = l.mask.as_mut()
                && (m.hidden.width(), m.hidden.height()) != (w, h)
            {
                m.hidden = m.hidden.placed(w, h, 0, 0);
            }
            for c in &mut l.children {
                fit(c, w, h);
            }
        }
        renumber(&mut layer, &mut self.next_id);
        fit(&mut layer, self.width, self.height);
        self.place_above(above, layer)
    }

    /// Layer › Duplicate Layer: a copy of layer `id` (and what it holds) just above it, named as
    /// `naming` asks, its settings kept (measured); its id.
    pub fn duplicate(&mut self, id: LayerId, naming: CopyNaming) -> Option<LayerId> {
        let mut copy = self.layer(id)?.clone();
        copy.name = self.copy_name(&copy.name, naming);
        let made = self.insert_above(Some(id), copy);
        // its keyframes and cels with it (GUESS)
        self.copy_tracks(id, made);
        Some(made)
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
            LayerKind::Balloon => "Balloon",
            LayerKind::Raster | LayerKind::Vector | LayerKind::Text | LayerKind::Streams | LayerKind::Image => "Layer",
            LayerKind::Model3D => "3D layer",
        };
        let mut names = Vec::new();
        visit(&self.layers, 0, &mut |_, l| names.push(l.name.clone()));
        let n = (1..).find(|n| !names.contains(&format!("{prefix} {n}"))).unwrap_or(1);
        let mut layer = Layer::new(id, format!("{prefix} {n}"), kind, self.width, self.height);
        if matches!(kind, LayerKind::Raster | LayerKind::Vector) {
            layer.expression = self.basic;
        }
        layer
    }

    /// Adds a clear raster layer at the very top; returns its id.
    pub fn add_layer(&mut self) -> LayerId {
        let layer = self.make(LayerKind::Raster);
        let id = layer.id;
        self.layers.push(layer);
        id
    }

    /// Adds a clear raster layer at the very bottom (right above the paper); returns its id.
    pub fn add_layer_at_bottom(&mut self) -> LayerId {
        let layer = self.make(LayerKind::Raster);
        let id = layer.id;
        self.layers.insert(0, layer);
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
        if above == Some(PAPER) && self.paper.present {
            // the paper chosen: just above it, the very bottom (measured)
            self.layers.insert(0, layer);
            return id;
        }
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
        l.mask = Some(Mask::clear(self.width, self.height));
        self.place_above(above, l)
    }

    /// Adds a foil layer on top of everything (it works only there): a fill layer of `colour` with
    /// `finish`, masked by `hidden`; its id.
    pub fn add_foil(&mut self, colour: Rgba, finish: crate::foil::Finish, hidden: Raster) -> LayerId {
        let mut l = self.make(LayerKind::Fill);
        l.name = crate::foil::NAME.to_owned();
        l.fill = colour.clamped().with_alpha(1.0);
        l.foil = Some(finish);
        l.mask = Some(Mask { hidden, enabled: true, linked: true });
        let id = l.id;
        self.layers.push(l);
        id
    }

    /// Adds a gradient layer from `main` to `sub` down the canvas above `above`, with a mask
    /// (measured).
    pub fn add_gradient(&mut self, above: Option<LayerId>, main: Rgba, sub: Rgba) -> LayerId {
        let mut l = self.make(LayerKind::Gradient);
        l.gradient = Some(Gradient::new_layer(main, sub, self.width, self.height));
        l.mask = Some(Mask::clear(self.width, self.height));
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

    /// Layer › Convert to lines and tones...: layer `id`'s picture made into a folder above it
    /// (measured: its name + " 2", open), holding top to bottom "Outline n" (a raster layer of the
    /// lines), "Tone n" fill layers at each density (darkest on top) with the tone on and a mask
    /// showing their band, and "Fill n" (a white raster layer); the layer itself hidden. The
    /// folder's id.
    pub fn add_lines_and_tones(&mut self, id: LayerId, s: &crate::linetone::LineTone) -> Option<LayerId> {
        let src = self.layer(id).filter(|l| !l.is_folder())?;
        let name = format!("{} 2", src.name);
        let parts = s.parts(&src.pixels);
        let mut names = Vec::new();
        visit(&self.layers, 0, &mut |_, x| names.push(x.name.clone()));
        let mut next = |base: &str| {
            let n = (1..).find(|n| !names.contains(&format!("{base} {n}"))).unwrap_or(1);
            names.push(format!("{base} {n}"));
            format!("{base} {n}")
        };
        let (w, h) = (self.width, self.height);
        let mut folder = self.make(LayerKind::Folder);
        folder.name = name;
        folder.open = true;
        let mut fill = self.make(LayerKind::Raster);
        fill.name = next("Fill");
        for y in 0..h {
            for x in 0..w {
                fill.pixels.set_pixel(x, y, [255; 4]);
            }
        }
        folder.children.push(fill);
        for (density, hidden) in parts.tones.into_iter().rev() {
            let mut t = self.make(LayerKind::Fill);
            t.name = next("Tone");
            let grey = 1.0 - density;
            t.fill = Rgba::new(grey, grey, grey, 1.0);
            t.tone = (!s.grayscale).then_some(Tone {
                frequency: s.frequency,
                angle: s.angle,
                shape: s.shape,
                noise: s.noise,
                origin: (0, 0),
                reflect_opacity: true,
            });
            t.mask = Some(Mask { hidden, enabled: true, linked: true });
            folder.children.push(t);
        }
        let mut outline = self.make(LayerKind::Raster);
        outline.name = next("Outline");
        outline.pixels = parts.outline;
        folder.children.push(outline);
        let folder_id = self.place_above(Some(id), folder);
        if let Some(l) = self.layer_mut(id) {
            l.visible = false;
        }
        Some(folder_id)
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
        l.mask = Some(Mask::clear(self.width, self.height));
        self.place_above(above, l)
    }

    /// Adds a frame folder holding `border`'s frames above `above` (measured: "Frame n", 100 %
    /// Normal, open), with a raster layer inside when `raster` (the one to draw on) over a white
    /// fill layer "Frame background n" when `background`. Its id and the raster layer's.
    pub fn add_frame_folder(
        &mut self,
        above: Option<LayerId>,
        border: crate::frames::FrameBorder,
        raster: bool,
        background: bool,
    ) -> (LayerId, Option<LayerId>) {
        let mut names = Vec::new();
        visit(&self.layers, 0, &mut |_, x| names.push(x.name.clone()));
        let next = |base: &str| (1..).find(|n| !names.contains(&format!("{base} {n}"))).unwrap_or(1);
        let mut folder = self.make(LayerKind::Folder);
        folder.name = format!("Frame {}", next("Frame"));
        if background {
            let mut back = self.make(LayerKind::Fill);
            back.name = format!("Frame background {}", next("Frame background"));
            back.fill = Rgba::WHITE;
            folder.children.push(back);
        }
        let inner = raster.then(|| self.make(LayerKind::Raster));
        let inner_id = inner.as_ref().map(|l| l.id);
        folder.children.extend(inner);
        folder.frame = Some(border);
        let id = self.place_above(above, folder);
        self.refresh_frame(id);
        (id, inner_id)
    }

    /// A frame folder's mask and border lines drawn again from its frames.
    pub fn refresh_frame(&mut self, id: LayerId) {
        let (w, h) = (self.width, self.height);
        let Some(l) = self.layer_mut(id) else { return };
        let Some(f) = l.frame.as_ref() else { return };
        let (hidden, lines) = (f.hidden(w, h), f.lines(w, h));
        l.pixels = lines;
        match l.mask.as_mut() {
            Some(m) => m.hidden = hidden,
            None => l.mask = Some(Mask { hidden, enabled: true, linked: true }),
        }
    }

    /// The frame folder holding layer `id`, or `id` itself when it is one (the nearest).
    pub fn frame_folder_of(&self, id: LayerId) -> Option<LayerId> {
        let mut at = Some(id);
        while let Some(i) = at {
            if self.layer(i).is_some_and(|l| l.frame.is_some()) {
                return Some(i);
            }
            at = self.place(i).and_then(|p| p.parent);
        }
        None
    }

    /// Adds a text layer of `text` above `above`, named by what it says; its pixels drawn.
    pub fn add_text(&mut self, above: Option<LayerId>, text: TextBox) -> LayerId {
        let mut l = self.make(LayerKind::Text);
        l.name = text.name();
        l.pixels = text.render(self.width, self.height, self.dpi);
        l.text = Some(text);
        self.place_above(above, l)
    }

    /// Adds a balloon layer holding `balloon` above `above` (measured: "Balloon n"); its pixels
    /// drawn.
    pub fn add_balloon(&mut self, above: Option<LayerId>, balloon: crate::comic::Balloon) -> LayerId {
        let mut l = self.make(LayerKind::Balloon);
        l.balloons.push(balloon);
        l.pixels = crate::comic::render_balloons(&l.balloons, self.width, self.height);
        self.place_above(above, l)
    }

    /// Adds a focus or speed lines layer named `name` (measured: the sub tool's name) above
    /// `above`; its pixels drawn.
    pub fn add_streams(&mut self, above: Option<LayerId>, streams: crate::comic::Streams, name: &str) -> LayerId {
        let mut l = self.make(LayerKind::Streams);
        l.name = name.to_owned();
        l.pixels = streams.render(self.width, self.height);
        l.streams = Some(streams);
        self.place_above(above, l)
    }

    /// Adds a 3D layer above `above` holding `scene`; its pixels drawn (GUESS: named "3D layer n").
    pub fn add_3d(&mut self, above: Option<LayerId>, scene: crate::scene3d::Scene) -> LayerId {
        let mut l = self.make(LayerKind::Model3D);
        l.pixels = scene.render(self.width, self.height);
        l.scene = Some(Box::new(scene));
        self.place_above(above, l)
    }

    /// Draws a vector, text, balloon or lines layer's pixels again from what it keeps.
    pub fn redraw(&mut self, id: LayerId) {
        let (w, h, dpi) = (self.width, self.height, self.dpi);
        if let Some(l) = self.layer_mut(id) {
            match l.kind {
                LayerKind::Vector => l.pixels = crate::vector::render(&l.strokes, w, h).in_place_of(&l.pixels),
                LayerKind::Text => {
                    if let Some(t) = &l.text {
                        l.pixels = t.render(w, h, dpi).in_place_of(&l.pixels);
                    }
                }
                LayerKind::Balloon => {
                    let mut r = crate::comic::render_balloons(&l.balloons, w, h);
                    for t in &l.texts {
                        crate::comic::lay_over(&mut r, &t.render(w, h, dpi));
                    }
                    if let Some(t) = &l.text {
                        crate::comic::lay_over(&mut r, &t.render(w, h, dpi));
                    }
                    l.pixels = r.in_place_of(&l.pixels);
                }
                LayerKind::Streams => {
                    if let Some(s) = &l.streams {
                        l.pixels = s.render(w, h).in_place_of(&l.pixels);
                    }
                }
                LayerKind::Image => {
                    if let Some(m) = &l.material {
                        l.pixels = m.render_over(&l.pixels, w, h);
                    }
                }
                // a space read but not known keeps the file's picture
                LayerKind::Model3D => {
                    if let Some(s) = l.scene.as_ref().filter(|s| !s.foreign) {
                        l.pixels = s.render(w, h);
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

    /// Whether the layer palette's Delete can take layer `id` (a folder with its layers) or the
    /// paper (`PAPER`): only while something, a layer or the paper, is left after it (measured:
    /// lit while the canvas has more than one layer, the paper counted; the paper can go too).
    pub fn can_delete(&self, id: LayerId) -> bool {
        if id == PAPER {
            // a locked paper stays (measured: Delete greyed)
            return self.paper.present && !self.paper.locked && !self.layers.is_empty();
        }
        self.place(id).is_some_and(|p| p.parent.is_some() || self.layers.len() > 1 || self.paper.present)
    }

    /// Deletes layer `id` (a folder with its layers) or the paper (`PAPER`) as the layer
    /// palette's Delete does (see [`Document::can_delete`]); false when it can't. The paper gone,
    /// the canvas shows clear where no layer covers it (measured).
    pub fn delete(&mut self, id: LayerId) -> bool {
        if !self.can_delete(id) {
            return false;
        }
        if id == PAPER {
            self.paper = Paper { colour: self.paper.colour, ..Paper::NONE };
            return true;
        }
        let Some(place) = self.place(id) else { return false };
        match self.list_mut(place.parent) {
            Some(list) if place.index < list.len() => {
                list.remove(place.index);
                true
            }
            _ => false,
        }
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
        if rasters_in > 0 && rasters_in >= self.raster_count() {
            return None;
        }
        let list = self.list_mut(place.parent)?;
        (place.index < list.len()).then(|| list.remove(place.index))
    }

    /// Folder `id`'s layers take its place in its list, in their order, and the folder goes;
    /// returns them top first. None when it isn't a folder.
    pub fn ungroup(&mut self, id: LayerId) -> Option<Vec<LayerId>> {
        let place = self.place(id)?;
        if !self.layer(id)?.is_folder() {
            return None;
        }
        let list = self.list_mut(place.parent)?;
        if place.index >= list.len() {
            return None;
        }
        let folder = list.remove(place.index);
        let ids: Vec<LayerId> = folder.children.iter().rev().map(|l| l.id).collect();
        for (k, child) in folder.children.into_iter().enumerate() {
            list.insert((place.index + k).min(list.len()), child);
        }
        Some(ids)
    }

    /// Moves layer `id` to the top (`top`) or the bottom of its own list (its folder's, or the
    /// document's); false when it is there already.
    pub fn to_end(&mut self, id: LayerId, top: bool) -> bool {
        let Some(place) = self.place(id) else { return false };
        let Some(list) = self.list_mut(place.parent) else { return false };
        let last = list.len().saturating_sub(1);
        if place.index >= list.len() || place.index == if top { last } else { 0 } {
            return false;
        }
        let layer = list.remove(place.index);
        if top {
            list.push(layer);
        } else {
            list.insert(0, layer);
        }
        true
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

/// How a copied layer is named (the preferences' copy naming; measured).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CopyNaming {
    /// "<name> Copy", then "<name> Copy 2", "<name> Copy 3" (the first chosen at first).
    #[default]
    Copy,
    /// "<name> 2", then "<name> 3": the first number from 2 not taken.
    Number,
    /// The name kept.
    Keep,
}

/// Where a layer dragged in the layer palette lands beside `target`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    Above,
    Below,
    /// Inside the folder, at its top.
    Into,
}

impl Document {
    /// Whether layer `id` is `of` itself or somewhere inside folder `of`.
    pub fn is_within(&self, id: LayerId, of: LayerId) -> bool {
        let mut at = Some(id);
        let mut steps = 0;
        while let Some(x) = at {
            if x == of {
                return true;
            }
            at = self.place(x).and_then(|p| p.parent);
            steps += 1;
            if steps > MAX_DEPTH + 1 {
                break;
            }
        }
        false
    }

    /// How deep the layers inside `id` go (0 for a layer that isn't a folder or an empty one).
    fn inner_depth(&self, id: LayerId) -> usize {
        fn go(list: &[Layer]) -> usize {
            list.iter().map(|l| if l.is_folder() { 1 + go(&l.children) } else { 0 }).max().unwrap_or(0)
        }
        self.layer(id).filter(|l| l.is_folder()).map_or(0, |l| 1 + go(&l.children))
    }

    /// Moves layer `id` (with its layers, a folder) beside `target` or into folder `target`, as
    /// a drag in the layer palette drops it. False when nothing moved (onto itself, into itself,
    /// or deeper than folders nest).
    pub fn move_to(&mut self, id: LayerId, target: LayerId, drop: Drop) -> bool {
        if id == target || self.is_within(target, id) || self.layer(target).is_none() {
            return false;
        }
        let into = drop == Drop::Into && self.layer(target).is_some_and(|l| l.is_folder());
        let parent = if into { Some(target) } else { self.place(target).and_then(|p| p.parent) };
        if self.depth_of(parent) + self.inner_depth(id) > MAX_DEPTH {
            return false;
        }
        let Some(from) = self.place(id) else { return false };
        let Some(layer) = self.list_mut(from.parent).filter(|l| from.index < l.len()).map(|l| l.remove(from.index))
        else {
            return false;
        };
        let at = if into {
            self.layer(target).map_or(0, |l| l.children.len())
        } else {
            self.place(target).map_or(0, |p| if drop == Drop::Above { p.index + 1 } else { p.index })
        };
        match self.list_mut(parent) {
            Some(list) => {
                list.insert(at.min(list.len()), layer);
                true
            }
            None => {
                // can't happen (the target was found above); put it back on top rather than lose it
                self.layers.push(layer);
                true
            }
        }
    }

    /// Of `ids`, those not inside another of them (which takes them along), bottom first as the tree
    /// has them.
    pub fn outermost(&self, ids: &[LayerId]) -> Vec<LayerId> {
        self.all()
            .into_iter()
            .map(|l| l.id)
            .filter(|id| ids.contains(id))
            .filter(|id| !ids.iter().any(|f| *f != *id && self.is_within(*id, *f)))
            .collect()
    }

    /// Moves layers `ids` together beside `target` or into folder `target`, in the order they stand
    /// in (one inside another of them goes with it); one of them may be the target itself, which the
    /// others then gather round. False when nothing moved (into themselves, deeper than folders
    /// nest, or there already).
    pub fn move_all(&mut self, ids: &[LayerId], target: LayerId, drop: Drop) -> bool {
        let order = self.outermost(ids);
        if let [only] = order.as_slice() {
            return self.move_to(*only, target, drop);
        }
        let into = drop == Drop::Into && self.layer(target).is_some_and(|l| l.is_folder());
        let inside = |id: LayerId| if id == target { into } else { self.is_within(target, id) };
        if order.is_empty() || self.layer(target).is_none() || order.iter().any(|id| inside(*id)) {
            return false;
        }
        let parent = if into { Some(target) } else { self.place(target).and_then(|p| p.parent) };
        let deepest = order.iter().map(|id| self.inner_depth(*id)).max().unwrap_or(0);
        if self.depth_of(parent) + deepest > MAX_DEPTH {
            return false;
        }
        let ids_of = |d: &Document| -> Vec<LayerId> {
            d.layer_list(parent).map(|l| l.iter().map(|l| l.id).collect()).unwrap_or_default()
        };
        let was = ids_of(self);
        // how many of the layers staying there come under them
        let mut new = staying_of(&was, &order);
        let under = if into {
            new.len()
        } else {
            let at = was.iter().position(|id| *id == target).unwrap_or(0);
            let below = was.iter().take(at).filter(|id| !order.contains(id)).count();
            below + usize::from(drop == Drop::Above && !order.contains(&target))
        };
        let at = under.min(new.len());
        new.splice(at..at, order.iter().copied());
        if new == was {
            return false;
        }
        let moving: Vec<Layer> = order.iter().filter_map(|id| self.take(*id)).collect();
        let Some(list) = self.list_mut(parent) else {
            // can't happen (the target was found above); put them back on top rather than lose them
            self.layers.extend(moving);
            return true;
        };
        let at = at.min(list.len());
        list.splice(at..at, moving);
        true
    }

    /// The layers folder `parent` holds (none: the document's own), bottom to top.
    fn layer_list(&self, parent: Option<LayerId>) -> Option<&[Layer]> {
        match parent {
            Some(f) => self.layer(f).map(|l| l.children.as_slice()),
            None => Some(&self.layers),
        }
    }

    /// The top shown layer with something drawn at canvas pixel (`x`, `y`) (a fill or gradient
    /// layer everywhere its mask doesn't hide), as the select layer tool picks it; folders are
    /// looked into, never picked, and hidden folders' layers left out.
    pub fn layer_at(&self, x: i32, y: i32) -> Option<LayerId> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return None;
        }
        let (ux, uy) = (x as u32, y as u32);
        drawn_at(&self.layers, ux, uy, None)
    }

    /// Whether layer `id`, or a layer it holds, shows something drawn at canvas pixel (`x`, `y`)
    /// where it stands at the frame shown, whatever lies over it.
    pub fn drawn_in(&self, id: LayerId, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return false;
        }
        let outer = self.place(id).and_then(|p| p.parent).and_then(|p| self.shown_map(p));
        self.layer(id).is_some_and(|l| drawn_at(std::slice::from_ref(l), x as u32, y as u32, outer).is_some())
    }

    /// Layer `id` made a raster layer of what it shows on its own (a vector or text layer's
    /// drawing, a fill's or gradient's colours, its effects worked in), its name, opacity, mode,
    /// flags and mask kept. False for a folder, a correction or a raster layer without effects.
    pub fn rasterize(&mut self, id: LayerId) -> bool {
        let (w, h, dpi) = (self.width, self.height, self.dpi);
        let Some(l) = self.layer(id) else { return false };
        let effects =
            l.tone.is_some() || l.colour.on || l.border.on || l.expression != crate::fills::Expression::Colour;
        if matches!(l.kind, LayerKind::Folder | LayerKind::Correction) || (l.kind == LayerKind::Raster && !effects) {
            return false;
        }
        let pixels = crate::compose::layer_picture(l, w, h, dpi);
        // a tone that took the layer's opacity in (Reflect layer opacity) shows whole from now on
        let reflected = l.tone.is_some_and(|t| t.reflect_opacity);
        let Some(l) = self.layer_mut(id) else { return false };
        if reflected {
            l.opacity = 1.0;
        }
        l.pixels = pixels;
        l.kind = LayerKind::Raster;
        l.strokes.clear();
        l.text = None;
        l.balloons.clear();
        l.streams = None;
        l.material = None;
        l.gradient = None;
        l.foil = None;
        l.tone = None;
        l.colour.on = false;
        l.border.on = false;
        l.expression = crate::fills::Expression::Colour;
        l.expression_kept = false;
        true
    }

    /// Raster layer `id`'s grey or black and white expression stored in its pixels for good. False
    /// for other layers, the colour expression or one already stored.
    pub fn keep_expression(&mut self, id: LayerId) -> bool {
        let Some(l) = self.layer_mut(id) else { return false };
        if l.kind != LayerKind::Raster || l.expression == crate::fills::Expression::Colour || l.expression_kept {
            return false;
        }
        let expression = l.expression;
        for (tx, ty) in l.pixels.tiles_in(l.pixels.bounds()).collect::<Vec<_>>() {
            if l.pixels.tile(tx, ty).is_none() {
                continue;
            }
            let Some(tile) = l.pixels.tile_mut(tx, ty) else { continue };
            for p in tile.px.as_chunks_mut::<4>().0 {
                let shown = expression.apply(p.map(|v| f32::from(v) / 255.0));
                *p = shown.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
        l.pixels.drop_clear_tiles();
        l.expression_kept = true;
        true
    }

    /// Layer `id`'s mask worked into its pixels and taken away: a raster layer of what showed
    /// (whatever it was, as the manual says), its effects kept. False without a mask.
    pub fn apply_mask(&mut self, id: LayerId) -> bool {
        let (w, h) = (self.width, self.height);
        let Some(l) = self.layer(id) else { return false };
        let Some(mask) = l.mask.clone() else { return false };
        if matches!(l.kind, LayerKind::Folder | LayerKind::Correction) {
            return false;
        }
        let mut plain = l.clone();
        plain.tone = None;
        plain.colour.on = false;
        plain.border.on = false;
        plain.expression = crate::fills::Expression::Colour;
        plain.mask = None;
        let mut pixels = crate::compose::layer_picture(&plain, w, h, self.dpi);
        if mask.enabled {
            for (tx, ty) in pixels.tiles_in(pixels.bounds()).collect::<Vec<_>>() {
                if pixels.tile(tx, ty).is_none() {
                    continue;
                }
                let hidden = mask.hidden.tile(tx, ty).cloned();
                let Some(hidden) = hidden else { continue };
                let Some(tile) = pixels.tile_mut(tx, ty) else { continue };
                for (p, m) in tile.px.as_chunks_mut::<4>().0.iter_mut().zip(hidden.px.as_chunks::<4>().0) {
                    let keep = 255 - u32::from(m[3]);
                    *p = p.map(|v| ((u32::from(v) * keep + 127) / 255) as u8);
                }
            }
            pixels.drop_clear_tiles();
        }
        let Some(l) = self.layer_mut(id) else { return false };
        l.pixels = pixels;
        l.kind = LayerKind::Raster;
        l.strokes.clear();
        l.text = None;
        l.gradient = None;
        l.foil = None;
        l.mask = None;
        true
    }
}

/// The topmost of `layers` showing something drawn at canvas pixel (`x`, `y`), each looked at where
/// its keys and its folders' have moved it (`outer`: the folders' holding them).
fn drawn_at(layers: &[Layer], x: u32, y: u32, outer: Option<crate::geom::Affine>) -> Option<LayerId> {
    for l in layers.iter().rev().filter(|l| l.shows()) {
        let map = crate::motion::joined(l.moved, outer);
        if l.is_folder() {
            if let Some(id) = drawn_at(&l.children, x, y, map) {
                return Some(id);
            }
            continue;
        }
        // the pixel of its own picture that shows there (none: off it)
        let at = match map {
            None => Some((x, y)),
            Some(m) => m.inverse().and_then(|back| {
                let p = back.apply(crate::geom::Vec2::new(x as f32 + 0.5, y as f32 + 0.5));
                (p.x >= 0.0 && p.y >= 0.0).then_some((p.x as u32, p.y as u32))
            }),
        };
        let drawn = match l.kind {
            LayerKind::Fill | LayerKind::Gradient => true,
            LayerKind::Correction | LayerKind::Folder => false,
            _ => at.is_some_and(|(x, y)| l.pixels.pixel(x, y)[3] > 0),
        };
        let mask = l.mask.as_ref().filter(|m| m.enabled);
        if drawn && mask.is_none_or(|m| at.is_none_or(|(x, y)| m.hidden.pixel(x, y)[3] < 255)) {
            return Some(l.id);
        }
    }
    None
}

impl Document {
    /// The layer a clipped layer `id` sits on: the nearest under it in its folder without the
    /// clip flag.
    pub fn clip_base(&self, id: LayerId) -> Option<&Layer> {
        let mut at = self.below(id)?;
        while at.clip {
            at = self.below(at.id)?;
        }
        Some(at)
    }

    /// The layer under `id` in its folder (none at the bottom).
    pub fn below(&self, id: LayerId) -> Option<&Layer> {
        let p = self.place(id)?;
        let i = p.index.checked_sub(1)?;
        match p.parent {
            None => self.layers.get(i),
            Some(f) => self.layer(f)?.children.get(i),
        }
    }

    /// Layers `ids` merged into one raster layer of what they show together (each by its
    /// opacity, mode, mask, clipping and effects, worked into the pixels: measured, the canvas
    /// looks the same), with the paper too when `paper`. It takes `keep`'s place and name, 100 %
    /// Normal, its other flags; the others go. False when fewer than two layers (or than one, with
    /// the paper) are there to merge, or `keep` isn't among them.
    pub fn merge(&mut self, ids: &[LayerId], keep: LayerId, paper: bool) -> bool {
        let (w, h, dpi) = (self.width, self.height, self.dpi);
        // bottom first, as the tree has them; a folder's layers come with it
        let order: Vec<LayerId> = self
            .all()
            .into_iter()
            .map(|l| l.id)
            .filter(|id| ids.contains(id))
            .filter(|id| !ids.iter().any(|f| *f != *id && self.is_within(*id, *f)))
            .collect();
        // layers all clipped to one layer that isn't merged: what they make stays clipped to it
        let base = |id: &LayerId| {
            let base = self.layer(*id).filter(|l| l.clip).and_then(|_| self.clip_base(*id)).map(|b| b.id);
            base.filter(|b| !order.contains(b))
        };
        let clipped_to = order.first().and_then(base).filter(|b| order.iter().all(|id| base(id) == Some(*b)));
        if !order.contains(&keep) || order.len() + usize::from(paper && self.paper.shows()) < 2 {
            return false;
        }
        let mut list: Vec<Layer> = Vec::new();
        for id in &order {
            let Some(mut l) = self.layer(*id).cloned() else { continue };
            // a layer clipped to one left out shows on its own, not cut to another of the merged
            l.clip = l.clip && base(id).is_none() && !list.is_empty();
            list.push(l);
        }
        // the paper goes under them as a fill of its colour, and its row goes (measured)
        if paper && self.paper.shows() {
            list.insert(0, self.paper_layer());
            self.paper = Paper { colour: self.paper.colour, ..Paper::NONE };
        }
        let pixels = crate::compose::compose_layers(&list, w, h, dpi);
        for id in &order {
            if *id != keep {
                let _ = self.take(*id);
            }
        }
        let Some(l) = self.layer_mut(keep) else { return false };
        let name = std::mem::take(&mut l.name);
        let mut merged = Layer::new(l.id, name, LayerKind::Raster, w, h);
        merged.pixels = pixels;
        merged.visible = true;
        merged.locked = l.locked;
        merged.reference = l.reference;
        merged.draft = l.draft;
        // (with the paper under them they aren't cut to a layer's paint any more)
        merged.clip = clipped_to.is_some() && !paper;
        *l = merged;
        // what their keys did is in the picture now
        self.drop_keys(&order);
        true
    }

    /// What layer `upper` merged into `lower` under it stays when it can still be edited: vector lines
    /// onto lines, balloons and texts together with a balloon among them (read), where neither has a
    /// mask, an effect or an opacity to work in and the upper lies on it by Normal (GUESS: else the
    /// picture would change); none: a raster layer.
    fn joined_kind(upper: &Layer, lower: &Layer) -> Option<LayerKind> {
        let bare = |l: &Layer| {
            crate::compose::plain(l)
                && l.shown_opacity() >= 1.0
                && l.mask.as_ref().is_none_or(|m| !m.enabled)
                && l.moved.is_none()
                && !l.keyed
        };
        let on_top = upper.blend == LayerBlend::Mode(BlendMode::Normal) && (lower.clip || !upper.clip);
        if !(bare(upper) && bare(lower) && on_top) {
            return None;
        }
        match (upper.kind, lower.kind) {
            (LayerKind::Vector, LayerKind::Vector) => Some(LayerKind::Vector),
            (LayerKind::Balloon, LayerKind::Balloon | LayerKind::Text) | (LayerKind::Text, LayerKind::Balloon) => {
                Some(LayerKind::Balloon)
            }
            _ => None,
        }
    }

    /// Layer `id` merged into the one under it (Merge with layer below): the lower's name, blending
    /// mode, clip, transparency lock, reference mark and palette colour stay (read), at 100 %
    /// (measured), the rulers of both on it (read); lines, balloons and texts as
    /// [`Document::joined_kind`]. The lower's mask is worked into its picture first, or with
    /// `keep_mask` stays a mask, over the two (read).
    pub fn merge_down(&mut self, id: LayerId, keep_mask: bool) -> bool {
        let (Some(upper), Some(lower)) = (self.layer(id).cloned(), self.below(id).cloned()) else { return false };
        let into = lower.id;
        if let Some(kind) = Document::joined_kind(&upper, &lower) {
            let _ = self.take(id);
            let Some(l) = self.layer_mut(into) else { return false };
            l.kind = kind;
            l.strokes.extend(upper.strokes);
            l.balloons.extend(upper.balloons);
            l.rulers.extend(upper.rulers);
            // the texts in their order, the last the layer's own
            l.texts.extend(l.text.take());
            l.texts.extend(upper.texts);
            l.text = upper.text.or_else(|| l.texts.pop());
            self.drop_keys(&[id]);
            self.redraw(into);
            return true;
        }
        let mask = if keep_mask { self.layer_mut(into).and_then(|l| l.mask.take()) } else { None };
        let done = self.merge(&[into, id], into, false);
        let Some(l) = self.layer_mut(into) else { return done };
        if mask.is_some() {
            l.mask = mask;
        }
        if done {
            if let LayerBlend::Mode(_) = lower.blend {
                l.blend = lower.blend;
            }
            l.clip = lower.clip;
            l.lock_alpha = lower.lock_alpha;
            l.palette = lower.palette;
            l.palette_in_folder = lower.palette_in_folder;
            l.palette_on_canvas = lower.palette_on_canvas;
            l.rulers = lower.rulers;
            l.rulers.extend(upper.rulers);
        }
        done
    }

    /// Takes layer `id` out wherever it is (the last raster layer too: the caller keeps another).
    fn take(&mut self, id: LayerId) -> Option<Layer> {
        let place = self.place(id)?;
        let list = self.list_mut(place.parent)?;
        (place.index < list.len()).then(|| list.remove(place.index))
    }

    /// Layer `id`'s drawing moved by whole pixels (`dx`, `dy`) (the object tool's drag on a
    /// raster layer): its picture and a linked mask together; with the mask unlinked, only the
    /// one worked on (`mask`) moves (measured).
    pub fn shift_pixels(&mut self, id: LayerId, from: &Layer, dx: i32, dy: i32, mask: bool) -> bool {
        let Some(l) = self.layer_mut(id) else { return false };
        let linked = from.mask.as_ref().is_none_or(|m| m.linked);
        if linked || !mask {
            l.pixels = from.pixels.shifted(dx, dy);
            // a tone's dots go with the drawing
            if let (Some(t), Some(was)) = (l.tone.as_mut(), from.tone.as_ref()) {
                t.origin = (was.origin.0.saturating_add(dx), was.origin.1.saturating_add(dy));
            }
        }
        if (linked || mask)
            && let (Some(m), Some(was)) = (l.mask.as_mut(), from.mask.as_ref())
        {
            m.hidden = was.hidden.shifted(dx, dy);
        }
        true
    }

    /// Layer `id` as `from` had it, moved by whole pixels (`dx`, `dy`) as [`Document::shift_whole`]
    /// does; what a folder holds stays.
    pub fn shift_own(&mut self, id: LayerId, from: &Layer, dx: i32, dy: i32) -> bool {
        let Some(l) = self.layer_mut(id) else { return false };
        let held = std::mem::take(&mut l.children);
        *l = Layer { children: Vec::new(), ..from.clone() };
        self.shift_whole(id, dx, dy);
        if let Some(l) = self.layer_mut(id) {
            l.children = held;
        }
        true
    }

    /// Layer `id` moved whole by whole pixels (`dx`, `dy`): its picture, the shapes it keeps (lines,
    /// text, balloons, rulers, frames, a gradient's ends), its linked masks and tone, and all a folder
    /// holds. What its shapes draw is drawn again. An unlinked mask stays.
    pub fn shift_whole(&mut self, id: LayerId, dx: i32, dy: i32) -> bool {
        fn pictures(l: &mut Layer, dx: i32, dy: i32) {
            l.pixels = l.pixels.shifted(dx, dy);
            if let Some(m) = l.mask.as_mut().filter(|m| m.linked) {
                m.hidden = m.hidden.shifted(dx, dy);
            }
            if let Some(t) = l.tone.as_mut() {
                t.origin = (t.origin.0.saturating_add(dx), t.origin.1.saturating_add(dy));
            }
            // (the focus moved off its reference's middle, which the canvas's changes leave)
            if let Some(f) = l.streams.as_mut().and_then(|s| s.focus.as_mut()) {
                *f = *f + crate::geom::Vec2::new(dx as f32, dy as f32);
            }
            for c in &mut l.children {
                pictures(c, dx, dy);
            }
        }
        let size = (self.width, self.height);
        let Some(l) = self.layer_mut(id) else { return false };
        pictures(l, dx, dy);
        let shift = |p: crate::geom::Vec2| crate::geom::Vec2::new(p.x + dx as f32, p.y + dy as f32);
        crate::canvas::map_shapes(std::slice::from_mut(l), &shift, 1.0);
        crate::canvas::map_spaces(std::slice::from_mut(l), size, &shift, 1.0);
        let (mut drawn, mut frames) = (Vec::new(), Vec::new());
        visit(std::slice::from_ref(l), 0, &mut |_, l| {
            if l.frame.is_some() {
                frames.push(l.id);
            } else if l.kind.drawn() {
                drawn.push(l.id);
            }
        });
        for id in drawn {
            self.redraw(id);
        }
        for id in frames {
            self.refresh_frame(id);
        }
        true
    }

    /// The box of what layer `id` shows of its picture on the canvas: what is drawn where its mask (when
    /// on) shows it, what lies off the canvas too without one; a layer that covers everything (a fill, a
    /// gradient, a correction) by its mask's shown part alone, none without one. A folder's is the box
    /// round what its layers show, cut to its own mask's. None when nothing shows.
    pub fn shown_box(&self, id: LayerId) -> Option<IRect> {
        self.layer(id).and_then(|l| self.box_of(l))
    }

    fn box_of(&self, l: &Layer) -> Option<IRect> {
        let mask = l.mask.as_ref().filter(|m| m.enabled);
        let whole = l.covers_all() || l.kind == LayerKind::Correction;
        let held = || {
            let shown = l.children.iter().filter(|c| c.visible);
            shown.filter_map(|c| self.box_of(c)).fold(l.pixels.whole_bounds(), IRect::union)
        };
        let b = match (l.kind, mask) {
            // (a frame folder's: its border line and the inside its mask shows)
            (LayerKind::Folder, Some(m)) if l.frame.is_some() => {
                l.pixels.whole_bounds().union(shown_part(&m.hidden, None))
            }
            (LayerKind::Folder, Some(m)) => held().intersect(shown_part(&m.hidden, None)),
            (LayerKind::Folder, None) => held(),
            (_, Some(m)) => shown_part(&m.hidden, (!whole).then_some(&l.pixels)),
            _ if whole => IRect::EMPTY,
            _ => l.pixels.whole_bounds(),
        };
        (!b.is_empty()).then_some(b)
    }

    /// The paper as a layer of its own: a fill of its colour (what merging takes in).
    fn paper_layer(&self) -> Layer {
        let mut under = Layer::new(0, String::new(), LayerKind::Fill, self.width, self.height);
        under.fill = self.paper.colour.with_alpha(1.0);
        under
    }

    /// Whether layer `id`'s picture can go into the layer under it: both raster layers, or both
    /// vector layers, neither locked (measured: greyed over the paper).
    pub fn can_transfer_down(&self, id: LayerId) -> bool {
        let (Some(l), Some(b)) = (self.layer(id), self.below(id)) else { return false };
        l.kind == b.kind && matches!(l.kind, LayerKind::Raster | LayerKind::Vector) && !l.fixed() && !b.fixed()
    }

    /// Layer `id`'s picture moved into the layer under it, drawn there as it showed (by its
    /// opacity, mode, mask and effects; a vector layer's lines added to the lower's); the layer
    /// stays, empty, with its settings (measured).
    pub fn transfer_down(&mut self, id: LayerId) -> bool {
        if !self.can_transfer_down(id) {
            return false;
        }
        let (w, h, dpi) = (self.width, self.height, self.dpi);
        let (Some(mut upper), Some(lower)) = (self.layer(id).cloned(), self.below(id).cloned()) else { return false };
        let lower_id = lower.id;
        if upper.kind == LayerKind::Vector {
            let Some(b) = self.layer_mut(lower_id) else { return false };
            b.strokes.extend(upper.strokes.iter().cloned());
            if let Some(u) = self.layer_mut(id) {
                u.strokes.clear();
            }
            self.redraw(lower_id);
            self.redraw(id);
            return true;
        }
        // the lower's own picture, then the upper as it shows over it; both clipped to a layer under
        // them, the upper isn't cut to the lower (which stays clipped)
        upper.clip &= !lower.clip;
        let mut base = Layer::new(0, String::new(), LayerKind::Raster, w, h);
        base.pixels = lower.pixels.clone();
        let pixels = crate::compose::compose_layers(&[base, upper], w, h, dpi);
        if let Some(b) = self.layer_mut(lower_id) {
            b.pixels = pixels;
        }
        if let Some(u) = self.layer_mut(id) {
            u.pixels = Raster::new(w, h);
        }
        true
    }

    /// A new folder in the place of the topmost of layers `ids`, holding them all in their order
    /// (Layer › Create folder and insert layer: measured); its id. None when no layer moves or
    /// the folders would nest too deep.
    pub fn group(&mut self, ids: &[LayerId]) -> Option<LayerId> {
        // bottom first as the tree has them; a layer inside another one moved goes with it
        let order: Vec<LayerId> = self
            .all()
            .into_iter()
            .map(|l| l.id)
            .filter(|id| ids.contains(id))
            .filter(|id| !ids.iter().any(|f| *f != *id && self.is_within(*id, *f)))
            .collect();
        let top = *order.last()?;
        let parent = self.place(top)?.parent;
        let inner = order.iter().map(|id| self.inner_depth(*id)).max().unwrap_or(0);
        if self.depth_of(parent) + 1 + inner > MAX_DEPTH {
            return None;
        }
        let folder = self.make(LayerKind::Folder);
        let fid = folder.id;
        let place = self.place(top)?;
        let list = self.list_mut(place.parent)?;
        list.insert((place.index + 1).min(list.len()), folder);
        for id in order {
            let layer = self.take(id)?;
            self.layer_mut(fid)?.children.push(layer);
        }
        Some(fid)
    }

    /// What every shown layer and the paper show, as one picture.
    fn shown_picture(&self) -> Raster {
        let mut list: Vec<Layer> = self.layers.iter().filter(|l| l.visible).cloned().collect();
        if self.paper.shows() {
            list.insert(0, self.paper_layer());
        }
        if let Some(first) = list.first_mut() {
            first.clip = false;
        }
        crate::compose::compose_layers(&list, self.width, self.height, self.dpi)
    }

    /// A new raster layer of what every shown layer and the paper show, just above layer
    /// `above`, named after it with the next free number from 2 ("Layer 2 2"); the layers stay
    /// (measured: Layer › Merge visible to new layer). Its id.
    pub fn merge_visible_to_new(&mut self, above: LayerId) -> Option<LayerId> {
        let base = self.layer(above)?.name.clone();
        let pixels = self.shown_picture();
        let mut names = Vec::new();
        visit(&self.layers, 0, &mut |_, l| names.push(l.name.clone()));
        let n = (2..).find(|n| !names.contains(&format!("{base} {n}"))).unwrap_or(2);
        let mut l = self.make(LayerKind::Raster);
        l.name = format!("{base} {n}");
        l.pixels = pixels;
        Some(self.place_above(Some(above), l))
    }

    /// Every shown layer and the paper made one raster layer "Layer 1", 100 % Normal; hidden
    /// layers go, and the paper's row (measured: Layer › Flatten image). Its id.
    pub fn flatten(&mut self) -> LayerId {
        let pixels = self.shown_picture();
        let mut l = self.make(LayerKind::Raster);
        l.name = "Layer 1".to_owned();
        l.pixels = pixels;
        let id = l.id;
        self.layers = vec![l];
        for t in self.animation.iter_mut().flat_map(|a| &mut a.timelines) {
            t.keyed.clear();
        }
        self.paper = Paper { colour: self.paper.colour, ..Paper::NONE };
        id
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
    fn a_grey_canvas_makes_its_raster_and_vector_layers_grey() {
        // the official help: new raster and vector layers take the canvas's basic expression colour
        let mut d = Document::expressed(16, 16, 72, Expression::Grey);
        assert_eq!(d.basic, Expression::Grey);
        assert_eq!(d.layers.first().map(|l| l.expression), Some(Expression::Grey), "the first layer");
        let raster = d.add_layer();
        let vector = d.add_above(Some(raster), LayerKind::Vector);
        let folder = d.add_above(Some(vector), LayerKind::Folder);
        let expressed = |d: &Document, id| d.layer(id).map(|l| l.expression);
        assert_eq!(expressed(&d, raster), Some(Expression::Grey));
        assert_eq!(expressed(&d, vector), Some(Expression::Grey));
        assert_eq!(expressed(&d, folder), Some(Expression::Colour), "only raster and vector layers");
        let mono = Document::expressed(16, 16, 72, Expression::from_index(2));
        assert!(matches!(mono.layers.first().map(|l| l.expression), Some(Expression::Mono { .. })));
        let plain = Document::new(16, 16, 72);
        assert_eq!(
            (plain.basic, plain.layers.first().map(|l| l.expression)),
            (Expression::Colour, Some(Expression::Colour))
        );
    }

    #[test]
    fn a_layer_moves_whole_with_its_linked_mask_and_what_it_holds() {
        let mut d = Document::new(64, 64, 72);
        let folder = d.add_above(None, LayerKind::Folder);
        let id = d.add_layer();
        let square = |r: &mut Raster, x0: i32, x1: i32| {
            for y in 8..16 {
                (x0..x1).for_each(|x| r.set_pixel_at(x, y, [9, 9, 9, 255]));
            }
        };
        let l = d.layer_mut(id).unwrap();
        square(&mut l.pixels, 8, 24);
        let mut mask = Mask::clear(64, 64);
        // its right half hidden
        square(&mut mask.hidden, 16, 24);
        l.mask = Some(mask);
        assert_eq!(d.shown_box(id), Some(IRect::new(8, 8, 16, 16)), "what the mask hides doesn't count");
        assert!(d.shift_whole(id, 10, 4));
        assert_eq!(d.shown_box(id), Some(IRect::new(18, 12, 26, 20)));
        // an unlinked mask stays
        d.layer_mut(id).unwrap().mask.as_mut().unwrap().linked = false;
        let hidden = d.layer(id).unwrap().mask.as_ref().unwrap().hidden.painted_bounds();
        assert!(d.shift_whole(id, -10, 0));
        let l = d.layer(id).unwrap();
        assert_eq!(l.mask.as_ref().unwrap().hidden.painted_bounds(), hidden);
        assert_eq!(l.pixels.painted_bounds(), IRect::new(8, 12, 24, 20));
        assert_eq!(d.shown_box(folder), None, "nothing in it");
        assert!(!d.shift_whole(9999, 1, 1));
    }

    #[test]
    fn a_grey_canvas_stays_grey_cropped_resized_resampled_and_turned() {
        let d = Document::expressed(16, 12, 72, Expression::Grey);
        let kept = [
            d.cropped(IRect::new(2, 2, 10, 10)),
            crate::canvas::resized(&d, 20, 20, (1, 1)),
            crate::canvas::resampled(&d, 8, 6, 36, crate::transform::Interp::Bilinear),
            crate::canvas::turned(&d, crate::canvas::Turn::Clockwise),
        ];
        for (i, mut k) in kept.into_iter().enumerate() {
            assert_eq!(k.basic, Expression::Grey, "{i}");
            let id = k.add_layer();
            assert_eq!(k.layer(id).map(|l| l.expression), Some(Expression::Grey), "{i}: a new layer after");
        }
    }

    #[test]
    fn palette_colours_show_on_folders_and_over_the_canvas_as_set() {
        let mut d = Document::new(40, 30, 72);
        let a = d.add_layer();
        let b = d.add_layer();
        let folder = d.group(&[a, b]).unwrap();
        assert_eq!(d.layer(folder).unwrap().shown_palette(), None);
        // a colour shows on its folder only when set to (the uppermost one's)
        d.layer_mut(a).unwrap().palette = Some(0xFF5A5A);
        d.layer_mut(b).unwrap().palette = Some(0x7878FF);
        assert_eq!(d.layer(folder).unwrap().shown_palette(), None);
        d.layer_mut(a).unwrap().palette_in_folder = true;
        assert_eq!(d.layer(folder).unwrap().shown_palette(), Some(0xFF5A5A));
        d.layer_mut(b).unwrap().palette_in_folder = true;
        assert_eq!(d.layer(folder).unwrap().shown_palette(), Some(0x7878FF));
        // the folder's own colour stays
        d.layer_mut(folder).unwrap().palette = Some(0x96FF96);
        assert_eq!(d.layer(folder).unwrap().shown_palette(), Some(0x96FF96));
        // over the canvas: the uppermost shown layer's
        assert_eq!(d.canvas_palette(), None);
        d.layer_mut(a).unwrap().palette_on_canvas = true;
        assert_eq!(d.canvas_palette(), Some(0xFF5A5A));
        d.layer_mut(b).unwrap().palette_on_canvas = true;
        assert_eq!(d.canvas_palette(), Some(0x7878FF));
        d.layer_mut(b).unwrap().visible = false;
        assert_eq!(d.canvas_palette(), Some(0xFF5A5A));
    }

    #[test]
    fn a_new_document_has_white_paper_and_one_clear_layer() {
        let d = Document::new(DEFAULT_SIZE.0, DEFAULT_SIZE.1, DEFAULT_DPI);
        assert_eq!((d.width, d.height, d.dpi), (1600, 1200, 72));
        assert_eq!(d.paper, Paper::WHITE);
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
    fn delete_leaves_a_layer_or_the_paper_and_takes_the_paper_too() {
        // measured: Delete lit while the canvas has more than one layer, the paper counted
        let mut d = Document::new(40, 30, DEFAULT_DPI);
        let one = d.layers[0].id;
        // one layer over the paper: either can go (measured); the layer gone, the paper alone stays
        assert!(d.can_delete(PAPER));
        assert!(d.can_delete(one) && d.delete(one));
        assert!(d.layers.is_empty() && d.paper.present);
        assert!(!d.can_delete(PAPER) && !d.delete(PAPER));
        // a new layer with the paper chosen goes just above it, at the bottom
        let top = d.add_above(None, LayerKind::Raster);
        let low = d.add_above(Some(PAPER), LayerKind::Raster);
        assert_eq!(d.layers.iter().map(|l| l.id).collect::<Vec<_>>(), vec![low, top]);
        // the paper can go while a layer is left; then the last layer stays
        assert!(d.delete(low) && d.can_delete(PAPER) && d.delete(PAPER));
        assert!(!d.paper.present && !d.paper.shows() && d.paper.colour == Rgba::WHITE);
        assert!(!d.can_delete(top) && !d.delete(top) && d.layers.len() == 1);
        // a layer in a folder can go, leaving the folder; the folder alone can't
        let folder = d.add_above(Some(top), LayerKind::Folder);
        assert!(d.delete(top));
        let inner = d.add_above(None, LayerKind::Raster);
        assert!(d.shift(inner, false) && d.place(inner).is_some_and(|p| p.parent == Some(folder)));
        assert!(d.can_delete(inner) && !d.can_delete(folder));
        // no such layer: nothing
        assert!(!d.can_delete(999) && !d.delete(999));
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
    fn copies_are_named_after_their_layer_and_duplicates_keep_its_settings() {
        // measured: "Layer 1 Copy", then "Layer 1 Copy 2", "Layer 1 Copy 3"
        let mut d = Document::new(64, 64, 72);
        let one = d.layers[0].id;
        d.layer_mut(one).unwrap().opacity = 0.5;
        d.layer_mut(one).unwrap().pixels.set_pixel(1, 1, [9, 9, 9, 255]);
        assert_eq!(d.copy_name("Layer 1", CopyNaming::Copy), "Layer 1 Copy");
        let a = d.duplicate(one, CopyNaming::Copy).unwrap();
        let b = d.duplicate(one, CopyNaming::Copy).unwrap();
        let (la, lb) = (d.layer(a).unwrap(), d.layer(b).unwrap());
        assert_eq!((la.name.as_str(), lb.name.as_str()), ("Layer 1 Copy", "Layer 1 Copy 2"));
        assert!(la.opacity == 0.5 && la.pixels.pixel(1, 1) == [9, 9, 9, 255]);
        // each copy right above the layer copied (the newest nearest it), with ids of its own
        let names: Vec<&str> = d.listed().into_iter().map(|(_, l)| l.name.as_str()).collect();
        assert_eq!(names, ["Layer 1 Copy", "Layer 1 Copy 2", "Layer 1"]);
        let folder = d.add_above(Some(one), LayerKind::Folder);
        let inner = d.add_above(Some(folder), LayerKind::Raster);
        assert!(d.move_to(inner, folder, Drop::Into));
        let copy = d.duplicate(folder, CopyNaming::Copy).unwrap();
        let ids: Vec<LayerId> = d.layer(copy).unwrap().children.iter().map(|l| l.id).collect();
        assert!(ids.len() == 1 && ids[0] != inner && d.layer(ids[0]).is_some());
        assert_eq!(d.copy_name("Layer 1 Copy", CopyNaming::Copy), "Layer 1 Copy Copy");
    }

    #[test]
    fn copies_take_a_number_or_keep_the_name_when_asked() {
        // measured: "Layer 1 2", its copy "Layer 1 2 2", "Layer 1" again "Layer 1 3"; kept: the same name
        let mut d = Document::new(64, 64, 72);
        let one = d.layers[0].id;
        let a = d.duplicate(one, CopyNaming::Number).unwrap();
        let b = d.duplicate(a, CopyNaming::Number).unwrap();
        let c = d.duplicate(one, CopyNaming::Number).unwrap();
        let named = |d: &Document, id| d.layer(id).map(|l| l.name.clone()).unwrap_or_default();
        assert_eq!([named(&d, a), named(&d, b), named(&d, c)], ["Layer 1 2", "Layer 1 2 2", "Layer 1 3"]);
        let names: Vec<&str> = d.listed().into_iter().map(|(_, l)| l.name.as_str()).collect();
        assert_eq!(names, ["Layer 1 2 2", "Layer 1 2", "Layer 1 3", "Layer 1"]);
        let kept = d.duplicate(c, CopyNaming::Keep).unwrap();
        assert_eq!(named(&d, kept), "Layer 1 3");
        assert_eq!(d.layers.iter().filter(|l| l.name == "Layer 1 3").count(), 2);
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

    #[test]
    fn lines_and_tones_make_a_folder_of_outline_tones_and_white_over_the_hidden_layer() {
        let mut d = Document::new(20, 4, 72);
        let id = d.layers[0].id;
        if let Some(l) = d.layer_mut(id) {
            for y in 0..4 {
                for x in 0..20 {
                    let g = [30, 100, 160, 255][(x / 5) as usize];
                    l.pixels.set_pixel(x, y, [g, g, g, 255]);
                }
            }
        }
        let s = crate::linetone::LineTone::default();
        let folder = d.add_lines_and_tones(id, &s).expect("a folder");
        // measured: above the layer, named after it, the layer hidden
        assert_eq!(d.layers.iter().map(|l| l.id).collect::<Vec<_>>(), vec![id, folder]);
        assert!(!d.layers[0].visible);
        let f = &d.layers[1];
        assert_eq!((f.name.as_str(), f.kind, f.open), ("Layer 1 2", LayerKind::Folder, true));
        let names: Vec<&str> = f.children.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Fill 1", "Tone 1", "Tone 2", "Tone 3", "Outline 1"]);
        let [fill, t1, t2, t3, outline] = [0, 1, 2, 3, 4].map(|i| &f.children[i]);
        assert_eq!((fill.kind, fill.pixels.pixel(19, 3)), (LayerKind::Raster, [255; 4]));
        // the tones at 30 / 50 / 70 %, 60 lines per inch at 45 degrees, each shown on its band
        for (t, grey, shown) in [(t1, 0.7, 12), (t2, 0.5, 7), (t3, 0.3, 2)] {
            assert_eq!(t.kind, LayerKind::Fill);
            assert!((t.fill.r - grey).abs() < 1e-6, "{} {}", t.name, t.fill.r);
            assert_eq!(
                t.tone,
                Some(Tone {
                    frequency: 60.0,
                    angle: 45.0,
                    shape: crate::fills::ToneShape::Circle,
                    noise: crate::fills::Noise::default(),
                    origin: (0, 0),
                    reflect_opacity: true,
                })
            );
            let mask = t.mask.as_ref().expect("a mask");
            let hidden: Vec<u32> = (0..20).filter(|x| mask.hidden.pixel(*x, 1)[3] == 255).collect();
            assert_eq!(hidden.len(), 15, "{}", t.name);
            assert!(!hidden.contains(&shown));
        }
        // measured: Gray mode lines both pixels of a band edge, by the depth between the bands'
        // density greys (70 % | 50 %: 51 deep, darkness 214)
        let px = |x| outline.pixels.pixel(x, 1);
        assert_eq!((px(4), px(5), px(3), px(6)), ([0, 0, 0, 214], [0, 0, 0, 214], [0; 4], [0; 4]));
        // grayscale: grey fills with no tone; a folder can't be converted
        let g = d.add_lines_and_tones(id, &crate::linetone::LineTone { grayscale: true, ..s }).expect("again");
        let again = d.layer(g).expect("the second folder");
        assert_eq!(again.name, "Layer 1 2");
        assert!(again.children.iter().all(|l| l.tone.is_none()));
        assert_eq!(again.children.last().map(|l| l.name.as_str()), Some("Outline 2"));
        assert!(d.add_lines_and_tones(folder, &s).is_none());
    }
}
