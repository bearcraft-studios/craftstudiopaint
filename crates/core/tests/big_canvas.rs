//! Work on a big canvas, timed: an A4 page at 350 dpi (2894 × 4093) with ten painted raster
//! layers, drawn on, moved about, undone, saved and opened.
//!
//! The timings print, and are held to their bounds, only when asked for (they need an optimised
//! build on a desktop to mean anything):
//! `cargo test --release -p craftstudiopaint-core --test big_canvas -- --ignored --nocapture`

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::time::Instant;

use craftstudiopaint_core::engine::compose::{Composite, compose_tile};
use craftstudiopaint_core::engine::document::Document;
use craftstudiopaint_core::engine::geom::Vec2;
use craftstudiopaint_core::engine::raster::{Raster, TILE};
use craftstudiopaint_core::gpu::{Gpu, Renderer, ViewMap, wgpu};
use craftstudiopaint_core::{Editor, PenState, Viewport, clip, files};

const W: u32 = 2894;
const H: u32 = 4093;
const LAYERS: usize = 10;
const SAMPLES: u32 = 300;
/// The pen's samples between two frames (a 240 Hz pen on a 60 Hz screen).
const PER_FRAME: u32 = 4;
const SCREEN: (u32, u32) = (2560, 1600);
/// The most the page's files may take, ms: the document file written and read, the project file
/// written and read.
const CLIP_WROTE: f64 = 1700.0;
const CLIP_READ: f64 = 2500.0;
const PROJECT_WROTE: f64 = 1400.0;
const PROJECT_READ: f64 = 900.0;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

fn picture_hash(r: &Raster) -> u64 {
    fnv(&r.read_rect(r.bounds()))
}

/// Every layer's pixels (and mask's) of a document, as one number.
fn layers_hash(doc: &Document) -> u64 {
    let mut bytes = Vec::new();
    for l in doc.all() {
        bytes.extend(fnv(&l.pixels.read_rect(l.pixels.bounds())).to_le_bytes());
        if let Some(m) = &l.mask {
            bytes.extend(fnv(&m.hidden.read_rect(m.hidden.bounds())).to_le_bytes());
        }
    }
    fnv(&bytes)
}

/// Soft paint all over a layer, its own colour and pattern (premultiplied).
fn paint_layer(pixels: &mut Raster, k: u32) {
    let (cols, rows) = pixels.grid();
    let rgb = [(k * 53) % 256, (k * 97 + 60) % 256, (k * 151 + 120) % 256];
    for ty in 0..rows {
        for tx in 0..cols {
            let tile = pixels.tile_mut(tx, ty).unwrap();
            for (i, p) in tile.px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (tx * TILE + i as u32 % TILE, ty * TILE + i as u32 / TILE);
                let a = 40 + ((x * 3 + y * 5 + k * 37) & 127);
                *p = [(rgb[0] * a / 255) as u8, (rgb[1] * a / 255) as u8, (rgb[2] * a / 255) as u8, a as u8];
            }
        }
    }
}

/// The page: ten raster layers, each painted all over.
fn page(width: u32, height: u32) -> Document {
    let mut doc = Document::new(width, height, 350);
    while doc.raster_count() < LAYERS {
        doc.add_layer();
    }
    let ids: Vec<_> = doc.all().iter().map(|l| l.id).collect();
    for (k, id) in ids.into_iter().enumerate() {
        paint_layer(&mut doc.layer_mut(id).unwrap().pixels, k as u32);
    }
    doc
}

/// The screen the canvas is drawn on (none without a GPU: the drawing then takes no time).
struct Show {
    gpu: Gpu,
    renderer: Renderer,
    target: wgpu::Texture,
}

impl Show {
    fn new() -> Option<Show> {
        let gpu = match Gpu::headless() {
            Ok(g) => g,
            Err(e) => {
                eprintln!("no GPU, the drawing is left out: {e}");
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
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let renderer = Renderer::new(&gpu.device, format);
        Some(Show { gpu, renderer, target })
    }

    /// Draws the editor's canvas through `view` and waits for the GPU; how long that took.
    fn draw(&mut self, e: &Editor, view: ViewMap) -> f64 {
        let t = Instant::now();
        let target = self.target.create_view(&wgpu::TextureViewDescriptor::default());
        let commands = self.renderer.render(
            &self.gpu.device,
            &self.gpu.queue,
            &e.render_frame(),
            &target,
            SCREEN,
            view,
            [0.25, 0.25, 0.25, 1.0],
        );
        self.gpu.queue.submit([commands]);
        self.gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        ms(t)
    }
}

fn view_of(e: &Editor) -> ViewMap {
    let m = e.to_screen();
    [m.a, m.b, m.c, m.d, m.e, m.f]
}

/// One frame: the stroke's new paint and the canvas's picture worked out, then drawn.
#[derive(Default, Clone, Copy)]
struct FrameTime {
    /// The layer painted and the picture worked out.
    flush: f64,
    /// Of that, the picture alone (the same tiles worked out once more, apart).
    compose: f64,
    tiles: usize,
    draw: f64,
}

fn frame(e: &mut Editor, mirror: &mut Composite, show: &mut Option<Show>) -> FrameTime {
    let t = Instant::now();
    e.flush();
    let flush = ms(t);
    let t = Instant::now();
    let tiles = mirror.update(e.document());
    let compose = ms(t);
    let view = view_of(e);
    let draw = show.as_mut().map_or(0.0, |s| s.draw(e, view));
    FrameTime { flush, compose, tiles, draw }
}

/// A pen stroke of `SAMPLES` samples down the page at `size` px; prints what it took, and returns
/// what a frame's layer and picture took (ms).
fn stroke(e: &mut Editor, mirror: &mut Composite, show: &mut Option<Show>, size: f32) -> f64 {
    e.select_tool_named("Pen");
    e.set_brush_size(size);
    let to_screen = e.to_screen();
    let at = |i: u32| {
        let t = i as f32 / (SAMPLES - 1) as f32;
        to_screen.apply(Vec2::new(400.0 + 2100.0 * t + (t * 20.0).sin() * 150.0, 600.0 + 2900.0 * t))
    };
    let (mut samples, mut frames, mut sum, mut worst) = (0.0, 0u32, FrameTime::default(), 0.0f64);
    for i in 0..SAMPLES {
        let pen = PenState::new(1.0, f64::from(i) / 240.0);
        let t = Instant::now();
        if i == 0 {
            assert!(e.stroke_begin(at(i), pen));
        } else {
            e.stroke_to(at(i), pen);
        }
        samples += ms(t);
        if i % PER_FRAME == PER_FRAME - 1 {
            let f = frame(e, mirror, show);
            frames += 1;
            sum.flush += f.flush;
            sum.compose += f.compose;
            sum.tiles += f.tiles;
            sum.draw += f.draw;
            worst = worst.max(f.flush + f.draw);
        }
    }
    let t = Instant::now();
    e.stroke_end();
    let end = ms(t);
    let last = frame(e, mirror, show);
    let n = f64::from(frames);
    println!(
        "pen {size:>4} px: {:>7.3} ms a sample | a frame: {:>7.2} ms layer+picture (picture alone {:>7.2}, {:>5.1} tiles), {:>6.2} ms drawn, worst {:>7.2} | end {:>7.2} + {:>7.2} ms",
        samples / f64::from(SAMPLES),
        sum.flush / n,
        sum.compose / n,
        sum.tiles as f64 / n,
        sum.draw / n,
        worst,
        end,
        last.flush + last.draw,
    );
    sum.flush / n
}

#[test]
#[ignore]
fn a_big_page_with_ten_layers_timed() {
    let t = Instant::now();
    let doc = page(W, H);
    println!("page made: {:.0} ms", ms(t));
    let mut show = Show::new();

    let t = Instant::now();
    let mut e = Editor::new(doc);
    e.set_viewport(Viewport { width: SCREEN.0 as f32, height: SCREEN.1 as f32, density: 1.0, insets: [0.0; 4] });
    let made = ms(t);
    let mut mirror = Composite::new(W, H);
    let first = frame(&mut e, &mut mirror, &mut show);
    println!(
        "editor made: {made:.0} ms | first frame: {:.0} ms layer+picture, whole picture apart {:.0} ms ({} tiles), {:.0} ms drawn",
        first.flush, first.compose, first.tiles, first.draw
    );

    // drawing on a layer in the middle of the pile
    let ids: Vec<_> = e.document().all().iter().map(|l| l.id).collect();
    assert!(e.select_layer(ids[LAYERS / 2]));
    let mut pen_frame = 0.0;
    for size in [10.0, 100.0, 500.0] {
        pen_frame = stroke(&mut e, &mut mirror, &mut show, size);
    }
    println!("picture after the strokes: {:016x}", picture_hash(e.composite()));

    // a frame's picture in parts: every tile looked over (none changed), and a tile worked out
    let t = Instant::now();
    assert_eq!(mirror.update(e.document()), 0);
    let looked = ms(t);
    let t = Instant::now();
    for i in 0..200u32 {
        std::hint::black_box(compose_tile(e.document(), i % 40, 20 + i / 40));
    }
    println!(
        "the picture's parts: {looked:.2} ms looking the tiles over, {:.3} ms a tile on one thread",
        ms(t) / 200.0
    );

    // the big stroke taken back and laid again
    let t = Instant::now();
    assert!(e.undo());
    let undo = ms(t);
    let f = frame(&mut e, &mut mirror, &mut show);
    println!(
        "undo of the 500 px stroke: {undo:.2} ms + frame {:.2} ms layer+picture ({} tiles), {:.2} ms drawn",
        f.flush, f.tiles, f.draw
    );
    let undone_frame = f.flush;
    let t = Instant::now();
    assert!(e.redo());
    let redo = ms(t);
    let f = frame(&mut e, &mut mirror, &mut show);
    println!("redo: {redo:.2} ms + frame {:.2} ms layer+picture ({} tiles), {:.2} ms drawn", f.flush, f.tiles, f.draw);

    // the view moved and zoomed: nothing of the picture changes
    if let Some(s) = show.as_mut() {
        let mut view = view_of(&e);
        let (mut sum, mut worst) = (0.0, 0.0f64);
        for _ in 0..20 {
            view[4] += 7.0;
            view[5] += 3.0;
            let d = s.draw(&e, view);
            sum += d;
            worst = worst.max(d);
        }
        println!("pan: {:.2} ms a frame, worst {worst:.2}", sum / 20.0);
        let (mut sum, mut worst) = (0.0, 0.0f64);
        for k in 0..20 {
            e.zoom_to(0.25 + 0.1 * k as f32, Vec2::new(1280.0, 800.0));
            let t = Instant::now();
            e.flush();
            let d = ms(t) + s.draw(&e, view_of(&e));
            sum += d;
            worst = worst.max(d);
        }
        println!("zoom: {:.2} ms a frame, worst {worst:.2}", sum / 20.0);
    }

    // a layer's property changed: the whole picture is worked out again
    let t = Instant::now();
    assert!(e.set_layer_opacity(0.5));
    let set = ms(t);
    let f = frame(&mut e, &mut mirror, &mut show);
    println!(
        "a layer's opacity changed: {set:.2} ms + frame {:.0} ms layer+picture ({} tiles), {:.0} ms drawn",
        f.flush, f.tiles, f.draw
    );
    println!("picture at the end: {:016x}", picture_hash(e.composite()));

    // saving and opening
    let t = Instant::now();
    let bytes = clip::write(e.document(), e.layer());
    let clip_wrote = ms(t);
    let t = Instant::now();
    let read = clip::read(&bytes);
    let clip_read = ms(t);
    println!(
        "document file: written in {clip_wrote:.0} ms ({:.1} MB), read in {clip_read:.0} ms",
        bytes.len() as f64 / 1e6
    );
    let (back, _, _) = read.unwrap();
    println!("the document file's layers read back: {:016x}", layers_hash(&back));
    drop((bytes, back));
    let t = Instant::now();
    let bytes = files::project_bytes(e.document(), e.layer());
    let project_wrote = ms(t);
    let t = Instant::now();
    let read = files::read_project(&bytes);
    let project_read = ms(t);
    println!(
        "project file: written in {project_wrote:.0} ms ({:.1} MB, {:016x}), read in {project_read:.0} ms",
        bytes.len() as f64 / 1e6,
        fnv(&bytes)
    );
    let (back, _) = read.unwrap();
    println!("the project file's layers read back: {:016x}", layers_hash(&back));

    // what the page is held to (before the picture's short cuts and threads: 3700, 116 and 795 ms;
    // before the files were packed and unpacked on all the threads: 3300 to 4400, 6400 to 8700 and
    // 3700 to 6700 ms; before the project's pictures were unpacked on all the threads, it was read
    // in 1300 to 1600 ms)
    let bounds = [
        ("the whole picture", first.flush, 1200.0),
        ("a frame of the 500 px pen", pen_frame, 50.0),
        ("the frame after the undo", undone_frame, 250.0),
        ("the document file written", clip_wrote, CLIP_WROTE),
        ("the document file read", clip_read, CLIP_READ),
        ("the project file written", project_wrote, PROJECT_WROTE),
        ("the project file read", project_read, PROJECT_READ),
    ];
    let slow: Vec<_> = bounds.iter().filter(|(_, took, most)| took > most).collect();
    assert!(slow.is_empty(), "too slow (what, ms, the most allowed): {slow:?}");
}
