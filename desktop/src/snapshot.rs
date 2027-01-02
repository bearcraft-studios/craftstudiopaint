//! A frame of the interface drawn without a window, to a PNG, for checking by eye:
//! `craftstudiopaint --snapshot out.png [WIDTHxHEIGHT] [SCALE] [SCENE]`, the scene one of fresh, drawn,
//! turned, layers, kinds, menu, new, prefs, light, settings, sizes, sliders, tablet, tablet-layers,
//! select, select-settings, select-menu, expand, shrink, lasso, rectangle, ellipse, polyline,
//! selection-tools, fill, fill-other, fill-tools, gradient, gradient-tools, text, text-tools,
//! text-typing, text-lines, text-vertical, font-list, history, save-prompt, large, selection-pen,
//! quick-mask, lasso-fill, bc, hsl, posterize, levels, curve, balance, binarize, gauss, motion,
//! radial, line-width, border, mono, transform, gradient-map, points, editing-vector,
//! curve-ruler, figure-ruler, mask-link, flatten, frames, frame-object, frame-dialog, perspective,
//! perspective-dialog, bezier-ruler, polygon-ruler, magnetic, unsharp, tooltip-tool, tooltip-layer, about,
//! licences (licences-<units> scrolled down), pressure, pressure-check, pressure-graph, shortcuts,
//! shortcuts-palettes, shortcuts-tools, shortcuts-wait, shortcuts-ask,
//! tooltip-edge, wide-58-58 (the tool and slider columns' widths), colour-settings-ink-stepper, simple-layer, simple-hsv, simple-rgb, simple-ask; any of them
//! prefixed `mouse-` (or `mouse` alone) in the mouse sizes, `light-` in the light theme, and before
//! those `app-` (or `app-desk-`, its desktop layout; `app-mobile-`, the phone layout, with the scenes
//! `palette-layer`, `palette-settings`, `palette-wheel`, `palette-menu`, `menu-main`, `menu-file` and `work-only` of
//! its own) as the tablet app shows it.
//! Sizes in interface units; the picture is SCALE pixels per unit (1 by default).

use craftstudiopaint_core::gpu::{Gpu, Renderer, read_texture, wgpu};
use craftstudiopaint_core::ui::{Action, LayoutKind, Palette, ThemeKind};
use craftstudiopaint_core::{Command, LayerAction, Phase, PointerEvent, PointerKind, Session};

use crate::ui::{self, UiState};

pub fn run(args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or("--snapshot needs a file to write")?;
    let (w, h) = args
        .get(1)
        .and_then(|s| s.split_once('x'))
        .and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?)))
        .unwrap_or((1280.0, 800.0));
    let scale: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let scene = args.get(3).map_or("fresh", String::as_str);
    let gpu = Gpu::headless()?;
    // the tablet app's interface, in its own layout or the desktop's
    let (app, scene) = match scene.strip_prefix("app-") {
        Some(rest) => (true, rest),
        None => (false, scene),
    };
    let session = if app { Session::for_app(LayoutKind::Tablet, false) } else { Session::new() };
    let (desk, scene) = match scene.strip_prefix("desk-").filter(|_| app) {
        Some(rest) => (true, rest),
        None => (false, scene),
    };
    let (mobile, scene) = match scene.strip_prefix("mobile-").filter(|_| app) {
        Some(rest) => (true, rest),
        None => (false, scene),
    };
    // the phone as it starts: in the light interface (app-mobile-light-)
    let (light, scene) = match scene.strip_prefix("light-").filter(|_| mobile) {
        Some(rest) => (true, rest),
        None => (false, scene),
    };
    let ctx = egui::Context::default();
    let mut state = UiState::default();
    state.headless = true;
    let (pw, ph) = ((w * scale).round() as u32, (h * scale).round() as u32);
    let input = || {
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))),
            ..Default::default()
        };
        if let Some(v) = raw.viewports.get_mut(&egui::ViewportId::ROOT) {
            v.native_pixels_per_point = Some(scale);
        }
        raw
    };
    // the first frame lays the interface out (and tells the session its screen)
    let mut textures = egui::TexturesDelta::default();
    textures.append(ctx.run_ui(input(), |ui| ui::editor(ui, &session, &mut state)).textures_delta);
    // (in the window as it is now: the desktop layout folds its docks by its width)
    if desk {
        session.with_ui(|ui, e, t| ui.act(e, t, Action::Layout(LayoutKind::Desktop)));
    }
    // the phone layout, its canvas a new one as a new canvas shows (the phone's screen size)
    if mobile {
        session.with_ui(|ui, e, t| ui.act(e, t, Action::Layout(LayoutKind::Mobile)));
    }
    if light {
        session.with_ui(|ui, e, t| ui.act(e, t, Action::Theme(craftstudiopaint_core::ui::theme::ThemeKind::Light)));
    }
    stage(&session, scene, (pw as f32, ph as f32));
    // (a palette or a menu coming up is there)
    session.with_ui(|ui, e, t| {
        ui.frame(e, t);
        ui.settle_fade();
    });
    let mut output = ctx.run_ui(input(), |ui| ui::editor(ui, &session, &mut state));
    textures.append(std::mem::take(&mut output.textures_delta));
    let pixels = picture(&gpu, &session, &ctx, textures, output, (pw, ph))?;
    let file = std::fs::File::create(path).map_err(|e| format!("{path}: {e}"))?;
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), pw, ph);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut writer = png.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&pixels).map_err(|e| e.to_string())?;
    log::info!("snapshot {pw}×{ph} written to {path}");
    Ok(())
}

/// The canvas with the interface of `output` over it, as the window shows them, RGBA.
fn picture(
    gpu: &Gpu,
    session: &Session,
    ctx: &egui::Context,
    mut textures: egui::TexturesDelta,
    output: egui::FullOutput,
    (pw, ph): (u32, u32),
) -> Result<Vec<u8>, String> {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("snapshot"),
        size: wgpu::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut canvas = Renderer::new(&gpu.device, format);
    let canvas_cmds = session.render(&mut canvas, &gpu.device, &gpu.queue, &view, (pw, ph));
    let mut renderer = egui_wgpu::Renderer::new(&gpu.device, format, egui_wgpu::RendererOptions::default());
    for (id, deltas) in &textures.set {
        for delta in deltas {
            renderer.update_texture(&gpu.device, &gpu.queue, *id, delta);
        }
    }
    textures.clear();
    let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
    let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [pw, ph], pixels_per_point: output.pixels_per_point };
    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("snapshot") });
    let uploads = renderer.update_buffers(&gpu.device, &gpu.queue, &mut encoder, &jobs, &screen);
    {
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("snapshot"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
    }
    gpu.queue.submit([canvas_cmds].into_iter().chain(uploads).chain([encoder.finish()]));
    read_texture(gpu, &target, pw, ph)
}

/// Sets the document up for a scene: `drawn` draws a pen stroke pressed harder as it goes and
/// erases across it; `turned` does that, then zooms in, turns and mirrors the view; `layers` does
/// it, then paints an orange layer clipped to it over it, and adds a folder; `kinds` does it, then
/// adds a gradient, a tone, a vector line in the layer colour and a text.
fn stage(session: &Session, scene: &str, screen: (f32, f32)) {
    let act = |a: Action| session.with_ui(|ui, e, t| ui.act(e, t, a));
    let show = |p: Palette| session.with_ui(|ui, e, _| ui.show_palette(e, p));
    // the mouse-sized interface (as on a computer without a touch screen)
    let scene = match scene.strip_prefix("mouse-") {
        Some(rest) => {
            session.set_touch_screen(false);
            rest
        }
        None if scene == "mouse" => {
            session.set_touch_screen(false);
            "fresh"
        }
        None => scene,
    };
    // any scene in the light theme
    let scene = match scene.strip_prefix("light-") {
        Some(rest) => {
            act(Action::Theme(ThemeKind::Light));
            rest
        }
        None => scene,
    };
    // a click (mouse) at (x, y), or a drag on to (x1, y1), screen pixels
    let mouse = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let n = 20;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let phase = match i {
                0 => Phase::Down,
                _ if i == n => Phase::Up,
                _ => Phase::Move,
            };
            session.pointer(PointerEvent::new(
                7,
                phase,
                PointerKind::Mouse,
                x0 + (x1 - x0) * t,
                y0 + (y1 - y0) * t,
                1.0,
                0.0,
                f64::from(t) * 0.3,
            ));
        }
    };
    // a tool by its key, then its sub tool
    let tool = |key: &str, presses: usize, sub: u32| {
        for _ in 0..presses {
            session.key(key.to_owned(), false, false, false);
        }
        session.select_sub_tool(sub);
    };
    match scene {
        "fresh" => return,
        // a palette pulled out to float, a drag's marks over the dock, the material palettes in their
        // three views, Quick Access as shipped and in large tiles
        "float" | "float-mark" | "dock-mark" | "tab-mark" | "materials" | "materials-small" | "materials-details"
        | "quick-access" | "quick-tiles" | "auto-action" | "auto-buttons" | "align" => {
            use craftstudiopaint_core::ui::materials::{MatAction, View};
            use craftstudiopaint_core::ui::{Action as A, Hit, Side};
            let (w, h) = screen;
            let centre = |h: Hit| {
                session.with_ui(|ui, e, t| {
                    ui.frame(e, t);
                    ui.hit_centre(h)
                })
            };
            let ev = |phase: Phase, x: f32, y: f32| {
                session.pointer(PointerEvent::new(7, phase, PointerKind::Mouse, x, y, 1.0, 0.0, 0.0));
            };
            let slider = Hit::Tab { side: Side::Left, col: 1, booth: 1, tab: 1 };
            match scene {
                "float" | "float-mark" | "dock-mark" | "tab-mark" => {
                    let Some((x, y)) = centre(slider) else { return };
                    ev(Phase::Down, x, y);
                    // over the canvas (open room), then over the set's booth: the splitter over it (26 px over
                    // its tab's middle at 150 %), its tab row
                    let set = centre(Hit::Tab { side: Side::Left, col: 1, booth: 2, tab: 0 }).unwrap_or((x, y));
                    let (tx, ty) = match scene {
                        "dock-mark" => (set.0, set.1 - 26.0),
                        "tab-mark" => set,
                        _ => (w * 0.55, h * 0.45),
                    };
                    for k in 1..=10 {
                        let t = k as f32 / 10.0;
                        ev(Phase::Move, x + (tx - x) * t, y + (ty - y) * t);
                    }
                    if scene == "float" {
                        ev(Phase::Up, tx, ty);
                    }
                }
                "materials" | "materials-small" | "materials-details" => {
                    act(A::ShowMaterial(0));
                    let all = craftstudiopaint_core::ui::Hit::MatFolder(0, 0);
                    if let Some((x, y)) = centre(all) {
                        ev(Phase::Down, x, y);
                        ev(Phase::Up, x, y);
                    }
                    let view = match scene {
                        "materials-small" => View::Small,
                        "materials-details" => View::Details,
                        _ => View::Large,
                    };
                    act(A::Material(0, MatAction::View(view)));
                }
                // the Auto Action palette with one unfolded and a command's settings under it, a command
                // chosen; in button mode; the Align/Distribute palette with a layer drawn on
                "auto-action" | "auto-buttons" | "align" => {
                    use craftstudiopaint_core::ui::auto_action::AutoDo;
                    show(if scene == "align" { Palette::AlignDistribute } else { Palette::AutoAction });
                    let presses: &[Hit] = match scene {
                        "auto-action" => &[Hit::AutoOpen(0), Hit::AutoOpen(2), Hit::AutoAsk(2), Hit::AutoRow(1)],
                        _ => &[],
                    };
                    for hit in presses {
                        if let Some((x, y)) = centre(*hit) {
                            ev(Phase::Down, x, y);
                            ev(Phase::Up, x, y);
                        }
                    }
                    if scene == "auto-buttons" {
                        act(A::Auto(AutoDo::Buttons));
                    }
                }
                _ => {
                    show(Palette::QuickAccess);
                    if scene == "quick-tiles" {
                        act(A::Quick(craftstudiopaint_core::ui::quick_access::QuickAction::View(
                            craftstudiopaint_core::ui::quick_access::QaView::TileLarge,
                        )));
                    }
                }
            }
            return;
        }
        // the phone layout's (app-mobile-): its layer palette and Tool Settings popped up, its main
        // menu and its File menu, the bars hidden
        "palette-layer" | "palette-settings" | "palette-wheel" | "palette-quick" | "palette-material"
        | "palette-property" | "palette-set" | "palette-menu" | "menu-main" | "menu-file" | "work-only" => {
            match scene {
                "palette-layer" => act(Action::BarPalette(1)),
                // the layer palette's own menu over it (its menu number, as the core numbers it)
                "palette-menu" => {
                    act(Action::BarPalette(1));
                    session.with_ui(|ui, _, _| ui.open_menu(104));
                }
                "palette-settings" => act(Action::BarPalette(3)),
                "palette-property" => act(Action::BarPalette(2)),
                "palette-set" => act(Action::BarPalette(5)),
                "palette-wheel" => act(Action::BarPalette(4)),
                "palette-quick" => act(Action::BarPalette(0)),
                "palette-material" => act(Action::BarPalette(7)),
                "work-only" => act(Action::WorkOnly),
                _ => act(Action::MainMenu),
            }
            if scene == "menu-file" {
                act(Action::MainMenuRow(4));
            }
            return;
        }
        // Pen Pressure Settings: its first step, its second, the second with a curve in the graph
        "pressure" | "pressure-check" | "pressure-graph" => {
            use craftstudiopaint_core::ui::pen_pressure::PressureAction as P;
            act(Action::PenPressure(P::Open));
            if scene != "pressure" {
                act(Action::PenPressure(P::Reset));
            }
            if scene == "pressure-graph" {
                for a in [P::Graph, P::Lighter, P::Lighter] {
                    act(Action::PenPressure(a));
                }
            }
            return;
        }
        // Shortcut Settings: its first list open at File, the pop-up palettes, the tools, a key waited
        // for, and one that is another command's asked about
        "shortcuts" | "shortcuts-palettes" | "shortcuts-tools" | "shortcuts-wait" | "shortcuts-ask" => {
            use craftstudiopaint_core::ui::shortcut_settings::ShortcutAction as S;
            use craftstudiopaint_core::ui::{ChoiceId, Hit};
            act(Action::Shortcuts(S::Open));
            let click = |h: Hit| {
                let at = session.with_ui(|ui, e, t| {
                    ui.frame(e, t);
                    ui.hit_centre(h)
                });
                if let Some((x, y)) = at {
                    mouse(x, y, x, y);
                }
            };
            let list = match scene {
                "shortcuts-palettes" => 1,
                "shortcuts-tools" => 3,
                _ => 0,
            };
            if list > 0 {
                session.with_ui(|ui, e, t| {
                    ui.open_choice(e, t, ChoiceId::BarSource);
                    ui.pick_popup(e, t, list);
                });
            }
            click(Hit::BarRow(0));
            click(Hit::BarRow(1));
            if matches!(scene, "shortcuts-wait" | "shortcuts-ask") {
                act(Action::Shortcuts(S::Edit));
                session.key("O".to_owned(), true, false, false);
            }
            if scene == "shortcuts-ask" {
                act(Action::Shortcuts(S::Take));
            }
            return;
        }
        // the Intermediate Color palette shown from the Window menu, its second row's last tile taken
        // (picked: as the reference after a tile and then the top left corner were pressed)
        "intermediate" | "intermediate-picked" => {
            act(Action::TogglePalette(Palette::IntermediateColour));
            if scene == "intermediate-picked" {
                session.with_editor(|e| {
                    e.set_colour(craftstudiopaint_core::engine::colour::Rgba::from_rgb_hex(0xCC8080));
                    e.edit_colours(|c, main| {
                        c.blend.chosen = Some((4, 5));
                        c.blend.corners[0] = main.clamped().rgb_hex();
                        true
                    });
                });
            }
            return;
        }
        // the Approximate Color palette shown from the Window menu around #CC8080 (as measured)
        "approximate" => {
            session.with_editor(|e| e.set_colour(craftstudiopaint_core::engine::colour::Rgba::from_rgb_hex(0xCC8080)));
            act(Action::TogglePalette(Palette::ApproximateColour));
            return;
        }
        // the Information palette shown from the Window menu, the pointer over the canvas's pixel
        // (722, 492), the memory and the work time as measured
        "information" => {
            act(Action::TogglePalette(Palette::Information));
            session.set_memory_use(50, 3);
            session.set_work_time(130.0);
            let at = session
                .with_editor(|e| e.to_screen().apply(craftstudiopaint_core::engine::geom::Vec2::new(722.5, 492.5)));
            session.hover(at.x, at.y);
            return;
        }
        // the bottom bar's knobs left of the middle (as measured: 3.6 % and -110.8), the numbers
        // kept to the boxes' right
        "view-low" => {
            session.with_editor(|e| {
                let c = e.view_centre();
                e.zoom_to(0.036, c);
                e.rotate_by(-110.8);
            });
            return;
        }
        // the Tool palette hidden from the Window menu
        "hide-tool" => {
            act(Action::TogglePalette(Palette::Tool));
            return;
        }
        // the layer palette's thumbnails at each size
        "thumbs-none" | "thumbs-smallest" | "thumbs-medium" | "thumbs-large" | "thumbs-largest" => {
            use craftstudiopaint_core::ui::layout::ThumbSize;
            let size = match scene {
                "thumbs-none" => ThumbSize::None,
                "thumbs-smallest" => ThumbSize::Smallest,
                "thumbs-medium" => ThumbSize::Medium,
                "thumbs-large" => ThumbSize::Large,
                _ => ThumbSize::Largest,
            };
            act(Action::ThumbSize(size));
            return;
        }
        "select" | "select-settings" => {
            tool("M", 1, 1);
            mouse(800.0, 364.0, 1400.0, 864.0);
            if scene == "select-settings" {
                show(Palette::ToolSettings);
            }
            return;
        }
        "select-menu" => {
            session.with_ui(|ui, _, _| ui.open_menu(5));
            return;
        }
        "grid-settings" => {
            act(Action::GridSettings);
            return;
        }
        "expand" | "shrink" | "blur" => {
            tool("M", 1, 1);
            mouse(800.0, 364.0, 1400.0, 864.0);
            act(match scene {
                "shrink" => Action::ShrinkSelection,
                "blur" => Action::BlurBorder,
                _ => Action::ExpandSelection,
            });
            return;
        }
        "lasso" | "rectangle" | "ellipse" | "polyline" => {
            let sub = ["lasso", "rectangle", "ellipse", "polyline"].iter().position(|n| *n == scene).unwrap_or(0);
            tool("M", 1, sub as u32);
            show(Palette::ToolSettings);
            return;
        }
        "selection-tools" => {
            tool("M", 1, 0);
            return;
        }
        "fill" | "fill-other" | "fill-tools" => {
            tool("G", 1, if scene == "fill" { 1 } else { 0 });
            if scene != "fill-tools" {
                show(Palette::ToolSettings);
            }
            return;
        }
        "gradient" | "gradient-tools" => {
            tool("G", 2, 0);
            if scene == "gradient" {
                show(Palette::ToolSettings);
            }
            return;
        }
        "text" | "text-tools" | "text-typing" => {
            tool("T", 1, 0);
            if scene == "text" {
                show(Palette::ToolSettings);
            }
            if scene == "text-typing" {
                mouse(1000.0, 564.0, 1000.0, 564.0);
                session.with_editor(|e| e.set_editing_text("Hello"));
            }
            return;
        }
        "menu" => {
            session.with_ui(|ui, _, _| ui.open_menu(0));
            return;
        }
        // a palette brought forward: the colour slider, colour history, sub view, layer property, history
        "show-colour-slider" => {
            show(Palette::ColourSlider);
            return;
        }
        "show-colour-history" => {
            show(Palette::ColourHistory);
            return;
        }
        "show-sub-view" => {
            show(Palette::SubView);
            return;
        }
        // the layer rows' flags, one layer each as the reference was captured: clipped, a draft
        // layer locking its transparency, locked, a layer colour, a reference layer
        m if m.starts_with("layer-flag-") => {
            let flags: &[LayerAction] = match m.trim_start_matches("layer-flag-") {
                "clip" => &[LayerAction::Clip],
                "draft" => &[LayerAction::Draft],
                "lock" => &[LayerAction::Lock],
                "alpha" => &[LayerAction::LockAlpha],
                "colour" => &[LayerAction::LayerColour],
                "ref" => &[LayerAction::Reference],
                "combo" => &[LayerAction::Draft, LayerAction::LockAlpha, LayerAction::LayerColour],
                _ => &[],
            };
            for f in flags {
                session.layer_action(*f);
            }
            return;
        }
        // palette colours: the list open on a plain layer, then a red layer under a green one
        // (the green one also over the canvas)
        "colour-settings" => {
            // another palette colour: the colour settings dialog, from a colour of the list
            session.with_editor(|e| e.set_palette_colour(Some(0x7878FF)));
            session.with_ui(|ui, e, t| {
                ui.open_choice(e, t, craftstudiopaint_core::ui::ChoiceId::LayerPalette);
                ui.pick_popup(e, t, 7);
            });
            return;
        }
        // the colour settings dialog with another round button chosen (S, then L), on a typed colour
        "colour-settings-s" | "colour-settings-l" => {
            let axis = if scene == "colour-settings-s" { 1 } else { 6 };
            session.with_editor(|e| e.set_palette_colour(Some(0x3366CC)));
            session.with_ui(|ui, e, t| {
                ui.open_choice(e, t, craftstudiopaint_core::ui::ChoiceId::LayerPalette);
                ui.pick_popup(e, t, 7);
                ui.act(e, t, craftstudiopaint_core::ui::Action::PickAxis(axis));
            });
            return;
        }
        // the stepper beside H open, on a typed colour
        "colour-settings-stepper" => {
            session.with_editor(|e| e.set_palette_colour(Some(0x3366CC)));
            session.with_ui(|ui, e, t| {
                ui.open_choice(e, t, craftstudiopaint_core::ui::ChoiceId::LayerPalette);
                ui.pick_popup(e, t, 7);
                ui.act(e, t, craftstudiopaint_core::ui::Action::PickStepper(0));
            });
            return;
        }
        // the stepper beside K open, on a typed colour
        "colour-settings-ink-stepper" => {
            session.with_editor(|e| e.set_palette_colour(Some(0x3366CC)));
            session.with_ui(|ui, e, t| {
                ui.open_choice(e, t, craftstudiopaint_core::ui::ChoiceId::LayerPalette);
                ui.pick_popup(e, t, 7);
                let k = craftstudiopaint_core::ui::dialog::PICK_INKS as u8 + 3;
                ui.act(e, t, craftstudiopaint_core::ui::Action::PickStepper(k));
            });
            return;
        }
        // a tooltip: the pointer rested on the pen's slot, on the layer palette's new raster layer
        // button, on the right strip's last icon (the tip moved left to end at the window's edge)
        "tooltip-tool" | "tooltip-layer" | "tooltip-edge" => {
            use craftstudiopaint_core::ui::{Action as A, Hit};
            let at = session.with_ui(|ui, e, t| {
                ui.frame(e, t);
                match scene {
                    "tooltip-tool" => ui.hit_centre(Hit::Tool(1)),
                    "tooltip-layer" => ui.hit_centre(Hit::Act(A::Layer(LayerAction::NewLayer))),
                    _ => (0..4u8).rev().find_map(|col| {
                        let side = craftstudiopaint_core::ui::Side::Right;
                        ui.hit_centre(Hit::StripIcon { side, col, booth: 0, tab: 0 })
                    }),
                }
            });
            if let Some((x, y)) = at {
                session.hover(x, y);
                std::thread::sleep(std::time::Duration::from_millis(1100));
            }
            return;
        }
        // under HLS, on a typed colour
        "colour-settings-hls" => {
            session.with_editor(|e| e.set_palette_colour(Some(0x3366CC)));
            session.with_ui(|ui, e, t| {
                ui.open_choice(e, t, craftstudiopaint_core::ui::ChoiceId::LayerPalette);
                ui.pick_popup(e, t, 7);
                ui.open_choice(e, t, craftstudiopaint_core::ui::ChoiceId::PickHueCircle);
                ui.pick_popup(e, t, 1);
            });
            return;
        }
        // its ways' list open
        "colour-settings-ways" => {
            session.with_ui(|ui, e, t| {
                ui.open_choice(e, t, craftstudiopaint_core::ui::ChoiceId::LayerPalette);
                ui.pick_popup(e, t, 7);
                ui.open_choice(e, t, craftstudiopaint_core::ui::ChoiceId::PickWays);
            });
            return;
        }
        "layer-palette-list" => {
            session.with_ui(|ui, e, t| ui.open_choice(e, t, craftstudiopaint_core::ui::ChoiceId::LayerPalette));
            return;
        }
        "layer-palette" | "layer-palette-canvas" => {
            session.with_editor(|e| e.set_palette_colour(Some(0xFF5A5A)));
            session.layer_action(LayerAction::NewLayer);
            session.with_editor(|e| e.set_palette_colour(Some(0x96FF96)));
            if scene == "layer-palette-canvas" {
                session.layer_action(LayerAction::PaletteOnCanvas);
            }
            return;
        }
        // the Sub View with a test picture (four coloured quarters on a grid, an arrow up): as
        // brought in, fitted, and with its image list open
        "sub-view-picture" | "sub-view-fit" | "sub-view-list" => {
            show(Palette::SubView);
            session.with_ui(|ui, e, t| ui.act(e, t, Action::SubImport));
            let _ = session.take_requests();
            session.add_picture("subview_a.png".to_owned(), quarters_png(1200, 800));
            if scene != "sub-view-picture" {
                session.with_ui(|ui, e, t| ui.act(e, t, Action::SubFit));
            }
            if scene == "sub-view-list" {
                session.with_ui(|ui, e, t| ui.act(e, t, Action::SubList));
            }
            return;
        }
        // Save over a .clip that can't keep a ruler drawn since it was opened: the question
        "save-ask" => {
            let bytes = session.file_bytes(craftstudiopaint_core::ui::FileKind::Clip).unwrap_or_default();
            session.open_file_at("Page.clip".to_owned(), "C:/art/Page.clip".to_owned(), bytes);
            session.with_editor(|e| e.create_perspective(1, false));
            session.with_ui(|ui, e, t| ui.act(e, t, Action::Save));
            return;
        }
        // a file another program changed since it was opened: the question before it is written over
        "changed-ask" => {
            let bytes = session.file_bytes(craftstudiopaint_core::ui::FileKind::Clip).unwrap_or_default();
            session.open_file_at("Page.clip".to_owned(), "C:/art/Page.clip".to_owned(), bytes);
            session.changed_outside(String::new(), Some(1), None);
            return;
        }
        "show-layer-property" => {
            show(Palette::LayerProperty);
            return;
        }
        "show-history" => {
            show(Palette::History);
            return;
        }
        // the showcase's text: a box where the reference's capture has it, its text typed
        "showcase-text" => {
            session.with_ui(|ui, e, t| {
                let slot = craftstudiopaint_core::ui::slot_named("Text");
                ui.take_slot(e, t, slot as u8);
                ui.show_palette(e, Palette::ToolSettings);
            });
            mouse(772.0, 468.0, 1286.0, 628.0);
            session.with_editor(|e| e.set_editing_text("The quick brown fox jumps over the lazy dog again and again"));
            return;
        }
        // each tool palette button taken up: slot-0 .. slot-20
        m if m.starts_with("slot-") => {
            let k = m.trim_start_matches("slot-").parse::<u8>().unwrap_or(0);
            session.with_ui(|ui, e, t| ui.press_tool(e, t, k));
            return;
        }
        // a tool palette button's group: group-<slot>-<group> (the brush's thick paint: group-3-1)
        m if m.starts_with("group-") => {
            let mut parts = m.trim_start_matches("group-").split('-').map(|p| p.parse::<u32>().unwrap_or(0));
            let (k, g) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
            session.with_ui(|ui, e, t| ui.press_tool(e, t, k as u8));
            session.select_group(g);
            return;
        }
        // each menu open: menu-0 (File) .. menu-9 (Help); menu-<k>-<line> with the pointer on that
        // line, its submenu open (menu-7-8: Filter's Sharpen, the separator counted)
        m if m.starts_with("menu-") => {
            let mut parts = m.trim_start_matches("menu-").split('-').map(|p| p.parse::<u8>().unwrap_or(0));
            let k = parts.next().unwrap_or(0);
            let line = parts.next();
            let at = session.with_ui(|ui, e, t| {
                ui.open_menu(k);
                ui.frame(e, t);
                line.and_then(|i| ui.hit_centre(craftstudiopaint_core::ui::Hit::MenuItem(i, None)))
            });
            if let Some((x, y)) = at {
                session.hover(x, y);
            }
            return;
        }
        "new" => {
            act(Action::New);
            return;
        }
        // a drawing's foil window: foil-<k> with the list's finish k, foil-<k>-lit turned to the light;
        // foil-menu the menus down to it; foil-bar its button among the other new layers' on the command
        // bar; foil-sheet and foil-row the phone's (app-mobile-) menu down to New Layer's lines and to its own
        "foil-bar" => {
            let keys = ["newGradientLayer", "newFillLayer", "newFoilLayer", "newToneLayer", "newFrameFolder"];
            session.with_editor(|e| {
                let mut prefs = e.prefs().clone();
                prefs.command_bar = Some(vec![keys.map(str::to_owned).to_vec()]);
                e.set_prefs(prefs);
            });
            return;
        }
        "foil-sheet" | "foil-row" => {
            act(Action::MainMenu);
            for i in [8, 1, 10].into_iter().take(if scene == "foil-row" { 3 } else { 2 }) {
                act(Action::MainMenuRow(i));
            }
            return;
        }
        s if s.starts_with("foil-") => {
            use craftstudiopaint_core::ui::Hit;
            let mut words = s.split('-').skip(1);
            let k = words.next().and_then(|k| k.parse::<usize>().ok());
            let turn = if words.next() == Some("lit") { (0.14, 0.05) } else { (-0.2, 0.1) };
            session.with_ui(|ui, e, _| {
                e.foil_sample();
                if let Some(k) = k {
                    ui.foil_scene(e, 0xD9_A441, k, turn);
                }
            });
            if k.is_none() {
                for hit in [Hit::MenuTitle(4), Hit::MenuItem(1, None), Hit::MenuItem(1, Some(10))] {
                    let at = session.with_ui(|ui, e, t| {
                        ui.frame(e, t);
                        ui.hit_centre(hit)
                    });
                    if let Some((x, y)) = at {
                        mouse(x, y, x, y);
                    }
                }
            }
            return;
        }
        "lapse-export" | "lapse-making" | "lapse-off" => {
            let k = ["lapse-export", "lapse-making"].iter().position(|s| *s == scene).unwrap_or(2) as u8;
            session.with_ui(|ui, _, _| ui.lapse_scene(k));
            return;
        }
        // the phone layout's tool pages (app-mobile-): Select tool, and Edit tool properties over it
        "tool-page" | "tool-properties" => {
            act(Action::ToolPage(1));
            if scene == "tool-properties" {
                act(Action::ToolPage(2));
            }
            return;
        }
        // the phone layout's full pages (app-mobile-): New's forms, its lists and its pop-up slider, each
        // page of Preferences, the export settings and the pages over them, each with -end scrolled down
        s if s.starts_with("new-") && s != "new-anim"
            || s.starts_with("prefs-")
            || s.starts_with("export-")
            || s == "canvas-properties" =>
        {
            use craftstudiopaint_core::ui::{ChoiceId, FieldId, FileKind, Hit, ScrollId, ToggleId};
            let (page, end) = s.strip_suffix("-end").map_or((s, false), |p| (p, true));
            let list = |id: ChoiceId| session.with_ui(|ui, e, t| ui.open_choice(e, t, id));
            // a tap on what takes presses as `hit`
            let tap = |hit: Hit| {
                let at = session.with_ui(|ui, e, t| {
                    ui.frame(e, t);
                    ui.hit_pixels(hit)
                });
                if let Some([x, y, w, h]) = at {
                    let (x, y) = (x + w / 2.0, y + h / 2.0);
                    mouse(x, y, x, y);
                }
            };
            let export = |kind: FileKind| {
                session.with_ui(|ui, e, t| {
                    ui.act(e, t, Action::Export(kind));
                    ui.take_requests();
                    ui.export_chosen(e, "picture", "/picture", kind);
                });
            };
            if page.starts_with("new") {
                act(Action::New);
            }
            match page {
                "new" => {}
                // Create animated illustration ticked, its settings under it
                "new-animated" => {
                    use craftstudiopaint_core::ui::animation::T_ILLUSTRATED;
                    session.with_ui(|ui, e, t| {
                        ui.frame(e, t);
                        ui.scroll_to(ScrollId::Page(0), 1e6);
                    });
                    tap(Hit::Toggle(ToggleId::Anim(T_ILLUSTRATED)));
                }
                "new-comic" => act(Action::Story(craftstudiopaint_core::ui::story::StoryAction::Kind(2))),
                "new-anim" => act(Action::Anim(craftstudiopaint_core::ui::animation::AnimAction::NewKind(5))),
                "new-list" => list(ChoiceId::NewPreset),
                "new-kinds" => list(ChoiceId::NewKinds),
                "new-width" => tap(Hit::Toggle(ToggleId::PageSlider(FieldId::DialogWidth))),
                "new-presets" => tap(Hit::Toggle(ToggleId::NewPreset(0))),
                "canvas-properties" => act(Action::CanvasProperties),
                "prefs-list" => {
                    act(Action::Preferences);
                    list(ChoiceId::PrefsPage);
                }
                "export-webp" => export(FileKind::Webp),
                "export-jpeg" => export(FileKind::Jpeg),
                "export-watermark" | "export-colour" => {
                    export(FileKind::Png);
                    // (the watermark ticked, then its settings)
                    let presses: &[u8] = if page == "export-colour" { &[70] } else { &[60, 61] };
                    for k in presses {
                        session.with_ui(|ui, e, t| {
                            ui.frame(e, t);
                            ui.scroll_to(ScrollId::Page(0), 1e6);
                        });
                        tap(Hit::Toggle(ToggleId::Export(*k)));
                    }
                }
                _ => {
                    act(Action::Preferences);
                    let n = page.strip_prefix("prefs-").and_then(|n| n.parse().ok()).unwrap_or(0);
                    act(Action::PreferencesPage(n));
                }
            }
            if end {
                session.with_ui(|ui, e, t| {
                    ui.frame(e, t);
                    for k in [0, 1] {
                        ui.scroll_to(ScrollId::Page(k), 1e6);
                    }
                });
            }
            return;
        }
        // a layer moved by its keys, the object tool in hand, its first key chosen half way to the next
        // (`anim-keys-edit`: being drawn on, the others faint)
        "anim-keys" | "anim-keys-edit" => {
            use craftstudiopaint_core::engine::animation::Channel;
            use craftstudiopaint_core::engine::document::LayerKind;
            use craftstudiopaint_core::ui::animation::AnimAction as A;
            session.with_editor(|e| {
                let mut doc = craftstudiopaint_core::editor::animating::AnimationWork::default().document();
                let top = doc.layers.last().map(|l| l.id);
                let cel = doc.layers.last().and_then(|l| l.children.first()).map_or(0, |l| l.id);
                let ball = doc.add_above(top, LayerKind::Raster);
                // a striped ball, and a beam on cel 1 that stays
                for (id, name) in [(ball, "Ball"), (cel, "1")] {
                    let Some(l) = doc.layer_mut(id) else { continue };
                    l.name = name.to_owned();
                    for y in 0..648u32 {
                        for x in 0..864u32 {
                            let (dx, dy) = (x as f32 - 200.0, y as f32 - 400.0);
                            let ink = match (id == ball, dx.hypot(dy) < 60.0, dx.abs() < 14.0) {
                                (true, true, true) => [250, 240, 200, 255],
                                (true, true, false) => [214, 64, 48, 255],
                                (false, ..) if (470..490).contains(&y) => [120, 190, 110, 255],
                                _ => continue,
                            };
                            l.pixels.set_pixel(x, y, ink);
                        }
                    }
                }
                e.replace_document(doc);
                e.select_layer(ball);
                e.toggle_keyframes();
                e.add_keyframe();
                e.go_to_frame(16);
                for (c, v) in [(Channel::PlaceX, 660.0), (Channel::PlaceY, 120.0), (Channel::Turn, 40.0)] {
                    e.set_key_number(c, v);
                }
                e.set_key_opacity(0.8);
                if scene == "anim-keys" {
                    e.go_to_frame(8);
                }
            });
            act(Action::Anim(A::TimelinePalette));
            session.with_ui(|ui, e, t| {
                ui.take_slot(e, t, craftstudiopaint_core::ui::operation_slot() as u8);
                ui.show_palette(e, Palette::ToolSettings);
                ui.choose_key(Some((e.layer(), 0)));
            });
            session.with_editor(|e| e.fit());
            if scene == "anim-keys-edit" {
                act(Action::Anim(A::EditKeyed));
            }
            return;
        }
        // a timeline added to an ordinary picture, with two cels, each drawn on
        "anim-added" => {
            use craftstudiopaint_core::ui::animation::AnimAction as A;
            act(Action::Anim(A::NewTimelineDialog));
            act(Action::DialogOk);
            for k in 0..2 {
                act(Action::Anim(A::NewCel));
                let (x, y) = (screen.0 * (0.3 + 0.2 * k as f32), screen.1 * 0.4);
                mouse(x, y, x + screen.0 * 0.2, y + screen.1 * 0.08);
            }
            // (the phone's goes away as the canvas is pressed)
            session.with_ui(|ui, e, _| ui.show_palette(e, Palette::Timeline));
            return;
        }
        // an animation work: New with the animation kind (its dialog left open for `new-anim`), three
        // cels at frames 1, 3 and 6, the Timeline palette shown; its dialogs open for `anim-*`
        "new-anim" | "anim" | "anim-settings" | "anim-fps" | "anim-new-timeline" | "anim-menu" => {
            use craftstudiopaint_core::ui::animation::AnimAction as A;
            act(Action::New);
            act(Action::Anim(A::NewKind(5)));
            if scene == "new-anim" {
                return;
            }
            act(Action::DialogOk);
            act(Action::Anim(A::TimelinePalette));
            session.with_editor(|e| {
                e.go_to_frame(2);
                e.new_animation_cel();
                e.go_to_frame(5);
                e.new_animation_cel();
                e.go_to_frame(2);
            });
            match scene {
                "anim-settings" => act(Action::Anim(A::SettingsDialog)),
                "anim-fps" => act(Action::Anim(A::FrameRateDialog)),
                "anim-new-timeline" => act(Action::Anim(A::NewTimelineDialog)),
                "anim-menu" => session.with_ui(|ui, _, _| ui.open_menu(3)),
                _ => {}
            }
            return;
        }
        "prefs" => {
            act(Action::Preferences);
            return;
        }
        // About, and its Licenses page (licences-<units> scrolled down)
        "about" => {
            act(Action::About);
            return;
        }
        m if m.starts_with("licences") => {
            let top = m.trim_start_matches("licences").trim_start_matches('-').parse::<f32>().unwrap_or(0.0);
            act(Action::About);
            act(Action::Licences);
            session.with_ui(|ui, _, _| ui.scroll_to(craftstudiopaint_core::ui::hits::ScrollId::Licences, top));
            return;
        }
        // a Preferences page: prefs-<page> (prefs-1 the tablet's), scrolled down: prefs-<page>-<units>
        m if m.starts_with("prefs-") => {
            let mut parts = m.trim_start_matches("prefs-").split('-').map(|p| p.parse::<f32>().unwrap_or(0.0));
            let (page, top) = (parts.next().unwrap_or(0.0), parts.next().unwrap_or(0.0));
            act(Action::Preferences);
            act(Action::PreferencesPage(page as u8));
            session.with_ui(|ui, _, _| ui.scroll_to(craftstudiopaint_core::ui::hits::ScrollId::Preferences, top));
            return;
        }
        "tablet" => {
            act(Action::Layout(LayoutKind::Tablet));
            return;
        }
        // Simple Mode with its layer settings card, its colour card's sliders (HSV or RGB) or its
        // question before Studio Mode
        "simple-layer" | "simple-hsv" | "simple-rgb" | "simple-ask" => {
            use craftstudiopaint_core::ui::Hit;
            act(Action::SimpleMode(true));
            match scene {
                "simple-layer" => {
                    let layer = session.with_editor(|e| e.layer());
                    let at = session.with_ui(|ui, e, t| {
                        ui.frame(e, t);
                        ui.hit_centre(Hit::LayerRow(layer))
                    });
                    if let Some((x, y)) = at {
                        mouse(x, y, x, y);
                    }
                }
                "simple-ask" => act(Action::SimpleSwitch),
                _ => {
                    act(Action::SimpleColour(0));
                    act(Action::SimpleColourTab(1));
                    act(Action::SimpleRgb(scene == "simple-rgb"));
                }
            }
            return;
        }
        // the phone's Simple Mode (app-mobile-simple-phone-), its bar's button pressed (4 the layers) or its
        // menu, its New canvas page, its question before Studio Mode or its colour sliders; -main nothing
        s if s.starts_with("simple-phone-") => {
            act(Action::SimpleMode(true));
            match s.trim_start_matches("simple-phone-") {
                "menu" => act(Action::SimpleMenu),
                "start" => act(Action::SimpleStart),
                "ask" => act(Action::SimpleSwitch),
                "sliders" => {
                    act(Action::SimpleFoot(3));
                    act(Action::SimpleColourTab(1));
                }
                "filters" => act(Action::SimpleFilters),
                "card" => {
                    act(Action::SimpleFoot(4));
                    let layer = session.with_editor(|e| e.layer());
                    let at = session.with_ui(|ui, e, t| {
                        ui.frame(e, t);
                        ui.hit_centre(craftstudiopaint_core::ui::Hit::LayerRow(layer))
                    });
                    if let Some((x, y)) = at {
                        mouse(x, y, x, y);
                    }
                }
                n => {
                    if let Ok(i) = n.parse::<u8>() {
                        act(Action::SimpleFoot(i));
                    }
                }
            }
            return;
        }
        "selection-pen" => {
            tool("M", 1, 4);
            show(Palette::ToolSettings);
            mouse(700.0, 400.0, 1200.0, 500.0);
            return;
        }
        "quick-mask" => {
            tool("M", 1, 1);
            mouse(800.0, 364.0, 1400.0, 864.0);
            act(Action::QuickMask);
            return;
        }
        "lasso-fill" => {
            tool("G", 1, 2);
            show(Palette::ToolSettings);
            return;
        }
        "large" => {
            session.with_ui(|ui, e, _| ui.set_scaling(e, craftstudiopaint_core::Scaling::Large));
            return;
        }
        "text-lines" | "text-vertical" => {
            tool("T", 1, 0);
            show(Palette::ToolSettings);
            if scene == "text-vertical" {
                // the text direction's second button
                session.set_property(craftstudiopaint_core::panels::TEXT_DIRECTION, 1.0);
            }
            mouse(1000.0, 464.0, 1000.0, 464.0);
            session.with_editor(|e| e.set_editing_text("Ab\nCdefgh"));
            return;
        }
        "font-list" => {
            session.use_font_folders(craftstudiopaint_core::system_font_folders());
            tool("T", 1, 0);
            show(Palette::ToolSettings);
            session.with_ui(|ui, e, t| {
                ui.open_choice(
                    e,
                    t,
                    craftstudiopaint_core::ui::ChoiceId::Prop(craftstudiopaint_core::panels::TEXT_FONT),
                )
            });
            return;
        }
        _ => {}
    }
    let (w, h) = screen;
    let stroke = |x0: f32, y0: f32, x1: f32, y1: f32, p0: f32, p1: f32| {
        let n = 40;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let phase = match i {
                0 => Phase::Down,
                _ if i == n => Phase::Up,
                _ => Phase::Move,
            };
            session.pointer(PointerEvent::new(
                1,
                phase,
                PointerKind::Pen,
                x0 + (x1 - x0) * t,
                y0 + (y1 - y0) * t,
                p0 + (p1 - p0) * t,
                0.0,
                f64::from(t),
            ));
        }
    };
    session.command(Command::Pen);
    session.set_brush_size(60.0);
    stroke(w * 0.3, h * 0.35, w * 0.7, h * 0.45, 0.05, 1.0);
    session.command(Command::Eraser);
    stroke(w * 0.5, h * 0.25, w * 0.5, h * 0.6, 1.0, 1.0);
    session.command(Command::Pen);
    if scene == "turned" {
        session.command(Command::ZoomIn);
        session.command(Command::RotateRight);
        session.command(Command::RotateRight);
        session.command(Command::FlipHorizontal);
    }
    if scene == "layers" {
        session.layer_action(LayerAction::NewLayer);
        session.set_colour(0xE07020);
        session.set_brush_size(120.0);
        stroke(w * 0.25, h * 0.4, w * 0.75, h * 0.4, 1.0, 1.0);
        session.layer_action(LayerAction::Clip);
        session.layer_action(LayerAction::NewFolder);
    }
    match scene {
        "light" => act(Action::Theme(ThemeKind::Light)),
        "hide-palettes" => act(Action::HidePalettes),
        // the window's own title bar (Windows), then Shift+Tab once and twice
        "title-bar" => session.set_own_title_bar(true),
        "hide-title" | "hide-title-menu" => {
            session.set_own_title_bar(true);
            act(Action::HideTitleBar);
            if scene == "hide-title-menu" {
                act(Action::HideTitleBar);
            }
        }
        "always-tabs" => act(Action::AlwaysTabs),
        // the colour slider's other pages and the colour wheel's triangle, on a colour
        "slider-hsv" | "slider-cmyk" | "slider-lab" => {
            show(Palette::ColourSlider);
            // the measured captures' colours: black, and a grey for L*a*b*
            if scene == "slider-lab" {
                session.set_colour(0x8C8782);
            }
            let page = match scene {
                "slider-hsv" => craftstudiopaint_core::ui::SliderPage::Hsv,
                "slider-cmyk" => craftstudiopaint_core::ui::SliderPage::Cmyk,
                _ => craftstudiopaint_core::ui::SliderPage::Lab,
            };
            act(Action::SliderPage(page));
        }
        "slider-menu" => {
            show(Palette::ColourSlider);
            session.with_ui(|ui, e, t| ui.open_choice(e, t, craftstudiopaint_core::ui::ChoiceId::SliderPage));
        }
        "wheel-hls" => {
            session.set_colour(0xFF3264);
            act(Action::WheelSpace);
        }
        "no-command-bar" => act(Action::CommandBar),
        "settings" => show(Palette::ToolSettings),
        "sizes" => show(Palette::BrushSize),
        // the tool and tool slider columns widened (`wide-58-58`, `wide-168-168`: units), Brush Size shown
        m if m.starts_with("wide-") => {
            show(Palette::BrushSize);
            let widths = m.split('-').skip(1).filter_map(|w| w.parse::<f32>().ok());
            for (p, w) in [Palette::Tool, Palette::ToolSlider].into_iter().zip(widths) {
                session.with_ui(|ui, e, _| ui.widen(e, p, w));
            }
        }
        "sliders" => show(Palette::ColourSlider),
        "tablet-layers" => {
            act(Action::Layout(LayoutKind::Tablet));
            show(Palette::Layer);
        }
        _ => {}
    }
    if scene == "history" {
        // a few steps more, the last undone, the History palette in front
        session.layer_action(LayerAction::NewLayer);
        session.layer_action(LayerAction::NewFolder);
        session.undo();
        show(Palette::History);
    }
    if scene == "save-prompt" {
        act(Action::New);
    }
    {
        use craftstudiopaint_core::ui::adjust::AdjustKind;
        let kind = match scene {
            "bc" => Some(AdjustKind::BrightnessContrast),
            "hsl" => Some(AdjustKind::HueSaturation),
            "posterize" => Some(AdjustKind::Posterize),
            "levels" => Some(AdjustKind::Levels),
            "curve" => Some(AdjustKind::ToneCurve),
            "balance" => Some(AdjustKind::ColourBalance),
            "binarize" => Some(AdjustKind::Binarize),
            "gauss" => Some(AdjustKind::Gaussian),
            "motion" => Some(AdjustKind::Motion),
            "radial" => Some(AdjustKind::Radial),
            "line-width" => Some(AdjustKind::LineWidth),
            _ => None,
        };
        if let Some(k) = kind {
            act(Action::Adjust(k));
        }
        if scene == "gradient-map" {
            // a gradient map layer's dialog over the drawing, one of our gradients taken
            act(Action::NewCorrection(AdjustKind::GradientMap));
            act(Action::MapPreset(0));
        }
    }
    if scene == "transform" {
        // the drawing turned 30 degrees and a little bigger, waiting to be kept
        act(Action::Transform(0));
        session.with_editor(|e| {
            e.transform_set(|p, _, _| {
                p.angle = 30.0;
                p.scale = (1.14, 1.14);
            })
        });
        show(Palette::ToolSettings);
    }
    if scene == "free-transform" {
        // the drawing with its top left corner pulled in, as measured
        act(Action::Transform(3));
        session.with_editor(|e| {
            e.transform_set(|p, _, _| {
                if let Some(q) = p.quad.as_mut() {
                    q[0] = q[0] + craftstudiopaint_core::engine::geom::Vec2::new(60.0, 40.0);
                }
            })
        });
        show(Palette::ToolSettings);
    }
    if scene == "advanced" || scene == "advanced-texture" {
        // the advanced tool settings over the window (the pencil's brush size, or its texture)
        show(Palette::ToolSettings);
        act(Action::Advanced);
        if scene == "advanced-texture" {
            session.with_ui(|ui, _, _| ui.show_advanced_category(8));
        }
    }
    if scene == "dynamics" {
        // the pencil's brush size dynamics, over its tool settings
        show(Palette::ToolSettings);
        session.with_ui(|ui, _, _| ui.show_dynamics(craftstudiopaint_core::engine::subtool::item::SIZE));
    }
    if scene == "mesh" {
        // a mesh transformation with one point pulled down and right
        act(Action::Transform(7));
        session.with_editor(|e| {
            if let Some((cols, _, pts)) = e.transform_mesh_screen()
                && let Some(p) = pts.get(cols + 1)
            {
                let p = *p;
                e.stroke_begin(p, craftstudiopaint_core::PenState::new(1.0, 0.0));
                e.stroke_to(
                    p + craftstudiopaint_core::engine::geom::Vec2::new(60.0, 40.0),
                    craftstudiopaint_core::PenState::new(1.0, 0.1),
                );
                e.stroke_end();
            }
        });
        show(Palette::ToolSettings);
    }
    if scene == "tool-props" || scene == "delete-tool" {
        act(if scene == "delete-tool" { Action::AskDelete } else { Action::DuplicateSubTool });
    }
    if scene == "rulers" {
        // a straight ruler and a symmetry ruler, a stroke along the first and one mirrored
        session.with_editor(|e| {
            use craftstudiopaint_core::engine::geom::Vec2;
            let c = e.view_centre();
            e.ruler_begin(c + Vec2::new(-300.0, -150.0), 0);
            e.ruler_to(c + Vec2::new(300.0, -100.0));
            e.ruler_end();
            e.ruler_begin(c + Vec2::new(0.0, -50.0), 7);
            e.ruler_to(c + Vec2::new(0.0, 250.0));
            e.ruler_end();
        });
    }
    if scene == "border" || scene == "mono" {
        // the stroke's border, black, 3 px; black and white for "mono"
        session.layer_action(LayerAction::Border);
        session.with_editor(|e| {
            e.set_border_colour(craftstudiopaint_core::engine::colour::Rgba::BLACK);
            if scene == "mono" {
                e.set_expression(craftstudiopaint_core::engine::fills::Expression::from_index(2));
            }
        });
        show(Palette::LayerProperty);
    }
    if scene == "merge" {
        // a second layer with a stroke, both selected (Ctrl and a press on the first's row)
        session.layer_action(LayerAction::NewLayer);
        session.set_colour(0xFF3264);
        stroke(w * 0.45, h * 0.2, w * 0.5, h * 0.7, 1.0, 1.0);
        session.with_editor(|e| {
            if let Some(first) = e.document().layers.first().map(|l| l.id) {
                e.toggle_selected(first);
            }
        });
    }
    if scene == "mask" {
        // a mask hiding a band across the stroke, the masked area shown
        session.layer_action(LayerAction::Mask);
        session.command(Command::Eraser);
        stroke(w * 0.3, h * 0.42, w * 0.72, h * 0.42, 1.0, 1.0);
        session.command(Command::Pen);
        session.with_editor(|e| e.set_show_mask_area(true));
    }
    if scene == "object" {
        // a vector line drawn slowly, picked with the object tool, a point of it pressed
        session.layer_action(LayerAction::NewVector);
        session.set_brush_size(10.0);
        stroke(w * 0.25, h * 0.6, w * 0.65, h * 0.5, 1.0, 1.0);
        session.with_ui(|ui, e, t| {
            let slot = craftstudiopaint_core::ui::operation_slot();
            ui.take_slot(e, t, slot as u8);
            ui.show_palette(e, Palette::ToolSettings);
            use craftstudiopaint_core::engine::geom::Vec2;
            let p = Vec2::new(w * 0.45, h * 0.55);
            e.object_press(p);
            e.object_release();
            if let Some(q) = e.object_frame().and_then(|f| f.points.get(f.points.len() / 3).copied()) {
                e.object_press(q);
                e.object_release();
            }
        });
    }
    if scene == "colour-set" || scene == "colour-history" || scene == "colour-sets" {
        // colours drawn with (the history), a tile chosen, or the sets' dialog
        session.with_editor(|e| {
            for c in [0xFF3264, 0x2D6EDC, 0x000000] {
                e.edit_colours(|cs, _| cs.record(craftstudiopaint_core::engine::colour::Rgba::from_rgb_hex(c)));
            }
            e.edit_colours(|cs, _| cs.choose(10).is_some());
        });
        match scene {
            "colour-history" => show(Palette::ColourHistory),
            "colour-sets" => act(Action::ColourSetsDialog),
            _ => show(Palette::ColourSet),
        }
    }
    if scene == "folder-drag" {
        // a layer dragged onto a folder's row
        session.layer_action(LayerAction::NewLayer);
        session.layer_action(LayerAction::NewFolder);
        session.with_ui(|ui, e, _| {
            let rows = e.document().listed().iter().map(|(_, l)| l.id).collect::<Vec<_>>();
            if let (Some(&folder), Some(&moving)) = (rows.first(), rows.get(1)) {
                let _ = folder;
                ui.show_layer_drag(moving, 0.0);
            }
        });
    }
    if scene == "points" || scene == "editing-vector" {
        // two vector lines; the control point tool over the first (its points shown), or both
        // picked with the object tool (Shift adds the second)
        session.layer_action(LayerAction::NewVector);
        session.set_brush_size(10.0);
        stroke(w * 0.25, h * 0.6, w * 0.65, h * 0.5, 1.0, 1.0);
        stroke(w * 0.3, h * 0.75, w * 0.6, h * 0.8, 1.0, 1.0);
        session.with_ui(|ui, e, t| {
            use craftstudiopaint_core::engine::geom::Vec2;
            let first = Vec2::new(w * 0.45, h * 0.55);
            if scene == "points" {
                let slot = craftstudiopaint_core::ui::slot_named("Correct line");
                ui.take_slot(e, t, slot as u8);
                ui.show_palette(e, Palette::ToolSettings);
                ui.hover(e, first.x, first.y);
            } else {
                let slot = craftstudiopaint_core::ui::operation_slot();
                ui.take_slot(e, t, slot as u8);
                ui.show_palette(e, Palette::ToolSettings);
                e.object_press(first);
                e.object_release();
                e.set_object_select_mode(1);
                e.object_press(Vec2::new(w * 0.45, h * 0.775));
                e.set_object_select_mode(0);
            }
        });
    }
    if scene == "curve-ruler" || scene == "figure-ruler" {
        // a curve ruler through four points, or an ellipse figure ruler turned a little, and a
        // stroke along it
        session.with_ui(|ui, e, t| {
            let slot = craftstudiopaint_core::ui::slot_named("Ruler");
            ui.take_slot(e, t, slot as u8);
            ui.take_sub_tool(e, t, if scene == "curve-ruler" { 1 } else { 2 });
        });
        session.with_editor(|e| {
            use craftstudiopaint_core::engine::geom::Vec2;
            let c = e.view_centre();
            if scene == "curve-ruler" {
                for (x, y) in [(-300.0, -50.0), (-100.0, 100.0), (100.0, -50.0), (300.0, 100.0), (300.5, 100.0)] {
                    e.ruler_begin(c + Vec2::new(x, y), 1);
                    e.ruler_end();
                }
                let pts: Vec<Vec2> =
                    (0..=20).map(|k| c + Vec2::new(-280.0 + 9.0 * k as f32, -10.0 + 4.0 * k as f32)).collect();
                if let Some(first) = pts.first() {
                    e.stroke_begin(*first, craftstudiopaint_core::PenState::new(1.0, 0.0));
                }
                for (k, p) in pts.iter().enumerate() {
                    e.stroke_to(*p, craftstudiopaint_core::PenState::new(1.0, k as f64 * 0.01));
                }
                e.stroke_end();
            } else {
                e.ruler_begin(c + Vec2::new(-150.0, -120.0), 2);
                e.ruler_to(c + Vec2::new(150.0, 120.0));
                e.ruler_end();
                e.hover_at(Some(c + Vec2::new(150.0, 150.0)));
            }
        });
        show(Palette::ToolSettings);
    }
    if scene == "mask-link" || scene == "flatten" {
        // a second layer with a mask unlinked; or everything flattened (no paper row)
        session.layer_action(LayerAction::NewLayer);
        session.set_colour(0xFF3264);
        stroke(w * 0.45, h * 0.2, w * 0.5, h * 0.7, 1.0, 1.0);
        session.layer_action(LayerAction::Mask);
        session.layer_action(LayerAction::MaskLink);
        if scene == "flatten" {
            session.layer_action(LayerAction::Flatten);
        }
    }
    if scene == "frames" || scene == "frame-object" {
        // a rectangle frame divided across and then down its lower half, a stroke over it
        // clipped to the frames; or the frame folder chosen with the object tool
        session.with_ui(|ui, e, t| {
            use craftstudiopaint_core::engine::geom::Vec2;
            let slot = craftstudiopaint_core::ui::slot_named("Comic");
            ui.take_slot(e, t, slot as u8);
            ui.show_palette(e, Palette::ToolSettings);
            let c = e.view_centre();
            let drag = |e: &mut craftstudiopaint_core::Editor, sub: u8, a: Vec2, b: Vec2| {
                e.frame_begin(a, sub);
                e.frame_to(b);
                e.frame_release();
            };
            drag(e, 0, c + Vec2::new(-330.0, -220.0), c + Vec2::new(330.0, 220.0));
            drag(e, 3, c + Vec2::new(-400.0, 10.0), c + Vec2::new(400.0, 10.0));
            drag(e, 3, c + Vec2::new(0.0, 0.0), c + Vec2::new(0.0, 300.0));
        });
        session.with_editor(|e| {
            use craftstudiopaint_core::engine::geom::Vec2;
            let c = e.view_centre();
            // the frame folder's raster layer: the one under the frames' folder
            if let Some(inner) = e.document().layers.last().and_then(|l| l.children.last()).map(|l| l.id) {
                e.select_layer(inner);
            }
            e.stroke_begin(c + Vec2::new(-420.0, -100.0), craftstudiopaint_core::PenState::new(1.0, 0.0));
            for k in 1..=40 {
                let t = k as f32 / 40.0;
                e.stroke_to(
                    c + Vec2::new(-420.0 + 840.0 * t, -100.0 + 40.0 * t),
                    craftstudiopaint_core::PenState::new(1.0, k as f64 * 0.01),
                );
            }
            e.stroke_end();
        });
        if scene == "frame-object" {
            session.with_ui(|ui, e, t| {
                if let Some(folder) = e.document().layers.last().map(|l| l.id) {
                    e.select_layer(folder);
                }
                let slot = craftstudiopaint_core::ui::operation_slot();
                ui.take_slot(e, t, slot as u8);
                ui.show_palette(e, Palette::ToolSettings);
            });
        }
    }
    if scene == "frame-dialog" {
        act(Action::NewFrameFolder);
    }
    if matches!(scene, "3d" | "3d-camera" | "3d-list") {
        // a 3D layer of our primitives, the object tool in hand, the cube picked with its
        // manipulator; or the same seen from the high-angle preset; or with the object list open
        use craftstudiopaint_core::engine::scene3d::{Primitive, V3};
        for (p, at) in [
            (Primitive::Prism, V3::new(-130.0, 0.0, -40.0)),
            (Primitive::Sphere, V3::new(130.0, 0.0, -20.0)),
            (Primitive::Pyramid, V3::new(0.0, 0.0, -200.0)),
            (Primitive::Cube, V3::new(0.0, 0.0, 60.0)),
        ] {
            act(Action::AddPrimitive(p));
            session.with_editor(|e| e.set_picked_position(at));
        }
        session.with_ui(|ui, e, t| {
            if scene == "3d-camera" {
                e.camera_preset(6);
            }
            let slot = craftstudiopaint_core::ui::operation_slot();
            ui.take_slot(e, t, slot as u8);
            if scene == "3d-list" {
                e.scene_tools_mut().open = 0b1_0110;
                ui.act(e, t, Action::Advanced);
            }
        });
    }
    if scene == "perspective" || scene == "perspective-dialog" {
        // a one-point perspective ruler and strokes along its ways, or the dialog
        if scene == "perspective-dialog" {
            act(Action::NewPerspectiveRuler);
        } else {
            session.with_editor(|e| {
                use craftstudiopaint_core::engine::geom::Vec2;
                e.create_perspective(1, true);
                let c = e.view_centre();
                for (a, b) in [
                    ((-300.0, -200.0), (-150.0, -95.0)),
                    ((-350.0, 150.0), (-100.0, 160.0)),
                    ((150.0, 40.0), (160.0, 260.0)),
                ] {
                    let (a, b) = (c + Vec2::new(a.0, a.1), c + Vec2::new(b.0, b.1));
                    e.stroke_begin(a, craftstudiopaint_core::PenState::new(1.0, 0.0));
                    for k in 1..=20 {
                        e.stroke_to(
                            a.lerp(b, k as f32 / 20.0),
                            craftstudiopaint_core::PenState::new(1.0, k as f64 * 0.01),
                        );
                    }
                    e.stroke_end();
                }
            });
        }
    }
    if scene == "bezier-ruler" || scene == "polygon-ruler" {
        // a cubic Bézier curve ruler being made (two anchors with their handles), or a hexagon
        // figure ruler dragged out
        session.with_ui(|ui, e, t| {
            let slot = craftstudiopaint_core::ui::slot_named("Ruler");
            ui.take_slot(e, t, slot as u8);
            ui.take_sub_tool(e, t, if scene == "bezier-ruler" { 1 } else { 2 });
            ui.show_palette(e, Palette::ToolSettings);
        });
        session.with_editor(|e| {
            use craftstudiopaint_core::engine::geom::Vec2;
            let c = e.view_centre();
            let mut shapes = e.ruler_shapes();
            if scene == "bezier-ruler" {
                shapes.curve = 3;
                e.set_ruler_shapes(shapes);
                for (a, h) in [((-300.0, 0.0), (-200.0, -80.0)), ((100.0, 100.0), (200.0, 180.0))] {
                    e.ruler_begin(c + Vec2::new(a.0, a.1), 1);
                    e.ruler_to(c + Vec2::new(h.0, h.1));
                    e.ruler_end();
                }
                e.hover_at(Some(c + Vec2::new(300.0, 0.0)));
            } else {
                shapes.figure = 2;
                e.set_ruler_shapes(shapes);
                e.ruler_begin(c + Vec2::new(-150.0, -150.0), 2);
                e.ruler_to(c + Vec2::new(150.0, 150.0));
                e.ruler_end();
                e.ruler_begin(c + Vec2::new(150.0, 150.0), 2);
                e.ruler_end();
            }
        });
    }
    if scene == "magnetic" {
        // a vector line and the magnetic lasso's presses snapped onto it, two more under it
        session.layer_action(LayerAction::NewVector);
        session.set_brush_size(10.0);
        stroke(w * 0.25, h * 0.45, w * 0.75, h * 0.45, 1.0, 1.0);
        session.with_ui(|ui, e, t| {
            use craftstudiopaint_core::engine::geom::Vec2;
            let slot = craftstudiopaint_core::ui::slot_named("Selection area");
            ui.take_slot(e, t, slot as u8);
            let n = e.tools().group().map_or(1, |g| g.sub_tools.len());
            ui.take_sub_tool(e, t, n.saturating_sub(1) as u8);
            ui.show_palette(e, Palette::ToolSettings);
            for (k, (x, y)) in [(0.35, 0.42), (0.65, 0.42), (0.65, 0.75)].into_iter().enumerate() {
                let p = Vec2::new(w * x, h * y);
                e.stroke_begin(p, craftstudiopaint_core::PenState::new(1.0, k as f64));
                e.stroke_end();
            }
            e.hover_at(Some(Vec2::new(w * 0.35, h * 0.75)));
        });
    }
    if scene == "unsharp" {
        act(Action::Adjust(craftstudiopaint_core::ui::adjust::AdjustKind::UnsharpMask));
    }
    if scene == "edit-menu" {
        session.with_ui(|ui, _, _| ui.open_menu(1));
    }
    if scene == "layer-menu" {
        session.with_ui(|ui, _, _| ui.open_menu(4));
    }
    if scene == "paste" {
        // a zigzag, a part of it selected, copied and pasted twice (measured: "Layer 1 Copy",
        // "Layer 1 Copy 2" above the chosen layer, the selection kept)
        stroke(w * 0.3, h * 0.3, w * 0.4, h * 0.6, 1.0, 1.0);
        stroke(w * 0.4, h * 0.6, w * 0.5, h * 0.3, 1.0, 1.0);
        tool("M", 1, 1);
        mouse(w * 0.33, h * 0.25, w * 0.45, h * 0.65);
        session.with_editor(|e| {
            e.copy();
            e.paste(false);
            e.paste(false);
            e.duplicate_layer();
        });
    }
    if scene == "auto-select" {
        // a closed box drawn, the auto select tool pressed inside it
        for (a, b) in [
            ((0.4, 0.3), (0.6, 0.3)),
            ((0.6, 0.3), (0.6, 0.65)),
            ((0.6, 0.65), (0.4, 0.65)),
            ((0.4, 0.65), (0.4, 0.29)),
        ] {
            stroke(w * a.0, h * a.1, w * b.0, h * b.1, 1.0, 1.0);
        }
        session.with_ui(|ui, e, t| {
            let slot = craftstudiopaint_core::ui::slot_named("Auto select");
            ui.take_slot(e, t, slot as u8);
            ui.show_palette(e, Palette::ToolSettings);
            let p = craftstudiopaint_core::engine::geom::Vec2::new(w * 0.5, h * 0.45);
            e.stroke_begin(p, craftstudiopaint_core::PenState::new(1.0, 0.0));
            e.stroke_end();
        });
    }
    if let Some(sub) = scene.strip_prefix("figure-").and_then(|s| s.parse::<u8>().ok()) {
        // the figure tool's sub tool `sub` in hand with its settings; a line, a rectangle, an
        // ellipse and a bent curve drawn with them
        session.with_ui(|ui, e, t| {
            use craftstudiopaint_core::engine::geom::Vec2;
            let slot = craftstudiopaint_core::ui::slot_named("Figure");
            ui.take_slot(e, t, slot as u8);
            ui.show_palette(e, Palette::ToolSettings);
            let at = |x: f32, y: f32| Vec2::new(w * x, h * y);
            let lay = |e: &mut craftstudiopaint_core::Editor, sub: u8, a: Vec2, b: Vec2| {
                e.figure_begin(a, sub);
                e.ruler_to(b);
                e.ruler_end();
            };
            lay(e, 0, at(0.25, 0.25), at(0.45, 0.32));
            lay(e, 5, at(0.5, 0.22), at(0.62, 0.38));
            lay(e, 6, at(0.66, 0.22), at(0.8, 0.38));
            e.ruler_cancel();
            lay(e, 1, at(0.25, 0.7), at(0.5, 0.7));
            e.hover_at(Some(at(0.37, 0.5)));
            ui.take_sub_tool(e, t, sub);
        });
    }
    if scene == "text-looks" {
        // a text typed, its last three characters made bigger, coloured and set in another face
        session.with_ui(|ui, e, t| {
            let slot = craftstudiopaint_core::ui::slot_named("Text");
            ui.take_slot(e, t, slot as u8);
            ui.show_palette(e, Palette::ToolSettings);
        });
        mouse(w * 0.35, h * 0.45, w * 0.35, h * 0.45);
        session.with_editor(|e| {
            e.set_editing_text("ABCDEFGH");
            e.set_text_selection(5, 8);
            e.style_editing_text(|b| b.set_size(5, 8, 60.0));
        });
        session.set_colour(0xEF5350);
    }
    if scene == "text-box" {
        // a text box dragged out with the text tool, more typed than it holds
        session.with_ui(|ui, e, t| {
            let slot = craftstudiopaint_core::ui::slot_named("Text");
            ui.take_slot(e, t, slot as u8);
            ui.show_palette(e, Palette::ToolSettings);
        });
        mouse(w * 0.32, h * 0.3, w * 0.52, h * 0.42);
        session.with_editor(|e| {
            e.set_editing_text(
                "The quick brown fox jumps over the lazy dog again and again while the box keeps its size",
            );
        });
    }
    if scene == "text-turned" || scene == "text-unwrapped" {
        // a text box dragged out, typed, its wrapping turned off or turned by its handle
        session.with_ui(|ui, e, t| {
            let slot = craftstudiopaint_core::ui::slot_named("Text");
            ui.take_slot(e, t, slot as u8);
            ui.show_palette(e, Palette::ToolSettings);
        });
        mouse(w * 0.3, h * 0.3, w * 0.5, h * 0.4);
        session.with_editor(|e| {
            e.set_editing_text("The quick brown fox jumps over the lazy dog again and again");
            e.set_editing_text_wrap(false);
            if scene == "text-turned" {
                e.set_editing_text_wrap(true);
                if let Some(t) = e.editing_text_box() {
                    let (cx, cy) = t.pivot(e.document().dpi);
                    e.text_turn_begin();
                    let r = 100.0;
                    let a = 31.5f32.to_radians();
                    e.turn_editing_text(
                        craftstudiopaint_core::engine::geom::Vec2::new(cx, cy - r),
                        craftstudiopaint_core::engine::geom::Vec2::new(cx + r * a.sin(), cy - r * a.cos()),
                    );
                }
            }
        });
    }
    if scene == "export-png" || scene == "export-webp" || scene == "export-jpeg" || scene == "export-psb" {
        let kind = match scene {
            "export-webp" => craftstudiopaint_core::ui::FileKind::Webp,
            "export-jpeg" => craftstudiopaint_core::ui::FileKind::Jpeg,
            "export-psb" => craftstudiopaint_core::ui::FileKind::Psb,
            _ => craftstudiopaint_core::ui::FileKind::Png,
        };
        session.export_chosen(format!("test.{}", kind.extension()), "test".into(), kind);
    }
    // the comic tool's groups (balloon, flash, focus and speed lines): the tool group palette or
    // the first sub tool's settings
    if let Some(rest) = scene.strip_prefix("comic-") {
        let (group, settings) = match rest {
            "balloon" => (0, false),
            "balloon-settings" => (0, true),
            "tail-settings" => (0, true),
            "flash" => (2, false),
            "flash-settings" => (2, true),
            "focus" => (3, false),
            "focus-settings" => (3, true),
            "speed" => (4, false),
            "speed-settings" => (4, true),
            _ => (0, false),
        };
        session.with_ui(|ui, e, t| {
            let slot = craftstudiopaint_core::ui::slot_named("Comic");
            ui.take_slot(e, t, slot as u8);
            ui.take_comic_group(e, t, group);
            if rest == "tail-settings" {
                ui.take_sub_tool(e, t, 6);
            }
            ui.show_palette(e, if settings { Palette::ToolSettings } else { Palette::ToolGroup });
        });
    }
    // a work of many pages: New's comic page, the work's page manager, a page open beside it,
    // Batch export over the pages
    if scene.starts_with("story") {
        use craftstudiopaint_core::ui::story::StoryAction;
        if scene == "story-create" {
            act(Action::Story(StoryAction::Add));
            act(Action::Story(StoryAction::View(true)));
            return;
        }
        act(Action::New);
        act(Action::Story(StoryAction::Kind(2)));
        if scene != "story-new" {
            act(Action::DialogOk);
            session.with_ui(|ui, e, _| ui.folder_chosen(e, "C:/Users/me/Documents", "C:/Users/me/Documents"));
            // (no work of that name is there)
            for r in session.take_requests() {
                if let craftstudiopaint_core::UiRequest::ReadInFolder { name, .. } = r {
                    session.read_in_folder(name, None);
                }
            }
        }
        // its pages as a strip, and the strip's export
        if scene.starts_with("story-webtoon") {
            act(Action::Story(StoryAction::View(true)));
            if scene == "story-webtoon-export" {
                act(Action::Story(StoryAction::ExportWebtoon));
            }
        }
        // its pages numbered: the settings' rows ticked, the page manager, an open page's foot
        if scene.starts_with("story-folio") {
            use craftstudiopaint_core::ui::folio;
            act(Action::Story(StoryAction::ProjectSettings));
            for t in [folio::T_SHOWN, folio::T_NUMBER, folio::T_BLIND] {
                act(Action::Story(StoryAction::FolioTick(t)));
            }
            if scene != "story-folio-settings" {
                act(Action::DialogOk);
            }
            if scene == "story-folio-page" {
                act(Action::Story(StoryAction::First));
            }
        }
        if scene == "story-save-as" {
            act(Action::Story(StoryAction::First));
            act(Action::SaveAs);
        }
        if scene == "story-page" {
            act(Action::Story(StoryAction::First));
        }
        if scene == "story-batch" {
            act(Action::BatchExport);
        }
        if scene == "story-comps" {
            act(Action::Story(StoryAction::First));
            session.with_ui(|_, e, _| e.add_comp());
            act(Action::Story(StoryAction::ApplyComps));
        }
    }
    // the Layer Comps and the Search Layer palette over some layers and comps, the search's kinds listed, and
    // Batch export's layer comps rows
    if matches!(scene, "layer-comps" | "layer-search" | "layer-search-kinds" | "batch-comps") {
        use craftstudiopaint_core::ui::Hit;
        use craftstudiopaint_core::ui::story::StoryAction;
        session.with_ui(|ui, e, _| {
            for name in ["Sky", "Shade", "Ink"] {
                e.add_layer();
                e.rename_layer(name);
                let id = e.add_comp();
                e.rename_comp(id, &format!("With {name}"));
            }
            let first = e.comps().list.first().map(|c| c.id);
            e.apply_comp(first.unwrap_or_default());
            match scene {
                "layer-comps" => ui.show_palette(e, Palette::LayerComps),
                "batch-comps" => {}
                _ => ui.show_palette(e, Palette::LayerSearch),
            }
        });
        let press = |hit: Hit| {
            let at = session.with_ui(|ui, e, t| {
                ui.frame(e, t);
                ui.hit_centre(hit)
            });
            if let Some((x, y)) = at {
                for phase in [Phase::Down, Phase::Up] {
                    session.pointer(PointerEvent::new(7, phase, PointerKind::Mouse, x, y, 1.0, 0.0, 0.0));
                }
            }
        };
        match scene {
            "layer-comps" => press(Hit::CompRow(1)),
            "layer-search-kinds" => press(Hit::MenuTitle(166)),
            "batch-comps" => {
                act(Action::BatchExport);
                act(Action::Story(StoryAction::BatchComps));
            }
            _ => {}
        }
    }
    // File › Export multiple pages: Batch export, a PDF's settings and information, an export's
    // preview
    if scene == "batch-export" {
        act(Action::BatchExport);
    }
    if scene == "pdf-batch" || scene == "pdf-settings" || scene == "pdf-info" {
        act(Action::ExportPdf);
        if scene != "pdf-batch" {
            session.with_ui(|ui, e, _| ui.folder_chosen(e, "C:/Users/me/Documents", "C:/Users/me/Documents"));
            act(Action::DialogOk);
        }
        if scene == "pdf-info" {
            act(Action::DialogOk);
        }
    }
    if scene == "export-preview" {
        session.export_chosen("test.png".into(), "test".into(), craftstudiopaint_core::ui::FileKind::Png);
        act(Action::DialogOk);
    }
    // the text list over a text being typed, and the justify row with wrapping on
    if scene == "text-list" || scene == "text-justify" || scene == "text-select" {
        tool("T", 1, 0);
        show(Palette::ToolSettings);
        mouse(1000.0, 564.0, 1000.0, 564.0);
        session.with_ui(|ui, e, t| {
            ui.act(e, t, Action::Nothing);
            e.set_editing_text(
                "Hello there
a longer line",
            );
        });
        if scene == "text-list" {
            session.with_ui(|ui, e, t| ui.open_text_list(e, t));
        }
        if scene == "text-justify" {
            session.with_editor(|e| {
                e.set_editing_text_wrap(true);
                e.style_editing_text(|b| b.justify = Some(3));
            });
        }
        if scene == "text-select" {
            session.with_editor(|e| e.set_text_selection(0, 5));
        }
    }
    // a text round a circle (the Circular text sub tool), a box down the page, a turned text's caret
    if scene == "text-circle" || scene == "text-down-box" || scene == "text-turned-caret" {
        tool("T", 1, u32::from(scene == "text-circle"));
        show(Palette::ToolSettings);
        if scene == "text-down-box" {
            session.with_editor(|e| {
                if let Some(craftstudiopaint_core::engine::optools::OpSettings::Text(t)) = e.tools_mut().op_mut() {
                    t.vertical = true;
                }
            });
            mouse(900.0, 400.0, 1100.0, 700.0);
        } else {
            mouse(1000.0, 564.0, 1000.0, 564.0);
        }
        session.with_ui(|ui, e, t| {
            ui.act(e, t, Action::Nothing);
            e.set_editing_text(if scene == "text-down-box" {
                "あいうえおかきくけこさしすせそ"
            } else {
                "Round the circle"
            });
            if scene == "text-turned-caret" {
                e.style_editing_text(|b| b.angle = 0.5);
                e.set_text_selection(5, 5);
            }
        });
    }
    if scene == "export-tools" {
        act(Action::ExportToolGroup);
    }
    if scene == "convert-layer" {
        act(Action::ConvertLayer);
    }
    if scene == "canvas-size" {
        act(Action::CanvasSize);
    }
    if scene == "resolution" {
        act(Action::ImageResolution);
    }
    if scene == "turn-ask" {
        session.layer_action(LayerAction::NewText);
        session.set_layer_text("Text".into());
        act(Action::TurnCanvas(0));
    }
    if scene == "divide-dialog" || scene == "frame-handles" {
        // a frame folder chosen; its dialog, or its handles with the object tool
        session.with_ui(|ui, e, t| {
            use craftstudiopaint_core::engine::geom::Vec2;
            let slot = craftstudiopaint_core::ui::slot_named("Comic");
            ui.take_slot(e, t, slot as u8);
            let c = e.view_centre();
            e.frame_begin(c + Vec2::new(-330.0, -220.0), 0);
            e.frame_to(c + Vec2::new(330.0, 220.0));
            e.frame_release();
            if let Some(folder) = e.document().frame_folder_of(e.layer()) {
                e.select_layer(folder);
            }
            if scene == "frame-handles" {
                let slot = craftstudiopaint_core::ui::operation_slot();
                ui.take_slot(e, t, slot as u8);
                ui.show_palette(e, Palette::ToolSettings);
            }
        });
        if scene == "divide-dialog" {
            act(Action::DivideEqually);
        }
    }
    if scene == "perspective-handles" {
        // a two-point perspective ruler on the chosen layer, the object tool in hand
        session.with_ui(|ui, e, t| {
            e.create_perspective(2, false);
            let slot = craftstudiopaint_core::ui::operation_slot();
            ui.take_slot(e, t, slot as u8);
            ui.show_palette(e, Palette::ToolSettings);
        });
    }
    if scene == "quadratic-ruler" {
        // a quadratic Bézier curve ruler being pressed out (the measured points, scaled)
        session.with_ui(|ui, e, t| {
            use craftstudiopaint_core::engine::geom::Vec2;
            let slot = craftstudiopaint_core::ui::slot_named("Ruler");
            ui.take_slot(e, t, slot as u8);
            ui.take_sub_tool(e, t, 1);
            ui.show_palette(e, Palette::ToolSettings);
            let mut shapes = e.ruler_shapes();
            shapes.curve = 2;
            e.set_ruler_shapes(shapes);
            let c = e.view_centre();
            for (x, y) in [(-200.0, 75.0), (-100.0, -75.0), (0.0, 75.0), (100.0, -75.0)] {
                e.ruler_begin(c + Vec2::new(x, y), 1);
                e.ruler_end();
            }
            e.hover_at(Some(c + Vec2::new(200.0, 75.0)));
        });
    }
    if scene == "tabs" || scene == "quit-ask" || scene == "file-menu-recent" {
        // three documents open: the first changed, a second new one, a third from a picture
        // (measured: tabs over the canvas window, the shown one lit and as wide as its name)
        stroke(w * 0.3, h * 0.4, w * 0.7, h * 0.5, 1.0, 1.0);
        session.with_ui(|ui, e, _| {
            let doc = craftstudiopaint_core::engine::document::Document::new(1600, 1200, 72);
            let name = ui.fresh_name();
            ui.add_doc(e, doc, &name, false, None, craftstudiopaint_core::ui::FileKind::Project);
            ui.remember_file("Study.clip", "C:/Pictures/Study.clip");
            ui.remember_file("Sketch.craft", "C:/Pictures/Sketch.craft");
        });
        let mut rgba = vec![0u8; 300 * 200 * 4];
        for (i, px) in rgba.chunks_mut(4).enumerate() {
            let (x, y) = (i % 300, i / 300);
            let c: [u8; 4] = if x < 150 && y < 100 { [230, 60, 40, 255] } else { [40, 160, 90, 255] };
            px.copy_from_slice(&c);
        }
        session.paste_pixels(300, 200, rgba, true);
        if scene == "quit-ask" {
            session.with_ui(|ui, e, t| ui.act(e, t, Action::Quit));
        }
        if scene == "file-menu-recent" {
            session.with_ui(|ui, _, _| ui.open_menu(0));
        }
    }
    if scene == "color-match" {
        stroke(w * 0.3, h * 0.4, w * 0.7, h * 0.5, 1.0, 1.0);
        act(Action::Adjust(craftstudiopaint_core::ui::adjust::AdjustKind::ColorMatch));
    }
    if scene == "kinds" {
        // a gradient, a tone over it, a vector line in the layer colour and a text
        session.set_colour(0x2864D2);
        session.layer_action(LayerAction::NewGradient);
        session.layer_action(LayerAction::NewTone);
        session.layer_action(LayerAction::NewVector);
        session.set_colour(0x000000);
        session.set_brush_size(40.0);
        stroke(w * 0.2, h * 0.7, w * 0.8, h * 0.75, 1.0, 1.0);
        session.layer_action(LayerAction::LayerColour);
        session.layer_action(LayerAction::NewText);
        session.set_layer_text("Craft".into());
    }
}

/// A test picture of our own: four coloured quarters, a grid every 100 px, a white arrow up and a
/// black rim (as the scratchpad's subview_a.png).
fn quarters_png(w: u32, h: u32) -> Vec<u8> {
    let mut px = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let q = match (x < w / 2, y < h / 2) {
                (true, true) => [220, 40, 40],
                (false, true) => [40, 170, 60],
                (true, false) => [40, 80, 220],
                (false, false) => [240, 200, 40],
            };
            let grid = x % 100 == 0 || y % 100 == 0;
            let rim = x < 4 || y < 4 || x >= w - 4 || y >= h - 4;
            // the arrow: a triangle over a stem at the middle of the top half
            let (fx, fy) = (x as f32 - w as f32 / 2.0, y as f32);
            let head = (80.0..=220.0).contains(&fy) && fx.abs() <= (fy - 80.0) * 80.0 / 140.0;
            let stem = (220.0..=360.0).contains(&fy) && fx.abs() <= 20.0;
            let c = if rim || grid {
                [0, 0, 0]
            } else if head || stem {
                [255, 255, 255]
            } else {
                q
            };
            px.extend_from_slice(&c);
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        if let Ok(mut wr) = enc.write_header() {
            let _ = wr.write_image_data(&px);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::Arc;

    use craftstudiopaint_core::paint::over::Over;

    /// A small tablet's screen held sideways: interface units, and pixels to one.
    const TABLET: (f32, f32) = (1133.0, 744.0);
    /// A phone's.
    const PHONE: (f32, f32) = (402.0, 874.0);

    /// The tablet app's interface in `kind`'s layout, in a window of `size` units, `scale` pixels each.
    fn app(kind: LayoutKind, size: (f32, f32), scale: f32) -> Arc<Session> {
        let s = Session::for_app(LayoutKind::Tablet, false);
        s.set_viewport(size.0 * scale, size.1 * scale, scale, 0.0, 0.0, 0.0, 0.0);
        s.with_ui(|ui, e, t| {
            ui.act(e, t, Action::Layout(kind));
            ui.frame(e, t);
            ui.settle_fade();
        });
        s
    }

    /// The window as the desktop paints it.
    fn by_the_window(gpu: &Gpu, s: &Arc<Session>, size: (f32, f32), scale: f32) -> Vec<u8> {
        let ctx = egui::Context::default();
        let mut state = UiState::default();
        state.headless = true;
        let mut textures = egui::TexturesDelta::default();
        let mut last = None;
        for _ in 0..2 {
            let mut raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0, size.1))),
                // as the window's own (`Screen::new`): the letters' texture is as wide as the GPU takes
                max_texture_side: usize::try_from(gpu.device.limits().max_texture_dimension_2d).ok(),
                ..Default::default()
            };
            raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
            let mut output = ctx.run_ui(raw, |ui| ui::editor(ui, s, &mut state));
            textures.append(std::mem::take(&mut output.textures_delta));
            if let Some(before) = last.replace(output) {
                before.drop_without_applying_deltas();
            }
        }
        let pixels = ((size.0 * scale) as u32, (size.1 * scale) as u32);
        picture(gpu, s, &ctx, textures, last.expect("a frame"), pixels).expect("a picture")
    }

    /// The window as the core paints it by itself (the iPad's app).
    fn by_the_core(gpu: &Gpu, s: &Arc<Session>, size: (f32, f32), scale: f32) -> Vec<u8> {
        let (w, h) = ((size.0 * scale) as u32, (size.1 * scale) as u32);
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("the core's"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut canvas = Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
        let under = s.render(&mut canvas, &gpu.device, &gpu.queue, &view, (w, h));
        let mut over = Over::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
        let frame = s.ui_frame();
        over.paint(&gpu.device, &gpu.queue, &frame, None, (w, h), scale, &mut |id| s.ui_image(id));
        gpu.queue.submit([under].into_iter().chain(over.draw(&gpu.device, &gpu.queue, &view)));
        read_texture(gpu, &target, w, h).expect("read back")
    }

    #[test]
    fn the_core_paints_the_interface_as_the_window_does() {
        let Ok(gpu) = Gpu::headless() else { return };
        for (kind, size, scale) in
            [(LayoutKind::Tablet, TABLET, 2.0), (LayoutKind::Desktop, TABLET, 2.0), (LayoutKind::Mobile, PHONE, 3.0)]
        {
            let s = app(kind, size, scale);
            let before = s.ui_frame();
            let window = by_the_window(&gpu, &s, size, scale);
            let core = by_the_core(&gpu, &s, size, scale);
            assert_eq!(window.len(), core.len());
            let (window, core) = (window.as_chunks::<4>().0, core.as_chunks::<4>().0);
            let apart = |a: &[u8; 4], b: &[u8; 4]| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 2);
            let wide = (size.0 * scale) as usize;
            let different: Vec<_> = (window.iter().zip(core).enumerate())
                .filter(|(_, (a, b))| apart(a, b))
                .map(|(k, (a, b))| ((k % wide, k / wide), a, b))
                .collect();
            let some = different.get(..different.len().min(40));
            assert!(
                different.is_empty(),
                "{kind:?} at {size:?} (the same frame: {}): {} pixels, {some:?}",
                s.ui_frame() == before,
                different.len()
            );
            // and there is something to compare
            assert!(window.iter().any(|p| Some(p) != window.first()));
        }
    }
}
