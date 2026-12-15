//! The freeform gradient: an area found as the fill finds it, filled with the two colours met most
//! often on the layer just outside it, each pixel mixed by how near it lies to each colour's part
//! of that edge, through the tool's output curve.
//!
//! - The edge: the layer's pixels outside the area with an inside neighbour left, right, above or
//!   below. Each one's straight colour: a clear one (opacity 0) or an opaque black one is left out,
//!   kept or made the drawing colour as the tool's Black and Transparent color settings say (a
//!   clear edge is always left out when the pressed pixel is clear, black under "include" when the
//!   pressed pixel is black); any other colour is left out when it is the pressed pixel's.
//! - The two colours with the most edge pixels (a tie: the one met first, row by row) are used, A
//!   the lighter (less opaque, else of more luma), a clear one taking the other's colour. One
//!   colour fills the area flat; none leaves it.
//! - A pixel inside, `dA` and `dB` from the nearest edge pixel of A and of B: `u = dB / (dA + dB)`,
//!   A's share `w` the output curve at `u` (read from 256 places), each channel, opacity too,
//!   `A·w + B·(1 − w)` in 16-bit steps. The result replaces the area's pixels (only their colour
//!   while the layer's opacity is locked).

use std::collections::HashMap;

use crate::curve::Curve;
use crate::geom::IRect;
use crate::raster::Raster;

/// What becomes of an edge pixel of a kind (Black, Transparent color), in the settings' order.
pub const LEAVE_OUT: u8 = 0;
pub const INCLUDE: u8 = 1;
pub const REPLACE: u8 = 2;

/// An edge colour and the edge pixels of it.
type Group = ([u8; 4], Vec<(usize, usize)>);

/// The freeform gradient's settings for one press.
#[derive(Clone, Debug, PartialEq)]
pub struct Freeform<'a> {
    /// Black edge pixels and clear ones: `LEAVE_OUT`, `INCLUDE` or `REPLACE` (any other: left out).
    pub black: u8,
    pub transparent: u8,
    /// The output curve: the lighter colour's share (up) at its closeness (across).
    pub graph: &'a Curve,
    /// The drawing colour a replaced edge pixel takes (straight RGB, opaque).
    pub drawing: [u8; 3],
    /// The preference that paints the clear colour as white on layers whose transparent pixels are
    /// locked (read: taken only with `keep_alpha`): a clear edge colour used becomes opaque white.
    pub white: bool,
}

/// The luma the lighter colour is told by.
fn luma(c: [u8; 4]) -> f64 {
    0.298_912 * f64::from(c[0]) + 0.586_611 * f64::from(c[1]) + 0.114_478 * f64::from(c[2])
}

/// A stored (premultiplied) pixel's straight colour.
fn straight(p: [u8; 4]) -> [u8; 4] {
    let a = u32::from(p[3]);
    if a == 0 {
        return [0; 4];
    }
    let c = |v: u8| ((u32::from(v) * 255 + a / 2) / a).min(255) as u8;
    [c(p[0]), c(p[1]), c(p[2]), p[3]]
}

/// A straight colour stored (premultiplied).
fn stored(c: [u8; 4]) -> [u8; 4] {
    let a = u32::from(c[3]);
    let m = |v: u8| ((u32::from(v) * a + 127) / 255) as u8;
    [m(c[0]), m(c[1]), m(c[2]), c[3]]
}

/// One line's lower envelope of the parabolas `(q - p)² + f(p)`: every cell's height under it.
fn envelope(f: &[f64], far: f64) -> Vec<f64> {
    let n = f.len();
    let at = |i: usize| f.get(i).copied().unwrap_or(far);
    let cut = |q: usize, p: usize| {
        let (qf, pf) = (q as f64, p as f64);
        ((at(q) + qf * qf) - (at(p) + pf * pf)) / (2.0 * qf - 2.0 * pf)
    };
    // the parabolas kept, by their bottoms' places, and where each starts being the lowest
    let mut kept: Vec<usize> = vec![0];
    let mut starts: Vec<f64> = vec![f64::NEG_INFINITY];
    for q in 1..n {
        while let (Some(&p), Some(&from)) = (kept.last(), starts.last()) {
            let s = cut(q, p);
            if s <= from && kept.len() > 1 {
                kept.pop();
                starts.pop();
                continue;
            }
            kept.push(q);
            starts.push(s);
            break;
        }
    }
    let mut k = 0usize;
    (0..n)
        .map(|q| {
            let qf = q as f64;
            while starts.get(k + 1).is_some_and(|s| *s < qf) {
                k += 1;
            }
            let p = kept.get(k).copied().unwrap_or(0);
            (qf - p as f64) * (qf - p as f64) + at(p)
        })
        .collect()
}

/// The exact squared distance from every cell of a `w` × `h` grid to the nearest of its `seeds`
/// (separable: down the columns, then along the rows).
fn distances(w: usize, h: usize, seeds: &[(usize, usize)]) -> Vec<f64> {
    let far = 1e20;
    let mut d = vec![far; w * h];
    for &(x, y) in seeds {
        if x < w
            && let Some(v) = d.get_mut(y * w + x)
        {
            *v = 0.0;
        }
    }
    let mut col = vec![0f64; h];
    for x in 0..w {
        for (y, c) in col.iter_mut().enumerate() {
            *c = d.get(y * w + x).copied().unwrap_or(far);
        }
        for (y, v) in envelope(&col, far).into_iter().enumerate() {
            if let Some(o) = d.get_mut(y * w + x) {
                *o = v;
            }
        }
    }
    for row in d.chunks_mut(w.max(1)) {
        let out = envelope(row, far);
        row.copy_from_slice(&out);
    }
    d
}

/// The output curve read at 256 places, the lighter colour's share in 65536ths.
fn table(graph: &Curve) -> Vec<f64> {
    (0..256).map(|i| f64::from(graph.eval(i as f32 / 255.0)) * 65536.0).collect()
}

/// The lighter colour's share (0..65536) at closeness `u` (0..1).
fn share(t: &[f64], u: f64) -> u32 {
    let f = if u.is_finite() { u.clamp(0.0, 1.0) * 255.0 } else { 0.0 };
    let i = (f.floor() as usize).min(254);
    let frac = f - i as f64;
    let (a, b) = (t.get(i).copied().unwrap_or(0.0), t.get(i + 1).copied().unwrap_or(0.0));
    let w = a + (b - a) * frac;
    (w.max(0.0) as u32).min(65536)
}

/// The freeform gradient pressed at `press` on `target`, over the area `mask` (0 outside, row by
/// row, the canvas's size): the changed rectangle (empty when nothing changed). `keep_alpha`: the
/// layer's opacity locked, only the colour changes.
pub fn fill(target: &mut Raster, mask: &[u8], press: (u32, u32), s: &Freeform, keep_alpha: bool) -> IRect {
    let (w, h) = (target.width() as usize, target.height() as usize);
    if mask.len() != w * h || w == 0 || h == 0 {
        return IRect::EMPTY;
    }
    let inside = |x: usize, y: usize| mask.get(y * w + x).is_some_and(|v| *v > 0);
    // the area's rectangle
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
    for (i, v) in mask.iter().enumerate() {
        if *v > 0 {
            let (x, y) = (i % w, i / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    if x0 >= x1 {
        return IRect::EMPTY;
    }
    // grown by a pixel for the edge, kept on the layer
    let (gx0, gy0, gx1, gy1) = (x0.saturating_sub(1), y0.saturating_sub(1), (x1 + 1).min(w), (y1 + 1).min(h));
    let pressed = straight(target.pixel(press.0, press.1));
    let drawing = [s.drawing[0], s.drawing[1], s.drawing[2], 255];
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    // the edge's colours, each with its pixels, in the order first met
    let mut groups: Vec<Group> = Vec::new();
    let mut index: HashMap<[u8; 4], usize> = HashMap::new();
    for y in gy0..gy1 {
        for x in gx0..gx1 {
            if inside(x, y) {
                continue;
            }
            let edge = (x > 0 && inside(x - 1, y))
                || (x + 1 < w && inside(x + 1, y))
                || (y > 0 && inside(x, y - 1))
                || (y + 1 < h && inside(x, y + 1));
            if !edge {
                continue;
            }
            let c = straight(target.pixel(x as u32, y as u32));
            let kept = if c[3] == 0 {
                match s.transparent {
                    _ if pressed[3] == 0 => None,
                    INCLUDE => Some([0; 4]),
                    REPLACE => Some(drawing),
                    _ => None,
                }
            } else if c == BLACK {
                match s.black {
                    INCLUDE if pressed != BLACK => Some(c),
                    REPLACE => Some(drawing),
                    _ => None,
                }
            } else if c == pressed {
                None
            } else {
                Some(c)
            };
            let Some(c) = kept else { continue };
            let k = *index.entry(c).or_insert_with(|| {
                groups.push((c, Vec::new()));
                groups.len() - 1
            });
            if let Some(g) = groups.get_mut(k) {
                g.1.push((x, y));
            }
        }
    }
    // the two met most (a tie: the first met)
    let count = |k: &usize| groups.get(*k).map_or(0, |g| g.1.len());
    let mut order: Vec<usize> = (0..groups.len()).collect();
    order.sort_by(|a, b| count(b).cmp(&count(a)).then(a.cmp(b)));
    let colour = |k: usize| groups.get(k).map_or([0; 4], |g| g.0);
    let Some(&first) = order.first() else { return IRect::EMPTY };
    // on a locked layer with the preference on, a clear colour is opaque white (read)
    let white = s.white && keep_alpha;
    let whiten = |c: [u8; 4]| if white && c[3] == 0 { [255; 4] } else { c };
    let (rw, rh) = (x1 - x0, y1 - y0);
    let mut out = vec![whiten(colour(first)); rw * rh];
    if let Some(&second) = order.get(1) {
        let (p, q) = (colour(first), colour(second));
        // A the lighter: the less opaque, else the one of more luma
        let p_lighter = if p[3] != q[3] { p[3] < q[3] } else { luma(p) >= luma(q) };
        let (ia, ib) = if p_lighter { (first, second) } else { (second, first) };
        let (mut a, mut b) = (colour(ia), colour(ib));
        // a clear one takes the other's colour (only the opacity fades), or is white
        (a, b) = (whiten(a), whiten(b));
        if a[3] == 0 {
            a = [b[0], b[1], b[2], 0];
        }
        if b[3] == 0 {
            b = [a[0], a[1], a[2], 0];
        }
        let (gw, gh) = (gx1 - gx0, gy1 - gy0);
        let seeds = |k: usize| -> Vec<(usize, usize)> {
            groups.get(k).map_or_else(Vec::new, |g| g.1.iter().map(|&(x, y)| (x - gx0, y - gy0)).collect())
        };
        let (da, db) = (distances(gw, gh, &seeds(ia)), distances(gw, gh, &seeds(ib)));
        let t = table(s.graph);
        for y in y0..y1 {
            for x in x0..x1 {
                if !inside(x, y) {
                    continue;
                }
                let g = (y - gy0) * gw + (x - gx0);
                let ra = da.get(g).copied().unwrap_or(0.0).sqrt();
                let rb = db.get(g).copied().unwrap_or(0.0).sqrt();
                let sum = ra + rb;
                let u = if sum > 0.0 { rb / sum } else { 0.5 };
                let wa = share(&t, u);
                let wb = 65536 - wa;
                let mix = |p: u8, q: u8| ((u32::from(p) * wa + u32::from(q) * wb) >> 16) as u8;
                if let Some(o) = out.get_mut((y - y0) * rw + (x - x0)) {
                    *o = [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2]), mix(a[3], b[3])];
                }
            }
        }
    }
    // the area's pixels replaced
    let mut changed = IRect::EMPTY;
    for y in y0..y1 {
        for x in x0..x1 {
            if !inside(x, y) {
                continue;
            }
            let Some(&(mut c)) = out.get((y - y0) * rw + (x - x0)) else { continue };
            let was = target.pixel(x as u32, y as u32);
            if keep_alpha {
                c[3] = was[3];
            }
            let px = stored(c);
            if px != was {
                target.set_pixel(x as u32, y as u32, px);
                changed = changed.union(IRect::new(x as i32, y as i32, x as i32 + 1, y as i32 + 1));
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `w` × `h` layer painted by `f` (straight colours).
    fn layer(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Raster {
        let mut r = Raster::new(w, h);
        for y in 0..h {
            for x in 0..w {
                r.set_pixel(x, y, stored(f(x, y)));
            }
        }
        r
    }

    /// The mask of the cells strictly inside a box (its rim the edge).
    fn inner(w: u32, h: u32, b: (u32, u32, u32, u32)) -> Vec<u8> {
        (0..h).flat_map(|y| (0..w).map(move |x| u8::from(x > b.0 && x < b.2 && y > b.1 && y < b.3) * 255)).collect()
    }

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    #[test]
    fn the_distance_transform_is_exact() {
        let d = distances(7, 5, &[(0, 0), (6, 4)]);
        assert_eq!(d[0], 0.0);
        assert_eq!(d[3], 9.0);
        assert_eq!(d[2 * 7 + 3], 13.0);
        assert_eq!(d[4 * 7 + 3], 9.0);
        assert!(distances(3, 3, &[]).iter().all(|v| *v >= 1e19));
    }

    #[test]
    fn two_edge_colours_mix_by_closeness_through_the_straight_line() {
        // a white field: its left side's edge red, its right side's blue (red more often, A the
        // lighter of the two by luma: red)
        let (w, h) = (21, 9);
        let mut src = layer(w, h, |x, _| match x {
            0 => RED,
            20 => BLUE,
            _ => [255, 255, 255, 255],
        });
        // the area: the white columns 1..20 (its edge columns 0 and 20 left and right; above and
        // below the layer's border, nothing)
        let mask: Vec<u8> = (0..h).flat_map(|_| (0..w).map(|x| u8::from(x > 0 && x < 20) * 255)).collect();
        let line = Curve::linear();
        let s = Freeform { black: 0, transparent: 0, graph: &line, drawing: [0; 3], white: false };
        let changed = fill(&mut src, &mask, (10, 4), &s, false);
        assert_eq!(changed, IRect::new(1, 0, 20, 9));
        // halfway: half and half; near the red edge mostly red
        let mid = straight(src.pixel(10, 4));
        assert_eq!(mid, [127, 0, 127, 255]);
        let near = straight(src.pixel(1, 4));
        // dA 1, dB 19: red's share 19/20
        assert_eq!(near[0], ((255u32 * ((0.95f64 * 65536.0) as u32)) >> 16) as u8);
        // the edge itself unchanged
        assert_eq!(straight(src.pixel(0, 4)), RED);
    }

    #[test]
    fn the_curve_black_and_clear_edges_follow_the_settings() {
        // a box with a black rim, a red patch on its left side and a clear right side
        let (w, h) = (16, 10);
        let paint = |x: u32, y: u32| {
            if x == 15 && y > 0 && y < 9 {
                [0, 0, 0, 0]
            } else if x == 0 && y > 1 && y < 8 {
                RED
            } else if x == 0 || y == 0 || x == 15 || y == 9 {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            }
        };
        let mask = inner(w, h, (0, 0, 15, 9));
        let line = Curve::linear();
        // black left out, clear left out: red alone, a flat red fill
        let mut a = layer(w, h, paint);
        let s = Freeform { black: LEAVE_OUT, transparent: LEAVE_OUT, graph: &line, drawing: [0, 255, 0], white: false };
        assert!(!fill(&mut a, &mask, (7, 4), &s, false).is_empty());
        assert_eq!(straight(a.pixel(12, 5)), RED);
        // black included (the most met): black and red, red the lighter
        let mut b = layer(w, h, paint);
        let s = Freeform { black: INCLUDE, ..s };
        fill(&mut b, &mask, (7, 4), &s, false);
        let near_red = straight(b.pixel(1, 4));
        let far = straight(b.pixel(13, 4));
        assert!(near_red[0] > 150 && near_red[3] == 255, "{near_red:?}");
        assert!(far[0] < near_red[0] / 2, "{far:?}");
        // black replaced by the drawing colour (green), clear included: green and clear, the
        // clear one the lighter, taking green's colour: the opacity fades towards the clear side
        let mut c = layer(w, h, paint);
        let s = Freeform { black: REPLACE, transparent: INCLUDE, ..s };
        fill(&mut c, &mask, (7, 4), &s, false);
        let right = straight(c.pixel(14, 4));
        let left = straight(c.pixel(2, 4));
        assert!(right[3] < left[3], "{right:?} {left:?}");
        assert_eq!(&left[..3], &[0, 255, 0]);
        // the curve held at 0 (the lighter's share none): the darker colour throughout
        let flat = Curve::new(&[(0.0, 0.0), (1.0, 0.0)]);
        let mut d = layer(w, h, paint);
        let s = Freeform { black: INCLUDE, transparent: LEAVE_OUT, graph: &flat, drawing: [0, 255, 0], white: false };
        fill(&mut d, &mask, (7, 4), &s, false);
        assert_eq!(straight(d.pixel(1, 4)), [0, 0, 0, 255]);
        // nothing kept: nothing changes
        let mut e = layer(w, h, |_, _| [0, 0, 0, 255]);
        let before = e.clone();
        let s = Freeform { black: LEAVE_OUT, transparent: LEAVE_OUT, graph: &line, drawing: [0; 3], white: false };
        assert!(fill(&mut e, &mask, (7, 4), &s, false).is_empty());
        assert_eq!(e, before);
    }

    #[test]
    fn a_locked_layer_keeps_its_opacity() {
        let (w, h) = (9, 5);
        let mut src = layer(w, h, |x, _| match x {
            0 => RED,
            8 => BLUE,
            _ => [255, 255, 255, 128],
        });
        let mask: Vec<u8> = (0..h).flat_map(|_| (0..w).map(|x| u8::from(x > 0 && x < 8) * 255)).collect();
        let line = Curve::linear();
        let s = Freeform { black: 0, transparent: 0, graph: &line, drawing: [0; 3], white: false };
        fill(&mut src, &mask, (4, 2), &s, true);
        assert_eq!(src.pixel(4, 2)[3], 128);
    }

    #[test]
    fn a_clear_edge_is_white_on_a_locked_layer_with_the_preference() {
        // read: with the layer's transparent pixels locked and the preference on, a clear edge
        // colour is opaque white; the opacity stays the layer's
        let (w, h) = (9, 5);
        let make = || {
            layer(w, h, |x, _| match x {
                0 => [0, 0, 0, 0],
                8 => RED,
                _ => [10, 20, 30, 200],
            })
        };
        let mask: Vec<u8> = (0..h).flat_map(|_| (0..w).map(|x| u8::from(x > 0 && x < 8) * 255)).collect();
        let line = Curve::linear();
        let s = Freeform { black: 0, transparent: INCLUDE, graph: &line, drawing: [0; 3], white: true };
        let mut on = make();
        fill(&mut on, &mask, (4, 2), &s, true);
        let near_clear = straight(on.pixel(1, 2));
        assert!(near_clear[1] > 200 && near_clear[2] > 200 && near_clear[3] == 200, "{near_clear:?}");
        // off, or the layer not locked: the clear edge lends the red its colour, nothing white
        let mut off = make();
        fill(&mut off, &mask, (4, 2), &Freeform { white: false, ..s }, true);
        assert!(straight(off.pixel(1, 2))[1] < 5, "{:?}", straight(off.pixel(1, 2)));
        let mut free = make();
        fill(&mut free, &mask, (4, 2), &s, false);
        assert!(straight(free.pixel(1, 2))[1] < 5 && free.pixel(1, 2)[3] < 60, "{:?}", free.pixel(1, 2));
    }
}
