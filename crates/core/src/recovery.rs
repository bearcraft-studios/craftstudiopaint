//! What isn't saved, kept so that it isn't lost when the app stops without closing it (Preferences ›
//! File › Auto recovery): every so many minutes, after each step when asked, and as the app goes to the
//! background. The next start opens it again, not saved, its own file as it was.
//!
//! Each document's data is a file of the app's own in the settings folder's `recovery` folder: a
//! `.clip` while that keeps all the document holds (so that what of its file this app doesn't read is
//! there too), else a project, with a record beside it of what it is and where it belongs. The files
//! are named after the run of the app that wrote them; a run holds a lock while it lasts, so another
//! one open at the same time is told from one that stopped. A document's files go once it is saved or
//! closed, a run's once it ends as it should. They are made and written on a thread of their own.
//!
//! (GUESSES: the reference asks about the data as a project opens; here what was open comes back at
//! once, and saving it or not is the choice.)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::{Value, json};

use craftstudiopaint_engine::document::{Document, LayerId};

use crate::saving::{rename_soon, write_whole};
use crate::ui::{FileKind, Seen};
use crate::{clip, files};

/// The folder in the settings folder, and what a run's lock and a document's record are called.
const FOLDER: &str = "recovery";
const LOCK: &str = "lock";
const RECORD: &str = "json";
/// Holds the number of a run's document whose place the system's window was picking.
const ASKED: &str = "asked";
/// Holds how many starts in a row opened what was left and didn't last ([`Recovery::settled`]).
const OPENING: &str = "opening";
/// After this many, the next one leaves it where it is.
const MOST_OPENINGS: u32 = 2;
/// The data isn't written more often than this many times as long as writing it last took.
const REST: f64 = 20.0;

/// A document not saved, as it is handed over to be kept.
pub struct Unsaved {
    /// Its number, and the count of edits made to it.
    pub doc: u64,
    pub edits: u64,
    /// Its name, the format it is saved in, where its file is and what that was last (none: it has
    /// none).
    pub name: String,
    pub format: FileKind,
    pub location: Option<String>,
    pub seen: Option<Seen>,
    pub document: Document,
    pub chosen: LayerId,
}

/// A document an earlier run left: its files, and what they hold.
pub struct Found {
    record: PathBuf,
    data: PathBuf,
    pub name: String,
    pub format: FileKind,
    pub location: Option<String>,
    pub seen: Option<Seen>,
    /// The data keeps all its file holds: saving may go back over it.
    pub whole: bool,
    /// The system's window was picking a place for it as the app was stopped.
    pub asked: bool,
    pub document: Document,
    pub chosen: LayerId,
}

/// What of each document is kept (its number, its edits then), and whether more is on its way there.
#[derive(Default)]
struct State {
    kept: HashMap<u64, u64>,
    writing: bool,
    /// What is being written (a document, its edits then), and what is to be written after it.
    on_way: HashMap<u64, u64>,
    next: Option<Vec<Unsaved>>,
    /// The seconds the last writing took.
    took: f64,
    /// Let go while it was written: gone once that is done.
    gone: Vec<u64>,
    /// Why the last writing failed, and whether that was told (once, until one succeeds again).
    failed: Option<String>,
    told: bool,
}

/// This run's recovery data.
#[derive(Default)]
pub struct Recovery {
    folder: Option<PathBuf>,
    /// This run's name, and its lock once it keeps something.
    run: String,
    lock: Option<std::fs::File>,
    state: Arc<Mutex<State>>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// The app is closing as it should: nothing more is kept.
    closed: bool,
    /// What was left is being opened, and the app hasn't lasted since.
    opening: bool,
}

/// What an earlier run left, still to be read ([`Recovery::begin`]).
#[derive(Default)]
pub struct Left {
    records: Vec<PathBuf>,
    /// The record of the document whose place was being picked.
    asked: Option<PathBuf>,
    /// How many documents weren't taken, the app having stopped each time they were opened: they stay
    /// where they are for the next start.
    pub passed_over: usize,
}

impl Left {
    /// The documents left, read (it takes a while: not where the interface waits).
    pub fn read(self) -> Vec<Found> {
        let mut found = Vec::new();
        for r in self.records {
            match read(&r) {
                Some(f) => found.push(Found { asked: self.asked.as_ref() == Some(&r), ..f }),
                // left where it is, and not tried again
                None => {
                    log::warn!("recovery data that couldn't be read");
                    let _ = rename_soon(&r, &r.with_extension("unread"));
                }
            }
        }
        found
    }
}

fn record_path(folder: &Path, run: &str, doc: u64) -> PathBuf {
    folder.join(format!("{run}_{doc}.{RECORD}"))
}

fn data_path(folder: &Path, run: &str, doc: u64, kind: FileKind) -> PathBuf {
    folder.join(format!("{run}_{doc}.{}", kind.extension()))
}

fn remove(folder: &Path, run: &str, doc: u64) {
    // the record first: data without one is nothing to anyone
    let _ = std::fs::remove_file(record_path(folder, run, doc));
    for kind in [FileKind::Clip, FileKind::Project] {
        let _ = std::fs::remove_file(data_path(folder, run, doc, kind));
    }
}

/// `u`'s data and record written into `folder`.
fn write(folder: &Path, run: &str, u: &Unsaved) -> std::io::Result<()> {
    // a .clip while it keeps everything; else a project, which keeps all of this app's own
    let whole = u.format == FileKind::Clip && clip::losses::losses(&u.document).is_empty();
    let (kind, other) = if whole { (FileKind::Clip, FileKind::Project) } else { (FileKind::Project, FileKind::Clip) };
    let bytes = match kind {
        FileKind::Clip => clip::write(&u.document, u.chosen),
        _ => files::project_bytes(&u.document, u.chosen),
    };
    let bytes = crate::whole(bytes).map_err(std::io::Error::other)?;
    write_whole(&data_path(folder, run, u.doc, kind), &bytes)?;
    let record = json!({
        "name": u.name,
        "format": u.format.extension(),
        "data": kind.extension(),
        "whole": whole || u.format == FileKind::Project,
        "location": u.location,
        "seen": u.seen.as_ref().map(Seen::to_json),
    });
    write_whole(&record_path(folder, run, u.doc), record.to_string().as_bytes())?;
    let _ = std::fs::remove_file(data_path(folder, run, u.doc, other));
    Ok(())
}

fn kind_named(extension: &str) -> FileKind {
    if extension == FileKind::Clip.extension() { FileKind::Clip } else { FileKind::Project }
}

/// The document a record tells of, its data read.
fn read(record: &Path) -> Option<Found> {
    let v: Value = serde_json::from_slice(&std::fs::read(record).ok()?).ok()?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
    let kind = kind_named(&text("data")?);
    let data = record.with_extension(kind.extension());
    let bytes = std::fs::read(&data).ok()?;
    let (document, chosen) = match kind {
        FileKind::Clip => clip::read_from(&Arc::new(bytes)).ok().map(|(d, chosen, _)| (d, chosen))?,
        _ => files::read_project(&bytes).ok()?,
    };
    Some(Found {
        record: record.to_owned(),
        data,
        name: text("name").unwrap_or_default(),
        format: kind_named(&text("format").unwrap_or_default()),
        location: text("location"),
        seen: v.get("seen").and_then(Seen::from_json),
        whole: v.get("whole").and_then(Value::as_bool).unwrap_or(false),
        asked: false,
        document,
        chosen,
    })
}

impl Recovery {
    /// Keeps its data in the settings folder `settings` from now on; gives what runs that stopped left
    /// there (one still open keeps its own). Documents that stop the app each time they are opened don't
    /// keep it from starting: they are passed over once after two such starts.
    pub fn begin(&mut self, settings: &Path) -> Left {
        let folder = settings.join(FOLDER);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        self.run = format!("{now:x}-{:x}", std::process::id());
        let mut records = Vec::new();
        let mut open: HashMap<String, bool> = HashMap::new();
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(run) = name.strip_suffix(&format!(".{LOCK}")) {
                open.entry(run.to_owned()).or_insert_with(|| running(&folder, run));
            }
            if let Some((run, _)) = name.strip_suffix(&format!(".{RECORD}")).and_then(|n| n.rsplit_once('_'))
                && !*open.entry(run.to_owned()).or_insert_with(|| running(&folder, run))
            {
                records.push(path);
            }
        }
        records.sort();
        let mut asked = None;
        for (run, _) in open.iter().filter(|(_, open)| !**open) {
            let _ = std::fs::remove_file(folder.join(format!("{run}.{LOCK}")));
            let mark = folder.join(format!("{run}.{ASKED}"));
            if let Some(doc) = std::fs::read_to_string(&mark).ok().and_then(|n| n.trim().parse::<u64>().ok()) {
                asked = Some(record_path(&folder, run, doc));
            }
            let _ = std::fs::remove_file(mark);
        }
        let marker = folder.join(OPENING);
        self.folder = Some(folder);
        if records.is_empty() {
            return Left::default();
        }
        let before = std::fs::read_to_string(&marker).ok().and_then(|n| n.trim().parse::<u32>().ok()).unwrap_or(0);
        if before >= MOST_OPENINGS {
            log::warn!("{} documents not opened: the app stopped {before} times as they were", records.len());
            let _ = std::fs::remove_file(&marker);
            return Left { passed_over: records.len(), ..Left::default() };
        }
        self.opening = std::fs::write(&marker, (before + 1).to_string()).is_ok();
        Left { records, asked, passed_over: 0 }
    }

    /// The app lasted with what was left open again: the next start opens what it finds.
    pub fn settled(&mut self) {
        if std::mem::take(&mut self.opening)
            && let Some(folder) = &self.folder
        {
            let _ = std::fs::remove_file(folder.join(OPENING));
        }
    }

    /// The seconds between two keepings, `minutes` asked: more where writing the data takes long.
    pub fn every(&self, minutes: u32) -> f64 {
        (f64::from(minutes) * 60.0).max(self.state.lock().took * REST)
    }

    /// Document `doc`, as it is after `edits` edits, is what `found` held: its files are this run's now.
    pub fn take_over(&mut self, found: &Found, doc: u64, edits: u64) {
        let Some(folder) = self.folder.clone().filter(|_| self.hold()) else { return };
        let data =
            folder.join(format!("{}_{doc}", self.run)).with_extension(found.data.extension().unwrap_or_default());
        let moved = rename_soon(&found.data, &data)
            .and_then(|()| rename_soon(&found.record, &record_path(&folder, &self.run, doc)));
        match moved {
            Ok(()) => {
                self.state.lock().kept.insert(doc, edits);
            }
            Err(e) => log::warn!("taking recovery data over: {e}"),
        }
    }

    /// This run's lock taken (its folder made) before it keeps anything; whether it is held.
    fn hold(&mut self) -> bool {
        let Some(folder) = &self.folder else { return false };
        if self.lock.is_none() {
            let made = std::fs::create_dir_all(folder)
                .and_then(|()| std::fs::File::create(folder.join(format!("{}.{LOCK}", self.run))))
                .and_then(|f| f.lock().map(|()| f));
            match made {
                Ok(f) => self.lock = Some(f),
                Err(e) => {
                    log::warn!("recovery data can't be kept: {e}");
                    self.folder = None;
                }
            }
        }
        self.lock.is_some()
    }

    /// Whether the system's window is picking a place for document `doc` now, as the app goes to the
    /// background: the next start knows which it was, should the system stop the app there.
    pub fn asking(&self, doc: Option<u64>) {
        let Some(folder) = self.folder.as_ref().filter(|_| self.lock.is_some()) else { return };
        let mark = folder.join(format!("{}.{ASKED}", self.run));
        match doc {
            Some(doc) => {
                if let Err(e) = std::fs::write(mark, doc.to_string()) {
                    log::warn!("what is being saved can't be kept: {e}");
                }
            }
            None => {
                let _ = std::fs::remove_file(mark);
            }
        }
    }

    /// Whether it keeps anything (the settings folder is known, the app isn't closing).
    pub fn on(&self) -> bool {
        self.folder.is_some() && !self.closed
    }

    /// Whether document `doc` after `edits` edits isn't kept yet: once nothing is being written, or
    /// `at_once` (it is written next then).
    pub fn wants(&self, doc: u64, edits: u64, at_once: bool) -> bool {
        let st = self.state.lock();
        (at_once || !st.writing) && st.kept.get(&doc) != Some(&edits) && st.on_way.get(&doc) != Some(&edits)
    }

    /// Keeps `unsaved`, on a thread of its own; after what is being written, where something is.
    pub fn keep(&mut self, unsaved: Vec<Unsaved>) {
        if unsaved.is_empty() || !self.on() || !self.hold() {
            return;
        }
        {
            let mut st = self.state.lock();
            if st.writing {
                st.next = Some(unsaved);
                return;
            }
            st.writing = true;
            st.on_way = unsaved.iter().map(|u| (u.doc, u.edits)).collect();
        }
        let Some(folder) = self.folder.clone() else { return };
        let (run, state) = (self.run.clone(), self.state.clone());
        let work = move || {
            let mut now = unsaved;
            loop {
                let began = std::time::Instant::now();
                for u in &now {
                    let written = write(&folder, &run, u);
                    let mut st = state.lock();
                    if st.gone.contains(&u.doc) {
                        drop(st);
                        remove(&folder, &run, u.doc);
                        continue;
                    }
                    match written {
                        Ok(()) => {
                            st.kept.insert(u.doc, u.edits);
                            (st.failed, st.told) = (None, false);
                        }
                        Err(e) => {
                            log::warn!("keeping recovery data: {e}");
                            let full = e.kind() == std::io::ErrorKind::StorageFull;
                            st.failed = Some(if full { "the storage is full".to_owned() } else { e.to_string() });
                        }
                    }
                }
                let mut st = state.lock();
                st.took = began.elapsed().as_secs_f64();
                st.gone.clear();
                let Some(next) = st.next.take() else {
                    st.on_way.clear();
                    st.writing = false;
                    return;
                };
                st.on_way = next.iter().map(|u| (u.doc, u.edits)).collect();
                now = next;
            }
        };
        match std::thread::Builder::new().name("recovery".into()).spawn(work) {
            Ok(t) => self.thread = Some(t),
            Err(e) => {
                log::warn!("recovery data's thread: {e}");
                self.state.lock().writing = false;
            }
        }
    }

    /// Why what isn't saved can't be kept, once until it can be again: to be told.
    pub fn trouble(&mut self) -> Option<String> {
        let mut st = self.state.lock();
        let why = st.failed.clone().filter(|_| !st.told)?;
        st.told = true;
        Some(why)
    }

    /// The documents still not saved are those `left` says: the others' files go.
    pub fn let_go(&mut self, left: impl Fn(u64) -> bool) {
        let Some(folder) = &self.folder else { return };
        let mut st = self.state.lock();
        let gone: Vec<u64> = st.kept.keys().copied().filter(|d| !left(*d)).collect();
        for d in gone {
            st.kept.remove(&d);
            if st.writing {
                st.gone.push(d);
            }
            remove(folder, &self.run, d);
        }
    }

    /// The app closes as it should, what isn't saved let go by the user: nothing of this run stays.
    pub fn close(&mut self) {
        self.wait();
        self.settled();
        self.let_go(|_| false);
        self.asking(None);
        self.closed = true;
        if let Some(folder) = self.folder.as_ref().filter(|_| self.lock.take().is_some()) {
            let _ = std::fs::remove_file(folder.join(format!("{}.{LOCK}", self.run)));
            // (gone with the last run's files)
            let _ = std::fs::remove_dir(folder);
        }
    }

    /// Tells whether nothing is being written any more, to be asked without the session held.
    pub fn written(&self) -> impl Fn() -> bool + use<> {
        let state = Arc::clone(&self.state);
        move || !state.lock().writing
    }

    /// Whether document `doc` is kept as it is after `edits` edits: written, not on its way.
    pub fn has(&self, doc: u64, edits: u64) -> bool {
        self.state.lock().kept.get(&doc) == Some(&edits)
    }

    /// Waits for what is being written.
    pub fn wait(&mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Whether `run`, which left files in `folder`, is still open: its lock is held.
fn running(folder: &Path, run: &str) -> bool {
    std::fs::File::open(folder.join(format!("{run}.{LOCK}"))).is_ok_and(|f| f.try_lock().is_err())
}

#[cfg(test)]
mod tests {
    use crate::touch::{Phase, PointerEvent, PointerKind};
    use crate::ui::{Action, Dialog, FileKind};
    use crate::{FileCheck, Session, UiRequest, clip};
    use craftstudiopaint_engine::document::Document;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("craftstudiopaint-recovery-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn session(dir: &std::path::Path) -> std::sync::Arc<Session> {
        let s = Session::new();
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        s
    }

    /// The files kept in the recovery folder, locks apart.
    fn kept(dir: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir.join(super::FOLDER))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| !n.ends_with(".lock") && n != super::OPENING)
            .collect();
        names.sort();
        names
    }

    fn names(s: &Session) -> Vec<String> {
        s.with_ui(|ui, _, _| ui.doc_names().0)
    }

    /// Two documents open beside the app's first, each changed: a .clip from another app and a new
    /// one; kept as the app goes to the background.
    fn left(dir: &std::path::Path) -> (std::sync::Arc<Session>, Vec<u8>) {
        let s = session(dir);
        let file = clip::keep_tests::from_elsewhere();
        s.file_time(Some(100));
        assert!(s.open_file_at("Page.clip".into(), "C:/art/Page.clip".into(), file.clone()));
        s.with_editor(|e| {
            e.add_layer();
            e.rename_layer("Ours");
        });
        s.with_ui(|ui, e, _| {
            ui.add_doc(e, Document::new(80, 60, 72), "Sketch", false, None, FileKind::Project);
            e.add_layer();
        });
        s.keep_settings();
        s.finish_recovery();
        assert_eq!(kept(dir).len(), 4, "{:?}", kept(dir));
        (s, file)
    }

    #[test]
    fn what_wasnt_saved_when_the_app_stopped_is_open_again_at_the_next_start() {
        let dir = folder("stopped");
        let (s, file) = left(&dir);
        // another window open at the same time leaves them alone
        let beside = session(&dir);
        assert_eq!(names(&beside).len(), 1);
        drop(beside);
        // stopped without closing: both come back, as they were, not saved
        drop(s);
        let s = session(&dir);
        assert_eq!(names(&s)[1..], ["Page".to_owned(), "Sketch".to_owned()]);
        s.with_ui(|ui, e, _| {
            assert!(ui.doc_unsaved(e, 1) && ui.doc_unsaved(e, 2) && !ui.doc_unsaved(e, 0));
            assert!(matches!(&ui.dialog, Some(Dialog::Message(m)) if m.starts_with("2 documents weren't saved")));
            ui.dialog = None;
            assert_eq!(e.document().size(), (80, 60));
            ui.switch_doc(e, 1);
            assert!(e.document().all().iter().any(|l| l.name == "Ours"));
            // nothing of the other app's file is gone: it can go back over it
            assert!(clip::losses::losses(e.document()).is_empty() && e.document().kept.is_some());
        });
        s.with_ui(|ui, e, t| ui.act(e, t, Action::Save));
        let asked = s.take_requests();
        assert!(
            matches!(&asked[..], [UiRequest::Save { ask: false, location: Some(l), kind: FileKind::Clip, .. }] if l == "C:/art/Page.clip")
        );
        // as the file was when it was opened, before the app stopped
        let size = Some(file.len() as u64);
        assert_eq!(s.changed_outside(String::new(), size, Some(100)), FileCheck::Same);
        assert_eq!(s.changed_outside(String::new(), size, Some(101)), FileCheck::Read);
        assert!(!s.looked_at(String::new(), file));
        // saved: its data goes, the other's stays
        s.file_bytes(FileKind::Clip).unwrap();
        s.saved_at("Page.clip".into(), "C:/art/Page.clip".into(), FileKind::Clip);
        assert_eq!(kept(&dir).len(), 2);
        // and an app that stops again gives that one back once more
        drop(s);
        let s = session(&dir);
        assert_eq!(names(&s)[1..], ["Sketch".to_owned()]);
        // closing as it should, what isn't saved let go: nothing comes back
        s.with_ui(|ui, e, t| ui.act(e, t, Action::QuitDiscard));
        assert_eq!(s.take_requests(), [UiRequest::Quit]);
        s.keep_settings();
        drop(s);
        assert!(kept(&dir).is_empty());
        assert_eq!(names(&session(&dir)).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_save_cut_short_while_its_place_was_picked_goes_on_at_the_next_start() {
        let dir = folder("asked");
        let (s, _) = left(&dir);
        // (both are kept already: the mark is made all the same)
        s.with_ui(|ui, e, t| ui.act(e, t, Action::SaveAs));
        assert!(matches!(&s.take_requests()[..], [UiRequest::Save { ask: true, .. }]));
        s.keep_settings();
        s.finish_recovery();
        assert_eq!(kept(&dir).len(), 5, "{:?}", kept(&dir));
        drop(s);
        let s = session(&dir);
        let doc = s.resumed_save().expect("the document is known");
        assert_eq!((doc, s.resumed_save()), (s.asked_document(), None));
        s.with_ui(|ui, e, _| {
            assert_eq!(ui.shown_document(), doc);
            assert_eq!((ui.name.as_str(), e.document().size()), ("Sketch", (80, 60)));
        });
        assert_eq!(kept(&dir).len(), 4, "{:?}", kept(&dir));
        drop(s);
        // stopped with no place being picked: nothing goes on
        let s = session(&dir);
        assert_eq!(names(&s).len(), 3);
        assert_eq!(s.resumed_save(), None);
        s.with_ui(|ui, _, _| ui.dialog = None);
        s.with_ui(|ui, e, t| ui.act(e, t, Action::QuitDiscard));
        s.take_requests();
        drop(s);

        // the only document: once it is saved there is nothing to tell of it
        let s = session(&dir);
        s.with_ui(|ui, e, t| {
            ui.add_doc(e, Document::new(80, 60, 72), "Sketch", false, None, FileKind::Project);
            e.add_layer();
            ui.act(e, t, Action::SaveAs);
        });
        s.take_requests();
        s.keep_settings();
        s.finish_recovery();
        drop(s);
        let s = session(&dir);
        let told = |s: &Session| s.with_ui(|ui, _, _| matches!(&ui.dialog, Some(Dialog::Message(_))));
        assert!(told(&s) && s.resumed_save().is_some());
        s.file_bytes(FileKind::Project).unwrap();
        s.saved_at("Sketch.craft".into(), "content://files/3".into(), FileKind::Project);
        assert!(!told(&s) && !s.unsaved());
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_was_kept_stays_when_a_part_of_the_picture_is_lost() {
        let dir = folder("part-lost");
        let mut u = super::Unsaved {
            doc: 1,
            edits: 1,
            document: Document::new(64, 64, 72),
            chosen: 1,
            name: "Page".into(),
            format: FileKind::Project,
            location: None,
            seen: None,
        };
        super::write(&dir, "run", &u).unwrap();
        let kept = || std::fs::read(super::data_path(&dir, "run", 1, FileKind::Project)).unwrap();
        let before = kept();
        u.document = Document::new(128, 64, 72);
        crate::tests::LOST.set(1);
        let why = super::write(&dir, "run", &u).unwrap_err().to_string();
        crate::tests::LOST.set(0);
        assert!(why.contains(crate::DAMAGED_TEXT) && kept() == before);
        super::write(&dir, "run", &u).unwrap();
        assert!(kept() != before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn it_is_kept_after_the_minutes_asked_or_each_step_and_not_when_turned_off() {
        let dir = folder("minutes");
        let s = session(&dir);
        let step = |s: &Session| {
            s.with_editor(|e| e.add_layer());
        };
        let settle = |s: &Session| {
            s.finish_recovery();
            kept(&dir).len()
        };
        step(&s);
        assert_eq!(settle(&s), 0, "two minutes first");
        let wake = s.ui_wake_after();
        assert!((0.0..=120.0).contains(&wake) && wake > 100.0, "{wake}");
        s.look_at_recovery(110.0);
        assert_eq!(settle(&s), 0);
        s.look_at_recovery(121.0);
        assert_eq!(settle(&s), 2);
        // nothing new: nothing to wait for; a step, and the minutes start again
        assert!(s.ui_wake_after() < 0.0);
        step(&s);
        assert!(s.ui_wake_after() > 100.0);
        // after each step
        let set = |s: &Session, change: &dyn Fn(&mut crate::prefs_more::More)| {
            s.with_editor(|e| {
                let mut p = e.prefs().clone();
                change(&mut p.more);
                e.set_prefs(p);
            });
        };
        set(&s, &|m| m.recovery_each = true);
        step(&s);
        s.finish_recovery();
        step(&s);
        s.finish_recovery();
        assert!(s.ui_wake_after() < 0.0, "all of it is kept");
        // turned off: what was kept goes
        set(&s, &|m| m.recovery = false);
        step(&s);
        assert_eq!(settle(&s), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_device_short_of_memory_or_a_lost_gpu_has_what_isnt_saved_kept_at_once() {
        let dir = folder("memory");
        let s = session(&dir);
        let files = |s: &Session| {
            s.finish_recovery();
            kept(&dir).len()
        };
        s.with_editor(|e| e.add_layer());
        s.mind_memory(false);
        assert_eq!(files(&s), 0, "in some minutes");
        s.mind_memory(true);
        assert_eq!(files(&s), 2);
        let written =
            || std::fs::read_dir(dir.join(super::FOLDER)).unwrap().flatten().map(|e| e.metadata().unwrap().len()).max();
        let was = written();
        // told again at once: not written over and over
        s.with_editor(|e| {
            (0..40).for_each(|_| {
                e.add_layer();
            })
        });
        s.mind_memory(true);
        s.finish_recovery();
        assert_eq!(written(), was);
        s.keep_recovery();
        s.finish_recovery();
        assert!(written() > was);
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The system ending the app: every open document not saved is kept with what a pen still down drew,
    /// their own files as they were.
    #[test]
    fn what_isnt_saved_is_all_kept_as_the_system_ends_the_app() {
        let dir = folder("ends");
        let art = dir.join("Page.craft");
        let file = Session::with_canvas(64, 48, 72).file_bytes(FileKind::Project).unwrap();
        std::fs::write(&art, &file).unwrap();
        let s = session(&dir);
        s.set_viewport(1280.0, 800.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        assert!(s.keep_as_it_ends(), "nothing to lose");
        assert!(kept(&dir).is_empty());
        assert!(s.open_file_at("Page.craft".into(), art.to_string_lossy().into_owned(), file.clone()));
        s.with_editor(|e| {
            e.add_layer();
            e.rename_layer("Ours");
        });
        s.with_ui(|ui, e, _| {
            ui.add_doc(e, Document::new(900, 700, 72), "Sketch", false, None, FileKind::Project);
        });
        // straight into the canvas: a stroke under way, its pen still down
        s.with(|st| {
            for (phase, x) in [(Phase::Down, 600.0), (Phase::Move, 640.0), (Phase::Move, 700.0)] {
                let ev = PointerEvent::new(1, phase, PointerKind::Pen, x, 400.0, 0.8, 0.0, 0.0);
                st.touches.handle(&mut st.editor, ev);
            }
        });
        assert!(s.with_editor(|e| e.stroking()));
        // (left for another window meanwhile, nothing is kept: the stroke goes on)
        s.keep_settings();
        s.finish_recovery();
        assert!(kept(&dir).is_empty());
        assert!(s.keep_as_it_ends());
        assert_eq!(kept(&dir).len(), 4, "written by then: {:?}", kept(&dir));
        assert_eq!(std::fs::read(&art).unwrap(), file, "the person's own file");
        drop(s);
        let s = session(&dir);
        assert_eq!(names(&s)[1..], ["Page".to_owned(), "Sketch".to_owned()]);
        s.with_ui(|ui, e, _| {
            assert!(ui.doc_unsaved(e, 1) && ui.doc_unsaved(e, 2));
            assert!(e.document().layers.iter().any(|l| !l.pixels.is_clear()), "the stroke");
            ui.dialog = None;
            ui.switch_doc(e, 1);
            assert!(e.document().all().iter().any(|l| l.name == "Ours"));
        });
        // told not to keep any, it says so
        s.with_editor(|e| {
            let mut p = e.prefs().clone();
            p.more.recovery = false;
            e.set_prefs(p);
        });
        assert!(!s.keep_as_it_ends() && kept(&dir).is_empty());
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The storage full, or the folder not to be written: told once, not at each try, and again only after it
    /// worked in between.
    #[test]
    fn recovery_data_that_cant_be_written_is_told_once() {
        let dir = folder("full");
        let s = session(&dir);
        let told = |s: &Session| {
            s.finish_recovery();
            s.with(|st| st.mind_recovery(1.0, false));
            s.with_ui(|ui, _, _| match ui.dialog.take() {
                Some(Dialog::Message(m)) => Some(m),
                _ => None,
            })
        };
        let change = |s: &Session| {
            s.with_editor(|e| e.add_layer());
            s.keep_recovery();
        };
        change(&s);
        assert_eq!((told(&s), kept(&dir).len()), (None, 2));
        // where the data goes there is a folder in the way
        for n in kept(&dir) {
            let path = dir.join(super::FOLDER).join(n);
            std::fs::remove_file(&path).unwrap();
            std::fs::create_dir_all(path.join("in the way")).unwrap();
        }
        change(&s);
        let why = told(&s).expect("told");
        assert!(why.starts_with("What isn't saved can't be kept"), "{why}");
        change(&s);
        assert_eq!(told(&s), None, "once");
        for n in kept(&dir) {
            std::fs::remove_dir_all(dir.join(super::FOLDER).join(n)).unwrap();
        }
        change(&s);
        assert_eq!((told(&s), kept(&dir).len()), (None, 2));
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
