//! The colour sets and the colour history: the Color Set palette's sets of tiles (one chosen,
//! colours added in front of the chosen tile, replaced or deleted; sets made, copied, deleted,
//! renamed and ordered in the edit dialog) and the Color History palette's recent drawing colours,
//! newest first. Both are kept between launches.

use craftstudiopaint_engine::colour::Rgba;

/// Our own default set: 48 colours, eight to a row.
pub const BASIC: [u32; 48] = [
    0x000000, 0x404040, 0x808080, 0xB0B0B0, 0xD8D8D8, 0xFFFFFF, 0x6B4A2E, 0xC8A27A, //
    0x7A1010, 0xC0392B, 0xE74C3C, 0xF1948A, 0xE67E22, 0xF5B041, 0xF7DC6F, 0xFDEBD0, //
    0x145A32, 0x1E8449, 0x27AE60, 0x82E0AA, 0x0E6655, 0x17A589, 0x48C9B0, 0xA3E4D7, //
    0x1B2631, 0x1A5276, 0x2471A3, 0x5DADE2, 0x154360, 0x2E86C1, 0x85C1E9, 0xD6EAF8, //
    0x4A235A, 0x7D3C98, 0xAF7AC5, 0xD7BDE2, 0x78281F, 0xC2185B, 0xF06292, 0xF8BBD0, //
    0x5D4037, 0x8D6E63, 0xBCAAA4, 0xF5CBA7, 0xFAD7A0, 0xFFE0B2, 0xD4AC0D, 0x7D6608, //
];

/// The default set's name.
pub const BASIC_NAME: &str = "Basic colors";

/// How many colours a set may hold, and how many the history keeps.
pub const MAX_SET: usize = 4096;
pub const MAX_HISTORY: usize = 64;

/// One set of colour tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct ColourSet {
    pub name: String,
    /// `0xRRGGBB` each.
    pub colours: Vec<u32>,
}

impl ColourSet {
    pub fn basic() -> ColourSet {
        ColourSet { name: BASIC_NAME.to_owned(), colours: BASIC.to_vec() }
    }
}

/// The sets, the one shown, its chosen tile, and the history.
#[derive(Clone, Debug, PartialEq)]
pub struct Colours {
    pub sets: Vec<ColourSet>,
    pub current: usize,
    pub chosen: Option<usize>,
    /// Newest first, `0xRRGGBB` each.
    pub history: Vec<u32>,
}

impl Default for Colours {
    fn default() -> Colours {
        Colours { sets: vec![ColourSet::basic()], current: 0, chosen: None, history: Vec::new() }
    }
}

fn hex(c: Rgba) -> u32 {
    c.clamped().rgb_hex()
}

impl Colours {
    /// The set shown.
    pub fn set(&self) -> Option<&ColourSet> {
        self.sets.get(self.current)
    }

    fn set_mut(&mut self) -> Option<&mut ColourSet> {
        self.sets.get_mut(self.current)
    }

    /// Chooses tile `i` of the shown set; its colour, if there is one.
    pub fn choose(&mut self, i: usize) -> Option<u32> {
        let c = self.set().and_then(|s| s.colours.get(i)).copied()?;
        self.chosen = Some(i);
        Some(c)
    }

    /// Adds `colour` in front of the chosen tile (at the end when none is chosen), the new tile
    /// chosen.
    pub fn add(&mut self, colour: Rgba) -> bool {
        let chosen = self.chosen;
        let Some(s) = self.set_mut() else { return false };
        if s.colours.len() >= MAX_SET {
            return false;
        }
        let at = chosen.filter(|i| *i < s.colours.len()).unwrap_or(s.colours.len());
        s.colours.insert(at, hex(colour));
        self.chosen = Some(at);
        true
    }

    /// The chosen tile takes `colour`.
    pub fn replace(&mut self, colour: Rgba) -> bool {
        let Some(i) = self.chosen else { return false };
        let c = hex(colour);
        match self.set_mut().and_then(|s| s.colours.get_mut(i)) {
            Some(t) if *t != c => {
                *t = c;
                true
            }
            _ => false,
        }
    }

    /// Deletes the chosen tile (the next one, else the last, chosen after).
    pub fn delete(&mut self) -> bool {
        let Some(i) = self.chosen else { return false };
        let Some(s) = self.set_mut() else { return false };
        if i >= s.colours.len() {
            return false;
        }
        s.colours.remove(i);
        let n = s.colours.len();
        self.chosen = if n == 0 { None } else { Some(i.min(n - 1)) };
        true
    }

    /// Shows set `i`.
    pub fn show_set(&mut self, i: usize) -> bool {
        if i >= self.sets.len() || i == self.current {
            return false;
        }
        self.current = i;
        self.chosen = None;
        true
    }

    /// A new empty set named `name` after the shown one, shown.
    pub fn new_set(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let at = (self.current + 1).min(self.sets.len());
        self.sets.insert(at, ColourSet { name: name.to_owned(), colours: Vec::new() });
        self.current = at;
        self.chosen = None;
        true
    }

    /// Our default set added again after the shown one.
    pub fn add_basic_set(&mut self) {
        let at = (self.current + 1).min(self.sets.len());
        self.sets.insert(at, ColourSet::basic());
        self.current = at;
        self.chosen = None;
    }

    /// A copy of the shown set after it, named with " copy".
    pub fn duplicate_set(&mut self) -> bool {
        let Some(s) = self.set().cloned() else { return false };
        let at = self.current + 1;
        self.sets.insert(at, ColourSet { name: format!("{} copy", s.name), ..s });
        self.current = at;
        self.chosen = None;
        true
    }

    /// Deletes the shown set; the last one stays.
    pub fn delete_set(&mut self) -> bool {
        if self.sets.len() <= 1 || self.current >= self.sets.len() {
            return false;
        }
        self.sets.remove(self.current);
        self.current = self.current.min(self.sets.len() - 1);
        self.chosen = None;
        true
    }

    /// Renames the shown set.
    pub fn rename_set(&mut self, name: &str) -> bool {
        let name = name.trim();
        match self.set_mut() {
            Some(s) if !name.is_empty() && s.name != name => {
                s.name = name.to_owned();
                true
            }
            _ => false,
        }
    }

    /// Moves the shown set one place up or down the list.
    pub fn move_set(&mut self, up: bool) -> bool {
        let i = self.current;
        let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < self.sets.len()) };
        let Some(j) = j else { return false };
        self.sets.swap(i, j);
        self.current = j;
        true
    }

    /// `colour` drawn with: first in the history (moved there when it was already in it).
    pub fn record(&mut self, colour: Rgba) -> bool {
        let c = hex(colour);
        if self.history.first() == Some(&c) {
            return false;
        }
        self.history.retain(|h| *h != c);
        self.history.insert(0, c);
        self.history.truncate(MAX_HISTORY);
        true
    }

    /// Forgets the history.
    pub fn clear_history(&mut self) -> bool {
        let had = !self.history.is_empty();
        self.history.clear();
        had
    }

    /// The history saved as a new set named `name`, shown.
    pub fn history_to_set(&mut self, name: &str) -> bool {
        let colours = self.history.clone();
        if !self.new_set(name) {
            return false;
        }
        if let Some(s) = self.set_mut() {
            s.colours = colours;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_go_in_front_of_the_chosen_tile_and_are_replaced_and_deleted() {
        let mut c = Colours::default();
        assert_eq!(c.set().map(|s| (s.name.as_str(), s.colours.len())), Some((BASIC_NAME, 48)));
        // none chosen: at the end
        assert!(c.add(Rgba::new(1.0, 0.0, 0.0, 1.0)));
        assert_eq!(c.set().map(|s| s.colours[48]), Some(0xFF0000));
        assert_eq!(c.choose(2), Some(0x808080));
        assert!(c.add(Rgba::new(0.0, 0.0, 1.0, 1.0)));
        assert_eq!(c.chosen, Some(2));
        assert_eq!(c.set().map(|s| (s.colours[2], s.colours[3])), Some((0x0000FF, 0x808080)));
        assert!(c.replace(Rgba::WHITE) && !c.replace(Rgba::WHITE));
        assert!(c.delete());
        assert_eq!((c.set().map(|s| s.colours.len()), c.chosen), (Some(49), Some(2)));
    }

    #[test]
    fn sets_are_made_copied_renamed_ordered_and_deleted_but_one_stays() {
        let mut c = Colours::default();
        assert!(!c.new_set("  "));
        assert!(c.new_set("Skin"));
        assert_eq!((c.current, c.set().map(|s| s.colours.len())), (1, Some(0)));
        assert!(c.duplicate_set());
        assert_eq!(c.set().map(|s| s.name.as_str()), Some("Skin copy"));
        assert!(c.rename_set("Hair"));
        assert!(c.move_set(true) && c.current == 1);
        assert!(c.delete_set() && c.delete_set());
        assert!(!c.delete_set());
        assert_eq!(c.sets.len(), 1);
    }

    #[test]
    fn the_history_keeps_recent_colours_newest_first() {
        let mut c = Colours::default();
        assert!(c.record(Rgba::BLACK));
        assert!(!c.record(Rgba::BLACK));
        assert!(c.record(Rgba::WHITE));
        assert!(c.record(Rgba::BLACK));
        assert_eq!(c.history, vec![0x000000, 0xFFFFFF]);
        for i in 0..100 {
            c.record(Rgba::new(i as f32 / 255.0, 0.0, 0.0, 1.0));
        }
        assert_eq!(c.history.len(), MAX_HISTORY);
        assert!(c.history_to_set("Recent"));
        assert_eq!(c.set().map(|s| s.colours.len()), Some(MAX_HISTORY));
        assert!(c.clear_history() && c.history.is_empty());
    }
}
