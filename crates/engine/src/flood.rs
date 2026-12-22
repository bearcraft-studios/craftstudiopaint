//! The fill tool's area: from the pixel pressed, the pixels of about its colour (within the
//! tolerance), joined to it or anywhere; gaps in the lines round it up to a width closed; the area
//! grown or shrunk (square, round, or onto the darkest pixels of the lines round it); its edge
//! smoothed. Then laid onto a layer in a colour.

use crate::area::{Cover, Source};
use crate::colour::Rgba;
use crate::geom::IRect;
use crate::raster::{Raster, TILE, TILE_BYTES};
use crate::selection::{Selection, distance_to};

/// How the area is grown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScaleMode {
    Rectangle,
    Round,
    /// Onto the lines' darkest pixels (under their smoothed edges), no further.
    #[default]
    Darkest,
}

impl ScaleMode {
    pub const ALL: [ScaleMode; 3] = [ScaleMode::Rectangle, ScaleMode::Round, ScaleMode::Darkest];

    /// The number the sub tool files keep.
    pub fn code(self) -> i32 {
        match self {
            ScaleMode::Rectangle => 0,
            ScaleMode::Round => 1,
            ScaleMode::Darkest => 2,
        }
    }

    pub fn from_code(c: i32) -> ScaleMode {
        match c {
            0 => ScaleMode::Rectangle,
            1 => ScaleMode::Round,
            _ => ScaleMode::Darkest,
        }
    }
}

/// The close gap's limits and the five steps its cells set (measured), pixels.
pub const MIN_GAP: f32 = 0.1;
pub const MAX_GAP: f32 = 50.0;
pub const GAP_STEPS: [f32; 5] = [1.0, 3.0, 5.0, 10.0, 20.0];

/// How many of the close gap's five cells show lit for `gap` (measured: one more than the steps
/// below it).
pub fn gap_cells(gap: f32) -> usize {
    (1 + GAP_STEPS.iter().filter(|s| **s < gap).count()).min(GAP_STEPS.len())
}

/// The fill's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FillSettings {
    /// Only the pixels joined to the one pressed (else every pixel of about its colour).
    pub connected: bool,
    /// Gaps up to this wide (pixels) in the lines round the area count as closed.
    pub close_gap: Option<f32>,
    /// With the gaps closed, the narrow parts joined to the area (dead ends, sharp corners) filled
    /// too, which closing the gaps would leave.
    pub narrow: bool,
    /// A press on this straight colour (a pixel of it at any opacity) fills nothing.
    pub skip: Option<[u8; 3]>,
    /// How far a colour may be from the one pressed and still count as it, 0..100.
    pub tolerance: f32,
    /// The area grown (shrunk when negative) by this many pixels, and how.
    pub scaling: Option<(f32, ScaleMode)>,
    /// The area's edge smoothed.
    pub smooth: bool,
}

/// How far (0..255) a channel may be from the pressed colour's and still count as it at
/// `tolerance` (0..100): never all the way, so an opaque line always stops a fill.
pub fn tolerance_margin(tolerance: f32) -> u8 {
    ((tolerance.clamp(0.0, 100.0) / 100.0 * 255.0).round() as u8).min(254)
}

/// The area a fill pressed at (`x`, `y`) on `reference` (the picture it looks at) covers;
/// none when the point is off the picture or on the colour not to start on. Only the tiles it reaches
/// are looked at.
pub fn region(reference: &impl Source, x: u32, y: u32, s: &FillSettings) -> Option<Cover> {
    crate::area::region(reference, x, y, s)
}

/// [`region`] worked out over the whole picture, a pixel at a time, row by row: what it is checked
/// against.
#[cfg(test)]
fn region_whole(reference: &Raster, x: u32, y: u32, s: &FillSettings) -> Option<Vec<u8>> {
    let (w, h) = (reference.width(), reference.height());
    if x >= w || y >= h || w == 0 || h == 0 {
        return None;
    }
    let (wu, hu) = (w as usize, h as usize);
    let bytes = reference.read_rect(IRect::from_size(w, h));
    let px = |i: usize| -> [u8; 4] {
        let k = i * 4;
        [0, 1, 2, 3].map(|c| bytes.get(k + c).copied().unwrap_or(0))
    };
    let seed_i = y as usize * wu + x as usize;
    let seed = px(seed_i);
    let limit = i32::from(tolerance_margin(s.tolerance));
    // opacity and the straight colour each within the margin of the pressed pixel's; about as
    // clear as a clear pressed pixel counts whatever its colour
    let straight = |p: [u8; 4]| -> [i32; 4] {
        let a = i32::from(p[3]);
        let c = |v: u8| if a == 0 { 0 } else { ((i32::from(v) * 255 + a / 2) / a).min(255) };
        [c(p[0]), c(p[1]), c(p[2]), a]
    };
    let seed_s = straight(seed);
    if let Some(c) = s.skip
        && seed_s[3] > 0
        && seed_s.iter().zip(c).all(|(a, b)| *a == i32::from(b))
    {
        return None;
    }
    let similar: Vec<bool> = (0..wu * hu)
        .map(|i| {
            let p = straight(px(i));
            (seed_s[3] <= limit && p[3] <= limit) || p.iter().zip(seed_s).all(|(a, b)| (a - b).abs() <= limit)
        })
        .collect();
    let mut area: Vec<bool> = if s.connected {
        // the walls (what isn't the colour) thickened to close the gaps between them
        let reach = s.close_gap.filter(|g| g.is_finite() && *g > 0.0).map(|g| g.clamp(MIN_GAP, MAX_GAP) / 2.0);
        let walls: Vec<bool> = similar.iter().map(|v| !v).collect();
        let thick = reach.map(|r| {
            let d = distance_to(&walls, w, h, true, false);
            (d, r)
        });
        let open: Vec<bool> = match &thick {
            Some((d, r)) => similar.iter().zip(d).map(|(s, dist)| *s && *dist > *r).collect(),
            None => similar.clone(),
        };
        let start_open = open.get(seed_i).copied().unwrap_or(false);
        let core = spread(if start_open { &open } else { &similar }, wu, hu, vec![seed_i]);
        match (&thick, start_open) {
            (Some((_, r)), true) => {
                // back out to the lines again, as far as they were thickened
                let d = distance_to(&core, w, h, true, false);
                let grown: Vec<bool> = similar.iter().zip(d).map(|(s, dist)| *s && dist <= *r + 0.5).collect();
                // only what joins the area
                let mut area = spread(&grown, wu, hu, vec![seed_i]);
                if s.narrow {
                    add_slivers(&mut area, &similar, &open, wu, hu);
                }
                area
            }
            _ => core,
        }
    } else {
        similar.clone()
    };
    if let Some((by, mode)) = s.scaling.filter(|(by, _)| by.is_finite() && *by != 0.0) {
        area = scale(&area, &bytes, w, h, by, mode);
    }
    let mut cover: Vec<u8> = area.iter().map(|a| if *a { 255 } else { 0 }).collect();
    if s.smooth {
        // a soft rim just outside the area: half at most, by how much of it is round each pixel
        for yy in 0..hu {
            for xx in 0..wu {
                let i = yy * wu + xx;
                if area.get(i).copied().unwrap_or(true) {
                    continue;
                }
                let mut n = 0u32;
                for (dx, dy) in [(-1i32, -1i32), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    let (nx, ny) = (xx as i32 + dx, yy as i32 + dy);
                    if nx >= 0
                        && ny >= 0
                        && (nx as usize) < wu
                        && (ny as usize) < hu
                        && area.get(ny as usize * wu + nx as usize).copied().unwrap_or(false)
                    {
                        n += 1;
                    }
                }
                if n > 0
                    && let Some(c) = cover.get_mut(i)
                {
                    *c = ((n * 255 + 8) / 16).min(128) as u8;
                }
            }
        }
    }
    Some(cover)
}

/// What a closed-area tool works out from the drawing (`reference`) and the shape drawn
/// (`within`, row by row): the lines are the pixels more opaque than the tolerance (gaps up to the
/// close gap's width counting as closed); every area of the other pixels lying wholly inside the
/// shape is kept (measured: Enclose and fill fills the closed areas inside its lasso, the
/// Leftover pen those its stroke covers all of, Shrink selection keeps the shape less the clear
/// area reaching its edge). Returns, row by row, whether each pixel is in a kept area (backed out
/// to the lines and scaled as asked) and whether it is in an area that reaches outside.
pub fn closed_areas(reference: &Raster, within: &[bool], s: &FillSettings) -> (Vec<bool>, Vec<bool>) {
    let (w, h) = (reference.width(), reference.height());
    let (wu, hu) = (w as usize, h as usize);
    let n = wu * hu;
    if within.len() != n || n == 0 {
        return (vec![false; n], vec![false; n]);
    }
    let bytes = reference.read_rect(IRect::from_size(w, h));
    let limit = tolerance_margin(s.tolerance);
    let line: Vec<bool> = (0..n).map(|i| bytes.get(i * 4 + 3).is_some_and(|a| *a > limit)).collect();
    let reach = s.close_gap.filter(|g| g.is_finite() && *g > 0.0).map(|g| g.clamp(MIN_GAP, MAX_GAP) / 2.0);
    let open: Vec<bool> = match reach {
        Some(r) => {
            let d = distance_to(&line, w, h, true, false);
            line.iter().zip(&d).map(|(l, dist)| !*l && *dist > r).collect()
        }
        None => line.iter().map(|l| !*l).collect(),
    };
    // each area of open pixels (joined across and down), kept when none of it lies outside the
    // shape
    let mut seen = vec![false; n];
    let mut kept = vec![false; n];
    let mut outside = vec![false; n];
    let mut members = Vec::new();
    let mut stack = Vec::new();
    for seed in 0..n {
        if !open.get(seed).copied().unwrap_or(false) || seen.get(seed).copied().unwrap_or(true) {
            continue;
        }
        members.clear();
        stack.push(seed);
        if let Some(v) = seen.get_mut(seed) {
            *v = true;
        }
        let mut inside = true;
        while let Some(i) = stack.pop() {
            members.push(i);
            inside &= within.get(i).copied().unwrap_or(false);
            let (x, y) = (i % wu, i / wu);
            let mut go = |j: usize| {
                if open.get(j).copied().unwrap_or(false)
                    && let Some(v) = seen.get_mut(j)
                    && !*v
                {
                    *v = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                go(i - 1);
            }
            if x + 1 < wu {
                go(i + 1);
            }
            if y > 0 {
                go(i - wu);
            }
            if y + 1 < hu {
                go(i + wu);
            }
        }
        let target = if inside { &mut kept } else { &mut outside };
        for i in &members {
            if let Some(k) = target.get_mut(*i) {
                *k = true;
            }
        }
    }
    if let Some(r) = reach {
        // back out to the lines, as far as they were thickened
        let back = |core: &[bool]| -> Vec<bool> {
            let d = distance_to(core, w, h, true, false);
            line.iter().zip(d).map(|(l, dist)| !*l && dist <= r + 0.5).collect()
        };
        kept = back(&kept);
        outside = back(&outside);
        // the dead ends and sharp corners joined to a kept area, as the fill's narrow areas
        // (GUESS: not cut at the shape's edge)
        if s.narrow {
            let clear: Vec<bool> = line.iter().map(|l| !*l).collect();
            add_slivers(&mut kept, &clear, &open, wu, hu);
        }
    }
    if let Some((by, mode)) = s.scaling.filter(|(by, _)| by.is_finite() && *by != 0.0) {
        kept = scale(&kept, &bytes, w, h, by, mode);
    }
    (kept, outside)
}

/// Adds to `area` the slivers of the colour (`similar`) closing the gaps left out: the pixels
/// joined to it that no open pixel (`open`: far enough from the walls) can reach, so a dead end
/// or a sharp corner fills while the far side of a closed gap stays out.
fn add_slivers(area: &mut [bool], similar: &[bool], open: &[bool], w: usize, h: usize) {
    let rest: Vec<bool> = similar.iter().zip(area.iter()).map(|(s, a)| *s && !*a).collect();
    let at = |v: &[bool], i: usize| v.get(i).copied().unwrap_or(false);
    let wide = spread(&rest, w, h, (0..w * h).filter(|&i| at(&rest, i) && at(open, i)).collect());
    let narrow: Vec<bool> = rest.iter().zip(&wide).map(|(r, o)| *r && !*o).collect();
    let touches = |i: usize| {
        let (x, y) = (i % w, i / w);
        (x > 0 && at(area, i - 1)) || (x + 1 < w && at(area, i + 1)) || (y > 0 && at(area, i - w)) || at(area, i + w)
    };
    let starts: Vec<usize> = (0..w * h).filter(|&i| at(&narrow, i) && touches(i)).collect();
    for (a, s) in area.iter_mut().zip(spread(&narrow, w, h, starts)) {
        *a |= s;
    }
}

/// The pixels joined (across and down) to any of `seeds` among `open`.
fn spread(open: &[bool], w: usize, h: usize, seeds: Vec<usize>) -> Vec<bool> {
    let mut out = vec![false; w * h];
    let mut stack = Vec::with_capacity(seeds.len());
    for seed in seeds {
        if open.get(seed).copied().unwrap_or(false)
            && let Some(o) = out.get_mut(seed)
            && !*o
        {
            *o = true;
            stack.push(seed);
        }
    }
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        let mut go = |j: usize| {
            if open.get(j).copied().unwrap_or(false)
                && let Some(o) = out.get_mut(j)
                && !*o
            {
                *o = true;
                stack.push(j);
            }
        };
        if x > 0 {
            go(i - 1);
        }
        if x + 1 < w {
            go(i + 1);
        }
        if y > 0 {
            go(i - w);
        }
        if y + 1 < h {
            go(i + w);
        }
    }
    out
}

/// A premultiplied pixel's straight colour's [`crate::fills::LUMA`] brightness, 0..1 (a clear pixel
/// counts as the lightest).
pub(crate) fn brightness(p: [u8; 4]) -> f32 {
    let a = f32::from(p[3]) / 255.0;
    if a <= 0.0 {
        return 1.0;
    }
    (crate::fills::luma(f32::from(p[0]), f32::from(p[1]), f32::from(p[2])) / 255.0 / a).clamp(0.0, 1.0)
}

/// `area` grown (or shrunk) by `by` pixels.
fn scale(area: &[bool], bytes: &[u8], w: u32, h: u32, by: f32, mode: ScaleMode) -> Vec<bool> {
    let (wu, hu) = (w as usize, h as usize);
    if by < 0.0 {
        let outside: Vec<bool> = area.iter().map(|a| !a).collect();
        let d = distance_to(&outside, w, h, mode != ScaleMode::Rectangle, false);
        return area.iter().zip(d).map(|(a, dist)| *a && dist > -by).collect();
    }
    match mode {
        ScaleMode::Rectangle | ScaleMode::Round => {
            let d = distance_to(area, w, h, mode == ScaleMode::Round, false);
            d.into_iter().map(|dist| dist <= by + 1e-3).collect()
        }
        ScaleMode::Darkest => {
            let px = |i: usize| -> [u8; 4] {
                let k = i * 4;
                [0, 1, 2, 3].map(|c| bytes.get(k + c).copied().unwrap_or(0))
            };
            let light: Vec<f32> = (0..wu * hu).map(|i| brightness(px(i))).collect();
            let alpha = |i: usize| bytes.get(i * 4 + 3).copied().unwrap_or(0);
            let lum = |i: usize| light.get(i).copied().unwrap_or(1.0);
            // a pixel beside the area joins it when at least as opaque and at least as dark as the
            // area pixel; one just like it joins unless the pixel past it is lighter or clearer
            let joins = |from: usize, to: usize, past: Option<usize>| -> bool {
                if alpha(to) < alpha(from) || lum(to) > lum(from) + 1e-6 {
                    return false;
                }
                if px(to) != px(from) {
                    return true;
                }
                past.is_none_or(|q| alpha(q) >= alpha(to) && lum(q) <= lum(to) + 1e-6)
            };
            let mut out = area.to_vec();
            let mut front: Vec<usize> = (0..wu * hu).filter(|i| area.get(*i).copied().unwrap_or(false)).collect();
            for _ in 0..by.round().max(1.0) as usize {
                let mut next = Vec::new();
                for &i in &front {
                    let (x, y) = (i % wu, i / wu);
                    let mut look = |j: usize, past: Option<usize>| {
                        if !out.get(j).copied().unwrap_or(true) && joins(i, j, past) {
                            if let Some(o) = out.get_mut(j) {
                                *o = true;
                            }
                            next.push(j);
                        }
                    };
                    if x > 0 {
                        look(i - 1, (x > 1).then(|| i - 2));
                    }
                    if x + 1 < wu {
                        look(i + 1, (x + 2 < wu).then(|| i + 2));
                    }
                    if y > 0 {
                        look(i - wu, (y > 1).then(|| i - 2 * wu));
                    }
                    if y + 1 < hu {
                        look(i + wu, (y + 2 < hu).then(|| i + 2 * wu));
                    }
                }
                if next.is_empty() {
                    break;
                }
                front = next;
            }
            out
        }
    }
}

/// Lays `colour` at `opacity` (0..1) onto `target` where `cover` says, only inside `selection` when
/// there is one; each pixel keeps its opacity when `keep_alpha`. Returns the pixels changed.
pub fn apply_cover(
    target: &mut Raster,
    cover: &Cover,
    colour: Rgba,
    opacity: f32,
    keep_alpha: bool,
    selection: Option<&Selection>,
) -> IRect {
    let c = colour.clamped();
    let opacity = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 0.0 };
    lay(target, cover, selection, |was, v, sel| {
        let a = f32::from(v) / 255.0 * opacity * c.a * sel;
        if a <= 0.0 {
            return was;
        }
        laid_on(was, c, a, keep_alpha)
    })
}

/// Lays `colour` onto all of `target` inside `selection`: what [`apply_cover`] does with a cover of
/// the whole canvas, without one (a large canvas's takes hundreds of megabytes). Returns the pixels
/// changed.
pub fn fill_selection(target: &mut Raster, colour: Rgba, keep_alpha: bool, selection: &Selection) -> IRect {
    let c = colour.clamped();
    let mut changed = IRect::EMPTY;
    let area = selection.bounds().intersect(target.bounds());
    for y in area.y0..area.y1 {
        for x in area.x0..area.x1 {
            if lay_pixel(target, x as u32, y as u32, c, c.a * selection.amount(x, y), keep_alpha) {
                changed = changed.union(IRect::new(x, y, x + 1, y + 1));
            }
        }
    }
    changed
}

/// Pixel `was` with `c` (within its bounds) laid on it at `a`; it keeps its opacity when `keep_alpha`.
fn laid_on(was: [u8; 4], c: Rgba, a: f32, keep_alpha: bool) -> [u8; 4] {
    let was = was.map(|b| f32::from(b) / 255.0);
    let mut out = [
        c.r * a + was[0] * (1.0 - a),
        c.g * a + was[1] * (1.0 - a),
        c.b * a + was[2] * (1.0 - a),
        a + was[3] * (1.0 - a),
    ];
    if keep_alpha {
        let k = if out[3] > 0.0 { was[3] / out[3] } else { 0.0 };
        out = [out[0] * k, out[1] * k, out[2] * k, was[3]];
    }
    out.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Lays `c` (within its bounds) at `a` onto one pixel, which keeps its opacity when `keep_alpha`;
/// whether that changed it.
fn lay_pixel(target: &mut Raster, x: u32, y: u32, c: Rgba, a: f32, keep_alpha: bool) -> bool {
    if a <= 0.0 {
        return false;
    }
    let before = target.pixel(x, y);
    let bytes = laid_on(before, c, a, keep_alpha);
    if bytes == before {
        return false;
    }
    target.set_pixel(x, y, bytes);
    true
}

/// Lays `cover` onto `target` in the clear colour: each pixel loses that much of itself (times
/// `opacity` and the selection's amount), as an eraser would; nothing changes where `keep_alpha`
/// holds the pixels' opacity. The changed area.
pub fn clear_cover(
    target: &mut Raster,
    cover: &Cover,
    opacity: f32,
    keep_alpha: bool,
    selection: Option<&Selection>,
) -> IRect {
    if keep_alpha {
        return IRect::EMPTY;
    }
    let opacity = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 0.0 };
    lay(target, cover, selection, |was, v, sel| {
        let a = f32::from(v) / 255.0 * opacity * sel;
        if a <= 0.0 || was[3] == 0 {
            return was;
        }
        // premultiplied: every channel keeps (1 - a) of itself
        was.map(|b| (f32::from(b) * (1.0 - a)).round() as u8)
    })
}

/// Makes each of `target`'s pixels `cover` reaches what `one` says of it, the cover there and the
/// selection's amount (0..1), a tile at a time. The changed area.
fn lay(
    target: &mut Raster,
    cover: &Cover,
    selection: Option<&Selection>,
    one: impl Fn([u8; 4], u8, f32) -> [u8; 4],
) -> IRect {
    if cover.size() != (target.width(), target.height()) {
        return IRect::EMPTY;
    }
    let mut changed = IRect::EMPTY;
    for ((tx, ty), covered) in cover.tiles() {
        let mut px = target.tile(tx, ty).map_or_else(|| vec![0u8; TILE_BYTES].into_boxed_slice(), |t| t.px.clone());
        let (left, top) = ((tx * TILE) as i32, (ty * TILE) as i32);
        let mut here = IRect::EMPTY;
        // (most pixels are like the one before them)
        let mut last = None;
        for (i, (p, v)) in px.as_chunks_mut::<4>().0.iter_mut().zip(covered).enumerate() {
            if *v == 0 {
                continue;
            }
            let (x, y) = (left + (i as u32 % TILE) as i32, top + (i as u32 / TILE) as i32);
            let key = (*p, *v, selection.map_or(255, |s| s.at(x, y)));
            let new = match last {
                Some((k, new)) if k == key => new,
                _ => one(key.0, key.1, f32::from(key.2) / 255.0),
            };
            last = Some((key, new));
            if new != *p {
                *p = new;
                here = here.union(IRect::new(x, y, x + 1, y + 1));
            }
        }
        if !here.is_empty()
            && let Some(tile) = target.tile_mut(tx, ty)
        {
            tile.px = px;
            changed = changed.union(here);
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// The area by the tile, which must be the one worked out over the whole picture.
    fn region(r: &Raster, x: u32, y: u32, s: &FillSettings) -> Option<Vec<u8>> {
        let by_tile = super::region(r, x, y, s).map(|c| c.to_rows());
        let whole = region_whole(r, x, y, s);
        let differ = |a: &[u8], b: &[u8]| a.iter().zip(b).position(|(a, b)| a != b).map(|i| i as u32);
        let at = by_tile.as_ref().zip(whole.as_ref()).and_then(|(a, b)| differ(a, b));
        let at = at.map(|i| (i % r.width(), i / r.width()));
        assert!(by_tile == whole, "from {x} {y} on {} x {} by {s:?}: not alike at {at:?}", r.width(), r.height());
        by_tile
    }

    fn rows(r: &Raster, c: &[u8]) -> Cover {
        Cover::from_rows(r.width(), r.height(), c).unwrap()
    }

    /// Numbers that look random, the same every time.
    struct Dice(u64);

    impl Dice {
        fn to(&mut self, n: u32) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            ((self.0 >> 20) % u64::from(n.max(1))) as u32
        }
    }

    /// Lines, blocks and specks of a few colours and opacities, some soft-edged.
    fn drawn(d: &mut Dice) -> Raster {
        let (w, h) = (20 + d.to(230), 20 + d.to(230));
        let mut r = Raster::new(w, h);
        let ink = [[0, 0, 0, 255], [0, 0, 0, 255], [40, 40, 40, 255], [90, 0, 0, 128], [255, 255, 255, 255], [0; 4]];
        for _ in 0..3 + d.to(14) {
            let c = ink[d.to(ink.len() as u32) as usize];
            let (mut x, mut y) = (d.to(w) as f32, d.to(h) as f32);
            let a = d.to(628) as f32 / 100.0;
            let (wide, long) = (1 + d.to(5), d.to(260));
            let gap = (d.to(260), d.to(16));
            for step in 0..long {
                (x, y) = (x + a.cos(), y + (a + step as f32 / 90.0).sin());
                if step >= gap.0 && step < gap.0 + gap.1 {
                    continue;
                }
                for (dx, dy) in (0..wide * wide).map(|i| (i % wide, i / wide)) {
                    if x >= 0.0 && y >= 0.0 {
                        r.set_pixel(x as u32 + dx, y as u32 + dy, c);
                        let soft = c.map(|v| v / 2);
                        if r.pixel(x as u32 + wide, y as u32 + dy)[3] == 0 {
                            r.set_pixel(x as u32 + wide, y as u32 + dy, soft);
                        }
                    }
                }
            }
        }
        for _ in 0..d.to(60) {
            r.set_pixel(d.to(w), d.to(h), ink[d.to(ink.len() as u32) as usize]);
        }
        r
    }

    #[test]
    fn an_area_found_by_the_tile_is_the_whole_picture_s_to_the_pixel() {
        let mut d = Dice(0x9e37_79b9_7f4a_7c15);
        let (mut found, mut narrow, mut past_one) = (0, 0, 0);
        for _ in 0..260 {
            let r = drawn(&mut d);
            for _ in 0..4 {
                let by = [0.4, 1.0, 1.5, 2.0, 3.0, 7.0, 12.5, 20.0, 70.0][d.to(9) as usize];
                let s = FillSettings {
                    connected: d.to(8) > 0,
                    close_gap: (d.to(3) > 0).then(|| [0.1, 1.0, 2.0, 3.0, 5.5, 10.0, 20.0, 50.0][d.to(8) as usize]),
                    narrow: d.to(2) == 0,
                    skip: (d.to(8) == 0).then_some([0, 0, 0]),
                    tolerance: [0.0, 1.0, 10.0, 40.0, 100.0][d.to(5) as usize],
                    scaling: (d.to(3) > 0)
                        .then(|| (if d.to(3) == 0 { -by } else { by }, ScaleMode::ALL[d.to(3) as usize])),
                    smooth: d.to(2) == 0,
                };
                let (x, y) = (d.to(r.width()), d.to(r.height()));
                let Some(c) = region(&r, x, y, &s) else { continue };
                found += 1;
                past_one += usize::from(rows(&r, &c).tiles().count() > 1);
                if s.narrow && s.close_gap.is_some() {
                    let without = region(&r, x, y, &FillSettings { narrow: false, ..s });
                    narrow += usize::from(without.as_ref() != Some(&c));
                }
            }
        }
        // the pictures do try what they are for
        assert!(found > 900 && narrow > 20 && past_one > 500, "{found} {narrow} {past_one}");
    }

    /// A picture that counts the tiles asked of it.
    struct Counted(Raster, AtomicUsize);

    impl Source for Counted {
        fn size(&self) -> (u32, u32) {
            self.0.size()
        }

        fn tiles(&self, at: &[(u32, u32)]) -> Vec<Option<std::sync::Arc<crate::raster::Tile>>> {
            self.1.fetch_add(at.len(), Ordering::Relaxed);
            self.0.tiles(at)
        }
    }

    #[test]
    fn a_small_area_on_a_big_canvas_looks_only_round_itself() {
        let r = Counted(boxed(4000, 4000, (2000, 2000, 2100, 2100), 3, 4), AtomicUsize::new(0));
        let s = FillSettings {
            close_gap: Some(20.0),
            narrow: true,
            scaling: Some((3.0, ScaleMode::Darkest)),
            smooth: true,
            ..settings()
        };
        let c = super::region(&r, 2050, 2050, &s).unwrap();
        let looked = r.1.load(Ordering::Relaxed);
        assert!(looked <= 36, "{looked} of the canvas's 3969 tiles looked at");
        assert!((4..=9).contains(&c.tiles().count()), "{} tiles kept", c.tiles().count());
        // and only those are laid
        let mut target = Raster::new(4000, 4000);
        let changed = apply_cover(&mut target, &c, Rgba::WHITE, 1.0, false, None);
        assert!(changed.x0 >= 1999 && changed.x1 <= 2110 && changed.width() > 94, "{changed:?}");
        let (cols, all) = target.grid();
        let made = (0..cols * all).filter(|i| target.tile(i % cols, i / cols).is_some()).count();
        assert_eq!(made, c.tiles().count());
    }

    #[test]
    fn the_clear_colour_takes_away_what_it_covers() {
        let mut r = Raster::new(4, 1);
        for x in 0..4 {
            r.set_pixel(x, 0, [200, 100, 50, 200]);
        }
        let cover = [255, 128, 0, 255];
        let reached = rows(&r, &cover);
        let changed = clear_cover(&mut r, &reached, 1.0, false, None);
        assert_eq!(changed, IRect::new(0, 0, 4, 1));
        assert_eq!(r.pixel(0, 0), [0, 0, 0, 0], "a full cover clears the pixel");
        let half = r.pixel(1, 0);
        assert!((99..=101).contains(&half[0]) && (99..=101).contains(&half[3]), "half a cover halves it: {half:?}");
        assert_eq!(r.pixel(2, 0), [200, 100, 50, 200], "no cover, no change");
        // at 50 % opacity a full cover takes half
        let mut r2 = Raster::new(1, 1);
        r2.set_pixel(0, 0, [255, 255, 255, 255]);
        let reached = rows(&r2, &[255]);
        clear_cover(&mut r2, &reached, 0.5, false, None);
        assert_eq!(r2.pixel(0, 0), [128, 128, 128, 128]);
        // the pixels' opacity locked: nothing changes
        let mut r3 = Raster::new(1, 1);
        r3.set_pixel(0, 0, [10, 20, 30, 255]);
        let reached = rows(&r3, &[255]);
        assert_eq!(clear_cover(&mut r3, &reached, 1.0, true, None), IRect::EMPTY);
        assert_eq!(r3.pixel(0, 0), [10, 20, 30, 255]);
    }

    /// A clear `w` × `h` picture with a black box outline of `line` pixels round (x0, y0)–(x1, y1),
    /// a gap `gap` pixels tall in its right side.
    fn boxed(w: u32, h: u32, (x0, y0, x1, y1): (u32, u32, u32, u32), line: u32, gap: u32) -> Raster {
        let mut r = Raster::new(w, h);
        let mid = (y0 + y1) / 2;
        for y in y0..y1 {
            for x in x0..x1 {
                let edge = x < x0 + line || y < y0 + line || x >= x1 - line || y >= y1 - line;
                let in_gap = x >= x1 - line && y + gap / 2 >= mid && y < mid + gap.div_ceil(2);
                if edge && !in_gap {
                    r.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        r
    }

    fn settings() -> FillSettings {
        FillSettings {
            connected: true,
            close_gap: None,
            narrow: false,
            skip: None,
            tolerance: 10.0,
            scaling: None,
            smooth: false,
        }
    }

    fn filled(c: &[u8]) -> usize {
        c.iter().filter(|v| **v >= 128).count()
    }

    #[test]
    fn a_closed_box_fills_inside_only_and_a_gap_lets_it_out() {
        let r = boxed(60, 60, (10, 10, 50, 50), 4, 0);
        let c = region(&r, 30, 30, &settings()).unwrap();
        assert_eq!(filled(&c), 32 * 32);
        // a gap of 6 leaks to the whole clear canvas
        let leaky = boxed(60, 60, (10, 10, 50, 50), 4, 6);
        let all_clear = 60 * 60 - (40 * 40 - 32 * 32) + 4 * 6;
        assert_eq!(filled(&region(&leaky, 30, 30, &settings()).unwrap()), all_clear);
        // off the picture: nothing
        assert!(region(&r, 60, 0, &settings()).is_none());
    }

    #[test]
    fn closing_gaps_holds_a_gap_up_to_its_width_and_not_wider() {
        let leaky = boxed(80, 80, (10, 10, 60, 60), 4, 6);
        let closed = FillSettings { close_gap: Some(10.0), ..settings() };
        let c = region(&leaky, 35, 35, &closed).unwrap();
        let n = filled(&c);
        // about the inside (42 × 42), not the whole canvas
        assert!(n > 42 * 42 - 200 && n < 42 * 42 + 200, "{n}");
        assert_eq!(c[5 * 80 + 5], 0);
        // too small a setting leaks
        let small = FillSettings { close_gap: Some(2.0), ..settings() };
        assert!(filled(&region(&leaky, 35, 35, &small).unwrap()) > 3000);
        // the cells: one more than the steps below (measured: 2.0 lights two, 50 all five)
        assert_eq!((gap_cells(0.1), gap_cells(2.0), gap_cells(4.0), gap_cells(7.0), gap_cells(50.0)), (1, 2, 3, 4, 5));
    }

    #[test]
    fn narrow_areas_fill_the_slivers_a_closed_gap_leaves_but_not_past_the_gap() {
        // a box with a 6 px gap in its right side and, above it, a 2 px wide dead end 24 px long
        // through that side (walls 2 px thick round it)
        let mut r = boxed(100, 80, (10, 10, 60, 60), 4, 6);
        for y in 18..24 {
            for x in 56..82 {
                let wall = !(20..22).contains(&y) || x >= 80;
                r.set_pixel(x, y, if wall { [0, 0, 0, 255] } else { [0, 0, 0, 0] });
            }
        }
        let closed = FillSettings { close_gap: Some(10.0), ..settings() };
        let without = region(&r, 35, 35, &closed).unwrap();
        assert_eq!(without[20 * 100 + 75], 0, "closing the gaps leaves the dead end's far part");
        let with = region(&r, 35, 35, &FillSettings { narrow: true, ..closed }).unwrap();
        // the whole dead end (2 x 24 px) fills, the outside past the closed gap doesn't
        assert!((56..80).all(|x| with[20 * 100 + x] == 255 && with[21 * 100 + x] == 255));
        assert_eq!(with[5 * 100 + 5], 0);
        assert_eq!(with[35 * 100 + 70], 0);
        let n = filled(&with);
        assert!(n > 42 * 42 - 200 && n < 42 * 42 + 300, "{n}");
        assert!(n > filled(&without));
    }

    #[test]
    fn a_press_on_the_colour_not_to_start_on_fills_nothing() {
        let mut r = boxed(60, 60, (10, 10, 50, 50), 4, 0);
        // a half-opaque black pixel on the line's edge is black too
        r.set_pixel(14, 30, [0, 0, 0, 128]);
        r.set_pixel(30, 30, [0, 0, 200, 255]);
        let skip = FillSettings { skip: Some([0, 0, 0]), ..settings() };
        assert!(region(&r, 12, 30, &skip).is_none());
        assert!(region(&r, 14, 30, &skip).is_none());
        // the clear inside, a blue pixel and, without the colour, the line itself still fill
        assert_eq!(filled(&region(&r, 25, 25, &skip).unwrap()), 32 * 32 - 2);
        assert_eq!(filled(&region(&r, 30, 30, &skip).unwrap()), 1);
        assert!(filled(&region(&r, 12, 30, &settings()).unwrap()) > 500);
    }

    #[test]
    fn tolerance_and_joined_pixels_decide_what_counts() {
        let mut r = Raster::new(10, 1);
        for x in 0..10 {
            let v = (x * 10) as u8;
            r.set_pixel(x, 0, [v, v, v, 255]);
        }
        // from black: within 10 % (25.5) of it, the first three
        let c = region(&r, 0, 0, &FillSettings { tolerance: 10.0, ..settings() }).unwrap();
        assert_eq!(filled(&c), 3);
        let c = region(&r, 0, 0, &FillSettings { tolerance: 100.0, ..settings() }).unwrap();
        assert_eq!(filled(&c), 10);
        // at 100 a channel may differ by 254, never 255: white stops at opaque black
        assert_eq!((tolerance_margin(100.0), tolerance_margin(10.0)), (254, 26));
        let mut line = Raster::new(5, 1);
        for x in 0..5 {
            line.set_pixel(x, 0, if x == 2 { [0, 0, 0, 255] } else { [255; 4] });
        }
        let c = region(&line, 0, 0, &FillSettings { tolerance: 100.0, ..settings() }).unwrap();
        assert_eq!(filled(&c), 2);
        // measured: from opaque black at 60 % no pixel of a white halo counts, at any opacity
        let mut halo = Raster::new(6, 1);
        halo.set_pixel(0, 0, [0, 0, 0, 255]);
        for (x, a) in [(1u32, 128u8), (2, 153), (3, 102), (4, 230), (5, 26)] {
            halo.set_pixel(x, 0, [a, a, a, a]);
        }
        let c = region(&halo, 0, 0, &FillSettings { tolerance: 60.0, ..settings() }).unwrap();
        assert_eq!(filled(&c), 1);
        // a half-clear black is as dark: its opacity within the margin, it counts
        halo.set_pixel(1, 0, [0, 0, 0, 128]);
        assert_eq!(filled(&region(&halo, 0, 0, &FillSettings { tolerance: 60.0, ..settings() }).unwrap()), 2);
        // not joined: two separate dots of a colour both fill
        let mut dots = Raster::new(5, 1);
        dots.set_pixel(0, 0, [0, 0, 0, 255]);
        dots.set_pixel(4, 0, [0, 0, 0, 255]);
        let apart = region(&dots, 0, 0, &FillSettings { connected: false, ..settings() }).unwrap();
        assert_eq!(filled(&apart), 2);
        assert_eq!(filled(&region(&dots, 0, 0, &settings()).unwrap()), 1);
    }

    #[test]
    fn darkness_weighs_the_straight_colour_by_the_stored_luma() {
        // opaque blue: its brightness is 0.114478 (not 0.114)
        assert!((brightness([0, 0, 255, 255]) - 0.114478).abs() < 1e-5, "{}", brightness([0, 0, 255, 255]));
        // half-clear blue: the straight colour's brightness, opacity not taken in
        assert!((brightness([0, 0, 128, 128]) - 0.114478).abs() < 1e-5, "{}", brightness([0, 0, 128, 128]));
        assert_eq!(brightness([0, 0, 0, 0]), 1.0);
    }

    /// An opaque white row with these greys from x = 1 on, filled from x = 0 grown 10 px to the
    /// darkest pixel: how many of the greys it takes.
    fn darkest_reach(greys: &[u8]) -> usize {
        let mut r = Raster::new(greys.len() as u32 + 1, 1);
        r.set_pixel(0, 0, [255; 4]);
        for (x, g) in greys.iter().enumerate() {
            r.set_pixel(x as u32 + 1, 0, [*g, *g, *g, 255]);
        }
        let s = FillSettings { scaling: Some((10.0, ScaleMode::Darkest)), ..settings() };
        filled(&region(&r, 0, 0, &s).unwrap()) - 1
    }

    #[test]
    fn darkest_scaling_crosses_flat_runs_by_its_whole_length() {
        // measured: a 70 px black bar and flat greys taken exactly the scaling's 10 px
        assert_eq!(darkest_reach(&[0; 70]), 10);
        for g in [217u8, 128, 102, 38] {
            assert_eq!(darkest_reach(&[g; 30]), 10, "grey {g}");
        }
        // measured: a 6 px pen line from inside takes 160, 19 and the first 0; the second 0 not,
        // the pixel past it lighter
        assert_eq!(darkest_reach(&[160, 19, 0, 0, 19, 160, 255, 255]), 3);
        // a lighter or clearer pixel never joins
        assert_eq!(darkest_reach(&[100, 120, 90]), 1);
        // a run to the canvas' edge is taken to its end
        assert_eq!(darkest_reach(&[50; 4]), 4);
    }

    #[test]
    fn scaling_grows_onto_the_darkest_pixels_or_by_its_width() {
        // a soft-edged line: clear, grey, black, black, grey, clear
        let mut r = Raster::new(12, 1);
        for (x, a) in [(4u32, 128u8), (5, 255), (6, 255), (7, 128)] {
            r.set_pixel(x, 0, [0, 0, 0, a]);
        }
        let s = FillSettings { scaling: Some((10.0, ScaleMode::Darkest)), ..settings() };
        let c = region(&r, 0, 0, &s).unwrap();
        // the clear pixels, then the grey edge and the first black one, no further
        assert_eq!((c[3], c[4], c[5], c[6]), (255, 255, 255, 0));
        let sq = FillSettings { scaling: Some((2.0, ScaleMode::Rectangle)), ..settings() };
        assert_eq!(filled(&region(&r, 0, 0, &sq).unwrap()), 6);
        let shrink = FillSettings { scaling: Some((-1.0, ScaleMode::Round)), ..settings() };
        assert_eq!(filled(&region(&r, 0, 0, &shrink).unwrap()), 3);
    }

    #[test]
    fn the_fill_lays_its_colour_inside_the_selection() {
        let mut t = Raster::new(4, 1);
        let cover = vec![255, 255, 255, 0];
        let sel = Selection::rectangle(4, 1, crate::geom::Vec2::new(1.0, 0.0), crate::geom::Vec2::new(4.0, 1.0), false);
        let reached = rows(&t, &cover);
        let changed = apply_cover(&mut t, &reached, Rgba::new(1.0, 0.0, 0.0, 1.0), 1.0, false, Some(&sel));
        assert_eq!(changed, IRect::new(1, 0, 3, 1));
        assert_eq!((t.pixel(0, 0), t.pixel(1, 0), t.pixel(3, 0)), ([0; 4], [255, 0, 0, 255], [0; 4]));
        // half opacity over it, keeping the layer's opacity where locked
        let mut half = Raster::new(1, 1);
        half.set_pixel(0, 0, [0, 0, 255, 255]);
        let reached = rows(&half, &[255]);
        apply_cover(&mut half, &reached, Rgba::new(1.0, 0.0, 0.0, 1.0), 0.5, true, None);
        assert_eq!(half.pixel(0, 0), [128, 0, 128, 255]);
        let mut clear = Raster::new(1, 1);
        let reached = rows(&clear, &[255]);
        apply_cover(&mut clear, &reached, Rgba::WHITE, 1.0, true, None);
        assert_eq!(clear.pixel(0, 0), [0; 4]);
        for m in ScaleMode::ALL {
            assert_eq!(ScaleMode::from_code(m.code()), m);
        }
    }

    #[test]
    fn filling_a_selection_is_a_whole_cover_laid_inside_it() {
        // a soft-edged selection reaching over a tile's edge, on a painted layer
        let (w, h) = (600, 300);
        let mut painted = Raster::new(w, h);
        for (x, y) in (0..h).flat_map(|y| (200..w).map(move |x| (x, y))) {
            let a = ((x * 7 + y * 3) % 256) as u8;
            painted.set_pixel(x, y, [a / 2, a, a / 3, a]);
        }
        let v = |x, y| crate::geom::Vec2::new(x, y);
        let soft = Selection::ellipse(w, h, v(190.3, 100.7), v(330.2, 290.1), true);
        assert!(soft.cover().iter().any(|c| (1..255).contains(c)));
        let cover = rows(&painted, &vec![255u8; w as usize * h as usize]);
        for sel in [soft, Selection::all(w, h), Selection::none(w, h)] {
            for colour in [Rgba::new(0.9, 0.2, 0.1, 1.0), Rgba::new(0.1, 0.6, 0.3, 0.4)] {
                for keep in [false, true] {
                    let (mut one, mut two) = (painted.clone(), painted.clone());
                    let changed = apply_cover(&mut one, &cover, colour, 1.0, keep, Some(&sel));
                    assert_eq!(fill_selection(&mut two, colour, keep, &sel), changed);
                    assert_eq!(changed.is_empty(), sel.is_empty());
                    assert!(one == two);
                }
            }
        }
    }

    #[test]
    fn closed_areas_inside_a_shape_are_found() {
        // two boxes: one wholly inside the shape, one half out
        let mut r = boxed(60, 30, (2, 2, 22, 22), 2, 0);
        let other = boxed(60, 30, (30, 2, 50, 22), 2, 0);
        for y in 0..30 {
            for x in 30..60 {
                let p = other.pixel(x, y);
                if p[3] > 0 {
                    r.set_pixel(x, y, p);
                }
            }
        }
        let within: Vec<bool> = (0..60 * 30).map(|i| (i % 60) < 40).collect();
        let s = FillSettings { tolerance: 30.0, ..settings() };
        let (kept, outside) = closed_areas(&r, &within, &s);
        // the first box's inside kept, the second's (reaching past x 40) not, nor the clear round
        assert!(kept[10 * 60 + 10]);
        assert!(!kept[10 * 60 + 35] && outside[10 * 60 + 35]);
        assert!(!kept[26 * 60 + 10] && outside[26 * 60 + 10]);
        // the lines themselves are in neither
        assert!(!kept[2 * 60 + 10] && !outside[2 * 60 + 10]);
        // grown under the lines by the area scaling
        let grow = FillSettings { scaling: Some((2.0, ScaleMode::Round)), ..s };
        assert!(closed_areas(&r, &within, &grow).0[3 * 60 + 10]);
    }

    #[test]
    fn closed_areas_take_the_narrow_areas_a_closed_gap_leaves() {
        // the narrow-areas box: a 6 px gap in its right side, a 2 px dead end through that side
        let mut r = boxed(100, 80, (10, 10, 60, 60), 4, 6);
        for y in 18..24 {
            for x in 56..82 {
                let wall = !(20..22).contains(&y) || x >= 80;
                r.set_pixel(x, y, if wall { [0, 0, 0, 255] } else { [0, 0, 0, 0] });
            }
        }
        let within: Vec<bool> = (0..100 * 80).map(|i| (i % 100) < 90).collect();
        let closed = FillSettings { close_gap: Some(10.0), tolerance: 30.0, ..settings() };
        let (without, _) = closed_areas(&r, &within, &closed);
        assert!(without[35 * 100 + 35] && !without[20 * 100 + 75], "the dead end's far part left");
        let (with, outside) = closed_areas(&r, &within, &FillSettings { narrow: true, ..closed });
        assert!((56..80).all(|x| with[20 * 100 + x] && with[21 * 100 + x]));
        // the clear round the box, past the closed gap, stays out
        assert!(!with[5 * 100 + 5] && outside[5 * 100 + 5] && !with[35 * 100 + 70]);
    }
}
