//! Files of many large layers on a tablet: the memory one holds once it is open, the most taken while it is
//! read, worked on and saved, and how long what is felt takes (a stroke's frames, going to another layer,
//! hiding one, undoing).
//!
//! A small page is held to its bounds with every run of the tests. The large one, 6000 x 8000 px and 60 layers,
//! is asked for: `cargo test --release -p craftstudiopaint-core --test big_files -- --ignored --nocapture`.
//! `CSP_BOUNDS=off` only tells the numbers.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use craftstudiopaint_core::engine::document::{Document, LayerKind};
use craftstudiopaint_core::engine::geom::Vec2;
use craftstudiopaint_core::engine::raster::{Raster, TILE, TILE_BYTES, Tile, next_version};
use craftstudiopaint_core::ui::FileKind;
use craftstudiopaint_core::{LayoutKind, PenState, Session, clip, files};

/// The system's allocator, counting what is held now and the most held since [`cost`] looked.
struct Counted;

static HELD: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

fn took(bytes: usize) {
    let held = HELD.fetch_add(bytes, Ordering::Relaxed) + bytes;
    MOST.fetch_max(held, Ordering::Relaxed);
}

#[allow(unsafe_code)]
// SAFETY: every call goes to the system's allocator as it came; only the sizes are counted beside.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        took(l.size());
        unsafe { System.alloc(l) }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        took(l.size());
        unsafe { System.alloc_zeroed(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        HELD.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        // (both may be held while the bytes move)
        took(size);
        HELD.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.realloc(p, l, size) }
    }
}

#[global_allocator]
static COUNTED: Counted = Counted;

/// One test at a time: the count is everyone's.
static ONE: Mutex<()> = Mutex::new(());

const MB: f64 = 1024.0 * 1024.0;

fn held() -> f64 {
    HELD.load(Ordering::Relaxed) as f64 / MB
}

/// What `f` gives, the most memory held meanwhile beside what was before, MB, and the time it took, ms.
fn cost<T>(f: impl FnOnce() -> T) -> (T, f64, f64) {
    let before = HELD.load(Ordering::Relaxed);
    MOST.store(before, Ordering::Relaxed);
    let t = Instant::now();
    let out = f();
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    (out, MOST.load(Ordering::Relaxed).saturating_sub(before) as f64 / MB, ms)
}

/// Waits until nothing is packed or let go of any more.
fn quiet() {
    let mut last = held();
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(150));
        let now = held();
        if (now - last).abs() < 0.01 {
            return;
        }
        last = now;
    }
}

// ---- a page as they are drawn ----

fn mixed(mut n: u64) -> u64 {
    n = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    n = (n ^ (n >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    n ^ (n >> 32)
}

/// 0..1, by `seed`.
fn part(seed: u64) -> f32 {
    (mixed(seed) >> 40) as f32 / (1u64 << 24) as f32
}

/// A round shape of a page: where, how large, and a number for its colour.
struct Shape {
    at: (f32, f32),
    r: (f32, f32),
    seed: u64,
}

fn shapes(n: u64, seed: u64, w: f32, h: f32) -> Vec<Shape> {
    let one = |i: u64| {
        let s = seed * 64 + i * 7;
        let r = |k| h * (0.08 + 0.12 * part(s + k));
        Shape { at: (w * part(s), h * part(s + 1)), r: (r(2), r(3)), seed: s }
    };
    (0..n).map(one).collect()
}

impl Shape {
    /// How far inside its edge a point is, about in pixels.
    fn inside(&self, x: f32, y: f32) -> f32 {
        let (u, v) = ((x - self.at.0) / self.r.0, (y - self.at.1) / self.r.1);
        (1.0 - (u * u + v * v).sqrt()) * self.r.0.min(self.r.1)
    }

    fn on_tile(&self, x: f32, y: f32) -> bool {
        let side = TILE as f32;
        x < self.at.0 + self.r.0
            && x + side > self.at.0 - self.r.0
            && y < self.at.1 + self.r.1
            && y + side > self.at.1 - self.r.1
    }
}

fn tile(mut at: impl FnMut(f32, f32) -> [u8; 4], tx: u32, ty: u32, w: u32, h: u32) -> Option<Vec<u8>> {
    let mut px = vec![0u8; TILE_BYTES];
    let mut any = false;
    for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (tx * TILE + i as u32 % TILE, ty * TILE + i as u32 / TILE);
        if x < w && y < h {
            *p = at(x as f32, y as f32);
            any |= p[3] > 0;
        }
    }
    any.then_some(px)
}

/// Soft black lines across the page.
fn line_art(seed: u64, w: u32, h: u32) -> impl Fn(u32, u32) -> Option<Vec<u8>> {
    const LINES: u64 = 16;
    let hf = h as f32;
    let line = move |i: u64, x: f32| {
        let (f, p) = (0.002 + 0.004 * part(seed * 99 + i), 6.3 * part(seed * 77 + i));
        let (a, c) = (hf / 16.0, hf * (i as f32 + 0.5) / LINES as f32);
        (c + a * (x * f + p).sin(), a * f * (x * f + p).cos())
    };
    move |tx, ty| {
        let (left, top, side) = ((tx * TILE) as f32, (ty * TILE) as f32, TILE as f32);
        let near: Vec<u64> = (0..LINES)
            .filter(|i| {
                let all = [0.0, 16.0, 32.0, 48.0, 63.0].map(|d| line(*i, left + d).0);
                all.iter().any(|y| *y > top - 14.0 && *y < top + side + 14.0)
            })
            .collect();
        if near.is_empty() {
            return None;
        }
        let ink = |x: f32, y: f32| {
            let of = |i: &u64| {
                let (c, slope) = line(*i, x);
                (3.5 - (y - c).abs() / (1.0 + slope * slope).sqrt()).clamp(0.0, 1.0)
            };
            [0, 0, 0, (near.iter().map(of).fold(0.0, f32::max) * 255.0).round() as u8]
        };
        tile(ink, tx, ty, w, h)
    }
}

/// Areas of one colour each, their edges smooth.
fn flats(seed: u64, w: u32, h: u32) -> impl Fn(u32, u32) -> Option<Vec<u8>> {
    let all = shapes(9, seed, w as f32, h as f32);
    move |tx, ty| {
        let near: Vec<&Shape> = all.iter().filter(|s| s.on_tile((tx * TILE) as f32, (ty * TILE) as f32)).collect();
        let colour = |x: f32, y: f32| {
            let mut out = [0.0f32; 4];
            for s in &near {
                let a = (s.inside(x, y) + 0.5).clamp(0.0, 1.0);
                let c = [part(s.seed + 9), part(s.seed + 10), part(s.seed + 11), 1.0];
                out = std::array::from_fn(|k| c[k] * a + out[k] * (1.0 - a));
            }
            out.map(|v| (v * 255.0).round() as u8)
        };
        if near.is_empty() { None } else { tile(colour, tx, ty, w, h) }
    }
}

/// Paint: slopes of colour with some grain, their edges soft. A tile takes some 6 KB packed, a little more than
/// those of drawings looked at.
fn paint(seed: u64, w: u32, h: u32) -> impl Fn(u32, u32) -> Option<Vec<u8>> {
    let all = shapes(5, seed + 1000, w as f32, h as f32);
    move |tx, ty| {
        let near: Vec<&Shape> = all.iter().filter(|s| s.on_tile((tx * TILE) as f32, (ty * TILE) as f32)).collect();
        let colour = |x: f32, y: f32| {
            let a = near.iter().map(|s| (s.inside(x, y) / 60.0).clamp(0.0, 1.0)).fold(0.0, f32::max);
            if a <= 0.0 {
                return [0; 4];
            }
            let grain = if mixed((u64::from(x as u32) << 32 | u64::from(y as u32)) ^ seed << 20).is_multiple_of(16) {
                1.0
            } else {
                0.0
            };
            let wave =
                |a: f32, b: f32, p: f32| (128.0 + 70.0 * (x * a + y * b + p + seed as f32).sin()).floor() + grain;
            let c = [wave(0.0031, 0.0017, 1.0), wave(0.0013, 0.0029, 3.0), wave(0.0023, -0.0011, 5.0)];
            [(c[0] * a) as u8, (c[1] * a) as u8, (c[2] * a) as u8, (255.0 * a) as u8]
        };
        if near.is_empty() { None } else { tile(colour, tx, ty, w, h) }
    }
}

/// A canvas of `w` x `h` with `each` layers of paint, flat areas and line art, and how many tiles are painted.
fn page(w: u32, h: u32, each: u64) -> (Document, usize) {
    let mut d = Document::new(w, h, 350);
    d.layers.clear();
    let next = AtomicUsize::new(0);
    let made: Mutex<Vec<(u64, Raster, usize)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed) as u64;
                    if k >= each * 3 {
                        return;
                    }
                    let (mut r, mut tiles) = (Raster::new(w, h), 0);
                    let mut lay = |of: &dyn Fn(u32, u32) -> Option<Vec<u8>>| {
                        for ty in 0..h.div_ceil(TILE) {
                            for tx in 0..w.div_ceil(TILE) {
                                if let Some(px) = of(tx, ty) {
                                    r.set_tile(tx, ty, Some(Arc::new(Tile { px: px.into(), version: next_version() })));
                                    tiles += 1;
                                }
                            }
                        }
                    };
                    match k / each {
                        0 => lay(&paint(k, w, h)),
                        1 => lay(&flats(k, w, h)),
                        _ => lay(&line_art(k, w, h)),
                    }
                    made.lock().unwrap().push((k, r, tiles));
                }
            });
        }
    });
    let mut made = made.into_inner().unwrap();
    made.sort_by_key(|(k, ..)| *k);
    let mut all = 0;
    for (k, r, tiles) in made {
        let mut l = d.blank_layer(k + 1, format!("Layer {}", k + 1), LayerKind::Raster);
        l.pixels = r;
        d.layers.push(l);
        all += tiles;
    }
    (d, all)
}

// ---- worked on ----

/// Times, ms: the middle one, the one 19 of 20 are under, and the longest.
fn told(name: &str, mut ms: Vec<f64>) -> (f64, f64, f64) {
    ms.sort_by(f64::total_cmp);
    let at = |part: f64| ms.get(((ms.len() - 1) as f64 * part) as usize).copied().unwrap_or(0.0);
    let out = (at(0.5), at(0.95), at(1.0));
    println!("{name}: {:.2} ms, {:.2} for 19 of 20, {:.2} at most ({} times)", out.0, out.1, out.2, ms.len());
    out
}

/// What may be held, as parts of the layers unpacked and MB beside.
struct Bounds {
    /// Once open and shown (beside the two pictures).
    open: (f64, f64),
    /// The most while it is read (beside the file).
    reading: (f64, f64),
    /// The most while it is worked on, and at the end.
    working: (f64, f64),
    left: (f64, f64),
    /// The most a save takes beside the file it makes.
    saving: (f64, f64),
}

fn through(w: u32, h: u32, each: u64, device: u64, kind: FileKind, b: &Bounds) {
    let mut wrong = Vec::new();
    let off = std::env::var("CSP_BOUNDS").is_ok_and(|v| v == "off");
    let (d, tiles) = page(w, h, each);
    let unpacked = tiles as f64 * TILE_BYTES as f64 / MB;
    let picture = f64::from(w) * f64::from(h) * 4.0 / MB;
    println!(
        "{w} x {h}, {} layers, {tiles} tiles painted: {unpacked:.0} MB unpacked; a picture {picture:.0} MB",
        d.layers.len()
    );
    let mut hold = |name: &str, took: f64, beside: f64, bound: (f64, f64)| {
        let most = unpacked * bound.0 + bound.1 + beside;
        println!("{name}: {took:.0} MB ({most:.0} may be)");
        if took > most {
            wrong.push(format!("{name}: {took:.0} MB, {most:.0} at most"));
        }
    };
    let chosen = d.layers[0].id;
    let bytes = match kind {
        FileKind::Clip => clip::write(&d, chosen),
        _ => files::project_bytes(&d, chosen),
    };
    drop(d);
    let file = bytes.len() as f64 / MB;
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.set_device_memory(device);
    quiet();
    let before = held() - file;

    // opened and shown
    let (opened, most, ms) =
        cost(|| s.open_file_at(format!("Page.{}", kind.extension()), "content://files/1".into(), bytes));
    if !opened {
        println!("a file of {file:.0} MB was refused");
        assert!(off, "refused");
        return;
    }
    println!("a file of {file:.0} MB opened in {ms:.0} ms");
    hold("the most while it is read, beside the file", most, picture, b.reading);
    let ((), _, ms) = cost(|| s.with_editor(|e| e.flush()));
    println!("the picture of all layers made in {ms:.0} ms");
    quiet();
    hold("open and shown", held() - before, 2.0 * picture + file, b.open);

    // drawn on, layer after layer
    let base = HELD.load(Ordering::Relaxed);
    MOST.store(base, Ordering::Relaxed);
    let (mut gone_to, mut frames, mut hidden, mut undone) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let timed = |into: &mut Vec<f64>, f: &mut dyn FnMut()| {
        let t = Instant::now();
        f();
        into.push(t.elapsed().as_secs_f64() * 1000.0);
    };
    let ids: Vec<_> = s.with_editor(|e| e.document().all().iter().map(|l| l.id).collect());
    let every = (ids.len() / 12).max(1);
    s.with_editor(|e| e.set_brush_size(40.0));
    for (n, id) in ids.iter().step_by(every).enumerate() {
        let at = |k: usize| {
            let along = k as f32 / 40.0;
            let p = Vec2::new(w as f32 * (0.1 + 0.6 * along), h as f32 * (0.1 + 0.05 * n as f32 + 0.2 * along));
            (s.with_editor(|e| e.to_screen().apply(p)), PenState::new(0.8, 0.008 * k as f64))
        };
        let (from, pen) = at(0);
        timed(&mut gone_to, &mut || {
            s.with_editor(|e| {
                e.select_layer(*id);
                assert!(e.stroke_begin(from, pen));
                e.flush();
            });
        });
        for k in 1..=40 {
            let (to, pen) = at(k);
            timed(&mut frames, &mut || {
                s.with_editor(|e| {
                    e.stroke_to(to, pen);
                    e.flush();
                });
            });
        }
        s.with_editor(|e| e.stroke_end());
        for show in [false, true] {
            timed(&mut hidden, &mut || {
                s.with_editor(|e| {
                    assert!(e.set_layer_visible(*id, show));
                    e.flush();
                });
            });
        }
        timed(&mut undone, &mut || {
            assert!(s.undo());
            s.with_editor(|e| e.flush());
        });
        timed(&mut undone, &mut || {
            assert!(s.redo());
            s.with_editor(|e| e.flush());
        });
    }
    told("a stroke's first frame on another layer", gone_to);
    told("a stroke's frame", frames);
    told("a layer hidden or shown", hidden);
    told("a step undone or done again", undone);
    let most = MOST.load(Ordering::Relaxed) as f64 / MB - before;
    hold("the most while drawn on", most, 2.0 * picture + file, b.working);
    quiet();
    hold("left once drawn on", held() - before, 2.0 * picture + file, b.left);

    // saved
    let (made, most, ms) = cost(|| s.file_bytes(FileKind::Project).unwrap());
    let size = made.len() as f64 / MB;
    println!("a project of {size:.0} MB made in {ms:.0} ms");
    hold("the most while it is made, beside the file", most - size, size, b.saving);
    // and what is in it is what is open
    let (back, _) = files::read_project(&made).unwrap();
    s.with_editor(|e| {
        for (a, b) in e.document().all().iter().zip(back.all()) {
            assert!(a.pixels == b.pixels, "{}", a.name);
        }
    });
    assert!(off || wrong.is_empty(), "{wrong:#?}");
}

const GB: u64 = 1 << 30;

/// A page of 1500 x 2000 px, 24 layers, on a device of 1 GB.
#[test]
fn a_page_of_many_layers_holds_a_part_of_what_it_is_unpacked() {
    let _one = ONE.lock().unwrap();
    for kind in [FileKind::Project, FileKind::Clip] {
        let b = Bounds {
            open: (0.2, 12.0),
            reading: (0.2, 48.0),
            working: (0.2, 140.0),
            left: (0.2, 100.0),
            saving: (0.1, 24.0),
        };
        through(1500, 2000, 8, GB, kind, &b);
    }
}

/// `CSP_BIG` = "width height layers-of-each-kind" for another size.
#[test]
#[ignore = "minutes and some GB of memory: in release, on a desktop"]
fn a_very_large_page_opens_and_is_drawn_on_within_a_tablets_memory() {
    let _one = ONE.lock().unwrap();
    let asked = std::env::var("CSP_BIG").unwrap_or_else(|_| "6000 8000 20".into());
    let n: Vec<u32> = asked.split(' ').map(|v| v.parse().unwrap()).collect();
    let kind = if std::env::var("CSP_KIND").is_ok_and(|k| k == "clip") { FileKind::Clip } else { FileKind::Project };
    let b = Bounds {
        open: (0.2, 64.0),
        reading: (0.2, 256.0),
        working: (0.2, 1200.0),
        left: (0.2, 700.0),
        saving: (0.05, 256.0),
    };
    through(n[0], n[1], u64::from(n[2]), 8 * GB, kind, &b);
}
