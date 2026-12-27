//! Sub tool files (`.sut`): one drawing sub tool in a SQLite database of four tables, as the app
//! we match exports and imports them (measured): `Manager` (one row), `Node` (the sub tool: its
//! name, kind and icon), `Variant` (its settings, a column each, in two rows: the current ones and
//! a nearly empty one for the defaults, which an import takes from the current ones) and, when its
//! tip pictures or papers are materials, `MaterialFile` (each material's folder as a tar).
//!
//! A material's own picture is encrypted and is never opened: an import takes the plain thumbnail
//! the material's folder carries instead. The app we match takes no picture of ours as a material
//! (measured: a plain picture in a material's folder comes in empty), so an export writes a round
//! tip and no paper in their place for it, and our pictures in a table of their own beside the
//! others (measured: a table it doesn't know is passed over), which our import reads back. A sub
//! tool brought in from a file keeps that file's materials untouched and writes them back while its
//! pictures are still the ones it came with.

use std::collections::HashMap;
use std::sync::Arc;

use craftstudiopaint_engine::curve::Curve;
use craftstudiopaint_engine::dynamics::Effector;
use craftstudiopaint_engine::flood::ScaleMode;
use craftstudiopaint_engine::materials::{self, PaperPicture, TipPicture};
use craftstudiopaint_engine::optools::OpSettings;
use craftstudiopaint_engine::subtool::{
    AntiAliasing, AntiOverflow, BlendMode, BrushSettings, BrushTip, ColourJitter, ColourMixing, Correction, DualMode,
    Flip, Gap, InOutKind, Ink, JitterTarget, Length, Quality, Repeat, Spray, StabilizationMode, StrokeSettings,
    Texture, TextureMode, ToolKind,
};

use craftstudiopaint_engine::tools::SubTool;

use crate::clip::sqlite::{self, Table, Value};
use crate::clip::sqlitewrite::{self, NewTable};

/// The file name extension.
pub const EXTENSION: &str = "sut";

/// The settings tables' version the files carry (measured).
const VERSION: i64 = 145;

/// A sub tool read from a file: its name (the file's, as an import takes it: measured), what kind
/// of drawing tool it is, its icon's number and its settings (`op`: a selection, fill or gradient
/// tool's, which lays no strokes).
#[derive(Clone, Debug, PartialEq)]
pub struct SubToolFile {
    pub name: String,
    pub kind: ToolKind,
    pub icon: i32,
    pub settings: BrushSettings,
    pub op: Option<OpSettings>,
    /// Its icon's background colour (0xRRGGBB).
    pub icon_colour: Option<u32>,
    /// An icon of its own (a PNG).
    pub icon_picture: Option<Arc<Vec<u8>>>,
    pub locked: bool,
    /// Which of its file's sub tools it is.
    pub item: usize,
}

/// The file a sub tool was brought in from, and which of its sub tools it was.
#[derive(Clone, Copy)]
pub struct Original<'a> {
    pub bytes: &'a [u8],
    pub item: usize,
}

/// What a sub tool is kept under: its file's key, for a tool group file's or brush file's with which of
/// its sub tools it is.
pub fn item_key(key: &str, item: usize) -> String {
    format!("{key}#{item}")
}

/// A key as [`item_key`] makes it, taken apart: the file's key and the sub tool's place (none: the file
/// holds the one).
pub fn split_key(kept: &str) -> (&str, Option<usize>) {
    match kept.split_once('#') {
        Some((key, item)) => (key, item.parse().ok()),
        None => (kept, None),
    }
}

/// The file `sub` was brought in from, while it is among `files`.
pub fn original<'a>(files: &'a HashMap<String, Arc<Vec<u8>>>, sub: &SubTool) -> Option<Original<'a>> {
    let (key, item) = split_key(sub.kept.as_deref()?);
    files.get(key).map(|b| Original { bytes: b.as_slice(), item: item.unwrap_or(0) })
}

// ---------------------------------------------------------------- the tables

const MANAGER_COLUMNS: &[(&str, &str)] = &[
    ("ToolType", "INTEGER"),
    ("Version", "INTEGER"),
    ("RootUuid", "BLOB"),
    ("CurrentNodeUuid", "BLOB"),
    ("MaxVariantID", "INTEGER"),
    ("CommonVariantID", "INTEGER"),
    ("ObjectNodeUuid", "BLOB"),
    ("PressureGraph", ""),
    ("SavedCount", "INTEGER"),
    ("PressureGraphInitialized", "INTEGER"),
    ("UsePressureFile", "INTEGER"),
];

const NODE_COLUMNS: &[(&str, &str)] = &[
    ("NodeUuid", "BLOB"),
    ("NodeName", "TEXT"),
    ("NodeShortCutKey", "INTEGER"),
    ("NodeLock", "INTEGER"),
    ("NodeInputOp", "INTEGER"),
    ("NodeOutputOp", "INTEGER"),
    ("NodeRangeOp", "INTEGER"),
    ("NodeIcon", "INTEGER"),
    ("NodeIconColor", "INTEGER"),
    ("NodeHidden", "INTEGER"),
    ("NodeInstalledState", "INTEGER"),
    ("NodeInstalledVersion", "INTEGER"),
    ("NodeHideByGrade", "INTEGER"),
    ("NodeDefaultIdentifier", "INTEGER"),
    ("NodeMaterialIDExists", "INTEGER"),
    ("NodeMaterialContentID", "INTEGER"),
    ("NodeMaterialUuid", "TEXT"),
    ("NodeNextUuid", "BLOB"),
    ("NodeFirstChildUuid", "BLOB"),
    ("NodeSelectedUuid", "BLOB"),
    ("NodeVariantID", "INTEGER"),
    ("NodeInitVariantID", "INTEGER"),
    ("NodeCustomIcon", ""),
];

const MATERIAL_COLUMNS: &[(&str, &str)] = &[
    ("InstallFolder", "INTEGER"),
    ("OriginalPath", "TEXT"),
    ("OldMaterial", "INTEGER"),
    ("FileData", "BLOB"),
    ("CatalogPath", "TEXT"),
    ("MaterialUuid", "TEXT"),
];

/// Every settings column a drawing sub tool's file carries, in the files' order (measured: the
/// same 192 for every kind of drawing tool).
const VARIANT_COLUMNS: &[(&str, &str)] = &[
    ("VariantID", "INTEGER"),
    ("VariantShowSeparator", "INTEGER"),
    ("VariantShowParam", "BLOB"),
    ("Opacity", "INTEGER"),
    ("AntiAlias", "INTEGER"),
    ("CompositeMode", "INTEGER"),
    ("FlickerReduction", "INTEGER"),
    ("FlickerReductionBySpeed", "INTEGER"),
    ("FlickerReductionBySpeedType", "INTEGER"),
    ("Stickness", "INTEGER"),
    ("TextureImage", "BLOB"),
    ("TextureCompositeMode", "INTEGER"),
    ("TextureReverseDensity", "INTEGER"),
    ("TextureStressDensity", "INTEGER"),
    ("TextureScale2", "REAL"),
    ("TextureRotate", "REAL"),
    ("TextureBrightness", "INTEGER"),
    ("TextureContrast", "INTEGER"),
    ("BrushSize", "REAL"),
    ("BrushSizeUnit", "INTEGER"),
    ("BrushSizeEffector", "BLOB"),
    ("BrushSizeSyncViewScale", "INTEGER"),
    ("BrushAtLeast1Pixel", "INTEGER"),
    ("BrushOpacityEffector", "BLOB"),
    ("BrushFlow", "INTEGER"),
    ("BrushFlowEffector", "BLOB"),
    ("BrushAdjustFlowByInterval", "INTEGER"),
    ("BrushHardness", "INTEGER"),
    ("BrushInterval", "REAL"),
    ("BrushIntervalEffector", "BLOB"),
    ("BrushAutoIntervalType", "INTEGER"),
    ("BrushContinuousPlot", "INTEGER"),
    ("BrushThickness", "INTEGER"),
    ("BrushThicknessEffector", "BLOB"),
    ("BrushVerticalThicknes", "INTEGER"),
    ("BrushRotation", "REAL"),
    ("BrushRotationEffector", "INTEGER"),
    ("BrushRotationRandomScale", "INTEGER"),
    ("BrushRotationInSpray", "REAL"),
    ("BrushRotationEffectorInSpray", "INTEGER"),
    ("BrushRotationRandomInSpray", "INTEGER"),
    ("BrushUsePatternImage", "INTEGER"),
    ("BrushPatternImageArray", "BLOB"),
    ("BrushPatternOrderType", "INTEGER"),
    ("BrushPatternOrderType2", "INTEGER"),
    ("BrushPatternReverseHorizontal", "INTEGER"),
    ("BrushPatternReverseVertical", "INTEGER"),
    ("BrushPatternNameVersion", "INTEGER"),
    ("TextureForPlot", "INTEGER"),
    ("TextureDensity", "INTEGER"),
    ("TextureDensityEffector", "BLOB"),
    ("BrushUseWaterColor", "INTEGER"),
    ("BrushUseWaterColor2", "INTEGER"),
    ("BrushWaterColor", "INTEGER"),
    ("BrushMixColor", "INTEGER"),
    ("BrushMixColorEffector", "BLOB"),
    ("BrushColorMixingMode", "INTEGER"),
    ("BrushLMSLinearity", "INTEGER"),
    ("BrushMixAlpha", "INTEGER"),
    ("BrushMixAlphaEffector", "BLOB"),
    ("BrushMixColorExtension", "INTEGER"),
    ("BrushBlurKind", "INTEGER"),
    ("BrushBlurLinkSize", "INTEGER"),
    ("BrushBlur", "REAL"),
    ("BrushBlurUnit", "INTEGER"),
    ("BrushBlurEffector", "BLOB"),
    ("BrushChangePatternColor", "INTEGER"),
    ("BrushHueChange", "INTEGER"),
    ("BrushHueChangeEffector", "BLOB"),
    ("BrushSaturationChange", "INTEGER"),
    ("BrushSaturationChangeEffector", "BLOB"),
    ("BrushValueChange", "INTEGER"),
    ("BrushValueChangeEffector", "BLOB"),
    ("BrushSubColor", "INTEGER"),
    ("BrushSubColorEffector", "BLOB"),
    ("BrushChangeStrokeColor", "INTEGER"),
    ("BrushStrokeHueChange", "INTEGER"),
    ("BrushStrokeSaturationChange", "INTEGER"),
    ("BrushStrokeValueChange", "INTEGER"),
    ("BrushStrokeSubColor", "INTEGER"),
    ("BrushChangeColorTarget", "INTEGER"),
    ("BrushRibbon", "INTEGER"),
    ("BrushBlendPatternByDarken", "INTEGER"),
    ("BrushUseSpray", "INTEGER"),
    ("BrushSpraySize", "REAL"),
    ("BrushSpraySizeUnit", "INTEGER"),
    ("BrushSpraySizeEffector", "BLOB"),
    ("BrushSpraySizeSyncBrushSize", "INTEGER"),
    ("BrushSprayDensity", "INTEGER"),
    ("BrushSprayDensityEffector", "BLOB"),
    ("BrushSprayBias", "INTEGER"),
    ("BrushSprayUseFixedPoint", "INTEGER"),
    ("BrushSprayFixedPointArray", ""),
    ("BrushUseRevision", "INTEGER"),
    ("BrushRevision", "INTEGER"),
    ("BrushRevisionBySpeed", "INTEGER"),
    ("BrushRevisionByViewScale", "INTEGER"),
    ("BrushRevisionBezier", "INTEGER"),
    ("BrushInOutTarget", "BLOB"),
    ("BrushInOutType", "INTEGER"),
    ("BrushInOutBySpeed", "INTEGER"),
    ("BrushUseIn", "INTEGER"),
    ("BrushInLength", "REAL"),
    ("BrushInLengthUnit", "INTEGER"),
    ("BrushInRatio", "REAL"),
    ("BrushUseOut", "INTEGER"),
    ("BrushOutLength", "REAL"),
    ("BrushOutLengthUnit", "INTEGER"),
    ("BrushOutRatio", "REAL"),
    ("BrushSharpenCorner", "INTEGER"),
    ("BrushUseWaterEdge", "INTEGER"),
    ("BrushWaterEdgeRadius", "REAL"),
    ("BrushWaterEdgeRadiusUnit", "INTEGER"),
    ("BrushWaterEdgeStyle", "INTEGER"),
    ("BrushWaterEdgeAlphaPower", "INTEGER"),
    ("BrushWaterEdgeValuePower", "INTEGER"),
    ("BrushWaterEdgeStrength", "INTEGER"),
    ("BrushWaterEdgeVividness", "INTEGER"),
    ("BrushWaterEdgeAfterDrag", "INTEGER"),
    ("BrushWaterEdgeBlur", "REAL"),
    ("BrushWaterEdgeBlurUnit", "INTEGER"),
    ("BrushUseVectorEraser", "INTEGER"),
    ("BrushVectorEraserType", "INTEGER"),
    ("BrushVectorEraserReferAllLayer", "INTEGER"),
    ("BrushEraseAllLayer", "INTEGER"),
    ("BrushEnableSnap", "INTEGER"),
    ("BrushUseVectorMagnet", "INTEGER"),
    ("BrushVectorMagnetPower", "INTEGER"),
    ("BrushUseReferLayer", "INTEGER"),
    ("BrushAdjustVelocity", "INTEGER"),
    ("BrushQuality", "INTEGER"),
    ("UseDualBrush", "INTEGER"),
    ("DualBrushCompositeMode", "INTEGER"),
    ("ChangeRGBByDual", "INTEGER"),
    ("SyncDualBrushSize", "INTEGER"),
    ("DualAntiAlias", "INTEGER"),
    ("DualSize", "REAL"),
    ("DualSizeUnit", "INTEGER"),
    ("DualSizeEffector", "BLOB"),
    ("DualFlow", "INTEGER"),
    ("DualFlowEffector", "BLOB"),
    ("DualAdjustFlowByInterval", "INTEGER"),
    ("DualHardness", "INTEGER"),
    ("DualInterval", "REAL"),
    ("DualIntervalEffector", "BLOB"),
    ("DualAutoIntervalType", "INTEGER"),
    ("DualContinuousPlot", "INTEGER"),
    ("DualThickness", "INTEGER"),
    ("DualThicknessEffector", "BLOB"),
    ("DualVerticalThicknes", "INTEGER"),
    ("DualRotation", "REAL"),
    ("DualRotationEffector", "INTEGER"),
    ("DualRotationRandomScale", "INTEGER"),
    ("DualRotationInSpray", "REAL"),
    ("DualRotationEffectorInSpray", "INTEGER"),
    ("DualRotationRandomInSpray", "INTEGER"),
    ("DualUsePatternImage", "INTEGER"),
    ("DualPatternImageArray", "BLOB"),
    ("DualPatternOrderType", "INTEGER"),
    ("DualPatternReverseHorizontal", "INTEGER"),
    ("DualPatternReverseVertical", "INTEGER"),
    ("DualTextureImage", "BLOB"),
    ("DualTextureCompositeMode", "INTEGER"),
    ("DualTextureReverseDensity", "INTEGER"),
    ("DualTextureStressDensity", "INTEGER"),
    ("DualTextureScale", "REAL"),
    ("DualTextureRotate", "REAL"),
    ("DualTextureBrightness", "INTEGER"),
    ("DualTextureContrast", "INTEGER"),
    ("DualTextureForPlot", "INTEGER"),
    ("DualTextureDensity", "INTEGER"),
    ("DualTextureDensityEffector", "BLOB"),
    ("DualRibbon", "INTEGER"),
    ("DualBlendPatternByDarken", "INTEGER"),
    ("DualBlendPatternByDarken2", "INTEGER"),
    ("DualUseSpray", "INTEGER"),
    ("DualSpraySize", "REAL"),
    ("DualSpraySizeUnit", "INTEGER"),
    ("DualSpraySizeEffector", "BLOB"),
    ("DualSpraySizeSyncBrushSize", "INTEGER"),
    ("DualSprayDensity", "INTEGER"),
    ("DualSprayDensityEffector", "BLOB"),
    ("DualSprayBias", "INTEGER"),
    ("DualSprayUseFixedPoint", "INTEGER"),
    ("DualSprayFixedPointArray", ""),
    ("FillReferVectorCenter", "INTEGER"),
    ("FillUseExpand", "INTEGER"),
    ("FillExpandLength", "REAL"),
    ("FillExpandLengthUnit", "INTEGER"),
    ("FillExpandType", "INTEGER"),
    ("FillColorMargin", "REAL"),
];

/// A table's statement as the files have it: the row's number first, then each column, a column
/// without a type declared `NULL`, every one `DEFAULT NULL`.
fn create(name: &str, columns: &[(&str, &str)]) -> String {
    let mut parts = vec!["_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT".to_owned()];
    for (c, t) in columns {
        parts.push(format!("{c} {} DEFAULT NULL", if t.is_empty() { "NULL" } else { t }));
    }
    format!("CREATE TABLE {name}({})", parts.join(", "))
}

// ---------------------------------------------------------------- stored shapes

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn be_f64(b: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// A record list: a 12-byte head (its size, the count, a record's size), then the records.
fn records(b: &[u8]) -> Option<(usize, Vec<&[u8]>)> {
    let head = be32(b, 0)? as usize;
    let count = be32(b, 4)? as usize;
    let size = be32(b, 8)? as usize;
    if size == 0 || count > 100_000 {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        out.push(b.get(head + i * size..head + (i + 1) * size)?);
    }
    Some((size, out))
}

fn record_list(size: u32, items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + items.len() * size as usize);
    for v in [12, items.len() as u32, size] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for it in items {
        out.extend_from_slice(it);
    }
    out
}

/// The shown items' list (a record of one number each).
fn shown_of(b: &[u8]) -> Option<Vec<u32>> {
    let (size, recs) = records(b)?;
    (size == 4).then(|| recs.iter().filter_map(|r| u32::try_from(be32(r, 0)? as i32).ok()).collect())
}

fn shown_bytes(items: &[u32]) -> Vec<u8> {
    let recs: Vec<Vec<u8>> = items.iter().map(|i| i.to_be_bytes().to_vec()).collect();
    record_list(4, &recs)
}

/// The starting and ending targets: each target's number, whether it is on and its minimum.
fn targets_of(b: &[u8]) -> Option<Vec<(u32, bool, f32)>> {
    let (size, recs) = records(b)?;
    if size != 12 {
        return None;
    }
    Some(
        recs.iter()
            .filter_map(|r| {
                let id = u32::try_from(be32(r, 0)? as i32).ok()?;
                Some((id, be32(r, 4)? != 0, (be32(r, 8)? as i32) as f32))
            })
            .collect(),
    )
}

fn targets_bytes(targets: &[(u32, bool, f32)]) -> Vec<u8> {
    let recs: Vec<Vec<u8>> = targets
        .iter()
        .map(|(id, on, min)| {
            let mut r = id.to_be_bytes().to_vec();
            r.extend_from_slice(&u32::from(*on).to_be_bytes());
            r.extend_from_slice(&(min.round() as i32).to_be_bytes());
            r
        })
        .collect();
    record_list(12, &recs)
}

fn curve_of(b: &[u8]) -> Option<Curve> {
    let (size, recs) = records(b)?;
    if size != 16 {
        return None;
    }
    let pts: Vec<(f32, f32)> = recs.iter().filter_map(|r| Some((be_f64(r, 0)? as f32, be_f64(r, 8)? as f32))).collect();
    (pts.len() >= 2).then(|| Curve::new(&pts))
}

fn curve_bytes(c: &Curve) -> Vec<u8> {
    let recs: Vec<Vec<u8>> = c
        .points()
        .iter()
        .map(|(x, y)| {
            let mut r = f64::from(*x).to_be_bytes().to_vec();
            r.extend_from_slice(&f64::from(*y).to_be_bytes());
            r
        })
        .collect();
    record_list(16, &recs)
}

/// A setting's dynamics: a head of whole numbers (its size, the inputs it may use and those on,
/// each input's minimum in percent, the sizes of the three graphs and tilt's maximum in percent),
/// then the pressure, tilt and velocity graphs. Older heads (40 or 44 bytes) lack the velocity
/// graph's size and then tilt's maximum.
fn effector_of(b: &[u8]) -> Option<Effector> {
    let head = be32(b, 0)? as usize;
    if !(40..=1024).contains(&head) {
        return None;
    }
    let word = |i: usize| be32(b, i * 4).map(|v| v as i32);
    let pct = |i: usize| word(i).map(|v| v as f32 / 100.0);
    let mut e = Effector {
        available: word(1)? as u32,
        on: word(2)? as u32,
        pressure_min: pct(3)?,
        tilt_min: pct(4)?,
        velocity_min: pct(5)?,
        random_min: pct(6)?,
        tilt_max: if head >= 44 { pct(10)? } else { 1.0 },
        ..Effector::off()
    };
    let sizes =
        [word(8)?.max(0) as usize, word(9)?.max(0) as usize, if head >= 48 { word(11)?.max(0) as usize } else { 0 }];
    let mut at = head;
    for (k, size) in sizes.into_iter().enumerate() {
        if size == 0 {
            continue;
        }
        let graph = b.get(at..at + size)?;
        at += size;
        if let Some(c) = curve_of(graph) {
            match k {
                0 => e.pressure_curve = c,
                1 => e.tilt_curve = c,
                _ => e.velocity_curve = c,
            }
        }
    }
    Some(e.clamped())
}

fn effector_bytes(e: &Effector) -> Vec<u8> {
    let graphs = [curve_bytes(&e.pressure_curve), curve_bytes(&e.tilt_curve), curve_bytes(&e.velocity_curve)];
    let pct = |v: f32| (v * 100.0).round() as i32;
    let words: [i32; 12] = [
        48,
        e.available as i32,
        e.on as i32,
        pct(e.pressure_min),
        pct(e.tilt_min),
        pct(e.velocity_min),
        pct(e.random_min),
        0,
        graphs[0].len() as i32,
        graphs[1].len() as i32,
        pct(e.tilt_max),
        graphs[2].len() as i32,
    ];
    let mut out: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
    for g in &graphs {
        out.extend_from_slice(g);
    }
    out
}

/// One entry of a material list: the material's path, where it is kept (3 with the app, 2 the
/// user's folder) and its name.
#[derive(Clone, Debug, PartialEq)]
struct MaterialRef {
    path: String,
    name: String,
}

fn utf16(b: &[u8]) -> String {
    let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').to_owned()
}

/// A material list: an 8-byte head (its size, the count), then each entry (its size, the path's
/// bytes and path, the kind, the name's bytes and name, then more the files keep as they are).
fn material_refs(b: &[u8]) -> Vec<MaterialRef> {
    let mut out = Vec::new();
    let (Some(head), Some(count)) = (be32(b, 0), be32(b, 4)) else { return out };
    let mut at = head as usize;
    for _ in 0..count.min(256) {
        let Some(size) = be32(b, at).map(|s| s as usize) else { break };
        let Some(item) = b.get(at..at + size) else { break };
        let read = || -> Option<MaterialRef> {
            let pl = be32(item, 4)? as usize;
            let path = utf16(item.get(8..8 + pl)?);
            let nl = be32(item, 12 + pl)? as usize;
            let name = utf16(item.get(16 + pl..16 + pl + nl)?);
            Some(MaterialRef { path, name })
        };
        if let Some(r) = read() {
            out.push(r);
        }
        if size == 0 {
            break;
        }
        at += size;
    }
    out
}

// ---------------------------------------------------------------- material folders

/// The files in a tar (its 512-byte heads, each followed by its file's bytes padded to 512): each
/// file's name and bytes.
fn tar_files(b: &[u8]) -> Vec<(String, &[u8])> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(head) = b.get(at..at + 512) {
        if head.iter().all(|&c| c == 0) {
            break;
        }
        let text = |r: std::ops::Range<usize>| -> String {
            let s = head.get(r).unwrap_or_default();
            String::from_utf8_lossy(s.split(|&c| c == 0).next().unwrap_or_default()).trim().to_owned()
        };
        let mut name = text(0..100);
        let prefix = text(345..500);
        if !prefix.is_empty() {
            name = format!("{prefix}/{name}");
        }
        let size = usize::from_str_radix(text(124..136).trim(), 8).unwrap_or(0);
        let data_at = at + 512;
        let Some(data) = b.get(data_at..data_at + size) else { break };
        out.push((name, data));
        at = data_at + size.div_ceil(512) * 512;
    }
    out
}

/// A material folder's plain thumbnail (PNG), if it carries one, and how many bytes its picture proper
/// takes (which is never opened).
fn thumbnail(folder: &[u8]) -> (Option<&[u8]>, usize) {
    let files = tar_files(folder);
    let picture = files.iter().filter(|(n, _)| n.ends_with(".layer")).map(|(_, d)| d.len()).max().unwrap_or(0);
    (files.into_iter().find(|(n, _)| n.ends_with("thumbnail.png")).map(|(_, d)| d), picture)
}

/// The longer side a material's thumbnail is brought down to (measured: a smaller picture's thumbnail
/// has the picture's own size).
const THUMB_SIDE: u32 = 300;

/// About how many pixels wide a material's picture is whose thumbnail (`w` x `h`, straight RGBA) had to
/// be brought down, from how many bytes it takes (`stored`) beside the thumbnail's own, packed alike:
/// within a third on papers whose size is known. Never less than the thumbnail.
fn full_width(w: u32, h: u32, rgba: &[u8], stored: usize) -> f32 {
    /// What a picture's file takes beside its pixels.
    const FRAME: f32 = 107_000.0;
    /// How much smaller a large picture packs, for its size, than its thumbnail.
    const PACKED: f32 = 0.56;
    if w.max(h) != THUMB_SIDE {
        return w as f32;
    }
    let alpha: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
    let packed = miniz_oxide::deflate::compress_to_vec_zlib(&alpha, 6).len() as f32;
    let times = ((stored as f32 - FRAME).max(0.0) / (PACKED * packed)).sqrt();
    w as f32 * times.clamp(1.0, 14.0)
}

/// A material as its folder's plain thumbnail shows it: straight RGBA pixels, and how many bytes its
/// picture proper takes.
struct Thumb {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    stored: usize,
}

/// The pictures of a file's materials by their paths: each material's thumbnail made a tip picture
/// or a paper as the lists using it want (none for a material without a thumbnail).
struct Materials {
    thumbs: HashMap<String, Thumb>,
}

impl Materials {
    fn of(db: &sqlite::Database) -> Materials {
        let mut thumbs = HashMap::new();
        if let Some(t) = db.table("MaterialFile") {
            let col = |n: &str| t.columns.iter().position(|c| c == n);
            if let (Some(p), Some(d)) = (col("OriginalPath"), col("FileData")) {
                for row in &t.rows {
                    let (Some(path), Some(data)) =
                        (row.get(p).and_then(Value::as_text), row.get(d).and_then(Value::as_bytes))
                    else {
                        continue;
                    };
                    let (png, stored) = thumbnail(data);
                    if let Some(png) = png
                        && let Ok((width, height, rgba)) = crate::imports::picture_rgba("thumbnail", png)
                    {
                        thumbs.insert(path.to_owned(), Thumb { width, height, rgba, stored });
                    }
                }
            }
        }
        Materials { thumbs }
    }

    fn tips(&self, list: &[MaterialRef]) -> Vec<u16> {
        list.iter()
            .filter_map(|r| {
                let t = self.thumbs.get(&r.path)?;
                // (a thumbnail with nothing on it would make a brush that lays nothing)
                if !t.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 2) {
                    return None;
                }
                let picture = TipPicture::from_rgba(t.width as usize, t.height as usize, &t.rgba);
                materials::add_tip_picture(picture, &r.name)
            })
            .collect()
    }

    fn paper(&self, list: &[MaterialRef]) -> Option<u16> {
        let r = list.first()?;
        let t = self.thumbs.get(&r.path)?;
        let mut picture = PaperPicture::from_material(t.width as usize, t.height as usize, &t.rgba);
        picture.across = full_width(t.width, t.height, &t.rgba, t.stored);
        materials::add_paper_picture(picture, &r.name)
    }
}

// ---------------------------------------------------------------- our own pictures

/// The table our files keep their tip pictures and papers in (the app we match passes it over).
const OWN_TABLE: &str = "OwnPicture";
const OWN_COLUMNS: &[(&str, &str)] = &[
    ("Place", "TEXT"),
    ("Item", "INTEGER"),
    ("Builtin", "INTEGER"),
    ("Name", "TEXT"),
    ("Picture", "BLOB"),
    // a tip's planes (1: a grey picture of paint; 2: its tone, clear where there is no paint; 5: its
    // colours, the same), how many canvas pixels a paper covers across at 100 %
    ("Planes", "INTEGER"),
    ("Across", "REAL"),
];
/// Where a picture goes: the tip's pictures, the second tip's, the paper, the second paper.
const PLACES: [&str; 4] = ["tip", "dualtip", "paper", "dualpaper"];

/// A picture `w` x `h` as a PNG, `data` its bytes as `colour` wants them.
fn png_of(w: usize, h: usize, colour: png::ColorType, data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, u32::try_from(w).ok()?, u32::try_from(h).ok()?);
        e.set_color(colour);
        e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header().ok()?;
        w.write_image_data(data).ok()?;
    }
    Some(out)
}

/// A PNG's own bytes (each pixel's straight, as they were written): width, height, bytes a pixel.
fn png_bytes(bytes: &[u8]) -> Option<(usize, usize, usize, Vec<u8>)> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = d.read_info().ok()?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    if w == 0 || h == 0 || w.max(h) > materials::MOST_PAPER_SIDE {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()?];
    reader.next_frame(&mut buf).ok()?;
    let each = buf.len() / (w * h);
    (each > 0 && buf.len() == w * h * each).then_some((w, h, each, buf))
}

/// Tip picture `id` as the PNG our files keep, and its planes.
fn tip_png(id: u16) -> Option<(Vec<u8>, usize)> {
    let t = materials::tip_image(id)?;
    let (planes, all) = t.all_planes();
    let n = t.side();
    let paint = all.get(..n * n)?;
    let rest = all.get(n * n..)?;
    let png = match planes {
        1 => png_of(n, n, png::ColorType::Grayscale, paint),
        2 => {
            let both: Vec<u8> = rest.iter().zip(paint).flat_map(|(t, p)| [*t, *p]).collect();
            png_of(n, n, png::ColorType::GrayscaleAlpha, &both)
        }
        _ => {
            let colours = rest.get(n * n..)?.as_chunks::<3>().0;
            let all: Vec<u8> = colours.iter().zip(paint).flat_map(|(c, p)| [c[0], c[1], c[2], *p]).collect();
            png_of(n, n, png::ColorType::Rgba, &all)
        }
    };
    Some((png?, planes))
}

/// A kept PNG as a tip picture: its values as they are where they make one, else fitted.
fn tip_of(png: &[u8]) -> Option<TipPicture> {
    let (w, h, each, px) = png_bytes(png)?;
    let plane = |k: usize| px.iter().skip(k).step_by(each).copied().collect::<Vec<u8>>();
    match each {
        1 | 3 if w == h && w <= materials::MOST_TIP_SIDE => TipPicture::plain(plane(0)),
        1 | 3 => Some(TipPicture::from_paint(w, h, &plane(0))),
        2 => TipPicture::from_planes(2, [plane(1), plane(0)].concat()),
        _ => {
            let colours = px.as_chunks::<4>().0;
            let tone = colours.iter().map(|c| materials::luma([c[0], c[1], c[2]])).collect();
            let own = colours.iter().flat_map(|c| [c[0], c[1], c[2]]).collect();
            TipPicture::from_planes(5, [plane(3), tone, own].concat())
        }
    }
}

/// A kept grey PNG as a paper, covering `across` canvas pixels (none kept: a pixel each).
fn paper_of(png: &[u8], across: Option<f32>) -> Option<PaperPicture> {
    let (width, height, each, px) = png_bytes(png)?;
    let pixels = px.iter().step_by(each).copied().collect();
    Some(PaperPicture { width, height, across: across.unwrap_or(width as f32), pixels })
}

/// The rows of our pictures for `s`: each tip picture and paper that isn't written back as a
/// material: its place, its number in its list, our own picture's number (else -1), its name
/// and its pixels.
fn own_picture_rows(s: &BrushSettings, kept: &KeptMaterials) -> Vec<Vec<Value>> {
    let mut rows: Vec<Vec<Value>> = Vec::new();
    let mut add = |place: &str, item: usize, id: u16, name: String, png: Option<Vec<u8>>, shape: [Value; 2]| {
        let builtin = if id < materials::ADDED { i64::from(id) } else { -1 };
        let n = rows.len() as i64 + 1;
        rows.push(vec![
            int(n),
            Value::Text(place.to_owned()),
            int(item as i64),
            int(builtin),
            Value::Text(name),
            png.map_or(Value::Null, Value::Blob),
        ]);
        if let Some(r) = rows.last_mut() {
            r.extend(shape);
        }
    };
    let tips = [
        ("tip", "BrushPatternImageArray", &s.tip.pictures),
        ("dualtip", "DualPatternImageArray", &s.dual.tip.pictures),
    ];
    for (place, col, pictures) in tips {
        if kept.lists.contains_key(col) {
            continue;
        }
        for (k, id) in pictures.iter().enumerate() {
            let (png, planes) = tip_png(*id).unzip();
            let planes = planes.map_or(Value::Null, |n| int(n as i64));
            let wide = materials::tip_image(*id).and_then(|t| t.fills().width());
            add(place, k, *id, materials::tip_name(*id), png, [planes, wide.map_or(Value::Null, real)]);
        }
    }
    let papers = [("paper", "TextureImage", s.texture.paper), ("dualpaper", "DualTextureImage", s.dual.texture.paper)];
    for (place, col, paper) in papers {
        if kept.lists.contains_key(col) {
            continue;
        }
        if let Some(id) = paper {
            let p = materials::paper_image(id);
            let png = p.and_then(|p| png_of(p.size().0, p.size().1, png::ColorType::Grayscale, p.pixels()));
            add(
                place,
                0,
                id,
                materials::paper_name(id),
                png,
                [Value::Null, p.map_or(Value::Null, |p| real(p.across()))],
            );
        }
    }
    rows
}

/// Our pictures kept in a file of ours, put back where they were (our own picture by its number
/// while its name still matches, else the kept pixels brought in): the sub tool `node`'s (its place in a
/// tool group file; none: a sub tool file's).
fn own_pictures_of(db: &sqlite::Database, s: &mut BrushSettings, node: Option<usize>) {
    let Some(t) = db.table(OWN_TABLE) else { return };
    let col = |n: &str| t.columns.iter().position(|c| c == n);
    let node_col = col("Node");
    let (Some(pc), Some(ic), Some(bc), Some(nc), Some(xc)) =
        (col("Place"), col("Item"), col("Builtin"), col("Name"), col("Picture"))
    else {
        return;
    };
    let mut found: Vec<(usize, usize, u16)> = Vec::new();
    for r in t.rows.iter().take(4096) {
        if let (Some(k), Some(nc)) = (node, node_col)
            && r.get(nc).and_then(Value::as_int) != Some(k as i64)
        {
            continue;
        }
        let Some(place) = r.get(pc).and_then(Value::as_text).and_then(|p| PLACES.iter().position(|q| *q == p)) else {
            continue;
        };
        let item = r.get(ic).and_then(Value::as_int).unwrap_or(0).clamp(0, 255) as usize;
        let name = r.get(nc).and_then(Value::as_text).unwrap_or("");
        let tip = place < 2;
        let builtin =
            r.get(bc).and_then(Value::as_int).and_then(|b| u16::try_from(b).ok()).filter(|b| *b < materials::ADDED);
        let ours =
            builtin.filter(|b| if tip { materials::tip_name(*b) == name } else { materials::paper_name(*b) == name });
        let id = ours.or_else(|| {
            let png = r.get(xc).and_then(Value::as_bytes)?;
            // (a paper's canvas pixels; a tip picture's width over its height, none for a square)
            let across = col("Across").and_then(|c| match r.get(c) {
                Some(Value::Real(v)) => Some(*v as f32),
                Some(Value::Int(v)) => Some(*v as f32),
                _ => None,
            });
            if tip {
                let mut p = tip_of(png)?;
                if let Some(wide) = across {
                    p.fills = materials::Fills::wide(wide);
                }
                return materials::add_tip_picture(p, name);
            }
            materials::add_paper_picture(paper_of(png, across)?, name)
        });
        if let Some(id) = id {
            found.push((place, item, id));
        }
    }
    found.sort_unstable();
    for (place, list) in [(0usize, &mut s.tip.pictures), (1, &mut s.dual.tip.pictures)] {
        let ids: Vec<u16> = found.iter().filter(|f| f.0 == place).map(|f| f.2).collect();
        if !ids.is_empty() {
            *list = ids;
        }
    }
    if let Some(f) = found.iter().find(|f| f.0 == 2) {
        s.texture.paper = Some(f.2);
    }
    if let Some(f) = found.iter().find(|f| f.0 == 3) {
        s.dual.texture.paper = Some(f.2);
    }
}

// ---------------------------------------------------------------- reading

/// A row's values by column name.
struct Row<'a> {
    values: HashMap<&'a str, &'a Value>,
}

impl Row<'_> {
    fn get(&self, c: &str) -> Option<&Value> {
        self.values.get(c).copied().filter(|v| **v != Value::Null)
    }

    fn int(&self, c: &str) -> Option<i64> {
        self.get(c)?.as_int()
    }

    fn num(&self, c: &str) -> Option<f32> {
        match self.get(c)? {
            Value::Real(v) if v.is_finite() => Some(*v as f32),
            Value::Int(v) => Some(*v as f32),
            _ => None,
        }
    }

    fn flag(&self, c: &str) -> Option<bool> {
        self.int(c).map(|v| v != 0)
    }

    fn code(&self, c: &str) -> Option<i32> {
        self.int(c).and_then(|v| i32::try_from(v).ok())
    }

    fn bytes(&self, c: &str) -> Option<&[u8]> {
        match self.get(c)? {
            Value::Blob(b) => Some(b),
            _ => None,
        }
    }

    fn effector(&self, c: &str) -> Option<Effector> {
        effector_of(self.bytes(c)?)
    }

    fn length(&self, value: &str, unit: &str) -> Option<Length> {
        let v = self.num(value)?;
        Some(if self.int(unit) == Some(2) { Length::tens(v) } else { Length::px(v) })
    }

    fn refs(&self, c: &str) -> Vec<MaterialRef> {
        self.bytes(c).map(material_refs).unwrap_or_default()
    }
}

fn set<T>(slot: &mut T, v: Option<T>) {
    if let Some(v) = v {
        *slot = v;
    }
}

/// The settings a file's row gives, over ours where a column is missing.
fn settings_of(r: &Row, kind: ToolKind, mats: &Materials) -> BrushSettings {
    let mut s = BrushSettings::round(10.0);
    s.kind = kind;
    s.correction = Correction::default_pen();
    set(&mut s.size, r.length("BrushSize", "BrushSizeUnit"));
    set(&mut s.size_effector, r.effector("BrushSizeEffector"));
    set(&mut s.size_on_screen, r.flag("BrushSizeSyncViewScale"));
    set(&mut s.at_least_one_pixel, r.flag("BrushAtLeast1Pixel"));
    read_ink(r, &mut s.ink);
    read_jitter(r, &mut s.jitter);
    set(&mut s.anti_aliasing, r.code("AntiAlias").map(AntiAliasing::from_code));
    set(&mut s.quality, r.code("BrushQuality").map(Quality::from_code));
    read_tip(r, "Brush", &mut s.tip, mats);
    read_spray(r, "Brush", &mut s.spray);
    read_stroke(r, "Brush", &mut s.stroke);
    set(&mut s.stroke.adjust_velocity, r.flag("BrushAdjustVelocity"));
    set(
        &mut s.stroke.repeat,
        r.code("BrushPatternOrderType2").or(r.code("BrushPatternOrderType")).map(Repeat::from_code),
    );
    read_texture(r, "Texture", &mut s.texture, mats);
    if r.get("TextureScale2").is_none() {
        set(&mut s.texture.scale, r.num("TextureScale"));
    }
    let w = &mut s.water_edge;
    set(&mut w.on, r.flag("BrushUseWaterEdge"));
    set(&mut w.width, r.length("BrushWaterEdgeRadius", "BrushWaterEdgeRadiusUnit"));
    set(&mut w.vivid, r.flag("BrushWaterEdgeStyle"));
    set(&mut w.opacity, r.num("BrushWaterEdgeAlphaPower"));
    set(&mut w.darkness, r.num("BrushWaterEdgeValuePower"));
    set(&mut w.strength, r.num("BrushWaterEdgeStrength"));
    set(&mut w.vividness, r.num("BrushWaterEdgeVividness"));
    set(&mut w.after_stroke, r.flag("BrushWaterEdgeAfterDrag"));
    set(&mut w.blur, r.length("BrushWaterEdgeBlur", "BrushWaterEdgeBlurUnit"));
    let se = &mut s.start_end;
    if let Some(list) = r.bytes("BrushInOutTarget").and_then(targets_of) {
        for (id, on, min) in list {
            se.set_target(id, on, min);
        }
    }
    set(&mut se.kind, r.code("BrushInOutType").map(InOutKind::from_code));
    set(&mut se.by_speed, r.flag("BrushInOutBySpeed"));
    set(&mut se.start, r.flag("BrushUseIn"));
    set(&mut se.start_length, r.length("BrushInLength", "BrushInLengthUnit"));
    set(&mut se.start_percent, r.num("BrushInRatio"));
    set(&mut se.end, r.flag("BrushUseOut"));
    set(&mut se.end_length, r.length("BrushOutLength", "BrushOutLengthUnit"));
    set(&mut se.end_percent, r.num("BrushOutRatio"));
    let c = &mut s.correction;
    set(&mut c.sharp_corners, r.flag("BrushSharpenCorner"));
    set(&mut c.stabilization, r.int("FlickerReduction").map(|v| v.clamp(0, 100) as u8));
    set(&mut c.by_speed, r.flag("FlickerReductionBySpeed"));
    set(&mut c.mode, r.code("FlickerReductionBySpeedType").map(StabilizationMode::from_code));
    set(&mut c.post, r.flag("BrushUseRevision"));
    set(&mut c.post_strength, r.num("BrushRevision"));
    set(&mut c.post_by_speed, r.flag("BrushRevisionBySpeed"));
    set(&mut c.post_by_scale, r.flag("BrushRevisionByViewScale"));
    set(&mut c.post_bezier, r.flag("BrushRevisionBezier"));
    set(&mut c.taper, r.num("Stickness"));
    set(&mut c.snap, r.flag("BrushEnableSnap"));
    set(&mut c.vector_magnet, r.flag("BrushUseVectorMagnet"));
    set(&mut c.magnet_power, r.num("BrushVectorMagnetPower"));
    let e = &mut s.erase;
    set(&mut e.vector_eraser, r.flag("BrushUseVectorEraser"));
    set(&mut e.vector_kind, r.code("BrushVectorEraserType"));
    set(&mut e.refer_all_layers, r.flag("BrushVectorEraserReferAllLayer"));
    set(&mut e.all_layers, r.flag("BrushEraseAllLayer"));
    let o = &mut s.overflow;
    set(&mut o.on, r.flag("BrushUseReferLayer"));
    set(&mut o.vector_path, r.flag("FillReferVectorCenter"));
    set(&mut o.tolerance, r.num("FillColorMargin"));
    set(&mut o.scaling_on, r.flag("FillUseExpand"));
    set(&mut o.scaling, r.length("FillExpandLength", "FillExpandLengthUnit"));
    set(&mut o.scale_mode, r.code("FillExpandType").map(ScaleMode::from_code));
    let d = &mut s.dual;
    set(&mut d.on, r.flag("UseDualBrush"));
    set(&mut d.mode, r.code("DualBrushCompositeMode").map(DualMode::from_code));
    set(&mut d.apply_rgb, r.flag("ChangeRGBByDual"));
    set(&mut d.size_linked, r.flag("SyncDualBrushSize"));
    set(&mut d.anti_aliasing, r.code("DualAntiAlias").map(AntiAliasing::from_code));
    set(&mut d.size, r.length("DualSize", "DualSizeUnit"));
    set(&mut d.size_effector, r.effector("DualSizeEffector"));
    read_tip(r, "Dual", &mut d.tip, mats);
    read_spray(r, "Dual", &mut d.spray);
    read_stroke(r, "Dual", &mut d.stroke);
    set(&mut d.stroke.repeat, r.code("DualPatternOrderType").map(Repeat::from_code));
    read_texture(r, "DualTexture", &mut d.texture, mats);
    set(&mut d.texture.scale, r.num("DualTextureScale"));
    if let Some(shown) = r.bytes("VariantShowParam").and_then(shown_of) {
        // (a file of an earlier version of ours: rows under our own numbers)
        s.shown = shown.into_iter().map(crate::detail::shown_item).collect();
    }
    s
}

fn read_ink(r: &Row, ink: &mut Ink) {
    set(&mut ink.opacity, r.num("Opacity"));
    set(&mut ink.opacity_effector, r.effector("BrushOpacityEffector"));
    set(&mut ink.blend, r.code("CompositeMode").map(BlendMode::from_code));
    if let (Some(on), Some(mode)) = (r.code("BrushUseWaterColor"), r.code("BrushWaterColor")) {
        ink.mixing = ColourMixing::from_codes(on, mode);
    }
    set(&mut ink.perceptual, r.flag("BrushColorMixingMode"));
    set(&mut ink.brightness_correction, r.int("BrushLMSLinearity").map(|v| v.clamp(0, 4) as u8));
    set(&mut ink.paint_amount, r.num("BrushMixColor"));
    set(&mut ink.paint_amount_effector, r.effector("BrushMixColorEffector"));
    set(&mut ink.paint_density, r.num("BrushMixAlpha"));
    set(&mut ink.paint_density_effector, r.effector("BrushMixAlphaEffector"));
    set(&mut ink.colour_stretch, r.num("BrushMixColorExtension"));
    set(&mut ink.high_quality_blur, r.flag("BrushBlurKind"));
    set(&mut ink.fixed_blur, r.flag("BrushBlurLinkSize"));
    set(&mut ink.blur, r.length("BrushBlur", "BrushBlurUnit"));
    set(&mut ink.blur_effector, r.effector("BrushBlurEffector"));
}

fn read_jitter(r: &Row, j: &mut ColourJitter) {
    set(&mut j.per_dab, r.flag("BrushChangePatternColor"));
    set(&mut j.hue, r.num("BrushHueChange"));
    set(&mut j.hue_effector, r.effector("BrushHueChangeEffector"));
    set(&mut j.saturation, r.num("BrushSaturationChange"));
    set(&mut j.saturation_effector, r.effector("BrushSaturationChangeEffector"));
    set(&mut j.luminosity, r.num("BrushValueChange"));
    set(&mut j.luminosity_effector, r.effector("BrushValueChangeEffector"));
    set(&mut j.sub_colour, r.num("BrushSubColor"));
    set(&mut j.sub_colour_effector, r.effector("BrushSubColorEffector"));
    set(&mut j.per_stroke, r.flag("BrushChangeStrokeColor"));
    set(&mut j.stroke_hue, r.num("BrushStrokeHueChange"));
    set(&mut j.stroke_saturation, r.num("BrushStrokeSaturationChange"));
    set(&mut j.stroke_luminosity, r.num("BrushStrokeValueChange"));
    set(&mut j.stroke_sub_colour, r.num("BrushStrokeSubColor"));
    set(&mut j.target, r.code("BrushChangeColorTarget").map(JitterTarget::from_code));
}

/// The main (`Brush`) or second (`Dual`) tip: their columns differ only by the prefix, but for a
/// few the second brush names its own way.
fn read_tip(r: &Row, p: &str, t: &mut BrushTip, mats: &Materials) {
    let picture = if p == "Brush" { "BrushPatternImageArray" } else { "DualPatternImageArray" };
    let uses = if p == "Brush" { "BrushUsePatternImage" } else { "DualUsePatternImage" };
    let reverse = if p == "Brush" { "BrushPatternReverse" } else { "DualPatternReverse" };
    if r.flag(uses) == Some(true) {
        let named = r.refs(picture);
        t.pictures = mats.tips(&named);
        t.unread = t.pictures.is_empty() && !named.is_empty();
    } else if r.flag(uses) == Some(false) {
        t.pictures.clear();
    }
    set(&mut t.hardness, r.num(&format!("{p}Hardness")));
    set(&mut t.thickness, r.num(&format!("{p}Thickness")));
    set(&mut t.thickness_effector, r.effector(&format!("{p}ThicknessEffector")));
    set(&mut t.vertical, r.flag(&format!("{p}VerticalThicknes")));
    let d = &mut t.direction;
    set(&mut d.angle, r.num(&format!("{p}Rotation")));
    set(&mut d.sources, r.int(&format!("{p}RotationEffector")).and_then(|v| u32::try_from(v).ok()));
    set(&mut d.random, r.num(&format!("{p}RotationRandomScale")));
    set(&mut t.flip_horizontal, r.code(&format!("{reverse}Horizontal")).map(Flip::from_code));
    set(&mut t.flip_vertical, r.code(&format!("{reverse}Vertical")).map(Flip::from_code));
    set(&mut t.flow, r.num(&format!("{p}Flow")));
    set(&mut t.flow_effector, r.effector(&format!("{p}FlowEffector")));
    set(&mut t.adjust_flow_by_gap, r.flag(&format!("{p}AdjustFlowByInterval")));
}

fn read_spray(r: &Row, p: &str, s: &mut Spray) {
    set(&mut s.on, r.flag(&format!("{p}UseSpray")));
    set(&mut s.size, r.length(&format!("{p}SpraySize"), &format!("{p}SpraySizeUnit")));
    set(&mut s.size_effector, r.effector(&format!("{p}SpraySizeEffector")));
    set(&mut s.size_linked, r.flag(&format!("{p}SpraySizeSyncBrushSize")));
    set(&mut s.density, r.num(&format!("{p}SprayDensity")));
    set(&mut s.density_effector, r.effector(&format!("{p}SprayDensityEffector")));
    set(&mut s.bias, r.num(&format!("{p}SprayBias")));
    let d = &mut s.direction;
    set(&mut d.angle, r.num(&format!("{p}RotationInSpray")));
    set(&mut d.sources, r.int(&format!("{p}RotationEffectorInSpray")).and_then(|v| u32::try_from(v).ok()));
    set(&mut d.random, r.num(&format!("{p}RotationRandomInSpray")));
    set(&mut s.fixed, r.flag(&format!("{p}SprayUseFixedPoint")));
}

fn read_stroke(r: &Row, p: &str, s: &mut StrokeSettings) {
    set(&mut s.gap, r.code(&format!("{p}AutoIntervalType")).map(Gap::from_code));
    set(&mut s.interval, r.num(&format!("{p}Interval")));
    set(&mut s.interval_effector, r.effector(&format!("{p}IntervalEffector")));
    set(&mut s.continuous, r.flag(&format!("{p}ContinuousPlot")));
    set(&mut s.ribbon, r.flag(&format!("{p}Ribbon")));
    set(&mut s.darken_tips, r.flag(&format!("{p}BlendPatternByDarken")));
}

/// The main (`Texture`) or second (`DualTexture`) brush's paper.
fn read_texture(r: &Row, p: &str, t: &mut Texture, mats: &Materials) {
    if r.get(&format!("{p}Image")).is_some() {
        t.paper = mats.paper(&r.refs(&format!("{p}Image")));
    }
    set(&mut t.density, r.num(&format!("{p}Density")));
    set(&mut t.density_effector, r.effector(&format!("{p}DensityEffector")));
    set(&mut t.invert, r.flag(&format!("{p}ReverseDensity")));
    set(&mut t.emphasize, r.flag(&format!("{p}StressDensity")));
    set(&mut t.scale, r.num(&format!("{p}Scale2")));
    set(&mut t.rotation, r.num(&format!("{p}Rotate")));
    set(&mut t.brightness, r.num(&format!("{p}Brightness")));
    set(&mut t.contrast, r.num(&format!("{p}Contrast")));
    set(&mut t.mode, r.code(&format!("{p}CompositeMode")).map(TextureMode::from_code));
    set(&mut t.per_dab, r.flag(&format!("{p}ForPlot")));
}

/// The kind of drawing tool a file's sub tool is (by what it lays): none for other tools.
fn kind_of(output: i64) -> Option<ToolKind> {
    match output {
        10 => Some(ToolKind::Brush),
        // pens, and the dot pen as a pen
        11 | 14 => Some(ToolKind::Pen),
        12 => Some(ToolKind::Eraser),
        _ => None,
    }
}

/// A sub tool or tool group file opened: its tables, and its sub tools' rows of the node table in order.
struct Opened<'a> {
    db: sqlite::Database<'a>,
    nodes: Table,
    variants: Table,
    order: Vec<usize>,
    /// The sub tools hang under a root (a tool group file).
    group: bool,
}

/// What a file that is none of ours is, told by how it begins.
fn unknown_file(bytes: &[u8]) -> String {
    let starts = |s: &[u8]| bytes.starts_with(s);
    if bytes.is_empty() {
        "The file is empty.".to_owned()
    } else if starts(b"SQLite format 3") {
        "The file is damaged or cut off.".to_owned()
    } else if starts(b"Rar!") || starts(&[0x37, 0x7A, 0xBC, 0xAF]) {
        "It is an archive the app doesn't open: unpack it, or pack it as a .zip.".to_owned()
    } else if starts(b"<!DOCTYPE") || starts(b"<html") {
        "It is a web page, not the file: download it again.".to_owned()
    } else {
        "This isn't a sub tool file.".to_owned()
    }
}

impl<'a> Opened<'a> {
    fn of(bytes: &'a [u8]) -> Result<Opened<'a>, String> {
        let db = sqlite::open(bytes).ok_or_else(|| unknown_file(bytes))?;
        let (Some(nodes), Some(variants)) = (db.table("Node"), db.table("Variant")) else {
            let whole = bytes.len() >= usize::try_from(be32(bytes, 28).unwrap_or(0)).unwrap_or(0) * page_size(bytes);
            return Err(
                if whole { "This isn't a sub tool file." } else { "The file is damaged or cut off." }.to_owned()
            );
        };
        let under = group_nodes(&db, &nodes);
        let group = !under.is_empty();
        let order = if group { under } else { (0..nodes.rows.len().min(1)).collect() };
        if order.is_empty() {
            return Err("The sub tool file holds no sub tool.".to_owned());
        }
        Ok(Opened { db, nodes, variants, order, group })
    }

    /// The `k`-th sub tool's node.
    fn node(&self, k: usize) -> Option<Row<'_>> {
        Some(row_of(&self.nodes, self.nodes.rows.get(*self.order.get(k)?)?))
    }

    /// The settings row `node` names (a sub tool file's without one: its first).
    fn settings(&self, node: &Row) -> Option<Row<'_>> {
        let wanted = node.int("NodeVariantID");
        let id = self.variants.columns.iter().position(|c| c == "VariantID");
        let named = self.variants.rows.iter().find(|r| id.and_then(|i| r.get(i)).and_then(Value::as_int) == wanted);
        named.or(self.variants.rows.first().filter(|_| !self.group)).map(|r| row_of(&self.variants, r))
    }

    /// The `k`-th sub tool, its pictures from `mats`: by the node's name, or why it can't be read.
    fn sub_tool(&self, k: usize, mats: &Materials) -> Result<SubToolFile, (String, String)> {
        let node = self.node(k).ok_or((String::new(), "It holds no sub tool.".to_owned()))?;
        let name: String = node.get("NodeName").and_then(Value::as_text).unwrap_or("").chars().take(64).collect();
        let name = if name.trim().is_empty() { "Sub tool".to_owned() } else { name };
        let Some(row) = self.settings(&node) else { return Err((name, "It holds no settings.".to_owned())) };
        let (input, output) = (node.int("NodeInputOp").unwrap_or(-1), node.int("NodeOutputOp").unwrap_or(-1));
        let (kind, settings, op) = if let Some(kind) = kind_of(output) {
            let mut settings = settings_of(&row, kind, mats);
            settings.kind = kind;
            own_pictures_of(&self.db, &mut settings, self.group.then_some(k));
            (kind, settings, None)
        } else if let Some((op, settings)) = ops::read(&row, input, output, node.int("NodeRangeOp").unwrap_or(0)) {
            (settings.kind, settings, Some(op))
        } else {
            return Err((name, "The app has no such kind of sub tool yet.".to_owned()));
        };
        Ok(SubToolFile {
            name,
            kind,
            icon: node.code("NodeIcon").unwrap_or(0),
            settings,
            op,
            // (a byte that says there is one, then red, green and blue)
            icon_colour: node.int("NodeIconColor").filter(|c| *c != 0).map(|c| (c & 0xFF_FFFF) as u32),
            icon_picture: node.bytes("NodeCustomIcon").filter(|b| b.len() > 8).map(|b| Arc::new(b.to_vec())),
            locked: node.flag("NodeLock").unwrap_or(false),
            item: k,
        })
    }
}

/// A database's page size, bytes.
fn page_size(bytes: &[u8]) -> usize {
    match bytes.get(16..18) {
        Some([0, 1]) => 65_536,
        Some([a, b]) => usize::from(*a) << 8 | usize::from(*b),
        _ => 0,
    }
}

fn row_of<'a>(t: &'a Table, row: &'a [Value]) -> Row<'a> {
    Row { values: t.columns.iter().map(String::as_str).zip(row.iter()).collect() }
}

/// Reads sub tool file `name` (its file's name: the sub tool takes it, without the extension).
pub fn read(name: &str, bytes: &[u8]) -> Result<SubToolFile, String> {
    let file = Opened::of(bytes)?;
    let mats = Materials::of(&file.db);
    let mut sub = file.sub_tool(0, &mats).map_err(|(_, why)| why)?;
    let stem = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = match stem.rfind('.') {
        Some(i) if stem.get(i + 1..).is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)) => {
            stem.get(..i).unwrap_or(stem)
        }
        _ => stem,
    };
    let name: String = stem.chars().filter(|c| !c.is_control()).take(64).collect();
    if !name.trim().is_empty() {
        sub.name = name;
    }
    Ok(sub)
}

// ---------------------------------------------------------------- writing

/// What of the file a sub tool came from is written back: its materials while its pictures are still the
/// ones they gave (each settings column's list and the material folders it names), what its node says of
/// it, and the settings we don't know.
#[derive(Default)]
struct KeptMaterials {
    lists: HashMap<&'static str, Vec<u8>>,
    rows: Vec<Vec<Value>>,
    node: HashMap<&'static str, Value>,
    others: HashMap<&'static str, Value>,
}

/// The settings columns naming materials.
const LISTS: [&str; 4] = ["BrushPatternImageArray", "DualPatternImageArray", "TextureImage", "DualTextureImage"];

/// What `original` has for a sub tool of `kind` whose settings are `s` now.
fn kept_materials(original: Original, kind: ToolKind, s: &BrushSettings) -> KeptMaterials {
    let mut kept = KeptMaterials::default();
    let Ok(file) = Opened::of(original.bytes) else { return kept };
    let Some(node) = file.node(original.item) else { return kept };
    let Some(row) = file.settings(&node) else { return kept };
    let mats = Materials::of(&file.db);
    let Ok(again) = file.sub_tool(original.item, &mats) else { return kept };
    if again.kind == kind && again.op.is_none() {
        for c in ["NodeShortCutKey", "NodeInputOp", "NodeOutputOp", "NodeRangeOp", "NodeIcon"] {
            if let Some(v) = node.get(c) {
                kept.node.insert(c, v.clone());
            }
        }
    }
    for (c, _) in VARIANT_COLUMNS {
        if !LISTS.contains(c)
            && *c != "VariantID"
            && let Some(v) = row.get(c)
        {
            kept.others.insert(*c, v.clone());
        }
    }
    let (was, tips, dual) = (&again.settings, &s.tip.pictures, &s.dual.tip.pictures);
    // (pictures that couldn't be read are still named, for an app that can)
    let missing = (s.tip.is_missing() && was.tip.is_missing(), s.dual.tip.is_missing() && was.dual.tip.is_missing());
    let same = [
        (LISTS[0], *tips == was.tip.pictures && (!tips.is_empty() || missing.0)),
        (LISTS[1], *dual == was.dual.tip.pictures && (!dual.is_empty() || missing.1)),
        (LISTS[2], s.texture.paper.is_some() && s.texture.paper == was.texture.paper),
        (LISTS[3], s.dual.texture.paper.is_some() && s.dual.texture.paper == was.dual.texture.paper),
    ];
    let mut paths: Vec<String> = Vec::new();
    for (col, keep) in same {
        if keep && let Some(b) = row.bytes(col) {
            let refs = material_refs(b);
            // (a file of ours keeps its pictures apart: no folder, nothing to write back)
            let named = (col == LISTS[0] && missing.0) || (col == LISTS[1] && missing.1);
            if named || refs.iter().any(|r| mats.thumbs.contains_key(&r.path)) {
                kept.lists.insert(col, b.to_vec());
                paths.extend(refs.into_iter().map(|r| r.path));
            }
        }
    }
    if let Some(t) = file.db.table("MaterialFile") {
        let p = t.columns.iter().position(|c| c == "OriginalPath");
        let mut taken: Vec<&str> = Vec::new();
        for r in &t.rows {
            let Some(path) = p.and_then(|i| r.get(i)).and_then(Value::as_text) else { continue };
            // (a group file's sub tools each have the folders they name: one is enough)
            if paths.iter().any(|q| q == path) && !taken.contains(&path) {
                taken.push(path);
                // the folder's columns after the row's number, in the files' order
                let mut out = vec![Value::Int(kept.rows.len() as i64 + 1)];
                for (c, _) in MATERIAL_COLUMNS {
                    let at = t.columns.iter().position(|x| x == c);
                    out.push(at.and_then(|i| r.get(i)).cloned().unwrap_or(Value::Null));
                }
                kept.rows.push(out);
            }
        }
    }
    kept
}

fn int(v: impl Into<i64>) -> Value {
    Value::Int(v.into())
}

fn real(v: f32) -> Value {
    Value::Real(f64::from(v))
}

fn whole(v: f32) -> Value {
    Value::Int(if v.is_finite() { v.round() as i64 } else { 0 })
}

fn flag(v: bool) -> Value {
    Value::Int(i64::from(v))
}

fn unit(l: Length) -> Value {
    Value::Int(if l.tens { 2 } else { 0 })
}

fn blob(b: Vec<u8>) -> Value {
    Value::Blob(b)
}

/// The settings row's values by column.
fn settings_values(s: &BrushSettings, kept: &KeptMaterials) -> HashMap<&'static str, Value> {
    let mut v: HashMap<&'static str, Value> = HashMap::new();
    let mut put = |c: &'static str, x: Value| {
        v.insert(c, x);
    };
    put("VariantShowSeparator", int(0));
    put("VariantShowParam", blob(shown_bytes(&s.shown)));
    put("Opacity", whole(s.ink.opacity));
    put("AntiAlias", int(s.anti_aliasing.code()));
    put("CompositeMode", int(s.ink.blend.code()));
    let c = &s.correction;
    put("FlickerReduction", int(c.stabilization));
    put("FlickerReductionBySpeed", flag(c.by_speed));
    put("FlickerReductionBySpeedType", int(c.mode.code()));
    put("Stickness", whole(c.taper));
    put("BrushSize", real(s.size.value));
    put("BrushSizeUnit", unit(s.size));
    put("BrushSizeEffector", blob(effector_bytes(&s.size_effector)));
    put("BrushSizeSyncViewScale", flag(s.size_on_screen));
    put("BrushAtLeast1Pixel", flag(s.at_least_one_pixel));
    put("BrushOpacityEffector", blob(effector_bytes(&s.ink.opacity_effector)));
    let ink = &s.ink;
    let (on, mode) = ink.mixing.codes();
    put("BrushUseWaterColor", int(on));
    put("BrushUseWaterColor2", int(on));
    put("BrushWaterColor", int(mode));
    put("BrushMixColor", whole(ink.paint_amount));
    put("BrushMixColorEffector", blob(effector_bytes(&ink.paint_amount_effector)));
    put("BrushColorMixingMode", flag(ink.perceptual));
    put("BrushLMSLinearity", int(ink.brightness_correction));
    put("BrushMixAlpha", whole(ink.paint_density));
    put("BrushMixAlphaEffector", blob(effector_bytes(&ink.paint_density_effector)));
    put("BrushMixColorExtension", whole(ink.colour_stretch));
    put("BrushBlurKind", flag(ink.high_quality_blur));
    put("BrushBlurLinkSize", flag(ink.fixed_blur));
    put("BrushBlur", real(ink.blur.value));
    put("BrushBlurUnit", unit(ink.blur));
    put("BrushBlurEffector", blob(effector_bytes(&ink.blur_effector)));
    let j = &s.jitter;
    put("BrushChangePatternColor", flag(j.per_dab));
    put("BrushHueChange", whole(j.hue));
    put("BrushHueChangeEffector", blob(effector_bytes(&j.hue_effector)));
    put("BrushSaturationChange", whole(j.saturation));
    put("BrushSaturationChangeEffector", blob(effector_bytes(&j.saturation_effector)));
    put("BrushValueChange", whole(j.luminosity));
    put("BrushValueChangeEffector", blob(effector_bytes(&j.luminosity_effector)));
    put("BrushSubColor", whole(j.sub_colour));
    put("BrushSubColorEffector", blob(effector_bytes(&j.sub_colour_effector)));
    put("BrushChangeStrokeColor", flag(j.per_stroke));
    put("BrushStrokeHueChange", whole(j.stroke_hue));
    put("BrushStrokeSaturationChange", whole(j.stroke_saturation));
    put("BrushStrokeValueChange", whole(j.stroke_luminosity));
    put("BrushStrokeSubColor", whole(j.stroke_sub_colour));
    put("BrushChangeColorTarget", int(j.target.code()));
    put("BrushPatternOrderType", int(s.stroke.repeat.code()));
    put("BrushPatternOrderType2", int(s.stroke.repeat.code()));
    put("BrushPatternNameVersion", int(1));
    put("BrushAdjustVelocity", flag(s.stroke.adjust_velocity));
    put("BrushQuality", int(s.quality.code()));
    let w = &s.water_edge;
    put("BrushUseWaterEdge", flag(w.on));
    put("BrushWaterEdgeRadius", real(w.width.value));
    put("BrushWaterEdgeRadiusUnit", unit(w.width));
    put("BrushWaterEdgeStyle", flag(w.vivid));
    put("BrushWaterEdgeAlphaPower", whole(w.opacity));
    put("BrushWaterEdgeValuePower", whole(w.darkness));
    put("BrushWaterEdgeStrength", whole(w.strength));
    put("BrushWaterEdgeVividness", whole(w.vividness));
    put("BrushWaterEdgeAfterDrag", flag(w.after_stroke));
    put("BrushWaterEdgeBlur", real(w.blur.value));
    put("BrushWaterEdgeBlurUnit", unit(w.blur));
    let se = &s.start_end;
    put("BrushInOutTarget", blob(targets_bytes(&se.targets)));
    put("BrushInOutType", int(se.kind.code()));
    put("BrushInOutBySpeed", flag(se.by_speed));
    put("BrushUseIn", flag(se.start));
    put("BrushInLength", real(se.start_length.value));
    put("BrushInLengthUnit", unit(se.start_length));
    put("BrushInRatio", real(se.start_percent));
    put("BrushUseOut", flag(se.end));
    put("BrushOutLength", real(se.end_length.value));
    put("BrushOutLengthUnit", unit(se.end_length));
    put("BrushOutRatio", real(se.end_percent));
    put("BrushSharpenCorner", flag(c.sharp_corners));
    put("BrushUseRevision", flag(c.post));
    put("BrushRevision", whole(c.post_strength));
    put("BrushRevisionBySpeed", flag(c.post_by_speed));
    put("BrushRevisionByViewScale", flag(c.post_by_scale));
    put("BrushRevisionBezier", flag(c.post_bezier));
    put("BrushEnableSnap", flag(c.snap));
    put("BrushUseVectorMagnet", flag(c.vector_magnet));
    put("BrushVectorMagnetPower", whole(c.magnet_power));
    let e = &s.erase;
    put("BrushUseVectorEraser", flag(e.vector_eraser));
    put("BrushVectorEraserType", int(e.vector_kind));
    put("BrushVectorEraserReferAllLayer", flag(e.refer_all_layers));
    put("BrushEraseAllLayer", flag(e.all_layers));
    let AntiOverflow { on, vector_path, tolerance, scaling_on, scaling, scale_mode } = &s.overflow;
    put("BrushUseReferLayer", flag(*on));
    put("FillReferVectorCenter", flag(*vector_path));
    put("FillUseExpand", flag(*scaling_on));
    put("FillExpandLength", real(scaling.value));
    put("FillExpandLengthUnit", unit(*scaling));
    put("FillExpandType", int(scale_mode.code()));
    put("FillColorMargin", real(*tolerance));
    let d = &s.dual;
    put("UseDualBrush", flag(d.on));
    put("DualBrushCompositeMode", int(d.mode.code()));
    put("ChangeRGBByDual", flag(d.apply_rgb));
    put("SyncDualBrushSize", flag(d.size_linked));
    put("DualAntiAlias", int(d.anti_aliasing.code()));
    put("DualSize", real(d.size.value));
    put("DualSizeUnit", unit(d.size));
    put("DualSizeEffector", blob(effector_bytes(&d.size_effector)));
    put("DualPatternOrderType", int(d.stroke.repeat.code()));
    put("DualBlendPatternByDarken2", flag(d.stroke.darken_tips));
    put("DualTextureScale", real(d.texture.scale));
    tip_values(&mut v, "Brush", &s.tip, kept);
    tip_values(&mut v, "Dual", &d.tip, kept);
    spray_values(&mut v, "Brush", &s.spray);
    spray_values(&mut v, "Dual", &d.spray);
    stroke_values(&mut v, "Brush", &s.stroke);
    stroke_values(&mut v, "Dual", &d.stroke);
    texture_values(&mut v, "Texture", &s.texture, kept);
    texture_values(&mut v, "DualTexture", &d.texture, kept);
    v.insert("TextureScale2", real(s.texture.scale));
    // what we don't know of it: as it came
    for (c, x) in &kept.others {
        if *c == "VariantShowSeparator" {
            v.insert(*c, x.clone());
        } else {
            v.entry(*c).or_insert_with(|| x.clone());
        }
    }
    v
}

/// The column named `p` + `rest`, as one of the table's own names.
fn column(p: &str, rest: &str) -> Option<&'static str> {
    VARIANT_COLUMNS
        .iter()
        .map(|(c, _)| *c)
        .find(|c| c.len() == p.len() + rest.len() && c.starts_with(p) && c.ends_with(rest))
}

fn put_at(v: &mut HashMap<&'static str, Value>, p: &str, rest: &str, x: Value) {
    if let Some(c) = column(p, rest) {
        v.insert(c, x);
    }
}

fn tip_values(v: &mut HashMap<&'static str, Value>, p: &str, t: &BrushTip, kept: &KeptMaterials) {
    let (list_col, reverse) = if p == "Brush" {
        ("BrushPatternImageArray", "BrushPatternReverse")
    } else {
        ("DualPatternImageArray", "DualPatternReverse")
    };
    // our own pictures can't go into the file as materials: a round tip in their place
    match kept.lists.get(list_col) {
        Some(list) => {
            put_at(v, p, "UsePatternImage", int(1));
            v.insert(list_col, blob(list.clone()));
        }
        None => put_at(v, p, "UsePatternImage", int(0)),
    }
    put_at(v, p, "Hardness", whole(t.hardness));
    put_at(v, p, "Thickness", whole(t.thickness));
    put_at(v, p, "ThicknessEffector", blob(effector_bytes(&t.thickness_effector)));
    put_at(v, p, "VerticalThicknes", flag(t.vertical));
    put_at(v, p, "Rotation", real(t.direction.angle));
    put_at(v, p, "RotationEffector", int(i64::from(t.direction.sources)));
    put_at(v, p, "RotationRandomScale", whole(t.direction.random));
    put_at(v, reverse, "Horizontal", int(t.flip_horizontal.code()));
    put_at(v, reverse, "Vertical", int(t.flip_vertical.code()));
    put_at(v, p, "Flow", whole(t.flow));
    put_at(v, p, "FlowEffector", blob(effector_bytes(&t.flow_effector)));
    put_at(v, p, "AdjustFlowByInterval", flag(t.adjust_flow_by_gap));
}

fn spray_values(v: &mut HashMap<&'static str, Value>, p: &str, s: &Spray) {
    put_at(v, p, "UseSpray", flag(s.on));
    put_at(v, p, "SpraySize", real(s.size.value));
    put_at(v, p, "SpraySizeUnit", unit(s.size));
    put_at(v, p, "SpraySizeEffector", blob(effector_bytes(&s.size_effector)));
    put_at(v, p, "SpraySizeSyncBrushSize", flag(s.size_linked));
    put_at(v, p, "SprayDensity", whole(s.density));
    put_at(v, p, "SprayDensityEffector", blob(effector_bytes(&s.density_effector)));
    put_at(v, p, "SprayBias", whole(s.bias));
    put_at(v, p, "RotationInSpray", real(s.direction.angle));
    put_at(v, p, "RotationEffectorInSpray", int(i64::from(s.direction.sources)));
    put_at(v, p, "RotationRandomInSpray", whole(s.direction.random));
    put_at(v, p, "SprayUseFixedPoint", flag(s.fixed));
}

fn stroke_values(v: &mut HashMap<&'static str, Value>, p: &str, s: &StrokeSettings) {
    put_at(v, p, "AutoIntervalType", int(s.gap.code()));
    put_at(v, p, "Interval", real(s.interval));
    put_at(v, p, "IntervalEffector", blob(effector_bytes(&s.interval_effector)));
    put_at(v, p, "ContinuousPlot", flag(s.continuous));
    put_at(v, p, "Ribbon", flag(s.ribbon));
    put_at(v, p, "BlendPatternByDarken", flag(s.darken_tips));
}

fn texture_values(v: &mut HashMap<&'static str, Value>, p: &str, t: &Texture, kept: &KeptMaterials) {
    let image = if p == "Texture" { "TextureImage" } else { "DualTextureImage" };
    // our own papers can't go in as materials: none in their place
    if let Some(list) = kept.lists.get(image) {
        v.insert(image, blob(list.clone()));
    }
    put_at(v, p, "Density", whole(t.density));
    put_at(v, p, "DensityEffector", blob(effector_bytes(&t.density_effector)));
    put_at(v, p, "ReverseDensity", flag(t.invert));
    put_at(v, p, "StressDensity", flag(t.emphasize));
    put_at(v, p, "Rotate", real(t.rotation));
    put_at(v, p, "Brightness", whole(t.brightness));
    put_at(v, p, "Contrast", whole(t.contrast));
    put_at(v, p, "CompositeMode", int(t.mode.code()));
    put_at(v, p, "ForPlot", flag(t.per_dab));
}

/// A sub tool's icon number by its kind and the tool and group it is in (pens, pencils,
/// watercolour and thick paint brushes, erasers, airbrushes, decorations, blending).
pub fn icon_for(kind: ToolKind, tool: &str, group: &str) -> i32 {
    match (kind, tool, group) {
        (ToolKind::Eraser, _, _) => 106,
        (_, "Sketch", _) => 102,
        (_, "Brush", "Thick paint") => 110,
        (_, "Brush", _) => 104,
        (_, "Airbrush", _) => 105,
        (_, "Decoration", _) => 120,
        (_, "Blend", _) => 109,
        (ToolKind::Pen, _, _) => 101,
        (ToolKind::Brush, _, _) => 104,
    }
}

/// A fresh sub tool's id (16 bytes, different each time).
fn fresh_id(seed: &str) -> Vec<u8> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut out = Vec::with_capacity(16);
    for round in 0..2u64 {
        for b in seed.bytes().chain(now.to_le_bytes()).chain(round.to_le_bytes()) {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        out.extend_from_slice(&h.to_be_bytes());
    }
    out
}

/// Sub tool `name`'s file: its kind, icon and settings; `original` is the file it was brought in
/// from, if any.
#[cfg(test)]
pub fn write(name: &str, kind: ToolKind, icon: i32, s: &BrushSettings, original: Option<&[u8]>) -> Vec<u8> {
    let original = original.map(|bytes| Original { bytes, item: 0 });
    let look = Look::default();
    write_one(&GroupItem { name, kind, icon, settings: s, original, look })
}

/// How a sub tool's icon looks beside its number, and whether it is locked.
#[derive(Clone, Default)]
pub struct Look {
    pub colour: Option<u32>,
    pub picture: Option<Arc<Vec<u8>>>,
    pub locked: bool,
}

/// A sub tool's node row: its place in the table, its id, the next one's and its settings' numbers.
fn node_row(at: i64, id: Vec<u8>, item: &GroupItem, kept: &KeptMaterials, next: Value, ids: (i64, i64)) -> Vec<Value> {
    let none = Value::Blob(vec![0]);
    let was = |c: &str, v: i64| kept.node.get(c).cloned().unwrap_or(int(v));
    let code = i64::from(item.kind.code());
    let mut row = vec![int(at)];
    row.extend(NODE_COLUMNS.iter().map(|(c, _)| match *c {
        "NodeUuid" => Value::Blob(id.clone()),
        "NodeName" => Value::Text(item.name.to_owned()),
        "NodeLock" => flag(item.look.locked),
        "NodeInputOp" | "NodeOutputOp" => was(c, code),
        "NodeIcon" => was(c, i64::from(item.icon)),
        "NodeIconColor" => int(item.look.colour.map_or(0, |c| 0x0100_0000 | i64::from(c))),
        "NodeCustomIcon" => item.look.picture.as_ref().map_or(Value::Null, |p| Value::Blob(p.to_vec())),
        "NodeNextUuid" => next.clone(),
        "NodeVariantID" => int(ids.0),
        "NodeInitVariantID" => int(ids.1),
        // what the files say of a sub tool nothing hangs under
        "NodeFirstChildUuid" | "NodeSelectedUuid" => none.clone(),
        "NodeMaterialUuid" => Value::Text(String::new()),
        c => was(c, 0),
    }));
    row
}

/// A sub tool's two settings rows, numbered `ids`: the current ones and the defaults' as the files keep
/// it (measured: an import takes the current settings as the defaults).
fn settings_rows(s: &BrushSettings, kept: &KeptMaterials, ids: (i64, i64)) -> [Vec<Value>; 2] {
    let mut values = settings_values(s, kept);
    let mut current = vec![int(ids.0)];
    let mut initial = vec![int(ids.1)];
    for (c, _) in VARIANT_COLUMNS {
        current.push(if *c == "VariantID" { int(ids.0) } else { values.remove(c).unwrap_or(Value::Null) });
        initial.push(match *c {
            "VariantID" => int(ids.1),
            "VariantShowSeparator" => int(0),
            "VariantShowParam" => blob(shown_bytes(&[])),
            "BrushPatternNameVersion" => int(1),
            _ => Value::Null,
        });
    }
    [current, initial]
}

/// A sub tool's file (its materials go back in while its pictures are still the ones they gave).
pub fn write_one(item: &GroupItem) -> Vec<u8> {
    let s = item.settings;
    let mut kept = item.original.map_or_else(KeptMaterials::default, |o| kept_materials(o, item.kind, s));
    let id = fresh_id(item.name);
    let none = Value::Blob(vec![0]);
    let manager = vec![
        int(1),
        int(0),
        int(VERSION),
        Value::Blob(id.clone()),
        none.clone(),
        int(2),
        int(0),
        none.clone(),
        Value::Null,
        int(0),
        int(0),
        int(1),
    ];
    let node = node_row(1, id, item, &kept, none, (1, 2));
    let [current, initial] = settings_rows(s, &kept, (1, 2));
    let kept_rows = std::mem::take(&mut kept.rows);
    let own = own_picture_rows(s, &kept);
    let mut seq = vec![
        vec![Value::Text("Manager".into()), int(1)],
        vec![Value::Text("Node".into()), int(1)],
        vec![Value::Text("Variant".into()), int(2)],
    ];
    if !kept_rows.is_empty() {
        seq.push(vec![Value::Text("MaterialFile".into()), int(kept_rows.len() as i64)]);
    }
    if !own.is_empty() {
        seq.push(vec![Value::Text(OWN_TABLE.into()), int(own.len() as i64)]);
    }
    let sqls = [
        create("Manager", MANAGER_COLUMNS),
        "CREATE TABLE sqlite_sequence(name,seq)".to_owned(),
        create("Node", NODE_COLUMNS),
        create("Variant", VARIANT_COLUMNS),
        create("MaterialFile", MATERIAL_COLUMNS),
        create(OWN_TABLE, OWN_COLUMNS),
    ];
    let seq_cols = [("name", ""), ("seq", "")];
    let mut tables = vec![
        NewTable { sql: Some(&sqls[0]), rowid: Some(0), ..NewTable::new("Manager", &[], &[], vec![manager]) },
        NewTable { sql: Some(&sqls[1]), ..NewTable::new("sqlite_sequence", &seq_cols, &[], seq) },
        NewTable { sql: Some(&sqls[2]), rowid: Some(0), ..NewTable::new("Node", &[], &[], vec![node]) },
        NewTable { sql: Some(&sqls[3]), rowid: Some(0), ..NewTable::new("Variant", &[], &[], vec![current, initial]) },
    ];
    // the material folders' table only when there are folders (measured)
    if !kept_rows.is_empty() {
        tables.push(NewTable {
            sql: Some(&sqls[4]),
            rowid: Some(0),
            ..NewTable::new("MaterialFile", &[], &[], kept_rows)
        });
    }
    // our pictures, for our own import (passed over by the app we match: measured)
    if !own.is_empty() {
        tables.push(NewTable { sql: Some(&sqls[5]), rowid: Some(0), ..NewTable::new(OWN_TABLE, &[], &[], own) });
    }
    sqlitewrite::write(&tables)
}

/// The key a sub tool file is kept under: its bytes' fingerprint (the same file, the same key).
pub fn key_of(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

/// The sub tool a file gives, kept under `key`: its settings now are its defaults too (measured:
/// an import takes the file's current settings as the defaults).
pub fn sub_tool_of(file: SubToolFile, key: String) -> SubTool {
    let mut sub = SubTool {
        id: craftstudiopaint_engine::tools::SubToolId::default(),
        name: file.name,
        origin: String::new(),
        icon_colour: file.icon_colour,
        icon_picture: file.icon_picture,
        kept: Some(key),
        initial: file.settings.clone(),
        settings: file.settings,
        op_initial: file.op.clone(),
        op: file.op,
        locked: None,
    };
    sub.set_locked(file.locked);
    sub
}

/// A sub tool of a group brought in from the file kept under `key`.
pub fn group_sub_tool(file: SubToolFile, key: &str) -> SubTool {
    let kept = item_key(key, file.item);
    sub_tool_of(file, kept)
}

/// Whether `bytes` look like a sub tool file (a database with the sub tool tables).
pub fn is_sub_tool(bytes: &[u8]) -> bool {
    Opened::of(bytes).is_ok()
}

// ---------------------------------------------------------------- tool group files

/// The tool group files' extension.
pub const GROUP_EXTENSION: &str = "sutg";

/// A group's sub tools read from a tool group file (or a Photoshop brush file): the group's name
/// (the file's: measured) and its sub tools in order.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolGroupFile {
    pub name: String,
    pub sub_tools: Vec<SubToolFile>,
    /// Those that couldn't be read: their names and why.
    pub left: Vec<(String, String)>,
}

/// A file's name without its folders and its extension, made safe.
fn stem_of(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let base = match base.rfind('.') {
        Some(i) if i > 0 => base.get(..i).unwrap_or(base),
        _ => base,
    };
    base.chars().filter(|c| !c.is_control()).take(64).collect()
}

/// The sub tools of a group file as rows of its node table, in order: the root's first child, then each
/// one's next; one with sub tools under it (a group in a whole tool's file) stands for those. Never round
/// a loop. None in a sub tool file.
fn group_nodes(db: &sqlite::Database, nodes: &Table) -> Vec<usize> {
    let col = |n: &str| nodes.columns.iter().position(|c| c == n);
    let (Some(id_col), Some(first_col), Some(next_col)) =
        (col("NodeUuid"), col("NodeFirstChildUuid"), col("NodeNextUuid"))
    else {
        return Vec::new();
    };
    let mut places: HashMap<&[u8], usize> = HashMap::new();
    for (i, r) in nodes.rows.iter().enumerate() {
        if let Some(id) = r.get(id_col).and_then(Value::as_bytes) {
            places.entry(id).or_insert(i);
        }
    }
    let link = |row: usize, c: usize| {
        let id = nodes.rows.get(row)?.get(c).and_then(Value::as_bytes).filter(|b| b.len() > 1)?;
        places.get(id).copied()
    };
    let root = db.table("Manager").and_then(|m| {
        let c = m.columns.iter().position(|c| c == "RootUuid")?;
        places.get(m.rows.first()?.get(c)?.as_bytes()?).copied()
    });
    let mut waiting: Vec<usize> = root.and_then(|r| link(r, first_col)).into_iter().collect();
    let mut seen: std::collections::HashSet<usize> = root.into_iter().collect();
    let mut order = Vec::new();
    while let Some(i) = waiting.pop() {
        if !seen.insert(i) || order.len() >= MOST_SUB_TOOLS {
            continue;
        }
        waiting.extend(link(i, next_col));
        match link(i, first_col) {
            Some(child) => waiting.push(child),
            None => order.push(i),
        }
    }
    order
}

/// The most sub tools taken of one file.
const MOST_SUB_TOOLS: usize = 512;

/// Whether `bytes` are a tool group file (a sub tool database whose root holds sub tools).
pub fn is_group(bytes: &[u8]) -> bool {
    Opened::of(bytes).is_ok_and(|f| f.group)
}

/// Reads tool group file `name`: the group takes the file's name, each sub tool its own
/// (measured; a name the tool already has is numbered when it is added), with its settings. One that
/// can't be read is named, the others are taken.
pub fn read_group(name: &str, bytes: &[u8]) -> Result<ToolGroupFile, String> {
    let file = Opened::of(bytes)?;
    if !file.group {
        return Err("This isn't a tool group file.".to_owned());
    }
    let mats = Materials::of(&file.db);
    let (mut sub_tools, mut left) = (Vec::new(), Vec::new());
    for k in 0..file.order.len() {
        match file.sub_tool(k, &mats) {
            Ok(s) => sub_tools.push(s),
            Err(l) => left.push(l),
        }
    }
    if sub_tools.is_empty() {
        return Err(left.pop().map_or("The tool group file holds no sub tools.".to_owned(), |(_, why)| why));
    }
    let group = stem_of(name);
    let name = if group.trim().is_empty() { "Tool group".to_owned() } else { group };
    Ok(ToolGroupFile { name, sub_tools, left })
}

/// A Photoshop brush file `name`'s brushes as a group of sub tools of `kind` (measured: the group
/// named after the file, a sub tool for each preset by its name).
pub fn read_brushes(name: &str, bytes: &[u8], kind: ToolKind) -> Result<ToolGroupFile, String> {
    let subs = craftstudiopaint_engine::abr::sub_tools(bytes, kind).ok_or("This isn't a brush file.")?;
    if subs.is_empty() {
        return Err("The brush file holds no brushes.".to_owned());
    }
    let icon = icon_for(kind, "", "");
    let sub_tools = subs
        .into_iter()
        .enumerate()
        .map(|(item, (name, settings))| SubToolFile {
            name,
            kind,
            icon,
            settings,
            op: None,
            icon_colour: None,
            icon_picture: None,
            locked: false,
            item,
        })
        .collect();
    let group = stem_of(name);
    Ok(ToolGroupFile {
        name: if group.trim().is_empty() { "Brushes".to_owned() } else { group },
        sub_tools,
        left: Vec::new(),
    })
}

/// Whether `bytes` look like a Photoshop brush file.
pub fn is_brush_file(bytes: &[u8]) -> bool {
    !is_sub_tool(bytes) && craftstudiopaint_engine::abr::read_brushes(bytes).is_some_and(|b| !b.is_empty())
}

/// One sub tool going into a tool group file: its name, kind, icon, settings and the file it was
/// brought in from, if any.
pub struct GroupItem<'a> {
    pub name: &'a str,
    pub kind: ToolKind,
    pub icon: i32,
    pub settings: &'a BrushSettings,
    pub original: Option<Original<'a>>,
    pub look: Look,
}

impl<'a> GroupItem<'a> {
    /// Sub tool `sub` of group `group` of tool `tool`, called `name` in the file, what of the file it was
    /// brought in from is written back found among `files`.
    pub fn of(
        sub: &'a SubTool,
        name: &'a str,
        (tool, group): (&str, &str),
        files: &'a HashMap<String, Arc<Vec<u8>>>,
    ) -> GroupItem<'a> {
        GroupItem {
            name,
            kind: sub.settings.kind,
            icon: icon_for(sub.settings.kind, tool, group),
            settings: &sub.settings,
            original: original(files, sub),
            look: Look { colour: sub.icon_colour, picture: sub.icon_picture.clone(), locked: sub.is_locked() },
        }
    }
}

/// The group's tool group file (measured: the root node, then each sub tool linked to the next,
/// two settings rows each, the material folders saying which sub tool they belong to).
pub fn write_group(items: &[GroupItem]) -> Vec<u8> {
    let none = Value::Blob(vec![0]);
    let root = fresh_id("group root");
    let ids: Vec<Vec<u8>> = items.iter().map(|i| fresh_id(i.name)).collect();
    let n = items.len() as i64;
    let manager = vec![
        int(1),
        int(0),
        int(VERSION),
        Value::Blob(root.clone()),
        none.clone(),
        int(2 * n),
        int(0),
        none.clone(),
        Value::Null,
        int(0),
        int(0),
        int(1),
    ];
    let first = ids.first().map_or(none.clone(), |i| Value::Blob(i.clone()));
    let mut nodes = vec![vec![
        int(1),
        Value::Blob(root),
        Value::Text(String::new()),
        int(0),
        int(0),
        int(0),
        int(0),
        int(0),
        int(0),
        int(0),
        int(0),
        int(0),
        int(0),
        int(0),
        int(0),
        int(0),
        int(0),
        Value::Text(String::new()),
        none.clone(),
        first.clone(),
        first,
        int(0),
        int(0),
        Value::Null,
    ]];
    let (mut variants, mut materials, mut own) = (Vec::new(), Vec::new(), Vec::new());
    for (k, item) in items.iter().enumerate() {
        let mut kept =
            item.original.map_or_else(KeptMaterials::default, |o| kept_materials(o, item.kind, item.settings));
        let next = ids.get(k + 1).map_or(none.clone(), |i| Value::Blob(i.clone()));
        let numbers = (2 * k as i64 + 1, 2 * k as i64 + 2);
        nodes.push(node_row(k as i64 + 2, ids.get(k).cloned().unwrap_or_default(), item, &kept, next, numbers));
        variants.extend(settings_rows(item.settings, &kept, numbers));
        let kept_rows = std::mem::take(&mut kept.rows);
        let own_rows = own_picture_rows(item.settings, &kept);
        for mut row in kept_rows {
            if let Some(id) = row.first_mut() {
                *id = int(materials.len() as i64 + 1);
            }
            row.push(int(k as i64));
            materials.push(row);
        }
        for mut row in own_rows {
            if let Some(id) = row.first_mut() {
                *id = int(own.len() as i64 + 1);
            }
            row.push(int(k as i64));
            own.push(row);
        }
    }
    let mut seq = vec![
        vec![Value::Text("Manager".into()), int(1)],
        vec![Value::Text("Node".into()), int(nodes.len() as i64)],
        vec![Value::Text("Variant".into()), int(variants.len() as i64)],
    ];
    if !materials.is_empty() {
        seq.push(vec![Value::Text("MaterialFile".into()), int(materials.len() as i64)]);
    }
    if !own.is_empty() {
        seq.push(vec![Value::Text(OWN_TABLE.into()), int(own.len() as i64)]);
    }
    let mut material_columns = MATERIAL_COLUMNS.to_vec();
    material_columns.push(("NodeIndexForMaterial", "INTEGER"));
    let mut own_columns = OWN_COLUMNS.to_vec();
    own_columns.push(("Node", "INTEGER"));
    let sqls = [
        create("Manager", MANAGER_COLUMNS),
        "CREATE TABLE sqlite_sequence(name,seq)".to_owned(),
        create("Node", NODE_COLUMNS),
        create("Variant", VARIANT_COLUMNS),
        create("MaterialFile", &material_columns),
        create(OWN_TABLE, &own_columns),
    ];
    let seq_cols = [("name", ""), ("seq", "")];
    let mut tables = vec![
        NewTable { sql: Some(&sqls[0]), rowid: Some(0), ..NewTable::new("Manager", &[], &[], vec![manager]) },
        NewTable { sql: Some(&sqls[1]), ..NewTable::new("sqlite_sequence", &seq_cols, &[], seq) },
        NewTable { sql: Some(&sqls[2]), rowid: Some(0), ..NewTable::new("Node", &[], &[], nodes) },
        NewTable { sql: Some(&sqls[3]), rowid: Some(0), ..NewTable::new("Variant", &[], &[], variants) },
    ];
    if !materials.is_empty() {
        tables.push(NewTable {
            sql: Some(&sqls[4]),
            rowid: Some(0),
            ..NewTable::new("MaterialFile", &[], &[], materials)
        });
    }
    if !own.is_empty() {
        tables.push(NewTable { sql: Some(&sqls[5]), rowid: Some(0), ..NewTable::new(OWN_TABLE, &[], &[], own) });
    }
    sqlitewrite::write(&tables)
}

#[path = "sut_ops.rs"]
mod ops;

#[cfg(test)]
#[path = "sut_tests.rs"]
mod file_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::tools::ToolSet;

    #[test]
    fn our_pictures_come_back_from_our_files_and_round_tips_go_to_the_app_we_match() {
        let set = ToolSet::defaults();
        let pencil = set.settings().clone();
        assert!(!pencil.tip.pictures.is_empty() && pencil.texture.paper.is_some());
        let bytes = write("Pencil", pencil.kind, 102, &pencil, None);
        let db = sqlite::open(&bytes).unwrap();
        // for the app we match: a round tip and no paper; ours in their own table
        let v = db.table("Variant").unwrap();
        let col = |n: &str| v.columns.iter().position(|c| c == n).unwrap();
        assert_eq!(v.rows[0][col("BrushUsePatternImage")], Value::Int(0));
        assert_eq!(v.rows[0][col("TextureImage")], Value::Null);
        let own = db.table(OWN_TABLE).unwrap();
        let pictures = pencil.tip.pictures.len()
            + pencil.dual.tip.pictures.len()
            + usize::from(pencil.texture.paper.is_some())
            + usize::from(pencil.dual.texture.paper.is_some());
        assert_eq!(own.rows.len(), pictures, "the tips, the papers and the second tip");
        // our import takes them back: our own pictures by their numbers
        let back = read("Pencil.sut", &bytes).unwrap();
        assert_eq!(back.settings, pencil);
        // a picture brought in (not one of ours) travels as its pixels
        let mut px = vec![0u8; materials::TIP_SIZE * materials::TIP_SIZE];
        for (i, p) in px.iter_mut().enumerate() {
            *p = if (i / materials::TIP_SIZE) % 16 < 8 { 255 } else { 0 };
        }
        let stripes = materials::add_tip(px, "Stripes").unwrap();
        let mut s = pencil.clone();
        s.tip.pictures = vec![stripes];
        let again = read("Striped.sut", &write("Striped", s.kind, 102, &s, None)).unwrap();
        assert_eq!(again.settings.tip.pictures, vec![stripes], "the same pixels: the same picture");
        // and one three times as wide as it is tall with its own sides
        let wide = TipPicture::from_rgba(90, 30, &[0, 0, 0, 255].repeat(90 * 30));
        s.tip.pictures = vec![materials::add_tip_picture(wide, "Wide").unwrap()];
        let again = read("Wide.sut", &write("Wide", s.kind, 102, &s, None)).unwrap();
        assert_eq!(again.settings.tip.pictures, s.tip.pictures);
    }

    #[test]
    fn every_default_sub_tool_comes_back_from_its_file() {
        let set = ToolSet::defaults();
        let mut n = 0;
        for t in &set.tools {
            for g in &t.groups {
                for sub in g.sub_tools.iter().filter(|s| s.op.is_none()) {
                    let s = &sub.settings;
                    let bytes = write(&sub.name, s.kind, icon_for(s.kind, &t.name, &g.name), s, None);
                    let back = read(&format!("{}.sut", sub.name), &bytes).unwrap();
                    assert_eq!(back.name, sub.name);
                    assert_eq!(back.kind, s.kind);
                    // our own pictures too, from their table
                    assert_eq!(&back.settings, s, "{}", sub.name);
                    n += 1;
                }
            }
        }
        assert_eq!(n, 77);
    }

    #[test]
    fn our_files_have_the_tables_and_rows_the_app_we_match_takes() {
        let s = ToolSet::defaults().settings().clone();
        let bytes = write("My pencil", s.kind, 102, &s, None);
        let db = sqlite::open(&bytes).unwrap();
        let names: Vec<String> = db.tables().into_iter().map(|t| t.0).collect();
        assert_eq!(
            names,
            ["Manager", "sqlite_sequence", "Node", "Variant", OWN_TABLE],
            "no material table without materials"
        );
        let v = db.table("Variant").unwrap();
        assert_eq!(v.columns.len(), 192, "as the files have them (measured)");
        assert_eq!(v.rows.len(), 2);
        // the defaults' row: only its number, the separator, an empty shown list and the names' version
        let filled: Vec<&str> =
            v.columns.iter().zip(&v.rows[1]).filter(|(_, x)| **x != Value::Null).map(|(c, _)| c.as_str()).collect();
        assert_eq!(
            filled,
            ["_PW_ID", "VariantID", "VariantShowSeparator", "VariantShowParam", "BrushPatternNameVersion"]
        );
        let node = db.table("Node").unwrap();
        let col = |n: &str| node.columns.iter().position(|c| c == n).unwrap();
        assert_eq!(node.rows[0][col("NodeName")], Value::Text("My pencil".into()));
        assert_eq!(node.rows[0][col("NodeOutputOp")], Value::Int(11));
        assert_eq!(
            (node.rows[0][col("NodeVariantID")].clone(), node.rows[0][col("NodeInitVariantID")].clone()),
            (Value::Int(1), Value::Int(2))
        );
        let seq = db.table("sqlite_sequence").unwrap();
        assert_eq!(seq.rows.len(), 4);
        // the pencil's own picture isn't a material: a round tip goes in its place
        let use_col = v.columns.iter().position(|c| c == "BrushUsePatternImage").unwrap();
        assert_eq!(v.rows[0][use_col], Value::Int(0));
        assert!(is_sub_tool(&bytes) && !is_sub_tool(b"not a database"));
    }

    /// A tar of `files` as the material folders keep them.
    fn tar(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, data) in files {
            let mut head = vec![0u8; 512];
            head[..name.len()].copy_from_slice(name.as_bytes());
            let size = format!("{:011o}\0", data.len());
            head[124..136].copy_from_slice(size.as_bytes());
            head[156] = b'0';
            out.extend_from_slice(&head);
            out.extend_from_slice(data);
            out.resize(out.len().div_ceil(512) * 512, 0);
        }
        out.extend_from_slice(&[0u8; 1024]);
        out
    }

    fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, w, h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            let mut wr = e.write_header().unwrap();
            wr.write_image_data(rgba).unwrap();
        }
        out
    }

    fn material_list(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&8u32.to_be_bytes());
        out.extend_from_slice(&(entries.len() as u32).to_be_bytes());
        for (path, name) in entries {
            let p: Vec<u8> = path.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            let n: Vec<u8> = name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            let mut item = Vec::new();
            item.extend_from_slice(&(p.len() as u32).to_be_bytes());
            item.extend_from_slice(&p);
            item.extend_from_slice(&3u32.to_be_bytes());
            item.extend_from_slice(&(n.len() as u32).to_be_bytes());
            item.extend_from_slice(&n);
            item.extend_from_slice(&1u32.to_be_bytes());
            out.extend_from_slice(&(item.len() as u32 + 4).to_be_bytes());
            out.extend_from_slice(&item);
        }
        out
    }

    /// A file shaped as the app we match exports one with a picture tip and a paper: its
    /// materials' folders hold an encrypted-looking picture (never opened) and plain thumbnails, the tip's
    /// as opaque as `tip_alpha`.
    fn file_with_materials(tip_alpha: u8) -> Vec<u8> {
        let mut s = BrushSettings::round(30.0);
        s.kind = ToolKind::Brush;
        s.ink.opacity = 80.0;
        let base = write("Base", ToolKind::Brush, 104, &s, None);
        let db = sqlite::open(&base).unwrap();
        let v = db.table("Variant").unwrap();
        let col = |n: &str| v.columns.iter().position(|c| c == n).unwrap();
        let mut current = v.rows[0].clone();
        // a tall black shape on clear, and a paper dark on its left half
        let (tw, th) = (10u32, 20u32);
        let tip_px: Vec<u8> = (0..tw * th).flat_map(|_| [0, 0, 0, tip_alpha]).collect();
        let paper_px: Vec<u8> =
            (0..16u32 * 16).flat_map(|i| if i % 16 < 8 { [0, 0, 0, 255] } else { [255, 255, 255, 0] }).collect();
        let tip_path = ".:Paint106:aa:data:material_0.layer";
        let paper_path = ".:Paint110:bb:data:material_0.layer";
        current[col("BrushUsePatternImage")] = Value::Int(1);
        current[col("BrushPatternImageArray")] = Value::Blob(material_list(&[(tip_path, "Tip one")]));
        current[col("TextureImage")] = Value::Blob(material_list(&[(paper_path, "Paper one")]));
        current[col("TextureDensity")] = Value::Int(70);
        let folder = |thumb: Vec<u8>| {
            Value::Blob(tar(&[
                ("catalog.zip", b"\x89C2F\r\n\x1a\nsecret"),
                ("data/material_0.layer", b"\x89C2F\r\n\x1a\nsecret"),
                ("thumbnail/thumbnail.png", &thumb),
            ]))
        };
        let mats = vec![
            vec![
                Value::Int(1),
                Value::Int(1),
                Value::Text(tip_path.into()),
                Value::Int(0),
                folder(png(tw, th, &tip_px)),
                Value::Text(String::new()),
                Value::Text(String::new()),
            ],
            vec![
                Value::Int(2),
                Value::Int(1),
                Value::Text(paper_path.into()),
                Value::Int(0),
                folder(png(16, 16, &paper_px)),
                Value::Text(String::new()),
                Value::Text(String::new()),
            ],
        ];
        let sqls = [
            create("Node", NODE_COLUMNS),
            create("Variant", VARIANT_COLUMNS),
            create("MaterialFile", MATERIAL_COLUMNS),
        ];
        let node = db.table("Node").unwrap().rows;
        let initial = v.rows[1].clone();
        sqlitewrite::write(&[
            NewTable { sql: Some(&sqls[0]), rowid: Some(0), ..NewTable::new("Node", &[], &[], node) },
            NewTable {
                sql: Some(&sqls[1]),
                rowid: Some(0),
                ..NewTable::new("Variant", &[], &[], vec![current, initial])
            },
            NewTable { sql: Some(&sqls[2]), rowid: Some(0), ..NewTable::new("MaterialFile", &[], &[], mats) },
        ])
    }

    #[test]
    fn a_tip_whose_picture_cant_be_read_comes_in_round_and_says_so() {
        let whole = read("Wet.sut", &file_with_materials(255)).unwrap().settings;
        assert!(!whole.tip.unread && !whole.tip.pictures.is_empty());
        // its thumbnail empty: a brush of it would lay nothing
        let file = file_with_materials(0);
        let got = read("Wet.sut", &file).unwrap();
        assert!(got.settings.tip.unread && got.settings.tip.pictures.is_empty());
        assert!(got.settings.texture.paper.is_some());
        // what the file names goes back as it was
        let again = write(&got.name, got.kind, got.icon, &got.settings, Some(&file));
        assert_eq!(sqlite::open(&again).unwrap().table("MaterialFile").unwrap().rows.len(), 2);
        assert!(read("Wet.sut", &again).unwrap().settings.tip.unread);
        // a brush whose tip is a circle says nothing
        let round = write("R", ToolKind::Pen, 104, &BrushSettings::round(5.0), None);
        assert!(!read("R.sut", &round).unwrap().settings.tip.unread);
    }

    #[test]
    fn a_files_materials_come_in_as_their_thumbnails_and_go_back_untouched() {
        let file = file_with_materials(255);
        let got = read("C:/brushes/Wet one.SUT", &file).unwrap();
        assert_eq!(got.name, "Wet one", "the file's name without its extension (measured)");
        assert_eq!(got.kind, ToolKind::Brush);
        assert_eq!(
            (got.settings.size.value, got.settings.ink.opacity, got.settings.texture.density),
            (30.0, 80.0, 70.0)
        );
        // the tip: the thumbnail fitted in proportion
        let tip = got.settings.tip.pictures.first().copied().unwrap();
        assert!(tip >= materials::ADDED);
        assert_eq!(materials::tip_name(tip), "Tip one");
        let img = materials::tip_image(tip).unwrap();
        assert!(img.sample(0.5, 0.5, 1.0 / 128.0) > 0.99 && img.sample(0.1, 0.5, 1.0 / 128.0) < 0.01);
        // the paper: paint holds where the thumbnail is opaque (its dark left half), none where clear
        let paper = got.settings.texture.paper.unwrap();
        assert_eq!(materials::paper_name(paper), "Paper one");
        let p = materials::paper_image(paper).unwrap();
        // (a thumbnail that small is the picture itself, a pixel to a canvas pixel)
        assert_eq!(p.across(), 16.0);
        assert!(p.sample(4.0, 8.0) > 0.95 && p.sample(12.0, 8.0) < 0.05);
        // written again from where it came: its lists and folders go back as they were
        let again = write(&got.name, got.kind, got.icon, &got.settings, Some(&file));
        let db = sqlite::open(&again).unwrap();
        let m = db.table("MaterialFile").unwrap();
        assert_eq!(m.rows.len(), 2);
        let orig = sqlite::open(&file).unwrap().table("MaterialFile").unwrap();
        assert_eq!(m.rows[0][4], orig.rows[0][4], "the folder's bytes untouched");
        assert_eq!(read("Wet one.sut", &again).unwrap().settings, got.settings);
        // a picture changed since: our own goes in our table (a round tip for the app we match)
        let mut changed = got.settings.clone();
        changed.tip.pictures = vec![craftstudiopaint_engine::materials::tip::CHALK];
        changed.texture.paper = Some(0);
        let ours = write("Changed", ToolKind::Brush, 104, &changed, Some(&file));
        let back = read("Changed.sut", &ours).unwrap();
        assert_eq!(back.settings.tip.pictures, changed.tip.pictures);
        assert_eq!(back.settings.texture.paper, Some(0));
        assert!(sqlite::open(&ours).unwrap().table("MaterialFile").is_none());
    }

    #[test]
    fn damaged_and_foreign_files_are_refused_and_older_heads_read() {
        assert!(read("x.sut", b"nothing").is_err());
        assert!(read("x.sut", &sqlitewrite::write(&[])).is_err());
        // a selection sub tool isn't a drawing one
        let s = BrushSettings::round(10.0);
        let bytes = write("Lasso", ToolKind::Pen, 0, &s, None);
        let db = sqlite::open(&bytes).unwrap();
        let mut node = db.table("Node").unwrap().rows;
        let out_col = NODE_COLUMNS.iter().position(|c| c.0 == "NodeOutputOp").unwrap() + 1;
        node[0][out_col] = Value::Int(20);
        let sqls = [create("Node", NODE_COLUMNS), create("Variant", VARIANT_COLUMNS)];
        let lasso = sqlitewrite::write(&[
            NewTable { sql: Some(&sqls[0]), rowid: Some(0), ..NewTable::new("Node", &[], &[], node) },
            NewTable {
                sql: Some(&sqls[1]),
                rowid: Some(0),
                ..NewTable::new("Variant", &[], &[], db.table("Variant").unwrap().rows)
            },
        ]);
        assert_eq!(read("Lasso.sut", &lasso), Err("The app has no such kind of sub tool yet.".to_owned()));
        // cut short: refused or read, never a crash
        let _ = read("Lasso.sut", &bytes[..bytes.len() / 2]);
        assert_eq!(kind_of(20), None);
        assert_eq!(kind_of(14), Some(ToolKind::Pen));
        // a 40-byte head: no tilt maximum, no velocity graph
        let mut old: Vec<u8> =
            [40i32, 0xF0, 0x10, 30, 100, 0, 0, 0, 0, 0].iter().flat_map(|w| w.to_be_bytes()).collect();
        old.truncate(40);
        let e = effector_of(&old).unwrap();
        assert_eq!((e.on, e.pressure_min, e.tilt_max), (0x10, 0.3, 1.0));
        // the effector written and read again
        let mut e = Effector::pressure(0.25);
        e.random_min = -1.0;
        e.tilt_max = 1.5;
        e.pressure_curve = Curve::new(&[(0.0, 0.0), (0.4, 0.7), (1.0, 1.0)]);
        assert_eq!(effector_of(&effector_bytes(&e)).unwrap(), e);
        assert!(effector_of(&[0, 0, 0, 1]).is_none());
        assert!(material_refs(&[0, 0, 0, 8, 0, 0, 0, 5]).is_empty());
        assert!(tar_files(&[1u8; 100]).is_empty());
    }

    /// Our files for opening in the app we match (local only): a few defaults, and one of its own
    /// files brought in and written out again.
    #[test]
    #[ignore]
    fn write_samples_for_the_reference() {
        let dir = std::path::PathBuf::from(std::env::var("SUT_OUT").unwrap());
        let set = ToolSet::defaults();
        for (tool, sub, file) in [
            ("Pen", "G-pen", "ours_gpen"),
            ("Sketch", "Pencil", "ours_pencil"),
            ("Brush", "Round watercolour", "ours_roundwc"),
            ("Brush", "Oil paint", "ours_oil"),
            ("Eraser", "Soft", "ours_soft_eraser"),
        ] {
            let t = &set.tools[set.find(tool).unwrap()];
            let (g, s) =
                t.groups.iter().find_map(|g| g.sub_tools.iter().find(|s| s.name == sub).map(|s| (g, s))).unwrap();
            let bytes = write(&s.name, s.settings.kind, icon_for(s.settings.kind, &t.name, &g.name), &s.settings, None);
            std::fs::write(dir.join(format!("{file}.sut")), bytes).unwrap();
        }
        if let Ok(src) = std::env::var("SUT_SAMPLES") {
            let path = std::path::Path::new(&src).join("ref_pencil.sut");
            let bytes = std::fs::read(&path).unwrap();
            let got = read("ref_pencil.sut", &bytes).unwrap();
            let again = write("Pencil again", got.kind, got.icon, &got.settings, Some(&bytes));
            std::fs::write(dir.join("ours_pencil_again.sut"), again).unwrap();
        }
    }

    /// The app we match's own files, exported by it into the scratchpad (local only).
    #[test]
    #[ignore]
    fn the_reference_files_read() {
        let dir = std::env::var("SUT_SAMPLES").unwrap_or_default();
        let mut n = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let p = entry.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if !name.starts_with("ref_") {
                continue;
            }
            let bytes = std::fs::read(&p).unwrap();
            let got = read(&name, &bytes).unwrap();
            eprintln!(
                "{name}: {:?} size {:?} opacity {} tips {:?} paper {:?} shown {:?}",
                got.kind,
                got.settings.size,
                got.settings.ink.opacity,
                got.settings.tip.pictures,
                got.settings.texture.paper,
                got.settings.shown
            );
            n += 1;
        }
        assert!(n >= 10);
    }

    #[test]
    fn a_files_shown_list_comes_in_whole_and_an_older_file_of_ours_by_the_lists_own_numbers() {
        let mut s = BrushSettings::round(20.0);
        let back = |s: &BrushSettings| {
            read("x.sut", &write("x", ToolKind::Pen, 101, s, None)).expect("it reads").settings.shown
        };
        s.shown = vec![1000, 1003, 10, 1910, 1190, 40, 41, 42, 50, 1230, 1241, 1162];
        assert_eq!(back(&s), s.shown);
        // a list of one, and an empty one, as they are
        s.shown = vec![40];
        assert_eq!(back(&s), [40]);
        s.shown = Vec::new();
        assert_eq!(back(&s), Vec::<u32>::new());
        // written by a version that put our own numbers in: Enable snapping, Sharp angles
        s.shown = vec![1000, 8165, 8160, 40];
        assert_eq!(back(&s), [1000, 1230, 1190, 40]);
    }

    #[test]
    fn a_tool_group_file_carries_each_sub_tool_and_comes_back_whole() {
        let set = ToolSet::defaults();
        let group = set.group().unwrap();
        let items: Vec<GroupItem> = group
            .sub_tools
            .iter()
            .take(3)
            .map(|s| GroupItem {
                name: &s.name,
                kind: s.settings.kind,
                icon: 102,
                settings: &s.settings,
                original: None,
                look: Look::default(),
            })
            .collect();
        let bytes = write_group(&items);
        assert!(is_group(&bytes) && is_sub_tool(&bytes));
        // a single sub tool's file isn't a group's
        let one = &group.sub_tools[0];
        assert!(!is_group(&write(&one.name, one.settings.kind, 102, &one.settings, None)));
        // the measured shape: a root, then each sub tool linked to the next, two rows of settings each
        let db = sqlite::open(&bytes).unwrap();
        assert_eq!(db.table("Node").unwrap().rows.len(), 4);
        assert_eq!(db.table("Variant").unwrap().rows.len(), 6);
        let back = read_group("Folder/My pencils.sutg", &bytes).unwrap();
        assert_eq!(back.name, "My pencils");
        assert_eq!(back.sub_tools.len(), 3);
        for (b, s) in back.sub_tools.iter().zip(&group.sub_tools) {
            assert_eq!(b.name, s.name);
            assert_eq!(b.settings, s.settings, "{}", s.name);
        }
        assert!(read_group("x.sutg", b"nonsense").is_err());
        // cut short anywhere: refused, never a crash
        for n in (0..bytes.len()).step_by(997) {
            let _ = read_group("cut.sutg", &bytes[..n]);
        }
    }

    /// Our tool group file of the pencil group, for opening in the app we match (run by hand:
    /// `SUT_OUT=<folder> cargo test -p craftstudiopaint-core dump_our_group -- --ignored`).
    #[test]
    #[ignore]
    fn dump_our_group_file() {
        let Some(dir) = std::env::var_os("SUT_OUT") else { return };
        let set = ToolSet::defaults();
        let group = set.group().unwrap();
        let items: Vec<GroupItem> = group
            .sub_tools
            .iter()
            .map(|s| GroupItem {
                name: &s.name,
                kind: s.settings.kind,
                icon: 102,
                settings: &s.settings,
                original: None,
                look: Look::default(),
            })
            .collect();
        std::fs::write(std::path::Path::new(&dir).join("ours.sutg"), write_group(&items)).unwrap();
    }
}
