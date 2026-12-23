//! Merge with layer below keeps what is seen: every pixel of the whole canvas before and after.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::comic::{Balloon, BalloonShape};
use craftstudiopaint_engine::compose;
use craftstudiopaint_engine::document::{Document, Layer, LayerBlend, LayerId, LayerKind, Mask};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::raster::TILE;
use craftstudiopaint_engine::subtool::BlendMode;

use super::{Editor, PenState, Viewport};

const N: u32 = TILE;
const OVER: LayerBlend = LayerBlend::Mode(BlendMode::Multiply);
const NORMAL: LayerBlend = LayerBlend::Mode(BlendMode::Normal);

/// A small canvas: an opaque ground of two colours, then two empty layers over it, the top chosen.
fn stack() -> (Editor, [LayerId; 3]) {
    let mut e = Editor::new(Document::new(N, N, 72));
    let ground = e.layer();
    paint(&mut e, ground, (0, 0, N, N), [200, 180, 90, 255]);
    paint(&mut e, ground, (0, 0, N / 2, N), [60, 120, 220, 255]);
    let (lower, upper) = (e.add_layer(), e.add_layer());
    (e, [ground, lower, upper])
}

fn change(e: &mut Editor, id: LayerId, f: impl FnOnce(&mut Layer)) {
    f(e.document.layer_mut(id).expect("the layer"));
}

fn paint(e: &mut Editor, id: LayerId, (x0, y0, x1, y1): (u32, u32, u32, u32), c: [u8; 4]) {
    change(e, id, |l| {
        for y in y0..y1 {
            for x in x0..x1 {
                l.pixels.set_pixel(x, y, c);
            }
        }
    });
}

/// Every pixel the canvas shows, tile by tile (what a tile holds past the canvas too).
fn seen(e: &Editor) -> Vec<[f32; 4]> {
    let (across, down) = (e.document().width.div_ceil(TILE), e.document().height.div_ceil(TILE));
    (0..across * down).flat_map(|i| compose::compose_tile(e.document(), i % across, i / across)).collect()
}

/// The largest difference between two pictures, in levels of 255.
fn apart(a: &[[f32; 4]], b: &[[f32; 4]]) -> f32 {
    a.iter().zip(b).flat_map(|(a, b)| a.iter().zip(b).map(|(a, b)| (a - b).abs() * 255.0)).fold(0.0, f32::max)
}

/// Merges the chosen layer down as one step and compares the pictures; back after undo.
fn merged(e: &mut Editor, case: &str) {
    let before = seen(e);
    let (steps, layers) = (e.history_names().0.len(), e.document().all().len());
    assert!(e.can_merge_down() && e.merge_down(), "{case}");
    let after = seen(e);
    let far = apart(&before, &after);
    // (a layer's pixels are whole levels: half of one is lost where paint is see-through)
    assert!(far <= 1.0, "{case}: {far} levels apart");
    assert_eq!(e.history_names().0.len(), steps + 1, "{case}");
    assert!(e.undo() && e.document().all().len() == layers, "{case}");
    assert_eq!(apart(&before, &seen(e)), 0.0, "{case}: undone");
    assert!(e.redo(), "{case}");
}

#[test]
fn merging_down_shows_the_same_picture_to_the_pixel() {
    let (a, b) = ([230, 40, 60, 255], [40, 200, 120, 255]);
    let all = (0, 0, N, N);
    // two see-through layers
    let (mut e, [_, lower, upper]) = stack();
    paint(&mut e, lower, (4, 4, 50, 40), a);
    paint(&mut e, upper, (20, 10, 60, 60), b);
    change(&mut e, lower, |l| l.opacity = 0.7);
    change(&mut e, upper, |l| l.opacity = 0.5);
    merged(&mut e, "opacities");
    // a mode over opaque paint
    let (mut e, [_, lower, upper]) = stack();
    paint(&mut e, lower, all, a);
    paint(&mut e, upper, (20, 10, 60, 60), b);
    change(&mut e, upper, |l| l.blend = OVER);
    merged(&mut e, "multiply on opaque paint");
    // two layers of one mode keep it: the ground under them still shows through
    let (mut e, [_, lower, upper]) = stack();
    paint(&mut e, lower, all, a);
    paint(&mut e, upper, (20, 10, 60, 60), b);
    for id in [lower, upper] {
        change(&mut e, id, |l| l.blend = OVER);
    }
    merged(&mut e, "two multiply layers");
    assert_eq!(e.document().layer(lower).expect("it").blend, OVER);
    // the upper clipped to the lower, both clipped to the ground, the lower alone clipped to it
    for (low, up) in [(false, true), (true, true), (true, false)] {
        let (mut e, [ground, lower, upper]) = stack();
        change(&mut e, ground, |l| {
            for y in 0..N {
                for x in 40..N {
                    l.pixels.set_pixel(x, y, [0; 4]);
                }
            }
        });
        paint(&mut e, lower, (4, 4, 56, 40), a);
        paint(&mut e, upper, if up { (20, 10, 60, 60) } else { (20, 10, 36, 60) }, b);
        change(&mut e, lower, |l| l.clip = low);
        change(&mut e, upper, |l| l.clip = up);
        merged(&mut e, &format!("clip: lower {low}, upper {up}"));
        assert_eq!(e.document().layer(lower).expect("it").clip, low);
    }
    // masks on either, worked in
    for on_lower in [false, true] {
        let (mut e, [_, lower, upper]) = stack();
        paint(&mut e, lower, (4, 4, 50, 40), a);
        paint(&mut e, upper, (20, 10, 60, 60), b);
        change(&mut e, if on_lower { lower } else { upper }, |l| {
            let mut m = Mask::clear(N, N);
            for y in 0..30 {
                for x in 0..N {
                    m.hidden.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
            l.mask = Some(m);
        });
        merged(&mut e, &format!("mask, on the lower {on_lower}"));
        assert!(e.document().layer(lower).expect("it").mask.is_none());
    }
    // a folder of two onto a layer, and a layer onto a folder
    for folder_above in [true, false] {
        let (mut e, [_, lower, upper]) = stack();
        paint(&mut e, lower, all, a);
        paint(&mut e, upper, (20, 10, 60, 60), b);
        let into = if folder_above { upper } else { lower };
        e.select_layer(into);
        assert!(e.group_selected());
        let folder = e.layer();
        change(&mut e, folder, |l| l.opacity = 0.5);
        change(&mut e, into, |l| l.opacity = 0.8);
        e.select_layer(if folder_above { folder } else { upper });
        merged(&mut e, &format!("folder above {folder_above}"));
        assert_eq!(e.document().all().len(), 2);
        assert_eq!(e.document().layer(e.layer()).expect("it").kind, LayerKind::Raster);
    }
}

#[test]
fn the_merged_layer_keeps_the_lowers_settings() {
    let (mut e, [_, lower, upper]) = stack();
    change(&mut e, lower, |l| {
        l.name = "Shade".into();
        (l.lock_alpha, l.reference, l.palette) = (true, true, Some(0xFF5A5A));
        l.opacity = 0.5;
    });
    change(&mut e, upper, |l| (l.name, l.palette) = ("Light".into(), Some(0x7878FF)));
    assert!(e.merge_down());
    let l = e.document().layer(lower).expect("the lower");
    assert_eq!((l.name.as_str(), l.opacity, l.blend, e.layer()), ("Shade", 1.0, NORMAL, lower));
    assert_eq!((l.lock_alpha, l.reference, l.palette), (true, true, Some(0xFF5A5A)));
}

#[test]
fn a_kept_mask_stays_over_the_two() {
    let (mut e, [_, lower, upper]) = stack();
    paint(&mut e, upper, (0, 0, N, N), [40, 200, 120, 255]);
    change(&mut e, lower, |l| {
        let mut m = Mask::clear(N, N);
        m.hidden.set_pixel(5, 5, [0, 0, 0, 255]);
        l.mask = Some(m);
    });
    let ground = seen(&e);
    assert!(e.merge_asks_mask() && e.merge_down_keeping(true));
    let l = e.document().layer(lower).expect("the lower");
    assert!(l.mask.is_some() && l.pixels.pixel(5, 5) == [40, 200, 120, 255]);
    let now = seen(&e);
    let at = |x: usize| 5 * N as usize + x;
    assert_eq!(now[at(6)], ground[at(6)]);
    assert!((now[at(5)][0] * 255.0 - 60.0).abs() < 1.0, "the ground shows where the mask hides: {:?}", now[at(5)]);
}

#[test]
fn vector_lines_merged_stay_lines_and_balloons_stay_balloons() {
    let mut e = Editor::new(Document::new(200, 200, 72));
    e.set_viewport(Viewport { width: 200.0, height: 200.0, density: 1.0, insets: [0.0; 4] });
    e.actual_size();
    let mut lines = Vec::new();
    for y in [60.0, 90.0] {
        e.add_vector_layer();
        lines.push(e.layer());
        e.select_tool_named("Pen");
        let m = e.to_screen();
        let (a, b) = (m.apply(Vec2::new(20.0, y)), m.apply(Vec2::new(180.0, 150.0 - y)));
        e.stroke_begin_as(a, PenState::new(1.0, 0.0), false);
        for k in 1..=40 {
            e.stroke_to(a.lerp(b, k as f32 / 40.0), PenState::new(1.0, f64::from(k) * 0.01));
        }
        e.stroke_end();
    }
    let before = seen(&e);
    assert!(e.merge_down());
    let l = e.document().layer(lines[0]).expect("the lower");
    assert_eq!((l.kind, l.strokes.len()), (LayerKind::Vector, 2));
    assert!(apart(&before, &seen(&e)) <= 1.0);
    // see-through, it is a picture that looks the same
    assert!(e.undo());
    e.select_layer(lines[1]);
    e.set_layer_opacity(0.5);
    let before = seen(&e);
    assert!(e.merge_down());
    assert_eq!(e.document().layer(lines[0]).expect("the lower").kind, LayerKind::Raster);
    assert!(apart(&before, &seen(&e)) <= 1.0);
    // two balloons on one layer, each with its text; a text onto a drawing a picture
    let mut e = Editor::new(Document::new(N, N, 72));
    let boxed = |x: f32| BalloonShape::Box {
        from: Vec2::new(x, 8.0),
        to: Vec2::new(x + 20.0, 40.0),
        round: 0.0,
        ellipse: false,
    };
    let mut ids = Vec::new();
    for x in [4.0, 36.0] {
        let above = ids.last().copied();
        ids.push(e.document.add_balloon(above, Balloon::new(boxed(x), 2.0, Rgba::BLACK, Rgba::WHITE)));
    }
    e.select_layer(ids[1]);
    merged(&mut e, "balloons");
    let l = e.document().layer(ids[0]).expect("the lower");
    assert_eq!((l.kind, l.balloons.len()), (LayerKind::Balloon, 2));
    let mut e = stack().0;
    let lower = e.layer();
    paint(&mut e, lower, (4, 4, 50, 40), [230, 40, 60, 255]);
    e.add_text_layer("ab");
    merged(&mut e, "a text onto a drawing");
    assert_eq!(e.document().layer(lower).expect("the lower").kind, LayerKind::Raster);
}

#[test]
fn hidden_layers_and_empty_folders_are_left_out_of_merging() {
    let (mut e, [ground, lower, upper]) = stack();
    e.set_layer_visible(upper, false);
    assert!(!e.can_merge_down() && !e.merge_down(), "a hidden layer");
    // merge selected leaves it where it is, hidden
    paint(&mut e, upper, (0, 0, 9, 9), [1, 2, 3, 255]);
    e.select_layer(lower);
    assert!(e.toggle_selected(ground) && e.toggle_selected(upper));
    change(&mut e, lower, |l| l.draft = true);
    assert!(e.can_merge_selected() && e.merge_selected());
    let left = e.document().layer(upper).expect("the hidden one stays");
    assert!(!left.visible && left.pixels.pixel(3, 3) == [1, 2, 3, 255]);
    assert_eq!((e.document().layers.len(), e.layer()), (2, lower));
    assert!(!e.document().layer(lower).expect("it").draft);
    let folder = e.add_folder();
    assert_eq!(e.layer(), folder);
    assert!(!e.can_merge_down(), "a folder with nothing in it");
}
