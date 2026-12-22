//! The export preview's picture and file size: the file written in memory off the interface's
//! thread, once for what is set. While its quality is being dragged nothing is written; what is set
//! while a file is being written is written next, the settings in between never.

use std::sync::Arc;

use parking_lot::Mutex;

use crate::editor::Editor;
use crate::files::ExportOptions;
use crate::ui::FileKind;

/// What a preview is made from: the settings, and the document's change.
type Key = (FileKind, ExportOptions, u64);

/// The export as it comes out: straight RGBA, and its file's size where the preview tells it.
#[derive(Debug)]
pub(crate) struct Written {
    pub size: Option<usize>,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Default)]
pub(super) struct ExportLook {
    done: Option<(Key, Arc<Written>)>,
    /// Being written, and where it is put when it is.
    working: Option<(Key, Arc<Mutex<Option<Written>>>)>,
    /// How many were written: each picture's version.
    pub written: u64,
    /// What the preview shows, written yet or not.
    wanted: Option<Key>,
}

impl ExportLook {
    /// The preview shows `kind` with `options`: written when it isn't yet, unless `held` (a slider is
    /// still being dragged).
    pub fn follow(&mut self, e: &Editor, kind: FileKind, options: &ExportOptions, held: bool) {
        let key = (kind, options.clone(), e.edits());
        self.wanted = Some(key.clone());
        if !self.late() || self.working.is_some() || (held && self.done.is_some()) {
            return;
        }
        let place = Arc::new(Mutex::new(None));
        let (doc, to, o) = (e.document().clone(), place.clone(), options.clone());
        let work = move || {
            let made = crate::files::written_picture(&doc, kind, &o);
            let made = made.unwrap_or_else(|| {
                let picture = crate::files::export_picture(&doc, &o);
                Written {
                    size: None,
                    width: picture.width(),
                    height: picture.height(),
                    rgba: crate::files::straight(&picture),
                }
            });
            *to.lock() = Some(made);
        };
        match std::thread::Builder::new().name("export preview".into()).spawn(work) {
            Ok(_) => self.working = Some((key, place)),
            Err(e) => log::warn!("the export preview's thread: {e}"),
        }
    }

    /// Takes in what was written since; true when something was.
    pub fn collect(&mut self) -> bool {
        // (a thread that fell over leaves its place empty and to us alone)
        let Some((key, place)) = self.working.take() else { return false };
        let made = place.lock().take();
        match made {
            Some(made) => self.done = Some((key, Arc::new(made))),
            None if Arc::strong_count(&place) > 1 => {
                self.working = Some((key, place));
                return false;
            }
            None => {
                let (width, height, rgba) = (1, 1, vec![0; 4]);
                self.done = Some((key, Arc::new(Written { size: None, width, height, rgba })));
            }
        }
        self.written += 1;
        true
    }

    pub fn working(&self) -> bool {
        self.working.is_some()
    }

    /// Whether what is wanted isn't there yet.
    fn late(&self) -> bool {
        self.done.as_ref().map(|(k, _)| k) != self.wanted.as_ref()
    }

    /// The file's size, once what is shown is what is set.
    pub fn size(&self) -> Option<usize> {
        self.done.as_ref().filter(|_| !self.late()).and_then(|(_, w)| w.size)
    }

    /// The last one written (none yet: nothing shows).
    pub fn picture(&self) -> Option<&Arc<Written>> {
        self.done.as_ref().map(|(_, w)| w)
    }
}
