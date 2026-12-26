//! Saving a work's pages and its management file into its folder. A page's file holds what this app
//! doesn't read as any other: it goes back with the save, and a save that would lose some of it asks
//! first, offering the whole work as a new one (a page can't leave its work), the old one left as it
//! was. The management file goes back whole too (`story::book`). A file that can't be written, or that
//! another program changed, stays to be written; files of pages taken out are removed only once all
//! the others are there. A work put into a folder never goes over another one's.

use std::collections::HashMap;
use std::sync::Arc;

use super::dialog::Dialog;
use super::outside::{FileCheck, Seen, plain};
use super::story::{After, FolderJob, Job, NewComic, PAGES_OPEN_TEXT, PageItem, StoryState, TabKind};
use super::{Pending, Ui, UiRequest};
use crate::clip::losses::{self, Loss, losses, project_keeps};
use crate::editor::Editor;
use crate::pagefile::PageFile;
use crate::story::{self, Binding, Work};

/// What a work's question goes on with ([`Dialog::WorkAsk`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// The shown page written over its file all the same.
    Page,
    /// The whole work saved as a new one.
    NewWork,
    /// The chosen pages put into one spread all the same.
    Combine { drop_empty: bool },
    /// The chosen spread cut in two all the same.
    Split,
    /// The document written as a `.clip` all the same (`save_over`).
    Clip,
    /// A strip's files written over those of that name (`webtoon`).
    Strip,
}

/// A work on its way into a folder: a new one, or an open one saved as another (its number).
#[derive(Clone, Debug)]
enum Put {
    New(Box<NewComic>),
    Whole(u64),
    /// The open illustration, the first page of a new work.
    Page(Box<super::story_create::PageIn>),
}

/// Where a work is being put: the folder once picked, and the name tried there (numbered after the
/// first try), since a work of that name may be there already.
#[derive(Clone, Debug)]
pub struct Placing {
    put: Put,
    folder: Option<String>,
    name: String,
    tries: u32,
}

/// The most names tried.
const MOST_TRIES: u32 = 999;

impl Placing {
    /// The name tried: the work's, then numbered as the app numbers new documents' names.
    fn tried(&self) -> String {
        if self.tries == 0 { self.name.clone() } else { format!("{} {}", self.name, self.tries + 1) }
    }

    /// The management file a work of that name would have there.
    fn file(&self) -> String {
        let n = self.tried();
        format!("{n}/{n}.{}", story::MANAGEMENT_EXTENSION)
    }
}

pub(super) const PAGE_STAYS_TEXT: &str = "A page can't leave its work. Save the whole work as a new one?";
const NEW_WORK_ASK: &str = "Save the whole work as a new one?";
const PAGE_ANYWAY_ASK: &str = "Save the page all the same?";
pub(super) const MANAGEMENT_TEXT: &str =
    "Parts of the work's management file can't be kept. Save the whole work as a new one?";

impl FolderJob {
    /// File `name` of work `id` to write into `folder`.
    fn of_work(id: u64, folder: String, name: String, bytes: PageFile, after: After) -> FolderJob {
        FolderJob { work: Some(id), ..FolderJob::new(folder, name, Job::Bytes(bytes), after) }
    }
}

impl StoryState {
    /// The job the app asks about by `name`: the first waiting under it, not being written nor held.
    fn waiting(&self, name: &str) -> Option<usize> {
        self.jobs.iter().position(|j| j.name == name && !j.taken && !j.held)
    }

    /// The job to write a work's file `name`, and what that file was when the work last read or wrote
    /// it.
    fn known(&self, name: &str) -> Option<(&FolderJob, Option<&Seen>)> {
        let j = self.jobs.get(self.waiting(name)?)?;
        let w = self.work(j.work?)?;
        Some((j, w.seen.get(plain(name))))
    }

    /// See [`Ui::changed_outside`]: a file in a work's folder that the work never read or wrote is
    /// another's.
    pub(super) fn check(&self, name: &str, size: Option<u64>, time: Option<i64>) -> FileCheck {
        match self.known(name) {
            Some((j, _)) if j.sure => FileCheck::Same,
            Some((_, Some(s))) => s.check(size, time),
            Some((_, None)) => FileCheck::Changed,
            None => FileCheck::Same,
        }
    }

    /// Whether `bytes` are a work's file `name` as the work last read or wrote it.
    pub(super) fn same(&self, name: &str, bytes: &[u8]) -> bool {
        self.known(name).is_none_or(|(_, s)| s.is_some_and(|s| s.is(bytes)))
    }

    /// Job `name` waits for the answer about its file; whether that file was the work's before.
    pub(super) fn hold(&mut self, name: &str) -> bool {
        let seen = self.known(name).is_none_or(|(_, s)| s.is_some());
        if let Some(j) = self.waiting(name).and_then(|k| self.jobs.get_mut(k)) {
            j.held = true;
        }
        seen
    }

    /// The jobs held go over what is there: asked for again.
    pub(super) fn release(&mut self) -> Vec<UiRequest> {
        let mut again = Vec::new();
        for j in &mut self.jobs {
            if std::mem::take(&mut j.held) {
                j.sure = true;
                again.push(UiRequest::WriteInFolder { folder: j.folder.clone(), name: j.name.clone() });
            }
        }
        again
    }

    /// The jobs held given up: their files stay to be written.
    pub(super) fn drop_held(&mut self) {
        let (held, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.jobs).into_iter().partition(|j| j.held);
        self.jobs = rest;
        for j in &held {
            self.not_written(j);
        }
    }

    fn not_written(&mut self, j: &FolderJob) {
        let file = plain(&j.name);
        let Some(w) = j.work.and_then(|id| self.work_mut(id)) else { return };
        match w.work.pages.iter_mut().find(|p| p.file == file) {
            Some(p) => p.unwritten = true,
            None if file.ends_with(&format!(".{}", story::MANAGEMENT_EXTENSION)) => w.work.unwritten = true,
            None => {}
        }
    }
}

/// A work's file's name inside the folder its work is in (which may be one picked, the work's own
/// inside it).
fn path_in(work: &Work, file: &str) -> String {
    match &work.sub {
        Some(s) => format!("{s}/{file}"),
        None => file.to_owned(),
    }
}

impl Ui {
    /// Whether a tab is the manager of a work of which something isn't in its folder yet.
    pub(super) fn work_unsaved(&self, kind: &TabKind) -> bool {
        matches!(kind, TabKind::Manager { work } if self.story.work(*work).is_some_and(|w| w.work.unsaved()))
    }

    /// The work's files that changed written into its folder (its pages not yet written, then its
    /// management file when it changed), and `gone`'s files removed from it after. A management file
    /// that wouldn't go back whole asks first: nothing is written.
    pub(crate) fn write_work(&mut self, id: u64, gone: &[String]) {
        let Some(w) = self.story.work_mut(id) else { return };
        w.gone.extend(gone.iter().cloned());
        let Some(folder) = w.work.folder.clone() else { return };
        let cmc = w.work.unwritten.then(|| w.work.cmc());
        if matches!(cmc, Some((_, false))) {
            self.dialog = Some(Dialog::WorkAsk { why: MANAGEMENT_TEXT.to_owned(), then: Then::NewWork });
            self.bump();
            return;
        }
        let mut files = Vec::new();
        for p in w.work.pages.iter_mut().filter(|p| p.unwritten) {
            p.unwritten = false;
            files.push((p.file.clone(), p.bytes.clone()));
        }
        if let Some((bytes, _)) = cmc {
            w.work.unwritten = false;
            w.work.keep_cmc(&bytes);
            files.push((format!("{}.{}", w.work.name, story::MANAGEMENT_EXTENSION), PageFile::other(bytes)));
        }
        let files: Vec<_> = files.into_iter().map(|(f, b)| (path_in(&w.work, &f), b)).collect();
        for (name, bytes) in files {
            self.push_job(FolderJob::of_work(id, folder.clone(), name, bytes, After::Nothing));
        }
        self.work_written(id);
    }

    /// Once nothing of work `id` waits to be written: the files of the pages taken out removed.
    fn work_written(&mut self, id: u64) {
        if self.story.jobs.iter().any(|j| j.work == Some(id)) {
            return;
        }
        let Some(w) = self.story.work_mut(id).filter(|w| !w.work.unsaved()) else { return };
        let Some(folder) = w.work.folder.clone() else { return };
        let mut remove = Vec::new();
        for f in std::mem::take(&mut w.gone) {
            if !w.work.pages.iter().any(|p| p.file == f) {
                w.seen.remove(&f);
                remove.push(UiRequest::RemoveInFolder { folder: folder.clone(), name: path_in(&w.work, &f) });
            }
        }
        self.requests.extend(remove);
    }

    pub(super) fn push_job(&mut self, j: FolderJob) {
        // a file asked for again replaces what was waiting under its name (not what is being written):
        // the app, asked for it once, takes the newest
        let same = |o: &FolderJob| !o.taken && o.folder == j.folder && o.name == j.name;
        let asked = self.story.jobs.iter().any(|o| same(o) && !o.held);
        self.story.jobs.retain(|o| !same(o));
        if !asked {
            self.requests.push(UiRequest::WriteInFolder { folder: j.folder.clone(), name: j.name.clone() });
        }
        self.story.jobs.push(j);
    }

    /// Save where a work shows: the page open, or (its manager) all of the work not written yet. A page
    /// whose save would lose something asks first. True when the shown tab is a work's.
    pub(crate) fn save_page(&mut self, e: &mut Editor) -> bool {
        match self.story.shown.clone() {
            TabKind::Document => false,
            TabKind::Manager { work } => {
                if self.story.work(work).is_some_and(|w| w.work.unsaved()) {
                    self.write_work(work, &[]);
                } else if let Some(then) = self.pending.take() {
                    self.close_then(e, then);
                }
                true
            }
            TabKind::Page { .. } => {
                let lost = self.page_losses(e);
                if lost.is_empty() {
                    return self.write_page(e);
                }
                // (what only this app's layers hold was never in the page's file: none of that is lost
                // there, and a new work's page couldn't keep it either)
                let (ask, then) =
                    if project_keeps(&lost) { (PAGE_ANYWAY_ASK, Then::Page) } else { (NEW_WORK_ASK, Then::NewWork) };
                let why = format!("{} {ask}", losses::what(e.document(), &lost));
                self.dialog = Some(Dialog::WorkAsk { why, then });
                self.bump();
                true
            }
        }
    }

    /// What saving the shown page would lose that it wasn't already saved without.
    fn page_losses(&self, e: &mut Editor) -> Vec<Loss> {
        e.flush();
        losses(e.document()).into_iter().filter(|l| !self.lost.contains(l)).collect()
    }

    /// Save as where a work shows: a page can't leave its work, so the whole work is offered as a new
    /// one, after a question that says what the page would lose. True when the shown tab is a work's.
    pub(super) fn save_page_as(&mut self, e: &mut Editor) -> bool {
        match &self.story.shown {
            TabKind::Document => return false,
            TabKind::Manager { .. } => self.work_elsewhere(),
            TabKind::Page { .. } => {
                let lost = self.page_losses(e);
                let what = losses::what(e.document(), &lost);
                let why = if what.is_empty() { PAGE_STAYS_TEXT.to_owned() } else { format!("{what} {NEW_WORK_ASK}") };
                self.dialog = Some(Dialog::WorkAsk { why, then: Then::NewWork });
            }
        }
        self.bump();
        true
    }

    /// The shown page's file made from the editor and written into the work's folder (with what else of
    /// the work waits); the tab clean once written. False when the page isn't a work's any more.
    fn write_page(&mut self, e: &mut Editor) -> bool {
        let TabKind::Page { work, file } = self.story.shown.clone() else { return false };
        e.flush();
        // (a transform under way isn't in the file: it may still be called off)
        let doc = e.document_to_keep();
        let (edits, lost) = (e.edits(), losses(&doc));
        let Some(w) = self.story.work_mut(work) else { return false };
        let Some(i) = w.work.pages.iter().position(|p| p.file == file) else { return false };
        let Some(folder) = w.work.folder.clone() else { return false };
        // (its file is made when the app asks for it to be written, without the interface waiting)
        let before = w.work.pages.get(i).and_then(|p| p.preview.clone());
        w.work.set_page(i, PageFile::page(doc, e.layer(), e.quick_mask_layer(), before));
        let name = path_in(&w.work, &file);
        let bytes = w.work.pages.get_mut(i).map(|p| {
            p.unwritten = false;
            p.bytes.clone()
        });
        if let Some(bytes) = bytes {
            let after = After::PageSaved { work, file, edits, lost };
            self.push_job(FolderJob::of_work(work, folder, name, bytes, after));
        }
        self.write_work(work, &[]);
        true
    }

    /// A work's question answered yes.
    pub(super) fn work_asked(&mut self, e: &mut Editor, then: Then) {
        let page = self.story.shown_work().zip(self.story_page());
        match (then, page) {
            (Then::Page, _) => {
                self.write_page(e);
            }
            (Then::NewWork, _) => self.work_elsewhere(),
            (Then::Clip, _) => self.save_clip_anyway(e),
            (Then::Strip, _) => self.write_strip(e),
            (Then::Combine { drop_empty }, Some((id, i))) => self.combine_pages(e, id, i, drop_empty, true),
            (Then::Split, Some((id, i))) => self.split_page(e, id, i, true),
            _ => {}
        }
        self.bump();
    }

    /// A folder asked for: what an earlier asking was for is let go.
    pub(super) fn ask_folder(&mut self) {
        self.story.open_in = None;
        self.story.placing = None;
        self.requests.push(UiRequest::ChooseFolder);
    }

    /// The shown work saved as a new one: the folder it goes into asked for.
    pub(super) fn work_elsewhere(&mut self) {
        let shown = self.story.shown_work().and_then(|id| self.story.work(id));
        let Some((id, name)) = shown.map(|w| (w.id, w.work.name.clone())) else { return };
        self.ask_folder();
        self.story.placing = Some(Placing { put: Put::Whole(id), folder: None, name, tries: 0 });
    }

    /// The folder picked for a work being saved as a new one: true when one was.
    pub(super) fn place_folder(&mut self, location: &str) -> bool {
        let Some(p) = self.story.placing.as_mut().filter(|p| p.folder.is_none()) else { return false };
        p.folder = Some(location.to_owned());
        self.try_place();
        true
    }

    /// The open illustration put into `folder` as the first page of a new work.
    pub(super) fn place_page(&mut self, p: super::story_create::PageIn, folder: String) {
        let name = p.name.clone();
        self.story.placing = Some(Placing { put: Put::Page(Box::new(p)), folder: Some(folder), name, tries: 0 });
        self.try_place();
    }

    /// A new work put into `folder`.
    pub(super) fn place_new(&mut self, n: NewComic, folder: String) {
        let name = n.name.clone();
        self.story.placing = Some(Placing { put: Put::New(Box::new(n)), folder: Some(folder), name, tries: 0 });
        self.try_place();
    }

    /// Whether a work of the name tried is in the folder already is asked of the app: its management
    /// file read.
    fn try_place(&mut self) {
        if let Some(p) = &self.story.placing
            && let Some(folder) = p.folder.clone()
        {
            self.requests.push(UiRequest::ReadInFolder { folder, name: p.file() });
        }
    }

    /// The answer ([`Ui::read_in_folder`]): a name taken has the next one tried, a free one is the
    /// work's. True when the file was asked for here.
    pub(super) fn place_answer(&mut self, e: &mut Editor, name: &str, there: bool) -> bool {
        let placing = self.story.placing.as_mut();
        let Some(p) = placing.filter(|p| p.folder.is_some() && p.file() == name) else { return false };
        if there && p.tries < MOST_TRIES {
            p.tries += 1;
            self.try_place();
            return true;
        }
        let Some(p) = self.story.placing.take().filter(|_| !there) else { return true };
        let name = p.tried();
        let Some(folder) = p.folder else { return true };
        match p.put {
            Put::New(n) => {
                let mut work = if n.cover {
                    Work::new_covered(&name, n.setup(), n.binding, n.pages, n.spreads)
                } else {
                    Work::new(&name, n.setup(), n.binding, n.start, n.pages, n.spreads)
                };
                work.folio = n.folio;
                work.folder = Some(folder);
                work.sub = Some(name);
                let id = self.story.add(work, HashMap::new());
                self.write_work(id, &[]);
                self.show_manager(e, id);
            }
            Put::Whole(id) => self.placed_whole(e, id, folder, &name),
            Put::Page(p) => self.placed_page(e, *p, folder, name),
        }
        self.bump();
        true
    }

    /// Open work `id` is now the one named `name` in `folder`: every page of it written there, the
    /// page shown as it stands, with its management file; nothing in the old one's place is touched.
    fn placed_whole(&mut self, e: &mut Editor, id: u64, folder: String, name: &str) {
        self.story.jobs.retain(|j| j.work != Some(id) || j.taken);
        let Some(w) = self.story.work_mut(id) else { return };
        // (what of the old management file could be read goes along)
        let cmc = w.work.cmc_bytes();
        w.work.keep_cmc(&cmc);
        w.work.folder = Some(folder);
        w.work.sub = Some(name.to_owned());
        w.work.name = name.to_owned();
        w.work.unwritten = true;
        for p in &mut w.work.pages {
            p.unwritten = true;
        }
        w.seen.clear();
        w.gone.clear();
        self.refresh_page_names();
        let shown = matches!(&self.story.shown, TabKind::Page { work, .. } if *work == id);
        if !(shown && self.write_page(e)) {
            self.write_work(id, &[]);
        }
    }

    /// The bytes of a file asked for by `UiRequest::WriteInFolder`.
    #[cfg(test)]
    pub fn folder_bytes(&mut self, e: &Editor, name: &str) -> Result<Vec<u8>, String> {
        self.folder_making(e, name)?()
    }

    /// What makes the bytes of a file asked for by `UiRequest::WriteInFolder`, all it needs taken.
    pub(crate) fn folder_making(&mut self, e: &Editor, name: &str) -> Result<super::Making, String> {
        let making = self.folder_work(e, name)?;
        Ok(Box::new(move || crate::whole(making()?)))
    }

    /// [`Ui::folder_making`] before the file is looked at.
    fn folder_work(&mut self, e: &Editor, name: &str) -> Result<super::Making, String> {
        let none = "Nothing is waiting to be written there.";
        let k = self.story.waiting(name).ok_or(none)?;
        let job = self.story.jobs.get_mut(k).ok_or(none)?;
        job.taken = true;
        match job.job.clone() {
            Job::Bytes(b) => {
                let folder = self.page_store.clone();
                Ok(Box::new(move || b.bytes_in(folder.as_ref().map(|f| f.folder())).map(Arc::unwrap_or_clone)))
            }
            Job::Strip { work, settings, parts } => self.strip_making(e, work, settings, parts),
            Job::Export { work, item, kind, options, range } => {
                let page = self.export_page(e, work, item, &options, range)?;
                Ok(Box::new(move || crate::files::export_bytes(&page()?, kind, &options)))
            }
            Job::Picture { document, comp, kind, options } => Ok(Box::new(move || {
                let mut doc = Arc::unwrap_or_clone(document);
                doc.apply_comp_named(&comp);
                crate::files::export_bytes(&doc, kind, &options)
            })),
            Job::Pdf { work, items, options, range } => {
                let left = self.story.work(work).is_none_or(|w| w.work.binding == Binding::Left);
                let mut sources = Vec::new();
                for item in items {
                    sources.push(self.export_page(e, work, item, &options, range)?);
                }
                Ok(Box::new(move || {
                    let mut pages = Vec::new();
                    for page in sources {
                        let doc = page()?;
                        let picture = crate::files::export_picture(&doc, &options);
                        pages.push(crate::pdf::page(&picture, options.out_dpi(doc.dpi), &options.pdf)?);
                    }
                    let profile = if options.icc { crate::icc::srgb_profile() } else { Vec::new() };
                    Ok(crate::pdf::pdf_pages(&pages, &options.pdf, &profile, crate::APP_NAME, left))
                }))
            }
        }
    }

    /// What makes a page of work `id` as an export takes it: with its layer comp, its numbers on it, the half
    /// asked for, cut to the export range.
    fn export_page(
        &self,
        e: &Editor,
        id: u64,
        item: PageItem,
        o: &crate::files::ExportOptions,
        range: u8,
    ) -> Result<impl FnOnce() -> Result<craftstudiopaint_engine::document::Document, String> + Send + use<>, String>
    {
        let unread = "The page couldn't be read.";
        let PageItem { item, comp } = item;
        let page = self.page_source(e, id, item.file).ok_or(unread)?;
        let work = self.story.work(id).map(|w| w.work.clone());
        let (folio, info) = (o.folio, o.story);
        Ok(move || {
            let mut doc = page.document().ok_or(unread)?;
            if let Some(comp) = comp {
                doc.apply_comp_named(&comp);
            }
            let Some(w) = work else { return Ok(story::export_document(&doc, item.half)) };
            let doc = w.numbered(item.file, &doc, folio, info);
            Ok(story::cropped(&story::export_document(&doc, item.half), &w.setup, range))
        })
    }

    /// A file asked for by `UiRequest::WriteInFolder` was written (`ok`) or not (it stays to be
    /// written).
    pub fn written_in_folder(&mut self, e: &mut Editor, name: &str, ok: bool) {
        let time = self.file_time.take();
        let jobs = &self.story.jobs;
        let taken = jobs.iter().position(|j| j.name == name && j.taken);
        let Some(k) = taken.or_else(|| jobs.iter().position(|j| j.name == name)) else { return };
        let job = self.story.jobs.remove(k);
        if !ok {
            self.story.not_written(&job);
            self.pending = None;
            self.bump();
            return;
        }
        // what is there now is known, while the work still is in that place
        if let (Some(id), Job::Bytes(b)) = (job.work, &job.job)
            && let Some(w) = self.story.work_mut(id)
            && w.work.folder.as_ref() == Some(&job.folder)
            && path_in(&w.work, plain(name)) == name
        {
            w.seen.insert(plain(name).to_owned(), b.seen(time));
        }
        if let Job::Bytes(b) = &job.job
            && let Some(why) = b.left()
        {
            self.story.comp_left.push((plain(name).to_owned(), why.to_owned()));
        }
        // a page saved is its file from now on, unless it was saved again since
        if let (Some(id), Job::Bytes(b)) = (job.work, &job.job)
            && let Some(made) = b.settled()
            && let Some(w) = self.story.work_mut(id)
            && let Some(i) = w.work.pages.iter().position(|p| p.bytes.same(b))
        {
            let unwritten = w.work.pages.get(i).is_some_and(|p| p.unwritten);
            w.work.set_page(i, made);
            if let Some(p) = w.work.pages.get_mut(i) {
                p.unwritten = unwritten;
            }
        }
        match job.after {
            After::PageSaved { work, file, edits, lost } => {
                let kind = TabKind::Page { work, file };
                if self.story.shown == kind {
                    self.saved = Some(edits);
                    self.on_disk = true;
                    self.lost = lost;
                    if let Some(then) = self.pending.take() {
                        self.close_then(e, then);
                    }
                } else if let Some(t) = self.tabs.iter_mut().find(|t| t.kind == kind) {
                    t.saved = Some(edits);
                    t.lost = lost;
                }
            }
            After::BatchDone => {
                self.story.strip_page = std::sync::Arc::default();
                self.dialog = Some(Dialog::Message("The batch export is complete.".to_owned()));
            }
            After::Nothing => {}
        }
        // (told once, with the last of them)
        if !self.story.comp_left.is_empty() && !self.story.jobs.iter().any(|j| j.work.is_some()) {
            let left = std::mem::take(&mut self.story.comp_left);
            let files: Vec<&str> = left.iter().map(|(f, _)| f.as_str()).collect();
            let why = left.first().map_or("", |(_, why)| why);
            self.tell(format!("The layer comp wasn't applied to {}: {why}", files.join(", ")));
        }
        if let Some(id) = job.work {
            self.work_written(id);
            // the manager's tab closing, or the app: once all of the work is there
            let all = self.story.work(id).is_some_and(|w| !w.work.unsaved())
                && !self.story.jobs.iter().any(|j| j.work == Some(id));
            if all
                && self.story.shown == (TabKind::Manager { work: id })
                && let Some(then) = self.pending.take()
            {
                self.close_then(e, then);
            }
        }
        self.bump();
    }

    /// Closing the shown tab: a work's manager closes the work, refused while its pages are open
    /// (ours), asked about while something of it isn't saved. True when the close was taken here.
    pub(crate) fn close_story_tab(&mut self, e: &mut Editor) -> bool {
        let TabKind::Manager { work } = self.story.shown.clone() else { return false };
        let pages_open = self.tabs.iter().any(|t| matches!(&t.kind, TabKind::Page { work: w, .. } if *w == work));
        if pages_open {
            self.tell(PAGES_OPEN_TEXT.to_owned());
        } else {
            self.close_then(e, Pending::Close);
        }
        true
    }

    /// The shown document closed, a work with its manager's tab.
    pub(super) fn close_shown(&mut self, e: &mut Editor) -> bool {
        let shown = self.story.shown.clone();
        let closed = self.close_doc(e);
        if let TabKind::Manager { work } = shown
            && closed
        {
            self.story.works.retain(|w| w.id != work);
        }
        closed
    }
}
