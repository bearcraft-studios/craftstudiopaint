//! The window's surface and its device: each frame the core's renderer draws the canvas, and egui
//! draws the interface over it.

use std::sync::Arc;
use std::time::{Duration, Instant};

use craftstudiopaint_core::Session;
use craftstudiopaint_core::applog::stall;
use craftstudiopaint_core::gpu::{Gpu, NotMade, Renderer, Software};
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

use crate::ui::{self, UiState};

pub struct Screen {
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    /// None while the window has no size (minimised) or the GPU refused it.
    config: Option<wgpu::SurfaceConfiguration>,
    gpu: Gpu,
    pub egui: egui_winit::State,
    /// Made for the surface's format.
    renderer: egui_wgpu::Renderer,
    /// The canvas's, made for the surface's format.
    canvas: Renderer,
    /// What the canvas's may take of the GPU's memory.
    budget: u64,
    /// The frames the surface refused in a row.
    refused: u32,
    format: wgpu::TextureFormat,
    /// When the interface asked for its next frame (a tooltip coming up); none: when something
    /// happens.
    pub next_frame: Option<Instant>,
}

impl Screen {
    /// The window's screen, on the graphics backend this start begins from or the first after it
    /// that can be made, on a software GPU only when none draws on the computer's own chip
    /// (`craftstudiopaint_core::gpu_start`).
    pub fn new(window: Arc<Window>, display: &OwnedDisplayHandle) -> Result<Screen, String> {
        craftstudiopaint_core::gpu_start::start(|backends, software| {
            Screen::on(Arc::clone(&window), display, backends, software)
        })
    }

    /// The window's screen on one of `backends`, its GPU perhaps a `software` one.
    fn on(
        window: Arc<Window>,
        display: &OwnedDisplayHandle,
        backends: wgpu::Backends,
        software: Software,
    ) -> Result<Screen, NotMade> {
        let mut instance = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(display.clone()));
        instance.backends = backends;
        let instance = wgpu::Instance::new(instance);
        let surface = instance.create_surface(Arc::clone(&window)).map_err(|e| format!("the window's surface: {e}"))?;
        let gpu = Gpu::for_surface_with(instance, &surface, software)?;
        let (adapter, device) = (&gpu.adapter, &gpu.device);
        let size = window.inner_size();
        let config = configure(adapter, device, &surface, size.width, size.height);
        let format = config.as_ref().map_or(wgpu::TextureFormat::Bgra8Unorm, |c| c.format);
        let renderer = egui_wgpu::Renderer::new(device, format, egui_wgpu::RendererOptions::default());
        let mut canvas = Renderer::new(device, format);
        if gpu.on_gl() {
            draws_on_gl(&mut canvas, &gpu, config.is_some() || size.width == 0 || size.height == 0)?;
        }
        let ctx = egui::Context::default();
        keys_to_the_canvas(&ctx);
        let egui = egui_winit::State::new(
            ctx,
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            usize::try_from(device.limits().max_texture_dimension_2d).ok(),
        );
        Ok(Screen {
            window,
            surface,
            config,
            gpu,
            egui,
            renderer,
            canvas,
            budget: u64::MAX,
            refused: 0,
            format,
            next_frame: None,
        })
    }

    /// Whether the GPU's device is lost: the window shows nothing new until it has another screen.
    pub fn lost(&self) -> bool {
        self.gpu.lost() || self.refused >= REFUSED_MOST
    }

    /// The canvas may take `bytes` of the GPU's memory.
    pub fn set_canvas_budget(&mut self, bytes: u64) {
        self.budget = bytes;
        self.canvas.set_budget(bytes);
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config = configure(&self.gpu.adapter, &self.gpu.device, &self.surface, width, height);
        if let Some(format) = self.config.as_ref().map(|c| c.format).filter(|f| *f != self.format) {
            self.format = format;
            self.renderer = egui_wgpu::Renderer::new(&self.gpu.device, format, egui_wgpu::RendererOptions::default());
            self.canvas = Renderer::new(&self.gpu.device, format);
            self.canvas.set_budget(self.budget);
        }
    }

    /// Runs the interface over `session` and shows it.
    pub fn frame(&mut self, session: &Arc<Session>, state: &mut UiState) {
        let began = Instant::now();
        stall::at(stall::Doing::Interface);
        let raw = self.egui.take_egui_input(&self.window);
        let output = self.egui.egui_ctx().clone().run_ui(raw, |ui| ui::editor(ui, session, state));
        let interface = began.elapsed();
        let waited = self.draw(output, session);
        let drawing = began.elapsed().saturating_sub(interface + waited);
        stall::window_frame(&[("the interface", interface), ("waiting for a picture", waited), ("drawing", drawing)]);
    }

    /// Draws the frame and shows it: how long it waited for the window's next picture.
    fn draw(&mut self, output: egui::FullOutput, session: &Session) -> Duration {
        stall::at(stall::Doing::Canvas);
        let egui::FullOutput { platform_output, mut textures_delta, shapes, pixels_per_point, viewport_output } =
            output;
        // the interface asked for another frame: at once (an animation running) or after a while
        // (a tooltip coming up, the main loop waking for it)
        let delay = viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.repaint_delay);
        let (now, later) = next_frame(delay, Instant::now());
        if now {
            self.window.request_redraw();
        }
        self.next_frame = later;
        // (a pen the app reads itself has a cursor of its own)
        crate::pen::set_cursor(platform_output.cursor_icon);
        self.egui.handle_platform_output(&self.window, platform_output);
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        for (id, deltas) in std::mem::take(&mut textures_delta.set) {
            for delta in &deltas {
                self.renderer.update_texture(device, queue, id, delta);
            }
        }
        for id in std::mem::take(&mut textures_delta.free) {
            self.renderer.free_texture(&id);
        }
        let Some(config) = self.config.as_ref() else { return Duration::ZERO };
        let size = (config.width, config.height);
        let asked = Instant::now();
        stall::at(stall::Doing::Picture);
        let got = self.surface.get_current_texture();
        let waited = asked.elapsed();
        stall::at(stall::Doing::Canvas);
        let frame = match got {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => {
                self.refused = 0;
                f
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.resize(size.0, size.1);
                self.window.request_redraw();
                return waited;
            }
            // a hidden window gives none; the others are worth a line in the log
            wgpu::CurrentSurfaceTexture::Occluded => return waited,
            wgpu::CurrentSurfaceTexture::Timeout => {
                log::warn!("the window's surface gave no frame in time");
                return waited;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                log::warn!("the window's surface refused a frame");
                self.refused += 1;
                self.window.request_redraw();
                return waited;
            }
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let canvas = session.render(&mut self.canvas, &self.gpu.device, &self.gpu.queue, &view, size);
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let jobs = self.egui.egui_ctx().tessellate(shapes, pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [size.0, size.1], pixels_per_point };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("interface") });
        let uploads = self.renderer.update_buffers(device, queue, &mut encoder, &jobs, &screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interface"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    // over the canvas
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
        }
        queue.submit([canvas].into_iter().chain(uploads).chain([encoder.finish()]));
        self.window.pre_present_notify();
        queue.present(frame);
        craftstudiopaint_core::gpu_start::drew();
        session.frame_shown();
        waited
    }
}

/// Fails where OpenGL takes the window's surface but not its set up, or draws nothing and says
/// nothing (old drivers do): what is left after it draws at least.
fn draws_on_gl(canvas: &mut Renderer, gpu: &Gpu, set_up: bool) -> Result<(), String> {
    if !set_up {
        return Err("the window's surface couldn't be set up".to_owned());
    }
    match canvas.shows_a_canvas(gpu) {
        Ok(true) => Ok(()),
        Ok(false) => Err("a test canvas doesn't show on it".to_owned()),
        Err(e) => {
            log::warn!("whether the canvas shows couldn't be checked: {e}");
            Ok(())
        }
    }
}

/// The frames a surface refuses in a row before its device is taken as lost.
const REFUSED_MOST: u32 = 10;

/// When the next frame is due for the interface's repaint delay at `now`: at once (true), at a
/// time, or not until something happens (no delay, or one too long to count).
fn next_frame(delay: Option<Duration>, now: Instant) -> (bool, Option<Instant>) {
    match delay {
        Some(d) if d.is_zero() => (true, None),
        Some(d) => (false, now.checked_add(d)),
        None => (false, None),
    }
}

/// Sets the surface up for a window of `width` by `height` pixels: none while it has no size.
fn configure(
    adapter: &wgpu::Adapter,
    device: &wgpu::Device,
    surface: &wgpu::Surface<'_>,
    width: u32,
    height: u32,
) -> Option<wgpu::SurfaceConfiguration> {
    if width == 0 || height == 0 {
        return None;
    }
    let caps = surface.get_capabilities(adapter);
    // egui draws in gamma space: a format that isn't sRGB shows its colours as given
    let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).or_else(|| caps.formats.first().copied())?;
    let mut config = surface.get_default_config(adapter, width, height)?;
    config.format = format;
    config.view_formats = Vec::new();
    config.present_mode = wgpu::PresentMode::Fifo;
    surface.configure(device, &config);
    Some(config)
}

/// Ctrl (Command) with + - 0 zoom the canvas (the app's own shortcuts), not egui's whole interface:
/// egui's own zoom keys would take those presses before the app saw them.
pub fn keys_to_the_canvas(ctx: &egui::Context) {
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repaint_asked_for_later_is_due_then_and_one_at_once_now() {
        let now = Instant::now();
        assert_eq!(next_frame(Some(Duration::ZERO), now), (true, None));
        // a tooltip half a second away
        assert_eq!(next_frame(Some(Duration::from_millis(500)), now), (false, Some(now + Duration::from_millis(500))));
        // egui's "never" and no output at all
        assert_eq!(next_frame(Some(Duration::MAX), now), (false, None));
        assert_eq!(next_frame(None, now), (false, None));
    }

    /// One frame with `key` pressed under Ctrl (and Shift): the interface's scale after it, and the
    /// key events the frame left for the app.
    fn press(ctx: &egui::Context, key: egui::Key, shift: bool) -> (f32, usize) {
        let modifiers = egui::Modifiers { ctrl: true, command: true, shift, ..Default::default() };
        let raw = egui::RawInput {
            events: vec![
                egui::Event::ModifiersChanged(modifiers),
                egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers },
            ],
            ..Default::default()
        };
        let mut seen = 0;
        let mut out = ctx.run_ui(raw, |ui| {
            seen = ui.input(|i| i.events.iter().filter(|e| matches!(e, egui::Event::Key { .. })).count());
        });
        // no painter here: the textures are dropped on purpose
        out.textures_delta.clear();
        // a new scale is taken up at the start of the next frame
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        (ctx.zoom_factor(), seen)
    }

    #[test]
    fn ctrl_plus_and_minus_reach_the_app_and_leave_the_interface_scale_alone() {
        for (key, shift) in [
            (egui::Key::Plus, false),
            (egui::Key::Equals, false),
            (egui::Key::Equals, true),
            (egui::Key::Plus, true),
            (egui::Key::Minus, false),
        ] {
            let ctx = egui::Context::default();
            keys_to_the_canvas(&ctx);
            let (zoom, seen) = press(&ctx, key, shift);
            assert_eq!(zoom, 1.0, "{key:?} shift {shift}: the interface was scaled");
            assert_eq!(seen, 1, "{key:?} shift {shift}: the app didn't get the key");
        }
    }

    /// What egui does without the switch, so the test above proves something.
    #[test]
    fn egui_left_to_itself_scales_its_interface() {
        let ctx = egui::Context::default();
        let (zoom, _) = press(&ctx, egui::Key::Plus, false);
        assert!(zoom > 1.0, "zoom {zoom}");
    }

    /// The program starts without the system's OpenGL, which takes 60 ms to load and which most
    /// starts never come to. Looked at in a process of its own, as another test may load it.
    #[test]
    #[cfg(windows)]
    #[allow(unsafe_code)]
    fn opengl_isn_t_loaded_before_a_start_comes_to_it() {
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        const ALONE: &str = "CRAFTSTUDIOPAINT_TEST_ALONE";
        if std::env::var_os(ALONE).is_some() {
            // SAFETY: asks by a constant name whether a library is loaded; nothing is kept of it
            assert!(unsafe { GetModuleHandleW(windows::core::w!("opengl32.dll")) }.is_err());
            return;
        }
        let ran = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "screen::tests::opengl_isn_t_loaded_before_a_start_comes_to_it"])
            .env(ALONE, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&ran.stdout);
        assert!(ran.status.success() && said.contains("1 passed"), "{said}");
    }
}
