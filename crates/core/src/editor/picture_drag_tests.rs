//! A picture dragged with the object tool (moved, scaled, turned), balloons and lines too: the pointer's moves
//! cost next to nothing, the frames show it, and let go it is drawn in full, as one step.

use std::time::Instant;

use craftstudiopaint_engine::document::{Document, LayerId};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::raster::{Raster, TILE, TILE_BYTES};

use super::{Editor, PenState, Viewport};

/// A picture `w` × `h` as a photo is: next to no pixel like the one beside it.
fn photo(w: u32, h: u32) -> Raster {
    Raster::by_tile(w, h, |tx, ty| {
        let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
        let mut r = 0x9E37_79B9u32 ^ (tx * 7919 + ty * 104_729 + 1);
        for (i, p) in (0..TILE * TILE).zip(px.as_chunks_mut::<4>().0) {
            let (x, y) = (tx * TILE + i % TILE, ty * TILE + i / TILE);
            r ^= r << 13;
            r ^= r >> 17;
            r ^= r << 5;
            if x < w && y < h {
                *p = [(x / 11 + (r & 15)) as u8, (y / 13 + ((r >> 8) & 15)) as u8, 90 + ((r >> 16) & 31) as u8, 255];
            }
        }
        Some(px)
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Move,
    Scale,
    Turn,
}

const WAYS: [Way; 3] = [Way::Move, Way::Scale, Way::Turn];

/// An editor whose canvas shows whole on a `screen`, a photo brought in and picked with the object tool.
fn with_photo(canvas: (u32, u32), photo_size: (u32, u32), screen: (f32, f32)) -> Editor {
    let mut e = Editor::new(Document::new(canvas.0, canvas.1, 350));
    e.set_viewport(Viewport { width: screen.0, height: screen.1, density: 2.0, insets: [0.0; 4] });
    e.fit();
    assert!(e.import_picture("Photo", photo(photo_size.0, photo_size.1), false));
    let middle = e.to_screen().apply(e.image_material().unwrap().centre);
    assert!(e.object_press(middle));
    e.object_release();
    e.flush();
    e
}

/// Where a drag of the picture `way` starts and ends on the screen: moved over the canvas's edge, made larger
/// past it, turned.
fn hold(e: &Editor, way: Way) -> (Vec2, Vec2) {
    let f = e.object_frame().unwrap();
    let across = f.corners[1] - f.corners[0];
    match way {
        Way::Move => {
            let middle = (f.corners[0] + f.corners[2]) * 0.5;
            (middle, middle + across * 0.4)
        }
        Way::Scale => (f.corners[2], f.corners[2] + across * 1.5),
        Way::Turn => (f.turn, f.turn + across * 0.4),
    }
}

/// The longest the pointer's moves and the frames took, the letting go and the frame after it, and all of it
/// (milliseconds); and the moves together.
#[derive(Debug, Default)]
struct Took {
    moves: f64,
    move_most: f64,
    frame_most: f64,
    let_go: f64,
    last: f64,
    all: f64,
}

/// Drags from `from` to `to` in `frames` frames, `each` of the pointer's moves in every one.
fn dragged(e: &mut Editor, (from, to): (Vec2, Vec2), frames: u32, each: u32) -> Took {
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    let mut took = Took::default();
    assert!(e.object_press(from));
    e.flush();
    let start = Instant::now();
    for i in 1..=frames * each {
        let t = Instant::now();
        e.object_to(from.lerp(to, i as f32 / (frames * each) as f32));
        let one = ms(t);
        took.moves += one;
        took.move_most = took.move_most.max(one);
        if i % each == 0 {
            let t = Instant::now();
            e.flush();
            took.frame_most = took.frame_most.max(ms(t));
        }
    }
    let t = Instant::now();
    e.object_to(to);
    e.object_release();
    took.let_go = ms(t);
    let t = Instant::now();
    e.flush();
    took.last = ms(t);
    took.all = ms(start);
    took
}

/// The chosen layer is what its placing draws, and the canvas shows what a document opened with it does.
fn drawn_in_full(e: &mut Editor, case: &str) {
    let (w, h) = e.canvas_size();
    let l = e.document().layer(e.layer()).unwrap();
    assert!(l.pixels == l.material.as_ref().unwrap().render(w, h), "{case}: the layer");
    e.flush();
    let mut fresh = Editor::new(e.document().clone());
    fresh.flush();
    assert!(e.composite() == fresh.composite(), "{case}: the canvas");
}

fn stamp(e: &Editor, id: LayerId) -> u64 {
    e.document().layer(id).unwrap().pixels.stamp()
}

#[test]
fn let_go_a_picture_is_drawn_in_full_and_is_one_step_to_undo() {
    // (seen four times smaller: a draft left standing would show)
    let mut e = with_photo((900, 700), (400, 300), (225.0, 175.0));
    for way in WAYS {
        for (frames, each) in [(3, 4), (1, 1)] {
            let case = format!("{way:?} {frames}");
            let (before, steps) = (e.document().clone(), e.history_done());
            let path = hold(&e, way);
            dragged(&mut e, path, frames, each);
            drawn_in_full(&mut e, &case);
            assert_eq!(e.history_done(), steps + 1, "{case}");
            assert_eq!(e.history_names().0.last().map(String::as_str), Some("Transformation"));
            let after = e.document().clone();
            assert!(after != before, "{case}");
            assert!(e.undo());
            assert!(*e.document() == before, "{case}: undone");
            e.flush();
            drawn_in_full(&mut e, &case);
            assert!(e.redo());
            assert!(*e.document() == after, "{case}: done again");
            drawn_in_full(&mut e, &case);
            assert!(e.undo());
        }
    }
}

#[test]
fn a_picture_let_go_where_it_was_is_as_it_was() {
    let mut e = with_photo((900, 700), (400, 300), (225.0, 175.0));
    let (before, steps) = (e.document().clone(), e.history_done());
    let (from, to) = hold(&e, Way::Move);
    assert!(e.object_press(from));
    e.object_to(to);
    e.flush();
    e.object_to(from);
    e.object_release();
    assert!(*e.document() == before && e.history_done() == steps);
    drawn_in_full(&mut e, "back");
}

#[test]
fn the_pointers_moves_draw_nothing_themselves() {
    let mut e = with_photo((900, 700), (400, 300), (450.0, 350.0));
    let picture = e.layer();
    // a balloon and a vector line in layers of their own, off the picture and its handles
    let at = |e: &Editor, x: f32, y: f32| e.to_screen().apply(Vec2::new(x, y));
    let (a, b) = (at(&e, 60.0, 60.0), at(&e, 240.0, 180.0));
    assert!(e.comic_begin(a, super::comic::ComicTool::Balloon(2)));
    e.comic_to(b);
    e.comic_release();
    let balloon = e.layer();
    e.add_vector_layer();
    let line = e.layer();
    e.select_tool_named("Pen");
    let (a, b) = (at(&e, 500.0, 600.0), at(&e, 800.0, 600.0));
    e.stroke_begin_as(a, PenState::new(1.0, 0.0), false);
    for k in 1..=20 {
        e.stroke_to(a.lerp(b, k as f32 / 20.0), PenState::new(1.0, f64::from(k) * 0.01));
    }
    e.stroke_end();
    for (id, x, y, below) in [(picture, 450.0, 350.0, 0.0), (balloon, 150.0, 120.0, 0.0), (line, 610.0, 600.0, 60.0)] {
        // picked, then dragged (a line by its box)
        assert!(e.select_layer(id));
        assert!(e.object_press(at(&e, x, y)));
        e.object_release();
        e.flush();
        assert_eq!(e.layer(), id);
        let from = at(&e, x, y + below);
        let (before, steps) = (e.document().clone(), e.history_done());
        assert!(e.object_press(from));
        for turn in 0..3 {
            let was = stamp(&e, id);
            for k in 1..=5 {
                e.object_to(from + Vec2::new(3.0 * k as f32, 5.0 * turn as f32));
            }
            assert_eq!(stamp(&e, id), was, "{id}: nothing drawn before the frame");
            e.flush();
            assert_ne!(stamp(&e, id), was, "{id}: and drawn by it");
        }
        e.object_to(from + Vec2::new(20.0, -9.0));
        e.object_release();
        assert_eq!(e.history_done(), steps + 1);
        let mut anew = e.document().clone();
        anew.redraw(id);
        assert!(anew == *e.document(), "the picture of what was dragged");
        assert!(e.undo() && *e.document() == before);
    }
}

#[test]
fn a_command_in_the_middle_of_a_drag_finds_it_let_go() {
    let mut e = with_photo((900, 700), (400, 300), (225.0, 175.0));
    let id = e.layer();
    let ground = e.document().layers[0].id;
    for way in WAYS {
        let (before, steps) = (e.document().clone(), e.history_done());
        let (from, to) = hold(&e, way);
        let part = |e: &mut Editor| {
            assert!(e.object_press(from));
            for k in 1..=3 {
                e.object_to(from.lerp(to, k as f32 / 5.0));
                e.flush();
            }
            e.object_to(from.lerp(to, 0.8));
        };
        part(&mut e);
        // a file kept just then has the layer as it was
        let kept = e.document_to_keep();
        assert!(kept.layer(id) == before.layer(id), "{way:?}");
        // another layer chosen: the drag is over, a step, and what the pointer still sends does nothing
        assert!(e.select_layer(ground));
        assert_eq!(e.history_done(), steps + 1, "{way:?}");
        let after = e.document().clone();
        e.object_to(to);
        e.object_release();
        assert!(*e.document() == after);
        assert!(e.select_layer(id));
        drawn_in_full(&mut e, &format!("{way:?}"));
        assert!(e.undo() && *e.document() == before, "{way:?}");
        // an undo in the middle of it takes the drag back, and it can be done again
        let picked = e.to_screen().apply(e.image_material().unwrap().centre);
        assert!(e.object_press(picked));
        e.object_release();
        part(&mut e);
        assert!(e.undo());
        assert!(*e.document() == before, "{way:?}: undone in the middle");
        assert!(e.redo());
        drawn_in_full(&mut e, &format!("{way:?} done again"));
        assert!(e.undo());
    }
}

#[test]
fn the_view_changed_in_the_middle_of_a_drag_shows_the_picture_as_fine() {
    let mut e = with_photo((900, 700), (400, 300), (225.0, 175.0));
    let (from, to) = hold(&e, Way::Scale);
    assert!(e.object_press(from));
    e.object_to(to);
    e.flush();
    let full = e.image_material().unwrap().render(900, 700);
    let shown = |e: &Editor| {
        let px = &e.document().layer(e.layer()).unwrap().pixels;
        (400..500).filter(|x| px.pixel(*x, 350) != full.pixel(*x, 350)).count()
    };
    assert!(shown(&e) > 50, "seen from afar: a draft");
    e.actual_size();
    e.flush();
    assert_eq!(shown(&e), 0, "seen pixel for pixel");
    // nothing new to show: not drawn once more
    let was = stamp(&e, e.layer());
    e.flush();
    assert_eq!(stamp(&e, e.layer()), was);
    e.object_release();
    drawn_in_full(&mut e, "let go");
}

/// Two photos larger than the canvas, both chosen.
fn two_photos() -> (Editor, [LayerId; 2]) {
    let mut e = with_photo((900, 700), (700, 500), (225.0, 175.0));
    let one = e.layer();
    let grown = |e: &mut Editor| {
        let path = hold(e, Way::Scale);
        dragged(e, path, 1, 1);
        let c = e.image_material().unwrap().corners();
        assert!(c[2].x > 900.0 && c[2].y > 700.0, "past the canvas's edges: {c:?}");
    };
    grown(&mut e);
    assert!(e.import_picture("Second", photo(600, 500), false));
    let two = e.layer();
    let middle = e.to_screen().apply(e.image_material().unwrap().centre);
    assert!(e.object_press(middle));
    e.object_release();
    grown(&mut e);
    assert!(e.toggle_selected(one));
    e.flush();
    (e, [one, two])
}

fn in_full(e: &Editor, ids: [LayerId; 2]) -> bool {
    ids.iter().all(|id| {
        let l = e.document().layer(*id).unwrap();
        l.pixels == l.material.as_ref().unwrap().render(900, 700)
    })
}

#[test]
fn several_pictures_dragged_together_are_drafts_until_they_are_let_go() {
    let (mut e, ids) = two_photos();
    let (before, steps) = (e.document().clone(), e.history_done());
    assert!(e.object_frame().is_none(), "no handles of one of them");
    let at = |e: &Editor, x: f32, y: f32| e.to_screen().apply(Vec2::new(x, y));
    let (from, to) = (at(&e, 600.0, 500.0), at(&e, 300.0, 200.0));
    assert!(e.object_press(from));
    for turn in 1..=3 {
        let was = ids.map(|id| stamp(&e, id));
        for k in 1..=4 {
            e.object_to(from.lerp(to, (turn * 4 + k - 4) as f32 / 12.0));
        }
        assert_eq!(ids.map(|id| stamp(&e, id)), was, "nothing drawn before the frame");
        e.flush();
        assert!(ids.iter().zip(was).all(|(id, w)| stamp(&e, *id) != w), "and drawn by it");
    }
    // what lay past the edge has come in already
    let px = |e: &Editor, x, y| ids.map(|id| e.document().layer(id).unwrap().pixels.pixel(x, y)[3]);
    assert_eq!(px(&e, 850, 650), [255, 255]);
    // seen nearer: as fine as that; and a file kept just then has them as they were
    e.actual_size();
    let coarse = ids.map(|id| stamp(&e, id));
    e.flush();
    assert!(ids.iter().zip(coarse).all(|(id, w)| stamp(&e, *id) != w));
    assert!(e.document_to_keep().layers == before.layers);
    e.object_release();
    assert_eq!((e.history_done(), in_full(&e, ids)), (steps + 1, true));
    let moved = |e: &Editor, id| e.document().layer(id).unwrap().material.as_ref().unwrap().centre;
    for id in ids {
        let was = before.layer(id).unwrap().material.as_ref().unwrap().centre;
        assert!(moved(&e, id).distance(was - Vec2::new(300.0, 300.0)) < 1.5);
    }
    assert!(e.undo() && *e.document() == before && e.redo() && in_full(&e, ids) && e.undo());
    // a command in the middle lets them go first
    e.fit();
    assert!(e.object_press(from));
    e.object_to(from.lerp(to, 0.5));
    e.flush();
    assert!(e.select_layer(ids[0]));
    assert_eq!((e.history_done(), in_full(&e, ids)), (steps + 1, true));
    assert!(e.undo() && *e.document() == before);
}

#[test]
fn pictures_transformed_together_show_what_comes_in_past_the_edge() {
    let (mut e, ids) = two_photos();
    let (before, steps) = (e.document().clone(), e.history_done());
    assert!(e.transform_begin((false, false)));
    e.transform_set(|p, _, _| p.offset = Vec2::new(-300.0, -300.0));
    e.flush();
    let px = |e: &Editor, x, y| ids.map(|id| e.document().layer(id).unwrap().pixels.pixel(x, y)[3]);
    assert_eq!(px(&e, 850, 650), [255, 255]);
    assert!(e.transform_commit());
    assert_eq!((e.history_done(), in_full(&e, ids), px(&e, 850, 650)), (steps + 1, true, [255, 255]));
    assert!(e.undo() && *e.document() == before);
}

#[test]
fn a_picture_picked_before_takes_no_presses_once_another_layer_is_chosen() {
    let mut e = with_photo((900, 700), (400, 300), (450.0, 350.0));
    let picture = e.layer();
    let ground = e.document().layers[0].id;
    let (corner, _) = hold(&e, Way::Scale);
    let (turn, _) = hold(&e, Way::Turn);
    let before = e.document().clone();
    for way in ["chosen", "chosen beside it"] {
        if way == "chosen" {
            assert!(e.select_layer(ground));
        } else {
            assert!(e.select_layer(picture) && e.object_press(e.to_screen().apply(Vec2::new(450.0, 350.0))));
            e.object_release();
            assert!(e.object_frame().is_some() && e.toggle_selected(ground));
        }
        assert!(e.object_frame().is_none() && e.comic_pick().is_none(), "{way}: its handles are gone");
        for at in [corner + Vec2::new(3.0, 3.0), turn] {
            e.object_press(at);
            e.object_to(at + Vec2::new(40.0, 30.0));
            e.flush();
            e.object_release();
            assert!(e.document().layer(picture) == before.layer(picture), "{way}: not scaled nor turned");
        }
    }
}

/// On a page of 12 million pixels: with the picture worked out for each of the pointer's moves they took
/// seconds together.
#[test]
fn a_photo_dragged_on_a_large_page_holds_the_pointer_up_no_longer_than_nothing() {
    let mut e = with_photo((3000, 4000), (1300, 700), (2752.0, 2064.0));
    let path = hold(&e, Way::Scale);
    let took = dragged(&mut e, path, 3, 4);
    assert!(took.moves < 100.0, "{took:?}");
}

/// What the pointer's moves, the frames and the letting go take for photos on a page of 12 million pixels, on
/// a tablet's screen.
#[test]
#[ignore = "timed"]
fn how_long_a_photo_dragged_holds_everything_up() {
    let mut worst = Took::default();
    for size in [(6000, 4000), (1300, 700)] {
        for way in WAYS {
            let mut e = with_photo((3000, 4000), size, (2752.0, 2064.0));
            let path = hold(&e, way);
            let took = dragged(&mut e, path, 8, 4);
            println!(
                "{}x{} {way:?}: a move {:.2} ms at most ({:.1} for all 32), a frame {:.1} at most, let go {:.1}, \
                 the frame after {:.1}, all of it {:.0}",
                size.0, size.1, took.move_most, took.moves, took.frame_most, took.let_go, took.last, took.all
            );
            worst.moves = worst.moves.max(took.moves);
            worst.frame_most = worst.frame_most.max(took.frame_most);
            worst.let_go = worst.let_go.max(took.let_go);
            worst.all = worst.all.max(took.all);
        }
    }
    assert!(worst.moves < 16.0 && worst.let_go < 300.0 && worst.all < 4000.0, "{worst:?}");
}
