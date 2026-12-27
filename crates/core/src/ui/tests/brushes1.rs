//! The Tool Group palette's rows and the Tool Settings palette's band: each shows its own brush's stroke
//! whatever happened to the list, the row of the brush in hand shows and is lit however it was taken, and
//! a list's words that don't fit end with "…".

use std::collections::HashMap;

use super::super::images;
use super::*;
use crate::Session;
use crate::detail::item;
use craftstudiopaint_engine::subtool::{BrushSettings, ToolKind};
use craftstudiopaint_engine::tools::SubTool;

/// The pictures as an app keeps them: by their number, asked for again only for another version.
#[derive(Default)]
struct Kept(HashMap<u64, (u64, Vec<u8>)>);

impl Kept {
    fn picture(&mut self, r: &mut Rig, id: u64, version: u64) -> Vec<u8> {
        if self.0.get(&id).is_none_or(|(v, _)| *v != version) {
            let img = r.ui.images.get(id, &r.e).expect("the picture");
            self.0.insert(id, (img.version, img.rgba));
        }
        self.0[&id].1.clone()
    }
}

/// The picture a frame shows with its top left corner in `b`: its number, version and size.
fn picture_in(f: &UiFrame, b: R) -> Option<(u64, u64, f32, f32)> {
    f.shapes.iter().find_map(|s| match s {
        Shape::Image { x, y, w, h, id, version }
            if *x >= b.x - 0.5 && *x < b.right() && *y >= b.y - 0.5 && *y < b.bottom() =>
        {
            Some((*id, *version, *w, *h))
        }
        _ => None,
    })
}

/// How far apart two pictures' strokes are: their coverage's mean difference, of 255.
fn apart(a: &[u8], b: &[u8]) -> f32 {
    assert_eq!(a.len(), b.len());
    let sum: u32 = a.iter().zip(b).skip(3).step_by(4).map(|(a, b)| u32::from(a.abs_diff(*b))).sum();
    sum as f32 * 4.0 / a.len().max(1) as f32
}

fn stroke(settings: &BrushSettings, w: f32, h: f32, d: f32, k: f32, shape: images::PreviewShape) -> Vec<u8> {
    let px = |v: f32| (v * d).round().max(1.0) as u32;
    images::stroke_preview(settings, px(w), px(h), d * k, shape, 0xFFFFFF, None)
}

/// Every row that shows has its own brush's stroke, as its settings are now. How many showed.
fn rows_are_their_own(r: &mut Rig, kept: &mut Kept, when: &str) -> usize {
    let subs: Vec<SubTool> = r.e.tools().group().unwrap().sub_tools.clone();
    if r.ui.simple {
        // (all the tool's groups in one list: at the one in hand)
        let to = simple::scroll_to_chosen(&r.ui, &r.e);
        r.ui.scroll_to(ScrollId::SimpleBrushes, to);
    }
    let f = r.frame();
    let mut n = 0;
    for (i, sub) in subs.iter().enumerate() {
        let hit = r.ui.hits.iter().rev().find(|(_, h)| *h == Hit::SubTool(i as u16)).map(|(b, _)| *b);
        let Some((id, version, w, h)) = hit.and_then(|b| picture_in(&f, b)) else { continue };
        let shown = kept.picture(r, id, version);
        let k = w / images::ROW_AREA.0;
        let k = if r.ui.simple { k } else { 1.0 };
        let own = stroke(&sub.settings, w, h, r.ui.density, k, images::ROW_STROKE);
        let off = apart(&shown, &own);
        assert!(off < 0.3, "{when}: row {i}, {}, shows another stroke ({off:.2} from its own)", sub.name);
        n += 1;
    }
    n
}

fn round(name: &str, size: f32) -> SubTool {
    let mut s = SubTool::custom(name, ToolKind::Pen);
    s.settings.set_size_px(size);
    s.initial = s.settings.clone();
    s
}

/// Six pens of plainly different sizes in a group of their own, in hand.
fn six(r: &mut Rig) {
    r.e.select_tool_named("Pen");
    let subs = [2.0, 5.0, 8.0, 11.0, 14.0, 17.0].iter().map(|v| round(&format!("P{v}"), *v)).collect();
    assert!(r.e.tools_mut().add_group("Six", subs, None));
    r.ui.follow_tool(&r.e, &mut r.t);
}

#[test]
fn every_row_shows_its_own_brushs_stroke_whatever_happens_to_the_list() {
    let mut simple = Rig::tablet(1200.0, 900.0);
    simple.ui.set_simple(&mut simple.e, true);
    simple.ui.act(&mut simple.e, &mut simple.t, Action::SimpleTool(0));
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1200.0, 900.0), simple] {
        six(&mut r);
        if r.ui.work.app && !r.ui.simple {
            r.ui.show_palette(&mut r.e, Palette::ToolGroup);
        }
        if r.ui.simple {
            r.ui.act(&mut r.e, &mut r.t, Action::SimpleCategory(palettes::slot_of_tool("Pen")));
            r.ui.card = simple::Card::Brushes;
        }
        let kept = &mut Kept::default();
        assert!(rows_are_their_own(&mut r, kept, "at first") >= 3, "{}", r.ui.simple);
        let mut then = |r: &mut Rig, when: &str, f: &dyn Fn(&mut craftstudiopaint_engine::tools::ToolSet) -> bool| {
            assert!(f(r.e.tools_mut()), "{when}");
            assert!(rows_are_their_own(r, kept, when) >= 3, "{when}");
        };
        then(&mut r, "the last dragged to the top", &|t| t.move_sub_tool(5, 0));
        then(&mut r, "one deleted", &|t| t.delete_sub_tools(&[1]));
        then(&mut r, "one brought in", &|t| t.add_sub_tool(round("In", 9.0)));
        then(&mut r, "a copy of the second", &|t| t.duplicate_sub_tool_at(1, "Copy", None));
        then(&mut r, "that one moved to the front", &|t| t.move_sub_tool(6, 0));
        then(&mut r, "its size changed", &|t| {
            t.settings_mut().set_size_px(17.5);
            true
        });
        then(&mut r, "back to its defaults", &|t| {
            t.reset_sub_tool();
            true
        });
        then(&mut r, "the tool's own group", &|t| t.select_group(0));
        then(&mut r, "the group before it deleted", &|t| {
            let gone = round("Gone", 3.0);
            t.add_group("Before", vec![gone.clone(), gone.clone(), gone], None) && t.delete_group()
        });
        then(&mut r, "another group in its place", &|t| {
            t.add_group("After", vec![round("X", 16.0), round("Y", 1.5), round("Z", 6.0)], None)
        });
    }
}

#[test]
fn the_band_over_the_settings_shows_the_brush_in_hand_and_is_drawn_when_it_changes_only() {
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1200.0, 900.0)] {
        six(&mut r);
        r.ui.show_palette(&mut r.e, Palette::ToolSettings);
        let kept = &mut Kept::default();
        let band = |r: &mut Rig| {
            let f = r.frame();
            f.shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Image { id, version, w, h, .. } if *id == images::SETTINGS_PREVIEW => {
                        Some((*id, *version, *w, *h))
                    }
                    _ => None,
                })
                .expect("the band")
        };
        for i in [3, 1, 5, 0, 4, 2] {
            r.e.tools_mut().select_sub_tool(i);
            let (id, version, w, h) = band(&mut r);
            let shown = kept.picture(&mut r, id, version);
            let own = stroke(r.e.settings(), w, h, r.ui.density, 1.0, images::BAND_STROKE);
            assert!(apart(&shown, &own) < 0.3, "brush {i} in hand: another's stroke in the band");
            // drawing on the canvas doesn't draw it again
            for _ in 0..200 {
                r.e.mark_changed();
            }
            assert_eq!(band(&mut r).1, version);
        }
    }
}

/// Whether the row of the brush in hand shows whole, on the chosen row's colour.
fn lit(r: &mut Rig) -> bool {
    let at = r.e.tools().group().unwrap().selected as u16;
    let f = r.frame();
    let rows: Vec<R> =
        r.ui.hits.iter().filter(|(_, h)| matches!(h, Hit::SubTool(_))).map(|(b, _)| *b).collect::<Vec<_>>();
    let tallest = rows.iter().map(|b| b.h).fold(0.0, f32::max);
    let Some(b) = r.ui.hits.iter().rev().find(|(_, h)| *h == Hit::SubTool(at)).map(|(b, _)| *b) else { return false };
    let chosen = super::super::theme::DARK.chosen_row;
    let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    b.h > tallest - 1.0
        && f.shapes.iter().any(|s| {
            matches!(s, Shape::Rect { x: x0, y: y0, w, h, colour, .. }
                if colour & 0xFF_FFFF == chosen && *x0 <= x && x <= x0 + w && *y0 <= y && y <= y0 + h && *h < b.h + 2.0)
        })
}

#[test]
fn the_brush_in_hands_row_shows_however_it_was_taken() {
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1200.0, 900.0), Rig::tablet(900.0, 420.0)] {
        r.e.select_tool_named("Pen");
        r.ui.follow_tool(&r.e, &mut r.t);
        r.ui.show_palette(&mut r.e, Palette::ToolGroup);
        assert!(lit(&mut r), "the one it starts with");
        // forty more in the tool's own group, as a person who brings many in has them
        for k in 0..40 {
            assert!(r.e.tools_mut().add_sub_tool(round(&format!("In {k}"), 6.0)));
        }
        assert!(lit(&mut r), "the last one brought in");
        let key = bar_tools::hand_key(&r.ui, &r.e).expect("its key");
        // the list scrolled away stays there, whatever is drawn or set meanwhile
        r.ui.scroll_to(ScrollId::SubTools, 0.0);
        r.e.set_brush_size(9.0);
        r.frame();
        assert_eq!(r.ui.scroll.get(&ScrollId::SubTools), Some(&0.0));
        // another tool, then its button on Quick Access or the command bar (its shortcut does the same)
        let eraser = palettes::slot_of_tool("Eraser");
        r.ui.press_tool(&mut r.e, &mut r.t, eraser);
        assert!(lit(&mut r), "the eraser");
        r.ui.take_bar_tool(&mut r.e, &mut r.t, key);
        assert_eq!(r.ui.slot, palettes::slot_of_tool("Pen"));
        assert!(lit(&mut r), "taken by its button");
        // the first, a middle one, one of another group, back
        for i in [0, 20, 5, 30] {
            r.e.tools_mut().select_sub_tool(i);
            assert!(lit(&mut r), "number {i}");
        }
        assert!(r.e.tools_mut().add_group("Pack", (0..30).map(|k| round(&format!("K{k}"), 5.0)).collect(), None));
        assert!(lit(&mut r), "a group's first");
        r.ui.take_bar_tool(&mut r.e, &mut r.t, key);
        assert!(lit(&mut r), "taken from another group");
        // a dragged one, and the one above a deleted one
        assert!(r.e.tools_mut().move_sub_tool(40, 0));
        assert!(lit(&mut r), "dragged to the top");
        let last = r.e.tools().group().unwrap().sub_tools.len() - 1;
        r.e.tools_mut().select_sub_tool(last);
        r.e.tools_mut().delete_sub_tool();
        assert!(lit(&mut r), "the one above the deleted one");
    }
}

#[test]
fn a_lists_words_too_long_for_it_end_with_an_ellipsis() {
    let mut cut = 0;
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1200.0, 900.0)] {
        r.e.select_tool_named("Pen");
        r.ui.follow_tool(&r.e, &mut r.t);
        let s = r.e.tools_mut().settings_mut();
        s.quality = craftstudiopaint_engine::subtool::Quality::High;
        s.shown = vec![item::QUALITY];
        r.ui.show_palette(&mut r.e, Palette::ToolSettings);
        let f = r.frame();
        let words = f.shapes.iter().filter_map(|s| match s {
            Shape::Text { text, w, size, .. } if text.starts_with("High") => Some((text.clone(), *w, *size)),
            _ => None,
        });
        let words: Vec<_> = words.collect();
        assert_eq!(words.len(), 1, "{words:?}");
        let (text, w, size) = &words[0];
        assert!(super::super::build::text_width(text, *size) <= *w + 0.01, "{text} is cut at its ends");
        assert!(text == "High quality (default)" || (text.ends_with('…') && text.starts_with("High q")), "{text}");
        cut += usize::from(text.ends_with('…'));
    }
    assert!(cut > 0, "nothing was too long");
}

fn file(name: &str, size: f32) -> Vec<u8> {
    crate::sut::write(name, ToolKind::Pen, 101, &BrushSettings::round(size), None)
}

fn session(tag: &str) -> (std::sync::Arc<Session>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("craftpaint-brushes1-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    (started(&dir), dir)
}

fn started(dir: &std::path::Path) -> std::sync::Arc<Session> {
    let s = Session::new();
    s.set_settings_folder(dir.to_string_lossy().into_owned());
    s
}

fn in_hand(s: &Session) -> (String, String, u8, ToolMode) {
    s.with_ui(|ui, e, t| {
        let set = e.tools();
        (set.tool().unwrap().name.clone(), set.sub_tool().name.clone(), ui.slot, t.mode)
    })
}

#[test]
fn a_brush_brought_in_is_the_one_in_use_whatever_tool_was() {
    let pen = palettes::slot_of_tool("Pen");
    // with a view tool in use, and with a tool whose groups take no brush
    for other in ["Hand", "Selection area"] {
        let (s, dir) = session("slot");
        s.with_ui(|_, e, _| e.select_tool_named("Pen"));
        let take = || {
            let at = palettes::SLOTS.iter().position(|x| x.name == other);
            // (the view tool by its place: its name is the interface's)
            let slot = at.unwrap_or(19) as u8;
            s.with_ui(|ui, e, t| ui.press_tool(e, t, slot));
            assert_ne!(in_hand(&s).2, pen, "{other}");
        };
        take();
        assert!(s.import_sub_tool_files(vec!["Inky.sut".into()], vec![file("Inky", 11.0)], vec![]));
        assert_eq!(in_hand(&s), ("Pen".into(), "Inky".into(), pen, ToolMode::Draw), "{other}");
        take();
        assert!(s.import_sub_tool("Wash.sut".into(), file("Wash", 12.0)));
        assert_eq!(in_hand(&s), ("Pen".into(), "Wash".into(), pen, ToolMode::Draw), "{other}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_brush_in_hand_is_in_hand_at_the_next_start_though_anothers_file_has_gone() {
    let (s, dir) = session("gone");
    s.with_ui(|_, e, _| e.select_tool_named("Pen"));
    let files = [file("A", 11.0), file("B", 22.0), file("C", 33.0)];
    let names = ["A.sut", "B.sut", "C.sut"].map(String::from).to_vec();
    assert!(s.import_sub_tool_files(names, files.to_vec(), vec![]));
    s.with_editor(|e| {
        let n = e.tools().group().unwrap().sub_tools.len();
        assert!(e.tools_mut().select_sub_tool(n - 2));
    });
    assert_eq!(in_hand(&s).1, "B");
    s.keep_settings();
    assert_eq!(in_hand(&started(&dir)).1, "B");
    // A's file goes: B is a place further up, C where B was
    let kept = dir.join("sub tools").read_dir().unwrap().map(|f| f.unwrap().path());
    let a = kept.into_iter().find(|p| std::fs::read(p).unwrap() == files[0]).expect("A's file");
    std::fs::remove_file(a).unwrap();
    assert_eq!(in_hand(&started(&dir)).1, "B");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_groups_of_one_name_each_get_their_own_settings_back() {
    let (s, dir) = session("twins");
    s.with_ui(|_, e, _| e.select_tool_named("Pen"));
    let pens = [BrushSettings::round(11.0), BrushSettings::round(22.0)];
    let items: Vec<crate::sut::GroupItem> = ["A", "B"]
        .iter()
        .zip(&pens)
        .map(|(name, settings)| crate::sut::GroupItem {
            name,
            kind: ToolKind::Pen,
            icon: 101,
            settings,
            original: None,
            look: crate::sut::Look::default(),
        })
        .collect();
    let bytes = crate::sut::write_group(&items);
    assert!(s.import_tool_group("Set.sutg".into(), bytes.clone()));
    assert!(s.import_tool_group("Set.sutg".into(), bytes));
    s.with_editor(|e| {
        e.tools_mut().select_sub_tool(1);
        e.set_brush_size(77.0);
    });
    s.keep_settings();
    let sizes = |s: &Session| -> Vec<f32> {
        s.with_editor(|e| {
            let groups = e.tools().tool().unwrap().groups.iter().filter(|g| g.name == "Set");
            groups.flat_map(|g| &g.sub_tools).map(|x| x.settings.size_px()).collect()
        })
    };
    assert_eq!(sizes(&s), [11.0, 22.0, 11.0, 77.0]);
    assert_eq!(sizes(&started(&dir)), [11.0, 22.0, 11.0, 77.0]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// How long a row's and the band's picture take (they are drawn again at each step of a slider).
#[test]
fn a_strokes_picture_is_drawn_well_inside_a_frame_of_a_slider() {
    let set = craftstudiopaint_engine::tools::ToolSet::defaults();
    let mut took: Vec<(f64, String)> = Vec::new();
    for sub in set.tools.iter().flat_map(|t| &t.groups).flat_map(|g| &g.sub_tools).filter(|s| s.op.is_none()) {
        let at = std::time::Instant::now();
        let (w, h) = images::ROW_AREA;
        std::hint::black_box(stroke(&sub.settings, w, h, 2.0, 1.0, images::ROW_STROKE));
        std::hint::black_box(stroke(&sub.settings, 200.0, 37.0, 2.0, 1.0, images::BAND_STROKE));
        took.push((at.elapsed().as_secs_f64() * 1e3, sub.name.clone()));
    }
    took.sort_by(|a, b| b.0.total_cmp(&a.0));
    let middle = took[took.len() / 2].0;
    println!("a row's and the band's stroke: {middle:.1} ms in the middle, the slowest {:.1?}", &took[..5]);
    // (a debug build on a busy PC: far over what either takes, short of a stall)
    assert!(middle < 200.0, "{middle}");
}

#[test]
fn a_brush_whose_tip_is_missing_says_so_in_the_list() {
    let mut simple = Rig::tablet(1200.0, 900.0);
    simple.ui.set_simple(&mut simple.e, true);
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1200.0, 900.0), simple] {
        six(&mut r);
        if r.ui.work.app && !r.ui.simple {
            r.ui.show_palette(&mut r.e, Palette::ToolGroup);
        }
        if r.ui.simple {
            r.ui.act(&mut r.e, &mut r.t, Action::SimpleCategory(palettes::slot_of_tool("Pen")));
            r.ui.card = simple::Card::Brushes;
        }
        let words = |r: &mut Rig| {
            if r.ui.simple {
                let to = simple::scroll_to_chosen(&r.ui, &r.e);
                r.ui.scroll_to(ScrollId::SimpleBrushes, to);
            }
            let f = r.frame();
            f.shapes.iter().filter(|s| matches!(s, Shape::Text { text, .. } if text == images::UNREAD_TIP)).count()
        };
        assert_eq!(words(&mut r), 0);
        r.e.tools_mut().settings_mut().tip.unread = true;
        assert_eq!(words(&mut r), 1, "{}", r.ui.simple);
        // a tip shape taken: nothing is missing any more
        assert!(crate::detail::set(&mut r.e, item::TIP_SHAPE, 0.0));
        assert_eq!(words(&mut r), 0);
    }
}
