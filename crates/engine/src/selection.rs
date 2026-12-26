//! A selection: how much of each canvas pixel is chosen (0..255). The shapes that make one
//! (rectangles, ellipses, freehand and straight-sided outlines, with or without smoothed edges),
//! how a new one goes with the last (replacing it, added, taken away, or only their overlap kept),
//! and growing, shrinking and inverting it. Painting, filling and clearing keep inside it.

use std::sync::Arc;

use crate::area::Cover;
use crate::geom::{IRect, Vec2};
use crate::raster::{Raster, TILE};

/// How a new selection goes with the one there is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectMode {
    /// It replaces it.
    #[default]
    New,
    Add,
    Remove,
    /// Only where both are.
    Intersect,
}

/// Where a line drawn along the selection's edge goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BorderPlace {
    /// Wholly outside the selection.
    #[default]
    Outside,
    /// Half on each side, the odd pixel inside.
    Centre,
    /// Wholly inside.
    Inside,
}

impl BorderPlace {
    pub const ALL: [BorderPlace; 3] = [BorderPlace::Outside, BorderPlace::Centre, BorderPlace::Inside];
    pub const NAMES: [&'static str; 3] = ["Draw outside", "Draw on border", "Draw inside"];

    /// How much of a line `width` wide lies inside the edge and how much outside.
    fn split(self, width: f32) -> (f32, f32) {
        match self {
            BorderPlace::Outside => (0.0, width),
            BorderPlace::Inside => (width, 0.0),
            BorderPlace::Centre => {
                let inner = (width / 2.0).ceil();
                (inner, (width - inner).max(0.0))
            }
        }
    }

    /// How far out of the selection the middle of a line `width` wide lies (negative: inside).
    pub fn line_offset(self, width: f32) -> f32 {
        let (inner, outer) = self.split(width);
        (outer - inner) / 2.0
    }
}

impl SelectMode {
    pub const ALL: [SelectMode; 4] = [SelectMode::New, SelectMode::Add, SelectMode::Remove, SelectMode::Intersect];

    /// The number the sub tool files keep.
    pub fn code(self) -> i32 {
        match self {
            SelectMode::New => 0,
            SelectMode::Add => 1,
            SelectMode::Remove => 2,
            SelectMode::Intersect => 3,
        }
    }

    pub fn from_code(c: i32) -> SelectMode {
        match c {
            1 => SelectMode::Add,
            2 => SelectMode::Remove,
            3 => SelectMode::Intersect,
            _ => SelectMode::New,
        }
    }
}

/// Sub-rows sampled in each pixel row when edges are smoothed.
const SUB: usize = 4;

/// How much of each pixel of a `width` × `height` canvas is selected.
#[derive(Clone, Debug, PartialEq)]
pub struct Selection {
    width: u32,
    height: u32,
    /// Row by row, 0 (not at all) to 255 (wholly). Shared between copies (undo steps).
    cover: Arc<Vec<u8>>,
}

impl Selection {
    /// The bytes this selection holds, none when `other` is a copy sharing them.
    pub fn bytes_not_in(&self, other: Option<&Selection>) -> u64 {
        if other.is_some_and(|o| Arc::ptr_eq(&self.cover, &o.cover)) { 0 } else { self.cover.len() as u64 }
    }

    fn filled(width: u32, height: u32, v: u8) -> Selection {
        let n = width as usize * height as usize;
        Selection { width, height, cover: Arc::new(vec![v; n]) }
    }

    /// Nothing selected.
    pub fn none(width: u32, height: u32) -> Selection {
        Selection::filled(width, height, 0)
    }

    /// The whole canvas.
    pub fn all(width: u32, height: u32) -> Selection {
        Selection::filled(width, height, 255)
    }

    /// From a coverage list (row by row); none when its length doesn't fit.
    pub fn from_cover(width: u32, height: u32, cover: Vec<u8>) -> Option<Selection> {
        (cover.len() == width as usize * height as usize).then(|| Selection { width, height, cover: Arc::new(cover) })
    }

    /// What `picture` covers, each pixel as far as it is opaque.
    pub fn from_picture(picture: &Raster) -> Selection {
        let (width, height) = (picture.width(), picture.height());
        let wide = width as usize;
        let mut cover = vec![0u8; wide * height as usize];
        for (tx, ty) in picture.tiles_in(picture.bounds()) {
            let Some(tile) = picture.tile(tx, ty) else { continue };
            let (x0, y0) = ((tx * TILE) as usize, (ty * TILE) as usize);
            for (row, px) in tile.px.read().chunks((TILE * 4) as usize).enumerate() {
                let from = (y0 + row) * wide;
                let to = cover.get_mut(from + x0..from + (x0 + TILE as usize).min(wide));
                for (c, p) in to.unwrap_or(&mut []).iter_mut().zip(px.as_chunks::<4>().0) {
                    *c = p[3];
                }
            }
        }
        Selection { width, height, cover: Arc::new(cover) }
    }

    /// How much is selected of the pixels of a picture's tile at `tx`, `ty`, row by row (0 past the
    /// canvas); none when nothing there is.
    pub(crate) fn tile(&self, tx: u32, ty: u32) -> Option<Box<[u8]>> {
        const SIDE: usize = TILE as usize;
        let (x0, y0, wide) = (tx as usize * SIDE, ty as usize * SIDE, self.width as usize);
        let mut out = vec![0u8; SIDE * SIDE];
        let mut any = 0;
        for (y, to) in out.chunks_mut(SIDE).enumerate() {
            let from = (y0 + y) * wide;
            let Some(row) = self.cover.get(from + x0..from + (x0 + SIDE).min(wide)) else { break };
            for (a, b) in to.iter_mut().zip(row) {
                *a = *b;
                any |= *b;
            }
        }
        (any != 0).then(|| out.into_boxed_slice())
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn cover(&self) -> &[u8] {
        &self.cover
    }

    /// How much pixel (`x`, `y`) is selected, 0..255 (none off the canvas).
    pub fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return 0;
        }
        self.cover.get(y as usize * self.width as usize + x as usize).copied().unwrap_or(0)
    }

    /// How much pixel (`x`, `y`) is selected, 0..1.
    pub fn amount(&self, x: i32, y: i32) -> f32 {
        f32::from(self.at(x, y)) / 255.0
    }

    /// Whether nothing at all is selected.
    pub fn is_empty(&self) -> bool {
        self.cover.iter().all(|v| *v == 0)
    }

    /// The pixels touched by the selection.
    pub fn bounds(&self) -> IRect {
        let w = self.width as usize;
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for (y, row) in self.cover.chunks(w.max(1)).enumerate() {
            // (many at once: most of a big canvas isn't selected)
            if row.chunks(256).all(|part| part.iter().fold(0, |a, v| a | v) == 0) {
                continue;
            }
            let Some(first) = row.iter().position(|v| *v > 0) else { continue };
            let last = row.iter().rposition(|v| *v > 0).unwrap_or(first);
            x0 = x0.min(first as i32);
            x1 = x1.max(last as i32 + 1);
            y0 = y0.min(y as i32);
            y1 = y1.max(y as i32 + 1);
        }
        if x0 > x1 { IRect::EMPTY } else { IRect::new(x0, y0, x1, y1) }
    }

    /// The area a pen of `size` pixels paints along `points` (the selection pen): round dabs a
    /// tenth of the size apart, each wholly in or out by its pixel's centre unless `smooth` (a
    /// pixel-wide edge), softened inward as `hardness` (1..100) falls, as dense as `density`
    /// (1..100). A press without a move paints one dab.
    pub fn pen(
        width: u32,
        height: u32,
        points: &[Vec2],
        size: f32,
        smooth: bool,
        hardness: f32,
        density: f32,
    ) -> Selection {
        let mut cover = vec![0u8; width as usize * height as usize];
        let pts: Vec<Vec2> = points.iter().copied().filter(|p| p.is_finite()).collect();
        let r = if size.is_finite() { (size / 2.0).clamp(0.25, 2500.0) } else { 0.5 };
        let top = (if density.is_finite() { density.clamp(1.0, 100.0) } else { 100.0 }) / 100.0;
        let hard = (if hardness.is_finite() { hardness.clamp(1.0, 100.0) } else { 100.0 }) / 100.0;
        // where the dabs fall: every tenth of the size along the path
        let step = (r * 0.2).max(0.5);
        let mut dabs: Vec<Vec2> = Vec::new();
        for (i, p) in pts.iter().enumerate() {
            match pts.get(i + 1) {
                Some(q) => {
                    let len = p.distance(*q);
                    let n = (len / step).ceil().max(1.0) as usize;
                    for k in 0..n {
                        let t = k as f32 / n as f32;
                        dabs.push(Vec2::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t));
                    }
                }
                None => dabs.push(*p),
            }
        }
        let soft = (1.0 - hard) * r;
        for d in dabs {
            let x0 = (d.x - r - 1.0).floor().max(0.0) as u32;
            let y0 = (d.y - r - 1.0).floor().max(0.0) as u32;
            let x1 = ((d.x + r + 1.0).ceil().max(0.0) as u32).min(width);
            let y1 = ((d.y + r + 1.0).ceil().max(0.0) as u32).min(height);
            for y in y0..y1 {
                for x in x0..x1 {
                    let dist = Vec2::new(x as f32 + 0.5, y as f32 + 0.5).distance(d);
                    // the rim: each pixel in or out by its centre, or a pixel-wide smoothed edge;
                    // inside it, a soft tip's fall over its soft band
                    let edge = if smooth { (r - dist + 0.5).clamp(0.0, 1.0) } else { f32::from(u8::from(dist <= r)) };
                    let inner = if soft > 0.0 { ((r - dist) / soft).clamp(0.0, 1.0) } else { 1.0 };
                    let v = (edge * inner * top * 255.0).round() as u8;
                    if let Some(c) = cover.get_mut(y as usize * width as usize + x as usize) {
                        *c = (*c).max(v);
                    }
                }
            }
        }
        Selection { width, height, cover: Arc::new(cover) }
    }

    /// The area inside the outline through `points` (closed back to the first; where it crosses
    /// itself, the parts it rounds twice are left out: a five-pointed star keeps its points and
    /// not its middle, measured), its edges smoothed when `smooth`, else each pixel in or out by
    /// its centre.
    pub fn polygon(width: u32, height: u32, points: &[Vec2], smooth: bool) -> Selection {
        let mut cover = vec![0.0f32; width as usize * height as usize];
        let pts: Vec<Vec2> = points.iter().copied().filter(|p| p.is_finite()).collect();
        if pts.len() >= 3 {
            let (lo, hi) = pts.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| (a.min(p.y), b.max(p.y)));
            let y0 = lo.floor().max(0.0) as u32;
            let y1 = (hi.ceil().max(0.0) as u32).min(height);
            let samples: Vec<f32> =
                if smooth { (0..SUB).map(|s| (s as f32 + 0.5) / SUB as f32).collect() } else { vec![0.5] };
            let weight = 1.0 / samples.len() as f32;
            let mut crossings: Vec<f32> = Vec::new();
            for y in y0..y1 {
                let row = y as usize * width as usize;
                for s in &samples {
                    let sy = y as f32 + s;
                    crossings.clear();
                    for (i, a) in pts.iter().enumerate() {
                        let b = pts.get((i + 1) % pts.len()).copied().unwrap_or(*a);
                        if (a.y <= sy) == (b.y <= sy) {
                            continue;
                        }
                        let t = (sy - a.y) / (b.y - a.y);
                        crossings.push(a.x + (b.x - a.x) * t);
                    }
                    crossings.sort_by(f32::total_cmp);
                    // inside between each odd crossing and the next
                    for &[xa, xb] in crossings.as_chunks::<2>().0 {
                        span(&mut cover, row, width, xa, xb, weight, smooth);
                    }
                }
            }
        }
        let cover = cover.into_iter().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8).collect();
        Selection { width, height, cover: Arc::new(cover) }
    }

    /// The rectangle with corners `a` and `b`.
    pub fn rectangle(width: u32, height: u32, a: Vec2, b: Vec2, smooth: bool) -> Selection {
        let pts = [Vec2::new(a.x, a.y), Vec2::new(b.x, a.y), Vec2::new(b.x, b.y), Vec2::new(a.x, b.y)];
        Selection::polygon(width, height, &pts, smooth)
    }

    /// The ellipse inside the box with corners `a` and `b`.
    pub fn ellipse(width: u32, height: u32, a: Vec2, b: Vec2, smooth: bool) -> Selection {
        Selection::polygon(width, height, &ellipse_points(a, b), smooth)
    }

    /// This selection with `new` brought in by `mode`.
    pub fn combine(&self, new: &Selection, mode: SelectMode) -> Selection {
        if mode == SelectMode::New || new.size() != self.size() {
            return new.clone();
        }
        let f = |a: u8, b: u8| -> u8 {
            match mode {
                SelectMode::New => b,
                SelectMode::Add => a.max(b),
                SelectMode::Remove => ((u32::from(a) * (255 - u32::from(b)) + 127) / 255) as u8,
                SelectMode::Intersect => a.min(b),
            }
        };
        let cover = self.cover.iter().zip(new.cover.iter()).map(|(a, b)| f(*a, *b)).collect();
        Selection { width: self.width, height: self.height, cover: Arc::new(cover) }
    }

    /// Everything not selected, selected.
    pub fn inverted(&self) -> Selection {
        let cover = self.cover.iter().map(|v| 255 - v).collect();
        Selection { width: self.width, height: self.height, cover: Arc::new(cover) }
    }

    /// Whether pixel `i` counts as selected for growing and shrinking (at least half).
    fn solid(&self) -> Vec<bool> {
        self.cover.iter().map(|v| *v >= 128).collect()
    }

    /// The selection grown by `px` pixels all round (whole pixels, half away from zero; under one,
    /// nothing), its corners square or `round`.
    pub fn grown(&self, px: f32, round: bool) -> Selection {
        let px = px.round();
        if !(px.is_finite() && px >= 1.0) {
            return self.clone();
        }
        let d = distance_to(&self.solid(), self.width, self.height, round, false);
        let cover =
            self.cover.iter().zip(d).map(|(v, dist)| if dist > 0.0 && dist <= px + 1e-3 { 255 } else { *v }).collect();
        Selection { width: self.width, height: self.height, cover: Arc::new(cover) }
    }

    /// The selection shrunk by `px` pixels all round (whole pixels as [`Selection::grown`]), its
    /// corners square or `round`; the canvas's edge counts as an edge of the selection when
    /// `at_edge`.
    pub fn shrunk(&self, px: f32, round: bool, at_edge: bool) -> Selection {
        let px = px.round();
        if !(px.is_finite() && px >= 1.0) {
            return self.clone();
        }
        let outside: Vec<bool> = self.solid().into_iter().map(|s| !s).collect();
        let d = distance_to(&outside, self.width, self.height, round, at_edge);
        let cover =
            self.cover.iter().zip(d).map(|(v, dist)| if dist <= px + 1e-3 && *v > 0 { 0 } else { *v }).collect();
        Selection { width: self.width, height: self.height, cover: Arc::new(cover) }
    }

    /// Blur border: the selection's edge softened by a Gaussian `width` pixels across (read: the
    /// weight at `width` 1/255 of the middle's, `width` at most 500; under 1 nothing changes),
    /// across the rows then down the columns, whole levels between, each pixel the floored mean of
    /// its window weighted in 65535ths; the window stops at the selection's bounds grown by the
    /// reach and at the canvas's edge, its weights shared out over what is left.
    pub fn blurred(&self, width: f32) -> Selection {
        let w = if width.is_finite() { f64::from(width).min(500.0) } else { 0.0 };
        if w < 1.0 {
            return self.clone();
        }
        let ln = 255f64.ln();
        let sigma = w / (2.0 * ln).sqrt();
        let reach = (2.0 * sigma * sigma * ln).sqrt().floor() as usize;
        if reach == 0 {
            return self.clone();
        }
        let weights: Vec<u64> = (0..=reach)
            .map(|k| {
                if k == 0 {
                    65535
                } else {
                    (65535.0 * (-((k * k) as f64) / (2.0 * sigma * sigma)).exp()).floor() as u64
                }
            })
            .collect();
        let b = self.bounds();
        if b.is_empty() {
            return self.clone();
        }
        let (cw, ch) = (self.width as usize, self.height as usize);
        let r = reach as i64;
        let x0 = (i64::from(b.x0) - r).max(0) as usize;
        let y0 = (i64::from(b.y0) - r).max(0) as usize;
        let x1 = (i64::from(b.x1) + r).min(cw as i64) as usize;
        let y1 = (i64::from(b.y1) + r).min(ch as i64) as usize;
        // one line of the work area: each place the floored weighted mean of its cut window
        let pass = |line: &[u8]| -> Vec<u8> {
            let n = line.len();
            (0..n)
                .map(|i| {
                    let lo = i.saturating_sub(reach);
                    let hi = (i + reach).min(n.saturating_sub(1));
                    let (mut sum, mut total) = (0u64, 0u64);
                    for (j, v) in line.iter().enumerate().take(hi + 1).skip(lo) {
                        let wgt = weights.get(i.abs_diff(j)).copied().unwrap_or(0);
                        sum += wgt * u64::from(*v);
                        total += wgt;
                    }
                    sum.checked_div(total).map_or(0, |v| v.min(255) as u8)
                })
                .collect()
        };
        let mut cover = self.cover.as_ref().clone();
        let at = |x: usize, y: usize| y * cw + x;
        for y in y0..y1 {
            let line: Vec<u8> = (x0..x1).map(|x| cover.get(at(x, y)).copied().unwrap_or(0)).collect();
            for (x, v) in (x0..x1).zip(pass(&line)) {
                if let Some(c) = cover.get_mut(at(x, y)) {
                    *c = v;
                }
            }
        }
        for x in x0..x1 {
            let line: Vec<u8> = (y0..y1).map(|y| cover.get(at(x, y)).copied().unwrap_or(0)).collect();
            for (y, v) in (y0..y1).zip(pass(&line)) {
                if let Some(c) = cover.get_mut(at(x, y)) {
                    *c = v;
                }
            }
        }
        Selection { width: self.width, height: self.height, cover: Arc::new(cover) }
    }

    /// A line `width` pixels wide along the selection's edge, as a cover byte per pixel: placed by
    /// `place`, its corners square or `round`, its far side soft when `smooth`; the canvas's edge
    /// counts as an edge of the selection when `at_edge` (else a selection reaching it gets no
    /// line there).
    pub fn border_cover(&self, width: f32, place: BorderPlace, round: bool, smooth: bool, at_edge: bool) -> Vec<u8> {
        let mut out = vec![0u8; self.cover.len()];
        if !(width.is_finite() && width > 0.0) {
            return out;
        }
        let (inner, outer) = place.split(width);
        // how much of a pixel `dist` from the edge's other side lies within `reach` of the edge
        let part = |dist: f32, reach: f32| -> u8 {
            let p = if reach <= 0.0 || !dist.is_finite() {
                0.0
            } else if smooth {
                (reach + 1.0 - dist).clamp(0.0, 1.0)
            } else if dist <= reach + 1e-3 {
                1.0
            } else {
                0.0
            };
            (p * 255.0).round() as u8
        };
        let solid = self.solid();
        if inner > 0.0 {
            let outside: Vec<bool> = solid.iter().map(|s| !s).collect();
            let d = distance_to(&outside, self.width, self.height, round, at_edge);
            for ((o, s), dist) in out.iter_mut().zip(&solid).zip(d) {
                if *s {
                    *o = part(dist, inner);
                }
            }
        }
        if outer > 0.0 {
            let d = distance_to(&solid, self.width, self.height, round, false);
            for ((o, s), dist) in out.iter_mut().zip(&solid).zip(d) {
                if !*s {
                    *o = part(dist, outer);
                }
            }
        }
        out
    }

    /// [`Selection::border_cover`] in tiles, worked out only as far round the selection as the line
    /// reaches; none where there is no line.
    pub fn border_area(
        &self,
        width: f32,
        place: BorderPlace,
        round: bool,
        smooth: bool,
        at_edge: bool,
    ) -> Option<Cover> {
        let b = self.bounds();
        if b.is_empty() || !(width.is_finite() && width > 0.0) {
            return None;
        }
        // (past the line, and a pixel not selected on each side where the canvas has one)
        let far = (place.split(width).1.max(0.0).ceil() as i32).min(self.width.max(self.height) as i32) + 2;
        let all = IRect::from_size(self.width, self.height);
        let part = IRect::new(b.x0 - far, b.y0 - far, b.x1 + far, b.y1 + far).intersect(all);
        let (wide, across) = (self.width as usize, part.width() as usize);
        let mut cover = Vec::with_capacity(across * part.height() as usize);
        for y in part.y0..part.y1 {
            let from = y as usize * wide + part.x0 as usize;
            cover.extend_from_slice(self.cover.get(from..from + across).unwrap_or(&[]));
        }
        let near = Selection::from_cover(part.width(), part.height(), cover)?;
        let line = near.border_cover(width, place, round, smooth, at_edge);
        Cover::from_part(self.width, self.height, part, &line).filter(|c| c.tiles().next().is_some())
    }

    /// The selection's border: the edges between pixels selected at least half and the rest
    /// (the canvas's edge included), as segments (x0, y0, x1, y1) in canvas pixels, joined along
    /// their rows and columns.
    pub fn outline(&self) -> Vec<[f32; 4]> {
        let (w, h) = (self.width as i32, self.height as i32);
        let on = |x: i32, y: i32| self.at(x, y) >= 128;
        // (no edge lies further out)
        let b = self.bounds();
        let mut out = Vec::new();
        // across: the edge above each row
        for y in b.y0..=b.y1 {
            let mut start: Option<i32> = None;
            for x in b.x0..=b.x1 {
                let edge = x < w && on(x, y) != on(x, y - 1);
                match (edge, start) {
                    (true, None) => start = Some(x),
                    (false, Some(s)) => {
                        out.push([s as f32, y as f32, x as f32, y as f32]);
                        start = None;
                    }
                    _ => {}
                }
            }
        }
        // down: the edge left of each column
        for x in b.x0..=b.x1 {
            let mut start: Option<i32> = None;
            for y in b.y0..=b.y1 {
                let edge = y < h && on(x, y) != on(x - 1, y);
                match (edge, start) {
                    (true, None) => start = Some(y),
                    (false, Some(s)) => {
                        out.push([x as f32, s as f32, x as f32, y as f32]);
                        start = None;
                    }
                    _ => {}
                }
            }
        }
        out
    }

    /// The selection's border as [`Selection::outline`] has it, each run also split where the
    /// selected side changes and given that side: (x0, y0, x1, y1, nx, ny), (nx, ny) the step from
    /// the edge into the selected pixels (the border is drawn on the pixels just inside the edge).
    pub fn border(&self) -> Vec<[f32; 6]> {
        let (w, h) = (self.width as i32, self.height as i32);
        let on = |x: i32, y: i32| self.at(x, y) >= 128;
        // (no edge lies further out)
        let b = self.bounds();
        let mut out = Vec::new();
        // across: the edge above each row, its selected side below (+1) or above (-1)
        for y in b.y0..=b.y1 {
            let mut start: Option<(i32, f32)> = None;
            for x in b.x0..=b.x1 {
                let side = (x < w && on(x, y) != on(x, y - 1)).then(|| if on(x, y) { 1.0 } else { -1.0 });
                if let Some((s, n)) = start
                    && side != Some(n)
                {
                    out.push([s as f32, y as f32, x as f32, y as f32, 0.0, n]);
                    start = None;
                }
                if let (Some(n), None) = (side, start) {
                    start = Some((x, n));
                }
            }
        }
        // down: the edge left of each column, its selected side right (+1) or left (-1)
        for x in b.x0..=b.x1 {
            let mut start: Option<(i32, f32)> = None;
            for y in b.y0..=b.y1 {
                let side = (y < h && on(x, y) != on(x - 1, y)).then(|| if on(x, y) { 1.0 } else { -1.0 });
                if let Some((s, n)) = start
                    && side != Some(n)
                {
                    out.push([x as f32, s as f32, x as f32, y as f32, n, 0.0]);
                    start = None;
                }
                if let (Some(n), None) = (side, start) {
                    start = Some((y, n));
                }
            }
        }
        out
    }

    /// The selection's border as lines along its pixels' edges (selected at least half against
    /// the rest), the selected pixels on each line's right as it goes (clockwise round a selected
    /// area), with points only where it turns. Each line is closed (its first point not repeated)
    /// unless `at_edge` is off and it ran along the canvas's edge: those stretches are left out
    /// and what is left of it comes as open lines. The bool: closed.
    pub fn border_lines(&self, at_edge: bool) -> Vec<(Vec<Vec2>, bool)> {
        use std::collections::HashMap;
        type P = (i32, i32);
        let (w, h) = (self.width as i32, self.height as i32);
        let on = |x: i32, y: i32| self.at(x, y) >= 128;
        // every pixel edge on the border, from one corner to the next, the selected pixel right
        let mut from: HashMap<P, Vec<P>> = HashMap::new();
        for y in 0..=h {
            for x in 0..w {
                match (on(x, y - 1), on(x, y)) {
                    (false, true) => from.entry((x, y)).or_default().push((x + 1, y)),
                    (true, false) => from.entry((x + 1, y)).or_default().push((x, y)),
                    _ => {}
                }
            }
        }
        for x in 0..=w {
            for y in 0..h {
                match (on(x - 1, y), on(x, y)) {
                    (true, false) => from.entry((x, y)).or_default().push((x, y + 1)),
                    (false, true) => from.entry((x, y + 1)).or_default().push((x, y)),
                    _ => {}
                }
            }
        }
        let mut starts: Vec<P> = from.keys().copied().collect();
        starts.sort_unstable_by_key(|p| (p.1, p.0));
        let on_canvas_edge =
            |a: P, b: P| (a.1 == b.1 && (a.1 == 0 || a.1 == h)) || (a.0 == b.0 && (a.0 == 0 || a.0 == w));
        // the points of a run of corners where the way turns (its ends kept when open)
        let turns = |run: &[P], closed: bool| -> Vec<Vec2> {
            let n = run.len();
            // the step out of each corner to the next (the last one's back to the first)
            let dirs: Vec<P> =
                run.iter().zip(run.iter().cycle().skip(1)).map(|(a, b)| (b.0 - a.0, b.1 - a.1)).collect();
            run.iter()
                .enumerate()
                .filter(|&(i, _)| (!closed && (i == 0 || i + 1 == n)) || dirs.get((i + n - 1) % n) != dirs.get(i))
                .map(|(_, p)| Vec2::new(p.0 as f32, p.1 as f32))
                .collect()
        };
        let mut lines = Vec::new();
        for s in starts {
            while let Some(first) = from.get_mut(&s).and_then(|v| v.pop()) {
                let mut run = vec![s];
                let (mut at, mut dir) = (first, (first.0 - s.0, first.1 - s.1));
                while at != s {
                    run.push(at);
                    let Some(outs) = from.get_mut(&at).filter(|o| !o.is_empty()) else { break };
                    // where two selected areas touch at a corner, turn right: each keeps its line
                    let pick = [(-dir.1, dir.0), dir, (dir.1, -dir.0)]
                        .iter()
                        .find_map(|d| outs.iter().position(|o| (o.0 - at.0, o.1 - at.1) == *d))
                        .unwrap_or(0);
                    let next = outs.swap_remove(pick);
                    dir = (next.0 - at.0, next.1 - at.1);
                    at = next;
                }
                // each step from a corner to the next (the last one's back to the first)
                let steps: Vec<(P, P)> = run.iter().copied().zip(run.iter().copied().cycle().skip(1)).collect();
                match steps.iter().position(|&(a, b)| on_canvas_edge(a, b)) {
                    Some(k) if !at_edge => {
                        // the stretches off the canvas's edge, from just after one on it
                        let mut part: Vec<P> = Vec::new();
                        for &(a, b) in steps.iter().cycle().skip(k + 1).take(steps.len()) {
                            if on_canvas_edge(a, b) {
                                if part.len() > 1 {
                                    lines.push((turns(&part, false), false));
                                }
                                part.clear();
                            } else {
                                if part.is_empty() {
                                    part.push(a);
                                }
                                part.push(b);
                            }
                        }
                    }
                    _ => lines.push((turns(&run, true), true)),
                }
            }
        }
        lines
    }
}

/// A line pushed `d` to its left as it goes (out of the selection for
/// [`Selection::border_lines`]; a negative `d` the other way): each side moved `d` along its
/// normal, its corners where the moved sides meet (square corners stay square).
pub fn offset_line(points: &[Vec2], closed: bool, d: f32) -> Vec<Vec2> {
    let n = points.len();
    let normal = |a: Vec2, b: Vec2| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = dx.hypot(dy);
        if len > 0.0 { Vec2::new(dy / len, -dx / len) } else { Vec2::default() }
    };
    points
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let before = i.checked_sub(1).or(closed.then_some(n - 1)).and_then(|j| points.get(j));
            let after = (i + 1 < n).then_some(i + 1).or(closed.then_some(0)).and_then(|j| points.get(j));
            let nb = before.map(|&q| normal(q, p));
            let na = after.map(|&q| normal(p, q));
            let m = match (nb, na) {
                (Some(a), Some(b)) => {
                    let cos = a.x * b.x + a.y * b.y;
                    if cos > -0.9 { (a + b) * (1.0 / (1.0 + cos)) } else { a }
                }
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => Vec2::default(),
            };
            p + m * d
        })
        .collect()
}

/// An ellipse's outline inside the box with corners `a` and `b`, as many corners as keep it round.
pub fn ellipse_points(a: Vec2, b: Vec2) -> Vec<Vec2> {
    let c = Vec2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let (rx, ry) = ((b.x - a.x).abs() / 2.0, (b.y - a.y).abs() / 2.0);
    let n = ((rx + ry) * 1.5).clamp(24.0, 2048.0) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32 * std::f32::consts::TAU;
            Vec2::new(c.x + rx * t.cos(), c.y + ry * t.sin())
        })
        .collect()
}

/// Adds the span from `xa` to `xb` of one sample row into `cover`'s row at `row`: whole pixels by
/// `weight`, the end pixels by the part covered (smooth), or the pixels whose centres are inside.
fn span(cover: &mut [f32], row: usize, width: u32, xa: f32, xb: f32, weight: f32, smooth: bool) {
    let (xa, xb) = (xa.max(0.0), xb.min(width as f32));
    if xb <= xa {
        return;
    }
    if !smooth {
        let first = (xa - 0.5).ceil().max(0.0) as usize;
        let last = ((xb - 0.5).ceil().max(0.0) as usize).min(width as usize);
        for x in first..last {
            if let Some(c) = cover.get_mut(row + x) {
                *c += weight;
            }
        }
        return;
    }
    let (fa, fb) = (xa.floor() as usize, xb.floor() as usize);
    if fa == fb {
        if let Some(c) = cover.get_mut(row + fa) {
            *c += (xb - xa) * weight;
        }
        return;
    }
    if let Some(c) = cover.get_mut(row + fa) {
        *c += (fa as f32 + 1.0 - xa) * weight;
    }
    for x in fa + 1..fb.min(width as usize) {
        if let Some(c) = cover.get_mut(row + x) {
            *c += weight;
        }
    }
    if fb < width as usize
        && let Some(c) = cover.get_mut(row + fb)
    {
        *c += (xb - fb as f32) * weight;
    }
}

#[cfg(test)]
thread_local! {
    /// How many pixels' distances were worked out on this thread (the tests').
    static MEASURED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Each pixel's distance to the nearest pixel that is `on` (0 on them), in pixels: straight-line
/// (`round`) or the larger of across and down (square). With `edge`, the canvas's border counts as
/// `on` just outside it. Nothing on: infinite everywhere.
pub fn distance_to(on: &[bool], width: u32, height: u32, round: bool, edge: bool) -> Vec<f32> {
    let (w, h) = (width as usize, height as usize);
    let n = w * h;
    if on.len() != n || n == 0 {
        return vec![f32::INFINITY; n];
    }
    #[cfg(test)]
    MEASURED.with(|m| m.set(m.get() + n));
    let big = (w + h + 2) as f32;
    if !round {
        // square: two passes over the 8 neighbours
        let mut d: Vec<f32> = on.iter().map(|o| if *o { 0.0 } else { big }).collect();
        if edge {
            for y in 0..h {
                for x in 0..w {
                    let border = (x + 1).min(y + 1).min(w - x).min(h - y) as f32;
                    if let Some(v) = d.get_mut(y * w + x) {
                        *v = v.min(border);
                    }
                }
            }
        }
        let get = |d: &[f32], x: isize, y: isize| -> f32 {
            if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
                big
            } else {
                d.get(y as usize * w + x as usize).copied().unwrap_or(big)
            }
        };
        for y in 0..h as isize {
            for x in 0..w as isize {
                let m = [(-1, -1), (0, -1), (1, -1), (-1, 0)].iter().map(|(dx, dy)| get(&d, x + dx, y + dy) + 1.0);
                let best = m.fold(f32::INFINITY, f32::min);
                if let Some(v) = d.get_mut(y as usize * w + x as usize) {
                    *v = v.min(best);
                }
            }
        }
        for y in (0..h as isize).rev() {
            for x in (0..w as isize).rev() {
                let m = [(1, 1), (0, 1), (-1, 1), (1, 0)].iter().map(|(dx, dy)| get(&d, x + dx, y + dy) + 1.0);
                let best = m.fold(f32::INFINITY, f32::min);
                if let Some(v) = d.get_mut(y as usize * w + x as usize) {
                    *v = v.min(best);
                }
            }
        }
        return d.into_iter().map(|v| if v >= big { f32::INFINITY } else { v }).collect();
    }
    // round: the squared distance worked down the columns, then along the rows (lower envelope
    // of parabolas), exact
    let inf = 1e20f32;
    let mut f: Vec<f32> = on.iter().map(|o| if *o { 0.0 } else { inf }).collect();
    if edge {
        // the border just outside, as a ring of on pixels: padded by one
        let (pw, ph) = (w + 2, h + 2);
        let mut padded = vec![true; pw * ph];
        for y in 0..h {
            for x in 0..w {
                if let (Some(p), Some(o)) = (padded.get_mut((y + 1) * pw + x + 1), on.get(y * w + x)) {
                    *p = *o;
                }
            }
        }
        let d = distance_to(&padded, pw as u32, ph as u32, true, false);
        let mut out = vec![0.0; n];
        for y in 0..h {
            for x in 0..w {
                if let (Some(o), Some(v)) = (out.get_mut(y * w + x), d.get((y + 1) * pw + x + 1)) {
                    *o = *v;
                }
            }
        }
        return out;
    }
    let mut col = vec![0.0f32; h.max(w)];
    let mut res = vec![0.0f32; h.max(w)];
    for x in 0..w {
        for y in 0..h {
            if let (Some(c), Some(v)) = (col.get_mut(y), f.get(y * w + x)) {
                *c = *v;
            }
        }
        transform_1d(col.get(..h).unwrap_or(&[]), res.get_mut(..h).unwrap_or(&mut []));
        for y in 0..h {
            if let (Some(v), Some(r)) = (f.get_mut(y * w + x), res.get(y)) {
                *v = *r;
            }
        }
    }
    for y in 0..h {
        let row = f.get(y * w..(y + 1) * w).map(<[f32]>::to_vec).unwrap_or_default();
        transform_1d(&row, res.get_mut(..w).unwrap_or(&mut []));
        for x in 0..w {
            if let (Some(v), Some(r)) = (f.get_mut(y * w + x), res.get(x)) {
                *v = *r;
            }
        }
    }
    f.into_iter().map(|v| if v >= inf * 0.5 { f32::INFINITY } else { v.sqrt() }).collect()
}

/// The squared distance transform of one line: `out[q]` = min over p of (q − p)² + f[p] (the
/// lower envelope of parabolas rooted at each p).
fn transform_1d(f: &[f32], out: &mut [f32]) {
    let n = f.len().min(out.len());
    if n == 0 {
        return;
    }
    let fv = |i: usize| f64::from(f.get(i).copied().unwrap_or(f32::INFINITY));
    // the parabolas kept (their roots) and where each starts to be the lowest
    let mut v: Vec<usize> = Vec::with_capacity(n);
    let mut z: Vec<f64> = Vec::with_capacity(n + 1);
    v.push(0);
    z.push(f64::NEG_INFINITY);
    for q in 1..n {
        let fq = fv(q) + (q * q) as f64;
        loop {
            let p = v.last().copied().unwrap_or(0);
            let s = (fq - (fv(p) + (p * p) as f64)) / (2.0 * (q as f64 - p as f64));
            let start = z.last().copied().unwrap_or(f64::NEG_INFINITY);
            if s <= start && v.len() > 1 {
                v.pop();
                z.pop();
                continue;
            }
            if s <= start {
                // lower than the only one kept, everywhere
                v.clear();
                z.clear();
                v.push(q);
                z.push(f64::NEG_INFINITY);
            } else {
                v.push(q);
                z.push(s);
            }
            break;
        }
    }
    let mut k = 0usize;
    for (q, o) in out.iter_mut().enumerate().take(n) {
        while z.get(k + 1).is_some_and(|b| *b < q as f64) {
            k += 1;
        }
        let p = v.get(k).copied().unwrap_or(0);
        let d = q as f64 - p as f64;
        *o = (d * d + fv(p)) as f32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_is_worked_out_round_the_selection_alone_and_is_the_whole_canvass() {
        let (w, h) = (300, 200);
        let v = Vec2::new;
        let shapes = [
            Selection::rectangle(w, h, v(100.0, 60.0), v(131.0, 90.0), false),
            Selection::ellipse(w, h, v(120.3, 70.7), v(170.2, 110.1), true),
            // against the canvas's edges
            Selection::rectangle(w, h, v(0.0, 0.0), v(40.0, 30.0), false),
            Selection::ellipse(w, h, v(270.0, 150.0), v(340.0, 230.0), true),
            Selection::rectangle(w, h, v(0.0, 90.0), v(300.0, 110.0), false),
            Selection::all(w, h),
            Selection::none(w, h),
        ];
        let measured = || MEASURED.with(std::cell::Cell::get);
        for (k, sel) in shapes.iter().enumerate() {
            for place in [BorderPlace::Inside, BorderPlace::Centre, BorderPlace::Outside] {
                for (width, bits) in (0..8).flat_map(|b| [(1.0, b), (3.0, b), (20.0, b), (1e9, b)]) {
                    let (round, smooth, at_edge) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
                    let start = measured();
                    let whole = sel.border_cover(width, place, round, smooth, at_edge);
                    let before = measured() - start;
                    let near = sel.border_area(width, place, round, smooth, at_edge);
                    let now = measured() - start - before;
                    let rows = near.as_ref().map_or_else(|| vec![0; whole.len()], Cover::to_rows);
                    assert!(rows == whole, "shape {k}, {width} px {place:?} {round} {smooth} {at_edge}");
                    assert_eq!(near.is_none(), whole.iter().all(|c| *c == 0));
                    if k < 2 && width <= 20.0 {
                        assert!(now * 4 < before, "{now} pixels measured for {before}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_pictures_selection_is_taken_by_the_tile() {
        let mut r = Raster::new(150, 90);
        for (x, y) in (0..90).flat_map(|y| (70..150).map(move |x| (x, y))).filter(|(x, y)| (x + y) % 3 > 0) {
            let a = ((x * 5 + y) % 256) as u8;
            r.set_pixel(x, y, [0, a / 2, a, a]);
        }
        let one_by_one: Vec<u8> = (0..150 * 90).map(|k| r.pixel(k % 150, k / 150)[3]).collect();
        let before = crate::raster::SINGLY.with(std::cell::Cell::get);
        let s = Selection::from_picture(&r);
        assert_eq!(crate::raster::SINGLY.with(std::cell::Cell::get), before, "no pixel one by one");
        assert_eq!((s.size(), s.cover()), ((150, 90), one_by_one.as_slice()));
    }

    #[test]
    fn blur_border_is_the_read_gaussian_cut_at_the_canvas() {
        // a square 100 px across in a 200 px canvas, blurred 10 px: a ramp across its edge
        let cover: Vec<u8> = (0..200)
            .flat_map(|y| (0..200).map(move |x| if (50..150).contains(&x) && (50..150).contains(&y) { 255 } else { 0 }))
            .collect();
        let sel = Selection::from_cover(200, 200, cover).unwrap();
        let b = sel.blurred(10.0);
        let row: Vec<u8> = (30..70).map(|x| b.at(x, 100)).collect();
        assert!(row.windows(2).all(|w| w[0] <= w[1]), "{row:?}");
        assert_eq!((b.at(39, 100), b.at(100, 100), b.at(61, 100)), (0, 255, 255));
        // the two pixels either side of the edge share the whole (floored)
        let pair = u32::from(b.at(49, 100)) + u32::from(b.at(50, 100));
        assert!((254..=255).contains(&pair), "{pair}");
        assert!(b.at(50, 100) > 128 && b.at(49, 100) < 128);
        // soft: neither side whole
        assert!(b.at(50, 100) < 255 && b.at(49, 100) > 0, "{} {}", b.at(49, 100), b.at(50, 100));
        assert!(b.at(44, 100) > 0 && b.at(55, 100) < 255);
        // under a pixel nothing changes; the canvas's edge counts as selected beyond
        assert_eq!(sel.blurred(0.9), sel);
        let all = Selection::all(64, 64);
        assert_eq!(all.blurred(10.0), all);
    }

    #[test]
    fn the_pen_paints_round_dabs_along_its_path() {
        let pts = [Vec2::new(10.0, 20.0), Vec2::new(50.0, 20.0)];
        let hard = Selection::pen(80, 40, &pts, 10.0, false, 100.0, 100.0);
        // a band 10 px tall from x 5 to 55, each pixel in or out
        assert_eq!((hard.at(30, 20), hard.at(30, 16), hard.at(30, 14)), (255, 255, 0));
        assert_eq!((hard.at(6, 20), hard.at(3, 20), hard.at(54, 20), hard.at(57, 20)), (255, 0, 255, 0));
        assert!(hard.cover().iter().all(|v| *v == 0 || *v == 255));
        let b = hard.bounds();
        assert!((b.x0, b.y0, b.x1, b.y1) == (5, 15, 55, 25), "{b:?}");
        // smoothed: partial pixels at the rim; softer: less inside the rim; thinner: less over all
        let smooth = Selection::pen(80, 40, &pts, 10.0, true, 100.0, 100.0);
        assert!(smooth.cover().iter().any(|v| *v > 0 && *v < 255));
        let soft = Selection::pen(80, 40, &pts, 10.0, true, 30.0, 100.0);
        assert!(soft.at(30, 17) < smooth.at(30, 17) && soft.at(30, 20) == 255);
        assert_eq!(Selection::pen(80, 40, &pts, 10.0, false, 100.0, 50.0).at(30, 20), 128);
        // one press: one dab
        let dot = Selection::pen(80, 40, &pts[..1], 6.0, false, 100.0, 100.0);
        assert_eq!((dot.at(10, 20), dot.at(10, 25)), (255, 0));
    }

    fn count(s: &Selection) -> usize {
        s.cover().iter().filter(|v| **v >= 128).count()
    }

    #[test]
    fn a_rectangle_selects_its_pixels_whole_and_its_edges_in_part_when_smoothed() {
        let s = Selection::rectangle(20, 10, Vec2::new(2.0, 3.0), Vec2::new(8.0, 7.0), false);
        assert_eq!(count(&s), 6 * 4);
        assert_eq!(s.bounds(), IRect::new(2, 3, 8, 7));
        assert_eq!((s.at(2, 3), s.at(7, 6), s.at(8, 6), s.at(1, 3)), (255, 255, 0, 0));
        // half a pixel in: smoothed, half; hard, in or out by the centre
        let soft = Selection::rectangle(20, 10, Vec2::new(2.5, 3.0), Vec2::new(8.0, 7.0), true);
        assert!((i32::from(soft.at(2, 4)) - 128).abs() <= 1, "{}", soft.at(2, 4));
        assert_eq!(soft.at(3, 4), 255);
        // the corners either way round
        let back = Selection::rectangle(20, 10, Vec2::new(8.0, 7.0), Vec2::new(2.0, 3.0), false);
        assert_eq!(back, s);
        assert!(Selection::none(4, 4).is_empty() && !Selection::all(4, 4).is_empty());
        assert_eq!(Selection::all(4, 3).bounds(), IRect::new(0, 0, 4, 3));
        assert_eq!(Selection::none(4, 3).bounds(), IRect::EMPTY);
    }

    #[test]
    fn an_ellipse_and_a_freehand_outline_select_what_they_enclose() {
        let e = Selection::ellipse(100, 100, Vec2::new(10.0, 10.0), Vec2::new(90.0, 90.0), true);
        // a circle of radius 40: about π·40² pixels
        let area: f32 = e.cover().iter().map(|v| f32::from(*v) / 255.0).sum();
        assert!((area - std::f32::consts::PI * 1600.0).abs() < 30.0, "{area}");
        assert_eq!((e.at(50, 50), e.at(12, 12)), (255, 0));
        // a figure of eight crossing itself: both loops selected
        let eight = [Vec2::new(10.0, 10.0), Vec2::new(30.0, 30.0), Vec2::new(30.0, 10.0), Vec2::new(10.0, 30.0)];
        let f = Selection::polygon(40, 40, &eight, false);
        assert_eq!((f.at(15, 20), f.at(25, 20), f.at(20, 12)), (255, 255, 0));
        // too few points or off the canvas: nothing
        assert!(Selection::polygon(10, 10, &eight[..2], true).is_empty());
        assert!(Selection::rectangle(10, 10, Vec2::new(20.0, 20.0), Vec2::new(30.0, 30.0), true).is_empty());
    }

    #[test]
    fn modes_add_take_away_and_keep_the_overlap() {
        let a = Selection::rectangle(20, 10, Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0), false);
        let b = Selection::rectangle(20, 10, Vec2::new(5.0, 0.0), Vec2::new(15.0, 10.0), false);
        assert_eq!(count(&a.combine(&b, SelectMode::New)), 100);
        assert_eq!(count(&a.combine(&b, SelectMode::Add)), 150);
        assert_eq!(count(&a.combine(&b, SelectMode::Remove)), 50);
        assert_eq!(count(&a.combine(&b, SelectMode::Intersect)), 50);
        assert_eq!(count(&a.inverted()), 100);
        for m in SelectMode::ALL {
            assert_eq!(SelectMode::from_code(m.code()), m);
        }
    }

    #[test]
    fn growing_and_shrinking_go_by_the_width_square_or_round() {
        let dot = Selection::rectangle(41, 41, Vec2::new(20.0, 20.0), Vec2::new(21.0, 21.0), false);
        // square: a 2k+1 square; round: a disc
        assert_eq!(count(&dot.grown(3.0, false)), 49);
        let disc = dot.grown(10.0, true);
        let n = count(&disc) as f32;
        assert!((n - std::f32::consts::PI * 100.0).abs() < 25.0, "{n}");
        assert_eq!((disc.at(30, 20), disc.at(28, 28)), (255, 0));
        // shrinking takes the same back off
        let sq = Selection::rectangle(41, 41, Vec2::new(10.0, 10.0), Vec2::new(31.0, 31.0), false);
        assert_eq!(count(&sq.shrunk(2.0, false, true)), 17 * 17);
        // at the canvas's edge: shrinks from it only when asked
        let all = Selection::all(20, 20);
        assert_eq!(count(&all.shrunk(1.0, false, true)), 18 * 18);
        assert_eq!(count(&all.shrunk(1.0, false, false)), 400);
        assert_eq!(count(&all.shrunk(2.0, true, true)), 16 * 16);
        // nothing to grow from stays nothing
        assert!(Selection::none(5, 5).grown(3.0, true).is_empty());
    }

    #[test]
    fn expand_and_shrink_widths_go_in_whole_pixels() {
        // a 10 px box grown by 12.5 square: 13 each side, 36 across
        let b = Selection::rectangle(60, 60, Vec2::new(25.0, 25.0), Vec2::new(35.0, 35.0), false);
        assert_eq!(count(&b.grown(12.5, false)), 36 * 36);
        assert_eq!(count(&b.grown(12.4, false)), 34 * 34);
        // under one pixel nothing happens
        assert_eq!(count(&b.grown(0.4, false)), 100);
        assert_eq!(count(&b.shrunk(0.4, false, true)), 100);
        // shrinking 2.5 takes 3 off each side
        let sq = Selection::rectangle(60, 60, Vec2::new(10.0, 10.0), Vec2::new(30.0, 30.0), false);
        assert_eq!(count(&sq.shrunk(2.5, false, true)), 14 * 14);
    }

    #[test]
    fn a_border_inside_a_square_selection_is_a_frame_of_its_width() {
        use BorderPlace::*;
        let full = |c: &[u8]| c.iter().filter(|v| **v == 255).count();
        // a 30 px square from 5 to 35 on a 40 px canvas
        let sq = Selection::rectangle(40, 40, Vec2::new(5.0, 5.0), Vec2::new(35.0, 35.0), false);
        let inside = sq.border_cover(10.0, Inside, false, false, false);
        assert_eq!(full(&inside), 30 * 30 - 10 * 10);
        let at = |c: &[u8], x: usize, y: usize| c[y * 40 + x];
        assert_eq!((at(&inside, 5, 5), at(&inside, 14, 20), at(&inside, 15, 20), at(&inside, 4, 20)), (255, 255, 0, 0));
        // outside: a ring round it, square corners filled
        let outside = sq.border_cover(3.0, Outside, false, false, false);
        assert_eq!(full(&outside), 36 * 36 - 30 * 30);
        assert_eq!((at(&outside, 2, 2), at(&outside, 5, 5), at(&outside, 1, 20)), (255, 0, 0));
        // on the border: half each side, the odd pixel inside
        assert_eq!(full(&sq.border_cover(4.0, Centre, false, false, false)), 34 * 34 - 26 * 26);
        assert_eq!(full(&sq.border_cover(3.0, Centre, false, false, false)), 32 * 32 - 26 * 26);
        // round corners leave the outer corner off; anti-aliased, partly
        let r = sq.border_cover(3.0, Outside, true, false, false);
        assert_eq!((at(&r, 2, 2), at(&r, 3, 2), at(&r, 3, 3), at(&r, 2, 20)), (0, 0, 255, 255));
        let soft = sq.border_cover(3.0, Outside, true, true, false);
        assert!(at(&soft, 3, 2) > 0 && at(&soft, 3, 2) < 255, "{}", at(&soft, 3, 2));
        assert_eq!((at(&soft, 2, 2), at(&soft, 3, 3)), (0, 255));
        // the canvas's edge counts only when asked
        let all = Selection::all(40, 40);
        assert_eq!(full(&all.border_cover(2.0, Inside, false, false, true)), 40 * 40 - 36 * 36);
        assert_eq!(full(&all.border_cover(2.0, Inside, false, false, false)), 0);
        assert_eq!(full(&Selection::none(8, 8).border_cover(2.0, Centre, true, true, true)), 0);
    }

    #[test]
    fn the_outline_runs_round_the_selected_pixels() {
        let s = Selection::rectangle(10, 10, Vec2::new(2.0, 3.0), Vec2::new(6.0, 5.0), false);
        let mut o = s.outline();
        o.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(o, vec![[2.0, 3.0, 2.0, 5.0], [2.0, 3.0, 6.0, 3.0], [2.0, 5.0, 6.0, 5.0], [6.0, 3.0, 6.0, 5.0]]);
        // the canvas's edge closes a selection reaching it
        assert_eq!(Selection::all(3, 2).outline().len(), 4);
        assert!(Selection::none(3, 2).outline().is_empty());
    }

    #[test]
    fn border_lines_go_clockwise_round_each_area_and_move_out_square_cornered() {
        let v = |p: &[(f32, f32)]| p.iter().map(|&(x, y)| Vec2::new(x, y)).collect::<Vec<_>>();
        let s = Selection::rectangle(10, 10, Vec2::new(2.0, 3.0), Vec2::new(6.0, 5.0), false);
        let lines = s.border_lines(false);
        assert_eq!(lines, vec![(v(&[(2.0, 3.0), (6.0, 3.0), (6.0, 5.0), (2.0, 5.0)]), true)]);
        // out by 1.5 (a 3 px line outside), the corners still square; in by 1.5 the other way
        let out = offset_line(&lines[0].0, true, BorderPlace::Outside.line_offset(3.0));
        assert_eq!(out, v(&[(0.5, 1.5), (7.5, 1.5), (7.5, 6.5), (0.5, 6.5)]));
        assert_eq!(offset_line(&lines[0].0, true, -0.5), v(&[(2.5, 3.5), (5.5, 3.5), (5.5, 4.5), (2.5, 4.5)]));
        let place = |p: BorderPlace, w: f32| p.line_offset(w);
        assert_eq!(
            (place(BorderPlace::Inside, 3.0), place(BorderPlace::Centre, 3.0), place(BorderPlace::Centre, 4.0)),
            (-1.5, -0.5, 0.0)
        );
        // the canvas's edge: a line there only when asked, else the rest as an open line
        let all = Selection::all(4, 3);
        assert!(all.border_lines(false).is_empty());
        assert_eq!(all.border_lines(true), vec![(v(&[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)]), true)]);
        let left = Selection::rectangle(10, 10, Vec2::new(0.0, 2.0), Vec2::new(4.0, 5.0), false);
        let open = left.border_lines(false);
        assert_eq!(open, vec![(v(&[(0.0, 2.0), (4.0, 2.0), (4.0, 5.0), (0.0, 5.0)]), false)]);
        // an open line's ends move straight out
        assert_eq!(offset_line(&open[0].0, false, 1.0), v(&[(0.0, 1.0), (5.0, 1.0), (5.0, 6.0), (0.0, 6.0)]));
        // two pixels touching at a corner keep a line each
        let mut c = vec![0u8; 16];
        c[4 + 1] = 255;
        c[2 * 4 + 2] = 255;
        let two = Selection::from_cover(4, 4, c).unwrap().border_lines(true);
        assert_eq!(two.len(), 2);
        assert!(two.iter().all(|(p, closed)| *closed && p.len() == 4), "{two:?}");
        assert!(Selection::none(3, 2).border_lines(true).is_empty());
    }

    #[test]
    fn the_border_knows_which_side_is_selected() {
        let s = Selection::rectangle(10, 10, Vec2::new(2.0, 3.0), Vec2::new(6.0, 5.0), false);
        let mut o = s.border();
        o.sort_by(|a, b| a.partial_cmp(b).unwrap());
        // the left and top edges have the selection after them, the right and bottom before
        assert_eq!(
            o,
            vec![
                [2.0, 3.0, 2.0, 5.0, 1.0, 0.0],
                [2.0, 3.0, 6.0, 3.0, 0.0, 1.0],
                [2.0, 5.0, 6.0, 5.0, 0.0, -1.0],
                [6.0, 3.0, 6.0, 5.0, -1.0, 0.0]
            ]
        );
        // two squares touching at a row: the shared edge splits where the selected side changes
        let a = Selection::rectangle(10, 10, Vec2::new(0.0, 0.0), Vec2::new(3.0, 3.0), false);
        let b = Selection::rectangle(10, 10, Vec2::new(3.0, 3.0), Vec2::new(6.0, 6.0), false);
        let both = a.combine(&b, SelectMode::Add).border();
        let row3: Vec<_> = both.iter().filter(|s| s[1] == 3.0 && s[3] == 3.0).collect();
        assert_eq!(row3, vec![&[0.0, 3.0, 3.0, 3.0, 0.0, -1.0], &[3.0, 3.0, 6.0, 3.0, 0.0, 1.0]]);
        // the same edges as the outline, none lost
        let len = |v: &[[f32; 4]]| v.iter().map(|s| (s[2] - s[0]) + (s[3] - s[1])).sum::<f32>();
        let blen: f32 = both.iter().map(|s| (s[2] - s[0]) + (s[3] - s[1])).sum();
        assert_eq!(blen, len(&a.combine(&b, SelectMode::Add).outline()));
    }

    #[test]
    fn a_self_crossing_outline_leaves_out_what_it_rounds_twice() {
        // a five-pointed star drawn in one line: its points selected, its middle not
        let star: Vec<Vec2> = (0..5)
            .map(|k| {
                let a = (k as f32 * 144.0 - 90.0).to_radians();
                Vec2::new(50.0 + 40.0 * a.cos(), 50.0 + 40.0 * a.sin())
            })
            .collect();
        for smooth in [false, true] {
            let s = Selection::polygon(100, 100, &star, smooth);
            assert_eq!(s.at(50, 50), 0, "{smooth}");
            assert_eq!(s.at(50, 15), 255, "{smooth}");
            assert_eq!(s.at(5, 5), 0, "{smooth}");
        }
    }

    #[test]
    fn distances_are_exact_both_ways() {
        let mut on = vec![false; 7 * 5];
        on[2 * 7 + 3] = true;
        let round = distance_to(&on, 7, 5, true, false);
        let square = distance_to(&on, 7, 5, false, false);
        assert_eq!(round[2 * 7 + 3], 0.0);
        assert!((round[0] - (9.0f32 + 4.0).sqrt()).abs() < 1e-4);
        assert_eq!(square[0], 3.0);
        assert!(distance_to(&[false; 4], 2, 2, true, false).iter().all(|d| d.is_infinite()));
        let edge = distance_to(&[false; 9], 3, 3, true, true);
        assert_eq!((edge[0], edge[4]), (1.0, 2.0));
    }
}
