//! A work's management file kept with the work: written again, everything in it this app doesn't
//! read goes back as the file had it (the author, the story's name, the notes on the pages,
//! entries of kinds it doesn't know, the registry), with only what the work changed put in. A file
//! that can't go back whole isn't written over: the work is asked to be saved as a new one.

use std::collections::{HashMap, HashSet};

use super::{PROJECT_COLUMNS, Work, read_cmc};
use crate::clip::sqlite::{self, Database, Schema, Value};
use crate::clip::sqlitewrite::{self, NewTable};

/// A table as the file has it, with its index (its name, its line and the column it is on).
struct Table {
    name: String,
    sql: String,
    columns: Vec<String>,
    rowid: Option<usize>,
    key: Vec<usize>,
    rows: Vec<Vec<Value>>,
    index: Option<(String, String, usize)>,
}

impl Table {
    fn at(&self, column: &str) -> Option<usize> {
        self.columns.iter().position(|c| c == column)
    }

    /// The column a row is named by.
    fn id(&self) -> Option<usize> {
        self.at("MainId").or_else(|| self.at("_PW_ID"))
    }

    fn row_of(&self, id: i64) -> Option<usize> {
        let at = self.id()?;
        self.rows.iter().position(|r| r.get(at).and_then(Value::as_int) == Some(id))
    }

    fn get(&self, row: usize, column: &str) -> Option<&Value> {
        self.rows.get(row)?.get(self.at(column)?)
    }

    fn int(&self, row: usize, column: &str) -> i64 {
        self.get(row, column).and_then(Value::as_int).unwrap_or(0)
    }

    fn set(&mut self, row: usize, column: &str, v: Value) {
        if let Some(at) = self.at(column)
            && let Some(slot) = self.rows.get_mut(row).and_then(|r| r.get_mut(at))
        {
            *slot = v;
        }
    }

    /// The highest whole number in `column` (0 for none).
    fn top(&self, column: &str) -> i64 {
        let at = self.at(column);
        self.rows.iter().filter_map(|r| r.get(at?)?.as_int()).max().unwrap_or(0)
    }
}

/// The tables of a management file, and whether they are all it holds (nothing in it unread, or of a
/// kind that isn't written here).
fn tables(bytes: &[u8]) -> Option<(Vec<Table>, bool)> {
    let db = sqlite::open(bytes)?;
    let (indexes, mut whole) = indexes(&db);
    // the numbers an application may keep in the header
    whole &= [60..64, 68..72].iter().all(|r| bytes.get(r.clone()) == Some(&[0; 4][..]));
    let mut out: Vec<Table> = Vec::new();
    for (name, sql) in db.tables() {
        let schema = Schema::of(&sql);
        whole &= !schema.without_rowid && !schema.special;
        let Some(t) = db.table(&name) else {
            whole = false;
            continue;
        };
        whole &= t.rows.iter().all(|r| r.len() == t.columns.len());
        let key = if schema.rowid.is_some() { Vec::new() } else { schema.key };
        out.push(Table { name, sql, columns: t.columns, rowid: schema.rowid, key, rows: t.rows, index: None });
    }
    for (name, table, sql) in indexes {
        let column = sql.rsplit_once('(').and_then(|(_, c)| c.split_once(')')).map(|(c, _)| c.trim().to_owned());
        let on = out.iter_mut().find(|t| t.name.eq_ignore_ascii_case(&table)).and_then(|t| {
            let at = t.at(column.as_deref()?.trim_matches(['"', '\'', '`', '[', ']']))?;
            t.index.is_none().then_some((t, at))
        });
        let plain = sql.trim_start().get(..12).is_some_and(|s| s.eq_ignore_ascii_case("CREATE INDEX"));
        match on.filter(|_| plain && sql.trim_end().ends_with(')')) {
            Some((t, at)) => t.index = Some((name, sql, at)),
            None => whole = false,
        }
    }
    whole &= !db.damaged();
    Some((out, whole))
}

/// The file's own indexes (each its name, its table and its line), and whether it holds nothing but
/// tables and indexes.
fn indexes(db: &Database) -> (Vec<(String, String, String)>, bool) {
    let mut out = Vec::new();
    let mut whole = true;
    for (kind, name, table, sql) in db.entries() {
        match kind.as_str() {
            "table" => {}
            // (one made for a key has no line of its own: the key makes it again)
            "index" if sql.is_empty() => {}
            "index" => out.push((name, table, sql)),
            _ => whole = false,
        }
    }
    (out, whole)
}

/// Whether management file `bytes` can be written again with nothing of it lost.
pub(super) fn whole(bytes: &[u8]) -> bool {
    tables(bytes).is_some_and(|(_, whole)| whole)
}

/// Work `w`'s management file, made from `file` as it was read: its settings with what the work
/// changed, its list of pages in their order now, all else as it was; none when that can't be done
/// (what is made wouldn't read back as the work).
pub(super) fn written(w: &Work, file: &[u8]) -> Option<Vec<u8>> {
    let (mut tables, _) = tables(file)?;
    let listing = read_cmc(file).ok()?;
    let listed = listing.nodes.clone();
    let was = Work::from_listing(&w.name, listing, Vec::new());
    let project = tables.iter_mut().find(|t| t.name.eq_ignore_ascii_case("Project"))?;
    let root = project.int(0, "ProjectRootCanvasNode");
    for c in PROJECT_COLUMNS {
        let now = w.project_value(c);
        if now != was.project_value(c) {
            project.set(0, c, now);
        }
    }
    list_pages(&mut tables, w, &listed, root)?;
    let out = write(&tables);
    // a last look: it reads back as the work
    let back = read_cmc(&out).ok()?;
    let pages = back.pages.iter().map(|(f, s)| (f.as_str(), *s));
    (pages.eq(w.pages.iter().map(|p| (p.file.as_str(), p.spread)))
        && (back.webtoon, back.wrap_left) == (w.webtoon, w.wrap_left)
        && (back.binding, back.start, &back.setup, &back.folio) == (w.binding, w.start, &w.setup, &w.folio))
        .then_some(out)
}

/// The file of `tables`.
fn write(tables: &[Table]) -> Vec<u8> {
    let new: Vec<NewTable> = tables
        .iter()
        .map(|t| NewTable {
            sql: Some(&t.sql),
            rowid: t.rowid,
            index: t.index.as_ref().map(|(n, s, at)| (n.as_str(), s.as_str(), *at)),
            ..NewTable::new(&t.name, &[], &t.key, t.rows.clone())
        })
        .collect();
    sqlitewrite::write(&new)
}

/// The notes on a page, which go along when two pages become one.
const NOTES: [&str; 2] = ["Memo", "BookBindMemo"];

/// The page list written again in the work's order: each page's own row with its place, its file and
/// whether it is a spread; new pages' rows after the others; rows of pages taken out gone; entries
/// that aren't pages this app opens left where they stood among the others.
fn list_pages(tables: &mut [Table], w: &Work, listed: &[i64], root: i64) -> Option<()> {
    // the numbers given out so far: the registry's, the row counter's
    let registry = |tables: &[Table], table: &str, name: &str, number: &str| {
        let t = tables.iter().find(|t| t.name == table)?;
        let row = (0..t.rows.len())
            .find(|&r| t.get(r, name).and_then(Value::as_text).is_some_and(|n| n.eq_ignore_ascii_case("CanvasNode")))?;
        Some((row, t.int(row, number)))
    };
    let elements = registry(tables, "ElemScheme", "TableName", "MaxIndex");
    let counter = registry(tables, "sqlite_sequence", "name", "seq");
    let t = tables.iter_mut().find(|t| t.name.eq_ignore_ascii_case("CanvasNode"))?;
    let root = t.row_of(root).or_else(|| (0..t.rows.len()).find(|&r| t.int(r, "Type") == 0))?;
    let root_id = t.rows.get(root)?.get(t.id()?)?.as_int()?;

    // the root's list as the file has it, and after which page each entry that isn't one stands
    let mut chain = Vec::new();
    let mut seen = HashSet::new();
    let mut at = t.int(root, "FirstChildIndex");
    while at > 0 && seen.insert(at) {
        let Some(row) = t.row_of(at) else { break };
        chain.push(at);
        at = t.int(row, "NextIndex");
    }
    let mine: HashSet<i64> = w.pages.iter().filter_map(|p| p.nodes.first().copied()).collect();
    let mut others: HashMap<Option<i64>, Vec<i64>> = HashMap::new();
    let mut after = None;
    for id in chain {
        if !listed.contains(&id) {
            others.entry(after).or_default().push(id);
        } else if mine.contains(&id) {
            after = Some(id);
        }
    }

    let given = t.top("MainId").max(t.top("_PW_ID")).max(elements.map_or(0, |e| e.1)).max(counter.map_or(0, |c| c.1));
    let mut top = given;
    let mut order = others.remove(&None).unwrap_or_default();
    let mut used = HashSet::new();
    for p in &w.pages {
        let own = p.nodes.first().copied().filter(|id| listed.contains(id) && t.row_of(*id).is_some());
        let id = match own.filter(|id| used.insert(*id)) {
            Some(id) => id,
            None => {
                top += 1;
                let row = t.columns.iter().map(|c| new_page_value(c, top)).collect();
                t.rows.push(row);
                used.insert(top);
                top
            }
        };
        let row = t.row_of(id)?;
        // the notes of a page put into this one
        let joined: Vec<usize> = p.nodes.iter().skip(1).filter_map(|n| t.row_of(*n)).collect();
        for from in joined {
            for c in NOTES {
                let text = |r: usize| t.get(r, c).and_then(Value::as_text).unwrap_or_default().to_owned();
                let (had, more) = (text(row), text(from));
                if !more.is_empty() && had != more {
                    let both = if had.is_empty() { more } else { format!("{had}\n{more}") };
                    t.set(row, c, Value::Text(both));
                }
            }
        }
        let flag = t.int(row, "PageFlag");
        if (flag & 1 == 1) != p.spread {
            t.set(row, "PageFlag", Value::Int((flag & !1) | i64::from(p.spread)));
            // what the file said of the page's size and when it was written isn't true any more
            let stale: Vec<String> =
                t.columns.iter().filter(|c| c.starts_with("Link") && *c != "LinkPath").cloned().collect();
            for c in stale {
                t.set(row, &c, Value::Null);
            }
        }
        let link = t.get(row, "LinkPath").and_then(Value::as_text).unwrap_or_default();
        if link.strip_prefix(".:").unwrap_or(link) != p.file {
            t.set(row, "LinkPath", Value::Text(format!(".:{}", p.file)));
        }
        order.push(id);
        order.extend(others.remove(&Some(id)).unwrap_or_default());
    }

    // the pages taken out, then the list's links
    let at = t.id()?;
    t.rows.retain(|r| {
        let id = r.get(at).and_then(Value::as_int).unwrap_or(0);
        !listed.contains(&id) || used.contains(&id)
    });
    for (k, id) in order.iter().enumerate() {
        let next = order.get(k + 1).copied().unwrap_or(0);
        let row = t.row_of(*id)?;
        t.set(row, "NextIndex", Value::Int(next));
    }
    let root = t.row_of(root_id)?;
    let first = order.first().copied().unwrap_or(0);
    t.set(root, "FirstChildIndex", Value::Int(first));
    if !order.contains(&t.int(root, "SelectedIndex")) {
        t.set(root, "SelectedIndex", Value::Int(first));
    }

    // the numbers given to new pages are told where the file keeps count of them
    for (table, column, found) in [("ElemScheme", "MaxIndex", elements), ("sqlite_sequence", "seq", counter)] {
        if top > given
            && let Some((row, _)) = found
            && let Some(t) = tables.iter_mut().find(|t| t.name == table)
        {
            t.set(row, column, Value::Int(top));
        }
    }
    Some(())
}

/// What a new page's row numbered `id` holds in `column` (as a new work's pages have it; nothing
/// in a column this app doesn't know).
fn new_page_value(column: &str, id: i64) -> Value {
    match column {
        "_PW_ID" | "MainId" => Value::Int(id),
        "Type" => Value::Int(2),
        "NextIndex" | "FirstChildIndex" | "SelectedIndex" | "CanvasIndex" | "PageFlag" | "BookBindWarning" => {
            Value::Int(0)
        }
        "BookBindWarningDef" => Value::Int(1),
        "Memo" | "BookBindMemo" => Value::Text(String::new()),
        _ => Value::Null,
    }
}

#[cfg(test)]
#[path = "book_tests.rs"]
mod tests;
