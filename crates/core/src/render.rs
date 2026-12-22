//! The render thread (Android): owns the window's surface and draws a frame whenever what the
//! canvas shows changes, the window's size changes, or it is told to stop.

use std::sync::Arc;
use std::time::{Duration, Instant};

use craftstudiopaint_gpu::{Gpu, Losses, Renderer, wgpu};
use ndk::native_window::NativeWindow;

use crate::Shared;

/// The frames a surface refuses in a row (4 ms apart) before its device is taken as lost.
const REFUSED_MOST: u32 = 250;

pub(crate) fn run(shared: Arc<Shared>, window: NativeWindow) {
    let mut losses = Losses::default();
    // a device lost, or one that couldn't be made: another, after a while when it was soon
    while draw_until_lost(&shared, &window, &losses) {
        let now = shared.now();
        let wait = losses.lost(now);
        log::warn!("the canvas's GPU device is made again in {wait} s ({} in a row)", losses.in_a_row());
        let until = Instant::now() + Duration::from_secs_f64(wait);
        let mut st = shared.state.lock();
        // the next may take the app with it: what isn't saved is kept first
        st.mind_recovery(now, true);
        while !st.stop && !shared.wake.wait_until(&mut st, until).timed_out() {}
        if st.stop {
            break;
        }
        st.drawn = 0;
        st.reconfigure = true;
    }
    drop(window);
}

/// Draws into `window` until told to stop (false) or until the GPU's device is lost or can't be made
/// (true).
fn draw_until_lost(shared: &Shared, window: &NativeWindow, losses: &Losses) -> bool {
    let instance = wgpu::Instance::default();
    let surface = match crate::window::create_surface(&instance, window) {
        Ok(s) => s,
        Err(e) => {
            log::error!("the window's surface: {e}");
            return true;
        }
    };
    let gpu = match Gpu::for_surface(instance, &surface) {
        Ok(g) => g,
        Err(e) => {
            log::error!("{e}");
            return true;
        }
    };
    let mut renderer: Option<Renderer> = None;
    let mut config: Option<wgpu::SurfaceConfiguration> = None;
    let mut refused = 0;
    loop {
        if gpu.lost() {
            return true;
        }
        let (size, reconfigure) = {
            let mut st = shared.state.lock();
            while !st.stop && !st.reconfigure && st.drawn == crate::canvas_key(&st) {
                if st.editor.wants_ticks() {
                    // a stroke spraying while the pen is held still: more dabs each frame
                    shared.wake.wait_for(&mut st, Duration::from_millis(16));
                    let now = shared.now();
                    st.editor.tick(now);
                } else {
                    shared.wake.wait(&mut st);
                }
            }
            if st.stop {
                return false;
            }
            (st.window_size, std::mem::replace(&mut st.reconfigure, false))
        };
        if reconfigure || config.is_none() {
            config = configure(&gpu, &surface, size);
            if let Some(c) = config.as_ref()
                && renderer.as_ref().is_none_or(|r| r.format() != c.format)
            {
                renderer = Some(Renderer::new(&gpu.device, c.format));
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
                    return true;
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
            st.editor.flush();
            st.drawn = crate::canvas_key(&st);
            shared.frame_gathered(&mut st, began);
            r.set_budget(losses.budget(crate::memory::canvas_on_gpu(st.ui.device_memory)));
            let surround = st.ui.theme().colours().surround;
            let commands = crate::draw(&st.editor, surround, r, &gpu.device, &gpu.queue, &view, (c.width, c.height));
            shared.frame_drawn(r.last_work());
            commands
        };
        gpu.queue.submit([commands]);
        gpu.queue.present(frame);
        shared.frame_shown();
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
