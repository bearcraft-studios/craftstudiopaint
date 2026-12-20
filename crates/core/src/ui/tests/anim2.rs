//! Keyframed movement through the interface: a layer's track and its keys on the Timeline palette, the
//! Keyframe interpolation list, the object tool's box and the tool settings' key rows, the layer
//! palette's mark.

use craftstudiopaint_engine::animation::{Interp, KeyRow};
use craftstudiopaint_engine::document::{LayerId, LayerKind};

use super::super::animation::{AnimAction, KEY_INTERP_LIST};
use super::super::timeline;
use super::*;
use crate::editor::animating::AnimationWork;
use crate::panels::operation_item as op;

/// A rig with an animation work, the Timeline palette shown and the object tool in hand; a layer
/// "Ball" with a black square on it over the animation folder, chosen.
fn ball_rig() -> (Rig, LayerId) {
    let mut r = Rig::new(LayoutKind::Desktop);
    let mut doc = AnimationWork::default().document();
    let top = doc.layers.last().map(|l| l.id);
    let ball = doc.add_above(top, LayerKind::Raster);
    doc.layer_mut(ball).unwrap().name = "Ball".into();
    for y in 150..200 {
        for x in 200..250 {
            doc.layer_mut(ball).unwrap().pixels.set_pixel(x, y, [0, 0, 0, 255]);
        }
    }
    r.e.replace_document(doc);
    r.e.select_layer(ball);
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::TimelinePalette));
    r.frame();
    r.e.fit();
    let slot = super::super::operation_slot() as u8;
    r.ui.take_slot(&mut r.e, &mut r.t, slot);
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    r.frame();
    (r, ball)
}

/// Scrolls the tool settings until `hit` shows there, then presses it.
fn press_setting(r: &mut Rig, hit: Hit) {
    for off in (0..1600).step_by(40) {
        r.ui.scroll.insert(super::super::hits::ScrollId::Settings, off as f32);
        if r.find(hit).is_some() {
            return r.click(hit);
        }
    }
    panic!("{hit:?} isn't in the tool settings");
}

fn words(r: &mut Rig) -> Vec<String> {
    let shapes = r.frame().shapes;
    shapes.iter().filter_map(|s| if let Shape::Text { text, .. } = s { Some(text.to_string()) } else { None }).collect()
}

fn icons(r: &mut Rig, icon: Icon, rgb: u32) -> usize {
    let want = 0xFF00_0000 | rgb;
    let shapes = r.frame().shapes;
    shapes.iter().filter(|s| matches!(s, Shape::Glyph { icon: i, colour, .. } if *i == icon && *colour == want)).count()
}

/// Drags the pointer on the canvas from one canvas point to another.
fn drag_canvas(r: &mut Rig, from: (f32, f32), to: (f32, f32)) {
    let m = r.e.to_screen();
    let at = |p: (f32, f32)| m.apply(craftstudiopaint_engine::geom::Vec2::new(p.0, p.1));
    let (a, b) = (at(from), at(to));
    r.ev(Phase::Down, a.x, a.y);
    r.ev(Phase::Move, (a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    r.ev(Phase::Move, b.x, b.y);
    r.ev(Phase::Up, b.x, b.y);
}

#[test]
fn every_layer_has_a_track_and_turning_its_keyframes_on_marks_it_everywhere() {
    let (mut r, ball) = ball_rig();
    let tracks = timeline::tracks(&r.e);
    assert_eq!((tracks.first(), tracks.len()), (Some(&Some(ball)), 3), "the layer's, the folder's, the paper's");
    assert!(words(&mut r).contains(&"Ball :".to_owned()), "measured: \"Layer 1 :\" before its keyframes are on");
    let locked = |r: &mut Rig| {
        r.frame().shapes.iter().filter(|s| matches!(s, Shape::Glyph { icon: Icon::KeyLocked, .. })).count()
    };
    assert_eq!(locked(&mut r), 0);
    r.click(Hit::Act(Action::Anim(AnimAction::ToggleKeyframes)));
    assert!(r.e.keyframes_on());
    let w = words(&mut r);
    assert!(w.contains(&"Ball : Transform".to_owned()), "measured");
    assert!(w.contains(&"[Editing Animation]".to_owned()), "the official help's picture");
    assert_eq!(locked(&mut r), 1, "a pencil and a padlock on its row (measured)");
    // the list and Edit layers live; nothing to delete yet
    let hit = |r: &Rig, h: Hit| r.ui.hits.iter().any(|(_, x)| *x == h);
    assert!(hit(&r, Hit::Choice(ChoiceId::Anim(KEY_INTERP_LIST))));
    assert!(hit(&r, Hit::Act(Action::Anim(AnimAction::EditKeyed))));
    assert!(!hit(&r, Hit::Act(Action::Anim(AnimAction::DeleteKeyframe))));
}

#[test]
fn the_drawing_dragged_at_two_frames_leaves_two_keys_that_the_timeline_takes_by_their_diamonds() {
    let (mut r, ball) = ball_rig();
    r.click(Hit::Act(Action::Anim(AnimAction::ToggleKeyframes)));
    drag_canvas(&mut r, (225.0, 175.0), (325.0, 175.0));
    let ruler = r.rect(Hit::TimelineRuler);
    let middle = |f: u32| timeline::frame_x(ruler.x, f, timeline::FRAME_W, 0.0) + timeline::FRAME_W / 2.0;
    r.click_at(middle(10), ruler.y + ruler.h / 2.0);
    assert_eq!((r.e.current_frame(), r.e.layer()), (Some(10), ball), "the ruler leaves the layer chosen");
    drag_canvas(&mut r, (325.0, 175.0), (325.0, 375.0));
    let k = r.e.chosen_keys().unwrap().clone();
    assert_eq!(k.frames(KeyRow::Transform), [0, 10]);
    let place = k.motion_at(10).place;
    assert!((place.x - 532.0).abs() < 1.5 && (place.y - 524.0).abs() < 1.5, "{place:?}");
    // two diamonds, the first whole, the second small (its place alone changed), smooth's colour
    let smooth = crate::panels::key_colour(Interp::Smooth);
    let before = (icons(&mut r, Icon::KeyWhole, smooth), icons(&mut r, Icon::KeyPart, smooth));
    assert!(before.0 >= 1 && before.1 >= 1, "{before:?}");
    // pressed a little left of its frame, the first's diamond still takes it: its frame, framed red
    let track = r.rect(Hit::TimelineTrack(ball));
    let x = timeline::frame_x(track.x, 10, timeline::FRAME_W, 0.0) - 4.0;
    r.click_at(x, track.y + 17.0);
    assert_eq!((r.e.current_frame(), r.ui.timeline.key), (Some(10), Some((ball, 10))));
    assert!(icons(&mut r, Icon::KeyWhole, 0xFF5252) == 1, "the official help's picture");
    // the list: linear, the key's colour with it; Delete takes the key away
    r.click(Hit::Choice(ChoiceId::Anim(KEY_INTERP_LIST)));
    assert!(words(&mut r).contains(&"Linear".to_owned()));
    r.click(Hit::PopupItem(1));
    assert_eq!(r.e.key_here_on_layer().map(|k| k.interp), Some(Interp::Linear));
    assert!(icons(&mut r, Icon::KeyPart, crate::panels::key_colour(Interp::Linear)) >= 1);
    r.click(Hit::Act(Action::Anim(AnimAction::DeleteKeyframe)));
    assert_eq!(r.e.chosen_keys().unwrap().frames(KeyRow::Transform), [0]);
    assert!(r.e.undo());
}

#[test]
fn the_tool_settings_show_where_it_stands_with_a_key_button_beside_each_row() {
    let (mut r, _) = ball_rig();
    r.click(Hit::Act(Action::Anim(AnimAction::ToggleKeyframes)));
    let rows = crate::panels::operation_rows(&r.e, 0);
    let labels: Vec<&str> =
        rows.iter().skip_while(|row| row.item != op::KEY_TRANSFORM).map(|row| row.label.as_str()).collect();
    // the official help's rows, in order
    assert_eq!(
        labels,
        [
            "Transform",
            "Position",
            "X",
            "Y",
            "Scale ratio",
            "W",
            "H",
            "Keep aspect ratio",
            "Rotation angle",
            "Center of rotation",
            "X",
            "Y",
            "Layer opacity"
        ]
    );
    assert!(rows.iter().filter(|row| row.key.is_some()).all(|row| row.key.is_some_and(|k| !k.whole && !k.part)));
    // the rotation's button sets a key on it alone; its slider changes it; pressed again it goes
    press_setting(&mut r, Hit::PropButton(op::KEY_TURN, 1));
    assert!(r.e.row_key(KeyRow::Turn).is_some_and(|k| k.whole) && r.e.row_key(KeyRow::Place).is_none());
    assert!(crate::panels::set_property(&mut r.e, op::KEY_TURN, 30.0));
    assert_eq!(r.e.key_motion().unwrap().turn, 30.0);
    r.e.go_to_frame(12);
    r.frame();
    press_setting(&mut r, Hit::PropButton(op::KEY_TURN, 0));
    assert_eq!(r.e.current_frame(), Some(0), "the key before");
    press_setting(&mut r, Hit::PropButton(op::KEY_TURN, 1));
    assert!(r.e.row_key(KeyRow::Turn).is_none());
    // the rows fold under Transform's "-"
    press_setting(&mut r, Hit::Toggle(ToggleId::Plus(op::KEY_TRANSFORM)));
    assert!(!words(&mut r).contains(&"Rotation angle".to_owned()));
}

#[test]
fn edit_layers_with_active_keyframes_is_ticked_in_the_menu_and_goes_with_another_track() {
    let (mut r, _) = ball_rig();
    let line = |r: &mut Rig| {
        r.frame();
        let items = menus::items(3, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui));
        let track = items.into_iter().find(|i| i.label == "Edit track").unwrap();
        let line = track.sub.into_iter().find(|i| i.label == "Edit layers with active keyframes").unwrap();
        (line.enabled, line.checked)
    };
    assert_eq!(line(&mut r), (false, false));
    r.click(Hit::Act(Action::Anim(AnimAction::ToggleKeyframes)));
    assert_eq!(line(&mut r), (true, false));
    r.click(Hit::Act(Action::Anim(AnimAction::EditKeyed)));
    assert_eq!(line(&mut r), (true, true));
    let folder = r.e.document().layers.iter().find(|l| l.anim_folder).map(|l| l.id).unwrap();
    let track = r.rect(Hit::TimelineTrack(folder));
    r.click_at(track.x + 60.0, track.y + 8.0);
    assert!(!r.e.key_editing(), "the official help");
}

#[test]
fn the_timelines_cels_show_their_pictures_and_the_page_managers_ids_stay_clear_of_them() {
    let (mut r, ball) = ball_rig();
    r.frame();
    let cel = r.e.document().layers.iter().find(|l| l.anim_folder).unwrap().children[0].id;
    for id in [ball, cel] {
        let image = images::CEL_THUMBNAIL + id;
        assert!(image < story::PAGE_THUMB);
        let picture = r.ui.images.get(image, &r.e).expect("the track's picture is made");
        assert!(picture.rgba.as_chunks::<4>().0.contains(&[255; 4]), "white where nothing is drawn");
    }
}

#[test]
fn a_number_its_name_reaches_in_a_narrow_palette_stands_under_it_and_the_rows_over_the_keys_keep_their_width() {
    let (mut r, _) = ball_rig();
    let wide = r.rect(Hit::Toggle(ToggleId::Plus(op::TRANSPARENT))).w;
    r.click(Hit::Act(Action::Anim(AnimAction::ToggleKeyframes)));
    assert_eq!(r.rect(Hit::Toggle(ToggleId::Plus(op::TRANSPARENT))).w, wide, "only the keyed rows make room");
    press_setting(&mut r, Hit::PropButton(op::KEY_TURN, 1));
    assert!(crate::panels::set_property(&mut r.e, op::KEY_TURN, -123.4));
    let shapes = r.frame().shapes;
    let at = |what: &str| {
        shapes.iter().find_map(|s| match s {
            Shape::Text { x, y, w, h, text, size, align, .. } if text == what => {
                let ink = build::text_width(text, *size);
                let left = if *align == super::super::draw::Align::Right { x + w - ink } else { *x };
                Some((left, left + ink, y + h / 2.0))
            }
            _ => None,
        })
    };
    let (name, number) = (at("Rotation angle").expect("the name"), at("-123.4").expect("the number"));
    assert!(number.0 > name.1 || number.2 - name.2 > 10.0, "one over the other: {name:?} {number:?}");
}

#[test]
fn the_output_frame_is_lined_on_the_canvas_where_measured() {
    let (mut r, _) = ball_rig();
    let m = r.e.to_screen();
    let lines: Vec<[f32; 4]> = r
        .frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Line { x0, y0, x1, y1, colour: 0xFF9A_9ACD, .. } => Some([*x0, *y0, *x1, *y1]),
            _ => None,
        })
        .collect();
    let (a, b) = (
        m.apply(craftstudiopaint_engine::geom::Vec2::new(72.0, 54.0)),
        m.apply(craftstudiopaint_engine::geom::Vec2::new(792.0, 594.0)),
    );
    assert_eq!(lines, [[a.x, a.y, b.x, a.y], [b.x, a.y, b.x, b.y], [b.x, b.y, a.x, b.y], [a.x, b.y, a.x, a.y]]);
    // an illustration has none
    let mut plain = Rig::new(LayoutKind::Desktop);
    assert!(!plain.frame().shapes.iter().any(|s| matches!(s, Shape::Line { colour: 0xFF9A_9ACD, .. })));
}
