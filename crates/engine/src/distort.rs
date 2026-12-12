//! Distortions: each pixel of the area takes the pixel at a place worked out from its own.
//!
//! The area is the selection's box (the whole picture with none). Places are measured from the
//! area's middle in steps where 32768 is the area's edge (each side of the middle on its own for
//! the filters with a centre), and the pixel nearest the place found is copied as it is.
//!
//! - **Pinch**: drawn in towards the middle (or pushed out for a negative strength): a point at
//!   t of the way to the edge reads t^(1 / (1 + s)) of the way (t^(1 - s) for s below 0).
//! - **Twirl**: turned about the middle by the twist × ((1 - t))^tension degrees.
//! - **Ripple**: turned to and fro by a sine of the distance, the turn fading out to the edge.
//! - **ZigZag**: shifted along a direction by a sine of the place across it.
//! - **Polar coordinates**: rows to rings (or back), or a sphere-like fold.
//! - **Curved surface**: a point t of the way out reads as far round a quarter of an ellipse's
//!   arc (a sphere, or a cylinder across one direction).
//! - **Fish-eye lens**: t of the way out reads tan(t / F) / tan(1 / F) of it, F by the strength.
//! - **Wave**: columns and rows shifted by a sum of waves drawn from a seed.
//!
//! The filters with a centre work on the whole box, each side of the centre on its own, or on an
//! ellipse round it.

use crate::raster::Raster;
use crate::selection::Selection;

/// Where a distortion with a centre works.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    /// The centre in the picture's pixels (the middle of the selection's box when none).
    pub centre: Option<(f32, f32)>,
    /// Only an ellipse round the centre (`radius`, `shape`), else the whole selection's box.
    pub specify: bool,
    /// The ellipse's radius in % of the box's shorter side (0..100).
    pub radius: f32,
    /// How the ellipse leans (-0.9..0.9): above 0 narrower, below 0 flatter.
    pub shape: f32,
}

impl Default for Area {
    fn default() -> Area {
        Area { centre: None, specify: false, radius: 50.0, shape: 0.0 }
    }
}

/// A distortion with its settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Distortion {
    /// Strength -100..100.
    Pinch { strength: f32, area: Area },
    /// Twist in degrees (-900..900, clockwise on the screen) and the tension (0.1..4).
    Twirl { twist: f32, tension: f32, area: Area },
    /// The swing in degrees (0..180) and the waves across the radius (0.1..30).
    Ripple { rotation: f32, waves: f32, area: Area },
    /// The waves' direction in degrees (0..180), height in % (0..200) and count (1..20).
    ZigZag { angle: f32, height: f32, waves: f32 },
    /// 0 rows to rings, 1 rings to rows, 2 folded as a sphere.
    Polar { method: usize },
    /// Bulged as a sphere (or a cylinder at `angle` degrees, -180..180) by `strength`
    /// (-100..100).
    Curved { strength: f32, cylinder: bool, angle: f32, area: Area },
    /// Magnified in the middle as through a lens, by `distortion` (0..100).
    FishEye { distortion: f32, area: Area },
    /// Random waves.
    Wave(Waves),
}

/// The wave filter's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waves {
    /// 0 sine, 1 triangle, 2 square.
    pub shape: usize,
    /// How many waves are added up (1..20).
    pub count: f32,
    /// The shortest and longest wavelength, % of the box's longer side (0.1..100 each).
    pub length: (f32, f32),
    /// The least and most height, % of the box's shorter side shared by the waves (0.1..100).
    pub height: (f32, f32),
    /// How much of the waves goes across and how much down, % (0..100 each).
    pub ratio: (f32, f32),
    /// Off the box's edge the edge pixels repeat (else the far side comes round).
    pub repeat_edge: bool,
    /// The waves' lengths and heights are drawn from this (0..32767).
    pub seed: u32,
}

impl Default for Waves {
    fn default() -> Waves {
        Waves {
            shape: 0,
            count: 1.0,
            length: (10.0, 40.0),
            height: (10.0, 40.0),
            ratio: (100.0, 100.0),
            repeat_edge: false,
            seed: 0,
        }
    }
}

impl Waves {
    /// How far each column's (then each row's) pixels move, in 4096ths of a step, for the box
    /// `b`: 65536 each.
    fn table(&self, (x0, y0, x1, y1): (i32, i32, i32, i32)) -> Vec<f64> {
        let (bw, bh) = (f64::from((x1 - x0).max(1)), f64::from((y1 - y0).max(1)));
        // the shorter side's steps squeezed to keep the waves round
        let a = (bw * 65536.0 / bh).trunc() / 65536.0;
        let (sx, sy) = if a > 1.0 { (1.0 / a, 1.0) } else { (1.0, a) };
        let (ox, oy) = (EDGE * (1.0 - sx) / sx, EDGE * (1.0 - sy) / sy);
        let per = |v: f32| f64::from(v.clamp(0.1, 100.0)) * 655.36;
        let (lmin, lmax, hmin, hmax) = (per(self.length.0), per(self.length.1), per(self.height.0), per(self.height.1));
        let n = f64::from(self.count.clamp(1.0, 20.0).round());
        let mut state = self.seed.min(32767);
        let mut draw = || {
            state = state.wrapping_mul(214_013).wrapping_add(2_531_011);
            f64::from((state >> 16) & 32767)
        };
        let shape = |phase: f64, square: f64| match self.shape {
            0 => (2.0 * HALF_TURN * phase).sin(),
            1 => {
                let k = (65536.0 * phase).trunc().rem_euclid(65536.0);
                if k <= 16384.0 {
                    k / 16384.0
                } else if k <= 49152.0 {
                    (EDGE - k) / 16384.0
                } else {
                    (k - 65536.0) / 16384.0
                }
            }
            _ => {
                let k = (65536.0 * square).trunc().rem_euclid(65536.0);
                if k <= 16384.0 || (k > EDGE && k <= 49152.0) { 1.0 } else { -1.0 }
            }
        };
        let (mut across, mut down) = (vec![0.0; 65536], vec![0.0; 65536]);
        for _ in 0..n as usize {
            // one draw sets both the length and the height
            let r = draw();
            let len = lmin + (lmax - lmin) * r / 32767.0;
            let height = (hmin + (hmax - hmin) * r / 32767.0) / n;
            for (j, (a, d)) in across.iter_mut().zip(down.iter_mut()).enumerate() {
                let j = j as f64;
                *a += height * sx * shape((j + ox) * sx / len, (j + lmin + ox) * sx / len);
                *d += height * sy * shape((j + oy) * sy / len, (j + lmin + oy) * sy / len);
            }
        }
        let (h, v) = (f64::from(self.ratio.0.clamp(0.0, 100.0)), f64::from(self.ratio.1.clamp(0.0, 100.0)));
        across
            .iter()
            .map(|a| (4096.0 * a * h / 100.0).trunc())
            .chain(down.iter().map(|d| (4096.0 * d * v / 100.0).trunc()))
            .collect()
    }
}

/// A curved surface's arc lengths: how far round the quarter of the curve (s cos θ, sin θ) each
/// of 65536 steps of θ is, as a share of the whole.
fn arc_lengths(s: f64) -> Vec<f64> {
    let at = |k: usize| {
        let th = k as f64 * QUARTER_TURN / 65536.0;
        (s * th.cos(), th.sin())
    };
    let mut c = Vec::with_capacity(65536);
    let mut sum = 0.0;
    let mut last = at(0);
    for k in 0..65536 {
        let p = at(k);
        sum += (p.0 - last.0).hypot(p.1 - last.1);
        c.push(sum);
        last = p;
    }
    let whole = sum.max(1e-12);
    c.iter().map(|v| v / whole).collect()
}

/// Where a pixel of the result comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// As it was.
    Keep,
    /// Clear.
    Clear,
    /// The pixel at this place.
    At(i32, i32),
}

const EDGE: f64 = 32768.0;
/// Half and a quarter of a turn in radians, held to six decimals.
const HALF_TURN: f64 = 3_141_592.0 / 1e6;
const QUARTER_TURN: f64 = 1_570_796.0 / 1e6;

/// One axis of the area: from `lo` to `hi` (the last pixel `hi - 1`), the middle at `mid`.
#[derive(Clone, Copy, Debug)]
struct Axis {
    lo: f64,
    hi: f64,
    mid: f64,
    /// Each side of the middle on its own (the filters with a centre), else one scale both ways.
    sides: bool,
}

impl Axis {
    fn new(lo: i32, hi: i32, sides: bool) -> Axis {
        let (lo, hi) = (f64::from(lo), f64::from(hi));
        Axis { lo, hi, mid: (lo + hi) / 2.0, sides }
    }

    /// Whether the pixel `x` is written.
    fn holds(self, x: f64) -> bool {
        (self.lo..self.hi).contains(&x)
    }

    /// The pixel `x` in steps from the middle.
    fn to_steps(self, x: f64) -> f64 {
        if !self.sides {
            let half = ((self.hi - self.lo) / 2.0).max(1e-9);
            return ((x - self.mid) / half * EDGE).trunc().clamp(-EDGE, EDGE - 1.0);
        }
        if x > self.mid {
            ((x - self.mid) / (self.hi - self.mid).max(1e-9) * EDGE).trunc().clamp(0.0, EDGE - 1.0)
        } else {
            ((x - self.mid) / (self.mid - self.lo + 1.0) * EDGE).trunc().clamp(-EDGE, 0.0)
        }
    }

    /// The pixel nearest `k` steps from the middle.
    fn to_pixel(self, k: f64) -> i32 {
        let x = if !self.sides {
            (self.mid + k * (self.hi - self.lo) / 2.0 / EDGE).clamp(self.lo, self.hi - 1.0)
        } else if k > 0.0 {
            (self.mid + k * (self.hi - self.mid) / EDGE).clamp(self.mid, self.hi - 1.0)
        } else {
            (self.mid + k * (self.mid - self.lo + 1.0) / EDGE).clamp(self.lo, self.mid)
        };
        (x + 0.5).floor() as i32
    }
}

/// The sine of `k` 65536ths of a turn, in 65536ths, rounded.
fn sine(k: f64) -> f64 {
    let k = k.rem_euclid(65536.0).trunc();
    (65536.0 * (k * 6.283184 / 65536.0).sin() + 0.5).floor()
}

/// How far a point `i` steps from the middle is read from, in 16384ths of `i`, capped so the
/// place stays in reach.
fn capped(i: f64, scale: f64) -> f64 {
    let t = (16384.0 * scale).trunc();
    if t * i >= 536_870_912.0 { (536_854_528.0 / i).trunc() } else { t }
}

impl Distortion {
    /// The menu item's and undo step's name.
    pub fn name(&self) -> &'static str {
        match self {
            Distortion::Pinch { .. } => "Pinch",
            Distortion::Twirl { .. } => "Twirl",
            Distortion::Ripple { .. } => "Ripple",
            Distortion::ZigZag { .. } => "ZigZag",
            Distortion::Polar { .. } => "Polar coordinates",
            Distortion::Curved { .. } => "Curved surface",
            Distortion::FishEye { .. } => "Fish-eye lens",
            Distortion::Wave(_) => "Wave",
        }
    }

    /// What it works out once for the box `b`: a curved surface's arc lengths, the waves' moves.
    fn table(&self, b: (i32, i32, i32, i32)) -> Vec<f64> {
        match *self {
            Distortion::Curved { strength, .. } if strength >= 0.0 => {
                arc_lengths(f64::from(strength.min(100.0)) / 100.0)
            }
            Distortion::Wave(w) => w.table(b),
            _ => Vec::new(),
        }
    }

    /// Where it works, for the filters with a centre.
    pub fn area(&self) -> Option<Area> {
        match *self {
            Distortion::Pinch { area, .. }
            | Distortion::Twirl { area, .. }
            | Distortion::Ripple { area, .. }
            | Distortion::Curved { area, .. }
            | Distortion::FishEye { area, .. } => Some(area),
            _ => None,
        }
    }

    /// The axes steps are measured on in the box `b` (from (x0, y0) to (x1, y1), the far edges
    /// outside), holding the pixels written.
    fn axes(&self, (x0, y0, x1, y1): (i32, i32, i32, i32)) -> (Axis, Axis) {
        let Some(a) = self.area() else { return (Axis::new(x0, x1, false), Axis::new(y0, y1, false)) };
        let (bx0, by0, bx1, by1) = (f64::from(x0), f64::from(y0), f64::from(x1), f64::from(y1));
        let finite = a.centre.filter(|(cx, cy)| cx.is_finite() && cy.is_finite());
        let (px, py) = finite.map_or(((bx0 + bx1) / 2.0, (by0 + by1) / 2.0), |(cx, cy)| (f64::from(cx), f64::from(cy)));
        if !a.specify {
            // each side of the centre (kept in the box) on its own, out to the box's edges
            let cx = px.clamp(bx0, (bx1 - 1.0).max(bx0));
            let cy = py.clamp(by0, (by1 - 1.0).max(by0));
            return (Axis { lo: bx0, hi: bx1, mid: cx, sides: true }, Axis { lo: by0, hi: by1, mid: cy, sides: true });
        }
        // an ellipse round the centre: the radius a share of the shorter side, one half-axis
        // shortened by the shape
        let r = ((bx1 - bx0).min(by1 - by0) * f64::from(a.radius.clamp(0.0, 100.0)) / 100.0).trunc();
        let shape = f64::from(a.shape.clamp(-0.9, 0.9));
        let (hx, hy) = if shape > 0.0 { (((1.0 - shape) * r).trunc(), r) } else { (r, ((1.0 + shape) * r).trunc()) };
        (
            Axis { lo: px - hx, hi: px + hx, mid: px, sides: false },
            Axis { lo: py - hy, hi: py + hy, mid: py, sides: false },
        )
    }

    /// Where the pixel (`x`, `y`) of the box from (`x0`, `y0`) to (`x1`, `y1`) (the far edges
    /// outside: the selection's, else the picture's) comes from.
    pub fn source(&self, x: i32, y: i32, b: (i32, i32, i32, i32)) -> Source {
        self.source_in(x, y, b, &self.table(b))
    }

    /// As `source`, with the table worked out for the box.
    fn source_in(&self, x: i32, y: i32, b: (i32, i32, i32, i32), table: &[f64]) -> Source {
        let (ax, ay) = self.axes(b);
        if !ax.holds(f64::from(x)) || !ay.holds(f64::from(y)) {
            return Source::Keep;
        }
        let (u, v) = (ax.to_steps(f64::from(x)), ay.to_steps(f64::from(y)));
        let d = u.hypot(v);
        let i = d.trunc();
        let back = |kx: f64, ky: f64| Source::At(ax.to_pixel(kx), ay.to_pixel(ky));
        let reach = |k: f64| (-EDGE..EDGE).contains(&k);
        match *self {
            Distortion::Pinch { strength, .. } => {
                let s = f64::from(strength.clamp(-100.0, 100.0)) / 100.0;
                let e = if s >= 0.0 { 1.0 / (1.0 + s) } else { 1.0 - s };
                let scale = if i <= 0.0 || i >= EDGE {
                    1.0
                } else {
                    let t = i / EDGE;
                    t.powf(e) / t
                };
                let k = if i >= EDGE { 16384.0 } else { capped(i, scale) };
                let pull = |c: f64| (k * c / 16384.0).trunc().clamp(-EDGE, EDGE);
                back(pull(u), pull(v))
            }
            Distortion::Twirl { twist, tension, .. } => {
                let p = if i < EDGE { ((EDGE - i) / 32767.0).powf(f64::from(tension.clamp(0.1, 4.0))) } else { 0.0 };
                let turn = (f64::from(twist.clamp(-900.0, 900.0)) * p / 360.0 * 65536.0).trunc();
                let (c, s) = ((sine(turn + 16384.0) / 4.0).floor(), (sine(turn) / 4.0).floor());
                let (kx, ky) = (((u * c + v * s) / 16384.0).trunc(), ((-u * s + v * c) / 16384.0).trunc());
                if reach(kx) && reach(ky) { back(kx, ky) } else { Source::At(x, y) }
            }
            Distortion::Ripple { rotation, waves, .. } => {
                if i >= EDGE {
                    return Source::Keep;
                }
                let phase = ((i * f64::from(waves.clamp(0.1, 30.0)) / EDGE).fract() * 65536.0).trunc();
                let a = (-(std::f64::consts::PI * i / EDGE).sin() * f64::from(rotation.clamp(0.0, 180.0)) / 360.0
                    * sine(phase))
                .trunc();
                let (c, s) = ((a / 65536.0 * std::f64::consts::TAU).cos(), (a / 65536.0 * std::f64::consts::TAU).sin());
                back((u * c - v * s).trunc(), (u * s + v * c).trunc())
            }
            Distortion::ZigZag { angle, height, waves } => {
                let th = f64::from(angle.clamp(0.0, 180.0)).to_radians();
                let (c, s) = (th.cos(), th.sin());
                let p = (v * c - u * s).trunc();
                let phase = (((p + 65536.0) * f64::from(waves.clamp(1.0, 20.0)) / 65535.0).fract() * 65536.0).trunc();
                let q = (u * c + v * s + f64::from(height.clamp(0.0, 200.0)) / 100.0 * sine(phase)).trunc();
                let (kx, ky) = ((q * c - p * s).trunc(), (p * c + q * s).trunc());
                if reach(kx) && reach(ky) { back(kx, ky) } else { Source::Clear }
            }
            Distortion::Polar { method } => {
                let a = (v.atan2(u) / std::f64::consts::TAU * 65536.0).trunc().rem_euclid(65536.0);
                let r2 = (2.0 * d).trunc();
                match method {
                    0 => back((-a - 16384.0).rem_euclid(65536.0) - EDGE, r2.min(65535.0) - EDGE),
                    1 => {
                        let r = v + EDGE;
                        let kx = ((sine(EDGE - u) / 2.0).floor() * r / 65536.0).trunc();
                        let ky = ((sine(16384.0 - u) / 2.0).floor() * r / 65536.0).trunc();
                        back(kx, ky)
                    }
                    _ if r2 >= 65536.0 => Source::Clear,
                    _ => {
                        let rho = 65535.0 - r2;
                        let kx = ((sine(a + 16384.0) / 2.0).floor() * rho / 65536.0).trunc();
                        let ky = ((sine(a) / 2.0).floor() * rho / 65536.0).trunc();
                        back(kx, ky)
                    }
                }
            }
            Distortion::Curved { strength, cylinder, angle, .. } => {
                let s = f64::from(strength.clamp(-100.0, 100.0)) / 100.0;
                // how far `i` steps out reads, in 16384ths of `i`
                let scale = |i: f64| {
                    if i <= 0.0 || i > EDGE {
                        return 16384.0;
                    }
                    let t = i / EDGE;
                    let by = if s < 0.0 {
                        (t - s * ((HALF_TURN * t / 2.0).sin() - t)) / t
                    } else {
                        let k = (t.asin() * 65536.0 / QUARTER_TURN).trunc().min(65535.0);
                        table.get(k as usize).copied().unwrap_or(t) / t
                    };
                    capped(i, by)
                };
                let lim = |k: f64| k.trunc().clamp(-EDGE, EDGE - 1.0);
                if !cylinder {
                    let k = scale(i);
                    return back(lim(k * u / 16384.0), lim(k * v / 16384.0));
                }
                // across the cylinder's axis only
                let turn = (f64::from(angle.clamp(-180.0, 180.0)) * 65536.0 / 360.0).trunc();
                let (c, sn) = ((sine(turn + 16384.0) / 4.0).floor(), (sine(turn) / 4.0).floor());
                let p = ((u * c + v * sn) / 16384.0).trunc();
                let w = ((v * c - u * sn) / 16384.0).trunc();
                let q = (scale(p.abs()) * p / 16384.0).trunc();
                back(lim((q * c - w * sn) / 16384.0), lim((q * sn + w * c) / 16384.0))
            }
            Distortion::FishEye { distortion, .. } => {
                let dist = f64::from(distortion.clamp(0.0, 100.0));
                let kappa = if dist >= 10.0 { 1.0 - (dist - 10.0) / 90.0 } else { 1.0 + 0.9 * (10.0 - dist) };
                let f = EDGE * kappa + 21845.0;
                // in 1024ths of `i`: a tangent's growth, the edge's circle kept
                let k = if i <= 0.0 {
                    1024.0
                } else if i / f >= 1.5 {
                    EDGE
                } else {
                    ((i / f).tan() / i * 1024.0 * EDGE / (EDGE / f).tan()).trunc()
                };
                let (kx, ky) = ((k * u / 1024.0).trunc(), (k * v / 1024.0).trunc());
                if reach(kx) && reach(ky) { back(kx, ky) } else { Source::Clear }
            }
            Distortion::Wave(w) => {
                let at = |k: f64| table.get(k as usize).copied().unwrap_or(0.0);
                let kx = ((at(v + EDGE) + 4096.0 * u) / 4096.0).floor();
                let ky = ((at(u + EDGE + 65536.0) + 4096.0 * v) / 4096.0).floor();
                let edge = |k: f64| {
                    if w.repeat_edge { k.clamp(-EDGE, EDGE - 1.0) } else { (k + EDGE).rem_euclid(65536.0) - EDGE }
                };
                back(edge(kx), edge(ky))
            }
        }
    }

    /// `src` distorted over the selection's box (the whole picture with none). Each pixel mixes
    /// the original with the new one as far as it is selected, every byte of the straight colour
    /// and the opacity alike, rounded down; with `keep_alpha` (transparency locked) a pixel left
    /// clear turns white and every pixel keeps its opacity.
    pub fn apply_to(&self, src: &Raster, selection: Option<&Selection>, keep_alpha: bool) -> Raster {
        let (w, h) = (src.width() as i32, src.height() as i32);
        let b = selection.map(Selection::bounds).filter(|b| b.x1 > b.x0 && b.y1 > b.y0);
        let area = b.map_or((0, 0, w, h), |b| (b.x0, b.y0, b.x1, b.y1));
        let mut r = src.clone();
        let (x0, y0, x1, y1) = area;
        let table = self.table(area);
        for y in y0.max(0)..y1.min(h) {
            for x in x0.max(0)..x1.min(w) {
                let new = match self.source_in(x, y, area, &table) {
                    Source::Keep => continue,
                    // what the filter leaves out is clear black
                    Source::Clear => [0; 4],
                    Source::At(sx, sy) if (0..w).contains(&sx) && (0..h).contains(&sy) => {
                        straight(src.pixel(sx as u32, sy as u32))
                    }
                    // off the layer: clear white
                    Source::At(..) => [255, 255, 255, 0],
                };
                let m = selection.map_or(255, |s| s.at(x, y));
                if m == 0 {
                    continue;
                }
                let old = straight(src.pixel(x as u32, y as u32));
                r.set_pixel(x as u32, y as u32, premultiplied(mix(old, new, m, keep_alpha)));
            }
        }
        r.drop_clear_tiles();
        r
    }
}

/// The straight pixel `old` mixed with `new` as far as it is selected (`m` of 255), each byte
/// rounded down; locked (`keep_alpha`), one left clear turns white and the opacity stays.
fn mix(old: [u8; 4], new: [u8; 4], m: u8, keep_alpha: bool) -> [u8; 4] {
    let k = f64::from(m) / 255.0;
    let mut p = [0u8; 4];
    for ((v, o), n) in p.iter_mut().zip(old).zip(new) {
        *v = (f64::from(o) * (1.0 - k) + f64::from(n) * k).trunc().clamp(0.0, 255.0) as u8;
    }
    if keep_alpha {
        if p[3] == 0 {
            p = [255; 4];
        }
        p[3] = old[3];
    }
    p
}

/// A premultiplied pixel with its colour straight (white when clear).
fn straight(p: [u8; 4]) -> [u8; 4] {
    let a = u32::from(p[3]);
    if a == 0 {
        return [255, 255, 255, 0];
    }
    let c = |v: u8| ((u32::from(v) * 255 + a / 2) / a).min(255) as u8;
    [c(p[0]), c(p[1]), c(p[2]), p[3]]
}

/// A straight pixel premultiplied, rounded.
fn premultiplied(p: [u8; 4]) -> [u8; 4] {
    let a = u32::from(p[3]);
    let c = |v: u8| ((u32::from(v) * a + 127) / 255) as u8;
    [c(p[0]), c(p[1]), c(p[2]), p[3]]
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: (i32, i32, i32, i32) = (0, 0, 64, 64);
    const WHOLE: Area = Area { centre: None, specify: false, radius: 50.0, shape: 0.0 };

    #[test]
    fn the_area_moves_with_the_centre_or_shrinks_to_an_ellipse() {
        // centre at x 16: (24, 32) is 8 of the 48 px to the right edge, 5461 steps; read 16384 /
        // √(5461 / 32768) = 40133 16384ths of it, 13376 steps, 16 + 19.59 px
        let off = Area { centre: Some((16.0, 32.0)), ..WHOLE };
        assert_eq!(Distortion::Pinch { strength: 100.0, area: off }.source(24, 32, AREA), Source::At(36, 32));
        // an ellipse half as wide as tall (shape 0.5): the radius 32 (half of 64), 16 px across
        let narrow = Area { centre: Some((32.0, 32.0)), specify: true, radius: 50.0, shape: 0.5 };
        let p = Distortion::Pinch { strength: 100.0, area: narrow };
        // half way out (16384 steps) reads √0.5 of the way: 23170 steps, 32 + 11.31 px
        assert_eq!(p.source(40, 32, AREA), Source::At(43, 32));
        // down the full radius: 28672 steps read 30651 (16384 / √0.875 = 17515 16384ths)
        assert_eq!((p.source(10, 32, AREA), p.source(32, 60, AREA)), (Source::Keep, Source::At(32, 62)));
        let flat = Area { shape: -0.5, ..narrow };
        assert_eq!(Distortion::Pinch { strength: 100.0, area: flat }.source(32, 10, AREA), Source::Keep);
        assert_eq!(Area::default(), WHOLE);
    }

    #[test]
    fn the_steps_reach_the_areas_edges() {
        let a = Axis::new(0, 64, true);
        assert_eq!(
            (a.to_steps(32.0), a.to_steps(48.0), a.to_steps(63.0), a.to_steps(0.0)),
            (0.0, 16384.0, 31744.0, -31775.0)
        );
        assert_eq!((a.to_pixel(16384.0), a.to_pixel(-32768.0), a.to_pixel(32767.0)), (48, 0, 63));
        let b = Axis::new(0, 64, false);
        assert_eq!((b.to_steps(16.0), b.to_pixel(-16384.0)), (-16384.0, 16));
        assert_eq!((sine(16384.0), sine(0.0), sine(32768.0)), (65536.0, 0.0, 0.0));
    }

    #[test]
    fn pinch_reads_further_out_by_a_power_of_the_distance() {
        // 100: t^(1/2), so a quarter of the way out reads half of the way (and nothing at 0)
        let p = Distortion::Pinch { strength: 100.0, area: WHOLE };
        assert_eq!(p.source(40, 32, AREA), Source::At(48, 32));
        assert_eq!(p.source(32, 24, AREA), Source::At(32, 16));
        assert_eq!(Distortion::Pinch { strength: 0.0, area: WHOLE }.source(40, 37, AREA), Source::At(40, 37));
        // -100: t², a half of the way reads a quarter
        assert_eq!(Distortion::Pinch { strength: -100.0, area: WHOLE }.source(48, 32, AREA), Source::At(40, 32));
        // the middle and the corners stay
        assert_eq!(p.source(32, 32, AREA), Source::At(32, 32));
        assert_eq!(p.source(0, 0, AREA), Source::At(0, 0));
    }

    #[test]
    fn twirl_turns_the_middle_most_and_the_edge_not_at_all() {
        let t = Distortion::Twirl { twist: 90.0, tension: 2.0, area: WHOLE };
        // next to the middle nearly the whole 90°: the pixel right of it reads the one above
        assert_eq!(t.source(33, 32, AREA), Source::At(32, 31));
        // past the edge's circle nothing turns
        assert_eq!(t.source(2, 2, AREA), Source::At(2, 2));
        assert_eq!(
            Distortion::Twirl { twist: 0.0, tension: 2.0, area: WHOLE }.source(40, 20, AREA),
            Source::At(40, 20)
        );
    }

    #[test]
    fn ripple_and_zigzag_leave_a_flat_wave_alone() {
        assert_eq!(
            Distortion::Ripple { rotation: 0.0, waves: 5.0, area: WHOLE }.source(40, 20, AREA),
            Source::At(40, 20)
        );
        assert_eq!(Distortion::Ripple { rotation: 90.0, waves: 5.0, area: WHOLE }.source(1, 1, AREA), Source::Keep);
        assert_eq!(Distortion::ZigZag { angle: 0.0, height: 0.0, waves: 5.0 }.source(40, 20, AREA), Source::At(40, 20));
        // a quarter wave down (one wave): shifted right by the height, 10 % of the half width
        let z = Distortion::ZigZag { angle: 0.0, height: 10.0, waves: 1.0 };
        assert_eq!(z.source(32, 48, AREA), Source::At(38, 48));
        assert_eq!(Distortion::ZigZag { angle: 0.0, height: 200.0, waves: 1.0 }.source(60, 16, AREA), Source::Clear);
    }

    #[test]
    fn a_distortion_stays_in_the_selections_box() {
        use crate::filters::Filter;
        use crate::raster::Raster;
        use crate::selection::Selection;
        let mut r = Raster::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                r.set_pixel(x, y, [(x * 4) as u8, (y * 4) as u8, 0, 255]);
            }
        }
        // a 32 × 32 box from (16, 16): its corners clear (the sphere's fold), the rest as it was
        let sel =
            Selection::rectangle(64, 64, crate::geom::Vec2::new(16.0, 16.0), crate::geom::Vec2::new(48.0, 48.0), false);
        let out = Filter::Distort(Distortion::Polar { method: 2 }).apply(&r, Some(&sel));
        assert_eq!(
            (out.pixel(16, 16), out.pixel(15, 15), out.pixel(50, 30)),
            ([0; 4], r.pixel(15, 15), r.pixel(50, 30))
        );
        assert_eq!(
            Filter::Distort(Distortion::Pinch { strength: 0.0, area: WHOLE }).apply(&r, None).pixel(20, 41),
            r.pixel(20, 41)
        );
        assert_eq!(Filter::Distort(Distortion::Twirl { twist: 90.0, tension: 2.0, area: WHOLE }).name(), "Twirl");
    }

    #[test]
    fn the_selection_mixes_each_byte_straight_rounded_down() {
        // half selected (128): 200 × 127/255 = 99.6, 100 × 127/255 = 49.8, 200 × 128/255 = 100.4,
        // 255 × 127/255 + 128 × 128/255 = 191.25
        assert_eq!(mix([200, 100, 0, 255], [0, 0, 200, 128], 128, false), [99, 49, 100, 191]);
        assert_eq!(mix([200, 100, 0, 255], [0, 0, 200, 128], 255, false), [0, 0, 200, 128]);
        // locked: the opacity stays, and a pixel left clear turns white
        assert_eq!(mix([200, 100, 0, 255], [0; 4], 128, true), [99, 49, 0, 255]);
        assert_eq!(mix([200, 100, 0, 255], [0; 4], 255, true), [255, 255, 255, 255]);
        assert_eq!((straight([0, 0, 100, 128]), premultiplied([0, 0, 199, 128])), ([0, 0, 199, 128], [0, 0, 100, 128]));
    }

    #[test]
    fn a_half_selected_layer_mixes_the_clear_in() {
        use crate::selection::Selection;
        let mut r = Raster::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                r.set_pixel(x, y, [(x * 4) as u8, (y * 4) as u8, 0, 255]);
            }
        }
        let half = Selection::from_cover(64, 64, vec![128; 64 * 64]).expect("a selection");
        let z = Distortion::ZigZag { angle: 0.0, height: 200.0, waves: 1.0 };
        // (60, 16) is left clear: (240, 64, 0, 255) to (119, 31, 0, 127) straight, premultiplied
        assert_eq!(z.apply_to(&r, Some(&half), false).pixel(60, 16), [59, 15, 0, 127]);
        // locked: the opacity kept
        assert_eq!(z.apply_to(&r, Some(&half), true).pixel(60, 16), [119, 31, 0, 255]);
        // unselected: as it was
        let left = Selection::from_cover(64, 64, (0..64 * 64).map(|i| if i % 64 < 32 { 255 } else { 0 }).collect())
            .expect("a selection");
        assert_eq!(z.apply_to(&r, Some(&left), true).pixel(60, 16), r.pixel(60, 16));
    }

    #[test]
    fn a_curved_surface_bulges_by_the_arc_of_its_curve() {
        let c = |strength, cylinder, angle| Distortion::Curved { strength, cylinder, angle, area: WHOLE };
        // 100: a circle, so half way out reads asin(0.5) of a quarter turn, a third (10922 steps)
        assert_eq!(c(100.0, false, 0.0).source(48, 32, AREA), Source::At(43, 32));
        assert_eq!(c(100.0, false, 0.0).source(48, 40, AREA), Source::At(43, 37));
        // a cylinder: only across its axis (x at 0°, y at 90°)
        assert_eq!(c(100.0, true, 0.0).source(48, 40, AREA), Source::At(43, 40));
        assert_eq!(c(100.0, true, 90.0).source(48, 40, AREA), Source::At(48, 37));
        // -100: sin(π t / 2) / t, half way out reads √0.5 of the way (23170 steps)
        assert_eq!(c(-100.0, false, 0.0).source(48, 32, AREA), Source::At(55, 32));
        assert_eq!(c(0.0, false, 0.0).source(50, 20, AREA), Source::At(50, 20));
    }

    #[test]
    fn a_fish_eye_magnifies_the_middle_and_clears_past_its_reach() {
        let f = |distortion| Distortion::FishEye { distortion, area: WHOLE };
        // 100: F = 21845, half way out reads tan(0.75) / tan(1.5) of the way (135 1024ths)
        assert_eq!(f(100.0).source(48, 32, AREA), Source::At(34, 32));
        // 50: F = 32768 × 5/9 + 21845; 4096 steps read 787 1024ths of them
        assert_eq!(f(50.0).source(36, 32, AREA), Source::At(35, 32));
        assert_eq!(f(10.0).source(48, 32, AREA), Source::At(46, 32));
        // past 1.5 F: 32 times as far, off the box
        assert_eq!(f(100.0).source(1, 1, AREA), Source::Clear);
    }

    #[test]
    fn waves_move_columns_and_rows_and_come_round_the_edge() {
        // one sine wave half the box long, 10 % of it high (6553.6 steps); seed 0 draws 38
        let w = Waves { length: (50.0, 50.0), height: (10.0, 10.0), ..Waves::default() };
        // a quarter wave down the column: right by the whole height, 6.4 px
        assert_eq!(Distortion::Wave(w).source(32, 8, AREA), Source::At(38, 8));
        // past the right edge: round from the left, or the edge pixel
        assert_eq!(Distortion::Wave(w).source(63, 8, AREA), Source::At(5, 7));
        assert_eq!(Distortion::Wave(Waves { repeat_edge: true, ..w }).source(63, 8, AREA), Source::At(63, 7));
        assert_eq!(Distortion::Wave(Waves { ratio: (0.0, 0.0), ..w }).source(32, 8, AREA), Source::At(32, 8));
        // square: a whole height down as well (two turns in at the middle column)
        assert_eq!(Distortion::Wave(Waves { shape: 2, ..w }).source(32, 8, AREA), Source::At(38, 14));
        // lengths 10..90 %: seed 0 draws 38 (6614 steps), seed 20000 draws 32582 (58686 steps)
        let drawn = |seed| Distortion::Wave(Waves { length: (10.0, 90.0), seed, ..w }).source(32, 20, AREA);
        assert_eq!((drawn(0), drawn(20000)), (Source::At(36, 18), Source::At(37, 18)));
    }

    #[test]
    fn polar_coordinates_turn_rows_into_rings() {
        let rings = Distortion::Polar { method: 0 };
        // straight up from the middle reads the left column's top half
        assert_eq!(rings.source(32, 16, AREA), Source::At(0, 32));
        // straight right reads a quarter across
        assert_eq!(rings.source(48, 32, AREA), Source::At(48, 32));
        assert_eq!(Distortion::Polar { method: 2 }.source(0, 0, AREA), Source::Clear);
        assert_eq!(Distortion::Polar { method: 2 }.source(32, 32, AREA), Source::At(63, 32));
    }
}
