//! How far the system's local time is from UTC, asked each time it is needed (a tablet changes its
//! time zone as it travels, and summer time starts and ends while an app runs). A new document is
//! named after the day where the user is.
#![allow(unsafe_code)]

/// Seconds the local time is ahead of UTC now (behind it: less than nothing); 0 when the system
/// doesn't say.
pub(crate) fn utc_offset() -> i64 {
    #[cfg(test)]
    if let Some(told) = TOLD.with(std::cell::Cell::get) {
        return told;
    }
    system()
}

#[cfg(test)]
thread_local! {
    /// The offset this thread's tests say the system has (none: the system's own).
    static TOLD: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}

/// Makes this thread's local time `seconds` ahead of UTC, none for the system's own again (tests).
#[cfg(test)]
pub(crate) fn tell(seconds: Option<i64>) {
    TOLD.with(|t| t.set(seconds));
}

#[cfg(windows)]
fn system() -> i64 {
    /// The system's time zone, as it fills it in (laid out whole, though only some of it is read):
    /// UTC is the local time plus `bias` minutes plus the time of year's own.
    #[allow(dead_code)]
    #[repr(C)]
    #[derive(Default)]
    struct Zone {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: [u16; 8],
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: [u16; 8],
        daylight_bias: i32,
    }
    // what the call answers: the zone has no summer time, or it is standard or summer time now
    const NO_SUMMER_TIME: u32 = 0;
    const STANDARD: u32 = 1;
    const SUMMER: u32 = 2;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTimeZoneInformation(zone: *mut Zone) -> u32;
    }
    let mut zone = Zone::default();
    // SAFETY: the structure is laid out as the system's and lives across the call, which fills it in.
    let season = match unsafe { GetTimeZoneInformation(&mut zone) } {
        NO_SUMMER_TIME => 0,
        STANDARD => zone.standard_bias,
        SUMMER => zone.daylight_bias,
        _ => return 0,
    };
    -60 * (i64::from(zone.bias) + i64::from(season))
}

#[cfg(unix)]
fn system() -> i64 {
    unsafe extern "C" {
        fn tzset();
    }
    let Ok(since) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else { return 0 };
    let Ok(now) = libc::time_t::try_from(since.as_secs()) else { return 0 };
    let mut local = std::mem::MaybeUninit::<libc::tm>::zeroed();
    // SAFETY: the zone is read again (it may have changed since the app started), then both pointers
    // are to values that live across the call, which fills the second in; all zeros are a valid `tm`.
    let local = unsafe {
        tzset();
        if libc::localtime_r(&raw const now, local.as_mut_ptr()).is_null() {
            return 0;
        }
        local.assume_init()
    };
    #[allow(clippy::useless_conversion)] // (a C long: 32 bits on the 32-bit systems)
    i64::from(local.tm_gmtoff)
}

#[cfg(not(any(windows, unix)))]
fn system() -> i64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_systems_offset_is_a_time_zones() {
        tell(None);
        let s = utc_offset();
        // from 12 hours behind to 14 ahead, in quarter hours
        assert!((-12 * 3600..=14 * 3600).contains(&s) && s % 900 == 0, "{s} s");
    }

    #[cfg(windows)]
    #[test]
    fn the_offset_makes_the_clock_the_system_shows() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLocalTime(time: *mut [u16; 8]);
        }
        let mut t = [0u16; 8];
        // SAFETY: the system's time is eight 16-bit numbers, filled in across the call.
        unsafe { GetLocalTime(&mut t) };
        let [year, month, _, day, hour, minute, ..] = t.map(i64::from);
        let shown = hour * 60 + minute;
        let ours = crate::applog::unix_now_ms() / 1000 + system();
        let off = (ours / 60 - shown).rem_euclid(1440);
        assert!(off <= 1, "{off} minutes after the system's {hour}:{minute}");
        if off == 0 {
            assert_eq!(crate::applog::date(ours * 1000), format!("{year:04}-{month:02}-{day:02}"));
        }
    }
}
