//! The desktop menus' lines, separators, marks and shadow where the measured ones stand (150 %).

use super::*;

/// The desktop app at 150 %, in the measured window.
fn desktop() -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.0, 1492.0, 1.5, [0.0; 4]);
    r.frame();
    r
}

fn px(v: f32) -> f32 {
    v * 1.5
}

fn whole(v: f32) -> bool {
    (px(v) - px(v).round()).abs() < 1e-3
}

/// The open menu's panel and its lines' boxes, by line (a submenu's lines when `sub` names its
/// parent line), from the last frame.
fn panel(r: &mut Rig, sub: Option<u8>) -> (R, Vec<(u8, R)>) {
    r.frame();
    let mut lines: Vec<(u8, R)> =
        r.ui.hits
            .iter()
            .filter_map(|(b, h)| match (h, sub) {
                (Hit::MenuItem(i, None), None) => Some((*i, *b)),
                (Hit::MenuItem(p, Some(i)), Some(s)) if *p == s => Some((*i, *b)),
                _ => None,
            })
            .collect();
    lines.sort_by_key(|l| l.0);
    let (first, last) = (lines[0].1, lines[lines.len() - 1].1);
    // a line's box runs a unit in from the panel's sides; the panel 4 px over the first line's top
    // and under the last line's foot
    let room = 4.0 / 1.5;
    let p = R::new(first.x - 1.0, first.y - room, first.w + 2.0, last.bottom() + room - first.y + room);
    (p, lines)
}

/// The frame's filled rectangles in `colour` within `area`, laid after the panel `area` itself (the
/// palettes under it left out).
fn rects(f: &UiFrame, colour: u32, area: R) -> Vec<R> {
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    let from = f
        .shapes
        .iter()
        .position(|s| {
            matches!(*s, Shape::Rect { x, y, w, h, .. } if near(x, area.x) && near(y, area.y) && near(w, area.w) && near(h, area.h))
        })
        .expect("the panel");
    f.shapes[from + 1..]
        .iter()
        .filter_map(|s| match *s {
            Shape::Rect { x, y, w, h, colour: c, .. } if c == colour && area.contains(x + w / 2.0, y + h / 2.0) => {
                Some(R::new(x, y, w, h))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_desktop_menus_lines_stand_on_whole_pixels_as_tall_as_measured() {
    let mut r = desktop();
    // measured at 150 % (the menus' rims, top to foot): every line 33 px, a separator 8, 4 px over
    // the first line and under the last (each rim's pixel counted); Edit to Window, whose lines are
    // the measured ones
    for (menu, tall) in
        [(1u8, 1112.0), (2, 947.0), (3, 535.0), (4, 898.0), (5, 469.0), (6, 1071.0), (7, 280.0), (8, 1276.0)]
    {
        r.ui.open_menu(menu);
        let (p, lines) = panel(&mut r, None);
        assert!((px(p.y) - 33.0).abs() < 1e-3, "menu {menu}: {p:?}");
        // on whole pixels across too, as the measured panels stand
        assert!(whole(p.x) && whole(p.w), "menu {menu}: {p:?}");
        assert!((px(p.h) - tall).abs() < 1e-2, "menu {menu}: {} px, measured {tall}", px(p.h));
        for (i, b) in &lines {
            assert!(whole(b.y) && (px(b.h) - 33.0).abs() < 1e-3, "menu {menu} line {i}: {b:?}");
        }
    }
    // the Animation menu's separators: a pixel's line 3 px down each, from 54 px in from the panel's
    // left to 3 px short of its right (measured: rows 208, 315, 389 and 562 with the rim at 69, 36 px
    // lower than ours; x 273-525 in a panel 219-528)
    r.ui.open_menu(3);
    let (p, _) = panel(&mut r, None);
    let f = r.frame();
    let th = r.ui.theme.colours();
    let rules = rects(&f, theme::opaque(th.separator), p);
    // and its shadow laid under it, darkest beside its right rim (see the shadow's own test)
    let beside = (px(p.right()) + 0.5) / 1.5;
    let mid = p.y + p.h / 2.0;
    let dark = f.shapes.iter().any(|s| {
        matches!(*s, Shape::Rect { x, y, w, h, colour, .. }
            if colour == 114 << 24 && R::new(x, y, w, h).contains(beside, mid))
    });
    assert!(dark, "no shadow beside {p:?}");
    let rows: Vec<f32> = rules.iter().map(|s| px(s.y).round()).collect();
    assert_eq!(rows, vec![172.0, 279.0, 353.0, 526.0], "{rules:?}");
    for s in &rules {
        assert!(whole(s.y) && (px(s.h) - 1.0).abs() < 1e-3, "{s:?}");
        assert!((px(s.x - p.x) - 54.0).abs() < 1e-3 && (px(p.right() - s.right()) - 3.0).abs() < 1e-3, "{s:?}");
    }
}

#[test]
fn the_desktop_menus_lit_line_and_submenu_stand_as_measured() {
    let mut r = desktop();
    // measured at 150 %: the Filter menu's Sharpen lit 4 px in from either rim's outer pixel, rows
    // 312-344 (276-308 in ours); its submenu's top rim on the lit line's top, its left rim 3 px inside
    // its parent's right rim, its first line 4 px under its top
    r.ui.open_menu(7);
    let items = build::menu_items(&r.ui, &r.e, 7);
    let sharpen = items.iter().position(|it| it.label.starts_with("Sharpen")).expect("Sharpen") as u8;
    // the pointer on it (the rig's presses are units; the pointer's moves pixels)
    let (x, y) = r.find(Hit::MenuItem(sharpen, None)).expect("Sharpen's line");
    r.ui.hover(&mut r.e, px(x), px(y));
    let (p, lines) = panel(&mut r, None);
    let line = lines.iter().find(|l| l.0 == sharpen).expect("the line").1;
    assert!((px(line.y) - 276.0).abs() < 1e-3, "{line:?}");
    let f = r.frame();
    let th = r.ui.theme.colours();
    let lit = rects(&f, theme::opaque(th.chosen), p);
    assert_eq!(lit.len(), 1, "{lit:?}");
    let b = lit[0];
    assert!((px(b.y) - 276.0).abs() < 1e-3 && (px(b.h) - 33.0).abs() < 1e-3, "{b:?}");
    assert!((px(b.x - p.x) - 4.0).abs() < 1e-3 && (px(p.right() - b.right()) - 4.0).abs() < 1e-3, "{b:?} in {p:?}");
    let (sub, sub_lines) = panel(&mut r, Some(sharpen));
    assert!((px(sub.y) - 276.0).abs() < 1e-3 && whole(sub.x) && whole(sub.w), "{sub:?}");
    assert!((px(p.right() - sub.x) - 4.0).abs() < 1e-3, "{sub:?} beside {p:?}");
    assert!((px(sub_lines[0].1.y) - 280.0).abs() < 1e-3, "{:?}", sub_lines[0]);
}

#[test]
fn the_desktop_menus_words_stand_off_their_lines_box_as_measured() {
    // measured at 150 % against the reference's ink, the system's face: the labels 2 px left of
    // where 58.5 px in sets them, the keys 2 px right of 60 px short of the right edge, both 2 px
    // higher than the line's middle sets them; the built-in face (the tests') sets its words 2 px
    // higher and 1 px further left in the same box (the menu bar's titles), so moves them less: its
    // labels 1 px left, its keys 2 px right, neither up or down
    let mut r = desktop();
    r.ui.open_menu(4);
    let (p, lines) = panel(&mut r, None);
    let items = build::menu_items(&r.ui, &r.e, 4);
    let f = r.frame();
    let first = lines[0].1;
    let text = |words: &str| -> Option<R> {
        f.shapes.iter().find_map(|s| match s {
            Shape::Text { x, y, w, h, text, .. } if text == words && *y > 20.0 => Some(R::new(*x, *y, *w, *h)),
            _ => None,
        })
    };
    let label = text(&items[0].label).expect("the first line's words");
    assert!((px(label.x - p.x) - 57.5).abs() < 1e-3 && (label.y - first.y).abs() < 1e-3, "{label:?} in {p:?}");
    assert_eq!(items[0].keys, "Ctrl+Shift+N");
    let keys = text(items[0].keys).expect("its keys");
    assert!((px(p.right() - keys.right()) - 58.0).abs() < 1e-3 && (keys.y - first.y).abs() < 1e-3, "{keys:?} in {p:?}");
}

/// The measured greys of a mark, white (#DADADA) on the menus' #4E4E4E: (row, first column, the
/// row's greys from there); every other pixel the ground's.
type Greys = &'static [(u32, u32, &'static [u32])];

/// The submenu chevron of the Animation menu's Animation curve(F) (its line from row 172, the panel's
/// right edge at 529): rows 180-195, as captured.
const ARROW: Greys = &[
    (180, 510, &[100]),
    (181, 510, &[215, 180, 81]),
    (182, 510, &[141, 218, 180, 81]),
    (183, 511, &[141, 218, 180, 81]),
    (184, 512, &[141, 218, 180, 81]),
    (185, 513, &[141, 218, 180, 81]),
    (186, 514, &[141, 218, 180, 81]),
    (187, 515, &[141, 218, 180]),
    (188, 515, &[141, 218, 180]),
    (189, 514, &[141, 218, 180, 81]),
    (190, 513, &[141, 218, 180, 81]),
    (191, 512, &[141, 218, 180, 81]),
    (192, 511, &[141, 218, 180, 81]),
    (193, 510, &[141, 218, 180, 81]),
    (194, 510, &[215, 180, 81]),
    (195, 510, &[100]),
];

/// The View menu's tick on Scroll Bar (its line from row 378, the panel's left at 487): rows
/// 387-400, as captured.
const TICK: Greys = &[
    (387, 515, &[84, 153, 127]),
    (388, 515, &[166, 218, 218, 84]),
    (389, 514, &[125, 218, 218, 186]),
    (390, 513, &[85, 202, 218, 218, 109]),
    (391, 513, &[162, 218, 218, 149]),
    (392, 512, &[122, 218, 218, 190]),
    (393, 505, &[98, 120, 78, 78, 78, 78, 81, 199, 218, 218, 113]),
    (394, 505, &[207, 218, 154, 78, 78, 78, 158, 218, 218, 153]),
    (395, 505, &[204, 218, 218, 137, 78, 118, 218, 218, 193]),
    (396, 505, &[114, 218, 218, 218, 121, 195, 218, 218, 116]),
    (397, 506, &[130, 218, 218, 215, 218, 218, 157]),
    (398, 507, &[147, 218, 218, 218, 197, 80]),
    (399, 508, &[163, 218, 218, 120]),
    (400, 509, &[149, 135]),
];

/// `icon`'s picture 24 px square with its top left at (`x0`, `y0`) laid in #DADADA on #4E4E4E against
/// the measured greys: the most any pixel is off, in levels.
fn off_by(icon: Icon, x0: u32, y0: u32, greys: Greys) -> u32 {
    let m = icons::mask(icon, 24);
    let mut worst = 0;
    for j in 0..24u32 {
        for i in 0..24u32 {
            let (x, y) = (x0 + i, y0 + j);
            let want = greys
                .iter()
                .find(|(row, from, g)| *row == y && x >= *from && x < from + g.len() as u32)
                .map_or(78, |(_, from, g)| g[(x - from) as usize]);
            let a = u32::from(m[(j * 24 + i) as usize]);
            let got = (218 * a + 78 * (255 - a) + 127) / 255;
            worst = worst.max(got.abs_diff(want));
        }
    }
    worst
}

#[test]
fn the_desktop_menus_chevron_and_tick_are_the_measured_pixels_in_their_measured_places() {
    // the pictures: the captured greys within a few levels (two round-ended strokes each, fitted)
    assert!(off_by(Icon::MenuArrow, 501, 176, ARROW) <= 1, "{}", off_by(Icon::MenuArrow, 501, 176, ARROW));
    assert!(off_by(Icon::MenuTick, 499, 382, TICK) <= 4, "{}", off_by(Icon::MenuTick, 499, 382, TICK));
    // their squares: the chevron's 28 px in from the panel's right edge, the tick's 12 px in from
    // its left, both 4 px down their line, 24 px a side, on whole pixels (the grid's units pixels)
    let mut r = desktop();
    let marks = |r: &mut Rig, icon: Icon| -> Vec<R> {
        r.frame()
            .shapes
            .iter()
            .filter_map(|s| match *s {
                Shape::Glyph { x, y, w, h, icon: i, .. } if i == icon => Some(R::new(x, y, w, h)),
                _ => None,
            })
            .collect()
    };
    r.ui.open_menu(3);
    let (p, lines) = panel(&mut r, None);
    let items = build::menu_items(&r.ui, &r.e, 3);
    let arrows = marks(&mut r, Icon::MenuArrow);
    let with_sub = items.iter().filter(|it| !it.sub.is_empty()).count();
    assert!(with_sub > 4 && arrows.len() == with_sub, "{} of {with_sub}", arrows.len());
    let edge = px(p.right()).round();
    for b in &arrows {
        let line = lines.iter().map(|l| l.1).find(|l| (b.y - l.y) > 0.0 && b.y < l.bottom()).expect("its line");
        assert!(whole(b.x) && whole(b.y) && (px(b.w) - 24.0).abs() < 1e-3, "{b:?}");
        assert!((edge - px(b.x) - 28.0).abs() < 1e-3 && (px(b.y - line.y) - 4.0).abs() < 1e-3, "{b:?} {line:?}");
    }
    r.ui.open_menu(6);
    let (p, lines) = panel(&mut r, None);
    let ticks = marks(&mut r, Icon::MenuTick);
    assert!(!ticks.is_empty(), "the View menu ticks its launchers");
    for b in &ticks {
        let line = lines.iter().map(|l| l.1).find(|l| (b.y - l.y) > 0.0 && b.y < l.bottom()).expect("its line");
        assert!(whole(b.x) && whole(b.y) && (px(b.w) - 24.0).abs() < 1e-3, "{b:?}");
        assert!((px(b.x - p.x) - 12.0).abs() < 1e-3 && (px(b.y - line.y) - 4.0).abs() < 1e-3, "{b:?} {line:?}");
    }
}

#[test]
fn the_desktop_menus_shadow_darkens_the_measured_pixels() {
    // measured at 150 % beside and under the Sharpen submenu (rims 771-1010 x 312-418) over #2D2D2D,
    // and under the Animation menu (rims 219-528 x 69-603) over #4E4E4E
    let shade = |panel: R, x: u32, y: u32, ground: u32| {
        let mut out = draw::Out::default();
        build::menu_shadow(&mut out, panel, 1.0 / 1.5);
        draw::colour_at(&out.shapes, (x as f32 + 0.5) / 1.5, (y as f32 + 0.5) / 1.5, ground) & 0xFF
    };
    let at = |l: f32, t: f32, r: f32, b: f32| R::new(l / 1.5, t / 1.5, (r + 1.0 - l) / 1.5, (b + 1.0 - t) / 1.5);
    let sub = at(771.0, 312.0, 1010.0, 418.0);
    let row = |y: u32, x0: u32, n: u32| (x0..x0 + n).map(|x| shade(sub, x, y, 0x2D2D2D)).collect::<Vec<_>>();
    let col = |x: u32, y0: u32, n: u32| (y0..y0 + n).map(|y| shade(sub, x, y, 0x2D2D2D)).collect::<Vec<_>>();
    // beside: five columns fading out
    assert_eq!(row(380, 1011, 6), vec![25, 30, 37, 43, 44, 45]);
    // its top 5 px under the panel's, the corner as dark as its nearer edge makes it
    assert_eq!(col(1011, 316, 6), vec![45, 44, 43, 37, 30, 25]);
    assert_eq!(row(317, 1011, 6), vec![44, 44, 44, 44, 44, 45]);
    assert_eq!(row(319, 1011, 6), vec![37, 37, 37, 43, 44, 45]);
    // under: from 5 px in from the panel's left, and its far corner
    assert_eq!(row(419, 775, 7), vec![45, 44, 43, 37, 30, 25, 25]);
    assert_eq!(row(420, 1011, 6), vec![30, 30, 37, 43, 44, 45]);
    assert_eq!(row(423, 1011, 6), vec![44, 44, 44, 44, 44, 45]);
    assert_eq!(col(1011, 419, 6), vec![25, 30, 37, 43, 44, 45]);
    // over the menus' own grey
    let anim = at(219.0, 69.0, 528.0, 603.0);
    let under: Vec<u32> = (604..610).map(|y| shade(anim, 400, y, 0x4E4E4E)).collect();
    assert_eq!(under, vec![0x2B, 0x34, 0x41, 0x4A, 0x4D, 0x4E]);
}

#[test]
fn the_desktop_menus_are_as_wide_as_measured() {
    // measured at 150 %, rim to rim: the menu bar's menus whose lines are the measured ones (Edit to
    // Window), the Edit menu's Transform and the Filter menu's Sharpen submenus and the Color History
    // palette's menu, their words in the system's face (Windows' Segoe UI)
    let mut r = desktop();
    r.ui.show_palette(&mut r.e, crate::ui::layout::Palette::ColourHistory);
    // in the app: as wide as the rule makes it in the face it draws in, on whole pixels
    let drawn = |w: &str| build::menu_text_width() * build::text_width_unkerned(w, crate::ui::layout::TEXT);
    for menu in [1u8, 4, 7] {
        r.ui.open_menu(menu);
        let (p, _) = panel(&mut r, None);
        let items = build::menu_items(&r.ui, &r.e, menu);
        let want = px(build::desktop_menu_width(&items, drawn)).round();
        assert!((px(p.w) - want).abs() < 1e-3, "menu {menu}: {} px, the rule {want}", px(p.w));
    }
    // in the measured face, where the system has it
    let face = std::env::var_os("WINDIR")
        .and_then(|d| std::fs::read(std::path::PathBuf::from(d).join("Fonts").join("segoeui.ttf")).ok());
    let Some(face) = face else {
        eprintln!("no system face: the measured widths left unchecked");
        return;
    };
    let segoe = |w: &str| {
        craftstudiopaint_engine::text::face_advance(&face, w, crate::ui::layout::TEXT, false)
            .expect("the system's face")
    };
    let wide = |items: &[crate::ui::menus::Item]| px(build::desktop_menu_width(items, segoe)).round();
    for (menu, want) in
        [(1u8, 457.0), (2, 356.0), (3, 310.0), (4, 449.0), (5, 426.0), (6, 428.0), (7, 218.0), (8, 358.0)]
    {
        assert_eq!(wide(&build::menu_items(&r.ui, &r.e, menu)), want, "menu {menu}");
    }
    let sub = |menu: u8, label: &str| {
        let items = build::menu_items(&r.ui, &r.e, menu);
        items.into_iter().find(|it| it.label == label).expect("the line").sub
    };
    assert_eq!(wide(&sub(1, "Transform")), 382.0);
    assert_eq!(wide(&sub(7, "Sharpen")), 240.0);
    assert_eq!(wide(&build::menu_items(&r.ui, &r.e, crate::ui::HISTORY_MENU)), 399.0);
}
