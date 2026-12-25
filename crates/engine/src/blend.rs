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
#[inline]
pub fn zip3(a: [f32; 3], b: [f32; 3], f: impl Fn(f32, f32) -> f32) -> [f32; 3] {
    let ([a0, a1, a2], [b0, b1, b2]) = (a, b);
    [f(a0, b0), f(a1, b1), f(a2, b2)]
}

/// `f` over each pair of parts of two pixels.
#[inline]
pub fn zip4(a: Px, b: Px, f: impl Fn(f32, f32) -> f32) -> Px {
    let ([a0, a1, a2, a3], [b0, b1, b2, b3]) = (a, b);
    [f(a0, b0), f(a1, b1), f(a2, b2), f(a3, b3)]
}

/// `t` of the way from pixel `a` to `b`, each part.
#[inline]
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
        BlendMode::ReplaceAlpha => return replace_alpha(dst, rgb, a, a),
        BlendMode::Dissolve => {
            return if noise < a { [rgb[0], rgb[1], rgb[2], 1.0] } else { dst };
        }
        BlendMode::BlackBurn | BlendMode::WhiteBurn => {
            // only where there is paint, keeping its opacity
            if da <= 0.0 {
                return dst;
            }
            // measured on greys: black burn takes away the colour's distance from white, white
            // burn adds it (a linear burn and its mirror), the colour first faded toward white by
            // the opacity and the result then laid at it (half opacity: a quarter of the change)
            let under = straight(dst);
            let black = mode == BlendMode::BlackBurn;
            let burnt = zip3(under, rgb, |u, s| {
                let d = a * (1.0 - s);
                if black { (u - d).max(0.0) } else { (u + d).min(1.0) }
            });
            let out = zip3(under, burnt, |u, b| u + (b - u) * a);
            return [out[0] * da, out[1] * da, out[2] * da, da];
        }
        _ => {}
    }
    layer_over(mode, dst, rgb, a, false)
}

/// [`composite`] for a tool whose whole pixels have `opacity`: `a` is that opacity times the share
/// of the pixel the tool covers (a stamp's soft edge, a paper's grain, a selection's edge). Only
/// "replace alpha" needs the two apart (see [`replace_alpha`]).
pub fn lay(mode: BlendMode, dst: Px, rgb: [f32; 3], a: f32, opacity: f32, noise: f32) -> Px {
    if mode == BlendMode::ReplaceAlpha {
        return replace_alpha(dst, rgb, a, opacity);
    }
    composite(mode, dst, rgb, a, noise)
}

/// "Replace alpha": the colour goes over as paint does, and the pixel's opacity becomes the tool's
/// `opacity` where the tool covers it whole. Where it covers a share of it (`a` is that share times
/// `opacity`) the pixel goes that share of the way, so a stroke's edge never thins the paint under
/// it to the edge's own faintness; at full opacity this is painting as usual.
fn replace_alpha(dst: Px, rgb: [f32; 3], a: f32, opacity: f32) -> Px {
    let a = if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 };
    if a <= 0.0 {
        return dst;
    }
    // (the watercolour edge lays more than the tool's opacity)
    let whole = if opacity.is_finite() { opacity.clamp(a, 1.0) } else { a };
    let over = layer_over(BlendMode::Normal, dst, rgb, a, false);
    let alpha = dst[3] + (whole - dst[3]) * (a / whole);
    let k = if over[3] > 0.0 { alpha / over[3] } else { 0.0 };
    [over[0] * k, over[1] * k, over[2] * k, alpha]
}

/// `src` (straight colour `rgb`, alpha `a`) onto the premultiplied pixel `dst` by a layer mode
/// (measured: every mode within 1.5 / 255 of the reference over opaque colours, opaque and half
/// see-through). `atop`: only where `dst` has paint, keeping its alpha (a clipped layer).
///
/// The blended colour goes where both are, the source alone where `dst` is clear, `dst` alone
/// outside the source. The glow modes don't fade their result by the source's opacity: they
/// dodge or add the source's colour times its opacity.
///
/// Not clipped and over a partly clear `dst`, a mode other than normal first takes the backdrop
/// toward the blend by the source's share of the result's alpha (its opacity over that alpha, not
/// the opacity itself), then the source toward that by the backdrop's share; a backdrop under
/// 0.001 opaque counts as clear. Screen, color dodge, glow dodge, soft light and hard light then
/// add their opacity to the backdrop's (up to 1) instead of laying it over. Over an opaque
/// backdrop this is the usual sum.
pub fn layer_over(mode: BlendMode, dst: Px, rgb: [f32; 3], a: f32, atop: bool) -> Px {
    let a = if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 };
    if a <= 0.0 {
        return dst;
    }
    if !atop && mode != BlendMode::Normal {
        return mode_over(mode, dst, rgb, a);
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

/// [`layer_over`] by a mode other than normal, not clipped (`a` in 0..1, above 0).
fn mode_over(mode: BlendMode, dst: Px, rgb: [f32; 3], a: f32) -> Px {
    let da = dst[3];
    if da < 0.001 {
        return [rgb[0] * a, rgb[1] * a, rgb[2] * a, a];
    }
    let cb = straight(dst);
    let out_a = a + da * (1.0 - a);
    // the source's and the backdrop's shares of the result
    let (own, under) = (a / out_a, da / out_a);
    let toward = |from: [f32; 3], to: [f32; 3], t: f32| zip3(from, to, |x, y| x + (y - x) * t);
    let blended = match mode {
        // the source's colour times its opacity dodged into the backdrop, laid as it is
        BlendMode::GlowDodge => zip3(cb, rgb, |b, s| color_dodge(b, a * s)),
        // the source added at its share, then held to 1
        BlendMode::AddGlow => zip3(cb, rgb, |b, s| (b + s * own).min(1.0)),
        // multiply takes the backdrop toward the product by the opacity itself
        BlendMode::Multiply => toward(cb, blend_colour(mode, cb, rgb), a),
        _ => toward(cb, blend_colour(mode, cb, rgb), own),
    };
    let [o0, o1, o2] = toward(rgb, blended, under);
    let alpha = match mode {
        BlendMode::Screen
        | BlendMode::ColorDodge
        | BlendMode::GlowDodge
        | BlendMode::SoftLight
        | BlendMode::HardLight => (a + da).min(1.0),
        _ => out_a,
    };
    [o0 * alpha, o1 * alpha, o2 * alpha, alpha]
}

/// [`layer_over`] by the normal mode, not clipped: the same sums in the same order (the same
/// result to the bit) without the detour through the backdrop's straight colour and the mode.
#[inline]
pub fn normal_over(dst: Px, rgb: [f32; 3], a: f32) -> Px {
    let a = if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 };
    if a <= 0.0 {
        return dst;
    }
    let [d0, d1, d2, da] = dst;
    let own_share = a * (1.0 - da);
    let out_a = a + da * (1.0 - a);
    let own = rgb.map(|s| own_share * s + a * da * s);
    let [o0, o1, o2] = zip3(own, [d0, d1, d2], |o, d| o + (1.0 - a) * d);
    [o0, o1, o2, out_a]
}

/// [`layer_over`] by the multiply mode, not clipped: the same sums in the same order (the same result
/// to the bit), without the choice of mode.
#[inline]
pub fn multiply_over(dst: Px, rgb: [f32; 3], a: f32) -> Px {
    let a = if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 };
    let da = dst[3];
    let cb = straight(dst);
    let out_a = a + da * (1.0 - a);
    let under = da / out_a;
    // the backdrop toward the product by the opacity itself, then the source toward that by its share
    let blended = zip3(cb, rgb, |b, s| b + (b * s - b) * a);
    let [o0, o1, o2] = zip3(rgb, blended, |s, m| (s + (m - s) * under) * out_a);
    if a <= 0.0 {
        dst
    } else if da < 0.001 {
        [rgb[0] * a, rgb[1] * a, rgb[2] * a, a]
    } else {
        [o0, o1, o2, out_a]
    }
}

/// A premultiplied pixel's straight colour.
#[inline]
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
        // a black or white layer gives black or white whatever is under it
        BlendMode::VividLight => sep(&|b, s| {
            if s <= 0.0 {
                0.0
            } else if s >= 1.0 {
                1.0
            } else if s < 0.5 {
                color_burn(b, 2.0 * s)
            } else {
                color_dodge(b, 2.0 * s - 1.0)
            }
        }),
        BlendMode::LinearLight => sep(&|b, s| (b + 2.0 * s - 1.0).clamp(0.0, 1.0)),
        BlendMode::PinLight => sep(&|b, s| if s <= 0.5 { b.min(2.0 * s) } else { b.max(2.0 * s - 1.0) }),
        // a dark backdrop needs the sum a 256th past 1
        BlendMode::HardMix => sep(&|b, s| {
            let bias = if b < 0.5 { 1.0 / 256.0 } else { 0.0 };
            if b + s - bias >= 1.0 { 1.0 } else { 0.0 }
        }),
        BlendMode::Difference => sep(&|b, s| (b - s).abs()),
        BlendMode::Exclusion => sep(&|b, s| b + s - 2.0 * b * s),
        BlendMode::Divide => sep(&|b, s| (b / (s.max(0.0) + 0.001)).min(1.0)),
        // a tie in lightness takes the layer's colour
        BlendMode::DarkerColor => {
            if lum(s) > lum(b) {
                b
            } else {
                s
            }
        }
        BlendMode::LighterColor => {
            if lum(s) < lum(b) {
                b
            } else {
                s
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

#[inline]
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

/// The paint's opacity through a paper texture (measured: the ten modes on a soft stroke, each
/// pixel's density `d` (0..1, the stroke as it builds up untextured) against the paper there `t`
/// (0..1, white where paint holds)). The `strength` (the texture's density) takes the paper toward
/// white in proportion (measured: at its weakest a normal mode's stroke shows 1.5 times its
/// density, as on white paper; a subtracting one's as it is; what the texture takes away is
/// straight in the strength). The height mode is the exception: its paper stays whole and the
/// strength sets how fast the stroke rises against it (fitted, see [`height`]).
pub fn texture(mode: TextureMode, d: f32, t: f32, strength: f32) -> f32 {
    texture_on(mode, d, PaperTone { t, mean: 0.5, emphasized: false }, strength, None)
}

/// The paper at one pixel, as a texture works with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaperTone {
    /// The paper there (1 where paint holds, 0 where it doesn't), its brightness and contrast set and
    /// turned over as asked.
    pub t: f32,
    /// The whole paper's mean, turned over as asked, before its brightness and contrast.
    pub mean: f32,
    /// The texture's density drawn apart ten times about that mean ("Emphasize density").
    pub emphasized: bool,
}

/// The density from which a dab takes the whole of a subtracting paper (the lightest measured that does,
/// 0.66: the dry-brush ink's at a quarter of the pressure).
const WHOLE_PAPER_FROM: f32 = 0.65;

/// How much of its paint a dab lays, as a texture on each dab goes by it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DabShare {
    /// Its density, 0..1.
    pub laid: f32,
    /// Its density before it was brought down for the gap, 0..1: what the many close dabs it is one of
    /// lay between them.
    pub before_gap: f32,
}

/// [`texture`] for a paper that may be emphasised and, with a texture on each dab, for one dab (none:
/// the whole stroke at once).
///
/// On a dab a texture that cuts the stroke off takes no more than the dab's share of the paper, so that
/// a faint dab keeps its shape. For subtract that is the whole paper from a density of about two thirds
/// up (measured: the dry-brush ink's lines pressed lightly lay up to half more with any less taken) and
/// below it as much less as the dab is fainter (seen: a watercolour brush whose density follows the
/// pressure lays an even pale wash pressed lightly, where the whole paper taken from each dab left
/// specks of it). It goes by the density before the gap's share: the many faint dabs a narrow gap makes
/// of one meet the whole paper between them (measured: the pencil on its side shades with a grain a
/// twentieth to a sixth clear). Compare, height and an emphasised outline take the share the dab lays,
/// an emphasised subtract or compare the whole. Outline adds the stroke only as far as the texture is
/// dense: at half density 1.5 d less half the paper. An emphasised texture has the paper's contrast
/// raised ten times by its density about the paper's mean, so that a density of 10 shows the paper as it
/// is and higher ones cut it out hard; height isn't emphasised.
#[inline]
pub fn texture_on(mode: TextureMode, d: f32, paper: PaperTone, strength: f32, dab: Option<DabShare>) -> f32 {
    if !(d.is_finite() && d > 0.0) {
        return 0.0;
    }
    let k = if strength.is_finite() { strength.clamp(0.0, 1.0) } else { 0.0 };
    let t = if paper.t.is_finite() { paper.t.clamp(0.0, 1.0) } else { 1.0 };
    let d = d.min(1.0);
    if mode == TextureMode::Height {
        let v = match dab {
            // each dab's height rises against its share of the paper, no higher than the dab lays
            Some(DabShare { laid: f, .. }) => (10.0 * k * d - f * t).min(f),
            None => height(d, t, k),
        };
        return if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    }
    let (emphasized, mean) = (paper.emphasized, paper.mean);
    let k = if emphasized { 10.0 * k } else { k };
    let t = if emphasized { (mean + k * (t - mean)).clamp(0.0, 1.0) } else { 1.0 - k * (1.0 - t) };
    // the dab's share of what is taken away: an emphasised texture takes the whole of it
    let f = dab.map_or(1.0, |d| d.laid);
    let (share, taken) =
        if emphasized { (1.0, 1.0) } else { (f, dab.map_or(1.0, |d| (d.before_gap / WHOLE_PAPER_FROM).min(1.0))) };
    let textured = match mode {
        TextureMode::Normal => d * (t + if emphasized { 1.0 - mean } else { 0.5 }),
        TextureMode::Multiply => d * t,
        TextureMode::Subtract => d - taken * (1.0 - t),
        TextureMode::Compare => d.min(share * t),
        // outline and hard mix measured alike at a full density: the paper's dark parts eat the
        // stroke's thin rim
        TextureMode::Outline if emphasized => (d - 0.5) * k + 0.5 - f * (1.0 - t),
        TextureMode::Outline => d * (1.0 + k) + t - 1.0,
        TextureMode::HardMix => 2.0 * d + t - 1.0,
        TextureMode::Overlay => {
            if d < 0.5 {
                2.0 * d * t
            } else {
                1.0 - 2.0 * (1.0 - d) * (1.0 - t)
            }
        }
        TextureMode::ColorDodge => {
            if t >= 1.0 {
                1.0
            } else {
                d / (1.0 - t)
            }
        }
        TextureMode::ColorBurn => {
            if d >= 1.0 {
                1.0
            } else if t <= 0.0 {
                0.0
            } else {
                1.0 - (1.0 - d) / t
            }
        }
        TextureMode::Height => 0.0,
    };
    if textured.is_finite() { textured.clamp(0.0, 1.0) } else { 0.0 }
}

/// The height mode at density `d` on the paper `t` (whole, not taken toward white) with the texture's
/// strength `k`: the stroke made solid but where its faint parts meet the paper's light parts, rising
/// against the paper in proportion to the strength. Fitted at two strengths: a full texture on a soft
/// stroke's rim (round 12: 9.5 d - 0.75 t + 0.2, 1.8 levels off) and the splatter wash's 15 % on its
/// clouds at three brush sizes (its band's cover, grain and ink as measured, its small row's faint
/// specks); straight between them, the weak fit's below.
#[inline]
fn height(d: f32, t: f32, k: f32) -> f32 {
    let weak = ((1.0 - k) / (1.0 - HEIGHT_WEAK)).clamp(0.0, 1.0);
    let rise = HEIGHT_RISE * k * (1.0 - (1.0 - HEIGHT_WEAK_RISE) * weak);
    let paper = HEIGHT_PAPER + (HEIGHT_WEAK_PAPER - HEIGHT_PAPER) * weak;
    let shift = HEIGHT_SHIFT + (HEIGHT_WEAK_SHIFT - HEIGHT_SHIFT) * weak;
    rise * d - paper * t + shift
}

/// The height mode's rise with the stroke's density at a full texture, the paper's weight and the
/// shift (fitted: 1.8 levels off at the rim).
const HEIGHT_RISE: f32 = 9.5;
const HEIGHT_PAPER: f32 = 0.75;
const HEIGHT_SHIFT: f32 = 0.2;
/// The weak texture the height mode was fitted at too (the splatter wash's 15 %), its rise's share
/// of the full one's at that strength, its paper's weight and its shift.
const HEIGHT_WEAK: f32 = 0.15;
const HEIGHT_WEAK_RISE: f32 = 0.7;
const HEIGHT_WEAK_PAPER: f32 = 1.25;
const HEIGHT_WEAK_SHIFT: f32 = 0.45;

/// How far the texture's brightness moves the paper at its ends (fitted: the bleeding ink's cloud
/// paper, 0.74 on average, at brightness 69 and contrast -71, inverted, holds its stroke to 0.847 at
/// density 72, 0.849 with this; a plain half gives 0.839, and the soft airbrush's paper too much).
const BRIGHTNESS_SHIFT: f32 = 0.52;

/// The paper value with the texture's brightness and contrast (-100..100 each), inverted as asked.
///
/// The brightness and contrast work on the paper's picture before it is turned over, and the
/// brightness lightens that picture, whose dark parts are where paint holds: a bright paper holds
/// less paint, and turned over, more (measured: the soft airbrush's sand paper at brightness 82 and
/// contrast -69 draws its normal-mode line at 0.622, as a paper holding no paint leaves it, where a
/// paper holding all of it would show 1.5 times the stroke; the bleeding ink's turned-over cloud
/// paper at brightness 69 holds its stroke to 0.847, as fitted).
pub fn adjust_paper(t: f32, brightness: f32, contrast: f32, invert: bool) -> f32 {
    PaperLevels::new(brightness, contrast, invert).of(t)
}

/// A texture's brightness, contrast and turning over, worked out once for a stroke's paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaperLevels {
    /// The straight line the paper's values run along: `slope` x value + `base`, held to 0..1.
    slope: f32,
    base: f32,
    /// At the highest contrast there is no line left: values from here up hold paint, none below.
    step: Option<f32>,
    pub invert: bool,
}

impl PaperLevels {
    pub fn new(brightness: f32, contrast: f32, invert: bool) -> PaperLevels {
        let within = |v: f32| if v.is_finite() { (v / 100.0).clamp(-1.0, 1.0) } else { 0.0 };
        let (b, c) = (within(brightness) * BRIGHTNESS_SHIFT, within(contrast));
        if c >= 0.999 {
            // (a picture's white, a level or two off after its scaling, still counts as white)
            return PaperLevels { slope: 0.0, base: 0.0, step: Some((0.5 + b).min(253.0 / 255.0)), invert };
        }
        // more contrast steepens the line about the middle the brightness moved (by 1 + 3 x the contrast
        // up to two thirds, fitted: the dry-brush ink's light lines, its paper at 30; from there on ever
        // faster, to a plain cut), less flattens it and the brightness moves what is left
        let (slope, base) = if c >= 0.0 {
            let k = (1.0 + 3.0 * c).max(1.0 / (1.0 - c));
            (k, 0.5 - (0.5 + b) * k)
        } else {
            (1.0 + c, 0.5 - 0.5 * (1.0 + c) - b)
        };
        PaperLevels { slope, base, step: None, invert }
    }

    /// The paper value `t` with them.
    #[inline]
    pub fn of(&self, t: f32) -> f32 {
        let v = match self.step {
            Some(at) => {
                if t >= at {
                    1.0
                } else {
                    0.0
                }
            }
            None => (t * self.slope + self.base).clamp(0.0, 1.0),
        };
        if self.invert { 1.0 - v } else { v }
    }

    /// A paper's mean as an emphasised texture goes by it: turned over, no more.
    pub fn mean(&self, mean: f32) -> f32 {
        if self.invert { 1.0 - mean } else { mean }
    }
}

/// The steep curve the height mode's paper goes through with "Emphasize density" on (fitted with the
/// splatter wash, whose height mode has it on: see [`height`]).
pub fn steepened(t: f32) -> f32 {
    let v = t * t * (3.0 - 2.0 * t);
    (v * v * (3.0 - 2.0 * v)).clamp(0.0, 1.0)
}

/// The second brush's coverage `d` over the main stroke's opacity `a` by `mode`, as blending modes
/// work on two greys with the main stroke beneath (measured, all thirteen on a hard and a soft main
/// stroke): normal keeps the main stroke, multiply, darken and linear burn leave the second's grain
/// inside it, subtract carves it out; nothing shows where the main stroke didn't go.
/// The share of the main stroke the second brush's height mode always leaves (fitted on the bleeding
/// ink's lines with and without its second brush: 0.15 at a quarter pressure, where twice the faint
/// stroke less the second brush's coverage would leave nothing).
pub const HEIGHT_KEEPS: f32 = 0.15;

#[inline]
pub fn dual(mode: DualMode, a: f32, d: f32) -> f32 {
    let a = if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 };
    let d = if d.is_finite() { d.clamp(0.0, 1.0) } else { 0.0 };
    // normal keeps the main stroke where it is the denser (measured on a soft main) and lays the
    // second brush's shape beside it, outside it too (measured: the two-tip eraser erases its
    // second tip's width once the pen is fast, the main tip's alone when slow); the other modes
    // work inside the main stroke only
    if mode == DualMode::Normal {
        return a.max(d);
    }
    if a <= 0.0 {
        return 0.0;
    }
    let v = match mode {
        DualMode::Normal => a,
        DualMode::Multiply => a * d,
        DualMode::AddGlow => a + d,
        DualMode::Subtract => a - d,
        DualMode::Darken => a.min(d),
        DualMode::Lighten => a.max(d),
        DualMode::Screen => a + d - a * d,
        DualMode::Overlay => {
            if a < 0.5 {
                2.0 * a * d
            } else {
                1.0 - 2.0 * (1.0 - a) * (1.0 - d)
            }
        }
        DualMode::ColorDodge => color_dodge(a, d),
        // where the second brush left nothing, nothing (measured: its faintest specks show solid)
        DualMode::ColorBurn => {
            if d <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - a) / d).min(1.0)
            }
        }
        DualMode::LinearBurn => a + d - 1.0,
        DualMode::HardMix => 2.0 * a + d - 1.0,
        // the main stroke doubled less the second brush's coverage (measured: the main stroke's rim
        // doubled where the second brush doesn't reach, solid inside a full one; a main stroke held
        // to 0.83 by its opacity falls to 0.66 under the second brush, its rim kept), never less than
        // a share of itself (fitted: a faint main stroke keeps 0.15 of its ink under the second brush,
        // so a line pressed lightly still shows)
        DualMode::LinearHeight => (2.0 * a - d).max(HEIGHT_KEEPS * a),
    };
    v.clamp(0.0, 1.0)
}

/// The second brush's colour `s` over the main stroke's `b` by `mode`, for a brush that applies the second's
/// colours: each of red, green and blue by the mode as blending modes have it. GUESS: hard mix without a
/// step, as it works on the two brushes' coverages.
pub fn dual_colour(mode: DualMode, b: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let by = |mode| blend_colour(mode, b, s);
    match mode {
        DualMode::Normal => s,
        DualMode::Multiply => by(BlendMode::Multiply),
        DualMode::AddGlow => by(BlendMode::Add),
        DualMode::Subtract => by(BlendMode::Subtract),
        DualMode::Darken => by(BlendMode::Darken),
        DualMode::Lighten => by(BlendMode::Lighten),
        DualMode::Screen => by(BlendMode::Screen),
        DualMode::Overlay => by(BlendMode::Overlay),
        DualMode::ColorDodge => by(BlendMode::ColorDodge),
        DualMode::ColorBurn => by(BlendMode::ColorBurn),
        DualMode::LinearBurn => by(BlendMode::LinearBurn),
        DualMode::HardMix => {
            let mix = |b: f32, s: f32| (2.0 * b + s - 1.0).clamp(0.0, 1.0);
            [mix(b[0], s[0]), mix(b[1], s[1]), mix(b[2], s[2])]
        }
        // (it works on how strong the two are alone)
        DualMode::LinearHeight => b,
    }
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

    /// Every part of `got` within 1e-5 of `want`.
    fn near(got: Px, want: Px) {
        assert!(got.iter().zip(want).all(|(x, y)| (x - y).abs() < 1e-5), "{got:?} (want {want:?})");
    }

    /// Straight (0.8, 0.4, 0.2) laid on (0.3, 0.6, 0.9) half opaque.
    const SRC: [f32; 3] = [0.8, 0.4, 0.2];
    const UNDER: Px = [0.15, 0.3, 0.45, 0.5];

    #[test]
    fn over_a_partly_clear_backdrop_the_blend_weighs_by_the_layers_share() {
        // both half opaque: the backdrop taken toward the blend by 0.5 / 0.75, the layer's colour
        // then toward that by 0.5 / 0.75
        near(layer_over(BlendMode::Overlay, UNDER, SRC, 0.5, false), [0.41, 0.373_333, 0.48, 0.75]);
        near(layer_over(BlendMode::Difference, UNDER, SRC, 0.5, false), [0.416_667, 0.266_667, 0.433_333, 0.75]);
        near(layer_over(BlendMode::Hue, UNDER, SRC, 0.5, false), [0.531_667, 0.348_333, 0.281_667, 0.75]);
        // a quarter-opaque layer over the half-opaque backdrop
        near(layer_over(BlendMode::Hue, UNDER, SRC, 0.25, false), [0.359, 0.319, 0.344, 0.625]);
        // multiply weighs by the opacity itself, as before
        near(layer_over(BlendMode::Multiply, UNDER, SRC, 0.5, false), [0.335, 0.31, 0.32, 0.75]);
        // add (glow) adds the layer's colour at its share before holding to 1
        near(layer_over(BlendMode::AddGlow, UNDER, SRC, 0.5, false), [0.616_667, 0.533_333, 0.55, 0.75]);
        // an opaque layer: the usual sum
        near(layer_over(BlendMode::Overlay, [0.075, 0.15, 0.225, 0.25], SRC, 1.0, false), [0.72, 0.43, 0.36, 1.0]);
        // a clear backdrop, or one under 0.001 opaque: the layer as it is
        near(layer_over(BlendMode::Difference, [0.0; 4], SRC, 0.25, false), [0.2, 0.1, 0.05, 0.25]);
        near(layer_over(BlendMode::Difference, [0.0, 0.0, 0.0005, 0.0005], SRC, 0.25, false), [0.2, 0.1, 0.05, 0.25]);
        // normal and clipped layers as before
        near(layer_over(BlendMode::Normal, UNDER, SRC, 0.5, false), [0.475, 0.35, 0.325, 0.75]);
        near(layer_over(BlendMode::Difference, UNDER, SRC, 0.5, true), [0.2, 0.2, 0.4, 0.5]);
    }

    #[test]
    fn five_modes_add_their_opacity_to_a_partly_clear_backdrops() {
        // half over half: the colour as by the other modes, its alpha 1 (not 0.75)
        near(layer_over(BlendMode::Screen, UNDER, SRC, 0.5, false), [0.715_556, 0.604_444, 0.675_556, 1.0]);
        near(layer_over(BlendMode::GlowDodge, UNDER, SRC, 0.5, false), [0.6, 0.633_333, 0.733_333, 1.0]);
        near(
            layer_over(BlendMode::Screen, [0.075, 0.15, 0.225, 0.25], SRC, 0.25, false),
            [0.348_571, 0.283_265, 0.303_265, 0.5],
        );
        // the alpha at each pair of opacities 0, 0.25, 0.5, 1
        let adding = [
            BlendMode::Screen,
            BlendMode::ColorDodge,
            BlendMode::GlowDodge,
            BlendMode::SoftLight,
            BlendMode::HardLight,
        ];
        let laying = [
            BlendMode::Normal,
            BlendMode::Multiply,
            BlendMode::Darken,
            BlendMode::Lighten,
            BlendMode::Add,
            BlendMode::AddGlow,
            BlendMode::Overlay,
            BlendMode::Difference,
            BlendMode::Hue,
        ];
        for fa in [0.0, 0.25, 0.5, 1.0] {
            for ba in [0.0f32, 0.25, 0.5, 1.0] {
                let under = [0.3 * ba, 0.6 * ba, 0.9 * ba, ba];
                for (modes, want) in [(&adding[..], (fa + ba).min(1.0)), (&laying[..], fa + ba * (1.0 - fa))] {
                    for &m in modes {
                        let got = layer_over(m, under, SRC, fa, false)[3];
                        assert!((got - want).abs() < 1e-6, "{m:?} {fa} over {ba}: alpha {got} (want {want})");
                        // clipped: the backdrop's alpha kept
                        assert_eq!(layer_over(m, under, SRC, fa, true)[3], ba, "{m:?} clipped");
                    }
                }
            }
        }
    }

    #[test]
    fn hard_mix_divide_vivid_light_and_the_colour_ties_at_their_edges() {
        let one = |m, b: f32, s: f32| blend_colour(m, [b; 3], [s; 3])[0];
        // hard mix: a dark backdrop needs the sum a 256th past 1, a light one just 1
        assert_eq!(one(BlendMode::HardMix, 0.25, 0.75), 0.0);
        assert_eq!(one(BlendMode::HardMix, 0.25, 0.76), 1.0);
        assert_eq!(one(BlendMode::HardMix, 0.75, 0.25), 1.0);
        assert_eq!(one(BlendMode::HardMix, 0.5, 0.5), 1.0);
        assert_eq!(one(BlendMode::HardMix, 0.75, 0.24), 0.0);
        // divide: by the layer's colour and a thousandth
        assert!((one(BlendMode::Divide, 0.5, 0.5) - 0.5 / 0.501).abs() < 1e-6);
        assert!((one(BlendMode::Divide, 0.0005, 0.0) - 0.5).abs() < 1e-4);
        assert_eq!(one(BlendMode::Divide, 0.0, 0.0), 0.0);
        assert_eq!(one(BlendMode::Divide, 0.9, 0.25), 1.0);
        // vivid light: black or white layers give black or white over anything
        assert_eq!(one(BlendMode::VividLight, 1.0, 0.0), 0.0);
        assert_eq!(one(BlendMode::VividLight, 0.0, 1.0), 1.0);
        assert!((one(BlendMode::VividLight, 0.6, 0.25) - 0.2).abs() < 1e-6);
        assert!((one(BlendMode::VividLight, 0.3, 0.75) - 0.6).abs() < 1e-6);
        assert!((one(BlendMode::VividLight, 0.4, 0.5) - 0.4).abs() < 1e-6);
        // darker and lighter colour: a tie in lightness takes the layer's colour
        let (b, s) = ([0.0, 0.3, 0.0], [0.59, 0.0, 0.0]);
        assert_eq!(lum(b), lum(s));
        assert_eq!(blend_colour(BlendMode::DarkerColor, b, s), s);
        assert_eq!(blend_colour(BlendMode::LighterColor, b, s), s);
        assert_eq!(blend_colour(BlendMode::DarkerColor, b, [0.5, 0.0, 0.0]), [0.5, 0.0, 0.0]);
        assert_eq!(blend_colour(BlendMode::LighterColor, b, [0.5, 0.0, 0.0]), b);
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
        // a pixel covered in part goes that share of the way: a tenth covered by a whole tool leaves
        // solid paint solid, half covered by a tool of 40 % takes it half way there
        let black = [0.0, 0.0, 0.0, 1.0];
        assert!(close(lay(BlendMode::ReplaceAlpha, black, [0.0; 3], 0.1, 1.0, 0.0), black));
        assert!(close(lay(BlendMode::ReplaceAlpha, black, [0.0; 3], 0.2, 0.4, 0.0), [0.0, 0.0, 0.0, 0.7]));
        assert!(close(lay(BlendMode::ReplaceAlpha, black, [0.0; 3], 0.4, 0.4, 0.0), [0.0, 0.0, 0.0, 0.4]));
        // on a clear pixel the paint alone; at full opacity as painting usually does
        assert!(close(lay(BlendMode::ReplaceAlpha, [0.0; 4], RED, 0.2, 0.4, 0.0), [0.2, 0.0, 0.0, 0.2]));
        for a in [0.0, 0.03, 0.5, 0.97, 1.0] {
            for dst in [[0.0; 4], half, GREY] {
                let usual = lay(BlendMode::Normal, dst, RED, a, 1.0, 0.0);
                assert!(close(lay(BlendMode::ReplaceAlpha, dst, RED, a, 1.0, 0.0), usual), "{dst:?} {a}");
            }
        }
        // numbers out of range never leave it
        for (a, o) in [(f32::NAN, 0.5), (0.5, f32::NAN), (2.0, 0.1), (0.3, 0.0), (-1.0, 1.0)] {
            let p = lay(BlendMode::ReplaceAlpha, half, RED, a, o, 0.0);
            assert!(p.iter().all(|v| (0.0..=1.0).contains(v)) && p[0] <= p[3] + 1e-6, "{a} {o}: {p:?}");
        }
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
        // measured (levels of 255): a colour of 191 burnt into 153 gives 89, into 102 at half
        // opacity 86; whitened into 102 gives 166, at half opacity 118
        let g = |v: f32| [v, v, v, 1.0];
        let c = [191.0 / 255.0; 3];
        let at = |m, base: f32, op: f32| composite(m, g(base / 255.0), c, op, 0.0)[0] * 255.0;
        assert!((at(BlendMode::BlackBurn, 153.0, 1.0) - 89.0).abs() < 1.0);
        assert!((at(BlendMode::BlackBurn, 102.0, 0.5) - 86.0).abs() < 1.0);
        assert!((at(BlendMode::WhiteBurn, 102.0, 1.0) - 166.0).abs() < 1.0);
        assert!((at(BlendMode::WhiteBurn, 102.0, 0.5) - 118.0).abs() < 1.0);
    }

    #[test]
    fn a_weak_height_texture_leaves_faint_paint_out_and_keeps_its_grain() {
        // the splatter wash's 15 %: its paper not taken toward white, so its grain shows across a
        // cloud's body (the measured band's grain, sd 0.04-0.05 after a high pass) and its faintest
        // paint goes (its small row's faint specks)
        let k = 0.15;
        let at = |d: f32, t: f32| texture(TextureMode::Height, d, t, k);
        assert_eq!(at(0.05, 0.5), 0.0);
        let (dark, light) = (at(0.4, 0.3), at(0.4, 0.7));
        assert!(dark - light > 0.4, "{dark} {light}");
        // a denser stroke rises against the paper
        assert!(at(0.8, 0.5) > at(0.4, 0.5) + 0.2);
        // as fitted at 15 %: 0.7 of the full rise in proportion, the paper weighing 1.25, shifted 0.45
        assert!((at(0.5, 0.4) - (9.5 * 0.15 * 0.7 * 0.5 - 1.25 * 0.4 + 0.45)).abs() < 1e-4);
        // between the two fits the constants move straight
        let mid = texture(TextureMode::Height, 0.1, 0.5, 0.575);
        let w = 0.5;
        let expect = 9.5 * 0.575 * (1.0 - 0.3 * w) * 0.1 - (0.75 + 0.5 * w) * 0.5 + (0.2 + 0.25 * w);
        assert!((mid - expect).abs() < 1e-4, "{mid} {expect}");
    }

    #[test]
    fn a_texture_on_each_dab_takes_the_dabs_share_away() {
        let on = |mode, d: f32, t: f32, k: f32, laid: f32, before_gap: f32| {
            let paper = PaperTone { t, mean: 0.5, emphasized: false };
            texture_on(mode, d, paper, k, Some(DabShare { laid, before_gap }))
        };
        // a faint dab (a tenth) keeps its shape: what is taken from a full one, a tenth of it here
        let (compare, subtract) = (TextureMode::Compare, TextureMode::Subtract);
        for t in [0.0, 0.3, 0.8, 1.0] {
            let (full, faint) = (on(compare, 0.9, t, 0.6, 1.0, 1.0), on(compare, 0.09, t, 0.6, 0.1, 0.1));
            assert!((full - faint * 10.0).abs() < 1e-4, "at {t}: {full}, {faint}");
            // subtract from two thirds down; above it takes all of it
            let (full, faint) = (on(subtract, 0.6, t, 0.6, 0.65, 0.65), on(subtract, 0.06, t, 0.6, 0.065, 0.065));
            assert!((full - faint * 10.0).abs() < 1e-4, "at {t}: {full}, {faint}");
            assert!((on(subtract, 0.6, t, 0.6, 0.9, 0.9) - full).abs() < 1e-5);
        }
        // a denser dab never lays less
        for t in [0.2, 0.5, 0.8] {
            let laid: Vec<f32> = (0..=20).map(|k| k as f32 / 20.0).map(|f| on(subtract, f, t, 1.0, f, f)).collect();
            assert!(laid.is_sorted(), "{laid:?}");
        }
        // one of the many close dabs a full one is made of: subtract bites whole, nothing is left of it
        // on a dark part, little on a light one
        assert_eq!(on(TextureMode::Subtract, 0.09, 0.8, 0.6, 0.1, 1.0), 0.0);
        assert!((on(TextureMode::Subtract, 0.09, 0.95, 0.6, 0.1, 1.0) - 0.06).abs() < 1e-5);
        assert!((on(TextureMode::Height, 0.05, 0.5, 1.0, 0.1, 1.0) - 0.1).abs() < 1e-6);
    }

    #[test]
    fn outline_grows_with_the_textures_density() {
        // at half density one and a half times the stroke less half the paper's dark
        assert!((texture(TextureMode::Outline, 0.5, 0.4, 0.5) - (0.75 - 0.3)).abs() < 1e-5);
        assert!((texture(TextureMode::Outline, 0.5, 0.4, 0.0) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn an_emphasised_texture_is_drawn_apart_about_the_papers_mean() {
        let at = |t: f32, k: f32| {
            texture_on(TextureMode::Multiply, 1.0, PaperTone { t, mean: 0.6, emphasized: true }, k, None)
        };
        // a density of 10 leaves the paper as it is, 50 is five times as steep, 0 is its mean
        assert!((at(0.7, 0.1) - 0.7).abs() < 1e-5 && (at(0.4, 0.1) - 0.4).abs() < 1e-5);
        assert!((at(0.65, 0.5) - 0.85).abs() < 1e-5 && (at(0.55, 0.5) - 0.35).abs() < 1e-5);
        assert!(at(0.75, 1.0) == 1.0 && at(0.45, 1.0) == 0.0);
        assert!((at(0.9, 0.0) - 0.6).abs() < 1e-5);
    }

    #[test]
    fn a_papers_contrast_steepens_it_up_to_a_plain_cut() {
        let levels = |b: f32, c: f32| PaperLevels::new(b, c, false);
        assert!((levels(0.0, 50.0).of(0.6) - 0.75).abs() < 1e-5 && (levels(0.0, -50.0).of(0.6) - 0.55).abs() < 1e-5);
        assert!((levels(0.0, 90.0).of(0.53) - 0.8).abs() < 1e-4);
        // the brightness moves where the steep part lies
        assert!((levels(20.0, 50.0).of(0.6) - 0.49).abs() < 1e-4);
        assert!(levels(0.0, 100.0).of(0.49) == 0.0 && levels(0.0, 100.0).of(0.5) == 1.0);
        // both at their most: only the paper's white holds paint
        let white = levels(100.0, 100.0);
        assert!(white.of(1.0) == 1.0 && white.of(0.95) == 0.0);
    }

    #[test]
    fn textures_work_on_the_paint() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        // no strength: as on white paper (normal 1.5 times the density, clipped; multiply and
        // subtract the density as it is: measured)
        assert!(close(texture(TextureMode::Normal, 0.4, 0.2, 0.0), 0.6));
        assert!(close(texture(TextureMode::Normal, 0.8, 0.2, 0.0), 1.0));
        assert!(close(texture(TextureMode::Multiply, 0.4, 0.2, 0.0), 0.4));
        assert!(close(texture(TextureMode::Subtract, 0.4, 0.2, 0.0), 0.4));
        // full strength, as measured: normal d (t + 1/2), multiply d t, subtract d - (1 - t),
        // compare the lower, outline and hard mix 2d + t - 1, overlay, dodge, burn
        assert!(close(texture(TextureMode::Normal, 1.0, 0.25, 1.0), 0.75));
        assert!(close(texture(TextureMode::Normal, 0.3, 0.5, 1.0), 0.3));
        assert!(close(texture(TextureMode::Multiply, 0.5, 0.5, 1.0), 0.25));
        assert!(close(texture(TextureMode::Subtract, 1.0, 0.75, 1.0), 0.75));
        assert_eq!(texture(TextureMode::Subtract, 0.3, 0.5, 1.0), 0.0);
        assert!(close(texture(TextureMode::Compare, 0.3, 0.9, 1.0), 0.3));
        assert!(close(texture(TextureMode::Compare, 0.9, 0.4, 1.0), 0.4));
        assert!(close(texture(TextureMode::Outline, 0.4, 0.5, 1.0), 0.3));
        assert_eq!(texture(TextureMode::Outline, 0.4, 0.5, 1.0), texture(TextureMode::HardMix, 0.4, 0.5, 1.0));
        assert!(close(texture(TextureMode::Overlay, 0.25, 0.5, 1.0), 0.25));
        assert!(close(texture(TextureMode::ColorDodge, 0.3, 0.5, 1.0), 0.6));
        assert!(close(texture(TextureMode::ColorBurn, 0.5, 0.8, 1.0), 0.375));
        // height: solid inside, the paper's light parts eating only the thin rim
        assert_eq!(texture(TextureMode::Height, 0.5, 1.0, 1.0), 1.0);
        assert!(texture(TextureMode::Height, 0.05, 0.9, 1.0) < texture(TextureMode::Height, 0.05, 0.1, 1.0));
        // full strength: round 12's fit, 9.5 d - 0.75 t + 0.2
        assert!(close(texture(TextureMode::Height, 0.05, 0.6, 1.0), 0.475 - 0.45 + 0.2));
        // half strength: half of what full strength takes away
        let (full, none) = (texture(TextureMode::Multiply, 0.6, 0.5, 1.0), 0.6);
        assert!(close(texture(TextureMode::Multiply, 0.6, 0.5, 0.5), (full + none) / 2.0));
        for m in TextureMode::ALL {
            for (d, t) in [(0.0, 0.5), (0.5, 0.0), (1.0, 1.0), (0.7, 0.3), (f32::NAN, 0.5), (0.5, f32::NAN)] {
                let v = texture(m, d, t, 0.8);
                assert!((0.0..=1.0).contains(&v), "{m:?} {v}");
            }
            assert_eq!(texture(m, 0.0, 1.0, 1.0), 0.0, "{m:?}");
        }
        assert_eq!(adjust_paper(0.2, 0.0, 0.0, true), 0.8);
        // the brightness moves the paper by 0.52 of its value (fitted): a plain paper toward holding
        // no paint, a turned-over one toward holding all of it (measured)
        assert!((adjust_paper(0.5, 50.0, 0.0, false) - 0.24).abs() < 1e-3);
        assert!((adjust_paper(0.5, 50.0, 0.0, true) - 0.76).abs() < 1e-3);
        assert!((adjust_paper(0.5, -50.0, 0.0, false) - 0.76).abs() < 1e-3);
        assert!(adjust_paper(0.6, 0.0, 100.0, false) > 0.9);
    }

    #[test]
    fn the_second_brush_works_on_the_main_one_by_its_mode() {
        // as measured: normal keeps the main stroke where the second is fainter, and the second's
        // shape where the main didn't go
        assert_eq!(dual(DualMode::Normal, 0.6, 0.0), 0.6);
        assert_eq!(dual(DualMode::Normal, 0.6, 0.3), 0.6);
        assert_eq!(dual(DualMode::Normal, 0.0, 0.9), 0.9);
        // multiply, darken and linear burn leave the second's grain inside a solid main stroke
        assert_eq!(dual(DualMode::Multiply, 1.0, 0.4), 0.4);
        assert_eq!(dual(DualMode::Darken, 1.0, 0.4), 0.4);
        assert!((dual(DualMode::LinearBurn, 1.0, 0.4) - 0.4).abs() < 1e-6);
        // subtract carves it out
        assert!((dual(DualMode::Subtract, 1.0, 0.4) - 0.6).abs() < 1e-6);
        // where the second left nothing: overlay and hard mix keep only the main's inner part,
        // height doubles the rim, colour burn shows nothing, the rest the main stroke
        assert_eq!(dual(DualMode::Overlay, 0.4, 0.0), 0.0);
        assert!((dual(DualMode::Overlay, 0.75, 0.0) - 0.5).abs() < 1e-6);
        assert!((dual(DualMode::HardMix, 0.75, 0.0) - 0.5).abs() < 1e-6);
        assert!((dual(DualMode::LinearHeight, 0.3, 0.0) - 0.6).abs() < 1e-6);
        assert_eq!(dual(DualMode::ColorBurn, 0.7, 0.0), 0.0);
        assert_eq!(dual(DualMode::ColorBurn, 1.0, 0.05), 1.0);
        for m in [DualMode::AddGlow, DualMode::Lighten, DualMode::Screen, DualMode::ColorDodge] {
            assert!((dual(m, 0.45, 0.0) - 0.45).abs() < 1e-6, "{m:?}");
            assert_eq!(dual(m, 1.0, 0.5), 1.0, "{m:?}");
        }
        for m in DualMode::ALL {
            for (a, d) in [(0.6, 0.7), (0.0, 0.0), (1.0, 1.0), (0.3, 0.0), (f32::NAN, 0.2)] {
                let v = dual(m, a, d);
                assert!((0.0..=1.0).contains(&v), "{m:?} {v}");
            }
            // nothing where the main stroke didn't go, but in normal mode the second's own shape
            let outside = if m == DualMode::Normal { 0.8 } else { 0.0 };
            assert_eq!(dual(m, 0.0, 0.8), outside, "{m:?}");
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

    #[test]
    fn the_height_mode_doubles_the_main_stroke_less_the_second() {
        // measured: 0.827 under a full second brush 0.66 (2a - d); the rim, where the second brush
        // doesn't reach, doubled (round 12's soft main)
        assert!((dual(DualMode::LinearHeight, 0.827, 1.0) - 0.654).abs() < 1e-4);
        assert!((dual(DualMode::LinearHeight, 0.3, 0.0) - 0.6).abs() < 1e-4);
        assert_eq!(dual(DualMode::LinearHeight, 1.0, 1.0), 1.0);
        // fitted: a faint main stroke keeps 0.15 of itself however much the second brush covers
        assert!((dual(DualMode::LinearHeight, 0.3, 0.9) - 0.3 * HEIGHT_KEEPS).abs() < 1e-6);
        assert!((dual(DualMode::LinearHeight, 0.1, 1.0) - 0.015).abs() < 1e-6);
    }

    #[test]
    fn a_bright_paper_moves_by_part_of_its_brightness() {
        // fitted: the bleeding ink's cloud paper (0.738 on average, 0.262 inverted) at brightness 69
        // and contrast -71 sits at 0.7898, holding a multiplied stroke to 0.847 (measured) at density 72
        let t = adjust_paper(0.738, 69.0, -71.0, true);
        assert!((t - 0.7898).abs() < 0.002, "{t}");
        assert!((texture(TextureMode::Multiply, 1.0, t, 0.72) - 0.847).abs() < 0.01);
        // no brightness or contrast: as it is
        assert!((adjust_paper(0.3, 0.0, 0.0, false) - 0.3).abs() < 1e-6);
    }

    #[test]
    fn a_bright_plain_paper_holds_little_paint() {
        // measured: the soft airbrush's sand paper (brightness 82, contrast -69, density 49, normal
        // mode, not turned over) draws its 150 px line at 0.622 with no grain to see (sd 0.006), its
        // stroke about as it builds up untextured; a paper holding all the paint would show it 1.5
        // times (as at density 1) and one holding none as it is
        for k in 0..=20 {
            let t = adjust_paper(k as f32 / 20.0, 82.0, -69.0, false);
            assert!(t < 0.25, "{k}: {t}");
            let d = 0.6;
            let shown = texture(TextureMode::Normal, d, t, 0.49) / d;
            assert!((1.0..1.13).contains(&shown), "{k}: {shown}");
        }
        // turned over, the same paper holds nearly all of it
        assert!(adjust_paper(0.5, 82.0, -69.0, true) > 0.9);
    }
}
