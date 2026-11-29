//! Whether the computer has a touch screen (the system's answer, asked once at start): the core
//! sizes the interface by it.

/// True when the system reports a touch screen.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn present() -> bool {
    // the most touches the screens take at once (0: no touch screen)
    const SM_MAXIMUMTOUCHES: i32 = 95;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetSystemMetrics(index: i32) -> i32;
    }
    // SAFETY: GetSystemMetrics takes a plain index and only returns a number.
    unsafe { GetSystemMetrics(SM_MAXIMUMTOUCHES) > 0 }
}

/// Elsewhere no touch screen is assumed (macOS has none; Linux isn't asked).
#[cfg(not(windows))]
pub fn present() -> bool {
    false
}
