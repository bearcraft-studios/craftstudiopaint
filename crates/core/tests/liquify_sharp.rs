//! What liquify drags one after another cost: how sharp fine lines stay under them, how smooth an edge
//! pushed at a slant comes out, and how long a frame's part of a drag takes on a large page.
//!
//! `cargo test --release -p craftstudiopaint-core --test liquify_sharp -- --ignored --nocapture` prints them.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::time::Instant;

use craftstudiopaint_core::engine::document::Document;
use craftstudiopaint_core::engine::geom::Vec2;
use craftstudiopaint_core::engine::liquify::{Liquify, LiquifyMode};
use craftstudiopaint_core::engine::raster::Raster;
use craftstudiopaint_core::{Editor, Viewport};

/// An editor of a page `w` x `h` whose pixels are ink where `ink` says so, the view one to one.
fn page(w: u32, h: u32, ink: impl Fn(u32, u32) -> bool) -> Editor {
    let mut doc = Document::new(w, h, 72);
    let id = doc.all().iter().rev().find(|l| l.paintable()).unwrap().id;
    let px = &mut doc.layer_mut(id).unwrap().pixels;
    for y in 0..h {
        for x in 0..w {
            if ink(x, y) {
                px.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
    }
    let mut e = Editor::new(doc);
    e.set_viewport(Viewport { width: w as f32, height: h as f32, density: 1.0, insets: [0.0; 4] });
    e
}

fn pixels(e: &Editor) -> &Raster {
    &e.document().layer(e.layer()).unwrap().pixels
}

/// One drag along `path`, a frame after each point; the longest frame's part of it, ms.
fn drag(e: &mut Editor, path: &[Vec2]) -> f64 {
    let s = e.to_screen();
    assert!(e.liquify_press(s.apply(path[0]), false, false));
    let mut longest = 0.0f64;
    for p in &path[1..] {
        let t = Instant::now();
        e.liquify_to(s.apply(*p), 1.0);
        e.flush();
        longest = longest.max(t.elapsed().as_secs_f64() * 1e3);
    }
    e.liquify_release();
    longest
}

fn line(a: Vec2, b: Vec2, n: usize) -> Vec<Vec2> {
    (0..=n).map(|i| a.lerp(b, i as f32 / n as f32)).collect()
}

#[test]
#[ignore = "prints what to compare"]
fn drags_measured() {
    // lines 4 px wide: the mean step between neighbours under the drags, and each row's strongest
    for (strength, hardness) in [(42.0, 38.0), (60.0, 70.0), (75.0, 98.0)] {
        let mut e = page(400, 400, |x, _| x / 4 % 2 == 0);
        e.set_liquify(Liquify { size: 147.0, strength, hardness, ..Liquify::default() });
        let sharp = |e: &Editor| {
            let px = pixels(e);
            let step = |x: u32, y: u32| (f32::from(px.pixel(x + 1, y)[3]) - f32::from(px.pixel(x, y)[3])).abs() / 2.55;
            let rows = || 170..230u32;
            let mean = rows().flat_map(|y| (150..250).map(move |x| (x, y))).map(|(x, y)| step(x, y)).sum::<f32>();
            let most = rows().map(|y| (150..250).map(|x| step(x, y)).fold(0.0, f32::max)).sum::<f32>();
            (mean / 6000.0, most / 60.0)
        };
        print!("strength {strength} hardness {hardness}: strokes 0 {:?}", sharp(&e));
        for k in 1..=40 {
            let (a, b) = (Vec2::new(140.0, 200.0), Vec2::new(260.0, 200.0));
            let (a, b) = if k % 2 == 1 { (a, b) } else { (b, a) };
            drag(&mut e, &line(a, b, 12));
            if matches!(k, 1 | 10 | 40) {
                print!(", {k} {:?}", sharp(&e));
            }
        }
        println!(" (percent: mean step, strongest step)");
    }
    // a level edge under a slanted drag at the hardest: how far it leaves its own mean
    for mode in LiquifyMode::ALL {
        let mut e = page(400, 400, |_, y| y < 200);
        e.set_liquify(Liquify { size: 147.0, strength: 75.0, hardness: 100.0, mode, ..Liquify::default() });
        drag(&mut e, &line(Vec2::new(90.0, 160.0), Vec2::new(310.0, 230.0), 20));
        let px = pixels(&e);
        let edge: Vec<f32> =
            (100..300).map(|x| (0..400).map(|y| f32::from(px.pixel(x, y)[3])).sum::<f32>() / 255.0).collect();
        let off = |k: usize| (edge[k] - edge[k - 7..=k + 7].iter().sum::<f32>() / 15.0).abs();
        println!("teeth, {mode:?}: {:.2} px", (30..120).map(off).fold(0.0, f32::max));
    }
    // a frame's part of a quick drag (100 px a frame) on a large page
    for size in [147.0, 500.0, 1000.0] {
        for mode in [LiquifyMode::Push, LiquifyMode::Pinch] {
            let mut e = page(2987, 3840, |x, y| (x / 7 + y / 11) % 2 == 0);
            e.set_liquify(Liquify { size, mode, strength: 75.0, hardness: 98.0, ..Liquify::default() });
            e.flush();
            let ways = [
                (Vec2::new(400.0, 900.0), Vec2::new(2500.0, 2900.0)),
                (Vec2::new(2500.0, 900.0), Vec2::new(400.0, 2900.0)),
            ];
            let took: Vec<f64> = ways.iter().map(|(a, b)| drag(&mut e, &line(*a, *b, 29))).collect();
            println!(
                "{mode:?} {size} px on 2987 x 3840: longest frame {:.1} ms, the second drag's {:.1} ms",
                took[0], took[1]
            );
        }
    }
}
