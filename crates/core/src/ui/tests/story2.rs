//! Saving without losing anything where a work or another program is in it: a page whose save would
//! lose something asks and offers the whole work as a new one, a new place never goes over a work that
//! is there, files another program changed are asked about, what couldn't be written stays to be
//! written, and a save belongs to the document it was made from.

use super::story1::{act, new_work, nothing_there, open, press, work_name, write_all, written};
use super::*;
use crate::clip::keep_tests::from_elsewhere;
use crate::story::{self, read_cmc};
use crate::ui::outside::FileCheck;
use crate::ui::story::{StoryAction, TabKind};

/// A work of `n` pages written, its first page a file from another app (with what this app doesn't
/// read in it), opened from "C:/w/<name>" in an app of its own; its files.
fn opened(n: usize) -> (Rig, String, Vec<(String, Vec<u8>)>) {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, &n.to_string(), false);
    let name = work_name(&r);
    let mut files: Vec<(String, Vec<u8>)> = write_all(&mut r, &reqs)
        .into_iter()
        .map(|(f, b)| (f.rsplit('/').next().unwrap_or_default().to_owned(), b))
        .collect();
    files[0].1 = from_elsewhere();
    let mut s = Rig::new(LayoutKind::Desktop);
    let cmc = files.iter().find(|f| f.0.ends_with(".cmc")).unwrap().1.clone();
    s.ui.file_time(Some(100));
    s.ui.open_work_file(&format!("{name}.cmc"), &format!("C:/w/{name}/{name}.cmc"), &cmc);
    for q in s.ui.take_requests() {
        if let UiRequest::ReadInFolder { name, .. } = q {
            s.ui.file_time(Some(100));
            let bytes = files.iter().find(|f| f.0 == name).unwrap().1.clone();
            s.ui.read_in_folder(&mut s.e, &name, Some(bytes));
        }
    }
    assert!(matches!(s.ui.story.shown, TabKind::Manager { .. }));
    (s, name, files)
}

fn work(r: &Rig) -> &story::Work {
    &r.ui.story.work(r.ui.story.shown_work().unwrap()).unwrap().work
}

fn save(r: &mut Rig) -> Vec<UiRequest> {
    r.ui.act(&mut r.e, &mut r.t, Action::Save);
    r.ui.take_requests()
}

/// The question shown, when it is a work's.
fn asked(r: &Rig) -> Option<String> {
    match &r.ui.dialog {
        Some(Dialog::WorkAsk { why, .. }) => Some(why.clone()),
        _ => None,
    }
}

/// The question about a file another program changed.
fn changed(r: &Rig) -> Option<String> {
    match &r.ui.dialog {
        Some(Dialog::ChangedOutside { why, .. }) => Some(why.clone()),
        _ => None,
    }
}

/// Paints on the page's layer of a kind this app doesn't read.
fn spoil(r: &mut Rig) {
    let id = r.e.document().all().iter().find(|l| l.name == "Painted").unwrap().id;
    assert!(r.e.select_layer(id));
    assert!(r.e.fill_layer(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x010203)));
}

#[test]
fn a_page_goes_back_with_all_its_file_holds_and_its_layers_changes() {
    let (mut r, _, files) = opened(2);
    open(&mut r, 0);
    r.e.add_layer();
    r.e.rename_layer("Ours");
    let reqs = save(&mut r);
    assert!(asked(&r).is_none());
    assert_eq!(written(&reqs), ["page0001.clip"], "in its own place, the list as it is");
    let out = write_all(&mut r, &reqs);
    assert!(!r.ui.unsaved(&r.e));
    let (doc, ..) = crate::clip::read(&files[0].1).unwrap();
    let (back, ..) = crate::clip::read(&out[0].1).unwrap();
    assert_eq!(back.all().len(), doc.all().len() + 1);
    // the layer this app doesn't read is still of its kind: painting on it would lose that
    let id = back.all().iter().find(|l| l.name == "Painted").unwrap().id;
    let mut painted = back.clone();
    painted.layer_mut(id).unwrap().pixels.set_pixel(1, 1, [1, 2, 3, 255]);
    assert!(!crate::clip::losses::losses(&painted).is_empty());
}

#[test]
fn a_page_that_would_lose_something_asks_and_offers_the_whole_work_as_a_new_one() {
    let (mut r, name, files) = opened(3);
    open(&mut r, 0);
    spoil(&mut r);
    assert!(save(&mut r).is_empty(), "nothing is written yet");
    let why = asked(&r).unwrap();
    assert_eq!(
        why,
        "\u{201C}Painted\u{201D} was changed, and its correction can't be kept. Save the whole work as a new one?"
    );
    assert!(r.frame().shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if *text == why)));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none() && r.ui.take_requests().is_empty() && r.ui.unsaved(&r.e));
    // OK: the folder, then whether a work of the name is there; the next name is tried
    save(&mut r);
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.take_requests(), [UiRequest::ChooseFolder]);
    r.ui.folder_chosen(&mut r.e, "C:/w", "C:/w");
    let ask = |n: &str| UiRequest::ReadInFolder { folder: "C:/w".into(), name: format!("{n}/{n}.cmc") };
    assert_eq!(r.ui.take_requests(), [ask(&name)]);
    r.ui.read_in_folder(&mut r.e, &format!("{name}/{name}.cmc"), Some(files[3].1.clone()));
    let second = format!("{name} 2");
    assert_eq!(r.ui.take_requests(), [ask(&second)]);
    r.ui.read_in_folder(&mut r.e, &format!("{second}/{second}.cmc"), None);
    let reqs = r.ui.take_requests();
    let mut all = written(&reqs);
    all.sort();
    let want: Vec<String> =
        ["page0001.clip", "page0002.clip", "page0003.clip"].iter().map(|f| format!("{second}/{f}")).collect();
    assert_eq!(all[1..], want[..], "every page, in the new folder");
    assert_eq!(all[0], format!("{second}/{second}.cmc"));
    assert!(reqs.iter().all(|q| matches!(q, UiRequest::WriteInFolder { folder, .. } if folder == "C:/w")));
    let out = write_all(&mut r, &reqs);
    // the pages not open go as they were, byte for byte; the page shown as it stands
    let of = |f: &str| out.iter().find(|o| o.0 == format!("{second}/{f}")).unwrap().1.clone();
    assert!(of("page0002.clip") == files[1].1 && of("page0003.clip") == files[2].1);
    let (page, ..) = crate::clip::read(&of("page0001.clip")).unwrap();
    let painted = page.all().iter().find(|l| l.name == "Painted").unwrap().pixels.pixel(1, 1);
    assert_eq!(painted, [1, 2, 3, 255]);
    assert_eq!(read_cmc(&of(&format!("{second}.cmc"))).unwrap().pages.len(), 3);
    // the open work is the new one, saved; the same isn't asked again
    assert!(!r.ui.unsaved(&r.e) && work(&r).name == second && !work(&r).unsaved());
    let (names, shown) = r.ui.doc_names();
    assert_eq!(names[shown], format!("{second} 1/3"));
    r.e.add_layer();
    assert_eq!(written(&save(&mut r)), [format!("{second}/page0001.clip")]);
    assert!(asked(&r).is_none());
}

#[test]
fn save_as_on_a_page_offers_the_whole_work_and_on_its_manager_asks_where() {
    let (mut r, name, _) = opened(2);
    // the manager: the folder at once; none picked: nothing
    r.ui.act(&mut r.e, &mut r.t, Action::SaveAs);
    assert_eq!(r.ui.take_requests(), [UiRequest::ChooseFolder]);
    r.ui.save_cancelled();
    r.ui.folder_chosen(&mut r.e, "/later", "/later");
    assert!(r.ui.take_requests().is_empty(), "a folder picked later isn't the work's");
    open(&mut r, 1);
    r.ui.act(&mut r.e, &mut r.t, Action::SaveAs);
    assert_eq!(asked(&r).unwrap(), "A page can't leave its work. Save the whole work as a new one?");
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.take_requests(), [UiRequest::ChooseFolder]);
    r.ui.folder_chosen(&mut r.e, "/new", "/new");
    nothing_there(&mut r);
    let reqs = r.ui.take_requests();
    let mut all = written(&reqs);
    all.sort();
    assert_eq!(all, [format!("{name}/{name}.cmc"), format!("{name}/page0001.clip"), format!("{name}/page0002.clip")]);
    // a document of its own is saved as before
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.act(&mut d.e, &mut d.t, Action::SaveAs);
    assert!(matches!(d.ui.take_requests()[..], [UiRequest::Save { ask: true, .. }]));
}

#[test]
fn a_new_work_never_goes_over_one_that_is_there() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "1", false);
    let name = work_name(&r);
    let there = write_all(&mut r, &reqs);
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.click(Hit::Act(Action::Story(StoryAction::Kind(2))));
    let Some(Dialog::Story(d)) = r.ui.dialog.as_mut() else { panic!("no comic page: {:?}", r.ui.dialog) };
    assert!(d.set_field(FieldId::DialogWidth, "10"));
    assert!(d.set_field(FieldId::DialogHeight, "12"));
    assert!(d.set_field(FieldId::DialogAmount, "1"));
    d.choose(ChoiceId::AdjustList(crate::ui::story::EXPRESSION_LIST), 0);
    d.choose(ChoiceId::AdjustList(crate::ui::story::DPI_LIST), 0);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    // the name taken by the work open is left alone: the next is looked for in the folder, and the
    // next one after it where that is there too
    let reqs = r.ui.take_requests();
    let (second, third) = (format!("{name} 2/{name} 2.cmc"), format!("{name} 2 2/{name} 2 2.cmc"));
    assert_eq!(reqs, [UiRequest::ReadInFolder { folder: "/w".into(), name: second.clone() }]);
    r.ui.read_in_folder(&mut r.e, &second, Some(there[1].1.clone()));
    let reqs = r.ui.take_requests();
    assert_eq!(reqs, [UiRequest::ReadInFolder { folder: "/w".into(), name: third.clone() }]);
    r.ui.read_in_folder(&mut r.e, &third, None);
    let files = written(&r.ui.take_requests());
    assert!(!files.is_empty() && files.iter().all(|f| f.starts_with(&format!("{name} 2 2/"))), "{files:?}");
    assert_eq!(work_name(&r), format!("{name} 2 2"));
}

#[test]
fn what_couldnt_be_written_stays_to_be_written_and_files_go_only_once_all_is_there() {
    let (mut r, name, _) = opened(3);
    press(&mut r, 1);
    act(&mut r, StoryAction::Add);
    press(&mut r, 0);
    act(&mut r, StoryAction::Delete);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let reqs = r.ui.take_requests();
    let cmc = format!("{name}.cmc");
    assert_eq!(written(&reqs), ["page0004.clip".to_owned(), cmc.clone()], "each asked for once");
    // the storage is full: the new page doesn't get there, the list does
    r.ui.folder_bytes(&r.e, "page0004.clip").unwrap();
    r.ui.written_in_folder(&mut r.e, "page0004.clip", false);
    r.ui.folder_bytes(&r.e, &cmc).unwrap();
    r.ui.written_in_folder(&mut r.e, &cmc, true);
    let gone = UiRequest::RemoveInFolder { folder: format!("C:/w/{name}"), name: "page0001.clip".into() };
    assert!(!r.ui.take_requests().contains(&gone), "the page taken out is still there");
    assert!(r.ui.unsaved(&r.e) && work(&r).unsaved());
    // closing the work asks; saving writes what is missing, then the file goes and the tab closes
    r.ui.act(&mut r.e, &mut r.t, Action::Close);
    assert!(matches!(&r.ui.dialog, Some(Dialog::SavePrompt { name: n, .. }) if *n == name));
    r.click(Hit::Act(Action::DialogOk));
    let reqs = r.ui.take_requests();
    assert_eq!(written(&reqs), ["page0004.clip"]);
    write_all(&mut r, &reqs);
    assert!(r.ui.take_requests().contains(&gone));
    assert!(r.ui.story.works.is_empty() && r.ui.doc_count() == 1, "closed once all of it was there");
}

#[test]
fn a_file_changed_by_another_program_is_asked_about_before_it_is_written_over() {
    for layout in [LayoutKind::Desktop, LayoutKind::Tablet] {
        let s = crate::Session::for_app(layout, layout == LayoutKind::Desktop);
        s.set_viewport(1600.0, 1000.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        let d = Document::new(60, 40, 72);
        let bytes = crate::clip::write(&d, d.layers[0].id);
        let size = Some(bytes.len() as u64);
        s.file_time(Some(100));
        assert!(s.open_file_at("Page.clip".into(), "C:/art/Page.clip".into(), bytes.clone()));
        s.with_editor(|e| e.add_layer());
        let save = || {
            s.with_ui(|ui, e, t| ui.act(e, t, Action::Save));
            s.take_requests()
        };
        let click = |a: Action| s.with_ui(|ui, e, t| ui.act(e, t, a));
        let shown = || s.with_ui(|ui, _, _| ui.dialog.clone());
        let in_place = save();
        assert!(matches!(&in_place[..], [UiRequest::Save { ask: false, location: Some(_), .. }]));
        // as it was; only touched; and with other contents
        assert_eq!(s.changed_outside(String::new(), size, Some(100)), FileCheck::Same);
        assert_eq!(s.changed_outside(String::new(), size, Some(200)), FileCheck::Read);
        assert!(!s.looked_at(String::new(), bytes.clone()) && shown().is_none());
        let mut other = bytes.clone();
        other[40] ^= 1;
        assert!(s.looked_at(String::new(), other));
        let why = "\u{201C}Page.clip\u{201D} was changed by another program since it was opened. Overwrite it?";
        assert!(matches!(shown(), Some(Dialog::ChangedOutside { why: w, work: false }) if w == why));
        let drawn = s.with_ui(|ui, e, t| ui.frame(e, t).shapes);
        let said = |words: &str| drawn.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == words));
        assert!([why, "Overwrite", "Save as", "Cancel"].iter().all(|w| said(w)), "{layout:?}");
        // Cancel: nothing; Save as: a new file asked for
        click(Action::DialogCancel);
        assert!(shown().is_none() && s.take_requests().is_empty());
        save();
        assert_eq!(s.changed_outside(String::new(), Some(3), Some(100)), FileCheck::Changed);
        click(Action::DialogOk);
        assert!(matches!(&s.take_requests()[..], [UiRequest::Save { ask: true, location: None, .. }]));
        // Overwrite: asked for again in its place, and then not asked about
        save();
        assert_eq!(s.changed_outside(String::new(), Some(3), Some(100)), FileCheck::Changed);
        click(Action::DialogDiscard);
        assert_eq!(s.take_requests(), in_place);
        assert_eq!(s.changed_outside(String::new(), Some(3), Some(100)), FileCheck::Same);
        // written: what is there now is ours again
        let now = s.file_bytes(FileKind::Clip).unwrap();
        s.file_time(Some(300));
        s.saved_at("Page.clip".into(), "C:/art/Page.clip".into(), FileKind::Clip);
        s.with_editor(|e| e.add_layer());
        save();
        assert_eq!(s.changed_outside(String::new(), Some(now.len() as u64), Some(300)), FileCheck::Same);
        assert_eq!(s.changed_outside(String::new(), Some(1), Some(300)), FileCheck::Changed);
    }
}

#[test]
fn a_works_files_changed_by_another_program_wait_for_the_answer() {
    let (mut r, name, files) = opened(2);
    let first = files[0].1.len() as u64;
    open(&mut r, 1);
    r.e.add_layer();
    let start = |r: &mut Rig| {
        let reqs = save(r);
        assert_eq!(written(&reqs), ["page0002.clip"]);
        r.ui.changed_outside("page0002.clip", Some(5), Some(100))
    };
    assert_eq!(start(&mut r), FileCheck::Changed);
    assert!(changed(&r).unwrap().starts_with("\u{201C}page0002.clip\u{201D} was changed by another program"));
    // Cancel: not written, still to be
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.take_requests().is_empty() && r.ui.story.jobs.is_empty() && work(&r).unsaved());
    // Overwrite: asked for again, then not asked about
    start(&mut r);
    r.click(Hit::Act(Action::DialogDiscard));
    let reqs = r.ui.take_requests();
    assert_eq!(written(&reqs), ["page0002.clip"]);
    assert_eq!(r.ui.changed_outside("page0002.clip", Some(5), Some(100)), FileCheck::Same);
    r.ui.folder_bytes(&r.e, "page0002.clip").unwrap();
    r.ui.file_time(Some(200));
    r.ui.written_in_folder(&mut r.e, "page0002.clip", true);
    assert!(!r.ui.unsaved(&r.e) && !work(&r).unsaved());
    // a file of the name a new page takes, that this work never had
    act(&mut r, StoryAction::Add);
    assert_eq!(written(&r.ui.take_requests()), ["page0003.clip".to_owned(), format!("{name}.cmc")]);
    assert_eq!(r.ui.changed_outside("page0003.clip", Some(9), None), FileCheck::Changed);
    assert!(changed(&r).unwrap().starts_with("There is another \u{201C}page0003.clip\u{201D}"));
    // the list itself changed too: one question, both wait
    assert_eq!(r.ui.changed_outside(&format!("{name}.cmc"), Some(9), None), FileCheck::Changed);
    assert!(changed(&r).unwrap().contains("page0003.clip"));
    // New work: the whole of it in another folder, the old one left
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.take_requests(), [UiRequest::ChooseFolder]);
    r.ui.folder_chosen(&mut r.e, "/new", "/new");
    nothing_there(&mut r);
    let reqs = r.ui.take_requests();
    assert_eq!(written(&reqs).len(), 4);
    assert!(reqs.iter().all(|q| matches!(q, UiRequest::WriteInFolder { folder, .. } if folder == "/new")));
    let out = write_all(&mut r, &reqs);
    let kept = out.iter().find(|o| o.0.ends_with("page0001.clip")).unwrap();
    assert_eq!(kept.1.len() as u64, first);
    assert!(!work(&r).unsaved() && r.ui.story.jobs.is_empty());
}

#[test]
fn a_management_file_that_cant_be_kept_whole_is_never_written_over() {
    let (mut r, name, mut files) = opened(2);
    // a number another app keeps in its header, that this one wouldn't write back
    let cmc = files.iter_mut().find(|f| f.0.ends_with(".cmc")).unwrap();
    cmc.1[63] = 9;
    let cmc = cmc.1.clone();
    r.ui.act(&mut r.e, &mut r.t, Action::Close);
    r.ui.open_work_file(&format!("{name}.cmc"), &format!("C:/w/{name}/{name}.cmc"), &cmc);
    for q in r.ui.take_requests() {
        if let UiRequest::ReadInFolder { name, .. } = q {
            let bytes = files.iter().find(|f| f.0 == name).unwrap().1.clone();
            r.ui.read_in_folder(&mut r.e, &name, Some(bytes));
        }
    }
    // a page alone is saved: the list needn't be written
    open(&mut r, 1);
    r.e.add_layer();
    let reqs = save(&mut r);
    assert_eq!(written(&reqs), ["page0002.clip"]);
    write_all(&mut r, &reqs);
    assert!(asked(&r).is_none());
    // a page added changes the list: asked first, nothing written
    act(&mut r, StoryAction::Add);
    assert!(written(&r.ui.take_requests()).is_empty());
    assert!(asked(&r).unwrap().starts_with("Parts of the work's management file can't be kept."));
    r.click(Hit::Act(Action::DialogOk));
    r.ui.take_requests();
    r.ui.folder_chosen(&mut r.e, "/new", "/new");
    nothing_there(&mut r);
    let reqs = r.ui.take_requests();
    assert_eq!(written(&reqs).len(), 4, "three pages and the list, as a new work");
    let out = write_all(&mut r, &reqs);
    let list = out.iter().find(|o| o.0.ends_with(".cmc")).unwrap();
    assert_eq!(read_cmc(&list.1).unwrap().pages.len(), 3);
    // the new one is ours whole
    act(&mut r, StoryAction::Add);
    assert_eq!(written(&r.ui.take_requests()).len(), 2);
    assert!(asked(&r).is_none());
}

#[test]
fn pages_holding_more_than_this_app_reads_ask_before_they_become_one() {
    let (mut r, name, files) = opened(4);
    // pages 2 and 3 share a spread: page 2's file one from another app
    let id = r.ui.story.shown_work().unwrap();
    if let Some(w) = r.ui.story.work_mut(id) {
        w.work.set_page(1, crate::pagefile::PageFile::new(files[0].1.clone()));
    }
    press(&mut r, 1);
    act(&mut r, StoryAction::Combine);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert_eq!(work(&r).pages.len(), 4, "not yet");
    let why = asked(&r).unwrap();
    assert!(why.ends_with("can't be kept. Combine the pages all the same?"), "{why}");
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(work(&r).pages.len(), 3);
    let reqs = r.ui.take_requests();
    assert_eq!(written(&reqs), ["page0003.clip".to_owned(), format!("{name}.cmc")]);
    // our own pages (and the spread just made) are cut and joined with no question
    write_all(&mut r, &reqs);
    press(&mut r, 1);
    act(&mut r, StoryAction::Split);
    assert!(asked(&r).is_none() && work(&r).pages.len() == 4);
}

/// A page whose picture is damaged in the memory: told, and the page stays open with what isn't saved of it.
#[test]
fn pages_that_dont_come_out_whole_are_neither_joined_nor_cut_and_stay_open() {
    let (mut r, _, _) = opened(4);
    let id = r.ui.story.shown_work().unwrap();
    open(&mut r, 1);
    r.e.add_layer();
    let state = |r: &Rig| (r.ui.tabs_open(), r.e.document().layers.len(), r.e.edits());
    let pages = |r: &Rig| r.ui.story.work(id).unwrap().work.pages.iter().map(|p| p.spread).collect::<Vec<_>>();
    let told = |r: &mut Rig| {
        assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m == crate::DAMAGED_TEXT), "{:?}", r.ui.dialog);
        r.ui.dialog = None;
    };
    let was = state(&r);
    crate::tests::LOST.set(1);
    r.ui.combine_pages(&mut r.e, id, 1, false, true);
    crate::tests::LOST.set(0);
    told(&mut r);
    assert_eq!((state(&r), pages(&r)), (was, vec![false; 4]));
    r.ui.combine_pages(&mut r.e, id, 1, false, true);
    assert_eq!(pages(&r), [false, true, false]);
    crate::tests::LOST.set(1);
    r.ui.split_page(&mut r.e, id, 1, true);
    crate::tests::LOST.set(0);
    told(&mut r);
    assert_eq!(pages(&r), [false, true, false]);
    r.ui.split_page(&mut r.e, id, 1, true);
    assert_eq!(pages(&r), [false; 4]);
}

#[test]
fn a_page_brought_in_from_a_clip_file_is_that_file() {
    let s = crate::Session::for_app(LayoutKind::Desktop, true);
    s.set_viewport(1600.0, 1000.0, 1.0, 0.0, 0.0, 0.0, 0.0);
    let (r, _, _) = opened(2);
    let id = r.ui.story.shown_work().unwrap();
    s.with_ui(|ui, e, _| {
        let w = r.ui.story.work(id).unwrap().clone();
        let id = ui.story.add(w.work, w.seen);
        ui.show_manager(e, id);
        ui.press_page(e, 0, false, false);
    });
    let file = from_elsewhere();
    assert!(s.import_page("Page.clip".into(), file.clone()));
    s.with_ui(|ui, _, _| {
        let w = &ui.story.works[0].work;
        assert_eq!(w.pages.len(), 3);
        assert!(*w.pages[1].bytes.bytes().unwrap() == file, "byte for byte");
    });
}

#[test]
fn a_save_belongs_to_the_document_and_the_edits_it_was_made_from() {
    let s = crate::Session::for_app(LayoutKind::Desktop, true);
    s.set_viewport(1600.0, 1000.0, 1.0, 0.0, 0.0, 0.0, 0.0);
    let d = Document::new(60, 40, 72);
    let bytes = crate::clip::write(&d, d.layers[0].id);
    for n in ["One", "Two"] {
        assert!(s.open_file_at(format!("{n}.clip"), format!("C:/art/{n}.clip"), bytes.clone()));
    }
    let unsaved = || s.with_ui(|ui, e, _| (0..ui.doc_count()).map(|i| ui.doc_unsaved(e, i)).collect::<Vec<_>>());
    // drawn on while the app writes the file: that isn't in it
    s.with_editor(|e| e.add_layer());
    s.file_bytes(FileKind::Clip).unwrap();
    s.with_editor(|e| e.add_layer());
    s.saved_at("Two.clip".into(), "C:/art/Two.clip".into(), FileKind::Clip);
    assert!(unsaved()[2], "the layer added since isn't saved");
    s.file_bytes(FileKind::Clip).unwrap();
    // another document shown meanwhile: it isn't the one saved
    s.with_ui(|ui, e, t| ui.act(e, t, Action::SwitchDoc(1)));
    s.with_editor(|e| e.add_layer());
    s.saved_at("Two.clip".into(), "C:/art/Two.clip".into(), FileKind::Clip);
    assert_eq!(unsaved(), [false, true, false]);
    let (names, places) = s.with_ui(|ui, _, _| (ui.doc_names().0, ui.location.clone()));
    assert_eq!((names[1].as_str(), names[2].as_str()), ("One", "Two"));
    assert_eq!(places.as_deref(), Some("C:/art/One.clip"), "Save still goes to its own file");
    // a close that waited on the save asks again when something was drawn since
    s.with_ui(|ui, e, t| {
        ui.act(e, t, Action::Close);
        ui.act(e, t, Action::DialogOk);
    });
    s.file_bytes(FileKind::Clip).unwrap();
    s.with_editor(|e| e.add_layer());
    s.saved_at("One.clip".into(), "C:/art/One.clip".into(), FileKind::Clip);
    s.with_ui(|ui, _, _| {
        assert!(matches!(ui.dialog, Some(Dialog::SavePrompt { then: Pending::Close, .. })));
        assert_eq!(ui.doc_count(), 3);
    });
}

#[test]
fn pages_open_in_tabs_or_in_place_and_the_one_left_is_saved_as_preferred() {
    let set = |r: &mut Rig, change: &dyn Fn(&mut crate::prefs_more::More)| {
        let mut p = r.e.prefs().clone();
        change(&mut p.more);
        r.e.set_prefs(p);
    };
    let shown = |r: &Rig| match &r.ui.story.shown {
        TabKind::Page { file, .. } => file.clone(),
        _ => String::new(),
    };
    // as at first: a tab for each page pressed twice; a page left changed isn't saved
    let (mut r, ..) = opened(3);
    open(&mut r, 1);
    open(&mut r, 2);
    let tabs = r.ui.doc_count();
    assert_eq!((shown(&r).as_str(), tabs), ("page0003.clip", 4));
    // in place of the page shown, when asked
    set(&mut r, &|m| m.page_tabs = false);
    open(&mut r, 0);
    assert_eq!((shown(&r).as_str(), r.ui.doc_count()), ("page0001.clip", tabs));
    // changed, it stays open beside the next one
    r.e.add_layer();
    act(&mut r, StoryAction::Next);
    assert!(written(&r.ui.take_requests()).is_empty());
    assert_eq!(shown(&r), "page0002.clip");
    let tabs = r.ui.doc_count();
    // saved as it is left, when asked, and then its tab shows the next
    set(&mut r, &|m| {
        m.save_page_left = true;
        m.page_tabs = false;
    });
    r.e.add_layer();
    open(&mut r, 2);
    let reqs = r.ui.take_requests();
    assert_eq!(written(&reqs), ["page0002.clip"]);
    let out = write_all(&mut r, &reqs);
    assert_eq!(crate::clip::read(&out[0].1).unwrap().0.layers.len(), 2);
    assert_eq!((shown(&r).as_str(), r.ui.doc_count()), ("page0003.clip", tabs));
    assert!(!work(&r).unsaved());
    // one with something to lose asks, and stays
    open(&mut r, 0);
    spoil(&mut r);
    open(&mut r, 1);
    assert!(asked(&r).is_some() && shown(&r) == "page0001.clip");
}
