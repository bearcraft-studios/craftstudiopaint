//! Lossy WebP pictures (a WebP export set to its smaller file): the picture as a VP8 key frame
//! with whole-block luma and chroma prediction, one token partition and no loop filter; its
//! clear parts, when it has any, in a lossless alpha chunk; a colour profile, when given, in the
//! extended container.
//!
//! The tables at the end (the token probabilities, the chances that each is updated, the
//! quantizer steps) are the VP8 format's own, as its specification (RFC 6386) gives them: every
//! decoder holds the same ones.

/// The largest side a VP8 frame holds.
pub const MAX_SIDE: u32 = 16383;

/// The quantizer index a quality (0..=100) is written at: the finest steps at 100, the coarsest
/// at 0, evenly between (ours).
pub fn quantizer(quality: u8) -> usize {
    let q = 100 - u32::from(quality.min(100));
    ((q * 127 + 50) / 100) as usize
}

/// `rgba` (straight, `w` x `h`, rows top down) as a lossy WebP file at `quality` (0..=100), with
/// the colour profile `icc` in it when given.
pub fn webp_lossy(rgba: &[u8], w: u32, h: u32, quality: u8, icc: Option<&[u8]>) -> Result<Vec<u8>, String> {
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(format!("a lossy WebP holds 1 to {MAX_SIDE} pixels a side"));
    }
    let count = w as usize * h as usize;
    if rgba.len() < count * 4 {
        return Err("the picture is shorter than its size".to_owned());
    }
    let frame = frame(rgba, w as usize, h as usize, quantizer(quality))?;
    let alpha = rgba.as_chunks::<4>().0.iter().take(count).any(|[_, _, _, a]| *a < 255);
    let alph = if alpha { Some(alpha_chunk(rgba, w, h)?) } else { None };
    let icc = icc.filter(|p| !p.is_empty());
    let mut body = Vec::new();
    if alph.is_some() || icc.is_some() {
        let flags = if icc.is_some() { 0x20u8 } else { 0 } | if alph.is_some() { 0x10 } else { 0 };
        let mut x = vec![flags, 0, 0, 0];
        x.extend_from_slice(&(w - 1).to_le_bytes()[..3]);
        x.extend_from_slice(&(h - 1).to_le_bytes()[..3]);
        chunk(&mut body, b"VP8X", &x);
        if let Some(p) = icc {
            chunk(&mut body, b"ICCP", p);
        }
        if let Some(a) = &alph {
            chunk(&mut body, b"ALPH", a);
        }
    }
    chunk(&mut body, b"VP8 ", &frame);
    let mut out = Vec::with_capacity(body.len() + 12);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(body.len() as u32 + 4).to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(&body);
    Ok(out)
}

fn chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(tag);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

/// The alpha chunk: one header byte (lossless, unfiltered) and the picture's opacity as a
/// lossless image stream with no header of its own (its size is the frame's).
fn alpha_chunk(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let alpha: Vec<u8> = rgba.as_chunks::<4>().0.iter().take(w as usize * h as usize).map(|[_, _, _, a]| *a).collect();
    let mut file = Vec::new();
    image_webp::WebPEncoder::new(&mut file)
        .encode(&alpha, w, h, image_webp::ColorType::L8)
        .map_err(|e| e.to_string())?;
    // the simple container: RIFF, its size, WEBP, then the lossless chunk, whose first five
    // bytes (its signature and the picture's size) the alpha chunk leaves out
    let found = file.get(12..16) == Some(b"VP8L".as_slice());
    let len = file.get(16..20).and_then(|b| b.try_into().ok()).map(|b: [u8; 4]| u32::from_le_bytes(b) as usize);
    let stream = match len {
        Some(len) if found && len > 5 => file.get(25..20 + len),
        _ => None,
    };
    let stream = stream.ok_or_else(|| "the opacity couldn't be packed".to_owned())?;
    let mut out = Vec::with_capacity(stream.len() + 1);
    out.push(1);
    out.extend_from_slice(stream);
    Ok(out)
}

// ---------------------------------------------------------------- the boolean coder

/// The format's boolean entropy coder: each bit written at its chance (out of 256) of being 0.
struct Bits {
    out: Vec<u8>,
    range: u32,
    /// The low end of the interval: the next byte's bits and those still to come (a set bit
    /// past them a carry into the bytes written).
    low: u64,
    /// Shifts left before the next byte is ready.
    count: u32,
}

impl Bits {
    fn new() -> Bits {
        Bits { out: Vec::new(), range: 255, low: 0, count: 24 }
    }

    /// One more to the bytes written so far.
    fn carry(&mut self) {
        for b in self.out.iter_mut().rev() {
            if *b == 255 {
                *b = 0;
            } else {
                *b += 1;
                return;
            }
        }
    }

    fn put(&mut self, chance: u8, bit: bool) {
        let split = 1 + (((self.range - 1) * u32::from(chance)) >> 8);
        if bit {
            self.low += u64::from(split);
            self.range -= split;
        } else {
            self.range = split;
        }
        while self.range < 128 {
            self.range <<= 1;
            if self.low & (1 << 31) != 0 {
                self.carry();
            }
            self.low = (self.low << 1) & 0xFFFF_FFFF;
            self.count -= 1;
            if self.count == 0 {
                self.out.push((self.low >> 24) as u8);
                self.low &= 0xFF_FFFF;
                self.count = 8;
            }
        }
    }

    /// An `n`-bit number, its highest bit first, each at even chances.
    fn literal(&mut self, n: u32, v: u32) {
        for i in (0..n).rev() {
            self.put(128, (v >> i) & 1 == 1);
        }
    }

    fn finish(mut self) -> Vec<u8> {
        let v = self.low << self.count;
        if v >> 32 != 0 {
            self.carry();
        }
        self.out.extend_from_slice(&(v as u32).to_be_bytes());
        self.out
    }
}

// ---------------------------------------------------------------- the frame

const DC_PRED: u8 = 0;
const V_PRED: u8 = 1;
const H_PRED: u8 = 2;
const TM_PRED: u8 = 3;

/// Where each of a block's 16 coefficients is, in the order they are written.
const ZIGZAG: [usize; 16] = [0, 1, 4, 8, 5, 2, 3, 6, 9, 12, 13, 10, 7, 11, 14, 15];
/// The band each place in that order takes its chances from.
const BANDS: [usize; 16] = [0, 1, 2, 3, 6, 4, 5, 6, 6, 6, 6, 6, 6, 6, 6, 7];

/// The kinds of block the token chances are kept for.
const Y_AFTER_Y2: usize = 0;
const Y2: usize = 1;
const CHROMA: usize = 2;

/// A block of pixels or coefficients, 4 x 4, row by row.
type Block = [i32; 16];

/// One plane, padded to whole macroblocks by repeating its last column and row.
struct Plane {
    px: Vec<u8>,
    stride: usize,
}

impl Plane {
    fn at(&self, x: usize, y: usize) -> i32 {
        self.px.get(y * self.stride + x).map_or(0, |v| i32::from(*v))
    }

    fn set(&mut self, x: usize, y: usize, v: i32) {
        if let Some(p) = self.px.get_mut(y * self.stride + x) {
            *p = v.clamp(0, 255) as u8;
        }
    }

    fn blank_like(&self) -> Plane {
        Plane { px: vec![0; self.px.len()], stride: self.stride }
    }
}

/// The quantizer steps of one frame: (DC, AC) for the luma, its second-order block and chroma.
struct Steps {
    y: (i32, i32),
    y2: (i32, i32),
    uv: (i32, i32),
}

impl Steps {
    fn at(q: usize) -> Steps {
        let dc = i32::from(DC_STEP.get(q.min(127)).copied().unwrap_or(4));
        let ac = i32::from(AC_STEP.get(q.min(127)).copied().unwrap_or(4));
        Steps { y: (dc, ac), y2: (dc * 2, (ac * 155 / 100).max(8)), uv: (dc.min(132), ac) }
    }
}

/// The picture's Y, U and V planes (studio range), chroma at half size from each 2 x 2 block.
fn planes(rgba: &[u8], w: usize, h: usize, mbw: usize, mbh: usize) -> [Plane; 3] {
    let px = |x: usize, y: usize| {
        let i = (y.min(h - 1) * w + x.min(w - 1)) * 4;
        let c = |k: usize| f32::from(rgba.get(i + k).copied().unwrap_or(0));
        [c(0), c(1), c(2)]
    };
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    let (yw, cw) = (mbw * 16, mbw * 8);
    let mut y = Vec::with_capacity(yw * mbh * 16);
    for row in 0..mbh * 16 {
        for col in 0..yw {
            let [r, g, b] = px(col, row);
            y.push(byte(16.0 + (65.481 * r + 128.553 * g + 24.966 * b) / 255.0));
        }
    }
    let mut u = Vec::with_capacity(cw * mbh * 8);
    let mut v = Vec::with_capacity(cw * mbh * 8);
    for row in 0..mbh * 8 {
        for col in 0..cw {
            let mut s = [0.0f32; 3];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                for (t, p) in s.iter_mut().zip(px(col * 2 + dx, row * 2 + dy)) {
                    *t += p / 4.0;
                }
            }
            let [r, g, b] = s;
            u.push(byte(128.0 + (-37.797 * r - 74.203 * g + 112.0 * b) / 255.0));
            v.push(byte(128.0 + (112.0 * r - 93.786 * g - 18.214 * b) / 255.0));
        }
    }
    [Plane { px: y, stride: yw }, Plane { px: u, stride: cw }, Plane { px: v, stride: cw }]
}

/// The `size` x `size` prediction at (`x0`, `y0`) from the rebuilt pixels around it, row by row
/// (`mode`'s neighbours must be there; the mean of those there, as the decoder takes it).
fn predict(rec: &Plane, x0: usize, y0: usize, size: usize, mode: u8) -> [i32; 256] {
    let mut out = [0i32; 256];
    let above = |x: usize| rec.at(x0 + x, y0.wrapping_sub(1));
    let left = |y: usize| rec.at(x0.wrapping_sub(1), y0 + y);
    let dc = || {
        let (has_above, has_left) = (y0 > 0, x0 > 0);
        let mut sum = 0;
        let mut shift = if size == 8 { 2 } else { 3 };
        if has_left {
            sum += (0..size).map(left).sum::<i32>();
            shift += 1;
        }
        if has_above {
            sum += (0..size).map(above).sum::<i32>();
            shift += 1;
        }
        if has_above || has_left { (sum + (1 << (shift - 1))) >> shift } else { 128 }
    };
    let mean = if mode == DC_PRED { dc() } else { 0 };
    let corner = if mode == TM_PRED { rec.at(x0.wrapping_sub(1), y0.wrapping_sub(1)) } else { 0 };
    for (i, o) in out.iter_mut().take(size * size).enumerate() {
        let (x, y) = (i % size, i / size);
        *o = match mode {
            V_PRED => above(x),
            H_PRED => left(y),
            TM_PRED => (left(y) + above(x) - corner).clamp(0, 255),
            _ => mean,
        };
    }
    out
}

/// The modes a block at (`x0`, `y0`) may use: those whose neighbours are in the picture.
fn modes(x0: usize, y0: usize) -> impl Iterator<Item = u8> {
    [(DC_PRED, true), (V_PRED, y0 > 0), (H_PRED, x0 > 0), (TM_PRED, x0 > 0 && y0 > 0)]
        .into_iter()
        .filter_map(|(m, ok)| ok.then_some(m))
}

fn squared_error(src: &Plane, x0: usize, y0: usize, size: usize, pred: &[i32; 256]) -> i64 {
    pred.iter()
        .take(size * size)
        .enumerate()
        .map(|(i, p)| i64::from(src.at(x0 + i % size, y0 + i / size) - p).pow(2))
        .sum()
}

/// The best mode for the `size` block at (`x0`, `y0`) of each of the `planes` (source, rebuilt):
/// the least squared error from its prediction (ours).
fn best_mode(planes: &[(&Plane, &Plane)], x0: usize, y0: usize, size: usize) -> u8 {
    let mut best = (i64::MAX, DC_PRED);
    for m in modes(x0, y0) {
        let e: i64 = planes.iter().map(|(s, r)| squared_error(s, x0, y0, size, &predict(r, x0, y0, size, m))).sum();
        if e < best.0 {
            best = (e, m);
        }
    }
    best.1
}

/// Rows `0..4` of a block as four columns, and back.
fn columns(b: &Block) -> [[i32; 4]; 4] {
    let [a0, a1, a2, a3, b0, b1, b2, b3, c0, c1, c2, c3, d0, d1, d2, d3] = *b;
    [[a0, b0, c0, d0], [a1, b1, c1, d1], [a2, b2, c2, d2], [a3, b3, c3, d3]]
}

fn from_columns(c: [[i32; 4]; 4]) -> Block {
    let [[a0, b0, c0, d0], [a1, b1, c1, d1], [a2, b2, c2, d2], [a3, b3, c3, d3]] = c;
    [a0, a1, a2, a3, b0, b1, b2, b3, c0, c1, c2, c3, d0, d1, d2, d3]
}

fn rows(b: &Block) -> [[i32; 4]; 4] {
    let [a0, a1, a2, a3, b0, b1, b2, b3, c0, c1, c2, c3, d0, d1, d2, d3] = *b;
    [[a0, a1, a2, a3], [b0, b1, b2, b3], [c0, c1, c2, c3], [d0, d1, d2, d3]]
}

fn from_rows(r: [[i32; 4]; 4]) -> Block {
    let [[a0, a1, a2, a3], [b0, b1, b2, b3], [c0, c1, c2, c3], [d0, d1, d2, d3]] = r;
    [a0, a1, a2, a3, b0, b1, b2, b3, c0, c1, c2, c3, d0, d1, d2, d3]
}

/// The odd basis of the 4-point inverse transform: the cosine and sine of an eighth turn times
/// the square root of two, in 65536ths.
const COS_K: i64 = 20091;
const SIN_K: i64 = 35468;

/// The decoder's 4-point inverse transform (exact integers, as the format defines it).
fn inverse_1d([x0, x1, x2, x3]: [i64; 4]) -> [i64; 4] {
    let a = x0 + x2;
    let b = x0 - x2;
    let c = ((x1 * SIN_K) >> 16) - (x3 + ((x3 * COS_K) >> 16));
    let d = (x1 + ((x1 * COS_K) >> 16)) + ((x3 * SIN_K) >> 16);
    [a + d, b + c, b - c, a - d]
}

/// The decoder's inverse transform of a block of coefficients into pixels: down the columns,
/// then along the rows, rounded to eighths.
fn inverse(b: &Block) -> Block {
    let down = columns(b).map(|c| inverse_1d(c.map(i64::from)).map(|v| v as i32));
    let across = rows(&from_columns(down)).map(|r| inverse_1d(r.map(i64::from)).map(|v| ((v + 4) >> 3) as i32));
    from_rows(across)
}

/// The decoder's inverse second-order (Walsh-Hadamard) transform.
fn inverse_wht(b: &Block) -> Block {
    let wht = |[v0, v1, v2, v3]: [i32; 4]| [v0 + v1 + v2 + v3, v0 + v1 - v2 - v3, v0 - v1 - v2 + v3, v0 - v1 + v2 - v3];
    let down = columns(b).map(wht);
    let across = rows(&from_columns(down)).map(|r| wht(r).map(|v| (v + 3) >> 3));
    from_rows(across)
}

/// The forward transform the inverse undoes: the inverse's matrix has orthogonal columns four
/// long squared, so its transpose (halved over both passes) takes pixels back to coefficients.
fn forward(b: &Block) -> [f32; 16] {
    let c = 1.0 + COS_K as f32 / 65536.0;
    let s = SIN_K as f32 / 65536.0;
    let t = |[v0, v1, v2, v3]: [f32; 4]| {
        [v0 + v1 + v2 + v3, c * v0 + s * v1 - s * v2 - c * v3, v0 - v1 - v2 + v3, s * v0 - c * v1 + c * v2 - s * v3]
    };
    two_pass(b.map(|v| v as f32), t)
}

/// The forward second-order transform of a macroblock's 16 luma DCs.
fn forward_wht(dc: [f32; 16]) -> [f32; 16] {
    let w = |[v0, v1, v2, v3]: [f32; 4]| [v0 + v1 + v2 + v3, v0 + v1 - v2 - v3, v0 - v1 - v2 + v3, v0 - v1 + v2 - v3];
    two_pass(dc, w)
}

/// `t` down the columns, then along the rows, halved.
fn two_pass(b: [f32; 16], t: impl Fn([f32; 4]) -> [f32; 4]) -> [f32; 16] {
    let [a0, a1, a2, a3, b0, b1, b2, b3, c0, c1, c2, c3, d0, d1, d2, d3] = b;
    // each column's transform (k[c][r]), then each row of those along
    let [k0, k1, k2, k3] = [[a0, b0, c0, d0], [a1, b1, c1, d1], [a2, b2, c2, d2], [a3, b3, c3, d3]].map(&t);
    let row = |j: usize| [k0, k1, k2, k3].map(|k| k.get(j).copied().unwrap_or(0.0));
    let [e0, e1, e2, e3] = [row(0), row(1), row(2), row(3)].map(|r| t(r).map(|v| v / 2.0));
    let [f0, f1, f2, f3] = e0;
    let [g0, g1, g2, g3] = e1;
    let [h0, h1, h2, h3] = e2;
    let [i0, i1, i2, i3] = e3;
    [f0, f1, f2, f3, g0, g1, g2, g3, h0, h1, h2, h3, i0, i1, i2, i3]
}

/// A coefficient as a whole number of steps: rounded to the nearest, the AC a little sooner to
/// nothing (ours).
fn level(v: f32, step: i32, dc: bool) -> i32 {
    let bias = if dc { 0.5 } else { 0.42 };
    let l = (v.abs() / step.max(1) as f32 + bias).floor() as i32;
    l.min(2047) * if v < 0.0 { -1 } else { 1 }
}

/// A token's chance at tree node `node` for kind `plane`, band `band` and context `ctx`.
fn chance(plane: usize, band: usize, ctx: usize, node: usize) -> u8 {
    TOKEN_PROBS.get(((plane * 8 + band) * 3 + ctx) * 11 + node).copied().unwrap_or(128)
}

/// The extra bits' chances of the six categories of large coefficients, and their bases.
const EXTRA: [(&[u8], u32); 6] = [
    (&[159], 5),
    (&[165, 145], 7),
    (&[173, 148, 140], 11),
    (&[176, 155, 140, 135], 19),
    (&[180, 157, 141, 134, 130], 35),
    (&[254, 254, 243, 230, 196, 177, 153, 140, 133, 130, 129], 67),
];

/// A block's tokens from place `first` on (`levels` in the written order), `ctx` the count of
/// its neighbours above and to the left that had any; whether it had any.
fn tokens(w: &mut Bits, plane: usize, first: usize, ctx: usize, levels: &[i32; 16]) -> bool {
    let band = |i: usize| BANDS.get(i).copied().unwrap_or(7);
    let Some(last) = levels.iter().enumerate().skip(first).rev().find(|(_, v)| **v != 0).map(|(i, _)| i) else {
        w.put(chance(plane, band(first), ctx, 0), false);
        return false;
    };
    let mut ctx = ctx;
    let mut after_zero = false;
    for (i, &v) in levels.iter().enumerate().take(last + 1).skip(first) {
        let p = |node: usize| chance(plane, band(i), ctx, node);
        if !after_zero {
            w.put(p(0), true);
        }
        let a = v.unsigned_abs();
        if a == 0 {
            w.put(p(1), false);
            ctx = 0;
            after_zero = true;
            continue;
        }
        w.put(p(1), true);
        if a == 1 {
            w.put(p(2), false);
        } else {
            w.put(p(2), true);
            if a <= 4 {
                w.put(p(3), false);
                w.put(p(4), a > 2);
                if a > 2 {
                    w.put(p(5), a == 4);
                }
            } else {
                w.put(p(3), true);
                let k = match a {
                    5..=6 => 0,
                    7..=10 => 1,
                    11..=18 => 2,
                    19..=34 => 3,
                    35..=66 => 4,
                    _ => 5,
                };
                if k < 2 {
                    w.put(p(6), false);
                    w.put(p(7), k == 1);
                } else {
                    w.put(p(6), true);
                    w.put(p(8), k >= 4);
                    w.put(p(if k < 4 { 9 } else { 10 }), k == 3 || k == 5);
                }
                let (extra, base) = EXTRA.get(k).copied().unwrap_or((&[], 0));
                let n = extra.len() as u32;
                for (j, c) in (0u32..).zip(extra) {
                    w.put(*c, ((a - base) >> (n - 1 - j)) & 1 == 1);
                }
            }
        }
        w.put(128, v < 0);
        ctx = if a == 1 { 1 } else { 2 };
        after_zero = false;
    }
    if last < 15 {
        w.put(chance(plane, band(last + 1), ctx, 0), false);
    }
    true
}

/// The 4 x 4 block (`bx`, `by`) of the `size` block at `at` minus its prediction.
fn residual(src: &Plane, at: (usize, usize), pred: &[i32; 256], size: usize, (bx, by): (usize, usize)) -> Block {
    let mut r = [0i32; 16];
    for (i, o) in r.iter_mut().enumerate() {
        let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
        *o = src.at(at.0 + x, at.1 + y) - pred.get(y * size + x).copied().unwrap_or(0);
    }
    r
}

/// A 4 x 4 block rebuilt as the decoder will: its prediction plus its coefficients' inverse.
fn rebuild(
    rec: &mut Plane,
    at: (usize, usize),
    pred: &[i32; 256],
    size: usize,
    (bx, by): (usize, usize),
    coeffs: &Block,
) {
    for (i, d) in inverse(coeffs).iter().enumerate() {
        let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
        rec.set(at.0 + x, at.1 + y, pred.get(y * size + x).copied().unwrap_or(0) + d);
    }
}

/// A block's coefficients (raster order) as levels in the written order from `first`, and the
/// coefficients the decoder will take from them (raster order).
fn quantize(c: &[f32; 16], first: usize, (dc, ac): (i32, i32), round_ac: bool) -> ([i32; 16], Block) {
    let mut levels = [0i32; 16];
    let mut back = [0i32; 16];
    for (l, &at) in levels.iter_mut().zip(&ZIGZAG).skip(first) {
        let step = if at == 0 { dc } else { ac };
        *l = level(c.get(at).copied().unwrap_or(0.0), step, at == 0 || round_ac);
        if let Some(b) = back.get_mut(at) {
            *b = *l * step;
        }
    }
    (levels, back)
}

/// The "had any" flags of the macroblocks above (one set a column) and to the left: Y2, four
/// luma, two U, two V.
type Flags = [u8; 9];

fn flag(f: &Flags, i: usize) -> usize {
    usize::from(f.get(i).copied().unwrap_or(0))
}

fn set_flag(f: &mut Flags, i: usize, had: bool) {
    if let Some(v) = f.get_mut(i) {
        *v = u8::from(had);
    }
}

/// The VP8 frame (its tag, the key frame's start code and size, both partitions).
fn frame(rgba: &[u8], w: usize, h: usize, q: usize) -> Result<Vec<u8>, String> {
    let (mbw, mbh) = (w.div_ceil(16), h.div_ceil(16));
    let [sy, su, sv] = planes(rgba, w, h, mbw, mbh);
    let (mut ry, mut ru, mut rv) = (sy.blank_like(), su.blank_like(), sv.blank_like());
    let steps = Steps::at(q);
    let mut head = Bits::new();
    // the colour space, clamping, no segments, the normal filter at level 0 and no sharpness, no
    // filter adjustments, one token partition
    for (n, v) in [(1, 0), (1, 0), (1, 0), (1, 0), (6, 0), (3, 0), (1, 0), (2, 0)] {
        head.literal(n, v);
    }
    // the quantizer and none of its five deltas; nothing kept for later frames; every token
    // chance as it starts; every macroblock's coefficients written (none skipped)
    head.literal(7, q as u32);
    head.literal(5, 0);
    head.literal(1, 0);
    for c in TOKEN_UPDATE_PROBS {
        head.put(c, false);
    }
    head.literal(1, 0);
    let mut body = Bits::new();
    let mut top = vec![[0u8; 9]; mbw];
    for mby in 0..mbh {
        let mut left: Flags = [0; 9];
        for mbx in 0..mbw {
            let mut above: Flags = top.get(mbx).copied().unwrap_or_default();
            let at = (mbx * 16, mby * 16);
            // the luma's mode, as the key frame's tree has it: not split, then which
            let ymode = best_mode(&[(&sy, &ry)], at.0, at.1, 16);
            head.put(145, true);
            head.put(156, ymode == H_PRED || ymode == TM_PRED);
            if ymode == H_PRED || ymode == TM_PRED {
                head.put(128, ymode == TM_PRED);
            } else {
                head.put(163, ymode == V_PRED);
            }
            let pred = predict(&ry, at.0, at.1, 16, ymode);
            let coeffs: [[f32; 16]; 16] =
                std::array::from_fn(|b| forward(&residual(&sy, at, &pred, 16, (b % 4, b / 4))));
            let dc = forward_wht(coeffs.map(|c| c.first().copied().unwrap_or(0.0)));
            let (y2_levels, y2_back) = quantize(&dc, 0, steps.y2, true);
            let had = tokens(&mut body, Y2, 0, flag(&above, 0) + flag(&left, 0), &y2_levels);
            set_flag(&mut above, 0, had);
            set_flag(&mut left, 0, had);
            let dcs = inverse_wht(&y2_back);
            for (b, (c, dc)) in coeffs.iter().zip(dcs).enumerate() {
                let (bx, by) = (b % 4, b / 4);
                let (levels, mut back) = quantize(c, 1, steps.y, false);
                if let Some(d) = back.first_mut() {
                    *d = dc;
                }
                let had = tokens(&mut body, Y_AFTER_Y2, 1, flag(&above, 1 + bx) + flag(&left, 1 + by), &levels);
                set_flag(&mut above, 1 + bx, had);
                set_flag(&mut left, 1 + by, had);
                rebuild(&mut ry, at, &pred, 16, (bx, by), &back);
            }
            // the chroma: one mode for both planes
            let cat = (mbx * 8, mby * 8);
            let uvmode = best_mode(&[(&su, &ru), (&sv, &rv)], cat.0, cat.1, 8);
            head.put(142, uvmode != DC_PRED);
            if uvmode != DC_PRED {
                head.put(114, uvmode != V_PRED);
                if uvmode != V_PRED {
                    head.put(183, uvmode == TM_PRED);
                }
            }
            for (slot, src, rec) in [(5, &su, &mut ru), (7, &sv, &mut rv)] {
                let pred = predict(rec, cat.0, cat.1, 8, uvmode);
                for b in 0..4 {
                    let (bx, by) = (b % 2, b / 2);
                    let c = forward(&residual(src, cat, &pred, 8, (bx, by)));
                    let (levels, back) = quantize(&c, 0, steps.uv, false);
                    let had = tokens(&mut body, CHROMA, 0, flag(&above, slot + bx) + flag(&left, slot + by), &levels);
                    set_flag(&mut above, slot + bx, had);
                    set_flag(&mut left, slot + by, had);
                    rebuild(rec, cat, &pred, 8, (bx, by), &back);
                }
            }
            if let Some(t) = top.get_mut(mbx) {
                *t = above;
            }
        }
    }
    let first = head.finish();
    let second = body.finish();
    if first.len() >= 1 << 19 {
        return Err("too big for a lossy WebP".to_owned());
    }
    let mut out = Vec::with_capacity(10 + first.len() + second.len());
    // the tag: a key frame, version 0, shown, the first partition's size
    let tag = ((first.len() as u32) << 5) | (1 << 4);
    out.extend_from_slice(&tag.to_le_bytes()[..3]);
    out.extend_from_slice(&[0x9d, 0x01, 0x2a]);
    out.extend_from_slice(&(w as u16).to_le_bytes());
    out.extend_from_slice(&(h as u16).to_le_bytes());
    out.extend_from_slice(&first);
    out.extend_from_slice(&second);
    Ok(out)
}

// ---------------------------------------------------------------- the format's tables

#[rustfmt::skip]
const TOKEN_PROBS: [u8; 1056] = [
    128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128,
    128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128,
    128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128,
    253, 136, 254, 255, 228, 219, 128, 128, 128, 128, 128,
    189, 129, 242, 255, 227, 213, 255, 219, 128, 128, 128,
    106, 126, 227, 252, 214, 209, 255, 255, 128, 128, 128,
    1, 98, 248, 255, 236, 226, 255, 255, 128, 128, 128,
    181, 133, 238, 254, 221, 234, 255, 154, 128, 128, 128,
    78, 134, 202, 247, 198, 180, 255, 219, 128, 128, 128,
    1, 185, 249, 255, 243, 255, 128, 128, 128, 128, 128,
    184, 150, 247, 255, 236, 224, 128, 128, 128, 128, 128,
    77, 110, 216, 255, 236, 230, 128, 128, 128, 128, 128,
    1, 101, 251, 255, 241, 255, 128, 128, 128, 128, 128,
    170, 139, 241, 252, 236, 209, 255, 255, 128, 128, 128,
    37, 116, 196, 243, 228, 255, 255, 255, 128, 128, 128,
    1, 204, 254, 255, 245, 255, 128, 128, 128, 128, 128,
    207, 160, 250, 255, 238, 128, 128, 128, 128, 128, 128,
    102, 103, 231, 255, 211, 171, 128, 128, 128, 128, 128,
    1, 152, 252, 255, 240, 255, 128, 128, 128, 128, 128,
    177, 135, 243, 255, 234, 225, 128, 128, 128, 128, 128,
    80, 129, 211, 255, 194, 224, 128, 128, 128, 128, 128,
    1, 1, 255, 128, 128, 128, 128, 128, 128, 128, 128,
    246, 1, 255, 128, 128, 128, 128, 128, 128, 128, 128,
    255, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128,
    198, 35, 237, 223, 193, 187, 162, 160, 145, 155, 62,
    131, 45, 198, 221, 172, 176, 220, 157, 252, 221, 1,
    68, 47, 146, 208, 149, 167, 221, 162, 255, 223, 128,
    1, 149, 241, 255, 221, 224, 255, 255, 128, 128, 128,
    184, 141, 234, 253, 222, 220, 255, 199, 128, 128, 128,
    81, 99, 181, 242, 176, 190, 249, 202, 255, 255, 128,
    1, 129, 232, 253, 214, 197, 242, 196, 255, 255, 128,
    99, 121, 210, 250, 201, 198, 255, 202, 128, 128, 128,
    23, 91, 163, 242, 170, 187, 247, 210, 255, 255, 128,
    1, 200, 246, 255, 234, 255, 128, 128, 128, 128, 128,
    109, 178, 241, 255, 231, 245, 255, 255, 128, 128, 128,
    44, 130, 201, 253, 205, 192, 255, 255, 128, 128, 128,
    1, 132, 239, 251, 219, 209, 255, 165, 128, 128, 128,
    94, 136, 225, 251, 218, 190, 255, 255, 128, 128, 128,
    22, 100, 174, 245, 186, 161, 255, 199, 128, 128, 128,
    1, 182, 249, 255, 232, 235, 128, 128, 128, 128, 128,
    124, 143, 241, 255, 227, 234, 128, 128, 128, 128, 128,
    35, 77, 181, 251, 193, 211, 255, 205, 128, 128, 128,
    1, 157, 247, 255, 236, 231, 255, 255, 128, 128, 128,
    121, 141, 235, 255, 225, 227, 255, 255, 128, 128, 128,
    45, 99, 188, 251, 195, 217, 255, 224, 128, 128, 128,
    1, 1, 251, 255, 213, 255, 128, 128, 128, 128, 128,
    203, 1, 248, 255, 255, 128, 128, 128, 128, 128, 128,
    137, 1, 177, 255, 224, 255, 128, 128, 128, 128, 128,
    253, 9, 248, 251, 207, 208, 255, 192, 128, 128, 128,
    175, 13, 224, 243, 193, 185, 249, 198, 255, 255, 128,
    73, 17, 171, 221, 161, 179, 236, 167, 255, 234, 128,
    1, 95, 247, 253, 212, 183, 255, 255, 128, 128, 128,
    239, 90, 244, 250, 211, 209, 255, 255, 128, 128, 128,
    155, 77, 195, 248, 188, 195, 255, 255, 128, 128, 128,
    1, 24, 239, 251, 218, 219, 255, 205, 128, 128, 128,
    201, 51, 219, 255, 196, 186, 128, 128, 128, 128, 128,
    69, 46, 190, 239, 201, 218, 255, 228, 128, 128, 128,
    1, 191, 251, 255, 255, 128, 128, 128, 128, 128, 128,
    223, 165, 249, 255, 213, 255, 128, 128, 128, 128, 128,
    141, 124, 248, 255, 255, 128, 128, 128, 128, 128, 128,
    1, 16, 248, 255, 255, 128, 128, 128, 128, 128, 128,
    190, 36, 230, 255, 236, 255, 128, 128, 128, 128, 128,
    149, 1, 255, 128, 128, 128, 128, 128, 128, 128, 128,
    1, 226, 255, 128, 128, 128, 128, 128, 128, 128, 128,
    247, 192, 255, 128, 128, 128, 128, 128, 128, 128, 128,
    240, 128, 255, 128, 128, 128, 128, 128, 128, 128, 128,
    1, 134, 252, 255, 255, 128, 128, 128, 128, 128, 128,
    213, 62, 250, 255, 255, 128, 128, 128, 128, 128, 128,
    55, 93, 255, 128, 128, 128, 128, 128, 128, 128, 128,
    128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128,
    128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128,
    128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128,
    202, 24, 213, 235, 186, 191, 220, 160, 240, 175, 255,
    126, 38, 182, 232, 169, 184, 228, 174, 255, 187, 128,
    61, 46, 138, 219, 151, 178, 240, 170, 255, 216, 128,
    1, 112, 230, 250, 199, 191, 247, 159, 255, 255, 128,
    166, 109, 228, 252, 211, 215, 255, 174, 128, 128, 128,
    39, 77, 162, 232, 172, 180, 245, 178, 255, 255, 128,
    1, 52, 220, 246, 198, 199, 249, 220, 255, 255, 128,
    124, 74, 191, 243, 183, 193, 250, 221, 255, 255, 128,
    24, 71, 130, 219, 154, 170, 243, 182, 255, 255, 128,
    1, 182, 225, 249, 219, 240, 255, 224, 128, 128, 128,
    149, 150, 226, 252, 216, 205, 255, 171, 128, 128, 128,
    28, 108, 170, 242, 183, 194, 254, 223, 255, 255, 128,
    1, 81, 230, 252, 204, 203, 255, 192, 128, 128, 128,
    123, 102, 209, 247, 188, 196, 255, 233, 128, 128, 128,
    20, 95, 153, 243, 164, 173, 255, 203, 128, 128, 128,
    1, 222, 248, 255, 216, 213, 128, 128, 128, 128, 128,
    168, 175, 246, 252, 235, 205, 255, 255, 128, 128, 128,
    47, 116, 215, 255, 211, 212, 255, 255, 128, 128, 128,
    1, 121, 236, 253, 212, 214, 255, 255, 128, 128, 128,
    141, 84, 213, 252, 201, 202, 255, 219, 128, 128, 128,
    42, 80, 160, 240, 162, 185, 255, 205, 128, 128, 128,
    1, 1, 255, 128, 128, 128, 128, 128, 128, 128, 128,
    244, 1, 255, 128, 128, 128, 128, 128, 128, 128, 128,
    238, 1, 255, 128, 128, 128, 128, 128, 128, 128, 128,
];

#[rustfmt::skip]
const TOKEN_UPDATE_PROBS: [u8; 1056] = [
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    176, 246, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    223, 241, 252, 255, 255, 255, 255, 255, 255, 255, 255,
    249, 253, 253, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 244, 252, 255, 255, 255, 255, 255, 255, 255, 255,
    234, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    253, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 246, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    239, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    254, 255, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 248, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    251, 255, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    251, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    254, 255, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 254, 253, 255, 254, 255, 255, 255, 255, 255, 255,
    250, 255, 254, 255, 254, 255, 255, 255, 255, 255, 255,
    254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    217, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    225, 252, 241, 253, 255, 255, 254, 255, 255, 255, 255,
    234, 250, 241, 250, 253, 255, 253, 254, 255, 255, 255,
    255, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    223, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    238, 253, 254, 254, 255, 255, 255, 255, 255, 255, 255,
    255, 248, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    249, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 253, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    247, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    252, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    253, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 254, 253, 255, 255, 255, 255, 255, 255, 255, 255,
    250, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    186, 251, 250, 255, 255, 255, 255, 255, 255, 255, 255,
    234, 251, 244, 254, 255, 255, 255, 255, 255, 255, 255,
    251, 251, 243, 253, 254, 255, 254, 255, 255, 255, 255,
    255, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    236, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    251, 253, 253, 254, 254, 255, 255, 255, 255, 255, 255,
    255, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    254, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    254, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    248, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    250, 254, 252, 254, 255, 255, 255, 255, 255, 255, 255,
    248, 254, 249, 253, 255, 255, 255, 255, 255, 255, 255,
    255, 253, 253, 255, 255, 255, 255, 255, 255, 255, 255,
    246, 253, 253, 255, 255, 255, 255, 255, 255, 255, 255,
    252, 254, 251, 254, 254, 255, 255, 255, 255, 255, 255,
    255, 254, 252, 255, 255, 255, 255, 255, 255, 255, 255,
    248, 254, 253, 255, 255, 255, 255, 255, 255, 255, 255,
    253, 255, 254, 254, 255, 255, 255, 255, 255, 255, 255,
    255, 251, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    245, 251, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    253, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 251, 253, 255, 255, 255, 255, 255, 255, 255, 255,
    252, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 252, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    249, 255, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 254, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 253, 255, 255, 255, 255, 255, 255, 255, 255,
    250, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
];

#[rustfmt::skip]
const DC_STEP: [u16; 128] = [
    4, 5, 6, 7, 8, 9, 10, 10, 11, 12, 13, 14, 15, 16, 17, 17,
    18, 19, 20, 20, 21, 21, 22, 22, 23, 23, 24, 25, 25, 26, 27, 28,
    29, 30, 31, 32, 33, 34, 35, 36, 37, 37, 38, 39, 40, 41, 42, 43,
    44, 45, 46, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58,
    59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74,
    75, 76, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89,
    91, 93, 95, 96, 98, 100, 101, 102, 104, 106, 108, 110, 112, 114, 116, 118,
    122, 124, 126, 128, 130, 132, 134, 136, 138, 140, 143, 145, 148, 151, 154, 157,
];

#[rustfmt::skip]
const AC_STEP: [u16; 128] = [
    4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
    20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35,
    36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51,
    52, 53, 54, 55, 56, 57, 58, 60, 62, 64, 66, 68, 70, 72, 74, 76,
    78, 80, 82, 84, 86, 88, 90, 92, 94, 96, 98, 100, 102, 104, 106, 108,
    110, 112, 114, 116, 119, 122, 125, 128, 131, 134, 137, 140, 143, 146, 149, 152,
    155, 158, 161, 164, 167, 170, 173, 177, 181, 185, 189, 193, 197, 201, 205, 209,
    213, 217, 221, 225, 229, 234, 239, 245, 249, 254, 259, 264, 269, 274, 279, 284,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A test picture: smooth ramps, a hard-edged disc and a fine weave (grain over it when
    /// `grain`), all opaque, or with its right third clear and a soft edge before it.
    fn picture(w: u32, h: u32, clear: bool) -> Vec<u8> {
        grainy(w, h, clear, false)
    }

    fn grainy(w: u32, h: u32, clear: bool, grain: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let mut seed = 99u32;
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
                let disc = (fx - 0.4).powi(2) + (fy - 0.5).powi(2) < 0.06;
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let noise = if grain { ((seed >> 16) % 21) as f32 } else { 0.0 };
                let weave = ((x * 7 + y * 13) % 11) as f32 * 3.0 + noise;
                let (r, g, b) =
                    if disc { (230.0, 40.0, 60.0) } else { (255.0 * fx, 200.0 * fy + weave, 120.0 + weave) };
                let a = if !clear {
                    255
                } else if fx > 0.7 {
                    0
                } else if fx > 0.6 {
                    ((0.7 - fx) * 2550.0) as u8
                } else {
                    255
                };
                out.extend_from_slice(&[r as u8, g as u8, b as u8, a]);
            }
        }
        out
    }

    fn decode(bytes: &[u8]) -> ((u32, u32), bool, Vec<u8>) {
        let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).unwrap();
        let mut buf = vec![0; d.output_buffer_size().unwrap()];
        d.read_image(&mut buf).unwrap();
        let alpha = d.has_alpha();
        let rgba = if alpha { buf } else { buf.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect() };
        (d.dimensions(), alpha, rgba)
    }

    /// The peak signal-to-noise ratio of `b` against `a` over the colours of their opaque pixels.
    fn psnr(a: &[u8], b: &[u8]) -> f64 {
        let (mut e, mut n) = (0.0f64, 0.0f64);
        for (p, q) in a.chunks(4).zip(b.chunks(4)) {
            if p[3] == 255 {
                for k in 0..3 {
                    e += (f64::from(p[k]) - f64::from(q[k])).powi(2);
                    n += 1.0;
                }
            }
        }
        10.0 * (255.0f64 * 255.0 / (e / n).max(1e-9)).log10()
    }

    fn chunks(bytes: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        let mut at = 12;
        while at + 8 <= bytes.len() {
            let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            out.push(String::from_utf8_lossy(&bytes[at..at + 4]).into_owned());
            at += 8 + len + len % 2;
        }
        out
    }

    #[test]
    fn a_lossy_webp_reads_back_close_to_the_picture_at_its_size() {
        // sides that aren't whole macroblocks, an opaque picture: the simple container, one frame
        let (w, h) = (70, 45);
        let src = picture(w, h, false);
        let best = webp_lossy(&src, w, h, 100, None).unwrap();
        assert_eq!(chunks(&best), ["VP8 "]);
        let (size, alpha, back) = decode(&best);
        assert_eq!((size, alpha), ((w, h), false));
        let fine = psnr(&src, &back);
        let (_, _, back90) = decode(&webp_lossy(&src, w, h, 90, None).unwrap());
        let (_, _, back50) = decode(&webp_lossy(&src, w, h, 50, None).unwrap());
        let (p90, p50) = (psnr(&src, &back90), psnr(&src, &back50));
        // the halved chroma of the coloured weave costs the most (measured: 29.1, 28.6 and 25.7
        // dB); each lower quality further off
        assert!(fine > 27.0 && p90 > 26.0 && p50 > 23.0, "{fine} {p90} {p50}");
        assert!(fine > p90 && p90 > p50, "{fine} {p90} {p50}");
        // a grey picture keeps nearly all at the finest steps (the colours' rounding and the
        // steps' noise alone), less as the quality falls
        let grey: Vec<u8> = src.chunks(4).flat_map(|p| [p[1], p[1], p[1], 255]).collect();
        let at = |q: u8| psnr(&grey, &decode(&webp_lossy(&grey, w, h, q, None).unwrap()).2);
        let (g100, g50) = (at(100), at(50));
        assert!(g100 > 38.0 && g50 > 22.0 && g100 > g50, "{g100} {g50}");
    }

    #[test]
    fn a_lower_quality_makes_a_smaller_file_and_smaller_than_lossless() {
        let (w, h) = (128, 96);
        let src = grainy(w, h, false, true);
        let sizes: Vec<usize> =
            [100u8, 90, 75, 50, 10].iter().map(|q| webp_lossy(&src, w, h, *q, None).unwrap().len()).collect();
        assert!(sizes.windows(2).all(|s| s[0] > s[1]), "{sizes:?}");
        let mut lossless = Vec::new();
        image_webp::WebPEncoder::new(&mut lossless).encode(&src, w, h, image_webp::ColorType::Rgba8).unwrap();
        // at the default quality of a lossy file, well under half the lossless one
        assert!(sizes[2] * 2 < lossless.len(), "{} against {}", sizes[2], lossless.len());
    }

    #[test]
    fn clear_parts_go_in_a_lossless_alpha_chunk_and_a_profile_in_the_extended_container() {
        let (w, h) = (40, 33);
        let src = picture(w, h, true);
        let icc = vec![7u8; 41];
        let file = webp_lossy(&src, w, h, 80, Some(&icc)).unwrap();
        assert_eq!(chunks(&file), ["VP8X", "ICCP", "ALPH", "VP8 "]);
        assert_eq!(file[20] & 0x30, 0x30);
        let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(&file)).unwrap();
        assert_eq!(d.icc_profile().unwrap(), Some(icc.clone()));
        let (size, alpha, back) = decode(&file);
        assert_eq!((size, alpha), ((w, h), true));
        // the opacity exactly as it was
        assert!(src.chunks(4).zip(back.chunks(4)).all(|(a, b)| a[3] == b[3]));
        assert!(psnr(&src, &back) > 22.0, "{}", psnr(&src, &back));
        // the profile alone: no alpha chunk; neither: the simple container
        let opaque = picture(w, h, false);
        assert_eq!(chunks(&webp_lossy(&opaque, w, h, 80, Some(&icc)).unwrap()), ["VP8X", "ICCP", "VP8 "]);
        assert_eq!(chunks(&webp_lossy(&opaque, w, h, 80, None).unwrap()), ["VP8 "]);
        assert!(webp_lossy(&opaque, 0, h, 80, None).is_err() && webp_lossy(&opaque, w + 1, h, 80, None).is_err());
    }

    #[test]
    fn the_forward_transforms_are_undone_by_the_decoders() {
        let mut seed = 12345u32;
        for _ in 0..200 {
            let block: Block = std::array::from_fn(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                ((seed >> 16) % 511) as i32 - 255
            });
            let back = inverse(&forward(&block).map(|v| v.round() as i32));
            assert!(block.iter().zip(back).all(|(a, b)| (a - b).abs() <= 1), "{block:?} {back:?}");
            let dcs: [f32; 16] = block.map(|v| (v * 8) as f32);
            let back = inverse_wht(&forward_wht(dcs).map(|v| v.round() as i32));
            assert!(dcs.iter().zip(back).all(|(a, b)| (*a as i32 - b).abs() <= 1), "{dcs:?} {back:?}");
        }
        // the quantizer: 100 the finest, 0 the coarsest
        assert_eq!((quantizer(100), quantizer(0), quantizer(50)), (0, 127, 64));
    }
}
