//! The layer kinds kept as what they are beside raster and vector layers: text layers (their
//! texts as text), balloon layers (a text layer holding balloons, its texts standing in them),
//! frame folders (their frames, the mask and border lines drawn again from them), layer effects
//! (the border and the tone) and the layer colour. The writer's and the reader's parts for them.

use std::collections::HashMap;

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::{Document, Layer, LayerKind};
use craftstudiopaint_engine::dynamics::Effector;
use craftstudiopaint_engine::frames::FrameBorder;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::image_layer::ImageMaterial;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::subtool::AntiAliasing;
use craftstudiopaint_engine::text::TextBox;

use super::sqlite::Value;
use super::{Init, Plane, Rows, Writer, channel, col, comic, effects, read_channel, set, text, vector};

/// A frame folder's layer settings as the app writes them (read): its masking and selection
/// marks, how its mask and lines are drawn, its vector kind (3) and its frame colour's expression.
const FRAME_MASKING: i64 = 114;
const FRAME_SELECT: i64 = 768;
/// The fill styles' blending (read: a balloon's 31, a frame's 0).
const BALLOON_FILL: i64 = 31;
const FRAME_FILL: i64 = 0;

impl Writer {
    /// A list (a `VectorObjectList` row) of layer `layer` holding `data`; its MainId.
    pub(super) fn list_row(&mut self, layer: i64, data: Vec<u8>) -> i64 {
        let name = self.ids.chunk_name();
        self.chunks.push((name.clone(), data));
        let id = self.ids.take("VectorObjectList");
        self.vector_lists.push(vec![
            Value::Int(id),
            Value::Int(id),
            Value::Int(1),
            Value::Int(layer),
            Value::Blob(name.into_bytes()),
        ]);
        id
    }

    /// The number of a plain round brush style of `aa` (added when new).
    fn plain_style(&mut self, aa: AntiAliasing) -> u32 {
        let style = vector::Style {
            anti_aliasing: aa,
            hardness: 100.0,
            flow: 100.0,
            size: Effector::off(),
            opacity: Effector::off(),
            density: Effector::off(),
            size_in_out: None,
            density_in_out: None,
            plain: true,
        };
        self.style_base
            + match self.styles.iter().position(|s| *s == style) {
                Some(i) => i as u32 + 1,
                None => {
                    self.styles.push(style);
                    self.styles.len() as u32
                }
            }
    }

    /// The number of a fill style blending by `composite` (added when new).
    fn fill_style(&mut self, composite: i64) -> u32 {
        self.fill_base
            + match self.fill_styles.iter().position(|c| *c == composite) {
                Some(i) => i as u32 + 1,
                None => {
                    self.fill_styles.push(composite);
                    self.fill_styles.len() as u32
                }
            }
    }

    /// A 3D layer of ours keeps its space as JSON in a column of its own (other readers see the
    /// layer as its picture); another app's space is kept whole with its row.
    fn put_scene(&mut self, id: i64, l: &Layer) {
        if let Some(s) = l.scene.as_deref().filter(|s| !s.foreign) {
            let json = crate::scene_json::scene_json(s).to_string();
            self.put_extra(id, SCENE_COLUMN, "BLOB", Value::Blob(json.into_bytes()));
        }
    }

    fn put_extra(&mut self, id: i64, name: &'static str, kind: &'static str, v: Value) {
        self.extra.entry(id).or_default().push((name, kind, v));
    }

    /// What layer `l` (row `id`, its values in `row`) keeps beside its picture: a text layer's
    /// texts, a balloon layer's balloons and texts, a frame folder's frames (its mask and lines
    /// left for the app to draw again), its effects and its layer colour.
    pub(super) fn kind_columns(&mut self, doc: &Document, l: &Layer, id: i64, row: &mut [Value]) {
        let put = |row: &mut [Value], c: &str, v: i64| {
            if let Some(slot) = row.get_mut(col(c)) {
                *slot = Value::Int(v);
            }
        };
        match l.kind {
            LayerKind::Text | LayerKind::Balloon => {
                let balloons = l.kind == LayerKind::Balloon && !l.balloons.is_empty();
                // the balloons first (a text in one keeps its box about its middle as written)
                let mut middles: Vec<Option<Vec2>> = Vec::new();
                let mut list = 0;
                if balloons {
                    let style = self.plain_style(AntiAliasing::Middle);
                    let fill = self.fill_style(BALLOON_FILL);
                    let mut seed = || self.ids.random() as u32;
                    let (data, m) = comic::balloon_list(&l.balloons, style, fill, &mut seed);
                    middles = m;
                    list = self.list_row(id, data);
                }
                // each text in the balloon whose inside holds its middle (counted from 1 among the
                // balloons written)
                let mut texts: Vec<&TextBox> = l.texts.iter().collect();
                texts.extend(l.text.as_ref());
                let written: Vec<(usize, Vec2)> =
                    middles.iter().enumerate().filter_map(|(k, m)| m.map(|m| (k, m))).collect();
                let with: Vec<(TextBox, Option<(u32, Vec2)>)> = texts
                    .iter()
                    .map(|t| {
                        let [x0, y0, x1, y1] = t.bounds(doc.dpi);
                        let mid = Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                        let inside =
                            written.iter().position(|(k, _)| l.balloons.get(*k).is_some_and(|b| b.contains(mid)));
                        ((*t).clone(), inside.and_then(|n| written.get(n).map(|(_, m)| (n as u32 + 1, *m))))
                    })
                    .collect();
                for (name, kind, v) in text::columns(&with, doc.dpi, balloons) {
                    self.put_extra(id, name, kind, v);
                }
                if balloons {
                    // read: a balloon layer draws as 11, its picture's level and move as 0
                    put(row, "DrawToRenderOffscreenType", 11);
                    put(row, "DrawToRenderMipmapType", 0);
                    put(row, "MoveOffsetAndExpandType", 0);
                    put(row, "VectorNormalStrokeIndex", 0);
                    self.put_extra(id, "VectorNormalFillIndex", "INTEGER", Value::Int(0));
                    self.put_extra(id, "VectorNormalBalloonIndex", "INTEGER", Value::Int(list));
                    self.put_extra(id, "VectorNormalType", "INTEGER", Value::Int(1));
                    self.put_extra(id, "MixSubColorForEveryPlot", "INTEGER", Value::Int(1));
                } else {
                    // read: a text layer draws as 40, its level as 40, its move as 50
                    put(row, "DrawToRenderOffscreenType", 40);
                    put(row, "DrawToRenderMipmapType", 40);
                    put(row, "MoveOffsetAndExpandType", 50);
                }
            }
            LayerKind::Folder => {
                if let Some(f) = &l.frame {
                    self.frame_folder(id, f, row);
                }
            }
            LayerKind::Fill | LayerKind::Gradient => {
                // read: a fill or gradient layer draws as 60, its level 32, the rest 30
                for (c, v) in [
                    ("DrawToRenderOffscreenType", 60),
                    ("DrawToRenderMipmapType", 32),
                    ("MoveOffsetAndExpandType", 30),
                    ("FixOffsetAndExpandType", 30),
                    ("RenderBoundForLayerMoveType", 30),
                    ("SetRenderThumbnailInfoType", 30),
                    ("DrawRenderThumbnailType", 30),
                ] {
                    put(row, c, v);
                }
                let blob = match (&l.gradient, l.kind) {
                    (Some(g), LayerKind::Gradient) => {
                        // read: a gradient layer's colours mixed as set (1)
                        self.put_extra(id, "GradationFillColorMixingInfo", "INTEGER", Value::Int(1));
                        super::fills::gradient_blob(g)
                    }
                    // (a fill of the file read keeps its settings, its colour set)
                    _ => self
                        .source_value(l, "GradationFillInfo")
                        .and_then(|v| v.as_bytes().and_then(|old| super::fills::patched(old, l.fill)))
                        .unwrap_or_else(|| super::fills::blob(l.fill)),
                };
                self.put_extra(id, "GradationFillInfo", "BLOB", Value::Blob(blob));
                if let Some(v) = foil_value(l) {
                    self.put_extra(id, FOIL_COLUMN, "INTEGER", v);
                }
            }
            LayerKind::Image => {
                if let Some(m) = &l.material {
                    // read: an image material draws as 20, moves as 10; its own picture in a pyramid
                    // of one level at its size, its placing in a blob
                    for (c, v) in [
                        ("DrawToRenderOffscreenType", 20),
                        ("DrawToRenderMipmapType", 20),
                        ("MoveOffsetAndExpandType", 10),
                        ("FixOffsetAndExpandType", 10),
                        ("RenderBoundForLayerMoveType", 10),
                        ("SetRenderThumbnailInfoType", 10),
                    ] {
                        put(row, c, v);
                    }
                    let original = self.own_pyramid(id, &m.picture);
                    self.put_extra(id, "ResizableImageInfo", "BLOB", Value::Blob(material_blob(m)));
                    self.put_extra(id, "ResizableOriginalMipmap", "INTEGER", Value::Int(original));
                }
            }
            LayerKind::Model3D => self.put_scene(id, l),
            _ => {}
        }
        // a layer of the file read keeps the effects this app doesn't (its blob's other words), with
        // its border and tone switched off too
        let info = self
            .source_value(l, "LayerEffectInfo")
            .and_then(|v| v.as_bytes().and_then(|old| effects::patched(old, &l.border, l.tone.as_ref())));
        if l.border.on || l.tone.is_some() || info.is_some() {
            let info = info.unwrap_or_else(|| effects::blob(&l.border, l.tone.as_ref()));
            self.put_extra(id, "LayerEffectInfo", "BLOB", Value::Blob(info));
            for (c, v) in [
                ("EffectLayerRenderType", 10),
                ("EffectRenderType", 10),
                ("EffectReferAreaType", 10),
                ("EffectSetUpdateRectType", 10),
                ("LayerEffectAttached", 1),
                ("LayerEffectEdgeNewRender", 1),
            ] {
                let v = if l.border.on || l.tone.is_some() { Some(Value::Int(v)) } else { self.source_value(l, c) };
                if let Some(v) = v {
                    self.put_extra(id, c, "INTEGER", v);
                }
            }
        }
        if l.colour.on && !l.selection && l.kind != LayerKind::Folder {
            let (m, s) = (l.colour.main, l.colour.sub);
            put(row, "DrawColorEnable", 1);
            put(row, "DrawColorMainRed", channel(m.r));
            put(row, "DrawColorMainGreen", channel(m.g));
            put(row, "DrawColorMainBlue", channel(m.b));
            self.put_extra(id, "DrawColorSubRed", "INTEGER", Value::Int(channel(s.r)));
            self.put_extra(id, "DrawColorSubGreen", "INTEGER", Value::Int(channel(s.g)));
            self.put_extra(id, "DrawColorSubBlue", "INTEGER", Value::Int(channel(s.b)));
        }
    }

    /// A pyramid of one level holding `picture` at its own size (an image material's own picture);
    /// its id.
    fn own_pyramid(&mut self, layer: i64, picture: &Raster) -> i64 {
        let (w, h) = (picture.width(), picture.height());
        let off = self.offscreen(layer, Plane::Colour, w, h, Init::Clear, Some(super::colour_blocks(picture)));
        let info = self.ids.take("MipmapInfo");
        self.infos.push(vec![
            Value::Int(info),
            Value::Int(info),
            Value::Int(1),
            Value::Int(layer),
            Value::Real(100.0),
            Value::Int(off),
            Value::Int(0),
        ]);
        let id = self.ids.take("Mipmap");
        self.mipmaps.push(vec![
            Value::Int(id),
            Value::Int(id),
            Value::Int(1),
            Value::Int(layer),
            Value::Int(1),
            Value::Int(info),
        ]);
        id
    }

    /// A frame folder's frames in its balloon list, its mask and border lines as levels the app
    /// draws again (none stored), and the settings the app's frame folders carry (read).
    fn frame_folder(&mut self, id: i64, f: &FrameBorder, row: &mut [Value]) {
        let put = |row: &mut [Value], c: &str, v: i64| {
            if let Some(slot) = row.get_mut(col(c)) {
                *slot = Value::Int(v);
            }
        };
        let style = self.plain_style(AntiAliasing::None);
        let fill = self.fill_style(FRAME_FILL);
        let mut seed = || self.ids.random() as u32;
        let data = comic::frame_list(f, style, fill, &mut seed);
        let list = self.list_row(id, data);
        let mask = self.pyramid(id, Plane::Alpha, Init::Clear, None);
        let mask_thumb = self.thumbnail(id, None);
        let lines = self.pyramid(id, Plane::Colour, Init::Clear, None);
        put(row, "LayerLayerMaskMipmap", mask);
        put(row, "LayerLayerMaskThumbnail", mask_thumb);
        put(row, "LayerMasking", FRAME_MASKING);
        put(row, "LayerSelect", FRAME_SELECT);
        if let Some(Value::Int(v)) = row.get(col("LayerVisibility")).cloned() {
            put(row, "LayerVisibility", v | 2);
        }
        put(row, "SpecialRenderType", 14);
        put(row, "MoveOffsetAndExpandType", 40);
        put(row, "FixOffsetAndExpandType", 40);
        put(row, "VectorNormalStrokeIndex", 0);
        for (c, v) in [
            ("VectorNormalFillIndex", 0),
            ("VectorNormalBalloonIndex", list),
            ("VectorNormalType", 3),
            ("MixSubColorForEveryPlot", 1),
            ("DrawToMaskOffscreenType", 21),
            ("DrawToMaskMipmapType", 10),
            ("MaskBoundForLayerMoveType", 40),
            ("ComicFrameLineMipmap", lines),
            ("ComicFrameColorTypeIndex", 0),
            ("ComicFrameColorTypeBlackChecked", 1),
            ("ComicFrameColorTypeWhiteChecked", 1),
            ("RulerRange", 0),
        ] {
            self.put_extra(id, c, "INTEGER", Value::Int(v));
        }
    }
}

/// The shapes of layer row `row`'s balloon list.
pub(super) fn balloon_shapes(
    t: &Rows,
    row: &[Value],
    lists: &Rows,
    chunks: &HashMap<Vec<u8>, &[u8]>,
    offset: Vec2,
) -> Vec<comic::Shape> {
    let Some(list) = lists.main(t.int(row, "VectorNormalBalloonIndex")) else { return Vec::new() };
    let name = lists.get(list, "VectorData").and_then(Value::as_bytes);
    name.and_then(|n| chunks.get(n)).map_or_else(Vec::new, |data| comic::shapes(data, offset))
}

/// Whether layer row `row` is a text layer (balloon layers are).
pub(super) fn text_layer(t: &Rows, row: &[Value]) -> bool {
    t.int(row, "LayerFolder") & 1 == 0 && t.get(row, "TextLayerString").is_some_and(|v| *v != Value::Null)
}

/// Whether folder row `row` is a frame folder.
pub(super) fn frame_folder(t: &Rows, row: &[Value]) -> bool {
    t.int(row, "LayerFolder") & 1 == 1 && set(t, row, "ComicFrameLineMipmap")
}

/// The layer column holding a 3D layer's space of ours.
pub(super) const SCENE_COLUMN: &str = "CraftScene3D";

/// The layer column holding a foil layer's finish (ours: how the other apps keep it isn't known).
pub(super) const FOIL_COLUMN: &str = "CraftFoil";

/// What a foil layer is called in a file: the other apps know one by its name, a fill layer on top of
/// everything (read in their public help).
const FOIL_NAME: &str = "_SH Shiny Layer";

/// Layer `l`'s name as a file has it: a foil layer still called what we call one by [`FOIL_NAME`].
pub(super) fn file_name(l: &Layer) -> &str {
    if l.is_foil() && l.name == craftstudiopaint_engine::foil::NAME { FOIL_NAME } else { &l.name }
}

/// What [`FOIL_COLUMN`] holds for `l`: nothing where its name in the file says it all.
pub(super) fn foil_value(l: &Layer) -> Option<Value> {
    let finish = l.foil.filter(|_| l.is_foil())?;
    let told = finish == craftstudiopaint_engine::foil::Finish::Flat && file_name(l) == FOIL_NAME;
    (!told).then(|| Value::Int(finish.level()))
}

/// Makes fill layer `l`, read from row `row`, the foil layer the row says it is.
pub(super) fn read_foil(t: &Rows, row: &[Value], l: &mut Layer) {
    let ours = match t.get(row, FOIL_COLUMN) {
        Some(Value::Int(level)) => Some(craftstudiopaint_engine::foil::Finish::from_level(*level)),
        _ => None,
    };
    let named = l.name == FOIL_NAME;
    l.foil = ours.or(named.then(Default::default));
    if named {
        l.name = craftstudiopaint_engine::foil::NAME.to_owned();
    }
}

/// Layer row `row`'s space: ours read from its column; another app's 3D layer (its objects not
/// known) kept as a foreign space shown by its picture; none for other layers.
pub(super) fn read_scene(t: &Rows, row: &[Value]) -> Option<craftstudiopaint_engine::scene3d::Scene> {
    let ours = t
        .get(row, SCENE_COLUMN)
        .and_then(Value::as_bytes)
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok())
        .and_then(|v| crate::scene_json::scene_from(&v));
    ours.or_else(|| super::set(t, row, "FirstLayerObject").then(craftstudiopaint_engine::scene3d::Scene::foreign))
}

/// Reads what text layer row `row` keeps into `l` (a text layer, or a balloon layer when its list
/// holds balloons): its texts (the first its own, the others in its balloons) and balloons.
pub(super) fn read_text(t: &Rows, row: &[Value], shapes: &[comic::Shape], offset: Vec2, dpi: u32, l: &mut Layer) {
    let bytes = |c: &str| t.get(row, c).and_then(Value::as_bytes).unwrap_or_default();
    let string = match t.get(row, "TextLayerString") {
        Some(Value::Text(s)) => s.as_bytes(),
        _ => bytes("TextLayerString"),
    };
    let blocks = text::blocks(
        string,
        bytes("TextLayerAttributes"),
        bytes("TextLayerStringArray"),
        bytes("TextLayerAttributesArray"),
    );
    let middles = comic::middles(shapes);
    let mut texts: Vec<TextBox> =
        blocks.iter().map(|b| text::text_of(b, offset, dpi, &middles)).filter(|tb| !tb.text.is_empty()).collect();
    let balloons = comic::balloons(shapes);
    if balloons.is_empty() {
        l.kind = LayerKind::Text;
        l.text = texts.drain(..).next();
    } else {
        l.kind = LayerKind::Balloon;
        l.balloons = balloons;
        l.text = texts.pop();
        l.texts = texts;
    }
}

/// Reads a layer row's effects and layer colour into `l`.
pub(super) fn read_looks(t: &Rows, row: &[Value], l: &mut Layer) {
    if t.int(row, "LayerEffectAttached") != 0
        && let Some(b) = t.get(row, "LayerEffectInfo").and_then(Value::as_bytes)
    {
        let (border, tone) = effects::read(b);
        l.border = border;
        l.tone = tone;
    }
    if t.int(row, "DrawColorEnable") != 0 && t.int(row, "SelectAreaLayerInfo") == 0 {
        let c = |n: &str| read_channel(t.int(row, n));
        l.colour.on = true;
        l.colour.main = Rgba::new(c("DrawColorMainRed"), c("DrawColorMainGreen"), c("DrawColorMainBlue"), 1.0);
        if t.get(row, "DrawColorSubRed").is_some_and(|v| *v != Value::Null) {
            l.colour.sub = Rgba::new(c("DrawColorSubRed"), c("DrawColorSubGreen"), c("DrawColorSubBlue"), 1.0);
        }
    }
}

/// A frame folder's frames from its balloon list's shapes.
pub(super) fn read_frame(shapes: &[comic::Shape]) -> Option<FrameBorder> {
    comic::frames(shapes)
}

/// An image material layer's picture and placing, from its placing blob (its picture's size,
/// then at byte 120 where the picture's corners (0, 0), (w, 0), (0, h), (w, h) stand on the
/// layer, from the format's write-up) and its picture's own levels' full size: its middle, its
/// scale each way, its turn and whether it is mirrored down; none when the blob doesn't fit.
pub(super) fn read_material(blob: &[u8], picture: Raster, offset: Vec2) -> Option<ImageMaterial> {
    let (w, h) = (picture.width(), picture.height());
    // the blob's numbers big-endian (as the format's other blobs), else little-endian
    let word = |at: usize, big: bool| -> Option<u32> {
        let b: [u8; 4] = blob.get(at..at + 4)?.try_into().ok()?;
        Some(if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) })
    };
    let big = if word(32, true) == Some(w) && word(36, true) == Some(h) {
        true
    } else if word(32, false) == Some(w) && word(36, false) == Some(h) {
        false
    } else {
        return None;
    };
    let real = |at: usize| -> Option<f32> {
        let b: [u8; 8] = blob.get(at..at + 8)?.try_into().ok()?;
        let v = if big { f64::from_be_bytes(b) } else { f64::from_le_bytes(b) };
        v.is_finite().then_some(v as f32)
    };
    let point = |k: usize| -> Option<Vec2> { Some(Vec2::new(real(120 + 16 * k)?, real(128 + 16 * k)?) + offset) };
    let (p00, pw0, p0h, pwh) = (point(0)?, point(1)?, point(2)?, point(3)?);
    let (ex, ey) = (pw0 - p00, p0h - p00);
    if w == 0 || h == 0 || ex.length() < 1e-3 || ey.length() < 1e-3 {
        return None;
    }
    let angle = ex.y.atan2(ex.x);
    let (s, c) = angle.sin_cos();
    let mut m = ImageMaterial::new(picture, 0.0, 0.0);
    m.centre = (p00 + pwh) * 0.5;
    m.scale_x = ex.length() / w as f32 * 100.0;
    m.scale_y = ey.length() / h as f32 * 100.0;
    m.angle = angle.to_degrees();
    m.flip_y = ey.dot(Vec2::new(-s, c)) < 0.0;
    Some(m)
}

/// An image material's placing blob as the app writes one (read): eight words (120, 16, 4, 1, 0,
/// 0, 2, 2), its picture's size, its scale each way as a share (GUESS: mirrored a negative
/// share), its turn in degrees, its middle, its picture's middle, six words (3, 1, 0, 1, 0, 0),
/// then where the picture's corners (0, 0), (w, 0), (0, h), (w, h) stand; big-endian.
pub(super) fn material_blob(m: &ImageMaterial) -> Vec<u8> {
    let (w, h) = (m.picture.width(), m.picture.height());
    let mut out = Vec::with_capacity(184);
    for v in [120u32, 16, 4, 1, 0, 0, 2, 2, w, h] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    let sign = |f: bool| if f { -1.0 } else { 1.0 };
    let [tl, tr, br, bl] = m.corners();
    for v in [
        f64::from(m.scale_x / 100.0) * sign(m.flip_x),
        f64::from(m.scale_y / 100.0) * sign(m.flip_y),
        f64::from(m.angle),
        f64::from(m.centre.x),
        f64::from(m.centre.y),
        f64::from(w) / 2.0,
        f64::from(h) / 2.0,
    ] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in [3u32, 1, 0, 1, 0, 0] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for p in [tl, tr, bl, br] {
        out.extend_from_slice(&f64::from(p.x).to_be_bytes());
        out.extend_from_slice(&f64::from(p.y).to_be_bytes());
    }
    out
}
