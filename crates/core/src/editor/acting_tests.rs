//! Several layers chosen, and folders: what each change does to them, what it leaves, and one undo step
//! for all of it.

use craftstudiopaint_engine::adjust::Correction;
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::{Document, Drop, Layer, LayerId, LayerKind};
use craftstudiopaint_engine::geom::{IRect, Vec2};
use craftstudiopaint_engine::liquify::Liquify;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::text::TextBox;

use super::acting::Act;
use super::adjusting::Change;
use super::{Editor, Viewport};

/// A black block over `r` of layer `id`.
fn block(e: &mut Editor, id: LayerId, r: IRect) {
    let l = e.document.layer_mut(id).unwrap();
    for y in r.y0..r.y1 {
        for x in r.x0..r.x1 {
            l.pixels.set_pixel(x as u32, y as u32, [0, 0, 0, 255]);
        }
    }
}

fn bounds(e: &Editor, id: LayerId) -> IRect {
    e.document().layer(id).unwrap().pixels.painted_bounds()
}

fn pixels(e: &Editor, id: LayerId) -> Raster {
    e.document().layer(id).unwrap().pixels.clone()
}

/// A 400 x 300 canvas, the view one to one, with three layers: a block at (40, 40), one at (160, 40), one at
/// (280, 40), each 40 x 40, nothing chosen but the last.
fn three() -> (Editor, [LayerId; 3]) {
    let mut e = Editor::new(Document::new(400, 300, 72));
    e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
    let a = e.layer();
    let b = e.add_layer();
    let c = e.add_layer();
    for (i, id) in [a, b, c].into_iter().enumerate() {
        let x = 40 + 120 * i as i32;
        block(&mut e, id, IRect::new(x, 40, x + 40, 80));
    }
    (e, [a, b, c])
}

/// The three with the first two in a folder, which alone is chosen.
fn in_folder() -> (Editor, [LayerId; 3], LayerId) {
    let (mut e, [a, b, c]) = three();
    let f = e.add_folder();
    assert!(e.document.move_all(&[a, b], f, Drop::Into));
    assert!(e.select_layer(f));
    (e, [a, b, c], f)
}

fn choose(e: &mut Editor, ids: &[LayerId]) {
    e.select_layer(ids[0]);
    for id in &ids[1..] {
        assert!(e.is_selected(*id) || e.toggle_selected(*id));
    }
    assert_eq!(e.selected_layers().len(), ids.len());
}

/// A push of the liquify tool along `y` = 60 over the whole width.
fn push(e: &mut Editor) -> bool {
    e.set_liquify(Liquify { size: 60.0, strength: 100.0, hardness: 100.0, ..Liquify::default() });
    let s = e.to_screen();
    if !e.liquify_press(s.apply(Vec2::new(5.0, 60.0)), false, false) {
        return false;
    }
    e.liquify_to(s.apply(Vec2::new(395.0, 60.0)), 1.0);
    e.flush();
    e.liquify_release();
    true
}

#[test]
fn liquify_warps_every_layer_chosen_as_one_step() {
    let (mut e, ids) = three();
    let was = ids.map(|id| pixels(&e, id));
    choose(&mut e, &[ids[0], ids[1]]);
    let steps = e.history_done();
    assert!(push(&mut e));
    assert_eq!(e.history_done(), steps + 1);
    assert!(pixels(&e, ids[0]) != was[0] && pixels(&e, ids[1]) != was[1]);
    assert!(pixels(&e, ids[2]) == was[2], "not one that isn't chosen");
    let after = ids.map(|id| pixels(&e, id));
    assert!(e.undo());
    assert!(ids.iter().zip(&was).all(|(id, w)| pixels(&e, *id) == *w));
    assert!(e.redo());
    assert!(ids.iter().zip(&after).all(|(id, w)| pixels(&e, *id) == *w));
    // each as if it had been the only one
    let (mut one, ids) = three();
    one.select_layer(ids[1]);
    assert!(push(&mut one));
    assert!(pixels(&one, ids[1]) == after[1]);
}

#[test]
fn liquify_warps_a_folder_and_passes_over_what_cant_be_changed() {
    let (mut e, ids, f) = in_folder();
    let was = ids.map(|id| pixels(&e, id));
    assert!(push(&mut e));
    assert!(pixels(&e, ids[0]) != was[0] && pixels(&e, ids[1]) != was[1] && pixels(&e, ids[2]) == was[2]);
    assert!(e.undo());
    // a locked layer in it stays, and a hidden one
    e.document.layer_mut(ids[0]).unwrap().locked = true;
    assert!(push(&mut e));
    assert!(pixels(&e, ids[0]) == was[0] && pixels(&e, ids[1]) != was[1]);
    assert!(e.undo());
    e.document.layer_mut(ids[1]).unwrap().visible = false;
    assert!(!e.can_act(Act::Liquify) && !push(&mut e), "nothing left to change");
    // the folder locked: nothing in it
    e.document.layer_mut(ids[1]).unwrap().visible = true;
    e.document.layer_mut(f).unwrap().locked = true;
    assert!(!push(&mut e));
}

#[test]
fn a_linked_mask_is_warped_with_its_layer_and_an_unlinked_one_alone_while_worked_on() {
    let (mut e, ids) = three();
    e.select_layer(ids[0]);
    assert!(e.add_mask());
    let l = e.document.layer_mut(ids[0]).unwrap();
    for (x, y) in (40..80).flat_map(|y| (50..60).map(move |x| (x, y))) {
        l.mask.as_mut().unwrap().hidden.set_pixel(x, y, [0, 0, 0, 255]);
    }
    let mask = |e: &Editor| e.document().layer(ids[0]).unwrap().mask.as_ref().unwrap().hidden.clone();
    let (was, hid) = (pixels(&e, ids[0]), mask(&e));
    e.edit_mask(false);
    assert!(push(&mut e));
    assert!(pixels(&e, ids[0]) != was && mask(&e) != hid);
    assert!(e.undo());
    e.document.layer_mut(ids[0]).unwrap().mask.as_mut().unwrap().linked = false;
    e.edit_mask(true);
    assert!(push(&mut e));
    assert!(pixels(&e, ids[0]) == was && mask(&e) != hid);
}

#[test]
fn the_transform_takes_all_the_layers_chosen_in_one_box() {
    let (mut e, ids) = three();
    choose(&mut e, &[ids[0], ids[2]]);
    let steps = e.history_done();
    assert!(e.can_act(Act::Transform) && e.transform_begin((false, false)));
    let (c, _) = e.transform_frame().unwrap();
    let s = e.to_screen();
    assert!(
        c[0].distance(s.apply(Vec2::new(40.0, 40.0))) < 0.01 && c[2].distance(s.apply(Vec2::new(320.0, 80.0))) < 0.01
    );
    // shown as it goes, all of it
    e.transform_set(|p, _, _| p.offset = Vec2::new(0.0, 100.0));
    e.flush();
    assert_eq!(e.composite().pixel(60, 160), [0, 0, 0, 255]);
    assert_eq!(e.composite().pixel(300, 160), [0, 0, 0, 255]);
    assert_eq!(e.composite().pixel(60, 60), [255, 255, 255, 255]);
    assert_eq!(e.composite().pixel(180, 60), [0, 0, 0, 255], "the one not chosen");
    assert!(e.transform_commit());
    assert_eq!(e.history_done(), steps + 1);
    let there = |e: &Editor| ids.map(|id| bounds(e, id));
    let moved = [IRect::new(40, 140, 80, 180), IRect::new(160, 40, 200, 80), IRect::new(280, 140, 320, 180)];
    let first = [IRect::new(40, 40, 80, 80), IRect::new(160, 40, 200, 80), IRect::new(280, 40, 320, 80)];
    assert_eq!(there(&e), moved);
    assert!(e.undo());
    assert_eq!(there(&e), first);
    assert!(e.redo());
    assert_eq!(there(&e), moved);
    // called off: all as they were; a flip about the box's middle changes their places
    assert!(e.undo() && e.transform_begin((true, false)));
    e.flush();
    e.transform_cancel();
    assert_eq!((there(&e), e.history_done()), (first, steps));
    assert!(e.transform_begin((true, false)) && e.transform_commit());
    assert_eq!(there(&e), [first[2], first[1], first[0]]);
}

#[test]
fn a_folder_is_transformed_with_all_it_holds_the_hidden_too_and_the_locked_stay() {
    let (mut e, ids, _) = in_folder();
    e.document.layer_mut(ids[0]).unwrap().visible = false;
    assert!(e.transform_begin((false, false)));
    // (the box round the hidden one as well: nothing of it is lost)
    let (c, _) = e.transform_frame().unwrap();
    assert!(c[0].distance(e.to_screen().apply(Vec2::new(40.0, 40.0))) < 0.01);
    e.transform_set(|p, _, _| p.offset = Vec2::new(0.0, 50.0));
    assert!(e.transform_commit());
    assert_eq!((bounds(&e, ids[0]).y0, bounds(&e, ids[1]).y0, bounds(&e, ids[2]).y0), (90, 90, 40));
    assert!(e.undo());
    e.document.layer_mut(ids[0]).unwrap().locked = true;
    assert!(e.transform_begin((false, false)));
    e.transform_set(|p, _, _| p.offset = Vec2::new(0.0, 50.0));
    // a file saved meanwhile has them where they were
    assert_eq!(e.document_to_keep().layer(ids[1]).unwrap().pixels.painted_bounds().y0, 40);
    assert!(e.transform_commit());
    assert_eq!((bounds(&e, ids[0]).y0, bounds(&e, ids[1]).y0), (40, 90));
    // all locked: nothing to transform
    e.document.layer_mut(ids[1]).unwrap().locked = true;
    assert!(!e.can_act(Act::Transform) && !e.transform_begin((false, false)));
}

#[test]
fn the_mesh_and_puppet_warp_take_several_layers_too() {
    for puppet in [false, true] {
        let (mut e, ids) = three();
        choose(&mut e, &[ids[0], ids[1]]);
        let was = ids.map(|id| pixels(&e, id));
        assert!(if puppet { e.transform_begin_puppet() } else { e.transform_begin_mesh() });
        if puppet {
            let (sides, _) = e.transform_puppet_screen().unwrap();
            let reach = |x: f32| sides.iter().any(|(a, b)| a.x.min(b.x) < x && a.x.max(b.x) > x);
            assert!(reach(60.0) && reach(180.0), "a mesh over both");
            assert!(!e.transform_commit());
            continue;
        }
        // the mesh's two ends drawn 60 down: both layers follow
        let s = e.to_screen();
        for (k, p) in e.transform_mesh().unwrap().points.clone().into_iter().enumerate() {
            let at = s.apply(p);
            e.transform_press(at, k as f64);
            e.transform_drag(s.apply(p + Vec2::new(0.0, 60.0)), k as f64 + 0.5);
            e.transform_release();
        }
        assert!(e.transform_commit());
        assert!(bounds(&e, ids[0]).y0 > 80 && bounds(&e, ids[1]).y0 > 80);
        assert!(e.undo());
        assert!(ids.iter().zip(&was).all(|(id, w)| pixels(&e, *id) == *w));
    }
}

#[test]
fn lines_texts_and_fills_masks_go_along_and_are_kept_as_what_they_are() {
    let (mut e, ids) = three();
    let text = TextBox::new("Hello", 60.0, 120.0, 20.0, Rgba::BLACK);
    let words = e.document.add_text(Some(ids[2]), text);
    let fill = e.document.add_fill(Some(words), Rgba::from_rgb_hex(0xFF0000));
    // the fill shows over a 40 x 40 square alone
    let l = e.document.layer_mut(fill).unwrap();
    let mut hidden = Raster::new(400, 300);
    for (x, y) in (0..300).flat_map(|y| (0..400).map(move |x| (x, y))) {
        if !((40..80).contains(&x) && (200..240).contains(&y)) {
            hidden.set_pixel(x, y, [0, 0, 0, 255]);
        }
    }
    l.mask = Some(craftstudiopaint_engine::document::Mask { hidden, enabled: true, linked: true });
    choose(&mut e, &[ids[0], words, fill]);
    let shows = |e: &Editor| e.document().shown_box(fill).unwrap();
    assert_eq!(shows(&e), IRect::new(40, 200, 80, 240));
    let (was, before) = (bounds(&e, words), e.document().clone());
    assert!(e.transform_begin((false, false)));
    // twice as large about the box's top left, (40, 40)
    e.transform_set(|p, _, _| {
        let c = p.centre();
        p.scale = (2.0, 2.0);
        p.offset = c - Vec2::new(40.0, 40.0);
    });
    e.flush();
    assert!(e.transform_commit());
    let (now, want) = (bounds(&e, ids[0]), [40, 40, 120, 120]);
    let off = [now.x0, now.y0, now.x1, now.y1].into_iter().zip(want).map(|(a, b): (i32, i32)| (a - b).abs()).max();
    assert!(off.is_some_and(|d| d <= 4), "{now:?} (its edge is smoothed)");
    let l = e.document().layer(words).unwrap();
    assert!((l.kind == LayerKind::Text) && (l.text.as_ref().unwrap().size - 40.0).abs() < 1e-3);
    let now = bounds(&e, words);
    let near = |a: i32, b: i32| (a - (40 + 2 * (b - 40))).abs() <= 4;
    assert!(near(now.x0, was.x0) && near(now.x1, was.x1) && near(now.y0, was.y0), "{was:?} to {now:?}");
    // past the canvas's foot: nothing of the fill left on it, and nothing come in with it
    assert!(e.document().shown_box(fill).is_none());
    assert!(e.undo());
    assert!(*e.document() == before);
}

#[test]
fn a_drag_of_the_object_tool_takes_the_chosen_layers_along_and_a_press_alone_picks_one() {
    let (mut e, ids) = three();
    choose(&mut e, &[ids[0], ids[1]]);
    let steps = e.history_done();
    let s = e.to_screen();
    let at = |x: f32, y: f32| s.apply(Vec2::new(x, y));
    assert!(e.object_press(at(60.0, 60.0)));
    e.object_to(at(70.0, 100.0));
    e.flush();
    e.object_to(at(80.0, 110.0));
    e.object_release();
    assert_eq!(e.history_done(), steps + 1);
    assert_eq!(e.history_names().0.last().map(String::as_str), Some("Move"));
    assert_eq!((bounds(&e, ids[0]).x0, bounds(&e, ids[0]).y0), (60, 90));
    assert_eq!((bounds(&e, ids[1]).x0, bounds(&e, ids[1]).y0), (180, 90));
    assert_eq!(bounds(&e, ids[2]).y0, 40);
    assert_eq!(e.selected_layers().len(), 2, "they stay chosen");
    assert!(e.undo());
    assert_eq!((bounds(&e, ids[0]).y0, bounds(&e, ids[1]).y0), (40, 40));
    assert!(e.redo());
    assert_eq!((bounds(&e, ids[0]).y0, bounds(&e, ids[1]).y0), (90, 90));
    assert!(e.undo());
    // pressed and let go: that one is chosen, nothing moved
    assert!(e.object_press(at(60.0, 60.0)));
    e.object_release();
    assert_eq!((e.history_done(), e.layer()), (steps, ids[0]));
    // a folder with what it holds, by the drawing of a layer in it
    let (mut e, ids, f) = in_folder();
    assert!(e.object_press(at(180.0, 60.0)));
    e.object_to(at(180.0, 90.0));
    e.object_release();
    assert_eq!((bounds(&e, ids[0]).y0, bounds(&e, ids[1]).y0, bounds(&e, ids[2]).y0), (70, 70, 40));
    assert_eq!(e.layer(), f);
    // and by the numbers of an auto action
    assert!(e.move_layer_by(0, -30));
    assert_eq!((bounds(&e, ids[0]).y0, bounds(&e, ids[1]).y0), (40, 40));
}

#[test]
fn delete_fill_and_corrections_go_to_every_layer_chosen() {
    let (mut e, ids) = three();
    choose(&mut e, &[ids[0], ids[1]]);
    let steps = e.history_done();
    assert!(e.clear_layer());
    assert!(ids.map(|id| pixels(&e, id).is_clear()) == [true, true, false]);
    assert!(e.undo() && e.history_done() == steps);
    // inside a selection: that part of each
    e.select_all();
    assert!(e.clear_selected(false));
    assert!(ids.map(|id| bounds(&e, id).is_empty()) == [true, true, false]);
    assert!(e.undo() && e.undo());
    let red = Rgba::from_rgb_hex(0xFF0000);
    assert!(e.fill_layer(red));
    assert!(pixels(&e, ids[0]).pixel(5, 5) == [255, 0, 0, 255] && pixels(&e, ids[1]).pixel(5, 5) == [255, 0, 0, 255]);
    assert!(e.undo());
    let reverse = Change::Correction(Correction::Reverse);
    assert!(e.apply_change(&reverse));
    assert_eq!(ids.map(|id| pixels(&e, id).pixel(60 + 120 * (id != ids[0]) as u32, 60)[0]), [255, 255, 0]);
    assert!(e.undo());
    // set in a dialog: shown on both, one step
    let bright = Change::Correction(Correction::BrightnessContrast { brightness: 60.0, contrast: 0.0 });
    assert!(e.adjust_begin_as(bright.several()));
    e.adjust_show(Some(&bright));
    let lit = |e: &Editor| [pixels(e, ids[0]).pixel(60, 60)[0] > 0, pixels(e, ids[1]).pixel(180, 60)[0] > 0];
    assert_eq!(lit(&e), [true, true]);
    e.adjust_keep(&bright);
    assert_eq!((lit(&e), e.history_done()), ([true, true], steps + 1));
    assert!(e.undo());
    assert_eq!(lit(&e), [false, false]);
    // a folder: its layers cleared, none filled
    let (mut e, ids, _) = in_folder();
    assert!(!e.can_act(Act::Fill) && !e.fill_layer(red));
    assert!(e.clear_layer());
    assert!(ids.map(|id| pixels(&e, id).is_clear()) == [true, true, false]);
}

#[test]
fn every_layer_chosen_is_dragged_into_a_folder_and_out_in_its_order() {
    let (mut e, [a, b, c]) = three();
    let f = e.add_folder();
    choose(&mut e, &[c, a, b]);
    let steps = e.history_done();
    let held = |e: &Editor, f: LayerId| -> Vec<LayerId> {
        e.document().layer(f).unwrap().children.iter().map(|l| l.id).collect()
    };
    assert!(e.move_layer_to(b, f, Drop::Into));
    assert_eq!((held(&e, f), e.history_done()), (vec![a, b, c], steps + 1));
    assert_eq!(e.selected_layers(), vec![a, b, c], "still chosen");
    assert!(e.undo());
    assert!(held(&e, f).is_empty() && e.document().layers.len() == 4);
    assert!(e.redo());
    assert_eq!(held(&e, f), vec![a, b, c]);
    // two of them out again, under the folder
    choose(&mut e, &[c, a]);
    assert!(e.move_layer_to(a, f, Drop::Below));
    let top: Vec<LayerId> = e.document().layers.iter().map(|l| l.id).collect();
    assert_eq!((top, held(&e, f)), (vec![a, c, f], vec![b]));
    // a row that isn't chosen goes alone
    choose(&mut e, &[a, c]);
    assert!(e.move_layer_to(b, a, Drop::Below));
    assert!(held(&e, f).is_empty() && e.document().place(b).unwrap().index == 0);
    // never into itself, and a drop where they are is no step
    choose(&mut e, &[f, a]);
    let steps = e.history_done();
    assert!(!e.move_layer_to(a, f, Drop::Into));
    choose(&mut e, &[a, c]);
    assert!(!e.move_layer_to(a, c, Drop::Above));
    assert_eq!(e.history_done(), steps);
}

/// `n` layers of `w` x `h`, each with stripes of its own all over, all chosen; the view on the whole canvas.
fn big(n: usize, w: u32, h: u32) -> (Editor, Vec<LayerId>) {
    let mut e = Editor::new(Document::new(w, h, 72));
    let (vw, vh) = (w as f32 / 4.0, h as f32 / 4.0);
    e.set_viewport(Viewport { width: vw, height: vh, density: 1.0, insets: [0.0; 4] });
    let mut ids = vec![e.layer()];
    ids.extend((1..n).map(|_| e.add_layer()));
    for (i, id) in ids.iter().enumerate() {
        let made = Raster::by_tile(w, h, |tx, ty| {
            let mut px = vec![0u8; 64 * 64 * 4].into_boxed_slice();
            for (k, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (tx * 64 + k as u32 % 64, ty * 64 + k as u32 / 64);
                let inside = (100..w - 100).contains(&x) && (100..h - 100).contains(&y);
                if inside && ((x + y + 40 * i as u32) / 37).is_multiple_of(3) {
                    *p = [(20 * i) as u8, 40, 90, 128 + (12 * i) as u8];
                    for v in 0..3 {
                        p[v] = p[v].min(p[3]);
                    }
                }
            }
            Some(px)
        });
        e.document.layer_mut(*id).unwrap().pixels = made;
    }
    e.others = ids.iter().copied().filter(|id| *id != e.layer).collect();
    e.flush();
    (e, ids)
}

/// The most any part of any pixel differs.
fn apart(a: &Raster, b: &Raster) -> i32 {
    let mut most = 0;
    for (x, y) in (0..a.height()).step_by(3).flat_map(|y| (0..a.width()).step_by(3).map(move |x| (x, y))) {
        for (p, q) in a.pixel(x, y).iter().zip(b.pixel(x, y)) {
            most = most.max((i32::from(*p) - i32::from(q)).abs());
        }
    }
    most
}

#[test]
fn many_big_layers_show_while_they_go_along_what_they_are_when_kept() {
    let (mut e, ids) = big(4, 1500, 1400);
    // one not chosen in between, the others in two runs round it
    let mut alone = Layer::new(0, String::new(), LayerKind::Raster, 1500, 1400);
    for (x, y) in (300..700).flat_map(|y| (300..900).map(move |x| (x, y))) {
        alone.pixels.set_pixel(x, y, [200, 200, 0, 255]);
    }
    e.document.insert_above(Some(ids[1]), alone);
    e.flush();
    // by whole pixels: the same picture (each run rounded once)
    let shown = |e: &mut Editor| {
        e.flush();
        e.composite().clone()
    };
    assert!(e.transform_begin((false, false)));
    assert!(e.transform.as_ref().is_some_and(|t| t.shown().is_some()), "one picture for each run");
    e.transform_set(|p, _, _| p.offset = Vec2::new(64.0, -33.0));
    let meanwhile = shown(&mut e);
    assert!(e.transform_commit());
    let after = shown(&mut e);
    assert!(apart(&meanwhile, &after) <= 3, "{}", apart(&meanwhile, &after));
    assert!(e.undo());
    let before = shown(&mut e);
    assert!(apart(&before, &after) > 50);
    // and moved by the object tool
    let s = e.to_screen();
    let from = Vec2::new(600.0, 200.0);
    let on = (0..40)
        .map(|k| from + Vec2::new(k as f32, 0.0))
        .find(|p| ids.iter().any(|id| pixels(&e, *id).pixel(p.x as u32, p.y as u32)[3] > 0));
    let on = on.unwrap();
    assert!(e.object_press(s.apply(on)));
    e.object_to(s.apply(on + Vec2::new(64.0, -32.0)));
    let meanwhile = shown(&mut e);
    assert!(e.object_drag.as_ref().is_some_and(|d| d.shown().is_some()));
    e.object_release();
    let moved = shown(&mut e);
    assert!(apart(&meanwhile, &moved) <= 3 && apart(&moved, &before) > 50);
    // with paint past the edges now (100 pixels are clear at first), which comes in again
    for by in [Vec2::new(300.0, 250.0), Vec2::new(-520.0, -430.0), Vec2::new(200.0, 10.0)] {
        assert!(e.transform_begin((false, false)));
        assert!(e.transform.as_ref().is_some_and(|t| t.shown().is_some()), "one picture for each run");
        e.transform_set(|p, _, _| p.offset = by);
        let meanwhile = shown(&mut e);
        assert!(e.transform_commit());
        let after = shown(&mut e);
        assert!(apart(&meanwhile, &after) <= 3, "by {by:?}: {}", apart(&meanwhile, &after));
    }
    assert!(e.document().layer(ids[0]).unwrap().pixels.off_tiles().next().is_some());
    let on = (0..1200)
        .map(|x| Vec2::new(x as f32, 400.0))
        .find(|p| ids.iter().any(|id| pixels(&e, *id).pixel(p.x as u32, p.y as u32)[3] > 0));
    let on = on.unwrap();
    assert!(e.object_press(s.apply(on)));
    e.object_to(s.apply(on + Vec2::new(120.0, 180.0)));
    let meanwhile = shown(&mut e);
    assert!(e.object_drag.as_ref().is_some_and(|d| d.shown().is_some()));
    e.object_release();
    assert!(apart(&meanwhile, &shown(&mut e)) <= 3);
}

/// How long a frame takes while ten layers of 3000 x 4000 go along together, beside one alone. Run by hand
/// (`--ignored`) in a release build: the numbers are the machine's.
#[test]
#[ignore = "a measurement"]
fn ten_layers_of_twelve_million_pixels_go_along() {
    use std::time::Instant;
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    for n in [1, 10] {
        let (mut e, ids) = big(n, 3000, 4000);
        let began = Instant::now();
        assert!(e.transform_begin((false, false)));
        e.flush();
        let begin = ms(began);
        let turn = Instant::now();
        for k in 0..5 {
            e.transform_set(|p, _, _| p.angle = 3.0 + k as f32);
            e.flush();
        }
        let turn = ms(turn) / 5.0;
        let keep = Instant::now();
        assert!(e.transform_commit());
        e.flush();
        let keep = ms(keep);
        let s = e.to_screen();
        let drawn = |p: &Vec2| pixels(&e, ids[0]).pixel(p.x as u32, p.y as u32)[3] > 0;
        let from = (0..200).map(|k| Vec2::new(1500.0 + k as f32, 2000.0)).find(drawn).unwrap();
        let drag = |e: &mut Editor| -> f64 {
            let started = e.object_press(s.apply(from));
            let t = Instant::now();
            for k in 1..=5 {
                e.object_to(s.apply(from + Vec2::new(12.0 * k as f32, 20.0 * k as f32)));
                e.flush();
            }
            let each = ms(t) / 5.0;
            e.object_release();
            if started { each } else { f64::NAN }
        };
        let moved = drag(&mut e);
        e.set_liquify(Liquify { size: 600.0, ..Liquify::default() });
        assert!(e.liquify_press(s.apply(from), false, false));
        let warp = Instant::now();
        for k in 1..=5 {
            e.liquify_to(s.apply(from + Vec2::new(60.0 * k as f32, 0.0)), 1.0);
            e.flush();
        }
        let warp = ms(warp) / 5.0;
        e.liquify_release();
        println!(
            "TIMES {n} layers: begin {begin:.0} ms, a turned frame {turn:.0}, kept {keep:.0}, a moved frame {moved:.0}, a warped frame {warp:.0}"
        );
    }
}
