//! The Layer Comps palette in each layout, a comp applied to a work's pages, and a batch export of comps.

use super::super::batch::{COMP_LIST, COMP_NAMES_LIST, COMP_OTHERS_LIST};
use super::super::hits::FieldId;
use super::super::layer_comps::CompDo;
use super::super::layout::Palette as P;
use super::super::story::{COMP_LIST as APPLY_LIST, StoryAction, StoryDialog};
use super::story1::{act as story, finish, new_work, open, press, work_name, write_all, written};
use super::*;
use crate::layers::LayerAction;
use crate::pagefile::PageFile;
use craftstudiopaint_engine::document::LayerId;

fn comp(a: CompDo) -> Hit {
    Hit::Act(Action::Comps(a))
}

fn act(r: &mut Rig, a: Action) {
    r.ui.act(&mut r.e, &mut r.t, a);
}

fn typed(r: &mut Rig, text: &str) {
    assert!(matches!(r.ui.field, Some((FieldId::CompName, _))), "{:?}", r.ui.field);
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

fn names(r: &Rig) -> Vec<&str> {
    r.e.comps().list.iter().map(|c| c.name.as_str()).collect()
}

fn shown(r: &Rig) -> Vec<bool> {
    r.e.document().layers.iter().map(|l| l.visible).collect()
}

/// A second layer, and two comps made with the palette: "Day" with both layers shown, "Night" without it.
fn two(r: &mut Rig) -> LayerId {
    act(r, Action::Layer(LayerAction::NewLayer));
    act(r, Action::Comps(CompDo::Add));
    typed(r, "Day");
    let top = r.e.layer();
    assert!(r.e.set_layer_visible(top, false));
    act(r, Action::Comps(CompDo::Add));
    typed(r, "Night");
    top
}

#[test]
fn the_palette_makes_applies_and_leaves_comps_by_its_buttons_and_eyes() {
    let mut r = Rig::new(LayoutKind::Desktop);
    act(&mut r, Action::TogglePalette(P::LayerComps));
    assert!(r.ui.work.shows(P::LayerComps));
    assert!(r.find(comp(CompDo::Save)).is_none() && r.find(comp(CompDo::Next)).is_none(), "no comps yet");
    act(&mut r, Action::Layer(LayerAction::NewLayer));
    r.click(comp(CompDo::Add));
    // named at once, its name whole chosen
    assert_eq!(r.ui.field, Some((FieldId::CompName, "Layer Comp 1".into())));
    typed(&mut r, " Day ");
    let top = r.e.layer();
    r.e.set_layer_visible(top, false);
    r.click(comp(CompDo::Add));
    typed(&mut r, "Night");
    assert_eq!((names(&r), shown(&r)), (vec!["Day", "Night"], vec![true, false]));
    // the eyes, then the first row's: back to what was there before
    r.click(Hit::CompEye(0));
    assert_eq!(shown(&r), [true, true]);
    r.click(comp(CompDo::Last));
    assert_eq!((shown(&r), r.e.comp_shown()), (vec![true, false], None));
    // the next from the first, and the previous
    r.click(comp(CompDo::Next));
    r.click(comp(CompDo::Next));
    assert_eq!(shown(&r), [true, false]);
    assert!(r.find(comp(CompDo::Next)).is_none(), "the last");
    r.click(comp(CompDo::Previous));
    assert_eq!(shown(&r), [true, true]);
    // each one step
    assert!(r.e.undo());
    assert_eq!(shown(&r), [true, false]);
}

#[test]
fn rows_are_chosen_ticked_named_and_dragged() {
    let mut r = Rig::new(LayoutKind::Desktop);
    act(&mut r, Action::TogglePalette(P::LayerComps));
    two(&mut r);
    act(&mut r, Action::Comps(CompDo::Add));
    typed(&mut r, "Dusk");
    // a tick beside the one chosen: both deleted, asked first
    r.click(Hit::CompTick(0));
    assert!(r.find(comp(CompDo::Save)).is_none(), "one at a time");
    r.click(comp(CompDo::Delete));
    assert!(matches!(&r.ui.dialog, Some(Dialog::CompAsk { save: false, words }) if words.contains('2')));
    act(&mut r, Action::DialogCancel);
    assert_eq!(names(&r).len(), 3);
    r.click(comp(CompDo::Delete));
    act(&mut r, Action::DialogOk);
    assert_eq!(names(&r), ["Night"]);
    assert!(r.e.undo());
    // the last dragged to the top, one step
    let (from, to) = (r.find(Hit::CompRow(2)).unwrap(), r.rect(Hit::CompRow(0)));
    r.drag(from, (from.0, to.y + 2.0));
    assert_eq!(names(&r), ["Dusk", "Day", "Night"]);
    assert!(r.e.undo());
    assert_eq!(names(&r), ["Day", "Night", "Dusk"]);
    // a second press soon after names it
    r.clock += 2.0;
    r.click(Hit::CompRow(1));
    r.click(Hit::CompRow(1));
    typed(&mut r, "Evening");
    assert_eq!(names(&r), ["Day", "Evening", "Dusk"]);
    // saved over with what shows now, asked first
    r.clock += 2.0;
    r.click(Hit::CompRow(0));
    r.click(comp(CompDo::Save));
    act(&mut r, Action::DialogOk);
    let id = r.e.comps().list[0].id;
    assert_eq!((r.e.comp_shown(), shown(&r)), (Some(id), vec![true, false]));
}

#[test]
fn a_layer_made_later_shows_in_the_comps_only_with_the_switch_on() {
    for on in [false, true] {
        let mut r = Rig::new(LayoutKind::Desktop);
        act(&mut r, Action::TogglePalette(P::LayerComps));
        two(&mut r);
        if r.e.comps_show_added() != on {
            r.click(comp(CompDo::ShowAdded));
        }
        assert_eq!(r.e.comps_show_added(), on);
        act(&mut r, Action::Layer(LayerAction::NewLayer));
        r.click(Hit::CompEye(0));
        assert_eq!(shown(&r).iter().filter(|v| **v).count(), if on { 3 } else { 2 });
    }
}

#[test]
fn a_comp_whose_layers_are_all_gone_is_greyed() {
    let mut r = Rig::new(LayoutKind::Desktop);
    act(&mut r, Action::TogglePalette(P::LayerComps));
    two(&mut r);
    let ink = |r: &mut Rig| {
        let shapes = r.frame().shapes;
        let of = |x: &Shape| match x {
            Shape::Text { text, colour, .. } if text == "Day" => Some(*colour),
            _ => None,
        };
        shapes.iter().find_map(of).expect("its name")
    };
    let live = ink(&mut r);
    let old: Vec<LayerId> = r.e.document().layers.iter().map(|l| l.id).collect();
    act(&mut r, Action::Layer(LayerAction::NewLayer));
    for id in old {
        assert_eq!(ink(&mut r), live);
        r.e.select_layer(id);
        act(&mut r, Action::Layer(LayerAction::Delete));
    }
    assert_ne!(ink(&mut r), live);
}

#[test]
fn the_tablet_has_a_grip_to_drag_by_and_the_phone_a_button_for_the_palette() {
    let mut r = Rig::tablet(1366.0, 1024.0);
    act(&mut r, Action::TogglePalette(P::LayerComps));
    two(&mut r);
    let (from, to) = (r.find(Hit::CompGrip(1)).expect("a grip"), r.rect(Hit::CompRow(0)));
    r.drag(from, (from.0, to.y + 1.0));
    assert_eq!(names(&r), ["Night", "Day"]);

    let mut r = Rig {
        e: Editor::new(Document::new(1080, 2340, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    r.ui.set_window(&mut r.e, 1080.0, 2156.0, 2.056, [0.0; 4]);
    act(&mut r, Action::Layout(LayoutKind::Mobile));
    let shows = |r: &mut Rig, hit: Hit| {
        r.frame();
        r.ui.hit_pixels(hit)
    };
    for p in [P::LayerComps, P::LayerSearch] {
        act(&mut r, Action::TogglePalette(p));
        assert!(r.ui.palette_shows(p), "{p:?}");
    }
    assert!(!r.ui.palette_shows(P::LayerComps), "one at a time");
    assert!(shows(&mut r, Hit::Field(FieldId::LayerSearch)).is_some());
    act(&mut r, Action::TogglePalette(P::LayerComps));
    let [x, y, w, h] = shows(&mut r, comp(CompDo::Add)).expect("the palette's button");
    let phone = shows(&mut r, Hit::CompEye(0));
    assert!(phone.is_none());
    r.click_at(x + w / 2.0, y + h / 2.0);
    assert_eq!(names(&r), ["Layer Comp 1"]);
    assert!(shows(&mut r, Hit::CompEye(0)).is_some());
    act(&mut r, Action::HidePalette(P::LayerComps));
    assert!(!r.ui.palette_shows(P::LayerComps));
}

/// A page with two layers and the comps "Day" (both shown) and `other` (the upper one hidden), the latter
/// applied, as its file.
fn page(other: &str) -> PageFile {
    let mut d = Document::new(524, 717, 350);
    let top = d.add_layer();
    let l = d.layer_mut(top).unwrap();
    for (x, y) in (0..64).flat_map(|x| (0..64).map(move |y| (200 + x, 300 + y))) {
        l.pixels.set_pixel(x, y, [255, 0, 0, 255]);
    }
    d.add_comp(1, "Day".into());
    d.layer_mut(top).unwrap().visible = false;
    d.add_comp(2, other.into());
    PageFile::new(crate::clip::write(&d, top))
}

/// A work of three pages, all written: the first two with comps, the third without.
fn work(r: &mut Rig) -> u64 {
    let reqs = new_work(r, "3", false);
    write_all(r, &reqs);
    let id = r.ui.story.shown_work().unwrap();
    for (i, other) in ["Night", "Dusk"].into_iter().enumerate() {
        r.ui.story.work_mut(id).unwrap().work.set_page(i, page(other));
    }
    r.ui.write_work(id, &[]);
    let reqs = r.ui.take_requests();
    write_all(r, &reqs);
    id
}

fn upper(bytes: &[u8]) -> bool {
    crate::clip::read(bytes).unwrap().0.layers[1].visible
}

fn apply_dialog(r: &mut Rig) -> &mut StoryDialog {
    match r.ui.dialog.as_mut() {
        Some(Dialog::Story(d)) => d.as_mut(),
        d => panic!("{d:?}"),
    }
}

#[test]
fn a_comp_is_applied_to_every_page_that_has_it_the_open_one_in_its_tab() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "2", false);
    write_all(&mut r, &reqs);
    assert!(!build::command_enabled(&r.ui, &r.e, Action::Story(StoryAction::ApplyComps)), "no page has one");
    let mut r = Rig::new(LayoutKind::Desktop);
    let id = work(&mut r);
    assert!(build::command_enabled(&r.ui, &r.e, Action::Story(StoryAction::ApplyComps)));
    open(&mut r, 1);
    r.ui.take_requests();
    assert_eq!(shown(&r), [true, false]);
    story(&mut r, StoryAction::ApplyComps);
    let StoryDialog::ApplyComps(a) = apply_dialog(&mut r) else { panic!() };
    assert_eq!((a.names.join(","), a.selected, a.can_select), ("Day,Night,Dusk".into(), false, true));
    r.click(Hit::Choice(ChoiceId::AdjustList(APPLY_LIST)));
    assert!(r.ui.popup.is_some());
    r.ui.popup = None;
    act(&mut r, Action::DialogOk);
    // the open page in its tab, to be saved or undone; the closed one's file written; the third left alone
    assert_eq!(shown(&r), [true, true]);
    let reqs = r.ui.take_requests();
    let name = work_name(&r);
    assert!(written(&reqs).contains(&format!("{name}/page0001.clip")));
    assert!(!written(&reqs).iter().any(|f| f.contains("page0002") || f.contains("page0003")), "{reqs:?}");
    let out = write_all(&mut r, &reqs);
    assert!(upper(&out[0].1));
    assert!(r.ui.dialog.is_none());
    let page = &r.ui.story.work(id).unwrap().work.pages[0];
    assert!(!page.unwritten && upper(&page.bytes.bytes().unwrap()));
    assert!(r.e.undo());
    assert_eq!(shown(&r), [true, false]);
}

#[test]
fn a_comp_is_applied_to_the_chosen_pages_alone_when_asked() {
    let mut r = Rig::new(LayoutKind::Desktop);
    work(&mut r);
    let name = work_name(&r);
    press(&mut r, 2);
    story(&mut r, StoryAction::ApplyComps);
    let StoryDialog::ApplyComps(a) = apply_dialog(&mut r) else { panic!() };
    assert!(!a.can_select, "the page chosen has none");
    assert!(r.find(Hit::Act(Action::Story(StoryAction::ApplySelected(true)))).is_none());
    act(&mut r, Action::DialogCancel);
    press(&mut r, 1);
    story(&mut r, StoryAction::ApplyComps);
    r.click(Hit::Act(Action::Story(StoryAction::ApplySelected(true))));
    act(&mut r, Action::DialogOk);
    let reqs = r.ui.take_requests();
    let pages: Vec<String> = written(&reqs).into_iter().filter(|f| f.ends_with(".clip")).collect();
    assert_eq!(pages, [format!("{name}/page0002.clip")]);
}

#[test]
fn a_page_a_comp_cant_be_applied_to_stays_as_it_is_and_is_told() {
    let bytes = vec![1, 2, 3];
    let f = PageFile::other(bytes.clone()).with_comp("Day");
    assert!(f.left().is_none(), "not tried yet");
    assert_eq!(*f.bytes().unwrap(), bytes);
    assert!(f.left().is_some());
    // one without that comp is as it was, with nothing to tell
    let f = page("Night").with_comp("No such comp");
    assert!(!upper(&f.bytes().unwrap()) && f.left().is_none());
    let f = page("Night").with_comp("Day");
    assert!(f.document().unwrap().0.layers[1].visible, "before its file is made too");
    assert!(upper(&f.bytes().unwrap()) && f.left().is_none());
    // one whose picture is damaged in the memory
    let f = page("Night").with_comp("Day");
    crate::tests::LOST.set(1);
    let bytes_then = f.bytes();
    crate::tests::LOST.set(0);
    assert!(!upper(&bytes_then.unwrap()));
    assert_eq!(f.left(), Some(crate::DAMAGED_TEXT));

    let mut r = Rig::new(LayoutKind::Desktop);
    let id = work(&mut r);
    r.ui.story.work_mut(id).unwrap().work.set_page(0, PageFile::other(bytes).with_comp("Day"));
    r.ui.write_work(id, &[]);
    let reqs = r.ui.take_requests();
    write_all(&mut r, &reqs);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m.contains("page0001.clip")), "{:?}", r.ui.dialog);
}

fn choose(r: &mut Rig, list: u8, i: usize) {
    r.find(Hit::Choice(ChoiceId::AdjustList(list))).expect("live");
    r.ui.dialog.as_mut().unwrap().choose(ChoiceId::AdjustList(list), i);
}

/// The batch's OK, its folder and settings: the files asked for, written.
fn exported(r: &mut Rig) -> Vec<(String, Vec<u8>)> {
    act(r, Action::DialogOk);
    if r.ui.take_requests().contains(&UiRequest::ChooseFolder) {
        r.ui.folder_chosen(&mut r.e, "/out", "/out");
    }
    finish(r);
    let reqs = r.ui.take_requests();
    let out = write_all(r, &reqs);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m == "The batch export is complete."));
    r.ui.dialog = None;
    out
}

#[test]
fn a_batch_of_a_work_writes_each_comp_into_a_folder_of_its_name() {
    let mut r = Rig::new(LayoutKind::Desktop);
    work(&mut r);
    let name = work_name(&r);
    let tick = Hit::Act(Action::Story(StoryAction::BatchComps));
    act(&mut r, Action::BatchExport);
    assert!(r.find(Hit::Choice(ChoiceId::AdjustList(COMP_LIST))).is_none(), "greyed until ticked");
    r.click(tick);
    let out = exported(&mut r);
    let files: Vec<&str> = out.iter().map(|f| f.0.as_str()).collect();
    let of = |comp: &str, n: u32| format!("{comp}/{name}_{n:03}.png");
    assert_eq!(files, [of("Day", 1), of("Day", 2), of("Night", 1), of("Dusk", 2)]);
    assert_ne!(out[0].1, out[2].1, "the same page in two comps");
    // the pages without it as they stand, one comp, its name first in the files' names
    act(&mut r, Action::BatchExport);
    r.click(tick);
    choose(&mut r, COMP_LIST, 2);
    choose(&mut r, COMP_OTHERS_LIST, 1);
    assert!(r.find(Hit::Choice(ChoiceId::AdjustList(COMP_NAMES_LIST))).is_none(), "greyed without the name");
    r.click(Hit::Act(Action::Story(StoryAction::BatchCompNames)));
    choose(&mut r, COMP_NAMES_LIST, 1);
    let out = exported(&mut r);
    let files: Vec<String> = out.into_iter().map(|f| f.0).collect();
    let want: Vec<String> = (1..=3).map(|n| format!("Night/{name}_Night_{n:03}.png")).collect();
    assert_eq!(files, want);
    // one PDF a comp
    act(&mut r, Action::ExportPdf);
    r.click(tick);
    let out = exported(&mut r);
    let files: Vec<&str> = out.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(files, ["Day", "Night", "Dusk"].map(|c| format!("{c}/{name}.pdf")));
    assert!(out.iter().all(|f| f.1.starts_with(b"%PDF")));
}

#[test]
fn a_batch_of_a_single_picture_writes_its_comps_too() {
    let mut r = Rig::new(LayoutKind::Desktop);
    act(&mut r, Action::BatchExport);
    assert!(r.find(Hit::Act(Action::Story(StoryAction::BatchComps))).is_none(), "it has none");
    act(&mut r, Action::DialogCancel);
    let top = two(&mut r);
    r.e.select_layer(top);
    r.e.set_layer_visible(top, true);
    r.e.fill_layer(Rgba::BLACK);
    let (now, steps) = (shown(&r), r.e.history_done());
    // names a file system won't have, and two alike but for their letters' size
    let ids: Vec<u128> = r.e.comps().list.iter().map(|c| c.id).collect();
    r.e.rename_comp(ids[0], "a/b");
    r.e.rename_comp(ids[1], "A_B");
    act(&mut r, Action::BatchExport);
    let Some(Dialog::BatchExport(b)) = r.ui.dialog.as_mut() else { panic!() };
    b.prefix = "Study".into();
    r.click(Hit::Act(Action::Story(StoryAction::BatchComps)));
    let out = exported(&mut r);
    let files: Vec<&str> = out.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(files, ["a_b/Study_001.png", "A_B 2/Study_001.png"]);
    assert_ne!(out[0].1, out[1].1);
    assert_eq!((shown(&r), r.e.history_done()), (now, steps + 2), "the picture itself stays as it was");
}
