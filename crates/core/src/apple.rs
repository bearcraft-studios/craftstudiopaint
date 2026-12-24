//! The iPad's and the iPhone's side of the system the core asks itself: the `CAMetalLayer` the
//! canvas view hands over from Swift with the wgpu surface on it (as `window.rs` has Android's), the
//! memory, and which device it is. Nothing else in the crate but `window.rs` and the crash handler
//! (`applog/native.rs`) is unsafe code.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use craftstudiopaint_gpu::wgpu;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};

use crate::memory::Memory;

/// A `CAMetalLayer` the Swift app handed over, held until the render thread lets go of it.
pub(crate) struct Window(Retained<AnyObject>);

// SAFETY: a Metal layer's pictures are asked for and shown from a render thread of its own, as Metal
// apps do; the object itself is only retained and released here, which any thread may do.
unsafe impl Send for Window {}

/// Layers handed over from Swift and not yet attached, by id.
static LAYERS: Mutex<Vec<(u64, Window)>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Takes the layer registered as `id`.
pub(crate) fn take(id: u64) -> Option<Window> {
    let mut layers = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
    let at = layers.iter().position(|(i, _)| *i == id)?;
    Some(layers.swap_remove(at).1)
}

/// Registers the canvas view's `CAMetalLayer`: `layer` is a pointer to it that carries a retain for
/// the core (`Unmanaged.passRetained(layer).toOpaque()` in Swift). Returns its id for
/// `Session::attach_window`, 0 when it isn't a Metal layer. The core lets go of it with the window.
#[uniffi::export]
pub fn acquire_layer(layer: u64) -> u64 {
    let Some(pointer) = NonNull::new(layer as usize as *mut AnyObject) else { return 0 };
    // SAFETY: the Swift app passes a live object with a retain of its own, which this takes over
    // (released when dropped).
    let Some(layer) = (unsafe { Retained::from_raw(pointer.as_ptr()) }) else { return 0 };
    let Some(metal) = AnyClass::get(c"CAMetalLayer") else { return 0 };
    // SAFETY: `isKindOfClass:` asked of an object, with a class.
    let is_metal: bool = unsafe { msg_send![&*layer, isKindOfClass: metal] };
    if !is_metal {
        return 0;
    }
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    LAYERS.lock().unwrap_or_else(|e| e.into_inner()).push((id, Window(layer)));
    id
}

/// Lets go of a layer that was never attached.
#[uniffi::export]
pub fn release_layer(id: u64) {
    drop(take(id));
}

/// A wgpu surface on `layer`.
pub(crate) fn create_surface(instance: &wgpu::Instance, layer: &Window) -> Result<wgpu::Surface<'static>, String> {
    let target = wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(Retained::as_ptr(&layer.0).cast_mut().cast::<c_void>());
    // SAFETY: a live CAMetalLayer (checked as it was handed over), which the surface retains too.
    unsafe { instance.create_surface_unsafe(target) }.map_err(|e| e.to_string())
}

/// This thread draws what the person's hand does: the system runs it as it runs the interface's own.
pub(crate) fn draws() {
    // SAFETY: sets the calling thread's own quality of service, nothing else.
    let _ = unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0) };
}

unsafe extern "C" {
    /// The bytes this app may still take before the system ends it (iOS 13 on).
    fn os_proc_available_memory() -> usize;
}

/// The memory now: the device's, what this app may still take of it, and what it holds.
pub(crate) fn memory() -> Option<Memory> {
    let total = number(c"hw.memsize").filter(|t| *t > 0)?;
    // SAFETY: takes nothing and only reads the app's own limits.
    let available = unsafe { os_proc_available_memory() } as u64;
    // SAFETY: a plain record of numbers, all zero before the system fills it in.
    let mut held: libc::mach_task_basic_info = unsafe { std::mem::zeroed() };
    let mut count = libc::MACH_TASK_BASIC_INFO_COUNT;
    // SAFETY: the app's own task, a record of the kind named, and its length in the words asked for.
    #[allow(deprecated)]
    let told = unsafe {
        libc::task_info(
            libc::mach_task_self(),
            libc::MACH_TASK_BASIC_INFO,
            std::ptr::from_mut(&mut held).cast(),
            &raw mut count,
        )
    };
    let ours = if told == libc::KERN_SUCCESS { held.resident_size } else { 0 };
    // (none told, as in the simulator: what the app doesn't hold itself)
    let available = if available > 0 { available.min(total) } else { total.saturating_sub(ours) };
    Some(Memory { total, available, ours })
}

/// What the system says of itself under `name`, a number.
fn number(name: &CStr) -> Option<u64> {
    let mut value = 0_u64;
    let mut size = size_of::<u64>();
    // SAFETY: a name that ends in a zero, room for a number and that room's size, nothing set.
    let told =
        unsafe { libc::sysctlbyname(name.as_ptr(), (&raw mut value).cast(), &raw mut size, std::ptr::null_mut(), 0) };
    (told == 0 && size == size_of::<u64>()).then_some(value)
}

/// What the system says of itself under `name`, in words.
fn words(name: &CStr) -> Option<String> {
    let mut text = [0_u8; 128];
    let mut size = text.len();
    // SAFETY: a name that ends in a zero, room for the words and that room's size, nothing set.
    let told =
        unsafe { libc::sysctlbyname(name.as_ptr(), text.as_mut_ptr().cast(), &raw mut size, std::ptr::null_mut(), 0) };
    let said = CStr::from_bytes_until_nul(text.get(..size)?).ok()?.to_str().ok()?;
    (told == 0 && !said.is_empty()).then(|| said.to_owned())
}

/// The device's model as the system names it (`iPad14,1`; the simulator's: the one it stands for).
#[uniffi::export]
pub fn device_model() -> String {
    std::env::var("SIMULATOR_MODEL_IDENTIFIER").ok().or_else(|| words(c"hw.machine")).unwrap_or_default()
}
