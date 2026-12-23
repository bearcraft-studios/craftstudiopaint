//! Story's page commands on a single illustration: live with no work, they ask for the story
//! folder, then turn the open illustration into the first page of a work.

use super::*;
use crate::story::Side;
use crate::ui::story::{StoryAction, StoryDialog, TabKind};

fn act(r: &mut Rig, a: StoryAction) {
    r.ui.act(&mut r.e, &mut r.t, Action::Story(a));
}

fn live(r: &Rig, line: &str) -> bool {
    let menu = crate::ui::menus::story_items(&r.ui.story_menu());
    menu.iter().find(|i| i.label == line).is_some_and(|i| i.enabled)
}

fn written(reqs: &[UiRequest]) -> Vec<String> {
    reqs.iter()
        .filter_map(|q| match q {
            UiRequest::WriteInFolder { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// The command asked, the dialog OK'd and its folder chosen: the files asked for written.
fn made(r: &mut Rig, a: StoryAction) -> Vec<(String, Vec<u8>)> {
    act(r, a);
    assert!(
        matches!(&r.ui.dialog, Some(Dialog::Story(d)) if matches!(**d, StoryDialog::Create(_))),
        "{:?}",
        r.ui.dialog
    );
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(r.ui.take_requests().contains(&UiRequest::ChooseFolder));
    r.ui.folder_chosen(&mut r.e, "/w", "/w");
    super::story1::nothing_there(r);
    let reqs = r.ui.take_requests();
    let mut out = Vec::new();
    for name in written(&reqs) {
        let bytes = r.ui.folder_bytes(&r.e, &name).unwrap();
        r.ui.written_in_folder(&mut r.e, &name, true);
        out.push((name, bytes));
    }
    out
}

#[test]
fn with_one_illustration_the_page_commands_are_live_and_the_work_only_ones_stay_grey() {
    let r = Rig::new(LayoutKind::Desktop);
    for line in [
        "Open page(J)",
        "Open page with new tab(K)",
        "Next Page",
        "Add Page(N)",
        "Add Page (Advanced)...",
        "Import Page(s)...",
        "Duplicate Page",
        "Change page settings(B)...",
        "Change project settings...",
    ] {
        assert!(live(&r, line), "{line}");
    }
    for line in [
        "First Page",
        "Previous Page",
        "Last Page",
        "Specific Page...",
        "Delete Page",
        "Combine Pages...",
        "Sort page file names",
        "Page Manager(W)",
    ] {
        assert!(!live(&r, line), "{line}");
    }
}

#[test]
fn add_page_on_an_illustration_asks_for_the_folder_then_makes_a_work_of_it_and_a_blank_page() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let out = made(&mut r, StoryAction::Add);
    let id = r.ui.story.works.last().map(|w| w.id).expect("a work");
    let w = &r.ui.story.work(id).unwrap().work;
    // the illustration is page 1 (its own size), the new page after it, the page shown
    assert_eq!(w.count(), 2);
    assert_eq!(w.setup.pixels(false), (1600, 1200));
    assert!(matches!(&r.ui.story.shown, TabKind::Page { work, file } if *work == id && file == "page0001.clip"));
    let name = w.name.clone();
    let names: Vec<&str> = out.iter().map(|o| o.0.as_str()).collect();
    assert!(names.contains(&format!("{name}/page0001.clip").as_str()));
    assert!(names.contains(&format!("{name}/page0002.clip").as_str()));
    assert!(names.contains(&format!("{name}/{name}.cmc").as_str()));
    let first = out.iter().find(|o| o.0.ends_with("page0001.clip")).unwrap();
    let (doc, _, _) = crate::clip::read(&first.1).unwrap();
    assert_eq!((doc.width, doc.height), (1600, 1200));
    // a work now: the menu has its own lines, the single ones are done with
    assert!(!r.ui.story_menu().single && live(&r, "Delete Page") == r.ui.story_menu().page);
}

#[test]
fn open_page_on_an_illustration_makes_a_one_page_work_and_adds_none() {
    let mut r = Rig::new(LayoutKind::Desktop);
    made(&mut r, StoryAction::Next);
    let id = r.ui.story.works.last().map(|w| w.id).expect("a work");
    assert_eq!(r.ui.story.work(id).unwrap().work.count(), 1);
    assert!(matches!(r.ui.story.shown, TabKind::Page { .. }));
}

#[test]
fn change_project_settings_on_an_illustration_goes_on_to_the_projects_dialog() {
    let mut r = Rig::new(LayoutKind::Desktop);
    made(&mut r, StoryAction::ProjectSettings);
    assert!(
        matches!(&r.ui.dialog, Some(Dialog::Story(d)) if matches!(&**d, StoryDialog::New(n) if n.project.is_some()))
    );
}

#[test]
fn cancelling_the_story_folder_dialog_makes_no_work() {
    let mut r = Rig::new(LayoutKind::Desktop);
    act(&mut r, StoryAction::Duplicate);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Story(d)) if matches!(**d, StoryDialog::Create(_))));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    assert!(r.ui.dialog.is_none() && r.ui.story.works.is_empty());
    assert!(matches!(r.ui.story.shown, TabKind::Document));
}

#[test]
fn a_work_of_the_same_name_in_the_folder_has_the_new_one_numbered_on() {
    let mut r = Rig::new(LayoutKind::Desktop);
    act(&mut r, StoryAction::Next);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r.ui.take_requests();
    r.ui.folder_chosen(&mut r.e, "/w", "/w");
    // the first name is taken there, the second is free
    let asked: Vec<String> =
        r.ui.take_requests()
            .into_iter()
            .filter_map(|q| if let UiRequest::ReadInFolder { name, .. } = q { Some(name) } else { None })
            .collect();
    assert_eq!(asked.len(), 1);
    r.ui.read_in_folder(&mut r.e, &asked[0], Some(b"x".to_vec()));
    assert!(r.ui.story.works.is_empty());
    let again: Vec<String> =
        r.ui.take_requests()
            .into_iter()
            .filter_map(|q| if let UiRequest::ReadInFolder { name, .. } = q { Some(name) } else { None })
            .collect();
    assert_eq!(again.len(), 1);
    assert!(again[0].starts_with(&format!("{} 2/", asked[0].split('/').next().unwrap())), "{again:?}");
    r.ui.read_in_folder(&mut r.e, &again[0], None);
    let w = &r.ui.story.works.last().expect("a work").work;
    assert_eq!(format!("{} 2", asked[0].split('/').next().unwrap()), w.name);
}

/// New's comic page with the cover on, `pages` pages, the folder "/w".
fn covered_work(r: &mut Rig, pages: &str, right: bool) -> Vec<UiRequest> {
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.click(Hit::Act(Action::Story(StoryAction::Kind(2))));
    let Some(Dialog::Story(d)) = r.ui.dialog.as_mut() else { panic!("no comic page") };
    assert!(d.set_field(FieldId::DialogAmount, pages));
    act(r, StoryAction::CoverPage);
    if right {
        act(r, StoryAction::Bind(true));
    }
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r.ui.take_requests();
    r.ui.folder_chosen(&mut r.e, "/w", "/w");
    super::story1::nothing_there(r);
    r.ui.take_requests()
}

#[test]
fn new_with_the_cover_on_makes_a_work_with_four_cover_pages_an_even_count_and_no_start_page_choice() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.click(Hit::Act(Action::Story(StoryAction::Kind(2))));
    // (the start page is further down than the dialog shows at first)
    let start_offered = |r: &mut Rig| {
        r.ui.scroll.insert(ScrollId::StoryDialog, 100.0);
        let found = r.find(Hit::Act(Action::Story(StoryAction::StartRight(false)))).is_some();
        r.ui.scroll.insert(ScrollId::StoryDialog, 0.0);
        found
    };
    assert!(start_offered(&mut r));
    act(&mut r, StoryAction::CoverPage);
    // the start page isn't offered with a cover
    assert!(!start_offered(&mut r));
    assert!(r.find(Hit::Act(Action::Story(StoryAction::CoverPage))).is_some());
    let Some(Dialog::Story(d)) = r.ui.dialog.as_ref() else { panic!() };
    assert!(matches!(&**d, StoryDialog::New(n) if n.cover && n.pages == 8));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    for (pages, right, count, start) in [("7", false, 8, Side::Right), ("3", true, 4, Side::Left)] {
        let mut r = Rig::new(LayoutKind::Desktop);
        covered_work(&mut r, pages, right);
        let w = &r.ui.story.works.last().expect("a work").work;
        assert_eq!((w.cover, w.count(), w.start), (true, count, start), "{pages}");
        assert_eq!(w.kind_of(1), crate::story::PageKind::Cover);
    }
}

#[test]
fn the_batch_exports_cover_range_is_live_only_with_a_cover_and_writes_the_cover_pages() {
    let mut r = Rig::new(LayoutKind::Desktop);
    covered_work(&mut r, "8", false);
    r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
    let Some(Dialog::BatchExport(b)) = &r.ui.dialog else { panic!("no batch export") };
    assert!(b.cover);
    assert!(r.find(Hit::Act(Action::Story(StoryAction::BatchRange(1)))).is_some());
    act(&mut r, StoryAction::BatchRange(1));
    let id = r.ui.story.shown_work().unwrap();
    let Some(Dialog::BatchExport(b)) = &r.ui.dialog else { panic!() };
    let p = r.ui.batch_pages(b).expect("pages");
    assert_eq!((p.work, p.range), (id, crate::story::Range::Cover));
    // without a cover the range stays out of reach
    let mut r = Rig::new(LayoutKind::Desktop);
    super::story1::new_work(&mut r, "4", false);
    r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
    assert!(r.find(Hit::Act(Action::Story(StoryAction::BatchRange(1)))).is_none());
}

#[test]
fn project_settings_turn_the_cover_on_and_off_and_say_when_the_count_cannot_take_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    super::story1::new_work(&mut r, "4", false);
    let id = r.ui.story.shown_work().unwrap();
    act(&mut r, StoryAction::ProjectSettings);
    act(&mut r, StoryAction::CoverPage);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let w = &r.ui.story.work(id).unwrap().work;
    assert_eq!((w.cover, w.count()), (true, 8));
    act(&mut r, StoryAction::ProjectSettings);
    act(&mut r, StoryAction::CoverPage);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(!r.ui.story.work(id).unwrap().work.cover);
    // an odd count: told, nothing changed
    let mut r = Rig::new(LayoutKind::Desktop);
    super::story1::new_work(&mut r, "5", false);
    let id = r.ui.story.shown_work().unwrap();
    act(&mut r, StoryAction::ProjectSettings);
    act(&mut r, StoryAction::CoverPage);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let w = &r.ui.story.work(id).unwrap().work;
    assert_eq!((w.cover, w.count()), (false, 5));
}
