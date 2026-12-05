//! A crash in native code (a driver's, or the system's under the app) written into the log as it
//! happens: what stopped the app, where, and which file that is in. A panic is the app's own and
//! its hook writes it; this is for what no hook sees. On Windows so far: the app's filter for the
//! exceptions nothing handled writes the lines, then hands on to the filter there was before it
//! and to the system's own report.
//!
//! The filter runs in a process that is already broken, so it takes no memory and no lock of the
//! app's: its lines are put together on its stack and written straight to the log's file.
//!
//! Also the system's name and version, for the log's first lines.
#![allow(unsafe_code)]
// (the lines are put together on every system, and written on Windows so far)
#![cfg_attr(not(windows), allow(dead_code))]

use std::fmt::Write;

/// What marks a native crash's lines in a log (after the time and the level).
pub(crate) const MARK: &str = " crash: native: ";

/// The most a crash's line takes, bytes.
const LINE_MOST: usize = 240;

/// A line put together without taking memory: what fits [`LINE_MOST`], the rest dropped.
pub(crate) struct Line {
    bytes: [u8; LINE_MOST],
    len: usize,
}

impl Line {
    pub(crate) const fn new() -> Line {
        Line { bytes: [0; LINE_MOST], len: 0 }
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or(&[])
    }

    /// Ends the line, whatever was dropped from it.
    fn end(&mut self) {
        self.len = self.len.min(LINE_MOST - 1);
        let _ = self.write_str("\n");
    }
}

impl Write for Line {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        for &b in s.as_bytes() {
            let Some(slot) = self.bytes.get_mut(self.len) else { break };
            *slot = b;
            self.len += 1;
        }
        Ok(())
    }
}

/// An exception's code in the log's words.
fn code_words(code: u32) -> &'static str {
    match code {
        0xC000_0005 => "access violation",
        0xC000_00FD => "stack overflow",
        0xC000_001D => "illegal instruction",
        0xC000_0096 => "privileged instruction",
        0xC000_0094 => "integer division by zero",
        0xC000_0006 => "a page that couldn't be read in",
        0xC000_0409 => "stack buffer overrun",
        0xC000_0374 => "heap corruption",
        0xE06D_7363 => "C++ exception",
        0x8000_0003 => "breakpoint",
        _ => "exception",
    }
}

/// A crash line's start, as the log's other lines start: the time of day (UTC), the level, the mark.
fn head(line: &mut Line, unix_ms: i64) {
    let ms = unix_ms.rem_euclid(86_400_000);
    let _ = write!(
        line,
        "{:02}:{:02}:{:02}.{:03} ERROR{MARK}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    );
}

/// A crash's first line: what stopped the app and the address of the code that did,
/// `14:03:07.250 ERROR crash: native: access violation (0xC0000005) at 0x7FF6A1B2C3D4`.
pub(crate) fn crash_line(line: &mut Line, unix_ms: i64, code: u32, address: usize) {
    head(line, unix_ms);
    let _ = write!(line, "{} (0x{code:08X}) at 0x{address:X}", code_words(code));
    line.end();
}

/// A crash's second line: the file the address is in, by its name alone (never its folder, which
/// may name the person), and how far into it: `... crash: native: in driver.dll + 0x1A2B`.
pub(crate) fn where_line(line: &mut Line, unix_ms: i64, path: &[u16], offset: usize) {
    head(line, unix_ms);
    let _ = line.write_str("in ");
    let name = path.rsplit(|c| *c == u16::from(b'\\') || *c == u16::from(b'/')).next().unwrap_or(path);
    for c in char::decode_utf16(name.iter().copied()).take(120) {
        let _ = line.write_char(c.unwrap_or('?'));
    }
    let _ = write!(line, " + 0x{offset:X}");
    line.end();
}

/// The system the app runs on, for the log: its name, its version where the system tells it, and
/// what the app was built for.
pub(crate) fn system_said() -> String {
    #[cfg(windows)]
    let name = windows::version();
    #[cfg(not(windows))]
    let name = std::env::consts::OS.to_owned();
    format!("{name} ({})", std::env::consts::ARCH)
}

/// Has a crash in native code written into `file`, the log's, from here on (the last file named,
/// when there are several).
pub(crate) fn watch(file: &std::fs::File) {
    #[cfg(windows)]
    windows::watch(file);
    #[cfg(not(windows))]
    let _ = file;
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::os::windows::io::IntoRawHandle;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

    use super::Line;

    /// The system's record of an exception.
    /// (Laid out as the system does: not every field is read here.)
    #[allow(dead_code)]
    #[repr(C)]
    struct Record {
        code: u32,
        flags: u32,
        record: *const Record,
        address: *const c_void,
        parameters: u32,
        information: [usize; 15],
    }

    /// What the system hands a filter.
    /// (Laid out as the system does: not every field is read here.)
    #[allow(dead_code)]
    #[repr(C)]
    struct Pointers {
        record: *const Record,
        context: *const c_void,
    }

    type Filter = unsafe extern "system" fn(*const Pointers) -> i32;

    /// The system's version, as it fills it in.
    /// (Laid out as the system does: not every field is read here.)
    #[allow(dead_code)]
    #[repr(C)]
    struct Version {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(filter: Option<Filter>) -> Option<Filter>;
        fn WriteFile(file: *mut c_void, bytes: *const u8, len: u32, written: *mut u32, overlapped: *mut c_void) -> i32;
        fn FlushFileBuffers(file: *mut c_void) -> i32;
        fn GetModuleHandleExW(flags: u32, address: *const u16, module: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, len: u32) -> u32;
        #[cfg(test)]
        fn SetErrorMode(mode: u32) -> u32;
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(version: *mut Version) -> i32;
    }

    /// The module an address is in, its use count left alone.
    const FROM_ADDRESS: u32 = 0x4 | 0x2;
    /// A filter's answer that lets the system go on to its own handling.
    const GO_ON: i32 = 0;
    /// The longest file path asked for, UTF-16 units.
    const PATH_MOST: usize = 260;

    /// The log's file as the filter writes to it: a handle of its own onto the same file, never
    /// closed (a run names one folder, a few at most).
    static LOG: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    /// The filter there was before the app's, handed on to.
    static BEFORE: OnceLock<Option<Filter>> = OnceLock::new();
    /// The filter is at work (a second crash meanwhile writes nothing).
    static WRITING: AtomicBool = AtomicBool::new(false);

    pub(super) fn watch(file: &std::fs::File) {
        let Ok(own) = file.try_clone() else { return };
        LOG.store(own.into_raw_handle(), Ordering::Release);
        // SAFETY: `crashed` is a filter as the system calls one, and is there for the whole run.
        BEFORE.get_or_init(|| unsafe { SetUnhandledExceptionFilter(Some(crashed)) });
    }

    /// Writes `line` straight to the log's file and has the system put it on the disk.
    fn write(line: &Line) {
        let file = LOG.load(Ordering::Acquire);
        if file.is_null() {
            return;
        }
        let bytes = line.as_bytes();
        let mut written = 0u32;
        // SAFETY: the handle is the log's own and never closed, and the bytes and the count
        // written outlive the calls.
        unsafe {
            WriteFile(file, bytes.as_ptr(), bytes.len() as u32, &mut written, std::ptr::null_mut());
            FlushFileBuffers(file);
        }
    }

    /// The app's filter: the crash's lines into the log, then on to the filter before it.
    unsafe extern "system" fn crashed(info: *const Pointers) -> i32 {
        if !WRITING.swap(true, Ordering::AcqRel) {
            // SAFETY: the system hands its filter the exception's record, read here and no further
            // (and either pointer may still be null).
            let (code, address) = unsafe { info.as_ref().and_then(|i| i.record.as_ref()) }
                .map_or((0, 0), |r| (r.code, r.address as usize));
            let now = super::super::unix_now_ms();
            let mut line = Line::new();
            super::crash_line(&mut line, now, code, address);
            write(&line);
            // which file that address is in, asked once the first line is in the log (the answer
            // comes from the system's loader, which a crash may have left in any state)
            let mut module = std::ptr::null_mut();
            let mut path = [0u16; PATH_MOST];
            // SAFETY: the address is only looked up, never read; the path's buffer is as long as
            // the call is told.
            let len = unsafe {
                if GetModuleHandleExW(FROM_ADDRESS, address as *const u16, &mut module) == 0 {
                    0
                } else {
                    GetModuleFileNameW(module, path.as_mut_ptr(), PATH_MOST as u32) as usize
                }
            };
            if let Some(path) = path.get(..len).filter(|p| !p.is_empty()) {
                let mut line = Line::new();
                super::where_line(&mut line, now, path, address.wrapping_sub(module as usize));
                write(&line);
            }
            WRITING.store(false, Ordering::Release);
        }
        match BEFORE.get().copied().flatten() {
            // SAFETY: the filter the system had before the app's, given what the app's was given.
            Some(before) => unsafe { before(info) },
            None => GO_ON,
        }
    }

    /// `Windows 10.0.26100`, as the system itself tells its version.
    pub(super) fn version() -> String {
        let mut v = Version {
            size: size_of::<Version>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            service_pack: [0; 128],
        };
        // SAFETY: the structure is the one the call fills in, with its size said.
        if unsafe { RtlGetVersion(&mut v) } == 0 {
            format!("Windows {}.{}.{}", v.major, v.minor, v.build)
        } else {
            "Windows".to_owned()
        }
    }

    /// Keeps the system from putting up its box about a fault (the test's crashing run).
    #[cfg(test)]
    pub(super) fn no_fault_box() {
        // SAFETY: a process-wide switch, set by a run that is about to crash on purpose.
        unsafe { SetErrorMode(0x1 | 0x2) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(line: &Line) -> &str {
        std::str::from_utf8(line.as_bytes()).unwrap()
    }

    fn utf16(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn a_crash_s_lines_say_what_stopped_the_app_where_and_in_which_file() {
        // 14:03:07.250 UTC on some day
        let at = 86_400_000 * 20_000 + (14 * 3600 + 3 * 60 + 7) * 1000 + 250;
        let mut line = Line::new();
        crash_line(&mut line, at, 0xC000_0005, 0x7FF6_A1B2_C3D4);
        assert_eq!(text(&line), "14:03:07.250 ERROR crash: native: access violation (0xC0000005) at 0x7FF6A1B2C3D4\n");
        let mut line = Line::new();
        crash_line(&mut line, at, 0xC000_00FD, 0);
        assert_eq!(text(&line), "14:03:07.250 ERROR crash: native: stack overflow (0xC00000FD) at 0x0\n");
        let mut line = Line::new();
        crash_line(&mut line, at, 0x1234, 16);
        assert_eq!(text(&line), "14:03:07.250 ERROR crash: native: exception (0x00001234) at 0x10\n");
        // the file by its name alone: its folder may name the person
        let mut line = Line::new();
        where_line(&mut line, at, &utf16("C:\\Users\\someone\\drivers\\a driver.dll"), 0x1A2B);
        assert_eq!(text(&line), "14:03:07.250 ERROR crash: native: in a driver.dll + 0x1A2B\n");
        let mut line = Line::new();
        where_line(&mut line, at, &utf16("/home/someone/libdriver.so"), 0);
        assert_eq!(text(&line), "14:03:07.250 ERROR crash: native: in libdriver.so + 0x0\n");
        // a name that isn't text is written as far as it is
        let mut line = Line::new();
        where_line(&mut line, at, &[u16::from(b'a'), 0xD800, u16::from(b'b')], 1);
        assert_eq!(text(&line), "14:03:07.250 ERROR crash: native: in a?b + 0x1\n");
        // each is a line of the log as the app's own are, so the next run finds it
        assert!(text(&line).contains(MARK));
    }

    #[test]
    fn a_crash_s_line_keeps_to_its_bound_and_still_ends() {
        let mut line = Line::new();
        where_line(&mut line, 0, &utf16(&"long".repeat(200)), usize::MAX);
        assert!(line.as_bytes().len() <= LINE_MOST);
        assert!(
            text(&line).ends_with('\n') && text(&line).starts_with("00:00:00.000 ERROR crash: native: in longlong")
        );
        let mut line = Line::new();
        let _ = line.write_str(&"x".repeat(1000));
        line.end();
        assert_eq!(line.as_bytes().len(), LINE_MOST);
        assert_eq!(line.as_bytes().last(), Some(&b'\n'));
    }

    #[test]
    fn the_system_is_told_by_its_name_and_what_the_app_was_built_for() {
        let said = system_said();
        assert!(said.ends_with(&format!(" ({})", std::env::consts::ARCH)), "{said}");
        #[cfg(windows)]
        {
            // Windows 10.0.26100 (x86_64): three numbers, the first 10 at least on what the app runs on
            let version = said.strip_prefix("Windows ").and_then(|s| s.split(' ').next()).unwrap();
            let numbers: Vec<u32> = version.split('.').map(|n| n.parse().unwrap()).collect();
            assert!(numbers.len() == 3 && numbers[0] >= 10 && numbers[2] > 0, "{said}");
        }
    }

    /// The run that crashes is this test again, in a process of its own, told so by this variable
    /// (the log's folder).
    #[cfg(windows)]
    const CRASHING_RUN: &str = "CRAFTSTUDIOPAINT_TEST_CRASHING_RUN";

    #[cfg(windows)]
    #[test]
    fn a_crash_in_native_code_is_written_into_the_log_and_told_by_the_next_run() {
        use super::super::{LOG_FILE, LogFile, actions};
        if let Ok(dir) = std::env::var(CRASHING_RUN) {
            let mut log = LogFile::open(std::path::Path::new(&dir), 1 << 20).unwrap();
            log.line("10:00:00.000 INFO app: the app went to the background");
            watch(&log.file);
            windows::no_fault_box();
            // a write to an address no process has
            let nowhere = std::hint::black_box(8_usize) as *mut u32;
            // SAFETY: none: this is the crash.
            unsafe { nowhere.write_volatile(1) };
            std::process::exit(0);
        }
        let dir = std::env::temp_dir().join(format!("csp-log-native-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "applog::native::tests::a_crash_in_native_code_is_written_into_the_log_and_told_by_the_next_run",
            ])
            .env(CRASHING_RUN, &dir)
            .output()
            .unwrap();
        // the system ended it with the exception's code, after the app's filter
        assert_eq!(run.status.code(), Some(0xC000_0005_u32 as i32), "{run:?}");
        let log = std::fs::read_to_string(dir.join(LOG_FILE)).unwrap();
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 3, "{log}");
        let what = lines[1].split_once(" ERROR crash: native: ").unwrap().1;
        let at = what.strip_prefix("access violation (0xC0000005) at 0x").unwrap();
        let at = usize::from_str_radix(at, 16).unwrap();
        // the address is the code's that did the write: the line after says which file that is
        // (this test's own) and how far into it
        let (file, offset) = lines[2].split_once(" ERROR crash: native: in ").unwrap().1.split_once(" + 0x").unwrap();
        assert!(file.starts_with("craftstudiopaint_core-") && file.ends_with(".exe"), "{log}");
        let offset = usize::from_str_radix(offset, 16).unwrap();
        assert!(offset > 0 && offset < at, "{log}");
        // the next run says so, though the run's last word was that it went to the background
        let said = actions::run_before(&log).unwrap();
        assert!(said.starts_with("the run before crashed in native code (its log says where)"), "{said}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
