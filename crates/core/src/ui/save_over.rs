//! File › Save over the document's own file. A `.clip` file may hold what this app doesn't read: it
//! goes back with the save, so most of them are saved in place; where something would be lost
//! ([`crate::clip::losses`]) the person is told what, in one line, and the save goes to a new file,
//! the old one left as it was. What a file was once saved without isn't asked about again.

use crate::clip::losses::{Loss, losses, project_keeps, reason};
use crate::editor::Editor;

use super::dialog::Dialog;
use super::{FileKind, Ui, UiRequest};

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
        self.requests.push(UiRequest::Save {
            name: self.file_name(self.format),
            kind: self.format,
            ask: known.is_none(),
            location: known,
        });
    }

    /// The question's OK: a new file asked for, in the format that keeps most.
    pub(super) fn save_elsewhere(&mut self, kind: FileKind) {
        self.requests.push(UiRequest::Save { name: self.file_name(kind), kind, ask: true, location: None });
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
