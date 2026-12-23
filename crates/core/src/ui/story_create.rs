//! Story's page commands on one single illustration (no work open): Open page, Next Page, Add
//! Page, Add Page (Advanced), Import Page(s), Duplicate Page, Change page / project settings stay
//! live, and lead to the Create story folder dialog, which turns the open illustration into the
//! first page of a work in a folder of its own, then does what was asked.
//!
//! Facts (`measurements/story.md` §6 and the help pages): the menu lines are live without a work;
//! the dialog asks for where the management folder goes (Save to, the name), the View, the
//! Binding point and the Start page. Its rows' places and sizes, its first values and what the
//! other commands do straight after are GUESSES (not measured: one launch left to do).

use super::draw::{Align, Out, R};
use super::hits::{Action, FieldId, Hit};
use super::icons::Icon;
use super::layout::TEXT;
use super::story::{StoryAction, StoryDialog, TabKind, field_box, frame, label, ok_cancel, radio};
use super::theme::Theme;
use super::{Dialog, Ui, UiRequest};
use crate::editor::Editor;
use crate::pagefile::PageFile;
use crate::story::{Binding, PageSetup, Side, Work};

/// The dialog's size, units (GUESS).
pub const SIZE: (f32, f32) = (560.0, 236.0);

/// The Create story folder dialog: where the work goes, what it is called, how it is bound, and
/// the command that asked for it (done once the work is made).
#[derive(Clone, Debug, PartialEq)]
pub struct CreateStory {
    pub name: String,
    /// Save to's folder (the system's address for it, and how it reads).
    pub folder: Option<(String, String)>,
    pub binding: Binding,
    pub start: Side,
    /// View: Webtoon (else page by page).
    pub webtoon: bool,
    /// OK pressed before a folder was chosen: it goes on once one is.
    pub waiting: bool,
    pub then: StoryAction,
}

impl CreateStory {
    /// First values: left binding, the first page from the right (as New's comic page).
    pub fn new(name: String, folder: Option<(String, String)>, then: StoryAction) -> CreateStory {
        CreateStory { name, folder, binding: Binding::Left, start: Side::Right, webtoon: false, waiting: false, then }
    }

    /// Save to's line: the work's own folder inside the one picked.
    pub fn save_to(&self) -> String {
        self.folder.as_ref().map_or_else(String::new, |(_, shown)| {
            let sep = if shown.contains('\\') { '\\' } else { '/' };
            format!("{}{sep}{}", shown.trim_end_matches(['/', '\\']), self.name)
        })
    }
}

/// The open illustration on its way to being a work's first page.
#[derive(Clone, Debug)]
pub struct PageIn {
    pub name: String,
    pub setup: PageSetup,
    pub binding: Binding,
    pub start: Side,
    pub webtoon: bool,
    pub file: PageFile,
    pub then: StoryAction,
}

/// The commands that turn a single illustration into a work.
pub fn needs_work(a: StoryAction) -> bool {
    matches!(
        a,
        StoryAction::OpenPage
            | StoryAction::OpenPageTab
            | StoryAction::Next
            | StoryAction::Add
            | StoryAction::AddAdvanced
            | StoryAction::Import
            | StoryAction::Duplicate
            | StoryAction::PageSettings
            | StoryAction::ProjectSettings
    )
}

/// The dialog drawn in `r`.
pub fn draw(out: &mut Out, r: R, c: &CreateStory, th: &Theme, field: Option<FieldId>) {
    frame(out, r, "Create story folder", th);
    let at = |x: f32, y: f32, w: f32, h: f32| R::new(r.x + x, r.y + y, w, h);
    label(out, at(0.0, 40.0, 100.0, 22.0), "File name:", true, th);
    field_box(out, at(108.0, 36.0, 400.0, 26.0), c.name.clone(), Some(FieldId::DialogName), field, th);
    label(out, at(0.0, 74.0, 100.0, 22.0), "Save to(F):", true, th);
    field_box(out, at(108.0, 70.0, 366.0, 26.0), c.save_to(), None, field, th);
    let pick = at(482.0, 70.0, 26.0, 26.0);
    out.rect(pick, th.field);
    out.icon(pick, Icon::Open, 14.0, th.icon);
    out.hit(pick, Hit::Act(Action::Story(StoryAction::SaveTo)));
    let row = |out: &mut Out, y: f32, name: &str, on: [bool; 2], names: [&str; 2], acts: [StoryAction; 2]| {
        label(out, at(0.0, y - 11.0, 100.0, 22.0), name, true, th);
        for (k, ((on, name), act)) in on.into_iter().zip(names).zip(acts).enumerate() {
            radio(out, r.x + 124.0 + 146.0 * k as f32, r.y + y, on, name, Some(act), th);
        }
    };
    let view = [StoryAction::View(false), StoryAction::View(true)];
    row(out, 121.0, "View:", [!c.webtoon, c.webtoon], ["Page-by-page", "Webtoon"], view);
    let (left, right) = (c.binding == Binding::Left, c.start == Side::Left);
    let bind = [StoryAction::Bind(false), StoryAction::Bind(true)];
    row(out, 149.0, "Binding point:", [left, !left], ["Left binding", "Right binding"], bind);
    let start = [StoryAction::StartRight(false), StoryAction::StartRight(true)];
    row(out, 177.0, "Start page:", [right, !right], ["From left", "From right"], start);
    let note = "The open illustration becomes page 1.";
    out.text(at(8.0, 204.0, 300.0, 22.0), note.to_owned(), TEXT, th.text_disabled, Align::Left);
    ok_cancel(out, at(318.0, 200.0, 100.0, 26.0), at(430.0, 200.0, 100.0, 26.0), th);
}

impl Ui {
    /// A Story command with no work open: true when it is one that asks for the story folder (the
    /// dialog is up), false when it is not (the work's commands go on as before).
    pub(crate) fn story_single(&mut self, a: StoryAction) -> bool {
        if !needs_work(a) || !matches!(self.story.shown, TabKind::Document) {
            return false;
        }
        let (names, shown) = self.doc_names();
        let base = names.get(shown).cloned().unwrap_or_default();
        let name: String = base
            .trim_end_matches(['*', ' '])
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect::<String>()
            .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let name = if name.is_empty() { "Story".to_owned() } else { name };
        let d = CreateStory::new(name, self.story_folder.clone(), a);
        self.dialog = Some(Dialog::Story(Box::new(StoryDialog::Create(d))));
        true
    }

    /// The dialog's OK: the folder asked for first when none is chosen; then the open illustration
    /// is the first page of a new work, written with its management file, and the command that
    /// asked goes on (a page opened or "next" has nothing more to do: the one page stays open).
    pub(crate) fn create_story_ok(&mut self, e: &mut Editor, mut c: CreateStory) {
        let Some((folder, _)) = c.folder.clone() else {
            c.waiting = true;
            self.dialog = Some(Dialog::Story(Box::new(StoryDialog::Create(c))));
            self.requests.push(UiRequest::ChooseFolder);
            return;
        };
        if !matches!(self.story.shown, TabKind::Document) {
            return;
        }
        e.flush();
        let file = PageFile::page(e.document_to_keep(), e.layer(), e.quick_mask_layer(), None);
        let setup = PageSetup::of_document(e.document());
        self.place_page(
            PageIn { name: c.name, setup, binding: c.binding, start: c.start, webtoon: c.webtoon, file, then: c.then },
            folder,
        );
        self.bump();
    }

    /// The name is free in the folder (a taken one was numbered on): the work is made from the
    /// page, shown, written, and the command that asked goes on.
    pub(super) fn placed_page(&mut self, e: &mut Editor, p: PageIn, folder: String, name: String) {
        if !matches!(self.story.shown, TabKind::Document) {
            return;
        }
        let mut work = Work::from_page(&name, p.setup, p.binding, p.start, p.file);
        work.webtoon = p.webtoon;
        work.folder = Some(folder);
        work.sub = Some(name);
        work.selected = [0].into_iter().collect();
        let file = work.pages.first().map(|p| p.file.clone()).unwrap_or_default();
        let id = self.story.add(work, std::collections::HashMap::new());
        self.set_shown_kind(TabKind::Page { work: id, file });
        self.refresh_page_names();
        self.save_page(e);
        let done = matches!(
            p.then,
            StoryAction::OpenPage | StoryAction::OpenPageTab | StoryAction::Next | StoryAction::PageSettings
        );
        if !done {
            self.story_action(e, p.then);
        }
        self.bump();
    }
}
