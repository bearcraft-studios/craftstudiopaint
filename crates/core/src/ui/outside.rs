//! A file another program changed since this app last read or wrote it: looked at before it is written
//! over. Its size and the time it was last changed are compared with what they were; a file of the
//! same size with another time is read again and compared whole, while it isn't a very large one. A
//! changed one is asked about: written over, saved elsewhere, or left. (The question is ours: what
//! others do there isn't known.) The apps tell the time of each file they hand over
//! ([`Ui::file_time`]) and what they find at a file's place before they write there
//! ([`Ui::changed_outside`]). What is written belongs to the document it was made from, with the
//! edits it had then, whatever was drawn or shown while the app wrote it.

use std::hash::Hasher;

use craftstudiopaint_engine::document::Document;

use crate::clip::losses::{Loss, losses};
use crate::editor::Editor;

use super::dialog::Dialog;
use super::{FileKind, Ui};

/// The largest file read again to compare it, bytes.
const MOST_READ: u64 = 64 << 20;

/// What a file was when this app last read or wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    size: u64,
    /// When it was last changed, as the system tells it (in its own unit), where it does.
    time: Option<i64>,
    /// Its contents' (none of a very large file: it isn't read again).
    hash: Option<u64>,
}

/// What is to be done about a file before it is written over (see [`Ui::changed_outside`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FileCheck {
    /// It is as it was: written over.
    Same,
    /// It may have changed: it is to be read and handed to `Session::looked_at`.
    Read,
    /// It was changed: nothing is written, the user is asked.
    Changed,
}

fn hash(bytes: &[u8]) -> Option<u64> {
    let small = bytes.len() as u64 <= MOST_READ;
    small.then(|| {
        let mut h = std::hash::DefaultHasher::new();
        h.write(bytes);
        h.finish()
    })
}

impl Seen {
    pub fn of(bytes: &[u8], time: Option<i64>) -> Seen {
        Seen { size: bytes.len() as u64, time, hash: hash(bytes) }
    }

    /// The same, last changed at `time`.
    pub(crate) fn at(self, time: Option<i64>) -> Seen {
        Seen { time, ..self }
    }

    /// Its size, time and contents' number, and the same put together again.
    pub(super) fn parts(&self) -> (u64, Option<i64>, Option<u64>) {
        (self.size, self.time, self.hash)
    }

    pub(super) fn from_parts(size: u64, time: Option<i64>, hash: Option<u64>) -> Seen {
        Seen { size, time, hash }
    }

    /// What a file of `size`, last changed at `time`, is beside this one (none: the system didn't tell).
    pub fn check(&self, size: Option<u64>, time: Option<i64>) -> FileCheck {
        match (size.map(|s| s == self.size), time.zip(self.time).map(|(now, was)| now == was)) {
            (Some(false), _) => FileCheck::Changed,
            (_, Some(true)) => FileCheck::Same,
            _ if self.size <= MOST_READ => FileCheck::Read,
            // too large to read again: told by its time alone, where there is one
            (_, Some(false)) => FileCheck::Changed,
            (_, None) => FileCheck::Same,
        }
    }

    /// Whether a file of `bytes` is the same.
    pub fn is(&self, bytes: &[u8]) -> bool {
        self.size == bytes.len() as u64 && self.hash == hash(bytes)
    }
}

/// A document's file as it was handed to the app to write: whose it is, the count of edits in it, what
/// it was saved without, and what it is.
#[derive(Clone, Debug)]
pub(crate) struct Writing {
    doc: u64,
    pub edits: u64,
    pub lost: Vec<Loss>,
    pub seen: Seen,
}

impl Writing {
    /// Document `doc` as it was after `edits` edits, made into `bytes`, a file of `kind`.
    pub(crate) fn of(doc: u64, edits: u64, document: &Document, kind: FileKind, bytes: &[u8]) -> Writing {
        let lost = if kind == FileKind::Clip { losses(document) } else { Vec::new() };
        Writing { doc, edits, lost, seen: Seen::of(bytes, None) }
    }
}

/// Whose file the app wrote last.
pub(super) enum Wrote {
    /// The shown document's, as it was handed over (none: not known, as it stands now).
    Shown(Option<Writing>),
    /// A document's put aside since: marked saved.
    Other,
}

/// The question's line for file `name` (`seen`: this app read or wrote it before).
fn changed_line(name: &str, seen: bool) -> String {
    let name: String = name.chars().take(60).collect();
    if seen {
        format!("\u{201C}{name}\u{201D} was changed by another program since it was opened. Overwrite it?")
    } else {
        format!("There is another \u{201C}{name}\u{201D} in the work's folder. Overwrite it?")
    }
}

/// The last part of a file's path inside a folder.
pub(super) fn plain(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl Ui {
    /// When the file the app hands over next (read or written) was last changed, as the system tells.
    pub fn file_time(&mut self, time: Option<i64>) {
        self.file_time = time;
    }

    /// The document shown was read from its own file, `seen`.
    pub(crate) fn saw(&mut self, seen: Seen) {
        let time = self.file_time.take();
        self.seen = Some(Seen { time, ..seen });
    }

    /// A document is handed to the app as a file: kept in mind until the app says it is written
    /// ([`Ui::saved`]).
    pub(crate) fn writing(&mut self, w: Writing) {
        self.writing = Some(w);
    }

    /// The file handed to the app last was written as `name` at `location`.
    pub(super) fn wrote(&mut self, name: &str, kind: FileKind, location: Option<&String>) -> Wrote {
        let time = self.file_time.take();
        let Some(mut w) = self.writing.take() else { return Wrote::Shown(None) };
        w.seen.time = time;
        if w.doc == self.doc_id {
            return Wrote::Shown(Some(w));
        }
        if let Some(t) = self.tabs.iter_mut().find(|t| t.doc_id == w.doc) {
            t.saved = Some(w.edits);
            t.on_disk = true;
            t.format = kind;
            t.lost = w.lost;
            t.seen = Some(w.seen);
            let stem = std::path::Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or(name);
            if !stem.is_empty() {
                t.name = stem.to_owned();
            }
            if let Some(l) = location {
                t.location = Some(l.clone());
            }
        }
        Wrote::Other
    }

    /// What is to be done before a file is written over: the shown document's own (`name` empty), or
    /// the one a work asked to be written into its folder as `name`. `size` and `time` are what the
    /// system says of the file there now (not asked when there is none).
    pub fn changed_outside(&mut self, name: &str, size: Option<u64>, time: Option<i64>) -> FileCheck {
        let check = if !name.is_empty() {
            self.story.check(name, size, time)
        } else if std::mem::take(&mut self.overwrite) {
            FileCheck::Same
        } else {
            self.seen.as_ref().map_or(FileCheck::Same, |s| s.check(size, time))
        };
        if check == FileCheck::Changed {
            self.ask_changed(name);
        }
        check
    }

    /// The file asked about ([`FileCheck::Read`]) read: true when it was changed (the user is asked,
    /// nothing is to be written).
    pub fn looked_at(&mut self, name: &str, bytes: &[u8]) -> bool {
        let same =
            if name.is_empty() { self.seen.as_ref().is_none_or(|s| s.is(bytes)) } else { self.story.same(name, bytes) };
        if !same {
            self.ask_changed(name);
        }
        !same
    }

    /// [`Ui::changed_outside`] of document `doc`'s own file. One put aside isn't asked about, it has no
    /// question to show: the user is told, and nothing is written.
    pub fn document_changed_outside(&mut self, doc: u64, size: Option<u64>, time: Option<i64>) -> FileCheck {
        if doc == self.doc_id {
            return self.changed_outside("", size, time);
        }
        let seen = self.tabs.iter().find(|t| t.doc_id == doc).and_then(|t| t.seen.as_ref());
        let check = seen.map_or(FileCheck::Same, |s| s.check(size, time));
        if check == FileCheck::Changed {
            self.tell_changed(doc);
        }
        check
    }

    /// [`Ui::looked_at`] of document `doc`'s own file.
    pub fn document_looked_at(&mut self, doc: u64, bytes: &[u8]) -> bool {
        if doc == self.doc_id {
            return self.looked_at("", bytes);
        }
        let same = self.tabs.iter().find(|t| t.doc_id == doc).and_then(|t| t.seen.as_ref()).is_none_or(|s| s.is(bytes));
        if !same {
            self.tell_changed(doc);
        }
        !same
    }

    fn tell_changed(&mut self, doc: u64) {
        let name = self.tabs.iter().find(|t| t.doc_id == doc).map(|t| t.name.chars().take(60).collect::<String>());
        self.tell(format!(
            "\u{201C}{}\u{201D} was changed by another program since it was opened. It wasn't saved: show it and save it again.",
            name.unwrap_or_default()
        ));
    }

    /// The question: a work's file waits for the answer.
    fn ask_changed(&mut self, name: &str) {
        self.saving_over = false;
        let work = !name.is_empty();
        let seen = !work || self.story.hold(name);
        let file = if work {
            plain(name).to_owned()
        } else {
            // (the system's address for a file says nothing to read: the document's name then)
            let place = self.location.as_deref().filter(|l| !l.contains("://")).unwrap_or_default();
            let last = place.rsplit(['/', '\\']).next().unwrap_or_default().to_owned();
            if last.is_empty() { self.file_name(self.format) } else { last }
        };
        // (one question for several files of a work: the first's)
        if !matches!(self.dialog, Some(Dialog::ChangedOutside { work: true, .. })) {
            self.dialog = Some(Dialog::ChangedOutside { why: changed_line(&file, seen), work });
        }
        self.bump();
    }

    /// The question's Overwrite.
    pub(super) fn overwrite_changed(&mut self, e: &mut Editor, work: bool) {
        if work {
            let again = self.story.release();
            self.requests.extend(again);
        } else {
            self.request_save(e);
            // (a question of its own first: nothing goes over the file then)
            self.overwrite = self.dialog.is_none();
        }
    }

    /// The question's Save as: the document as a new file, or the whole work as a new one.
    pub(super) fn save_changed_elsewhere(&mut self, e: &Editor, work: bool) {
        if work {
            self.story.drop_held();
            self.work_elsewhere();
        } else {
            self.save_elsewhere(e, self.format);
        }
    }

    /// The question's Cancel (or its close mark): nothing is written, what waited on the save stays
    /// undone.
    pub(super) fn leave_changed(&mut self) {
        self.story.drop_held();
        self.save_cancelled();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_told_by_its_size_and_time_and_read_again_when_only_its_time_differs() {
        let s = Seen::of(b"words", Some(7));
        assert_eq!(s.check(Some(5), Some(7)), FileCheck::Same);
        assert_eq!(s.check(Some(6), Some(7)), FileCheck::Changed, "another size, whatever its time");
        assert_eq!(s.check(Some(5), Some(8)), FileCheck::Read, "touched, perhaps with the same contents");
        assert!(s.is(b"words") && !s.is(b"sword") && !s.is(b"word"));
        // a system that doesn't tell one or the other
        assert_eq!(s.check(None, Some(7)), FileCheck::Same);
        assert_eq!(s.check(None, None), FileCheck::Read);
        assert_eq!(Seen::of(b"words", None).check(Some(5), Some(7)), FileCheck::Read);
        // a very large file isn't read again: its time alone tells, where there is one
        let large = Seen { size: MOST_READ + 1, time: Some(7), hash: None };
        assert_eq!(large.check(Some(MOST_READ + 1), Some(8)), FileCheck::Changed);
        assert_eq!(large.check(Some(MOST_READ + 1), None), FileCheck::Same);
    }
}
