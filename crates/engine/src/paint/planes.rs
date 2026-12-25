//! The numbers a stroke keeps while it is painted, by the canvas's tiles: how far each pixel is covered,
//! the paint on it and so on, only where dabs went. Each tile knows a little of what it holds
//! ([`Mark`]), so that a dab that can change nothing there is told without going over its pixels.

use std::sync::Arc;

use crate::geom::IRect;
use crate::raster::{Raster, TILE};
use crate::rows::Row;

/// A tile's side and its pixels.
pub(super) const SIDE: usize = TILE as usize;
pub(super) const TILE_PX: usize = SIDE * SIDE;

/// A tile's numbers of one kind, none where nothing was painted: one after another for each pixel, row by
/// row, then those of the next channel. Shared until changed, so that a copy of the stroke is cheap.
pub(super) type Slot = Option<Arc<Vec<f32>>>;

/// The pixels a stroke's numbers are kept for: every one of the canvas, or one in each `step` × `step` of
/// them (what a brush that mixes colours picks up under a wide dab is looked at so).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Grid {
    pub step: i32,
    /// The canvas pixel of the first one, across and down.
    pub first: i32,
}

impl Grid {
    pub const WHOLE: Grid = Grid { step: 1, first: 0 };

    /// One pixel in each `step` × `step`, about in its middle.
    pub fn thin(step: i32) -> Grid {
        Grid { step, first: step / 2 }
    }

    /// The canvas's place of the grid's `g`.
    pub fn at(self, g: i32) -> i32 {
        g * self.step + self.first
    }

    /// The grid's pixels within the canvas's `r`.
    pub fn within(self, r: IRect) -> IRect {
        if r.is_empty() {
            return IRect::EMPTY;
        }
        let on = |v: i32| (v - self.first + self.step - 1).div_euclid(self.step);
        let g = IRect::new(on(r.x0), on(r.y0), on(r.x1), on(r.y1));
        if g.is_empty() { IRect::EMPTY } else { g }
    }
}

/// What is known of a tile without going over its pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Mark {
    /// Every pixel is covered whole, and by the second brush's mask.
    pub whole: bool,
    pub dual_whole: bool,
    /// Every pixel is covered by half at least.
    pub half: bool,
    /// The least of the pixels' caps and texture densities, where the tile is whole.
    pub cap: f32,
    pub density: f32,
    /// The numbers changed since the layer was worked out from them.
    pub dirty: bool,
    /// The layer shows the stroke's tail there: more than the numbers hold.
    pub tailed: bool,
}

impl Mark {
    /// Whether the layer isn't as the numbers have it.
    pub fn stale(self) -> bool {
        self.dirty || self.tailed
    }
}

/// One tile's numbers.
#[derive(Clone, Debug, Default)]
pub(super) struct Held {
    /// Coverage built up by the dabs, 0..1.
    pub alpha: Slot,
    /// The dabs' colours, premultiplied by their coverage (when colours vary).
    pub colours: Slot,
    /// The coverage each dab built up only as far as its own opacity (when opacity varies: over the
    /// plain coverage, the opacity that holds the pixel); for a brush that mixes colours, the strongest
    /// dab's opacity over each pixel.
    pub cap: Slot,
    /// The strongest texture density over each pixel (a texture over the whole stroke).
    pub density: Slot,
    /// The second brush's mask.
    pub dual: Slot,
    /// The second brush's colours, premultiplied by its mask (when its tip has tones of its own).
    pub dual_colours: Slot,
    /// The colour-mixing brushes' working copy of the layer (premultiplied).
    pub work: Slot,
    /// The papers of the brush and of its second brush under the pixels, once worked out.
    pub paper: Slot,
    pub dual_paper: Slot,
    pub mark: Mark,
}

impl Held {
    /// Whether nothing was painted here.
    pub fn is_bare(&self) -> bool {
        self.alpha.is_none() && self.dual.is_none() && self.work.is_none()
    }

    pub fn is_papered(&self) -> bool {
        self.paper.is_some() || self.dual_paper.is_some()
    }

    /// Lets go of what was painted, not of the papers.
    pub fn clear(&mut self) {
        let (paper, dual_paper) = (self.paper.take(), self.dual_paper.take());
        *self = Held { paper, dual_paper, ..Held::default() };
    }

    /// Takes in what `from` holds, in this tile's own memory where it has any.
    pub fn copy(&mut self, from: &Held) {
        let own = [
            (&mut self.alpha, &from.alpha),
            (&mut self.colours, &from.colours),
            (&mut self.cap, &from.cap),
            (&mut self.density, &from.density),
            (&mut self.dual, &from.dual),
            (&mut self.dual_colours, &from.dual_colours),
            (&mut self.work, &from.work),
        ];
        for (to, from) in own {
            let had = to.as_mut().and_then(Arc::get_mut);
            match (had, from) {
                (Some(to), Some(from)) if to.len() == from.len() => to.copy_from_slice(from),
                (_, None) => *to = None,
                (_, Some(from)) => *to = Some(Arc::new(from.to_vec())),
            }
        }
        self.paper.clone_from(&from.paper);
        self.dual_paper.clone_from(&from.dual_paper);
        self.mark = from.mark;
    }
}

/// A slot's numbers to change, `channels` a pixel, made clear the first time and copied when shared.
pub(super) fn opened(slot: &mut Slot, channels: usize) -> &mut [f32] {
    Arc::make_mut(slot.get_or_insert_with(|| Arc::new(vec![0.0; TILE_PX * channels]))).as_mut_slice()
}

/// A stroke's numbers over the canvas.
#[derive(Clone, Debug)]
pub(super) struct Planes {
    pub grid: Grid,
    pub cols: u32,
    pub rows: u32,
    pub tiles: Vec<Held>,
}

impl Planes {
    /// For a canvas of `before`'s size.
    pub fn new(before: &Raster, grid: Grid) -> Planes {
        let across = |px: u32| px.div_ceil(TILE * grid.step.max(1) as u32);
        let (cols, rows) = (across(before.width()), across(before.height()));
        Planes { grid, cols, rows, tiles: vec![Held::default(); (cols * rows) as usize] }
    }

    pub fn index(&self, tx: u32, ty: u32) -> Option<usize> {
        (tx < self.cols && ty < self.rows).then_some((ty * self.cols + tx) as usize)
    }

    /// The tile at column `tx`, row `ty` (none off the canvas).
    pub fn held(&self, tx: i32, ty: i32) -> Option<&Held> {
        let (tx, ty) = (u32::try_from(tx).ok()?, u32::try_from(ty).ok()?);
        self.index(tx, ty).and_then(|i| self.tiles.get(i))
    }

    /// Column and row of tile `i`.
    pub fn place(&self, i: usize) -> (u32, u32) {
        let cols = self.cols.max(1);
        (i as u32 % cols, i as u32 / cols)
    }

    /// Tile `i`'s place.
    pub fn at(&self, i: usize) -> Place {
        let (tx, ty) = self.place(i);
        Place { grid: self.grid, tx, ty }
    }

    /// The tiles `list` and those within `by` pixels of them, in rising order, each once.
    pub fn round(&self, list: &[usize], by: i32) -> Vec<usize> {
        let k = (by.max(0) as u32).div_ceil(TILE);
        let mut near = vec![false; self.tiles.len()];
        for &i in list {
            let (tx, ty) = self.place(i);
            for y in ty.saturating_sub(k)..(ty + k + 1).min(self.rows) {
                for x in tx.saturating_sub(k)..(tx + k + 1).min(self.cols) {
                    if let Some(n) = near.get_mut((y * self.cols + x) as usize) {
                        *n = true;
                    }
                }
            }
        }
        near.iter().enumerate().filter(|(_, n)| **n).map(|(i, _)| i).collect()
    }

    /// The tiles the grid's pixels `r` lie in: from, to (not counted in).
    pub fn span(&self, r: IRect) -> (std::ops::Range<u32>, std::ops::Range<u32>) {
        let part = |a: i32, b: i32, most: u32| {
            let (a, b) = (a.max(0) as u32 / TILE, (b.max(0) as u32).div_ceil(TILE).min(most));
            a.min(b)..b
        };
        (part(r.x0, r.x1, self.cols), part(r.y0, r.y1, self.rows))
    }
}

impl Planes {
    /// What these hold (every pixel of the canvas) at the pixels of a grid `step` apart, `start` making the
    /// brush's working copy of a tile where some of it was painted. The working copy's are each their square's
    /// average, as `start` makes them: what lies there may be a screentone.
    pub fn thinned(&self, before: &Raster, step: i32, start: impl Fn(Place) -> Slot) -> Planes {
        let grid = Grid::thin(step);
        let mut out = Planes::new(before, grid);
        let (step, first) = (step.max(1) as usize, grid.first.max(0) as usize);
        // a tile's pixels that are on the grid, across and down, and how many
        let per = SIDE / step;
        for (i, from) in self.tiles.iter().enumerate().filter(|(_, h)| !h.is_bare()) {
            let (tx, ty) = self.place(i);
            let (gx, gy) = (tx * per as u32, ty * per as u32);
            let (lx, ly) = (gx / TILE, gy / TILE);
            let Some(to) = out.index(lx, ly).and_then(|i| out.tiles.get_mut(i)) else { continue };
            if from.work.is_some() && to.work.is_none() {
                to.work = start(Place { grid, tx: lx, ty: ly });
            }
            let (ox, oy) = ((gx % TILE) as usize, (gy % TILE) as usize);
            let slots = [
                (&mut to.alpha, &from.alpha, 1),
                (&mut to.cap, &from.cap, 1),
                (&mut to.density, &from.density, 1),
                (&mut to.dual, &from.dual, 1),
                (&mut to.dual_colours, &from.dual_colours, 3),
            ];
            for (to, from, channels) in slots {
                if from.is_none() {
                    continue;
                }
                let to = opened(to, channels);
                for (channel, k) in (0..channels).flat_map(|c| (0..per).map(move |k| (c, k))) {
                    let row = part(from, channel, 0, k * step + first, SIDE).unwrap_or(&[]);
                    let own = part_mut(to, channel, ox, oy + k, per);
                    own.iter_mut().zip(row.iter().skip(first).step_by(step)).for_each(|(o, v)| *o = *v);
                }
            }
            let Some(work) = to.work.as_mut().filter(|_| from.work.is_some()).map(Arc::make_mut) else { continue };
            // (the pixels past the canvas's edges are no part of a square)
            let on = |edge: u32, t: u32, k: usize| {
                (edge.saturating_sub(t * TILE) as usize).min((k + 1) * step).saturating_sub(k * step)
            };
            for (channel, k) in (0..4).flat_map(|c| (0..per).map(move |k| (c, k))) {
                let high = on(before.height(), ty, k);
                for (i, o) in part_mut(work, channel, ox, oy + k, per).iter_mut().enumerate() {
                    let wide = on(before.width(), tx, i);
                    if high * wide == 0 {
                        continue;
                    }
                    let rows = (0..high).filter_map(|y| part(&from.work, channel, i * step, k * step + y, wide));
                    *o = rows.flatten().sum::<f32>() / (high * wide) as f32;
                }
            }
        }
        out
    }
}

/// A tile of a stroke's numbers.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    pub grid: Grid,
    pub tx: u32,
    pub ty: u32,
}

impl Place {
    /// The grid's pixels in the tile.
    pub fn rect(self) -> IRect {
        let (x, y) = ((self.tx * TILE) as i32, (self.ty * TILE) as i32);
        IRect::new(x, y, x + SIDE as i32, y + SIDE as i32)
    }
}

/// Which stamps reach which tiles, each tile's in their order.
pub(super) struct Bins {
    /// The tiles that any may reach: the first column and row and how many of each; and the canvas's columns.
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    cols: u32,
    /// Where each of those tiles' begin in `stamps` (one more: where the last's end).
    starts: Vec<u32>,
    stamps: Vec<u32>,
}

impl Bins {
    /// The stamps reaching the grid's pixels `areas` (one each).
    pub fn of(areas: &[IRect], planes: &Planes) -> Bins {
        let all = areas.iter().fold(IRect::EMPTY, |all, a| all.union(*a));
        let (x, y) = planes.span(all);
        let (w, h) = (x.len() as u32, y.len() as u32);
        let each = |f: &mut dyn FnMut(usize, usize)| {
            for (k, area) in areas.iter().enumerate() {
                let (across, down) = planes.span(*area);
                for ty in down {
                    for tx in across.clone() {
                        f(k, (ty.saturating_sub(y.start) * w + tx.saturating_sub(x.start)) as usize);
                    }
                }
            }
        };
        let mut starts = vec![0u32; (w * h) as usize + 1];
        each(&mut |_, i| {
            if let Some(n) = starts.get_mut(i) {
                *n += 1;
            }
        });
        let mut sum = 0;
        for n in &mut starts {
            sum += std::mem::replace(n, sum);
        }
        let mut next = starts.clone();
        let mut stamps = vec![0u32; sum as usize];
        each(&mut |k, i| {
            if let Some(n) = next.get_mut(i) {
                if let Some(s) = stamps.get_mut(*n as usize) {
                    *s = k as u32;
                }
                *n += 1;
            }
        });
        Bins { x: x.start, y: y.start, w, h, cols: planes.cols.max(1), starts, stamps }
    }

    /// Tile `i`'s of the canvas.
    pub fn at(&self, i: usize) -> &[u32] {
        let (Some(tx), Some(ty)) =
            ((i as u32 % self.cols).checked_sub(self.x), (i as u32 / self.cols).checked_sub(self.y))
        else {
            return &[];
        };
        if tx >= self.w || ty >= self.h {
            return &[];
        }
        let i = (ty * self.w + tx) as usize;
        match (self.starts.get(i), self.starts.get(i + 1)) {
            (Some(&a), Some(&b)) => self.stamps.get(a as usize..b as usize).unwrap_or(&[]),
            _ => &[],
        }
    }
}

/// Row `j` of a tile's channel `channel`, all 0 where there is none.
#[inline]
pub(super) fn row(slot: &Slot, channel: usize, j: usize) -> &Row {
    static NONE: Row = [0.0; SIDE];
    part(slot, channel, 0, j, SIDE).and_then(|r| r.first_chunk()).unwrap_or(&NONE)
}

/// `n` numbers of a tile's channel `channel`, from pixel `i` of row `j` on.
#[inline]
pub(super) fn part(slot: &Slot, channel: usize, i: usize, j: usize, n: usize) -> Option<&[f32]> {
    let at = channel * TILE_PX + j * SIDE + i;
    slot.as_ref().and_then(|t| t.get(at..at + n))
}

/// The same to change, of numbers already opened.
#[inline]
pub(super) fn part_mut(open: &mut [f32], channel: usize, i: usize, j: usize, n: usize) -> &mut [f32] {
    let at = channel * TILE_PX + j * SIDE + i;
    open.get_mut(at..at + n).unwrap_or(&mut [])
}
