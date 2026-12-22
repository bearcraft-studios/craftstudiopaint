//! How long compositing took, for the log's slow frames: [`super::Composite::update`] keeps its own
//! time and the tiles it worked out again, and each correction layer's and layer effect's time with
//! the layer it was on, until asked ([`super::Composite::take_times`]). Only times and layers'
//! names are kept, never pixels. Compositing with nobody watching (an export's) keeps nothing.

use std::time::{Duration, Instant};

use crate::document::{Layer, LayerId};

/// What a layer's tone is called in the times (as the interface names it).
pub const TONE: &str = "Tone";
/// What a layer's border effect is called.
pub const BORDER: &str = "Border effect";
/// What a layer's expression colour is called.
pub const EXPRESSION: &str = "Expression color";
/// What a layer's layer colour is called.
pub const LAYER_COLOUR: &str = "Layer color";

/// The most filters and effects kept between two asks: past it the quickest go.
pub const TIMES_MOST: usize = 64;
/// The longest layer name kept, characters.
pub const NAME_MOST: usize = 40;

/// A filter (a correction layer, named by its correction) or a layer's effect worked out: on which
/// layer, how long it took in all and over how many tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectTime {
    pub what: &'static str,
    pub layer: LayerId,
    /// The layer's name, cut to [`NAME_MOST`].
    pub name: String,
    pub took: Duration,
    pub tiles: u32,
}

/// What compositing took since it was last asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ComposeTimes {
    /// Looking the tiles over and working the changed ones out, in all.
    pub took: Duration,
    /// The tiles worked out again.
    pub tiles: usize,
    /// The filters and effects worked out (at most [`TIMES_MOST`], the slowest).
    pub effects: Vec<EffectTime>,
}

impl ComposeTimes {
    /// Takes in an update's time, its tiles and its filters and effects (the same one on the same
    /// layer added up); past [`TIMES_MOST`] the quickest go.
    pub(crate) fn add(&mut self, took: Duration, tiles: usize, effects: Vec<EffectTime>) {
        self.took += took;
        self.tiles += tiles;
        for e in effects {
            add_to(&mut self.effects, e.what, e.layer, &e.name, e.took, e.tiles);
        }
        while self.effects.len() > TIMES_MOST {
            let quickest = self.effects.iter().enumerate().min_by_key(|(_, t)| t.took).map(|(i, _)| i);
            match quickest {
                Some(i) => {
                    self.effects.swap_remove(i);
                }
                None => break,
            }
        }
    }
}

fn add_to(list: &mut Vec<EffectTime>, what: &'static str, layer: LayerId, name: &str, took: Duration, tiles: u32) {
    if let Some(e) = list.iter_mut().find(|e| e.layer == layer && e.what == what) {
        e.took += took;
        e.tiles += tiles;
        return;
    }
    list.push(EffectTime { what, layer, name: name.chars().take(NAME_MOST).collect(), took, tiles });
}

// (const already: the lint misreads the Android target's thread locals)
#[allow(clippy::missing_const_for_thread_local)]
mod per_thread {
    use std::cell::{Cell, RefCell};

    thread_local! {
        /// How often a layer's work went over a tile's pixels on this thread, ever.
        pub(super) static LAID: Cell<usize> = const { Cell::new(0) };
        /// The filters and effects worked out on this thread while [`super::timed`] watches.
        pub(super) static WATCHED: RefCell<Option<Vec<super::EffectTime>>> = const { RefCell::new(None) };
    }
}

use per_thread::{LAID, WATCHED};

/// A layer's work went over a tile's pixels once more (worked out, laid on, faded, corrected).
pub(crate) fn lay() {
    LAID.with(|l| l.set(l.get().wrapping_add(1)));
}

/// It did `times` on a thread that worked for this one.
pub(crate) fn lay_more(times: usize) {
    LAID.with(|l| l.set(l.get().wrapping_add(times)));
}

/// How often it did on this thread, ever.
pub(crate) fn laid() -> usize {
    LAID.with(std::cell::Cell::get)
}

/// The time now if [`timed`] watches this thread (none, and no clock read, otherwise).
pub(crate) fn start() -> Option<Instant> {
    WATCHED.with(|w| w.try_borrow().is_ok_and(|w| w.is_some())).then(Instant::now)
}

/// `what` was worked out for one tile of `layer` from `started` (from [`start`]) till now: kept
/// while [`timed`] watches.
pub(crate) fn record(what: &'static str, layer: &Layer, started: Option<Instant>) {
    let Some(started) = started else { return };
    let took = started.elapsed();
    WATCHED.with(|w| {
        if let Ok(mut w) = w.try_borrow_mut()
            && let Some(list) = w.as_mut()
        {
            add_to(list, what, layer.id, &layer.name, took, 1);
        }
    });
}

/// Filters and effects another thread worked out for this one: kept while [`timed`] watches.
pub(crate) fn take_in(effects: Vec<EffectTime>) {
    WATCHED.with(|w| {
        if let Ok(mut w) = w.try_borrow_mut()
            && let Some(list) = w.as_mut()
        {
            for e in effects {
                add_to(list, e.what, e.layer, &e.name, e.took, e.tiles);
            }
        }
    });
}

/// What `f` returns, and the filters and effects it worked out on this thread.
pub(crate) fn timed<T>(f: impl FnOnce() -> T) -> (T, Vec<EffectTime>) {
    let before = WATCHED.with(|w| w.try_borrow_mut().map(|mut w| w.replace(Vec::new())).ok().flatten());
    let out = f();
    let list = WATCHED.with(|w| w.try_borrow_mut().map(|mut w| std::mem::replace(&mut *w, before)).ok().flatten());
    (out, list.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adjust::Correction;
    use crate::document::Document;

    fn named(doc: &Document, name: &str) -> Layer {
        let mut l = doc.layers.first().unwrap().clone();
        l.id = 7;
        l.name = name.to_owned();
        l
    }

    #[test]
    fn only_what_is_watched_is_kept_and_the_same_layer_s_tiles_add_up() {
        let doc = Document::new(256, 256, 72);
        let ink = named(&doc, &"Ink ".repeat(20));
        record(TONE, &ink, Some(Instant::now()));
        assert!(start().is_none(), "unwatched, the clock isn't read");
        let ((), list) = timed(|| {
            for _ in 0..3 {
                let t = start();
                assert!(t.is_some());
                record(BORDER, &ink, t);
            }
            record(TONE, &ink, start());
        });
        let what: Vec<(&str, u32)> = list.iter().map(|e| (e.what, e.tiles)).collect();
        assert_eq!(what, [(BORDER, 3), (TONE, 1)]);
        assert!(list.iter().all(|e| e.name.chars().count() == NAME_MOST && e.layer == 7), "{list:?}");
        // after the watch, nothing more is kept
        assert!(start().is_none());
        let ((), list) = timed(|| {});
        assert!(list.is_empty(), "{list:?}");
    }

    #[test]
    fn the_times_kept_are_bounded_the_quickest_going() {
        let mut times = ComposeTimes::default();
        for i in 0..200u64 {
            let e = EffectTime {
                what: Correction::Reverse.name(),
                layer: i,
                name: "n".to_owned(),
                took: Duration::from_micros(i),
                tiles: 1,
            };
            times.add(Duration::from_micros(10), 2, vec![e]);
        }
        assert_eq!(times.effects.len(), TIMES_MOST);
        assert!(times.effects.iter().all(|t| t.took >= Duration::from_micros(200 - TIMES_MOST as u64)));
        assert_eq!((times.took, times.tiles), (Duration::from_millis(2), 400));
    }

    /// Timing a tile's filter costs next to nothing, watched or not (well under a microsecond in a
    /// debug build; a tile's correction takes tens of microseconds).
    #[test]
    fn timing_a_tile_costs_next_to_nothing() {
        let doc = Document::new(256, 256, 72);
        let layer = named(&doc, "Shadows");
        let n = 100_000u32;
        let started = Instant::now();
        for _ in 0..n {
            record(TONE, &layer, start());
        }
        let unwatched = started.elapsed() / n;
        let started = Instant::now();
        let ((), list) = timed(|| {
            for _ in 0..n {
                record(TONE, &layer, start());
            }
        });
        let watched = started.elapsed() / n;
        assert_eq!(list.first().map(|e| e.tiles), Some(n));
        println!("a tile's filter timed: {unwatched:?} unwatched, {watched:?} watched");
        assert!(
            unwatched < Duration::from_micros(2) && watched < Duration::from_micros(2),
            "{unwatched:?} {watched:?}"
        );
    }
}
