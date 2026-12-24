//! The auto action sets as kept with the settings and as files: our own (`.craftaction`, plain JSON), and
//! the sets other apps' users pass round (`.laf`), of which the commands we know the meaning of are taken.

use serde_json::{Map, Value, json};

use super::{AutoAction, AutoSet, Autos, BLEND, CHOOSE, LAYER_COLOUR, MOVE, Step};

/// Our own set file's extension.
pub(crate) const EXTENSION: &str = "craftaction";
/// The most a set file may be, bytes (ours).
pub(crate) const MAX_FILE: usize = 4 * 1024 * 1024;
/// The mark of our own set files and their form's number.
const MARK: &str = "craftActions";
const FORM: u32 = 1;

/// A name as it is kept: one line, no spaces round it.
pub(super) fn tidy(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_owned()
}

impl Step {
    fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("do".into(), json!(self.key));
        if !self.on {
            m.insert("on".into(), json!(false));
        }
        if self.ask {
            m.insert("ask".into(), json!(true));
        }
        if self.dialog {
            m.insert("dialog".into(), json!(true));
        }
        if !self.with.is_null() {
            m.insert("with".into(), self.with.clone());
        }
        Value::Object(m)
    }

    /// A kept command (none without its key); one this app doesn't know stays, and can't be played.
    fn from_json(v: &Value) -> Option<Step> {
        let flag = |k: &str, or: bool| v.get(k).and_then(Value::as_bool).unwrap_or(or);
        let key = v.get("do")?.as_str().filter(|k| !k.is_empty())?;
        Some(Step {
            key: key.to_owned(),
            on: flag("on", true),
            ask: flag("ask", false),
            dialog: flag("dialog", false),
            open: false,
            with: v.get("with").cloned().unwrap_or(Value::Null),
        })
    }
}

impl AutoSet {
    pub(super) fn to_json(&self) -> Value {
        let actions = self.actions.iter().map(|a| {
            json!({ "name": a.name, "open": a.open, "commands": a.steps.iter().map(Step::to_json).collect::<Vec<_>>() })
        });
        json!({ "name": self.name, "actions": actions.collect::<Vec<_>>() })
    }

    pub(super) fn from_json(v: &Value) -> Option<AutoSet> {
        let text = |v: &Value| v.get("name").and_then(Value::as_str).map(tidy).filter(|n| !n.is_empty());
        let actions = v.get("actions")?.as_array()?.iter().map(|a| AutoAction {
            name: text(a).unwrap_or_else(|| "Auto action".to_owned()),
            open: a.get("open").and_then(Value::as_bool).unwrap_or(false),
            steps: a
                .get("commands")
                .and_then(Value::as_array)
                .map(|s| s.iter().filter_map(Step::from_json).collect())
                .unwrap_or_default(),
        });
        Some(AutoSet { name: text(v).unwrap_or_else(|| "Auto action set".to_owned()), actions: actions.collect() })
    }

    /// The set as our own file.
    pub(crate) fn to_file(&self) -> Vec<u8> {
        let mut v = self.to_json();
        if let Some(m) = v.as_object_mut() {
            m.insert(MARK.into(), json!(FORM));
        }
        serde_json::to_vec_pretty(&v).unwrap_or_default()
    }
}

impl Autos {
    pub(super) fn to_json(&self) -> Value {
        json!({
            "sets": self.sets.iter().map(AutoSet::to_json).collect::<Vec<_>>(),
            "current": self.current,
            "buttons": self.buttons,
            "settingBar": self.setting_bar,
            "commandBar": self.command_bar,
        })
    }

    /// Takes what can be read of `v`; the rest stays as it is.
    pub(super) fn apply_json(&mut self, v: &Value) {
        if let Some(sets) = v.get("sets").and_then(Value::as_array) {
            let sets: Vec<AutoSet> = sets.iter().filter_map(AutoSet::from_json).collect();
            if !sets.is_empty() {
                self.sets = sets;
            }
        }
        let at = v.get("current").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok());
        self.current = at.unwrap_or(self.current).min(self.sets.len().saturating_sub(1));
        for (key, flag) in [
            ("buttons", &mut self.buttons),
            ("settingBar", &mut self.setting_bar),
            ("commandBar", &mut self.command_bar),
        ] {
            if let Some(b) = v.get(key).and_then(Value::as_bool) {
                *flag = b;
            }
        }
        self.chosen.clear();
    }
}

/// Whether file `name` is an auto action set by its extension.
pub(crate) fn is_set_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(&format!(".{EXTENSION}")) || lower.ends_with(".laf")
}

/// The set in file `name`, and the commands in it this app doesn't have (left out); why not when it can't
/// be read.
pub(crate) fn read(name: &str, bytes: &[u8]) -> Result<(AutoSet, usize), String> {
    if bytes.len() > MAX_FILE {
        return Err(format!("{name} is larger than an auto action set can be."));
    }
    let ours = serde_json::from_slice::<Value>(bytes).ok().filter(|v| v.get(MARK).is_some());
    let set = match ours {
        Some(v) => AutoSet::from_json(&v).map(|s| (s, 0)),
        None => super::super::spws::tree(bytes).and_then(|v| laf(&v)),
    };
    set.ok_or_else(|| format!("{name} isn't an auto action set that can be read."))
}

/// The set of a `.laf` file's tree.
fn laf(v: &Value) -> Option<(AutoSet, usize)> {
    if v.get("@type")?.as_str()? != "typeActionSet" {
        return None;
    }
    let mut left = 0;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(tidy).filter(|n| !n.is_empty());
    let mut actions = Vec::new();
    for a in v.get("actionArray")?.as_array()? {
        let mut steps = Vec::new();
        for item in a.get("actionItemArray").and_then(Value::as_array).into_iter().flatten() {
            let kind = item.get("actionItemKind").and_then(Value::as_str).unwrap_or("");
            let flag = |k: &str, or: bool| item.get(k).and_then(Value::as_bool).unwrap_or(or);
            let known = laf_steps(kind, item.get("actionItemParameter").unwrap_or(&Value::Null));
            left += usize::from(known.is_empty());
            steps.extend(known.into_iter().map(|s| Step {
                on: flag("actionItemEnable", true),
                ask: s.dialog && flag("actionItemShowSettings", false),
                ..s
            }));
        }
        actions.push(AutoAction {
            name: text(a, "actionName").unwrap_or_else(|| "Auto action".to_owned()),
            open: false,
            steps,
        });
    }
    Some((AutoSet { name: text(v, "actionSetName").unwrap_or_else(|| "Auto action set".to_owned()), actions }, left))
}

/// What a `.laf` file's command `kind` with its parameters `p` is here; nothing when we don't know it.
fn laf_steps(kind: &str, p: &Value) -> Vec<Step> {
    let flag = |k: &str| p.get(k).and_then(Value::as_bool);
    let num = |k: &str| p.get(k).and_then(Value::as_f64);
    // a length: pixels (0) or millimetres (2)
    let length = |k: &str| -> Option<(f64, &'static str)> {
        let v = p.get(k)?;
        let unit = match v.get("unit").and_then(Value::as_i64).unwrap_or(0) {
            0 => "px",
            2 => "mm",
            _ => return None,
        };
        Some((v.get("value")?.as_f64()?, unit))
    };
    let plain = |key: &str| vec![Step::new(key, Value::Null)];
    let toggle = |key: &str, k: &str| vec![Step::new(key, flag(k).map_or(Value::Null, |on| json!({ "on": on })))];
    let boxed = |key: &str, with: Value| vec![Step { dialog: true, ..Step::new(key, with) }];
    let named = |k: &str| p.get(k).and_then(Value::as_str).filter(|n| !n.is_empty());
    let blend = || num("compositemode").map(|c| Step::new(BLEND, json!({ "blend": c as i64 })));
    match kind {
        "layeractionrasternew" => plain("newRasterLayer"),
        "layeractionrasterdetailnew" => {
            let mut v = plain("newRasterLayer");
            v.extend(blend());
            v.extend(named("layername").map(|n| Step::new("layerName", json!({ "name": n }))));
            v
        }
        "layeractionsetuselayercolor" => toggle(LAYER_COLOUR, "use"),
        "layeractionchangedraftlayer" => toggle("draftLayer", "draftlayer"),
        "layeractionchangebelowclip" => toggle("clipBelow", "belowclip"),
        "layeractionfoldernewandinsert" if flag("duplicate") != Some(true) => plain("groupLayer"),
        "layeractionselectlowerlayer" => plain("layerBelow"),
        "layeractionselectupperlayer" => plain("layerAbove"),
        "layeractionsetcurrentlayer" => {
            named("layername").map(|n| Step::new(CHOOSE, json!({ "name": n }))).into_iter().collect()
        }
        "layeractiondelete" => plain("deleteLayer"),
        "layeractioncopy" => plain("duplicateLayer"),
        "layeractionmergelowerlayer" => plain("mergeDown"),
        "layeractionsetcompositemode" => blend().into_iter().collect(),
        "layeractionchangename" => named("layername")
            .map(|n| Step { dialog: true, ..Step::new("layerName", json!({ "name": n })) })
            .into_iter()
            .collect(),
        "editactioncut" => plain("cut"),
        "editactionpaste" => plain("paste"),
        "editactionpaint" => plain("fill"),
        "selectactiondeselect" => plain("deselect"),
        // GUESS: the border's place counted as the dialog lists them, and a corner's kind 1 round, as the
        // reducing's is
        "editactionbordering" => match length("borderingsize") {
            Some((v, "px")) => boxed(
                "outlineSelection",
                json!({
                    "width": v, "place": num("borderingtype").unwrap_or(1.0) as i64,
                    "round": num("borderexpandtype") == Some(1.0), "edge": flag("isdrawcanvasedge").unwrap_or(true),
                }),
            ),
            _ => Vec::new(),
        },
        "selectactionexpand" => length("sizelength").map_or_else(Vec::new, |(v, unit)| {
            let round = num("expandtype") == Some(1.0);
            boxed("expandSelection", json!({ "width": v, "unit": unit, "round": round }))
        }),
        "selectactionreduce" => length("sizelength").map_or_else(Vec::new, |(v, unit)| {
            let round = num("reducetype") == Some(1.0);
            let edge = flag("reduceatpageedge").unwrap_or(false);
            boxed("shrinkSelection", json!({ "width": v, "unit": unit, "round": round, "edge": edge }))
        }),
        "adjustmentactionhsv" => {
            let n = |k: &str| num(k).unwrap_or(0.0);
            boxed("hueSaturation", json!({ "values": [n("hue"), n("saturation"), n("value")] }))
        }
        // (one that moves what is selected alone isn't ours)
        "toolactionmovelayer" if flag("inselectarea") != Some(true) => {
            match (length("movelayerx"), length("movelayery")) {
                (Some((x, a)), Some((y, b))) if a == b => {
                    vec![Step::new(MOVE, json!({ "x": x, "y": y, "unit": a }))]
                }
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A `.laf` file's bytes made of a tree: objects by their "@type", as [`super::super::super::spws`]
    /// reads them.
    pub(crate) fn blob(v: &Value) -> Vec<u8> {
        fn number(out: &mut Vec<u8>, n: u64) {
            let b = n.to_be_bytes();
            let from = b.iter().position(|x| *x != 0).unwrap_or(7);
            out.push((8 - from) as u8);
            out.extend(&b[from..]);
        }
        fn text(out: &mut Vec<u8>, s: &str) {
            number(out, s.len() as u64);
            out.extend(s.as_bytes());
        }
        fn put(out: &mut Vec<u8>, v: &Value) {
            match v {
                Value::String(s) => {
                    out.push(0x06);
                    text(out, s);
                }
                Value::Bool(b) => {
                    out.push(0x11);
                    number(out, u64::from(*b));
                }
                Value::Number(n) => match n.as_u64() {
                    Some(n) => {
                        out.push(0x13);
                        number(out, n);
                    }
                    None => {
                        out.extend([0x15, 8]);
                        out.extend(n.as_f64().unwrap_or(0.0).to_be_bytes());
                    }
                },
                Value::Array(_) | Value::Object(_) => {
                    let inner = blob(v);
                    out.push(if v.is_array() { b'H' } else { b'I' });
                    out.extend((inner.len() as u32).to_be_bytes());
                    out.extend(inner);
                }
                Value::Null => {}
            }
        }
        let mut out = Vec::new();
        number(&mut out, 1);
        text(&mut out, "typename");
        out.push(0x06);
        match v {
            Value::Array(a) => {
                text(&mut out, "typeArray");
                number(&mut out, a.len() as u64);
                a.iter().for_each(|x| put(&mut out, x));
            }
            Value::Object(m) => {
                text(&mut out, m.get("@type").and_then(Value::as_str).unwrap_or("type"));
                number(&mut out, m.iter().filter(|(k, _)| *k != "@type").count() as u64);
                for (k, x) in m.iter().filter(|(k, _)| *k != "@type") {
                    text(&mut out, k);
                    put(&mut out, x);
                }
            }
            _ => {}
        }
        out
    }

    fn command(kind: &str, p: Value) -> Value {
        json!({ "@type": "typeActionItem", "actionItemKind": kind, "actionItemEnable": true,
                "actionItemShowSettings": true, "actionItemParameter": p })
    }

    #[test]
    fn another_apps_set_gives_the_commands_we_know() {
        let mm = |v: f64| json!({ "value": v, "unit": 2 });
        let items = json!([
            command("layeractioncopy", json!({})),
            command("layeractionsetcompositemode", json!({ "compositemode": 2 })),
            command("layeractionchangebelowclip", json!({ "belowclip": true })),
            command("selectactionexpand", json!({ "sizelength": mm(1.5), "expandtype": 1 })),
            command("toolactionmovelayer", json!({ "movelayerx": mm(2.5), "movelayery": mm(0.5) })),
            command("layeractionneverheardof", json!({ "x": 1 })),
        ]);
        let file = blob(&json!({
            "@type": "typeActionSet", "actionSetName": "Rims",
            "actionArray": [{ "@type": "typeAction", "actionName": "Rim", "actionItemArray": items }],
        }));
        let (set, left) = read("Rims.laf", &file).expect("a set");
        assert_eq!((set.name.as_str(), left, set.actions.len()), ("Rims", 1, 1));
        let steps = &set.actions[0].steps;
        assert_eq!(
            steps.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(),
            ["duplicateLayer", BLEND, "clipBelow", "expandSelection", MOVE]
        );
        assert_eq!(steps[1].with, json!({ "blend": 2 }));
        assert_eq!(steps[2].with, json!({ "on": true }));
        assert_eq!(steps[3].with, json!({ "width": 1.5, "unit": "mm", "round": true }));
        assert!(steps[3].ask && !steps[0].ask, "the settings box where there is one");
        assert_eq!(steps[4].with, json!({ "x": 2.5, "y": 0.5, "unit": "mm" }));
        // a broken one is told, never a panic
        for n in 0..file.len() {
            let _ = read("Rims.laf", &file[..n]);
        }
        assert!(read("Rims.laf", &file[..40]).is_err_and(|why| why.contains("Rims.laf")));
        assert!(read("x.craftaction", b"{}").is_err());
    }

    #[test]
    fn a_set_comes_back_from_its_own_file() {
        let mut set = super::super::stock_sets().remove(0);
        set.actions[0].steps[0].on = false;
        set.actions[0].steps[1].ask = true;
        let (back, left) = read("a.craftaction", &set.to_file()).expect("our own");
        assert_eq!((back, left), (set, 0));
    }

    #[test]
    fn the_kept_sets_are_read_as_far_as_they_go() {
        let mut a = Autos::default();
        a.sets[0].name = "Mine".into();
        a.sets.push(AutoSet { name: "Two".into(), actions: Vec::new() });
        (a.current, a.buttons, a.setting_bar) = (1, true, false);
        let mut back = Autos::default();
        back.apply_json(&a.to_json());
        assert_eq!((&back.sets, back.current, back.buttons, back.setting_bar), (&a.sets, 1, true, false));
        // what can't be read is left out, or stays as it was
        let mut b = Autos::default();
        b.apply_json(&json!({ "sets": [7, { "name": "Ok", "actions": [{ "commands": [{}, { "do": "fill" }, 3] }] }],
                              "current": 99, "buttons": "yes" }));
        assert_eq!((b.sets.len(), b.current, b.buttons), (1, 0, false));
        assert_eq!(b.sets[0].actions[0].steps, [Step::new("fill", Value::Null)]);
        b.apply_json(&json!({ "sets": [] }));
        b.apply_json(&Value::Null);
        assert_eq!(b.sets.len(), 1);
    }
}
