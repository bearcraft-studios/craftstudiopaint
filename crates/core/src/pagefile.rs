//! A page's file as its work holds it: in a file of the app's own where the device is short of memory (forty
//! pages come to hundreds of MB), and made from the page only when it is asked for, so that Save doesn't hold
//! the interface up. What takes time here (reading, making, storing) is done without the session held.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use craftstudiopaint_engine::document::{Document, LayerId};
use parking_lot::{Condvar, Mutex};

use crate::clip;
use crate::clip::losses;
use crate::memory::Room;
use crate::story::Preview;
use crate::ui::Seen;

/// Files smaller than this stay in memory (a blank page's is some 100 KB).
const STORED_FROM: usize = 1 << 20;

/// The app's own folder (inside the settings folder) the pages' files are put in, and the lock of a run in it.
const FOLDER: &str = "pages";
const LOCK: &str = "lock";

#[derive(Clone, Debug)]
pub struct PageFile(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    held: Held,
    preview: Option<Arc<Preview>>,
    /// The canvas's size (none: not read yet; the file may not tell it).
    size: OnceLock<Option<(u32, u32)>>,
    /// The names of its layer comps, in their order.
    comps: OnceLock<Vec<String>>,
    /// What it is beside the file in the work's folder.
    seen: OnceLock<Seen>,
}

#[derive(Debug)]
enum Held {
    Bytes(Arc<Vec<u8>>),
    Stored(Stored),
    Page(Box<Page>),
    Comp(Box<Comp>),
}

/// A file of the app's own, gone with this.
#[derive(Debug)]
struct Stored(PathBuf);

impl Drop for Stored {
    fn drop(&mut self) {
        remove_soon(std::mem::take(&mut self.0));
    }
}

/// Stored files on their way out.
struct Removing {
    waiting: Vec<PathBuf>,
    on: bool,
}

static REMOVING: (Mutex<Removing>, Condvar) =
    (parking_lot::const_mutex(Removing { waiting: Vec::new(), on: false }), Condvar::new());

/// Removes a stored file on a thread of its own: the storage can take seconds over it, and a page is replaced
/// with the session held. (What the app's end leaves here, the next start removes.)
fn remove_soon(path: PathBuf) {
    let mut r = REMOVING.0.lock();
    r.waiting.push(path);
    if r.on {
        return;
    }
    r.on = true;
    drop(r);
    if let Err(e) = std::thread::Builder::new().name("pages gone".into()).spawn(remove_waiting) {
        log::warn!("no thread to remove the pages' files: {e}");
        remove_waiting();
    }
}

fn remove_waiting() {
    loop {
        let mut r = REMOVING.0.lock();
        let Some(path) = r.waiting.pop() else {
            r.on = false;
            REMOVING.1.notify_all();
            return;
        };
        drop(r);
        #[cfg(test)]
        tests::hold(&path);
        if let Err(e) = std::fs::remove_file(&path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("a page's stored file: {e}");
        }
    }
}

/// Waits until no stored file is on its way out.
#[cfg(test)]
pub(crate) fn removed() {
    let mut r = REMOVING.0.lock();
    while r.on {
        REMOVING.1.wait(&mut r);
    }
}

/// A page as it was saved, its file made when it is first asked for.
#[derive(Debug)]
struct Page {
    document: Document,
    chosen: LayerId,
    quick_mask: Option<LayerId>,
    made: OnceLock<Result<PageFile, String>>,
}

/// File `of` with its layer comp `name` applied, made when it is first asked for: the page is read, changed and
/// written there without the interface waiting, and not held meanwhile.
#[derive(Debug)]
struct Comp {
    of: PageFile,
    name: String,
    made: OnceLock<PageFile>,
    /// Why the file was left as it was.
    left: OnceLock<String>,
}

const NOT_WHOLE_TEXT: &str = "The page's file wouldn't come out whole, so it was left as it was.";

impl PageFile {
    fn from(held: Held, preview: Option<Arc<Preview>>) -> PageFile {
        let (size, comps, seen) = (OnceLock::new(), OnceLock::new(), OnceLock::new());
        PageFile(Arc::new(Inner { held, preview, size, comps, seen }))
    }

    /// The page file `bytes`, held in memory.
    pub fn new(bytes: Vec<u8>) -> PageFile {
        let preview = Preview::of_file(&bytes).map(Arc::new);
        PageFile::from(Held::Bytes(Arc::new(bytes)), preview)
    }

    /// A file that is no page (a management file): no picture is looked for.
    pub fn other(bytes: Vec<u8>) -> PageFile {
        PageFile::from(Held::Bytes(Arc::new(bytes)), None)
    }

    /// The file `bytes` read from a work's folder or brought in: all that is asked of it later is worked out
    /// here, and a large one is put in `folder` (none: it stays in memory).
    pub fn taken(bytes: impl Into<Arc<Vec<u8>>>, folder: Option<&Path>) -> PageFile {
        let bytes: Arc<Vec<u8>> = bytes.into();
        if !clip::is_clip(&bytes) {
            let f = PageFile::from(Held::Bytes(bytes), None);
            f.seen(None);
            let _ = f.0.comps.set(Vec::new());
            return f;
        }
        let preview = Preview::of_file(&bytes).map(Arc::new);
        let (size, seen) = (clip::canvas_size(&bytes), Seen::of(&bytes, None));
        let comps = clip::comp_names(&bytes);
        let stored = folder.filter(|_| bytes.len() >= STORED_FROM).and_then(|f| Stored::put(f, &bytes));
        let held = stored.map_or_else(|| Held::Bytes(bytes), Held::Stored);
        PageFile(Arc::new(Inner { held, preview, size: size.into(), comps: comps.into(), seen: seen.into() }))
    }

    /// The page `document` as it is saved (`chosen` its layer in hand), `preview` its picture until its file is
    /// made.
    pub fn page(
        document: Document,
        chosen: LayerId,
        quick_mask: Option<LayerId>,
        preview: Option<Arc<Preview>>,
    ) -> PageFile {
        let size = Some((document.width, document.height));
        let f =
            PageFile::from(Held::Page(Box::new(Page { document, chosen, quick_mask, made: OnceLock::new() })), preview);
        let _ = f.0.size.set(size);
        f
    }

    /// This file with its layer comp `name` applied (its picture as it was until it is made). A page that would
    /// lose something by it stays as it is ([`PageFile::left`]).
    pub fn with_comp(&self, name: &str) -> PageFile {
        let (of, preview) = (self.clone(), self.preview());
        let (made, left) = (OnceLock::new(), OnceLock::new());
        PageFile::from(Held::Comp(Box::new(Comp { of, name: name.to_owned(), made, left })), preview)
    }

    /// Why a layer comp wasn't applied to it after all.
    pub fn left(&self) -> Option<&str> {
        match &self.0.held {
            Held::Comp(c) => c.left.get().map(String::as_str),
            _ => None,
        }
    }

    /// The names of its layer comps, in their order.
    pub fn comp_names(&self) -> &[String] {
        self.0.comps.get_or_init(|| match &self.0.held {
            Held::Page(p) => p.document.comps.list.iter().map(|c| c.name.clone()).collect(),
            Held::Comp(c) => c.of.comp_names().to_vec(),
            _ => self.bytes().map(|b| clip::comp_names(&b)).unwrap_or_default(),
        })
    }

    /// The file's bytes: read again, or made (then put in `folder`, as in [`PageFile::taken`]).
    pub fn bytes_in(&self, folder: Option<&Path>) -> Result<Arc<Vec<u8>>, String> {
        match &self.0.held {
            Held::Bytes(b) => Ok(Arc::clone(b)),
            Held::Stored(s) => {
                std::fs::read(&s.0).map(Arc::new).map_err(|e| format!("The page's file couldn't be read: {e}"))
            }
            Held::Page(p) => {
                let mut fresh = None;
                let made = p.made.get_or_init(|| {
                    let bytes = clip::write_with(&p.document, p.chosen, p.quick_mask);
                    // over the page's file only what comes out whole: else it stays as it was
                    if !clip::sound(&p.document, &bytes) {
                        log::error!("a page written over its file wouldn't come out whole: not written");
                        return Err(NOT_WHOLE_TEXT.to_owned());
                    }
                    let bytes = crate::whole(bytes)?;
                    let bytes = Arc::new(bytes);
                    fresh = Some(Arc::clone(&bytes));
                    Ok(PageFile::taken(bytes, folder))
                });
                let made = made.as_ref().map_err(Clone::clone)?;
                fresh.map_or_else(|| made.bytes_in(folder), Ok)
            }
            Held::Comp(c) => {
                let make = || {
                    c.applied(folder).unwrap_or_else(|why| {
                        log::warn!("a layer comp not applied to a page: {why}");
                        let _ = c.left.set(why);
                        c.of.clone()
                    })
                };
                c.made.get_or_init(make).bytes_in(folder)
            }
        }
    }

    /// The file's bytes ([`PageFile::bytes_in`], nothing stored).
    pub fn bytes(&self) -> Result<Arc<Vec<u8>>, String> {
        self.bytes_in(None)
    }

    /// The file alone, once it was made: the page it came from is let go.
    pub fn settled(&self) -> Option<PageFile> {
        match &self.0.held {
            Held::Page(p) => p.made.get()?.as_ref().ok().cloned(),
            // (one left as it was may itself have been made)
            Held::Comp(c) => c.made.get().map(|made| made.settled().unwrap_or_else(|| made.clone())),
            _ => None,
        }
    }

    /// Its document and the layer chosen in it.
    pub fn document(&self) -> Result<(Document, LayerId), String> {
        self.document_within(&Room::any())
    }

    /// The same, refused where the device hasn't the memory for it.
    pub(crate) fn document_within(&self, room: &Room) -> Result<(Document, LayerId), String> {
        if let Held::Page(p) = &self.0.held {
            return Ok((p.document.clone(), p.chosen));
        }
        if let Held::Comp(c) = &self.0.held {
            if let Some(made) = c.made.get() {
                return made.document_within(room);
            }
            let (mut document, chosen) = c.of.document_within(room)?;
            document.apply_comp_named(&c.name);
            return Ok((document, chosen));
        }
        clip::read_within(&self.bytes()?, room).map(|(d, chosen, _)| (d, chosen))
    }

    /// Whether its document is there without a file to read.
    pub fn at_hand(&self) -> bool {
        matches!(self.0.held, Held::Page(_))
    }

    /// The picture its file opens with, made smaller.
    pub fn preview(&self) -> Option<Arc<Preview>> {
        self.0.preview.clone()
    }

    /// Its canvas's size in pixels.
    pub fn canvas_size(&self) -> Option<(u32, u32)> {
        *self.0.size.get_or_init(|| match &self.0.held {
            Held::Comp(c) => c.of.canvas_size(),
            _ => self.bytes().ok().and_then(|b| clip::canvas_size(&b)),
        })
    }

    /// What it is, last changed at `time` in the work's folder.
    pub(crate) fn seen(&self, time: Option<i64>) -> Seen {
        if let Some(f) = self.settled() {
            return f.seen(time);
        }
        let of = || Seen::of(&self.bytes().unwrap_or_default(), None);
        self.0.seen.get_or_init(of).clone().at(time)
    }

    /// Whether this is the very file `other` is.
    pub fn same(&self, other: &PageFile) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// A number no other file has while this one is there.
    pub fn id(&self) -> u64 {
        Arc::as_ptr(&self.0) as u64
    }

    /// The bytes held in memory for it.
    #[cfg(test)]
    pub(crate) fn in_memory(&self) -> usize {
        match &self.0.held {
            Held::Bytes(b) => b.len(),
            Held::Stored(_) => 0,
            Held::Page(p) => p.made.get().and_then(|m| m.as_ref().ok()).map_or(0, PageFile::in_memory),
            Held::Comp(c) => c.made.get().unwrap_or(&c.of).in_memory(),
        }
    }
}

impl Comp {
    /// The page's file with the comp applied; why not where the page can't be read, or would lose something.
    fn applied(&self, folder: Option<&Path>) -> Result<PageFile, String> {
        let (mut document, chosen) = self.of.document()?;
        if !document.apply_comp_named(&self.name) {
            return Ok(self.of.clone());
        }
        let lost = losses::losses(&document);
        if !lost.is_empty() {
            return Err(losses::remade_reason(&document, &lost));
        }
        let bytes = crate::whole(clip::write(&document, chosen))?;
        if !clip::sound(&document, &bytes) {
            return Err(NOT_WHOLE_TEXT.to_owned());
        }
        Ok(PageFile::taken(bytes, folder))
    }
}

impl Stored {
    fn put(folder: &Path, bytes: &[u8]) -> Option<Stored> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = folder.join(format!("{}.page", NEXT.fetch_add(1, Ordering::Relaxed)));
        match std::fs::write(&path, bytes) {
            Ok(()) => Some(Stored(path)),
            // (no room for it: it stays in memory)
            Err(e) => {
                log::warn!("a page's file couldn't be stored: {e}");
                let _ = std::fs::remove_file(&path);
                None
            }
        }
    }
}

/// Where this run of the app puts the pages' files.
#[derive(Debug)]
pub(crate) struct Store {
    folder: PathBuf,
    /// Held while the app runs: another one leaves its files alone.
    _lock: std::fs::File,
}

impl Store {
    /// A folder of this run's in settings folder `dir`; what runs that are over left there is removed.
    pub(crate) fn new(dir: &Path) -> Option<Store> {
        let all = dir.join(FOLDER);
        for run in std::fs::read_dir(&all).into_iter().flatten().flatten() {
            let run = run.path();
            // (another window of the app just starting has no lock in its folder yet: left as well)
            if std::fs::File::open(run.join(LOCK)).is_ok_and(|f| f.try_lock().is_ok())
                && let Err(e) = std::fs::remove_dir_all(&run)
            {
                log::warn!("an earlier run's pages: {e}");
            }
        }
        static RUNS: AtomicU64 = AtomicU64::new(0);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let run = format!("{now:x}-{:x}-{}", std::process::id(), RUNS.fetch_add(1, Ordering::Relaxed));
        let folder = all.join(run);
        let made = std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::File::create(folder.join(LOCK)))
            .and_then(|f| f.lock().map(|()| f));
        match made {
            Ok(_lock) => Some(Store { folder, _lock }),
            Err(e) => {
                log::warn!("no folder for the pages' files: {e}");
                None
            }
        }
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// The folder whose files the storage is slow to remove.
    static SLOW: Mutex<Option<PathBuf>> = parking_lot::const_mutex(None);

    /// Stands in for a storage that takes its time over `path`.
    pub(super) fn hold(path: &Path) {
        while SLOW.lock().as_deref().is_some_and(|d| path.starts_with(d)) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_page_let_go_doesnt_wait_for_its_file_to_be_removed() {
        let dir = std::env::temp_dir().join(format!("craftstudiopaint-slow-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let stored = Stored::put(&dir, &[1; 64]).unwrap();
        let path = stored.0.clone();
        *SLOW.lock() = Some(dir.clone());
        // (let go on a thread of its own, so that one that waits is told and not waited for)
        let (told, hears) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            drop(stored);
            let _ = told.send(());
        });
        let went_on = hears.recv_timeout(Duration::from_secs(5)).is_ok();
        let there = path.exists();
        *SLOW.lock() = None;
        removed();
        assert!(went_on, "it waited for the storage");
        assert!(there, "the storage wasn't slow");
        assert!(!path.exists(), "its file is gone in the end");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
