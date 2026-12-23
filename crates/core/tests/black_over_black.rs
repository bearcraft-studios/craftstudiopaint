//! Black strokes over black ones on one layer, drawn as the apps draw them (the editor's strokes, a
//! frame every few pen reports, the canvas zoomed in): no pixel ends lighter, or lets more through,
//! than it was before the stroke went over it, on the layer, on the canvas and on the screen.
//!
//! Every default brush that lays paint, as it is and set to replace the opacity, and each blending
//! mode that lays paint; a few of them through the GPU too (skipped where there is none;
//! `WGPU_BACKEND` names the backend). The brushes that mix with what is under them are left out:
//! they carry clear canvas along and may thin paint.
//!
//! The wide sweep takes minutes and is run by hand (`--ignored`): more strokes, each at every
//! anti-aliasing setting, all of it through the GPU, and with `SUB_TOOL_FILES` naming a folder its
//! sub tool and tool group files as well.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use craftstudiopaint_core::editor::{Editor, PenState};
use craftstudiopaint_core::engine::colour::Rgba;
use craftstudiopaint_core::engine::document::Document;
use craftstudiopaint_core::engine::geom::Vec2;
use craftstudiopaint_core::engine::raster::{Raster, TILE};
use craftstudiopaint_core::engine::subtool::{AntiAliasing, BlendMode, BrushSettings, Length};
use craftstudiopaint_core::engine::tools::ToolSet;
use craftstudiopaint_core::gpu::{Gpu, Renderer, read_texture, wgpu};
use craftstudiopaint_core::{LayoutKind, Session, sut};
use std::sync::Arc;
use std::time::{Duration, Instant};

const CANVAS: u32 = 112;
const SCREEN: u32 = 360;
const ZOOM: f32 = 3.2;

struct Show {
    gpu: Gpu,
    renderer: Renderer,
    target: wgpu::Texture,
}

fn show() -> Option<Show> {
    let gpu = match Gpu::headless() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("the GPU's part skipped: {e}");
            return None;
        }
    };
    eprintln!("drawn on {:?}", gpu.adapter.get_info().backend);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screen"),
        size: wgpu::Extent3d { width: SCREEN, height: SCREEN, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let renderer = Renderer::new(&gpu.device, format);
    Some(Show { gpu, renderer, target })
}

impl Show {
    fn frame(&mut self, s: &Session) {
        let view = self.target.create_view(&wgpu::TextureViewDescriptor::default());
        let commands = s.render(&mut self.renderer, &self.gpu.device, &self.gpu.queue, &view, (SCREEN, SCREEN));
        self.gpu.queue.submit([commands]);
        s.frame_shown();
    }

    /// The canvas's pixels, then the screen's.
    fn read(&mut self, s: &Session) -> [Vec<u8>; 2] {
        self.frame(s);
        let canvas = self.renderer.read_canvas(&self.gpu).unwrap();
        [canvas, read_texture(&self.gpu, &self.target, SCREEN, SCREEN).unwrap()]
    }
}

/// The strokes, canvas pixels: upright ones side by side, each partly over the last, then some
/// across them, as an area is scribbled full.
fn strokes(wide: bool) -> Vec<[Vec2; 2]> {
    let (up, across) = if wide { (4, 2) } else { (2, 1) };
    let mut all: Vec<[Vec2; 2]> =
        (0..up).map(|k| 36.0 + k as f32 * 9.3).map(|x| [Vec2::new(x, 14.0), Vec2::new(x + 6.0, 98.0)]).collect();
    all.extend(
        (0..across).map(|k| 44.0 + k as f32 * 25.0).map(|y| [Vec2::new(12.0, y + 6.0), Vec2::new(100.0, y - 5.0)]),
    );
    all
}

/// How much lighter, and how much more see-through, the worst pixel of `now` is than in `was`: tile
/// by tile, those unchanged not looked into.
fn worst_on_layer(was: &Raster, now: &Raster) -> (i32, i32) {
    let clear = [0u8; (TILE * TILE * 4) as usize];
    let (mut lighter, mut clearer) = (0, 0);
    for (tx, ty) in now.tiles_in(now.bounds()) {
        if was.tile_version(tx, ty) == now.tile_version(tx, ty) {
            continue;
        }
        let [a, b] = [was, now].map(|r| r.tile(tx, ty).map_or(&clear[..], |t| &t.px[..]));
        for (p, q) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
            if p == q {
                continue;
            }
            let (p, q) = (p.map(i32::from), q.map(i32::from));
            clearer = clearer.max(p[3] - q[3]);
            // as it shows over white
            for c in 0..3 {
                lighter = lighter.max((q[c] - q[3]) - (p[c] - p[3]));
            }
        }
    }
    (lighter, clearer)
}

/// Where the test's time goes.
#[derive(Default)]
struct Spent {
    drawing: Duration,
    comparing: Duration,
    gpu: Duration,
}

fn timed<T>(to: &mut Duration, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let out = f();
    *to += t.elapsed();
    out
}

fn worst_shown(was: &[u8], now: &[u8]) -> i32 {
    was.iter().zip(now).map(|(a, b)| i32::from(*b) - i32::from(*a)).max().unwrap_or(0)
}

/// Draws the strokes with `settings` in black; the worst any one stroke did to a pixel: lighter and
/// clearer on the layer, lighter on the GPU's canvas and on the screen (with `show`), and how many
/// pixels were painted.
fn draw(
    s: &Arc<Session>,
    settings: &BrushSettings,
    wide: bool,
    mut show: Option<&mut Show>,
    spent: &mut Spent,
) -> ([i32; 4], usize) {
    let pixels = |e: &Editor| e.document().layer(e.layer()).unwrap().pixels.clone();
    s.with_editor(|e| {
        e.replace_document(Document::new(CANVAS, CANVAS, 300));
        e.set_colour(Rgba::BLACK);
        e.set_sub_colour(Rgba::BLACK);
        *e.tools_mut().settings_mut() = settings.clone();
        let mid = Vec2::new(SCREEN as f32 / 2.0, SCREEN as f32 / 2.0);
        e.zoom_to(ZOOM, mid);
    });
    let mut worst = [0; 4];
    let mut time = 0.0;
    let steps = if wide { 24 } else { 12 };
    let mut shown = show.as_mut().map(|g| timed(&mut spent.gpu, || g.read(s)));
    for [from, to] in strokes(wide) {
        let was = s.with_editor(|e| pixels(e));
        let mut compare = |spent: &mut Spent| {
            let now = s.with_editor(|e| pixels(e));
            let (l, c) = timed(&mut spent.comparing, || worst_on_layer(&was, &now));
            worst = [worst[0].max(l), worst[1].max(c), worst[2], worst[3]];
        };
        for i in 0..=steps {
            let k = i as f32 / steps as f32;
            // light at both ends, as a quick stroke is
            let pen = PenState::new((0.15 + 2.2 * k.min(1.0 - k)).min(1.0), time);
            time += 0.2 / f64::from(steps);
            timed(&mut spent.drawing, || {
                s.with_editor(|e| {
                    let at = e.to_screen().apply(Vec2::new(from.x + (to.x - from.x) * k, from.y + (to.y - from.y) * k));
                    if i == 0 {
                        assert!(e.stroke_begin(at, pen), "the layer takes paint")
                    } else {
                        e.stroke_to(at, pen)
                    }
                    if i % 4 == 3 {
                        // a frame meanwhile, the stroke's tail shown and taken away again
                        e.flush();
                    }
                });
            });
            if i % 4 == 3 {
                if let Some(g) = show.as_mut() {
                    timed(&mut spent.gpu, || g.frame(s));
                }
                compare(spent);
            }
        }
        timed(&mut spent.drawing, || s.with_editor(|e| e.stroke_end()));
        time += 0.4;
        compare(spent);
        if let (Some(g), Some(before)) = (show.as_mut(), shown.as_mut()) {
            let now = timed(&mut spent.gpu, || g.read(s));
            worst[2] = worst[2].max(worst_shown(&before[0], &now[0]));
            worst[3] = worst[3].max(worst_shown(&before[1], &now[1]));
            *before = now;
        }
    }
    let layer = s.with_editor(|e| pixels(e));
    let painted = (0..CANVAS * CANVAS).filter(|i| layer.pixel(i % CANVAS, i / CANVAS)[3] > 0).count();
    (worst, painted)
}

/// `s` as the test draws with it: 15 pixels wide at full opacity, its colour never varied (a lighter
/// colour by chance is no fault).
fn plain(s: &BrushSettings) -> BrushSettings {
    let mut s = s.clone();
    s.size = Length::px(15.0);
    s.size_on_screen = false;
    s.ink.opacity = 100.0;
    s.jitter.per_dab = false;
    s.jitter.per_stroke = false;
    s
}

fn takes_paint_away(b: BlendMode) -> bool {
    // (white burn whitens: that is what it is for)
    matches!(b, BlendMode::Erase | BlendMode::EraseCompare | BlendMode::WhiteBurn)
}

fn session() -> Arc<Session> {
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.set_viewport(SCREEN as f32, SCREEN as f32, 1.0, 0.0, 0.0, 0.0, 0.0);
    s
}

/// Draws with each brush, its own way and set to replace the opacity (`wide`: at each anti-aliasing
/// setting too, and with the brushes that mix, only told); says which left a pixel lighter.
fn all_of(brushes: &[(String, BrushSettings)], wide: bool) {
    let s = session();
    let mut show = show();
    let mut spent = Spent::default();
    let (mut bad, mut drawn, mut mixing, mut count) = (Vec::new(), 0, Vec::new(), 0);
    for (n, (name, own)) in brushes.iter().enumerate() {
        let mixes = own.ink.mixing.paints_directly();
        if takes_paint_away(own.ink.blend) || (mixes && !wide) {
            continue;
        }
        let own = plain(own);
        let mut runs = vec![("as it is".to_owned(), own.clone())];
        for aa in AntiAliasing::ALL.into_iter().filter(|a| wide && *a != own.anti_aliasing) {
            let mut b = own.clone();
            b.anti_aliasing = aa;
            runs.push((format!("anti-aliasing {aa:?}"), b));
        }
        if own.ink.blend != BlendMode::ReplaceAlpha {
            let mut b = own.clone();
            b.ink.blend = BlendMode::ReplaceAlpha;
            runs.push(("replacing the opacity".to_owned(), b));
        }
        // the GPU only lays the layer's pixels: a few brushes show that as well as all of them
        let on_gpu = wide || n % 12 == 0;
        for (how, b) in runs {
            let ([lighter, clearer, canvas, screen], painted) =
                draw(&s, &b, wide, if on_gpu { show.as_mut() } else { None }, &mut spent);
            count += 1;
            drawn += usize::from(painted > 100);
            let line = format!(
                "{name}, {how} ({}): {lighter} lighter, {clearer} clearer, canvas {canvas}, screen {screen}",
                b.ink.blend.name()
            );
            if mixes {
                mixing.push((lighter, line));
            } else if lighter > 0 || clearer > 0 || canvas > 1 || screen > 1 {
                bad.push((lighter, line));
            }
        }
    }
    let first = |list: &mut Vec<(i32, String)>, n: usize| {
        list.sort_by_key(|(l, _)| -l);
        list.iter().take(n).map(|(_, l)| l.as_str()).collect::<Vec<_>>().join("\n")
    };
    println!(
        "{drawn} of {count} drew; drawing {:.1?}, comparing {:.1?}, the GPU {:.1?}",
        spent.drawing, spent.comparing, spent.gpu
    );
    println!("the mixing brushes' worst of {}:\n{}", mixing.len(), first(&mut mixing, 12));
    assert!(drawn * 10 > count * 9, "the brushes paint: {drawn} of {count}");
    assert!(bad.is_empty(), "{} left lighter pixels:\n{}", bad.len(), first(&mut bad, 40));
}

fn defaults() -> Vec<(String, BrushSettings)> {
    let set = ToolSet::defaults();
    let brushes: Vec<(String, BrushSettings)> = set
        .tools
        .iter()
        .flat_map(|t| &t.groups)
        .flat_map(|g| g.sub_tools.iter().map(move |s| (g, s)))
        .filter(|(_, s)| s.op.is_none())
        .map(|(g, s)| (format!("{} / {}", g.name, s.name), s.settings.clone()))
        .collect();
    assert!(brushes.len() > 50, "{}", brushes.len());
    brushes
}

/// A round tip in each blending mode that lays paint; at each anti-aliasing setting, hard and soft,
/// as paint usually goes on and replacing the opacity (`wide`: in every mode).
fn all_modes(wide: bool) {
    let s = session();
    let mut show = show();
    let mut spent = Spent::default();
    let mut bad = Vec::new();
    for blend in BlendMode::ALL.into_iter().filter(|b| !takes_paint_away(*b)) {
        let full = wide || matches!(blend, BlendMode::Normal | BlendMode::ReplaceAlpha);
        for aa in AntiAliasing::ALL.into_iter().filter(|a| full || *a == AntiAliasing::Weak) {
            for hardness in [100.0, 40.0].into_iter().filter(|h| full || *h == 100.0) {
                let mut b = BrushSettings::round(15.0);
                b.ink.blend = blend;
                b.anti_aliasing = aa;
                b.tip.hardness = hardness;
                let on_gpu = wide || (full && aa == AntiAliasing::Weak);
                let ([lighter, clearer, canvas, screen], painted) =
                    draw(&s, &b, wide, if on_gpu { show.as_mut() } else { None }, &mut spent);
                // (black burn lays nothing on a clear layer)
                assert!(painted > 1000 || blend == BlendMode::BlackBurn, "{blend:?} {painted}");
                if lighter > 0 || clearer > 0 || canvas > 1 || screen > 1 {
                    bad.push(format!("{blend:?} {aa:?} {hardness}: {lighter} {clearer} {canvas} {screen}"));
                }
            }
        }
    }
    println!("drawing {:.1?}, comparing {:.1?}, the GPU {:.1?}", spent.drawing, spent.comparing, spent.gpu);
    assert!(bad.is_empty(), "lighter and clearer on the layer, lighter on the canvas and screen:\n{}", bad.join("\n"));
}

#[test]
fn a_black_stroke_over_black_leaves_no_pixel_lighter_with_any_default_brush() {
    all_of(&defaults(), false);
}

#[test]
fn a_black_stroke_over_black_leaves_no_pixel_lighter_in_any_blending_mode() {
    all_modes(false);
}

/// A tool of less than full opacity replacing what is there: its line's middle takes that opacity,
/// its edges lie between the two, and going over its own strokes changes nothing.
#[test]
fn a_faint_stroke_replacing_the_opacity_keeps_between_what_was_and_its_own() {
    let s = session();
    let mut b = BrushSettings::round(15.0);
    b.ink.blend = BlendMode::ReplaceAlpha;
    let line = |e: &mut Editor, x: f32| {
        for i in 0..=20 {
            let at = e.to_screen().apply(Vec2::new(x, 16.0 + i as f32 * 4.0));
            let pen = PenState::new(1.0, f64::from(i) * 0.01);
            if i == 0 { assert!(e.stroke_begin(at, pen)) } else { e.stroke_to(at, pen) }
        }
        e.stroke_end();
    };
    let row = |e: &Editor| {
        let l = &e.document().layer(e.layer()).unwrap().pixels;
        (36..76).map(|x| l.pixel(x, 56)[3]).collect::<Vec<u8>>()
    };
    s.with_editor(|e| {
        e.replace_document(Document::new(CANVAS, CANVAS, 300));
        assert!(e.fill_layer(Rgba::BLACK));
        *e.tools_mut().settings_mut() = b.clone();
        e.tools_mut().settings_mut().ink.opacity = 40.0;
        line(e, 56.0);
        let once = row(e);
        assert_eq!((once[0], once[20]), (255, 102), "{once:?}");
        assert!(once.iter().all(|a| (102..=255).contains(a)), "{once:?}");
        let falls = once[..20].windows(2).all(|w| w[0] >= w[1]);
        assert!(falls && once.iter().any(|a| (110..250).contains(a)), "the edge runs from one to the other: {once:?}");
        line(e, 56.0);
        let twice = row(e);
        assert_eq!(twice[20], 102);
        assert!(twice.iter().zip(&once).all(|(b, a)| b <= a && *b >= 102), "{twice:?}");
    });
}

#[test]
#[ignore = "minutes long: every default brush and mode at every anti-aliasing setting"]
fn the_wide_sweep_of_the_default_brushes_and_modes() {
    all_modes(true);
    all_of(&defaults(), true);
}

#[test]
#[ignore = "minutes long, and needs SUB_TOOL_FILES: a folder of sub tool files"]
fn the_wide_sweep_of_brushes_from_files() {
    let folder = std::env::var_os("SUB_TOOL_FILES").expect("SUB_TOOL_FILES names a folder");
    let mut paths: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).collect();
    paths.sort();
    let mut brushes = Vec::new();
    for p in &paths {
        let bytes = std::fs::read(p).unwrap();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        if sut::is_group(&bytes) {
            let subs = sut::read_group(&name, &bytes).map(|g| g.sub_tools).unwrap_or_default();
            brushes.extend(subs.into_iter().map(|s| (format!("{name} / {}", s.name), s.settings)));
        } else if let Ok(s) = sut::read(&name, &bytes) {
            brushes.push((name, s.settings));
        }
    }
    println!("{} files, {} brushes", paths.len(), brushes.len());
    all_of(&brushes, true);
}
