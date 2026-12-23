//! Checks that a work's management file written again loses nothing: one given all a file can hold
//! that this app doesn't read is written back unchanged, then with pages added, moved, joined and
//! taken out, and compared table by table, row by row.

use super::super::{Binding, PageSetup, Side, page_file};
use super::*;
use crate::pagefile::PageFile;

fn small() -> PageSetup {
    PageSetup {
        canvas: (20.0, 30.0),
        dpi: 72,
        trim: (15.0, 25.0),
        bleed: 1.0,
        inner: (10.0, 20.0),
        ..Default::default()
    }
}

fn words(s: &str) -> Value {
    Value::Text(s.to_owned())
}

fn tab<'a>(tables: &'a mut [Table], name: &str) -> &'a mut Table {
    tables.iter_mut().find(|t| t.name == name).unwrap_or_else(|| panic!("no table {name}"))
}

/// Column `c` of `kind` added to `t`, its rows' values `pick` of their place.
fn widen(t: &mut Table, c: &str, kind: &str, pick: impl Fn(usize) -> Value) {
    let end = t.sql.rfind(')').unwrap();
    t.sql.insert_str(end, &format!(", {c} {kind} DEFAULT NULL"));
    t.columns.push(c.to_owned());
    for (k, r) in t.rows.iter_mut().enumerate() {
        r.push(pick(k));
    }
}

/// A table of columns `cols` ("name type, ..."), its first numbering the rows when it is `_PW_ID`.
fn table(name: &str, cols: &str, rows: Vec<Vec<Value>>) -> Table {
    let sql = format!("CREATE TABLE {name}({cols})");
    let schema = Schema::of(&sql);
    let key = if schema.rowid.is_some() { Vec::new() } else { schema.key };
    Table { name: name.into(), sql, columns: schema.names, rowid: schema.rowid, key, rows, index: None }
}

/// The management file of a work of `count` pages as another app could have left it: an author, page
/// numbers shown, a setting and columns this app doesn't know, notes on two pages, an entry of another
/// kind after the first page, the registry, a table of its own; and its pages' files.
fn foreign(count: u32) -> (Vec<u8>, Vec<PageFile>) {
    let w = Work::new("Comic", small(), Binding::Left, Side::Right, count, false);
    let (mut tables, whole) = tables(&w.new_cmc()).unwrap();
    assert!(whole);
    let project = tab(&mut tables, "Project");
    project.set(0, "ComicStoryAuthorName", words("A name"));
    project.set(0, "ComicStoryUsePageNumber", Value::Int(1));
    project.set(0, "ComicStoryNombreFontSize", Value::Real(12.5));
    widen(project, "LaterSetting", "BLOB", |_| Value::Blob(vec![7; 300]));
    let nodes = tab(&mut tables, "CanvasNode");
    nodes.set(2, "Memo", words("the second page"));
    nodes.set(3, "Memo", words("the third page"));
    nodes.set(3, "BookBindMemo", words("cut here"));
    widen(nodes, "LinkWidth", "REAL", |k| if k == 0 { Value::Null } else { Value::Real(20.0) });
    // another kind of entry, numbered past the pages, after the first of them (row 1)
    let id = i64::from(count) + 2;
    let after = nodes.int(1, "NextIndex");
    let mut other: Vec<Value> = nodes.columns.iter().map(|c| new_page_value(c, id)).collect();
    other[nodes.at("Type").unwrap()] = Value::Int(7);
    other[nodes.at("NextIndex").unwrap()] = Value::Int(after);
    other[nodes.at("Memo").unwrap()] = words("a part's title");
    nodes.rows.push(other);
    nodes.set(1, "NextIndex", Value::Int(id));
    let counts = tab(&mut tables, "sqlite_sequence");
    let row = counts.rows.iter().position(|r| r[0] == words("CanvasNode")).unwrap();
    counts.set(row, "seq", Value::Int(id));
    let element = |k: i64, n: &str, max: i64| vec![Value::Int(k), words(n), Value::Int(0), Value::Int(max)];
    tables.push(table(
        "ElemScheme",
        "_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, TableName TEXT, ElemType INTEGER, MaxIndex INTEGER",
        vec![element(1, "Offscreen", 0), element(2, "CanvasNode", id), element(3, "Project", 1)],
    ));
    tables.push(table("Elsewhere", "k TEXT PRIMARY KEY, v BLOB", vec![vec![words("a"), Value::Blob(vec![1; 5000])]]));
    (write(&tables), w.pages.iter().map(|p| p.bytes.clone()).collect())
}

fn opened(count: u32) -> (Vec<u8>, Work) {
    let (bytes, files) = foreign(count);
    let w = Work::from_listing("Comic", read_cmc(&bytes).unwrap(), files);
    (bytes, w)
}

type Row = Vec<(String, Value)>;
type Named = (String, String, Option<(String, String)>, Vec<Row>);

/// Every table of a file: its name, its line, its index and its rows by their columns' names.
fn all_of(bytes: &[u8]) -> Vec<Named> {
    let (tables, whole) = tables(bytes).unwrap();
    assert!(whole, "nothing in it is out of reach");
    let rows = |t: &Table| t.rows.iter().map(|r| t.columns.iter().cloned().zip(r.iter().cloned()).collect()).collect();
    tables
        .iter()
        .map(|t| (t.name.clone(), t.sql.clone(), t.index.as_ref().map(|i| (i.0.clone(), i.1.clone())), rows(t)))
        .collect()
}

fn rows<'a>(all: &'a [Named], table: &str) -> &'a [Row] {
    &all.iter().find(|t| t.0 == table).unwrap().3
}

fn value<'a>(r: &'a [(String, Value)], c: &str) -> &'a Value {
    &r.iter().find(|(n, _)| n == c).unwrap().1
}

/// The root's list: each entry's number, kind, file and note.
fn listed(all: &[Named]) -> Vec<(i64, i64, String, String)> {
    let nodes = rows(all, "CanvasNode");
    let by = |id: i64| nodes.iter().find(|r| value(r, "MainId").as_int() == Some(id)).unwrap();
    let text = |v: &Value| v.as_text().unwrap_or_default().to_owned();
    let mut at = value(by(1), "FirstChildIndex").as_int().unwrap();
    let mut out = Vec::new();
    while at != 0 && out.len() < 50 {
        let r = by(at);
        let kind = value(r, "Type").as_int().unwrap();
        out.push((at, kind, text(value(r, "LinkPath")), text(value(r, "Memo"))));
        at = value(r, "NextIndex").as_int().unwrap();
    }
    out
}

fn link(n: u32) -> String {
    format!(".:{}", page_file(n))
}

#[test]
fn a_management_file_written_again_unchanged_is_the_file_it_was() {
    let (before, w) = opened(4);
    let (after, whole) = w.cmc();
    assert!(whole);
    assert_eq!(all_of(&after), all_of(&before));
    // and again from the one just written
    let mut w = w;
    w.keep_cmc(&after);
    assert_eq!(all_of(&w.cmc_bytes()), all_of(&before));
}

#[test]
fn pages_added_moved_and_taken_out_change_the_list_alone() {
    let (before, mut w) = opened(4);
    let before = all_of(&before);
    assert_eq!(
        listed(&before).iter().map(|e| (e.0, e.1)).collect::<Vec<_>>(),
        [(2, 2), (6, 7), (3, 2), (4, 2), (5, 2)],
        "the other kind's entry after the first page"
    );
    // a new page after the second, the first moved to the end, the last of the old ones taken out
    w.add_pages(Some(1), 1, false);
    w.press(0, false, false);
    w.move_selected(w.pages.len()).unwrap();
    let last = w.pages.iter().position(|p| p.file == page_file(4)).unwrap();
    w.press(last, false, false);
    w.delete_selected().unwrap();
    w.binding = Binding::Right;
    let (bytes, whole) = w.cmc();
    assert!(whole);
    let after = all_of(&bytes);
    let note = |s: &str| s.to_owned();
    assert_eq!(
        listed(&after),
        [
            (3, 2, link(2), note("the second page")),
            (7, 2, link(5), note("")),
            (4, 2, link(3), note("the third page")),
            (2, 2, link(1), note("")),
            (6, 7, note(""), note("a part's title")),
        ],
        "each page keeps its number and its notes, the entry stays after its page, the new page's is new"
    );
    assert_eq!(rows(&after, "CanvasNode").len(), 6, "the page taken out is gone");
    // the settings: only the binding and the highest file number
    let (was, is) = (&rows(&before, "Project")[0], &rows(&after, "Project")[0]);
    let changed: Vec<&str> = was.iter().zip(is).filter(|(a, b)| a != b).map(|(a, _)| a.0.as_str()).collect();
    assert_eq!(changed, ["ComicBindPosition", "MaxCanvasFileIndex"]);
    // the counts know the new entry; every other table is as it was
    let count = |all: &[Named], table: &str, name: &str, n: &str, c: &str| {
        rows(all, table).iter().find(|r| *value(r, n) == words(name)).map(|r| value(r, c).clone())
    };
    assert_eq!(count(&after, "ElemScheme", "CanvasNode", "TableName", "MaxIndex"), Some(Value::Int(7)));
    assert_eq!(count(&after, "sqlite_sequence", "CanvasNode", "name", "seq"), Some(Value::Int(7)));
    assert_eq!(rows(&after, "Elsewhere"), rows(&before, "Elsewhere"));
    assert_eq!(rows(&after, "ElemScheme")[0], rows(&before, "ElemScheme")[0]);
    // it opens again as the work
    let l = read_cmc(&bytes).unwrap();
    assert_eq!((l.binding, l.pages.len()), (Binding::Right, 4));
}

#[test]
fn pages_joined_keep_both_their_notes_and_a_spread_cut_keeps_its_row() {
    let (_, mut w) = opened(4);
    // pages 2 and 3 share a spread: one file, the second's
    let doc = |w: &Work, i: usize| w.document(i).unwrap().0;
    let (a, b) = (doc(&w, 1), doc(&w, 2));
    w.combine(1, &a, &b, true).unwrap();
    let (bytes, whole) = w.cmc();
    assert!(whole);
    let after = all_of(&bytes);
    let spread = rows(&after, "CanvasNode").iter().find(|r| value(r, "MainId").as_int() == Some(4)).unwrap().clone();
    assert_eq!(value(&spread, "PageFlag"), &Value::Int(1));
    assert_eq!(value(&spread, "Memo"), &words("the third page\nthe second page"));
    assert_eq!(value(&spread, "BookBindMemo"), &words("cut here"));
    // what the file said of the page's width isn't true of the spread
    assert_eq!(value(&spread, "LinkWidth"), &Value::Null);
    assert_eq!(listed(&after).len(), 4);
    // cut again: the first page keeps the row, the other's is new
    w.keep_cmc(&bytes);
    let whole_page = doc(&w, 1);
    w.split(1, &whole_page).unwrap();
    let after = all_of(&w.cmc_bytes());
    let l = listed(&after);
    assert_eq!((l[2].0, l[2].3.as_str()), (4, "the third page\nthe second page"));
    assert_eq!((l[3].0, l[3].2.as_str()), (7, ".:page0005.clip"));
}

#[test]
fn a_file_that_cant_go_back_whole_says_so() {
    let (bytes, files) = foreign(2);
    let work = |b: &[u8]| Work::from_listing("Comic", read_cmc(b).unwrap(), files.clone());
    assert!(work(&bytes).cmc().1);
    // an application's number in the header, a kept view, a key with an order of its own
    let mut numbered = bytes.clone();
    numbered[63] = 4;
    assert!(!work(&numbered).cmc().1);
    let spoiled = |sql: &str, rows: Vec<Vec<Value>>| {
        let (mut t, _) = tables(&bytes).unwrap();
        let schema = Schema::of(sql);
        t.push(Table {
            name: "Extra".into(),
            sql: sql.into(),
            columns: schema.names,
            rowid: None,
            key: Vec::new(),
            rows,
            index: None,
        });
        write(&t)
    };
    let odd = spoiled("CREATE TABLE Extra(k TEXT COLLATE NOCASE)", vec![vec![words("x")]]);
    assert!(!work(&odd).cmc().1);
    // cut short: what is left of it is read, but never written over it
    let mut readable = 0;
    for page in 1..bytes.len() / 4096 {
        // (a page of a table's rows, or of their order)
        if !matches!(bytes[page * 4096], 0x05 | 0x0D) {
            continue;
        }
        let mut broken = bytes.clone();
        broken[page * 4096..page * 4096 + 64].fill(0);
        if let Ok(listing) = read_cmc(&broken) {
            readable += 1;
            assert!(!Work::from_listing("Comic", listing, files.clone()).cmc().1, "page {page}");
        }
    }
    assert!(readable > 0, "what is left of it is read, but never written over it");
    // a work made here has nothing to lose, and its own file goes back the same way
    let mut new = Work::new("Comic", small(), Binding::Left, Side::Right, 3, true);
    let (first, whole) = new.cmc();
    assert!(whole);
    new.keep_cmc(&first);
    assert_eq!(all_of(&new.cmc_bytes()), all_of(&first));
}

#[test]
#[ignore = "reads the folder CMC_REF names: works' own files"]
fn the_works_files_written_again_lose_nothing() {
    let folder = std::env::var("CMC_REF").expect("a folder");
    let out = std::env::var("CMC_OUT").ok();
    let mut seen = 0;
    for f in std::fs::read_dir(folder).unwrap().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".cmc") {
            continue;
        }
        let bytes = std::fs::read(f.path()).unwrap();
        let l = read_cmc(&bytes).unwrap();
        let blank = PageFile::new(small().blank(false));
        let files = vec![blank; l.pages.len()];
        let mut w = Work::from_listing("Comic", l, files);
        let (same, whole) = w.cmc();
        assert!(whole, "{name}");
        assert_eq!(all_of(&same), all_of(&bytes), "{name}");
        // a page added: the pages' list, the counts and the highest file number alone
        w.add_pages(Some(0), 1, false);
        let (more, whole) = w.cmc();
        assert!(whole, "{name}");
        for (a, b) in all_of(&bytes).iter().zip(all_of(&more)) {
            let same = a.3 == b.3;
            println!(
                "{name}: {} {} rows, then {}: {}",
                a.0,
                a.3.len(),
                b.3.len(),
                if same { "same" } else { "changed" }
            );
            let may = ["Project", "CanvasNode", "ElemScheme", "sqlite_sequence"].contains(&a.0.as_str());
            assert!(same || may, "{name}: {}", a.0);
        }
        if let Some(out) = &out {
            let place = |k: &str| std::path::Path::new(out).join(format!("{k}_{name}"));
            std::fs::write(place("same"), same).unwrap();
            std::fs::write(place("more"), more).unwrap();
        }
        seen += 1;
    }
    println!("{seen} management files");
    assert!(seen > 0);
}
