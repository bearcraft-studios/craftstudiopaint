//! What the system says of the screen, asked once at start: whether it takes touches (the core
//! sizes the interface by it) and how wide it is (Display resolution settings start from it).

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

/// The main screen's width in pixels and in millimetres, as the system reports them (none when
/// it reports neither): Display resolution settings start from the resolution they make.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn width() -> Option<(f32, f32)> {
    use std::ffi::c_void;
    // a device's width in millimetres and in pixels
    const HORZSIZE: i32 = 4;
    const HORZRES: i32 = 8;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDC(window: *mut c_void) -> *mut c_void;
        fn ReleaseDC(window: *mut c_void, context: *mut c_void) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetDeviceCaps(context: *mut c_void, index: i32) -> i32;
    }
    // SAFETY: the whole screen's device context is asked for (no window), checked, read with
    // two plain indices and given back.
    let (px, mm) = unsafe {
        let context = GetDC(std::ptr::null_mut());
        if context.is_null() {
            return None;
        }
        let read = (GetDeviceCaps(context, HORZRES), GetDeviceCaps(context, HORZSIZE));
        ReleaseDC(std::ptr::null_mut(), context);
        read
    };
    (px > 0 && mm > 0).then_some((px as f32, mm as f32))
}

/// Elsewhere the screen's width isn't asked (Display resolution settings start from 96 dpi).
#[cfg(not(windows))]
pub fn width() -> Option<(f32, f32)> {
    None
}

/// Elsewhere no touch screen is assumed (macOS has none; Linux isn't asked).
#[cfg(not(windows))]
pub fn present() -> bool {
    false
}
