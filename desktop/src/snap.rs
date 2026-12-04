//! Windows: the system's snap layouts over the interface's own maximise button. The window answers
//! the system's hit test with "maximise button" where the interface draws it, so pointing at it
//! brings the layouts up as it does for a window with the system's title bar. The system then keeps
//! the pointer over the button and its presses to itself; they come back to the interface from here.

// the hit test is the system's on Windows alone; elsewhere the button is only noted
#![cfg_attr(not(windows), allow(dead_code))]

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Nothing: no button showing, or the pointer not over it.
const NONE: u64 = u64::MAX;
/// The system's hit test answers for the window's inside and for its maximise button.
const HT_CLIENT: isize = 1;
const HT_MAX_BUTTON: isize = 9;

/// The button's place in the window, client pixels (left, top, right, bottom), packed.
static BUTTON: AtomicU64 = AtomicU64::new(NONE);
/// Where the pointer is over the button, client pixels (x, y), packed; NONE while it isn't.
static OVER: AtomicU64 = AtomicU64::new(NONE);
/// The button pressed and let go over it since last asked.
static CLICKED: AtomicBool = AtomicBool::new(false);

/// Four whole numbers in one, each held to -32768..32767 (four -1s can't be told from NONE: no
/// button is that).
fn pack(v: [i32; 4]) -> u64 {
    v.iter().fold(0u64, |acc, &n| (acc << 16) | u64::from(n.clamp(-32768, 32767) as i16 as u16))
}

fn unpack(p: u64) -> Option<[i32; 4]> {
    (p != NONE).then(|| [48, 32, 16, 0].map(|s| i32::from((p >> s) as u16 as i16)))
}

/// Whether client point (x, y) is on the button `r` (left, top, right, bottom).
fn on_button(r: Option<[i32; 4]>, x: i32, y: i32) -> bool {
    r.is_some_and(|[l, t, right, b]| x >= l && x < right && y >= t && y < b)
}

/// The window's answer to the system's hit test at client point (x, y): the maximise button where
/// the interface draws it inside the window, else what the window answers anyway (`default`).
fn hit_test(default: isize, r: Option<[i32; 4]>, x: i32, y: i32) -> isize {
    if default == HT_CLIENT && on_button(r, x, y) { HT_MAX_BUTTON } else { default }
}

/// The button's place as last drawn (screen pixels: x, y, width, height); none where it doesn't
/// show (the title bar hidden, a dialog over it).
pub fn set_button(r: Option<[f32; 4]>) {
    let p = r.filter(|[_, _, w, h]| *w > 0.0 && *h > 0.0).map_or(NONE, |[x, y, w, h]| {
        pack([x.floor() as i32, y.floor() as i32, (x + w).ceil() as i32, (y + h).ceil() as i32])
    });
    BUTTON.store(p, Ordering::Relaxed);
}

/// Where the system says the pointer is over the button (client pixels; none: it isn't), and
/// whether the button was pressed since last asked.
pub fn take() -> (Option<(f32, f32)>, bool) {
    let over = unpack(OVER.load(Ordering::Relaxed)).map(|[x, y, ..]| (x as f32, y as f32));
    (over, CLICKED.swap(false, Ordering::Relaxed))
}

#[cfg(windows)]
pub use win::install;

#[cfg(windows)]
#[allow(unsafe_code)]
mod win {
    use std::ffi::c_void;
    use std::sync::atomic::Ordering::Relaxed;

    use super::{BUTTON, CLICKED, HT_MAX_BUTTON, NONE, OVER};

    type Hwnd = *mut c_void;
    type SubclassProc = unsafe extern "system" fn(Hwnd, u32, usize, isize, usize, usize) -> isize;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct TrackMouse {
        size: u32,
        flags: u32,
        hwnd: Hwnd,
        hover_time: u32,
    }

    const WM_NCDESTROY: u32 = 0x0082;
    const WM_NCHITTEST: u32 = 0x0084;
    const WM_NCMOUSEMOVE: u32 = 0x00A0;
    const WM_NCLBUTTONDOWN: u32 = 0x00A1;
    const WM_NCLBUTTONUP: u32 = 0x00A2;
    const WM_NCLBUTTONDBLCLK: u32 = 0x00A3;
    const WM_NCMOUSELEAVE: u32 = 0x02A2;
    const TME_LEAVE: u32 = 0x0002;
    const TME_NONCLIENT: u32 = 0x0010;

    #[link(name = "comctl32")]
    unsafe extern "system" {
        fn SetWindowSubclass(hwnd: Hwnd, proc: SubclassProc, id: usize, data: usize) -> i32;
        fn RemoveWindowSubclass(hwnd: Hwnd, proc: SubclassProc, id: usize) -> i32;
        fn DefSubclassProc(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn ScreenToClient(hwnd: Hwnd, point: *mut Point) -> i32;
        fn InvalidateRect(hwnd: Hwnd, rect: *const c_void, erase: i32) -> i32;
        fn TrackMouseEvent(track: *mut TrackMouse) -> i32;
    }

    /// Our subclass's number on the window.
    const ID: usize = 0x534e_4150;

    /// Puts the hit test on `window` (its own title bar drawn by the interface); false when the
    /// system refused.
    pub fn install(window: &winit::window::Window) -> bool {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = window.window_handle() else { return false };
        let RawWindowHandle::Win32(h) = handle.as_raw() else { return false };
        let hwnd = h.hwnd.get() as Hwnd;
        // SAFETY: the window is ours and alive, on this thread; the subclass goes with it
        // (WM_NCDESTROY)
        unsafe { SetWindowSubclass(hwnd, proc, ID, 0) != 0 }
    }

    /// The screen point in `lparam` in the window's client pixels.
    fn client_point(hwnd: Hwnd, lparam: isize) -> (i32, i32) {
        let word = |s: u32| i32::from((lparam >> s) as u16 as i16);
        let mut p = Point { x: word(0), y: word(16) };
        // SAFETY: a valid window and a point of our own
        unsafe { ScreenToClient(hwnd, &mut p) };
        (p.x, p.y)
    }

    /// The window drawn again (the interface lights or puts out the button).
    fn redraw(hwnd: Hwnd) {
        // SAFETY: a valid window; the whole of it
        unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
    }

    unsafe extern "system" fn proc(
        hwnd: Hwnd,
        msg: u32,
        wparam: usize,
        lparam: isize,
        _id: usize,
        _data: usize,
    ) -> isize {
        let on_max = wparam == HT_MAX_BUTTON as usize;
        match msg {
            WM_NCHITTEST => {
                // SAFETY: the message passed on as it came
                let default = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
                let (x, y) = client_point(hwnd, lparam);
                return super::hit_test(default, super::unpack(BUTTON.load(Relaxed)), x, y);
            }
            WM_NCMOUSEMOVE if on_max => {
                let (x, y) = client_point(hwnd, lparam);
                if OVER.swap(super::pack([x, y, 0, 0]), Relaxed) == NONE {
                    // told when the pointer leaves it
                    let mut t = TrackMouse {
                        size: size_of::<TrackMouse>() as u32,
                        flags: TME_LEAVE | TME_NONCLIENT,
                        hwnd,
                        hover_time: 0,
                    };
                    // SAFETY: a filled-in request for our own window
                    unsafe { TrackMouseEvent(&mut t) };
                    redraw(hwnd);
                }
            }
            WM_NCMOUSEMOVE | WM_NCMOUSELEAVE => {
                if OVER.swap(NONE, Relaxed) != NONE {
                    redraw(hwnd);
                }
            }
            // the press is the button's: the system draws no button of its own
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if on_max => return 0,
            WM_NCLBUTTONUP if on_max => {
                CLICKED.store(true, Relaxed);
                redraw(hwnd);
                return 0;
            }
            WM_NCDESTROY => {
                // SAFETY: our own subclass on our own window
                unsafe { RemoveWindowSubclass(hwnd, proc, ID) };
            }
            _ => {}
        }
        // SAFETY: the message passed on as it came
        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_packs_and_unpacks_whole() {
        for v in [[0, 0, 0, 0], [2088, 0, 2134, 54], [-8, -8, 2568, 1608], [-32768, 32767, -1, 1]] {
            assert_eq!(unpack(pack(v)), Some(v));
        }
        assert_eq!(unpack(NONE), None);
        // held to what 16 bits keep
        assert_eq!(unpack(pack([-40000, 40000, 5, 6])), Some([-32768, 32767, 5, 6]));
    }

    #[test]
    fn the_hit_test_names_the_maximise_button_only_inside_the_window_and_on_it() {
        let r = Some([2088, 0, 2134, 54]);
        assert_eq!(hit_test(HT_CLIENT, r, 2100, 20), HT_MAX_BUTTON);
        assert_eq!(hit_test(HT_CLIENT, r, 2088, 0), HT_MAX_BUTTON);
        // its right and bottom edges are the next button's and the menu bar's
        assert_eq!(hit_test(HT_CLIENT, r, 2134, 20), HT_CLIENT);
        assert_eq!(hit_test(HT_CLIENT, r, 2100, 54), HT_CLIENT);
        assert_eq!(hit_test(HT_CLIENT, r, 2087, 20), HT_CLIENT);
        // a resizing edge or anything else the window says stays as it is
        assert_eq!(hit_test(12, r, 2100, 0), 12);
        // no button showing: the window's inside
        assert_eq!(hit_test(HT_CLIENT, None, 2100, 20), HT_CLIENT);
    }

    #[test]
    fn the_button_is_kept_whole_and_the_pointer_over_it_and_presses_are_handed_on_once() {
        set_button(Some([2088.4, 0.0, 45.2, 53.6]));
        assert_eq!(unpack(BUTTON.load(Ordering::Relaxed)), Some([2088, 0, 2134, 54]));
        set_button(Some([10.0, 10.0, 0.0, 5.0]));
        assert_eq!(unpack(BUTTON.load(Ordering::Relaxed)), None);
        set_button(None);
        assert_eq!(unpack(BUTTON.load(Ordering::Relaxed)), None);
        OVER.store(pack([2100, 20, 0, 0]), Ordering::Relaxed);
        CLICKED.store(true, Ordering::Relaxed);
        assert_eq!(take(), (Some((2100.0, 20.0)), true));
        assert_eq!(take(), (Some((2100.0, 20.0)), false));
        OVER.store(NONE, Ordering::Relaxed);
        assert_eq!(take(), (None, false));
    }
}
