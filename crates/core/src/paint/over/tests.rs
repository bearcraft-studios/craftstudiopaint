use super::*;

use craftstudiopaint_gpu::read_texture;

use crate::Session;
use crate::ui::layout::LayoutKind;

/// A small tablet's window, pixels, and its pixels to an interface unit.
const SIZE: (u32, u32) = (1600, 1000);
const UNIT: f32 = 2.0;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// What stands for the canvas under the interface.
const UNDER: [u8; 4] = [255, 0, 255, 255];

fn app(size: (u32, u32)) -> Arc<Session> {
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.set_viewport(size.0 as f32, size.1 as f32, UNIT, 0.0, 0.0, 0.0, 0.0);
    s.ui_frame();
    s
}

/// A picture of `size` to draw on.
fn target(gpu: &Gpu, size: (u32, u32)) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("the interface's test"),
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// A frame as the render thread makes it, in a window of `size`, over a canvas of one colour.
fn drawn(gpu: &Gpu, s: &Session, interface: &mut Interface, now: f64, size: (u32, u32)) -> Vec<u8> {
    let target = target(gpu, size);
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut canvas = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    drop(canvas.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color { r: 1.0, g: 0.0, b: 1.0, a: 1.0 }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    }));
    s.look(|st| interface.gather(st, now, size));
    let over = interface.draw(gpu, &view);
    gpu.queue.submit([canvas.finish()].into_iter().chain(over));
    read_texture(gpu, &target, size.0, size.1).expect("read back")
}

fn covered(pixels: &[u8]) -> usize {
    pixels.as_chunks::<4>().0.iter().filter(|p| **p != UNDER).count()
}

/// The pixels two pictures have different.
fn differing(a: &[u8], b: &[u8]) -> usize {
    a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).filter(|(a, b)| a != b).count()
}

#[test]
fn the_interface_shows_over_the_canvas_once_shown_and_again_when_it_changed() {
    let Ok(gpu) = Gpu::headless() else { return };
    let s = app(SIZE);
    let mut interface = Interface::default();
    // before the window has a device nothing is due, whatever is shown
    s.show_interface();
    assert!(!s.look(|st| interface.due(st, s.now())));
    interface.made_for(&gpu, FORMAT);
    assert!(s.look(|st| interface.due(st, s.now())));
    let first = drawn(&gpu, &s, &mut interface, s.now(), SIZE);
    let all = (SIZE.0 * SIZE.1) as usize;
    let of = covered(&first);
    // the bars and the palettes at the sides, the canvas open between them
    assert!(of > all / 5 && of < all * 9 / 10, "{of} of {all}");

    // the canvas's next frames have it too, without its being laid out again
    assert!(!s.look(|st| interface.due(st, s.now())));
    s.look(|st| interface.gather(st, s.now(), SIZE));
    assert!(interface.new.is_none());
    assert_eq!(differing(&first, &drawn(&gpu, &s, &mut interface, s.now(), SIZE)), 0);

    // another theme: nothing changes until the app has it shown, and then all of it does
    s.with_ui(|ui, e, t| ui.act(e, t, crate::ui::Action::Theme(crate::ui::ThemeKind::Light)));
    assert_eq!(differing(&first, &drawn(&gpu, &s, &mut interface, s.now(), SIZE)), 0);
    s.show_interface();
    assert!(s.look(|st| interface.due(st, s.now())));
    let light = drawn(&gpu, &s, &mut interface, s.now(), SIZE);
    assert!(differing(&first, &light) > all / 5, "{}", differing(&first, &light));

    // a device made anew shows the same, its pictures sent to it again
    interface.made_for(&gpu, FORMAT);
    assert_eq!(differing(&light, &drawn(&gpu, &s, &mut interface, s.now(), SIZE)), 0);
}

#[test]
fn a_resized_window_has_the_interface_at_its_new_size() {
    let Ok(gpu) = Gpu::headless() else { return };
    let half = (SIZE.0 / 2, SIZE.1);
    let s = app(SIZE);
    let mut interface = Interface::default();
    interface.made_for(&gpu, FORMAT);
    s.show_interface();
    drawn(&gpu, &s, &mut interface, s.now(), SIZE);
    // the window's narrower before the app told the interface: what is shown is still drawn, whole
    drawn(&gpu, &s, &mut interface, s.now(), half);
    s.set_viewport(half.0 as f32, half.1 as f32, UNIT, 0.0, 0.0, 0.0, 0.0);
    s.show_interface();
    let narrow = drawn(&gpu, &s, &mut interface, s.now(), half);

    let alone = app(half);
    alone.with_ui(|ui, e, t| {
        ui.frame(e, t);
        ui.settle_fade();
    });
    let mut other = Interface::default();
    other.made_for(&gpu, FORMAT);
    alone.show_interface();
    assert!(covered(&narrow) > 0 && covered(&drawn(&gpu, &alone, &mut other, alone.now(), half)) > 0);
    // the right edge has the palettes there, not what was cut off
    let last = |p: &[u8]| p.chunks_exact(half.0 as usize * 4).filter(|row| !row.ends_with(&UNDER)).count();
    assert!(last(&narrow) > half.1 as usize / 2, "{}", last(&narrow));
}

#[test]
fn a_selections_border_marches_on_without_the_interface_being_shown_again() {
    let Ok(gpu) = Gpu::headless() else { return };
    let s = app(SIZE);
    let mut interface = Interface::default();
    interface.made_for(&gpu, FORMAT);
    s.show_interface();
    drawn(&gpu, &s, &mut interface, s.now(), SIZE);
    // nothing selected: the thread may sleep
    assert_eq!(interface.marches(), None);
    assert!(s.with_editor(|e| e.select_all()));
    s.show_interface();
    let now = s.now();
    let one = drawn(&gpu, &s, &mut interface, now, SIZE);
    let at = interface.marches().expect("the border marches");
    assert!(at > now && at < now + 1.0, "{at} after {now}");
    assert!(!s.look(|st| interface.due(st, now)) && s.look(|st| interface.due(st, at)));
    let two = drawn(&gpu, &s, &mut interface, at, SIZE);
    let moved = differing(&one, &two);
    assert!(moved > 0 && moved < 20_000, "{moved}");
    assert!(interface.marches().is_some_and(|next| next > at));
    // let go of: it stands still again
    s.with_editor(|e| e.deselect());
    s.show_interface();
    drawn(&gpu, &s, &mut interface, s.now(), SIZE);
    assert_eq!(interface.marches(), None);
}

#[test]
fn the_app_is_told_the_field_it_shows_itself() {
    let s = app(SIZE);
    let shown = s.show_interface();
    assert_eq!((shown.field, shown.navigation_bar), (None, false));
    // a phone's layout has the system's bar under it
    s.with_ui(|ui, e, t| ui.act(e, t, crate::ui::Action::Layout(LayoutKind::Mobile)));
    assert!(s.show_interface().navigation_bar);
}
