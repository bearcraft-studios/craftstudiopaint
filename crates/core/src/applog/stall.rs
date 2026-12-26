//! The interface's thread kept from answering, and its slow frames. Android's shell asks the thread
//! to answer and tells its stack when it doesn't; the desktop says when its thread takes up an event
//! and what it is at ([`Busy`], [`at`]), and a thread of the log's looks on.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use super::slow_frames::SlowFrames;
use super::{actions, short};

/// How often the thread is looked at, ms.
const LOOK_MS: u64 = 100;
/// How long it may go without an answer before that is told, ms.
const STALL_MS: u64 = 250;
/// An interface frame this slow or slower (ms) gets a line.
const SLOW_MS: u64 = 100;

/// [`LOOK_MS`], for the Android shell.
#[uniffi::export]
pub fn log_watch_ms() -> u64 {
    LOOK_MS
}

/// [`SLOW_MS`], for the Android shell.
#[uniffi::export]
pub fn log_slow_frame_ms() -> u64 {
    SLOW_MS
}

/// Seconds since the first asked.
fn now() -> f64 {
    static FROM: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    FROM.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// What a look at the thread found worth telling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum WatchTold {
    /// It hasn't answered for `ms`.
    Stalled { ms: u64 },
    /// It answers again, after `ms`.
    Answered { ms: u64 },
}

/// The watch on the interface's thread: a stall is told once it lasted [`STALL_MS`], and once it is
/// over; past the first twenty one each half minute.
#[derive(Default, uniffi::Object)]
pub struct ThreadWatch {
    /// When the stall under way began, and whether it was told.
    since: Mutex<Option<(u64, bool)>>,
    stalls: Mutex<SlowFrames>,
}

#[uniffi::export]
impl ThreadWatch {
    #[uniffi::constructor]
    pub fn new() -> std::sync::Arc<ThreadWatch> {
        std::sync::Arc::default()
    }

    /// A look at `now_ms`, the thread having last answered at `answered_ms` (the same clock).
    pub fn look(&self, now_ms: u64, answered_ms: u64) -> Option<WatchTold> {
        let mut since = self.since.lock();
        match *since {
            Some((from, told)) if answered_ms > from => {
                *since = None;
                told.then(|| WatchTold::Answered { ms: answered_ms - from })
            }
            None if now_ms.saturating_sub(answered_ms) >= STALL_MS => {
                let ms = now_ms - answered_ms;
                let told = self.stalls.lock().due(ms as f64, now_ms as f64 / 1000.0).is_some();
                *since = Some((answered_ms, told));
                told.then_some(WatchTold::Stalled { ms })
            }
            _ => None,
        }
    }

    /// Writes what a look found, a stall with `place`: where the thread is (empty when the system doesn't
    /// tell: what the core knows of it).
    pub fn tell(&self, told: WatchTold, place: String) {
        let place = if place.is_empty() { place_said() } else { place };
        match told {
            WatchTold::Stalled { ms } => {
                super::tell(
                    "stall",
                    &format!("the interface hasn't answered for {ms} ms{}; it is at: {place}", after()),
                );
            }
            WatchTold::Answered { ms } => super::tell("stall", &format!("the interface answers again after {ms} ms")),
        }
    }
}

/// The last thing the person did, for a line: ` (the last thing done: Cmd(Undo))`.
fn after() -> String {
    actions::last().map_or(String::new(), |a| format!(" (the last thing done: {a})"))
}

#[cfg(not(test))]
static FRAMES: Mutex<Option<SlowFrames>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    static FRAMES: Mutex<Option<SlowFrames>> = const { Mutex::new(None) };
}

fn with_frames<T>(f: impl FnOnce(&mut SlowFrames) -> T) -> T {
    #[cfg(not(test))]
    return f(FRAMES.lock().get_or_insert_with(SlowFrames::default));
    #[cfg(test)]
    FRAMES.with(|s| f(s.lock().get_or_insert_with(SlowFrames::default)))
}

/// A frame of the interface took `ms`, its parts in words: told when it is slow and its line is due.
#[uniffi::export]
pub fn log_interface_frame(ms: u64, parts: String) {
    if ms < SLOW_MS {
        return;
    }
    if let Some(seen) = with_frames(|s| s.due(ms as f64, now())) {
        let heat = super::device::heat_said().map_or(String::new(), |h| format!("; {h}"));
        super::tell("frame", &format!("slow window ({seen} so far): {ms} ms ({parts}){}{heat}", after()));
    }
}

/// The desktop's frame of the interface: `parts` names each part and how long it took.
pub fn window_frame(parts: &[(&str, Duration)]) {
    // (a system dialog shown meanwhile isn't the frame's)
    if ASKED.with(Cell::take) {
        return;
    }
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let all: f64 = parts.iter().map(|p| ms(p.1)).sum();
    if all >= SLOW_MS as f64 {
        let said: Vec<String> = parts.iter().map(|(what, d)| format!("{what} {} ms", short(ms(*d)))).collect();
        log_interface_frame(all as u64, said.join(", "));
    }
}

/// What the desktop's interface thread is at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Doing {
    Other,
    Interface,
    Canvas,
    Picture,
    Start,
    /// What the interface asked of the system (a file dialog open: no stall).
    Asked,
}

impl Doing {
    fn words(at: u8) -> &'static str {
        match at {
            x if x == Doing::Interface as u8 => "the interface being worked out",
            x if x == Doing::Canvas as u8 => "the canvas and the window being drawn",
            x if x == Doing::Picture as u8 => "waiting for the window's next picture",
            x if x == Doing::Start as u8 => "the window's GPU being started",
            _ => "an event of the window's",
        }
    }
}

/// What the interface's thread is at inside the core.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum At {
    Outside,
    Pointers,
    Interface,
    Call,
    /// Waiting for the session: the render thread paints a frame, or something else has it.
    Frame,
    Held,
}

impl At {
    fn words(at: u8) -> &'static str {
        match at {
            x if x == At::Pointers as u8 => "the pen's and the fingers' samples being taken in",
            x if x == At::Interface as u8 => "the interface being worked out",
            x if x == At::Call as u8 => "something the app asked of the core",
            x if x == At::Frame as u8 => "waiting for a frame of the canvas being painted",
            x if x == At::Held as u8 => "waiting for the session, which another thread is at work with",
            _ => "the app's own part, outside the core",
        }
    }
}

/// Where in the core the interface's thread is, kept by a session as it is asked for things.
#[derive(Debug, Default)]
pub(crate) struct Place(AtomicU8);

thread_local! {
    /// This is the interface's thread: the pointers are told and the interface asked for on it.
    static INTERFACE: Cell<bool> = const { Cell::new(false) };
}

/// The interface's thread is at something in the core until this goes.
pub(crate) struct In<'a>(Option<(&'a Place, u8)>);

impl Place {
    /// The thread is at `at` from here on (nothing is noted of another thread than the interface's). A plain
    /// call within something said already is part of that.
    pub(crate) fn at(&self, at: At) -> In<'_> {
        if matches!(at, At::Pointers | At::Interface) {
            INTERFACE.with(|i| i.set(true));
        }
        if !INTERFACE.with(Cell::get) {
            return In(None);
        }
        let was = self.0.load(Ordering::Relaxed);
        if at != At::Call || was == At::Outside as u8 {
            self.0.store(at as u8, Ordering::Relaxed);
        }
        In(Some((self, was)))
    }

    pub(crate) fn words(&self) -> &'static str {
        At::words(self.0.load(Ordering::Relaxed))
    }
}

impl Drop for In<'_> {
    fn drop(&mut self) {
        if let Some((place, was)) = self.0 {
            place.0.store(was, Ordering::Relaxed);
        }
    }
}

type Watched = Mutex<std::sync::Weak<Place>>;

#[cfg(not(test))]
static WATCHED: Watched = Mutex::new(std::sync::Weak::new());

#[cfg(test)]
thread_local! {
    static WATCHED: Watched = const { Mutex::new(std::sync::Weak::new()) };
}

fn with_watched<T>(f: impl FnOnce(&Watched) -> T) -> T {
    #[cfg(not(test))]
    return f(&WATCHED);
    #[cfg(test)]
    WATCHED.with(f)
}

/// The app's session is the one keeping `place`.
pub(crate) fn watch_place(place: &std::sync::Arc<Place>) {
    with_watched(|w| *w.lock() = std::sync::Arc::downgrade(place));
}

/// What the core knows of where the interface's thread is, in words.
fn place_said() -> String {
    let place = with_watched(|w| w.lock().upgrade());
    place.map_or("not told", |p| p.words()).to_owned()
}

/// When the thread took up what it is at (ms by [`now`], 0: nothing), and what that is.
static SINCE: AtomicU64 = AtomicU64::new(0);
static AT: AtomicU8 = AtomicU8::new(0);

thread_local! {
    /// The interface asked something of the system in this frame.
    static ASKED: Cell<bool> = const { Cell::new(false) };
}

/// The interface's thread is at an event until this goes.
#[derive(Debug)]
pub struct Busy(());

impl Busy {
    pub fn with(doing: Doing) -> Busy {
        AT.store(doing as u8, Ordering::Relaxed);
        SINCE.store((now() * 1000.0) as u64 + 1, Ordering::Relaxed);
        Busy(())
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        SINCE.store(0, Ordering::Relaxed);
    }
}

/// The interface's thread is at `doing` from here on.
pub fn at(doing: Doing) {
    AT.store(doing as u8, Ordering::Relaxed);
    if doing == Doing::Asked {
        ASKED.with(|a| a.set(true));
    }
}

/// When the thread last answered, at `now` (ms): now when it is at nothing, or at a system dialog.
fn answered(now: u64, since: u64, at: u8) -> u64 {
    if since == 0 || at == Doing::Asked as u8 { now } else { since.min(now) }
}

/// Where the desktop's thread is: what it took up, and what it is at in the core for that.
fn desktop_place(at: u8, place: Option<&Place>) -> String {
    let inside = place.filter(|p| p.0.load(Ordering::Relaxed) != At::Outside as u8).map(Place::words);
    match inside.filter(|w| *w != Doing::words(at)) {
        Some(w) => format!("{} ({w})", Doing::words(at)),
        None => Doing::words(at).to_owned(),
    }
}

/// Watches the desktop's interface thread from now on, on a thread of its own.
pub fn watch() {
    let look = || {
        let watch = ThreadWatch::default();
        loop {
            std::thread::sleep(Duration::from_millis(LOOK_MS));
            let t = (now() * 1000.0) as u64 + 1;
            let at = AT.load(Ordering::Relaxed);
            if let Some(told) = watch.look(t, answered(t, SINCE.load(Ordering::Relaxed), at)) {
                watch.tell(told, desktop_place(at, with_watched(|w| w.lock().upgrade()).as_deref()));
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("interface watch".into()).spawn(look) {
        log::warn!("the interface isn't watched: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stall_is_told_once_and_again_when_it_is_over() {
        let w = ThreadWatch::default();
        assert_eq!(w.look(1000, 900), None);
        assert_eq!(w.look(1150, 900), Some(WatchTold::Stalled { ms: 250 }));
        assert_eq!(w.look(5000, 900), None);
        assert_eq!(w.look(5100, 5050), Some(WatchTold::Answered { ms: 4150 }));
        assert_eq!(w.look(5200, 5150), None);
        // bounded: a thread stalling on and on
        let mut told = 0;
        for i in 0..200 {
            let from = 10_000 + i * 300;
            let found = w.look(from + 280, from);
            told += usize::from(matches!(found, Some(WatchTold::Stalled { .. })));
        }
        assert!((19..=22).contains(&told), "{told}");
    }

    #[test]
    fn a_stall_s_line_says_where_the_thread_is_and_what_was_done_last() {
        let _ = crate::applog::told();
        actions::remember("Cmd(Undo)");
        ThreadWatch::default().tell(WatchTold::Stalled { ms: 300 }, "the interface being worked out".to_owned());
        assert_eq!(
            crate::applog::told().last().unwrap(),
            "stall: the interface hasn't answered for 300 ms (the last thing done: Cmd(Undo)); it is at: the interface \
             being worked out"
        );
    }

    #[test]
    fn where_the_system_tells_no_place_the_core_does() {
        let place = std::sync::Arc::new(Place::default());
        let line = |place: &str| {
            let _ = crate::applog::told();
            ThreadWatch::default().tell(WatchTold::Stalled { ms: 300 }, place.to_owned());
            crate::applog::told().last().unwrap().rsplit_once("it is at: ").unwrap().1.to_owned()
        };
        assert_eq!(line(""), "not told");
        watch_place(&place);
        assert_eq!(line(""), "the app's own part, outside the core");
        // a call from another thread than the interface's says nothing of that one
        {
            let _call = place.at(At::Call);
            assert_eq!(line(""), "the app's own part, outside the core");
        }
        {
            let _pen = place.at(At::Pointers);
            assert_eq!(line(""), "the pen's and the fingers' samples being taken in");
            {
                let _call = place.at(At::Call);
                assert_eq!(line(""), "the pen's and the fingers' samples being taken in");
                let _wait = place.at(At::Frame);
                assert_eq!(line(""), "waiting for a frame of the canvas being painted");
            }
            assert_eq!(line(""), "the pen's and the fingers' samples being taken in");
            // what a system does tell stands
            assert_eq!(line("Looper.loop"), "Looper.loop");
            // the desktop's says both
            let both = desktop_place(Doing::Other as u8, Some(&place));
            assert_eq!(both, "an event of the window's (the pen's and the fingers' samples being taken in)");
        }
        let _call = place.at(At::Call);
        assert_eq!(line(""), "something the app asked of the core");
        assert_eq!(desktop_place(Doing::Canvas as u8, None), "the canvas and the window being drawn");
    }

    #[test]
    fn a_system_dialog_is_no_stall_and_no_slow_frame() {
        assert_eq!(answered(900, 100, Doing::Interface as u8), 100);
        assert_eq!(answered(900, 100, Doing::Asked as u8), 900);
        assert_eq!(answered(900, 0, Doing::Interface as u8), 900);
        let _ = crate::applog::told();
        let slow = [("the interface", Duration::from_millis(90)), ("drawing", Duration::from_millis(30))];
        ASKED.with(|a| a.set(true));
        window_frame(&slow);
        assert_eq!(crate::applog::told(), Vec::<String>::new());
        window_frame(&slow);
        window_frame(&slow[..1]);
        assert_eq!(
            crate::applog::told(),
            ["frame: slow window (1 so far): 120 ms (the interface 90 ms, drawing 30 ms)"]
        );
    }
}
