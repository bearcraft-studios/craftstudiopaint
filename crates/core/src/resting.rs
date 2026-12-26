//! Layers nobody works on, packed in memory (see [`craftstudiopaint_engine::raster::Rest`]).
//!
//! Tiles open as they are drawn on or looked at pixel by pixel. Once more of them are open than a quarter of
//! what may be, those of all open documents, their undo steps and the picture shown are packed on a thread
//! of its own, and taken in their place between two strokes. The layer being worked on stays open until
//! half of what may be open is.

use std::sync::Arc;

use craftstudiopaint_engine::raster::{self, Grid, Rest};

use crate::editor::Editor;
use crate::{Shared, State};

/// What open tiles may take on a device of `total` bytes (none: not known): past it a tile made is packed at
/// once.
fn most_open(total: Option<u64>) -> u64 {
    total.map_or(1 << 30, |t| (t / 8).clamp(256 << 20, 2 << 30))
}

/// Tells the engine what open tiles may take on a device of `total` bytes.
pub(crate) fn set_most_open(total: Option<u64>) {
    // (one for the whole app: the checks, many at once, leave it alone)
    if !cfg!(test) {
        raster::set_most_open(most_open(total));
    }
}

/// The most that may be open when the system is short of memory.
const LOW: u64 = 128 << 20;

/// The packing of open tiles beside the work.
pub(crate) struct Resting {
    on: bool,
    under_way: bool,
    /// Tiles packed while a stroke was under way: they are put in their places as it ends, and nothing more is
    /// packed before.
    ready: Option<Rest>,
    /// The bytes open once the last packed tiles were in their places: those nothing could be done about.
    left: u64,
}

impl Default for Resting {
    fn default() -> Resting {
        // (the checks ask for it: what is open counts for the whole app, and many run at once)
        Resting { on: !cfg!(test), under_way: false, ready: None, left: 0 }
    }
}

/// Which open tiles to pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Due {
    /// All but those of the layer being worked on.
    Others,
    All,
}

impl Resting {
    /// What is due with `open` bytes of tiles open of the `most` that may be.
    fn due(&self, open: u64, most: u64) -> Option<Due> {
        // (what was left open then is still: only what was opened since)
        if !self.on || self.under_way || open < most / 4 || open < self.left.saturating_add(most / 16) {
            return None;
        }
        Some(if open < most / 2 { Due::Others } else { Due::All })
    }
}

/// The pictures of all open documents, and those of them to be left as they are.
fn pictures(st: &mut State, due: Due) -> (Vec<Grid>, Vec<Grid>) {
    let (mut all, mut kept) = (Vec::new(), Vec::new());
    each_editor(st, |e, shown| {
        e.each_picture(&mut |r, worked_on| {
            all.push(r.tiles_held());
            if worked_on && shown && due == Due::Others {
                kept.push(r.tiles_held());
            }
        });
    });
    (all, kept)
}

fn each_editor(st: &mut State, mut f: impl FnMut(&mut Editor, bool)) {
    f(&mut st.editor, true);
    st.ui.each_parked_editor(|e| f(e, false));
}

/// Packs the open tiles once there are enough of them, and puts those packed during a stroke in their places.
pub(crate) fn mind(shared: &Arc<Shared>, st: &mut State) {
    if !st.editor.stroking()
        && let Some(mut rest) = st.resting.ready.take()
    {
        put(st, &mut rest);
        let own = Arc::clone(shared);
        beside(st, move || let_go(&own, rest));
        return;
    }
    if let Some(due) = st.resting.due(raster::open_bytes(), raster::most_open()).filter(|_| !st.editor.stroking()) {
        begin(shared, st, due);
    }
}

/// The system is short of memory: packs all there is, whatever may be open.
pub(crate) fn mind_low(shared: &Arc<Shared>, st: &mut State) {
    if st.resting.due(raster::open_bytes(), LOW).is_some() && !st.editor.stroking() {
        begin(shared, st, Due::All);
    }
}

/// Packs the tiles `due` on a thread of its own.
fn begin(shared: &Arc<Shared>, st: &mut State, due: Due) {
    let (all, kept) = pictures(st, due);
    st.resting.under_way = true;
    let own = Arc::clone(shared);
    beside(st, move || {
        let rest = Rest::of(&all, &kept, false);
        drop((all, kept));
        settle(&own, rest);
    });
}

/// Does `work` on a thread of its own.
fn beside(st: &mut State, work: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name("resting".into()).spawn(work) {
        log::warn!("the thread layers are packed on: {e}");
        st.resting.under_way = false;
    }
}

/// The packed tiles put in their places, or kept until the stroke under way ends ([`mind`] is called as it
/// does).
fn settle(shared: &Shared, mut rest: Rest) {
    {
        let mut st = shared.state.lock();
        if st.editor.stroking() {
            st.resting.ready = Some(rest);
            return;
        }
        put(&mut st, &mut rest);
    }
    let_go(shared, rest);
}

fn put(st: &mut State, rest: &mut Rest) {
    each_editor(st, |e, _| e.settle_tiles(rest));
    st.weighed = None;
}

/// Lets go of the open tiles whose places were taken: here, not while the app waits.
fn let_go(shared: &Shared, rest: Rest) {
    drop(rest);
    let mut st = shared.state.lock();
    st.resting.under_way = false;
    st.resting.left = raster::open_bytes();
}

#[cfg(test)]
#[path = "resting_tests.rs"]
mod tests;
