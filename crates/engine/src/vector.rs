//! Vector layers: each stroke kept as the path it was laid along (with its sub tool's settings,
//! colours and random seed), the layer's picture drawn again from them whenever they change; and
//! the vector eraser.
//!
//! The vector eraser (the official help, in our words): **touched areas** takes away only the parts
//! of lines under the eraser; **up to intersection** takes away a touched line as far as where it
//! crosses other lines (of this layer, or of every vector layer when "refer all layers" is on),
//! or to its ends; **whole line** takes away every line it touches. On a raster layer a vector
//! eraser erases as any eraser does.

use std::sync::Arc;

use crate::area::{Fence, Held};
use crate::colour::Rgba;
use crate::geom::Vec2;
use crate::paint::StrokePaint;
use crate::raster::Raster;
use crate::stroke::{Dab, PathPoint, lay_path};
use crate::subtool::{AntiAliasing, BrushSettings};

mod inout;
mod kept;
pub use inout::{LineEnds, baked_start_end, kept_with_shares, line_ends, share_at};
pub use kept::{KEPT_SAMPLE, KeptPoint, kept_path, kept_shape};

/// One stroke of a vector layer.
#[derive(Clone, Debug, PartialEq)]
pub struct VectorStroke {
    /// The path its dabs were laid along, canvas pixels.
    pub path: Vec<PathPoint>,
    /// Places along the path (indices into it) made control points by hand.
    pub pins: Vec<usize>,
    /// Control points (path indices) that are corners: the line runs straight into them (one
    /// added by hand starts as a corner, measured); the others are smooth.
    pub corners: Vec<usize>,
    /// Its control points are its ends and its `pins` alone (a simplified line); else also every
    /// turn of its path and a point every few pixels along it, as drawn.
    pub fitted: bool,
    pub settings: Arc<BrushSettings>,
    /// Its colours, its own jitter applied.
    pub colour: Rgba,
    pub sub: Rgba,
    /// Screen pixels a canvas pixel when it was drawn (for sizes set on the screen).
    pub zoom: f32,
    pub seed: u64,
    /// The kind of curve its control points are joined by (a pen's stroke: quadratic).
    pub curve: CurveKind,
    /// The reference layers' lines its paint stops at (its brush set so), as they were when it was drawn:
    /// the layer is drawn again from its lines alone. They move with it.
    pub held: Option<Arc<Held>>,
}

/// The kind of curve a line's control points are joined by, kept with each line (stored as the
/// codes [`CurveKind::code`] gives). The tools make: a pen or brush stroke quadratic; the figure
/// tools' straight lines, polylines, rectangles and polygons straight pieces, their continuous
/// curves and ellipses splines, their curves quadratic, their Bézier curves cubic; Outline
/// Selection and lines traced from pictures splines. Simplify keeps a line's kind (a line of none
/// becomes a spline).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CurveKind {
    /// Straight pieces from control point to control point.
    Polyline,
    /// Quadratic Bézier pieces.
    #[default]
    Quadratic,
    /// Cubic Bézier pieces.
    Cubic,
    /// A spline through the control points.
    Spline,
    /// None of these.
    Plain,
}

impl CurveKind {
    /// Its stored code: 0x10 straight pieces, 0x20 quadratic, 0x40 cubic, 0x80 spline, 0 none.
    pub fn code(self) -> u32 {
        match self {
            CurveKind::Polyline => 0x10,
            CurveKind::Quadratic => 0x20,
            CurveKind::Cubic => 0x40,
            CurveKind::Spline => 0x80,
            CurveKind::Plain => 0,
        }
    }

    /// The kind a stored flags word names (its bits 0x40, 0x20, 0x10 and 0x80 looked at in that
    /// order, as Simplify does; the other bits are not the kind's).
    pub fn from_code(flags: u32) -> CurveKind {
        if flags & 0x40 != 0 {
            CurveKind::Cubic
        } else if flags & 0x20 != 0 {
            CurveKind::Quadratic
        } else if flags & 0x10 != 0 {
            CurveKind::Polyline
        } else if flags & 0x80 != 0 {
            CurveKind::Spline
        } else {
            CurveKind::Plain
        }
    }

    /// The kind a line of this kind has once simplified: the same, a spline for none.
    pub fn simplified(self) -> CurveKind {
        if self == CurveKind::Plain { CurveKind::Spline } else { self }
    }

    /// The kind Simplify's stored setting `VectorCurveKindToChange` names: 0 straight pieces,
    /// 1 spline, 2 quadratic, 3 cubic; any other none.
    pub fn to_change_to(setting: u32) -> Option<CurveKind> {
        match setting {
            0 => Some(CurveKind::Polyline),
            1 => Some(CurveKind::Spline),
            2 => Some(CurveKind::Quadratic),
            3 => Some(CurveKind::Cubic),
            _ => None,
        }
    }

    /// How much more a line made this kind lets its simplifying tolerance grow when Simplify
    /// changes the kind: x4 for cubic and straight pieces, x2 for quadratic, 1 for a spline
    /// (GUESS: the spline's factor).
    pub fn change_tolerance(self) -> f32 {
        match self {
            CurveKind::Cubic | CurveKind::Polyline => 4.0,
            CurveKind::Quadratic => 2.0,
            CurveKind::Spline | CurveKind::Plain => 1.0,
        }
    }
}

impl VectorStroke {
    /// How far its line reaches either side of its path, pixels (its biggest dab's radius).
    pub fn half_width(&self) -> f32 {
        let r = self.settings.size_px() / 2.0;
        if r.is_finite() { r.max(0.5) } else { 0.5 }
    }

    /// Paints the stroke onto `target`.
    pub fn paint(&self, target: &mut Raster) {
        let mut dabs = lay_path(&self.settings, &self.path, self.colour, self.sub, self.zoom, self.seed);
        self.lay_spikes(&mut dabs);
        // a line faded at its control points lays fainter dabs that build up (measured)
        let mut p = StrokePaint::new(target, &self.settings, self.colour, self.seed as u32);
        if let Some(held) = self.held.as_ref().filter(|_| self.settings.overflow.on) {
            let lines = held.on(target.width(), target.height());
            p.hold(Some(Arc::new(Fence::new(lines, &self.settings.overflow))));
        }
        p.paint(&dabs, target);
        p.finish(target);
    }

    /// Keeps the lines of `fence` near its path, corners' spikes and all, for its paint to stop at from now
    /// on (sharing what `like`, another line's, has of them).
    pub fn hold(&mut self, fence: &Fence, like: Option<&Held>) {
        let path: Vec<Vec2> = self.path.iter().map(|p| Vec2::new(p.x, p.y)).collect();
        let kept = fence.kept(&path, self.most_reach() + crate::raster::TILE as f32);
        let kept = match like {
            Some(like) => kept.sharing(like),
            None => kept,
        };
        let any = kept.tiles().next().is_some();
        self.held = any.then(|| Arc::new(kept));
    }

    /// How far from its path its paint lies at the most, pixels: either brush's tip at its widest, or its
    /// spray with a particle at the rim; a corner's spike further.
    fn most_reach(&self) -> f32 {
        let of = |size: f32, tip: &crate::subtool::BrushTip, spray: &crate::subtool::Spray| {
            let wide = (tip.thickness / 100.0).max(1.0) * std::f32::consts::SQRT_2;
            if spray.on { size / 2.0 + spray.size.pixels().max(0.0) / 2.0 * wide } else { size / 2.0 * wide }
        };
        let s = &self.settings;
        let main = of(s.size_px(), &s.tip, &s.spray);
        let second = if s.dual.on { of(s.dual.size.pixels(), &s.dual.tip, &s.dual.spray) } else { 0.0 };
        let widened = self.path.iter().map(|p| p.scale).fold(1.0, f32::max);
        let spikes = if self.corners.is_empty() { 1.0 } else { SPIKE_MOST };
        let r = main.max(second) * widened * spikes;
        if r.is_finite() { r + 1.0 } else { 1.0 }
    }

    /// The lines it is held by moved by `f` with it (before its path is).
    pub(crate) fn move_held(&mut self, f: &dyn Fn(Vec2) -> Vec2) {
        if let (Some(held), Some((x0, y0, x1, y1))) = (&self.held, self.bounds()) {
            self.held = Some(Arc::new(held.moved(f, Vec2::new(x0, y0), Vec2::new(x1, y1))));
        }
    }

    /// Its corners' spikes (see [`corner_spike`]) laid onto `dabs`: from each corner out to where
    /// the line's outer edges meet, copies of the main brush's dab laid nearest the corner, a gap
    /// apart (the gap to the dab after it), from the corner itself on; each narrowing straight to
    /// [`SPIKE_TIP_WIDTH`] × (1 − the hardness) of its width at the tip and its density fading
    /// straight to the hardness's share of it there. The second brush's dabs lay none (GUESS).
    fn lay_spikes(&self, dabs: &mut Vec<Dab>) {
        let h = self.settings.tip.hardness / 100.0;
        let h = if h.is_finite() { h.clamp(0.0, 1.0) } else { 1.0 };
        let mut extra = Vec::new();
        for &c in &self.corners {
            let Some(p) = self.path.get(c) else { continue };
            let at = Vec2::new(p.x, p.y);
            let far = |d: &Dab| (d.x - at.x).hypot(d.y - at.y);
            let Some((k, &d)) =
                dabs.iter().enumerate().filter(|(_, d)| !d.dual).min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b)))
            else {
                continue;
            };
            let gap = dabs
                .iter()
                .skip(k + 1)
                .find(|e| !e.dual)
                .map(|e| (e.x - d.x).hypot(e.y - d.y))
                .filter(|g| g.is_finite() && *g > 0.05)
                .unwrap_or(1.0);
            let reach = edge_reach(d.radius, self.settings.anti_aliasing);
            let Some((way, len)) = corner_spike(&self.path, c, reach) else { continue };
            let mut s = 0.0f32;
            while s < len {
                let t = s / len;
                extra.push(Dab {
                    x: at.x + way.x * s,
                    y: at.y + way.y * s,
                    radius: d.radius * (1.0 - t + t * SPIKE_TIP_WIDTH * (1.0 - h)),
                    flow: d.flow * (1.0 - t + t * h),
                    ..d
                });
                s += gap;
            }
        }
        dabs.extend(extra);
    }

    /// How far its outer edge lies from its path for a corner's spike (see [`edge_reach`]) where its
    /// size takes `input` and the width share is `scale`: a size taking chance reaches 0.3 × (1 −
    /// its chance's minimum) less.
    pub(crate) fn spike_reach(&self, input: &crate::dynamics::Input, scale: f32) -> f32 {
        let e = &self.settings.size_effector;
        let mut r = self.half_width() * scale * e.factor_without(input, crate::dynamics::RANDOM);
        if e.uses(crate::dynamics::RANDOM) {
            r *= 1.0 - SPIKE_CHANCE * (1.0 - e.random_min.clamp(0.0, 1.0));
        }
        edge_reach(r, self.settings.anti_aliasing)
    }

    /// The same stroke along part of its path (its own control points dropped).
    fn with_path(&self, path: Vec<PathPoint>) -> VectorStroke {
        VectorStroke { path, pins: Vec::new(), corners: Vec::new(), fitted: false, ..self.clone() }
    }
}

/// A corner turning by less than 30° lays no spike (the cosine between its ways in and out above
/// this), nor one doubling back nearly the whole way (below [`SPIKE_BACK`]), nor one whose outer
/// edges run alongside (their cross product under 0.01) or meet within a tenth of a
/// pixel of it.
pub const SPIKE_LEAST_TURN: f32 = 0.866;
pub const SPIKE_BACK: f32 = -0.99;
const SPIKE_PARALLEL: f32 = 0.01;
/// A spike's tip: its width this share of the line's at the corner, times one less the hardness
/// (a hard brush's spike comes to a point).
pub const SPIKE_TIP_WIDTH: f32 = 0.2;
/// A spike reaches at most this many times the line's reach (twice both edges' reach together).
const SPIKE_MOST: f32 = 4.0;
/// A size taking chance reaches this share of (1 − its minimum) less (see
/// [`VectorStroke::spike_reach`]).
const SPIKE_CHANCE: f32 = 0.3;

/// How far a line's outer edge lies from its path where its dab's radius is `radius`, as a corner's
/// spike takes it: the radius, at least a pixel, less a quarter of the anti-aliasing's blended edge
/// (no more of it than that). So a thin line's edges lie 0.75 px out with any anti-aliasing.
pub fn edge_reach(radius: f32, aa: AntiAliasing) -> f32 {
    let r = if radius.is_finite() { radius.max(1.0) } else { 1.0 };
    r - 0.25 * aa.edge_width().min(r)
}

/// The spike that sharpens a corner at sample `c` of `path`, a line reaching `r` either side: the
/// way from the corner to where the line's two outer edges (its ways in and out, to the nearest
/// samples at least half a pixel off, moved `r` outward) meet, and how far that is (at most
/// 4 `r`). None at an end, or as [`SPIKE_LEAST_TURN`] says.
pub fn corner_spike(path: &[PathPoint], c: usize, r: f32) -> Option<(Vec2, f32)> {
    let at = |p: &PathPoint| Vec2::new(p.x, p.y);
    let p = at(path.get(c)?);
    let before = path.get(..c)?.iter().rev().map(at).find(|q| q.distance(p) >= 0.5)?;
    let after = path.get(c + 1..)?.iter().map(at).find(|q| q.distance(p) >= 0.5)?;
    let (din, dout) = ((p - before) * (1.0 / p.distance(before)), (after - p) * (1.0 / after.distance(p)));
    let cos = din.dot(dout);
    let turn = din.cross(dout);
    if !(r.is_finite() && r > 0.0) || cos > SPIKE_LEAST_TURN || cos < SPIKE_BACK || turn.abs() < SPIKE_PARALLEL {
        return None;
    }
    // the outer side: right of the way when the line turns left, left when it turns right
    let side = if turn > 0.0 { -1.0 } else { 1.0 };
    let out = |d: Vec2| Vec2::new(-d.y, d.x) * side;
    let (a, b) = (p + out(din) * r, p + out(dout) * r);
    let w = b - a;
    let meet = a + din * (w.cross(dout) / turn);
    let v = meet - p;
    let len = v.length();
    (len * len >= 0.01 && len.is_finite()).then(|| (v * (1.0 / len), len.min(SPIKE_MOST * r)))
}

/// How far (canvas pixels) the kept path may stray from the line through its control points,
/// and how far apart along it its control points are at least (measured: a point at nearly every
/// kept sample, dense where the line was drawn slowly).
pub const CONTROL_TOLERANCE: f32 = 1.5;
pub const CONTROL_SPACING: f32 = 6.0;
/// A smooth control point's handles, each a share of the span from its previous to its next
/// point; a corner's, a share of the line to its neighbour (fitted to the measured bend: mean
/// 0.9 px over a 500 px span).
pub const SMOOTH_HANDLE: f32 = 0.235;
pub const CORNER_HANDLE: f32 = 0.2;

impl VectorStroke {
    /// Its control points: the places along its path (indices into it) the line runs through:
    /// its ends, every turn that strays more than [`CONTROL_TOLERANCE`] from a straight line
    /// between its neighbours, and a point at least every [`CONTROL_SPACING`] along it.
    pub fn controls(&self) -> Vec<usize> {
        if self.fitted {
            let last = self.path.len().saturating_sub(1);
            let mut out: Vec<usize> = self.pins.iter().copied().filter(|i| *i < self.path.len()).collect();
            out.extend([0, last]);
            out.sort_unstable();
            out.dedup();
            out.truncate(self.path.len());
            return out;
        }
        let turns = self.turns();
        let mut out = Vec::new();
        let mut since = 0.0f32;
        for (i, p) in self.path.iter().enumerate() {
            if i > 0
                && let Some(q) = self.path.get(i - 1)
            {
                since += (p.x - q.x).hypot(p.y - q.y);
            }
            if turns.contains(&i) || since >= CONTROL_SPACING {
                out.push(i);
                since = 0.0;
            } else if self.pins.contains(&i) {
                // a point added by hand leaves the others where they were
                out.push(i);
            }
        }
        out
    }

    /// The ends and the turns of its path (indices), the path thinned to a few points.
    fn turns(&self) -> Vec<usize> {
        let n = self.path.len();
        if n < 2 {
            return (0..n).collect();
        }
        let mut keep = vec![false; n];
        for i in [0, n - 1] {
            if let Some(k) = keep.get_mut(i) {
                *k = true;
            }
        }
        let mut todo = vec![(0usize, n - 1)];
        while let Some((a, b)) = todo.pop() {
            if b <= a + 1 {
                continue;
            }
            let (Some(pa), Some(pb)) = (self.path.get(a), self.path.get(b)) else { continue };
            let (ax, ay, bx, by) = (pa.x, pa.y, pb.x, pb.y);
            let (dx, dy) = (bx - ax, by - ay);
            let len = dx.hypot(dy);
            let mut far = (0.0f32, a);
            for i in a + 1..b {
                let Some(p) = self.path.get(i) else { continue };
                let d = if len > 1e-6 {
                    ((p.x - ax) * dy - (p.y - ay) * dx).abs() / len
                } else {
                    (p.x - ax).hypot(p.y - ay)
                };
                if d > far.0 {
                    far = (d, i);
                }
            }
            if far.0 > CONTROL_TOLERANCE {
                if let Some(k) = keep.get_mut(far.1) {
                    *k = true;
                }
                todo.push((a, far.1));
                todo.push((far.1, b));
            }
        }
        keep.iter().enumerate().filter(|(_, k)| **k).map(|(i, _)| i).collect()
    }

    /// How far canvas point (`x`, `y`) is from its line's edge (0 or less: on the line).
    pub fn distance_to(&self, x: f32, y: f32) -> f32 {
        let mut best = f32::INFINITY;
        for w in self.path.windows(2) {
            let [a, b] = w else { continue };
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 1e-9 { (((x - a.x) * dx + (y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            best = best.min((a.x + dx * t - x).hypot(a.y + dy * t - y));
        }
        if self.path.len() == 1
            && let Some(p) = self.path.first()
        {
            best = (p.x - x).hypot(p.y - y);
        }
        best - self.half_width()
    }

    /// The box round its path, canvas pixels (x0, y0, x1, y1).
    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let mut it = self.path.iter();
        let first = it.next()?;
        Some(it.fold((first.x, first.y, first.x, first.y), |(x0, y0, x1, y1), p| {
            (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y))
        }))
    }

    /// Whether control point `k` (of `controls`) is a corner: an end, or one made a corner.
    fn is_corner(&self, controls: &[usize], k: usize) -> bool {
        k == 0 || k + 1 >= controls.len() || controls.get(k).is_some_and(|c| self.corners.contains(c))
    }

    /// Control point `k`'s handles (coming in, going out), canvas pixels: a smooth point's along
    /// the way from its previous to its next point, each [`SMOOTH_HANDLE`] of that span; a
    /// corner's along the line to each neighbour, [`CORNER_HANDLE`] of it (fitted to the measured
    /// bend).
    fn handles(&self, controls: &[usize], k: usize) -> (Vec2, Vec2) {
        self.handles_as(controls, k, self.is_corner(controls, k))
    }

    /// Control point `k`'s handles as [`VectorStroke::handles`] has them, as a corner or not.
    fn handles_as(&self, controls: &[usize], k: usize, corner: bool) -> (Vec2, Vec2) {
        let at = |j: usize| controls.get(j).and_then(|i| self.path.get(*i)).map(|p| Vec2::new(p.x, p.y));
        let Some(p) = at(k) else { return (Vec2::ZERO, Vec2::ZERO) };
        let prev = k.checked_sub(1).and_then(at);
        let next = at(k + 1);
        if !corner && let (Some(a), Some(b)) = (prev, next) {
            let d = (b - a) * SMOOTH_HANDLE;
            return (p - d, p + d);
        }
        let toward = |q: Option<Vec2>| q.map_or(p, |q| p + (q - p) * CORNER_HANDLE);
        (toward(prev), toward(next))
    }

    /// The path between control points `k` and `k + 1` laid again along the cubic curve their
    /// handles make, as many samples as it had (their widths and fades running evenly between).
    fn reshape_span(&mut self, controls: &[usize], k: usize) {
        let (Some(&a), Some(&b)) = (controls.get(k), controls.get(k + 1)) else { return };
        if b <= a + 1 {
            return;
        }
        let (Some(pa), Some(pb)) = (self.path.get(a).copied(), self.path.get(b).copied()) else { return };
        let p0 = Vec2::new(pa.x, pa.y);
        let p3 = Vec2::new(pb.x, pb.y);
        let p1 = self.handles(controls, k).1;
        let p2 = self.handles(controls, k + 1).0;
        let n = (b - a) as f32;
        for i in a + 1..b {
            let t = (i - a) as f32 / n;
            let u = 1.0 - t;
            let q = p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t);
            let mut s = pa.lerp(&pb, t);
            if let Some(old) = self.path.get(i) {
                // what was set along the line (its widths and fades) stays
                s.scale = old.scale;
                s.opacity = old.opacity;
            }
            s.x = q.x;
            s.y = q.y;
            if let Some(slot) = self.path.get_mut(i) {
                *slot = s;
            }
        }
    }

    /// The same line with control point `k` turned from a corner into a smooth point or back (the
    /// control point tool's Switch corner): the line bends smoothly through a smooth point, runs
    /// straight into a corner (measured). The ends stay as they are.
    pub fn with_corner_switched(&self, k: usize) -> VectorStroke {
        let controls = self.controls();
        let Some(&at) = controls.get(k) else { return self.clone() };
        if k == 0 || k + 1 >= controls.len() {
            return self.clone();
        }
        let mut out = self.clone();
        if let Some(i) = out.corners.iter().position(|c| *c == at) {
            out.corners.remove(i);
        } else {
            out.corners.push(at);
        }
        if !out.pins.contains(&at) {
            // a point switched by hand stays a point
            out.pins.push(at);
        }
        let controls = out.controls();
        if let Some(k) = controls.iter().position(|c| *c == at) {
            for span in k.saturating_sub(1)..=k {
                out.reshape_span(&controls, span);
            }
        }
        out
    }

    /// The same line with control point `k` (of [`VectorStroke::controls`]) moved by (`dx`,
    /// `dy`): a corner's line runs straight from its neighbouring control points to it; a smooth
    /// point's bends smoothly through it (measured); the neighbours stay put.
    pub fn with_control_moved(&self, k: usize, dx: f32, dy: f32) -> VectorStroke {
        let controls = self.controls();
        let Some(&at) = controls.get(k) else { return self.clone() };
        if !self.is_corner(&controls, k) {
            let mut out = self.clone();
            if let Some(p) = out.path.get_mut(at) {
                p.x += dx;
                p.y += dy;
            }
            for span in k.saturating_sub(1)..=k {
                out.reshape_span(&controls, span);
            }
            return out;
        }
        let from = k.checked_sub(1).and_then(|j| controls.get(j)).copied().unwrap_or(at);
        let to = controls.get(k + 1).copied().unwrap_or(at);
        let mut out = self.clone();
        let smooth = |t: f32| t;
        for (i, p) in out.path.iter_mut().enumerate() {
            let w = if i == at {
                1.0
            } else if i > from && i < at {
                smooth((i - from) as f32 / (at - from) as f32)
            } else if i > at && i < to {
                smooth((to - i) as f32 / (to - at) as f32)
            } else {
                0.0
            };
            if w > 0.0 {
                p.x += dx * w;
                p.y += dy * w;
            }
        }
        out
    }

    /// The place on its path nearest canvas point `at`: the path segment's first index and the
    /// share along it.
    fn nearest_on_path(&self, at: (f32, f32)) -> Option<(usize, f32, f32)> {
        let mut best: Option<(usize, f32, f32)> = None;
        for (i, w) in self.path.windows(2).enumerate() {
            let [a, b] = w else { continue };
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 1e-9 { (((at.0 - a.x) * dx + (at.1 - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let d = (a.x + dx * t - at.0).hypot(a.y + dy * t - at.1);
            if best.is_none_or(|b| d < b.2) {
                best = Some((i, t, d));
            }
        }
        best
    }

    /// The same line with a control point added on its path where it passes nearest canvas
    /// point (`x`, `y`) (the control point tool's Add); its number among the control points.
    pub fn with_control_added(&self, x: f32, y: f32) -> Option<(VectorStroke, usize)> {
        let (i, t, _) = self.nearest_on_path((x, y))?;
        let (a, b) = (self.path.get(i)?, self.path.get(i + 1)?);
        let mut out = self.clone();
        // on a sample already: that one becomes a control point; else a new sample there
        let at = if t < 0.05 {
            i
        } else if t > 0.95 {
            i + 1
        } else {
            out.path.insert(i + 1, a.lerp(b, t));
            for p in out.pins.iter_mut().chain(out.corners.iter_mut()) {
                if *p > i {
                    *p += 1;
                }
            }
            i + 1
        };
        if !out.pins.contains(&at) {
            out.pins.push(at);
        }
        // added by hand: a corner (measured: drawn as a square)
        if !out.corners.contains(&at) {
            out.corners.push(at);
        }
        let k = out.controls().iter().position(|c| *c == at)?;
        Some((out, k))
    }

    /// The same line with control point `k` taken away: the line runs straight between its
    /// neighbouring control points (an end: the line ends at the next one). None when the line
    /// would be left shorter than two points.
    pub fn with_control_removed(&self, k: usize) -> Option<VectorStroke> {
        let controls = self.controls();
        let at = *controls.get(k)?;
        if controls.len() <= 2 {
            return None;
        }
        let from = k.checked_sub(1).and_then(|j| controls.get(j)).copied();
        let to = controls.get(k + 1).copied();
        let (lo, hi) = match (from, to) {
            (Some(f), Some(t)) => (f + 1, t),
            (None, Some(t)) => (0, t),
            (Some(f), None) => (f + 1, self.path.len()),
            (None, None) => return None,
        };
        let _ = at;
        let mut out = self.clone();
        out.path.drain(lo..hi.min(out.path.len()));
        let gone = hi - lo;
        let keep = |v: &[usize]| -> Vec<usize> {
            v.iter().filter(|p| **p < lo || **p >= hi).map(|p| if *p >= hi { *p - gone } else { *p }).collect()
        };
        out.pins = keep(&out.pins);
        out.corners = keep(&out.corners);
        (out.path.len() >= 2).then_some(out)
    }

    /// The same line with what `f` changes on each path sample near control point `k`, by how
    /// much it counts there (1 at the point, falling straight to 0 at its neighbours).
    fn with_near_control(&self, k: usize, f: impl Fn(&mut PathPoint, f32)) -> VectorStroke {
        let controls = self.controls();
        let mut out = self.clone();
        let Some(&at) = controls.get(k) else { return out };
        let from = k.checked_sub(1).and_then(|j| controls.get(j)).copied().unwrap_or(at);
        let to = controls.get(k + 1).copied().unwrap_or(at);
        for (i, p) in out.path.iter_mut().enumerate() {
            let w = if i == at {
                1.0
            } else if i > from && i < at {
                (i - from) as f32 / (at - from) as f32
            } else if i > at && i < to {
                (to - i) as f32 / (to - at) as f32
            } else {
                0.0
            };
            if w > 0.0 {
                f(p, w);
            }
        }
        out
    }

    /// The same line widened at control point `k` by `by` (a share of its size; less than 0
    /// narrows), tapering straight to its neighbouring points (the control point tool's Adjust
    /// line width: measured, the drags add up).
    pub fn with_width_added(&self, k: usize, by: f32) -> VectorStroke {
        let by = if by.is_finite() { by } else { 0.0 };
        let base = self.controls().get(k).and_then(|i| self.path.get(*i)).map_or(1.0, |p| p.scale);
        let to = (base + by).clamp(0.0, 10.0);
        self.with_near_control(k, |p, w| p.scale = (p.scale + (to - base) * w).clamp(0.0, 10.0))
    }

    /// The same line strengthened at control point `k` by `by` (a share of its opacity; less than
    /// 0 fades), tapering straight to its neighbouring points (the control point tool's Adjust
    /// opacity: measured).
    pub fn with_opacity_added(&self, k: usize, by: f32) -> VectorStroke {
        let by = if by.is_finite() { by } else { 0.0 };
        let base = self.controls().get(k).and_then(|i| self.path.get(*i)).map_or(1.0, |p| p.opacity);
        let to = (base + by).clamp(0.0, 1.0);
        self.with_near_control(k, |p, w| p.opacity = (p.opacity + (to - base) * w).clamp(0.0, 1.0))
    }

    /// Whether control point `k` (of [`VectorStroke::controls`]) is drawn as a corner (a square):
    /// an end or a corner.
    pub fn corner_at(&self, k: usize) -> bool {
        self.is_corner(&self.controls(), k)
    }

    /// The line cut in two at control point `k` (the control point tool's Split line): the part
    /// up to it and the part from it. None at an end.
    pub fn split_at(&self, k: usize) -> Option<(VectorStroke, VectorStroke)> {
        let at = *self.controls().get(k)?;
        if at == 0 || at + 1 >= self.path.len() {
            return None;
        }
        let mut first = self.with_path(self.path.get(..=at)?.to_vec());
        let mut second = self.with_path(self.path.get(at..)?.to_vec());
        // the points set by hand stay with their halves
        first.pins = self.pins.iter().copied().filter(|p| *p < at).collect();
        first.corners = self.corners.iter().copied().filter(|p| *p < at).collect();
        second.pins = self.pins.iter().filter(|p| **p > at).map(|p| p - at).collect();
        second.corners = self.corners.iter().filter(|p| **p > at).map(|p| p - at).collect();
        (first.fitted, second.fitted) = (self.fitted, self.fitted);
        Some((first, second))
    }

    /// The same line with every point of its path mapped by `f` (a move, scale or turn of the
    /// line; its width scaled by `width` when the line is resized with it).
    pub fn mapped(&self, f: impl Fn(f32, f32) -> (f32, f32), width: f32) -> VectorStroke {
        let mut out = self.clone();
        out.move_held(&|p| {
            let (x, y) = f(p.x, p.y);
            Vec2::new(x, y)
        });
        for p in &mut out.path {
            (p.x, p.y) = f(p.x, p.y);
        }
        if width.is_finite() && width > 0.0 && (width - 1.0).abs() > 1e-6 {
            let mut s = (*out.settings).clone();
            let px = s.size_px() * width;
            s.set_size_px(px);
            out.settings = Arc::new(s);
        }
        out
    }

    /// How long its path is, pixels.
    pub fn length(&self) -> f32 {
        length(&self.path)
    }

    /// The place on its path nearest canvas point (`x`, `y`).
    pub fn nearest_point(&self, x: f32, y: f32) -> Option<Vec2> {
        if let [only] = self.path.as_slice() {
            return Some(Vec2::new(only.x, only.y));
        }
        let (i, t, _) = self.nearest_on_path((x, y))?;
        let (a, b) = (self.path.get(i)?, self.path.get(i + 1)?);
        Some(Vec2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t))
    }

    /// How far along its path (pixels from its start) it passes nearest canvas point (`x`, `y`),
    /// and how far from the point it passes there.
    pub fn along_nearest(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        if let [only] = self.path.as_slice() {
            return Some((0.0, (only.x - x).hypot(only.y - y)));
        }
        let (i, t, d) = self.nearest_on_path((x, y))?;
        let before = length(self.path.get(..=i).unwrap_or_default());
        let seg = self.path.get(i..i + 2).map_or(0.0, length);
        Some((before + seg * t, d))
    }

    /// The same line pinched (the Pinch vector line tool): the place `from` pixels along its path
    /// pulled by (`dx`, `dy`), the line around it following by w = cos²(π·t ÷ 2R) of its distance
    /// t along the line from there, within `reach` R; on a closed line (its ends together) R is at
    /// most the line's length and the same share the other way round is added. An end that `hold`
    /// holds (start, end) stays, and when it is within R of the pulled place the pull on its side
    /// reaches nought at it: t over that distance, plain cos when it is under R ÷ 2 (closed lines
    /// hold nothing). With `points` (spacing, range), each piece of the path that lies within the
    /// range of the pulled place either way and is longer than the spacing is halved, and its
    /// halves again, until none is (Add control points); a path point is put at the pulled place.
    /// Both before the pull. (One pull of a [`Pinching`].)
    pub fn pinched(
        &self,
        from: f32,
        dx: f32,
        dy: f32,
        reach: f32,
        points: Option<(f32, f32)>,
        hold: (bool, bool),
    ) -> VectorStroke {
        let mut p = Pinching::new(self, from, points, hold);
        p.pull(dx, dy, reach);
        p.line
    }
}

/// A Pinch vector line drag on one line: the line as the press left it (any points put in), how
/// far along it each of its samples was then, the grabbed place, the ends held and the grabbed
/// piece when it moves whole. Each move of the pen pulls the line as it is by that move, weighted
/// by where the samples were at the press and by that move's reach (see
/// [`VectorStroke::pinched`]): a pull made stays when the reach changes later (the pen's
/// pressure).
#[derive(Clone, Debug, PartialEq)]
pub struct Pinching {
    line: VectorStroke,
    along: Vec<f32>,
    from: f32,
    total: f32,
    closed: bool,
    hold: (bool, bool),
    /// The grabbed piece (from, to: pixels along the line at the press) that moves whole with the
    /// pen: a straight piece grabbed away from its ends.
    whole: Option<(f32, f32)>,
    /// A line of straight pieces: its control points (path indices), the pull worked out at them
    /// and each piece kept straight between.
    knots: Option<Vec<usize>>,
}

/// How near (screen pixels) a Pinch grab on a line of straight pieces must come to an end of its
/// piece to take that control point; grabbed farther in, the piece moves whole.
pub const PINCH_SNAP: f32 = 6.0;
/// How far (canvas pixels) past the strength either way Add control points reaches on a spline.
pub const PINCH_SPLINE_MARGIN: f32 = 6.0;

/// Which ends (start, end) the Pinch tool holds on a line `length` pixels long grabbed `along`
/// pixels from its start, by its Fix end code: both, neither, or (Fix either end) the start when
/// the grab is at least half way along, else the end.
pub fn pinch_holds(fix_end: u8, along: f32, length: f32) -> (bool, bool) {
    match fix_end {
        FIX_BOTH_ENDS => (true, true),
        FIX_EITHER_END => (along >= 0.5 * length, along < 0.5 * length),
        _ => (false, false),
    }
}

impl Pinching {
    /// Grabs `line` at `from` pixels along it, `hold` holding its ends (start, end); with `points`
    /// (spacing, range) control points added round the grabbed place first (see
    /// [`VectorStroke::with_pinch_points`]), and a path point put at the grabbed place.
    pub fn new(line: &VectorStroke, from: f32, points: Option<(f32, f32)>, hold: (bool, bool)) -> Pinching {
        Pinching::on(line.with_pinch_points(from, points).cut_at(from), from, hold, None)
    }

    /// A Pinch press grabbing `line` at `from` pixels along it: with `points` (spacing, strength)
    /// control points are added round the grabbed place first; then the grab snaps by the line's
    /// kind (see [`VectorStroke::pinch_snap`], `near` canvas pixels the straight pieces' reach);
    /// the ends Fix end code `fix_end` holds are decided from where it snapped, and a path point
    /// is put there.
    pub fn grab(line: &VectorStroke, from: f32, points: Option<(f32, f32)>, near: f32, fix_end: u8) -> Pinching {
        let added = line.with_pinch_points(from, points);
        let (at, whole) = added.pinch_snap(from, near);
        let hold = pinch_holds(fix_end, at, length(&added.path));
        Pinching::on(added.cut_at(at), at, hold, whole)
    }

    fn on(line: VectorStroke, from: f32, hold: (bool, bool), whole: Option<(f32, f32)>) -> Pinching {
        let total = length(&line.path);
        let closed = closed_path(&line.path, total);
        let knots = (line.curve == CurveKind::Polyline).then(|| line.controls()).filter(|k| k.len() >= 2);
        Pinching { along: lengths(&line.path), line, from, total, closed, hold, whole, knots }
    }

    /// The line as pinched so far.
    pub fn line(&self) -> &VectorStroke {
        &self.line
    }

    /// Where the line was grabbed (pixels along it) and the piece moving whole, if one does.
    pub fn grabbed(&self) -> (f32, Option<(f32, f32)>) {
        (self.from, self.whole)
    }

    /// The share of a pull within `reach` the sample `a` pixels along the line (at the press) takes.
    fn weight(&self, a: f32, reach: f32) -> f32 {
        let Pinching { from, total, closed, hold, whole, .. } = *self;
        let reach = if reach.is_finite() { reach.max(1e-3) } else { 1.0 };
        let reach = if closed { reach.min(total).max(1e-3) } else { reach };
        let share = |t: f32| {
            let t = t.abs();
            if t < reach { (std::f32::consts::FRAC_PI_2 * t / reach).cos().powi(2) } else { 0.0 }
        };
        // a held end stays, whatever else
        let held = !closed && ((hold.0 && a <= 1e-3) || (hold.1 && a >= total - 1e-3));
        // the grabbed piece moving whole: its ends (and the straight piece between) all the way
        if let Some((w0, w1)) = whole
            && !held
            && a >= w0 - 1e-3
            && a <= w1 + 1e-3
        {
            return 1.0;
        }
        // one side of the pulled place: `t` along it, its end `to_end` away
        let side = |t: f32, to_end: f32, held: bool| {
            if !held || closed || to_end >= reach {
                return share(t);
            }
            if t >= to_end {
                return 0.0;
            }
            let c = (std::f32::consts::FRAC_PI_2 * t / to_end).cos();
            if to_end < 0.5 * reach { c } else { c * c }
        };
        let t = (a - from).abs();
        let near = if a < from { side(t, from, hold.0) } else { side(t, total - from, hold.1) };
        // round a closed line both ways add up (to 1 all round when R is its length)
        near + if closed { share(total - t) } else { 0.0 }
    }

    /// Pulls the grabbed place by (`dx`, `dy`), the line round it following by each sample's share
    /// within `reach` (on a line of straight pieces, its control points' shares, the samples
    /// between going straight from one to the next so that each piece stays straight).
    pub fn pull(&mut self, dx: f32, dy: f32, reach: f32) {
        let mut weights: Vec<f32> = self.along.iter().map(|a| self.weight(*a, reach)).collect();
        if let Some(knots) = &self.knots {
            for w in knots.windows(2) {
                let [i, j] = w else { continue };
                let (Some(&ai), Some(&aj), Some(&wi), Some(&wj)) =
                    (self.along.get(*i), self.along.get(*j), weights.get(*i), weights.get(*j))
                else {
                    continue;
                };
                for k in i + 1..*j {
                    let (Some(&ak), Some(slot)) = (self.along.get(k), weights.get_mut(k)) else { continue };
                    let u = if aj - ai > 1e-6 { (ak - ai) / (aj - ai) } else { 0.0 };
                    *slot = wi + (wj - wi) * u;
                }
            }
        }
        for (p, w) in self.line.path.iter_mut().zip(weights) {
            p.x += dx * w;
            p.y += dy * w;
        }
    }
}

impl VectorStroke {
    /// The same line with path points put in at the places `cuts` gives for each piece of its
    /// path (it is given the piece's ends, pixels along the line; places strictly inside the piece
    /// count), its control points kept where they were; the points put in made control points
    /// too when `pin`.
    fn with_cuts(&self, mut cuts: impl FnMut(f32, f32) -> Vec<f32>, pin: bool) -> VectorStroke {
        let mut path = Vec::with_capacity(self.path.len() + 2);
        let mut map = Vec::with_capacity(self.path.len());
        let mut added = Vec::new();
        let mut along = 0.0f32;
        let mut prev: Option<&PathPoint> = None;
        for p in &self.path {
            if let Some(a) = prev {
                let len = a.distance(p);
                let mut c: Vec<f32> = cuts(along, along + len)
                    .into_iter()
                    .filter(|c| *c > along + 1e-3 && *c < along + len - 1e-3)
                    .collect();
                c.sort_by(f32::total_cmp);
                c.dedup_by(|x, y| (*x - *y).abs() < 1e-3);
                for x in c {
                    added.push(path.len());
                    path.push(a.lerp(p, (x - along) / len));
                }
                along += len;
            }
            map.push(path.len());
            path.push(*p);
            prev = Some(p);
        }
        let remap = |v: &[usize]| -> Vec<usize> { v.iter().filter_map(|i| map.get(*i).copied()).collect() };
        let mut pins = remap(self.pins.as_slice());
        if pin {
            pins.extend(added);
            pins.sort_unstable();
        }
        VectorStroke { pins, corners: remap(self.corners.as_slice()), path, ..self.clone() }
    }

    /// The same line with a path point at `at` pixels along it (none put in when one is there).
    fn cut_at(&self, at: f32) -> VectorStroke {
        self.with_cuts(|_, _| vec![at], false)
    }

    /// The control points the Pinch tool's Add control points puts in round the place `from`
    /// pixels along the line, with `points` (spacing d, strength S) (none: the line as it is), by
    /// the line's kind: on a spline a point where `from` − S − 6 and `from` + S + 6 fall on it
    /// ([`PINCH_SPLINE_MARGIN`]), and each piece between them (to the line's end where one falls
    /// off it) longer than d cut into ⌈length ÷ d⌉ even pieces; on other lines each piece
    /// reaching into `from` ± S longer than d halved, and its halves again, until none is. Pieces
    /// are those of the path.
    pub fn with_pinch_points(&self, from: f32, points: Option<(f32, f32)>) -> VectorStroke {
        let Some((spacing, range)) = points.filter(|(s, r)| s.is_finite() && *s >= 1e-3 && r.is_finite() && *r > 0.0)
        else {
            return self.clone();
        };
        // the pieces along a0..a1 a halving puts points between: while a piece is longer than
        // `spacing` and lies within lo..hi, its middle, then its halves' (at most `left` points)
        fn halve(a0: f32, a1: f32, (lo, hi): (f32, f32), spacing: f32, left: &mut usize, cuts: &mut Vec<f32>) {
            if a1 - a0 <= spacing || a0 >= hi || a1 <= lo || *left == 0 {
                return;
            }
            *left -= 1;
            let m = 0.5 * (a0 + a1);
            halve(a0, m, (lo, hi), spacing, left, cuts);
            cuts.push(m);
            halve(m, a1, (lo, hi), spacing, left, cuts);
        }
        let mut left = 100_000usize;
        if self.curve != CurveKind::Spline {
            return self.with_cuts(
                |a0, a1| {
                    let mut cuts = Vec::new();
                    halve(a0, a1, (from - range, from + range), spacing, &mut left, &mut cuts);
                    cuts
                },
                true,
            );
        }
        let (lo, hi) = (from - range - PINCH_SPLINE_MARGIN, from + range + PINCH_SPLINE_MARGIN);
        self.with_cuts(
            |a0, a1| {
                // the window's ends where they fall on this piece, then its stretches inside
                let mut marks = vec![a0];
                marks.extend([lo, hi].into_iter().filter(|m| *m > a0 && *m < a1));
                marks.push(a1);
                let mut cuts: Vec<f32> = marks.iter().copied().filter(|m| *m > a0 && *m < a1).collect();
                for w in marks.windows(2) {
                    let [b0, b1] = w else { continue };
                    if *b0 < lo - 1e-3 || *b1 > hi + 1e-3 {
                        continue;
                    }
                    let n = ((b1 - b0) / spacing).ceil();
                    if n >= 2.0 && n.is_finite() {
                        let n = (n as usize).min(left);
                        left -= n.saturating_sub(1);
                        cuts.extend((1..n).map(|k| b0 + (b1 - b0) * k as f32 / n as f32));
                    }
                }
                cuts
            },
            true,
        )
    }

    /// Where a Pinch press `s` pixels along the line takes hold of it, by its kind, on the piece
    /// between its control points the place lies on (its share t along the piece by length): on
    /// straight pieces within `near` (canvas pixels) of a piece's end that control point, farther
    /// in the place itself with the piece moving whole (returned as its span along the line); on
    /// a spline the nearer control point (t under 0.5: the piece's start); on other lines, t under
    /// 0.3 the piece's start when it is a corner or the line's first point, t over 0.7 its end
    /// when that is a corner or the line's last point, else on a quadratic line where the piece's
    /// one handle lies nearest the piece, on a cubic line where the nearer of its two handles does
    /// (by t against the mean of theirs), on others the place itself.
    pub fn pinch_snap(&self, s: f32, near: f32) -> (f32, Option<(f32, f32)>) {
        let along = lengths(&self.path);
        let total = along.last().copied().unwrap_or(0.0);
        let closed = closed_path(&self.path, total);
        let controls = self.controls();
        let ca: Vec<f32> = controls.iter().filter_map(|i| along.get(*i).copied()).collect();
        if ca.len() < 2 || !s.is_finite() {
            return (s, None);
        }
        let k = ca.windows(2).position(|w| w.get(1).is_some_and(|b| s < *b)).unwrap_or(ca.len() - 2);
        let (Some(&a0), Some(&a1)) = (ca.get(k), ca.get(k + 1)) else { return (s, None) };
        let len = a1 - a0;
        if len <= 1e-6 {
            return (s, None);
        }
        let d = (s - a0).clamp(0.0, len);
        let t = d / len;
        match self.curve {
            CurveKind::Polyline => {
                let near = if near.is_finite() { near.max(0.0) } else { 0.0 };
                if d < near {
                    (a0, None)
                } else if d > len - near {
                    (a1, None)
                } else {
                    (s, Some((a0, a1)))
                }
            }
            CurveKind::Spline => (if t < 0.5 { a0 } else { a1 }, None),
            kind => {
                let last = ca.len() - 1;
                let corner = |j: usize| controls.get(j).is_some_and(|i| self.corners.contains(i));
                if t < 0.3 && (corner(k) || (k == 0 && !closed)) {
                    return (a0, None);
                }
                if t > 0.7 && (corner(k + 1) || (k + 1 == last && !closed)) {
                    return (a1, None);
                }
                let (Some(&i0), Some(&i1)) = (controls.get(k), controls.get(k + 1)) else { return (s, None) };
                // where point `q` lies nearest the piece, pixels along the line
                let project = |q: Vec2| {
                    let mut best = (f32::INFINITY, s);
                    for i in i0..i1 {
                        let (Some(a), Some(b), Some(&ai)) = (self.path.get(i), self.path.get(i + 1), along.get(i))
                        else {
                            continue;
                        };
                        let (dx, dy) = (b.x - a.x, b.y - a.y);
                        let l2 = dx * dx + dy * dy;
                        let u =
                            if l2 > 1e-12 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
                        let dist = (a.x + dx * u - q.x).hypot(a.y + dy * u - q.y);
                        if dist < best.0 {
                            best = (dist, ai + l2.sqrt() * u);
                        }
                    }
                    best.1
                };
                let at = |i: usize| self.path.get(i).map_or(Vec2::ZERO, |p| Vec2::new(p.x, p.y));
                let h1 = self.handles(&controls, k).1;
                let h2 = self.handles(&controls, k + 1).0;
                match kind {
                    // the quadratic nearest the piece's curve: its handle 3/4 of the two handles'
                    // sum less a quarter of the ends'
                    CurveKind::Quadratic => (project((h1 * 3.0 + h2 * 3.0 - at(i0) - at(i1)) * 0.25), None),
                    CurveKind::Cubic => {
                        let (p1, p2) = (project(h1), project(h2));
                        let mean = 0.5 * ((p1 - a0) / len + (p2 - a0) / len);
                        (if t >= mean { p2 } else { p1 }, None)
                    }
                    _ => (s, None),
                }
            }
        }
    }
}

/// The Pinch vector line tool's strength S from its level L: max(0.4 L², 1) (level 10: 40), how
/// far along the line its pull reaches, canvas pixels at any zoom (times the pen's pressure as it
/// goes when the level follows the pressure).
pub fn pinch_strength(level: u32) -> f32 {
    let l = level.clamp(1, 100) as f32;
    (0.4 * l * l).max(1.0)
}

/// How long (canvas pixels) Add control points lets a piece of the line within the strength `s`
/// of the grabbed place be: 2√S kept between 0.1 S and 0.4 S, a pixel at least (level 10: 12.6).
pub fn pinch_point_spacing(s: f32) -> f32 {
    let s = if s.is_finite() { s.max(0.0) } else { 1.0 };
    let r = 2.0 * s.sqrt();
    let v = if r > 0.4 * s {
        0.4 * s
    } else if r >= 0.1 * s {
        r
    } else {
        0.1 * s
    };
    v.max(1.0)
}

/// The Adjust line width tool's changes, by their stored codes (0 Thicken, 1 Narrow, 2 Scale up,
/// 3 Scale down, 4 Fix width), each with its own amount (pixels, or a factor).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WidthChange {
    Thicken(f32),
    Narrow(f32),
    /// Scale up or down: the width times the factor.
    Scale(f32),
    Fix(f32),
}

/// How near (canvas pixels) a place the Adjust line width tool marks on a line must be to an end
/// of its piece of path for that sample to be used rather than one put in.
pub const WIDTH_SNAP: f32 = 8.0;

impl WidthChange {
    /// Width `w` (pixels) changed whole: w + a, max(w − a, 0), w × f or the width set.
    pub fn apply(self, w: f32) -> f32 {
        self.weighted(w, 1.0, w)
    }

    /// Width `w` (pixels) changed by share `k` (0 to 1) of the change: w + k a, max(w − k a, 0),
    /// w (1 + k (f − 1)), or for Fix width k c + (1 − k) `far` (`far`: the width where its
    /// taper starts). Nothing narrows a line below nought.
    pub fn weighted(self, w: f32, k: f32, far: f32) -> f32 {
        let v = match self {
            WidthChange::Thicken(a) => w + a * k,
            WidthChange::Narrow(a) => w - a * k,
            WidthChange::Scale(f) => w * (1.0 + (f - 1.0) * k),
            WidthChange::Fix(c) => c * k + far * (1.0 - k),
        };
        if v.is_finite() { v.max(0.0) } else { w }
    }
}

/// How the Redraw vector line tool holds a line's ends, by the stored codes: both ends (a step
/// meeting the line within 0.01 px of an end does nothing), the end farther from where the stroke
/// meets the line, or neither.
pub const FIX_BOTH_ENDS: u8 = 0;
pub const FIX_EITHER_END: u8 = 1;
pub const FREE_BOTH_ENDS: u8 = 2;

/// Whether `path` (`total` pixels long) is a closed line: three samples or more, its last on its
/// first (the same place twice: the line runs round to where it starts).
fn closed_path(path: &[PathPoint], total: f32) -> bool {
    path.len() > 2 && total > 0.0 && path.first().zip(path.last()).is_some_and(|(a, b)| a.distance(b) < 1e-3)
}

/// Distance along `path` of each of its samples.
fn lengths(path: &[PathPoint]) -> Vec<f32> {
    let mut a = 0.0f32;
    let mut prev: Option<&PathPoint> = None;
    path.iter()
        .map(|p| {
            if let Some(q) = prev {
                a += q.distance(p);
            }
            prev = Some(p);
            a
        })
        .collect()
}

impl VectorStroke {
    /// The same line with its width changed by `change` (the Adjust line width tool) where its
    /// path lies in the brush's area (`inside` tells canvas points in it); none when it doesn't
    /// reach the area. A sample's width is the line's size times its width share.
    /// - `whole` (Process whole line): a line reaching the area is changed whole.
    /// - `taper` none (no points added): a sample is changed when a piece of the path either side of
    ///   it touches the area (one of the piece's ends, or of its points about a pixel apart, in it).
    /// - `taper` some range (Add control point and correct): where the path crosses the area's
    ///   edge (sought every half pixel, then halved ten times) and `range` pixels along the line
    ///   outward from there, a sample is put, unless one of that piece's ends is within
    ///   [`WIDTH_SNAP`] pixels (it is used); the samples between the edges are changed whole and
    ///   those out to the range by a share falling straight along the line from 1 to 0 (a later
    ///   stretch's share leaves an earlier one's alone).
    pub fn width_adjusted(
        &self,
        inside: &dyn Fn(f32, f32) -> bool,
        change: WidthChange,
        taper: Option<f32>,
        whole: bool,
    ) -> Option<VectorStroke> {
        let size = self.settings.size_px();
        let n = self.path.len();
        if !(size.is_finite() && size > 0.0) || n == 0 {
            return None;
        }
        let ins: Vec<bool> = self.path.iter().map(|p| inside(p.x, p.y)).collect();
        let range = taper.filter(|r| r.is_finite()).map(|r| r.max(0.0));
        let WidthPlan { path, map, shares } = match range {
            Some(range) if !whole => self.width_plan(inside, &ins, range)?,
            _ => {
                // a piece (sample i to i + 1) touches the area when one of its ends, or one of the
                // points about a pixel apart along it, is in it; the last sample's is itself
                let touch: Vec<bool> = (0..n)
                    .map(|i| {
                        let (Some(a), Some(b)) = (self.path.get(i), self.path.get(i + 1)) else {
                            return ins.get(i) == Some(&true);
                        };
                        if ins.get(i) == Some(&true) || ins.get(i + 1) == Some(&true) {
                            return true;
                        }
                        let k = (a.distance(b) + 0.5).trunc().clamp(0.0, 100_000.0) as usize;
                        (1..k).any(|j| {
                            let p = a.lerp(b, j as f32 / k as f32);
                            inside(p.x, p.y)
                        })
                    })
                    .collect();
                if !touch.contains(&true) {
                    return None;
                }
                // a sample changes when a piece either side of it touches the area
                let shares = (0..n)
                    .map(|i| {
                        let hit = whole || touch.get(i) == Some(&true) || (i > 0 && touch.get(i - 1) == Some(&true));
                        hit.then_some((1.0, 0.0))
                    })
                    .collect();
                WidthPlan { path: self.path.clone(), map: (0..n).collect(), shares }
            }
        };
        let mut out = VectorStroke {
            pins: self.pins.iter().filter_map(|i| map.get(*i).copied()).collect(),
            corners: self.corners.iter().filter_map(|i| map.get(*i).copied()).collect(),
            path,
            ..self.clone()
        };
        for (p, k) in out.path.iter_mut().zip(&shares) {
            if let Some((k, far)) = k {
                let w = size * p.scale;
                p.scale = (change.weighted(w, *k, *far) / size).clamp(0.0, 100.0);
            }
        }
        Some(out)
    }

    /// The Adjust line width tool's samples put in and each sample's share of the change (see
    /// [`WidthPlan`]); none when the path never reaches the area. `ins` tells which samples are in
    /// it.
    fn width_plan(&self, inside: &dyn Fn(f32, f32) -> bool, ins: &[bool], range: f32) -> Option<WidthPlan> {
        let path = &self.path;
        let n = path.len();
        // where the path crosses the edge: its piece, how far along it, and whether it goes in
        let mut cross: Vec<(usize, f32, bool)> = Vec::new();
        for (i, w) in path.windows(2).enumerate() {
            let [a, b] = w else { continue };
            let at = |t: f32| {
                let p = a.lerp(b, t);
                inside(p.x, p.y)
            };
            let steps = ((2.0 * a.distance(b)).round() as usize).clamp(1, 100_000);
            let mut was = ins.get(i).copied().unwrap_or(false);
            let mut t0 = 0.0f32;
            for s in 1..=steps {
                let t1 = s as f32 / steps as f32;
                let now = if s == steps { ins.get(i + 1).copied().unwrap_or(false) } else { at(t1) };
                if now != was {
                    let (mut lo, mut hi) = (t0, t1);
                    for _ in 0..10 {
                        let m = 0.5 * (lo + hi);
                        if at(m) == was {
                            lo = m;
                        } else {
                            hi = m;
                        }
                    }
                    cross.push((i, 0.5 * (lo + hi), now));
                    was = now;
                }
                t0 = t1;
            }
        }
        let along = lengths(path);
        let total = along.last().copied().unwrap_or(0.0);
        let first_in = ins.first().copied().unwrap_or(false);
        if cross.is_empty() {
            // the whole line in the area, or none of it
            return first_in.then(|| WidthPlan {
                path: path.clone(),
                map: (0..n).collect(),
                shares: vec![Some((1.0, 0.0)); n],
            });
        }
        let pos = |i: usize, t: f32| {
            let (a, b) = (along.get(i).copied().unwrap_or(0.0), along.get(i + 1).copied().unwrap_or(total));
            a + (b - a) * t
        };
        // the stretches in the area (from, to; none: from the line's start, or to its end)
        let mut stretches: Vec<(Option<f32>, Option<f32>)> = Vec::new();
        let mut open: Option<Option<f32>> = first_in.then_some(None);
        for (i, t, going_in) in &cross {
            let c = pos(*i, *t);
            match (going_in, open) {
                (true, _) => open = Some(Some(c)),
                (false, Some(from)) => {
                    stretches.push((from, Some(c)));
                    open = None;
                }
                (false, None) => {}
            }
        }
        if let Some(from) = open {
            stretches.push((from, None));
        }
        // each mark (the edges and the tapers' far ends) on its piece: a sample used, or put in
        let place = |s: f32| -> (usize, f32) {
            let s = s.clamp(0.0, total);
            let i = along.iter().rposition(|a| *a <= s).unwrap_or(0).min(n.saturating_sub(2));
            let (a, b) = (along.get(i).copied().unwrap_or(0.0), along.get(i + 1).copied().unwrap_or(0.0));
            let len = b - a;
            let t = if len > 1e-6 { ((s - a) / len).clamp(0.0, 1.0) } else { 0.0 };
            let (before, after) = (t * len, (1.0 - t) * len);
            if before.min(after) < WIDTH_SNAP { if after < before { (i + 1, 0.0) } else { (i, 0.0) } } else { (i, t) }
        };
        let mut marks: Vec<[Option<(usize, f32)>; 4]> = Vec::new();
        for (from, to) in &stretches {
            marks.push([from.map(|c| place(c - range)), from.map(place), to.map(place), to.map(|c| place(c + range))]);
        }
        let mut cuts: Vec<(usize, f32)> = marks.iter().flatten().flatten().copied().filter(|m| m.1 > 0.0).collect();
        cuts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        cuts.dedup();
        let mut new_path: Vec<PathPoint> = Vec::with_capacity(n + cuts.len());
        let mut map: Vec<usize> = Vec::with_capacity(n);
        let mut cut_at: Vec<((usize, f32), usize)> = Vec::new();
        let mut next = cuts.iter().peekable();
        for (i, p) in path.iter().enumerate() {
            map.push(new_path.len());
            new_path.push(*p);
            while let Some(&&(ci, t)) = next.peek() {
                if ci != i {
                    break;
                }
                if let Some(b) = path.get(i + 1) {
                    cut_at.push(((ci, t), new_path.len()));
                    new_path.push(p.lerp(b, t));
                }
                next.next();
            }
        }
        let index = |m: (usize, f32)| -> Option<usize> {
            if m.1 > 0.0 { cut_at.iter().find(|c| c.0 == m).map(|c| c.1) } else { map.get(m.0).copied() }
        };
        let new_along = lengths(&new_path);
        let mut shares: Vec<Option<(f32, f32)>> = vec![None; new_path.len()];
        let width = |i: usize| new_path.get(i).map_or(0.0, |p| self.settings.size_px() * p.scale);
        // a taper from `far` (share 0) to `edge` (share 1, not set here)
        let taper = |far: usize, edge: usize, shares: &mut Vec<Option<(f32, f32)>>| {
            let (a, b) = (new_along.get(far).copied().unwrap_or(0.0), new_along.get(edge).copied().unwrap_or(0.0));
            let span = (b - a).abs();
            let w = width(far);
            let (lo, hi) = if far <= edge { (far, edge) } else { (edge, far) };
            for v in lo..=hi {
                if v == edge {
                    continue;
                }
                let k = if v == far || span <= 1e-6 {
                    0.0
                } else {
                    (new_along.get(v).copied().unwrap_or(0.0) - a).abs() / span
                };
                if let Some(s) = shares.get_mut(v)
                    && s.is_none()
                {
                    *s = Some((k, w));
                }
            }
        };
        for [far_in, edge_in, edge_out, far_out] in &marks {
            let (e_in, e_out) = (edge_in.and_then(index).unwrap_or(0), edge_out.and_then(index));
            if let Some(f) = far_in.and_then(index) {
                taper(f, e_in, &mut shares);
            }
            let last = e_out.unwrap_or(new_path.len().saturating_sub(1));
            for s in shares.iter_mut().take(last + 1).skip(e_in) {
                if s.is_none() {
                    *s = Some((1.0, 0.0));
                }
            }
            if let (Some(e), Some(f)) = (e_out, far_out.and_then(index)) {
                taper(f, e, &mut shares);
            }
        }
        Some(WidthPlan { path: new_path, map, shares })
    }
}

/// An Adjust line width change worked out: the path with any samples put in, where each old
/// sample went, and each sample's share of the change with the width its taper starts from (none:
/// unchanged).
struct WidthPlan {
    path: Vec<PathPoint>,
    map: Vec<usize>,
    shares: Vec<Option<(f32, f32)>>,
}

/// How near (canvas pixels, along the line) the Redraw vector line tool counts a place as at an
/// end, or as where the stroke already was.
const REDRAW_NEAR: f32 = 0.01;

/// A Redraw vector line drag on one line: the line as it was (`original`), the line being
/// redrawn, how far along the old line each of its path samples is, and where along the old line
/// the stroke was at the last step. The stroke works a step at a time: each step takes the pen's
/// last three points and moves the line's samples; none is added or taken away, and each keeps its
/// own width, pressure and opacity.
#[derive(Clone, Debug, PartialEq)]
pub struct Redrawing {
    original: Arc<VectorStroke>,
    line: VectorStroke,
    along: Vec<f32>,
    total: f32,
    at: f32,
    seg: usize,
    /// A closed line: no end is held, the stroke may go on round past where the line starts, and
    /// its last sample stays on its first.
    closed: bool,
    /// The old line's control points (path indices), the piece between two of them the stroke
    /// met at the last step, and how many steps running since it came to that piece have met it
    /// again (see [`Redrawing::step`]'s corners).
    controls: Vec<usize>,
    piece: usize,
    runs: u32,
}

/// How many steps running a Redraw stroke with no snap may meet the same piece of the old line,
/// after the step that came to it, before the next marks a corner.
pub const REDRAW_CORNER_RUNS: u32 = 2;

/// Where a Redraw step's pen is (the three points it lays the line along), where it meets the
/// old line, and how far the blends reach.
struct RedrawStep {
    p0: Vec2,
    p1: Vec2,
    p2: Vec2,
    q: Vec2,
    s: f32,
    a: f32,
    total: f32,
    cap: f32,
    first: bool,
    hold_start: bool,
    hold_end: bool,
    closed: bool,
}

impl RedrawStep {
    /// Where the sample `u` pixels along the old line, now at `v`, goes this step (none: it stays).
    fn moved(&self, u: f32, v: Vec2) -> Option<Vec2> {
        if self.closed {
            return self.moved_round(u, v);
        }
        let RedrawStep { p0, p1, p2, q, s, a, total, cap, first, hold_start, hold_end, .. } = *self;
        let shift = |w: f32| v + (p2 - q) * w;
        let cos = |x: f32| (std::f32::consts::FRAC_PI_2 * x).cos();
        // between where the stroke was and where it is: on the curve through the pen's points
        let laid = || {
            if (hold_start && u <= REDRAW_NEAR) || (hold_end && u >= total - REDRAW_NEAR) {
                return None;
            }
            let t = (u - a) / (s - a);
            let r = 1.0 - t;
            Some(p0 * (r * r) + p1 * (2.0 * t * r) + p2 * (t * t))
        };
        // up to two caps on past the stroke: pulled after it, cos² falling off (cos when a held
        // end is within one cap)
        let ahead = || {
            let mut end = s + 2.0 * cap;
            if end <= u || (hold_end && u >= total - REDRAW_NEAR) {
                return None;
            }
            if hold_end && end > total {
                end = total;
            }
            let b = end - s;
            if b <= 0.0 {
                return None;
            }
            let c = cos((u - s) / b);
            Some(shift(if b <= cap && hold_end { c } else { c * c }))
        };
        let behind = || {
            let from = s - 2.0 * cap;
            if from >= u || (hold_start && u <= REDRAW_NEAR) {
                return None;
            }
            let start = if from < 0.0 && hold_start { 0.0 } else { from };
            let b = s - start;
            if b <= 0.0 {
                return None;
            }
            let c = cos((s - u) / b);
            Some(shift(if b > cap || !hold_start { c * c } else { c }))
        };
        if s > a + REDRAW_NEAR {
            // on along the line
            if u >= s {
                ahead()
            } else if first {
                behind()
            } else if a < u {
                laid()
            } else {
                None
            }
        } else if a - REDRAW_NEAR <= s {
            // still: near a free end within a cap, that end's side halfway to the pen
            if !hold_start && s > REDRAW_NEAR && s < cap && s < total * 0.5 {
                return if u > s { None } else { Some((p2 + v) * 0.5) };
            }
            if !hold_end && s < total - REDRAW_NEAR && s > total * 0.5 && total - s < cap {
                return if u < s { None } else { Some((p2 + v) * 0.5) };
            }
            if u < s - REDRAW_NEAR {
                behind()
            } else if u <= s + REDRAW_NEAR {
                Some(p2)
            } else {
                ahead()
            }
        } else if u <= s {
            // back along the line
            behind()
        } else if first {
            ahead()
        } else if a <= u {
            None
        } else {
            laid()
        }
    }

    /// The same on a closed line, `total` round, nothing held: the stroke went from `a` to `s`
    /// the shorter way round (past the line's start when that is shorter). The half of the loop
    /// the pen heads into (on from it when the stroke goes on along the line, back when it goes
    /// back, both halves when it stands still) is pulled after it by cos² of the distance round,
    /// over up to two caps but at most the loop; the other half is pulled so on the first step,
    /// and later only the stretch the stroke passed over moves, laid on the pen's curve. A stroke
    /// round past the line's start lays the stretch it passed over (round the start) on the curve
    /// at every step and splits the rest of the loop at the loop's middle place, not opposite the
    /// pen.
    fn moved_round(&self, u: f32, v: Vec2) -> Option<Vec2> {
        let RedrawStep { p0, p1, p2, q, s, a, total: l, cap, first, .. } = *self;
        let h = 0.5 * l;
        let reach = 2.0 * h.min(cap);
        let pull = |d: f32| {
            if d >= reach {
                return None;
            }
            let c = (std::f32::consts::FRAC_PI_2 * d / reach).cos();
            Some(v + (p2 - q) * (c * c))
        };
        // on from the pen (to higher places, round past the line's start) and back from it
        let ahead = || pull(if u >= s { u - s } else { l + u - s });
        let behind = || pull(if u > s { l + s - u } else { s - u });
        let laid = |t: f32| {
            let r = 1.0 - t;
            Some(p0 * (r * r) + p1 * (2.0 * t * r) + p2 * (t * t))
        };
        if s > a + REDRAW_NEAR {
            if s - a < h {
                // on along the line
                if u >= s {
                    if u <= s + h {
                        ahead()
                    } else if first {
                        behind()
                    } else {
                        None
                    }
                } else if u <= s - h {
                    ahead()
                } else if first {
                    behind()
                } else if a < u {
                    laid((u - a) / (s - a))
                } else {
                    None
                }
            } else if a <= u && u <= s {
                // back round past the start
                if u > h {
                    behind()
                } else if first {
                    ahead()
                } else {
                    None
                }
            } else {
                let span = l + a - s;
                laid(if u >= a { (a + l - u) / span } else { (a - u) / span })
            }
        } else if s < a - REDRAW_NEAR {
            if a - s < h {
                // back along the line
                if u > s && u < s + h {
                    if first {
                        ahead()
                    } else if a <= u {
                        None
                    } else {
                        laid((u - a) / (s - a))
                    }
                } else if u >= s - h {
                    behind()
                } else if first {
                    ahead()
                } else {
                    None
                }
            } else if s <= u && u <= a {
                // on round past the start
                if u < h {
                    ahead()
                } else if first {
                    behind()
                } else {
                    None
                }
            } else {
                let span = l + s - a;
                laid(if u <= a { (l + u - a) / span } else { (u - a) / span })
            }
        } else if u < s - REDRAW_NEAR {
            // still
            if u <= s - h { ahead() } else { behind() }
        } else if u <= s + REDRAW_NEAR {
            Some(p2)
        } else if u < s + h {
            ahead()
        } else {
            behind()
        }
    }
}

/// The segment (path samples `i` and `i + 1`) of `path` among `from..to` nearest point `p`, how
/// far along it (0..1) and how far from `p`; the first found on a tie.
fn nearest_segment(path: &[PathPoint], p: Vec2, from: usize, to: usize) -> Option<(usize, f32, f32)> {
    let mut best: Option<(usize, f32, f32)> = None;
    for i in from..to {
        let (Some(a), Some(b)) = (path.get(i), path.get(i + 1)) else { break };
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 1e-9 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let d = (a.x + dx * t - p.x).hypot(a.y + dy * t - p.y);
        if best.is_none_or(|b| d < b.2) {
            best = Some((i, t, d));
        }
    }
    best
}

impl Redrawing {
    /// Starts redrawing `line` from canvas point `press` (where it meets the line is where the
    /// stroke starts). None for a line of fewer than two samples.
    pub fn new(line: Arc<VectorStroke>, press: Vec2) -> Option<Redrawing> {
        let n = line.path.len();
        if n < 2 {
            return None;
        }
        let (seg, t, _) = nearest_segment(&line.path, press, 0, n - 1)?;
        let along = lengths(&line.path);
        let total = along.last().copied().unwrap_or(0.0);
        let at = Self::position(&along, seg, t);
        let closed = closed_path(&line.path, total);
        let controls = line.controls();
        let piece = piece_of(&controls, seg);
        Some(Redrawing {
            line: (*line).clone(),
            original: line,
            along,
            total,
            at,
            seg,
            closed,
            controls,
            piece,
            runs: 0,
        })
    }

    /// The control point of the old line's piece `piece` nearer where the stroke meets it at `s`
    /// pixels along (its start up to half way along the piece, else its end) made a corner of
    /// the line being redrawn (and a control point, should it not stay one as the line moves);
    /// the line's ends are corners already. True when it was not one before.
    fn mark_corner(&mut self, piece: usize, s: f32) -> bool {
        let (Some(&c0), c1) = (self.controls.get(piece), self.controls.get(piece + 1).copied()) else { return false };
        let at = |i: usize| self.along.get(i).copied().unwrap_or(0.0);
        let at_end = c1.is_some_and(|c1| {
            let len = at(c1) - at(c0);
            len > 0.0 && (s - at(c0)) / len > 0.5
        });
        let i = match (at_end, c1) {
            (true, Some(c1)) => c1,
            _ => c0,
        };
        let last = self.line.path.len().saturating_sub(1);
        if i == 0 || i >= last || self.line.corners.contains(&i) {
            return false;
        }
        if !self.line.pins.contains(&i) {
            self.line.pins.push(i);
        }
        self.line.corners.push(i);
        true
    }

    /// How far along the old line segment `seg` is at `t` of its way.
    fn position(along: &[f32], seg: usize, t: f32) -> f32 {
        let (a, b) = (along.get(seg).copied().unwrap_or(0.0), along.get(seg + 1).copied().unwrap_or(0.0));
        a + (b - a) * t
    }

    /// The line as redrawn so far.
    pub fn line(&self) -> &VectorStroke {
        &self.line
    }

    /// The line as it was.
    pub fn original(&self) -> &Arc<VectorStroke> {
        &self.original
    }

    /// One step of the stroke (canvas points `pen`: the one before last, the last and the new
    /// one; `steps` the step's number, 1 for the first once the pen has moved twice). The
    /// pen's path is the curve from the middle of its first two points to the middle of its last
    /// two, bent toward the middle one: where that ends meets the old line at `s` (sought over the
    /// whole line at first, then within a quarter of its samples either side of the last place).
    /// The samples the stroke passed over since the last step are laid on that curve (on the
    /// first step, and while the pen stays put, pulled after it instead); those up to two `cap`s
    /// on are pulled by how far the curve's end is from the line there, by cos² of their distance
    /// along the line (and those behind too on the first step). `fix` holds the ends
    /// ([`FIX_BOTH_ENDS`]: a step meeting the line within 0.01 px of an end does nothing; with
    /// [`FIX_EITHER_END`] the end farther from `s` is held). Where the stroke reaches a free end,
    /// `snap` may move the curve's end (Connect line). A closed line is sought whole at every
    /// step, holds nothing and has no end to snap (see `RedrawStep::moved_round`).
    ///
    /// From the second step on, the control point nearer where the stroke meets the old line
    /// (of the piece between two control points it meets) is made a corner: when the pen's
    /// point came from a snap, as `corner` says (`Some`: the snap's own corners, as the grid's
    /// turns); with no snap (`None`), when the stroke has met the same piece more than
    /// [`REDRAW_CORNER_RUNS`] steps running after the step that came to it. True when a sample
    /// moved or a corner was made.
    pub fn step(
        &mut self,
        pen: [Vec2; 3],
        steps: u32,
        fix: u8,
        cap: f32,
        snap: &dyn Fn(Vec2) -> Option<Vec2>,
        corner: Option<bool>,
    ) -> bool {
        let [before, last, new] = pen;
        let n = self.original.path.len();
        let (from, to) = if steps >= 2 && n >= 9 && !self.closed {
            let q = n / 4;
            (self.seg.checked_sub(q).filter(|f| *f >= 1).unwrap_or(0), (self.seg + q).min(n - 1))
        } else {
            (0, n - 1)
        };
        let mut p2 = (last + new) * 0.5;
        let Some((seg, t, _)) = nearest_segment(&self.original.path, p2, from, to) else { return false };
        self.seg = seg;
        let s = Self::position(&self.along, seg, t);
        // a corner where the snap says, or where the pen stays on one piece (before the ends'
        // holds are looked at: a corner is made even on a step they refuse)
        let piece = piece_of(&self.controls, seg);
        let corner = steps >= 2
            && match corner {
                Some(c) => c,
                None if piece == self.piece => {
                    self.runs += 1;
                    self.runs > REDRAW_CORNER_RUNS
                }
                None => {
                    self.runs = 0;
                    false
                }
            };
        self.piece = piece;
        let marked = corner && self.mark_corner(piece, s);
        let on = |path: &[PathPoint]| match (path.get(seg), path.get(seg + 1)) {
            (Some(a), Some(b)) => Some(Vec2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)),
            (Some(a), None) => Some(Vec2::new(a.x, a.y)),
            _ => None,
        };
        // the old line's point there at first, then the redrawn line's
        let Some(q) = (if steps >= 2 { on(&self.line.path) } else { on(&self.original.path) }) else { return false };
        let total = self.total;
        let (near_start, near_end) = (s < REDRAW_NEAR, s > total - REDRAW_NEAR);
        let (hold_start, hold_end, end) = match fix {
            _ if self.closed => (false, false, None),
            FIX_BOTH_ENDS if near_start || near_end => return marked,
            FIX_BOTH_ENDS => (true, true, None),
            FIX_EITHER_END => {
                let hold_start = s > total - s;
                if (hold_start && near_start) || (!hold_start && near_end) {
                    return marked;
                }
                let end = if !hold_start && near_start {
                    Some(0)
                } else if hold_start && near_end {
                    Some(n - 1)
                } else {
                    None
                };
                (hold_start, !hold_start, end)
            }
            _ => (
                false,
                false,
                if near_start {
                    Some(0)
                } else if near_end {
                    Some(n - 1)
                } else {
                    None
                },
            ),
        };
        if let Some(i) = end
            && let Some(e) = self.line.path.get(i)
            && let Some(to) = snap(Vec2::new(e.x, e.y))
        {
            p2 = to;
        }
        let k = RedrawStep {
            p0: (before + last) * 0.5,
            p1: last,
            p2,
            q,
            s,
            a: self.at,
            total,
            cap: if cap.is_finite() { cap.max(0.0) } else { 0.0 },
            first: steps == 1,
            hold_start,
            hold_end,
            closed: self.closed,
        };
        let mut moved = false;
        for (p, u) in self.line.path.iter_mut().zip(&self.along) {
            if let Some(v) = k.moved(*u, Vec2::new(p.x, p.y))
                && v.is_finite()
                && (v.x != p.x || v.y != p.y)
            {
                (p.x, p.y) = (v.x, v.y);
                moved = true;
            }
        }
        // a closed line's last sample is its first
        if self.closed
            && let Some((x, y)) = self.line.path.first().map(|p| (p.x, p.y))
            && let Some(e) = self.line.path.last_mut()
        {
            (e.x, e.y) = (x, y);
        }
        self.at = s;
        moved || marked
    }
}

/// The piece (between control points `k` and `k + 1` of `controls`) that holds path segment
/// `seg`.
fn piece_of(controls: &[usize], seg: usize) -> usize {
    controls.iter().rposition(|c| *c <= seg).unwrap_or(0)
}

/// Where Connect line takes the end of a line being redrawn that is at `end`: the nearest end or
/// corner of `others` closer than `reach` canvas pixels, else the nearest place on one of their
/// paths closer than that.
pub fn redraw_snap(others: &[Arc<VectorStroke>], end: Vec2, reach: f32) -> Option<Vec2> {
    if !(reach.is_finite() && reach > 0.0) {
        return None;
    }
    let mut best: Option<(f32, Vec2)> = None;
    for s in others {
        let last = s.path.len().saturating_sub(1);
        let points = [0, last].into_iter().chain(s.corners.iter().copied());
        for p in points.filter_map(|i| s.path.get(i)) {
            let d = (p.x - end.x).hypot(p.y - end.y);
            if d < best.map_or(reach, |b| b.0) {
                best = Some((d, Vec2::new(p.x, p.y)));
            }
        }
    }
    if best.is_none() {
        for s in others {
            if let Some((i, t, d)) = nearest_segment(&s.path, end, 0, s.path.len().saturating_sub(1))
                && d < best.map_or(reach, |b| b.0)
                && let (Some(a), Some(b)) = (s.path.get(i), s.path.get(i + 1))
            {
                best = Some((d, Vec2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)));
            }
        }
    }
    best.map(|b| b.1)
}

/// How far (canvas pixels) the pen's place on the line must move from the press before Redraw
/// vector line width sets its first width, and how near (a share of the piece) the pen must come
/// to a sample for that sample to count as reached.
const WIDTH_REDRAW_START: f32 = 2.0;
const WIDTH_REDRAW_REACH: f32 = 0.05;
/// At the release the widths are laid straight over a quarter of the redrawn stretch at each end,
/// 200 canvas pixels at most.
const WIDTH_REDRAW_EASE: f32 = 0.25;
const WIDTH_REDRAW_EASE_MAX: f32 = 200.0;

/// The sample of `path` nearer where point `p` meets it, how far from it (a share of the piece, at
/// most a half) and the place met.
fn nearer_sample(path: &[PathPoint], p: Vec2) -> Option<(usize, f32, Vec2)> {
    if let [only] = path {
        return Some((0, 0.0, Vec2::new(only.x, only.y)));
    }
    let (i, t, _) = nearest_segment(path, p, 0, path.len().saturating_sub(1))?;
    let (a, b) = (path.get(i)?, path.get(i + 1)?);
    let at = Vec2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
    Some(if t > 0.5 { (i + 1, 1.0 - t, at) } else { (i, t, at) })
}

/// A Redraw vector line width drag on one line: the pen sets the line's width at the samples it
/// passes (the brush's size times the pen's pressure share), going straight from sample to sample.
/// The samples it has been over, with one either side, are kept: the release eases the stretch
/// they make into the line round it. On a closed line the samples count round the loop (its last,
/// the first again, follows the first) and the pen goes the shorter way round.
#[derive(Clone, Debug, PartialEq)]
pub struct WidthRedrawing {
    line: VectorStroke,
    press: Vec2,
    current: usize,
    started: bool,
    last: f32,
    visited: Vec<bool>,
    /// A closed line's sample count round the loop (none: an open line).
    ring: Option<usize>,
}

impl WidthRedrawing {
    /// Starts on `line` from canvas point `press` with the width the pen lays there (`width`,
    /// pixels, the last width until the pen sets one): where the press meets the line is where
    /// the pen starts, the sample nearer there the first. None for a line with no samples.
    pub fn new(line: &VectorStroke, press: Vec2, width: f32) -> Option<WidthRedrawing> {
        let (current, _, at) = nearer_sample(&line.path, press)?;
        let n = line.path.len();
        let ring = closed_path(&line.path, length(&line.path)).then_some(n - 1);
        let mut r = WidthRedrawing {
            line: line.clone(),
            press: at,
            current,
            started: false,
            last: width,
            visited: vec![false; ring.unwrap_or(n)],
            ring,
        };
        r.current = r.wrap(current);
        Some(r)
    }

    /// The line as redrawn so far.
    pub fn line(&self) -> &VectorStroke {
        &self.line
    }

    /// Sample `i` counted round a closed line's loop.
    fn wrap(&self, i: usize) -> usize {
        self.ring.filter(|r| *r > 0).map_or(i, |r| i % r)
    }

    /// How many samples the line has (a closed line's last, its first again, not counted).
    fn count(&self) -> usize {
        self.visited.len()
    }

    /// The sample after `i` and before it (round a closed line; none past an open line's end).
    fn next(&self, i: usize) -> Option<usize> {
        match self.ring {
            Some(r) => Some((i + 1) % r.max(1)),
            None => (i + 1 < self.line.path.len()).then_some(i + 1),
        }
    }

    fn prev(&self, i: usize) -> Option<usize> {
        match self.ring {
            Some(r) => Some((i + r.max(1) - 1) % r.max(1)),
            None => i.checked_sub(1),
        }
    }

    /// The sample `j` on from `i`, going up (`up`) or down the line (round a closed one).
    fn walk(&self, i: usize, j: usize, up: bool) -> usize {
        match (self.ring, up) {
            (Some(r), true) => (i + j) % r.max(1),
            (Some(r), false) => (i + r.max(1) - j % r.max(1)) % r.max(1),
            (None, true) => i + j,
            (None, false) => i.saturating_sub(j),
        }
    }

    fn mark(&mut self, i: usize) {
        let i = self.wrap(i);
        if let Some(v) = self.visited.get_mut(i) {
            *v = true;
        }
    }

    /// Sample `i`'s width share (and a closed line's last sample's with its first).
    fn set_share(&mut self, i: usize, share: f32) {
        let again = (i == 0).then_some(self.ring).flatten();
        for k in [Some(i), again].into_iter().flatten() {
            if let Some(p) = self.line.path.get_mut(k) {
                p.scale = share;
            }
        }
    }

    fn share(&self, i: usize) -> f32 {
        self.line.path.get(i).map_or(0.0, |p| p.scale)
    }

    /// The width share that lays `width` pixels.
    fn share_for(&self, width: f32) -> Option<f32> {
        let size = self.line.settings.size_px();
        (size.is_finite() && size > 0.0 && width.is_finite()).then(|| (width.max(0.0) / size).min(100.0))
    }

    /// Sets sample `i`'s width (pixels) when `inside` (the selection) holds the sample. True when
    /// it changed.
    fn set_width(&mut self, i: usize, width: f32, inside: &dyn Fn(Vec2) -> bool) -> bool {
        let (Some(share), Some(p)) = (self.share_for(width), self.line.path.get(i)) else { return false };
        if p.scale == share || !inside(Vec2::new(p.x, p.y)) {
            return false;
        }
        self.set_share(i, share);
        true
    }

    /// The pen at canvas point `pen` laying width `width` (pixels). At first nothing, until the
    /// pen's place on the line is more than 2 px from the press's: then the first sample takes the
    /// width (when it is another; else the width laid at the press stays the last). Afterwards,
    /// once the sample nearer the pen's place is another one, the samples from the last one to it
    /// (to its neighbour on the way when the pen is not within 0.05 of a piece of it; the shorter
    /// way round a closed line) take widths going straight, sample by sample, from the last width
    /// to this one, and are kept for the release with one more either side. Samples `inside` (the
    /// selection) does not hold keep their widths. True when the pen moved on to other samples
    /// (or, at first, a width changed).
    pub fn step(&mut self, pen: Vec2, width: f32, inside: &dyn Fn(Vec2) -> bool) -> bool {
        let Some((near, off, at)) = nearer_sample(&self.line.path, pen) else { return false };
        let near = self.wrap(near);
        if !self.started {
            if at.distance(self.press) <= WIDTH_REDRAW_START {
                return false;
            }
            self.started = true;
            let now = self.line.path.get(self.current).map(|p| p.scale);
            if self.share_for(width).is_none() || self.share_for(width) == now {
                return false;
            }
            self.last = width;
            return self.set_width(self.current, width, inside);
        }
        let from = self.current;
        if near == from {
            return false;
        }
        let mut up = near > from;
        let mut count = near.abs_diff(from);
        if let Some(r) = self.ring
            && 2 * count > r
        {
            // the other way round is shorter
            (up, count) = (!up, r - count);
        }
        let end = if off < WIDTH_REDRAW_REACH {
            near
        } else {
            count -= 1;
            self.walk(from, count, up)
        };
        if count == 0 {
            return false;
        }
        for j in 0..=count {
            let i = self.walk(from, j, up);
            let w = self.last + (width - self.last) * j as f32 / count as f32;
            self.set_width(i, w, inside);
            self.mark(i);
        }
        // one more either side of the stretch
        let (before, after) = if up { (self.prev(from), self.next(end)) } else { (self.next(from), self.prev(end)) };
        for i in [before, after].into_iter().flatten() {
            self.mark(i);
        }
        (self.current, self.last) = (end, width);
        true
    }

    /// The first and last of the samples kept (in the line's order; round a closed line's start
    /// when they run over it).
    fn kept_stretch(&self) -> Option<(usize, usize)> {
        let v = &self.visited;
        let first = v.iter().position(|k| *k)?;
        let end = first + v.iter().skip(first).take_while(|k| **k).count() - 1;
        if self.ring.is_none() {
            return Some((first, v.iter().rposition(|k| *k).unwrap_or(end)));
        }
        if !v.iter().skip(end + 1).any(|k| *k) {
            return Some((first, end));
        }
        // the stretch runs round the start: back from its end over the loop's start
        let mut start = end;
        for j in 1..self.count() {
            let i = self.walk(end, j, false);
            if !v.get(i).copied().unwrap_or(false) {
                break;
            }
            start = i;
        }
        Some((start, end))
    }

    /// The piece of the line after sample `i` (on a closed line the last runs round to the
    /// first), pixels; none after an open line's end.
    fn piece_after(&self, i: usize) -> f32 {
        match (self.line.path.get(i), self.line.path.get(i + 1)) {
            (Some(a), Some(b)) => a.distance(b),
            _ => 0.0,
        }
    }

    /// The drag ends: over a quarter of the kept stretch's length (with the piece after its last
    /// sample; 200 px at most) from each of its ends, the widths are laid straight, sample by
    /// sample, from that end's to the width there: from the first sample, up to the first whose
    /// next piece ends past that length; from the last, back to the first that far from it. True
    /// when a width changed.
    pub fn finish(&mut self) -> bool {
        let Some((a, b)) = self.kept_stretch() else { return false };
        let n = self.count();
        let mut length = 0.0;
        let mut i = a;
        for _ in 0..n {
            length += self.piece_after(i);
            if i == b || length > 4.0 * WIDTH_REDRAW_EASE_MAX {
                break;
            }
            let Some(k) = self.next(i) else { break };
            i = k;
        }
        let reach = (WIDTH_REDRAW_EASE * length).min(WIDTH_REDRAW_EASE_MAX);
        let before = self.line.clone();
        // from the first sample on
        let (mut to, mut steps, mut run) = (a, 0usize, self.piece_after(a));
        while to != b {
            let Some(k) = self.next(to) else { break };
            (to, steps) = (k, steps + 1);
            run += self.piece_after(to);
            if run > reach || steps >= n {
                break;
            }
        }
        self.ease(a, to, steps);
        // from the last sample back
        let (mut from, mut back, mut run) = (b, 0usize, 0.0);
        while from != a {
            let Some(k) = self.prev(from) else { break };
            (from, back) = (k, back + 1);
            run += self.piece_after(k);
            if run > reach || back >= n {
                break;
            }
        }
        self.ease(from, b, back);
        self.line != before
    }

    /// The `steps` samples from `s` on up to `e` take shares going straight from `s`'s to `e`'s.
    fn ease(&mut self, s: usize, e: usize, steps: usize) {
        if steps < 2 {
            return;
        }
        let (ws, we) = (self.share(s), self.share(e));
        for k in 1..steps {
            let i = self.walk(s, k, true);
            self.set_share(i, ws + (we - ws) * k as f32 / steps as f32);
        }
    }
}

/// The Simplify level's numbers: the tolerance (canvas pixels) a merged piece may stray from the
/// line, max(0.1 L², 0.2); the passes, three more than min(⌊L / 5⌋, 7); and how much the tolerance
/// falls before each pass, ⌊L / (min(⌊L / 5⌋, 7) + 4)⌋ (level 10: 9, 8, 7, 6 and 5 px over five
/// passes).
pub fn simplify_numbers(level: u32) -> (f32, u32, f32) {
    let l = level.clamp(1, 100);
    let p = (l / 5).min(7);
    ((0.1 * (l * l) as f32).max(0.2), p + 3, (l / (p + 4)) as f32)
}

/// Whether the line turns at `b` (between `a` and `c`) sharply enough to stay a corner when
/// simplified with tolerance `tolerance`: a piece of nothing, a turn past 90°, or a turn past the
/// limit for the pieces' length (cosine 0.8 / 0.7 / 0.6 / 0.5 / 0.4 under 1 / 3 / 10 / 30 / more
/// pixels) that folds back or strays 0.3 × the tolerance from the chord.
pub fn sharp_turn(a: Vec2, b: Vec2, c: Vec2, tolerance: f32) -> bool {
    let (l1, l2) = (a.distance(b), b.distance(c));
    if l1 < 1e-4 || l2 < 1e-4 {
        return true;
    }
    let cos = ((b - a) * (1.0 / l1)).dot((c - b) * (1.0 / l2));
    let s = l1 + l2;
    let limit = match s {
        s if s < 1.0 => 0.8,
        s if s < 3.0 => 0.7,
        s if s < 10.0 => 0.6,
        s if s < 30.0 => 0.5,
        _ => 0.4,
    };
    if cos > limit {
        return false;
    }
    if cos < 0.0 {
        return true;
    }
    let chord = a.distance(c);
    let off = if chord > 1e-6 { ((b - a).cross(c - a) / chord).abs() } else { l1 };
    chord < 0.5 * s || off >= 0.3 * tolerance
}

/// How far point `p` is from the polyline through `pts`.
fn to_polyline(p: Vec2, pts: &[Vec2]) -> f32 {
    let mut best = f32::INFINITY;
    for w in pts.windows(2) {
        let [a, b] = w else { continue };
        let d = *b - *a;
        let l2 = d.dot(d);
        let t = if l2 > 1e-9 { ((p - *a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
        best = best.min(p.distance(*a + d * t));
    }
    if pts.len() == 1
        && let Some(a) = pts.first()
    {
        best = p.distance(*a);
    }
    best
}

impl VectorStroke {
    /// The curve from control point `k` to `k + 1` of `controls` (the corners among them
    /// `corners`), as points along it.
    fn span_points(&self, controls: &[usize], corners: &[usize], k: usize) -> Vec<Vec2> {
        let corner =
            |j: usize| j == 0 || j + 1 >= controls.len() || controls.get(j).is_some_and(|i| corners.contains(i));
        let (Some(&a), Some(&b)) = (controls.get(k), controls.get(k + 1)) else { return Vec::new() };
        let (Some(pa), Some(pb)) = (self.path.get(a), self.path.get(b)) else { return Vec::new() };
        let p0 = Vec2::new(pa.x, pa.y);
        let p3 = Vec2::new(pb.x, pb.y);
        let p1 = self.handles_as(controls, k, corner(k)).1;
        let p2 = self.handles_as(controls, k + 1, corner(k + 1)).0;
        let n = (b - a).clamp(4, 64);
        (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let u = 1.0 - t;
                p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t)
            })
            .collect()
    }

    /// Whether the line's path stays within `tolerance` of the curves of `controls` (corners
    /// `corners`) on spans `from..to` (control point numbers).
    fn spans_fit(&self, controls: &[usize], corners: &[usize], from: usize, to: usize, tolerance: f32) -> bool {
        (from..to).all(|k| {
            let pts = self.span_points(controls, corners, k);
            let (Some(&a), Some(&b)) = (controls.get(k), controls.get(k + 1)) else { return true };
            let Some(run) = self.path.get(a..=b) else { return true };
            let run: Vec<Vec2> = run.iter().map(|p| Vec2::new(p.x, p.y)).collect();
            // both ways: the line near the curve, and the curve near the line (no loop or bulge)
            run.iter().all(|p| to_polyline(*p, &pts) <= tolerance)
                && pts.iter().all(|q| to_polyline(*q, &run) <= tolerance)
        })
    }

    /// The line simplified at `level` (Simplify vector line): neighbouring pieces merged into one
    /// curve wherever the merged curve stays within the tolerance of the line, in up to the
    /// level's passes (see [`simplify_numbers`]), each piece merged at most once a pass, the
    /// tolerance falling before each pass and a pass that merges nothing ending it. Sharp turns
    /// (see [`sharp_turn`]) and corners stay corners unless `smooth_corners`, when every point
    /// may go and those kept are smooth. Only control points within path samples `span` (all of
    /// them when none) may go. The line keeps its kept control points (it is `fitted`) and its
    /// path runs along their curves where something went. None when nothing went.
    pub fn simplified(&self, level: u32, smooth_corners: bool, span: Option<(usize, usize)>) -> Option<VectorStroke> {
        self.simplified_as(level, smooth_corners, span, None)
    }

    /// [`VectorStroke::simplified`] with Simplify's change of kind: with `kind` the line becomes
    /// that kind and the tolerance (and its fall) is [`CurveKind::change_tolerance`] times
    /// larger. Straight pieces are laid straight between the kept control points. The line is
    /// returned when only its kind changed (GUESS).
    pub fn simplified_as(
        &self,
        level: u32,
        smooth_corners: bool,
        span: Option<(usize, usize)>,
        kind: Option<CurveKind>,
    ) -> Option<VectorStroke> {
        let start = self.controls();
        if start.len() <= 2 {
            return kind.filter(|k| *k != self.curve).map(|k| self.with_kind(k));
        }
        let (mut tolerance, passes, mut drop) = simplify_numbers(level);
        if let Some(k) = kind {
            let f = k.change_tolerance();
            tolerance *= f;
            drop *= f;
        }
        // the corners that stay: those set, and the sharp turns of the line's outline
        let mut corners: Vec<usize> = Vec::new();
        if !smooth_corners {
            corners.extend(self.corners.iter().copied().filter(|c| start.contains(c)));
            let outline = if self.fitted { start.clone() } else { self.turns() };
            let at = |i: usize| self.path.get(i).map(|p| Vec2::new(p.x, p.y));
            for w in outline.windows(3) {
                let [a, b, c] = w else { continue };
                if let (Some(pa), Some(pb), Some(pc)) = (at(*a), at(*b), at(*c))
                    && start.contains(b)
                    && sharp_turn(pa, pb, pc, tolerance)
                {
                    corners.push(*b);
                }
            }
        }
        let free = |i: usize| span.is_none_or(|(a, b)| i >= a && i <= b);
        let mut keep = start.clone();
        tolerance -= drop;
        for _ in 0..passes {
            let mut merged = false;
            let mut k = 1;
            while k + 1 < keep.len() {
                let Some(&i) = keep.get(k) else { break };
                if !corners.contains(&i) && free(i) {
                    let mut trial = keep.clone();
                    trial.remove(k);
                    // the merged piece and the two either side (their handles move with it)
                    let (from, to) = (k.saturating_sub(2), (k + 1).min(trial.len().saturating_sub(1)));
                    if self.spans_fit(&trial, &corners, from, to, tolerance.max(0.0)) {
                        keep = trial;
                        merged = true;
                    }
                }
                // the piece just merged waits for the next pass
                k += 1;
            }
            if !merged {
                break;
            }
            tolerance -= drop;
        }
        if keep.len() == start.len() {
            return kind.filter(|k| *k != self.curve).map(|k| self.with_kind(k));
        }
        let mut out = self.clone();
        out.fitted = true;
        out.curve = kind.unwrap_or_else(|| self.curve.simplified());
        let last = self.path.len().saturating_sub(1);
        out.pins = keep.iter().copied().filter(|i| *i != 0 && *i != last).collect();
        out.corners = keep.iter().copied().filter(|i| corners.contains(i) && *i != 0 && *i != last).collect();
        // the path laid along the curves that changed (and those beside them)
        let new_span = |k: usize| match (keep.get(k), keep.get(k + 1)) {
            (Some(a), Some(b)) => start.iter().position(|s| s == a).is_none_or(|j| start.get(j + 1) != Some(b)),
            _ => false,
        };
        let controls = out.controls();
        for k in 0..keep.len().saturating_sub(1) {
            if new_span(k) || (k > 0 && new_span(k - 1)) || new_span(k + 1) {
                out.reshape_span(&controls, k);
            }
        }
        if out.curve == CurveKind::Polyline && kind.is_some() {
            out.lay_straight();
        }
        Some(out)
    }

    /// The same line made of kind `kind`; straight pieces lie straight between its control
    /// points.
    fn with_kind(&self, kind: CurveKind) -> VectorStroke {
        let mut out = self.clone();
        out.curve = kind;
        if kind == CurveKind::Polyline {
            // its control points kept as they are, then the pieces between laid straight
            let last = out.path.len().saturating_sub(1);
            out.pins = out.controls().into_iter().filter(|i| *i != 0 && *i != last).collect();
            out.fitted = true;
            out.lay_straight();
        }
        out
    }

    /// The path laid straight between each two control points, the widths and fades staying.
    fn lay_straight(&mut self) {
        let controls = self.controls();
        for w in controls.windows(2) {
            let [a, b] = w else { continue };
            let (Some(pa), Some(pb)) = (self.path.get(*a).copied(), self.path.get(*b).copied()) else { continue };
            for i in a + 1..*b {
                let t = (i - a) as f32 / (b - a) as f32;
                if let Some(p) = self.path.get_mut(i) {
                    p.x = pa.x + (pb.x - pa.x) * t;
                    p.y = pa.y + (pb.y - pa.y) * t;
                }
            }
        }
    }

    /// The line run the other way round.
    fn reversed(&self) -> VectorStroke {
        let n = self.path.len();
        let mut out = self.clone();
        out.path.reverse();
        let t_end = self.path.last().map_or(0.0, |p| p.time);
        for p in &mut out.path {
            p.time = t_end - p.time;
        }
        let flip = |v: &[usize]| v.iter().filter(|i| **i < n).map(|i| n - 1 - i).collect();
        out.pins = flip(&self.pins);
        out.corners = flip(&self.corners);
        out
    }

    /// `self` with `next` joined on at its end (both run toward and away from the join).
    fn joined(&self, next: &VectorStroke) -> VectorStroke {
        let mut out = self.clone();
        let offset = out.path.len();
        let (t_end, t0) = (out.path.last().map_or(0.0, |p| p.time), next.path.first().map_or(0.0, |p| p.time));
        out.path.extend(next.path.iter().map(|p| PathPoint { time: t_end + 0.001 + (p.time - t0), ..*p }));
        out.pins.extend(next.pins.iter().map(|i| i + offset));
        out.corners.extend(next.corners.iter().map(|i| i + offset));
        if out.fitted || next.fitted {
            // both lines' control points stay
            if !self.fitted {
                out.pins.extend(self.controls());
            }
            if !next.fitted {
                out.pins.extend(next.controls().into_iter().map(|i| i + offset));
            }
            out.pins.extend([offset.saturating_sub(1), offset]);
            out.fitted = true;
        }
        if let (Some(a), Some(b)) = (&self.held, &next.held) {
            out.held = Some(Arc::new(a.joined(b)));
        }
        out
    }
}

/// Connect vector lines: lines of `lines` whose ends both lie where `inside` says and are within
/// `reach` canvas pixels of each other joined into one, the nearest ends first, again and again
/// while any are left (a line's own two ends are never joined); only lines drawn alike (the same
/// sub tool settings and colours) unless `different`. The lower line takes the joined one's place
/// and its settings. None when nothing joined.
pub fn connected(
    lines: &[Arc<VectorStroke>],
    inside: impl Fn(f32, f32) -> bool,
    reach: f32,
    different: bool,
) -> Option<Vec<Arc<VectorStroke>>> {
    let reach = if reach.is_finite() { reach.max(0.0) + 1e-6 } else { return None };
    let mut out: Vec<Arc<VectorStroke>> = lines.to_vec();
    let mut any = false;
    // each join takes a line away: as many rounds as lines at most
    for _ in 0..lines.len() {
        let ends = |s: &VectorStroke| -> [Option<(f32, f32)>; 2] {
            [s.path.first().map(|p| (p.x, p.y)), s.path.last().map(|p| (p.x, p.y))]
        };
        let mut best: Option<(f32, usize, usize, usize, usize)> = None;
        for (i, a) in out.iter().enumerate() {
            for (j, b) in out.iter().enumerate().skip(i + 1) {
                if !different && (a.settings != b.settings || a.colour != b.colour || a.sub != b.sub) {
                    continue;
                }
                for (ea, pa) in ends(a).into_iter().enumerate() {
                    for (eb, pb) in ends(b).into_iter().enumerate() {
                        let (Some(pa), Some(pb)) = (pa, pb) else { continue };
                        let d = (pa.0 - pb.0).hypot(pa.1 - pb.1);
                        if d <= reach && inside(pa.0, pa.1) && inside(pb.0, pb.1) && best.is_none_or(|b| d < b.0) {
                            best = Some((d, i, j, ea, eb));
                        }
                    }
                }
            }
        }
        let Some((_, i, j, ea, eb)) = best else { break };
        let (Some(a), Some(b)) = (out.get(i), out.get(j)) else { break };
        // the lower line runs into the join, the other away from it
        let a = if ea == 0 { a.reversed() } else { (**a).clone() };
        let b = if eb == 1 { b.reversed() } else { (**b).clone() };
        let line = Arc::new(a.joined(&b));
        out.remove(j);
        if let Some(slot) = out.get_mut(i) {
            *slot = line;
        }
        any = true;
    }
    any.then_some(out)
}

/// The top line of `strokes` (the last drawn) within `reach` canvas pixels of point (`x`, `y`).
pub fn line_at(strokes: &[Arc<VectorStroke>], x: f32, y: f32, reach: f32) -> Option<usize> {
    strokes.iter().enumerate().rev().find(|(_, s)| s.distance_to(x, y) <= reach).map(|(i, _)| i)
}

/// A vector layer's picture: its strokes painted in order onto a clear `width` × `height` raster.
pub fn render(strokes: &[Arc<VectorStroke>], width: u32, height: u32) -> Raster {
    let mut r = Raster::new(width, height);
    for s in strokes {
        s.paint(&mut r);
    }
    r.drop_clear_tiles();
    r
}

/// The paths of `strokes` alone, a pixel wide and opaque in each line's colour, on a clear `width` ×
/// `height` raster: what "Fill up to vector path" stops at on a vector layer, instead of the lines as
/// drawn (the official help: the line's centre). The parts faded to nothing and the lines drawn to erase
/// stop nothing (GUESS).
pub fn centre_lines(strokes: &[Arc<VectorStroke>], width: u32, height: u32) -> Raster {
    use crate::subtool::BlendMode;
    let mut out = Raster::new(width, height);
    let (w, h) = (width as f32, height as f32);
    for s in strokes.iter().filter(|s| !matches!(s.settings.ink.blend, BlendMode::Erase | BlendMode::EraseCompare)) {
        let ink = s.colour.with_alpha(1.0).premultiplied_bytes();
        let mut dot = |p: Vec2| {
            if p.x >= 0.0 && p.y >= 0.0 && p.x < w && p.y < h {
                out.set_pixel(p.x as u32, p.y as u32, ink);
            }
        };
        let mut last: Option<Vec2> = None;
        for p in &s.path {
            let to = Vec2::new(p.x, p.y);
            if p.opacity <= 0.0 || !to.is_finite() {
                last = None;
                continue;
            }
            let from = last.replace(to).unwrap_or(to);
            // (a stretch wholly past one side of the canvas passes none of it)
            let past = |a: f32, b: f32, side: f32| (a < 0.0 && b < 0.0) || (a >= side && b >= side);
            if past(from.x, to.x, w) || past(from.y, to.y, h) {
                continue;
            }
            // each step at most a pixel across or down: no way between two of its pixels but cornerwise
            let steps = (to.x - from.x).abs().max((to.y - from.y).abs()).ceil().clamp(1.0, 1e6) as usize;
            (0..=steps).for_each(|k| dot(from.lerp(to, k as f32 / steps as f32)));
        }
    }
    out
}

/// What the vector eraser takes away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VectorErase {
    TouchedAreas,
    UpToIntersection,
    WholeLine,
}

impl VectorErase {
    /// From the stored type (0 touched areas, 1 up to intersection, 2 whole line).
    pub fn from_code(c: i32) -> VectorErase {
        match c {
            1 => VectorErase::UpToIntersection,
            2 => VectorErase::WholeLine,
            _ => VectorErase::TouchedAreas,
        }
    }
}

/// One dab of the eraser: its centre and radius, canvas pixels.
pub type EraserDab = (f32, f32, f32);

/// `strokes` with what the eraser's dabs take away, as `kind` says. `others` are the lines of the
/// other vector layers the "up to intersection" eraser stops at too (empty unless "refer all
/// layers" is on). Strokes nothing touched stay the same (shared).
pub fn erase(
    strokes: &[Arc<VectorStroke>],
    eraser: &[EraserDab],
    kind: VectorErase,
    others: &[Arc<VectorStroke>],
) -> Vec<Arc<VectorStroke>> {
    let mut out = Vec::new();
    for (i, s) in strokes.iter().enumerate() {
        let w = s.half_width();
        let touched =
            |x: f32, y: f32, reach: f32| eraser.iter().any(|&(ex, ey, er)| (x - ex).hypot(y - ey) < er + reach);
        let hits: Vec<f32> = arc_hits(&s.path, eraser, w);
        if hits.is_empty() {
            out.push(s.clone());
            continue;
        }
        match kind {
            VectorErase::WholeLine => {}
            VectorErase::TouchedAreas => {
                // the parts whose centre line is under the eraser go
                let even = resample(&s.path, 1.0);
                let mut run: Vec<PathPoint> = Vec::new();
                for p in even {
                    if touched(p.x, p.y, 0.0) {
                        if run.len() > 1 {
                            out.push(Arc::new(s.with_path(std::mem::take(&mut run))));
                        }
                        run.clear();
                    } else {
                        run.push(p);
                    }
                }
                if run.len() > 1 {
                    out.push(Arc::new(s.with_path(run)));
                }
            }
            VectorErase::UpToIntersection => {
                // the crossings with every other line, as distances along this one
                let mut cuts: Vec<f32> = Vec::new();
                for (j, o) in strokes.iter().enumerate() {
                    if j != i {
                        cuts.extend(crossings(&s.path, &o.path));
                    }
                }
                for o in others {
                    cuts.extend(crossings(&s.path, &o.path));
                }
                cuts.sort_by(f32::total_cmp);
                let total = length(&s.path);
                // each touch takes away the span between the crossings round it
                let mut gone: Vec<(f32, f32)> = hits
                    .iter()
                    .map(|&h| {
                        let from = cuts.iter().rev().find(|c| **c < h).copied().unwrap_or(0.0);
                        let to = cuts.iter().find(|c| **c > h).copied().unwrap_or(total);
                        (from, to)
                    })
                    .collect();
                gone.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut kept_from = 0.0;
                for (from, to) in gone {
                    if from > kept_from + 1e-3 {
                        let piece = sub_path(&s.path, kept_from, from);
                        if piece.len() > 1 {
                            out.push(Arc::new(s.with_path(piece)));
                        }
                    }
                    kept_from = kept_from.max(to);
                }
                if total > kept_from + 1e-3 {
                    let piece = sub_path(&s.path, kept_from, total);
                    if piece.len() > 1 {
                        out.push(Arc::new(s.with_path(piece)));
                    }
                }
            }
        }
    }
    out
}

/// Where along `path` (distances from its start) the eraser's dabs first meet its line (`reach`
/// either side of the path), one place per run of touching.
fn arc_hits(path: &[PathPoint], eraser: &[EraserDab], reach: f32) -> Vec<f32> {
    let even = resample(path, 1.0);
    let mut out = Vec::new();
    let mut inside = false;
    let mut along = 0.0;
    let mut prev: Option<&PathPoint> = None;
    for p in &even {
        if let Some(q) = prev {
            along += q.distance(p);
        }
        prev = Some(p);
        let hit = eraser.iter().any(|&(ex, ey, er)| (p.x - ex).hypot(p.y - ey) < er + reach);
        if hit && !inside {
            out.push(along);
        }
        inside = hit;
    }
    out
}

/// The path's length, pixels.
fn length(path: &[PathPoint]) -> f32 {
    path.windows(2).map(|w| if let [a, b] = w { a.distance(b) } else { 0.0 }).sum()
}

/// `path` with a point every `step` pixels or so (its own points kept).
fn resample(path: &[PathPoint], step: f32) -> Vec<PathPoint> {
    let mut out: Vec<PathPoint> = path.first().copied().into_iter().collect();
    for w in path.windows(2) {
        if let [a, b] = w {
            let n = (a.distance(b) / step).ceil().clamp(1.0, 100_000.0) as usize;
            for k in 1..=n {
                out.push(a.lerp(b, k as f32 / n as f32));
            }
        }
    }
    out
}

/// The part of `path` between distances `from` and `to` along it.
fn sub_path(path: &[PathPoint], from: f32, to: f32) -> Vec<PathPoint> {
    let mut out = Vec::new();
    let mut along = 0.0;
    for w in path.windows(2) {
        let [a, b] = w else { continue };
        let len = a.distance(b);
        let (s, e) = (along, along + len);
        if e >= from && s <= to && len > 0.0 {
            if out.is_empty() {
                out.push(a.lerp(b, ((from - s) / len).clamp(0.0, 1.0)));
            }
            if e <= to {
                out.push(*b);
            } else {
                out.push(a.lerp(b, ((to - s) / len).clamp(0.0, 1.0)));
                break;
            }
        }
        along = e;
    }
    out
}

/// Where `path` crosses `other`, as distances along `path`.
fn crossings(path: &[PathPoint], other: &[PathPoint]) -> Vec<f32> {
    let mut out = Vec::new();
    let mut along = 0.0;
    for w in path.windows(2) {
        let [a, b] = w else { continue };
        let len = a.distance(b);
        for v in other.windows(2) {
            let [c, d] = v else { continue };
            if let Some(t) = segment_cross((a.x, a.y), (b.x, b.y), (c.x, c.y), (d.x, d.y)) {
                out.push(along + t * len);
            }
        }
        along += len;
    }
    out
}

/// Where segment p0–p1 crosses q0–q1, as a share of p0–p1.
fn segment_cross(p0: (f32, f32), p1: (f32, f32), q0: (f32, f32), q1: (f32, f32)) -> Option<f32> {
    let r = (p1.0 - p0.0, p1.1 - p0.1);
    let s = (q1.0 - q0.0, q1.1 - q0.1);
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-9 {
        return None;
    }
    let qp = (q0.0 - p0.0, q0.1 - p0.1);
    let t = (qp.0 * s.1 - qp.1 * s.0) / den;
    let u = (qp.0 * r.1 - qp.1 * r.0) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// Convert to drawing color on a vector layer: `strokes` in colour `colour` (each keeping its own
/// opacity). With `selection`, only what lies in it: a line partly in it is cut at the
/// selection's edge, the part inside recoloured (the user guide). Strokes left alone stay shared.
pub fn recoloured(
    strokes: &[Arc<VectorStroke>],
    colour: Rgba,
    selection: Option<&crate::selection::Selection>,
) -> Vec<Arc<VectorStroke>> {
    let paint = |s: &VectorStroke| {
        let mut t = s.clone();
        t.colour = Rgba::new(colour.r, colour.g, colour.b, s.colour.a);
        t.sub = Rgba::new(colour.r, colour.g, colour.b, s.sub.a);
        t
    };
    let inside =
        |p: &PathPoint, sel: &crate::selection::Selection| sel.amount(p.x.floor() as i32, p.y.floor() as i32) >= 0.5;
    let mut out = Vec::new();
    for s in strokes {
        let Some(sel) = selection else {
            out.push(Arc::new(paint(s)));
            continue;
        };
        let ins: Vec<bool> = s.path.iter().map(|p| inside(p, sel)).collect();
        if ins.iter().all(|i| !*i) {
            out.push(s.clone());
            continue;
        }
        if ins.iter().all(|i| *i) {
            out.push(Arc::new(paint(s)));
            continue;
        }
        // cut where the line crosses the selection's edge, each run keeping its own side
        let even = resample(&s.path, 1.0);
        let mut run: Vec<PathPoint> = Vec::new();
        let mut run_in = even.first().is_some_and(|p| inside(p, sel));
        for p in even {
            let here = inside(&p, sel);
            if here != run_in {
                if run.len() > 1 {
                    let piece = s.with_path(run.clone());
                    out.push(Arc::new(if run_in { paint(&piece) } else { piece }));
                }
                // the next run starts where this one ended, so the line stays joined
                run = run.last().copied().into_iter().collect();
                run_in = here;
            }
            run.push(p);
        }
        if run.len() > 1 {
            let piece = s.with_path(run);
            out.push(Arc::new(if run_in { paint(&piece) } else { piece }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, y: f32) -> PathPoint {
        PathPoint {
            x,
            y,
            pressure: 1.0,
            tilt: 1.0,
            azimuth: 0.0,
            twist: 0.0,
            time: 0.0,
            speed: 0.0,
            scale: 1.0,
            opacity: 1.0,
        }
    }

    fn stroke(from: (f32, f32), to: (f32, f32)) -> Arc<VectorStroke> {
        let mut settings = BrushSettings::round(4.0);
        settings.correction.stabilization = 0;
        let n = 40;
        let path = (0..=n)
            .map(|k| {
                let t = k as f32 / n as f32;
                point(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
            })
            .collect();
        Arc::new(VectorStroke {
            path,
            pins: Vec::new(),
            corners: Vec::new(),
            fitted: false,
            settings: Arc::new(settings),
            colour: Rgba::BLACK,
            sub: Rgba::WHITE,
            zoom: 1.0,
            seed: 1,
            curve: CurveKind::default(),
            held: None,
        })
    }

    fn ends(s: &VectorStroke) -> (f32, f32) {
        (s.path.first().map_or(0.0, |p| p.x), s.path.last().map_or(0.0, |p| p.x))
    }

    #[test]
    fn control_points_are_added_taken_away_widened_faded_and_split() {
        let s = stroke((0.0, 50.0), (100.0, 50.0));
        let n = s.controls().len();
        // added between two samples: a new sample there, one more control point, kept on a move
        let (added, k) = s.with_control_added(41.0, 52.0).unwrap();
        assert_eq!((added.path.len(), added.controls().len()), (42, n + 1));
        let at = added.controls()[k];
        assert!((added.path[at].x - 41.0).abs() < 0.01 && (added.path[at].y - 50.0).abs() < 0.01);
        assert!(added.mapped(|x, y| (x + 3.0, y), 1.0).controls().contains(&at));
        // taken away: the line runs straight between its neighbours, the ends stay
        let gone = s.with_control_removed(5).unwrap();
        assert_eq!(gone.controls().len(), n - 1);
        assert_eq!((gone.path[0].x, gone.path[gone.path.len() - 1].x), (0.0, 100.0));
        // a two-point line keeps its points
        let short = stroke((0.0, 0.0), (1.0, 0.0)).with_path(vec![point(0.0, 0.0), point(5.0, 0.0)]);
        assert!(short.with_control_removed(0).is_none());
        // wider and fainter at a point, falling off to its neighbours
        let c = s.controls();
        let wide = s.with_width_added(7, 1.0);
        assert_eq!((wide.path[c[7]].scale, wide.path[c[6]].scale, wide.path[c[8]].scale), (2.0, 1.0, 1.0));
        let faint = s.with_opacity_added(7, -0.95);
        assert!((faint.path[c[7]].opacity - 0.05).abs() < 1e-5);
        assert!(faint.path[c[7] + 1].opacity > 0.05 && faint.path[c[7] + 1].opacity < 1.0 || c[8] == c[7] + 1);
        // and its picture shows it: fainter there than elsewhere
        let mut plain = Raster::new(120, 100);
        s.paint(&mut plain);
        let mut dim = Raster::new(120, 100);
        faint.paint(&mut dim);
        let x = faint.path[c[7]].x.round() as u32;
        assert!(dim.pixel(x, 50)[3] < plain.pixel(x, 50)[3]);
        assert_eq!(dim.pixel(5, 50)[3], plain.pixel(5, 50)[3]);
        // split: two lines meeting at the point; not at an end
        let (a, b) = s.split_at(7).unwrap();
        assert_eq!(
            (a.path.len() + b.path.len(), a.path[a.path.len() - 1].x, b.path[0].x),
            (42, b.path[0].x, a.path[a.path.len() - 1].x)
        );
        assert!(s.split_at(0).is_none() && s.split_at(n - 1).is_none());
    }

    #[test]
    fn a_line_keeps_a_few_control_points_and_bends_when_one_moves() {
        // a straight line: its ends and a point every 6 pixels or so (samples 2.5 apart)
        let s = stroke((0.0, 50.0), (100.0, 50.0));
        let c = s.controls();
        assert_eq!((c.first(), c.last(), c.len()), (Some(&0), Some(&40), 15));
        assert!(c.windows(2).all(|w| w[1] - w[0] <= 3));
        // a corner is one of them
        let mut bent = (*s).clone();
        for p in bent.path.iter_mut().skip(21) {
            p.y += (p.x - 50.0) * 0.8;
        }
        let k = bent.controls().iter().position(|i| *i == 20).unwrap_or(99);
        assert!(k < 99, "{:?}", bent.controls());
        // the corner pulled up 20: it moves all the way, its neighbours stay, between them
        // straight lines (measured)
        let moved = bent.with_control_moved(k, 0.0, -20.0);
        assert!((moved.path[20].y - (bent.path[20].y - 20.0)).abs() < 1e-4);
        assert!(moved.path[0].y == 50.0 && moved.path[40].y == bent.path[40].y);
        let before = bent.controls()[k - 1];
        assert_eq!(moved.path[before].y, bent.path[before].y);
        // picked by a press on its line (within its width and the reach), the top line first
        let other = stroke((50.0, 0.0), (50.0, 100.0));
        let both = vec![s.clone(), other];
        assert_eq!(line_at(&both, 50.0, 50.0, 2.0), Some(1));
        assert_eq!(line_at(&both, 20.0, 51.0, 2.0), Some(0));
        assert_eq!(line_at(&both, 20.0, 70.0, 2.0), None);
        // moved and scaled with its width
        let m = s.mapped(|x, y| (x * 2.0, y + 1.0), 2.0);
        assert_eq!((m.path[40].x, m.path[40].y), (200.0, 51.0));
        assert!((m.settings.size_px() - s.settings.size_px() * 2.0).abs() < 1e-4);
        assert_eq!(s.bounds(), Some((0.0, 50.0, 100.0, 50.0)));
    }

    #[test]
    fn a_smooth_point_bends_its_line_as_measured() {
        // measured: a 1000 px line, its middle point moved up 150 and made smooth, the ends
        // corners; the bend's height every 50 to 100 px along (±3 px)
        let mut s = (*stroke((300.0, 600.0), (1300.0, 600.0))).clone();
        s.path = (0..=1000).map(|i| point(300.0 + i as f32, 600.0)).collect();
        if let Some(p) = s.path.get_mut(500) {
            p.y -= 150.0;
        }
        let controls = vec![0, 500, 1000];
        s.reshape_span(&controls, 0);
        s.reshape_span(&controls, 1);
        let y_at =
            |x: f32| s.path.iter().min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs())).map_or(f32::NAN, |p| p.y);
        for (x, y) in [
            (360.0, 573.7),
            (415.0, 550.9),
            (515.0, 508.1),
            (620.0, 472.7),
            (725.0, 453.0),
            (835.0, 450.9),
            (940.0, 463.5),
            (1050.0, 494.9),
            (1155.0, 538.2),
            (1260.0, 582.6),
        ] {
            assert!((y_at(x) - y).abs() < 3.0, "at {x}: {} not {y}", y_at(x));
        }
        // made a corner, the line runs straight into it
        s.corners.push(500);
        let mut straight = s.clone();
        straight.reshape_span(&controls, 0);
        let mid = straight.path.iter().find(|p| (p.x - 550.0).abs() < 0.5).map_or(f32::NAN, |p| p.y);
        assert!((mid - 525.0).abs() < 1.0, "{mid}");
    }

    #[test]
    fn strokes_are_drawn_again_from_their_paths() {
        let s = stroke((10.0, 20.0), (90.0, 20.0));
        let r = render(std::slice::from_ref(&s), 100, 40);
        assert!(r.pixel(50, 20)[3] > 200, "{:?}", r.pixel(50, 20));
        assert_eq!(r.pixel(50, 30)[3], 0);
        // the same picture every time
        assert_eq!(render(&[s], 100, 40).read_rect(r.bounds()), r.read_rect(r.bounds()));
    }

    #[test]
    fn convert_to_drawing_color_recolours_lines_and_cuts_them_at_the_selection() {
        let red = Rgba::new(1.0, 0.0, 0.0, 1.0);
        let a = stroke((10.0, 10.0), (90.0, 10.0));
        let b = stroke((10.0, 40.0), (40.0, 40.0));
        let all = recoloured(&[a.clone(), b.clone()], red, None);
        assert_eq!(all.len(), 2);
        assert!(all.iter().all(|s| s.colour == red));
        assert_eq!((&all[0].path, &all[1].path), (&a.path, &b.path));
        // the left half selected: line a cut at x 50, its left part red; line b wholly inside
        let mut cover = vec![0u8; 100 * 60];
        for y in 0..60 {
            for x in 0..50 {
                cover[y * 100 + x] = 255;
            }
        }
        let sel = crate::selection::Selection::from_cover(100, 60, cover).expect("a selection");
        let cut = recoloured(&[a.clone(), b.clone()], red, Some(&sel));
        assert_eq!(cut.len(), 3);
        let (left, right) = (&cut[0], &cut[1]);
        assert_eq!(left.colour, red);
        assert_eq!(right.colour, a.colour);
        let end = left.path.last().map(|p| p.x).unwrap_or_default();
        assert!((49.0..=51.0).contains(&end), "cut at {end}");
        // joined: the right part starts where the left one ends
        assert_eq!(right.path.first().map(|p| p.x), Some(end));
        assert!(right.path.last().is_some_and(|p| (p.x - 90.0).abs() < 1.0));
        assert!(cut[2].colour == red && cut[2].path == b.path);
        // a line wholly outside stays shared
        let c = stroke((60.0, 50.0), (90.0, 50.0));
        let kept = recoloured(std::slice::from_ref(&c), red, Some(&sel));
        assert!(Arc::ptr_eq(&kept[0], &c));
    }

    #[test]
    fn the_vector_eraser_takes_touched_parts_crossed_spans_or_whole_lines() {
        // a long line across, crossed by two upright ones at x = 30 and x = 70
        let long = stroke((0.0, 50.0), (100.0, 50.0));
        let a = stroke((30.0, 0.0), (30.0, 100.0));
        let b = stroke((70.0, 0.0), (70.0, 100.0));
        let all = vec![long.clone(), a.clone(), b.clone()];
        // the eraser touches the long line at x = 50
        let eraser = [(50.0, 50.0, 3.0)];
        // whole line: the long one goes, the others stay as they were
        let left = erase(&all, &eraser, VectorErase::WholeLine, &[]);
        assert_eq!(left.len(), 2);
        assert!(Arc::ptr_eq(&left[0], &a) && Arc::ptr_eq(&left[1], &b));
        // up to intersection: the long line between the crossings goes, its ends stay
        let left = erase(&all, &eraser, VectorErase::UpToIntersection, &[]);
        assert_eq!(left.len(), 4);
        let (l0, l1) = ends(&left[0]);
        let (r0, r1) = ends(&left[1]);
        assert!(l0.abs() < 1e-3 && (l1 - 30.0).abs() < 1e-3, "{l0} {l1}");
        assert!((r0 - 70.0).abs() < 1e-3 && (r1 - 100.0).abs() < 1e-3, "{r0} {r1}");
        // touching an end span: from the end to the first crossing
        let left = erase(&all, &[(10.0, 50.0, 3.0)], VectorErase::UpToIntersection, &[]);
        assert!((ends(&left[0]).0 - 30.0).abs() < 1e-3);
        // without the other lines on this layer, another layer's lines (refer all layers) stop it
        let left = erase(std::slice::from_ref(&long), &eraser, VectorErase::UpToIntersection, &[a, b]);
        assert_eq!(left.len(), 2);
        // touched areas: only the part under the eraser goes
        let left = erase(&[long], &eraser, VectorErase::TouchedAreas, &[]);
        assert_eq!(left.len(), 2);
        let (l1, r0) = (ends(&left[0]).1, ends(&left[1]).0);
        assert!((46.0..48.0).contains(&l1) && (52.0..54.0).contains(&r0), "{l1} {r0}");
        assert_eq!(VectorErase::from_code(1), VectorErase::UpToIntersection);
    }

    /// A line through `pts`, a path sample every pixel along it, `size` px across.
    fn polyline(pts: &[(f32, f32)], size: f32) -> VectorStroke {
        let mut path = Vec::new();
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let n = (a.0 - b.0).hypot(a.1 - b.1).round().max(1.0) as usize;
            let from = usize::from(!path.is_empty());
            for k in from..=n {
                let t = k as f32 / n as f32;
                path.push(point(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            }
        }
        let mut s = (*stroke((0.0, 0.0), (1.0, 0.0))).clone();
        s.path = path;
        s.settings = Arc::new(BrushSettings::round(size));
        s
    }

    /// How far `s`'s path ever strays from `from`'s.
    fn strays(s: &VectorStroke, from: &VectorStroke) -> f32 {
        let pts: Vec<Vec2> = from.path.iter().map(|p| Vec2::new(p.x, p.y)).collect();
        s.path.iter().map(|p| to_polyline(Vec2::new(p.x, p.y), &pts)).fold(0.0, f32::max)
    }

    #[test]
    fn simplify_merges_a_wobbly_line_into_a_curve_or_two_and_keeps_right_angles() {
        // the level's numbers: level 10, 5 passes at 9, 8, 7, 6, 5 px; level 5, 2.5 px less 1
        assert_eq!(simplify_numbers(10), (10.0, 5, 1.0));
        assert_eq!(simplify_numbers(5), (2.5, 4, 1.0));
        assert_eq!(simplify_numbers(1), (0.2, 3, 0.0));
        assert_eq!(simplify_numbers(100), (1000.0, 10, 9.0));
        // a 200 px line with a 2 px wobble every 20 px
        let pts: Vec<(f32, f32)> =
            (0..=200).map(|x| (x as f32, 100.0 + (x as f32 * std::f32::consts::PI / 10.0).sin())).collect();
        let wobbly = polyline(&pts, 3.0);
        assert!(wobbly.controls().len() > 30);
        let s = wobbly.simplified(10, false, None).expect("merged");
        assert!(s.fitted && s.controls().len() <= 4, "{:?}", s.controls());
        // (the path's samples lie on the curves, checked at up to 64 points a piece)
        assert!(strays(&s, &wobbly) <= 9.5, "{}", strays(&s, &wobbly));
        assert_eq!(s.path.len(), wobbly.path.len());
        // simplified again, what is left may merge further, never straying past the tolerance
        if let Some(again) = s.simplified(10, false, None) {
            assert!(again.controls().len() < s.controls().len() && strays(&again, &s) <= 9.5);
        }
        // level 1: three passes at 0.2 px halve the pieces three times at most (33 to 5)
        let fine = wobbly.simplified(1, false, None).map_or(wobbly.controls().len(), |l| l.controls().len());
        assert!(fine >= 6, "{fine}");
        // only the part touched: the control points past it stay where they were
        let part = wobbly.simplified(10, false, Some((0, 80))).expect("merged");
        let after = |l: &VectorStroke| l.controls().into_iter().filter(|i| *i > 90).collect::<Vec<_>>();
        assert_eq!(after(&part), after(&wobbly));
        assert!(part.controls().len() < wobbly.controls().len());
        // a right angle stays a corner, its arms each one curve
        let angle = polyline(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)], 3.0);
        let s = angle.simplified(10, false, None).expect("merged");
        assert_eq!(s.controls(), vec![0, 100, 200]);
        assert!(s.corner_at(1) && strays(&s, &angle) < 0.5);
        // with Smooth corner the corner goes smooth (or goes)
        let smooth = angle.simplified(10, true, None).expect("merged");
        assert!(smooth.controls().len() < 3 || !smooth.corner_at(1));
        assert!(sharp_turn(Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0), Vec2::new(100.0, 100.0), 10.0));
        // a 22° turn over 20 px is gentle
        assert!(!sharp_turn(Vec2::new(0.0, 0.0), Vec2::new(10.0, 2.0), Vec2::new(20.0, 0.0), 10.0));
    }

    #[test]
    fn connect_joins_alike_lines_whose_ends_are_near_enough() {
        let everywhere = |_: f32, _: f32| true;
        let a = Arc::new(polyline(&[(0.0, 0.0), (100.0, 0.0)], 3.0));
        // its far end 9 px past the first's end, drawn the other way
        let b = Arc::new(polyline(&[(200.0, 0.0), (109.0, 0.0)], 3.0));
        let joined = connected(&[a.clone(), b.clone()], everywhere, 10.0, false).expect("joined");
        assert_eq!(joined.len(), 1);
        let l = &joined[0];
        assert_eq!(l.path.len(), a.path.len() + b.path.len());
        assert_eq!((l.path[0].x, l.path[l.path.len() - 1].x), (0.0, 200.0));
        assert!(l.path.windows(2).all(|w| (w[1].x - w[0].x) > 0.0 && (w[1].x - w[0].x) <= 9.0 + 1e-3));
        assert!(l.path.windows(2).all(|w| w[1].time >= w[0].time));
        // 11 px apart: not joined
        let far = Arc::new(polyline(&[(111.0, 0.0), (200.0, 0.0)], 3.0));
        assert!(connected(&[a.clone(), far], everywhere, 10.0, false).is_none());
        // a 3 px and a 5 px line: only with different widths allowed
        let wide = Arc::new(polyline(&[(105.0, 0.0), (200.0, 0.0)], 5.0));
        assert!(connected(&[a.clone(), wide.clone()], everywhere, 10.0, false).is_none());
        assert_eq!(connected(&[a.clone(), wide.clone()], everywhere, 10.0, true).map(|v| v.len()), Some(1));
        // only ends where the tool went
        assert!(connected(&[a.clone(), b.clone()], |x, _| x < 50.0, 10.0, false).is_none());
        // three in a row join into one, nearest first
        let c = Arc::new(polyline(&[(205.0, 0.0), (300.0, 0.0)], 3.0));
        let all = connected(&[a, b, c], everywhere, 10.0, false).expect("joined");
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].path.last().map(|p| p.x), Some(300.0));
    }

    #[test]
    fn pinching_pulls_a_span_of_the_line_symmetric_about_the_grabbed_place() {
        assert_eq!((pinch_strength(10), pinch_strength(1), pinch_strength(100)), (40.0, 1.0, 4000.0));
        // a 300 px line, a sample a pixel apart, its middle pulled 20 px down over 40 px either way
        let s = polyline(&[(0.0, 0.0), (300.0, 0.0)], 3.0);
        let (from, off) = s.along_nearest(150.0, 4.0).expect("on the line");
        assert!((from - 150.0).abs() < 1e-3 && (off - 4.0).abs() < 1e-3);
        let p = s.pinched(from, 0.0, 20.0, 40.0, None, (true, true));
        let y = |x: f32| p.path.iter().find(|q| (q.x - x).abs() < 1e-3).map(|q| q.y);
        assert_eq!(p.path.len(), s.path.len());
        assert_eq!(y(150.0), Some(20.0));
        assert_eq!((y(0.0), y(300.0), y(110.0), y(190.0)), (Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
        // cos² falloff: half way out, half the pull; the same both sides
        assert!((y(130.0).unwrap() - 10.0).abs() < 1e-3);
        for d in 1..40 {
            let (l, r) = (y(150.0 - d as f32).unwrap(), y(150.0 + d as f32).unwrap());
            assert!((l - r).abs() < 1e-3 && l > 0.0 && l < 20.0, "{d}: {l} {r}");
        }
        // only along the line: x stays where it was
        assert!(p.path.iter().zip(&s.path).all(|(a, b)| a.x == b.x));
        // grabbed between two samples, a point is put there and follows the pen whole
        let sparse = polyline(&[(0.0, 0.0), (300.0, 0.0)], 3.0);
        let sparse = VectorStroke { path: vec![sparse.path[0], sparse.path[300]], pins: vec![1], ..sparse };
        let q = sparse.pinched(150.0, 0.0, 20.0, 40.0, None, (true, true));
        assert_eq!(q.path.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>(), [(0.0, 0.0), (150.0, 20.0), (300.0, 0.0)]);
        assert_eq!(q.pins, [2]);
        // adding points (level 10: pieces of 12.6 px at most within 40 px of the grab): the one
        // piece halved, and its halves within reach again, until short enough
        assert_eq!((pinch_point_spacing(40.0) * 100.0).round(), 1265.0);
        assert_eq!((pinch_point_spacing(1.0), pinch_point_spacing(4000.0)), (1.0, 400.0));
        let q = sparse.pinched(150.0, 0.0, 20.0, 40.0, Some((pinch_point_spacing(40.0), 40.0)), (true, true));
        let xs: Vec<f32> = q.path.iter().map(|p| (p.x * 1e3).round() / 1e3).collect();
        let want = [
            0.0, 75.0, 93.75, 103.125, 112.5, 121.875, 131.25, 140.625, 150.0, 159.375, 168.75, 178.125, 187.5,
            196.875, 206.25, 225.0, 300.0,
        ];
        assert_eq!(xs, want);
        assert!(q.path.iter().all(|p| p.y <= 20.0 + 1e-3 && p.y >= 0.0));
        // a closed line pulled at its start: both its ends follow, its far side stays
        let ring = polyline(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0), (0.0, 0.0)], 3.0);
        let r = ring.pinched(0.0, -10.0, 0.0, 40.0, None, (true, true));
        let (a, b) = (r.path[0], r.path[r.path.len() - 1]);
        assert_eq!((a.x, b.x), (-10.0, -10.0));
        // 10 px either way round, pulled alike: (10, 0) and (0, 10)
        assert!((r.path[10].x - 10.0 - r.path[390].x).abs() < 1e-3 && r.path[10].x < 10.0);
        assert_eq!((r.path[200].x, r.path[200].y), (100.0, 100.0));
        // reaching past its length (400 px), the reach is its length: the shares both ways round
        // add up to 1 and the whole ring moves alike (its far side by the pull, not 1.5 times)
        let r = ring.pinched(0.0, -10.0, 0.0, 600.0, None, (true, true));
        assert!(r.path.iter().zip(&ring.path).all(|(a, b)| (a.x - b.x + 10.0).abs() < 1e-3 && a.y == b.y));
    }

    #[test]
    fn pinching_holds_the_ends_as_fix_end_says() {
        // a 300 px line pulled 20 px down 20 px from its start, reaching 40 px
        let s = polyline(&[(0.0, 0.0), (300.0, 0.0)], 3.0);
        let y = |from: f32, hold: (bool, bool), i: usize| {
            let p = s.pinched(from, 0.0, 20.0, 40.0, None, hold);
            (p.path[i].y * 1e3).round() / 1e3
        };
        // free: the start follows by cos² of its 20 px
        assert_eq!(y(20.0, (false, false), 0), 10.0);
        // held: the start stays, the pull on its side reaching nought there (cos², 20 px is half
        // the reach)
        assert_eq!((y(20.0, (true, true), 0), y(20.0, (true, true), 10)), (0.0, 10.0));
        // a held start under half the reach away: plain cos
        assert_eq!((y(15.0, (true, true), 0), y(15.0, (true, true), 5)), (0.0, 10.0));
        // the far side as ever
        assert_eq!((y(15.0, (true, true), 35), y(15.0, (true, true), 55)), (10.0, 0.0));
    }

    /// A straight 300 px line along x, a sample a pixel apart, of kind `curve`, its control
    /// points its ends and the samples `pins`.
    fn kinded(curve: CurveKind, pins: &[usize]) -> VectorStroke {
        let mut s = polyline(&[(0.0, 0.0), (300.0, 0.0)], 3.0);
        s.curve = curve;
        s.pins = pins.to_vec();
        s.fitted = true;
        s
    }

    #[test]
    fn lines_keep_their_curve_kind_and_simplify_keeps_it() {
        // the stored codes, both ways; a pen's stroke is quadratic
        let all = [CurveKind::Polyline, CurveKind::Quadratic, CurveKind::Cubic, CurveKind::Spline, CurveKind::Plain];
        assert_eq!(all.map(CurveKind::code), [0x10, 0x20, 0x40, 0x80, 0]);
        assert!(all.iter().all(|k| CurveKind::from_code(k.code()) == *k));
        // other bits are not the kind's: an open line of straight pieces, a closed spline
        assert_eq!(
            (CurveKind::from_code(0x11), CurveKind::from_code(0x2181)),
            (CurveKind::Polyline, CurveKind::Spline)
        );
        assert_eq!(CurveKind::default(), CurveKind::Quadratic);
        assert_eq!(stroke((0.0, 0.0), (1.0, 0.0)).curve, CurveKind::Quadratic);
        // simplified, a line keeps its kind; one of none becomes a spline
        let wobbly = |curve: CurveKind| {
            let mut s = polyline(&[(0.0, 0.0), (300.0, 0.0)], 3.0);
            for (i, p) in s.path.iter_mut().enumerate() {
                p.y = ((i as f32) * 0.3).sin() * 0.5;
            }
            s.curve = curve;
            s.simplified(10, false, None).expect("simplified").curve
        };
        assert_eq!(
            all.map(wobbly),
            [CurveKind::Polyline, CurveKind::Quadratic, CurveKind::Cubic, CurveKind::Spline, CurveKind::Spline]
        );
    }

    #[test]
    fn simplify_changes_the_kind_and_lets_the_tolerance_grow_with_it() {
        let wave = |amp: f32, curve: CurveKind| {
            let mut s = polyline(&[(0.0, 0.0), (300.0, 0.0)], 3.0);
            for (i, p) in s.path.iter_mut().enumerate() {
                p.y = ((i as f32) * 0.25).sin() * amp;
            }
            s.curve = curve;
            s
        };
        // the stored kind codes of the change: 0 straight, 1 spline, 2 quadratic, 3 cubic
        assert_eq!(
            [0, 1, 2, 3, 4].map(CurveKind::to_change_to),
            [
                Some(CurveKind::Polyline),
                Some(CurveKind::Spline),
                Some(CurveKind::Quadratic),
                Some(CurveKind::Cubic),
                None
            ]
        );
        let mut wider = false;
        for amp in [0.6f32, 0.9, 1.2, 1.6, 2.0, 3.0] {
            let line = wave(amp, CurveKind::Quadratic);
            let kept = line.simplified_as(10, false, None, None).map_or(line.controls().len(), |l| l.controls().len());
            let cubic = line.simplified_as(10, false, None, Some(CurveKind::Cubic)).expect("changed");
            // the line is what was asked for, and a x4 tolerance never keeps more points
            assert_eq!(cubic.curve, CurveKind::Cubic);
            assert!(cubic.controls().len() <= kept, "{amp}: {} of {kept}", cubic.controls().len());
            wider |= cubic.controls().len() < kept;
        }
        assert!(wider, "a larger tolerance merged nothing more");
        // a spline's factor is 1 (GUESS): the same points as without the change
        let line = wave(1.2, CurveKind::Cubic);
        let plain = line.simplified_as(10, false, None, None).expect("simplified");
        let spline = line.simplified_as(10, false, None, Some(CurveKind::Spline)).expect("changed");
        assert_eq!((spline.curve, spline.controls()), (CurveKind::Spline, plain.controls()));
        assert_eq!(plain.curve, CurveKind::Cubic);
        // nothing to merge: a line of two control points still takes the kind, and is not
        // returned when the kind is its own
        let two = VectorStroke { fitted: true, pins: Vec::new(), ..polyline(&[(0.0, 0.0), (50.0, 0.0)], 3.0) };
        assert_eq!(two.controls().len(), 2);
        assert_eq!(two.simplified_as(10, false, None, Some(CurveKind::Cubic)).map(|l| l.curve), Some(CurveKind::Cubic));
        assert!(two.simplified_as(10, false, None, Some(two.curve)).is_none());
        assert!(two.simplified_as(10, false, None, None).is_none());
    }

    #[test]
    fn simplify_to_straight_pieces_lays_the_line_straight_between_its_points() {
        let mut s = polyline(&[(0.0, 0.0), (300.0, 0.0)], 3.0);
        for (i, p) in s.path.iter_mut().enumerate() {
            p.y = ((i as f32) * 0.05).sin() * 20.0;
        }
        let out = s.simplified_as(10, false, None, Some(CurveKind::Polyline)).expect("changed");
        assert_eq!(out.curve, CurveKind::Polyline);
        let c = out.controls();
        assert!(c.len() >= 3 && c.len() < s.controls().len(), "{} of {}", c.len(), s.controls().len());
        // every sample lies on the straight piece between its control points
        for w in c.windows(2) {
            let [a, b] = w else { continue };
            let (pa, pb) = (out.path[*a], out.path[*b]);
            for i in *a..=*b {
                let p = out.path[i];
                let t = (p.x - pa.x) / (pb.x - pa.x).max(1e-3);
                assert!((pa.y + (pb.y - pa.y) * t - p.y).abs() < 0.05, "sample {i} off its piece");
            }
        }
        // its points and widths are kept: same count of samples
        assert_eq!(out.path.len(), s.path.len());
        // a line of two points only changes its kind, and stays where it lay
        let mut two = polyline(&[(0.0, 0.0), (50.0, 10.0)], 3.0);
        (two.fitted, two.pins, two.curve) = (true, Vec::new(), CurveKind::Cubic);
        let flat = two.simplified_as(10, false, None, Some(CurveKind::Polyline)).expect("changed");
        assert_eq!(flat.curve, CurveKind::Polyline);
        assert!(flat.path.iter().zip(&two.path).all(|(a, b)| (a.y - b.y).abs() < 0.01));
    }

    #[test]
    fn a_pinch_grab_snaps_by_the_lines_kind() {
        // control points at 0, 100, 200 and 300 px
        let pins = [100, 200];
        // straight pieces: within 6 px of a piece's end that end, else the place with the piece
        // moving whole
        let s = kinded(CurveKind::Polyline, &pins);
        assert_eq!(s.pinch_snap(105.0, 6.0), (100.0, None));
        assert_eq!(s.pinch_snap(195.0, 6.0), (200.0, None));
        assert_eq!(s.pinch_snap(150.0, 6.0), (150.0, Some((100.0, 200.0))));
        assert_eq!(s.pinch_snap(106.5, 6.0), (106.5, Some((100.0, 200.0))));
        // a spline: the nearer control point (half way: the far one)
        let s = kinded(CurveKind::Spline, &pins);
        assert_eq!((s.pinch_snap(149.0, 6.0), s.pinch_snap(150.0, 6.0)), ((100.0, None), (200.0, None)));
        // others: a piece's start under 0.3 when it is a corner or the line's first point, its end
        // over 0.7 when a corner or the last point
        let s = kinded(CurveKind::Plain, &pins);
        assert_eq!((s.pinch_snap(20.0, 6.0), s.pinch_snap(280.0, 6.0)), ((0.0, None), (300.0, None)));
        assert_eq!((s.pinch_snap(120.0, 6.0), s.pinch_snap(180.0, 6.0)), ((120.0, None), (180.0, None)));
        let s = VectorStroke { corners: vec![100, 200], ..kinded(CurveKind::Plain, &pins) };
        assert_eq!((s.pinch_snap(120.0, 6.0), s.pinch_snap(180.0, 6.0)), ((100.0, None), (200.0, None)));
        // a quadratic line: where the piece's handle lies nearest it (on 100..200, between smooth
        // points, the two handles 47 px in: the quadratic's handle half way)
        let s = kinded(CurveKind::Quadratic, &pins);
        let (at, whole) = s.pinch_snap(170.0, 6.0);
        assert!((at - 150.0).abs() < 1e-3 && whole.is_none(), "{at}");
        // a cubic line: the nearer of its two handles' places (on 0..100 they lie at 20 and 53,
        // their mean share 0.365)
        let s = kinded(CurveKind::Cubic, &pins);
        let (a, b) = (s.pinch_snap(32.0, 6.0).0, s.pinch_snap(40.0, 6.0).0);
        assert!((a - 20.0).abs() < 1e-3 && (b - 53.0).abs() < 1e-3, "{a} {b}");
    }

    #[test]
    fn pinch_adds_points_by_the_lines_kind_and_moves_a_straight_piece_whole() {
        // a two-sample 300 px line grabbed in its middle, strength 40, pieces of 12.65 px at most
        let two = |curve: CurveKind| {
            let mut s = kinded(curve, &[]);
            s.path = vec![s.path[0], s.path[300]];
            s
        };
        let xs = |s: &VectorStroke| s.path.iter().map(|p| (p.x * 1e3).round() / 1e3).collect::<Vec<f32>>();
        let d = pinch_point_spacing(40.0);
        // a spline: points 46 px either side of the grab (the strength and 6 px), the 92 px
        // between cut into 8 even pieces; every point put in is a control point
        let s = two(CurveKind::Spline).with_pinch_points(150.0, Some((d, 40.0)));
        let want: Vec<f32> = [0.0, 104.0, 115.5, 127.0, 138.5, 150.0, 161.5, 173.0, 184.5, 196.0, 300.0].to_vec();
        assert_eq!(xs(&s), want);
        assert_eq!(s.controls(), (0..=10).collect::<Vec<usize>>());
        // reaching past an end, the line's end bounds it: from 0 to 86 px in 7 pieces
        let s = two(CurveKind::Spline).with_pinch_points(40.0, Some((d, 40.0)));
        assert_eq!(xs(&s).len(), 2 + 7);
        assert!((s.path[1].x - 86.0 / 7.0).abs() < 1e-3 && (s.path[7].x - 86.0).abs() < 1e-3);
        // straight pieces and others: halved within the strength (as ever)
        for k in [CurveKind::Polyline, CurveKind::Quadratic] {
            let s = two(k).with_pinch_points(150.0, Some((d, 40.0)));
            assert_eq!(xs(&s)[..4], [0.0, 75.0, 93.75, 103.125]);
            assert_eq!(s.controls().len(), s.path.len());
        }
        // a straight piece grabbed away from its ends moves whole; its line stays straight
        let s = kinded(CurveKind::Polyline, &[100, 200]);
        let mut p = Pinching::grab(&s, 150.0, None, 6.0, FREE_BOTH_ENDS);
        assert_eq!(p.grabbed(), (150.0, Some((100.0, 200.0))));
        p.pull(0.0, 10.0, 40.0);
        let y = |i: usize| (p.line().path[i].y * 1e3).round() / 1e3;
        assert_eq!((y(100), y(150), y(200)), (10.0, 10.0, 10.0));
        // the pieces beside: straight from the moved end to the next control point (out of reach)
        assert_eq!((y(0), y(50), y(250), y(300)), (0.0, 5.0, 5.0, 0.0));
        // grabbed near a control point: that point pulled, the pieces either side straight
        let mut p = Pinching::grab(&s, 197.0, None, 6.0, FREE_BOTH_ENDS);
        assert_eq!(p.grabbed(), (200.0, None));
        p.pull(0.0, 10.0, 40.0);
        let y = |i: usize| (p.line().path[i].y * 1e3).round() / 1e3;
        assert_eq!((y(100), y(150), y(200), y(250), y(300)), (0.0, 5.0, 10.0, 5.0, 0.0));
        // both ends held, a two-point straight line grabbed in its middle does not move
        let s = kinded(CurveKind::Polyline, &[]);
        let mut p = Pinching::grab(&s, 150.0, None, 6.0, FIX_BOTH_ENDS);
        p.pull(0.0, 10.0, 40.0);
        assert!(p.line().path.iter().all(|q| q.y.abs() < 1e-4));
        // Fix either end decides from where the grab snapped: grabbed at 152, 5 px past a control
        // point at 147 (under half way along), it takes that point: the end held, not the start
        let s = kinded(CurveKind::Polyline, &[147]);
        let mut p = Pinching::grab(&s, 152.0, None, 6.0, FIX_EITHER_END);
        assert_eq!(p.grabbed(), (147.0, None));
        p.pull(0.0, 10.0, 400.0);
        assert!(p.line().path[0].y > 0.0 && p.line().path[300].y.abs() < 1e-4);
    }

    #[test]
    fn adjusting_line_width_changes_the_line_in_the_area_and_tapers_beside_it() {
        let s = polyline(&[(0.0, 0.0), (300.0, 0.0)], 4.0);
        // samples 100 to 200 in the area, its edges nearer those than their outer neighbours
        let area = |x: f32, _: f32| (99.7..=200.3).contains(&x);
        let scale = |c: WidthChange, taper: Option<f32>, i: usize| {
            let k = s.width_adjusted(&area, c, taper, false).expect("in the area").path[i].scale;
            (k * 1e4).round() / 1e4
        };
        // in the area whole; 50 px out along the line, nothing
        assert_eq!(
            (scale(WidthChange::Thicken(2.0), Some(50.0), 150), scale(WidthChange::Thicken(2.0), None, 50)),
            (1.5, 1.0)
        );
        // Narrow stops at nought; Scale has no floor either
        assert_eq!(scale(WidthChange::Narrow(1.0), None, 100), 0.75);
        assert_eq!(scale(WidthChange::Narrow(10.0), None, 100), 0.0);
        assert!((scale(WidthChange::Scale(1.1), None, 200) - 1.1).abs() < 1e-6);
        assert!((scale(WidthChange::Scale(0.1), None, 200) - 0.1).abs() < 1e-6);
        assert_eq!(scale(WidthChange::Fix(5.0), None, 120), 1.25);
        // without the taper a sample changes when a piece either side of it touches the area: the
        // samples just outside it too, not the next ones
        let thick = |i: usize| scale(WidthChange::Thicken(2.0), None, i);
        assert_eq!((thick(201), thick(99), thick(202), thick(98)), (1.5, 1.5, 1.0, 1.0));
        // a piece crossing the area with no sample in it (points about a pixel apart are looked at)
        let mut two = s.clone();
        two.path = vec![s.path[0], s.path[300]];
        let t = two.width_adjusted(&area, WidthChange::Thicken(2.0), None, false).expect("crossed");
        assert_eq!(t.path.iter().map(|p| p.scale).collect::<Vec<_>>(), [1.5, 1.5]);
        let narrow = |x: f32, _: f32| (150.2..=150.8).contains(&x);
        assert!(two.width_adjusted(&narrow, WidthChange::Thicken(2.0), None, false).is_none());
        // the taper falls straight from the area's edge to the range: half way, half the change
        assert_eq!(scale(WidthChange::Thicken(2.0), Some(50.0), 225), 1.25);
        assert_eq!(scale(WidthChange::Thicken(2.0), Some(50.0), 75), 1.25);
        assert_eq!(scale(WidthChange::Thicken(2.0), Some(50.0), 250), 1.0);
        assert_eq!(scale(WidthChange::Thicken(2.0), Some(50.0), 202), 1.48);
        // Fix width tapers from the width where its taper starts: 4 px half way to 5 px; on a line
        // widening along it, from sample 50's width (4.67 px), not each sample's own
        assert_eq!(scale(WidthChange::Fix(5.0), Some(50.0), 75), 1.125);
        let mut graded = s.clone();
        for (i, p) in graded.path.iter_mut().enumerate() {
            p.scale = 1.0 + i as f32 / 300.0;
        }
        let g = graded.width_adjusted(&area, WidthChange::Fix(5.0), Some(50.0), false).expect("in the area");
        let want = (5.0 * 0.5 + 4.0 * (1.0 + 50.0 / 300.0) * 0.5) / 4.0;
        assert!((g.path[75].scale - want).abs() < 1e-3, "{} against {want}", g.path[75].scale);
        // the whole line, and a line out of the area
        let whole = s.width_adjusted(&area, WidthChange::Thicken(2.0), Some(50.0), true).expect("touched");
        assert!(whole.path.iter().all(|p| p.scale == 1.5));
        assert!(s.width_adjusted(&|x, _| x > 400.0, WidthChange::Fix(9.0), Some(50.0), false).is_none());
        // a line of two samples: samples put in at the edges and the tapers' ends
        let mut sparse = s.clone();
        sparse.path = vec![s.path[0], s.path[300]];
        let edges = |x: f32, _: f32| (100.0..=200.0).contains(&x);
        let r = sparse.width_adjusted(&edges, WidthChange::Thicken(2.0), Some(50.0), false).expect("crossed");
        let xs: Vec<f32> = r.path.iter().map(|p| (p.x * 100.0).round() / 100.0).collect();
        let ws: Vec<f32> = r.path.iter().map(|p| p.scale).collect();
        assert_eq!(xs, [0.0, 50.0, 100.0, 200.0, 250.0, 300.0]);
        assert_eq!(ws, [1.0, 1.0, 1.5, 1.5, 1.0, 1.0]);
        // within 8 px of a sample, that sample is used
        let r = sparse.width_adjusted(&|x, _| (5.0..=200.0).contains(&x), WidthChange::Thicken(2.0), Some(50.0), false);
        let r = r.expect("crossed");
        assert_eq!(r.path.len(), 4);
        assert_eq!((r.path[0].scale, r.path[1].x.round()), (1.5, 200.0));
    }

    /// Redraws `s` from `press` along `pen` (canvas points, after the press) as the tool's drag
    /// does: the first move only noted, then a step a move.
    fn redraw_along(s: &VectorStroke, press: (f32, f32), pen: &[(f32, f32)], fix: u8, cap: f32) -> VectorStroke {
        let v = |p: (f32, f32)| Vec2::new(p.0, p.1);
        let mut r = Redrawing::new(Arc::new(s.clone()), v(press)).expect("a line");
        let (mut before, mut last, mut steps) = (v(press), v(press), 0u32);
        for p in pen {
            if steps > 0 {
                r.step([before, last, v(*p)], steps, fix, cap, &|_| None, None);
            }
            (before, last, steps) = (last, v(*p), steps + 1);
        }
        r.line().clone()
    }

    fn y_at(r: &VectorStroke, i: usize) -> f32 {
        (r.path[i].y * 1e3).round() / 1e3
    }

    #[test]
    fn redrawing_lays_the_passed_stretch_on_the_pens_curve_and_pulls_the_line_after_it() {
        let mut s = polyline(&[(0.0, 0.0), (400.0, 0.0)], 3.0);
        for (i, p) in s.path.iter_mut().enumerate() {
            (p.scale, p.pressure) = (i as f32 / 400.0, 1.0 - i as f32 / 800.0);
        }
        // the pen 20 px under the line from 100 to 300 px, a point every 10 px; blends cap 50 px
        let pen: Vec<(f32, f32)> = (1..=20).map(|k| (100.0 + 10.0 * k as f32, 20.0)).collect();
        let r = redraw_along(&s, (100.0, 20.0), &pen, FIX_EITHER_END, 50.0);
        // no sample added or taken away, each keeps its width and pressure
        assert_eq!(r.path.len(), s.path.len());
        assert!(r.path.iter().zip(&s.path).all(|(a, b)| a.scale == b.scale && a.pressure == b.pressure));
        // passed over after the first step: on the pen's curve (a straight one here), in place
        for i in 116..=295 {
            assert_eq!(((r.path[i].x * 1e3).round() / 1e3, y_at(&r, i)), (i as f32, 20.0), "{i}");
        }
        // behind the first step's end (115 px) pulled by cos² over two caps: 100 px
        assert_eq!((y_at(&r, 115), y_at(&r, 65), y_at(&r, 15), y_at(&r, 0)), (20.0, 10.0, 0.0, 0.0));
        // after the last step's end (295 px) up to two caps on: pulled, falling to nought
        assert!((0..100).all(|d| y_at(&r, 295 + d) >= y_at(&r, 296 + d)));
        let (near, mid) = (y_at(&r, 310), y_at(&r, 345));
        assert!(near > 14.0 && near < 15.0 && mid > 4.0 && mid < 4.5, "{near} {mid}");
        assert_eq!((y_at(&r, 395), y_at(&r, 400)), (0.0, 0.0));
    }

    #[test]
    fn redrawing_holds_the_ends_as_fix_end_says() {
        let s = polyline(&[(0.0, 0.0), (400.0, 0.0)], 3.0);
        let past: Vec<(f32, f32)> = (1..=20).map(|k| (350.0 + 10.0 * k as f32, 0.0)).collect();
        let end = |r: &VectorStroke| r.path.last().map(|p| (p.x, p.y));
        // either end: the far one held, the near one follows the pen past the line
        let r = redraw_along(&s, (350.0, 0.0), &past, FIX_EITHER_END, 50.0);
        assert_eq!((r.path[0].x, r.path[0].y, end(&r)), (0.0, 0.0, Some((545.0, 0.0))));
        assert_eq!(r.path.len(), s.path.len());
        // both ends held: the steps meeting the line at its end do nothing
        let r = redraw_along(&s, (350.0, 0.0), &past, FIX_BOTH_ENDS, 50.0);
        assert_eq!(end(&r), Some((400.0, 0.0)));
        // ... and steps further in go on (a stroke started at an end, then along the line lower)
        let pen: Vec<(f32, f32)> = (1..=10).map(|k| (10.0 * k as f32, if k < 2 { 0.0 } else { 10.0 })).collect();
        let r = redraw_along(&s, (0.0, 0.0), &pen, FIX_BOTH_ENDS, 50.0);
        assert_eq!((r.path[0].y, y_at(&r, 60)), (0.0, 10.0));
        // both free: a stroke back past the start takes the start with it
        let back: Vec<(f32, f32)> = (1..=10).map(|k| (50.0 - 10.0 * k as f32, 0.0)).collect();
        let r = redraw_along(&s, (50.0, 0.0), &back, FREE_BOTH_ENDS, 50.0);
        assert_eq!((r.path[0].x, end(&r)), (-45.0, Some((400.0, 0.0))));
    }

    #[test]
    fn redrawing_starts_with_plain_cos_up_to_a_held_end_within_a_cap() {
        let s = polyline(&[(0.0, 0.0), (400.0, 0.0)], 3.0);
        // first step ends at 45 px, 10 px under the line; the start held 45 px back (under the cap)
        let r = redraw_along(&s, (30.0, 10.0), &[(40.0, 10.0), (50.0, 10.0)], FIX_BOTH_ENDS, 50.0);
        // two thirds of the way back: cos 60° = 0.5 (cos² would be 0.25)
        assert_eq!((y_at(&r, 45), y_at(&r, 15), y_at(&r, 0)), (10.0, 5.0, 0.0));
        // free, the same start pulled by cos² over two caps: 100 px
        let r = redraw_along(&s, (30.0, 10.0), &[(40.0, 10.0), (50.0, 10.0)], FREE_BOTH_ENDS, 50.0);
        let c = (std::f32::consts::FRAC_PI_2 * 0.3).cos();
        assert!((r.path[15].y - 10.0 * c * c).abs() < 1e-3, "{}", r.path[15].y);
    }

    #[test]
    fn redraw_makes_a_corner_where_the_pen_stays_on_a_piece_or_its_snap_says() {
        // a straight line with a control point every 6 px; the pen 5 px under it from 100 px,
        // `gap` px on at a time (its curve's end half way between two points)
        let mut s = polyline(&[(0.0, 0.0), (400.0, 0.0)], 3.0);
        (s.pins, s.fitted) = ((6..400).step_by(6).collect(), true);
        assert_eq!(&s.controls()[16..19], [96, 102, 108]);
        let marks = |gap: f32, corner: &dyn Fn(u32) -> Option<bool>| {
            let v = |x: f32| Vec2::new(x, 5.0);
            let mut r = Redrawing::new(Arc::new(s.clone()), v(100.0)).expect("a line");
            let x = |k: u32| 100.0 + gap * k as f32;
            for k in 1..=(30.0 / gap) as u32 {
                r.step([v(x(k - 1)), v(x(k)), v(x(k + 1))], k, FREE_BOTH_ENDS, 50.0, &|_| None, corner(k));
            }
            let mut c = r.line().corners.clone();
            c.sort_unstable();
            // a corner is a control point however the line moves
            assert!(c.iter().all(|i| r.line().pins.contains(i)));
            c
        };
        // no snap: the step meeting a piece the third time running after the step that came to
        // it makes the nearer of its control points a corner (the far one: the pen 4.75 px on)
        assert_eq!(marks(1.5, &|_| None), [108, 114, 120, 126, 132]);
        // a pixel a move: the same, the later steps on a piece marking it no more than once
        assert_eq!(marks(1.0, &|_| None), [108, 114, 120, 126, 132]);
        // two pixels a move: never three times running
        assert!(marks(2.0, &|_| None).is_empty());
        // from a snap: only where it says, the nearer control point (102 at a twelfth of the way)
        assert!(marks(1.0, &|_| Some(false)).is_empty());
        assert_eq!(marks(1.0, &|k| Some(k == 2)), [102]);
        assert_eq!(marks(1.0, &|k| Some(k == 5)), [108]);
        // never on the first step
        assert!(marks(1.0, &|k| Some(k == 1)).is_empty());
    }

    #[test]
    fn a_pen_kept_still_near_a_free_end_takes_that_side_half_way_to_it() {
        let s = polyline(&[(0.0, 0.0), (400.0, 0.0)], 3.0);
        let mut r = Redrawing::new(Arc::new(s.clone()), Vec2::new(20.0, 10.0)).expect("a line");
        let p = Vec2::new(20.0, 10.0);
        assert!(r.step([p, p, p], 2, FREE_BOTH_ENDS, 100.0, &|_| None, None));
        let at = |i: usize| (r.line().path[i].x, r.line().path[i].y);
        assert_eq!((at(0), at(20), at(21), at(400)), ((10.0, 5.0), (20.0, 5.0), (21.0, 0.0), (400.0, 0.0)));
    }

    #[test]
    fn connect_line_takes_a_redrawn_free_end_to_a_line_near_it() {
        let other = Arc::new(polyline(&[(560.0, -30.0), (560.0, 30.0)], 3.0));
        let only = [other.clone()];
        // an end within reach wins over a nearer place on a path
        let ended = Arc::new(polyline(&[(549.0, 5.0), (549.0, 40.0)], 3.0));
        assert_eq!(redraw_snap(&only, Vec2::new(555.0, 0.0), 8.0), Some(Vec2::new(560.0, 0.0)));
        assert_eq!(redraw_snap(&[other, ended], Vec2::new(555.0, 0.0), 8.0), Some(Vec2::new(549.0, 5.0)));
        assert_eq!(redraw_snap(&only, Vec2::new(550.0, 0.0), 8.0), None);
        assert_eq!(redraw_snap(&only, Vec2::new(555.0, 0.0), 0.0), None);
        // a stroke run past the free end: the end lands on the other line
        let s = polyline(&[(0.0, 0.0), (400.0, 0.0)], 3.0);
        let v = |x: f32| Vec2::new(x, 0.0);
        let mut r = Redrawing::new(Arc::new(s), v(390.0)).expect("a line");
        let snap = |e: Vec2| redraw_snap(&only, e, 8.0);
        for k in 1..=17u32 {
            let x = |j: u32| 390.0 + 10.0 * j as f32;
            r.step([v(x(k - 1)), v(x(k)), v(x(k + 1))], k, FIX_EITHER_END, 50.0, &snap, None);
        }
        assert_eq!(r.line().path.last().map(|p| (p.x, p.y)), Some((560.0, 0.0)));
    }

    #[test]
    fn redrawing_line_width_lays_the_pens_width_sample_by_sample() {
        let s = polyline(&[(0.0, 0.0), (100.0, 0.0)], 4.0);
        let v = |x: f32| Vec2::new(x, 3.0);
        let all = |_: Vec2| true;
        let share = |r: &WidthRedrawing, i: usize| (r.line().path[i].scale * 1e4).round() / 1e4;
        let mut r = WidthRedrawing::new(&s, v(10.0), 8.0).expect("a line");
        // within 2 px of where the press met the line: nothing yet; past it, the first sample
        assert!(!r.step(v(11.5), 8.0, &all));
        assert!(r.step(v(12.5), 8.0, &all));
        assert_eq!((share(&r, 10), share(&r, 11)), (2.0, 1.0));
        // to sample 14: straight from 8 px to 12 px, sample by sample
        assert!(r.step(v(14.0), 12.0, &all));
        assert_eq!([10, 11, 12, 13, 14].map(|i| share(&r, i)), [2.0, 2.25, 2.5, 2.75, 3.0]);
        // nearer sample 16 but not within 0.05 of a piece of it: up to its neighbour on the way
        assert!(r.step(v(16.4), 4.0, &all));
        assert_eq!((share(&r, 15), share(&r, 16)), (1.0, 1.0));
        assert!(!r.step(v(16.4), 20.0, &all));
        // back to sample 12
        assert!(r.step(v(12.0), 6.0, &all));
        assert_eq!([12, 13, 14, 15].map(|i| share(&r, i)), [1.5, 1.3333, 1.1667, 1.0]);
        assert_eq!(r.line().path.len(), s.path.len());
        // the release: the samples kept (the pen's, 10 to 15, and one either side: 9 to 16) eased
        // over a quarter of their 8 px (with the piece after the last): from 9 up to 11, and back
        // from 16 to 13
        assert!(r.finish());
        assert_eq!([10, 11, 12, 14, 15].map(|i| share(&r, i)), [1.625, 2.25, 1.5, 1.2222, 1.1111]);
        // a first width the same as the line's: nothing set, the press's width stays the last
        let mut r = WidthRedrawing::new(&s, v(10.0), 2.0).expect("a line");
        assert!(!r.step(v(13.0), 4.0, &all));
        assert!(r.step(v(14.0), 4.0, &all));
        assert_eq!([10, 12, 14].map(|i| share(&r, i)), [0.5, 0.75, 1.0]);
        // a 310 px stretch: kept 0 to 311 px, its last 79 px eased to the line's own width at 311
        let long = polyline(&[(0.0, 0.0), (400.0, 0.0)], 4.0);
        let mut r = WidthRedrawing::new(&long, v(0.0), 8.0).expect("a line");
        for (x, w) in [(3.0, 8.0), (200.0, 8.0), (300.0, 16.0), (310.0, 4.0)] {
            assert!(r.step(v(x), w, &all));
        }
        assert_eq!((share(&r, 233), share(&r, 300), share(&r, 310)), (2.66, 4.0, 1.0));
        assert!(r.finish());
        let want = |i: usize| 2.64 + (1.0 - 2.64) * (i - 232) as f32 / 79.0;
        for i in [233, 300, 310] {
            assert!((r.line().path[i].scale - want(i)).abs() < 1e-3, "{i}: {}", r.line().path[i].scale);
        }
        assert_eq!((share(&r, 232), share(&r, 311), share(&r, 50)), (2.64, 1.0, 2.0));
    }

    #[test]
    fn redrawing_line_width_sets_only_samples_in_the_selection() {
        let s = polyline(&[(0.0, 0.0), (100.0, 0.0)], 4.0);
        let v = |x: f32| Vec2::new(x, 3.0);
        let share = |r: &WidthRedrawing, i: usize| (r.line().path[i].scale * 1e4).round() / 1e4;
        // the selection: left of 15 px
        let inside = |p: Vec2| p.x < 15.0;
        let mut r = WidthRedrawing::new(&s, v(10.0), 8.0).expect("a line");
        assert!(r.step(v(13.0), 8.0, &inside));
        assert!(r.step(v(20.0), 12.0, &inside));
        assert_eq!([10, 12, 14, 15, 20].map(|i| share(&r, i)), [2.0, 2.2, 2.4, 1.0, 1.0]);
    }

    /// A 400 px square loop whose start (and end) is half way along its top side, a sample a
    /// pixel.
    fn ring(size: f32) -> VectorStroke {
        polyline(&[(50.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0), (0.0, 0.0), (50.0, 0.0)], size)
    }

    #[test]
    fn redrawing_line_width_goes_the_shorter_way_round_a_closed_line() {
        let ring = ring(4.0);
        assert_eq!((ring.path.len(), ring.length()), (401, 400.0));
        let v = |x: f32| Vec2::new(x, -3.0);
        let all = |_: Vec2| true;
        let share = |r: &WidthRedrawing, i: usize| (r.line().path[i].scale * 1e4).round() / 1e4;
        // from 30 px (sample 380) to 60 px (sample 10): round past the start, 30 samples, not 370
        let mut r = WidthRedrawing::new(&ring, v(30.0), 8.0).expect("a line");
        assert!(r.step(v(33.0), 8.0, &all));
        assert!(r.step(v(60.0), 8.0, &all));
        assert_eq!(
            [379, 380, 399, 0, 400, 10, 11, 200].map(|i| share(&r, i)),
            [1.0, 2.0, 2.0, 2.0, 2.0, 2.0, 1.0, 1.0]
        );
        // back to 40 px (sample 390), round the start again, 8 px to 12 px
        assert!(r.step(v(40.0), 12.0, &all));
        assert_eq!([390, 395, 0, 400, 5, 10].map(|i| share(&r, i)), [3.0, 2.75, 2.5, 2.5, 2.25, 2.0]);
        // the release: kept 379 round to 11 (33 px): eased from 379 up to 387 and from 11 back to 2
        assert!(r.finish());
        let want = [1.125, 1.625, 1.875, 2.0, 2.5, 2.5, 1.9333, 1.1556, 1.0, 1.0];
        assert_eq!([380, 384, 386, 387, 0, 400, 5, 10, 11, 200].map(|i| share(&r, i)), want);
    }

    #[test]
    fn redrawing_a_closed_line_goes_round_past_its_start_and_holds_nothing() {
        let ring = ring(3.0);
        let at = |r: &VectorStroke, i: usize| ((r.path[i].x * 1e3).round() / 1e3, y_at(r, i));
        // the pen kept still on the start with both ends "held": the start goes to the pen (no
        // end snapped), the loop either side of it pulled alike round it (cos² over two caps)
        let p = Vec2::new(50.0, -10.0);
        let far = |_: Vec2| Some(Vec2::new(999.0, 999.0));
        let mut r = Redrawing::new(Arc::new(ring.clone()), p).expect("a line");
        assert!(r.step([p, p, p], 2, FREE_BOTH_ENDS, 50.0, &far, None));
        let mut held = Redrawing::new(Arc::new(ring.clone()), p).expect("a line");
        assert!(held.step([p, p, p], 2, FIX_BOTH_ENDS, 50.0, &far, None));
        assert_eq!(held.line(), r.line());
        let l = r.line();
        assert_eq!((at(l, 0), at(l, 400)), ((50.0, -10.0), (50.0, -10.0)));
        let c = (std::f32::consts::FRAC_PI_2 * 0.1).cos();
        assert!((l.path[10].y + 10.0 * c * c).abs() < 1e-3, "{}", l.path[10].y);
        assert!((l.path[390].y - l.path[10].y).abs() < 1e-4, "{}", l.path[390].y);
        assert_eq!((at(l, 100), at(l, 300)), ((100.0, 50.0), (0.0, 50.0)));
        // an open line there holds its start
        let open = VectorStroke { path: ring.path[..400].to_vec(), ..ring.clone() };
        let mut r = Redrawing::new(Arc::new(open), p).expect("a line");
        assert!(!r.step([p, p, p], 2, FIX_BOTH_ENDS, 50.0, &far, None));
        // a stroke 10 px above the top from 70 px left to 20 px, over the start: what it passed
        // laid on its path (55 px round to 25 px), the far side untouched
        let pen: Vec<(f32, f32)> = (1..=5).map(|k| (70.0 - 10.0 * k as f32, -10.0)).collect();
        let r = redraw_along(&ring, (70.0, -10.0), &pen, FIX_BOTH_ENDS, 50.0);
        assert_eq!(r.path.len(), 401);
        assert_eq!(at(&r, 0), at(&r, 400));
        for i in (0..=5).chain(375..=400) {
            assert_eq!(at(&r, i), (at(&ring, i).0, -10.0), "{i}");
        }
        assert!((150..=250).all(|i| r.path[i] == ring.path[i]));
    }

    #[test]
    fn corners_are_sharpened_by_a_spike_out_to_where_the_outer_edges_meet() {
        let path = |pts: &[(f32, f32)]| polyline(pts, 10.0).path;
        // a right angle: half a diagonal out, the edges' reach × √2 (a corner of the files' sample
        // rectangle: 0.75 px each side, 1.0607 out along (−0.7071, −0.7071))
        let l = path(&[(20.0, 50.0), (80.0, 50.0), (80.0, 110.0)]);
        let (way, len) = corner_spike(&l, 60, 0.75).unwrap();
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert!(
            (len - 0.75 * std::f32::consts::SQRT_2).abs() < 1e-4
                && (way.x - half).abs() < 1e-4
                && (way.y + half).abs() < 1e-4
        );
        let up = path(&[(20.0, 50.0), (80.0, 50.0), (80.0, -10.0)]);
        let (way, _) = corner_spike(&up, 60, 5.0).unwrap();
        assert!(way.x > 0.7 && way.y > 0.7, "{way:?}");
        // a sharp turn (to 30° between the lines): r ÷ sin 15°; sharper still, at most 4 r
        let sharp = path(&[(20.0, 50.0), (80.0, 50.0), (80.0 - 60.0 * 0.866, 50.0 + 30.0)]);
        let (_, len) = corner_spike(&sharp, 60, 1.0).unwrap();
        assert!((len - 1.0 / 15f32.to_radians().sin()).abs() < 0.02, "{len}");
        let sharper = path(&[(20.0, 50.0), (80.0, 50.0), (20.0, 62.0)]);
        assert_eq!(corner_spike(&sharper, 60, 1.0).map(|s| s.1), Some(4.0));
        // none: a turn under 30°, a line doubling back, an end
        assert!(corner_spike(&path(&[(20.0, 50.0), (80.0, 50.0), (140.0, 80.0)]), 60, 1.0).is_none());
        assert!(corner_spike(&path(&[(20.0, 50.0), (80.0, 50.0), (20.0, 50.5)]), 60, 1.0).is_none());
        assert!(corner_spike(&l, 0, 1.0).is_none() && corner_spike(&l, l.len() - 1, 1.0).is_none());
        // drawn: a hard 10 px line's corner comes to a point, the round dabs alone leave it round
        let mut s = polyline(&[(20.0, 50.0), (80.0, 50.0), (80.0, 110.0)], 10.0);
        s.settings =
            Arc::new(BrushSettings { anti_aliasing: crate::subtool::AntiAliasing::None, ..BrushSettings::round(10.0) });
        let draw = |s: &VectorStroke| {
            let mut r = Raster::new(160, 160);
            s.paint(&mut r);
            r
        };
        let round = draw(&s);
        s.corners = vec![60];
        let sharp = draw(&s);
        for (x, y) in [(84, 46), (83, 45)] {
            assert!(round.pixel(x, y)[3] < 40, "{x}, {y}: {}", round.pixel(x, y)[3]);
            assert!(sharp.pixel(x, y)[3] > 128, "{x}, {y}: {}", sharp.pixel(x, y)[3]);
        }
        // the spike stays inside the corner's square: nothing past the meeting point
        assert!(sharp.pixel(86, 43)[3] < 13 && sharp.pixel(84, 40)[3] < 13);
    }

    #[test]
    fn a_spikes_edges_lie_a_pixel_out_at_least_less_a_quarter_of_the_anti_aliasing() {
        use crate::subtool::AntiAliasing as Aa;
        // the files' sample rectangle: a 0.6 px line's edges 0.75 px out at any anti-aliasing
        for aa in [Aa::Weak, Aa::Middle, Aa::Strong] {
            assert_eq!(edge_reach(0.6002, aa), 0.75);
        }
        assert_eq!(edge_reach(0.6002, Aa::None), 1.0);
        // wider: a quarter of its blended edge in (1.5, 2.5, 3.5 px)
        assert_eq!(
            (edge_reach(5.0, Aa::Weak), edge_reach(5.0, Aa::Middle), edge_reach(5.0, Aa::Strong)),
            (4.625, 4.375, 4.125)
        );
        assert_eq!(edge_reach(5.0, Aa::None), 5.0);
        // a kept corner of a thin line: 0.75 √2 out, as the sample's
        let mut l = polyline(&[(20.0, 50.0), (80.0, 50.0), (80.0, 110.0)], 1.2);
        l.corners = vec![60];
        l.pins = vec![60];
        l.fitted = true;
        let (pts, _) = l.kept_points(&|p| p.scale);
        let (_, len) = pts[1].spike.unwrap();
        assert!((len - 0.75 * std::f32::consts::SQRT_2).abs() < 1e-4, "{len}");
        // a size taking chance from a minimum of 0: 0.7 of it (past the pixel's floor)
        let mut s = BrushSettings::round(20.0);
        s.size_effector = crate::dynamics::Effector::random(0.0);
        l.settings = Arc::new(s);
        let input = crate::dynamics::Input::FULL;
        assert!((l.spike_reach(&input, 1.0) - edge_reach(7.0, Aa::Middle)).abs() < 1e-5);
    }
}
