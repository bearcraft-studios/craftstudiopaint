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
        p.paint(&dabs, target);
        p.finish(target);
    }

    /// The same stroke along part of its path.
    fn with_path(&self, path: Vec<PathPoint>) -> VectorStroke {
        VectorStroke { path, ..self.clone() }
    }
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
        PathPoint { x, y, pressure: 1.0, tilt: 1.0, azimuth: 0.0, twist: 0.0, time: 0.0, speed: 0.0, scale: 1.0 }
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
