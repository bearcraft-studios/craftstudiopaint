//! A work's page numbers in the interface: set on New's comic page and in Change project settings,
//! written with the work, shown over an open page and on the page manager, and in what is exported.

use super::story1::{act, new_work, open, write_all, written};
use super::*;
use crate::story::{self, folio::Length};
use crate::ui::folio as rows;
use crate::ui::story::{StoryAction, StoryDialog, TabKind};

fn shown_folio(r: &Rig) -> story::Folio {
    let Some(Dialog::Story(d)) = &r.ui.dialog else { panic!("{:?}", r.ui.dialog) };
    let StoryDialog::New(n) = &**d else { panic!() };
    n.folio.clone()
}

/// The pictures of page numbers a frame shows: their places and names.
fn numbers(r: &mut Rig) -> Vec<([f32; 4], u64, u64)> {
    r.frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Image { x, y, w, h, id, version } if (1 << 45..1 << 47).contains(id) => {
                Some(([*x, *y, *w, *h], *id, *version))
            }
            _ => None,
        })
        .collect()
}

/// A work of `pages` pages whose folios are turned on in Change project settings; the files the
/// OK asked to write.
fn numbered(r: &mut Rig, pages: &str) -> Vec<(String, Vec<u8>)> {
    let reqs = new_work(r, pages, false);
    write_all(r, &reqs);
    act(r, StoryAction::ProjectSettings);
    act(r, StoryAction::FolioTick(rows::T_SHOWN));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let reqs = r.ui.take_requests();
    write_all(r, &reqs)
}

#[test]
fn the_folios_rows_are_live_once_ticked_and_go_into_the_works_file() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "2", false);
    write_all(&mut r, &reqs);
    act(&mut r, StoryAction::ProjectSettings);
    let live = |r: &mut Rig, k: u8| r.find(Hit::Field(FieldId::Adjust(k))).is_some();
    let list = |r: &mut Rig, k: u8| r.find(Hit::Choice(ChoiceId::AdjustList(k))).is_some();
    // (measured: the start number and the colour live, the rest greyed until ticked)
    assert!(live(&mut r, rows::START) && list(&mut r, rows::COLOUR_LIST));
    for k in [rows::EDGE, rows::BEFORE, rows::AFTER, rows::GAP_DOWN, rows::GAP_ACROSS, rows::SIZE, rows::NUMBER_START] {
        assert!(!live(&mut r, k), "box {k}");
    }
    for k in [rows::PLACE_LIST, rows::FONT_LIST, rows::NUMBER_PLACE_LIST] {
        assert!(!list(&mut r, k), "list {k}");
    }
    for t in [rows::T_SHOWN, rows::T_EDGE, rows::T_BLIND, rows::T_NUMBER] {
        r.click(Hit::Act(Action::Story(StoryAction::FolioTick(t))));
    }
    for (k, text) in [
        (rows::START, "5"),
        (rows::EDGE, "0.5"),
        (rows::BEFORE, "p. "),
        (rows::AFTER, "/9"),
        (rows::GAP_DOWN, "3"),
        (rows::GAP_ACROSS, "1.25"),
        (rows::SIZE, "12"),
        (rows::NUMBER_START, "2"),
    ] {
        assert!(live(&mut r, k), "box {k}");
        r.ui.dialog.as_mut().unwrap().set_field(FieldId::Adjust(k), text);
    }
    for (k, i) in [(rows::PLACE_LIST, 5), (rows::COLOUR_LIST, 1), (rows::NUMBER_PLACE_LIST, 0)] {
        assert!(list(&mut r, k), "list {k}");
        r.ui.dialog.as_mut().unwrap().choose(ChoiceId::AdjustList(k), i);
    }
    let set = shown_folio(&r);
    let want = story::Folio {
        start: 5,
        white: true,
        edged: true,
        edge: Length::of_mm(0.5),
        shown: true,
        place: 6,
        before: "p. ".into(),
        after: "/9".into(),
        gap: (Length::of_mm(3.0), Length::of_mm(1.25)),
        size: 12.0,
        blind: true,
        number: true,
        number_start: 2,
        number_place: 1,
        ..story::Folio::default()
    };
    assert_eq!(set, want);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let reqs = r.ui.take_requests();
    let files = written(&reqs);
    // the management file alone: no page's file changes with it
    assert!(files.len() == 1 && files[0].ends_with(".cmc"), "{files:?}");
    let out = write_all(&mut r, &reqs);
    assert_eq!(story::read_cmc(&out[0].1).unwrap().folio, want);
    // opened again it stands as set; Cancel changes nothing
    act(&mut r, StoryAction::ProjectSettings);
    assert_eq!(shown_folio(&r), want);
    act(&mut r, StoryAction::FolioTick(rows::T_SHOWN));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    assert!(r.ui.story.works[0].work.folio.shown);
}

#[test]
fn the_words_round_the_number_are_typed_with_letters_and_the_rest_with_numbers() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "1", false);
    write_all(&mut r, &reqs);
    act(&mut r, StoryAction::ProjectSettings);
    act(&mut r, StoryAction::FolioTick(rows::T_SHOWN));
    for (k, numeric) in [(rows::BEFORE, false), (rows::AFTER, false), (rows::START, true), (rows::SIZE, true)] {
        r.click(Hit::Field(FieldId::Adjust(k)));
        assert_eq!(r.frame().field.map(|f| f.numeric), Some(numeric), "box {k}");
    }
}

#[test]
fn the_numbers_show_on_the_managers_pages_and_over_an_open_page_as_the_view_turns() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "3", false);
    write_all(&mut r, &reqs);
    assert!(numbers(&mut r).is_empty());
    let mut r = Rig::new(LayoutKind::Desktop);
    numbered(&mut r, "3");
    let on_pages = numbers(&mut r);
    assert_eq!(on_pages.len(), 3);
    for (i, (at, id, version)) in on_pages.iter().enumerate() {
        let page = r.rect(Hit::Page(i as u16));
        assert!(at[0] >= page.x - 1.0 && at[0] + at[2] <= page.right() + 1.0, "{at:?} on {page:?}");
        let img = r.ui.images.get(*id, &r.e).expect("made");
        assert_eq!(img.version, *version);
        assert!(img.rgba.chunks(4).any(|p| p[3] > 40), "page {i} has ink");
    }
    open(&mut r, 1);
    assert!(matches!(r.ui.story.shown, TabKind::Page { .. }));
    let over = |r: &mut Rig| -> ([f32; 4], u64) {
        let n = numbers(r);
        let (at, id, v) = *n.iter().find(|n| n.1 < 1 << 46).expect("over the canvas");
        let img = r.ui.images.get(id, &r.e).expect("made");
        assert!(img.rgba.chunks(4).any(|p| p[3] > 200 && p[0] < 60), "black digits");
        (at, v)
    };
    let (before, first) = over(&mut r);
    // the digits are where the marks say: the picture round the middle of the mark
    let place = |r: &Rig| {
        let (w, h) = r.e.canvas_size();
        let m = &r.ui.story.works[0].work.marks(1, w, h, r.e.document().dpi)[0];
        let b = m.text.bounds(r.e.document().dpi);
        let p = r.e.to_screen().apply(Vec2::new((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0));
        (p.x / r.ui.density, p.y / r.ui.density)
    };
    let inside =
        |b: [f32; 4], p: (f32, f32)| (b[0] + b[2] / 2.0 - p.0).abs() < 2.0 && (b[1] + b[3] / 2.0 - p.1).abs() < 2.0;
    assert!(inside(before, place(&r)), "{before:?} {:?}", place(&r));
    r.e.rotate_by(45.0);
    let (after, second) = over(&mut r);
    assert!(inside(after, place(&r)), "{after:?} {:?}", place(&r));
    assert_ne!(first, second);
}

#[test]
fn an_exported_page_carries_its_folio_unless_its_tick_is_off() {
    let mut r = Rig::new(LayoutKind::Desktop);
    numbered(&mut r, "2");
    let mut inks = Vec::new();
    for on in [true, false] {
        r.ui.dialog = None;
        r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
        r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
        if on {
            r.ui.folder_chosen(&mut r.e, "/out", "/out");
        }
        let tick = Hit::Toggle(ToggleId::Export(dialog::EXPORT_FOLIO));
        if !on {
            r.click(tick);
        }
        for _ in 0..4 {
            if matches!(r.ui.dialog, Some(Dialog::ExportSettings(_) | Dialog::ExportPreview(_))) {
                r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
            }
        }
        let reqs = r.ui.take_requests();
        let out = write_all(&mut r, &reqs);
        assert_eq!(out.len(), 2);
        let mut d = png::Decoder::new(std::io::Cursor::new(out[1].1.clone())).read_info().unwrap();
        let mut px = vec![0; d.output_buffer_size().unwrap()];
        let info = d.next_frame(&mut px).unwrap();
        let step = px.len() / (info.width * info.height) as usize;
        inks.push(px.chunks(step).filter(|p| p[0] < 100).count());
    }
    assert!(inks[0] > 20, "{inks:?}");
    assert_eq!(inks[1], 0);
}

#[test]
fn story_information_in_the_view_menu_hides_the_pages_own_number_only() {
    let mut r = Rig::new(LayoutKind::Desktop);
    numbered(&mut r, "2");
    act(&mut r, StoryAction::ProjectSettings);
    act(&mut r, StoryAction::FolioTick(rows::T_NUMBER));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let reqs = r.ui.take_requests();
    write_all(&mut r, &reqs);
    assert_eq!(r.ui.story_menu().information, None, "no page open");
    assert_eq!(numbers(&mut r).len(), 4);
    open(&mut r, 0);
    assert_eq!(r.ui.story_menu().information, Some(true));
    act(&mut r, StoryAction::Information);
    assert_eq!(r.ui.story_menu().information, Some(false));
    let on_canvas = numbers(&mut r).iter().filter(|n| n.1 < 1 << 46).count();
    assert_eq!(on_canvas, 1);
}

#[test]
fn the_settings_foot_row_stays_on_the_dialog_under_the_lower_rows() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "2", false);
    write_all(&mut r, &reqs);
    act(&mut r, StoryAction::ProjectSettings);
    let shapes = r.frame().shapes;
    let y = |words: &str| {
        shapes.iter().rev().find_map(|s| match s {
            Shape::Text { y, h, text, .. } if text == words => Some(y + h / 2.0),
            _ => None,
        })
    };
    let (name, off) = (y("Record timelapse:").unwrap(), y("Off").unwrap());
    assert!((name - off).abs() < 3.0, "the row's name at {name}, its box at {off}");
}
