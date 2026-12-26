//! File › Timelapse: recording turned on and off (asked before a recording goes), New's and Canvas
//! Properties' list, the export's choices, the video's progress and its Cancel, Simple Mode.

use super::super::lapse::{self, LapseExport};
use super::*;
use crate::Session;
use crate::timelapse::LapseMode;

fn act(r: &mut Rig, a: Action) {
    r.ui.act(&mut r.e, &mut r.t, a);
}

/// What the window does after something changed: the picture worked out, a frame taken of it.
fn looked(r: &mut Rig) {
    r.e.flush();
    r.e.mind_lapse();
    r.e.lapse().settle();
    r.frame();
}

fn stroke(r: &mut Rig, k: f32) {
    // (across the middle: a narrow window leaves much of the canvas's space beside the page)
    let c = r.ui.canvas_rect();
    let (x, y) = (c.x + c.w / 2.0, c.y + c.h / 2.0 + k * 30.0);
    r.drag((x - 80.0, y - 30.0), (x + 80.0, y));
    looked(r);
}

/// The Timelapse menu's two lines: whether each is lit and ticked.
fn lines(r: &Rig) -> [(bool, bool); 2] {
    let file = build::menu_items(&r.ui, &r.e, 0);
    let sub = &file.iter().find(|it| it.label == "Timelapse").expect("Timelapse").sub;
    let of = |label: &str| sub.iter().find(|it| it.label == label).map(|it| (it.enabled, it.checked)).expect(label);
    [of("Record timelapse"), of("Export timelapse")]
}

/// The command bar's two buttons: whether Record timelapse is lit, and Export timelapse can be pressed.
fn buttons(r: &Rig) -> (bool, bool) {
    let lit = build::button_lit(&r.ui, &r.e, &r.t, Action::LapseRecord);
    (lit, build::command_enabled(&r.ui, &r.e, Action::LapseExport))
}

#[test]
fn the_menu_records_and_asks_before_a_recording_goes() {
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1280.0, 800.0)] {
        assert_eq!(lines(&r), [(true, false), (false, false)], "off, nothing to export");
        assert_eq!(buttons(&r), (false, false));
        // nothing recorded yet: the export says so (Simple Mode's menu has it always)
        act(&mut r, Action::LapseExport);
        assert!(matches!(r.ui.dialog, Some(Dialog::Message(_))));
        act(&mut r, Action::DialogOk);
        act(&mut r, Action::LapseRecord);
        assert!(r.ui.dialog.is_none() && r.e.lapse().mode() == LapseMode::Quality);
        assert!(r.ui.unsaved(&r.e), "it is kept with the file");
        looked(&mut r);
        stroke(&mut r, 0.0);
        stroke(&mut r, 1.0);
        assert_eq!(r.e.lapse().frames(), 3);
        assert_eq!(lines(&r), [(true, true), (true, false)]);
        assert_eq!(buttons(&r), (true, true));
        // off: asked; Cancel keeps it, the other button lets it go
        act(&mut r, Action::LapseRecord);
        assert_eq!(r.ui.dialog, Some(Dialog::LapseOff(3)));
        for (words, action, _) in lapse::OFF_BUTTONS {
            let (b, w) = (r.rect(Hit::Act(action)), build::text_width(words, dialog::TABLET_TEXT));
            assert!(w + 4.0 < b.w, "{words}: {w} wide in a button of {}", b.w);
        }
        r.click(Hit::Act(Action::DialogCancel));
        assert_eq!((r.e.lapse().mode(), r.e.lapse().frames()), (LapseMode::Quality, 3));
        act(&mut r, Action::LapseRecord);
        r.click(Hit::Act(Action::DialogOk));
        assert!(r.ui.dialog.is_none());
        assert_eq!((r.e.lapse().mode(), r.e.lapse().frames()), (LapseMode::Off, 0));
        r.frame();
        assert_eq!(lines(&r), [(true, false), (false, false)]);
        // on and off again with nothing recorded: no question
        act(&mut r, Action::LapseRecord);
        act(&mut r, Action::LapseRecord);
        assert!(r.ui.dialog.is_none() && !r.e.lapse().recording());
    }
}

#[test]
fn news_list_starts_the_recording_and_canvas_properties_changes_it() {
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(640.0, 984.8)] {
        act(&mut r, Action::New);
        r.click(Hit::Choice(ChoiceId::NewTimelapse));
        r.click(Hit::PopupItem(2));
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!(r.e.lapse().mode(), LapseMode::Size);
        assert!(!r.ui.unsaved(&r.e), "a new canvas");
        looked(&mut r);
        stroke(&mut r, 0.0);
        assert_eq!(r.e.lapse().frames(), 2, "the canvas as it began, and the stroke");
        // the next New starts with it
        act(&mut r, Action::New);
        assert!(matches!(&r.ui.dialog, Some(Dialog::NewCanvas(n)) if n.timelapse == 2));
        act(&mut r, Action::DialogCancel);
        // Canvas Properties shows it and changes it, the recording going on; Off asks
        let n = r.e.lapse().frames();
        act(&mut r, Action::CanvasProperties);
        assert!(matches!(&r.ui.dialog, Some(Dialog::NewCanvas(n)) if n.timelapse == 2));
        r.click(Hit::Choice(ChoiceId::NewTimelapse));
        r.click(Hit::PopupItem(1));
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!((r.e.lapse().mode(), r.e.lapse().frames()), (LapseMode::Quality, n));
        act(&mut r, Action::CanvasProperties);
        r.click(Hit::Choice(ChoiceId::NewTimelapse));
        r.click(Hit::PopupItem(0));
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!(r.ui.dialog, Some(Dialog::LapseOff(n)));
        assert_eq!(r.e.lapse().frames(), n, "not before the answer");
    }
}

#[test]
fn an_animations_new_form_starts_the_recording_too() {
    let mut r = Rig::new(LayoutKind::Desktop);
    act(&mut r, Action::New);
    act(&mut r, Action::Anim(super::super::animation::AnimAction::NewKind(5)));
    r.click(Hit::Choice(ChoiceId::NewTimelapse));
    r.click(Hit::PopupItem(1));
    act(&mut r, Action::DialogOk);
    assert!(r.e.document().animated());
    assert_eq!(r.e.lapse().mode(), LapseMode::Quality);
}

#[test]
fn each_open_canvas_has_its_own_recording() {
    let mut r = Rig::new(LayoutKind::Desktop);
    act(&mut r, Action::LapseRecord);
    looked(&mut r);
    stroke(&mut r, 0.0);
    r.ui.add_doc(&mut r.e, Document::new(300, 300, 72), "Other", false, None, FileKind::Project);
    looked(&mut r);
    assert!(!r.e.lapse().recording() && r.e.lapse().frames() == 0);
    assert_eq!(lines(&r), [(true, false), (false, false)]);
    r.ui.switch_doc(&mut r.e, 0);
    looked(&mut r);
    assert_eq!((r.e.lapse().mode(), r.e.lapse().frames()), (LapseMode::Quality, 2));
}

#[test]
fn the_exports_choices_are_the_ones_read_and_stay_for_the_next() {
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1280.0, 800.0)] {
        act(&mut r, Action::LapseRecord);
        looked(&mut r);
        stroke(&mut r, 0.0);
        act(&mut r, Action::LapseExport);
        for (list, want) in [
            (
                lapse::LENGTH_LIST,
                &["15 seconds", "30 seconds", "60 seconds", "120 seconds", "180 seconds", "300 seconds", "All"][..],
            ),
            (lapse::SIZE_LIST, &["1280 px", "1080 px", "720 px"]),
            (lapse::ASPECT_LIST, &["16:9", "4:3", "1:1", "4:5", "9:16", "Original"]),
        ] {
            let hit = Hit::Choice(ChoiceId::AdjustList(list));
            r.click(hit);
            assert_eq!(r.ui.popup.as_ref().map(|p| p.items.clone()).expect("a list"), want);
            r.click(Hit::PopupItem(1));
        }
        let Some(Dialog::LapseExport(x)) = r.ui.dialog.clone() else { panic!("{:?}", r.ui.dialog) };
        assert_eq!((x.choices.secs(), x.choices.side(), x.choices.aspect()), (Some(30), 1080, Some((4, 3))));
        assert_eq!(x.tells(), "1080 x 810 pixels, less than a second");
        r.ui.take_requests();
        r.click(Hit::Act(Action::DialogOk));
        let name = format!("{}.mp4", r.ui.name);
        assert_eq!(r.ui.take_requests(), [UiRequest::ExportTimelapse { name }]);
        act(&mut r, Action::LapseExport);
        assert!(matches!(&r.ui.dialog, Some(Dialog::LapseExport(y)) if y.choices == x.choices));
    }
    let long = LapseExport { choices: lapse::Choices { length: 6, size: 0, aspect: 0 }, frames: 3930, shape: (9, 9) };
    assert_eq!(long.tells(), "1280 x 720 pixels, 2 min 11 s");
}

/// A session with two strokes recorded.
fn recorded() -> std::sync::Arc<Session> {
    let s = Session::new();
    s.with_ui(|ui, e, t| {
        ui.act(e, t, Action::LapseRecord);
        for k in 0..3 {
            e.set_paper_colour(0x80_8080 + k);
            e.flush();
            e.mind_lapse();
            e.lapse().settle();
        }
    });
    s
}

fn dialog(s: &Session) -> Option<Dialog> {
    s.with_ui(|ui, _, _| ui.dialog.clone())
}

#[test]
fn the_video_being_made_shows_how_far_it_is_and_cancel_stops_it() {
    let s = recorded();
    let film = s.timelapse_begin().expect("three frames");
    assert_eq!(film.frames(), 3);
    assert_eq!(dialog(&s), Some(Dialog::LapseMaking(0)));
    assert!(s.with_ui(|ui, _, _| ui.lapse_wake()).is_some(), "looked at again on its own");
    assert!(film.next_bgrx().is_some());
    s.with_ui(|ui, _, _| ui.set_clock(1.0));
    assert_eq!(dialog(&s), Some(Dialog::LapseMaking(33)));
    // OK (Enter) doesn't end it, nor may a second begin
    s.with_ui(|ui, e, t| ui.act(e, t, Action::DialogOk));
    assert_eq!(dialog(&s), Some(Dialog::LapseMaking(33)));
    s.with_ui(|ui, e, t| ui.act(e, t, Action::DialogCancel));
    assert!(film.stopped() && film.next_bgrx().is_none());
    s.timelapse_ends("a.mp4".into(), Some("stopped".into()));
    assert_eq!(dialog(&s), None, "stopped: nothing said");
    assert!(s.with_ui(|ui, _, _| ui.lapse_wake()).is_none());
    // one that ends says where it went, one that fails why; the recording stays
    for (error, said) in [(None, "a.mp4 is saved."), (Some("full"), "The timelapse couldn't be saved: full")] {
        let film = s.timelapse_begin().expect("again");
        while film.next_yuv().is_some() {}
        s.timelapse_ends("a.mp4".into(), error.map(str::to_owned));
        assert_eq!(dialog(&s), Some(Dialog::Message(said.into())));
        s.with_ui(|ui, e, t| ui.act(e, t, Action::DialogOk));
    }
    assert_eq!(s.with_ui(|_, e, _| e.lapse().frames()), 3);
    assert!(Session::new().timelapse_begin().is_none(), "nothing recorded");
}

#[test]
fn simple_mode_records_a_new_canvas_by_itself_and_exports_from_its_menu() {
    let mut r = Rig::tablet(1080.0, 2156.0);
    r.ui.set_window(&mut r.e, 1080.0, 2156.0, 2.056, [0.0; 4]);
    r.ui.set_simple(&mut r.e, true);
    act(&mut r, Action::SimpleStart);
    let tiles = super::super::simple::start_tiles(r.ui.simple_start_tab, r.ui.window, None);
    let sized = tiles.iter().position(|t| matches!(t, super::super::simple::StartTile::Size { .. })).expect("a size");
    act(&mut r, Action::SimpleTile(sized as u8));
    assert_eq!(r.e.lapse().mode(), LapseMode::Size);
    for menu in [super::super::simple::menu(), super::super::simple::phone::menu()] {
        assert!(menu.iter().any(|(l, a, _)| *l == "Export timelapse" && *a == Some(Action::LapseExport)));
    }
}
