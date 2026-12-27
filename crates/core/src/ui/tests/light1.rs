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

/// The clip each of `shapes` is drawn in, as [`colour_at`] takes them (none: the whole window).
fn clips(shapes: &[Shape]) -> Vec<Option<R>> {
    let mut now = None;
    let of = |s: &Shape| {
        match *s {
            Shape::Clip { x, y, w, h } => now = Some(R::new(x, y, w, h)),
            Shape::Unclip => now = None,
            _ => {}
        }
        now
    };
    shapes.iter().map(of).collect()
}

/// The colour under shape `i` at (x, y), none over a picture: from the last square that covers the
/// place on, not from the window's first shape ([`colour_at`] over all of them took most of the time).
fn ground(shapes: &[Shape], clip: &[Option<R>], i: usize, x: f32, y: f32, under: u32) -> Option<u32> {
    let shown = |k: usize| clip[k].is_none_or(|c| c.contains(x, y));
    let covers = |k: usize| match shapes[k] {
        Shape::Rect { x: rx, y: ry, w, h, colour, radius } => {
            colour >> 24 == 0xFF
                && shown(k)
                && R::new(rx + radius, ry + radius, w - 2.0 * radius, h - 2.0 * radius).contains(x, y)
        }
        _ => false,
    };
    let from = (0..i).rev().find(|k| covers(*k)).unwrap_or(0);
    let mut c = under;
    for k in (from..i).filter(|k| shown(*k)) {
        match shapes[k] {
            Shape::Image { x: rx, y: ry, w, h, .. } if R::new(rx, ry, w, h).contains(x, y) => return None,
            Shape::Clip { .. } | Shape::Unclip => {}
            _ => c = colour_at(std::slice::from_ref(&shapes[k]), x, y, c),
        }
    }
    Some(c)
}

/// The faults of the light frame `light`, the same place's dark one beside it; `colours` are the places
/// of the colour palettes' cells, whose darkness is the drawing's.
fn faults(dark: &[Shape], light: &[Shape], colours: &[R]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let alike = dark.len() == light.len();
    let (clip, dark_clip) = (clips(light), clips(dark));
    for (i, s) in light.iter().enumerate() {
        let Some((colour, x, y, size, words)) = mark(s) else { continue };
        if clip[i].is_some_and(|c| !c.contains(x, y)) {
            continue;
        }
        let solid = colour >> 24 == 0xFF;
        let ink = colour & 0xFF_FFFF;
        let was = dark.get(i).filter(|_| alike).and_then(mark);
        if words {
            let Some(under) = ground(light, &clip, i, x, y, 0xE6E6E6) else { continue };
            // (a see-through one as it comes out)
            let a = (colour >> 24) as f32 / 255.0;
            if (luma(ink) - luma(under)).abs() * a < FAINT {
                let what = match s {
                    Shape::Text { text, .. } | Shape::TextUp { text, .. } => format!("{text:?}"),
                    Shape::Glyph { icon, .. } => format!("{icon:?}"),
                    _ => String::new(),
                };
                found.insert(format!("faint {ink:06X} on {under:06X}: {what}"));
            }
        } else if solid
            && grey(ink)
            && was.is_some_and(|d| d.0 == colour)
            && size >= 6.0
            && (3.0..112.0).contains(&luma(ink))
            && !colours.iter().any(|c| c.contains(x, y))
        {
            // a ground of the dark interface's grey, the very one it has there (black is the colour
            // drawn with)
            found.insert(format!("dark {ink:06X} {size:.0} across"));
        }
        if let (true, true, Some(d), Shape::Disc { .. }) = (solid, grey(ink), was, s) {
            // a dot that shows in the dark interface and not in this one
            let far = |c: u32, under: Option<u32>| under.map(|u| (luma(c) - luma(u)).abs());
            if far(ink, ground(light, &clip, i, x, y, 0xE6E6E6)).is_some_and(|v| v < 12.0)
                && far(d.0, ground(dark, &dark_clip, i, x, y, 0x3F3F3F)).is_some_and(|v| v > 60.0)
            {
                found.insert(format!("lost dot {ink:06X}"));
            }
        }
    }
    found
}

/// What stays as it is in the light interface: the fault's start, and why.
const KEPT: &[(&str, &str)] = &[
    ("dark 606060", "the grids' lines between the colours (their light grey not measured: GUESS)"),
    ("dark 222222 17", "a layer's picture's rim, the same in both on the desktop (measured)"),
    ("dark 222222 18", "the paper's mark's rim, the same in both on the desktop (measured)"),
    ("dark 4D4D4D 8", "a tone's own grey"),
    ("dark 4D4D4D 10", "a tone's own grey"),
    ("dark 111418", "a gradient's own colour"),
    ("faint 75CD62 on B3CBE0: ExpressionGreen", "a part of the coloured picture"),
];

/// Opens a place in a rig.
type Open = Box<dyn Fn(&mut Rig) + Send + Sync>;

/// The layer palette shown with four layers, three of them chosen: a chosen one's row.
fn several_layers(r: &mut Rig) -> Hit {
    let a = r.e.layer();
    let [b, c, _] = [(); 3].map(|()| r.e.add_layer());
    r.e.select_layer(b);
    assert!(r.e.toggle_selected(a) && r.e.toggle_selected(c));
    r.ui.show_palette(&mut r.e, Palette::Layer);
    Hit::LayerRow(b)
}

/// The places to look at first: the workspace, each palette, and all the menus' lines open.
fn places(kind: LayoutKind) -> Vec<(String, Open)> {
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
    let mut v: Vec<(String, Open)> = vec![("the workspace".to_owned(), Box::new(|_: &mut Rig| ()))];
    for p in layout::Palette::all() {
        v.push((format!("palette {}", p.name()), Box::new(move |r| r.ui.show_palette(&mut r.e, p))));
    }
    let r = rig(kind, ThemeKind::Light);
    let files = build::file_info(&r.ui);
    for m in 0..12 {
        walk(&menus::items(m, &r.e, kind, kind == LayoutKind::Desktop, &files), &mut v);
    }
    // three layers chosen, then dragged together (the rows that go along at the pointer)
    v.push((
        "several layers chosen".to_owned(),
        Box::new(|r| {
            several_layers(r);
        }),
    ));
    v.push((
        "several layers dragged".to_owned(),
        Box::new(|r| {
            let row = several_layers(r);
            let (x, y) = r.find(row).unwrap();
            r.ev(Phase::Down, x, y);
            for k in 1..=4 {
                r.ev(Phase::Move, x, y + 8.0 * k as f32);
                r.frame();
            }
            assert!(r.ui.layer_drag.is_some() || r.ui.mobile_shown());
        }),
    ));
    v
}

type Faults = BTreeMap<String, String>;

/// What shows in `r` now, looked at in both themes.
fn look(r: &mut Rig, place: &str, all: &mut Faults) {
    // (nothing lit under the pointer, nothing coming up)
    r.ui.hover = None;
    r.frame();
    r.ui.settle_fade();
    let [dark, light] = [ThemeKind::Dark, ThemeKind::Light].map(|t| {
        r.ui.theme = t;
        r.frame().shapes
    });
    let cells = |h: &Hit| matches!(h, Hit::BlendCell(_) | Hit::BlendCorner(_) | Hit::ApproxCell(_));
    // (the shapes are in the interface's units times its scaling, the hits in its units)
    let z = r.ui.zoom();
    let scaled = |b: &R| R::new(b.x * z, b.y * z, b.w * z, b.h * z);
    let colours: Vec<R> = r.ui.hits.iter().filter(|(_, h)| cells(h)).map(|(b, _)| scaled(b)).collect();
    for f in faults(&dark, &light, &colours) {
        if !KEPT.iter().any(|(start, _)| f.starts_with(start)) {
            all.entry(f).or_insert_with(|| place.to_owned());
        }
    }
}

fn none(what: &str, began: std::time::Instant, all: &Faults) {
    println!("{what} in {:.1} s", began.elapsed().as_secs_f32());
    let said: Vec<String> = all.iter().map(|(f, p)| format!("{f} — {p}")).collect();
    assert!(said.is_empty(), "{} faults\n{}", said.len(), said.join("\n"));
}

/// Every palette and every menu line's dialog in `kind`'s light interface, one after the other in one
/// rig (a new one where a line leaves something open or another layout, and for the layers' own).
fn every_page(kind: LayoutKind) {
    let began = std::time::Instant::now();
    let mut all = Faults::new();
    let mut r = rig(kind, ThemeKind::Light);
    let (places, mut rigs) = (places(kind), 1);
    for (name, open) in &places {
        // (the layers' own places: the lines before them may have hidden the palettes)
        if name.starts_with("several layers") {
            r = rig(kind, ThemeKind::Light);
            rigs += 1;
        }
        open(&mut r);
        look(&mut r, name, &mut all);
        if r.ui.dialog.is_some() {
            r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
        }
        r.ui.menu = None;
        r.ui.popup = None;
        if r.ui.dialog.is_some() || r.ui.layer_drag.is_some() || r.ui.simple || r.ui.work.kind != kind {
            r = rig(kind, ThemeKind::Light);
            rigs += 1;
        }
    }
    none(&format!("{kind:?}: {} places, {rigs} rigs", places.len()), began, &all);
}

#[test]
fn nothing_hardly_shows_in_the_light_desktop_layout() {
    every_page(LayoutKind::Desktop);
}

#[test]
fn nothing_hardly_shows_in_the_light_tablet_layout() {
    every_page(LayoutKind::Tablet);
}

#[test]
fn nothing_hardly_shows_in_the_light_phone_layout() {
    every_page(LayoutKind::Mobile);
}

/// As [`every_page`], and what each kind of press on each of them opens: every place in a rig of its
/// own, on four threads.
#[test]
#[ignore = "minutes long: run it (--ignored light1::) after changing a colour, a theme or a new page or popover"]
fn nothing_hardly_shows_in_the_light_interface_whatever_is_pressed() {
    let began = std::time::Instant::now();
    let mut all = Faults::new();
    let mut looked = 0;
    for kind in [LayoutKind::Desktop, LayoutKind::Tablet, LayoutKind::Mobile] {
        let places = places(kind);
        // each kind of press a few times over
        let pressed = std::sync::Mutex::new(BTreeMap::<String, usize>::new());
        let next = std::sync::atomic::AtomicUsize::new(0);
        let one = |found: &mut Faults| {
            let mut n = 0;
            while let Some((name, open)) = places.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let opened = || {
                    let mut r = rig(kind, ThemeKind::Light);
                    open(&mut r);
                    r.frame();
                    r
                };
                let mut r = opened();
                look(&mut r, name, found);
                n += 1;
                let mut hits: Vec<Hit> = Vec::new();
                for (_, h) in r.ui.hits.iter().filter(|(_, h)| *h != Hit::Block) {
                    let key: String = format!("{h:?}").chars().filter(|c| !c.is_ascii_digit()).collect();
                    let mut pressed = pressed.lock().unwrap();
                    let times = pressed.entry(key).or_default();
                    if *times < 3 && !hits.contains(h) {
                        *times += 1;
                        hits.push(*h);
                    }
                }
                for h in hits {
                    let mut r = opened();
                    let Some((x, y)) = r.find(h) else { continue };
                    r.click_at(x, y);
                    if r.ui.theme() == ThemeKind::Light {
                        look(&mut r, &format!("{name}, {h:?}"), found);
                        n += 1;
                    }
                }
            }
            n
        };
        std::thread::scope(|s| {
            let one = &one;
            let run = move || {
                let mut found = Faults::new();
                (one(&mut found), found)
            };
            let threads: Vec<_> = (0..4).map(|_| s.spawn(run)).collect();
            for t in threads {
                let (n, found) = t.join().unwrap();
                looked += n;
                for (f, place) in found {
                    all.entry(f).or_insert(format!("{kind:?}, {place}"));
                }
            }
        });
    }
    none(&format!("{looked} places"), began, &all);
}

#[test]
fn a_rimless_list_box_keeps_its_words_while_its_list_shows() {
    // the batch export's format box, drawn without a rim: tinted and rimmed, not filled with the rim
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut r = rig(LayoutKind::Tablet, theme);
        r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
        let hit = Hit::Choice(ChoiceId::AdjustList(super::super::batch::BATCH_FORMAT_LIST));
        r.click(hit);
        let b = r.rect(hit);
        let shapes = r.frame().shapes;
        let i = shapes.iter().position(|s| matches!(s, Shape::Text { x, y, .. } if b.contains(*x + 1.0, *y + 1.0)));
        let i = i.expect("the format's words");
        let at = |x: f32| ground(&shapes, &clips(&shapes), i, x, b.y + b.h / 2.0, 0).expect("no picture");
        let colour = mark(&shapes[i]).expect("words").0;
        let far = (luma(colour & 0xFF_FFFF) - luma(at(b.x + b.w / 2.0))).abs();
        assert!(far > 90.0, "{theme:?}: {far}");
        assert_eq!(at(b.x + 0.1), if theme == ThemeKind::Light { 0x191919 } else { 0xFFFFFF }, "{theme:?}: its rim");
    }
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
