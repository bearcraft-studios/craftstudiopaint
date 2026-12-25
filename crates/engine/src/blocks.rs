//! A change worked over a whole picture (a filter, a correction), cut into blocks worked out side by
//! side. It can be watched while it goes on and stopped half way, and a part of the picture can be
//! asked for alone, or a smaller copy of all of it worked on first: what a screen shows of a big
//! canvas is there long before the whole is.
//!
//! A block reads what lies round it as far as the change reaches, so no more than a few blocks are held
//! loose at once, however big the picture is. Tiles that come out as they were stay the very same.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::geom::IRect;
use crate::raster::{Raster, TILE};
use crate::selection::Selection;

/// A piece of work watched from another thread.
#[derive(Debug, Default)]
pub struct Watch {
    stopped: AtomicBool,
    done: AtomicUsize,
    of: AtomicUsize,
}

impl Watch {
    /// Nobody waits for it any more: it ends at the next block.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    /// How much of it is done, 0..1.
    pub fn done(&self) -> f32 {
        let of = self.of.load(Ordering::Relaxed);
        if of == 0 { 0.0 } else { (self.done.load(Ordering::Relaxed) as f32 / of as f32).min(1.0) }
    }

    /// `n` more pieces to do.
    pub(crate) fn more(&self, n: usize) {
        self.of.fetch_add(n, Ordering::Relaxed);
    }

    /// A piece is done.
    pub(crate) fn step(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
    }
}

/// `f` run on threads of its own, two fewer than the machine has: long work leaves the shared ones, which
/// draw what is on the screen meanwhile, free.
pub fn aside<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    static THREADS: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    let threads = THREADS.get_or_init(|| {
        let all = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        let name = |i| format!("aside {i}");
        rayon::ThreadPoolBuilder::new().num_threads(all.saturating_sub(2).max(1)).thread_name(name).build().ok()
    });
    match threads {
        Some(t) => t.install(f),
        None => f(),
    }
}

/// A part of a picture, premultiplied bytes row by row; what lies past the picture's edges isn't in it.
pub(crate) struct Part {
    /// Its place in the picture.
    pub at: IRect,
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Part {
    pub fn read(src: &Raster, rect: IRect) -> Part {
        let at = rect.intersect(src.bounds());
        Part { at, w: at.width() as usize, h: at.height() as usize, px: src.read_rect(at) }
    }

    /// The bytes of `block` (inside the part) out of a picture `px` as big as the part.
    pub fn cut(&self, px: &[u8], block: IRect) -> Vec<u8> {
        let (left, top) = ((block.x0 - self.at.x0).max(0) as usize, (block.y0 - self.at.y0).max(0) as usize);
        let wide = block.width() as usize * 4;
        let mut out = Vec::with_capacity(wide * block.height() as usize);
        for y in top..top + block.height() as usize {
            let from = (y * self.w + left) * 4;
            out.extend_from_slice(px.get(from..from + wide).unwrap_or(&[]));
        }
        out
    }
}

/// How a change goes over a picture.
pub(crate) struct Plan<'a> {
    /// The pixels it may change.
    pub area: IRect,
    /// It goes only as far as each pixel is selected.
    pub selection: Option<&'a Selection>,
    /// The blocks' side, a whole number of tiles.
    pub side: u32,
    /// Where all it reads is clear it leaves things clear.
    pub clear_stays: bool,
}

/// The side of a block whose pixels are read from up to `reach` pixels off: big enough that most of what
/// is read is the block itself.
pub(crate) fn side_for(reach: usize) -> u32 {
    if reach > 40 { 512 } else { 256 }
}

/// `block` with `reach` pixels more on every side.
pub(crate) fn around(block: IRect, reach: usize) -> IRect {
    let r = i32::try_from(reach).unwrap_or(i32::MAX);
    IRect::new(
        block.x0.saturating_sub(r),
        block.y0.saturating_sub(r),
        block.x1.saturating_add(r),
        block.y1.saturating_add(r),
    )
}

/// A tile come out changed: its bytes, none when it is clear.
type Changed = ((u32, u32), Option<Box<[u8]>>);

/// `src` with every block of the plan's area made anew by `make`, which gets the block and the part of the
/// picture `reads` names for it, and gives the block's bytes. None when it was stopped.
pub(crate) fn rework(
    src: &Raster,
    plan: &Plan,
    watch: &Watch,
    reads: impl Fn(IRect) -> IRect + Sync,
    make: impl Fn(IRect, &Part) -> Vec<u8> + Sync,
) -> Option<Raster> {
    let area = plan.area.intersect(src.bounds());
    let blocks = blocks(area, plan.side);
    watch.more(blocks.len());
    let made: Vec<Vec<Changed>> = crate::par::map(&blocks, |block| {
        if watch.stopped() {
            return Vec::new();
        }
        let around = reads(*block);
        let empty = plan.clear_stays && src.tiles_in(around).all(|(tx, ty)| src.tile(tx, ty).is_none());
        let out = if empty {
            Vec::new()
        } else {
            let part = Part::read(src, around);
            changed_tiles(src, *block, &make(*block, &part), plan.selection)
        };
        watch.step();
        out
    });
    if watch.stopped() {
        return None;
    }
    let mut out = src.clone();
    let mut fresh = HashMap::new();
    for (at, px) in made.into_iter().flatten() {
        match px {
            Some(px) => drop(fresh.insert(at, Mutex::new(Some(px)))),
            None => out.set_tile(at.0, at.1, None),
        }
    }
    let tiles = Raster::by_tile(src.width(), src.height(), |tx, ty| fresh.get(&(tx, ty))?.lock().ok()?.take());
    for (tx, ty) in fresh.keys() {
        out.set_tile(*tx, *ty, tiles.tile(*tx, *ty).cloned());
    }
    Some(out)
}

/// `area` in blocks of `side`, each starting at a whole number of them.
fn blocks(area: IRect, side: u32) -> Vec<IRect> {
    let side = side.max(TILE) as i32;
    let mut out = Vec::new();
    if area.is_empty() {
        return out;
    }
    for ty in area.y0.div_euclid(side)..=(area.y1 - 1).div_euclid(side) {
        for tx in area.x0.div_euclid(side)..=(area.x1 - 1).div_euclid(side) {
            let (x, y) = (tx * side, ty * side);
            out.push(IRect::new(x, y, x + side, y + side).intersect(area));
        }
    }
    out
}

/// The tiles of `src` under `block` that its new bytes `made` change, mixed in as far as `selection`
/// selects each pixel.
fn changed_tiles(src: &Raster, block: IRect, made: &[u8], selection: Option<&Selection>) -> Vec<Changed> {
    let side = TILE as i32;
    let block_wide = block.width() as usize * 4;
    let mut out = Vec::new();
    for (tx, ty) in src.tiles_in(block) {
        let (left, top) = ((tx * TILE) as i32, (ty * TILE) as i32);
        let whole = IRect::new(left, top, left + side, top + side).intersect(src.bounds());
        let here = whole.intersect(block);
        let was = src.read_rect(whole);
        let mut px = vec![0u8; (TILE * TILE * 4) as usize];
        for (to, from) in px.chunks_mut((TILE * 4) as usize).zip(was.chunks((whole.width() * 4) as usize)) {
            for (a, b) in to.iter_mut().zip(from) {
                *a = *b;
            }
        }
        let mut changed = false;
        for y in here.y0..here.y1 {
            let to = (((y - top) * side + here.x0 - left) * 4) as usize;
            let from = (y - block.y0) as usize * block_wide + (here.x0 - block.x0) as usize * 4;
            let len = here.width() as usize * 4;
            let (Some(to), Some(from)) = (px.get_mut(to..to + len), made.get(from..from + len)) else { continue };
            if to == from {
                continue;
            }
            for ((x, p), new) in (here.x0..).zip(to.as_chunks_mut::<4>().0).zip(from.as_chunks::<4>().0) {
                if p == new {
                    continue;
                }
                let q = match selection.map_or(255, |s| s.at(x, y)) {
                    0 => continue,
                    255 => capped(*new),
                    m => mix(*p, *new, m),
                };
                changed |= *p != q;
                *p = q;
            }
        }
        if changed {
            let clear = px.iter().all(|b| *b == 0);
            out.push(((tx, ty), (!clear).then(|| px.into_boxed_slice())));
        }
    }
    out
}

/// A premultiplied pixel with no colour past its opacity.
fn capped(p: [u8; 4]) -> [u8; 4] {
    [p[0].min(p[3]), p[1].min(p[3]), p[2].min(p[3]), p[3]]
}

/// `old` gone over to `new` by `m` of 255.
fn mix(old: [u8; 4], new: [u8; 4], m: u8) -> [u8; 4] {
    let k = f32::from(m) / 255.0;
    let mut p = [0u8; 4];
    for ((v, o), n) in p.iter_mut().zip(old).zip(new) {
        let (o, n) = (f32::from(o), f32::from(n));
        *v = (o + (n - o) * k).round().clamp(0.0, 255.0) as u8;
    }
    capped(p)
}

/// `src` a `k`th as wide and high, each pixel the mean of `k` × `k` of its (fewer at the far edges).
pub fn shrunk(src: &Raster, k: u32) -> Raster {
    let k = k.max(1);
    if k == 1 {
        return src.clone();
    }
    let (w, h) = (src.width().div_ceil(k), src.height().div_ceil(k));
    Raster::by_tile(w, h, |tx, ty| {
        let side = (TILE * k) as i32;
        let (left, top) = (tx as i32 * side, ty as i32 * side);
        let from = IRect::new(left, top, left + side, top + side).intersect(src.bounds());
        if src.tiles_in(from).all(|(tx, ty)| src.tile(tx, ty).is_none()) {
            return None;
        }
        let px = src.read_rect(from);
        let wide = from.width() as usize * 4;
        let mut out = vec![0u8; (TILE * TILE * 4) as usize];
        let mut any = 0;
        // (`k` rows at a time into one row of sums)
        for (rows, to) in px.chunks(wide * k as usize).zip(out.chunks_mut((TILE * 4) as usize)) {
            let mut sums = [[0u32; 5]; TILE as usize];
            for row in rows.chunks(wide) {
                for (group, s) in row.chunks(k as usize * 4).zip(sums.iter_mut()) {
                    for p in group.as_chunks::<4>().0 {
                        for (a, b) in s.iter_mut().zip(p) {
                            *a += u32::from(*b);
                        }
                        s[4] += 1;
                    }
                }
            }
            for (p, s) in to.as_chunks_mut::<4>().0.iter_mut().zip(&sums) {
                let n = s[4].max(1);
                for (v, sum) in p.iter_mut().zip(s) {
                    *v = ((sum + n / 2) / n) as u8;
                    any |= *v;
                }
            }
        }
        (any != 0).then(|| out.into_boxed_slice())
    })
}

/// `selection` for a picture [`shrunk`] by `k`: each pixel the mean of its `k` × `k`.
pub fn shrunk_selection(selection: &Selection, k: u32) -> Selection {
    let (w, h) = selection.size();
    let k = k.max(1);
    let (sw, sh) = (w.div_ceil(k), h.div_ceil(k));
    let mut cover = Vec::with_capacity(sw as usize * sh as usize);
    for rows in selection.cover().chunks((w * k).max(1) as usize) {
        let mut sums = vec![(0u32, 0u32); sw as usize];
        for row in rows.chunks(w.max(1) as usize) {
            for (group, (s, n)) in row.chunks(k as usize).zip(sums.iter_mut()) {
                *s += group.iter().map(|v| u32::from(*v)).sum::<u32>();
                *n += group.len() as u32;
            }
        }
        cover.extend(sums.iter().map(|(s, n)| ((s + n / 2) / (*n).max(1)) as u8));
    }
    Selection::from_cover(sw, sh, cover).unwrap_or_else(|| Selection::none(sw, sh))
}

/// `src` with `area` shown from `small`, a picture of it [`shrunk`] by `k` and then changed: each of its
/// pixels `k` × `k` of these.
pub fn enlarged_over(src: &Raster, small: &Raster, k: u32, area: IRect) -> Raster {
    let k = k.max(1);
    let area = area.intersect(src.bounds());
    let plan = Plan { area, selection: None, side: 256, clear_stays: false };
    let make = |block: IRect, _: &Part| {
        let kk = k as i32;
        let (x1, y1) = ((block.x1 - 1) / kk + 1, (block.y1 - 1) / kk + 1);
        let part = Part::read(small, IRect::new(block.x0 / kk, block.y0 / kk, x1, y1));
        let mut out = Vec::with_capacity(block.width() as usize * block.height() as usize * 4);
        for y in block.y0..block.y1 {
            let row = (y / kk - part.at.y0) as usize * part.w * 4;
            let row = part.px.get(row..row + part.w * 4).unwrap_or(&[]).as_chunks::<4>().0;
            for x in block.x0..block.x1 {
                out.extend(row.get((x / kk - part.at.x0) as usize).copied().unwrap_or([0; 4]));
            }
        }
        out
    };
    // (it reads nothing of `src` but the tiles it writes)
    rework(src, &plan, &Watch::default(), |_| IRect::EMPTY, make).unwrap_or_else(|| src.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32) -> Raster {
        let mut r = Raster::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let v = (x * 7 + y * 13) % 256;
                r.set_pixel(x, y, [(v / 2) as u8, (v / 3) as u8, (v / 4) as u8, (v / 2) as u8]);
            }
        }
        r
    }

    #[test]
    fn every_pixel_is_made_once_and_what_stays_is_the_same_tile() {
        let src = picture(700, 300);
        let watch = Watch::default();
        let area = IRect::new(10, 20, 600, 290);
        let plan = Plan { area, selection: None, side: 256, clear_stays: false };
        // each pixel read back from the part handed over, the reds taken out
        let out = rework(
            &src,
            &plan,
            &watch,
            |b| around(b, 5),
            |block, part| {
                let mut px = part.cut(&part.px, block);
                for p in px.as_chunks_mut::<4>().0 {
                    p[0] = 0;
                }
                px
            },
        )
        .unwrap();
        assert!((watch.done() - 1.0).abs() < 1e-6);
        for y in 0..300 {
            for x in 0..700 {
                let mut p = src.pixel(x, y);
                if (10..600).contains(&x) && (20..290).contains(&y) {
                    p[0] = 0;
                }
                assert_eq!(out.pixel(x, y), p, "{x} {y}");
            }
        }
        // the last column of tiles isn't in the area
        assert!(std::sync::Arc::ptr_eq(out.tile(10, 1).unwrap(), src.tile(10, 1).unwrap()));
        // made anew just as it was: every tile the very same
        let same = rework(&src, &plan, &Watch::default(), |b| b, |b, part| part.cut(&part.px, b)).unwrap();
        for (tx, ty) in src.tiles_in(src.bounds()) {
            assert!(std::sync::Arc::ptr_eq(same.tile(tx, ty).unwrap(), src.tile(tx, ty).unwrap()));
        }
    }

    #[test]
    fn work_that_is_stopped_ends_at_the_next_block() {
        let src = picture(1300, 1300);
        let watch = Watch::default();
        let made = AtomicUsize::new(0);
        let plan = Plan { area: src.bounds(), selection: None, side: 64, clear_stays: false };
        let out = rework(
            &src,
            &plan,
            &watch,
            |b| b,
            |b, part| {
                made.fetch_add(1, Ordering::Relaxed);
                watch.stop();
                part.cut(&part.px, b)
            },
        );
        assert!(out.is_none());
        // (one block a thread at most was under way)
        assert!(made.load(Ordering::Relaxed) <= rayon::current_num_threads().max(1), "of 441");
    }

    #[test]
    fn a_picture_is_shrunk_to_means_and_shown_large_again() {
        let mut src = Raster::new(131, 70);
        for y in 0..70 {
            for x in 0..131 {
                src.set_pixel(x, y, if x % 2 == 0 { [200, 100, 0, 200] } else { [0, 100, 50, 100] });
            }
        }
        let small = shrunk(&src, 2);
        assert_eq!((small.width(), small.height()), (66, 35));
        assert_eq!(small.pixel(3, 3), [100, 100, 25, 150]);
        // the last column has one pixel across alone
        assert_eq!(small.pixel(65, 34), [200, 100, 0, 200]);
        let big = enlarged_over(&src, &small, 2, IRect::new(0, 0, 100, 70));
        assert_eq!((big.pixel(6, 7), big.pixel(7, 7)), ([100, 100, 25, 150], [100, 100, 25, 150]));
        assert_eq!((big.pixel(100, 7), big.pixel(101, 7)), (src.pixel(100, 7), src.pixel(101, 7)));
        let half = Selection::from_cover(4, 3, vec![0, 255, 255, 255, 0, 255, 255, 255, 255, 0, 0, 0]).unwrap();
        assert_eq!(shrunk_selection(&half, 2).cover(), &[128, 255, 128, 0]);
        assert_eq!(shrunk_selection(&half, 2).size(), (2, 2));
    }

    #[test]
    fn work_aside_runs_and_gives_its_result() {
        assert_eq!(aside(|| crate::par::map(&[1, 2, 3], |v| v * 2)), vec![2, 4, 6]);
    }
}
