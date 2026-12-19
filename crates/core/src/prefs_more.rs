//! Further preferences, each worked by its row's number on the Preferences dialog's pages: what it
//! holds at first (as measured), its range, how it is typed, kept and read back (leniently: one
//! missing or odd is as at first). What each does is where it works: the size dragged by the keys
//! and the pinch in `touch.rs`, the undo steps in `editor.rs`.

use serde_json::{Map, Value};

/// The checks' numbers: Tools › Brush/line › the size dragged starts from the one in hand, and shows
/// on the canvas; Canvas › Scale › tools and gestures stay in the list's range.
pub const SIZE_FROM_NOW: u8 = 60;
pub const SIZE_RING: u8 = 61;
pub const ZOOM_LIMIT: u8 = 62;
/// The typed numbers' numbers: Performance › this app's share of the memory, the time between undo
/// steps.
pub const MEMORY_SHARE: u8 = 60;
pub const UNDO_GAP: u8 = 61;

/// The memory share's range, percent, and the time between undo steps', milliseconds (GUESSES: the
/// fields' own aren't read).
pub const MEMORY_RANGE: (u32, u32) = (10, 100);
pub const UNDO_GAP_RANGE: (u32, u32) = (0, 10_000);

#[derive(Clone, Debug, PartialEq)]
pub struct More {
    /// The brush size dragged by the keys starts from the size in hand (else from nothing: the
    /// pointer's way from the press is the brush's radius, GUESS).
    pub size_from_now: bool,
    /// A ring of the brush's size shows on the canvas while it is dragged.
    pub size_ring: bool,
    /// Zooming by two fingers stays between the scale list's smallest and largest steps (read: a
    /// pinch stops at the list's smallest).
    pub zoom_limit: bool,
    /// The share of the system's memory this app may take, percent: past it the oldest undo steps go.
    pub memory_share: u32,
    /// Steps made within this many milliseconds of the one before are one undo step with it (0:
    /// each its own).
    pub undo_gap_ms: u32,
}

impl Default for More {
    fn default() -> More {
        More { size_from_now: true, size_ring: true, zoom_limit: true, memory_share: 70, undo_gap_ms: 0 }
    }
}

/// `n` kept in `range`.
fn within(n: f64, range: (u32, u32)) -> u32 {
    n.round().clamp(f64::from(range.0), f64::from(range.1)) as u32
}

impl More {
    /// The settings ticked: each its row's number, the name it is kept by and the setting.
    fn checks(&mut self) -> [(u8, &'static str, &mut bool); 3] {
        [
            (SIZE_FROM_NOW, "sizeFromNow", &mut self.size_from_now),
            (SIZE_RING, "sizeRing", &mut self.size_ring),
            (ZOOM_LIMIT, "zoomLimit", &mut self.zoom_limit),
        ]
    }

    /// The settings typed: each its row's number, the name it is kept by, the setting and its range.
    fn numbers(&mut self) -> [(u8, &'static str, &mut u32, (u32, u32)); 2] {
        [
            (MEMORY_SHARE, "memoryShare", &mut self.memory_share, MEMORY_RANGE),
            (UNDO_GAP, "undoGapMs", &mut self.undo_gap_ms, UNDO_GAP_RANGE),
        ]
    }

    /// Ticks or unticks row `id`; whether it is one of these.
    pub fn toggle(&mut self, id: u8) -> bool {
        match self.checks().into_iter().find(|(n, ..)| *n == id) {
            Some((_, _, on)) => {
                *on = !*on;
                true
            }
            None => false,
        }
    }

    /// What row `id`'s field shows (none: not one of these).
    pub fn number(&self, id: u8) -> Option<String> {
        self.clone().numbers().into_iter().find(|(n, ..)| *n == id).map(|(_, _, v, _)| v.to_string())
    }

    /// `text` typed into row `id`'s field: its number, kept in its range (anything else leaves it);
    /// whether it is one of these.
    pub fn type_in(&mut self, id: u8, text: &str) -> bool {
        let Some((_, _, v, range)) = self.numbers().into_iter().find(|(n, ..)| *n == id) else { return false };
        let typed: String =
            text.trim().chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect();
        if let Ok(n) = typed.replace(',', ".").parse::<f64>()
            && n.is_finite()
        {
            *v = within(n, range);
        }
        true
    }

    /// Put among the kept preferences `m`.
    pub fn keep(&self, m: &mut Map<String, Value>) {
        let mut now = self.clone();
        for (_, name, on) in now.checks() {
            m.insert(name.to_owned(), Value::from(*on));
        }
        for (_, name, v, _) in now.numbers() {
            m.insert(name.to_owned(), Value::from(*v));
        }
    }

    /// Read back from the kept preferences `m`.
    pub fn kept(m: &Map<String, Value>) -> More {
        let mut out = More::default();
        for (_, name, on) in out.checks() {
            if let Some(v) = m.get(name).and_then(Value::as_bool) {
                *on = v;
            }
        }
        for (_, name, v, range) in out.numbers() {
            if let Some(n) = m.get(name).and_then(Value::as_f64).filter(|n| n.is_finite()) {
                *v = within(n, range);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::Prefs;
    use serde_json::json;

    #[test]
    fn each_is_kept_and_an_odd_one_is_as_at_first() {
        let mut p = Prefs::default();
        for id in [SIZE_FROM_NOW, SIZE_RING, ZOOM_LIMIT] {
            assert!(p.more.toggle(id));
        }
        assert!(p.more.type_in(MEMORY_SHARE, "35 %") && p.more.type_in(UNDO_GAP, "250ms"));
        let m = &p.more;
        assert_eq!(
            (m.size_from_now, m.size_ring, m.zoom_limit, m.memory_share, m.undo_gap_ms),
            (false, false, false, 35, 250)
        );
        assert_eq!(Prefs::from_json(&p.to_json()), p);
        let odd =
            json!({ "sizeRing": "no", "zoomLimit": 0, "memoryShare": 4000, "undoGapMs": null, "sizeFromNow": false });
        let read = Prefs::from_json(&odd).more;
        assert_eq!(read, More { size_from_now: false, memory_share: 100, ..More::default() });
        // typed past the range, or not a number
        assert!(p.more.type_in(MEMORY_SHARE, "3") && p.more.memory_share == 10);
        assert!(p.more.type_in(MEMORY_SHARE, "half") && p.more.memory_share == 10);
        assert_eq!(p.more.number(UNDO_GAP).as_deref(), Some("250"));
        assert!(!p.more.toggle(0) && !p.more.type_in(0, "1") && p.more.number(0).is_none());
    }
}
