//! The watercolour edge's rim, tile by tile: only the tiles the stroke's outline runs through (or near)
//! have any, so a wide stroke's inside costs nothing.

use super::planes::{Planes, SIDE, TILE_PX, part};
use super::{Look, box_blur, edge_blur, edge_width};
use crate::raster::TILE;

/// For each pixel of a tile, how much it lies in the rim and how deep into it (0 at the stroke's outline, 1
/// at the rim's inner side).
pub(super) struct Rim {
    pub within: Vec<f32>,
    pub depth: Vec<f32>,
}

impl Look {
    /// The rim in tile `tx`, `ty` (none: it has none there). The rim is the band of the edge's width inside
    /// the stroke's outline (measured: a band of exactly the width, its inner side a hard step), softened
    /// by the edge's blur.
    pub fn rim(&self, planes: &Planes, tx: u32, ty: u32) -> Option<Rim> {
        let we = &self.s.water_edge;
        let width = edge_width(we);
        let soft = edge_blur(we);
        // as far as a pixel's rim looks: the blur's two passes, and the outline past them
        let far = (width + 0.5).ceil() as usize + 1;
        let round = 2 * soft + far;
        let (tx, ty) = (tx as i32, ty as i32);
        let tiles = round.div_ceil(SIDE) as i32;
        let near = || (ty - tiles..=ty + tiles).flat_map(|y| (tx - tiles..=tx + tiles).map(move |x| planes.held(x, y)));
        // deep inside, and where there is no paint, there is no outline
        if near().all(|h| h.is_some_and(|h| h.mark.half)) || near().all(|h| h.is_none_or(|h| h.alpha.is_none())) {
            return None;
        }
        // the coverage of the tile and of what lies round it
        let size = SIDE + 2 * round;
        let mut cover = vec![0.0f32; size * size];
        let (x0, y0) = (tx * TILE as i32 - round as i32, ty * TILE as i32 - round as i32);
        for (y, row) in cover.chunks_mut(size).enumerate() {
            let y = y0 + y as i32;
            let j = y.rem_euclid(SIDE as i32) as usize;
            let mut x = 0;
            while x < size {
                let at = x0 + x as i32;
                let i = at.rem_euclid(SIDE as i32) as usize;
                let n = (SIDE - i).min(size - x);
                let from = planes.held(at.div_euclid(SIDE as i32), y.div_euclid(SIDE as i32));
                if let (Some(from), Some(to)) = (from.and_then(|h| part(&h.alpha, 0, i, j, n)), row.get_mut(x..x + n)) {
                    to.copy_from_slice(from);
                }
                x += n;
            }
        }
        // each pixel's distance to the nearest one outside the stroke (under half covered), exact as far as
        // the rim is wide; past that the rim is over
        let distance = distances(&cover, size, far);
        let inner = SIDE + 4 * soft;
        let covered = cover.chunks(size).skip(far).flat_map(|row| row.iter().skip(far).take(inner));
        let mut within: Vec<f32> = covered
            .zip(&distance)
            .map(|(&c, &d)| if c > 0.0 { (width + 0.5 - d).clamp(0.0, 1.0) } else { 0.0 })
            .collect();
        if soft > 0 {
            within = box_blur(&within, inner, inner, soft, 2);
        }
        let own = |of: &[f32]| -> Vec<f32> {
            let rows = of.chunks(inner).skip(2 * soft).take(SIDE);
            rows.flat_map(|row| row.iter().skip(2 * soft).take(SIDE).copied()).collect()
        };
        let within = own(&within);
        if within.iter().all(|e| *e <= 0.0) {
            return None;
        }
        let depth = own(&distance).into_iter().map(|d| (d / width).clamp(0.0, 1.0)).collect();
        debug_assert!(within.len() == TILE_PX);
        Some(Rim { within, depth })
    }
}

/// How far each pixel of the middle of a square of coverage, `size` a side, lies from the nearest pixel
/// under half covered: exact up to `far`, at least that where it is farther. The middle: all but `far`
/// pixels round it.
fn distances(cover: &[f32], size: usize, far: usize) -> Vec<f32> {
    let most = far as f32;
    // up and down first: each column's distance to its nearest pixel outside, counted down, then back up
    let mut column: Vec<f32> = cover.iter().map(|c| if *c < 0.5 { 0.0 } else { most }).collect();
    let step = |to: &mut [f32], from: &[f32]| {
        to.iter_mut().zip(from).for_each(|(t, f)| {
            let next = f + 1.0;
            *t = if next < *t { next } else { *t };
        });
    };
    for y in 1..size {
        let (above, row) = column.split_at_mut(y * size);
        step(row.get_mut(..size).unwrap_or(&mut []), above.get((y - 1) * size..).unwrap_or(&[]));
    }
    for y in (1..size).rev() {
        let (above, row) = column.split_at_mut(y * size);
        step(above.get_mut((y - 1) * size..).unwrap_or(&mut []), row.get(..size).unwrap_or(&[]));
    }
    // then across: the nearest of the columns near enough
    let inner = size - 2 * far;
    let mut out = Vec::with_capacity(inner * inner);
    let mut square = vec![0.0f32; size];
    for row in column.chunks(size).skip(far).take(inner) {
        square.iter_mut().zip(row).for_each(|(s, d)| *s = d * d);
        let from = out.len();
        out.resize(from + inner, f32::MAX);
        let to = out.get_mut(from..).unwrap_or(&mut []);
        for k in 0..=2 * far {
            let aside = k as f32 - most;
            let aside = aside * aside;
            to.iter_mut().zip(square.get(k..).unwrap_or(&[])).for_each(|(o, s)| {
                let d = s + aside;
                *o = if d < *o { d } else { *o };
            });
        }
        to.iter_mut().for_each(|d| *d = d.sqrt());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_to_the_outside_are_exact_as_far_as_they_are_asked() {
        // blobs of paint: each pixel's distance to every pixel outside, worked out one by one
        let (size, far) = (60usize, 7usize);
        let inside = |x: usize, y: usize| {
            let at = |cx: f32, cy: f32| (x as f32 - cx).hypot(y as f32 - cy);
            at(20.0, 22.0) < 15.0 || at(44.0, 40.0) < 9.5 || (x + 2 * y).is_multiple_of(41)
        };
        let cover: Vec<f32> = (0..size * size).map(|i| if inside(i % size, i / size) { 0.7 } else { 0.3 }).collect();
        let got = distances(&cover, size, far);
        let inner = size - 2 * far;
        assert_eq!(got.len(), inner * inner);
        let mut near = 0;
        for (i, d) in got.iter().enumerate() {
            let (x, y) = (i % inner + far, i / inner + far);
            let own = (0..size * size)
                .filter(|k| !inside(k % size, k / size))
                .map(|k| ((k % size) as f64 - x as f64).powi(2) + ((k / size) as f64 - y as f64).powi(2))
                .fold(f64::MAX, f64::min)
                .sqrt() as f32;
            if own < far as f32 {
                assert_eq!(d.to_bits(), own.to_bits(), "{x} {y}");
                near += 1;
            } else {
                assert!(*d >= far as f32, "{x} {y}: {d} for {own}");
            }
        }
        assert!(near > 500, "{near}");
    }
}
