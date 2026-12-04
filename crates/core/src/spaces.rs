//! The colour spaces the colour palettes and the colour settings dialog show besides RGB and HSV:
//! HLS, CIE L*a*b* (D50) and CMYK.
//!
//! CMYK is our own print model fitted to measured readouts (49 colours: the standard colour set's
//! and a blue): each ink's coverage grows through a dot gain curve, the inks take the paper's
//! light away channel by channel (in linear light, with a Yule-Nielsen factor), and the darkest
//! mix the readouts reach (C 92, M 88, Y 89, K 80, the readouts' black) is the screen's black. A
//! colour's inks are the model solved backwards: C, M and Y without black first, then black from
//! the grey part they share past about half, then C, M and Y again with that black. It reads the
//! measured numbers within 2.2 points on average (colours past print's range differ most).

use craftstudiopaint_engine::colour::Rgba;

/// A colour's hue (degrees), lightness and saturation (0..1 each), HLS as the colour wheel's
/// triangle and the colour settings dialog's hue circle list name it (measured: lightness half the
/// sum of the largest and smallest channel, saturation their spread over what that lightness
/// allows).
pub fn to_hls(c: Rgba) -> (f32, f32, f32) {
    let (r, g, b) = (c.r.clamp(0.0, 1.0), c.g.clamp(0.0, 1.0), c.b.clamp(0.0, 1.0));
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d <= 1e-6 {
        return (0.0, l, 0.0);
    }
    let s = if l <= 0.5 { d / (max + min) } else { d / (2.0 - max - min) };
    (c.to_hsv().0, l, s.clamp(0.0, 1.0))
}

/// The colour of a hue (degrees), lightness and saturation (0..1).
pub fn from_hls(h: f32, l: f32, s: f32) -> Rgba {
    let (l, s) = (fin01(l), fin01(s));
    // the same colour through HSV: value the largest channel, its saturation the spread over it
    let v = l + s * l.min(1.0 - l);
    let sv = if v > 1e-6 { 2.0 * (1.0 - l / v) } else { 0.0 };
    let h = if h.is_finite() { h.rem_euclid(360.0) } else { 0.0 };
    Rgba::from_hsv(h, fin01(sv), fin01(v), 1.0)
}

fn fin01(x: f32) -> f32 {
    if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 }
}

/// CIE L*a*b* of an sRGB colour `0xRRGGBB` (D50, as colour profiles join; L 0..100).
pub fn lab(colour: u32) -> (f32, f32, f32) {
    let lin = |k: u32| linear(((colour >> k) & 0xFF) as f32 / 255.0);
    let (r, g, b) = (lin(16), lin(8), lin(0));
    // sRGB's primaries adapted to D50 (Bradford)
    let x = 0.436_074 * r + 0.385_065 * g + 0.143_080 * b;
    let y = 0.222_504 * r + 0.716_879 * g + 0.060_617 * b;
    let z = 0.013_932 * r + 0.097_105 * g + 0.714_173 * b;
    let f = |t: f32| if t > 216.0 / 24389.0 { t.cbrt() } else { (24389.0 / 27.0 * t + 16.0) / 116.0 };
    let (fx, fy, fz) = (f(x / 0.964_22), f(y), f(z / 0.825_21));
    (116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))
}

/// The sRGB colour `0xRRGGBB` of CIE L*a*b* (D50, as [`lab`]), each channel clipped to its range
/// (measured: the L*a*b* squares' colours past the sRGB range held at its edges).
pub fn lab_hex(l: f32, a: f32, b: f32) -> u32 {
    let fy = (l + 16.0) / 116.0;
    let (fx, fz) = (fy + a / 500.0, fy - b / 200.0);
    let inv = |f: f32| if f > 6.0 / 29.0 { f * f * f } else { (116.0 * f - 16.0) / (24389.0 / 27.0) };
    let (x, y, z) = (inv(fx) * 0.964_22, inv(fy), inv(fz) * 0.825_21);
    // back through sRGB's primaries adapted to D50 (the inverse of `lab`'s matrix)
    let r = 3.133_86 * x - 1.616_868 * y - 0.490_614 * z;
    let g = -0.978_767 * x + 1.916_14 * y + 0.033_453 * z;
    let bl = 0.071_946 * x - 0.228_993 * y + 1.405_243 * z;
    hex([encode(r), encode(g), encode(bl)])
}

fn linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn encode(c: f32) -> f32 {
    let c = fin01(c);
    if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn hex(c: [f32; 3]) -> u32 {
    let byte = |v: f32| (fin01(v) * 255.0).round() as u32;
    byte(c[0]) << 16 | byte(c[1]) << 8 | byte(c[2])
}

// ---- CMYK ----

/// Each ink's solid light per channel (C, M, Y, K by R, G, B; linear), fitted.
const INK: [[f32; 3]; 4] = [
    [0.000_056, 0.499_682, 0.999_999],
    [1.0, 0.001_128, 0.298_723],
    [0.914_891, 0.962_380, 0.079_604],
    [0.016_226, 0.016_226, 0.016_226],
];
/// Each ink's dot gain (`1 - (1 - t)^gain`), fitted.
const GAIN: [f32; 4] = [1.506_638, 1.245_354, 1.638_248, 1.009_109];
/// The Yule-Nielsen factor, fitted.
const SPREAD: f32 = 1.235_752;
/// The darkest mix (the readouts' black), the screen's black.
const DARKEST: [f32; 4] = [0.92, 0.88, 0.89, 0.80];
/// Black starts past this grey part of C, M and Y, rising as `((g - START) / (1 - START))^RISE` to
/// the darkest mix's black (fitted).
const BLACK_START: f32 = 0.508_036;
const BLACK_RISE: f32 = 0.854_147;

/// The light (linear R, G, B) the inks leave, before the darkest mix is made black.
fn inks_raw(x: [f32; 4]) -> [f32; 3] {
    let mut out = [1.0f32; 3];
    for ((ink, gain), t) in INK.iter().zip(GAIN).zip(x) {
        let t = 1.0 - (1.0 - fin01(t)).powf(gain);
        for (o, light) in out.iter_mut().zip(ink) {
            *o *= 1.0 - t * (1.0 - light.max(1e-4).powf(1.0 / SPREAD));
        }
    }
    out.map(|v| v.max(0.0).powf(SPREAD))
}

/// The light (linear R, G, B) of an ink mix, the darkest mix black.
fn inks_light(x: [f32; 4]) -> [f32; 3] {
    let d = inks_raw(DARKEST);
    let mut out = inks_raw(x);
    for (o, d) in out.iter_mut().zip(d) {
        *o = fin01((*o - d) / (1.0 - d).max(1e-6));
    }
    out
}

/// The screen colour `0xRRGGBB` of C, M, Y and K (0..1 each).
pub fn cmyk_hex(x: [f32; 4]) -> u32 {
    hex(inks_light(x).map(encode))
}

/// C, M and Y (0..1) giving linear `target` with black `k`: Newton's steps on each channel's
/// density, held to 0..1 and to the darkest mix's total ink.
fn solve(target: [f32; 3], k: f32) -> [f32; 3] {
    let density = |v: [f32; 3]| v.map(|c| -c.max(1e-5).log10());
    let want = density(target);
    let limit = DARKEST.iter().sum::<f32>();
    let at = |x: [f32; 3]| density(inks_light([x[0], x[1], x[2], k]));
    let mut x = [0.5f32; 3];
    for _ in 0..40 {
        let f0 = at(x);
        // the change of each density with each ink, a column an ink
        let cols = [0usize, 1, 2].map(|c| {
            let mut moved = x;
            if let Some(v) = moved.get_mut(c) {
                *v += 1e-3;
            }
            let f1 = at(moved);
            [(f1[0] - f0[0]) / 1e-3, (f1[1] - f0[1]) / 1e-3, (f1[2] - f0[2]) / 1e-3]
        });
        let j = [
            [cols[0][0], cols[1][0], cols[2][0]],
            [cols[0][1], cols[1][1], cols[2][1]],
            [cols[0][2], cols[1][2], cols[2][2]],
        ];
        let r = [want[0] - f0[0], want[1] - f0[1], want[2] - f0[2]];
        // a little added down the diagonal keeps a step where an ink is all but full
        let j = [
            [j[0][0] + 1e-6, j[0][1], j[0][2]],
            [j[1][0], j[1][1] + 1e-6, j[1][2]],
            [j[2][0], j[2][1], j[2][2] + 1e-6],
        ];
        let Some(step) = solve3(j, r) else { break };
        for (xi, si) in x.iter_mut().zip(step) {
            *xi = fin01(*xi + si.clamp(-0.3, 0.3));
        }
        let room = (limit - k).max(0.0);
        let total: f32 = x.iter().sum();
        if total > room && total > 0.0 {
            x = x.map(|v| v * room / total);
        }
    }
    x
}

/// `a x = b` for a 3 x 3 `a` by Cramer's rule (none when it is nearly singular).
fn solve3(a: [[f32; 3]; 3], b: [f32; 3]) -> Option<[f32; 3]> {
    let det = |m: [[f32; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(a);
    if !d.is_finite() || d.abs() < 1e-18 {
        return None;
    }
    let with = |col: usize| {
        let mut m = a;
        for (row, v) in m.iter_mut().zip(b) {
            if let Some(cell) = row.get_mut(col) {
                *cell = v;
            }
        }
        det(m) / d
    };
    let out = [with(0), with(1), with(2)];
    out.iter().all(|v| v.is_finite()).then_some(out)
}

/// The C, M, Y and K (0..1) of an sRGB colour `0xRRGGBB`.
pub fn cmyk(colour: u32) -> [f32; 4] {
    let target = [16, 8, 0].map(|k| linear(((colour >> k) & 0xFF) as f32 / 255.0));
    if target.iter().all(|v| *v >= 1.0) {
        return [0.0; 4];
    }
    let bare = solve(target, 0.0);
    let grey = bare[0].min(bare[1]).min(bare[2]);
    let k = DARKEST[3] * fin01((grey - BLACK_START) / (1.0 - BLACK_START)).powf(BLACK_RISE);
    let [c, m, y] = solve(target, k);
    [c, m, y, k]
}

/// [`cmyk`] as the whole percentages the palettes show.
pub fn cmyk_percent(colour: u32) -> [i32; 4] {
    cmyk(colour).map(|v| (v * 100.0).round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The measured readouts: the standard colour set's 48 colours and a blue, `0xRRGGBB` and C, M,
    /// Y, K in percent.
    const MEASURED: [(u32, [i32; 4]); 49] = [
        (0x000000, [92, 88, 89, 80]),
        (0xFFFFFF, [0, 0, 0, 0]),
        (0xFF3264, [0, 89, 42, 0]),
        (0xFF5A50, [0, 79, 61, 0]),
        (0xFF824B, [0, 63, 68, 0]),
        (0xC37822, [30, 62, 96, 0]),
        (0xFFC33C, [2, 31, 80, 0]),
        (0xFFFAC8, [2, 2, 30, 0]),
        (0xFFFF32, [9, 0, 78, 0]),
        (0xCDFF7D, [28, 0, 62, 0]),
        (0x87E169, [51, 0, 72, 0]),
        (0x2DA023, [76, 18, 100, 0]),
        (0x1E6437, [86, 51, 98, 16]),
        (0x37AA87, [72, 14, 58, 0]),
        (0x23E1D7, [62, 0, 30, 0]),
        (0x91F5FF, [41, 0, 11, 0]),
        (0xBFEBFF, [29, 0, 2, 0]),
        (0x7DCDFF, [50, 8, 0, 0]),
        (0x329BF0, [71, 31, 0, 0]),
        (0x2D6EDC, [81, 57, 0, 0]),
        (0x1941DC, [89, 73, 0, 0]),
        (0x5A5FFF, [78, 65, 0, 0]),
        (0x5A40D7, [80, 76, 0, 0]),
        (0xB987FF, [44, 51, 0, 0]),
        (0x912DCD, [66, 82, 0, 0]),
        (0xF08CFF, [25, 51, 0, 0]),
        (0xFFBEFA, [9, 33, 0, 0]),
        (0xFF5AC3, [12, 73, 0, 0]),
        (0xAF3C64, [40, 89, 47, 0]),
        (0xAF7D78, [38, 58, 48, 0]),
        (0x734B3C, [57, 73, 77, 22]),
        (0x4B3723, [66, 73, 90, 45]),
        (0xD7825F, [19, 60, 62, 0]),
        (0xF0B091, [7, 40, 42, 0]),
        (0xFFCDC3, [0, 29, 19, 0]),
        (0xFFE1D7, [0, 18, 14, 0]),
        (0xFFEBD7, [0, 12, 17, 0]),
        (0xFFD7B4, [0, 23, 31, 0]),
        (0xF0B98C, [7, 36, 46, 0]),
        (0xD7915A, [20, 52, 67, 0]),
        (0xE65569, [11, 80, 45, 0]),
        (0xFF8C8C, [0, 60, 34, 0]),
        (0xFFA591, [0, 48, 38, 0]),
        (0xD7AAA5, [18, 40, 30, 0]),
        (0xDAA3AE, [17, 44, 22, 0]),
        (0xAAA5D2, [39, 36, 3, 0]),
        (0xAF9B87, [37, 40, 46, 0]),
        (0x8C8782, [52, 46, 46, 0]),
        (0x3366CC, [82, 60, 0, 0]),
    ];

    #[test]
    fn cmyk_reads_the_measured_numbers_closely() {
        let mut total = 0.0;
        let mut worst = 0;
        for (rgb, want) in MEASURED {
            let got = cmyk_percent(rgb);
            for (g, w) in got.iter().zip(want) {
                total += f64::from((g - w).abs());
                worst = worst.max((g - w).abs());
            }
        }
        let mean = total / (MEASURED.len() * 4) as f64;
        // the fit's own 2.2 points; colours past print's range differ most
        assert!(mean < 2.4, "mean {mean}");
        assert!(worst <= 27, "worst {worst}");
        // black as measured, white no ink
        assert_eq!(cmyk_percent(0x000000), [92, 88, 89, 80]);
        assert_eq!(cmyk_percent(0xFFFFFF), [0, 0, 0, 0]);
        // most colours carry no black; the dark ones do
        assert_eq!(cmyk_percent(0x8C8782)[3], 0);
        assert!((14..=20).contains(&cmyk_percent(0x1E6437)[3]));
    }

    #[test]
    fn cmyk_round_trips_through_its_screen_colour() {
        // colours print can show (a bright blue such as 3366CC it can't, and comes back duller)
        for rgb in [0x8C8782u32, 0xAF7D78, 0xD7825F, 0x734B3C, 0xFFE1D7] {
            let back = cmyk_hex(cmyk(rgb));
            for k in [16, 8, 0] {
                let (a, b) = (((rgb >> k) & 0xFF) as i32, ((back >> k) & 0xFF) as i32);
                assert!((a - b).abs() <= 2, "{rgb:06X} -> {back:06X}");
            }
        }
        // the darkest mix is black, no ink is white, a solid black ink dark grey
        assert_eq!(cmyk_hex(DARKEST), 0x000000);
        assert_eq!(cmyk_hex([0.0; 4]), 0xFFFFFF);
        let k = cmyk_hex([0.0, 0.0, 0.0, 1.0]);
        assert!(((k >> 8) & 0xFF) < 60, "{k:06X}");
    }

    #[test]
    fn hls_as_measured() {
        // the colour wheel's triangle readouts (measured)
        let hls = |c: u32| {
            let (h, l, s) = to_hls(Rgba::from_rgb_hex(c));
            (h.round() as i32 % 360, (l * 100.0).round() as i32, (s * 100.0).round() as i32)
        };
        assert_eq!(hls(0xFF3264), (345, 60, 100));
        assert_eq!(hls(0x37AA87), (162, 44, 51));
        assert_eq!(hls(0xFFFFFF), (0, 100, 0));
        assert_eq!(hls(0xFFBEFA), (305, 87, 100));
        // the dialog's: 3366CC is H 220, L 50, S 60
        assert_eq!(hls(0x3366CC), (220, 50, 60));
        for c in [0xFF3264u32, 0x37AA87, 0x3366CC, 0x808080, 0x000000] {
            let (h, l, s) = to_hls(Rgba::from_rgb_hex(c));
            assert_eq!(from_hls(h, l, s).rgb_hex() & 0xFF_FFFF, c);
        }
    }

    #[test]
    fn lab_as_the_slider_shows() {
        // the colour slider's L*a*b* page for 8C8782 (measured 57, 1, 3)
        let (l, a, b) = lab(0x8C8782);
        assert_eq!((l.round(), a.round(), b.round()), (57.0, 1.0, 3.0));
        assert_eq!(lab_hex(l, a, b), 0x8C8782);
    }
}
