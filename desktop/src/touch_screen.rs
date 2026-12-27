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

/// Whether the system asks apps for less motion (its animation effects turned off).
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn less_motion() -> bool {
    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut i32, tell: u32) -> i32;
    }
    let mut on = 1;
    // SAFETY: this action writes one BOOL to `value`, which outlives the call.
    let known = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on, 0) } != 0;
    known && on == 0
}

/// Elsewhere it isn't asked.
#[cfg(not(windows))]
pub fn less_motion() -> bool {
    false
}

/// Whether touch `id` is a pen's (none when the system doesn't say). Windows gives fingers a pressure
/// too, so that tells nothing there.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn is_pen(id: u64) -> Option<bool> {
    const PT_PEN: i32 = 3;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetPointerType(pointer: u32, kind: *mut i32) -> i32;
    }
    let pointer = u32::try_from(id).ok()?;
    let mut kind = 0;
    // SAFETY: GetPointerType takes a plain id and writes one number to `kind`, which outlives the call.
    let known = unsafe { GetPointerType(pointer, &mut kind) } != 0;
    known.then_some(kind == PT_PEN)
}

/// Elsewhere a pen tells its pressure and a finger doesn't.
#[cfg(not(windows))]
pub fn is_pen(_id: u64) -> Option<bool> {
    None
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
