//! The light interface: every palette, menu, dialog and popover in it and in the dark one, for words
//! and marks that hardly show and grounds that stay dark; and the widened tool column.

use std::collections::{BTreeMap, BTreeSet};

use super::super::draw::colour_at;
use super::super::palettes;
use super::*;

/// A rig on a small canvas in `theme`: the desktop's window, the tablet's, or the phone upright.
fn rig(kind: LayoutKind, theme: ThemeKind) -> Rig {
    let desktop = kind == LayoutKind::Desktop;
    let mut r = Rig {
        e: Editor::new(Document::new(64, 64, 72)),
        t: Touches::default(),
        ui: Ui::new(if desktop { kind } else { LayoutKind::Tablet }, desktop),
        clock: 0.0,
    };
    let (w, h) = match kind {
        LayoutKind::Desktop => (1707.0, 1019.0),
        LayoutKind::Tablet => (1194.0, 834.0),
        _ => (412.0, 892.0),
    };
    r.ui.set_window(&mut r.e, w, h, 1.0, [0.0; 4]);
    if kind == LayoutKind::Mobile {
        r.ui.act(&mut r.e, &mut r.t, Action::Layout(kind));
    }
    r.ui.act(&mut r.e, &mut r.t, Action::Theme(theme));
    r.frame();
    r
}

fn luma(c: u32) -> f32 {
    let part = |s: u32| ((c >> s) & 0xFF) as f32;
    0.299 * part(16) + 0.587 * part(8) + 0.114 * part(0)
}

/// Grey, or nearly.
fn grey(c: u32) -> bool {
    let p = [(c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF];
    p.iter().max().zip(p.iter().min()).is_some_and(|(a, b)| a - b <= 14)
}

/// How far a word's or an icon's colour stands from its ground at the least (of 255). The faintest
/// measured in the light interface: its greyed icons on its bars, about 50.
const FAINT: f32 = 38.0;

/// What of a mark is looked at: its colour, where, how big, whether it is lettering or an icon.
fn mark(s: &Shape) -> Option<(u32, f32, f32, f32, bool)> {
    match *s {
        Shape::Text { x, y, w, h, colour, ref text, .. } | Shape::TextUp { x, y, w, h, colour, ref text, .. } => {
            (!text.trim().is_empty()).then_some((colour, x + w / 2.0, y + h / 2.0, h, true))
        }
        Shape::Glyph { x, y, w, h, colour, .. } => Some((colour, x + w / 2.0, y + h / 2.0, h, true)),
        Shape::Disc { x, y, r, colour } => Some((colour, x, y, 2.0 * r, false)),
        Shape::Rect { x, y, w, h, colour, .. } if w.min(h) >= 2.0 => {
            Some((colour, x + w / 2.0, y + h / 2.0, w.min(h), false))
        }
        _ => None,
    }
}

/// The faults of the light frame `light`, the same place's dark one beside it.
fn faults(dark: &[Shape], light: &[Shape]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let alike = dark.len() == light.len();
    let in_dark: BTreeSet<u32> = dark.iter().filter_map(mark).map(|m| m.0).collect();
    for (i, s) in light.iter().enumerate() {
        let Some((colour, x, y, size, words)) = mark(s) else { continue };
        let solid = colour >> 24 == 0xFF;
        let ink = colour & 0xFF_FFFF;
        if words {
            let ground = colour_at(&light[..i], x, y, 0xE6E6E6);
            // (a see-through one as it comes out)
            let a = (colour >> 24) as f32 / 255.0;
            if (luma(ink) - luma(ground)).abs() * a < FAINT {
                let what = match s {
                    Shape::Text { text, .. } | Shape::TextUp { text, .. } => format!("{text:?}"),
                    Shape::Glyph { icon, .. } => format!("{icon:?}"),
                    _ => String::new(),
                };
                found.insert(format!("faint {ink:06X} on {ground:06X}: {what}"));
            }
        } else if solid && alike && size >= 6.0 && grey(ink) && luma(ink) < 112.0 && in_dark.contains(&colour) {
            // a ground of the dark interface's grey, the very one it has there
            if dark.get(i).and_then(mark).is_some_and(|d| d.0 == colour) {
                found.insert(format!("dark {ink:06X} {size:.0} across"));
            }
        } else if solid && alike && !words && matches!(s, Shape::Disc { .. }) {
            // a dot that shows in the dark interface and not in this one
            let ground = colour_at(&light[..i], x, y, 0xE6E6E6);
            let was =
                dark.get(i).and_then(mark).map(|d| (luma(d.0) - luma(colour_at(&dark[..i], x, y, 0x3F3F3F))).abs());
            if (luma(ink) - luma(ground)).abs() < 12.0 && was.is_some_and(|w| w > 60.0) {
                found.insert(format!("lost dot {ink:06X} on {ground:06X}"));
            }
        }
    }
    found
}

/// What stays as it is in the light interface: `(the fault's start, why)`.
const KEPT: &[(&str, &str)] = &[];

/// Opens a place in a rig.
type Open = Box<dyn Fn(&mut Rig)>;

/// The places to look at first: the workspace, each palette, each menu, and all the menus' lines open.
fn places(kind: LayoutKind) -> Vec<(String, Open)> {
    let mut v: Vec<(String, Open)> = vec![("the workspace".to_owned(), Box::new(|_: &mut Rig| ()))];
    for p in layout::Palette::all() {
        v.push((format!("palette {}", p.name()), Box::new(move |r| r.ui.show_palette(&mut r.e, p))));
    }
    let r = rig(kind, ThemeKind::Dark);
    fn walk(items: &[menus::Item], v: &mut Vec<(String, Open)>) {
        for it in items {
            if let Some(a) = it.action.filter(|_| it.enabled) {
                // (away from the layout looked at, or back to the other theme)
                if !matches!(a, Action::Layout(_) | Action::Theme(_) | Action::SimpleMode(_)) {
                    v.push((format!("line {}", it.label), Box::new(move |r| r.ui.act(&mut r.e, &mut r.t, a))));
                }
            }
            walk(&it.sub, v);
        }
    }
    let files = build::file_info(&r.ui);
    for m in 0..12 {
        walk(&menus::items(m, &r.e, kind, kind == LayoutKind::Desktop, &files), &mut v);
    }
    v
}

/// Every fault in `kind`'s light interface, each with the first place it shows in.
fn audit(kind: LayoutKind) -> BTreeMap<String, String> {
    let mut all = BTreeMap::new();
    let began = std::time::Instant::now();
    let mut looked = 0;
    let mut note = |place: &str, dark: &mut Rig, light: &mut Rig| {
        let (d, l) = (dark.frame().shapes, light.frame().shapes);
        looked += 1;
        for f in faults(&d, &l) {
            if !KEPT.iter().any(|(start, _)| f.starts_with(start)) {
                all.entry(f).or_insert_with(|| place.to_owned());
            }
        }
    };
    let opened = |open: &Open| {
        let mut v = [ThemeKind::Dark, ThemeKind::Light].map(|t| rig(kind, t));
        for r in &mut v {
            open(r);
            r.frame();
            r.ui.settle_fade();
        }
        v
    };
    // each kind of press once or a few times over: what it opens is looked at too
    let mut pressed: BTreeMap<String, usize> = BTreeMap::new();
    for (name, open) in places(kind) {
        let [mut dark, mut light] = opened(&open);
        note(&name, &mut dark, &mut light);
        let mut hits: Vec<Hit> = Vec::new();
        for (_, h) in &light.ui.hits {
            if *h == Hit::Block || hits.contains(h) {
                continue;
            }
            let key: String = format!("{h:?}").chars().filter(|c| !c.is_ascii_digit()).collect();
            let n = pressed.entry(key).or_default();
            *n += 1;
            if *n <= 3 {
                hits.push(*h);
            }
        }
        for h in hits {
            let [mut dark, mut light] = opened(&open);
            for r in [&mut dark, &mut light] {
                if let Some((x, y)) = r.find(h) {
                    r.click_at(x, y);
                    // (away again: nothing lit under the pointer)
                    r.ui.hover = None;
                    r.frame();
                    r.ui.settle_fade();
                }
            }
            // (a press that changed the theme or the layout has its own place)
            if light.ui.theme() == ThemeKind::Light && dark.ui.theme() == ThemeKind::Dark {
                note(&format!("{name}, {h:?}"), &mut dark, &mut light);
            }
        }
    }
    println!("{kind:?}: {looked} places in {:.1} s", began.elapsed().as_secs_f32());
    all
}

fn none_of(kind: LayoutKind) {
    let all = audit(kind);
    let said: Vec<String> = all.iter().map(|(f, p)| format!("{f} — {p}")).collect();
    assert!(said.is_empty(), "{} faults\n{}", said.len(), said.join("\n"));
}

#[test]
fn nothing_hardly_shows_in_the_light_desktop_layout() {
    none_of(LayoutKind::Desktop);
}

#[test]
fn nothing_hardly_shows_in_the_light_tablet_layout() {
    none_of(LayoutKind::Tablet);
}

#[test]
fn nothing_hardly_shows_in_the_light_phone_layout() {
    none_of(LayoutKind::Mobile);
}

/// The tablet with its tool column `w` wide.
fn widened(w: f32, theme: ThemeKind) -> Rig {
    let mut r = rig(LayoutKind::Tablet, theme);
    r.ui.widen(&mut r.e, Palette::Tool, w);
    r.frame();
    r
}

/// The tools' rows, each its tools' places from left to right.
fn tool_rows(r: &mut Rig) -> Vec<Vec<R>> {
    r.frame();
    let mut rows: Vec<Vec<R>> = Vec::new();
    for (b, _) in r.ui.hits.iter().filter(|(_, h)| matches!(h, Hit::Tool(_))) {
        match rows.last_mut().filter(|row| row.last().is_some_and(|l| (l.y - b.y).abs() < 0.01)) {
            Some(row) => row.push(*b),
            None => rows.push(vec![*b]),
        }
    }
    rows
}

#[test]
fn a_widened_tool_palette_sets_its_tools_side_by_side_as_many_as_fit() {
    // measured on the iPad: 2 at 58 units, 6 at 168; the narrow columns' one (40 on the tablet, 42.7 on
    // the desktop)
    for (w, want) in [(30.0, 1), (40.0, 1), (42.7, 1), (57.0, 1), (58.0, 2), (83.0, 2), (84.0, 3), (168.0, 6)] {
        assert_eq!(palettes::tools_across(w), want, "{w}");
    }
    let mut narrow = widened(40.0, ThemeKind::Light);
    assert!(tool_rows(&mut narrow).iter().all(|row| row.len() == 1));
    let mut wide = widened(168.0, ThemeKind::Light);
    let rows = tool_rows(&mut wide);
    let left = rows[0][0].x - 3.0;
    assert_eq!(rows.iter().map(Vec::len).max(), Some(6), "{rows:?}");
    for row in &rows {
        for (k, b) in row.iter().enumerate() {
            // (a slot whose tool isn't there yet takes no press: the next stands where it would)
            let slot = (b.x - left - 3.0) / 27.0;
            assert!((slot - slot.round()).abs() < 0.01 && slot.round() as usize >= k, "{row:?}");
            assert!(b.right() <= left + 168.0 + 0.01);
        }
    }
    // every tool of the narrow column is there still, and takes its press
    let count = |rows: &[Vec<R>]| rows.iter().map(Vec::len).sum::<usize>();
    assert_eq!(count(&rows), count(&tool_rows(&mut narrow)));
    wide.click(Hit::Tool(4));
    assert_eq!(wide.e.tools().tool().map(|t| t.name.as_str()), Some("Eraser"));
}

#[test]
fn a_line_parts_the_groups_of_a_widened_tool_palette() {
    let mut r = widened(58.0, ThemeKind::Light);
    let rows = tool_rows(&mut r);
    let left = rows[0][0].x - 3.0;
    let lines: Vec<R> = r
        .frame()
        .shapes
        .iter()
        .filter_map(|s| match *s {
            Shape::Rect { x, y, w, h, colour, .. } if (x - left - 4.0).abs() < 0.01 && (h - 1.0).abs() < 0.01 => {
                (colour & 0xFF_FFFF == 0xBDBDBD).then_some(R::new(x, y, w, h))
            }
            _ => None,
        })
        .collect();
    let groups = palettes::SLOTS.iter().filter(|s| s.group_end).count();
    assert!(lines.len() >= groups.saturating_sub(1) && !lines.is_empty(), "{lines:?} for {groups} groups");
    assert!(lines.iter().all(|l| (l.w - 51.0).abs() < 0.01), "{lines:?}");
    // a group starts a row of its own: no row runs over a line
    assert!(rows.iter().flatten().all(|b| lines.iter().all(|l| b.bottom() <= l.y + 1.01 || b.y >= l.y - 0.01)));
}

#[test]
fn the_colours_of_a_widened_tool_palette_are_three_pills_in_a_row() {
    let mut r = widened(168.0, ThemeKind::Light);
    let [main, sub, clear] = [Hit::MainColour, Hit::SubColour, Hit::ClearColour].map(|h| r.rect(h));
    let left = main.x;
    // measured: 81, 40 and 40 units wide, 3.5 apart, 30 tall (ours to a quarter unit)
    for (b, x, w) in [(main, 0.0, 80.5), (sub, 84.0, 40.25), (clear, 127.75, 40.25)] {
        assert!((b.x - left - x).abs() < 0.3 && (b.w - w).abs() < 0.3 && (b.h - 30.0).abs() < 0.01, "{b:?}");
        assert!((b.y - main.y).abs() < 0.01);
    }
    // nothing of the colours under them, and each takes its press
    r.click(Hit::SubColour);
    assert!(r.ui.sub_active);
    r.click(Hit::ClearColour);
    assert!(r.e.clear_colour());
    // the one in use in the blue ring
    let shapes = r.frame().shapes;
    let rim = |b: R| colour_at(&shapes, b.x + 1.0, b.y + b.h / 2.0, 0);
    assert_eq!(rim(clear), theme::LIGHT.focus);
    assert_ne!(rim(main), theme::LIGHT.focus);
    // the two-column width keeps the round ones, the main one over the sub one
    let mut r = widened(58.0, ThemeKind::Light);
    let (main, clear) = (r.rect(Hit::MainColour), r.rect(Hit::ClearColour));
    assert!(clear.y > main.y + 30.0, "{main:?} {clear:?}");
}

#[test]
fn the_tools_of_a_low_widened_palette_scroll_over_the_colours() {
    let mut r = widened(58.0, ThemeKind::Light);
    r.ui.set_window(&mut r.e, 1194.0, 420.0, 1.0, [0.0; 4]);
    let main = r.rect(Hit::MainColour);
    let shown = tool_rows(&mut r);
    assert!(main.bottom() <= 420.0, "{main:?}");
    assert!(shown.iter().flatten().filter(|b| b.y < main.y).count() >= 4);
}

#[test]
fn the_tool_sliders_stand_side_by_side_where_there_is_room() {
    assert!(!palettes::sliders_beside(47.0) && !palettes::sliders_beside(58.0) && palettes::sliders_beside(168.0));
    let of = |w: f32| {
        let mut r = rig(LayoutKind::Tablet, ThemeKind::Light);
        r.ui.widen(&mut r.e, Palette::ToolSlider, w);
        (r.rect(Hit::Slider(SliderId::BrushSize)), r.rect(Hit::Slider(SliderId::Opacity)), r)
    };
    let (size, opacity, _) = of(58.0);
    assert!(opacity.y > size.bottom() && (size.x - opacity.x).abs() < 0.01, "{size:?} {opacity:?}");
    let (wide, beside, mut r) = of(168.0);
    assert!((wide.y - beside.y).abs() < 0.01 && (wide.h - beside.h).abs() < 0.01, "{wide:?} {beside:?}");
    // measured: their middles a quarter and three quarters across
    assert!((wide.w - 84.0).abs() < 0.01 && (beside.x - wide.x - 84.0).abs() < 0.01, "{wide:?} {beside:?}");
    // each fills the height the two shared
    assert!(wide.h > size.h + opacity.h, "{} against {} and {}", wide.h, size.h, opacity.h);
    // and a press on either moves its own
    let (px, op) = (r.e.settings().size_px(), r.e.settings().ink.opacity);
    let (x, y) = (beside.x + beside.w / 2.0, beside.y + beside.h * 0.5);
    r.click_at(x, y);
    assert_eq!(r.e.settings().size_px(), px);
    assert_ne!(r.e.settings().ink.opacity, op);
}

#[test]
fn a_list_of_many_brushes_has_the_short_rows_on_the_tablet() {
    let full = layout::Metrics::of(layout::InterfaceSize::Touch).sub_row;
    // measured on the iPad: 24 units a row in a list 435 tall of more rows than it shows
    assert_eq!(palettes::sub_row_pitch(full, true, 435.0, 27), 24.0);
    assert_eq!(palettes::sub_row_pitch(full, true, 435.0, 4), full);
    assert_eq!(palettes::sub_row_pitch(full, false, 435.0, 27), full);
}

#[test]
fn the_size_palettes_dots_are_black_in_the_light_interface_and_white_in_the_dark() {
    for (theme, want) in [(ThemeKind::Light, 0x000000), (ThemeKind::Dark, 0xFFFFFF)] {
        let mut r = rig(LayoutKind::Tablet, theme);
        r.ui.show_palette(&mut r.e, Palette::BrushSize);
        // (a small one: its dot whole over the greyed part)
        let cell = r.rect(Hit::BrushPreset(6));
        let shapes = r.frame().shapes;
        let dot = shapes.iter().find_map(|s| match *s {
            Shape::Disc { x, y, colour, .. } if cell.contains(x, y) => Some(colour & 0xFF_FFFF),
            _ => None,
        });
        assert_eq!(dot, Some(want), "{theme:?}");
    }
}

#[test]
fn the_documents_tabs_take_the_light_interfaces_colours() {
    let mut r = rig(LayoutKind::Tablet, ThemeKind::Light);
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let tabs = [0, 1].map(|i| r.rect(Hit::Act(Action::SwitchDoc(i))));
    let shapes = r.frame().shapes;
    let at = |b: R| colour_at(&shapes, b.x + 3.0, b.y + b.h / 2.0, 0);
    assert_eq!(at(tabs[1]), theme::LIGHT.chosen, "the one shown");
    assert_eq!(at(tabs[0]), theme::LIGHT.bar);
}

#[test]
fn the_tool_sliders_former_name_still_finds_the_palette() {
    assert_eq!(Palette::ToolSlider.name(), "Tool Sliders");
    for name in ["Tool Slider", "Tool Sliders"] {
        assert_eq!(Palette::named(name), Some(Palette::ToolSlider), "{name}");
    }
}
