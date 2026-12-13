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

use crate::colour::Rgba;
use crate::geom::Vec2;
use crate::paint::StrokePaint;
use crate::raster::Raster;
use crate::stroke::{PathPoint, lay_path};
use crate::subtool::BrushSettings;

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
}

impl VectorStroke {
    /// How far its line reaches either side of its path, pixels (its biggest dab's radius).
    pub fn half_width(&self) -> f32 {
        let r = self.settings.size_px() / 2.0;
        if r.is_finite() { r.max(0.5) } else { 0.5 }
    }

    /// Paints the stroke onto `target`.
    pub fn paint(&self, target: &mut Raster) {
        let dabs = lay_path(&self.settings, &self.path, self.colour, self.sub, self.zoom, self.seed);
        // a line faded at its control points lays fainter dabs that build up (measured)
        let mut p = StrokePaint::new(target, &self.settings, self.colour, self.seed as u32);
        p.paint(&dabs, target);
        p.finish(target);
    }

    /// The same stroke along part of its path (its own control points dropped).
    fn with_path(&self, path: Vec<PathPoint>) -> VectorStroke {
        VectorStroke { path, pins: Vec::new(), corners: Vec::new(), fitted: false, ..self.clone() }
    }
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
    /// t along the line from there, within `reach` R; on a closed line (its ends together) the
    /// same share the other way round is added. A path point is put at the pulled place, and with
    /// `step` every `step` pixels or closer within reach, before the pull.
    pub fn pinched(&self, from: f32, dx: f32, dy: f32, reach: f32, step: Option<f32>) -> VectorStroke {
        let total = length(&self.path);
        let closed = self.path.len() > 2
            && total > 0.0
            && self.path.first().zip(self.path.last()).is_some_and(|(a, b)| a.distance(b) < 1e-3);
        let reach = if reach.is_finite() { reach.max(1e-3) } else { 1.0 };
        let share = |t: f32| {
            let t = t.abs();
            if t < reach { (std::f32::consts::FRAC_PI_2 * t / reach).cos().powi(2) } else { 0.0 }
        };
        let weight = |a: f32| {
            let t = (a - from).abs();
            let w = share(t) + if closed { share(total - t) } else { 0.0 };
            w.min(1.0)
        };
        // how far the stretch from a0 to a1 along the path is from the pulled place
        let off = |a0: f32, a1: f32| {
            let gap = |f: f32| {
                if f < a0 {
                    a0 - f
                } else if f > a1 {
                    f - a1
                } else {
                    0.0
                }
            };
            if closed { gap(from).min(gap(from - total)).min(gap(from + total)) } else { gap(from) }
        };
        let step = step.filter(|s| s.is_finite() && *s > 1e-3);
        let mut path = Vec::with_capacity(self.path.len() + 2);
        let mut map = Vec::with_capacity(self.path.len());
        let mut along = 0.0f32;
        let mut prev: Option<&PathPoint> = None;
        for p in &self.path {
            if let Some(a) = prev {
                let len = a.distance(p);
                let mut cuts = Vec::new();
                if from > along + 1e-3 && from < along + len - 1e-3 {
                    cuts.push(from);
                }
                if let Some(step) = step
                    && off(along, along + len) < reach
                {
                    let n = (len / step).ceil().clamp(1.0, 10_000.0) as usize;
                    cuts.extend((1..n).map(|k| along + len * k as f32 / n as f32).filter(|c| off(*c, *c) < reach));
                }
                cuts.sort_by(f32::total_cmp);
                cuts.dedup_by(|x, y| (*x - *y).abs() < 1e-3);
                path.extend(cuts.into_iter().map(|c| a.lerp(p, (c - along) / len)));
                along += len;
            }
            map.push(path.len());
            path.push(*p);
            prev = Some(p);
        }
        let mut along = 0.0f32;
        let mut last: Option<(f32, f32)> = None;
        for p in &mut path {
            if let Some((x, y)) = last {
                along += (p.x - x).hypot(p.y - y);
            }
            last = Some((p.x, p.y));
            let w = weight(along);
            p.x += dx * w;
            p.y += dy * w;
        }
        let remap = |v: &[usize]| -> Vec<usize> { v.iter().filter_map(|i| map.get(*i).copied()).collect() };
        VectorStroke {
            pins: remap(self.pins.as_slice()),
            corners: remap(self.corners.as_slice()),
            path,
            ..self.clone()
        }
    }
}

/// The Pinch vector line tool's strength from its level L: max(0.4 L², 1) (level 10: 40), and
/// how far along the line its pull reaches, screen pixels (ours: the strength itself).
pub fn pinch_strength(level: u32) -> f32 {
    let l = level.clamp(1, 100) as f32;
    (0.4 * l * l).max(1.0)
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

/// The thinnest (canvas pixels) Narrow leaves a line (ours: one pixel, not known). Scale has no
/// floor of its own (its loops stop at nought).
pub const WIDTH_FLOOR: f32 = 1.0;

impl WidthChange {
    /// Width `w` (pixels) changed: w + a, max(w − a, floor), w × f or the width set.
    pub fn apply(self, w: f32) -> f32 {
        let v = match self {
            WidthChange::Thicken(a) => w + a,
            WidthChange::Narrow(a) => (w - a).max(WIDTH_FLOOR),
            WidthChange::Scale(f) => w * f,
            WidthChange::Fix(c) => c,
        };
        if v.is_finite() { v.max(0.0) } else { w }
    }
}

/// How the Redraw vector line tool holds a line's ends, by the stored codes: both ends (a redraw
/// starting within 0.01 px of an end refused), the end farther from where the redraw starts, or
/// neither.
pub const FIX_BOTH_ENDS: u8 = 0;
pub const FIX_EITHER_END: u8 = 1;
pub const FREE_BOTH_ENDS: u8 = 2;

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

/// The point of `path` at distance `s` along it.
fn point_at(path: &[PathPoint], s: f32) -> Option<PathPoint> {
    let mut along = 0.0f32;
    for w in path.windows(2) {
        let [a, b] = w else { continue };
        let len = a.distance(b);
        if s <= along + len && len > 0.0 {
            return Some(a.lerp(b, ((s - along) / len).clamp(0.0, 1.0)));
        }
        along += len;
    }
    path.last().copied()
}

impl VectorStroke {
    /// The same line with its width changed by `change` (the Adjust line width tool) at the path
    /// samples `touched` marks, blended w = t × changed + (1 − t) × w over `taper` pixels along
    /// the line either side of the touched samples, t falling straight from 1 to 0 (ours: the
    /// taper's shape is not known). A sample's width is the line's size times its width share.
    pub fn width_adjusted(&self, touched: &[bool], change: WidthChange, taper: f32) -> VectorStroke {
        let size = self.settings.size_px();
        let mut out = self.clone();
        let marks: Vec<bool> = (0..self.path.len()).map(|i| touched.get(i).copied().unwrap_or(false)).collect();
        if !(size.is_finite() && size > 0.0) || !marks.contains(&true) {
            return out;
        }
        let along = lengths(&self.path);
        // how far along the line each sample is from the nearest touched one, both ways
        let mut near = vec![f32::INFINITY; along.len()];
        let mut last: Option<f32> = None;
        for ((a, m), n) in along.iter().zip(&marks).zip(near.iter_mut()) {
            if *m {
                last = Some(*a);
            }
            if let Some(l) = last {
                *n = a - l;
            }
        }
        last = None;
        for ((a, m), n) in along.iter().zip(&marks).zip(near.iter_mut()).rev() {
            if *m {
                last = Some(*a);
            }
            if let Some(l) = last {
                *n = n.min(l - a);
            }
        }
        for ((p, m), d) in out.path.iter_mut().zip(&marks).zip(&near) {
            let t = if *m {
                1.0
            } else if taper > 0.0 && *d < taper {
                1.0 - d / taper
            } else {
                0.0
            };
            if t > 0.0 {
                let w = size * p.scale;
                p.scale = ((t * change.apply(w) + (1.0 - t) * w) / size).clamp(0.0, 100.0);
            }
        }
        out
    }

    /// The same line redrawn along `stroke` (canvas points; the Redraw vector line tool): the
    /// stretch between where the stroke's start and end pass nearest the line (ours: not known)
    /// replaced by the stroke, which takes the old stretch's width and pressure at the same share
    /// of its length (ours). At each end that joins the old line the stroke is blended into it
    /// over min(half its length, `cap`) pixels: new = A + (B − A) × w, A the stroke, B the old
    /// stretch, w = cos(π/2 · u) across the blend, squared when it has its full `cap` length.
    /// `fix` holds the ends ([`FIX_BOTH_ENDS`], [`FIX_EITHER_END`] or [`FREE_BOTH_ENDS`]); a
    /// stroke running past a free end replaces the line to there and ends it where it ends. None
    /// when refused (both ends held and the stroke starts within 0.01 px of one) or nothing to do.
    pub fn redrawn(&self, stroke: &[Vec2], fix: u8, cap: f32) -> Option<VectorStroke> {
        self.redrawn_span(stroke, fix, cap).map(|r| r.0)
    }

    /// As [`VectorStroke::redrawn`], with the first and last path samples of the redrawn stretch.
    pub fn redrawn_span(&self, stroke: &[Vec2], fix: u8, cap: f32) -> Option<(VectorStroke, (usize, usize))> {
        let (first, last) = (stroke.first()?, stroke.last()?);
        if stroke.len() < 2 || self.path.len() < 2 {
            return None;
        }
        let total = length(&self.path);
        let (s0, _) = self.along_nearest(first.x, first.y)?;
        let (s1, _) = self.along_nearest(last.x, last.y)?;
        let near_end = |s: f32| s <= 0.01 || s >= total - 0.01;
        let (held_start, held_end) = match fix {
            FIX_BOTH_ENDS if near_end(s0) => return None,
            FIX_BOTH_ENDS => (true, true),
            FIX_EITHER_END if s0 > total - s0 => (true, false),
            FIX_EITHER_END => (false, true),
            _ => (false, false),
        };
        let mut pts = stroke.to_vec();
        let (a, b) = if s0 <= s1 { (s0, s1) } else { (s1, s0) };
        if s0 > s1 {
            pts.reverse();
        }
        let join_start = held_start || a > 0.01;
        let join_end = held_end || b < total - 0.01;
        let walk: Vec<f32> = {
            let mut d = 0.0f32;
            let mut prev: Option<Vec2> = None;
            pts.iter()
                .map(|p| {
                    if let Some(q) = prev {
                        d += (*p - q).length();
                    }
                    prev = Some(*p);
                    d
                })
                .collect()
        };
        let ls = walk.last().copied().unwrap_or(0.0);
        if ls <= 1e-3 {
            return None;
        }
        let cap = if cap.is_finite() { cap.max(1e-3) } else { 100.0 };
        let blend = |on: bool| if on { (0.5 * ls).min(cap) } else { 0.0 };
        let (bs, be) = (blend(join_start), blend(join_end));
        let weight = |u: f32, len: f32| {
            if len <= 0.0 || u >= len {
                return 0.0;
            }
            let c = (std::f32::consts::FRAC_PI_2 * u / len).cos();
            if (len - cap).abs() <= 0.01 { c * c } else { c }
        };
        let old = self.path.as_slice();
        let new: Vec<PathPoint> = pts
            .iter()
            .zip(&walk)
            .filter_map(|(p, d)| {
                let o = point_at(old, a + (b - a) * d / ls)?;
                let w = weight(*d, bs).max(weight(ls - d, be));
                Some(PathPoint { x: p.x + (o.x - p.x) * w, y: p.y + (o.y - p.y) * w, ..o })
            })
            .collect();
        let along = lengths(old);
        let head = if join_start { along.iter().take_while(|s| **s < a - 1e-4).count() } else { 0 };
        let tail = if join_end { along.iter().position(|s| *s > b + 1e-4).unwrap_or(along.len()) } else { along.len() };
        let mut path = old.get(..head).unwrap_or_default().to_vec();
        path.extend(new.iter().copied());
        path.extend(old.get(tail..).unwrap_or_default().iter().copied());
        let shift = |v: &[usize]| -> Vec<usize> {
            v.iter()
                .filter_map(|i| {
                    if *i < head {
                        Some(*i)
                    } else if *i >= tail {
                        Some(*i - tail + head + new.len())
                    } else {
                        None
                    }
                })
                .collect()
        };
        let span = (head, (head + new.len()).saturating_sub(1));
        Some((VectorStroke { pins: shift(&self.pins), corners: shift(&self.corners), path, ..self.clone() }, span))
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
        let start = self.controls();
        if start.len() <= 2 {
            return None;
        }
        let (mut tolerance, passes, drop) = simplify_numbers(level);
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
            return None;
        }
        let mut out = self.clone();
        out.fitted = true;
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
        Some(out)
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
        let p = s.pinched(from, 0.0, 20.0, 40.0, None);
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
        let q = sparse.pinched(150.0, 0.0, 20.0, 40.0, None);
        assert_eq!(q.path.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>(), [(0.0, 0.0), (150.0, 20.0), (300.0, 0.0)]);
        assert_eq!(q.pins, [2]);
        // with points added every 8 px within reach, the pull bends the line smoothly
        let q = sparse.pinched(150.0, 0.0, 20.0, 40.0, Some(8.0));
        let near = q.path.iter().filter(|p| (p.x - 150.0).abs() < 40.0).count();
        assert!(near >= 10, "{near}");
        assert!(q.path.len() < near + 6, "points only within reach: {}", q.path.len());
        assert!(q.path.iter().all(|p| p.y <= 20.0 + 1e-3 && p.y >= 0.0));
        // a closed line pulled at its start: both its ends follow, its far side stays
        let ring = polyline(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0), (0.0, 0.0)], 3.0);
        let r = ring.pinched(0.0, -10.0, 0.0, 40.0, None);
        let (a, b) = (r.path[0], r.path[r.path.len() - 1]);
        assert_eq!((a.x, b.x), (-10.0, -10.0));
        // 10 px either way round, pulled alike: (10, 0) and (0, 10)
        assert!((r.path[10].x - 10.0 - r.path[390].x).abs() < 1e-3 && r.path[10].x < 10.0);
        assert_eq!((r.path[200].x, r.path[200].y), (100.0, 100.0));
    }

    #[test]
    fn adjusting_line_width_changes_the_touched_samples_and_tapers_beside_them() {
        let s = polyline(&[(0.0, 0.0), (300.0, 0.0)], 4.0);
        let touched: Vec<bool> = (0..=300).map(|i| (100..=200).contains(&i)).collect();
        let scale = |c: WidthChange, taper: f32, i: usize| s.width_adjusted(&touched, c, taper).path[i].scale;
        assert_eq!((scale(WidthChange::Thicken(2.0), 0.0, 150), scale(WidthChange::Thicken(2.0), 0.0, 50)), (1.5, 1.0));
        // Narrow stops at the floor; Scale has none
        assert_eq!(scale(WidthChange::Narrow(1.0), 0.0, 100), 0.75);
        assert_eq!(scale(WidthChange::Narrow(10.0), 0.0, 100), WIDTH_FLOOR / 4.0);
        assert!((scale(WidthChange::Scale(1.1), 0.0, 200) - 1.1).abs() < 1e-6);
        assert!((scale(WidthChange::Scale(0.1), 0.0, 200) - 0.1).abs() < 1e-6);
        assert_eq!(scale(WidthChange::Fix(5.0), 0.0, 120), 1.25);
        // blended t × changed + (1 − t) × as it was over the taper: half way, half the change
        assert_eq!(scale(WidthChange::Thicken(2.0), 50.0, 225), 1.25);
        assert_eq!(scale(WidthChange::Thicken(2.0), 50.0, 75), 1.25);
        assert_eq!(scale(WidthChange::Thicken(2.0), 50.0, 250), 1.0);
        assert_eq!(s.width_adjusted(&[], WidthChange::Fix(9.0), 50.0), s);
    }

    #[test]
    fn redrawing_replaces_the_stretch_and_blends_into_the_line() {
        let s = polyline(&[(0.0, 0.0), (400.0, 0.0)], 3.0);
        let along = |from: f32, to: f32, y: f32| -> Vec<Vec2> {
            let n = (to - from).abs().round() as usize;
            (0..=n).map(|k| Vec2::new(from + (to - from) * k as f32 / n as f32, y)).collect()
        };
        let y_at = |r: &VectorStroke, x: f32| {
            r.path.iter().find(|p| (p.x - x).abs() < 1e-3).map(|p| (p.y * 1e3).round() / 1e3)
        };
        // the stretch from 100 to 300 px redrawn 40 px lower: blended over 100 px with cos
        let r = s.redrawn(&along(100.0, 300.0, 40.0), FIX_EITHER_END, 1000.0).unwrap();
        assert_eq!((y_at(&r, 100.0), y_at(&r, 200.0), y_at(&r, 300.0)), (Some(0.0), Some(40.0), Some(0.0)));
        let half = 40.0 - 40.0 * std::f32::consts::FRAC_1_SQRT_2;
        assert!((y_at(&r, 150.0).unwrap() - half).abs() < 1e-2);
        assert_eq!((y_at(&r, 50.0), y_at(&r, 350.0), r.path.last().map(|p| p.x)), (Some(0.0), Some(0.0), Some(400.0)));
        // a blend of its full (capped) length is cos²: a quarter of the way, half
        let r = s.redrawn(&along(100.0, 300.0, 40.0), FIX_EITHER_END, 50.0).unwrap();
        assert_eq!((y_at(&r, 125.0), y_at(&r, 150.0), y_at(&r, 275.0)), (Some(20.0), Some(40.0), Some(20.0)));
        // both ends held: a redraw starting at an end is refused
        assert!(s.redrawn(&along(0.0, 100.0, 30.0), FIX_BOTH_ENDS, 100.0).is_none());
        let r = s.redrawn(&along(300.0, 500.0, 40.0), FIX_BOTH_ENDS, 1000.0).unwrap();
        assert_eq!(r.path.last().map(|p| (p.x, p.y)), Some((400.0, 0.0)));
        // either end: the one farther from the start held, the near one follows past the line
        let r = s.redrawn(&along(350.0, 500.0, 40.0), FIX_EITHER_END, 1000.0).unwrap();
        assert_eq!((r.path.first().map(|p| p.x), r.path.last().map(|p| (p.x, p.y))), (Some(0.0), Some((500.0, 40.0))));
        let r = s.redrawn(&along(50.0, -100.0, 40.0), FIX_EITHER_END, 1000.0).unwrap();
        assert_eq!(
            (r.path.first().map(|p| (p.x, p.y)), r.path.last().map(|p| p.x)),
            (Some((-100.0, 40.0)), Some(400.0))
        );
        // neither held: both ends follow
        let r = s.redrawn(&along(-50.0, 450.0, 10.0), FREE_BOTH_ENDS, 100.0).unwrap();
        assert_eq!(r.path.iter().map(|p| p.y).fold(0.0f32, f32::max), 10.0);
        assert!(r.path.iter().all(|p| p.y == 10.0));
    }
}
