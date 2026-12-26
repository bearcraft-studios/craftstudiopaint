//! Craft Studio Paint's GPU renderer (wgpu): compositing the layers and presenting the canvas to a
//! window surface, for what `craftstudiopaint-engine` describes.
//!
//! The core describes the canvas as its layers back to front (each a picture with an opacity and
//! perhaps a layer colour, which replaces its colour and keeps its coverage). The renderer keeps a
//! texture per picture, sending only the tiles whose version changed; composites them over the
//! paper into a canvas texture (with smaller copies for zooming out) only when what the frame describes
//! changes (all of it again) or a tile was sent (only round the tiles sent); and every time draws that
//! canvas into the target through the view. A frame that only moves the view draws the canvas once.
//!
//! A canvas the device's textures or its memory can't hold at its size is kept at a half, a quarter
//! and so on of it (each kept pixel the average of those it stands for): it shows less sharp close
//! up, and the picture itself, which the core holds, loses nothing.

use std::borrow::Cow;
use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

use craftstudiopaint_engine::raster::{Raster, Reading, TILE, TILE_BYTES};

pub use wgpu;

mod software;
mod trust;

pub use software::{NotMade, Software, is_software};

/// The format of the layers' and the canvas's textures: premultiplied bytes, blended as they are.
pub const CANVAS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The most bytes of layer textures kept on the GPU at once (the least recently drawn go first).
pub const LAYER_BUDGET: u64 = 256 << 20;

/// The most bytes of tiles sent before the device is waited for: each is copied on its way.
const SENT_AT_ONCE: usize = 64 << 20;

/// A device to draw with.
#[derive(Clone, Debug)]
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    lost: Arc<AtomicBool>,
}

impl Gpu {
    /// A device with no window (tests, exports). `WGPU_BACKEND` (e.g. `gl`) names its backends by
    /// hand, so the GPU tests can run on each backend a device has.
    pub fn headless() -> Result<Gpu, String> {
        Ok(Gpu::create(Gpu::windowless(), None, None, Software::Taken)?)
    }

    /// [`Gpu::headless`] held to `limits` (or this device's own where those are less): as a lesser
    /// device would be, for the tests.
    pub fn headless_within(limits: wgpu::Limits) -> Result<Gpu, String> {
        Ok(Gpu::create(Gpu::windowless(), None, Some(limits), Software::Taken)?)
    }

    /// What a device with no window is made from. OpenGL on a PC only by hand: a machine with no
    /// other backend goes without.
    fn windowless() -> wgpu::Instance {
        let mut about = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        if cfg!(not(target_os = "android")) && wgpu::Backends::from_env().is_none() {
            about.backends.remove(wgpu::Backends::GL);
        }
        wgpu::Instance::new(about)
    }

    /// Whether the device is lost (its driver reset it, or ran out of memory): nothing it held is
    /// there any more and nothing it is asked for is done, so what draws makes another.
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }

    /// A device that can draw into `surface`, made from `instance`.
    pub fn for_surface(instance: wgpu::Instance, surface: &wgpu::Surface<'_>) -> Result<Gpu, String> {
        Ok(Gpu::create(instance, Some(surface), None, Software::Taken)?)
    }

    /// [`Gpu::for_surface`], with a software GPU taken or refused before a device is made on it.
    pub fn for_surface_with(
        instance: wgpu::Instance,
        surface: &wgpu::Surface<'_>,
        software: Software,
    ) -> Result<Gpu, NotMade> {
        Gpu::create(instance, Some(surface), None, software)
    }

    /// Whether it draws through OpenGL.
    pub fn on_gl(&self) -> bool {
        self.adapter.get_info().backend == wgpu::Backend::Gl
    }

    fn create(
        instance: wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        within: Option<wgpu::Limits>,
        software: Software,
    ) -> Result<Gpu, NotMade> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: surface,
            apply_limit_buckets: false,
        }))
        .map_err(|e| format!("no GPU: {e}"))?;
        let info = adapter.get_info();
        log::info!("GPU: {} ({:?}), driver {} {}", info.name, info.backend, info.driver, info.driver_info);
        software.allows(&info)?;
        if cfg!(target_os = "android")
            && let Some(why) = trust::known_bad(&info)
        {
            return Err(NotMade::Failed(format!("{}: {why}", info.name)));
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("craftstudiopaint"),
            // the adapter's own, so that large canvases show whole where the GPU allows them
            required_limits: within.map_or_else(|| adapter.limits(), |l| l.or_worse_values_from(&adapter.limits())),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|e| format!("the GPU's device: {e}"))?;
        // a validation error must never take the app down: log it instead
        device.on_uncaptured_error(std::sync::Arc::new(|e| log::error!("GPU error: {e}")));
        let lost = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&lost);
        device.set_device_lost_callback(move |reason, message| {
            flag.store(true, Ordering::Release);
            log::error!("GPU lost ({reason:?}): {message}");
        });
        Ok(Gpu { instance, adapter, device, queue, lost })
    }
}

/// The devices lost while drawing into one window: how soon the next is made, and what it may hold.
/// Most losses are one-offs; one soon after another means the GPU can't do what it is asked, so the
/// canvas takes less of its memory from then on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Losses {
    /// Those lost each within a minute of the one before.
    row: u32,
    last: Option<f64>,
}

impl Losses {
    /// A device was lost (or couldn't be made) at `now`, seconds on any one clock: the seconds to
    /// wait before making the next.
    pub fn lost(&mut self, now: f64) -> f64 {
        self.row = if self.last.is_some_and(|t| now - t < 60.0) { self.row.saturating_add(1) } else { 1 };
        self.last = Some(now);
        if self.row < 2 { 0.0 } else { 0.25 * f64::from(1u32 << (self.row - 2).min(4)) }
    }

    /// How many were lost in a row.
    pub fn in_a_row(&self) -> u32 {
        self.row
    }

    /// What the canvas may take of the next device's memory, of `most` bytes.
    pub fn budget(&self, most: u64) -> u64 {
        match self.row {
            0 | 1 => most,
            n => most.min(1 << 30) >> (2 * (n - 1).min(4)),
        }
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
    /// Tiles sent to the pictures' textures for having changed, the bytes sent (those of tiles sent
    /// along with them too) and in how many uploads.
    pub tiles_sent: u32,
    pub bytes_sent: u64,
    pub uploads: u32,
    /// Pixels drawn into the canvas texture and its smaller copies: every layer's and every copy's.
    pub composed: u64,
    /// Passes begun (compositing, each smaller copy, showing).
    pub passes: u32,
    /// The targets' pixels the canvas was shown in.
    pub shown: u64,
}

/// Part of the canvas, in the pixels of its texture: left, top, right, bottom (the last two past its end).
type Part = [u32; 4];

/// The device made no texture it was asked for: it has no memory left for it, or makes none so large.
struct Refused;

fn joined(a: Option<Part>, b: Option<Part>) -> Option<Part> {
    match (a, b) {
        (Some(a), Some(b)) => Some([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]),
        (a, b) => a.or(b),
    }
}

/// The most tiles sent in one upload (4 MB).
const UPLOAD_MOST: u32 = 256;

/// The uploads that send the changed `tiles` (row by row), each a block of tiles (left, top, right,
/// bottom): one round them all when at most half as many again go along (each upload has a buffer of
/// its own made for it, which costs more than a few tiles' bytes), else the runs in their rows, those
/// alike in rows under each other together.
fn uploads(tiles: &[(u32, u32)]) -> Vec<Part> {
    let all = tiles.iter().fold(None, |a, &(x, y)| joined(a, Some([x, y, x + 1, y + 1])));
    let Some(all) = all else { return Vec::new() };
    let area = |p: Part| (p[2] - p[0]).saturating_mul(p[3] - p[1]);
    if area(all) <= UPLOAD_MOST && u64::from(area(all)) * 2 <= tiles.len() as u64 * 3 {
        return vec![all];
    }
    let mut runs: Vec<Part> = Vec::new();
    for &(x, y) in tiles {
        match runs.last_mut() {
            Some(r) if r[1] == y && r[2] == x && x - r[0] < UPLOAD_MOST => r[2] = x + 1,
            _ => runs.push([x, y, x + 1, y + 1]),
        }
    }
    let mut out: Vec<Part> = Vec::new();
    // (from `open` on: the blocks that may still grow, those reaching the row above)
    let mut open = 0;
    for run in runs {
        while out.get(open).is_some_and(|b| b[3] < run[1]) {
            open += 1;
        }
        let over = out.iter_mut().skip(open).find(|b| {
            b[3] == run[1] && b[0] == run[0] && b[2] == run[2] && area([b[0], b[1], b[2], run[3]]) <= UPLOAD_MOST
        });
        match over {
            Some(b) => b[3] = run[3],
            None => out.push(run),
        }
    }
    out
}

/// How a block of tiles `across` pixels wide lies in its upload. Its height isn't said: a block at the
/// picture's bottom edge sends fewer rows than its tiles have, and OpenGL ES drivers told of the rows
/// left out can wait for them for good (the Android emulator's, the canvas black).
fn upload_layout(across: u32) -> wgpu::TexelCopyBufferLayout {
    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(across * 4), rows_per_image: None }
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
    /// x, y: the part of the canvas's texture the canvas fills.
    fit: [f32; 4],
}

/// Each layer's parameters sit this far apart in their buffer (the dynamic offset's alignment).
const PARAMS_STRIDE: u64 = 256;

struct LayerTex {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: (u32, u32),
    /// Each tile's version as sent (0: clear), and the picture's stamp then (0: never).
    versions: Vec<u64>,
    stamp: u64,
    /// The render that last drew it.
    used: u64,
}

struct CanvasTex {
    texture: wgpu::Texture,
    /// The canvas's pixels, the texture's, and how many of the first one of the second stands for
    /// each way.
    pixels: (u32, u32),
    size: (u32, u32),
    shrink: u32,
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
    /// The same for a canvas kept smaller than it is: smooth when large too.
    smooth: wgpu::Sampler,
    /// The most bytes the canvas's textures may take.
    budget: u64,
    /// The longest side of a texture the device makes.
    side_most: u32,
    /// The canvas the device had no memory for, and the least it is shrunk by for that.
    refused: Option<((u32, u32), u32)>,
    canvas: Option<CanvasTex>,
    composed: Option<u64>,
    layers: HashMap<u64, LayerTex>,
    renders: u64,
    work: Work,
    /// Where the tiles of an upload are put together, kept between frames while small.
    block: Vec<u8>,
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

/// A tile's line of pixels, bytes.
const TILE_LINE: usize = TILE as usize * 4;

/// The largest block kept between frames, bytes.
const BLOCK_KEPT: usize = 1 << 20;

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
        let sampler = |mag_filter| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("canvas"),
                mag_filter,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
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
            sampler: sampler(wgpu::FilterMode::Nearest),
            smooth: sampler(wgpu::FilterMode::Linear),
            budget: u64::MAX,
            side_most: device.limits().max_texture_dimension_2d,
            refused: None,
            canvas: None,
            composed: None,
            layers: HashMap::new(),
            renders: 0,
            block: Vec::new(),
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

    /// The canvas's textures may take `bytes` of the device's memory: a canvas that would take more is
    /// kept smaller.
    pub fn set_budget(&mut self, bytes: u64) {
        self.budget = bytes;
    }

    /// How many of the canvas's pixels one kept stands for, each way (1: the canvas is kept whole; 0:
    /// not at all).
    pub fn shrink(&self) -> u32 {
        self.canvas.as_ref().map_or(0, |c| c.shrink)
    }

    /// What a canvas of `pixels` is shrunk by: 1, 2, 4 and so on up to a tile's side.
    fn shrink_for(&self, pixels: (u32, u32)) -> u32 {
        let mut shrink = self.refused.filter(|r| r.0 == pixels).map_or(1, |r| r.1);
        let fits = |shrink: u32| {
            let (w, h) = shrunk_size(pixels, shrink);
            // the picture's texture, and the canvas's with its smaller copies: 4 + 4 + 4/3 bytes a pixel
            w.max(h) <= self.side_most && u64::from(w) * u64::from(h) * 28 / 3 <= self.budget
        };
        while shrink < TILE && !fits(shrink) {
            shrink *= 2;
        }
        shrink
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

    /// Lays the whole canvas again on every frame and sends each tile by itself, as the renderer did
    /// before it followed the parts painted: what the tests and the log's numbers are compared with.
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
        let pixels = (frame.canvas.0.max(1), frame.canvas.1.max(1));
        self.work = Work::default();
        let sent = loop {
            let shrink = self.shrink_for(pixels);
            if let Ok(sent) = self.fit(device, queue, frame, pixels, shrink) {
                break sent;
            }
            // the device has no memory for it: what was made of it goes, and it is kept smaller
            self.canvas = None;
            self.composed = None;
            self.layers.clear();
            if shrink >= TILE {
                log::error!("the GPU holds no canvas of {} x {} pixels at any size", pixels.0, pixels.1);
                break None;
            }
            log::warn!("the GPU has no memory for a canvas of {} x {} pixels at 1/{shrink}", pixels.0, pixels.1);
            self.refused = Some((pixels, shrink * 2));
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
        };
        self.evict();
        let described = frame.described(pixels);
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

    /// The textures of the frame's canvas and layers made, shrunk by `shrink`, and brought up to date:
    /// the part of the canvas's texture the tiles sent lie in, if any were.
    fn fit(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &Frame<'_>,
        pixels: (u32, u32),
        shrink: u32,
    ) -> Result<Option<Part>, Refused> {
        if self.canvas.as_ref().is_none_or(|c| (c.pixels, c.shrink) != (pixels, shrink)) {
            if self.canvas.as_ref().is_some_and(|c| c.shrink != shrink) {
                self.layers.clear();
            }
            // the one before goes first: the two may not fit side by side
            self.canvas = None;
            self.composed = None;
            self.canvas = Some(canvas_texture(device, pixels, shrink).ok_or(Refused)?);
            if shrink > 1 {
                log::info!("the canvas of {} x {} pixels is kept at 1/{shrink} on the GPU", pixels.0, pixels.1);
            }
        }
        let mut sent = None;
        for layer in &frame.layers {
            sent = joined(sent, self.sync_layer(device, queue, layer.id, layer.pixels, shrink)?);
        }
        Ok(sent)
    }

    /// Brings the texture of picture `id` up to date with `pixels`, shrunk by `shrink`; the part of the
    /// canvas's texture the tiles sent lie in (all of it for a texture made anew), none when nothing
    /// was sent.
    fn sync_layer(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        pixels: &Raster,
        shrink: u32,
    ) -> Result<Option<Part>, Refused> {
        let size = (pixels.width(), pixels.height());
        let (cols, rows) = pixels.grid();
        let renders = self.renders;
        let mut sent = None;
        let tex = match self.layers.get_mut(&id) {
            Some(t) if t.size == size => t,
            _ => {
                let (w, h) = shrunk_size(size, shrink);
                // what its last texture showed anywhere is gone
                sent = Some([0, 0, w, h]);
                self.layers.remove(&id);
                let texture = make_texture(
                    device,
                    &wgpu::TextureDescriptor {
                        label: Some("layer"),
                        size: extent(w, h),
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: CANVAS_FORMAT,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    },
                )
                .ok_or(Refused)?;
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                let versions = vec![0; (cols * rows) as usize];
                self.layers
                    .entry(id)
                    .insert_entry(LayerTex { texture, view, size, versions, stamp: 0, used: renders })
                    .into_mut()
            }
        };
        tex.used = renders;
        // the tiles changed since the last time, or all of them where the picture can't tell
        let mut changed: Vec<(u32, u32)> = match pixels.changed_since(tex.stamp) {
            Some(tiles) => tiles.collect(),
            None => (0..rows).flat_map(|ty| (0..cols).map(move |tx| (tx, ty))).collect(),
        };
        tex.stamp = pixels.stamp();
        changed.sort_unstable_by_key(|&(tx, ty)| (ty, tx));
        changed.dedup();
        changed.retain(|&(tx, ty)| {
            let version = pixels.tile_version(tx, ty);
            tex.versions.get_mut((ty * cols + tx) as usize).is_some_and(|v| std::mem::replace(v, version) != version)
        });
        self.work.tiles_sent += changed.len() as u32;
        let blocks =
            if self.whole { changed.iter().map(|&(x, y)| [x, y, x + 1, y + 1]).collect() } else { uploads(&changed) };
        // (a shrunk picture's tiles are as much smaller)
        let line_bytes = TILE_LINE / shrink as usize;
        let mut waiting = 0;
        for [x0, y0, x1, y1] in blocks {
            let (x, y) = (x0 * TILE, y0 * TILE);
            let (across, down) = ((x1 - x0) * TILE, (y1 - y0) * TILE);
            let (w, h) = (across.min(size.0 - x), down.min(size.1 - y));
            let (left, top) = (x / shrink, y / shrink);
            let (w, h) = (w.div_ceil(shrink), h.div_ceil(shrink));
            let px = |tx: u32, ty: u32| {
                let read = pixels.tile(tx, ty).map(|t| t.px.read());
                if shrink > 1 {
                    let own = (TILE.min(size.0 - tx * TILE), TILE.min(size.1 - ty * TILE));
                    return Cow::Owned(shrunk_tile(read.as_deref().unwrap_or(&ZEROS[..]), own, shrink));
                }
                match read {
                    None => Cow::Borrowed(&ZEROS[..]),
                    Some(Reading::Open(px)) => Cow::Borrowed(px),
                    Some(Reading::Unpacked(px)) => Cow::Owned(px.into_vec()),
                }
            };
            let one;
            let data = if (x1 - x0, y1 - y0) == (1, 1) {
                one = px(x0, y0);
                &one[..]
            } else {
                self.block.clear();
                for ty in y0..y1 {
                    let row: Vec<Cow<'_, [u8]>> = (x0..x1).map(|tx| px(tx, ty)).collect();
                    for line in 0..(TILE / shrink) as usize {
                        let at = line * line_bytes;
                        for tile in &row {
                            self.block.extend_from_slice(tile.get(at..at + line_bytes).unwrap_or(&[]));
                        }
                    }
                }
                &self.block[..]
            };
            sent = joined(sent, Some([left, top, left + w, top + h]));
            self.work.uploads += 1;
            self.work.bytes_sent += u64::from(w) * u64::from(h) * 4;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: left, y: top, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                upload_layout(across / shrink),
                extent(w, h),
            );
            // a whole large picture goes in parts, or its copies on the way take as much again
            waiting += data.len();
            if waiting >= SENT_AT_ONCE {
                waiting = 0;
                queue.submit([]);
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
            }
        }
        // (a whole picture's blocks aren't kept)
        if self.block.capacity() > BLOCK_KEPT {
            self.block = Vec::new();
        }
        Ok(sent)
    }

    /// Lets go of the least recently drawn layer textures past the budget (never this render's).
    fn evict(&mut self) {
        let bytes = |t: &LayerTex| u64::from(t.texture.width()) * u64::from(t.texture.height()) * 4;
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
            t: [ve, vf, canvas.pixels.0 as f32, canvas.pixels.1 as f32],
            // the checker's colours as whole numbers (24 bits: exact in a float)
            screen: [target_size.0.max(1) as f32, target_size.1.max(1) as f32, light as f32, other as f32],
            // (a shrunk canvas's last row and column may stand for less than the others)
            fit: [
                canvas.pixels.0 as f32 / (canvas.size.0 * canvas.shrink) as f32,
                canvas.pixels.1 as f32 / (canvas.size.1 * canvas.shrink) as f32,
                0.0,
                0.0,
            ],
        };
        let sampler = if canvas.shrink > 1 { &self.smooth } else { &self.sampler };
        queue.write_buffer(&self.display_params, 0, bytemuck::bytes_of(&p));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("display"),
            layout: &self.display_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&canvas.all) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: self.display_params.as_entire_binding() },
            ],
        });
        pass.set_pipeline(&self.display_pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..4, 0..1);
    }

    /// The composite's pixels (premultiplied, row by row), as the last render made it (a shrunk
    /// canvas's as it is kept).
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

/// The size `pixels` is kept at, shrunk by `shrink`.
fn shrunk_size(pixels: (u32, u32), shrink: u32) -> (u32, u32) {
    (pixels.0.div_ceil(shrink), pixels.1.div_ceil(shrink))
}

/// A tile's pixels, `within` of them the picture's, shrunk by `shrink`: each the average of those it
/// stands for that are the picture's.
fn shrunk_tile(px: &[u8], within: (u32, u32), shrink: u32) -> Vec<u8> {
    let side = TILE / shrink;
    let mut out = vec![0; (side * side * 4) as usize];
    for (i, to) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x0, y0) = (i as u32 % side * shrink, i as u32 / side * shrink);
        let (x1, y1) = ((x0 + shrink).min(within.0), (y0 + shrink).min(within.1));
        let mut sum = [0u32; 4];
        let mut n = 0;
        for y in y0..y1 {
            for x in x0..x1 {
                let Some(p) = px.as_chunks::<4>().0.get((y * TILE + x) as usize) else { continue };
                n += 1;
                for (s, v) in sum.iter_mut().zip(p) {
                    *s += u32::from(*v);
                }
            }
        }
        if n > 0 {
            *to = sum.map(|s| ((s + n / 2) / n) as u8);
        }
    }
    out
}

/// A texture, or none when the device refuses it (no memory left for it, or a size it can't make).
fn make_texture(device: &wgpu::Device, about: &wgpu::TextureDescriptor<'_>) -> Option<wgpu::Texture> {
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let valid = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let texture = device.create_texture(about);
    let invalid = pollster::block_on(valid.pop());
    let refused = pollster::block_on(memory.pop()).or(invalid);
    if let Some(e) = refused {
        log::warn!("the GPU refused a texture: {e}");
        return None;
    }
    Some(texture)
}

fn canvas_texture(device: &wgpu::Device, pixels: (u32, u32), shrink: u32) -> Option<CanvasTex> {
    let size = shrunk_size(pixels, shrink);
    let mips = size.0.max(size.1).max(1).ilog2() + 1;
    let texture = make_texture(
        device,
        &wgpu::TextureDescriptor {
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
        },
    )?;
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
    Some(CanvasTex { texture, pixels, size, shrink, levels, all })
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_shrinks_to_the_average_of_the_pictures_own_pixels() {
        let mut px = vec![0u8; TILE_BYTES];
        for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            // white in the first column, black in the others; what is past the picture red
            let x = i as u32 % TILE;
            *p = if x == 0 {
                [255; 4]
            } else if x < 3 {
                [0, 0, 0, 255]
            } else {
                [255, 0, 0, 255]
            };
        }
        let small = shrunk_tile(&px, (3, TILE), 2);
        assert_eq!(small.len(), 32 * 32 * 4);
        assert_eq!(small[..12], [128, 128, 128, 255, 0, 0, 0, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn devices_lost_in_a_row_are_waited_for_and_hold_less() {
        let mut l = Losses::default();
        assert_eq!((l.lost(10.0), l.budget(u64::MAX)), (0.0, u64::MAX), "one lost: at once, and as before");
        assert_eq!((l.lost(20.0), l.budget(u64::MAX)), (0.25, 256 << 20));
        assert_eq!((l.lost(30.0), l.budget(400 << 20)), (0.5, 25 << 20));
        for t in 4..99 {
            assert!(l.lost(f64::from(t) * 10.0) <= 4.0 && l.budget(u64::MAX) >= 4 << 20);
        }
        assert_eq!((l.lost(9000.0), l.budget(7)), (0.0, 7), "long after: a one-off again");
    }

    /// The device refusing a canvas (here for its size, as it would for want of memory) isn't an
    /// error nobody takes: the canvas is kept smaller.
    #[test]
    fn a_canvas_the_device_refuses_is_kept_smaller() {
        let limits = wgpu::Limits { max_texture_dimension_2d: 2048, ..Default::default() };
        let Ok(gpu) = Gpu::headless_within(limits) else { return };
        let stray = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&stray);
        gpu.device.on_uncaptured_error(Arc::new(move |_| seen.store(true, Ordering::Release)));
        let mut r = Renderer::new(&gpu.device, CANVAS_FORMAT);
        // as though the device had said it could make any
        r.side_most = u32::MAX;
        let mut picture = Raster::new(5000, 100);
        picture.set_pixel(4999, 99, [0, 0, 0, 255]);
        let frame = Frame {
            canvas: (5000, 100),
            paper: Some([1.0; 3]),
            layers: vec![FrameLayer { id: 1, pixels: &picture, opacity: 1.0, tint: None }],
        };
        let target = make_texture(
            &gpu.device,
            &wgpu::TextureDescriptor {
                label: None,
                size: extent(64, 64),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: CANVAS_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            },
        )
        .unwrap();
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        for _ in 0..2 {
            let map = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
            let commands = r.render(&gpu.device, &gpu.queue, &frame, &view, (64, 64), map, [0.0; 4]);
            gpu.queue.submit([commands]);
            assert_eq!(r.shrink(), 4);
        }
        let px = r.read_canvas(&gpu).unwrap();
        assert_eq!(px.len(), 1250 * 25 * 4);
        assert_eq!(px[px.len() - 4..], [239, 239, 239, 255], "a sixteenth of the last pixel's black");
        assert!(!stray.load(Ordering::Acquire));
    }

    /// The canvas stayed black in the Android emulator on OpenGL ES: its bottom tiles, cut off by the
    /// picture's edge, were sent with the height of whole ones, and the driver waited for good for the
    /// rows never sent.
    #[test]
    fn an_upload_names_no_rows_it_does_not_send() {
        let layout = upload_layout(1600);
        assert_eq!((layout.offset, layout.bytes_per_row), (0, Some(6400)));
        assert_eq!(layout.rows_per_image, None, "a cut-off block sends fewer rows than its tiles have");
    }

    #[test]
    fn uploads_send_every_changed_tile_once_in_bounded_blocks() {
        let mut seed = 9u64;
        for case in 0..300u32 {
            // tiles strewn over a grid, from few to all of it
            let (cols, rows) = (1 + case % 40, 1 + case % 23);
            let mut tiles = Vec::new();
            for y in 0..rows {
                for x in 0..cols {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    if seed % 10 < u64::from(case % 11) {
                        tiles.push((x, y));
                    }
                }
            }
            let blocks = uploads(&tiles);
            let mut sent: Vec<(u32, u32)> = Vec::new();
            for b in &blocks {
                assert!((b[2] - b[0]) * (b[3] - b[1]) <= UPLOAD_MOST, "{b:?}");
                sent.extend((b[1]..b[3]).flat_map(|y| (b[0]..b[2]).map(move |x| (x, y))));
            }
            let count = sent.len();
            sent.sort_unstable_by_key(|&(x, y)| (y, x));
            sent.dedup();
            assert_eq!(sent.len(), count, "a tile sent twice");
            assert!(tiles.iter().all(|t| sent.contains(t)), "a tile left out");
            assert!(count * 2 <= tiles.len() * 3, "{count} sent for {}", tiles.len());
            assert!(blocks.len() <= tiles.len());
        }
        // a pen's box of tiles with a corner missing: one; a large picture whole: a few
        let pen: Vec<_> = (0..6).flat_map(|y| (0..6).map(move |x| (x + 3, y + 2))).filter(|t| *t != (3, 2)).collect();
        assert_eq!(uploads(&pen), [[3, 2, 9, 8]]);
        let whole: Vec<_> = (0..110).flat_map(|y| (0..78).map(move |x| (x, y))).collect();
        assert_eq!(uploads(&whole).len(), 110usize.div_ceil(3));
        assert!(uploads(&[]).is_empty());
    }
}
