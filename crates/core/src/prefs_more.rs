//! Further preferences, each worked by its row's number on the Preferences dialog's pages: what it
//! holds at first (as measured), its range, how it is typed, kept and read back (leniently: one
//! missing or odd is as at first). What each does is where it works: the size dragged by the keys
//! and the pinch in `touch.rs`, the undo steps in `editor.rs`, the shape a held stroke becomes in
//! `editor/hold_shape.rs`, the recovery data in `recovery.rs`, a work's pages in `ui/story.rs`.

use serde_json::{Map, Value};

/// The checks' numbers: Tools › Brush/line › the size dragged starts from the one in hand, and shows
/// on the canvas; Canvas › Scale › tools and gestures stay in the list's range.
pub const SIZE_FROM_NOW: u8 = 60;
pub const SIZE_RING: u8 = 61;
pub const ZOOM_LIMIT: u8 = 62;
/// More checks' numbers: Tools › Brush/line › the made-up ends of strokes without a pressure, the
/// straight line shown while its key is held; Shape assist › a stroke held still becoming a figure;
/// File › Auto recovery, after each step too; Page management › saving a page left for another, pages
/// opened in tabs of their own.
pub const TAPER_ENDS: u8 = 63;
pub const LINE_PREVIEW: u8 = 64;
pub const HOLD_SHAPE: u8 = 65;
pub const RECOVERY: u8 = 66;
pub const RECOVERY_EACH: u8 = 67;
pub const SAVE_PAGE_LEFT: u8 = 68;
pub const PAGE_TABS: u8 = 69;
/// The typed numbers' numbers: Performance › this app's share of the memory, the time between undo
/// steps.
pub const MEMORY_SHARE: u8 = 60;
pub const UNDO_GAP: u8 = 61;
/// How long a stroke is held still before it becomes a figure, the minutes between recovery data.
pub const SHAPE_TIME: u8 = 62;
pub const RECOVERY_MINUTES: u8 = 63;
/// The lists' number: Tools › Options › Handle size.
pub const HANDLE_SIZE: u8 = 60;

/// The memory share's range, percent, and the time between undo steps', milliseconds (GUESSES: the
/// fields' own aren't read).
pub const MEMORY_RANGE: (u32, u32) = (10, 100);
pub const UNDO_GAP_RANGE: (u32, u32) = (0, 10_000);
/// The held stroke's time's range, milliseconds (typed in seconds), and the minutes between recovery
/// data (GUESSES too).
pub const SHAPE_TIME_RANGE: (u32, u32) = (200, 5000);
/// The minutes between two keepings to begin with (ours; the reference's 15 is long: what is kept is a
/// copy that costs little to take, written on a thread of its own).
pub const RECOVERY_MINUTES_FIRST: u32 = 2;
pub const RECOVERY_RANGE: (u32, u32) = (1, 120);
/// The handles' sizes as listed (read), and how large each is drawn and taken beside the middle one,
/// which is measured (GUESSES).
pub const HANDLE_SIZES: [(&str, f32); 3] = [("Small", 0.75), ("Medium", 1.0), ("Large", 1.5)];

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
    /// Which of [`HANDLE_SIZES`] the handles of boxes, lines and rulers are.
    pub handle_size: u8,
    /// Strokes of a finger or a mouse, which have no pressure, start and end as if pressed lightly.
    pub taper_ends: bool,
    /// The straight line laid while its key is held shows as it is dragged out.
    pub line_preview: bool,
    /// A stroke held still at its end this many milliseconds becomes the figure it looks like.
    pub hold_shape: bool,
    pub shape_ms: u32,
    /// What isn't saved is kept every so many minutes, after each step too, to be opened again after
    /// the app stopped without closing it.
    pub recovery: bool,
    pub recovery_minutes: u32,
    pub recovery_each: bool,
    /// A work's page is saved when it is left for another; pages open in tabs of their own.
    pub save_page_left: bool,
    pub page_tabs: bool,
}

impl Default for More {
    fn default() -> More {
        More {
            size_from_now: true,
            size_ring: true,
            zoom_limit: true,
            memory_share: 70,
            undo_gap_ms: 0,
            handle_size: 1,
            taper_ends: false,
            line_preview: true,
            hold_shape: true,
            shape_ms: 700,
            recovery: true,
            recovery_minutes: RECOVERY_MINUTES_FIRST,
            recovery_each: false,
            save_page_left: false,
            page_tabs: true,
        }
    }
}

/// `n` kept in `range`.
fn within(n: f64, range: (u32, u32)) -> u32 {
    n.round().clamp(f64::from(range.0), f64::from(range.1)) as u32
}

impl More {
    /// The settings ticked: each its row's number, the name it is kept by and the setting.
    fn checks(&mut self) -> [(u8, &'static str, &mut bool); 10] {
        [
            (SIZE_FROM_NOW, "sizeFromNow", &mut self.size_from_now),
            (SIZE_RING, "sizeRing", &mut self.size_ring),
            (ZOOM_LIMIT, "zoomLimit", &mut self.zoom_limit),
            (TAPER_ENDS, "taperEnds", &mut self.taper_ends),
            (LINE_PREVIEW, "linePreview", &mut self.line_preview),
            (HOLD_SHAPE, "holdShape", &mut self.hold_shape),
            (RECOVERY, "recovery", &mut self.recovery),
            (RECOVERY_EACH, "recoveryEach", &mut self.recovery_each),
            (SAVE_PAGE_LEFT, "savePageLeft", &mut self.save_page_left),
            (PAGE_TABS, "pageTabs", &mut self.page_tabs),
        ]
    }

    /// The settings typed: each its row's number, the name it is kept by, the setting and its range.
    fn numbers(&mut self) -> [(u8, &'static str, &mut u32, (u32, u32)); 4] {
        [
            (MEMORY_SHARE, "memoryShare", &mut self.memory_share, MEMORY_RANGE),
            (UNDO_GAP, "undoGapMs", &mut self.undo_gap_ms, UNDO_GAP_RANGE),
            (SHAPE_TIME, "shapeMs", &mut self.shape_ms, SHAPE_TIME_RANGE),
            (RECOVERY_MINUTES, "recoveryMinutes", &mut self.recovery_minutes, RECOVERY_RANGE),
        ]
    }

    /// How large the handles are drawn and taken, beside the middle size.
    pub fn handle_scale(&self) -> f32 {
        HANDLE_SIZES.get(usize::from(self.handle_size)).map_or(1.0, |s| s.1)
    }

    /// List `id`'s items and the one chosen (none: not one of these).
    pub fn choices(&self, id: u8) -> Option<(Vec<String>, Option<usize>)> {
        let names = HANDLE_SIZES.iter().map(|s| s.0.to_owned()).collect();
        (id == HANDLE_SIZE).then_some((names, Some(usize::from(self.handle_size))))
    }

    /// Item `i` of list `id` chosen; whether it is one of these.
    pub fn choose(&mut self, id: u8, i: usize) -> bool {
        if id == HANDLE_SIZE && i < HANDLE_SIZES.len() {
            self.handle_size = i as u8;
        }
        id == HANDLE_SIZE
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
        if id == SHAPE_TIME {
            return Some(format!("{:.2}", f64::from(self.shape_ms) / 1000.0));
        }
        self.clone().numbers().into_iter().find(|(n, ..)| *n == id).map(|(_, _, v, _)| v.to_string())
    }

    /// `text` typed into row `id`'s field: its number, kept in its range (anything else leaves it);
    /// whether it is one of these.
    pub fn type_in(&mut self, id: u8, text: &str) -> bool {
        let Some((_, _, v, range)) = self.numbers().into_iter().find(|(n, ..)| *n == id) else { return false };
        let typed: String = crate::numbers::plain(text)
            .chars()
            .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
            .collect();
        if let Some(n) = crate::numbers::number(&typed) {
            // (seconds typed, milliseconds kept)
            *v = within(if id == SHAPE_TIME { n * 1000.0 } else { n }, range);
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
        m.insert("handleSize".to_owned(), Value::from(self.handle_size));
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
        if let Some(n) = m.get("handleSize").and_then(Value::as_u64).filter(|n| *n < HANDLE_SIZES.len() as u64) {
            out.handle_size = n as u8;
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
        let first = p.more.clone();
        for id in [TAPER_ENDS, LINE_PREVIEW, HOLD_SHAPE, RECOVERY, RECOVERY_EACH, SAVE_PAGE_LEFT, PAGE_TABS] {
            let before = p.more.clone();
            assert!(p.more.toggle(id) && p.more != before, "{id}");
        }
        assert!(p.more.type_in(SHAPE_TIME, "1.25") && p.more.shape_ms == 1250);
        assert_eq!(p.more.number(SHAPE_TIME).as_deref(), Some("1.25"));
        assert!(p.more.type_in(RECOVERY_MINUTES, "0") && p.more.recovery_minutes == 1);
        assert!(p.more.choose(HANDLE_SIZE, 2) && p.more.choose(HANDLE_SIZE, 9) && p.more.handle_scale() == 1.5);
        assert_eq!(Prefs::from_json(&p.to_json()), p);
        p.more = first;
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
