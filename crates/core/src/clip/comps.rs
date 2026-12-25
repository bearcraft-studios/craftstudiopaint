//! Layer comps in a `.clip` file: the manager's row (read: the first comp, the last document state's
//! record and which comp is applied) and a row a comp, each a list of the layers by their id strings with
//! how each looks. The last document state is a nameless record beside the list.

use super::sqlite::{Database, Value};
use super::{Rows, anim};
use craftstudiopaint_engine::comps::{Applied, LayerComp, LayerComps, Look, Looks, RECORD_BITS};
use craftstudiopaint_engine::document::{Document, LayerId, PAPER};
use std::collections::{HashMap, HashSet};

/// The comps' two tables, and the project's column naming the manager.
pub(super) const TABLES: [&str; 2] = ["LayerCompManager", "LayerComp"];
pub(super) const PROJECT_COLUMN: &str = "ProjectLayerCompManager";
/// The manager's number (read: always 3).
pub(super) const MANAGER: i64 = 3;

pub(super) const MANAGER_COLUMNS: [(&str, &str); 5] = [
    ("_PW_ID", "INTEGER"),
    ("MainId", "INTEGER"),
    ("FirstLayerCompIndex", "INTEGER"),
    ("LastStateLayerCompIndex", "INTEGER"),
    ("AppliedLayerCompIndex", "INTEGER"),
];
pub(super) const COMP_COLUMNS: [(&str, &str); 7] = [
    ("_PW_ID", "INTEGER"),
    ("MainId", "INTEGER"),
    ("BankId", "INTEGER"),
    ("CompNextIndex", "INTEGER"),
    ("CompName", "TEXT"),
    ("CompUuid", "BLOB"),
    ("CompLayerInfo", "BLOB"),
];

/// A record's bits: the layer shows (GUESS: set in every record of the files known, all of layers that
/// show), and its mask does (read: set for a folder with a mask on alone). Which of the others say that a
/// mask is linked, a ruler shown and linked isn't known: they stay as read.
const SHOWN: u32 = 0x1;
const MASK: u32 = 0x10;
/// A list's length before its count, a record's, and an id string's bytes.
const HEAD: u32 = 8;
const RECORD: u32 = 32;
const ID: u32 = 16;

/// The looks of layer list `b`: each layer's id string as its hex digits, and its record's bits.
fn records(b: &[u8]) -> Vec<(String, u32)> {
    let word = |at: usize| {
        b.get(at..at.checked_add(4)?).and_then(|w| w.try_into().ok()).map(u32::from_be_bytes).map(|w| w as usize)
    };
    let mut out = Vec::new();
    let (Some(mut at), Some(count)) = (word(0), word(4)) else { return out };
    at = at.max(HEAD as usize);
    for _ in 0..count {
        let (Some(size), Some(n)) = (word(at), word(at + 4)) else { break };
        let id = b.get(at + 8..(at + 8).saturating_add(n));
        let (Some(id), Some(bits)) = (id, word((at + 8).saturating_add(n))) else { break };
        out.push((id.iter().map(|x| format!("{x:02x}")).collect(), bits as u32));
        // (a record says its own length: a longer one's further words are passed over)
        at = at.saturating_add(size.max(n + 12));
    }
    out
}

/// Layer list `looks` as the file has it (`id`: a layer's id string's bytes). A layer that came after the
/// comp and is hidden in it stays unlisted, which says the same.
fn list(looks: &Looks, id: &dyn Fn(LayerId) -> Option<Vec<u8>>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut count = 0u32;
    for (layer, l) in looks.iter().filter(|(_, l)| l.visible || !l.later) {
        let Some(id) = id(*layer).filter(|i| i.len() == ID as usize) else { continue };
        let bits =
            l.bits & !(SHOWN | MASK) | if l.visible { SHOWN } else { 0 } | if l.mask == Some(true) { MASK } else { 0 };
        out.extend([RECORD, ID].iter().flat_map(|w| w.to_be_bytes()));
        out.extend(id);
        out.extend([bits, 0].iter().flat_map(|w| w.to_be_bytes()));
        count += 1;
    }
    let mut all: Vec<u8> = [HEAD, count].iter().flat_map(|w| w.to_be_bytes()).collect();
    all.extend(out);
    all
}

/// The names of the comps of the file `db`, in their order.
pub(super) fn names(db: &Database) -> Vec<String> {
    let (managers, rows) = (Rows::of(db, TABLES[0]), Rows::of(db, TABLES[1]));
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut next = managers.rows.first().map_or(0, |m| managers.int(m, "FirstLayerCompIndex"));
    while let Some(row) = rows.main(next).filter(|_| next != 0 && seen.insert(next)) {
        out.push(rows.get(row, "CompName").and_then(Value::as_text).unwrap_or_default().to_owned());
        next = rows.int(row, "CompNextIndex");
    }
    out
}

/// The comps of the file `db` for `doc`, just read from it: `ids` the layers by their id strings' hex
/// digits, `layers` the layers' rows. A layer a comp doesn't list is hidden in it (the official help).
pub(super) fn read(db: &Database, ids: &HashMap<String, LayerId>, layers: &Rows, doc: &Document) -> LayerComps {
    let (managers, rows) = (Rows::of(db, TABLES[0]), Rows::of(db, TABLES[1]));
    let Some(manager) = managers.rows.first() else { return LayerComps::default() };
    let paper = layers.rows.iter().find(|r| layers.int(r, "LayerType") == super::PAPER_TYPE);
    let paper = paper.and_then(|r| layers.get(r, "LayerUuid")).and_then(Value::as_text).map(anim::uuid_key);
    let now = doc.looks();
    let looks = |row: &[Value]| -> Looks {
        let read = rows.get(row, "CompLayerInfo").and_then(Value::as_bytes).map(records).unwrap_or_default();
        let mut said: HashMap<LayerId, u32> = HashMap::new();
        for (id, bits) in read {
            let of_paper = || (paper.as_ref() == Some(&id)).then_some(PAPER);
            if let Some(layer) = ids.get(&id).copied().or_else(of_paper) {
                said.entry(layer).or_insert(bits);
            }
        }
        let one = |(layer, l): &(LayerId, Look)| {
            let bits = said.get(layer).copied();
            let look = Look {
                visible: bits.is_some_and(|b| b & SHOWN != 0),
                mask: l.mask.map(|on| bits.map_or(on, |b| b & MASK != 0)),
                linked: None,
                bits: bits.map_or(RECORD_BITS, |b| b & !(SHOWN | MASK)),
                later: bits.is_none(),
            };
            (*layer, look)
        };
        now.iter().map(one).collect()
    };
    let mut comps = LayerComps::default();
    let mut seen = HashSet::new();
    let mut next = managers.int(manager, "FirstLayerCompIndex");
    while let Some(row) = rows.main(next).filter(|_| next != 0 && seen.insert(next)) {
        let uuid = rows.get(row, "CompUuid").and_then(Value::as_bytes).and_then(|b| b.try_into().ok());
        // (one without a number of its own, or with another's: its place's)
        let id =
            uuid.map(u128::from_be_bytes).filter(|id| comps.get(*id).is_none()).unwrap_or(next.unsigned_abs().into());
        let name = rows.get(row, "CompName").and_then(Value::as_text).unwrap_or_default().to_owned();
        comps.list.push(LayerComp { id, name, looks: looks(row) });
        next = rows.int(row, "CompNextIndex");
    }
    // the one applied (GUESS: by its place in the list; believed only while the layers look as it says)
    let place = managers.get(manager, "AppliedLayerCompIndex").and_then(Value::as_int).unwrap_or(-1);
    let applied = usize::try_from(place).ok().and_then(|k| comps.list.get(k));
    let as_now = |c: &&LayerComp| {
        c.looks.iter().zip(&now).all(|(a, b)| a.0 == b.0 && (a.1.visible, a.1.mask) == (b.1.visible, b.1.mask))
    };
    comps.applied = applied.filter(as_now).map(|c| {
        let last = rows.main(managers.int(manager, "LastStateLayerCompIndex")).map(|r| looks(r));
        Applied { id: c.id, then: now.clone(), last: last.unwrap_or_else(|| now.clone()) }
    });
    comps
}

/// The manager's row and the comps' for `doc` (`uuids`, `paper`: the id strings its layers and its paper
/// are written with), the last document state's first.
pub(super) fn rows(
    doc: &Document,
    uuids: &HashMap<LayerId, String>,
    paper: Option<&str>,
    last_id: u128,
) -> [Vec<Vec<Value>>; 2] {
    let id = |l: LayerId| {
        let text = if l == PAPER { paper } else { uuids.get(&l).map(String::as_str) };
        text.map(anim::uuid_bytes)
    };
    let int = Value::Int;
    let shown = doc.comp_shown();
    let last = doc.comps.applied.as_ref().filter(|_| shown.is_some()).map_or_else(|| doc.looks(), |a| a.last.clone());
    let row = |n: i64, next: i64, name: &str, uuid: u128, looks: &Looks| {
        let uuid = Value::Blob(uuid.to_be_bytes().to_vec());
        vec![int(n), int(n), int(MANAGER), int(next), Value::Text(name.into()), uuid, Value::Blob(list(looks, &id))]
    };
    let list = &doc.comps.list;
    let mut comps = vec![row(1, 0, "", last_id, &last)];
    comps.extend(list.iter().enumerate().map(|(k, c)| {
        let n = k as i64 + 2;
        row(n, if k + 1 < list.len() { n + 1 } else { 0 }, &c.name, c.id, &c.looks)
    }));
    let applied = shown.and_then(|id| doc.comps.index(id)).map_or(-1, |k| k as i64);
    let first = if list.is_empty() { 0 } else { 2 };
    [vec![vec![int(1), int(MANAGER), int(first), int(1), int(applied)]], comps]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_list_is_laid_out_as_the_files_have_it() {
        // (as measured: the paper and a layer that show, then a folder with a mask)
        let look =
            |mask: Option<bool>, visible: bool| Look { visible, mask, linked: None, bits: RECORD_BITS, later: false };
        let looks = vec![(PAPER, look(None, true)), (4, look(Some(true), true)), (9, look(Some(false), false))];
        let id = |l: LayerId| (l != 9).then(|| vec![l as u8 + 1; 16]);
        let b = list(&looks, &id);
        let word = |k: usize| u32::from_be_bytes(b[k * 4..k * 4 + 4].try_into().unwrap());
        assert_eq!(b.len(), 8 + 2 * 32);
        assert_eq!([word(0), word(1), word(2), word(3), word(8), word(9)], [8, 2, 32, 16, 0x661, 0]);
        assert_eq!([word(10), word(16)], [32, 0x671]);
        assert_eq!(records(&b), [("01".repeat(16), 0x661), ("05".repeat(16), 0x671)]);
        // cut short, a count too high, a record longer than known: what is there
        assert_eq!(records(&b[..60]).len(), 1);
        for k in 0..68 {
            assert!(records(&b[..k]).len() < 2);
        }
        let mut long = b.clone();
        long[7] = 200;
        assert_eq!(records(&long).len(), 2);
        long[8..12].copy_from_slice(&36u32.to_be_bytes());
        long.splice(40..40, [7; 4]);
        assert_eq!(records(&long)[1], ("05".repeat(16), 0x671));
    }
}
