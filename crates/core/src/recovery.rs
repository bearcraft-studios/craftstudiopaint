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

use crate::saving::write_whole;
use crate::ui::{FileKind, Seen};
use crate::{clip, files};

/// The folder in the settings folder, and what a run's lock and a document's record are called.
const FOLDER: &str = "recovery";
const LOCK: &str = "lock";
const RECORD: &str = "json";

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
    pub document: Document,
    pub chosen: LayerId,
}

/// What of each document is kept (its number, its edits then), and whether more is on its way there.
#[derive(Default)]
struct State {
    kept: HashMap<u64, u64>,
    writing: bool,
    /// Let go while it was written: gone once that is done.
    gone: Vec<u64>,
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
        document,
        chosen,
    })
}

impl Recovery {
    /// Keeps its data in the settings folder `settings` from now on; gives what runs that stopped left
    /// there (one still open keeps its own).
    pub fn start(&mut self, settings: &Path) -> Vec<Found> {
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
        let mut found = Vec::new();
        for r in records {
            match read(&r) {
                Some(f) => found.push(f),
                // left where it is, and not tried again
                None => {
                    log::warn!("recovery data that couldn't be read");
                    let _ = std::fs::rename(&r, r.with_extension("unread"));
                }
            }
        }
        for (run, _) in open.iter().filter(|(_, open)| !**open) {
            let _ = std::fs::remove_file(folder.join(format!("{run}.{LOCK}")));
        }
        self.folder = Some(folder);
        found
    }

    /// Document `doc`, as it is after `edits` edits, is what `found` held: its files are this run's now.
    pub fn take_over(&mut self, found: &Found, doc: u64, edits: u64) {
        let Some(folder) = self.folder.clone().filter(|_| self.hold()) else { return };
        let data =
            folder.join(format!("{}_{doc}", self.run)).with_extension(found.data.extension().unwrap_or_default());
        let moved = std::fs::rename(&found.data, data)
            .and_then(|()| std::fs::rename(&found.record, record_path(&folder, &self.run, doc)));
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

    /// Whether it keeps anything (the settings folder is known, the app isn't closing).
    pub fn on(&self) -> bool {
        self.folder.is_some() && !self.closed
    }

    /// Whether document `doc` after `edits` edits isn't kept yet, and nothing is being written.
    pub fn wants(&self, doc: u64, edits: u64) -> bool {
        let st = self.state.lock();
        !st.writing && st.kept.get(&doc) != Some(&edits)
    }

    /// Keeps `unsaved`, on a thread of its own.
    pub fn keep(&mut self, unsaved: Vec<Unsaved>) {
        if unsaved.is_empty() || !self.on() || !self.hold() || std::mem::replace(&mut self.state.lock().writing, true) {
            return;
        }
        let Some(folder) = self.folder.clone() else { return };
        let (run, state) = (self.run.clone(), self.state.clone());
        let work = move || {
            for u in &unsaved {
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
                    }
                    Err(e) => log::warn!("keeping recovery data: {e}"),
                }
            }
            let mut st = state.lock();
            st.writing = false;
            st.gone.clear();
        };
        match std::thread::Builder::new().name("recovery".into()).spawn(work) {
            Ok(t) => self.thread = Some(t),
            Err(e) => {
                log::warn!("recovery data's thread: {e}");
                self.state.lock().writing = false;
            }
        }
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
        self.let_go(|_| false);
        self.closed = true;
        if let Some(folder) = self.folder.as_ref().filter(|_| self.lock.take().is_some()) {
            let _ = std::fs::remove_file(folder.join(format!("{}.{LOCK}", self.run)));
            // (gone with the last run's files)
            let _ = std::fs::remove_dir(folder);
        }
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
            .filter(|n| !n.ends_with(".lock"))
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
        assert_eq!(settle(&s), 0, "fifteen minutes first");
        let wake = s.ui_wake_after();
        assert!((0.0..=900.0).contains(&wake) && wake > 800.0, "{wake}");
        s.look_at_recovery(899.0);
        assert_eq!(settle(&s), 0);
        s.look_at_recovery(901.0);
        assert_eq!(settle(&s), 2);
        // nothing new: nothing to wait for; a step, and the minutes start again
        assert!(s.ui_wake_after() < 0.0);
        step(&s);
        assert!(s.ui_wake_after() > 800.0);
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
}
