//! A frame's work on a tablet, counted (not timed): what a pen's stroke and two fingers moving,
//! zooming and turning the canvas make the session send to the GPU and lay again there, on a
//! 2560 × 1600 screen in the tablet's workspace, and whether the interface is read again meanwhile.
//! With the renderer laying the whole canvas each frame (as it did) the same run gives the numbers
//! to compare with. Skipped where there is no GPU.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use craftstudiopaint_core::engine::geom::Vec2;
use craftstudiopaint_core::gpu::{Gpu, Renderer, Work, wgpu};
use craftstudiopaint_core::{LayoutKind, Phase, PointerKind, Session};

const SCREEN: (u32, u32) = (2560, 1600);

struct Show {
    gpu: Gpu,
    renderer: Renderer,
    target: wgpu::Texture,
}

fn show(whole: bool) -> Option<Show> {
    let gpu = match Gpu::headless() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: {e}");
            return None;
        }
    };
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screen"),
        size: wgpu::Extent3d { width: SCREEN.0, height: SCREEN.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let mut renderer = Renderer::new(&gpu.device, format);
    renderer.lay_whole_always(whole);
    Some(Show { gpu, renderer, target })
}

/// One frame of the canvas as the apps draw it; what it cost the GPU.
fn frame(s: &Session, show: &mut Show) -> Work {
    let view = show.target.create_view(&wgpu::TextureViewDescriptor::default());
    let commands = s.render(&mut show.renderer, &show.gpu.device, &show.gpu.queue, &view, SCREEN);
    show.gpu.queue.submit([commands]);
    s.frame_shown();
    show.renderer.last_work()
}

fn add(to: &mut Work, w: Work) {
    to.tiles_sent += w.tiles_sent;
    to.bytes_sent += w.bytes_sent;
    to.uploads += w.uploads;
    to.composed += w.composed;
    to.passes += w.passes;
    to.shown += w.shown;
}

/// A stroke of twenty frames, then sixty reports of two fingers moving apart, round and along, a
/// frame after each: (the stroke's work, the fingers' frames' work, how often the interface's
/// revision moved while the fingers did, how far the canvas zoomed).
fn run(whole: bool) -> Option<(Work, Work, u32, f32)> {
    let mut show = show(whole)?;
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.set_viewport(SCREEN.0 as f32, SCREEN.1 as f32, 2.0, 0.0, 0.0, 0.0, 0.0);
    let mid = s.with_editor(|e| e.to_screen().apply(Vec2::new(800.0, 600.0)));
    frame(&s, &mut show);
    let pen = |phase: Phase, x: f32, y: f32| {
        s.pointer_now(9, phase, PointerKind::Pen, x, y, 0.8, 0.0);
    };
    pen(Phase::Down, mid.x - 200.0, mid.y);
    let mut stroke = Work::default();
    for i in 1..=40 {
        let k = i as f32;
        pen(Phase::Move, mid.x - 200.0 + k * 10.0, mid.y + (k * 0.3).sin() * 40.0);
        if i % 2 == 0 {
            add(&mut stroke, frame(&s, &mut show));
        }
    }
    pen(Phase::Up, mid.x + 200.0, mid.y);
    s.ui_revision();
    frame(&s, &mut show);
    // (fingers down straight after a pen's lift are the hand beside it, and move nothing)
    std::thread::sleep(std::time::Duration::from_millis(300));
    let finger = |id: u64, phase: Phase, x: f32, y: f32| {
        s.pointer_now(id, phase, PointerKind::Touch, x, y, 1.0, 20.0);
    };
    finger(1, Phase::Down, mid.x - 150.0, mid.y);
    finger(2, Phase::Down, mid.x + 150.0, mid.y);
    s.ui_revision();
    frame(&s, &mut show);
    let (seen, zoom) = (s.ui_revision(), s.with_editor(|e| e.zoom()));
    let (mut moved, mut read_again) = (Work::default(), 0);
    for i in 1..=60 {
        let k = i as f32;
        let (r, a) = (150.0 + k * 3.0, k * 0.01);
        let (cx, cy) = (mid.x + k * 4.0, mid.y + k * 2.0);
        finger(1, Phase::Move, cx - r * a.cos(), cy - r * a.sin());
        finger(2, Phase::Move, cx + r * a.cos(), cy + r * a.sin());
        // (the Android app reads the interface again when this moved)
        read_again += u32::from(s.ui_revision() != seen);
        add(&mut moved, frame(&s, &mut show));
    }
    let zoomed = s.with_editor(|e| e.zoom()) / zoom;
    finger(1, Phase::Up, mid.x, mid.y);
    finger(2, Phase::Up, mid.x, mid.y);
    Some((stroke, moved, read_again, zoomed))
}

#[test]
fn two_fingers_moving_the_canvas_lay_nothing_again_and_a_stroke_only_its_part() {
    let Some((stroke_before, moved_before, _, _)) = run(true) else { return };
    let Some((stroke, moved, read_again, zoomed)) = run(false) else { return };
    let canvas = 1600 * 1200_u64;
    for (name, frames, before, now) in [("stroke", 20, stroke_before, stroke), ("two fingers", 60, moved_before, moved)]
    {
        let ms = |w: Work, rate: f64| (w.composed + w.shown) as f64 / f64::from(frames) / rate;
        eprintln!(
            "LAG session {name}: canvas px laid a frame {} -> {}, tiles sent a frame {} -> {}, uploads a frame {} -> {}, passes a frame {} -> {}; modelled ms a frame slow {:.1} -> {:.1}, mid {:.1} -> {:.1}",
            before.composed / u64::from(frames),
            now.composed / u64::from(frames),
            before.tiles_sent / frames,
            now.tiles_sent / frames,
            before.uploads / frames,
            now.uploads / frames,
            before.passes / frames,
            now.passes / frames,
            ms(before, 75_000.0),
            ms(now, 75_000.0),
            ms(before, 250_000.0),
            ms(now, 250_000.0),
        );
    }
    eprintln!(
        "LAG session two fingers: the interface read again {read_again} times in 60 reports, zoomed {zoomed:.2}x"
    );
    // the fingers did move the canvas
    assert!(zoomed > 1.5, "zoomed {zoomed}");
    // before: the whole canvas and its smaller copies with every frame of either
    assert!(moved_before.composed >= 60 * canvas * 13 / 10 && stroke_before.composed >= 20 * canvas * 13 / 10);
    // two fingers: nothing sent, nothing laid again, the one pass that shows the canvas, and the
    // interface left as it is
    assert_eq!((moved.tiles_sent, moved.composed, moved.passes), (0, 0, 60));
    assert_eq!(read_again, 0, "the interface is read again while only the canvas moves");
    // a stroke: its tiles sent, and under a tenth of the canvas laid again a frame
    assert!(stroke.tiles_sent > 0 && stroke.composed > 0);
    assert!(stroke.uploads <= 2 * 20, "{} uploads in 20 frames", stroke.uploads);
    assert!(stroke.composed / 20 < canvas / 10, "{} px a frame", stroke.composed / 20);
}
