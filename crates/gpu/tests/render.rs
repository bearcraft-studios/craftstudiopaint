//! The renderer on a real device (skipped where there is no GPU): composites read back pixel by
//! pixel.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_gpu::{Frame, FrameLayer, Gpu, Renderer, Work, read_texture, wgpu};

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
fn only_changed_tiles_go_again_and_a_change_shows() {
    let Some(gpu) = gpu() else { return };
    let (w, h) = (130, 70);
    let mut ink = Raster::new(w, h);
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let out = target(&gpu, w, h);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    let draw = |r: &mut Renderer, ink: &Raster| {
        let frame = Frame {
            canvas: (w, h),
            paper: None,
            layers: vec![FrameLayer { id: 1, pixels: ink, opacity: 1.0, tint: None }],
        };
        gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (w, h), IDENTITY, [0.0; 4])]);
        r.read_canvas(&gpu).unwrap()
    };
    let first = draw(&mut r, &ink);
    assert_eq!(at(&first, w, 129, 69), [0, 0, 0, 0]);
    fill(&mut ink, 120, 60, 130, 70, [0, 0, 255, 255]);
    let second = draw(&mut r, &ink);
    assert!(close(at(&second, w, 129, 69), [0, 0, 255, 255]));
    // undone: the tile is gone, its texture cleared
    let cleared = Raster::new(w, h);
    let third = draw(&mut r, &cleared);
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

fn add(to: &mut Work, w: Work) {
    to.tiles_sent += w.tiles_sent;
    to.bytes_sent += w.bytes_sent;
    to.uploads += w.uploads;
    to.composed += w.composed;
    to.passes += w.passes;
    to.shown += w.shown;
}

/// What sixty frames cost on GPUs that shade `rate` pixels a millisecond (the sibling app's modelled
/// slow and middling tablets): milliseconds a frame.
fn modelled(w: Work, rate: f64) -> f64 {
    (w.composed + w.shown) as f64 / 60.0 / rate
}

/// The default canvas on a 2560 × 1600 screen, counted: sixty frames of two fingers moving, zooming
/// and turning it lay nothing of it again (before: all of it and its smaller copies, every frame), and
/// sixty frames of a stroke lay only round the tiles painted; the picture is the whole one's to the bit.
#[test]
fn a_moved_view_lays_nothing_again_and_a_stroke_only_its_part() {
    let Some(gpu) = gpu() else { return };
    let (w, h) = (1600u32, 1200u32);
    let screen = (2560u32, 1600u32);
    let canvas = u64::from(w) * u64::from(h);
    let out = target(&gpu, screen.0, screen.1);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    let draw = |r: &mut Renderer, ink: &Raster, map: [f32; 6]| {
        let frame = Frame {
            canvas: (w, h),
            paper: None,
            layers: vec![FrameLayer { id: 1, pixels: ink, opacity: 1.0, tint: None }],
        };
        gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, screen, map, [0.2, 0.2, 0.2, 1.0])]);
        r.last_work()
    };
    let small = [0.2, 0.0, 0.0, 0.2, 10.0, 10.0];
    let mut counted = Vec::new();
    let mut pictures = Vec::new();
    for whole in [true, false] {
        let mut ink = Raster::new(w, h);
        fill(&mut ink, 100, 100, 900, 700, [10, 20, 30, 255]);
        let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
        r.lay_whole_always(whole);
        let first = draw(&mut r, &ink, IDENTITY);
        assert!(first.composed >= canvas && first.tiles_sent > 0);
        let mut moved = Work::default();
        for i in 1..=60 {
            let (s, a) = (1.0 + i as f32 * 0.01, i as f32 * 0.005);
            let map = [s * a.cos(), s * a.sin(), -s * a.sin(), s * a.cos(), i as f32 * 3.0, i as f32 * 2.0];
            add(&mut moved, draw(&mut r, &ink, map));
        }
        let mut stroke = Work::default();
        for i in 0..60u32 {
            let x = 200 + i * 20;
            fill(&mut ink, x, 800, x + 24, 824, [0, 0, 0, 255]);
            add(&mut stroke, draw(&mut r, &ink, IDENTITY));
        }
        counted.push((moved, stroke));
        // the canvas as laid, and shown small (through its smaller copies)
        let laid = r.read_canvas(&gpu).unwrap();
        draw(&mut r, &ink, small);
        pictures.push((laid, read_texture(&gpu, &out, screen.0, screen.1).unwrap()));
    }
    let ((moved_before, stroke_before), (moved, stroke)) = (counted[0], counted[1]);
    for (name, before, now) in [("view", moved_before, moved), ("stroke", stroke_before, stroke)] {
        eprintln!(
            "LAG gpu {name}: canvas px laid a frame {} -> {}, tiles sent {} -> {}, passes {} -> {}; modelled ms a frame slow {:.1} -> {:.1}, mid {:.1} -> {:.1}",
            before.composed / 60,
            now.composed / 60,
            before.tiles_sent,
            now.tiles_sent,
            before.passes,
            now.passes,
            modelled(before, 75_000.0),
            modelled(now, 75_000.0),
            modelled(before, 250_000.0),
            modelled(now, 250_000.0),
        );
    }
    // before: the canvas and its copies (a third more) each frame
    assert!(moved_before.composed >= 60 * canvas * 13 / 10 && stroke_before.composed >= 60 * canvas * 13 / 10);
    // a moved view: nothing sent, nothing laid, the one pass that shows it
    assert_eq!((moved.tiles_sent, moved.composed, moved.passes), (0, 0, 60));
    assert_eq!(moved.shown, 60 * u64::from(screen.0) * u64::from(screen.1));
    // a stroke: the same tiles sent, under a fiftieth of the canvas laid a frame
    assert_eq!(stroke.tiles_sent, stroke_before.tiles_sent);
    assert!(stroke.composed > 0 && stroke.composed / 60 < canvas / 50, "{} px a frame", stroke.composed / 60);
    assert!(pictures[0] == pictures[1], "the parts laid again leave another picture than the whole");
}

/// Whatever of a picture changes, sent in blocks: the texture holds it to the bit, in fewer uploads than
/// tiles, with few tiles more; a wide pen's frames above all.
#[test]
fn tiles_sent_together_are_the_picture_to_the_bit_in_fewer_uploads() {
    let Some(gpu) = gpu() else { return };
    // whole, and shrunk to a half and a quarter for want of memory
    for (budget, shrink) in [(u64::MAX, 1), (8_000_000, 2), (2_000_000, 4)] {
        sent_together(&gpu, budget, shrink);
    }
}

fn sent_together(gpu: &Gpu, budget: u64, shrink: u32) {
    // (edges that cut their tiles short)
    let (w, h) = (1500u32, 1111u32);
    let out = target(gpu, 8, 8);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    let draw = |r: &mut Renderer, ink: &Raster| {
        let layers = vec![FrameLayer { id: 1, pixels: ink, opacity: 1.0, tint: None }];
        let frame = Frame { canvas: (w, h), paper: None, layers };
        gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (8, 8), IDENTITY, [0.0; 4])]);
        r.last_work()
    };
    let mut ink = Raster::new(w, h);
    let mut seed = 3u32;
    let mut next = |below: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) % below
    };
    fill(&mut ink, 0, 0, w, h, [40, 50, 60, 255]);
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let mut one = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    one.lay_whole_always(true);
    r.set_budget(budget);
    one.set_budget(budget);
    let whole = (draw(&mut one, &ink), draw(&mut r, &ink));
    assert_eq!((one.shrink(), r.shrink()), (shrink, shrink));
    let (mut before, mut now) = (Work::default(), Work::default());
    let was = ink.clone();
    for i in 0..30u32 {
        // a 400 px pen's box, a few spots elsewhere, now and then a tile gone and the picture as it was
        let (x, y) = (20 + i * 40, 30 + i * 20);
        fill(&mut ink, x, y, (x + 400).min(w), (y + 400).min(h), [i as u8 * 8, 90, 10, 255]);
        if i % 5 == 4 {
            for _ in 0..6 {
                let (x, y) = (next(w - 4), next(h - 4));
                fill(&mut ink, x, y, x + 4, y + 4, [0, 200, 0, 255]);
            }
            ink.set_tile(next(20), next(15), None);
        }
        if i == 17 {
            ink = was.clone();
        }
        let sent = (draw(&mut one, &ink), draw(&mut r, &ink));
        assert_eq!(sent.0.tiles_sent, sent.1.tiles_sent, "frame {i}");
        if i % 5 != 4 && i != 17 {
            add(&mut before, sent.0);
            add(&mut now, sent.1);
        }
        assert!(r.read_canvas(gpu).unwrap() == one.read_canvas(gpu).unwrap(), "frame {i}");
    }
    let frames = 23;
    eprintln!(
        "LAG gpu, a 400 px pen's frames, shrunk {shrink}: {} tiles, uploads a frame {} -> {}, KB a frame {} -> {}; the picture opened: uploads {} -> {}",
        now.tiles_sent / frames,
        before.uploads / frames,
        now.uploads / frames,
        before.bytes_sent / 1024 / u64::from(frames),
        now.bytes_sent / 1024 / u64::from(frames),
        whole.0.uploads,
        whole.1.uploads,
    );
    assert_eq!(before.uploads, before.tiles_sent);
    assert!(now.uploads <= 2 * frames, "{} uploads", now.uploads);
    assert!(now.bytes_sent * 2 <= before.bytes_sent * 3);
    assert!(whole.1.uploads * 20 <= whole.0.uploads);
}

/// A part laid again is the whole's to the bit with the paper showing, a layer at an opacity, one in
/// its layer colour, a tile painted and a tile cleared; a texture made anew lays the whole again.
#[test]
fn a_part_laid_again_matches_the_whole_under_paper_opacity_colour_and_a_cleared_tile() {
    let Some(gpu) = gpu() else { return };
    let (w, h) = (300u32, 200u32);
    let out = target(&gpu, w, h);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    let draw = |r: &mut Renderer, base: &Raster, over: &Raster, map: [f32; 6]| {
        let frame = Frame {
            canvas: (w, h),
            paper: Some([1.0, 1.0, 1.0]),
            layers: vec![
                FrameLayer { id: 1, pixels: base, opacity: 0.8, tint: None },
                FrameLayer { id: 2, pixels: over, opacity: 0.5, tint: Some([1.0, 0.0, 0.0]) },
            ],
        };
        gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (w, h), map, [0.0; 4])]);
        r.last_work()
    };
    let half = [0.5, 0.0, 0.0, 0.5, 0.0, 0.0];
    let (mut base, mut over) = (Raster::new(w, h), Raster::new(w, h));
    fill(&mut base, 10, 10, 250, 150, [0, 80, 0, 255]);
    fill(&mut over, 60, 60, 290, 190, [0, 0, 0, 255]);
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let whole = draw(&mut r, &base, &over, IDENTITY);
    // painted across four tiles of one layer, a tile of the other gone
    fill(&mut base, 120, 50, 140, 70, [200, 0, 0, 255]);
    over.set_tile(1, 1, None);
    let part = draw(&mut r, &base, &over, IDENTITY);
    assert!(part.composed > 0 && part.composed < whole.composed / 2, "{part:?} of {whole:?}");
    let laid = r.read_canvas(&gpu).unwrap();
    draw(&mut r, &base, &over, half);
    let shown = read_texture(&gpu, &out, w, h).unwrap();
    let mut fresh = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    draw(&mut fresh, &base, &over, IDENTITY);
    assert!(laid == fresh.read_canvas(&gpu).unwrap(), "the canvas laid in parts isn't the whole's");
    draw(&mut fresh, &base, &over, half);
    assert!(shown == read_texture(&gpu, &out, w, h).unwrap(), "its smaller copies aren't the whole's");
    // another layer in the list: the whole again
    let other = Raster::new(w, h);
    let again = {
        let frame = Frame {
            canvas: (w, h),
            paper: None,
            layers: vec![FrameLayer { id: 3, pixels: &other, opacity: 1.0, tint: None }],
        };
        gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (w, h), IDENTITY, [0.0; 4])]);
        r.last_work()
    };
    assert!(again.composed >= u64::from(w) * u64::from(h));
}

/// A canvas with a side past the device's textures (8192 px on the PC once) shows whole, smaller, and
/// no error is left for nobody to take: that error closed the app.
#[test]
fn a_canvas_past_the_devices_textures_shows_whole() {
    let limits = wgpu::Limits { max_texture_dimension_2d: 512, ..Default::default() };
    let Ok(gpu) = Gpu::headless_within(limits) else { return };
    gpu.device.on_uncaptured_error(std::sync::Arc::new(|e| panic!("GPU error: {e}")));
    // a side of 1001: its last kept row stands for one of the canvas's
    let (w, h) = (300, 1001);
    let mut ink = Raster::new(w, h);
    fill(&mut ink, 0, 900, 300, 1001, [0, 0, 255, 255]);
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let out = target(&gpu, w, 500);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    // the canvas moved up by 501: its foot is the target's
    let map = [1.0, 0.0, 0.0, 1.0, 0.0, -501.0];
    let mut show = |ink: &Raster| {
        let layers = vec![FrameLayer { id: 1, pixels: ink, opacity: 1.0, tint: None }];
        let frame = Frame { canvas: (w, h), paper: Some([1.0; 3]), layers };
        gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (w, 500), map, [1.0, 0.0, 0.0, 1.0])]);
        assert_eq!(r.shrink(), 2);
        read_texture(&gpu, &out, w, 500).unwrap()
    };
    let px = show(&ink);
    assert!(close(at(&px, w, 150, 300), [255; 4]), "{:?}", at(&px, w, 150, 300));
    for y in [410, 498, 499] {
        assert!(close(at(&px, w, 299, y), [0, 0, 255, 255]), "{y}: {:?}", at(&px, w, 299, y));
    }
    // drawn on: the tile changed shows
    fill(&mut ink, 100, 600, 140, 640, [0, 0, 0, 255]);
    let px = show(&ink);
    assert!(close(at(&px, w, 120, 119), [0, 0, 0, 255]), "{:?}", at(&px, w, 120, 119));
    assert!(close(at(&px, w, 160, 119), [255; 4]));
}

#[test]
fn a_canvas_takes_no_more_of_the_memory_than_it_may() {
    let Some(gpu) = gpu() else { return };
    let ink = Raster::new(1000, 1000);
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let out = target(&gpu, 10, 10);
    let view = out.create_view(&wgpu::TextureViewDescriptor::default());
    let frame = Frame {
        canvas: (1000, 1000),
        paper: None,
        layers: vec![FrameLayer { id: 1, pixels: &ink, opacity: 1.0, tint: None }],
    };
    // (about 9.3 bytes a pixel kept)
    for (budget, shrink) in [(u64::MAX, 1), (9_400_000, 1), (9_000_000, 2), (600_000, 4), (u64::MAX, 1)] {
        r.set_budget(budget);
        gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (10, 10), IDENTITY, [0.0; 4])]);
        assert_eq!(r.shrink(), shrink, "{budget}");
    }
}

/// The device lost while drawing says so, takes the frames after it without closing the app, and the
/// next one shows the same picture.
#[test]
fn a_lost_device_says_so_and_another_draws_on() {
    let Ok(gpu) = Gpu::headless() else { return };
    assert!(!gpu.lost());
    let mut ink = Raster::new(80, 80);
    fill(&mut ink, 0, 0, 80, 80, [0, 128, 0, 255]);
    let show = |gpu: &Gpu, r: &mut Renderer, out: &wgpu::Texture| {
        let view = out.create_view(&wgpu::TextureViewDescriptor::default());
        let layers = vec![FrameLayer { id: 1, pixels: &ink, opacity: 1.0, tint: None }];
        let frame = Frame { canvas: (80, 80), paper: None, layers };
        gpu.queue.submit([r.render(&gpu.device, &gpu.queue, &frame, &view, (80, 80), IDENTITY, [0.0; 4])]);
    };
    let mut r = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let out = target(&gpu, 80, 80);
    show(&gpu, &mut r, &out);
    // (a device taken away tells once its queue is empty)
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    gpu.device.destroy();
    let _ = gpu.device.poll(wgpu::PollType::Poll);
    assert!(gpu.lost());
    show(&gpu, &mut r, &out);
    let next = Gpu::headless().unwrap();
    let mut r = Renderer::new(&next.device, wgpu::TextureFormat::Rgba8Unorm);
    let out = target(&next, 80, 80);
    show(&next, &mut r, &out);
    assert!(!next.lost());
    assert!(close(at(&read_texture(&next, &out, 80, 80).unwrap(), 80, 40, 40), [0, 128, 0, 255]));
}

/// The one way both apps make their device: with all the GPU can do.
#[test]
fn a_device_is_made_with_the_gpus_own_limits() {
    let Some(gpu) = gpu() else { return };
    let (made, own) = (gpu.device.limits(), gpu.adapter.limits());
    assert_eq!(made.max_texture_dimension_2d, own.max_texture_dimension_2d);
}
