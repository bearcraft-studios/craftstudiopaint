//! A work of forty pages: its pages' files not all in memory, read and made without holding the interface up.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use craftstudiopaint_engine::document::{Document, LayerKind};
use craftstudiopaint_engine::raster::{TILE, TILE_BYTES, Tile, next_version};

use crate::pagefile::{PageFile, Store, removed};
use crate::story::{Binding, PageSetup, Side, Work};
use crate::ui::layout::LayoutKind;
use crate::ui::story::{StoryAction, TabKind};
use crate::ui::{Action, Dialog};
use crate::{Session, UiRequest, clip};

const PAGES: u32 = 40;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("craftstudiopaint-pages-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A page of 3000 by 4200 px with six layers, two of them painted all over with grain (a file of several MB).
fn page() -> Document {
    let mut d = Document::new(3000, 4200, 600);
    d.layers.clear();
    let mut seed = 1u32;
    for i in 0..6 {
        let mut l = d.blank_layer(i + 1, format!("Layer {}", i + 1), LayerKind::Raster);
        if i < 2 {
            for ty in 0..4200u32.div_ceil(TILE) {
                for tx in 0..3000u32.div_ceil(TILE) {
                    let mut px = Vec::with_capacity(TILE_BYTES);
                    while px.len() < TILE_BYTES {
                        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        let v = (seed >> 27) as u8;
                        px.extend_from_slice(&[v, v, v, 255]);
                    }
                    l.pixels.set_tile(tx, ty, Some(Arc::new(Tile { px: px.into(), version: next_version() })));
                }
            }
        }
        d.layers.push(l);
    }
    d
}

/// The work of forty pages `bytes` opened by a session with its settings in `dir`, all but its files read.
fn asked(dir: &Path) -> (Arc<Session>, Vec<String>) {
    let s = Session::for_app(LayoutKind::Desktop, true);
    s.set_viewport(1600.0, 1000.0, 1.0, 0.0, 0.0, 0.0, 0.0);
    s.use_settings_but_tools(dir.to_string_lossy().into_owned());
    s.use_kept_tools();
    let w = Work::new(
        "Comic",
        PageSetup::of_document(&Document::new(3000, 4200, 600)),
        Binding::Left,
        Side::Right,
        PAGES,
        false,
    );
    let _ = s.take_requests();
    s.with_ui(|ui, _, _| ui.open_work_file("Comic.cmc", "/works/Comic.cmc", &w.cmc_bytes()));
    let files = s
        .take_requests()
        .into_iter()
        .filter_map(|r| if let UiRequest::ReadInFolder { name, .. } = r { Some(name) } else { None })
        .collect();
    (s, files)
}

fn in_memory(s: &Session) -> usize {
    s.with_ui(|ui, _, _| ui.story.works[0].work.pages.iter().map(|p| p.bytes.in_memory()).sum())
}

/// How long the interface waits for the session at most while `work` goes on beside it, and how long that took.
fn held(s: &Arc<Session>, work: impl FnOnce(&Session) + Send + 'static) -> (Duration, Duration) {
    let (other, began) = (Arc::clone(s), Instant::now());
    let worker = std::thread::spawn(move || work(&other));
    let mut most = Duration::ZERO;
    while !worker.is_finished() {
        let now = Instant::now();
        s.look(|_| ());
        most = most.max(now.elapsed());
        std::thread::sleep(Duration::from_millis(1));
    }
    worker.join().unwrap();
    (most, began.elapsed())
}

#[test]
fn the_files_of_forty_pages_are_not_all_in_memory() {
    let dir = folder("held");
    let bytes = clip::write(&page(), 1);
    let (s, files) = asked(&dir);
    assert_eq!(files.len(), PAGES as usize);
    let all = files.len() * bytes.len();
    let (most, whole) = held(&s, {
        let bytes = bytes.clone();
        move |s| files.into_iter().for_each(|f| s.read_in_folder(f, Some(bytes.clone())))
    });
    let held = in_memory(&s);
    println!("forty pages of {} MB: {} MB were in memory, {held} bytes are", bytes.len() >> 20, all >> 20);
    println!("they are read in {whole:?}, the interface held {most:?} at most");
    assert!(bytes.len() > 4 << 20, "{}", bytes.len());
    assert!(held * 50 < all, "{held} of {all}");
    assert!(most * 10 < whole, "held {most:?} of {whole:?}");
    // the same file comes back, and what the page manager shows needs none of it
    s.with_ui(|ui, _, _| {
        let w = &ui.story.works[0].work;
        assert_eq!(w.pages.len(), PAGES as usize);
        for p in &w.pages {
            assert_eq!(p.bytes.canvas_size(), Some((3000, 4200)));
            assert!(p.preview.is_some());
        }
        assert!(*w.pages[39].bytes.bytes().unwrap() == bytes, "byte for byte");
    });
    // gone with the work, and what an earlier run left with the next one
    let pages = dir.join("pages");
    let left = |of: &Path| std::fs::read_dir(of).map_or(0, Iterator::count);
    let run = std::fs::read_dir(&pages).unwrap().flatten().next().unwrap().path();
    assert_eq!(left(&run), PAGES as usize + 1);
    let other = Store::new(&dir).unwrap();
    assert_eq!(left(&run), PAGES as usize + 1, "a run still open keeps its own");
    drop(other);
    drop(s);
    removed();
    let _next = Store::new(&dir).unwrap();
    assert_eq!(left(&pages), 1);
    drop(_next);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_page_is_opened_and_saved_without_holding_the_interface_up() {
    let dir = folder("saved");
    let doc = page();
    let bytes = Arc::new(clip::write(&doc, 1));
    let (s, files) = asked(&dir);
    for f in files {
        s.read_in_folder(f, Some(bytes.to_vec()));
    }
    // (what each took with the session held)
    let began = Instant::now();
    clip::read_from(&bytes).unwrap();
    let read = began.elapsed();
    let began = Instant::now();
    assert!(clip::sound(&doc, &clip::write_with(&doc, 1, None)));
    let made = began.elapsed();

    // Next Page twice before the first is read: the third page opens, the second never
    let _ = s.take_requests();
    let first = s.with_ui(|ui, e, _| {
        let id = ui.story.works[0].id;
        ui.open_page(e, id, 0, true);
        (id, ui.story.shown.clone())
    });
    assert!(matches!(first.1, TabKind::Manager { .. }), "nothing shows until it is read");
    let open = |s: &Arc<Session>| {
        let asked: Vec<_> = s.take_requests().into_iter().filter(|r| matches!(r, UiRequest::ReadPage { .. })).collect();
        held(s, move |s| {
            for r in asked {
                if let UiRequest::ReadPage { work, file, new_tab } = r {
                    s.read_page(work, file, new_tab);
                }
            }
        })
    };
    let (most, whole) = open(&s);
    println!("a page was opened with the session held {read:?}; now {most:?} at most of {whole:?}");
    assert!(most * 2 < read, "held {most:?}, {read:?} before");
    let next = Action::Story(StoryAction::Next);
    s.with_ui(|ui, e, t| {
        ui.act(e, t, next);
        ui.act(e, t, next);
    });
    open(&s);
    let shown = |s: &Session| {
        s.with_ui(|ui, _, _| match &ui.story.shown {
            TabKind::Page { file, .. } => file.clone(),
            other => panic!("{other:?}"),
        })
    };
    assert_eq!(shown(&s), "page0003.clip");

    // a change saved: the interface goes on while the file is made
    s.with_editor(|e| assert!(e.set_layer_opacity(0.5)));
    let began = Instant::now();
    s.with_ui(|ui, e, _| assert!(ui.save_page(e)));
    let asking = began.elapsed();
    let name = s.take_requests().into_iter().find_map(|r| match r {
        UiRequest::WriteInFolder { name, .. } => Some(name),
        _ => None,
    });
    let name = name.unwrap();
    let written = Arc::new(parking_lot::Mutex::new(Vec::new()));
    let (most, whole) = held(&s, {
        let (written, name) = (Arc::clone(&written), name.clone());
        move |s| {
            *written.lock() = s.folder_bytes(name.clone()).unwrap();
            s.written_in_folder(name, true);
        }
    });
    let most = most.max(asking);
    println!("a page was saved with the session held {made:?}; now {most:?} at most of {whole:?}");
    assert!(most * 4 < made, "held {most:?}, {made:?} before");
    let (back, ..) = clip::read(&written.lock()).unwrap();
    assert!(back.layers.iter().any(|l| (l.opacity - 0.5).abs() < 0.01));
    s.with_ui(|ui, e, _| {
        assert!(!ui.unsaved(e) && ui.dialog.is_none());
        let p = &ui.story.works[0].work.pages[2];
        assert!(!p.unwritten && !p.bytes.at_hand(), "the work holds the file, not the page");
        assert!(p.preview.is_some());
        assert_eq!(*p.bytes.bytes().unwrap(), *written.lock());
    });
    let held = in_memory(&s);
    assert!(held < bytes.len() / 2, "{held}");
    drop(s);
    removed();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The pages' stored files taken away by something else; and a page brought in.
#[test]
fn a_page_whose_file_cant_be_read_any_more_is_told_and_nothing_opens() {
    let dir = folder("gone");
    let bytes = clip::write(&page(), 1);
    let (s, files) = asked(&dir);
    for f in files {
        s.read_in_folder(f, Some(bytes.clone()));
    }
    let run = std::fs::read_dir(dir.join("pages")).unwrap().flatten().next().unwrap().path();
    for f in std::fs::read_dir(&run).unwrap().flatten().filter(|f| f.file_name() != "lock") {
        std::fs::remove_file(f.path()).unwrap();
    }
    let id = s.with_ui(|ui, e, _| {
        let id = ui.story.works[0].id;
        ui.open_page(e, id, 1, true);
        id
    });
    s.read_page(id, "page0002.clip".into(), true);
    s.with_ui(|ui, _, _| {
        assert!(matches!(ui.story.shown, TabKind::Manager { .. }));
        let Some(Dialog::Message(m)) = &ui.dialog else { panic!("{:?}", ui.dialog) };
        assert!(m.contains("couldn't be read"), "{m}");
    });
    // a page brought in goes the same way as those read
    s.with_ui(|ui, _, _| ui.dialog = None);
    let before = in_memory(&s);
    assert!(s.import_page("Page.clip".into(), bytes));
    assert_eq!(in_memory(&s), before);
    drop(s);
    removed();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_small_page_stays_in_memory_and_one_without_a_folder_too() {
    let dir = folder("small");
    let store = Store::new(&dir).unwrap();
    let small = clip::write(&Document::new(64, 64, 72), 1);
    assert_eq!(PageFile::taken(small.clone(), Some(store.folder())).in_memory(), small.len());
    let large = clip::write(&page(), 1);
    assert_eq!(PageFile::taken(large.clone(), None).in_memory(), large.len());
    let stored = PageFile::taken(large.clone(), Some(store.folder()));
    assert_eq!((stored.in_memory(), stored.seen(Some(3))), (0, crate::ui::Seen::of(&large, Some(3))));
    drop(stored);
    removed();
    assert_eq!(std::fs::read_dir(store.folder()).unwrap().count(), 1, "its file is gone with it");
    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}
