//! A stroke: the pen's samples turned into dabs, as a sub tool's settings say.
//!
//! - **Stabilization** smooths the pen's path (measured): each point becomes the average of the
//!   samples round it, as many samples as the level (more when drawing slowly or less when fast,
//!   as the mode says), the window narrowing at the stroke's two ends so it starts and ends where
//!   the pen did; its pressure is averaged with its place. A point is laid once the samples after
//!   it have come; over the last half-window's points (those still waiting) the pressure fades to
//!   nothing at the pen, times the square root of the samples left over half the window (measured
//!   on a pen whose size follows the pressure from nothing: it tapers to a point; one whose size
//!   doesn't follow it stays as wide). That tail is shown while the pen is held
//!   ([`StrokeEngine::tail`]) and laid as it is when the pen lifts. A mouse isn't stabilized at all
//!   (measured; [`StrokeEngine::unstabilized`]), and a tablet's pen and finger have a stabilization
//!   of their own ([`crate::steady`]).
//! - **The line** runs along a curve through the smoothed points ([`Curve`]), so a quick stroke whose
//!   samples lie far apart comes out as round as a slow one's. A piece waits for the sample after it,
//!   which says how it bends at its end; until then the tail shows it. Points close together, and a
//!   stroke held to a ruler or the grid ([`StrokeEngine::straight`]), are joined straight.
//! - **Dabs** are laid along the line one gap apart: a share of the dab's size (the
//!   automatic gaps), or the fixed interval's percentage of it. Each dab works out its size,
//!   density, opacity, thickness, angle, picture, flips, texture density, colour (the jitter) and
//!   paint mixing from the settings' dynamics and from starting and ending.
//! - **The spraying effect** scatters particles over the brush's size in place of each dab.
//! - **The second brush** (dual) lays its own dabs along the same path, flagged as its own.
//! - **Continuous spraying** keeps laying dabs while the pen stays still ([`StrokeEngine::tick`]).
//! - **When the stroke ends:** the taper carries a line on past the lift while its pressure was
//!   falling; and when the post correction is on, or an ending (or a starting by percentage) has
//!   something to drive, the stroke's dabs are worked out again whole ([`Finished::redo`]).
//!
//! Random values come from a generator seeded at the stroke's start, so working the stroke out
//! again lays the same dabs.

use crate::colour::Rgba;
use crate::dynamics::{Effector, FULL_VELOCITY, Input, velocity_input};
use crate::geom::Vec2;
use crate::materials::tip_image;
use crate::random::Random;
use crate::rulers::{Ruler, nearest_on};
use crate::steady::Steady;
use crate::subtool::{
    AUTO_MIN_STEP, BrushSettings, BrushTip, ColourJitter, DENSITY_PER_GAP, Flip, Gap, InOutKind, JitterTarget, Repeat,
    Spray, StabilizationMode, StrokeSettings, direction, soft_density_share, soft_gap_factor, target,
};
use crate::tip::Strip;
use std::f32::consts::{PI, TAU};

/// One input sample, in canvas pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub x: f32,
    pub y: f32,
    /// 0..1.
    pub pressure: f32,
    /// How upright the pen stands, 0 (flat) ..1 (upright).
    pub tilt: f32,
    /// Which way the pen leans on the canvas, radians clockwise from the canvas's up (0: toward
    /// the top, as a mouse counts; a quarter: toward the right), the angle the pen's direction
    /// turns a tip by.
    pub azimuth: f32,
    /// The pen's turn about its own axis, radians.
    pub twist: f32,
    /// Seconds.
    pub time: f64,
}

impl Sample {
    /// An upright pen at (`x`, `y`) with `pressure` at `time`.
    pub fn new(x: f32, y: f32, pressure: f32, time: f64) -> Sample {
        Sample { x, y, pressure, tilt: 1.0, azimuth: 0.0, twist: 0.0, time }
    }

    fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.pressure.is_finite() && self.time.is_finite()
    }

    /// Unknown numbers made safe: pressure, tilt within 0..1.
    fn tidied(mut self) -> Sample {
        self.pressure = self.pressure.clamp(0.0, 1.0);
        self.tilt = if self.tilt.is_finite() { self.tilt.clamp(0.0, 1.0) } else { 1.0 };
        if !self.azimuth.is_finite() {
            self.azimuth = 0.0;
        }
        if !self.twist.is_finite() {
            self.twist = 0.0;
        }
        self
    }
}

/// A point of the smoothed path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathPoint {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    pub tilt: f32,
    pub azimuth: f32,
    pub twist: f32,
    pub time: f64,
    /// The stroke's speed here, canvas pixels a second.
    pub speed: f32,
    /// A vector line's width set at a control point: a share of the size (1: as it is).
    pub scale: f32,
    /// A share of the dabs' density here (1: as set; a vector line's opacity set at a control
    /// point: its dabs build up).
    pub opacity: f32,
}

impl PathPoint {
    /// The point `t` (0..1) of the way to `o`.
    pub fn lerp(&self, o: &PathPoint, t: f32) -> PathPoint {
        let l = |a: f32, b: f32| a + (b - a) * t;
        // an angle goes the short way round (the lean from 179 to -179 degrees by way of 180, not
        // back through 0)
        let round = |a: f32, b: f32| a + short_way(b - a) * t;
        PathPoint {
            x: l(self.x, o.x),
            y: l(self.y, o.y),
            pressure: l(self.pressure, o.pressure),
            tilt: l(self.tilt, o.tilt),
            azimuth: round(self.azimuth, o.azimuth),
            twist: round(self.twist, o.twist),
            time: self.time + (o.time - self.time) * f64::from(t),
            speed: l(self.speed, o.speed),
            scale: l(self.scale, o.scale),
            opacity: l(self.opacity, o.opacity),
        }
    }

    pub fn distance(&self, o: &PathPoint) -> f32 {
        (o.x - self.x).hypot(o.y - self.y)
    }
}

/// The turn `by` (radians) as the shorter of the two ways round, within half a turn.
fn short_way(by: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    if by.abs() <= PI { by } else { (by + PI).rem_euclid(TAU) - PI }
}

/// One dab, ready to paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dab {
    pub x: f32,
    pub y: f32,
    /// Half its size, pixels.
    pub radius: f32,
    /// The thickness's share.
    pub thickness: f32,
    /// Radians.
    pub angle: f32,
    /// The tip picture (none: a circle).
    pub picture: Option<u16>,
    pub flip_x: bool,
    pub flip_y: bool,
    /// This dab's own opacity (brush density), 0..1.
    pub flow: f32,
    /// The stroke's most opacity here, 0..1.
    pub opacity: f32,
    /// The texture's density here, 0..1.
    pub texture_density: f32,
    /// The colour (the jitter applied).
    pub colour: Rgba,
    /// The sub colour (the jitter applied), for a tip picture's light parts.
    pub sub: Rgba,
    /// Colour mixing: how much of the brush's colour and opacity, 0..1, and the running colour's
    /// blur, pixels.
    pub paint_amount: f32,
    pub paint_density: f32,
    pub blur: f32,
    /// How far the brush moved since its last dab (the running colour's smear), pixels.
    pub dx: f32,
    pub dy: f32,
    /// Ribbon: the piece of the picture this dab lays, ending at its centre.
    pub ribbon: Option<Strip>,
    /// A dab of the second brush.
    pub dual: bool,
    /// A spray's particle: the whole spray it belongs to (the colour-mixing brushes pick their paint
    /// up once for it).
    pub spray: Option<SprayDisc>,
}

/// The spray a particle was scattered over: its middle and its radius without the size's chance,
/// pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SprayDisc {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

/// The size's inputs a linked spray particle doesn't follow (measured: pressure and chance).
const PARTICLE_SKIPS: u32 = crate::dynamics::PRESSURE | crate::dynamics::RANDOM;

/// The smallest step between a squashed spray's dabs, pixels (spaced by their narrow side, under the
/// gap's floor of [`AUTO_MIN_STEP`] too).
pub const MIN_STEP: f32 = 0.25;

/// The shortest pieces a ribbon is laid in, pixels (read), and the share of its size they grow to with a
/// broad one (a bend's outer side then strays by a thousandth of its width at the most).
const RIBBON_STEP: (f32, f32) = (4.0, 0.04);

/// A ribbon as far as it is laid.
#[derive(Clone, Copy, Debug)]
struct Trail {
    /// The picture being laid and its flips; none once the pictures have run out.
    picture: Option<(u16, bool, bool)>,
    /// How much of it is laid, 0..1.
    used: f32,
    /// Where it ends, the line's way there (radians) and how far along the stroke that is.
    x: f32,
    y: f32,
    way: f32,
    at: f32,
    /// The size and thickness there.
    size: f32,
    thickness: f32,
}

impl Trail {
    /// Between this end and `to`, `share` of the way.
    fn towards(&self, to: &Trail, share: f32) -> Trail {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        let turn = (to.way - self.way + PI).rem_euclid(TAU) - PI;
        Trail {
            x: mix(self.x, to.x),
            y: mix(self.y, to.y),
            way: self.way + turn * share,
            at: mix(self.at, to.at),
            size: mix(self.size, to.size),
            thickness: mix(self.thickness, to.thickness),
            ..*self
        }
    }
}

/// Continuous spraying while no samples come: dabs a second (measured: about one every 200 ms;
/// while the pen sends samples standing still, each lays one).
pub const CONTINUOUS_RATE: f64 = 5.0;
/// Starting and ending by speed: the lengths shrink on slow strokes, to nothing at this speed
/// (canvas pixels a second) and growing by the second number's share for every pixel a second
/// above it (measured: a 200 px start and end on strokes at 200, 600 and 1500 px/s came out
/// about 0, 17 and 56 px long).
pub const IN_OUT_SPEED: (f32, f32) = (208.0, 1.0 / 4615.0);
/// The running colour's automatic blur: this share of the brush size. (A placeholder.)
pub const AUTO_BLUR_SHARE: f32 = 0.1;

/// Smoothed points up to this far apart (canvas pixels) are joined straight and laid at once: a curve
/// between them would leave their chord by less than a dab shows.
pub const STRAIGHT_UP_TO: f32 = 2.0;
/// How far the curve's pieces may lie off the curve itself, canvas pixels.
pub const CURVE_TOLERANCE: f32 = 0.04;
/// The line bends round a point where it turns by up to the first angle, comes to a corner there from
/// the second on, and goes from one to the other between them (degrees). (GUESS)
pub const CORNER_TURN: (f32, f32) = (75.0, 120.0);
/// How long the pen's speed is averaged over for "adjust by speed", seconds: the window would else
/// jump from sample to sample with the jitter of their times, and the smoothed line with it. (GUESS;
/// a steady speed's window is as measured.)
pub const PACE_TIME: f32 = 0.05;

/// How many samples stabilization at `level` (0..100) averages, at the pen's `speed` (canvas
/// pixels a second): the level itself (measured), at least one. "Adjust by speed" in the "more when
/// slow" mode raises a low level when drawing slowly (measured at 200 and 400 px/s: about 18 and 7;
/// nothing from 30 up or past 520 px/s); "less when fast" takes about three quarters of the level,
/// a little less the faster the pen goes (measured at levels 6, 20 and 50 from 100 to 1600 px/s:
/// the level times 0.75 less the speed over 16000).
pub fn stabilization_window(level: u8, by_speed: bool, mode: StabilizationMode, speed: f32) -> f32 {
    let level = f32::from(level.min(100));
    let speed = if speed.is_finite() { speed.max(0.0) } else { 0.0 };
    let k = if !by_speed {
        level
    } else {
        match mode {
            StabilizationMode::MoreWhenSlow => level.max(SLOW_STABILIZATION * (1.0 - speed / SLOW_SPEED)),
            StabilizationMode::LessWhenFast => level * (FAST_SHARE - speed / FAST_SPEED).max(0.25),
        }
    };
    k.max(1.0)
}

/// "Less when fast": the share of the level a slow pen is smoothed at, and the speed (canvas pixels
/// a second) that takes a whole level off. (Fitted to the measured windows.)
pub const FAST_SHARE: f32 = 0.75;
pub const FAST_SPEED: f32 = 16000.0;

/// "More when slow": the level a still pen is smoothed at, and the speed (canvas pixels a second)
/// from which it adds nothing. (Fitted to two measured speeds.)
pub const SLOW_STABILIZATION: f32 = 30.0;
pub const SLOW_SPEED: f32 = 520.0;

/// Every dab of `settings` along a whole `path` (its length known), in the colours `main` and `sub`
/// (jitter already applied), at `zoom`, its random values seeded by `seed`: a stroke laid again
/// from what a vector layer keeps.
pub fn lay_path(settings: &BrushSettings, path: &[PathPoint], main: Rgba, sub: Rgba, zoom: f32, seed: u64) -> Vec<Dab> {
    let total = path_length(path);
    let zoom = if zoom.is_finite() && zoom > 0.0 { zoom } else { 1.0 };
    let mut walker = Walker::new(false, seed);
    let mut dual = settings.dual.on.then(|| Walker::new(true, seed.wrapping_add(0xD0A1)));
    let mut out = Vec::new();
    for p in path {
        out.extend(walker.feed(settings, p, Some(total), main, sub, zoom));
        if let Some(w) = dual.as_mut() {
            out.extend(w.feed(settings, p, Some(total), main, sub, zoom));
        }
    }
    for w in [Some(&mut walker), dual.as_mut()].into_iter().flatten() {
        out.extend(w.release(settings, Some(total), main, sub, zoom));
    }
    out
}

/// What the end of a stroke adds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Finished {
    /// Dabs to lay on top of what is there.
    pub more: Vec<Dab>,
    /// When the stroke must be worked out again: all its dabs, to be laid afresh from the picture
    /// before it (then `more` is empty).
    pub redo: Option<Vec<Dab>>,
    /// The stroke's whole path as laid (what a vector layer keeps).
    pub path: Vec<PathPoint>,
}

/// The line through a stroke's smoothed points, worked out as they come: a cubic between each two,
/// its direction at a point taken from the points either side, weighed by the square roots of their
/// distances (a centripetal Catmull-Rom curve: it neither loops nor swings out where a long piece
/// meets a short one). At the stroke's two ends the piece is as a parabola would run.
#[derive(Clone, Debug, Default)]
struct Curve {
    /// The point before the last one laid.
    before: Option<PathPoint>,
    /// The last point laid.
    from: Option<PathPoint>,
    /// The point after it, waiting for the one that follows.
    held: Option<PathPoint>,
    /// Points joined straight, whatever their distance.
    straight: bool,
}

impl Curve {
    /// The newest point taken.
    fn last(&self) -> Option<&PathPoint> {
        self.held.as_ref().or(self.from.as_ref())
    }

    /// Takes the next point; the line's points now settled are added to `out`.
    fn push(&mut self, p: PathPoint, out: &mut Vec<PathPoint>) {
        self.settle(Some(&p), out);
        match self.from {
            Some(from) if !self.straight && from.distance(&p) > STRAIGHT_UP_TO => self.held = Some(p),
            _ => {
                out.push(p);
                self.before = self.from.replace(p);
            }
        }
    }

    /// Lays the piece still waiting, `next` the point after it (none: the line ends there).
    fn settle(&mut self, next: Option<&PathPoint>, out: &mut Vec<PathPoint>) {
        let Some(to) = self.held.take() else { return };
        if let (Some(from), false) = (self.from, self.straight) {
            curve_between(self.before.as_ref(), &from, &to, next, out);
        }
        out.push(to);
        self.before = self.from.replace(to);
    }
}

/// The curve's direction at `b`, between `a` and `c`, for the piece on its side `toward` (that piece's
/// own chord, which it follows where the line comes to a corner), as long as that chord calls for.
fn direction_at(a: &PathPoint, b: &PathPoint, c: &PathPoint, toward: (f32, f32)) -> (f32, f32) {
    let (ux, uy, vx, vy) = (b.x - a.x, b.y - a.y, c.x - b.x, c.y - b.y);
    let (lu, lv) = (ux.hypot(uy), vx.hypot(vy));
    if !(lu > 0.0 && lv > 0.0) {
        return toward;
    }
    let (tu, tv) = (lu.sqrt(), lv.sqrt());
    let long = toward.0.hypot(toward.1).sqrt();
    let way = |u: f32, v: f32| (u / tu - (u + v) / (tu + tv) + v / tv) * long;
    let turn = ((ux * vx + uy * vy) / (lu * lv)).clamp(-1.0, 1.0).acos().to_degrees();
    let k = ((turn - CORNER_TURN.0) / (CORNER_TURN.1 - CORNER_TURN.0)).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let mix = |w: f32, t: f32| w + (t - w) * k;
    (mix(way(ux, vx), toward.0), mix(way(uy, vy), toward.1))
}

/// Adds the curve's points between `b` and `c` (neither of them) to `out`, `a` and `d` the points
/// before and after, if any: as few as keep within [`CURVE_TOLERANCE`], none where it runs straight.
fn curve_between(a: Option<&PathPoint>, b: &PathPoint, c: &PathPoint, d: Option<&PathPoint>, out: &mut Vec<PathPoint>) {
    let chord = (c.x - b.x, c.y - b.y);
    let long = chord.0.hypot(chord.1);
    // at an end: the way that makes the piece a parabola
    let mirrored = |m: (f32, f32)| (2.0 * chord.0 - m.0, 2.0 * chord.1 - m.1);
    let (at_b, at_c) = match (a.map(|a| direction_at(a, b, c, chord)), d.map(|d| direction_at(b, c, d, chord))) {
        (Some(m), Some(n)) => (m, n),
        (Some(m), None) => (m, mirrored(m)),
        (None, Some(n)) => (mirrored(n), n),
        (None, None) => return,
    };
    // how far the curve leaves the chord at most, from its two handles
    let off = |m: (f32, f32)| (m.0 * chord.1 - m.1 * chord.0).abs() / (3.0 * long);
    let pieces = (0.75 * off(at_b).max(off(at_c)) / CURVE_TOLERANCE).sqrt().ceil();
    if !(pieces.is_finite() && pieces > 1.0) {
        return;
    }
    let n = pieces.min(64.0) as usize;
    for k in 1..n {
        let t = k as f32 / n as f32;
        let (t2, t3) = (t * t, t * t * t);
        let (h1, h2, h3) = (t3 - 2.0 * t2 + t, 3.0 * t2 - 2.0 * t3, t3 - t2);
        let x = b.x + h1 * at_b.0 + h2 * chord.0 + h3 * at_c.0;
        let y = b.y + h1 * at_b.1 + h2 * chord.1 + h3 * at_c.1;
        out.push(PathPoint { x, y, ..b.lerp(c, t) });
    }
}

/// A stroke being laid.
#[derive(Clone, Debug)]
pub struct StrokeEngine {
    s: BrushSettings,
    /// The colours after the stroke's own jitter.
    main: Rgba,
    sub: Rgba,
    /// Screen pixels a canvas pixel.
    zoom: f32,
    seed: u64,
    last_raw: Option<Sample>,
    /// The pen's samples so far (with their speeds) and each one's stabilization half-window.
    raw: Vec<(PathPoint, f32)>,
    /// Samples where the pen turned sharply (windows don't reach across them).
    corners: Vec<usize>,
    /// How many samples have been smoothed into the path.
    smoothed: usize,
    /// The sample the pen's heading is taken from (sharp angles).
    heading_from: usize,
    /// The raw direction last moved (sharp angles).
    raw_heading: Option<(f32, f32)>,
    speed: f32,
    /// The speed "adjust by speed" goes by: averaged over [`PACE_TIME`].
    pace: Option<f32>,
    /// The smoothed points.
    points: Vec<PathPoint>,
    curve: Curve,
    /// The line laid through them.
    path: Vec<PathPoint>,
    main_walker: Walker,
    dual_walker: Option<Walker>,
    /// The time continuous spraying last laid a dab.
    sprayed: f64,
    /// The path of the curved or cornered ruler the stroke keeps to.
    ruler: Option<Vec<Vec2>>,
    /// A mouse's stroke: not stabilized.
    mouse: bool,
    /// A stroke on a tablet, stabilized as there.
    steady: Option<Steady>,
}

/// What a line shown on to the held pen keeps to ([`StrokeEngine::tail`]): the widest it is, canvas
/// pixels; the most its level times its width comes to, with a hard tip and a soft one; the widest fixed
/// gap, percent.
const SHOWN_SIZE: f32 = 50.0;
const SHOWN_HARD: f32 = 250.0;
const SHOWN_SOFT: f32 = 150.0;
const SHOWN_GAP: f32 = 20.0;

impl StrokeEngine {
    /// A stroke of `settings` in the colours `main` and `sub`, at `zoom` screen pixels a canvas
    /// pixel, its random values seeded by `seed`.
    pub fn new(settings: &BrushSettings, main: Rgba, sub: Rgba, zoom: f32, seed: u64) -> StrokeEngine {
        let mut rng = Random::new(seed ^ 0x5EED_0FC0_10F5);
        let (main, sub) = stroke_jitter(&settings.jitter, main.clamped(), sub.clamped(), &mut rng);
        let zoom = if zoom.is_finite() && zoom > 0.0 { zoom } else { 1.0 };
        StrokeEngine {
            s: settings.clone(),
            main,
            sub,
            zoom,
            seed,
            last_raw: None,
            raw: Vec::new(),
            corners: Vec::new(),
            smoothed: 0,
            heading_from: 0,
            raw_heading: None,
            speed: 0.0,
            pace: None,
            points: Vec::new(),
            curve: Curve::default(),
            path: Vec::new(),
            main_walker: Walker::new(false, seed),
            dual_walker: settings.dual.on.then(|| Walker::new(true, seed.wrapping_add(0xD0A1))),
            sprayed: 0.0,
            ruler: None,
            mouse: false,
            steady: None,
        }
    }

    /// The same stroke drawn with a mouse: no stabilization (measured: the mouse's strokes are
    /// laid as it moved at every level, with no taper at the end).
    pub fn unstabilized(mut self) -> StrokeEngine {
        self.mouse = true;
        self.steady = None;
        self
    }

    /// The same stroke drawn on a tablet, with a pen or a finger: stabilized as there.
    pub fn on_tablet(mut self, pen: bool) -> StrokeEngine {
        self.steady = Some(Steady::new(&self.s.correction, pen, self.zoom));
        self
    }

    /// From now on the samples are joined straight, as they are: a stroke held to a ruler or the grid.
    pub fn straight(&mut self) {
        self.curve.straight = true;
    }

    /// From now on the stroke keeps to `ruler` (in canvas pixels): its samples, taken onto it by the
    /// caller, are joined along its curve (straight along a ruler with corners or none), and what
    /// the stabilization or the correction draws off it goes back on.
    pub fn along(&mut self, ruler: &Ruler) {
        self.curve.straight = !ruler.curves();
        self.ruler = Some(ruler.path()).filter(|p| p.len() > 2);
    }

    /// `p` on the ruler the stroke keeps to, if any.
    fn on_ruler(&self, p: PathPoint) -> PathPoint {
        match self.ruler.as_ref().and_then(|path| nearest_on(path, Vec2::new(p.x, p.y))) {
            Some((q, _)) => PathPoint { x: q.x, y: q.y, ..p },
            None => p,
        }
    }

    pub fn settings(&self) -> &BrushSettings {
        &self.s
    }

    /// The line laid so far.
    pub fn path(&self) -> &[PathPoint] {
        &self.path
    }

    /// Takes the next sample and returns the dabs it lays (the first lays one at once).
    pub fn add(&mut self, sample: Sample) -> Vec<Dab> {
        if !sample.is_finite() {
            return Vec::new();
        }
        let s = sample.tidied();
        // continuous spraying: a sample that doesn't move lays a dab where the pen stands
        // (measured: 20 samples a dab each, however fast they come)
        let still = self.s.stroke.continuous && self.last_raw.is_some_and(|l| l.x == s.x && l.y == s.y);
        let speed = self.measure_speed(&s);
        let turned = self.stabilize(&s, speed, self.pace.unwrap_or(0.0));
        self.last_raw = Some(s);
        let before = self.path.len();
        let mut out = if self.steady.is_some() { self.steady_on(turned) } else { self.smooth(false) };
        if self.s.stroke.continuous {
            if still {
                out.extend(self.spray_still());
            } else if self.path.len() > before && !out.iter().any(|d| !d.dual) {
                // moving too, a dab at each sample the gap laid none for (fitted: the splatter wash's
                // band as continuous as measured at 300 px, its ink growing with the brush's size as
                // measured from 40 to 300 px, where the gap alone spaced its clouds apart)
                if let Some(at) = self.path.last().copied() {
                    out.extend(self.main_walker.dabs_at(&self.s, &at, None, self.main, self.sub, self.zoom));
                }
            }
            self.sprayed = s.time;
        }
        out
    }

    /// One continuous spraying dab (and the second brush's) where the pen stands.
    fn spray_still(&mut self) -> Vec<Dab> {
        // the pen has stopped: the line reaches it
        let mut out = self.settle();
        let Some(at) = self.path.last().copied() else { return out };
        let still = PathPoint { speed: 0.0, ..at };
        out.extend(self.main_walker.dabs_at(&self.s, &still, None, self.main, self.sub, self.zoom));
        if let Some(w) = self.dual_walker.as_mut() {
            out.extend(w.dabs_at(&self.s, &still, None, self.main, self.sub, self.zoom));
        }
        out
    }

    /// Whether a line stabilized as it comes ([`crate::steady`]) is shown on to the held pen: only a thin
    /// one that is stabilized little, its tip round and its dabs close (read). Any other ends where it
    /// got to and runs on to the pen as that lifts: the piece between the two, far from it at a high level,
    /// would turn, curl and jump with every sample.
    fn shows_to_pen(&self) -> bool {
        let (s, size) = (&self.s, self.main_walker.base_size(&self.s, self.zoom));
        let level = f32::from(s.correction.stabilization.min(100));
        let most = if s.tip.hardness >= 90.0 { SHOWN_HARD } else { SHOWN_SOFT };
        let apart = s.stroke.gap == Gap::Fixed && s.stroke.interval > SHOWN_GAP;
        size <= SHOWN_SIZE && level * size <= most && !apart && !s.dual.on
    }

    /// The stroke's end as it would be laid were the pen lifted now: the line's piece still waiting
    /// for the next sample, and the points waiting for their stabilization windows, tapering to the
    /// pen. Shown while the pen is held and laid afresh each time (nothing here is kept);
    /// [`StrokeEngine::finish`] lays the same.
    pub fn tail(&self) -> Vec<Dab> {
        let waiting: Vec<PathPoint> = match &self.steady {
            Some(steady) if self.shows_to_pen() => steady.trail(),
            Some(_) => Vec::new(),
            None => (self.smoothed..self.raw.len()).filter_map(|i| self.smoothed_point(i, true)).collect(),
        };
        let first = self.main_walker.first.is_some() || self.dual_walker.as_ref().is_some_and(|w| w.first.is_some());
        if waiting.is_empty() && self.curve.held.is_none() && !first {
            return Vec::new();
        }
        let (mut curve, mut line) = (self.curve.clone(), Vec::new());
        for p in waiting {
            let p = self.on_ruler(p);
            if moved(&curve, &p) {
                curve.push(p, &mut line);
            }
        }
        curve.settle(None, &mut line);
        let (mut main, mut dual) = (self.main_walker.clone(), self.dual_walker.clone());
        let mut out = Vec::new();
        for p in &line {
            out.extend(main.feed(&self.s, p, None, self.main, self.sub, self.zoom));
            if let Some(w) = dual.as_mut() {
                out.extend(w.feed(&self.s, p, None, self.main, self.sub, self.zoom));
            }
        }
        for w in [Some(&mut main), dual.as_mut()].into_iter().flatten() {
            out.extend(w.release(&self.s, None, self.main, self.sub, self.zoom));
        }
        out
    }

    /// Time passes with the pen held: continuous spraying lays more dabs where it is.
    pub fn tick(&mut self, time: f64) -> Vec<Dab> {
        if !(self.s.stroke.continuous && time.is_finite()) {
            return Vec::new();
        }
        let Some(at) = self.path.last().copied() else { return Vec::new() };
        if self.sprayed <= 0.0 {
            self.sprayed = at.time;
        }
        let n = ((time - self.sprayed) * CONTINUOUS_RATE).floor();
        if n < 1.0 {
            return Vec::new();
        }
        self.sprayed += n / CONTINUOUS_RATE;
        let mut out = Vec::new();
        for _ in 0..(n as usize).min(30) {
            out.extend(self.spray_still());
        }
        out
    }

    /// The stroke ends (see [`Finished`]).
    pub fn finish(&mut self) -> Finished {
        // the stabilized stroke catches up with the pen: the last samples' windows narrow to it
        let mut more = match self.steady.as_mut().map(Steady::lift) {
            Some(last) => self.through(last),
            None => self.smooth(true),
        };
        more.extend(self.settle());
        // the taper carries the line on
        let tail = taper_tail(&self.points, self.s.correction.taper, self.s.size_px());
        let redo = self.s.correction.post || self.ending_needs_length();
        if !redo {
            for p in tail {
                more.extend(self.extend(p));
            }
            for w in [Some(&mut self.main_walker), self.dual_walker.as_mut()].into_iter().flatten() {
                more.extend(w.release(&self.s, None, self.main, self.sub, self.zoom));
            }
            return Finished { more, redo: None, path: self.path.clone() };
        }
        let mut path = self.path.clone();
        path.extend(tail);
        if self.s.correction.post {
            path = post_correct(&path, &self.s.correction, self.zoom);
            for p in &mut path {
                *p = self.on_ruler(*p);
            }
        }
        Finished { more: Vec::new(), redo: Some(self.lay_whole(&path)), path }
    }

    /// The stroke's colours (its own colour jitter applied): main and sub.
    pub fn colours(&self) -> (Rgba, Rgba) {
        (self.main, self.sub)
    }

    /// Screen pixels a canvas pixel, as the stroke was begun.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// The seed the stroke's random values come from.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Whether the end needs the stroke's whole length (an ending, or a starting by percentage,
    /// with something to drive).
    fn ending_needs_length(&self) -> bool {
        let se = &self.s.start_end;
        se.any_target()
            && match se.kind {
                InOutKind::Length => se.end,
                InOutKind::Percent => se.end || se.start,
                InOutKind::Fade => false,
            }
    }

    /// Every dab along `path` from the start, its length known.
    fn lay_whole(&self, path: &[PathPoint]) -> Vec<Dab> {
        lay_path(&self.s, path, self.main, self.sub, self.zoom, self.seed)
    }

    fn extend(&mut self, p: PathPoint) -> Vec<Dab> {
        self.path.push(p);
        let mut out = self.main_walker.feed(&self.s, &p, None, self.main, self.sub, self.zoom);
        if let Some(w) = self.dual_walker.as_mut() {
            out.extend(w.feed(&self.s, &p, None, self.main, self.sub, self.zoom));
        }
        out
    }

    /// Lays the line's piece still waiting for the next sample, as the line's end.
    fn settle(&mut self) -> Vec<Dab> {
        let mut line = Vec::new();
        self.curve.settle(None, &mut line);
        line.into_iter().flat_map(|p| self.extend(p)).collect()
    }

    /// The pen's speed from the last sample, smoothed (more when correcting the velocity input).
    fn measure_speed(&mut self, s: &Sample) -> f32 {
        let Some(prev) = self.last_raw else { return 0.0 };
        let dt = (s.time - prev.time) as f32;
        if dt <= 0.0 {
            return self.speed;
        }
        let raw = (s.x - prev.x).hypot(s.y - prev.y) / dt;
        // measured: corrected, the input settles within two or three samples (about 10 ms)
        let tau = if self.s.stroke.adjust_velocity { 0.01 } else { 0.004 };
        let k = 1.0 - (-dt / tau).exp();
        let raw = raw.min(FULL_VELOCITY * 4.0);
        self.speed += (raw - self.speed) * k;
        self.pace = Some(self.pace.map_or(raw, |p| p + (raw - p) * (1.0 - (-dt / PACE_TIME).exp())));
        self.speed
    }

    /// Takes a sample into the stabilization: its window (by the pen's `pace`) and whether the pen
    /// turned sharply at the one before it (given back too).
    fn stabilize(&mut self, s: &Sample, speed: f32, pace: f32) -> bool {
        let raw = PathPoint {
            x: s.x,
            y: s.y,
            pressure: s.pressure,
            tilt: s.tilt,
            azimuth: s.azimuth,
            twist: s.twist,
            time: s.time,
            speed,
            scale: 1.0,
            opacity: 1.0,
        };
        let c = &self.s.correction;
        let window = if self.mouse { 1.0 } else { stabilization_window(c.stabilization, c.by_speed, c.mode, pace) };
        let (sharp, half) = (c.sharp_corners, (window - 1.0) / 2.0);
        let turned = sharp && self.turned_sharply(s);
        if turned {
            self.corners.push(self.raw.len().saturating_sub(1));
        }
        self.raw.push((raw, half));
        turned
    }

    /// The newest sample taken into a tablet's stabilization (`turned`: the pen turned sharply at
    /// the one before it); returns the dabs of the line's piece it settles.
    fn steady_on(&mut self, turned: bool) -> Vec<Dab> {
        let (Some(steady), Some((sample, _))) = (self.steady.as_mut(), self.raw.last()) else { return Vec::new() };
        let mut points = if turned { steady.turn() } else { Vec::new() };
        points.push(steady.push(*sample));
        self.through(points)
    }

    /// Lays the line through the points whose windows are whole (`end`: all of them, the windows
    /// narrowing to the last sample and the pressure fading to it), but for its piece still
    /// waiting; returns their dabs.
    fn smooth(&mut self, end: bool) -> Vec<Dab> {
        let mut points = Vec::new();
        while let Some(p) = self.smoothed_point(self.smoothed, end) {
            self.smoothed += 1;
            points.push(p);
        }
        self.through(points)
    }

    /// Lays the line on through `points`, but for its piece still waiting; returns their dabs.
    fn through(&mut self, points: Vec<PathPoint>) -> Vec<Dab> {
        let mut out = Vec::new();
        let mut line = Vec::new();
        for p in points {
            let p = self.on_ruler(p);
            if !moved(&self.curve, &p) {
                continue;
            }
            self.points.push(p);
            self.curve.push(p, &mut line);
            for p in line.drain(..) {
                out.extend(self.extend(p));
            }
        }
        out
    }

    /// Sample `i` smoothed; none while its window isn't whole yet (`end`: it narrows to the last
    /// sample instead, the pressure fading).
    fn smoothed_point(&self, i: usize, end: bool) -> Option<PathPoint> {
        let n = self.raw.len();
        let &(centre, half) = self.raw.get(i)?;
        // the window narrows at the start, at sharp corners and (at the end) at the last sample
        let mut h = half.min(i as f32);
        for &c in &self.corners {
            h = h.min((i as f32 - c as f32).abs());
        }
        let mut kept = 1.0;
        if i + h.ceil() as usize >= n {
            if !end {
                return None;
            }
            let left = (n - 1 - i) as f32;
            h = h.min(left);
            if half > 0.0 && left < half {
                kept = (left / half).sqrt();
            }
        }
        let p = self.average(i, h, centre);
        Some(PathPoint { pressure: p.pressure * kept, ..p })
    }

    /// The raw samples round `i` averaged over the half-window `h` (the outermost ones weighed by
    /// what of them the window covers); the rest of the point is the sample's own.
    fn average(&self, i: usize, h: f32, centre: PathPoint) -> PathPoint {
        if h <= 0.0 {
            return centre;
        }
        let reach = h.ceil() as usize;
        let (mut x, mut y, mut pressure, mut w) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for j in i.saturating_sub(reach)..=i + reach {
            let weight = (h + 1.0 - (j as f32 - i as f32).abs()).clamp(0.0, 1.0);
            if let Some((p, _)) = self.raw.get(j).filter(|_| weight > 0.0) {
                x += p.x * weight;
                y += p.y * weight;
                pressure += p.pressure * weight;
                w += weight;
            }
        }
        if w > 0.0 { PathPoint { x: x / w, y: y / w, pressure: pressure / w, ..centre } } else { centre }
    }

    /// Whether the raw pen just turned by more than a right angle (its heading taken over steps of
    /// at least 2 px).
    fn turned_sharply(&mut self, s: &Sample) -> bool {
        let Some((from, _)) = self.raw.get(self.heading_from) else { return false };
        let (dx, dy) = (s.x - from.x, s.y - from.y);
        let len = dx.hypot(dy);
        if len < 2.0 {
            return false;
        }
        self.heading_from = self.raw.len();
        let heading = (dx / len, dy / len);
        let turned = self.raw_heading.is_some_and(|(hx, hy)| hx * heading.0 + hy * heading.1 < 0.0);
        self.raw_heading = Some(heading);
        turned
    }
}

/// Whether `p` lies off the newest point `curve` took.
fn moved(curve: &Curve, p: &PathPoint) -> bool {
    curve.last().is_none_or(|last| last.distance(p) > 1e-4)
}

/// Lays one brush's dabs (the main one's or the second one's) along the path.
#[derive(Clone, Debug)]
struct Walker {
    dual: bool,
    last: Option<PathPoint>,
    /// Distance along the path since the last dab.
    since: f32,
    /// Distance along the path.
    distance: f32,
    /// When the path's first point was taken (starting and ending by speed go by the stroke's
    /// pace so far).
    started: Option<f64>,
    /// Dabs laid (for the picture order).
    count: usize,
    order: Vec<usize>,
    rng: Random,
    /// The chances of the way toward the sub colour, a row of their own, so that a brush without them
    /// (and a line drawn before there were any) keeps every other chance it draws.
    sub_rng: Random,
    previous: Option<(f32, f32)>,
    /// The stroke's first dab, waiting for the line to run (see [`Walker::follows_line`]).
    first: Option<PathPoint>,
    /// The way the line sets out, while that first dab is laid.
    way: Option<f32>,
    /// The next dab's chances, drawn early when its gap needs them before any dab is laid.
    pending: Option<[f32; 13]>,
    /// The chances of the dab laid last: the gap after a dab follows its own size, chance included
    /// (measured: the stars' gaps 1.57 times the star before, not the star after).
    laid: Option<[f32; 13]>,
    /// The ribbon behind the pen; none before its first point.
    trail: Option<Trail>,
}

impl Walker {
    fn new(dual: bool, seed: u64) -> Walker {
        Walker {
            dual,
            last: None,
            since: 0.0,
            distance: 0.0,
            started: None,
            count: 0,
            order: Vec::new(),
            rng: Random::new(seed),
            sub_rng: Random::new(seed ^ 0x5B_C010_4B5E_ED00),
            previous: None,
            first: None,
            way: None,
            pending: None,
            laid: None,
            trail: None,
        }
    }

    /// The stroke's pace at `distance` along it at `time`: the distance over the time since its
    /// start (measured: a start's length by speed held steady from the stroke's first pixels);
    /// `speed` before any time has passed.
    fn pace(&self, distance: f32, time: f64, speed: f32) -> f32 {
        match self.started {
            Some(t0) if time - t0 > 1e-3 => distance / (time - t0) as f32,
            _ => speed,
        }
    }

    fn tip<'a>(&self, s: &'a BrushSettings) -> &'a BrushTip {
        if self.dual { &s.dual.tip } else { &s.tip }
    }

    fn stroke<'a>(&self, s: &'a BrushSettings) -> &'a StrokeSettings {
        if self.dual { &s.dual.stroke } else { &s.stroke }
    }

    fn spray<'a>(&self, s: &'a BrushSettings) -> &'a Spray {
        if self.dual { &s.dual.spray } else { &s.spray }
    }

    /// A starting-and-ending target's number for this brush.
    fn target(&self, id: u32) -> u32 {
        if self.dual { id + target::DUAL } else { id }
    }

    /// The size (diameter) here before random and starting and ending, pixels.
    fn base_size(&self, s: &BrushSettings, zoom: f32) -> f32 {
        let main = if s.size_on_screen { s.size_px() / zoom } else { s.size_px() };
        if !self.dual {
            return main;
        }
        let d = &s.dual;
        // linked: its pixels at the main's set size, following the main's size on the screen
        let size = if d.size_linked { d.size.pixels() * main / s.size_px().max(1e-3) } else { d.size.pixels() };
        size.clamp(crate::subtool::MIN_SIZE, crate::subtool::MAX_SIZE)
    }

    fn size_effector<'a>(&self, s: &'a BrushSettings) -> &'a Effector {
        if self.dual { &s.dual.size_effector } else { &s.size_effector }
    }

    /// The size's factor at `input`, its chance spreading the dabs evenly by their area from the
    /// minimum's to the whole's (measured: the stars' sizes at a minimum of 44 %, and the plain
    /// pen's from nothing, evenly spread by their area, not their width); a spray's spread evenly
    /// by its width (measured: the stipple's particles thicker towards the line's middle, a third
    /// of their band's width there as dense as at the band's edges, as sprays of every width from
    /// nothing to the whole lay them).
    fn size_factor(&self, s: &BrushSettings, input: &Input) -> f32 {
        let e = self.size_effector(s);
        let m = if e.random_min.is_finite() { e.random_min.clamp(0.0, 1.0) } else { 0.0 };
        let u = if input.random.is_finite() { input.random.clamp(0.0, 1.0) } else { 1.0 };
        let r = if self.spray(s).on || m >= 1.0 { u } else { ((m * m + (1.0 - m * m) * u).sqrt() - m) / (1.0 - m) };
        e.factor(&Input { random: r, ..*input })
    }

    /// The gap's share of the dab's size (the automatic gaps wider on a soft round tip).
    fn gap_share(&self, s: &BrushSettings, input: &Input, inout: f32) -> f32 {
        let st = self.stroke(s);
        let tip = self.tip(s);
        let share = match st.gap.automatic_share() {
            Some(v) if tip.is_circle() => v * soft_gap_factor(tip.hardness),
            Some(v) => v,
            None => st.interval / 100.0 * st.interval_effector.factor(input) * inout,
        };
        if share.is_finite() { share.max(0.001) } else { 0.1 }
    }

    /// The gap `share` of its size a tip squashed to `thickness` (0..1) lays its dabs at: as a round
    /// one (measured: the pencil 0.78 thick, its second brush 0.59 and the mechanical pencil lay a
    /// round tip's gaps' ink), but at the automatic gaps no wider than half its narrow side, so that a
    /// flat pen's stroke across it holds together (GUESS: how thin a tip closes its gaps isn't measured).
    fn squashed_gap(&self, s: &BrushSettings, share: f32, thickness: f32) -> f32 {
        let automatic = self.stroke(s).gap.automatic_share().is_some();
        if automatic && thickness < 1.0 { share.min(thickness.max(0.01) / 2.0) } else { share }
    }

    /// Whether a dab is turned with the line: a stroke's first dab then waits until the line runs
    /// (at the pen's first point it has no way yet, and would lie across the stroke it starts).
    fn follows_line(&self, s: &BrushSettings) -> bool {
        let (tip, spray) = (self.tip(s), self.spray(s));
        let whole = !spray.on || spray.direction.sources & direction::WHOLE_SPRAY != 0;
        (whole && tip.direction.sources & direction::LINE != 0)
            || (spray.on && spray.direction.sources & direction::LINE != 0)
            || self.lays_ribbon(s)
    }

    /// Whether its picture is laid end to end along the line, bent with it: not a round tip's and not
    /// a spray's.
    fn lays_ribbon(&self, s: &BrushSettings) -> bool {
        self.stroke(s).ribbon && !self.spray(s).on && !self.tip(s).pictures.is_empty()
    }

    /// The first dab, if it still waits for the line to run: the pen lifted where it came down, so
    /// it lies as it is set.
    fn release(&mut self, s: &BrushSettings, total: Option<f32>, main: Rgba, sub: Rgba, zoom: f32) -> Vec<Dab> {
        match self.first.take() {
            Some(p) => self.dabs_at(s, &p, total, main, sub, zoom),
            None => Vec::new(),
        }
    }

    /// The tip's thickness as a dab `size` across lays it, a share: never thinner than two pixels
    /// (a dab that small is round).
    fn squash(thickness: f32, size: f32) -> f32 {
        let r = size / 2.0;
        if thickness < 1.0 && r * thickness < 1.0 { if r >= 1.0 { 1.0 / r } else { 1.0 } } else { thickness }
    }

    /// The next dab's chances (drawn now if they aren't yet), the same number of draws each dab.
    fn chances(&mut self) -> [f32; 13] {
        if let Some(r) = self.pending {
            return r;
        }
        let r: [f32; 13] = std::array::from_fn(|k| if k < 12 { self.rng.unit() } else { self.sub_rng.unit() });
        self.pending = Some(r);
        r
    }

    /// A spray's particle size before chance: its pixels at the brush's set size (`at`: that size
    /// as the dab lays it, on the screen, through starting and ending and the size's speed and
    /// tilt), following neither the size's pressure nor its random (measured: the stipple's
    /// particles alike while its spray's size varies from nothing to the whole; its lone marks 18
    /// and 23 px long at a quarter and half pressure, the leaves' band at half pressure as tall as
    /// at full less 7-30 px; the bleeding ink's band 0.87 as wide at 1000 px a second, its size's
    /// speed), or its own size when not linked.
    fn particle_size(spray: &Spray, at: f32, set: f32) -> f32 {
        if spray.size_linked { spray.size.pixels() * at / set.max(1e-3) } else { spray.size.pixels() }
    }

    /// Takes the next path point; returns the dabs laid on the way to it.
    fn feed(
        &mut self,
        s: &BrushSettings,
        p: &PathPoint,
        total: Option<f32>,
        main: Rgba,
        sub: Rgba,
        zoom: f32,
    ) -> Vec<Dab> {
        let Some(from) = self.last else {
            self.last = Some(*p);
            self.since = 0.0;
            self.started = Some(p.time);
            if self.follows_line(s) {
                self.first = Some(*p);
                return Vec::new();
            }
            return self.dabs_at(s, p, total, main, sub, zoom);
        };
        self.last = Some(*p);
        let length = from.distance(p);
        if !(length.is_finite() && length > 0.0) {
            return Vec::new();
        }
        let mut out = Vec::new();
        if let Some(first) = self.first.take() {
            // the line runs now: from here, not from a dab before
            let way = (p.y - first.y).atan2(p.x - first.x);
            self.way = Some(way);
            out = self.dabs_at(s, &first, total, main, sub, zoom);
            self.way = None;
        }
        let mut at = 0.0;
        let start = self.distance;
        // bounded: each step moves on at least a quarter pixel
        for _ in 0..200_000 {
            let here = from.lerp(p, at / length);
            // the gap follows the size of the dab laid before it, chance included (measured); the
            // interval's own chance stays out of it (measured: the spatter's random interval lays
            // its drops as its 30 % of a particle alone does)
            let r = match self.laid {
                Some(r) => r,
                None => self.chances(),
            };
            let input = |k: usize| Input {
                pressure: here.pressure,
                tilt: here.tilt,
                velocity: velocity(here.speed),
                random: r.get(k).copied().unwrap_or(1.0),
            };
            let pace = self.pace(start + at, here.time, here.speed);
            let size_inout = inout_factor(s, self.target(target::SIZE), start + at, total, pace);
            let spray = self.spray(s);
            // a squashed spray particle's share of its round size, taken after the gap's floor
            let mut narrow = 1.0f32;
            // a squashed tip's thickness, by which its gap may close
            let mut thin = 1.0f32;
            let base = if spray.on {
                // a spray spaces its dabs by its particles' size (measured: the sand's 200 % of its
                // 3 px particles, the airbrush spray's normal gap of its 5 px ones)
                let steady = Input { random: 1.0, ..input(0) };
                let set = self.base_size(s, zoom);
                let kept = self.size_effector(s).factor_without(&steady, PARTICLE_SKIPS);
                let particle = Walker::particle_size(spray, set * kept * size_inout * here.scale, set)
                    * spray.size_effector.factor(&steady)
                    * inout_factor(s, self.target(target::PARTICLE_SIZE), start + at, total, pace);
                // a squashed particle spaces by its narrow side, under the gap's floor too (measured:
                // the stipple's 30 x 9 px marks: its band's particle density 312, 267, 246 and 169
                // at the four pressures, 3.3 times what its length would lay)
                let tip = self.tip(s);
                let thickness = tip.thickness / 100.0
                    * tip.thickness_effector.thickness_factor(&Input { random: 1.0, ..input(4) })
                    * inout_factor(s, self.target(target::THICKNESS), start + at, total, pace);
                if thickness.is_finite() && thickness > 0.0 {
                    narrow = thickness.min(1.0);
                }
                particle.max(0.0)
            } else {
                let size = self.base_size(s, zoom) * self.size_factor(s, &input(0)) * size_inout * here.scale;
                let tip = self.tip(s);
                let thickness = tip.thickness / 100.0
                    * tip.thickness_effector.thickness_factor(&input(4))
                    * inout_factor(s, self.target(target::THICKNESS), start + at, total, pace);
                if thickness.is_finite() {
                    thin = Walker::squash(thickness, size);
                }
                size
            };
            let interval_inout = inout_factor(s, self.target(target::INTERVAL), start + at, total, pace);
            let steady = Input { random: 1.0, ..input(1) };
            let share = self.squashed_gap(s, self.gap_share(s, &steady, interval_inout), thin);
            // a pixel at least between dabs, at any gap (measured at the automatic gaps; fitted at the
            // fixed ones: the bristle blender's, smudge's and dry-brush ink's rows)
            let step = (share * base).max(AUTO_MIN_STEP);
            let step = if narrow < 1.0 { (step * narrow).max(MIN_STEP) } else { step };
            // (a ribbon has no gaps: it is laid in short pieces that meet)
            let step = if self.lays_ribbon(s) { RIBBON_STEP.0.max(base * RIBBON_STEP.1) } else { step };
            let next = at + (step - self.since);
            if next > length {
                self.since += length - at;
                break;
            }
            at = next.max(at);
            self.since = 0.0;
            self.distance = start + at;
            let point = from.lerp(p, at / length);
            out.extend(self.dabs_at(s, &point, total, main, sub, zoom));
        }
        self.distance = start + length;
        out
    }

    /// The dabs laid at `p` (one, a spray's particles, or none when the pictures have run out).
    fn dabs_at(
        &mut self,
        s: &BrushSettings,
        p: &PathPoint,
        total: Option<f32>,
        main: Rgba,
        sub: Rgba,
        zoom: f32,
    ) -> Vec<Dab> {
        let tip = self.tip(s);
        let stroke = self.stroke(s);
        let spray = self.spray(s);
        let set_sub = sub;
        let at = self.distance;
        let speed = p.speed;
        // the same number of draws each dab, whatever is on, so redoing a stroke draws the same
        let r = self.chances();
        self.pending = None;
        self.laid = Some(r);
        let [_, _, _, _, _, r_angle, _, _, r_sat, r_val, _, _, r_sub] = r;
        let input = |k: usize| Input {
            pressure: p.pressure,
            tilt: p.tilt,
            velocity: velocity(speed),
            random: r.get(k).copied().unwrap_or(1.0),
        };
        // a spray's particles each take their own chance of density, opacity and colour
        let own = |k: usize| if spray.on { Input { random: 1.0, ..input(k) } } else { input(k) };
        let dual = self.dual;
        let pace = self.pace(at, p.time, speed);
        let io = |id: u32| inout_factor(s, if dual { id + target::DUAL } else { id }, at, total, pace);
        let mut size = self.base_size(s, zoom) * self.size_factor(s, &input(0)) * io(target::SIZE) * p.scale;
        if s.at_least_one_pixel {
            size = size.max(1.0);
        }
        // a vector line faded at a control point lays fainter dabs that build up (measured)
        let mut flow =
            tip.flow / 100.0 * tip.flow_effector.factor(&own(2)) * io(target::FLOW) * p.opacity.clamp(0.0, 1.0);
        let thickness =
            tip.thickness / 100.0 * tip.thickness_effector.thickness_factor(&input(4)) * io(target::THICKNESS);
        let thickness = match thickness {
            t if !t.is_finite() => 1.0,
            // (a spray's particles have their own size: squashed there)
            t if spray.on => t,
            t => Walker::squash(t, size),
        };
        if tip.adjust_flow_by_gap && !self.lays_ribbon(s) {
            // each dab's density follows the gap actually laid (measured), which the interval's own
            // chance stays out of (measured: the spatter's random interval; fitted: the clouds' lines
            // at 40 px laid 0.37-0.51 of the reference's ink with the chance in, 0.68-1.0 without)
            let laid = self.gap_share(s, &Input { random: 1.0, ..input(1) }, io(target::INTERVAL));
            let laid = self.squashed_gap(s, laid, if spray.on { 1.0 } else { thickness });
            let laid = laid.max(AUTO_MIN_STEP / size.max(1e-3));
            // a soft round tip's widened automatic gap counts a little less (measured)
            let soft = if stroke.gap.automatic_share().is_some() && tip.is_circle() {
                soft_density_share(tip.hardness)
            } else {
                1.0
            };
            flow *= (DENSITY_PER_GAP * laid * soft).min(1.0);
        }
        let opacity = if self.dual { 1.0 } else { s.ink.opacity / 100.0 * s.ink.opacity_effector.factor(&own(3)) };
        let line = self.previous.map_or(0.0, |(px, py)| (p.y - py).atan2(p.x - px));
        let (dx, dy) = self.previous.map_or((0.0, 0.0), |(px, py)| (p.x - px, p.y - py));
        let line = match self.way {
            Some(way) => way,
            None if dx == 0.0 && dy == 0.0 => self.last_line(p),
            None => line,
        };
        self.first = None;
        let angle = turn(&tip.direction, p, line, r_angle);
        let texture = if self.dual { &s.dual.texture } else { &s.texture };
        let texture_density =
            texture.density / 100.0 * texture.density_effector.factor(&input(6)) * io(target::TEXTURE_DENSITY);
        let chances = [input(7).random, r_sat, r_val, r_sub];
        let (colour, sub) = dab_colour(&s.jitter, main, sub, &input(7), chances, &io);
        let ink = &s.ink;
        let paint_amount =
            ink.paint_amount / 100.0 * ink.paint_amount_effector.factor(&input(10)) * io(target::PAINT_AMOUNT);
        let paint_density =
            ink.paint_density / 100.0 * ink.paint_density_effector.factor(&input(11)) * io(target::PAINT_DENSITY);
        let blur_base = if ink.fixed_blur { ink.blur.pixels() } else { size * AUTO_BLUR_SHARE };
        let blur = blur_base * ink.blur_effector.factor(&input(10)) * io(target::BLUR);
        self.previous = Some((p.x, p.y));
        let base = Dab {
            x: p.x,
            y: p.y,
            radius: size / 2.0,
            thickness,
            angle,
            picture: None,
            flip_x: false,
            flip_y: false,
            flow: flow.clamp(0.0, 1.0),
            opacity: opacity.clamp(0.0, 1.0),
            texture_density: texture_density.clamp(0.0, 1.0),
            colour,
            sub,
            paint_amount: paint_amount.clamp(0.0, 1.0),
            paint_density: paint_density.clamp(0.0, 1.0),
            blur: blur.max(0.0),
            dx,
            dy,
            ribbon: None,
            dual: self.dual,
            spray: None,
        };
        if spray.on {
            let set = self.base_size(s, zoom);
            let steady = Input { random: 1.0, ..input(0) };
            let at_set = set * io(target::SIZE) * p.scale;
            let steady_size = at_set * self.size_effector(s).factor(&steady);
            let kept = self.size_effector(s).factor_without(&steady, PARTICLE_SKIPS);
            let particle = Walker::particle_size(spray, at_set * kept, set);
            return self.spray_particles(s, base, p, line, &io, particle, steady_size / 2.0, (main, set_sub));
        }
        if self.lays_ribbon(s) {
            return self.lay_ribbon(tip, stroke, Dab { angle: line, ..base }, at);
        }
        let Some((picture, reversed)) = self.pick(tip, stroke) else { return Vec::new() };
        let (flip_x, flip_y) = (self.flip(tip.flip_horizontal, reversed), self.flip(tip.flip_vertical, reversed));
        vec![Dab { picture, flip_x, flip_y, ..base }]
    }

    /// The ribbon from where it ended last to `base`, `at` along the stroke: the picture end to end along
    /// the line, the brush size its side across it and its length in proportion, so that a pressed size
    /// changes how fast it runs from there on, not where in it the line is. The next picture follows
    /// where one ends. The thickness narrows the strip, or (up and down) shortens the pictures in it.
    fn lay_ribbon(&mut self, tip: &BrushTip, stroke: &StrokeSettings, base: Dab, at: f32) -> Vec<Dab> {
        let next = |w: &mut Walker| {
            let (id, reversed) = w.pick(tip, stroke)?;
            Some((id?, w.flip(tip.flip_horizontal, reversed), w.flip(tip.flip_vertical, reversed)))
        };
        let here = Trail {
            picture: None,
            used: 0.0,
            x: base.x,
            y: base.y,
            way: base.angle,
            at,
            size: base.radius * 2.0,
            thickness: base.thickness,
        };
        let Some(mut end) = self.trail else {
            self.trail = Some(Trail { picture: next(self), ..here });
            return Vec::new();
        };
        let turns = quarter_turns(tip.direction.angle);
        let half = |t: &Trail| t.size / 2.0 * if tip.vertical { 1.0 } else { t.thickness };
        let mut out = Vec::new();
        while let Some((id, flip_x, flip_y)) = end.picture
            && here.at - end.at > 1e-3
        {
            let (across, down) = tip_image(id).map_or((1.0, 1.0), |p| p.fills().shares());
            let long = if turns.is_multiple_of(2) { down / across } else { across / down };
            // (at least a pixel each: the picture's own shapes are lost long before)
            let length = (here.size * long * if tip.vertical { here.thickness } else { 1.0 }).max(1.0);
            let left = here.at - end.at;
            let share = ((1.0 - end.used) * length / left).min(1.0);
            let to = end.towards(&here, share);
            let used = if share < 1.0 { 1.0 } else { (end.used + left / length).min(1.0) };
            out.push(Dab {
                x: to.x,
                y: to.y,
                radius: to.size / 2.0,
                thickness: to.thickness,
                angle: to.way,
                picture: Some(id),
                flip_x,
                flip_y,
                ribbon: Some(Strip {
                    start: (end.x - to.x, end.y - to.y),
                    start_way: end.way.sin_cos(),
                    halves: (half(&end), half(&to)),
                    along: (end.used, used),
                    turns,
                }),
                ..base
            });
            end = Trail { used, ..to };
            if used >= 1.0 {
                end = Trail { picture: next(self), used: 0.0, ..end };
            }
        }
        self.trail = Some(end);
        out
    }

    /// The way the line ran last, from the path.
    fn last_line(&self, p: &PathPoint) -> f32 {
        self.last.map_or(0.0, |l| if l.distance(p) > 1e-4 { (p.y - l.y).atan2(p.x - l.x) } else { 0.0 })
    }

    /// The next picture by the repeat method, and whether the order runs back; none when it has
    /// run out.
    fn pick(&mut self, tip: &BrushTip, stroke: &StrokeSettings) -> Option<(Option<u16>, bool)> {
        let n = tip.pictures.len();
        if n == 0 {
            return Some((None, false));
        }
        let k = self.count;
        self.count += 1;
        let (i, back) = match stroke.repeat {
            Repeat::Repeat => (k % n, false),
            Repeat::Reverse => {
                if n == 1 {
                    (0, false)
                } else {
                    let period = 2 * n - 2;
                    let i = k % period;
                    if i >= n { (period - i, true) } else { (i, false) }
                }
            }
            Repeat::NoRepeat => (k.min(n - 1), false),
            Repeat::Random => (self.rng.below(n), false),
            Repeat::Once => {
                if k >= n {
                    return None;
                }
                (k, false)
            }
            Repeat::RandomOnce => {
                if self.order.is_empty() {
                    self.order = (0..n).collect();
                    for j in (1..n).rev() {
                        let r = self.rng.below(j + 1);
                        self.order.swap(j, r);
                    }
                }
                (*self.order.get(k)?, false)
            }
        };
        Some((tip.pictures.get(i).copied(), back))
    }

    fn flip(&mut self, f: Flip, reversed: bool) -> bool {
        match f {
            Flip::Off => false,
            Flip::On => true,
            Flip::Random => self.rng.unit() < 0.5,
            Flip::OnReversed => reversed,
        }
    }

    /// The spraying effect: particles scattered over the dab's size.
    fn spray_particles(
        &mut self,
        s: &BrushSettings,
        base: Dab,
        p: &PathPoint,
        line: f32,
        io: &dyn Fn(u32) -> f32,
        particle: f32,
        steady_radius: f32,
        (main, sub): (Rgba, Rgba),
    ) -> Vec<Dab> {
        let (tip, stroke, spray) = (self.tip(s), self.stroke(s), self.spray(s));
        let input = Input { pressure: p.pressure, tilt: p.tilt, velocity: velocity(p.speed), random: self.rng.unit() };
        let density = spray.density * spray.density_effector.factor(&input) * io(target::PARTICLE_DENSITY);
        // whole particles, one at least
        let count = if density.is_finite() { density.round().clamp(1.0, 64.0) as usize } else { 1 };
        // the fixed spray scatters the same way at every dab
        let mut scatter = if spray.fixed { Random::new(0xF1ED) } else { Random::new(self.rng.next_u64()) };
        // the chances a particle draws of its own: each a factor from the setting's minimum up
        let chance = |e: &Effector, u: f32| {
            if e.uses(crate::dynamics::RANDOM) {
                (e.random_min + (1.0 - e.random_min) * u).clamp(0.0, 1.0)
            } else {
                1.0
            }
        };
        let own_colour = !self.dual && s.jitter.per_dab;
        // the paint is picked up over the spray's size without its chance (measured: the stipple's
        // marks as dark from sprays of every width)
        let disc = SprayDisc { x: base.x, y: base.y, radius: steady_radius };
        let mut out = Vec::new();
        for _ in 0..count {
            let input = Input { random: scatter.unit(), ..input };
            let psize = particle * spray.size_effector.factor(&input) * io(target::PARTICLE_SIZE);
            let a = scatter.unit() * std::f32::consts::TAU;
            let d = base.radius * scattered(spray.bias / 100.0, scatter.unit(), scatter.unit());
            let (ox, oy) = (a.cos() * d, a.sin() * d);
            let dir = &spray.direction;
            let mut angle = dir.angle.to_radians();
            if dir.sources & direction::LINE != 0 {
                angle += line;
            }
            if dir.sources & direction::RANDOM != 0 {
                // one way only, up to the whole of its strength (a tip's own chance turns it either way)
                angle += scatter.unit() * dir.random / 100.0 * std::f32::consts::TAU;
            }
            if dir.sources & direction::PEN_DIRECTION != 0 {
                angle += p.azimuth;
            }
            if dir.sources & direction::PEN_ROTATION != 0 {
                angle += p.twist;
            }
            if dir.sources & direction::WHOLE_SPRAY != 0 {
                angle += base.angle;
            }
            if dir.sources & direction::TOWARD_CENTRE != 0 {
                angle += a;
            }
            let Some((picture, reversed)) = self.pick(tip, stroke) else { break };
            let (flip_x, flip_y) = (self.flip(tip.flip_horizontal, reversed), self.flip(tip.flip_vertical, reversed));
            let (colour, sub) = if own_colour {
                let chances = std::array::from_fn(|_| scatter.unit());
                dab_colour(&s.jitter, main, sub, &input, chances, io)
            } else {
                (base.colour, base.sub)
            };
            let opacity =
                if self.dual { base.opacity } else { base.opacity * chance(&s.ink.opacity_effector, scatter.unit()) };
            let own_flow = chance(&tip.flow_effector, scatter.unit());
            out.push(Dab {
                x: base.x + ox,
                y: base.y + oy,
                radius: (psize / 2.0).max(0.0),
                thickness: Walker::squash(base.thickness, psize),
                angle,
                picture,
                flip_x,
                flip_y,
                flow: base.flow * own_flow,
                opacity,
                colour,
                sub,
                spray: Some(disc),
                ..base
            });
        }
        out
    }
}

/// How far from a spray's middle a particle lies, a share of its radius, for the deviation `bias`
/// (-1..1) and two chances: evenly over the disc at 0; drawn out towards the rim below, none nearer
/// than -`bias` of the way out, all on the rim at -1; drawn in towards the middle above, thinning
/// evenly from the middle to the rim at 1 (measured at -1, 0 and, by a dozen particles, 1).
fn scattered(bias: f32, u: f32, v: f32) -> f32 {
    let b = if bias.is_finite() { bias.clamp(-1.0, 1.0) } else { 0.0 };
    if b <= 0.0 {
        return 1.0 - (1.0 + b) * (1.0 - u.max(v));
    }
    // two triangles side by side: one rising over the first 1 - b of the way, one falling over the rest
    let near = 1.0 - b;
    if u <= near {
        if near * u > v { u } else { near * v }
    } else if 1.0 - u > v * b {
        u
    } else {
        1.0 - b * v
    }
}

/// The velocity input (0..1) at `speed` canvas pixels a second.
fn velocity(speed: f32) -> f32 {
    velocity_input(speed)
}

/// The quarter turns nearest an angle in degrees (a ribbon's picture lies along the line or across it,
/// nothing between: read).
fn quarter_turns(degrees: f32) -> u8 {
    let d = if degrees.is_finite() { degrees.rem_euclid(360.0) } else { 0.0 };
    (((d + 45.0) / 90.0) as u8) % 4
}

/// The tip's angle: its set angle and what turns it.
fn turn(d: &crate::subtool::Direction, p: &PathPoint, line: f32, r: f32) -> f32 {
    let mut a = d.angle.to_radians();
    if d.sources & direction::PEN_DIRECTION != 0 {
        a += p.azimuth;
    }
    if d.sources & direction::PEN_ROTATION != 0 {
        a += p.twist;
    }
    if d.sources & direction::LINE != 0 {
        a += line;
    }
    if d.sources & direction::RANDOM != 0 {
        a += (r * 2.0 - 1.0) * d.random / 100.0 * std::f32::consts::PI;
    }
    if a.is_finite() { a } else { 0.0 }
}

/// Starting and ending's factor for target `id` at `at` pixels along the stroke (`total` its
/// length when known).
fn inout_factor(s: &BrushSettings, id: u32, at: f32, total: Option<f32>, speed: f32) -> f32 {
    let se = &s.start_end;
    let Some(min) = se.target(id) else { return 1.0 };
    // a start or end rises from the minimum along a quarter sine (measured: 200 px and 30 %
    // starts and ends on the size within a pixel of it)
    let ramp = |d: f32, len: f32| {
        if len > 0.0 && d < len {
            min + (1.0 - min) * (std::f32::consts::FRAC_PI_2 * (d / len).max(0.0)).sin()
        } else {
            1.0
        }
    };
    // by speed: shorter on slow strokes (measured)
    let k = if se.by_speed {
        let v = if speed.is_finite() { speed } else { 0.0 };
        ((v - IN_OUT_SPEED.0) * IN_OUT_SPEED.1).clamp(0.0, 1.0)
    } else {
        1.0
    };
    match se.kind {
        InOutKind::Fade => {
            // straight down to the minimum, then held (measured: a 300 px fade fell evenly)
            let len = se.end_length.pixels() * k;
            if len > 0.0 && at < len {
                1.0 + (min - 1.0) * (at / len)
            } else if len > 0.0 {
                min
            } else {
                1.0
            }
        }
        InOutKind::Length => {
            let mut f = if se.start { ramp(at, se.start_length.pixels() * k) } else { 1.0 };
            if se.end
                && let Some(t) = total
            {
                f *= ramp(t - at, se.end_length.pixels() * k);
            }
            f
        }
        InOutKind::Percent => {
            let Some(t) = total else { return 1.0 };
            let mut f = if se.start { ramp(at, t * se.start_percent / 100.0 * k) } else { 1.0 };
            if se.end {
                f *= ramp(t - at, t * se.end_percent / 100.0 * k);
            }
            f
        }
    }
}

/// A change of a colour's saturation or value by up to `amount` (0..1), `most` and `least` the
/// changing colours' values: even over what stays within 0..1 (`u` the chance), so that changes of a
/// colour near black, white or full strength don't pile up at that end.
fn bounded_change(low: f32, high: f32, (least, most): (f32, f32), u: f32) -> f32 {
    let (low, high) = (low.max(-most), high.min(1.0 - least));
    if low <= high {
        low + (high - low) * u
    } else if low.abs() < high.abs() {
        low
    } else {
        high
    }
}

/// The colours a jitter changes, and the least and most of `of` (their saturation or value) there.
fn changing(target: JitterTarget, main: f32, sub: f32) -> (f32, f32) {
    match target {
        JitterTarget::Both => (main.min(sub), main.max(sub)),
        JitterTarget::Main => (main, main),
        JitterTarget::Sub => (sub, sub),
    }
}

/// `main` and `sub`, the ones `target` names turned by `hue` (degrees) and changed by `sat` and `val`
/// (shares, each worked out from the colours' own values: [`bounded_change`]); a grey stays grey.
fn changed_colours(
    target: JitterTarget,
    (main, sub): (Rgba, Rgba),
    hue: f32,
    sat: impl Fn((f32, f32)) -> f32,
    val: impl Fn((f32, f32)) -> f32,
) -> (Rgba, Rgba) {
    let ((mh, ms, mv), (sh, ss, sv)) = (main.to_hsv(), sub.to_hsv());
    let (d_sat, d_val) = (sat(changing(target, ms, ss)), val(changing(target, mv, sv)));
    let change = |(h, s, v): (f32, f32, f32), a: f32| {
        let s = if s > 1e-6 { s + d_sat } else { s };
        Rgba::from_hsv(h + hue, s, v + d_val, a)
    };
    match target {
        JitterTarget::Both => (change((mh, ms, mv), main.a), change((sh, ss, sv), sub.a)),
        JitterTarget::Main => (change((mh, ms, mv), main.a), sub),
        JitterTarget::Sub => (main, change((sh, ss, sv), sub.a)),
    }
}

/// The stroke's own colour jitter: the colours changed once for the whole stroke.
fn stroke_jitter(j: &ColourJitter, main: Rgba, sub: Rgba, rng: &mut Random) -> (Rgba, Rgba) {
    let [d_hue, d_sat, d_val, d_sub]: [f32; 4] = std::array::from_fn(|_| rng.unit());
    if !j.per_stroke {
        return (main, sub);
    }
    let within = |amount: f32, u: f32| {
        let a = (amount / 100.0).abs();
        move |ends: (f32, f32)| bounded_change(-a, a, ends, u)
    };
    let (m, s) = changed_colours(
        j.target,
        (main, sub),
        j.stroke_hue * (d_hue * 2.0 - 1.0),
        within(j.stroke_saturation, d_sat),
        within(j.stroke_luminosity, d_val),
    );
    let toward = (j.stroke_sub_colour / 100.0 * d_sub).clamp(0.0, 1.0);
    (m.lerp(s, toward), s)
}

/// A dab's colour (the jitter's changes and the blend toward the sub colour) and its sub colour
/// (the jitter's changes); `chances`: the hue's, saturation's, luminosity's and sub colour's.
fn dab_colour(
    j: &ColourJitter,
    main: Rgba,
    sub: Rgba,
    input: &Input,
    [r_hue, r_sat, r_val, r_sub]: [f32; 4],
    io: &dyn Fn(u32) -> f32,
) -> (Rgba, Rgba) {
    if !j.per_dab {
        return (main, sub);
    }
    let with = |r: f32| Input { random: r, ..*input };
    let hue = j.hue * j.hue_effector.factor(&with(r_hue)) * io(target::HUE);
    // by chance: anywhere between the change's minimum and the whole of it
    let within = |amount: f32, e: &Effector, id: u32, u: f32| {
        let a = amount / 100.0 * e.factor(&with(1.0)) * io(id);
        let (m, u) = if e.uses(crate::dynamics::RANDOM) { (e.random_min * a, u) } else { (a, 1.0) };
        move |ends: (f32, f32)| bounded_change(a.min(m), a.max(m), ends, u)
    };
    let (m, s) = changed_colours(
        j.target,
        (main, sub),
        hue,
        within(j.saturation, &j.saturation_effector, target::SATURATION, r_sat),
        within(j.luminosity, &j.luminosity_effector, target::LUMINOSITY, r_val),
    );
    let toward = j.sub_colour / 100.0 * j.sub_colour_effector.factor(&with(r_sub)) * io(target::SUB_COLOUR);
    (m.lerp(s, toward), s)
}

/// The length of a path, pixels.
pub fn path_length(path: &[PathPoint]) -> f32 {
    path.windows(2)
        .map(|w| match w {
            [a, b] => a.distance(b),
            _ => 0.0,
        })
        .sum()
}

/// The taper: where pressure was falling at the stroke's end, the line carries on past the lift,
/// thinning to nothing, by up to `taper` / 10 of the length the fall would take (and at most four
/// brush sizes). Measured: nothing at any taper when the pen lifts with its pressure held, when the
/// pressure has fallen slowly (to half over the last 30 % of a line) or all the way to nothing; so
/// only a sudden fall just before the lift ([`TAPER_DROP`] within [`TAPER_WINDOW`], as a real pen's
/// lift reports and a synthetic pen can't) carries on. (Its length is a placeholder.)
pub fn taper_tail(path: &[PathPoint], taper: f32, size: f32) -> Vec<PathPoint> {
    let n = path.len();
    if !(taper.is_finite() && taper > 0.0) || n < 2 {
        return Vec::new();
    }
    let Some(end) = path.last() else { return Vec::new() };
    let before = path.iter().rev().find(|p| end.time - p.time >= TAPER_WINDOW).or(path.first());
    if before.is_none_or(|b| b.pressure - end.pressure < TAPER_DROP) {
        return Vec::new();
    }
    let (Some(last), Some(first)) = (path.last(), path.get(n.saturating_sub(6))) else { return Vec::new() };
    let run = path_length(path.get(n.saturating_sub(6)..).unwrap_or(&[]));
    if run < 1.0 {
        return Vec::new();
    }
    let fall = (first.pressure - last.pressure) / run;
    if fall <= 1e-4 || last.pressure <= 0.0 {
        return Vec::new();
    }
    let reach = (last.pressure / fall).min(size.max(1.0) * 4.0) * (taper / 10.0).min(1.0);
    let (dx, dy) = (last.x - first.x, last.y - first.y);
    let len = dx.hypot(dy).max(1e-6);
    let (ux, uy) = (dx / len, dy / len);
    let steps = reach.ceil().clamp(1.0, 4000.0) as usize;
    (1..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            PathPoint {
                x: last.x + ux * reach * t,
                y: last.y + uy * reach * t,
                pressure: last.pressure * (1.0 - t),
                time: last.time + f64::from(t) * 0.02,
                ..*last
            }
        })
        .collect()
}

/// How much the pressure must fall, and within how long before the lift, for the taper to carry the
/// line on (seconds).
pub const TAPER_DROP: f32 = 0.25;
pub const TAPER_WINDOW: f64 = 0.02;

/// The post correction: the path smoothed after the stroke (a Gaussian over a 1-pixel resampling,
/// as wide as the strength says, wider on fast strokes and when zoomed out as the options say),
/// then thinned to its turning points and drawn through them again as a quadratic B-spline (the
/// Bézier option) or a Catmull-Rom spline. Its ends stay put. (The scale is a placeholder until
/// measured.)
/// Post correction's tolerance, pixels for each step of its strength.
pub const POST_TOLERANCE: f32 = 0.3;

pub fn post_correct(path: &[PathPoint], c: &crate::subtool::Correction, zoom: f32) -> Vec<PathPoint> {
    let even = resample(path, 1.0);
    if even.len() < 3 {
        return path.to_vec();
    }
    let mut sigma = c.post_strength.clamp(0.0, 200.0) * 0.25;
    if c.post_by_scale && zoom.is_finite() && zoom > 0.0 {
        sigma /= zoom;
    }
    if c.post_by_speed {
        let mean = even.iter().map(|p| p.speed).sum::<f32>() / even.len() as f32;
        sigma *= (mean / 500.0).clamp(0.5, 2.0);
    }
    let smooth = gaussian(&even, sigma);
    // what is left within the tolerance of a straighter line goes (measured: a 4.5 px wobble every
    // 40 px kept at strength 5, gone at 20)
    let mut tolerance = c.post_strength.clamp(0.0, 200.0) * POST_TOLERANCE;
    if c.post_by_scale && zoom.is_finite() && zoom > 0.0 {
        tolerance /= zoom;
    }
    let keep = simplify(&smooth, tolerance.max(0.1));
    let curve = if c.post_bezier { chaikin(&keep, 3) } else { catmull_rom(&keep) };
    resample(&curve, 1.0)
}

/// The path with a point every `step` pixels (its ends kept).
fn resample(path: &[PathPoint], step: f32) -> Vec<PathPoint> {
    let mut out = Vec::new();
    let Some(&first) = path.first() else { return out };
    out.push(first);
    let mut carry = 0.0;
    for w in path.windows(2) {
        let [a, b] = w else { continue };
        let len = a.distance(b);
        if len <= 0.0 {
            continue;
        }
        let mut at = step - carry;
        while at <= len {
            out.push(a.lerp(b, at / len));
            at += step;
        }
        carry = len - (at - step);
    }
    if let (Some(last), Some(end)) = (path.last(), out.last())
        && last.distance(end) > 1e-3
    {
        out.push(*last);
    }
    out
}

fn gaussian(points: &[PathPoint], sigma: f32) -> Vec<PathPoint> {
    if sigma < 0.3 {
        return points.to_vec();
    }
    let reach = (sigma * 3.0).ceil() as isize;
    let weights: Vec<f32> = (-reach..=reach).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let n = points.len() as isize;
    points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let i = i as isize;
            // fewer neighbours near the ends, so they stay put
            let r = reach.min(i).min(n - 1 - i);
            let (mut x, mut y, mut w) = (0.0, 0.0, 0.0);
            for k in -r..=r {
                let (Some(q), Some(&wk)) = (points.get((i + k) as usize), weights.get((k + reach) as usize)) else {
                    continue;
                };
                x += q.x * wk;
                y += q.y * wk;
                w += wk;
            }
            if w > 0.0 { PathPoint { x: x / w, y: y / w, ..*p } } else { *p }
        })
        .collect()
}

/// The path thinned to the points it can't do without (Ramer, Douglas and Peucker).
fn simplify(points: &[PathPoint], tolerance: f32) -> Vec<PathPoint> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    if let Some(f) = keep.first_mut() {
        *f = true;
    }
    if let Some(l) = keep.last_mut() {
        *l = true;
    }
    let mut stack = vec![(0usize, points.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (Some(pa), Some(pb)) = (points.get(a), points.get(b)) else { continue };
        let (ex, ey) = (pb.x - pa.x, pb.y - pa.y);
        let len = ex.hypot(ey).max(1e-6);
        let mut worst = (0.0f32, a);
        for (i, p) in points.iter().enumerate().take(b).skip(a + 1) {
            let d = ((p.x - pa.x) * ey - (p.y - pa.y) * ex).abs() / len;
            if d > worst.0 {
                worst = (d, i);
            }
        }
        if worst.0 > tolerance {
            if let Some(k) = keep.get_mut(worst.1) {
                *k = true;
            }
            stack.push((a, worst.1));
            stack.push((worst.1, b));
        }
    }
    points.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

/// Corner cutting: each pass replaces each segment's middle by points a quarter and three quarters
/// along it (toward a quadratic B-spline), the ends kept.
fn chaikin(points: &[PathPoint], passes: usize) -> Vec<PathPoint> {
    let mut pts = points.to_vec();
    for _ in 0..passes {
        if pts.len() < 3 {
            break;
        }
        let mut next = Vec::with_capacity(pts.len() * 2);
        if let Some(f) = pts.first() {
            next.push(*f);
        }
        for w in pts.windows(2) {
            let [a, b] = w else { continue };
            next.push(a.lerp(b, 0.25));
            next.push(a.lerp(b, 0.75));
        }
        if let Some(l) = pts.last() {
            next.push(*l);
        }
        pts = next;
    }
    pts
}

/// A Catmull-Rom spline through the points, 8 pieces a segment.
fn catmull_rom(points: &[PathPoint]) -> Vec<PathPoint> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let at = |i: isize| points.get(i.clamp(0, n as isize - 1) as usize).copied();
    let mut out = Vec::new();
    for i in 0..n as isize - 1 {
        let (Some(p0), Some(p1), Some(p2), Some(p3)) = (at(i - 1), at(i), at(i + 1), at(i + 2)) else { continue };
        for k in 0..8 {
            let t = k as f32 / 8.0;
            let (t2, t3) = (t * t, t * t * t);
            let cr = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b
                    + (-a + c) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            let base = p1.lerp(&p2, t);
            out.push(PathPoint { x: cr(p0.x, p1.x, p2.x, p3.x), y: cr(p0.y, p1.y, p2.y, p3.y), ..base });
        }
    }
    if let Some(l) = points.last() {
        out.push(*l);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dynamics::{Effector, RANDOM};
    use crate::subtool::{AntiAliasing, BrushSettings, Direction, Gap, Length};

    #[test]
    fn a_fixed_gap_lays_its_dabs_a_pixel_apart_at_least() {
        // fitted (the bristle blender's 1.5 % of an 18 px dab, the smudge's 3 % of 30 px): never
        // closer than a pixel, as the automatic gaps (measured)
        let mut s = flat(18.0);
        s.stroke.gap = Gap::Fixed;
        s.stroke.interval = 1.5;
        let mut e = StrokeEngine::new(&s, Rgba::BLACK, Rgba::WHITE, 1.0, 3);
        let mut dabs = Vec::new();
        for k in 0..=50 {
            dabs.extend(e.add(Sample::new(10.0 + 2.0 * k as f32, 20.0, 1.0, f64::from(k as f32) / 200.0)));
        }
        dabs.extend(e.finish().more);
        let xs: Vec<f32> = dabs.iter().map(|d| d.x).collect();
        assert!(xs.windows(2).all(|w| w[1] - w[0] > 0.99), "{xs:?}");
        assert!((95..=102).contains(&xs.len()), "{} dabs over 100 px", xs.len());
    }

    /// A plain round brush: no stabilization, not even the slow pen's.
    fn flat(size: f32) -> BrushSettings {
        let mut s = BrushSettings::round(size);
        s.correction.by_speed = false;
        s
    }

    fn engine(s: &BrushSettings) -> StrokeEngine {
        StrokeEngine::new(s, Rgba::BLACK, Rgba::WHITE, 1.0, 1)
    }

    /// A straight stroke from (x0, y) to (x1, y) at `speed` pixels a second, a sample every
    /// `step` pixels, pressure `p`.
    fn line(e: &mut StrokeEngine, x0: f32, x1: f32, y: f32, step: f32, speed: f32, p: f32) -> Vec<Dab> {
        let mut out = Vec::new();
        let n = ((x1 - x0) / step).abs().round() as usize;
        for i in 0..=n {
            let x = x0 + (x1 - x0) * i as f32 / n as f32;
            out.extend(e.add(Sample::new(x, y, p, f64::from((x - x0).abs() / speed))));
        }
        out
    }

    /// [`line`] with its end as shown while the pen is held.
    fn whole_line(e: &mut StrokeEngine, x0: f32, x1: f32, y: f32, step: f32, speed: f32, p: f32) -> Vec<Dab> {
        let mut out = line(e, x0, x1, y, step, speed, p);
        out.extend(e.tail());
        out
    }

    #[test]
    fn dabs_are_eight_hundredths_of_their_size_apart_at_the_normal_gap() {
        let mut e = engine(&flat(50.0));
        let dabs = whole_line(&mut e, 0.0, 100.0, 0.0, 100.0, 1000.0, 1.0);
        // 50 px dabs every 4 px (measured): one at 0, then 25 more up to 100
        assert_eq!(dabs.len(), 26);
        assert!((dabs[1].x - 4.0).abs() < 1e-3 && (dabs[25].x - 100.0).abs() < 1e-2);
        assert!((dabs[0].radius - 25.0).abs() < 1e-4);
        // the narrow and wide gaps, and a fixed interval of 50 %
        let gaps = |gap: Gap, interval: f32| {
            let mut s = flat(50.0);
            s.stroke.gap = gap;
            s.stroke.interval = interval;
            whole_line(&mut engine(&s), 0.0, 100.0, 0.0, 100.0, 1000.0, 1.0).len()
        };
        assert_eq!(gaps(Gap::Narrow, 0.0), 51);
        assert_eq!(gaps(Gap::Wide, 0.0), 17);
        assert_eq!(gaps(Gap::Fixed, 50.0), 5);
        // a soft tip spaces the automatic gaps wider (hardness 1: three times), not a fixed one
        let soft = |gap: Gap, interval: f32| {
            let mut s = flat(50.0);
            s.tip.hardness = 1.0;
            s.stroke.gap = gap;
            s.stroke.interval = interval;
            whole_line(&mut engine(&s), 0.0, 120.0, 0.0, 120.0, 1000.0, 1.0).len()
        };
        assert_eq!(soft(Gap::Normal, 0.0), 11);
        assert_eq!(soft(Gap::Fixed, 10.0), 25);
        // a small brush's dabs stay a pixel apart (measured)
        let small = whole_line(&mut engine(&flat(4.0)), 0.0, 20.0, 0.0, 20.0, 1000.0, 1.0);
        assert_eq!(small.len(), 21);
    }

    #[test]
    fn pressure_sets_the_size_from_its_minimum() {
        let mut s = flat(20.0);
        s.size_effector = Effector::pressure(0.25);
        let at = |p: f32| engine(&s).add(Sample::new(0.0, 0.0, p, 0.0))[0].radius * 2.0;
        assert!((at(1.0) - 20.0).abs() < 1e-4);
        assert!((at(0.0) - 5.0).abs() < 1e-4);
        assert!((at(0.5) - 12.5).abs() < 1e-3);
        // the size on screen: half as big on the canvas at twice the zoom
        s.size_on_screen = true;
        let zoomed = StrokeEngine::new(&s, Rgba::BLACK, Rgba::WHITE, 2.0, 1).add(Sample::new(0.0, 0.0, 1.0, 0.0));
        assert!((zoomed[0].radius - 5.0).abs() < 1e-4);
        // at least one pixel
        s.size_on_screen = false;
        s.at_least_one_pixel = true;
        assert!(engine(&s).add(Sample::new(0.0, 0.0, 0.0, 0.0))[0].radius >= 0.5);
    }

    #[test]
    fn opacity_flow_and_thickness_follow_their_dynamics() {
        let mut s = flat(10.0);
        s.ink.opacity = 80.0;
        s.ink.opacity_effector = Effector::pressure(0.5);
        s.tip.flow = 60.0;
        s.tip.thickness = 50.0;
        let d = engine(&s).add(Sample::new(0.0, 0.0, 0.0, 0.0))[0];
        assert!((d.opacity - 0.4).abs() < 1e-4 && (d.flow - 0.6).abs() < 1e-4 && (d.thickness - 0.5).abs() < 1e-4);
        // adjusting the density by the gap: the density times three times the gap's share (the
        // measured clicks of a hard 150 px tip at density 50 and 100)
        let mut s = flat(150.0);
        s.tip.adjust_flow_by_gap = true;
        for (gap, interval, density, measured) in [
            (Gap::Fixed, 10.0, 50.0, 0.151),
            (Gap::Wide, 0.0, 50.0, 0.182),
            (Gap::Normal, 0.0, 50.0, 0.122),
            (Gap::Narrow, 0.0, 50.0, 0.059),
            (Gap::Normal, 0.0, 100.0, 0.242),
            (Gap::Normal, 0.0, 20.0, 0.047),
        ] {
            s.stroke.gap = gap;
            s.stroke.interval = interval;
            s.tip.flow = density;
            let d = engine(&s).add(Sample::new(0.0, 0.0, 1.0, 0.0))[0];
            assert!((d.flow - measured).abs() < 0.005, "{gap:?} {density}: {} (measured {measured})", d.flow);
        }
        // a soft tip (hardness 1) at the normal gap: its 150 px clicks lay 0.665, 0.523, 0.328 and
        // 0.129 at their middle at densities 100, 80, 50 and 20 (measured), the round profile's
        // middle 0.973 of the dab's density (three times its 24 % gap whole would lay 0.70 and 0.35)
        let mut soft = flat(150.0);
        soft.tip.adjust_flow_by_gap = true;
        soft.tip.hardness = 1.0;
        soft.stroke.gap = Gap::Normal;
        for (density, measured) in [(100.0, 0.665), (80.0, 0.523), (50.0, 0.328), (20.0, 0.129)] {
            soft.tip.flow = density;
            let middle = engine(&soft).add(Sample::new(0.0, 0.0, 1.0, 0.0))[0].flow * 0.973;
            assert!((middle - measured).abs() < 0.012, "soft {density}: {middle} (measured {measured})");
        }
        // never more than the density; a small brush's floored step counts
        s.stroke.gap = Gap::Fixed;
        s.stroke.interval = 80.0;
        assert!((engine(&s).add(Sample::new(0.0, 0.0, 1.0, 0.0))[0].flow - 0.2).abs() < 1e-4);
    }

    /// The pen's zigzag as the measurement drew it: amplitude 10, period 40 px from x = 100, a
    /// whole-pixel sample every `step` px, 200 samples a second.
    fn zigzag(e: &mut StrokeEngine, step: f32) {
        let vertex = |k: usize| (100.0 + 20.0 * k as f32, if k % 2 == 1 { 10.0 } else { -10.0 });
        let mut t = 0.0;
        e.add(Sample::new(100.0, -10.0, 1.0, t));
        for k in 0..40 {
            let ((x0, y0), (x1, y1)) = (vertex(k), vertex(k + 1));
            let n = ((x1 - x0).hypot(y1 - y0) / step).round().max(1.0) as usize;
            for i in 1..=n {
                let f = i as f32 / n as f32;
                t += 1.0 / 200.0;
                e.add(Sample::new((x0 + (x1 - x0) * f).round(), (y0 + (y1 - y0) * f).round(), 1.0, t));
            }
        }
    }

    /// The zigzag's fundamental in `path` between x = 300 and 700, as a share of the raw
    /// zigzag's (negative: turned over), as the measurement read it.
    fn zigzag_gain(path: &[PathPoint]) -> f32 {
        let (mut a, mut n) = (0.0f32, 0.0f32);
        for x in 300..700 {
            let xc = x as f32 + 0.5;
            if let Some(w) = path.windows(2).find(|w| w[0].x <= xc && xc <= w[1].x && w[1].x > w[0].x) {
                let y = w[0].y + (w[1].y - w[0].y) * (xc - w[0].x) / (w[1].x - w[0].x);
                a += y * (std::f32::consts::TAU * (xc - 120.0) / 40.0).cos();
                n += 1.0;
            }
        }
        a * 2.0 / n / (80.0 / std::f32::consts::PI.powi(2))
    }

    #[test]
    fn stabilization_averages_as_many_samples_as_its_level() {
        // the measured zigzags (adjust by speed off): level, sample step, what was left of them
        for (level, step, measured) in [
            (6, 1.0, 0.970),
            (6, 2.0, 0.925),
            (6, 4.0, 0.701),
            (20, 1.0, 0.792),
            (20, 2.0, 0.349),
            (50, 1.0, 0.108),
            (50, 2.0, -0.106),
        ] {
            let mut s = flat(4.0);
            s.correction.stabilization = level;
            s.correction.by_speed = false;
            let mut e = engine(&s);
            zigzag(&mut e, step);
            e.finish();
            let got = zigzag_gain(e.path());
            assert!((got - measured).abs() < 0.03, "level {level} step {step}: {got} (measured {measured})");
        }
        // none: the pen's own path
        let mut e = engine(&flat(4.0));
        zigzag(&mut e, 2.0);
        assert!((zigzag_gain(e.path()) - 1.0).abs() < 0.02);
    }

    #[test]
    fn stabilization_trails_the_pen_and_the_end_tapers_to_it() {
        let mut s = flat(4.0);
        s.size_effector = Effector::pressure(0.0);
        s.correction.stabilization = 40;
        s.correction.by_speed = false;
        let mut e = engine(&s);
        // a 200 px line, a sample every 2 px: laid points trail by half the window (20 samples)
        let dabs = line(&mut e, 0.0, 200.0, 0.0, 2.0, 1000.0, 1.0);
        let trail = 200.0 - dabs.last().unwrap().x;
        assert!((trail - 40.0).abs() < 3.0, "{trail}");
        // while the pen is held the tail is shown: up to the pen, thinning to nothing there
        let tail = e.tail();
        let last = tail.last().unwrap();
        assert!((last.x - 200.0).abs() < 1e-3 && last.radius < 0.05, "{last:?}");
        // the end lays the same tail (lifting the pen changes nothing, measured), on the line
        let end = e.finish();
        assert!(end.redo.is_none());
        assert_eq!(end.more, tail);
        assert!(e.path().iter().all(|p| p.y.abs() < 1e-4) && e.path()[0].x == 0.0);
        // a mouse isn't stabilized: its dabs are laid where it is, full size to the end
        let mut mouse = engine(&s).unstabilized();
        let d = line(&mut mouse, 0.0, 50.0, 0.0, 2.0, 1000.0, 1.0);
        assert!(d.last().unwrap().x > 49.0 && mouse.tail().is_empty());
        assert!(mouse.finish().more.iter().all(|d| (d.radius - 2.0).abs() < 1e-3));
        // no stabilization: the stroke is where the pen is
        let mut plain = engine(&flat(4.0));
        let d = line(&mut plain, 0.0, 50.0, 0.0, 2.0, 1000.0, 1.0);
        assert!(d.last().unwrap().x > 49.0);
        // more when slow: a low level smooths as about 18 samples at 200 px/s, 7 at 400, nothing
        // added from 520 px/s or at a level of 30
        let k = |level, speed| stabilization_window(level, true, StabilizationMode::MoreWhenSlow, speed);
        assert!((k(6, 200.0) - 18.5).abs() < 1.0 && (k(0, 400.0) - 6.9).abs() < 1.0);
        assert_eq!((k(6, 600.0), k(30, 0.0), k(0, 1000.0)), (6.0, 30.0, 1.0));
        assert_eq!(stabilization_window(20, false, StabilizationMode::MoreWhenSlow, 0.0), 20.0);
        // less when fast: about three quarters of the level, less as the pen speeds up (measured
        // windows: level 20 15.0 / 14.5 / 13.0 at 100 / 400 / 1600 px/s, level 50 33 at 800, level
        // 6 4.0 at 400)
        let f = |level, speed| stabilization_window(level, true, StabilizationMode::LessWhenFast, speed);
        for (level, speed, measured) in
            [(20, 100.0, 15.0), (20, 400.0, 14.5), (20, 1600.0, 13.0), (50, 800.0, 33.2), (6, 400.0, 4.0)]
        {
            let ours = f(level, speed);
            assert!((ours - measured).abs() < 2.0, "{level} at {speed}: {ours} vs {measured}");
        }
        // a sharp corner isn't rounded: the window stops at it
        let mut sharp = flat(4.0);
        sharp.correction.stabilization = 20;
        sharp.correction.by_speed = false;
        sharp.correction.sharp_corners = true;
        let mut e = engine(&sharp);
        line(&mut e, 0.0, 100.0, 0.0, 2.0, 1000.0, 1.0);
        for i in 1..=50 {
            e.add(Sample::new(100.0 - 2.0 * i as f32, 0.0 + i as f32 * 0.0, 1.0, 0.1 + i as f64 * 0.002));
        }
        e.finish();
        let furthest = e.path().iter().map(|p| p.x).fold(0.0f32, f32::max);
        assert!(furthest > 99.0, "{furthest}");
    }

    #[test]
    fn the_stabilized_end_tapers_as_measured() {
        // the G-pen at 40 px, stabilization 50, a sample every 4 px: the measured width at d px
        // before the pen, as a share of the full width (within 0.06)
        let mut s = flat(40.0);
        s.size_effector = Effector::pressure(0.0);
        s.correction.stabilization = 50;
        s.correction.by_speed = false;
        let mut e = engine(&s);
        line(&mut e, 100.0, 900.0, 0.0, 4.0, 400.0, 1.0);
        let tail = e.tail();
        for (d, measured) in
            [(96.0, 0.99), (76.0, 0.87), (60.0, 0.77), (40.0, 0.63), (24.0, 0.48), (12.0, 0.34), (4.0, 0.19)]
        {
            let x = 900.0 - d;
            let dab = tail.iter().min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs())).unwrap();
            let share = dab.radius / 20.0;
            assert!((share - measured).abs() < 0.06, "{d} px before the pen: {share} (measured {measured})");
        }
        // a pen whose size doesn't follow the pressure is as wide to its end
        s.size_effector = Effector::off();
        let mut e = engine(&s);
        line(&mut e, 100.0, 900.0, 0.0, 4.0, 400.0, 1.0);
        let end = e.finish().more;
        assert!(end.last().is_some_and(|d| (d.x - 900.0).abs() < 4.0), "{:?}", end.last());
        assert!(end.iter().all(|d| (d.radius - 20.0).abs() < 1e-3), "{:?}", end.last());
    }

    #[test]
    fn stabilization_averages_the_pressure_with_the_place() {
        // a pressure that jumps between 0.2 and 1 at every sample, stabilization 20 and none
        for (level, spread) in [(20, 0.0), (0, 0.8)] {
            let mut s = flat(10.0);
            s.correction.stabilization = level;
            let mut e = engine(&s);
            for i in 0..200 {
                let p = if i % 2 == 0 { 0.2 } else { 1.0 };
                e.add(Sample::new(i as f32 * 2.0, 0.0, p, f64::from(i) / 200.0));
            }
            let middle: Vec<f32> = e.points.iter().skip(40).take(80).map(|p| p.pressure).collect();
            let (low, high) = middle.iter().fold((f32::MAX, 0.0f32), |(l, h), p| (l.min(*p), h.max(*p)));
            assert!((high - low - spread).abs() < 0.03, "level {level}: {low} to {high}");
        }
    }

    #[test]
    fn starting_and_ending_taper_their_targets() {
        let mut s = flat(20.0);
        s.start_end.set_target(target::SIZE, true, 0.0);
        s.start_end.by_speed = false;
        s.start_end.start_length = Length::px(40.0);
        s.start_end.end_length = Length::px(40.0);
        let mut e = engine(&s);
        let live = line(&mut e, 0.0, 200.0, 0.0, 4.0, 1000.0, 1.0);
        // the start grows over its 40 px as the stroke goes
        let at = |dabs: &[Dab], x: f32| {
            dabs.iter().min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs())).unwrap().radius * 2.0
        };
        assert!(at(&live, 10.0) < 8.0 && (at(&live, 100.0) - 20.0).abs() < 1e-3);
        // the end needs the stroke's length: it is worked out again whole
        let end = e.finish();
        let redo = end.redo.expect("the ending redoes the stroke");
        assert!(at(&redo, 190.0) < 8.0 && (at(&redo, 100.0) - 20.0).abs() < 1e-3 && at(&redo, 10.0) < 8.0);
        // fade: from all of it down to its minimum, then held
        s.start_end.kind = InOutKind::Fade;
        s.start_end.set_target(target::SIZE, true, 50.0);
        let mut e = engine(&s);
        let fade = line(&mut e, 0.0, 200.0, 0.0, 4.0, 1000.0, 1.0);
        assert!((at(&fade, 0.0) - 20.0).abs() < 0.5 && (at(&fade, 150.0) - 10.0).abs() < 1e-3);
        assert!(e.finish().redo.is_none());
        // by speed: a slow stroke barely tapers
        s.start_end.kind = InOutKind::Length;
        s.start_end.set_target(target::SIZE, true, 0.0);
        s.start_end.by_speed = true;
        let mut e = engine(&s);
        let slow = line(&mut e, 0.0, 100.0, 0.0, 4.0, 30.0, 1.0);
        assert!(at(&slow, 10.0) > 15.0, "{}", at(&slow, 10.0));
    }

    #[test]
    fn the_picture_order_follows_the_repeat_method() {
        let order = |repeat: Repeat, n: usize| {
            let mut s = flat(10.0);
            s.tip.pictures = (0..3).collect();
            s.stroke.repeat = repeat;
            s.stroke.gap = Gap::Fixed;
            s.stroke.interval = 100.0;
            let mut e = engine(&s);
            whole_line(&mut e, 0.0, (n as f32 - 1.0) * 10.0, 0.0, 10.0, 1000.0, 1.0)
                .iter()
                .map(|d| d.picture.unwrap())
                .collect::<Vec<u16>>()
        };
        assert_eq!(order(Repeat::Repeat, 7), vec![0, 1, 2, 0, 1, 2, 0]);
        assert_eq!(order(Repeat::Reverse, 7), vec![0, 1, 2, 1, 0, 1, 2]);
        assert_eq!(order(Repeat::NoRepeat, 5), vec![0, 1, 2, 2, 2]);
        assert_eq!(order(Repeat::Once, 6), vec![0, 1, 2]);
        let mut once = order(Repeat::RandomOnce, 6);
        assert_eq!(once.len(), 3);
        once.sort();
        assert_eq!(once, vec![0, 1, 2]);
        let random = order(Repeat::Random, 60);
        assert!((0..3).all(|i| random.contains(&i)));
    }

    #[test]
    fn the_angle_follows_the_line_the_pen_and_chance() {
        let mut s = flat(10.0);
        s.tip.direction = Direction { angle: 90.0, sources: direction::BASE | direction::LINE, random: 0.0 };
        let mut e = engine(&s);
        // drawing straight down: the line's direction (90°) plus the set 90°
        let mut dabs = Vec::new();
        for i in 0..10 {
            dabs.extend(e.add(Sample::new(0.0, i as f32 * 5.0, 1.0, f64::from(i) * 0.01)));
        }
        let a = dabs.last().unwrap().angle;
        assert!((a - std::f32::consts::PI).abs() < 1e-3, "{a}");
        // the pen's lean and turn
        s.tip.direction = Direction { angle: 0.0, sources: direction::BASE | direction::PEN_DIRECTION, random: 0.0 };
        let d = engine(&s).add(Sample { azimuth: 0.7, ..Sample::new(0.0, 0.0, 1.0, 0.0) })[0];
        assert!((d.angle - 0.7).abs() < 1e-5);
        s.tip.direction = Direction { angle: 0.0, sources: direction::BASE | direction::RANDOM, random: 100.0 };
        let mut e = engine(&s);
        let angles: Vec<f32> = line(&mut e, 0.0, 100.0, 0.0, 5.0, 1000.0, 1.0).iter().map(|d| d.angle).collect();
        assert!(angles.iter().any(|a| *a > 1.0) && angles.iter().any(|a| *a < -1.0));
    }

    #[test]
    fn the_spray_scatters_particles_over_the_brush() {
        let mut s = flat(100.0);
        s.spray.on = true;
        s.spray.density = 8.0;
        s.spray.size = Length::px(4.0);
        let dabs = engine(&s).add(Sample::new(0.0, 0.0, 1.0, 0.0));
        assert_eq!(dabs.len(), 8);
        assert!(dabs.iter().all(|d| d.x.hypot(d.y) <= 50.0 + 1e-3 && (d.radius - 2.0).abs() < 1e-4));
        // linked to the brush size: a percentage of it
        s.spray.size_linked = true;
        s.spray.size = Length::px(10.0);
        assert!((engine(&s).add(Sample::new(0.0, 0.0, 1.0, 0.0))[0].radius - 5.0).abs() < 1e-4);
        // the deviation packs them in the middle or out to the rim
        let mean = |bias: f32| {
            let mut s = s.clone();
            s.spray.bias = bias;
            s.spray.density = 16.0;
            let mut e = engine(&s);
            let d = line(&mut e, 0.0, 400.0, 0.0, 5.0, 1000.0, 1.0);
            let ys: Vec<f32> = d.iter().map(|d| d.y.abs()).collect();
            ys.iter().sum::<f32>() / ys.len() as f32
        };
        assert!(mean(100.0) < mean(0.0) && mean(0.0) < mean(-100.0), "{} {} {}", mean(100.0), mean(0.0), mean(-100.0));
    }

    #[test]
    fn a_squashed_spray_spaces_its_particles_by_their_narrow_side() {
        // measured (the stipple): its 30 x 9 px marks lie 3.3 times as densely as round ones of
        // their length (its band's particle density 312 at full pressure)
        let count = |thickness: f32| {
            let mut s = flat(80.0);
            s.spray.on = true;
            s.spray.density = 1.0;
            s.spray.size = Length::px(50.0);
            s.tip.thickness = thickness;
            line(&mut engine(&s), 0.0, 400.0, 0.0, 4.0, 1000.0, 1.0).len()
        };
        let (round, squashed) = (count(100.0), count(30.0));
        let ratio = squashed as f32 / round as f32;
        assert!((ratio - 1.0 / 0.3).abs() < 0.25, "{squashed} against {round}: {ratio}");
        // a stretched tip spaces as a round one
        assert!((count(200.0) as f32 / round as f32 - 1.0).abs() < 0.1);
    }

    #[test]
    fn a_spray_spaces_its_dabs_by_its_particles() {
        // measured: the sand (150 px, 3 px particles, a fixed gap of 200 %) lays a dab every 6 px,
        // not every 300 px
        let mut s = flat(150.0);
        s.spray.on = true;
        s.spray.density = 1.0;
        s.spray.size = Length::px(3.0);
        s.stroke.gap = Gap::Fixed;
        s.stroke.interval = 200.0;
        let dabs = line(&mut engine(&s), 0.0, 600.0, 0.0, 5.0, 1000.0, 1.0);
        assert!((95..=105).contains(&dabs.len()), "{} dabs along 600 px", dabs.len());
        // linked particles: the gap of their pixels at the set size (5 px at 200 px, the normal
        // gap's smallest step of a pixel)
        let mut spray = flat(200.0);
        spray.spray.on = true;
        spray.spray.density = 1.0;
        spray.spray.size_linked = true;
        spray.spray.size = Length::px(5.0);
        let dabs = line(&mut engine(&spray), 0.0, 300.0, 0.0, 5.0, 1000.0, 1.0);
        assert!((280..=310).contains(&dabs.len()), "{} dabs along 300 px", dabs.len());
    }

    #[test]
    fn linked_particles_keep_their_size_while_the_spray_varies_by_chance() {
        // measured: the stipple's 30 px particles alike while its size goes by chance from nothing
        let mut s = flat(80.0);
        s.spray.on = true;
        s.spray.density = 2.0;
        s.spray.size_linked = true;
        s.spray.size = Length::px(30.0);
        s.size_effector = Effector::random(0.0);
        let dabs = line(&mut engine(&s), 0.0, 400.0, 0.0, 5.0, 1000.0, 1.0);
        assert!(dabs.len() > 50);
        assert!(
            dabs.iter().all(|d| (d.radius - 15.0).abs() < 1e-3),
            "{:?}",
            dabs.iter().map(|d| d.radius).collect::<Vec<_>>()
        );
        // while the spray's reach varies: some particles near the line, some far
        let near = dabs.iter().filter(|d| d.y.abs() < 10.0).count();
        assert!(near > 0 && near < dabs.len());
    }

    #[test]
    fn a_dabs_first_twelve_chances_are_the_strokes_own_row() {
        // a line kept in a vector layer is drawn again from its seed: a chance added later must not
        // move the ones its dabs drew before
        let (mut walker, mut row) = (Walker::new(false, 7), Random::new(7));
        for _ in 0..4 {
            let drawn = walker.chances();
            walker.pending = None;
            assert_eq!(drawn[..12], std::array::from_fn::<f32, 12, _>(|_| row.unit()));
        }
    }

    #[test]
    fn the_gap_follows_each_dabs_own_size_chance_included() {
        // measured (the fixed gap follows each dab's own size): a size by chance from nothing lays
        // many more dabs than the same brush at its whole size
        let mut s = flat(40.0);
        s.stroke.gap = Gap::Fixed;
        s.stroke.interval = 50.0;
        let steady = line(&mut engine(&s), 0.0, 1000.0, 0.0, 5.0, 1000.0, 1.0).len();
        s.size_effector = Effector::random(0.0);
        let by_chance = line(&mut engine(&s), 0.0, 1000.0, 0.0, 5.0, 1000.0, 1.0).len();
        // 50 dabs at 20 px; by chance a dab's gap is a share of its own size, the sizes spread evenly
        // by area (two thirds of the whole on average): about half as many again
        assert!((49..=52).contains(&steady), "{steady}");
        let ratio = by_chance as f32 / steady as f32;
        assert!((1.25..1.8).contains(&ratio), "{by_chance} against {steady}");
    }

    #[test]
    fn chance_sizes_spread_evenly_by_area() {
        // measured (the stars at a minimum of 44 %, the plain pen from nothing): the dabs' sizes
        // spread evenly by their area, so their widths' middle sits at the root of the areas' middle
        let mut s = flat(40.0);
        s.stroke.gap = Gap::Fixed;
        s.stroke.interval = 200.0;
        s.size_effector = Effector::random(0.44);
        let dabs = line(&mut engine(&s), 0.0, 40_000.0, 0.0, 5.0, 4000.0, 1.0);
        let mut w: Vec<f32> = dabs.iter().map(|d| d.radius * 2.0 / 40.0).collect();
        w.sort_by(f32::total_cmp);
        assert!(w.len() > 200, "{}", w.len());
        let q = |k: f32| w[((w.len() - 1) as f32 * k) as usize];
        // evenly by area: 0.524, 0.773, 0.959 at 10, 50 and 90 % (by width it would be 0.496, 0.72, 0.944)
        for (k, want) in [(0.1, 0.524), (0.5, 0.773), (0.9, 0.959)] {
            assert!((q(k) - want).abs() < 0.03, "{k}: {} against {want}", q(k));
        }
        assert!(w[0] >= 0.44 - 1e-3 && w[w.len() - 1] <= 1.0 + 1e-3);
    }

    #[test]
    fn a_sprays_chance_spreads_its_size_evenly_by_width() {
        // measured (the stipple, its spray's size by chance from nothing): its particles thicker
        // towards the line's middle, as sprays of every width alike lay them
        let mut s = flat(40.0);
        s.stroke.gap = Gap::Fixed;
        s.stroke.interval = 200.0;
        s.spray.on = true;
        s.spray.density = 1.0;
        s.spray.size = Length::px(4.0);
        s.spray.bias = -100.0;
        s.size_effector = Effector::random(0.0);
        let dabs = line(&mut engine(&s), 0.0, 8000.0, 0.0, 5.0, 4000.0, 1.0);
        let mut w: Vec<f32> = dabs.iter().filter_map(|d| d.spray).map(|d| d.radius).collect();
        assert!(w.len() > 300, "{}", w.len());
        // (the disc keeps the size without its chance for the paint) the particles' distance out
        let mut out: Vec<f32> = dabs.iter().filter_map(|d| d.spray.map(|c| (d.x - c.x).hypot(d.y - c.y))).collect();
        out.sort_by(f32::total_cmp);
        w.sort_by(f32::total_cmp);
        let q = |v: &[f32], k: f32| v[((v.len() - 1) as f32 * k) as usize];
        // on the rim of sizes spread by width: the middle at half the whole (by area: 0.71)
        let half = q(&out, 0.5) / 20.0;
        assert!((half - 0.5).abs() < 0.06, "{half}");
        assert!((q(&w, 0.5) - 20.0).abs() < 1e-3, "the paint's disc keeps the whole size");
    }

    #[test]
    fn a_linked_particle_keeps_its_size_as_the_pressure_falls_but_follows_the_speed() {
        // measured: the stipple's lone marks 18 x 5 px at a quarter pressure (its size's pressure
        // left out), the leaves' band at half pressure nearly as tall as at full; the bleeding ink's
        // band 0.87 as wide at 1000 px a second (its size's speed kept)
        let particle = |pressure: f32, speed: f32, velocity_on: bool| {
            let mut s = flat(40.0);
            s.spray.on = true;
            s.spray.size_linked = true;
            s.spray.density = 2.0;
            s.spray.size = Length::px(20.0);
            s.size_effector = Effector::pressure(0.2);
            if velocity_on {
                s.size_effector.on |= crate::dynamics::VELOCITY;
            }
            let dabs = line(&mut engine(&s), 0.0, 300.0, 0.0, 4.0, speed, pressure);
            // a particle from the middle of the line (the speed settled)
            dabs.get(dabs.len() / 2).map_or(0.0, |d| d.radius)
        };
        assert!((particle(0.25, 100.0, false) - particle(1.0, 100.0, false)).abs() < 1e-3);
        assert!((particle(1.0, 100.0, false) - 10.0).abs() < 1e-3);
        let slow = particle(1.0, 10.0, true);
        let fast = particle(1.0, 1000.0, true);
        assert!(fast < slow * 0.95, "{fast} against {slow}");
    }

    #[test]
    fn the_gap_after_a_dab_follows_that_dabs_size() {
        // measured (the stars): each gap 1.57 times the star laid before it, not the one after
        let mut s = flat(40.0);
        s.stroke.gap = Gap::Fixed;
        s.stroke.interval = 150.0;
        s.size_effector = Effector::random(0.3);
        let dabs = line(&mut engine(&s), 0.0, 3000.0, 0.0, 5.0, 1000.0, 1.0);
        assert!(dabs.len() > 20, "{}", dabs.len());
        for w in dabs.windows(2) {
            if let [a, b] = w {
                let gap = b.x - a.x;
                // the gap is 1.5 sizes of the dab before it (to the path's sample spacing)
                assert!((gap - 3.0 * a.radius).abs() < 5.5, "gap {gap} after a dab of {}", 2.0 * a.radius);
            }
        }
    }

    #[test]
    fn a_tip_turned_with_the_line_lies_along_it_from_the_first_dab() {
        let mut s = flat(10.0);
        s.tip.direction = Direction { angle: 0.0, sources: direction::BASE | direction::LINE, random: 0.0 };
        let mut e = engine(&s);
        // nothing yet where the pen comes down: the line has no way there
        assert!(e.add(Sample::new(0.0, 0.0, 1.0, 0.0)).is_empty());
        let mut dabs = Vec::new();
        for i in 1..10 {
            dabs.extend(e.add(Sample::new(0.0, i as f32 * 5.0, 1.0, f64::from(i) * 0.01)));
        }
        let down = std::f32::consts::FRAC_PI_2;
        assert!((dabs[0].x, dabs[0].y) == (0.0, 0.0) && dabs.iter().all(|d| (d.angle - down).abs() < 1e-3));
        // a tap lays its one dab as the tip is set, shown while the pen is down
        let mut e = engine(&s);
        assert!(e.add(Sample::new(0.0, 0.0, 1.0, 0.0)).is_empty());
        assert_eq!(e.tail().iter().map(|d| d.angle).collect::<Vec<_>>(), [0.0]);
        let end = e.finish();
        assert_eq!(end.redo.unwrap_or(end.more).iter().map(|d| d.angle).collect::<Vec<_>>(), [0.0]);
    }

    #[test]
    fn the_pens_lean_goes_the_short_way_round() {
        let mut s = flat(10.0);
        s.tip.direction = Direction { angle: 0.0, sources: direction::BASE | direction::PEN_DIRECTION, random: 0.0 };
        let mut e = engine(&s);
        // leaning just past straight down, one sample either side of the half turn
        let mut dabs = e.add(Sample { azimuth: 3.0, ..Sample::new(0.0, 0.0, 1.0, 0.0) });
        dabs.extend(e.add(Sample { azimuth: -3.0, ..Sample::new(30.0, 0.0, 1.0, 0.01) }));
        dabs.extend(e.tail());
        assert!(dabs.len() > 10);
        assert!(dabs.iter().all(|d| d.angle.cos() < -0.98), "{:?}", dabs.iter().map(|d| d.angle).collect::<Vec<_>>());
    }

    #[test]
    fn a_thin_tips_dabs_lie_close_enough_to_hold_together_and_others_as_a_round_ones() {
        let gap = |thickness: f32, gap: Gap, edge: AntiAliasing| {
            let mut s = flat(50.0);
            s.tip.thickness = thickness;
            s.stroke.gap = gap;
            s.stroke.interval = 10.0;
            s.anti_aliasing = edge;
            let dabs = whole_line(&mut engine(&s), 0.0, 100.0, 0.0, 100.0, 1000.0, 1.0);
            dabs[1].x - dabs[0].x
        };
        let close = |a: f32, b: f32| assert!((a - b).abs() < 0.01, "{a}, not {b}");
        // 8 % of a round one, 4 px, and of one 0.59 thick (measured: the pencils' lines); half the
        // narrow side of thinner ones, never under a pixel
        close(gap(100.0, Gap::Normal, AntiAliasing::Middle), 4.0);
        close(gap(59.0, Gap::Normal, AntiAliasing::Middle), 4.0);
        close(gap(10.0, Gap::Normal, AntiAliasing::Middle), 2.5);
        close(gap(5.0, Gap::Normal, AntiAliasing::None), 1.25);
        close(gap(1.0, Gap::Normal, AntiAliasing::Middle), 1.0);
        // a fixed gap stays as set
        close(gap(5.0, Gap::Fixed, AntiAliasing::Middle), 5.0);
    }

    #[test]
    fn a_small_tip_is_never_squashed_under_two_pixels() {
        let thickness = |size: f32, set: f32| {
            let mut s = flat(size);
            s.tip.thickness = set;
            engine(&s).add(Sample::new(0.0, 0.0, 1.0, 0.0))[0].thickness
        };
        assert!((thickness(10.0, 1.0) - 0.2).abs() < 1e-4);
        assert!((thickness(200.0, 5.0) - 0.05).abs() < 1e-4);
        assert!((thickness(1.0, 5.0) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_sprays_particles_each_take_their_own_chance_of_density_opacity_and_colour() {
        let mut s = flat(200.0);
        s.spray.on = true;
        s.spray.size = Length::px(8.0);
        s.spray.density = 16.0;
        s.tip.flow_effector = Effector::random(0.0);
        s.ink.opacity_effector = Effector::random(0.0);
        s.jitter.per_dab = true;
        s.jitter.hue = 180.0;
        let mut e = StrokeEngine::new(&s, Rgba::from_rgb_hex(0xFF0000), Rgba::WHITE, 1.0, 3);
        let dabs = e.add(Sample::new(500.0, 500.0, 1.0, 0.0));
        assert_eq!(dabs.len(), 16);
        let spread = |f: &dyn Fn(&Dab) -> f32| {
            let v: Vec<f32> = dabs.iter().map(f).collect();
            v.iter().copied().fold(0.0, f32::max) - v.iter().copied().fold(1.0, f32::min)
        };
        assert!(spread(&|d| d.flow) > 0.5 && spread(&|d| d.opacity) > 0.5);
        assert!(spread(&|d| d.colour.to_hsv().0 / 360.0) > 0.3);
    }

    #[test]
    fn colours_change_within_what_there_is_and_greys_stay_grey() {
        let shades = |hex: u32| {
            let mut s = flat(10.0);
            s.jitter.per_dab = true;
            s.jitter.luminosity = 60.0;
            s.jitter.luminosity_effector = Effector::random(-1.0);
            s.jitter.saturation = 60.0;
            s.jitter.saturation_effector = Effector::random(-1.0);
            let mut e = StrokeEngine::new(&s, Rgba::from_rgb_hex(hex), Rgba::WHITE, 1.0, 3);
            let dabs = line(&mut e, 0.0, 400.0, 0.0, 5.0, 1000.0, 1.0);
            dabs.iter().map(|d| d.colour.to_hsv()).collect::<Vec<_>>()
        };
        // near black: changes that would run under it aren't laid as black, they spread over what is
        // left (a third of them or more would pile up there)
        let dark = shades(0x1A0D0D);
        assert!(dark.len() > 100);
        let black = dark.iter().filter(|(_, _, v)| *v < 0.01).count();
        assert!(black * 10 < dark.len(), "{black} of {}", dark.len());
        assert!(dark.iter().any(|(_, _, v)| *v > 0.5));
        assert!(shades(0x808080).iter().all(|(_, s, _)| *s < 0.01));
    }

    #[test]
    fn a_stroke_along_a_curved_ruler_keeps_to_its_curve_between_samples() {
        let centre = Vec2::new(300.0, 300.0);
        let ring = Ruler::Ellipse { centre, radii: Vec2::new(200.0, 200.0), angle: 0.0 };
        // a quick stroke: a sample every 20 degrees, 70 px apart
        let mut e = engine(&flat(8.0));
        e.along(&ring);
        let mut dabs = Vec::new();
        for k in 0..=9 {
            let a = (k as f32 * 20.0).to_radians();
            let (x, y) = (300.0 + 200.0 * a.cos(), 300.0 + 200.0 * a.sin());
            dabs.extend(e.add(Sample::new(x, y, 1.0, f64::from(k) * 0.01)));
        }
        dabs.extend(e.tail());
        let off = dabs.iter().map(|d| (Vec2::new(d.x, d.y).distance(centre) - 200.0).abs()).fold(0.0, f32::max);
        // (joined straight it would cut 3 px inside)
        assert!(dabs.len() > 300 && off < 0.5, "{off}");
        // round a corner it turns sharply, on the ruler all the way
        let square = Ruler::Polygon { centre, radii: Vec2::new(100.0, 100.0), angle: 0.0, corners: 4, rect: true };
        let mut e = engine(&flat(8.0));
        e.along(&square);
        let mut dabs = Vec::new();
        for (k, (x, y)) in
            [(200.0, 260.0), (200.0, 230.0), (200.0, 200.0), (230.0, 200.0), (260.0, 200.0)].iter().enumerate()
        {
            dabs.extend(e.add(Sample::new(*x, *y, 1.0, k as f64 * 0.01)));
        }
        dabs.extend(e.tail());
        assert!(dabs.iter().all(|d| (d.x - 200.0).abs().min((d.y - 200.0).abs()) < 0.01));
    }

    #[test]
    fn colour_jitter_changes_each_dab_and_the_stroke() {
        let mut s = flat(10.0);
        s.jitter.per_dab = true;
        s.jitter.hue = 60.0;
        let mut e = StrokeEngine::new(&s, Rgba::from_rgb_hex(0xFF0000), Rgba::WHITE, 1.0, 3);
        let colours: Vec<u32> =
            line(&mut e, 0.0, 100.0, 0.0, 5.0, 1000.0, 1.0).iter().map(|d| d.colour.rgb_hex()).collect();
        assert!(colours.iter().any(|c| *c != 0xFF0000));
        // never past the hue's reach: red stays between magenta and yellow
        assert!(colours.iter().all(|c| c & 0xFF0000 == 0xFF0000), "{colours:X?}");
        // blending with the sub colour
        let mut s = flat(10.0);
        s.jitter.per_dab = true;
        s.jitter.sub_colour = 100.0;
        let d = StrokeEngine::new(&s, Rgba::BLACK, Rgba::WHITE, 1.0, 3).add(Sample::new(0.0, 0.0, 1.0, 0.0))[0];
        assert_eq!(d.colour.rgb_hex(), 0xFFFFFF);
        // per stroke: one change for the whole stroke
        let mut s = flat(10.0);
        s.jitter.per_stroke = true;
        s.jitter.stroke_luminosity = 50.0;
        let mut e = StrokeEngine::new(&s, Rgba::from_rgb_hex(0x808080), Rgba::WHITE, 1.0, 9);
        let colours: Vec<u32> =
            line(&mut e, 0.0, 50.0, 0.0, 5.0, 1000.0, 1.0).iter().map(|d| d.colour.rgb_hex()).collect();
        assert!(colours.windows(2).all(|w| w[0] == w[1]) && colours[0] != 0x808080);
    }

    #[test]
    fn the_same_seed_lays_the_same_dabs() {
        let mut s = flat(20.0);
        s.size_effector = Effector { on: RANDOM, random_min: 0.2, ..Effector::off() };
        let run = |seed| {
            let mut e = StrokeEngine::new(&s, Rgba::BLACK, Rgba::WHITE, 1.0, seed);
            line(&mut e, 0.0, 100.0, 0.0, 3.0, 1000.0, 1.0)
        };
        assert_eq!(run(5), run(5));
        assert!(run(5) != run(6));
    }

    #[test]
    fn the_taper_carries_on_only_a_sudden_fall_before_the_lift() {
        let mut s = flat(10.0);
        s.correction.taper = 10.0;
        s.size_effector = Effector::pressure(0.0);
        let reach_of = |s: &BrushSettings, pressures: &dyn Fn(usize) -> f32| {
            let mut e = engine(s);
            for i in 0..=20 {
                e.add(Sample::new(i as f32 * 2.0, 0.0, pressures(i), f64::from(i as u32) * 0.01));
            }
            let end = e.finish();
            (end.more.iter().map(|d| d.x).fold(0.0f32, f32::max), end.more.last().map(|d| d.radius))
        };
        // measured: held to the lift, falling slowly to half, falling to nothing: no tail
        assert!(reach_of(&s, &|_| 1.0).0 <= 40.0 + 1e-3);
        assert!(reach_of(&s, &|i| if i < 10 { 1.0 } else { 1.0 - (i - 10) as f32 * 0.05 }).0 <= 40.0 + 1e-3);
        assert!(reach_of(&s, &|i| if i < 10 { 1.0 } else { 1.0 - (i - 10) as f32 * 0.1 }).0 <= 40.0 + 1e-3);
        // a sudden fall in the last moment before the lift carries the line on, thinning
        let (reach, last) = reach_of(&s, &|i| if i < 19 { 1.0 } else { 1.0 - (i - 18) as f32 * 0.3 });
        assert!(reach > 41.0, "{reach}");
        assert!(last.is_some_and(|r| r < 1.0));
        // taper 0: none
        s.correction.taper = 0.0;
        let mut e = engine(&s);
        line(&mut e, 0.0, 40.0, 0.0, 2.0, 1000.0, 1.0);
        assert!(taper_tail(e.path(), 0.0, 10.0).is_empty());
    }

    /// The size factors along a 1200 px stroke of a 30 px pen at `speed` with starting and ending
    /// on the size (minimum 0), each dab's x and size.
    fn start_end_sizes(kind: InOutKind, by_speed: bool, speed: f32) -> Vec<(f32, f32)> {
        let mut s = flat(30.0);
        s.start_end.set_target(crate::subtool::target::SIZE, true, 0.0);
        s.start_end.kind = kind;
        (s.start_end.start, s.start_end.end, s.start_end.by_speed) = (true, true, by_speed);
        s.start_end.start_length = Length::px(200.0);
        s.start_end.end_length = Length::px(200.0);
        let mut e = engine(&s);
        let mut dabs = Vec::new();
        let n = (1200.0 / speed * 200.0) as usize;
        for i in 0..=n {
            let x = 1200.0 * i as f32 / n as f32;
            dabs.extend(e.add(Sample::new(x, 0.0, 1.0, f64::from(i as f32 / 200.0))));
        }
        let end = e.finish();
        let all = end.redo.unwrap_or_else(|| {
            dabs.extend(end.more);
            dabs
        });
        all.iter().map(|d| (d.x, d.radius * 2.0 / 30.0)).collect()
    }

    fn size_at(sizes: &[(f32, f32)], x: f32) -> f32 {
        sizes.iter().min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs())).map_or(0.0, |p| p.1)
    }

    #[test]
    fn starting_and_ending_rise_along_a_quarter_sine_and_shorten_on_slow_strokes() {
        // measured: 200 px starts and ends follow sin(pi/2 d/200) within a few hundredths
        let s = start_end_sizes(InOutKind::Length, false, 400.0);
        for (d, want) in [(30.0, 0.233), (90.0, 0.649), (150.0, 0.924)] {
            let start = size_at(&s, d);
            let end = size_at(&s, 1200.0 - d);
            assert!((start - want).abs() < 0.04 && (end - want).abs() < 0.04, "{d}: {start} {end} (measured {want})");
        }
        assert!((size_at(&s, 600.0) - 1.0).abs() < 1e-3);
        // a fade falls straight to the minimum (measured over 300 px: evenly)
        let f = start_end_sizes(InOutKind::Fade, false, 400.0);
        let (a, b) = (size_at(&f, 50.0), size_at(&f, 150.0));
        assert!((a - 0.75).abs() < 0.04 && (b - 0.25).abs() < 0.04, "{a} {b}");
        // by speed: none at 200 px/s, about 17 px at 600 and 56 px at 1500 (measured)
        let slow = start_end_sizes(InOutKind::Length, true, 200.0);
        assert!(size_at(&slow, 10.0) > 0.99, "{:?}", &slow[..slow.len().min(12)]);
        let fast = start_end_sizes(InOutKind::Length, true, 1500.0);
        let at10 = size_at(&fast, 10.0);
        assert!(at10 > 0.2 && at10 < 0.4, "{at10} (measured 0.28)");
        assert!(size_at(&fast, 80.0) > 0.99);
    }

    #[test]
    fn post_correction_keeps_small_wobbles_at_low_strength_and_takes_them_out_higher() {
        // measured: a 4.5 px wobble every 40 px kept (96 %) at strength 5, gone at 20
        let wobble = |strength: f32| -> f32 {
            let mut s = flat(4.0);
            s.correction.post = true;
            s.correction.post_strength = strength;
            s.correction.post_by_speed = false;
            s.correction.post_by_scale = false;
            let mut e = engine(&s);
            for i in 0..=800 {
                let x = i as f32 * 1.5;
                e.add(Sample::new(x, 4.5 * (std::f32::consts::TAU * x / 40.0).sin(), 1.0, f64::from(i) * 0.005));
            }
            let redo = e.finish().redo.expect("post correction redoes the stroke");
            let mid: Vec<f32> = redo.iter().filter(|d| d.x > 200.0 && d.x < 1000.0).map(|d| d.y).collect();
            let (lo, hi) = mid.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &y| (lo.min(y), hi.max(y)));
            (hi - lo) / 2.0
        };
        let (five, twenty) = (wobble(5.0), wobble(20.0));
        assert!(five > 3.5, "{five}");
        assert!(twenty < 1.2, "{twenty}");
    }

    #[test]
    fn post_correction_smooths_the_stroke_after_it_ends() {
        let mut s = flat(4.0);
        s.correction.post = true;
        s.correction.post_strength = 40.0;
        s.correction.post_by_speed = false;
        s.correction.post_by_scale = false;
        let mut e = engine(&s);
        // a wobbly line
        for i in 0..=100 {
            let y = if i % 2 == 0 { 3.0 } else { -3.0 };
            e.add(Sample::new(i as f32 * 2.0, y, 1.0, f64::from(i) * 0.01));
        }
        let redo = e.finish().redo.expect("post correction redoes the stroke");
        let mid: Vec<&Dab> = redo.iter().filter(|d| d.x > 30.0 && d.x < 170.0).collect();
        // the zigzag goes: the middle runs straight (where between its sides it lies is the
        // simplified line's)
        let (lo, hi) = mid.iter().fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d.y), hi.max(d.y)));
        assert!(hi - lo < 1.0, "{:?}", mid.iter().map(|d| d.y).collect::<Vec<_>>());
        // its ends stay put
        assert!(redo.first().unwrap().x < 1.0 && redo.last().unwrap().x > 199.0);
        // the Bézier option too
        s.correction.post_bezier = true;
        let mut e = engine(&s);
        for i in 0..=100 {
            e.add(Sample::new(i as f32 * 2.0, if i % 2 == 0 { 3.0 } else { -3.0 }, 1.0, f64::from(i) * 0.01));
        }
        let ys: Vec<f32> = e.finish().redo.unwrap().iter().filter(|d| d.x > 30.0 && d.x < 170.0).map(|d| d.y).collect();
        let (lo, hi) = ys.iter().fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(*y), hi.max(*y)));
        assert!(hi - lo < 1.0, "{ys:?}");
    }

    #[test]
    fn continuous_spraying_lays_dabs_while_the_pen_stays_still() {
        let mut s = flat(10.0);
        s.stroke.continuous = true;
        let mut e = engine(&s);
        e.add(Sample::new(5.0, 5.0, 1.0, 0.0));
        // measured: with no samples, about one every 200 ms
        let held = e.tick(1.0);
        assert_eq!(held.len(), 5);
        assert!(held.iter().all(|d| d.x == 5.0 && d.y == 5.0));
        // each sample standing still lays one, however fast they come (20 samples: 20 dabs)
        let mut e = engine(&s);
        e.add(Sample::new(5.0, 5.0, 1.0, 0.0));
        let n: usize = (1..=20).map(|k| e.add(Sample::new(5.0, 5.0, 1.0, f64::from(k) * 0.005)).len()).sum();
        assert_eq!(n, 20);
        s.stroke.continuous = false;
        let mut e = engine(&s);
        e.add(Sample::new(5.0, 5.0, 1.0, 0.0));
        assert!(e.tick(1.0).is_empty());
    }

    #[test]
    fn continuous_spraying_lays_a_dab_each_sample_the_gap_lays_none_for() {
        // a 300 px tip with a wide gap (36 px) drawn at 1000 px a second, a sample every 5 px
        let count = |continuous: bool, size: f32| {
            let mut s = flat(size);
            s.stroke.gap = Gap::Wide;
            s.stroke.continuous = continuous;
            let mut e = engine(&s);
            let mut n = 0;
            for k in 0..=200 {
                n += e.add(Sample::new(100.0 + 5.0 * k as f32, 100.0, 1.0, f64::from(k) / 200.0)).len();
            }
            n
        };
        // the gap alone: a dab every 36 px; continuous: one each sample (fitted: the splatter wash's
        // band continuous at 300 px as measured, its clouds spaced apart by the gap alone)
        let (gapped, sprayed) = (count(false, 300.0), count(true, 300.0));
        assert!((26..=30).contains(&gapped), "{gapped}");
        assert!(sprayed >= 200, "{sprayed}");
        // where the gap lays a dab every sample or more already, nothing changes
        assert_eq!(count(true, 20.0), count(false, 20.0));
    }

    #[test]
    fn the_intervals_chance_leaves_the_density_by_gap_alone() {
        // a random interval: the gap actually laid leaves the chance out (measured), so the density
        // adjusted by the gap does too (fitted: the clouds' lines at 40 px)
        let mut s = flat(40.0);
        s.tip.adjust_flow_by_gap = true;
        s.stroke.gap = Gap::Fixed;
        s.stroke.interval = 20.0;
        let steady = engine(&s).add(Sample::new(0.0, 0.0, 1.0, 0.0))[0].flow;
        s.stroke.interval_effector = Effector::random(0.0);
        let mut e = engine(&s);
        let mut flows = e.add(Sample::new(0.0, 0.0, 1.0, 0.0));
        for k in 1..100 {
            flows.extend(e.add(Sample::new(k as f32 * 3.0, 0.0, 1.0, f64::from(k) * 0.005)));
        }
        assert!((steady - 0.6).abs() < 1e-4, "{steady}");
        assert!(flows.len() > 10 && flows.iter().all(|d| (d.flow - steady).abs() < 1e-4));
    }

    #[test]
    fn the_sprays_deviation_and_linked_particles_as_measured() {
        let spray_at = |bias: f32| {
            let mut s = flat(200.0);
            s.spray.on = true;
            s.spray.size = Length::px(8.0);
            s.spray.density = 16.0;
            s.spray.bias = bias;
            // the pen held still with continuous spraying: a dab a sample, all round one point
            s.stroke.continuous = true;
            let mut e = engine(&s);
            let mut dabs = e.add(Sample::new(500.0, 500.0, 1.0, 0.0));
            for k in 1..40 {
                dabs.extend(e.add(Sample::new(500.0, 500.0, 1.0, f64::from(k) * 0.01)));
            }
            dabs.iter().map(|d| ((d.x - 500.0).hypot(d.y - 500.0) / 100.0, d.radius)).collect::<Vec<_>>()
        };
        // measured: -100 puts every particle on the rim
        let rim = spray_at(-100.0);
        assert!(!rim.is_empty() && rim.iter().all(|(r, _)| (r - 1.0).abs() < 0.01));
        // +100 packs them in, thinning evenly to the rim (a third of the way out on average; the dozen
        // particles measured lay at 0.25), 0 spreads them over the disc (0.67, measured)
        let mean = |v: &[(f32, f32)]| v.iter().map(|(r, _)| r).sum::<f32>() / v.len() as f32;
        assert!((mean(&spray_at(100.0)) - 0.333).abs() < 0.04, "{}", mean(&spray_at(100.0)));
        assert!((mean(&spray_at(0.0)) - 0.667).abs() < 0.06);
        // a linked particle size is its pixels at the brush's set size (measured: 5 px at 200)
        let mut s = flat(200.0);
        s.spray.on = true;
        s.spray.size = Length::px(5.0);
        s.spray.size_linked = true;
        let mut e = engine(&s);
        let d = e.add(Sample::new(500.0, 500.0, 1.0, 0.0));
        assert!(d.iter().all(|d| (d.radius - 2.5).abs() < 1e-3), "{:?}", d.first().map(|d| d.radius));
    }

    #[test]
    fn the_second_brush_lays_its_own_dabs() {
        let mut s = flat(20.0);
        s.dual.on = true;
        s.dual.size_linked = true;
        s.dual.size = Length::px(10.0);
        s.dual.stroke.gap = Gap::Wide;
        let mut e = engine(&s);
        let dabs = whole_line(&mut e, 0.0, 100.0, 0.0, 100.0, 1000.0, 1.0);
        let (dual, main): (Vec<Dab>, Vec<Dab>) = dabs.into_iter().partition(|d| d.dual);
        assert_eq!(main.len(), 63);
        // 10 px dabs (its own pixels at the main's set size) every 1.2 px (the wide gap)
        assert!((dual[0].radius - 5.0).abs() < 1e-4);
        assert_eq!(dual.len(), 84);
        // linked: the main's size halved halves it (measured: they keep their pixels together)
        let mut half = s.clone();
        half.set_size_px(10.0);
        assert!((half.dual.size.pixels() - 5.0).abs() < 1e-4);
        // the main dabs carry the opacity; the second's are masks
        assert!(dual.iter().all(|d| d.opacity == 1.0));
    }

    #[test]
    fn a_ribbon_lays_its_picture_end_to_end_along_the_line() {
        // a picture three times as wide as it is tall
        let wide = |name: &str, paint: u8| {
            let px = [0, 0, 0, paint].repeat(96 * 32);
            crate::materials::add_tip_picture(crate::materials::TipPicture::from_rgba(96, 32, &px), name).unwrap()
        };
        let (one, other) = (wide("One", 255), wide("Other", 254));
        let mut s = flat(20.0);
        s.tip.pictures = vec![one, other];
        s.tip.direction.angle = 90.0;
        s.stroke.ribbon = true;
        s.stroke.gap = Gap::Fixed;
        s.stroke.interval = 95.0;
        let laid = |s: &BrushSettings| {
            let dabs = line(&mut engine(s), 0.0, 200.0, 0.0, 2.0, 1000.0, 1.0);
            dabs.iter().map(|d| (*d, d.ribbon.unwrap())).collect::<Vec<_>>()
        };
        let pieces = laid(&s);
        // each starts where the last ended, whatever the gap says
        for w in pieces.windows(2) {
            let ((a, _), (b, p)) = (w[0], w[1]);
            assert!((b.x + p.start.0 - a.x).abs() < 1e-3 && p.start.0 < 0.0, "{} {p:?}", b.x);
        }
        assert!(pieces[0].0.x + pieces[0].1.start.0 < 0.01 && pieces.last().unwrap().0.x > 190.0);
        // the size is the strip's width, its picture as long as it is wide for its height: 60 px each,
        // one after the other
        assert!(pieces.iter().all(|(_, p)| p.halves == (10.0, 10.0) && p.turns == 1));
        let ends: Vec<(f32, u16)> =
            pieces.iter().filter(|(_, p)| p.along.1 >= 1.0).map(|(d, _)| (d.x, d.picture.unwrap())).collect();
        assert_eq!(ends.len(), 3, "{ends:?}");
        for ((x, id), (at, picture)) in ends.iter().zip([(60.0, one), (120.0, other), (180.0, one)]) {
            assert!((x - at).abs() < 0.3 && *id == picture, "{ends:?}");
        }
        // with its height along the line: a third of the size each
        let count = |s: &BrushSettings| laid(s).iter().filter(|(_, p)| p.along.1 >= 1.0).count();
        s.tip.direction.angle = 1.0;
        assert!((29..=30).contains(&count(&s)), "{}", count(&s));
        // the thickness makes the strip narrower, or (up and down) the pictures shorter
        s.tip.direction.angle = 90.0;
        s.tip.thickness = 50.0;
        s.tip.vertical = false;
        assert!(laid(&s).iter().all(|(_, p)| p.halves == (5.0, 5.0)) && count(&s) == 3);
        s.tip.vertical = true;
        assert!(laid(&s).iter().all(|(_, p)| p.halves == (10.0, 10.0)) && count(&s) == 6);
        // a round tip has no ribbon
        let mut round = flat(20.0);
        round.stroke.ribbon = true;
        assert!(engine(&round).add(Sample::new(0.0, 0.0, 1.0, 0.0))[0].ribbon.is_none());
    }

    #[test]
    fn a_ribbons_picture_runs_on_as_the_pen_presses_harder() {
        let mut s = flat(40.0);
        s.tip.pictures = vec![crate::materials::tip::WAVE];
        s.size_effector = Effector::pressure(0.2);
        s.stroke.ribbon = true;
        let mut e = engine(&s);
        let mut dabs = Vec::new();
        for k in 0..=200 {
            let f = k as f32 / 200.0;
            dabs.extend(e.add(Sample::new(1000.0 + f * 400.0, 0.0, f, f64::from(f) * 0.5)));
        }
        // from one piece to the next it goes on where it was, never back or over a part of itself
        let pieces: Vec<Strip> = dabs.iter().filter_map(|d| d.ribbon).collect();
        // (one each 4 px, and one more where each picture ends)
        assert!((95..115).contains(&pieces.len()), "{}", pieces.len());
        for w in pieces.windows(2) {
            let starts = if w[0].along.1 >= 1.0 { 0.0 } else { w[0].along.1 };
            assert_eq!(w[1].along.0, starts);
            assert!(w[1].along.1 > w[1].along.0 && w[1].halves.0 == w[0].halves.1);
        }
        // as much of it in each as its size there makes the piece's length of
        let (across, down) = crate::materials::tip_image(crate::materials::tip::WAVE).unwrap().fills().shares();
        for p in &pieces {
            let long = p.start.0.hypot(p.start.1);
            let read = (p.along.1 - p.along.0) * p.halves.1 * 2.0 * down / across;
            assert!((read - long).abs() < 0.06 * long + 0.01, "{read} of the picture in {long}: {p:?}");
        }
    }

    #[test]
    fn bad_samples_lay_nothing() {
        let mut e = engine(&flat(10.0));
        assert!(e.add(Sample::new(f32::NAN, 0.0, 1.0, 0.0)).is_empty());
        assert!(e.add(Sample { tilt: f32::NAN, ..Sample::new(1.0, 1.0, 2.0, 0.0) }).len() == 1);
        let end = e.finish();
        assert!(end.more.is_empty() && end.redo.is_none() && end.path.len() == 1);
    }

    /// Samples along `at` (seconds to a point) for `long` seconds, `hz` a second.
    fn samples(at: Way, long: f64, hz: f64) -> Vec<Sample> {
        (0..=(long * hz) as usize)
            .map(|i| {
                let (x, y) = at(i as f64 / hz);
                Sample::new(x as f32, y as f32, 1.0, i as f64 / hz)
            })
            .collect()
    }

    fn drawn(mut e: StrokeEngine, samples: &[Sample]) -> (Vec<Dab>, Vec<PathPoint>) {
        let mut dabs: Vec<Dab> = samples.iter().flat_map(|s| e.add(*s)).collect();
        let end = e.finish();
        dabs.extend(end.more);
        (dabs, end.path)
    }

    /// The samples joined straight, as strokes were laid before.
    fn joined(s: &BrushSettings) -> StrokeEngine {
        let mut e = engine(s);
        e.straight();
        e
    }

    /// A circle of 100 px round (300, 300) at 1200 px a second.
    fn circle(t: f64) -> (f64, f64) {
        let a = t * 12.0;
        (300.0 + 100.0 * a.cos(), 300.0 + 100.0 * a.sin())
    }

    /// An S 80 px either side, a wave every 400 px, at about 1000 px a second.
    fn ess(t: f64) -> (f64, f64) {
        let x = t * 600.0;
        (x, 80.0 * (x / 400.0 * std::f64::consts::TAU).sin())
    }

    /// Where a pen is at a time, seconds.
    type Way<'a> = &'a dyn Fn(f64) -> (f64, f64);

    /// The greatest distance of any dab from the way `at` runs over `long` seconds.
    fn furthest(dabs: &[Dab], at: Way, long: f64) -> f64 {
        let n = (long * 20_000.0) as usize;
        let way: Vec<(f64, f64)> = (0..=n).map(|i| at(i as f64 / 20_000.0)).collect();
        dabs.iter()
            .map(|d| way.iter().map(|(x, y)| (x - f64::from(d.x)).hypot(y - f64::from(d.y))).fold(f64::MAX, f64::min))
            .fold(0.0, f64::max)
    }

    #[test]
    fn a_quick_stroke_runs_along_the_curve_its_samples_lie_on() {
        // samples a second, the most the line may be off, the least it was joined straight
        let cases: [(&str, Way, f64, f64, f64, f64); 6] = [
            ("circle", &circle, 0.5, 240.0, 0.06, 0.02),
            ("circle", &circle, 0.5, 60.0, 0.1, 0.45),
            ("circle", &circle, 0.5, 30.0, 0.2, 1.8),
            ("S", &ess, 0.6667, 240.0, 0.06, 0.02),
            ("S", &ess, 0.6667, 60.0, 0.1, 0.2),
            ("S", &ess, 0.6667, 30.0, 0.2, 0.9),
        ];
        let s = flat(4.0);
        for (name, at, long, hz, most, least) in cases {
            let samples = samples(at, long, hz);
            let was = furthest(&drawn(joined(&s), &samples).0, at, long);
            let is = furthest(&drawn(engine(&s), &samples).0, at, long);
            println!("{name} at {hz} samples a second: {was:.3} px off joined straight, {is:.3} px along the curve");
            assert!(was >= least, "{name} {hz}: joined straight only {was} px off");
            assert!(is <= most, "{name} {hz}: {is} px off");
        }
    }

    #[test]
    fn the_line_turns_no_corner_at_its_samples() {
        // the greatest turn from one piece to the next, a circle at 30 samples a second
        let turn = |path: &[PathPoint]| {
            path.windows(3)
                .map(|w| {
                    let a = (w[1].y - w[0].y).atan2(w[1].x - w[0].x);
                    let b = (w[2].y - w[1].y).atan2(w[2].x - w[1].x);
                    let d = (b - a).abs();
                    d.min(std::f32::consts::TAU - d).to_degrees()
                })
                .fold(0.0f32, f32::max)
        };
        // as drawn with a mouse, and as a finger's or pen's stabilized as the pens ship
        let mut six = flat(4.0);
        six.correction.stabilization = 6;
        six.correction.by_speed = true;
        let samples = samples(&circle, 0.5, 30.0);
        for s in [flat(4.0), six] {
            let (was, is) = (turn(&drawn(joined(&s), &samples).1), turn(&drawn(engine(&s), &samples).1));
            println!("greatest corner: {was:.1} degrees joined straight, {is:.1} along the curve");
            assert!(was > 20.0 && is < 8.0, "{was} {is}");
        }
    }

    #[test]
    fn corners_and_stops_do_not_swing_out() {
        let pts = |p: &[(f32, f32)]| -> Vec<Sample> {
            p.iter().enumerate().map(|(i, p)| Sample::new(p.0, p.1, 1.0, i as f64 / 60.0)).collect()
        };
        let s = flat(4.0);
        // a square corner, 20 px a sample
        let (_, path) = drawn(
            engine(&s),
            &pts(&[(0.0, 0.0), (20.0, 0.0), (40.0, 0.0), (60.0, 0.0), (60.0, 20.0), (60.0, 40.0), (60.0, 60.0)]),
        );
        let out = path.iter().map(|p| (p.x - 60.0).max(-p.y)).fold(0.0f32, f32::max);
        println!("a square corner swings out {out:.2} px");
        assert!(out < 1.5, "{out}");
        // a sharp turn back (a W's) comes to its point
        let (_, path) = drawn(engine(&s), &pts(&[(0.0, 0.0), (10.0, 30.0), (20.0, 60.0), (30.0, 30.0), (40.0, 0.0)]));
        assert!(path.iter().all(|p| p.y <= 60.0 + 1e-3 && p.y >= -1e-3), "{path:?}");
        // there and back along one line stays on it
        let (_, path) = drawn(engine(&s), &pts(&[(0.0, 0.0), (30.0, 0.0), (60.0, 0.0), (35.0, 0.0), (5.0, 0.0)]));
        assert!(path.iter().all(|p| p.y == 0.0 && p.x <= 60.0 && p.x >= 0.0));
        // a quick pen stopping dead, with a tremble as it lifts
        let (_, path) =
            drawn(engine(&s), &pts(&[(0.0, 0.0), (30.0, 0.0), (60.0, 0.0), (62.0, 0.0), (62.3, 0.4), (62.3, 0.4)]));
        assert!(path.iter().all(|p| p.x <= 62.31 && p.y > -0.15 && p.y <= 0.41), "{path:?}");
    }

    #[test]
    fn dense_and_straight_strokes_come_out_as_they_did() {
        let mut six = flat(6.0);
        six.correction.stabilization = 6;
        six.correction.by_speed = false;
        // a slow circle, 1.5 px a sample, laid at once with nothing waiting (as the mouse is)
        let slow = samples(&|t| circle(t / 8.0), 4.0, 100.0);
        for s in [flat(6.0), six.clone()] {
            assert_eq!(drawn(joined(&s), &slow).0, drawn(engine(&s), &slow).0);
        }
        let mut e = engine(&flat(6.0));
        for p in &slow {
            e.add(*p);
            assert!(e.tail().is_empty());
        }
        // a quick straight line, 30 px a sample, even and uneven
        for s in [flat(6.0), six] {
            for way in [|t: f64| (t * 1800.0, 50.0), |t: f64| (t * t * 1800.0, 50.0)] {
                let line = samples(&way, 0.5, 60.0);
                let (was, is) = (drawn(joined(&s), &line), drawn(engine(&s), &line));
                assert!(was == is, "{} {}", was.0.len(), is.0.len());
            }
        }
    }

    #[test]
    fn a_quick_stroke_is_shown_up_to_the_pen_and_kept_as_drawn() {
        let mut both = flat(6.0);
        both.correction.stabilization = 6;
        both.dual.on = true;
        for s in [flat(6.0), both] {
            let mut e = engine(&s);
            let mut dabs = Vec::new();
            for p in samples(&circle, 0.5, 60.0) {
                dabs.extend(e.add(p));
                // the tail reaches the pen at every sample: no more behind it than a dab's gap
                let tail = e.tail();
                let at = tail.iter().chain(&dabs).map(|d| (d.x - p.x).hypot(d.y - p.y)).fold(f32::MAX, f32::min);
                assert!(at <= 1.01, "{at} px behind the pen");
            }
            // lifting the pen lays the tail as shown, and a vector layer lays its line again the same
            let tail = e.tail();
            let end = e.finish();
            assert!(!tail.is_empty() && end.redo.is_none());
            assert_eq!(end.more, tail);
            dabs.extend(end.more);
            let (main, sub) = e.colours();
            assert_eq!(dabs, lay_path(&s, &end.path, main, sub, 1.0, e.seed()));
        }
    }

    #[test]
    fn uneven_sample_times_do_not_shake_a_line_stabilized_by_speed() {
        // a circle at 400 px a second, 60 samples a second, their times 2 ms early or late in turn
        let mut s = flat(4.0);
        s.correction.stabilization = 6;
        s.correction.by_speed = true;
        let mut e = engine(&s);
        for (i, p) in samples(&|t| circle(t / 3.0), 2.0, 60.0).into_iter().enumerate() {
            let late = [0.002, -0.001, -0.002, 0.001, 0.002][i % 5];
            e.add(Sample { time: p.time + late, ..p });
        }
        e.finish();
        let r: Vec<f32> = e.points.iter().map(|p| (p.x - 300.0).hypot(p.y - 300.0)).collect();
        let r = &r[20..r.len() - 20];
        let shake = r.windows(3).map(|w| (w[1] - (w[0] + w[2]) / 2.0).abs()).fold(0.0f32, f32::max);
        println!("the smoothed points shake by {shake:.3} px");
        assert!(shake < 0.25, "{shake}");
    }

    #[test]
    fn a_spray_goes_on_where_the_pen_stopped() {
        let mut s = flat(10.0);
        s.stroke.continuous = true;
        // stopped dead 30 px after the last sample: it sprays there, by its samples or by time
        for by_time in [false, true] {
            let mut e = engine(&s);
            for i in 0..=5 {
                e.add(Sample::new(i as f32 * 30.0, 0.0, 1.0, f64::from(i) / 60.0));
            }
            let laid = if by_time { e.tick(2.0) } else { e.add(Sample::new(150.0, 0.0, 1.0, 0.1)) };
            assert_eq!(laid.last().map(|d| d.x), Some(150.0));
        }
    }
}
