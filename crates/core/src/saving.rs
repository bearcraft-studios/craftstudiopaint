//! Writing the user's files whole.
//!
//! A file written in place is emptied first: a write cut short (the app stopped, the storage
//! full) leaves neither the old contents nor the new. Two ways round it:
//!
//! - A file with a path is written beside itself and renamed over (`write_whole`).
//! - A document reached through the system's picker (Android) has nothing beside it to write, so
//!   the new contents are first kept whole in a folder of the app's own (`keep_save`), then
//!   written to the document, and the copy is dropped once that is done (`save_done`). A copy
//!   still there at the next start is a save that was cut short: `kept_saves` hands each out once,
//!   to be written again or opened.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use serde_json::{Value, json};

use crate::SessionError;

/// What a file being written is called until it is whole: the file's name and this.
const BESIDE: &str = ".saving";

/// A kept save's contents: `<id>.copy`.
const COPY: &str = "copy";

/// A kept save's record (where it goes, written after its contents): `<id>.json`.
const RECORD: &str = "json";

/// Writes `bytes` to `path` whole: into a file beside it first, then over it, so that a write cut
/// short leaves the old file as it was.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_whole_with(path, |f| f.write_all(bytes))
}

/// As `write_whole`, the contents written by `write`: what it wrote reaches the storage before it
/// takes the file's place, and nothing is left beside when it fails.
pub fn write_whole_with(
    path: &Path,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(BESIDE);
    let beside = PathBuf::from(beside);
    let written = (|| {
        let mut f = std::fs::File::create(&beside)?;
        write(&mut f)?;
        f.sync_all()?;
        drop(f);
        rename_soon(&beside, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    written
}

/// How long another program is waited for that has a file open, in ms, try after try: a third of a
/// second in all (a virus checker, a backup or a folder kept in the cloud has one for a moment).
const SOON: [u64; 3] = [20, 80, 230];

/// Renames the file `from` to `to`, as `std::fs::rename` does, tried again for a third of a second
/// while another program has one of them open: Windows then lets neither be moved nor replaced, and a
/// save would fail for a file that is free a moment later.
pub fn rename_soon(from: &Path, to: &Path) -> std::io::Result<()> {
    for wait in SOON {
        match std::fs::rename(from, to) {
            Err(e) if held_open(&e) => pause(wait),
            other => return other,
        }
    }
    std::fs::rename(from, to)
}

/// Waits `ms` for another program to let go of a file (see `SOON`).
fn pause(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
    #[cfg(test)]
    tests::WAITED.with_borrow_mut(|waited| {
        if let Some(waited) = waited {
            waited();
        }
    });
}

/// Whether `e` is what the system says when another program has the file open.
fn held_open(e: &std::io::Error) -> bool {
    // ERROR_ACCESS_DENIED (said of a file to be replaced), ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

/// A save whose whole copy is still kept: one cut short in an earlier run.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct KeptSave {
    /// Which copy (for `kept_save_bytes` and `save_done`).
    pub id: u64,
    /// Where it was being written (the system's address for the document).
    pub location: String,
    /// The file's name, for telling the user.
    pub name: String,
    /// Whether it is a document this app opens (a project), not an export.
    pub document: bool,
}

/// The kept saves in this run's hands (their folder and id): being written now, or handed out
/// already. It also keeps one thread at a time in a folder.
static IN_HAND: Mutex<Vec<(PathBuf, u64)>> = Mutex::new(Vec::new());

fn copy_path(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("{id}.{COPY}"))
}

fn record_path(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("{id}.{RECORD}"))
}

/// The record first: a copy without one is nothing to anyone.
fn remove(dir: &Path, id: u64) {
    let _ = std::fs::remove_file(record_path(dir, id));
    let _ = std::fs::remove_file(copy_path(dir, id));
}

/// What a record says, when it can be read and its copy is there.
fn record(dir: &Path, id: u64) -> Option<KeptSave> {
    let v: Value = serde_json::from_slice(&std::fs::read(record_path(dir, id)).ok()?).ok()?;
    let location = v.get("location")?.as_str()?.to_owned();
    let name = v.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
    let document = v.get("document").and_then(Value::as_bool).unwrap_or(false);
    copy_path(dir, id).is_file().then_some(KeptSave { id, location, name, document })
}

/// The folder's kept saves that read, oldest first. Anything else of ours in it (a write cut
/// short, a copy with no record, a record that can't be read) is removed unless this run holds it.
fn tidy(dir: &Path, in_hand: &[(PathBuf, u64)]) -> Vec<KeptSave> {
    let mut ids = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let id = path.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u64>().ok());
        match id {
            Some(id) if ext == COPY || ext == RECORD => ids.push(id),
            // (one of this run's may be under way: an animation's takes its time)
            _ if entry.file_name().to_string_lossy().ends_with(BESIDE) => {
                let of = entry.file_name().to_string_lossy().split('.').next().and_then(|s| s.parse::<u64>().ok());
                if !in_hand.iter().any(|(d, i)| d == dir && Some(*i) == of) {
                    let _ = std::fs::remove_file(&path);
                }
            }
            _ => {}
        }
    }
    ids.sort_unstable();
    ids.dedup();
    let mut kept = Vec::new();
    for id in ids {
        match record(dir, id) {
            Some(k) => kept.push(k),
            None if in_hand.iter().any(|(d, i)| d == dir && *i == id) => {}
            None => remove(dir, id),
        }
    }
    kept
}

fn keep(dir: &Path, location: &str, name: &str, document: bool, bytes: &[u8]) -> std::io::Result<u64> {
    keep_as(dir, location, name, document, |f| f.write_all(bytes))
}

/// The contents written by `write`, which may take long: the other saves go on meanwhile.
fn keep_as(
    dir: &Path,
    location: &str,
    name: &str,
    document: bool,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<u64> {
    let id = {
        let mut in_hand = IN_HAND.lock();
        std::fs::create_dir_all(dir)?;
        let kept = tidy(dir, &in_hand);
        let held = in_hand.iter().filter(|(d, _)| d == dir).map(|(_, i)| *i);
        let id = kept.iter().map(|k| k.id).chain(held).max().map_or(1, |m| m + 1);
        in_hand.push((dir.to_owned(), id));
        id
    };
    let copied = write_whole_with(&copy_path(dir, id), write);
    let mut in_hand = IN_HAND.lock();
    let before = tidy(dir, &in_hand);
    let written = copied.and_then(|()| {
        let record = json!({ "location": location, "name": name, "document": document });
        write_whole(&record_path(dir, id), record.to_string().as_bytes())
    });
    if let Err(e) = written {
        remove(dir, id);
        in_hand.retain(|(d, i)| !(d == dir && *i == id));
        return Err(e);
    }
    // the newest whole copy for a place is the one that counts
    for old in before.iter().filter(|k| k.location == location && k.id < id) {
        remove(dir, old.id);
        in_hand.retain(|(d, i)| !(d == dir && *i == old.id));
    }
    Ok(id)
}

fn done(dir: &Path, id: u64) {
    let mut in_hand = IN_HAND.lock();
    remove(dir, id);
    in_hand.retain(|(d, i)| !(d == dir && *i == id));
}

fn kept(dir: &Path) -> Vec<KeptSave> {
    let mut in_hand = IN_HAND.lock();
    let mut kept = tidy(dir, &in_hand);
    kept.retain(|k| !in_hand.iter().any(|(d, i)| d == dir && *i == k.id));
    // one a place, the newest (a later save to it replaced the earlier ones' contents)
    let mut newest: Vec<KeptSave> = Vec::new();
    for k in kept.into_iter().rev() {
        if newest.iter().any(|n| n.location == k.location) {
            remove(dir, k.id);
        } else {
            newest.push(k);
        }
    }
    newest.reverse();
    in_hand.extend(newest.iter().map(|k| (dir.to_owned(), k.id)));
    newest
}

/// Keeps `bytes` whole in `folder` (the app's own, made when missing) before they are written to
/// the document at `location` (`name`: its file's name; `document`: a file this app opens, not an
/// export). An error means nothing was kept and the document must be left as it is. Call
/// `save_done` with the number given once the document is written.
#[uniffi::export]
pub fn keep_save(
    folder: String,
    location: String,
    name: String,
    document: bool,
    bytes: Vec<u8>,
) -> Result<u64, SessionError> {
    keep(Path::new(&folder), &location, &name, document, &bytes).map_err(|e| {
        log::warn!("keeping a save's copy: {e}");
        SessionError::File { reason: e.to_string() }
    })
}

/// [`keep_save`] of contents `write` writes.
pub(crate) fn keep_with(
    folder: &str,
    location: &str,
    name: &str,
    document: bool,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<u64> {
    keep_as(Path::new(folder), location, name, document, write)
        .inspect_err(|e| log::warn!("keeping a save's copy: {e}"))
}

/// Kept save `id` in `folder` is where it was going (or never left): its copy is dropped.
#[uniffi::export]
pub fn save_done(folder: String, id: u64) {
    done(Path::new(&folder), id);
}

/// The saves earlier runs left cut short in `folder`, oldest first, the newest only for each
/// place. Each is handed out once a run: finish it, then call `save_done`.
#[uniffi::export]
pub fn kept_saves(folder: String) -> Vec<KeptSave> {
    let kept = kept(Path::new(&folder));
    if !kept.is_empty() {
        log::warn!("{} save(s) were cut short in an earlier run", kept.len());
    }
    kept
}

/// Where kept save `id`'s contents are: the file to copy from, whole, in pieces as small as wanted.
#[uniffi::export]
pub fn kept_save_path(folder: String, id: u64) -> String {
    copy_path(Path::new(&folder), id).to_string_lossy().into_owned()
}

/// Whether kept save `id` may be written to its document without asking: `path` is that document as it is
/// now (a copy of it). The write cut short left the beginning of the save there, or nothing; anything else
/// another program put there since (or it is as it was before the save), and isn't written over.
#[uniffi::export]
pub fn kept_save_continues(folder: String, id: u64, path: String) -> bool {
    let begins = |now: std::io::Result<std::fs::File>, kept: std::io::Result<std::fs::File>| {
        let (mut now, mut kept) = (std::io::BufReader::new(now?), std::io::BufReader::new(kept?));
        loop {
            let a = now.fill_buf()?;
            if a.is_empty() {
                return Ok(true);
            }
            let b = kept.fill_buf()?;
            let n = a.len().min(b.len());
            if n == 0 || a.get(..n) != b.get(..n) {
                return Ok(false);
            }
            now.consume(n);
            kept.consume(n);
        }
    };
    let kept = std::fs::File::open(copy_path(Path::new(&folder), id));
    begins(std::fs::File::open(&path), kept).unwrap_or_else(|e: std::io::Error| {
        log::warn!("comparing a kept save with its document: {e}");
        false
    })
}

/// Kept save `id`'s contents (none when they can't be read).
#[uniffi::export]
pub fn kept_save_bytes(folder: String, id: u64) -> Option<Vec<u8>> {
    std::fs::read(copy_path(Path::new(&folder), id)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    std::thread_local! {
        /// Called on this thread each time it has waited for a file (see `SOON`).
        pub(super) static WAITED: std::cell::RefCell<Option<Box<dyn FnMut()>>> = const { std::cell::RefCell::new(None) };
    }

    /// `path` held open as a program does that lets others only read it meanwhile, until this thread has
    /// waited for one `waits` times; how many times it has.
    #[cfg(windows)]
    fn hold_until_waited(path: &Path, waits: usize) -> std::rc::Rc<std::cell::Cell<usize>> {
        use std::os::windows::fs::OpenOptionsExt;
        let mut held = Some(std::fs::OpenOptions::new().read(true).share_mode(1).open(path).unwrap());
        let waited = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = waited.clone();
        WAITED.set(Some(Box::new(move || {
            count.set(count.get() + 1);
            if count.get() >= waits {
                drop(held.take());
            }
        })));
        waited
    }

    /// A file another program has open for a moment is still saved over; one it keeps open isn't, what
    /// was there left as it was and nothing beside it; and what isn't there is told at once.
    #[cfg(windows)]
    #[test]
    fn a_file_another_program_has_for_a_moment_is_still_saved_over() {
        let dir = temp("held");
        let (path, moved) = (dir.join("page.craft"), dir.join("moved.craft"));
        write_whole(&path, b"old").unwrap();
        let waited = hold_until_waited(&path, 2);
        write_whole(&path, b"new").unwrap();
        assert_eq!((waited.get(), std::fs::read(&path).unwrap().as_slice()), (2, &b"new"[..]));
        // never let go of
        let waited = hold_until_waited(&path, usize::MAX);
        assert!(write_whole(&path, b"newer").is_err());
        assert_eq!((waited.get(), std::fs::read(&path).unwrap().as_slice()), (SOON.len(), &b"new"[..]));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        WAITED.set(None);
        // the file moved is the one held (recovery data taken over)
        let waited = hold_until_waited(&path, 1);
        rename_soon(&path, &moved).unwrap();
        assert_eq!((waited.get(), path.exists(), std::fs::read(&moved).unwrap().as_slice()), (1, false, &b"new"[..]));
        let waited = hold_until_waited(&moved, 1);
        assert!(rename_soon(&dir.join("none"), &dir.join("there")).is_err());
        assert_eq!(waited.get(), 0);
        WAITED.set(None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_kept_save_goes_over_what_its_write_left_and_nothing_else() {
        let dir = temp("continues");
        let bytes: Vec<u8> = (0..300_000u32).flat_map(|i| i.to_le_bytes()).collect();
        let id = keep(&dir, "content://a/1", "Page.clip", true, &bytes).unwrap();
        let now = dir.join("now");
        let goes = |file: &[u8]| {
            std::fs::write(&now, file).unwrap();
            kept_save_continues(dir.to_string_lossy().into_owned(), id, now.to_string_lossy().into_owned())
        };
        // emptied, cut short, whole
        assert!(goes(b"") && goes(&bytes[..1]) && goes(&bytes[..700_001]) && goes(&bytes));
        // saved from another program meanwhile, longer, or changed at its end
        let mut other = bytes.clone();
        assert!(!goes(b"something else"));
        other.push(0);
        assert!(!goes(&other));
        other.truncate(700_001);
        *other.last_mut().unwrap() ^= 1;
        assert!(!goes(&other));
        let gone = dir.join("gone").to_string_lossy().into_owned();
        assert!(!kept_save_continues(dir.to_string_lossy().into_owned(), id, gone));
        done(&dir, id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A batch's export goes from the core to the file it is copied from, never as bytes the app holds.
    #[test]
    fn an_export_is_kept_as_the_file_it_would_be() {
        let dir = temp("export");
        let s = crate::Session::with_canvas(300, 200, 72);
        let folder = dir.to_string_lossy().into_owned();
        let id =
            s.keep_export(folder.clone(), "content://b/1".into(), "Page 1.png".into(), crate::FileKind::Png).unwrap();
        let kept = std::fs::read(kept_save_path(folder.clone(), id)).unwrap();
        assert_eq!(kept, s.file_bytes(crate::FileKind::Png).unwrap());
        assert!(record(&dir, id).is_some_and(|k| !k.document && k.location == "content://b/1"));
        save_done(folder, id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One that takes long (an animation's) holds up no other, whose tidying leaves it alone; one that fails
    /// leaves nothing.
    #[test]
    fn a_save_goes_on_while_another_is_still_being_written() {
        let dir = temp("two");
        let long = keep_as(&dir, "content://a/1", "a.avi", false, |f| {
            f.write_all(b"beginning")?;
            assert_eq!(keep(&dir, "content://a/2", "b", true, b"meanwhile").unwrap(), 2);
            f.write_all(b" and end")
        });
        assert_eq!(std::fs::read(copy_path(&dir, long.unwrap())).unwrap(), b"beginning and end");
        assert_eq!(names(&dir), ["1.copy", "1.json", "2.copy", "2.json"]);
        let failed = keep_as(&dir, "content://a/1", "a.avi", false, |f| {
            f.write_all(b"beginning")?;
            Err(std::io::Error::other("no room"))
        });
        assert!(failed.is_err_and(|e| e.to_string() == "no room"));
        assert_eq!(names(&dir), ["1.copy", "1.json", "2.copy", "2.json"], "what was kept before stays");
        done(&dir, 1);
        done(&dir, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("craftpaint-saving-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> =
            std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    /// What the next run finds: this run's hold on the folder's saves let go.
    fn next_run(dir: &Path) {
        IN_HAND.lock().retain(|(d, _)| d != dir);
    }

    #[test]
    fn a_write_goes_whole_and_leaves_nothing_beside() {
        let dir = temp("whole");
        let path = dir.join("a.bin");
        write_whole(&path, b"first").unwrap();
        write_whole(&path, b"second, longer").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"second, longer");
        assert_eq!(names(&dir), ["a.bin"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_write_leaves_the_old_file_whole() {
        let dir = temp("failed");
        let path = dir.join("drawing.bin");
        let old = vec![7u8; 100_000];
        write_whole(&path, &old).unwrap();
        // the storage fills half way through
        let cut = write_whole_with(&path, |f| {
            f.write_all(&[9u8; 50_000])?;
            Err(std::io::Error::other("no space left"))
        });
        assert!(cut.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), old, "the old contents, every byte");
        assert_eq!(names(&dir), ["drawing.bin"], "nothing left beside");
        // the file beside can't even be made
        std::fs::create_dir(dir.join("drawing.bin.saving")).unwrap();
        assert!(write_whole(&path, b"new").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), old);
        // and the place it should go can't take it (a folder is in the way)
        let taken = dir.join("folder");
        std::fs::create_dir(&taken).unwrap();
        assert!(write_whole(&taken, b"new").is_err());
        assert!(taken.is_dir());
        assert!(!dir.join("folder.saving").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_save_cut_short_is_found_whole_at_the_next_start() {
        let dir = temp("cut").join("saving");
        let bytes: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let folder = dir.to_string_lossy().into_owned();
        let id = keep_save(folder.clone(), "content://a/1".into(), "Drawing.x".into(), true, bytes.clone()).unwrap();
        // this run still has it in hand (the document is being written): nothing to finish
        assert!(kept_saves(folder.clone()).is_empty());
        // the app stops there, and starts again
        next_run(&dir);
        let found = kept_saves(folder.clone());
        assert_eq!(
            found,
            [KeptSave { id, location: "content://a/1".into(), name: "Drawing.x".into(), document: true }]
        );
        assert_eq!(kept_save_bytes(folder.clone(), id).unwrap(), bytes);
        // handed out once: a second look in the same run doesn't finish it twice
        assert!(kept_saves(folder.clone()).is_empty());
        save_done(folder.clone(), id);
        assert!(names(&dir).is_empty());
        next_run(&dir);
        assert!(kept_saves(folder).is_empty());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn a_save_that_ends_well_leaves_nothing_kept() {
        let dir = temp("well");
        let id = keep(&dir, "content://a/1", "a", true, b"contents").unwrap();
        assert_eq!(names(&dir), [format!("{id}.copy"), format!("{id}.json")]);
        done(&dir, id);
        assert!(names(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_newest_copy_for_a_place_is_the_one_kept() {
        let dir = temp("newest");
        // a write that failed (its copy stays), then another to the same place and one elsewhere
        let first = keep(&dir, "content://a/1", "a", true, b"older").unwrap();
        let second = keep(&dir, "content://a/1", "a", true, b"newer").unwrap();
        let other = keep(&dir, "content://a/2", "b", false, b"export").unwrap();
        assert!(first < second && second < other);
        assert!(!copy_path(&dir, first).exists());
        next_run(&dir);
        // two copies for one place left by hand: the newer wins there too
        std::fs::write(copy_path(&dir, 40), b"newest").unwrap();
        std::fs::write(record_path(&dir, 40), br#"{"location":"content://a/1","name":"a","document":true}"#).unwrap();
        let found = kept(&dir);
        assert_eq!(found.iter().map(|k| k.id).collect::<Vec<_>>(), [other, 40]);
        assert!(!found[0].document && found[1].document);
        assert_eq!(std::fs::read(copy_path(&dir, 40)).unwrap(), b"newest");
        assert!(!copy_path(&dir, second).exists());
        // the next number is past every one in hand
        assert_eq!(keep(&dir, "content://a/3", "c", true, b"x").unwrap(), 41);
        next_run(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_cant_be_read_is_dropped_and_the_rest_still_found() {
        let dir = temp("odd");
        let good = keep(&dir, "content://a/1", "good", true, b"good").unwrap();
        next_run(&dir);
        std::fs::write(dir.join("7.copy"), b"a copy whose record was never written").unwrap();
        std::fs::write(dir.join("8.json"), b"{not json").unwrap();
        std::fs::write(dir.join("8.copy"), b"x").unwrap();
        std::fs::write(dir.join("9.json"), br#"{"location":"content://a/9","name":"no copy"}"#).unwrap();
        std::fs::write(dir.join("10.json"), br#"{"name":"nowhere to go"}"#).unwrap();
        std::fs::write(dir.join("10.copy"), b"x").unwrap();
        std::fs::write(dir.join("11.copy.saving"), b"half a co").unwrap();
        std::fs::write(dir.join("12.json"), br#"{"location":"content://a/12"}"#).unwrap();
        std::fs::write(dir.join("12.copy"), b"plain").unwrap();
        std::fs::write(dir.join("someone else's.txt"), b"left alone").unwrap();
        let found = kept(&dir);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].id, found[0].name.as_str()), (good, "good"));
        assert_eq!(
            found[1],
            KeptSave { id: 12, location: "content://a/12".into(), name: String::new(), document: false }
        );
        assert_eq!(names(&dir), ["1.copy", "1.json", "12.copy", "12.json", "someone else's.txt"]);
        // a folder that isn't there has nothing kept, and no copy to read
        let missing = dir.join("missing").to_string_lossy().into_owned();
        assert!(kept_saves(missing.clone()).is_empty());
        assert!(kept_save_bytes(missing, 1).is_none());
        next_run(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_that_cant_be_kept_says_so_before_the_document_is_touched() {
        let dir = temp("cant");
        // the folder can't be made: a file has its name
        let folder = dir.join("saving");
        std::fs::write(&folder, b"in the way").unwrap();
        let e = keep_save(folder.to_string_lossy().into_owned(), "content://a/1".into(), "a".into(), true, vec![1; 10]);
        assert!(matches!(e, Err(SessionError::File { .. })));
        // the copy can't be written: nothing half kept stays, nothing is in hand
        let folder = dir.join("full");
        std::fs::create_dir_all(folder.join("1.copy.saving")).unwrap();
        assert!(keep(&folder, "content://a/1", "a", true, b"x").is_err());
        assert_eq!(names(&folder), ["1.copy.saving"]);
        assert!(!IN_HAND.lock().iter().any(|(d, _)| *d == folder));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Keeping the copy first must not make saving slow: a bound far above what it takes, so only
    /// a real fault (a copy written a byte at a time, say) fails it.
    #[test]
    fn keeping_a_copy_costs_little_beside_the_save() {
        let dir = temp("cost");
        let bytes = vec![3u8; 32 << 20];
        let start = std::time::Instant::now();
        let id = keep(&dir, "content://a/1", "big", true, &bytes).unwrap();
        done(&dir, id);
        let took = start.elapsed();
        println!("keeping and dropping a 32 MB copy: {took:?}");
        assert!(took.as_secs_f64() < 20.0, "{took:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
