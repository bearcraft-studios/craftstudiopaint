//! What an edit begun must not do to another: a layer edit during a transform or a text being typed, a
//! window closed or another canvas shown with a filter's preview up, layers dragged off the canvas; and
//! the phone's list of open canvases.

use super::super::adjust::AdjustKind;
use super::*;
use crate::editor::PenState;
use craftstudiopaint_engine::raster::Raster;

/// A 200 x 100 canvas with a box painted at x 20..60, y 20..60.
fn boxed() -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    let mut d = Document::new(200, 100, 72);
    for y in 20..60 {
        for x in 20..60 {
            d.layers[0].pixels.set_pixel(x, y, [0, 0, 0, 255]);
        }
    }
    r.e = Editor::new(d);
    r.ui.set_window(&mut r.e, 1707.0, 1019.0, 1.0, [0.0; 4]);
    r.frame();
    r
}

fn pixels(r: &Rig, id: u64) -> Raster {
    r.e.document().layer(id).unwrap().pixels.clone()
}

fn move_by(r: &mut Rig, dx: f32) {
    assert!(r.e.transform_begin((false, false)));
    r.e.transform_set(|p, _, _| p.offset = Vec2::new(dx, 0.0));
}

#[test]
fn a_layer_made_during_a_transform_is_a_step_after_it() {
    let mut r = boxed();
    let id = r.e.layer();
    let was = pixels(&r, id);
    let steps = r.e.history_done();
    move_by(&mut r, 50.0);
    r.ui.act(&mut r.e, &mut r.t, Action::Layer(LayerAction::NewLayer));
    assert!(!r.e.transforming());
    let moved = pixels(&r, id);
    assert!(moved != was && r.e.document().layers.len() == 2);
    assert_eq!(r.e.history_done(), steps + 2);
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("New Raster Layer"));
    // each undone alone, and put back
    assert!(r.e.undo());
    assert!(r.e.document().layers.len() == 1 && pixels(&r, id) == moved);
    assert!(r.e.undo());
    assert!(pixels(&r, id) == was);
    assert!(r.e.redo() && pixels(&r, id) == moved && r.e.redo() && r.e.document().layers.len() == 2);
}

#[test]
fn a_layer_made_while_a_text_is_typed_is_a_step_after_it() {
    let mut r = boxed();
    let n = r.e.document().all().len();
    let steps = r.e.history_done();
    r.e.select_tool_named("Text");
    let at = r.e.to_screen().apply(Vec2::new(80.0, 30.0));
    r.e.stroke_begin(at, PenState::new(1.0, 0.0));
    r.e.stroke_end();
    assert!(r.e.set_editing_text("Hi"));
    r.ui.act(&mut r.e, &mut r.t, Action::Layer(LayerAction::NewLayer));
    r.frame();
    assert!(r.e.editing_text().is_none() && r.ui.field.is_none());
    assert_eq!((r.e.document().all().len(), r.e.history_done()), (n + 2, steps + 2));
    assert!(r.e.undo() && r.e.document().all().len() == n + 1);
    assert!(r.e.undo() && r.e.document().all().len() == n);
    // undone while it is typed: the text goes, nothing before it
    r.e.stroke_begin(at, PenState::new(1.0, 1.0));
    r.e.stroke_end();
    assert!(r.e.set_editing_text("Gone"));
    assert!(r.e.undo());
    assert!(r.e.editing_text().is_none() && r.e.document().all().len() == n && r.e.history_done() == steps);
}

#[test]
fn the_window_closed_with_a_filter_open_leaves_its_preview_out() {
    let mut r = boxed();
    let id = r.e.layer();
    assert!(r.e.set_layer_opacity(0.5));
    let was = pixels(&r, id);
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::Gaussian));
    assert!(pixels(&r, id) != was, "the preview shows");
    r.ui.request_quit(&mut r.e);
    assert!(matches!(r.ui.dialog, Some(Dialog::SavePrompt { then: Pending::Quit, .. })));
    assert!(pixels(&r, id) == was && !r.e.adjusting());
    r.click(Hit::Act(Action::DialogCancel));
    assert!(pixels(&r, id) == was);
    // with nothing to save it quits, and asks nothing
    let mut r = boxed();
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::Gaussian));
    r.ui.request_quit(&mut r.e);
    assert_eq!(r.ui.take_requests(), vec![UiRequest::Quit]);
}

#[test]
fn the_window_closed_while_typing_or_transforming_asks_first() {
    let mut r = boxed();
    r.e.select_tool_named("Text");
    let at = r.e.to_screen().apply(Vec2::new(80.0, 30.0));
    r.e.stroke_begin(at, PenState::new(1.0, 0.0));
    r.e.stroke_end();
    r.frame();
    r.ui.set_field_text(&mut r.e, "A paragraph".into());
    r.ui.request_quit(&mut r.e);
    assert!(r.ui.take_requests().is_empty());
    assert!(matches!(r.ui.dialog, Some(Dialog::SavePrompt { .. })));
    let kept = r.e.document().all().iter().any(|l| l.text.as_ref().is_some_and(|t| t.text == "A paragraph"));
    assert!(kept && r.e.editing_text().is_none());
    let mut r = boxed();
    move_by(&mut r, 30.0);
    r.ui.request_quit(&mut r.e);
    assert!(r.ui.take_requests().is_empty());
    assert!(matches!(r.ui.dialog, Some(Dialog::SavePrompt { .. })) && !r.e.transforming());
}

#[test]
fn a_file_opened_with_a_filter_up_leaves_its_preview_out() {
    let mut r = boxed();
    let id = r.e.layer();
    let was = pixels(&r, id);
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::Gaussian));
    r.ui.add_doc(&mut r.e, Document::new(50, 50, 72), "Other", false, None, FileKind::Project);
    assert!(r.ui.dialog.is_none());
    r.ui.act(&mut r.e, &mut r.t, Action::SwitchDoc(0));
    assert!(pixels(&r, id) == was && !r.e.adjusting());
}

#[test]
fn what_is_dragged_or_transformed_off_the_canvas_comes_back() {
    let mut r = boxed();
    let id = r.e.layer();
    let was = pixels(&r, id);
    let screen = |r: &Rig, x: f32, y: f32| r.e.to_screen().apply(Vec2::new(x, y));
    // dragged off the left edge and back, a step each
    let (a, b) = (screen(&r, 50.0, 40.0), screen(&r, 5.0, 40.0));
    for (from, to) in [(a, b), (b, a)] {
        assert!(r.e.object_press(from));
        r.e.object_to(to);
        r.e.object_release();
    }
    assert!(pixels(&r, id) == was);
    // the same by a transform, then one of all of it
    for dx in [-45.0, 45.0] {
        move_by(&mut r, dx);
        assert!(r.e.transform_commit());
    }
    assert!(pixels(&r, id) == was);
    // it goes with the file
    move_by(&mut r, 170.0);
    assert!(r.e.transform_commit());
    let off = pixels(&r, id);
    assert!(off.painted_bounds().width() < 40);
    let (back, _) = crate::files::read_project(&crate::files::project_bytes(r.e.document(), id)).unwrap();
    assert!(back.layers[0].pixels == off);
    r.e = Editor::new(back);
    r.ui.set_window(&mut r.e, 1707.0, 1019.0, 1.0, [0.0; 4]);
    move_by(&mut r, -170.0);
    assert!(r.e.transform_commit());
    let id = r.e.layer();
    assert!(pixels(&r, id) == was);
}

#[test]
fn a_pasted_picture_larger_than_the_canvas_keeps_the_rest() {
    let mut r = boxed();
    let (w, h) = (300u32, 120u32);
    let rgba: Vec<u8> = (0..w * h).flat_map(|i| [(i % w) as u8, 9, 9, 255]).collect();
    assert!(r.e.paste_picture(w, h, &rgba));
    let id = r.e.layer();
    move_by(&mut r, -100.0);
    assert!(r.e.transform_commit());
    assert_eq!(pixels(&r, id).pixel(199, 50), [299u32 as u8, 9, 9, 255]);
}

#[test]
fn an_empty_folder_ungrouped_leaves_a_layer_chosen() {
    let mut r = boxed();
    let first = r.e.layer();
    r.e.add_folder();
    assert!(r.e.ungroup_folder());
    assert_eq!(r.e.layer(), first);
}

#[test]
fn the_phone_reaches_every_open_canvas() {
    let mut r = Rig {
        e: Editor::new(Document::new(1080, 2340, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    r.ui.set_window(&mut r.e, 1080.0, 2156.0, 2.056, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    assert!(r.find(Hit::Act(Action::DocList)).is_none(), "one canvas: no list");
    r.e.add_layer();
    let first = r.ui.doc_names().0[0].clone();
    r.ui.add_doc(&mut r.e, Document::new(100, 100, 72), "Second", false, None, FileKind::Project);
    // a palette open doesn't cut the list short
    r.ui.act(&mut r.e, &mut r.t, Action::BarPalette(1));
    // the list's button on the canvas, clear of the work only button; the first canvas's row
    let press = |r: &mut Rig, hit: Hit| {
        r.frame();
        let [x, y, w, h] = r.ui.hit_pixels(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown"));
        for phase in [Phase::Down, Phase::Up] {
            r.clock += 0.05;
            let ev = PointerEvent::new(3, phase, PointerKind::Touch, x + w / 2.0, y + h / 2.0, 1.0, 0.0, r.clock);
            assert!(r.ui.pointer(&mut r.e, &mut r.t, &ev));
        }
    };
    press(&mut r, Hit::Act(Action::DocList));
    press(&mut r, Hit::Act(Action::MainMenuRow(0)));
    assert_eq!((r.ui.doc_names().1, r.ui.name.clone()), (0, first));
    assert_eq!(r.e.document().layers.len(), 2);
    assert!(r.ui.mobile.menu.is_none());
    // back to the second, with the bars hidden too
    r.ui.act(&mut r.e, &mut r.t, Action::WorkOnly);
    press(&mut r, Hit::Act(Action::DocList));
    press(&mut r, Hit::Act(Action::MainMenuRow(1)));
    assert_eq!(r.ui.name, "Second");
}
