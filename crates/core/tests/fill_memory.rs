//! Filling a small selection on a large canvas: the memory it asks for follows the selection, not
//! the canvas.

#![allow(clippy::unwrap_used)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use craftstudiopaint_core::Editor;
use craftstudiopaint_core::engine::colour::Rgba;
use craftstudiopaint_core::engine::document::Document;
use craftstudiopaint_core::engine::selection::SelectMode;

/// The system's allocator, counting what is held now and the most held.
struct Counted;

static HELD: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

#[allow(unsafe_code)]
// SAFETY: every call goes to the system's allocator as it came; only the sizes are counted beside.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        MOST.fetch_max(HELD.fetch_add(l.size(), Ordering::Relaxed) + l.size(), Ordering::Relaxed);
        unsafe { System.alloc(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        HELD.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static COUNTED: Counted = Counted;

#[test]
fn a_small_selection_on_a_large_canvas_is_filled_without_a_canvas_of_memory() {
    const SIDE: u32 = 4000;
    let mut document = Document::new(SIDE, SIDE, 350);
    let id = document.layers.last().unwrap().id;
    let layer = document.layer_mut(id).unwrap();
    for (x, y) in (2000..2020).flat_map(|y| (3000..3020).map(move |x| (x, y))) {
        layer.pixels.set_pixel(x, y, [0, 0, 255, 255]);
    }
    let mut e = Editor::new(document);
    assert!(e.selection_from_layer(SelectMode::New));
    let before = HELD.load(Ordering::Relaxed);
    MOST.store(before, Ordering::Relaxed);
    assert!(e.fill_selected(Rgba::new(1.0, 0.0, 0.0, 1.0)));
    let took = MOST.load(Ordering::Relaxed) - before;
    println!("the fill held {took} bytes at most");
    // a cover of the canvas is 16 MB
    assert!(took < 4_000_000, "the fill held {took} bytes");
    let pixels = &e.document().layer(id).unwrap().pixels;
    assert_eq!(pixels.pixel(3000, 2000), [255, 0, 0, 255]);
    assert_eq!(pixels.pixel(3019, 2019), [255, 0, 0, 255]);
    assert_eq!((pixels.pixel(2999, 2000), pixels.pixel(3020, 2019)), ([0; 4], [0; 4]));
}
