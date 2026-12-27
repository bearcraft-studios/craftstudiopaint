//! `.clip` documents: a chunked container ("CSFCHUNK") holding a header, the pictures' data
//! chunks (each a run of compressed 256-pixel blocks), a SQLite database describing the document
//! (the canvas, the layer tree, each picture's levels) and an end chunk.
//!
//! Written from the format's public descriptions and checked against files the app we match
//! saved. The writer keeps raster layers (colour, gray or black and white), folders, masks, the
//! paper, vector layers' lines with their brush styles, text layers as text, balloon layers'
//! balloons and texts, frame folders' frames, image materials, fill layers, the border and tone
//! effects and the layer colour; it writes no registry of columns (measured: files without it open
//! with every layer editable). The reader takes the same back, and the pictures of other kinds
//! where they were stored. A document read from a `.clip` keeps the file: saved back, every layer
//! not changed goes back as the file had it and what this app doesn't read is carried through
//! (`keep`); what a save would lose all the same is told before it ([`losses`]).

mod anim;
mod comic;
mod comps;
mod effects;
mod fills;
mod keep;
mod kinds;
pub(crate) mod losses;
mod planes;
pub(crate) mod sqlite;
pub(crate) mod sqlitewrite;
mod text;
mod vector;

#[cfg(test)]
pub(crate) mod keep_tests;
#[cfg(test)]
mod kinds_tests;
#[cfg(test)]
pub(crate) use kinds_tests::curved_balloons;
#[cfg(test)]
mod scene_tests;

use std::collections::{HashMap, HashSet};

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::curve::Curve;
use craftstudiopaint_engine::document::{Document, Layer, LayerBlend, LayerId, LayerKind, Mask, Paper};
use craftstudiopaint_engine::fills::Expression;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::raster::{OFF_REACH, Px, Raster, Reading, TILE, TILE_BYTES, Tile};
use craftstudiopaint_engine::subtool::BlendMode;

use crate::memory::Room;
use sqlite::Value;
use sqlitewrite::NewTable;

/// The file name extension.
pub const EXTENSION: &str = "clip";
const MAGIC: &[u8; 8] = b"CSFCHUNK";
/// A block's side, pixels.
const BLOCK: u32 = 256;
/// A colour block unpacked: its opacity plane, then blue, green, red and a spare byte a pixel.
const COLOUR_BLOCK: usize = (BLOCK * BLOCK * 5) as usize;
const ALPHA_BLOCK: usize = (BLOCK * BLOCK) as usize;
/// An empty block's record, bytes.
const EMPTY_RECORD: u32 = 104;
/// The layer types the tree marks: its root folder and the paper.
const ROOT_TYPE: i64 = 256;
const PAPER_TYPE: i64 = 1584;
/// The blending mode number a folder passes its layers through by.
const THROUGH: i64 = 30;
/// The layer column saying whether it is the one the fill and selection tools look at (GUESS: 1 when
/// it is; from its name).
const REFERENCE: &str = "ReferLayer";
/// The canvas's and the project's columns this app writes (a work with a timeline adds its own, one
/// with lines the number of its brush styles' manager).
const CANVAS_COLUMNS: [(&str, &str); 17] = [
    ("_PW_ID", "INTEGER"),
    ("MainId", "INTEGER"),
    ("CanvasUnit", "INTEGER"),
    ("CanvasWidth", "REAL"),
    ("CanvasHeight", "REAL"),
    ("CanvasResolution", "REAL"),
    ("CanvasChannelBytes", "INTEGER"),
    ("CanvasDefaultChannelOrder", "INTEGER"),
    ("CanvasRootFolder", "INTEGER"),
    ("CanvasCurrentLayer", "INTEGER"),
    ("CanvasDoSimulateColor", "INTEGER"),
    ("CanvasDefaultColorTypeIndex", "INTEGER"),
    ("CanvasDefaultColorBlackChecked", "INTEGER"),
    ("CanvasDefaultColorWhiteChecked", "INTEGER"),
    ("CanvasDefaultToneLine", "REAL"),
    ("CanvasDoublePage", "INTEGER"),
    ("CanvasRenderMipmapForceSaved", "INTEGER"),
];
const PROJECT_COLUMNS: [(&str, &str); 7] = [
    ("_PW_ID", "INTEGER"),
    ("ProjectInternalVersion", "TEXT"),
    ("ProjectName", "TEXT"),
    ("ProjectCanvas", "INTEGER"),
    ("ProjectItemBank", "INTEGER"),
    ("ProjectCutBank", "INTEGER"),
    ("ProjectRootCanvasNode", "INTEGER"),
];
/// The columns whose values name data chunks (every file lists them).
const EXTERNAL_COLUMNS: [(&str, &str); 10] = [
    ("Offscreen", "BlockData"),
    ("VectorObjectList", "VectorData"),
    ("Canvas3DModelBank", "BankData"),
    ("Canvas3DModelLoader", "ModelData"),
    ("Track", "TrackActionMixer"),
    ("Track", "TrackActionMixer2"),
    ("CanvasItemBinary", "ItemBinaryData"),
    ("Manager3DOd", "SceneData"),
    ("ModelData3D", "Layer3DModelData"),
    ("TimeLapseBlob", "BlobData"),
];

/// Whether `bytes` start as a `.clip` file does.
pub fn is_clip(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

// ---------------------------------------------------------------- writing

/// Which kind of picture an offscreen holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Plane {
    Colour,
    /// One byte a pixel (a mask: 255 shows).
    Alpha,
    /// An opacity and a gray byte a pixel (a gray layer's).
    Gray,
    /// An opacity and a value bit a pixel (a black-and-white layer's full size).
    Mono,
}

impl Plane {
    /// Its blocks' size unpacked.
    fn block_len(self) -> usize {
        match self {
            Plane::Colour => COLOUR_BLOCK,
            Plane::Alpha => ALPHA_BLOCK,
            Plane::Gray => planes::GRAY_BLOCK,
            Plane::Mono => planes::MONO_BLOCK,
        }
    }
}

/// The numbers a new file hands out.
struct Ids {
    next: HashMap<&'static str, i64>,
    seed: u64,
}

impl Ids {
    fn take(&mut self, table: &'static str) -> i64 {
        let n = self.next.entry(table).or_insert(1);
        let id = *n;
        *n += 1;
        id
    }

    fn random(&mut self) -> u64 {
        // xorshift
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.seed = x;
        x
    }

    /// A data chunk's name: "extrnlid" and 32 upper-case hex digits.
    fn chunk_name(&mut self) -> String {
        format!("extrnlid{:016X}{:016X}", self.random(), self.random())
    }

    /// A layer's id string, its groups 10-4-4-4-10 hex digits (as the app writes them).
    fn uuid(&mut self) -> String {
        let a = self.random();
        let b = self.random();
        let hex = format!("{a:016x}{b:016x}");
        let (p1, r) = hex.split_at(10);
        let (p2, r) = r.split_at(4);
        let (p3, r) = r.split_at(4);
        let (p4, r) = r.split_at(4);
        format!("{p1}-{p2}-{p3}-{p4}-{}", r.get(..10).unwrap_or(r))
    }
}

/// A chunk's bytes before its payload: its kind, its length, its name's length and name, the payload's
/// length.
const CHUNK_HEAD: usize = 16 + 8 + 40 + 8;

/// Data chunk `name` holding `data`, added to a file being written.
fn put_chunk(out: &mut Vec<u8>, name: &[u8], data: &[u8]) {
    out.extend_from_slice(b"CHNKExta");
    out.extend_from_slice(&((CHUNK_HEAD - 16 + data.len()) as u64).to_be_bytes());
    out.extend_from_slice(&40u64.to_be_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(&(data.len() as u64).to_be_bytes());
    out.extend_from_slice(data);
}

/// What a file being written gathers: its chunks and its tables' rows.
struct Writer {
    ids: Ids,
    chunks: Vec<(String, Vec<u8>)>,
    /// The chunks of the file read that go back (by name, as text and as bytes): their payloads stay
    /// in its bytes until they are written, a large file's not held twice.
    kept_chunks: Vec<(String, Vec<u8>)>,
    layers: Vec<Vec<Value>>,
    mipmaps: Vec<Vec<Value>>,
    infos: Vec<Vec<Value>>,
    offscreens: Vec<Vec<Value>>,
    thumbs: Vec<Vec<Value>>,
    /// The vector lists written (each a `VectorObjectList` row) and the brush styles their lines
    /// use (a style's number is its place plus one).
    vector_lists: Vec<Vec<Value>>,
    styles: Vec<vector::Style>,
    width: u32,
    height: u32,
    /// The Quick Mask's layer, while Quick Mask is on.
    quick_mask: Option<LayerId>,
    /// Each layer's id string as written (the paper's apart): an animation's tracks name them.
    uuids: HashMap<LayerId, String>,
    paper_uuid: Option<String>,
    /// The number of the last document state's record among the layer comps.
    last_state: u128,
    /// An animation work's rows.
    anim: Option<anim::Tables>,
    /// Layer rows' columns beyond the fixed ones (a text's, a balloon's, a frame's, an effect's),
    /// by the row's MainId: each its name, declared type and value.
    extra: HashMap<i64, Vec<(&'static str, &'static str, Value)>>,
    /// The fill styles written (each its blending; a style's number its place plus one, past
    /// `fill_base`).
    fill_styles: Vec<i64>,
    /// What the file read is carried with (a document read from one, unresized).
    keep: Option<keep::Carry>,
    /// Kept layer rows' columns beyond the fixed ones, by MainId: each its name, type and value.
    kept_extra: HashMap<i64, Vec<(String, String, Value)>>,
    /// The highest brush style, graph and fill style numbers the file read holds: ours follow.
    style_base: u32,
    graph_base: u32,
    fill_base: u32,
}

const LAYER_COLUMNS: &[(&str, &str)] = &[
    ("_PW_ID", "INTEGER"),
    ("MainId", "INTEGER"),
    ("CanvasId", "INTEGER"),
    ("LayerName", "TEXT"),
    ("LayerType", "INTEGER"),
    ("LayerLock", "INTEGER"),
    ("LayerClip", "INTEGER"),
    ("LayerMasking", "INTEGER"),
    ("LayerOffsetX", "INTEGER"),
    ("LayerOffsetY", "INTEGER"),
    ("LayerRenderOffscrOffsetX", "INTEGER"),
    ("LayerRenderOffscrOffsetY", "INTEGER"),
    ("LayerMaskOffsetX", "INTEGER"),
    ("LayerMaskOffsetY", "INTEGER"),
    ("LayerMaskOffscrOffsetX", "INTEGER"),
    ("LayerMaskOffscrOffsetY", "INTEGER"),
    ("LayerOpacity", "INTEGER"),
    ("LayerComposite", "INTEGER"),
    ("LayerUsePaletteColor", "INTEGER"),
    ("LayerNoticeablePaletteColor", "INTEGER"),
    ("LayerPaletteRed", "INTEGER"),
    ("LayerPaletteGreen", "INTEGER"),
    ("LayerPaletteBlue", "INTEGER"),
    ("LayerFolder", "INTEGER"),
    ("LayerVisibility", "INTEGER"),
    ("LayerSelect", "INTEGER"),
    ("LayerNextIndex", "INTEGER"),
    ("LayerFirstChildIndex", "INTEGER"),
    ("LayerUuid", "TEXT"),
    ("LayerRenderMipmap", "INTEGER"),
    ("LayerLayerMaskMipmap", "INTEGER"),
    ("LayerRenderThumbnail", "INTEGER"),
    ("LayerLayerMaskThumbnail", "INTEGER"),
    ("DrawColorMainRed", "INTEGER"),
    ("DrawColorMainGreen", "INTEGER"),
    ("DrawColorMainBlue", "INTEGER"),
    ("DrawColorEnable", "INTEGER"),
    ("DrawToRenderOffscreenType", "INTEGER"),
    ("SpecialRenderType", "INTEGER"),
    ("DrawToRenderMipmapType", "INTEGER"),
    ("MoveOffsetAndExpandType", "INTEGER"),
    ("FixOffsetAndExpandType", "INTEGER"),
    ("RenderBoundForLayerMoveType", "INTEGER"),
    ("SetRenderThumbnailInfoType", "INTEGER"),
    ("DrawRenderThumbnailType", "INTEGER"),
    ("LayerColorTypeIndex", "INTEGER"),
    ("LayerColorTypeBlackChecked", "INTEGER"),
    ("LayerColorTypeWhiteChecked", "INTEGER"),
    ("OutputAttribute", "INTEGER"),
    ("VectorNormalStrokeIndex", "INTEGER"),
    ("SelectAreaLayerInfo", "INTEGER"),
    ("SelectAreaQuickMask", "INTEGER"),
    ("AnimationFolder", "INTEGER"),
    ("TimeLineLayerKeyFrameEnabled", "INTEGER"),
    ("TimeLineOriginalMipmap", "INTEGER"),
    ("TimeLineOriginalLayerOpacity", "INTEGER"),
    ("TimeLineRenderFixAspectRatio", "INTEGER"),
    ("TimeLineRenderOriginalLeft", "INTEGER"),
    ("TimeLineRenderOriginalTop", "INTEGER"),
    ("TimeLineRenderOriginalRight", "INTEGER"),
    ("TimeLineRenderOriginalBottom", "INTEGER"),
    ("TimeLineRenderExtentLeft", "INTEGER"),
    ("TimeLineRenderExtentTop", "INTEGER"),
    ("TimeLineRenderExtentRight", "INTEGER"),
    ("TimeLineRenderExtentBottom", "INTEGER"),
];

/// A selection layer's type bit (read: set beside the raster bit), and the Quick Mask's beside it
/// (read: the Quick Mask's type holds both).
const SELECTION_TYPE: i64 = 0x200;
const QUICK_MASK_TYPE: i64 = 0x400;

/// A layer row's column `name`'s place.
fn col(name: &str) -> usize {
    LAYER_COLUMNS.iter().position(|(n, _)| *n == name).unwrap_or(0)
}

/// A colour channel as the file keeps it: the byte repeated through 32 bits.
fn channel(v: f32) -> i64 {
    let b = (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    i64::from(b * 0x0101_0101)
}

/// How many levels a picture keeps: halved until its blocks make one, then once more (measured:
/// 3 for 300 × 200, 5 for 1600 × 1200).
fn level_count(w: u32, h: u32) -> u32 {
    let (mut w, mut h, mut n) = (w.max(1), h.max(1), 1);
    while w.div_ceil(BLOCK) > 1 || h.div_ceil(BLOCK) > 1 {
        w = (w / 2).max(1);
        h = (h / 2).max(1);
        n += 1;
    }
    n + 1
}

fn utf16_name(out: &mut Vec<u8>, name: &str) {
    let units: Vec<u16> = name.encode_utf16().collect();
    out.extend_from_slice(&(units.len() as u32).to_be_bytes());
    for u in units {
        out.extend_from_slice(&u.to_be_bytes());
    }
}

fn be32s(out: &mut Vec<u8>, values: &[u32]) {
    for v in values {
        out.extend_from_slice(&v.to_be_bytes());
    }
}

/// An offscreen's description: its size and blocks, its pixel format, what an unstored block
/// holds, and each block record's length.
fn attribute(plane: Plane, w: u32, h: u32, init: &[u32], sizes: &[u32]) -> Vec<u8> {
    let (bw, bh) = (w.div_ceil(BLOCK).max(1), h.div_ceil(BLOCK).max(1));
    let format: [u32; 16] = match plane {
        Plane::Colour => [33, 1, 4, 5, 65536, 4, 1024, 1, 256, 65536, 256, 256, 8, 8, 0, 0],
        Plane::Alpha => [1, 1, 0, 1, 0, 0, 0, 1, 256, 0, 256, 256, 8, 8, 0, 0],
        // read: a gray layer's levels, a black-and-white layer's full size (the bit marked)
        Plane::Gray => [17, 1, 1, 2, 65536, 1, 256, 1, 256, 65536, 256, 256, 8, 8, 0, 0],
        Plane::Mono => [17, 1, 1, 1, 8192, 1, 32, 1, 32, 65536, 256, 256, 8, 8, 1, 0],
    };
    let mut param = Vec::new();
    utf16_name(&mut param, "Parameter");
    be32s(&mut param, &[w, h, bw, bh]);
    be32s(&mut param, &format);
    let mut ini = Vec::new();
    utf16_name(&mut ini, "InitColor");
    be32s(&mut ini, init);
    let mut blocks = Vec::new();
    utf16_name(&mut blocks, "BlockSize");
    be32s(&mut blocks, &[12, sizes.len() as u32, 4]);
    be32s(&mut blocks, sizes);
    let mut out = Vec::new();
    be32s(&mut out, &[16, param.len() as u32, ini.len() as u32, blocks.len() as u32]);
    out.extend(param);
    out.extend(ini);
    out.extend(blocks);
    out
}

/// Adler-32 of `data`.
fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &x in chunk {
            a += u32::from(x);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

/// One block's record (its pixels `unpacked`, if any) and its checksum.
#[cfg(test)]
fn block_record(index: u32, unpacked_len: usize, unpacked: Option<&[u8]>) -> (Vec<u8>, u32) {
    let packed = unpacked.map(pack);
    record_of(index, unpacked_len, packed.as_deref())
}

/// A block's pixels packed as its record keeps them.
fn pack(unpacked: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(unpacked, 1)
}

/// One block's record (its pixels `packed` by [`pack`], if any) and its checksum.
fn record_of(index: u32, unpacked_len: usize, packed: Option<&[u8]>) -> (Vec<u8>, u32) {
    let mut body = Vec::new();
    utf16_name(&mut body, "BlockDataBeginChunk");
    be32s(&mut body, &[index, unpacked_len as u32, BLOCK, BLOCK, u32::from(packed.is_some())]);
    let mut sum = 0;
    if let Some(z) = packed {
        let mut le = (z.len() as u32).to_le_bytes().to_vec();
        body.extend_from_slice(&(z.len() as u32 + 4).to_be_bytes());
        body.extend_from_slice(&le);
        body.extend_from_slice(z);
        le.extend_from_slice(z);
        sum = adler32(&le);
    }
    utf16_name(&mut body, "BlockDataEndChunk");
    let mut rec = ((body.len() + 4) as u32).to_be_bytes().to_vec();
    rec.extend(body);
    (rec, sum)
}

/// A data chunk's payload of `blocks` (each unpacked, or none) and each record's length; the
/// blocks packed on several threads at once.
fn block_stream(blocks: &[Option<Vec<u8>>], unpacked_len: usize) -> (Vec<u8>, Vec<u32>) {
    let packed = crate::par::map(blocks, |b| b.as_deref().map(pack));
    let records = packed.iter().enumerate().map(|(i, z)| record_of(i as u32, unpacked_len, z.as_deref()));
    // (each block's record is some hundred bytes more than it)
    let room = packed.iter().flatten().map(Vec::len).sum::<usize>() + 160 * blocks.len() + 256;
    stream_of(records, blocks.len(), room)
}

/// [`block_stream`] as it was, one block after another: what it is checked against.
#[cfg(test)]
fn block_stream_long(blocks: &[Option<Vec<u8>>], unpacked_len: usize) -> (Vec<u8>, Vec<u32>) {
    let records = blocks.iter().enumerate().map(|(i, b)| block_record(i as u32, unpacked_len, b.as_deref()));
    stream_of(records, blocks.len(), 0)
}

/// A data chunk's payload of `n` block records and their checksums, and each record's length; `room`:
/// about how many bytes it will be.
fn stream_of(records: impl Iterator<Item = (Vec<u8>, u32)>, n: usize, room: usize) -> (Vec<u8>, Vec<u32>) {
    let mut out = Vec::with_capacity(room);
    let mut sizes = Vec::with_capacity(n);
    let mut sums = Vec::with_capacity(n);
    for (rec, sum) in records {
        sizes.push(rec.len() as u32);
        sums.push(sum);
        out.extend(rec);
    }
    utf16_name(&mut out, "BlockStatus");
    be32s(&mut out, &[12, n as u32, 4]);
    be32s(&mut out, &vec![1; n]);
    utf16_name(&mut out, "BlockCheckSum");
    be32s(&mut out, &[12, n as u32, 4]);
    be32s(&mut out, &sums);
    (out, sizes)
}

/// A picture's blocks, row by row, each made by `block` from its column and row (several at
/// once).
fn blocks_of(r: &Raster, block: impl Fn(u32, u32) -> Option<Vec<u8>> + Sync) -> Vec<Option<Vec<u8>>> {
    let (bw, bh) = (r.width().div_ceil(BLOCK).max(1), r.height().div_ceil(BLOCK).max(1));
    let at: Vec<(u32, u32)> = (0..bh).flat_map(|by| (0..bw).map(move |bx| (bx, by))).collect();
    crate::par::map(&at, |&(bx, by)| block(bx, by))
}

/// The tiles of `r` on its block at column `bx`, row `by`, row by row, looked at in passing.
fn block_tiles(r: &Raster, bx: u32, by: u32) -> Vec<Option<Reading<'_>>> {
    const _: () = assert!(BLOCK.is_multiple_of(TILE));
    const ACROSS: u32 = BLOCK / TILE;
    let at = (0..ACROSS * ACROSS).map(|k| (bx * ACROSS + k % ACROSS, by * ACROSS + k / ACROSS));
    at.map(|(tx, ty)| r.tile(tx, ty).map(|t| t.px.read())).collect()
}

/// The row of pixels a block's row `y` reads from `r`'s `tiles` there ([`block_tiles`]): each tile's part
/// of it (none where the tile isn't stored) with the column its first pixel is at.
fn block_row<'a>(
    r: &Raster,
    tiles: &'a [Option<Reading<'a>>],
    bx: u32,
    by: u32,
    y: u32,
) -> impl Iterator<Item = (u32, &'a [[u8; 4]])> {
    let cy = by * BLOCK + y;
    (0..BLOCK / TILE).filter_map(move |k| {
        let x = k * TILE;
        let cx = bx * BLOCK + x;
        if cy >= r.height() || cx >= r.width() {
            return None;
        }
        let tile = tiles.get((y / TILE * (BLOCK / TILE) + k) as usize)?.as_ref()?;
        let from = ((cy % TILE) * TILE * 4) as usize;
        let row = tile.get(from..from + (TILE * 4) as usize)?.as_chunks::<4>().0;
        Some((x, row.get(..(r.width() - cx).min(TILE) as usize)?))
    })
}

/// The colour blocks of a picture (premultiplied RGBA): opacity plane, then blue, green, red
/// and a spare byte, straight; a block with nothing painted is none.
fn colour_blocks(r: &Raster) -> Vec<Option<Vec<u8>>> {
    blocks_of(r, |bx, by| {
        let tiles = block_tiles(r, bx, by);
        let mut data = vec![0u8; COLOUR_BLOCK];
        let mut any = false;
        for y in 0..BLOCK {
            for (x0, row) in block_row(r, &tiles, bx, by, y) {
                for (x, &[pr, pg, pb, a]) in (x0..).zip(row) {
                    if a == 0 {
                        continue;
                    }
                    any = true;
                    let un = |c: u8| ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
                    let k = (y * BLOCK + x) as usize;
                    if let Some(s) = data.get_mut(k) {
                        *s = a;
                    }
                    let at = ALPHA_BLOCK + k * 4;
                    if let Some(s) = data.get_mut(at..at + 4) {
                        s.copy_from_slice(&[un(pb), un(pg), un(pr), 0]);
                    }
                }
            }
        }
        any.then_some(data)
    })
}

/// A mask's blocks: 255 where it shows; a block showing everything is none (the offscreen's
/// unstored blocks show).
fn mask_blocks(hidden: &Raster) -> Vec<Option<Vec<u8>>> {
    blocks_of(hidden, |bx, by| {
        let tiles = block_tiles(hidden, bx, by);
        let mut data = vec![255u8; ALPHA_BLOCK];
        let mut any = false;
        for y in 0..BLOCK {
            for (x0, row) in block_row(hidden, &tiles, bx, by, y) {
                for (x, p) in (x0..).zip(row) {
                    let hide = p[3];
                    if hide > 0 {
                        any = true;
                        if let Some(s) = data.get_mut((y * BLOCK + x) as usize) {
                            *s = 255 - hide;
                        }
                    }
                }
            }
        }
        any.then_some(data)
    })
}

/// [`colour_blocks`] as it was, a pixel at a time: what it is checked against.
#[cfg(test)]
fn colour_blocks_long(r: &Raster) -> Vec<Option<Vec<u8>>> {
    let (w, h) = (r.width(), r.height());
    let (bw, bh) = (w.div_ceil(BLOCK).max(1), h.div_ceil(BLOCK).max(1));
    let mut out = Vec::with_capacity((bw * bh) as usize);
    for by in 0..bh {
        for bx in 0..bw {
            let mut data = vec![0u8; COLOUR_BLOCK];
            let mut any = false;
            for y in 0..BLOCK {
                for x in 0..BLOCK {
                    let (cx, cy) = (bx * BLOCK + x, by * BLOCK + y);
                    if cx >= w || cy >= h {
                        continue;
                    }
                    let [pr, pg, pb, a] = r.pixel(cx, cy);
                    if a == 0 {
                        continue;
                    }
                    any = true;
                    let un = |c: u8| ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
                    let k = (y * BLOCK + x) as usize;
                    if let Some(s) = data.get_mut(k) {
                        *s = a;
                    }
                    let at = ALPHA_BLOCK + k * 4;
                    if let Some(s) = data.get_mut(at..at + 4) {
                        s.copy_from_slice(&[un(pb), un(pg), un(pr), 0]);
                    }
                }
            }
            out.push(any.then_some(data));
        }
    }
    out
}

/// [`mask_blocks`] as it was, a pixel at a time: what it is checked against.
#[cfg(test)]
fn mask_blocks_long(hidden: &Raster) -> Vec<Option<Vec<u8>>> {
    let (w, h) = (hidden.width(), hidden.height());
    let (bw, bh) = (w.div_ceil(BLOCK).max(1), h.div_ceil(BLOCK).max(1));
    let mut out = Vec::with_capacity((bw * bh) as usize);
    for by in 0..bh {
        for bx in 0..bw {
            let mut data = vec![255u8; ALPHA_BLOCK];
            let mut any = false;
            for y in 0..BLOCK {
                for x in 0..BLOCK {
                    let (cx, cy) = (bx * BLOCK + x, by * BLOCK + y);
                    if cx >= w || cy >= h {
                        continue;
                    }
                    let hide = hidden.pixel(cx, cy)[3];
                    if hide > 0 {
                        any = true;
                        if let Some(s) = data.get_mut((y * BLOCK + x) as usize) {
                            *s = 255 - hide;
                        }
                    }
                }
            }
            out.push(any.then_some(data));
        }
    }
    out
}

/// What an offscreen's unstored blocks hold: clear (pictures), shown (masks), the paper's.
#[derive(Clone, Copy)]
enum Init {
    Clear,
    Shown,
    Paper,
    /// A fill layer's colour (its blue, green and red words).
    Fill([u32; 3]),
}

impl Init {
    fn words(self) -> Vec<u32> {
        match self {
            Init::Clear => vec![20, 0, 0, 0, 4],
            Init::Shown => vec![20, 1, 0xFFFF_FFFF, 0, 4],
            Init::Paper => vec![20, 1, 0xFFFF_FFFF, 4, 4, 0, 0, 0, 0],
            // read: a fill layer's unstored blocks its colour (blue, green, red, then 0)
            Init::Fill([b, g, r]) => vec![20, 1, 0xFFFF_FFFF, 4, 4, b, g, r, 0],
        }
    }
}

impl Writer {
    /// An offscreen of `w` × `h` for layer `layer`, its blocks stored in a chunk when given.
    fn offscreen(
        &mut self,
        layer: i64,
        plane: Plane,
        w: u32,
        h: u32,
        init: Init,
        blocks: Option<Vec<Option<Vec<u8>>>>,
    ) -> i64 {
        let id = self.ids.take("Offscreen");
        let name = self.ids.chunk_name();
        let count = (w.div_ceil(BLOCK).max(1) * h.div_ceil(BLOCK).max(1)) as usize;
        let sizes = match blocks {
            Some(b) => {
                let (payload, sizes) = block_stream(&b, plane.block_len());
                self.chunks.push((name.clone(), payload));
                sizes
            }
            None => vec![EMPTY_RECORD; count],
        };
        let attr = attribute(plane, w, h, &init.words(), &sizes);
        self.offscreens.push(vec![
            Value::Int(id),
            Value::Int(id),
            Value::Int(1),
            Value::Int(layer),
            Value::Blob(attr),
            Value::Blob(name.into_bytes()),
        ]);
        id
    }

    /// A picture's levels (the full-size one's blocks stored when given); its pyramid's id.
    fn pyramid(&mut self, layer: i64, plane: Plane, init: Init, full: Option<Vec<Option<Vec<u8>>>>) -> i64 {
        self.pyramid_of((self.width, self.height), layer, plane, init, full)
    }

    /// [`Writer::pyramid`] of a picture of another size than the canvas's.
    fn pyramid_of(
        &mut self,
        (width, height): (u32, u32),
        layer: i64,
        plane: Plane,
        init: Init,
        full: Option<Vec<Option<Vec<u8>>>>,
    ) -> i64 {
        let n = level_count(width, height);
        let infos: Vec<i64> = (0..n).map(|_| self.ids.take("MipmapInfo")).collect();
        let mut full = full;
        for (k, &info) in infos.iter().enumerate() {
            let (w, h) = ((width >> k).max(1), (height >> k).max(1));
            // a black-and-white picture's smaller levels are gray (read)
            let level = if k > 0 && plane == Plane::Mono { Plane::Gray } else { plane };
            let off = self.offscreen(layer, level, w, h, init, if k == 0 { full.take() } else { None });
            let next = infos.get(k + 1).copied().unwrap_or(0);
            self.infos.push(vec![
                Value::Int(info),
                Value::Int(info),
                Value::Int(1),
                Value::Int(layer),
                Value::Real(100.0 / f64::from(1u32 << k)),
                Value::Int(off),
                Value::Int(next),
            ]);
        }
        let id = self.ids.take("Mipmap");
        self.mipmaps.push(vec![
            Value::Int(id),
            Value::Int(id),
            Value::Int(1),
            Value::Int(layer),
            Value::Int(i64::from(n)),
            Value::Int(infos.first().copied().unwrap_or(0)),
        ]);
        id
    }

    /// A layer's thumbnail (512 × 512, its blocks clear and marked to be drawn again).
    fn thumbnail(&mut self, layer: i64, paper: Option<Rgba>) -> i64 {
        let off = self.offscreen(layer, Plane::Colour, 512, 512, Init::Clear, Some(vec![None; 4]));
        let id = self.ids.take("LayerThumbnail");
        let mut row = vec![Value::Int(id), Value::Int(id), Value::Int(1), Value::Int(layer)];
        // the refresh counters: higher than the app's own, so it draws the thumbnail again
        row.extend((0..14).map(|_| Value::Int(50)));
        let (use_colour, colour) = match paper {
            Some(c) => (1, [channel(c.r), channel(c.g), channel(c.b)]),
            None => (0, [0, 0, 0]),
        };
        row.extend([
            Value::Int(0),
            Value::Int(-1),
            Value::Int(i64::from(self.width)),
            Value::Int(i64::from(self.height)),
            Value::Int(use_colour),
            Value::Int(colour[0]),
            Value::Int(colour[1]),
            Value::Int(colour[2]),
            Value::Int(0),
            Value::Int(0),
            Value::Int(0),
            Value::Int(off),
            Value::Int(0),
            Value::Int(1),
            Value::Int(1),
            Value::Int(0),
            Value::Int(1),
            Value::Int(1),
            Value::Int(1),
            Value::Int(0x8000_0000),
            Value::Int(0x8000_0000),
            Value::Int(0),
            Value::Int(0x8000_0000),
            Value::Int(1),
            Value::Int(1),
        ]);
        self.thumbs.push(row);
        id
    }

    /// A row for the layer table with its settings, ids and links filled in later.
    fn layer_row(&mut self, id: i64, name: &str, kind: i64) -> Vec<Value> {
        let mut row = vec![Value::Null; LAYER_COLUMNS.len()];
        let uuid = self.ids.uuid();
        let mut set = |c: &str, v: Value| {
            if let Some(slot) = row.get_mut(col(c)) {
                *slot = v;
            }
        };
        set("_PW_ID", Value::Int(id));
        set("MainId", Value::Int(id));
        set("CanvasId", Value::Int(1));
        set("LayerName", Value::Text(name.to_owned()));
        set("LayerType", Value::Int(kind));
        for c in [
            "LayerLock",
            "LayerClip",
            "LayerMasking",
            "LayerOffsetX",
            "LayerOffsetY",
            "LayerRenderOffscrOffsetX",
            "LayerRenderOffscrOffsetY",
            "LayerMaskOffsetX",
            "LayerMaskOffsetY",
            "LayerMaskOffscrOffsetX",
            "LayerMaskOffscrOffsetY",
            "LayerComposite",
            "LayerUsePaletteColor",
            "LayerNoticeablePaletteColor",
            "LayerPaletteRed",
            "LayerPaletteGreen",
            "LayerPaletteBlue",
            "LayerFolder",
            "LayerSelect",
            "LayerNextIndex",
            "LayerFirstChildIndex",
            "LayerLayerMaskMipmap",
            "LayerLayerMaskThumbnail",
        ] {
            set(c, Value::Int(0));
        }
        set("LayerOpacity", Value::Int(256));
        set("LayerVisibility", Value::Int(1));
        set("LayerUuid", Value::Text(uuid));
        row
    }

    /// Writes `layers` (bottom to top) under folder row `parent`; returns the first one's id.
    fn layer_list(&mut self, doc: &Document, layers: &[Layer]) -> i64 {
        let mut ids = Vec::new();
        for l in layers {
            ids.push(self.layer(doc, l));
        }
        // each layer's next sibling
        for pair in ids.windows(2) {
            if let [a, b] = pair
                && let Some(row) = self.layers.iter_mut().find(|r| r.get(col("MainId")) == Some(&Value::Int(*a)))
                && let Some(slot) = row.get_mut(col("LayerNextIndex"))
            {
                *slot = Value::Int(*b);
            }
        }
        ids.first().copied().unwrap_or(0)
    }

    /// Writes layer `l` (a folder with what it holds); returns its id.
    fn layer(&mut self, doc: &Document, l: &Layer) -> i64 {
        // a layer of the file read, still as it was: its rows as the file had them
        if let Some(main) = self.kept_layer(doc, l) {
            return main;
        }
        // one changed since: written anew under its old number and id string
        let changed = self.changed_layer(l);
        let id = changed.as_ref().map_or_else(|| self.ids.take("Layer"), |c| c.0);
        let folder = l.kind == LayerKind::Folder;
        let lines = l.kind == LayerKind::Vector;
        // text and balloon layers are drawn from what they keep; a frame folder's mask from its
        // frames (its type without the mask bit, as the app's)
        let texts = matches!(l.kind, LayerKind::Text | LayerKind::Balloon);
        // an image material's picture the app draws again from its own picture and placing
        let material = l.kind == LayerKind::Image && l.material.is_some();
        // a fill or gradient layer: its colour or gradient in its settings, its picture never stored
        let fill = l.kind == LayerKind::Fill;
        let gradient = l.kind == LayerKind::Gradient && l.gradient.is_some();
        let frame = folder && l.frame.is_some();
        let masked = l.mask.is_some() && !frame;
        // a vector layer's type has no raster bit (as the app's files)
        // a layer whose keyframes are on (measured: its type without the raster bit)
        let keys = doc.animation.iter().flat_map(|a| &a.timelines).find_map(|t| t.keys(l.id));
        let keyed = !folder && keys.is_some();
        let kind = if folder || lines || texts || material || fill || gradient || keyed { 0 } else { 1 }
            + if masked { 2 } else { 0 };
        let selection = l.selection && !folder && !lines && !texts;
        let quick = selection && self.quick_mask == Some(l.id);
        let kind = if selection { kind | SELECTION_TYPE } else { kind };
        let kind = if quick { kind | QUICK_MASK_TYPE } else { kind };
        let mut row = self.layer_row(id, kinds::file_name(l), kind);
        if let Some((_, u)) = changed.filter(|c| !c.1.is_empty())
            && let Some(slot) = row.get_mut(col("LayerUuid"))
        {
            *slot = Value::Text(u);
        }
        // (an animation's tracks name the layer by it)
        if let Some(Value::Text(u)) = row.get(col("LayerUuid")) {
            self.uuids.insert(l.id, u.clone());
        }
        let set = |row: &mut Vec<Value>, c: &str, v: i64| {
            if let Some(slot) = row.get_mut(col(c)) {
                *slot = Value::Int(v);
            }
        };
        set(&mut row, "LayerOpacity", (l.opacity.clamp(0.0, 1.0) * 256.0).round() as i64);
        set(
            &mut row,
            "LayerComposite",
            match l.blend {
                LayerBlend::Through => THROUGH,
                LayerBlend::Mode(m) => i64::from(m.code()),
            },
        );
        set(&mut row, "LayerClip", i64::from(l.clip));
        set(&mut row, "LayerLock", i64::from(l.locked) | if l.lock_alpha { 16 } else { 0 });
        if let Some(c) = l.palette {
            // each channel's 8 bits repeated through the column's 32 (white 0xFFFFFFFF)
            let channel = |shift: u32| i64::from((c >> shift) & 0xFF) * 0x0101_0101;
            set(&mut row, "LayerUsePaletteColor", 1);
            set(&mut row, "LayerPaletteRed", channel(16));
            set(&mut row, "LayerPaletteGreen", channel(8));
            set(&mut row, "LayerPaletteBlue", channel(0));
        }
        let mask_on = l.mask.as_ref().is_some_and(|m| m.enabled);
        set(&mut row, "LayerVisibility", i64::from(l.visible) | if mask_on { 2 } else { 0 });
        let linked = l.mask.as_ref().is_some_and(|m| m.linked);
        set(&mut row, "LayerSelect", if linked { 256 } else { 0 });
        set(&mut row, "LayerMasking", if folder { 32 } else { 0 } | i64::from(masked));
        if l.draft {
            set(&mut row, "OutputAttribute", 1);
        }
        if selection {
            // read: a selection layer's marks (the Quick Mask's 1 beside them), its output
            // attribute 2 and its layer colour; other layers leave the two selection columns empty
            set(&mut row, "OutputAttribute", 2);
            set(&mut row, "SelectAreaLayerInfo", 1);
            set(&mut row, "SelectAreaQuickMask", i64::from(quick));
            let c = l.colour.main;
            set(&mut row, "DrawColorEnable", 1);
            set(&mut row, "DrawColorMainRed", channel(c.r));
            set(&mut row, "DrawColorMainGreen", channel(c.g));
            set(&mut row, "DrawColorMainBlue", channel(c.b));
        }
        if folder {
            set(&mut row, "LayerFolder", 1);
            if l.anim_folder {
                set(&mut row, "AnimationFolder", 1);
            }
            let render = self.pyramid(id, Plane::Colour, Init::Clear, None);
            set(&mut row, "LayerRenderMipmap", render);
            let thumb = self.thumbnail(id, None);
            set(&mut row, "LayerRenderThumbnail", thumb);
            if let Some(k) = keys {
                // (GUESS: marked as a layer's row is, less the pixels it hasn't)
                for (c, v) in anim::key_columns(doc, k) {
                    set(&mut row, c, v);
                }
            }
        } else {
            // the expression colour by its list index; Black and White on unless switched off
            let (black, white) = match l.expression {
                Expression::Mono { black, white, .. } => (black, white),
                _ => (true, true),
            };
            set(&mut row, "LayerColorTypeIndex", l.expression.index() as i64);
            set(&mut row, "LayerColorTypeBlackChecked", i64::from(black));
            set(&mut row, "LayerColorTypeWhiteChecked", i64::from(white));
            let mut picture = own_picture(doc, l);
            // what it keeps past the canvas's edges goes along, its picture reaching as far (a layer with
            // keyframes aside: `losses` tells that)
            if l.kind == LayerKind::Raster
                && keys.is_none()
                && let Some((whole, x, y)) = reaching(&picture)
            {
                picture = whole;
                set(&mut row, "LayerRenderOffscrOffsetX", i64::from(x));
                set(&mut row, "LayerRenderOffscrOffsetY", i64::from(y));
            }
            let size = (picture.width(), picture.height());
            // a text's picture the app draws again (none stored, as the app's); a gray or black
            // and white layer's in its own planes
            let render = match l.expression {
                _ if texts || material || gradient => self.pyramid(id, Plane::Colour, Init::Clear, None),
                _ if fill => {
                    let c = l.fill;
                    let init = Init::Fill([fills::word(c.b), fills::word(c.g), fills::word(c.r)]);
                    self.pyramid(id, Plane::Colour, init, None)
                }
                Expression::Grey => self.pyramid_of(
                    size,
                    id,
                    Plane::Gray,
                    Init::Clear,
                    Some(planes::gray_blocks(&picture, l.expression)),
                ),
                Expression::Mono { .. } => self.pyramid_of(
                    size,
                    id,
                    Plane::Mono,
                    Init::Clear,
                    Some(planes::mono_blocks(&picture, l.expression)),
                ),
                Expression::Colour => {
                    self.pyramid_of(size, id, Plane::Colour, Init::Clear, Some(colour_blocks(&picture)))
                }
            };
            set(&mut row, "LayerRenderMipmap", render);
            if let Some(k) = keys {
                // its pixels before the keys move them, the output frame and where it is drawn
                // (measured), its own opacity
                let original = self.pyramid(id, Plane::Colour, Init::Clear, Some(colour_blocks(&picture)));
                for (c, v) in anim::key_columns(doc, k) {
                    set(&mut row, c, v);
                }
                let b = picture.painted_bounds();
                for (c, v) in [
                    ("TimeLineOriginalMipmap", original),
                    ("TimeLineRenderExtentLeft", i64::from(b.x0)),
                    ("TimeLineRenderExtentTop", i64::from(b.y0)),
                    ("TimeLineRenderExtentRight", i64::from(b.x1)),
                    ("TimeLineRenderExtentBottom", i64::from(b.y1)),
                ] {
                    set(&mut row, c, v);
                }
            }
            let thumb = self.thumbnail(id, None);
            set(&mut row, "LayerRenderThumbnail", thumb);
            if lines {
                // its lines in a vector list beside the picture they draw
                set(&mut row, "DrawToRenderOffscreenType", 10);
                let list = self.vector_list(id, l);
                set(&mut row, "VectorNormalStrokeIndex", list);
            }
        }
        // a text, a balloon or a frame folder's own columns, effects and layer colour
        self.kind_columns(doc, l, id, &mut row);
        if l.reference {
            self.extra.entry(id).or_default().push((REFERENCE, "INTEGER", Value::Int(1)));
        }
        self.carry_settings(l, id, &mut row);
        if let Some(m) = l.mask.as_ref().filter(|_| !frame) {
            let past = if keys.is_none() { reaching(&m.hidden) } else { None };
            if let Some((_, x, y)) = &past {
                set(&mut row, "LayerMaskOffscrOffsetX", i64::from(*x));
                set(&mut row, "LayerMaskOffscrOffsetY", i64::from(*y));
            }
            let hidden = past.as_ref().map_or(&m.hidden, |(whole, _, _)| whole);
            let size = (hidden.width(), hidden.height());
            let mask = self.pyramid_of(size, id, Plane::Alpha, Init::Shown, Some(mask_blocks(hidden)));
            set(&mut row, "LayerLayerMaskMipmap", mask);
            let thumb = self.thumbnail(id, None);
            set(&mut row, "LayerLayerMaskThumbnail", thumb);
        }
        self.layers.push(row);
        if folder {
            let first = self.layer_list(doc, &l.children);
            if let Some(row) = self.layers.iter_mut().find(|r| r.get(col("MainId")) == Some(&Value::Int(id)))
                && let Some(slot) = row.get_mut(col("LayerFirstChildIndex"))
            {
                *slot = Value::Int(first);
            }
        }
        id
    }
}

impl Writer {
    /// The vector list of layer `l` (row `layer`): each line's record, with a brush style of its
    /// anti-aliasing, hardness, density and dynamics; the list's MainId.
    fn vector_list(&mut self, layer: i64, l: &Layer) -> i64 {
        let mut data = Vec::new();
        for line in &l.strokes {
            let style = vector::Style::of(&line.settings);
            let n = match self.styles.iter().position(|s| *s == style) {
                Some(i) => i + 1,
                None => {
                    self.styles.push(style);
                    self.styles.len()
                }
            };
            if let Some(r) = vector::record(line, self.style_base + n as u32) {
                data.extend(r);
            }
        }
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
}

/// A round brush style row of the file (number `n`, the next `next`, none: 0) for style `st`: its
/// anti-aliasing, hardness, density and the dynamics of its size, opacity and density (`graph`
/// numbering their graphs); every other column as the app's own plain styles hold it (the other
/// effectors with nothing on, no pattern, texture, spray or colour change).
fn style_row(n: i64, next: i64, st: &vector::Style, graph: &mut dyn FnMut(&Curve) -> u32) -> Vec<Value> {
    let (int, real) = (Value::Int, Value::Real);
    let on = || Value::Blob(1u32.to_be_bytes().to_vec());
    let off = || Value::Blob(0u32.to_be_bytes().to_vec());
    let share = |v: f32| (f64::from(v) / 100.0).clamp(0.0, 1.0);
    let size = Value::Blob(vector::effector_blob_with(&st.size, st.size_in_out, graph));
    let opacity = Value::Blob(vector::effector_blob(&st.opacity, graph));
    let density = Value::Blob(vector::effector_blob_with(&st.density, st.density_in_out, graph));
    vec![
        int(n),
        int(n),
        int(1),
        int(next),
        int(116_224),
        real(0.0),
        size,
        opacity,
        real(share(st.flow)),
        density,
        int(i64::from(st.anti_aliasing.code())),
        int(0),
        real(share(st.hardness)),
        real(1.0),
        off(),
        int(2),
        real(1.0),
        on(),
        real(0.0),
        real(0.0),
        int(1),
        real(1.0),
        int(1),
        real(1.0),
        int(0),
        int(0),
        int(1),
        int(0),
        int(0),
        int(0),
        real(1.0),
        real(0.0),
        real(0.0),
        real(0.0),
        real(0.0),
        real(0.0),
        real(1.0),
        off(),
        int(0),
        int(0),
        real(1.0),
        off(),
        real(1.0),
        off(),
        real(0.0),
        int(0),
        int(0),
        int(0),
        real(0.0),
        off(),
        real(0.0),
        off(),
        real(0.0),
        off(),
        real(0.0),
        off(),
        real(0.0),
        off(),
        int(1),
        int(0),
        real(1.0),
        off(),
        real(1.0),
        off(),
        real(1.0),
        int(0),
        int(0),
        int(0),
        real(1.0),
        real(0.0),
        real(0.0),
        real(0.0),
        real(1.0),
        real(0.0),
    ]
}

/// The fill style table's columns, as the app's files lay them out.
const FILL_COLUMNS: &[(&str, &str)] = &[
    ("_PW_ID", "INTEGER"),
    ("MainId", "INTEGER"),
    ("CanvasId", "INTEGER"),
    ("NextIndex", "INTEGER"),
    ("StyleFlag", "INTEGER"),
    ("AntiAlias", "INTEGER"),
    ("CompositeMode", "INTEGER"),
    ("TextureDensity", "REAL"),
];

/// The effector graph table's columns (GUESS: their order; the app reads them by name).
const GRAPH_COLUMNS: &[(&str, &str)] = &[
    ("_PW_ID", "INTEGER"),
    ("MainId", "INTEGER"),
    ("CanvasId", "INTEGER"),
    ("NextIndex", "INTEGER"),
    ("ControlNumber", "INTEGER"),
    ("ControlDataSize", "INTEGER"),
    ("ControlPoints", "BLOB"),
];

/// The brush style table's columns, as the app's files lay them out.
const STYLE_COLUMNS: &[(&str, &str)] = &[
    ("_PW_ID", "INTEGER"),
    ("MainId", "INTEGER"),
    ("CanvasId", "INTEGER"),
    ("NextIndex", "INTEGER"),
    ("StyleFlag", "INTEGER"),
    ("PenRadius", "REAL"),
    ("SizeEffector", "BLOB"),
    ("OpacityEffector", "BLOB"),
    ("FlowBase", "REAL"),
    ("FlowEffector", "BLOB"),
    ("AntiAlias", "INTEGER"),
    ("MipmapIndexToPlot", "INTEGER"),
    ("Hardness", "REAL"),
    ("IntervalBase", "REAL"),
    ("IntervalEffector", "BLOB"),
    ("AutoIntervalType", "INTEGER"),
    ("ThicknessBase", "REAL"),
    ("ThicknessEffector", "BLOB"),
    ("RotationBase", "REAL"),
    ("RotationInSprayBase", "REAL"),
    ("RotationEffector", "INTEGER"),
    ("RotationRandom", "REAL"),
    ("RotationEffectorInSpray", "INTEGER"),
    ("RotationRandomInSpray", "REAL"),
    ("PatternStyle", "INTEGER"),
    ("CompositeMode", "INTEGER"),
    ("DualCompositeMode", "INTEGER"),
    ("TexturePattern", "INTEGER"),
    ("TextureFlag", "INTEGER"),
    ("TextureComposite", "INTEGER"),
    ("TextureScale", "REAL"),
    ("TextureRotate", "REAL"),
    ("TextureOffsetX", "REAL"),
    ("TextureOffsetY", "REAL"),
    ("TextureBrightness", "REAL"),
    ("TextureContrast", "REAL"),
    ("TextureDensityBase", "REAL"),
    ("TextureDensityEffector", "BLOB"),
    ("UseWaterColor", "INTEGER"),
    ("WaterColorType", "INTEGER"),
    ("MixColorBase", "REAL"),
    ("MixColorEffector", "BLOB"),
    ("MixAlphaBase", "REAL"),
    ("MixAlphaEffector", "BLOB"),
    ("ColorExtension", "REAL"),
    ("BrushColorMixingMode", "INTEGER"),
    ("BrushLMSLinearity", "INTEGER"),
    ("BlurKind", "INTEGER"),
    ("BlurBase", "REAL"),
    ("BlurEffector", "BLOB"),
    ("SubColorBase", "REAL"),
    ("SubColorEffector", "BLOB"),
    ("HueChangeBase", "REAL"),
    ("HueChangeEffector", "BLOB"),
    ("SaturationChangeBase", "REAL"),
    ("SaturationChangeEffector", "BLOB"),
    ("ValueChangeBase", "REAL"),
    ("ValueChangeEffector", "BLOB"),
    ("ChangeDrawColorTarget", "INTEGER"),
    ("SprayFlag", "INTEGER"),
    ("SpraySizeBase", "REAL"),
    ("SpraySizeEffector", "BLOB"),
    ("SprayDensityBase", "REAL"),
    ("SprayDensityEffector", "BLOB"),
    ("SprayBias", "REAL"),
    ("FixedSpray", "INTEGER"),
    ("WaterEdgeFlag", "INTEGER"),
    ("WaterEdgeStyle", "INTEGER"),
    ("WaterEdgeRadius", "REAL"),
    ("WaterEdgeAlphaPower", "REAL"),
    ("WaterEdgeValuePower", "REAL"),
    ("WaterEdgeBlur", "REAL"),
    ("WaterEdgeStrength", "REAL"),
    ("WaterEdgeVividness", "REAL"),
];

/// A layer's own picture (premultiplied, the document's size): its pixels, a fill's or a
/// gradient's colours; its mask kept apart.
fn own_picture(doc: &Document, l: &Layer) -> Raster {
    match l.kind {
        LayerKind::Fill | LayerKind::Gradient => {
            let mut r = Raster::new(doc.width, doc.height);
            for y in 0..doc.height {
                for x in 0..doc.width {
                    let px = match l.kind {
                        LayerKind::Fill => {
                            let c = l.fill;
                            [c.r * c.a, c.g * c.a, c.b * c.a, c.a]
                        }
                        _ => l.gradient.as_ref().map_or([0.0; 4], |g| g.layer_at(x, y)),
                    };
                    if px[3] > 0.0 {
                        r.set_pixel(x, y, px.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
                    }
                }
            }
            r
        }
        _ => l.pixels.clone(),
    }
}

/// The picture a `.clip` file keeps of itself (its preview, a PNG), when it has one.
pub fn preview_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let db = description(bytes)?;
    let t = Rows::of(&db, "CanvasPreview");
    let row = t.rows.first()?;
    t.get(row, "ImageData").and_then(Value::as_bytes).map(<[u8]>::to_vec)
}

/// A `.clip` file's canvas in pixels, without reading its layers.
pub fn canvas_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let canvas = Rows::of(&description(bytes)?, "Canvas");
    let c = canvas.rows.first()?;
    let per_unit = canvas_unit(&canvas, c);
    let px = |name: &str| (canvas.real(c, name) * per_unit).round().max(1.0) as u32;
    Some((px("CanvasWidth"), px("CanvasHeight")))
}

/// The names of a `.clip` file's layer comps, in their order, without reading its layers.
pub fn comp_names(bytes: &[u8]) -> Vec<String> {
    description(bytes).map_or_else(Vec::new, |db| comps::names(&db))
}

/// How many pixels the unit a canvas's size is kept in has.
fn canvas_unit(canvas: &Rows, c: &[Value]) -> f64 {
    let dpi = canvas.real(c, "CanvasResolution").max(1.0);
    match canvas.int(c, "CanvasUnit") {
        1 => dpi / 2.54,
        2 => dpi / 25.4,
        3 => dpi,
        5 => dpi / 72.0,
        _ => 1.0,
    }
}

/// The database a `.clip` file describes itself in.
fn description(bytes: &[u8]) -> Option<sqlite::Database<'_>> {
    if !is_clip(bytes) {
        return None;
    }
    let first = bytes.get(16..24).and_then(|b| b.try_into().ok()).map_or(24, u64::from_be_bytes);
    let mut at = usize::try_from(first).ok().filter(|f| (24..bytes.len()).contains(f)).unwrap_or(24);
    while let (Some(tag), Some(len)) = (bytes.get(at..at + 8), bytes.get(at + 8..at + 16)) {
        let len = usize::try_from(u64::from_be_bytes(len.try_into().ok()?)).ok()?;
        let body = bytes.get(at + 16..(at + 16).saturating_add(len))?;
        if tag == b"CHNKSQLi" {
            return sqlite::open(body);
        }
        at += 16 + len;
    }
    None
}

/// The preview the file opens with: the picture halved until it fits 2048 pixels, as PNG.
fn preview(doc: &Document) -> (u32, u32, Vec<u8>) {
    let picture = crate::files::flattened(doc);
    let mut rgba = crate::files::straight(&picture);
    let (mut w, mut h) = (picture.width(), picture.height());
    while w.max(h) > 2048 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; nw as usize * nh as usize * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let mut sum = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let i = (((y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)) * 4 + c) as usize;
                        sum += u32::from(rgba.get(i).copied().unwrap_or(0));
                    }
                    if let Some(s) = next.get_mut(((y * nw + x) * 4 + c) as usize) {
                        *s = ((sum + 2) / 4) as u8;
                    }
                }
            }
        }
        rgba = next;
        w = nw;
        h = nh;
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        if let Ok(mut wr) = enc.write_header() {
            let _ = wr.write_image_data(&rgba);
        }
    }
    (w, h, out)
}

/// The table our own files keep the canvas's time-lapse in, a part of it a row.
const LAPSE_TABLE: &str = "CraftTimeLapse";

/// The CREATE statement of a table of ours: the row id, then each column.
fn create(name: &str, columns: &[(&str, &str)]) -> String {
    let cols: Vec<String> = columns
        .iter()
        .map(|(c, t)| {
            if *c == "_PW_ID" {
                "_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT".to_owned()
            } else {
                format!("{c} {t} DEFAULT NULL")
            }
        })
        .collect();
    format!("CREATE TABLE {name}({})", cols.join(", "))
}

/// `doc` as a `.clip` file (`chosen`: the layer chosen).
pub fn write(doc: &Document, chosen: LayerId) -> Vec<u8> {
    write_with(doc, chosen, None)
}

/// `doc` as a `.clip` file (`chosen`: the layer chosen), `quick_mask` the Quick Mask's layer while
/// Quick Mask is on (read: marked as such).
pub fn write_with(doc: &Document, chosen: LayerId, quick_mask: Option<LayerId>) -> Vec<u8> {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x9E37_79B9_7F4A_7C15, |d| d.as_nanos() as u64)
        ^ (u64::from(doc.width) << 32)
        ^ u64::from(doc.height)
        | 1;
    let mut w = Writer {
        ids: Ids { next: HashMap::new(), seed },
        chunks: Vec::new(),
        kept_chunks: Vec::new(),
        layers: Vec::new(),
        mipmaps: Vec::new(),
        infos: Vec::new(),
        offscreens: Vec::new(),
        thumbs: Vec::new(),
        vector_lists: Vec::new(),
        styles: Vec::new(),
        width: doc.width,
        height: doc.height,
        quick_mask,
        uuids: HashMap::new(),
        paper_uuid: None,
        last_state: 0,
        anim: None,
        extra: HashMap::new(),
        fill_styles: Vec::new(),
        keep: keep::carry(doc),
        kept_extra: HashMap::new(),
        style_base: 0,
        graph_base: 0,
        fill_base: 0,
    };
    // a file read: our new rows numbered past its own, its brush and fill styles kept beside ours
    if let Some(k) = &w.keep {
        for t in ["Layer", "Mipmap", "MipmapInfo", "Offscreen", "LayerThumbnail", "VectorObjectList"] {
            w.ids.next.insert(t, k.top(t) + 1);
        }
        w.style_base = u32::try_from(k.top("BrushStyle")).unwrap_or(0);
        w.graph_base = u32::try_from(k.top("BrushEffectorGraphData")).unwrap_or(0);
        w.fill_base = u32::try_from(k.top("FillStyle")).unwrap_or(0);
    }
    // the root folder first (it holds the tree), then the paper, then the layers bottom to top
    // (a file read: its own root's and paper's rows)
    let root = w.kept_root().unwrap_or_else(|| w.new_root());
    let mut first_ids = Vec::new();
    if doc.paper.present {
        let paper = w.kept_paper(doc).unwrap_or_else(|| w.new_paper(doc));
        first_ids.push(paper);
    }
    // the layers' ids are handed out in the order written: the chosen one's found by name and
    // place afterwards
    let before = w.layers.len();
    let first_layer = w.layer_list(doc, &doc.layers);
    if let Some(&paper) = first_ids.first()
        && let Some(row) = w.layers.iter_mut().find(|r| r.get(col("MainId")) == Some(&Value::Int(paper)))
        && let Some(slot) = row.get_mut(col("LayerNextIndex"))
    {
        *slot = Value::Int(first_layer);
    }
    let first_child = first_ids.first().copied().unwrap_or(first_layer);
    if let Some(slot) = w.layers.first_mut().and_then(|r| r.get_mut(col("LayerFirstChildIndex"))) {
        *slot = Value::Int(first_child);
    }
    // the chosen layer: the same place in the written order as in the document's
    let mut order = Vec::new();
    preorder(&doc.layers, &mut order);
    let written: Vec<i64> =
        w.layers.iter().skip(before).filter_map(|r| r.get(col("MainId")).and_then(Value::as_int)).collect();
    let current =
        order.iter().position(|&id| id == chosen).and_then(|i| written.get(i).copied()).unwrap_or(first_layer);
    // (still the one the file was opened with: its own marks stay, whichever rows carry them)
    let still = w.keep.as_ref().and_then(|k| k.still_chosen(chosen));
    let current = still.unwrap_or(current);
    if still.is_none() {
        w.choose(current);
    }

    // an animation work's timelines and tracks, their keys in chunks of their own
    // (a file read whose timelines didn't change: its own go back)
    if w.keep.as_ref().is_none_or(|k| k.lines == keep::Lines::Anew) {
        w.anim = anim::tables(doc, &w.uuids, w.paper_uuid.as_deref(), &mut w.ids, &mut w.chunks);
    }
    // the file read's chunks its kept rows and tables name
    w.carry_chunks();
    w.last_state = (u128::from(w.ids.random()) << 64) | u128::from(w.ids.random());
    let (pw, ph, png) = preview(doc);
    // the container: the chunks after a header, then the database: where each chunk stands is known
    // before any is written, so that they are written once, into the file itself
    let mut chunk_rows = Vec::new();
    let mut offset = 24 + 16 + 40;
    let ours = w.chunks.iter().map(|(name, data)| (name, data.len()));
    let carried = w.kept_chunks.iter().map(|(name, bytes)| (name, w.kept_payload(bytes).len()));
    for (name, len) in ours.chain(carried) {
        chunk_rows.push(vec![Value::Text(name.clone()), Value::Int(offset as i64)]);
        offset += CHUNK_HEAD + len;
    }
    let db = database(doc, &w, root, current, chunk_rows, (pw, ph, png));
    // the parts of a file read whose kind this app doesn't know, where they stood
    let (before, after) = w.keep.as_ref().map_or_else(Default::default, |k| (k.parts(true), k.parts(false)));
    let sqli_at = offset + before.len();
    let mut out = Vec::with_capacity(sqli_at + db.len() + after.len() + 32);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&0u64.to_be_bytes());
    out.extend_from_slice(&24u64.to_be_bytes());
    out.extend_from_slice(b"CHNKHead");
    out.extend_from_slice(&40u64.to_be_bytes());
    out.extend_from_slice(&256u64.to_be_bytes());
    out.extend_from_slice(&(sqli_at as u64).to_be_bytes());
    out.extend_from_slice(&16u64.to_be_bytes());
    out.extend_from_slice(&w.ids.random().to_be_bytes());
    out.extend_from_slice(&w.ids.random().to_be_bytes());
    // (each of ours let go once it is written)
    for (name, data) in std::mem::take(&mut w.chunks) {
        put_chunk(&mut out, name.as_bytes(), &data);
    }
    for (_, name) in &w.kept_chunks {
        put_chunk(&mut out, name, w.kept_payload(name));
    }
    out.extend(before);
    out.extend_from_slice(b"CHNKSQLi");
    out.extend_from_slice(&(db.len() as u64).to_be_bytes());
    out.extend(db);
    out.extend(after);
    out.extend_from_slice(b"CHNKFoot");
    out.extend_from_slice(&0u64.to_be_bytes());
    let total = out.len() as u64;
    if let Some(s) = out.get_mut(8..16) {
        s.copy_from_slice(&total.to_be_bytes());
    }
    out
}

impl Writer {
    /// A root folder's row (it holds the tree) for a document of another origin; its number.
    fn new_root(&mut self) -> i64 {
        let root = self.ids.take("Layer");
        let mut row = self.layer_row(root, "", ROOT_TYPE);
        let render = self.pyramid(root, Plane::Colour, Init::Clear, None);
        let thumb = self.thumbnail(root, None);
        for (c, v) in
            [("LayerFolder", 1), ("LayerMasking", 32), ("LayerRenderMipmap", render), ("LayerRenderThumbnail", thumb)]
        {
            if let Some(slot) = row.get_mut(col(c)) {
                *slot = Value::Int(v);
            }
        }
        self.layers.push(row);
        root
    }

    /// A row for `doc`'s paper; its number.
    fn new_paper(&mut self, doc: &Document) -> i64 {
        let id = self.ids.take("Layer");
        let mut row = self.layer_row(id, "Paper", PAPER_TYPE);
        if let Some(Value::Text(u)) = row.get(col("LayerUuid")) {
            self.paper_uuid = Some(u.clone());
        }
        let render = self.pyramid(id, Plane::Colour, Init::Paper, None);
        let thumb = self.thumbnail(id, Some(doc.paper.colour));
        let c = doc.paper.colour;
        for (name, v) in [
            ("LayerVisibility", i64::from(doc.paper.visible)),
            ("LayerLock", i64::from(doc.paper.locked)),
            ("LayerRenderMipmap", render),
            ("LayerRenderThumbnail", thumb),
            ("DrawColorMainRed", channel(c.r)),
            ("DrawColorMainGreen", channel(c.g)),
            ("DrawColorMainBlue", channel(c.b)),
            ("DrawColorEnable", 1),
            ("DrawToRenderOffscreenType", 61),
            ("SpecialRenderType", 20),
            ("DrawToRenderMipmapType", 31),
            ("MoveOffsetAndExpandType", 31),
            ("FixOffsetAndExpandType", 31),
            ("RenderBoundForLayerMoveType", 31),
            ("SetRenderThumbnailInfoType", 31),
            ("DrawRenderThumbnailType", 31),
        ] {
            if let Some(slot) = row.get_mut(col(name)) {
                *slot = Value::Int(v);
            }
        }
        self.layers.push(row);
        id
    }

    /// The layer chosen marked as such where the file read marks it: the mark (a layer's first
    /// selection bit: read, the chosen layer's alone) goes to row `current`.
    fn choose(&mut self, current: i64) {
        let chosen = |r: &Vec<Value>| r.get(col("LayerSelect")).and_then(Value::as_int).unwrap_or(0) & 1 == 1;
        if !self.keep.as_ref().is_some_and(keep::Carry::marks_chosen) {
            return;
        }
        for r in &mut self.layers {
            let on = r.get(col("MainId")) == Some(&Value::Int(current));
            if on != chosen(r)
                && let Some(slot) = r.get_mut(col("LayerSelect"))
            {
                *slot = Value::Int((slot.as_int().unwrap_or(0) & !1) | i64::from(on));
            }
        }
    }
}

/// Whether `bytes`, written for `doc`, hold all they should: every layer of it, and of the file it
/// was read from every layer, table and chunk kept (see `keep::sound`).
pub fn sound(doc: &Document, bytes: &[u8]) -> bool {
    keep::sound(doc, bytes)
}

/// The ids of `layers` as they are written: each, then what it holds.
fn preorder(layers: &[Layer], out: &mut Vec<LayerId>) {
    for l in layers {
        out.push(l.id);
        preorder(&l.children, out);
    }
}

/// The database of a file being written.
fn database(
    doc: &Document,
    w: &Writer,
    root: i64,
    current: i64,
    chunk_rows: Vec<Vec<Value>>,
    (pw, ph, png): (u32, u32, Vec<u8>),
) -> Vec<u8> {
    let int = Value::Int;
    let bank_cols = [
        ("_PW_ID", "INTEGER"),
        ("MainId", "INTEGER"),
        ("ModelBankMainIndex", "INTEGER"),
        ("BankRootItemMainIndex", "INTEGER"),
    ];
    let item_cols = [("_PW_ID", "INTEGER")];
    // with vector lines: their lists, the brush styles and the manager the canvas names (number 1)
    // (a file read whose kept layers name its styles keeps them, with the manager)
    let lines = !w.vector_lists.is_empty()
        || w.keep.as_ref().is_some_and(|k| keep::STYLES.iter().any(|t| k.table(t).is_some_and(|t| !t.rows.is_empty())));
    let mut canvas_cols = CANVAS_COLUMNS.to_vec();
    if lines {
        canvas_cols.push(("BrushStyleManager", "INTEGER"));
    }
    // an animation work's output frame and its timeline's view settings
    let anim_canvas = anim::canvas_columns(doc);
    canvas_cols.extend(anim_canvas.iter().map(|(n, t, _)| (*n, *t)));
    let list_cols = [
        ("_PW_ID", "INTEGER"),
        ("MainId", "INTEGER"),
        ("CanvasId", "INTEGER"),
        ("LayerId", "INTEGER"),
        ("VectorData", "BLOB"),
    ];
    let manager_cols = [
        ("_PW_ID", "INTEGER"),
        ("MainId", "INTEGER"),
        ("CanvasId", "INTEGER"),
        ("FirstGraphData", "INTEGER"),
        ("FirstPatternImage", "INTEGER"),
        ("FirstPattern", "INTEGER"),
        ("FirstFixedSpray", "INTEGER"),
        ("FirstBrushStyle", "INTEGER"),
        ("FirstFillStyle", "INTEGER"),
    ];
    let preview_cols = [
        ("_PW_ID", "INTEGER"),
        ("MainId", "INTEGER"),
        ("CanvasId", "INTEGER"),
        ("ImageType", "INTEGER"),
        ("ImageWidth", "INTEGER"),
        ("ImageHeight", "INTEGER"),
        ("ImageData", "BLOB"),
    ];
    let mipmap_cols = [
        ("_PW_ID", "INTEGER"),
        ("MainId", "INTEGER"),
        ("CanvasId", "INTEGER"),
        ("LayerId", "INTEGER"),
        ("MipmapCount", "INTEGER"),
        ("BaseMipmapInfo", "INTEGER"),
    ];
    let info_cols = [
        ("_PW_ID", "INTEGER"),
        ("MainId", "INTEGER"),
        ("CanvasId", "INTEGER"),
        ("LayerId", "INTEGER"),
        ("ThisScale", "REAL"),
        ("Offscreen", "INTEGER"),
        ("NextIndex", "INTEGER"),
    ];
    let offscreen_cols = [
        ("_PW_ID", "INTEGER"),
        ("MainId", "INTEGER"),
        ("CanvasId", "INTEGER"),
        ("LayerId", "INTEGER"),
        ("Attribute", "BLOB"),
        ("BlockData", "BLOB"),
    ];
    let thumb_names = [
        "ThumbnailSmallerNeedRefresh",
        "ThumbnailSmallNeedRefresh",
        "ThumbnailMiddleNeedRefresh",
        "ThumbnailLargeNeedRefresh",
        "ThumbnailLargerNeedRefresh",
        "ThumbnailMiddle2xNeedRefresh",
        "ThumbnailLarger2xNeedRefresh",
        "ThumbnailSmallerNeedRefresh1",
        "ThumbnailSmallNeedRefresh1",
        "ThumbnailMiddleNeedRefresh1",
        "ThumbnailLargeNeedRefresh1",
        "ThumbnailLargerNeedRefresh1",
        "ThumbnailMiddle2xNeedRefresh1",
        "ThumbnailLarger2xNeedRefresh1",
        "ThumbnailDrewMode",
        "ThumbnailFixMode",
        "ThumbnailCanvasWidth",
        "ThumbnailCanvasHeight",
        "ThumbnailUseDrawColor",
        "ThumbnailMainColorRed",
        "ThumbnailMainColorGreen",
        "ThumbnailMainColorBlue",
        "ThumbnailSubColorRed",
        "ThumbnailSubColorGreen",
        "ThumbnailSubColorBlue",
        "ThumbnailOffscreen",
        "ThumbnailColorTypeIndex",
        "ThumbnailColorTypeBlack",
        "ThumbnailColorTypeWhite",
        "ThumbnailPrewviewColorTypeIndex",
        "ThumbnailPrewviewColorTypeBlack",
        "ThumbnailPrewviewColorTypeWhite",
        "ThumbnailPrewviewColorTypeOpacity",
        "ThumbnailPrewviewColorTypeImage",
        "ThumbnailPrewviewColorTypeAlpha",
        "ThumbnailPrewviewMaskBinarize",
        "ThumbnailPrewviewMaskThreshold",
        "ThumbnailDrewUseCanvasAspect0",
        "ThumbnailDrewUseCanvasAspect1",
    ];
    let mut thumb_cols =
        vec![("_PW_ID", "INTEGER"), ("MainId", "INTEGER"), ("CanvasId", "INTEGER"), ("LayerId", "INTEGER")];
    thumb_cols.extend(thumb_names.iter().map(|n| (*n, "INTEGER")));
    let cut_cols = [
        ("_PW_ID", "INTEGER"),
        ("MainId", "INTEGER"),
        ("FirstTimeLine", "INTEGER"),
        ("FirstScenario", "INTEGER"),
        ("CurrentIndex", "INTEGER"),
        ("Enable", "INTEGER"),
    ];
    let ext_cols = [("TableName", "TEXT"), ("ColumnName", "TEXT")];
    let chunk_cols = [("ExternalID", "BLOB"), ("Offset", "INTEGER")];
    let removed_cols = [("ExternalID", "BLOB")];
    let seq_cols = [("name", ""), ("seq", "")];

    let mut project_cols = PROJECT_COLUMNS.to_vec();
    let mut project =
        vec![vec![int(1), Value::Text("1.1.0".into()), Value::Text("1".into()), int(1), int(1), int(2), int(0)]];
    // the layer comps, where there are any (a file read whose comps didn't change: its own go back)
    let anew = w.keep.as_ref().is_none_or(|k| !k.comps);
    let had = w.keep.as_ref().is_some_and(|k| k.table(comps::TABLES[1]).is_some());
    let comps = (anew && (had || !doc.comps.list.is_empty())).then(|| {
        project_cols.push((comps::PROJECT_COLUMN, "INTEGER"));
        project.iter_mut().for_each(|r| r.push(int(comps::MANAGER)));
        comps::rows(doc, &w.uuids, w.paper_uuid.as_deref(), w.last_state)
    });
    // the basic expression colour new layers take: 0 colour, 1 gray, 2 mono, the channel order 33
    // for colour and 17 for gray and mono (the format's table), black and white both drawn
    let basic = doc.basic.index() as i64;
    let order = if basic == 0 { 33 } else { 17 };
    let mut canvas_row = vec![
        int(1),
        int(1),
        int(0),
        Value::Real(f64::from(doc.width)),
        Value::Real(f64::from(doc.height)),
        Value::Real(f64::from(doc.dpi)),
        int(1),
        int(order),
        int(root),
        int(current),
        int(0),
        int(basic),
        int(1),
        int(1),
        Value::Real(60.0),
        int(0),
        int(0),
    ];
    if lines {
        canvas_row.push(int(1));
    }
    canvas_row.extend(anim_canvas.into_iter().map(|(_, _, v)| v));
    let canvas = vec![canvas_row];
    let n_styles = w.styles.len() as i64;
    let (style_base, graph_base, fill_base) =
        (i64::from(w.style_base), i64::from(w.graph_base), i64::from(w.fill_base));
    // each graph once, numbered from 1 (past the file read's) in the order the styles name them
    let mut curves: Vec<Curve> = Vec::new();
    let mut graph = |c: &Curve| -> u32 {
        let k = curves.iter().position(|g| g == c).unwrap_or_else(|| {
            curves.push(c.clone());
            curves.len() - 1
        });
        k as u32 + 1 + w.graph_base
    };
    let styles: Vec<Vec<Value>> = w
        .styles
        .iter()
        .enumerate()
        .map(|(i, st)| {
            let n = i as i64 + 1;
            style_row(style_base + n, if n < n_styles { style_base + n + 1 } else { 0 }, st, &mut graph)
        })
        .collect();
    let n_graphs = curves.len() as i64;
    let graphs: Vec<Vec<Value>> = curves
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let n = i as i64 + 1;
            let (count, size, points) = vector::graph_blob(c);
            vec![
                int(graph_base + n),
                int(graph_base + n),
                int(1),
                int(if n < n_graphs { graph_base + n + 1 } else { 0 }),
                int(count),
                int(size),
                Value::Blob(points),
            ]
        })
        .collect();
    let manager = vec![vec![
        int(1),
        int(1),
        int(1),
        int(i64::from(n_graphs > 0)),
        int(0),
        int(0),
        int(0),
        int(i64::from(n_styles > 0)),
        int(i64::from(!w.fill_styles.is_empty())),
    ]];
    // the fill styles (balloons' and frames'): each its blending, a texture density of 1 (read)
    let n_fills = w.fill_styles.len() as i64;
    let fills: Vec<Vec<Value>> = w
        .fill_styles
        .iter()
        .enumerate()
        .map(|(i, composite)| {
            let n = i as i64 + 1;
            let next = if n < n_fills { fill_base + n + 1 } else { 0 };
            vec![
                int(fill_base + n),
                int(fill_base + n),
                int(1),
                int(next),
                int(0),
                int(0),
                int(*composite),
                Value::Real(1.0),
            ]
        })
        .collect();
    // the layer table: the fixed columns, then each further column some row holds (in the order
    // first met), every row holding nothing in those it doesn't
    let mut layer_cols: Vec<(&str, &str)> = LAYER_COLUMNS.to_vec();
    for row in &w.layers {
        let id = row.get(col("MainId")).and_then(Value::as_int).unwrap_or(0);
        for (name, kind, _) in w.extra.get(&id).map(Vec::as_slice).unwrap_or_default() {
            if !layer_cols.iter().any(|(n, _)| n == name) {
                layer_cols.push((name, kind));
            }
        }
        for (name, kind, _) in w.kept_extra.get(&id).map(Vec::as_slice).unwrap_or_default() {
            if !layer_cols.iter().any(|(n, _)| n == name) {
                layer_cols.push((name.as_str(), kind.as_str()));
            }
        }
    }
    let layer_rows: Vec<Vec<Value>> = w
        .layers
        .iter()
        .map(|row| {
            let id = row.get(col("MainId")).and_then(Value::as_int).unwrap_or(0);
            let mut r = row.clone();
            r.resize(layer_cols.len(), Value::Null);
            for (name, _, v) in w.extra.get(&id).map(Vec::as_slice).unwrap_or_default() {
                if let Some(slot) = layer_cols.iter().position(|(n, _)| n == name).and_then(|k| r.get_mut(k)) {
                    *slot = v.clone();
                }
            }
            for (name, _, v) in w.kept_extra.get(&id).map(Vec::as_slice).unwrap_or_default() {
                if let Some(slot) = layer_cols.iter().position(|(n, _)| *n == name.as_str()).and_then(|k| r.get_mut(k))
                {
                    *slot = v.clone();
                }
            }
            r
        })
        .collect();
    let preview = vec![vec![int(1), int(1), int(1), int(1), int(i64::from(pw)), int(i64::from(ph)), Value::Blob(png)]];
    let mut ext: Vec<Vec<Value>> =
        EXTERNAL_COLUMNS.iter().map(|(t, c)| vec![Value::Text((*t).into()), Value::Text((*c).into())]).collect();

    let mut names_and_rows: Vec<(&str, Vec<Vec<Value>>)> = vec![
        ("Project", project),
        ("CanvasItemBank", vec![vec![int(1), int(1), int(0), int(0)]]),
        ("CanvasItem", Vec::new()),
        ("Canvas", canvas),
        ("CanvasPreview", preview),
        ("Layer", layer_rows),
        ("Mipmap", w.mipmaps.clone()),
        ("MipmapInfo", w.infos.clone()),
        ("Offscreen", w.offscreens.clone()),
        ("LayerThumbnail", w.thumbs.clone()),
        ("AnimationCutBank", vec![w.anim.as_ref().map_or_else(anim::empty_cut_bank, |a| a.cut_bank.clone())]),
    ];
    if let Some(a) = &w.anim {
        names_and_rows.extend([("TimeLine", a.timelines.clone()), ("Track", a.tracks.clone())]);
    }
    if let Some([manager, list]) = comps {
        names_and_rows.extend(comps::TABLES.into_iter().zip([manager, list]));
    }
    if lines {
        names_and_rows.extend([
            ("VectorObjectList", w.vector_lists.clone()),
            ("BrushStyleManager", manager),
            ("BrushStyle", styles),
        ]);
        if !graphs.is_empty() {
            names_and_rows.push(("BrushEffectorGraphData", graphs));
        }
        if !fills.is_empty() {
            names_and_rows.push(("FillStyle", fills));
        }
    }
    // each table written: its name, columns and rows (merged with the file read, when kept)
    let mut specs: Vec<keep::Spec> = names_and_rows
        .into_iter()
        .map(|(n, rows)| {
            let cols: &[(&str, &str)] = match n {
                "Project" => &project_cols,
                "LayerCompManager" => &comps::MANAGER_COLUMNS,
                "LayerComp" => &comps::COMP_COLUMNS,
                "CanvasItemBank" => &bank_cols,
                "CanvasItem" => &item_cols,
                "Canvas" => &canvas_cols,
                "VectorObjectList" => &list_cols,
                "BrushStyleManager" => &manager_cols,
                "BrushStyle" => STYLE_COLUMNS,
                "BrushEffectorGraphData" => GRAPH_COLUMNS,
                "CanvasPreview" => &preview_cols,
                "Layer" => &layer_cols,
                "FillStyle" => FILL_COLUMNS,
                "Mipmap" => &mipmap_cols,
                "MipmapInfo" => &info_cols,
                "Offscreen" => &offscreen_cols,
                "LayerThumbnail" => &thumb_cols,
                "TimeLine" => anim::TIMELINE_COLUMNS,
                "Track" => anim::TRACK_COLUMNS,
                _ => &cut_cols,
            };
            (n.to_owned(), cols.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect(), rows)
        })
        .collect();
    if let Some(k) = &w.keep {
        keep::merge(k, &mut specs);
        ext = keep::naming_columns(k, &EXTERNAL_COLUMNS, &specs);
    }
    // the canvas's time-lapse, in a table of our own (the format's own tables of one go back as they
    // were read: what they hold isn't known)
    if let Some(parts) = crate::timelapse::file_parts(doc) {
        let rows = (1..).zip(parts).map(|(k, p)| vec![int(k), Value::Blob(p)]).collect();
        let cols = [("_PW_ID", "INTEGER"), ("Data", "BLOB")].map(|(n, t)| (n.to_owned(), t.to_owned()));
        specs.push((LAPSE_TABLE.to_owned(), cols.to_vec(), rows));
    }
    // the row-id counters of the tables numbering their own rows
    let seq: Vec<Vec<Value>> = specs
        .iter()
        .filter(|(_, cols, rows)| !rows.is_empty() && cols.iter().any(|(c, _)| c == "_PW_ID"))
        .map(|(n, _, rows)| vec![Value::Text(n.clone()), int(rows.len() as i64)])
        .collect();
    // each table's CREATE line and its index's name, line and column
    type Sql = (String, Option<(String, String, usize)>);
    let sqls: Vec<Sql> = specs
        .iter()
        .map(|(n, cols, _)| {
            let named: Vec<(&str, &str)> = cols.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            let index = (n != "Project" && n != "CanvasItem")
                .then(|| cols.iter().position(|(c, _)| c == "MainId"))
                .flatten()
                .map(|at| (format!("idx{n}"), format!("CREATE INDEX 'idx{n}' on {n}(MainId)"), at));
            (create(n, &named), index)
        })
        .collect();
    let ext_sql = "CREATE TABLE ExternalTableAndColumnName(TableName TEXT, ColumnName TEXT)".to_owned();
    let removed_sql = "CREATE TABLE RemovedExternal(ExternalID BLOB)".to_owned();
    let chunk_sql = "CREATE TABLE ExternalChunk(ExternalID BLOB, Offset INTEGER)".to_owned();
    let seq_sql = "CREATE TABLE sqlite_sequence(name,seq)".to_owned();
    let mut tables: Vec<NewTable> = vec![
        NewTable { sql: Some(&ext_sql), ..NewTable::new("ExternalTableAndColumnName", &ext_cols, &[], ext) },
        NewTable { sql: Some(&removed_sql), ..NewTable::new("RemovedExternal", &removed_cols, &[], Vec::new()) },
        NewTable { sql: Some(&chunk_sql), ..NewTable::new("ExternalChunk", &chunk_cols, &[], chunk_rows) },
    ];
    for (k, ((name, cols, rows), (sql, index))) in specs.iter().zip(&sqls).enumerate() {
        tables.push(NewTable {
            sql: Some(sql),
            rowid: cols.iter().position(|(c, _)| c == "_PW_ID"),
            index: index.as_ref().map(|(n, s, at)| (n.as_str(), s.as_str(), *at)),
            ..NewTable::new(name, &[], &[], rows.clone())
        });
        if k == 0 {
            // the counters' table comes after the first table numbering its rows (as SQLite adds it)
            tables.push(NewTable {
                sql: Some(&seq_sql),
                ..NewTable::new("sqlite_sequence", &seq_cols, &[], seq.clone())
            });
        }
    }
    sqlitewrite::write(&tables)
}

// ---------------------------------------------------------------- reading

/// A table read back, its columns by name.
struct Rows {
    columns: HashMap<String, usize>,
    rows: Vec<Vec<Value>>,
}

impl Rows {
    fn of(db: &sqlite::Database, name: &str) -> Rows {
        let t = db.table(name).unwrap_or_default();
        Rows { columns: t.columns.iter().enumerate().map(|(i, c)| (c.to_owned(), i)).collect(), rows: t.rows }
    }

    fn get<'a>(&self, row: &'a [Value], name: &str) -> Option<&'a Value> {
        row.get(*self.columns.get(name)?)
    }

    fn int(&self, row: &[Value], name: &str) -> i64 {
        self.get(row, name).and_then(Value::as_int).unwrap_or(0)
    }

    fn real(&self, row: &[Value], name: &str) -> f64 {
        match self.get(row, name) {
            Some(Value::Real(r)) => *r,
            Some(v) => v.as_int().map_or(0.0, |i| i as f64),
            None => 0.0,
        }
    }

    /// The row whose MainId is `id`.
    fn main(&self, id: i64) -> Option<&Vec<Value>> {
        let at = *self.columns.get("MainId")?;
        self.rows.iter().find(|r| r.get(at).and_then(Value::as_int) == Some(id))
    }
}

/// An offscreen's blocks unpacked: its size, its kind and each block (none: unstored).
struct Picture {
    w: u32,
    h: u32,
    plane: Plane,
    blocks: Vec<Option<Vec<u8>>>,
    /// Unstored blocks show (a mask's "shows all").
    init_shown: bool,
    /// Its pixels are of a kind this app knows and every block stored unpacked.
    whole: bool,
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// An offscreen's description: its size, its pixels' kind (colour, one byte a pixel, gray, black
/// and white: by its channel order and bytes a pixel), whether unstored blocks are filled; and
/// whether its pixels are laid out as one of those this app knows.
fn read_attribute(a: &[u8]) -> Option<(u32, u32, Plane, bool, bool)> {
    let p_len = u32_at(a, 4)? as usize;
    let param = a.get(16..16 + p_len)?;
    let name_units = u32_at(param, 0)? as usize;
    let vals = 4 + name_units * 2;
    let w = u32_at(param, vals)?;
    let h = u32_at(param, vals + 4)?;
    let order = u32_at(param, vals + 16)?;
    let init = a.get(16 + p_len..)?;
    let n = u32_at(init, 0)? as usize;
    let fill = u32_at(init, 4 + n * 2 + 4).unwrap_or(0) == 1;
    let per_pixel = u32_at(param, vals + 28).unwrap_or(5);
    let plane = match (order, per_pixel) {
        (1, _) => Plane::Alpha,
        (17, 1) => Plane::Mono,
        (17, _) => Plane::Gray,
        _ => Plane::Colour,
    };
    // the channels' order, one byte each (or bits), the bytes a pixel, the blocks' sides
    let known = matches!((order, per_pixel), (33, 5) | (1, 1) | (17, 1 | 2))
        && u32_at(param, vals + 20) == Some(1)
        && u32_at(param, vals + 56) == Some(BLOCK)
        && u32_at(param, vals + 60) == Some(BLOCK);
    Some((w, h, plane, fill, known))
}

/// Splits a chunk's payload into its block records' pixels, the records unpacked on several
/// threads at once; and whether every one with pixels unpacked.
fn read_blocks(payload: &[u8], count: usize, unpacked_len: usize) -> (Vec<Option<Vec<u8>>>, bool) {
    // where each record's packed pixels are, then all of them unpacked
    let mut packed = Vec::new();
    let mut whole = true;
    let mut at = 0usize;
    for _ in 0..count {
        // (every block has a record, an empty one too)
        let rec = u32_at(payload, at).and_then(|len| payload.get(at..at + len as usize));
        let Some(rec) = rec else {
            whole = false;
            break;
        };
        let len = rec.len();
        at += len.max(4);
        let begin = 4 + 4 + 2 * 19;
        let (Some(index), Some(has)) = (u32_at(rec, begin), u32_at(rec, begin + 16)) else {
            whole = false;
            continue;
        };
        if has == 0 {
            continue;
        }
        let z = rec
            .get(begin + 24..begin + 28)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .map(|b| u32::from_le_bytes(b) as usize)
            .and_then(|n| rec.get(begin + 28..begin + 28 + n));
        match z {
            Some(z) => packed.push((index, z)),
            None => whole = false,
        }
    }
    let unpacked = crate::par::map(&packed, |(_, z)| {
        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(z, unpacked_len).ok()
    });
    let mut out = vec![None; count];
    // (in the records' order: of two records with one index, the later one's pixels stay)
    for ((index, _), data) in packed.iter().zip(unpacked) {
        whole &= data.as_ref().is_some_and(|d| d.len() == unpacked_len);
        let Some(data) = data else { continue };
        match out.get_mut(*index as usize) {
            Some(slot) => *slot = Some(data),
            None => whole = false,
        }
    }
    (out, whole)
}

/// [`read_blocks`] as it was, one record after another: what it is checked against.
#[cfg(test)]
fn read_blocks_long(payload: &[u8], count: usize, unpacked_len: usize) -> Vec<Option<Vec<u8>>> {
    let mut out = vec![None; count];
    let mut at = 0usize;
    for _ in 0..count {
        let Some(len) = u32_at(payload, at).map(|v| v as usize) else { break };
        let Some(rec) = payload.get(at..at + len) else { break };
        at += len.max(4);
        let begin = 4 + 4 + 2 * 19;
        let (Some(index), Some(has)) = (u32_at(rec, begin), u32_at(rec, begin + 16)) else { continue };
        if has == 0 {
            continue;
        }
        let Some(n) = rec
            .get(begin + 24..begin + 28)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .map(|b| u32::from_le_bytes(b) as usize)
        else {
            continue;
        };
        let Some(z) = rec.get(begin + 28..begin + 28 + n) else { continue };
        let Ok(data) = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(z, unpacked_len) else { continue };
        if let Some(slot) = out.get_mut(index as usize) {
            *slot = Some(data);
        }
    }
    out
}

/// The most blocks a picture has: many times the largest canvas's. Sides a damaged file names would
/// ask for more memory than there is, which ends the app.
const MOST_BLOCKS: u64 = 1 << 18;

/// The picture of offscreen `id`, from its chunk (none of a size no picture has).
fn picture(off: &Rows, chunks: &HashMap<Vec<u8>, &[u8]>, id: i64) -> Option<Picture> {
    let row = off.main(id)?;
    let attr = off.get(row, "Attribute")?.as_bytes()?;
    let (w, h, plane, init_shown, known) = read_attribute(attr)?;
    let count = u64::from(w.div_ceil(BLOCK).max(1)) * u64::from(h.div_ceil(BLOCK).max(1));
    let count = usize::try_from(count).ok().filter(|_| count <= MOST_BLOCKS)?;
    let name = off.get(row, "BlockData").and_then(Value::as_bytes).map(<[u8]>::to_vec);
    let (blocks, whole) = match name.and_then(|n| chunks.get(&n).copied()) {
        Some(payload) => read_blocks(payload, count, plane.block_len()),
        None => (vec![None; count], true),
    };
    Some(Picture { w, h, plane, blocks, init_shown, whole: whole && known })
}

/// The full-size picture of pyramid `mipmap`, if `room` has as much as its blocks take unpacked, which is only
/// while its tiles are made of them.
fn full_level(
    mip: &Rows,
    info: &Rows,
    off: &Rows,
    chunks: &HashMap<Vec<u8>, &[u8]>,
    mipmap: i64,
    room: &Room,
) -> Option<Picture> {
    let id = full_offscreen(mip, info, mipmap)?;
    if !room.take(0, weight(off, chunks, id).1) {
        return None;
    }
    picture(off, chunks, id)
}

/// The offscreen of pyramid `mipmap`'s full size.
fn full_offscreen(mip: &Rows, info: &Rows, mipmap: i64) -> Option<i64> {
    let base = mip.int(mip.main(mipmap)?, "BaseMipmapInfo");
    Some(info.int(info.main(base)?, "Offscreen"))
}

/// The least offscreen `id`'s tiles take, packed as they are held, and the bytes of its blocks unpacked. Its
/// records are only looked over.
fn weight(off: &Rows, chunks: &HashMap<Vec<u8>, &[u8]>, id: i64) -> (u64, u64) {
    let Some(row) = off.main(id) else { return (0, 0) };
    let attribute = off.get(row, "Attribute").and_then(Value::as_bytes).and_then(read_attribute);
    let payload = off.get(row, "BlockData").and_then(Value::as_bytes).and_then(|n| chunks.get(n));
    let (Some((.., plane, _, _)), Some(payload)) = (attribute, payload) else { return (0, 0) };
    let (mut at, mut blocks, mut stored) = (0usize, 0u64, 0u64);
    // (a record's length, and whether pixels are stored with it: see `read_blocks`)
    while let Some(rec) = u32_at(payload, at).and_then(|len| payload.get(at..at + len as usize)) {
        if u32_at(rec, 4 + 4 + 2 * 19 + 16).is_some_and(|has| has != 0) {
            blocks += 1;
            stored += rec.len() as u64;
        }
        at += rec.len().max(4);
    }
    // (a picture of many colours takes about as much as it does in the file, line art less)
    (stored / 2, blocks * plane.block_len() as u64)
}

/// The least the pictures of all of a file's painted layers take: known before the first is unpacked.
fn painted_weight(t: &Rows, mip: &Rows, info: &Rows, off: &Rows, chunks: &HashMap<Vec<u8>, &[u8]>) -> u64 {
    let painted = |row: &&Vec<Value>| {
        t.int(row, "LayerFolder") & 1 == 0
            && t.int(row, "TimeLineLayerKeyFrameEnabled") == 0
            && !vector_layer(t, row)
            && !kinds::text_layer(t, row)
            && ["GradationFillInfo", "ResizableImageInfo"].iter().all(|c| !set(t, row, c))
    };
    let pictures =
        t.rows.iter().filter(painted).filter_map(|r| full_offscreen(mip, info, t.int(r, "LayerRenderMipmap")));
    pictures.fold(0u64, |sum, id| sum.saturating_add(weight(off, chunks, id).0))
}

/// Whether picture `p`, laid from (`x0`, `y0`), holds something past the edges of a canvas `w` × `h`:
/// opacity in a picture, in a mask what differs from its unstored blocks. What a block holds past the
/// picture's own sides is nothing (the blocks at its right and bottom are filled up any way).
fn past_canvas(p: &Picture, x0: i64, y0: i64, w: u32, h: u32) -> bool {
    let bw = p.w.div_ceil(BLOCK).max(1);
    let (w, h, side) = (i64::from(w), i64::from(h), i64::from(BLOCK));
    let nothing = if p.plane == Plane::Alpha && p.init_shown { 255 } else { 0 };
    p.blocks.iter().enumerate().any(|(k, b)| {
        let Some(data) = b else { return false };
        let (bx, by) = (k as u32 % bw * BLOCK, k as u32 / bw * BLOCK);
        let (left, top) = (x0.saturating_add(i64::from(bx)), y0.saturating_add(i64::from(by)));
        // (a block wholly on the canvas has nothing past it)
        if left >= 0 && top >= 0 && left.saturating_add(side) <= w && top.saturating_add(side) <= h {
            return false;
        }
        (0..BLOCK.min(p.h.saturating_sub(by))).any(|y| {
            let row = (0..h).contains(&top.saturating_add(i64::from(y)));
            (0..BLOCK.min(p.w.saturating_sub(bx))).any(|x| {
                if row && (0..w).contains(&left.saturating_add(i64::from(x))) {
                    return false;
                }
                let i = (y * BLOCK + x) as usize;
                match p.plane {
                    // (a bit a pixel, the first the high one)
                    Plane::Mono => data.get(i / 8).is_some_and(|v| v & (0x80u8 >> (x % 8)) != 0),
                    _ => data.get(i).is_some_and(|v| *v != nothing),
                }
            })
        })
    })
}

/// Keeps off the edges of `r` (the canvas's size) what picture `p`, laid from (`x0`, `y0`), holds past
/// them, `put` laying `p` on a picture of its own size: written back with the layer, and there again
/// when the canvas grows. Whether it could: not what lies further off than is kept.
fn keep_past(r: &mut Raster, p: &Picture, x0: i64, y0: i64, put: impl FnOnce(&mut Raster)) -> bool {
    let reach = i64::from(OFF_REACH);
    let near = |from: i64, size: u32, side: u32| {
        from >= -reach && from.saturating_add(i64::from(size)) <= i64::from(side) + reach
    };
    let (Ok(dx), Ok(dy)) = (i32::try_from(x0), i32::try_from(y0)) else { return false };
    // (a mask that hides where nothing is stored is laid whole: not a size only a damaged file names)
    let blocks = |w: u32, h: u32| u64::from(w.div_ceil(BLOCK)) * u64::from(h.div_ceil(BLOCK));
    let laid = p.plane != Plane::Alpha || p.init_shown || blocks(p.w, p.h) <= 4 * blocks(r.width(), r.height()) + 64;
    if !near(x0, p.w, r.width()) || !near(y0, p.h, r.height()) || !laid {
        return false;
    }
    let mut whole = Raster::new(p.w.max(1), p.h.max(1));
    put(&mut whole);
    r.keep_off_of(&whole.placed(r.width(), r.height(), dx, dy));
    r.pack();
    true
}

/// Whether picture `r` keeps something off its edges.
fn has_off(r: &Raster) -> bool {
    r.off_tiles().any(|(_, t)| !t.is_clear())
}

/// Picture `r` with what it keeps off its edges, on one that reaches as far in whole blocks, and where
/// that one's top left lies (none: there is nothing off its edges).
fn reaching(r: &Raster) -> Option<(Raster, i32, i32)> {
    const BLOCK_TILES: i32 = (BLOCK / TILE) as i32;
    let side = TILE as i32;
    // the tiles from and up to which it goes, whole blocks past the picture's own edges
    let at = |least: i32| least.min(0).div_euclid(BLOCK_TILES) * BLOCK_TILES;
    let ends = |most: i32, size: u32| match (most + 1) * side {
        e if e > size as i32 => (most / BLOCK_TILES + 1) * BLOCK_TILES * side,
        _ => size as i32,
    };
    let mut held = r.off_tiles().filter(|(_, t)| !t.is_clear()).map(|(at, _)| at);
    let (tx, ty) = held.next()?;
    let (x0, y0, x1, y1) = held.fold((tx, ty, tx, ty), |b, (x, y)| (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y)));
    let (x0, y0) = (at(x0), at(y0));
    let (w, h) = (ends(x1, r.width()) - x0 * side, ends(y1, r.height()) - y0 * side);
    let mut out = Raster::new(u32::try_from(w).ok()?, u32::try_from(h).ok()?);
    let (cols, rows) = out.grid();
    for ty in 0..rows {
        for tx in 0..cols {
            if let Some(t) = r.tile_at(tx as i32 + x0, ty as i32 + y0) {
                out.set_tile(tx, ty, Some(t));
            }
        }
    }
    Some((out, x0 * side, y0 * side))
}

/// Lays a picture's blocks (`bw` a row, the first `size` pixels of them the picture's) on `r` from (`x0`,
/// `y0`), a tile of `r` at a time, several at once, each packed as it is made: `row` puts the pixels of a
/// block from one of them on over those of a tile.
fn lay_blocks(
    r: &mut Raster,
    blocks: &[Option<Vec<u8>>],
    bw: u32,
    size: (u32, u32),
    (x0, y0): (i64, i64),
    row: impl Fn(&[u8], usize, &mut [[u8; 4]]) + Sync,
) {
    let (side, block) = (i64::from(TILE), i64::from(BLOCK));
    let (w, h) = (i64::from(r.width()), i64::from(r.height()));
    r.lay_packed(r.bounds(), |tx, ty, under| {
        // the tile's corner on the picture, and the part of the picture on it
        let (cx, cy) = (i64::from(tx) * side, i64::from(ty) * side);
        let (left, top) = (cx.saturating_sub(x0), cy.saturating_sub(y0));
        let (u0, u1) = (left.max(0), left.saturating_add(side.min(w - cx)).min(i64::from(size.0)));
        let (v0, v1) = (top.max(0), top.saturating_add(side.min(h - cy)).min(i64::from(size.1)));
        if u0 >= u1 || v0 >= v1 {
            return None;
        }
        let mut px: Option<Box<[u8]>> = None;
        for by in v0 / block..=(v1 - 1) / block {
            for bx in u0 / block..=(u1 - 1) / block {
                let Some(Some(data)) = blocks.get((by * i64::from(bw) + bx) as usize) else { continue };
                let px = px.get_or_insert_with(|| match under {
                    Some(t) => Box::from(&*t.px.read()),
                    None => vec![0; TILE_BYTES].into(),
                });
                let (a, b) = (u0.max(bx * block), u1.min((bx + 1) * block));
                for v in v0.max(by * block)..v1.min((by + 1) * block) {
                    let from = ((v - by * block) * block + a - bx * block) as usize;
                    let to = ((v - top) * side + a - left) as usize;
                    if let Some(to) = px.as_chunks_mut::<4>().0.get_mut(to..to + (b - a) as usize) {
                        row(data, from, to);
                    }
                }
            }
        }
        px
    });
}

/// The pixels a picture's blocks have room for.
fn blocks_size(blocks: &[Option<Vec<u8>>], bw: u32) -> (u32, u32) {
    let rows = u32::try_from(blocks.len()).unwrap_or(0).div_ceil(bw.max(1));
    (bw.saturating_mul(BLOCK), rows.saturating_mul(BLOCK))
}

/// Lays a colour picture's pixels on `r` from (`x0`, `y0`).
fn put_colour(r: &mut Raster, p: &Picture, x0: i64, y0: i64) {
    let bw = p.w.div_ceil(BLOCK).max(1);
    lay_blocks(r, &p.blocks, bw, blocks_size(&p.blocks, bw), (x0, y0), |data, from, to| {
        let alphas = data.get(from..ALPHA_BLOCK).unwrap_or_default();
        let colours = data.get(ALPHA_BLOCK + from * 4..).unwrap_or_default().as_chunks::<4>().0;
        for ((o, &a), &[b, g, r, _]) in to.iter_mut().zip(alphas).zip(colours) {
            if a > 0 {
                let pre = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
                *o = [pre(r), pre(g), pre(b), a];
            }
        }
    });
}

/// A mask's pixels as our masks keep them (what it hides).
fn put_mask(r: &mut Raster, p: &Picture, x0: i64, y0: i64) {
    let bw = p.w.div_ceil(BLOCK).max(1);
    if !p.init_shown {
        // unstored blocks hide: everything hidden first, by one tile standing at every place (one more for
        // each size at the right and lower edges)
        let mut made: HashMap<(u32, u32), std::sync::Arc<Tile>> = HashMap::new();
        let (cols, rows) = r.grid();
        for ty in 0..rows {
            for tx in 0..cols {
                let size = ((r.width() - tx * TILE).min(TILE), (r.height() - ty * TILE).min(TILE));
                let tile = made.entry(size).or_insert_with(|| {
                    let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
                    for row in px.as_chunks_mut::<{ (TILE * 4) as usize }>().0.iter_mut().take(size.1 as usize) {
                        for p in row.as_chunks_mut::<4>().0.iter_mut().take(size.0 as usize) {
                            *p = [0, 0, 0, 255];
                        }
                    }
                    let version = craftstudiopaint_engine::raster::next_version();
                    std::sync::Arc::new(Tile { px: Px::packed(px), version })
                });
                r.set_tile(tx, ty, Some(std::sync::Arc::clone(tile)));
            }
        }
    }
    lay_blocks(r, &p.blocks, bw, (p.w, p.h), (x0, y0), |data, from, to| {
        // (what a block cut short lacks shows)
        let shown = data.get(from..).unwrap_or_default().iter().chain(std::iter::repeat(&255));
        for (o, show) in to.iter_mut().zip(shown) {
            *o = [0, 0, 0, 255 - show];
        }
    });
}

/// [`put_colour`] as it was, a pixel at a time: what it is checked against.
#[cfg(test)]
fn put_colour_long(r: &mut Raster, p: &Picture, x0: i64, y0: i64) {
    let bw = p.w.div_ceil(BLOCK).max(1);
    for (k, b) in p.blocks.iter().enumerate() {
        let Some(data) = b else { continue };
        let (bx, by) = (k as u32 % bw, k as u32 / bw);
        for y in 0..BLOCK {
            for x in 0..BLOCK {
                let i = (y * BLOCK + x) as usize;
                let Some(&a) = data.get(i) else { continue };
                if a == 0 {
                    continue;
                }
                let (cx, cy) = (x0 + i64::from(bx * BLOCK + x), y0 + i64::from(by * BLOCK + y));
                if cx < 0 || cy < 0 || cx >= i64::from(r.width()) || cy >= i64::from(r.height()) {
                    continue;
                }
                let at = ALPHA_BLOCK + i * 4;
                let Some(&[b_, g, rr, _]) = data.get(at..at + 4) else { continue };
                let pre = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
                r.set_pixel(cx as u32, cy as u32, [pre(rr), pre(g), pre(b_), a]);
            }
        }
    }
}

/// [`put_mask`] as it was, a pixel at a time: what it is checked against.
#[cfg(test)]
fn put_mask_long(r: &mut Raster, p: &Picture, x0: i64, y0: i64) {
    let bw = p.w.div_ceil(BLOCK).max(1);
    let (w, h) = (i64::from(r.width()), i64::from(r.height()));
    if !p.init_shown {
        // unstored blocks hide: everything hidden first
        for y in 0..r.height() {
            for x in 0..r.width() {
                r.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
    }
    for (k, b) in p.blocks.iter().enumerate() {
        let Some(data) = b else { continue };
        let (bx, by) = (k as u32 % bw, k as u32 / bw);
        for y in 0..BLOCK {
            for x in 0..BLOCK {
                let (cx, cy) = (x0 + i64::from(bx * BLOCK + x), y0 + i64::from(by * BLOCK + y));
                if cx < 0 || cy < 0 || cx >= w || cy >= h || bx * BLOCK + x >= p.w || by * BLOCK + y >= p.h {
                    continue;
                }
                let show = data.get((y * BLOCK + x) as usize).copied().unwrap_or(255);
                r.set_pixel(cx as u32, cy as u32, if show == 255 { [0; 4] } else { [0, 0, 0, 255 - show] });
            }
        }
    }
}

/// A colour channel read back from its 32 bits (the top byte).
fn read_channel(v: i64) -> f32 {
    f32::from(((v as u64 >> 24) & 0xFF) as u8) / 255.0
}

/// Whether column `c` of layer row `row` holds something (not empty, not 0).
fn set(t: &Rows, row: &[Value], c: &str) -> bool {
    t.get(row, c).is_some_and(|v| *v != Value::Null && v.as_int() != Some(0))
}

/// Whether layer row `row` is one this reader takes whole and the writer writes back as it was:
/// a folder or a raster layer, nothing kept as text, vector lines (see [`vector_whole`]), a fill,
/// a correction or a 3D model.
fn plain(t: &Rows, row: &[Value]) -> bool {
    let kind = t.int(row, "LayerType") & !2;
    // a selection layer's own bit and the Quick Mask's (the paper's type holds the same bits)
    let kind = if set(t, row, "SelectAreaLayerInfo") { kind & !SELECTION_TYPE } else { kind };
    let kind = if set(t, row, "SelectAreaQuickMask") { kind & !QUICK_MASK_TYPE } else { kind };
    let folder = t.int(row, "LayerFolder") & 1 == 1;
    let kept_else = [
        "TextLayerString",
        "VectorNormalStrokeIndex",
        "GradationFillInfo",
        "FilterLayerInfo",
        "FirstLayerObject",
        "ResizableImageInfo",
    ];
    (folder || kind == 1 || kind == PAPER_TYPE || kind == ROOT_TYPE) && !kept_else.iter().any(|c| set(t, row, c))
}

/// Whether vector layer row `row` is read whole and written back as it was: a vector layer of
/// lines alone (no fills, no balloons, nothing else kept), each line's brush style plain (see
/// `vector::Style`).
fn vector_whole(
    t: &Rows,
    row: &[Value],
    lists: &Rows,
    chunks: &HashMap<Vec<u8>, &[u8]>,
    styles: &HashMap<u32, vector::Style>,
) -> bool {
    let kept_else = ["GradationFillInfo", "FilterLayerInfo", "FirstLayerObject", "ResizableImageInfo"];
    vector_layer(t, row)
        && t.int(row, "LayerType") & !2 == 0
        && !kept_else.iter().any(|c| set(t, row, c))
        && ["VectorNormalFillIndex", "VectorNormalBalloonIndex"]
            .iter()
            .all(|c| vector_objects(lists, chunks, t.int(row, c)).is_empty())
        && vector::all_plain(&vector_objects(lists, chunks, t.int(row, "VectorNormalStrokeIndex")), styles)
}

/// The curves of a file's effector graph rows by their numbers.
fn effector_graphs(t: &Rows) -> HashMap<u32, Curve> {
    let mut out = HashMap::new();
    for row in &t.rows {
        let Ok(n) = u32::try_from(t.int(row, "MainId")) else { continue };
        let points = t.get(row, "ControlPoints").and_then(Value::as_bytes).unwrap_or(&[]);
        if let Some(c) = vector::graph_curve(t.int(row, "ControlNumber"), t.int(row, "ControlDataSize"), points) {
            out.insert(n, c);
        }
    }
    out
}

/// The brush styles of a file's `BrushStyle` table by their numbers (`graphs` its effector
/// graphs): each one's anti-aliasing, hardness, density and the dynamics of its size, opacity and
/// density, the minimums its size and density take from the starting and ending, and whether it
/// is plain (those three take only inputs our lines keep, the opacity no starting and ending, the
/// others' words name no input, a word alone, and it lays no pattern, texture, spray, watercolour,
/// edge, second brush, blur or colour change).
fn brush_styles(t: &Rows, graphs: &HashMap<u32, Curve>) -> HashMap<u32, vector::Style> {
    let mut out = HashMap::new();
    for row in &t.rows {
        let Ok(n) = u32::try_from(t.int(row, "MainId")) else { continue };
        // an effector's word: bit 0 kept, any other an input it takes; more than the word: inputs
        let no_inputs = |c: &str| match t.get(row, c).and_then(Value::as_bytes) {
            None => true,
            Some(b) => b.is_empty() || (b.len() == 4 && u32_at(b, 0).is_some_and(|w| w & !1 == 0)),
        };
        // the size's, opacity's and density's dynamics, when ours draw them
        let dynamics = |c: &str| match t.get(row, c).and_then(Value::as_bytes) {
            None => Some((craftstudiopaint_engine::dynamics::Effector::off(), None)),
            Some(b) => vector::effector_parts(b, graphs),
        };
        let (size, opacity, density) =
            (dynamics("SizeEffector"), dynamics("OpacityEffector"), dynamics("FlowEffector"));
        let (size_in_out, density_in_out) = (size.as_ref().and_then(|e| e.1), density.as_ref().and_then(|e| e.1));
        let (size, opacity, density) =
            (size.map(|e| e.0), opacity.filter(|e| e.1.is_none()).map(|e| e.0), density.map(|e| e.0));
        let effectors = [
            "IntervalEffector",
            "ThicknessEffector",
            "TextureDensityEffector",
            "MixColorEffector",
            "MixAlphaEffector",
            "BlurEffector",
            "SubColorEffector",
            "HueChangeEffector",
            "SaturationChangeEffector",
            "ValueChangeEffector",
            "SpraySizeEffector",
            "SprayDensityEffector",
        ];
        let off = [
            "PatternStyle",
            "TexturePattern",
            "SprayFlag",
            "UseWaterColor",
            "WaterEdgeFlag",
            "DualStyleIndex",
            "FixedSpray",
        ];
        let zero = ["BlurBase", "SubColorBase", "HueChangeBase", "SaturationChangeBase", "ValueChangeBase"];
        let plain = size.is_some()
            && opacity.is_some()
            && density.is_some()
            && effectors.iter().all(|c| no_inputs(c))
            && off.iter().all(|c| t.int(row, c) == 0)
            && zero.iter().all(|c| t.real(row, c) == 0.0);
        let flow = match t.get(row, "FlowBase") {
            Some(Value::Null) | None => 100.0,
            Some(_) => (t.real(row, "FlowBase") * 100.0).clamp(0.0, 100.0) as f32,
        };
        let off_or = |e: Option<craftstudiopaint_engine::dynamics::Effector>| e.unwrap_or_default();
        let hardness = match t.get(row, "Hardness") {
            Some(Value::Null) | None => 100.0,
            Some(_) => (t.real(row, "Hardness") * 100.0).clamp(0.0, 100.0) as f32,
        };
        let anti_aliasing = t.get(row, "AntiAlias").and_then(Value::as_int).and_then(|c| i32::try_from(c).ok()).map_or(
            craftstudiopaint_engine::subtool::AntiAliasing::Middle,
            craftstudiopaint_engine::subtool::AntiAliasing::from_code,
        );
        out.insert(
            n,
            vector::Style {
                anti_aliasing,
                hardness,
                flow,
                size: off_or(size),
                opacity: off_or(opacity),
                density: off_or(density),
                size_in_out,
                density_in_out,
                plain,
            },
        );
    }
    out
}

/// Whether layer row `row` is a vector layer: not a folder, its lines' list named, no text.
fn vector_layer(t: &Rows, row: &[Value]) -> bool {
    t.int(row, "LayerFolder") & 1 == 0 && set(t, row, "VectorNormalStrokeIndex") && !set(t, row, "TextLayerString")
}

/// The objects of vector list `list` (a `VectorObjectList` row's MainId), none when it isn't
/// there.
fn vector_objects(lists: &Rows, chunks: &HashMap<Vec<u8>, &[u8]>, list: i64) -> Vec<vector::KeptObject> {
    let Some(row) = lists.main(list) else { return Vec::new() };
    let name = lists.get(row, "VectorData").and_then(Value::as_bytes);
    name.and_then(|n| chunks.get(n)).map_or_else(Vec::new, |data| vector::objects(data))
}

/// Reads a `.clip` file: its canvas, paper and layers (folders, raster layers, vector layers'
/// lines and the pictures of others where stored, masks), the layer chosen, and whether every
/// layer was read whole and is written back as it was (text and other kinds come back as
/// pictures, or empty, vector layers holding fills or balloons too, or lines of brushes more than
/// a plain round one).
pub fn read(bytes: &[u8]) -> Result<(Document, LayerId, bool), String> {
    read_from(&std::sync::Arc::new(bytes.to_vec()))
}

/// [`read`] from a file already in hand: the document keeps it as it is, not a copy (a large one isn't
/// held twice).
pub fn read_from(file: &std::sync::Arc<Vec<u8>>) -> Result<(Document, LayerId, bool), String> {
    read_within(file, &Room::any())
}

/// [`read_from`], refused once it takes more than `room` has.
pub(crate) fn read_within(file: &std::sync::Arc<Vec<u8>>, room: &Room) -> Result<(Document, LayerId, bool), String> {
    let no_room = || room.refused().map_or(Ok(()), |why| Err(why.to_owned()));
    let bytes = file.as_slice();
    if !is_clip(bytes) {
        return Err("This isn't a .clip file.".to_owned());
    }
    let mut chunks: HashMap<Vec<u8>, &[u8]> = HashMap::new();
    let mut sqli: Option<&[u8]> = None;
    // the first chunk starts where the number at byte 16 says (24 in every file seen); a number
    // pointing into the header or past the end is read as 24
    let first = bytes.get(16..24).and_then(|b| b.try_into().ok()).map_or(24, u64::from_be_bytes);
    let mut at = usize::try_from(first).ok().filter(|f| (24..bytes.len()).contains(f)).unwrap_or(24);
    while let (Some(tag), Some(len)) = (bytes.get(at..at + 8), bytes.get(at + 8..at + 16)) {
        let len = u64::from_be_bytes(len.try_into().map_err(|_| "a damaged chunk")?) as usize;
        let Some(body) = bytes.get(at + 16..(at + 16).saturating_add(len)) else { break };
        match tag {
            b"CHNKExta" => {
                if let (Some(name), Some(payload)) = (body.get(8..48), body.get(56..)) {
                    chunks.insert(name.to_vec(), payload);
                }
            }
            b"CHNKSQLi" => sqli = Some(body),
            _ => {}
        }
        at += 16 + len;
    }
    let db = sqli.and_then(sqlite::open).ok_or("The file's description couldn't be read.")?;
    let canvas = Rows::of(&db, "Canvas");
    let c = canvas.rows.first().ok_or("The file has no canvas.")?;
    let dpi = canvas.real(c, "CanvasResolution").max(1.0);
    let per_unit = canvas_unit(&canvas, c);
    let width = (canvas.real(c, "CanvasWidth") * per_unit).round().max(1.0) as u32;
    let height = (canvas.real(c, "CanvasHeight") * per_unit).round().max(1.0) as u32;
    let root = canvas.int(c, "CanvasRootFolder");
    let current = canvas.int(c, "CanvasCurrentLayer");
    let layers = Rows::of(&db, "Layer");
    let mip = Rows::of(&db, "Mipmap");
    let info = Rows::of(&db, "MipmapInfo");
    let off = Rows::of(&db, "Offscreen");
    room.canvas(width, height);
    room.all(painted_weight(&layers, &mip, &info, &off, &chunks));
    no_room()?;
    let vectors = Rows::of(&db, "VectorObjectList");
    let styles = brush_styles(&Rows::of(&db, "BrushStyle"), &effector_graphs(&Rows::of(&db, "BrushEffectorGraphData")));
    let base = Document::new(width, height, dpi.round() as u32);
    let mut paper = Paper::NONE;
    let mut next_id: LayerId = 1;
    let mut chosen: LayerId = 0;
    // the layers of folder `parent`, bottom to top
    #[allow(clippy::too_many_arguments)]
    fn list(parent: i64, depth: usize, ctx: &mut Ctx) -> Vec<Layer> {
        let mut out = Vec::new();
        let Some(prow) = ctx.layers.main(parent) else { return out };
        let mut id = ctx.layers.int(prow, "LayerFirstChildIndex");
        let mut seen = std::collections::HashSet::new();
        while id != 0 && seen.insert(id) && depth < 32 && !ctx.room.full() {
            let Some(row) = ctx.layers.main(id).cloned() else { break };
            let next = ctx.layers.int(&row, "LayerNextIndex");
            if let Some(l) = layer_of(&row, id, depth, ctx) {
                out.push(l);
            }
            id = next;
        }
        out
    }
    struct Ctx<'a> {
        layers: &'a Rows,
        mip: &'a Rows,
        info: &'a Rows,
        off: &'a Rows,
        chunks: &'a HashMap<Vec<u8>, &'a [u8]>,
        base: &'a Document,
        paper: &'a mut Paper,
        next_id: &'a mut LayerId,
        chosen: &'a mut LayerId,
        current: i64,
        vectors: &'a Rows,
        styles: &'a HashMap<u32, vector::Style>,
        /// Each layer's id string (its hex digits) to ours, for an animation's tracks.
        uuids: HashMap<String, LayerId>,
        /// The rows whose picture or mask didn't read whole.
        broken: HashSet<i64>,
        /// The rows whose picture or mask lies further past the canvas's edges than is kept.
        past: HashSet<i64>,
        room: &'a Room,
    }
    fn layer_of(row: &[Value], main: i64, depth: usize, ctx: &mut Ctx) -> Option<Layer> {
        let t = ctx.layers;
        let kind = t.int(row, "LayerType");
        let name = t.get(row, "LayerName").and_then(Value::as_text).unwrap_or("").to_owned();
        let visible = t.int(row, "LayerVisibility") & 1 == 1;
        if kind == PAPER_TYPE {
            *ctx.paper = Paper {
                colour: Rgba::new(
                    read_channel(t.int(row, "DrawColorMainRed")),
                    read_channel(t.int(row, "DrawColorMainGreen")),
                    read_channel(t.int(row, "DrawColorMainBlue")),
                    1.0,
                ),
                visible,
                present: true,
                locked: t.int(row, "LayerLock") & 1 == 1,
            };
            return None;
        }
        if kind == ROOT_TYPE {
            return None;
        }
        let folder = t.int(row, "LayerFolder") & 1 == 1;
        // a vector layer of lines alone comes back as lines; one also holding fills or balloons
        // (which this app's vector layers don't keep) as its picture
        let vector = vector_layer(t, row)
            && ["VectorNormalFillIndex", "VectorNormalBalloonIndex"]
                .iter()
                .all(|c| vector_objects(ctx.vectors, ctx.chunks, t.int(row, c)).is_empty());
        let texts = !folder && kinds::text_layer(t, row);
        let frame = folder && kinds::frame_folder(t, row);
        let vector = vector && !texts;
        let id = *ctx.next_id;
        *ctx.next_id += 1;
        let kind = match (folder, vector) {
            (true, _) => LayerKind::Folder,
            (false, true) => LayerKind::Vector,
            (false, false) => LayerKind::Raster,
        };
        let mut l = ctx.base.blank_layer(id, name, kind);
        l.visible = visible;
        if let Some(u) = t.get(row, "LayerUuid").and_then(Value::as_text) {
            ctx.uuids.insert(anim::uuid_key(u), id);
        }
        l.anim_folder = folder && t.int(row, "AnimationFolder") != 0;
        l.opacity = (t.int(row, "LayerOpacity") as f32 / 256.0).clamp(0.0, 1.0);
        let composite = t.int(row, "LayerComposite");
        l.blend = if composite == THROUGH {
            LayerBlend::Through
        } else {
            LayerBlend::Mode(BlendMode::from_code(composite as i32))
        };
        l.clip = t.int(row, "LayerClip") != 0;
        if let Some(i) = t.get(row, "LayerColorTypeIndex").and_then(Value::as_int).filter(|_| !folder) {
            // the expression colour by its list index; a Black or White switch on where unset
            let on = |c: &str| t.get(row, c).and_then(Value::as_int).is_none_or(|v| v != 0);
            l.expression = match Expression::from_index(usize::try_from(i).unwrap_or(0)) {
                Expression::Mono { threshold, alpha, .. } => Expression::Mono {
                    threshold,
                    alpha,
                    black: on("LayerColorTypeBlackChecked"),
                    white: on("LayerColorTypeWhiteChecked"),
                },
                x => x,
            };
        }
        if t.int(row, "LayerUsePaletteColor") != 0 {
            // the top 8 bits of each channel's column
            let channel = |c: &str| ((t.int(row, c) >> 24) & 0xFF) as u32;
            l.palette = Some(
                channel("LayerPaletteRed") << 16 | channel("LayerPaletteGreen") << 8 | channel("LayerPaletteBlue"),
            );
        }
        let lock = t.int(row, "LayerLock");
        l.locked = lock & 1 != 0;
        l.lock_alpha = lock & 16 != 0;
        l.draft = t.int(row, "OutputAttribute") & 1 != 0;
        l.reference = t.int(row, REFERENCE) != 0;
        if !folder && !vector && t.int(row, "SelectAreaLayerInfo") != 0 {
            // a selection layer: shown in its layer colour (read: #008000 when none is kept); a
            // Quick Mask comes back an ordinary one in the selection layers' colour (read: its
            // reader gives it that colour)
            l.selection = true;
            l.colour.on = true;
            l.colour.main = if t.int(row, "DrawColorEnable") != 0 && t.int(row, "SelectAreaQuickMask") == 0 {
                Rgba::new(
                    read_channel(t.int(row, "DrawColorMainRed")),
                    read_channel(t.int(row, "DrawColorMainGreen")),
                    read_channel(t.int(row, "DrawColorMainBlue")),
                    1.0,
                )
            } else {
                crate::editor::SELECTION_LAYER_COLOUR
            };
        }
        if main == ctx.current {
            *ctx.chosen = id;
        }
        let (ox, oy) = (
            t.int(row, "LayerOffsetX") + t.int(row, "LayerRenderOffscrOffsetX"),
            t.int(row, "LayerOffsetY") + t.int(row, "LayerRenderOffscrOffsetY"),
        );
        if folder {
            l.open = t.int(row, "LayerFolder") & 16 == 0;
            l.children = list(main, depth + 1, ctx);
        } else if vector {
            // its lines, on the canvas where the layer lies
            let offset = Vec2::new(t.int(row, "LayerOffsetX") as f32, t.int(row, "LayerOffsetY") as f32);
            l.strokes = vector::lines(
                &vector_objects(ctx.vectors, ctx.chunks, t.int(row, "VectorNormalStrokeIndex")),
                offset,
                ctx.styles,
            );
        } else if texts {
            // its texts and balloons (its picture drawn from them)
            let offset = Vec2::new(t.int(row, "LayerOffsetX") as f32, t.int(row, "LayerOffsetY") as f32);
            let shapes = kinds::balloon_shapes(t, row, ctx.vectors, ctx.chunks, offset);
            kinds::read_text(t, row, &shapes, offset, ctx.base.dpi, &mut l);
        } else if let Some(c) = t.get(row, "GradationFillInfo").and_then(Value::as_bytes).and_then(fills::colour) {
            // a fill layer: its colour (its picture drawn from it)
            l.kind = LayerKind::Fill;
            l.fill = c;
            kinds::read_foil(t, row, &mut l);
        } else if let Some(g) = t.get(row, "GradationFillInfo").and_then(Value::as_bytes).and_then(|b| {
            let offset = Vec2::new(t.int(row, "LayerOffsetX") as f32, t.int(row, "LayerOffsetY") as f32);
            fills::gradient(b, offset)
        }) {
            // a gradient layer: its stops and line (its picture drawn from them)
            l.kind = LayerKind::Gradient;
            l.gradient = Some(g);
        } else if let Some(m) = t
            .get(row, "ResizableImageInfo")
            .and_then(Value::as_bytes)
            .zip(full_level(ctx.mip, ctx.info, ctx.off, ctx.chunks, t.int(row, "ResizableOriginalMipmap"), ctx.room))
            .and_then(|(blob, p)| {
                // an image material: its own picture and its placing (its picture drawn from them)
                let mut picture = Raster::new(p.w.max(1), p.h.max(1));
                put_colour(&mut picture, &p, 0, 0);
                ctx.room.take(picture.held_bytes(), 0);
                let offset = Vec2::new(t.int(row, "LayerOffsetX") as f32, t.int(row, "LayerOffsetY") as f32);
                kinds::read_material(blob, picture, offset)
            })
        {
            l.kind = LayerKind::Image;
            l.material = Some(m);
        } else if let Some(p) = (t.int(row, "TimeLineLayerKeyFrameEnabled") == 0)
            .then(|| t.int(row, "LayerRenderMipmap"))
            .and_then(|m| full_level(ctx.mip, ctx.info, ctx.off, ctx.chunks, m, ctx.room))
            .or_else(|| {
                full_level(ctx.mip, ctx.info, ctx.off, ctx.chunks, t.int(row, "TimeLineOriginalMipmap"), ctx.room)
            })
        {
            // (a keyed layer's pixels before its keys move them: the app keeps no picture of it
            // as shown, described)
            let bw = p.w.div_ceil(BLOCK).max(1);
            let put = |r: &mut Raster, x: i64, y: i64| match p.plane {
                Plane::Colour => put_colour(r, &p, x, y),
                Plane::Gray => planes::put_gray(r, &p.blocks, bw, x, y),
                Plane::Mono => planes::put_mono(r, &p.blocks, bw, x, y),
                Plane::Alpha => {}
            };
            put(&mut l.pixels, ox, oy);
            if !p.whole || p.plane == Plane::Alpha {
                ctx.broken.insert(main);
            }
            if p.plane != Plane::Alpha
                && past_canvas(&p, ox, oy, ctx.base.width, ctx.base.height)
                && !keep_past(&mut l.pixels, &p, ox, oy, |r| put(r, 0, 0))
            {
                ctx.past.insert(main);
            }
            ctx.room.take(l.pixels.held_bytes(), 0);
        } else if t.int(row, "LayerRenderMipmap") != 0 {
            ctx.broken.insert(main);
        }
        // its effects and layer colour
        kinds::read_looks(t, row, &mut l);
        if frame {
            // a frame folder's frames (its mask and lines drawn again from them)
            let offset = Vec2::new(t.int(row, "LayerOffsetX") as f32, t.int(row, "LayerOffsetY") as f32);
            l.frame = kinds::read_frame(&kinds::balloon_shapes(t, row, ctx.vectors, ctx.chunks, offset));
        }
        let mask = t.int(row, "LayerLayerMaskMipmap");
        let masking =
            if mask != 0 && !frame { full_level(ctx.mip, ctx.info, ctx.off, ctx.chunks, mask, ctx.room) } else { None };
        if mask != 0 && !frame && masking.as_ref().is_none_or(|p| !p.whole || p.plane != Plane::Alpha) {
            ctx.broken.insert(main);
        }
        if let Some(p) = masking {
            let mut m = Mask::clear(ctx.base.width, ctx.base.height);
            let (mx, my) = (
                t.int(row, "LayerOffsetX") + t.int(row, "LayerMaskOffsetX") + t.int(row, "LayerMaskOffscrOffsetX"),
                t.int(row, "LayerOffsetY") + t.int(row, "LayerMaskOffsetY") + t.int(row, "LayerMaskOffscrOffsetY"),
            );
            put_mask(&mut m.hidden, &p, mx, my);
            // (one that hides where nothing is stored hides the layer's paint past the edges too)
            let past = p.plane == Plane::Alpha
                && (past_canvas(&p, mx, my, ctx.base.width, ctx.base.height) || (!p.init_shown && has_off(&l.pixels)));
            if past && !keep_past(&mut m.hidden, &p, mx, my, |r| put_mask(r, &p, 0, 0)) {
                ctx.past.insert(main);
            }
            ctx.room.take(m.hidden.held_bytes(), 0);
            m.enabled = t.int(row, "LayerVisibility") & 2 != 0;
            m.linked = t.int(row, "LayerSelect") & 256 != 0;
            l.mask = Some(m);
        }
        if let Some(s) = kinds::read_scene(t, row) {
            l.kind = LayerKind::Model3D;
            l.scene = Some(Box::new(s));
        }
        Some(l)
    }
    let mut ctx = Ctx {
        layers: &layers,
        mip: &mip,
        info: &info,
        off: &off,
        chunks: &chunks,
        base: &base,
        paper: &mut paper,
        next_id: &mut next_id,
        chosen: &mut chosen,
        current,
        vectors: &vectors,
        styles: &styles,
        uuids: HashMap::new(),
        broken: HashSet::new(),
        past: HashSet::new(),
        room,
    };
    let tree = list(root, 0, &mut ctx);
    no_room()?;
    let uuids = std::mem::take(&mut ctx.uuids);
    let broken = std::mem::take(&mut ctx.broken);
    let past = std::mem::take(&mut ctx.past);
    let whole = layers.rows.iter().all(|r| plain(&layers, r) || vector_whole(&layers, r, &vectors, &chunks, &styles));
    if tree.is_empty() && !paper.present {
        return Err("The file holds no layers this app reads.".to_owned());
    }
    let mut doc = Document::from_parts(width, height, dpi.round() as u32, paper, tree);
    // vector, text and balloon layers drawn from what they keep, frame folders' masks and lines
    // from their frames
    let drawn: Vec<LayerId> = doc
        .all()
        .iter()
        .filter(|l| matches!(l.kind, LayerKind::Vector | LayerKind::Text | LayerKind::Balloon | LayerKind::Image))
        .map(|l| l.id)
        .collect();
    for id in drawn {
        doc.redraw(id);
        if let Some(l) = doc.layer_mut(id) {
            l.pixels.pack();
        }
        room.take(doc.layer(id).map_or(0, |l| l.pixels.held_bytes()), 0);
        no_room()?;
    }
    let framed: Vec<LayerId> = doc.all().iter().filter(|l| l.frame.is_some()).map(|l| l.id).collect();
    for id in framed {
        doc.refresh_frame(id);
    }
    // the basic expression colour new layers take (0 colour, 1 gray, 2 mono)
    doc.basic = Expression::from_index(usize::try_from(canvas.int(c, "CanvasDefaultColorTypeIndex")).unwrap_or(0));
    if doc.layers.is_empty() {
        doc.add_layer();
    }
    // an animation work's timelines, their tracks naming the folders by their id strings, and its
    // output frame
    anim::read(&db, &chunks, &uuids, &layers, &mut doc);
    anim::read_frame(&canvas, c, &mut doc);
    doc.comps = std::sync::Arc::new(comps::read(&db, &uuids, &layers, &doc));
    doc.show_frame();
    // the canvas's time-lapse, what of it is sound
    let lapse = Rows::of(&db, LAPSE_TABLE);
    doc.lapse =
        crate::timelapse::from_parts(lapse.rows.iter().map_while(|r| lapse.get(r, "Data").and_then(Value::as_bytes)));
    let chosen = if chosen == 0 { doc.layers.last().map_or(0, |l| l.id) } else { chosen };
    // the file kept with it: saved back, what this app doesn't read goes back as it was; what of it
    // a changed layer would lose is found now (see `losses`)
    let (timelines, moved) = anim::unread(&db, &chunks);
    let opened = losses::Opened {
        layers: &layers,
        lists: &vectors,
        chunks: &chunks,
        styles: &styles,
        dpi: doc.dpi,
        moved: &moved,
        broken: &broken,
        past: &past,
    };
    doc.kept = keep::kept(file, &doc, chosen, &|main, l| losses::unread(&opened, main, l), timelines);
    Ok((doc, chosen, whole))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (Document, LayerId) {
        let mut doc = Document::new(300, 200, 72);
        let first = doc.layers.last().map(|l| l.id).unwrap_or(0);
        if let Some(l) = doc.layer_mut(first) {
            for y in 10..60 {
                for x in 20..280 {
                    l.pixels.set_pixel(x, y, [200, 40, 20, 255]);
                }
            }
            // half see-through
            for y in 100..120 {
                for x in 0..100 {
                    l.pixels.set_pixel(x, y, [0, 0, 64, 128]);
                }
            }
            l.opacity = 0.5;
            l.name = "Strokes".into();
        }
        let folder = doc.add_above(Some(first), LayerKind::Folder);
        let inner = doc.add_above(Some(first), LayerKind::Raster);
        if let Some(l) = doc.layer_mut(inner) {
            for y in 150..199 {
                for x in 250..299 {
                    l.pixels.set_pixel(x, y, [0, 255, 0, 255]);
                }
            }
            let mut m = Mask::clear(300, 200);
            for y in 0..200 {
                for x in 270..300 {
                    m.hidden.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
            l.mask = Some(m);
            l.blend = LayerBlend::Mode(BlendMode::Multiply);
            l.clip = true;
        }
        // the inner layer into the folder
        let moved = doc.remove(inner);
        if let (Some(layer), Some(f)) = (moved, doc.layer_mut(folder)) {
            f.children.push(layer);
        }
        if let Some(f) = doc.layer_mut(folder) {
            f.blend = LayerBlend::Through;
            f.name = "Folder 1".into();
        }
        doc.paper.colour = Rgba::from_rgb_hex(0xF0E0D0);
        doc.paper.locked = true;
        (doc, first)
    }

    #[test]
    fn levels_are_counted_as_measured() {
        assert_eq!(level_count(300, 200), 3);
        assert_eq!(level_count(1600, 1200), 5);
        assert_eq!(level_count(1, 1), 2);
    }

    #[test]
    fn palette_colours_go_in_and_come_back_as_the_format_keeps_them() {
        let (mut doc, first) = sample();
        if let Some(l) = doc.layer_mut(first) {
            l.palette = Some(0xFFAA82);
        }
        let bytes = write(&doc, first);
        let (back, _, _) = read(&bytes).unwrap();
        assert_eq!(back.layers[0].palette, Some(0xFFAA82));
        assert_eq!(back.layers[1].palette, None);
    }

    #[test]
    fn the_first_chunk_starts_where_the_header_says() {
        let (doc, first) = sample();
        let bytes = write(&doc, first);
        assert_eq!(u64::from_be_bytes(bytes[16..24].try_into().unwrap()), 24);
        // eight bytes of padding before the first chunk, the header pointing past them
        let mut padded = bytes[..24].to_vec();
        padded[16..24].copy_from_slice(&32u64.to_be_bytes());
        padded.extend_from_slice(&[0xAB; 8]);
        padded.extend_from_slice(&bytes[24..]);
        let (back, _, whole) = read(&padded).unwrap();
        let (want, _, _) = read(&bytes).unwrap();
        assert!(whole);
        assert_eq!((back.width, back.height, back.layers.len()), (want.width, want.height, want.layers.len()));
        // a header pointing nowhere is read from byte 24
        let mut lost = bytes.clone();
        lost[16..24].copy_from_slice(&u64::MAX.to_be_bytes());
        assert!(read(&lost).is_ok());
    }

    #[test]
    fn our_files_read_back_whole() {
        let (doc, first) = sample();
        let bytes = write(&doc, first);
        assert!(is_clip(&bytes));
        assert_eq!(u64::from_be_bytes(bytes[8..16].try_into().unwrap()) as usize, bytes.len());
        let (back, chosen, whole) = read(&bytes).unwrap();
        assert!(whole);
        assert_eq!((back.width, back.height, back.dpi), (300, 200, 72));
        assert!(back.paper.present && back.paper.visible && back.paper.locked);
        assert_eq!(back.paper.colour.rgb_hex(), 0xF0E0D0);
        assert_eq!(back.layers.len(), 2);
        let strokes = &back.layers[0];
        assert_eq!(strokes.name, "Strokes");
        assert_eq!(back.layers[0].id, chosen);
        assert!((strokes.opacity - 0.5).abs() < 0.01);
        assert_eq!(strokes.pixels.pixel(100, 30), [200, 40, 20, 255]);
        let half = strokes.pixels.pixel(50, 110);
        assert_eq!(half[3], 128);
        assert!((i32::from(half[2]) - 64).abs() <= 1, "{half:?}");
        assert_eq!(strokes.pixels.pixel(5, 5), [0; 4]);
        let folder = &back.layers[1];
        assert_eq!(folder.kind, LayerKind::Folder);
        assert_eq!(folder.blend, LayerBlend::Through);
        let inner = &folder.children[0];
        assert_eq!(inner.pixels.pixel(260, 160), [0, 255, 0, 255]);
        assert_eq!(inner.blend, LayerBlend::Mode(BlendMode::Multiply));
        assert!(inner.clip);
        let m = inner.mask.as_ref().unwrap();
        assert_eq!(m.hidden.pixel(280, 100)[3], 255);
        assert_eq!(m.hidden.pixel(100, 100)[3], 0);
        assert!(m.enabled && m.linked);
    }

    #[test]
    fn a_grey_or_mono_canvas_keeps_its_basic_expression_colour_in_a_clip() {
        let cases = [(Expression::Colour, 0, 33), (Expression::Grey, 1, 17), (Expression::from_index(2), 2, 17)];
        for (basic, index, order) in cases {
            let doc = Document::expressed(64, 48, 72, basic);
            let first = doc.layers.last().map_or(0, |l| l.id);
            let bytes = write(&doc, first);
            // the canvas's row says so as the format does
            let sqli = u64::from_be_bytes(bytes[48..56].try_into().unwrap()) as usize;
            let db = sqlite::open(&bytes[sqli + 16..]).unwrap();
            let canvas = Rows::of(&db, "Canvas");
            let c = &canvas.rows[0];
            assert_eq!(canvas.int(c, "CanvasDefaultColorTypeIndex"), index, "{basic:?}");
            assert_eq!(canvas.int(c, "CanvasDefaultChannelOrder"), order, "{basic:?}");
            assert_eq!(canvas.int(c, "CanvasDefaultColorBlackChecked"), 1);
            assert_eq!(canvas.int(c, "CanvasDefaultColorWhiteChecked"), 1);
            // and it comes back, new layers taking it
            let (mut back, _, _) = read(&bytes).expect("read");
            assert_eq!(back.basic.index() as i64, index, "{basic:?} read back");
            let id = back.add_layer();
            let added = back.layer(id).map(|l| l.expression.index() as i64);
            assert_eq!(added, Some(index), "{basic:?}: a new layer after");
        }
    }

    #[test]
    fn layer_expression_colours_and_their_switches_come_back_from_a_clip() {
        let mut doc = Document::new(64, 48, 72);
        let (grey, mono) = (doc.add_layer(), doc.add_layer());
        let off = Expression::Mono { threshold: 128, alpha: 128, black: true, white: false };
        doc.layer_mut(grey).unwrap().expression = Expression::Grey;
        doc.layer_mut(mono).unwrap().expression = off;
        let name = |id: LayerId| doc.layer(id).map(|l| l.name.clone()).unwrap();
        let bytes = write(&doc, mono);
        // the layer rows: Gray's index 1, Monochrome's 2 with White unchecked
        let sqli = u64::from_be_bytes(bytes[48..56].try_into().unwrap()) as usize;
        let db = sqlite::open(&bytes[sqli + 16..]).unwrap();
        let t = Rows::of(&db, "Layer");
        let row = |n: &str| t.rows.iter().find(|r| t.get(r, "LayerName").and_then(Value::as_text) == Some(n)).unwrap();
        let cols = |n: &str| {
            let r = row(n);
            ["LayerColorTypeIndex", "LayerColorTypeBlackChecked", "LayerColorTypeWhiteChecked"].map(|c| t.int(r, c))
        };
        assert_eq!(cols(&name(grey)), [1, 1, 1]);
        assert_eq!(cols(&name(mono)), [2, 1, 0]);
        // and both come back so
        let (back, _, _) = read(&bytes).expect("read");
        let shown = |n: String| back.layers.iter().find(|l| l.name == n).map(|l| l.expression);
        assert_eq!(shown(name(grey)), Some(Expression::Grey));
        assert_eq!(shown(name(mono)), Some(off));
        assert_eq!(back.layers.iter().filter(|l| l.expression == Expression::Colour).count(), back.layers.len() - 2);
    }

    #[test]
    fn the_quick_mask_is_marked_in_a_clip_and_comes_back_an_ordinary_selection_layer() {
        // read: SelectAreaQuickMask 1 and the type's 0x400 beside 0x200 for the Quick Mask; read
        // back, it takes the selection layers' colour
        let mut e = crate::editor::Editor::new(Document::new(64, 48, 72));
        e.select_all();
        assert!(e.toggle_quick_mask());
        let q = e.quick_mask_layer().expect("on");
        let bytes = write_with(e.document(), e.layer(), Some(q));
        let sqli = u64::from_be_bytes(bytes[48..56].try_into().unwrap()) as usize;
        let db = sqlite::open(&bytes[sqli + 16..]).unwrap();
        let t = Rows::of(&db, "Layer");
        let named = |n: &str| t.rows.iter().find(|r| t.get(r, "LayerName").and_then(Value::as_text) == Some(n));
        let s = named("Quick Mask").expect("the Quick Mask's row");
        assert_eq!((t.int(s, "SelectAreaLayerInfo"), t.int(s, "SelectAreaQuickMask")), (1, 1));
        assert_eq!(t.int(s, "LayerType") & 0x601, 0x601);
        assert_eq!((t.int(s, "DrawColorEnable"), t.int(s, "DrawColorMainRed")), (1, 0xFFFF_FFFF));
        // written plainly (no Quick Mask on): an ordinary selection layer's marks
        let plain = write(e.document(), e.layer());
        let sqli = u64::from_be_bytes(plain[48..56].try_into().unwrap()) as usize;
        let db = sqlite::open(&plain[sqli + 16..]).unwrap();
        let t2 = Rows::of(&db, "Layer");
        let s2 =
            t2.rows.iter().find(|r| t2.get(r, "LayerName").and_then(Value::as_text) == Some("Quick Mask")).unwrap();
        assert_eq!((t2.int(s2, "SelectAreaQuickMask"), t2.int(s2, "LayerType") & 0x400), (0, 0));
        let (back, _, whole) = read(&bytes).expect("read");
        assert!(whole, "read whole, to be written back as it was");
        let l = back.layers.iter().find(|l| l.name == "Quick Mask").expect("the layer");
        assert!(l.selection && l.colour.on && l.colour.main.rgb_hex() == 0x008000, "{:?}", l.colour);
        assert_eq!((l.opacity, l.pixels.pixel(20, 20)[3]), (0.5, 255));
    }

    #[test]
    fn a_selection_layer_keeps_its_marks_in_a_clip_and_comes_back_one() {
        // read: SelectAreaLayerInfo 1 and SelectAreaQuickMask 0 on a selection layer (other layers
        // leave them empty), its output attribute 2, the selection bit in its type, its layer colour
        let mut doc = Document::new(64, 48, 72);
        let (plain, sel) = (doc.add_layer(), doc.add_layer());
        if let Some(l) = doc.layer_mut(sel) {
            l.selection = true;
            l.colour.on = true;
            l.colour.main = crate::editor::SELECTION_LAYER_COLOUR;
            l.opacity = 0.5;
            l.pixels.set_pixel(10, 10, [0, 0, 0, 255]);
        }
        let name = |id: LayerId| doc.layer(id).map(|l| l.name.clone()).unwrap();
        let bytes = write(&doc, sel);
        let sqli = u64::from_be_bytes(bytes[48..56].try_into().unwrap()) as usize;
        let db = sqlite::open(&bytes[sqli + 16..]).unwrap();
        let t = Rows::of(&db, "Layer");
        let row = |n: &str| t.rows.iter().find(|r| t.get(r, "LayerName").and_then(Value::as_text) == Some(n)).unwrap();
        let s = row(&name(sel));
        assert_eq!((t.int(s, "SelectAreaLayerInfo"), t.int(s, "SelectAreaQuickMask")), (1, 0));
        assert_eq!((t.int(s, "OutputAttribute"), t.int(s, "LayerType") & 0x200), (2, 0x200));
        assert_eq!((t.int(s, "DrawColorEnable"), t.int(s, "DrawColorMainGreen")), (1, 0x8080_8080));
        let p = row(&name(plain));
        assert_eq!(t.get(p, "SelectAreaLayerInfo"), Some(&Value::Null));
        // back as a selection layer, in its colour, at its opacity
        let (back, _, _) = read(&bytes).expect("read");
        let l = back.layers.iter().find(|l| l.name == name(sel)).expect("the layer");
        assert!(l.selection && l.colour.on && l.colour.main.rgb_hex() == 0x008000, "{:?}", l.colour);
        assert_eq!((l.opacity, l.pixels.pixel(10, 10)[3]), (0.5, 255));
        assert!(!back.layers.iter().find(|l| l.name == name(plain)).unwrap().selection);
    }

    #[test]
    fn the_database_and_chunks_are_laid_out_as_the_format_says() {
        let (doc, first) = sample();
        let bytes = write(&doc, first);
        // the header chunk points at the database chunk
        assert_eq!(&bytes[24..32], b"CHNKHead");
        let sqli = u64::from_be_bytes(bytes[48..56].try_into().unwrap()) as usize;
        assert_eq!(&bytes[sqli..sqli + 8], b"CHNKSQLi");
        assert_eq!(&bytes[bytes.len() - 16..bytes.len() - 8], b"CHNKFoot");
        let db = sqlite::open(&bytes[sqli + 16..]).unwrap();
        let chunks = db.table("ExternalChunk").unwrap();
        // each listed chunk sits where its row says, named as text
        for r in &chunks.rows {
            let (Value::Text(name), Some(at)) = (&r[0], r[1].as_int()) else { panic!("{r:?}") };
            let at = at as usize;
            assert_eq!(&bytes[at..at + 8], b"CHNKExta");
            assert_eq!(&bytes[at + 24..at + 64], name.as_bytes());
        }
        // the offscreens name their chunks as blobs
        let off = db.table("Offscreen").unwrap();
        assert!(off.rows.iter().all(|r| matches!(r[5], Value::Blob(_))));
        // a raster layer's full-size level has a chunk with good checksums
        let pic = Rows::of(&db, "Offscreen");
        let names: std::collections::HashSet<String> =
            chunks.rows.iter().filter_map(|r| r[0].as_text().map(str::to_owned)).collect();
        assert!(
            pic.rows.iter().any(|r| r[5].as_bytes().is_some_and(|b| names.contains(std::str::from_utf8(b).unwrap())))
        );
        let preview = db.table("CanvasPreview").unwrap();
        assert_eq!(preview.rows[0][4].as_int(), Some(300));
        // the row counters list the tables numbering their rows
        let seq = db.table("sqlite_sequence").unwrap();
        assert!(seq.rows.iter().any(|r| r[0].as_text() == Some("Layer")));
        assert!(db.index("idxLayer").is_some_and(|i| !i.is_empty()));
    }

    #[test]
    fn checksums_and_block_records_are_as_described() {
        let (rec, sum) = block_record(0, 4, None);
        assert_eq!(rec.len() as u32, EMPTY_RECORD);
        assert_eq!(sum, 0);
        let (rec, sum) = block_record(3, 4, Some(&[1, 2, 3, 4]));
        // after the length, the begin tag, five numbers and the stored length
        let n = u32::from_le_bytes(rec[70..74].try_into().unwrap()) as usize;
        assert_eq!(rec.len(), n + 112);
        let mut le = (n as u32).to_le_bytes().to_vec();
        le.extend_from_slice(&rec[74..74 + n]);
        assert_eq!(sum, adler32(&le));
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    /// A picture whose size isn't a whole number of tiles or blocks, painted with clear pixels and
    /// half-clear ones, its tiles left unstored in a band.
    fn patchy(w: u32, h: u32, k: u32) -> Raster {
        let mut r = Raster::new(w, h);
        for y in 0..h {
            for x in 0..w {
                if (x / TILE + y / TILE) % 5 == 2 {
                    continue;
                }
                let a = ((x * 7 + y * 13 + k * 31) % 300).min(255) as u8;
                if (x + y + k).is_multiple_of(11) || a == 0 {
                    continue;
                }
                let c = |m: u32| ((x * m + y + k) % 256 * u32::from(a) / 255) as u8;
                r.set_pixel(x, y, [c(3), c(5), c(9), a]);
            }
        }
        r
    }

    /// `quick` holds `long`'s pixels, and a tile only where something is on it.
    fn same_raster(quick: &Raster, long: &Raster) -> bool {
        let (cols, rows) = quick.grid();
        let painted = |tx, ty| long.tile(tx, ty).is_some_and(|t| !t.is_clear());
        quick.read_rect(quick.bounds()) == long.read_rect(long.bounds())
            && (0..rows).all(|ty| (0..cols).all(|tx| quick.tile(tx, ty).is_some() == painted(tx, ty)))
    }

    #[test]
    fn blocks_are_made_packed_and_laid_as_one_at_a_time_did() {
        for (w, h, k) in [(600, 300, 0), (256, 512, 1), (70, 1000, 2), (1, 1, 3)] {
            let r = patchy(w, h, k);
            let colour = colour_blocks(&r);
            assert_eq!(colour, colour_blocks_long(&r), "{w} x {h}: colour blocks");
            assert!(colour.iter().any(Option::is_some));
            let mask = mask_blocks(&r);
            assert_eq!(mask, mask_blocks_long(&r), "{w} x {h}: mask blocks");
            for (blocks, len) in [(&colour, COLOUR_BLOCK), (&mask, ALPHA_BLOCK)] {
                let stream = block_stream(blocks, len);
                assert_eq!(stream, block_stream_long(blocks, len), "{w} x {h}: the chunk's bytes");
                let (back, whole) = read_blocks(&stream.0, blocks.len(), len);
                assert!(whole);
                assert_eq!(back, read_blocks_long(&stream.0, blocks.len(), len), "{w} x {h}: unpacked");
                assert_eq!(&back, blocks);
                // a record cut short, and one more than the count says
                let cut = stream.0.len() * 2 / 3;
                for count in [blocks.len(), blocks.len() + 1] {
                    let (a, b) =
                        (read_blocks(&stream.0[..cut], count, len), read_blocks_long(&stream.0[..cut], count, len));
                    assert_eq!(a.0, b, "{w} x {h}: cut short");
                    assert!(!a.1, "{w} x {h}: cut short, and told");
                }
            }
            for (x0, y0) in [(0, 0), (-37, 15), (70, -100), (300, 7)] {
                for init_shown in [false, true] {
                    let p = Picture { w, h, plane: Plane::Colour, blocks: colour.clone(), init_shown, whole: true };
                    let (mut quick, mut long) = (Raster::new(w + 20, h + 9), Raster::new(w + 20, h + 9));
                    put_colour(&mut quick, &p, x0, y0);
                    put_colour_long(&mut long, &p, x0, y0);
                    assert!(same_raster(&quick, &long), "{w} x {h} at {x0}, {y0}: colour laid");
                    let p = Picture { w, h, plane: Plane::Alpha, blocks: mask.clone(), init_shown, whole: true };
                    let (mut quick, mut long) = (Raster::new(w + 20, h + 9), Raster::new(w + 20, h + 9));
                    put_mask(&mut quick, &p, x0, y0);
                    put_mask_long(&mut long, &p, x0, y0);
                    assert!(same_raster(&quick, &long), "{w} x {h} at {x0}, {y0}, {init_shown}: mask laid");
                }
            }
        }
    }

    /// A mask that hides all it doesn't store takes no more for that than one that shows it: at 10,000 px a tile
    /// at each place was 377 MB a masked layer.
    #[test]
    fn a_mask_that_hides_what_it_doesnt_store_takes_one_tile_for_all_of_it() {
        let blocks = vec![None; 40 * 40];
        let p = Picture { w: 10_000, h: 10_000, plane: Plane::Alpha, blocks, init_shown: false, whole: true };
        let mut m = Raster::new(10_000, 10_000);
        put_mask(&mut m, &p, 0, 0);
        assert!((0..10_000).step_by(999).all(|i| m.pixel(i, 9_999 - i) == [0, 0, 0, 255]));
        let mut tiles: Vec<*const Tile> = Vec::new();
        for ty in 0..157 {
            tiles.extend((0..157).filter_map(|tx| m.tile(tx, ty)).map(std::sync::Arc::as_ptr));
        }
        assert_eq!(tiles.len(), 157 * 157);
        tiles.sort_unstable();
        tiles.dedup();
        assert!(tiles.len() <= 4, "{}", tiles.len());
    }

    /// Writing and reading a page timed: the quick ways against the ones a block and a pixel at a
    /// time (`--release --ignored --nocapture`).
    #[test]
    #[ignore]
    fn blocks_timed() {
        let r = patchy(2894, 4093, 5);
        let t = std::time::Instant::now();
        let quick = block_stream(&colour_blocks(&r), COLOUR_BLOCK);
        let wrote = t.elapsed().as_secs_f64() * 1000.0;
        let t = std::time::Instant::now();
        let long = block_stream_long(&colour_blocks_long(&r), COLOUR_BLOCK);
        let wrote_long = t.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(quick, long);
        let count = colour_blocks(&r).len();
        let t = std::time::Instant::now();
        let p = Picture {
            w: r.width(),
            h: r.height(),
            plane: Plane::Colour,
            blocks: read_blocks(&quick.0, count, COLOUR_BLOCK).0,
            init_shown: false,
            whole: true,
        };
        let mut back = Raster::new(r.width(), r.height());
        put_colour(&mut back, &p, 0, 0);
        let read = t.elapsed().as_secs_f64() * 1000.0;
        let t = std::time::Instant::now();
        let p = Picture {
            w: r.width(),
            h: r.height(),
            plane: Plane::Colour,
            blocks: read_blocks_long(&quick.0, count, COLOUR_BLOCK),
            init_shown: false,
            whole: true,
        };
        let mut back_long = Raster::new(r.width(), r.height());
        put_colour_long(&mut back_long, &p, 0, 0);
        let read_long = t.elapsed().as_secs_f64() * 1000.0;
        assert!(same_raster(&back, &back_long));
        println!(
            "a layer written in {wrote:.0} ms (one at a time {wrote_long:.0}), read in {read:.0} ms (one at a time {read_long:.0})"
        );
    }

    #[test]
    fn damaged_files_are_refused_not_crashed_on() {
        assert!(read(b"nothing").is_err());
        let (doc, first) = sample();
        let bytes = write(&doc, first);
        for cut in [30, 100, bytes.len() / 2, bytes.len() - 20] {
            let _ = read(&bytes[..cut]);
        }
        let mut bad = bytes.clone();
        for b in bad.iter_mut().skip(200).step_by(97) {
            *b ^= 0x5A;
        }
        let _ = read(&bad);
    }

    /// Writes files for opening in the app we match (by hand: `CLIP_OUT=<folder> cargo test -p
    /// craftstudiopaint-core --lib clip::tests::write_samples -- --ignored`).
    #[test]
    #[ignore]
    fn write_samples() {
        let Some(dir) = std::env::var_os("CLIP_OUT") else { return };
        let dir = std::path::PathBuf::from(dir);
        let (doc, first) = sample();
        std::fs::write(dir.join("ours_layers.clip"), write(&doc, first)).unwrap();
        let blank = Document::new(1600, 1200, 72);
        let chosen = blank.layers[0].id;
        std::fs::write(dir.join("ours_blank.clip"), write(&blank, chosen)).unwrap();
        // a bigger picture over several blocks, a hidden layer, no paper
        let mut big = Document::new(1000, 700, 350);
        big.paper.present = false;
        let id = big.layers[0].id;
        if let Some(l) = big.layer_mut(id) {
            for y in 0..700 {
                for x in 0..1000 {
                    let a = ((x + y) % 256) as u8;
                    if (x / 50 + y / 50) % 2 == 0 {
                        l.pixels.set_pixel(x, y, [a / 2, 0, a, a]);
                    }
                }
            }
        }
        let hidden = big.add_above(Some(id), LayerKind::Raster);
        if let Some(l) = big.layer_mut(hidden) {
            l.visible = false;
            l.name = "Hidden".into();
            for y in 300..400 {
                for x in 300..900 {
                    l.pixels.set_pixel(x, y, [255, 200, 0, 255]);
                }
            }
        }
        std::fs::write(dir.join("ours_big.clip"), write(&big, hidden)).unwrap();
    }

    /// Reads the files in `CLIP_IN` (by hand) and lists what came back.
    #[test]
    #[ignore]
    fn read_samples() {
        let Some(dir) = std::env::var_os("CLIP_IN") else { return };
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("clip") {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            match read(&bytes) {
                Ok((doc, chosen, whole)) => {
                    eprintln!("read whole: {whole}");
                    eprintln!(
                        "{}: {}x{} {} dpi, paper {:?}, chosen {chosen}",
                        path.display(),
                        doc.width,
                        doc.height,
                        doc.dpi,
                        doc.paper
                    );
                    fn show(list: &[Layer], depth: usize) {
                        for l in list {
                            let painted = l.pixels.painted_bounds();
                            eprintln!(
                                "{:indent$}{} {:?} visible {} opacity {:.2} {:?} mask {} painted {:?}",
                                "",
                                l.name,
                                l.kind,
                                l.visible,
                                l.opacity,
                                l.blend,
                                l.mask.is_some(),
                                painted,
                                indent = depth * 2
                            );
                            show(&l.children, depth + 1);
                        }
                    }
                    show(&doc.layers, 1);
                }
                Err(e) => eprintln!("{}: {e}", path.display()),
            }
        }
    }

    /// A `.clip` file of a root folder holding one vector layer at `offset` whose lines' list
    /// holds `lines` (and its balloons' list `balloons`, when given).
    fn vector_file(lines: &[u8], balloons: Option<&[u8]>, offset: (i64, i64)) -> Vec<u8> {
        let canvas_cols = [
            ("MainId", "INTEGER"),
            ("CanvasUnit", "INTEGER"),
            ("CanvasWidth", "REAL"),
            ("CanvasHeight", "REAL"),
            ("CanvasResolution", "REAL"),
            ("CanvasRootFolder", "INTEGER"),
            ("CanvasCurrentLayer", "INTEGER"),
        ];
        let canvas = vec![vec![
            Value::Int(1),
            Value::Int(0),
            Value::Real(200.0),
            Value::Real(100.0),
            Value::Real(72.0),
            Value::Int(1),
            Value::Int(2),
        ]];
        let layer_cols = [
            ("MainId", "INTEGER"),
            ("LayerType", "INTEGER"),
            ("LayerName", "TEXT"),
            ("LayerVisibility", "INTEGER"),
            ("LayerOpacity", "INTEGER"),
            ("LayerFolder", "INTEGER"),
            ("LayerFirstChildIndex", "INTEGER"),
            ("LayerNextIndex", "INTEGER"),
            ("LayerOffsetX", "INTEGER"),
            ("LayerOffsetY", "INTEGER"),
            ("VectorNormalStrokeIndex", "INTEGER"),
            ("VectorNormalBalloonIndex", "INTEGER"),
        ];
        let layers = vec![
            vec![
                Value::Int(1),
                Value::Int(ROOT_TYPE),
                Value::Text(String::new()),
                Value::Int(1),
                Value::Int(256),
                Value::Int(1),
                Value::Int(2),
                Value::Int(0),
                Value::Int(0),
                Value::Int(0),
                Value::Int(0),
                Value::Int(0),
            ],
            vec![
                Value::Int(2),
                Value::Int(0),
                Value::Text("Lines".into()),
                Value::Int(1),
                Value::Int(256),
                Value::Int(0),
                Value::Int(0),
                Value::Int(0),
                Value::Int(offset.0),
                Value::Int(offset.1),
                Value::Int(1),
                Value::Int(if balloons.is_some() { 2 } else { 0 }),
            ],
        ];
        let name = |k: u8| -> Vec<u8> { format!("extrnlid{:032X}", k).into_bytes() };
        let list_cols =
            [("MainId", "INTEGER"), ("CanvasId", "INTEGER"), ("LayerId", "INTEGER"), ("VectorData", "BLOB")];
        let mut lists = vec![vec![Value::Int(1), Value::Int(1), Value::Int(2), Value::Blob(name(1))]];
        let mut payloads = vec![(name(1), lines.to_vec())];
        if let Some(b) = balloons {
            lists.push(vec![Value::Int(2), Value::Int(1), Value::Int(2), Value::Blob(name(2))]);
            payloads.push((name(2), b.to_vec()));
        }
        let db = sqlitewrite::write(&[
            NewTable::new("Canvas", &canvas_cols, &[], canvas),
            NewTable::new("Layer", &layer_cols, &[], layers),
            NewTable::new("VectorObjectList", &list_cols, &[], lists),
        ]);
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&0u64.to_be_bytes());
        out.extend_from_slice(&24u64.to_be_bytes());
        for (n, p) in payloads {
            out.extend_from_slice(b"CHNKExta");
            out.extend_from_slice(&((56 + p.len()) as u64).to_be_bytes());
            out.extend_from_slice(&40u64.to_be_bytes());
            out.extend_from_slice(&n);
            out.extend_from_slice(&(p.len() as u64).to_be_bytes());
            out.extend(p);
        }
        out.extend_from_slice(b"CHNKSQLi");
        out.extend_from_slice(&(db.len() as u64).to_be_bytes());
        out.extend(db);
        out.extend_from_slice(b"CHNKFoot");
        out.extend_from_slice(&0u64.to_be_bytes());
        out
    }

    #[test]
    fn a_vector_layers_lines_read_as_lines_with_their_kinds() {
        use super::vector::tests::object;
        use craftstudiopaint_engine::vector::CurveKind;
        // a straight line across and a spline under it, in layer pixels, the layer 10 px right
        let mut lines = object(
            92,
            76,
            0x2011,
            [0, 0, 0],
            2.0,
            &[(10.0, 20.0, true, 1.0, 1.0, vec![]), (150.0, 20.0, false, 1.0, 1.0, vec![])],
        );
        lines.extend(object(
            88,
            72,
            0x2081,
            [0, 0, 255],
            1.5,
            &[
                (10.0, 60.0, false, 1.0, 1.0, vec![]),
                (60.0, 80.0, false, 1.0, 1.0, vec![]),
                (110.0, 60.0, false, 1.0, 1.0, vec![]),
            ],
        ));
        // not whole: the lines' brush style (number 7) isn't in the file
        let (doc, chosen, whole) = read(&vector_file(&lines, None, (10, 0))).unwrap();
        assert!(!whole);
        let l = doc.layer(chosen).unwrap();
        assert_eq!((l.kind, l.name.as_str(), l.strokes.len()), (LayerKind::Vector, "Lines", 2));
        assert_eq!((l.strokes[0].curve, l.strokes[1].curve), (CurveKind::Polyline, CurveKind::Spline));
        assert_eq!((l.strokes[0].path[0].x, l.strokes[0].path[0].y), (20.0, 20.0));
        assert_eq!(l.strokes[1].controls().len(), 3);
        assert_eq!(l.strokes[1].colour, Rgba::new(0.0, 0.0, 1.0, 1.0));
        // drawn from its lines: ink on each, none between
        assert!(l.pixels.pixel(80, 20)[3] > 200 && l.pixels.pixel(80, 40)[3] == 0);
        assert!(l.pixels.pixel(70, 80)[3] > 0 && l.pixels.pixel(70, 80)[2] > 200);
        // a balloon kept in the layer's balloons' list too: the layer comes back as its picture
        let balloon = object(96, 80, 0x3188, [0, 0, 0], 1.0, &[(0.0, 0.0, false, 1.0, 1.0, vec![])]);
        let (doc, chosen, _) = read(&vector_file(&lines, Some(&balloon), (10, 0))).unwrap();
        let l = doc.layer(chosen).unwrap();
        assert_eq!((l.kind, l.strokes.len()), (LayerKind::Raster, 0));
    }

    #[test]
    fn vector_layers_are_written_as_lines_and_read_back_whole() {
        use craftstudiopaint_engine::stroke::PathPoint;
        use craftstudiopaint_engine::subtool::{AntiAliasing, BrushSettings};
        use craftstudiopaint_engine::vector::{CurveKind, VectorStroke};
        use std::sync::Arc;
        let p0 = PathPoint {
            x: 0.0,
            y: 0.0,
            pressure: 1.0,
            tilt: 1.0,
            azimuth: 0.0,
            twist: 0.0,
            time: 0.0,
            speed: 0.0,
            scale: 1.0,
            opacity: 1.0,
        };
        let along =
            |pts: &[(f32, f32)]| -> Vec<PathPoint> { pts.iter().map(|&(x, y)| PathPoint { x, y, ..p0 }).collect() };
        // a pen's wave, widening, fading in its middle, a strong edge at half hardness
        let mut wave =
            along(&(0..=240).map(|i| (30.0 + i as f32, 100.0 + 30.0 * (i as f32 / 40.0).sin())).collect::<Vec<_>>());
        for (i, p) in wave.iter_mut().enumerate() {
            p.scale = 0.5 + i as f32 / 240.0;
            p.opacity = if (100..=140).contains(&i) { 0.4 } else { 1.0 };
        }
        let mut pen = BrushSettings::round(6.0);
        pen.anti_aliasing = AntiAliasing::Strong;
        pen.tip.hardness = 50.0;
        let line = |path: Vec<PathPoint>, settings: BrushSettings, curve, pins: Vec<usize>, corners: Vec<usize>| {
            Arc::new(VectorStroke {
                fitted: !pins.is_empty(),
                path,
                pins,
                corners,
                settings: Arc::new(settings),
                colour: Rgba::new(1.0, 0.0, 0.0, 1.0),
                sub: Rgba::new(1.0, 1.0, 1.0, 1.0),
                zoom: 1.0,
                seed: 77,
                curve,
                held: None,
            })
        };
        // a closed rectangle of straight pieces at half opacity, its corners kept
        let mut rect: Vec<(f32, f32)> = Vec::new();
        let sides: [((f32, f32), (f32, f32)); 3] =
            [((40.0, 20.0), (120.0, 20.0)), ((120.0, 20.0), (120.0, 60.0)), ((120.0, 60.0), (40.0, 20.0))];
        for ((ax, ay), (bx, by)) in sides {
            let n = (bx - ax).hypot(by - ay).round() as usize;
            rect.extend((0..n).map(|k| (ax + (bx - ax) * k as f32 / n as f32, ay + (by - ay) * k as f32 / n as f32)));
        }
        rect.push((40.0, 20.0));
        let mut thin = BrushSettings::round(3.0);
        thin.ink.opacity = 50.0;
        let corners = vec![80, 120];
        let last = rect.len() - 1;
        let lines = vec![
            line(wave.clone(), pen, CurveKind::Quadratic, Vec::new(), Vec::new()),
            line(along(&rect), thin, CurveKind::Polyline, vec![80, 120, last], corners),
        ];
        let mut doc = Document::new(300, 200, 72);
        let first = doc.layers.last().map(|l| l.id);
        let id = doc.add_above(first, LayerKind::Vector);
        if let Some(l) = doc.layer_mut(id) {
            l.strokes = lines.clone();
            l.name = "Inks".into();
        }
        doc.redraw(id);
        let (back, chosen, whole) = read(&write(&doc, id)).unwrap();
        assert!(whole);
        let l = back.layer(chosen).unwrap();
        assert_eq!((l.kind, l.name.as_str(), l.strokes.len()), (LayerKind::Vector, "Inks", 2));
        let (a, r): (&VectorStroke, &VectorStroke) = (&l.strokes[0], &l.strokes[1]);
        assert_eq!((a.curve, r.curve), (CurveKind::Quadratic, CurveKind::Polyline));
        // the wave runs where it ran, its widths and fades with it
        let near =
            |s: &VectorStroke, x: f32, y: f32| s.path.iter().map(|p| (p.x - x).hypot(p.y - y)).fold(f32::MAX, f32::min);
        assert!(
            wave.iter().all(|p| near(a, p.x, p.y) < 0.6),
            "{:?}",
            wave.iter().map(|p| near(a, p.x, p.y)).fold(0.0, f32::max)
        );
        let at = |s: &VectorStroke, x: f32| {
            *s.path.iter().min_by(|p, q| (p.x - x).abs().total_cmp(&(q.x - x).abs())).unwrap()
        };
        assert!((at(a, 30.0).scale - 0.5).abs() < 0.02 && (at(a, 270.0).scale - 1.5).abs() < 0.02);
        assert!((at(a, 150.0).opacity - 0.4).abs() < 0.02 && (at(a, 60.0).opacity - 1.0).abs() < 0.02);
        assert_eq!(
            (a.settings.anti_aliasing, a.settings.tip.hardness, a.settings.size_px()),
            (AntiAliasing::Strong, 50.0, 6.0)
        );
        assert_eq!(a.colour, Rgba::new(1.0, 0.0, 0.0, 1.0));
        // the rectangle closed, its corners kept, at half opacity
        assert_eq!(r.controls().len(), 4);
        let (f, e) = (r.path[0], r.path[r.path.len() - 1]);
        assert!((f.x - e.x).abs() < 1e-3 && (f.y - e.y).abs() < 1e-3);
        assert_eq!(r.corners.len(), 2);
        assert!((r.settings.ink.opacity - 50.0).abs() < 1e-3);
        // drawn again from its lines
        assert!(l.pixels.pixel(80, 20)[3] > 0);
    }

    #[test]
    fn pressure_lines_are_written_with_their_dynamics_and_read_back_whole_with_their_curves() {
        use craftstudiopaint_engine::dynamics::{Effector, PRESSURE, TILT};
        use craftstudiopaint_engine::stroke::PathPoint;
        use craftstudiopaint_engine::subtool::BrushSettings;
        use craftstudiopaint_engine::vector::{CurveKind, VectorStroke};
        use std::sync::Arc;
        // a pen's line: its size follows the pressure on a bent graph from a fifth, its density
        // the pressure and the tilt, at 60 %; the pen presses harder, leans and speeds up
        let bent = Curve::new(&[(0.0, 0.0), (0.3, 0.7), (1.0, 1.0)]);
        let mut pen = BrushSettings::round(16.0);
        pen.size_effector =
            Effector { on: PRESSURE, pressure_min: 0.2, pressure_curve: bent.clone(), ..Effector::off() };
        pen.tip.flow = 60.0;
        pen.tip.flow_effector = Effector { on: PRESSURE | TILT, pressure_min: 0.5, tilt_min: 0.25, ..Effector::off() };
        let path: Vec<PathPoint> = (0..=200)
            .map(|i| PathPoint {
                x: 50.0 + i as f32,
                y: 60.0,
                pressure: i as f32 / 200.0,
                tilt: 1.0 - i as f32 / 400.0,
                azimuth: 0.0,
                twist: 0.0,
                time: f64::from(i) * 0.01,
                speed: i as f32 * 20.0,
                scale: 1.0,
                opacity: 1.0,
            })
            .collect();
        let line = Arc::new(VectorStroke {
            path,
            pins: Vec::new(),
            corners: Vec::new(),
            fitted: false,
            settings: Arc::new(pen.clone()),
            colour: Rgba::new(0.0, 0.0, 0.0, 1.0),
            sub: Rgba::new(1.0, 1.0, 1.0, 1.0),
            zoom: 1.0,
            seed: 5,
            curve: CurveKind::Quadratic,
            held: None,
        });
        let mut doc = Document::new(300, 120, 72);
        let first = doc.layers.last().map(|l| l.id);
        let id = doc.add_above(first, LayerKind::Vector);
        if let Some(l) = doc.layer_mut(id) {
            l.strokes = vec![line];
        }
        doc.redraw(id);
        let bytes = write(&doc, id);
        // the file: a graph row for each curve once (the size's bent one first, then the density's
        // straight pressure and its tilt's), the style naming them, the points keeping the pressure
        // and an untouched width
        let sqli = u64::from_be_bytes(bytes[48..56].try_into().unwrap()) as usize;
        let db = sqlite::open(&bytes[sqli + 16..]).unwrap();
        let graphs = effector_graphs(&Rows::of(&db, "BrushEffectorGraphData"));
        assert_eq!(graphs.len(), 3);
        assert_eq!(
            (&graphs[&1], &graphs[&2], &graphs[&3]),
            (&bent, &Curve::linear(), &craftstudiopaint_engine::dynamics::default_tilt_curve())
        );
        let manager = Rows::of(&db, "BrushStyleManager");
        assert_eq!(manager.int(&manager.rows[0], "FirstGraphData"), 1);
        let styles = brush_styles(&Rows::of(&db, "BrushStyle"), &graphs);
        let st = &styles[&1];
        assert!(st.plain);
        assert_eq!((st.size.on, st.size.pressure_min, &st.size.pressure_curve), (PRESSURE, 0.2, &bent));
        assert_eq!((st.density.on, st.density.tilt_min, st.flow), (PRESSURE | TILT, 0.25, 60.0));
        let lists = Rows::of(&db, "VectorObjectList");
        let mut chunks: HashMap<Vec<u8>, &[u8]> = HashMap::new();
        let mut at = 24usize;
        while let (Some(tag), Some(len)) = (bytes.get(at..at + 8), bytes.get(at + 8..at + 16)) {
            let len = u64::from_be_bytes(len.try_into().unwrap()) as usize;
            if tag == b"CHNKExta" {
                chunks.insert(bytes[at + 24..at + 64].to_vec(), &bytes[at + 72..at + 16 + len]);
            }
            at += 16 + len;
        }
        let objs = vector_objects(&lists, &chunks, lists.int(&lists.rows[0], "MainId"));
        let pts = &objs[0].points;
        assert!(
            pts.iter().all(|p| (p.width - 1.0).abs() < 1e-6),
            "{:?}",
            pts.iter().map(|p| p.width).collect::<Vec<_>>()
        );
        assert!(pts[0].pressure < 0.05 && pts[pts.len() - 1].pressure > 0.95);
        assert!(pts[pts.len() - 1].tilt < 0.55 && pts[pts.len() - 1].velocity > 0.3);
        // read back whole, the line as drawn: thin where the pen was light, its curve's width in
        // the middle, full at the end
        let (back, chosen, whole) = read(&bytes).unwrap();
        assert!(whole);
        let l = back.layer(chosen).unwrap();
        let s = &l.strokes[0].settings;
        assert_eq!((&s.size_effector.pressure_curve, s.size_effector.pressure_min), (&bent, 0.2));
        assert_eq!((s.tip.flow, s.tip.flow_effector.on), (60.0, PRESSURE | TILT));
        let at = |x: f32| *l.strokes[0].path.iter().min_by(|p, q| (p.x - x).abs().total_cmp(&(q.x - x).abs())).unwrap();
        assert!((at(150.0).pressure - 0.5).abs() < 0.02 && (at(150.0).tilt - 0.75).abs() < 0.02);
        assert!(
            (craftstudiopaint_engine::dynamics::velocity_input(at(150.0).speed)
                - craftstudiopaint_engine::dynamics::velocity_input(2000.0))
            .abs()
                < 0.02
        );
        let inked = |d: &Document, layer: LayerId, x: u32| {
            let p = &d.layer(layer).unwrap().pixels;
            (0..120).filter(|y| p.pixel(x, *y)[3] > 128).count() as i32
        };
        for x in [60, 120, 150, 200, 245] {
            let (was, now) = (inked(&doc, id, x), inked(&back, chosen, x));
            assert!((was - now).abs() <= 1, "x {x}: {was} then {now}");
        }
        assert!(inked(&back, chosen, 60) < inked(&back, chosen, 245) - 6);
    }

    #[test]
    fn a_brush_style_with_inputs_or_more_keeps_its_lines_from_being_written_back() {
        let cols = ["MainId", "SizeEffector", "Hardness", "AntiAlias", "PatternStyle", "IntervalEffector"];
        let word = |w: &[u32]| Value::Blob(w.iter().flat_map(|w| w.to_be_bytes()).collect());
        let rows = Rows {
            columns: cols.iter().enumerate().map(|(i, c)| ((*c).to_owned(), i)).collect(),
            rows: vec![
                // a plain round brush, half hard, no anti-aliasing
                vec![Value::Int(1), word(&[1]), Value::Real(0.5), Value::Int(0), Value::Int(0), word(&[0])],
                // its size following the pen's pressure, the effector cut short
                vec![Value::Int(2), word(&[0x11]), Value::Real(1.0), Value::Int(3), Value::Int(0), word(&[0])],
                // a pattern
                vec![Value::Int(3), Value::Null, Value::Null, Value::Null, Value::Int(1), Value::Null],
                // its size following the pen's pressure on graph 4
                vec![
                    Value::Int(4),
                    word(&[0x11, 0.2f32.to_bits(), 4]),
                    Value::Real(1.0),
                    Value::Int(1),
                    Value::Int(0),
                    word(&[0]),
                ],
                // its size following the starting and ending to a half; its gap the pressure
                vec![
                    Value::Int(5),
                    word(&[0x101, 0.5f32.to_bits()]),
                    Value::Real(1.0),
                    Value::Int(1),
                    Value::Int(0),
                    word(&[0]),
                ],
                vec![Value::Int(6), word(&[1]), Value::Real(1.0), Value::Int(1), Value::Int(0), word(&[0x11, 0, 4])],
            ],
        };
        let bent = Curve::new(&[(0.0, 0.0), (0.5, 0.9), (1.0, 1.0)]);
        let styles = brush_styles(&rows, &[(4, bent.clone())].into());
        let s1 = &styles[&1];
        assert_eq!(
            (s1.plain, s1.hardness, s1.anti_aliasing, s1.flow, s1.size.is_on()),
            (true, 50.0, craftstudiopaint_engine::subtool::AntiAliasing::None, 100.0, false)
        );
        assert!(!styles[&2].plain && !styles[&3].plain);
        assert_eq!(styles[&3].hardness, 100.0);
        // the pen's pressure on its graph: plain, the size's dynamics as kept
        let s4 = &styles[&4];
        assert!(s4.plain);
        assert_eq!((s4.size.on, s4.size.pressure_min, &s4.size.pressure_curve), (0x10, 0.2, &bent));
        // the starting and ending on its size: plain, the minimum kept; a gap taking an input: not
        let s5 = &styles[&5];
        assert!(s5.plain && !s5.size.is_on());
        assert_eq!((s5.size_in_out, s5.density_in_out), (Some(0.5), None));
        assert!(!styles[&6].plain);
        // a list is whole when every line's style is plain
        let obj = |style: u32| vector::KeptObject {
            flags: 0x11,
            points: Vec::new(),
            colour: Rgba::new(0.0, 0.0, 0.0, 1.0),
            sub: Rgba::new(1.0, 1.0, 1.0, 1.0),
            opacity: 1.0,
            radius: Some(1.0),
            style: Some(style),
        };
        assert!(vector::all_plain(&[obj(1), obj(1)], &styles));
        assert!(!vector::all_plain(&[obj(1), obj(2)], &styles));
        assert!(!vector::all_plain(&[obj(9)], &styles));
        // the style rows written fill every column
        assert_eq!(style_row(1, 0, &styles[&4], &mut |_| 1).len(), STYLE_COLUMNS.len());
    }

    #[test]
    fn only_what_a_picture_holds_past_the_canvas_counts_as_there() {
        let of = |plane: Plane, w: u32, h: u32, init_shown: bool, blocks: Vec<Option<Vec<u8>>>| Picture {
            w,
            h,
            plane,
            blocks,
            init_shown,
            whole: true,
        };
        // a correction's picture is filled to its last blocks' ends, 300 × 200 of it the canvas's: nothing
        let full = || vec![Some(vec![255u8; COLOUR_BLOCK]); 2];
        assert!(!past_canvas(&of(Plane::Colour, 300, 200, false, full()), 0, 0, 300, 200));
        // stored in whole blocks around the canvas, nothing painted past it: nothing
        let mut one = vec![0u8; COLOUR_BLOCK];
        one[199 * 256 + 43] = 255;
        assert!(!past_canvas(&of(Plane::Colour, 512, 256, false, vec![None, Some(one)]), 0, 0, 300, 200));
        // a pixel past the right edge, one past the bottom edge, one a bit of a black and white picture
        for at in [199 * 256 + 44, 200 * 256] {
            let mut one = vec![0u8; COLOUR_BLOCK];
            one[at] = 1;
            assert!(past_canvas(&of(Plane::Colour, 512, 256, false, vec![None, Some(one)]), 0, 0, 300, 200));
        }
        let mut bits = vec![0u8; planes::MONO_BLOCK];
        bits[44 / 8] = 0x80 >> (44 % 8);
        let mono = of(Plane::Mono, 512, 256, false, vec![None, Some(bits)]);
        assert!(past_canvas(&mono, 0, 0, 300, 200) && !past_canvas(&mono, 0, 0, 301, 200));
        // a mask past the canvas as its unstored blocks are: nothing, whether they show or hide
        for (shown, v) in [(true, 255u8), (false, 0)] {
            let same = of(Plane::Alpha, 512, 256, shown, vec![None, Some(vec![v; ALPHA_BLOCK])]);
            assert!(!past_canvas(&same, 0, 0, 300, 200), "{shown}");
            let other = of(Plane::Alpha, 512, 256, shown, vec![None, Some(vec![255 - v; ALPHA_BLOCK])]);
            assert!(past_canvas(&other, 0, 0, 300, 200), "{shown}");
        }
        // a mask hiding all is kept as far as it goes; not one of a size only a damaged file names
        let hides = of(Plane::Alpha, 512, 256, false, vec![None; 2]);
        let mut r = Raster::new(300, 200);
        assert!(keep_past(&mut r, &hides, -256, 0, |r| put_mask(r, &hides, 0, 0)));
        assert_eq!(
            (r.pixel_at(-256, 0), r.pixel_at(-1, 255), r.pixel_at(-257, 0)),
            ([0, 0, 0, 255], [0, 0, 0, 255], [0; 4])
        );
        let vast = of(Plane::Alpha, 25_600, 25_600, false, vec![None; 10_000]);
        assert!(!keep_past(&mut r, &vast, 0, 0, |_| panic!("not laid")));
    }

    #[test]
    fn a_picture_of_a_size_no_picture_has_isnt_made_room_for() {
        let of = |w: u32, h: u32| Rows {
            columns: [("MainId", 0), ("Attribute", 1)].iter().map(|(c, i)| ((*c).to_owned(), *i)).collect(),
            rows: vec![vec![Value::Int(7), Value::Blob(attribute(Plane::Colour, w, h, &Init::Clear.words(), &[]))]],
        };
        // a canvas's, nothing stored yet: a place for each of its blocks
        let p = picture(&of(600, 300), &HashMap::new(), 7).expect("a picture");
        assert_eq!((p.w, p.h, p.blocks.len()), (600, 300, 6));
        // sides a damaged file names: no picture, and its layer reads as one that can't be written back
        assert!(picture(&of(0x0100_0000, 0x0100_0000), &HashMap::new(), 7).is_none());
        assert!(picture(&of(u32::MAX, u32::MAX), &HashMap::new(), 7).is_none());
    }
}
