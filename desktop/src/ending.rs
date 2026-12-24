//! The app ended other than by closing its window: the system signs out or shuts down, asks the app to
//! end, or a Mac's Quit does. Nothing can be asked then: what isn't saved is kept for the next start, as it
//! is every few minutes while the app runs, and no file of the person's is written.
//!
//! - Windows asks each window whether its session may end, then tells it that it does, and ends the app as
//!   the answer to that returns ([`message`]).
//! - Linux (and a Mac's `kill`) sends a signal (`signals`).
//! - A Mac's Quit, its session's end among them, ends the event loop with no window asked (`App::exiting`).

use std::sync::{Arc, Mutex, PoisonError, Weak, mpsc};
use std::time::Duration;

use craftstudiopaint_core::Session;
use craftstudiopaint_core::applog;

/// The documents open in the window.
static OPEN: Mutex<Option<Weak<Session>>> = Mutex::new(None);

/// How long the keeping may hold the end up. (Windows offers to end the app anyway some seconds in; what
/// is written by then stays.)
pub const MOST: Duration = Duration::from_secs(20);

/// `session` is what is kept as the app ends.
pub fn follow(session: &Arc<Session>) {
    *OPEN.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::downgrade(session));
}

/// Does `work` with what is open, on a thread of its own: this one may be in the middle of something that
/// holds the session. What it comes to is sent once it is done; none: nothing is open.
fn beside<T: Send + 'static>(work: impl FnOnce(&Session) -> T + Send + 'static) -> Option<mpsc::Receiver<T>> {
    let session = OPEN.lock().unwrap_or_else(PoisonError::into_inner).as_ref().and_then(Weak::upgrade)?;
    let (done, told) = mpsc::channel();
    let thread = std::thread::Builder::new().name("ending".into()).spawn(move || {
        let _ = done.send(work(&session));
    });
    if let Err(e) = thread {
        log::error!("no thread to keep what isn't saved on: {e}");
    }
    Some(told)
}

/// Keeps what isn't saved for the next start, waiting `most` at the longest; whether all of it is.
pub fn keep(most: Duration) -> bool {
    let Some(told) = beside(Session::keep_as_it_ends) else { return true };
    let kept = told.recv_timeout(most);
    match kept {
        Ok(true) => log::info!("the app is ended: nothing that isn't saved is lost"),
        Ok(false) => log::warn!("the app is ended: something not saved wasn't kept"),
        Err(_) => log::warn!("the app is ended before all that isn't saved could be kept"),
    }
    kept.unwrap_or(false)
}

/// The system ends the app: keeps what isn't saved, and the log says that it closed.
fn ended() {
    keep(MOST);
    applog::log_app_closed();
}

/// Takes a message of the window's about the end of the system's session. Asked whether it may end, the
/// keeping begins (another app may hold the end up, or call it off: nothing is changed by it); told that it
/// does, all of it is kept once this returns.
#[cfg(windows)]
pub fn message(msg: u32, wparam: usize) {
    use windows::Win32::UI::WindowsAndMessaging::{WM_ENDSESSION, WM_QUERYENDSESSION};
    match msg {
        WM_QUERYENDSESSION => {
            log::info!("the system's session is about to end");
            let _ = beside(Session::keep_settings);
        }
        // (0: it was called off)
        WM_ENDSESSION if wparam != 0 => ended(),
        _ => {}
    }
}

/// From now on the system's asking the app to end (a session ending, `kill`, Ctrl+C) keeps what isn't
/// saved first.
#[cfg(unix)]
pub fn watch() {
    signals::before_ending(ended);
}

#[cfg(unix)]
#[allow(unsafe_code)]
mod signals;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A session of its own folder with a document that isn't saved, the one that is kept as the app ends;
    /// one test at a time.
    pub(crate) struct Unsaved {
        pub session: Option<Arc<Session>>,
        dir: std::path::PathBuf,
        _one: std::sync::MutexGuard<'static, ()>,
    }

    impl Unsaved {
        pub(crate) fn new(name: &str) -> Unsaved {
            static ONE: Mutex<()> = Mutex::new(());
            let one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
            let dir = std::env::temp_dir().join(format!("craftstudiopaint-ending-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let session = Session::new();
            session.set_settings_folder(dir.to_string_lossy().into_owned());
            session.with_editor(|e| {
                e.add_layer();
                e.rename_layer("Not saved");
            });
            follow(&session);
            Unsaved { session: Some(session), dir, _one: one }
        }

        /// How many files are kept for the next start.
        pub(crate) fn kept(&self) -> usize {
            let files = std::fs::read_dir(self.dir.join("recovery")).into_iter().flatten().flatten();
            files.filter(|f| !f.file_name().to_string_lossy().ends_with(".lock")).count()
        }

        /// The app stopped and started again: whether the document is open as it was.
        pub(crate) fn comes_back(&mut self) -> bool {
            if let Some(session) = self.session.take().map(|s| Arc::downgrade(&s)) {
                // (a thread that kept it may hold it a moment longer)
                let began = std::time::Instant::now();
                while session.strong_count() > 0 && began.elapsed() < Duration::from_secs(60) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            let next = Session::new();
            next.set_settings_folder(self.dir.to_string_lossy().into_owned());
            next.with_editor(|e| e.document().all().iter().any(|l| l.name == "Not saved"))
        }
    }

    impl Drop for Unsaved {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn what_isnt_saved_is_kept_while_the_ending_waits_and_no_longer_than_asked() {
        let mut open = Unsaved::new("keep");
        assert_eq!(open.kept(), 0);
        // the session held by this very thread: the end isn't held up for good
        let session = open.session.clone().expect("open");
        let began = std::time::Instant::now();
        assert!(!session.with_editor(|_| keep(Duration::from_millis(50))));
        assert!(began.elapsed() < Duration::from_secs(5));
        drop(session);
        assert!(keep(Duration::from_secs(60)));
        assert_eq!(open.kept(), 2);
        assert!(open.comes_back());
        // nothing open any more: nothing to wait for
        assert!(keep(Duration::ZERO));
    }
}
