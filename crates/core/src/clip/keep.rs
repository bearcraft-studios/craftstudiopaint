//! Saving back over a `.clip` file read before, keeping what this app doesn't edit: the file read
//! is kept with the document ([`Document::kept`]); on writing, every layer still as it was read
//! (its look's simple settings aside: name, visibility, opacity, blending, clipping, locks, draft,
//! folder open, palette colour, the mask's switches) goes back as the file had it, its row and
//! its levels, lists and data chunks untouched, whatever kind it is; a layer changed is written
//! anew under its old number and id string; tables this app doesn't write go back whole with the
//! chunks they name; the canvas's and project's rows keep the columns this app doesn't write; the
//! brush and fill styles are kept beside ours (ours numbered after them); every table's next
//! number is raised past what it holds. A document resized since it was read keeps none of it.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use craftstudiopaint_engine::document::{Document, Kept, Layer, LayerBlend, LayerId};

use super::sqlite::{self, Schema, Value};
use super::{LAYER_COLUMNS, PAPER_TYPE, ROOT_TYPE, Writer, col};

/// The tables a layer's rows hang from by their `LayerId` (carried with a layer kept as it was).
const PER_LAYER: [&str; 5] = ["Mipmap", "MipmapInfo", "Offscreen", "LayerThumbnail", "VectorObjectList"];
/// The style tables: the file's rows kept beside ours, ours numbered after them.
pub(super) const STYLES: [&str; 3] = ["BrushStyle", "BrushEffectorGraphData", "FillStyle"];
/// Tables this app always writes whole itself (the canvas's and project's rows merged).
const OURS: [&str; 10] = [
    "Project",
    "CanvasItemBank",
    "CanvasItem",
    "Canvas",
    "CanvasPreview",
    "ExternalTableAndColumnName",
    "RemovedExternal",
    "ExternalChunk",
    "sqlite_sequence",
    "BrushStyleManager",
];

/// A file read, kept with its document.
pub(super) struct Source {
    bytes: Vec<u8>,
    /// Each layer read: its row's MainId and the layer as read (what it holds left out).
    layers: HashMap<LayerId, (i64, Layer)>,
    width: u32,
    height: u32,
    dpi: u32,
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
}

/// What the writer carries from the file read.
pub(super) struct Carry {
    pub tables: Vec<(String, Table)>,
    /// Its chunks' payloads by name.
    pub chunks: HashMap<Vec<u8>, Vec<u8>>,
    /// Layers kept as they were: our id to their row's MainId.
    pub kept: HashMap<LayerId, i64>,
    /// Layers changed since: our id to their row's MainId and id string.
    pub changed: HashMap<LayerId, (i64, String)>,
    /// The root folder's and the paper's rows' MainIds and id strings.
    pub root: Option<(i64, String)>,
    pub paper: Option<(i64, String)>,
    /// Rows carried with kept layers, by table: each by its columns' names.
    pub carried: HashMap<String, Vec<Named>>,
}

impl Carry {
    pub(super) fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|(n, _)| n == name).map(|(_, t)| t)
    }

    /// The highest MainId table `name` holds (0 for none).
    pub(super) fn top(&self, name: &str) -> i64 {
        self.table(name).map_or(0, |t| t.rows.iter().map(|r| t.int(r, "MainId")).max().unwrap_or(0))
    }
}

/// A file's tables by name and its chunks by name.
type Parsed = (Vec<(String, Table)>, HashMap<Vec<u8>, Vec<u8>>);

/// The file's tables and chunks (none when it can't be read).
fn parse(bytes: &[u8]) -> Option<Parsed> {
    let mut chunks = HashMap::new();
    let mut sqli = None;
    let first = bytes.get(16..24).and_then(|b| b.try_into().ok()).map_or(24, u64::from_be_bytes);
    let mut at = usize::try_from(first).ok().filter(|f| (24..bytes.len()).contains(f)).unwrap_or(24);
    while let (Some(tag), Some(len)) = (bytes.get(at..at + 8), bytes.get(at + 8..at + 16)) {
        let len = usize::try_from(u64::from_be_bytes(len.try_into().ok()?)).ok()?;
        let Some(body) = bytes.get(at + 16..(at + 16).saturating_add(len)) else { break };
        match tag {
            b"CHNKExta" => {
                if let (Some(name), Some(payload)) = (body.get(8..48), body.get(56..)) {
                    chunks.insert(name.to_vec(), payload.to_vec());
                }
            }
            b"CHNKSQLi" => sqli = Some(body),
            _ => {}
        }
        at += 16 + len;
    }
    let db = sqlite::open(sqli?)?;
    let mut tables = Vec::new();
    for (name, sql) in db.tables() {
        let schema = Schema::of(&sql);
        let Some(t) = db.table(&name) else { continue };
        let columns = schema.names.iter().cloned().zip(schema.types.iter().cloned()).collect();
        tables.push((name, Table { columns, rows: t.rows }));
    }
    Some((tables, chunks))
}

/// The layers of the file's tree in the order the reader numbers them (from 1, the root and the
/// paper not counted): each its row's MainId.
fn numbered(layers: &Table, root: i64) -> Vec<i64> {
    fn walk(parent: i64, depth: usize, layers: &Table, out: &mut Vec<i64>) {
        let row_of = |id: i64| layers.rows.iter().find(|r| layers.int(r, "MainId") == id);
        let Some(p) = row_of(parent) else { return };
        let mut id = layers.int(p, "LayerFirstChildIndex");
        let mut seen = HashSet::new();
        while id != 0 && seen.insert(id) && depth < 32 {
            let Some(row) = row_of(id) else { break };
            let kind = layers.int(row, "LayerType");
            if kind != PAPER_TYPE && kind != ROOT_TYPE {
                out.push(id);
                if layers.int(row, "LayerFolder") & 1 == 1 {
                    walk(id, depth + 1, layers, out);
                }
            }
            id = layers.int(row, "LayerNextIndex");
        }
    }
    let mut out = Vec::new();
    walk(root, 0, layers, &mut out);
    out
}

/// What document `doc`, just read from `bytes`, keeps of the file (none when it can't be read).
pub(super) fn kept(bytes: &[u8], doc: &Document) -> Option<Kept> {
    let (tables, _) = parse(bytes)?;
    let layers = tables.iter().find(|(n, _)| n == "Layer").map(|(_, t)| t)?;
    let canvas = tables.iter().find(|(n, _)| n == "Canvas").map(|(_, t)| t)?;
    let root = canvas.rows.first().map_or(0, |r| canvas.int(r, "CanvasRootFolder"));
    let mains = numbered(layers, root);
    let mut map = HashMap::new();
    for l in doc.all() {
        let Some(&main) = usize::try_from(l.id).ok().and_then(|i| i.checked_sub(1)).and_then(|i| mains.get(i)) else {
            continue;
        };
        map.insert(l.id, (main, own(l)));
    }
    Some(Kept(Arc::new(Source {
        bytes: bytes.to_vec(),
        layers: map,
        width: doc.width,
        height: doc.height,
        dpi: doc.dpi,
    })))
}

/// Layer `l` without what it holds.
fn own(l: &Layer) -> Layer {
    let mut c = l.clone();
    c.children = Vec::new();
    c
}

/// Layer `l` with its simple settings as `like`'s (what a kept row has them patched from).
fn settled(l: &Layer, like: &Layer) -> Layer {
    let mut c = own(l);
    c.name = like.name.clone();
    c.visible = like.visible;
    c.opacity = like.opacity;
    c.blend = like.blend;
    c.clip = like.clip;
    c.locked = like.locked;
    c.lock_alpha = like.lock_alpha;
    c.draft = like.draft;
    c.open = like.open;
    c.palette = like.palette;
    if let (Some(m), Some(n)) = (c.mask.as_mut(), like.mask.as_ref()) {
        m.enabled = n.enabled;
        m.linked = n.linked;
    }
    c
}

/// What the writer carries for `doc` (none when it wasn't read from a file, or was resized since).
pub(super) fn carry(doc: &Document) -> Option<Carry> {
    let source = doc.kept.as_ref()?.0.clone().downcast::<Source>().ok()?;
    if (source.width, source.height, source.dpi) != (doc.width, doc.height, doc.dpi) {
        return None;
    }
    let (tables, chunks) = parse(&source.bytes)?;
    let layers = tables.iter().find(|(n, _)| n == "Layer").map(|(_, t)| t)?;
    let uuid_of = |main: i64| -> String {
        let (Some(m), Some(u)) = (layers.at("MainId"), layers.at("LayerUuid")) else { return String::new() };
        layers
            .rows
            .iter()
            .find(|r| r.get(m).and_then(Value::as_int) == Some(main))
            .and_then(|r| r.get(u))
            .and_then(Value::as_text)
            .unwrap_or_default()
            .to_owned()
    };
    let mut kept = HashMap::new();
    let mut changed = HashMap::new();
    for l in doc.all() {
        let Some((main, read)) = source.layers.get(&l.id) else { continue };
        if settled(l, read) == *read {
            kept.insert(l.id, *main);
        } else {
            changed.insert(l.id, (*main, uuid_of(*main)));
        }
    }
    let canvas = tables.iter().find(|(n, _)| n == "Canvas").map(|(_, t)| t);
    let root = canvas.and_then(|c| c.rows.first().map(|r| c.int(r, "CanvasRootFolder"))).filter(|r| *r != 0);
    let paper = {
        let (t, m) = (layers.at("LayerType"), layers.at("MainId"));
        layers
            .rows
            .iter()
            .find(|r| t.and_then(|k| r.get(k)).and_then(Value::as_int) == Some(PAPER_TYPE))
            .and_then(|r| m.and_then(|k| r.get(k)).and_then(Value::as_int))
    };
    Some(Carry {
        root: root.map(|r| (r, uuid_of(r))),
        paper: paper.map(|p| (p, uuid_of(p))),
        tables,
        chunks,
        kept,
        changed,
        carried: HashMap::new(),
    })
}

/// A row of `t` as its columns' names and values.
fn named(t: &Table, row: &[Value]) -> Named {
    t.columns.iter().map(|(n, _)| n.clone()).zip(row.iter().cloned()).collect()
}

impl Writer {
    /// Layer `l` written as the file read had it (none when it isn't one kept as it was): its row
    /// (its simple settings as they are now), the rows hanging from it; a folder's layers written
    /// after, each as itself. Its MainId.
    pub(super) fn kept_layer(&mut self, doc: &Document, l: &Layer) -> Option<i64> {
        let carry = self.keep.as_mut()?;
        let main = *carry.kept.get(&l.id)?;
        let layers = carry.table("Layer")?;
        let row = layers.rows.iter().find(|r| layers.int(r, "MainId") == main)?.clone();
        // its keyframes turned on or off since: its row written anew (its type and its pictures
        // before the keys differ), under its old number and id string
        let keyed = doc
            .animation
            .as_ref()
            .and_then(craftstudiopaint_engine::animation::Animation::timeline)
            .is_some_and(|t| t.keys(l.id).is_some());
        if keyed != (layers.int(&row, "TimeLineLayerKeyFrameEnabled") != 0) {
            let uuid = layers.at("LayerUuid").and_then(|k| row.get(k)).and_then(Value::as_text).unwrap_or_default();
            let uuid = uuid.to_owned();
            carry.kept.remove(&l.id);
            carry.changed.insert(l.id, (main, uuid));
            return None;
        }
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
        // the simple settings as they are now
        let int = |row: &[Value], c: &str| row.get(col(c)).and_then(Value::as_int).unwrap_or(0);
        let set = |row: &mut [Value], c: &str, v: Value| {
            if let Some(slot) = row.get_mut(col(c)) {
                *slot = v;
            }
        };
        set(&mut fixed, "LayerName", Value::Text(l.name.clone()));
        let mask_bits = match &l.mask {
            Some(m) if l.frame.is_none() => i64::from(m.enabled) << 1,
            _ => int(&fixed, "LayerVisibility") & 2,
        };
        let visibility = i64::from(l.visible) | mask_bits | (int(&fixed, "LayerVisibility") & !3);
        set(&mut fixed, "LayerVisibility", Value::Int(visibility));
        set(&mut fixed, "LayerOpacity", Value::Int((l.opacity.clamp(0.0, 1.0) * 256.0).round() as i64));
        set(
            &mut fixed,
            "LayerComposite",
            Value::Int(match l.blend {
                LayerBlend::Through => super::THROUGH,
                LayerBlend::Mode(m) => i64::from(m.code()),
            }),
        );
        set(&mut fixed, "LayerClip", Value::Int(i64::from(l.clip)));
        let lock = int(&fixed, "LayerLock") & !0x11;
        set(&mut fixed, "LayerLock", Value::Int(lock | i64::from(l.locked) | if l.lock_alpha { 16 } else { 0 }));
        if l.is_folder() {
            let folder = int(&fixed, "LayerFolder") & !16;
            set(&mut fixed, "LayerFolder", Value::Int(folder | if l.open { 0 } else { 16 }));
        }
        if let Some(m) = l.mask.as_ref().filter(|_| l.frame.is_none()) {
            let sel = int(&fixed, "LayerSelect") & !256;
            set(&mut fixed, "LayerSelect", Value::Int(sel | if m.linked { 256 } else { 0 }));
        }
        let draft = int(&fixed, "OutputAttribute") & !1;
        set(&mut fixed, "OutputAttribute", Value::Int(draft | i64::from(l.draft)));
        match l.palette {
            Some(c) => {
                let channel = |shift: u32| Value::Int(i64::from((c >> shift) & 0xFF) * 0x0101_0101);
                set(&mut fixed, "LayerUsePaletteColor", Value::Int(1));
                set(&mut fixed, "LayerPaletteRed", channel(16));
                set(&mut fixed, "LayerPaletteGreen", channel(8));
                set(&mut fixed, "LayerPaletteBlue", channel(0));
            }
            None => set(&mut fixed, "LayerUsePaletteColor", Value::Int(0)),
        }
        // the rows hanging from it, as they were
        for name in PER_LAYER {
            let Some(t) = carry.table(name) else { continue };
            let rows: Vec<Named> = t.rows.iter().filter(|r| t.int(r, "LayerId") == main).map(|r| named(t, r)).collect();
            carry.carried.entry(name.to_owned()).or_default().extend(rows);
        }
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
            if let Some(row) = self.layers.iter_mut().find(|r| r.get(col("MainId")) == Some(&Value::Int(main)))
                && let Some(slot) = row.get_mut(col("LayerFirstChildIndex"))
            {
                *slot = Value::Int(first);
            }
        }
        Some(main)
    }

    /// Column `column` of the row layer `l` had in the file read, when it was changed since.
    pub(super) fn source_value(&self, l: &Layer, column: &str) -> Option<Value> {
        let carry = self.keep.as_ref()?;
        let (main, _) = carry.changed.get(&l.id)?;
        let t = carry.table("Layer")?;
        let row = t.rows.iter().find(|r| t.int(r, "MainId") == *main)?;
        t.at(column).and_then(|k| row.get(k)).cloned().filter(|v| *v != Value::Null)
    }

    /// The MainId and id string layer `l` had in the file read, when it was changed since.
    pub(super) fn changed_layer(&self, l: &Layer) -> Option<(i64, String)> {
        self.keep.as_ref()?.changed.get(&l.id).cloned()
    }

    /// The file's chunks the kept rows and tables name, added to the chunks written.
    pub(super) fn carry_chunks(&mut self) {
        let Some(carry) = self.keep.as_ref() else { return };
        let mut names: Vec<Vec<u8>> = Vec::new();
        let mut look = |v: &Value| {
            let b = match v {
                Value::Blob(b) => b.as_slice(),
                Value::Text(t) => t.as_bytes(),
                _ => return,
            };
            if b.len() == 40 && carry.chunks.contains_key(b) && !names.iter().any(|n| n == b) {
                names.push(b.to_vec());
            }
        };
        for rows in carry.carried.values() {
            for row in rows {
                for (_, v) in row {
                    look(v);
                }
            }
        }
        // (an animation written anew: the file's own timelines and tracks not carried)
        let anim = self.anim.is_some();
        for (name, t) in &carry.tables {
            if carried_whole(name) && !(anim && matches!(name.as_str(), "TimeLine" | "Track")) {
                for row in &t.rows {
                    for v in row {
                        look(v);
                    }
                }
            }
        }
        for n in names {
            if let Some(payload) = carry.chunks.get(&n) {
                self.chunks.push((String::from_utf8_lossy(&n).into_owned(), payload.clone()));
            }
        }
    }
}

/// Whether the file's table `name` goes back whole (one this app doesn't write; checked again
/// against what it did write).
fn carried_whole(name: &str) -> bool {
    !OURS.contains(&name) && !PER_LAYER.contains(&name) && !STYLES.contains(&name) && name != "Layer"
}

/// The tables written merged with the file's: `tables` each its name, columns (name, type) and
/// rows. Kept layers' rows join their tables; the file's style rows join ours; its other tables
/// this app didn't write come back whole; the canvas's, project's and animation bank's rows keep
/// the columns this app doesn't write; every table's rows renumbered, chains of styles linked
/// again, the registry's next numbers raised past what each table holds.
pub(super) fn merge(carry: &Carry, tables: &mut Vec<Spec>) {
    // the rows carried with kept layers, and the file's style rows
    for name in PER_LAYER {
        let cols = carry.table(name).map(|t| t.columns.clone()).unwrap_or_default();
        add(tables, name, &cols, carry.carried.get(name).cloned().unwrap_or_default());
    }
    for name in STYLES {
        let Some(t) = carry.table(name) else { continue };
        add(tables, name, &t.columns, t.rows.iter().map(|r| named(t, r)).collect());
        relink(tables, name);
    }
    first_links(tables);
    // the file's tables this app didn't write, whole
    let written: HashSet<String> = tables.iter().map(|(n, _, _)| n.clone()).collect();
    for (name, t) in &carry.tables {
        if carried_whole(name) && !written.contains(name) {
            tables.push((name.clone(), t.columns.clone(), t.rows.clone()));
        }
    }
    // the canvas's, project's and animation bank's columns this app doesn't write
    for name in ["Canvas", "Project", "AnimationCutBank"] {
        let (Some(t), Some((_, cols, rows))) = (carry.table(name), tables.iter_mut().find(|(n, _, _)| n == name))
        else {
            continue;
        };
        let (Some(src), Some(ours)) = (t.rows.first(), rows.first_mut()) else { continue };
        let keep_bank = name == "AnimationCutBank"
            && cols.iter().position(|(n, _)| n == "FirstTimeLine").and_then(|k| ours.get(k)).and_then(Value::as_int)
                == Some(0);
        for ((c, kind), v) in t.columns.iter().zip(src) {
            match cols.iter().position(|(n, _)| n == c) {
                Some(k) if keep_bank && c != "_PW_ID" && c != "MainId" => {
                    if let Some(slot) = ours.get_mut(k) {
                        *slot = v.clone();
                    }
                }
                Some(_) => {}
                None => {
                    cols.push((c.clone(), kind.clone()));
                    ours.push(v.clone());
                }
            }
        }
    }
    // every table's rows numbered afresh (nothing names a row's own number)
    for (_, cols, rows) in tables.iter_mut() {
        if let Some(k) = cols.iter().position(|(n, _)| n == "_PW_ID") {
            for r in rows.iter_mut() {
                if let Some(slot) = r.get_mut(k) {
                    *slot = Value::Null;
                }
            }
        }
    }
    // the registry's next numbers past what each table holds
    let tops: HashMap<String, i64> = tables
        .iter()
        .filter_map(|(n, cols, rows)| {
            let k = cols.iter().position(|(c, _)| c == "MainId")?;
            Some((n.clone(), rows.iter().filter_map(|r| r.get(k).and_then(Value::as_int)).max().unwrap_or(0)))
        })
        .collect();
    if let Some((_, cols, rows)) = tables.iter_mut().find(|(n, _, _)| n == "ElemScheme") {
        let (Some(t), Some(m)) =
            (cols.iter().position(|(c, _)| c == "TableName"), cols.iter().position(|(c, _)| c == "MaxIndex"))
        else {
            return;
        };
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

/// A style table's rows chained again by their numbers (each its next, the last none).
fn relink(tables: &mut [Spec], name: &str) {
    let Some((_, cols, rows)) = tables.iter_mut().find(|(n, _, _)| n == name) else { return };
    let (Some(m), Some(nx)) =
        (cols.iter().position(|(c, _)| c == "MainId"), cols.iter().position(|(c, _)| c == "NextIndex"))
    else {
        return;
    };
    rows.sort_by_key(|r| r.get(m).and_then(Value::as_int).unwrap_or(0));
    rows.dedup_by_key(|r| r.get(m).and_then(Value::as_int).unwrap_or(0));
    let ids: Vec<i64> = rows.iter().map(|r| r.get(m).and_then(Value::as_int).unwrap_or(0)).collect();
    for (k, r) in rows.iter_mut().enumerate() {
        if let Some(slot) = r.get_mut(nx) {
            *slot = Value::Int(ids.get(k + 1).copied().unwrap_or(0));
        }
    }
}

/// The style manager's first rows: each chain's lowest number.
fn first_links(tables: &mut [Spec]) {
    let first = |tables: &[Spec], name: &str| -> i64 {
        tables
            .iter()
            .find(|(n, _, _)| n == name)
            .and_then(|(_, cols, rows)| {
                let m = cols.iter().position(|(c, _)| c == "MainId")?;
                rows.iter().filter_map(|r| r.get(m).and_then(Value::as_int)).min()
            })
            .unwrap_or(0)
    };
    let (style, graph, fill) =
        (first(tables, "BrushStyle"), first(tables, "BrushEffectorGraphData"), first(tables, "FillStyle"));
    if let Some((_, cols, rows)) = tables.iter_mut().find(|(n, _, _)| n == "BrushStyleManager")
        && let Some(r) = rows.first_mut()
    {
        for (c, v) in [("FirstBrushStyle", style), ("FirstGraphData", graph), ("FirstFillStyle", fill)] {
            if let Some(slot) = cols.iter().position(|(n, _)| n == c).and_then(|k| r.get_mut(k)) {
                *slot = Value::Int(v);
            }
        }
    }
}

/// A file's tables and chunks (for checks).
#[cfg(test)]
pub(super) fn tests_parse(bytes: &[u8]) -> Parsed {
    parse(bytes).expect("a file")
}

/// A file of `tables` and `chunks` laid out as the format lays one out (for checks).
#[cfg(test)]
pub(super) fn tests_build(tables: &[(String, Table)], chunks: &HashMap<Vec<u8>, Vec<u8>>) -> Vec<u8> {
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
    out.extend_from_slice(b"CHNKFoot");
    out.extend_from_slice(&0u64.to_be_bytes());
    let total = out.len() as u64;
    out[8..16].copy_from_slice(&total.to_be_bytes());
    out
}
