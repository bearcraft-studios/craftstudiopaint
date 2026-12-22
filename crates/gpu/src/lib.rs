//! Craft Studio Paint's GPU renderer (wgpu): compositing the layers and presenting the canvas to a
//! window surface, for what `craftstudiopaint-engine` describes.
//!
//! The core describes the canvas as its layers back to front (each a picture with an opacity and
//! perhaps a layer colour, which replaces its colour and keeps its coverage). The renderer keeps a
//! texture per picture, sending only the tiles whose version changed; composites them over the
//! paper into a canvas texture (with smaller copies for zooming out) only when what the frame describes
//! changes (all of it again) or a tile was sent (only round the tiles sent); and every time draws that
//! canvas into the target through the view. A frame that only moves the view draws the canvas once.

use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::mpsc;

use craftstudiopaint_engine::raster::{Raster, TILE, TILE_BYTES};

pub use wgpu;

/// The format of the layers' and the canvas's textures: premultiplied bytes, blended as they are.
pub const CANVAS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The most bytes of layer textures kept on the GPU at once (the least recently drawn go first).
pub const LAYER_BUDGET: u64 = 256 << 20;

/// A device to draw with.
#[derive(Clone, Debug)]
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    /// A device with no window (tests, exports). `WGPU_BACKEND` (e.g. `gl`) names its backends by
    /// hand, so the GPU tests can run on each backend a device has.
    pub fn headless() -> Result<Gpu, String> {
        Gpu::create(wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env()), None)
    }

    /// A device that can draw into `surface`, made from `instance`.
    pub fn for_surface(instance: wgpu::Instance, surface: &wgpu::Surface<'_>) -> Result<Gpu, String> {
        Gpu::create(instance, Some(surface))
    }

    fn create(instance: wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<Gpu, String> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: surface,
            apply_limit_buckets: false,
        }))
        .map_err(|e| format!("no GPU: {e}"))?;
        let info = adapter.get_info();
        log::info!("GPU: {} ({:?}), driver {} {}", info.name, info.backend, info.driver, info.driver_info);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("craftstudiopaint"),
            required_limits: adapter.limits(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|e| format!("the GPU's device: {e}"))?;
        // a validation error must never take the app down: log it instead
        device.on_uncaptured_error(std::sync::Arc::new(|e| log::error!("GPU error: {e}")));
        Ok(Gpu { instance, adapter, device, queue })
    }
}

/// One layer of a frame: a picture, its opacity, and its layer colour (its colour replaced) if any.
#[derive(Clone, Copy, Debug)]
pub struct FrameLayer<'a> {
    /// Names the picture's texture: the same id means the same texture, updated tile by tile.
    pub id: u64,
    pub pixels: &'a Raster,
    pub opacity: f32,
    pub tint: Option<[f32; 3]>,
}

/// What a frame of the canvas shows.
#[derive(Clone, Debug)]
pub struct Frame<'a> {
    /// The canvas's size in pixels.
    pub canvas: (u32, u32),
    /// The paper's colour (sRGB, opaque), or none for a clear canvas.
    pub paper: Option<[f32; 3]>,
    /// Back to front.
    pub layers: Vec<FrameLayer<'a>>,
}

impl Frame<'_> {
    /// A number for everything the frame describes but the pictures' pixels (those are followed by
    /// their tiles' versions): the same number and no tile sent means the same composite.
    fn described(&self, size: (u32, u32)) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        let mut add = |v: u64| h = (h ^ v).wrapping_mul(0x100_0000_01b3).rotate_left(23);
        let bits = |v: f32| u64::from(v.to_bits());
        let rgb =
            |c: Option<[f32; 3]>| c.map_or(0, |[r, g, b]| (1 << 63) | ((bits(r) << 31) ^ (bits(g) << 15) ^ bits(b)));
        add(u64::from(size.0) << 32 | u64::from(size.1));
        add(rgb(self.paper));
        add(self.layers.len() as u64);
        for l in &self.layers {
            add(l.id);
            add(u64::from(l.opacity.to_bits()));
            add(rgb(l.tint));
        }
        h
    }
}

/// What a render cost the GPU ([`Renderer::last_work`]), counted, not timed: the same on every
/// device, for the log's frames and the tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    /// Tiles sent to the pictures' textures, and their bytes.
    pub tiles_sent: u32,
    pub bytes_sent: u64,
    /// Pixels drawn into the canvas texture and its smaller copies: every layer's and every copy's.
    pub composed: u64,
    /// Passes begun (compositing, each smaller copy, showing).
    pub passes: u32,
    /// The targets' pixels the canvas was shown in.
    pub shown: u64,
}

/// Part of the canvas in pixels: left, top, right, bottom (the last two past its end).
type Part = [u32; 4];

fn joined(a: Option<Part>, b: Option<Part>) -> Option<Part> {
    match (a, b) {
        (Some(a), Some(b)) => Some([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]),
        (a, b) => a.or(b),
    }
}

/// `part` of the whole picture as it lies in the smaller copy `level` (0: itself) of a picture of
/// `size`: every pixel there that takes anything from it.
fn part_at(part: Part, level: u32, size: (u32, u32)) -> Part {
    let side = |s: u32| (s >> level).max(1);
    let up = |v: u32| (((u64::from(v) + (1u64 << level) - 1) >> level) as u32).max(1);
    let (w, h) = (side(size.0), side(size.1));
    [(part[0] >> level).min(w - 1), (part[1] >> level).min(h - 1), up(part[2]).min(w), up(part[3]).min(h)]
}

/// The view: the canvas-to-target map `p ↦ (a·x + c·y + e, b·x + d·y + f)` in target pixels.
pub type ViewMap = [f32; 6];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LayerParams {
    tint: [f32; 4],
    opacity: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DisplayParams {
    m: [f32; 4],
    t: [f32; 4],
    screen: [f32; 4],
}

/// Each layer's parameters sit this far apart in their buffer (the dynamic offset's alignment).
const PARAMS_STRIDE: u64 = 256;

struct LayerTex {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: (u32, u32),
    /// Each tile's version as sent (0: clear).
    versions: Vec<u64>,
    /// The render that last drew it.
    used: u64,
}

struct CanvasTex {
    texture: wgpu::Texture,
    size: (u32, u32),
    /// One view per mip level, and one of them all.
    levels: Vec<wgpu::TextureView>,
    all: wgpu::TextureView,
}

/// Draws frames of one canvas into targets of one format.
pub struct Renderer {
    format: wgpu::TextureFormat,
    layer_pipeline: wgpu::RenderPipeline,
    /// Puts part of the canvas back to the paper before its layers are laid there again.
    clear_pipeline: wgpu::RenderPipeline,
    layer_bgl: wgpu::BindGroupLayout,
    layer_params: wgpu::Buffer,
    params_capacity: u64,
    down_pipeline: wgpu::RenderPipeline,
    down_bgl: wgpu::BindGroupLayout,
    display_pipeline: wgpu::RenderPipeline,
    display_bgl: wgpu::BindGroupLayout,
    display_params: wgpu::Buffer,
    sampler: wgpu::Sampler,
    canvas: Option<CanvasTex>,
    composed: Option<u64>,
    layers: HashMap<u64, LayerTex>,
    renders: u64,
    work: Work,
    whole: bool,
    /// The checker's two colours under clear parts of the canvas, `0xRRGGBB`: the light squares'
    /// (the canvas's corner) and the others'.
    checker: [u32; 2],
}

/// The checker's colours at first: white and `#CCCCCC`.
pub const CHECKER: [u32; 2] = [0xFF_FFFF, 0xCC_CCCC];

const PREMULTIPLIED_OVER: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
};

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages, dynamic: bool, size: u64) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: NonZeroU64::new(size),
        },
        count: None,
    }
}

fn pipeline(
    device: &wgpu::Device,
    label: &str,
    source: &str,
    bgl: &wgpu::BindGroupLayout,
    (vs, fs): (&str, &str),
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    topology: wgpu::PrimitiveTopology,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(bgl)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some(vs),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState { topology, ..Default::default() },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Begins a pass drawing into `view`.
fn begin<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

static ZEROS: [u8; TILE_BYTES] = [0; TILE_BYTES];

impl Renderer {
    /// A renderer drawing into targets of `format`.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Renderer {
        let frag = wgpu::ShaderStages::FRAGMENT;
        let layer_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("layer"),
            entries: &[texture_entry(0), uniform_entry(1, frag, true, size_of::<LayerParams>() as u64)],
        });
        let down_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("down"),
            entries: &[texture_entry(0)],
        });
        let display_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("display"),
            entries: &[
                texture_entry(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: frag,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                uniform_entry(2, wgpu::ShaderStages::VERTEX_FRAGMENT, false, size_of::<DisplayParams>() as u64),
            ],
        });
        let list = wgpu::PrimitiveTopology::TriangleList;
        let layer_pipeline = pipeline(
            device,
            "layer",
            include_str!("shaders/layer.wgsl"),
            &layer_bgl,
            ("vs_full", "fs_layer"),
            CANVAS_FORMAT,
            Some(PREMULTIPLIED_OVER),
            list,
        );
        let clear_pipeline = pipeline(
            device,
            "clear",
            include_str!("shaders/layer.wgsl"),
            &layer_bgl,
            ("vs_full", "fs_clear"),
            CANVAS_FORMAT,
            None,
            list,
        );
        let down_pipeline = pipeline(
            device,
            "down",
            include_str!("shaders/down.wgsl"),
            &down_bgl,
            ("vs_full", "fs_down"),
            CANVAS_FORMAT,
            None,
            list,
        );
        let display_pipeline = pipeline(
            device,
            "display",
            include_str!("shaders/display.wgsl"),
            &display_bgl,
            ("vs_display", "fs_display"),
            format,
            Some(PREMULTIPLIED_OVER),
            wgpu::PrimitiveTopology::TriangleStrip,
        );
        let params_capacity = 16;
        let layer_params = params_buffer(device, params_capacity);
        let display_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("display"),
            size: size_of::<DisplayParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("canvas"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Renderer {
            format,
            layer_pipeline,
            clear_pipeline,
            layer_bgl,
            layer_params,
            params_capacity,
            down_pipeline,
            down_bgl,
            display_pipeline,
            display_bgl,
            display_params,
            sampler,
            canvas: None,
            composed: None,
            layers: HashMap::new(),
            renders: 0,
            work: Work::default(),
            whole: false,
            checker: CHECKER,
        }
    }

    /// The checker's two colours under clear parts of the canvas, `0xRRGGBB`: the light squares'
    /// (the one at the canvas's corner) and the others'.
    pub fn set_checker(&mut self, checker: [u32; 2]) {
        self.checker = checker.map(|c| c & 0xFF_FFFF);
    }

    /// The format of the targets it draws into.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// How many layer textures it keeps.
    pub fn kept_layers(&self) -> usize {
        self.layers.len()
    }

    /// What the last render cost the GPU.
    pub fn last_work(&self) -> Work {
        self.work
    }

    /// Lays the whole canvas again on every frame, as the renderer did before it followed the parts
    /// painted: what the tests and the log's numbers are compared with.
    pub fn lay_whole_always(&mut self, on: bool) {
        self.whole = on;
    }

    /// Forgets the composite, so the next render makes it again.
    pub fn invalidate(&mut self) {
        self.composed = None;
    }

    /// Draws `frame` into `target` (`target_size` pixels) through `view`, over `surround` (the
    /// target's colour around the canvas, as the target encodes it). The commands are returned to
    /// be submitted before anything drawn over them.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &Frame<'_>,
        target: &wgpu::TextureView,
        target_size: (u32, u32),
        view: ViewMap,
        surround: [f32; 4],
    ) -> wgpu::CommandBuffer {
        self.renders += 1;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("canvas") });
        let max_side = device.limits().max_texture_dimension_2d;
        let size = (frame.canvas.0.clamp(1, max_side), frame.canvas.1.clamp(1, max_side));
        if self.canvas.as_ref().is_none_or(|c| c.size != size) {
            self.canvas = Some(canvas_texture(device, size));
            self.composed = None;
        }
        self.work = Work::default();
        let mut sent = None;
        for layer in &frame.layers {
            sent = joined(sent, self.sync_layer(device, queue, layer.id, layer.pixels));
        }
        self.evict();
        let described = frame.described(size);
        if self.whole || self.composed != Some(described) {
            // other layers, opacities or colours: all of it again
            self.compose(device, queue, &mut encoder, frame, None);
            self.composed = Some(described);
        } else if sent.is_some() {
            // the same layers with some tiles painted: only round those (a moved view alone: nothing)
            self.compose(device, queue, &mut encoder, frame, sent);
        }
        self.work.passes += 1;
        self.work.shown += u64::from(target_size.0) * u64::from(target_size.1);
        self.display(device, queue, &mut encoder, target, target_size, view, surround);
        encoder.finish()
    }

    /// Brings the texture of picture `id` up to date with `pixels`; the part of the canvas the tiles
    /// sent lie in (all of it for a texture made anew), none when nothing was sent.
    fn sync_layer(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: u64, pixels: &Raster) -> Option<Part> {
        let size = (pixels.width(), pixels.height());
        let (cols, rows) = pixels.grid();
        let renders = self.renders;
        let mut sent = None;
        let tex = match self.layers.get_mut(&id) {
            Some(t) if t.size == size => t,
            _ => {
                // what its last texture showed anywhere is gone
                sent = Some([0, 0, size.0, size.1]);
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("layer"),
                    size: extent(size.0, size.1),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: CANVAS_FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                let versions = vec![0; (cols * rows) as usize];
                self.layers.entry(id).insert_entry(LayerTex { texture, view, size, versions, used: renders }).into_mut()
            }
        };
        tex.used = renders;
        for ty in 0..rows {
            for tx in 0..cols {
                let Some(kept) = tex.versions.get_mut((ty * cols + tx) as usize) else { continue };
                let version = pixels.tile_version(tx, ty);
                if *kept == version {
                    continue;
                }
                *kept = version;
                let data = pixels.tile(tx, ty).map_or(&ZEROS[..], |t| &t.px[..]);
                let (x, y) = (tx * TILE, ty * TILE);
                let (w, h) = (TILE.min(size.0 - x), TILE.min(size.1 - y));
                sent = joined(sent, Some([x, y, x + w, y + h]));
                self.work.tiles_sent += 1;
                self.work.bytes_sent += u64::from(w) * u64::from(h) * 4;
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &tex.texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x, y, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    data,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(TILE * 4),
                        rows_per_image: Some(TILE),
                    },
                    extent(w, h),
                );
            }
        }
        sent
    }

    /// Lets go of the least recently drawn layer textures past the budget (never this render's).
    fn evict(&mut self) {
        let bytes = |t: &LayerTex| u64::from(t.size.0) * u64::from(t.size.1) * 4;
        let mut total: u64 = self.layers.values().map(bytes).sum();
        while total > LAYER_BUDGET {
            let oldest = self.layers.iter().filter(|(_, t)| t.used < self.renders).min_by_key(|(_, t)| t.used);
            let Some((&id, t)) = oldest else { break };
            total -= bytes(t);
            self.layers.remove(&id);
        }
    }

    /// Lays the frame's layers into the canvas texture and makes its smaller copies: all of it, or
    /// only `part` (the rest staying as it was laid before).
    fn compose(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame<'_>,
        part: Option<Part>,
    ) {
        let count = frame.layers.len() as u64;
        // (one more than the layers: the paper's colour, for a part put back to it)
        if count + 1 > self.params_capacity {
            self.params_capacity = (count + 1).next_power_of_two();
            self.layer_params = params_buffer(device, self.params_capacity);
        }
        let Some(canvas) = self.canvas.as_ref() else { return };
        let mut params = vec![0u8; (PARAMS_STRIDE * (count + 1)) as usize];
        let paper = LayerParams { tint: frame.paper.map_or([0.0; 4], |[r, g, b]| [r, g, b, 1.0]), opacity: [0.0; 4] };
        let at = (count * PARAMS_STRIDE) as usize;
        if let Some(slot) = params.get_mut(at..at + size_of::<LayerParams>()) {
            slot.copy_from_slice(bytemuck::bytes_of(&paper));
        }
        for (i, layer) in frame.layers.iter().enumerate() {
            let p = LayerParams {
                tint: layer.tint.map_or([0.0; 4], |[r, g, b]| [r, g, b, 1.0]),
                opacity: [if layer.opacity.is_finite() { layer.opacity.clamp(0.0, 1.0) } else { 0.0 }, 0.0, 0.0, 0.0],
            };
            let at = i * PARAMS_STRIDE as usize;
            if let Some(slot) = params.get_mut(at..at + size_of::<LayerParams>()) {
                slot.copy_from_slice(bytemuck::bytes_of(&p));
            }
        }
        queue.write_buffer(&self.layer_params, 0, &params);
        let groups: Vec<Option<wgpu::BindGroup>> = frame
            .layers
            .iter()
            .map(|layer| {
                let tex = self.layers.get(&layer.id)?;
                Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("layer"),
                    layout: &self.layer_bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&tex.view) },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &self.layer_params,
                                offset: 0,
                                size: NonZeroU64::new(size_of::<LayerParams>() as u64),
                            }),
                        },
                    ],
                }))
            })
            .collect();
        let clear = match frame.paper {
            Some([r, g, b]) => wgpu::Color { r: f64::from(r), g: f64::from(g), b: f64::from(b), a: 1.0 },
            None => wgpu::Color::TRANSPARENT,
        };
        // a part needs some layer's texture bound to put the paper back through; without one: all of it
        let part = part.filter(|p| p[0] < p[2] && p[1] < p[3] && groups.iter().any(Option::is_some));
        let drawn = groups.iter().flatten().count() as u64;
        let pixels = |level: u32| {
            let [x0, y0, x1, y1] = part_at(part.unwrap_or([0, 0, canvas.size.0, canvas.size.1]), level, canvas.size);
            u64::from(x1 - x0) * u64::from(y1 - y0)
        };
        if let Some(level0) = canvas.levels.first() {
            let load = if part.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(clear) };
            let mut pass = begin(encoder, "compose", level0, load);
            if let (Some([x0, y0, x1, y1]), Some(any)) = (part, groups.iter().flatten().next()) {
                pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
                pass.set_pipeline(&self.clear_pipeline);
                pass.set_bind_group(0, any, &[(count * PARAMS_STRIDE) as u32]);
                pass.draw(0..3, 0..1);
                self.work.composed += pixels(0);
            }
            pass.set_pipeline(&self.layer_pipeline);
            for (i, group) in groups.iter().enumerate() {
                let Some(group) = group else { continue };
                pass.set_bind_group(0, group, &[(i as u64 * PARAMS_STRIDE) as u32]);
                pass.draw(0..3, 0..1);
            }
            self.work.passes += 1;
            self.work.composed += drawn * pixels(0);
        }
        // the smaller copies, each from the one before
        for (level, pair) in canvas.levels.windows(2).enumerate() {
            let level = level as u32 + 1;
            let [from, to] = pair else { continue };
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("down"),
                layout: &self.down_bgl,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(from) }],
            });
            let load = if part.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) };
            let mut pass = begin(encoder, "down", to, load);
            if let Some(p) = part {
                let [x0, y0, x1, y1] = part_at(p, level, canvas.size);
                pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            }
            self.work.passes += 1;
            self.work.composed += pixels(level);
            pass.set_pipeline(&self.down_pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn display(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        target_size: (u32, u32),
        view: ViewMap,
        surround: [f32; 4],
    ) {
        let [r, g, b, a] = surround.map(f64::from);
        let mut pass = begin(encoder, "display", target, wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }));
        let Some(canvas) = self.canvas.as_ref() else { return };
        if !view.iter().all(|v| v.is_finite()) {
            return;
        }
        let [va, vb, vc, vd, ve, vf] = view;
        let [light, other] = self.checker;
        let p = DisplayParams {
            m: [va, vb, vc, vd],
            t: [ve, vf, canvas.size.0 as f32, canvas.size.1 as f32],
            // the checker's colours as whole numbers (24 bits: exact in a float)
            screen: [target_size.0.max(1) as f32, target_size.1.max(1) as f32, light as f32, other as f32],
        };
        queue.write_buffer(&self.display_params, 0, bytemuck::bytes_of(&p));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("display"),
            layout: &self.display_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&canvas.all) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: self.display_params.as_entire_binding() },
            ],
        });
        pass.set_pipeline(&self.display_pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..4, 0..1);
    }

    /// The composite's pixels (premultiplied, row by row), as the last render made it.
    pub fn read_canvas(&self, gpu: &Gpu) -> Result<Vec<u8>, String> {
        let canvas = self.canvas.as_ref().ok_or("nothing rendered yet")?;
        read_texture(gpu, &canvas.texture, canvas.size.0, canvas.size.1)
    }
}

fn params_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("layer params"),
        size: PARAMS_STRIDE * capacity.max(1),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn canvas_texture(device: &wgpu::Device, size: (u32, u32)) -> CanvasTex {
    let mips = size.0.max(size.1).max(1).ilog2() + 1;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("canvas"),
        size: extent(size.0, size.1),
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: CANVAS_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let levels = (0..mips)
        .map(|level| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("canvas level"),
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        })
        .collect();
    let all = texture.create_view(&wgpu::TextureViewDescriptor::default());
    CanvasTex { texture, size, levels, all }
}

fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 }
}

/// Reads a texture's first level back: 4 bytes a pixel, rows top to bottom without padding.
pub fn read_texture(gpu: &Gpu, texture: &wgpu::Texture, width: u32, height: u32) -> Result<Vec<u8>, String> {
    let row = width as usize * 4;
    let padded = row.div_ceil(256) * 256;
    let size = (padded * height as usize) as u64;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("readback") });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded as u32),
                rows_per_image: Some(height),
            },
        },
        extent(width, height),
    );
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    let view = buffer.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(row * height as usize);
    for chunk in view.chunks(padded.max(1)) {
        out.extend_from_slice(chunk.get(..row).unwrap_or(chunk));
    }
    drop(view);
    buffer.unmap();
    Ok(out)
}
