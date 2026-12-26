//! Layers packed beside the work: what is drawn, undone, shown and saved stays the same to the byte.

use std::sync::Arc;

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::Document;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::raster::Raster;

use super::*;
use crate::editor::PenState;
use crate::ui::layout::LayoutKind;
use crate::{Session, clip, files};

const GB: u64 = 1 << 30;

/// A canvas drawn on: four layers with strokes, one of them with a mask, each step kept.
fn drawn() -> Arc<Session> {
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.with_editor(|e| {
        *e = Editor::new(Document::new(1200, 900, 72));
        e.set_brush_size(30.0);
        for i in 0..4u32 {
            if i > 0 {
                e.add_layer();
            }
            e.set_colour(Rgba::from_rgb_hex(0x20_40_60 * (i + 1)));
            assert!(e.fill_layer(Rgba::from_rgb_hex(0x33_11_05 * (i + 1))) || i > 0);
            line(e, 100.0 + 150.0 * i as f32);
        }
        assert!(e.add_mask());
        line(e, 420.0);
        e.edit_mask(false);
        e.flush();
    });
    s
}

fn line(e: &mut Editor, y: f32) {
    let at = |e: &Editor, x: f32| e.to_screen().apply(Vec2::new(x, y));
    let pen = |t: f64| PenState::new(0.8, t);
    let from = at(e, 60.0);
    assert!(e.stroke_begin(from, pen(0.0)));
    for k in 1..40 {
        let to = at(e, 60.0 + 27.0 * k as f32);
        e.stroke_to(to, pen(0.01 * f64::from(k)));
    }
    e.stroke_end();
}

/// Packs all that is due and waits for it.
fn pack(s: &Session, due: Due) {
    begin(&s.shared, &mut s.shared.state.lock(), due);
    done(s);
}

fn done(s: &Session) {
    for _ in 0..6000 {
        if !s.shared.state.lock().resting.under_way {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the packing never ended");
}

fn open(r: &Raster) -> usize {
    let (cols, rows) = r.grid();
    let at = (0..rows).flat_map(|y| (0..cols).map(move |x| (x, y)));
    at.filter(|(x, y)| r.tile(*x, *y).is_some_and(|t| t.px.is_open())).count()
}

/// The open tiles of the document, and of all the editor keeps.
fn open_in(s: &Session) -> (usize, usize) {
    s.with_editor(|e| {
        let mut all = 0;
        e.each_picture(&mut |r, _| all += open(r));
        (e.document().all().iter().map(|l| open(&l.pixels)).sum(), all)
    })
}

/// Every pixel of every layer and of the picture shown.
fn pixels(e: &mut Editor) -> Vec<Vec<u8>> {
    e.flush();
    let mut out: Vec<Vec<u8>> = Vec::new();
    for l in e.document().all() {
        out.push(l.pixels.read_rect(l.pixels.bounds()));
        out.extend(l.mask.as_ref().map(|m| m.hidden.read_rect(m.hidden.bounds())));
    }
    out.push(e.composite().read_rect(e.composite().bounds()));
    out
}

#[test]
fn a_document_packed_is_drawn_undone_and_saved_as_if_it_never_was() {
    let (packed, plain) = (drawn(), drawn());
    let before = packed.with_editor(|e| e.undo_bytes());
    let was = packed.with_editor(|e| (e.revision(), e.edits(), e.document().clone()));
    assert!(open_in(&packed).0 > 500);
    pack(&packed, Due::All);
    assert_eq!(open_in(&packed), (0, 0));
    let after = packed.with_editor(|e| e.undo_bytes());
    println!("{} KB of undo steps, {} KB packed", before >> 10, after >> 10);
    assert!(after * 5 < before, "{after} of {before}");
    // nothing is told as changed: nothing is worked out, sent or saved again for it
    packed.with_editor(|e| {
        assert_eq!((e.revision(), e.edits()), (was.0, was.1));
        assert!(*e.document() == was.2);
        for (a, b) in e.document().all().iter().zip(was.2.all()) {
            assert_eq!(a.pixels.stamp(), b.pixels.stamp());
        }
    });
    // the files are the same to the byte, made without opening a tile
    let file = |s: &Session| s.with_editor(|e| files::project_bytes(e.document(), e.layer()));
    let clip_of = |s: &Session| {
        s.with_editor(|e| {
            let bytes = clip::write(e.document(), e.layer());
            let back = clip::read_from(&Arc::new(bytes)).unwrap().0;
            back.all().iter().map(|l| l.pixels.clone()).collect::<Vec<_>>()
        })
    };
    assert!(file(&packed) == file(&plain));
    assert!(clip_of(&packed) == clip_of(&plain));
    assert_eq!(open_in(&packed), (0, 0));
    // drawn on, undone all the way, redone, drawn on again: each step as in the other
    let same = |what: &str| {
        let (a, b) = (packed.with_editor(pixels), plain.with_editor(pixels));
        assert!(a == b, "{what}");
    };
    same("as packed");
    for s in [&packed, &plain] {
        s.with_editor(|e| line(e, 300.0));
    }
    same("a line on the layer worked on");
    pack(&packed, Due::Others);
    for step in 0..40 {
        let undone = (packed.undo(), plain.undo());
        assert_eq!(undone.0, undone.1);
        same(&format!("undone {step}"));
        if step == 3 {
            pack(&packed, Due::All);
        }
        if !undone.0 {
            break;
        }
    }
    for step in 0..40 {
        let redone = (packed.redo(), plain.redo());
        assert_eq!(redone.0, redone.1);
        same(&format!("redone {step}"));
        if !redone.0 {
            break;
        }
    }
    for s in [&packed, &plain] {
        s.with_editor(|e| {
            let low = e.document().layers[1].id;
            assert!(e.select_layer(low));
            line(e, 500.0);
            assert!(e.set_layer_visible(low, false));
            e.flush();
            assert!(e.set_layer_visible(low, true));
        });
    }
    same("a line on another layer, hidden and shown");
}

/// The layer worked on isn't touched, and what is painted as the others are packed stays.
#[test]
fn what_is_painted_meanwhile_stays_and_the_layer_worked_on_is_left_open() {
    let (s, plain) = (drawn(), drawn());
    {
        // (held until the stroke is done: the packed tiles come after it)
        let mut st = s.shared.state.lock();
        begin(&s.shared, &mut st, Due::Others);
        line(&mut st.editor, 700.0);
    }
    done(&s);
    plain.with_editor(|e| line(e, 700.0));
    let chosen = s.with_editor(|e| open(&e.document().layer(e.layer()).unwrap().pixels));
    assert!(chosen > 30, "{chosen} tiles of the layer worked on are open");
    assert_eq!(open_in(&s).0, chosen);
    assert!(s.with_editor(pixels) == plain.with_editor(pixels));
    assert!(s.undo() && plain.undo());
    assert!(s.with_editor(pixels) == plain.with_editor(pixels));
}

/// Tiles packed while someone draws take their places as the pen lifts, however long the stroke was, and
/// nothing is packed again and again meanwhile.
#[test]
fn what_is_packed_during_a_stroke_is_put_in_place_as_it_ends() {
    let (s, plain) = (drawn(), drawn());
    let at = |e: &Editor, k: u32| e.to_screen().apply(Vec2::new(60.0 + 9.0 * k as f32, 800.0));
    let pen = |k: u32| PenState::new(0.8, 0.01 * f64::from(k));
    for s in [&s, &plain] {
        s.with_editor(|e| assert!(e.stroke_begin(at(e, 0), pen(0))));
    }
    begin(&s.shared, &mut s.shared.state.lock(), Due::Others);
    let waited = std::time::Instant::now();
    while s.shared.state.lock().resting.ready.is_none() {
        assert!(waited.elapsed().as_secs() < 30, "never packed, or thrown away");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    for k in 1..=100 {
        for s in [&s, &plain] {
            s.with_editor(|e| {
                e.stroke_to(at(e, k), pen(k));
                e.flush();
            });
        }
        let mut st = s.shared.state.lock();
        st.resting.on = true;
        assert_eq!(st.resting.due(GB, GB), None, "nothing is packed again during the stroke");
        st.resting.on = false;
        assert!(st.resting.ready.is_some() && st.resting.left == 0);
    }
    let during = open_in(&s).0;
    for s in [&s, &plain] {
        s.with_editor(|e| e.stroke_end());
    }
    done(&s);
    let chosen = s.with_editor(|e| open(&e.document().layer(e.layer()).unwrap().pixels));
    println!("{during} tiles of the layers open during the stroke, {chosen} after, those of the layer worked on");
    assert!(chosen > 20 && during > chosen + 30);
    assert_eq!(open_in(&s).0, chosen);
    assert!(s.shared.state.lock().resting.left > 0);
    assert!(s.with_editor(pixels) == plain.with_editor(pixels));
    assert!(s.undo() && plain.undo());
    assert!(s.with_editor(pixels) == plain.with_editor(pixels));
}

/// The documents in the tabs not shown are packed with the one shown.
#[test]
fn documents_not_shown_are_packed_too() {
    let s = drawn();
    let was = s.with_editor(pixels);
    let kind = crate::ui::FileKind::Project;
    s.with_ui(|ui, e, _| ui.add_doc(e, Document::new(200, 200, 72), "B", false, None, kind));
    pack(&s, Due::Others);
    let mut parked = Vec::new();
    s.with_ui(|ui, _, _| {
        ui.each_parked_editor(|e| {
            let mut n = 0;
            e.each_picture(&mut |r, _| n += open(r));
            parked.push((n, pixels(e) == was));
        });
    });
    assert!(parked.contains(&(0, true)), "{parked:?}");
}

#[test]
fn packing_is_due_once_a_quarter_is_open_and_not_again_for_what_it_left() {
    let most = GB;
    let mut r = Resting { on: true, ..Resting::default() };
    assert_eq!(r.due(most / 4 - 1, most), None);
    assert_eq!((r.due(most / 4, most), r.due(most / 2, most)), (Some(Due::Others), Some(Due::All)));
    r.left = most / 4;
    assert_eq!((r.due(most / 4 + 1, most), r.due(most / 4 + most / 16, most)), (None, Some(Due::Others)));
    r.under_way = true;
    assert_eq!(r.due(most, most), None);
    assert_eq!(Resting::default().due(most, most), None, "only the checks that ask for it pack");
    // what a tablet of 8 GB may have open, a small one, a large PC, one that doesn't tell
    assert_eq!([Some(8 * GB), Some(GB), Some(64 * GB), None].map(most_open), [GB, GB / 4, 2 * GB, GB]);
}
