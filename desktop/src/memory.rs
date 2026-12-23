//! The memory in use as the system reports it, for the Information palette: the whole system's
//! physical memory, what is free of it and what this app holds.

use craftstudiopaint_core::memory::Memory;

/// How often the numbers are asked again: the palette's work time changes each minute, and they
/// with it.
pub const EVERY: std::time::Duration = std::time::Duration::from_secs(60);

/// The system's physical memory, what is free of it and this app's working set; none when the system doesn't say.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn in_use() -> Option<Memory> {
    use std::ffi::c_void;
    // MEMORYSTATUSEX (laid out whole, though only some of it is read)
    #[repr(C)]
    #[derive(Default)]
    #[allow(dead_code)]
    struct Status {
        length: u32,
        load: u32,
        total_physical: u64,
        free_physical: u64,
        total_page_file: u64,
        free_page_file: u64,
        total_virtual: u64,
        free_virtual: u64,
        free_extended_virtual: u64,
    }
    // PROCESS_MEMORY_COUNTERS (the same)
    #[repr(C)]
    #[derive(Default)]
    #[allow(dead_code)]
    struct Counters {
        size: u32,
        page_faults: u32,
        peak_working_set: usize,
        working_set: usize,
        peak_paged_pool: usize,
        paged_pool: usize,
        peak_non_paged_pool: usize,
        non_paged_pool: usize,
        page_file: usize,
        peak_page_file: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Status) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(process: *mut c_void, counters: *mut Counters, size: u32) -> i32;
    }
    let mut status = Status { length: size_of::<Status>() as u32, ..Default::default() };
    let size = size_of::<Counters>() as u32;
    let mut counters = Counters { size, ..Default::default() };
    // SAFETY: both structures are laid out as the system's, their sizes set as it asks, and each
    // lives across its call; the process is our own (a pseudo handle that needs no closing).
    let (system, app) = unsafe {
        (GlobalMemoryStatusEx(&mut status) != 0, K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) != 0)
    };
    if !system || status.total_physical == 0 {
        return None;
    }
    Some(Memory {
        total: status.total_physical,
        available: status.free_physical,
        ours: if app { counters.working_set as u64 } else { 0 },
    })
}

/// Elsewhere from the system's files, where it has them (Linux; else the palette leaves them blank).
#[cfg(not(windows))]
pub fn in_use() -> Option<Memory> {
    Memory::now()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_system_reports_its_memory_and_ours() {
        let m = in_use().expect("the system reports its memory");
        let (system, app) = m.percents();
        let total = m.total;
        assert!(total > 1 << 30, "{total}");
        // a running system has some memory in use, and this test some of it
        assert!((1..=100).contains(&system), "{system}");
        assert!(app <= system, "{app} of {system}");
    }
}
