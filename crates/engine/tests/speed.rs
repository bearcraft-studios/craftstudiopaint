//! How long the default brushes take to paint a stroke on the CPU. Run in release, by hand:
//! `cargo test -p craftstudiopaint-engine --release --test speed -- --ignored --nocapture`.
//! The bound is loose (a slow, busy machine passes); the printed table is the number to watch.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::time::Instant;

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::paint::StrokePaint;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::stroke::{Sample, StrokeEngine};
use craftstudiopaint_engine::tools::ToolSet;

/// A 1500-pixel zigzag at 1500 pixels a second, a sample every 2 pixels, pressure rising and
/// falling: (milliseconds painting it, dabs laid).
fn stroke(set: &ToolSet, tool: &str, sub: &str) -> (f64, usize) {
    let t = &set.tools[set.find(tool).expect("tool")];
    let s = &t.groups.iter().flat_map(|g| &g.sub_tools).find(|s| s.name == sub).expect("sub tool").settings;
    let mut layer = Raster::new(2000, 1500);
    // something under the blenders
    let base = ToolSet::defaults();
    let pen = &base.tools[0].groups[0].sub_tools[0].settings;
    let mut ink = StrokePaint::new(&layer, pen, Rgba::from_rgb_hex(0x3366CC), 7);
    let mut e = StrokeEngine::new(pen, Rgba::from_rgb_hex(0x3366CC), Rgba::WHITE, 1.0, 7);
    for i in 0..400 {
        let d = e.add(Sample::new(200.0 + i as f32 * 4.0, 700.0, 1.0, f64::from(i) * 0.002));
        ink.paint(&d, &mut layer);
    }
    let started = Instant::now();
    let mut paint = StrokePaint::new(&layer, s, Rgba::from_rgb_hex(0xCC3322), 1);
    let mut e = StrokeEngine::new(s, Rgba::from_rgb_hex(0xCC3322), Rgba::WHITE, 1.0, 1);
    let mut dabs = 0;
    for i in 0..=750 {
        let x = 250.0 + i as f32 * 2.0;
        let y =
            700.0 + ((i / 75) % 2) as f32 * 150.0 - 75.0 + (i % 75) as f32 * if (i / 75) % 2 == 0 { 2.0 } else { -2.0 };
        let p = 0.3 + 0.7 * (i as f32 / 750.0 * std::f32::consts::PI).sin();
        let d = e.add(Sample::new(x, y, p, f64::from(i) * 2.0 / 1500.0));
        dabs += d.len();
        paint.add(&d, &layer);
        // the layer worked out once a frame: 8 samples of a pen sending 750 a second, 11 ms
        if i % 8 == 7 {
            paint.flush(&mut layer);
        }
    }
    let end = e.finish();
    match &end.redo {
        Some(all) => {
            dabs = all.len();
            paint.redo(all, &mut layer);
        }
        None => {
            dabs += end.more.len();
            paint.paint(&end.more, &mut layer);
        }
    }
    paint.finish(&mut layer);
    (started.elapsed().as_secs_f64() * 1000.0, dabs)
}

#[test]
#[ignore]
fn default_brushes_paint_a_long_stroke_quickly() {
    let set = ToolSet::defaults();
    let cases = [
        ("Pen", "G-pen"),
        ("Pen", "Grainy G-pen"),
        ("Sketch", "Pencil"),
        ("Sketch", "Charcoal"),
        ("Brush", "Round watercolour"),
        ("Brush", "Splatter wash"),
        ("Brush", "Oil paint"),
        ("Brush", "Round blending brush"),
        ("Airbrush", "Soft"),
        ("Airbrush", "Spray"),
        ("Eraser", "Soft"),
        ("Blend", "Blur"),
        ("Blend", "Smudge"),
        ("Decoration", "Leaves"),
    ];
    // a one-second stroke must paint in under a second on a desktop's single thread, save the
    // brushes whose particles are many times the brush's own size (a lower quality for big dabs
    // is still to come)
    let heavy = ["Splatter wash"];
    let mut slow = Vec::new();
    println!("{:<12} {:<22} {:>9} {:>8} {:>10}", "tool", "sub tool", "ms", "dabs", "µs a dab");
    for (tool, sub) in cases {
        // the best of three, as other work on the machine only ever slows a run down
        let (ms, dabs) =
            (0..3).map(|_| stroke(&set, tool, sub)).fold((f64::MAX, 0), |a, b| if b.0 < a.0 { b } else { a });
        println!("{tool:<12} {sub:<22} {ms:>9.1} {dabs:>8} {:>10.1}", ms * 1000.0 / dabs.max(1) as f64);
        let bound = if heavy.contains(&sub) { 4000.0 } else { 1000.0 };
        if ms > bound {
            slow.push((sub, ms));
        }
    }
    assert!(slow.is_empty(), "slower than a one-second stroke: {slow:?}");
}

/// What laying a stroke's line takes (no painting): microseconds a sample with the tail worked out
/// once a frame, over the first and the last thousand of a long stroke's samples.
#[test]
#[ignore]
fn a_sample_takes_as_long_late_in_a_stroke_as_early() {
    let set = ToolSet::defaults();
    let s = &set.tools[set.find("Pen").expect("tool")].groups[0].sub_tools[0].settings;
    let mut late = 0.0;
    for (what, hz, mouse) in
        [("finger 60 Hz", 60.0, false), ("pen 240 Hz", 240.0, false), ("mouse 125 Hz", 125.0, true)]
    {
        let part = |from: usize, to: usize| {
            (0..3)
                .map(|_| {
                    let mut e = StrokeEngine::new(s, Rgba::BLACK, Rgba::WHITE, 1.0, 1);
                    if mouse {
                        e = e.unstabilized();
                    }
                    let mut started = Instant::now();
                    let mut dabs = 0;
                    for i in 0..to {
                        if i == from {
                            started = Instant::now();
                        }
                        let t = i as f64 / hz;
                        let (y, x) = ((t * 12.0) as f32).sin_cos();
                        dabs += e.add(Sample::new(300.0 + 100.0 * x, 300.0 + 100.0 * y, 1.0, t)).len();
                        // a frame every 1/60 s
                        if i % (hz / 60.0) as usize == 0 {
                            dabs += e.tail().len();
                        }
                    }
                    assert!(dabs > 0);
                    started.elapsed().as_secs_f64() * 1e6 / (to - from) as f64
                })
                .fold(f64::MAX, f64::min)
        };
        let (a, b) = (part(0, 1000), part(19_000, 20_000));
        println!("{what:<14} {a:>7.1} µs a sample at the start, {b:>7.1} after 19 000 samples");
        late = b.max(late);
    }
    // a frame is 16 667 µs
    assert!(late < 500.0, "{late} µs a sample");
}
