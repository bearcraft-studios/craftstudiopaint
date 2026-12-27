//! Files: the app's own project format (every layer kept), and PNG and PSD exports.
//!
//! **The project file** is our own: the 8 bytes `CRAFTPNT`, a big-endian u32 version, a u32
//! length and that many bytes of JSON (the canvas, the paper and the layer tree with every
//! setting), then the pictures the JSON names by their index, each a u32 length and that many
//! bytes of zlib-compressed tiles (each tile: its column and row as u32, then 64 × 64 premultiplied
//! RGBA pixels). Vector strokes keep their paths and the default sub tool they were drawn with
//! (with their size and opacity); text keeps its text. Reading is lenient: what can't be read is
//! left out, never a crash.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use craftstudiopaint_engine::adjust::{Correction, Curve, Levels};
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::comic::{
    Balloon, BalloonShape, BasePoint, CurvePoint, StreamKind, StreamSettings, Streams, Tail, TailBend,
};
use craftstudiopaint_engine::compose::Composite;
use craftstudiopaint_engine::document::{Document, Layer, LayerBlend, LayerKind, Mask, Paper};
use craftstudiopaint_engine::fills::{
    BORDER_MAX, BORDER_MIN, BORDER_THICKNESS, Border, Expression, Gradient, GradientEdge, GradientShape, GradientStop,
    LayerColour, MONO_THRESHOLD, Tone, ToneShape,
};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::raster::{Flats, Px, Raster, TILE, TILE_BYTES, Tile};
use craftstudiopaint_engine::rulers::Ruler;
use craftstudiopaint_engine::stroke::PathPoint;
use craftstudiopaint_engine::subtool::{BlendMode, BrushSettings};
use craftstudiopaint_engine::text::TextBox;
use craftstudiopaint_engine::tools::ToolSet;
use craftstudiopaint_engine::vector::{CurveKind, VectorStroke};
use serde_json::{Value, json};

use crate::brushfile::Brushes;
use crate::memory::Room;

/// The project file's extension and its first bytes.
pub const EXTENSION: &str = "craft";
/// The extension project files had before (still opened; saving one asks where, as `.craft`).
pub const OLD_EXTENSION: &str = "craftpaint";
const MAGIC: &[u8; 8] = b"CRAFTPNT";
const VERSION: u32 = 1;
/// The most a file's JSON or one picture may unpack to.
const MAX_LAYERS: usize = 10_000;

/// Why a file couldn't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileError {
    NotOurs,
    Newer(u32),
    Damaged(&'static str),
    /// More than the device's memory holds: why, in words.
    TooLarge(String),
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileError::NotOurs => write!(f, "This isn't a {} file.", crate::APP_NAME),
            FileError::Newer(v) => write!(f, "This file was saved by a newer version (format {v})."),
            FileError::Damaged(what) => write!(f, "This file is damaged ({what})."),
            FileError::TooLarge(why) => f.write_str(why),
        }
    }
}

// ---- writing ----

fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_be_bytes());
}

fn len32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Added to the column and row of a tile off the canvas, so that no place on a canvas is one.
const OFF_PLACE: i32 = 1 << 20;
/// The most tiles off the canvas a picture's file holds (256 MB of them unpacked).
const OFF_TILES: usize = 16_384;

/// A raster's painted tiles, compressed: a tile after another, so that no picture is held unpacked whole
/// (several are made at once).
fn tiles_blob(r: &Raster) -> Vec<u8> {
    let mut packer = Packer::new();
    each_record(r, |b| packer.put(b));
    packer.finish().unwrap_or_else(|| tiles_blob_long(r))
}

/// [`tiles_blob`] as it was, all tiles beside one another first: what it is checked against, and what is
/// left should it fail.
fn tiles_blob_long(r: &Raster) -> Vec<u8> {
    let mut raw = Vec::new();
    each_record(r, |b| raw.extend_from_slice(b));
    miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6)
}

/// Hands `put` a raster's painted tiles as the file has them, each its column, its row and its pixels.
fn each_record(r: &Raster, mut put: impl FnMut(&[u8])) {
    let mut record = |x: u32, y: u32, t: &Tile| {
        put(&x.to_be_bytes());
        put(&y.to_be_bytes());
        put(&t.px.read());
    };
    let (cols, rows) = r.grid();
    for ty in 0..rows {
        for tx in 0..cols {
            if let Some(t) = r.tile(tx, ty)
                && !t.is_clear()
            {
                record(tx, ty, t);
            }
        }
    }
    // what lies off the canvas, its places written apart from the canvas's (older readers skip them)
    for ((tx, ty), t) in r.off_tiles().filter(|(_, t)| !t.is_clear()).take(OFF_TILES) {
        record((tx + OFF_PLACE) as u32, (ty + OFF_PLACE) as u32, t);
    }
}

/// Bytes packed as they come, as `compress_to_vec_zlib` packs them at level 6.
struct Packer {
    state: Box<miniz_oxide::deflate::core::CompressorOxide>,
    piece: Vec<u8>,
    out: Vec<u8>,
    sound: bool,
}

impl Packer {
    fn new() -> Packer {
        use miniz_oxide::deflate::core::{CompressorOxide, create_comp_flags_from_zip_params};
        let state = Box::new(CompressorOxide::new(create_comp_flags_from_zip_params(6, 1, 0)));
        Packer { state, piece: vec![0; 1 << 15], out: Vec::new(), sound: true }
    }

    fn put(&mut self, bytes: &[u8]) {
        self.feed(bytes, miniz_oxide::deflate::core::TDEFLFlush::None);
    }

    /// All of it packed; none when it went wrong.
    fn finish(mut self) -> Option<Vec<u8>> {
        self.feed(&[], miniz_oxide::deflate::core::TDEFLFlush::Finish);
        self.sound.then_some(self.out)
    }

    fn feed(&mut self, mut bytes: &[u8], flush: miniz_oxide::deflate::core::TDEFLFlush) {
        use miniz_oxide::deflate::core::{TDEFLFlush, TDEFLStatus, compress};
        while self.sound {
            let (status, used, made) = compress(&mut self.state, bytes, &mut self.piece, flush);
            self.out.extend_from_slice(self.piece.get(..made).unwrap_or_default());
            bytes = bytes.get(used..).unwrap_or_default();
            match status {
                TDEFLStatus::Done => return,
                TDEFLStatus::Okay if flush == TDEFLFlush::None && bytes.is_empty() => return,
                TDEFLStatus::Okay if used + made > 0 => {}
                _ => self.sound = false,
            }
        }
    }
}

fn rgba(c: Rgba) -> Value {
    json!([c.r, c.g, c.b, c.a])
}

/// The default sub tool whose settings these are (size and opacity aside), as names.
fn sub_tool_of(set: &ToolSet, s: &BrushSettings) -> Option<[String; 3]> {
    for t in &set.tools {
        for g in &t.groups {
            for sub in &g.sub_tools {
                let mut d = sub.initial.clone();
                d.size = s.size;
                d.ink.opacity = s.ink.opacity;
                if &d == s {
                    return Some([t.name.clone(), g.name.clone(), sub.name.clone()]);
                }
            }
        }
    }
    None
}

fn stroke_json(set: &ToolSet, s: &VectorStroke, brushes: &mut Brushes) -> Value {
    let path: Vec<Value> = s
        .path
        .iter()
        .map(|p| json!([p.x, p.y, p.pressure, p.tilt, p.azimuth, p.twist, p.time, p.speed, p.scale, p.opacity]))
        .collect();
    let held = s.held.as_ref().map(|h| brushes.held.line(h));
    json!({
        "brush": brushes.number(&s.settings),
        // (for builds from before the brushes were kept)
        "tool": sub_tool_of(set, &s.settings),
        "size": s.settings.size.value,
        "size_tens": s.settings.size.tens,
        "opacity": s.settings.ink.opacity,
        "path": path,
        "pins": s.pins,
        "corners": s.corners,
        "fitted": s.fitted,
        "colour": rgba(s.colour),
        "sub": rgba(s.sub),
        "zoom": s.zoom,
        "seed": s.seed,
        "curve": s.curve.code(),
        "held": held,
    })
}

/// A correction layer's correction as kept.
pub(crate) fn correction_json(c: &Correction) -> Value {
    match c {
        Correction::BrightnessContrast { brightness, contrast } => {
            json!({ "kind": "brightness", "brightness": brightness, "contrast": contrast })
        }
        Correction::HueSaturation { hue, saturation, luminosity } => {
            json!({ "kind": "hue", "hue": hue, "saturation": saturation, "luminosity": luminosity })
        }
        Correction::Posterize { levels } => json!({ "kind": "posterize", "levels": levels }),
        Correction::Reverse => json!({ "kind": "reverse" }),
        Correction::Levels(ls) => json!({
            "kind": "levels",
            "levels": ls.iter().map(|l| [l.shadow, l.middle, l.highlight, l.out_low, l.out_high]).collect::<Vec<_>>(),
        }),
        Correction::ToneCurve(cs) => json!({
            "kind": "curve",
            "curves": cs.iter().map(|c| c.points.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>()).collect::<Vec<_>>(),
        }),
        Correction::ColourBalance { levels, keep } => json!({ "kind": "balance", "levels": levels, "keep": keep }),
        Correction::Binarize { threshold, keep_alpha } => {
            json!({ "kind": "binarize", "threshold": threshold, "keep": keep_alpha })
        }
        // made only by Edit › Tonal Correction, never a layer's
        Correction::ColorMatch(_) => json!({ "kind": "color_match" }),
        // a stop's ticked mixing rate curve's points after its colour, as gradient layers' stops
        Correction::GradientMap(m) => json!({
            "kind": "gradient_map",
            "stops": m.stops.iter().enumerate().map(|(i, (at, c))| match m.curve(i) {
                Some(curve) => json!([at, c[0], c[1], c[2],
                    curve.points().iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>()]),
                None => json!([at, c[0], c[1], c[2]]),
            }).collect::<Vec<_>>(),
            "mix": m.mix,
            "correction": m.correction,
        }),
    }
}

/// A kept correction read back (none when it can't be read).
pub(crate) fn correction_from(v: &Value) -> Option<Correction> {
    let n = |k: &str, lo: f32, hi: f32| v.get(k).and_then(Value::as_f64).map_or(0.0, |x| (x as f32).clamp(lo, hi));
    let nums = |x: &Value| -> Vec<f32> {
        x.as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .map(|f| f as f32)
            .filter(|f| f.is_finite())
            .collect()
    };
    Some(match v.get("kind")?.as_str()? {
        "brightness" => Correction::BrightnessContrast {
            brightness: n("brightness", -100.0, 100.0),
            contrast: n("contrast", -100.0, 100.0),
        },
        "hue" => Correction::HueSaturation {
            hue: n("hue", -180.0, 180.0),
            saturation: n("saturation", -100.0, 100.0),
            luminosity: n("luminosity", -100.0, 100.0),
        },
        "posterize" => Correction::Posterize { levels: n("levels", 2.0, 20.0) as u32 },
        "reverse" => Correction::Reverse,
        "levels" => {
            let mut out = [Levels::default(); 4];
            for (o, l) in out.iter_mut().zip(v.get("levels")?.as_array()?) {
                if let [shadow, middle, highlight, out_low, out_high] = nums(l)[..] {
                    *o = Levels { shadow, middle, highlight, out_low, out_high };
                }
            }
            Correction::Levels(out)
        }
        "curve" => {
            let mut out: [Curve; 4] = Default::default();
            for (o, c) in out.iter_mut().zip(v.get("curves")?.as_array()?) {
                let points: Vec<(f32, f32)> = c
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| match nums(p)[..] {
                        [x, y] => Some((x.clamp(0.0, 255.0), y.clamp(0.0, 255.0))),
                        _ => None,
                    })
                    .take(Curve::MAX_POINTS)
                    .collect();
                if points.len() >= 2 {
                    *o = Curve { points };
                }
            }
            Correction::ToneCurve(out)
        }
        "balance" => {
            let mut levels = [[0.0f32; 3]; 3];
            for (o, l) in levels.iter_mut().zip(v.get("levels")?.as_array()?) {
                for (x, y) in o.iter_mut().zip(nums(l)) {
                    *x = y.clamp(-100.0, 100.0);
                }
            }
            Correction::ColourBalance { levels, keep: v.get("keep").and_then(Value::as_bool).unwrap_or(true) }
        }
        "binarize" => Correction::Binarize {
            threshold: n("threshold", 1.0, 255.0) as u32,
            keep_alpha: v.get("keep").and_then(Value::as_bool).unwrap_or(false),
        },
        "gradient_map" => {
            let read: Vec<_> = v
                .get("stops")?
                .as_array()?
                .iter()
                .take(64)
                .filter_map(|s| match nums(s).get(..4) {
                    Some(&[at, r, g, b]) => Some((
                        (at, [r, g, b].map(|c| c.round().clamp(0.0, 255.0) as u8)),
                        s.get(4).and_then(Value::as_array).map(|pts| {
                            let pts: Vec<(f32, f32)> = pts
                                .iter()
                                .take(32)
                                .filter_map(|p| {
                                    let p = p.as_array()?;
                                    Some((p.first()?.as_f64()? as f32, p.get(1)?.as_f64()? as f32))
                                })
                                .collect();
                            craftstudiopaint_engine::curve::Curve::new(&pts)
                        }),
                    )),
                    _ => None,
                })
                .collect();
            let (stops, curves): (Vec<_>, Vec<_>) = read.into_iter().unzip();
            let mut m = craftstudiopaint_engine::gradmap::GradientMap::new(Vec::new());
            (m.stops, m.curves) = (stops, curves);
            m.mix = n("mix", 0.0, 3.0) as u8;
            m.correction = v.get("correction").and_then(Value::as_u64).map_or(m.correction, |c| c.min(4) as u8);
            m.tidy();
            Correction::GradientMap(m)
        }
        _ => return None,
    })
}

fn kind_name(k: LayerKind) -> &'static str {
    match k {
        LayerKind::Raster => "raster",
        LayerKind::Vector => "vector",
        LayerKind::Fill => "fill",
        LayerKind::Gradient => "gradient",
        LayerKind::Text => "text",
        LayerKind::Folder => "folder",
        LayerKind::Correction => "correction",
        LayerKind::Balloon => "balloon",
        LayerKind::Streams => "lines",
        LayerKind::Image => "image",
        LayerKind::Model3D => "3d",
    }
}

fn point(p: Vec2) -> Value {
    json!([p.x, p.y])
}

fn points(v: &[Vec2]) -> Value {
    Value::Array(v.iter().map(|p| point(*p)).collect())
}

/// A balloon as kept: its shape, line and fill, and its tails.
fn balloon_json(b: &Balloon) -> Value {
    let shape = match &b.shape {
        BalloonShape::Box { from, to, round, ellipse } => {
            json!({ "kind": "box", "from": point(*from), "to": point(*to), "round": round, "ellipse": ellipse })
        }
        BalloonShape::Curve(p) => json!({ "kind": "curve", "points": points(p) }),
        BalloonShape::Path(p) => json!({ "kind": "path", "points": points(p) }),
        BalloonShape::Curved { kind, points } => json!({
            "kind": "curved", "curve": kind.code(),
            "points": points.iter().map(|p| json!({
                "at": point(p.at), "handles": p.handles.map(|h| h.map(point)), "corner": p.corner,
            })).collect::<Vec<_>>(),
        }),
        BalloonShape::Rounded { on, corners } => {
            json!({ "kind": "rounded", "on": points(on), "corners": points(corners) })
        }
    };
    json!({
        "shape": shape,
        "line": b.line, "lineColour": rgba(b.line_colour), "fillColour": rgba(b.fill_colour),
        "fillOpacity": b.fill_opacity, "drawLine": b.draw_line, "drawFill": b.draw_fill,
        "rough": b.rough, "edge": b.edge,
        "tails": b.tails.iter().map(|t| json!({
            "points": points(&t.points), "bend": t.bend.code(), "width": t.width, "thought": t.thought,
        })).collect::<Vec<_>>(),
    })
}

/// Focus or speed lines as kept: their reference, settings, seed and colours.
fn streams_json(st: &Streams) -> Value {
    let s = &st.settings;
    json!({
        "kind": if st.kind == StreamKind::Speed { "speed" } else { "focus" },
        "centre": point(st.centre), "radii": point(st.radii), "points": points(&st.points),
        "seed": st.seed.to_string(), "colour": rgba(st.colour), "fillColour": rgba(st.fill_colour),
        "size": s.size, "sizeDisarray": s.size_disarray, "gap": s.gap, "byAngle": s.gap_by_angle,
        "gapDisarray": s.gap_disarray,
        "group": s.group.map(|(n, d, g)| json!({ "size": n, "disarray": d, "gap": g })),
        "length": s.length, "lengthDisarray": s.length_disarray, "extend": s.extend, "base": s.base.code(),
        "startDisarray": s.start_disarray, "jag": s.jag.map(|(n, h)| json!([n, h])),
        "taperIn": s.taper_in, "taperOut": s.taper_out, "fill": s.fill, "angle": s.angle,
        "maxLines": s.max_lines, "antiAliasing": s.anti_aliasing,
        "taperLeast": s.taper_least, "dots": s.dots.map(|(g, h)| json!([g, h])),
        "focus": st.focus.map(point), "turn": st.turn, "curve": st.curve,
    })
}

fn point_from(v: &Value) -> Option<Vec2> {
    let a = v.as_array()?;
    let p = Vec2::new(a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32);
    (p.is_finite() && p.x.abs() < 1e7 && p.y.abs() < 1e7).then_some(p)
}

fn points_from(v: Option<&Value>) -> Vec<Vec2> {
    v.and_then(Value::as_array).map(|a| a.iter().take(65_536).filter_map(point_from).collect()).unwrap_or_default()
}

fn balloon_from(v: &Value) -> Option<Balloon> {
    let sh = v.get("shape")?;
    let shape = match sh.get("kind").and_then(Value::as_str)? {
        "box" => BalloonShape::Box {
            from: sh.get("from").and_then(point_from)?,
            to: sh.get("to").and_then(point_from)?,
            round: f(sh, "round", 1.0).clamp(0.0, 1.0),
            ellipse: b(sh, "ellipse", false),
        },
        "curve" => BalloonShape::Curve(points_from(sh.get("points"))),
        "path" => BalloonShape::Path(points_from(sh.get("points"))),
        "curved" => {
            let handle = |p: &Value, k: usize| p.get("handles").and_then(|h| h.get(k)).and_then(point_from);
            let points = sh.get("points").and_then(Value::as_array)?.iter().take(65_536).filter_map(|p| {
                let at = p.get("at").and_then(point_from)?;
                Some(CurvePoint { at, handles: [handle(p, 0), handle(p, 1)], corner: b(p, "corner", false) })
            });
            let kind = sh.get("curve").and_then(Value::as_u64).map_or(0, |c| c as u32);
            BalloonShape::Curved { kind: CurveKind::from_code(kind), points: points.collect() }
        }
        "rounded" => {
            let (on, corners) = (points_from(sh.get("on")), points_from(sh.get("corners")));
            BalloonShape::Rounded { on: on.try_into().ok()?, corners: corners.try_into().ok()? }
        }
        _ => return None,
    };
    let mut bl = Balloon::new(
        shape,
        f(v, "line", 5.0),
        colour(v.get("lineColour"), Rgba::BLACK),
        colour(v.get("fillColour"), Rgba::WHITE),
    );
    bl.fill_opacity = f(v, "fillOpacity", 1.0).clamp(0.0, 1.0);
    bl.draw_line = b(v, "drawLine", true);
    bl.draw_fill = b(v, "drawFill", true);
    bl.rough = b(v, "rough", false);
    bl.edge = f(v, "edge", bl.edge).clamp(0.0, 10.0);
    bl.tails = v
        .get("tails")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .take(256)
                .map(|t| Tail {
                    points: points_from(t.get("points")),
                    bend: TailBend::from_code(t.get("bend").and_then(Value::as_u64).unwrap_or(0).min(2) as u8),
                    width: f(t, "width", 20.0).clamp(0.0, 10_000.0),
                    thought: b(t, "thought", false),
                })
                .filter(|t| t.points.len() >= 2)
                .collect()
        })
        .unwrap_or_default();
    Some(bl)
}

fn streams_from(v: &Value) -> Option<Streams> {
    let share = |k: &str| v.get(k).and_then(Value::as_f64).map(|x| (x as f32).clamp(0.0, 1.0));
    let px = |k: &str| v.get(k).and_then(Value::as_f64).map(|x| (x as f32).clamp(0.0, 100_000.0));
    let settings = StreamSettings {
        size: f(v, "size", 4.0).clamp(0.1, 10_000.0),
        size_disarray: share("sizeDisarray"),
        gap: f(v, "gap", 10.0).clamp(0.01, 100_000.0),
        gap_by_angle: b(v, "byAngle", false),
        gap_disarray: share("gapDisarray"),
        group: v.get("group").filter(|g| g.is_object()).map(|g| {
            (
                f(g, "size", 5.0).clamp(1.0, 1000.0),
                g.get("disarray").and_then(Value::as_f64).map(|x| (x as f32).clamp(0.0, 1.0)),
                f(g, "gap", 8.0).clamp(0.0, 1000.0),
            )
        }),
        length: f(v, "length", 500.0).clamp(1.0, 100_000.0),
        length_disarray: share("lengthDisarray"),
        extend: b(v, "extend", true),
        base: BasePoint::from_code(v.get("base").and_then(Value::as_u64).unwrap_or(0).min(2) as u8),
        start_disarray: px("startDisarray"),
        jag: v.get("jag").and_then(Value::as_array).and_then(|a| {
            Some((a.first()?.as_u64()?.clamp(1, 1000) as u32, (a.get(1)?.as_f64()? as f32).clamp(0.0, 100_000.0)))
        }),
        taper_in: share("taperIn"),
        taper_out: share("taperOut"),
        fill: share("fill"),
        angle: f(v, "angle", 0.0),
        max_lines: v.get("maxLines").and_then(Value::as_u64).unwrap_or(200).clamp(1, 20_000) as u32,
        anti_aliasing: b(v, "antiAliasing", false),
        taper_least: f(v, "taperLeast", 0.0).clamp(0.0, 1.0),
        dots: v.get("dots").and_then(Value::as_array).and_then(|a| {
            Some(((a.first()?.as_f64()? as f32).clamp(0.05, 100.0), (a.get(1)?.as_f64()? as f32).clamp(0.0, 1.0)))
        }),
    };
    Some(Streams {
        kind: if v.get("kind").and_then(Value::as_str) == Some("speed") {
            StreamKind::Speed
        } else {
            StreamKind::Focus
        },
        settings,
        centre: v.get("centre").and_then(point_from).unwrap_or(Vec2::ZERO),
        radii: v.get("radii").and_then(point_from).unwrap_or(Vec2::new(100.0, 100.0)),
        points: points_from(v.get("points")),
        seed: v.get("seed").and_then(Value::as_str).and_then(|s| s.parse().ok()).unwrap_or(1),
        colour: colour(v.get("colour"), Rgba::BLACK),
        fill_colour: colour(v.get("fillColour"), Rgba::WHITE),
        focus: v.get("focus").and_then(point_from),
        turn: v.get("turn").and_then(Value::as_f64).map(|t| t as f32).filter(|t| t.is_finite()),
        curve: b(v, "curve", false),
    })
}

/// A layer's description; the pictures it keeps (their tiles packed later, see [`project_bytes`])
/// added to `blobs`, the description naming each by its place there.
fn layer_json<'a>(set: &ToolSet, l: &'a Layer, blobs: &mut Vec<&'a Raster>, brushes: &mut Brushes) -> Value {
    let mut blob = |r: &'a Raster| {
        blobs.push(r);
        blobs.len() - 1
    };
    let pixels = (l.kind == LayerKind::Raster).then(|| blob(&l.pixels));
    let mask = l.mask.as_ref().map(|m| json!({ "blob": blob(&m.hidden), "enabled": m.enabled, "linked": m.linked }));
    let material = l.material.as_ref().map(|m| {
        json!({
            "blob": blob(&m.picture), "width": m.picture.width(), "height": m.picture.height(),
            "centre": point(m.centre), "scaleX": m.scale_x, "scaleY": m.scale_y, "angle": m.angle,
            "flipX": m.flip_x, "flipY": m.flip_y,
            "tiling": m.tiling, "tileMethod": m.tile_method as u8, "tileDirection": m.tile_direction as u8,
        })
    });
    let children: Vec<Value> = l.children.iter().map(|c| layer_json(set, c, blobs, brushes)).collect();
    json!({
        "id": l.id,
        "name": l.name,
        "kind": kind_name(l.kind),
        "visible": l.visible,
        "opacity": l.opacity,
        "blend": l.blend.code(),
        "clip": l.clip,
        "locked": l.locked,
        "lock_alpha": l.lock_alpha,
        "reference": l.reference,
        "draft": l.draft,
        "selectionLayer": l.selection,
        "palette": l.palette,
        "palette_in_folder": l.palette_in_folder,
        "palette_on_canvas": l.palette_on_canvas,
        "animFolder": l.anim_folder,
        "open": l.open,
        "pixels": pixels,
        "mask": mask,
        "children": children,
        "colour": { "on": l.colour.on, "main": rgba(l.colour.main), "sub": rgba(l.colour.sub) },
        "tone": l.tone.map(|t| json!({
            "frequency": t.frequency,
            "angle": t.angle,
            "shape": t.shape.id(),
            "noiseSize": t.noise.size,
            "noiseFactor": t.noise.factor,
            "origin": [t.origin.0, t.origin.1],
            "reflectOpacity": t.reflect_opacity,
        })),
        "border": { "on": l.border.on, "thickness": l.border.thickness, "colour": rgba(l.border.colour) },
        "correction": l.correction.as_ref().map(correction_json),
        "frame": l.frame.as_ref().map(|f| json!({
            "frames": f.frames.iter().map(|p| p.iter().map(|q| [q.x, q.y]).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "width": f.width, "colour": rgba(f.colour), "draw": f.draw,
        })),
        "rulers": l.rulers.iter().map(|r| match r {
            Ruler::Line { a, b } => json!({ "kind": "line", "a": [a.x, a.y], "b": [b.x, b.y] }),
            Ruler::Symmetry { a, b, lines, mirror } => json!({
                "kind": "symmetry", "a": [a.x, a.y], "b": [b.x, b.y], "lines": lines, "mirror": mirror,
            }),
            Ruler::Curve { points } => json!({
                "kind": "curve", "points": points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(),
            }),
            Ruler::Ellipse { centre, radii, angle } => json!({
                "kind": "ellipse", "a": [centre.x, centre.y], "b": [radii.x, radii.y], "angle": angle,
            }),
            Ruler::Polyline { points } => json!({
                "kind": "polyline", "points": points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(),
            }),
            Ruler::Quadratic { points } => json!({
                "kind": "quadratic", "points": points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(),
            }),
            Ruler::Bezier { anchors } => json!({
                "kind": "bezier",
                "points": anchors.iter().map(|(a, h)| [a.x, a.y, h.x, h.y]).collect::<Vec<_>>(),
            }),
            Ruler::Polygon { centre, radii, angle, corners, rect } => json!({
                "kind": "polygon", "a": [centre.x, centre.y], "b": [radii.x, radii.y], "angle": angle,
                "corners": corners, "rect": rect,
            }),
            Ruler::Perspective { points, guides, flags } => json!({
                "kind": "perspective",
                "type": r.perspective_type(),
                "points": points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(),
                "guides": guides.iter().map(|(k, g)| json!([k, g.x, g.y])).collect::<Vec<_>>(),
                "pointFlags": flags.points.iter().take(points.len())
                    .map(|f| json!({ "snap": f.snap, "fixed": f.fixed, "infinite": f.infinite }))
                    .collect::<Vec<_>>(),
                "eyeLevelSnap": flags.level,
                "uprightSnap": flags.upright,
                "eyeLevelFixed": flags.level_fixed,
            }),
            Ruler::Parallel { a, b } => json!({ "kind": "parallel", "a": [a.x, a.y], "b": [b.x, b.y] }),
            Ruler::ParallelCurve { points, curve } => json!({
                "kind": "parallelCurve", "points": points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(),
                "curve": curve,
            }),
            Ruler::Radial { centre } => json!({ "kind": "radial", "a": [centre.x, centre.y] }),
            Ruler::RadialCurve { centre, points, curve } => json!({
                "kind": "radialCurve", "a": [centre.x, centre.y],
                "points": points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(), "curve": curve,
            }),
            Ruler::Concentric { centre, radii, angle } => json!({
                "kind": "concentric", "a": [centre.x, centre.y], "b": [radii.x, radii.y], "angle": angle,
            }),
            Ruler::Guide { at, across } => json!({ "kind": "guide", "a": [at.x, at.y], "across": across }),
        }).collect::<Vec<_>>(),
        "expression": match l.expression {
            Expression::Colour => json!({ "kind": "colour" }),
            Expression::Grey => json!({ "kind": "grey" }),
            Expression::Mono { threshold, alpha, black, white } => json!({
                "kind": "mono", "threshold": threshold, "alpha": alpha, "black": black, "white": white,
            }),
        },
        "expressionKept": l.expression_kept,
        "fill": rgba(l.fill),
        "foil": l.foil.map(craftstudiopaint_engine::foil::Finish::level),
        "gradient": l.gradient.as_ref().map(|g| json!({
            "stops": g.stops.iter().map(|s| match &s.curve {
                Some(c) => json!([s.at, s.colour.r, s.colour.g, s.colour.b, s.colour.a,
                    c.points().iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>()]),
                None => json!([s.at, s.colour.r, s.colour.g, s.colour.b, s.colour.a]),
            }).collect::<Vec<_>>(),
            "mix": g.mix,
            "correction": g.correction,
            "start": [g.start.0, g.start.1],
            "end": [g.end.0, g.end.1],
            "shape": match g.shape {
                GradientShape::Line => "line",
                GradientShape::Circle => "circle",
                GradientShape::Ellipse => "ellipse",
            },
            "thickness": g.thickness,
            "edge": match g.edge {
                GradientEdge::Repeat => "repeat",
                GradientEdge::Reflect => "reflect",
                GradientEdge::Extend => "extend",
                GradientEdge::Nothing => "nothing",
            },
        })),
        "strokes": l.strokes.iter().map(|s| stroke_json(set, s, brushes)).collect::<Vec<_>>(),
        "text": l.text.as_ref().map(text_json),
        "texts": l.texts.iter().map(text_json).collect::<Vec<_>>(),
        "balloons": l.balloons.iter().map(balloon_json).collect::<Vec<_>>(),
        "streams": l.streams.as_ref().map(streams_json),
        "material": material,
        "scene": l.scene.as_deref().map(crate::scene_json::scene_json),
    })
}

/// A text layer's text as kept: the text and its own look, then each character's look (its
/// styles' bits, size, colour and face) when they differ.
fn text_json(t: &TextBox) -> Value {
    let mut v = json!({
        "text": t.text, "x": t.x, "y": t.y, "size": t.size, "colour": rgba(t.colour),
        "font": t.font, "align": t.align.code(), "vertical": t.vertical, "lineSpace": t.line_space,
        "bold": t.bold, "italic": t.italic, "underline": t.underline, "strike": t.strike,
        "frame": t.frame.map(|(w, h)| [w, h]), "angle": t.turn(), "justify": t.justify,
        "circle": t.circle.map(circle_json),
        "circleKept": t.circle_kept.map(circle_json),
    });
    if let Some(o) = v.as_object_mut() {
        o.insert("styles".into(), json!(t.styles.iter().map(|c| c.bits()).collect::<Vec<_>>()));
        o.insert("charSizes".into(), json!(t.styles.iter().map(|c| c.size).collect::<Vec<_>>()));
        o.insert("charColours".into(), Value::Array(t.styles.iter().map(|c| rgba(c.colour)).collect()));
        o.insert("charFonts".into(), json!(t.styles.iter().map(|c| c.font).collect::<Vec<_>>()));
        o.insert("faces".into(), json!(t.faces));
        o.insert("readings".into(), Value::Array(t.readings.iter().map(reading_json).collect()));
    }
    v
}

/// A text's reading as kept: its run, its text and its look.
fn reading_json(r: &craftstudiopaint_engine::text::Reading) -> Value {
    json!({
        "start": r.start, "len": r.len, "text": r.text, "size": r.size, "align": r.align,
        "spacing": r.spacing, "space": r.space, "adjust": r.adjust, "distance": r.distance,
    })
}

/// A text's readings as kept (see [`reading_json`]): those over its `n` characters, in order,
/// none overlapping the one before.
fn readings_from(v: Option<&Value>, n: usize) -> Vec<craftstudiopaint_engine::text::Reading> {
    let mut out: Vec<craftstudiopaint_engine::text::Reading> = Vec::new();
    for r in v.and_then(Value::as_array).map_or(&[][..], Vec::as_slice).iter().take(100_000) {
        let int = |key: &str| r.get(key).and_then(Value::as_u64).unwrap_or(0).min(n as u64) as usize;
        let (start, len) = (int("start"), int("len"));
        let text: String = r.get("text").and_then(Value::as_str).unwrap_or("").chars().take(1000).collect();
        if len == 0 || start + len > n || text.is_empty() || out.last().is_some_and(|l| l.end() > start) {
            continue;
        }
        let mut reading = craftstudiopaint_engine::text::Reading::new(start, len, &text);
        reading.size = f(r, "size", reading.size);
        reading.align = r.get("align").and_then(Value::as_u64).unwrap_or(0).min(2) as u8;
        reading.spacing = r.get("spacing").and_then(Value::as_u64).unwrap_or(0).min(3) as u8;
        (reading.space, reading.adjust, reading.distance) =
            (f(r, "space", 0.0), f(r, "adjust", 0.0), f(r, "distance", 0.0));
        out.push(reading);
    }
    out
}

/// The project file of `doc` with layer `chosen` chosen.
pub fn project_bytes(doc: &Document, chosen: u64) -> Vec<u8> {
    let set = ToolSet::defaults();
    let mut pictures = Vec::new();
    let mut brushes = Brushes::default();
    let layers: Vec<Value> = doc.layers.iter().map(|l| layer_json(&set, l, &mut pictures, &mut brushes)).collect();
    // each picture's tiles packed on its own, several at once; the brushes' pictures after them
    let mut blobs = crate::par::map(&pictures, |r| tiles_blob(r));
    let (kept, kept_pictures) = brushes.json(blobs.len());
    blobs.extend(brushes.blobs());
    // the reference layers' lines its vector lines are held by, all in one picture
    let held = brushes.held.picture().map(|(count, picture)| {
        blobs.push(tiles_blob(&picture));
        json!({ "count": count, "blob": blobs.len() - 1 })
    });
    // its time-lapse
    let lapse = crate::timelapse::file_parts(doc).map(|parts| {
        let from = blobs.len();
        blobs.extend(parts);
        (from..blobs.len()).collect::<Vec<_>>()
    });
    // the basic expression colour new layers take
    let basic = match doc.basic {
        Expression::Colour => "colour",
        Expression::Grey => "grey",
        Expression::Mono { .. } => "mono",
    };
    let head = json!({
        "app": crate::APP_NAME,
        "width": doc.width,
        "height": doc.height,
        "dpi": doc.dpi,
        "basic": basic,
        "paper": {
            "colour": rgba(doc.paper.colour),
            "visible": doc.paper.visible,
            "present": doc.paper.present,
            "locked": doc.paper.locked,
        },
        "chosen": chosen,
        "layers": layers,
        "brushes": kept,
        "brushPictures": kept_pictures,
        "heldTiles": held,
        "animation": doc.animation.as_ref().map(crate::animfile::to_json),
        "timelapse": lapse,
        "comps": crate::compsfile::to_json(&doc.comps),
    });
    let text = head.to_string();
    let mut out = Vec::with_capacity(text.len() + blobs.iter().map(Vec::len).sum::<usize>() + 64);
    out.extend_from_slice(MAGIC);
    put32(&mut out, VERSION);
    put32(&mut out, len32(text.len()));
    out.extend_from_slice(text.as_bytes());
    for b in &blobs {
        put32(&mut out, len32(b.len()));
        out.extend_from_slice(b);
    }
    out
}

// ---- reading ----

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn u32(&mut self) -> Option<u32> {
        let s = self.b.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(u32::from_be_bytes(s.try_into().ok()?))
    }

    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let b: &'a [u8] = self.b;
        let s = b.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
}

fn f(v: &Value, k: &str, default: f32) -> f32 {
    v.get(k).and_then(Value::as_f64).map_or(default, |x| x as f32).clamp(-1e9, 1e9)
}

fn b(v: &Value, k: &str, default: bool) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(default)
}

fn colour(v: Option<&Value>, default: Rgba) -> Rgba {
    let Some(a) = v.and_then(Value::as_array) else { return default };
    let c = |i: usize, d: f32| a.get(i).and_then(Value::as_f64).map_or(d, |x| x as f32);
    Rgba::new(c(0, default.r), c(1, default.g), c(2, default.b), c(3, default.a)).clamped()
}

/// Tiles back into a raster `width` × `height` (what doesn't fit is left out), and whether all of it was
/// there: of a picture cut short, the tiles that are. They are laid as they are unpacked, each packed again
/// for itself, so that a large picture is never held as it is; `room` is asked as they come (none left: the
/// rest isn't unpacked).
fn raster_from(blob: Option<&[u8]>, width: u32, height: u32, room: &Room) -> (Raster, bool) {
    const RECORD: usize = TILE_BYTES + 8;
    /// The tiles `room` is asked for at a time (1 MB at the most).
    const TILES: usize = 64;
    let mut r = Raster::new(width, height);
    let Some(blob) = blob else { return (r, false) };
    let (cols, rows) = r.grid();
    let mut left = cols as usize * rows as usize + OFF_TILES;
    let mut flats = Flats::default();
    // what the tiles laid since `room` was last asked take
    let stays = Cell::new(0u64);
    let mut lay = |tx: u32, ty: u32, px: &[u8]| {
        let px = Px::packed(px.into());
        stays.set(stays.get() + if px.colour().is_some() { 0 } else { px.held() });
        if tx < cols && ty < rows {
            r.set_tile(tx, ty, flats.tile(px));
        } else if let (Ok(tx), Ok(ty)) = (i32::try_from(tx), i32::try_from(ty))
            && (tx.min(ty)) > OFF_PLACE / 2
        {
            let tile = Tile { px, version: craftstudiopaint_engine::raster::next_version() };
            r.set_off_tile(tx - OFF_PLACE, ty - OFF_PLACE, tile);
        }
    };
    // (a canvas's tiles are kept row by row and those off it after them, column by column: one out of its
    // turn is laid once the picture is known to be whole, else it is no tile's)
    let mut last = None;
    let mut strays: Vec<(u32, u32, Box<[u8]>)> = Vec::new();
    let mut tiles = 0usize;
    let mut record = |rec: &[u8], strays: &mut Vec<(u32, u32, Box<[u8]>)>| {
        let mut rd = Reader { b: rec, at: 0 };
        let (Some(tx), Some(ty), Some(px)) = (rd.u32(), rd.u32(), rd.bytes(TILE_BYTES)) else { return };
        let place = if tx < cols && ty < rows { (false, ty, tx) } else { (true, tx, ty) };
        if !strays.is_empty() || last.is_some_and(|l| place <= l) {
            strays.push((tx, ty, px.into()));
        } else {
            last = Some(place);
            lay(tx, ty, px);
        }
    };
    let mut part: Vec<u8> = Vec::with_capacity(RECORD);
    let mut whole = unpack(blob, |mut piece| {
        while !piece.is_empty() {
            let (now, rest) = piece.split_at((RECORD - part.len()).min(piece.len()));
            part.extend_from_slice(now);
            piece = rest;
            if part.len() == RECORD {
                if tiles == TILES {
                    tiles = 0;
                    if !room.take(stays.take(), 0) {
                        return false;
                    }
                }
                if left == 0 {
                    return false;
                }
                (left, tiles) = (left - 1, tiles + 1);
                record(&part, &mut strays);
                part.clear();
            }
        }
        true
    });
    room.take(stays.take(), 0);
    // (of a tile cut short, its rows that are there)
    if part.len() >= 8 {
        whole = false;
        part.truncate(8 + (part.len() - 8) / 4 * 4);
        part.resize(RECORD, 0);
        record(&part, &mut strays);
    }
    if whole {
        for (tx, ty, px) in strays {
            lay(tx, ty, &px);
        }
    }
    (r, whole)
}

/// Unpacks `packed` a piece at a time, each handed to `each` (false: that was enough). Whether all of it was
/// there and taken.
fn unpack(packed: &[u8], mut each: impl FnMut(&[u8]) -> bool) -> bool {
    use miniz_oxide::inflate::TINFLStatus;
    use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};
    // (what was unpacked last is looked back at, 32 KB of it at most)
    let mut out = vec![0u8; 1 << 16];
    let mut state = Box::<DecompressorOxide>::default();
    let (mut from, mut at) = (0usize, 0usize);
    loop {
        let rest = packed.get(from..).unwrap_or_default();
        let (status, used, made) =
            decompress(&mut state, rest, &mut out, at, inflate_flags::TINFL_FLAG_PARSE_ZLIB_HEADER);
        from += used;
        if !each(out.get(at..at + made).unwrap_or_default()) {
            return false;
        }
        at = (at + made) % out.len();
        match status {
            TINFLStatus::Done => return true,
            TINFLStatus::HasMoreOutput if used + made > 0 => {}
            _ => return false,
        }
    }
}

/// [`raster_from`] as it was, all of the picture unpacked before its tiles were laid: what it is checked
/// against.
#[cfg(test)]
fn raster_from_long(blob: Option<&[u8]>, width: u32, height: u32) -> (Raster, bool) {
    let mut r = Raster::new(width, height);
    let Some(blob) = blob else { return (r, false) };
    let (cols, rows) = r.grid();
    let limit = (cols as usize * rows as usize + OFF_TILES).saturating_mul(TILE_BYTES + 8);
    let (raw, mut whole) = match miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(blob, limit) {
        Ok(raw) => (raw, true),
        Err(e) => (e.output, false),
    };
    let mut rd = Reader { b: &raw, at: 0 };
    let mut last = None;
    while let (Some(tx), Some(ty)) = (rd.u32(), rd.u32()) {
        // (a canvas's tiles are kept row by row and those off it after them, column by column: what is unpacked
        // of a damaged picture ends in zeros, no tile's)
        let on = tx < cols && ty < rows;
        let place = if on { (false, ty, tx) } else { (true, tx, ty) };
        if !whole && last.is_some_and(|l| place <= l) {
            break;
        }
        last = Some(place);
        // (of a tile cut short, its rows that are there)
        let px = rd.bytes(TILE_BYTES).map(<[u8]>::to_vec).unwrap_or_else(|| {
            whole = false;
            let mut px = raw.get(rd.at..).unwrap_or_default().to_vec();
            rd.at = raw.len();
            px.truncate(px.len() / 4 * 4);
            px.resize(TILE_BYTES, 0);
            px
        });
        let tile = Tile { px: px.into(), version: craftstudiopaint_engine::raster::next_version() };
        if on {
            r.set_tile(tx, ty, Some(Arc::new(tile)));
        } else if let (Ok(tx), Ok(ty)) = (i32::try_from(tx), i32::try_from(ty))
            && (tx.min(ty)) > OFF_PLACE / 2
        {
            r.set_off_tile(tx - OFF_PLACE, ty - OFF_PLACE, tile);
        }
    }
    (r, whole)
}

/// A project's pictures as stored, those its layers' pixels and masks name unpacked ahead at the
/// document's size, several at once.
struct Pictures<'a> {
    blobs: Vec<&'a [u8]>,
    /// The brushes its vector lines name.
    brushes: Vec<BrushSettings>,
    /// The tiles of the reference layers' lines they are held by.
    held: Raster,
    /// A picture named isn't there, or isn't whole, or a layer isn't one this version reads.
    damaged: Cell<bool>,
    ready: RefCell<Vec<Option<Raster>>>,
    width: u32,
    height: u32,
    room: &'a Room,
}

impl<'a> Pictures<'a> {
    fn new(blobs: Vec<&'a [u8]>, layers: Option<&Value>, width: u32, height: u32, room: &'a Room) -> Self {
        // which pictures the layers' pixels and masks name; others (an image layer's) are left
        fn mark(layers: Option<&Value>, wanted: &mut [bool]) {
            for l in layers.and_then(Value::as_array).into_iter().flatten() {
                let mut name = |i: Option<&Value>| {
                    if let Some(w) = i.and_then(Value::as_u64).and_then(|i| wanted.get_mut(i as usize)) {
                        *w = true;
                    }
                };
                if l.get("kind").and_then(Value::as_str) == Some("raster") {
                    name(l.get("pixels"));
                }
                name(l.get("mask").and_then(|m| m.get("blob")));
                mark(l.get("children"), wanted);
            }
        }
        let mut wanted = vec![false; blobs.len()];
        mark(layers, &mut wanted);
        let jobs: Vec<usize> = wanted.iter().enumerate().filter(|(_, w)| **w).map(|(i, _)| i).collect();
        let made = crate::par::map(&jobs, |&i| raster_from(blobs.get(i).copied(), width, height, room));
        let damaged = Cell::new(made.iter().any(|m| !m.1));
        let mut ready: Vec<Option<Raster>> = blobs.iter().map(|_| None).collect();
        for (i, r) in jobs.into_iter().zip(made) {
            if let Some(slot) = ready.get_mut(i) {
                *slot = Some(r.0);
            }
        }
        let held = Raster::new(1, 1);
        Pictures { blobs, brushes: Vec::new(), held, damaged, ready: RefCell::new(ready), width, height, room }
    }

    /// The picture `at` names, `width` × `height`: the one unpacked ahead when it is the
    /// document's size and not yet taken, else unpacked now.
    fn raster(&self, at: Option<&Value>, width: u32, height: u32) -> Raster {
        let i = at.and_then(Value::as_u64).map(|i| i as usize);
        if (width, height) == (self.width, self.height)
            && let Some(r) = i.and_then(|i| self.ready.borrow_mut().get_mut(i)?.take())
        {
            return r;
        }
        let (r, whole) = raster_from(i.and_then(|i| self.blobs.get(i).copied()), width, height, self.room);
        if at.is_some_and(|a| !a.is_null()) && !whole {
            self.damaged.set(true);
        }
        r
    }
}

fn kind_from(s: &str) -> Option<LayerKind> {
    Some(match s {
        "raster" => LayerKind::Raster,
        "vector" => LayerKind::Vector,
        "fill" => LayerKind::Fill,
        "gradient" => LayerKind::Gradient,
        "text" => LayerKind::Text,
        "folder" => LayerKind::Folder,
        "correction" => LayerKind::Correction,
        "balloon" => LayerKind::Balloon,
        "lines" => LayerKind::Streams,
        "image" => LayerKind::Image,
        "3d" => LayerKind::Model3D,
        _ => return None,
    })
}

fn stroke_from(set: &ToolSet, v: &Value, brushes: &[BrushSettings], held: &Raster) -> Option<VectorStroke> {
    let names: Option<Vec<String>> = v
        .get("tool")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect());
    let found = names.and_then(|n| {
        let t = set.tools.iter().find(|t| Some(&t.name) == n.first())?;
        let g = t.groups.iter().find(|g| Some(&g.name) == n.get(1))?;
        g.sub_tools.iter().find(|s| Some(&s.name) == n.get(2)).map(|s| s.initial.clone())
    });
    let whole = v.get("brush").and_then(Value::as_u64).and_then(|i| brushes.get(usize::try_from(i).ok()?)).cloned();
    // (in files from before the brushes were kept) a stroke whose sub tool isn't one of ours is laid
    // with the pen's first
    let mut settings =
        whole.or(found).or_else(|| set.tools.first()?.groups.first()?.sub_tools.first().map(|s| s.initial.clone()))?;
    settings.size = craftstudiopaint_engine::subtool::Length {
        value: f(v, "size", settings.size.value).max(0.0),
        tens: b(v, "size_tens", settings.size.tens),
    };
    settings.ink.opacity = f(v, "opacity", settings.ink.opacity).clamp(0.0, 100.0);
    let path: Vec<PathPoint> = v
        .get("path")
        .and_then(Value::as_array)?
        .iter()
        .take(1_000_000)
        .filter_map(|p| {
            let a = p.as_array()?;
            let n = |i: usize| a.get(i).and_then(Value::as_f64);
            Some(PathPoint {
                x: n(0)? as f32,
                y: n(1)? as f32,
                pressure: n(2).unwrap_or(1.0) as f32,
                tilt: n(3).unwrap_or(1.0) as f32,
                azimuth: n(4).unwrap_or(0.0) as f32,
                twist: n(5).unwrap_or(0.0) as f32,
                time: n(6).unwrap_or(0.0),
                speed: n(7).unwrap_or(0.0) as f32,
                scale: n(8).unwrap_or(1.0) as f32,
                opacity: n(9).unwrap_or(1.0) as f32,
            })
        })
        .filter(|p| p.x.is_finite() && p.y.is_finite())
        .collect();
    let pins = v
        .get("pins")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_u64).map(|i| i as usize).filter(|i| *i < path.len()).collect())
        .unwrap_or_default();
    let corners = v
        .get("corners")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_u64).map(|i| i as usize).filter(|i| *i < path.len()).collect())
        .unwrap_or_default();
    Some(VectorStroke {
        path,
        pins,
        corners,
        fitted: v.get("fitted").and_then(Value::as_bool).unwrap_or(false),
        settings: Arc::new(settings),
        colour: colour(v.get("colour"), Rgba::BLACK),
        sub: colour(v.get("sub"), Rgba::WHITE),
        zoom: f(v, "zoom", 1.0).max(1e-3),
        seed: v.get("seed").and_then(Value::as_u64).unwrap_or(1),
        // a line kept without its kind (older files) is a pen's
        curve: v
            .get("curve")
            .and_then(Value::as_u64)
            .and_then(|c| u32::try_from(c).ok())
            .map_or_else(CurveKind::default, CurveKind::from_code),
        held: crate::heldfile::read(v.get("held"), held),
    })
}

fn layer_from(
    doc: &Document,
    set: &ToolSet,
    v: &Value,
    pictures: &Pictures,
    depth: usize,
    count: &mut usize,
) -> Option<Layer> {
    *count += 1;
    let known = |v: &Value| Some((kind_from(v.get("kind")?.as_str()?)?, v.get("id")?.as_u64()?));
    let known = known(v).filter(|_| *count <= MAX_LAYERS && depth <= craftstudiopaint_engine::document::MAX_DEPTH);
    let Some((kind, id)) = known else {
        // (a newer version's layer, say: the file isn't to be saved over without it)
        pictures.damaged.set(true);
        return None;
    };
    let name = v.get("name").and_then(Value::as_str).unwrap_or("Layer").chars().take(256).collect();
    let mut l = doc.blank_layer(id, name, kind);
    l.visible = b(v, "visible", true);
    l.opacity = f(v, "opacity", 1.0).clamp(0.0, 1.0);
    let blend = v
        .get("blend")
        .and_then(Value::as_i64)
        .map_or(LayerBlend::Mode(BlendMode::Normal), |c| LayerBlend::from_code(i32::try_from(c).unwrap_or(0)));
    l.blend = if blend == LayerBlend::Through && kind != LayerKind::Folder {
        LayerBlend::Mode(BlendMode::Normal)
    } else {
        blend
    };
    l.clip = b(v, "clip", false);
    l.locked = b(v, "locked", false);
    l.lock_alpha = b(v, "lock_alpha", false);
    l.reference = b(v, "reference", false);
    l.draft = b(v, "draft", false);
    l.selection = b(v, "selectionLayer", false);
    l.palette = v.get("palette").and_then(Value::as_u64).and_then(|c| u32::try_from(c & 0xFF_FFFF).ok());
    l.palette_in_folder = b(v, "palette_in_folder", false);
    l.palette_on_canvas = b(v, "palette_on_canvas", false);
    l.anim_folder = kind == LayerKind::Folder && b(v, "animFolder", false);
    l.open = b(v, "open", true);
    if kind == LayerKind::Raster {
        l.pixels = pictures.raster(v.get("pixels"), doc.width, doc.height);
    }
    if let Some(m) = v.get("mask").filter(|m| m.is_object()) {
        l.mask = Some(Mask {
            hidden: pictures.raster(m.get("blob"), doc.width, doc.height),
            enabled: b(m, "enabled", true),
            linked: b(m, "linked", true),
        });
    }
    if let Some(c) = v.get("colour") {
        l.colour = LayerColour {
            on: b(c, "on", false),
            main: colour(c.get("main"), l.colour.main),
            sub: colour(c.get("sub"), l.colour.sub),
        };
    }
    if let Some(t) = v.get("tone").filter(|t| t.is_object()) {
        l.tone = Some(Tone {
            frequency: f(t, "frequency", 60.0).clamp(1.0, 1000.0),
            angle: f(t, "angle", 45.0),
            shape: ToneShape::from_id(t.get("shape").and_then(Value::as_str).unwrap_or("")),
            noise: craftstudiopaint_engine::fills::Noise {
                size: f(t, "noiseSize", 50.0),
                factor: f(t, "noiseFactor", 1000.0),
            }
            .clamped(),
            origin: {
                let at = |i: usize| {
                    t.get("origin")
                        .and_then(|o| o.get(i))
                        .and_then(Value::as_i64)
                        .map_or(0, |v| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
                };
                (at(0), at(1))
            },
            reflect_opacity: b(t, "reflectOpacity", true),
        });
    }
    if let Some(bd) = v.get("border").filter(|x| x.is_object()) {
        l.border = Border {
            on: b(bd, "on", false),
            thickness: f(bd, "thickness", BORDER_THICKNESS).clamp(BORDER_MIN, BORDER_MAX),
            colour: colour(bd.get("colour"), Rgba::WHITE),
        };
    }
    if l.kind == LayerKind::Correction {
        l.correction = v.get("correction").and_then(correction_from);
    }
    for r in v.get("rulers").and_then(Value::as_array).into_iter().flatten().take(64) {
        let pair = |p: &Value| {
            let p = p.as_array()?;
            let (x, y) = (p.first()?.as_f64()? as f32, p.get(1)?.as_f64()? as f32);
            (x.is_finite() && y.is_finite()).then(|| craftstudiopaint_engine::geom::Vec2::new(x, y))
        };
        let point = |k: &str| r.get(k).and_then(pair);
        let list = || r.get("points").and_then(Value::as_array).into_iter().flatten().take(4096);
        match r.get("kind").and_then(Value::as_str) {
            Some("curve") => {
                let points: Vec<_> = list().filter_map(pair).collect();
                if points.len() >= 2 {
                    l.rulers.push(Ruler::Curve { points });
                }
                continue;
            }
            Some("polyline") => {
                let points: Vec<_> = list().filter_map(pair).collect();
                if points.len() >= 2 {
                    l.rulers.push(Ruler::Polyline { points });
                }
                continue;
            }
            Some("quadratic") => {
                let points: Vec<_> = list().filter_map(pair).collect();
                if points.len() >= 2 {
                    l.rulers.push(Ruler::Quadratic { points });
                }
                continue;
            }
            Some("bezier") => {
                let anchors: Vec<_> = list()
                    .filter_map(|q| {
                        let q = q.as_array()?;
                        let n = |i: usize| q.get(i).and_then(Value::as_f64).map(|v| v as f32).filter(|v| v.is_finite());
                        let v = craftstudiopaint_engine::geom::Vec2::new;
                        Some((v(n(0)?, n(1)?), v(n(2)?, n(3)?)))
                    })
                    .collect();
                if anchors.len() >= 2 {
                    l.rulers.push(Ruler::Bezier { anchors });
                }
                continue;
            }
            Some("perspective") => {
                // its type's points and up to 61 extra points, two guides each
                let points: Vec<_> = list().filter_map(pair).take(64).collect();
                let guides: Vec<_> = r
                    .get("guides")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .take(256)
                    .filter_map(|g| {
                        let g = g.as_array()?;
                        let k = u8::try_from(g.first()?.as_u64()?).ok()?;
                        let p = pair(&Value::Array(g.get(1..3)?.to_vec()))?;
                        Some((k, p))
                    })
                    .filter(|(k, _)| usize::from(*k) < points.len())
                    .collect();
                let mut flags = craftstudiopaint_engine::rulers::PerspectiveFlags {
                    level: b(r, "eyeLevelSnap", true),
                    upright: b(r, "uprightSnap", true),
                    level_fixed: b(r, "eyeLevelFixed", false),
                    // kept before extra points: all its points, up to three
                    kind: r.get("type").and_then(Value::as_u64).map_or(0, |t| t.clamp(1, 3) as u8),
                    points: vec![Default::default(); points.len()],
                };
                let saved = r.get("pointFlags").and_then(Value::as_array).into_iter().flatten();
                for (slot, f) in flags.points.iter_mut().zip(saved) {
                    slot.snap = b(f, "snap", true);
                    slot.fixed = b(f, "fixed", false);
                    slot.infinite =
                        f.get("infinite").and_then(Value::as_f64).map(|a| a as f32).filter(|a| a.is_finite());
                }
                if !points.is_empty() {
                    l.rulers.push(Ruler::Perspective { points, guides, flags });
                }
                continue;
            }
            Some(kind @ ("parallelCurve" | "radialCurve")) => {
                let points: Vec<_> = list().filter_map(pair).collect();
                let curve = r.get("curve").and_then(Value::as_u64).map_or(1, |c| c.min(2) as u8);
                match (kind, point("a")) {
                    _ if points.len() < 2 => {}
                    ("radialCurve", Some(centre)) => l.rulers.push(Ruler::RadialCurve { centre, points, curve }),
                    ("parallelCurve", _) => l.rulers.push(Ruler::ParallelCurve { points, curve }),
                    _ => {}
                }
                continue;
            }
            Some("radial") => {
                l.rulers.extend(point("a").map(|centre| Ruler::Radial { centre }));
                continue;
            }
            Some("guide") => {
                l.rulers.extend(point("a").map(|at| Ruler::Guide { at, across: b(r, "across", true) }));
                continue;
            }
            _ => {}
        }
        let (Some(a), Some(bb)) = (point("a"), point("b")) else { continue };
        l.rulers.push(match r.get("kind").and_then(Value::as_str) {
            Some("ellipse") => Ruler::Ellipse {
                centre: a,
                radii: craftstudiopaint_engine::geom::Vec2::new(bb.x.abs(), bb.y.abs()),
                angle: f(r, "angle", 0.0),
            },
            Some("polygon") => Ruler::Polygon {
                centre: a,
                radii: craftstudiopaint_engine::geom::Vec2::new(bb.x.abs(), bb.y.abs()),
                angle: f(r, "angle", 0.0),
                corners: r.get("corners").and_then(Value::as_u64).map_or(6, |n| {
                    n.clamp(
                        u64::from(craftstudiopaint_engine::rulers::MIN_CORNERS),
                        u64::from(craftstudiopaint_engine::rulers::MAX_CORNERS),
                    ) as u8
                }),
                rect: b(r, "rect", false),
            },
            Some("parallel") => Ruler::Parallel { a, b: bb },
            Some("concentric") => Ruler::Concentric {
                centre: a,
                radii: craftstudiopaint_engine::geom::Vec2::new(bb.x.abs(), bb.y.abs()),
                angle: f(r, "angle", 0.0),
            },
            Some("symmetry") => Ruler::Symmetry {
                a,
                b: bb,
                lines: r.get("lines").and_then(Value::as_u64).map_or(2, |n| n.clamp(2, 20) as u8),
                mirror: r.get("mirror").and_then(Value::as_bool).unwrap_or(true),
            },
            _ => Ruler::Line { a, b: bb },
        });
    }
    if let Some(fr) = v.get("frame").filter(|x| x.is_object() && kind == LayerKind::Folder) {
        let pair = |p: &Value| {
            let p = p.as_array()?;
            let (x, y) = (p.first()?.as_f64()? as f32, p.get(1)?.as_f64()? as f32);
            (x.is_finite() && y.is_finite()).then(|| craftstudiopaint_engine::geom::Vec2::new(x, y))
        };
        let frames: Vec<Vec<craftstudiopaint_engine::geom::Vec2>> = fr
            .get("frames")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(1024)
            .map(|f| f.as_array().into_iter().flatten().take(65_536).filter_map(pair).collect::<Vec<_>>())
            .filter(|f| f.len() >= 3)
            .collect();
        let border = craftstudiopaint_engine::frames::FrameBorder {
            frames,
            width: craftstudiopaint_engine::frames::clean_width(f(
                fr,
                "width",
                craftstudiopaint_engine::frames::DEFAULT_WIDTH,
            )),
            colour: colour(fr.get("colour"), Rgba::BLACK),
            draw: b(fr, "draw", true),
        };
        // the lines drawn again; a mask kept as it was saved (else the frames' insides)
        l.pixels = border.lines(doc.width, doc.height);
        if l.mask.is_none() {
            l.mask = Some(Mask { hidden: border.hidden(doc.width, doc.height), enabled: true, linked: true });
        }
        l.frame = Some(border);
    }
    if let Some(x) = v.get("expression").filter(|x| x.is_object()) {
        let level = |k: &str| f(x, k, f32::from(MONO_THRESHOLD)).clamp(0.0, 255.0) as u8;
        l.expression = match x.get("kind").and_then(Value::as_str) {
            Some("grey") => Expression::Grey,
            Some("mono") => {
                let on = |k: &str| x.get(k).and_then(Value::as_bool).unwrap_or(true);
                Expression::Mono {
                    threshold: level("threshold"),
                    alpha: level("alpha"),
                    black: on("black"),
                    white: on("white"),
                }
            }
            _ => Expression::Colour,
        };
    }
    l.expression_kept = v.get("expressionKept").and_then(Value::as_bool).unwrap_or(false);
    l.fill = colour(v.get("fill"), Rgba::WHITE);
    l.foil = v
        .get("foil")
        .and_then(Value::as_i64)
        .filter(|_| kind == LayerKind::Fill)
        .map(craftstudiopaint_engine::foil::Finish::from_level);
    if let Some(g) = v.get("gradient").filter(|g| g.is_object()) {
        let pair = |k: &str| {
            let a = g.get(k).and_then(Value::as_array);
            let n = |i: usize| a.and_then(|a| a.get(i)).and_then(Value::as_f64).map_or(0.0, |x| x as f32);
            (n(0), n(1))
        };
        let stops: Vec<GradientStop> = g
            .get("stops")
            .and_then(Value::as_array)
            .map(|s| {
                s.iter()
                    .take(256)
                    .filter_map(|s| {
                        let a = s.as_array()?;
                        let n = |i: usize| a.get(i).and_then(Value::as_f64).map(|x| x as f32);
                        // a ticked mixing rate curve's points after the colour
                        let curve = a.get(5).and_then(Value::as_array).map(|pts| {
                            let pts: Vec<(f32, f32)> = pts
                                .iter()
                                .take(32)
                                .filter_map(|p| {
                                    let p = p.as_array()?;
                                    Some((p.first()?.as_f64()? as f32, p.get(1)?.as_f64()? as f32))
                                })
                                .collect();
                            craftstudiopaint_engine::curve::Curve::new(&pts)
                        });
                        Some(GradientStop {
                            at: n(0)?.clamp(0.0, 1.0),
                            colour: Rgba::new(n(1)?, n(2)?, n(3)?, n(4).unwrap_or(1.0)).clamped(),
                            curve,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        if !stops.is_empty() {
            l.gradient = Some(Gradient {
                stops,
                start: pair("start"),
                end: pair("end"),
                shape: match g.get("shape").and_then(Value::as_str) {
                    Some("circle") => GradientShape::Circle,
                    Some("ellipse") => GradientShape::Ellipse,
                    _ => GradientShape::Line,
                },
                thickness: g
                    .get("thickness")
                    .and_then(Value::as_f64)
                    .map(|t| t as f32)
                    .filter(|t| t.is_finite() && *t >= 0.0)
                    .unwrap_or(1.0),
                edge: match g.get("edge").and_then(Value::as_str) {
                    Some("repeat") => GradientEdge::Repeat,
                    Some("reflect") => GradientEdge::Reflect,
                    Some("nothing") => GradientEdge::Nothing,
                    _ => GradientEdge::Extend,
                },
                mix: g
                    .get("mix")
                    .and_then(Value::as_u64)
                    .map_or(craftstudiopaint_engine::fills::GRADIENT_MIX, |m| m.min(3) as u8),
                correction: g
                    .get("correction")
                    .and_then(Value::as_u64)
                    .map_or(craftstudiopaint_engine::fills::GRADIENT_CORRECTION, |c| c.min(4) as u8),
            });
        }
    }
    if kind == LayerKind::Vector {
        l.strokes = v
            .get("strokes")
            .and_then(Value::as_array)
            .map(|s| {
                let line = |s| stroke_from(set, s, &pictures.brushes, &pictures.held);
                s.iter().filter_map(line).map(Arc::new).collect()
            })
            .unwrap_or_default();
    }
    if let Some(t) = v.get("text").filter(|t| t.is_object()) {
        l.text = Some(text_from(t));
    }
    l.texts = v
        .get("texts")
        .and_then(Value::as_array)
        .map(|a| a.iter().take(4096).filter(|t| t.is_object()).map(text_from).collect())
        .unwrap_or_default();
    if kind == LayerKind::Balloon {
        l.balloons = v
            .get("balloons")
            .and_then(Value::as_array)
            .map(|a| a.iter().take(4096).filter_map(balloon_from).collect())
            .unwrap_or_default();
    }
    if kind == LayerKind::Streams {
        l.streams = v.get("streams").filter(|s| s.is_object()).and_then(streams_from);
    }
    if let Some(m) = v.get("material").filter(|m| kind == LayerKind::Image && m.is_object()) {
        let size = |k: &str| m.get(k).and_then(Value::as_u64).map_or(1, |v| v.clamp(1, 1 << 15) as u32);
        let picture = pictures.raster(m.get("blob"), size("width"), size("height"));
        let mut material = craftstudiopaint_engine::image_layer::ImageMaterial::new(picture, 0.0, 0.0);
        material.centre = m.get("centre").and_then(point_from).unwrap_or(material.centre);
        material.scale_x = f(m, "scaleX", 100.0).clamp(0.01, 100_000.0);
        material.scale_y = f(m, "scaleY", 100.0).clamp(0.01, 100_000.0);
        material.angle = f(m, "angle", 0.0);
        material.flip_x = b(m, "flipX", false);
        material.flip_y = b(m, "flipY", false);
        material.tiling = b(m, "tiling", false);
        let index = |k: &str| m.get(k).and_then(Value::as_u64).map_or(0, |v| v.min(2) as u8);
        material.tile_method = craftstudiopaint_engine::image_layer::TileMethod::from_index(index("tileMethod"));
        material.tile_direction =
            craftstudiopaint_engine::image_layer::TileDirection::from_index(index("tileDirection"));
        l.material = Some(material);
    }
    if kind == LayerKind::Model3D {
        l.scene = v.get("scene").and_then(crate::scene_json::scene_from).map(Box::new);
    }
    if kind == LayerKind::Folder {
        l.children = v
            .get("children")
            .and_then(Value::as_array)
            .map(|c| c.iter().filter_map(|c| layer_from(doc, set, c, pictures, depth + 1, count)).collect())
            .unwrap_or_default();
    }
    Some(l)
}

/// A project file read back: the document and the layer that was chosen.
pub fn read_project(bytes: &[u8]) -> Result<(Document, u64), FileError> {
    read_project_told(bytes).map(|(doc, chosen, _)| (doc, chosen))
}

/// The same, and whether all of it was there: a file cut short or damaged opens with what could be
/// read, and isn't to be written over.
pub fn read_project_told(bytes: &[u8]) -> Result<(Document, u64, bool), FileError> {
    read_project_within(bytes, &Room::any())
}

/// [`read_project_told`], refused once it takes more than `room` has.
pub(crate) fn read_project_within(bytes: &[u8], room: &Room) -> Result<(Document, u64, bool), FileError> {
    let no_room = || room.refused().map_or(Ok(()), |why| Err(FileError::TooLarge(why.to_owned())));
    if bytes.get(..8) != Some(MAGIC.as_slice()) {
        return Err(FileError::NotOurs);
    }
    let mut rd = Reader { b: bytes, at: 8 };
    let version = rd.u32().ok_or(FileError::Damaged("no version"))?;
    if version > VERSION {
        return Err(FileError::Newer(version));
    }
    let n = rd.u32().ok_or(FileError::Damaged("no contents"))? as usize;
    let text = rd.bytes(n).ok_or(FileError::Damaged("contents cut short"))?;
    let head: Value = serde_json::from_slice(text).map_err(|_| FileError::Damaged("contents unreadable"))?;
    let mut blobs = Vec::new();
    while let Some(n) = rd.u32() {
        match rd.bytes(n as usize) {
            Some(b) => blobs.push(b),
            // (cut short: what is there of it)
            None => {
                blobs.push(rd.b.get(rd.at..).unwrap_or_default());
                break;
            }
        }
    }
    let width = head.get("width").and_then(Value::as_u64).ok_or(FileError::Damaged("no width"))?;
    let height = head.get("height").and_then(Value::as_u64).ok_or(FileError::Damaged("no height"))?;
    let dpi = head.get("dpi").and_then(Value::as_u64).unwrap_or(72);
    let clamp = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
    let paper = head.get("paper").map_or(Paper::WHITE, |p| {
        let present = b(p, "present", true);
        Paper {
            colour: colour(p.get("colour"), Rgba::WHITE),
            visible: present && b(p, "visible", true),
            present,
            locked: b(p, "locked", false),
        }
    });
    // its time-lapse: what of it is there
    let lapse = head.get("timelapse").and_then(Value::as_array).and_then(|parts| {
        let at = |p: &Value| p.as_u64().and_then(|i| blobs.get(usize::try_from(i).ok()?).copied());
        crate::timelapse::from_parts(parts.iter().map_while(at))
    });
    let shell = Document::from_parts(clamp(width), clamp(height), clamp(dpi).min(100_000), paper, Vec::new());
    let set = ToolSet::defaults();
    let brushes = crate::brushfile::read(&head, &blobs);
    room.canvas(shell.width, shell.height);
    no_room()?;
    let mut pictures =
        Pictures { brushes, ..Pictures::new(blobs, head.get("layers"), shell.width, shell.height, room) };
    if let Some(held) = head.get("heldTiles").filter(|h| h.is_object()) {
        let (w, h) = crate::heldfile::size(held.get("count").and_then(Value::as_u64).unwrap_or(0));
        pictures.held = pictures.raster(held.get("blob"), w, h);
    }
    no_room()?;
    let mut count = 0;
    let layers: Vec<Layer> = head
        .get("layers")
        .and_then(Value::as_array)
        .map(|l| l.iter().filter_map(|l| layer_from(&shell, &set, l, &pictures, 0, &mut count)).collect())
        .unwrap_or_default();
    no_room()?;
    let mut doc = Document::from_parts(shell.width, shell.height, shell.dpi, shell.paper, layers);
    if doc.layers.is_empty() {
        doc = Document::from_parts(shell.width, shell.height, shell.dpi, shell.paper, Vec::new());
        doc.add_layer();
    }
    // the basic expression colour new layers take (colour in files from before it was kept)
    doc.basic = match head.get("basic").and_then(Value::as_str) {
        Some("grey") => Expression::Grey,
        Some("mono") => Expression::from_index(2),
        _ => Expression::Colour,
    };
    // vector and text layers draw their pixels again
    let redraw: Vec<u64> = doc.all().iter().filter(|l| l.kind.drawn()).map(|l| l.id).collect();
    for id in redraw {
        doc.redraw(id);
        if let Some(l) = doc.layer_mut(id) {
            l.pixels.pack();
        }
        room.take(doc.layer(id).map_or(0, |l| l.pixels.held_bytes()), 0);
        no_room()?;
    }
    // an animation work's timelines (each folder's track by its layer's id)
    let saved = |id: u64| doc.layer(id).map_or(1.0, |l| l.opacity);
    let animation = crate::animfile::from_json(head.get("animation"), doc.first_centre(), &saved);
    doc.animation = animation;
    doc.lapse = lapse;
    doc.comps = std::sync::Arc::new(crate::compsfile::from_json(head.get("comps"), &doc));
    doc.show_frame();
    let chosen = head.get("chosen").and_then(Value::as_u64).filter(|id| doc.layer(*id).is_some_and(|l| !l.is_folder()));
    let chosen = chosen.or_else(|| doc.layers.last().map(|l| l.id)).unwrap_or(0);
    Ok((doc, chosen, !pictures.damaged.get()))
}

// ---- exports ----

/// The document flattened as exports show it (draft and selection layers left out), premultiplied
/// RGBA.
pub(crate) fn flattened(doc: &Document) -> Raster {
    let mut d = doc.clone();
    fn hide_drafts(list: &mut [Layer]) {
        for l in list {
            if l.draft || l.selection {
                l.visible = false;
            }
            hide_drafts(&mut l.children);
        }
    }
    hide_drafts(&mut d.layers);
    let mut c = Composite::new(d.width, d.height);
    c.update(&d);
    c.picture().clone()
}

/// A raster's pixels made straight RGBA.
pub(crate) fn straight(r: &Raster) -> Vec<u8> {
    let rect = craftstudiopaint_engine::geom::IRect { x0: 0, y0: 0, x1: r.width() as i32, y1: r.height() as i32 };
    let mut px = r.read_rect(rect);
    for p in px.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    px
}

/// The picture as a PNG (RGBA, the paper as shown).
pub fn png_bytes(doc: &Document) -> Result<Vec<u8>, String> {
    let picture = flattened(doc);
    let rgba = straight(&picture);
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, picture.width(), picture.height());
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let dpm = (doc.dpi as f32 / 0.0254).round() as u32;
        enc.set_pixel_dims(Some(png::PixelDimensions { xppu: dpm, yppu: dpm, unit: png::Unit::Meter }));
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// The picture as an exported PNG (as measured: IHDR, then the sRGB profile when `icc`, the
/// resolution and our name as its software, then the picture), packed as hard as `level` asks.
pub fn png_export_bytes(doc: &Document, icc: bool, level: crate::prefs::PngLevel) -> Result<Vec<u8>, String> {
    use crate::prefs::PngLevel;
    let picture = flattened(doc);
    let rgba = straight(&picture);
    let write = |compression: png::Compression| png_export_with(doc.dpi, &picture, &rgba, icc, compression);
    match level {
        // the slowest: the deflater's best and its usual level both tried, the smaller kept (its
        // best alone can come out a little larger on drawings)
        PngLevel::High => {
            let best = write(png::Compression::High)?;
            let usual = write(png::Compression::Balanced)?;
            Ok(if best.len() <= usual.len() { best } else { usual })
        }
        PngLevel::Mid => write(png::Compression::Balanced),
        // the fast PNG-tuned deflater
        PngLevel::Low => write(png::Compression::Fast),
    }
}

/// A PNG export's file of `picture` (its straight pixels `rgba`) at `dpi`, packed by `compression`.
fn png_export_with(
    dpi: u32,
    picture: &Raster,
    rgba: &[u8],
    icc: bool,
    compression: png::Compression,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, picture.width(), picture.height());
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(compression);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        if icc {
            let mut data = crate::icc::SRGB_NAME.as_bytes().to_vec();
            data.extend_from_slice(&[0, 0]);
            data.extend(miniz_oxide::deflate::compress_to_vec_zlib(&crate::icc::srgb_profile(), 9));
            w.write_chunk(png::chunk::ChunkType(*b"iCCP"), &data).map_err(|e| e.to_string())?;
        }
        // pixels a metre, cut to a whole number (measured: 2834 at 72 dpi)
        let dpm = (f64::from(dpi) / 0.0254) as u32;
        let mut phys = dpm.to_be_bytes().to_vec();
        phys.extend_from_slice(&dpm.to_be_bytes());
        phys.push(1);
        w.write_chunk(png::chunk::ChunkType(*b"pHYs"), &phys).map_err(|e| e.to_string())?;
        let mut text = b"Software\0".to_vec();
        text.extend_from_slice(crate::APP_NAME.as_bytes());
        w.write_chunk(png::chunk::ChunkType(*b"tEXt"), &text).map_err(|e| e.to_string())?;
        w.write_image_data(rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// The picture as JPEG writes it (no clear: over white), its rows' RGB.
fn rgb_on_white(doc: &Document) -> (u32, u32, Vec<u8>) {
    let picture = flattened(doc);
    let (w, h) = (picture.width(), picture.height());
    let mut out = Vec::with_capacity(w as usize * h as usize * 3);
    for y in 0..h {
        for x in 0..w {
            // premultiplied over white
            let [r, g, b, a] = picture.pixel(x, y);
            let k = 255 - u16::from(a);
            for v in [r, g, b] {
                out.push((u16::from(v) + k).min(255) as u8);
            }
        }
    }
    (w, h, out)
}

/// The quality JPEG exports are written at (measured: the export settings' quality 100).
pub const JPEG_QUALITY: u8 = 100;

/// The picture as a JPEG (File › Export (Single Layer) › .jpg): what shows, clear parts white, at
/// the document's resolution.
pub fn jpeg_bytes(doc: &Document) -> Result<Vec<u8>, String> {
    let (w, h, rgb) = rgb_on_white(doc);
    let (Ok(w), Ok(h)) = (u16::try_from(w), u16::try_from(h)) else { return Err("too big for a JPEG".to_owned()) };
    let mut out = Vec::new();
    let mut enc = jpeg_encoder::Encoder::new(&mut out, JPEG_QUALITY);
    enc.set_density(jpeg_encoder::PixelDensity::dpi(u16::try_from(doc.dpi).unwrap_or(u16::MAX)));
    enc.encode(&rgb, w, h, jpeg_encoder::ColorType::Rgb).map_err(|e| e.to_string())?;
    Ok(out)
}

// ---------------------------------------------------------------- the export settings

/// How an export's colours are expressed (measured list).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExpressionColour {
    /// As the document is (ours: its colours).
    #[default]
    Auto,
    /// Black or white by brightness.
    Threshold,
    /// Black and white by tone: greys screened into dots (ours: a new tone's screen).
    Toning,
    Gray,
    Rgb,
}

impl ExpressionColour {
    pub const ALL: [ExpressionColour; 5] = [
        ExpressionColour::Auto,
        ExpressionColour::Threshold,
        ExpressionColour::Toning,
        ExpressionColour::Gray,
        ExpressionColour::Rgb,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ExpressionColour::Auto => "Auto detect appropriate color depth",
            ExpressionColour::Threshold => "Duotone(Threshold)",
            ExpressionColour::Toning => "Duotone(Toning)",
            ExpressionColour::Gray => "Gray",
            ExpressionColour::Rgb => "RGB color",
        }
    }
}

/// The longest side an export may have, pixels (read: the width and height boxes' most; the
/// longer side kept within it, the scale ratio's most cut down to a whole per cent with it).
pub const MAX_SIDE: u32 = 20_000;

/// The resolution box's range, dots per inch (measured: the slider's ends on a 72 dpi canvas; the
/// button's own record holds 1 to 1000. GUESS: 72 is fixed, not the canvas's own resolution).
pub const OUTPUT_DPI: (u32, u32) = (72, 1200);

/// An export's size (measured: a scale from the document, a size in pixels, or a resolution).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OutputSize {
    /// Percent.
    Scale(f32),
    Pixels(u32, u32),
    /// Dots per inch: the picture grows or shrinks with it from the document's.
    Dpi(u32),
}

/// An export's settings (measured: the export settings dialog's rows and their defaults).
#[derive(Clone, Debug, PartialEq)]
pub struct ExportOptions {
    pub preview: bool,
    pub draft: bool,
    pub text: bool,
    /// A work's pages: the story's information outside the bleed, and the folios (GUESS: both on at
    /// first; what shows is the work's own settings).
    pub story: bool,
    pub folio: bool,
    pub colour: ExpressionColour,
    pub icc: bool,
    pub transparency: bool,
    pub size: OutputSize,
    /// The unit the output size's width and height read in: a place in the New dialog's unit
    /// list (cm, mm, in, px, pt; px at first). How the boxes read, not what goes out.
    pub unit: usize,
    /// Scaled for comics (else for illustrations).
    pub comic: bool,
    /// JPEG's quality, 1..100.
    pub quality: u8,
    /// WebP: prioritise the file's size (a lossy picture at `webp_quality`), else its quality
    /// (lossless).
    pub small_webp: bool,
    /// WebP's quality for the smaller file, 1..100 (100 as the settings start).
    pub webp_quality: u8,
    /// PSD and PSB: the picture as one background layer.
    pub background: bool,
    /// PDF: its document information, page layout and compression.
    pub pdf: crate::pdf::PdfInfo,
    /// PNG: how hard the picture is packed (the File preference's).
    pub png_level: crate::prefs::PngLevel,
    /// A picture laid over what goes out (the Watermark group).
    pub watermark: crate::watermark::Watermark,
    /// The noise pattern laid over it (the Watermark group's Noise pattern).
    pub noise: crate::watermark::Noise,
    /// Advanced color settings: the layers' tone effect kept in the export (ours: on at first).
    pub layer_tone: bool,
    /// Advanced color settings' Frequency: the layers' tones scaled with the export (Depend on
    /// export scale), else kept at their lines per inch (Follow layer settings, first in its list).
    pub tone_by_scale: bool,
}

impl Default for ExportOptions {
    fn default() -> ExportOptions {
        ExportOptions {
            preview: true,
            draft: false,
            text: true,
            story: true,
            folio: true,
            colour: ExpressionColour::Auto,
            icc: true,
            transparency: true,
            size: OutputSize::Scale(100.0),
            unit: crate::ui::dialog::NEW_UNIT_PX,
            comic: false,
            quality: 100,
            small_webp: false,
            webp_quality: 100,
            background: false,
            pdf: crate::pdf::PdfInfo::default(),
            png_level: crate::prefs::PngLevel::Mid,
            watermark: crate::watermark::Watermark::default(),
            noise: crate::watermark::Noise::default(),
            layer_tone: true,
            tone_by_scale: false,
        }
    }
}

impl ExportOptions {
    /// The size the picture comes out at from a `w` x `h` document at `dpi`, its longer side
    /// within [`MAX_SIDE`] (a scale or resolution past it shrinks the whole picture to it: ours).
    pub fn out_size(&self, w: u32, h: u32, dpi: u32) -> (u32, u32) {
        let scaled = |k: f32| {
            let k = if k.is_finite() && k > 0.0 { k } else { 1.0 };
            let k = k.min(MAX_SIDE as f32 / w.max(h).max(1) as f32);
            (((w as f32 * k).round() as u32).clamp(1, MAX_SIDE), ((h as f32 * k).round() as u32).clamp(1, MAX_SIDE))
        };
        match self.size {
            OutputSize::Scale(p) => scaled(p / 100.0),
            OutputSize::Pixels(a, b) => (a.clamp(1, MAX_SIDE), b.clamp(1, MAX_SIDE)),
            OutputSize::Dpi(_) => scaled(self.out_dpi(dpi) as f32 / dpi.max(1) as f32),
        }
    }

    /// The resolution the picture comes out at from a document at `dpi`.
    pub fn out_dpi(&self, dpi: u32) -> u32 {
        match self.size {
            OutputSize::Dpi(v) => v.clamp(OUTPUT_DPI.0, OUTPUT_DPI.1),
            _ => dpi,
        }
    }
}

/// The document as an export with `o` sees it: draft layers in only when asked, text layers out
/// when asked, selection layers never (they are kept in `.clip` files alone), at its output size
/// (and resolution).
pub fn export_document(doc: &Document, o: &ExportOptions) -> Document {
    let mut d = doc.clone();
    let (w, h) = o.out_size(d.width, d.height, d.dpi);
    let dpi = o.out_dpi(d.dpi);
    // the layers' tones as the advanced colour settings say: left out, or scaled with the picture
    // (a cell as many pixels as the canvas's took, times the scale; ours)
    let tone_k = (dpi as f32 / d.dpi.max(1) as f32) / (w as f32 / d.width.max(1) as f32);
    fn hide(list: &mut [Layer], o: &ExportOptions, tone_k: f32) {
        for l in list {
            if (l.draft && !o.draft) || (l.text.is_some() && !o.text) || l.selection {
                l.visible = false;
            }
            if !o.layer_tone {
                l.tone = None;
            } else if o.tone_by_scale
                && tone_k.is_finite()
                && tone_k > 0.0
                && let Some(t) = l.tone.as_mut()
            {
                t.frequency *= tone_k;
            }
            // a draft layer shown on purpose isn't left out again
            if l.draft && o.draft {
                l.draft = false;
            }
            hide(&mut l.children, o, tone_k);
        }
    }
    hide(&mut d.layers, o, tone_k);
    if (w, h) != (d.width, d.height) || dpi != d.dpi {
        let interp = if o.comic { craftstudiopaint_engine::transform::Interp::Bilinear } else { Default::default() };
        d = craftstudiopaint_engine::canvas::resampled(&d, w, h, dpi, interp);
    }
    d
}

/// The export's single picture (premultiplied): the prepared document flattened, over white when
/// transparency isn't kept, its colours expressed as asked.
pub fn export_picture(doc: &Document, o: &ExportOptions) -> Raster {
    let d = export_document(doc, o);
    let mut r = flattened(&d);
    // the watermark over the picture at its output size, then the noise pattern, before its
    // colours are expressed (ours)
    o.watermark.lay(&mut r);
    o.noise.apply(&mut r);
    let (w, h) = (r.width(), r.height());
    let grey = craftstudiopaint_engine::fills::luma;
    // toning screens the greys with a new tone's screen (60 lines an inch, circles at 45
    // degrees) at the export's resolution, black where its dots cover, else white (ours: the
    // advanced colour settings' tone rows not built)
    let screen = craftstudiopaint_engine::fills::Tone::default();
    for y in 0..h {
        for x in 0..w {
            let [mut cr, mut cg, mut cb, mut a] = r.pixel(x, y).map(f32::from);
            if !o.transparency && a < 255.0 {
                let k = 255.0 - a;
                (cr, cg, cb, a) = (cr + k, cg + k, cb + k, 255.0);
            }
            match o.colour {
                ExpressionColour::Gray => {
                    let v = grey(cr, cg, cb);
                    (cr, cg, cb) = (v, v, v);
                }
                ExpressionColour::Threshold => {
                    // half the pixel's own opacity is the threshold (the colours premultiplied)
                    let v = if a > 0.0 && grey(cr, cg, cb) / a >= 0.5 { a } else { 0.0 };
                    (cr, cg, cb) = (v, v, v);
                }
                ExpressionColour::Toning => {
                    let ink = screen.apply([cr, cg, cb, a].map(|v| v / 255.0), x, y, d.dpi);
                    let v = if a > 0.0 && ink[3] <= 0.0 { a } else { 0.0 };
                    (cr, cg, cb) = (v, v, v);
                }
                ExpressionColour::Auto | ExpressionColour::Rgb => {}
            }
            r.set_pixel(x, y, [cr, cg, cb, a].map(|v| v.round().clamp(0.0, 255.0) as u8));
        }
    }
    r
}

/// A one-layer document of `picture` at `dpi` (no paper), for the picture formats' writers.
fn picture_document(picture: Raster, dpi: u32) -> Document {
    let mut d = Document::new(picture.width(), picture.height(), dpi);
    d.paper.present = false;
    let id = d.add_layer();
    if let Some(l) = d.layer_mut(id) {
        l.pixels = picture;
    }
    d
}

/// The export of `kind`'s file with `o` (the picture formats; PSD and PSB keep their layers).
pub fn export_bytes(doc: &Document, kind: crate::ui::FileKind, o: &ExportOptions) -> Result<Vec<u8>, String> {
    use crate::ui::FileKind;
    let dpi = o.out_dpi(doc.dpi);
    match kind {
        FileKind::Psd | FileKind::Psb => {
            let d = if o.background { picture_document(export_picture(doc, o), dpi) } else { export_document(doc, o) };
            Ok(if kind == FileKind::Psb { psb_bytes(&d) } else { psd_bytes(&d) })
        }
        FileKind::Project | FileKind::Clip => Err("not an export".to_owned()),
        // an animation's files are written by `animexport`
        FileKind::Gif | FileKind::Apng | FileKind::Avi | FileKind::WebpAnim => Err("not a single picture".to_owned()),
        FileKind::Pdf => {
            let picture = export_picture(doc, o);
            let profile = if o.icc { crate::icc::srgb_profile() } else { Vec::new() };
            crate::pdf::pdf_bytes(&picture, dpi, &o.pdf, &profile, crate::APP_NAME)
        }
        FileKind::Png | FileKind::Jpeg | FileKind::Bmp | FileKind::Tiff | FileKind::Tga | FileKind::Webp => {
            picture_bytes(export_picture(doc, o), dpi, kind, o)
        }
    }
}

/// `picture` at `dpi` as `kind`'s file (the plain picture formats).
pub(crate) fn picture_bytes(
    picture: Raster,
    dpi: u32,
    kind: crate::ui::FileKind,
    o: &ExportOptions,
) -> Result<Vec<u8>, String> {
    use crate::ui::FileKind;
    let d = picture_document(picture, dpi);
    match kind {
        FileKind::Png => png_export_bytes(&d, o.icc, o.png_level),
        FileKind::Jpeg => jpeg_bytes_at(&d, o.quality),
        FileKind::Bmp => Ok(bmp_bytes(&d)),
        FileKind::Tiff => Ok(tiff_bytes(&d)),
        FileKind::Tga => Ok(tga_bytes(&d)),
        FileKind::Webp => webp_export_bytes(&d, o),
        _ => Err("not a single picture".to_owned()),
    }
}

/// The picture a lossy export's file holds, read back (straight RGBA, its size): a JPEG's, a
/// WebP's whose file's size comes first; none for the formats that keep every pixel.
pub(crate) fn written_picture(
    doc: &Document,
    kind: crate::ui::FileKind,
    o: &ExportOptions,
) -> Option<crate::ui::export_look::Written> {
    use crate::ui::FileKind;
    match kind {
        FileKind::Jpeg => {
            let bytes = export_bytes(doc, kind, o).ok()?;
            let size = Some(bytes.len());
            let mut d = jpeg_decoder::Decoder::new(std::io::Cursor::new(bytes));
            let px = d.decode().ok()?;
            let info = d.info()?;
            let rgba = match info.pixel_format {
                jpeg_decoder::PixelFormat::RGB24 => {
                    px.as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect()
                }
                jpeg_decoder::PixelFormat::L8 => px.iter().flat_map(|v| [*v, *v, *v, 255]).collect(),
                _ => return None,
            };
            let (width, height) = (u32::from(info.width), u32::from(info.height));
            Some(crate::ui::export_look::Written { size, width, height, rgba })
        }
        FileKind::Webp if o.small_webp => {
            let bytes = export_bytes(doc, kind, o).ok()?;
            let size = Some(bytes.len());
            let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
            let mut buf = vec![0; d.output_buffer_size()?];
            d.read_image(&mut buf).ok()?;
            let (width, height) = d.dimensions();
            let rgba = if d.has_alpha() {
                buf
            } else {
                buf.as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect()
            };
            Some(crate::ui::export_look::Written { size, width, height, rgba })
        }
        _ => None,
    }
}

/// The picture as an exported WebP: lossless when its quality comes first (measured), else lossy
/// at the quality set; the sRGB profile in it when asked (measured: VP8X, ICCP, VP8L).
pub fn webp_export_bytes(doc: &Document, o: &ExportOptions) -> Result<Vec<u8>, String> {
    let picture = flattened(doc);
    let rgba = straight(&picture);
    let profile = if o.icc { crate::icc::srgb_profile() } else { Vec::new() };
    if o.small_webp {
        let icc = (!profile.is_empty()).then_some(profile.as_slice());
        return crate::vp8::webp_lossy(&rgba, picture.width(), picture.height(), o.webp_quality, icc);
    }
    let mut out = Vec::new();
    let mut enc = image_webp::WebPEncoder::new(&mut out);
    if !profile.is_empty() {
        enc.set_icc_profile(profile);
    }
    enc.encode(&rgba, picture.width(), picture.height(), image_webp::ColorType::Rgba8).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The picture as a JPEG at `quality` (1..100).
pub fn jpeg_bytes_at(doc: &Document, quality: u8) -> Result<Vec<u8>, String> {
    let (w, h, rgb) = rgb_on_white(doc);
    let (Ok(w), Ok(h)) = (u16::try_from(w), u16::try_from(h)) else { return Err("too big for a JPEG".to_owned()) };
    let mut out = Vec::new();
    let mut enc = jpeg_encoder::Encoder::new(&mut out, quality.clamp(1, 100));
    enc.set_density(jpeg_encoder::PixelDensity::dpi(u16::try_from(doc.dpi).unwrap_or(u16::MAX)));
    enc.encode(&rgb, w, h, jpeg_encoder::ColorType::Rgb).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The picture as a BMP: 24-bit, rows bottom up padded to four bytes, clear parts white.
pub fn bmp_bytes(doc: &Document) -> Vec<u8> {
    let (w, h, rgb) = rgb_on_white(doc);
    let row = (w as usize * 3).div_ceil(4) * 4;
    let size = 54 + row * h as usize;
    let ppm = (doc.dpi as f32 / 0.0254).round() as u32;
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(size as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&((row * h as usize) as u32).to_le_bytes());
    out.extend_from_slice(&ppm.to_le_bytes());
    out.extend_from_slice(&ppm.to_le_bytes());
    out.extend_from_slice(&[0; 8]);
    for y in (0..h as usize).rev() {
        let start = y * w as usize * 3;
        for [r, g, b] in rgb.get(start..start + w as usize * 3).unwrap_or_default().as_chunks::<3>().0 {
            out.extend_from_slice(&[*b, *g, *r]);
        }
        out.resize(out.len() + row - w as usize * 3, 0);
    }
    out
}

/// The picture as a Targa: 32-bit with its clear parts kept, uncompressed, rows top down.
pub fn tga_bytes(doc: &Document) -> Vec<u8> {
    let picture = flattened(doc);
    let rgba = straight(&picture);
    let (w, h) = (picture.width(), picture.height());
    let mut out = Vec::with_capacity(18 + rgba.len());
    out.extend_from_slice(&[0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.extend_from_slice(&(w.min(u32::from(u16::MAX)) as u16).to_le_bytes());
    out.extend_from_slice(&(h.min(u32::from(u16::MAX)) as u16).to_le_bytes());
    // 32 bits a pixel; 8 of them alpha, the first row at the top
    out.extend_from_slice(&[32, 0x28]);
    for [r, g, b, a] in rgba.as_chunks::<4>().0 {
        out.extend_from_slice(&[*b, *g, *r, *a]);
    }
    out
}

/// The picture as a TIFF: 8-bit RGBA (its clear parts kept), uncompressed, one strip, at the
/// document's resolution.
pub fn tiff_bytes(doc: &Document) -> Vec<u8> {
    let picture = flattened(doc);
    let rgba = straight(&picture);
    let (w, h) = (picture.width(), picture.height());
    // header, then the pixels, then the bits per sample, the resolutions and the directory
    let data_at = 8u32;
    let bits_at = data_at + rgba.len() as u32;
    let res_at = bits_at + 8;
    let dir_at = res_at + 16;
    let mut out = Vec::with_capacity(dir_at as usize + 2 + 14 * 12 + 4);
    out.extend_from_slice(b"II");
    out.extend_from_slice(&42u16.to_le_bytes());
    out.extend_from_slice(&dir_at.to_le_bytes());
    out.extend_from_slice(&rgba);
    for _ in 0..4 {
        out.extend_from_slice(&8u16.to_le_bytes());
    }
    for _ in 0..2 {
        out.extend_from_slice(&doc.dpi.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
    }
    // (tag, type, count, value): 3 short, 4 long, 5 rational
    let entries: [(u16, u16, u32, u32); 14] = [
        (256, 4, 1, w),
        (257, 4, 1, h),
        (258, 3, 4, bits_at),
        (259, 3, 1, 1),
        (262, 3, 1, 2),
        (273, 4, 1, data_at),
        (277, 3, 1, 4),
        (278, 4, 1, h),
        (279, 4, 1, rgba.len() as u32),
        (282, 5, 1, res_at),
        (283, 5, 1, res_at + 8),
        (284, 3, 1, 1),
        (296, 3, 1, 2),
        // the fourth sample: unassociated alpha
        (338, 3, 1, 2),
    ];
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for (tag, kind, count, value) in entries {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}

/// The PSD key of a layer mode (the ones PSDs lack as normal; through as pass).
fn blend_key(b: LayerBlend) -> &'static [u8; 4] {
    let LayerBlend::Mode(m) = b else { return b"pass" };
    match m {
        BlendMode::Darken => b"dark",
        BlendMode::Multiply => b"mul ",
        BlendMode::ColorBurn => b"idiv",
        BlendMode::LinearBurn => b"lbrn",
        BlendMode::Subtract => b"fsub",
        BlendMode::Lighten => b"lite",
        BlendMode::Screen => b"scrn",
        BlendMode::ColorDodge | BlendMode::GlowDodge => b"div ",
        BlendMode::Add | BlendMode::AddGlow => b"lddg",
        BlendMode::Overlay => b"over",
        BlendMode::SoftLight => b"sLit",
        BlendMode::HardLight => b"hLit",
        BlendMode::Difference => b"diff",
        BlendMode::VividLight => b"vLit",
        BlendMode::LinearLight => b"lLit",
        BlendMode::PinLight => b"pLit",
        BlendMode::HardMix => b"hMix",
        BlendMode::Exclusion => b"smud",
        BlendMode::DarkerColor => b"dkCl",
        BlendMode::LighterColor => b"lgCl",
        BlendMode::Divide => b"fdiv",
        BlendMode::Hue => b"hue ",
        BlendMode::Saturation => b"sat ",
        BlendMode::Color => b"colr",
        BlendMode::Brightness => b"lum ",
        _ => b"norm",
    }
}

/// A layer's own picture for a PSD: its pixels (a fill's or gradient's colours), its tone and
/// layer colour applied and its mask taken in, where its keyframes have it at the frame shown;
/// premultiplied.
fn layer_picture(doc: &Document, l: &Layer) -> Raster {
    let moved = doc.shown_map(l.id).map(|m| craftstudiopaint_engine::compose::layer_through(l, m));
    let l = moved.as_ref().unwrap_or(l);
    // (the tiles opened to look at each pixel go with the picture made)
    let (own, hidden) = (l.pixels.apart(), l.mask.as_ref().filter(|m| m.enabled).map(|m| m.hidden.apart()));
    let mut r = Raster::new(doc.width, doc.height);
    let (cols, rows) = r.grid();
    for ty in 0..rows {
        for tx in 0..cols {
            let mut tile = Tile::transparent();
            let mut any = false;
            for (k, p) in tile.px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (tx * TILE + k as u32 % TILE, ty * TILE + k as u32 / TILE);
                if x >= doc.width || y >= doc.height {
                    continue;
                }
                let mut px: [f32; 4] = match l.kind {
                    LayerKind::Fill => {
                        let c = l.fill;
                        [c.r * c.a, c.g * c.a, c.b * c.a, c.a]
                    }
                    LayerKind::Gradient => l.gradient.as_ref().map_or([0.0; 4], |g| g.layer_at(x, y)),
                    _ => own.pixel(x, y).map(|v| f32::from(v) / 255.0),
                };
                if px[3] <= 0.0 {
                    continue;
                }
                if let Some(t) = l.tone {
                    // with Reflect layer opacity the opacity works inside the tone
                    let k = if t.reflect_opacity { l.opacity } else { 1.0 };
                    px = t.apply_at(px, x, y, doc.dpi, k);
                }
                if l.colour.on {
                    px = l.colour.apply(px);
                }
                if let Some(m) = &hidden {
                    let hide = f32::from(m.pixel(x, y)[3]) / 255.0;
                    px = px.map(|v| v * (1.0 - hide));
                }
                if px[3] > 0.0 {
                    any = true;
                }
                *p = px.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            if any {
                r.set_tile(tx, ty, Some(Arc::new(tile)));
            }
        }
    }
    r
}

fn put16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_be_bytes());
}

/// PackBits: runs of three or more of a byte repeated, other bytes as they are, 128 a packet.
fn packbits(row: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(row.len() + row.len() / 128 + 1);
    let mut i = 0;
    while i < row.len() {
        let Some(&b) = row.get(i) else { break };
        let run = row.get(i..).map_or(1, |rest| rest.iter().take(128).take_while(|&&v| v == b).count());
        if run >= 3 {
            out.push((1 - run as i16) as u8);
            out.push(b);
            i += run;
        } else {
            let start = i;
            while i < row.len() && i - start < 128 {
                if row.get(i..i + 3).is_some_and(|w| w.iter().all(|v| Some(v) == w.first())) {
                    break;
                }
                i += 1;
            }
            out.push((i - start - 1) as u8);
            out.extend_from_slice(row.get(start..i).unwrap_or_default());
        }
    }
    out
}

/// One channel of straight RGBA `px` (`w` wide), rows packed with their sizes first (four bytes
/// each in a big document, else two).
fn channel(px: &[u8], w: usize, c: usize, big: bool) -> Vec<u8> {
    let plane: Vec<u8> = px.as_chunks::<4>().0.iter().map(|p| p.get(c).copied().unwrap_or(0)).collect();
    let rows: Vec<Vec<u8>> = if w == 0 { Vec::new() } else { plane.chunks(w).map(packbits).collect() };
    let mut out = Vec::new();
    put16(&mut out, 1);
    for r in &rows {
        row_size(&mut out, r.len(), big);
    }
    for r in rows {
        out.extend_from_slice(&r);
    }
    out
}

/// A packed row's size: four bytes in a big document, else two.
fn row_size(out: &mut Vec<u8>, n: usize, big: bool) {
    if big {
        put32(out, len32(n));
    } else {
        put16(out, u16::try_from(n).unwrap_or(u16::MAX));
    }
}

/// A section's length: eight bytes in a big document, else four.
fn section_len(out: &mut Vec<u8>, n: usize, big: bool) {
    if big {
        out.extend_from_slice(&(n as u64).to_be_bytes());
    } else {
        put32(out, len32(n));
    }
}

fn unicode(out: &mut Vec<u8>, s: &str) {
    let units: Vec<u16> = s.encode_utf16().collect();
    put32(out, len32(units.len()));
    for u in units {
        put16(out, u);
    }
}

fn tagged(out: &mut Vec<u8>, key: &[u8; 4], data: &[u8]) {
    let pad = (4 - data.len() % 4) % 4;
    out.extend_from_slice(b"8BIM");
    out.extend_from_slice(key);
    put32(out, len32(data.len() + pad));
    out.extend_from_slice(data);
    out.extend(std::iter::repeat_n(0, pad));
}

/// A PSD layer's protection flags (its `lspf` block): transparent pixels, pixels, position, all.
pub(crate) const PSD_LOCK_ALPHA: u32 = 1;
pub(crate) const PSD_LOCK_PIXELS: u32 = 2;
pub(crate) const PSD_LOCK_ALL: u32 = 0x8000_0000;

/// The protection flags a layer is written with: its transparent pixels locked, or the whole
/// layer.
fn psd_locks(l: &Layer) -> u32 {
    (if l.lock_alpha { PSD_LOCK_ALPHA } else { 0 }) | (if l.locked { PSD_LOCK_ALL } else { 0 })
}

/// The adjustment layer block a correction is written as (its key and data), where the format
/// has one: levels, curves, invert, posterize, threshold, colour balance, hue/saturation,
/// brightness/contrast and gradient map.
fn adjustment_block(c: &Correction) -> Option<(&'static [u8; 4], Vec<u8>)> {
    let mut d = Vec::new();
    let i16s = |d: &mut Vec<u8>, vs: &[f32]| {
        for v in vs {
            d.extend_from_slice(&(v.round().clamp(-32768.0, 32767.0) as i16).to_be_bytes());
        }
    };
    let key: &'static [u8; 4] = match c {
        Correction::Reverse => b"nvrt",
        Correction::Posterize { levels } => {
            d.extend_from_slice(&(*levels.min(&255) as u16).to_be_bytes());
            d.extend_from_slice(&[0, 0]);
            b"post"
        }
        Correction::Binarize { threshold, .. } => {
            d.extend_from_slice(&(*threshold.min(&255) as u16).to_be_bytes());
            d.extend_from_slice(&[0, 0]);
            b"thrs"
        }
        Correction::BrightnessContrast { brightness, contrast } => {
            // and the mean level, and not Lab only
            i16s(&mut d, &[*brightness, *contrast, 127.0]);
            d.push(0);
            b"brit"
        }
        Correction::ColourBalance { levels, keep } => {
            for range in levels {
                i16s(&mut d, range);
            }
            d.push(u8::from(*keep));
            b"blnc"
        }
        Correction::HueSaturation { hue, saturation, luminosity } => {
            // version 2, not colourised (and its three numbers), the master's, then the six
            // colour ranges as they come (reds, yellows, greens, cyans, blues, magentas) unchanged
            d.extend_from_slice(&[0, 2, 0, 0]);
            i16s(&mut d, &[0.0, 0.0, 0.0, *hue, *saturation, *luminosity]);
            for k in 0..6 {
                let at = (315.0 + 60.0 * k as f32) % 360.0;
                i16s(&mut d, &[at, at + 30.0, at + 60.0, at + 90.0, 0.0, 0.0, 0.0]);
            }
            b"hue2"
        }
        Correction::ToneCurve(curves) => {
            // points, version 1, all four channels given (all, red, green, blue), each with its
            // points (up to 19): output then input, 0..255
            d.extend_from_slice(&[0, 0, 1, 0, 0, 0, 0b1111]);
            for c in curves {
                let pts: Vec<(f32, f32)> = c.points.iter().take(19).copied().collect();
                d.extend_from_slice(&(pts.len() as u16).to_be_bytes());
                for (x, y) in pts {
                    for v in [y, x] {
                        d.extend_from_slice(&(v.round().clamp(0.0, 255.0) as u16).to_be_bytes());
                    }
                }
            }
            b"curv"
        }
        Correction::Levels(all) => {
            // version 2, then 29 channels' levels: all, red, green, blue and the rest unchanged
            d.extend_from_slice(&[0, 2]);
            for k in 0..29 {
                let l = all.get(k).copied().unwrap_or_default();
                // the gamma brightens above 1, in hundredths
                let gamma = (100.0 / l.gamma().max(1e-3)).round().clamp(10.0, 999.0);
                for v in [l.shadow, l.highlight, l.out_low, l.out_high] {
                    d.extend_from_slice(&(v.round().clamp(0.0, 255.0) as u16).to_be_bytes());
                }
                d.extend_from_slice(&(gamma as u16).to_be_bytes());
            }
            b"levl"
        }
        Correction::GradientMap(m) => {
            // version 1, or 3 naming the way it mixes; not reversed or dithered, no name
            let way: Option<&[u8; 4]> = match m.mix {
                0 => None,
                3 => Some(b"Lnr "),
                _ => Some(b"Perc"),
            };
            d.extend_from_slice(&[0, if way.is_some() { 3 } else { 1 }, 0, 0]);
            if let Some(w) = way {
                d.extend_from_slice(w);
            }
            d.extend_from_slice(&0u32.to_be_bytes());
            // each colour stop: place 0..4096, middle 50 %, RGB in 0..65535, two spare bytes
            d.extend_from_slice(&(m.stops.len().min(usize::from(u16::MAX)) as u16).to_be_bytes());
            for (t, c) in &m.stops {
                d.extend_from_slice(&((t.clamp(0.0, 1.0) * 4096.0).round() as u32).to_be_bytes());
                d.extend_from_slice(&50u32.to_be_bytes());
                d.extend_from_slice(&0u16.to_be_bytes());
                for v in c {
                    d.extend_from_slice(&(u16::from(*v) * 257).to_be_bytes());
                }
                d.extend_from_slice(&[0; 4]);
            }
            // opaque at both ends (opacity in 255ths)
            d.extend_from_slice(&2u16.to_be_bytes());
            for t in [0u32, 4096] {
                d.extend_from_slice(&t.to_be_bytes());
                d.extend_from_slice(&50u32.to_be_bytes());
                d.extend_from_slice(&255u16.to_be_bytes());
            }
            // expansion 2, smooth (4096ths), length 32, solid; no seed, transparency or vector
            // colour; roughness (4096ths), RGB, its least and most (32768ths), a spare short
            for v in [2u16, 4096, 32, 0, 0, 0, 0, 0, 0, 4096, 3, 0, 0, 0, 0, 32768, 32768, 32768, 32768, 0] {
                d.extend_from_slice(&v.to_be_bytes());
            }
            b"grdm"
        }
        _ => return None,
    };
    Some((key, d))
}

/// A layer record (into `records`) and its channels (into `channels`).
#[allow(clippy::too_many_arguments)]
fn psd_record(
    records: &mut Vec<u8>,
    channels: &mut Vec<u8>,
    name: &str,
    picture: Option<&Raster>,
    blend: LayerBlend,
    opacity: f32,
    clipped: bool,
    visible: bool,
    locks: u32,
    divider: Option<u32>,
    adjust: Option<&Correction>,
    big: bool,
) {
    let (rect, data) = match picture {
        Some(r) => {
            let b = r.painted_bounds();
            if b.is_empty() {
                (
                    [0u32; 4],
                    vec![
                        (0i16, channel(&[], 0, 0, big)),
                        (1, channel(&[], 0, 1, big)),
                        (2, channel(&[], 0, 2, big)),
                        (-1, channel(&[], 0, 3, big)),
                    ],
                )
            } else {
                let mut px = r.read_rect(b);
                for p in px.as_chunks_mut::<4>().0 {
                    let a = u32::from(p[3]);
                    if a > 0 && a < 255 {
                        for c in &mut p[..3] {
                            *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                        }
                    }
                }
                let w = (b.x1 - b.x0).max(0) as usize;
                let rect = [b.x0.max(0) as u32, b.y0.max(0) as u32, b.x1.max(0) as u32, b.y1.max(0) as u32];
                (
                    rect,
                    [(0i16, 0usize), (1, 1), (2, 2), (-1, 3)]
                        .into_iter()
                        .map(|(id, c)| (id, channel(&px, w, c, big)))
                        .collect(),
                )
            }
        }
        None => ([0; 4], Vec::new()),
    };
    let [left, top, right, bottom] = rect;
    for v in [top, left, bottom, right] {
        put32(records, v);
    }
    put16(records, u16::try_from(data.len()).unwrap_or(0));
    for (id, bytes) in &data {
        put16(records, *id as u16);
        section_len(records, bytes.len(), big);
    }
    records.extend_from_slice(b"8BIM");
    records.extend_from_slice(if divider == Some(3) { b"norm" } else { blend_key(blend) });
    records.push((opacity.clamp(0.0, 1.0) * 255.0).round() as u8);
    records.push(u8::from(clipped));
    let mut flags = 8u8;
    if locks & PSD_LOCK_ALPHA != 0 {
        flags |= 1;
    }
    if !visible {
        flags |= 2;
    }
    if divider.is_some() {
        flags |= 16;
    }
    records.push(flags);
    records.push(0);
    let mut extra = Vec::new();
    put32(&mut extra, 0);
    put32(&mut extra, len32((data.len() + 1) * 8));
    for _ in 0..=data.len() {
        extra.extend_from_slice(&[0, 0, 255, 255, 0, 0, 255, 255]);
    }
    let bytes = name.as_bytes();
    let short = bytes.get(..bytes.len().min(255)).unwrap_or_default();
    extra.push(short.len() as u8);
    extra.extend_from_slice(short);
    while extra.len() % 4 != 0 {
        extra.push(0);
    }
    let mut luni = Vec::new();
    unicode(&mut luni, name);
    tagged(&mut extra, b"luni", &luni);
    if locks != 0 {
        tagged(&mut extra, b"lspf", &locks.to_be_bytes());
    }
    if let Some((key, data)) = adjust.and_then(adjustment_block) {
        tagged(&mut extra, key, &data);
    }
    if let Some(kind) = divider {
        let mut d = kind.to_be_bytes().to_vec();
        d.extend_from_slice(b"8BIM");
        d.extend_from_slice(if kind == 3 { b"norm" } else { blend_key(blend) });
        tagged(&mut extra, b"lsct", &d);
    }
    put32(records, len32(extra.len()));
    records.extend_from_slice(&extra);
    for (_, bytes) in data {
        channels.extend_from_slice(&bytes);
    }
}

/// The layers bottom first as a PSD writes them: a folder as its end marker, its layers, then its
/// start.
fn psd_layers(
    doc: &Document,
    list: &[Layer],
    records: &mut Vec<u8>,
    channels: &mut Vec<u8>,
    count: &mut u16,
    big: bool,
) {
    for l in list {
        if l.draft || l.selection {
            continue;
        }
        if l.is_folder() {
            psd_record(records, channels, "</Layer group>", None, l.blend, 1.0, false, true, 0, Some(3), None, big);
            *count += 1;
            psd_layers(doc, &l.children, records, channels, count, big);
            psd_record(
                records,
                channels,
                &l.name,
                None,
                l.blend,
                l.opacity,
                l.clip,
                l.visible,
                psd_locks(l),
                Some(if l.open { 1 } else { 2 }),
                None,
                big,
            );
        } else if let Some(c) = l.correction.as_ref().filter(|c| adjustment_block(c).is_some()) {
            // a correction the format has: an adjustment layer, no pixels
            psd_record(
                records,
                channels,
                &l.name,
                None,
                l.blend,
                l.opacity,
                l.clip,
                l.visible,
                psd_locks(l),
                None,
                Some(c),
                big,
            );
        } else {
            let pic = layer_picture(doc, l);
            psd_record(
                records,
                channels,
                &l.name,
                Some(&pic),
                l.blend,
                // a tone that took the opacity in goes on whole
                if l.tone.is_some_and(|t| t.reflect_opacity) { 1.0 } else { l.opacity },
                l.clip,
                l.visible,
                psd_locks(l),
                None,
                None,
                big,
            );
        }
        *count += 1;
    }
}

/// The document as a layered PSD (RGB, 8 bits, the flattened picture last).
pub fn psd_bytes(doc: &Document) -> Vec<u8> {
    photoshop_bytes(doc, false)
}

/// The document as a layered PSB, the big document form (the same, its lengths longer).
pub fn psb_bytes(doc: &Document) -> Vec<u8> {
    photoshop_bytes(doc, true)
}

fn photoshop_bytes(doc: &Document, big: bool) -> Vec<u8> {
    let (w, h) = (doc.width, doc.height);
    let mut out = Vec::new();
    out.extend_from_slice(b"8BPS");
    put16(&mut out, if big { 2 } else { 1 });
    out.extend_from_slice(&[0; 6]);
    put16(&mut out, 4);
    put32(&mut out, h);
    put32(&mut out, w);
    put16(&mut out, 8);
    put16(&mut out, 3);
    put32(&mut out, 0);
    // the resolution
    let mut res = Vec::new();
    for _ in 0..2 {
        put32(&mut res, doc.dpi << 16);
        put16(&mut res, 1);
        put16(&mut res, 1);
    }
    let mut resources = Vec::new();
    resources.extend_from_slice(b"8BIM");
    put16(&mut resources, 1005);
    put16(&mut resources, 0);
    put32(&mut resources, len32(res.len()));
    resources.extend_from_slice(&res);
    put32(&mut out, len32(resources.len()));
    out.extend_from_slice(&resources);
    // the layers, with the paper as the bottom one when it shows
    let (mut records, mut channels, mut count) = (Vec::new(), Vec::new(), 0u16);
    if doc.paper.shows() {
        let mut paper = Document::new(w, h, doc.dpi).blank_layer(0, "Paper".into(), LayerKind::Fill);
        paper.fill = doc.paper.colour;
        let pic = layer_picture(doc, &paper);
        psd_record(
            &mut records,
            &mut channels,
            "Paper",
            Some(&pic),
            LayerBlend::Mode(BlendMode::Normal),
            1.0,
            false,
            true,
            0,
            None,
            None,
            big,
        );
        count += 1;
    }
    psd_layers(doc, &doc.layers, &mut records, &mut channels, &mut count, big);
    let mut info = Vec::new();
    put16(&mut info, count);
    info.extend_from_slice(&records);
    info.extend_from_slice(&channels);
    if info.len() % 2 == 1 {
        info.push(0);
    }
    let mut section = Vec::new();
    section_len(&mut section, info.len(), big);
    section.extend_from_slice(&info);
    put32(&mut section, 0);
    section_len(&mut out, section.len(), big);
    out.extend_from_slice(&section);
    // the flattened picture: four channels, packed
    let flat = straight(&flattened(doc));
    put16(&mut out, 1);
    let wu = w.max(1) as usize;
    let planes: Vec<Vec<Vec<u8>>> = (0..4)
        .map(|c| {
            let plane: Vec<u8> = flat.as_chunks::<4>().0.iter().map(|p| p.get(c).copied().unwrap_or(0)).collect();
            plane.chunks(wu).map(packbits).collect()
        })
        .collect();
    for p in &planes {
        for r in p {
            row_size(&mut out, r.len(), big);
        }
    }
    for p in &planes {
        for r in p {
            out.extend_from_slice(r);
        }
    }
    out
}

/// A text's circle as kept.
fn circle_json(c: craftstudiopaint_engine::text::TextCircle) -> Value {
    json!({ "radius": c.radius, "clockwise": c.clockwise, "start": c.start, "end": c.end, "even": c.even })
}

/// A text's circle as kept (see [`circle_json`]).
fn circle_from(c: &Value) -> craftstudiopaint_engine::text::TextCircle {
    craftstudiopaint_engine::text::TextCircle {
        radius: f(c, "radius", craftstudiopaint_engine::text::CIRCLE_RADIUS),
        clockwise: b(c, "clockwise", true),
        start: f(c, "start", 0.0),
        end: f(c, "end", 0.0),
        even: b(c, "even", false),
    }
}

/// A text as kept (see [`text_json`]).
fn text_from(t: &Value) -> TextBox {
    let mut tb = TextBox {
        text: t.get("text").and_then(Value::as_str).unwrap_or("").chars().take(100_000).collect(),
        x: f(t, "x", 0.0),
        y: f(t, "y", 0.0),
        size: f(t, "size", craftstudiopaint_engine::text::DEFAULT_SIZE),
        colour: colour(t.get("colour"), Rgba::BLACK),
        // a face this system lacks is drawn in the built-in one, its name kept
        font: t.get("font").and_then(Value::as_str).unwrap_or("").chars().take(256).collect(),
        align: craftstudiopaint_engine::text::TextAlign::from_code(
            t.get("align").and_then(Value::as_u64).unwrap_or(0).min(2) as u8,
        ),
        vertical: b(t, "vertical", false),
        line_space: f(t, "lineSpace", craftstudiopaint_engine::text::DEFAULT_LINE_SPACE),
        bold: b(t, "bold", false),
        italic: b(t, "italic", false),
        underline: b(t, "underline", false),
        strike: b(t, "strike", false),
        styles: Vec::new(),
        faces: t
            .get("faces")
            .and_then(Value::as_array)
            .map(|a| a.iter().take(1000).map(|v| v.as_str().unwrap_or("").chars().take(256).collect()).collect())
            .unwrap_or_default(),
        frame: t.get("frame").and_then(Value::as_array).and_then(|a| {
            let n = |i: usize| a.get(i).and_then(Value::as_f64).map(|v| v as f32).filter(|v| v.is_finite() && *v > 0.0);
            Some((n(0)?, n(1)?))
        }),
        angle: f(t, "angle", 0.0),
        justify: t.get("justify").and_then(Value::as_u64).map(|j| j.min(3) as u8),
        circle: t.get("circle").filter(|c| c.is_object()).map(circle_from),
        circle_kept: t.get("circleKept").filter(|c| c.is_object()).map(circle_from),
        readings: Vec::new(),
    };
    tb.readings = readings_from(t.get("readings"), tb.text.chars().count());
    // each character's look: its styles' bits, its size, colour and face (the text's own
    // where a file has none)
    {
        let base = tb.base_style();
        let list = |key: &str| t.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
        let (bits, sizes, colours, fonts) = (list("styles"), list("charSizes"), list("charColours"), list("charFonts"));
        let faces = tb.faces.len();
        tb.styles = bits
            .iter()
            .take(100_000)
            .enumerate()
            .map(|(i, v)| {
                let mut s = craftstudiopaint_engine::text::CharStyle::from_bits(v.as_u64().unwrap_or(0) as u8, base);
                if let Some(z) = sizes.get(i).and_then(Value::as_f64).filter(|z| z.is_finite() && *z > 0.0) {
                    s.size = z as f32;
                }
                s.colour = colour(colours.get(i), base.colour);
                s.font = fonts.get(i).and_then(Value::as_u64).filter(|k| *k as usize <= faces).map_or(0, |k| k as u16);
                s
            })
            .collect();
        // styles that don't fit the text are dropped (each character then in the text's own)
        if !tb.styles.is_empty() && tb.styles.len() != tb.text.chars().count() {
            tb.styles.clear();
        }
    }
    tb
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{Editor, PenState, Viewport};
    use craftstudiopaint_engine::geom::Vec2;

    fn painted() -> Editor {
        let mut e = Editor::new(Document::new(160, 120, 144));
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        let line = |e: &mut Editor, y: f32| {
            e.stroke_begin(Vec2::new(100.0, y), PenState::new(1.0, 0.0));
            for k in 1..=20 {
                e.stroke_to(Vec2::new(100.0 + k as f32 * 10.0, y), PenState::new(1.0, k as f64 * 0.01));
            }
            e.stroke_end();
        };
        e.set_colour(Rgba::new(0.8, 0.2, 0.1, 1.0));
        line(&mut e, 120.0);
        e.add_folder();
        e.add_vector_layer();
        line(&mut e, 160.0);
        e.add_layer();
        e.add_mask();
        e.toggle_layer_colour();
        e.add_gradient_layer();
        e.add_text_layer("Hi");
        e
    }

    #[test]
    fn special_rulers_and_guides_read_back_as_saved() {
        use craftstudiopaint_engine::geom::Vec2;
        let e = painted();
        let rulers = vec![
            Ruler::Parallel { a: Vec2::new(1.0, 2.0), b: Vec2::new(30.0, 4.0) },
            Ruler::ParallelCurve {
                points: vec![Vec2::new(0.0, 0.0), Vec2::new(10.0, 5.0), Vec2::new(20.0, 0.0)],
                curve: 0,
            },
            Ruler::Radial { centre: Vec2::new(50.0, 60.0) },
            Ruler::RadialCurve {
                centre: Vec2::new(5.0, 5.0),
                points: vec![Vec2::new(9.0, 5.0), Vec2::new(20.0, 9.0)],
                curve: 2,
            },
            Ruler::Concentric { centre: Vec2::new(40.0, 30.0), radii: Vec2::new(12.0, 6.0), angle: 0.5 },
            Ruler::Guide { at: Vec2::new(0.0, 33.0), across: true },
            Ruler::Guide { at: Vec2::new(44.0, 0.0), across: false },
            Ruler::perspective(2, 400, 300)
                .with_point_flags(0, |f| {
                    f.snap = false;
                    f.fixed = true;
                })
                .with_point_flags(1, |f| f.infinite = Some(0.25))
                .with_extra_ways(true, false),
        ];
        let id = e.layer();
        let mut doc = e.document().clone();
        doc.layer_mut(id).unwrap().rulers = rulers.clone();
        let (doc, _) = read_project(&project_bytes(&doc, id)).expect("read");
        assert_eq!(doc.layer(id).unwrap().rulers, rulers);
    }

    #[test]
    fn tools9_a_fixed_eye_level_reads_back_as_saved() {
        let e = painted();
        let id = e.layer();
        for on in [true, false] {
            let r = Ruler::perspective(2, 400, 300).with_level_fixed(on);
            let mut doc = e.document().clone();
            doc.layer_mut(id).unwrap().rulers = vec![r.clone()];
            let (doc, _) = read_project(&project_bytes(&doc, id)).expect("read");
            assert_eq!(doc.layer(id).unwrap().rulers, vec![r]);
        }
    }

    #[test]
    fn tools10_extra_vanishing_points_read_back_with_the_rulers_type() {
        let e = painted();
        let id = e.layer();
        let r = Ruler::perspective(1, 400, 300)
            .with_extra_point(Vec2::new(30.0, 40.0), Vec2::new(150.0, 100.0))
            .with_extra_point(Vec2::new(380.0, 20.0), Vec2::new(150.0, 100.0))
            .with_point_flags(2, |f| f.snap = false);
        assert_eq!(r.perspective_type(), 1);
        let mut doc = e.document().clone();
        doc.layer_mut(id).unwrap().rulers = vec![r.clone()];
        let (doc, _) = read_project(&project_bytes(&doc, id)).expect("read");
        let back = doc.layer(id).unwrap().rulers.clone();
        assert_eq!(back, vec![r]);
        assert_eq!(back[0].perspective_type(), 1, "the extra points stay extra");
    }

    #[test]
    fn a_grey_canvas_keeps_its_basic_expression_colour_in_a_project() {
        let doc = Document::expressed(8, 8, 72, Expression::Grey);
        let (mut back, _) = read_project(&project_bytes(&doc, 0)).expect("read");
        assert_eq!(back.basic, Expression::Grey);
        let id = back.add_layer();
        assert_eq!(back.layer(id).map(|l| l.expression), Some(Expression::Grey), "a new layer after");
        let mut mono = Document::expressed(8, 8, 72, Expression::from_index(2));
        // a layer with White switched off keeps its switches and thresholds
        let off = Expression::Mono { threshold: 90, alpha: 40, black: true, white: false };
        let lid = mono.layers.first().map(|l| l.id).expect("a layer");
        mono.layer_mut(lid).expect("the layer").expression = off;
        let (back, _) = read_project(&project_bytes(&mono, 0)).expect("read");
        assert!(matches!(back.basic, Expression::Mono { black: true, white: true, .. }));
        assert_eq!(back.layer(lid).map(|l| l.expression), Some(off));
        let (back, _) = read_project(&project_bytes(&Document::new(8, 8, 72), 0)).expect("read");
        assert_eq!(back.basic, Expression::Colour);
    }

    #[test]
    fn a_locked_paper_stays_locked_in_a_project() {
        let mut doc = Document::new(8, 8, 72);
        doc.paper.locked = true;
        let (back, _) = read_project(&project_bytes(&doc, 0)).expect("read");
        assert!(back.paper.locked);
        doc.paper.locked = false;
        let (back, _) = read_project(&project_bytes(&doc, 0)).expect("read");
        assert!(!back.paper.locked);
    }

    #[test]
    fn a_projects_pictures_are_packed_as_one_at_a_time_did() {
        let mut e = painted();
        e.flush();
        let mut doc = e.document().clone();
        for (k, l) in doc.layers.iter_mut().enumerate() {
            let mut m = Mask::clear(doc.width, doc.height);
            m.hidden.set_pixel(k as u32 * 9, 40, [0, 0, 0, 200]);
            l.mask = Some(m);
        }
        let bytes = project_bytes(&doc, 0);
        // the pictures in the order the layers' descriptions were written, each packed alone
        fn walk<'a>(layers: &'a [Layer], out: &mut Vec<&'a Raster>) {
            for l in layers {
                if l.kind == LayerKind::Raster {
                    out.push(&l.pixels);
                }
                out.extend(l.mask.as_ref().map(|m| &m.hidden));
                out.extend(l.material.as_ref().map(|m| &m.picture));
                walk(&l.children, out);
            }
        }
        let mut pictures = Vec::new();
        walk(&doc.layers, &mut pictures);
        assert!(pictures.len() >= 4);
        let mut rd = Reader { b: &bytes, at: 12 };
        let n = rd.u32().expect("length") as usize;
        let head: Value = serde_json::from_slice(rd.bytes(n).expect("contents")).expect("json");
        for r in pictures {
            let n = rd.u32().expect("a picture") as usize;
            assert_eq!(rd.bytes(n).expect("its bytes"), tiles_blob(r).as_slice());
        }
        // then those of the lines' brushes
        for _ in head["brushPictures"].as_array().expect("a list") {
            let n = rd.u32().expect("a brush's picture") as usize;
            rd.bytes(n).expect("its bytes");
        }
        assert_eq!(rd.u32(), None);
    }

    #[test]
    fn a_projects_pictures_are_unpacked_as_one_at_a_time_did() {
        use craftstudiopaint_engine::image_layer::ImageMaterial;
        let (w, h) = (300, 200);
        let shell = Document::new(w, h, 72);
        let layer = |id: u64, kind: LayerKind, dots: u32| {
            let mut l = shell.blank_layer(id, format!("L{id}"), kind);
            for k in 0..dots {
                l.pixels.set_pixel((k * 37 + id as u32 * 11) % w, (k * 23 + id as u32 * 5) % h, [9, 30, 0, 200]);
            }
            l
        };
        let mut first = layer(1, LayerKind::Raster, 40);
        let mut m = Mask::clear(w, h);
        m.hidden.set_pixel(250, 150, [0, 0, 0, 90]);
        first.mask = Some(m);
        let mut folder = layer(2, LayerKind::Folder, 0);
        let mut inner = layer(4, LayerKind::Raster, 25);
        inner.mask = Some(Mask::clear(w, h));
        folder.children = vec![layer(3, LayerKind::Raster, 30), inner];
        let mut image = layer(5, LayerKind::Image, 0);
        let mut picture = Raster::new(90, 500);
        picture.set_pixel(80, 470, [1, 2, 3, 255]);
        image.material = Some(ImageMaterial::new(picture, 0.0, 0.0));
        let layers = vec![first, folder, image, layer(6, LayerKind::Raster, 0)];
        let bytes = project_bytes(&Document::from_parts(w, h, 72, Paper::WHITE, layers), 1);
        // the same file with a picture named twice and one it hasn't
        let mut rd = Reader { b: &bytes, at: 12 };
        let n = rd.u32().expect("length") as usize;
        let mut head: Value = serde_json::from_slice(rd.bytes(n).expect("contents")).expect("json");
        head["layers"][3]["pixels"] = head["layers"][0]["pixels"].clone();
        head["layers"][0]["mask"]["blob"] = json!(999);
        let text = head.to_string();
        let mut crafted = bytes[..8].to_vec();
        put32(&mut crafted, VERSION);
        put32(&mut crafted, len32(text.len()));
        crafted.extend_from_slice(text.as_bytes());
        crafted.extend_from_slice(&bytes[rd.at..]);

        fn same(a: &Raster, b: &Raster) -> bool {
            let (cols, rows) = a.grid();
            (a.width(), a.height()) == (b.width(), b.height())
                && (0..rows)
                    .all(|ty| (0..cols).all(|tx| a.tile(tx, ty).map(|t| &t.px) == b.tile(tx, ty).map(|t| &t.px)))
        }
        // each picture a layer names, unpacked alone at its size, as before
        fn check(v: &Value, layers: &[Layer], blobs: &[&[u8]], size: (u32, u32), seen: &mut usize) {
            let blob = |i: &Value| i.as_u64().and_then(|i| blobs.get(i as usize)).copied();
            let v = v.as_array().expect("layers");
            assert_eq!(v.len(), layers.len());
            for (v, l) in v.iter().zip(layers) {
                if l.kind == LayerKind::Raster {
                    assert!(
                        same(&l.pixels, &raster_from(blob(&v["pixels"]), size.0, size.1, &Room::any()).0),
                        "layer {}",
                        l.id
                    );
                    *seen += 1;
                }
                if let Some(m) = &l.mask {
                    assert!(
                        same(&m.hidden, &raster_from(blob(&v["mask"]["blob"]), size.0, size.1, &Room::any()).0),
                        "mask {}",
                        l.id
                    );
                    *seen += 1;
                }
                if let Some(m) = &l.material {
                    let (mw, mh) = (m.picture.width(), m.picture.height());
                    assert_eq!((mw, mh), (90, 500));
                    assert!(same(&m.picture, &raster_from(blob(&v["material"]["blob"]), mw, mh, &Room::any()).0));
                    *seen += 1;
                }
                check(&v["children"], &l.children, blobs, size, seen);
            }
        }
        for file in [&bytes, &crafted] {
            let (doc, _) = read_project(file).expect("read");
            let mut rd = Reader { b: file, at: 12 };
            let n = rd.u32().expect("length") as usize;
            let head: Value = serde_json::from_slice(rd.bytes(n).expect("contents")).expect("json");
            let mut blobs = Vec::new();
            while let Some(b) = rd.u32().and_then(|n| rd.bytes(n as usize)) {
                blobs.push(b);
            }
            let mut seen = 0;
            check(&head["layers"], &doc.layers, &blobs, (w, h), &mut seen);
            assert_eq!(seen, 7);
        }
        // the crafted file's twice-named picture is whole both times, its missing one blank
        let (doc, _) = read_project(&crafted).expect("read");
        let (one, six) = (doc.layer(1).expect("1"), doc.layer(6).expect("6"));
        assert!(same(&one.pixels, &six.pixels));
        assert!(one.pixels.tile(0, 0).is_some());
        assert!(one.mask.as_ref().is_some_and(|m| same(&m.hidden, &Raster::new(w, h))));
    }

    #[test]
    fn a_project_reads_back_as_it_was_saved() {
        let mut e = painted();
        e.flush();
        let bytes = project_bytes(e.document(), e.layer());
        let (doc, chosen) = read_project(&bytes).expect("read");
        assert_eq!(chosen, e.layer());
        let (a, b) = (e.document(), &doc);
        assert_eq!((b.width, b.height, b.dpi, b.paper), (a.width, a.height, a.dpi, a.paper));
        let (la, lb) = (a.all(), b.all());
        assert_eq!(la.len(), lb.len());
        for (x, y) in la.iter().zip(&lb) {
            assert_eq!(
                (x.id, &x.name, x.kind, x.blend, x.opacity, x.visible),
                (y.id, &y.name, y.kind, y.blend, y.opacity, y.visible)
            );
            assert_eq!(
                (x.clip, x.locked, x.lock_alpha, x.draft, x.reference, x.colour),
                (y.clip, y.locked, y.lock_alpha, y.draft, y.reference, y.colour)
            );
            assert_eq!(x.mask.is_some(), y.mask.is_some());
            // every raster and text picture the same (vector lines are drawn again from their paths)
            if x.kind == LayerKind::Vector {
                assert_eq!(x.pixels.painted_bounds().is_empty(), y.pixels.painted_bounds().is_empty());
            } else {
                assert!(x.pixels == y.pixels, "{} pixels differ", x.name);
            }
            assert_eq!(x.strokes.len(), y.strokes.len());
            assert_eq!(x.gradient, y.gradient);
            assert_eq!(x.text, y.text);
        }
        // the strokes keep their sub tool
        let v = lb.iter().find(|l| l.kind == LayerKind::Vector).expect("vector layer");
        let w = la.iter().find(|l| l.kind == LayerKind::Vector).expect("vector layer");
        assert_eq!(v.strokes[0].settings, w.strokes[0].settings);
        // and their curve kind; a line kept without one (older files) is a pen's
        assert_eq!(v.strokes[0].curve, w.strokes[0].curve);
        let mut spline = (*w.strokes[0]).clone();
        spline.curve = CurveKind::Spline;
        let json = stroke_json(&ToolSet::defaults(), &spline, &mut Brushes::default());
        assert_eq!(json.get("curve").and_then(Value::as_u64), Some(0x80));
        let set = ToolSet::defaults();
        assert_eq!(stroke_from(&set, &json, &[], &Raster::new(1, 1)).map(|s| s.curve), Some(CurveKind::Spline));
        let mut old = json.clone();
        if let Some(o) = old.as_object_mut() {
            o.remove("curve");
        }
        assert_eq!(stroke_from(&set, &old, &[], &Raster::new(1, 1)).map(|s| s.curve), Some(CurveKind::Quadratic));
        // a new layer after reading gets a fresh id
        let mut d = doc;
        let id = d.add_layer();
        assert!(la.iter().all(|l| l.id != id));
    }

    #[test]
    fn a_curved_balloon_reads_back_as_saved() {
        for b in crate::clip::curved_balloons() {
            let back = balloon_from(&balloon_json(&b)).expect("a balloon");
            assert_eq!(back.shape, b.shape);
        }
    }

    #[test]
    fn a_text_round_a_circle_or_in_a_box_down_the_page_reads_back_as_saved() {
        use craftstudiopaint_engine::text::TextCircle;
        let mut t = TextBox::new("round", 50.0, 60.0, 30.0, Rgba::BLACK);
        t.circle = Some(TextCircle { radius: 80.0, clockwise: false, start: 10.0, end: 200.0, even: true });
        // the circle it was last on, kept while it runs across
        t.circle_kept = Some(TextCircle { radius: 30.0, clockwise: true, start: 270.0, end: 240.0, even: false });
        assert_eq!(text_from(&text_json(&t)), t);
        let mut d = TextBox::new("down", 5.0, 6.0, 30.0, Rgba::BLACK);
        d.vertical = true;
        d.frame = Some((100.0, 200.0));
        assert_eq!(text_from(&text_json(&d)), d);
        // an older file's text has no circle
        let mut old = text_json(&t);
        if let Some(o) = old.as_object_mut() {
            o.remove("circle");
        }
        assert_eq!(text_from(&old).circle, None);
    }

    #[test]
    fn a_texts_readings_read_back_as_saved_and_a_files_odd_ones_are_left_out() {
        use craftstudiopaint_engine::text::Reading;
        let mut t = TextBox::new("Hello world", 5.0, 6.0, 30.0, Rgba::BLACK);
        let like = Reading {
            size: 70.0,
            align: 2,
            spacing: 3,
            space: 1.5,
            adjust: -2.25,
            distance: 4.0,
            ..Reading::new(0, 0, "")
        };
        assert!(t.set_reading(6, 11, "wd", &like));
        assert!(t.set_reading(0, 5, "hi", &Reading::new(0, 0, "")));
        assert_eq!(text_from(&text_json(&t)), t);
        // one overlapping the one before it, or past the text's end: left out
        let mut v = text_json(&t);
        v["readings"][1]["start"] = json!(3);
        assert_eq!(text_from(&v).readings.len(), 1);
        v["readings"][1]["start"] = json!(9);
        assert_eq!(text_from(&v).readings.len(), 1);
        // an older file's text has none
        if let Some(o) = v.as_object_mut() {
            o.remove("readings");
        }
        assert!(text_from(&v).readings.is_empty());
    }

    #[test]
    fn a_project_keeps_its_palette_colours() {
        let mut e = painted();
        let id = e.layer();
        assert!(e.set_palette_colour(Some(0x96FF96)));
        assert!(e.toggle_palette_display(true));
        let bytes = project_bytes(e.document(), e.layer());
        let (doc, _) = read_project(&bytes).expect("read");
        let l = doc.layer(id).expect("the layer");
        assert_eq!((l.palette, l.palette_in_folder, l.palette_on_canvas), (Some(0x96FF96), false, true));
    }

    #[test]
    fn a_gradient_maps_own_mixing_rate_curves_are_kept() {
        use craftstudiopaint_engine::curve::Curve;
        use craftstudiopaint_engine::gradmap::GradientMap;
        let mut m = GradientMap::new(vec![(0.0, [0, 0, 0]), (0.5, [255, 0, 0]), (1.0, [255; 3])]);
        m.curves[1] = Some(Curve::new(&[(0.0, 0.0), (0.3, 0.9), (1.0, 1.0)]));
        let back = correction_from(&correction_json(&Correction::GradientMap(m.clone())));
        assert_eq!(back, Some(Correction::GradientMap(m)));
        // an older file's stops (no curves): every stop on the standard S
        let old = json!({ "kind": "gradient_map", "stops": [[0.0, 0, 0, 0], [1.0, 255, 255, 255]], "mix": 0 });
        let Some(Correction::GradientMap(m)) = correction_from(&old) else { panic!("not a gradient map") };
        assert_eq!(m.curves, [None, None]);
    }

    #[test]
    fn a_saved_tone_curve_reads_back_at_most_32_points() {
        let pts: Vec<[f32; 2]> = (0..40).map(|k| [k as f32 * 6.0, 100.0]).collect();
        let v = json!({ "kind": "curve", "curves": [pts] });
        let Some(Correction::ToneCurve(cs)) = correction_from(&v) else { panic!("not a tone curve") };
        assert_eq!(cs[0].points.len(), 32);
        assert_eq!(cs[0].points.last(), Some(&(186.0, 100.0)));
    }

    #[test]
    fn damaged_files_are_refused_never_a_crash() {
        let e = painted();
        let bytes = project_bytes(e.document(), e.layer());
        assert_eq!(read_project(b"hello"), Err(FileError::NotOurs));
        let mut newer = bytes.clone();
        newer[11] = 9;
        assert_eq!(read_project(&newer), Err(FileError::Newer(9)));
        // cut anywhere: an error or a document, never a panic
        for cut in [9, 12, 20, 100, bytes.len() / 2, bytes.len() - 3] {
            let _ = read_project(&bytes[..cut]);
        }
        // garbage in the pictures: read leniently
        let mut bad = bytes.clone();
        let n = bad.len();
        for b in &mut bad[n - 200..] {
            *b ^= 0x5A;
        }
        assert!(read_project(&bad).is_ok());
    }

    #[test]
    fn jpeg_bmp_tiff_and_targa_exports_hold_the_picture() {
        let mut e = painted();
        e.flush();
        let doc = e.document();
        let (w, h) = doc.size();
        let jpg = jpeg_bytes(doc).expect("jpeg");
        assert_eq!(&jpg[..2], &[0xFF, 0xD8]);
        assert_eq!(&jpg[jpg.len() - 2..], &[0xFF, 0xD9]);
        // a JPEG opens again as a picture: its size, its resolution, no paper, one layer
        let (back, id) = crate::imports::read_jpeg("Shot.jpg", &jpg).expect("opens");
        assert_eq!((back.size(), back.dpi, back.paper.present), ((w, h), doc.dpi, false));
        assert_eq!(back.layer(id).map(|l| l.name.as_str()), Some("Shot"));
        assert_eq!(crate::imports::format_of(&jpg), Some(crate::imports::Format::Jpeg));
        let bmp = bmp_bytes(doc);
        assert_eq!(&bmp[..2], b"BM");
        let row = (w as usize * 3).div_ceil(4) * 4;
        assert_eq!(bmp.len(), 54 + row * h as usize);
        assert_eq!(u32::from_le_bytes([bmp[18], bmp[19], bmp[20], bmp[21]]), w);
        let tga = tga_bytes(doc);
        assert_eq!((tga[2], tga[16], tga.len()), (2, 32, 18 + w as usize * h as usize * 4));
        let tif = tiff_bytes(doc);
        assert_eq!(&tif[..4], b"II*\0");
        let dir = u32::from_le_bytes([tif[4], tif[5], tif[6], tif[7]]) as usize;
        assert_eq!(u16::from_le_bytes([tif[dir], tif[dir + 1]]), 14);
        // the pixels sit right after the header, the first one the canvas's top left
        let p = flattened(doc).pixel(0, 0);
        assert_eq!(tif[8 + 3], p[3]);
        // the bottom row first, blue green red
        let (_, _, rgb) = rgb_on_white(doc);
        let k = (h as usize - 1) * w as usize * 3;
        assert_eq!(&bmp[54..57], &[rgb[k + 2], rgb[k + 1], rgb[k]]);
    }

    #[test]
    fn png_and_psd_exports_hold_the_picture() {
        let mut e = painted();
        e.flush();
        let png = png_bytes(e.document()).expect("png");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let dec = png::Decoder::new(std::io::Cursor::new(png.clone()));
        let mut r = dec.read_info().expect("decode");
        let mut buf = vec![0; r.output_buffer_size().expect("size")];
        let info = r.next_frame(&mut buf).expect("frame");
        assert_eq!((info.width, info.height), (160, 120));
        // the paper shows white where nothing is painted (the gradient covers all, so check alpha)
        assert!(buf.chunks(4).all(|p| p[3] == 255));
        let psd = psd_bytes(e.document());
        assert_eq!(&psd[..4], b"8BPS");
        // channels 4, height, width
        assert_eq!(&psd[12..14], &[0, 4]);
        assert_eq!(u32::from_be_bytes([psd[14], psd[15], psd[16], psd[17]]), 120);
        assert_eq!(u32::from_be_bytes([psd[18], psd[19], psd[20], psd[21]]), 160);
        // layer names are there, the folder's start and end among them
        let has = |s: &[u8]| psd.windows(s.len()).any(|w| w == s);
        assert!(has(b"Layer 1") && has(b"</Layer group>") && has(b"Folder 1") && has(b"Paper"));
        assert_eq!(packbits(&[7, 7, 7, 7, 1, 2]), vec![253, 7, 1, 1, 2]);
    }

    #[test]
    fn selection_layers_are_left_out_of_pictures_and_psd_files() {
        // a selection layer is kept in .clip files alone (the manual) and its output attribute marks
        // it as not output (read): pictures and PSD files leave it out
        let mut d = Document::new(40, 30, 72);
        let id = d.add_layer();
        if let Some(l) = d.layer_mut(id) {
            l.name = "Selection 1".into();
            l.selection = true;
            l.colour.on = true;
            l.colour.main = crate::editor::SELECTION_LAYER_COLOUR;
            l.pixels.set_pixel(5, 5, [0, 0, 0, 255]);
        }
        let bare = flattened(&Document::new(40, 30, 72)).pixel(5, 5);
        assert_eq!(flattened(&d).pixel(5, 5), bare);
        let out = export_document(&d, &ExportOptions::default());
        assert!(out.layers.iter().filter(|l| l.selection).all(|l| !l.visible));
        let psd = psd_bytes(&d);
        assert!(!psd.windows(11).any(|w| w == b"Selection 1"));
        d.layer_mut(id).unwrap().selection = false;
        assert_ne!(flattened(&d).pixel(5, 5), bare);
        assert!(psd_bytes(&d).windows(11).any(|w| w == b"Selection 1"));
    }

    #[test]
    fn duotone_toning_screens_greys_into_dots_black_and_white_staying() {
        // a 72 dpi strip: white, a mid grey, black, a light grey, each 48 px across
        let mut picture = Raster::new(192, 48);
        for (band, v) in [255u8, 128, 0, 200].into_iter().enumerate() {
            for y in 0..48 {
                for x in 0..48 {
                    picture.set_pixel(band as u32 * 48 + x, y, [v, v, v, 255]);
                }
            }
        }
        let doc = picture_document(picture, 72);
        let toned =
            export_picture(&doc, &ExportOptions { colour: ExpressionColour::Toning, ..ExportOptions::default() });
        let black_share = |band: u32| {
            let mut n = 0;
            for y in 0..48 {
                for x in 0..48 {
                    let p = toned.pixel(band * 48 + x, y);
                    assert!(p == [0, 0, 0, 255] || p == [255, 255, 255, 255], "{p:?}");
                    n += usize::from(p[0] == 0);
                }
            }
            n as f32 / (48.0 * 48.0)
        };
        let shares = [0, 1, 2, 3].map(black_share);
        // white and black kept; the greys in dots about as dark as they are
        assert_eq!((shares[0], shares[2]), (0.0, 1.0));
        assert!((shares[1] - 0.5).abs() < 0.12 && (shares[3] - 0.22).abs() < 0.1, "{shares:?}");
        // where the threshold makes the mid grey all one colour
        let cut =
            export_picture(&doc, &ExportOptions { colour: ExpressionColour::Threshold, ..ExportOptions::default() });
        assert!((0..48).all(|x| cut.pixel(48 + x, 10) == cut.pixel(48, 10)));
    }

    #[test]
    fn a_webp_is_lossless_with_its_profile_or_smaller_and_lossy_when_its_size_comes_first() {
        use crate::ui::FileKind;
        let mut e = painted();
        e.flush();
        let doc = e.document().clone();
        let chunks = |b: &[u8]| {
            let mut out = Vec::new();
            let mut at = 12;
            while at + 8 <= b.len() {
                let len = u32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap()) as usize;
                out.push(String::from_utf8_lossy(&b[at..at + 4]).into_owned());
                at += 8 + len + len % 2;
            }
            out
        };
        // as measured: the quality first, the sRGB profile in an extended container, lossless
        let o = ExportOptions::default();
        assert_eq!((o.small_webp, o.webp_quality), (false, 100));
        let best = export_bytes(&doc, FileKind::Webp, &o).unwrap();
        assert_eq!(chunks(&best), ["VP8X", "ICCP", "VP8L"]);
        let plain = export_bytes(&doc, FileKind::Webp, &ExportOptions { icc: false, ..o.clone() }).unwrap();
        assert_eq!(chunks(&plain), ["VP8L"]);
        // the size first: a lossy frame at the quality set, smaller as the quality falls
        let small = |q: u8| {
            export_bytes(&doc, FileKind::Webp, &ExportOptions { small_webp: true, webp_quality: q, ..o.clone() })
        };
        let (at100, at75, at20) = (small(100).unwrap(), small(75).unwrap(), small(20).unwrap());
        assert_eq!(chunks(&at75), ["VP8X", "ICCP", "VP8 "]);
        assert!(at100.len() > at75.len() && at75.len() > at20.len(), "{} {} {}", at100.len(), at75.len(), at20.len());
        let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(&at75)).unwrap();
        assert_eq!(d.dimensions(), (doc.width, doc.height));
        assert!(d.is_lossy());
    }

    #[test]
    fn exports_follow_their_settings() {
        use crate::ui::FileKind;
        let mut e = painted();
        e.flush();
        let doc = e.document().clone();
        let o = ExportOptions::default();
        // every picture format comes out, each with its own signature
        let sig = |kind: FileKind, o: &ExportOptions| export_bytes(&doc, kind, o).unwrap();
        assert!(sig(FileKind::Png, &o).starts_with(b"\x89PNG"));
        assert!(sig(FileKind::Jpeg, &o).starts_with(&[0xFF, 0xD8]));
        assert!(sig(FileKind::Bmp, &o).starts_with(b"BM"));
        let webp = sig(FileKind::Webp, &o);
        // lossless, as measured
        assert!(webp.starts_with(b"RIFF") && &webp[8..12] == b"WEBP" && webp.windows(4).any(|w| w == b"VP8L"));
        let (psd, psb) = (sig(FileKind::Psd, &o), sig(FileKind::Psb, &o));
        assert_eq!((&psd[..4], psd[5]), (&b"8BPS"[..], 1));
        assert_eq!((&psb[..4], psb[5]), (&b"8BPS"[..], 2));
        assert!(psb.len() > psd.len());
        assert!(export_bytes(&doc, FileKind::Project, &o).is_err());
        // half the size
        let half = ExportOptions { size: OutputSize::Scale(50.0), ..o.clone() };
        let png = sig(FileKind::Png, &half);
        let info = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap().info().clone();
        assert_eq!((info.width, info.height), (80, 60));
        assert_eq!(half.out_size(160, 120, 144), (80, 60));
        assert_eq!(ExportOptions { size: OutputSize::Dpi(72), ..o.clone() }.out_size(160, 120, 144), (80, 60));
        assert_eq!(ExportOptions { size: OutputSize::Pixels(33, 44), ..o.clone() }.out_size(160, 120, 144), (33, 44));
        // grey: every pixel's channels alike; duotone: black or white
        let grey = export_picture(&doc, &ExportOptions { colour: ExpressionColour::Gray, ..o.clone() });
        assert!((0..grey.width()).step_by(7).all(|x| {
            let [r, g, b, _] = grey.pixel(x, 60);
            r == g && g == b
        }));
        let duo = export_picture(&doc, &ExportOptions { colour: ExpressionColour::Threshold, ..o.clone() });
        assert!((0..duo.width()).all(|x| {
            let [r, _, _, a] = duo.pixel(x, 60);
            r == 0 || r == a
        }));
        // grey by the stored luma weights, rounded: (0, 0, 232) is 26.56 bright, so 27 (the
        // rounder 0.114 blue gave 26.45 and 26)
        let mut blue = Document::new(4, 4, 72);
        blue.paper.present = false;
        let id = blue.add_layer();
        if let Some(l) = blue.layer_mut(id) {
            l.pixels.set_pixel(1, 1, [0, 0, 232, 255]);
        }
        let g = export_picture(&blue, &ExportOptions { colour: ExpressionColour::Gray, ..o.clone() });
        assert_eq!(g.pixel(1, 1), [27, 27, 27, 255]);
        // without transparency nothing is clear
        let mut bare = Document::new(40, 30, 72);
        bare.paper.present = false;
        let clear = export_picture(&bare, &o);
        assert!((0..clear.width()).any(|x| clear.pixel(x, 5)[3] < 255));
        let solid = export_picture(&bare, &ExportOptions { transparency: false, ..o.clone() });
        assert!((0..solid.width()).all(|x| solid.pixel(x, 5)[3] == 255));
        // text left out when asked (the text layer hidden in the export's document)
        let without = export_document(&doc, &ExportOptions { text: false, ..o.clone() });
        let mut any_text = false;
        fn walk(list: &[Layer], f: &mut dyn FnMut(&Layer)) {
            for l in list {
                f(l);
                walk(&l.children, f);
            }
        }
        walk(&without.layers, &mut |l| any_text |= l.text.is_some() && l.visible);
        assert!(!any_text);
    }

    /// A file of a later version with a layer of a kind of its own, on top and in a folder: what this one
    /// reads opens, and the file counts as not whole, so that it isn't saved over without that layer.
    #[test]
    fn a_file_with_a_layer_of_a_kind_unknown_isnt_whole() {
        let mut d = Document::new(64, 64, 72);
        d.layers.push(d.blank_layer(50, "Folder".into(), LayerKind::Folder));
        let inside = d.blank_layer(51, "Inside".into(), LayerKind::Raster);
        d.layers.last_mut().unwrap().children.push(inside);
        let bytes = project_bytes(&d, 1);
        assert!(read_project_told(&bytes).unwrap().2);
        let raster = b"\"kind\":\"raster\"";
        let at: Vec<usize> = (0..bytes.len() - raster.len()).filter(|&i| bytes[i..].starts_with(raster)).collect();
        assert_eq!(at.len(), 2);
        for i in at {
            let mut newer = bytes.clone();
            newer[i..i + raster.len()].copy_from_slice(b"\"kind\":\"puppet\"");
            let (doc, _, whole) = read_project_told(&newer).unwrap();
            assert_eq!(doc.all().len(), d.all().len() - 1);
            assert!(!whole);
        }
    }

    /// The tiles laid as they are unpacked are those laid from the whole picture unpacked first, however it is cut
    /// short, damaged or out of order.
    #[test]
    fn a_picture_unpacked_piece_by_piece_is_the_one_unpacked_at_once() {
        let mut r = Raster::new(700, 300);
        for i in 0..9_000u32 {
            let (x, y) = ((i * 7_919 % 900) as i32 - 100, (i * 104_729 % 420) as i32 - 60);
            r.set_pixel_at(x, y, [(i % 251) as u8, (i * 31 % 253) as u8, (i % 7) as u8, 255]);
        }
        let blob = tiles_blob(&r);
        let same = |blob: &[u8], what: &str| {
            let (now, was) = (raster_from(Some(blob), 700, 300, &Room::any()), raster_from_long(Some(blob), 700, 300));
            assert_eq!(now.1, was.1, "{what}: whole");
            // (a pixel cut in two has no alpha yet: laid at once it kept its colour, now it is left out)
            for (x, y) in (-128..832).flat_map(|x| (-128..448).map(move |y| (x, y))) {
                let (now, was) = (now.0.pixel_at(x, y), was.0.pixel_at(x, y));
                assert!(now == was || (now, was[3]) == ([0; 4], 0), "{what}: {now:?}, {was:?} at {x} {y}");
            }
            now.1
        };
        assert!(same(&blob, "whole"));
        for cut in [0, 1, 2, 40, blob.len() / 3, blob.len() / 2, blob.len() - 5, blob.len() - 1] {
            assert!(!same(&blob[..cut], &format!("cut at {cut}")));
        }
        // a checksum that doesn't match, and tiles that stand in another order than ours are written in
        let mut bad = blob.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(!same(&bad, "its checksum"));
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&blob).unwrap();
        let turned: Vec<u8> = raw.as_chunks::<{ TILE_BYTES + 8 }>().0.iter().rev().flatten().copied().collect();
        assert!(same(&miniz_oxide::deflate::compress_to_vec_zlib(&turned, 6), "turned round"));
        assert!(!same(&miniz_oxide::deflate::compress_to_vec_zlib(&raw[..raw.len() - 100], 6), "a tile short"));
    }

    /// A picture packed for its file a tile after another holds what one packed at once does, whether its tiles
    /// are open or packed, and stays as it is meanwhile.
    #[test]
    fn a_picture_packed_a_tile_at_a_time_is_the_one_packed_at_once() {
        let mut r = Raster::new(900, 700);
        let mut n = 1u32;
        for i in 0..60_000u32 {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let (x, y) = ((n >> 8) as i32 % 1_100 - 100, (n >> 20) as i32 % 800 - 50);
            r.set_pixel_at(x, y, [(i % 251) as u8, (n >> 24) as u8 / 2, (i % 7) as u8, 255]);
        }
        let mut packed = r.clone();
        packed.pack();
        let held = packed.held_bytes();
        let raw = |blob: Vec<u8>| miniz_oxide::inflate::decompress_to_vec_zlib(&blob).unwrap();
        let want = raw(tiles_blob_long(&r));
        assert!(want.len() > 150 * TILE_BYTES);
        let (now, small) = (tiles_blob(&r), tiles_blob(&packed));
        assert!(now == small, "the same file whichever way it is held");
        println!("{} bytes, {} packed at once", now.len(), tiles_blob_long(&r).len());
        assert!(now.len() <= tiles_blob_long(&r).len() * 101 / 100);
        assert!(raw(now) == want);
        assert_eq!(packed.held_bytes(), held, "no tile was left open");
        // (nothing on it)
        assert_eq!(raw(tiles_blob(&Raster::new(64, 64))), Vec::<u8>::new());
    }

    /// What lies off the canvas is kept column by column, the canvas row by row: a picture whose end is damaged
    /// gives all of both that is there.
    #[test]
    fn a_damaged_picture_keeps_what_lies_off_the_canvas() {
        let mut r = Raster::new(200, 200);
        let places = [(5, 5), (150, 5), (5, 150), (-10, 10), (-10, 200), (260, 10)];
        for (i, (x, y)) in places.into_iter().enumerate() {
            r.set_pixel_at(x, y, [i as u8 + 1, 0, 0, 255]);
        }
        let blob = tiles_blob(&r);
        assert_eq!(raster_from(Some(&blob), 200, 200, &Room::any()), (r.clone(), true));
        // (its checksum gone: everything is there, but it can't be told to be)
        let (back, whole) = raster_from(Some(&blob[..blob.len() - 2]), 200, 200, &Room::any());
        assert!(!whole);
        for (i, (x, y)) in places.into_iter().enumerate() {
            assert_eq!(back.pixel_at(x, y), [i as u8 + 1, 0, 0, 255], "{x} {y}");
        }
    }

    #[test]
    fn the_png_compression_level_packs_smaller_and_keeps_the_picture() {
        use crate::prefs::PngLevel;
        let mut e = painted();
        e.flush();
        let decode = |png: &[u8]| {
            let mut r = png::Decoder::new(std::io::Cursor::new(png.to_vec())).read_info().unwrap();
            let mut buf = vec![0; r.output_buffer_size().unwrap()];
            r.next_frame(&mut buf).unwrap();
            buf
        };
        let at = |level: PngLevel| {
            let o = ExportOptions { png_level: level, ..ExportOptions::default() };
            export_bytes(e.document(), crate::ui::FileKind::Png, &o).unwrap()
        };
        let (high, mid, low) = (at(PngLevel::High), at(PngLevel::Mid), at(PngLevel::Low));
        // the same picture at every level, the higher level the smaller file
        assert_eq!(decode(&high), decode(&mid));
        assert_eq!(decode(&low), decode(&mid));
        assert!(high.len() <= mid.len() && mid.len() < low.len(), "{} {} {}", high.len(), mid.len(), low.len());
        // the default is the middle one
        assert_eq!(ExportOptions::default().png_level, PngLevel::Mid);
    }

    #[test]
    fn a_png_export_carries_the_srgb_profile_as_measured() {
        let mut doc = Document::new(40, 30, 72);
        doc.add_layer();
        let o = ExportOptions::default();
        let png = export_bytes(&doc, crate::ui::FileKind::Png, &o).unwrap();
        // the chunks in the measured order: IHDR, iCCP, pHYs, tEXt, then the picture
        let mut at = 8;
        let mut names = Vec::new();
        while at + 8 <= png.len() {
            let n = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
            names.push(String::from_utf8_lossy(&png[at + 4..at + 8]).into_owned());
            if &png[at + 4..at + 8] == b"iCCP" {
                let body = &png[at + 8..at + 8 + n];
                assert!(body.starts_with(b"sRGB IEC61966-2.1\0\0"));
                let profile = miniz_oxide::inflate::decompress_to_vec_zlib(&body[19..]).unwrap();
                assert_eq!(profile, crate::icc::srgb_profile());
            }
            at += 12 + n;
        }
        assert_eq!(names[..4], ["IHDR", "iCCP", "pHYs", "tEXt"]);
        assert_eq!(names.last().map(String::as_str), Some("IEND"));
        // unticked: no profile
        let plain = export_bytes(&doc, crate::ui::FileKind::Png, &ExportOptions { icc: false, ..o }).unwrap();
        assert!(!plain.windows(4).any(|w| w == b"iCCP"));
        // a PDF of the same picture
        let pdf = export_bytes(&doc, crate::ui::FileKind::Pdf, &ExportOptions::default()).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.5") && pdf.windows(22).any(|w| w == b"/MediaBox[0 0 40 30]/P"));
    }
}
