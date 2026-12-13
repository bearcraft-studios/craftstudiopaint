//! Frame borders (comic panels), as measured: a frame folder holds one or more frames (closed
//! outlines); what is in the folder shows only inside them (the folder's mask is their insides)
//! and each frame's border line is drawn over it, centred on the outline (5 px black at first,
//! hard edged). A line dragged across frames divides every frame it crosses from side to side,
//! the two parts standing a gutter apart, half the gutter each side of the line (measured: 50 px
//! for a line nearer across, 20 px for one nearer down).

use crate::colour::Rgba;
use crate::geom::Vec2;
use crate::raster::Raster;

/// A new frame's border line, pixels (measured).
pub const DEFAULT_WIDTH: f32 = 5.0;
/// The widest border line the dialog takes, pixels.
pub const MAX_WIDTH: f32 = 1000.0;
/// The gap a division leaves: a line nearer across leaves the horizontal gutter, one nearer down
/// the vertical (measured defaults).
pub const HORIZONTAL_GUTTER: f32 = 50.0;
pub const VERTICAL_GUTTER: f32 = 20.0;
/// How far a miter may reach at a sharp corner, in half widths, before it is cut off.
const MITER_LIMIT: f32 = 4.0;

/// A frame folder's frames and how their border is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameBorder {
    /// Each frame's outline, a closed polygon (canvas pixels).
    pub frames: Vec<Vec<Vec2>>,
    /// The border line's width, pixels (centred on the outline).
    pub width: f32,
    pub colour: Rgba,
    /// The border line is drawn (else the frames only mask).
    pub draw: bool,
}

impl FrameBorder {
    /// One frame, black at `width`.
    pub fn new(frame: Vec<Vec2>, width: f32) -> FrameBorder {
        FrameBorder { frames: vec![frame], width: clean_width(width), colour: Rgba::BLACK, draw: true }
    }

    /// The frame round the whole canvas, its line inside the canvas's edge (measured: the frame
    /// set in by half the line).
    pub fn whole_canvas(width: u32, height: u32, line: f32) -> FrameBorder {
        let line = clean_width(line);
        let h = line / 2.0;
        let (w, ht) = (width as f32, height as f32);
        FrameBorder::new(
            vec![Vec2::new(h, h), Vec2::new(w - h, h), Vec2::new(w - h, ht - h), Vec2::new(h, ht - h)],
            line,
        )
    }

    /// The frame (its number) whose inside holds canvas point `p`.
    pub fn frame_at(&self, p: Vec2) -> Option<usize> {
        self.frames.iter().position(|f| inside(f, p))
    }

    /// What the folder's mask hides: everything outside the frames (a `width` × `height` raster,
    /// opaque where hidden).
    pub fn hidden(&self, width: u32, height: u32) -> Raster {
        let mut r = Raster::new(width, height);
        let mut shown = vec![false; width as usize * height as usize];
        for f in &self.frames {
            fill_polygon(f, width, height, &mut |x, y| {
                if let Some(s) = shown.get_mut(y as usize * width as usize + x as usize) {
                    *s = true;
                }
            });
        }
        for y in 0..height {
            for x in 0..width {
                if !shown.get(y as usize * width as usize + x as usize).copied().unwrap_or(false) {
                    r.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        r.drop_clear_tiles();
        r
    }

    /// The border lines drawn on a clear `width` × `height` raster (none when not drawn).
    pub fn lines(&self, width: u32, height: u32) -> Raster {
        let mut r = Raster::new(width, height);
        if !self.draw || self.frames.is_empty() {
            return r;
        }
        let c = self.colour.clamped();
        let px = [c.r, c.g, c.b].map(|v| (v * c.a * 255.0).round().clamp(0.0, 255.0) as u8);
        let a = (c.a * 255.0).round().clamp(0.0, 255.0) as u8;
        let half = self.width / 2.0;
        for f in &self.frames {
            if f.len() < 3 {
                continue;
            }
            let outer = offset(f, half);
            let inner = offset(f, -half);
            fill_polygon(&outer, width, height, &mut |x, y| {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                if inner.len() < 3 || !inside(&inner, p) {
                    r.set_pixel(x, y, [px[0], px[1], px[2], a]);
                }
            });
        }
        r.drop_clear_tiles();
        r
    }

    /// Divides every frame the line from `a` to `b` crosses from side to side (one it starts or
    /// ends inside stays whole), the parts standing a gutter apart: `across` for a line nearer
    /// across, `down` for one nearer down. How many frames were divided.
    pub fn divide(&mut self, a: Vec2, b: Vec2, across: f32, down: f32) -> usize {
        self.divide_parts(a, b, across, down, false).0
    }

    /// As [`FrameBorder::divide`], but each divided frame's part on the line's second side is
    /// taken out and handed back (the folder division: those parts go into a frame folder of
    /// their own); none when the line divides nothing.
    pub fn divide_apart(&mut self, a: Vec2, b: Vec2, across: f32, down: f32) -> Vec<Vec<Vec2>> {
        self.divide_parts(a, b, across, down, true).1
    }

    fn divide_parts(&mut self, a: Vec2, b: Vec2, across: f32, down: f32, apart: bool) -> (usize, Vec<Vec<Vec2>>) {
        let d = b - a;
        let len = d.length();
        if !(len.is_finite() && len > 1e-3) {
            return (0, Vec::new());
        }
        let gutter = if d.x.abs() >= d.y.abs() { across } else { down }.max(0.0);
        // the line's normal: the parts lie at least half the gutter either side
        let n = Vec2::new(-d.y / len, d.x / len);
        let mut out = Vec::new();
        let mut off = Vec::new();
        let mut divided = 0;
        for f in self.frames.drain(..) {
            let crosses = !inside(&f, a) && !inside(&f, b) && crossings(&f, a, b) >= 2;
            if !crosses {
                out.push(f);
                continue;
            }
            let one = clip_half(&f, a, n, gutter / 2.0);
            let two = clip_half(&f, a, Vec2::new(-n.x, -n.y), gutter / 2.0);
            if area(&one).abs() < 1.0 || area(&two).abs() < 1.0 {
                out.push(f);
                continue;
            }
            divided += 1;
            out.push(one);
            if apart {
                off.push(two);
            } else {
                out.push(two);
            }
        }
        self.frames = out;
        (divided, off)
    }

    /// Each frame cut into `cols` columns and `rows` rows of equal shares of its bounding box,
    /// the parts standing the gutters apart (Layer › Ruler/Frame › Divide frame border equally,
    /// measured: the cuts at the box's even shares, straight across and down). Each frame's parts
    /// in order, row by row.
    pub fn divided_equally(&self, cols: u32, rows: u32, across: f32, down: f32) -> Vec<Vec<Vec<Vec2>>> {
        self.frames
            .iter()
            .map(|f| {
                let one = FrameBorder { frames: vec![f.clone()], ..self.clone() };
                let Some((x0, y0, x1, y1)) = one.bounds() else { return vec![f.clone()] };
                let mut parts = one;
                for c in 1..cols.max(1) {
                    let x = x0 + (x1 - x0) * c as f32 / cols as f32;
                    parts.divide(Vec2::new(x, y0 - 1.0), Vec2::new(x, y1 + 1.0), across, down);
                }
                for r in 1..rows.max(1) {
                    let y = y0 + (y1 - y0) * r as f32 / rows as f32;
                    parts.divide(Vec2::new(x0 - 1.0, y), Vec2::new(x1 + 1.0, y), across, down);
                }
                // row by row, left to right
                let mut frames = parts.frames;
                let key = |p: &Vec<Vec2>| {
                    let n = p.len().max(1) as f32;
                    let c = p.iter().fold(Vec2::ZERO, |a, q| a + *q) * (1.0 / n);
                    let row = ((c.y - y0) / ((y1 - y0) / rows.max(1) as f32).max(1e-3)).floor();
                    (row, c.x)
                };
                frames.sort_by(|a, b| {
                    let (ra, xa) = key(a);
                    let (rb, xb) = key(b);
                    ra.total_cmp(&rb).then(xa.total_cmp(&xb))
                });
                frames
            })
            .collect()
    }

    /// What a division along `a` to `b` would cut (see [`FrameBorder::divide`]): the gutter's two
    /// edges inside each frame it crosses from side to side (measured: shown while dragging).
    pub fn cut_edges(&self, a: Vec2, b: Vec2, across: f32, down: f32) -> Vec<(Vec2, Vec2)> {
        let d = b - a;
        let len = d.length();
        if !(len.is_finite() && len > 1e-3) {
            return Vec::new();
        }
        let gutter = if d.x.abs() >= d.y.abs() { across } else { down }.max(0.0);
        let n = Vec2::new(-d.y / len, d.x / len);
        let mut out = Vec::new();
        for f in &self.frames {
            if inside(f, a) || inside(f, b) || crossings(f, a, b) < 2 {
                continue;
            }
            for side in [1.0f32, -1.0] {
                let off = Vec2::new(n.x * side * gutter / 2.0, n.y * side * gutter / 2.0);
                out.extend(clip_segment(f, a + off, b + off));
            }
        }
        out
    }

    /// The box round every frame (x0, y0, x1, y1), canvas pixels.
    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let mut it = self.frames.iter().flatten();
        let first = it.next()?;
        Some(it.fold((first.x, first.y, first.x, first.y), |(x0, y0, x1, y1), p| {
            (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y))
        }))
    }
}

/// A line width the frames take (finite, 0.1 … the most).
pub fn clean_width(w: f32) -> f32 {
    if w.is_finite() { w.clamp(0.1, MAX_WIDTH) } else { DEFAULT_WIDTH }
}

/// Whether `p` is inside polygon `poly` (even-odd).
pub fn inside(poly: &[Vec2], p: Vec2) -> bool {
    let mut yes = false;
    let n = poly.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (poly.get(i), poly.get((i + 1) % n)) else { continue };
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                yes = !yes;
            }
        }
    }
    yes
}

/// The polygon's signed area (positive when it runs clockwise on the screen, y down).
pub fn area(poly: &[Vec2]) -> f32 {
    let n = poly.len();
    (0..n).filter_map(|i| Some((poly.get(i)?, poly.get((i + 1) % n)?))).map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f32>()
        / 2.0
}

/// How many of the polygon's edges the segment from `a` to `b` crosses.
fn crossings(poly: &[Vec2], a: Vec2, b: Vec2) -> usize {
    let n = poly.len();
    (0..n)
        .filter_map(|i| Some((*poly.get(i)?, *poly.get((i + 1) % n)?)))
        .filter(|(p, q)| segments_cross(a, b, *p, *q))
        .count()
}

fn segments_cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let cross = |o: Vec2, p: Vec2, q: Vec2| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let (d1, d2) = (cross(c, d, a), cross(c, d, b));
    let (d3, d4) = (cross(a, b, c), cross(a, b, d));
    (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0)
}

/// The pieces of the segment from `a` to `b` inside polygon `poly`.
fn clip_segment(poly: &[Vec2], a: Vec2, b: Vec2) -> Vec<(Vec2, Vec2)> {
    let n = poly.len();
    let d = b - a;
    let mut ts = vec![0.0f32, 1.0];
    for i in 0..n {
        let (Some(&p), Some(&q)) = (poly.get(i), poly.get((i + 1) % n)) else { continue };
        let e = q - p;
        let den = d.x * e.y - d.y * e.x;
        if den.abs() < 1e-9 {
            continue;
        }
        let t = ((p.x - a.x) * e.y - (p.y - a.y) * e.x) / den;
        let u = ((p.x - a.x) * d.y - (p.y - a.y) * d.x) / den;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            ts.push(t);
        }
    }
    ts.sort_by(f32::total_cmp);
    ts.windows(2)
        .filter_map(|w| {
            let [t0, t1] = w else { return None };
            let mid = a.lerp(b, (t0 + t1) / 2.0);
            (t1 - t0 > 1e-6 && inside(poly, mid)).then(|| (a.lerp(b, *t0), a.lerp(b, *t1)))
        })
        .collect()
}

/// The part of polygon `poly` lying at least `gap` along `n` from the line through `at`
/// (Sutherland–Hodgman against one half-plane).
fn clip_half(poly: &[Vec2], at: Vec2, n: Vec2, gap: f32) -> Vec<Vec2> {
    let side = |p: Vec2| (p.x - at.x) * n.x + (p.y - at.y) * n.y - gap;
    let mut out = Vec::new();
    let k = poly.len();
    for i in 0..k {
        let (Some(&p), Some(&q)) = (poly.get(i), poly.get((i + 1) % k)) else { continue };
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            out.push(p);
        }
        if (sp >= 0.0) != (sq >= 0.0) {
            let t = sp / (sp - sq);
            out.push(p.lerp(q, t));
        }
    }
    out
}

/// The polygon moved out by `d` (in when negative) along its edges' normals, its corners mitred
/// (cut off past [`MITER_LIMIT`] half widths).
pub fn offset(poly: &[Vec2], d: f32) -> Vec<Vec2> {
    let n = poly.len();
    if n < 3 {
        return poly.to_vec();
    }
    // outward: for a clockwise polygon (y down) the left normal points out
    let s = if area(poly) >= 0.0 { -d } else { d };
    let normal = |i: usize| -> Option<Vec2> {
        let (a, b) = (*poly.get(i)?, *poly.get((i + 1) % n)?);
        let e = b - a;
        let l = e.length();
        (l > 1e-6).then(|| Vec2::new(-e.y / l, e.x / l))
    };
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let Some(&p) = poly.get(i) else { continue };
        let prev = normal((i + n - 1) % n);
        let next = normal(i);
        match (prev, next) {
            (Some(a), Some(b)) => {
                let m = Vec2::new(a.x + b.x, a.y + b.y);
                let ml = m.length();
                let cos = (a.x * b.x + a.y * b.y).clamp(-1.0, 1.0);
                if ml < 1e-6 {
                    out.push(Vec2::new(p.x + a.x * s, p.y + a.y * s));
                    continue;
                }
                // the miter's length for a half angle: 1 / cos(θ/2)
                let k = (2.0 / (1.0 + cos)).sqrt();
                if k <= MITER_LIMIT {
                    out.push(Vec2::new(p.x + m.x / ml * s * k, p.y + m.y / ml * s * k));
                } else {
                    out.push(Vec2::new(p.x + a.x * s, p.y + a.y * s));
                    out.push(Vec2::new(p.x + b.x * s, p.y + b.y * s));
                }
            }
            (Some(a), None) | (None, Some(a)) => out.push(Vec2::new(p.x + a.x * s, p.y + a.y * s)),
            (None, None) => out.push(p),
        }
    }
    out
}

/// Calls `f` for every pixel of a `width` × `height` canvas whose middle lies inside `poly`.
fn fill_polygon(poly: &[Vec2], width: u32, height: u32, f: &mut dyn FnMut(u32, u32)) {
    if poly.len() < 3 {
        return;
    }
    let (y0, y1) = poly.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| (a.min(p.y), b.max(p.y)));
    if !(y0.is_finite() && y1.is_finite()) {
        return;
    }
    let first = (y0 - 0.5).ceil().max(0.0) as u32;
    let last = ((y1 - 0.5).floor().max(-1.0) as i64).min(i64::from(height) - 1);
    let n = poly.len();
    let mut xs: Vec<f32> = Vec::new();
    for y in first..=last.max(0) as u32 {
        if i64::from(y) > last {
            break;
        }
        let cy = y as f32 + 0.5;
        xs.clear();
        for i in 0..n {
            let (Some(a), Some(b)) = (poly.get(i), poly.get((i + 1) % n)) else { continue };
            if (a.y > cy) != (b.y > cy) {
                xs.push(a.x + (cy - a.y) / (b.y - a.y) * (b.x - a.x));
            }
        }
        xs.sort_by(f32::total_cmp);
        for [l, r] in xs.as_chunks::<2>().0 {
            let from = (l - 0.5).ceil().max(0.0) as u32;
            let to = ((r - 0.5).ceil().min(width as f32)).max(0.0) as u32;
            for x in from..to {
                f(x, y);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Vec2> {
        vec![Vec2::new(x0, y0), Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1)]
    }

    #[test]
    fn the_line_is_centred_on_the_outline_and_the_mask_hides_outside() {
        // measured: a 5 px line over pixels 148 … 152 for a frame dragged from pixel 150 (its
        // corners at the pixels' middles)
        let f = FrameBorder::new(rect(200.5, 150.5, 900.5, 600.5), DEFAULT_WIDTH);
        let lines = f.lines(1000, 700);
        let col: Vec<u8> = (140..160).map(|y| lines.pixel(500, y)[3]).collect();
        let first = col.iter().position(|a| *a > 0).map(|i| i + 140);
        let last = col.iter().rposition(|a| *a > 0).map(|i| i + 140);
        assert_eq!((first, last), (Some(148), Some(152)));
        assert_eq!(lines.pixel(500, 150), [0, 0, 0, 255]);
        // square corners (mitred)
        assert_eq!(lines.pixel(198, 148)[3], 255);
        // inside clear, outside the line clear
        assert_eq!(lines.pixel(500, 300)[3], 0);
        assert_eq!(lines.pixel(500, 100)[3], 0);
        let hidden = f.hidden(1000, 700);
        assert_eq!((hidden.pixel(500, 100)[3], hidden.pixel(500, 300)[3]), (255, 0));
        assert_eq!(f.frame_at(Vec2::new(500.0, 300.0)), Some(0));
        assert_eq!(f.frame_at(Vec2::new(50.0, 300.0)), None);
        // not drawn: no line
        let off = FrameBorder { draw: false, ..f };
        assert!(off.lines(1000, 700).is_clear());
    }

    #[test]
    fn the_whole_canvas_frame_keeps_its_line_inside_the_edge() {
        // measured: the line covers canvas 0 … 5
        let f = FrameBorder::whole_canvas(400, 300, 5.0);
        let l = f.lines(400, 300);
        assert_eq!((l.pixel(0, 150)[3], l.pixel(4, 150)[3], l.pixel(5, 150)[3]), (255, 255, 0));
        assert_eq!(l.pixel(399, 150)[3], 255);
        // the mask hides only the edge's outer half of the line
        let hidden = f.hidden(400, 300);
        assert_eq!((hidden.pixel(0, 150)[3], hidden.pixel(3, 150)[3], hidden.pixel(200, 150)[3]), (255, 0, 0));
    }

    #[test]
    fn a_line_across_divides_with_the_gutter_split_either_side() {
        // measured: a line across at 419 leaves edges at 394 and 444 (50 apart), a line down
        // at 550 edges at 540 and 560 (20 apart); a frame the line starts inside stays whole
        let mut f = FrameBorder::new(rect(200.0, 150.0, 900.0, 600.0), DEFAULT_WIDTH);
        assert_eq!(f.divide(Vec2::new(100.0, 420.0), Vec2::new(1000.0, 420.0), HORIZONTAL_GUTTER, VERTICAL_GUTTER), 1);
        assert_eq!(f.frames.len(), 2);
        let b: Vec<(f32, f32)> = f
            .frames
            .iter()
            .map(|p| p.iter().fold((f32::MAX, f32::MIN), |(a, c), q| (a.min(q.y), c.max(q.y))))
            .collect();
        assert!(b.contains(&(150.0, 395.0)) && b.contains(&(445.0, 600.0)), "{b:?}");
        // down, through the lower one only (it starts inside the upper one)
        assert_eq!(f.divide(Vec2::new(550.0, 350.0), Vec2::new(550.0, 700.0), HORIZONTAL_GUTTER, VERTICAL_GUTTER), 1);
        assert_eq!(f.frames.len(), 3);
        assert!(f.frame_at(Vec2::new(550.0, 500.0)).is_none());
        assert!(f.frame_at(Vec2::new(538.0, 500.0)).is_some() && f.frame_at(Vec2::new(562.0, 500.0)).is_some());
        // a slanted line across both lower frames divides both
        assert_eq!(f.divide(Vec2::new(100.0, 520.0), Vec2::new(1000.0, 540.0), HORIZONTAL_GUTTER, VERTICAL_GUTTER), 2);
        assert_eq!(f.frames.len(), 5);
        // a line missing every frame divides none
        assert_eq!(f.divide(Vec2::new(0.0, 650.0), Vec2::new(1000.0, 650.0), 50.0, 20.0), 0);
        assert!(area(&rect(0.0, 0.0, 10.0, 10.0)) > 0.0);
    }
}
