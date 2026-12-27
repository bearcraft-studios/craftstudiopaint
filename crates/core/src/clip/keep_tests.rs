//! Checks that saving over a `.clip` file loses nothing: files of every layer kind, given all a file
//! can hold that this app doesn't read, are saved back and compared with what they were, every
//! table, row, value and chunk; and that a save that would lose something is told.

use super::losses::{Loss, losses, project_keeps, reason};
use super::*;
use craftstudiopaint_engine::animation::{Animation, Timeline};
use craftstudiopaint_engine::canvas::{Turn, resized, turned};
use craftstudiopaint_engine::comic::{Balloon, BalloonShape};
use craftstudiopaint_engine::fills::{Border, Gradient};
use craftstudiopaint_engine::frames::FrameBorder;
use craftstudiopaint_engine::image_layer::ImageMaterial;
use craftstudiopaint_engine::rulers::Ruler;
use craftstudiopaint_engine::text::TextBox;

type Chunks = HashMap<Vec<u8>, Vec<u8>>;
type Spoil<'a> = &'a dyn Fn(&mut Vec<(String, keep::Table)>, &mut Chunks);

/// Nothing lost, and no difference.
const NONE: [Loss; 0] = [];
const SAME: [Differs; 0] = [];

/// A chunk's name ending in `k` (as the app names them).
fn named(k: u32) -> Vec<u8> {
    format!("extrnlid{k:032X}").into_bytes()
}

fn int(v: i64) -> Value {
    Value::Int(v)
}

fn words(s: &str) -> Value {
    Value::Text(s.into())
}

/// A table of columns `cols` ("name type ...") and `rows`.
fn table(cols: &str, rows: Vec<Vec<Value>>) -> keep::Table {
    let cols: Vec<&str> = cols.split(' ').collect();
    let columns = cols.chunks(2).map(|c| (c[0].to_owned(), c[1].to_owned())).collect();
    keep::Table { columns, rows }
}

fn at(t: &keep::Table, c: &str) -> usize {
    t.columns.iter().position(|(n, _)| n == c).unwrap_or_else(|| panic!("no column {c}"))
}

/// Sets column `c` of the rows of `t` `pick` takes (added, empty elsewhere, when it isn't there).
fn put(t: &mut keep::Table, c: &str, kind: &str, pick: impl Fn(&keep::Table, &[Value]) -> Option<Value>) {
    if !t.columns.iter().any(|(n, _)| n == c) {
        t.columns.push((c.into(), kind.into()));
        t.rows.iter_mut().for_each(|r| r.push(Value::Null));
    }
    let k = at(t, c);
    let set: Vec<Option<Value>> = t.rows.iter().map(|r| pick(t, r)).collect();
    for (r, v) in t.rows.iter_mut().zip(set) {
        if let Some(v) = v {
            r[k] = v;
        }
    }
}

fn tab<'a>(tables: &'a mut [(String, keep::Table)], name: &str) -> &'a mut keep::Table {
    &mut tables.iter_mut().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no table {name}")).1
}

/// Layers of every kind this app writes, each with something in it.
fn every_kind() -> Document {
    let mut d = Document::new(300, 200, 72);
    let first = d.layers[0].id;
    if let Some(l) = d.layer_mut(first) {
        l.name = "Painted".into();
        for x in 10..60 {
            l.pixels.set_pixel(x, 12, [200, 30, 60, 255]);
        }
        l.mask = Some(Mask::clear(300, 200));
    }
    let folder = d.add_above(Some(first), LayerKind::Folder);
    if let Some(l) = d.layer_mut(folder) {
        l.name = "Folder".into();
    }
    d.add_text(None, TextBox::new("Words", 20.0, 20.0, 30.0, Rgba::from_rgb_hex(0x3366CC)));
    let on = [Vec2::new(150.0, 20.0), Vec2::new(190.0, 50.0), Vec2::new(150.0, 80.0), Vec2::new(110.0, 50.0)];
    let corners = [Vec2::new(190.0, 20.0), Vec2::new(190.0, 80.0), Vec2::new(110.0, 80.0), Vec2::new(110.0, 20.0)];
    let shape = BalloonShape::Rounded { on, corners };
    d.add_balloon(None, Balloon::new(shape, 3.0, Rgba::BLACK, Rgba::WHITE));
    let mut border = FrameBorder::whole_canvas(300, 200, 5.0);
    border.frames[0].iter_mut().for_each(|p| *p = Vec2::new(p.x * 0.5 + 10.0, p.y * 0.5 + 10.0));
    d.add_frame_folder(None, border, true, false);
    d.add_fill(None, Rgba::from_rgb_hex(0x80C0FF));
    let gradient = d.add_above(None, LayerKind::Gradient);
    if let Some(l) = d.layer_mut(gradient) {
        l.gradient = Some(Gradient::new_layer(Rgba::BLACK, Rgba::WHITE, 300, 200));
    }
    let image = d.add_above(None, LayerKind::Image);
    let mut picture = Raster::new(20, 10);
    picture.set_pixel(3, 4, [9, 8, 7, 255]);
    if let Some(l) = d.layer_mut(image) {
        l.material = Some(ImageMaterial::new(picture, 30.0, 40.0));
        l.border = Border { on: true, thickness: 4.0, colour: Rgba::BLACK };
    }
    d.redraw(image);
    d
}

/// `bytes`, a file of ours, as another app could have saved it: the canvas in millimetres, the
/// project's and paper's own names, tables, columns, chunks and parts this app doesn't know, rulers
/// hanging from the first layer, patterns the brush styles' manager names, a registry.
fn foreign(bytes: &[u8]) -> Vec<u8> {
    let (mut tables, mut chunks) = keep::tests_parse(bytes);
    let canvas = tab(&mut tables, "Canvas");
    let (w, h) =
        (canvas.rows[0][at(canvas, "CanvasWidth")].clone(), canvas.rows[0][at(canvas, "CanvasHeight")].clone());
    let dpi = canvas.rows[0][at(canvas, "CanvasResolution")].clone();
    let mm = |v: &Value| match (v, &dpi) {
        (Value::Real(v), Value::Real(dpi)) => Value::Real(v / dpi * 25.4),
        _ => panic!("a canvas without its numbers"),
    };
    for (c, kind, v) in [
        ("CanvasUnit", "INTEGER", int(2)),
        ("CanvasWidth", "REAL", mm(&w)),
        ("CanvasHeight", "REAL", mm(&h)),
        ("CanvasDefaultToneLine", "REAL", Value::Real(42.5)),
        ("CanvasDoublePage", "INTEGER", int(1)),
        ("CanvasWorkTime", "INTEGER", int(12345)),
        ("CanvasSimulateSrcProfile", "BLOB", Value::Blob(vec![7; 5000])),
        ("GridDitch", "REAL", Value::Real(12.5)),
    ] {
        put(canvas, c, kind, |_, _| Some(v.clone()));
    }
    let project = tab(&mut tables, "Project");
    put(project, "ProjectName", "TEXT", |_, _| Some(words("My work")));
    put(project, "DefaultPageTemplateName", "TEXT", |_, _| Some(words("A4")));
    let layers = tab(&mut tables, "Layer");
    let paper = |t: &keep::Table, r: &[Value]| r[at(t, "LayerType")] == int(PAPER_TYPE);
    let root = |t: &keep::Table, r: &[Value]| r[at(t, "LayerType")] == int(ROOT_TYPE);
    put(layers, "LayerName", "TEXT", |t, r| paper(t, r).then(|| words("Sheet")));
    put(layers, "MonochromeFillInfo", "BLOB", |t, r| paper(t, r).then(|| Value::Blob(vec![1, 2, 3])));
    put(layers, "OddSetting", "INTEGER", |t, r| Some(int(1000 + r[at(t, "MainId")].as_int().unwrap_or(0))));
    // a bit of the lock and a blending mode this app doesn't know, the chosen layer's mark
    put(layers, "LayerLock", "INTEGER", |t, r| (!paper(t, r) && !root(t, r)).then(|| int(4)));
    put(layers, "LayerComposite", "INTEGER", |t, r| (r[at(t, "LayerName")] == words("Folder")).then(|| int(77)));
    put(layers, "LayerOpacity", "INTEGER", |t, r| (r[at(t, "LayerName")] == words("Folder")).then(|| int(300)));
    let chosen = {
        let canvas = tab(&mut tables, "Canvas");
        canvas.rows[0][at(canvas, "CanvasCurrentLayer")].clone()
    };
    let layers = tab(&mut tables, "Layer");
    put(layers, "LayerSelect", "INTEGER", |t, r| {
        let was = r[at(t, "LayerSelect")].as_int().unwrap_or(0);
        // (a second layer chosen beside it, which this app doesn't do)
        let marked = r[at(t, "MainId")] == chosen || r[at(t, "LayerName")] == words("Folder");
        Some(int(was | i64::from(marked)))
    });
    // rulers on the first layer: their own table, and a list of lines beside the layer's own lists
    let painted = layers.rows.iter().find(|r| r[at(layers, "LayerName")] == words("Painted")).map(|r| {
        let main = at(layers, "MainId");
        r[main].clone()
    });
    if let Some(main) = painted {
        put(layers, "SpecialRulerManager", "INTEGER", |t, r| (r[at(t, "MainId")] == main).then(|| int(1)));
        put(layers, "RulerVectorIndex", "INTEGER", |t, r| (r[at(t, "MainId")] == main).then(|| int(50)));
        tables.push((
            "RulerParallel".into(),
            table(
                "_PW_ID INTEGER MainId INTEGER LayerId INTEGER Angle REAL",
                vec![
                    vec![int(1), int(1), main.clone(), Value::Real(0.25)],
                    vec![int(2), int(2), int(999), Value::Null],
                ],
            ),
        ));
        if !tables.iter().any(|(n, _)| n == "VectorObjectList") {
            let cols = "_PW_ID INTEGER MainId INTEGER CanvasId INTEGER LayerId INTEGER VectorData BLOB";
            tables.push(("VectorObjectList".into(), table(cols, Vec::new())));
        }
        let lists = tab(&mut tables, "VectorObjectList");
        let width = lists.columns.len();
        let mut row = vec![Value::Null; width];
        for (c, v) in
            [("MainId", int(50)), ("CanvasId", int(1)), ("LayerId", main), ("VectorData", Value::Blob(named(1)))]
        {
            row[at(lists, c)] = v;
        }
        lists.rows.push(row);
        chunks.insert(named(1), b"a ruler's line".to_vec());
    }
    // tables of their own: one naming a chunk, the registry, a list of the canvas's items
    tables.push((
        "TimeLapseBlob".into(),
        table("_PW_ID INTEGER MainId INTEGER BlobData BLOB", vec![vec![int(1), int(1), Value::Blob(named(2))]]),
    ));
    chunks.insert(named(2), vec![9; 70_000]);
    tables.push((
        "LayerComp".into(),
        table("_PW_ID INTEGER MainId INTEGER CompName TEXT", vec![vec![int(1), int(1), words("one")]]),
    ));
    tables.push((
        "ElemScheme".into(),
        table(
            "_PW_ID INTEGER TableName TEXT MaxIndex INTEGER",
            vec![vec![int(1), words("Layer"), int(0)], vec![int(2), words("Track"), int(40)]],
        ),
    ));
    tables.retain(|(n, _)| n != "CanvasItem");
    tables.push((
        "CanvasItem".into(),
        table("_PW_ID INTEGER MainId INTEGER ItemCaption TEXT", vec![vec![int(1), int(1), words("brush")]]),
    ));
    let bank = tab(&mut tables, "CanvasItemBank");
    put(bank, "BankRootItemMainIndex", "INTEGER", |_, _| Some(int(1)));
    // the brush styles' patterns, named by the manager
    if tables.iter().any(|(n, _)| n == "BrushStyleManager") {
        let manager = tab(&mut tables, "BrushStyleManager");
        put(manager, "FirstPattern", "INTEGER", |_, _| Some(int(3)));
        tables.push((
            "BrushPatternStyle".into(),
            table("_PW_ID INTEGER MainId INTEGER NextIndex INTEGER", vec![vec![int(1), int(3), int(0)]]),
        ));
    }
    let external = tab(&mut tables, "ExternalTableAndColumnName");
    external.rows.push(vec![words("OddTable"), words("Data")]);
    // a chunk nothing names, and parts of the container of other kinds
    chunks.insert(named(3), b"nobody's".to_vec());
    keep::tests_build_with(
        &tables,
        &chunks,
        &[(*b"CHNKOddB", b"before".to_vec(), true), (*b"CHNKOddA", vec![5; 9], false)],
    )
}

/// One place where two files differ: the table, the row's MainId (or its place), the column (none:
/// the row itself), and what it was and is.
#[derive(Clone, Debug, PartialEq)]
struct Differs {
    table: String,
    row: i64,
    column: Option<String>,
    was: Option<Value>,
    is: Option<Value>,
}

/// Every difference between files `a` and `b` but what is worked out anew with each save: the rows'
/// own numbers, the list of where the chunks are, the rows' counters, the preview's picture, and
/// the registry's next numbers where they grew. Chunks are told as rows of "(chunk)", by a number
/// made of their name.
fn differences(a: &[u8], b: &[u8]) -> Vec<Differs> {
    let ((ta, ca), (tb, cb)) = (keep::tests_parse(a), keep::tests_parse(b));
    let mut out = Vec::new();
    let mut tell = |table: &str, row: i64, column: Option<&str>, was: Option<&Value>, is: Option<&Value>| {
        out.push(Differs {
            table: table.into(),
            row,
            column: column.map(str::to_owned),
            was: was.cloned(),
            is: is.cloned(),
        });
    };
    let anew = ["ExternalChunk", "RemovedExternal", "sqlite_sequence"];
    let key = |t: &keep::Table, r: &[Value], k: usize| -> i64 {
        t.columns.iter().position(|(c, _)| c == "MainId").and_then(|c| r[c].as_int()).unwrap_or(k as i64)
    };
    for (name, x) in ta.iter().filter(|(n, _)| !anew.contains(&n.as_str())) {
        let Some((_, y)) = tb.iter().find(|(n, _)| n == name) else {
            tell(name, -1, None, None, None);
            continue;
        };
        let rows: HashMap<i64, &Vec<Value>> = y.rows.iter().enumerate().map(|(k, r)| (key(y, r, k), r)).collect();
        assert_eq!(rows.len(), y.rows.len(), "{name}: every row a number of its own");
        for (k, r) in x.rows.iter().enumerate() {
            let main = key(x, r, k);
            let Some(other) = rows.get(&main) else {
                tell(name, main, None, r.get(x.columns.len().min(4) - 1), None);
                continue;
            };
            for ((c, _), v) in x.columns.iter().zip(r) {
                let is = y.columns.iter().position(|(n, _)| n == c).map(|k| &other[k]);
                let grew = c == "MaxIndex" && is.and_then(Value::as_int) >= v.as_int();
                let preview = name == "CanvasPreview" && c.starts_with("Image");
                if c != "_PW_ID" && is != Some(v) && !grew && !preview {
                    tell(name, main, Some(c), Some(v), is);
                }
            }
            // a column the file hadn't, with something in it
            for ((c, _), v) in y.columns.iter().zip(*other) {
                if *v != Value::Null && !x.columns.iter().any(|(n, _)| n == c) {
                    tell(name, main, Some(c), None, Some(v));
                }
            }
        }
        let known: Vec<i64> = x.rows.iter().enumerate().map(|(k, r)| key(x, r, k)).collect();
        for main in rows.keys().filter(|m| !known.contains(m)) {
            tell(name, *main, None, None, Some(&int(1)));
        }
    }
    for (name, y) in tb.iter().filter(|(n, y)| !y.rows.is_empty() && !ta.iter().any(|(m, _)| m == n)) {
        tell(name, y.rows.len() as i64, None, None, Some(&int(1)));
    }
    let number = |n: &[u8]| i64::from(crate::clip::adler32(n));
    for (n, data) in &ca {
        if cb.get(n) != Some(data) {
            tell("(chunk)", number(n), None, Some(&Value::Blob(n.clone())), None);
        }
    }
    for n in cb.keys().filter(|n| !ca.contains_key(*n)) {
        tell("(chunk)", number(n), None, None, Some(&Value::Blob(n.clone())));
    }
    let parts = |f: &[u8]| {
        let p = keep::parse(f).unwrap();
        p.parts.iter().map(|p| (p.tag, f[p.body.clone()].to_vec(), p.before)).collect::<Vec<_>>()
    };
    assert_eq!(parts(a), parts(b), "the container's other parts");
    out
}

/// The layer rows' numbers by name.
fn mains(bytes: &[u8]) -> HashMap<String, i64> {
    let (tables, _) = keep::tests_parse(bytes);
    let t = &tables.iter().find(|(n, _)| n == "Layer").unwrap().1;
    let of = |r: &Vec<Value>| (r[at(t, "LayerName")].as_text().unwrap_or("").to_owned(), r[at(t, "MainId")].as_int());
    t.rows.iter().map(of).filter_map(|(n, m)| Some((n, m?))).collect()
}

fn id_of(d: &Document, name: &str) -> LayerId {
    d.all().iter().find(|l| l.name == name).unwrap_or_else(|| panic!("no layer {name}")).id
}

/// The file of every kind, given what this app doesn't know; read back, with the layer chosen.
fn opened() -> (Vec<u8>, Document, LayerId) {
    let d = every_kind();
    let source = foreign(&write(&d, d.layers[0].id));
    let (doc, chosen, _) = read(&source).expect("read");
    (source, doc, chosen)
}

/// The file of every kind from another app, its layer "Painted" one of a kind this app doesn't read (a
/// correction layer: here a raster layer without a picture).
pub(crate) fn from_elsewhere() -> Vec<u8> {
    let d = every_kind();
    let (mut tables, chunks) = keep::tests_parse(&foreign(&write(&d, d.layers[0].id)));
    let correction = |t: &keep::Table, r: &[Value]| r[at(t, "LayerName")] == words("Painted");
    let layers = tab(&mut tables, "Layer");
    put(layers, "FilterLayerInfo", "BLOB", |t, r| correction(t, r).then(|| Value::Blob(vec![3; 16])));
    put(layers, "LayerType", "INTEGER", |t, r| correction(t, r).then(|| int(4098)));
    keep::tests_build(&tables, &chunks)
}

#[test]
fn a_file_saved_back_as_it_was_opened_is_the_file_it_was() {
    let (source, doc, chosen) = opened();
    assert_eq!((doc.width, doc.height), (300, 200), "the millimetres come out as the pixels");
    assert_eq!(losses(&doc), NONE, "nothing would be lost");
    let saved = write(&doc, chosen);
    assert_eq!(differences(&source, &saved), SAME, "every table, row, value and chunk");
    assert!(sound(&doc, &saved));
    // and again, from the file saved
    let (again, chosen, _) = read(&saved).unwrap();
    assert_eq!(losses(&again), NONE);
    assert_eq!(differences(&saved, &write(&again, chosen)), SAME);
}

#[test]
fn a_kept_layers_simple_settings_change_their_own_columns_alone() {
    let (source, doc, chosen) = opened();
    let numbers = mains(&source);
    type Change = fn(&mut Layer);
    let changes: [(&str, Change, &[&str]); 10] = [
        ("Words", |l| l.name = "Other words".into(), &["LayerName"]),
        ("Words", |l| l.visible = false, &["LayerVisibility"]),
        ("Painted", |l| l.mask.as_mut().unwrap().enabled = false, &["LayerVisibility"]),
        ("Painted", |l| l.mask.as_mut().unwrap().linked = false, &["LayerSelect"]),
        ("Folder", |l| l.open = false, &["LayerFolder"]),
        ("Folder", |l| l.opacity = 0.5, &["LayerOpacity"]),
        ("Painted", |l| l.locked = true, &["LayerLock"]),
        ("Painted", |l| l.draft = true, &["OutputAttribute"]),
        ("Words", |l| l.reference = true, &["ReferLayer"]),
        ("Words", |l| l.clip = true, &["LayerClip"]),
    ];
    for (name, change, columns) in changes {
        let mut d = doc.clone();
        let id = id_of(&d, name);
        change(d.layer_mut(id).unwrap());
        assert_eq!(losses(&d), NONE, "{name}: {columns:?}");
        let saved = write(&d, chosen);
        let found = differences(&source, &saved);
        let got: Vec<(i64, &str)> = found.iter().map(|f| (f.row, f.column.as_deref().unwrap_or("?"))).collect();
        assert_eq!(got, columns.iter().map(|c| (numbers[name], *c)).collect::<Vec<_>>(), "{name}: {found:?}");
        assert!(sound(&d, &saved));
        // a bit this app doesn't know stays beside the one it sets
        if columns == ["LayerLock"] {
            assert_eq!(found[0].is, Some(int(5)));
        }
        let back = read(&saved).unwrap().0;
        let now = |d: &Document| {
            let l = d.layer(id).unwrap().clone();
            (l.name, l.visible, l.opacity, l.locked, l.draft, l.reference, l.open, l.clip, l.mask)
        };
        assert_eq!(now(&back), now(&d), "{name} reads back as set");
    }
}

#[test]
fn a_layer_painted_on_changes_its_own_rows_alone_and_keeps_its_rulers() {
    let (source, mut doc, chosen) = opened();
    let painted = mains(&source)["Painted"];
    let id = id_of(&doc, "Painted");
    doc.layer_mut(id).unwrap().pixels.set_pixel(100, 100, [0, 0, 255, 255]);
    assert_eq!(losses(&doc), NONE);
    let saved = write(&doc, chosen);
    let found = differences(&source, &saved);
    let (tables, _) = keep::tests_parse(&source);
    let layer_of = |table: &str, row: i64| {
        let t = &tables.iter().find(|(n, _)| n == table).unwrap().1;
        t.rows.iter().find(|r| r[at(t, "MainId")] == int(row)).map(|r| r[at(t, "LayerId")].clone())
    };
    let chunk = |v: &Option<Value>| v.as_ref().and_then(Value::as_bytes).map(<[u8]>::to_vec);
    let mut new_rows = 0;
    for f in &found {
        match (f.table.as_str(), f.column.as_deref()) {
            // its picture, its mask and their thumbnails in new rows
            ("Layer", Some(c)) => {
                assert_eq!(f.row, painted, "{f:?}");
                assert!(c.ends_with("Mipmap") || c.ends_with("Thumbnail"), "{f:?}");
            }
            ("Mipmap" | "MipmapInfo" | "Offscreen" | "LayerThumbnail", None) if f.was.is_some() => {
                assert_eq!(layer_of(&f.table, f.row), Some(int(painted)), "{f:?}: an old row of it");
            }
            ("Mipmap" | "MipmapInfo" | "Offscreen" | "LayerThumbnail", None) => new_rows += 1,
            ("(chunk)", None) => assert!(chunk(&f.was).or(chunk(&f.is)).is_some_and(|n| n != named(1))),
            _ => panic!("{f:?}"),
        }
    }
    assert!(new_rows > 4);
    // what its row says that this app doesn't know, and its rulers with the lines they name, stay
    let (tables, chunks) = keep::tests_parse(&saved);
    let t = &tables.iter().find(|(n, _)| n == "Layer").unwrap().1;
    let row = t.rows.iter().find(|r| r[at(t, "MainId")] == int(painted)).unwrap();
    assert_eq!(row[at(t, "OddSetting")], int(1000 + painted));
    assert_eq!((&row[at(t, "RulerVectorIndex")], &row[at(t, "LayerLock")]), (&int(50), &int(4)));
    assert_eq!(chunks.get(&named(1)).map(Vec::as_slice), Some(&b"a ruler's line"[..]));
    let back = read(&saved).unwrap().0;
    assert_eq!(back.layer(id).unwrap().pixels.pixel(100, 100), [0, 0, 255, 255]);
    assert_eq!(back.layer(id).unwrap().pixels.pixel(20, 12), [200, 30, 60, 255]);
}

#[test]
fn a_changed_text_fill_and_effect_keep_the_settings_this_app_doesnt_know() {
    let (source, mut doc, chosen) = opened();
    let words_id = id_of(&doc, "Words");
    doc.layer_mut(words_id).unwrap().text.as_mut().unwrap().text = "Wordy".into();
    let fill = doc.all().iter().find(|l| l.kind == LayerKind::Fill).unwrap().id;
    doc.layer_mut(fill).unwrap().fill = Rgba::from_rgb_hex(0x102030);
    // the border switched off: the other effects of its blob stay
    let image = doc.all().iter().find(|l| l.kind == LayerKind::Image).unwrap().id;
    doc.layer_mut(image).unwrap().border.on = false;
    assert_eq!(losses(&doc), NONE);
    let saved = write(&doc, chosen);
    let value = |bytes: &[u8], name: &str, c: &str| {
        let (tables, _) = keep::tests_parse(bytes);
        let t = &tables.iter().find(|(n, _)| n == "Layer").unwrap().1;
        t.rows.iter().find(|r| r[at(t, "LayerName")] == words(name)).map(|r| r[at(t, c)].clone()).unwrap()
    };
    let name = |id| doc.layer(id).unwrap().name.clone();
    for id in [words_id, fill, image] {
        assert_eq!(value(&saved, &name(id), "OddSetting"), value(&source, &name(id), "OddSetting"));
    }
    let blob = |v: Value| v.as_bytes().unwrap().to_vec();
    let (was, is) =
        (blob(value(&source, &name(fill), "GradationFillInfo")), blob(value(&saved, &name(fill), "GradationFillInfo")));
    assert_eq!(fills::colour(&is).map(Rgba::rgb_hex), Some(0x102030));
    assert_eq!(was.len(), is.len());
    assert!(was.iter().zip(&is).filter(|(a, b)| a != b).count() <= 24, "the colour's words alone");
    let (was, is) =
        (blob(value(&source, &name(image), "LayerEffectInfo")), blob(value(&saved, &name(image), "LayerEffectInfo")));
    assert_eq!(was.iter().zip(&is).filter(|(a, b)| a != b).count(), 1, "the border's switch alone");
    let back = read(&saved).unwrap().0;
    assert_eq!(back.layer(words_id).unwrap().text.as_ref().unwrap().text, "Wordy");
    assert!(!back.layer(image).unwrap().border.on);
}

#[test]
fn a_deleted_layers_rows_go_with_it_and_a_new_layer_takes_numbers_of_its_own() {
    let (source, mut doc, _) = opened();
    let painted = id_of(&doc, "Painted");
    doc.remove(painted);
    let added = doc.add_layer();
    doc.layer_mut(added).unwrap().name = "New".into();
    assert_eq!(losses(&doc), NONE, "deleting a layer is the person's own doing");
    let saved = write(&doc, added);
    let (tables, chunks) = keep::tests_parse(&saved);
    let get = |n: &str| &tables.iter().find(|(t, _)| t == n).unwrap().1;
    // its rulers gone, the other ruler (of no layer there is) kept
    let rulers = get("RulerParallel");
    assert_eq!(rulers.rows.iter().map(|r| r[at(rulers, "MainId")].clone()).collect::<Vec<_>>(), [int(2)]);
    assert!(!chunks.contains_key(&named(1)) && chunks.contains_key(&named(2)) && chunks.contains_key(&named(3)));
    let (before, after) = (mains(&source), mains(&saved));
    assert!(!after.contains_key("Painted"));
    assert!(after["New"] > *before.values().max().unwrap());
    // the layer chosen is marked as such, and it alone
    let layers = get("Layer");
    let marked: Vec<&str> = layers
        .rows
        .iter()
        .filter(|r| r[at(layers, "LayerSelect")].as_int().unwrap_or(0) & 1 == 1)
        .filter_map(|r| r[at(layers, "LayerName")].as_text())
        .collect();
    assert_eq!(marked, ["New"]);
    assert!(sound(&doc, &saved));
}

#[test]
fn the_papers_colour_changes_and_the_rest_of_its_row_stays() {
    let (source, mut doc, chosen) = opened();
    doc.paper.colour = Rgba::from_rgb_hex(0xFFEEDD);
    doc.paper.visible = false;
    let saved = write(&doc, chosen);
    let paper = mains(&source)["Sheet"];
    let found = differences(&source, &saved);
    let mut columns: Vec<&str> =
        found.iter().filter(|f| f.table == "Layer").map(|f| f.column.as_deref().unwrap_or("?")).collect();
    columns.sort_unstable();
    // (its red stays 0xFF)
    let changed =
        ["DrawColorMainBlue", "DrawColorMainGreen", "LayerRenderMipmap", "LayerRenderThumbnail", "LayerVisibility"];
    assert_eq!(columns, changed);
    assert!(found.iter().filter(|f| f.table == "Layer").all(|f| f.row == paper));
    let back = read(&saved).unwrap().0;
    assert_eq!((back.paper.colour.rgb_hex(), back.paper.visible), (0xFFEEDD, false));
}

#[test]
fn a_resized_or_turned_canvas_of_a_file_holding_more_says_so() {
    let (_, doc, chosen) = opened();
    let told = |d: &Document| losses(d).contains(&Loss::Reshaped);
    let cropped = resized(&doc, 200, 200, (0, 0));
    assert!(told(&cropped), "cut smaller");
    // back to its size, or mirrored: what the file holds doesn't fit it all the same
    assert!(told(&resized(&cropped, 300, 200, (0, 0))));
    assert!(told(&turned(&doc, Turn::FlipHorizontal)));
    let mut finer = doc.clone();
    finer.dpi = 144;
    assert!(told(&finer));
    assert!(reason(&cropped, &losses(&cropped)).starts_with("The canvas was resized"));
    assert!(!project_keeps(&losses(&cropped)));
    // the document before (an undo) loses nothing
    assert_eq!(losses(&doc), NONE);
    // a file holding nothing this app doesn't write loses nothing by a crop either
    let plain = every_kind();
    let (plain, _, _) = read(&write(&plain, plain.layers[0].id)).unwrap();
    let cropped = resized(&plain, 200, 200, (0, 0));
    assert_eq!(losses(&cropped), NONE);
    let (back, _, _) = read(&write(&cropped, chosen)).unwrap();
    assert_eq!((back.width, back.all().len()), (200, plain.all().len()));
}

#[test]
fn a_layer_of_a_kind_this_app_doesnt_read_is_told_when_it_changes_not_when_it_goes() {
    let source = from_elsewhere();
    let (doc, chosen, _) = read(&source).unwrap();
    let id = id_of(&doc, "Painted");
    assert_eq!(losses(&doc), NONE);
    assert_eq!(differences(&source, &write(&doc, chosen)), SAME);
    // hidden: its row goes back all the same; painted on: not
    let mut hidden = doc.clone();
    hidden.layer_mut(id).unwrap().visible = false;
    assert_eq!(losses(&hidden), NONE);
    let mut painted = doc.clone();
    painted.layer_mut(id).unwrap().pixels.set_pixel(1, 1, [1, 2, 3, 255]);
    assert_eq!(losses(&painted), [Loss::Unread(id, "its correction")]);
    let why = reason(&painted, &losses(&painted));
    assert_eq!(why, "\u{201C}Painted\u{201D} was changed, and its correction can't be kept. Save it as a new file?");
    let mut gone = doc.clone();
    gone.remove(id);
    assert_eq!(losses(&gone), NONE);
    // its keyframes turned on: its row is written anew
    let mut keyed = doc.clone();
    let mut a = Animation::with(Timeline::new("T", 24, 24));
    a.timelines[0].keyed.push(craftstudiopaint_engine::animation::LayerKeys::new(id, Vec2::ZERO, 1.0));
    keyed.animation = Some(a);
    assert_eq!(losses(&keyed), [Loss::Unread(id, "its correction")]);
}

#[test]
fn a_text_with_settings_this_app_doesnt_read_is_told_when_edited() {
    let d = every_kind();
    let bytes = foreign(&write(&d, d.layers[0].id));
    let edited = |source: &[u8]| {
        let mut doc = read(source).unwrap().0;
        let id = id_of(&doc, "Words");
        assert_eq!(losses(&doc), NONE);
        doc.layer_mut(id).unwrap().text.as_mut().unwrap().text = "Edited".into();
        (losses(&doc), id)
    };
    assert_eq!(edited(&bytes).0, NONE, "a plain text");
    // a record this app doesn't know, then one it knows set otherwise
    let with = |id: u32, body: &[u8]| {
        let (mut tables, chunks) = keep::tests_parse(&bytes);
        let layers = tab(&mut tables, "Layer");
        put(layers, "TextLayerAttributes", "BLOB", |t, r| {
            let mut b = r[at(t, "TextLayerAttributes")].as_bytes()?.to_vec();
            let mut records = text::records(&b);
            records.retain(|(i, _)| *i != id);
            records.push((id, body.to_vec()));
            b.clear();
            for (i, body) in records {
                b.extend_from_slice(&i.to_le_bytes());
                b.extend_from_slice(&(body.len() as u32).to_le_bytes());
                b.extend_from_slice(&body);
            }
            (r[at(t, "LayerName")] == words("Words")).then_some(Value::Blob(b))
        });
        keep::tests_build(&tables, &chunks)
    };
    for (id, body) in [(24u32, &b"reading"[..]), (44, &[7, 0, 0, 0])] {
        let (lost, layer) = edited(&with(id, body));
        assert_eq!(lost, [Loss::Unread(layer, "its text's further settings")], "record {id}");
    }
    // the caret's place isn't one
    assert_eq!(edited(&with(39, &[1, 0, 0, 0, 2, 0, 0, 0])).0, NONE);
}

/// A file from elsewhere: layer "Ink" (300 × 200), painted at 20 to 29 and at 120, its mask hiding half of
/// what lies at 25, both pictures stored `off` px to the left of the canvas.
fn stored_off(off: i64) -> Vec<u8> {
    let mut d = Document::new(300, 200, 72);
    let id = d.layers[0].id;
    let l = d.layer_mut(id).unwrap();
    l.name = "Ink".into();
    let mut mask = Mask::clear(300, 200);
    mask.hidden.set_pixel(25, 12, [0, 0, 0, 128]);
    l.mask = Some(mask);
    for x in (20..30).chain([120]) {
        l.pixels.set_pixel(x, 12, [0, 0, 255, 255]);
    }
    let (mut tables, chunks) = keep::tests_parse(&write(&d, id));
    let ink = |t: &keep::Table, r: &[Value]| r[at(t, "LayerName")] == words("Ink");
    for c in ["LayerRenderOffscrOffsetX", "LayerMaskOffscrOffsetX"] {
        put(tab(&mut tables, "Layer"), c, "INTEGER", |t, r| ink(t, r).then(|| int(-off)));
    }
    keep::tests_build(&tables, &chunks)
}

#[test]
fn what_a_layer_holds_past_the_canvas_goes_back_with_it_when_it_changes() {
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    let (mut doc, _, _) = read(&stored_off(40)).expect("read");
    let id = id_of(&doc, "Ink");
    let there = |d: &Document| {
        let l = d.layer(id_of(d, "Ink")).unwrap();
        let hidden = &l.mask.as_ref().unwrap().hidden;
        let painted: Vec<i32> = (-60..300).filter(|x| l.pixels.pixel_at(*x, 12) == BLUE).collect();
        let masked: Vec<i32> = (-60..300).filter(|x| hidden.pixel_at(*x, 12) == [0, 0, 0, 128]).collect();
        (painted, masked)
    };
    // on the canvas shows what lies on it; the rest is kept off its edge
    let past: Vec<i32> = (-20..-10).collect();
    assert_eq!(there(&doc), ([past.clone(), vec![80]].concat(), vec![-15]));
    assert_eq!(losses(&doc), NONE);
    // painted on, it is written anew: with all of it, nothing to ask
    doc.layer_mut(id).unwrap().pixels.set_pixel(200, 12, BLUE);
    assert_eq!(losses(&doc), NONE);
    let saved = write(&doc, id);
    assert!(sound(&doc, &saved));
    let (back, _, _) = read(&saved).expect("read");
    assert_eq!(there(&back), ([past, vec![80, 200]].concat(), vec![-15]));
    let (now, then) = (back.layer(id_of(&back, "Ink")).unwrap(), doc.layer(id).unwrap());
    assert!(now.pixels == then.pixels && now.mask == then.mask);
    // the canvas made wider on the left: it shows
    let wide = resized(&back, 350, 200, (2, 0));
    assert_eq!(wide.layer(id_of(&wide, "Ink")).unwrap().pixels.pixel(35, 12), BLUE);
}

#[test]
fn what_lies_further_off_the_canvas_than_is_kept_is_told_when_the_layer_changes() {
    let (mut doc, _, _) = read(&stored_off(40_000)).expect("read");
    let id = id_of(&doc, "Ink");
    assert_eq!(losses(&doc), NONE, "as it was read it goes back as the file had it");
    doc.layer_mut(id).unwrap().pixels.set_pixel(1, 1, [0, 0, 255, 255]);
    assert_eq!(losses(&doc), [Loss::Unread(id, "what lies far off the canvas")]);
    let why = reason(&doc, &losses(&doc));
    assert_eq!(
        why,
        "\u{201C}Ink\u{201D} was changed, and what lies far off the canvas can't be kept. Save it as a new file?"
    );
}

#[test]
fn paint_moved_off_the_canvas_is_kept_in_a_clip_in_every_direction_and_expression() {
    for expression in [Expression::Colour, Expression::Grey, Expression::from_index(2)] {
        for (dx, dy) in [(-20, 0), (0, -30), (90, 0), (0, 75), (-300, 290)] {
            let mut d = Document::new(100, 80, 72);
            let id = d.layers[0].id;
            let l = d.layer_mut(id).unwrap();
            l.expression = expression;
            for (x, y) in [(5, 5), (6, 70), (95, 40)] {
                l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
            }
            l.pixels = l.pixels.shifted(dx, dy);
            assert_eq!(losses(&d), NONE);
            let (back, chosen, _) = read(&write(&d, id)).expect("read");
            let (now, then) = (&back.layer(chosen).unwrap().pixels, &d.layer(id).unwrap().pixels);
            assert!(now == then, "{expression:?} {dx} {dy}");
            assert_eq!((now.width(), now.height()), (100, 80));
        }
    }
}

#[test]
fn paint_off_the_canvas_of_a_layer_with_keyframes_is_told_beside_what_else_is_lost() {
    let mut d = Document::new(100, 80, 72);
    let id = d.layers[0].id;
    d.layer_mut(id).unwrap().name = "Ink".into();
    d.layer_mut(id).unwrap().pixels.set_pixel(5, 5, [255, 0, 0, 255]);
    let mut a = Animation::with(Timeline::new("T", 24, 24));
    a.timelines[0].keyed.push(craftstudiopaint_engine::animation::LayerKeys::new(id, Vec2::ZERO, 1.0));
    d.animation = Some(a);
    assert_eq!(losses(&d), vec![]);
    let l = d.layer_mut(id).unwrap();
    l.pixels = l.pixels.shifted(-20, 0);
    let off = losses(&d);
    assert_eq!(off.len(), 1);
    assert!(project_keeps(&off), "a project keeps it");
    assert_eq!(
        super::losses::what(&d, &off),
        "A .clip file can't keep paint moved off the canvas (layer \u{201C}Ink\u{201D})."
    );
    // beside something else: both are said
    let ruler = craftstudiopaint_engine::rulers::Ruler::Line { a: Vec2::new(0.0, 0.0), b: Vec2::new(9.0, 0.0) };
    d.layer_mut(id).unwrap().rulers.push(ruler);
    let both = super::losses::what(&d, &losses(&d));
    assert!(both.contains("rulers") && both.contains("Paint moved off the canvas"), "{both}");
    // back on the canvas: nothing to tell of it
    let l = d.layer_mut(id).unwrap();
    l.pixels = l.pixels.shifted(20, 0);
    l.rulers.clear();
    assert_eq!(losses(&d), vec![]);
}

#[test]
fn what_this_app_holds_that_a_clip_doesnt_keep_is_told_and_offered_a_project() {
    let (_, doc, _) = opened();
    let id = id_of(&doc, "Painted");
    let mut ruled = doc.clone();
    ruled.layer_mut(id).unwrap().rulers.push(Ruler::Line { a: Vec2::ZERO, b: Vec2::new(10.0, 10.0) });
    assert_eq!(losses(&ruled), [Loss::Ours(id, "rulers")]);
    assert!(project_keeps(&losses(&ruled)));
    assert!(reason(&ruled, &losses(&ruled)).starts_with("A .clip file can't keep rulers"));
    let mut corrected = doc.clone();
    let new = corrected.add_above(None, LayerKind::Correction);
    assert_eq!(losses(&corrected), [Loss::Ours(new, "a correction layer")]);
    // a document of this app's own, saved as a .clip before
    let mut own = Document::new(100, 100, 72);
    assert_eq!(losses(&own), NONE);
    let g = own.add_above(None, LayerKind::Gradient);
    let mut gradient = Gradient::new_layer(Rgba::BLACK, Rgba::WHITE, 100, 100);
    own.layer_mut(g).unwrap().gradient = Some(gradient.clone());
    assert_eq!(losses(&own), NONE);
    gradient.thickness = 0.5;
    own.layer_mut(g).unwrap().gradient = Some(gradient);
    assert_eq!(losses(&own), [Loss::Ours(g, "this gradient's shape or mixing")]);
}

#[test]
fn timelines_go_back_as_they_were_and_are_told_when_changed_only_if_they_hold_more() {
    use crate::editor::animating::AnimationWork;
    let work = AnimationWork::default().document();
    let chosen = work.layers[0].id;
    let source = foreign(&write(&work, chosen));
    let (doc, chosen, _) = read(&source).unwrap();
    assert_eq!(losses(&doc), NONE);
    assert_eq!(differences(&source, &write(&doc, chosen)), SAME);
    // another frame shown, a key moved: written anew, nothing told
    let mut later = doc.clone();
    later.animation.as_mut().unwrap().timelines[0].current = 3;
    later.show_frame();
    assert_eq!(losses(&later), NONE);
    let saved = write(&later, chosen);
    assert_eq!(read(&saved).unwrap().0.animation.unwrap().timelines[0].current, 3);
    assert!(sound(&later, &saved));
    let mut longer = doc.clone();
    longer.animation.as_mut().unwrap().timelines[0].end += 10;
    assert_eq!(losses(&longer), NONE);
    // labels on the timeline: kept with the frame shown, told when the timeline changes
    let (mut tables, chunks) = keep::tests_parse(&source);
    let cols = "_PW_ID INTEGER MainId INTEGER LabelName TEXT";
    tables.push(("TimeLineLabel".into(), table(cols, vec![vec![int(1), int(1), words("Act 2")]])));
    put(tab(&mut tables, "TimeLine"), "LabelFirstIndex", "INTEGER", |_, _| Some(int(1)));
    let source = keep::tests_build(&tables, &chunks);
    let (doc, chosen, _) = read(&source).unwrap();
    assert_eq!(losses(&doc), NONE);
    let mut later = doc.clone();
    later.animation.as_mut().unwrap().timelines[0].current = 3;
    later.show_frame();
    assert_eq!(losses(&later), NONE);
    let saved = write(&later, chosen);
    let found = differences(&source, &saved);
    let lines: Vec<_> = found.iter().filter(|f| f.table != "Layer").collect();
    assert_eq!(lines.len(), 1, "{found:?}");
    assert_eq!((lines[0].table.as_str(), lines[0].column.as_deref()), ("TimeLine", Some("CurrentFrame")));
    assert_eq!(read(&saved).unwrap().0.animation.unwrap().timelines[0].current, 3);
    let mut longer = doc.clone();
    longer.animation.as_mut().unwrap().timelines[0].end += 10;
    assert_eq!(losses(&longer), [Loss::Timelines]);
}

#[test]
fn moving_scaling_and_turning_keys_go_back_whole_and_a_changed_key_is_written_without_telling() {
    use crate::editor::Editor;
    use crate::editor::animating::AnimationWork;
    use craftstudiopaint_engine::animation::Channel;
    let mut work = AnimationWork::default().document();
    let ball = work.add_above(None, LayerKind::Raster);
    work.layer_mut(ball).unwrap().name = "Ball".into();
    let mut e = Editor::new(work);
    e.select_layer(ball);
    assert!(e.toggle_keyframes());
    e.go_to_frame(3);
    assert!(e.set_key_number(Channel::PlaceX, 40.5));
    e.go_to_frame(10);
    assert!(e.set_key_number(Channel::Turn, 30.0) && e.set_key_number(Channel::ScaleX, 60.0));
    let source = foreign(&write(e.document(), ball));
    let (doc, chosen, _) = read(&source).unwrap();
    let curves = |d: &Document, id: LayerId, c: Channel| {
        d.animation.as_ref().unwrap().timeline().unwrap().keys(id).unwrap().curve(c).to_vec()
    };
    let id = id_of(&doc, "Ball");
    assert!(!curves(&doc, id, Channel::Turn).is_empty(), "the turn key is read");
    // untouched: nothing to tell, the file comes back as it was
    assert_eq!(losses(&doc), NONE);
    assert_eq!(differences(&source, &write(&doc, chosen)), SAME);
    // another frame shown, the layer standing elsewhere there: its row is as it was
    let mut later = doc.clone();
    let read_at = doc.animation.as_ref().unwrap().timelines[0].current;
    later.animation.as_mut().unwrap().timelines[0].current = if read_at == 10 { 3 } else { 10 };
    later.show_frame();
    let moved = |d: &Document| d.layer(id).unwrap().moved;
    assert_ne!(moved(&later), moved(&doc), "it stands elsewhere there");
    assert_eq!(losses(&later), NONE);
    let found = differences(&source, &write(&later, chosen));
    assert!(found.iter().all(|f| f.table != "Layer"), "{found:?}");
    // a key changed: nothing is lost, so nothing is told, and the change is what is written
    let mut e = Editor::new(doc.clone());
    e.select_layer(id);
    e.go_to_frame(10);
    assert!(e.set_key_number(Channel::Turn, 90.0));
    let changed = e.document().clone();
    assert_eq!(losses(&changed), NONE);
    let saved = write(&changed, chosen);
    let after = read(&saved).unwrap().0;
    let id = id_of(&after, "Ball");
    for c in [Channel::PlaceX, Channel::Turn, Channel::ScaleX] {
        assert_eq!(
            curves(&after, id, c),
            curves(&changed, changed.all().iter().find(|l| l.name == "Ball").unwrap().id, c)
        );
    }
    assert_ne!(curves(&after, id, Channel::Turn), curves(&doc, id, Channel::Turn));
    assert!(sound(&changed, &saved));
}

#[test]
fn a_damaged_file_is_never_saved_over() {
    let (source, _, _) = opened();
    // a page of the database's layers wiped: the rest reads, the file isn't whole
    let sqli = u64::from_be_bytes(source[48..56].try_into().unwrap()) as usize + 16;
    let mut told = 0;
    for page in 1..(source.len() - sqli) / 4096 {
        // (a page of a table's rows, or of their order)
        if !matches!(source[sqli + page * 4096], 0x05 | 0x0D) {
            continue;
        }
        let mut broken = source.clone();
        broken[sqli + page * 4096..sqli + page * 4096 + 64].fill(0);
        // (some pages take the whole file with them; the rest must say so)
        let Ok((doc, _, _)) = read(&broken) else { continue };
        if doc.kept.is_some() && differences_in_tables(&source, &broken) {
            assert!(losses(&doc).contains(&Loss::Damaged), "page {page}");
            told += 1;
        }
    }
    assert!(told > 3, "{told}");
    // cut short
    let (doc, _, _) = match read(&source[..source.len() - 5000]) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(doc.kept.is_none() || losses(&doc).contains(&Loss::Damaged));
}

/// Whether the tables of two files differ at all.
fn differences_in_tables(a: &[u8], b: &[u8]) -> bool {
    let (Some(a), Some(b)) = (keep::parse(a), keep::parse(b)) else { return true };
    a.tables.len() != b.tables.len()
        || a.tables.iter().zip(&b.tables).any(|((n, x), (m, y))| n != m || x.rows != y.rows)
}

#[test]
fn a_file_that_wouldnt_come_out_whole_is_noticed_before_it_is_written() {
    let (_, mut doc, chosen) = opened();
    let id = id_of(&doc, "Words");
    doc.layer_mut(id).unwrap().visible = false;
    let saved = write(&doc, chosen);
    assert!(sound(&doc, &saved));
    let spoil = |change: Spoil| {
        let (mut tables, mut chunks) = keep::tests_parse(&saved);
        change(&mut tables, &mut chunks);
        sound(&doc, &keep::tests_build(&tables, &chunks))
    };
    assert!(spoil(&|_, _| {}), "built again as it was");
    assert!(!spoil(&|t, _| t.retain(|(n, _)| n != "LayerComp")), "a table missing");
    assert!(!spoil(&|_, c| {
        c.remove(&named(2));
    }));
    assert!(!spoil(&|_, c| c.get_mut(&named(2)).unwrap()[500] ^= 1), "a byte of a chunk");
    assert!(!spoil(&|t, _| put(tab(t, "Layer"), "TextLayerString", "BLOB", |_, _| Some(Value::Null))));
    assert!(!spoil(&|t, _| {
        tab(t, "Offscreen").rows.pop();
    }));
    assert!(!sound(&doc, &saved[..saved.len() / 2]));
}

#[test]
fn an_older_files_gradients_stops_are_read_where_they_stand() {
    // a header of 16 bytes where newer files' is 24 (read in files of both)
    let g = Gradient::new_layer(Rgba::from_rgb_hex(0x204060), Rgba::from_rgb_hex(0xF0E0D0), 100, 80);
    let new = fills::gradient_blob(&g);
    assert!(!fills::unread(&new));
    let head: Vec<u8> = "GradationData".encode_utf16().flat_map(u16::to_be_bytes).collect();
    let data = new.windows(head.len()).position(|w| w == head).unwrap() + head.len();
    let mut old = new.clone();
    old.drain(data + 20..data + 28);
    old[data..data + 4].copy_from_slice(&(16u32 + 56).to_be_bytes());
    old[data + 4..data + 8].copy_from_slice(&16u32.to_be_bytes());
    let read = fills::gradient(&old, Vec2::ZERO).unwrap();
    assert_eq!(read.stops, fills::gradient(&new, Vec2::ZERO).unwrap().stops);
    assert_eq!(read.stops[1].colour.rgb_hex(), 0xF0E0D0);
    assert!(!fills::unread(&old));
    // a stop taking the drawing colour isn't kept by ours
    let mut drawn = new;
    drawn[data + 28 + 16..data + 28 + 20].copy_from_slice(&1u32.to_be_bytes());
    assert!(fills::unread(&drawn));
}

/// Every `.clip` file in the folder `CLIP_REF` names (by hand: local files), each plain painted layer
/// painted on: how many hold something past the canvas, that all of it comes back, and that none is asked
/// about for it.
#[test]
#[ignore]
fn the_files_painted_on_keep_what_lies_past_the_canvas() {
    let Some(dir) = std::env::var_os("CLIP_REF") else { return };
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "clip"));
    files.sort();
    let (mut painted, mut pictures, mut masks) = (0, 0, 0);
    for path in &files {
        let Ok((doc, chosen, _)) = read(&std::fs::read(path).unwrap()) else { continue };
        let kept = keep::source(&doc).expect("kept");
        let ids = doc.all().iter().filter(|l| l.kind == LayerKind::Raster).map(|l| l.id).collect::<Vec<_>>();
        for id in ids {
            let unread = kept.layers.get(&id).and_then(|r| r.unread);
            assert_ne!(unread, Some("what lies far off the canvas"), "{path:?}");
            if unread.is_some() || keep::keyed(&doc, id) {
                continue;
            }
            let mut d = doc.clone();
            let l = d.layer_mut(id).unwrap();
            l.pixels.set_pixel(0, 0, [0, 0, 0, 255]);
            painted += 1;
            pictures += usize::from(has_off(&l.pixels));
            masks += usize::from(l.mask.as_ref().is_some_and(|m| has_off(&m.hidden)));
            let place = d.all().iter().position(|l| l.id == id).unwrap();
            let (back, _, _) = read(&write(&d, chosen)).unwrap();
            let (now, then) = (back.all()[place], d.layer(id).unwrap());
            assert!(now.pixels == then.pixels && now.mask == then.mask, "{path:?} {}", then.name);
        }
    }
    eprintln!("{} files, {painted} layers painted on: past the canvas {pictures} pictures, {masks} masks", files.len());
}

/// Every `.clip` file in the folder `CLIP_REF` names (by hand: files the app saved, local) saved
/// back untouched, then after edits: nothing but what was edited may differ. `CLIP_OUT` names a
/// folder for the files saved, to be compared by another reader.
#[test]
#[ignore]
fn the_apps_files_saved_back_lose_nothing() {
    let Some(dir) = std::env::var_os("CLIP_REF") else { return };
    let out = std::env::var_os("CLIP_OUT").map(std::path::PathBuf::from);
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "clip"));
    files.sort();
    assert!(!files.is_empty());
    let mut wrong = Vec::new();
    for path in &files {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let source = std::fs::read(path).unwrap();
        let (doc, chosen, whole) = read(&source).unwrap();
        let kept = keep::source(&doc).expect("kept");
        let unread: Vec<String> = doc
            .all()
            .iter()
            .filter_map(|l| kept.layers.get(&l.id)?.unread.map(|w| format!("{} ({w})", l.name)))
            .collect();
        eprintln!("{name}: {} layers, whole {whole}, {:?}, unread {unread:?}", doc.all().len(), kept.told);
        let save = |d: &Document, label: &str| {
            let bytes = write(d, chosen);
            if let Some(out) = &out {
                std::fs::write(out.join(format!("{name}_{label}.clip")), &bytes).unwrap();
            }
            bytes
        };
        let mut check = |label: &str, d: &Document, may: &dyn Fn(&Differs) -> bool| {
            let saved = save(d, label);
            let mut lost = losses(d);
            // (cels renamed write the timelines anew: told of where they hold what isn't read)
            if label == "named" && d.animation.is_some() && kept.told.timelines {
                lost.retain(|w| *w != Loss::Timelines);
            }
            let found: Vec<_> = differences(&source, &saved).into_iter().filter(|f| !may(f)).collect();
            if !lost.is_empty() || !found.is_empty() || !sound(d, &saved) {
                let shown: Vec<String> =
                    found.iter().take(12).map(|f| format!("{f:?}").chars().take(300).collect()).collect();
                wrong.push(format!(
                    "{name} {label}: told {lost:?}, sound {}, {} differ: {shown:#?}",
                    sound(d, &saved),
                    found.len()
                ));
            }
        };
        check("same", &doc, &|_| false);
        // every layer hidden and renamed: their two columns alone
        let mut d = doc.clone();
        let ids: Vec<LayerId> = d.all().iter().map(|l| l.id).collect();
        for id in &ids {
            let l = d.layer_mut(*id).unwrap();
            (l.name, l.visible) = (format!("{} *", l.name), !l.visible);
        }
        // (a cel's name is its key's: the timelines are written anew)
        let cels = d.animation.is_some();
        check("named", &d, &|f| {
            (f.table == "Layer" && matches!(f.column.as_deref(), Some("LayerName" | "LayerVisibility")))
                || (cels && matches!(f.table.as_str(), "Track" | "TimeLine" | "(chunk)" | "AnimationCutBank"))
        });
        // a new layer painted on: the file's rows all as they were
        let mut d = doc.clone();
        let new = d.add_layer();
        d.layer_mut(new).unwrap().pixels.set_pixel(3, 3, [1, 2, 3, 255]);
        check("more", &d, &|f| f.was.is_none() || f.column.as_deref() == Some("LayerNextIndex"));
        // each layer this app reads whole painted on, retyped or moved in turn: told of none
        for id in &ids {
            let mut d = doc.clone();
            let read = &kept.layers[id];
            let l = d.layer_mut(*id).unwrap();
            match l.kind {
                LayerKind::Raster => l.pixels.set_pixel(0, 0, [9, 9, 9, 255]),
                LayerKind::Text | LayerKind::Balloon if l.text.is_some() => l.text.as_mut().unwrap().text.push('x'),
                LayerKind::Fill => l.fill = Rgba::from_rgb_hex(0x123456),
                _ => continue,
            }
            let lost = losses(&d);
            let told = lost.iter().any(|w| matches!(w, Loss::Unread(i, _) if i == id));
            if told != read.unread.is_some() || (lost.is_empty() && !sound(&d, &write(&d, chosen))) {
                wrong.push(format!("{name}: layer {} changed, told {lost:?}", d.layer(*id).unwrap().name));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn another_apps_3d_layer_shows_its_picture_and_goes_back_whole() {
    let d = every_kind();
    let (mut tables, mut chunks) = keep::tests_parse(&foreign(&write(&d, d.layers[0].id)));
    let layers = tab(&mut tables, "Layer");
    let painted = |t: &keep::Table, r: &[Value]| r[at(t, "LayerName")] == words("Painted");
    put(layers, "FirstLayerObject", "INTEGER", |t, r| painted(t, r).then(|| int(7)));
    put(layers, "Manager3D", "INTEGER", |t, r| painted(t, r).then(|| int(1)));
    let scene = table(
        "_PW_ID INTEGER MainId INTEGER CanvasId INTEGER SceneData BLOB",
        vec![vec![int(1), int(1), int(1), Value::Blob(named(0x3D0))]],
    );
    tables.push(("Manager3DOd".into(), scene));
    chunks.insert(named(0x3D0), (0..200u8).collect());
    let source = keep::tests_build(&tables, &chunks);

    let (doc, chosen, _) = read(&source).unwrap();
    let id = id_of(&doc, "Painted");
    let l = doc.layer(id).unwrap();
    assert_eq!(l.kind, LayerKind::Model3D);
    assert!(l.scene.as_ref().is_some_and(|s| s.foreign), "its space isn't known");
    let was = d.all().into_iter().find(|l| l.name == "Painted").unwrap();
    assert!(!was.pixels.is_clear() && l.pixels == was.pixels, "its picture shows");
    // back as it was: every table, row, value and chunk, hidden and renamed too
    assert_eq!(losses(&doc), NONE);
    assert_eq!(differences(&source, &write(&doc, chosen)), SAME);
    let mut hidden = doc.clone();
    hidden.layer_mut(id).unwrap().visible = false;
    assert_eq!(losses(&hidden), NONE);
    // the canvas turned, the space can't go with it: told
    let turned = turned(&doc, Turn::Clockwise);
    assert!(losses(&turned).contains(&Loss::Unread(id, "its 3D objects")), "{:?}", losses(&turned));
}

#[test]
fn the_canvass_timelapse_goes_in_a_table_of_ours_and_the_formats_own_stay_as_they_were() {
    let (source, mut doc, chosen) = opened();
    // (its fill covers the paper, whose colour is to show here)
    doc.layers.iter_mut().for_each(|l| l.visible = false);
    let of = |bytes: &[u8], name: &str| {
        let (tables, chunks) = keep::tests_parse(bytes);
        (tables.into_iter().filter(|(n, _)| n == name).map(|(_, t)| t.rows).collect::<Vec<_>>(), chunks)
    };
    let mut e = crate::editor::Editor::new(doc);
    e.record_lapse(crate::timelapse::LapseMode::Quality);
    for c in [0xF0E0D0, 0xE0F0D0, 0xD0E0F0] {
        assert!(e.set_paper_colour(c));
        e.flush();
        e.mind_lapse();
        e.lapse().settle();
    }
    assert_eq!(e.lapse().frames(), 3);
    let kept = e.document_to_keep();
    let saved = write(&kept, chosen);
    assert!(sound(&kept, &saved));
    let (was, chunks) = of(&source, "TimeLapseBlob");
    let (is, now) = of(&saved, "TimeLapseBlob");
    assert_eq!((was.len(), &was), (1, &is), "the format's own table");
    assert_eq!(chunks[&named(2)], now[&named(2)], "and what it names");
    // read back, saved again: once in the file, as long as it is recorded
    let mut again = crate::editor::Editor::new(read(&saved).unwrap().0);
    assert_eq!(again.lapse().frames(), 3);
    let twice = write(&again.document_to_keep(), chosen);
    assert_eq!(crate::editor::Editor::new(read(&twice).unwrap().0).lapse().frames(), 3);
    again.record_lapse(crate::timelapse::LapseMode::Off);
    let without = write(&again.document_to_keep(), chosen);
    let back = read(&without).unwrap().0;
    assert!(back.lapse.is_none());
    assert_eq!(of(&without, "TimeLapseBlob").0, was);
}

/// Three layers and the paper, with two comps: "All" and "Low" (the lowest alone, no paper), which is
/// the one shown.
fn with_comps() -> (Document, [LayerId; 3]) {
    let mut d = Document::new(40, 30, 72);
    let a = d.layers[0].id;
    let (b, c) = (d.add_layer(), d.add_fill(None, Rgba::WHITE));
    d.add_comp(11, "All".into());
    for id in [b, c] {
        d.layer_mut(id).unwrap().visible = false;
    }
    d.paper.visible = false;
    d.layer_mut(c).unwrap().mask.as_mut().unwrap().enabled = false;
    d.add_comp(u128::MAX - 1, "Low \u{590F}".into());
    assert!(d.apply_comp(11) && d.apply_comp(u128::MAX - 1));
    (d, [a, b, c])
}

/// Whether a layer and its mask show.
type Shown = (bool, Option<bool>);

/// Each comp's name and what shows in it, by the layers' places from the bottom, the paper first.
fn comps_of(d: &Document) -> Vec<(String, Vec<Shown>)> {
    let looks =
        |c: &craftstudiopaint_engine::comps::LayerComp| c.looks.iter().map(|(_, l)| (l.visible, l.mask)).collect();
    d.comps.list.iter().map(|c| (c.name.clone(), looks(c))).collect()
}

#[test]
fn layer_comps_go_into_a_clip_and_come_back() {
    let (d, [a, ..]) = with_comps();
    let bytes = write(&d, a);
    let (mut back, _, _) = read(&bytes).unwrap();
    assert_eq!(comps_of(&back), comps_of(&d));
    assert_eq!(back.comps.list.iter().map(|c| c.id).collect::<Vec<_>>(), [11, u128::MAX - 1]);
    assert_eq!(back.comp_shown(), Some(u128::MAX - 1), "still the one applied");
    assert!(back.leave_comp());
    assert_eq!(back.layers.iter().map(|l| l.visible).collect::<Vec<_>>(), [true, false, false], "as before the first");
    // none: no tables of theirs
    let (tables, _) = keep::tests_parse(&write(&Document::new(40, 30, 72), 1));
    assert!(!tables.iter().any(|(n, _)| n.starts_with("LayerComp")));
    let project = &tables.iter().find(|(n, _)| n == "Project").unwrap().1;
    assert!(!project.columns.iter().any(|(c, _)| c == comps::PROJECT_COLUMN));
}

#[test]
fn a_files_comps_go_back_as_they_were_until_they_change() {
    let (d, [a, ..]) = with_comps();
    let (mut tables, chunks) = keep::tests_parse(&write(&d, a));
    // bits this app doesn't know, set and not, and a layer the file's comps don't list
    let list = tab(&mut tables, "LayerComp");
    let info = at(list, "CompLayerInfo");
    for r in &mut list.rows {
        let Value::Blob(b) = &mut r[info] else { panic!("no list") };
        // (the second record's bits: its first word but one)
        b[8 + 32 + 26] = 0x04;
        b[7] = 3;
        b.truncate(8 + 3 * 32);
    }
    let source = keep::tests_build(&tables, &chunks);
    let (doc, chosen, _) = read(&source).unwrap();
    assert_eq!(
        comps_of(&doc)[0].1,
        [(true, None), (true, None), (true, None), (false, Some(false))],
        "not listed: hidden"
    );
    assert_eq!(losses(&doc), NONE);
    let saved = write(&doc, chosen);
    assert_eq!(differences(&source, &saved), SAME);
    // a layer hidden by hand: no comp is the one shown any more, the comps stay
    let mut hidden = doc.clone();
    hidden.layers[0].visible = !hidden.layers[0].visible;
    let told = differences(&source, &write(&hidden, chosen));
    assert!(told.contains(&Differs {
        table: "LayerCompManager".into(),
        row: comps::MANAGER,
        column: Some("AppliedLayerCompIndex".into()),
        was: Some(int(1)),
        is: Some(int(-1)),
    }));
    assert!(told.iter().all(|f| f.table != "LayerComp" || f.row == 1), "{told:?}");
    // one renamed, one saved over: written anew, the bits not known kept
    let mut changed = doc.clone();
    assert!(changed.rename_comp(11, "Every one") && changed.apply_comp(11) && changed.save_comp(11));
    let saved = write(&changed, chosen);
    assert!(sound(&changed, &saved));
    let (again, _, _) = read(&saved).unwrap();
    assert_eq!((comps_of(&again), again.comp_shown()), (comps_of(&changed), Some(11)));
    assert!(again.comps.list.iter().all(|c| c.looks[1].1.bits == 0x460), "{:?}", again.comps.list);
    // all deleted: gone from the file, and nothing of the rest changed
    let mut none = doc.clone();
    assert!(none.delete_comps(&[11, u128::MAX - 1]));
    let saved = write(&none, chosen);
    let told = differences(&source, &saved);
    assert!(sound(&none, &saved) && told.iter().all(|f| f.table.starts_with("LayerComp")), "{told:?}");
    assert!(read(&saved).unwrap().0.comps.list.is_empty());
}

#[test]
fn a_file_without_comps_takes_new_ones_and_damaged_ones_dont_stop_it() {
    let (source, mut doc, chosen) = opened();
    assert!(doc.comps.list.is_empty(), "a list without its manager");
    doc.add_comp(5, "First".into());
    let saved = write(&doc, chosen);
    assert!(sound(&doc, &saved));
    let may = |f: &Differs| {
        f.table.starts_with("LayerComp") || (f.table == "Project" && f.column.as_deref() == Some(comps::PROJECT_COLUMN))
    };
    let told: Vec<_> = differences(&source, &saved).into_iter().filter(|f| !may(f)).collect();
    assert_eq!(told, SAME);
    assert_eq!(read(&saved).unwrap().0.comps.list[0].name, "First");
    // a chain that turns on itself, a comp without its list, a comp applied that isn't there
    let (mut tables, chunks) = keep::tests_parse(&saved);
    let list = tab(&mut tables, "LayerComp");
    put(list, "CompNextIndex", "INTEGER", |t, r| (r[at(t, "MainId")] == int(2)).then(|| int(2)));
    put(list, "CompLayerInfo", "BLOB", |_, _| Some(Value::Null));
    put(tab(&mut tables, "LayerCompManager"), "AppliedLayerCompIndex", "INTEGER", |_, _| Some(int(9)));
    let (read, _, _) = read(&keep::tests_build(&tables, &chunks)).unwrap();
    assert_eq!((read.comps.list.len(), read.comp_shown()), (1, None));
}

// ---- foil layers ----

/// The row of the layer called `name` in the file, its columns by name.
fn row_of(bytes: &[u8], name: &str) -> HashMap<String, Value> {
    let (tables, _) = keep::tests_parse(bytes);
    let t = &tables.iter().find(|(n, _)| n == "Layer").unwrap().1;
    let r = t.rows.iter().find(|r| r[at(t, "LayerName")] == words(name)).unwrap_or_else(|| panic!("no row {name}"));
    t.columns.iter().map(|(n, _)| n.clone()).zip(r.iter().cloned()).collect()
}

fn with_foil(finish: craftstudiopaint_engine::foil::Finish) -> (Document, LayerId) {
    let mut d = every_kind();
    let mut hidden = Raster::new(300, 200);
    hidden.set_pixel(7, 9, [0, 0, 0, 255]);
    let id = d.add_foil(Rgba::from_rgb_hex(0xD9A441), finish, hidden);
    (d, id)
}

#[test]
fn a_foil_layer_is_told_by_its_name_and_its_finish_comes_back() {
    use craftstudiopaint_engine::foil::{self, Finish};
    for finish in Finish::ALL {
        let (d, id) = with_foil(finish);
        let bytes = write(&d, id);
        let row = row_of(&bytes, "_SH Shiny Layer");
        // (nothing of ours in it where the name says it all)
        let level = row.get("CraftFoil").cloned().unwrap_or(Value::Null);
        assert_eq!(level, if finish == Finish::Flat { Value::Null } else { int(finish.level()) });
        let (back, ..) = read(&bytes).unwrap();
        let l = back.layers.last().unwrap();
        assert_eq!((l.foil, l.name.as_str(), l.kind), (Some(finish), foil::NAME, LayerKind::Fill));
        assert_eq!((l.fill.rgb_hex(), &l.mask), (0xD9A441, &d.layer(id).unwrap().mask));
        assert_eq!(back.all().iter().filter(|l| l.foil.is_some()).count(), 1, "the other fill is a plain one");
    }
}

#[test]
fn another_apps_foil_layer_is_one_here_and_goes_back_as_it_was() {
    use craftstudiopaint_engine::foil::{self, Finish};
    // a fill layer the other app calls so, with a column this app doesn't know
    let mut d = every_kind();
    let id = d.add_fill(None, Rgba::from_rgb_hex(0xDD6F1F));
    d.layer_mut(id).unwrap().name = "_SH Shiny Layer".into();
    let (mut tables, chunks) = keep::tests_parse(&foreign(&write(&d, id)));
    let layers = tab(&mut tables, "Layer");
    let shiny = |t: &keep::Table, r: &[Value]| r[at(t, "LayerName")] == words("_SH Shiny Layer");
    put(layers, "ShinyNumber", "INTEGER", |t, r| shiny(t, r).then(|| int(42)));
    let source = keep::tests_build(&tables, &chunks);
    let (doc, chosen, _) = read(&source).unwrap();
    let id = doc.layers.last().unwrap().id;
    let l = doc.layer(id).unwrap();
    assert_eq!((l.foil, l.name.as_str()), (Some(Finish::Flat), foil::NAME));
    assert_eq!(losses(&doc), NONE);
    assert_eq!(differences(&source, &write(&doc, chosen)), SAME, "saved back as it was");
    // renamed: the name alone, and a word of ours that it is a foil layer still
    let mut renamed = doc.clone();
    renamed.layer_mut(id).unwrap().name = "Gold".into();
    let saved = write(&renamed, chosen);
    let row = row_of(&saved, "Gold");
    assert_eq!((&row["CraftFoil"], &row["ShinyNumber"]), (&int(0), &int(42)));
    assert_eq!(read(&saved).unwrap().0.layers.last().unwrap().foil, Some(Finish::Flat));
    // another finish and colour: written anew, what isn't known kept, the name still telling it
    let mut changed = doc.clone();
    let l = changed.layer_mut(id).unwrap();
    (l.foil, l.fill) = (Some(Finish::DebossedThick), Rgba::from_rgb_hex(0x3060C0));
    let saved = write(&changed, chosen);
    assert!(sound(&changed, &saved));
    let row = row_of(&saved, "_SH Shiny Layer");
    assert_eq!((&row["CraftFoil"], &row["ShinyNumber"]), (&int(-3), &int(42)));
    let back = read(&saved).unwrap().0;
    let l = back.layers.last().unwrap();
    assert_eq!((l.foil, l.fill.rgb_hex()), (Some(Finish::DebossedThick), 0x3060C0));
    // and flat again: nothing of the last finish stays behind
    let mut flat = back.clone();
    let id = l.id;
    flat.layer_mut(id).unwrap().foil = Some(Finish::Flat);
    assert_eq!(read(&write(&flat, id)).unwrap().0.layers.last().unwrap().foil, Some(Finish::Flat));
}
