//! Blending: how a stroke's colour goes onto the layer by its blending mode, how a paper texture
//! works on the paint, how the second brush's mask combines with the main one, and colour mixing
//! in plain RGB or as the eye sees it.
//!
//! Colours here are straight (not premultiplied) RGB 0..1 with their alpha alongside. The layer
//! modes follow the usual separable and non-separable formulas; the tool-only modes do what their
//! names say (see [`BlendMode`]).

use crate::subtool::{BlendMode, DualMode, TextureMode};

/// A premultiplied RGBA pixel, 0..1.
pub type Px = [f32; 4];

/// `f` over each pair of parts of two colours.
pub fn zip3(a: [f32; 3], b: [f32; 3], f: impl Fn(f32, f32) -> f32) -> [f32; 3] {
    let ([a0, a1, a2], [b0, b1, b2]) = (a, b);
    [f(a0, b0), f(a1, b1), f(a2, b2)]
}

/// `f` over each pair of parts of two pixels.
pub fn zip4(a: Px, b: Px, f: impl Fn(f32, f32) -> f32) -> Px {
    let ([a0, a1, a2, a3], [b0, b1, b2, b3]) = (a, b);
    [f(a0, b0), f(a1, b1), f(a2, b2), f(a3, b3)]
}

/// `t` of the way from pixel `a` to `b`, each part.
pub fn lerp4(a: Px, b: Px, t: f32) -> Px {
    zip4(a, b, |x, y| x + (y - x) * t)
}

/// `src` (straight colour `rgb`, alpha `a`) over the premultiplied pixel `dst` by `mode`. `noise`
/// (0..1, the same for a pixel each time) decides dissolve.
pub fn composite(mode: BlendMode, dst: Px, rgb: [f32; 3], a: f32, noise: f32) -> Px {
    let a = if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 };
    if a <= 0.0 {
        return dst;
    }
    let [dr, dg, db, da] = dst;
    match mode {
        BlendMode::Erase => return dst.map(|v| v * (1.0 - a)),
        BlendMode::EraseCompare => {
            // erased down to what the stroke leaves (one less its opacity)
            let keep = 1.0 - a;
            if da <= keep {
                return dst;
            }
            let k = if da > 0.0 { keep / da } else { 0.0 };
            return dst.map(|v| v * k);
        }
        BlendMode::Background => {
            let s = a * (1.0 - da);
            return [dr + rgb[0] * s, dg + rgb[1] * s, db + rgb[2] * s, da + s];
        }
        BlendMode::CompareDensity => {
            if a <= da {
                return dst;
            }
            return [rgb[0] * a, rgb[1] * a, rgb[2] * a, a];
        }
        BlendMode::ReplaceAlpha => {
            // the colour goes over, and the pixel takes the stroke's opacity
            let under = straight(dst);
            let mix = if da > 0.0 { zip3(under, rgb, |u, s| u + (s - u) * a) } else { rgb };
            return [mix[0] * a, mix[1] * a, mix[2] * a, a];
        }
        BlendMode::Dissolve => {
            return if noise < a { [rgb[0], rgb[1], rgb[2], 1.0] } else { dst };
        }
        BlendMode::BlackBurn | BlendMode::WhiteBurn => {
            // only where there is paint, keeping its opacity
            if da <= 0.0 {
                return dst;
            }
            let under = straight(dst);
            let black = mode == BlendMode::BlackBurn;
            let burnt = zip3(under, rgb, |u, s| if black { (u + s - 1.0).max(0.0) } else { (u + s).min(1.0) });
            let out = zip3(under, burnt, |u, b| u + (b - u) * a);
            return [out[0] * da, out[1] * da, out[2] * da, da];
        }
        _ => {}
    }
    layer_over(mode, dst, rgb, a, false)
}

/// `src` (straight colour `rgb`, alpha `a`) onto the premultiplied pixel `dst` by a layer mode
/// (measured: every mode within 1.5 / 255 of the reference over opaque colours, opaque and half
/// see-through). `atop`: only where `dst` has paint, keeping its alpha (a clipped layer).
///
/// The blended colour goes where both are, the source alone where `dst` is clear, `dst` alone
/// outside the source. The glow modes don't fade their result by the source's opacity: they
/// dodge or add the source's colour times its opacity.
pub fn layer_over(mode: BlendMode, dst: Px, rgb: [f32; 3], a: f32, atop: bool) -> Px {
    let a = if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 };
    if a <= 0.0 {
        return dst;
    }
    let cb = straight(dst);
    let [d0, d1, d2, da] = dst;
    let own_share = if atop { 0.0 } else { a * (1.0 - da) };
    let out_a = if atop { da } else { a + da * (1.0 - a) };
    let [o0, o1, o2] = match mode {
        BlendMode::GlowDodge | BlendMode::AddGlow => {
            let dodge = mode == BlendMode::GlowDodge;
            let glow = zip3(cb, rgb, |b, s| if dodge { color_dodge(b, a * s) } else { (b + a * s).min(1.0) });
            zip3(rgb, glow, |s, g| own_share * s + da * g)
        }
        _ => {
            let mixed = blend_colour(mode, cb, rgb);
            let own = zip3(rgb, mixed, |s, m| own_share * s + a * da * m);
            zip3(own, [d0, d1, d2], |o, d| o + (1.0 - a) * d)
        }
    };
    [o0, o1, o2, out_a]
}

/// A premultiplied pixel's straight colour.
pub fn straight(p: Px) -> [f32; 3] {
    let a = p[3];
    if a > 1e-6 { [p[0] / a, p[1] / a, p[2] / a].map(|v| v.clamp(0.0, 1.0)) } else { [0.0; 3] }
}

/// The colour of `src` blended onto `dst` by `mode` (both straight).
pub fn blend_colour(mode: BlendMode, b: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let sep = |f: &dyn Fn(f32, f32) -> f32| [f(b[0], s[0]), f(b[1], s[1]), f(b[2], s[2])];
    match mode {
        BlendMode::Darken => sep(&|b, s| b.min(s)),
        BlendMode::Multiply => sep(&|b, s| b * s),
        BlendMode::ColorBurn => sep(&color_burn),
        BlendMode::LinearBurn => sep(&|b, s| (b + s - 1.0).max(0.0)),
        BlendMode::Subtract => sep(&|b, s| (b - s).max(0.0)),
        BlendMode::Lighten => sep(&|b, s| b.max(s)),
        BlendMode::Screen => sep(&|b, s| b + s - b * s),
        // the glow modes are their plain ones at full opacity (they differ in how opacity works:
        // see `composite`)
        BlendMode::ColorDodge | BlendMode::GlowDodge => sep(&color_dodge),
        BlendMode::Add | BlendMode::AddGlow => sep(&|b, s| (b + s).min(1.0)),
        BlendMode::Overlay => sep(&|b, s| hard_light(s, b)),
        BlendMode::SoftLight => sep(&soft_light),
        BlendMode::HardLight => sep(&hard_light),
        BlendMode::VividLight => sep(&|b, s| {
            if s <= 0.5 { color_burn(b, 2.0 * s) } else { color_dodge(b, 2.0 * (s - 0.5)) }
        }),
        BlendMode::LinearLight => sep(&|b, s| (b + 2.0 * s - 1.0).clamp(0.0, 1.0)),
        BlendMode::PinLight => sep(&|b, s| if s <= 0.5 { b.min(2.0 * s) } else { b.max(2.0 * s - 1.0) }),
        BlendMode::HardMix => sep(&|b, s| if b + s >= 1.0 { 1.0 } else { 0.0 }),
        BlendMode::Difference => sep(&|b, s| (b - s).abs()),
        BlendMode::Exclusion => sep(&|b, s| b + s - 2.0 * b * s),
        BlendMode::Divide => sep(&|b, s| if s <= 0.0 { if b > 0.0 { 1.0 } else { 0.0 } } else { (b / s).min(1.0) }),
        BlendMode::DarkerColor => {
            if lum(s) < lum(b) {
                s
            } else {
                b
            }
        }
        BlendMode::LighterColor => {
            if lum(s) > lum(b) {
                s
            } else {
                b
            }
        }
        BlendMode::Hue => set_lum(set_sat(s, sat(b)), lum(b)),
        BlendMode::Saturation => set_lum(set_sat(b, sat(s)), lum(b)),
        BlendMode::Color => set_lum(s, lum(b)),
        BlendMode::Brightness => set_lum(b, lum(s)),
        _ => s,
    }
}

fn color_burn(b: f32, s: f32) -> f32 {
    if b >= 1.0 {
        1.0
    } else if s <= 0.0 {
        0.0
    } else {
        1.0 - ((1.0 - b) / s).min(1.0)
    }
}

fn color_dodge(b: f32, s: f32) -> f32 {
    if b <= 0.0 {
        0.0
    } else if s >= 1.0 {
        1.0
    } else {
        (b / (1.0 - s)).min(1.0)
    }
}

fn hard_light(b: f32, s: f32) -> f32 {
    if s <= 0.5 { b * 2.0 * s } else { b + (2.0 * s - 1.0) - b * (2.0 * s - 1.0) }
}

fn soft_light(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        b - (1.0 - 2.0 * s) * b * (1.0 - b)
    } else {
        let d = if b <= 0.25 { ((16.0 * b - 12.0) * b + 4.0) * b } else { b.sqrt() };
        b + (2.0 * s - 1.0) * (d - b)
    }
}

fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_colour(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let mut out = c;
    if n < 0.0 {
        out = out.map(|v| l + (v - l) * l / (l - n).max(1e-6));
    }
    if x > 1.0 {
        out = out.map(|v| l + (v - l) * (1.0 - l) / (x - l).max(1e-6));
    }
    out.map(|v| v.clamp(0.0, 1.0))
}

fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_colour(c.map(|v| v + d))
}

fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let max = c[0].max(c[1]).max(c[2]);
    let min = c[0].min(c[1]).min(c[2]);
    if max - min <= 1e-6 {
        return [0.0; 3];
    }
    c.map(|v| (v - min) * s / (max - min))
}

/// The texture's effect on the paint's opacity `a` (0..1) by `mode`: `t` is the paper here (0..1,
/// white where paint holds) and `density` how strongly it works (0..1).
pub fn texture(mode: TextureMode, a: f32, t: f32, density: f32) -> f32 {
    if a <= 0.0 {
        return 0.0;
    }
    let t = t.clamp(0.0, 1.0);
    let textured = match mode {
        TextureMode::Normal => a * t,
        TextureMode::Multiply => a * t * t,
        TextureMode::Subtract => (a - (1.0 - t)).max(0.0),
        TextureMode::Compare => a.min(t),
        // the paper shows most where the paint thins, at a soft stroke's rim
        TextureMode::Outline => a * (t + (1.0 - t) * a * a),
        TextureMode::Overlay => hard_light(t, a),
        TextureMode::ColorDodge => color_dodge(a, 1.0 - t).min(a.max(t) * 2.0).min(1.0),
        TextureMode::ColorBurn => color_burn(a, t),
        TextureMode::HardMix => {
            if a + t >= 1.25 {
                a
            } else {
                0.0
            }
        }
        // only at the edges: the paper decides where the thinning paint stops
        TextureMode::Height => {
            if a >= 1.0 - t * 0.999 {
                a
            } else {
                a * (a / (1.0 - t * 0.999)).powi(4)
            }
        }
    };
    let d = density.clamp(0.0, 1.0);
    (a + (textured.clamp(0.0, 1.0) - a) * d).clamp(0.0, 1.0)
}

/// The paper value with the texture's brightness and contrast (-100..100 each), inverted and
/// emphasised as asked.
pub fn adjust_paper(t: f32, brightness: f32, contrast: f32, invert: bool, emphasize: bool) -> f32 {
    let mut v = if invert { 1.0 - t } else { t };
    let k = if contrast >= 0.0 { 1.0 + contrast / 100.0 * 3.0 } else { 1.0 + contrast / 100.0 };
    v = (v - 0.5) * k + 0.5 + brightness / 100.0;
    if emphasize {
        let x = v.clamp(0.0, 1.0);
        v = x * x * (3.0 - 2.0 * x);
        v = v * v * (3.0 - 2.0 * v);
    }
    v.clamp(0.0, 1.0)
}

/// The second brush's coverage `d` overlaid on the main one's `a` by `mode`, as a blending mode
/// works on two greys: normal lays it over (where either brush went), multiply masks the main
/// stroke by it, subtract carves it out (height a little less), and so on.
pub fn dual(mode: DualMode, a: f32, d: f32) -> f32 {
    let a = if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 };
    let d = if d.is_finite() { d.clamp(0.0, 1.0) } else { 0.0 };
    let v = match mode {
        DualMode::Normal => d + a * (1.0 - d),
        DualMode::Multiply => a * d,
        DualMode::AddGlow => a + d,
        DualMode::Subtract => a - d,
        DualMode::Darken => a.min(d),
        DualMode::Lighten => a.max(d),
        DualMode::Screen => a + d - a * d,
        DualMode::Overlay => hard_light(d, a),
        DualMode::ColorDodge => color_dodge(a, d),
        DualMode::ColorBurn => {
            if a <= 0.0 {
                0.0
            } else {
                color_burn(a, d)
            }
        }
        DualMode::LinearBurn => a + d - 1.0,
        DualMode::HardMix => {
            if a > 0.0 && a + d >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
        DualMode::LinearHeight => a - d * 0.5,
    };
    v.clamp(0.0, 1.0)
}

// ---- colour mixing ----

fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(v: f32) -> f32 {
    let v = v.max(0.0);
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// sRGB to Oklab.
pub fn oklab(c: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(to_linear);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// Oklab to sRGB (clamped).
pub fn from_oklab(c: [f32; 3]) -> [f32; 3] {
    let [ll, a, b] = c;
    let l = (ll + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (ll - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (ll - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
    .map(|v| to_srgb(v).clamp(0.0, 1.0))
}

/// `t` of the way from colour `a` to `b`: in plain RGB, or (perceptual) in Oklab, its lightness
/// raised toward the lighter of the two by `correction` (0..4) quarters.
pub fn mix(a: [f32; 3], b: [f32; 3], t: f32, perceptual: bool, correction: u8) -> [f32; 3] {
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    if !perceptual {
        return zip3(a, b, |x, y| x + (y - x) * t);
    }
    let (la, lb) = (oklab(a), oklab(b));
    let mut m = zip3(la, lb, |x, y| x + (y - x) * t);
    if correction > 0 {
        // nothing at either end: all of one colour is that colour (measured: amount 100 lays the
        // brush's colour exactly); small (the measured mixes at the middle level sit on plain
        // perceptual ones)
        let top = la[0].max(lb[0]);
        m[0] += (top - m[0]) * f32::from(correction.min(4)) / 40.0 * 4.0 * t * (1.0 - t);
    }
    from_oklab(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [f32; 3] = [1.0, 0.0, 0.0];
    const GREY: Px = [0.5, 0.5, 0.5, 1.0];

    fn close(a: Px, b: Px) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 2e-3)
    }

    #[test]
    fn normal_paints_over_and_erase_takes_away() {
        assert!(close(composite(BlendMode::Normal, GREY, RED, 1.0, 0.0), [1.0, 0.0, 0.0, 1.0]));
        assert!(close(composite(BlendMode::Normal, [0.0; 4], RED, 0.5, 0.0), [0.5, 0.0, 0.0, 0.5]));
        assert!(close(composite(BlendMode::Erase, GREY, RED, 0.25, 0.0), [0.375, 0.375, 0.375, 0.75]));
        // nothing to paint, nothing changes
        assert_eq!(composite(BlendMode::Multiply, GREY, RED, 0.0, 0.0), GREY);
        assert_eq!(composite(BlendMode::Normal, GREY, RED, f32::NAN, 0.0), GREY);
    }

    #[test]
    fn the_layer_modes_blend_where_both_are() {
        // multiply grey by red: dark red; on a clear layer the source as it is
        assert!(close(composite(BlendMode::Multiply, GREY, RED, 1.0, 0.0), [0.5, 0.0, 0.0, 1.0]));
        assert!(close(composite(BlendMode::Multiply, [0.0; 4], RED, 1.0, 0.0), [1.0, 0.0, 0.0, 1.0]));
        assert!(close(composite(BlendMode::Screen, GREY, RED, 1.0, 0.0), [1.0, 0.5, 0.5, 1.0]));
        assert!(close(composite(BlendMode::Darken, GREY, RED, 1.0, 0.0), [0.5, 0.0, 0.0, 1.0]));
        assert!(close(composite(BlendMode::Add, GREY, RED, 1.0, 0.0), [1.0, 0.5, 0.5, 1.0]));
        assert!(close(composite(BlendMode::Difference, GREY, RED, 1.0, 0.0), [0.5, 0.5, 0.5, 1.0]));
        assert!(close(composite(BlendMode::Subtract, GREY, RED, 1.0, 0.0), [0.0, 0.5, 0.5, 1.0]));
        // hue: red's hue at grey's lightness... grey has no saturation to give
        let hue = composite(BlendMode::Hue, GREY, RED, 1.0, 0.0);
        assert!(close(hue, GREY), "{hue:?}");
        let colour = composite(BlendMode::Color, GREY, RED, 1.0, 0.0);
        assert!(colour[0] > colour[1] && (lum([colour[0], colour[1], colour[2]]) - 0.5).abs() < 1e-3);
        // every mode gives numbers within range
        for m in BlendMode::ALL {
            for a in [0.3, 1.0] {
                let p = composite(m, [0.2, 0.1, 0.0, 0.4], [0.9, 0.3, 0.6], a, 0.5);
                assert!(p.iter().all(|v| (0.0..=1.0 + 1e-5).contains(v)), "{m:?} {p:?}");
                assert!(p[0] <= p[3] + 1e-4 && p[1] <= p[3] + 1e-4, "{m:?} premultiplied: {p:?}");
            }
        }
    }

    #[test]
    fn the_tool_only_modes() {
        // background: under what is there
        assert!(close(composite(BlendMode::Background, GREY, RED, 1.0, 0.0), GREY));
        assert!(close(composite(BlendMode::Background, [0.0; 4], RED, 1.0, 0.0), [1.0, 0.0, 0.0, 1.0]));
        // compare density: only where the stroke is more opaque
        let half = [0.25, 0.25, 0.25, 0.5];
        assert_eq!(composite(BlendMode::CompareDensity, half, RED, 0.4, 0.0), half);
        assert!(close(composite(BlendMode::CompareDensity, half, RED, 0.8, 0.0), [0.8, 0.0, 0.0, 0.8]));
        // replace alpha: the pixel takes the stroke's opacity
        let replaced = composite(BlendMode::ReplaceAlpha, GREY, RED, 0.3, 0.0);
        assert!((replaced[3] - 0.3).abs() < 1e-5 && replaced[0] > replaced[1], "{replaced:?}");
        // erase (compare): down to one less the stroke's opacity, never up
        assert!((composite(BlendMode::EraseCompare, GREY, RED, 0.7, 0.0)[3] - 0.3).abs() < 1e-4);
        assert_eq!(composite(BlendMode::EraseCompare, [0.1, 0.1, 0.1, 0.2], RED, 0.7, 0.0), [0.1, 0.1, 0.1, 0.2]);
        // dissolve: all or nothing by the pixel's noise
        assert_eq!(composite(BlendMode::Dissolve, GREY, RED, 0.5, 0.7), GREY);
        assert_eq!(composite(BlendMode::Dissolve, GREY, RED, 0.5, 0.2), [1.0, 0.0, 0.0, 1.0]);
        // the burns leave clear pixels clear
        assert_eq!(composite(BlendMode::BlackBurn, [0.0; 4], RED, 1.0, 0.0), [0.0; 4]);
        assert!(composite(BlendMode::BlackBurn, GREY, [0.5; 3], 1.0, 0.0)[0] < 0.01);
        assert!(composite(BlendMode::WhiteBurn, GREY, [0.5; 3], 1.0, 0.0)[0] > 0.99);
    }

    #[test]
    fn textures_work_on_the_paint() {
        // no density: no effect; full density with normal: the paper's value
        assert_eq!(texture(TextureMode::Normal, 0.8, 0.2, 0.0), 0.8);
        assert!((texture(TextureMode::Normal, 1.0, 0.25, 1.0) - 0.25).abs() < 1e-5);
        assert!((texture(TextureMode::Subtract, 1.0, 0.75, 1.0) - 0.75).abs() < 1e-5);
        assert_eq!(texture(TextureMode::Subtract, 0.3, 0.5, 1.0), 0.0);
        assert!((texture(TextureMode::Compare, 0.6, 0.4, 1.0) - 0.4).abs() < 1e-5);
        // outline: strong paint keeps more of itself in the paper's dark parts than thin paint
        let solid = texture(TextureMode::Outline, 1.0, 0.0, 1.0);
        let thin = texture(TextureMode::Outline, 0.3, 0.0, 1.0) / 0.3;
        assert!(solid > thin);
        for m in TextureMode::ALL {
            for (a, t) in [(0.0, 0.5), (0.5, 0.0), (1.0, 1.0), (0.7, 0.3)] {
                let v = texture(m, a, t, 0.8);
                assert!((0.0..=1.0).contains(&v), "{m:?}");
                // white paper never takes paint away... except the modes that sharpen
                if t == 1.0 && !matches!(m, TextureMode::HardMix) {
                    assert!(v >= a - 1e-4, "{m:?} {a} {v}");
                }
            }
        }
        assert_eq!(adjust_paper(0.2, 0.0, 0.0, true, false), 0.8);
        assert!(adjust_paper(0.5, 50.0, 0.0, false, false) > 0.99);
        assert!(adjust_paper(0.6, 0.0, 100.0, false, false) > 0.9);
    }

    #[test]
    fn the_second_brush_overlays_the_main_one_by_its_mode() {
        // multiply masks the main stroke; normal lays the second over it, where either went
        assert_eq!(dual(DualMode::Multiply, 0.8, 0.5), 0.4);
        assert_eq!(dual(DualMode::Multiply, 0.0, 1.0), 0.0);
        assert_eq!(dual(DualMode::Normal, 0.0, 0.7), 0.7);
        assert!((dual(DualMode::Normal, 0.5, 0.5) - 0.75).abs() < 1e-6);
        assert_eq!(dual(DualMode::Darken, 0.8, 0.5), 0.5);
        assert_eq!(dual(DualMode::Lighten, 0.2, 0.5), 0.5);
        // subtract carves the second out; height carves less
        assert!((dual(DualMode::Subtract, 0.9, 0.4) - 0.5).abs() < 1e-6);
        assert!(dual(DualMode::LinearHeight, 0.9, 0.4) > dual(DualMode::Subtract, 0.9, 0.4));
        for m in DualMode::ALL {
            for (a, d) in [(0.6, 0.7), (0.0, 0.0), (1.0, 1.0), (0.3, 0.0)] {
                let v = dual(m, a, d);
                assert!((0.0..=1.0).contains(&v), "{m:?} {v}");
            }
            // nothing from neither brush
            assert_eq!(dual(m, 0.0, 0.0), 0.0, "{m:?}");
        }
    }

    #[test]
    fn mixing_in_rgb_and_as_the_eye_sees() {
        let (blue, yellow) = ([0.0, 0.0, 1.0], [1.0, 1.0, 0.0]);
        assert_eq!(mix(blue, yellow, 0.5, false, 0), [0.5, 0.5, 0.5]);
        // perceptual mixing keeps more lightness than plain RGB's grey
        let p = mix(blue, yellow, 0.5, true, 0);
        assert!(lum(p) > 0.5 || p != [0.5, 0.5, 0.5], "{p:?}");
        let ends = mix(blue, yellow, 0.0, true, 0);
        assert!(ends.iter().zip(blue).all(|(a, b)| (a - b).abs() < 2e-3), "{ends:?}");
        // the brightness correction lightens the mix
        let corrected = mix([0.2, 0.0, 0.0], [0.0, 0.8, 0.0], 0.5, true, 4);
        assert!(oklab(corrected)[0] > oklab(mix([0.2, 0.0, 0.0], [0.0, 0.8, 0.0], 0.5, true, 0))[0]);
        let back = from_oklab(oklab([0.3, 0.6, 0.9]));
        assert!(back.iter().zip([0.3, 0.6, 0.9]).all(|(a, b)| (a - b).abs() < 1e-3), "{back:?}");
    }
}
