//! The device in a few lines, how the app's last runs ended as Android tells it, a crash of the
//! app's own Kotlin, and whether the run before crashed (the interface then offers its log).

use super::{actions, clock, date, tell};

/// How the app begins the line of a crash in Kotlin (after the time and the level).
pub(crate) const UNCAUGHT: &str = " crash: uncaught ";
/// The most a stack or trace takes in the log, bytes.
const TRACE_MOST: usize = 12 << 10;

/// What Android says of the device, for the log.
#[derive(Clone, Debug, uniffi::Record)]
pub struct LogDevice {
    /// The app's version code and whether it is a debug build.
    pub app: String,
    /// The system's name and version.
    pub system: String,
    pub device: String,
    pub chip: String,
    pub cores: u32,
    /// Bytes: the device's memory, what is free of it, the free storage (0: not told).
    pub memory: u64,
    pub free: u64,
    pub storage: u64,
    pub width: u32,
    pub height: u32,
    pub density: f32,
    pub hz: f32,
}

/// Bytes in words: `930 MB`, `7.1 GB`.
pub(crate) fn size(bytes: u64) -> String {
    let mb = bytes as f64 / f64::from(1 << 20);
    if mb < 1000.0 { format!("{mb:.0} MB") } else { format!("{:.1} GB", mb / 1024.0) }
}

/// The device's line.
#[uniffi::export]
pub fn log_device(d: LogDevice) {
    tell(
        "device",
        &format!(
            "{}; {}; {}, {} cores; memory {}, {} free; storage {} free; screen {}\u{d7}{} px at {:.2} px a unit, {:.0} Hz; {}",
            d.device,
            d.system,
            d.chip,
            d.cores,
            size(d.memory),
            size(d.free),
            size(d.storage),
            d.width,
            d.height,
            d.density,
            d.hz,
            d.app
        ),
    );
}

/// Something of the platform's part failed: `what` was being done (never a file's name) and the
/// system's words for it.
#[uniffi::export]
pub fn log_problem(what: String, text: String) {
    log::warn!(target: "problem", "{what}: {}{}", reasons(&text), cut(&text, TRACE_MOST));
}

/// What a report too long for the log says of why the app ended, wherever in it that stands: it comes
/// first, so that it isn't cut off with the rest.
fn reasons(report: &str) -> String {
    const WHY: [&str; 8] = [
        "terminationReason",
        "exceptionType",
        "exceptionCode",
        "signal",
        "exceptionReason",
        "hangDuration",
        "virtualMemoryRegionInfo",
        "appBuildVersion",
    ];
    fn look(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::Object(o) => {
                for (k, v) in o {
                    if WHY.contains(&k.as_str()) {
                        let line = format!("{k} {v}");
                        if !out.contains(&line) {
                            out.push(line);
                        }
                    } else {
                        look(v, out);
                    }
                }
            }
            serde_json::Value::Array(a) => a.iter().for_each(|v| look(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    if report.len() > TRACE_MOST
        && let Ok(v) = serde_json::from_str(report)
    {
        look(&v, &mut out);
    }
    if out.is_empty() { String::new() } else { format!("[{}]\n", cut(&out.join("; "), TRACE_MOST / 4)) }
}

/// An exception nothing caught ends the app: its thread and stack, with the last things done.
#[uniffi::export]
pub fn log_uncaught(thread: String, stack: String) {
    log::error!(target: "crash", "uncaught on the thread {thread:?}: {}{}", cut(stack.trim_end(), TRACE_MOST), actions::actions_block());
    log::logger().flush();
}

/// `text`'s first `most` bytes, to a line's end.
fn cut(text: &str, most: usize) -> &str {
    if text.len() <= most {
        return text;
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let kept = text.get(..end).unwrap_or("");
    kept.rfind('\n').and_then(|i| kept.get(..i)).unwrap_or(kept)
}

/// How a run of the app ended, as Android keeps it (its `ApplicationExitInfo`).
#[derive(Clone, Debug, uniffi::Record)]
pub struct RunExit {
    pub at_ms: i64,
    pub reason: i32,
    pub status: i32,
    pub importance: i32,
    /// The memory it held, KB (0: not told).
    pub rss_kb: u64,
    pub description: String,
    /// The system's trace of a run that stopped answering, if it kept one.
    pub trace: Option<String>,
}

/// The app's last runs' ends (the newest first), a line each.
#[uniffi::export]
pub fn log_last_runs(runs: Vec<RunExit>) {
    for (i, r) in runs.iter().enumerate() {
        tell("runs", &exit_line(i == 0, r));
    }
}

fn exit_line(newest: bool, r: &RunExit) -> String {
    let which = if newest { "the run before" } else { "an earlier run" };
    let mut line = format!(
        "the system says {which} ended {} {} UTC: {} (reason {}, status {}), {}",
        date(r.at_ms),
        clock(r.at_ms),
        reason_words(r.reason),
        r.reason,
        r.status,
        importance_words(r.importance)
    );
    if r.rss_kb > 0 {
        line.push_str(&format!(", holding {}", size(r.rss_kb << 10)));
    }
    // (what an intent carried may name a file)
    let said = r.description.split(" dat=").next().unwrap_or("").trim();
    if !said.is_empty() {
        line.push_str(&format!(": {said}"));
    }
    if let Some(stack) = r.trace.as_deref().and_then(main_stack) {
        line.push_str(&format!("\nits main thread then:\n{stack}"));
    }
    line
}

/// The main thread's part of the system's trace of all threads.
fn main_stack(trace: &str) -> Option<&str> {
    let from = trace.find("\"main\" ")?;
    let rest = trace.get(from..)?;
    let end = rest.find("\n\n").unwrap_or(rest.len());
    rest.get(..end).map(|s| cut(s, TRACE_MOST))
}

/// `ApplicationExitInfo`'s reasons in words.
fn reason_words(reason: i32) -> &'static str {
    match reason {
        1 => "it ended itself",
        2 => "a signal ended it",
        3 => "the system ended it, short of memory",
        4 => "it crashed in Kotlin or Java",
        5 => "it crashed in native code",
        6 => "it stopped answering",
        7 => "it failed to start",
        8 => "a permission was changed",
        9 => "the system ended it for taking too much",
        10 => "it was ended on request",
        11 => "it was stopped by hand",
        12 => "something it needs ended",
        13 => "the system ended it for another reason",
        14 => "the system froze it",
        15 => "the app was turned off or on",
        16 => "the app was updated",
        _ => "not known why",
    }
}

/// How much the app mattered to the system then (`RunningAppProcessInfo`) in words.
fn importance_words(importance: i32) -> &'static str {
    match importance {
        ..=100 => "in front",
        101..=230 => "in sight",
        231..=325 => "at work out of sight",
        _ => "in the background",
    }
}

#[cfg(not(test))]
static CRASHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    /// Per thread in the tests (so parallel tests don't read each other's).
    static CRASHED: std::sync::atomic::AtomicBool = const { std::sync::atomic::AtomicBool::new(false) };
}

/// `f` on whether the run before crashed.
fn with_crashed<T>(f: impl FnOnce(&std::sync::atomic::AtomicBool) -> T) -> T {
    #[cfg(not(test))]
    return f(&CRASHED);
    #[cfg(test)]
    CRASHED.with(f)
}

/// The run before crashed (its log or the system says so).
pub(crate) fn crashed() {
    with_crashed(|c| c.store(true, std::sync::atomic::Ordering::Relaxed));
}

/// Android's `reason` for the run before's end: a crash or the app not answering.
pub(crate) fn ended_with(reason: i32) {
    if matches!(reason, 4..=6) {
        crashed();
    }
}

/// Whether the run before crashed; asked once (the log is offered once).
pub(crate) fn take_crashed() -> bool {
    with_crashed(|c| c.swap(false, std::sync::atomic::Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exit(reason: i32, trace: Option<&str>) -> RunExit {
        RunExit {
            at_ms: 86_400_000,
            reason,
            status: 0,
            importance: 100,
            rss_kb: 950 << 10,
            description: "ANR Broadcast of Intent { act=VIEW dat=content://x/My Secret.clip }".to_owned(),
            trace: trace.map(str::to_owned),
        }
    }

    #[test]
    fn a_run_s_end_is_told_with_its_reason_memory_and_main_thread() {
        let trace = "DALVIK THREADS:\n\"main\" prio=5 Blocked\n  at a.b.c\n\n\"other\" prio=5\n  at d.e.f\n";
        let _ = crate::applog::told();
        log_last_runs(vec![exit(6, Some(trace)), exit(3, None)]);
        let told = crate::applog::told();
        assert_eq!(
            told[0],
            "runs: the system says the run before ended 1970-01-02 00:00:00.000 UTC: it stopped answering (reason 6, \
             status 0), in front, holding 950 MB: ANR Broadcast of Intent { act=VIEW\nits main thread then:\n\"main\" \
             prio=5 Blocked\n  at a.b.c"
        );
        assert!(told[1].contains("an earlier run ended") && told[1].contains("short of memory"), "{told:?}");
    }

    #[test]
    fn only_a_crash_or_a_freeze_has_the_log_offered_and_once() {
        for (reason, offered) in [(3, false), (4, true), (5, true), (6, true), (10, false), (11, false)] {
            ended_with(reason);
            assert_eq!(take_crashed(), offered, "{reason}");
            assert!(!take_crashed());
        }
    }

    #[test]
    fn a_long_report_s_reason_comes_before_what_is_cut() {
        let frames = "{\"offset\":1},".repeat(2000);
        let report = format!(
            "{{\"crashDiagnostics\":[{{\"callStackTree\":[{frames}{{}}],\"diagnosticMetaData\":{{\"signal\":9,\
             \"terminationReason\":\"watchdog 0x8BADF00D\",\"exceptionType\":10,\"regionFormat\":\"XX\"}}}}]}}"
        );
        assert!(!cut(&report, TRACE_MOST).contains("8BADF00D"), "cut off");
        let said = reasons(&report);
        assert!(said.contains("watchdog 0x8BADF00D") && said.contains("signal 9") && said.contains("exceptionType 10"));
        assert!(!said.contains("XX"), "{said}");
        // a report that is kept whole, or isn't one, has nothing before it
        assert!(reasons("{\"signal\":9}").is_empty() && reasons(&"x".repeat(TRACE_MOST * 2)).is_empty());
    }

    #[test]
    fn long_stacks_are_cut_at_a_line() {
        assert_eq!(cut("one\ntwo\nthree", 9), "one\ntwo");
        assert_eq!(cut("one", 9), "one");
        assert_eq!((size(950 << 20), size(7 << 30)), ("950 MB".to_owned(), "7.0 GB".to_owned()));
    }
}
