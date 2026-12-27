//! What a frame of a gradient or a balloon dragged takes, and its letting go (run by hand:
//! `cargo test -p craftstudiopaint-core --lib drag_cost -- --ignored --nocapture --test-threads=1`).

use std::time::Instant;

use craftstudiopaint_engine::document::Document;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::optools::{GradientForm, OpSettings};
use craftstudiopaint_engine::raster::{Raster, TILE, TILE_BYTES};

use super::comic::ComicTool;
use super::{Editor, PenState, Viewport};

/// A page of 3000 x 4000 with `layers` layers, each drawn on in most of its tiles, seen whole on a tablet's
/// screen; the one in the middle is chosen.
pub(super) fn page(layers: usize) -> Editor {
    let mut e = Editor::new(Document::new(3000, 4000, 350));
    e.set_viewport(Viewport { width: 1640.0, height: 2360.0, density: 2.0, insets: [0.0; 4] });
    e.fit();
    let mut ids = Vec::new();
    for k in 0..layers as u32 {
        let id = if k == 0 { e.layer() } else { e.add_layer() };
        ids.push(id);
        let picture = Raster::by_tile(3000, 4000, |tx, ty| {
            if (tx * 5 + ty * 3 + k) % 7 == 0 {
                return None;
            }
            let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
            for (i, p) in (0..TILE * TILE).zip(px.as_chunks_mut::<4>().0) {
                let (x, y) = (tx * TILE + i % TILE, ty * TILE + i / TILE);
                if x < 3000 && y < 4000 && (x / 9 + y / 7 + k) % 3 != 0 {
                    let a = 120 + (x * 7 + y * 3) % 136;
                    *p = [(a / 2) as u8, (a * (k + 1) / 9) as u8, a as u8, a as u8];
                }
            }
            Some(px)
        });
        let l = e.document.layer_mut(id).unwrap();
        l.pixels = picture;
    }
    assert!(e.select_layer(ids[layers / 2]));
    e.flush();
    e
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// The middle and the longest of `took` (milliseconds).
fn told(mut took: Vec<f64>) -> String {
    took.sort_by(f64::total_cmp);
    format!("frame {:.1} ms (the longest {:.1})", took[took.len() / 2], took[took.len() - 1])
}

#[test]
#[ignore = "timed"]
fn drag_cost_of_a_gradient() {
    for layers in [3, 8] {
        for (name, new_layer, form) in [
            ("on the layer", false, GradientForm::Line),
            ("ellipse on the layer", false, GradientForm::Ellipse),
            ("as a layer", true, GradientForm::Line),
        ] {
            let mut e = page(layers);
            assert!(e.select_tool_named("Gradient"));
            if let Some(OpSettings::Gradient(g)) = e.tools_mut().op_mut() {
                (g.new_layer, g.form) = (new_layer, form);
            }
            let m = e.to_screen();
            let at = |k: f32| m.apply(Vec2::new(700.0 + 90.0 * k, 600.0 + 130.0 * k));
            assert!(e.stroke_begin(at(0.0), PenState::new(1.0, 0.0)));
            let mut took = Vec::new();
            for k in 1..=15 {
                let t = Instant::now();
                // four of the pen's places a frame
                for j in 1..=4 {
                    e.stroke_to(at(k as f32 - 1.0 + j as f32 / 4.0), PenState::new(1.0, f64::from(k) * 0.016));
                }
                e.flush();
                took.push(ms(t));
            }
            let t = Instant::now();
            e.stroke_end();
            let let_go = ms(t);
            let t = Instant::now();
            e.flush();
            println!("gradient {name}, {layers} layers: {}, let go {let_go:.1} ms, then {:.1}", told(took), ms(t));
        }
    }
}

#[test]
#[ignore = "timed"]
fn drag_cost_of_balloons() {
    for layers in [3, 8] {
        for count in [1, 7, 40] {
            let mut e = page(layers);
            let m = e.to_screen();
            // spread over the page: 5 across, 8 down
            let place =
                |i: usize| Vec2::new(300.0 + 580.0 * ((i * 7) % 5) as f32, 280.0 + 480.0 * ((i * 3) % 8) as f32);
            let mut last = 0.0;
            for i in 0..count {
                let c = place(i);
                assert!(e.comic_begin(m.apply(c - Vec2::new(200.0, 140.0)), ComicTool::Balloon(0)));
                e.comic_to(m.apply(c + Vec2::new(200.0, 140.0)));
                let t = Instant::now();
                assert!(e.comic_release());
                e.flush();
                last = ms(t);
            }
            assert_eq!(e.document().layer(e.layer()).unwrap().balloons.len(), count);
            let c = m.apply(place(count - 1));
            assert!(e.object_press(c));
            e.object_release();
            assert!(e.object_press(c));
            let mut took = Vec::new();
            for k in 1..=10 {
                let t = Instant::now();
                for j in 1..=4 {
                    e.object_to(c + Vec2::new(6.0 * k as f32 + j as f32, 4.0 * k as f32));
                }
                e.flush();
                took.push(ms(t));
            }
            let t = Instant::now();
            e.object_release();
            e.flush();
            println!(
                "balloons {count}, {layers} layers: the last laid {last:.1} ms; dragged {}, let go {:.1} ms",
                told(took),
                ms(t)
            );
        }
    }
}
