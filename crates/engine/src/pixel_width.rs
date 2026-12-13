//! Adjust line width on a raster layer: of the sub tool's operations only Thicken and Narrow work
//! on pixels, moving the edges of what is drawn under its brush by whole pixels.

use crate::geom::IRect;
use crate::raster::Raster;

/// How the edges move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelWidth {
    /// Out: every pixel takes the highest opacity within the square `r` pixels each way around
    /// it; one that was clear takes the colour of the nearest drawn pixel.
    Thicken,
    /// In: every pixel takes the lowest opacity within the square; colours stay.
    Narrow,
    /// In a pixel at a time from each side in turn (right, top, left, bottom), `r` times, a pixel
    /// that holds a line together or ends one kept for good ("At least 1 pixel").
    NarrowKeepingLines,
}

/// The pixels a change of `amount` canvas pixels across moves each edge by: half of it, rounded
/// half away from nought, at least one.
pub fn edge_steps(amount: f32) -> u32 {
    let half = f64::from(amount) * 0.5;
    if !half.is_finite() {
        return 1;
    }
    let r = (half + 0.500_000_01_f64.copysign(half)).trunc();
    r.clamp(1.0, 100_000.0) as u32
}

/// `src`'s pixels inside `area` (clipped to the picture) with their edges moved by `r` pixels as
/// `how` says, row by row, premultiplied. Only the pixels inside `area` (the brush's box) are
/// lines that grow or thin others; past the picture's edge nothing thins them.
pub fn edges_moved(src: &Raster, area: IRect, how: PixelWidth, r: u32) -> Vec<[u8; 4]> {
    let a = area.intersect(src.bounds());
    if a.is_empty() {
        return Vec::new();
    }
    let (w, h) = (a.width() as usize, a.height() as usize);
    let px: Vec<[u8; 4]> =
        (a.y0..a.y1).flat_map(|y| (a.x0..a.x1).map(move |x| src.pixel(x as u32, y as u32))).collect();
    let alpha: Vec<u8> = px.iter().map(|p| p[3]).collect();
    let r = r as usize;
    match how {
        PixelWidth::Thicken => {
            let grown = square(&alpha, w, h, r, u8::max, 0);
            // the nearest drawn pixel is looked for as far as the grown square reaches
            let ri = r as i32;
            let reach = IRect::new(a.x0 - ri, a.y0 - ri, a.x1 + ri, a.y1 + ri).intersect(src.bounds());
            px.iter()
                .zip(&grown)
                .enumerate()
                .map(|(i, (p, g))| {
                    if *g == 0 {
                        return [0; 4];
                    }
                    if p[3] > 0 {
                        return with_alpha(*p, *g);
                    }
                    let (x, y) = (a.x0 + (i % w) as i32, a.y0 + (i / w) as i32);
                    nearest_drawn(src, x, y, ri, reach).map_or([0; 4], |c| with_alpha(c, *g))
                })
                .collect()
        }
        PixelWidth::Narrow => {
            let thinned = square(&alpha, w, h, r, u8::min, 255);
            px.iter().zip(thinned).map(|(p, a)| with_alpha(*p, a)).collect()
        }
        PixelWidth::NarrowKeepingLines => {
            let thinned = thinned_keeping_lines(src, a, r);
            px.iter().zip(thinned).map(|(p, a)| with_alpha(*p, a)).collect()
        }
    }
}

/// The drawn pixel nearest (`x`, `y`) from `r` + 1 pixels before it to `r` after, across and
/// down, inside `reach`: the first in reading order of those equally near.
fn nearest_drawn(src: &Raster, x: i32, y: i32, r: i32, reach: IRect) -> Option<[u8; 4]> {
    let mut best: Option<(i64, [u8; 4])> = None;
    for qy in (y - r - 1).max(reach.y0)..(y + r + 1).min(reach.y1) {
        for qx in (x - r - 1).max(reach.x0)..(x + r + 1).min(reach.x1) {
            let q = src.pixel(qx as u32, qy as u32);
            if q[3] == 0 {
                continue;
            }
            let (dx, dy) = (i64::from(qx - x), i64::from(qy - y));
            let d = dx * dx + dy * dy;
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, q));
            }
        }
    }
    best.map(|b| b.1)
}

/// Premultiplied `p` at opacity `a`, its colour kept.
fn with_alpha(p: [u8; 4], a: u8) -> [u8; 4] {
    let [r, g, b, was] = p;
    if a == was {
        return p;
    }
    if a == 0 || was == 0 {
        return [0; 4];
    }
    let k = f32::from(a) / f32::from(was);
    let c = |v: u8| (f32::from(v) * k).round().clamp(0.0, f32::from(a)) as u8;
    [c(r), c(g), c(b), a]
}

/// The `w` × `h` plane `v` with each value replaced by what `pick` makes of the square `r` each
/// way around it (cut at the plane's edges; `none` is what `pick` leaves anything with).
fn square(v: &[u8], w: usize, h: usize, r: usize, pick: fn(u8, u8) -> u8, none: u8) -> Vec<u8> {
    let mut across = Vec::with_capacity(v.len());
    for row in v.chunks(w.max(1)) {
        across.extend(line_extremes(row, r, pick, none));
    }
    let mut out = vec![none; v.len()];
    for x in 0..w {
        let column: Vec<u8> = (0..h).map(|y| across.get(y * w + x).copied().unwrap_or(none)).collect();
        for (y, e) in line_extremes(&column, r, pick, none).into_iter().enumerate() {
            if let Some(o) = out.get_mut(y * w + x) {
                *o = e;
            }
        }
    }
    out
}

/// Each value of `line` replaced by what `pick` makes of the `r` either side of it and itself, in
/// three passes whatever `r`: the line cut into runs of 2r + 1, each value picked with those
/// before it in its run and those after, a window being the end of one run and the start of the
/// next.
fn line_extremes(line: &[u8], r: usize, pick: fn(u8, u8) -> u8, none: u8) -> Vec<u8> {
    let k = 2 * r + 1;
    let pad = std::iter::repeat_n(none, r);
    let p: Vec<u8> = pad.clone().chain(line.iter().copied()).chain(pad).collect();
    let mut from_start = Vec::with_capacity(p.len());
    for (j, v) in p.iter().enumerate() {
        let before = if j % k == 0 { none } else { from_start.last().copied().unwrap_or(none) };
        from_start.push(pick(before, *v));
    }
    let mut to_end = vec![none; p.len()];
    let mut acc = none;
    for (j, v) in p.iter().enumerate().rev() {
        if (j + 1) % k == 0 {
            acc = none;
        }
        acc = pick(acc, *v);
        if let Some(t) = to_end.get_mut(j) {
            *t = acc;
        }
    }
    (0..line.len())
        .map(|i| pick(to_end.get(i).copied().unwrap_or(none), from_start.get(i + k - 1).copied().unwrap_or(none)))
        .collect()
}

/// The ring around a pixel, from above it clockwise (y down).
const RING: [(isize, isize); 8] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];

/// The sides a pass thins from, in turn: right, top, left, bottom.
const SIDES: [(isize, isize); 4] = [(1, 0), (0, -1), (-1, 0), (0, 1)];

/// The opacities inside `a` thinned `r` times from each side in turn, never past a line's last
/// pixel: a pixel whose neighbour on the pass's side is lower takes that neighbour's opacity,
/// unless it ends a line or holds it together (then it stays as it is for good). Its neighbours
/// count as drawn where they are at least as opaque; just outside `a` they are the layer's, past
/// the picture fully opaque.
fn thinned_keeping_lines(src: &Raster, a: IRect, r: usize) -> Vec<u8> {
    let (w, h) = (a.width() as usize, a.height() as usize);
    let bw = w + 2;
    let bounds = src.bounds();
    let inside = |x: i32, y: i32| x >= bounds.x0 && y >= bounds.y0 && x < bounds.x1 && y < bounds.y1;
    let mut b: Vec<u8> = (0..h + 2)
        .flat_map(|j| (0..bw).map(move |i| (i, j)))
        .map(|(i, j)| {
            let (x, y) = (a.x0 + i as i32 - 1, a.y0 + j as i32 - 1);
            if inside(x, y) { src.pixel(x as u32, y as u32)[3] } else { 255 }
        })
        .collect();
    let mut kept = vec![false; w * h];
    for _ in 0..r {
        let mut any = false;
        for (sx, sy) in SIDES {
            let mut next = b.clone();
            for y in 0..h {
                for x in 0..w {
                    let at = |ox: isize, oy: isize| {
                        let i = (y as isize + 1 + oy) as usize * bw + (x as isize + 1 + ox) as usize;
                        b.get(i).copied().unwrap_or(255)
                    };
                    let v = at(0, 0);
                    let k = y * w + x;
                    if v == 0 || kept.get(k) == Some(&true) {
                        continue;
                    }
                    let side = at(sx, sy);
                    if side >= v {
                        continue;
                    }
                    any = true;
                    if holds_or_ends(RING.map(|(ox, oy)| at(ox, oy) >= v)) {
                        if let Some(m) = kept.get_mut(k) {
                            *m = true;
                        }
                    } else if let Some(n) = next.get_mut((y + 1) * bw + x + 1) {
                        *n = side;
                    }
                }
            }
            b = next;
        }
        if !any {
            break;
        }
    }
    (0..h).flat_map(|y| (0..w).map(move |x| (y + 1) * bw + x + 1)).map(|i| b.get(i).copied().unwrap_or(0)).collect()
}

/// Whether a pixel with these drawn neighbours (the ring's order) ends a line (one at most) or
/// holds it together (they fall apart without it: the rows above and below, or the columns left
/// and right, meet only through it, or a corner touches only it).
fn holds_or_ends(ring: [bool; 8]) -> bool {
    let [n, ne, e, se, s, sw, w, nw] = ring;
    if ring.iter().filter(|d| **d).count() <= 1 {
        return true;
    }
    let (north, south, west, east) = (nw || n || ne, sw || s || se, nw || w || sw, ne || e || se);
    (north && south && !e && !w)
        || (west && east && !n && !s)
        || (ne && !n && !e)
        || (se && !s && !e)
        || (sw && !s && !w)
        || (nw && !n && !w)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `w` × `h` picture with `cells` drawn (x, y, the pixel).
    fn picture(w: u32, h: u32, cells: &[(u32, u32, [u8; 4])]) -> Raster {
        let mut r = Raster::new(w, h);
        for (x, y, p) in cells {
            r.set_pixel(*x, *y, *p);
        }
        r
    }

    /// The opacities of `out` (a `w` wide box) as rows of '#' (opaque), '+' (part) and '.'.
    fn rows(out: &[[u8; 4]], w: usize) -> Vec<String> {
        out.chunks(w)
            .map(|row| {
                row.iter()
                    .map(|p| match p[3] {
                        0 => '.',
                        255 => '#',
                        _ => '+',
                    })
                    .collect()
            })
            .collect()
    }

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    #[test]
    fn edges_move_by_half_the_amount_rounded_half_away_from_nought() {
        // 1 → 0.5 → 1, 3 → 1.5 → 2, 5 → 2.5 → 3; never under a pixel
        assert_eq!([0.0, 0.5, 1.0, 2.0, 2.9, 3.0, 4.0, 5.0, 20.0].map(edge_steps), [1, 1, 1, 1, 1, 2, 2, 3, 10]);
        assert_eq!(edge_steps(f32::NAN), 1);
    }

    #[test]
    fn thicken_grows_a_square_and_fills_it_with_the_nearest_colour() {
        let src = picture(7, 7, &[(3, 3, RED)]);
        let out = edges_moved(&src, src.bounds(), PixelWidth::Thicken, 1);
        // a square, corners too (not a disc)
        assert_eq!(rows(&out, 7), [".......", ".......", "..###..", "..###..", "..###..", ".......", "......."]);
        assert!(out.iter().filter(|p| p[3] > 0).all(|p| *p == RED));
        let out = edges_moved(&src, src.bounds(), PixelWidth::Thicken, 2);
        assert_eq!(out.iter().filter(|p| p[3] > 0).count(), 25);
        // the highest opacity reaches: a half-opaque pixel beside an opaque one turns opaque in
        // its own colour; the clear pixel left of it takes its colour at its opacity
        let half = [64, 0, 0, 128];
        let src = picture(5, 1, &[(1, 0, half), (2, 0, RED)]);
        let out = edges_moved(&src, src.bounds(), PixelWidth::Thicken, 1);
        assert_eq!(out, [half, [128, 0, 0, 255], RED, RED, [0; 4]]);
        // a clear pixel takes the nearest drawn one's colour: red two to the left, blue one to
        // the right; equally near, the first in reading order
        let src = picture(6, 1, &[(1, 0, RED), (4, 0, BLUE)]);
        let out = edges_moved(&src, src.bounds(), PixelWidth::Thicken, 2);
        assert_eq!(out, [RED, RED, RED, BLUE, BLUE, BLUE]);
        let src = picture(5, 1, &[(1, 0, RED), (3, 0, BLUE)]);
        assert_eq!(edges_moved(&src, src.bounds(), PixelWidth::Thicken, 1)[2], RED);
        // only what lies inside the box grows: a pixel just outside it does not reach in
        let src = picture(6, 3, &[(0, 1, RED), (5, 1, BLUE)]);
        let out = edges_moved(&src, IRect::new(1, 0, 6, 3), PixelWidth::Thicken, 1);
        assert_eq!(rows(&out, 5), ["...##", "...##", "...##"]);
    }

    #[test]
    fn narrow_takes_the_lowest_opacity_in_the_square() {
        let mut cells = Vec::new();
        for y in 1..6 {
            for x in 1..6 {
                cells.push((x, y, RED));
            }
        }
        cells.push((0, 3, [0, 0, 128, 128]));
        let src = picture(8, 7, &cells);
        let out = edges_moved(&src, src.bounds(), PixelWidth::Narrow, 1);
        // the 5 × 5 square is 3 × 3; the half pixel left of it gone, its colours kept
        assert_eq!(rows(&out, 8), ["........", "........", "..###...", "..###...", "..###...", "........", "........"]);
        assert!(out.iter().filter(|p| p[3] > 0).all(|p| *p == RED));
        // a half-opaque neighbour lowers a pixel to its opacity, the colour at that opacity
        let src = picture(3, 3, &[(0, 0, RED), (1, 0, RED), (2, 0, [0, 0, 128, 128])]);
        let out = edges_moved(&src, IRect::new(0, 0, 3, 1), PixelWidth::Narrow, 1);
        assert_eq!(out, [RED, [128, 0, 0, 128], [0, 0, 128, 128]]);
        // past the picture's edge nothing thins: a block on the edge keeps its outer column
        let src = picture(4, 3, &[(0, 0, RED), (1, 0, RED), (0, 1, RED), (1, 1, RED), (0, 2, RED), (1, 2, RED)]);
        let out = edges_moved(&src, src.bounds(), PixelWidth::Narrow, 1);
        assert_eq!(rows(&out, 4), ["#...", "#...", "#..."]);
        // a line a pixel wide goes
        let src = picture(5, 3, &[(1, 1, RED), (2, 1, RED), (3, 1, RED)]);
        assert!(edges_moved(&src, src.bounds(), PixelWidth::Narrow, 1).iter().all(|p| p[3] == 0));
    }

    #[test]
    fn narrow_keeping_lines_thins_to_a_pixel_and_no_further() {
        // a bar 5 pixels tall: once thinned 1 pixel each side, twice the middle row alone
        let mut cells = Vec::new();
        for y in 2..7 {
            for x in 2..14 {
                cells.push((x, y, RED));
            }
        }
        let src = picture(16, 9, &cells);
        let once = edges_moved(&src, src.bounds(), PixelWidth::NarrowKeepingLines, 1);
        let drawn =
            |out: &[[u8; 4]], y: usize| out.chunks(16).nth(y).map_or(0, |r| r.iter().filter(|p| p[3] > 0).count());
        assert_eq!((2..7).map(|y| drawn(&once, y)).collect::<Vec<_>>(), [0, 10, 10, 10, 0]);
        let far = edges_moved(&src, src.bounds(), PixelWidth::NarrowKeepingLines, 6);
        let rows_drawn: Vec<usize> = (0..9).map(|y| drawn(&far, y)).collect();
        assert_eq!(rows_drawn.iter().filter(|n| **n > 0).count(), 1, "{rows_drawn:?}");
        assert!(rows_drawn[4] >= 8, "{rows_drawn:?}");
        assert!(far.iter().filter(|p| p[3] > 0).all(|p| *p == RED));
        // a line a pixel wide and a dot stay whole; plain Narrow takes them away
        let src = picture(7, 5, &[(1, 1, RED), (2, 1, RED), (3, 1, RED), (4, 1, RED), (5, 3, BLUE)]);
        let kept = edges_moved(&src, src.bounds(), PixelWidth::NarrowKeepingLines, 3);
        assert_eq!(kept.iter().filter(|p| p[3] > 0).count(), 5);
        assert!(edges_moved(&src, src.bounds(), PixelWidth::Narrow, 3).iter().all(|p| p[3] == 0));
        // a diagonal line a pixel wide holds together
        let src = picture(5, 5, &[(0, 0, RED), (1, 1, RED), (2, 2, RED), (3, 3, RED), (4, 4, RED)]);
        let kept = edges_moved(&src, src.bounds(), PixelWidth::NarrowKeepingLines, 2);
        assert_eq!(kept.iter().filter(|p| p[3] > 0).count(), 5);
    }

    #[test]
    fn a_pixel_ends_or_holds_a_line_by_its_ring() {
        // ring order: N, NE, E, SE, S, SW, W, NW
        let ring = |on: &[usize]| {
            let mut r = [false; 8];
            for i in on {
                r[*i] = true;
            }
            r
        };
        // an end (one neighbour) and a dot
        assert!(holds_or_ends(ring(&[2])) && holds_or_ends(ring(&[])));
        // above and below meet only through it; left and right the same; a lone corner
        assert!(holds_or_ends(ring(&[0, 4])) && holds_or_ends(ring(&[1, 5])));
        assert!(holds_or_ends(ring(&[2, 6])) && holds_or_ends(ring(&[3, 0])));
        // a corner touching only it, the others one run (left round to below)
        assert!(holds_or_ends(ring(&[1, 4, 6])) && holds_or_ends(ring(&[7, 2, 3, 4])));
        // on a side of a block (its neighbours one run): it may go
        assert!(!holds_or_ends(ring(&[0, 1, 2])) && !holds_or_ends(ring(&[6, 7, 0, 1, 2])));
        assert!(!holds_or_ends(ring(&[2, 3, 4, 5, 6])));
    }
}
