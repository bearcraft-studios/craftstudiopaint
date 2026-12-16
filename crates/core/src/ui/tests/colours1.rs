//! The colour palettes' small marks as measured at 150 % (px over 1.5 a unit): the colour wheel's hue
//! marker, its ring's, square's and triangle's outlines, the colour's marker, the colour icons and
//! the H S V tags; the colour slider's track rims, carets and spin arrows and its pills; the chosen
//! tile's frame in the colour set and the colour history.

use super::*;

const PX: f32 = 1.0 / 1.5;
/// What shows where nothing is drawn over a picture the core made (`colour_at` passes over it).
const UNDER: u32 = 0x123456;

/// The colour wheel palette's room: its column's left and right, and the foot its numbers stand by
/// (its content set 2 units lower than the booth gives, over the splitter under it).
fn wheel_room(r: &mut Rig) -> (f32, f32, f32) {
    let split = r.rect(Hit::BoothSplit { side: Side::Left, col: 1, booth: 1 });
    (split.x, split.right(), split.y + 2.0 + 2.0)
}

#[test]
fn the_colour_wheels_space_switch_is_as_measured() {
    // measured in both its looks: its middle 24.5 px in from the right and over the foot, its ring's
    // middle 10.13 px out, 2.3 px of the icons' grey; the triangle's left side 3.75 px left of the
    // middle, its corners 7.4 px over and under, its point 7.55 px right; the square 12 px across, its
    // lines 1.5 px (ours: 2 px further right and lower, the ring 11.7 px out and 1.5 px, the glyphs
    // smaller)
    let mut r = Rig::new(LayoutKind::Desktop);
    let (_, right, foot) = wheel_room(&mut r);
    let switch = r.rect(Hit::Act(Action::WheelSpace));
    let th = r.ui.theme().colours();
    let shapes = r.frame().shapes;
    let (tx, ty) = (right - 24.5 * PX, foot - 24.5 * PX);
    let mid = (switch.x + switch.w / 2.0, switch.y + switch.h / 2.0);
    assert!((mid.0 - tx).abs() < 1e-3 && (mid.1 - ty).abs() < 1e-3, "{switch:?} {tx} {ty}");
    let at = |dx: f32, dy: f32| draw::colour_at(&shapes, tx + dx * PX, ty + dy * PX, UNDER);
    for (dx, dy) in [(-10.13, 0.0), (10.13, 0.0), (0.0, -10.13), (0.0, 10.13), (-10.13 + 1.0, 0.0), (0.0, 10.13 + 1.0)]
    {
        assert_eq!(at(dx, dy), th.icon, "the ring at {dx} {dy}");
    }
    for (dx, dy) in [(-10.13 + 1.5, 0.0), (0.0, 10.13 + 1.5), (0.0, 0.0)] {
        assert_eq!(at(dx, dy), th.bar, "off the ring at {dx} {dy}");
    }
    for (dx, dy) in [(-3.75, 0.0), (-3.75, -6.0), (-3.75, 6.0), (7.0, 0.0), (1.9, -3.7), (1.9, 3.7)] {
        assert_eq!(at(dx, dy), th.icon, "the triangle at {dx} {dy}");
    }
    assert_eq!(at(-3.75 + 1.3, 0.0), th.bar, "inside the triangle");
    r.click(Hit::Act(Action::WheelSpace));
    let shapes = r.frame().shapes;
    let at = |dx: f32, dy: f32| draw::colour_at(&shapes, tx + dx * PX, ty + dy * PX, UNDER);
    for (dx, dy) in [(-5.3, 0.0), (5.3, 0.0), (0.0, -5.3), (0.0, 5.3), (-5.6, -5.6), (5.6, 5.6)] {
        assert_eq!(at(dx, dy), th.icon, "the square at {dx} {dy}");
    }
    for (dx, dy) in [(-6.3, 0.0), (0.0, 0.0), (-4.2, 0.0)] {
        assert_eq!(at(dx, dy), th.bar, "off the square at {dx} {dy}");
    }
}

#[test]
fn the_colour_wheels_hue_marker_is_black_round_white_and_open_inside() {
    // measured at hues 0 and 345: a box across the ring 24.5 px along the radius and 14.8 px across
    // it, its middle 126.56 px from the ring's, 1.32 px of black outside 2.24 px of white, the ring
    // showing through inside (ours had a thin black line inside the white, the box 22 x 12)
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.set_colour(Rgba::from_rgb_hex(0xFF0000));
    r.ui.hue = 0.0;
    let ring = r.rect(Hit::ColourRing);
    let bar = r.ui.theme().colours().bar;
    let shapes = r.frame().shapes;
    let a = images::hue_angle(0.0).to_radians();
    let (u, v) = (Vec2::new(a.cos(), a.sin()), Vec2::new(-a.sin(), a.cos()));
    let c = Vec2::new(ring.x + ring.w / 2.0, ring.y + ring.h / 2.0) + u * (126.56 * PX);
    let at = |du: f32, dv: f32| {
        let p = c + u * (du * PX) + v * (dv * PX);
        draw::colour_at(&shapes, p.x, p.y, UNDER)
    };
    let (hl, hw, black, white) = (12.26, 7.42, 1.32, 2.24);
    for sign in [-1.0f32, 1.0] {
        // across the box, from its side in
        let side = |d: f32| at(0.0, sign * (hw - d));
        assert_eq!(side(-0.3), bar, "outside its side");
        assert_eq!(side(black / 2.0), 0x000000, "the black outside");
        assert_eq!(side(black + white / 2.0), 0xFFFFFF, "the white inside it");
        assert_eq!(side(black + white + 0.4), bar, "the ring showing inside");
        // along it, from its end in
        let end = |d: f32| at(sign * (hl - d), 0.0);
        assert_eq!(end(black / 2.0), 0x000000, "the black at its end");
        assert_eq!(end(black + white / 2.0), 0xFFFFFF, "the white at its end");
        assert_eq!(end(black + white + 0.4), bar, "the ring showing inside");
    }
    assert_eq!(at(hl + 0.3, 0.0), bar, "past its outer end");
    // the corners square: black at each, a hair inside
    for (su, sv) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        assert_eq!(at(su * (hl - 0.2), sv * (hw - 0.2)), 0x000000, "corner {su} {sv}");
    }
}

#[test]
fn the_colour_wheels_ring_square_and_triangle_are_outlined_in_the_splitters_grey() {
    // measured: the ring's outlines' middles 138.03 and 114.70 px from its middle, 1.35 px of #313131
    // (#B8B8B8 in the light theme), the hues between them; the square's edge and the triangle's sides
    // in the same line (ours had none, the ring's hues 274.5 px across, its band 20 px)
    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        let mut r = Rig::new(LayoutKind::Desktop);
        r.ui.theme = theme;
        r.e.set_colour(Rgba::from_rgb_hex(0xFF0000));
        r.ui.hue = 0.0;
        let th = theme.colours();
        let ring = r.rect(Hit::ColourRing);
        let square = r.rect(Hit::ColourSquare);
        let shapes = r.frame().shapes;
        let (cx, cy) = (ring.x + ring.w / 2.0, ring.y + ring.h / 2.0);
        let at = |rad: f32, deg: f32| {
            let a = deg.to_radians();
            draw::colour_at(&shapes, cx + rad * PX * a.cos(), cy + rad * PX * a.sin(), UNDER)
        };
        for deg in [0.0, 45.0, 90.0, 180.0, 270.0, 315.0] {
            for rad in [138.03, 114.70] {
                assert_eq!(at(rad, deg), th.splitter, "{theme:?}: the line at {rad} px, {deg} degrees");
                assert_eq!(at(rad + 1.1, deg), th.bar, "{theme:?}: beside it");
                assert_eq!(at(rad - 1.1, deg), th.bar, "{theme:?}: beside it");
            }
            // the hues between (a picture: the bar under it here)
            assert_eq!(at(126.0, deg), th.bar, "{theme:?}: the band at {deg} degrees");
        }
        let band = shapes
            .iter()
            .find_map(|s| match s {
                Shape::Image { id, x, w, h, .. } if *id == images::RING => Some((*x, *w, *h)),
                _ => None,
            })
            .expect("the ring's hues");
        assert!((band.1 - 2.0 * 138.03 * PX).abs() < 0.01 && band.1 == band.2, "{band:?}");
        assert!((band.0 + band.1 / 2.0 - cx).abs() < 1e-3, "{band:?}");
        // the square's edge
        let mid = square.y + square.h / 2.0;
        for x in [square.x + 0.4 * PX, square.right() - 0.4 * PX] {
            assert_eq!(draw::colour_at(&shapes, x, mid, UNDER), th.splitter, "{theme:?}: the square's side");
        }
        assert_eq!(draw::colour_at(&shapes, square.x + 1.6 * PX, mid, UNDER), th.bar, "{theme:?}: inside it");
        // the triangle's sides
        r.click(Hit::Act(Action::WheelSpace));
        let tri = r.rect(Hit::ColourSquare);
        let shapes = r.frame().shapes;
        let point = (tri.right(), tri.y + tri.h / 2.0);
        for (x, y) in [
            (tri.x, tri.y + tri.h / 2.0),
            ((tri.x + point.0) / 2.0, (tri.y + point.1) / 2.0),
            ((tri.x + point.0) / 2.0, (tri.bottom() + point.1) / 2.0),
        ] {
            assert_eq!(draw::colour_at(&shapes, x, y, UNDER), th.splitter, "{theme:?}: the triangle's side at {x} {y}");
        }
    }
}

#[test]
fn the_colour_wheels_colour_marker_is_as_measured() {
    // measured over two captures (black, and #FF3264 at saturation 0.8 and value 1): 7.95 px out to
    // its edge, 1.42 px of black round 1.65 px of white, the colour showing inside; its middle from
    // 0.27 px in from the square's edge at none to 1.33 px short of the far edge at full (ours: 7.5 px,
    // 1.5 px each, from the edge to the edge)
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.set_colour(Rgba::from_rgb_hex(0x000000));
    let sq = r.rect(Hit::ColourSquare);
    let bar = r.ui.theme().colours().bar;
    let shapes = r.frame().shapes;
    let (mx, my) = (sq.x + 0.27 * PX, sq.bottom() - 1.33 * PX);
    let at = |d: f32, (dx, dy): (f32, f32)| draw::colour_at(&shapes, mx + d * dx * PX, my + d * dy * PX, UNDER);
    let k = std::f32::consts::FRAC_1_SQRT_2;
    for way in [(0.0, -1.0), (1.0, 0.0), (k, -k), (-k, k)] {
        assert_eq!(at(7.95 - 0.71, way), 0x000000, "the black {way:?}");
        assert_eq!(at(7.95 - 1.42 - 0.82, way), 0xFFFFFF, "the white {way:?}");
    }
    assert_eq!(at(4.88 - 0.8, (k, -k)), bar, "the colour inside");
    assert_eq!(at(7.95 + 0.4, (k, -k)), bar, "past it");
    // a press where the marker stands keeps the colour
    let c = Rgba::from_rgb_hex(0xFF3264);
    r.e.set_colour(c);
    let (h, s, v) = c.to_hsv();
    r.ui.hue = h;
    let span = sq.w - (0.27 + 1.33) * PX;
    r.click_at(sq.x + 0.27 * PX + s * span, sq.y + 0.27 * PX + (1.0 - v) * span);
    let (_, s2, v2) = r.e.colour().to_hsv();
    assert!((s2 - s).abs() < 2e-3 && (v2 - v).abs() < 2e-3, "{s} {v} became {s2} {v2}");
}

#[test]
fn the_colour_wheels_colour_icons_are_as_measured() {
    // measured over two captures: the main disc 17.14 px in radius, its middle 22.49 px from the
    // palette's left, in a ring 22.5 px out of 3.82 px of the focus colour; the sub disc 12.32 px, its
    // middle 15.76 px right of and 12.74 px under the main one's, its grey ring 1.54 px as far out; the
    // chip's outline 49 x 21 px of 1.5 px grey, its middle 5 px right of and 42 px under the main disc's,
    // the checker's pill 37.8 x 10.4 px, its cells 7.5 px across centred on it (ours: the tool
    // palette's 0.86 as big, the main disc's middle 1.07 px further right and 0.47 px higher)
    let mut r = Rig::new(LayoutKind::Desktop);
    let (left, _, foot) = wheel_room(&mut r);
    let main = r.rect(Hit::MainColour);
    let chip = r.rect(Hit::ClearColour);
    let th = r.ui.theme().colours();
    let shapes = r.frame().shapes;
    let (mx, my) = (main.x + main.w / 2.0, main.y + main.h / 2.0);
    assert!((mx - left - 22.49 * PX).abs() < 0.01, "{mx} from {left}");
    assert!((foot - my - (39.3 - 0.47 * PX)).abs() < 0.01, "{my} over {foot}");
    assert!((main.w - 2.0 * 17.14 * PX).abs() < 0.01, "{main:?}");
    assert!((chip.w - 49.0 * PX).abs() < 0.01 && (chip.h - 21.0 * PX).abs() < 0.01, "{chip:?}");
    let (cx, cy) = (chip.x + chip.w / 2.0, chip.y + chip.h / 2.0);
    assert!(((cx - mx) - 5.0 * PX).abs() < 0.01 && ((cy - my) - 42.0 * PX).abs() < 0.01, "{chip:?}");
    let at = |x: f32, y: f32| draw::colour_at(&shapes, x, y, UNDER);
    // the main disc's ring and the gap inside it (the main colour in use)
    assert_eq!(at(mx - (17.14 + 1.54 + 1.91) * PX, my), th.focus);
    assert_eq!(at(mx - (17.14 + 0.77) * PX, my), th.bar);
    assert_eq!(at(mx - (17.14 - 0.5) * PX, my), 0x000000);
    // the sub disc: its grey ring and the gap inside it, seen at its lower right
    let (sx, sy) = (mx + 15.76 * PX, my + 12.74 * PX);
    let k = std::f32::consts::FRAC_1_SQRT_2;
    let sub = |d: f32| at(sx + d * k * PX, sy + d * k * PX);
    assert_eq!(sub(12.32 - 0.5), 0xFFFFFF);
    assert_eq!(sub(12.32 + 1.9), th.bar);
    assert_eq!(sub(12.32 + 3.83 + 0.77), 0x727272);
    // the chip's outline and its checker: white at the top left of the middle, grey cells 7.5 px
    // across from its middle (the second cell from the left grey in the top row)
    assert_eq!(at(cx, chip.y + 0.75 * PX), 0x727272);
    assert_eq!(at(cx, chip.y + 1.8 * PX), th.bar);
    let row = cy - 2.6 * PX;
    assert_eq!(at(cx - 3.75 * PX, row), 0xFFFFFF);
    assert_eq!(at(cx + 3.75 * PX, row), 0x7F7F7F);
    assert_eq!(at(cx - 14.0 * PX, row), 0x7F7F7F);
    assert_eq!(at(cx - 16.0 * PX, row), 0xFFFFFF);
    assert_eq!(at(cx - 3.75 * PX, cy + 2.6 * PX), 0x7F7F7F);
    // the pill's end inside the outline
    assert_eq!(at(cx - 18.6 * PX, cy + PX), 0x7F7F7F);
    assert_eq!(at(cx - 19.3 * PX, cy + PX), th.bar);
}

#[test]
fn the_colour_wheels_hsv_tags_are_as_measured() {
    // measured: the tags 12 px square a pixel lower than ours stood, their corners rounded 1.5 px, the
    // letters 9 px tall with 2 px stems (ours: the letters 7 units in one stroke, the corners 2.25 px)
    let mut r = Rig::new(LayoutKind::Desktop);
    let (left, _, foot) = wheel_room(&mut r);
    let th = r.ui.theme().colours();
    let shapes = r.frame().shapes;
    let tags: Vec<(f32, f32, f32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, colour, radius, .. }
                if *colour == draw_opaque(th.icon) && (*w - 12.0 * PX).abs() < 1e-3 && *y > foot - 20.0 =>
            {
                Some((*x, *y, *radius))
            }
            _ => None,
        })
        .collect();
    assert_eq!(tags.len(), 3, "{tags:?}");
    for (k, (x, y, radius)) in tags.iter().enumerate() {
        assert!((x - left - (118.0 + 48.0 * k as f32) * PX).abs() < 1e-3, "{tags:?}");
        assert!((y - (foot - 16.0 + PX)).abs() < 1e-3, "{tags:?}");
        assert!((radius - 1.5 * PX).abs() < 1e-3, "{tags:?}");
    }
    for letter in ["H", "S", "V"] {
        let drawn: Vec<(f32, f32)> = shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { x, text, size, colour, .. } if text == letter && *colour == draw_opaque(th.bar) => {
                    Some((*x, *size))
                }
                _ => None,
            })
            .collect();
        assert_eq!(drawn.len(), 2, "{letter}: {drawn:?}");
        assert!(drawn.iter().all(|d| (d.1 - 8.4).abs() < 1e-3), "{letter}: {drawn:?}");
        assert!(((drawn[1].0 - drawn[0].0) - 0.6 * PX).abs() < 1e-3, "{letter}: {drawn:?}");
    }
}

fn draw_opaque(rgb: u32) -> u32 {
    theme::opaque(rgb)
}

#[test]
fn the_colour_sliders_track_rims_carets_and_spin_arrows_are_as_measured() {
    // measured (`#717171` on the red track's black end, `#B07171` on its red end): each track's rim a
    // pixel of the value boxes' see-through grey over its colours, the track 81 px short of the
    // palette's right; the caret `#8F8F8F`, its arms 1.7 px thick at a right angle meeting 0.5 px under
    // the track, cut level 7.14 px under it; the spin arrows 12 px wide and 6 tall, 1.35 px of
    // #BFBFBF, their middle 14.5 px short of the right (ours: a 1.5 px #313131 rim, 82 px short, a
    // #DADADA caret 6 px wide, chevrons 11 px wide 15 px short)
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.set_colour(Rgba::from_rgb_hex(0x000000));
    let (_, right, _) = wheel_room(&mut r);
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 1, tab: 1 });
    let hit = r.rect(Hit::Slider(SliderId::Red));
    let up = r.rect(Hit::Spin(SliderId::Red, true));
    let bar = r.ui.theme().colours().bar;
    let shapes = r.frame().shapes;
    let track = R::new(hit.x, hit.y + 7.0, hit.w, 28.0 / 3.0);
    assert!((track.right() - (right - 81.0 * PX)).abs() < 1e-3, "{track:?} {right}");
    // the track's picture passed over: the rim as it comes out over the bar (the zoom box's
    // measured #848484)
    let at = |x: f32, y: f32| draw::colour_at(&shapes, x, y, UNDER);
    let mid = track.y + track.h / 2.0;
    assert_eq!(at(track.x + 0.5 * PX, mid), 0x848484, "the rim at its left");
    assert_eq!(at(track.x + 1.3 * PX, mid), bar, "the track inside a pixel");
    assert_eq!(at(track.right() - 0.5 * PX, mid), 0x848484, "the rim at its right");
    assert_eq!(at(track.right() + 0.5 * PX, mid), bar, "past it");
    assert_eq!(at(track.x + 40.0, track.y + 0.5 * PX), 0x848484, "its top");
    assert_eq!(at(track.x + 40.0, track.bottom() - 0.5 * PX), 0x848484, "its foot");
    // the caret at the value (none): its tip, its arms, the level cut
    let (mx, b) = (track.x, track.bottom());
    assert_eq!(at(mx, b + 1.5 * PX), 0x8F8F8F, "its tip");
    assert_eq!(at(mx - 4.0 * PX, b + 4.5 * PX), 0x8F8F8F, "its left arm");
    assert_eq!(at(mx + 4.0 * PX, b + 4.5 * PX), 0x8F8F8F, "its right arm");
    assert_eq!(at(mx - 4.0 * PX, b + 2.5 * PX), bar, "over its arm");
    assert_eq!(at(mx, b + 3.0 * PX), bar, "between its arms");
    assert_eq!(at(mx - 6.6 * PX, b + 7.4 * PX), bar, "cut level");
    assert_eq!(at(mx - 6.3 * PX, b + 6.9 * PX), 0x8F8F8F, "its arm's end");
    // the spin arrows
    let cx = up.x + 9.0 * PX;
    assert!((cx - (right - 14.5 * PX)).abs() < 1e-3, "{up:?} {right}");
    for sign in [-1.0f32, 1.0] {
        let (tip, foot) = (mid + sign * 8.63 * PX, mid + sign * 2.63 * PX);
        assert_eq!(at(cx, tip), 0xBFBFBF, "the tip {sign}");
        assert_eq!(at(cx, tip - sign * 3.6 * PX), bar, "between its arms {sign}");
        for side in [-1.0f32, 1.0] {
            assert_eq!(at(cx + side * 5.8 * PX, foot + sign * 0.2 * PX), 0xBFBFBF, "a foot {sign} {side}");
        }
    }
}

#[test]
fn the_colour_sliders_pills_rims_and_gaps_are_the_wheels() {
    // measured: the pill in use in 3.8 px of the focus colour with a 1.5 px gap, the others in 1.54 px
    // of grey with a 3.8 px gap (ours: 4 and 1, 2 and 3)
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 1, tab: 1 });
    let th = r.ui.theme().colours();
    let shapes = r.frame().shapes;
    // the pills (wider than the tool palette's discs)
    let pill = |hit: Hit| r.ui.hits.iter().rev().find(|(b, h)| *h == hit && b.w > 40.0).map(|(b, _)| *b);
    let main = pill(Hit::MainColour).expect("the main colour's pill");
    let sub = pill(Hit::SubColour).expect("the sub colour's pill");
    let at = |x: f32, y: f32| draw::colour_at(&shapes, x, y, UNDER);
    let x = main.x + main.w / 2.0;
    assert_eq!(at(x, main.y + 3.6 * PX), th.focus);
    assert_eq!(at(x, main.y + 3.95 * PX), th.bar);
    assert_eq!(at(x, main.y + 5.2 * PX), th.bar);
    assert_eq!(at(x, main.y + 5.6 * PX), 0x000000);
    let x = sub.x + sub.w / 2.0;
    assert_eq!(at(x, sub.y + 1.3 * PX), th.separator);
    assert_eq!(at(x, sub.y + 1.75 * PX), th.bar);
    assert_eq!(at(x, sub.y + 5.2 * PX), th.bar);
    assert_eq!(at(x, sub.y + 5.6 * PX), 0xFFFFFF);
}

#[test]
fn the_chosen_tile_is_framed_red_on_the_grid_lines_round_it() {
    // measured in the colour set and the colour history: red on the grey lines round the tile, then a
    // pixel of white and one of grey inside the tile (ours had the red a pixel inside the tile)
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Swatch(10));
    for history in [false, true] {
        if history {
            for c in [0xFF3264, 0x2D6EDC, 0x000000] {
                r.e.edit_colours(|cs, _| cs.record(Rgba::from_rgb_hex(c)));
            }
            r.ui.show_palette(&mut r.e, Palette::ColourHistory);
        }
        let hit = if history { Hit::HistorySwatch(0) } else { Hit::Swatch(10) };
        let b = r.rect(hit);
        let shapes = r.frame().shapes;
        let at = |x: f32, y: f32| draw::colour_at(&shapes, x, y, UNDER);
        let (mid_x, mid_y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        for (x, y) in [
            (b.x - 0.5 * PX, mid_y),
            (b.right() + 0.5 * PX, mid_y),
            (mid_x, b.y - 0.5 * PX),
            (mid_x, b.bottom() + 0.5 * PX),
        ] {
            assert_eq!(at(x, y), 0xFF0000, "history {history}: red on the line at {x} {y}");
        }
        assert_eq!(at(b.x + 0.5 * PX, mid_y), 0xFFFFFF, "history {history}: white");
        assert_eq!(at(b.x + 1.5 * PX, mid_y), 0x7F7F7F, "history {history}: grey");
        assert_ne!(at(b.x + 2.5 * PX, mid_y), 0x7F7F7F, "history {history}: the colour");
        assert_eq!(at(b.right() - 0.5 * PX, mid_y), 0xFFFFFF, "history {history}: white at the right");
        assert_eq!(at(b.right() - 1.5 * PX, mid_y), 0x7F7F7F, "history {history}: grey at the right");
    }
}
