//! A stroke's paint stopping at the reference layers' lines ("Do not cross lines of reference layer"), drawn
//! with the editor: while it is drawn, once it is laid, on a vector layer drawn again, moved and reopened.

use std::sync::Arc;

use craftstudiopaint_engine::document::{Document, LayerId, LayerKind};
use craftstudiopaint_engine::dynamics::Effector;
use craftstudiopaint_engine::flood::ScaleMode;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::optools::{OpSettings, Refer};
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::subtool::{AntiOverflow, Length};
use craftstudiopaint_engine::vector;

use super::{Editor, PenState, Viewport};
use crate::files;

const INK: [u8; 4] = [0, 0, 0, 255];

/// A 300 × 200 canvas shown pixel for pixel, its bottom layer a reference layer with an upright line at
/// x = 100, two pixels wide, from top to bottom; a layer to draw on over it (a vector one when asked).
fn editor(lines: bool) -> (Editor, LayerId) {
    let mut e = Editor::new(Document::new(300, 200, 72));
    e.set_viewport(Viewport { width: 300.0, height: 200.0, density: 1.0, insets: [0.0; 4] });
    e.actual_size();
    let id = e.layer();
    let l = e.document.layer_mut(id).unwrap();
    for y in 0..200 {
        l.pixels.set_pixel(100, y, INK);
        l.pixels.set_pixel(101, y, INK);
    }
    l.reference = true;
    let top = if lines { e.add_vector_layer() } else { e.add_layer() };
    e.select_tool_named("Pen");
    let s = e.tools_mut().settings_mut();
    s.size_effector = Effector::off();
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.set_size_px(40.0);
    s.overflow.on = true;
    (e, top)
}

/// The pen from `a` to `b` (canvas pixels), still down.
fn down(e: &mut Editor, a: (f32, f32), b: (f32, f32)) {
    let m = e.to_screen();
    let at = |t: f32| m.apply(Vec2::new(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
    e.stroke_begin(at(0.0), PenState::new(1.0, 0.0));
    for i in 1..=40 {
        e.stroke_to(at(i as f32 / 40.0), PenState::new(1.0, f64::from(i) * 0.005));
    }
}

fn stroke(e: &mut Editor, a: (f32, f32), b: (f32, f32)) {
    down(e, a, b);
    e.stroke_end();
}

fn px(e: &Editor, id: LayerId, x: u32, y: u32) -> u8 {
    e.document().layer(id).unwrap().pixels.pixel(x, y)[3]
}

fn bytes(r: &Raster) -> Vec<u8> {
    r.read_rect(r.bounds())
}

fn picture(e: &Editor, id: LayerId) -> Vec<u8> {
    bytes(&e.document().layer(id).unwrap().pixels)
}

#[test]
fn paint_stops_at_the_reference_layers_lines_on_the_side_the_pen_is_on() {
    let (mut e, top) = editor(false);
    down(&mut e, (88.0, 50.0), (88.0, 150.0));
    e.flush();
    // while it is drawn, up to the line and no further
    let live = |e: &Editor| [70, 99, 100, 101, 102, 104].map(|x| px(e, top, x, 100));
    assert_eq!(live(&e), [255, 255, 0, 0, 0, 0]);
    e.stroke_end();
    assert_eq!(live(&e), [255, 255, 0, 0, 0, 0]);
    // one step back takes it all away
    assert!(e.undo());
    assert_eq!(live(&e), [0; 6]);
    // off, it crosses the line
    e.tools_mut().settings_mut().overflow.on = false;
    stroke(&mut e, (88.0, 50.0), (88.0, 150.0));
    assert_eq!(live(&e), [255; 6]);
    // an eraser set so stops there too
    e.select_tool_named("Eraser");
    let s = e.tools_mut().settings_mut();
    s.size_effector = Effector::off();
    s.erase.vector_eraser = false;
    s.correction.stabilization = 0;
    s.tip.hardness = 100.0;
    s.set_size_px(40.0);
    s.overflow.on = true;
    stroke(&mut e, (114.0, 50.0), (114.0, 150.0));
    assert_eq!([98, 101, 102, 120].map(|x| px(&e, top, x, 100)), [255, 255, 0, 0]);
}

#[test]
fn without_a_reference_layer_nothing_holds_the_paint() {
    let (mut e, top) = editor(false);
    let below = e.document().layers[0].id;
    e.document.layer_mut(below).unwrap().reference = false;
    stroke(&mut e, (88.0, 50.0), (88.0, 150.0));
    assert_eq!([99, 100, 104].map(|x| px(&e, top, x, 100)), [255; 3]);
    // nor a hidden one
    assert!(e.undo());
    let l = e.document.layer_mut(below).unwrap();
    (l.reference, l.visible) = (true, false);
    stroke(&mut e, (88.0, 50.0), (88.0, 150.0));
    assert_eq!([99, 100, 104].map(|x| px(&e, top, x, 100)), [255; 3]);
}

#[test]
fn the_lines_are_read_again_when_the_reference_layer_changes() {
    let (mut e, top) = editor(false);
    stroke(&mut e, (88.0, 20.0), (88.0, 60.0));
    let first = e.fence.as_ref().unwrap().fence.clone();
    stroke(&mut e, (88.0, 20.0), (88.0, 60.0));
    // the same lines: what was worked out of them serves the next stroke
    assert!(Arc::ptr_eq(&first, &e.fence.as_ref().unwrap().fence));
    let below = e.document().layers[0].id;
    e.document.layer_mut(below).unwrap().pixels = Raster::new(300, 200);
    stroke(&mut e, (88.0, 120.0), (88.0, 160.0));
    assert_eq!((px(&e, top, 104, 40), px(&e, top, 104, 140)), (0, 255));
}

#[test]
fn the_area_scaling_and_the_tolerance_count() {
    // how far right the paint goes, the line `v` opaque
    let reach_past = |v: u8, change: &dyn Fn(&mut AntiOverflow)| {
        let (mut e, top) = editor(false);
        let below = e.document().layers[0].id;
        let line = &mut e.document.layer_mut(below).unwrap().pixels;
        (0..200).flat_map(|y| [(100, y), (101, y)]).for_each(|(x, y)| line.set_pixel(x, y, [0, 0, 0, v]));
        change(&mut e.tools_mut().settings_mut().overflow);
        stroke(&mut e, (88.0, 50.0), (88.0, 150.0));
        (80..130).filter(|x| px(&e, top, *x, 100) > 0).max().unwrap()
    };
    let reach = |change: &dyn Fn(&mut AntiOverflow)| reach_past(255, change);
    assert_eq!(reach(&|_| {}), 99);
    let scaled = |by: f32, mode: ScaleMode| {
        move |o: &mut AntiOverflow| {
            (o.scaling_on, o.scaling, o.scale_mode) = (true, Length::px(by), mode);
        }
    };
    // past the line by as many pixels
    assert_eq!(reach(&scaled(1.0, ScaleMode::Round)), 100);
    assert_eq!(reach(&scaled(4.0, ScaleMode::Rectangle)), 103);
    // onto its darkest pixels, not past them (of two alike the near one, as a fill's area grows)
    assert_eq!(reach(&scaled(4.0, ScaleMode::Darkest)), 100);
    // short of it
    assert_eq!(reach(&scaled(-3.0, ScaleMode::Round)), 96);
    // a faint line holds it until the tolerance takes it for nothing
    assert_eq!(reach_past(128, &|o| o.tolerance = 40.0), 99);
    assert!(reach_past(128, &|o| o.tolerance = 60.0) > 104);
}

#[test]
fn a_vector_line_keeps_the_lines_it_stopped_at() {
    let (mut e, v) = editor(true);
    // (a starting taper, so that the layer is drawn again from its lines at once)
    let se = &mut e.tools_mut().settings_mut().start_end;
    se.set_target(craftstudiopaint_engine::subtool::target::SIZE, true, 50.0);
    (se.start, se.start_length) = (true, Length::px(20.0));
    down(&mut e, (88.0, 50.0), (88.0, 150.0));
    e.flush();
    assert_eq!([99, 100, 104].map(|x| px(&e, v, x, 100)), [255, 0, 0]);
    e.stroke_end();
    let drawn = picture(&e, v);
    assert_eq!([99, 100, 104].map(|x| px(&e, v, x, 100)), [255, 0, 0]);
    // the reference layer gone, the line is laid again as it was
    let below = e.document().layers[0].id;
    e.document.remove(below);
    e.document.redraw(v);
    assert!(picture(&e, v) == drawn);
    // saved and opened again too, and saved again the same
    let file = files::project_bytes(e.document(), v);
    let (back, _, whole) = files::read_project_told(&file).unwrap();
    assert!(whole);
    let (was, now) = (e.document().layer(v).unwrap(), back.layer(v).unwrap());
    assert!(was.strokes[0].held.is_some());
    assert!(was.strokes[0].held == now.strokes[0].held);
    assert!(bytes(&now.pixels) == drawn);
    let again = files::read_project_told(&files::project_bytes(&back, v)).unwrap().0;
    assert!(again.layer(v).unwrap().strokes[0].held == was.strokes[0].held);
    // moved, it takes them along
    let line = was.strokes[0].mapped(|x, y| (x + 70.0, y - 10.0), 1.0);
    let moved = vector::render(&[Arc::new(line)], 300, 200);
    assert_eq!([169, 170, 174].map(|x| moved.pixel(x, 90)[3]), [255, 0, 0]);
    // the canvas made twice as large with its picture, and turned
    let mut layers = e.document().layers.clone();
    craftstudiopaint_engine::canvas::map_shapes(&mut layers, &|p| p * 2.0, 2.0);
    let big = vector::render(&layers.last().unwrap().strokes, 600, 400);
    assert_eq!([190, 210].map(|x| big.pixel(x, 200)[3]), [255, 0]);
    let mut layers = e.document().layers.clone();
    craftstudiopaint_engine::canvas::map_shapes(&mut layers, &|p| Vec2::new(200.0 - p.y, p.x), 1.0);
    let turned = vector::render(&layers.last().unwrap().strokes, 200, 300);
    assert_eq!([99, 100, 104].map(|y| turned.pixel(100, y)[3]), [255, 0, 0]);
}

#[test]
fn a_project_keeps_the_same_lines_once_for_all_that_stopped_at_them() {
    let (mut e, v) = editor(true);
    let size = |e: &Editor| {
        // (each line's own numbers aside: what the lines share)
        files::project_bytes(e.document(), v).len()
    };
    // lines that aren't plain, so that their tiles don't pack to nothing
    let below = e.document().layers[0].id;
    let l = e.document.layer_mut(below).unwrap();
    for y in 0..200u32 {
        for x in 102..160u32 {
            if (x * 7919 + y * 104_729) % 13 < 3 {
                l.pixels.set_pixel(x, y, [0, 0, 0, (x * 31 + y * 17) as u8]);
            }
        }
    }
    stroke(&mut e, (88.0, 50.0), (88.0, 150.0));
    let one = size(&e);
    stroke(&mut e, (86.0, 50.0), (86.0, 150.0));
    let two = size(&e);
    let l = e.document().layer(v).unwrap();
    let tiles = |k: usize| l.strokes[k].held.as_ref().unwrap().tiles().map(|(_, t)| Arc::as_ptr(t)).collect::<Vec<_>>();
    assert_eq!(tiles(0), tiles(1));
    let mut without = l.strokes[1].as_ref().clone();
    without.held = None;
    let unheld = {
        let mut d = e.document().clone();
        d.layer_mut(v).unwrap().strokes[1] = Arc::new(without);
        files::project_bytes(&d, v).len()
    };
    assert!(two - unheld < 400, "{one} {two} {unheld}");
}

#[test]
fn a_damaged_projects_lines_open_without_what_they_stopped_at() {
    let (mut e, v) = editor(true);
    stroke(&mut e, (88.0, 50.0), (88.0, 150.0));
    let file = files::project_bytes(e.document(), v);
    // cut within its last part, the kept lines
    let (back, _, whole) = files::read_project_told(&file[..file.len() - 8]).unwrap();
    assert!(!whole);
    assert_eq!(back.layer(v).unwrap().strokes.len(), 1);
}

#[test]
fn up_to_the_vector_path_a_brush_stops_at_a_reference_lines_middle() {
    let mut e = Editor::new(Document::new(300, 200, 72));
    e.set_viewport(Viewport { width: 300.0, height: 200.0, density: 1.0, insets: [0.0; 4] });
    e.actual_size();
    let v = e.add_vector_layer();
    e.select_tool_named("Pen");
    let s = e.tools_mut().settings_mut();
    s.size_effector = Effector::off();
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.set_size_px(20.0);
    stroke(&mut e, (120.5, 10.0), (120.5, 190.0));
    e.document.layer_mut(v).unwrap().reference = true;
    let top = e.add_layer();
    let s = e.tools_mut().settings_mut();
    s.set_size_px(60.0);
    s.overflow.on = true;
    let reach = |e: &Editor| (60..200).filter(|x| px(e, top, *x, 100) > 0).max().unwrap();
    // the line's own edge without, its middle with
    stroke(&mut e, (100.0, 60.0), (100.0, 140.0));
    let edge = reach(&e);
    assert!((109..=111).contains(&edge), "{edge}");
    assert!(e.undo());
    e.tools_mut().settings_mut().overflow.vector_path = true;
    stroke(&mut e, (100.0, 60.0), (100.0, 140.0));
    assert_eq!(reach(&e), 119);
    assert_eq!(e.document().layer(v).unwrap().kind, LayerKind::Vector);
}

/// A canvas with four lines 20 px wide crossing on a vector layer, their paths at 60.5 and 140.5 across and
/// 40.5 and 120.5 down, and a layer over it, chosen; the fill tool in hand, set to stop where its lines start,
/// no gap closed.
fn framed(tool: &str) -> (Editor, LayerId, LayerId) {
    let mut e = Editor::new(Document::new(300, 200, 72));
    e.set_viewport(Viewport { width: 300.0, height: 200.0, density: 1.0, insets: [0.0; 4] });
    e.actual_size();
    let v = e.add_vector_layer();
    e.select_tool_named("Pen");
    let s = e.tools_mut().settings_mut();
    s.size_effector = Effector::off();
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.set_size_px(20.0);
    for (a, b) in [
        ((60.5, 20.0), (60.5, 140.0)),
        ((140.5, 20.0), (140.5, 140.0)),
        ((40.0, 40.5), (160.0, 40.5)),
        ((40.0, 120.5), (160.0, 120.5)),
    ] {
        stroke(&mut e, a, b);
    }
    let top = e.add_layer();
    e.select_tool_named(tool);
    let Some(OpSettings::Fill(f)) = e.tools_mut().op_mut() else { panic!("a fill tool") };
    (f.refer_multiple, f.refer, f.vector_path) = (true, Refer::All, false);
    (f.scaling_on, f.close_gap_on, f.anti_aliasing) = (false, false, false);
    (e, v, top)
}

fn press(e: &mut Editor, x: f32, y: f32) {
    let at = e.to_screen().apply(Vec2::new(x, y));
    e.stroke_begin(at, PenState::new(1.0, 0.0));
    e.stroke_end();
}

/// The first and last pixel across at row `y` where `on` says so.
fn across(y: u32, on: impl Fn(u32, u32) -> bool) -> (u32, u32) {
    let at: Vec<u32> = (0..300).filter(|x| on(*x, y)).collect();
    (at.first().copied().unwrap_or(0), at.last().copied().unwrap_or(0))
}

#[test]
fn a_fill_goes_up_to_a_vector_lines_path_when_set_so() {
    let row = craftstudiopaint_engine::optools::item::VECTOR_PATH;
    let (mut e, _, top) = framed("Fill");
    press(&mut e, 100.0, 80.0);
    let (a, b) = across(80, |x, y| px(&e, top, x, y) > 0);
    // the lines' own edges, 10 px from their paths
    assert!((70..=72).contains(&a) && (129..=131).contains(&b), "{a} {b}");
    assert!(e.undo());
    // the row in the tool settings turns it on: the paths, a pixel wide, stay clear
    let shown = crate::panels::property_rows(&e).into_iter().find(|r| r.item == row).expect("the row");
    assert!(shown.enabled);
    assert!(crate::panels::set_property(&mut e, row, 1.0));
    press(&mut e, 100.0, 80.0);
    assert_eq!(across(80, |x, y| px(&e, top, x, y) > 0), (61, 139));
    assert!(e.undo());
    // onto the path too with the area scaled to the darkest pixel, not past it
    let Some(OpSettings::Fill(f)) = e.tools_mut().op_mut() else { panic!("a fill tool") };
    (f.scaling_on, f.scaling, f.scale_mode) = (true, 10.0, ScaleMode::Darkest);
    press(&mut e, 100.0, 80.0);
    assert_eq!(across(80, |x, y| px(&e, top, x, y) > 0), (60, 140));
    assert_eq!(px(&e, top, 100, 180), 0);
}

#[test]
fn the_lasso_fill_and_the_auto_select_go_up_to_the_path_too() {
    // the areas closed by the lines within a lasso
    let (mut e, _, top) = framed("Fill");
    let subs = e.tools().group().map(|g| g.sub_tools.iter().position(|s| s.name == "Enclose and fill"));
    e.tools_mut().select_sub_tool(subs.flatten().expect("the sub tool"));
    let Some(OpSettings::Fill(f)) = e.tools_mut().op_mut() else { panic!("a fill tool") };
    (f.scaling_on, f.close_gap_on, f.vector_path) = (false, false, true);
    let m = e.to_screen();
    let round = [(20.0, 10.0), (180.0, 10.0), (180.0, 160.0), (20.0, 160.0), (20.0, 12.0)];
    for (i, (x, y)) in round.into_iter().enumerate() {
        let (at, pen) = (m.apply(Vec2::new(x, y)), PenState::new(1.0, i as f64 * 0.1));
        if i == 0 {
            e.stroke_begin(at, pen);
        } else {
            e.stroke_to(at, pen);
        }
    }
    e.stroke_end();
    assert_eq!(across(80, |x, y| px(&e, top, x, y) > 0), (61, 139));
    // the auto select looking at every layer, and at the vector layer alone
    let (mut e, v, _) = framed("Auto select");
    let selected = |e: &Editor| {
        let s = e.selection.as_ref().unwrap().selection.clone();
        across(80, |x, y| s.amount(x as i32, y as i32) > 0.0)
    };
    press(&mut e, 100.0, 80.0);
    assert!(selected(&e).0 >= 70);
    for alone in [false, true] {
        let Some(OpSettings::Fill(f)) = e.tools_mut().op_mut() else { panic!("the auto select") };
        (f.vector_path, f.refer_multiple) = (true, !alone);
        if alone {
            e.select_layer(v);
        }
        press(&mut e, 100.0, 80.0);
        assert_eq!(selected(&e), (61, 139), "{alone}");
    }
}
