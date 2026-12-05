//! The run's slowest moments: the [`WORST_MOST`] slowest canvas frames so far, each with what the
//! app was doing, told as the app goes to the background, closes, or its log is shared (when a
//! new one came since they were last told). What the app was doing is put in words only for a
//! frame that makes the list.

use super::{clock, short, tell, unix_now_ms};

/// How many of the slowest moments are kept and told.
pub const WORST_MOST: usize = 5;

/// What a canvas frame was of, taken as it is gathered: plain numbers, cheap every frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct CanvasAbout {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) layers: usize,
    pub(crate) zoom: f32,
    pub(crate) stroking: bool,
}

impl CanvasAbout {
    /// The words for the frame, with the tool in hand (`tool`: its name and its sub tool's, when
    /// the session could be read without waiting).
    pub(crate) fn words(&self, tool: Option<(String, String)>) -> String {
        let tool = match tool {
            Some((t, s)) => format!("{t} \u{203a} {s} in hand"),
            None => "the tool in hand unknown".to_owned(),
        };
        let stroke = if self.stroking { ", a stroke under way" } else { "" };
        format!(
            "{tool}{stroke}, a {}\u{d7}{} px canvas of {} layers at {}%",
            self.width,
            self.height,
            self.layers,
            short(f64::from(self.zoom) * 100.0)
        )
    }
}

/// One slow moment: how long, when (ms since 1970), what kind and what the app was doing.
struct Moment {
    ms: f32,
    at: i64,
    what: String,
}

#[derive(Default)]
struct Worst {
    /// The slowest first.
    kept: Vec<Moment>,
    /// A moment came since they were last told.
    new: bool,
}

#[cfg(not(test))]
static WORST: parking_lot::Mutex<Worst> = parking_lot::Mutex::new(Worst { kept: Vec::new(), new: false });

#[cfg(test)]
thread_local! {
    /// Per thread in the tests (so parallel tests don't read each other's).
    static WORST: parking_lot::Mutex<Worst> = const { parking_lot::Mutex::new(Worst { kept: Vec::new(), new: false }) };
}

#[cfg(not(test))]
fn with_worst<T>(f: impl FnOnce(&mut Worst) -> T) -> Option<T> {
    WORST.try_lock().map(|mut w| f(&mut w))
}

#[cfg(test)]
fn with_worst<T>(f: impl FnOnce(&mut Worst) -> T) -> Option<T> {
    WORST.with(|w| w.try_lock().map(|mut w| f(&mut w)))
}

/// A canvas frame took `ms`: kept if it is among the slowest so far, with `doing` (only then
/// asked) saying what the app was doing.
pub(crate) fn offer(ms: f32, doing: impl FnOnce() -> String) {
    if !ms.is_finite() {
        return;
    }
    with_worst(|w| {
        if w.kept.len() >= WORST_MOST && w.kept.last().is_some_and(|m| m.ms >= ms) {
            return;
        }
        let at = w.kept.iter().position(|m| m.ms < ms).unwrap_or(w.kept.len());
        w.kept.insert(at, Moment { ms, at: unix_now_ms(), what: format!("a canvas frame: {}", doing()) });
        w.kept.truncate(WORST_MOST);
        w.new = true;
    });
}

/// Tells the slowest moments (`why`: what the app did), if one came since they were last told.
pub(crate) fn tell_worst(why: &str) {
    let text = with_worst(|w| {
        if !std::mem::take(&mut w.new) {
            return None;
        }
        let lines: Vec<String> =
            w.kept.iter().map(|m| format!("  {} ms at {}, {}", short(f64::from(m.ms)), clock(m.at), m.what)).collect();
        Some(format!(
            "the {} slowest moments so far this run, the slowest first ({why}):\n{}",
            lines.len(),
            lines.join("\n")
        ))
    })
    .flatten();
    if let Some(t) = text {
        tell("worst", &t);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::{Phase, PointerEvent, PointerKind, Session};

    fn about() -> CanvasAbout {
        CanvasAbout { width: 2894, height: 4093, layers: 12, zoom: 0.37, stroking: true }
    }

    #[test]
    fn the_slowest_moments_are_kept_in_order_and_told_once() {
        let _ = crate::applog::told();
        for ms in [20.0, 900.0, 5.0, 40.0, 70.0, 300.0, 1.0] {
            offer(ms, || format!("{ms} ms frame"));
        }
        // past the fifth slowest: not even put in words
        offer(10.0, unreachable_words);
        tell_worst("the app went to the background");
        let told = crate::applog::told();
        assert_eq!(told.len(), 1);
        let t = told.first().unwrap();
        let lines: Vec<&str> = t.lines().collect();
        assert_eq!(
            *lines.first().unwrap(),
            "worst: the 5 slowest moments so far this run, the slowest first (the app went to the background):"
        );
        let ms: Vec<&str> = lines.iter().skip(1).map(|l| l.trim_start().split(' ').next().unwrap()).collect();
        assert_eq!(ms, ["900", "300", "70", "40", "20"]);
        assert!(lines.get(1).unwrap().ends_with(", a canvas frame: 900 ms frame"), "{t}");
        // nothing new: nothing told
        tell_worst("the app closed");
        assert!(crate::applog::told().is_empty());
    }

    fn unreachable_words() -> String {
        panic!("a frame not among the slowest was put in words")
    }

    #[test]
    fn a_frame_s_words_say_the_tool_and_the_canvas() {
        assert_eq!(
            about().words(Some(("Pen".to_owned(), "G-pen".to_owned()))),
            "Pen \u{203a} G-pen in hand, a stroke under way, a 2894\u{d7}4093 px canvas of 12 layers at 37%"
        );
        let idle = CanvasAbout { stroking: false, zoom: 0.051, ..about() };
        assert_eq!(idle.words(None), "the tool in hand unknown, a 2894\u{d7}4093 px canvas of 12 layers at 5.1%");
    }

    #[test]
    fn a_session_s_frames_are_offered_with_what_it_was_doing() {
        let s = Session::new();
        let _ = crate::applog::told();
        s.pointer(PointerEvent::new(1, Phase::Down, PointerKind::Pen, 560.0, 400.0, 0.5, 0.0, s.now()));
        {
            let mut st = s.shared.state.lock();
            s.shared.frame_gathered(&mut st, s.shared.now());
        }
        s.shared.frame_shown();
        s.pointer(PointerEvent::new(1, Phase::Up, PointerKind::Pen, 600.0, 400.0, 0.5, 0.0, s.now()));
        crate::applog::log_app_in_background();
        let told = crate::applog::told();
        let t = told.iter().find(|l| l.starts_with("worst: ")).unwrap();
        let tool = s.tool_state();
        assert!(
            t.contains(&format!(
                ", a canvas frame: {} \u{203a} {} in hand, a stroke under way, a ",
                tool.tool, tool.sub_tool
            )),
            "{t}"
        );
        assert!(t.contains(" layers at "), "{t}");
    }

    #[test]
    fn offering_a_frame_costs_well_under_a_microsecond() {
        // the cost check, per frame once the list is full (the usual case): the fastest of three
        for ms in [100.0, 90.0, 80.0, 70.0, 60.0] {
            offer(ms, String::new);
        }
        let mut best = f64::MAX;
        for _ in 0..3 {
            let t = Instant::now();
            for i in 0..100_000 {
                offer((i % 50) as f32, || about().words(None));
            }
            best = best.min(t.elapsed().as_secs_f64() * 1e9 / 100_000.0);
        }
        eprintln!("offering a frame: {best:.0} ns");
        assert!(best < 1000.0, "{best:.0} ns");
    }
}
