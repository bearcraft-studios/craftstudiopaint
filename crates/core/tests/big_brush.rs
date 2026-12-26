//! Drawing with large brushes, replayed as a pen draws: samples at 240 Hz along a quick stroke, taken in
//! by the session as they come due on the clock, a frame drawn and waited for after each 60th of a second.
//! What counts is what the hand sees: how much of the pen's way isn't shown when it lifts, how long until
//! all of it is, and the longest frame. A frame's work alone hides what is still waiting to be laid.
//!
//! `RAYON_NUM_THREADS=4 cargo test --release -p craftstudiopaint-core --test big_brush -- --ignored --nocapture`
//! prints the table. `BIG_BRUSH` narrows it (words of a brush's name, a size, a canvas: "Soft 2000 5000x7000").

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use craftstudiopaint_core::engine::document::Document;
use craftstudiopaint_core::engine::raster::{TILE, Tile, next_version};
use craftstudiopaint_core::gpu::{Gpu, Renderer, wgpu};
use craftstudiopaint_core::{Editor, Phase, PointerEvent, PointerKind, Session};

const SCREEN: (u32, u32) = (1920, 1080);
/// How long the pen is down, seconds: down the page in an S, half a screen's height and more a second.
const PEN: f64 = 1.5;
/// Past this long after the pen lifted a stroke is given up on.
const GIVEN_UP: f64 = 15.0;
const HZ: f64 = 240.0;
const FRAME: Duration = Duration::from_micros(16_667);

/// A brush of each kind that is laid another way: the kind, its tool and its sub tool.
const KINDS: [(&str, &str, &str); 12] = [
    ("hard pen", "Pen", "G-pen"),
    ("marker", "Pen", "Fineliner"),
    ("soft airbrush", "Airbrush", "Soft"),
    ("pencil", "Sketch", "Pencil"),
    ("charcoal", "Sketch", "Charcoal"),
    ("watercolour", "Brush", "Round watercolour"),
    ("blending", "Brush", "Round blending brush"),
    ("wet-in-wet", "Brush", "Wet-in-wet"),
    ("dual brush", "Brush", "Bleeding ink"),
    ("spray", "Airbrush", "Spray"),
    ("eraser", "Eraser", "Soft"),
    ("blur", "Blend", "Blur"),
];

struct Show {
    gpu: Gpu,
    renderer: Renderer,
    target: wgpu::Texture,
}

fn show() -> Option<Show> {
    let gpu = match Gpu::headless() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return None;
        }
    };
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screen"),
        size: wgpu::Extent3d { width: SCREEN.0, height: SCREEN.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let renderer = Renderer::new(&gpu.device, format);
    Some(Show { gpu, renderer, target })
}

/// A page of two painted layers, the upper one (chosen) half see-through paint all over, so that the
/// blenders and the eraser have something to work on.
fn page(width: u32, height: u32) -> Document {
    let mut doc = Document::new(width, height, 600);
    while doc.raster_count() < 2 {
        doc.add_layer();
    }
    let ids: Vec<_> = doc.all().iter().map(|l| l.id).collect();
    for (k, id) in ids.into_iter().enumerate() {
        let k = k as u32;
        // (sixteen tiles standing at many places: a page's own tiles are each its own)
        let made: Vec<Vec<u8>> = (0..16u32)
            .map(|n| {
                (0..TILE * TILE)
                    .flat_map(|i| {
                        let (x, y) = (n * 7 + i % TILE, n * 13 + i / TILE);
                        let a = 90 + ((x * 3 + y * 5 + k * 37) & 127);
                        [(k * 90 + 60) * a / 255, (x * 2) % 256 * a / 255, (200 - k * 70) * a / 255, a].map(|v| v as u8)
                    })
                    .collect()
            })
            .collect();
        let pixels = &mut doc.layer_mut(id).unwrap().pixels;
        let (cols, rows) = pixels.grid();
        for ty in 0..rows {
            for tx in 0..cols {
                let px = made[((tx * 5 + ty * 3) % 16) as usize].clone().into_boxed_slice();
                pixels.set_tile(tx, ty, Some(Arc::new(Tile { px: px.into(), version: next_version() })));
            }
        }
    }
    doc
}

fn choose(e: &mut Editor, tool: &str, sub: &str, size: f32) {
    let set = e.tools_mut();
    let t = set.find(tool).expect("the tool");
    set.select_tool(t);
    let at = set
        .tool()
        .unwrap()
        .groups
        .iter()
        .enumerate()
        .find_map(|(g, group)| group.sub_tools.iter().position(|s| s.name == sub).map(|s| (g, s)));
    let (g, s) = at.expect("the sub tool");
    set.select_group(g);
    set.select_sub_tool(s);
    let s = set.settings_mut();
    s.set_size_px(size);
    s.correction.stabilization = s.correction.stabilization.max(15);
}

struct Row {
    /// The pen's way not shown yet when it lifted, seconds of it, and until all of it was.
    behind: f64,
    until: f64,
    longest: f64,
    frames: usize,
    /// The pen's and the frames' work, seconds.
    pen: f64,
    drawn: f64,
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// One stroke of `secs` seconds over `s`'s canvas, the canvas fitted to the window (none: given up on).
fn replay(s: &Session, show: &mut Show, secs: f64) -> Option<Row> {
    let map = s.view_map();
    let c = s.canvas_size();
    let (cx, cy) = (c.width as f32 / 2.0 * map[0] + map[4], c.height as f32 / 2.0 * map[3] + map[5]);
    let (rx, ry) = (c.width as f32 * map[0] * 0.38, c.height as f32 * map[3] * 0.38);
    let at = |t: f64| {
        let k = (t / secs) as f32 * std::f32::consts::PI;
        (cx + rx * (k * 2.0).sin(), cy - ry * k.cos(), 0.35 + 0.6 * (k * 3.1).sin().abs())
    };
    let n = (secs * HZ) as usize;
    let clock = s.now();
    let mut draw = || {
        let view = show.target.create_view(&wgpu::TextureViewDescriptor::default());
        let commands = s.render(&mut show.renderer, &show.gpu.device, &show.gpu.queue, &view, SCREEN);
        show.gpu.queue.submit([commands]);
        show.gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        s.frame_shown();
    };
    let start = Instant::now();
    let (mut next, mut lifted) = (0, false);
    let mut row = Row { behind: secs, until: 0.0, longest: 0.0, frames: 0, pen: 0.0, drawn: 0.0 };
    let mut due = Duration::ZERO;
    loop {
        let began = Instant::now();
        let now = start.elapsed().as_secs_f64();
        let mut taken = None;
        while next <= n && next as f64 / HZ <= now {
            let t = next as f64 / HZ;
            let (x, y, p) = at(t);
            let phase = if next == 0 { Phase::Down } else { Phase::Move };
            s.pointer(PointerEvent::new(9, phase, PointerKind::Pen, x, y, p, 0.0, clock + t));
            taken = Some(t);
            next += 1;
            if start.elapsed().as_secs_f64() > secs + GIVEN_UP {
                return None;
            }
        }
        if next > n && !lifted {
            let (x, y, _) = at(secs);
            s.pointer(PointerEvent::new(9, Phase::Up, PointerKind::Pen, x, y, 0.0, 0.0, clock + secs));
            lifted = true;
        }
        row.pen += ms(began);
        let drawing = Instant::now();
        draw();
        row.drawn += ms(drawing);
        row.frames += 1;
        row.longest = row.longest.max(ms(began));
        let shown = start.elapsed().as_secs_f64();
        if shown <= secs
            && let Some(t) = taken
        {
            row.behind = secs - t;
        }
        if lifted {
            row.until = shown - secs;
            return Some(row);
        }
        // the next frame at the screen's next beat
        due += FRAME;
        while due < start.elapsed() {
            due += FRAME;
        }
        std::thread::sleep(due - start.elapsed());
    }
}

#[test]
#[ignore = "timed: minutes long, run in release"]
fn large_brushes_timed() {
    let Some(mut show) = show() else { return };
    let want = std::env::var("BIG_BRUSH").unwrap_or_default();
    let wants: Vec<&str> = want.split('+').filter(|w| !w.is_empty()).collect();
    let runs: usize = std::env::var("BIG_BRUSH_RUNS").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    println!(
        "{:<14} {:>5} {:>10} | {:>12} {:>12} {:>10} {:>7} {:>9} {:>9}",
        "brush", "px", "canvas", "behind at up", "until shown", "longest", "frames", "pen ms/s", "frame ms"
    );
    for (w, h) in [(5000u32, 7000u32), (2894, 4093), (1600, 1200)] {
        let doc = page(w, h);
        for (kind, tool, sub) in KINDS {
            let mut lost = false;
            for size in [300.0f32, 700.0, 1500.0, 2000.0] {
                // (a small page is no place for the largest)
                if size > w.min(h) as f32 * 0.8 {
                    continue;
                }
                let name = format!("{kind} {size} {w}x{h}");
                if !wants.is_empty() && !wants.iter().any(|w| w.split(' ').all(|p| name.contains(p))) {
                    continue;
                }
                let place = format!("{w}x{h}");
                if lost {
                    println!("{kind:<14} {size:>5} {place:>10} | (given up on: the size before was)");
                    continue;
                }
                let mut best: Option<Row> = None;
                for _ in 0..runs {
                    let s = Session::with_canvas(w, h, 600);
                    s.with_editor(|e| {
                        *e = Editor::new(doc.clone());
                        choose(e, tool, sub, size);
                    });
                    s.set_viewport(SCREEN.0 as f32, SCREEN.1 as f32, 1.0, 0.0, 0.0, 0.0, 0.0);
                    show.renderer.invalidate();
                    // (the first frame lays the whole canvas: not the stroke's)
                    let view = show.target.create_view(&wgpu::TextureViewDescriptor::default());
                    let c = s.render(&mut show.renderer, &show.gpu.device, &show.gpu.queue, &view, SCREEN);
                    show.gpu.queue.submit([c]);
                    show.gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                    let Some(row) = replay(&s, &mut show, PEN) else { break };
                    if best.as_ref().is_none_or(|b| row.until < b.until) {
                        best = Some(row);
                    }
                }
                let Some(r) = best else {
                    println!("{kind:<14} {size:>5} {place:>10} | not shown {GIVEN_UP} s after the pen lifted");
                    lost = true;
                    continue;
                };
                println!(
                    "{kind:<14} {size:>5} {place:>10} | {:>9.0} ms {:>9.0} ms {:>7.0} ms {:>7} {:>9.0} {:>9.1}",
                    r.behind * 1e3,
                    r.until * 1e3,
                    r.longest,
                    r.frames,
                    r.pen / PEN,
                    r.drawn / r.frames as f64
                );
            }
        }
    }
}
