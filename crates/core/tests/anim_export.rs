//! What an animation's export holds while it is written: no more for a long one than for a short one.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use craftstudiopaint_core::animexport::{AnimExport, AnimFormat, write_file};
use craftstudiopaint_core::editor::animating::AnimationWork;
use craftstudiopaint_core::saving::write_whole_with;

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

const MB: f64 = 1024.0 * 1024.0;

#[test]
fn a_long_animation_takes_no_more_memory_to_write_than_a_short_one() {
    let mut doc = AnimationWork::default().document();
    let cel = doc.all().iter().find(|l| l.name == "1").unwrap().id;
    for i in 0..60_000u32 {
        let (x, y) = (100 + i % 300, 100 + i / 300);
        doc.layer_mut(cel).unwrap().pixels.set_pixel(x, y, [(x / 2) as u8, y as u8, (x + y) as u8, 255]);
    }
    let dir = std::env::temp_dir().join(format!("craftstudiopaint-anim-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for format in [AnimFormat::Gif, AnimFormat::Apng, AnimFormat::Webp, AnimFormat::Avi] {
        let most = |frames: u32| {
            let mut x = AnimExport::first(format, &doc);
            (x.width, x.height, x.to, x.fps) = (320, 240, frames, 30);
            assert_eq!(x.frames(30).len(), frames as usize);
            let path = dir.join("a");
            let before = HELD.load(Ordering::Relaxed);
            MOST.store(before, Ordering::Relaxed);
            let t = std::time::Instant::now();
            write_whole_with(&path, |f| write_file(&doc, &x, f).map_err(std::io::Error::other)).unwrap();
            let held = (MOST.load(Ordering::Relaxed) - before) as f64 / MB;
            let size = std::fs::metadata(&path).unwrap().len() as f64 / MB;
            let ms = t.elapsed().as_millis();
            println!("{format:?}, {frames} pictures: {held:.1} MB held at most, {size:.1} MB written in {ms} ms");
            held
        };
        // (the threads and what they keep are there from the first on)
        most(30);
        let (short, long) = (most(30), most(120));
        // the 90 pictures more are 26 MB; how the threads happen to meet moves a few
        assert!(long < short + 8.0, "{format:?}: {long:.1} MB for 120 pictures, {short:.1} for 30");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
