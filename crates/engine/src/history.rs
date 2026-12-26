//! Undo and redo by snapshots. A snapshot of a document is cheap: pictures share their tiles, so
//! only what a step changed takes new memory. Each step keeps its name, for the history's list.

use std::time::{Duration, Instant};

/// A step: the snapshot it goes to, its name, and the bytes the snapshot alone holds, once they are
/// counted (see [`History::weigh`]).
#[derive(Clone, Debug)]
struct Step<T> {
    state: T,
    name: String,
    bytes: Option<u64>,
}

/// The steps that can be undone and redone, oldest first, each with its name.
#[derive(Clone, Debug)]
pub struct History<T> {
    undo: Vec<Step<T>>,
    redo: Vec<Step<T>>,
    limit: usize,
    /// Steps taken within this long of the one before are one with it, and when that one was taken
    /// (none: the next is a step of its own).
    gap: Duration,
    last: Option<Instant>,
    /// Steps recorded so far, those let go since among them (see [`History::join`]).
    made: u64,
}

impl<T> History<T> {
    /// A history keeping at most `limit` steps (at least one).
    pub fn new(limit: usize) -> History<T> {
        History { undo: Vec::new(), redo: Vec::new(), limit: limit.max(1), gap: Duration::ZERO, last: None, made: 0 }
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

    /// The bytes the steps hold beside `current`: each step's snapshot against the one next to it
    /// (towards `current`), as `own` counts what the first of two holds and the second doesn't. Only
    /// the steps next to `current` are counted anew each time.
    pub fn weigh(&mut self, current: &T, own: impl Fn(&T, &T) -> u64) -> u64 {
        let mut total = 0u64;
        for steps in [&mut self.undo, &mut self.redo] {
            let last = steps.len().saturating_sub(1);
            for i in 0..steps.len() {
                let beside = steps.get(i + 1).map_or(current, |s| &s.state);
                let bytes = match steps.get(i) {
                    Some(Step { bytes: Some(b), .. }) if i < last => *b,
                    Some(s) => own(&s.state, beside),
                    None => 0,
                };
                // (what is next to `current` may go on changing)
                if let Some(s) = steps.get_mut(i) {
                    s.bytes = (i < last).then_some(bytes);
                }
                total = total.saturating_add(bytes);
            }
        }
        total
    }

    /// Has every step's bytes counted anew the next time: what the snapshots hold takes less now.
    pub fn recount(&mut self) {
        for s in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            s.bytes = None;
        }
    }

    /// Drops the oldest steps until at least `bytes` of what they alone held (as last weighed) are let
    /// go, never the last one: the bytes let go.
    pub fn let_go(&mut self, bytes: u64) -> u64 {
        let (mut n, mut gone) = (0, 0u64);
        for s in self.undo.iter().take(self.undo.len().saturating_sub(1)) {
            if gone >= bytes {
                break;
            }
            gone = gone.saturating_add(s.bytes.unwrap_or(0));
            n += 1;
        }
        // dropping them lets nothing go: they stay
        if gone > 0 {
            self.undo.drain(..n);
        }
        gone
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
        self.made = self.made.wrapping_add(1);
        self.undo.push(Step { state: before, name: name.into(), bytes: None });
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// How many steps were recorded so far: it only grows (undoing and dropping leave it).
    pub fn made(&self) -> u64 {
        self.made
    }

    /// The steps recorded since [`History::made`] was `since` become one called `name`, from `before`
    /// (how things were then). Nothing may have been undone in between.
    pub fn join(&mut self, before: T, since: u64, name: impl Into<String>) {
        let n = usize::try_from(self.made.wrapping_sub(since)).unwrap_or(usize::MAX).min(self.undo.len());
        self.undo.truncate(self.undo.len() - n);
        self.last = None;
        self.record(before, name);
        self.last = None;
    }

    /// Puts `current` back as it was before the last step; false when there is nothing to undo.
    pub fn undo(&mut self, current: &mut T) -> bool {
        self.last = None;
        let Some(Step { state, name, .. }) = self.undo.pop() else { return false };
        self.redo.push(Step { state: std::mem::replace(current, state), name, bytes: None });
        true
    }

    /// Takes the last undone step again; false when there is nothing to redo.
    pub fn redo(&mut self, current: &mut T) -> bool {
        self.last = None;
        let Some(Step { state, name, .. }) = self.redo.pop() else { return false };
        self.undo.push(Step { state: std::mem::replace(current, state), name, bytes: None });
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
        let done = self.undo.iter().map(|s| s.name.as_str()).collect();
        let undone = self.redo.iter().rev().map(|s| s.name.as_str()).collect();
        (done, undone)
    }

    /// Changes every step's snapshot (both ways) with `f`: for what isn't undone (a layer shown
    /// or hidden), which then stays as it is now whichever step is gone to.
    pub fn each_snapshot(&mut self, mut f: impl FnMut(&mut T)) {
        for s in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            f(&mut s.state);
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
    fn steps_join_into_one() {
        let mut h = History::new(9);
        h.record(0, "a");
        let since = h.made();
        h.record(1, "b");
        h.record(2, "c");
        h.join(1, since, "both");
        assert_eq!(h.names().0, ["a", "both"]);
        let mut now = 3;
        assert!(h.undo(&mut now) && now == 1, "one undo takes both back");
        assert!(h.redo(&mut now) && now == 3);
        // more steps than are kept: one step still, from how things were
        let mut h = History::new(2);
        h.record(0, "a");
        let since = h.made();
        for i in 1..6 {
            h.record(i, "x");
        }
        h.join(1, since, "all");
        assert_eq!(h.names().0, ["all"]);
        let mut now = 6;
        assert!(h.undo(&mut now) && now == 1);
        // none taken: a step of its own, and the one before stays
        let mut h = History::new(9);
        h.set_gap(Duration::from_secs(60));
        h.record(0, "a");
        let since = h.made();
        h.join(1, since, "b");
        assert_eq!(h.names().0, ["a", "b"]);
    }

    #[test]
    fn steps_are_weighed_against_their_neighbours_and_the_oldest_let_go() {
        // a snapshot is the pictures it holds, each a megabyte
        let own = |a: &Vec<u32>, b: &Vec<u32>| a.iter().filter(|p| !b.contains(p)).count() as u64;
        let mut h = History::new(9);
        let mut doc = vec![0, 100];
        for i in 1..=4 {
            h.record(doc.clone(), format!("step {i}"));
            doc = vec![i, 100];
        }
        assert_eq!(h.weigh(&doc, own), 4, "one picture a step; the one they all share is the document's");
        // undone: what was undone is held by the steps to redo
        assert!(h.undo(&mut doc) && h.undo(&mut doc));
        assert_eq!((h.weigh(&doc, own), doc.clone()), (4, vec![2, 100]));
        assert!(h.redo(&mut doc) && h.redo(&mut doc));
        assert_eq!(h.weigh(&doc, own), 4);
        assert_eq!(h.let_go(2), 2);
        assert_eq!(h.names().0, vec!["step 3", "step 4"]);
        assert_eq!(h.weigh(&doc, own), 2);
        assert_eq!(h.let_go(99), 1, "never the last one");
        assert_eq!(h.names().0, vec!["step 4"]);
        // steps holding nothing of their own aren't dropped for nothing
        let mut light = History::new(9);
        light.record(vec![1], "a");
        light.record(vec![1], "b");
        assert_eq!((light.weigh(&vec![1], own), light.let_go(5), light.done()), (0, 0, 2));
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
