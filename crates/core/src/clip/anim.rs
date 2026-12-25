//! An animation work's records in a `.clip`: the cut bank naming the first timeline, a row per
//! timeline (frame rate, playback range, the frame shown), a row per track (an animation folder's,
//! the paper's) whose keys are kept in a data chunk as a typed node document, and the values at the
//! frame shown.
//!
//! The node document, as the format's public description gives it: "cmt " and a version ("0100"
//! with single-precision arrays, "0110" with double), "binc", a CRC-32 of what follows, a table of
//! strings (the 22 type names first, then the others in the order a walk of the tree first meets
//! them) and the tree; every number little-endian. Both versions are written, with the same
//! contents. A track's time is in ticks of a sixtieth of a second.

use std::collections::HashMap;

use craftstudiopaint_engine::animation::{
    Animation, CelKey, CelTrack, Channel, Interp, LayerKeys, NumKey, OnionColour, OnionSkin, TICKS_PER_SECOND, Timeline,
};
use craftstudiopaint_engine::document::{Document, LayerId, LayerKind};

use super::sqlite::{self, Value};

/// The track kinds (the format's): an animation folder's cels, a layer's keyframes, the paper's.
pub(super) const CELS: i64 = 2000;
pub(super) const PAPER: i64 = 2003;
pub(super) const KEYS: i64 = 2001;
/// The cut bank every timeline and track belongs to (measured: 2).
const BANK: i64 = 2;
/// The track option flags (described: 256, an animation folder's 768).
const FLAG: i64 = 256;
const FOLDER_FLAG: i64 = 768;
/// The curve naming an animation folder's cel (its value the cel's place among the folder's layers,
/// from the bottom; its tag the cel's name).
const CEL_CURVE: &str = "ImageCelName";

/// A keyed layer's values in the order the app keeps them (by name, as measured): each one's name and
/// the channels it holds, two an axis each.
const VALUES: [(&str, &[Channel]); 5] = [
    ("ImageAspectScale", &[Channel::ScaleX, Channel::ScaleY]),
    ("ImageCenter", &[Channel::CentreX, Channel::CentreY]),
    ("ImagePosition", &[Channel::PlaceX, Channel::PlaceY]),
    ("ImageRotation", &[Channel::Turn]),
    ("Opacity", &[Channel::Opacity]),
];
/// What scales whole (a layer folder, a gradient layer: the official help; described for a 2D
/// camera) keeps one scale under this name in place of the two (GUESS: the folder's and the
/// gradient's too).
const WHOLE_SCALE: &str = "ImageScale";

/// An opacity on the layer opacity's 256 steps.
pub(super) fn steps(opacity: f32) -> i64 {
    (opacity.clamp(0.0, 1.0) * 256.0).round() as i64
}

/// Channel `c`'s value as the file keeps it: an opacity in percent on its 256 steps.
fn kept_value(c: Channel, v: f32) -> f64 {
    if c == Channel::Opacity { steps(v) as f64 / 256.0 * 100.0 } else { f64::from(v) }
}

fn read_value(c: Channel, v: f64) -> f32 {
    c.clean(if c == Channel::Opacity { (v / 100.0) as f32 } else { v as f32 })
}

/// A layer's row's columns for its keyframes (measured): on, its own opacity, its proportions kept,
/// the output frame.
pub(super) fn key_columns(doc: &Document, k: &LayerKeys) -> [(&'static str, i64); 7] {
    let whole = craftstudiopaint_engine::geom::IRect::from_size(doc.width, doc.height);
    let f = doc.animation.as_ref().and_then(|a| a.frame).unwrap_or(whole);
    [
        ("TimeLineLayerKeyFrameEnabled", 1),
        ("TimeLineOriginalLayerOpacity", steps(k.own_opacity())),
        ("TimeLineRenderFixAspectRatio", i64::from(k.keep_aspect)),
        ("TimeLineRenderOriginalLeft", i64::from(f.x0)),
        ("TimeLineRenderOriginalTop", i64::from(f.y0)),
        ("TimeLineRenderOriginalRight", i64::from(f.x1)),
        ("TimeLineRenderOriginalBottom", i64::from(f.y1)),
    ]
}

/// A node of the document: its name, value, attributes and children.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Node {
    pub name: String,
    pub value: Val,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

/// A node's value.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Val {
    Null,
    Byte(u8),
    Int(i32),
    Double(f64),
    Bytes(Vec<u8>),
    Str(String),
    /// Numbers kept single or double by the document's version.
    Reals(Vec<f64>),
    Strs(Vec<String>),
    /// Two numbers kept single or double by the document's version (a point, a scale).
    Pair([f64; 2]),
}

impl Node {
    fn new(name: &str, value: Val) -> Node {
        Node { name: name.to_owned(), value, attrs: Vec::new(), children: Vec::new() }
    }

    fn with(mut self, children: Vec<Node>) -> Node {
        self.children = children;
        self
    }

    fn attr(mut self, name: &str, value: &str) -> Node {
        self.attrs.push((name.to_owned(), value.to_owned()));
        self
    }

    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    fn attr_of(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

/// The type names opening the string table, single-precision version (the double version names
/// `Double2`, `Double3`, `Double[]`, `Double2[]`, `Double3[]` in the places of the `Float`/`Single`
/// ones).
const TYPES_0100: [&str; 22] = [
    "null",
    "Byte",
    "SByte",
    "UInt16",
    "Int16",
    "UInt32",
    "Int32",
    "Single",
    "Double",
    "String",
    "Float2",
    "Float3",
    "Quat",
    "Matrix44",
    "Single[]",
    "Byte[]",
    "Int32[]",
    "String[]",
    "Float2[]",
    "Float3[]",
    "Quat[]",
    "Matrix44[]",
];
const TYPES_0110: [&str; 22] = [
    "null",
    "Byte",
    "SByte",
    "UInt16",
    "Int16",
    "UInt32",
    "Int32",
    "Single",
    "Double",
    "String",
    "Double2",
    "Double3",
    "Quat",
    "Matrix44",
    "Double[]",
    "Byte[]",
    "Int32[]",
    "String[]",
    "Double2[]",
    "Double3[]",
    "Quat[]",
    "Matrix44[]",
];
/// Where the types used sit in the table.
const T_NULL: u32 = 0;
const T_BYTE: u32 = 1;
const T_INT32: u32 = 6;
const T_DOUBLE: u32 = 8;
const T_STRING: u32 = 9;
const T_PAIR: u32 = 10;
const T_REALS: u32 = 14;
const T_BYTES: u32 = 15;
const T_STRINGS: u32 = 17;

/// CRC-32 (the zlib one).
pub(super) fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// `root` as a document of version "0100" (`double` false) or "0110".
pub(super) fn encode(root: &Node, double: bool) -> Vec<u8> {
    // the strings in the order a walk first meets them: a node's name, its string values, its
    // attributes' names and values, then its children
    let types: &[&str; 22] = if double { &TYPES_0110 } else { &TYPES_0100 };
    let mut strings: Vec<String> = types.iter().map(|t| (*t).to_owned()).collect();
    fn gather(n: &Node, strings: &mut Vec<String>) {
        let mut add = |s: &str| {
            if !strings.iter().skip(22).any(|x| x == s) {
                strings.push(s.to_owned());
            }
        };
        add(&n.name);
        match &n.value {
            Val::Str(s) => add(s),
            Val::Strs(v) => v.iter().for_each(|s| add(s)),
            _ => {}
        }
        for (a, v) in &n.attrs {
            add(a);
            add(v);
        }
        for c in &n.children {
            gather(c, strings);
        }
    }
    gather(root, &mut strings);
    let index = |s: &str| strings.iter().skip(22).position(|x| x == s).map_or(0, |i| i as u32 + 22);
    let mut body = Vec::new();
    body.extend_from_slice(&(strings.len() as u32).to_le_bytes());
    for s in &strings {
        let b = s.as_bytes();
        let n = b.len().min(255);
        body.push(n as u8);
        body.extend_from_slice(b.get(..n).unwrap_or(b));
    }
    fn node(n: &Node, double: bool, index: &dyn Fn(&str) -> u32, out: &mut Vec<u8>) {
        let start = out.len();
        if double {
            // the header: its own size, then where the attribute and child counts stand
            out.extend_from_slice(&[0u8; 12]);
        }
        out.extend_from_slice(&index(&n.name).to_le_bytes());
        let ty = match &n.value {
            Val::Null => T_NULL,
            Val::Byte(_) => T_BYTE,
            Val::Bytes(_) => T_BYTES,
            Val::Int(_) => T_INT32,
            Val::Double(_) => T_DOUBLE,
            Val::Str(_) => T_STRING,
            Val::Reals(_) => T_REALS,
            Val::Strs(_) => T_STRINGS,
            Val::Pair(_) => T_PAIR,
        };
        out.extend_from_slice(&ty.to_le_bytes());
        match &n.value {
            Val::Null => {}
            Val::Byte(v) => out.push(*v),
            Val::Bytes(v) => {
                out.extend_from_slice(&(v.len() as u32).to_le_bytes());
                out.extend_from_slice(v);
            }
            Val::Int(v) => out.extend_from_slice(&v.to_le_bytes()),
            Val::Double(v) => out.extend_from_slice(&v.to_le_bytes()),
            Val::Str(s) => out.extend_from_slice(&index(s).to_le_bytes()),
            Val::Reals(v) => {
                out.extend_from_slice(&(v.len() as u32).to_le_bytes());
                for x in v {
                    if double {
                        out.extend_from_slice(&x.to_le_bytes());
                    } else {
                        out.extend_from_slice(&(*x as f32).to_le_bytes());
                    }
                }
            }
            Val::Strs(v) => {
                out.extend_from_slice(&(v.len() as u32).to_le_bytes());
                for s in v {
                    out.extend_from_slice(&index(s).to_le_bytes());
                }
            }
            Val::Pair(v) => {
                for x in v {
                    if double {
                        out.extend_from_slice(&x.to_le_bytes());
                    } else {
                        out.extend_from_slice(&(*x as f32).to_le_bytes());
                    }
                }
            }
        }
        let attrs_at = out.len() - start;
        out.extend_from_slice(&(n.attrs.len() as u32).to_le_bytes());
        for (a, v) in &n.attrs {
            out.extend_from_slice(&index(a).to_le_bytes());
            out.extend_from_slice(&index(v).to_le_bytes());
        }
        let children_at = out.len() - start;
        out.extend_from_slice(&(n.children.len() as u32).to_le_bytes());
        if double && let Some(h) = out.get_mut(start..start + 12) {
            h.copy_from_slice(
                &[16u32.to_le_bytes(), (attrs_at as u32).to_le_bytes(), (children_at as u32).to_le_bytes()].concat(),
            );
        }
        for c in &n.children {
            node(c, double, index, out);
        }
    }
    node(root, double, &index, &mut body);
    let mut out = Vec::with_capacity(body.len() + 16);
    out.extend_from_slice(b"cmt ");
    out.extend_from_slice(if double { b"0110" } else { b"0100" });
    out.extend_from_slice(b"binc");
    out.extend_from_slice(&crc32(&body).to_le_bytes());
    out.extend(body);
    out
}

/// A document read back (none when it isn't one or is damaged).
pub(super) fn decode(doc: &[u8]) -> Option<Node> {
    if doc.get(..4)? != b"cmt " || doc.get(8..12)? != b"binc" {
        return None;
    }
    let double = doc.get(4..8)? == b"0110";
    let u32_at = |o: usize| -> Option<u32> { Some(u32::from_le_bytes(doc.get(o..o + 4)?.try_into().ok()?)) };
    let mut o = 16;
    let n = u32_at(o)? as usize;
    o += 4;
    if n > 1 << 20 {
        return None;
    }
    let mut strings = Vec::with_capacity(n);
    for _ in 0..n {
        let len = usize::from(*doc.get(o)?);
        o += 1;
        strings.push(String::from_utf8_lossy(doc.get(o..o + len)?).into_owned());
        o += len;
    }
    struct Rd<'a> {
        doc: &'a [u8],
        strings: Vec<String>,
        double: bool,
    }
    impl Rd<'_> {
        fn u32(&self, o: usize) -> Option<u32> {
            Some(u32::from_le_bytes(self.doc.get(o..o + 4)?.try_into().ok()?))
        }
        fn s(&self, i: u32) -> Option<String> {
            self.strings.get(i as usize).cloned()
        }
        fn node(&self, mut o: usize, depth: usize) -> Option<(Node, usize)> {
            if depth > 64 {
                return None;
            }
            if self.double {
                o += 12;
            }
            let name = self.s(self.u32(o)?)?;
            let ty = self.s(self.u32(o + 4)?)?;
            o += 8;
            let fixed = |o: usize, n: usize| self.doc.get(o..o + n);
            let (value, after) = match ty.as_str() {
                "null" => (Val::Null, o),
                "Byte" => (Val::Byte(*self.doc.get(o)?), o + 1),
                "SByte" => (Val::Int(i32::from(*self.doc.get(o)? as i8)), o + 1),
                "UInt16" | "Int16" => (Val::Int(i32::from(u16::from_le_bytes(fixed(o, 2)?.try_into().ok()?))), o + 2),
                "UInt32" | "Int32" => (Val::Int(i32::from_le_bytes(fixed(o, 4)?.try_into().ok()?)), o + 4),
                "Single" => (Val::Double(f64::from(f32::from_le_bytes(fixed(o, 4)?.try_into().ok()?))), o + 4),
                "Double" => (Val::Double(f64::from_le_bytes(fixed(o, 8)?.try_into().ok()?)), o + 8),
                "String" => (Val::Str(self.s(self.u32(o)?)?), o + 4),
                "Single[]" | "Double[]" => {
                    let n = self.u32(o)? as usize;
                    let w = if ty == "Single[]" { 4 } else { 8 };
                    let mut v = Vec::with_capacity(n.min(1 << 16));
                    for k in 0..n {
                        let at = o + 4 + k * w;
                        v.push(if w == 4 {
                            f64::from(f32::from_le_bytes(fixed(at, 4)?.try_into().ok()?))
                        } else {
                            f64::from_le_bytes(fixed(at, 8)?.try_into().ok()?)
                        });
                    }
                    (Val::Reals(v), o + 4 + n * w)
                }
                "String[]" | "Int32[]" => {
                    let n = self.u32(o)? as usize;
                    let mut v = Vec::with_capacity(n.min(1 << 16));
                    for k in 0..n {
                        let raw = self.u32(o + 4 + k * 4)?;
                        v.push(if ty == "String[]" { self.s(raw)? } else { raw.to_string() });
                    }
                    (Val::Strs(v), o + 4 + n * 4)
                }
                "Byte[]" => {
                    let n = self.u32(o)? as usize;
                    (Val::Bytes(self.doc.get(o + 4..o + 4 + n)?.to_vec()), o + 4 + n)
                }
                "Float2" | "Double2" => {
                    let w = if ty.starts_with("Float") { 4 } else { 8 };
                    let get = |at: usize| -> Option<f64> {
                        Some(if w == 4 {
                            f64::from(f32::from_le_bytes(fixed(at, 4)?.try_into().ok()?))
                        } else {
                            f64::from_le_bytes(fixed(at, 8)?.try_into().ok()?)
                        })
                    };
                    (Val::Pair([get(o)?, get(o + w)?]), o + 2 * w)
                }
                "Float3" | "Double3" => {
                    let w = if ty.starts_with("Float") { 4 } else { 8 };
                    (Val::Null, o + 3 * w)
                }
                // Quat, Matrix44 and the arrays of points: never seen in a track (refused)
                _ => return None,
            };
            o = after;
            let na = self.u32(o)? as usize;
            o += 4;
            let mut attrs = Vec::with_capacity(na.min(64));
            for _ in 0..na {
                attrs.push((self.s(self.u32(o)?)?, self.s(self.u32(o + 4)?)?));
                o += 8;
            }
            let nc = self.u32(o)? as usize;
            o += 4;
            let mut children = Vec::with_capacity(nc.min(1024));
            for _ in 0..nc {
                let (c, next) = self.node(o, depth + 1)?;
                children.push(c);
                o = next;
            }
            Some((Node { name, value, attrs, children }, o))
        }
    }
    let rd = Rd { doc, strings, double };
    rd.node(o, 0).map(|(n, _)| n)
}

/// A chunk's payload as the format keeps a document: its packed length (little-endian), then the
/// document packed.
pub(super) fn chunk(doc: &[u8]) -> Vec<u8> {
    let z = super::pack(doc);
    let mut out = (z.len() as u32).to_le_bytes().to_vec();
    out.extend(z);
    out
}

/// A chunk's document unpacked.
pub(super) fn unchunk(payload: &[u8]) -> Option<Vec<u8>> {
    let n = u32::from_le_bytes(payload.get(..4)?.try_into().ok()?) as usize;
    miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(payload.get(4..4 + n)?, 64 << 20).ok()
}

/// A track's document (measured in the files the app saves: its clip over the timeline's frames to
/// their furthest end in both the time's and the motion's, no blend, the time's rate, and the cels it
/// sets: their frames in ticks, their places in the folder from the bottom, flat slopes, held, their
/// names; the value without keys the cel shown). The paper's has no curves. `double`: the
/// "0110" version's (its General marked 2.1.0, the other's 2.0.0). The app's software line is left
/// out (measured: its files open without it). `keys`: the folder's own keyframes, beside its cels
/// (GUESS: the values first, then the curves, as a layer's).
fn track_doc(t: &Timeline, cels: Option<(&CelTrack, &[String])>, keys: Option<&Keyed>, double: bool) -> Node {
    let (mut info, curves) = keys.map(|k| key_nodes(t, k)).unwrap_or_default();
    let mut cel_curve = Vec::new();
    if let Some((track, names)) = cels.filter(|(tr, _)| !tr.keys.is_empty()) {
        let place = |c: &Option<String>| c.as_deref().and_then(|c| names.iter().position(|n| n == c));
        // the cel shown at the frame shown (measured: the app's layer row names the folder by this
        // value when it opens a file; its own files hold the last key's, shown when saved), else the
        // last key's
        let now = track.cel_at(t.current).map(str::to_owned);
        let last = now.or_else(|| track.keys.last().and_then(|k| k.cel.clone()));
        let param = Node::new("Param", Val::Int(place(&last).map_or(-1, |p| p as i32)))
            .attr("Name", CEL_CURVE)
            .attr("Tag", last.as_deref().unwrap_or(""));
        info.insert(usize::from(!info.is_empty()), param);
        let keys: &[CelKey] = &track.keys;
        let zeros = Val::Reals(vec![0.0; keys.len()]);
        cel_curve.push(Node::new("FCurve", Val::Null).attr("Type", CEL_CURVE).with(vec![
            Node::new("Frame", Val::Reals(keys.iter().map(|k| t.ticks(k.frame)).collect())),
            // an empty key: no place, no name (GUESS)
            Node::new("Value", Val::Reals(keys.iter().map(|k| place(&k.cel).map_or(-1.0, |p| p as f64)).collect())),
            Node::new("LeftSlope", zeros.clone()),
            Node::new("RightSlope", zeros),
            Node::new("Interp", Val::Strs(keys.iter().map(|_| "Constant".to_owned()).collect())),
            Node::new("ReviseConstant", Val::Bytes(vec![1; keys.len()])),
            Node::new("Tag", Val::Strs(keys.iter().map(|k| k.cel.clone().unwrap_or_default()).collect())),
        ]));
    }
    info.extend(cel_curve);
    info.extend(curves);
    skeleton(t, info, double)
}

/// A track's document round the animation info `info` (see [`track_doc`]).
fn skeleton(t: &Timeline, info: Vec<Node>, double: bool) -> Node {
    let end = t.ticks(t.biggest_end.max(t.end));
    let clip = |name: &str| {
        Node::new(name, Val::Null).with(vec![
            Node::new("Start", Val::Double(0.0)),
            Node::new("End", Val::Double(end)),
            Node::new("Rate", Val::Double(TICKS_PER_SECOND)),
        ])
    };
    let blend = Node::new("MotionBlend", Val::Null).with(vec![
        Node::new("ShiftBlend", Val::Double(-0.0)),
        Node::new("NextBlend", Val::Double(0.0)),
        Node::new("BlendEnable", Val::Byte(0)),
    ]);
    let time = Node::new("TimeInfo", Val::Null).with(vec![Node::new("Rate", Val::Double(TICKS_PER_SECOND))]);
    Node::new(std::str::from_utf8(&ROOT).unwrap_or("document"), Val::Null).attr("version", "1.0.0").with(vec![
        Node::new("General", Val::Null).attr("Version", if double { "2.1.0" } else { "2.0.0" }).with(vec![
            Node::new("ActionNodeClip", Val::Null).attr("Name", "").with(vec![
                clip("TimeClip"),
                clip("MotionClip"),
                blend,
                time,
                Node::new("AnimInfo", Val::Null).with(info),
            ]),
        ]),
    ])
}

/// The track document's root node's name as the format has it (measured), kept as its bytes.
const ROOT: [u8; 14] = [0x63, 0x65, 0x6C, 0x73, 0x79, 0x73, 0x64, 0x6F, 0x63, 0x75, 0x6D, 0x65, 0x6E, 0x74];

/// A layer's keyframes as its track keeps them, and whether it scales whole.
struct Keyed {
    keys: LayerKeys,
    whole: bool,
}

/// A layer's keyframes as a track's values (its last key's, else its value without keys: measured)
/// and its curves (measured: a curve's frames in ticks, the opacity's values in percent on the layer
/// opacity's 256 steps, held as moving on; a way of moving on other than the smooth default listed
/// (GUESS: for every key then); described: the place, the centre and the scale a curve an axis).
fn key_nodes(t: &Timeline, k: &Keyed) -> (Vec<Node>, Vec<Node>) {
    let (mut values, mut curves) = (Vec::new(), Vec::new());
    let last = |c: Channel| kept_value(c, k.keys.curve(c).last().map_or(k.keys.value(c, 0), |key| key.value));
    let curve = |name: &str, axis: Option<&str>, c: Channel| {
        let keys = k.keys.curve(c);
        let mut parts = vec![
            Node::new("Frame", Val::Reals(keys.iter().map(|key| t.ticks(key.frame)).collect())),
            Node::new("Value", Val::Reals(keys.iter().map(|key| kept_value(c, key.value)).collect())),
        ];
        if keys.iter().any(|key| key.interp != Interp::Smooth) {
            parts.push(Node::new("Interp", Val::Strs(keys.iter().map(|key| key.interp.code().to_owned()).collect())));
        }
        parts.push(Node::new("ReviseConstant", Val::Bytes(vec![1; keys.len()])));
        let node = Node::new("FCurve", Val::Null).attr("Type", name);
        match axis {
            Some(a) => node.attr("Axis", a),
            None => node,
        }
        .with(parts)
    };
    for (name, channels) in VALUES {
        match channels {
            [x, y] if !(k.whole && *x == Channel::ScaleX) => {
                values.push(Node::new("Param", Val::Pair([last(*x), last(*y)])).attr("Name", name));
                for (c, axis) in [(*x, "X"), (*y, "Y")] {
                    if !k.keys.curve(c).is_empty() {
                        curves.push(curve(name, Some(axis), c));
                    }
                }
            }
            [c, ..] => {
                let name = if channels.len() > 1 { WHOLE_SCALE } else { name };
                values.push(Node::new("Param", Val::Double(last(*c))).attr("Name", name));
                if !k.keys.curve(*c).is_empty() {
                    curves.push(curve(name, None, *c));
                }
            }
            [] => {}
        }
    }
    (values, curves)
}

/// A keyed layer's track's document.
fn keys_doc(t: &Timeline, k: &Keyed, double: bool) -> Node {
    let (mut info, curves) = key_nodes(t, k);
    info.extend(curves);
    skeleton(t, info, double)
}

/// A value at the frame shown.
enum Now {
    Cel(i32),
    Numbers(Vec<f64>),
}

/// A keyed layer's values at the frame shown (measured: the scale, the centre and place, the turn and
/// the opacity in percent).
fn keys_now(k: &Keyed, frame: u32) -> Vec<(&'static str, String, Now)> {
    VALUES
        .iter()
        .map(|(name, channels)| {
            let whole = k.whole && channels.first() == Some(&Channel::ScaleX);
            let count = if whole { 1 } else { channels.len() };
            let numbers = channels.iter().take(count).map(|c| kept_value(*c, k.keys.value(*c, frame))).collect();
            (if whole { WHOLE_SCALE } else { *name }, String::new(), Now::Numbers(numbers))
        })
        .collect()
}

/// A track's values at the frame shown, as the format keeps them (big-endian): 8, the count, then
/// each item's size, name and tag (UTF-16, their lengths first), type (0 a number, 2 a whole one, 3
/// two numbers) and value.
fn value_map(items: &[(&str, String, Now)]) -> Vec<u8> {
    let mut out = 8u32.to_be_bytes().to_vec();
    out.extend_from_slice(&(items.len() as u32).to_be_bytes());
    let text = |s: &str| {
        let units: Vec<u16> = s.encode_utf16().collect();
        let mut b = (units.len() as u32).to_be_bytes().to_vec();
        for u in units {
            b.extend_from_slice(&u.to_be_bytes());
        }
        b
    };
    for (name, tag, value) in items {
        let mut body = text(name);
        body.extend(text(tag));
        match value {
            Now::Cel(v) => {
                body.extend_from_slice(&2u32.to_be_bytes());
                body.extend_from_slice(&v.to_be_bytes());
            }
            Now::Numbers(v) => {
                body.extend_from_slice(&(if v.len() == 2 { 3u32 } else { 0 }).to_be_bytes());
                for x in v {
                    body.extend_from_slice(&x.to_be_bytes());
                }
            }
        }
        out.extend_from_slice(&((body.len() + 4) as u32).to_be_bytes());
        out.extend(body);
    }
    out
}

/// A layer's id string as a track names it: its hex digits as 16 bytes.
pub(super) fn uuid_bytes(uuid: &str) -> Vec<u8> {
    let hex: Vec<u8> = uuid.bytes().filter(u8::is_ascii_hexdigit).collect();
    hex.chunks(2)
        .filter_map(|p| std::str::from_utf8(p).ok().and_then(|s| u8::from_str_radix(s, 16).ok()))
        .take(16)
        .collect()
}

/// A track's 16 bytes as a layer's id string's hex digits.
fn uuid_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The columns of the timeline and track tables.
pub(super) const TIMELINE_COLUMNS: &[(&str, &str)] = &[
    ("_PW_ID", "INTEGER"),
    ("MainId", "INTEGER"),
    ("BankId", "INTEGER"),
    ("NextTimeLine", "INTEGER"),
    ("NextScenario", "INTEGER"),
    ("FirstTrack", "INTEGER"),
    ("TimeLineName", "TEXT"),
    ("FrameRate", "REAL"),
    ("StartFrame", "REAL"),
    ("EndFrame", "REAL"),
    ("CurrentFrame", "REAL"),
    ("BiggestEndFrame", "REAL"),
    ("SmallestStartFrame", "REAL"),
    ("LabelFirstIndex", "INTEGER"),
    ("GuidelineFrameRate", "INTEGER"),
    ("SceneIndexForName", "INTEGER"),
    ("CutIndexForName", "INTEGER"),
    ("TimeLineUuid", "BLOB"),
];
pub(super) const TRACK_COLUMNS: &[(&str, &str)] = &[
    ("_PW_ID", "INTEGER"),
    ("MainId", "INTEGER"),
    ("BankId", "INTEGER"),
    ("ItemId", "INTEGER"),
    ("TrackNextIndex", "INTEGER"),
    ("TrackKind", "INTEGER"),
    ("LayerUuidWithTrack", "BLOB"),
    ("TrackActionMixer", "BLOB"),
    ("TrackActionMixerSize", "INTEGER"),
    ("TrackActionMixer2", "BLOB"),
    ("TrackActionMixer2Size", "INTEGER"),
    ("TrackLabelFirstIndex", "INTEGER"),
    ("TrackOptionFlag", "INTEGER"),
    ("TrackOpen", "INTEGER"),
    ("TrackContentOpen", "INTEGER"),
    ("TrackValueMap", "BLOB"),
    ("TrackUuid", "BLOB"),
];

/// A track's row to write: its kind, its layer's id, what it keeps, its value map, its option flag.
type TrackRow = (i64, Vec<u8>, Body, Vec<u8>, i64);

/// What a track keeps: nothing (the paper's), a folder's cels (and its keyframes), a layer's
/// keyframes.
enum Body {
    Paper,
    Cels(CelTrack, Vec<String>, Option<Keyed>),
    Keys(Keyed),
}

/// The rows an animation work adds: the cut bank's, the timelines' and the tracks'.
pub(super) struct Tables {
    pub cut_bank: Vec<Value>,
    pub timelines: Vec<Vec<Value>>,
    pub tracks: Vec<Vec<Value>>,
}

/// The cut bank row of a work without animation (as a new file has it).
pub(super) fn empty_cut_bank() -> Vec<Value> {
    vec![Value::Int(1), Value::Int(2), Value::Int(0), Value::Int(0), Value::Int(0), Value::Int(0)]
}

/// The rows for `doc`'s animation (none: no timeline). `uuids` gives each layer's id string as
/// written, `paper` the paper's; the documents go into `chunks` under names `ids` makes, as the
/// timelines' and tracks' own ids.
pub(super) fn tables(
    doc: &Document,
    uuids: &HashMap<LayerId, String>,
    paper: Option<&str>,
    ids: &mut super::Ids,
    chunks: &mut Vec<(String, Vec<u8>)>,
) -> Option<Tables> {
    let a = doc.animation.as_ref().filter(|a| !a.timelines.is_empty())?;
    // the animation folders top first, as the timeline lists their tracks
    let mut folders = Vec::new();
    fn go(list: &[craftstudiopaint_engine::document::Layer], out: &mut Vec<LayerId>) {
        for l in list.iter().rev() {
            if l.anim_folder {
                out.push(l.id);
            }
            go(&l.children, out);
        }
    }
    go(&doc.layers, &mut folders);
    let int = Value::Int;
    let mut timelines = Vec::new();
    let mut tracks: Vec<Vec<Value>> = Vec::new();
    let n_lines = a.timelines.len() as i64;
    fn id16(ids: &mut super::Ids) -> Vec<u8> {
        [ids.random().to_be_bytes(), ids.random().to_be_bytes()].concat()
    }
    let mut chunk_named = |payload: Vec<u8>, ids: &mut super::Ids| {
        let name = ids.chunk_name();
        chunks.push((name.clone(), payload));
        name
    };
    for (ti, t) in a.timelines.iter().enumerate() {
        let line_id = ti as i64 + 1;
        let first_track = tracks.len() as i64 + 1;
        // each folder's track, then the paper's
        // the paper's track first, then each folder's, then the keyed layers' (measured)
        let mut rows: Vec<TrackRow> = Vec::new();
        if let Some(p) = paper {
            rows.push((PAPER, uuid_bytes(p), Body::Paper, value_map(&[]), FLAG));
        }
        let keyed = |id: LayerId| {
            let l = doc.layer(id)?;
            let whole = l.kind == LayerKind::Gradient || (l.is_folder() && !l.anim_folder);
            let keys = t.keyed.iter().find(|k| k.layer == id).cloned()?;
            Some(Keyed { keys, whole })
        };
        for f in &folders {
            let Some(uuid) = uuids.get(f) else { continue };
            let names: Vec<String> =
                doc.layer(*f).map(|l| l.children.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
            let empty = CelTrack::new(*f);
            let track = t.track(*f).unwrap_or(&empty);
            let now = track.cel_at(t.current);
            let place = now.and_then(|c| names.iter().position(|n| n == c));
            let cel = (CEL_CURVE, now.unwrap_or("").to_owned(), Now::Cel(place.map_or(-1, |p| p as i32)));
            let keys = keyed(*f);
            let mut items = keys.as_ref().map(|k| keys_now(k, t.current)).unwrap_or_default();
            items.insert(usize::from(!items.is_empty()), cel);
            let map = value_map(&items);
            rows.push((CELS, uuid_bytes(uuid), Body::Cels(track.clone(), names, keys), map, FOLDER_FLAG));
        }
        for k in t.keyed.iter().filter(|k| !folders.contains(&k.layer)) {
            let Some((uuid, k)) = uuids.get(&k.layer).zip(keyed(k.layer)) else { continue };
            let map = value_map(&keys_now(&k, t.current));
            rows.push((KEYS, uuid_bytes(uuid), Body::Keys(k), map, FLAG));
        }
        let n = rows.len() as i64;
        for (k, (kind, layer, body, map, flag)) in rows.into_iter().enumerate() {
            let main = first_track + k as i64;
            let doc_of = |double: bool| match &body {
                Body::Paper => track_doc(t, None, None, double),
                Body::Cels(tr, names, keys) => track_doc(t, Some((tr, names.as_slice())), keys.as_ref(), double),
                Body::Keys(keys) => keys_doc(t, keys, double),
            };
            let single = encode(&doc_of(false), false);
            let double = encode(&doc_of(true), true);
            let (s_len, d_len) = (single.len() as i64, double.len() as i64);
            let one = chunk_named(chunk(&single), ids);
            let two = chunk_named(chunk(&double), ids);
            tracks.push(vec![
                int(main),
                int(main),
                int(BANK),
                int(line_id),
                int(if (k as i64) + 1 < n { main + 1 } else { 0 }),
                int(kind),
                Value::Blob(layer),
                Value::Blob(one.into_bytes()),
                int(s_len),
                Value::Blob(two.into_bytes()),
                int(d_len),
                int(0),
                int(flag),
                int(0),
                int(0),
                Value::Blob(map),
                Value::Blob(id16(ids)),
            ]);
        }
        let uuid = if t.uuid == [0; 16] { id16(ids) } else { t.uuid.to_vec() };
        timelines.push(vec![
            int(line_id),
            int(line_id),
            int(BANK),
            int(if line_id < n_lines { line_id + 1 } else { 0 }),
            int(0),
            int(if n > 0 { first_track } else { 0 }),
            Value::Text(t.name.clone()),
            Value::Real(f64::from(t.fps)),
            Value::Real(f64::from(t.start)),
            Value::Real(f64::from(t.end)),
            Value::Real(f64::from(t.current)),
            Value::Real(f64::from(t.biggest_end.max(t.end))),
            Value::Real(f64::from(t.start)),
            int(0),
            int(i64::from(t.division)),
            int(i64::from(t.scene)),
            int(i64::from(t.shot)),
            Value::Blob(uuid),
        ]);
    }
    let cut_bank = vec![int(1), int(2), int(1), int(0), int(a.current as i64), int(i64::from(a.enabled))];
    Some(Tables { cut_bank, timelines, tracks })
}

/// The canvas columns an animation work adds (measured in the app's file): its output frame as the
/// crop frame (finished and inner frames its size, centred but for an offset, in pixels, shown) and
/// the timeline's view settings.
pub(super) fn canvas_columns(doc: &Document) -> Vec<(&'static str, &'static str, Value)> {
    let Some(a) = doc.animation.as_ref().filter(|a| !a.timelines.is_empty()) else { return Vec::new() };
    let f = a.frame.unwrap_or(craftstudiopaint_engine::geom::IRect {
        x0: 0,
        y0: 0,
        x1: doc.width as i32,
        y1: doc.height as i32,
    });
    let (w, h) = (f64::from(f.x1 - f.x0), f64::from(f.y1 - f.y0));
    // the frame's offset from the canvas's middle (GUESS: its sign; the app's are centred)
    let ox = (f64::from(f.x0 + f.x1) - f64::from(doc.width)) / 2.0;
    let oy = (f64::from(f.y0 + f.y1) - f64::from(doc.height)) / 2.0;
    let (i, r) = (Value::Int, Value::Real);
    vec![
        ("CropFrameOptionFlag", "INTEGER", i(65536)),
        ("CropFrameUnitKind", "INTEGER", i(0)),
        ("CropFrameWidth", "REAL", r(w)),
        ("CropFrameHeight", "REAL", r(h)),
        ("CropFrameDitch", "REAL", r(0.0)),
        ("CropFrameInnerWidth", "REAL", r(w)),
        ("CropFrameInnerHeight", "REAL", r(h)),
        ("CropFrameInnerOffsetX", "REAL", r(0.0)),
        ("CropFrameInnerOffsetY", "REAL", r(0.0)),
        ("CropFrameMergeDitch", "REAL", r(0.0)),
        ("CropFrameCropOffsetX", "REAL", r(ox)),
        ("CropFrameCropOffsetY", "REAL", r(oy)),
        ("CropFrameSafeMarginLeft", "REAL", r(0.0)),
        ("CropFrameSafeMarginTop", "REAL", r(0.0)),
        ("CropFrameSafeMarginRight", "REAL", r(0.0)),
        ("CropFrameSafeMarginBottom", "REAL", r(0.0)),
        ("CropFrameInnerOffsetBasePosition", "INTEGER", i(4)),
        ("CropFrameDesignationType", "INTEGER", i(1)),
        ("CropFrameShow", "INTEGER", i(1)),
        ("TimeLineFrameDisplay", "INTEGER", i(1)),
        ("TimeLineEditMode", "INTEGER", i(1)),
        ("TimeLineUseNameFormat", "INTEGER", i(0)),
        ("TimeLineNameFormat", "INTEGER", i(0)),
        ("TimeLineResizeQuality", "INTEGER", i(3)),
        // the onion skin (described: on or off, the cels each way, the opacity's start and step in
        // percent, the colour mode, the cels before's colour and the cels after's, each channel's
        // byte repeated through 32 bits; "Use color" taken as the monochrome mode: GUESS)
        ("OnionSkinStatus", "INTEGER", i(i64::from(a.onion.on))),
        ("OnionSkinPrevDisplayCount", "INTEGER", i(i64::from(a.onion.before))),
        ("OnionSkinNextDisplayCount", "INTEGER", i(i64::from(a.onion.after))),
        ("OnionSkinUseOpacity", "INTEGER", i(i64::from(a.onion.use_opacity))),
        ("OnionSkinStartOpacity", "INTEGER", i(i64::from(a.onion.start))),
        ("OnionSkinStepOpaciy", "INTEGER", i(i64::from(a.onion.step))),
        ("OnionSkinUseColor", "INTEGER", i(i64::from(a.onion.mode == OnionColour::Monochrome))),
        ("OnionSkinHalfColor", "INTEGER", i(0)),
        ("OnionSkinFrontColorRed", "INTEGER", i(channel32(a.onion.before_colour.r))),
        ("OnionSkinFrontColorGreen", "INTEGER", i(channel32(a.onion.before_colour.g))),
        ("OnionSkinFrontColorBlue", "INTEGER", i(channel32(a.onion.before_colour.b))),
        ("OnionSkinBehindColorRed", "INTEGER", i(channel32(a.onion.after_colour.r))),
        ("OnionSkinBehindColorGreen", "INTEGER", i(channel32(a.onion.after_colour.g))),
        ("OnionSkinBehindColorBlue", "INTEGER", i(channel32(a.onion.after_colour.b))),
        ("OnionSkinSettingRegisted", "INTEGER", i(1)),
    ]
}

/// A colour channel as the canvas keeps it: its byte repeated through 32 bits.
fn channel32(v: f32) -> i64 {
    i64::from((v.clamp(0.0, 1.0) * 255.0).round() as u32 * 0x0101_0101)
}

/// A channel read back from its 32 bits.
fn channel_of(v: i64) -> f32 {
    ((v >> 24) & 0xFF) as f32 / 255.0
}

/// An animation's output frame read back from the canvas row `c` (its crop frame, in pixels), and
/// its onion skin's settings.
pub(super) fn read_frame(canvas: &super::Rows, c: &[Value], doc: &mut Document) {
    let (w, h) = (canvas.real(c, "CropFrameWidth"), canvas.real(c, "CropFrameHeight"));
    let Some(a) = doc.animation.as_mut() else { return };
    if canvas.get(c, "OnionSkinPrevDisplayCount").is_some_and(|v| !matches!(v, Value::Null)) {
        let n = |k: &str| u32::try_from(canvas.int(c, k)).unwrap_or(0);
        let colour = |k: &str| {
            craftstudiopaint_engine::colour::Rgba::new(
                channel_of(canvas.int(c, &format!("{k}Red"))),
                channel_of(canvas.int(c, &format!("{k}Green"))),
                channel_of(canvas.int(c, &format!("{k}Blue"))),
                1.0,
            )
        };
        a.onion = OnionSkin {
            on: canvas.int(c, "OnionSkinStatus") != 0,
            before: n("OnionSkinPrevDisplayCount").min(9),
            after: n("OnionSkinNextDisplayCount").min(9),
            mode: if canvas.int(c, "OnionSkinUseColor") != 0 { OnionColour::Monochrome } else { OnionColour::Colour },
            before_colour: colour("OnionSkinFrontColor"),
            after_colour: colour("OnionSkinBehindColor"),
            use_opacity: canvas.int(c, "OnionSkinUseOpacity") != 0,
            start: n("OnionSkinStartOpacity").min(100),
            step: n("OnionSkinStepOpaciy").min(100),
        };
    }
    if canvas.int(c, "CropFrameUnitKind") != 0 || !(w >= 1.0 && h >= 1.0) {
        return;
    }
    let ox = canvas.real(c, "CropFrameCropOffsetX");
    let oy = canvas.real(c, "CropFrameCropOffsetY");
    let x0 = ((f64::from(doc.width) - w) / 2.0 + ox).round() as i32;
    let y0 = ((f64::from(doc.height) - h) / 2.0 + oy).round() as i32;
    a.frame =
        Some(craftstudiopaint_engine::geom::IRect { x0, y0, x1: x0 + w.round() as i32, y1: y0 + h.round() as i32 });
}

/// A track's document's clip and what moves in it.
fn clip_of(node: &Node) -> Option<(&Node, &Node)> {
    let clip = node.child("General")?.child("ActionNodeClip")?;
    Some((clip, clip.child("AnimInfo")?))
}

/// The frame at `fps` a key at `ticks` of a track's document's motion stands on: the clip maps its
/// motion onto the timeline's time (described: stretched when the frame rate was changed, the keys
/// staying on their frames).
fn frame_of(clip: &Node, ticks: f64, fps: f64) -> u32 {
    let span = |name: &str| {
        let number = |n: &str| match clip.child(name)?.child(n)?.value {
            Val::Double(v) => Some(v),
            _ => None,
        };
        Some((number("Start")?, number("End")?))
    };
    let time = match (span("TimeClip"), span("MotionClip")) {
        (Some((t0, t1)), Some((m0, m1))) if m1 > m0 => t0 + (ticks - m0) * (t1 - t0) / (m1 - m0),
        _ => ticks,
    };
    (time * fps / TICKS_PER_SECOND).round().clamp(0.0, f64::from(u32::MAX >> 1)) as u32
}

/// The channels a value or a curve called `name` (on `axis`) sets.
fn channels_of(name: &str, axis: Option<&str>) -> Vec<Channel> {
    if name == WHOLE_SCALE {
        return vec![Channel::ScaleX, Channel::ScaleY];
    }
    let all = VALUES.iter().find(|(n, _)| *n == name).map_or(&[][..], |(_, c)| c);
    match axis {
        Some("X") => all.first().copied().into_iter().collect(),
        Some("Y") => all.get(1).copied().into_iter().collect(),
        _ => all.to_vec(),
    }
}

/// A track's document's keyframes read into `keys` (frames at `fps`); whether it has any curve of a
/// layer's.
fn read_keys(node: &Node, fps: f64, keys: &mut LayerKeys) -> bool {
    let Some((clip, info)) = clip_of(node) else { return false };
    let mut any = false;
    for n in &info.children {
        if n.name == "Param" {
            let values = match &n.value {
                Val::Pair(v) => v.to_vec(),
                Val::Double(v) => vec![*v; 2],
                _ => continue,
            };
            // (the opacity's is its last key's, measured; the layer's own is in its row)
            let channels = channels_of(n.attr_of("Name").unwrap_or(""), None).into_iter();
            for (c, v) in channels.zip(values).filter(|(c, _)| *c != Channel::Opacity) {
                if let Some(slot) = keys.base.get_mut(c as usize) {
                    *slot = read_value(c, v);
                }
            }
        }
        if n.name != "FCurve" {
            continue;
        }
        let reals = |name: &str| match n.child(name).map(|c| &c.value) {
            Some(Val::Reals(v)) => v.clone(),
            _ => Vec::new(),
        };
        let interps = match n.child("Interp").map(|c| &c.value) {
            Some(Val::Strs(v)) => v.clone(),
            _ => Vec::new(),
        };
        let (frames, values) = (reals("Frame"), reals("Value"));
        for c in channels_of(n.attr_of("Type").unwrap_or(""), n.attr_of("Axis")) {
            let mut curve: Vec<NumKey> = frames
                .iter()
                .zip(&values)
                .enumerate()
                .map(|(k, (ticks, v))| NumKey {
                    frame: frame_of(clip, *ticks, fps),
                    value: read_value(c, *v),
                    interp: interps.get(k).map_or(Interp::Smooth, |s| Interp::of_code(s)),
                })
                .collect();
            curve.sort_by_key(|k| k.frame);
            curve.dedup_by_key(|k| k.frame);
            any |= !curve.is_empty();
            if let Some(slot) = keys.curve_mut(c) {
                *slot = curve;
            }
        }
    }
    any
}

/// The cel keys of a track's document read back (frames at `fps`).
fn keys_of(node: &Node, fps: f64) -> Vec<CelKey> {
    let Some((clip, info)) = clip_of(node) else { return Vec::new() };
    let Some(curve) = info.children.iter().find(|c| c.name == "FCurve" && c.attr_of("Type") == Some(CEL_CURVE)) else {
        return Vec::new();
    };
    let reals = |n: &str| match curve.child(n).map(|c| &c.value) {
        Some(Val::Reals(v)) => v.clone(),
        _ => Vec::new(),
    };
    let tags = match curve.child("Tag").map(|c| &c.value) {
        Some(Val::Strs(v)) => v.clone(),
        _ => Vec::new(),
    };
    let mut keys: Vec<CelKey> = Vec::new();
    for (k, ticks) in reals("Frame").iter().enumerate() {
        let frame = frame_of(clip, *ticks, fps);
        let cel = tags.get(k).filter(|t| !t.is_empty()).cloned();
        if let Some(last) = keys.last_mut().filter(|l| l.frame == frame) {
            last.cel = cel;
        } else {
            keys.push(CelKey { frame, cel });
        }
    }
    keys.sort_by_key(|k| k.frame);
    keys
}

/// The animation of a file read back into `doc`: its timelines and their cel tracks (each folder's
/// by its id string, `uuids` mapping the layers' to ours; `layers` their rows).
pub(super) fn read(
    db: &sqlite::Database,
    chunks: &HashMap<Vec<u8>, &[u8]>,
    uuids: &HashMap<String, LayerId>,
    layers: &super::Rows,
    doc: &mut Document,
) {
    let centre = doc.first_centre();
    let bank = super::Rows::of(db, "AnimationCutBank");
    let lines = super::Rows::of(db, "TimeLine");
    let track_rows = super::Rows::of(db, "Track");
    let Some(b) = bank.rows.first() else { return };
    let mut id = bank.int(b, "FirstTimeLine");
    let mut seen = std::collections::HashSet::new();
    let mut timelines = Vec::new();
    while id != 0 && seen.insert(id) && timelines.len() < 1000 {
        let Some(row) = lines.main(id).cloned() else { break };
        let fps = lines.real(&row, "FrameRate").round().clamp(1.0, 1000.0) as u32;
        let frame = |c: &str| lines.real(&row, c).round().max(0.0) as u32;
        let name = lines.get(&row, "TimeLineName").and_then(Value::as_text).unwrap_or("").to_owned();
        let mut t = Timeline::new(&name, fps, 1);
        t.fps = fps;
        t.start = frame("StartFrame");
        t.end = frame("EndFrame").max(t.start + 1);
        t.current = frame("CurrentFrame");
        t.biggest_end = frame("BiggestEndFrame").max(t.end);
        t.division = u32::try_from(lines.int(&row, "GuidelineFrameRate")).unwrap_or(0).max(1);
        t.scene = u32::try_from(lines.int(&row, "SceneIndexForName")).unwrap_or(1);
        t.shot = u32::try_from(lines.int(&row, "CutIndexForName")).unwrap_or(1);
        if let Some(u) = lines.get(&row, "TimeLineUuid").and_then(Value::as_bytes)
            && let Ok(u) = <[u8; 16]>::try_from(u)
        {
            t.uuid = u;
        }
        let mut tid = lines.int(&row, "FirstTrack");
        let mut seen_tracks = std::collections::HashSet::new();
        while tid != 0 && seen_tracks.insert(tid) {
            let Some(tr) = track_rows.main(tid).cloned() else { break };
            let kind = track_rows.int(&tr, "TrackKind");
            let layer = track_rows
                .get(&tr, "LayerUuidWithTrack")
                .and_then(Value::as_bytes)
                .and_then(|u| uuids.get(&uuid_hex(u)))
                .copied();
            if (kind == CELS || kind == KEYS)
                && let Some(layer) = layer
            {
                // the double version where it reads, else the single one
                let doc_node = ["TrackActionMixer2", "TrackActionMixer"].iter().find_map(|c| {
                    let name = track_rows.get(&tr, c).and_then(Value::as_bytes)?;
                    decode(&unchunk(chunks.get(name)?)?)
                });
                if kind == CELS {
                    let keys = doc_node.as_ref().map(|n| keys_of(n, f64::from(fps))).unwrap_or_default();
                    t.tracks.push(CelTrack { folder: layer, keys });
                }
                // its keyframes: the layer's row says whether they are on, its own opacity and whether
                // its proportions are kept
                let row = layers.rows.iter().find(|r| {
                    let uuid = layers.get(r, "LayerUuid").and_then(Value::as_text);
                    uuid.is_some_and(|u| uuids.get(&uuid_key(u)) == Some(&layer))
                });
                let number = |c: &str| row.and_then(|r| layers.get(r, c)).and_then(Value::as_int);
                let shown = doc.layer(layer).map_or(1.0, |l| l.opacity);
                let own = number("TimeLineOriginalLayerOpacity").map_or(shown, |v| v as f32 / 256.0);
                let mut keys = LayerKeys::new(layer, centre, Channel::Opacity.clean(own));
                keys.on = number("TimeLineLayerKeyFrameEnabled").is_some_and(|v| v != 0);
                keys.keep_aspect = number("TimeLineRenderFixAspectRatio").is_none_or(|v| v != 0);
                let any = doc_node.is_some_and(|n| read_keys(&n, f64::from(fps), &mut keys));
                if keys.on || any {
                    t.keyed.push(keys);
                }
            }
            tid = track_rows.int(&tr, "TrackNextIndex");
        }
        timelines.push(t);
        id = lines.int(&row, "NextTimeLine");
    }
    if timelines.is_empty() {
        return;
    }
    let current = usize::try_from(bank.int(b, "CurrentIndex")).unwrap_or(0).min(timelines.len() - 1);
    let mut a = Animation::with(Timeline::new("", 1, 1));
    a.timelines = timelines;
    a.current = current;
    a.enabled = bank.get(b, "Enable").and_then(Value::as_int).is_none_or(|v| v != 0);
    doc.animation = Some(a);
}

/// What of a file's timelines this app doesn't read, so that writing them anew would lose it: whether
/// there is anything (labels, a cut's scenario, tracks of other kinds than cels, keyframes and the
/// paper's, clips moved or blended, keys between two frames, curves other than the cels' and the
/// opacity's), and the id strings of the layers whose keyframes do more than fade them.
pub(super) fn unread(
    db: &sqlite::Database,
    chunks: &HashMap<Vec<u8>, &[u8]>,
) -> (bool, std::collections::HashSet<String>) {
    let rows = |n: &str| super::Rows::of(db, n);
    let (lines, track_rows) = (rows("TimeLine"), rows("Track"));
    let mut moved = std::collections::HashSet::new();
    let mut any =
        ["TimeLineLabel", "Scenario", "SituationSet", "SituationCast"].iter().any(|t| !rows(t).rows.is_empty())
            || lines.rows.iter().any(|r| {
                let fps = lines.real(r, "FrameRate");
                (fps - fps.round()).abs() > 1e-6
                    || lines.int(r, "NextScenario") != 0
                    || lines.int(r, "LabelFirstIndex") != 0
            });
    for tr in &track_rows.rows {
        let kind = track_rows.int(tr, "TrackKind");
        let fps = lines.main(track_rows.int(tr, "ItemId")).map_or(0.0, |r| lines.real(r, "FrameRate"));
        let odd = match kind {
            CELS | KEYS | PAPER => {
                // (a track without a document has nothing to lose; one that doesn't read has)
                let named = ["TrackActionMixer2", "TrackActionMixer"]
                    .iter()
                    .filter_map(|c| track_rows.get(tr, c).and_then(Value::as_bytes))
                    .find_map(|n| chunks.get(n));
                track_rows.int(tr, "TrackLabelFirstIndex") != 0
                    || named
                        .is_some_and(|c| unchunk(c).and_then(|d| decode(&d)).is_none_or(|n| odd_track(&n, kind, fps)))
            }
            _ => true,
        };
        if odd && kind == KEYS {
            moved.extend(track_rows.get(tr, "LayerUuidWithTrack").and_then(Value::as_bytes).map(uuid_hex));
        }
        any |= odd;
    }
    (any, moved)
}

/// Whether the document of a track of `kind` on a timeline of `fps` holds more than this app reads
/// of it (see [`unread`]).
fn odd_track(node: &Node, kind: i64, fps: f64) -> bool {
    let Some(general) = node.child("General") else { return true };
    let Some(clip) = general.child("ActionNodeClip").filter(|_| general.children.len() == 1) else { return true };
    let starts = |n: &str| {
        clip.child(n).and_then(|c| c.child("Start")).is_none_or(|s| matches!(s.value, Val::Double(v) if v == 0.0))
    };
    let blended = clip
        .child("MotionBlend")
        .and_then(|b| b.child("BlendEnable"))
        .is_some_and(|b| !matches!(b.value, Val::Byte(0) | Val::Int(0)));
    if !starts("TimeClip") || !starts("MotionClip") || blended {
        return true;
    }
    let Some(info) = clip.child("AnimInfo") else { return false };
    let param =
        |n: &str| info.children.iter().find(|c| c.name == "Param" && c.attr_of("Name") == Some(n)).map(|c| &c.value);
    // a layer moved, turned or scaled with no key of it either (a keyed layer's values are read)
    let still = kind == KEYS
        || param("ImageAspectScale").is_none_or(|v| matches!(v, Val::Pair([x, y]) if *x == 100.0 && *y == 100.0))
            && param("ImageRotation").is_none_or(|v| matches!(v, Val::Double(r) if *r == 0.0))
            && param("ImageCenter") == param("ImagePosition");
    let curve = if kind == CELS { CEL_CURVE } else { "Opacity" };
    // a keyed layer's curves are all read: the scale, the centre, the place, the turn and the opacity,
    // each as one curve or one an axis
    let read = |c: &Node| match c.attr_of("Type") {
        Some(t) if kind == KEYS => {
            let axes = VALUES.iter().find(|(n, _)| *n == t).map(|(_, ch)| ch.len());
            match c.attr_of("Axis") {
                None => t == WHOLE_SCALE || axes == Some(1),
                Some("X" | "Y") => axes == Some(2),
                Some(_) => false,
            }
        }
        t => t == Some(curve),
    };
    !still
        || info.children.iter().any(|c| match c.name.as_str() {
            "Param" => false,
            "FCurve" if read(c) && kind != PAPER => {
                c.children.iter().any(|part| match (part.name.as_str(), &part.value) {
                    ("Frame", Val::Reals(v)) => v.iter().any(|t| {
                        let frame = t * fps / TICKS_PER_SECOND;
                        frame < 0.0 || (frame - frame.round()).abs() > 1e-3
                    }),
                    ("LeftSlope" | "RightSlope", Val::Reals(v)) => v.iter().any(|s| *s != 0.0),
                    ("Interp", Val::Strs(v)) => match kind {
                        CELS => v.iter().any(|i| i != "Constant"),
                        // (the names this app has for how a key moves on)
                        KEYS => v.iter().any(|i| !matches!(i.as_str(), "Constant" | "Linear" | "Default")),
                        _ => false,
                    },
                    ("Value" | "ReviseConstant" | "Tag", _) => false,
                    _ => true,
                })
            }
            _ => true,
        })
}

/// A layer's id string kept by its row, as its tracks name it (its hex digits).
pub(super) fn uuid_key(uuid: &str) -> String {
    uuid.chars().filter(char::is_ascii_hexdigit).map(|c| c.to_ascii_lowercase()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Node {
        let mut t = Timeline::new("T", 24, 36);
        let tr = t.track_mut(9).unwrap();
        tr.set(0, Some("A".into()));
        tr.set(3, Some("B".into()));
        t.current = 4;
        let names = ["A".to_owned(), "B".to_owned()];
        let tr = t.track(9).unwrap().clone();
        track_doc(&t, Some((&tr, &names)), None, true)
    }

    #[test]
    fn documents_go_out_and_come_back_in_both_versions_with_their_checks() {
        let n = sample();
        for double in [false, true] {
            let bytes = encode(&n, double);
            assert_eq!(&bytes[..4], b"cmt ");
            assert_eq!(&bytes[4..8], if double { b"0110" } else { b"0100" });
            assert_eq!(&bytes[8..12], b"binc");
            assert_eq!(u32::from_le_bytes(bytes[12..16].try_into().unwrap()), crc32(&bytes[16..]));
            let back = decode(&bytes).expect("reads back");
            assert_eq!(back, n);
            let packed = chunk(&bytes);
            assert_eq!(unchunk(&packed).unwrap(), bytes);
        }
        // the string table: the type names, then the strings as a walk first meets them (measured
        // in the app's file of three cels: 60 strings in the double version)
        let bytes = encode(&n, true);
        let count = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
        // the app's 60 less its software line's three strings, less a third cel's name
        assert_eq!(count as usize, 60 - 3 - 1);
        // the zlib checksum's well-known value
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn the_double_versions_node_headers_say_where_the_counts_stand() {
        let leaf = Node::new("Start", Val::Double(1.5));
        let bytes = encode(&leaf, true);
        let strings_end = {
            let n = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
            let mut o = 20;
            for _ in 0..n {
                o += 1 + bytes[o] as usize;
            }
            o
        };
        let h: Vec<u32> = (0..3)
            .map(|k| u32::from_le_bytes(bytes[strings_end + 4 * k..strings_end + 4 * k + 4].try_into().unwrap()))
            .collect();
        // as the description's sample: 16, then the attribute count 28 and the child count 32 bytes in
        assert_eq!(h, [16, 28, 32]);
    }

    #[test]
    fn a_cel_tracks_keys_are_its_frames_in_ticks_with_the_cels_names_and_places() {
        let n = sample();
        let curve = n.child("General").unwrap().child("ActionNodeClip").unwrap().child("AnimInfo").unwrap();
        let fc = curve.children.iter().find(|c| c.name == "FCurve").unwrap();
        // frame 3 at 24 fps is 7.5 ticks (as the description's sample)
        assert_eq!(fc.child("Frame").unwrap().value, Val::Reals(vec![0.0, 7.5]));
        assert_eq!(fc.child("Value").unwrap().value, Val::Reals(vec![0.0, 1.0]));
        assert_eq!(fc.child("ReviseConstant").unwrap().value, Val::Bytes(vec![1, 1]));
        let param = curve.children.iter().find(|c| c.name == "Param").unwrap();
        assert_eq!((param.value.clone(), param.attr_of("Tag")), (Val::Int(1), Some("B")), "the cel shown (measured)");
        // at frame 2 cel A shows: the value names it (measured: the app's layer row read the value)
        let mut t = Timeline::new("T", 24, 36);
        let tr = t.track_mut(9).unwrap();
        tr.set(0, Some("A".into()));
        tr.set(3, Some("B".into()));
        t.current = 2;
        let tr = t.track(9).unwrap().clone();
        let n2 = track_doc(&t, Some((&tr, &["A".to_owned(), "B".to_owned()])), None, false);
        let info = n2.child("General").unwrap().child("ActionNodeClip").unwrap().child("AnimInfo").unwrap();
        let p2 = info.children.iter().find(|c| c.name == "Param").unwrap();
        assert_eq!((p2.value.clone(), p2.attr_of("Tag")), (Val::Int(0), Some("A")));
        assert_eq!(fc.child("Tag").unwrap().value, Val::Strs(vec!["A".into(), "B".into()]));
        let keys = keys_of(&n, 24.0);
        assert_eq!(
            keys.iter().map(|k| (k.frame, k.cel.clone().unwrap())).collect::<Vec<_>>(),
            [(0, "A".to_owned()), (3, "B".to_owned())]
        );
        let end = n.child("General").unwrap().child("ActionNodeClip").unwrap().child("TimeClip").unwrap();
        assert_eq!(end.child("End").unwrap().value, Val::Double(90.0), "36 frames at 24 fps: 90 ticks");
    }

    #[test]
    fn value_maps_and_ids_are_kept_as_described() {
        let m = value_map(&[(CEL_CURVE, "2".to_owned(), Now::Cel(1))]);
        assert_eq!(&m[..8], &[0, 0, 0, 8, 0, 0, 0, 1]);
        // the item: its size, "ImageCelName" (12 units), "2" (1 unit), type 2, value 1
        let size = u32::from_be_bytes(m[8..12].try_into().unwrap()) as usize;
        assert_eq!(size, 4 + 4 + 24 + 4 + 2 + 4 + 4);
        assert_eq!(m.len(), 8 + size);
        assert_eq!(value_map(&[]), [0, 0, 0, 8, 0, 0, 0, 0]);
        assert_eq!(uuid_hex(&uuid_bytes("6013b23e52-194d-a8a6-f6bc-e5ef4fb526")), "6013b23e52194da8a6f6bce5ef4fb526");
        assert_eq!(uuid_key("6013B23E52-194D-A8A6-F6BC-E5EF4FB526"), "6013b23e52194da8a6f6bce5ef4fb526");
    }

    #[test]
    fn an_animation_work_goes_into_a_clip_and_comes_back_with_its_timelines_and_cels() {
        use crate::editor::Editor;
        use crate::editor::animating::AnimationWork;
        let mut e = Editor::new(AnimationWork::default().document());
        let folder = e.chosen_anim_folder().unwrap();
        e.new_animation_cel(); // 2 at frame 1
        e.go_to_frame(4);
        e.new_animation_cel(); // 3 at frame 4
        e.assign_cel(folder, 7, None);
        e.go_to_frame(5);
        e.new_timeline("Second", 12, 24, 2, 3, 4);
        e.choose_timeline(0);
        let o = e.animation().unwrap().onion;
        e.set_onion(OnionSkin { on: true, before: 2, step: 20, mode: OnionColour::Colour, ..o });
        let doc = e.document().clone();
        let bytes = super::super::write(&doc, e.layer());
        let (back, _, _) = super::super::read(&bytes).expect("reads back");
        let a = back.animation.as_ref().expect("an animation");
        let was = doc.animation.as_ref().unwrap();
        assert_eq!((a.current, a.enabled, a.timelines.len()), (was.current, was.enabled, 2));
        let new_folder =
            back.all().into_iter().find(|l| l.anim_folder).expect("the folder comes back an animation folder");
        assert_eq!(new_folder.children.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["1", "2", "3"]);
        for (t, w) in a.timelines.iter().zip(&was.timelines) {
            assert_eq!(
                (&t.name, t.fps, t.start, t.end, t.current, t.division, t.scene, t.shot),
                (&w.name, w.fps, w.start, w.end, w.current, w.division, w.scene, w.shot)
            );
            let keys = |tl: &Timeline, f: LayerId| tl.track(f).map(|tr| tr.keys.clone()).unwrap_or_default();
            assert_eq!(keys(t, new_folder.id), keys(w, folder), "the keys come back on the folder's track");
        }
        assert_eq!(a.frame, was.frame, "the output frame comes back from the crop frame");
        assert_eq!(a.onion, was.onion, "the onion skin's settings come back");
        assert_eq!(a.timelines[0].keyed.len(), 0);
        // frame 5 shows cel 3 again
        let shown: Vec<&str> = new_folder.children.iter().filter(|l| l.shows()).map(|l| l.name.as_str()).collect();
        assert_eq!(shown, ["3"]);
        // the tables as the format has them: two timelines linked, a track per folder and the paper's
        let db_bytes = {
            let at = bytes.windows(8).position(|w| w == b"CHNKSQLi").unwrap();
            let n = u64::from_be_bytes(bytes[at + 8..at + 16].try_into().unwrap()) as usize;
            bytes[at + 16..at + 16 + n].to_vec()
        };
        let db = sqlite::open(&db_bytes).unwrap();
        let tracks = super::super::Rows::of(&db, "Track");
        let kinds: Vec<i64> = tracks.rows.iter().map(|r| tracks.int(r, "TrackKind")).collect();
        assert_eq!(kinds, [PAPER, CELS, PAPER, CELS], "the paper's track first (measured)");
        let bank = super::super::Rows::of(&db, "AnimationCutBank");
        let b = &bank.rows[0];
        assert_eq!((bank.int(b, "FirstTimeLine"), bank.int(b, "Enable")), (1, 1));
        let chunk_rows = super::super::Rows::of(&db, "ExternalChunk");
        assert_eq!(
            chunk_rows.rows.iter().filter(|r| r[0].as_bytes().is_some_and(|b| b.starts_with(b"extrnlid"))).count(),
            chunk_rows.rows.len()
        );
    }

    #[test]
    fn a_keyed_layers_opacity_goes_into_a_clip_as_the_app_keeps_it_and_comes_back() {
        use crate::editor::Editor;
        use crate::editor::animating::AnimationWork;
        use craftstudiopaint_engine::animation::Interp;
        let mut doc = AnimationWork::default().document();
        // a layer under the folder, drawn on
        let layer = doc.add_above(None, craftstudiopaint_engine::document::LayerKind::Raster);
        doc.layer_mut(layer).unwrap().pixels.set_pixel(100, 60, [0, 0, 0, 255]);
        let mut e = Editor::new(doc);
        e.select_layer(layer);
        e.toggle_keyframes();
        e.go_to_frame(1);
        e.set_layer_opacity(0.4);
        e.go_to_frame(9);
        e.set_layer_opacity(1.0);
        e.go_to_frame(1);
        e.set_key_interp(Interp::Linear);
        let bytes = super::super::write(e.document(), e.layer());
        let (back, _, _) = super::super::read(&bytes).unwrap();
        let t = back.animation.as_ref().unwrap().timeline().unwrap();
        let k = &t.keyed[0];
        let l = back.layer(k.layer).unwrap();
        assert_eq!(l.pixels.pixel(100, 60), [0, 0, 0, 255], "its pixels come back from the original");
        // 40 % kept on 256 steps (measured 39.84375)
        assert_eq!(
            k.curve(Channel::Opacity)
                .iter()
                .map(|k| (k.frame, (k.value * 256.0).round() as u32, k.interp))
                .collect::<Vec<_>>(),
            [(1, 102, Interp::Linear), (9, 256, Interp::Smooth)]
        );
        // the track's document: the opacity's frames in ticks and values in percent (measured)
        let db_bytes = {
            let at = bytes.windows(8).position(|w| w == b"CHNKSQLi").unwrap();
            let n = u64::from_be_bytes(bytes[at + 8..at + 16].try_into().unwrap()) as usize;
            bytes[at + 16..at + 16 + n].to_vec()
        };
        let db = sqlite::open(&db_bytes).unwrap();
        let tracks = super::super::Rows::of(&db, "Track");
        let kinds: Vec<i64> = tracks.rows.iter().map(|r| tracks.int(r, "TrackKind")).collect();
        assert_eq!(kinds, [PAPER, CELS, KEYS]);
        let keyed = Keyed { keys: t.keyed[0].clone(), whole: false };
        let k = keys_doc(t, &keyed, false);
        let fc = k.child("General").unwrap().child("ActionNodeClip").unwrap().child("AnimInfo").unwrap();
        let curve = fc.children.iter().find(|c| c.name == "FCurve").unwrap();
        assert_eq!(curve.child("Frame").unwrap().value, Val::Reals(vec![2.0, 18.0]), "measured: 2 and 18 ticks");
        assert_eq!(curve.child("Value").unwrap().value, Val::Reals(vec![39.84375, 100.0]), "measured");
        let layers = super::super::Rows::of(&db, "Layer");
        let row = layers.rows.iter().find(|r| layers.int(r, "TimeLineLayerKeyFrameEnabled") == 1).unwrap();
        assert_eq!((layers.int(row, "LayerType"), layers.int(row, "TimeLineRenderOriginalLeft")), (0, 72));
        assert!(layers.int(row, "TimeLineOriginalMipmap") != 0);
        assert_eq!(value_map(&keys_now(&keyed, 9)).len(), 8 + 64 + 54 + 58 + 50 + 38, "measured: 272 bytes");
        // the values as measured without transform keys: the scale, then the canvas's middle twice
        let pairs: Vec<&Val> = fc.children.iter().filter(|c| c.name == "Param").map(|c| &c.value).take(3).collect();
        assert_eq!(pairs, [&Val::Pair([100.0, 100.0]), &Val::Pair([432.0, 324.0]), &Val::Pair([432.0, 324.0])]);
    }

    /// The document read back from the `.clip` it writes.
    fn back(doc: &Document, layer: LayerId) -> Document {
        super::super::read(&super::super::write(doc, layer)).expect("reads back").0
    }

    #[test]
    fn a_moving_layer_an_animation_folder_and_a_layer_folder_come_back_from_a_clip_with_their_keys() {
        use crate::editor::Editor;
        use crate::editor::animating::AnimationWork;
        use craftstudiopaint_engine::animation::KeyRow;
        use craftstudiopaint_engine::geom::Vec2;
        let mut doc = AnimationWork::default().document();
        let ball = doc.add_above(None, LayerKind::Raster);
        doc.layer_mut(ball).unwrap().name = "Ball".into();
        doc.layer_mut(ball).unwrap().pixels.set_pixel(100, 60, [0, 0, 0, 255]);
        let inner = doc.add_above(None, LayerKind::Raster);
        let group = doc.group(&[inner]).unwrap();
        let mut e = Editor::new(doc);
        let cel = e.document().layers.iter().find(|l| l.anim_folder).unwrap().children[0].id;
        let mut want = Vec::new();
        for (id, spin) in [(ball, 30.0), (cel, -45.0), (group, 10.0)] {
            e.select_layer(id);
            assert!(e.toggle_keyframes());
            e.go_to_frame(3);
            e.set_key_interp(Interp::Smooth);
            assert!(e.set_key_number(Channel::PlaceX, 500.5));
            assert!(e.set_key_interp(Interp::Linear));
            e.go_to_frame(20);
            assert!(e.set_key_number(Channel::Turn, spin) && e.set_key_number(Channel::ScaleX, 60.0));
            assert!(e.set_key_number(Channel::CentreY, 100.0));
            want.push((e.document().layer(e.key_target()).unwrap().name.clone(), e.chosen_keys().unwrap().clone()));
        }
        // a layer's keys turned off are kept
        e.select_layer(ball);
        assert!(e.toggle_keyframes());
        want[0].1.on = false;
        let read = back(e.document(), ball);
        let t = read.animation.as_ref().unwrap().timeline().unwrap();
        assert_eq!(t.keyed.len(), 3);
        let named = |name: &str| read.all().into_iter().find(|l| l.name == name).unwrap();
        for (name, was) in &want {
            let k = t.keyed.iter().find(|k| k.layer == named(name).id).unwrap();
            assert_eq!(k.on, was.on, "{name}");
            assert_eq!(k.curves, was.curves, "{name}: every curve, its frames, values and ways of moving on");
            for f in [0, 3, 9, 15, 20, 60] {
                let p = Vec2::new(100.0, 60.0);
                let (a, b) = (k.motion_at(f).map().apply(p), was.motion_at(f).map().apply(p));
                assert!(a.distance(b) < 0.01, "{name} at {f}: {a:?} {b:?}");
            }
            assert_eq!(k.frames(KeyRow::Transform), [3, 20]);
        }
        let ball = named("Ball");
        assert_eq!(ball.pixels.pixel(100, 60), [0, 0, 0, 255], "its own pixels, not the moved ones");
        assert!(ball.moved.is_none() && named("Animation folder").moved.is_some());
        assert_eq!((t.tracks.len(), t.tracks[0].cel_at(0)), (1, Some("1")), "its cels beside its keys");
        // saved over what was read: the same once more
        let again = back(&read, ball.id);
        let keyed = |d: &Document| {
            let t = d.animation.as_ref().unwrap().timeline().unwrap().clone();
            t.keyed.into_iter().map(|k| (k.on, k.own_opacity(), k.curves, k.keep_aspect)).collect::<Vec<_>>()
        };
        assert_eq!(keyed(&again), keyed(&read));
    }

    #[test]
    fn a_layer_folders_one_scale_and_each_axis_curve_are_written_as_described() {
        use craftstudiopaint_engine::geom::Vec2;
        let t = Timeline::new("T", 30, 120);
        let mut keys = LayerKeys::new(4, Vec2::new(432.0, 324.0), 1.0);
        keys.set(Channel::PlaceX, 10, 200.0, Interp::Hold);
        keys.set(Channel::ScaleX, 10, 80.0, Interp::Smooth);
        keys.set(Channel::ScaleY, 10, 80.0, Interp::Smooth);
        let curves = |whole: bool| -> Vec<String> {
            let n = keys_doc(&t, &Keyed { keys: keys.clone(), whole }, true);
            let (_, info) = clip_of(&n).unwrap();
            let curves = info.children.iter().filter(|c| c.name == "FCurve");
            curves.map(|c| format!("{} {}", c.attr_of("Type").unwrap(), c.attr_of("Axis").unwrap_or("-"))).collect()
        };
        assert_eq!(curves(false), ["ImageAspectScale X", "ImageAspectScale Y", "ImagePosition X"]);
        assert_eq!(curves(true), ["ImageScale -", "ImagePosition X"]);
    }

    #[test]
    fn a_clip_stretched_by_a_new_frame_rate_keeps_its_keys_on_their_frames() {
        // described: 24 to 12 frames a second makes the time twice as long (90 to 180 ticks), the keys
        // staying on their frames
        let mut n = sample();
        fn stretch(n: &mut Node) {
            if n.name == "TimeClip" {
                for c in n.children.iter_mut().filter(|c| c.name == "End") {
                    c.value = Val::Double(180.0);
                }
            }
            n.children.iter_mut().for_each(stretch);
        }
        stretch(&mut n);
        assert_eq!(keys_of(&n, 12.0).iter().map(|k| k.frame).collect::<Vec<_>>(), [0, 3]);
    }

    /// Writes an animation work of ours for the app to open, into the folder `CRAFT_ANIM_SAMPLE`
    /// names (nothing without it): three cels at frames 1, 3 and 5 with a mark each, an empty key at
    /// 8, a layer whose opacity is keyed, a second timeline at 12 fps.
    #[test]
    fn an_animation_sample_is_written() {
        use crate::editor::Editor;
        use crate::editor::animating::AnimationWork;
        let Ok(dir) = std::env::var("CRAFT_ANIM_SAMPLE") else { return };
        let mut doc = AnimationWork::default().document();
        let layer = doc.add_above(None, craftstudiopaint_engine::document::LayerKind::Raster);
        doc.layer_mut(layer).unwrap().name = "Keyed".into();
        for x in 100..400 {
            doc.layer_mut(layer).unwrap().pixels.set_pixel(x, 500, [200, 0, 0, 255]);
        }
        let folder = doc.layers.iter().find(|l| l.anim_folder).unwrap().id;
        let one = doc.layer(folder).unwrap().children[0].id;
        let mut e = Editor::new(doc);
        e.select_layer(one);
        let mark = |e: &mut Editor, x0: u32| {
            let id = e.layer();
            e.select_layer(id);
            let doc = e.document().clone();
            let mut d = doc;
            for y in 100..300 {
                for x in x0..x0 + 20 {
                    d.layer_mut(id).unwrap().pixels.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
            e.replace_document(d);
            e.select_layer(id);
        };
        mark(&mut e, 120);
        e.go_to_frame(2);
        e.new_animation_cel();
        mark(&mut e, 320);
        e.go_to_frame(4);
        e.new_animation_cel();
        mark(&mut e, 520);
        e.assign_cel(folder, 7, None);
        e.select_layer(layer);
        e.toggle_keyframes();
        e.go_to_frame(0);
        e.set_layer_opacity(0.2);
        e.go_to_frame(10);
        e.set_layer_opacity(1.0);
        e.new_timeline("Timeline 2", 12, 24, 1, 2, 6);
        e.choose_timeline(0);
        e.go_to_frame(2);
        let bytes = super::super::write(e.document(), e.layer());
        std::fs::write(std::path::Path::new(&dir).join("anim-ours.clip"), &bytes).unwrap();
        let (back, _, _) = super::super::read(&bytes).unwrap();
        assert_eq!(back.animation.as_ref().unwrap().timelines.len(), 2);
    }

    #[test]
    fn a_plain_work_keeps_its_empty_cut_bank_and_no_animation() {
        let doc = Document::new(16, 16, 72);
        let bytes = super::super::write(&doc, 1);
        let (back, _, _) = super::super::read(&bytes).unwrap();
        assert!(back.animation.is_none());
    }

    #[test]
    fn damaged_documents_are_refused_not_crashed_on() {
        let bytes = encode(&sample(), true);
        for cut in [0, 5, 15, 20, 40, bytes.len() - 1] {
            let _ = decode(&bytes[..cut]);
        }
        let mut bad = bytes.clone();
        bad[30] ^= 0xFF;
        let _ = decode(&bad);
        assert!(decode(b"nope").is_none());
        assert!(unchunk(&[255, 255, 255, 255]).is_none());
    }
}
