//! Saving back over a `.clip` file read before, keeping what this app doesn't edit: the file read
//! is kept with the document ([`Document::kept`]); on writing, every layer still as it was read
//! (its look's simple settings aside: name, visibility, opacity, blending, clipping, locks, draft,
//! reference, folder open, palette colour, the mask's switches) goes back as the file had it, its
//! row, its levels, lists and data chunks untouched, whatever kind it is; a layer changed is
//! written anew under its old number and id string, with the settings of its row this app doesn't
//! know; the root's and the paper's rows go back likewise; tables this app doesn't write go back
//! whole with the chunks they name, and so do chunks nothing names and parts of the container of
//! kinds this app doesn't know; the canvas's, the project's and the banks' rows keep all this app
//! didn't change; timelines go back as they were while nothing in them changed; the brush and fill
//! styles are kept beside ours (ours numbered after them); every table's next number is raised
//! past what it holds. A document resized since it was read keeps none of it. What a save would
//! lose all the same is told by [`super::losses`].

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use craftstudiopaint_engine::animation::Animation;
use craftstudiopaint_engine::comps::LayerComps;
use craftstudiopaint_engine::document::{Document, Kept, Layer, LayerBlend, LayerId, Paper};
use craftstudiopaint_engine::fills::Expression;

use super::losses::Told;
use super::sqlite::{self, Schema, Value};
use super::{Init, LAYER_COLUMNS, PAPER_TYPE, Plane, ROOT_TYPE, Writer, channel, col};

/// The tables a layer's rows hang from by their `LayerId` (carried with a layer kept as it was).
const PER_LAYER: [&str; 5] = ["Mipmap", "MipmapInfo", "Offscreen", "LayerThumbnail", "VectorObjectList"];
/// The style tables: the file's rows kept beside ours, ours numbered after them.
pub(super) const STYLES: [&str; 3] = ["BrushStyle", "BrushEffectorGraphData", "FillStyle"];
/// Tables whose one row of ours is the file's with what this app changed (see [`settle`]).
const MERGED: [&str; 6] =
    ["Project", "CanvasItemBank", "Canvas", "CanvasPreview", "AnimationCutBank", "BrushStyleManager"];
/// The container's own lists (where the chunks are, the rows' counters): made anew.
const OWN_LISTS: [&str; 4] = ["ExternalTableAndColumnName", "RemovedExternal", "ExternalChunk", "sqlite_sequence"];
/// The timelines' tables.
const TIMELINES: [&str; 2] = ["TimeLine", "Track"];
/// The layer comps'.
const COMPS: [&str; 2] = super::comps::TABLES;
/// Layer columns naming rows of the tables hanging from it: a changed layer's are its new rows.
const NAMING: [&str; 6] = [
    "VectorNormalStrokeIndex",
    "VectorNormalFillIndex",
    "VectorNormalBalloonIndex",
    "ResizableOriginalMipmap",
    "ComicFrameLineMipmap",
    "TimeLineOriginalMaskMipmap",
];
/// Layer columns saying what its kind holds (how their names start): a changed layer's are written
/// from what it holds now.
const CONTENTS: [&str; 23] = [
    "CraftScene3D",
    "CraftFoil",
    "TextLayer",
    "VectorNormal",
    "MixSubColor",
    "Resizable",
    "ComicFrame",
    "GradationFill",
    "MonochromeFill",
    "FilterLayer",
    "FirstLayerObject",
    "EnableSelectLayerObject",
    "CurrentLayerObject",
    "Manager3D",
    "Flag3D",
    "HasNew",
    "HasPrimitive",
    "Has1_",
    "StreamLine",
    "LinkLayer",
    "MaterialContentType",
    "VoiceSpeak",
    "Camera2D",
];
/// Those of them that are settings beside the contents: kept with a layer still of its kind.
const BESIDE: [&str; 6] = [
    "MaterialContentType",
    "MixSubColorForEveryPlot",
    "VectorNormalType",
    "ResizableLockFlag",
    "ResizableBlackIndex",
    "TextLayerNameAutoChangeEnabled",
];

/// A file read, kept with its document.
pub(super) struct Source {
    bytes: Arc<Vec<u8>>,
    /// Each layer read.
    pub(super) layers: HashMap<LayerId, Read>,
    /// The document's size and resolution as read, its paper and its basic expression colour.
    size: (u32, u32, u32),
    paper: Paper,
    basic: Expression,
    /// The layer chosen as it opened.
    chosen: LayerId,
    /// The animation as read, and each animation folder's cels by name.
    animation: Option<Animation>,
    /// The layer comps as read, and the one shown.
    comps: (Arc<LayerComps>, Option<u128>),
    folders: Vec<(LayerId, Vec<String>)>,
    /// What of the whole file a save can lose, whichever layers changed.
    pub(super) told: Told,
}

/// A layer read: its row's MainId, the layer as read (what it holds left out), and what of it this
/// app doesn't read (lost when the layer is written anew), in words.
pub(super) struct Read {
    pub main: i64,
    pub layer: Layer,
    /// Its keyframes are on.
    keyed: bool,
    pub unread: Option<&'static str>,
}

/// A row as its columns' names and values.
pub(super) type Named = Vec<(String, Value)>;

/// A file's table as read: its columns with their declared types, and its rows.
pub(super) struct Table {
    pub columns: Vec<(String, String)>,
    pub rows: Vec<Vec<Value>>,
}

impl Table {
    fn at(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|(n, _)| n == name)
    }

    fn int(&self, row: &[Value], name: &str) -> i64 {
        self.at(name).and_then(|k| row.get(k)).and_then(Value::as_int).unwrap_or(0)
    }

    /// The row whose MainId is `main`.
    fn main(&self, main: i64) -> Option<&Vec<Value>> {
        let at = self.at("MainId")?;
        self.rows.iter().find(|r| r.get(at).and_then(Value::as_int) == Some(main))
    }
}

/// A part of the container of a kind this app doesn't know: its name, where its bytes are, and
/// whether it stands before the database.
pub(super) struct Part {
    pub tag: [u8; 8],
    pub body: Range<usize>,
    pub before: bool,
}

/// A file taken apart: its tables by name, where its chunks' payloads are by the chunks' names, the
/// container's other parts, and whether some of it couldn't be read.
pub(super) struct Parsed {
    pub tables: Vec<(String, Table)>,
    pub chunks: HashMap<Vec<u8>, Range<usize>>,
    pub parts: Vec<Part>,
    pub damaged: bool,
}

impl Parsed {
    pub(super) fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|(n, _)| n == name).map(|(_, t)| t)
    }
}

/// How a save writes the document's timelines.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Lines {
    /// As the file has them: nothing in them changed but the frame shown (each timeline's, by its
    /// place, where it did).
    Kept(Vec<(usize, u32)>),
    /// Anew.
    Anew,
    /// The document has none any more.
    Gone,
}

/// What the writer carries from the file read.
pub(super) struct Carry {
    source: Arc<Source>,
    file: Parsed,
    /// Layers kept as they were: our id to their row's MainId.
    kept: HashMap<LayerId, i64>,
    /// Layers changed since: our id to their row's MainId and id string.
    changed: HashMap<LayerId, (i64, String)>,
    /// The root folder's and the paper's rows' MainIds.
    root: Option<i64>,
    paper: Option<i64>,
    /// The rows of layers deleted since: what hangs from them goes with them.
    gone: HashSet<i64>,
    pub lines: Lines,
    /// The layer comps didn't change: the file's go back.
    pub comps: bool,
    /// What of the canvas's settings this app changed: the basic expression colour, the output
    /// frame, the onion skin.
    basic: bool,
    frame: bool,
    onion: bool,
    /// The document has timelines, the file had none.
    first_lines: bool,
    /// The timeline shown and whether the timelines are on, when they changed.
    shown: Option<(i64, i64)>,
    /// Rows carried with kept layers, by table: each by its columns' names.
    carried: HashMap<String, Vec<Named>>,
}

impl Carry {
    pub(super) fn table(&self, name: &str) -> Option<&Table> {
        self.file.table(name)
    }

    /// The row the file names as the layer chosen, while `chosen` still is the one it was opened with
    /// (the paper's, which this app doesn't choose, stays the file's).
    pub(super) fn still_chosen(&self, chosen: LayerId) -> Option<i64> {
        let canvas = self.table("Canvas")?;
        let row = canvas.int(canvas.rows.first()?, "CanvasCurrentLayer");
        (chosen == self.source.chosen && !self.gone.contains(&row) && self.table("Layer")?.main(row).is_some())
            .then_some(row)
    }

    /// Whether the file marks the layer chosen in its row.
    pub(super) fn marks_chosen(&self) -> bool {
        self.table("Layer").is_some_and(|t| t.rows.iter().any(|r| t.int(r, "LayerSelect") & 1 == 1))
    }

    /// The highest MainId table `name` holds (0 for none).
    pub(super) fn top(&self, name: &str) -> i64 {
        self.table(name).map_or(0, |t| t.rows.iter().map(|r| t.int(r, "MainId")).max().unwrap_or(0))
    }

    /// The payload of the file's chunk `name`.
    fn payload(&self, name: &[u8]) -> Option<&[u8]> {
        self.source.bytes.get(self.file.chunks.get(name)?.clone())
    }

    /// The container's parts of kinds this app doesn't know, those before the database or after it.
    pub(super) fn parts(&self, before: bool) -> Vec<u8> {
        let mut out = Vec::new();
        for p in self.file.parts.iter().filter(|p| p.before == before) {
            let body = self.source.bytes.get(p.body.clone()).unwrap_or_default();
            out.extend_from_slice(&p.tag);
            out.extend_from_slice(&(body.len() as u64).to_be_bytes());
            out.extend_from_slice(body);
        }
        out
    }

    /// Whether row `row` of table `t` hangs from a layer deleted since.
    fn orphan(&self, t: &Table, row: &[Value]) -> bool {
        t.at("LayerId").is_some() && self.gone.contains(&t.int(row, "LayerId"))
    }

    /// Whether the file's table `name` goes back whole: one this app doesn't write, or the
    /// timelines' and the layer comps' while they are kept.
    fn whole(&self, name: &str) -> bool {
        if TIMELINES.contains(&name) {
            return matches!(self.lines, Lines::Kept(_));
        }
        if COMPS.contains(&name) {
            return self.comps;
        }
        !MERGED.contains(&name)
            && !OWN_LISTS.contains(&name)
            && !PER_LAYER.contains(&name)
            && !STYLES.contains(&name)
            && name != "Layer"
    }
}

/// The file taken apart (none when it can't be read at all).
pub(super) fn parse(bytes: &[u8]) -> Option<Parsed> {
    let mut chunks = HashMap::new();
    let mut parts = Vec::new();
    let mut sqli: Option<&[u8]> = None;
    let mut damaged = false;
    let first = bytes.get(16..24).and_then(|b| b.try_into().ok()).map_or(24, u64::from_be_bytes);
    let mut at = usize::try_from(first).ok().filter(|f| (24..bytes.len()).contains(f)).unwrap_or(24);
    while let (Some(tag), Some(len)) = (bytes.get(at..at + 8), bytes.get(at + 8..at + 16)) {
        let len = usize::try_from(u64::from_be_bytes(len.try_into().ok()?)).ok()?;
        let Some(body) = bytes.get(at + 16..(at + 16).saturating_add(len)) else {
            damaged = true;
            break;
        };
        match tag {
            b"CHNKExta" => match body.get(8..48) {
                Some(name) if len >= 56 => {
                    chunks.insert(name.to_vec(), at + 16 + 56..at + 16 + len);
                }
                _ => damaged = true,
            },
            b"CHNKSQLi" => {
                damaged |= sqli.is_some();
                sqli = Some(body);
            }
            b"CHNKHead" | b"CHNKFoot" => {}
            _ => parts.push(Part { tag: tag.try_into().ok()?, body: at + 16..at + 16 + len, before: sqli.is_none() }),
        }
        at += 16 + len;
    }
    let db = sqlite::open(sqli?)?;
    let mut tables = Vec::new();
    // (the canvas's time-lapse isn't carried: it is written as it is now)
    for (name, sql) in db.tables().into_iter().filter(|(n, _)| n != super::LAPSE_TABLE) {
        let schema = Schema::of(&sql);
        // (a table kept by its key isn't one this app writes)
        damaged |= schema.without_rowid;
        let Some(t) = db.table(&name) else {
            damaged = true;
            continue;
        };
        let columns: Vec<(String, String)> = schema.names.iter().cloned().zip(schema.types.iter().cloned()).collect();
        damaged |= t.rows.iter().any(|r| r.len() != columns.len());
        tables.push((name, Table { columns, rows: t.rows }));
    }
    damaged |= db.damaged();
    Some(Parsed { tables, chunks, parts, damaged })
}

/// The layers of the file's tree in the order the reader numbers them (from 1, the root and the
/// paper not counted): each its row's MainId; and whether every layer row is in the tree, the paper
/// under every other.
fn numbered(layers: &Table, root: i64) -> (Vec<i64>, bool) {
    struct Walk {
        out: Vec<i64>,
        papers: usize,
        whole: bool,
    }
    fn walk(parent: i64, depth: usize, layers: &Table, w: &mut Walk) {
        let Some(p) = layers.main(parent) else {
            w.whole = false;
            return;
        };
        let mut id = layers.int(p, "LayerFirstChildIndex");
        w.whole &= id == 0 || depth < 32;
        let mut first = true;
        let mut seen = HashSet::new();
        while id != 0 && depth < 32 {
            let Some(row) = layers.main(id).filter(|_| seen.insert(id)) else {
                w.whole = false;
                break;
            };
            let kind = layers.int(row, "LayerType");
            if kind == PAPER_TYPE {
                w.papers += 1;
                w.whole &= depth == 0 && first && w.papers == 1;
            } else if kind == ROOT_TYPE {
                w.whole = false;
            } else {
                w.out.push(id);
                if layers.int(row, "LayerFolder") & 1 == 1 {
                    walk(id, depth + 1, layers, w);
                }
            }
            first = false;
            id = layers.int(row, "LayerNextIndex");
        }
    }
    let mut w = Walk { out: Vec::new(), papers: 0, whole: true };
    walk(root, 0, layers, &mut w);
    let once: HashSet<i64> = w.out.iter().copied().collect();
    let whole = w.whole && once.len() == w.out.len() && w.out.len() + w.papers + 1 == layers.rows.len();
    (w.out, whole)
}

/// Each animation folder of `doc` and its cels by name.
fn folders(doc: &Document) -> Vec<(LayerId, Vec<String>)> {
    doc.all()
        .iter()
        .filter(|l| l.anim_folder)
        .map(|l| (l.id, l.children.iter().map(|c| c.name.clone()).collect()))
        .collect()
}

/// Whether the file holds anything this app's own files don't: a table, a part of the container, a
/// setting of the canvas's or the project's.
fn more_than_ours(file: &Parsed) -> bool {
    let ours = |name: &str| {
        name == "Layer"
            || name == "CanvasItem"
            || MERGED.contains(&name)
            || OWN_LISTS.contains(&name)
            || PER_LAYER.contains(&name)
            || STYLES.contains(&name)
            || TIMELINES.contains(&name)
            || COMPS.contains(&name)
    };
    let known = |table: &str, column: &str| match table {
        "Canvas" => {
            column == "BrushStyleManager"
                || ["CropFrame", "TimeLine", "OnionSkin"].iter().any(|p| column.starts_with(p))
                || super::CANVAS_COLUMNS.iter().any(|(c, _)| *c == column)
        }
        "Project" => column == super::comps::PROJECT_COLUMN || super::PROJECT_COLUMNS.iter().any(|(c, _)| *c == column),
        "LayerComp" => super::comps::COMP_COLUMNS.iter().any(|(c, _)| *c == column),
        "LayerCompManager" => super::comps::MANAGER_COLUMNS.iter().any(|(c, _)| *c == column),
        "CanvasItem" => false,
        _ => true,
    };
    !file.parts.is_empty()
        || file.tables.iter().any(|(n, t)| {
            (!ours(n) && !t.rows.is_empty())
                || t.columns.iter().enumerate().any(|(k, (c, _))| {
                    !known(n, c) && t.rows.iter().any(|r| r.get(k).is_some_and(|v| *v != Value::Null))
                })
        })
}

/// What document `doc`, just read from `bytes`, keeps of the file (none when it can't be read):
/// `chosen` the layer chosen, `unread` what of a layer this app doesn't read, by its row's MainId; `timelines` whether the
/// file's timelines hold something it doesn't.
pub(super) fn kept(
    bytes: &Arc<Vec<u8>>,
    doc: &Document,
    chosen: LayerId,
    unread: &dyn Fn(i64, &Layer) -> Option<&'static str>,
    timelines: bool,
) -> Option<Kept> {
    let file = parse(bytes)?;
    let layers = file.table("Layer")?;
    let canvas = file.table("Canvas")?;
    let root = canvas.rows.first().map_or(0, |r| canvas.int(r, "CanvasRootFolder"));
    let (mains, tree) = numbered(layers, root);
    let mut map = HashMap::new();
    for l in doc.all() {
        let Some(&main) = usize::try_from(l.id).ok().and_then(|i| i.checked_sub(1)).and_then(|i| mains.get(i)) else {
            continue;
        };
        map.insert(l.id, Read { main, layer: own(l), keyed: keyed(doc, l.id), unread: unread(main, l) });
    }
    let told = Told { damaged: file.damaged || !tree, more: more_than_ours(&file), timelines };
    Some(Kept::new(Arc::new(Source {
        bytes: bytes.clone(),
        layers: map,
        size: (doc.width, doc.height, doc.dpi),
        paper: doc.paper,
        basic: doc.basic,
        chosen,
        animation: doc.animation.clone(),
        comps: (doc.comps.clone(), doc.comp_shown()),
        folders: folders(doc),
        told,
    })))
}

/// The file `doc` was read from (none for a document of another origin).
pub(super) fn source(doc: &Document) -> Option<Arc<Source>> {
    doc.kept.as_ref()?.file.clone().downcast::<Source>().ok()
}

/// Whether the canvas changed its shape or its resolution since `source` was read (nothing of the
/// file is carried then).
pub(super) fn reshaped(doc: &Document, source: &Source) -> bool {
    doc.kept.as_ref().is_some_and(|k| k.reshaped) || source.size != (doc.width, doc.height, doc.dpi)
}

/// Layer `l` without what it holds.
fn own(l: &Layer) -> Layer {
    let mut c = l.clone();
    c.children = Vec::new();
    c
}

/// Whether layer `l` is still as `read` was, its simple settings aside (a kept row has those set
/// where they changed), with what the timeline shows of it and what a file never keeps of it (its
/// rulers, where its palette colour shows: [`super::losses`] tells the rulers).
fn as_read(l: &Layer, read: &Layer) -> bool {
    let mut c = own(l);
    c.name = read.name.clone();
    c.visible = read.visible;
    c.opacity = read.opacity;
    c.blend = read.blend;
    c.clip = read.clip;
    c.locked = read.locked;
    c.lock_alpha = read.lock_alpha;
    c.draft = read.draft;
    c.reference = read.reference;
    c.open = read.open;
    c.palette = read.palette;
    c.palette_in_folder = read.palette_in_folder;
    c.palette_on_canvas = read.palette_on_canvas;
    c.rulers = read.rulers.clone();
    c.cel_hidden = read.cel_hidden;
    c.moved = read.moved;
    c.keyed = read.keyed;
    c.faint = read.faint;
    c.skin = read.skin;
    if let (Some(m), Some(n)) = (c.mask.as_mut(), read.mask.as_ref()) {
        m.enabled = n.enabled;
        m.linked = n.linked;
    }
    c == *read
}

/// Whether layer `l` of `doc` goes back as the file had it: still as `read` was, its keyframes on or
/// off as then (its row's type and the pictures before the keys differ otherwise).
pub(super) fn goes_back(doc: &Document, l: &Layer, read: &Read) -> bool {
    keyed(doc, l.id) == read.keyed && as_read(l, &read.layer)
}

/// Whether layer `id`'s keyframes are on, on any timeline.
pub(super) fn keyed(doc: &Document, id: LayerId) -> bool {
    doc.animation.iter().flat_map(|a| &a.timelines).any(|t| t.keys(id).is_some())
}

/// How the timelines of `doc`, read from `source`, are written: as the file has them while
/// nothing in them changed (timelines holding something this app doesn't read also when only the
/// frame shown did), else anew.
pub(super) fn lines(doc: &Document, source: &Source) -> Lines {
    let some = |a: &Option<Animation>| a.as_ref().is_some_and(|a| !a.timelines.is_empty());
    let (Some(a), Some(b)) = (&doc.animation, &source.animation) else {
        return match (some(&doc.animation), some(&source.animation)) {
            (false, true) => Lines::Gone,
            (true, false) => Lines::Anew,
            _ => Lines::Kept(Vec::new()),
        };
    };
    if a.timelines.is_empty() && !b.timelines.is_empty() {
        return Lines::Gone;
    }
    if a.timelines.len() != b.timelines.len()
        || folders(doc) != source.folders
        || doc.paper.present != source.paper.present
    {
        return Lines::Anew;
    }
    let mut frames = Vec::new();
    for (k, (t, was)) in a.timelines.iter().zip(&b.timelines).enumerate() {
        let mut still = t.clone();
        still.current = was.current;
        if still != *was {
            return Lines::Anew;
        }
        if t.current != was.current {
            frames.push((k, t.current));
        }
    }
    // (the tracks keep the values at the frame shown: written anew with it where that loses nothing)
    if frames.is_empty() || source.told.timelines { Lines::Kept(frames) } else { Lines::Anew }
}

/// What the writer carries for `doc` (none when it wasn't read from a file, or was resized since).
pub(super) fn carry(doc: &Document) -> Option<Carry> {
    let source = source(doc)?;
    if reshaped(doc, &source) {
        return None;
    }
    let file = parse(&source.bytes)?;
    let layers = file.table("Layer")?;
    let mut kept = HashMap::new();
    let mut changed = HashMap::new();
    for l in doc.all() {
        let Some(read) = source.layers.get(&l.id) else { continue };
        if goes_back(doc, l, read) {
            kept.insert(l.id, read.main);
        } else {
            let uuid = layers.main(read.main).and_then(|r| layers.at("LayerUuid").and_then(|k| r.get(k)));
            changed.insert(l.id, (read.main, uuid.and_then(Value::as_text).unwrap_or_default().to_owned()));
        }
    }
    let canvas = file.table("Canvas");
    let root = canvas.and_then(|c| c.rows.first().map(|r| c.int(r, "CanvasRootFolder"))).filter(|r| *r != 0);
    let paper = layers.rows.iter().find(|r| layers.int(r, "LayerType") == PAPER_TYPE).map(|r| layers.int(r, "MainId"));
    let mut gone: HashSet<i64> =
        source.layers.iter().filter(|(id, _)| doc.layer(**id).is_none()).map(|(_, r)| r.main).collect();
    gone.extend(paper.filter(|_| !doc.paper.present));
    // rows hanging from no layer there is go back as they are
    let mut carried: HashMap<String, Vec<Named>> = HashMap::new();
    for name in PER_LAYER {
        let Some(t) = file.table(name) else { continue };
        let stray = |r: &&Vec<Value>| layers.main(t.int(r, "LayerId")).is_none();
        carried.insert(name.to_owned(), t.rows.iter().filter(stray).map(|r| named(t, r)).collect());
    }
    let (a, b) = (&doc.animation, &source.animation);
    let shown = a.as_ref().zip(b.as_ref()).filter(|(a, b)| (a.current, a.enabled) != (b.current, b.enabled));
    Some(Carry {
        kept,
        changed,
        root,
        paper,
        gone,
        lines: lines(doc, &source),
        comps: doc.comps == source.comps.0 && doc.comp_shown() == source.comps.1,
        basic: doc.basic != source.basic,
        frame: a.as_ref().map(|a| a.frame) != b.as_ref().map(|b| b.frame),
        onion: a.as_ref().map(|a| &a.onion) != b.as_ref().map(|b| &b.onion),
        first_lines: a.is_some() && b.is_none(),
        shown: shown.map(|(a, _)| (a.current as i64, i64::from(a.enabled))),
        carried,
        file,
        source,
    })
}

/// A row of `t` as its columns' names and values.
fn named(t: &Table, row: &[Value]) -> Named {
    t.columns.iter().map(|(n, _)| n.clone()).zip(row.iter().cloned()).collect()
}

/// A layer row of the file as this app's: its fixed columns, and the others (each its name, type
/// and value).
type Split = (Vec<Value>, Vec<(String, String, Value)>);

fn split(layers: &Table, row: &[Value]) -> Split {
    let mut fixed = vec![Value::Null; LAYER_COLUMNS.len()];
    let mut extra = Vec::new();
    for ((name, kind), v) in layers.columns.iter().zip(row.iter()) {
        match LAYER_COLUMNS.iter().position(|(n, _)| n == name) {
            Some(k) => {
                if let Some(slot) = fixed.get_mut(k) {
                    *slot = v.clone();
                }
            }
            None => extra.push((name.clone(), kind.clone(), v.clone())),
        }
    }
    (fixed, extra)
}

/// Column `c` of a layer row's fixed ones as a whole number (0 for none).
fn int(row: &[Value], c: &str) -> i64 {
    row.get(col(c)).and_then(Value::as_int).unwrap_or(0)
}

fn set(row: &mut [Value], c: &str, v: Value) {
    if let Some(slot) = row.get_mut(col(c)) {
        *slot = v;
    }
}

/// Column `c`'s bits in `mask` set to `bits`, its others as they were.
fn set_bits(row: &mut [Value], c: &str, mask: i64, bits: i64) {
    let v = (int(row, c) & !mask) | (bits & mask);
    set(row, c, Value::Int(v));
}

/// The simple settings of `l` that differ from what was `read`, put in its kept row.
fn patch(l: &Layer, read: &Layer, row: &mut [Value], extra: &mut Vec<(String, String, Value)>) {
    if l.name != read.name {
        set(row, "LayerName", Value::Text(super::kinds::file_name(l).to_owned()));
        // (renamed, its name no longer says it is a foil layer)
        if let Some(v) = super::kinds::foil_value(l) {
            extra.retain(|(n, _, _)| n != super::kinds::FOIL_COLUMN);
            extra.push((super::kinds::FOIL_COLUMN.to_owned(), "INTEGER".to_owned(), v));
        }
    }
    if l.visible != read.visible {
        set_bits(row, "LayerVisibility", 1, i64::from(l.visible));
    }
    if let (Some(m), Some(n), None) = (&l.mask, &read.mask, &l.frame) {
        if m.enabled != n.enabled {
            set_bits(row, "LayerVisibility", 2, i64::from(m.enabled) << 1);
        }
        if m.linked != n.linked {
            set_bits(row, "LayerSelect", 256, i64::from(m.linked) << 8);
        }
    }
    if l.opacity != read.opacity {
        set(row, "LayerOpacity", Value::Int((l.opacity.clamp(0.0, 1.0) * 256.0).round() as i64));
    }
    if l.blend != read.blend {
        let code = match l.blend {
            LayerBlend::Through => super::THROUGH,
            LayerBlend::Mode(m) => i64::from(m.code()),
        };
        set(row, "LayerComposite", Value::Int(code));
    }
    if l.clip != read.clip {
        set(row, "LayerClip", Value::Int(i64::from(l.clip)));
    }
    if l.locked != read.locked {
        set_bits(row, "LayerLock", 1, i64::from(l.locked));
    }
    if l.lock_alpha != read.lock_alpha {
        set_bits(row, "LayerLock", 16, i64::from(l.lock_alpha) << 4);
    }
    if l.open != read.open && l.is_folder() {
        set_bits(row, "LayerFolder", 16, if l.open { 0 } else { 16 });
    }
    if l.draft != read.draft {
        set_bits(row, "OutputAttribute", 1, i64::from(l.draft));
    }
    if l.palette != read.palette {
        set(row, "LayerUsePaletteColor", Value::Int(i64::from(l.palette.is_some())));
        if let Some(c) = l.palette {
            for (name, shift) in [("LayerPaletteRed", 16), ("LayerPaletteGreen", 8), ("LayerPaletteBlue", 0)] {
                set(row, name, Value::Int(i64::from((c >> shift) & 0xFF) * 0x0101_0101));
            }
        }
    }
    if l.reference != read.reference {
        extra.retain(|(n, _, _)| n != super::REFERENCE);
        extra.push((super::REFERENCE.to_owned(), "INTEGER".to_owned(), Value::Int(i64::from(l.reference))));
    }
}

impl Writer {
    /// The rows hanging from the file's layer row `main` carried as they were (those `pick` takes,
    /// by their table's name).
    fn carry_hanging(&mut self, main: i64, pick: &dyn Fn(&str, &Table, &[Value]) -> bool) {
        let Some(carry) = self.keep.as_mut() else { return };
        for name in PER_LAYER {
            let Some(t) = carry.file.table(name) else { continue };
            let hangs = |r: &&Vec<Value>| t.int(r, "LayerId") == main && pick(name, t, r);
            let rows: Vec<Named> = t.rows.iter().filter(hangs).map(|r| named(t, r)).collect();
            carry.carried.entry(name.to_owned()).or_default().extend(rows);
        }
    }

    /// Layer `l` written as the file read had it (none when it isn't one kept as it was): its row
    /// (its simple settings as they are now), the rows hanging from it; a folder's layers written
    /// after, each as itself. Its MainId.
    pub(super) fn kept_layer(&mut self, doc: &Document, l: &Layer) -> Option<i64> {
        let carry = self.keep.as_ref()?;
        let main = *carry.kept.get(&l.id)?;
        let layers = carry.file.table("Layer")?;
        let row = layers.main(main)?;
        let (mut fixed, mut extra) = split(layers, row);
        let source = carry.source.clone();
        patch(l, &source.layers.get(&l.id)?.layer, &mut fixed, &mut extra);
        // its keys' own settings as they are now
        let keys = doc
            .animation
            .as_ref()
            .and_then(craftstudiopaint_engine::animation::Animation::timeline)
            .and_then(|t| t.keys(l.id));
        if let Some(k) = keys {
            set(&mut fixed, "TimeLineOriginalLayerOpacity", Value::Int(super::anim::steps(k.own_opacity())));
            set(&mut fixed, "TimeLineRenderFixAspectRatio", Value::Int(i64::from(k.keep_aspect)));
        }
        self.carry_hanging(main, &|_, _, _| true);
        self.kept_extra.entry(main).or_default().extend(extra);
        // its id string as the file had it (an animation's tracks name the layer by it)
        if let Some(Value::Text(u)) = fixed.get(col("LayerUuid")) {
            self.uuids.insert(l.id, u.clone());
        }
        // its place in the tree set again as it is written
        set(&mut fixed, "LayerNextIndex", Value::Int(0));
        set(&mut fixed, "LayerFirstChildIndex", Value::Int(0));
        self.layers.push(fixed);
        if l.is_folder() {
            let first = self.layer_list(doc, &l.children);
            if let Some(row) = self.layers.iter_mut().find(|r| r.get(col("MainId")) == Some(&Value::Int(main))) {
                set(row, "LayerFirstChildIndex", Value::Int(first));
            }
        }
        Some(main)
    }

    /// The root folder's row as the file read had it (none without one); its MainId.
    pub(super) fn kept_root(&mut self) -> Option<i64> {
        let carry = self.keep.as_ref()?;
        let main = carry.root?;
        let layers = carry.file.table("Layer")?;
        let (fixed, extra) = split(layers, layers.main(main)?);
        self.carry_hanging(main, &|_, _, _| true);
        self.kept_extra.entry(main).or_default().extend(extra);
        self.layers.push(fixed);
        Some(main)
    }

    /// The paper's row as the file read had it, its colour, eye and lock as they are now (none when
    /// the file had no paper); its MainId.
    pub(super) fn kept_paper(&mut self, doc: &Document) -> Option<i64> {
        let carry = self.keep.as_ref()?;
        let main = carry.paper?;
        let layers = carry.file.table("Layer")?;
        let (mut fixed, extra) = split(layers, layers.main(main)?);
        let (now, was) = (doc.paper, carry.source.paper);
        if now.visible != was.visible {
            set_bits(&mut fixed, "LayerVisibility", 1, i64::from(now.visible));
        }
        if now.locked != was.locked {
            set_bits(&mut fixed, "LayerLock", 1, i64::from(now.locked));
        }
        if now.colour == was.colour {
            self.carry_hanging(main, &|_, _, _| true);
        } else {
            let c = now.colour;
            for (name, v) in [("DrawColorMainRed", c.r), ("DrawColorMainGreen", c.g), ("DrawColorMainBlue", c.b)] {
                set(&mut fixed, name, Value::Int(channel(v)));
            }
            let render = self.pyramid(main, Plane::Colour, Init::Paper, None);
            let thumb = self.thumbnail(main, Some(c));
            set(&mut fixed, "LayerRenderMipmap", Value::Int(render));
            set(&mut fixed, "LayerRenderThumbnail", Value::Int(thumb));
        }
        self.kept_extra.entry(main).or_default().extend(extra);
        if let Some(Value::Text(u)) = fixed.get(col("LayerUuid")) {
            self.paper_uuid = Some(u.clone());
        }
        set(&mut fixed, "LayerNextIndex", Value::Int(0));
        self.layers.push(fixed);
        Some(main)
    }

    /// Row `row` of layer `l`, changed since it was read (its number `main`), given what its row in
    /// the file says that this app doesn't know: the other bits of the columns it writes, a layer
    /// colour switched off, its further columns (its contents' aside: those are written from what it
    /// holds now), the rulers it names.
    pub(super) fn carry_settings(&mut self, l: &Layer, main: i64, row: &mut [Value]) {
        let Some(carry) = self.keep.as_ref() else { return };
        let Some(layers) = carry.file.table("Layer").filter(|_| carry.changed.contains_key(&l.id)) else { return };
        let Some(old) = layers.main(main) else { return };
        let (fixed, extra) = split(layers, old);
        let read = carry.source.layers.get(&l.id);
        let same_kind = read.is_some_and(|r| r.layer.kind == l.kind && r.unread.is_none());
        for (c, ours) in [
            ("LayerVisibility", 3),
            ("LayerSelect", 256),
            ("LayerLock", 17),
            ("LayerFolder", 17),
            ("OutputAttribute", 3),
        ] {
            let was = int(&fixed, c) & !ours;
            let skip = (c == "LayerSelect" && l.frame.is_some()) || (c == "LayerFolder" && !l.is_folder());
            if was != 0 && !skip {
                let now = int(row, c) & ours;
                set(row, c, Value::Int(now | was));
            }
        }
        set(row, "LayerNoticeablePaletteColor", Value::Int(int(&fixed, "LayerNoticeablePaletteColor")));
        for c in ["DrawColorMainRed", "DrawColorMainGreen", "DrawColorMainBlue"] {
            if row.get(col(c)) == Some(&Value::Null) {
                set(row, c, fixed.get(col(c)).cloned().unwrap_or(Value::Null));
            }
        }
        let ours: HashSet<&str> = self.extra.get(&main).into_iter().flatten().map(|(n, _, _)| *n).collect();
        let goes = |n: &str| {
            let contents = CONTENTS.iter().any(|c| n.starts_with(c)) && !(same_kind && BESIDE.contains(&n));
            !ours.contains(n) && n != super::REFERENCE && !NAMING.contains(&n) && !contents
        };
        let carried: Vec<(String, String, Value)> =
            extra.into_iter().filter(|(n, _, v)| *v != Value::Null && goes(n)).collect();
        // the list of its rulers' lines
        let rulers = carried.iter().find(|(n, _, _)| n == "RulerVectorIndex").and_then(|(_, _, v)| v.as_int());
        self.kept_extra.entry(main).or_default().extend(carried);
        if let Some(list) = rulers {
            self.carry_hanging(main, &|name, t, r| name == "VectorObjectList" && t.int(r, "MainId") == list);
        }
    }

    /// Column `column` of the row layer `l` had in the file read, when it was changed since.
    pub(super) fn source_value(&self, l: &Layer, column: &str) -> Option<Value> {
        let carry = self.keep.as_ref()?;
        let (main, _) = carry.changed.get(&l.id)?;
        let t = carry.table("Layer")?;
        t.main(*main)?.get(t.at(column)?).cloned().filter(|v| *v != Value::Null)
    }

    /// The MainId and id string layer `l` had in the file read, when it was changed since.
    pub(super) fn changed_layer(&self, l: &Layer) -> Option<(i64, String)> {
        self.keep.as_ref()?.changed.get(&l.id).cloned()
    }

    /// The file's chunks the kept rows and tables name, and those nothing in the file names, added
    /// to the chunks written (in the order the file has them).
    pub(super) fn carry_chunks(&mut self) {
        let Some(carry) = self.keep.as_ref() else { return };
        fn name_of(v: &Value) -> Option<&[u8]> {
            v.as_bytes().filter(|b| b.len() == 40)
        }
        let mut names: HashSet<&[u8]> = HashSet::new();
        names.extend(carry.carried.values().flatten().flatten().filter_map(|(_, v)| name_of(v)));
        names.extend(self.kept_extra.values().flatten().filter_map(|(_, _, v)| name_of(v)));
        let mut every: HashSet<&[u8]> = HashSet::new();
        for (name, t) in carry.file.tables.iter().filter(|(n, _)| !OWN_LISTS.contains(&n.as_str())) {
            let whole = carry.whole(name) || MERGED.contains(&name.as_str());
            for row in &t.rows {
                let kept = whole && !carry.orphan(t, row);
                for n in row.iter().filter_map(name_of) {
                    every.insert(n);
                    if kept {
                        names.insert(n);
                    }
                }
            }
        }
        names.extend(carry.file.chunks.keys().map(Vec::as_slice).filter(|n| !every.contains(n)));
        let mut found: Vec<(usize, &[u8])> =
            names.iter().filter_map(|n| carry.file.chunks.get(*n).map(|r| (r.start, *n))).collect();
        found.sort_unstable();
        self.kept_chunks = found
            .into_iter()
            .filter(|(_, n)| carry.payload(n).is_some())
            .map(|(_, n)| (String::from_utf8_lossy(n).into_owned(), n.to_vec()))
            .collect();
    }

    /// The payload of chunk `name` of the file read.
    pub(super) fn kept_payload(&self, name: &[u8]) -> &[u8] {
        self.keep.as_ref().and_then(|k| k.payload(name)).unwrap_or_default()
    }
}

/// The tables written merged with the file's: `tables` each its name, columns (name, type) and
/// rows. Kept layers' rows join their tables; our style rows go after the file's; its other tables
/// this app didn't write come back whole (but the rows hanging from layers deleted since); the
/// canvas's, project's and banks' rows are the file's, with what this app changed; every table's
/// rows renumbered, the registry's next numbers raised past what each table holds.
pub(super) fn merge(carry: &Carry, tables: &mut Vec<Spec>) {
    for name in PER_LAYER {
        let cols = carry.table(name).map(|t| t.columns.clone()).unwrap_or_default();
        add(tables, name, &cols, carry.carried.get(name).cloned().unwrap_or_default());
    }
    // the canvas's, project's and banks' rows: the file's, with what this app changed
    for name in MERGED {
        let Some(t) = carry.table(name).filter(|t| !t.rows.is_empty()) else { continue };
        match tables.iter_mut().find(|(n, _, _)| n == name) {
            Some(ours) => settle(carry, t, ours),
            None => tables.push((name.to_owned(), t.columns.clone(), t.rows.clone())),
        }
    }
    for (name, first) in STYLES.into_iter().zip(["FirstBrushStyle", "FirstGraphData", "FirstFillStyle"]) {
        chain(carry, tables, name, first);
    }
    // the file's tables this app didn't write, whole
    for (name, t) in carry.file.tables.iter().filter(|(n, _)| carry.whole(n)) {
        let mut rows: Vec<Vec<Value>> = t.rows.iter().filter(|r| !carry.orphan(t, r)).cloned().collect();
        if let (Lines::Kept(frames), "TimeLine") = (&carry.lines, name.as_str()) {
            show_frames(carry, t, &mut rows, frames);
        }
        match tables.iter_mut().find(|(n, _, _)| n == name) {
            // (the canvas's items: this app writes their table empty)
            Some(ours) if ours.2.is_empty() => *ours = (name.clone(), t.columns.clone(), rows),
            Some(_) => {}
            None => tables.push((name.clone(), t.columns.clone(), rows)),
        }
    }
    renumber(carry, tables);
}

/// This app's one row of a table made the file's (`t`'s first) with what this app changed; the
/// file's further rows kept after it.
fn settle(carry: &Carry, t: &Table, ours: &mut Spec) {
    let (name, cols, rows) = ours;
    let (Some(src), Some(mine)) = (t.rows.first(), rows.first()) else { return };
    let kept_lines = matches!(carry.lines, Lines::Kept(_));
    let mut columns = t.columns.clone();
    let mut out = src.clone();
    for ((c, kind), v) in cols.iter().zip(mine) {
        let at = columns.iter().position(|(n, _)| n == c);
        let was = at.and_then(|k| out.get(k)).unwrap_or(&Value::Null);
        let animated = ["CropFrame", "OnionSkin", "TimeLine"].iter().any(|p| c.starts_with(p));
        // what this app changed, and what a file without it needs
        let v = match (name.as_str(), c.as_str()) {
            ("Canvas", "CanvasRootFolder" | "CanvasCurrentLayer") => v.clone(),
            ("Canvas", "CanvasDefaultColorTypeIndex" | "CanvasDefaultChannelOrder") if carry.basic => v.clone(),
            ("Canvas", "BrushStyleManager") if was.as_int().unwrap_or(0) == 0 => v.clone(),
            ("Canvas", c) if c.starts_with("CropFrame") && carry.frame => v.clone(),
            ("Canvas", c) if c.starts_with("OnionSkin") && carry.onion => v.clone(),
            ("Canvas", _) if animated && carry.first_lines && *was == Value::Null => v.clone(),
            ("CanvasPreview", c) if c.starts_with("Image") => v.clone(),
            ("Project", super::comps::PROJECT_COLUMN) => v.clone(),
            ("AnimationCutBank", "FirstTimeLine" | "CurrentIndex" | "Enable") if !kept_lines => v.clone(),
            ("AnimationCutBank", "CurrentIndex") if carry.shown.is_some() => Value::Int(carry.shown.map_or(0, |s| s.0)),
            ("AnimationCutBank", "Enable") if carry.shown.is_some() => Value::Int(carry.shown.map_or(0, |s| s.1)),
            _ => continue,
        };
        match at.and_then(|k| out.get_mut(k)) {
            Some(slot) => *slot = v,
            None => {
                columns.push((c.clone(), kind.clone()));
                out.push(v);
            }
        }
    }
    let width = columns.len();
    let mut all = vec![out];
    all.extend(t.rows.iter().skip(1).map(|r| {
        let mut r = r.clone();
        r.resize(width, Value::Null);
        r
    }));
    *cols = columns;
    *rows = all;
}

/// Our rows of style table `name` put after the file's: the file's chain of them goes on into
/// ours, and the manager's column `first` starts at ours when the file had none.
fn chain(carry: &Carry, tables: &mut Vec<Spec>, name: &str, first: &str) {
    let int_at = |r: &[Value], k: usize| r.get(k).and_then(Value::as_int).unwrap_or(0);
    // ours, numbered in their chain's order
    let ours = tables
        .iter()
        .find(|(n, _, _)| n == name)
        .and_then(|(_, cols, rows)| {
            let k = cols.iter().position(|(c, _)| c == "MainId")?;
            rows.iter().map(|r| int_at(r, k)).min()
        })
        .unwrap_or(0);
    let file = carry.table(name).filter(|t| !t.rows.is_empty());
    let manager = carry.table("BrushStyleManager");
    let start = manager.and_then(|t| t.rows.first().map(|r| t.int(r, first))).unwrap_or(0);
    // (a file naming no first one: its lowest)
    let lowest = || file.map_or(0, |t| t.rows.iter().map(|r| t.int(r, "MainId")).min().unwrap_or(0));
    let start = if start == 0 { lowest() } else { start };
    if let Some(t) = file {
        let mut rows: Vec<Named> = t.rows.iter().map(|r| named(t, r)).collect();
        // the last of the file's chain
        let mut seen = HashSet::new();
        let (mut id, mut last) = (start, 0);
        while let Some(r) = t.main(id).filter(|_| id != 0 && seen.insert(id)) {
            last = id;
            id = t.int(r, "NextIndex");
        }
        let main = |r: &Named| r.iter().find(|(c, _)| c == "MainId").and_then(|(_, v)| v.as_int());
        if ours != 0
            && last != 0
            && let Some(r) = rows.iter_mut().find(|r| main(r) == Some(last))
            && let Some((_, v)) = r.iter_mut().find(|(c, _)| c == "NextIndex")
        {
            *v = Value::Int(ours);
        }
        // (the file's before ours)
        let before = tables.iter().find(|(n, _, _)| n == name).map_or(0, |(_, _, rows)| rows.len());
        add(tables, name, &t.columns, rows);
        if let Some((_, _, rows)) = tables.iter_mut().find(|(n, _, _)| n == name) {
            let before = before.min(rows.len());
            rows.rotate_left(before);
        }
    }
    let begins = if start != 0 { start } else { ours };
    if let Some((_, cols, rows)) = tables.iter_mut().find(|(n, _, _)| n == "BrushStyleManager")
        && let Some(slot) =
            cols.iter().position(|(c, _)| c == first).and_then(|k| rows.first_mut().and_then(|r| r.get_mut(k)))
        && slot.as_int().unwrap_or(0) != begins
    {
        *slot = Value::Int(begins);
    }
}

/// The kept timelines' rows `rows` of table `t` with the frame shown set where it changed
/// (`frames`: each timeline's place among them and its frame).
fn show_frames(carry: &Carry, t: &Table, rows: &mut [Vec<Value>], frames: &[(usize, u32)]) {
    let (Some(bank), Some(at)) = (carry.table("AnimationCutBank"), t.at("CurrentFrame")) else { return };
    // the timelines in their order, as the reader follows them
    let mut id = bank.rows.first().map_or(0, |r| bank.int(r, "FirstTimeLine"));
    let mut order = Vec::new();
    while id != 0 && !order.contains(&id) {
        order.push(id);
        id = t.main(id).map_or(0, |r| t.int(r, "NextTimeLine"));
    }
    for (k, frame) in frames {
        let Some(&main) = order.get(*k) else { continue };
        if let Some(slot) = rows.iter_mut().find(|r| t.int(r, "MainId") == main).and_then(|r| r.get_mut(at)) {
            *slot = Value::Real(f64::from(*frame));
        }
    }
}

/// Every table's rows numbered afresh (nothing names a row's own number), this app's rows naming
/// the file's canvas and animation bank by their numbers, and the registry's next numbers raised
/// past what each table holds.
fn renumber(carry: &Carry, tables: &mut [Spec]) {
    let first = |n: &str| carry.table(n).and_then(|t| t.rows.first().map(|r| t.int(r, "MainId"))).unwrap_or(0);
    let (canvas, bank) = (first("Canvas"), first("AnimationCutBank"));
    let anew = carry.lines == Lines::Anew;
    for (name, cols, rows) in tables.iter_mut() {
        let at = |n: &str| cols.iter().position(|(c, _)| c == n);
        if let Some(k) = at("_PW_ID") {
            rows.iter_mut().filter_map(|r| r.get_mut(k)).for_each(|v| *v = Value::Null);
        }
        if let Some(k) = at("CanvasId").filter(|_| canvas > 1) {
            let ours = rows.iter_mut().filter_map(|r| r.get_mut(k)).filter(|v| **v == Value::Int(1));
            ours.for_each(|v| *v = Value::Int(canvas));
        }
        if let Some(k) = at("BankId").filter(|_| anew && bank != 0 && TIMELINES.contains(&name.as_str())) {
            rows.iter_mut().filter_map(|r| r.get_mut(k)).for_each(|v| *v = Value::Int(bank));
        }
    }
    let tops: HashMap<String, i64> = tables
        .iter()
        .filter_map(|(n, cols, rows)| {
            let k = cols.iter().position(|(c, _)| c == "MainId")?;
            Some((n.clone(), rows.iter().filter_map(|r| r.get(k).and_then(Value::as_int)).max().unwrap_or(0)))
        })
        .collect();
    if let Some((_, cols, rows)) = tables.iter_mut().find(|(n, _, _)| n == "ElemScheme") {
        let at = |n: &str| cols.iter().position(|(c, _)| c == n);
        let (Some(t), Some(m)) = (at("TableName"), at("MaxIndex")) else { return };
        for r in rows.iter_mut() {
            let top = r.get(t).and_then(Value::as_text).and_then(|n| tops.get(n)).copied().unwrap_or(0);
            if let Some(slot) = r.get_mut(m)
                && slot.as_int().unwrap_or(0) < top
            {
                *slot = Value::Int(top);
            }
        }
    }
}

/// The columns naming chunks as the file lists them, then those of this app's (`ours`) it doesn't
/// list whose tables are written (`tables`).
pub(super) fn naming_columns(carry: &Carry, ours: &[(&str, &str)], tables: &[Spec]) -> Vec<Vec<Value>> {
    let file = carry.table("ExternalTableAndColumnName");
    let mut out: Vec<Vec<Value>> =
        file.into_iter().flat_map(|t| &t.rows).map(|r| r.iter().take(2).cloned().collect()).collect();
    for (table, column) in ours {
        let row = vec![Value::Text((*table).to_owned()), Value::Text((*column).to_owned())];
        if !out.contains(&row) && tables.iter().any(|(n, _, rows)| n == table && !rows.is_empty()) {
            out.push(row);
        }
    }
    out
}

/// The layer columns a kept layer's simple settings and its place in the tree are in.
const SIMPLE: [&str; 16] = [
    "LayerName",
    "LayerVisibility",
    "LayerOpacity",
    "LayerComposite",
    "LayerClip",
    "LayerLock",
    "LayerFolder",
    "LayerSelect",
    "OutputAttribute",
    "LayerUsePaletteColor",
    "LayerPaletteRed",
    "LayerPaletteGreen",
    "LayerPaletteBlue",
    super::REFERENCE,
    "LayerNextIndex",
    "LayerFirstChildIndex",
];

/// Whether `bytes`, just written for `doc`, hold what they should: they read back undamaged, with
/// every layer of the document in the tree, and, of a file read before, every layer kept as the
/// file had it (its row, the rows hanging from it and their data) and every table carried, row for
/// row. A last look before a file of the user's is written over.
pub(super) fn sound(doc: &Document, bytes: &[u8]) -> bool {
    let Some(new) = parse(bytes).filter(|p| !p.damaged) else { return false };
    let Some((layers, canvas)) = new.table("Layer").zip(new.table("Canvas")) else { return false };
    let root = canvas.rows.first().map_or(0, |r| canvas.int(r, "CanvasRootFolder"));
    let (tree, whole) = numbered(layers, root);
    if !whole || tree.len() != doc.all().len() {
        return false;
    }
    let Some(carry) = carry(doc) else { return true };
    // a row of the file's as it must be in the new one: every value but its own number and `but`
    let same = |t: &Table, row: &[Value], u: &Table, other: &[Value], but: &[&str]| {
        t.columns.iter().zip(row).all(|((c, _), v)| {
            let skip = c == "_PW_ID" || but.contains(&c.as_str());
            skip || u.at(c).and_then(|k| other.get(k)).unwrap_or(&Value::Null) == v
        })
    };
    let data = |row: &[Value]| {
        row.iter().filter_map(|v| v.as_bytes().filter(|b| b.len() == 40)).all(|n| {
            let written = new.chunks.get(n).and_then(|r| bytes.get(r.clone()));
            carry.payload(n).is_none_or(|old| written == Some(old))
        })
    };
    let Some(old) = carry.table("Layer") else { return false };
    let hanging = |main: i64| {
        PER_LAYER.iter().filter_map(|n| carry.table(n).map(|t| (*n, t))).all(|(n, t)| {
            t.rows.iter().filter(|r| t.int(r, "LayerId") == main).all(|r| {
                let found = new.table(n).and_then(|u| u.main(t.int(r, "MainId")).map(|o| (u, o)));
                found.is_some_and(|(u, o)| same(t, r, u, o, &[])) && data(r)
            })
        })
    };
    let layers_kept = carry.kept.values().all(|main| {
        let rows = old.main(*main).zip(layers.main(*main));
        rows.is_some_and(|(was, is)| same(old, was, layers, is, &SIMPLE)) && hanging(*main)
    });
    let comps = || new.table(COMPS[1]).map_or(0, |t| t.rows.len());
    layers_kept
        && (carry.comps || comps() == doc.comps.list.len() + 1 || (doc.comps.list.is_empty() && comps() == 0))
        && carry.file.tables.iter().filter(|(n, _)| carry.whole(n)).all(|(n, t)| {
            let rows: Vec<&Vec<Value>> = t.rows.iter().filter(|r| !carry.orphan(t, r)).collect();
            rows.is_empty()
                || new.table(n).is_some_and(|u| {
                    let pairs = || rows.iter().zip(&u.rows);
                    u.rows.len() == rows.len()
                        && pairs().all(|(r, o)| same(t, r, u, o, &["MaxIndex", "CurrentFrame"]) && data(r))
                })
        })
}

/// A table as written: its name, columns (name, type) and rows.
pub(super) type Spec = (String, Vec<(String, String)>, Vec<Vec<Value>>);

/// Rows (each by its columns' names) added to table `name` of `tables` (made with `cols` when
/// not there; columns it lacks added).
fn add(tables: &mut Vec<Spec>, name: &str, cols: &[(String, String)], rows: Vec<Named>) {
    if rows.is_empty() {
        return;
    }
    if !tables.iter().any(|(n, _, _)| n == name) {
        tables.push((name.to_owned(), cols.to_vec(), Vec::new()));
    }
    let Some((_, columns, rows_out)) = tables.iter_mut().find(|(n, _, _)| n == name) else { return };
    for row in rows {
        for (c, _) in &row {
            if !columns.iter().any(|(n, _)| n == c) {
                let kind = cols.iter().find(|(n, _)| n == c).map_or(String::new(), |(_, k)| k.clone());
                columns.push((c.clone(), kind));
                for r in rows_out.iter_mut() {
                    r.push(Value::Null);
                }
            }
        }
        let mut out = vec![Value::Null; columns.len()];
        for (c, v) in row {
            if let Some(slot) = columns.iter().position(|(n, _)| *n == c).and_then(|k| out.get_mut(k)) {
                *slot = v;
            }
        }
        rows_out.push(out);
    }
}

/// A file's tables and its chunks' payloads by name (for checks).
#[cfg(test)]
pub(super) type Pieces = (Vec<(String, Table)>, HashMap<Vec<u8>, Vec<u8>>);

#[cfg(test)]
pub(super) fn tests_parse(bytes: &[u8]) -> Pieces {
    let p = parse(bytes).expect("a file");
    let chunks = p.chunks.iter().map(|(n, r)| (n.clone(), bytes[r.clone()].to_vec())).collect();
    (p.tables, chunks)
}

/// A file of `tables` and `chunks` laid out as the format lays one out (for checks).
#[cfg(test)]
pub(super) fn tests_build(tables: &[(String, Table)], chunks: &HashMap<Vec<u8>, Vec<u8>>) -> Vec<u8> {
    tests_build_with(tables, chunks, &[])
}

/// [`tests_build`] with further parts in the container: each its name, its bytes and whether it
/// stands before the database.
#[cfg(test)]
pub(super) fn tests_build_with(
    tables: &[(String, Table)],
    chunks: &HashMap<Vec<u8>, Vec<u8>>,
    parts: &[([u8; 8], Vec<u8>, bool)],
) -> Vec<u8> {
    use super::sqlitewrite::{self, NewTable};
    let mut body = Vec::new();
    let mut offsets = Vec::new();
    let mut at = 24 + 16 + 40;
    for (name, payload) in chunks {
        offsets.push((name.clone(), at));
        let mut c = b"CHNKExta".to_vec();
        c.extend_from_slice(&((56 + payload.len()) as u64).to_be_bytes());
        c.extend_from_slice(&40u64.to_be_bytes());
        c.extend_from_slice(name);
        c.extend_from_slice(&(payload.len() as u64).to_be_bytes());
        c.extend_from_slice(payload);
        at += c.len();
        body.extend(c);
    }
    let sqls: Vec<String> = tables
        .iter()
        .map(|(n, t)| {
            let cols: Vec<(&str, &str)> = t.columns.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            super::create(n, &cols)
        })
        .collect();
    let new: Vec<NewTable> = tables
        .iter()
        .zip(&sqls)
        .map(|((n, t), sql)| {
            let rows = if n == "ExternalChunk" {
                offsets
                    .iter()
                    .map(|(name, o)| {
                        vec![Value::Text(String::from_utf8_lossy(name).into_owned()), Value::Int(*o as i64)]
                    })
                    .collect()
            } else {
                t.rows.clone()
            };
            NewTable { sql: Some(sql), rowid: t.at("_PW_ID"), ..NewTable::new(n, &[], &[], rows) }
        })
        .collect();
    let db = sqlitewrite::write(&new);
    let part = |out: &mut Vec<u8>, before: bool| {
        for (tag, bytes, _) in parts.iter().filter(|p| p.2 == before) {
            out.extend_from_slice(tag);
            out.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
            out.extend_from_slice(bytes);
        }
    };
    part(&mut body, true);
    let sqli_at = 24 + 16 + 40 + body.len();
    let mut out = b"CSFCHUNK".to_vec();
    out.extend_from_slice(&0u64.to_be_bytes());
    out.extend_from_slice(&24u64.to_be_bytes());
    out.extend_from_slice(b"CHNKHead");
    out.extend_from_slice(&40u64.to_be_bytes());
    out.extend_from_slice(&256u64.to_be_bytes());
    out.extend_from_slice(&(sqli_at as u64).to_be_bytes());
    out.extend_from_slice(&16u64.to_be_bytes());
    out.extend_from_slice(&[7; 16]);
    out.extend(body);
    out.extend_from_slice(b"CHNKSQLi");
    out.extend_from_slice(&(db.len() as u64).to_be_bytes());
    out.extend(db);
    part(&mut out, false);
    out.extend_from_slice(b"CHNKFoot");
    out.extend_from_slice(&0u64.to_be_bytes());
    let total = out.len() as u64;
    out[8..16].copy_from_slice(&total.to_be_bytes());
    out
}
