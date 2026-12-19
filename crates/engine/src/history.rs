//! Undo and redo by snapshots. A snapshot of a document is cheap: pictures share their tiles, so
//! only what a step changed takes new memory. Each step keeps its name, for the history's list.

use std::time::{Duration, Instant};

/// The steps that can be undone and redone, oldest first, each with its name.
#[derive(Clone, Debug)]
pub struct History<T> {
    undo: Vec<(T, String)>,
    redo: Vec<(T, String)>,
    limit: usize,
    /// Steps taken within this long of the one before are one with it, and when that one was taken
    /// (none: the next is a step of its own).
    gap: Duration,
    last: Option<Instant>,
}

impl<T> History<T> {
    /// A history keeping at most `limit` steps (at least one).
    pub fn new(limit: usize) -> History<T> {
        History { undo: Vec::new(), redo: Vec::new(), limit: limit.max(1), gap: Duration::ZERO, last: None }
    }

    /// Keeps at most `limit` steps (at least one) from now on: the oldest that are too many go.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.max(1);
        let extra = self.undo.len().saturating_sub(self.limit);
        self.undo.drain(..extra);
    }

    /// Steps taken within `gap` of the one before are one with it from now on (zero: each its own).
    pub fn set_gap(&mut self, gap: Duration) {
        self.gap = gap;
    }

    /// Drops the `n` oldest steps, never the last one.
    pub fn drop_oldest(&mut self, n: usize) {
        let n = n.min(self.undo.len().saturating_sub(1));
        self.undo.drain(..n);
    }

    /// How many steps are kept at most.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// A step called `name` was taken: `before` is how things were. Whatever could be redone is
    /// gone.
    pub fn record(&mut self, before: T, name: impl Into<String>) {
        self.record_at(before, name, Instant::now());
    }

    /// [`History::record`], the step taken at `now`.
    pub fn record_at(&mut self, before: T, name: impl Into<String>, now: Instant) {
        let soon = self.last.is_some_and(|t| now.saturating_duration_since(t) < self.gap);
        self.last = Some(now);
        if soon && !self.undo.is_empty() {
            self.redo.clear();
            return;
        }
        self.undo.push((before, name.into()));
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Puts `current` back as it was before the last step; false when there is nothing to undo.
    pub fn undo(&mut self, current: &mut T) -> bool {
        self.last = None;
        let Some((before, name)) = self.undo.pop() else { return false };
        self.redo.push((std::mem::replace(current, before), name));
        true
    }

    /// Takes the last undone step again; false when there is nothing to redo.
    pub fn redo(&mut self, current: &mut T) -> bool {
        self.last = None;
        let Some((after, name)) = self.redo.pop() else { return false };
        self.undo.push((std::mem::replace(current, after), name));
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// How many steps are taken (and can be undone).
    pub fn done(&self) -> usize {
        self.undo.len()
    }

    /// The steps' names in the order they were taken: those taken, then those undone (the next
    /// to redo first).
    pub fn names(&self) -> (Vec<&str>, Vec<&str>) {
        let done = self.undo.iter().map(|(_, n)| n.as_str()).collect();
        let undone = self.redo.iter().rev().map(|(_, n)| n.as_str()).collect();
        (done, undone)
    }

    /// Changes every step's snapshot (both ways) with `f`: for what isn't undone (a layer shown
    /// or hidden), which then stays as it is now whichever step is gone to.
    pub fn each_snapshot(&mut self, mut f: impl FnMut(&mut T)) {
        for (s, _) in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            f(s);
        }
    }

    /// Forgets every step.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_taken_soon_after_one_another_are_one_when_asked() {
        let mut h = History::new(9);
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        h.record_at(0, "a", at(0));
        h.record_at(1, "b", at(0));
        assert_eq!(h.done(), 2, "each its own at first");
        h.set_gap(Duration::from_millis(100));
        h.record_at(2, "c", at(90));
        h.record_at(3, "d", at(180));
        assert_eq!(h.names().0, ["a", "b"], "each soon after the one before");
        h.record_at(4, "e", at(280));
        assert_eq!(h.names().0, ["a", "b", "e"]);
        // undone: the next step is its own whenever it comes; one undo takes the joined ones back
        let mut now = 5;
        assert!(h.undo(&mut now) && now == 4);
        assert!(h.undo(&mut now) && now == 1);
        h.record_at(1, "f", at(281));
        assert_eq!(h.names(), (vec!["a", "f"], vec![]));
    }

    #[test]
    fn the_oldest_steps_go_but_never_the_last() {
        let mut h = History::new(9);
        for i in 0..5 {
            h.record(i, format!("step {i}"));
        }
        h.drop_oldest(2);
        assert_eq!(h.names().0, ["step 2", "step 3", "step 4"]);
        h.drop_oldest(9);
        assert_eq!(h.names().0, ["step 4"]);
        h.drop_oldest(1);
        assert_eq!(h.done(), 1);
    }

    #[test]
    fn a_lower_limit_drops_the_oldest_steps() {
        let mut h = History::new(5);
        for i in 0..5 {
            h.record(i, format!("step {i}"));
        }
        h.set_limit(2);
        assert_eq!((h.limit(), h.done()), (2, 2));
        assert_eq!(h.names().0, vec!["step 3", "step 4"]);
        h.set_limit(0);
        assert_eq!((h.limit(), h.done()), (1, 1));
        let mut now = 9;
        assert!(h.undo(&mut now) && !h.undo(&mut now));
        assert_eq!(now, 4);
    }

    #[test]
    fn undo_and_redo_swap_snapshots_and_a_new_step_drops_the_redo() {
        let mut h = History::new(2);
        let mut doc = 0;
        for next in 1..=3 {
            h.record(doc, format!("step {next}"));
            doc = next;
        }
        // only two steps kept
        assert_eq!(h.names(), (vec!["step 2", "step 3"], vec![]));
        assert!(h.undo(&mut doc) && doc == 2);
        assert_eq!(h.names(), (vec!["step 2"], vec!["step 3"]));
        assert!(h.undo(&mut doc) && doc == 1);
        assert!(!h.undo(&mut doc) && doc == 1);
        assert_eq!((h.done(), h.names().1), (0, vec!["step 2", "step 3"]));
        assert!(h.redo(&mut doc) && doc == 2);
        h.record(doc, "other");
        doc = 9;
        assert!(!h.can_redo() && h.can_undo());
        assert!(!h.redo(&mut doc));
        assert_eq!(h.names(), (vec!["step 2", "other"], vec![]));
        h.each_snapshot(|s| *s += 100);
        assert!(h.undo(&mut doc) && doc == 102);
        h.clear();
        assert!(!h.can_undo());
    }
}
