//! Story's page commands on a single illustration: live with no work, they ask for the story
//! folder, then turn the open illustration into the first page of a work.

use super::*;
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
