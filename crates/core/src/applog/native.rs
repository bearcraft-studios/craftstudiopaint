//! A crash in native code (a driver's, or the system's under the app) written into the log as it
//! happens: what stopped the app, where, and which file that is in. A panic is the app's own and
//! its hook writes it; this is for what no hook sees.
//!
//! - On Windows the app's filter for the exceptions nothing handled writes the lines, then hands
//!   on to the filter there was before it and to the system's own report.
//! - On Linux, the Mac and Android the app's handler for the signals that end a process writes
//!   them, with the frames that led there, and leaves the crash to the handlers there were before
//!   it (Android's own crash dump among them) and the system's default.
//!
//! Either runs in a process that is already broken, so it takes no memory and no lock of the
//! app's: its lines are put together in place and written straight to the log's file.
//!
//! Also the system's name and version, for the log's first lines.
#![allow(unsafe_code)]
// (the lines are put together on every system; each writes its own of them)
#![allow(dead_code)]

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

/// A signal's first line: which one stopped the app (`words`, its number and the system's code
/// for why) and, for a fault, the address that couldn't be reached,
/// `14:03:07.250 ERROR crash: native: segmentation fault (signal 11, code 1) at address 0x10`.
pub(crate) fn signal_line(line: &mut Line, unix_ms: i64, words: &str, signal: i32, code: i32, address: Option<usize>) {
    head(line, unix_ms);
    let _ = write!(line, "{words} (signal {signal}, code {code})");
    if let Some(address) = address {
        let _ = write!(line, " at address 0x{address:X}");
    }
    line.end();
}

/// One of the frames that led to a crash, the innermost first: the file its code is in (by name
/// alone) and how far past where that file starts in memory, or the bare address when the file
/// isn't known: `... crash: native: frame 2: libdriver.so + 0x1A2B`.
pub(crate) fn frame_line(line: &mut Line, unix_ms: i64, number: usize, address: usize, place: &Place) {
    head(line, unix_ms);
    let _ = write!(line, "frame {number}: ");
    let _ = if place.known {
        write!(line, "{} + 0x{:X}", place.name(), place.offset)
    } else {
        write!(line, "0x{address:X}")
    };
    line.end();
}

/// The most frames of a crash written.
pub(crate) const FRAMES_MOST: usize = 24;

/// The most of a file's name kept, bytes.
const NAME_MOST: usize = 64;

/// The most of a line of the system's list of mappings looked at, bytes.
const MAP_LINE_MOST: usize = 256;

/// Where an address is: the file mapped there, by its name alone, and how far past the file's
/// start in memory.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    name: [u8; NAME_MOST],
    len: usize,
    offset: usize,
    known: bool,
}

impl Place {
    pub(crate) const fn new() -> Place {
        Place { name: [0; NAME_MOST], len: 0, offset: 0, known: false }
    }

    fn named(name: &[u8], offset: usize) -> Place {
        let mut place = Place::new();
        for (slot, b) in place.name.iter_mut().zip(name) {
            *slot = *b;
        }
        place.len = name.len().min(NAME_MOST);
        place.offset = offset;
        place.known = true;
        place
    }

    fn bytes(&self) -> &[u8] {
        self.name.get(..self.len).unwrap_or(&[])
    }

    fn name(&self) -> &str {
        std::str::from_utf8(self.bytes()).unwrap_or("?")
    }
}

/// Finds which file each of some addresses is in, from the system's list of what is mapped where
/// (`/proc/self/maps`: a line a mapping, `start-end rights offset device number  path`), fed in
/// the pieces it is read in. It takes no memory, and a line it can't read is passed over.
pub(crate) struct Mapped<'a> {
    addresses: &'a [usize],
    places: &'a mut [Place],
    line: [u8; MAP_LINE_MOST],
    len: usize,
    /// The file the lines before were of and where its first mapping starts (a file's pieces
    /// follow each other; offsets are told from the first).
    run: Place,
}

impl<'a> Mapped<'a> {
    /// `places` get what is found for `addresses`, one each in the same order.
    pub(crate) fn new(addresses: &'a [usize], places: &'a mut [Place]) -> Mapped<'a> {
        Mapped { addresses, places, line: [0; MAP_LINE_MOST], len: 0, run: Place::new() }
    }

    pub(crate) fn feed(&mut self, bytes: &[u8]) {
        for &b in bytes {
            if b == b'\n' {
                self.end();
            } else if let Some(slot) = self.line.get_mut(self.len) {
                *slot = b;
                self.len += 1;
            }
        }
    }

    /// The list is at its end (its last line may have had no line end).
    pub(crate) fn end(&mut self) {
        self.line_done();
        self.len = 0;
    }

    fn line_done(&mut self) {
        let line = self.line.get(..self.len).unwrap_or(&[]);
        let mut fields = line.splitn(6, |b| *b == b' ');
        let mut ends = fields.next().unwrap_or(&[]).splitn(2, |b| *b == b'-');
        let (Some(start), Some(end)) = (ends.next().and_then(hex), ends.next().and_then(hex)) else { return };
        // (its rights, offset, device and number passed over)
        let path = fields.nth(4).unwrap_or(&[]).trim_ascii();
        let name = path.rsplit(|b| *b == b'/').next().unwrap_or(path);
        let name = name.get(..NAME_MOST).unwrap_or(name);
        if name.is_empty() {
            // nothing of a file's: an address there stays bare
            return;
        }
        if self.run.bytes() != name {
            self.run = Place::named(name, start);
        }
        let base = self.run.offset;
        for (address, place) in self.addresses.iter().zip(self.places.iter_mut()) {
            if (start..end).contains(address) {
                *place = Place::named(name, address.wrapping_sub(base));
            }
        }
    }
}

/// A number written in hexadecimal digits alone.
fn hex(digits: &[u8]) -> Option<usize> {
    if digits.is_empty() {
        return None;
    }
    digits.iter().try_fold(0usize, |v, b| {
        let digit = usize::try_from(char::from(*b).to_digit(16)?).ok()?;
        v.checked_mul(16)?.checked_add(digit)
    })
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
    #[cfg(unix)]
    unix::watch(file);
    #[cfg(not(any(windows, unix)))]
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

#[cfg(unix)]
mod unix {
    use std::cell::UnsafeCell;
    use std::ffi::{c_int, c_void};
    use std::mem::MaybeUninit;
    use std::os::fd::IntoRawFd;
    use std::sync::Once;
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

    use super::{FRAMES_MOST, Line, Place};

    /// The signals native code ends the app with, each in the log's words.
    const SIGNALS: [(c_int, &str); 6] = [
        (libc::SIGSEGV, "segmentation fault"),
        (libc::SIGBUS, "bus error"),
        (libc::SIGILL, "illegal instruction"),
        (libc::SIGFPE, "arithmetic fault"),
        (libc::SIGABRT, "abort"),
        (libc::SIGSYS, "bad system call"),
    ];

    /// The handlers there were before the app's, one a signal (zeroed, the system's default,
    /// until the system fills it in).
    struct Before(UnsafeCell<[MaybeUninit<libc::sigaction>; 6]>);
    // SAFETY: written by the system as the app's handlers go in (once, `WATCH`), read after.
    unsafe impl Sync for Before {}
    static BEFORE: Before = Before(UnsafeCell::new([MaybeUninit::zeroed(); 6]));

    /// What the handler works in, so that it takes no memory and little of its small stack.
    struct Scratch {
        addresses: [usize; FRAMES_MOST],
        count: usize,
        places: [Place; FRAMES_MOST],
        chunk: [u8; 4096],
    }
    struct Shared(UnsafeCell<Scratch>);
    // SAFETY: only the one crash that took `WRITING` touches it.
    unsafe impl Sync for Shared {}
    static SCRATCH: Shared = Shared(UnsafeCell::new(Scratch {
        addresses: [0; FRAMES_MOST],
        count: 0,
        places: [Place::new(); FRAMES_MOST],
        chunk: [0; 4096],
    }));

    /// The log's file as the handler writes to it: a descriptor of its own onto the same file,
    /// never closed (a run names one folder, a few at most).
    static LOG: AtomicI32 = AtomicI32::new(-1);
    static WATCH: Once = Once::new();
    /// A crash's lines are being written, or were (one crash a run is written).
    static WRITING: AtomicBool = AtomicBool::new(false);

    pub(super) fn watch(file: &std::fs::File) {
        let Ok(own) = file.try_clone() else { return };
        LOG.store(own.into_raw_fd(), Ordering::Release);
        WATCH.call_once(|| {
            let before = BEFORE.0.get().cast::<libc::sigaction>();
            for (i, (signal, _)) in SIGNALS.iter().enumerate() {
                // SAFETY: `crashed` is a handler as the system calls one (it is told the three
                // arguments) and is there for the whole run; the handler before goes into this
                // signal's own slot of `BEFORE`. It runs on the thread's other stack where there
                // is one (a stack that ran out has no room), with the signal left open: by then
                // the handlers before are back, and a second fault is theirs.
                unsafe {
                    let mut action: libc::sigaction = std::mem::zeroed();
                    action.sa_sigaction = crashed as *const () as usize;
                    action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK | libc::SA_NODEFER;
                    libc::sigemptyset(&raw mut action.sa_mask);
                    libc::sigaction(*signal, &raw const action, before.add(i));
                }
            }
        });
    }

    /// Puts the handlers there were before the app's back.
    fn restore() {
        let before = BEFORE.0.get().cast::<libc::sigaction>();
        for (i, (signal, _)) in SIGNALS.iter().enumerate() {
            // SAFETY: each slot is what the system gave when the app's handler went in, or still
            // zeroed (the system's default); nothing writes them after that.
            unsafe {
                libc::sigaction(*signal, before.add(i), std::ptr::null_mut());
            }
        }
    }

    /// Writes `line` straight to the log's file.
    fn write(line: &Line) {
        let file = LOG.load(Ordering::Acquire);
        let bytes = line.as_bytes();
        if file >= 0 {
            // SAFETY: the descriptor is the log's own and never closed; the bytes outlive the call.
            unsafe {
                libc::write(file, bytes.as_ptr().cast(), bytes.len());
            }
        }
    }

    /// Has the system put what was written on the disk.
    fn sync() {
        let file = LOG.load(Ordering::Acquire);
        if file >= 0 {
            // SAFETY: the log's own descriptor, never closed.
            unsafe {
                libc::fsync(file);
            }
        }
    }

    /// The app's handler: the crash's lines into the log, then the crash is the handlers' there
    /// were before it. Nothing here takes memory or a lock.
    unsafe extern "C" fn crashed(signal: c_int, info: *mut libc::siginfo_t, _context: *mut c_void) {
        // first of all: whatever goes wrong from here on is no longer the app's to handle
        restore();
        // SAFETY: the system hands its handler the signal's record (the pointer may be null).
        let info = unsafe { info.as_ref() };
        let code = info.map_or(0, |i| i.si_code);
        if !WRITING.swap(true, Ordering::AcqRel) {
            let fault = code > 0 && matches!(signal, libc::SIGSEGV | libc::SIGBUS | libc::SIGILL | libc::SIGFPE);
            // SAFETY: a fault's record holds the address it was about.
            let address = info.filter(|_| fault).map(|i| unsafe { i.si_addr() } as usize);
            let words = SIGNALS.iter().find(|(s, _)| *s == signal).map_or("signal", |(_, w)| *w);
            let now = super::super::unix_now_ms();
            let mut line = Line::new();
            super::signal_line(&mut line, now, words, signal, code, address);
            write(&line);
            sync();
            frames(now);
            sync();
        }
        // A fault comes again by itself when the handler returns and the instruction is tried
        // again, to the handler before. A signal someone sent (an abort) doesn't: sent again.
        if code <= 0 || signal == libc::SIGABRT {
            // SAFETY: a signal sent to the thread this runs on.
            unsafe {
                libc::raise(signal);
            }
        }
    }

    #[cfg(not(target_arch = "arm"))]
    unsafe extern "C" {
        /// The unwinder the app is linked with walks the stack, `each` called a frame.
        fn _Unwind_Backtrace(each: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int, to: *mut c_void) -> c_int;
        /// The address of the code a frame is at.
        fn _Unwind_GetIP(context: *mut c_void) -> usize;
    }

    /// Notes a frame's address in the scratch; the walk ends once there are `FRAMES_MOST`.
    #[cfg(not(target_arch = "arm"))]
    unsafe extern "C" fn each(context: *mut c_void, to: *mut c_void) -> c_int {
        // SAFETY: `to` is the scratch `frames` handed the unwinder, and the context is its own.
        let (scratch, address) = unsafe { (&mut *to.cast::<Scratch>(), _Unwind_GetIP(context)) };
        match scratch.addresses.get_mut(scratch.count) {
            Some(slot) => {
                *slot = address;
                scratch.count += 1;
                0
            }
            // (anything but 0 ends the walk: this is "the end of the stack")
            None => 5,
        }
    }

    /// The frames that led to the crash into the log, the handler's own first (32-bit ARM's
    /// unwinder has no such walk: none there).
    #[cfg(target_arch = "arm")]
    fn frames(_now: i64) {}

    /// The frames that led to the crash into the log: the handler's own first, then the code
    /// that crashed and its callers.
    #[cfg(not(target_arch = "arm"))]
    fn frames(now: i64) {
        // SAFETY: the one crash that took `WRITING` is alone in the scratch.
        let scratch = unsafe { &mut *SCRATCH.0.get() };
        scratch.count = 0;
        // SAFETY: `each` is a callback as the unwinder calls one, given the scratch it notes in.
        unsafe {
            _Unwind_Backtrace(each, std::ptr::from_mut(scratch).cast());
        }
        let Scratch { addresses, count, places, chunk } = scratch;
        let addresses = addresses.get(..*count).unwrap_or(&[]);
        // Which file each is in: the system's list of what is mapped where, read with nothing but
        // open and read (the loader's own answer takes a lock the crash may have left held).
        // Where there is no such list (the Mac) the addresses are written bare.
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            // SAFETY: a path that ends in a zero, a buffer as long as the call is told, and a
            // descriptor of this function's own, closed once.
            let maps = unsafe { libc::open(c"/proc/self/maps".as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC) };
            if maps >= 0 {
                let mut mapped = super::Mapped::new(addresses, places);
                loop {
                    // SAFETY: as above.
                    let read = unsafe { libc::read(maps, chunk.as_mut_ptr().cast(), chunk.len()) };
                    let piece = usize::try_from(read).ok().filter(|n| *n > 0).and_then(|n| chunk.get(..n));
                    let Some(piece) = piece else { break };
                    mapped.feed(piece);
                }
                mapped.end();
                // SAFETY: as above.
                unsafe {
                    libc::close(maps);
                }
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        let _ = chunk;
        for (number, (address, place)) in addresses.iter().zip(places.iter()).enumerate() {
            let mut line = Line::new();
            super::frame_line(&mut line, now, number, *address, place);
            write(&line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 14:03:07.250.
    const AT: i64 = 50_587_250;

    const MAPS: &str = "\
7f0000001000-7f0000002000 r--p 00000000 fd:01 1234                       /vendor/lib64/libdriver.so
7f0000002000-7f0000008000 r-xp 00001000 fd:01 1234                       /vendor/lib64/libdriver.so
7f0000008000-7f0000009000 rw-p 00007000 fd:01 1234                       /vendor/lib64/libdriver.so
7f0000009000-7f000000a000 rw-p 00000000 00:00 0
not a line of the list at all
zz-7f r-xp 0 0 0 /nowhere
7f0000010000-7f0000020000 r-xp 00000000 fd:01 99                         /data/app/some one/base.apk
7ffc00000000-7ffc00021000 rw-p 00000000 00:00 0                          [stack]";

    /// The places found for `addresses` in `MAPS` fed `piece` bytes at a time, as frame lines.
    fn found(addresses: &[usize], piece: usize) -> Vec<String> {
        let mut places = [Place::new(); 8];
        let mut mapped = Mapped::new(addresses, &mut places);
        for bytes in MAPS.as_bytes().chunks(piece) {
            mapped.feed(bytes);
        }
        mapped.end();
        addresses
            .iter()
            .zip(&places)
            .enumerate()
            .map(|(n, (a, p))| {
                let mut line = Line::new();
                frame_line(&mut line, AT, n, *a, p);
                text(&line).split_once(MARK).unwrap().1.to_owned()
            })
            .collect()
    }

    #[test]
    fn a_signal_s_line_says_which_one_and_what_it_couldn_t_reach() {
        let mut line = Line::new();
        signal_line(&mut line, AT, "segmentation fault", 11, 1, Some(0x10));
        assert_eq!(
            text(&line),
            "14:03:07.250 ERROR crash: native: segmentation fault (signal 11, code 1) at address 0x10\n"
        );
        // one that was sent has no address
        let mut line = Line::new();
        signal_line(&mut line, AT, "abort", 6, -6, None);
        assert_eq!(text(&line), "14:03:07.250 ERROR crash: native: abort (signal 6, code -6)\n");
        assert!(text(&line).contains(MARK), "the next run finds it by the mark");
    }

    #[test]
    fn a_crash_s_frames_are_told_by_file_and_how_far_into_it() {
        // in the driver's code (its second mapping: told from where the file starts), in the
        // memory after it that is no file's, in a file inside a folder with a space in its name,
        // on the stack, and nowhere that is mapped
        let addresses = [0x7f00_0000_3a2b, 0x7f00_0000_9010, 0x7f00_0001_0040, 0x7ffc_0000_0100, 0x1234];
        let whole = found(&addresses, MAPS.len());
        assert_eq!(
            whole,
            [
                "frame 0: libdriver.so + 0x2A2B\n",
                "frame 1: 0x7F0000009010\n",
                "frame 2: base.apk + 0x40\n",
                "frame 3: [stack] + 0x100\n",
                "frame 4: 0x1234\n",
            ]
        );
        // the list comes in whatever pieces a read gives
        for piece in [1, 7, 64, 100] {
            assert_eq!(found(&addresses, piece), whole, "{piece} bytes at a time");
        }
        // no addresses, nothing mapped: nothing to do, nothing goes wrong
        assert!(found(&[], 16).is_empty());
        let mut places = [Place::new(); 2];
        Mapped::new(&[1, 2], &mut places).end();
        assert!(places.iter().all(|p| !p.known));
    }

    #[test]
    fn an_odd_list_of_mappings_is_read_as_far_as_it_makes_sense() {
        // a line longer than is looked at, a name longer than is kept, numbers too big, bytes
        // that are no text: never a crash inside the crash
        let long = format!("1000-2000 r-xp 0 0 0 /{}/{}.so\n", "d".repeat(400), "n".repeat(90));
        let named = format!("3000-4000 r-xp 0 0 0 /lib/{}\n", "n".repeat(90));
        let mut list = long.into_bytes();
        list.extend_from_slice(named.as_bytes());
        list.extend_from_slice(b"ffffffffffffffffffffffff-1 r 0 0 0 /x\n5000-6000 r-xp 0 0 0 /lib/\xff\xfe.so\n");
        list.extend_from_slice(b"7000-8000 r-xp 0 0 0 /lib/last.so");
        let addresses = [0x1800, 0x3800, 0x5800, 0x7800];
        let mut places = [Place::new(); 4];
        let mut mapped = Mapped::new(&addresses, &mut places);
        mapped.feed(&list);
        mapped.end();
        assert!(places.iter().all(|p| p.known));
        assert_eq!(places[1].name(), "n".repeat(64));
        assert_eq!(places[2].name(), "?");
        assert_eq!((places[3].name(), places[3].offset), ("last.so", 0x800));
        let mut line = Line::new();
        frame_line(&mut line, AT, 23, 0x1800, &places[0]);
        assert!(text(&line).ends_with('\n') && line.as_bytes().len() <= LINE_MOST);
        assert_eq!(hex(b"7fA0"), Some(0x7fa0));
        assert_eq!(hex(b""), None);
        assert_eq!(hex(b"12 "), None);
    }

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
        use super::super::file::{self, LogFile};
        use super::super::{actions, last_lines};
        if let Ok(dir) = std::env::var(CRASHING_RUN) {
            let mut log = LogFile::open(std::path::Path::new(&dir), 8000).unwrap();
            log.watch();
            // (a log gone on into its newest lines' files: the crash follows it there)
            for i in 0..500 {
                log.line(&format!("10:00:00.000 INFO test: line {i}"));
            }
            log.line("10:00:00.000 INFO app: the app went to the background");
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
        let log = file::read(&dir).unwrap();
        let end = log.find("10:00:00.000 INFO app: ").unwrap();
        let log = last_lines(&log, log.len() - end).to_owned();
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
