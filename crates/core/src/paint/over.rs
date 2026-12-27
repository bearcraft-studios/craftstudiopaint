//! The interface over the canvas where the core draws both into one window (the iPad's and the
//! iPhone's app): the render thread paints the frame the app last asked to show
//! ([`crate::Session::show_interface`]) right after the canvas, and paints it again only when
//! another is shown or the selection's border marches on.
// (the desktop app paints in its window's own frame, with only [`super`])
#![cfg_attr(not(target_os = "ios"), allow(dead_code))]

use std::collections::HashMap;
use std::sync::Arc;

use craftstudiopaint_gpu::{Gpu, wgpu};
use egui::epaint::FontColorTransferFunction;

use super::{Pictures, interface_fonts, paint, system_faces};
use crate::{Shape, State, TextField, UiFrame, UiImage};

/// A frame of the interface as triangles, ready to be drawn over any number of canvas frames.
pub struct Over {
    ctx: egui::Context,
    renderer: egui_wgpu::Renderer,
    pictures: Pictures,
    jobs: Vec<egui::ClippedPrimitive>,
    /// The window `jobs` are for; none before the first.
    screen: Option<egui_wgpu::ScreenDescriptor>,
    /// `jobs` aren't on the GPU yet.
    fresh: bool,
}

impl Over {
    /// Draws into targets of `format`.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Over {
        use craftstudiopaint_engine::text as t;
        let ctx = egui::Context::default();
        // the faces the core measured its text with
        ctx.set_fonts(interface_fonts(t::interface_face(), t::words_face()));
        system_faces(&ctx);
        ctx.all_styles_mut(|s| s.visuals.text_options.color_transfer_function = FontColorTransferFunction::Off);
        Over {
            ctx,
            renderer: egui_wgpu::Renderer::new(device, format, egui_wgpu::RendererOptions::default()),
            pictures: Pictures::default(),
            jobs: Vec::new(),
            screen: None,
            fresh: false,
        }
    }

    /// The pictures `frame` names that aren't here yet, or not as they are now.
    fn missing(&self, frame: &UiFrame) -> Vec<u64> {
        self.pictures.missing(frame)
    }

    /// Lays `frame` out for a window of `size` pixels, `unit` of them an interface unit: `border` in
    /// place of its selection's border, the pictures it names from `image`.
    pub fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &UiFrame,
        border: Option<&[Shape]>,
        (width, height): (u32, u32),
        unit: f32,
        image: &mut dyn FnMut(u64) -> Option<UiImage>,
    ) {
        let unit = if unit.is_finite() && unit > 0.0 { unit } else { 1.0 };
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width as f32 / unit, height as f32 / unit),
            )),
            max_texture_side: usize::try_from(device.limits().max_texture_dimension_2d).ok(),
            ..Default::default()
        };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(unit);
        let pictures = &mut self.pictures;
        let output = self.ctx.run_ui(raw, |ui| paint(ui, pictures, frame, border, image));
        let egui::FullOutput { mut textures_delta, shapes, pixels_per_point, .. } = output;
        for (id, deltas) in std::mem::take(&mut textures_delta.set) {
            for delta in &deltas {
                self.renderer.update_texture(device, queue, id, delta);
            }
        }
        for id in std::mem::take(&mut textures_delta.free) {
            self.renderer.free_texture(&id);
        }
        self.jobs = self.ctx.tessellate(shapes, pixels_per_point);
        self.screen = Some(egui_wgpu::ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point });
        self.fresh = true;
    }

    /// Draws the frame laid out last over what is in `view`: the commands, to be submitted after
    /// those that draw what is under it.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(screen) = &self.screen else { return Vec::new() };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("interface") });
        let mut commands = Vec::new();
        if std::mem::take(&mut self.fresh) {
            commands = self.renderer.update_buffers(device, queue, &mut encoder, &self.jobs, screen);
        }
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interface"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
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
            self.renderer.render(&mut pass.forget_lifetime(), &self.jobs, screen);
        }
        commands.push(encoder.finish());
        commands
    }
}

/// The interface as the app last asked for it to show, for the render thread to paint.
#[derive(Default)]
pub(crate) struct Shown {
    frame: Option<Arc<UiFrame>>,
    /// Counts the frames shown (0: none yet).
    pub(crate) version: u64,
}

impl Shown {
    pub(crate) fn show(&mut self, frame: Arc<UiFrame>) {
        self.frame = Some(frame);
        self.version = self.version.wrapping_add(1).max(1);
    }
}

/// What the app's own part has to know of the frame the core paints.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownInterface {
    /// The field typed in, which the app shows itself, with the system's keyboard.
    pub field: Option<TextField>,
    /// The system's bar at the foot of the screen shows under the interface (the phone layout's);
    /// else the interface has that room.
    pub navigation_bar: bool,
    /// It shows in its light colours: the system's status bar's letters over it dark (see
    /// [`crate::ui::theme::pad_status_bar_colour`]).
    pub light: bool,
    /// None of this is said yet: a frame of the canvas is being painted. The app asks again with the
    /// screen's next frame and leaves all as it is until then.
    pub later: bool,
    /// [`crate::Session::ui_revision`] as it was made.
    pub revision: u64,
    /// The interface asks something of the app: [`crate::Session::take_requests`].
    pub asks: bool,
    /// [`crate::Session::ui_wake_after`] as it was made.
    pub wake_after: f64,
}

impl ShownInterface {
    pub(crate) const LATER: ShownInterface = ShownInterface {
        field: None,
        navigation_bar: false,
        light: false,
        later: true,
        revision: 0,
        asks: false,
        wake_after: -1.0,
    };
}

/// A frame taken from the session, to be laid out once the session is let go of.
struct New {
    frame: Arc<UiFrame>,
    unit: f32,
    size: (u32, u32),
    images: HashMap<u64, UiImage>,
}

/// The render thread's part: which frame is painted, and what of a newer one was taken.
#[derive(Default)]
pub(crate) struct Interface {
    over: Option<Over>,
    version: u64,
    size: (u32, u32),
    /// The selection's border as it marched on, and when (the session's clock) it does again.
    border: Option<(Vec<Shape>, f64)>,
    new: Option<New>,
}

impl Interface {
    /// The window's device or its format is another: all of it is made for this one.
    pub(crate) fn made_for(&mut self, gpu: &Gpu, format: wgpu::TextureFormat) {
        *self = Interface { over: Some(Over::new(&gpu.device, format)), ..Interface::default() };
    }

    /// When (the session's clock) it changes without being shown anew: the selection's border.
    pub(crate) fn marches(&self) -> Option<f64> {
        self.border.as_ref().map(|(_, at)| *at)
    }

    /// Whether what is painted isn't what shows at `now` any more.
    pub(crate) fn due(&self, st: &State, now: f64) -> bool {
        self.over.is_some() && (self.version != st.shown.version || self.marches().is_some_and(|at| at <= now))
    }

    /// Takes what has to be painted anew at `now` for a window of `size` pixels, if anything (with
    /// the session held; [`Interface::draw`] does the rest without it).
    pub(crate) fn gather(&mut self, st: &mut State, now: f64, size: (u32, u32)) {
        let Some(over) = &self.over else { return };
        if self.size == size && !self.due(st, now) {
            return;
        }
        let Some(frame) = st.shown.frame.clone() else { return };
        self.version = st.shown.version;
        self.size = size;
        self.border = (frame.border_from != frame.border_to)
            .then(|| st.ui.border(&st.editor, now))
            .flatten()
            .map(|b| (b.shapes, now + b.after));
        let images = over.missing(&frame).into_iter().filter_map(|id| Some((id, st.ui.image(id, &st.editor)?)));
        let images = images.collect();
        self.new = Some(New { frame, unit: st.ui.app_density(), size, images });
    }

    /// The interface over the canvas in `view`, laid out first when what was gathered is new.
    pub(crate) fn draw(&mut self, gpu: &Gpu, view: &wgpu::TextureView) -> Vec<wgpu::CommandBuffer> {
        let Some(over) = self.over.as_mut() else { return Vec::new() };
        if let Some(mut new) = self.new.take() {
            let border = self.border.as_ref().map(|(shapes, _)| shapes.as_slice());
            over.paint(&gpu.device, &gpu.queue, &new.frame, border, new.size, new.unit, &mut |id| {
                new.images.remove(&id)
            });
        }
        over.draw(&gpu.device, &gpu.queue, view)
    }
}

#[cfg(test)]
mod tests;
