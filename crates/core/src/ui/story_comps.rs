//! Layer comps over a work's pages: Story › Apply layer comps..., the comp of one name applied to each page
//! that has it (the official help: pages without it stay as they are; an open page changes in its tab, to be
//! saved as any change is; the others' files are written), and what a batch export asks about them.

use super::Ui;
use super::dialog::Dialog;
use super::story::{ApplyComps, StoryDialog, TabKind};
use crate::editor::Editor;

impl Ui {
    /// The editor of page `file` of work `id`, where the page is open.
    fn page_editor<'a>(&'a self, e: &'a Editor, id: u64, file: &str) -> Option<&'a Editor> {
        let is = |k: &TabKind| matches!(k, TabKind::Page { work, file: f } if *work == id && f == file);
        if is(&self.story.shown) {
            return Some(e);
        }
        self.tabs.iter().find(|t| is(&t.kind)).and_then(|t| t.editor.as_deref())
    }

    /// The names of the layer comps of page `i` of work `id`, as it stands.
    pub(super) fn page_comps(&self, e: &Editor, id: u64, i: usize) -> Vec<String> {
        let Some(p) = self.story.work(id).and_then(|w| w.work.pages.get(i)) else { return Vec::new() };
        match self.page_editor(e, id, &p.file) {
            Some(ed) => ed.comps().list.iter().map(|c| c.name.clone()).collect(),
            None => p.bytes.comp_names().to_vec(),
        }
    }

    /// The names of the layer comps in work `id`'s pages, each once (none: in the document shown).
    pub(super) fn comp_names(&self, e: &Editor, id: Option<u64>) -> Vec<String> {
        let all: Vec<String> = match id {
            Some(id) => {
                let count = self.story.work(id).map_or(0, |w| w.work.pages.len());
                (0..count).flat_map(|i| self.page_comps(e, id, i)).collect()
            }
            None => e.comps().list.iter().map(|c| c.name.clone()).collect(),
        };
        let mut out: Vec<String> = Vec::new();
        for name in all {
            if !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }

    /// Whether a page of the work shown has a layer comp.
    pub(super) fn has_comps(&self, e: &Editor) -> bool {
        let Some(id) = self.story.shown_work() else { return false };
        let count = self.story.work(id).map_or(0, |w| w.work.pages.len());
        (0..count).any(|i| !self.page_comps(e, id, i).is_empty())
    }

    /// The pages chosen in the shown work's manager, or the page open.
    fn chosen_pages(&self) -> Vec<usize> {
        match &self.story.shown {
            TabKind::Manager { work } => {
                self.story.work(*work).map(|w| w.work.selected.iter().copied().collect()).unwrap_or_default()
            }
            _ => self.story_page().into_iter().collect(),
        }
    }

    pub(super) fn ask_apply_comps(&mut self, e: &Editor) {
        let Some(id) = self.story.shown_work() else { return };
        let names = self.comp_names(e, Some(id));
        if names.is_empty() {
            return;
        }
        let can_select = self.chosen_pages().into_iter().any(|i| !self.page_comps(e, id, i).is_empty());
        let a = ApplyComps { names, chosen: 0, selected: false, can_select };
        self.dialog = Some(Dialog::Story(Box::new(StoryDialog::ApplyComps(a))));
    }

    /// The comp chosen applied to the pages asked for.
    pub(super) fn apply_comps(&mut self, e: &mut Editor, a: &ApplyComps) {
        let (Some(id), Some(name)) = (self.story.shown_work(), a.names.get(a.chosen)) else { return };
        let count = self.story.work(id).map_or(0, |w| w.work.pages.len());
        let pages = if a.selected { self.chosen_pages() } else { (0..count).collect() };
        for i in pages {
            if !self.page_comps(e, id, i).contains(name) {
                continue;
            }
            let Some(file) = self.story.work(id).and_then(|w| w.work.pages.get(i)).map(|p| p.file.clone()) else {
                continue;
            };
            let kind = TabKind::Page { work: id, file };
            if self.story.shown == kind {
                apply(e, name);
            } else if let Some(ed) = self.tabs.iter_mut().find(|t| t.kind == kind).and_then(|t| t.editor.as_mut()) {
                apply(ed, name);
            } else if let Some(w) = self.story.work_mut(id)
                && let Some(p) = w.work.pages.get(i)
            {
                let with = p.bytes.with_comp(name);
                w.work.set_page(i, with);
            }
        }
        self.write_work(id, &[]);
        self.bump();
    }
}

fn apply(e: &mut Editor, name: &str) {
    let id = e.comps().list.iter().find(|c| c.name == *name).map(|c| c.id);
    if let Some(id) = id {
        e.apply_comp(id);
    }
}
