//! Saving very large `.clip` files: how much memory a save asks for beside the document and the file
//! it came from, and how long it takes.
//!
//! The memory is held to its bounds on a small file with every run of the tests (what a save asks for
//! follows the file's size, not the build). The large one, 128 layers and some 500 MB, is timed too,
//! only when asked for (its times need an optimised build on a desktop to mean anything):
//! `cargo test --release -p craftstudiopaint-core --test big_save -- --ignored --nocapture`

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use craftstudiopaint_core::clip;
use craftstudiopaint_core::engine::document::Document;
use craftstudiopaint_core::engine::raster::{Raster, TILE};
use craftstudiopaint_core::saving;

/// The system's allocator, counting what is held now and the most held since [`most_from`].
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

/// What `f` gives, the most memory it held beside what was held before it, MB, and how long it took,
/// seconds.
fn cost<T>(f: impl FnOnce() -> T) -> (T, f64, f64) {
    let before = HELD.load(Ordering::Relaxed);
    MOST.store(before, Ordering::Relaxed);
    let t = Instant::now();
    let out = f();
    let took = t.elapsed().as_secs_f64();
    (out, MOST.load(Ordering::Relaxed).saturating_sub(before) as f64 / MB, took)
}

/// `side` x `side` pixels of noise (nothing packs them smaller) at the picture's start.
fn noise(pixels: &mut Raster, side: u32, seed: u64) {
    let mut n = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for ty in 0..side / TILE {
        for tx in 0..side / TILE {
            let tile = pixels.tile_mut(tx, ty).unwrap();
            for p in tile.px.as_chunks_mut::<4>().0 {
                n ^= n << 13;
                n ^= n >> 7;
                n ^= n << 17;
                let [r, g, b, ..] = n.to_le_bytes();
                *p = [r, g, b, 255];
            }
        }
    }
}

/// `layers` layers on a canvas `width` x `height`, each with a square of noise `side` wide.
fn document(width: u32, height: u32, layers: usize, side: u32) -> Document {
    let mut d = Document::new(width, height, 350);
    while d.raster_count() < layers {
        d.add_layer();
    }
    let ids: Vec<_> = d.all().iter().map(|l| l.id).collect();
    for (k, id) in ids.into_iter().enumerate() {
        noise(&mut d.layer_mut(id).unwrap().pixels, side, k as u64 + 1);
    }
    d
}

/// The most each step may take: memory as times the file's size (and a little more), time in
/// seconds.
struct Bounds {
    wrote_new: (f64, f64),
    read: (f64, f64),
    wrote_over: (f64, f64),
    looked: (f64, f64),
    /// The memory everything else may ask for, MB (the canvas flattened for the preview, the tables).
    beside: f64,
}

/// A document written as a new file, opened from it, one layer of it painted on and written over the
/// file, and that looked at before it goes there: each step's memory and time, held to `b`.
fn through(d: Document, b: &Bounds) {
    let layers = d.all().len();
    let chosen = d.layers[0].id;
    let (file, most, took) = cost(|| clip::write(&d, chosen));
    drop(d);
    let size = file.len() as f64 / MB;
    let mut wrong = Vec::new();
    let mut step = |name: &str, most: f64, took: f64, bound: (f64, f64)| {
        println!("{name}: {took:.2} s, {most:.0} MB beside ({:.2} times the file)", most / size);
        if most > bound.0 * size + b.beside {
            wrong.push(format!("{name}: {most:.0} MB, {:.0} at most", bound.0 * size + b.beside));
        }
        if took > bound.1 {
            wrong.push(format!("{name}: {took:.2} s, {:.2} at most", bound.1));
        }
    };
    println!("{layers} layers, a file of {size:.0} MB");
    step("written new", most, took, b.wrote_new);
    let file = Arc::new(file);
    let ((mut d, chosen, whole), most, took) = cost(|| clip::read_from(&file).unwrap());
    assert!(whole);
    step("opened", most, took, b.read);
    let id = d.layers[layers / 2].id;
    d.layer_mut(id).unwrap().pixels.set_pixel(1, 1, [1, 2, 3, 255]);
    let (over, most, took) = cost(|| clip::write_with(&d, chosen, None));
    step("saved over it", most, took, b.wrote_over);
    let (sound, most, took) = cost(|| clip::sound(&d, &over));
    step("looked at first", most, took, b.looked);
    assert!(sound);
    let place = std::env::temp_dir().join(format!("craftstudiopaint-big-{}.clip", std::process::id()));
    let (written, _, took) = cost(|| saving::write_whole(&place, &over));
    let _ = std::fs::remove_file(&place);
    written.unwrap();
    println!("written to the storage: {took:.2} s");
    // every layer is there, the one painted on as it is now
    let (back, _, _) = clip::read_from(&Arc::new(over)).unwrap();
    assert_eq!(back.all().len(), layers);
    assert_eq!(back.layers[layers / 2].pixels.pixel(1, 1), [1, 2, 3, 255]);
    assert!(back.layers[0].pixels == d.layers[0].pixels);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A save holds the new file once beside the old one: the parts of it that stay as they were are
/// copied straight from the old one into it.
#[test]
fn a_save_over_a_file_holds_the_new_one_once() {
    let _one = ONE.lock().unwrap();
    let any = f64::INFINITY;
    through(
        document(1024, 1024, 24, 1024),
        &Bounds { wrote_new: (2.1, any), read: (1.6, any), wrote_over: (1.05, any), looked: (0.05, any), beside: 24.0 },
    );
}

#[test]
#[ignore = "some 500 MB: in release, on a desktop"]
fn a_very_large_file_is_saved_in_seconds_and_holds_the_new_one_once() {
    let _one = ONE.lock().unwrap();
    through(
        document(2894, 4093, 128, 1152),
        &Bounds {
            wrote_new: (2.1, 12.0),
            read: (1.6, 8.0),
            wrote_over: (1.05, 4.0),
            looked: (0.05, 2.0),
            beside: 200.0,
        },
    );
}
