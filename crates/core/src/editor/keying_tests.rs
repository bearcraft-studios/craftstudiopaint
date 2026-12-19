use super::*;
use crate::editor::animating::AnimationWork;

/// A 400 x 300 animation work (its output frame 40 and 30 px in), a layer "Ball" over the folder
/// with a 20 px square from (100, 80), chosen with its keyframes on, shown pixel for pixel.
fn work() -> (Editor, LayerId) {
    let w = AnimationWork { width: 320, height: 240, blank: [30, 30, 40, 40], ..AnimationWork::default() };
    let mut doc = w.document();
    let top = doc.layers.last().map(|l| l.id);
    let ball = doc.add_above(top, LayerKind::Raster);
    doc.layer_mut(ball).unwrap().name = "Ball".into();
    for y in 80..100 {
        for x in 100..120 {
            doc.layer_mut(ball).unwrap().pixels.set_pixel(x, y, [200, 0, 0, 255]);
        }
    }
    let mut e = Editor::new(doc);
    e.set_viewport(crate::editor::Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
    e.actual_size();
    e.select_layer(ball);
    assert!(e.toggle_keyframes() && e.keyframes_on());
    (e, ball)
}

fn screen(e: &Editor, x: f32, y: f32) -> Vec2 {
    e.to_screen().apply(Vec2::new(x, y))
}

fn drag(e: &mut Editor, from: Vec2, to: Vec2) -> bool {
    let took = e.object_press(from);
    e.object_to((from + to) * 0.5);
    e.object_to(to);
    e.object_release();
    took
}

fn near(a: Vec2, b: Vec2) -> bool {
    a.distance(b) < 0.05
}

/// The canvas's picture at a pixel.
fn shown(e: &mut Editor, x: u32, y: u32) -> [u8; 4] {
    e.flush();
    e.composite().pixel(x, y)
}

#[test]
fn dragging_its_drawing_at_two_frames_keys_a_movement_between_them() {
    let (mut e, ball) = work();
    let own = e.document().layer(ball).unwrap().pixels.clone();
    let steps = e.history_done();
    let (a, b) = (screen(&e, 110.0, 90.0), screen(&e, 90.0, 90.0));
    assert!(drag(&mut e, a, a), "a press on it takes it");
    assert_eq!(e.history_done(), steps, "let go where it was: no step");
    // at frame 1 moved 20 left, at frame 11 100 right of that and 40 down
    assert!(drag(&mut e, a, b));
    assert_eq!(e.history_done(), steps + 1, "one step");
    assert!(e.row_key(KeyRow::Transform).is_some_and(|k| k.whole), "the first key sets every part");
    e.go_to_frame(10);
    assert_eq!(shown(&mut e, 85, 90), [200, 0, 0, 255], "held after the last key");
    let c = screen(&e, 190.0, 130.0);
    assert!(drag(&mut e, b, c));
    assert!(e.row_key(KeyRow::Transform).is_some_and(|k| !k.whole), "only its place changed: a small key");
    assert_eq!(shown(&mut e, 190, 130), [200, 0, 0, 255]);
    assert_eq!(shown(&mut e, 90, 90), [255, 255, 255, 255]);
    // between them it eases as opacity keys do: 10.4 % of the way two frames in
    e.go_to_frame(2);
    let m = e.key_motion().unwrap();
    assert!(near(m.place, Vec2::new(200.0 - 20.0 + 10.4, 150.0 + 4.16)), "{m:?}");
    e.go_to_frame(5);
    assert_eq!(shown(&mut e, 140, 110), [200, 0, 0, 255], "half way");
    assert!(e.document().layer(ball).unwrap().pixels == own, "its own pixels untouched");
    // undone one at a time
    assert!(e.undo() && e.undo());
    assert!(!e.chosen_keys().unwrap().any_key());
    assert_eq!(shown(&mut e, 110, 90), [200, 0, 0, 255]);
    assert!(e.redo() && e.chosen_keys().unwrap().any_key());
}

#[test]
fn the_box_goes_round_the_output_frame_and_its_handles_scale_turn_and_recentre() {
    let (mut e, ball) = work();
    let at = |x: f32, y: f32, e: &Editor| screen(e, x, y);
    let b = e.key_box().unwrap();
    assert!(near(b.corners[0], at(40.0, 30.0, &e)) && near(b.corners[2], at(360.0, 270.0, &e)));
    assert!(near(b.centre, at(200.0, 150.0, &e)), "the canvas's middle (measured)");
    assert!(near(b.turn, at(200.0, 0.0, &e)), "30 over the top's middle");
    let middle = b.centre;
    // the bottom right corner half way in: half the size, the top left staying
    assert!(drag(&mut e, b.corners[2], middle));
    let b = e.key_box().unwrap();
    assert!(near(b.corners[0], at(40.0, 30.0, &e)) && near(b.corners[2], middle), "{b:?}");
    assert!(near(e.key_motion().unwrap().scale, Vec2::new(50.0, 50.0)));
    // the square from (100, 80): 60 and 50 off the corner, half of that now
    assert_eq!(shown(&mut e, 75, 60), [200, 0, 0, 255]);
    assert!(e.undo());
    // a side with the proportions let go: that way alone
    assert!(e.key_keeps_aspect() && e.set_key_aspect(false));
    let side = at(360.0, 150.0, &e);
    assert!(drag(&mut e, side, middle));
    assert!(near(e.key_motion().unwrap().scale, Vec2::new(50.0, 100.0)));
    assert!(e.undo());
    // the handle over it dragged a quarter round the centre
    let (over, right) = (at(200.0, 0.0, &e), at(350.0, 150.0, &e));
    assert!(drag(&mut e, over, right));
    let m = e.key_motion().unwrap();
    assert!((m.turn - 90.0).abs() < 1e-3 && near(m.place, Vec2::new(200.0, 150.0)), "{m:?}");
    // (110, 90) is 90 left of and 60 over the centre: 60 right and 90 up now
    assert_eq!(shown(&mut e, 260, 60), [200, 0, 0, 255]);
    // the cross dragged: the centre goes, the picture stays
    let on_it = at(260.0, 60.0, &e);
    assert!(drag(&mut e, middle, on_it));
    let m = e.key_motion().unwrap();
    assert!(near(m.centre, Vec2::new(110.0, 90.0)) && near(m.place, Vec2::new(260.0, 60.0)), "{m:?}");
    assert_eq!(shown(&mut e, 260, 60), [200, 0, 0, 255]);
    assert_eq!(e.document().layer(ball).unwrap().pixels.pixel(110, 90), [200, 0, 0, 255]);
}

#[test]
fn a_drag_where_nothing_is_drawn_moves_it_only_when_asked_and_another_layers_drawing_is_picked() {
    let (mut e, ball) = work();
    assert!(!e.object_move_all(), "as shipped (the official help)");
    let (a, b) = (screen(&e, 250.0, 200.0), screen(&e, 300.0, 200.0));
    assert!(!drag(&mut e, a, b));
    assert!(!e.chosen_keys().unwrap().any_key());
    e.set_object_move_all(true);
    assert!(drag(&mut e, a, b));
    assert!(near(e.key_motion().unwrap().place, Vec2::new(250.0, 150.0)));
    e.set_object_move_all(false);
    // its frame's line moves it too
    let (a, b) = (screen(&e, 90.0, 100.0), screen(&e, 40.0, 100.0));
    assert!(drag(&mut e, a, b));
    assert!(near(e.key_motion().unwrap().place, Vec2::new(200.0, 150.0)));
    // a press on another layer's drawing picks that one
    let mut d = e.document().clone();
    let other = d.add_above(Some(ball), LayerKind::Raster);
    for x in 250..270 {
        for y in 200..220 {
            d.layer_mut(other).unwrap().pixels.set_pixel(x, y, [0, 0, 255, 255]);
        }
    }
    e.replace_document(d);
    e.select_layer(ball);
    let p = screen(&e, 260.0, 210.0);
    assert!(e.object_press(p));
    e.object_release();
    assert_eq!(e.layer(), other);
    assert!(e.key_box().is_none(), "no box round a layer without keyframes");
    // and back: the keyed one pressed is picked and dragged at once
    let (a, b) = (screen(&e, 110.0, 90.0), screen(&e, 120.0, 90.0));
    assert!(drag(&mut e, a, b));
    assert_eq!(e.layer(), ball);
    assert!(near(e.key_motion().unwrap().place, Vec2::new(210.0, 150.0)));
}

#[test]
fn a_cels_keyframes_are_its_folders_and_a_keyed_folder_governs_what_it_holds() {
    let mut e = Editor::new(AnimationWork::default().document());
    let folder = e.chosen_anim_folder().unwrap();
    let cel = e.document().layer(folder).unwrap().children[0].id;
    e.select_layer(cel);
    assert!(!e.refuses_strokes());
    assert!(e.toggle_keyframes());
    assert_eq!((e.key_target(), e.timeline().unwrap().keyed[0].layer), (folder, folder));
    assert!(!e.document().layer(cel).unwrap().paintable(), "its cels are locked");
    assert!(e.refuses_strokes());
    assert!(e.set_key_number(Channel::PlaceX, 500.0));
    assert_eq!(e.document().layer(folder).unwrap().moved.map(|m| m.e), Some(500.0 - 432.0));
    assert!(!e.key_scales_whole());
    assert!(e.toggle_keyframes() && !e.keyframes_on());
    assert!(e.document().layer(cel).unwrap().paintable() && e.document().layer(folder).unwrap().moved.is_none());
    assert!(e.toggle_keyframes());
    assert_eq!(e.key_motion().unwrap().place.x, 500.0, "on again, its keys are back (the official help)");
    // a layer folder scales whole only, and its keys are its layers'
    let (mut e, ball) = work();
    e.toggle_keyframes();
    let mut d = e.document().clone();
    let group = d.group(&[ball]).unwrap();
    e.replace_document(d);
    e.select_layer(group);
    assert!(e.toggle_keyframes() && e.key_scales_whole());
    assert!(e.set_key_number(Channel::ScaleX, 40.0));
    assert_eq!(e.key_motion().unwrap().scale, Vec2::new(40.0, 40.0));
    e.select_layer(ball);
    assert!(e.keyframes_on() && e.key_target() == group);
}

#[test]
fn the_numbers_key_the_frame_shown_and_the_list_says_how_new_keys_move_on() {
    let (mut e, ball) = work();
    assert!(e.set_key_number(Channel::Turn, 10.0));
    let steps = e.history_done();
    assert!(e.set_key_number(Channel::Turn, 25.0));
    assert_eq!(e.history_done(), steps, "a slider's run is one step");
    assert!(e.set_key_number(Channel::ScaleX, 50.0));
    assert_eq!(e.key_motion().unwrap().scale, Vec2::new(50.0, 50.0), "the proportions kept");
    // the interpolation chosen with no key here: the next keys move on by it
    e.go_to_frame(6);
    assert!(!e.set_key_interp(Interp::Linear));
    assert!(e.set_key_number(Channel::Turn, 65.0));
    assert_eq!(e.row_key(KeyRow::Turn).map(|k| k.interp), Some(Interp::Linear));
    assert!(e.row_key(KeyRow::Scale).is_none());
    // the key buttons: a whole key added, the rows stepped through, taken away
    assert!(e.can_add_keyframe() && e.add_keyframe() && !e.can_add_keyframe() && !e.add_keyframe());
    assert!(e.row_key(KeyRow::Scale).is_some());
    assert_eq!(e.row_neighbours(KeyRow::Scale), (true, false));
    assert!(e.toggle_row_key(KeyRow::Scale, true) && e.row_key(KeyRow::Scale).is_none());
    assert!(e.go_to_key(false) && e.current_frame() == Some(0));
    assert!(!e.go_to_key_of(&[KeyRow::Scale], true) && e.go_to_key_of(&[KeyRow::Turn], true));
    assert_eq!(e.current_frame(), Some(6));
    // the opacity on a key of its own
    assert!(e.set_key_opacity(0.5) && e.row_key(KeyRow::Opacity).is_some());
    assert!(e.delete_keyframe() && e.key_here_on_layer().is_none());
    assert_eq!(e.document().layer(ball).unwrap().opacity, 1.0, "no opacity key left: its own");
    assert!(e.delete_all_keyframes() && !e.chosen_keys().unwrap().any_key());
    assert!(!e.delete_all_keyframes());
}

#[test]
fn a_keyed_layer_is_drawn_on_only_while_it_is_edited() {
    let (mut e, ball) = work();
    e.set_key_number(Channel::PlaceX, 300.0);
    e.select_tool_named("Pen");
    let pen = |t: f64| crate::editor::PenState::new(1.0, t);
    let start = screen(&e, 60.0, 60.0);
    assert!(e.refuses_strokes() && !e.stroke_begin_as(start, pen(0.0), false));
    assert!(!e.transform_begin((false, false)), "nor scaled for good");
    assert!(e.toggle_key_editing() && e.key_editing());
    assert!(e.key_box().is_none() && !e.refuses_strokes());
    assert_eq!(shown(&mut e, 110, 90), [200, 0, 0, 255], "shown before its keys move it");
    assert!(e.stroke_begin_as(start, pen(0.0), false));
    for k in 1..=10 {
        let to = screen(&e, 60.0 + k as f32 * 4.0, 60.0);
        e.stroke_to(to, pen(f64::from(k) * 0.01));
    }
    e.stroke_end();
    assert!(e.document().layer(ball).unwrap().pixels.pixel(80, 60)[3] > 0, "where the pen was");
    assert!(e.undo() && e.key_editing() && e.redo() && e.key_editing(), "undoing the line doesn't end it");
    // another track chosen: off again (the official help), and the line moves with its layer
    let cel = e.document().layers.iter().find(|l| l.anim_folder).unwrap().children[0].id;
    e.select_layer(cel);
    assert!(!e.key_editing());
    let p = shown(&mut e, 180, 60);
    assert!(p[0] < 100, "100 px along: {p:?}");
}

/// A work to look at and to open elsewhere: a ball with a stripe rolling along an arc (placed, turned
/// and scaled by smooth keys at frames 1, 17 and 33) over an animation folder whose three cels walk
/// across by linear keys, on grass that stays. The ball's layer is the last.
fn sample() -> craftstudiopaint_engine::document::Document {
    use craftstudiopaint_engine::raster::Raster;
    let mut doc = AnimationWork { frames: 40, ..AnimationWork::default() }.document();
    let disc = |r: &mut Raster, (cx, cy): (f32, f32), radius: f32, ink: &dyn Fn(f32, f32) -> [u8; 3]| {
        for y in 0..r.height() {
            for x in 0..r.width() {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let cover = (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let [a, b, c] = ink(dx, dy).map(|v| (f32::from(v) * cover).round() as u8);
                    r.set_pixel(x, y, [a, b, c, (cover * 255.0).round() as u8]);
                }
            }
        }
    };
    let folder = doc.layers.iter().find(|l| l.anim_folder).map_or(0, |l| l.id);
    let first = doc.layer(folder).unwrap().children[0].id;
    let grass = doc.add_layer_at_bottom();
    if let Some(l) = doc.layer_mut(grass) {
        l.name = "Grass".into();
        for y in 470..648 {
            for x in 0..864 {
                l.pixels.set_pixel(x, y, [120, 190, 110, 255]);
            }
        }
    }
    let mut e = Editor::new(doc);
    e.select_layer(first);
    // three cels, each a bean a little lower or higher, every four frames
    for (cel, lift) in [0.0, -14.0, 6.0].into_iter().enumerate() {
        if cel > 0 {
            e.go_to_frame(cel as u32 * 4);
            e.new_animation_cel();
        }
        let id = e.layer();
        if let Some(l) = e.document.layer_mut(id) {
            disc(&mut l.pixels, (150.0, 420.0 + lift), 42.0, &|dx, dy| {
                if dy < -12.0 && (dx - 16.0).abs() < 6.0 { [20, 20, 20] } else { [90, 120, 210] }
            });
        }
    }
    for (frame, cel) in [(12, "1"), (16, "2"), (20, "3"), (24, "1"), (28, "2"), (32, "3"), (36, "1")] {
        e.assign_cel(folder, frame, Some(cel));
    }
    e.toggle_keyframes();
    e.set_key_interp(Interp::Linear);
    e.go_to_frame(0);
    e.add_keyframe();
    e.go_to_frame(39);
    e.set_key_number(Channel::PlaceX, 432.0 + 440.0);
    let mut doc = e.document.clone();
    let top = doc.layers.last().map(|l| l.id);
    let ball = doc.add_above(top, LayerKind::Raster);
    if let Some(l) = doc.layer_mut(ball) {
        l.name = "Ball".into();
        disc(&mut l.pixels, (200.0, 400.0), 60.0, &|dx, _| {
            if dx.abs() < 14.0 { [250, 240, 200] } else { [214, 64, 48] }
        });
    }
    let mut e = Editor::new(doc);
    e.select_layer(ball);
    e.toggle_keyframes();
    e.go_to_frame(0);
    e.set_key_number(Channel::CentreX, 200.0);
    e.set_key_number(Channel::CentreY, 400.0);
    e.add_keyframe();
    for (frame, place, scale, turn) in [(16, (432.0, 170.0), 140.0, 180.0), (32, (660.0, 400.0), 70.0, 400.0)] {
        e.go_to_frame(frame);
        e.set_key_number(Channel::PlaceX, place.0);
        e.set_key_number(Channel::PlaceY, place.1);
        e.set_key_number(Channel::ScaleX, scale);
        e.set_key_number(Channel::Turn, turn);
    }
    e.go_to_frame(0);
    e.document.clone()
}

#[test]
fn a_moving_work_goes_out_moving_and_comes_back_from_both_files() {
    // the sample: the ball where its keys have it in what goes out, at the output frame's size and cut
    // from pixels that slide in from the blank space round it
    let doc = sample();
    let red = |p: [u8; 4]| p[0] > 180 && p[1] < 90 && p[2] < 90;
    let out = |f: u32| crate::animexport::frame_picture(&doc, f, 720, 540);
    // (the ball's side, off its stripe: the output frame starts at (72, 54))
    assert!(red(out(0).pixel(200 - 72 + 40, 400 - 54)), "{:?}", out(0).pixel(168, 346));
    assert!(red(out(16).pixel(432 - 72 - 60, 170 - 54)) && !red(out(16).pixel(168, 346)));
    let half = crate::animexport::frame_picture(&doc, 16, 360, 270);
    assert!(red(half.pixel(150, 58)), "scaled: {:?}", half.pixel(150, 58));
    // the bean at the last frame, 440 right of where it was drawn
    let p = out(39).pixel(150 + 440 - 72 - 20, 420 - 54 + 20);
    assert!(p[2] > 180 && p[0] < 120, "{p:?}");
    let same = |d: &craftstudiopaint_engine::document::Document, what: &str| {
        for f in [0, 5, 16, 30, 39] {
            let (a, b) = (out(f), crate::animexport::frame_picture(d, f, 720, 540));
            let worst = (0..540)
                .flat_map(|y| (0..720).map(move |x| (x, y)))
                .map(|(x, y)| a.pixel(x, y).iter().zip(b.pixel(x, y)).map(|(p, q)| p.abs_diff(q)).max().unwrap_or(0))
                .max();
            assert!(worst <= Some(1), "{what}, frame {f}: {worst:?} off");
        }
    };
    let chosen = doc.layers.last().unwrap().id;
    same(&crate::files::read_project(&crate::files::project_bytes(&doc, chosen)).unwrap().0, "the project file");
    same(&crate::clip::read(&crate::clip::write(&doc, chosen)).unwrap().0, ".clip");
    // into the folder `CRAFT_ANIM_SAMPLE` names: the work to open elsewhere and its movement as a GIF;
    // and the app's own keyed file there read
    let Ok(dir) = std::env::var("CRAFT_ANIM_SAMPLE") else { return };
    let dir = std::path::Path::new(&dir);
    std::fs::write(dir.join("anim-move.clip"), crate::clip::write(&doc, chosen)).unwrap();
    let mut s = crate::animexport::AnimExport::first(crate::animexport::AnimFormat::Gif, &doc);
    s.fps = 30;
    std::fs::write(dir.join("anim-move.gif"), crate::animexport::file(&doc, &s).unwrap()).unwrap();
    if let Ok(bytes) = std::fs::read(dir.join("anim-key.clip")) {
        let (read, _, _) = crate::clip::read(&bytes).unwrap();
        let t = read.animation.as_ref().unwrap().timeline().unwrap();
        let k = &t.keyed[0];
        assert!(k.on && k.keep_aspect && k.own_opacity() == 1.0);
        assert_eq!(k.motion_at(5), Motion::still(Vec2::new(432.0, 324.0)), "the app's values without keys");
        assert_eq!(k.frames(KeyRow::Opacity), [1, 9]);
    }
}

#[test]
fn what_is_drawn_in_the_blank_space_slides_into_the_frame_that_goes_out() {
    let mut doc = AnimationWork::default().document();
    let top = doc.layers.last().map(|l| l.id);
    let id = doc.add_above(top, LayerKind::Raster);
    // left of the output frame, which starts at (72, 54)
    for y in 300..320 {
        for x in 10..30 {
            doc.layer_mut(id).unwrap().pixels.set_pixel(x, y, [0, 0, 0, 255]);
        }
    }
    let mut e = Editor::new(doc);
    e.select_layer(id);
    e.toggle_keyframes();
    e.add_keyframe();
    e.go_to_frame(10);
    e.set_key_number(Channel::PlaceX, 432.0 + 100.0);
    let at = |frame: u32, x: u32| crate::animexport::frame_picture(e.document(), frame, 720, 540).pixel(x, 310 - 54);
    assert_eq!((at(0, 48), at(10, 48)), ([255, 255, 255, 255], [0, 0, 0, 255]), "110 to 130 across, less 72");
    assert_eq!((at(10, 36)[0], at(10, 60)[0]), (255, 255), "its edges where its key has them");
}
