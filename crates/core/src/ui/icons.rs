//! The interface's icons: shapes on a 24-unit grid (`icon_data.rs`, drawn by
//! `tools/icons/draw_icons.py`), turned here into an alpha mask at any size, so both apps show the
//! same pixels: each tints the mask with the icon's colour.

pub use super::icon_data::Icon;

// An icon crosses to the apps as its number in `Icon::ALL` (the table's order, the enum's own): there
// are more icons than the 256 cases a foreign enum may hold.
uniffi::custom_type!(Icon, u16, {
    lower: |icon| icon as u16,
    try_lift: |n| Icon::ALL.get(usize::from(n)).copied().ok_or_else(|| uniffi::deps::anyhow::anyhow!("no icon {n}")),
});

/// A shape's kind; its numbers (`v`) are, on the 24-unit grid:
/// - `Cap`: a line from (v0, v1) to (v2, v3), `r` each side, round ends;
/// - `Disc`: centre (v0, v1), radius `r`;
/// - `Ring`: centre (v0, v1), radius v2 to the middle of its line, `r` each side;
/// - `Arc`: centre (v0, v1), radius v2, from angle v3 to v4 (degrees, clockwise on the screen
///   from +x), `r` each side, round ends;
/// - `Poly`: a polygon's corners (x, y pairs), grown by `r` (its corners rounded);
/// - `Ramp`: a `Poly` (its corners from v6) whose ink fades along a line, from v2 of solid at
///   (v0, v1) to v5 at (v3, v4), as it is before and past them (a gradient's picture, or a part
///   shown dimmed when the two are the same).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Cap,
    Disc,
    Ring,
    Arc,
    Poly,
    Ramp,
}

/// One shape of an icon; a cut takes away from what was drawn before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Prim {
    pub kind: Kind,
    pub cut: bool,
    pub r: f32,
    pub v: &'static [f32],
}

/// The biggest mask made, pixels a side.
pub const MAX_ICON_PX: u32 = 512;

fn at(v: &[f32], i: usize) -> f32 {
    v.get(i).copied().unwrap_or(0.0)
}

fn segment_distance(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    segment_distance2(px, py, ax, ay, bx, by).sqrt()
}

/// [`segment_distance`] squared.
fn segment_distance2(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (cx, cy) = (ax + dx * t - px, ay + dy * t - py);
    cx * cx + cy * cy
}

/// The signed distance from (x, y) to the shape's edge (negative inside), grid units.
fn distance(p: &Prim, x: f32, y: f32) -> f32 {
    let v = p.v;
    match p.kind {
        Kind::Cap => segment_distance(x, y, at(v, 0), at(v, 1), at(v, 2), at(v, 3)) - p.r,
        Kind::Disc => ((x - at(v, 0)).powi(2) + (y - at(v, 1)).powi(2)).sqrt() - p.r,
        Kind::Ring => (((x - at(v, 0)).powi(2) + (y - at(v, 1)).powi(2)).sqrt() - at(v, 2)).abs() - p.r,
        Kind::Arc => {
            let (cx, cy, r) = (at(v, 0), at(v, 1), at(v, 2));
            let (a0, a1) = (at(v, 3).min(at(v, 4)), at(v, 3).max(at(v, 4)));
            let mut a = (y - cy).atan2(x - cx).to_degrees();
            // the point's angle brought into the arc's turn where it can be
            while a < a0 {
                a += 360.0;
            }
            while a > a0 + 360.0 {
                a -= 360.0;
            }
            let d = if a <= a1 {
                (((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r).abs()
            } else {
                let end = |deg: f32| {
                    let t = deg.to_radians();
                    ((x - cx - r * t.cos()).powi(2) + (y - cy - r * t.sin()).powi(2)).sqrt()
                };
                end(a0).min(end(a1))
            };
            d - p.r
        }
        Kind::Poly => polygon_distance(v, x, y) - p.r,
        Kind::Ramp => polygon_distance(v.get(6..).unwrap_or(&[]), x, y) - p.r,
    }
}

/// The signed distance from (x, y) to a polygon's edge (negative inside); its corners `v` as x, y
/// pairs.
fn polygon_distance(v: &[f32], x: f32, y: f32) -> f32 {
    let n = v.len() / 2;
    if n < 2 {
        return f32::INFINITY;
    }
    let mut best = f32::INFINITY;
    let mut inside = false;
    for i in 0..n {
        let j = (i + n - 1) % n;
        let (xi, yi, xj, yj) = (at(v, 2 * i), at(v, 2 * i + 1), at(v, 2 * j), at(v, 2 * j + 1));
        best = best.min(segment_distance2(x, y, xj, yj, xi, yi));
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
    }
    let best = best.sqrt();
    if inside { -best } else { best }
}

/// How much of its ink a shape lays at (x, y), 0..1: all of it but where a ramp fades.
fn shade(p: &Prim, x: f32, y: f32) -> f32 {
    if p.kind != Kind::Ramp {
        return 1.0;
    }
    let v = p.v;
    let (ax, ay, bx, by) = (at(v, 0), at(v, 1), at(v, 3), at(v, 4));
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((x - ax) * dx + (y - ay) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (at(v, 2) + (at(v, 5) - at(v, 2)) * t).clamp(0.0, 1.0)
}

/// The box a shape's ink stays in, grid units: left, top, right, bottom (an arc's: its whole ring's).
fn extent(p: &Prim) -> [f32; 4] {
    let v = p.v;
    let around = |reach: f32| [at(v, 0) - reach, at(v, 1) - reach, at(v, 0) + reach, at(v, 1) + reach];
    let corners = |v: &[f32]| {
        let mut b = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
        for c in v.as_chunks::<2>().0 {
            let (x, y) = (at(c, 0), at(c, 1));
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
        [b[0] - p.r, b[1] - p.r, b[2] + p.r, b[3] + p.r]
    };
    match p.kind {
        Kind::Disc => around(p.r),
        Kind::Ring | Kind::Arc => around(at(v, 2) + p.r),
        Kind::Cap => corners(v.get(..4).unwrap_or(&[])),
        Kind::Poly => corners(v),
        Kind::Ramp => corners(v.get(6..).unwrap_or(&[])),
    }
}

/// The pixels of a row or column `n` long, `px` grid units each and the grid starting `from` pixels in, whose
/// middles are at most half a pixel past `lo`..`hi`.
fn reached(lo: f32, hi: f32, from: f32, px: f32, n: u32) -> std::ops::Range<u32> {
    // (a pixel more each way: roundings)
    let first = (lo / px + from - 2.0).floor().clamp(0.0, n as f32) as u32;
    let end = (hi / px + from + 2.0).ceil().clamp(0.0, n as f32) as u32;
    first..end.max(first)
}

/// `shapes` as an alpha mask `width` x `height` pixels of `px` grid units, the grid starting (`ox`, `oy`)
/// pixels in. Each shape is measured only where its ink can reach: measured all over, a menu's pictures held
/// a slow phone's interface for a third of a second.
fn raster(shapes: &[Prim], [width, height]: [u32; 2], (ox, oy): (f32, f32), px: f32) -> Vec<u8> {
    let mut ink = vec![0.0f32; (width * height) as usize];
    for p in shapes {
        let [l, t, r, b] = extent(p);
        let across = reached(l, r, ox, px, width);
        for j in reached(t, b, oy, px, height) {
            let y = (j as f32 + 0.5 - oy) * px;
            let row = (j * width) as usize;
            let of = row + across.start as usize..row + across.end as usize;
            for (i, c) in across.clone().zip(ink.get_mut(of).unwrap_or_default()) {
                let x = (i as f32 + 0.5 - ox) * px;
                *c = laid(*c, p, x, y, px);
            }
        }
    }
    ink.into_iter().map(|c| (c * 255.0).round() as u8).collect()
}

/// How much of a pixel (one pixel `px` grid units across) at (x, y) is covered, 0..1, once `p` is drawn on or
/// cut out of the `c` covered before it.
fn laid(c: f32, p: &Prim, x: f32, y: f32, px: f32) -> f32 {
    let a = (0.5 - distance(p, x, y) / px).clamp(0.0, 1.0) * shade(p, x, y);
    if p.cut { c.min(1.0 - a) } else { c.max(a) }
}

/// `icon` as an alpha mask `size` × `size` pixels, row by row (0 clear, 255 solid), for an app to
/// tint with the colour a frame gives it.
#[uniffi::export]
pub fn icon_mask(icon: Icon, size: u32) -> Vec<u8> {
    mask(icon, size)
}

/// `icon` as an alpha mask `size` × `size` pixels, row by row (0 clear, 255 solid).
pub fn mask(icon: Icon, size: u32) -> Vec<u8> {
    let size = size.clamp(1, MAX_ICON_PX);
    raster(super::icon_data::shapes(icon), [size, size], (0.0, 0.0), 24.0 / size as f32)
}

/// An icon's mask for an app that sets its pictures on whole pixels: `width` x `height` pixels,
/// row by row (0 clear, 255 solid).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PlacedMask {
    pub width: u32,
    pub height: u32,
    pub alpha: Vec<u8>,
}

/// `icon` drawn `size8` eighths of a pixel square, from (`fx`, `fy`) eighths of a pixel in from the
/// mask's top left (0..=8 each): the app sets the mask's top left on the whole pixel at or before
/// where the frame puts the icon's square and the drawing lands where the frame puts it, to an
/// eighth of a pixel (a mask cut to whole pixels from there would stand up to a pixel and a half
/// up and left of it, and a pixel small).
#[uniffi::export]
pub fn icon_mask_placed(icon: Icon, size8: u32, fx: u32, fy: u32) -> PlacedMask {
    let side = size8.clamp(8, MAX_ICON_PX * 8) as f32 / 8.0;
    let (ox, oy) = (fx.min(8) as f32 / 8.0, fy.min(8) as f32 / 8.0);
    let (width, height) =
        (((ox + side).ceil() as u32).min(MAX_ICON_PX + 1), ((oy + side).ceil() as u32).min(MAX_ICON_PX + 1));
    let alpha = raster(super::icon_data::shapes(icon), [width, height], (ox, oy), 24.0 / side);
    PlacedMask { width, height, alpha }
}

/// Where `icon`'s ink sits on its 24-unit grid: left, top, right, bottom (its shapes' extent).
pub fn ink_box(icon: Icon) -> [f32; 4] {
    let m = mask(icon, 96);
    let (mut l, mut t, mut r, mut b) = (96u32, 96u32, 0u32, 0u32);
    for (k, a) in m.iter().enumerate() {
        if *a > 64 {
            let (x, y) = (k as u32 % 96, k as u32 / 96);
            (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
        }
    }
    let s = 24.0 / 96.0;
    [l as f32 * s, t as f32 * s, r as f32 * s, b as f32 * s]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much of a pixel (one pixel `px` grid units across) at (x, y) all of `shapes` cover, 0..1.
    fn coverage(shapes: &[Prim], x: f32, y: f32, px: f32) -> f32 {
        shapes.iter().fold(0.0, |c, p| laid(c, p, x, y, px))
    }

    #[test]
    fn a_picture_is_measured_only_where_its_ink_is_and_comes_out_the_same() {
        // the pixels measured, of all there are for every shape
        let (mut measured, mut all) = (0u64, 0u64);
        for icon in Icon::ALL {
            let shapes = super::super::icon_data::shapes(icon);
            for (size8, fx, fy) in [(8 * 34, 3, 6), (8 * 13 + 5, 0, 1)] {
                let m = icon_mask_placed(icon, size8, fx, fy);
                let (ox, oy, px) = (fx as f32 / 8.0, fy as f32 / 8.0, 24.0 / (size8 as f32 / 8.0));
                // every shape measured at every pixel, as it once was
                for (k, got) in m.alpha.iter().enumerate() {
                    let (i, j) = (k as u32 % m.width, k as u32 / m.width);
                    let (x, y) = ((i as f32 + 0.5 - ox) * px, (j as f32 + 0.5 - oy) * px);
                    let c = coverage(shapes, x, y, px);
                    assert_eq!(*got, (c * 255.0).round() as u8, "{icon:?} at {size8} eighths, pixel {i}, {j}");
                }
                for p in shapes {
                    let [l, t, r, b] = extent(p);
                    let (w, h) = (reached(l, r, ox, px, m.width).len(), reached(t, b, oy, px, m.height).len());
                    measured += (w * h) as u64;
                    all += u64::from(m.width * m.height);
                }
            }
        }
        println!("measured {measured} of {all}");
        assert!(measured * 2 < all, "{measured} of {all}");
    }

    #[test]
    fn every_icon_crosses_to_the_apps_as_its_place_in_the_table_and_back() {
        // more than 256 icons, so the apps get each as a number: its place in `Icon::ALL`
        use uniffi::{Lift, Lower};
        assert!(Icon::ALL.len() > 256 && Icon::ALL.len() <= usize::from(u16::MAX));
        for (i, icon) in Icon::ALL.iter().enumerate() {
            assert_eq!(*icon as usize, i, "{icon:?}");
            let n = <Icon as Lower<crate::UniFfiTag>>::lower(*icon);
            assert_eq!(usize::from(n), i);
            assert_eq!(<Icon as Lift<crate::UniFfiTag>>::try_lift(n).ok(), Some(*icon));
        }
        let past = u16::try_from(Icon::ALL.len()).unwrap_or(u16::MAX);
        assert!(<Icon as Lift<crate::UniFfiTag>>::try_lift(past).is_err(), "a number past the table");
    }

    #[test]
    fn every_icon_draws_something_inside_its_live_area() {
        // three pictures measured across nearly the whole of their square: the grass and the hatching
        // of the sub tool groups, Brush Size's two rings
        const BIG: [Icon; 3] = [Icon::GroupBackground, Icon::GroupHatching, Icon::TabBrushSize];
        for icon in Icon::ALL {
            let [l, t, r, b] = ink_box(icon);
            assert!(r > l && b > t, "{icon:?} is empty");
            // the drawing keeps within the grid's live area (2..22), a burst's rays or a corner's
            // badge a unit past it at most (further and it looks bigger than the rest and off its
            // slot's middle)
            let edge = if BIG.contains(&icon) { 0.5 } else { 1.0 };
            assert!(l >= edge && t >= edge && r <= 24.0 - edge && b <= 24.0 - edge, "{icon:?} spills: {l} {t} {r} {b}");
            // and is big enough to read: at least 8 units across one way
            assert!((r - l).max(b - t) >= 8.0, "{icon:?} too small: {l} {t} {r} {b}");
        }
    }

    #[test]
    fn the_tool_icons_fill_the_measured_square_and_are_as_solid_as_measured() {
        // measured at 150 %: the tool palette's icons drawn 36.45 px a 24-unit square in 1.5 px lines,
        // each one's ink as long on its longer side as its capture's (most 27 px, the sparkles' thin points with it; the gradient's square
        // 24, the ruler's and the hand's 25; ours were all 27, the gradient's square
        // 3 px too big), and each as solid as its measured picture: the share of the square its
        // capture inks (solid where it is solid: the eraser's block, the hand, the set square, the
        // letter's heavy strokes; ours were outlines, about half as much)
        let tools = [
            (Icon::ToolDownloads, 0.140, 27.0),
            (Icon::ToolPen, 0.157, 28.0),
            (Icon::ToolPencil, 0.151, 28.0),
            (Icon::ToolBrush, 0.147, 27.0),
            (Icon::ToolEraser, 0.225, 26.0),
            (Icon::ToolAirbrush, 0.170, 28.0),
            (Icon::ToolDecoration, 0.087, 27.0),
            (Icon::ToolBlend, 0.206, 27.0),
            (Icon::ToolLiquify, 0.214, 27.0),
            (Icon::ToolSelection, 0.102, 27.0),
            (Icon::ToolAutoSelect, 0.128, 27.0),
            (Icon::ToolFill, 0.280, 28.0),
            (Icon::ToolGradient, 0.262, 24.0),
            (Icon::ToolOperation, 0.156, 27.0),
            (Icon::ToolFigure, 0.059, 27.0),
            (Icon::ToolText, 0.175, 27.0),
            (Icon::ToolBalloon, 0.089, 27.0),
            (Icon::ToolRuler, 0.202, 25.0),
            (Icon::ToolCorrectLine, 0.175, 26.0),
            (Icon::ToolMove, 0.227, 25.0),
            (Icon::ToolEyedropper, 0.122, 27.0),
        ];
        let px = crate::ui::layout::ICON * crate::ui::draw::GLYPH_SCALE * 1.5 / 24.0;
        let mut off = Vec::new();
        for (icon, measured, side_px) in tools {
            let [l, t, r, b] = ink_box(icon);
            let side = (r - l).max(b - t) * px;
            let m = mask(icon, 36);
            let inked = m.iter().filter(|a| **a > 128).count() as f32 / m.len() as f32;
            if (side - side_px).abs() > 2.0 || (inked - measured).abs() > 0.04 {
                off.push(format!("{icon:?}: {side} px for {side_px}, {inked:.3} inked for {measured}"));
            }
        }
        assert!(off.is_empty(), "{off:#?}");
        // the palette's first slot (downloads) shows its own picture, a ring round an arrow (ours
        // showed the command bar's save tray)
        assert_eq!(crate::ui::palettes::SLOTS[0].icon, Icon::ToolDownloads);
    }

    #[test]
    fn the_tool_icons_fitted_to_both_captures_are_as_solid_as_measured_within_a_hair() {
        // the tool icons redrawn after the tool palette's capture and the phone's larger pictures of
        // the same (the pencil's heart-cut end, the brush's two teeth and leaning oval, the blend's
        // high dip, the lasso's wider loop, the bucket a turned box, the gradient's smaller square,
        // the box and pointer, the balloon's open tail, the control point's longer pointer, the
        // dropper's level colour, the pen's shoulders, the eraser's longer end, the wand's fuller
        // star): each within 0.015 of its capture's share of the square (the bucket and the control
        // point had 0.035 too little ink, the wand 0.02)
        let tools = [
            (Icon::ToolPen, 0.157),
            (Icon::ToolPencil, 0.151),
            (Icon::ToolBrush, 0.147),
            (Icon::ToolEraser, 0.225),
            (Icon::ToolAutoSelect, 0.128),
            (Icon::ToolBlend, 0.206),
            (Icon::ToolSelection, 0.102),
            (Icon::ToolFill, 0.280),
            (Icon::ToolGradient, 0.262),
            (Icon::ToolOperation, 0.156),
            (Icon::ToolBalloon, 0.089),
            (Icon::ToolCorrectLine, 0.175),
            (Icon::ToolEyedropper, 0.122),
        ];
        let mut off = Vec::new();
        for (icon, measured) in tools {
            let m = mask(icon, 36);
            let inked = m.iter().filter(|a| **a > 128).count() as f32 / m.len() as f32;
            if (inked - measured).abs() > 0.015 {
                off.push(format!("{icon:?}: {inked:.3} inked for {measured}"));
            }
        }
        assert!(off.is_empty(), "{off:#?}");
    }

    #[test]
    fn the_command_bars_own_icons_are_thin_outlines_of_the_measured_size() {
        // measured: the command bar's icons drawn like the tool palette's (about 27 px of ink in
        // 1.5 px lines at 150 %, 17.8 units); ours: touch gestures a finger drawing on a screen,
        // clear a burst of dashes, the phone with a grid of keys, support a balloon's outline with
        // a question mark, the bar's settings a window with a wrench
        for icon in [Icon::Touch, Icon::Clear, Icon::Phone, Icon::Support, Icon::BarSettings] {
            let [l, t, r, b] = ink_box(icon);
            let side = (r - l).max(b - t);
            assert!((16.5..=20.25).contains(&side), "{icon:?}: {side} units");
            let m = mask(icon, 36);
            let inked = m.iter().filter(|a| **a > 128).count() as f32 / m.len() as f32;
            assert!(inked < 0.3, "{icon:?} {inked}");
        }
        // the support button's balloon is an outline, unlike the dialogs' solid question mark
        let solid = |icon: Icon| mask(icon, 36).iter().filter(|a| **a > 128).count();
        assert!(solid(Icon::Support) * 2 < solid(Icon::Question));
    }

    /// Whether `icon`'s arrow turns anticlockwise on the screen: the gap found in its ring (the
    /// circle of its longest arc), then the arrowhead's ink off the ring beside one end of the gap.
    fn turns_anticlockwise(icon: Icon) -> bool {
        let shapes = super::super::icon_data::shapes(icon);
        let span = |p: &&Prim| (at(p.v, 4) - at(p.v, 3)).abs();
        let ring = shapes
            .iter()
            .filter(|p| p.kind == Kind::Arc && !p.cut)
            .max_by(|a, b| span(a).total_cmp(&span(b)))
            .expect("an arc");
        let (cx, cy, r) = (at(ring.v, 0), at(ring.v, 1), at(ring.v, 2));
        let n = 96usize;
        let m = mask(icon, n as u32);
        let inked = |deg: i32, d: f32| {
            let t = (deg as f32).to_radians();
            let (x, y) = (((cx + (r + d) * t.cos()) * 4.0).floor(), ((cy + (r + d) * t.sin()) * 4.0).floor());
            x >= 0.0 && y >= 0.0 && (x as usize) < n && (y as usize) < n && m[y as usize * n + x as usize] > 128
        };
        let on: Vec<bool> = (0..360).map(|t| [-0.4, 0.0, 0.4].iter().any(|d| inked(t, *d))).collect();
        // the longest run of angles off the ring, round the circle
        let (mut gap, mut g0) = (0usize, 0usize);
        for s in 0..360usize {
            if on[s] || !on[(s + 359) % 360] {
                continue;
            }
            let k = (0..360usize).take_while(|k| !on[(s + k) % 360]).count();
            if k > gap {
                (gap, g0) = (k, s);
            }
        }
        let (g0, g1) = (g0 as i32, ((g0 + gap + 359) % 360) as i32);
        let off = |t0: i32, t1: i32| {
            (t0..t1)
                .map(|t| [1.4, 2.0, 2.6, 3.2, -1.4, -2.0, -2.6, -3.2].iter().filter(|d| inked(t, **d)).count())
                .sum::<usize>()
        };
        // angles grow clockwise: an arrow whose head is past the gap's far end came to it anticlockwise
        off(g1 + 1, g1 + 46) > off(g0 - 45, g0)
    }

    #[test]
    fn the_turning_arrows_turn_the_way_their_buttons_turn() {
        // Rotate left turns the view anticlockwise and Rotate right clockwise (the navigator's and
        // the Sub View's buttons, the Rotate sub tool; ours turned the other way, both)
        assert!(turns_anticlockwise(Icon::RotateLeft), "Rotate left");
        assert!(!turns_anticlockwise(Icon::RotateRight), "Rotate right");
    }

    #[test]
    fn the_tool_group_foots_pictures_are_a_box_taking_an_arrow_two_boxes_and_a_bin_with_three_lines() {
        // measured (the tablet's tool group foot, lit): add from downloads an arrow down into a
        // round-cornered box through a gap in its top, copy two round-cornered boxes with a plus in
        // the front one, delete a bin with three lines down it (ours were a tray, a page with a plus
        // and a bin with two lines); 2 px a unit
        let inked = |icon: Icon, x: f32, y: f32| mask(icon, 48)[(y * 2.0) as usize * 48 + (x * 2.0) as usize] > 128;
        let runs = |icon: Icon, y: f32| {
            let m = mask(icon, 48);
            let row = &m[(y * 2.0) as usize * 48..][..48];
            row.windows(2).filter(|w| w[0] <= 128 && w[1] > 128).count() + usize::from(row[0] > 128)
        };
        // the bin's two sides and its three lines across its middle
        assert_eq!(runs(Icon::Delete, 13.0), 5);
        // the box's top either side of the gap, and the arrow's shaft in it
        assert_eq!(runs(Icon::DownloadTray, 8.0), 3);
        // the back box's top stopping short of the front box's right, its corner round
        assert!(inked(Icon::Duplicate, 9.0, 4.0) && !inked(Icon::Duplicate, 20.0, 4.0));
        // the front box's top edge, its round corner (the back box cut away round it) and the plus
        assert!(inked(Icon::Duplicate, 16.0, 7.6) && !inked(Icon::Duplicate, 9.5, 9.5));
        assert!(inked(Icon::Duplicate, 13.9, 13.9) && !inked(Icon::Duplicate, 11.5, 11.5));
    }

    #[test]
    fn the_tablet_foots_own_pictures_draw_heavier_lines_than_the_command_bar_and_an_open_arrow_head() {
        // measured (the tablet's tool group foot, `1016`, 1.97 px a unit there): its pictures' lines
        // about 2.5 px (1.27 units), the bin's three inner lines about 1.3 px, the arrow's head an
        // open V; the layer palette's bin, drawn at 16 units and
        // not 14, keeps its lines an interface unit thick (1.11 of the grid's)
        let n = 96usize;
        let width = |icon: Icon, y: f32, x0: usize, x1: usize| {
            let m = mask(icon, n as u32);
            let row = (y * 4.0) as usize * n;
            (x0 * 4..x1 * 4).map(|x| f32::from(m[row + x])).sum::<f32>() / 255.0 / 4.0
        };
        // the bin's, the download box's and the back box's left sides
        for (icon, y, x0, x1) in
            [(Icon::FootDelete, 13.0, 4, 8), (Icon::FootDownload, 13.0, 2, 7), (Icon::FootDuplicate, 10.0, 2, 6)]
        {
            let w = width(icon, y, x0, x1);
            assert!((w - 1.27).abs() < 0.08, "{icon:?}: {w} units");
        }
        let inner = width(Icon::FootDelete, 13.0, 11, 13);
        assert!((0.55..0.8).contains(&inner), "the bin's middle line {inner} units");
        let bar = width(Icon::Delete, 13.0, 4, 8);
        assert!((bar - 1.11).abs() < 0.08, "the layer palette's bin {bar} units");
        // the head: two lines meeting at the shaft's foot, clear between them (ours was solid)
        let inked = |icon: Icon, x: f32, y: f32| mask(icon, 48)[(y * 2.0) as usize * 48 + (x * 2.0) as usize] > 128;
        assert!(inked(Icon::FootDownload, 10.5, 13.0) && inked(Icon::FootDownload, 13.5, 13.0));
        assert!(!inked(Icon::FootDownload, 10.75, 12.25) && !inked(Icon::FootDownload, 13.25, 12.25));
        // the desktop's is open too (measured on its tool group foot and colour set field), in its
        // lighter line
        assert!(!inked(Icon::DownloadTray, 10.75, 12.25) && inked(Icon::DownloadTray, 10.45, 13.2));
        // as wide and tall as measured: download 33 x 32 px, copy 35 x 35, bin 30 x 35 (its lid's ends
        // half pixels: 553.5-583.5)
        for (icon, w, h) in
            [(Icon::FootDownload, 33.0, 32.0), (Icon::FootDuplicate, 35.0, 35.0), (Icon::FootDelete, 30.0, 35.0)]
        {
            let [l, t, r, b] = ink_box(icon);
            let px = 14.0 * crate::ui::draw::GLYPH_SCALE * 2.5 / 24.0;
            assert!(((r - l) * px - w).abs() < 1.5 && ((b - t) * px - h).abs() < 1.5, "{icon:?}: {l} {t} {r} {b}");
        }
    }

    /// `icon`'s ink at (x, y) on its grid, 0..=255 (drawn 4 pixels a unit).
    fn ink_at(icon: Icon, x: f32, y: f32) -> u8 {
        mask(icon, 96)[(y * 4.0) as usize * 96 + (x * 4.0) as usize]
    }

    #[test]
    fn the_gradient_tools_square_fades_smoothly_and_the_fill_tools_bucket_holds_solid_paint() {
        // measured on the tool palette: the gradient a rounded square in a light line, its inside a
        // smooth fade from light at the lower left to the palette's own grey at the upper right (ours
        // were bars in a frame); the fill a bucket stood on its corner, its upper half an outline, its
        // lower half solid paint running out over its left corner (ours an outlined bucket and a drop)
        let fade: Vec<u8> =
            (0..=8).map(|k| ink_at(Icon::ToolGradient, 7.5 + k as f32 * 1.25, 16.5 - k as f32 * 1.25)).collect();
        assert!(fade.windows(2).all(|w| w[0] > w[1]), "a fade lighter to the lower left: {fade:?}");
        assert!(fade[0] > 200 && fade[8] < 16 && (80..170).contains(&fade[4]), "{fade:?}");
        // its rim solid all round
        for (x, y) in [(4.5, 12.0), (19.3, 12.0), (12.0, 4.8), (12.0, 19.6)] {
            assert!(ink_at(Icon::ToolGradient, x, y) > 200, "rim at {x} {y}");
        }
        // the bucket: clear above the paint inside its outline, solid paint under it, the paint
        // hanging from its left corner with a notch between it and the bucket's side
        assert!(ink_at(Icon::ToolFill, 12.9, 6.5) < 30 && ink_at(Icon::ToolFill, 12.2, 4.4) > 200);
        assert!(ink_at(Icon::ToolFill, 12.9, 12.0) == 255 && ink_at(Icon::ToolFill, 17.0, 11.0) == 255);
        assert!(ink_at(Icon::ToolFill, 5.6, 16.0) == 255 && ink_at(Icon::ToolFill, 7.5, 17.0) < 30);
    }

    #[test]
    fn the_icons_redrawn_after_their_measured_pictures_show_their_parts() {
        let inked = |icon: Icon, x: f32, y: f32| ink_at(icon, x, y) > 128;
        // the correct line tool: a control point's solid square, its two lines along the top and down
        // the left, a pointer's solid head at its lower right (ours was a curve with a square on it)
        assert!(inked(Icon::ToolCorrectLine, 5.5, 5.5) && inked(Icon::ToolCorrectLine, 19.0, 6.1));
        assert!(inked(Icon::ToolCorrectLine, 6.1, 19.0) && inked(Icon::ToolCorrectLine, 14.5, 14.5));
        assert!(!inked(Icon::ToolCorrectLine, 9.0, 9.0), "a gap between the point and the pointer");
        // touch gestures: a screen's outline at the lower left, a solid hand from the upper right
        // over its corner, its finger down to the screen's middle, a gap under the next knuckle where
        // the screen's right edge starts, a curl from the fingertip round to the left (measured on the
        // command bar; ours was a fingertip's drop with a short curl)
        assert!(inked(Icon::Touch, 3.0, 16.0) && inked(Icon::Touch, 16.0, 5.0) && inked(Icon::Touch, 12.0, 11.0));
        assert!(!inked(Icon::Touch, 17.0, 12.0) && inked(Icon::Touch, 17.0, 15.0));
        assert!(inked(Icon::Touch, 5.0, 15.0) && !inked(Icon::Touch, 7.0, 15.0));
        // the download tray as measured on the desktop: the box about 16.3 units wide and 15 tall
        // (its top either side of the gap at 6), the shaft over it
        let [l, _, r, b] = ink_box(Icon::DownloadTray);
        assert!((r - l - 16.3).abs() < 0.6 && (b - 5.4 - 15.0).abs() < 0.6, "{l} {r} {b}");
        assert!(inked(Icon::DownloadTray, 6.5, 6.0) && !inked(Icon::DownloadTray, 10.5, 6.0));
        assert!(inked(Icon::DownloadTray, 12.0, 6.0) && inked(Icon::DownloadTray, 12.0, 4.0));
    }

    #[test]
    fn the_export_pictures_are_two_pages_each_with_its_kinds_own_letters() {
        // measured: an export's picture is two pages one behind the other, their lower left corners
        // folded, the kind's letters across the front one and out over its right side, which stops
        // above and under them (ours were a page with a mark and an arrow leaving it)
        let exports = [
            Icon::ExportCraft,
            Icon::ExportClip,
            Icon::ExportBmp,
            Icon::ExportJpeg,
            Icon::ExportPng,
            Icon::ExportTiff,
            Icon::ExportTga,
            Icon::ExportWebp,
            Icon::ExportPsb,
            Icon::ExportPsd,
            Icon::ExportPdf,
        ];
        for (k, icon) in exports.into_iter().enumerate() {
            let across = if icon == Icon::ExportWebp { 1.0 } else { 0.0 };
            // the back page's side and top, the front one's foot, the folded corner
            for (x, y) in [(4.6, 12.0), (9.0, 3.6), (14.0, 20.4), (8.6, 18.2)] {
                assert!(ink_at(icon, x - across, y) > 200, "{icon:?} at {x} {y}");
            }
            // clear above the letters and under them
            for (x, y) in [(12.0, 7.0), (14.5, 17.0)] {
                assert!(ink_at(icon, x, y) < 30, "{icon:?} at {x} {y}");
            }
            for other in &exports[..k] {
                assert!(mask(icon, 96) != mask(*other, 96), "{icon:?} and {other:?} alike");
            }
        }
    }

    #[test]
    fn the_palettes_tab_icons_are_whole_pictures_as_big_as_the_front_tabs() {
        // measured: the front tab's picture 21 to 23 px on its longer side at 150 % (drawn 28.35 px a
        // 24-unit square), the tabs' a little over three quarters of the same picture elsewhere; a tab
        // behind the front one shows as much of its picture as its face holds (ours were squeezed to
        // end on that face: a film on its side, three bars cut short)
        for icon in [
            Icon::TabLayer,
            Icon::TabLayerProperty,
            Icon::TabColourHistory,
            Icon::TabColourSlider,
            Icon::TabHistory,
            Icon::TabColourSet,
            Icon::TabColourWheel,
        ] {
            let [l, t, r, b] = ink_box(icon);
            let px = (r - l).max(b - t) * 28.35 / 24.0;
            assert!((19.5..=24.5).contains(&px), "{icon:?}: {px} px");
            assert!(
                ((t + b) / 2.0 - 12.0).abs() < 0.5 && ((l + r) / 2.0 - 12.0).abs() < 0.5,
                "{icon:?} off its middle"
            );
        }
        // Color History's film stands upright, as wide as tall (ours lay on its side)
        let [l, t, r, b] = ink_box(Icon::TabColourHistory);
        assert!(((r - l) - (b - t)).abs() < 0.6, "{l} {t} {r} {b}");
    }

    #[test]
    fn a_ramp_fades_its_ink_along_its_line() {
        // the ramp shape: a polygon whose ink goes from one share at a point to another at a second
        // point, and stays so before and past them
        let ramp = [Prim {
            kind: Kind::Ramp,
            cut: false,
            r: 0.0,
            v: &[4.0, 12.0, 1.0, 20.0, 12.0, 0.0, 2.0, 2.0, 22.0, 2.0, 22.0, 22.0, 2.0, 22.0],
        }];
        let at = |x: f32| coverage(&ramp, x, 12.0, 0.25);
        assert!((at(3.0) - 1.0).abs() < 1e-6 && (at(12.0) - 0.5).abs() < 1e-3 && at(21.0) < 1e-6);
        // outside its polygon, nothing
        assert!(coverage(&ramp, 23.0, 12.0, 0.25) < 1e-6);
        // the same share at both ends: a part dimmed evenly
        let dim = [Prim {
            kind: Kind::Ramp,
            cut: false,
            r: 0.0,
            v: &[0.0, 0.0, 0.5, 1.0, 0.0, 0.5, 2.0, 2.0, 22.0, 2.0, 22.0, 22.0, 2.0, 22.0],
        }];
        assert!(
            (coverage(&dim, 5.0, 9.0, 0.25) - 0.5).abs() < 1e-6
                && (coverage(&dim, 18.0, 15.0, 0.25) - 0.5).abs() < 1e-6
        );
    }

    /// How a probe of an icon's picture should read.
    #[derive(Clone, Copy, Debug)]
    enum Ink {
        /// Inked: a part of the picture.
        On,
        /// Clear: a hole, a gap or the space round a part.
        Off,
        /// Laid at a share of the ink: a part shown dimmed or a fade.
        Dim,
    }
    use Ink::{Dim, Off, On};

    /// Icons, each with points on its grid and how they should read.
    type Probes = [(Icon, &'static [(f32, f32, Ink)])];

    #[test]
    fn the_palettes_icons_redrawn_after_the_captures_show_each_part() {
        // the tool palette's, navigator's, layer palette's and palette tabs' icons redrawn after the
        // captures (at 150 %): points on each of their parts and in their gaps, on the 24-unit grid
        // (ours were other ideas or other shapes: outlines where the pictures are solid, the turning
        // arrows open at the wrong corner, a clock for the history's lines, a tray in the first slot);
        // the tool palette's, the touch gestures', the draft layer's and the colour set's add icons
        // fitted again to those captures and the phone's larger ones (the pencil's end a heart's
        // top, the brush's two teeth, the blend's dip higher, the lasso's loop wider, the dimmed disc,
        // the level colour in the dropper; ours were a pixel or two off each); the flips an outlined
        // and a solid triangle either side of a solid line (ours the other way round, the line dashed)
        // (one icon a line: left out of rustfmt)
        #[rustfmt::skip]
        let probes: &Probes = &[
            (Icon::ToolDownloads, &[(12.0, 3.6, On), (3.6, 12.0, On), (20.4, 12.0, On), (12.0, 9.5, On), (12.0, 14.0, On), (7.0, 12.0, Off), (12.0, 5.6, Off)]),
            (Icon::ToolEyedropper, &[(19.0, 5.0, On), (12.5, 7.0, On), (8.75, 12.0, On), (10.5, 12.0, Off), (5.5, 17.0, Dim), (6.5, 15.5, Off), (6.5, 16.5, Dim), (8.0, 17.0, Dim)]),
            (Icon::ToolPen, &[(16.5, 6.0, On), (10.5, 12.5, On), (7.25, 10.0, On), (13.75, 16.5, On), (14.75, 8.25, Off), (8.0, 12.5, Off), (4.0, 19.5, On)]),
            (Icon::ToolPencil, &[(16.0, 6.0, On), (12.0, 9.5, Off), (13.5, 10.5, On), (15.5, 11.0, Off), (4.5, 19.0, On), (9.0, 13.5, Off)]),
            (Icon::ToolBrush, &[(17.0, 5.5, On), (12.0, 10.5, Off), (8.0, 10.0, On), (6.0, 17.5, On), (10.0, 16.0, On), (9.0, 15.0, Off), (12.0, 16.0, Off), (5.0, 13.0, Off)]),
            (Icon::ToolEraser, &[(14.0, 9.0, On), (7.0, 13.5, Off), (7.5, 16.5, Off), (5.5, 16.5, On), (14.0, 20.0, On)]),
            (Icon::ToolAirbrush, &[(14.0, 13.0, On), (14.0, 18.5, Off), (14.0, 20.7, On), (14.5, 7.5, On), (6.4, 4.75, On), (5.1, 4.1, Off)]),
            (Icon::ToolDecoration, &[(10.1, 9.9, On), (10.1, 5.0, On), (13.5, 6.5, Off), (16.9, 16.75, On), (14.9, 14.75, Off)]),
            (Icon::ToolBlend, &[(5.5, 15.3, On), (12.0, 15.3, Dim), (17.5, 15.3, Off), (20.4, 15.3, On), (12.0, 9.0, Off), (12.0, 11.0, On), (12.0, 12.25, Dim)]),
            (Icon::ToolLiquify, &[(17.55, 12.0, On), (8.6, 12.0, On), (12.55, 12.0, Off), (12.0, 15.6, On)]),
            (Icon::ToolSelection, &[(12.0, 3.5, On), (4.5, 11.5, On), (9.5, 16.0, Off), (7.5, 16.0, On), (20.0, 11.0, On), (19.5, 13.0, Off), (18.75, 14.0, On), (5.0, 20.0, On), (17.0, 5.5, Off)]),
            (Icon::ToolAutoSelect, &[(14.0, 9.75, On), (14.0, 5.0, On), (16.25, 11.0, On), (11.5, 5.0, Off), (4.75, 18.5, On)]),
            (Icon::ToolOperation, &[(17.0, 16.0, On), (5.0, 10.0, On), (10.75, 6.5, Dim), (10.75, 14.0, On), (17.0, 9.5, On), (14.0, 14.5, Off), (8.0, 6.75, Off)]),
            (Icon::ToolText, &[(12.0, 15.85, On), (12.0, 11.0, Off), (12.0, 3.8, On), (5.3, 20.3, On), (12.0, 19.5, Off)]),
            (Icon::ToolBalloon, &[(12.0, 4.1, On), (12.0, 10.5, Off), (5.8, 18.8, On), (9.0, 17.6, Off)]),
            (Icon::ToolRuler, &[(4.5, 12.0, On), (8.0, 8.0, Off), (12.0, 4.5, On), (14.5, 8.5, On)]),
            (Icon::ToolMove, &[(12.0, 16.0, On), (10.55, 6.5, Off), (12.3, 5.0, On), (5.6, 12.2, On)]),
            (Icon::Fit, &[(5.0, 12.0, On), (7.75, 7.75, On), (16.0, 16.0, On), (6.5, 7.0, Off), (12.0, 6.5, Off), (12.0, 12.0, On)]),
            (Icon::FitNavigator, &[(8.0, 3.8, On), (20.25, 16.0, On), (17.0, 6.5, Off), (6.3, 6.3, On), (17.7, 17.7, On), (12.0, 12.0, On)]),
            (Icon::ZoomIn, &[(3.5, 12.0, On), (2.25, 12.0, Off), (12.0, 4.0, Off), (16.5, 12.0, On)]),
            (Icon::ZoomOut, &[(3.5, 12.0, On), (2.25, 12.0, Off), (12.0, 4.0, Off), (16.5, 12.0, On)]),
            (Icon::ActualSize, &[(3.5, 12.0, On), (2.25, 12.0, Off), (8.0, 8.0, On), (12.0, 7.0, Off)]),
            (Icon::Mask, &[(4.6, 12.0, On), (12.0, 12.0, Off), (12.0, 7.5, On), (19.95, 12.0, Off)]),
            (Icon::LockAlpha, &[(8.5, 6.5, Dim), (14.0, 10.0, Dim), (8.3, 17.0, On), (5.85, 13.0, On), (11.85, 12.95, Off), (12.5, 6.5, Off)]),
            (Icon::Draft, &[(9.0, 6.0, On), (7.75, 8.6, Off), (5.6, 10.0, On), (10.0, 9.9, On), (8.75, 15.5, On), (16.5, 15.4, On)]),
            (Icon::Reference, &[(12.0, 16.0, On), (12.0, 8.0, Off), (6.0, 5.0, On), (6.0, 11.27, On)]),
            (Icon::Touch, &[(3.0, 16.0, On), (16.0, 5.0, On), (11.5, 11.5, On), (17.0, 12.0, Off), (17.0, 13.5, On), (5.0, 15.0, On), (7.0, 15.0, Off)]),
            (Icon::ToolFill, &[(4.0, 13.0, On), (20.0, 13.0, On), (12.5, 8.0, Off), (12.2, 4.4, On), (12.9, 12.0, On), (7.5, 17.0, Off)]),
            (Icon::ToolCorrectLine, &[(8.0, 6.5, On), (19.0, 6.1, On), (6.1, 19.0, On), (9.0, 9.0, Off), (19.0, 13.8, On), (14.3, 19.0, On), (14.0, 16.5, On)]),
            (Icon::ToolGradient, &[(4.5, 12.0, On), (19.3, 12.0, On), (12.0, 4.8, On), (12.0, 19.6, On), (3.6, 12.0, Off), (12.0, 12.0, Dim)]),
            (Icon::FlipHorizontal, &[(12.0, 7.0, On), (12.0, 12.0, On), (19.0, 12.0, On), (5.0, 12.0, Off), (3.0, 12.0, On)]),
        ];
        let mut wrong = Vec::new();
        for (icon, points) in probes {
            for &(x, y, want) in *points {
                let got = ink_at(*icon, x, y);
                let right = match want {
                    On => got >= 160,
                    Off => got <= 60,
                    Dim => (40..=215).contains(&got),
                };
                if !right {
                    wrong.push(format!("{icon:?} at ({x}, {y}): {got}, wanted {want:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
    }

    /// A measured picture: its icon, its ink's width and height and how much of the 24-unit square its ink covers
    /// (both from the capture, at the size the icon's slot draws it), and points on its parts.
    type Measured = [(Icon, [f32; 2], f32, &'static [(f32, f32, Ink)])];

    #[test]
    fn the_commands_palettes_and_tool_settings_pictures_show_each_measured_part() {
        // every command's, palette's and tool setting's icon redrawn after a capture of its own
        // picture (before, most were other ideas drawn in heavier lines): as wide and tall as measured
        // within a unit, its ink all together as much within 0.03 of the square, its solid parts inked, its holes
        // and gaps clear, its light parts dimmed
        // (one icon a line: left out of rustfmt)
        #[rustfmt::skip]
        let pictures: &Measured = &[
            (Icon::GroupThickPaint, [21.2, 21.2], 0.266, &[(16.38, 7.62, On), (18.69, 3.93, On), (7.62, 18.23, On), (3.93, 14.54, On), (9.92, 12.23, Off), (5.77, 5.77, Off), (18.23, 18.23, Off)]),
            (Icon::GroupBackground, [22.6, 17.5], 0.270, &[(9.81, 13.73, On), (15.34, 11.42, On), (10.73, 17.88, On), (8.43, 8.66, On), (12.12, 6.81, Off), (4.28, 8.66, Off), (19.96, 8.66, Off)]),
            (Icon::GroupHatching, [22.6, 22.6], 0.244, &[(11.54, 1.28, On), (6.47, 3.12, On), (17.07, 3.12, On), (9.69, 5.89, On), (4.16, 4.04, Off), (19.84, 4.04, Off), (4.16, 19.72, Off)]),
            (Icon::GroupRuledLine, [21.7, 15.2], 0.172, &[(1.85, 4.62, On), (6.00, 4.62, On), (10.16, 4.62, On), (14.31, 4.62, On), (4.16, 7.39, Off), (8.31, 7.39, Off), (12.46, 7.39, Off)]),
            (Icon::New, [16.9, 20.0], 0.154, &[(9.31, 17.00, On), (7.00, 3.93, On), (10.46, 3.55, On), (13.92, 3.55, On), (12.38, 9.31, Off), (12.77, 12.77, Off), (15.07, 7.00, Off)]),
            (Icon::Open, [18.1, 15.8], 0.285, &[(11.62, 15.46, On), (15.07, 15.46, On), (18.15, 13.54, On), (8.54, 17.38, On), (8.16, 8.16, Off), (15.46, 8.93, Off), (19.69, 9.69, Off)]),
            (Icon::Save, [19.2, 16.9], 0.185, &[(12.38, 11.23, On), (3.93, 18.92, On), (21.22, 18.92, On), (12.38, 3.55, On), (8.54, 12.38, Off), (16.61, 12.38, Off), (19.30, 5.85, Off), (5.47, 17.38, Dim)]),
            (Icon::Clear, [17.3, 17.3], 0.086, &[(10.08, 4.70, On), (13.92, 4.70, On), (6.24, 6.24, On), (17.76, 6.24, On), (12.00, 12.00, Off), (12.00, 8.54, Off), (8.54, 12.00, Off)]),
            (Icon::TabToolGroup, [17.6, 17.3], 0.178, &[(16.63, 5.63, On), (14.50, 7.75, On), (9.04, 13.21, On), (12.38, 9.57, On), (7.22, 7.14, Off), (9.95, 6.23, Off), (6.31, 9.88, Off)]),
            (Icon::TabToolSettings, [19.0, 11.7], 0.122, &[(9.26, 8.89, On), (15.84, 15.11, On), (3.04, 8.53, On), (12.55, 8.53, On), (5.60, 12.18, Off), (13.28, 11.09, Off), (17.67, 11.09, Off)]),
            (Icon::TabBrushSize, [21.9, 16.1], 0.183, &[(15.47, 11.82, On), (5.60, 11.82, On), (14.38, 15.11, On), (17.30, 4.87, On), (11.45, 14.74, Off), (11.45, 9.26, Off), (17.30, 7.80, Off)]),
            (Icon::TabColourWheel, [19.4, 19.7], 0.245, &[(8.16, 15.47, On), (10.35, 3.04, On), (13.65, 3.04, On), (6.70, 4.50, On), (11.82, 4.87, Off), (5.24, 9.99, Off), (18.76, 9.99, Off), (9.99, 9.62, Dim)]),
            (Icon::TabColourSlider, [16.8, 17.9], 0.226, &[(7.06, 7.25, On), (7.06, 13.46, On), (7.06, 20.04, On), (19.86, 6.52, On), (8.89, 5.42, Off), (8.89, 11.63, Off), (5.60, 5.05, Off), (14.01, 12.00, Dim)]),
            (Icon::TabColourSet, [16.8, 16.8], 0.333, &[(6.70, 17.30, On), (11.82, 6.33, On), (14.01, 8.89, On), (11.82, 11.82, On), (6.70, 6.70, Off), (17.30, 17.30, Off), (10.35, 10.35, Off), (17.30, 6.70, Dim)]),
            (Icon::TabColourHistory, [16.8, 16.8], 0.340, &[(9.99, 11.82, On), (13.28, 11.82, On), (15.84, 14.01, On), (16.20, 9.99, On), (5.60, 8.89, Off), (18.40, 8.89, Off), (5.60, 12.18, Off), (9.62, 6.70, Dim)]),
            (Icon::TabNavigator, [17.5, 15.5], 0.233, &[(6.10, 5.09, On), (19.92, 5.09, On), (4.42, 7.79, On), (20.26, 16.21, On), (5.09, 17.56, Off), (6.78, 5.76, Off), (18.91, 5.76, Off), (11.83, 11.16, Dim)]),
            (Icon::TabLayer, [16.1, 19.0], 0.153, &[(17.67, 14.01, On), (10.35, 3.77, On), (15.11, 4.87, On), (6.70, 6.33, On), (11.82, 8.16, Off), (15.11, 8.16, Off), (8.53, 8.16, Off)]),
            (Icon::TabLayerProperty, [18.6, 20.1], 0.174, &[(16.39, 9.81, On), (9.07, 3.22, On), (12.37, 3.22, On), (5.78, 5.42, On), (10.54, 7.61, Off), (13.83, 7.61, Off), (7.25, 7.61, Off)]),
            (Icon::TabHistory, [19.0, 19.7], 0.160, &[(5.24, 5.24, On), (18.76, 18.76, On), (18.03, 5.97, On), (7.06, 9.62, On), (9.99, 11.82, Off), (13.28, 11.82, Off), (16.94, 11.45, Off)]),
            (Icon::NewRaster, [17.7, 17.7], 0.151, &[(3.79, 13.30, On), (8.54, 18.05, On), (4.22, 4.22, On), (17.62, 4.22, On), (10.27, 10.27, Off), (13.73, 8.11, Off), (10.70, 14.16, Off)]),
            (Icon::NewVector, [17.7, 17.7], 0.209, &[(3.79, 13.30, On), (8.54, 18.05, On), (4.22, 4.22, On), (17.62, 4.22, On), (5.95, 5.95, Off), (15.03, 5.95, Off), (16.32, 9.84, Off)]),
            (Icon::NewFolder, [19.0, 17.7], 0.310, &[(7.35, 12.43, On), (11.24, 11.14, On), (10.38, 15.03, On), (15.13, 9.84, On), (5.62, 5.95, Off), (19.03, 5.51, Off), (19.03, 12.43, Off)]),
            (Icon::Clip, [15.6, 15.6], 0.171, &[(11.35, 12.65, On), (8.33, 9.62, On), (14.38, 15.24, On), (18.70, 5.30, On), (16.11, 7.46, Off), (10.49, 7.03, Off), (16.97, 11.35, Off), (5.73, 17.40, Dim)]),
            (Icon::Lock, [11.2, 14.3], 0.191, &[(10.92, 14.49, On), (14.81, 13.19, On), (13.95, 17.08, On), (8.33, 17.51, On), (11.78, 8.43, Off), (15.67, 6.70, Off)]),
            (Icon::LayerColour, [15.6, 15.6], 0.215, &[(9.19, 4.87, On), (4.87, 13.08, On), (5.30, 5.30, On), (15.24, 5.30, On), (16.97, 16.97, Off), (17.40, 6.16, Off), (17.40, 10.05, Off), (10.49, 10.49, Dim)]),
            (Icon::Delete, [13.0, 15.6], 0.146, &[(11.78, 4.43, On), (5.73, 7.03, On), (14.81, 7.03, On), (9.19, 9.19, On), (8.33, 8.33, Off), (13.08, 8.33, Off), (15.67, 11.35, Off)]),
            (Icon::Eye, [15.6, 8.6], 0.104, &[(11.78, 12.65, On), (6.60, 10.49, On), (10.49, 8.33, On), (14.38, 8.76, On), (7.46, 12.65, Off), (16.54, 12.65, Off)]),
            (Icon::PenEdit, [16.6, 15.7], 0.138, &[(16.84, 6.12, On), (13.61, 8.89, On), (10.39, 12.12, On), (5.77, 17.19, On), (15.46, 14.88, Off), (7.62, 7.96, Off), (17.30, 10.73, Off)]),
            (Icon::Folder, [16.6, 15.2], 0.350, &[(8.54, 14.31, On), (12.69, 14.31, On), (16.84, 12.92, On), (15.92, 17.07, On), (6.70, 7.39, Off), (10.85, 8.31, Off)]),
            (Icon::Paper, [13.1, 17.3], 0.106, &[(9.12, 17.38, On), (7.20, 3.93, On), (10.65, 3.93, On), (14.11, 3.93, On), (12.19, 9.69, Off), (13.73, 13.15, Off), (14.88, 7.39, Off)]),
            (Icon::Duplicate, [17.8, 17.8], 0.196, &[(4.34, 4.34, On), (15.71, 4.34, On), (13.73, 13.73, On), (7.31, 16.20, On), (10.76, 10.76, Off), (16.69, 10.76, Off), (10.76, 16.69, Off)]),
            (Icon::TransferDown, [18.2, 18.2], 0.166, &[(8.76, 16.97, On), (10.05, 10.05, On), (11.35, 3.57, On), (15.24, 3.57, On), (7.03, 7.03, Off), (17.40, 16.54, Off), (6.60, 13.51, Off)]),
            (Icon::MergeDown, [18.2, 18.2], 0.143, &[(7.89, 16.11, On), (10.05, 10.05, On), (11.35, 3.57, On), (15.24, 3.57, On), (15.67, 8.33, Off), (7.03, 7.03, Off), (16.97, 16.97, Off)]),
            (Icon::ApplyMask, [19.0, 15.6], 0.252, &[(12.54, 10.92, On), (19.03, 10.92, On), (19.46, 16.97, On), (12.54, 17.40, On), (6.49, 7.89, Off), (16.00, 14.38, Off), (6.06, 16.54, Off)]),
            (Icon::Tone, [13.8, 13.8], 0.120, &[(6.60, 6.60, On), (17.40, 6.60, On), (9.19, 14.81, On), (14.81, 14.81, On), (11.78, 9.19, Off), (14.81, 11.78, Off), (9.19, 12.22, Off)]),
            (Icon::Border, [15.6, 15.6], 0.086, &[(7.89, 6.16, On), (16.11, 6.16, On), (6.16, 16.11, On), (17.84, 16.11, On), (11.78, 11.78, Off), (15.67, 11.78, Off), (11.78, 15.67, Off)]),
            (Icon::SelNew, [13.8, 13.8], 0.341, &[(11.77, 11.77, On), (15.00, 9.00, On), (15.00, 14.54, On), (9.00, 15.00, On)]),
            (Icon::SelAdd, [16.6, 16.6], 0.322, &[(6.70, 6.70, On), (10.85, 5.77, On), (5.77, 10.85, On), (11.77, 11.77, On), (17.30, 6.70, Off), (6.70, 17.30, Off), (14.54, 14.54, Off)]),
            (Icon::SelRemove, [16.6, 16.6], 0.245, &[(6.70, 6.70, On), (10.85, 5.77, On), (5.77, 10.85, On), (15.00, 4.39, On), (17.30, 6.70, Off), (6.70, 17.30, Off), (12.69, 17.30, Off)]),
            (Icon::SelIntersect, [16.6, 16.6], 0.200, &[(11.77, 11.77, On), (9.46, 19.15, On), (5.77, 3.93, On), (9.92, 3.93, On), (7.16, 7.16, Off), (16.84, 16.84, Off), (11.31, 6.70, Off)]),
            (Icon::AaNone, [16.6, 16.6], 0.322, &[(11.77, 11.77, On), (11.77, 7.62, On), (7.62, 11.77, On), (15.92, 11.77, On), (5.77, 5.77, Off), (18.23, 5.77, Off), (5.77, 18.23, Off)]),
            (Icon::AaWeak, [16.6, 16.6], 0.370, &[(11.77, 11.77, On), (15.00, 14.54, On), (10.85, 15.92, On), (15.92, 10.39, On), (5.77, 5.77, Off), (18.23, 5.77, Off), (5.77, 18.23, Off)]),
            (Icon::AaMiddle, [17.5, 17.5], 0.325, &[(11.77, 11.77, On), (15.92, 11.77, On), (11.77, 15.92, On), (11.77, 7.62, On), (5.31, 5.31, Off), (18.69, 5.31, Off), (5.31, 18.69, Off), (10.85, 4.39, Dim)]),
            (Icon::AaStrong, [19.8, 20.3], 0.302, &[(11.77, 11.77, On), (15.92, 11.31, On), (11.31, 15.92, On), (10.85, 7.62, On), (4.39, 3.93, Off), (19.15, 3.93, Off), (20.07, 19.15, Off), (11.31, 4.85, Dim)]),
            (Icon::LassoSingle, [18.0, 19.4], 0.101, &[(10.50, 9.00, On), (5.43, 10.85, On), (4.51, 17.76, On), (14.65, 3.01, On), (10.96, 15.00, Off), (15.11, 11.31, Off), (16.04, 7.16, Off)]),
            (Icon::LassoMulti, [18.0, 18.9], 0.125, &[(14.19, 12.92, On), (17.88, 19.38, On), (14.65, 3.24, On), (18.80, 4.16, On), (8.66, 14.77, Off), (16.04, 6.93, Off), (6.81, 6.47, Off)]),
            (Icon::AspectRatio, [20.3, 20.3], 0.174, &[(12.69, 4.74, On), (4.85, 12.58, On), (19.61, 13.50, On), (15.00, 15.80, On), (5.31, 5.20, Off), (19.15, 4.74, Off), (4.85, 19.03, Off), (15.92, 8.43, Dim)]),
            (Icon::AspectLength, [19.4, 20.3], 0.176, &[(18.92, 19.15, On), (10.62, 4.39, On), (4.62, 10.39, On), (12.46, 14.54, On), (4.62, 4.39, Off), (4.62, 19.61, Off), (18.92, 3.93, Off), (15.23, 8.54, Dim)]),
            (Icon::ReferAll, [15.7, 18.0], 0.161, &[(10.39, 4.16, On), (16.84, 6.47, On), (5.77, 7.39, On), (6.70, 13.84, On), (11.77, 8.31, Off), (15.92, 8.31, Off), (7.62, 8.31, Off)]),
            (Icon::ReferReference, [16.6, 16.1], 0.161, &[(11.77, 17.19, On), (11.77, 13.04, On), (11.77, 5.66, On), (3.93, 4.28, On), (7.16, 13.50, Off), (16.38, 13.50, Off), (6.70, 7.96, Off)]),
            (Icon::ReferSelected, [16.6, 16.6], 0.178, &[(10.85, 13.15, On), (4.85, 4.85, On), (19.15, 4.85, On), (16.38, 8.08, On), (15.46, 15.46, Off), (10.85, 8.08, Off), (10.85, 16.38, Off)]),
            (Icon::ScaleRect, [16.6, 16.6], 0.169, &[(17.30, 17.30, On), (7.16, 7.62, On), (4.39, 4.39, On), (10.39, 10.39, On), (15.00, 8.54, Off), (8.54, 15.00, Off), (17.30, 12.23, Off)]),
            (Icon::ScaleRound, [16.6, 16.6], 0.154, &[(17.30, 17.30, On), (8.54, 8.54, On), (11.77, 11.77, On), (11.77, 3.93, On), (15.46, 8.54, Off), (8.54, 15.46, Off), (16.38, 12.69, Off)]),
            (Icon::ScaleDarkest, [16.6, 16.6], 0.223, &[(17.30, 17.19, On), (9.92, 9.81, On), (10.85, 4.74, On), (5.77, 9.81, On), (6.24, 6.12, Off), (16.38, 8.89, Dim)]),
            (Icon::GradLine, [18.9, 17.5], 0.136, &[(19.72, 11.77, On), (19.26, 4.39, On), (4.04, 11.77, On), (4.97, 19.61, On), (8.66, 8.08, Off), (12.81, 8.08, Off), (8.66, 15.92, Off)]),
            (Icon::GradCircle, [18.9, 18.4], 0.137, &[(19.72, 19.61, On), (11.88, 11.77, On), (15.57, 4.39, On), (10.50, 3.01, On), (13.73, 7.62, Off), (8.66, 8.08, Off), (7.73, 14.08, Off)]),
            (Icon::GradEllipse, [20.3, 15.7], 0.138, &[(12.23, 12.12, On), (20.53, 18.11, On), (18.69, 7.04, On), (4.39, 7.50, On), (6.70, 11.65, Off), (16.84, 10.73, Off), (9.46, 8.43, Off)]),
            (Icon::EdgeNone, [17.5, 17.5], 0.320, &[(19.15, 6.24, On), (19.15, 10.39, On), (19.15, 14.54, On), (19.15, 18.69, On), (5.31, 4.85, Dim)]),
            (Icon::EdgeRepeat, [17.5, 17.5], 0.313, &[(19.15, 6.24, On), (19.15, 10.39, On), (19.15, 14.54, On), (19.15, 18.69, On), (4.85, 5.31, Dim)]),
            (Icon::EdgeReverse, [17.5, 17.5], 0.315, &[(9.46, 4.85, On), (14.08, 4.85, On), (9.46, 9.00, On), (14.08, 9.00, On), (4.85, 5.31, Dim)]),
            (Icon::EdgeNotDraw, [17.5, 17.5], 0.226, &[(14.54, 6.24, On), (14.54, 10.39, On), (14.54, 14.54, On), (14.54, 18.69, On), (17.30, 6.70, Off), (6.70, 9.00, Off), (17.30, 11.31, Off), (9.46, 6.70, Dim)]),
            (Icon::Bold, [13.4, 16.6], 0.262, &[(7.27, 11.77, On), (6.81, 5.77, On), (15.11, 11.77, On), (6.81, 15.92, On), (10.96, 8.54, Off), (10.96, 15.46, Off)]),
            (Icon::Italic, [12.0, 16.6], 0.121, &[(13.15, 6.24, On), (12.23, 10.85, On), (11.31, 15.00, On), (10.39, 19.15, On), (9.00, 6.70, Off), (15.00, 14.54, Off), (15.46, 10.39, Off)]),
            (Icon::Underline, [16.6, 16.6], 0.170, &[(7.16, 5.31, On), (7.16, 9.46, On), (11.77, 17.30, On), (7.62, 14.54, On), (11.77, 8.08, Off), (11.77, 12.23, Off), (6.24, 17.76, Off)]),
            (Icon::Strike, [19.4, 16.6], 0.148, &[(15.92, 6.24, On), (8.08, 9.92, On), (16.38, 17.30, On), (8.08, 17.76, On), (11.31, 15.00, Off), (12.23, 8.08, Off), (5.77, 14.08, Off)]),
            (Icon::AlignLeft, [18.0, 15.2], 0.114, &[(3.81, 4.74, On), (7.96, 4.74, On), (12.12, 4.74, On), (16.27, 4.74, On), (16.27, 8.89, Off), (16.27, 13.04, Off), (5.66, 10.27, Off)]),
            (Icon::AlignCentre, [19.4, 15.2], 0.114, &[(3.01, 4.74, On), (7.16, 4.74, On), (11.31, 4.74, On), (15.46, 4.74, On), (5.77, 7.96, Off), (18.23, 7.96, Off), (5.31, 13.04, Off)]),
            (Icon::AlignRight, [18.0, 15.2], 0.112, &[(3.58, 4.74, On), (7.73, 4.74, On), (11.88, 4.74, On), (16.04, 4.74, On), (7.27, 8.89, Off), (5.89, 13.04, Off), (11.42, 10.27, Off)]),
            (Icon::TextHorizontal, [17.5, 16.1], 0.158, &[(18.46, 6.35, On), (13.84, 9.58, On), (16.15, 13.27, On), (12.00, 14.19, On), (5.54, 8.20, Off), (17.53, 10.50, Off), (7.85, 11.88, Off)]),
            (Icon::TextVertical, [17.5, 17.5], 0.152, &[(17.65, 18.57, On), (8.43, 7.96, On), (5.66, 14.42, On), (10.73, 12.12, On), (12.12, 7.96, Off), (7.04, 17.65, Off), (6.12, 6.58, Off)]),
            (Icon::Unlocked, [14.9, 14.9], 0.190, &[(12.80, 15.59, On), (17.59, 13.46, On), (17.06, 18.25, On), (6.41, 6.01, On), (15.46, 8.67, Off), (8.54, 8.67, Off), (7.48, 13.46, Off)]),
            (Icon::PickSquare, [13.1, 13.1], 0.192, &[(7.81, 5.99, On), (11.09, 5.99, On), (14.37, 5.99, On), (18.01, 7.81, On), (9.63, 9.63, Off), (13.64, 13.64, Dim)]),
            (Icon::PickWheel, [13.8, 13.8], 0.136, &[(15.82, 6.72, On), (7.45, 7.45, On), (15.09, 15.09, On), (6.72, 15.82, On), (11.45, 7.08, Off), (16.55, 10.36, Off), (7.08, 11.45, Off), (12.18, 12.18, Dim)]),
            (Icon::PickWheelHls, [13.8, 13.8], 0.138, &[(11.45, 5.63, On), (14.73, 6.36, On), (8.18, 7.08, On), (17.28, 8.54, On), (12.18, 11.82, Off), (7.81, 11.82, Off), (14.00, 15.82, Off)]),
            (Icon::PickDisc, [13.8, 13.8], 0.169, &[(8.18, 6.72, On), (15.82, 6.72, On), (6.72, 15.82, On), (17.28, 15.82, On), (9.63, 9.63, Off), (6.72, 6.72, Off), (17.28, 6.72, Off), (13.64, 13.64, Dim)]),
            (Icon::PickGrid, [13.1, 13.1], 0.209, &[(7.81, 16.19, On), (11.82, 7.45, On), (18.01, 7.45, On), (18.01, 10.73, On), (7.81, 7.81, Off), (15.82, 15.82, Off), (10.73, 10.73, Off), (8.18, 11.82, Dim)]),
            (Icon::PickStrip, [13.1, 13.1], 0.217, &[(9.63, 11.82, On), (12.91, 11.82, On), (6.36, 8.91, On), (15.82, 8.91, On), (7.45, 7.45, Off), (16.55, 7.45, Off), (7.45, 13.64, Off), (10.73, 8.18, Dim)]),
            (Icon::Deselect, [18.1, 18.1], 0.088, &[(3.55, 3.55, On), (6.24, 6.24, On), (8.93, 8.93, On), (11.62, 11.62, On), (15.07, 8.93, Off), (8.93, 15.07, Off), (11.62, 7.39, Off)]),
            (Icon::Crop, [19.6, 19.6], 0.087, &[(4.31, 4.31, On), (19.69, 4.31, On), (4.31, 19.69, On), (19.69, 19.69, On), (10.08, 12.00, Off), (13.54, 12.00, Off), (16.23, 9.69, Off)]),
            (Icon::Invert, [15.8, 15.8], 0.199, &[(16.23, 16.23, On), (17.38, 12.77, On), (12.77, 17.38, On), (18.92, 18.53, On), (8.93, 8.93, Off), (12.38, 7.39, Off), (7.39, 12.38, Off)]),
            (Icon::Expand, [18.1, 18.1], 0.087, &[(19.69, 4.31, On), (4.31, 19.69, On), (7.77, 6.24, On), (13.15, 6.24, On), (12.00, 12.00, Off), (9.31, 9.31, Off), (14.31, 9.31, Off)]),
            (Icon::Shrink, [15.8, 15.8], 0.096, &[(13.92, 9.69, On), (9.69, 13.92, On), (17.38, 6.62, On), (7.39, 16.61, On), (8.93, 8.93, Off), (14.69, 14.69, Off), (11.62, 11.62, Off)]),
            (Icon::DeleteOutside, [16.5, 16.5], 0.134, &[(15.07, 4.70, On), (4.70, 15.07, On), (17.38, 17.38, On), (5.08, 4.31, On), (17.38, 6.62, Off), (6.62, 17.38, Off), (17.00, 13.54, Off)]),
            (Icon::ScaleRotate, [15.8, 18.4], 0.128, &[(12.00, 3.55, On), (5.47, 7.39, On), (12.00, 7.39, On), (18.53, 7.39, On), (11.62, 13.54, Off), (14.69, 11.23, Off), (14.69, 15.84, Off)]),
            (Icon::LauncherSettings, [18.8, 18.8], 0.158, &[(17.38, 13.92, On), (13.92, 17.38, On), (20.45, 16.23, On), (20.07, 19.69, On), (10.08, 9.69, Off), (13.54, 9.31, Off), (7.39, 7.39, Off), (8.93, 18.15, Dim)]),
            (Icon::Phone, [12.7, 20.4], 0.206, &[(7.00, 20.07, On), (10.46, 20.07, On), (13.92, 20.07, On), (8.93, 5.47, On), (13.15, 15.46, Off), (14.69, 8.54, Off), (8.16, 17.00, Off)]),
            (Icon::BarSettings, [17.3, 17.3], 0.186, &[(8.54, 5.47, On), (12.00, 5.47, On), (15.46, 5.47, On), (18.92, 5.85, On), (8.54, 10.46, Off), (7.77, 13.92, Off), (12.00, 8.93, Off)]),
            (Icon::Support, [16.9, 18.1], 0.142, &[(12.10, 15.65, On), (10.17, 7.96, On), (14.02, 7.96, On), (12.48, 12.19, On), (8.25, 12.58, Off), (15.94, 13.73, Off), (8.64, 16.04, Off)]),
            (Icon::ModeSwitch, [20.4, 20.4], 0.229, &[(10.46, 8.54, On), (9.69, 12.00, On), (4.70, 9.31, On), (19.30, 14.69, On), (17.76, 10.08, Off), (6.24, 12.77, Off), (13.15, 13.92, Off)]),
            (Icon::TabSubView, [15.5, 15.5], 0.192, &[(6.44, 4.75, On), (17.22, 4.75, On), (6.78, 17.22, On), (17.22, 17.22, On), (10.82, 8.80, Off), (13.85, 7.79, Off), (8.46, 6.44, Off), (14.19, 14.19, Dim)]),
            (Icon::MaterialPattern, [17.5, 15.5], 0.176, &[(5.09, 5.43, On), (8.12, 5.43, On), (8.12, 9.14, On), (11.83, 9.14, On), (18.24, 8.80, Off), (5.76, 10.82, Off), (18.24, 11.83, Off), (15.54, 9.14, Dim)]),
            (Icon::MaterialBody, [17.5, 15.5], 0.190, &[(8.46, 11.16, On), (5.09, 5.43, On), (8.12, 5.43, On), (8.46, 15.88, On), (13.85, 14.86, Off), (17.90, 9.14, Off), (5.76, 8.80, Off)]),
            (Icon::MaterialHead, [17.5, 15.5], 0.185, &[(5.09, 5.43, On), (8.12, 5.43, On), (11.16, 6.10, On), (19.58, 6.78, On), (17.56, 16.55, Off), (13.18, 10.15, Off), (6.10, 16.89, Off)]),
            (Icon::MaterialPose, [17.5, 15.5], 0.181, &[(5.09, 5.43, On), (8.12, 5.43, On), (11.83, 8.80, On), (11.83, 13.18, On), (7.11, 14.19, Off), (16.89, 14.19, Off), (5.76, 8.80, Off)]),
            (Icon::Timeline, [15.5, 15.5], 0.162, &[(12.51, 8.80, On), (12.51, 14.86, On), (7.45, 4.75, On), (18.91, 5.09, On), (15.88, 6.44, Off), (15.88, 9.47, Off), (15.88, 12.51, Off)]),
            (Icon::Wrench, [17.8, 17.8], 0.138, &[(6.19, 4.59, On), (13.11, 5.08, On), (3.72, 8.54, On), (5.21, 12.99, On), (12.62, 12.49, Off), (17.06, 6.07, Off), (6.19, 16.94, Off)]),
            (Icon::ColourAdd, [19.8, 20.3], 0.142, &[(8.66, 3.11, On), (13.11, 7.06, On), (5.70, 17.93, On), (5.21, 6.56, On), (9.16, 12.00, Off), (17.06, 6.07, Off), (9.16, 7.55, Off)]),
            (Icon::ColourReplace, [16.3, 17.8], 0.143, &[(13.24, 12.25, On), (7.31, 8.29, On), (4.34, 3.35, On), (8.79, 3.35, On), (10.27, 16.20, Off), (15.71, 16.69, Off), (6.32, 5.82, Off)]),
            (Icon::FramePanels, [18.9, 18.9], 0.202, &[(3.24, 8.77, On), (20.76, 8.77, On), (13.38, 9.23, On), (3.24, 14.77, On), (16.61, 16.61, Off), (16.61, 12.46, Off), (6.00, 6.00, Off)]),
            (Icon::FrameDivide, [20.3, 17.7], 0.178, &[(19.46, 7.68, On), (19.46, 11.57, On), (5.19, 12.00, On), (4.76, 15.89, On), (8.22, 7.24, Off), (16.00, 16.32, Off), (12.11, 6.81, Off)]),
            (Icon::BalloonTail, [19.0, 17.7], 0.104, &[(6.16, 19.78, On), (4.00, 6.38, On), (11.78, 11.57, On), (10.49, 15.46, On), (15.24, 8.11, Off), (7.03, 13.73, Off), (11.35, 7.24, Off)]),
            (Icon::FocusLines, [18.9, 18.9], 0.168, &[(4.16, 4.16, On), (19.84, 4.16, On), (4.62, 19.38, On), (19.38, 19.38, On), (12.00, 12.00, Off), (9.69, 6.93, Off), (14.31, 6.93, Off)]),
            (Icon::SpeedLines, [19.4, 18.4], 0.259, &[(3.70, 4.74, On), (3.70, 10.27, On), (3.70, 16.27, On), (7.85, 3.81, On), (15.69, 6.58, Off), (15.69, 12.58, Off), (15.23, 18.11, Off)]),
            (Icon::Flash, [18.0, 18.0], 0.293, &[(12.00, 12.00, On), (12.00, 7.85, On), (7.85, 12.00, On), (16.15, 12.00, On), (6.00, 6.00, Off), (18.00, 6.00, Off), (6.00, 18.00, Off)]),
            (Icon::FigureRect, [18.9, 18.9], 0.133, &[(3.70, 2.78, On), (7.85, 2.78, On), (12.00, 2.78, On), (16.15, 2.78, On), (12.00, 12.00, Off), (8.77, 8.77, Off), (14.77, 8.77, Off)]),
            (Icon::FigureEllipse, [21.7, 21.7], 0.134, &[(17.07, 3.24, On), (5.54, 4.16, On), (20.76, 17.07, On), (4.16, 18.46, On), (12.00, 12.00, Off), (12.00, 7.85, Off), (7.85, 12.00, Off)]),
            (Icon::FigurePolygon, [18.9, 22.6], 0.125, &[(7.85, 3.70, On), (16.15, 3.70, On), (5.54, 18.92, On), (18.46, 18.92, On), (12.00, 12.00, Off), (12.00, 7.85, Off), (12.00, 16.15, Off)]),
            (Icon::Cut, [15.0, 18.1], 0.162, &[(11.23, 14.31, On), (13.15, 11.23, On), (7.77, 6.24, On), (16.23, 6.24, On), (12.00, 6.24, Off), (7.77, 12.77, Off), (16.23, 12.77, Off)]),
            (Icon::Copy, [14.2, 15.8], 0.247, &[(10.08, 8.54, On), (13.54, 8.54, On), (17.00, 8.54, On), (10.46, 18.53, On), (7.39, 6.62, Off), (7.00, 10.08, Off), (7.00, 13.54, Off)]),
            (Icon::Paste, [15.0, 18.4], 0.226, &[(8.93, 7.00, On), (14.69, 7.00, On), (13.15, 12.00, On), (16.61, 12.00, On), (8.54, 11.62, Off), (8.54, 15.07, Off), (17.76, 4.70, Off)]),
            (Icon::SelectAll, [15.8, 15.8], 0.213, &[(13.92, 13.92, On), (9.31, 9.31, On), (12.00, 7.00, On), (7.00, 12.00, On), (16.23, 7.77, Off), (7.77, 16.23, Off), (17.76, 17.76, Off)]),
            (Icon::Reselect, [18.1, 18.1], 0.079, &[(20.07, 20.07, On), (5.08, 4.31, On), (8.54, 4.31, On), (12.00, 4.31, On), (12.00, 12.00, Off), (14.69, 9.69, Off), (14.69, 14.31, Off)]),
            (Icon::MergeVisible, [17.7, 18.8], 0.164, &[(20.07, 20.07, On), (9.31, 5.08, On), (14.69, 5.08, On), (5.47, 7.77, On), (12.00, 8.54, Off), (8.54, 8.54, Off), (15.46, 8.54, Off)]),
            (Icon::SaveAs, [16.9, 16.9], 0.171, &[(12.38, 18.15, On), (16.23, 13.92, On), (10.46, 11.62, On), (5.85, 15.46, On), (8.54, 7.77, Off), (12.00, 7.00, Off), (17.00, 17.38, Off), (5.47, 13.54, Dim)]),
            (Icon::CloseDoc, [8.8, 15.8], 0.055, &[(11.62, 8.16, On), (10.85, 15.07, On), (7.77, 12.00, On), (14.69, 5.08, On), (12.38, 12.00, Off), (9.31, 6.62, Off), (9.31, 17.00, Off)]),
            (Icon::Revert, [18.1, 18.4], 0.315, &[(11.62, 15.46, On), (15.07, 15.46, On), (18.15, 13.54, On), (8.54, 17.38, On), (15.84, 8.16, Off), (7.00, 7.00, Off), (11.62, 8.93, Off)]),
            (Icon::CanvasSize, [19.6, 19.6], 0.150, &[(12.00, 8.93, On), (12.00, 15.07, On), (4.31, 4.31, On), (19.69, 4.31, On), (8.54, 12.00, Off), (15.46, 12.00, Off), (6.62, 8.54, Off)]),
            (Icon::ImageResolution, [19.6, 19.6], 0.145, &[(8.93, 7.00, On), (15.07, 17.00, On), (4.31, 4.31, On), (19.69, 4.31, On), (12.00, 12.00, Off), (13.54, 8.54, Off), (10.46, 15.46, Off)]),
            (Icon::Grid, [17.3, 17.3], 0.177, &[(7.00, 7.00, On), (12.00, 7.00, On), (17.00, 7.00, On), (7.00, 12.00, On), (9.31, 9.31, Off), (14.31, 9.31, Off), (9.31, 14.31, Off)]),
            (Icon::RulerBar, [18.1, 18.1], 0.194, &[(4.70, 4.70, On), (12.00, 4.31, On), (17.76, 4.31, On), (4.31, 12.00, On), (13.54, 13.54, Off), (10.85, 10.85, Off), (15.84, 10.85, Off)]),
            (Icon::QuickMask, [18.8, 18.4], 0.226, &[(20.84, 16.23, On), (15.84, 20.45, On), (19.30, 20.45, On), (7.00, 4.70, On), (12.00, 12.00, Off), (18.53, 18.53, Off), (20.84, 5.85, Off)]),
            (Icon::ColourGamut, [15.8, 15.8], 0.178, &[(5.08, 4.31, On), (8.54, 4.31, On), (12.00, 4.31, On), (15.46, 4.31, On), (5.85, 5.85, Off), (18.15, 5.85, Off), (5.85, 18.15, Off), (12.00, 12.00, Dim)]),
            (Icon::Preferences, [19.2, 19.2], 0.174, &[(20.07, 20.07, On), (8.93, 18.53, On), (12.38, 5.47, On), (8.93, 6.24, On), (14.69, 15.46, Off), (14.31, 9.31, Off), (8.54, 12.38, Off)]),
            (Icon::ToneCurve, [15.8, 15.8], 0.152, &[(7.39, 7.39, On), (18.53, 7.00, On), (12.38, 10.46, On), (6.62, 18.53, On), (14.69, 14.69, Off), (16.61, 11.62, Off), (11.62, 16.61, Off)]),
            (Icon::BrightnessContrast, [15.8, 15.8], 0.201, &[(14.31, 13.15, On), (11.62, 15.46, On), (15.46, 9.69, On), (12.00, 4.70, On), (10.85, 10.46, Off), (8.93, 6.24, Off), (14.31, 6.24, Off)]),
            (Icon::HueSaturation, [15.8, 15.8], 0.176, &[(12.00, 7.77, On), (12.00, 12.77, On), (12.00, 17.76, On), (5.47, 4.31, On), (6.62, 8.54, Off), (15.46, 8.54, Off), (6.62, 13.15, Off), (6.62, 5.85, Dim)]),
            (Icon::GaussianBlur, [18.4, 19.2], 0.142, &[(20.07, 20.07, On), (18.53, 5.47, On), (10.46, 6.24, On), (14.69, 9.31, On), (14.69, 17.00, Off), (11.23, 18.15, Off), (18.15, 17.00, Off)]),
            (Icon::LevelCorrection, [15.8, 15.8], 0.245, &[(13.92, 15.84, On), (6.62, 17.38, On), (12.77, 10.85, On), (17.00, 17.76, On), (8.16, 8.16, Off), (16.61, 7.39, Off), (8.93, 11.62, Off)]),
            (Icon::FreeTransform, [15.8, 16.9], 0.118, &[(18.15, 5.08, On), (12.00, 6.62, On), (5.47, 8.54, On), (17.76, 12.38, On), (11.62, 12.77, Off), (13.92, 15.46, Off), (9.31, 15.46, Off)]),
            (Icon::FlipLayerHorizontal, [19.2, 18.1], 0.176, &[(17.00, 6.62, On), (14.31, 9.31, On), (11.62, 12.00, On), (8.93, 14.31, On), (17.00, 15.07, Off), (7.39, 8.54, Off), (13.92, 17.00, Off)]),
            (Icon::Rotate90, [18.1, 16.1], 0.081, &[(18.92, 10.46, On), (9.31, 5.08, On), (16.23, 5.85, On), (6.24, 7.39, On), (8.54, 12.77, Off), (13.92, 15.07, Off), (10.46, 15.84, Off)]),
            (Icon::Rotate180, [17.7, 17.7], 0.097, &[(13.54, 18.92, On), (19.30, 12.00, On), (9.31, 5.08, On), (16.23, 5.85, On), (8.54, 12.77, Off), (15.46, 9.69, Off), (8.93, 9.31, Off)]),
            (Icon::Rotate270, [19.2, 17.3], 0.112, &[(5.08, 13.54, On), (19.30, 12.00, On), (12.00, 19.30, On), (9.31, 5.08, On), (13.92, 15.07, Off), (8.54, 10.08, Off), (15.46, 9.69, Off)]),
            (Icon::SnapRulers, [17.3, 17.3], 0.104, &[(20.07, 3.93, On), (17.38, 6.62, On), (14.69, 9.31, On), (4.70, 5.85, On), (8.54, 15.46, Off), (10.85, 6.62, Off), (17.38, 13.15, Off)]),
            (Icon::SnapSpecial, [18.4, 18.4], 0.092, &[(20.07, 3.93, On), (17.38, 6.62, On), (14.69, 9.31, On), (3.55, 12.77, On), (8.16, 7.77, Off), (10.85, 16.23, Off), (14.31, 16.23, Off)]),
            (Icon::SnapGrid, [18.4, 18.4], 0.104, &[(20.07, 3.93, On), (17.38, 6.62, On), (14.69, 9.31, On), (6.62, 12.77, On), (10.08, 7.00, Off), (9.69, 15.46, Off), (13.15, 15.07, Off)]),
            (Icon::LayerAbove, [15.0, 17.3], 0.244, &[(12.00, 8.54, On), (8.54, 8.54, On), (15.46, 8.54, On), (12.00, 5.08, On), (12.00, 15.07, Off), (12.00, 18.53, Off), (6.62, 12.00, Off)]),
            (Icon::LayerBelow, [15.0, 17.3], 0.182, &[(11.62, 18.53, On), (7.39, 15.84, On), (16.61, 15.84, On), (9.31, 5.08, On), (12.00, 8.54, Off), (8.54, 8.54, Off), (15.46, 8.54, Off)]),
            (Icon::Rasterize, [15.8, 15.8], 0.264, &[(8.93, 8.54, On), (6.62, 12.00, On), (12.00, 6.24, On), (15.84, 12.38, On), (5.85, 5.85, Off), (17.76, 5.85, Off), (12.77, 11.23, Off), (18.92, 8.93, Dim)]),
            (Icon::ConvertLayer, [17.7, 17.7], 0.131, &[(20.45, 15.46, On), (14.31, 19.30, On), (4.70, 14.31, On), (9.31, 19.30, On), (10.85, 10.85, Off), (14.31, 9.69, Off), (10.46, 14.31, Off), (5.85, 17.38, Dim)]),
            (Icon::Posterize, [15.8, 15.8], 0.262, &[(7.00, 7.00, On), (9.69, 4.70, On), (4.70, 9.69, On), (13.15, 4.31, On), (16.23, 16.23, Off), (16.61, 7.39, Dim)]),
            (Icon::ReverseGradient, [15.8, 15.8], 0.260, &[(17.00, 17.00, On), (10.85, 10.08, On), (17.76, 9.31, On), (18.15, 12.77, On), (7.39, 7.39, Off), (13.54, 13.54, Off), (15.07, 6.62, Off)]),
            (Icon::ColourBalance, [15.8, 15.8], 0.179, &[(12.00, 18.53, On), (12.00, 8.16, On), (12.00, 12.77, On), (4.70, 6.24, On), (7.00, 8.93, Off), (15.84, 8.93, Off), (7.00, 13.92, Off)]),
            (Icon::Binarize, [15.8, 15.8], 0.260, &[(8.54, 8.54, On), (11.62, 6.62, On), (6.62, 11.62, On), (6.62, 15.07, On), (15.46, 15.07, Off), (12.00, 15.84, Off), (15.07, 11.62, Off)]),
            (Icon::GradientMap, [15.8, 15.8], 0.216, &[(6.24, 18.92, On), (17.38, 18.92, On), (4.70, 15.46, On), (19.30, 15.46, On), (8.93, 17.38, Off), (12.38, 17.38, Off), (15.84, 17.00, Off), (10.85, 8.54, Dim)]),
            (Icon::ColourMatch, [15.8, 15.8], 0.226, &[(14.69, 9.31, On), (9.31, 14.69, On), (18.53, 4.70, On), (10.46, 8.93, On), (7.39, 7.39, Off), (10.85, 6.62, Off), (14.31, 6.62, Off), (12.00, 12.00, Dim)]),
            (Icon::Mosaic, [16.9, 16.9], 0.223, &[(15.84, 7.77, On), (16.23, 17.76, On), (20.07, 13.92, On), (13.54, 20.07, On), (18.53, 12.77, Off), (14.69, 17.00, Off), (19.30, 17.00, Off), (11.23, 12.00, Dim)]),
            (Icon::Mesh, [16.9, 17.3], 0.156, &[(19.30, 4.70, On), (5.08, 5.47, On), (11.23, 7.00, On), (6.62, 12.38, On), (8.93, 9.69, Off), (8.93, 16.23, Off), (14.31, 16.23, Off)]),
            (Icon::ExportClip, [15.0, 18.1], 0.155, &[(8.54, 18.53, On), (5.85, 16.23, On), (10.08, 10.85, On), (13.92, 10.85, On), (13.15, 15.84, Off), (9.69, 14.69, Off), (12.00, 8.16, Off)]),
            (Icon::ExportBmp, [18.1, 18.1], 0.196, &[(8.54, 18.53, On), (5.85, 16.23, On), (8.16, 10.08, On), (15.46, 5.47, On), (13.54, 16.23, Off), (8.93, 15.07, Off), (11.23, 7.77, Off)]),
            (Icon::ExportJpeg, [15.4, 18.1], 0.186, &[(8.54, 18.53, On), (5.85, 16.23, On), (18.92, 10.08, On), (15.46, 5.47, On), (13.92, 17.00, Off), (15.07, 7.77, Off), (10.46, 15.84, Off)]),
            (Icon::ExportPng, [16.9, 18.1], 0.190, &[(8.54, 18.53, On), (5.85, 16.23, On), (8.93, 10.08, On), (13.54, 10.08, On), (13.54, 16.23, Off), (12.00, 7.77, Off), (8.54, 7.39, Off)]),
            (Icon::ExportTiff, [15.4, 18.1], 0.179, &[(8.54, 18.53, On), (5.85, 16.23, On), (15.46, 5.47, On), (8.93, 9.69, On), (13.54, 16.23, Off), (10.08, 15.07, Off), (8.16, 7.00, Off)]),
            (Icon::ExportTga, [15.8, 18.1], 0.184, &[(8.54, 18.53, On), (5.85, 16.23, On), (15.46, 5.47, On), (8.93, 9.69, On), (12.77, 17.00, Off), (9.69, 15.07, Off), (11.23, 7.77, Off)]),
            (Icon::ExportWebp, [18.8, 18.1], 0.200, &[(7.39, 18.53, On), (4.70, 16.23, On), (7.39, 10.08, On), (18.92, 10.08, On), (12.38, 16.61, Off), (18.92, 5.85, Off), (7.77, 14.69, Off)]),
            (Icon::ExportPsb, [16.5, 18.1], 0.187, &[(8.54, 18.53, On), (5.85, 16.23, On), (8.54, 10.08, On), (15.46, 5.47, On), (13.54, 16.61, Off), (12.00, 7.77, Off), (10.08, 15.46, Off)]),
            (Icon::ExportPsd, [16.5, 18.1], 0.189, &[(8.54, 18.53, On), (5.85, 16.23, On), (15.46, 5.47, On), (8.93, 10.08, On), (13.54, 16.61, Off), (12.00, 7.77, Off), (15.84, 7.77, Off)]),
            (Icon::About, [19.2, 19.2], 0.179, &[(12.00, 7.39, On), (20.07, 20.07, On), (12.00, 12.38, On), (12.00, 15.84, On), (7.39, 10.46, Off), (16.61, 10.46, Off), (7.39, 13.92, Off)]),
            (Icon::SimpleMode, [20.4, 20.4], 0.229, &[(10.46, 8.54, On), (9.69, 12.00, On), (4.31, 9.31, On), (19.30, 14.69, On), (17.76, 10.08, Off), (6.24, 12.77, Off), (13.15, 13.92, Off)]),
            (Icon::ShowTools, [17.9, 17.9], 0.147, &[(18.07, 5.93, On), (15.71, 8.29, On), (13.35, 10.65, On), (10.99, 13.01, On), (7.62, 7.62, Off), (16.38, 16.04, Off), (10.65, 6.61, Off)]),
            (Icon::ShowBrushSize, [20.2, 14.8], 0.155, &[(15.20, 11.83, On), (6.10, 11.83, On), (14.19, 14.86, On), (16.89, 5.43, On), (11.49, 14.53, Off), (11.49, 9.47, Off), (16.89, 8.12, Off)]),
            (Icon::Zoom200, [18.1, 18.1], 0.182, &[(10.46, 10.46, On), (17.00, 17.00, On), (19.69, 19.30, On), (8.16, 7.77, On), (10.46, 5.47, Off), (18.15, 5.47, Off), (15.46, 9.69, Off)]),
            (Icon::ResetDisplay, [21.9, 21.9], 0.131, &[(9.31, 3.16, On), (3.16, 9.31, On), (9.31, 9.31, On), (16.23, 9.69, On), (18.53, 5.47, Off), (5.47, 18.53, Off), (4.70, 4.70, Off)]),
            (Icon::PrintSize, [18.1, 18.1], 0.214, &[(7.39, 12.77, On), (10.85, 12.77, On), (8.93, 7.00, On), (8.16, 17.00, On), (12.77, 8.54, Off), (5.85, 5.85, Off), (18.53, 5.47, Off)]),
            (Icon::SelectionBorder, [15.8, 15.8], 0.142, &[(5.85, 4.31, On), (9.31, 4.31, On), (12.77, 4.31, On), (16.23, 4.31, On), (12.00, 12.00, Off), (9.31, 9.31, Off), (14.31, 9.31, Off)]),
            (Icon::TextLauncher, [18.1, 18.1], 0.225, &[(20.07, 20.07, On), (5.47, 5.47, On), (12.00, 5.47, On), (17.76, 5.47, On), (8.54, 8.54, Off), (12.00, 8.54, Off), (15.84, 8.54, Off)]),
            (Icon::BrightnessToOpacity, [18.1, 18.1], 0.271, &[(18.53, 12.38, On), (15.46, 15.46, On), (12.38, 18.53, On), (15.84, 10.08, On), (15.46, 12.38, Off), (12.38, 15.46, Off), (18.15, 9.31, Off), (9.69, 8.93, Dim)]),
            (Icon::TransformOk, [15.8, 15.8], 0.107, &[(18.15, 8.16, On), (7.77, 5.85, On), (15.46, 10.85, On), (8.93, 12.00, On), (11.62, 8.54, Off), (15.46, 15.07, Off), (8.54, 15.46, Off)]),
            (Icon::TransformCancel, [14.2, 14.2], 0.077, &[(12.00, 12.00, On), (5.85, 5.85, On), (18.15, 5.85, On), (8.54, 8.54, On), (12.00, 8.16, Off), (8.16, 12.00, Off), (15.84, 12.00, Off)]),
            (Icon::NewGradientLayer, [18.1, 18.8], 0.264, &[(6.62, 17.38, On), (5.08, 13.92, On), (10.08, 18.92, On), (5.08, 5.08, On), (17.00, 7.00, Off), (19.69, 18.53, Off), (15.46, 18.92, Off), (8.16, 7.77, Dim)]),
            (Icon::NewFillLayer, [19.2, 20.0], 0.407, &[(10.85, 8.93, On), (8.16, 11.23, On), (14.31, 8.16, On), (7.77, 14.69, On), (19.69, 18.53, Off), (15.46, 18.92, Off), (5.47, 20.45, Off)]),
            (Icon::NewToneLayer, [19.2, 19.2], 0.178, &[(12.00, 12.00, On), (8.54, 8.54, On), (15.46, 8.54, On), (8.54, 15.46, On), (19.69, 8.54, Off), (8.54, 19.69, Off), (15.46, 12.38, Off)]),
            (Icon::NewFrameFolder, [18.1, 18.8], 0.177, &[(4.70, 9.31, On), (19.30, 9.31, On), (13.15, 9.69, On), (4.70, 14.31, On), (7.00, 7.00, Off), (10.46, 7.00, Off), (13.92, 7.00, Off)]),
            (Icon::PerspectiveRuler, [20.0, 20.0], 0.245, &[(4.31, 9.69, On), (9.69, 4.31, On), (16.23, 11.62, On), (5.08, 3.93, On), (18.53, 7.39, Off), (6.62, 16.23, Off), (15.07, 6.62, Off)]),
            (Icon::GroupLayer, [18.8, 18.8], 0.326, &[(8.93, 13.92, On), (12.00, 12.00, On), (7.00, 17.00, On), (10.46, 17.38, On), (6.62, 6.62, Off), (20.84, 6.24, Off), (10.08, 7.39, Off)]),
            (Icon::DeleteEmpty, [11.5, 13.8], 0.116, &[(11.42, 5.27, On), (14.50, 7.20, On), (6.43, 7.58, On), (9.50, 9.50, On), (8.73, 8.73, Off), (12.96, 8.73, Off), (15.27, 11.42, Off)]),
            (Icon::HideDrafts, [20.0, 20.0], 0.236, &[(8.54, 5.85, On), (4.70, 4.70, On), (7.00, 17.00, On), (8.54, 9.31, On), (14.31, 6.62, Off), (7.00, 12.38, Off), (17.76, 6.24, Off)]),
            (Icon::MaskOutside, [15.8, 15.8], 0.321, &[(7.00, 7.00, On), (17.00, 7.00, On), (7.00, 17.00, On), (17.00, 17.00, On), (12.00, 12.00, Off), (12.00, 8.54, Off), (8.54, 12.00, Off)]),
            (Icon::TabIntermediate, [18.3, 18.3], 0.298, &[(17.21, 17.30, On), (19.77, 19.50, On), (15.02, 19.86, On), (15.02, 14.74, On), (11.73, 11.82, Off), (6.61, 6.33, Off), (15.02, 11.82, Off), (17.21, 6.70, Dim)]),
            (Icon::TabApproximate, [16.8, 16.8], 0.272, &[(8.89, 18.40, On), (7.43, 15.11, On), (12.18, 19.86, On), (7.80, 4.50, On), (5.60, 5.60, Off), (9.26, 5.60, Off), (12.55, 5.60, Off), (10.72, 10.35, Dim)]),
            (Icon::TabInformation, [19.0, 19.0], 0.169, &[(11.82, 7.06, On), (11.82, 12.18, On), (11.82, 15.47, On), (7.06, 4.50, On), (7.06, 10.72, Off), (16.94, 10.72, Off), (7.06, 14.01, Off)]),
            (Icon::MaskOnOff, [18.8, 18.8], 0.336, &[(7.00, 7.00, On), (17.00, 7.00, On), (7.00, 17.00, On), (18.53, 16.23, On), (12.00, 12.00, Off), (20.84, 6.24, Off), (20.84, 9.69, Off)]),
            (Icon::ShowMaskArea, [18.8, 16.5], 0.299, &[(7.00, 7.00, On), (17.00, 7.00, On), (7.00, 17.00, On), (10.46, 5.85, On), (12.00, 12.00, Off), (12.38, 15.46, Off), (20.84, 6.24, Off)]),
            (Icon::PuppetWarp, [18.4, 18.4], 0.206, &[(16.61, 7.39, On), (18.92, 4.70, On), (13.15, 7.00, On), (13.54, 10.46, On), (6.62, 6.24, Off), (17.76, 15.07, Off), (10.08, 5.47, Off)]),
            (Icon::ToSelectionLayer, [16.9, 16.9], 0.170, &[(15.46, 18.15, On), (18.92, 17.38, On), (8.93, 13.15, On), (12.77, 15.84, On), (10.85, 8.54, Off), (14.31, 8.54, Off), (7.39, 7.39, Off)]),
            (Icon::SelectionLayerToSelection, [16.9, 16.9], 0.158, &[(10.08, 9.69, On), (6.62, 9.69, On), (16.23, 15.46, On), (11.23, 14.31, On), (15.84, 10.46, Off), (8.16, 15.84, Off), (15.84, 7.00, Off)]),
            (Icon::SnapGuides, [18.8, 16.9], 0.125, &[(17.38, 18.53, On), (4.70, 4.70, On), (17.38, 4.70, On), (4.70, 17.38, On), (10.85, 10.85, Off), (13.54, 8.54, Off), (8.54, 13.54, Off)]),
            (Icon::SnapCanvas, [18.8, 18.8], 0.170, &[(18.92, 15.07, On), (20.07, 18.53, On), (15.07, 18.92, On), (9.31, 6.24, On), (12.77, 12.77, Off), (15.46, 15.46, Off), (5.08, 5.08, Off)]),
            (Icon::SelectRectangle, [17.7, 17.7], 0.068, &[(4.22, 3.35, On), (8.11, 3.35, On), (12.00, 3.35, On), (15.89, 3.35, On), (12.00, 12.00, Off), (8.97, 8.97, Off), (14.59, 8.97, Off)]),
        ];
        let mut wrong = Vec::new();
        for (icon, [w, h], share, points) in pictures {
            let [l, t, r, b] = ink_box(*icon);
            if ((r - l) - w).abs() > 1.05 || ((b - t) - h).abs() > 1.05 {
                wrong.push(format!("{icon:?}: {} x {} units, measured {w} x {h}", r - l, b - t));
            }
            let m = mask(*icon, 96);
            let inked = m.iter().map(|a| f32::from(*a)).sum::<f32>() / 255.0 / m.len() as f32;
            if (inked - share).abs() > 0.03 {
                wrong.push(format!("{icon:?}: {inked:.3} inked, measured {share}"));
            }
            for &(x, y, want) in *points {
                let got = ink_at(*icon, x, y);
                let right = match want {
                    On => got >= 160,
                    Off => got <= 60,
                    Dim => (40..=215).contains(&got),
                };
                if !right {
                    wrong.push(format!("{icon:?} at ({x}, {y}): {got}, wanted {want:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
    }

    #[test]
    fn commands_measured_with_one_picture_share_one_drawing() {
        // measured: a command without a picture of its own shows its menu's (a pencil over a line for
        // Edit, three sheets for Layer, a dashed frame for Select, rulers and a grid for View, a wand
        // for Filter, a folder for File, a gear for the settings), and kin share one (Scale and Rotate,
        // a correction and its new layer); ours drew each its own
        #[rustfmt::skip]
        let shared: &[&[Icon]] = &[
            &[Icon::New, Icon::NewFromClipboard],
            &[Icon::Preferences, Icon::ModifierKeys, Icon::ShortcutKeys, Icon::PenPressure],
            &[Icon::Paste, Icon::PasteShown],
            &[Icon::FlipLayerHorizontal, Icon::FlipLayerVertical, Icon::ToDrawingColour, Icon::OutlineSelection, Icon::CanvasClockwise, Icon::CanvasHalf, Icon::CanvasAnticlockwise, Icon::CanvasFlipHorizontal, Icon::CanvasFlipVertical, Icon::CanvasProperties],
            &[Icon::ScaleRotate, Icon::Scale, Icon::Rotate],
            &[Icon::FreeTransform, Icon::Distort, Icon::Skew, Icon::Perspective],
            &[Icon::BrightnessContrast, Icon::NewBrightnessContrast],
            &[Icon::HueSaturation, Icon::NewHueSaturation],
            &[Icon::Posterize, Icon::NewPosterize],
            &[Icon::ReverseGradient, Icon::NewReverseGradient],
            &[Icon::LevelCorrection, Icon::NewLevelCorrection],
            &[Icon::ToneCurve, Icon::NewToneCurve],
            &[Icon::ColourBalance, Icon::NewColourBalance],
            &[Icon::Binarize, Icon::NewBinarize],
            &[Icon::GradientMap, Icon::NewGradientMap],
            &[Icon::GaussianBlur, Icon::Blur, Icon::BlurStrong, Icon::MotionBlur, Icon::RadialBlur, Icon::LineWidth, Icon::Panorama, Icon::CurvedSurface, Icon::FishEye, Icon::GeometricDistortion, Icon::Pinch, Icon::PolarCoordinates, Icon::Ripple, Icon::Twirl, Icon::Wave, Icon::ZigZag, Icon::PerlinNoise, Icon::Sharpen, Icon::SharpenMore, Icon::UnsharpMask],
            &[Icon::MergeVisible, Icon::Flatten, Icon::UngroupLayer, Icon::LayerName, Icon::MergeVisibleNew, Icon::LayerTop, Icon::LayerUp, Icon::LayerDown, Icon::LayerBottom, Icon::ShowLayer, Icon::PaletteInFolder, Icon::PaletteOnCanvas, Icon::MergeSelected],
            &[Icon::DeleteEmpty, Icon::DeleteHidden],
            &[Icon::NewFrameFolder, Icon::DivideEqually],
            &[Icon::MaskOutside, Icon::MaskSelection, Icon::MaskLink],
            &[Icon::Reselect, Icon::SelectionFromLayer, Icon::SelectionAddLayer, Icon::SelectionRemoveLayer, Icon::SelectionIntersectLayer, Icon::SelectVectorsOverlapping, Icon::SelectVectorsWithin, Icon::BlurBorder],
            &[Icon::LauncherSettings, Icon::SelectionLauncher],
            &[Icon::Grid, Icon::GridSettings],
            &[Icon::TextLauncher, Icon::CropMarks],
            &[Icon::BalloonTail, Icon::ThoughtTail],
        ];
        for group in shared {
            let first = mask(group[0], 96);
            for icon in &group[1..] {
                assert!(mask(*icon, 96) == first, "{icon:?} is not {:?}'s picture", group[0]);
            }
        }
        // the menus' own pictures differ from one another
        let menus = [
            Icon::Revert,
            Icon::CanvasProperties,
            Icon::ShowLayer,
            Icon::BlurBorder,
            Icon::TextLauncher,
            Icon::Blur,
            Icon::Preferences,
        ];
        for (k, a) in menus.iter().enumerate() {
            assert!(menus[..k].iter().all(|b| mask(*a, 96) != mask(*b, 96)), "{a:?}");
        }
    }

    #[test]
    fn the_navigators_and_layer_palettes_redrawn_icons_are_as_big_as_measured() {
        // each one's ink as wide and tall as its capture's, within a unit (measured at 150 %: the
        // navigator's buttons drawn 28.35 px a 24-unit square, the layer palette's 32.4)
        let sizes = [
            (Icon::Fit, 19.0, 19.0, 28.35),
            (Icon::FitNavigator, 21.0, 21.0, 28.35),
            (Icon::ZoomIn, 23.0, 23.0, 28.35),
            (Icon::ZoomOut, 23.0, 23.0, 28.35),
            (Icon::ActualSize, 23.0, 23.0, 28.35),
            (Icon::Mask, 21.0, 21.0, 32.4),
            (Icon::LockAlpha, 21.0, 21.0, 32.4),
            (Icon::Reference, 21.0, 20.0, 32.4),
            (Icon::Draft, 20.0, 21.0, 32.4),
        ];
        let mut off = Vec::new();
        for (icon, w, h, px) in sizes {
            let [l, t, r, b] = ink_box(icon);
            let (mw, mh) = (w * 24.0 / px, h * 24.0 / px);
            if ((r - l) - mw).abs() > 1.0 || ((b - t) - mh).abs() > 1.0 {
                off.push(format!("{icon:?}: {} x {} units, measured {mw:.2} x {mh:.2}", r - l, b - t));
            }
        }
        assert!(off.is_empty(), "{off:#?}");
    }

    #[test]
    fn masks_are_antialiased_and_sized() {
        let m = mask(Icon::ZoomIn, 27);
        assert_eq!(m.len(), 27 * 27);
        // solid somewhere, clear somewhere, and edges in between
        assert!(m.contains(&255) && m.contains(&0) && m.iter().any(|a| *a > 20 && *a < 235));
        // the plus's middle is solid; the ring's inside between them is clear
        assert_eq!(m[13 * 27 + 13], 255);
        assert_eq!(mask(Icon::ActualSize, 24)[6 * 24 + 12], 0);
        // nonsense sizes are kept within bounds
        assert_eq!(mask(Icon::Menu, 0).len(), 1);
        assert_eq!(mask(Icon::Menu, 100_000).len(), (MAX_ICON_PX * MAX_ICON_PX) as usize);
    }

    #[test]
    fn a_placed_mask_puts_the_drawing_where_the_frame_puts_it() {
        // measured on the tablet: the paper's lock mark drawn 44 px square from 1371.5 px landed a
        // pixel left of its measured ink (1380-1404 against 1381-1405) when its square was cut to
        // 1371 and 43 px; placed, its ink's middle keeps the half pixel
        let ink_middle = |m: &PlacedMask| {
            let (mut sx, mut sy, mut s) = (0.0f64, 0.0f64, 0.0f64);
            for (k, a) in m.alpha.iter().enumerate() {
                let (x, y) = ((k as u32 % m.width) as f64 + 0.5, (k as u32 / m.width) as f64 + 0.5);
                (sx, sy, s) = (sx + x * f64::from(*a), sy + y * f64::from(*a), s + f64::from(*a));
            }
            (sx / s, sy / s)
        };
        // whole pixels and no shift: the plain mask
        let plain = icon_mask_placed(Icon::LockMark, 44 * 8, 0, 0);
        assert_eq!((plain.width, plain.height), (44, 44));
        assert_eq!(plain.alpha, mask(Icon::LockMark, 44));
        // half a pixel in each way: a pixel more each way, the ink's middle half a pixel on
        let (x0, y0) = ink_middle(&plain);
        let half = icon_mask_placed(Icon::LockMark, 44 * 8, 4, 4);
        assert_eq!((half.width, half.height), (45, 45));
        let (x1, y1) = ink_middle(&half);
        assert!((x1 - x0 - 0.5).abs() < 0.02 && (y1 - y0 - 0.5).abs() < 0.02, "{x0} {y0} -> {x1} {y1}");
        // a square a fraction of a pixel across (the Delete question's close mark is 36.5 px; cut
        // to 36 its ink came out 20 px for the measured 21), its middle where the frame puts it
        let close = icon_mask_placed(Icon::Close, 292, 2, 6);
        assert_eq!((close.width, close.height), (37, 38));
        let (cx, cy) = ink_middle(&close);
        assert!((cx - (0.25 + 36.5 / 2.0)).abs() < 0.05 && (cy - (0.75 + 36.5 / 2.0)).abs() < 0.05, "{cx} {cy}");
        // nonsense is kept within bounds
        let tiny = icon_mask_placed(Icon::Menu, 0, 99, 99);
        assert_eq!((tiny.width, tiny.height, tiny.alpha.len()), (2, 2, 4));
    }

    #[test]
    fn cuts_take_away_and_redo_mirrors_undo() {
        // the mask's hole is cut out of its square
        let m = mask(Icon::Mask, 24);
        assert!(m[12 * 24 + 12] < 40 && m[18 * 24 + 6] > 200);
        // redo is undo mirrored left to right
        let (u, r) = (mask(Icon::Undo, 48), mask(Icon::Redo, 48));
        for y in 0..48 {
            for x in 0..48 {
                let (a, b) = (i32::from(u[y * 48 + x]), i32::from(r[y * 48 + 47 - x]));
                assert!((a - b).abs() <= 2, "({x}, {y}) {a} {b}");
            }
        }
    }

    #[test]
    fn the_apps_logo_sits_in_a_rounded_frame_as_measured() {
        // measured at 150 % on the command bar's companion button: a rounded square 27 px across in
        // a 1.5 px line, its corners about 3 px round outside, the mark 1.5 px in from the line at
        // its sides; ours the frame 3 to 21 units in a 1-unit line, 2.1 round outside, a gap inside
        let ink = |x: f32, y: f32| ink_at(Icon::AppLogo, x, y);
        for t in [6.0, 9.0, 12.0, 15.0, 18.0] {
            for (x, y) in [(3.5, t), (20.5, t), (t, 3.5), (t, 20.5)] {
                assert_eq!(ink(x, y), 255, "the frame's line at ({x}, {y})");
            }
            for (x, y) in [(2.6, t), (21.4, t), (t, 2.6), (t, 21.4), (4.6, t), (19.4, t), (t, 4.6), (t, 19.4)] {
                assert_eq!(ink(x, y), 0, "clear either side of the frame's line at ({x}, {y})");
            }
        }
        // its corners round: the square's own corners clear, the arcs through them inked
        for (x, y, ax, ay) in
            [(3.1, 3.1, 4.0, 4.0), (20.9, 3.1, 20.0, 4.0), (3.1, 20.9, 4.0, 20.0), (20.9, 20.9, 20.0, 20.0)]
        {
            assert_eq!(ink(x, y), 0, "the corner at ({x}, {y})");
            assert!(ink(ax, ay) > 200, "the corner's arc at ({ax}, {ay})");
        }
        // the frame is the logo's ink: 18 units across (27 px at 150 %)
        let [l, t, r, b] = ink_box(Icon::AppLogo);
        assert!([l - 3.0, t - 3.0, r - 21.0, b - 21.0].iter().all(|d| d.abs() < 0.3), "{l} {t} {r} {b}");
    }

    #[test]
    fn the_apps_logo_is_the_app_icons_bear_with_its_ears_eyes_cheeks_and_nose() {
        // the app icon's bear (assets/icons/app/craftstudiopaint.svg) in one line: the head's
        // outline over two ears, each with its hollow; under it two eyes, the snout's cheeks curling
        // up into them, each cheek round a hollow of its own; the nose between them on a short stem;
        // clear between the parts
        let inked = |x: f32, y: f32| ink_at(Icon::AppLogo, x, y) > 200;
        let clear = |x: f32, y: f32| ink_at(Icon::AppLogo, x, y) < 30;
        for side in [-1.0f32, 1.0] {
            let x = |dx: f32| 12.0 + side * dx;
            assert!(inked(x(4.68), 5.82) && clear(x(4.68), 7.31), "an ear, side {side}");
            assert!(inked(x(6.4), 13.37), "the head's side, side {side}");
            assert!(inked(x(2.47), 11.09), "an eye, side {side}");
            assert!(clear(x(1.29), 12.11) && clear(x(3.34), 12.27), "clear beside the eye, side {side}");
            assert!(inked(x(2.99), 13.69) && clear(x(1.53), 14.32) && inked(x(1.45), 15.89), "a cheek, side {side}");
        }
        // the head's line over the top and under the chin, clear inside it
        assert!(inked(12.0, 6.6) && clear(12.0, 8.02) && inked(12.0, 18.1) && clear(12.0, 16.96));
        // the nose on its stem, clear between the eyes over it
        assert!(inked(12.0, 13.53) && inked(12.0, 15.4) && clear(12.0, 11.33));
    }
}
