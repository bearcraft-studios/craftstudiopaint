//! How hot the device runs and the battery saver, as Android tells them (the desktop tells
//! neither): a line in the log at the start and on each change, and the state as last told at the
//! end of each slow canvas frame's line and slowest moment (the system slows a hot device, and the
//! saver slows the app).

use std::time::{Duration, Instant};

use parking_lot::Mutex;

use super::tell;

/// The change lines told before the bound starts (then one a minute at most).
const LINES_FIRST: u32 = 40;
/// Past [`LINES_FIRST`], the least time between two change lines.
const LINES_EVERY: Duration = Duration::from_secs(60);

/// Android's thermal status (0 to 6) in the log's words, what the system does about it.
pub fn thermal_words(status: i32) -> &'static str {
    match status {
        0 => "none (cool)",
        1 => "light: the system may slow the app a little",
        2 => "moderate: the system slows the app",
        3 => "severe: the system slows the app a lot",
        4 => "critical: the system is about to shut things down",
        5 => "emergency: the system shuts things down",
        6 => "shutdown: the device shuts down now",
        _ => "not known",
    }
}

/// The thermal status in one word: `none`, `light`, `moderate`, `severe`, `critical`,
/// `emergency`, `shutdown` (`not known` past them).
pub fn thermal_word(status: i32) -> &'static str {
    match status {
        0 => "none",
        1 => "light",
        2 => "moderate",
        3 => "severe",
        4 => "critical",
        5 => "emergency",
        6 => "shutdown",
        _ => "not known",
    }
}

/// How hot the device runs and the battery saver, as last told.
struct Heat {
    /// The thermal status and since when (none told yet, as on a computer).
    thermal: Mutex<Option<(i32, Instant)>>,
    /// The battery saver is on (none told yet).
    saver: Mutex<Option<bool>>,
    /// The change lines told, and when the last was.
    lines: Mutex<(u32, Option<Instant>)>,
}

impl Heat {
    const fn new() -> Heat {
        Heat { thermal: Mutex::new(None), saver: Mutex::new(None), lines: Mutex::new((0, None)) }
    }

    /// Whether a change line may be told at `now` (counting it if so).
    fn line_due(&self, now: Instant) -> bool {
        let mut lines = self.lines.lock();
        let (told, last) = *lines;
        if told >= LINES_FIRST && last.is_some_and(|l| now.saturating_duration_since(l) < LINES_EVERY) {
            return false;
        }
        *lines = (told.saturating_add(1), Some(now));
        true
    }
}

#[cfg(not(test))]
static HEAT: Heat = Heat::new();

#[cfg(test)]
thread_local! {
    // (each test thread its own: a test telling them reaches no other test's slow lines)
    static HEAT: Heat = const { Heat::new() };
}

/// `f` on how hot the device runs and the battery saver, as last told.
#[cfg(not(test))]
fn with_heat<R>(f: impl FnOnce(&Heat) -> R) -> R {
    f(&HEAT)
}

/// `f` on how hot the device runs and the battery saver, as this test thread last told them.
#[cfg(test)]
fn with_heat<R>(f: impl FnOnce(&Heat) -> R) -> R {
    HEAT.with(f)
}

/// The line telling the thermal status is `status`: with the one before and how long it lasted
/// (`before`), when it was another. `thermal status 3, severe: the system slows the app a lot
/// (was 0, none, for 95 s)`.
pub(crate) fn thermal_line(status: i32, before: Option<(i32, Duration)>) -> String {
    let mut line = format!("thermal status {status}, {}", thermal_words(status));
    if let Some((was, lasted)) = before.filter(|(was, _)| *was != status) {
        let secs = lasted.as_secs();
        let lasted = if secs < 120 { format!("{secs} s") } else { format!("{} min", secs / 60) };
        line.push_str(&format!(" (was {was}, {}, for {lasted})", thermal_word(was)));
    }
    line
}

/// How hot the device runs is `status` (Android's thermal status, 0 to 6), told at the start and
/// on each change: a line saying it and the one before (none when it is the same again); slow
/// frames say it from now on.
#[uniffi::export]
pub fn log_thermal(status: i32) {
    let now = Instant::now();
    let line = with_heat(|h| {
        let before = {
            let mut kept = h.thermal.lock();
            let before = *kept;
            if before.is_some_and(|(was, _)| was == status) {
                return None;
            }
            *kept = Some((status, now));
            before
        };
        let before = before.map(|(was, since)| (was, now.saturating_duration_since(since)));
        h.line_due(now).then(|| thermal_line(status, before))
    });
    if let Some(line) = line {
        tell("thermal", &line);
    }
}

/// The battery saver is on or off, told at the start and on each change: a line saying it (none
/// when it is the same again); slow frames say it from now on.
#[uniffi::export]
pub fn log_power_save(on: bool) {
    let now = Instant::now();
    let due = with_heat(|h| {
        let was = h.saver.lock().replace(on);
        was != Some(on) && h.line_due(now)
    });
    if due {
        let text = if on { "the battery saver is on: the system may slow the app" } else { "the battery saver is off" };
        tell("power", text);
    }
}

/// How hot the device runs and the battery saver in words, for a slow frame's line: `device:
/// thermal status 2 (moderate), the battery saver on`; none when neither is told or says anything
/// (a computer).
pub(crate) fn heat_words(thermal: Option<i32>, saver: bool) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(status) = thermal {
        parts.push(format!("thermal status {status} ({})", thermal_word(status)));
    }
    if saver {
        parts.push("the battery saver on".to_owned());
    }
    (!parts.is_empty()).then(|| format!("device: {}", parts.join(", ")))
}

/// How hot the device runs and the battery saver now, as last told (see [`heat_words`]); never
/// waits.
pub(crate) fn heat_said() -> Option<String> {
    with_heat(|h| {
        let thermal = h.thermal.try_lock().and_then(|t| t.map(|(status, _)| status));
        let saver = h.saver.try_lock().is_some_and(|s| *s == Some(true));
        heat_words(thermal, saver)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thermal_line_says_the_status_and_the_one_before() {
        assert_eq!(thermal_line(0, None), "thermal status 0, none (cool)");
        assert_eq!(
            thermal_line(3, Some((0, Duration::from_secs(95)))),
            "thermal status 3, severe: the system slows the app a lot (was 0, none, for 95 s)"
        );
        assert_eq!(
            thermal_line(1, Some((2, Duration::from_secs(600)))),
            "thermal status 1, light: the system may slow the app a little (was 2, moderate, for 10 min)"
        );
        assert_eq!(thermal_line(9, None), "thermal status 9, not known");
    }

    #[test]
    fn the_heat_s_words_say_what_was_told() {
        assert_eq!(heat_words(None, false), None);
        assert_eq!(
            heat_words(Some(2), true).as_deref(),
            Some("device: thermal status 2 (moderate), the battery saver on")
        );
        assert_eq!(heat_words(Some(0), false).as_deref(), Some("device: thermal status 0 (none)"));
        assert_eq!(heat_words(None, true).as_deref(), Some("device: the battery saver on"));
    }

    #[test]
    fn changes_are_told_once_and_slow_frames_end_with_the_heat() {
        let _ = crate::applog::told();
        assert_eq!(heat_said(), None);
        log_thermal(0);
        log_thermal(0);
        log_power_save(false);
        log_thermal(2);
        log_power_save(true);
        log_power_save(true);
        let told = crate::applog::told();
        assert_eq!(
            told,
            [
                "thermal: thermal status 0, none (cool)",
                "power: the battery saver is off",
                "thermal: thermal status 2, moderate: the system slows the app (was 0, none, for 0 s)",
                "power: the battery saver is on: the system may slow the app",
            ]
        );
        let heat = "device: thermal status 2 (moderate), the battery saver on";
        assert_eq!(heat_said().as_deref(), Some(heat));
        // a slow canvas frame's line, and the slowest moments, end with it
        let s = crate::Session::with_canvas(256, 256, 72);
        {
            let mut st = s.shared.state.lock();
            let began = s.shared.now() - 900.0;
            st.editor.flush();
            s.shared.frame_gathered(&mut st, began);
        }
        s.shared.frame_shown();
        crate::applog::log_app_in_background();
        let told = crate::applog::told();
        let slow = told.iter().find(|l| l.starts_with("frame: slow frame")).unwrap();
        assert!(slow.ends_with(&format!("; {heat}")), "{slow}");
        let worst = told.iter().find(|l| l.starts_with("worst: ")).unwrap();
        assert!(worst.lines().nth(1).unwrap().ends_with(&format!("; {heat}")), "{worst}");
    }

    #[test]
    fn change_lines_are_bounded() {
        let _ = crate::applog::told();
        for i in 0..100 {
            log_thermal(i % 2);
        }
        assert_eq!(crate::applog::told().len(), LINES_FIRST as usize);
        assert_eq!(heat_said().as_deref(), Some("device: thermal status 1 (light)"));
    }

    /// The cost check: saying the heat (each slow frame's line and slowest moment) is cheap.
    #[test]
    fn saying_the_heat_costs_next_to_nothing() {
        log_thermal(3);
        log_power_save(true);
        let mut best = f64::MAX;
        for _ in 0..3 {
            let t = std::time::Instant::now();
            for _ in 0..10_000 {
                assert!(heat_said().is_some());
            }
            best = best.min(t.elapsed().as_secs_f64() * 1e9 / 10_000.0);
        }
        eprintln!("saying the heat: {best:.0} ns");
        assert!(best < 10_000.0, "{best:.0} ns");
    }
}
