//! The app's log: what the system's log gets, also written to a file in the app's own folder (a
//! run's file, the run before's kept beside it), so a tester can share it from Help › Share Log.
//! It holds times and the app's state only: never a drawing, a file's name or a text typed, and the
//! user's home folder and files' addresses are left out as a line is written ([`private`]).

use std::path::{Path, PathBuf};

use parking_lot::Mutex;

use file::LogFile;

pub(crate) mod actions;
pub(crate) mod device;
pub(crate) mod file;
pub(crate) mod memory_told;
pub(crate) mod native;
pub(crate) mod private;
pub(crate) mod runs;
pub(crate) mod slow_frames;
// (const already: the lint misreads the Android target's thread locals)
#[allow(clippy::missing_const_for_thread_local)]
pub mod stall;
pub(crate) mod stroke_lag;
pub(crate) mod worst;

/// This run's log file, in the folder the app names.
pub const LOG_FILE: &str = "craftstudiopaint.log";
/// The run before's.
pub const PREVIOUS_LOG_FILE: &str = "craftstudiopaint.previous.log";
/// The most a run's log takes, bytes; past it its beginning and its newest lines are kept ([`file`]).
pub const LOG_FILE_MOST: u64 = 8 << 20;
/// The most of each run's log Share Log hands over, bytes (its beginning and its newest lines).
pub const SHARED_MOST: usize = 3 << 20;

/// How much of the run before's log is read for how it ended, bytes (its end).
const RUN_BEFORE_READ: usize = 1 << 20;

/// The line a run's log gets as the app goes to the background.
pub const IN_BACKGROUND: &str = "the app went to the background";
/// The line a run's log gets as another window comes to the front (the desktop): the app runs on, so a
/// run that ends after it didn't end well.
pub const WINDOW_LEFT: &str = "another window is in front";
/// The line a run's log gets as the app closes.
pub const CLOSED: &str = "the app closed";

/// The file the log goes to as well, once its folder is named, with the folder.
static FILE: Mutex<Option<(PathBuf, LogFile)>> = Mutex::new(None);

/// The system's log and the file.
struct AppLogger {
    system: Option<Box<dyn log::Log>>,
}

/// Whether a line is worth logging: information and worse, but the GPU library's own lines only
/// when they are warnings or worse (it says a lot).
fn wanted(metadata: &log::Metadata<'_>) -> bool {
    let target = metadata.target();
    let chatty = target.starts_with("wgpu") || target.starts_with("naga");
    metadata.level() <= if chatty { log::Level::Warn } else { log::Level::Info }
}

/// What the log's file says of a line: the GPU library's words on a GPU that can do less than a
/// browser's as one line with what it lacks, its listing of all the rest left out.
fn in_file<'a>(target: &str, said: &'a str) -> Option<std::borrow::Cow<'a, str>> {
    if target.starts_with("wgpu") {
        if said.starts_with("DownlevelCapabilities") {
            return None;
        }
        if let Some(rest) = said.strip_prefix("Missing downlevel flags: ") {
            let flags = rest.lines().next().unwrap_or("");
            let flags = flags.strip_prefix("DownlevelFlags(").and_then(|f| f.strip_suffix(')')).unwrap_or(flags);
            return Some(format!("the GPU lacks {flags}").into());
        }
    }
    Some(said.into())
}

impl log::Log for AppLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        wanted(metadata)
    }

    fn log(&self, record: &log::Record<'_>) {
        if !wanted(record.metadata()) {
            return;
        }
        if let Some(system) = &self.system {
            system.log(record);
        }
        let args = record.args().to_string();
        let Some(said) = in_file(record.target(), &args) else { return };
        let mut file = FILE.lock();
        if let Some((_, f)) = file.as_mut() {
            let line = format!("{} {} {}: {said}", clock(unix_now_ms()), record.level(), record.target());
            f.line(&private::scrub(&line));
        }
    }

    fn flush(&self) {
        if let Some(system) = &self.system {
            system.flush();
        }
        if let Some((_, f)) = FILE.lock().as_mut() {
            f.flush();
        }
    }
}

/// The log, to `system` (the platform's own: the desktop's standard error, Android's log) and the
/// file once named, with a panic written to it (the platform drops what the standard error says);
/// once a run.
pub fn install(system: Option<Box<dyn log::Log>>) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if log::set_boxed_logger(Box::new(AppLogger { system })).is_ok() {
            log::set_max_level(log::LevelFilter::Info);
        }
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            log::error!(target: "crash", "{}", panic_text(info));
            log::logger().flush();
            before(info);
        }));
    });
}

/// The iPad's: the app's standard error, which a computer it is plugged into shows.
#[cfg(target_os = "ios")]
struct Console;

#[cfg(target_os = "ios")]
impl log::Log for Console {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        eprintln!("{} {}: {}", record.level(), record.target(), record.args());
    }

    fn flush(&self) {}
}

/// The iPad's console as the system's log, under the app's.
#[cfg(target_os = "ios")]
pub(crate) fn init_system_log() {
    install(Some(Box::new(Console)));
}

/// Android's log as the system's (tagged with the app's name), under the app's.
#[cfg(target_os = "android")]
pub(crate) fn init_system_log() {
    let system = android_logger::AndroidLogger::new(
        android_logger::Config::default().with_tag("craftstudiopaint").with_max_level(log::LevelFilter::Info),
    );
    install(Some(Box::new(system)));
}

/// How many of a run's panics are written with the stack that led to them (after those, where
/// and what alone).
const PANICS_WITH_STACK: u32 = 5;

/// A panic's lines for the log: where and what, the thread it was on and how many this run, and
/// for the run's first few the stack that led there.
pub fn panic_text(info: &std::panic::PanicHookInfo<'_>) -> String {
    static PANICS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = PANICS.fetch_add(1, std::sync::atomic::Ordering::Relaxed).saturating_add(1);
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("with no name");
    let mut text = format!("panic: {info}\non the thread {name:?} (panic {n} this run)");
    if n <= PANICS_WITH_STACK {
        text.push_str(&format!("\nthe stack that led there:\n{}", std::backtrace::Backtrace::force_capture()));
        text.push_str(&actions::actions_block());
    }
    text
}

/// Milliseconds since 1970 (UTC).
pub(crate) fn unix_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// The time of day (UTC) of `unix_ms`, to the millisecond: `14:03:07.250`.
pub(crate) fn clock(unix_ms: i64) -> String {
    let ms = unix_ms.rem_euclid(86_400_000);
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// The date (UTC) of `unix_ms`: `2026-11-29`.
pub(crate) fn date(unix_ms: i64) -> String {
    // days since 1970 to the civil calendar's year, month and day
    let z = unix_ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// A number of milliseconds as the log says them: tenths under 10, whole from there.
pub(crate) fn short(ms: f64) -> String {
    if ms < 9.95 { format!("{ms:.1}") } else { format!("{ms:.0}") }
}

/// Writes `text` into the log (information, under `target`); the tests read it back from this
/// thread's list.
pub fn tell(target: &str, text: &str) {
    log::info!(target: target, "{text}");
    #[cfg(test)]
    TOLD.with(|t| t.borrow_mut().push(format!("{target}: {text}")));
}

#[cfg(test)]
thread_local! {
    /// What [`tell`] wrote on this thread (tests).
    static TOLD: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What [`tell`] wrote on this thread since the last call (tests).
#[cfg(test)]
pub(crate) fn told() -> Vec<String> {
    TOLD.with(|t| std::mem::take(&mut *t.borrow_mut()))
}

/// Keeps the log in a file in `dir` (a folder of the app's own) as well, from now on, the run
/// before's kept beside it; whether the file could be made. A second call for the same folder
/// keeps the file it has.
#[uniffi::export]
pub fn set_log_folder(dir: String) -> bool {
    // (the logger itself, if this comes before any session)
    #[cfg(any(target_os = "android", target_os = "ios"))]
    init_system_log();
    let dir = PathBuf::from(dir);
    let mut file = FILE.lock();
    if file.as_ref().is_some_and(|(d, _)| *d == dir) {
        return true;
    }
    match LogFile::open(&dir, LOG_FILE_MOST) {
        Ok(mut f) => {
            let now = unix_now_ms();
            f.line(&format!(
                "{} {} log, {} {} UTC, on {}",
                crate::APP_NAME,
                crate::build_name(),
                date(now),
                clock(now),
                native::system_said()
            ));
            // (a crash in native code writes itself into this file from here on)
            f.watch();
            // how the run before ended, read back from its log when it didn't close as it should
            if let Ok(before) = std::fs::read(dir.join(PREVIOUS_LOG_FILE))
                && let Some(said) = actions::run_before(last_lines(&String::from_utf8_lossy(&before), RUN_BEFORE_READ))
            {
                f.line(&format!("{} INFO app: {said}", clock(now)));
                if said.starts_with(actions::CRASHED) {
                    runs::crashed();
                }
            }
            *file = Some((dir, f));
            true
        }
        Err(e) => {
            drop(file);
            log::warn!("the log file in {} couldn't be made: {e}", dir.display());
            false
        }
    }
}

/// Where this run's log file is, once there is one.
#[uniffi::export]
pub fn log_file_path() -> Option<String> {
    FILE.lock().as_ref().map(|(dir, _)| dir.join(LOG_FILE).to_string_lossy().into_owned())
}

/// The folder the log's files are in, once named.
pub(crate) fn log_folder() -> Option<PathBuf> {
    FILE.lock().as_ref().map(|(dir, _)| dir.clone())
}

/// The name Share Log's file goes by: the app's and this build's (`craftstudiopaint-0.0.1-log.txt`).
#[uniffi::export]
pub fn shared_log_name() -> String {
    shared_log_name_of(&crate::build_name())
}

/// The same for the build named `build`: a test release's name has a comma and spaces, no file's.
fn shared_log_name_of(build: &str) -> String {
    format!("craftstudiopaint-{}-log.txt", build.replace(',', "").replace(['+', ' '], "-"))
}

/// What to tell the person when the log couldn't be made ready to share.
#[uniffi::export]
pub fn share_log_failed() -> String {
    "The log couldn't be made ready to share.".to_owned()
}

/// The app goes to the background (the Android app stopped): the log says so (a run that ends after this ended as the system may end it).
#[uniffi::export]
pub fn log_app_in_background() {
    crate::gpu_start::left();
    worst::tell_worst(IN_BACKGROUND);
    tell("app", IN_BACKGROUND);
    log::logger().flush();
}

/// Another window comes to the front (the desktop): the log says so, and the app runs on.
pub fn log_window_left() {
    worst::tell_worst(WINDOW_LEFT);
    tell("app", WINDOW_LEFT);
    log::logger().flush();
}

/// The app closes as it should: the log says so (the next run reads it as a run that ended well).
#[uniffi::export]
pub fn log_app_closed() {
    crate::gpu_start::left();
    worst::tell_worst(CLOSED);
    tell("app", CLOSED);
    log::logger().flush();
}

/// Writes the log as Share Log hands it over ([`shared_log`]) into the file `to` (its folder
/// made); whether it could.
#[uniffi::export]
pub fn write_log_to_share(to: String) -> bool {
    worst::tell_worst("the log was shared");
    log::logger().flush();
    let Some(dir) = log_folder() else { return false };
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).ok();
    let text = shared_log(&dir, home.as_deref(), unix_now_ms());
    let to = PathBuf::from(to);
    let written = to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&to, text));
    match written {
        Ok(()) => true,
        Err(e) => {
            log::warn!("the log to share couldn't be written: {e}");
            false
        }
    }
}

/// Both runs' logs in `dir` as one text, this run's first, each cut to its last [`SHARED_MOST`]
/// bytes (from a line's start), with `home` (the user's home folder) left out wherever it shows.
pub fn shared_log(dir: &Path, home: Option<&str>, now_ms: i64) -> String {
    let mut text = format!(
        "{}'s log, shared {} {} UTC (version {})\n",
        crate::APP_NAME,
        date(now_ms),
        clock(now_ms),
        crate::build_name()
    );
    let previous = std::fs::read(dir.join(PREVIOUS_LOG_FILE)).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    for (log, title) in [(file::read(dir), "this run"), (previous, "the run before")] {
        text.push_str(&format!("\n== {title} ==\n"));
        match log {
            Some(all) => text.push_str(&file::shortened(&all, SHARED_MOST)),
            None => text.push_str("(none)\n"),
        }
    }
    match home.filter(|h| h.len() > 2) {
        Some(h) => redact(&text, h),
        None => text,
    }
}

/// The end of `text`, at most `most` bytes, from a line's start.
pub(crate) fn last_lines(text: &str, most: usize) -> &str {
    if text.len() <= most {
        return text;
    }
    let mut from = text.len() - most;
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let rest = text.get(from..).unwrap_or("");
    if text.as_bytes().get(from.wrapping_sub(1)) == Some(&b'\n') {
        return rest;
    }
    match rest.find('\n') {
        Some(i) => rest.get(i + 1..).unwrap_or(""),
        None => rest,
    }
}

/// `text` with `home` (written with either slash) put as `~`.
pub(crate) fn redact(text: &str, home: &str) -> String {
    let other = if home.contains('\\') { home.replace('\\', "/") } else { home.replace('/', "\\") };
    text.replace(home, "~").replace(&other, "~")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("csp-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_shared_log_holds_both_runs_with_the_home_folder_left_out() {
        let dir = temp("shared");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(PREVIOUS_LOG_FILE), "before: C:/Users/someone/AppData\n").unwrap();
        std::fs::write(dir.join(LOG_FILE), "now: C:\\Users\\someone\\x\n").unwrap();
        let text = shared_log(&dir, Some("C:\\Users\\someone"), 86_400_000 + 3_600_000);
        let head = format!(
            "{}'s log, shared 1970-01-02 01:00:00.000 UTC (version {})\n",
            crate::APP_NAME,
            crate::build_name()
        );
        assert_eq!(text, format!("{head}\n== this run ==\nnow: ~\\x\n\n== the run before ==\nbefore: ~/AppData\n"));
        std::fs::remove_file(dir.join(PREVIOUS_LOG_FILE)).unwrap();
        assert!(shared_log(&dir, None, 0).ends_with("== the run before ==\n(none)\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_build_is_named_by_its_version_and_commit_in_one_word() {
        let name = crate::named_build("0.0.1", Some("137118c12aabbccddeeff00112233445566778899"));
        assert_eq!(name, "0.0.1+137118c12");
        assert!(!name.contains(char::is_whitespace));
        for unknown in [None, Some(""), Some("137118c"), Some("not a commit at all")] {
            assert_eq!(crate::named_build("0.0.1", unknown), "0.0.1", "{unknown:?}");
        }
        assert!(crate::build_name().starts_with(&crate::core_version()));
    }

    #[test]
    fn a_long_run_is_shared_with_its_beginning_and_its_end() {
        let dir = temp("long");
        std::fs::create_dir_all(&dir).unwrap();
        let long: String = (0..400_000).map(|i| format!("line {i}\n")).collect();
        assert!(long.len() > SHARED_MOST);
        std::fs::write(dir.join(LOG_FILE), long).unwrap();
        let text = shared_log(&dir, None, 0);
        assert!(text.contains("== this run ==\nline 0\n") && text.contains("\nline 399999\n"));
        assert_eq!(text.matches("KB of the log left out here)").count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_gpu_lacks_takes_one_line() {
        let missing = "Missing downlevel flags: DownlevelFlags(SURFACE_VIEW_FORMATS | VIEW_FORMATS)\nThe underlying API or \
                       device in use does not support enough features.";
        assert_eq!(
            in_file("wgpu_core::instance", missing).as_deref(),
            Some("the GPU lacks SURFACE_VIEW_FORMATS | VIEW_FORMATS")
        );
        assert_eq!(in_file("wgpu_core::instance", "DownlevelCapabilities {\n    flags: DownlevelFlags(\n"), None);
        assert_eq!(in_file("wgpu_core::device", "a\nb").as_deref(), Some("a\nb"));
        assert_eq!(in_file("gpu", "Missing downlevel flags: x").as_deref(), Some("Missing downlevel flags: x"));
    }

    #[test]
    fn the_shared_file_s_name_tells_the_app_and_its_version() {
        assert_eq!(shared_log_name(), shared_log_name_of(&crate::build_name()));
        assert_eq!(shared_log_name_of("0.0.1"), "craftstudiopaint-0.0.1-log.txt");
        let test = crate::named_build("0.0.1, test release 1", Some("137118c12aabbccddee"));
        assert_eq!(shared_log_name_of(&test), "craftstudiopaint-0.0.1-test-release-1-137118c12-log.txt");
    }

    #[test]
    fn help_s_share_log_asks_the_app_to_hand_the_log_over() {
        let s = crate::Session::new();
        let _ = s.take_requests();
        s.with_ui(|ui, e, t| ui.act(e, t, crate::ui::Action::ShareLog));
        assert!(matches!(s.take_requests().as_slice(), [crate::UiRequest::ShareLog]));
    }

    #[test]
    fn a_long_log_is_shared_from_a_line_s_start_near_its_end() {
        assert_eq!(last_lines("one\ntwo\nthree\n", 100), "one\ntwo\nthree\n");
        assert_eq!(last_lines("one\ntwo\nthree\n", 8), "three\n");
        assert_eq!(last_lines("é\né\n", 3), "é\n");
    }

    #[test]
    fn times_and_dates_are_told_in_utc() {
        assert_eq!(clock(86_400_000 + 50_827_250), "14:07:07.250");
        assert_eq!(date(1_796_256_000_000), "2026-12-03");
        assert_eq!(date(951_782_400_000), "2000-02-29");
        assert_eq!((short(9.24), short(9.96), short(31.4)), ("9.2".to_owned(), "10".to_owned(), "31".to_owned()));
    }

    #[test]
    fn writing_a_line_costs_microseconds() {
        // the cost check: a line written to the file, the fastest of three rounds (a busy spell
        // slows one round, not all)
        let dir = temp("cost");
        let mut f = LogFile::open(&dir, LOG_FILE_MOST).unwrap();
        let line =
            "12:00:00.000 INFO stroke: pen, \u{201c}Pencil\u{201d} at 12 px: 212 samples in 1.40 s; pen to paint 21 ms";
        let mut best = f64::MAX;
        for _ in 0..3 {
            let t = std::time::Instant::now();
            for _ in 0..2000 {
                f.line(line);
            }
            best = best.min(t.elapsed().as_secs_f64() * 1e6 / 2000.0);
        }
        drop(f);
        eprintln!("a log line: {best:.1} µs");
        assert!(best < 100.0, "a log line took {best:.1} µs");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
