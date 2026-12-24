//! Our strokes drawn the way the measuring runs drew them, written out for the comparison sheets
//! (run by hand: `FIT_OUT=<folder> cargo test -p craftstudiopaint-engine --test fit -- --ignored`).
//! Each picture is a strip 1600 pixels wide and 100 high, the stroke along its middle, as raw RGBA.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::paint::StrokePaint;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::stroke::{Sample, StrokeEngine};
use craftstudiopaint_engine::subtool::{BrushSettings, Length};
use craftstudiopaint_engine::tools::ToolSet;

const W: u32 = 1600;
const H: u32 = 100;

fn sub_tool(name: &str) -> BrushSettings {
    let set = ToolSet::defaults();
    for t in &set.tools {
        for g in &t.groups {
            for s in &g.sub_tools {
                if s.name == name {
                    let mut s = s.settings.clone();
                    swap_papers(&mut s);
                    return s;
                }
            }
        }
    }
    panic!("no sub tool {name}");
}

/// With FIT_PAPERS set to a folder, each of our papers that has a `paper_<n>.raw` there (a square
/// of grey, 255 where paint holds) is swapped for that picture (for trying papers out).
fn swap_papers(s: &mut BrushSettings) {
    use craftstudiopaint_engine::materials::{add_paper, paper};
    static SWAPS: std::sync::OnceLock<Vec<Option<u16>>> = std::sync::OnceLock::new();
    let swaps = SWAPS.get_or_init(|| {
        let Some(dir) = std::env::var_os("FIT_PAPERS") else { return Vec::new() };
        let dir = std::path::PathBuf::from(dir);
        (0..paper::COUNT)
            .map(|i| std::fs::read(dir.join(format!("paper_{i}.raw"))).ok().and_then(|px| add_paper(px, "tried")))
            .collect()
    });
    for p in [&mut s.texture.paper, &mut s.dual.texture.paper] {
        if let Some(Some(to)) = p.and_then(|id| swaps.get(usize::from(id))) {
            *p = Some(*to);
        }
    }
    // FIT_TIPS: the same for tip pictures (`tip_<n>.raw`, 128 x 128 grey, 255 paint)
    static TIPS: std::sync::OnceLock<Vec<Option<u16>>> = std::sync::OnceLock::new();
    let tips = TIPS.get_or_init(|| {
        use craftstudiopaint_engine::materials::{add_tip, tip};
        let Some(dir) = std::env::var_os("FIT_TIPS") else { return Vec::new() };
        let dir = std::path::PathBuf::from(dir);
        (0..tip::COUNT)
            .map(|i| std::fs::read(dir.join(format!("tip_{i}.raw"))).ok().and_then(|px| add_tip(px, "tried")))
            .collect()
    });
    for list in [&mut s.tip.pictures, &mut s.dual.tip.pictures] {
        for id in list.iter_mut() {
            if let Some(Some(to)) = tips.get(usize::from(*id)) {
                *id = *to;
            }
        }
    }
}

/// White with a red band from x 600 to 1000 (the mixing runs' layer).
fn banded() -> Raster {
    let mut r = Raster::new(W, H);
    for y in 0..H {
        for x in 0..W {
            let px = if (600..1000).contains(&x) { [255, 90, 80, 255] } else { [255, 255, 255, 255] };
            r.set_pixel(x, y, px);
        }
    }
    r
}

/// A stroke from x0 to x1 along the strip's middle at `speed` px/s, a sample every 1/200 s.
fn stroke(layer: &mut Raster, s: &BrushSettings, colour: Rgba, (x0, x1): (f32, f32), speed: f32, pressure: f32) {
    let mut e = StrokeEngine::new(s, colour, Rgba::WHITE, 1.0, 7);
    let mut p = StrokePaint::new(layer, s, colour, 7);
    let n = ((x1 - x0).abs() / speed * 200.0).round().max(2.0) as usize;
    for i in 0..=n {
        let k = i as f32 / n as f32;
        let x = x0 + (x1 - x0) * k;
        let dabs = e.add(Sample::new(x, 50.0, pressure, f64::from(i as f32 / 200.0)));
        p.paint(&dabs, layer);
    }
    let end = e.finish();
    match end.redo {
        Some(all) => {
            p.redo(&all, layer);
        }
        None => {
            p.paint(&end.more, layer);
        }
    }
    p.finish(layer);
}

fn write(dir: &std::path::Path, name: &str, layer: &Raster) {
    let mut out = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            out.extend_from_slice(&layer.pixel(x, y));
        }
    }
    std::fs::write(dir.join(format!("{name}.raw")), out).expect("written");
}

const BLUE: u32 = 0x1941dc;

#[test]
#[ignore]
fn dump_fit_strips() {
    let Some(dir) = std::env::var_os("FIT_OUT") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let blue = Rgba::from_rgb_hex(BLUE);
    // blending (amount, density, stretch), 50 px at 400 px/s
    let blend = sub_tool("Round blending brush");
    for (a, d, st) in [
        (80, 50, 100),
        (80, 50, 0),
        (80, 50, 30),
        (80, 50, 50),
        (80, 50, 70),
        (80, 50, 90),
        (0, 50, 100),
        (20, 50, 100),
        (40, 50, 100),
        (60, 50, 100),
        (100, 50, 100),
        (50, 50, 0),
        (20, 50, 0),
        (100, 50, 0),
    ] {
        let mut s = blend.clone();
        s.size.value = 50.0;
        s.ink.paint_amount = a as f32;
        s.ink.paint_density = d as f32;
        s.ink.colour_stretch = st as f32;
        let mut layer = banded();
        stroke(&mut layer, &s, blue, (100.0, 1500.0), 400.0, 1.0);
        write(&dir, &format!("mix_{a}_{d}_{st}"), &layer);
    }
    // running colour, 40 px at 400 px/s
    let run = sub_tool("Load and spread");
    for (a, d, st) in [
        (80, 100, 50),
        (80, 100, 0),
        (80, 100, 100),
        (40, 100, 50),
        (0, 100, 50),
        (100, 100, 50),
        (0, 100, 100),
        (0, 100, 0),
        (40, 100, 0),
        (40, 100, 100),
    ] {
        let mut s = run.clone();
        // as the run had them (our default's numbers are moved a little)
        s.size.value = 40.0;
        s.tip.hardness = 40.0;
        s.tip.flow = 80.0;
        s.ink.paint_amount = a as f32;
        s.ink.paint_density = d as f32;
        s.ink.colour_stretch = st as f32;
        let mut layer = banded();
        stroke(&mut layer, &s, blue, (100.0, 1500.0), 400.0, 1.0);
        write(&dir, &format!("run_{a}_{d}_{st}"), &layer);
    }
    // the watercolour edge (width, opacity, darkness, the brush's opacity), 80 px at 200 px/s
    let wc = sub_tool("Round watercolour");
    for (w, o, dk, op) in [
        (1.0, 5.0, 0.0, 100.0),
        (2.0, 5.0, 0.0, 100.0),
        (5.0, 5.0, 0.0, 100.0),
        (10.0, 5.0, 0.0, 100.0),
        (20.0, 5.0, 0.0, 100.0),
        (10.0, 5.0, 50.0, 100.0),
        (10.0, 5.0, 100.0, 100.0),
        (10.0, 100.0, 100.0, 100.0),
        (10.0, 5.0, 0.0, 40.0),
        (10.0, 50.0, 0.0, 40.0),
        (2.0, 100.0, 0.0, 40.0),
        (20.0, 100.0, 0.0, 40.0),
        (10.0, 1.0, 100.0, 40.0),
        (10.0, 50.0, 50.0, 40.0),
    ] {
        let mut s = wc.clone();
        s.size.value = 80.0;
        s.ink.opacity = op;
        s.texture.paper = None;
        s.water_edge.on = true;
        s.water_edge.width = craftstudiopaint_engine::subtool::Length::px(w);
        s.water_edge.opacity = o;
        s.water_edge.darkness = dk;
        let mut layer = Raster::new(W, H);
        stroke(&mut layer, &s, blue, (100.0, 1100.0), 200.0, 1.0);
        write(&dir, &format!("edge_{w}_{o}_{dk}_{op}"), &layer);
    }
}

/// The texture and second brush runs' strokes: a soft round tip of 80 px (hardness 50), black on a
/// clear layer 160 px high, the line along y 80 from x 100 to 900 at 300 px/s.
#[test]
#[ignore]
fn dump_mode_strips() {
    let Some(dir) = std::env::var_os("FIT_OUT") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let (w, h) = (1000u32, 160u32);
    let run = |s: &BrushSettings, name: &str| {
        let mut layer = Raster::new(w, h);
        let mut e = StrokeEngine::new(s, Rgba::BLACK, Rgba::WHITE, 1.0, 7);
        let mut p = StrokePaint::new(&layer, s, Rgba::BLACK, 7);
        let n = (800.0f32 / 300.0 * 200.0).round() as usize;
        for i in 0..=n {
            let x = 100.0 + 800.0 * i as f32 / n as f32;
            let dabs = e.add(Sample::new(x, 80.0, 1.0, f64::from(i as f32 / 200.0)));
            p.paint(&dabs, &mut layer);
        }
        let end = e.finish();
        match end.redo {
            Some(all) => {
                p.redo(&all, &mut layer);
            }
            None => {
                p.paint(&end.more, &mut layer);
            }
        }
        p.finish(&mut layer);
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                out.extend_from_slice(&layer.pixel(x, y));
            }
        }
        std::fs::write(dir.join(format!("{name}.raw")), out).expect("written");
    };
    let mut soft = BrushSettings::round(80.0);
    soft.tip.hardness = 50.0;
    soft.correction.stabilization = 0;
    run(&soft, "plain_soft50");
    let mut hard = soft.clone();
    hard.tip.hardness = 100.0;
    run(&hard, "plain_hard");
    // the same soft tip with a paper at its weakest (the runs' texture density 1)
    let mut papered = soft.clone();
    papered.texture = craftstudiopaint_engine::subtool::Texture {
        paper: Some(craftstudiopaint_engine::materials::paper::ROUGH),
        density: 1.0,
        ..craftstudiopaint_engine::subtool::Texture::none()
    };
    run(&papered, "papered_soft50");
}

/// The seventeenth round's runs on a 1600 x 1200 canvas, black on white (an eraser over black): four
/// lines from x 100 to 1500 (y 150 at 1000 px/s, 450 at 300, 750 at 1000 pressed half, 1000 at 3000)
/// and three dots along y 1130; the eraser at ten speeds instead. Each sub tool as `r17_<name>.raw`;
/// R17_ONLY (names, comma separated) limits them.
#[test]
#[ignore]
fn dump_r17_lines() {
    let Some(dir) = std::env::var_os("FIT_OUT") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let only = std::env::var("R17_ONLY").unwrap_or_default();
    let (w, h) = (1600u32, 1200u32);
    let cases = [
        ("pointillism", "Stipple"),
        ("gouache", "Gouache"),
        ("dry_gouache", "Dry-brush gouache"),
        ("thin_gouache", "Fine gouache brush"),
        ("blotting_ink", "Bleeding ink"),
        ("leaves", "Leaves"),
        ("grass", "Grass"),
        ("fallen_leaves", "Fallen leaves"),
        ("crosshatch4", "Cross-hatching"),
        ("crosshatch1", "Hatching"),
        ("soot", "Soot"),
        ("sand", "Sand"),
        ("gauze", "Gauze"),
        ("eraser_speeds", "Two-tip eraser"),
        ("spray", "Spray"),
        ("droplet", "Spatter"),
        ("glitter", "Glitter"),
        ("running_spray", "Bleed spray"),
    ];
    for (name, ours) in cases {
        if !only.is_empty() && !only.split(',').any(|o| o == name) {
            continue;
        }
        let s = sub_tool(ours);
        let eraser = name.starts_with("eraser");
        // a clear layer over white paper (the eraser's layer filled black)
        let mut layer = Raster::new(w, h);
        if eraser {
            for y in 0..h {
                for x in 0..w {
                    layer.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        let lines: Vec<(f32, f32, f32, f32)> = if eraser {
            [100.0, 300.0, 600.0, 1000.0, 1500.0, 2000.0, 3000.0, 4500.0, 6000.0, 9000.0]
                .iter()
                .enumerate()
                .map(|(k, &v)| (60.0 + 110.0 * k as f32, v, 1.0, 1400.0))
                .collect()
        } else {
            vec![
                (150.0, 1000.0, 1.0, 1400.0),
                (450.0, 300.0, 1.0, 1400.0),
                (750.0, 1000.0, 0.5, 1400.0),
                (1000.0, 3000.0, 1.0, 1400.0),
            ]
        };
        let mut seed = 7;
        let mut draw = |layer: &mut Raster, pts: &[(f32, f32)], pressure: f32| {
            seed += 1;
            let mut e = StrokeEngine::new(&s, Rgba::BLACK, Rgba::WHITE, 1.0, seed);
            let mut p = StrokePaint::new(layer, &s, Rgba::BLACK, seed as u32);
            for (i, &(x, y)) in pts.iter().enumerate() {
                let dabs = e.add(Sample::new(x, y, pressure, f64::from(i as f32 / 200.0)));
                p.paint(&dabs, layer);
            }
            let end = e.finish();
            match end.redo {
                Some(all) => {
                    p.redo(&all, layer);
                }
                None => {
                    p.paint(&end.more, layer);
                }
            }
            p.finish(layer);
        };
        for &(y, speed, pressure, length) in &lines {
            // a sample every 1/200 s, as the synthetic pen sent them
            let n = (length / speed * 200.0).round().max(1.0) as usize;
            let pts: Vec<(f32, f32)> = (0..=n).map(|k| (100.0 + length * k as f32 / n as f32, y)).collect();
            draw(&mut layer, &pts, pressure);
        }
        if !eraser {
            for x in [400.0, 800.0, 1200.0] {
                draw(&mut layer, &[(x, 1130.0), (x, 1130.0)], 1.0);
            }
        }
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                // premultiplied over the white paper
                let [r, g, b, a] = layer.pixel(x, y);
                let over = |v: u8| (u16::from(v) + 255 - u16::from(a)).min(255) as u8;
                out.extend_from_slice(&[over(r), over(g), over(b), 255]);
            }
        }
        std::fs::write(dir.join(format!("r17_{name}.raw")), out).expect("written");
    }
}

/// The nineteenth round's runs on a 1600 x 1200 clear layer, black over white paper: lines from x 100
/// to 1500 at 1000 px/s (y 120 pressed fully, 300 pressure rising from 0.02 to 1, 480 at 0.75, 660 at
/// 0.5, 840 at 0.25, 1020 falling from 1 to 0.02) and dots along y 1140 (pressed 1, 0.6, 0.3); the
/// leaves' sizes along y 150 (1), 400 (rising), 650 (0.5), 900 (1) and dots along y 1100. Each case as
/// `r19_<name>.raw`; R19_ONLY (names, comma separated) limits them.
#[test]
#[ignore]
fn dump_r19_lines() {
    let Some(dir) = std::env::var_os("FIT_OUT") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let only = std::env::var("R19_ONLY").unwrap_or_default();
    let (w, h) = (1600u32, 1200u32);
    type Change = fn(&mut BrushSettings);
    let no_dual: Change = |s| s.dual.on = false;
    let no_paper: Change = |s| s.texture.paper = None;
    let flat_density: Change = |s| s.ink.paint_density_effector.on = 0;
    let cases: Vec<(&str, &str, Vec<Change>)> = vec![
        ("bleeding_ink", "Bleeding ink", vec![]),
        ("bi_nodual", "Bleeding ink", vec![no_dual]),
        ("bi_notex", "Bleeding ink", vec![no_paper]),
        ("bi_nodual_notex", "Bleeding ink", vec![no_dual, no_paper]),
        ("bi_nodual_notex_noop", "Bleeding ink", vec![no_dual, no_paper, |s| s.ink.opacity_effector.on = 0]),
        ("bi_nodual_notex_nospray", "Bleeding ink", vec![no_dual, no_paper, |s| s.spray.on = false]),
        ("gouache", "Gouache", vec![]),
        ("dry_gouache", "Dry-brush gouache", vec![]),
        ("fine_gouache", "Fine gouache brush", vec![]),
        ("stipple", "Stipple", vec![]),
        ("pastel", "Pastel", vec![]),
        ("stars", "Stars", vec![]),
        ("g_notex", "Gouache", vec![no_paper]),
        ("g_notex_dflat", "Gouache", vec![no_paper, flat_density]),
        ("g_notex_d100", "Gouache", vec![no_paper, flat_density, |s| s.ink.paint_density = 100.0]),
        ("g_notex_d20", "Gouache", vec![no_paper, flat_density, |s| s.ink.paint_density = 20.0]),
        // the measured copies changed the file's size alone (the particles keep their pixels)
        ("l18", "Leaves", vec![|s| s.size = Length::px(18.0)]),
        ("l36", "Leaves", vec![|s| s.size = Length::px(36.0)]),
        ("l72", "Leaves", vec![|s| s.size = Length::px(72.0)]),
        // the size slider moved (linked particles scale with it)
        ("l18_slider", "Leaves", vec![|s| s.set_size_px(18.0)]),
    ];
    #[derive(Clone, Copy)]
    enum P {
        At(f32),
        Up,
        Down,
    }
    // each line's height and pressure, each press's place and pressure
    type Lines = Vec<(f32, P)>;
    type Dots = Vec<(f32, f32, f32)>;
    for (name, ours, changes) in cases {
        if !only.is_empty() && !only.split(',').any(|o| o == name) {
            continue;
        }
        let mut s = sub_tool(ours);
        for c in &changes {
            c(&mut s);
        }
        tweak(&mut s);
        let (lines, dots): (Lines, Dots) = if name.starts_with('l') {
            (
                vec![(150.0, P::At(1.0)), (400.0, P::Up), (650.0, P::At(0.5)), (900.0, P::At(1.0))],
                vec![(400.0, 1100.0, 1.0), (800.0, 1100.0, 0.6), (1200.0, 1100.0, 1.0)],
            )
        } else {
            (
                vec![
                    (120.0, P::At(1.0)),
                    (300.0, P::Up),
                    (480.0, P::At(0.75)),
                    (660.0, P::At(0.5)),
                    (840.0, P::At(0.25)),
                    (1020.0, P::Down),
                ],
                vec![(400.0, 1140.0, 1.0), (800.0, 1140.0, 0.6), (1200.0, 1140.0, 0.3)],
            )
        };
        let mut layer = Raster::new(w, h);
        let mut seed = 7;
        let mut draw = |layer: &mut Raster, pts: &[(f32, f32, f32)]| {
            seed += 1;
            let mut e = StrokeEngine::new(&s, Rgba::BLACK, Rgba::WHITE, 1.0, seed);
            let mut p = StrokePaint::new(layer, &s, Rgba::BLACK, seed as u32);
            for (i, &(x, y, pr)) in pts.iter().enumerate() {
                let dabs = e.add(Sample::new(x, y, pr, f64::from(i as f32 / 200.0)));
                p.paint(&dabs, layer);
            }
            let end = e.finish();
            match end.redo {
                Some(all) => {
                    p.redo(&all, layer);
                }
                None => {
                    p.paint(&end.more, layer);
                }
            }
            p.finish(layer);
        };
        // a sample every 1/200 s at 1000 px/s, as the synthetic pen sent them
        let n = 280usize;
        for &(y, pr) in &lines {
            let pts: Vec<(f32, f32, f32)> = (0..=n)
                .map(|k| {
                    let t = k as f32 / n as f32;
                    let p = match pr {
                        P::At(v) => v,
                        P::Up => 0.02 + 0.98 * t,
                        P::Down => 1.0 - 0.98 * t,
                    };
                    (100.0 + 1400.0 * t, y, p)
                })
                .collect();
            draw(&mut layer, &pts);
        }
        for &(x, y, pr) in &dots {
            draw(&mut layer, &[(x, y, pr), (x, y, pr)]);
        }
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                // premultiplied over the white paper
                let [r, g, b, a] = layer.pixel(x, y);
                let over = |v: u8| (u16::from(v) + 255 - u16::from(a)).min(255) as u8;
                out.extend_from_slice(&[over(r), over(g), over(b), 255]);
            }
        }
        std::fs::write(dir.join(format!("r19_{name}.raw")), out).expect("written");
    }
}

/// The twenty-fourth round's runs on a 1600 x 1200 clear layer, black over white paper, each stroke
/// a sample every 1/200 s at whole pixels as the synthetic pen sent them. `splatter_<tag>`: one line
/// along y 600 from x 300 to 1300 at 1000 px/s, pressed fully (`p100`), half (`p50`), rising from 0.02
/// (`up`) or falling to 0.02 (`down`); `tri` a stroke from x 300 to 900 pressed from nothing to 0.98 in
/// its middle and back; `dot` one press. `<name>` the protocol (lines from x 300 to 1300 at 1000 px/s:
/// y 120 fully, 300 rising, 480 at 0.75, 660 at 0.5, 840 at 0.25, 1020 falling; presses at 1, 0.6
/// and 0.3 along y 1140). `<name>_st` lines pressed fully at three speeds (y 150 from x 300 to 800 at
/// 300 px/s, y 400 and 650 from 300 to 1300 at 1000 and 3000 px/s), three 151 px strokes pressed as
/// `tri` along y 900 from x 300, 700 and 1100, and a 600 px one along y 1100. R24_ONLY limits them;
/// R19_TWEAK changes settings.
#[test]
#[ignore]
fn dump_r24_lines() {
    let Some(dir) = std::env::var_os("FIT_OUT") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let only = std::env::var("R24_ONLY").unwrap_or_default();
    let (w, h) = (1600u32, 1200u32);
    // a stroke: its samples (x, y, pressure)
    type Stroke = Vec<(f32, f32, f32)>;
    let line = |y: f32, x0: f32, x1: f32, speed: f32, p: &dyn Fn(f32) -> f32| -> Stroke {
        let n = ((x1 - x0) / speed * 200.0).round().max(2.0) as usize;
        (0..=n)
            .map(|k| {
                let t = k as f32 / n as f32;
                ((x0 + (x1 - x0) * t).round(), y, p(t))
            })
            .collect()
    };
    let tri = |t: f32| 0.98 * (1.0 - (2.0 * t - 1.0).abs());
    let full = |_: f32| 1.0;
    let protocol = || -> Vec<Stroke> {
        let mut v: Vec<Stroke> = vec![
            line(120.0, 300.0, 1300.0, 1000.0, &full),
            line(300.0, 300.0, 1300.0, 1000.0, &|t| 0.02 + 0.98 * t),
            line(480.0, 300.0, 1300.0, 1000.0, &|_| 0.75),
            line(660.0, 300.0, 1300.0, 1000.0, &|_| 0.5),
            line(840.0, 300.0, 1300.0, 1000.0, &|_| 0.25),
            line(1020.0, 300.0, 1300.0, 1000.0, &|t| 1.0 - 0.98 * t),
        ];
        for (x, p) in [(500.0, 1.0), (800.0, 0.6), (1100.0, 0.3)] {
            v.push(vec![(x, 1140.0, p), (x, 1140.0, p)]);
        }
        v
    };
    let speeds = || -> Vec<Stroke> {
        let mut v: Vec<Stroke> = vec![
            line(150.0, 300.0, 800.0, 300.0, &full),
            line(400.0, 300.0, 1300.0, 1000.0, &full),
            line(650.0, 300.0, 1300.0, 3000.0, &full),
        ];
        for x0 in [300.0, 700.0, 1100.0] {
            v.push(line(900.0, x0, x0 + 151.0, 1000.0, &tri));
        }
        v.push(line(1100.0, 300.0, 900.0, 1000.0, &tri));
        v
    };
    let cases: Vec<(&str, &str, Vec<Stroke>)> = vec![
        ("splatter_p100", "Splatter wash", vec![line(600.0, 300.0, 1300.0, 1000.0, &full)]),
        ("splatter_p50", "Splatter wash", vec![line(600.0, 300.0, 1300.0, 1000.0, &|_| 0.5)]),
        ("splatter_up", "Splatter wash", vec![line(600.0, 300.0, 1300.0, 1000.0, &|t| 0.02 + 0.98 * t)]),
        ("splatter_down", "Splatter wash", vec![line(600.0, 300.0, 1300.0, 1000.0, &|t| 1.0 - 0.98 * t)]),
        ("splatter_tri", "Splatter wash", vec![line(600.0, 300.0, 900.0, 1000.0, &tri)]),
        ("splatter_dot", "Splatter wash", vec![vec![(800.0, 600.0, 1.0), (800.0, 600.0, 1.0)]]),
        ("wet", "Wet-in-wet", protocol()),
        ("wet_st", "Wet-in-wet", speeds()),
        ("bleed_st", "Bleeding ink", speeds()),
        ("crayon", "Crayon", protocol()),
    ];
    for (name, ours, strokes) in cases {
        if !only.is_empty() && !only.split(',').any(|o| o == name) {
            continue;
        }
        let mut s = sub_tool(ours);
        tweak(&mut s);
        let mut layer = Raster::new(w, h);
        for (k, pts) in strokes.iter().enumerate() {
            let seed = 8 + k as u64;
            let mut e = StrokeEngine::new(&s, Rgba::BLACK, Rgba::WHITE, 1.0, seed);
            let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, seed as u32);
            for (i, &(x, y, pr)) in pts.iter().enumerate() {
                let dabs = e.add(Sample::new(x, y, pr, f64::from(i as f32 / 200.0)));
                p.paint(&dabs, &mut layer);
            }
            let end = e.finish();
            match end.redo {
                Some(all) => {
                    p.redo(&all, &mut layer);
                }
                None => {
                    p.paint(&end.more, &mut layer);
                }
            }
            p.finish(&mut layer);
        }
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                // premultiplied over the white paper
                let [r, g, b, a] = layer.pixel(x, y);
                let over = |v: u8| (u16::from(v) + 255 - u16::from(a)).min(255) as u8;
                out.extend_from_slice(&[over(r), over(g), over(b), 255]);
            }
        }
        std::fs::write(dir.join(format!("r24_{name}.raw")), out).expect("written");
    }
}

/// Round 26's canvas runs: the splatter wash, the feathers and the clouds stepped down to 40 px (the
/// splatter wash to 100 px too), each on its own clear layer: six strokes pressed as the rows' (151 px
/// at 1000 px a second, rising to 0.98 and back) along y 200 and 400 from x 300, 700 and 1100, a line
/// pressed fully along y 650 and one at half along y 900 (x 300 to 1300), black over white, written as
/// `r26_<name>.raw` (1600 x 1200 RGBA). R26_SEED moves every stroke's seed (for other draws).
#[test]
#[ignore]
fn dump_r26_lines() {
    let Some(dir) = std::env::var_os("FIT_OUT") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let only = std::env::var("R26_ONLY").unwrap_or_default();
    let shift: u64 = std::env::var("R26_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let (w, h) = (1600u32, 1200u32);
    type Stroke = Vec<(f32, f32, f32)>;
    let line = |y: f32, x0: f32, x1: f32, speed: f32, p: &dyn Fn(f32) -> f32| -> Stroke {
        let n = ((x1 - x0) / speed * 200.0).round().max(2.0) as usize;
        (0..=n)
            .map(|k| {
                let t = k as f32 / n as f32;
                (x0 + (x1 - x0) * t, y, p(t))
            })
            .collect()
    };
    let tri = |t: f32| 0.98 * (1.0 - (2.0 * t - 1.0).abs());
    let mut strokes: Vec<Stroke> = Vec::new();
    for y in [200.0, 400.0] {
        for x0 in [300.0, 700.0, 1100.0] {
            strokes.push(line(y, x0, x0 + 151.0, 1000.0, &tri));
        }
    }
    strokes.push(line(650.0, 300.0, 1300.0, 1000.0, &|_| 1.0));
    strokes.push(line(900.0, 300.0, 1300.0, 1000.0, &|_| 0.5));
    let cases = [
        ("splatter", "Splatter wash", 40.0),
        ("feather", "Feather", 40.0),
        ("cloud", "Clouds", 40.0),
        ("splatter100", "Splatter wash", 100.0),
    ];
    for (name, ours, size) in cases {
        if !only.is_empty() && !only.split(',').any(|o| o == name) {
            continue;
        }
        let mut s = sub_tool(ours);
        s.set_size_px(size);
        tweak(&mut s);
        let mut layer = Raster::new(w, h);
        for (k, pts) in strokes.iter().enumerate() {
            let seed = 8 + k as u64 + shift * 101;
            let mut e = StrokeEngine::new(&s, Rgba::BLACK, Rgba::WHITE, 1.0, seed);
            let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, seed as u32);
            for (i, &(x, y, pr)) in pts.iter().enumerate() {
                let dabs = e.add(Sample::new(x, y, pr, f64::from(i as f32 / 200.0)));
                p.paint(&dabs, &mut layer);
            }
            let end = e.finish();
            match end.redo {
                Some(all) => {
                    p.redo(&all, &mut layer);
                }
                None => {
                    p.paint(&end.more, &mut layer);
                }
            }
            p.finish(&mut layer);
        }
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let [r, g, b, a] = layer.pixel(x, y);
                let over = |v: u8| (u16::from(v) + 255 - u16::from(a)).min(255) as u8;
                out.extend_from_slice(&[over(r), over(g), over(b), 255]);
            }
        }
        std::fs::write(dir.join(format!("r26_{name}.raw")), out).expect("written");
    }
}

/// R19_TWEAK (`key=value` pairs, comma separated) changes a few settings for a probe run.
fn tweak(s: &mut BrushSettings) {
    let Ok(all) = std::env::var("R19_TWEAK") else { return };
    for kv in all.split(',').filter(|k| !k.is_empty()) {
        let (k, v) = kv.split_once('=').expect("key=value");
        let f: f32 = v.parse().expect("a number");
        match k {
            "spray_size" => s.spray.size = Length::px(f),
            "spray_bias" => s.spray.bias = f,
            "spray_density" => s.spray.density = f,
            "dual_vertical" => s.dual.tip.vertical = f > 0.0,
            "dual_thickness" => s.dual.tip.thickness = f,
            "dual_bias" => s.dual.spray.bias = f,
            "dual_spray_size" => s.dual.spray.size = Length::px(f),
            "dual_size" => s.dual.size = Length::px(f),
            "dual_flow" => s.dual.tip.flow = f,
            "dual_angle" => s.dual.tip.direction.angle = f,
            "thickness" => s.tip.thickness = f,
            "interval" => s.stroke.interval = f,
            "texture_density" => s.texture.density = f,
            "texture_scale" => s.texture.scale = f,
            "texture_rotation" => s.texture.rotation = f,
            "texture_mode" => s.texture.mode = craftstudiopaint_engine::subtool::TextureMode::from_code(f as i32),
            "texture_per_dab" => s.texture.per_dab = f > 0.0,
            "paper_off" => s.texture.paper = None,
            "paper" => s.texture.paper = Some(f as u16),
            "dual_off" => s.dual.on = false,
            "direction_random" => s.tip.direction.random = f,
            "flow" => s.tip.flow = f,
            "picture" => s.tip.pictures = vec![f as u16],
            "round_tip" => s.tip.pictures.clear(),
            "size_eff_off" => s.size_effector.on = 0,
            "spray_size_eff_off" => s.spray.size_effector.on = 0,
            "opacity_eff_off" => s.ink.opacity_effector.on = 0,
            "size_velocity_off" => s.size_effector.on &= !0x40,
            "spray_density_eff_off" => s.spray.density_effector.on = 0,
            "darken" => s.stroke.darken_tips = f > 0.0,
            "size" => s.set_size_px(f),
            "gap" => s.stroke.gap = craftstudiopaint_engine::subtool::Gap::from_code(f as i32),
            "spray_size_min" => s.spray.size_effector.random_min = f,
            "flow_random_min" => s.tip.flow_effector.random_min = f,
            "density_random_min" => s.spray.density_effector.random_min = f,
            "spray_bias_set" => s.spray.bias = f,
            "adjust_flow_off" => s.tip.adjust_flow_by_gap = false,
            _ => panic!("unknown tweak {k}"),
        }
    }
}

/// Every paper as `paper_<n>.raw` (its side square, grey, 255 where paint holds), for looking at them.
#[test]
#[ignore]
fn dump_papers() {
    let Some(dir) = std::env::var_os("FIT_OUT") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("folder");
    for id in 0..craftstudiopaint_engine::materials::paper::COUNT as u16 {
        if let Some(p) = craftstudiopaint_engine::materials::paper_image(id) {
            std::fs::write(dir.join(format!("paper_{id}.raw")), p.pixels()).expect("written");
            println!("paper {id}: {} px", p.size().0);
        }
    }
}

/// Every tip picture as `tip_<n>.raw` (128 x 128 grey, 255 paint), for looking at them.
#[test]
#[ignore]
fn dump_tips() {
    let Some(dir) = std::env::var_os("FIT_OUT") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("folder");
    for id in 0..craftstudiopaint_engine::materials::tip::COUNT as u16 {
        if let Some(t) = craftstudiopaint_engine::materials::tip_image(id) {
            std::fs::write(dir.join(format!("tip_{id}.raw")), t.pixels()).expect("written");
        }
    }
}

/// Each paper's mean and spread over a 256 x 256 grid of pixels at 25 % scale, plain and inverted
/// (printed; run by hand).
#[test]
#[ignore]
fn paper_stats() {
    for id in 0..craftstudiopaint_engine::materials::paper::COUNT as u16 {
        let Some(p) = craftstudiopaint_engine::materials::paper_image(id) else { continue };
        let (mut sum, mut sq, mut n) = (0.0f64, 0.0f64, 0.0f64);
        for y in 0..256 {
            for x in 0..256 {
                let v = f64::from(p.sample(x as f32 * 4.0, y as f32 * 4.0));
                sum += v;
                sq += v * v;
                n += 1.0;
            }
        }
        let mean = sum / n;
        println!("paper {id}: mean {mean:.3} sd {:.3}", (sq / n - mean * mean).max(0.0).sqrt());
    }
}
