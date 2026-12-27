//! Keys for the commands and tools as set in Shortcut Settings: a key with the modifiers held with it,
//! its words, and the commands whose keys were changed. Only those are kept: every other command has the
//! keys the app comes with, a later version's too.
//!
//! A command is kept by a name of its own: the palettes', options' and tools' are their buttons' on the
//! command bar, a menu line's is what it does (`ui::keys`).

use std::collections::BTreeMap;

use serde_json::{Map, Value};

/// The keys with names, as the apps tell them (in capitals) and as they are shown; a letter or a figure is
/// itself, F1 to F24 too.
const NAMED: [(&str, &str); 25] = [
    ("PLUS", "+"),
    ("MINUS", "-"),
    ("SEMICOLON", ";"),
    ("BRACKETLEFT", "["),
    ("BRACKETRIGHT", "]"),
    ("CARET", "^"),
    ("BACKQUOTE", "`"),
    ("AT", "@"),
    ("COMMA", ","),
    ("PERIOD", "."),
    ("SLASH", "/"),
    ("BACKSLASH", "\\"),
    ("QUOTE", "'"),
    ("TAB", "Tab"),
    ("DELETE", "Delete"),
    ("BACKSPACE", "Backspace"),
    ("INSERT", "Insert"),
    ("HOME", "Home"),
    ("END", "End"),
    ("PAGEUP", "PageUp"),
    ("PAGEDOWN", "PageDown"),
    ("ARROWLEFT", "Left"),
    ("ARROWRIGHT", "Right"),
    ("ARROWUP", "Up"),
    ("ARROWDOWN", "Down"),
];
/// The last function key.
const LAST_F: u8 = 24;
/// The longest name of a command read back, bytes (a tool's, group's and sub tool's names in one).
const LONGEST: usize = 1024;

/// Commands kept by another name before, and the name each has now: keys set under the former one go on.
/// A renamed command gets a line here (`ui/tests/kept_names.txt` holds every name ever kept, and its test
/// tells of one that is gone).
pub(crate) const FORMER: &[(&str, &str)] = &[("palette:Tool Slider", "palette:Tool Sliders")];

/// The name command `id` has now, through `former` (a name changed twice: both of its lines).
pub(crate) fn called_now<'a>(id: &'a str, former: &[(&'a str, &'a str)]) -> &'a str {
    let mut id = id;
    // (no more steps than lines: a circle ends too)
    for _ in former {
        let Some((_, now)) = former.iter().find(|(old, _)| *old == id) else { break };
        id = now;
    }
    id
}

/// Every key that can be a shortcut, by its name.
pub fn names() -> impl Iterator<Item = String> {
    let letters = ('A'..='Z').chain('0'..='9').map(String::from);
    let functions = (1..=LAST_F).map(|n| format!("F{n}"));
    letters.chain(functions).chain(NAMED.iter().map(|n| n.0.to_owned()))
}

/// A key and the modifiers held with it (Ctrl stands for Command on a Mac).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Keys {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// Its name, in capitals.
    key: String,
}

impl Keys {
    /// Key `name` (as the apps tell it) with those held; none for a key that can't be a shortcut (Enter,
    /// Esc, Space and the modifiers alone have their own work).
    pub fn new(name: &str, ctrl: bool, shift: bool, alt: bool) -> Option<Keys> {
        let key = name.to_ascii_uppercase();
        let one = key.len() == 1 && key.bytes().all(|b| b.is_ascii_alphanumeric());
        let function = || {
            let n = key.strip_prefix('F')?.parse::<u8>().ok()?;
            ((1..=LAST_F).contains(&n) && key == format!("F{n}")).then_some(())
        };
        let named = NAMED.iter().any(|n| n.0 == key);
        (one || named || function().is_some()).then_some(Keys { ctrl, shift, alt, key })
    }

    /// The key's name.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// As the menus and the settings show it, and as it is kept ("Ctrl+Shift+Z").
    pub fn text(&self) -> String {
        let shown = NAMED.iter().find(|n| n.0 == self.key).map_or(self.key.as_str(), |n| n.1);
        let held = |on: bool, word: &'static str| if on { word } else { "" };
        format!("{}{}{}{shown}", held(self.ctrl, "Ctrl+"), held(self.shift, "Shift+"), held(self.alt, "Alt+"))
    }

    /// [`Keys::text`] read back.
    pub fn parse(text: &str) -> Option<Keys> {
        let mut rest = text;
        let mut held = |word: &str| {
            let after = rest.strip_prefix(word);
            rest = after.unwrap_or(rest);
            after.is_some()
        };
        let (ctrl, shift, alt) = (held("Ctrl+"), held("Shift+"), held("Alt+"));
        let name = NAMED.iter().find(|n| n.1 == rest).map_or(rest, |n| n.0);
        Keys::new(name, ctrl, shift, alt)
    }
}

/// The commands whose keys were changed, by their names, each with all its keys (none: its keys were
/// taken away).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyMap(BTreeMap<String, Vec<Keys>>);

impl KeyMap {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Command `id`'s keys, when they were changed.
    pub fn get(&self, id: &str) -> Option<&[Keys]> {
        self.0.get(id).map(Vec::as_slice)
    }

    /// The changed commands and their keys.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[Keys])> {
        self.0.iter().map(|(id, keys)| (id.as_str(), keys.as_slice()))
    }

    /// Command `id` has `keys` (each once), `made` being the ones the app comes with: those again, and the
    /// command isn't a changed one any more.
    pub fn set(&mut self, id: &str, keys: Vec<Keys>, made: &[Keys]) {
        let mut own: Vec<Keys> = Vec::new();
        for k in keys {
            if !own.contains(&k) {
                own.push(k);
            }
        }
        if own.len() == made.len() && own.iter().all(|k| made.contains(k)) {
            self.0.remove(id);
        } else {
            self.0.insert(id.to_owned(), own);
        }
    }

    /// Every command's name through `now` (a sub tool renamed).
    pub fn renamed(&self, now: impl Fn(&String) -> String) -> KeyMap {
        KeyMap(self.0.iter().map(|(id, keys)| (now(id), keys.clone())).collect())
    }

    /// As kept (none: nothing changed).
    pub fn to_json(&self) -> Option<Value> {
        let texts = |keys: &Vec<Keys>| Value::from(keys.iter().map(Keys::text).collect::<Vec<_>>());
        (!self.is_empty()).then(|| self.0.iter().map(|(id, k)| (id.clone(), texts(k))).collect::<Map<_, _>>().into())
    }

    /// Kept keys read back, those of a command renamed since under its name of now ([`FORMER`]); a command
    /// whose keys can't be read has the app's.
    pub fn from_json(v: &Value) -> KeyMap {
        KeyMap::read(v, FORMER)
    }

    fn read(v: &Value, former: &[(&str, &str)]) -> KeyMap {
        let keys = |v: &Value| -> Option<Vec<Keys>> {
            v.as_array()?.iter().map(|k| k.as_str().and_then(Keys::parse)).collect()
        };
        let all = v.as_object().into_iter().flatten().filter(|(id, _)| id.len() <= LONGEST);
        let read: Vec<_> = all.filter_map(|(id, v)| Some((called_now(id, former), id, keys(v)?))).collect();
        // (kept by both names: the one of now counts, so it goes in last)
        let (own, renamed): (Vec<_>, Vec<_>) = read.into_iter().partition(|(now, id, _)| now == id);
        KeyMap(renamed.into_iter().chain(own).map(|(now, _, keys)| (now.to_owned(), keys)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_key_reads_back_from_its_words() {
        let mut seen = std::collections::BTreeSet::new();
        for name in names() {
            for held in 0..8u8 {
                let k = Keys::new(&name, held & 1 != 0, held & 2 != 0, held & 4 != 0).expect("a key");
                assert_eq!(Keys::parse(&k.text()), Some(k.clone()), "{}", k.text());
                assert!(seen.insert(k.text()), "{} twice", k.text());
            }
        }
        assert_eq!(Keys::new("z", true, true, false).map(|k| k.text()).as_deref(), Some("Ctrl+Shift+Z"));
        assert_eq!(Keys::new("Plus", true, false, false).map(|k| k.text()).as_deref(), Some("Ctrl++"));
        for no in ["Enter", "Escape", "Space", "Shift", "F0", "F25", "F01", "", "é", "ZZ"] {
            assert_eq!(Keys::new(no, true, false, false), None, "{no}");
        }
    }

    #[test]
    fn only_changed_keys_are_kept_and_what_cant_be_read_is_left_out() {
        let k = |t: &str| Keys::parse(t).expect("keys");
        let mut map = KeyMap::default();
        assert_eq!(map.to_json(), None);
        map.set("menu:A", vec![k("F5"), k("F5"), k("Ctrl+N")], &[k("Ctrl+N")]);
        map.set("menu:B", Vec::new(), &[k("Ctrl+B")]);
        map.set("menu:C", vec![k("Ctrl+C")], &[k("Ctrl+C")]);
        assert_eq!(map.get("menu:A"), Some(&[k("F5"), k("Ctrl+N")][..]));
        assert_eq!((map.get("menu:B"), map.get("menu:C")), (Some(&[][..]), None));
        let json = map.to_json().expect("changed");
        assert_eq!(json, json!({ "menu:A": ["F5", "Ctrl+N"], "menu:B": [] }));
        assert_eq!(KeyMap::from_json(&json), map);
        // the app's own keys again, in any order: nothing to keep
        map.set("menu:A", vec![k("Ctrl+N")], &[k("Ctrl+N")]);
        map.set("menu:B", vec![k("Ctrl+B")], &[k("Ctrl+B")]);
        assert!(map.is_empty());
        let odd = json!({ "a": ["Ctrl+Nothing"], "b": 3, "c": ["F1"], "d": [7] });
        assert_eq!(KeyMap::from_json(&odd).iter().map(|e| e.0).collect::<Vec<_>>(), ["c"]);
        assert!(KeyMap::from_json(&json!([1])).is_empty());
        let there = KeyMap::from_json(&json!({ "x": ["F1"] })).renamed(|id| id.replace('x', "y"));
        assert_eq!(there.get("y").map(<[Keys]>::len), Some(1));
    }

    #[test]
    fn keys_kept_by_a_commands_former_name_are_read_under_the_one_of_now() {
        let former = [("menu:A", "menu:B"), ("menu:B", "menu:C"), ("menu:X", "menu:Y"), ("menu:Y", "menu:X")];
        let k = |t: &str| vec![Keys::parse(t).expect("keys")];
        let read = |v: Value| KeyMap::read(&v, &former);
        for old in ["menu:A", "menu:B", "menu:C"] {
            let map = read(json!({ old: ["F5"], "menu:D": ["F6"] }));
            assert_eq!(map.iter().map(|e| e.0).collect::<Vec<_>>(), ["menu:C", "menu:D"], "{old}");
            assert_eq!(map.get("menu:C"), Some(&k("F5")[..]), "{old}");
            // kept again by the name of now alone
            assert_eq!(map.to_json(), Some(json!({ "menu:C": ["F5"], "menu:D": ["F6"] })));
        }
        // both names in one file: the one of now
        let both = read(json!({ "menu:A": ["F5"], "menu:C": ["F7"] }));
        assert_eq!(both.get("menu:C"), Some(&k("F7")[..]));
        // a table gone round in a circle ends
        assert_eq!(read(json!({ "menu:X": ["F5"] })).iter().count(), 1);
    }
}
