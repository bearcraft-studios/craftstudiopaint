//! The memory in use as the system reports it, for the Information palette: the whole system's
//! physical memory in use and this app's share of it, each a percent.

/// How often the numbers are asked again: the palette's work time changes each minute, and they
/// with it.
pub const EVERY: std::time::Duration = std::time::Duration::from_secs(60);

/// `part` of `whole` in whole percent, rounded, at most 100 (none of nothing is 0).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn percent(part: u64, whole: u64) -> u8 {
    if whole == 0 {
        return 0;
    }
    let p = (part as f64 / whole as f64 * 100.0).round();
    p.clamp(0.0, 100.0) as u8
}

/// The system's memory in use and this app's (its working set against the system's physical
/// memory), each a percent, and the physical memory in bytes; none when the system doesn't say.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn in_use() -> Option<(u8, u8, u64)> {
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
    let mine = if app { percent(counters.working_set as u64, status.total_physical) } else { 0 };
    Some((status.load.min(100) as u8, mine, status.total_physical))
}

/// Elsewhere from the system's files, where it has them (Linux; else the palette leaves them blank).
#[cfg(not(windows))]
pub fn in_use() -> Option<(u8, u8, u64)> {
    let m = craftstudiopaint_core::memory::Memory::now()?;
    let (system, app) = m.percents();
    Some((system, app, m.total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percents_round_and_stay_in_range() {
        assert_eq!(percent(1, 3), 33);
        assert_eq!(percent(2, 3), 67);
        assert_eq!(percent(5, 0), 0);
        assert_eq!(percent(9, 4), 100);
        assert_eq!(percent(0, 16), 0);
    }

    #[cfg(windows)]
    #[test]
    fn the_system_reports_its_memory_and_ours() {
        let (system, app, total) = in_use().expect("the system reports its memory");
        assert!(total > 1 << 30, "{total}");
        // a running system has some memory in use, and this test some of it
        assert!((1..=100).contains(&system), "{system}");
        assert!(app <= system, "{app} of {system}");
    }
}
