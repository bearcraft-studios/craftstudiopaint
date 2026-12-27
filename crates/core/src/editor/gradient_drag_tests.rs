//! A gradient dragged out: each frame shows it no finer than the screen does and only where it is seen; let go
//! it is laid in full, as one step.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::Document;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::optools::{self, GradientForm, GradientTool, OpSettings};
use craftstudiopaint_engine::raster::Raster;

use super::{Editor, PenState, Viewport};

/// A canvas of 900 x 700 with something drawn on its layer, seen four times smaller, the gradient tool set by
/// `set` in hand.
fn editor(set: impl Fn(&mut GradientTool)) -> Editor {
    let mut e = Editor::new(Document::new(900, 700, 350));
    e.set_viewport(Viewport { width: 225.0, height: 175.0, density: 1.0, insets: [0.0; 4] });
    e.fit();
    let id = e.layer();
    let l = e.document.layer_mut(id).unwrap();
    for (x, y) in (0..900 * 700).map(|i| (i % 900, i / 900)).filter(|(x, y)| (x / 7 + y / 5) % 3 == 0 && *x < 500) {
        l.pixels.set_pixel(x, y, [30, (x % 90) as u8, (y % 120) as u8, 160]);
    }
    e.set_colour(Rgba::new(0.8, 0.1, 0.2, 1.0));
    assert!(e.select_tool_named("Gradient"));
    if let Some(OpSettings::Gradient(g)) = e.tools_mut().op_mut() {
        set(g);
    }
    e.flush();
    e
}

fn tool(e: &Editor) -> GradientTool {
    match e.tools().op() {
        Some(OpSettings::Gradient(g)) => g.clone(),
        other => panic!("{other:?}"),
    }
}

/// The pen comes down at canvas point `a`, goes to `b` over some frames and lifts (`lift`).
fn drag(e: &mut Editor, a: Vec2, b: Vec2, lift: bool) {
    let m = e.to_screen();
    assert!(e.stroke_begin(m.apply(a), PenState::new(1.0, 0.0)));
    for k in 1..=12 {
        e.stroke_to(m.apply(a.lerp(b, k as f32 / 12.0)), PenState::new(1.0, f64::from(k) * 0.01));
        if k % 4 == 0 {
            e.flush();
        }
    }
    if lift {
        e.stroke_end();
    }
}

fn pixels(e: &Editor) -> Raster {
    e.document().layer(e.layer()).unwrap().pixels.clone()
}

/// How far the two pictures are from each other seen four times smaller, on the whole.
fn apart(a: &Raster, b: &Raster) -> f32 {
    let mean = |r: &Raster, x: u32, y: u32| {
        let mut sum = [0f32; 4];
        for i in 0..16 {
            let p = r.pixel(x + i % 4, y + i / 4);
            sum.iter_mut().zip(p).for_each(|(s, v)| *s += f32::from(v) / 16.0);
        }
        sum
    };
    let (w, h) = (a.width() / 4, a.height() / 4);
    let off = |i: u32| {
        let (x, y) = (i % w * 4, i / w * 4);
        let both = mean(a, x, y).into_iter().zip(mean(b, x, y));
        both.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    };
    (0..w * h).map(off).sum::<f32>() / (w * h) as f32
}

/// The canvas shows what a document opened with it does.
fn shows_itself(e: &mut Editor, case: &str) {
    e.flush();
    let mut fresh = Editor::new(e.document().clone());
    fresh.flush();
    assert!(e.composite() == fresh.composite(), "{case}: the canvas");
}

#[test]
fn a_gradient_let_go_is_laid_in_full_in_one_step() {
    let (a, b) = (Vec2::new(100.0, 90.0), Vec2::new(700.0, 520.0));
    for (case, locked) in [("plain", false), ("transparent pixels locked", true)] {
        let mut e = editor(|_| ());
        let id = e.layer();
        e.document.layer_mut(id).unwrap().lock_alpha = locked;
        let (before, steps, was) = (e.document().clone(), e.history_done(), pixels(&e));
        let canvas = e.composite().clone();
        // what laying it once on the layer as it was gives
        let m = e.to_screen();
        let back = m.inverse().unwrap();
        let (from, to) = (back.apply(m.apply(a)), back.apply(m.apply(b)));
        let g = tool(&e);
        let line = g.gradient(e.colour(), e.sub_colour(), (from.x, from.y), (to.x, to.y));
        let mut want = was.clone();
        optools::paint_gradient(&mut want, &line, g.opacity / 100.0, g.blend, locked, None);
        drag(&mut e, a, b, false);
        assert!(pixels(&e) != want, "{case}: not laid while it is held");
        let held = e.composite().clone();
        assert_eq!(e.history_done(), steps);
        // (what is kept meanwhile is the layer as it was)
        assert!(e.document_to_keep().layer(id).unwrap().pixels == was, "{case}");
        e.stroke_end();
        assert!(pixels(&e) == want, "{case}: laid pixel for pixel");
        assert_eq!(e.history_done(), steps + 1);
        shows_itself(&mut e, case);
        // what showed while it was held: the same but for the finest of it
        let (off, moved) = (apart(&held, e.composite()), apart(&canvas, e.composite()));
        assert!(held != *e.composite() && off < 3.0 && off * 5.0 < moved, "{case}: {off} off, {moved} from before");
        assert!(e.undo() && *e.document() == before, "{case}: undone");
        shows_itself(&mut e, case);
    }
}

#[test]
fn an_ellipse_and_a_layer_of_their_own_end_in_full_too() {
    let (a, b) = (Vec2::new(420.0, 330.0), Vec2::new(700.0, 520.0));
    let mut e = editor(|g| g.form = GradientForm::Ellipse);
    let steps = e.history_done();
    drag(&mut e, a, b, true);
    // it turns with the pointer until a press lays it
    assert_eq!(e.history_done(), steps);
    let p = e.to_screen().apply(b);
    assert!(e.stroke_begin(p, PenState::new(1.0, 1.0)));
    e.stroke_end();
    assert_eq!(e.history_done(), steps + 1);
    shows_itself(&mut e, "ellipse");
    let mut e = editor(|g| g.new_layer = true);
    let (steps, layers) = (e.history_done(), e.document().all().len());
    drag(&mut e, a, b, false);
    assert_eq!(e.document().all().len(), layers + 1);
    assert_eq!(e.document_to_keep().all().len(), layers, "not kept before it is let go");
    e.stroke_end();
    assert_eq!((e.document().all().len(), e.history_done()), (layers + 1, steps + 1));
    let l = e.document().layer(e.layer()).unwrap();
    assert!(l.gradient.is_some() && l.pixels.is_clear());
    shows_itself(&mut e, "as a layer");
}

#[test]
fn a_gradient_called_off_leaves_nothing() {
    for new_layer in [false, true] {
        let mut e = editor(|g| g.new_layer = new_layer);
        let (before, steps, canvas) = (e.document().layers.clone(), e.history_done(), e.composite().clone());
        drag(&mut e, Vec2::new(100.0, 90.0), Vec2::new(700.0, 520.0), false);
        assert!(*e.composite() != canvas);
        assert!(e.cancel_job());
        assert!(e.document().layers == before && e.history_done() == steps);
        assert!(!e.paint_waits());
        shows_itself(&mut e, "called off");
        assert!(*e.composite() == canvas);
    }
}

#[test]
fn the_view_changed_in_the_middle_of_a_gradient_shows_it_as_fine() {
    let mut e = editor(|_| ());
    let (a, b) = (Vec2::new(100.0, 90.0), Vec2::new(700.0, 520.0));
    drag(&mut e, a, b, false);
    let full = {
        let mut other = editor(|_| ());
        drag(&mut other, a, b, true);
        other.flush();
        other.composite().clone()
    };
    let off = |e: &Editor| {
        let px = e.composite();
        (400..500).filter(|x| px.pixel(*x, 350) != full.pixel(*x, 350)).count()
    };
    assert!(off(&e) > 50, "seen from afar: a draft");
    e.actual_size();
    e.flush();
    assert_eq!(off(&e), 0, "seen pixel for pixel");
    // nothing new to show: not drawn once more
    let was = e.composite().stamp();
    e.flush();
    assert_eq!(e.composite().stamp(), was);
    // and from afar again
    e.fit();
    e.flush();
    assert!(off(&e) > 50);
    e.stroke_end();
    e.flush();
    assert_eq!(off(&e), 0);
}

/// A layer with a tone has no smaller copy to drag on: the gradient shows, and ends, the same.
#[test]
fn a_gradient_over_a_tone_layer_shows_and_ends_in_full() {
    let mut e = editor(|_| ());
    let id = e.layer();
    e.document.layer_mut(id).unwrap().tone = Some(craftstudiopaint_engine::fills::Tone::default());
    e.flush();
    let canvas = e.composite().clone();
    drag(&mut e, Vec2::new(100.0, 90.0), Vec2::new(700.0, 520.0), false);
    assert!(*e.composite() != canvas);
    e.stroke_end();
    shows_itself(&mut e, "toned");
}

/// On a page of 12 million pixels with eight layers, each frame of the drag takes well under what the canvas
/// takes in full: the way before took longer than that.
#[test]
fn a_gradient_dragged_on_a_large_page_takes_less_than_half_of_the_canvas_in_full() {
    use std::time::Instant;
    let mut e = super::drag_cost_tests::page(8);
    assert!(e.select_tool_named("Gradient"));
    let m = e.to_screen();
    assert!(e.stroke_begin(m.apply(Vec2::new(700.0, 600.0)), PenState::new(1.0, 0.0)));
    let mut frame = std::time::Duration::MAX;
    for k in 1..=8 {
        let began = Instant::now();
        e.stroke_to(m.apply(Vec2::new(900.0 + 150.0 * k as f32, 900.0 + 250.0 * k as f32)), PenState::new(1.0, 0.1));
        e.flush();
        frame = frame.min(began.elapsed());
    }
    e.stroke_end();
    let whole = (0..2).map(|_| {
        let mut fresh = Editor::new(e.document().clone());
        let began = Instant::now();
        fresh.flush();
        began.elapsed()
    });
    let whole = whole.min().unwrap();
    println!("gradient dragged: a frame {frame:?}, the canvas in full {whole:?}");
    assert!(frame * 2 < whole, "{frame:?} of {whole:?}");
}

#[test]
fn a_gradient_dragged_works_out_only_what_is_seen() {
    let mut e = editor(|_| ());
    e.actual_size();
    e.flush();
    let was = pixels(&e);
    drag(&mut e, Vec2::new(420.0, 330.0), Vec2::new(500.0, 400.0), false);
    // a window of 225 x 175 pixels: five tiles across and four down at the most
    let now = pixels(&e);
    let changed = now.changed_since(was.stamp()).map(|c| c.collect::<std::collections::BTreeSet<_>>().len());
    assert!(changed.is_some_and(|n| n > 0 && n <= 5 * 4), "{changed:?} tiles of {}", 15 * 11);
}
