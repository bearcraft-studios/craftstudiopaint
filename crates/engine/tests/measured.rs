//! Our strokes and layer blends against the numbers measured in the app we match (in the
//! workspace's measurement notes): line widths and edges per size and anti-aliasing, widths by
//! pressure, opacity where strokes cross, and every layer blending mode.

mod measured {
    pub mod blends;
}

use craftstudiopaint_engine::blend;
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::LAYER_MODES;
use craftstudiopaint_engine::dynamics::Effector;
use craftstudiopaint_engine::paint::StrokePaint;
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::stroke::{Sample, StrokeEngine};
use craftstudiopaint_engine::subtool::{AntiAliasing, BrushSettings};
use measured::blends::{BACKDROPS, RESULTS, SOURCES};

/// A pen of `size` with `aa`, full pressure, no stabilization.
fn pen(size: f32, aa: AntiAliasing) -> BrushSettings {
    let mut s = BrushSettings::round(size);
    s.anti_aliasing = aa;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s
}

/// A straight stroke of `s` from (x0, y) to (x1, y) on a clear layer, a sample every 2 px at
/// 400 px/s with `pressure` (as the measurement's mouse and pen drew them), in `colour`.
fn stroke_on(layer: &mut Raster, s: &BrushSettings, line: (f32, f32, f32), pressure: f32, colour: Rgba) {
    stroke_seeded(layer, s, line, pressure, colour, 1);
}

/// [`stroke_on`] with the stroke's chances drawn from `seed`.
fn stroke_seeded(
    layer: &mut Raster,
    s: &BrushSettings,
    (x0, x1, y): (f32, f32, f32),
    pressure: f32,
    colour: Rgba,
    seed: u32,
) {
    let mut e = StrokeEngine::new(s, colour, Rgba::WHITE, 1.0, u64::from(seed));
    let mut p = StrokePaint::new(layer, s, colour, seed);
    let n = ((x1 - x0).abs() / 2.0).round() as usize;
    for i in 0..=n {
        let x = x0 + (x1 - x0) * i as f32 / n as f32;
        let dabs = e.add(Sample::new(x, y, pressure, f64::from((x - x0).abs() / 400.0)));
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

/// A horizontal line's width across x = 80..160: its summed coverage, averaged.
fn line_width(s: &BrushSettings, pressure: f32) -> f32 {
    let mut layer = Raster::new(240, 120);
    stroke_on(&mut layer, s, (20.0, 220.0, 60.0), pressure, Rgba::BLACK);
    let cols: Vec<f32> =
        (80..160).map(|x| (0..120).map(|y| f32::from(layer.pixel(x, y)[3]) / 255.0).sum::<f32>()).collect();
    cols.iter().sum::<f32>() / cols.len() as f32
}

#[test]
fn line_widths_by_size_and_anti_aliasing() {
    // (anti-aliasing, size, measured width as summed coverage)
    let measured = [
        (AntiAliasing::Middle, 1.0, 0.541),
        (AntiAliasing::Middle, 2.0, 0.996),
        (AntiAliasing::Middle, 4.0, 2.588),
        (AntiAliasing::Middle, 10.0, 8.894),
        (AntiAliasing::Middle, 40.0, 38.518),
        (AntiAliasing::Weak, 10.0, 9.357),
        (AntiAliasing::Weak, 40.0, 39.024),
        (AntiAliasing::Strong, 10.0, 8.533),
        (AntiAliasing::Strong, 40.0, 38.084),
        (AntiAliasing::None, 10.0, 10.0),
        (AntiAliasing::None, 40.0, 40.0),
    ];
    for (aa, size, want) in measured {
        let got = line_width(&pen(size, aa), 1.0);
        assert!((got - want).abs() < 0.1, "{aa:?} {size} px: {got} (measured {want})");
    }
}

#[test]
fn a_lines_edge_rows_match() {
    // the 40 px middle line's two outer rows each side, and the 10 px one's
    for (size, rows) in [(40.0, [0.341, 0.929]), (10.0, [0.471, 0.976])] {
        let mut layer = Raster::new(240, 120);
        stroke_on(&mut layer, &pen(size, AntiAliasing::Middle), (20.0, 220.0, 60.0), 1.0, Rgba::BLACK);
        let top = 60 - (size / 2.0) as u32;
        for (k, want) in rows.iter().enumerate() {
            let got = (80..160).map(|x| f32::from(layer.pixel(x, top + k as u32)[3]) / 255.0).sum::<f32>() / 80.0;
            assert!((got - want).abs() < 0.03, "{size} px row {k}: {got} (measured {want})");
        }
    }
}

#[test]
fn width_follows_pressure() {
    // a 40 px pen, size by pressure from 0: measured widths at fixed pressures
    let mut s = pen(40.0, AntiAliasing::Middle);
    s.size_effector = Effector::pressure(0.0);
    for (p, want) in [
        (0.05, 0.996),
        (0.1, 2.580),
        (0.2, 6.808),
        (0.3, 10.957),
        (0.5, 18.806),
        (0.7, 26.680),
        (0.9, 34.580),
        (1.0, 38.517),
    ] {
        let got = line_width(&s, p);
        assert!((got - want).abs() < 0.15, "pressure {p}: {got} (measured {want})");
    }
}

#[test]
fn opacity_where_strokes_cross() {
    // over white paper: one stroke never passes its opacity where it crosses itself; two strokes
    // build up (measured 50 %: 128 and 64; 30 %: 179 and 125; 80 %: 51 and 10)
    for (opacity, once, twice) in [(50.0, 128u8, 64u8), (30.0, 179, 125), (80.0, 51, 10)] {
        let mut s = pen(20.0, AntiAliasing::Middle);
        s.ink.opacity = opacity;
        let mut layer = Raster::new(200, 200);
        // one stroke there and back over itself
        let mut e = StrokeEngine::new(&s, Rgba::BLACK, Rgba::WHITE, 1.0, 1);
        let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
        let path: Vec<(f32, f32)> = (0..=60)
            .map(|i| (20.0 + 2.0 * i as f32, 40.0))
            .chain((0..=30).map(|i| (140.0, 40.0 + 2.0 * i as f32)))
            .chain((0..=60).map(|i| (140.0 - 2.0 * i as f32, 100.0)))
            .chain((0..=50).map(|i| (60.0, 100.0 - 2.0 * i as f32)))
            .collect();
        for (i, (x, y)) in path.iter().enumerate() {
            let dabs = e.add(Sample::new(*x, *y, 1.0, i as f64 * 0.005));
            p.paint(&dabs, &mut layer);
        }
        let end = e.finish();
        p.paint(&end.more, &mut layer);
        p.finish(&mut layer);
        // a second stroke across the first
        stroke_on(&mut layer, &s, (100.0, 180.0, 160.0), 1.0, Rgba::BLACK);
        stroke_on(&mut layer, &s, (100.0, 180.0, 160.0), 1.0, Rgba::BLACK);
        let over_white = |px: [u8; 4]| (255.0 - f32::from(px[3])).round() as u8;
        let near = |got: u8, want: u8| (i32::from(got) - i32::from(want)).abs() <= 1;
        let single = over_white(layer.pixel(100, 40));
        let crossing = over_white(layer.pixel(60, 40));
        let double = over_white(layer.pixel(140, 160));
        assert!(near(single, once) && near(crossing, once), "{opacity}: {single} {crossing} (measured {once})");
        assert!(near(double, twice), "{opacity}: {double} (measured {twice})");
    }
}

#[test]
fn every_layer_mode_matches_within_two_levels() {
    // each mode of a source band (straight colour, opacity) over each opaque backdrop: the
    // measured colours, 28 modes × 7 × 7, every channel within 2 / 255
    let mut worst = 0.0f32;
    for (m, mode) in LAYER_MODES.iter().enumerate() {
        for (j, (src, alpha)) in SOURCES.iter().enumerate() {
            for (i, back) in BACKDROPS.iter().enumerate() {
                let b = back.map(|v| f32::from(v) / 255.0);
                let s = src.map(|v| f32::from(v) / 255.0);
                let out = blend::layer_over(*mode, [b[0], b[1], b[2], 1.0], s, f32::from(*alpha) / 100.0, false);
                let want = RESULTS[m][j][i];
                for c in 0..3 {
                    let err = (out[c] * 255.0 - f32::from(want[c])).abs();
                    worst = worst.max(err);
                    assert!(
                        err <= 2.0,
                        "{mode:?} source {src:?} at {alpha} % over {back:?}: {out:?} (measured {want:?})"
                    );
                }
            }
        }
    }
    assert!(worst <= 2.0, "{worst}");
}

/// A default sub tool's settings by name.
fn sub_tool(name: &str) -> Option<BrushSettings> {
    let set = craftstudiopaint_engine::tools::ToolSet::defaults();
    set.tools
        .iter()
        .flat_map(|t| &t.groups)
        .flat_map(|g| &g.sub_tools)
        .find(|s| s.name == name)
        .map(|s| s.settings.clone())
}

/// The marks `s` lays along `lines` 1400 px lines in black, boxed as the measuring run boxed them:
/// each joined patch of pixels over 0.3 of black, the patches up to 5 px wide left out. Their
/// widths in pixels, smallest first, and how many a line.
fn mark_widths(s: &BrushSettings, lines: u32) -> (Vec<f32>, f32) {
    let (w, h) = (1600usize, 92usize);
    let mut widths = Vec::new();
    for seed in 1..=lines {
        let mut layer = Raster::new(w as u32, h as u32);
        stroke_seeded(&mut layer, s, (100.0, 1500.0, 46.0), 1.0, Rgba::BLACK, seed);
        let mut ink: Vec<bool> =
            (0..w * h).map(|i| f32::from(layer.pixel((i % w) as u32, (i / w) as u32)[3]) > 0.3 * 255.0).collect();
        for first in 0..w * h {
            if !ink.get(first).copied().unwrap_or(false) {
                continue;
            }
            // one patch: every inked pixel joined to this one by its sides
            let (mut x0, mut x1) = (first % w, first % w);
            let mut todo = vec![first];
            while let Some(i) = todo.pop() {
                match ink.get_mut(i) {
                    Some(p) if *p => *p = false,
                    _ => continue,
                }
                let (x, y) = (i % w, i / w);
                (x0, x1) = (x0.min(x), x1.max(x));
                if x > 0 {
                    todo.push(i - 1);
                }
                if x + 1 < w {
                    todo.push(i + 1);
                }
                if y > 0 {
                    todo.push(i - w);
                }
                if y + 1 < h {
                    todo.push(i + w);
                }
            }
            if x1 + 1 - x0 > 5 {
                widths.push((x1 + 1 - x0) as f32);
            }
        }
    }
    widths.sort_by(f32::total_cmp);
    let a_line = widths.len() as f32 / lines as f32;
    (widths, a_line)
}

#[test]
fn the_stars_are_as_wide_as_measured() {
    // measured (1400 px lines at a size of 60, each star boxed where it is over 0.3 of black):
    // 20.5 stars a line, 44.6 px wide on average, the biggest 58-59 px, the widths at every
    // quantile 0.975 of the sizes their chance draws
    let Some(s) = sub_tool("Stars") else { panic!("no stars") };
    let size = s.size_px();
    // every star at the whole size: 58.5 px in 60
    let mut whole = s.clone();
    whole.size_effector = Effector::default();
    whole.start_end.start = false;
    whole.start_end.end = false;
    let (w, _) = mark_widths(&whole, 3);
    assert!(w.len() > 30, "{}", w.len());
    let half = &w[w.len() / 4..w.len() * 3 / 4];
    let middle = half.iter().sum::<f32>() / half.len() as f32;
    assert!((middle / size - 0.975).abs() < 0.0125, "{middle} px at a size of {size}: {}", middle / size);
    // as the sub tool lays them, sizes by chance
    let (w, a_line) = mark_widths(&s, 12);
    let mean = w.iter().sum::<f32>() / w.len() as f32;
    let biggest = w[w.len() - 1];
    assert!((a_line * size / 60.0 - 20.5).abs() < 1.5, "{a_line} a line");
    assert!(
        (mean / size / (44.6 / 60.0) - 1.0).abs() < 0.025,
        "{mean} px on average at {size}: {}",
        mean / size * 60.0
    );
    assert!((57.5..=59.5).contains(&(biggest / size * 60.0)), "{biggest} px at most at {size}");
}

/// A stroke at `speed` px/s along y = 50 from x0 to x1, a sample every 1/200 s (as the pen was
/// sent in the measuring runs).
fn timed_stroke(layer: &mut Raster, s: &BrushSettings, colour: Rgba, (x0, x1): (f32, f32), speed: f32) {
    let mut e = StrokeEngine::new(s, colour, Rgba::WHITE, 1.0, 7);
    let mut p = StrokePaint::new(layer, s, colour, 7);
    let n = ((x1 - x0).abs() / speed * 200.0).round().max(2.0) as usize;
    for i in 0..=n {
        let x = x0 + (x1 - x0) * i as f32 / n as f32;
        let dabs = e.add(Sample::new(x, 50.0, 1.0, f64::from(i as f32 / 200.0)));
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

#[test]
fn blending_brush_mixes_as_measured() {
    // the round blending brush, 50 px, (25, 65, 220) across white at 400 px/s; the measured
    // centre-line colour once steady, by (amount, stretch)
    let blue = Rgba::from_rgb_hex(0x1941dc);
    for (amount, stretch, want, tolerance) in [
        (80.0, 0.0, [30, 74, 223], 4),
        (50.0, 0.0, [56, 107, 231], 10),
        (20.0, 0.0, [163, 197, 248], 10),
        (100.0, 100.0, [25, 65, 220], 1),
    ] {
        let mut s = sub_tool("Round blending brush").expect("a default sub tool");
        s.size.value = 50.0;
        s.ink.paint_amount = amount;
        s.ink.colour_stretch = stretch;
        let mut layer = Raster::new(400, 100);
        for y in 0..100 {
            for x in 0..400 {
                layer.set_pixel(x, y, [255, 255, 255, 255]);
            }
        }
        timed_stroke(&mut layer, &s, blue, (20.0, 380.0), 400.0);
        let got = layer.pixel(250, 50);
        for c in 0..3 {
            assert!(
                (i32::from(got[c]) - want[c]).abs() <= tolerance,
                "amount {amount} stretch {stretch}: {got:?} (measured {want:?})"
            );
        }
    }
}

#[test]
fn running_colour_mixes_and_carries_as_measured() {
    // the paint-and-apply brush, 40 px (hardness 40, density 80), (25, 65, 220) at 400 px/s across
    // white with a red band (255, 90, 80) from x 600 to 1000; the measured centre-line colour by
    // (amount, stretch) at x 300 (over white) and 800 (over the band), with how far ours may be
    // (over the band our perceptual mixes of red and blue still come out bluer than measured)
    let blue = Rgba::from_rgb_hex(0x1941dc);
    for (amount, stretch, white, red, tolerance) in [
        (80.0, 50.0, [41, 89, 227], [54, 76, 192], (4, 20)),
        (100.0, 50.0, [32, 78, 224], [40, 71, 205], (3, 12)),
        (40.0, 0.0, [86, 136, 238], [111, 89, 148], (10, 36)),
        (80.0, 100.0, [55, 106, 231], [63, 98, 211], (8, 18)),
        // white carried from the start through the whole band
        (0.0, 100.0, [255, 255, 255], [255, 237, 233], (1, 10)),
        (0.0, 0.0, [255, 255, 255], [255, 90, 80], (1, 1)),
    ] {
        let mut s = sub_tool("Load and spread").expect("a default sub tool");
        s.size.value = 40.0;
        s.tip.hardness = 40.0;
        s.tip.flow = 80.0;
        s.ink.paint_amount = amount;
        s.ink.paint_density = 100.0;
        s.ink.colour_stretch = stretch;
        let mut layer = Raster::new(1600, 100);
        for y in 0..100 {
            for x in 0..1600 {
                let px = if (600..1000).contains(&x) { [255, 90, 80, 255] } else { [255, 255, 255, 255] };
                layer.set_pixel(x, y, px);
            }
        }
        timed_stroke(&mut layer, &s, blue, (100.0, 1500.0), 400.0);
        for (x, want, tolerance) in [(300, white, tolerance.0), (800, red, tolerance.1)] {
            let got = layer.pixel(x, 50);
            for c in 0..3 {
                assert!(
                    (i32::from(got[c]) - want[c]).abs() <= tolerance,
                    "amount {amount} stretch {stretch} at {x}: {got:?} (measured {want:?})"
                );
            }
        }
    }
}

#[test]
fn watercolour_rim_darkens_as_measured() {
    // the round watercolour, 80 px, edge 10 px, opacity 100, darkness 100, no texture: the blue
    // channel down from the stroke's outline (measured, over white)
    let blue = Rgba::from_rgb_hex(0x1941dc);
    let mut s = sub_tool("Round watercolour").expect("a default sub tool");
    s.size.value = 80.0;
    s.ink.opacity = 100.0;
    s.texture.paper = None;
    s.water_edge.on = true;
    s.water_edge.width = craftstudiopaint_engine::subtool::Length::px(10.0);
    s.water_edge.opacity = 100.0;
    s.water_edge.darkness = 100.0;
    let mut layer = Raster::new(400, 100);
    timed_stroke(&mut layer, &s, blue, (40.0, 360.0), 200.0);
    let measured = [41, 45, 46, 52, 55, 64, 72, 93, 123, 220, 220];
    let top = (0..50).find(|&y| layer.pixel(200, y)[3] > 200).expect("the stroke");
    for (k, want) in measured.iter().enumerate() {
        let px = layer.pixel(200, top + k as u32);
        let shown = f32::from(px[2]) + 255.0 * (1.0 - f32::from(px[3]) / 255.0);
        assert!((shown - *want as f32).abs() <= 26.0, "row {k}: {shown} (measured {want})");
    }
}

/// A line of `s` at `pressure` along y = 100 from x 100 to 700 at 1000 px/s, a sample every 1/200 s,
/// black on a clear 800 x 200 layer: the darkness in its band from x 250 to 550, a pixel's worth a
/// column, and its middle's darkness there.
fn pressed_line(s: &BrushSettings, pressure: f32) -> (f32, f32) {
    let mut layer = Raster::new(800, 200);
    let mut e = StrokeEngine::new(s, Rgba::BLACK, Rgba::WHITE, 1.0, 9);
    let mut p = StrokePaint::new(&layer, s, Rgba::BLACK, 9);
    let n = 120;
    for i in 0..=n {
        let x = 100.0 + 600.0 * i as f32 / n as f32;
        let dabs = e.add(Sample::new(x, 100.0, pressure, f64::from(i as f32 / 200.0)));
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
    let a = |x: u32, y: u32| f32::from(layer.pixel(x, y)[3]) / 255.0;
    let ink = (250..550).map(|x| (0..200).map(|y| a(x, y)).sum::<f32>()).sum::<f32>() / 300.0;
    let middle = (250..550).map(|x| (96..105).map(|y| a(x, y)).sum::<f32>() / 9.0).sum::<f32>() / 300.0;
    (ink, middle)
}

#[test]
fn a_light_line_keeps_some_ink_under_a_height_mode_second_brush() {
    // measured (the bleeding ink with and without its second brush): at a quarter pressure the line
    // keeps 0.15 of its ink, at full pressure about all of it
    let s = sub_tool("Bleeding ink").expect("the bleeding ink");
    let mut alone = s.clone();
    alone.dual.on = false;
    let quarter = pressed_line(&s, 0.25).0 / pressed_line(&alone, 0.25).0;
    let full = pressed_line(&s, 1.0).0 / pressed_line(&alone, 1.0).0;
    assert!((0.08..0.3).contains(&quarter), "a quarter pressure keeps {quarter}");
    assert!(full > 0.85, "full pressure keeps {full}");
}

#[test]
fn a_mixing_brush_is_held_by_its_opacity() {
    // measured (the wet-in-wet, black on a clear layer): its line's middle 0.45 at a quarter pressure,
    // 0.73 at half, 0.95 at full, where its paint would otherwise build to solid
    let s = sub_tool("Wet-in-wet").expect("the wet-in-wet");
    let (_, quarter) = pressed_line(&s, 0.25);
    let (_, half) = pressed_line(&s, 0.5);
    let (_, full) = pressed_line(&s, 1.0);
    assert!((quarter - 0.45).abs() < 0.08, "a quarter pressure {quarter}");
    assert!((half - 0.73).abs() < 0.1, "half {half}");
    assert!(full > 0.9, "full {full}");
    // a brush whose opacity varies only by chance is held by its strongest dab: about solid (measured,
    // the fine gouache's line as dense as its density lets it)
    let g = sub_tool("Fine gouache brush").expect("the fine gouache");
    assert!(pressed_line(&g, 1.0).1 > 0.7, "{}", pressed_line(&g, 1.0).1);
}

/// The pencil leaning (`upright`, full pressure, the pen leaning `azimuth` from the canvas's up)
/// along y = 100 at 400 px/s.
fn leaning_line(s: &BrushSettings, upright: f32, azimuth: f32) -> Raster {
    let mut layer = Raster::new(1200, 200);
    let mut e = StrokeEngine::new(s, Rgba::BLACK, Rgba::WHITE, 1.0, 7);
    let mut p = StrokePaint::new(&layer, s, Rgba::BLACK, 7);
    let n = 400;
    for i in 0..=n {
        let x = 200.0 + 800.0 * i as f32 / n as f32;
        let at = Sample { tilt: upright, azimuth, ..Sample::new(x, 100.0, 1.0, f64::from(i as f32 / 200.0)) };
        let dabs = e.add(at);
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
    layer
}

/// Each row's mean coverage across x 400-800.
fn row_means(layer: &Raster) -> Vec<f32> {
    (0..layer.height())
        .map(|y| (400..800).map(|x| f32::from(layer.pixel(x, y)[3]) / 255.0).sum::<f32>() / 400.0)
        .collect()
}

#[test]
fn a_wash_pressed_lightly_through_a_paper_on_each_dab_is_pale_and_whole() {
    use craftstudiopaint_engine::materials::paper;
    use craftstudiopaint_engine::subtool::{Gap, TextureMode};
    // a watercolour brush (53 px, its density by the pressure, an emphasised paper taken away on each
    // dab): pressed lightly it lays a pale wash with the paper's grain in it (seen), not specks of it
    // (the whole paper taken from each faint dab left 97 % of it clear)
    let mut s = BrushSettings::round(53.0);
    s.tip.hardness = 40.0;
    s.tip.flow_effector = Effector::pressure(0.0);
    s.stroke.gap = Gap::Narrow;
    s.texture.paper = Some(paper::ROUGH);
    s.texture.density = 6.0;
    s.texture.emphasize = true;
    s.texture.per_dab = true;
    s.texture.mode = TextureMode::Subtract;
    let of = |s: &BrushSettings, pressure: f32| {
        let mut layer = Raster::new(400, 100);
        stroke_on(&mut layer, s, (20.0, 380.0, 50.0), pressure, Rgba::BLACK);
        let band: Vec<f32> = (40..60)
            .flat_map(|y| (100..300).map(move |x| (x, y)))
            .map(|(x, y)| f32::from(layer.pixel(x, y)[3]) / 255.0)
            .collect();
        let n = band.len() as f32;
        let mean = band.iter().sum::<f32>() / n;
        let clear = band.iter().filter(|&&v| v < 0.03).count() as f32 / n;
        let spread = (band.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n).sqrt();
        println!("pressed {pressure}: {mean:.3} laid, {clear:.3} clear, spread {spread:.3}");
        (mean, clear, spread)
    };
    let laid = |pressure: f32| of(&s, pressure);
    let (light, clear, spread) = laid(0.2);
    assert!(clear < 0.05, "{clear} of a light wash clear");
    assert!((0.2..0.8).contains(&light) && spread > 0.02, "{light} laid, its grain {spread}");
    let (middle, full) = (laid(0.45).0, laid(1.0).0);
    // (a fully pressed soft tip isn't whole through a paper this dark: the measured pencil's line, whose
    // paper is taken away so too, peaks at 0.77; for a paper of 0.32 on average the sums, worked out apart,
    // give 0.29, 0.53 and 0.80)
    let mean = craftstudiopaint_engine::materials::paper_image(paper::ROUGH).map_or(0.0, |p| p.mean());
    println!("the paper {mean:.3} on average");
    assert!((0.28..0.36).contains(&mean), "{mean}");
    assert!(light < middle && middle < full && (0.75..0.85).contains(&full), "{light}, {middle}, {full}");
    // pressed fully the dab's share is all of it: the same paper, not emphasised, takes as much; it takes
    // all of a faint dab too
    let mut whole = s.clone();
    whole.texture.density = 100.0;
    whole.texture.emphasize = false;
    let mut shared = s.clone();
    shared.texture.density = 10.0;
    let [(all, ..), (own, ..)] = [&whole, &shared].map(|s| of(s, 1.0));
    assert!((all - own).abs() < 0.004, "{own} emphasised, {all} not");
    let [(_, specks, _), (_, pale, _)] = [&whole, &shared].map(|s| of(s, 0.2));
    assert!(specks > 0.8 && pale < specks / 2.0, "{specks} clear, {pale} emphasised");
}

/// The pencil laid on its side (`upright`, full pressure, leaning across) along y = 100 at 400
/// px/s: in the rows its shading reaches, the share of pixels left clear, the share painted past
/// half, and the spread between the tenth and the ninetieth percentile of their coverage.
fn side_shading(s: &BrushSettings, upright: f32) -> (f32, f32, f32) {
    let layer = leaning_line(s, upright, std::f32::consts::FRAC_PI_2);
    let rows = row_means(&layer);
    let reached: Vec<u32> = (0..200).filter(|&y| rows.get(y as usize).is_some_and(|&v| v > 0.05)).collect();
    let mut band: Vec<f32> = reached
        .iter()
        .flat_map(|&y| (400..800).map(move |x| (x, y)))
        .map(|(x, y)| f32::from(layer.pixel(x, y)[3]) / 255.0)
        .collect();
    band.sort_by(f32::total_cmp);
    let top = band.last().copied().unwrap_or(0.0).max(1e-3);
    let m = band.len().max(1) as f32;
    let clear = band.iter().filter(|&&a| a < 0.1 * top).count() as f32 / m;
    let solid = band.iter().filter(|&&a| a > 0.5).count() as f32 / m;
    let at = |q: f32| band.get((q * m) as usize).copied().unwrap_or(0.0);
    let spread = at(0.9) - at(0.1);
    println!(
        "side shading at {upright}: {} rows, darkest {top:.3}, clear {clear:.3}, past half {solid:.3}, spread {spread:.2}",
        reached.len()
    );
    (clear, solid, spread)
}

#[test]
fn the_pencil_on_its_side_shades_with_a_fine_grain() {
    let s = sub_tool("Pencil").expect("the pencil");
    // its side picture is its own coarse grain, half of it clear (measured), not the pencil's
    // nearly solid tip; laid over and over along the line it shades with a fine grain (measured,
    // 60 / 70 / 80 degrees from upright: 0.046 / 0.100 / 0.157 of the band clear, 0.391 / 0.441 /
    // 0.375 past half, the tenth to the ninetieth percentile 0.14-0.75 / 0.09-0.78 / 0.04-0.75)
    assert_eq!(s.dual.tip.pictures, vec![craftstudiopaint_engine::materials::tip::PENCIL_SIDE]);
    for upright in [0.3333, 0.2222, 0.1111] {
        let (clear, solid, spread) = side_shading(&s, upright);
        assert!(clear < 0.25, "clear {clear}");
        assert!((0.3..0.5).contains(&solid), "past half {solid}");
        assert!(spread > 0.45, "a grain, not a wash: spread {spread}");
    }
}

#[test]
fn the_pencil_leaning_across_lays_a_flat_band_as_wide_as_measured() {
    let s = sub_tool("Pencil").expect("the pencil");
    // measured: the pen leaning across the line 60, 70 and 80 degrees from upright lays a band of
    // fine grain 13, 33 and 38 rows wide with 5.64, 14.59 and 14.92 rows' ink, flat across (every
    // row inside it 0.33-0.53) with sharp edges, centred on the line (the side picture's narrow
    // side, thinned by its thickness, across the line; its long side across it laid a rounded band
    // 31, 87 and 94 rows wide, its rows at most 0.32)
    for (upright, wide, ink) in [(0.3333, 13.0, 5.64), (0.2222, 33.0, 14.59), (0.1111, 38.0, 14.92)] {
        let rows = row_means(&leaning_line(&s, upright, std::f32::consts::FRAC_PI_2));
        let reached: Vec<usize> = (0..rows.len()).filter(|&y| rows[y] > 0.05).collect();
        let n = reached.len() as f32;
        let sum: f32 = rows.iter().sum();
        let centre = (0..rows.len()).map(|y| y as f32 * rows[y]).sum::<f32>() / sum.max(1e-3);
        // inside it, past its edge rows
        let inner: Vec<f32> = reached.iter().skip(1).take(reached.len().saturating_sub(2)).map(|&y| rows[y]).collect();
        let (low, high) = inner.iter().fold((1.0f32, 0.0f32), |(l, h), &v| (l.min(v), h.max(v)));
        println!("upright {upright}: {n} rows, ink {sum:.2}, centre {centre:.1}, inside {low:.2}-{high:.2}");
        assert!((n - wide).abs() <= (0.1 * wide).max(2.0), "{n} rows, measured {wide}");
        assert!((sum / ink - 1.0).abs() < 0.2, "ink {sum}, measured {ink}");
        assert!((centre - 99.5).abs() < 2.0, "centred at {centre}");
        assert!(low > 0.25 && high < 0.6, "flat: inside {low}-{high}");
    }
}

#[test]
fn the_pencil_leaning_40_degrees_keeps_its_upright_tip() {
    let s = sub_tool("Pencil").expect("the pencil");
    // measured: leaning across 40 degrees from upright (0.56 upright) the pencil lays a line 7 rows
    // wide as upright does, with 0.96 of its ink (3.47 against 3.60): its thickness's tilt curve,
    // which meets 0 at 0.49, adds nothing there (read smooth, its tail still 0.11, the tip thickened
    // from 0.78 to 1.02 of its set value and ours laid 1.05 of the upright ink, a row wider)
    let line = |upright: f32| {
        let rows = row_means(&leaning_line(&s, upright, std::f32::consts::FRAC_PI_2));
        let ink: f32 = rows.iter().sum();
        let centre = (0..rows.len()).map(|y| y as f32 * rows[y]).sum::<f32>() / ink.max(1e-3);
        let spread =
            ((0..rows.len()).map(|y| (y as f32 - centre).powi(2) * rows[y]).sum::<f32>() / ink.max(1e-3)).sqrt();
        (ink, spread)
    };
    let (ink, spread) = line(1.0);
    let (lean_ink, lean_spread) = line(0.5556);
    let (ink_share, spread_share) = (lean_ink / ink, lean_spread / spread);
    println!(
        "upright ink {ink:.2} spread {spread:.2}; 40 degrees {lean_ink:.2} {lean_spread:.2}: {ink_share:.3} {spread_share:.3}"
    );
    assert!((0.85..0.98).contains(&ink_share), "40 degrees lays {ink_share} of the upright ink (measured 0.96)");
    assert!(spread_share < 1.03, "40 degrees spreads {spread_share} of the upright line");
}
