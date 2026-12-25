//! How long each filter and correction takes over a whole canvas. Run by hand:
//! `cargo test -p craftstudiopaint-engine --release --test filter_speed -- --ignored --nocapture`
//! (`FILTER_SIZES=1600x1200` for one size alone). The bound is loose; the printed table is the number
//! to watch.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::time::Instant;

use craftstudiopaint_engine::adjust::{Correction, Curve, Levels, histogram};
use craftstudiopaint_engine::distort::{Area, Waves};
use craftstudiopaint_engine::filters::{Direction, Distortion, Filter};
use craftstudiopaint_engine::raster::{Raster, TILE};

/// An opaque picture of soft colours with fine grain, a clear corner.
fn picture(width: u32, height: u32) -> Raster {
    Raster::by_tile(width, height, |tx, ty| {
        if tx < 3 && ty < 3 {
            return None;
        }
        let mut px = Vec::with_capacity((TILE * TILE * 4) as usize);
        for y in ty * TILE..(ty + 1) * TILE {
            for x in tx * TILE..(tx + 1) * TILE {
                let grain = (x.wrapping_mul(7919) ^ y.wrapping_mul(104_729)).wrapping_mul(2_654_435_761) >> 28;
                let wave = |k: f32, p: f32| (110.0 + 90.0 * (k * (x as f32 + 1.7 * y as f32) + p).sin()) as u32;
                px.extend(
                    [wave(0.011, 0.0) + grain, wave(0.007, 2.0) + grain, wave(0.013, 4.0) + grain, 255]
                        .map(|v| v as u8),
                );
            }
        }
        Some(px.into_boxed_slice())
    })
}

#[test]
#[ignore = "timed"]
fn every_filter_and_correction_over_a_whole_canvas() {
    let area = Area::default();
    let filters = [
        ("Blur", Filter::Blur),
        ("Blur strong", Filter::BlurStrong),
        ("Gaussian 6", Filter::Gaussian { strength: 6.0 }),
        ("Gaussian 40", Filter::Gaussian { strength: 40.0 }),
        ("Gaussian 200", Filter::Gaussian { strength: 200.0 }),
        ("Motion 10", Filter::Motion { strength: 10.0, angle: 30.0, direction: Direction::Both, smooth: false }),
        ("Radial 10", Filter::Radial { strength: 10.0, direction: Direction::Both, smooth: false, centre: None }),
        ("Sharpen", Filter::Sharpen),
        ("Unsharp 20", Filter::Unsharp { radius: 20.0, strength: 100.0, threshold: 0.0 }),
        ("Line width 10", Filter::LineWidth { thicken: true, scale: 10.0, at_least_one: false }),
        ("Mosaic 24", Filter::Mosaic { size: 24.0 }),
        ("Perlin", Filter::Perlin { scale: 100.0, amplitude: 1.0, attenuation: 0.5, repeat: 4.0, offset: (0.0, 0.0) }),
        ("Pinch", Filter::Distort(Distortion::Pinch { strength: 40.0, area })),
        ("Twirl", Filter::Distort(Distortion::Twirl { twist: 90.0, tension: 1.0, area })),
        ("Ripple", Filter::Distort(Distortion::Ripple { rotation: 20.0, waves: 6.0, area })),
        ("ZigZag", Filter::Distort(Distortion::ZigZag { angle: 30.0, height: 20.0, waves: 6.0 })),
        ("Polar", Filter::Distort(Distortion::Polar { method: 0 })),
        ("Curved", Filter::Distort(Distortion::Curved { strength: 50.0, cylinder: false, angle: 0.0, area })),
        ("Fish-eye", Filter::Distort(Distortion::FishEye { distortion: 50.0, area })),
        ("Wave", Filter::Distort(Distortion::Wave(Waves::default()))),
        ("Geometric", Filter::Distort(Distortion::Geometric { distortion: 0.5, scale: 100.0, centre: None })),
        (
            "Panorama",
            Filter::Distort(Distortion::Panorama { distortion: 50.0, angle: 0.0, scale: 100.0, centre: None }),
        ),
    ];
    let bent = Curve { points: vec![(0.0, 0.0), (100.0, 160.0), (255.0, 255.0)] };
    let corrections = [
        ("Brightness", Correction::BrightnessContrast { brightness: 20.0, contrast: 20.0 }),
        ("Hue", Correction::HueSaturation { hue: 40.0, saturation: 20.0, luminosity: 5.0 }),
        ("Posterize", Correction::Posterize { levels: 6 }),
        ("Reverse", Correction::Reverse),
        ("Levels", Correction::Levels([Levels::default(); 4])),
        ("Tone curve", Correction::ToneCurve([bent, Curve::default(), Curve::default(), Curve::default()])),
        ("Balance", Correction::ColourBalance { levels: [[10.0, 0.0, 0.0]; 3], keep: true }),
        ("Binarize", Correction::Binarize { threshold: 128, keep_alpha: false }),
    ];
    let sizes = std::env::var("FILTER_SIZES").unwrap_or_else(|_| "1600x1200,4000x6000".to_owned());
    for size in sizes.split(',') {
        let (w, h) = size.split_once('x').expect("WxH");
        let src = picture(w.parse().unwrap(), h.parse().unwrap());
        let timed = |name: &str, work: &dyn Fn() -> Raster| {
            let t = Instant::now();
            let out = work();
            let ms = t.elapsed().as_secs_f64() * 1e3;
            std::hint::black_box(&out);
            eprintln!("{size} {name:<14} {ms:8.0} ms");
        };
        for (name, f) in &filters {
            timed(name, &|| f.apply(&src, None));
        }
        for (name, c) in &corrections {
            timed(name, &|| c.apply(&src, None));
        }
        let t = Instant::now();
        std::hint::black_box(histogram(&src));
        eprintln!("{size} {:<14} {:8.0} ms", "histogram", t.elapsed().as_secs_f64() * 1e3);
    }
}
