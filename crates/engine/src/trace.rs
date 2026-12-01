//! A raster layer's lines traced into vector lines (Layer › Convert Layer to a vector layer): the
//! pixels dense enough taken as ink, thinned to their middles, the middles followed from end to
//! end (or round), each point keeping how far the ink reaches either side, and the points thinned
//! to the few the line needs (measured: a two-stroke line became one line along its middle with
//! a handful of control points, its width kept).

use crate::geom::Vec2;
use crate::raster::Raster;

/// One traced line: its points along its middle and the half width of the ink at each.
#[derive(Clone, Debug, PartialEq)]
pub struct TracedLine {
    pub points: Vec<(Vec2, f32)>,
    /// Its ink's colour (straight RGB, 0..1), the mean of its pixels.
    pub colour: [f32; 3],
}

/// How the tracing reads the picture (measured defaults: maximum line width 20 px, correction 3,
/// white left out, density threshold 50).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TraceSettings {
    pub max_width: f32,
    pub correction: f32,
    pub include_white: bool,
    /// 0..100: how dense a pixel must be to count as ink.
    pub threshold: f32,
}

impl Default for TraceSettings {
    fn default() -> TraceSettings {
        TraceSettings { max_width: 20.0, correction: 3.0, include_white: false, threshold: 50.0 }
    }
}

struct Grid {
    w: usize,
    h: usize,
    v: Vec<u8>,
}

impl Grid {
    fn at(&self, x: isize, y: isize) -> u8 {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return 0;
        }
        self.v.get(y as usize * self.w + x as usize).copied().unwrap_or(0)
    }

    fn set(&mut self, x: usize, y: usize, value: u8) {
        if let Some(c) = self.v.get_mut(y * self.w + x) {
            *c = value;
        }
    }
}

/// The 8 neighbours clockwise from above (Zhang and Suen's order).
const AROUND: [(isize, isize); 8] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];

/// The picture's lines traced (see the module's notes).
pub fn trace(picture: &Raster, s: &TraceSettings) -> Vec<TracedLine> {
    let b = picture.painted_bounds();
    if b.is_empty() {
        return Vec::new();
    }
    // a pixel's margin round the box, for the neighbours
    let (x0, y0) = (b.x0 - 1, b.y0 - 1);
    let (w, h) = ((b.x1 - b.x0 + 2).max(1) as usize, (b.y1 - b.y0 + 2).max(1) as usize);
    let threshold = (s.threshold / 100.0).clamp(0.01, 1.0);
    let px = |x: usize, y: usize| -> [u8; 4] {
        let (cx, cy) = (x0 + x as i32, y0 + y as i32);
        if cx < 0 || cy < 0 || cx >= picture.width() as i32 || cy >= picture.height() as i32 {
            return [0; 4];
        }
        picture.pixel(cx as u32, cy as u32)
    };
    let mut ink = Grid { w, h, v: vec![0; w * h] };
    for y in 0..h {
        for x in 0..w {
            let [r, g, bl, a] = px(x, y);
            let alpha = f32::from(a) / 255.0;
            if alpha < threshold {
                continue;
            }
            let light = (f32::from(r) * 0.299 + f32::from(g) * 0.587 + f32::from(bl) * 0.114) / f32::from(a.max(1));
            if s.include_white || light < 0.9 {
                ink.set(x, y, 1);
            }
        }
    }
    // how far each ink pixel is from the nearest clear one (two chamfer sweeps, 3-4 units)
    let mut dist = vec![0u32; w * h];
    let big = u32::MAX / 4;
    for (i, d) in dist.iter_mut().enumerate() {
        *d = if ink.v.get(i).copied().unwrap_or(0) == 1 { big } else { 0 };
    }
    let get = |d: &Vec<u32>, x: isize, y: isize| -> u32 {
        if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
            0
        } else {
            d.get(y as usize * w + x as usize).copied().unwrap_or(0)
        }
    };
    for y in 0..h as isize {
        for x in 0..w as isize {
            let i = y as usize * w + x as usize;
            if dist.get(i).copied().unwrap_or(0) == 0 {
                continue;
            }
            let v = [
                get(&dist, x - 1, y) + 3,
                get(&dist, x, y - 1) + 3,
                get(&dist, x - 1, y - 1) + 4,
                get(&dist, x + 1, y - 1) + 4,
            ]
            .into_iter()
            .fold(dist.get(i).copied().unwrap_or(big), u32::min);
            if let Some(d) = dist.get_mut(i) {
                *d = v;
            }
        }
    }
    for y in (0..h as isize).rev() {
        for x in (0..w as isize).rev() {
            let i = y as usize * w + x as usize;
            if dist.get(i).copied().unwrap_or(0) == 0 {
                continue;
            }
            let v = [
                get(&dist, x + 1, y) + 3,
                get(&dist, x, y + 1) + 3,
                get(&dist, x + 1, y + 1) + 4,
                get(&dist, x - 1, y + 1) + 4,
            ]
            .into_iter()
            .fold(dist.get(i).copied().unwrap_or(big), u32::min);
            if let Some(d) = dist.get_mut(i) {
                *d = v;
            }
        }
    }
    // thinned to the ink's middles (Zhang and Suen)
    let mut skel = Grid { w, h, v: ink.v.clone() };
    loop {
        let mut changed = false;
        for pass in 0..2 {
            let mut drop = Vec::new();
            for y in 0..h as isize {
                for x in 0..w as isize {
                    if skel.at(x, y) == 0 {
                        continue;
                    }
                    let n: Vec<u8> = AROUND.iter().map(|(dx, dy)| skel.at(x + dx, y + dy)).collect();
                    let count: u8 = n.iter().sum();
                    let turns = (0..8).filter(|&k| n.get(k) == Some(&0) && n.get((k + 1) % 8) == Some(&1)).count();
                    let p = |k: usize| n.get(k).copied().unwrap_or(0);
                    let ok = if pass == 0 {
                        p(0) * p(2) * p(4) == 0 && p(2) * p(4) * p(6) == 0
                    } else {
                        p(0) * p(2) * p(6) == 0 && p(0) * p(4) * p(6) == 0
                    };
                    if (2..=6).contains(&count) && turns == 1 && ok {
                        drop.push((x as usize, y as usize));
                    }
                }
            }
            changed |= !drop.is_empty();
            for (x, y) in drop {
                skel.set(x, y, 0);
            }
        }
        if !changed {
            break;
        }
    }
    // the middles followed from end to end (and round the loops left)
    // a middle pixel's branches: how many runs of ink lie round it (1 an end, 2 along a line, more
    // a fork), so a staircase's corners don't read as forks
    let degree = |g: &Grid, x: isize, y: isize| {
        let n: Vec<u8> = AROUND.iter().map(|(dx, dy)| g.at(x + dx, y + dy)).collect();
        (0..8)
            .filter(|&k| n.get(k) == Some(&0) && n.get((k + 1) % 8) == Some(&1))
            .count()
            .max(usize::from(n.iter().all(|v| *v == 1)))
    };
    // the next pixel along: straight neighbours before slanting ones
    const ORDER: [(isize, isize); 8] = [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)];
    let mut seen = Grid { w, h, v: vec![0; w * h] };
    let mut paths: Vec<Vec<(isize, isize)>> = Vec::new();
    let follow = |start: (isize, isize), seen: &mut Grid, paths: &mut Vec<Vec<(isize, isize)>>| {
        for (dx, dy) in ORDER {
            let first = (start.0 + dx, start.1 + dy);
            if skel.at(first.0, first.1) == 0 || seen.at(first.0, first.1) == 1 {
                continue;
            }
            let mut path = vec![start, first];
            seen.set(start.0 as usize, start.1 as usize, 1);
            seen.set(first.0 as usize, first.1 as usize, 1);
            let mut at = first;
            while degree(&skel, at.0, at.1) == 2 {
                let next = ORDER
                    .iter()
                    .map(|(dx, dy)| (at.0 + dx, at.1 + dy))
                    .find(|q| skel.at(q.0, q.1) == 1 && seen.at(q.0, q.1) == 0);
                let Some(q) = next else { break };
                seen.set(q.0 as usize, q.1 as usize, 1);
                path.push(q);
                at = q;
            }
            paths.push(path);
        }
    };
    for y in 0..h as isize {
        for x in 0..w as isize {
            if skel.at(x, y) == 1 && degree(&skel, x, y) != 2 {
                follow((x, y), &mut seen, &mut paths);
                seen.set(x as usize, y as usize, 1);
            }
        }
    }
    for y in 0..h as isize {
        for x in 0..w as isize {
            if skel.at(x, y) == 1 && seen.at(x, y) == 0 {
                follow((x, y), &mut seen, &mut paths);
            }
        }
    }
    let tolerance = 0.5 + s.correction.clamp(0.0, 100.0) * 0.35;
    let max_half = s.max_width.max(1.0) / 2.0;
    paths
        .into_iter()
        .filter(|p| p.len() >= 3)
        .map(|p| {
            let pts: Vec<(Vec2, f32)> = p
                .iter()
                .map(|&(x, y)| {
                    let d = get(&dist, x, y) as f32 / 3.0;
                    (
                        Vec2::new((x0 as isize + x) as f32 + 0.5, (y0 as isize + y) as f32 + 0.5),
                        (d - 0.5).clamp(0.5, max_half),
                    )
                })
                .collect();
            let mut colour = [0.0f32; 3];
            for &(x, y) in &p {
                let [r, g, b, a] = px(x.max(0) as usize, y.max(0) as usize);
                let a = f32::from(a.max(1));
                colour[0] += f32::from(r) / a;
                colour[1] += f32::from(g) / a;
                colour[2] += f32::from(b) / a;
            }
            let n = p.len().max(1) as f32;
            // one width along the whole line: its ink's middle width and a little more (measured:
            // a 9 px stroke became a 10 to 11 px line without smoothing)
            let mut halves: Vec<f32> = pts.iter().map(|p| p.1).collect();
            halves.sort_by(f32::total_cmp);
            let half = (halves.get(halves.len() / 2).copied().unwrap_or(0.5) + 0.75).clamp(0.5, max_half);
            let points = simplify(&pts, tolerance).into_iter().map(|(p, _)| (p, half)).collect();
            TracedLine { points, colour: colour.map(|c| (c / n).clamp(0.0, 1.0)) }
        })
        .filter(|l| l.points.len() >= 2)
        .collect()
}

/// `pts` thinned to those standing more than `tolerance` off the line through their neighbours
/// kept (Douglas and Peucker), the ends kept.
fn simplify(pts: &[(Vec2, f32)], tolerance: f32) -> Vec<(Vec2, f32)> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; n];
    if let Some(k) = keep.first_mut() {
        *k = true;
    }
    if let Some(k) = keep.last_mut() {
        *k = true;
    }
    let mut todo = vec![(0usize, n - 1)];
    while let Some((a, b)) = todo.pop() {
        if b <= a + 1 {
            continue;
        }
        let (Some(&(pa, _)), Some(&(pb, _))) = (pts.get(a), pts.get(b)) else { continue };
        let d = pb - pa;
        let len = d.length();
        let mut far = (0.0f32, a);
        for i in a + 1..b {
            let Some(&(p, _)) = pts.get(i) else { continue };
            let dist = if len > 1e-6 { (p - pa).cross(d).abs() / len } else { p.distance(pa) };
            if dist > far.0 {
                far = (dist, i);
            }
        }
        if far.0 > tolerance {
            if let Some(k) = keep.get_mut(far.1) {
                *k = true;
            }
            todo.push((a, far.1));
            todo.push((far.1, b));
        }
    }
    pts.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disc_line(r: &mut Raster, a: Vec2, b: Vec2, half: f32) {
        for y in 0..r.height() {
            for x in 0..r.width() {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let ab = b - a;
                let t = ((p - a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0);
                if p.distance(a + ab * t) <= half {
                    r.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
    }

    #[test]
    fn a_bent_stroke_becomes_one_line_along_its_middle_with_its_width() {
        // as measured: a stroke in two straight parts, about 5 px wide
        let mut r = Raster::new(300, 120);
        disc_line(&mut r, Vec2::new(20.0, 30.0), Vec2::new(170.0, 80.0), 2.5);
        disc_line(&mut r, Vec2::new(170.0, 80.0), Vec2::new(280.0, 50.0), 2.5);
        let lines = trace(&r, &TraceSettings::default());
        assert_eq!(lines.len(), 1, "{lines:?}");
        let l = &lines[0];
        // a few control points: the ends and the bend
        assert!((3..=6).contains(&l.points.len()), "{:?}", l.points);
        let (first, last) = (l.points[0].0, l.points.last().unwrap().0);
        let ends = [Vec2::new(20.0, 30.0), Vec2::new(280.0, 50.0)];
        assert!(ends.iter().all(|e| first.distance(*e) < 6.0 || last.distance(*e) < 6.0), "{first:?} {last:?}");
        assert!(l.points.iter().any(|(p, _)| p.distance(Vec2::new(170.0, 80.0)) < 6.0));
        // its width kept: about 5 px across in the middle
        let mid = l.points[l.points.len() / 2].1;
        assert!((2.5..=4.5).contains(&mid), "{mid}");
        assert_eq!(l.colour, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn faint_or_white_pixels_are_left_out() {
        let mut r = Raster::new(100, 40);
        for x in 10..90 {
            for y in 18..22 {
                r.set_pixel(x, y, [0, 0, 0, 100]);
            }
        }
        assert!(trace(&r, &TraceSettings::default()).is_empty());
        for x in 10..90 {
            for y in 18..22 {
                r.set_pixel(x, y, [255, 255, 255, 255]);
            }
        }
        assert!(trace(&r, &TraceSettings::default()).is_empty());
        assert_eq!(trace(&r, &TraceSettings { include_white: true, ..Default::default() }).len(), 1);
    }
}
