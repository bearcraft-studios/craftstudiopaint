//! Animation works through the interface: New's animation kind, Window › Timeline, the Timeline
//! palette's ruler, tracks and buttons, the Animation menu, the dialogs, File › Export animation.

use super::super::animation::{AnimAction, AnimDialog, F_END, F_FPS};
use super::super::timeline;
use super::*;

/// A rig with a new animation work made through New (its animation kind, then OK).
fn animation_rig() -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::NewKind(5)));
    match &r.ui.dialog {
        Some(Dialog::NewCanvas(n)) => {
            assert!(n.animation.is_some(), "the animation kind chosen");
            assert!(n.name.starts_with("Animation "), "measured: Animation <date>, not {}", n.name);
        }
        other => panic!("New isn't open: {other:?}"),
    }
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r
}

#[test]
fn new_makes_an_animation_work_and_window_timeline_shows_its_palette_under_the_canvas() {
    let mut r = animation_rig();
    assert_eq!(r.e.document().size(), (864, 648), "720 x 540 and its blank space (measured)");
    let one = r.e.document().all().iter().find(|l| l.name == "1").map(|l| l.id);
    assert_eq!(Some(r.e.layer()), one, "cel 1 chosen (measured)");
    assert!(r.e.timeline().is_some());
    let before = r.ui.layout_frame();
    assert_eq!(before.timeline.h, 0.0, "hidden as shipped (measured)");
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::TimelinePalette));
    let f = r.ui.layout_frame();
    assert!((f.timeline.h - timeline::BOOTH_HEIGHT).abs() < 1e-3);
    assert!(f.canvas.h < before.canvas.h, "the canvas window gives up the room");
    assert!((f.timeline.x - before.canvas.x).abs() < 1e-3, "across the canvas window's column");
    // the Window menu ticks it
    let items = menus::items(8, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui));
    let line = items.iter().find(|i| i.label == "Timeline(X)").unwrap();
    assert!(line.enabled && line.checked);
}

#[test]
fn a_press_on_the_ruler_shows_that_frame_and_chooses_the_cel_shown_there() {
    let mut r = animation_rig();
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::TimelinePalette));
    r.e.new_animation_cel(); // cel 2 at frame 2
    let one = r.e.document().all().iter().find(|l| l.name == "1").unwrap().id;
    let ruler = r.rect(Hit::TimelineRuler);
    // frame 1's middle: a margin and the start marker's slot in, then half a frame
    let x = timeline::frame_x(ruler.x, 0, timeline::FRAME_W, 0.0) + timeline::FRAME_W / 2.0;
    r.click_at(x, ruler.y + ruler.h / 2.0);
    assert_eq!(r.e.current_frame(), Some(0));
    assert_eq!(r.e.layer(), one, "the cel shown at frame 1 chosen (measured)");
    // the layer palette's row reads the cel shown
    let rows = crate::layers::layer_panel(&r.e).rows;
    assert!(rows.iter().any(|row| row.name == "Animation folder : 1"), "measured form");
}

#[test]
fn the_palettes_buttons_play_step_and_make_cels() {
    let mut r = animation_rig();
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::TimelinePalette));
    r.click(Hit::Act(Action::Anim(AnimAction::NewCel)));
    assert_eq!(r.e.current_frame(), Some(1));
    r.click(Hit::Act(Action::Anim(AnimAction::GoStart)));
    assert_eq!(r.e.current_frame(), Some(0));
    r.click(Hit::Act(Action::Anim(AnimAction::GoNext)));
    assert_eq!(r.e.current_frame(), Some(1));
    r.click(Hit::Act(Action::Anim(AnimAction::PlayStop)));
    assert!(r.e.playing());
    // Esc stops it (the official help)
    r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false);
    assert!(!r.e.playing());
    // the first frame has none before it: Go to start and previous greyed (measured in the menu)
    r.click(Hit::Act(Action::Anim(AnimAction::GoStart)));
    assert_eq!(r.e.current_frame(), Some(0));
    r.frame();
    for greyed in [AnimAction::GoStart, AnimAction::GoPrevious] {
        assert!(!r.ui.hits.iter().any(|(_, h)| *h == Hit::Act(Action::Anim(greyed))), "{greyed:?} greyed");
    }
    let items = menus::items(3, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui));
    let moves = items.iter().find(|i| i.label == "Move frame").unwrap();
    let lit: Vec<&str> = moves.sub.iter().filter(|i| i.enabled).map(|i| i.label.as_str()).collect();
    assert!(!lit.contains(&"Go to start") && !lit.contains(&"Go to previous frame") && lit.contains(&"Go to end"));
}

#[test]
fn the_animation_menu_lights_its_lines_on_an_animation_work_only() {
    let r = Rig::new(LayoutKind::Desktop);
    let lit = |r: &Rig| -> Vec<String> {
        menus::items(3, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui))
            .iter()
            .filter(|i| i.enabled && !i.separator)
            .map(|i| i.label.clone())
            .collect()
    };
    let plain = lit(&r);
    for l in ["New animation cel", "Play/Stop", "Move frame"] {
        assert!(!plain.contains(&l.to_owned()), "{l} greyed on an illustration (measured on the phone)");
    }
    let mut r = animation_rig();
    let anim = lit(&r);
    for l in ["New animation cel", "Edit track", "Play/Stop", "Playback settings", "Move frame", "Show animation cels"]
    {
        assert!(anim.contains(&l.to_owned()), "{l} lit");
    }
    // the playback settings ticked as shipped (measured): real time, loop, quality
    let items = menus::items(3, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui));
    let playback = items.iter().find(|i| i.label == "Playback settings").unwrap();
    let ticked: Vec<&str> = playback.sub.iter().filter(|i| i.checked).map(|i| i.label.as_str()).collect();
    assert_eq!(ticked, ["Play in real time", "Loop play", "Prefer quality"]);
    // File › Export animation lit too
    r.frame();
    let file = menus::items(0, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui));
    let export = file.iter().find(|i| i.label.starts_with("Export animation")).unwrap();
    assert!(export.enabled && export.sub.iter().any(|i| i.label == "Animated GIF..." && i.enabled));
}

#[test]
fn change_settings_and_frame_rate_open_with_the_timelines_numbers_and_ok_keeps_them() {
    let mut r = animation_rig();
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::SettingsDialog));
    match r.ui.dialog.as_ref() {
        Some(Dialog::Anim(d)) => assert_eq!(d.field(F_END), "121", "the frame after the 120th (measured)"),
        other => panic!("{other:?}"),
    }
    if let Some(Dialog::Anim(d)) = r.ui.dialog.as_mut() {
        d.set_field(F_END, "49");
    }
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert_eq!(r.e.timeline().unwrap().end, 48);
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::FrameRateDialog));
    assert!(
        matches!(r.ui.dialog.as_ref(), Some(Dialog::Anim(d)) if matches!(**d, AnimDialog::FrameRate { fps: 30, .. }))
    );
    if let Some(Dialog::Anim(d)) = r.ui.dialog.as_mut() {
        d.set_field(F_FPS, "24");
    }
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert_eq!(r.e.timeline().unwrap().fps, 24);
    // the dialogs draw with their measured sizes
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::NewTimelineDialog));
    let size = r.ui.dialog.as_ref().unwrap().size();
    assert!((size.0 * 1.5 - 734.0).abs() < 0.5 && (size.1 * 1.5 - 384.0).abs() < 0.5);
    r.frame();
}

#[test]
fn an_animated_gif_is_asked_where_then_its_settings_then_written() {
    let mut r = animation_rig();
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::ExportFile(FileKind::Gif)));
    assert!(r.ui.requests.iter().any(|q| matches!(q, UiRequest::ChooseExport { kind: FileKind::Gif, .. })));
    r.ui.export_chosen(&r.e, "a.gif", "C:/x/a.gif", FileKind::Gif);
    match r.ui.dialog.as_ref() {
        Some(Dialog::Anim(d)) => match &**d {
            AnimDialog::Export { settings, .. } => {
                assert_eq!((settings.width, settings.height, settings.fps), (560, 420, 8))
            }
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
    r.frame();
    r.ui.requests.clear();
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(r.ui.requests.iter().any(|q| matches!(q, UiRequest::Save { kind: FileKind::Gif, ask: false, .. })));
    let bytes = made(&mut r, FileKind::Gif);
    assert_eq!(&bytes[..6], b"GIF89a");
}

/// The animation's file as it is written.
fn made(r: &mut Rig, kind: FileKind) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    r.ui.anim_file(&r.e, kind).unwrap()(&mut out).unwrap();
    out.into_inner()
}

#[test]
fn an_image_sequence_writes_one_picture_a_frame_into_its_folder() {
    let mut r = animation_rig();
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::ExportSequence));
    if let Some(Dialog::Anim(d)) = r.ui.dialog.as_mut()
        && let AnimDialog::Sequence { settings, .. } = &mut **d
    {
        settings.to = 3;
    }
    r.ui.folder_chosen(&mut r.e, "C:/out", "C:/out");
    r.ui.requests.clear();
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let names: Vec<String> =
        r.ui.requests
            .iter()
            .filter_map(|q| match q {
                UiRequest::SaveInFolder { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect();
    assert_eq!(names, ["Timeline 1_0000.bmp", "Timeline 1_0001.bmp", "Timeline 1_0002.bmp"], "measured naming");
    for _ in 0..3 {
        let bmp = made(&mut r, FileKind::Bmp);
        assert_eq!(&bmp[..2], b"BM");
        r.ui.saved_in_folder(true);
    }
    assert!(matches!(r.ui.dialog, Some(Dialog::Message(_))), "says when done");
    assert!(r.ui.anim_file(&r.e, FileKind::Bmp).is_none(), "the queue is empty");
}

#[test]
fn onion_skin_settings_keep_their_numbers_and_colours() {
    let mut r = animation_rig();
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::OnionDialog));
    if let Some(Dialog::Anim(d)) = r.ui.dialog.as_mut() {
        d.set_field(super::super::animation::F_BEFORE, "3");
        d.set_onion_colour(true, 0xFF0000);
    }
    r.frame();
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let o = r.e.animation().unwrap().onion;
    assert_eq!((o.before, o.before_colour.clamped().rgb_hex()), (3, 0xFF0000));
}

#[test]
fn every_animation_dialog_draws_with_its_title_and_takes_cancel() {
    let mut r = animation_rig();
    let opens: [(AnimAction, &str); 8] = [
        (AnimAction::GoToDialog, "Go to specified frame"),
        (AnimAction::InsertFramesDialog, "Insert frame"),
        (AnimAction::DeleteFramesDialog, "Delete frame"),
        (AnimAction::AssignCelDialog, "Select layer"),
        (AnimAction::OnionDialog, "Onion skin settings"),
        (AnimAction::SettingsDialog, "Change settings"),
        (AnimAction::FrameRateDialog, "Change frame rate"),
        (AnimAction::NewTimelineDialog, "New timeline"),
    ];
    for (a, title) in opens {
        r.ui.act(&mut r.e, &mut r.t, Action::Anim(a));
        let words: Vec<String> = r
            .frame()
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, .. } => Some(text.to_string()),
                _ => None,
            })
            .collect();
        assert!(words.iter().any(|w| w == title), "{title} drawn");
        r.click(Hit::Act(Action::DialogCancel));
        assert!(r.ui.dialog.is_none(), "{title} closed");
    }
    // the exports' settings: each kind's own title (measured)
    for (kind, title) in [
        (FileKind::Gif, "Animated GIF export settings"),
        (FileKind::Apng, "Animated sticker (APNG) export settings"),
        (FileKind::WebpAnim, "Animated WebP Export Settings"),
        (FileKind::Avi, "Movie export settings"),
    ] {
        r.ui.export_chosen(&r.e, "a", "C:/x/a", kind);
        let shown = r.frame().shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == title));
        assert!(shown, "{title} drawn");
        r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    }
    r.ui.act(&mut r.e, &mut r.t, Action::Anim(AnimAction::ExportSequence));
    r.frame();
    assert!(matches!(r.ui.dialog.as_ref(), Some(Dialog::Anim(d)) if d.title() == "Image sequence export settings"));
}

#[test]
fn an_animation_is_made_into_a_file_with_the_session_free() {
    // (`Session::make` looks whether it is)
    let s = crate::Session::with_canvas(32, 32, 72);
    s.with_ui(|ui, e, _| {
        let x = crate::animexport::AnimExport::first(crate::animexport::AnimFormat::Gif, e.document());
        ui.anim_export = Some(x);
    });
    assert!(s.file_bytes(FileKind::Gif).unwrap().starts_with(b"GIF89a"));
}
