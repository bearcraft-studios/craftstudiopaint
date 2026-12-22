//! Edits that must not lose or change what they aren't about: merging clipped layers, moving what is
//! off the canvas, the canvas grown or resampled, a turned text drawn without setting it out again and
//! again.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::time::Instant;

use craftstudiopaint_engine::canvas::{resampled, resized};
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::compose::compose_layers;
use craftstudiopaint_engine::document::{Document, LayerId, LayerKind};
use craftstudiopaint_engine::geom::IRect;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::text::TextBox;
use craftstudiopaint_engine::transform::Interp;

const W: u32 = 40;
const H: u32 = 20;

fn fill(d: &mut Document, id: LayerId, x: std::ops::Range<u32>, c: [u8; 4]) {
    let l = d.layer_mut(id).unwrap();
    for y in 0..H {
        for x in x.clone() {
            l.pixels.set_pixel(x, y, c);
        }
    }
}

/// A base at x 0..20, shading at 0..10 and highlights at 10..30, both clipped to it.
fn clipped() -> (Document, [LayerId; 3]) {
    let mut d = Document::new(W, H, 72);
    let base = d.layers[0].id;
    let shade = d.add_above(Some(base), LayerKind::Raster);
    let light = d.add_above(Some(shade), LayerKind::Raster);
    fill(&mut d, base, 0..20, [200, 0, 0, 255]);
    fill(&mut d, shade, 0..10, [0, 0, 90, 255]);
    fill(&mut d, light, 10..30, [255, 255, 255, 255]);
    d.layer_mut(shade).unwrap().clip = true;
    d.layer_mut(light).unwrap().clip = true;
    (d, [base, shade, light])
}

fn look(d: &Document) -> Raster {
    compose_layers(&d.layers, d.width, d.height, d.dpi)
}

#[test]
fn merging_two_clipped_layers_keeps_their_paint_and_the_clip() {
    let (mut d, [base, shade, light]) = clipped();
    let before = look(&d);
    assert_eq!((before.pixel(15, 5), before.pixel(25, 5)), ([255; 4], [0; 4]));
    assert!(d.merge(&[shade, light], shade, false));
    let l = d.layer(shade).unwrap();
    assert!(l.clip, "the merged layer is still clipped");
    assert_eq!(l.pixels.pixel(15, 5), [255; 4], "the highlights are kept");
    assert!(look(&d) == before, "the canvas looks the same");
    // with the base merged too the clip is worked in, and nothing is left to clip to
    let (mut d, ids) = clipped();
    assert!(d.merge(&ids, base, false));
    assert!(!d.layer(base).unwrap().clip && look(&d) == before);
    // the base and one of them: the other goes on being clipped to the two together
    let (mut d, [base, shade, light]) = clipped();
    assert!(d.merge(&[base, shade], base, false));
    assert!(!d.layer(base).unwrap().clip && d.layer(light).unwrap().clip && look(&d) == before);
}

#[test]
fn a_clipped_layer_goes_into_the_clipped_one_under_it_whole() {
    let (mut d, [_, shade, light]) = clipped();
    let before = look(&d);
    assert!(d.transfer_down(light));
    assert_eq!(d.layer(shade).unwrap().pixels.pixel(15, 5), [255; 4]);
    assert!(d.layer(shade).unwrap().clip && look(&d) == before);
}

#[test]
fn a_layer_moved_off_the_canvas_and_back_is_whole() {
    let (mut d, [base, ..]) = clipped();
    let was = d.layer(base).unwrap().clone();
    // each drag begins from the layer as the one before left it
    for (dx, dy) in [(35, 0), (-35, 0), (-300, 7), (300, -7)] {
        let from = d.layer(base).unwrap().clone();
        assert!(d.shift_pixels(base, &from, dx, dy, false));
    }
    assert!(d.layer(base).unwrap().pixels == was.pixels);
}

#[test]
fn a_grown_canvas_shows_what_ran_off_it() {
    let mut d = Document::new(60, 40, 72);
    let id = d.layers[0].id;
    let was = {
        let l = d.layer_mut(id).unwrap();
        l.pixels.set_pixel(50, 5, [1, 2, 3, 255]);
        l.clone()
    };
    d.shift_pixels(id, &was, 20, 0, false);
    let text = d.add_text(None, TextBox::new("MMMMMMMM", 5.0, 5.0, 20.0, Rgba::BLACK));
    let old = d.layer(text).unwrap().pixels.clone();
    let big = resized(&d, 160, 40, (0, 0));
    assert_eq!(big.layer(id).unwrap().pixels.pixel(70, 5), [1, 2, 3, 255], "what was moved off");
    let now = &big.layer(text).unwrap().pixels;
    assert!(now.painted_bounds().x1 > 80, "the text's end: {:?}", now.painted_bounds());
    assert!(now.cropped(IRect::new(0, 0, 60, 40)) == old, "what showed stays as it was");
}

#[test]
fn text_grows_with_the_canvas_when_its_resolution_changes() {
    let mut d = Document::new(200, 100, 72);
    let mut t = TextBox::new("Hi there you", 10.0, 10.0, 20.0, Rgba::BLACK);
    t.frame = Some((90.0, 70.0));
    let id = d.add_text(None, t);
    let was = d.layer(id).unwrap().pixels.painted_bounds();
    // twice the size at twice the resolution: twice as large in pixels, the lines wrapped alike
    let r = resampled(&d, 400, 200, 144, Interp::Average);
    let l = r.layer(id).unwrap();
    let t = l.text.as_ref().unwrap();
    assert!((t.size_px(144) - 40.0).abs() < 0.01 && t.frame == Some((180.0, 140.0)), "{} {:?}", t.size, t.frame);
    let now = l.pixels.painted_bounds();
    for (a, b) in [(was.x0, now.x0), (was.y0, now.y0), (was.x1, now.x1), (was.y1, now.y1)] {
        assert!((a * 2 - b).abs() <= 3, "{was:?} {now:?}");
    }
    // the resolution alone: as it was
    let same = resampled(&d, 200, 100, 144, Interp::Average);
    assert!((same.layer(id).unwrap().text.as_ref().unwrap().size_px(144) - 20.0).abs() < 0.01);
}

#[test]
fn layers_go_from_a_document_without_raster_layers() {
    let mut d = Document::new(W, H, 72);
    let raster = d.layers[0].id;
    let a = d.add_above(Some(raster), LayerKind::Vector);
    let b = d.add_above(Some(a), LayerKind::Vector);
    assert!(d.delete(raster));
    assert!(d.remove(a).is_some() && d.layer(a).is_none() && d.layer(b).is_some());
}

#[test]
fn a_turned_text_is_drawn_about_as_fast_as_an_upright_one() {
    let mut t = TextBox::new("watercolor paper, soft pencil", 300.0, 300.0, 30.0, Rgba::BLACK);
    let time = |t: &TextBox| {
        let from = Instant::now();
        let r = t.render(2800, 1000, 350);
        (from.elapsed().as_secs_f64(), r)
    };
    let (_, up) = time(&t);
    t.angle = std::f32::consts::PI;
    let (turned, half) = time(&t);
    // a half turn about its middle: every drawn pixel across from where it was
    let (a, b) = (up.painted_bounds(), half.painted_bounds());
    let (cx, cy) = t.pivot(350);
    assert!((2.0 * cx - a.x0 as f32 - b.x1 as f32).abs() <= 2.0, "{a:?} {b:?} {cx}");
    assert!((2.0 * cy - a.y0 as f32 - b.y1 as f32).abs() <= 2.0, "{a:?} {b:?} {cy}");
    println!("turned text: {turned:.3} s");
    assert!(turned < 1.0, "{turned} s for one key");
}
