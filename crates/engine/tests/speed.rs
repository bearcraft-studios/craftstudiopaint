//! How long the default brushes take to paint a stroke on the CPU. Run in release, by hand:
//! `cargo test -p craftstudiopaint-engine --release --test speed -- --ignored --nocapture`.
//! The bound is loose (a slow, busy machine passes); the printed table is the number to watch.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::sync::Arc;
use std::time::Instant;

use craftstudiopaint_engine::area::Fence;
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::paint::StrokePaint;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::stroke::{Sample, StrokeEngine};
use craftstudiopaint_engine::subtool::{AntiOverflow, BrushSettings};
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

/// A one-second zigzag of `s` at 1500 px a second over a canvas of 4000 × 6000, held by `fence`: the
/// milliseconds a frame takes on average and at the most, 60 frames.
fn frames(s: &BrushSettings, fence: Option<Arc<Fence>>) -> (f64, f64) {
    let mut layer = Raster::new(4000, 6000);
    let ink = Rgba::from_rgb_hex(0x203040);
    let mut paint = StrokePaint::new(&layer, s, ink, 1);
    paint.hold(fence);
    let mut e = StrokeEngine::new(s, ink, Rgba::WHITE, 1.0, 1);
    let (mut all, mut most) = (0.0f64, 0.0f64);
    for frame in 0..60 {
        let started = Instant::now();
        for i in 0..12 {
            let k = frame * 12 + i;
            let y = 2500.0
                + ((k / 120) % 2) as f32 * 240.0
                + (k % 120) as f32 * if (k / 120) % 2 == 0 { 2.0 } else { -2.0 };
            let d = e.add(Sample::new(1000.0 + k as f32 * 1.5, y, 0.9, f64::from(k) / 720.0));
            paint.add(&d, &layer);
        }
        paint.flush(&mut layer);
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        all += ms;
        most = most.max(ms);
    }
    (all / 60.0, most)
}

/// What keeping inside the reference layer's lines costs: a 4000 × 6000 canvas of 9000 lines every way, some
/// of them broken, with brushes of several sizes, beside the same brush free and one with a paper texture.
#[test]
#[ignore]
fn a_held_brush_keeps_near_a_textured_ones_frame() {
    let mut lines = Raster::new(4000, 6000);
    let mut h = 7u64;
    let mut unit = || {
        h = h.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
        (h >> 40) as f32 / (1u64 << 24) as f32
    };
    for _ in 0..9000 {
        let (x, y, a) = (unit() * 4000.0, unit() * 6000.0, unit() * std::f32::consts::TAU);
        let (dx, dy) = (a.cos(), a.sin());
        let grey = 0x100 - (unit() * 200.0) as u32;
        for k in 0..(100.0 + unit() * 500.0) as i32 {
            let (px, py) = (x + dx * k as f32, y + dy * k as f32);
            if px >= 0.0 && py >= 0.0 && k % 90 > 3 {
                lines.set_pixel(px as u32, py as u32, [0, 0, 0, 255]);
                lines.set_pixel(px as u32 + 1, py as u32, [0, 0, 0, grey.min(255) as u8]);
            }
        }
    }
    let lines = Arc::new(lines);
    let set = ToolSet::defaults();
    let sketch = &set.tools[set.find("Sketch").expect("tool")];
    let textured = sketch.groups.iter().flat_map(|g| &g.sub_tools).find(|s| s.settings.texture.paper.is_some());
    let textured = &textured.expect("a textured brush").settings;
    println!("{:>6} {:>18} {:>18} {:>18} {:>18}", "size", "pen free", "pen held", "textured free", "textured held");
    let mut slow = Vec::new();
    for size in [16.0, 32.0, 100.0, 300.0, 1000.0] {
        let own = |s: &BrushSettings| {
            let mut s = s.clone();
            s.set_size_px(size);
            s.overflow = AntiOverflow { on: true, ..AntiOverflow::off() };
            s
        };
        let (pen, textured) = (own(&BrushSettings::round(size)), own(textured));
        let fence = |s: &BrushSettings| Some(Arc::new(Fence::new(lines.clone(), &s.overflow)));
        // the best of three, as other work on the machine only ever slows a run down
        let best = |s: &BrushSettings, held: bool| {
            let runs = (0..3).map(|_| frames(s, if held { fence(s) } else { None }));
            runs.fold((f64::MAX, f64::MAX), |a, b| (a.0.min(b.0), a.1.min(b.1)))
        };
        let (a, b, c, d) = (best(&pen, false), best(&pen, true), best(&textured, false), best(&textured, true));
        let two = |v: (f64, f64)| format!("{:.2} / {:.2}", v.0, v.1);
        println!("{size:>6} {:>18} {:>18} {:>18} {:>18}   ms a frame / at most", two(a), two(b), two(c), two(d));
        // held, a brush's frame takes no longer than a free textured one's (2 ms to spare for the least)
        if b.0 > c.0 * 1.5 + 2.0 || d.0 > c.0 * 1.5 + 2.0 {
            slow.push((size, b.0, d.0, c.0));
        }
    }
    assert!(slow.is_empty(), "held brushes slower than a textured one: {slow:?}");
}
