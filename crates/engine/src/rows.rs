//! Pixels worked on a row at a time, each part of them (red, green, blue, opacity) a row of its own: plain
//! sums over plain rows, which the processor takes several pixels of at once. What each gives is, to the
//! bit, what the same sums give one pixel after the other.

use crate::blend::{self, Px};
use crate::raster::TILE;
use crate::subtool::{BlendMode, DualMode, TextureMode};

/// The most pixels of a row worked on at once: a tile's.
pub(crate) const ROW: usize = TILE as usize;
/// A number for each pixel of a row.
pub(crate) type Row = [f32; ROW];
/// Red, green, blue and opacity (premultiplied) of a row's pixels.
pub(crate) type Four = [Row; 4];

/// Added to a number under it, it leaves no part of a whole: the nearest whole number remains, in the
/// lowest bits.
const WHOLES: f32 = 8_388_608.0;

/// A 0 to 1 number as a byte, rounded half away from 0 and held to 0..=255: the same to the bit as
/// `(v * 255.0).round().clamp(0.0, 255.0) as u8`, in sums the processor does for several at once.
#[inline]
pub(crate) fn byte(v: f32) -> u32 {
    let x = v * 255.0;
    // (also NaN goes to 0, as `as u8` takes it)
    let x = if x > 0.0 { x } else { 0.0 };
    let x = if x < 255.0 { x } else { 255.0 };
    let near = x + WHOLES;
    // the nearest whole number, halves to the even one: one more where that was the one under
    let up = if x - (near - WHOLES) >= 0.5 { 1.0 } else { 0.0 };
    (near + up).to_bits() & 0xFF
}

/// Pixels' bytes as numbers 0..1.
#[inline]
pub(crate) fn apart(px: &[[u8; 4]], out: &mut Four) {
    let [r, g, b, a] = out;
    let of = |w: u32| (w & 0xFF) as i32 as f32 / 255.0;
    px.iter().zip(r).zip(g).zip(b).zip(a).for_each(|((((p, r), g), b), a)| {
        let w = u32::from_le_bytes(*p);
        *r = of(w);
        *g = of(w >> 8);
        *b = of(w >> 16);
        *a = of(w >> 24);
    });
}

/// The sums of pixels' bytes, each part's (256 pixels at the most).
#[inline]
pub(crate) fn sums(px: &[[u8; 4]]) -> [u32; 4] {
    // (two parts of a pixel in one number, their sums under 2^16)
    let (rb, ga) = px.iter().take(256).fold((0u32, 0u32), |(rb, ga), p| {
        let w = u32::from_le_bytes(*p);
        (rb + (w & 0x00FF_00FF), ga + ((w >> 8) & 0x00FF_00FF))
    });
    [rb & 0xFFFF, ga & 0xFFFF, rb >> 16, ga >> 16]
}

/// Pixels' numbers put into `out` as bytes; whether that changed any.
#[inline]
pub(crate) fn together(from: &Four, out: &mut [[u8; 4]]) -> bool {
    let [r, g, b, a] = from;
    let mut differs = 0;
    out.iter_mut().zip(r).zip(g).zip(b).zip(a).for_each(|((((o, r), g), b), a)| {
        let w = byte(*r) | byte(*g) << 8 | byte(*b) << 16 | byte(*a) << 24;
        differs |= w ^ u32::from_le_bytes(*o);
        *o = w.to_le_bytes();
    });
    differs != 0
}

/// `from`'s bytes into `out` (clear where there are none); whether that changed any.
pub(crate) fn put(from: Option<&[[u8; 4]]>, out: &mut [[u8; 4]]) -> bool {
    match from {
        Some(from) if *out == *from => false,
        Some(from) => {
            for (o, p) in out.iter_mut().zip(from) {
                *o = *p;
            }
            true
        }
        None => {
            let any = out.iter().any(|p| *p != [0; 4]);
            out.fill([0; 4]);
            any
        }
    }
}

/// `f` of each of the first `n` pixels in `at`, its colour and its opacity.
#[inline(always)]
fn each_over(at: &mut Four, rgb: &[Row; 3], a: &Row, n: usize, f: impl Fn(Px, [f32; 3], f32) -> Px) {
    let [d0, d1, d2, d3] = at;
    let [r, g, b] = rgb;
    let to = d0.iter_mut().zip(d1).zip(d2).zip(d3);
    to.zip(r).zip(g).zip(b).zip(a).take(n).for_each(|(((((((d0, d1), d2), d3), r), g), b), a)| {
        [*d0, *d1, *d2, *d3] = f([*d0, *d1, *d2, *d3], [*r, *g, *b], *a);
    });
}

/// `f` of each of the first `n` numbers of each colour channel in `at`, its paint's, its pixel's opacity and the
/// paint's, then `alpha` of the last two for the pixel's new opacity; pixels with no paint are left alone. (One
/// channel after the other: in a sum that writes four rows at once the processor is given a pixel at a time.)
#[inline(always)]
fn by_channel(
    at: &mut Four,
    rgb: &[Row; 3],
    a: &Row,
    n: usize,
    f: impl Fn(f32, f32, f32, f32) -> f32,
    alpha: impl Fn(f32, f32) -> f32,
) {
    let a = a.map(|a| if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 });
    let [d0, d1, d2, da] = at;
    let under = *da;
    for (d, s) in [d0, d1, d2].into_iter().zip(rgb) {
        d.iter_mut().zip(s).zip(&under).zip(&a).take(n).for_each(|(((d, s), da), a)| {
            let to = f(*d, *s, *da, *a);
            *d = if *a <= 0.0 { *d } else { to };
        });
    }
    da.iter_mut().zip(&a).take(n).for_each(|(da, a)| {
        let to = alpha(*da, *a);
        *da = if *a <= 0.0 { *da } else { to };
    });
}

/// [`blend::lay`] of a row's first `n` pixels: `rgb` at the opacities `a` onto `at` by `mode`, for every mode
/// but dissolve.
pub(crate) fn lay(mode: BlendMode, at: &mut Four, rgb: &[Row; 3], a: &Row, opacity: f32, n: usize) {
    let over = |da: f32, a: f32| a + da * (1.0 - a);
    match mode {
        // (the sums of `blend::normal_over`)
        BlendMode::Normal => {
            by_channel(at, rgb, a, n, |d, s, da, a| a * (1.0 - da) * s + a * da * s + (1.0 - a) * d, over);
        }
        // (the sums of `blend::multiply_over`)
        BlendMode::Multiply => {
            let laid = |d: f32, s: f32, da: f32, a: f32| {
                let out = over(da, a);
                let own = (d / da).clamp(0.0, 1.0);
                let own = if da > 1e-6 { own } else { 0.0 };
                let blended = own + (own * s - own) * a;
                let both = (s + (blended - s) * (da / out)) * out;
                if da < 0.001 { s * a } else { both }
            };
            by_channel(at, rgb, a, n, laid, |da, a| if da < 0.001 { a } else { over(da, a) });
        }
        BlendMode::Erase => by_channel(at, rgb, a, n, |d, _, _, a| d * (1.0 - a), |da, a| da * (1.0 - a)),
        _ => each_over(at, rgb, a, n, |d, rgb, a| blend::lay(mode, d, rgb, a, opacity, 0.0)),
    }
}

/// [`blend::straight`] of a row.
pub(crate) fn straight(px: &Four) -> [Row; 3] {
    let [r, g, b, a] = px;
    [r, g, b].map(|c| {
        let mut out = [0.0; ROW];
        out.iter_mut().zip(c).zip(a).for_each(|((o, c), a)| {
            let own = (c / a).clamp(0.0, 1.0);
            *o = if *a > 1e-6 { own } else { 0.0 };
        });
        out
    })
}

/// Pixels as rows of their parts, and back.
#[inline]
pub(crate) fn split(px: &[Px], out: &mut Four) {
    let [r, g, b, a] = out;
    px.iter().zip(r).zip(g).zip(b).zip(a).for_each(|((((p, r), g), b), a)| [*r, *g, *b, *a] = *p);
}

#[inline]
pub(crate) fn join(from: &Four, px: &mut [Px]) {
    let [r, g, b, a] = from;
    px.iter_mut().zip(r).zip(g).zip(b).zip(a).for_each(|((((p, r), g), b), a)| *p = [*r, *g, *b, *a]);
}

/// `$body` with `$m` each of the modes in turn a constant, so that the sums are those of that mode alone.
macro_rules! by_mode {
    ($mode:expr, $of:ident [$($each:ident)*], $m:ident => $body:expr) => {
        match $mode {
            $($of::$each => {
                const $m: $of = $of::$each;
                $body
            })*
        }
    };
}

/// [`blend::texture_on`] of a row: the densities `d` through a paper of the `tones`, each at its `strength`.
pub(crate) fn textured(
    mode: TextureMode,
    d: &mut [f32],
    tones: &[f32],
    paper: (f32, bool),
    strength: &Row,
    dab: Option<blend::DabShare>,
) {
    let (mean, emphasized) = paper;
    by_mode!(mode, TextureMode [
        Normal Multiply Subtract Compare Outline HardMix Overlay ColorDodge ColorBurn Height
    ], MODE => {
        d.iter_mut().zip(tones).zip(strength).for_each(|((d, t), k)| {
            *d = blend::texture_on(MODE, *d, blend::PaperTone { t: *t, mean, emphasized }, *k, dab);
        });
    });
}

/// [`blend::dual`] of a row: the second brush's coverage `second` over `a`.
pub(crate) fn dualled(mode: DualMode, a: &mut [f32], second: &[f32]) {
    by_mode!(mode, DualMode [
        Normal Multiply AddGlow Subtract Darken Lighten Screen Overlay ColorDodge ColorBurn LinearBurn HardMix
        LinearHeight
    ], MODE => {
        a.iter_mut().zip(second).for_each(|(a, d)| *a = blend::dual(MODE, *a, *d));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rows_bytes_are_rounded_as_round_did() {
        let old = |v: f32| u32::from((v * 255.0).round().clamp(0.0, 255.0) as u8);
        // every byte comes back from its 0 to 1 number unchanged (what lets a pixel with no
        // paint keep its bytes)
        for b in 0..=255u8 {
            assert_eq!(byte(f32::from(b) / 255.0), u32::from(b), "{b}");
        }
        // numbers across the whole range of bits, and every number near each halfway point
        let mut checked = 0u64;
        let mut check = |v: f32| {
            assert_eq!(byte(v), old(v), "{v} ({:#x})", v.to_bits());
            checked += 1;
        };
        for bits in (0..=u32::MAX).step_by(251) {
            check(f32::from_bits(bits));
        }
        for k in 0..=256u32 {
            let mid = (k as f32 + 0.5) / 255.0;
            for d in 0..=4096u32 {
                check(f32::from_bits(mid.to_bits() + d));
                check(f32::from_bits(mid.to_bits().saturating_sub(d)));
            }
        }
        for v in [f32::NAN, -f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.0, 0.0, 1.0, 254.5 / 255.0, -0.001, 1.2] {
            check(v);
        }
        assert!(checked > 17_000_000, "{checked}");
    }

    /// A row laid channel by channel against the same sums pixel by pixel, turn about in one run: the frames of a
    /// soft brush and every layer over it are made of these. Run with `--release --ignored --nocapture`.
    #[test]
    #[ignore = "timed: run in release"]
    fn a_row_laid_channel_by_channel_timed() {
        let share = some(3);
        let alpha: Row = some(4);
        let part = |k: usize| std::array::from_fn(|i| share[(i + k) % ROW] * alpha[i]);
        let under: Four = [part(0), part(1), part(2), alpha];
        let (rgb, a) = ([some(5), some(6), some(7)], some(8).map(|v| v * 0.3));
        let of = |f: &dyn Fn(&mut Four)| {
            let run = |_| {
                let mut at = under;
                let t = std::time::Instant::now();
                for k in 0..20_000 {
                    if k % 8 == 0 {
                        at = under;
                    }
                    f(std::hint::black_box(&mut at));
                }
                t.elapsed().as_secs_f64() * 1e9 / (20_000 * ROW) as f64
            };
            (0..5).map(run).fold(f64::MAX, f64::min)
        };
        type One = fn(Px, [f32; 3], f32) -> Px;
        for (mode, one) in [(BlendMode::Normal, blend::normal_over as One), (BlendMode::Multiply, blend::multiply_over)]
        {
            let one = of(&|at| {
                for i in 0..ROW {
                    let to = one(at.map(|c| c[i]), [rgb[0][i], rgb[1][i], rgb[2][i]], a[i]);
                    (0..4).for_each(|c| at[c][i] = to[c]);
                }
            });
            let row = of(&|at| lay(mode, at, &rgb, &a, 1.0, ROW));
            eprintln!("LAG a row laid by {mode:?}: {row:.2} ns a pixel, {one:.2} pixel by pixel");
            assert!(row * 2.0 < one, "{mode:?}: {row:.2} ns a pixel, {one:.2} pixel by pixel");
        }
    }

    /// Rows of numbers of every kind: none, all, more than there is, and those between.
    fn some(seed: u32) -> Row {
        let mut h = seed.wrapping_mul(0x9E37_79B9) | 1;
        std::array::from_fn(|i| {
            h ^= h << 13;
            h ^= h >> 17;
            h ^= h << 5;
            match i % 9 {
                0 => 0.0,
                1 => 1.0,
                2 => 1e-7,
                _ => (h >> 8) as f32 / 16_777_216.0,
            }
        })
    }

    #[test]
    fn rows_give_what_the_pixels_one_by_one_give() {
        for seed in 0..40u32 {
            // premultiplied pixels, and what goes on them
            let alpha = some(seed);
            let part = |k: u32| {
                let share = some(seed * 7 + k);
                std::array::from_fn(|i| share[i] * alpha[i])
            };
            let under: Four = [part(1), part(2), part(3), alpha];
            let rgb = [some(seed + 100), some(seed + 200), some(seed + 300)];
            let a = some(seed + 400);
            for mode in BlendMode::ALL.into_iter().filter(|m| *m != BlendMode::Dissolve) {
                let mut row = under;
                lay(mode, &mut row, &rgb, &a, 0.8, ROW);
                for i in 0..ROW {
                    let one = blend::lay(mode, under.map(|c| c[i]), [rgb[0][i], rgb[1][i], rgb[2][i]], a[i], 0.8, 0.0);
                    assert_eq!(row.map(|c| c[i].to_bits()), one.map(f32::to_bits), "{mode:?} {seed} {i}");
                }
            }
            // only as many pixels as asked for
            for mode in [BlendMode::Normal, BlendMode::Multiply, BlendMode::Erase] {
                let (mut part, mut all) = (under, under);
                lay(mode, &mut part, &rgb, &a, 0.8, 23);
                lay(mode, &mut all, &rgb, &a, 0.8, ROW);
                for (c, (part, all)) in part.iter().zip(&all).enumerate() {
                    assert_eq!((&part[..23], &part[23..]), (&all[..23], &under[c][23..]), "{mode:?} {seed}");
                }
            }
            // a row's straight colours, and pixels taken apart and put together again
            let own = straight(&under);
            let mut px = [[0.0; 4]; ROW];
            join(&under, &mut px);
            for (i, px) in px.iter().enumerate() {
                assert_eq!(*px, under.map(|c| c[i]), "{seed} {i}");
                assert_eq!(own.map(|c| c[i].to_bits()), blend::straight(*px).map(f32::to_bits), "{seed} {i}");
            }
            let mut back = [[0.0; ROW]; 4];
            split(&px, &mut back);
            assert_eq!(back, under);
            let (tones, strength) = (some(seed + 500), some(seed + 600));
            for mode in TextureMode::ALL {
                let share = |laid, before_gap| Some(blend::DabShare { laid, before_gap });
                let dabs = [None, share(0.3, 0.3), share(0.05, 0.9), share(0.7, 0.7)];
                for (emphasized, dab) in [false, true].into_iter().flat_map(|e| dabs.map(|d| (e, d))) {
                    let mut row = a;
                    textured(mode, &mut row, &tones, (0.6, emphasized), &strength, dab);
                    for i in 0..ROW {
                        let paper = blend::PaperTone { t: tones[i], mean: 0.6, emphasized };
                        let one = blend::texture_on(mode, a[i], paper, strength[i], dab);
                        assert_eq!(row[i].to_bits(), one.to_bits(), "{mode:?} {seed} {i}");
                    }
                }
            }
            for mode in DualMode::ALL {
                let mut row = a;
                dualled(mode, &mut row, &tones);
                for i in 0..ROW {
                    assert_eq!(row[i].to_bits(), blend::dual(mode, a[i], tones[i]).to_bits(), "{mode:?} {seed} {i}");
                }
            }
            // bytes to numbers and back
            let mut bytes = [[0u8; 4]; ROW];
            assert!(together(&under, &mut bytes));
            assert!(!together(&under, &mut bytes));
            let mut back = under;
            apart(&bytes, &mut back);
            for i in 0..ROW {
                assert_eq!(back.map(|c| c[i]), bytes[i].map(|b| f32::from(b) / 255.0), "{seed} {i}");
            }
            assert!(!together(&back, &mut bytes));
        }
    }
}
