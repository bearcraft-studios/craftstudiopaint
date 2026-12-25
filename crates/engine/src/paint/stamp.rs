//! A dab laid onto a tile of the stroke's numbers, a row of pixels at a time.
//!
//! Dabs wait until the stroke is shown; then each tile takes all of its own, in their order, so that a
//! tile's numbers are gone over while they are at hand and the threads share the tiles out once. A dab
//! leaves a tile alone where it covers nothing, and where what it would lay is there already.

use std::sync::Arc;

use super::mix::Paint;
use super::paper::PaperMap;
use super::planes::{Grid, Held, Place, SIDE, Slot, TILE_PX, opened, part_mut};
use super::{Look, build_held};
use crate::area::Side;
use crate::blend::DabShare;
use crate::geom::IRect;
use crate::rows::{self, ROW, Row};
use crate::tip::{Across, Covers, Laid};

/// A dab ready to be laid.
#[derive(Clone, Debug)]
pub(super) struct Stamp {
    pub laid: Laid<'static>,
    /// The canvas's pixels it may reach.
    pub area: IRect,
    pub flow: f32,
    /// The flow before it was brought down for the gap (see [`DabShare`]).
    pub flow_before_gap: f32,
    pub opacity: f32,
    /// Its texture's density.
    pub density: f32,
    /// Into the second brush's mask (else the main buffers).
    pub dual: bool,
    pub darken: bool,
    pub colour: [f32; 3],
    /// The sub colour, for a picture of its own two tones.
    pub toned: Option<[f32; 3]>,
    /// The pixels it may paint (none: all it reaches).
    pub side: Option<Arc<Side>>,
    /// What a brush that mixes colours lays.
    pub paint: Paint,
}

/// What a dab covers of a tile, row by row.
pub(super) struct Reach<'a> {
    stamp: &'a Stamp,
    grid: Grid,
    /// The grid's pixels it may reach in the tile.
    pub on: IRect,
    /// All of them whole.
    all: bool,
    across: Across,
    /// The paper on the dab itself: the tile's tones, the first of them in a row, and how it works.
    paper: Option<(Arc<Vec<f32>>, PaperMap)>,
    strength: Row,
}

impl<'a> Reach<'a> {
    /// What `stamp` covers of tile `at` (none: nothing), `held` keeping its papers.
    pub fn of(look: &Look, stamp: &'a Stamp, at: Place, held: &mut Held) -> Option<Reach<'a>> {
        let grid = at.grid;
        let on = grid.within(stamp.area).intersect(at.rect());
        if on.is_empty() {
            return None;
        }
        let (x0, y0) = (grid.at(on.x0), grid.at(on.y0));
        let covers = stamp.laid.covers(x0, y0, grid.at(on.x1 - 1) + 1, grid.at(on.y1 - 1) + 1);
        if covers == Covers::Nothing {
            return None;
        }
        let across = stamp.laid.across(x0, grid.step, on.width() as usize);
        // the second brush's texture always works on each of its dabs
        let paper = look.paper_of(stamp.dual).filter(|_| stamp.dual || look.s.texture.per_dab);
        let paper = paper.and_then(|p| look.tones(stamp.dual, at, held).map(|t| (t, p)));
        let all = covers == Covers::All && stamp.side.is_none();
        Some(Reach { stamp, grid, on, all, across, paper, strength: [stamp.density; ROW] })
    }

    /// How many pixels of a row, and the first one's place in the tile's rows.
    pub fn columns(&self) -> (usize, usize) {
        (self.on.width() as usize, self.on.x0.rem_euclid(SIDE as i32) as usize)
    }

    /// The dab's coverage times its density at each pixel of the grid's row `gy` into `v` (0 where it
    /// doesn't reach), and into `hit` where it reaches; whether it reaches any.
    pub fn row(&self, gy: i32, v: &mut Row, hit: Option<&mut Row>) -> bool {
        let (n, i) = self.columns();
        let y = self.grid.at(gy);
        if self.all {
            v.fill(1.0);
        } else {
            self.stamp.laid.row(&self.across, y, v);
        }
        if let Some(side) = &self.stamp.side {
            for (k, v) in v.iter_mut().enumerate().take(n) {
                if !side.has(self.grid.at(self.on.x0 + k as i32), y) {
                    *v = 0.0;
                }
            }
        }
        let row = v.get_mut(..n).unwrap_or(&mut []);
        if row.iter().fold(0, |any, v| any | (v.to_bits() << 1)) == 0 {
            return false;
        }
        if let Some(hit) = hit {
            hit.iter_mut().zip(&*row).for_each(|(h, v)| *h = if *v > 0.0 { 1.0 } else { 0.0 });
        }
        let flow = self.stamp.flow;
        row.iter_mut().for_each(|v| *v *= flow);
        // a texture on each dab works on the dab's own density, its coverage times its flow
        if let Some((tones, map)) = &self.paper {
            let from = gy.rem_euclid(SIDE as i32) as usize * SIDE + i;
            let tones = tones.get(from..from + n).unwrap_or(&[]);
            let share = DabShare { laid: flow, before_gap: self.stamp.flow_before_gap };
            rows::textured(map.mode, row, tones, (map.mean, map.emphasized), &self.strength, Some(share));
        }
        true
    }
}

/// `was` built up by `v` (the most of the two with `darken`); the bits that changed.
fn build(was: &mut [f32], v: &Row, darken: bool) -> u32 {
    let mut differs = 0;
    was.iter_mut().zip(v).for_each(|(a, v)| {
        let now = if darken { a.max(*v) } else { *a + v * (1.0 - *a) };
        differs |= now.to_bits() ^ a.to_bits();
        *a = now;
    });
    differs
}

/// A colour's part `p` of the row's paint, the part `col` laid by `v` over what covers `was` so far.
fn tint(p: &mut [f32], v: &Row, col: &Row, was: &[f32], darken: bool) -> u32 {
    let mut differs = 0;
    p.iter_mut().zip(v).zip(col).zip(was).for_each(|(((p, v), col), was)| {
        let mixed = *p * (1.0 - v) + col * v;
        let strongest = if *v > *was { col * v } else { *p };
        let now = if darken { strongest } else { mixed };
        differs |= now.to_bits() ^ p.to_bits();
        *p = now;
    });
    differs
}

impl Stamp {
    /// The memory it holds until it is laid, `before` it another (a spray's particles share what they may
    /// paint).
    pub fn bytes(&self, before: Option<&Stamp>) -> usize {
        let side = self.side.as_ref().filter(|s| {
            let last = before.and_then(|b| b.side.as_ref());
            !last.is_some_and(|l| Arc::ptr_eq(l, s))
        });
        let under = if let Paint::Each(r) = &self.paint { r.bytes() } else { 0 };
        size_of::<Stamp>() + side.map_or(0, |s| s.bytes()) + under
    }

    /// The dab's colour at each pixel of row `y`, for a picture of its own two tones: its dark parts in the
    /// dab's colour, its light ones in the sub colour (measured: the fallen leaves' lines in the drawing
    /// colour, their fill light).
    fn tones(&self, reach: &Reach, gy: i32, sub: [f32; 3], v: &Row, out: &mut [Row; 3]) {
        let y = reach.grid.at(gy) as f32 + 0.5 - self.laid.y;
        for (i, v) in v.iter().enumerate().take(reach.on.width() as usize) {
            let t = if *v > 0.0 {
                let x = reach.grid.at(reach.on.x0 + i as i32) as f32 + 0.5 - self.laid.x;
                self.laid.shape.tone_turned(x, y, self.laid.sin, self.laid.cos).unwrap_or(0.0)
            } else {
                0.0
            };
            for ((row, a), b) in out.iter_mut().zip(self.colour).zip(sub) {
                if let Some(o) = row.get_mut(i) {
                    *o = a + (b - a) * t;
                }
            }
        }
    }

    /// Lays the dab's coverage into `cover` and, where they are kept, its colours; the rest of a main dab's
    /// numbers into `more`: its cap and its texture density. Whether anything changed.
    fn lay_into(
        &self,
        reach: &Reach,
        gy0: i32,
        cover: &mut Slot,
        colours: Option<&mut Slot>,
        more: [Option<&mut Slot>; 2],
    ) -> bool {
        let mut v = [0.0; ROW];
        // (a tile's numbers are made, or copied when shared, only when the dab reaches a pixel of it)
        let Some(first) = (reach.on.y0..reach.on.y1).find(|&y| reach.row(y, &mut v, None)) else { return false };
        let (n, i) = reach.columns();
        let cover = opened(cover, 1);
        let mut colours = colours.map(|c| opened(c, 3));
        let [mut cap, mut density] = more.map(|s| s.map(|s| opened(s, 1)));
        let mut rgb = self.colour.map(|c| [c; ROW]);
        let mut differs = 0;
        for gy in first..reach.on.y1 {
            if gy > first && !reach.row(gy, &mut v, None) {
                continue;
            }
            let j = (gy - gy0) as usize;
            let was = part_mut(cover, 0, i, j, n);
            if let Some(colours) = colours.as_deref_mut() {
                if let Some(sub) = self.toned {
                    self.tones(reach, gy, sub, &v, &mut rgb);
                }
                for (k, col) in rgb.iter().enumerate() {
                    differs |= tint(part_mut(colours, k, i, j, n), &v, col, was, self.darken);
                }
            }
            differs |= build(was, &v, self.darken);
            if let Some(cap) = cap.as_deref_mut() {
                let opacity = self.opacity;
                part_mut(cap, 0, i, j, n).iter_mut().zip(&v).for_each(|(held, v)| {
                    let now = build_held(*held, *v, opacity, self.darken);
                    differs |= now.to_bits() ^ held.to_bits();
                    *held = now;
                });
            }
            if let Some(density) = density.as_deref_mut() {
                let own = self.density;
                part_mut(density, 0, i, j, n).iter_mut().zip(&v).for_each(|(d, v)| {
                    let now = if *v > 0.0 { d.max(own) } else { *d };
                    differs |= now.to_bits() ^ d.to_bits();
                    *d = now;
                });
            }
        }
        differs != 0
    }
}

/// Whether every number is 1.
fn all_whole(slot: &Slot) -> bool {
    // (the middle one first: most tiles that aren't whole tell by it)
    slot.as_ref().is_some_and(|t| {
        t.get(TILE_PX / 2 + SIDE / 2).is_some_and(|v| *v >= 1.0) && t.iter().fold(true, |all, v| all & (*v >= 1.0))
    })
}

/// The least of the numbers, 0 where there are none.
fn least(slot: &Slot) -> f32 {
    // (numbers from 0 up are in the order of their bits)
    slot.as_ref().map_or(0.0, |t| f32::from_bits(t.iter().fold(i32::MAX, |m, v| m.min(v.to_bits() as i32)) as u32))
}

impl Look {
    /// Whether a dab laid anywhere on the tile leaves all of its numbers as they are.
    fn settled(&self, stamp: &Stamp, held: &Held) -> bool {
        let m = held.mark;
        if stamp.dual {
            return m.dual_whole && !self.has.dual_colours;
        }
        m.whole
            && !self.has.colours
            && (!self.has.cap || m.cap >= stamp.opacity)
            && (!self.has.density || m.density >= stamp.density)
    }

    /// Whether `stamp` can change anything of the tile (told without laying it).
    pub fn could_change(&self, stamp: &Stamp, at: Place, held: &Held) -> bool {
        if !self.has.work && self.settled(stamp, held) {
            return false;
        }
        let on = at.grid.within(stamp.area).intersect(at.rect());
        let grid = at.grid;
        !on.is_empty()
            && stamp.laid.covers(grid.at(on.x0), grid.at(on.y0), grid.at(on.x1 - 1) + 1, grid.at(on.y1 - 1) + 1)
                != Covers::Nothing
    }

    /// Lays `stamp` onto tile `at`'s numbers; whether any changed. The pixels gone over are added to `gone`.
    pub fn lay(&self, stamp: &Stamp, at: Place, held: &mut Held, gone: &mut u64) -> bool {
        let mixes = self.has.work && !stamp.dual;
        if (stamp.dual && !self.has.dual) || (!mixes && self.settled(stamp, held)) {
            return false;
        }
        let Some(reach) = Reach::of(self, stamp, at, held) else { return false };
        *gone += u64::from(reach.on.width()) * u64::from(reach.on.height());
        if mixes {
            let changed = self.mix(stamp, &reach, at, held);
            if changed && self.s.water_edge.on {
                held.mark.half = least(&held.alpha) >= 0.5;
            }
            return changed;
        }
        let gy0 = at.rect().y0;
        if stamp.dual {
            let colours = self.has.dual_colours.then_some(&mut held.dual_colours);
            let changed = stamp.lay_into(&reach, gy0, &mut held.dual, colours, [None, None]);
            if changed {
                held.mark.dual_whole = all_whole(&held.dual);
            }
            return changed;
        }
        let colours = self.has.colours.then_some(&mut held.colours);
        let more = [self.has.cap.then_some(&mut held.cap), self.has.density.then_some(&mut held.density)];
        let changed = stamp.lay_into(&reach, gy0, &mut held.alpha, colours, more);
        if changed {
            let whole = all_whole(&held.alpha);
            held.mark.whole = whole;
            held.mark.half = whole || self.s.water_edge.on && least(&held.alpha) >= 0.5;
            if whole {
                (held.mark.cap, held.mark.density) = (least(&held.cap), least(&held.density));
            }
        }
        changed
    }
}
