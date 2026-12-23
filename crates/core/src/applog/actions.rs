//! The last things the person did (tools chosen, menu commands, files opened and saved): each
//! written to the log as it happens and kept in a ring of [`ACTIONS_MOST`]. A crash's text says
//! the ring; a run that ended without closing (a crash that left no text) has them read back from
//! its log by the next run. Never a file's name or a drawing: actions' names only.

use std::collections::VecDeque;

use super::{CLOSED, IN_BACKGROUND, clock, tell, unix_now_ms};

/// How many of the last actions a crash's text says.
pub const ACTIONS_MOST: usize = 30;
/// The log's target for an action's line.
const ACTION: &str = "action";

/// How [`run_before`] begins for a run that crashed.
pub(crate) const CRASHED: &str = "the run before crashed";

/// One action: when (ms since 1970), what, and how many times in a row.
type Entry = (i64, String, u32);

#[cfg(not(test))]
static RING: parking_lot::Mutex<VecDeque<Entry>> = parking_lot::Mutex::new(VecDeque::new());

#[cfg(test)]
thread_local! {
    /// The ring, per thread in the tests (so parallel tests don't read each other's).
    static RING: parking_lot::Mutex<VecDeque<Entry>> = const { parking_lot::Mutex::new(VecDeque::new()) };
}

/// Runs `f` on the ring, unless it is held (a crash while it was being changed): never waits.
#[cfg(not(test))]
fn with_ring<T>(f: impl FnOnce(&mut VecDeque<Entry>) -> T) -> Option<T> {
    RING.try_lock().map(|mut r| f(&mut r))
}

#[cfg(test)]
fn with_ring<T>(f: impl FnOnce(&mut VecDeque<Entry>) -> T) -> Option<T> {
    RING.with(|ring| ring.try_lock().map(|mut r| f(&mut r)))
}

/// The person did `what`: written to the log (the same again in a row only counted) and kept.
pub(crate) fn remember(what: &str) {
    let now = unix_now_ms();
    let new = with_ring(|ring| match ring.back_mut() {
        Some((at, last, n)) if last == what => {
            *at = now;
            *n = n.saturating_add(1);
            false
        }
        _ => {
            if ring.len() >= ACTIONS_MOST {
                ring.pop_front();
            }
            ring.push_back((now, what.to_owned(), 1));
            true
        }
    });
    if new.unwrap_or(true) {
        tell(ACTION, what);
    }
}

/// The last thing done, if any (never waits).
pub(crate) fn last() -> Option<String> {
    with_ring(|ring| ring.back().map(|(_, what, _)| what.clone())).flatten()
}

/// The ring for a crash's text: `the last N things the person did, the oldest first:` and one
/// line each (empty when nothing was done yet).
pub(crate) fn actions_block() -> String {
    let lines = with_ring(|ring| {
        ring.iter()
            .map(|(at, what, n)| {
                if *n > 1 { format!("  {} {what} (\u{d7}{n})", clock(*at)) } else { format!("  {} {what}", clock(*at)) }
            })
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    if lines.is_empty() {
        return String::new();
    }
    format!("\nthe last {} things the person did, the oldest first:\n{}", lines.len(), lines.join("\n"))
}

/// What the next run says of the run before, from that run's log: none when it ended as it should
/// (its last word on the app, closing or going to the background, came after its last action or
/// stroke, and no crash in native code is written in it); else that it ended without closing or
/// crashed, with its last [`ACTIONS_MOST`] actions as written.
pub(crate) fn run_before(log: &str) -> Option<String> {
    let action = format!(" {ACTION}: ");
    let mut last_app = None;
    let mut last_doing = None;
    // (a panic the app went on after, or an exception that ended it)
    let mut last_crash = None;
    for (i, line) in log.lines().enumerate() {
        if line.ends_with(&format!(" app: {CLOSED}")) || line.ends_with(&format!(" app: {IN_BACKGROUND}")) {
            last_app = Some(i);
        } else if line.contains(&action) || line.contains(" stroke: ") {
            last_doing = Some(i);
        } else if line.contains(" crash: panic: ") || line.contains(super::runs::UNCAUGHT) {
            last_crash = Some(i);
        }
    }
    // (one the app went on after didn't end it)
    let crash = last_crash.filter(|c| last_doing.is_none_or(|d| d < *c) && last_app.is_none_or(|a| a < *c));
    // (a crash in native code ended the run whatever its last word on the app was)
    let native = log.lines().any(|l| l.contains(super::native::MARK));
    if log.trim().is_empty() || (!native && crash.is_none() && last_app.is_some() && last_app >= last_doing) {
        return None;
    }
    let ended_by = crash.and_then(|c| log.lines().nth(c)).unwrap_or("");
    let uncaught = ended_by.contains(super::runs::UNCAUGHT);
    let crashed = ended_by.contains(" crash: panic: ");
    let mut done: Vec<String> = log
        .lines()
        .filter_map(|l| {
            l.split_once(&action).map(|(head, what)| format!("  {} {what}", head.split(' ').next().unwrap_or("")))
        })
        .collect();
    let from = done.len().saturating_sub(ACTIONS_MOST);
    done.drain(..from);
    let how = if native {
        "crashed in native code (its log says where)"
    } else if crashed {
        "crashed (its log has the panic)"
    } else if uncaught {
        "crashed (its log has the exception)"
    } else {
        "ended without closing"
    };
    if done.is_empty() {
        return Some(format!("the run before {how}; nothing done in it was written"));
    }
    Some(format!(
        "the run before {how}; the last {} things done in it, the oldest first:\n{}",
        done.len(),
        done.join("\n")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept() -> Vec<String> {
        with_ring(|r| r.iter().map(|(_, w, n)| format!("{w} {n}")).collect()).unwrap()
    }

    #[test]
    fn the_ring_keeps_the_last_actions_and_counts_repeats() {
        let _ = crate::applog::told();
        for i in 0..40 {
            remember(&format!("menu: Action {i}"));
        }
        remember("menu: Action 39");
        remember("menu: Action 39");
        let k = kept();
        assert_eq!(k.len(), ACTIONS_MOST);
        assert_eq!(k.first().unwrap(), "menu: Action 10 1");
        assert_eq!(k.last().unwrap(), "menu: Action 39 3");
        // each written once: repeats aren't written again
        let told = crate::applog::told();
        assert_eq!(told.len(), 40);
        assert_eq!(told.last().unwrap(), "action: menu: Action 39");
        let block = actions_block();
        assert!(block.starts_with("\nthe last 30 things the person did, the oldest first:\n  "), "{block}");
        assert!(block.ends_with(" menu: Action 39 (\u{d7}3)"), "{block}");
        assert_eq!(block.lines().count(), 32);
    }

    #[test]
    fn a_crash_with_nothing_done_says_nothing_of_actions() {
        assert_eq!(actions_block(), "");
    }

    #[test]
    fn the_run_before_is_read_back_when_it_ended_without_closing() {
        let ended_well = "10:00:00.000 INFO action: tool: Pen \u{203a} G-pen\n10:00:01.000 INFO stroke: pen, ...\n\
                          10:00:02.000 INFO app: the app went to the background\n";
        assert_eq!(run_before(ended_well), None);
        assert_eq!(run_before(""), None);
        let mut log = String::new();
        for i in 0..35 {
            log.push_str(&format!("10:00:{i:02}.000 INFO action: menu: Cmd(Undo{i})\n"));
        }
        log.push_str("10:01:00.000 INFO app: the app went to the background\n10:02:00.000 INFO stroke: pen, ...\n");
        let said = run_before(&log).unwrap();
        assert!(said.starts_with("the run before ended without closing; the last 30 things done in it, the oldest first:\n  10:00:05.000 menu: Cmd(Undo5)\n"), "{said}");
        assert!(said.ends_with("  10:00:34.000 menu: Cmd(Undo34)"), "{said}");
        let crashed = "10:00:00.000 INFO action: menu: Save\n10:00:01.000 ERROR crash: panic: panicked at x.rs:1:1:\n";
        assert_eq!(
            run_before(crashed).unwrap(),
            "the run before crashed (its log has the panic); the last 1 things done in it, the oldest first:\n  10:00:00.000 menu: Save"
        );
        let uncaught = "10:00:00.000 INFO action: Save\n10:00:01.000 ERROR crash: uncaught on the thread \"main\": x\n";
        assert!(run_before(uncaught).unwrap().starts_with("the run before crashed (its log has the exception); "));
        assert!(
            run_before(crashed).unwrap().starts_with(CRASHED) && run_before(uncaught).unwrap().starts_with(CRASHED)
        );
        assert_eq!(
            run_before("10:00:00.000 INFO stroke: pen\n").unwrap(),
            "the run before ended without closing; nothing done in it was written"
        );
    }

    /// Only a real close (or, on Android, going to the background, after which the system may end the app)
    /// is a clean end; a crash after either is one, and a panic the app went on after isn't.
    #[test]
    fn a_run_s_end_is_told_from_what_came_last_in_its_log() {
        let did = "10:00:00.000 INFO action: Save\n";
        let left = format!("10:00:01.000 INFO app: {}\n", crate::applog::WINDOW_LEFT);
        let away = format!("10:00:02.000 INFO app: {IN_BACKGROUND}\n");
        let closed = format!("10:00:03.000 INFO app: {CLOSED}\n");
        let panic = "10:00:04.000 ERROR crash: panic: panicked at x.rs:1:1:\n";
        let uncaught = "10:00:05.000 ERROR crash: uncaught on the thread \"main\": x\n";
        let native = format!("10:00:06.000 ERROR{} x\n", super::super::native::MARK);
        let said = |parts: &[&str]| run_before(&parts.concat());
        // the desktop: another window in front, then gone without a trace
        assert!(said(&[did, &left]).unwrap().starts_with("the run before ended without closing"));
        assert_eq!(said(&[did, &left, &closed]), None);
        // Android: away, then ended by the system
        assert_eq!(said(&[did, &away]), None);
        // a crash while away, of each kind
        for crash in [panic, uncaught, &native] {
            assert!(said(&[did, &away, crash]).unwrap().starts_with(CRASHED), "{crash}");
        }
        // a panic the app went on after
        assert_eq!(said(&[did, panic, &away]), None);
        assert_eq!(said(&[panic, did, &closed]), None);
        assert!(said(&[panic, did]).unwrap().starts_with("the run before ended without closing"));
    }

    #[test]
    fn losing_the_focus_isn_t_going_to_the_background() {
        let _ = crate::applog::told();
        crate::applog::log_window_left();
        assert_eq!(crate::applog::told().last().unwrap(), "app: another window is in front");
    }

    #[test]
    fn remembering_an_action_costs_microseconds() {
        // the cost check, as menus and tool changes call it (a repeat is counted only; a new one
        // is written to the log too): the fastest of three rounds
        let mut best = (f64::MAX, f64::MAX);
        for _ in 0..3 {
            let t = std::time::Instant::now();
            for _ in 0..10_000 {
                remember("menu: Cmd(Undo)");
            }
            let repeat = t.elapsed().as_secs_f64() * 1e6 / 10_000.0;
            let t = std::time::Instant::now();
            for i in 0..2_000 {
                remember(if i % 2 == 0 { "menu: Cmd(Undo)" } else { "menu: Cmd(Redo)" });
            }
            let new = t.elapsed().as_secs_f64() * 1e6 / 2_000.0;
            best = (best.0.min(repeat), best.1.min(new));
            let _ = crate::applog::told();
        }
        eprintln!("an action: {:.3} µs repeated, {:.3} µs new", best.0, best.1);
        assert!(best.0 < 2.0 && best.1 < 20.0, "{best:?}");
    }

    #[test]
    fn menu_actions_commands_and_tool_changes_are_remembered() {
        let s = crate::Session::new();
        s.with_ui(|ui, e, t| ui.act(e, t, crate::ui::Action::SelectAll));
        s.command(crate::Command::Eraser);
        let k = kept();
        assert!(k.iter().any(|w| w == "SelectAll 1"), "{k:?}");
        assert!(k.iter().any(|w| w == "Cmd(Eraser) 1"), "{k:?}");
        assert!(k.iter().any(|w| w.starts_with("tool: ")), "{k:?}");
    }

    #[test]
    fn a_run_s_log_starts_by_saying_how_the_run_before_ended() {
        let dir = std::env::temp_dir().join(format!("csp-log-before-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(crate::applog::LOG_FILE),
            "10:00:00.000 INFO action: Save
",
        )
        .unwrap();
        assert!(crate::applog::set_log_folder(dir.to_string_lossy().into_owned()));
        let log = std::fs::read_to_string(dir.join(crate::applog::LOG_FILE)).unwrap();
        let second = log.lines().nth(1).unwrap();
        assert!(
            second.ends_with(
                " INFO app: the run before ended without closing; the last 1 things done in it, the oldest first:"
            ),
            "{log}"
        );
        assert!(
            log.ends_with(
                "
  10:00:00.000 Save
"
            ),
            "{log}"
        );
    }
}
