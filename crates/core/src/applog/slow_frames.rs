//! The canvas's slow frames in the log: a frame taking [`SLOW_FRAME_MS`] or more from working the
//! canvas out to showing it gets a line saying where its time went, the filters (correction
//! layers) and layer effects it worked out, the slowest [`EFFECTS_NAMED`] named, what the app was
//! doing and how hot the device runs. Bounded: the first [`TOLD_FIRST`], then one each
//! [`TOLD_EVERY`] s, each saying how many there were so far.

use std::cmp::Reverse;

use craftstudiopaint_engine::compose::timing::{ComposeTimes, EffectTime};

use super::short;
use super::worst::CanvasAbout;

/// A canvas frame this slow or slower (ms) gets a line.
pub(crate) const SLOW_FRAME_MS: f64 = 50.0;
/// The slow frames told before the bound starts.
pub(crate) const TOLD_FIRST: u64 = 20;
/// Then one slow frame told each this many seconds.
pub(crate) const TOLD_EVERY: f64 = 30.0;
/// The filters and effects named in a line, the slowest first (the rest counted).
pub(crate) const EFFECTS_NAMED: usize = 5;

/// A canvas frame on its way: when working it out began and when it was gathered (seconds on the
/// session's clock), what it was of and what its compositing took.
#[derive(Clone, Debug)]
pub(crate) struct Gathered {
    pub(crate) began: f64,
    pub(crate) gathered: f64,
    pub(crate) about: CanvasAbout,
    pub(crate) compose: ComposeTimes,
    /// What drawing it cost the GPU, counted (none: not drawn yet).
    pub(crate) gpu: Option<craftstudiopaint_gpu::Work>,
}

impl Gathered {
    /// How long the frame took (ms) if it was shown at `shown`.
    pub(crate) fn ms(&self, shown: f64) -> f64 {
        (shown - self.began) * 1000.0
    }

    /// What the app was doing in words: the tool in hand (`tool`: its name and its sub tool's), the
    /// canvas, the filters and effects worked out, and how hot the device runs (as last told).
    pub(crate) fn doing(&self, tool: Option<(String, String)>) -> String {
        let mut words = self.about.words(tool);
        let gpu = self.gpu.as_ref().map(gpu_said);
        for part in [effects_said(&self.compose), gpu, super::device::heat_said()].into_iter().flatten() {
            words.push_str("; ");
            words.push_str(&part);
        }
        words
    }
}

/// The slow frames seen, to tell the log of them without filling it.
#[derive(Debug, Default)]
pub(crate) struct SlowFrames {
    seen: u64,
    told: u64,
    /// When the last was told (seconds on the session's clock).
    last: f64,
}

impl SlowFrames {
    /// A frame took `ms`, shown at `now` (seconds): when it is slow and its line is due, how many
    /// slow frames there were so far (counting it).
    pub(crate) fn due(&mut self, ms: f64, now: f64) -> Option<u64> {
        if ms.is_nan() || ms < SLOW_FRAME_MS {
            return None;
        }
        self.seen += 1;
        if self.told >= TOLD_FIRST && now - self.last < TOLD_EVERY {
            return None;
        }
        self.told += 1;
        self.last = now;
        Some(self.seen)
    }
}

/// `n` tiles in words.
fn tiles(n: usize) -> String {
    if n == 1 { "1 tile".to_owned() } else { format!("{n} tiles") }
}

/// The slow frame's line: `slow frame (3 so far): 84 ms, 61 ms of it working the canvas out (58
/// ms of that compositing, 96 tiles worked out again), 23 ms drawing and showing it; ` then
/// `doing` (see [`Gathered::doing`]). `g` was shown at `shown`, the `seen`th slow frame.
pub(crate) fn slow_line(seen: u64, g: &Gathered, shown: f64, doing: &str) -> String {
    let ms = |secs: f64| short(secs * 1000.0);
    format!(
        "slow frame ({seen} so far): {} ms, {} ms of it working the canvas out ({} ms of that compositing, {} \
         worked out again), {} ms drawing and showing it; {doing}",
        ms(shown - g.began),
        ms(g.gathered - g.began),
        ms(g.compose.took.as_secs_f64()),
        tiles(g.compose.tiles),
        ms(shown - g.gathered),
    )
}

/// A slow frame of the interface: `slow interface (2 so far): 64 ms building its 5210 shapes` (the
/// core's part alone: the app's own drawing of them comes after).
pub(crate) fn slow_interface_line(seen: u64, ms: f64, shapes: usize) -> String {
    format!("slow interface ({seen} so far): {} ms building its {shapes} shapes", short(ms))
}

/// What drawing a frame cost the GPU, counted: `the GPU was sent 12 tiles (192 KB in 2), laid 61440 px of
/// the canvas again (0: only the view moved) and showed it in 4096000 px, 13 passes`. The same counts
/// on every device: a slow frame with small counts is the device's, one with big counts ours.
pub(crate) fn gpu_said(w: &craftstudiopaint_gpu::Work) -> String {
    format!(
        "the GPU was sent {} ({} KB in {}), laid {} px of the canvas again (0: only the view moved) and showed it in {} px, {} passes",
        tiles(w.tiles_sent as usize),
        w.bytes_sent / 1024,
        w.uploads,
        w.composed,
        w.shown,
        w.passes,
    )
}

/// The filters and effects worked out, the slowest [`EFFECTS_NAMED`] named: `filters and effects
/// worked out: Tone Curve on layer "Shadows" 42 ms (96 tiles), ..., and 3 more (0.3 ms)`; none when
/// there were none.
pub(crate) fn effects_said(c: &ComposeTimes) -> Option<String> {
    if c.effects.is_empty() {
        return None;
    }
    let ms = |e: std::time::Duration| short(e.as_secs_f64() * 1000.0);
    let mut sorted: Vec<&EffectTime> = c.effects.iter().collect();
    sorted.sort_by_key(|e| Reverse(e.took));
    let mut parts: Vec<String> = sorted
        .iter()
        .take(EFFECTS_NAMED)
        .map(|e| format!("{} on layer {:?} {} ms ({})", e.what, e.name, ms(e.took), tiles(e.tiles as usize)))
        .collect();
    let rest = sorted.get(EFFECTS_NAMED..).unwrap_or_default();
    if !rest.is_empty() {
        parts.push(format!("and {} more ({} ms)", rest.len(), ms(rest.iter().map(|e| e.took).sum())));
    }
    Some(format!("filters and effects worked out: {}", parts.join(", ")))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use craftstudiopaint_engine::adjust::Correction;

    use super::*;

    fn effect(what: &'static str, layer: u64, name: &str, ms: f64, tiles: u32) -> EffectTime {
        EffectTime { what, layer, name: name.to_owned(), took: Duration::from_secs_f64(ms / 1000.0), tiles }
    }

    fn gathered(effects: Vec<EffectTime>) -> Gathered {
        Gathered {
            began: 10.0,
            gathered: 10.061,
            about: CanvasAbout { width: 2894, height: 4093, layers: 12, zoom: 0.37, stroking: true },
            compose: ComposeTimes { took: Duration::from_micros(58_400), tiles: 96, effects },
            gpu: None,
        }
    }

    #[test]
    fn a_slow_frame_s_line_says_where_its_time_went_and_names_its_filters() {
        let g = gathered(vec![
            effect("Layer color", 1, "Sky", 0.1, 4),
            effect("Tone Curve", 2, "Shadows", 42.0, 96),
            effect("Border effect", 3, "Ink \"2\"", 12.3, 40),
            effect("Tone", 4, "Dots", 2.0, 1),
            effect("Expression color", 5, "Sketch", 0.26, 9),
            effect("Gradient map", 6, "Mood", 1.5, 96),
            effect("Tone", 7, "Dots 2", 0.16, 3),
        ]);
        let tool = Some(("Pen".to_owned(), "G-pen".to_owned()));
        let line = slow_line(3, &g, 10.084, &g.doing(tool));
        assert_eq!(
            line,
            "slow frame (3 so far): 84 ms, 61 ms of it working the canvas out (58 ms of that compositing, 96 tiles \
             worked out again), 23 ms drawing and showing it; Pen \u{203a} G-pen in hand, a stroke under way, a \
             2894\u{d7}4093 px canvas of 12 layers at 37%; filters and effects worked out: Tone Curve on layer \
             \"Shadows\" 42 ms (96 tiles), Border effect on layer \"Ink \\\"2\\\"\" 12 ms (40 tiles), Tone on layer \
             \"Dots\" 2.0 ms (1 tile), Gradient map on layer \"Mood\" 1.5 ms (96 tiles), Expression color on layer \
             \"Sketch\" 0.3 ms (9 tiles), and 2 more (0.3 ms)"
        );
        // none worked out: none said
        let plain = gathered(Vec::new());
        assert!(plain.doing(None).ends_with("layers at 37%"), "{}", plain.doing(None));
        assert_eq!(effects_said(&plain.compose), None);
    }

    #[test]
    fn slow_frames_are_told_first_then_one_each_half_minute() {
        let mut s = SlowFrames::default();
        assert_eq!(s.due(49.9, 0.0), None);
        assert_eq!(s.due(f64::NAN, 0.0), None);
        let told: Vec<u64> = (0..25).filter_map(|i| s.due(50.0, f64::from(i) * 0.1)).collect();
        assert_eq!(told, (1..=20).collect::<Vec<u64>>());
        // past the first twenty: the next told half a minute after the last, counting the ones between
        assert_eq!(s.due(80.0, 1.9 + 29.0), None);
        assert_eq!(s.due(80.0, 1.9 + 30.0), Some(27));
        assert_eq!(s.due(80.0, 1.9 + 31.0), None);
    }

    #[test]
    fn a_session_s_slow_frame_is_told_with_the_filters_it_worked_out() {
        let s = crate::Session::with_canvas(256, 256, 72);
        assert!(s.with_editor(|e| {
            // (what was worked out before it not counted)
            e.flush();
            let _ = e.take_compose_times();
            e.add_correction_layer(Correction::Reverse)
        }));
        let _ = crate::applog::told();
        // a frame that began working the canvas out 200 ms ago (the new correction layer among it)
        {
            let mut st = s.shared.state.lock();
            let began = s.shared.now() - 0.2;
            st.editor.flush();
            s.shared.frame_gathered(&mut st, began);
        }
        s.shared.frame_shown();
        let told = crate::applog::told();
        let line =
            told.iter().find(|l| l.starts_with("frame: slow frame (1 so far): ")).unwrap_or_else(|| panic!("{told:?}"));
        // at least the 200 ms it began before (more when the machine is busy: the flush counts too)
        let ms: f64 = line["frame: slow frame (1 so far): ".len()..].split(" ms,").next().unwrap().parse().unwrap();
        assert!((200.0..60_000.0).contains(&ms), "{line}");
        assert!(line.contains(" ms of that compositing, 16 tiles worked out again), "), "{line}");
        assert!(line.contains(" in hand, a 256\u{d7}256 px canvas of "), "{line}");
        assert!(line.contains("; filters and effects worked out: Reverse Gradient on layer \""), "{line}");
        assert!(line.contains(" ms (16 tiles)"), "{line}");
    }

    /// The cost check: what gathering and showing a frame that isn't slow (nearly every one) now
    /// costs the frame, its compositing's times taken and the slow frames' look included.
    #[test]
    fn a_frame_s_watch_costs_next_to_nothing() {
        let s = crate::Session::with_canvas(256, 256, 72);
        let mut st = s.shared.state.lock();
        st.editor.flush();
        drop(st);
        let mut best = f64::MAX;
        for _ in 0..3 {
            let t = Instant::now();
            for _ in 0..10_000 {
                let mut st = s.shared.state.lock();
                let began = s.shared.now();
                s.shared.frame_gathered(&mut st, began);
                drop(st);
                s.shared.frame_shown();
            }
            best = best.min(t.elapsed().as_secs_f64() * 1e9 / 10_000.0);
        }
        assert!(!crate::applog::told().iter().any(|l| l.starts_with("frame: ")));
        eprintln!("a frame's watch: {best:.0} ns");
        assert!(best < 5000.0, "{best:.0} ns");
    }
}
