//! The files the core asks for, read, written and made on a thread of their own, one after another as
//! asked, so that a large one doesn't hold the window up: the core tells of them on the canvas
//! meanwhile. The system's file dialogs run on the window's thread, which they need.

use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, mpsc};

use craftstudiopaint_core::applog::stall;
use craftstudiopaint_core::{FileCheck, FileKind, Session, SessionError, UiRequest};

use crate::ui::UiState;

type Work = Box<dyn FnOnce(&Session) + Send>;
/// Whether a file is being written (else read), and where it is, as the core is told of it.
type What = (bool, String);

/// A piece of the thread's work, what the core is told of it and the session it is for.
type Job = (Arc<Session>, Option<What>, Work);
type Wake = Box<dyn Fn() + Send>;

/// The files on their way.
#[derive(Default)]
pub struct Files {
    /// The thread's work to come (none: not started yet).
    queue: Option<mpsc::Sender<Job>>,
    /// What is done, for the core to be told.
    done: Arc<Mutex<Vec<What>>>,
    /// Wakes the window: something is done.
    wake: Arc<Mutex<Option<Wake>>>,
}

impl Files {
    /// `wake` is called from the thread each time a file is done.
    pub fn wake_with(&mut self, wake: impl Fn() + Send + 'static) {
        *self.wake.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(wake));
    }

    /// Wakes the window, from any thread.
    fn waker(&self) -> impl Fn() + Send + use<> {
        let wake = Arc::clone(&self.wake);
        move || {
            if let Some(wake) = &*wake.lock().unwrap_or_else(PoisonError::into_inner) {
                wake();
            }
        }
    }

    /// Does `work` after what was asked before it; the core tells of `what` until then.
    fn run(&mut self, session: &Arc<Session>, what: Option<What>, work: impl FnOnce(&Session) + Send + 'static) {
        // (one told of already is done all the same: the core waits for its answer)
        let what = what.filter(|(saving, place)| session.file_begins(*saving, place.clone()));
        self.send(session, what, Box::new(work));
    }

    /// [`Files::run`], but nothing when just that is under way already.
    fn run_once(&mut self, session: &Arc<Session>, what: What, work: impl FnOnce(&Session) + Send + 'static) {
        if session.file_begins(what.0, what.1.clone()) {
            self.send(session, Some(what), Box::new(work));
        }
    }

    fn send(&mut self, session: &Arc<Session>, what: Option<What>, work: Work) {
        let job = (Arc::clone(session), what, work);
        let queue = match self.queue.take() {
            Some(q) => Some(q),
            None => self.thread(),
        };
        let unsent = match &queue {
            Some(q) => q.send(job).err().map(|e| e.0),
            None => Some(job),
        };
        self.queue = queue;
        // no thread to be had: done here
        if let Some(job) = unsent {
            do_one(job, &self.done);
        }
    }

    /// The thread the files are read and written on.
    fn thread(&self) -> Option<mpsc::Sender<Job>> {
        let (queue, jobs) = mpsc::channel();
        let (done, wake) = (Arc::clone(&self.done), Arc::clone(&self.wake));
        let thread = std::thread::Builder::new().name("files".into()).spawn(move || {
            for job in jobs {
                do_one(job, &done);
                if let Some(wake) = &*wake.lock().unwrap_or_else(PoisonError::into_inner) {
                    wake();
                }
            }
        });
        thread.inspect_err(|e| log::warn!("no thread for the files: {e}")).ok().map(|_| queue)
    }

    /// Tells the core of what is done.
    fn tell_done(&mut self, session: &Session) {
        let done = std::mem::take(&mut *self.done.lock().unwrap_or_else(PoisonError::into_inner));
        for (saving, place) in done {
            session.file_ends(saving, place);
        }
    }

    /// The rest of the app's start, before any other file: the brushes brought in, and what an earlier run
    /// left unsaved.
    pub fn start(&mut self, session: &Arc<Session>) {
        self.run(session, None, |s| {
            s.use_kept_tools();
            s.open_left();
        });
    }

    /// Opens the file at `path` beside the documents open.
    pub fn open(&mut self, session: &Arc<Session>, path: PathBuf) {
        self.run_once(session, (false, place(&path)), move |s| open_path(s, &path));
    }

    /// Takes a file dropped on the window.
    pub fn take_dropped(&mut self, session: &Arc<Session>, path: PathBuf) {
        self.run_once(session, (false, place(&path)), move |s| drop_path(s, &path));
    }

    /// Reads the file at `path` and hands it, by its name, to `then`.
    fn read(
        &mut self,
        session: &Arc<Session>,
        path: PathBuf,
        then: impl FnOnce(&Session, String, Vec<u8>) + Send + 'static,
    ) {
        self.run(session, Some((false, place(&path))), move |s| match std::fs::read(&path) {
            Ok(bytes) => then(s, file_name(&path), bytes),
            Err(e) => s.tell(format!("{} couldn't be read: {e}", file_name(&path))),
        });
    }

    /// Writes `bytes`, taken already, to the file at `path`.
    fn write(&mut self, session: &Arc<Session>, path: PathBuf, bytes: Result<Vec<u8>, SessionError>) {
        self.run(session, Some((true, place(&path))), move |s| {
            write_or_tell(s, &path, bytes);
        });
    }
}

/// Does one piece of the thread's work: one that falls over leaves the others to be done.
fn do_one((session, what, work): Job, done: &Mutex<Vec<What>>) {
    if std::panic::catch_unwind(AssertUnwindSafe(|| work(&session))).is_err() {
        session.tell("Something went wrong with a file: it wasn't opened or saved.".to_owned());
    }
    done.lock().unwrap_or_else(PoisonError::into_inner).extend(what);
}

/// A path as the core keeps it.
fn place(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Writes `bytes` to the file at `path`, or tells why not; whether it was.
fn write_or_tell(session: &Session, path: &Path, bytes: Result<Vec<u8>, SessionError>) -> bool {
    let failed = match bytes {
        Ok(bytes) => match write_whole(path, &bytes) {
            Ok(()) => return true,
            Err(e) => format!("{} couldn't be saved: {e}", file_name(path)),
        },
        Err(e) => e.to_string(),
    };
    session.tell(failed);
    false
}

/// A batch export's file.
fn save_in_folder(session: &Session, path: &Path, kind: FileKind) {
    let ok = write_or_tell(session, path, session.file_bytes(kind));
    session.saved_in_folder(ok);
}

/// A work's file, `name` in its folder.
fn write_in_folder(session: &Session, path: &Path, name: String) {
    if changed_outside(session, path, Own::Work(&name)) {
        return;
    }
    let ok = match session.folder_bytes(name.clone()) {
        Ok(bytes) => {
            let made = path.parent().map_or(Ok(()), std::fs::create_dir_all);
            match made.and_then(|()| write_document(session, path, &bytes)) {
                Ok(()) => true,
                Err(e) => {
                    session.tell(format!("{} couldn't be saved: {e}", file_name(path)));
                    false
                }
            }
        }
        Err(e) => {
            session.tell(e.to_string());
            false
        }
    };
    session.written_in_folder(name, ok);
}

/// What is saved: document `doc` as `kind`, over its `own` file.
struct Saved {
    doc: u64,
    kind: FileKind,
    own: bool,
}

fn save(session: &Session, path: &Path, what: Saved) {
    let Saved { doc, kind, own } = what;
    if own && changed_outside(session, path, Own::Document(doc)) {
        return;
    }
    match session.write_document(doc, kind, path) {
        Ok(()) => {
            session.file_time(std::fs::metadata(path).ok().as_ref().and_then(changed_at));
            session.saved_at(file_name(path), place(path), kind);
        }
        Err(e) => {
            // (its folder gone: the next save asks where)
            let gone = e.kind() == std::io::ErrorKind::NotFound;
            session.save_failed(doc, file_name(path), place(path), e.to_string(), gone);
        }
    }
}

/// Writes `bytes` whole (the core's way: a file beside the target, synced, then over it).
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    craftstudiopaint_core::saving::write_whole(path, bytes)
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `path` as picked for a new file of `kind`, with that kind's ending where the name typed has none (not
/// every system's dialog adds it, and Open lists files by it); as it is over a file that is there.
fn with_ending(path: PathBuf, kind: FileKind) -> PathBuf {
    let name = file_name(&path);
    if name.is_empty() || craftstudiopaint_core::has_ending(&name) || path.exists() {
        return path;
    }
    let ended = path.with_file_name(format!("{name}.{}", kind.extension()));
    if ended.exists() { path } else { ended }
}

/// When the file was last changed, in milliseconds, as the core compares it.
fn changed_at(m: &std::fs::Metadata) -> Option<i64> {
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    i64::try_from(t.as_millis()).ok()
}

/// Reads the file at `path`, the core told when it was last changed (asked before it is read: a change
/// made meanwhile is noticed later).
fn read_file(session: &Session, path: &Path) -> std::io::Result<Vec<u8>> {
    let time = std::fs::metadata(path).ok().as_ref().and_then(changed_at);
    let bytes = std::fs::read(path)?;
    session.file_time(time);
    Ok(bytes)
}

/// Writes one of the user's documents whole, the core told when that was.
fn write_document(session: &Session, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_whole(path, bytes)?;
    session.file_time(std::fs::metadata(path).ok().as_ref().and_then(changed_at));
    Ok(())
}

/// Whose file it is.
#[derive(Clone, Copy)]
enum Own<'a> {
    Document(u64),
    Work(&'a str),
}

/// Whether another program changed the file at `path` (document `doc`'s own, or a work's `name`) since it
/// was read or written here: the core asks what to do then, and it isn't written over.
fn changed_outside(session: &Session, path: &Path, file: Own<'_>) -> bool {
    // (one that is gone is written anew)
    let Ok(m) = std::fs::metadata(path) else { return false };
    let (size, time) = (Some(m.len()), changed_at(&m));
    let check = match file {
        Own::Document(doc) => session.document_changed_outside(doc, size, time),
        Own::Work(name) => session.changed_outside(name.to_owned(), size, time),
    };
    let read = |bytes| match file {
        Own::Document(doc) => session.document_looked_at(doc, bytes),
        Own::Work(name) => session.looked_at(name.to_owned(), bytes),
    };
    match check {
        FileCheck::Same => false,
        FileCheck::Changed => true,
        FileCheck::Read => std::fs::read(path).is_ok_and(read),
    }
}

/// Opens the file at `path` (beside the documents open), read by the core.
fn open_path(session: &Session, path: &Path) {
    session.file_time(std::fs::metadata(path).ok().as_ref().and_then(changed_at));
    session.open_file_from(file_name(path), place(path), place(path));
}

/// Hands a file dropped on the window to the core, which reads it (a sub tool file is brought in,
/// anything else opens beside the documents).
fn drop_path(session: &Session, path: &Path) {
    session.file_time(std::fs::metadata(path).ok().as_ref().and_then(changed_at));
    session.drop_file_from(file_name(path), place(path), place(path));
}

/// Reads the files at `paths` and hands them together to the core's sub tool import (one notice tells
/// what came in); one that can't be read, or is larger than the core takes, is named in it.
fn import_sub_tool_paths(session: &Session, paths: &[PathBuf]) {
    let (mut names, mut files, mut unread) = (Vec::new(), Vec::new(), Vec::new());
    for path in paths {
        let name = file_name(path);
        let large = std::fs::metadata(path).is_ok_and(|m| m.len() > craftstudiopaint_core::SUB_TOOL_FILE_LIMIT);
        if large {
            unread.push(format!("{name}: it is larger than the app takes."));
            continue;
        }
        match std::fs::read(path) {
            Ok(bytes) => {
                names.push(name);
                files.push(bytes);
            }
            Err(e) => unread.push(format!("{name}: it couldn't be read: {e}")),
        }
    }
    session.import_sub_tool_files(names, files, unread);
}

/// Runs what the core asked for: the system's open and save dialogs, leaving.
pub fn requests(session: &Arc<Session>, state: &mut UiState) {
    for r in session.take_requests() {
        // (a system dialog may stand open: the interface isn't stuck meanwhile)
        if !matches!(r, UiRequest::Quit | UiRequest::Window { .. }) {
            stall::at(stall::Doing::Asked);
        }
        match r {
            UiRequest::Quit => state.quit = true,
            // (the tablets' own: never asked here)
            UiRequest::PickPhoto
            | UiRequest::TakePhoto
            | UiRequest::SavePhoto { .. }
            | UiRequest::SharePicture { .. } => {}
            UiRequest::ShareLog => {
                let name = craftstudiopaint_core::applog::shared_log_name();
                let picked = rfd::FileDialog::new().add_filter("Text", &["txt"]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                if !craftstudiopaint_core::applog::write_log_to_share(path.to_string_lossy().into_owned()) {
                    session.tell(craftstudiopaint_core::applog::share_log_failed());
                }
            }
            _ if state.headless => {}
            UiRequest::Window { op } => state.window_ops.push(op),
            UiRequest::Open => {
                // our project files, .clip documents, and pictures made elsewhere
                let ext = FileKind::Project.extension();
                let old = craftstudiopaint_core::old_project_extension();
                let clip = FileKind::Clip.extension();
                let picked = rfd::FileDialog::new()
                    .add_filter(
                        "All supported files",
                        &[ext, old.as_str(), clip, "cmc", "png", "psd", "psb", "jpg", "jpeg", "sut", "sutg", "abr"],
                    )
                    .add_filter(craftstudiopaint_core::APP_NAME, &[ext, old.as_str()])
                    .add_filter(".clip", &[clip])
                    .add_filter("Management file", &["cmc"])
                    .add_filter("PNG", &["png"])
                    .add_filter("JPEG", &["jpg", "jpeg"])
                    .add_filter("Photoshop Document", &["psd"])
                    .add_filter("Photoshop Big Document", &["psb"])
                    .add_filter("Brushes", &["sut", "sutg", "abr", "zip"])
                    // (one saved or sent on without its ending)
                    .add_filter("All files", &["*"])
                    .pick_file();
                let Some(path) = picked else { continue };
                state.files.open(session, path);
            }
            // (a dialog here makes no file: there is none to take back)
            UiRequest::PlaceUnused { .. } => {}
            UiRequest::OpenLocation { location } => state.files.open(session, PathBuf::from(location)),
            UiRequest::ImportSubTool => {
                // the measured filters: all, sub tools, tool groups, Photoshop brushes; several files
                // at once, and a .zip of them, are taken too
                let picked = rfd::FileDialog::new()
                    .add_filter("All supported formats", &["sut", "sutg", "abr", "zip"])
                    .add_filter("Tool file", &["sut"])
                    .add_filter("Tool group file", &["sutg"])
                    .add_filter("Photoshop brush file", &["abr"])
                    .add_filter("Archive of tool files", &["zip"])
                    // (one saved or sent on under another name)
                    .add_filter("All files", &["*"])
                    .pick_files();
                let Some(paths) = picked else { continue };
                let place = paths.first().map(PathBuf::as_path).map(place);
                state.files.run(session, place.map(|p| (false, p)), move |s| import_sub_tool_paths(s, &paths));
            }
            UiRequest::ImportColourSet => {
                let picked = rfd::FileDialog::new()
                    .add_filter("All supported formats", &["cls", "aco"])
                    .add_filter("Color set file", &["cls"])
                    .add_filter("Swatch file", &["aco"])
                    .pick_file();
                let Some(path) = picked else { continue };
                if std::fs::metadata(&path).is_ok_and(|m| m.len() > craftstudiopaint_core::COLOUR_FILE_LIMIT) {
                    session.tell(craftstudiopaint_core::cls::too_large(&file_name(&path)));
                    continue;
                }
                state.files.read(session, path, |s, name, bytes| {
                    s.import_colour_set(name, bytes);
                });
            }
            UiRequest::ExportColourSet { name } => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Color set file", &["cls"])
                    .add_filter("Swatch file", &["aco"])
                    .set_file_name(&name)
                    .save_file();
                let Some(path) = picked else { continue };
                let bytes = session.colour_set_file(file_name(&path));
                state.files.write(session, path, bytes);
            }
            UiRequest::ImportWorkspace => {
                let picked =
                    rfd::FileDialog::new().add_filter("Workspace file", &["craftworkspace", "spws"]).pick_file();
                let Some(path) = picked else { continue };
                if std::fs::metadata(&path).is_ok_and(|m| m.len() > craftstudiopaint_core::WORKSPACE_FILE_LIMIT) {
                    session.tell(format!("{} is larger than a workspace file can be.", file_name(&path)));
                    continue;
                }
                state.files.read(session, path, |s, name, bytes| {
                    s.import_workspace(name, bytes);
                });
            }
            UiRequest::ExportWorkspace { name } => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Workspace file", &["craftworkspace"])
                    .set_file_name(&name)
                    .save_file();
                let Some(path) = picked else { continue };
                let bytes = session.workspace_file(file_name(&path));
                state.files.write(session, path, Ok(bytes));
            }
            UiRequest::ImportAutoActions => {
                let picked =
                    rfd::FileDialog::new().add_filter("Auto action set file", &["craftaction", "laf"]).pick_file();
                let Some(path) = picked else { continue };
                if std::fs::metadata(&path).is_ok_and(|m| m.len() > craftstudiopaint_core::AUTO_ACTION_FILE_LIMIT) {
                    session.tell(format!("{} is larger than an auto action set can be.", file_name(&path)));
                    continue;
                }
                state.files.read(session, path, |s, name, bytes| {
                    s.import_auto_actions(name, bytes);
                });
            }
            UiRequest::ExportAutoActions { name } => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Auto action set file", &["craftaction"])
                    .set_file_name(&name)
                    .save_file();
                let Some(path) = picked else { continue };
                let bytes = session.auto_action_file(file_name(&path));
                state.files.write(session, path, Ok(bytes));
            }
            UiRequest::ExportSubTool { name } => {
                let picked = rfd::FileDialog::new().add_filter("Tool file", &["sut"]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                state.files.write(session, path, session.sub_tool_file());
            }
            UiRequest::ChooseExport { name, kind } => {
                let filter = match kind {
                    FileKind::Png => "PNG",
                    FileKind::Jpeg => "JPEG",
                    FileKind::Bmp => "BMP",
                    FileKind::Tiff => "TIFF",
                    FileKind::Tga => "Targa",
                    FileKind::Webp => "WebP",
                    FileKind::Psb => "Photoshop Big Document",
                    FileKind::Pdf => "PDF",
                    FileKind::Gif => "GIF",
                    FileKind::Apng => "APNG",
                    FileKind::Avi => "AVI",
                    FileKind::WebpAnim => "WebP",
                    _ => "Photoshop Document",
                };
                let picked =
                    rfd::FileDialog::new().add_filter(filter, &[kind.extension()]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                session.export_chosen(file_name(&path), path.to_string_lossy().into_owned(), kind);
            }
            UiRequest::ExportTimelapse { name } => {
                let picked = rfd::FileDialog::new().add_filter("MP4", &["mp4"]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                crate::video::export(session, path, state.files.waker());
            }
            UiRequest::ExportToolGroup { name } => {
                let picked =
                    rfd::FileDialog::new().add_filter("Tool group file", &["sutg"]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                state.files.write(session, path, session.tool_group_file());
            }
            UiRequest::ChooseFolder => {
                let Some(folder) = rfd::FileDialog::new().pick_folder() else {
                    // what waited on it stays undone
                    session.save_cancelled();
                    continue;
                };
                let shown = folder.to_string_lossy().into_owned();
                session.folder_chosen(shown.clone(), shown);
            }
            UiRequest::SaveInFolder { folder, name, kind } => {
                let path = Path::new(&folder).join(&name);
                state.files.run(session, Some((true, place(&path))), move |s| save_in_folder(s, &path, kind));
            }
            UiRequest::WriteInFolder { folder, name } => {
                // (a name may lead with a folder of its own inside the one given: made when missing)
                let path = Path::new(&folder).join(&name);
                state.files.run(session, Some((true, place(&path))), move |s| write_in_folder(s, &path, name));
            }
            UiRequest::ImportPages => {
                let picked = rfd::FileDialog::new()
                    .add_filter("All supported files", &["clip", "png", "psd", "jpg", "jpeg"])
                    .pick_files();
                // (in their order: one after another)
                for path in picked.unwrap_or_default() {
                    state.files.run(session, Some((false, place(&path))), move |s| {
                        s.import_page_from(file_name(&path), place(&path));
                    });
                }
            }
            UiRequest::RemoveInFolder { folder, name } => {
                let path = Path::new(&folder).join(&name);
                // (after the files asked for before it)
                state.files.run(session, None, move |s| {
                    if let Err(e) = std::fs::remove_file(&path)
                        && e.kind() != std::io::ErrorKind::NotFound
                    {
                        s.tell(format!("{} couldn't be removed: {e}", file_name(&path)));
                    }
                });
            }
            UiRequest::ReadPage { work, file, new_tab } => {
                state.files.run(session, None, move |s| s.read_page(work, file, new_tab));
            }
            UiRequest::ReadInFolder { folder, name } => {
                let path = Path::new(&folder).join(&name);
                state.files.run(session, Some((false, place(&path))), move |s| {
                    let bytes = read_file(s, &path).ok();
                    s.read_in_folder(name, bytes);
                });
            }
            UiRequest::ExportSubTools => {
                let Some(folder) = rfd::FileDialog::new().pick_folder() else { continue };
                // (as the group is now: another may be in hand by the time they are written)
                let files: Vec<_> = (0..session.group_sub_tool_count())
                    .map(|i| (folder.join(session.group_sub_tool_name(i)), session.group_sub_tool_bytes(i)))
                    .collect();
                state.files.run(session, Some((true, place(&folder))), move |s| {
                    for (path, bytes) in files {
                        if !write_or_tell(s, &path, bytes) {
                            break;
                        }
                    }
                });
            }
            UiRequest::PasteClipboard { new_document, shown } => {
                // a picture copied in another app; else our own copy
                let image = arboard::Clipboard::new().and_then(|mut c| c.get_image());
                match image {
                    Ok(img) => {
                        let (w, h) = (img.width as u32, img.height as u32);
                        if !session.paste_pixels(w, h, img.bytes.into_owned(), new_document) && !new_document {
                            session.paste_own(shown);
                        }
                    }
                    Err(_) if !new_document => {
                        session.paste_own(shown);
                    }
                    Err(_) => {}
                }
            }
            UiRequest::ClaimClipboard => {
                // our own copy is what pastes now: the system's clipboard lets go of a picture
                if let Ok(mut c) = arboard::Clipboard::new() {
                    let _ = c.clear();
                }
            }
            UiRequest::CopyPicture => {
                // the copy's picture on the system's clipboard for other apps (Paste here still
                // takes our own copy: the session knows its picture)
                if let Some((w, h, rgba)) = session.copied_pixels()
                    && let Ok(mut c) = arboard::Clipboard::new()
                {
                    let _ =
                        c.set_image(arboard::ImageData { width: w as usize, height: h as usize, bytes: rgba.into() });
                }
            }
            UiRequest::OpenPicture | UiRequest::OpenMatchPicture => {
                // the export watermark's picture, or a Color Match source's or the Sub View's (those
                // also a .clip, PSD or PSB document)
                let mut kinds = vec!["png", "jpg", "jpeg", "bmp", "tga", "tif", "tiff", "webp"];
                if matches!(r, UiRequest::OpenMatchPicture) {
                    kinds.extend(["clip", "psd", "psb"]);
                }
                let picked = rfd::FileDialog::new().add_filter("Pictures", &kinds).pick_file();
                let Some(path) = picked else { continue };
                state.files.read(session, path, |s, name, bytes| {
                    s.add_picture(name, bytes);
                });
            }
            UiRequest::Save { name, kind, ask, location } => {
                let known = if ask { None } else { location.map(PathBuf::from) };
                let own = known.is_some() && kind.is_document();
                let doc = session.asked_document();
                let path = match known {
                    Some(p) => p,
                    None => {
                        let filter = match kind {
                            FileKind::Project => craftstudiopaint_core::APP_NAME,
                            FileKind::Png => "PNG",
                            FileKind::Psd => "Photoshop Document",
                            FileKind::Jpeg => "JPEG",
                            FileKind::Bmp => "BMP",
                            FileKind::Tiff => "TIFF",
                            FileKind::Tga => "Targa",
                            FileKind::Webp => "WebP",
                            FileKind::Psb => "Photoshop Big Document",
                            FileKind::Pdf => "PDF",
                            FileKind::Clip => ".clip",
                            FileKind::Gif => "GIF",
                            FileKind::Apng => "APNG",
                            FileKind::Avi => "AVI",
                            FileKind::WebpAnim => "WebP",
                        };
                        let mut dialog =
                            rfd::FileDialog::new().add_filter(filter, &[kind.extension()]).set_file_name(&name);
                        // the document's own formats: either may be chosen
                        if kind == FileKind::Project {
                            dialog = dialog.add_filter(".clip", &[FileKind::Clip.extension()]);
                        } else if kind == FileKind::Clip {
                            dialog =
                                dialog.add_filter(craftstudiopaint_core::APP_NAME, &[FileKind::Project.extension()]);
                        }
                        let Some(p) = dialog.save_file() else {
                            // what waited on this save (a prompt's) stays undone
                            session.save_cancelled();
                            continue;
                        };
                        with_ending(p, kind)
                    }
                };
                // the document saved as either of its formats: the name chosen says which; back to its own
                // file it keeps its format, whatever the file is called
                let kind = kind.written_at(&file_name(&path), !own);
                // a name typed as a .clip's, which would lose something: asked first
                if ask && kind.is_document() && !session.place_chosen(file_name(&path), place(&path), kind) {
                    continue;
                }
                // (the very same being saved already: a second click does nothing)
                let what = (true, place(&path));
                state.files.run_once(session, what, move |s| save(s, &path, Saved { doc, kind, own }));
            }
        }
    }
    // (what goes on with the next file has asked for it by now: the sign stays)
    state.files.tell_done(session);
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_core::{LayoutKind, Shape};
    use std::time::Duration;

    #[test]
    fn a_name_typed_without_an_ending_is_given_one() {
        let dir = std::env::temp_dir().join(format!("csp-ending-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let named = |n: &str| file_name(&with_ending(dir.join(n), FileKind::Project));
        assert_eq!((named("page"), named("page v1.2")), ("page.craft".to_owned(), "page v1.2.craft".to_owned()));
        assert_eq!((named("page.clip"), named("page.craft")), ("page.clip".to_owned(), "page.craft".to_owned()));
        // never onto a file that wasn't picked, nor away from the one that was
        std::fs::write(dir.join("old.craft"), b"x").expect("a file");
        std::fs::write(dir.join("bare"), b"x").expect("a file");
        assert_eq!((named("old"), named("bare")), ("old".to_owned(), "bare".to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The interface over a session, its files' thread held until told.
    struct Held {
        ctx: egui::Context,
        session: Arc<Session>,
        state: UiState,
        dir: PathBuf,
        go: Option<mpsc::Sender<()>>,
    }

    impl Held {
        fn new(name: &str) -> Held {
            let dir = std::env::temp_dir().join(format!("csp-files-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("a folder");
            let session = Session::for_app(LayoutKind::Desktop, true);
            let mut h = Held { ctx: egui::Context::default(), session, state: UiState::default(), dir, go: None };
            h.frame();
            h
        }

        fn frame(&mut self) {
            let (session, state) = (&self.session, &mut self.state);
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0)));
            let raw = egui::RawInput { screen_rect, ..Default::default() };
            self.ctx.run_ui(raw, |ui| crate::ui::editor(ui, session, state)).textures_delta.clear();
        }

        /// The thread does nothing until [`Held::finish`].
        fn hold(&mut self) {
            let (go, wait) = mpsc::channel();
            self.state.files.run(&self.session, None, move |_| {
                let _ = wait.recv_timeout(Duration::from_secs(60));
            });
            self.go = Some(go);
        }

        /// Lets the thread do all it was given, then as many frames as the window would show.
        fn finish(&mut self) {
            self.go = None;
            for _ in 0..6 {
                let (tell, told) = mpsc::channel();
                self.state.files.run(&self.session, None, move |_| {
                    let _ = tell.send(());
                });
                told.recv_timeout(Duration::from_secs(60)).expect("the thread goes on");
                self.frame();
            }
        }

        fn says(&self, words: &str) -> bool {
            let shapes = self.session.ui_frame().shapes;
            shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text.contains(words)))
        }

        fn draw(&self) {
            self.session.with_editor(|e| {
                e.add_layer();
                assert!(e.fill_layer(craftstudiopaint_core::engine::colour::Rgba::BLACK));
            });
        }
    }

    impl Drop for Held {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// A picture of the session's document saved in the folder, and opened.
    fn opened(name: &str) -> (Held, PathBuf) {
        let mut h = Held::new(name);
        let path = h.dir.join(format!("work.{}", FileKind::Project.extension()));
        std::fs::write(&path, h.session.file_bytes(FileKind::Project).expect("a file")).expect("written");
        h.state.files.open(&h.session, path.clone());
        h.finish();
        (h, path)
    }

    #[test]
    fn a_file_opens_off_the_windows_thread_told_meanwhile_and_once() {
        let mut h = Held::new("open");
        let path = h.dir.join(format!("work.{}", FileKind::Project.extension()));
        std::fs::write(&path, h.session.file_bytes(FileKind::Project).expect("a file")).expect("written");
        let open = h.session.document_names().len();
        h.hold();
        h.state.files.open(&h.session, path.clone());
        h.state.files.open(&h.session, path.clone());
        h.frame();
        assert_eq!(h.session.document_names().len(), open, "the window goes on before it is read");
        assert!(h.says("Opening\u{2026}"));
        h.finish();
        assert_eq!(h.session.document_names().len(), open + 1, "once, for two clicks");
        assert!(!h.says("Opening\u{2026}"));
        // one that isn't there is told
        h.state.files.open(&h.session, h.dir.join("gone.png"));
        h.finish();
        assert!(h.says("gone.png\u{201D} couldn't be opened") && !h.says("Opening\u{2026}"));
    }

    #[test]
    fn a_save_goes_on_off_the_windows_thread_and_the_window_closes_once_it_is_done() {
        let (mut h, path) = opened("save");
        let was = std::fs::read(&path).expect("the file");
        h.draw();
        assert!(h.session.unsaved());
        h.hold();
        for _ in 0..2 {
            assert!(h.session.key("s".into(), true, false, false));
            h.frame();
        }
        assert!(h.session.unsaved() && std::fs::read(&path).expect("the file") == was, "not written yet");
        assert!(h.says("Saving\u{2026}"));
        // the window's close button meanwhile: neither lost nor asked about
        h.session.request_quit();
        h.frame();
        assert!(!h.state.quit && h.says("Saving\u{2026}"));
        h.finish();
        assert!(std::fs::read(&path).expect("the file") != was && !h.session.unsaved());
        assert!(h.state.quit, "it closes then");
    }

    #[test]
    fn a_document_goes_back_to_its_own_file_in_its_own_format_whatever_that_is_called() {
        let mut h = Held::new("renamed");
        let path = h.dir.join("work.clip.bak");
        let was = h.session.file_bytes(FileKind::Clip).expect("a file");
        std::fs::write(&path, &was).expect("written");
        h.state.files.open(&h.session, path.clone());
        h.finish();
        h.draw();
        assert!(h.session.unsaved() && h.session.key("s".into(), true, false, false));
        h.frame();
        h.finish();
        let now = std::fs::read(&path).expect("the file");
        assert!(now != was && !h.session.unsaved(), "written");
        assert_eq!(now.get(..8), was.get(..8), "of the same format");
    }

    #[test]
    fn what_is_drawn_while_a_file_is_saved_is_asked_about_as_the_window_closes() {
        let (mut h, _) = opened("drawn");
        h.draw();
        h.hold();
        assert!(h.session.key("s".into(), true, false, false));
        h.frame();
        h.session.request_quit();
        // drawn on once the file is written, before the window hears of it
        let session = Arc::clone(&h.session);
        h.state.files.run(&session, None, |s| {
            s.with_editor(|e| {
                e.add_layer();
            });
        });
        h.finish();
        assert!(!h.state.quit && h.session.unsaved());
        assert!(h.says("Confirm changes") && !h.says("Saving\u{2026}"));
    }

    #[test]
    fn a_save_that_fails_is_told_and_the_app_stays() {
        let (mut h, path) = opened("fails");
        h.draw();
        // a folder in the file's place: it can't be written over
        std::fs::remove_file(&path).expect("removed");
        std::fs::create_dir_all(path.join("in the way")).expect("a folder");
        h.hold();
        assert!(h.session.key("s".into(), true, false, false));
        h.frame();
        h.session.request_quit();
        h.finish();
        assert!(!h.state.quit && h.session.unsaved());
        assert!(!h.says("Saving\u{2026}"));
    }
}
