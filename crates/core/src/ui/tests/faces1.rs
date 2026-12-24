//! Which of the interface's words are in the system's interface face and which in the palettes' and
//! dialogs' own, and the sizes and places the words' face was measured at.

use super::*;

/// The frame's texts in order, each with whether it is in the system's interface face though none of
/// the menus' lines.
fn texts(f: &UiFrame) -> Vec<(String, bool)> {
    let marked = |i: usize| u32::try_from(i).is_ok_and(|i| f.system_face.contains(&i));
    f.shapes
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match s {
            Shape::Text { text, .. } => Some((text.clone(), marked(i))),
            _ => None,
        })
        .collect()
}

fn system(f: &UiFrame) -> Vec<String> {
    texts(f).into_iter().filter(|(_, s)| *s).map(|(t, _)| t).collect()
}

#[test]
fn the_titles_tabs_and_tips_are_in_the_systems_face_and_every_other_word_in_the_apps_own() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_own_title_bar(&mut r.e, true);
    let f = r.frame();
    let title = r.ui.window_title(&r.e);
    let got = system(&f);
    assert!(got.contains(&title), "the window's title: {got:?}");
    // besides it and the documents' tabs, the palettes' tabs' names and nothing else
    use layout::Palette as P;
    let tabs = [
        [P::Tool, P::ToolGroup, P::ToolSettings, P::BrushSize, P::ColourWheel, P::ColourSlider],
        [P::ColourSet, P::ColourHistory, P::ToolSlider, P::Navigator, P::SubView, P::Information],
        [P::Layer, P::LayerProperty, P::History, P::IntermediateColour, P::ApproximateColour, P::Layer],
    ];
    let docs = r.ui.doc_names().0;
    for words in got.iter().filter(|w| **w != title) {
        let tab = tabs.iter().flatten().any(|p| p.name() == words);
        assert!(tab || docs.contains(words), "{words:?} is no tab's name");
    }
    for name in ["Tool Group", "Navigator", "Layer"] {
        assert!(got.iter().any(|t| t == name), "{name}: {got:?}");
    }
    for name in ["Pencil", "Mechanical pencil", "Sketch", "Layer 1", "100 %Normal", "Paper", "Normal"] {
        let at: Vec<bool> = texts(&f).iter().filter(|(t, _)| t == name).map(|t| t.1).collect();
        assert!(!at.is_empty() && at.iter().all(|s| !s), "{name}: {at:?}");
    }
    // in order, each place a text's, none of them a menu's line as well
    assert!(f.system_face.windows(2).all(|w| w[0] < w[1]), "{:?}", f.system_face);
    assert!(f.system_face.iter().all(|i| !f.system_text.contains(i)));
    // a dialog's title, not what it holds
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let f = r.frame();
    assert!(system(&f).iter().any(|t| t == "New"));
    for name in ["OK", "Cancel", "Preset:", "Width:", "1600"] {
        assert!(texts(&f).iter().any(|(t, s)| t == name && !s), "{name}");
    }
    r.ui.dialog = None;
    // a tip
    let (x, y) = r.find(Hit::Tool(1)).expect("the pen");
    r.ui.set_clock(1.0);
    r.ui.hover(&mut r.e, x, y);
    r.ui.set_clock(1.7);
    assert!(system(&r.frame()).iter().any(|t| t == "Pen(P)"));
}

#[test]
fn the_documents_tabs_are_as_big_as_measured_and_in_the_systems_face() {
    // measured at 150 %: Segoe UI at 15 px ("lt_test.png" 66 px of ink); the built-in face, wider, as
    // much smaller as the palettes' tabs
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.click(Hit::Act(Action::DialogOk));
    let f = r.frame();
    let (names, _) = r.ui.doc_names();
    assert_eq!(names.len(), 2, "{names:?}");
    for name in &names {
        let size = f.shapes.iter().enumerate().find_map(|(i, s)| match s {
            Shape::Text { text, size, .. } if text.trim_end_matches('*') == name => {
                Some((*size, f.system_face.contains(&(i as u32))))
            }
            _ => None,
        });
        assert_eq!(size, Some((layout::doc_tab_text(), true)), "{name}");
    }
    assert!((layout::doc_tab_text() / layout::tab_text() - 15.0 / 14.0).abs() < 1e-4);
}

#[test]
fn the_palettes_names_take_the_measured_room_and_end_where_measured() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let f = r.frame();
    let size_of = |name: &str| {
        f.shapes.iter().find_map(|s| match s {
            Shape::Text { text, size, .. } if text == name => Some(*size),
            _ => None,
        })
    };
    // the built-in face (these tests') at the size that takes the measured face's room: as wide as the
    // ink measured within a thirtieth ("Mechanical pencil" 140 px, "Layer 1" 56, "Sketch" 53)
    for name in ["Pencil", "Mechanical pencil", "Sketch", "Add from downloads", "Layer 1", "100 %Normal", "Paper"] {
        assert_eq!(size_of(name), Some(layout::SUB_TOOL_TEXT), "{name}");
    }
    for (name, ink) in [("Mechanical pencil", 140.0), ("Add from downloads", 163.0), ("Default color set", 129.0)] {
        let wide = 1.5 * build::text_width(name, layout::SUB_TOOL_TEXT);
        assert!((wide / ink - 1.0).abs() < 1.0 / 30.0, "{name}: {wide} px for {ink}");
    }
    // each sub tool's name set from its right end, 4 px short of its row's right, so that a name on
    // whole pixels ends where the others do
    let ends: Vec<(f32, f32)> = ["Pencil", "Mechanical pencil"]
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let row = r.rect(Hit::SubTool(i as u16));
            let end = f.shapes.iter().find_map(|s| match s {
                Shape::Text { x, w, text, align: Align::Right, .. } if text == name => Some(x + w),
                _ => None,
            });
            (row.right(), end.unwrap_or_else(|| panic!("{name} set from its right")))
        })
        .collect();
    assert!(ends.iter().all(|(row, end)| ((row - end) * 1.5 - 4.0).abs() < 1e-2), "{ends:?}");
}

#[test]
fn news_headings_are_squeezed_to_seven_eighths_as_measured() {
    // measured at 150 %: "Canvas" 53 px of ink where its letters set 60, "Color profile" 84 of 96,
    // "Create animated illustration" 189 of 216, as tall as the other words; "Template" and "Paper
    // color" their own width
    let fits = |r: &mut Rig| {
        r.ui.dialog = Some(Dialog::new_canvas("x", None));
        let shapes = r.frame().shapes;
        ["Canvas", "Color profile", "Create animated illustration", "Template", "Paper color"].map(|name| {
            shapes.iter().find_map(|s| match s {
                Shape::Text { text, scale_x, size, .. } if text == name => Some((*scale_x, *size)),
                _ => None,
            })
        })
    };
    let got = fits(&mut Rig::new(LayoutKind::Desktop));
    for (k, g) in got.iter().enumerate() {
        let (scale, size) = g.expect("drawn");
        assert_eq!(size, layout::TEXT);
        match scale {
            Some(s) => assert!(k < 3 && (s - 0.875).abs() < 1e-4, "{k}: {s}"),
            None => assert!(k >= 3, "{k}"),
        }
    }
    // the tablet app's as wide as its words are
    assert!(fits(&mut Rig::tablet(1280.0, 800.0)).iter().all(|g| g.is_some_and(|(s, _)| s.is_none())));
}

#[test]
fn the_desktops_tab_rows_mark_names_and_icons_stand_and_look_as_measured() {
    // measured at 150 %: the menu mark's three bars 77 to 87 px across, from 84, 88.5 and 93 px with the
    // row from 73 and its column from 66, #747474, a part pixel as strong as the bar covers it; the
    // names 2 px and the icons 3 px under the middle of the room over the band; a tab behind's name
    // #828282 and icon #7F7F7F, the front one's icon the other icons' grey
    let px = |v: f32| v * 1.5;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.0, 1492.0, 1.5, [0.0; 4]);
    for kind in [ThemeKind::Dark, ThemeKind::Light] {
        r.ui.theme = kind;
        let th = r.ui.theme.colours();
        let f = r.frame();
        // a tab's hit, its name's middle and colour and its icon's
        let look = |p: Palette| {
            let (x, y, ink) = f
                .shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text { x, y, h, text, colour, size, .. }
                        if text == p.name() && *size == layout::tab_text() =>
                    {
                        Some((*x, *y + *h / 2.0, *colour & 0xFF_FFFF))
                    }
                    _ => None,
                })
                .expect("its tab named");
            let tab = r.ui.hits.iter().find(|(b, h)| matches!(h, Hit::Tab { .. }) && b.contains(x + 1.0, y));
            let tab = tab.expect("its tab").0;
            let icon = f.shapes.iter().find_map(|s| match *s {
                Shape::Glyph { x, y, w, h, icon, colour }
                    if icon == palettes::tab_icon(p) && tab.contains(x + w / 2.0, y + h / 2.0) =>
                {
                    Some((y + h / 2.0, colour & 0xFF_FFFF))
                }
                _ => None,
            });
            (tab, (y, ink), icon.expect("its icon"))
        };
        let (tab, words, icon) = look(Palette::Navigator);
        let (_, behind, behind_icon) = look(Palette::SubView);
        assert_eq!((words.1, behind.1), (th.text, th.tab_behind[0]));
        assert_eq!((icon.1, behind_icon.1), (th.icon, th.tab_behind[1]));
        let middle = tab.y + (layout::TAB_HEIGHT - layout::TAB_BAND + 2.0) / 2.0;
        let down = [icon.0, words.0].map(|y| px(y - middle));
        assert!((down[0] - 3.0).abs() < 1e-2 && (down[1] - 2.0).abs() < 1e-2, "{down:?}");
        // the mark, in its row's own column: the rows and columns its middle and first bars cover
        let marks: Vec<R> = f
            .shapes
            .iter()
            .filter_map(|s| match *s {
                Shape::Rect { x, y, w, h, colour, .. } if colour & 0xFF_FFFF == th.tab_mark && y < tab.bottom() => {
                    Some(R::new(x, y, w, h))
                }
                _ => None,
            })
            .filter(|b| b.right() < 100.0 && b.w > 4.0)
            .collect();
        let rows: Vec<(f32, f32)> = marks.iter().map(|b| (px(b.y).round(), px(b.w).round())).collect();
        assert!(rows.len() >= 6, "two rows of pixels a bar: {rows:?}");
        assert!(rows.iter().all(|r| r.1 == 9.0), "nine whole pixels between its ends: {rows:?}");
        assert!(marks.iter().all(|b| (px(b.y) - px(b.y).round()).abs() < 1e-2 && (px(b.h) - 1.0).abs() < 1e-2));
    }
}

#[test]
fn a_soft_rectangle_covers_its_part_pixels_by_as_much() {
    // 1.5 px from the middle of a pixel down, 2.5 px across from a quarter in, at 150 %
    let mut out = draw::Out::default();
    let p = 1.0 / 1.5;
    out.soft_rect(R::new(4.25 * p, 10.5 * p, 2.5 * p, 1.5 * p), 0xFFFFFF, p);
    let at = |x: i32, y: i32| draw::colour_at(&out.shapes, (x as f32 + 0.5) * p, (y as f32 + 0.5) * p, 0) & 0xFF;
    let near = |got: u32, share: f32| (got as f32 - 255.0 * share).abs() <= 2.0;
    for (x, across) in [(3, 0.0), (4, 0.75), (5, 1.0), (6, 0.75), (7, 0.0)] {
        for (y, down) in [(9, 0.0), (10, 0.5), (11, 1.0), (12, 0.0)] {
            assert!(near(at(x, y), across * down), "{x} {y}: {} for {}", at(x, y), across * down);
        }
    }
    // on whole pixels: one rectangle; within a pixel: that pixel, as much as it is covered
    let mut out = draw::Out::default();
    out.soft_rect(R::new(4.0 * p, 10.0 * p, 3.0 * p, 2.0 * p), 0xFFFFFF, p);
    assert_eq!(out.shapes.len(), 1);
    let mut out = draw::Out::default();
    out.soft_rect(R::new(4.25 * p, 10.25 * p, 0.5 * p, 0.5 * p), 0xFFFFFF, p);
    assert!(near(draw::colour_at(&out.shapes, 4.5 * p, 10.5 * p, 0) & 0xFF, 0.25));
}

#[test]
fn the_desktops_chosen_layer_is_lettered_as_the_others_are() {
    // measured in both themes: "Layer 1" on its chosen row #DADADA and #333333, as "Paper" is (the
    // tablet's chosen one white)
    for kind in [ThemeKind::Dark, ThemeKind::Light] {
        let colour = |r: &mut Rig| {
            r.ui.theme = kind;
            let shapes = r.frame().shapes;
            ["Layer 1", "Paper"].map(|name| {
                shapes.iter().find_map(|s| match s {
                    Shape::Text { text, colour, .. } if text == name => Some(*colour & 0xFF_FFFF),
                    _ => None,
                })
            })
        };
        let th = kind.colours();
        assert_eq!(colour(&mut Rig::new(LayoutKind::Desktop)), [Some(th.text); 2]);
    }
}

#[test]
fn news_record_timelapse_words_start_at_the_blocks_left_as_measured() {
    // measured at 150 %: their ink 24 px into the dialog, set from the left (a label set to end at the
    // list would start 20 px further in)
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let d = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    let words = r.frame().shapes.iter().find_map(|s| match s {
        Shape::Text { x, text, align, .. } if text == "Record timelapse:" => Some(((*x - d.x) * 1.5, *align)),
        _ => None,
    });
    assert!(words.is_some_and(|(x, a)| (x - 22.5).abs() < 1e-3 && a == Align::Left), "{words:?}");
}
