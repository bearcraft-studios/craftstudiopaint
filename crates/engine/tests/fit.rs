//! Our strokes drawn the way the measuring runs drew them, written out for the comparison sheets
//! (run by hand: `FIT_OUT=<folder> cargo test -p craftstudiopaint-engine --test fit -- --ignored`).
//! Each picture is a strip 1600 pixels wide and 100 high, the stroke along its middle, as raw RGBA.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::paint::StrokePaint;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::stroke::{Sample, StrokeEngine};
use craftstudiopaint_engine::subtool::BrushSettings;
use craftstudiopaint_engine::tools::ToolSet;

const W: u32 = 1600;
const H: u32 = 100;

fn sub_tool(name: &str) -> BrushSettings {
    let set = ToolSet::defaults();
    for t in &set.tools {
        for g in &t.groups {
            for s in &g.sub_tools {
                if s.name == name {
                    return s.settings.clone();
                }
            }
        }
    }
    panic!("no sub tool {name}");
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
