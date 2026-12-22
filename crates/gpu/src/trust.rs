//! Whether a device can be trusted with the canvas: the drivers known to fail on it, and a check
//! that what is drawn really shows.
//!
//! A phone's driver can make its device, take the window and draw frame after frame with no error
//! while nothing of the canvas reaches the screen. So a stand-in canvas goes through the passes every
//! frame takes (a layer's tile sent, the layers laid, the canvas shown over the surround) into a
//! small picture, and its middle is read back.

use craftstudiopaint_engine::raster::Raster;

use crate::{Frame, FrameLayer, Gpu, Renderer, extent, read_texture, wgpu};

/// The stand-in picture's side, pixels; the canvas in it fills the middle half each way.
const SIDE: u32 = 32;

/// Why the GPU `about` isn't drawn on through this backend on Android, for a driver known to fail:
/// seen on users' devices by the makers' other apps.
pub(crate) fn known_bad(about: &wgpu::AdapterInfo) -> Option<&'static str> {
    if about.backend != wgpu::Backend::Vulkan {
        return None;
    }
    let name = about.name.to_ascii_lowercase();
    if name.contains("powervr") && (name.contains("rogue") || name.contains("bxm")) {
        return Some("its Vulkan driver takes the app down soon after the canvas opens");
    }
    // (another release of the same driver draws well)
    let release =
        |text: &str| text.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| word.eq_ignore_ascii_case("r38p1"));
    if name.trim_start().starts_with("mali") && (release(&about.driver) || release(&about.driver_info)) {
        return Some("its Vulkan driver (r38p1) loses the device as the canvas opens");
    }
    None
}

/// Whether a pixel of the stand-in's middle is its layer's green, in any order of the channels (green
/// is in the middle of each) and however the picture encodes them; not its red paper, nor the
/// black surround or a picture never drawn into.
fn shows(pixel: [u8; 4]) -> bool {
    let [a, green, b, _] = pixel;
    green > 128 && a < 64 && b < 64
}

impl Renderer {
    /// Whether a canvas drawn by this renderer shows on its device (see the module's note), or why
    /// that can't be told. For a renderer that has drawn nothing yet: what it keeps is let go of.
    pub fn shows_a_canvas(&mut self, gpu: &Gpu) -> Result<bool, String> {
        if self.format.block_copy_size(None) != Some(4) || self.format.components() != 4 {
            return Err(format!("a picture in {:?} isn't read", self.format));
        }
        let picture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("stand-in"),
            size: extent(SIDE, SIDE),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let side = SIDE / 2;
        let mut layer = Raster::new(side, side);
        for (x, y) in (0..side).flat_map(|y| (0..side).map(move |x| (x, y))) {
            layer.set_pixel(x, y, [0, 200, 0, 255]);
        }
        let frame = Frame {
            canvas: (side, side),
            paper: Some([1.0, 0.0, 0.0]),
            layers: vec![FrameLayer { id: u64::MAX, pixels: &layer, opacity: 1.0, tint: None }],
        };
        let at = (SIDE - side) as f32 / 2.0;
        let commands = self.render(
            &gpu.device,
            &gpu.queue,
            &frame,
            &picture.create_view(&wgpu::TextureViewDescriptor::default()),
            (SIDE, SIDE),
            [1.0, 0.0, 0.0, 1.0, at, at],
            [0.0, 0.0, 0.0, 1.0],
        );
        gpu.queue.submit([commands]);
        // nothing of the stand-in stays for the first frame
        self.canvas = None;
        self.composed = None;
        self.layers.clear();
        let pixels = read_texture(gpu, &picture, SIDE, SIDE)?;
        let middle = ((SIDE / 2) * SIDE + SIDE / 2) as usize;
        pixels.as_chunks::<4>().0.get(middle).map(|p| shows(*p)).ok_or_else(|| "the picture came back short".to_owned())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_stand_in_shows_by_its_green_alone() {
        // as it is, and as an sRGB picture keeps it
        assert!(shows([0, 200, 0, 255]) && shows([0, 229, 0, 255]));
        // the surround, a picture never drawn into, the paper (either order), white
        for p in [[0, 0, 0, 255], [0; 4], [255, 0, 0, 255], [0, 0, 255, 255], [255; 4]] {
            assert!(!shows(p), "{p:?}");
        }
    }

    #[test]
    fn a_canvas_shows_on_this_device_and_nothing_of_the_stand_in_stays() {
        let Ok(gpu) = Gpu::headless() else { return };
        for format in [wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureFormat::Bgra8Unorm] {
            let mut r = Renderer::new(&gpu.device, format);
            let t = std::time::Instant::now();
            assert_eq!(r.shows_a_canvas(&gpu), Ok(true), "{format:?}");
            println!("{format:?} on {:?}: {:.1} ms", gpu.adapter.get_info().backend, t.elapsed().as_secs_f64() * 1e3);
            assert_eq!(r.kept_layers(), 0);
            assert!(r.read_canvas(&gpu).is_err());
        }
        let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba16Float);
        assert!(r.shows_a_canvas(&gpu).is_err(), "not read");
    }

    #[test]
    fn drivers_known_to_fail_are_left_for_opengl_es() {
        let Ok(gpu) = Gpu::headless() else { return };
        let bad = |backend, name: &str, driver_info: &str| {
            let mut about = gpu.adapter.get_info();
            about.backend = backend;
            about.name = name.to_owned();
            about.driver = name.to_owned();
            about.driver_info = driver_info.to_owned();
            known_bad(&about).is_some()
        };
        use wgpu::Backend::{Gl, Vulkan};
        assert!(bad(Vulkan, "PowerVR Rogue GE8320", "1.13@5776728"));
        assert!(bad(Vulkan, "PowerVR B-Series BXM-8-256", "1.15"));
        assert!(bad(Vulkan, "Mali-G68", "v1.r38p1-01eac0-mbs2v41_0.0b37"));
        assert!(!bad(Vulkan, "Mali-G68", "v1.r44p1-01eac0"));
        assert!(!bad(Vulkan, "Adreno (TM) 750", "v1.r38p1"));
        for name in ["PowerVR Rogue GE8320", "Mali-G68"] {
            assert!(!bad(Gl, name, "v1.r38p1-01eac0"), "{name}: OpenGL ES is what is left");
        }
    }
}
