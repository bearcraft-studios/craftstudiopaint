//! The render thread (Android, the iPad): owns the window's surface and draws a frame whenever what
//! the canvas shows changes, the window's size changes, or it is told to stop. On the iPad the
//! interface is drawn over the canvas in the same frame, and again when it changes.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::{Duration, Instant};

use craftstudiopaint_gpu::{Gpu, Losses, NotMade, Renderer, wgpu};

use crate::Shared;
#[cfg(target_os = "ios")]
use crate::apple as window;
use crate::gpu_start::{self, FirstFrames};
#[cfg(target_os = "ios")]
use crate::paint::over::Interface;
#[cfg(target_os = "android")]
use crate::window;
use window::Window;

/// The frames a surface refuses in a row (4 ms apart) before its device is taken as lost.
const REFUSED_MOST: u32 = 250;

/// Android's interface, which its app paints itself in a window over the canvas's.
#[cfg(target_os = "android")]
#[derive(Default)]
struct Interface {}

#[cfg(target_os = "android")]
impl Interface {
    fn made_for(&mut self, _: &Gpu, _: wgpu::TextureFormat) {}

    fn marches(&self) -> Option<f64> {
        None
    }

    fn due(&self, _: &crate::State, _: f64) -> bool {
        false
    }

    fn gather(&mut self, _: &mut crate::State, _: f64, _: (u32, u32)) {}

    fn draw(&mut self, _: &Gpu, _: &wgpu::TextureView) -> Vec<wgpu::CommandBuffer> {
        Vec::new()
    }
}

pub(crate) fn run(shared: Arc<Shared>, window: Window) {
    #[cfg(target_os = "ios")]
    window::draws();
    let mut losses = Losses::default();
    // a device lost, or one that couldn't be made: another, after a while when it was soon
    loop {
        // a driver's trouble can end in a panic: that device is given up, not the canvas
        let drawn = catch_unwind(AssertUnwindSafe(|| draw_until_lost(&shared, &window, &losses)));
        let end = drawn.unwrap_or_else(|_| {
            log::error!("drawing the canvas panicked");
            End::Lost
        });
        shared.takes_no_more();
        if end == End::Stopped {
            // the window went before the backend was kept: not its fault
            gpu_start::left();
            break;
        }
        let starting = gpu_start::failed() || end == End::NoDevice;
        let now = shared.now();
        let wait = losses.lost(now);
        log::warn!("the canvas's GPU device is made again in {wait} s ({} in a row)", losses.in_a_row());
        let until = Instant::now() + Duration::from_secs_f64(wait);
        let mut st = shared.state.lock();
        // the next may take the app with it: what isn't saved is kept first
        st.mind_recovery(now, true);
        if starting && losses.in_a_row() == 2 && st.ui.dialog.is_none() {
            st.ui.tell(NO_CANVAS.to_owned());
        }
        while !st.stop && !shared.wake.wait_until(&mut st, until).timed_out() {}
        if st.stop {
            break;
        }
        st.drawn = 0;
        st.reconfigure = true;
    }
    drop(window);
}

/// Told once when no backend shows the canvas.
#[cfg(target_os = "ios")]
const NO_CANVAS: &str = "This device's graphics couldn't be started, so the canvas can't be shown. The app keeps trying. \
                         Closing other apps or restarting the device may help; if it doesn't, share the log from Help.";
#[cfg(target_os = "android")]
const NO_CANVAS: &str = "This device's graphics couldn't be started, with Vulkan or with OpenGL ES, so the canvas \
                         can't be shown. The app keeps trying. Closing other apps or restarting the device may help; \
                         if it doesn't, share the log from Help.";

/// Why drawing into a window ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// Told to stop.
    Stopped,
    /// The GPU's device was lost, or can't draw.
    Lost,
    /// No device could be made.
    NoDevice,
}

/// The window's surface and a device to draw on it, on one of `backends`.
fn device_on(window: &Window, backends: wgpu::Backends) -> Result<(wgpu::Surface<'static>, Gpu), NotMade> {
    let mut about = wgpu::InstanceDescriptor::new_without_display_handle();
    about.backends = backends;
    let instance = wgpu::Instance::new(about);
    let surface = window::create_surface(&instance, window).map_err(|e| format!("the window's surface: {e}"))?;
    let gpu = Gpu::for_surface(instance, &surface)?;
    Ok((surface, gpu))
}

/// Draws into `window` until told to stop or until the GPU's device is lost, shows nothing or can't
/// be made, on the backend [`gpu_start`] begins from.
fn draw_until_lost(shared: &Arc<Shared>, window: &Window, losses: &Losses) -> End {
    let (surface, gpu) = match gpu_start::start(|backends, _| device_on(window, backends)) {
        Ok(made) => made,
        Err(e) => {
            log::error!("no GPU device for the canvas: {e}");
            return End::NoDevice;
        }
    };
    let on_gl = gpu.adapter.get_info().backend == wgpu::Backend::Gl;
    let mut first = FirstFrames::default();
    let mut renderer: Option<Renderer> = None;
    let mut interface = Interface::default();
    let mut config: Option<wgpu::SurfaceConfiguration> = None;
    let mut refused = 0;
    loop {
        if gpu.lost() {
            return End::Lost;
        }
        if first.shows_nothing(Instant::now()) {
            log::error!("the canvas's device showed no frame in {} s", gpu_start::NO_FRAME.as_secs());
            return End::Lost;
        }
        if first.kept(Instant::now()) {
            // (a loss is only told when the device is asked)
            let _ = gpu.device.poll(wgpu::PollType::Poll);
            if gpu.lost() {
                return End::Lost;
            }
            gpu_start::drew();
        }
        let (size, reconfigure) = {
            let mut st = shared.state.lock();
            // what the interface's thread left while the last frame was painted, and what it leaves on purpose
            shared.take_up(&mut st);
            while !st.stop && !st.reconfigure && st.drawn == crate::canvas_key(&st) && !interface.due(&st, shared.now())
            {
                if st.editor.wants_ticks() {
                    // a stroke spraying while the pen is held still: more dabs each frame
                    shared.wake.wait_for(&mut st, Duration::from_millis(16));
                    let now = shared.now();
                    st.editor.tick(now);
                } else if let Some(at) = interface.marches() {
                    // (it stands still meanwhile: the first frames are looked at when it moves on)
                    let wait = (at - shared.now()).max(0.0);
                    shared.wake.wait_for(&mut st, Duration::from_secs_f64(wait));
                } else if let Some(at) = first.keeps() {
                    if shared.wake.wait_until(&mut st, at).timed_out() {
                        break;
                    }
                } else {
                    shared.wake.wait(&mut st);
                }
                shared.take_up(&mut st);
            }
            if st.stop {
                return End::Stopped;
            }
            if !st.reconfigure && st.drawn == crate::canvas_key(&st) && !interface.due(&st, shared.now()) {
                // nothing new to draw: the canvas has stood long enough
                continue;
            }
            (st.window_size, std::mem::replace(&mut st.reconfigure, false))
        };
        first.asked(Instant::now());
        if reconfigure || config.is_none() {
            config = configure(&gpu, &surface, size);
            if let Some(c) = config.as_ref()
                && renderer.as_ref().is_none_or(|r| r.format() != c.format)
            {
                let mut r = Renderer::new(&gpu.device, c.format);
                // a driver may draw nothing and say nothing: OpenGL ES then (it has no other to go to)
                match r.shows_a_canvas(&gpu) {
                    Ok(true) => {}
                    Ok(false) if on_gl => {
                        log::warn!("a test canvas doesn't show on this device: drawn on all the same")
                    }
                    Ok(false) => {
                        log::error!("a test canvas doesn't show on this device");
                        return End::Lost;
                    }
                    Err(e) => log::warn!("whether the canvas shows couldn't be checked: {e}"),
                }
                interface.made_for(&gpu, c.format);
                renderer = Some(r);
            }
        }
        let (Some(c), Some(r)) = (config.as_ref(), renderer.as_mut()) else {
            std::thread::sleep(Duration::from_millis(16));
            continue;
        };
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) => {
                refused = 0;
                f
            }
            wgpu::CurrentSurfaceTexture::Suboptimal(f) => {
                shared.state.lock().reconfigure = true;
                f
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                shared.state.lock().reconfigure = true;
                std::thread::sleep(Duration::from_millis(4));
                continue;
            }
            // refused over and over: as good as lost
            wgpu::CurrentSurfaceTexture::Validation => {
                refused += 1;
                if refused >= REFUSED_MOST {
                    log::error!("the window's surface refuses every frame");
                    return End::Lost;
                }
                std::thread::sleep(Duration::from_millis(4));
                continue;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                std::thread::sleep(Duration::from_millis(4));
                continue;
            }
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let commands = {
            let mut st = shared.state.lock();
            if st.window_size != size {
                continue;
            }
            let began = shared.now();
            shared.paints(&st);
            let more = st.editor.flush_frame();
            st.mind_lapse();
            // (a stroke with dabs left has the next frame at once)
            st.drawn = if more { 0 } else { crate::canvas_key(&st) };
            shared.frame_gathered(&mut st, began);
            r.set_budget(losses.budget(crate::memory::canvas_on_gpu(st.ui.device_memory)));
            let surround = st.ui.theme().colours().surround;
            let commands = crate::draw(&st.editor, surround, r, &gpu.device, &gpu.queue, &view, (c.width, c.height));
            shared.frame_drawn(r.last_work());
            interface.gather(&mut st, began, size);
            shared.painted();
            commands
        };
        let over = interface.draw(&gpu, &view);
        gpu.queue.submit([commands].into_iter().chain(over));
        gpu.queue.present(frame);
        shared.frame_shown();
        first.shown(Instant::now());
    }
}

/// Sets the surface up for `size` pixels in a format that isn't sRGB (the canvas's colours are
/// sent as they are), or none while the GPU refuses it.
fn configure(gpu: &Gpu, surface: &wgpu::Surface<'_>, size: (u32, u32)) -> Option<wgpu::SurfaceConfiguration> {
    let caps = surface.get_capabilities(&gpu.adapter);
    let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).or_else(|| caps.formats.first().copied())?;
    let mut config = surface.get_default_config(&gpu.adapter, size.0.max(1), size.1.max(1))?;
    config.format = format;
    config.view_formats = Vec::new();
    config.present_mode = wgpu::PresentMode::Fifo;
    if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
        config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
    }
    surface.configure(&gpu.device, &config);
    Some(config)
}
