//! The signals that ask the app to end, on Linux and a Mac: SIGTERM (a session ending, `kill`), SIGHUP (the
//! terminal or the session it was started from closing) and SIGINT (Ctrl+C there). A handler may do next to
//! nothing, so it only writes to a pipe, and a thread that reads it does the work; the signal's own action
//! then ends the app, as whoever sent it expects.

use std::ffi::c_int;
use std::sync::atomic::{AtomicI32, Ordering};

const SIGNALS: [c_int; 3] = [libc::SIGTERM, libc::SIGHUP, libc::SIGINT];

/// The pipe's end for writing, -1 without one.
static PIPE: AtomicI32 = AtomicI32::new(-1);

extern "C" fn told(signal: c_int) {
    // (each of them fits a byte)
    let byte = signal as u8;
    // SAFETY: write may be called in a signal's handler; the descriptor stays open for good
    unsafe { libc::write(PIPE.load(Ordering::Relaxed), std::ptr::from_ref(&byte).cast(), 1) };
}

/// Has `work` done, on a thread of its own, before one of [`SIGNALS`] ends the app.
pub fn before_ending(work: impl FnOnce() + Send + 'static) {
    let mut ends = [-1; 2];
    // SAFETY: room for the pipe's two descriptors
    if unsafe { libc::pipe(ends.as_mut_ptr()) } != 0 {
        log::warn!("no pipe for the signals to end: {}", std::io::Error::last_os_error());
        return;
    }
    let [read, write] = ends;
    let waiting = std::thread::Builder::new().name("signals".into()).spawn(move || {
        let Some(signal) = next(read) else { return };
        log::info!("signal {signal} asks the app to end");
        work();
        // SAFETY: the signal's own action put back, then sent to this process again: it ends by it
        unsafe {
            libc::signal(signal, libc::SIG_DFL);
            libc::kill(libc::getpid(), signal);
        }
    });
    if let Err(e) = waiting {
        log::warn!("no thread for the signals to end: {e}");
        return;
    }
    PIPE.store(write, Ordering::Relaxed);
    SIGNALS.into_iter().for_each(handle);
}

/// The next signal told through the pipe's end `read` (none: it broke).
fn next(read: c_int) -> Option<c_int> {
    let mut byte = 0u8;
    loop {
        // SAFETY: the pipe's own end, open for good, and room for the byte
        match unsafe { libc::read(read, std::ptr::from_mut(&mut byte).cast(), 1) } {
            1 => return Some(c_int::from(byte)),
            -1 if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted => {}
            _ => return None,
        }
    }
}

/// [`told`] called for `signal`, unless the app was started to ignore it (`nohup`).
fn handle(signal: c_int) {
    // SAFETY: zeroed, then filled in as sigaction(2) takes it; the handler only writes to the pipe
    let set = unsafe {
        let mut was: libc::sigaction = std::mem::zeroed();
        if libc::sigaction(signal, std::ptr::null(), &mut was) == 0 && was.sa_sigaction == libc::SIG_IGN {
            return;
        }
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = told as extern "C" fn(c_int) as usize;
        action.sa_flags = libc::SA_RESTART;
        libc::sigemptyset(&mut action.sa_mask);
        libc::sigaction(signal, &action, std::ptr::null_mut())
    };
    if set != 0 {
        log::warn!("signal {signal} isn't handled: {}", std::io::Error::last_os_error());
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;

    /// Set for this test's program run again: the file its work writes.
    const FILE: &str = "CRAFTSTUDIOPAINT_ENDING_TEST";

    #[test]
    fn a_signal_to_end_has_the_work_done_first_and_ends_the_app_by_that_signal() {
        if let Some(file) = std::env::var_os(FILE) {
            let ready = std::path::PathBuf::from(&file).with_extension("ready");
            super::before_ending(move || {
                // (longer than the signal itself would take)
                std::thread::sleep(std::time::Duration::from_millis(200));
                std::fs::write(file, "done").expect("written");
            });
            std::fs::write(ready, "").expect("written");
            std::thread::sleep(std::time::Duration::from_secs(60));
            return;
        }
        for signal in super::SIGNALS {
            let file = std::env::temp_dir().join(format!("craftstudiopaint-signal-{signal}-{}", std::process::id()));
            let ready = file.with_extension("ready");
            let mut app = std::process::Command::new(std::env::current_exe().expect("this program"))
                .args([
                    "--exact",
                    "ending::signals::tests::a_signal_to_end_has_the_work_done_first_and_ends_the_app_by_that_signal",
                ])
                .env(FILE, &file)
                .spawn()
                .expect("run again");
            while !ready.exists() {
                assert!(app.try_wait().expect("asked").is_none(), "it ended before it was told to");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            // SAFETY: a signal to the program just started
            unsafe { libc::kill(app.id() as libc::pid_t, signal) };
            assert_eq!(app.wait().expect("ended").signal(), Some(signal));
            assert_eq!(std::fs::read_to_string(&file).ok().as_deref(), Some("done"));
            let _ = (std::fs::remove_file(&file), std::fs::remove_file(&ready));
        }
    }
}
