//! The renderer on a real device (skipped where there is no GPU): composites read back pixel by
//! pixel.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_gpu::{Frame, FrameLayer, Gpu, Renderer, read_texture, wgpu};

fn gpu() -> Option<Gpu> {
    match Gpu::headless() {
        Ok(g) => {
            g.device.on_uncaptured_error(std::sync::Arc::new(|e| panic!("GPU error: {e}")));
            Some(g)
        }
        Err(e) => {
            eprintln!("skipped: {e}");
            None
        }
    }
}

fn target(gpu: &Gpu, w: u32, h: u32) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test target"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn fill(r: &mut Raster, x0: u32, y0: u32, x1: u32, y1: u32, px: [u8; 4]) {
    use craftstudiopaint_engine::raster::TILE;
    for y in y0..y1 {
        for x in x0..x1 {
            let tile = r.tile_mut(x / TILE, y / TILE).unwrap();
            let at = (((y % TILE) * TILE + x % TILE) * 4) as usize;
            tile.px[at..at + 4].copy_from_slice(&px);
        }
    }
}

fn at(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    pixels[i..i + 4].try_into().unwrap()
}

fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2)
}

const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

#[test]
fn layers_composite_over_the_paper_with_opacity_and_layer_colour() {
    let Some(gpu) = gpu() else { return };
    let (w, h) = (100, 80);
    let mut ink = Raster::new(w, h);
    fill(&mut ink, 10, 10, 30, 30, [0, 0, 0, 255]);
    let mut coloured = Raster::new(w, h);
    fill(&mut coloured, 50, 10, 70, 30, [0, 0, 0, 255]);
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let frame = Frame {
        canvas: (w, h),
        paper: Some([1.0, 1.0, 1.0]),
        layers: vec![
            FrameLayer { id: 2, pixels: &coloured, opacity: 0.5, tint: Some([1.0, 0.0, 0.0]) },
            FrameLayer { id: 1, pixels: &ink, opacity: 1.0, tint: None },
        ],
        revision: 1,
    };
    let out = target(&gpu, w, h);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    let cmds = r.render(&gpu.device, &gpu.queue, &frame, &view, (w, h), IDENTITY, [0.0, 0.0, 0.0, 1.0]);
    gpu.queue.submit([cmds]);
    let px = r.read_canvas(&gpu).unwrap();
    assert!(close(at(&px, w, 20, 20), [0, 0, 0, 255]));
    // red at half over white
    assert!(close(at(&px, w, 60, 20), [255, 128, 128, 255]), "{:?}", at(&px, w, 60, 20));
    assert!(close(at(&px, w, 90, 70), [255, 255, 255, 255]));
    assert_eq!(r.kept_layers(), 2);
}

#[test]
fn the_canvas_shows_through_the_view_over_the_surround() {
    let Some(gpu) = gpu() else { return };
    let ink = Raster::new(40, 40);
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let frame = Frame {
        canvas: (40, 40),
        paper: Some([1.0, 1.0, 1.0]),
        layers: vec![FrameLayer { id: 7, pixels: &ink, opacity: 1.0, tint: None }],
        revision: 1,
    };
    let (tw, th) = (100, 100);
    let out = target(&gpu, tw, th);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    // twice the size, its corner at (10, 20)
    let map = [2.0, 0.0, 0.0, 2.0, 10.0, 20.0];
    let surround = [20.0 / 255.0, 20.0 / 255.0, 20.0 / 255.0, 1.0];
    gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (tw, th), map, surround)]);
    let px = read_texture(&gpu, &out, tw, th).unwrap();
    assert!(close(at(&px, tw, 5, 5), [20, 20, 20, 255]));
    assert!(close(at(&px, tw, 50, 60), [255, 255, 255, 255]));
    assert!(close(at(&px, tw, 89, 99), [255, 255, 255, 255]));
    assert!(close(at(&px, tw, 91, 50), [20, 20, 20, 255]));
}

#[test]
fn a_clear_canvas_shows_a_checker_of_eight_screen_pixels() {
    // measured on the tablet with the paper deleted: 8 px squares, white and #CCCCCC, white at the
    // canvas's corner, whatever the zoom
    let Some(gpu) = gpu() else { return };
    let ink = Raster::new(40, 40);
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let frame = Frame {
        canvas: (40, 40),
        paper: None,
        layers: vec![FrameLayer { id: 7, pixels: &ink, opacity: 1.0, tint: None }],
        revision: 1,
    };
    let (tw, th) = (100, 100);
    let out = target(&gpu, tw, th);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    let surround = [20.0 / 255.0, 20.0 / 255.0, 20.0 / 255.0, 1.0];
    for (zoom, e, f) in [(2.0, 10.0, 20.0), (1.0, 4.0, 4.0)] {
        let map = [zoom, 0.0, 0.0, zoom, e, f];
        gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (tw, th), map, surround)]);
        let px = read_texture(&gpu, &out, tw, th).unwrap();
        let (x0, y0) = (e as u32, f as u32);
        assert!(close(at(&px, tw, x0 + 2, y0 + 2), [255, 255, 255, 255]), "{zoom}");
        assert!(close(at(&px, tw, x0 + 12, y0 + 2), [204, 204, 204, 255]), "{zoom}");
        assert!(close(at(&px, tw, x0 + 2, y0 + 12), [204, 204, 204, 255]), "{zoom}");
        assert!(close(at(&px, tw, x0 + 12, y0 + 10), [255, 255, 255, 255]), "{zoom}");
        assert!(close(at(&px, tw, x0 + 18, y0 + 2), [255, 255, 255, 255]), "{zoom}");
    }
    // the surround stays outside it
    let px = read_texture(&gpu, &out, tw, th).unwrap();
    assert!(close(at(&px, tw, 1, 1), [20, 20, 20, 255]));
}

#[test]
fn the_checker_takes_the_colours_it_is_given() {
    // read: the canvas's checker is in Preferences › Canvas › Transparency's Color 1 (the corner's
    // squares) and Color 2
    let Some(gpu) = gpu() else { return };
    let ink = Raster::new(40, 40);
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let frame = Frame {
        canvas: (40, 40),
        paper: None,
        layers: vec![FrameLayer { id: 7, pixels: &ink, opacity: 1.0, tint: None }],
        revision: 1,
    };
    let (tw, th) = (60, 60);
    let out = target(&gpu, tw, th);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    let map = [1.0, 0.0, 0.0, 1.0, 4.0, 4.0];
    r.set_checker([0x10_2030, 0xA0_B0FF]);
    gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (tw, th), map, [0.0, 0.0, 0.0, 1.0])]);
    let px = read_texture(&gpu, &out, tw, th).unwrap();
    assert!(close(at(&px, tw, 6, 6), [0x10, 0x20, 0x30, 255]), "{:?}", at(&px, tw, 6, 6));
    assert!(close(at(&px, tw, 16, 6), [0xA0, 0xB0, 0xFF, 255]), "{:?}", at(&px, tw, 16, 6));
    assert!(close(at(&px, tw, 16, 16), [0x10, 0x20, 0x30, 255]));
    // back to the first ones
    r.set_checker(craftstudiopaint_gpu::CHECKER);
    gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (tw, th), map, [0.0, 0.0, 0.0, 1.0])]);
    let px = read_texture(&gpu, &out, tw, th).unwrap();
    assert!(close(at(&px, tw, 6, 6), [255, 255, 255, 255]) && close(at(&px, tw, 16, 6), [204, 204, 204, 255]));
}

#[test]
fn only_changed_tiles_go_again_and_a_change_shows_even_at_the_same_revision() {
    let Some(gpu) = gpu() else { return };
    let (w, h) = (130, 70);
    let mut ink = Raster::new(w, h);
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let out = target(&gpu, w, h);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    let draw = |r: &mut Renderer, ink: &Raster, revision: u64| {
        let frame = Frame {
            canvas: (w, h),
            paper: None,
            layers: vec![FrameLayer { id: 1, pixels: ink, opacity: 1.0, tint: None }],
            revision,
        };
        gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (w, h), IDENTITY, [0.0; 4])]);
        r.read_canvas(&gpu).unwrap()
    };
    let first = draw(&mut r, &ink, 1);
    assert_eq!(at(&first, w, 129, 69), [0, 0, 0, 0]);
    fill(&mut ink, 120, 60, 130, 70, [0, 0, 255, 255]);
    let second = draw(&mut r, &ink, 1);
    assert!(close(at(&second, w, 129, 69), [0, 0, 255, 255]));
    // undone: the tile is gone, its texture cleared
    let cleared = Raster::new(w, h);
    let third = draw(&mut r, &cleared, 1);
    assert_eq!(at(&third, w, 129, 69), [0, 0, 0, 0]);
}

#[test]
fn strokes_of_the_default_brushes_show_as_the_engine_painted_them() {
    use craftstudiopaint_engine::colour::Rgba;
    use craftstudiopaint_engine::paint::StrokePaint;
    use craftstudiopaint_engine::stroke::{Sample, StrokeEngine};
    use craftstudiopaint_engine::tools::ToolSet;

    let Some(gpu) = gpu() else { return };
    let (w, h) = (320, 240);
    let mut layer = Raster::new(w, h);
    let set = ToolSet::defaults();
    // a stroke of each kind of brush: a hard pen, a textured pencil with its second brush, a
    // multiplying watercolour with its edge, a soft airbrush, a picture tip, a blender, an eraser
    let brushes = [
        ("Pen", "G-pen"),
        ("Sketch", "Pencil"),
        ("Brush", "Round watercolour"),
        ("Airbrush", "Soft"),
        ("Decoration", "Leaves"),
        ("Blend", "Blend"),
        ("Eraser", "Soft"),
    ];
    for (k, (tool, sub)) in brushes.iter().enumerate() {
        let t = &set.tools[set.find(tool).unwrap()];
        let s = &t.groups.iter().flat_map(|g| &g.sub_tools).find(|s| s.name == *sub).unwrap().settings;
        let colour = Rgba::from_hsv(k as f32 * 50.0, 0.8, 0.7, 1.0);
        let mut paint = StrokePaint::new(&layer, s, colour, k as u32);
        let mut e = StrokeEngine::new(s, colour, Rgba::WHITE, 1.0, k as u64);
        let y = 20.0 + k as f32 * 30.0;
        for i in 0..=60 {
            let d =
                e.add(Sample::new(20.0 + i as f32 * 4.5, y + (i as f32 * 0.3).sin() * 10.0, 0.9, f64::from(i) * 0.004));
            paint.paint(&d, &mut layer);
        }
        let end = e.finish();
        match &end.redo {
            Some(all) => {
                paint.redo(all, &mut layer);
            }
            None => {
                paint.paint(&end.more, &mut layer);
            }
        }
        paint.finish(&mut layer);
    }
    assert!(!layer.is_clear());
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let frame = Frame {
        canvas: (w, h),
        paper: Some([1.0, 1.0, 1.0]),
        layers: vec![FrameLayer { id: 1, pixels: &layer, opacity: 1.0, tint: None }],
        revision: 1,
    };
    let out = target(&gpu, w, h);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (w, h), IDENTITY, [0.0, 0.0, 0.0, 1.0])]);
    let px = r.read_canvas(&gpu).unwrap();
    // every pixel as the layer's premultiplied colour over white
    let (mut worst, mut painted) = (0u8, 0);
    for y in 0..h {
        for x in 0..w {
            let [pr, pg, pb, pa] = layer.pixel(x, y);
            let want = [pr, pg, pb].map(|c| (u16::from(c) + 255 - u16::from(pa)).min(255) as u8);
            let got = at(&px, w, x, y);
            painted += usize::from(pa > 0);
            for (g, e) in got.iter().zip(want) {
                worst = worst.max(g.abs_diff(e));
            }
        }
    }
    assert!(painted > 5000, "{painted}");
    assert!(worst <= 3, "the GPU's canvas is off the engine's by {worst}");
}
