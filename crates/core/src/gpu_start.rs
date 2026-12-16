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
//! background) isn't held against its backend: the record then says "left". Another build begins
//! from the first backend again, so a backend the app moved away from is tried once more in each.
//!
//! `WGPU_BACKEND` names the backends by hand: then no record is read or kept.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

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

/// The backends this build can start on, in the order they are tried, each by the name the record
/// keeps.
pub const ORDER: &[(&str, wgpu::Backends)] = if cfg!(windows) {
    &[("vulkan", wgpu::Backends::VULKAN), ("dx12", wgpu::Backends::DX12)]
} else if cfg!(target_vendor = "apple") {
    &[("metal", wgpu::Backends::METAL)]
} else {
    &[("vulkan", wgpu::Backends::VULKAN)]
};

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

/// A start's backend while it is at risk.
pub(crate) struct Start {
    /// The backend being tried: the record's folder, the backend's name and the build.
    tried: Mutex<Option<(PathBuf, &'static str, String)>>,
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
    /// each try is recorded before it is made. With no `dir` nothing is read or kept. When none
    /// can be made: why the last couldn't, and the record is gone (nothing crashed).
    pub(crate) fn start_in<T, B: Copy>(
        &self,
        dir: Option<&Path>,
        order: &[(&'static str, B)],
        build: &str,
        mut make: impl FnMut(B) -> Result<T, String>,
    ) -> Result<T, String> {
        let names: Vec<&str> = order.iter().map(|(name, _)| *name).collect();
        let record = dir.and_then(|d| std::fs::read_to_string(d.join(RECORD_FILE)).ok());
        let from = begin_from(record.as_deref(), &names, build);
        if let (Some((before, TRYING, of)), Some(now)) = (record.as_deref().and_then(read), names.get(from))
            && of == build
            && names.contains(&before)
        {
            log::warn!(target: "gpu", "the run before stopped while {before} started: this start begins from {now}");
        }
        let mut why = String::from("this build has no graphics backend");
        for step in 0..order.len() {
            let Some(&(name, backend)) = order.get((from + step) % order.len()) else { continue };
            if let Some(dir) = dir {
                keep(dir, name, TRYING, build);
                *self.tried.lock() = Some((dir.to_owned(), name, build.to_owned()));
                self.at_risk.store(true, Ordering::Release);
            }
            match make(backend) {
                Ok(made) => return Ok(made),
                Err(e) => {
                    log::warn!(target: "gpu", "{name} couldn't start: {e}");
                    why = e;
                }
            }
        }
        self.at_risk.store(false, Ordering::Release);
        if let Some((dir, ..)) = self.tried.lock().take() {
            let _ = std::fs::remove_file(dir.join(RECORD_FILE));
        }
        Err(why)
    }

    /// A frame showed: the backend tried is kept from here on (asked after every frame).
    pub(crate) fn drew(&self) {
        if !self.at_risk.load(Ordering::Relaxed) || !self.at_risk.swap(false, Ordering::AcqRel) {
            return;
        }
        if let Some((dir, name, build)) = self.tried.lock().take() {
            keep(&dir, name, DREW, &build);
            log::info!(target: "gpu", "the first frame showed on {name}: the next start begins from it");
        }
    }

    /// The person left before the first frame: the try isn't held against the backend.
    pub(crate) fn left(&self) {
        if !self.at_risk.load(Ordering::Acquire) {
            return;
        }
        if let Some((dir, name, build)) = self.tried.lock().as_ref() {
            keep(dir, name, LEFT, build);
        }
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
    START.start_in(crate::applog::log_folder().as_deref(), ORDER, &crate::build_name(), make)
}

/// The window's frame showed. Call it after every frame: once the backend is kept it costs one
/// load.
pub fn drew() {
    START.drew();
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
