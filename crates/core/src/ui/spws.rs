//! `.spws` workspace files read: the palettes' columns, booths and tabs, the name and the units. Their
//! shortcuts, the command bar's buttons (by numbers of their own) and floating windows are left out,
//! and of a column that switches between pages only the page shown is read.
//!
//! The file is a database whose `workspaceplacement` holds the layout in one blob, a tagged tree: a
//! number is its count of bytes, then the bytes, big-endian; a text its length as a number, then UTF-8.
//! A list or object starts with 1, "typename", its type's name and how many entries it has (an object's
//! each after their key); a value is a letter for its kind, then the value (`take_value`).

use serde_json::{Map, Value, json};

use super::layout::{MATERIAL_PALETTES, Palette};
use crate::clip::sqlite;

/// The deepest tree read.
const DEPTH: usize = 40;

/// What of a file is read: its name, the palettes as the kept settings hold them, and the units'
/// numbers (length, text).
pub(super) struct Spws {
    pub name: String,
    pub palettes: Value,
    pub units: (i64, i64),
}

/// The workspace in `bytes`; none when it isn't one or is broken.
pub(super) fn read(bytes: &[u8]) -> Option<Spws> {
    let db = sqlite::open(bytes)?;
    let cell = |table: &str, column: &str| -> Option<sqlite::Value> {
        let t = db.table(table)?;
        let at = t.columns.iter().position(|c| c.eq_ignore_ascii_case(column))?;
        t.rows.first()?.get(at).cloned()
    };
    let blob = cell("workspaceplacement", "workspaceplacement")?;
    let tree = Blob(blob.as_bytes()?).container(true, 0)?;
    let unit = |c: &str| cell("workspacepreference", c).and_then(|v| v.as_int()).unwrap_or(0);
    Some(Spws {
        name: cell("workspaceinfomation", "workspaceinfomationname")
            .and_then(|v| v.as_text().map(str::to_owned))
            .unwrap_or_default(),
        palettes: palettes(tree.get("dockplacementpalette")?.get("mainframe")?.get("dock")?)?,
        units: (unit("workspacegloballengthunit"), unit("workspacetextunit")),
    })
}

/// The object `bytes` hold in the same packed form (an auto action set's file is one); none when they don't.
pub(super) fn tree(bytes: &[u8]) -> Option<Value> {
    Blob(bytes).container(true, 0)
}

/// The bytes not read yet, taken from the front.
struct Blob<'a>(&'a [u8]);

impl<'a> Blob<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1)?.first().copied()
    }

    fn number(&mut self) -> Option<u64> {
        let n = usize::from(self.byte()?);
        (n <= 8).then_some(())?;
        Some(self.take(n)?.iter().fold(0, |v, b| (v << 8) | u64::from(*b)))
    }

    fn text(&mut self) -> Option<String> {
        let n = usize::try_from(self.number()?).ok()?;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }

    /// A list, or with `keyed` an object (its type's name under "@type").
    fn container(&mut self, keyed: bool, depth: usize) -> Option<Value> {
        if depth > DEPTH || self.number()? != 1 || self.text()? != "typename" || self.byte()? != 0x06 {
            return None;
        }
        let kind = self.text()?;
        let count = self.number()?;
        let (mut list, mut object) = (Vec::new(), Map::new());
        for _ in 0..count {
            if keyed {
                let key = self.text()?;
                object.insert(key, self.take_value(depth)?);
            } else {
                list.push(self.take_value(depth)?);
            }
        }
        if !keyed {
            return Some(Value::Array(list));
        }
        object.insert("@type".into(), json!(kind));
        Some(Value::Object(object))
    }

    fn take_value(&mut self, depth: usize) -> Option<Value> {
        Some(match self.byte()? {
            0x06 => json!(self.text()?),
            0x07 => {
                let n = usize::try_from(self.number()?).ok()?;
                self.take(n)?;
                Value::Null
            }
            0x11 => json!(self.number()? != 0),
            0x13 => json!(self.number()?),
            0x14 => json!(-(self.number()? as f64)),
            0x15 => {
                let n = usize::from(self.byte()?);
                let b = self.take(n)?;
                json!(<[u8; 8]>::try_from(b).map_or(0.0, f64::from_be_bytes))
            }
            k @ (b'H' | b'I') => {
                let n = usize::try_from(u32::from_be_bytes(self.take(4)?.try_into().ok()?)).ok()?;
                Blob(self.take(n)?).container(k == b'I', depth + 1)?
            }
            _ => return None,
        })
    }
}

/// The palette a file's name for it stands for, where the app has it.
fn palette(kind: &str) -> Option<Palette> {
    let kind = kind.strip_prefix("palettekind")?;
    if let Some(n) = kind.strip_prefix("material") {
        return n.parse().ok().filter(|n| usize::from(*n) < MATERIAL_PALETTES.len()).map(Palette::Material);
    }
    Some(match kind {
        "tool" => Palette::Tool,
        "subtool" => Palette::ToolGroup,
        "tooloption" => Palette::ToolSettings,
        "brushsize" => Palette::BrushSize,
        "toolslider" => Palette::ToolSlider,
        "colorcircle" => Palette::ColourWheel,
        "colorslider" => Palette::ColourSlider,
        "colorset" => Palette::ColourSet,
        "colorblend" => Palette::IntermediateColour,
        "colorguide" => Palette::ApproximateColour,
        "colorhistory" => Palette::ColourHistory,
        "layerorder" => Palette::Layer,
        "property" => Palette::LayerProperty,
        "navigator" => Palette::Navigator,
        "subview" => Palette::SubView,
        "memoryinformation" => Palette::Information,
        "history" => Palette::History,
        "quickaccess" => Palette::QuickAccess,
        "action" => Palette::AutoAction,
        "aligndistribute" => Palette::AlignDistribute,
        "layerfind" => Palette::LayerSearch,
        "layercomp" => Palette::LayerComps,
        _ => return None,
    })
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn is(v: &Value, kind: &str) -> bool {
    v.get("@type").and_then(Value::as_str) == Some(kind)
}

/// Child `i` of `dock`'s length along `side` ("width" or "height") in interface units.
fn length(dock: &Value, i: usize, side: &str) -> Option<f64> {
    let place = list(dock, "dockplaces").get(i)?;
    let scale = place.get(if side == "width" { "dockplacebasexscale" } else { "dockplacebaseyscale" });
    let part = |k: &str| scale.and_then(|s| s.get(k)).and_then(Value::as_f64).filter(|v| *v > 0.0);
    let by = part("numerator").unwrap_or(1.0) / part("denominator").unwrap_or(1.0);
    Some(place.get("dockplacebasesize")?.get(side)?.as_f64()? / by)
}

/// A booth with the palettes the app has; none when it has none of them. The material palettes stand
/// behind the strip (see [`palettes`]).
fn booth(b: &Value, height: Option<f64>) -> Option<Value> {
    let shown = b.get("visible").and_then(Value::as_bool).unwrap_or(true);
    let held = list(b, "subviews").iter().enumerate().filter_map(|(i, s)| {
        let p = s.get("@type").and_then(Value::as_str).and_then(palette)?;
        let tab = shown && s.get("tenanttabvisible").and_then(Value::as_bool).unwrap_or(true);
        (!matches!(p, Palette::Material(_))).then_some((i as u64, p.name(), tab))
    });
    let held: Vec<(u64, &str, bool)> = held.collect();
    if held.is_empty() {
        return None;
    }
    let front = b.get("currentindex").and_then(Value::as_u64).unwrap_or(0);
    let tabs: Vec<_> = held.iter().filter(|h| h.2).collect();
    Some(json!({
        "tabs": tabs.iter().map(|h| h.1).collect::<Vec<_>>(),
        "all": held.iter().map(|h| h.1).collect::<Vec<_>>(),
        "front": tabs.iter().position(|h| h.0 == front).unwrap_or(0),
        "height": height,
    }))
}

/// The dock as the kept settings hold a layout: the columns before the canvas's at the left, those
/// after it at the right; the material palettes' as the window's strip.
fn palettes(dock: &Value) -> Option<Value> {
    let columns = list(dock, "subviews");
    let canvas = columns.iter().position(|c| is(c, "PWDock"))?;
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let mut strip = false;
    for (i, c) in columns.iter().enumerate().filter(|(_, c)| is(c, "PWDockContainer")) {
        let side = if i > canvas { &mut right } else { &mut left };
        let folded = c.get("hold").and_then(Value::as_u64) == Some(2);
        let pages = list(c, "subviews");
        let shown = c.get("currentindex").and_then(Value::as_u64).unwrap_or(0) as usize;
        // folded, every page's palettes have their buttons; open, only the shown page's are seen
        let pages: Vec<&Value> = if folded { pages.iter().collect() } else { pages.get(shown).into_iter().collect() };
        let mut booths = Vec::new();
        for page in pages {
            let children = list(page, "subviews");
            for (k, b) in children.iter().enumerate() {
                booths.extend(booth(b, length(page, k, "height").filter(|_| k + 1 < children.len())));
            }
        }
        let width = length(dock, i, "width");
        if !booths.is_empty() {
            side.push(json!({ "width": width, "collapsed": folded, "strip": true, "booths": booths }));
        } else if folded && !strip {
            strip = true;
            side.push(json!({ "width": width, "collapsed": true, "strip": true, "booths": [] }));
        }
    }
    let materials: Vec<&str> = MATERIAL_PALETTES.to_vec();
    let mut home = left.iter_mut().chain(right.iter_mut()).rev().filter_map(|c| c.get_mut("booths")?.as_array_mut());
    home.find(|b| !b.is_empty())?.push(json!({ "tabs": [], "all": materials, "front": 0, "height": null }));
    Some(json!({ "tree": super::docking::TREE, "left": left, "right": right }))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::clip::sqlite::Value as Cell;
    use crate::clip::sqlitewrite::{NewTable, write};

    fn number(out: &mut Vec<u8>, v: u64) {
        let b = v.to_be_bytes();
        let b: Vec<u8> = b.iter().copied().skip_while(|b| *b == 0).collect();
        out.push(b.len() as u8);
        out.extend(b);
    }

    fn text(out: &mut Vec<u8>, t: &str) {
        number(out, t.len() as u64);
        out.extend(t.as_bytes());
    }

    /// `v` as the files hold it (an object's "@type" its type's name).
    fn container(v: &Value) -> Vec<u8> {
        let mut out = vec![1, 1];
        text(&mut out, "typename");
        out.push(0x06);
        let kind = v.get("@type").and_then(Value::as_str).unwrap_or_default();
        text(&mut out, kind);
        let entries: Vec<(Option<&String>, &Value)> = match v {
            Value::Array(a) => a.iter().map(|v| (None, v)).collect(),
            Value::Object(o) => o.iter().filter(|(k, _)| *k != "@type").map(|(k, v)| (Some(k), v)).collect(),
            _ => Vec::new(),
        };
        number(&mut out, entries.len() as u64);
        for (k, v) in entries {
            if let Some(k) = k {
                text(&mut out, k);
            }
            match v {
                Value::Bool(b) => {
                    out.push(0x11);
                    number(&mut out, u64::from(*b));
                }
                Value::Number(n) => {
                    out.push(0x13);
                    number(&mut out, n.as_u64().expect("a whole number"));
                }
                v => {
                    out.push(if v.is_array() { b'H' } else { b'I' });
                    let inner = container(v);
                    out.extend((inner.len() as u32).to_be_bytes());
                    out.extend(inner);
                }
            }
        }
        out
    }

    /// A file of a tablet's: Tool at the left, the canvas, the materials folded away, and at the right
    /// Navigator over Layer and a hidden History, a palette the app lacks between them.
    pub fn file() -> Vec<u8> {
        let scale = json!({ "@type": "rational", "numerator": 17, "denominator": 8 });
        let place = |w: u32, h: u32| {
            json!({ "dockplacebasexscale": scale, "dockplacebaseyscale": scale,
                "dockplacebasesize": { "@type": "size", "width": w, "height": h } })
        };
        let booth = |tabs: &[(&str, bool)], front: u32| {
            let subviews: Vec<Value> = tabs
                .iter()
                .map(|(k, on)| json!({ "@type": format!("palettekind{k}"), "tenanttabvisible": on }))
                .collect();
            json!({ "@type": "PWBooth", "currentindex": front, "visible": true, "subviews": subviews })
        };
        let column = |hold: u32, booths: Vec<Value>, places: Vec<Value>| {
            json!({ "@type": "PWDockContainer", "hold": hold, "currentindex": 0,
                "subviews": [{ "@type": "PWDock", "subviews": booths, "dockplaces": places }] })
        };
        let dock = json!({ "@type": "PWDock",
            "subviews": [
                column(1, vec![booth(&[("tool", true)], 0)], vec![place(1, 1650)]),
                { "@type": "PWDock" },
                column(2, vec![booth(&[("material0", true)], 0)], vec![place(1, 1)]),
                column(1, vec![
                    booth(&[("navigator", true), ("itembank", true), ("subview", true)], 2),
                    booth(&[("layerorder", true), ("history", false)], 0),
                ], vec![place(1, 425), place(1, 850)]),
            ],
            "dockplaces": [place(170, 1), place(1000, 1), place(92, 1), place(425, 1)] });
        let blob = container(&json!({ "dockplacementpalette": { "mainframe": { "dock": dock } } }));
        write(&[
            NewTable::new(
                "workspaceinfomation",
                &[("_PW_ID", "INT"), ("workspaceinfomationname", "TEXT")],
                &[],
                vec![vec![Cell::Int(1), Cell::Text("Mein Büro".into())]],
            ),
            NewTable::new("workspaceplacement", &[("workspaceplacement", "BLOB")], &[], vec![vec![Cell::Blob(blob)]]),
            NewTable::new(
                "workspacepreference",
                &[("workspacegloballengthunit", "INT"), ("workspacetextunit", "INT")],
                &[],
                vec![vec![Cell::Int(2), Cell::Int(6)]],
            ),
        ])
    }

    #[test]
    fn a_workspace_files_columns_booths_and_tabs_are_read_in_interface_units() {
        let s = read(&file()).expect("read");
        assert_eq!((s.name.as_str(), s.units), ("Mein Büro", (2, 6)));
        let p = &s.palettes;
        assert_eq!(p["left"][0]["booths"][0]["tabs"], json!(["Tool"]));
        assert_eq!(p["left"][0]["width"], json!(80.0));
        let right = p["right"].as_array().expect("columns");
        assert_eq!((right.len(), &right[0]["booths"], &right[0]["collapsed"]), (2, &json!([]), &json!(true)));
        let (top, foot) = (&right[1]["booths"][0], &right[1]["booths"][1]);
        assert_eq!((&right[1]["width"], &top["height"], &foot["height"]), (&json!(200.0), &json!(200.0), &Value::Null));
        assert_eq!((&top["tabs"], &top["front"]), (&json!(["Navigator", "Sub View"]), &json!(1)));
        assert_eq!((&foot["tabs"], &foot["all"]), (&json!(["Layer"]), &json!(["Layer", "History"])));
    }

    #[test]
    fn a_broken_workspace_file_is_no_workspace_and_never_a_panic() {
        let whole = file();
        assert!(read(b"SQLite format 3\0").is_none());
        for n in (0..whole.len()).step_by(97) {
            let _ = read(&whole[..n]);
            let mut b = whole.clone();
            b[n] ^= 0xFF;
            let _ = read(&b);
        }
        // a tree without end
        let mut deep = json!({});
        for _ in 0..60 {
            deep = json!({ "a": deep });
        }
        assert!(Blob(&container(&deep)).container(true, 0).is_none());
    }
}
