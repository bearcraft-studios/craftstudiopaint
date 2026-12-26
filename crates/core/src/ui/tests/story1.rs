//! Works of many pages: New's comic page, the work's folder and management file, the
//! page manager, pages opened and saved, the Story menu's page commands, Batch export and one
//! PDF over the pages, a work opened again.

use super::*;
use crate::story::{self, Binding, Side};
use crate::ui::mobile::menu::Sheet;
use crate::ui::story::{ManagerLayout, StoryAction, StoryDialog, TabKind};

pub(super) fn act(r: &mut Rig, a: StoryAction) {
    r.ui.act(&mut r.e, &mut r.t, Action::Story(a));
}

/// New's comic page with a small trim (10 x 12 mm, colour at 350 dpi) and `pages` pages, its
/// folder "/w" chosen when OK asks: the work made and its manager shown; the files it asked to
/// write.
pub(super) fn new_work(r: &mut Rig, pages: &str, spreads: bool) -> Vec<UiRequest> {
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.click(Hit::Act(Action::Story(StoryAction::Kind(2))));
    let Some(Dialog::Story(d)) = r.ui.dialog.as_mut() else { panic!("no comic page: {:?}", r.ui.dialog) };
    assert!(d.set_field(FieldId::DialogWidth, "10"));
    assert!(d.set_field(FieldId::DialogHeight, "12"));
    assert!(d.set_field(FieldId::DialogAmount, pages));
    d.choose(ChoiceId::AdjustList(crate::ui::story::EXPRESSION_LIST), 0);
    d.choose(ChoiceId::AdjustList(crate::ui::story::DPI_LIST), 0);
    if spreads {
        act(r, StoryAction::Spreads);
    }
    // OK before a folder: the folder asked for first (measured: Save to is needed)
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(r.ui.take_requests().contains(&UiRequest::ChooseFolder));
    r.ui.folder_chosen(&mut r.e, "/w", "/w");
    nothing_there(r);
    r.ui.take_requests()
}

/// What is looked for in a folder before a work goes there isn't there.
pub(super) fn nothing_there(r: &mut Rig) {
    for q in r.ui.take_requests() {
        if let UiRequest::ReadInFolder { name, .. } = q {
            r.ui.read_in_folder(&mut r.e, &name, None);
        }
    }
}

/// A press on page `i` in the manager, long after the last (not a double press).
pub(super) fn press(r: &mut Rig, i: u16) {
    r.clock += 1.0;
    r.click(Hit::Page(i));
}

/// A double press on page `i`: it opens.
pub(super) fn open(r: &mut Rig, i: u16) {
    press(r, i);
    r.click(Hit::Page(i));
}

/// The export's settings (and its preview, a PDF's information) OK'd.
pub(super) fn finish(r: &mut Rig) {
    for _ in 0..4 {
        if matches!(r.ui.dialog, Some(Dialog::ExportSettings(_) | Dialog::ExportPreview(_) | Dialog::PdfInfo(_))) {
            r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
        }
    }
}

pub(super) fn work_name(r: &Rig) -> String {
    r.ui.story.works.last().map(|w| w.work.name.clone()).unwrap_or_default()
}

pub(super) fn written(reqs: &[UiRequest]) -> Vec<String> {
    reqs.iter()
        .filter_map(|q| match q {
            UiRequest::WriteInFolder { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// Every file asked for written, as the apps do: its bytes taken, then told it was written.
pub(super) fn write_all(r: &mut Rig, reqs: &[UiRequest]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for name in written(reqs) {
        let bytes = r.ui.folder_bytes(&r.e, &name).unwrap();
        r.ui.written_in_folder(&mut r.e, &name, true);
        out.push((name, bytes));
    }
    out
}

#[test]
fn new_comic_makes_a_work_of_numbered_page_files_and_its_management_file_in_a_folder_of_its_own() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", false);
    let name = work_name(&r);
    assert!(name.starts_with("Comic 20"), "{name}");
    // measured: <picked>\<name>\page0001.clip .. page0004.clip and <name>.cmc
    let files = written(&reqs);
    let want: Vec<String> =
        (1..=4).map(|n| format!("{name}/page{n:04}.clip")).chain([format!("{name}/{name}.cmc")]).collect();
    assert_eq!(files, want);
    assert!(reqs.iter().all(|q| !matches!(q, UiRequest::WriteInFolder { folder, .. } if folder != "/w")));
    // the work opens as a tab of its own named after it (measured), its manager shown
    assert!(matches!(r.ui.story.shown, TabKind::Manager { .. }));
    let (names, shown) = r.ui.doc_names();
    assert_eq!((names.len(), names[shown].as_str()), (2, name.as_str()));
    assert!(r.ui.window_title(&r.e).starts_with(&format!("{name} - ")));
    // the files' bytes: pages as .clip documents, the management file listing them in order
    let out = write_all(&mut r, &reqs);
    assert!(r.ui.story.jobs.is_empty());
    assert!(crate::clip::is_clip(&out[0].1));
    let l = story::read_cmc(&out[4].1).unwrap();
    assert_eq!((l.binding, l.start), (Binding::Left, Side::Right));
    assert_eq!(
        l.pages.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(),
        ["page0001.clip", "page0002.clip", "page0003.clip", "page0004.clip"]
    );
    let (doc, _, _) = crate::clip::read(&out[1].1).unwrap();
    // 38 x 52 mm (the trim with our margins) at 350 dpi
    assert_eq!((doc.width, doc.height, doc.dpi), (524, 717, 350));
}

#[test]
fn the_page_manager_shows_the_pages_and_a_press_chooses_one_and_a_double_press_opens_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", false);
    write_all(&mut r, &reqs);
    let name = work_name(&r);
    // the manager covers the canvas window: its background and every page are there
    let area = r.rect(Hit::PageArea);
    let f = r.ui.layout_frame();
    assert!((area.x - f.canvas.x).abs() < 1e-3 && area.w >= f.canvas.w);
    let shapes = r.frame().shapes;
    // (the shapes are in the interface's units times its scaling, the hits in its units)
    let z = r.ui.zoom();
    let inside = |b: &R| {
        b.x >= area.x * z - 1e-3
            && b.y >= area.y * z - 1e-3
            && b.right() <= area.right() * z + 1e-3
            && b.bottom() <= area.bottom() * z + 1e-3
    };
    let cells = rects_of(&shapes, crate::ui::story::PM_CELL);
    assert_eq!(cells.iter().filter(|b| inside(b)).count(), 3, "cells {cells:?} area {area:?} z {z}");
    for i in 0..4 {
        r.rect(Hit::Page(i));
    }
    // nothing chosen: the Story menu's page lines greyed (measured)
    assert!(!r.ui.story_menu().page);
    press(&mut r, 1);
    let id = r.ui.story.shown_work().unwrap();
    assert_eq!(r.ui.story.work(id).unwrap().work.selected.iter().copied().collect::<Vec<_>>(), [1]);
    assert!(r.ui.story_menu().page);
    let shapes = r.frame().shapes;
    assert_eq!(rects_of(&shapes, crate::ui::story::PM_CHOSEN).iter().filter(|b| inside(b)).count(), 1);
    // a second press soon after: the page opens in a tab of its own, named as measured
    r.click(Hit::Page(1));
    assert!(matches!(&r.ui.story.shown, TabKind::Page { file, .. } if file == "page0002.clip"));
    let (names, shown) = r.ui.doc_names();
    assert_eq!(names[shown], format!("{name} 2/4"));
    assert_eq!(r.e.document().width, 524);
    // the window's title: the page's sizes in millimetres (measured form)
    let title = r.ui.window_title(&r.e);
    assert!(title.starts_with(&format!("{name} 2/4 (38.00 x 52.00mm Trim size:10.00 x 12.00mm 350dpi ")), "{title}");
    // with the page open the manager stands at its left (Left, measured), the canvas narrower
    assert_eq!(r.ui.story.layout, ManagerLayout::Left);
    let strip = r.rect(Hit::PageArea);
    let canvas = r.ui.layout_frame().canvas;
    assert!((strip.right() - canvas.x).abs() < 1e-3, "{strip:?} {canvas:?}");
    assert!((strip.w - crate::ui::story::PM_STRIP).abs() < 1e-3);
    // Tab keeps the page's canvas whole
    act(&mut r, StoryAction::Layout(0));
    assert!(r.ui.layout_frame().canvas.w > canvas.w);
    assert!(r.find(Hit::PageArea).is_none());
    // Page Manager shows the work's tab again
    act(&mut r, StoryAction::PageManager);
    assert!(matches!(r.ui.story.shown, TabKind::Manager { .. }));
}

#[test]
fn saving_an_open_page_writes_its_file_and_cleans_its_tab() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "2", false);
    write_all(&mut r, &reqs);
    let name = work_name(&r);
    open(&mut r, 0);
    r.ui.act(&mut r.e, &mut r.t, Action::Layer(LayerAction::NewLayer));
    assert!(r.ui.unsaved(&r.e));
    r.ui.act(&mut r.e, &mut r.t, Action::Save);
    let reqs = r.ui.take_requests();
    let files = written(&reqs);
    // (the management file as it is: nothing in it changed)
    assert_eq!(files, [format!("{name}/page0001.clip")]);
    let out = write_all(&mut r, &reqs);
    let (doc, _, _) = crate::clip::read(&out[0].1).unwrap();
    assert_eq!(doc.layers.len(), 2);
    assert!(!r.ui.unsaved(&r.e));
    // the work keeps the saved page: its document as saved
    let id = r.ui.story.shown_work().unwrap();
    assert_eq!(r.ui.story.work(id).unwrap().work.document(0).unwrap().0.layers.len(), 2);
}

#[test]
fn the_story_menus_page_commands_add_delete_duplicate_combine_and_split_pages() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", false);
    write_all(&mut r, &reqs);
    let name = work_name(&r);
    let id = r.ui.story.shown_work().unwrap();
    let count = |r: &Rig| r.ui.story.work(id).unwrap().work.count();
    let files = |r: &Rig| r.ui.story.work(id).unwrap().work.pages.iter().map(|p| p.file.clone()).collect::<Vec<_>>();
    // the menu: nothing chosen, page lines greyed, the work's own live
    let menu = crate::ui::menus::story_items(&r.ui.story_menu());
    let live = |m: &[crate::ui::menus::Item], l: &str| m.iter().find(|i| i.label == l).unwrap().enabled;
    assert!(!live(&menu, "Add Page(N)") && live(&menu, "Change project settings...") && live(&menu, "Page Manager(W)"));
    press(&mut r, 3);
    let menu = crate::ui::menus::story_items(&r.ui.story_menu());
    assert!(live(&menu, "Add Page(N)") && live(&menu, "Delete Page") && !live(&menu, "Split Pages..."));
    assert!(!live(&menu, "Next Page") && live(&menu, "Previous Page"));
    // Add Page: one after the chosen, a new file
    act(&mut r, StoryAction::Add);
    assert_eq!(count(&r), 5);
    assert_eq!(files(&r)[4], "page0005.clip");
    let reqs = r.ui.take_requests();
    assert!(written(&reqs).contains(&format!("{name}/page0005.clip")));
    write_all(&mut r, &reqs);
    // Delete Page asks, then takes the page and removes its file
    press(&mut r, 4);
    act(&mut r, StoryAction::Delete);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Story(d)) if **d == StoryDialog::Delete));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert_eq!(count(&r), 4);
    let reqs = r.ui.take_requests();
    write_all(&mut r, &reqs);
    let gone = UiRequest::RemoveInFolder { folder: "/w".into(), name: format!("{name}/page0005.clip") };
    assert!(!reqs.contains(&gone) && r.ui.take_requests().contains(&gone), "once the list is written");
    // Duplicate Page: a copy after it
    press(&mut r, 3);
    act(&mut r, StoryAction::Duplicate);
    assert_eq!(count(&r), 5);
    let reqs = r.ui.take_requests();
    write_all(&mut r, &reqs);
    // Combine Pages: pages 2 and 3 one spread file, the second's (measured), asked first
    press(&mut r, 1);
    act(&mut r, StoryAction::Combine);
    assert!(
        matches!(&r.ui.dialog, Some(Dialog::Story(d)) if matches!(**d, StoryDialog::Combine { first: 2, second: 3, .. }))
    );
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let w = &r.ui.story.work(id).unwrap().work;
    assert!(w.pages[1].spread && w.pages[1].file == "page0003.clip");
    assert_eq!(w.document(1).unwrap().0.width, 1047);
    let reqs = r.ui.take_requests();
    write_all(&mut r, &reqs);
    let gone = UiRequest::RemoveInFolder { folder: "/w".into(), name: format!("{name}/page0002.clip") };
    assert!(!reqs.contains(&gone) && r.ui.take_requests().contains(&gone), "once the spread is written");
    // the spread chosen: Split Pages live and splitting gives two pages back
    press(&mut r, 1);
    assert!(r.ui.story_menu().split);
    act(&mut r, StoryAction::Split);
    let w = &r.ui.story.work(id).unwrap().work;
    assert!(!w.pages[1].spread && !w.pages[2].spread);
    assert_eq!(w.count(), 5);
}

#[test]
fn a_batch_export_makes_no_file_that_misses_a_part_of_the_picture() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", false);
    write_all(&mut r, &reqs);
    r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r.ui.folder_chosen(&mut r.e, "/out", "/out");
    finish(&mut r);
    let files = written(&r.ui.take_requests());
    assert_eq!(files.len(), 4);
    for (i, name) in files.iter().enumerate() {
        crate::tests::LOST.set(i as u64 % 2);
        let made = r.ui.folder_bytes(&r.e, name);
        crate::tests::LOST.set(0);
        assert_eq!(made.err().as_deref(), (i % 2 == 1).then_some(crate::DAMAGED_TEXT));
    }
}

#[test]
fn deleting_a_page_before_a_spread_is_refused_and_add_page_adds_two_there() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", true);
    write_all(&mut r, &reqs);
    let id = r.ui.story.shown_work().unwrap();
    assert!(r.ui.story.work(id).unwrap().work.pages[1].spread);
    press(&mut r, 0);
    act(&mut r, StoryAction::Delete);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m == crate::ui::story::SPREAD_TEXT));
    r.ui.dialog = None;
    // measured: two pages added after page 1 with a spread after it
    press(&mut r, 0);
    act(&mut r, StoryAction::Add);
    assert_eq!(r.ui.story.work(id).unwrap().work.count(), 6);
}

#[test]
fn batch_export_of_a_work_writes_each_page_named_by_its_number_and_splits_spreads_or_keeps_them() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", true);
    write_all(&mut r, &reqs);
    let name = work_name(&r);
    // measured: the range live, All at first with no page chosen, Split spread pages ticked
    r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
    let Some(Dialog::BatchExport(b)) = &r.ui.dialog else { panic!("no batch export") };
    assert_eq!((b.pages, b.range, b.start, b.end, b.split, b.prefix.as_str()), (Some(4), 0, 1, 4, true, name.as_str()));
    assert!(r.find(Hit::Act(Action::Story(StoryAction::BatchSplit))).is_some());
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r.ui.folder_chosen(&mut r.e, "/out", "/out");
    finish(&mut r);
    let reqs = r.ui.take_requests();
    let files = written(&reqs);
    let want: Vec<String> = (1..=4).map(|n| format!("{name}_{n:03}.png")).collect();
    assert_eq!(files, want);
    let out = write_all(&mut r, &reqs);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m == "The batch export is complete."));
    // each a page's own size (a spread's halves the page's width)
    for (_, bytes) in &out {
        let info = png::Decoder::new(std::io::Cursor::new(bytes.clone())).read_info().unwrap().info().clone();
        assert_eq!((info.width, info.height), (524, 717));
    }
    // Split spread pages off: the spread one file named by both its numbers (measured "_002_003")
    r.ui.dialog = None;
    r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
    act(&mut r, StoryAction::BatchSplit);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    finish(&mut r);
    let reqs = r.ui.take_requests();
    assert_eq!(written(&reqs), [format!("{name}_001.png"), format!("{name}_002_003.png"), format!("{name}_004.png")]);
    let out = write_all(&mut r, &reqs);
    let info = png::Decoder::new(std::io::Cursor::new(out[1].1.clone())).read_info().unwrap().info().clone();
    assert_eq!(info.width, 1047);
    // kept for next time (measured)
    r.ui.dialog = None;
    r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
    let Some(Dialog::BatchExport(b)) = &r.ui.dialog else { panic!() };
    assert!(!b.split);
    // the body pages from 2 to 3 only, every other format too
    act(&mut r, StoryAction::BatchSplit);
    act(&mut r, StoryAction::BatchRange(2));
    if let Some(d) = r.ui.dialog.as_mut() {
        d.set_field(FieldId::Adjust(0), "2");
        d.set_field(FieldId::Adjust(1), "3");
        d.choose(ChoiceId::AdjustList(crate::ui::batch::BATCH_FORMAT_LIST), 1);
    }
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    finish(&mut r);
    let reqs = r.ui.take_requests();
    assert_eq!(written(&reqs), [format!("{name}_002.jpg"), format!("{name}_003.jpg")]);
    let out = write_all(&mut r, &reqs);
    assert!(out.iter().all(|(_, b)| b.starts_with(&[0xFF, 0xD8])));
}

#[test]
fn every_batch_format_writes_a_works_pages() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "2", false);
    write_all(&mut r, &reqs);
    for (k, (kind, _)) in crate::ui::batch::BATCH_FORMATS.iter().enumerate() {
        if *kind == FileKind::Pdf {
            continue;
        }
        r.ui.dialog = None;
        r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
        if let Some(d) = r.ui.dialog.as_mut() {
            d.choose(ChoiceId::AdjustList(crate::ui::batch::BATCH_FORMAT_LIST), k);
        }
        r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
        if r.ui.take_requests().contains(&UiRequest::ChooseFolder) {
            r.ui.folder_chosen(&mut r.e, "/out", "/out");
        }
        // the settings' OK (a preview, when ticked, its OK too)
        finish(&mut r);
        let reqs = r.ui.take_requests();
        let names = written(&reqs);
        assert_eq!(names.len(), 2, "{kind:?}: {names:?}");
        assert!(names[1].ends_with(&format!("_002.{}", kind.extension())), "{names:?}");
        for (name, bytes) in write_all(&mut r, &reqs) {
            assert!(bytes.len() > 16, "{name}");
        }
    }
}

#[test]
fn a_works_pdf_holds_every_page_in_order_turning_as_its_binding_says() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", true);
    write_all(&mut r, &reqs);
    let name = work_name(&r);
    r.ui.act(&mut r.e, &mut r.t, Action::ExportPdf);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r.ui.folder_chosen(&mut r.e, "/out", "/out");
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(matches!(r.ui.dialog, Some(Dialog::PdfInfo(_))));
    finish(&mut r);
    let reqs = r.ui.take_requests();
    assert_eq!(written(&reqs), [format!("{name}.pdf")]);
    let out = write_all(&mut r, &reqs);
    let pdf = &out[0].1;
    let has = |s: &[u8]| pdf.windows(s.len()).any(|w| w == s);
    // the spread split (measured: ticked): four pages, bound on the left read left to right
    assert!(has(b"/Count 4/Kids[") && has(b"/Direction/L2R"), "{}", String::from_utf8_lossy(&pdf[..400]));
    // 524 x 717 px at 350 dpi in points
    assert!(has(b"/MediaBox[0 0 107.794 147.497]"));
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m == "The batch export is complete."));
}

#[test]
fn a_management_file_opened_reads_its_pages_from_its_folder_or_asks_for_the_folder() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "3", false);
    let name = work_name(&r);
    let files = write_all(&mut r, &reqs);
    let cmc = files.iter().find(|f| f.0.ends_with(".cmc")).unwrap().1.clone();
    let page = |n: usize| files[n].1.clone();
    // opened by its path: its pages read from the same folder
    let mut s = Rig::new(LayoutKind::Desktop);
    s.ui.open_work_file(&format!("{name}.cmc"), &format!("C:/w/{name}/{name}.cmc"), &cmc);
    let reqs = s.ui.take_requests();
    let reads: Vec<(String, String)> = reqs
        .iter()
        .filter_map(|q| match q {
            UiRequest::ReadInFolder { folder, name } => Some((folder.clone(), name.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(reads.len(), 3);
    assert_eq!(reads[0], (format!("C:/w/{name}"), "page0001.clip".to_owned()));
    for (k, (_, f)) in reads.iter().enumerate() {
        s.ui.read_in_folder(&mut s.e, f, Some(page(k)));
    }
    assert!(matches!(s.ui.story.shown, TabKind::Manager { .. }));
    let id = s.ui.story.shown_work().unwrap();
    assert_eq!(s.ui.story.work(id).unwrap().work.count(), 3);
    assert_eq!(s.ui.doc_names().0.last().unwrap(), &name);
    // by an address the folder can't be told from: the folder asked for, the file read from it
    let mut s = Rig::new(LayoutKind::Desktop);
    s.ui.open_work_file(&format!("{name}.cmc"), "content://docs/42", &cmc);
    assert!(s.ui.take_requests().contains(&UiRequest::ChooseFolder));
    s.ui.dialog = None;
    s.ui.folder_chosen(&mut s.e, "content://tree/w", "w");
    let reqs = s.ui.take_requests();
    assert!(reqs.contains(&UiRequest::ReadInFolder { folder: "content://tree/w".into(), name: format!("{name}.cmc") }));
    s.ui.read_in_folder(&mut s.e, &format!("{name}.cmc"), Some(cmc.clone()));
    let reqs = s.ui.take_requests();
    assert_eq!(reqs.iter().filter(|q| matches!(q, UiRequest::ReadInFolder { .. })).count(), 3);
    for k in 0..3 {
        s.ui.read_in_folder(&mut s.e, &format!("page{:04}.clip", k + 1), Some(page(k)));
    }
    assert!(matches!(s.ui.story.shown, TabKind::Manager { .. }));
}

#[test]
fn the_managers_tab_closes_the_work_only_once_its_pages_are_closed() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "2", false);
    write_all(&mut r, &reqs);
    open(&mut r, 0);
    act(&mut r, StoryAction::PageManager);
    r.ui.act(&mut r.e, &mut r.t, Action::Close);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m == crate::ui::story::PAGES_OPEN_TEXT));
    assert_eq!(r.ui.story.works.len(), 1);
}

#[test]
fn a_works_export_range_crops_its_pages_to_the_trim_or_the_bleed() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "2", false);
    write_all(&mut r, &reqs);
    r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r.ui.folder_chosen(&mut r.e, "/out", "/out");
    // the settings' Export range live for a work (measured list), All pages at first
    let Some(Dialog::ExportSettings(x)) = &r.ui.dialog else { panic!("no settings") };
    assert_eq!(x.range, Some(0));
    let list = ChoiceId::AdjustList(crate::ui::dialog::EXPORT_RANGE_LIST);
    assert_eq!(
        r.ui.dialog.as_ref().unwrap().choices(list).0,
        ["All pages", "Crop to bleed marks", "Crop to crop marks"]
    );
    r.ui.dialog.as_mut().unwrap().choose(list, 2);
    finish(&mut r);
    let reqs = r.ui.take_requests();
    let out = write_all(&mut r, &reqs);
    let info = png::Decoder::new(std::io::Cursor::new(out[0].1.clone())).read_info().unwrap().info().clone();
    // the trim, 10 x 12 mm at 350 dpi
    assert_eq!((info.width, info.height), (138, 165));
    // kept for next time; a single document's row stays greyed
    r.ui.dialog = None;
    r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let Some(Dialog::ExportSettings(x)) = &r.ui.dialog else { panic!("no settings") };
    assert_eq!(x.range, Some(2));
    r.ui.dialog = None;
    r.ui.act(&mut r.e, &mut r.t, Action::Export(FileKind::Png));
    r.ui.export_chosen(&r.e, "p", "/x/p", FileKind::Png);
    let Some(Dialog::ExportSettings(x)) = &r.ui.dialog else { panic!("no settings") };
    assert_eq!(x.range, None);
}

#[test]
fn a_new_pairing_that_would_shift_a_spread_asks_to_add_a_page_at_the_start() {
    // measured: left binding from the right, a spread at 2-3; right binding asked for: a page at
    // the start offered, OK puts it there and the new binding in
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", true);
    write_all(&mut r, &reqs);
    let id = r.ui.story.shown_work().unwrap();
    act(&mut r, StoryAction::ProjectSettings);
    act(&mut r, StoryAction::Bind(true));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Story(d)) if matches!(**d, StoryDialog::AlignAsk(_))));
    let w = &r.ui.story.work(id).unwrap().work;
    assert_eq!((w.binding, w.count()), (Binding::Left, 4));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let w = &r.ui.story.work(id).unwrap().work;
    assert_eq!((w.binding, w.count()), (Binding::Right, 5));
    assert!(w.aligned());
    // bound on the right the cells run from the right (measured)
    let (cells, _) = crate::ui::story::lay_out(w, R::new(0.0, 0.0, 1000.0, 600.0), 82.0, 0.0, false);
    assert!(cells[0].0.x > cells[1].0.x);
    assert!((1000.0 - cells[0].0.right() - crate::ui::story::PM_MARGIN).abs() < 1e-3);
}

#[test]
fn specific_page_opens_the_page_typed_and_shows_the_range() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", false);
    write_all(&mut r, &reqs);
    press(&mut r, 0);
    act(&mut r, StoryAction::Specific);
    // measured: the box holds the page chosen, "(1-4)" after it
    assert!(matches!(&r.ui.dialog, Some(Dialog::Story(d)) if **d == StoryDialog::Specific("1".into(), 4)));
    if let Some(d) = r.ui.dialog.as_mut() {
        d.set_field(FieldId::DialogAmount, "3");
    }
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(matches!(&r.ui.story.shown, TabKind::Page { file, .. } if file == "page0003.clip"));
    // Next Page in a page's tab: the next page in its place (the page saved)
    act(&mut r, StoryAction::Next);
    assert!(matches!(&r.ui.story.shown, TabKind::Page { file, .. } if file == "page0004.clip"));
    assert_eq!(r.ui.doc_names().0.len(), 3);
}

#[test]
fn import_pages_brings_files_in_as_pages_after_the_chosen_one() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", false);
    write_all(&mut r, &reqs);
    let name = work_name(&r);
    let id = r.ui.story.shown_work().unwrap();
    press(&mut r, 1);
    act(&mut r, StoryAction::Import);
    assert!(r.ui.take_requests().contains(&UiRequest::ImportPages));
    let doc = Document::new(30, 40, 72);
    let first = doc.layers.last().unwrap().id;
    r.ui.import_page(&doc, first);
    let w = &r.ui.story.work(id).unwrap().work;
    assert_eq!(w.count(), 5);
    assert_eq!(w.pages[2].file, "page0005.clip");
    assert_eq!(w.document(2).unwrap().0.width, 30);
    assert_eq!(w.selected.iter().copied().collect::<Vec<_>>(), [2]);
    let reqs = r.ui.take_requests();
    assert!(written(&reqs).contains(&format!("{name}/page0005.clip")));
}

#[test]
fn view_crop_marks_shows_and_hides_a_pages_marks() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", false);
    write_all(&mut r, &reqs);
    let line = |r: &Rig| {
        let items = menus::items(6, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui));
        items.iter().find(|i| i.label == "Crop marks/Inner border").map(|i| (i.enabled, i.checked))
    };
    let marks = |r: &mut Rig| {
        let shapes = r.frame().shapes;
        shapes.iter().filter(|s| matches!(s, Shape::Line { colour, .. } if colour & 0xFF_FFFF == 0xABABCD)).count()
    };
    // the manager's tab: greyed (no page's canvas)
    assert_eq!(line(&r), Some((false, false)));
    open(&mut r, 1);
    // the manager a tab of its own, so only the open page's marks are drawn
    act(&mut r, StoryAction::Layout(0));
    assert_eq!(line(&r), Some((true, true)));
    assert_eq!(marks(&mut r), 4, "the bleed's line round the open page");
    act(&mut r, StoryAction::CropMarks);
    assert_eq!(line(&r), Some((true, false)));
    assert_eq!(marks(&mut r), 0);
    act(&mut r, StoryAction::CropMarks);
    assert_eq!(marks(&mut r), 4);
    // put on the command bar (Command Bar Settings' Add): lit while its line is ticked, as View's
    // other switches (ours)
    let mut kept = build::default_bar(r.ui.desktop);
    kept.push(vec!["cropMarks".to_owned()]);
    let mut prefs = r.e.prefs().clone();
    prefs.command_bar = Some(kept.clone());
    r.e.set_prefs(prefs);
    let chosen = r.ui.theme.colours().chosen & 0xFF_FFFF;
    let lit = |r: &mut Rig| {
        let bar = r.ui.layout_frame().command_bar;
        let layout = build::command_layout(&r.ui, Some(&kept), bar);
        let groups = build::command_groups(r.ui.desktop, Some(&kept));
        let (_, _, b) = *layout.buttons.iter().find(|(g, i, _)| groups[*g][*i].key == "cropMarks").expect("on the bar");
        draw::colour_at(&r.frame().shapes, b.x + 0.5, b.y + 1.5, 0) & 0xFF_FFFF == chosen
    };
    assert!(lit(&mut r));
    act(&mut r, StoryAction::CropMarks);
    assert!(!lit(&mut r));
    act(&mut r, StoryAction::CropMarks);
    assert!(lit(&mut r));
}

#[test]
fn the_documents_palettes_stand_empty_while_the_page_manager_shows() {
    // measured: with the manager shown the Navigator has no picture and the Layer palette no rows
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", false);
    write_all(&mut r, &reqs);
    let navigator = |shapes: &[Shape]| {
        shapes.iter().any(|s| matches!(s, Shape::Image { id, .. } if *id == crate::ui::images::NAVIGATOR))
    };
    let rows = |r: &Rig| r.ui.hits.iter().filter(|(_, h)| matches!(h, Hit::LayerRow(_))).count();
    let shapes = r.frame().shapes;
    assert!(!navigator(&shapes), "no picture in the Navigator");
    assert_eq!(rows(&r), 0, "no layer rows");
    // a page open: both back
    open(&mut r, 1);
    act(&mut r, StoryAction::Layout(0));
    let shapes = r.frame().shapes;
    assert!(navigator(&shapes));
    assert!(rows(&r) >= 1, "the page's layer");
}

/// A press and lift on `hit` in the phone layout, in the screen's pixels (its events are pixels,
/// its units larger than the rig's), `after` seconds after the last.
fn tap_px(r: &mut Rig, hit: Hit, after: f64) {
    r.frame();
    let [x, y, w, h] = r.ui.hit_pixels(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown on top"));
    r.clock += after;
    for phase in [Phase::Down, Phase::Up] {
        r.clock += 0.01;
        let ev = PointerEvent::new(1, phase, PointerKind::Mouse, x + w / 2.0, y + h / 2.0, 1.0, 0.0, r.clock);
        let took = r.ui.pointer(&mut r.e, &mut r.t, &ev);
        assert!(took || phase == Phase::Up, "{hit:?} not taken");
    }
}

#[test]
fn works_reach_the_phone_layout_its_main_menu_and_its_command_bar() {
    // the phone layout (as its own tests set it up): New's comic page, the manager as a tab over the
    // whole canvas window (no strip beside a page on the phone: GUESS), the Story menu in the main
    // menu after Edit, File › Export multiple pages, View › Crop marks and the bar's added button
    let mut r = Rig {
        e: Editor::new(Document::new(1080, 2340, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    r.ui.set_window(&mut r.e, 1080.0, 2156.0, 2.056, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.frame();
    assert!(r.ui.mobile_shown());
    // New's comic page from its kinds strip, as on the other layouts
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    tap_px(&mut r, Hit::Act(Action::Story(StoryAction::Kind(2))), 1.0);
    let Some(Dialog::Story(d)) = r.ui.dialog.as_mut() else { panic!("no comic page: {:?}", r.ui.dialog) };
    assert!(d.set_field(FieldId::DialogWidth, "10"));
    assert!(d.set_field(FieldId::DialogHeight, "12"));
    assert!(d.set_field(FieldId::DialogAmount, "4"));
    d.choose(ChoiceId::AdjustList(crate::ui::story::EXPRESSION_LIST), 0);
    d.choose(ChoiceId::AdjustList(crate::ui::story::DPI_LIST), 0);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(r.ui.take_requests().contains(&UiRequest::ChooseFolder));
    r.ui.folder_chosen(&mut r.e, "/w", "/w");
    nothing_there(&mut r);
    let reqs = r.ui.take_requests();
    write_all(&mut r, &reqs);
    assert!(matches!(r.ui.story.shown, TabKind::Manager { .. }));
    let canvas = r.ui.canvas_rect();
    let area = r.rect(Hit::PageArea);
    assert!((area.x - canvas.x).abs() < 1e-3 && (area.w - canvas.w).abs() < 1e-3, "{area:?} {canvas:?}");
    let z = r.ui.zoom();
    let shapes = r.frame().shapes;
    let cells = rects_of(&shapes, crate::ui::story::PM_CELL);
    let inside = |b: &R| b.x >= canvas.x * z - 1e-3 && b.right() <= canvas.right() * z + 1e-3;
    assert_eq!(cells.iter().filter(|b| inside(b)).count(), 3, "cells {cells:?}");
    // the main menu: Story after Edit, its page lines live with a page chosen
    tap_px(&mut r, Hit::Page(1), 1.0);
    let id = r.ui.story.shown_work().unwrap();
    assert_eq!(r.ui.story.work(id).unwrap().work.selected.iter().copied().collect::<Vec<_>>(), [1]);
    let (top, ..) = crate::ui::mobile::menu::shown(&r.ui, &r.e, &Sheet::main());
    let names: Vec<&str> = top.iter().map(|i| i.label.as_str()).collect();
    let at = |name: &str| names.iter().position(|n| *n == name).unwrap_or(usize::MAX);
    assert_eq!(at("Story"), at("Edit") + 1, "{names:?}");
    let under = |i: usize| Sheet { menu: None, path: vec![i as u8] };
    let (story_lines, ..) = crate::ui::mobile::menu::shown(&r.ui, &r.e, &under(at("Story")));
    let live = |items: &[crate::ui::menus::Item], label: &str| {
        fn find<'a>(items: &'a [crate::ui::menus::Item], label: &str) -> Option<&'a crate::ui::menus::Item> {
            items.iter().find_map(|i| if i.label.starts_with(label) { Some(i) } else { find(&i.sub, label) })
        }
        find(items, label).map(|i| (i.enabled, i.checked))
    };
    for line in ["Add Page", "Duplicate Page", "Delete Page", "Page Manager"] {
        assert_eq!(live(&story_lines, line).map(|l| l.0), Some(true), "{line}");
    }
    // opened from the main menu in its sheet: Story's commands carry the quick access mark as the
    // other menus' commands do
    tap_px(&mut r, Hit::Act(Action::MainMenu), 1.0);
    tap_px(&mut r, Hit::Act(Action::MainMenuRow(at("Story") as u8)), 1.0);
    assert_eq!(r.ui.mobile.menu, Some(under(at("Story"))));
    let add = story_lines.iter().position(|i| i.label.starts_with("Add Page")).expect("Add Page");
    r.frame();
    let [_, ry, _, rh] = r.ui.hit_pixels(Hit::Act(Action::MainMenuRow(add as u8))).expect("its row");
    let d = r.ui.density;
    let marked =
        r.ui.hits.iter().any(|(b, h)| {
            *h == Hit::Act(Action::NotYet) && (b.y + b.h / 2.0) * d > ry && (b.y + b.h / 2.0) * d < ry + rh
        });
    assert!(marked, "Add Page's quick access mark");
    tap_px(&mut r, Hit::Act(Action::MainMenu), 1.0);
    assert_eq!(r.ui.mobile.menu, None);
    let (file, ..) = crate::ui::mobile::menu::shown(&r.ui, &r.e, &under(at("File")));
    assert_eq!(live(&file, "Batch export").map(|l| l.0), Some(true));
    assert_eq!(live(&file, ".pdf(PDF format)").map(|l| l.0), Some(true));
    // a double tap opens the page in the canvas window, its marks over it, no strip beside it
    tap_px(&mut r, Hit::Page(1), 1.0);
    tap_px(&mut r, Hit::Page(1), 0.0);
    assert!(matches!(r.ui.story.shown, TabKind::Page { .. }));
    assert!(r.find(Hit::PageArea).is_none());
    let marks = |r: &mut Rig| {
        let shapes = r.frame().shapes;
        shapes.iter().filter(|s| matches!(s, Shape::Line { colour, .. } if colour & 0xFF_FFFF == 0xABABCD)).count()
    };
    assert_eq!(marks(&mut r), 4);
    let (view, ..) = crate::ui::mobile::menu::shown(&r.ui, &r.e, &under(at("View")));
    assert_eq!(live(&view, "Crop marks/Inner border"), Some((true, true)));
    // put on the bar with Command Bar Settings' Add: shown after the phone's own, lit, and it turns
    let cm = Action::Story(StoryAction::CropMarks);
    assert!(r.find(Hit::Act(cm)).is_none());
    let mut kept = build::default_bar(r.ui.desktop);
    kept.push(vec!["cropMarks".to_owned()]);
    let mut prefs = r.e.prefs().clone();
    prefs.command_bar = Some(kept);
    r.e.set_prefs(prefs);
    let b = r.rect(Hit::Act(cm));
    let bar = crate::ui::mobile::frame_of(&r.ui).command_bar;
    assert!(b.y >= bar.y - 1e-3 && b.bottom() <= bar.bottom() + 1e-3, "{b:?} in {bar:?}");
    let chosen = r.ui.theme.colours().chosen & 0xFF_FFFF;
    let lit =
        |r: &mut Rig| draw::colour_at(&r.frame().shapes, (b.x + 1.0) * z, (b.y + 1.0) * z, 0) & 0xFF_FFFF == chosen;
    assert!(lit(&mut r));
    tap_px(&mut r, Hit::Act(cm), 1.0);
    assert_eq!(marks(&mut r), 0);
    assert!(!lit(&mut r));
}

#[test]
fn news_kinds_strip_moves_between_the_illustration_the_comic_and_the_animation() {
    // measured: Illustration first, Comic third, Animation last; each form's strip takes the others
    use crate::ui::animation::AnimAction;
    let mut r = Rig::new(LayoutKind::Desktop);
    let comic = Hit::Act(Action::Story(StoryAction::Kind(2)));
    let animation = Hit::Act(Action::Anim(AnimAction::NewKind(5)));
    let story_animation = Hit::Act(Action::Story(StoryAction::Kind(5)));
    let is_new =
        |r: &Rig, anim: bool| matches!(&r.ui.dialog, Some(Dialog::NewCanvas(n)) if n.animation.is_some() == anim);
    let is_comic = |r: &Rig| matches!(&r.ui.dialog, Some(Dialog::Story(d)) if matches!(**d, StoryDialog::New(_)));
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    assert!(is_new(&r, false));
    // the illustration's strip: the comic and the animation take a press
    assert!(r.find(comic).is_some() && r.find(animation).is_some());
    r.click(comic);
    assert!(is_comic(&r));
    // the comic's: the animation
    r.click(story_animation);
    assert!(is_new(&r, true));
    assert!(matches!(&r.ui.dialog, Some(Dialog::NewCanvas(n)) if n.name.starts_with("Animation ")));
    // the animation's: the comic
    r.click(comic);
    assert!(is_comic(&r));
    // the comic's: the illustration
    r.click(Hit::Act(Action::Story(StoryAction::Kind(0))));
    assert!(is_new(&r, false));
}

#[test]
fn a_works_files_are_made_with_the_session_free() {
    // (`Session::make` looks whether it is)
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "2", false);
    let s = crate::Session::for_app(LayoutKind::Desktop, true);
    s.with_ui(|ui, e, _| {
        std::mem::swap(ui, &mut r.ui);
        std::mem::swap(e, &mut r.e);
    });
    let names = written(&reqs);
    assert!(names.len() > 2);
    for name in names {
        assert!(!s.folder_bytes(name.clone()).unwrap().is_empty());
        s.written_in_folder(name, true);
    }
}
