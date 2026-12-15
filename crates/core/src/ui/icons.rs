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
/// - `Poly`: a polygon's corners (x, y pairs), grown by `r` (its corners rounded).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Cap,
    Disc,
    Ring,
    Arc,
    Poly,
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
        Kind::Poly => {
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
            (if inside { -best } else { best }) - p.r
        }
    }
}

/// How much of a pixel (one pixel `px` grid units across) at (x, y) the icon covers, 0..1.
fn coverage(shapes: &[Prim], x: f32, y: f32, px: f32) -> f32 {
    let mut c = 0.0f32;
    for p in shapes {
        let d = distance(p, x, y);
        let a = (0.5 - d / px).clamp(0.0, 1.0);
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
    fn the_tool_icons_are_thin_outlines_filling_the_measured_square() {
        // measured at 150 %: the tool palette's icons 27 px of ink each way in 1.5 px lines; ours
        // drawn at 36 px for a 24-unit square, so 17.8 units
        let tools = [
            Icon::ToolPen,
            Icon::ToolPencil,
            Icon::ToolBrush,
            Icon::ToolEraser,
            Icon::ToolAirbrush,
            Icon::ToolDecoration,
            Icon::ToolBlend,
            Icon::ToolLiquify,
            Icon::ToolSelection,
            Icon::ToolAutoSelect,
            Icon::ToolFill,
            Icon::ToolGradient,
            Icon::ToolOperation,
            Icon::ToolFigure,
            Icon::ToolText,
            Icon::ToolBalloon,
            Icon::ToolRuler,
            Icon::ToolCorrectLine,
            Icon::ToolMove,
            Icon::ToolEyedropper,
        ];
        for icon in tools {
            let [l, t, r, b] = ink_box(icon);
            let side = (r - l).max(b - t);
            assert!((16.5..=19.0).contains(&side), "{icon:?}: {side} units");
            // mostly line: under a third of the square inked
            let m = mask(icon, 36);
            let inked = m.iter().filter(|a| **a > 128).count() as f32 / m.len() as f32;
            assert!(inked < 0.3, "{icon:?} {inked}");
        }
    }

    #[test]
    fn the_command_bars_own_icons_are_thin_outlines_of_the_measured_size() {
        // measured: the command bar's icons drawn like the tool palette's (about 27 px of ink in
        // 1.5 px lines at 150 %, 17.8 units); ours: touch gestures a pointing hand,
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
        // the Sub View's buttons, the Rotate sub tool); the History tab's clock turns back (ours
        // turned the other way, all three)
        assert!(turns_anticlockwise(Icon::RotateLeft), "Rotate left");
        assert!(!turns_anticlockwise(Icon::RotateRight), "Rotate right");
        assert!(turns_anticlockwise(Icon::TabHistory), "History");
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
        assert!(inked(Icon::DownloadTray, 10.75, 12.25));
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
}
