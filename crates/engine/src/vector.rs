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
        let mut p = StrokePaint::new(target, &self.settings, self.colour, self.seed as u32);
        if self.path.iter().any(|q| q.opacity < 1.0) {
            p.cap_each_pixel();
        }
        p.paint(&dabs, target);
        p.finish(target);
    }

    /// The same stroke along part of its path (its own control points dropped).
    fn with_path(&self, path: Vec<PathPoint>) -> VectorStroke {
        VectorStroke { path, pins: Vec::new(), ..self.clone() }
    }
}

/// How far (canvas pixels) the kept path may stray from the line through its control points,
/// and how far apart along it its control points are at least (measured: a point at nearly every
/// kept sample, dense where the line was drawn slowly).
pub const CONTROL_TOLERANCE: f32 = 1.5;
pub const CONTROL_SPACING: f32 = 6.0;

impl VectorStroke {
    /// Its control points: the places along its path (indices into it) the line runs through:
    /// its ends, every turn that strays more than [`CONTROL_TOLERANCE`] from a straight line
    /// between its neighbours, and a point at least every [`CONTROL_SPACING`] along it.
    pub fn controls(&self) -> Vec<usize> {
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

    /// The same line with control point `k` (of [`VectorStroke::controls`]) moved by (`dx`,
    /// `dy`): the path runs straight from its neighbouring control points to it, the neighbours
    /// staying put (measured).
    pub fn with_control_moved(&self, k: usize, dx: f32, dy: f32) -> VectorStroke {
        let controls = self.controls();
        let Some(&at) = controls.get(k) else { return self.clone() };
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
            for p in &mut out.pins {
                if *p > i {
                    *p += 1;
                }
            }
            i + 1
        };
        if !out.pins.contains(&at) {
            out.pins.push(at);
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
        out.pins =
            out.pins.iter().filter(|p| **p < lo || **p >= hi).map(|p| if *p >= hi { *p - gone } else { *p }).collect();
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

    /// The same line `factor` times as wide at control point `k`, tapering to its neighbours
    /// (the control point tool's Adjust line width).
    pub fn with_width_at(&self, k: usize, factor: f32) -> VectorStroke {
        let factor = if factor.is_finite() { factor.max(0.0) } else { 1.0 };
        self.with_near_control(k, |p, w| p.scale = (p.scale * (1.0 + (factor - 1.0) * w)).clamp(0.0, 10.0))
    }

    /// The same line `factor` times as opaque at control point `k`, tapering to its neighbours
    /// (the control point tool's Adjust opacity).
    pub fn with_opacity_at(&self, k: usize, factor: f32) -> VectorStroke {
        let factor = if factor.is_finite() { factor.max(0.0) } else { 1.0 };
        self.with_near_control(k, |p, w| p.opacity = (p.opacity * (1.0 + (factor - 1.0) * w)).clamp(0.0, 1.0))
    }

    /// The line cut in two at control point `k` (the control point tool's Split line): the part
    /// up to it and the part from it. None at an end.
    pub fn split_at(&self, k: usize) -> Option<(VectorStroke, VectorStroke)> {
        let at = *self.controls().get(k)?;
        if at == 0 || at + 1 >= self.path.len() {
            return None;
        }
        let first = self.with_path(self.path.get(..=at)?.to_vec());
        let second = self.with_path(self.path.get(at..)?.to_vec());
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
        let wide = s.with_width_at(7, 2.0);
        assert_eq!((wide.path[c[7]].scale, wide.path[c[6]].scale, wide.path[c[8]].scale), (2.0, 1.0, 1.0));
        let faint = s.with_opacity_at(7, 0.5);
        assert_eq!(faint.path[c[7]].opacity, 0.5);
        assert!(faint.path[c[7] + 1].opacity > 0.5 && faint.path[c[7] + 1].opacity < 1.0 || c[8] == c[7] + 1);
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
    fn strokes_are_drawn_again_from_their_paths() {
        let s = stroke((10.0, 20.0), (90.0, 20.0));
        let r = render(std::slice::from_ref(&s), 100, 40);
        assert!(r.pixel(50, 20)[3] > 200, "{:?}", r.pixel(50, 20));
        assert_eq!(r.pixel(50, 30)[3], 0);
        // the same picture every time
        assert_eq!(render(&[s], 100, 40).read_rect(r.bounds()), r.read_rect(r.bounds()));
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
}
