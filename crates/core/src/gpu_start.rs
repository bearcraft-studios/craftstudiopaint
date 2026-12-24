//! Which graphics backend a start begins from.
//!
//! A backend whose driver can't make a device says so, and the next is tried at once. One whose
//! driver crashes takes the app down with it, so the app keeps a record beside its log
//! ([`RECORD_FILE`]): the backend, how far it got and the build, as in `vulkan trying 0.0.1`. A
//! backend is "trying" from before its device is made until the window's first frame shows, on
//! every start; from then it "drew". A start that finds the record still at "trying" (the run
//! before stopped while that backend started) begins from the next backend in [`ORDER`], round to
//! the first.
//!
//! A start the person left before its first frame (the app closed, or on Android sent to the
//! background) isn't held against its backend: the record then says "left". Nor is one the system
//! ended, or one that ended for another reason than a crash of the driver's, where the system tells
//! how it ended ([`run_before_ended`], Android). Another build begins from the first backend again,
//! so a backend the app moved away from is tried once more in each.
//!
//! On Android a backend isn't kept at its first frame but once the canvas has stood [`SETTLED`]
//! after it ([`FirstFrames`]): some drivers take the app down, or lose their device, a moment later.
//! A device lost, or one that shows nothing, before then gives way to the next backend in the same
//! run.
//!
//! `WGPU_BACKEND` names the backends by hand: then no record is read or kept.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use crate::gpu::wgpu;

/// The record's file, in the log's folder.
pub const RECORD_FILE: &str = "gpu-start.txt";

/// A backend's device being made, or its first frame not yet shown.
const TRYING: &str = "trying";
/// A frame showed on the backend.
const DREW: &str = "drew";
/// The person left before the backend's first frame.
const LEFT: &str = "left";

/// How long the canvas stands after its first frame before its backend is kept (Android; ours).
pub(crate) const SETTLED: Duration = Duration::from_secs(5);
/// How long a device may show no frame before it counts as one that can't draw (Android; ours).
pub(crate) const NO_FRAME: Duration = Duration::from_secs(5);

/// The backends this build can start on, in the order they are tried, each by the name the record
/// keeps.
pub const ORDER: &[(&str, wgpu::Backends)] = if cfg!(windows) {
    &[("vulkan", wgpu::Backends::VULKAN), ("dx12", wgpu::Backends::DX12)]
} else if cfg!(target_vendor = "apple") {
    &[("metal", wgpu::Backends::METAL)]
} else if cfg!(target_os = "android") {
    ANDROID
} else {
    &[("vulkan", wgpu::Backends::VULKAN)]
};

/// Android's: Vulkan, then OpenGL ES, never both on one instance (a window takes pictures from one of
/// them at a time, and Vulkan's surface would hold it from the other).
const ANDROID: &[(&str, wgpu::Backends)] = &[("vulkan", wgpu::Backends::VULKAN), ("gl", wgpu::Backends::GL)];

/// `build` as the record holds it, in one word (a test release's name has spaces).
fn record_build(build: &str) -> String {
    build.replace(' ', "-")
}

/// What a record says: the backend's name, how far it got, the build.
fn read(record: &str) -> Option<(&str, &str, &str)> {
    let mut words = record.split_whitespace();
    Some((words.next()?, words.next()?, words.next()?))
}

/// Where in `names` a start of `build` begins, from the record as the run before left it: the
/// backend after one still "trying" (round to the first), the recorded one otherwise, and the
/// first with no record, one that can't be read, another build's, or a backend not in `names`.
pub(crate) fn begin_from(record: Option<&str>, names: &[&str], build: &str) -> usize {
    let Some((name, stage, of)) = record.and_then(read) else { return 0 };
    let Some(at) = names.iter().position(|n| *n == name) else { return 0 };
    if of != build {
        return 0;
    }
    if stage == TRYING { (at + 1) % names.len() } else { at }
}

/// Keeps the record in `dir`, written whole.
fn keep(dir: &Path, name: &str, stage: &str, build: &str) {
    let written = std::fs::create_dir_all(dir).and_then(|()| {
        crate::settings::write_whole(&dir.join(RECORD_FILE), format!("{name} {stage} {build}\n").as_bytes())
    });
    if let Err(e) = written {
        log::warn!(target: "gpu", "the start's record in {} couldn't be kept: {e}", dir.display());
    }
}

/// The backend being tried.
struct Tried {
    /// The record's folder, where one is kept.
    dir: Option<PathBuf>,
    name: &'static str,
    build: String,
    /// The person left before its first frame.
    left: bool,
    /// It failed: leaving after that doesn't excuse it.
    failed: bool,
}

impl Tried {
    fn keep(&self, stage: &str) {
        if let Some(dir) = &self.dir {
            keep(dir, self.name, stage, &self.build);
        }
    }
}

/// A start's backend while it is at risk.
pub(crate) struct Start {
    tried: Mutex<Option<Tried>>,
    /// Whether one is being tried (so that asking after each frame costs one load).
    at_risk: AtomicBool,
}

/// This run's.
static START: Start = Start::new();

impl Start {
    pub(crate) const fn new() -> Start {
        Start { tried: Mutex::new(None), at_risk: AtomicBool::new(false) }
    }

    /// Makes what draws (`make`, on the backend it is given) on the backend a start of `build`
    /// begins from by the record in `dir`, or on the first after it in `order` that can be made;
    /// each try is recorded before it is made. With no `dir` nothing is read or kept. A backend
    /// this run tried before and that is still at risk (its device was lost, or showed nothing)
    /// gives way to the next as one of the run before would. When none can be made: why the last
    /// couldn't, and the record is gone (nothing crashed).
    pub(crate) fn start_in<T, B: Copy>(
        &self,
        dir: Option<&Path>,
        order: &[(&'static str, B)],
        build: &str,
        mut make: impl FnMut(B) -> Result<T, String>,
    ) -> Result<T, String> {
        let names: Vec<&str> = order.iter().map(|(name, _)| *name).collect();
        // this run's own try, still at risk, says more than the record
        let ours = self.tried.lock().as_ref().map(|t| {
            let stage = if t.left && !t.failed { LEFT } else { TRYING };
            format!("{} {stage} {}", t.name, t.build)
        });
        let again = ours.is_some();
        let record = ours.or_else(|| dir.and_then(|d| std::fs::read_to_string(d.join(RECORD_FILE)).ok()));
        let from = begin_from(record.as_deref(), &names, build);
        let mut because = match record.as_deref().and_then(read) {
            Some((before, stage, of)) if of == build && names.contains(&before) => match (stage, again) {
                (TRYING, true) => format!("{before} started but the canvas didn't last on it"),
                (TRYING, false) => format!("the run before stopped while {before} started"),
                (DREW, _) => "the canvas showed on it before".to_owned(),
                _ => "the person left before it showed a frame".to_owned(),
            },
            Some(_) => "the first, as the record is another build's".to_owned(),
            None => "the first".to_owned(),
        };
        if let (Some((before, TRYING, of)), Some(now)) = (record.as_deref().and_then(read), names.get(from))
            && of == build
            && names.contains(&before)
        {
            log::warn!(target: "gpu", "{because}: this start begins from {now}");
        }
        let mut why = String::from("this build has no graphics backend");
        for step in 0..order.len() {
            let Some(&(name, backend)) = order.get((from + step) % order.len()) else { continue };
            let tried =
                Tried { dir: dir.map(Path::to_owned), name, build: build.to_owned(), left: false, failed: false };
            tried.keep(TRYING);
            *self.tried.lock() = Some(tried);
            self.at_risk.store(true, Ordering::Release);
            match make(backend) {
                Ok(made) => {
                    log::info!(target: "gpu", "drawing on {name} ({because})");
                    return Ok(made);
                }
                Err(e) => {
                    log::warn!(target: "gpu", "{name} couldn't start: {e}");
                    because = format!("{name} couldn't start");
                    why = e;
                }
            }
        }
        self.at_risk.store(false, Ordering::Release);
        if let Some(dir) = self.tried.lock().take().and_then(|t| t.dir) {
            let _ = std::fs::remove_file(dir.join(RECORD_FILE));
        }
        Err(why)
    }

    /// The canvas showed: the backend tried is kept from here on (asked after every frame).
    pub(crate) fn drew(&self) {
        if !self.at_risk.load(Ordering::Relaxed) || !self.at_risk.swap(false, Ordering::AcqRel) {
            return;
        }
        if let Some(t) = self.tried.lock().take() {
            t.keep(DREW);
            log::info!(target: "gpu", "the canvas shows on {}: the next start begins from it", t.name);
        }
    }

    /// The backend tried failed before it was kept (it panicked, lost its device or showed
    /// nothing): the next try, in this run or the next, is on the one after it. Whether one was
    /// being tried.
    #[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
    pub(crate) fn failed(&self) -> bool {
        let mut tried = self.tried.lock();
        let Some(t) = tried.as_mut() else { return false };
        t.failed = true;
        t.keep(TRYING);
        true
    }

    /// The person left before the first frame: the try isn't held against the backend.
    pub(crate) fn left(&self) {
        if !self.at_risk.load(Ordering::Acquire) {
            return;
        }
        if let Some(t) = self.tried.lock().as_mut()
            && !t.failed
        {
            t.left = true;
            t.keep(LEFT);
        }
    }
}

/// A device's first frames in the window: whether it shows any, and when its backend is kept.
#[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
#[derive(Default)]
pub(crate) struct FirstFrames {
    /// When its first frame was first asked for.
    asked: Option<Instant>,
    /// When its backend is kept, once a frame showed; none again when it is.
    keeps: Option<Instant>,
    shown: bool,
}

#[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
impl FirstFrames {
    /// A frame is asked for at `now`.
    pub(crate) fn asked(&mut self, now: Instant) {
        self.asked.get_or_insert(now);
    }

    /// Whether the device was asked for frames for [`NO_FRAME`] without showing one.
    pub(crate) fn shows_nothing(&self, now: Instant) -> bool {
        !self.shown && self.asked.is_some_and(|t| now.saturating_duration_since(t) >= NO_FRAME)
    }

    /// A frame showed at `now`.
    pub(crate) fn shown(&mut self, now: Instant) {
        if !self.shown {
            self.shown = true;
            self.keeps = Some(now + SETTLED);
        }
    }

    /// When the canvas will have stood long enough, while that is waited for.
    pub(crate) fn keeps(&self) -> Option<Instant> {
        self.keeps
    }

    /// Whether the canvas has stood long enough by `now` (true once).
    pub(crate) fn kept(&mut self, now: Instant) -> bool {
        self.keeps.take_if(|at| now >= *at).is_some()
    }
}

/// Whether a run the system says ended for `reason` with `status` (Android's `ApplicationExitInfo`)
/// may have been ended by its graphics driver: a crash in native code, a signal of its own, the app
/// not answering (a driver that hangs), an exit from within, or no reason known. Not: the person or
/// the system ending it, an update of the app, or a crash of the app's Kotlin.
fn by_the_driver(reason: i32, status: i32) -> bool {
    const UNKNOWN: i32 = 0;
    const EXIT_SELF: i32 = 1;
    const SIGNALED: i32 = 2;
    const CRASH_NATIVE: i32 = 5;
    const ANR: i32 = 6;
    const SIGKILL: i32 = 9;
    match reason {
        SIGNALED => status != SIGKILL,
        _ => [UNKNOWN, EXIT_SELF, CRASH_NATIVE, ANR].contains(&reason),
    }
}

/// The record in `dir` once it is known how the app's last run ended: its try isn't held against its
/// backend unless the driver may have ended it. A run that ended before the record was last written
/// isn't the one that left it.
fn excuse(dir: &Path, ended_ms: i64, reason: i32, status: i32) {
    let path = dir.join(RECORD_FILE);
    let Ok(record) = std::fs::read_to_string(&path) else { return };
    let Some((name, TRYING, build)) = read(&record) else { return };
    let written = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_millis()).ok());
    if written.is_none_or(|w| ended_ms < w) || by_the_driver(reason, status) {
        return;
    }
    log::info!(target: "gpu", "the run before ended while {name} started, not by its driver (reason {reason})");
    keep(dir, name, LEFT, build);
}

/// How the app's last run ended, as the system keeps it (Android 11 on: its time in milliseconds
/// since 1970, `ApplicationExitInfo`'s reason and status). Call it after the log's folder is named
/// and before the first window is handed over.
#[uniffi::export]
pub fn run_before_ended(ended_ms: i64, reason: i32, status: i32) {
    crate::applog::runs::ended_with(reason);
    if let Some(dir) = crate::applog::log_folder() {
        excuse(&dir, ended_ms, reason, status);
    }
}

/// Makes what draws (`make`, on the backends it is given) on the backend this start begins from,
/// or on the first after it in [`ORDER`] that can be made; why the last couldn't when none can.
/// The record is kept in the log's folder (none named: none kept, and the first backend first).
pub fn start<T>(mut make: impl FnMut(wgpu::Backends) -> Result<T, String>) -> Result<T, String> {
    if let Some(by_hand) = wgpu::Backends::from_env() {
        log::info!(target: "gpu", "the backends are named by hand (WGPU_BACKEND): no record of the start is kept");
        return make(by_hand);
    }
    START.start_in(crate::applog::log_folder().as_deref(), ORDER, &record_build(&crate::build_name()), make)
}

/// The window's frame showed. Call it after every frame: once the backend is kept it costs one
/// load.
pub fn drew() {
    START.drew();
}

/// The device failed: whether its backend was still being tried ([`Start::failed`]).
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(crate) fn failed() -> bool {
    START.failed()
}

/// The app closed, or went to the background where the system may then end it (Android).
pub(crate) fn left() {
    START.left();
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &[(&str, u8)] = &[("vulkan", 1), ("dx12", 2)];

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("csp-gpu-start-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn record(dir: &Path) -> Option<String> {
        std::fs::read_to_string(dir.join(RECORD_FILE)).ok()
    }

    /// A start in `dir` whose backends in `failing` can't be made: the backends tried, in order,
    /// and the one made.
    fn start(run: &Start, dir: Option<&Path>, build: &str, failing: &[u8]) -> (Vec<u8>, Result<u8, String>) {
        let mut tried = Vec::new();
        let made = run.start_in(dir, TWO, build, |b| {
            tried.push(b);
            if failing.contains(&b) { Err(format!("backend {b} has no device")) } else { Ok(b) }
        });
        (tried, made)
    }

    #[test]
    fn a_start_begins_after_the_backend_the_run_before_stopped_in() {
        let two = ["vulkan", "dx12"];
        // no record, or one that says nothing readable: the first
        for damaged in
            [None, Some(""), Some("vulkan"), Some("vulkan trying"), Some("\u{0}\u{0}\u{0}"), Some("gl trying 1")]
        {
            assert_eq!(begin_from(damaged, &two, "1"), 0, "{damaged:?}");
        }
        // a backend that drew, or was left before it could, is kept
        assert_eq!(begin_from(Some("vulkan drew 1\n"), &two, "1"), 0);
        assert_eq!(begin_from(Some("dx12 drew 1\n"), &two, "1"), 1);
        assert_eq!(begin_from(Some("vulkan left 1\n"), &two, "1"), 0);
        assert_eq!(begin_from(Some("dx12 left 1\n"), &two, "1"), 1);
        // one still trying stopped the run before: the next, round to the first
        assert_eq!(begin_from(Some("vulkan trying 1\n"), &two, "1"), 1);
        assert_eq!(begin_from(Some("dx12 trying 1\n"), &two, "1"), 0);
        let release = record_build("0.0.1, test release 1+137118c12");
        assert_eq!(begin_from(Some(&format!("vulkan trying {release}\n")), &two, &release), 1);
        // another build tries the first again, wherever the one before got to
        assert_eq!(begin_from(Some("dx12 drew 0.9\n"), &two, "1"), 0);
        assert_eq!(begin_from(Some("vulkan trying 0.9\n"), &two, "1"), 0);
        // a build with one backend has nowhere else to go
        assert_eq!(begin_from(Some("vulkan trying 1\n"), &["vulkan"], "1"), 0);
        assert_eq!(begin_from(Some("vulkan trying 1\n"), &[], "1"), 0);
    }

    #[test]
    fn a_backend_that_stops_a_start_gives_way_to_the_next_which_is_kept_once_it_drew() {
        let dir = temp("crash");
        // the first start is on the first backend, at risk until its first frame
        let first = Start::new();
        assert_eq!(start(&first, Some(&dir), "1", &[]), (vec![1], Ok(1)));
        assert_eq!(record(&dir).as_deref(), Some("vulkan trying 1\n"));
        // it never drew (the driver took the app down): the next start is on the other
        let second = Start::new();
        assert_eq!(start(&second, Some(&dir), "1", &[]), (vec![2], Ok(2)));
        assert_eq!(record(&dir).as_deref(), Some("dx12 trying 1\n"));
        second.drew();
        assert_eq!(record(&dir).as_deref(), Some("dx12 drew 1\n"));
        // (later frames write nothing)
        std::fs::remove_file(dir.join(RECORD_FILE)).unwrap();
        second.drew();
        assert_eq!(record(&dir), None);
        second.left();
        assert_eq!(record(&dir), None);
        // the starts after it stay on the one that drew, each at risk again until its frame
        std::fs::write(dir.join(RECORD_FILE), "dx12 drew 1\n").unwrap();
        let third = Start::new();
        assert_eq!(start(&third, Some(&dir), "1", &[]), (vec![2], Ok(2)));
        assert_eq!(record(&dir).as_deref(), Some("dx12 trying 1\n"));
        third.drew();
        // another build tries the first once more
        let updated = Start::new();
        assert_eq!(start(&updated, Some(&dir), "2", &[]), (vec![1], Ok(1)));
        assert_eq!(record(&dir).as_deref(), Some("vulkan trying 2\n"));
        // and every backend stopping its start goes round them
        let again = Start::new();
        assert_eq!(start(&again, Some(&dir), "2", &[]), (vec![2], Ok(2)));
        let round = Start::new();
        assert_eq!(start(&round, Some(&dir), "2", &[]), (vec![1], Ok(1)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_backend_that_can_t_be_made_gives_way_at_once_and_leaving_early_isn_t_held_against_one() {
        let dir = temp("fails");
        // no device on the first: the second in the same start, recorded before it is made
        let run = Start::new();
        assert_eq!(start(&run, Some(&dir), "1", &[1]), (vec![1, 2], Ok(2)));
        assert_eq!(record(&dir).as_deref(), Some("dx12 trying 1\n"));
        // the app closed before a frame showed: the next start is on the same backend
        run.left();
        assert_eq!(record(&dir).as_deref(), Some("dx12 left 1\n"));
        let next = Start::new();
        assert_eq!(start(&next, Some(&dir), "1", &[]), (vec![2], Ok(2)));
        // a frame after coming back still keeps it
        next.left();
        next.drew();
        assert_eq!(record(&dir).as_deref(), Some("dx12 drew 1\n"));
        // none can be made: each tried once from where the start began, the last one's reason
        // told, and no record left to move the next start
        let none = Start::new();
        assert_eq!(start(&none, Some(&dir), "1", &[1, 2]), (vec![2, 1], Err("backend 1 has no device".to_owned())));
        assert_eq!(record(&dir), None);
        none.left();
        none.drew();
        assert_eq!(record(&dir), None);
        // with no folder nothing is kept, and the first is first
        let bare = Start::new();
        assert_eq!(start(&bare, None, "1", &[]), (vec![1], Ok(1)));
        bare.drew();
        bare.left();
        assert_eq!(record(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_backend_that_fails_in_a_run_gives_way_in_the_same_run() {
        let dir = temp("same-run");
        let run = Start::new();
        assert_eq!(start(&run, Some(&dir), "1", &[]), (vec![1], Ok(1)));
        // its device lost before it was kept: the next try is on the other, and round again
        assert_eq!(start(&run, Some(&dir), "1", &[]), (vec![2], Ok(2)));
        assert_eq!(record(&dir).as_deref(), Some("dx12 trying 1\n"));
        assert_eq!(start(&run, Some(&dir), "1", &[]), (vec![1], Ok(1)));
        // the window went away first: the same one when it comes back
        run.left();
        assert_eq!(start(&run, Some(&dir), "1", &[]), (vec![1], Ok(1)));
        // a failure isn't excused by the person leaving after it, in this run or the next
        assert!(run.failed());
        run.left();
        assert_eq!(record(&dir).as_deref(), Some("vulkan trying 1\n"));
        assert_eq!(start(&run, Some(&dir), "1", &[]), (vec![2], Ok(2)));
        // once kept, a device lost later is made again on the same backend
        run.drew();
        assert!(!run.failed());
        assert_eq!(record(&dir).as_deref(), Some("dx12 drew 1\n"));
        assert_eq!(start(&run, Some(&dir), "1", &[]), (vec![2], Ok(2)));
        // where no record can be kept, the run still knows
        let bare = Start::new();
        assert_eq!(start(&bare, None, "1", &[]), (vec![1], Ok(1)));
        assert_eq!(start(&bare, None, "1", &[]), (vec![2], Ok(2)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_start_ended_by_the_person_or_the_system_is_no_crash_of_the_driver() {
        let dir = temp("ended");
        let long_after = i64::MAX;
        // what the start after one that ended so is on
        let after = |ended: i64, reason: i32, status: i32| {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(RECORD_FILE), "vulkan trying 1\n").unwrap();
            excuse(&dir, ended, reason, status);
            start(&Start::new(), Some(&dir), "1", &[]).1.unwrap()
        };
        // a crash in native code, a signal of its own, not answering, an exit from within, unknown
        for (reason, status) in [(5, 11), (5, 6), (2, 11), (6, 0), (1, 1), (0, 0)] {
            assert_eq!(after(long_after, reason, status), 2, "reason {reason}, status {status}");
        }
        // killed, short of memory, a Kotlin crash, permissions, resources, stopped by the person,
        // updated and the like
        for (reason, status) in [(2, 9), (3, 0), (4, 0), (8, 0), (9, 0), (10, 0), (11, 0), (12, 0), (13, 0), (16, 0)] {
            assert_eq!(after(long_after, reason, status), 1, "reason {reason}, status {status}");
        }
        // the end of a run before the one that left the record says nothing of it
        assert_eq!(after(1, 10, 0), 2);
        // a backend that drew, and no record at all, stay as they are
        std::fs::write(dir.join(RECORD_FILE), "dx12 drew 1\n").unwrap();
        excuse(&dir, long_after, 10, 0);
        assert_eq!(record(&dir).as_deref(), Some("dx12 drew 1\n"));
        std::fs::remove_file(dir.join(RECORD_FILE)).unwrap();
        excuse(&dir, long_after, 10, 0);
        assert_eq!(record(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_backend_is_kept_once_the_canvas_has_stood_and_one_without_a_frame_can_t_draw() {
        let t = Instant::now();
        let ms = Duration::from_millis(1);
        let mut f = FirstFrames::default();
        assert!(!f.shows_nothing(t + NO_FRAME * 9), "not asked for one yet");
        f.asked(t);
        f.asked(t + ms);
        assert!(!f.shows_nothing(t + NO_FRAME - ms));
        assert!(f.shows_nothing(t + NO_FRAME));
        assert!(f.keeps().is_none() && !f.kept(t + NO_FRAME * 9));
        f.shown(t + ms);
        assert!(!f.shows_nothing(t + NO_FRAME * 9));
        // later frames don't put it off
        f.shown(t + SETTLED);
        assert_eq!(f.keeps(), Some(t + ms + SETTLED));
        assert!(!f.kept(t + SETTLED));
        assert!(f.kept(t + ms + SETTLED));
        assert!(f.keeps().is_none() && !f.kept(t + SETTLED * 9), "kept once");
    }

    #[test]
    fn a_phone_whose_vulkan_crashes_is_on_opengl_es_from_the_next_start() {
        assert_eq!(ANDROID.iter().map(|(n, _)| *n).collect::<Vec<_>>(), ["vulkan", "gl"]);
        assert!(ANDROID.iter().all(|(_, b)| b.bits().count_ones() == 1), "one backend an instance");
        let dir = temp("android");
        let on = |run: &Start| run.start_in(Some(&dir), ANDROID, "1", Ok).unwrap();
        // Vulkan takes the app down at its first start: OpenGL ES from the second on
        assert_eq!(on(&Start::new()), wgpu::Backends::VULKAN);
        for _ in 0..3 {
            excuse(&dir, i64::MAX, 5, 11);
            let run = Start::new();
            assert_eq!(on(&run), wgpu::Backends::GL);
            run.drew();
        }
        // with OpenGL ES crashing as well, the two take turns: neither is given up for good
        for backend in [wgpu::Backends::GL, wgpu::Backends::VULKAN, wgpu::Backends::GL] {
            assert_eq!(on(&Start::new()), backend);
            excuse(&dir, i64::MAX, 5, 11);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_test_build_of_the_same_version_tries_the_first_backend_again() {
        let [old, new] = ["137118c12aabb", "56e4644ffccdd"].map(|c| crate::named_build("0.0.1", Some(c)));
        let record = format!("first trying {old}\n");
        assert_eq!(begin_from(Some(&record), &["first", "second"], &old), 1);
        assert_eq!(begin_from(Some(&record), &["first", "second"], &new), 0);
    }

    #[test]
    fn this_build_s_backends_are_named_apart() {
        assert!(!ORDER.is_empty());
        for (i, (name, backends)) in ORDER.iter().enumerate() {
            assert!(!name.contains(char::is_whitespace) && !backends.is_empty());
            assert!(ORDER.iter().skip(i + 1).all(|(n, b)| n != name && !b.intersects(*backends)));
        }
    }

    #[test]
    fn asking_after_each_frame_costs_next_to_nothing() {
        let dir = temp("cost");
        let run = Start::new();
        assert_eq!(start(&run, Some(&dir), "1", &[]), (vec![1], Ok(1)));
        run.drew();
        let began = std::time::Instant::now();
        for _ in 0..1_000_000 {
            run.drew();
        }
        // a frame has 16 ms: a million asks in under 100 ms is under 0.1 µs each
        let took = began.elapsed();
        assert!(took.as_millis() < 100, "a million asks took {took:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
