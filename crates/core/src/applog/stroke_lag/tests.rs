use std::time::{Duration, Instant};

use super::*;
use crate::{Phase, PointerEvent, PointerKind, Session};

const ABOUT: &str = "pen, \u{201c}Pencil\u{201d} at 12 px";

#[test]
fn a_stroke_s_lag_is_told_from_its_samples_and_frames() {
    let mut lag = StrokeLag::default();
    // a frame before any stroke isn't the stroke's
    lag.gathered(9.0);
    assert_eq!(lag.shown(9.01), None);
    assert_eq!(lag.began(1, ABOUT.to_owned(), 10.0, Duration::ZERO), None);
    lag.taken(1, 10.000, 10.000);
    lag.taken(1, 10.004, 10.004);
    // another pointer's sample isn't the stroke's
    lag.taken(2, 10.005, 10.005);
    lag.gathered(10.010);
    // taken in after the frame was gathered: the next frame's
    lag.taken(1, 10.012, 10.012);
    assert_eq!(lag.shown(10.020), None);
    lag.gathered(10.030);
    assert_eq!(lag.shown(10.040), None);
    // the lift's sample: the line waits for the frame that shows it
    lag.taken(1, 10.045, 10.045);
    assert_eq!(lag.ended(10.050, Duration::from_millis(4)), None);
    lag.gathered(10.055);
    let words = lag.shown(10.065);
    assert_eq!(
        words.as_deref(),
        Some(
            "pen, \u{201c}Pencil\u{201d} at 12 px: 4 samples in 0.05 s; pen to paint 20 ms median, 28 ms p95, 28 ms at \
             most; all of it shown 15 ms after the lift; 3 frames, 10 ms median, 10 ms slowest; at most 2 samples \
             waiting at once, 1.3 a frame; stamps 1.3 ms a frame"
        )
    );
    // told once, and the next stroke starts afresh
    assert_eq!(lag.ended(10.06, Duration::ZERO), None);
    assert_eq!(lag.began(3, "mouse, \u{201c}Pen\u{201d} at 3.5 px".to_owned(), 11.0, Duration::from_millis(4)), None);
    assert_eq!(
        lag.ended(11.0, Duration::from_millis(5)).as_deref(),
        Some(
            "mouse, \u{201c}Pen\u{201d} at 3.5 px: 0 samples in 0.00 s; pen to paint: no sample shown; \
             no frame drawn; at most 0 samples waiting at once; stamps 1.0 ms in all"
        )
    );
}

#[test]
fn a_stroke_ending_with_a_frame_on_its_way_is_told_once_it_is_shown() {
    let mut lag = StrokeLag::default();
    lag.began(1, ABOUT.to_owned(), 0.0, Duration::ZERO);
    lag.taken(1, 0.0, 0.0);
    lag.gathered(0.004);
    assert_eq!(lag.ended(0.006, Duration::ZERO), None);
    let words = lag.shown(0.010).unwrap();
    assert!(words.contains("1 samples in 0.01 s; pen to paint 10 ms median") && words.contains("1 frames"), "{words}");
    // a stroke beginning before the frame came tells the one before it without that frame
    lag.began(1, ABOUT.to_owned(), 1.0, Duration::ZERO);
    lag.taken(1, 1.0, 1.0);
    lag.gathered(1.001);
    assert_eq!(lag.ended(1.002, Duration::ZERO), None);
    let before = lag.began(1, ABOUT.to_owned(), 2.0, Duration::ZERO).unwrap();
    assert!(before.contains("no sample shown; its last 1 samples not seen shown; no frame drawn"), "{before}");
    assert_eq!(lag.shown(2.01), None);
}

/// The pen's own times (Android's): the way to the app and the whole way are told; and a stroke whose
/// paint trails the pen says how long after the lift the last of it showed.
#[test]
fn the_whole_way_from_the_pen_and_what_trails_after_the_lift_are_told() {
    let mut lag = StrokeLag::default();
    lag.began(1, ABOUT.to_owned(), 0.0, Duration::ZERO);
    lag.taken(1, 0.000, 0.004);
    lag.taken(1, 0.008, 0.020);
    assert_eq!(lag.ended(0.020, Duration::ZERO), None);
    lag.gathered(0.021);
    // a sample still waiting when the line is asked for (the app going away) is said so
    let words = lag.shown(0.320).unwrap();
    assert!(
        words.contains(
            "; 4.0 ms median and 12 ms at most before that from the pen to the app, 312 ms median and 320 ms at most the \
             whole way to the frame handed to the screen; all of it shown 300 ms after the lift; "
        ),
        "{words}"
    );
    lag.began(1, ABOUT.to_owned(), 1.0, Duration::ZERO);
    lag.taken(1, 1.0, 1.0);
    assert_eq!(lag.told_now(), None);
    assert_eq!(lag.ended(1.1, Duration::ZERO), None);
    assert!(lag.told_now().unwrap().contains("its last 1 samples not seen shown"));
    assert_eq!(lag.told_now(), None);
}

#[test]
fn percentiles_are_nearest_rank() {
    let mut v = [5.0, 1.0, 4.0, 2.0, 3.0];
    assert_eq!(nearest_rank(&mut v, 50), 3.0);
    assert_eq!(nearest_rank(&mut v, 95), 5.0);
    assert_eq!(nearest_rank(&mut v, 0), 1.0);
    assert_eq!(nearest_rank(&mut [], 50), 0.0);
}

#[test]
fn a_pen_stroke_s_line_tells_its_brush_and_lag() {
    let s = Session::new();
    let _ = crate::applog::told();
    let pen = |phase, x: f32| {
        s.pointer(PointerEvent::new(1, phase, PointerKind::Pen, x, 400.0, 0.6, 0.0, s.now()));
    };
    let frame = || {
        let mut st = s.shared.state.lock();
        s.shared.frame_gathered(&mut st, s.shared.now());
        drop(st);
        s.shared.frame_shown();
    };
    let t = Instant::now();
    pen(Phase::Down, 560.0);
    for i in 1..25 {
        pen(Phase::Move, 560.0 + 4.0 * i as f32);
        if i % 8 == 0 {
            frame();
        }
    }
    pen(Phase::Up, 660.0);
    assert!(!crate::applog::told().iter().any(|l| l.starts_with("stroke: ")));
    frame();
    let wall = t.elapsed().as_secs_f64() * 1000.0;
    let told = crate::applog::told();
    let line = told.iter().find(|l| l.starts_with("stroke: ")).unwrap();
    let tool = s.tool_state();
    assert!(line.starts_with(&format!("stroke: pen, \u{201c}{}\u{201d} at ", tool.sub_tool)), "{line}");
    assert!(line.contains(": 26 samples in "), "{line}");
    assert!(line.contains("; 4 frames, "), "{line}");
    assert!(line.contains("; at most 9 samples waiting at once, 6.5 a frame; stamps "), "{line}");
    // the worst wait is no more than the test took
    let most: f64 = line.split(" ms at most").next().and_then(|a| a.rsplit(", ").next()).unwrap().parse().unwrap();
    assert!(most <= wall + 1.0, "{most} ms of {wall} ms: {line}");
}

#[test]
fn watching_a_stroke_costs_well_under_a_microsecond_a_sample() {
    // the cost check: as the session does it (through the lock, with the stamp clock read per
    // sample and a frame every fourth); the fastest of five strokes (a busy spell slows one)
    let lag = parking_lot::Mutex::new(StrokeLag::default());
    let n = 40_000;
    let mut best = f64::MAX;
    for _ in 0..5 {
        let t = Instant::now();
        lag.lock().began(1, ABOUT.to_owned(), 0.0, Duration::ZERO);
        for i in 0..n {
            let at = f64::from(i) / 240.0;
            let stamps = Instant::now();
            lag.lock().taken(1, at, at);
            std::hint::black_box(stamps.elapsed());
            if i % 4 == 3 {
                lag.lock().gathered(at);
                lag.lock().shown(at + 0.008);
            }
        }
        best = best.min(t.elapsed().as_secs_f64() * 1e6 / f64::from(n));
        std::hint::black_box(lag.lock().ended(f64::from(n) / 240.0, Duration::ZERO));
        std::hint::black_box(lag.lock().told_now());
    }
    eprintln!("watching a stroke: {best:.3} µs a sample");
    assert!(best < 1.0, "{best:.3} µs a sample");
    // the line of a full stroke (every delay and frame kept) is worked out quickly
    let mut full = StrokeLag::default();
    full.began(1, ABOUT.to_owned(), 0.0, Duration::ZERO);
    for i in 0..KEPT_MOST as u32 {
        let at = f64::from(i) / 240.0;
        full.taken(1, at, at);
        full.gathered(at);
        full.shown(at + f64::from(i % 97) / 1000.0);
    }
    let t = Instant::now();
    let words = full.ended(1000.0, Duration::ZERO).unwrap();
    let took = t.elapsed().as_secs_f64() * 1000.0;
    eprintln!("a full stroke's line: {took:.1} ms");
    assert!(took < 100.0 && words.contains("65536 frames"), "{took:.1} ms: {words}");
}
