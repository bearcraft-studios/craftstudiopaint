//! File › Save over the document's own file. A `.clip` file may hold what this app doesn't read: it
//! goes back with the save, so most of them are saved in place; where something would be lost
//! ([`crate::clip::losses`]) the person is told what, in one line, and the save goes to a new file,
//! the old one left as it was. What a file was once saved without isn't asked about again.

use crate::clip::losses::{Loss, losses, project_keeps, reason, what};
use crate::editor::Editor;

use super::dialog::Dialog;
use super::{FileKind, Ui, UiRequest};

impl FileKind {
    /// The format a save asked for as this kind is written in at the place named `name`. A place just
    /// `picked` says a document's format by its name (`.clip`, else a project file). The document's own
    /// file keeps the format it has whatever it is called: written as the other, what the file holds
    /// that this app doesn't read would be gone without a word.
    pub fn written_at(self, name: &str, picked: bool) -> FileKind {
        if picked && self.is_document() { FileKind::document_of(name) } else { self }
    }
}

impl Ui {
    /// Save: back to the document's file in its format, or asked where when it has none (or it
    /// has the old project extension: saved anew as `.craft`, the old file left as it was); a
    /// `.clip` whose save would lose something asks first, and goes to a new file.
    pub(super) fn request_save(&mut self, e: &mut Editor) {
        let old = format!(".{}", crate::files::OLD_EXTENSION);
        let known = self
            .location
            .clone()
            .filter(|l| self.on_disk && !(self.format == FileKind::Project && l.to_ascii_lowercase().ends_with(&old)));
        self.saving_over = known.is_some() && self.format == FileKind::Clip;
        if self.saving_over {
            e.flush();
            let doc = e.document();
            let lost: Vec<Loss> = losses(doc).into_iter().filter(|l| !self.lost.contains(l)).collect();
            if !lost.is_empty() {
                self.saving_over = false;
                // a project keeps what is this app's own; what the file alone holds stays a `.clip`'s
                let kind = if project_keeps(&lost) { FileKind::Project } else { FileKind::Clip };
                self.dialog = Some(Dialog::SaveElsewhere { why: reason(doc, &lost), kind });
                self.bump();
                return;
            }
        }
        // (a duplicate asked for before that came to nothing isn't this one)
        self.duplicating = None;
        match known {
            Some(l) => self.ask_save(self.format, Some(l)),
            None => self.save_somewhere(e, self.format),
        }
    }

    /// The shown document's save asked of the app: at `location`, or asked where.
    fn ask_save(&mut self, kind: FileKind, location: Option<String>) {
        self.asked_doc = Some(self.doc_id);
        self.asking = location.is_none();
        self.requests.push(UiRequest::Save { name: self.file_name(kind), kind, ask: location.is_none(), location });
    }

    /// The document saved in a place to be picked, as `kind`: a `.clip` that would lose something asks
    /// first.
    pub(super) fn save_somewhere(&mut self, e: &mut Editor, kind: FileKind) {
        self.saving_over = false;
        if self.asks_clip(e, kind, None) {
            return;
        }
        self.ask_save(kind, None);
    }

    /// Whether the person is asked first: the document as a `.clip` would lose something they weren't
    /// told of. `place`: the file's name and place, once picked.
    fn asks_clip(&mut self, e: &mut Editor, kind: FileKind, place: Option<(String, String)>) -> bool {
        if kind != FileKind::Clip {
            return false;
        }
        e.flush();
        let doc = e.document();
        let told = self.clip_told.as_ref().filter(|t| t.0 == self.doc_id).map(|t| t.1.as_slice()).unwrap_or_default();
        let lost: Vec<Loss> = losses(doc).into_iter().filter(|l| !self.lost.contains(l) && !told.contains(l)).collect();
        if lost.is_empty() {
            return false;
        }
        let why = format!("{} Save it as .clip all the same?", what(doc, &lost));
        if let Some((_, location)) = &place {
            self.place_waits(location);
        }
        self.clip_place = place;
        self.dialog = Some(Dialog::WorkAsk { why, then: super::story_save::Then::Clip });
        self.bump();
        true
    }

    /// The app has a place for the document, to be written as `kind`: false when the person is asked
    /// first (a name typed with `.clip` says the format only now).
    pub fn place_chosen(&mut self, e: &mut Editor, name: &str, location: &str, kind: FileKind) -> bool {
        self.asking = false;
        // (another canvas shown by now: it was asked about when it was)
        self.asked_doc.is_some_and(|d| d != self.doc_id)
            || !self.asks_clip(e, kind, Some((name.to_owned(), location.to_owned())))
    }

    /// The question's OK: the `.clip` written to the place picked, or a place asked for.
    pub(super) fn save_clip_anyway(&mut self, e: &mut Editor) {
        self.clip_told = Some((self.doc_id, losses(e.document())));
        match self.clip_place.take() {
            Some((name, location)) => {
                // (what is at that place was agreed to as it was picked)
                self.overwrite = true;
                self.asked_doc = Some(self.doc_id);
                self.requests.push(UiRequest::Save {
                    name,
                    kind: FileKind::Clip,
                    ask: false,
                    location: Some(location),
                });
            }
            None => self.ask_save(FileKind::Clip, None),
        }
    }

    /// The document the last save asked for is of.
    pub(crate) fn asked_document(&self) -> u64 {
        self.asked_doc.unwrap_or(self.doc_id)
    }

    /// The shown document's number.
    pub(crate) fn shown_document(&self) -> u64 {
        self.doc_id
    }

    /// The editor of document `doc`, put aside.
    pub(crate) fn parked_editor(&self, doc: u64) -> Option<&Editor> {
        self.tabs.iter().find(|t| t.doc_id == doc)?.editor.as_deref()
    }

    /// The shown document isn't what its file holds, whatever is drawn or not.
    pub(crate) fn not_saved(&mut self) {
        self.saved = Some(u64::MAX);
        self.bump();
    }

    /// Document `doc` couldn't be written as `name` at `location`: told `reason`. When its own file is
    /// `gone` its next save asks where.
    pub fn save_failed(&mut self, doc: u64, name: &str, location: &str, reason: &str, gone: bool) {
        self.asking = false;
        self.duplicating = None;
        self.saving_over = false;
        self.overwrite = false;
        let name: String = name.chars().take(60).collect();
        let own = if doc == self.doc_id {
            Some((&mut self.location, &mut self.on_disk))
        } else {
            self.tabs.iter_mut().find(|t| t.doc_id == doc).map(|t| (&mut t.location, &mut t.on_disk))
        };
        let own = own.filter(|(l, _)| gone && l.as_deref() == Some(location));
        let said = if let Some((place, on_disk)) = own {
            (*place, *on_disk) = (None, false);
            format!(
                "{name} couldn't be saved: its file was moved, renamed or deleted, or may no longer be written. Save it again to choose where."
            )
        } else {
            format!("{name} couldn't be saved ({reason}).")
        };
        self.tell(said);
    }

    /// The question's OK: a new file asked for, in the format that keeps most.
    pub(super) fn save_elsewhere(&mut self, e: &Editor, kind: FileKind) {
        // (what a new .clip goes without was told)
        self.clip_told = Some((self.doc_id, losses(e.document())));
        self.duplicating = None;
        self.ask_save(kind, None);
    }

    /// The document was written to a file of `kind`: what that file was saved without is known.
    pub(super) fn written_without(&mut self, e: &Editor, kind: FileKind) {
        self.saving_over = false;
        self.lost = if kind == FileKind::Clip { losses(e.document()) } else { Vec::new() };
    }

    /// Whether the save asked for last goes over the document's own `.clip` file.
    pub(crate) fn saving_over(&self) -> bool {
        self.saving_over
    }
}

#[cfg(test)]
mod tests {
    use super::FileKind;

    #[test]
    fn a_documents_own_file_keeps_its_format_whatever_it_is_called() {
        // saved in place: a .clip opened from a copy named otherwise stays a .clip, a project a project
        assert_eq!(FileKind::Clip.written_at("Page.clip.bak", false), FileKind::Clip);
        assert_eq!(FileKind::Clip.written_at("document 1000012345", false), FileKind::Clip);
        assert_eq!(FileKind::Project.written_at("Renamed.clip", false), FileKind::Project);
        // a place just picked: the name chosen says which
        assert_eq!(FileKind::Project.written_at("Page.CLIP", true), FileKind::Clip);
        assert_eq!(FileKind::Clip.written_at("Page.craft", true), FileKind::Project);
        // an export is what was asked for
        assert_eq!(FileKind::Png.written_at("Page.clip", true), FileKind::Png);
        assert_eq!(FileKind::Png.written_at("Page.clip", false), FileKind::Png);
    }
}
