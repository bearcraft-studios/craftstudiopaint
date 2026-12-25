//! A document's layer comps in our own files.

use craftstudiopaint_engine::comps::{Applied, LayerComp, LayerComps, Look, Looks, RECORD_BITS};
use craftstudiopaint_engine::document::Document;
use serde_json::{Value, json};

/// A look's switches in a file, a bit each: it shows, it has a mask, which shows, and which moves with it
/// (these two known), it came later than its comp.
const SHOWN: u64 = 1;
const MASK_KNOWN: u64 = 2;
const MASK_ON: u64 = 4;
const LINK_KNOWN: u64 = 8;
const LINKED: u64 = 16;
const LATER: u64 = 32;

fn looks_json(looks: &Looks) -> Value {
    let one = |(id, l): &(u64, Look)| {
        let bit = |on: bool, b: u64| if on { b } else { 0 };
        let flags = bit(l.visible, SHOWN)
            | bit(l.mask.is_some(), MASK_KNOWN)
            | bit(l.mask == Some(true), MASK_ON)
            | bit(l.linked.is_some(), LINK_KNOWN)
            | bit(l.linked == Some(true), LINKED)
            | bit(l.later, LATER);
        json!([id, flags, l.bits])
    };
    looks.iter().map(one).collect()
}

/// The comps as a file has them (none without any).
pub(crate) fn to_json(comps: &LayerComps) -> Option<Value> {
    if comps.list.is_empty() {
        return None;
    }
    let id = |id: u128| format!("{id:032x}");
    let list: Vec<Value> =
        comps.list.iter().map(|c| json!({ "id": id(c.id), "name": c.name, "looks": looks_json(&c.looks) })).collect();
    let applied = comps
        .applied
        .as_ref()
        .map(|a| json!({ "id": id(a.id), "then": looks_json(&a.then), "last": looks_json(&a.last) }));
    Some(json!({ "list": list, "applied": applied }))
}

/// The looks a file has, of the layers `doc` has.
fn looks_from(v: Option<&Value>, doc: &Document) -> Looks {
    let one = |v: &Value| {
        let id = v.get(0)?.as_u64()?;
        if id != craftstudiopaint_engine::document::PAPER && doc.layer(id).is_none() {
            return None;
        }
        let flags = v.get(1)?.as_u64()?;
        let of = |known: u64, on: u64| (flags & known != 0).then_some(flags & on != 0);
        let bits = v.get(2).and_then(Value::as_u64).and_then(|b| u32::try_from(b).ok());
        let look = Look {
            visible: flags & SHOWN != 0,
            mask: of(MASK_KNOWN, MASK_ON),
            linked: of(LINK_KNOWN, LINKED),
            bits: bits.unwrap_or(RECORD_BITS),
            later: flags & LATER != 0,
        };
        Some((id, look))
    };
    v.and_then(Value::as_array).into_iter().flatten().filter_map(one).collect()
}

/// The comps read from a file's `v` for `doc`, its layers read; what isn't there or can't be read is left
/// out.
pub(crate) fn from_json(v: Option<&Value>, doc: &Document) -> LayerComps {
    let Some(v) = v else { return LayerComps::default() };
    let id = |v: &Value| u128::from_str_radix(v.get("id")?.as_str()?, 16).ok();
    let mut list: Vec<LayerComp> = Vec::new();
    for c in v.get("list").and_then(Value::as_array).into_iter().flatten() {
        let Some(id) = id(c).filter(|id| !list.iter().any(|o| o.id == *id)) else { continue };
        let name = c.get("name").and_then(Value::as_str).unwrap_or_default().to_owned();
        list.push(LayerComp { id, name, looks: looks_from(c.get("looks"), doc) });
    }
    let applied = v.get("applied").and_then(|a| {
        let id = id(a).filter(|id| list.iter().any(|c| c.id == *id))?;
        Some(Applied { id, then: looks_from(a.get("then"), doc), last: looks_from(a.get("last"), doc) })
    });
    LayerComps { list, applied }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_keeps_its_comps_and_reads_damaged_ones() {
        let mut d = Document::new(8, 8, 72);
        let first = d.layers[0].id;
        let second = d.add_fill(None, craftstudiopaint_engine::colour::Rgba::WHITE);
        d.layer_mut(second).unwrap().mask.as_mut().unwrap().enabled = false;
        d.add_comp(7, "One".into());
        d.layer_mut(first).unwrap().visible = false;
        d.add_comp(u128::MAX, "Two \u{1F43B}".into());
        d.add_layer();
        d.follow_comps(true);
        assert!(d.apply_comp(7));
        let (back, _) = crate::files::read_project(&crate::files::project_bytes(&d, first)).unwrap();
        assert_eq!(back.comps, d.comps);
        assert_eq!((back.comp_shown(), back.looks()), (Some(7), d.looks()));
        // none: nothing in the file
        assert!(to_json(&LayerComps::default()).is_none());
        // a list with entries that can't be read, a layer that isn't there and a comp twice
        let v = json!({ "list": [3, { "id": "x" }, { "id": "a", "looks": [[first, 1], [99, 1], 5, [0]] }, { "id": "a" }],
            "applied": { "id": "b" } });
        let read = from_json(Some(&v), &d);
        assert_eq!((read.list.len(), read.list[0].looks.len(), read.applied), (1, 1, None));
        for odd in [json!(null), json!([]), json!({ "list": 4 })] {
            assert_eq!(from_json(Some(&odd), &d), LayerComps::default());
        }
    }
}
