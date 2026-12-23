//! The memory in the log: at the first look, when the system begins or stops saying it runs short,
//! and when what the app holds grew or shrank by a half since last told (at most one of those each
//! ten seconds).

use super::runs::size;
use super::tell;
use crate::memory::Memory;

/// The least time between two lines but for the system running short, seconds.
const EVERY: f64 = 10.0;

/// The memory as last told.
#[derive(Debug, Default)]
pub(crate) struct MemoryTold {
    last: Option<(f64, u64, bool)>,
}

impl MemoryTold {
    /// Whether the memory is worth a line at `now` (seconds), counting it as told if so.
    pub(crate) fn due(&mut self, m: &Memory, low: bool, now: f64) -> bool {
        let due = match self.last {
            None => true,
            Some((at, ours, was)) => was != low || (now - at >= EVERY && (m.ours > ours / 2 * 3 || m.ours < ours / 2)),
        };
        if due {
            self.last = Some((now, m.ours, low));
        }
        due
    }
}

/// The memory's line (`undo`: what the undo steps hold, where it could be asked).
pub(crate) fn line(m: &Memory, low: bool, undo: Option<u64>) -> String {
    let undo = undo.map_or(String::new(), |u| format!(", {} of it undo steps", size(u)));
    let low = if low { "; the system says it runs short" } else { "" };
    format!("{} of {} free; the app holds {}{undo}{low}", size(m.available), size(m.total), size(m.ours))
}

/// The system asked for memory back (Android's trim `level`).
#[uniffi::export]
pub fn log_trim(level: i32) {
    let words = match level {
        5 => "running a little short",
        10 => "running low",
        15 => "nearly out, the app in front",
        20 => return,
        40 => "the app in the background",
        60 => "short, the app in the background",
        80 => "nearly out, the app the next to end",
        _ => "another level",
    };
    tell("memory", &format!("the system asks for memory back: {words} ({level})"));
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1 << 20;

    fn m(ours: u64) -> Memory {
        Memory { total: 8192 * MB, available: 1200 * MB, ours: ours * MB }
    }

    #[test]
    fn memory_is_told_first_when_it_runs_short_and_when_ours_moved_a_lot() {
        let mut t = MemoryTold::default();
        assert!(t.due(&m(400), false, 0.0));
        assert!(!t.due(&m(500), false, 20.0));
        assert!(!t.due(&m(700), false, 5.0));
        assert!(t.due(&m(700), false, 20.0));
        assert!(t.due(&m(700), true, 21.0));
        assert!(!t.due(&m(700), true, 60.0));
        assert!(t.due(&m(300), true, 60.0));
        assert_eq!(
            line(&m(930), true, Some(120 * MB)),
            "1.2 GB of 8.0 GB free; the app holds 930 MB, 120 MB of it undo steps; the system says it runs short"
        );
    }
}
