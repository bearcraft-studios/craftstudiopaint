//! What the recovery data holds of the interface's documents (`crate::recovery`): which aren't saved,
//! each as it is handed over, and one open again after the app stopped: not saved, yet with its place.

use super::outside::Seen;
use super::story::TabKind;
use super::{FileKind, Ui};
use crate::editor::Editor;
use crate::recovery::{Found, Unsaved};

impl Ui {
    /// The open documents that changed since they were saved, with their editors: the shown one's and
    /// the others' (a work's page manager has none of its own to lose).
    fn changed<'a>(&'a self, e: &'a Editor) -> Vec<(u64, &'a Editor, Option<&'a super::DocTab>)> {
        let shown = self.saved.unwrap_or(0) != e.edits() && !matches!(self.story.shown, TabKind::Manager { .. });
        let mut out = Vec::new();
        if shown {
            out.push((self.doc_id, e, None));
        }
        for (i, t) in self.tabs.iter().enumerate() {
            if i != self.active_tab
                && !matches!(t.kind, TabKind::Manager { .. })
                && let Some(ed) = t.editor.as_deref().filter(|ed| t.saved.unwrap_or(0) != ed.edits())
            {
                out.push((t.doc_id, ed, Some(t)));
            }
        }
        out
    }

    /// Each document not saved: its number and the count of edits made to it.
    pub(crate) fn unsaved_docs(&self, e: &Editor) -> Vec<(u64, u64)> {
        self.changed(e).into_iter().map(|(doc, ed, _)| (doc, ed.edits())).collect()
    }

    /// The documents of `docs` not saved, as they are, to be kept.
    pub(crate) fn unsaved_to_keep(&self, e: &Editor, docs: &[u64]) -> Vec<Unsaved> {
        let changed = self.changed(e).into_iter().filter(|(doc, ..)| docs.contains(doc));
        changed
            .map(|(doc, ed, tab)| {
                let (name, format, kind) = match tab {
                    Some(t) => (&t.name, t.format, &t.kind),
                    None => (&self.name, self.format, &self.story.shown),
                };
                let (on_disk, place, seen) = match tab {
                    Some(t) => (t.on_disk, &t.location, &t.seen),
                    None => (self.on_disk, &self.location, &self.seen),
                };
                // a work's page: its own file in the work's folder, where that is a path
                let page = match kind {
                    TabKind::Page { work, file } => self.story.work(*work).and_then(|w| {
                        let folder = w.work.folder.as_ref().filter(|f| !f.contains("://"))?;
                        let sub = w.work.sub.as_deref().unwrap_or_default();
                        let path = std::path::Path::new(folder).join(sub).join(file);
                        Some((path.to_string_lossy().into_owned(), w.seen.get(file).cloned()))
                    }),
                    _ => place.clone().filter(|_| on_disk).map(|l| (l, seen.clone())),
                };
                let (location, seen) = page.map_or((None, None), |(l, s)| (Some(l), s));
                let (document, chosen) = (ed.document_to_keep(), ed.layer());
                Unsaved { doc, edits: ed.edits(), name: name.clone(), format, location, seen, document, chosen }
            })
            .collect()
    }

    /// A document an earlier run left opened again, not saved: Save goes back to its file where the data
    /// holds all of it, else asks where. Its number.
    pub(crate) fn recovered(&mut self, e: &mut Editor, f: &Found) -> u64 {
        let back = f.whole && f.location.is_some();
        // (a .clip whose data couldn't keep all of the file is a project from here on)
        let format = if f.whole { f.format } else { FileKind::Project };
        let name = if f.name.trim().is_empty() { "Illustration" } else { &f.name };
        let place = f.location.clone().filter(|_| back);
        self.leave_dialog(e);
        self.add_doc(e, f.document.clone(), name, back, place, format);
        e.select_layer(f.chosen);
        self.saved = Some(u64::MAX);
        self.seen = if back { f.seen.clone() } else { None };
        if f.asked {
            self.save_resumes();
        }
        self.doc_id
    }

    /// Told when `n` documents an earlier run left weren't opened: the app stopped each time they were.
    pub(crate) fn tell_passed_over(&mut self, n: usize) {
        let what = if n == 1 { "A document that wasn't".to_owned() } else { format!("{n} documents that weren't") };
        self.tell(format!(
            "{what} saved can't be opened now: the app stopped twice while opening it. It is kept, and tried again at the next start."
        ));
    }

    /// Told once they are open: `names`, the documents that came back.
    pub(crate) fn tell_recovered(&mut self, names: &[String]) {
        let line = match names {
            [] => return,
            [one] => {
                let one: String = one.chars().take(60).collect();
                format!(
                    "\u{201C}{one}\u{201D} wasn't saved when the app last stopped. It is open again as it was: save it to keep it."
                )
            }
            many => format!(
                "{} documents weren't saved when the app last stopped. They are open again as they were: save those to keep.",
                many.len()
            ),
        };
        // (the only one, its save cut short: nothing to tell once that is done)
        self.recovered_told = (names.len() == 1 && self.resumed.is_some()).then(|| line.clone());
        self.tell(line);
    }
}

impl Seen {
    /// Kept in a record.
    pub(crate) fn to_json(&self) -> serde_json::Value {
        let (size, time, hash) = self.parts();
        serde_json::json!({ "size": size, "time": time, "hash": hash })
    }

    /// Read back from one (none: not one).
    pub(crate) fn from_json(v: &serde_json::Value) -> Option<Seen> {
        let size = v.get("size")?.as_u64()?;
        Some(Seen::from_parts(size, v.get("time").and_then(|t| t.as_i64()), v.get("hash").and_then(|h| h.as_u64())))
    }
}
