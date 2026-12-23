//! The files being opened and saved off the interface's thread: told on the canvas while they are
//! ("Opening...", "Saving..."), and none twice at once.

use super::Ui;
use super::build::text_width;
use super::dialog::Pending;
use super::draw::{Align, Out, R};
use super::layout::TEXT;
use super::theme::Theme;

/// A file on its way.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Filing {
    saving: bool,
    place: String,
    /// The document's change as it was asked for.
    edits: u64,
}

impl Ui {
    /// The file at `place` is about to be opened, or (`saving`) written with the document's change
    /// `edits`: false when just that is under way already (a second tap), and nothing is to be done.
    /// [`Ui::file_ends`] once it is done.
    pub fn file_begins(&mut self, saving: bool, place: &str, edits: u64) -> bool {
        // (changed since, a save has something new to write)
        if self.filing.iter().any(|f| f.saving == saving && f.place == place && (!saving || f.edits == edits)) {
            return false;
        }
        self.filing.push(Filing { saving, place: place.to_owned(), edits });
        self.bump();
        true
    }

    /// The file at `place` was opened or written, or couldn't be.
    pub fn file_ends(&mut self, saving: bool, place: &str) {
        if let Some(i) = self.filing.iter().position(|f| f.saving == saving && f.place == place) {
            self.filing.remove(i);
            self.bump();
        }
    }

    /// The app is asked to close: true when a file is being written, and it closes (or asks about what
    /// isn't saved) once that is done.
    pub(super) fn quit_waits_for_files(&mut self) -> bool {
        let writing = self.filing.iter().any(|f| f.saving);
        // (a save the question asked for closes the app by itself)
        if writing && !matches!(self.pending, Some(Pending::Quit | Pending::QuitNext)) {
            self.quit_waits = true;
        }
        writing
    }

    /// Whether the app was to close once the files were written, and they are: asked once.
    pub(crate) fn quit_due(&mut self) -> bool {
        !self.filing.iter().any(|f| f.saving) && std::mem::take(&mut self.quit_waits)
    }

    /// What is told of the file being worked on (they go one after another).
    pub(super) fn filing_words(&self) -> Option<&'static str> {
        self.filing.first().map(|f| if f.saving { "Saving\u{2026}" } else { "Opening\u{2026}" })
    }
}

/// The sign, at the top of the canvas window's middle.
pub(super) fn draw(out: &mut Out, canvas: R, words: &str, th: &Theme) {
    let (w, h) = (text_width(words, TEXT) + 28.0, 26.0);
    let r = R::new(canvas.x + (canvas.w - w) / 2.0, canvas.y + 10.0, w, h);
    out.round(r, th.bar, h / 2.0);
    out.outline(r, th.menu_rim, 1.0, h / 2.0);
    out.text(r, words, TEXT, th.text, Align::Centre);
}
