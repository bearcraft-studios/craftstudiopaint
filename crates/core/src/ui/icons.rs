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
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (cx, cy) = (ax + dx * t - px, ay + dy * t - py);
    (cx * cx + cy * cy).sqrt()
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
        best = best.min(segment_distance(x, y, xj, yj, xi, yi));
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
    }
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

/// How much of a pixel (one pixel `px` grid units across) at (x, y) the icon covers, 0..1.
fn coverage(shapes: &[Prim], x: f32, y: f32, px: f32) -> f32 {
    let mut c = 0.0f32;
    for p in shapes {
        let d = distance(p, x, y);
        let a = (0.5 - d / px).clamp(0.0, 1.0) * shade(p, x, y);
        c = if p.cut { c.min(1.0 - a) } else { c.max(a) };
    }
    c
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
    let shapes = super::icon_data::shapes(icon);
    let px = 24.0 / size as f32;
    let mut out = Vec::with_capacity((size * size) as usize);
    for j in 0..size {
        for i in 0..size {
            let (x, y) = ((i as f32 + 0.5) * px, (j as f32 + 0.5) * px);
            out.push((coverage(shapes, x, y, px) * 255.0).round() as u8);
        }
    }
    out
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
    let shapes = super::icon_data::shapes(icon);
    let px = 24.0 / side;
    let mut alpha = Vec::with_capacity((width * height) as usize);
    for j in 0..height {
        for i in 0..width {
            let (x, y) = ((i as f32 + 0.5 - ox) * px, (j as f32 + 0.5 - oy) * px);
            alpha.push((coverage(shapes, x, y, px) * 255.0).round() as u8);
        }
    }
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
        for icon in Icon::ALL {
            let [l, t, r, b] = ink_box(icon);
            assert!(r > l && b > t, "{icon:?} is empty");
            // the drawing keeps within the grid's live area (2..22), a burst's rays or a corner's
            // badge a unit past it at most (further and it looks bigger than the rest and off its
            // slot's middle)
            assert!(l >= 1.0 && t >= 1.0 && r <= 23.0 && b <= 23.0, "{icon:?} spills: {l} {t} {r} {b}");
            // and is big enough to read: at least 8 units across one way
            assert!((r - l).max(b - t) >= 8.0, "{icon:?} too small: {l} {t} {r} {b}");
        }
    }

    #[test]
    fn the_tool_icons_fill_the_measured_square_and_are_as_solid_as_measured() {
        // measured at 150 %: the tool palette's icons drawn 36.45 px a 24-unit square in 1.5 px lines,
        // each one's ink as long on its longer side as its capture's (most 27 px; the gradient's square
        // 24, the ruler's, the hand's and the sparkles' 25; ours were all 27, the gradient's square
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
            (Icon::ToolDecoration, 0.087, 25.0),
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
            assert!((16.5..=19.25).contains(&side), "{icon:?}: {side} units");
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
        assert!(inked(Icon::Duplicate, 18.0, 9.5) && !inked(Icon::Duplicate, 9.5, 9.5));
        assert!(inked(Icon::Duplicate, 14.75, 14.75));
    }

    #[test]
    fn the_tablet_foots_own_pictures_draw_heavier_lines_than_the_command_bar_and_an_open_arrow_head() {
        // measured (the tablet's tool group foot, `1016`, 1.97 px a unit there): its pictures' lines
        // about 2.5 px (1.27 units), the bin's three inner lines about 1.3 px, the arrow's head an
        // open V; the command bar's copy and bin stay at 1 unit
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
        assert!(bar < 1.1 && width(Icon::FootDelete, 13.0, 4, 8) > bar + 0.2, "the command bar's bin {bar} units");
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
        // reset rotation: a needle up from a solid hub, the ring whole but for its upper left, where
        // dots stand
        assert!(inked(Icon::ResetRotation, 12.0, 12.0) && inked(Icon::ResetRotation, 12.0, 6.0));
        assert!(inked(Icon::ResetRotation, 20.0, 12.0) && inked(Icon::ResetRotation, 4.0, 12.0));
        let on_ring = |deg: f32| {
            let t = deg.to_radians();
            ink_at(Icon::ResetRotation, 12.0 + 8.0 * t.cos(), 12.0 + 8.0 * t.sin())
        };
        let dots = (190..263).map(|d| on_ring(d as f32)).collect::<Vec<_>>();
        let runs = dots.windows(2).filter(|w| w[0] <= 128 && w[1] > 128).count();
        assert_eq!(runs, 3, "the ring's upper left in three dots");
        // clip to the layer below: the layer under dimmed (about half its ink), the clipped layer
        // solid over it with a gap between, the rest of its edge dashed
        let dim = ink_at(Icon::Clip, 5.5, 18.5);
        assert!((100..156).contains(&dim), "{dim}");
        assert!(ink_at(Icon::Clip, 12.0, 12.0) == 255 && ink_at(Icon::Clip, 8.1, 12.0) < 30);
        let edge: Vec<bool> = (0..40).map(|k| inked(Icon::Clip, 10.0 + k as f32 * 0.25, 3.4)).collect();
        assert!(edge.windows(2).filter(|w| w[0] != w[1]).count() >= 4, "a dashed top edge");
        // colour replace: an arrow in from the upper left turning down into an open box
        assert!(inked(Icon::ColourReplace, 4.0, 4.6) && inked(Icon::ColourReplace, 13.2, 11.0));
        assert!(inked(Icon::ColourReplace, 5.2, 15.0) && inked(Icon::ColourReplace, 19.4, 15.0));
        assert!(!inked(Icon::ColourReplace, 11.0, 8.6) && inked(Icon::ColourReplace, 7.0, 8.6));
        // the download tray as measured on the desktop: the box about 16.3 units wide and 15 tall
        // (its top either side of the gap at 6), the shaft over it
        let [l, _, r, b] = ink_box(Icon::DownloadTray);
        assert!((r - l - 16.3).abs() < 0.6 && (b - 5.4 - 15.0).abs() < 0.6, "{l} {r} {b}");
        assert!(inked(Icon::DownloadTray, 6.5, 6.0) && !inked(Icon::DownloadTray, 10.5, 6.0));
        assert!(inked(Icon::DownloadTray, 12.0, 6.0) && inked(Icon::DownloadTray, 12.0, 4.0));
    }

    #[test]
    fn the_export_pictures_leave_no_stub_of_the_pages_corner_under_the_arrow() {
        // the page's lower right corner cut away where the arrow leaves (a speck of it stood under
        // the arrow at the bar's size)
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
        for icon in exports {
            for (x, y) in [(16.0, 19.5), (16.0, 20.5), (14.0, 20.5)] {
                assert!(ink_at(icon, x, y) < 30, "{icon:?} at {x} {y}");
            }
            // the page's left and bottom and the arrow stay
            assert!(ink_at(icon, 3.5, 12.0) > 200 && ink_at(icon, 7.0, 20.5) > 200 && ink_at(icon, 18.0, 17.6) > 200);
        }
    }

    #[test]
    fn the_palettes_tab_icons_end_on_the_foot_of_a_tab_behind_the_front_one() {
        // measured: a tab behind the front one ends a line over the band (its face 21 px at 150 %
        // from the tab's top), its icon's ink 16 to 17 px tall with its foot on the face's (Layer
        // Properties' and Color History's in the palettes); ours ran past it, the Layer Properties
        // dots and the film's foot cut by the band's line (the desktop's and the tablet layout's)
        for icon in [Icon::TabLayerProperty, Icon::TabColourHistory, Icon::TabColourSlider, Icon::TabHistory] {
            let [_, t, _, b] = ink_box(icon);
            assert!(b <= 19.25 && t >= 4.0, "{icon:?}: {t} {b}");
            // and as tall as measured: 16 to 17 px of the 28 px the tab draws a picture in
            let px = (b - t) * 28.35 / 24.0;
            assert!((14.0..=18.0).contains(&px), "{icon:?}: {px} px");
        }
        // Color History's film lies on its side as measured (22 x 16 px)
        let [l, t, r, b] = ink_box(Icon::TabColourHistory);
        assert!(r - l > (b - t) * 1.2, "{l} {t} {r} {b}");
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
            (Icon::RotateLeft, &[(6.2, 13.0, On), (8.26, 16.98, Off), (20.3, 12.0, On), (13.25, 4.95, On)]),
            (Icon::RotateRight, &[(17.8, 13.0, On), (15.74, 16.98, Off), (3.7, 12.0, On), (10.75, 4.95, On)]),
            (Icon::ZoomIn, &[(3.5, 12.0, On), (2.25, 12.0, Off), (12.0, 4.0, Off), (16.5, 12.0, On)]),
            (Icon::ZoomOut, &[(3.5, 12.0, On), (2.25, 12.0, Off), (12.0, 4.0, Off), (16.5, 12.0, On)]),
            (Icon::ActualSize, &[(3.5, 12.0, On), (2.25, 12.0, Off), (8.0, 8.0, On), (12.0, 7.0, Off)]),
            (Icon::ResetRotation, &[(12.0, 20.85, On), (12.0, 12.0, On)]),
            (Icon::MergeDown, &[(15.0, 3.68, On), (8.0, 20.31, On), (13.69, 12.0, Off), (7.2, 16.7, On), (12.0, 7.0, Off), (10.5, 13.6, On)]),
            (Icon::Mask, &[(4.6, 12.0, On), (12.0, 12.0, Off), (12.0, 7.5, On), (19.95, 12.0, Off)]),
            (Icon::LockAlpha, &[(8.5, 6.5, Dim), (14.0, 10.0, Dim), (8.3, 17.0, On), (5.85, 13.0, On), (11.85, 12.95, Off), (12.5, 6.5, Off)]),
            (Icon::Draft, &[(9.0, 6.0, On), (7.75, 8.6, Off), (5.6, 10.0, On), (10.0, 9.9, On), (8.75, 15.5, On), (16.5, 15.4, On)]),
            (Icon::Reference, &[(12.0, 16.0, On), (12.0, 8.0, Off), (6.0, 5.0, On), (6.0, 11.27, On)]),
            (Icon::PenEdit, &[(12.67, 10.53, On), (12.0, 18.95, On), (8.15, 15.05, Off)]),
            (Icon::Wrench, &[(7.25, 4.0, On), (18.5, 19.5, On), (16.5, 16.0, Off)]),
            (Icon::TabLayerProperty, &[(12.4, 6.0, On), (12.4, 11.0, Off), (4.4, 11.1, On), (15.9, 17.0, On), (15.9, 18.35, Off), (21.0, 18.35, On), (8.0, 16.5, On)]),
            (Icon::TabHistory, &[(6.5, 8.0, On), (12.0, 8.0, On), (21.5, 12.75, On), (12.0, 12.3, On), (12.0, 17.5, On), (5.4, 17.5, On), (12.0, 10.2, Off), (12.0, 14.9, Off)]),
            (Icon::TabColourSlider, &[(12.0, 5.65, On), (12.0, 12.0, On), (12.0, 18.35, On), (20.0, 7.6, On), (11.0, 7.6, Off), (7.75, 9.0, On)]),
            (Icon::TabColourHistory, &[(5.65, 12.0, Off), (5.65, 10.0, On), (12.0, 13.5, On), (12.0, 9.0, Dim), (12.0, 17.5, Dim)]),
            (Icon::ColourAdd, &[(3.75, 13.0, On), (19.0, 15.5, Dim), (15.0, 14.5, Dim), (17.5, 16.75, Off), (15.6, 16.6, Off), (11.25, 17.0, Off)]),
            (Icon::Touch, &[(3.0, 16.0, On), (16.0, 5.0, On), (11.5, 11.5, On), (17.0, 12.0, Off), (17.0, 13.5, On), (5.0, 15.0, On), (7.0, 15.0, Off)]),
            (Icon::ToolFill, &[(4.0, 13.0, On), (20.0, 13.0, On), (12.5, 8.0, Off), (12.2, 4.4, On), (12.9, 12.0, On), (7.5, 17.0, Off)]),
            (Icon::ToolCorrectLine, &[(8.0, 6.5, On), (19.0, 6.1, On), (6.1, 19.0, On), (9.0, 9.0, Off), (19.0, 13.8, On), (14.3, 19.0, On), (14.0, 16.5, On)]),
            (Icon::ToolGradient, &[(4.5, 12.0, On), (19.3, 12.0, On), (12.0, 4.8, On), (12.0, 19.6, On), (3.6, 12.0, Off), (12.0, 12.0, Dim)]),
            (Icon::FlipHorizontal, &[(12.0, 7.0, On), (12.0, 12.0, On), (19.0, 12.0, On), (5.0, 12.0, Off), (3.0, 12.0, On)]),
            (Icon::FlipVertical, &[(7.0, 12.0, On), (12.0, 5.0, On), (12.0, 18.5, Off), (12.0, 20.5, On), (2.75, 12.0, Off)]),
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

    #[test]
    fn the_navigators_and_layer_palettes_redrawn_icons_are_as_big_as_measured() {
        // each one's ink as wide and tall as its capture's, within a unit (measured at 150 %: the
        // navigator's buttons drawn 28.35 px a 24-unit square, the layer palette's 32.4)
        let sizes = [
            (Icon::Fit, 19.0, 19.0, 28.35),
            (Icon::FitNavigator, 21.0, 21.0, 28.35),
            (Icon::RotateLeft, 21.0, 19.0, 28.35),
            (Icon::RotateRight, 21.0, 19.0, 28.35),
            (Icon::ZoomIn, 23.0, 23.0, 28.35),
            (Icon::ZoomOut, 23.0, 23.0, 28.35),
            (Icon::ActualSize, 23.0, 23.0, 28.35),
            (Icon::ResetRotation, 21.0, 21.0, 28.35),
            (Icon::MergeDown, 25.0, 25.0, 32.4),
            (Icon::Mask, 21.0, 21.0, 32.4),
            (Icon::LockAlpha, 21.0, 21.0, 32.4),
            (Icon::Reference, 21.0, 20.0, 32.4),
            (Icon::Draft, 20.0, 21.0, 32.4),
            (Icon::PenEdit, 21.0, 20.0, 32.4),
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
        // the lock's keyhole is cut out of its body
        let m = mask(Icon::Lock, 24);
        assert!(m[15 * 24 + 12] < 40 && m[18 * 24 + 8] > 200);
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
