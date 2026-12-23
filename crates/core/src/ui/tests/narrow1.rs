//! A small phone: whatever opens there lies inside the screen, upright (338 x 640 units) and on its side
//! (640 x 300), so that every part of it can be pressed.

use super::super::build;
use super::*;
use craftstudiopaint_engine::optools::item as optools;

/// The screen, units, and its pixels a dp (a phone of 720 pixels across: 2.13 a unit).
const UPRIGHT: (f32, f32) = (338.0, 640.0);
const SIDE: (f32, f32) = (640.0, 300.0);
const PX: f32 = 2.1333;

fn phone((w, h): (f32, f32)) -> Rig {
    // (a small picture, as the screen stands: the checks are of the interface)
    let (across, down) = if w < h { (240, 400) } else { (400, 240) };
    let mut r = Rig {
        e: Editor::new(Document::new(across, down, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    r.ui.set_window(&mut r.e, w * PX, h * PX, PX / super::super::mobile::UNIT_DP, [0.0; 4]);
    act(&mut r, Action::Layout(LayoutKind::Mobile));
    r.frame();
    r
}

fn act(r: &mut Rig, a: Action) {
    r.ui.act(&mut r.e, &mut r.t, a);
}

/// Presses the middle of `at` with a finger.
fn press(r: &mut Rig, at: R) {
    let d = r.ui.density;
    let (x, y) = ((at.x + at.w / 2.0) * d, (at.y + at.h / 2.0) * d);
    for phase in [Phase::Down, Phase::Up] {
        r.clock += 0.05;
        let ev = PointerEvent::new(3, phase, PointerKind::Touch, x, y, 1.0, 0.0, r.clock);
        if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
            r.t.handle(&mut r.e, ev);
        }
    }
    r.clock += 1.0;
    r.ui.set_clock(r.clock);
}

/// What the frame shows, in the units the presses are in (the frame is in the app's).
fn drawn(r: &mut Rig) -> Vec<Shape> {
    let mut shapes = r.frame().shapes;
    let k = 1.0 / (r.ui.zoom() * r.ui.dialog_k);
    for s in &mut shapes {
        s.scale(k);
    }
    shapes
}

/// The pen (a finger on the canvas may only move it) starts a text on the paper, clear of what lies over it.
fn type_on_the_paper(r: &mut Rig) {
    r.e.select_tool_named("Text");
    r.frame();
    let (c, d) = (r.ui.canvas_rect(), r.ui.density);
    let (across, down) = (r.e.document().width as f32, r.e.document().height as f32);
    let spots = (1..50).flat_map(|j| (1..50).map(move |i| (i as f32 / 50.0, j as f32 / 50.0)));
    let free = spots.map(|(i, j)| (c.x + c.w * i, c.y + c.h * j)).find(|&(x, y)| {
        let on = r.e.screen_to_canvas(Vec2::new(x * d, y * d));
        on.is_some_and(|p| p.x > 9.0 && p.y > 9.0 && p.x < across - 9.0 && p.y < down - 9.0)
            && draw::Out::hit_at(&r.ui.hits, x, y).is_none()
    });
    let (x, y) = free.expect("some paper in sight");
    for phase in [Phase::Down, Phase::Up] {
        r.clock += 0.05;
        let ev = PointerEvent::new(1, phase, PointerKind::Pen, x * d, y * d, 1.0, 0.0, r.clock);
        assert!(!r.ui.pointer(&mut r.e, &mut r.t, &ev), "the canvas's");
        r.t.handle(&mut r.e, ev);
    }
    r.clock += 1.0;
    r.ui.set_clock(r.clock);
    r.frame();
    assert!(r.e.editing_text().is_some(), "typing at {x} {y}");
}

/// How the phone stands before something is opened.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Setup {
    Plain,
    Selected,
    Typing,
    Timeline,
    Tool(u8),
    Simple,
}

fn set_up(s: Setup, size: (f32, f32)) -> Rig {
    let mut r = phone(size);
    match s {
        Setup::Plain => {}
        Setup::Selected => act(&mut r, Action::SelectAll),
        Setup::Typing => type_on_the_paper(&mut r),
        Setup::Timeline => assert!(r.e.new_timeline("Timeline 1", 24, 24, 1, 1, 6)),
        Setup::Tool(i) => r.ui.take_slot(&mut r.e, &mut r.t, i),
        Setup::Simple => act(&mut r, Action::SimpleMode(true)),
    }
    r.frame();
    r
}

/// What takes presses past the screen's edges. Not counted: a text's handles, which go with the picture as
/// it is moved, the wheel of Simple Mode's colour card, which scrolls and counts from its whole place, and
/// the tool pages' close, whose press reaches a little past its picture (measured, 24
/// pixels from the edge).
fn outside(r: &Rig) -> Vec<(R, Hit)> {
    let a = r.ui.area;
    let past = |b: &R| (a.x - b.x).max(b.right() - a.right()).max(a.y - b.y).max(b.bottom() - a.bottom());
    let most = |h: &Hit| match h {
        Hit::TextTurn | Hit::TextHandle(_) | Hit::TextArc(_) => f32::MAX,
        Hit::ColourRing | Hit::ColourSquare if r.ui.simple => f32::MAX,
        Hit::Act(Action::ToolPage(0 | 1)) => 3.0,
        _ => 0.6,
    };
    r.ui.hits.iter().filter(|(b, h)| past(b) > most(h)).copied().collect()
}

#[track_caller]
fn inside(r: &Rig, what: &str) {
    let past = outside(r);
    assert!(past.is_empty(), "{what}: {past:?}");
}

fn lines(items: Vec<super::super::menus::Item>, into: &mut Vec<(String, Action)>) {
    for i in items {
        if let Some(a) = i.action.filter(|_| i.enabled) {
            into.push((i.label.clone(), a));
        }
        lines(i.sub, into);
    }
}

/// A walk by hand through what opens: each menu line, palette and page, then each thing they show pressed
/// once. A state seen before isn't walked from again, and it ends after `WALK` seconds a phone's position. What
/// it does and finds is written as it goes to `narrow-NAME.txt` in the folder NARROW_OUT names (or the
/// system's temporary one).
fn walk(name: &str, setups: &[Setup]) {
    use std::collections::{BTreeMap, HashSet};
    use std::io::Write;
    use std::time::Instant;
    const WALK: u64 = 150;
    let folder = std::env::var_os("NARROW_OUT").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let mut file = std::fs::File::create(folder.join(format!("narrow-{name}.txt"))).unwrap();
    let mut say = |s: String| {
        writeln!(file, "{s}").unwrap();
        file.flush().unwrap();
    };
    let state = |r: &mut Rig| {
        r.frame();
        format!("{:?}{:?}", r.ui.hits, r.ui.dialog.is_some())
    };
    for (way, size) in [("up", UPRIGHT), ("side", SIDE)] {
        let from = Instant::now();
        let mut walked = HashSet::new();
        for s in setups {
            let t = Instant::now();
            let mut r = set_up(*s, size);
            say(format!("{way} {s:?}: set up in {:?}", t.elapsed()));
            let mut opens = Vec::new();
            if !matches!(s, Setup::Tool(_)) {
                for m in 0..=130u8 {
                    lines(build::menu_items(&r.ui, &r.e, m), &mut opens);
                }
            }
            opens.extend((1..3).map(|i| (format!("tool page {i}"), Action::ToolPage(i))));
            opens.extend((0..9).map(|i| (format!("palette {i}"), Action::BarPalette(i))));
            opens.push(("advanced".to_owned(), Action::Advanced));
            opens.push(("nothing".to_owned(), Action::Nothing));
            let base = state(&mut r);
            let known: HashSet<String> = r.ui.hits.iter().map(|h| format!("{:?}", h.1)).collect();
            let mut done = HashSet::new();
            for (label, a) in opens {
                if !done.insert(format!("{a:?}")) {
                    continue;
                }
                if from.elapsed().as_secs() > WALK {
                    say(format!("{way} {s:?}: STOPPED at {label}, {} states", walked.len()));
                    break;
                }
                say(format!("  {label}"));
                act(&mut r, a);
                let opened = state(&mut r);
                if opened == base {
                    continue;
                }
                if walked.insert(opened.clone()) {
                    if r.ui.dialog_k < 1.0 {
                        say(format!("SMALL {way} {label} {:.2}", r.ui.dialog_k));
                    }
                    for (b, h) in outside(&r) {
                        say(format!("PAST {way} {s:?} {label}: {h:?} {b:?}"));
                    }
                    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
                    let shown = r.ui.hits.clone();
                    for (b, h) in shown {
                        let full = format!("{h:?}");
                        let kind = full.split(['(', '{']).next().unwrap_or("").to_owned();
                        let n = kinds.entry(kind.clone()).or_default();
                        *n += 1;
                        let many = *n > 4 && !matches!(kind.as_str(), "Act" | "Choice" | "Toggle" | "Field");
                        if many || known.contains(&full) || matches!(kind.as_str(), "Block" | "Scroll" | "Spin") {
                            continue;
                        }
                        if from.elapsed().as_secs() > WALK {
                            break;
                        }
                        press(&mut r, b);
                        let after = state(&mut r);
                        if after == opened {
                            continue;
                        }
                        if walked.insert(after) {
                            for (b, h) in outside(&r) {
                                say(format!("PAST {way} {s:?} {label} > {full}: {h:?} {b:?}"));
                            }
                        }
                        r = set_up(*s, size);
                        act(&mut r, a);
                        r.frame();
                    }
                }
                r = set_up(*s, size);
            }
        }
        say(format!("{way}: {} states in {:?}", walked.len(), from.elapsed()));
    }
}

#[test]
#[ignore = "by hand: it takes minutes"]
fn walk_plain() {
    walk("plain", &[Setup::Plain, Setup::Timeline]);
}

#[test]
#[ignore = "by hand: it takes minutes"]
fn walk_selected() {
    walk("selected", &[Setup::Selected]);
}

#[test]
#[ignore = "by hand: it takes minutes"]
fn walk_typing_and_simple() {
    walk("typing", &[Setup::Typing, Setup::Simple]);
}

#[test]
#[ignore = "by hand: it takes minutes"]
fn walk_tools() {
    walk("tools", &(0..palettes::SLOTS.len() as u8).map(Setup::Tool).collect::<Vec<_>>());
}

#[test]
fn whatever_opens_on_a_small_phone_lies_inside_the_screen() {
    use super::super::adjust::AdjustKind as A;
    let mut wrong = Vec::new();
    for size in [UPRIGHT, SIDE] {
        let mut r = set_up(Setup::Timeline, size);
        assert!(r.e.fill_layer(Rgba::BLACK));
        let mut check = |r: &mut Rig, what: String| {
            r.frame();
            for (b, h) in outside(r) {
                wrong.push(format!("{size:?} {what}: {h:?} {b:?}"));
            }
        };
        // the palette bar's palettes (the timeline's the last) and the tool pages
        for i in 0..9 {
            act(&mut r, Action::BarPalette(i));
            r.frame();
            assert_eq!(r.ui.mobile.open, Some(i));
            check(&mut r, format!("palette {i}"));
        }
        act(&mut r, Action::BarPalette(8));
        for i in [1, 2, 0] {
            act(&mut r, Action::ToolPage(i));
            check(&mut r, format!("tool page {i}"));
        }
        // the corrections' and filters' dialogs
        for k in [A::BrightnessContrast, A::HueSaturation, A::Levels, A::ToneCurve, A::ColourBalance]
            .into_iter()
            .chain([A::Gaussian, A::Motion, A::GradientMap, A::ColorMatch, A::Wave, A::Radial])
        {
            act(&mut r, Action::Adjust(k));
            assert!(r.ui.dialog.is_some(), "{k:?}");
            check(&mut r, format!("{k:?}"));
            act(&mut r, Action::DialogCancel);
        }
        // the main menu, the offer of a log
        act(&mut r, Action::MainMenu);
        check(&mut r, "the main menu".to_owned());
        act(&mut r, Action::MainMenu);
        r.ui.offer_log();
        check(&mut r, "the log's offer".to_owned());
        assert!(words_past(&mut r, "The app crashed").is_empty());
        // Simple Mode, its cards
        act(&mut r, Action::SimpleMode(true));
        for i in 0..5 {
            act(&mut r, Action::SimpleFoot(i));
            check(&mut r, format!("Simple Mode's button {i}"));
            act(&mut r, Action::SimpleCloseCard);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A text being typed with the tool's settings pinned open: the bars go while one is typed.
fn typing_beside_the_settings(size: (f32, f32)) -> Rig {
    let mut r = phone(size);
    r.e.select_tool_named("Text");
    for a in [Action::BarPalette(3), Action::PinPalette] {
        let b = r.rect(Hit::Act(a));
        press(&mut r, b);
    }
    type_on_the_paper(&mut r);
    r
}

#[test]
fn the_last_buttons_of_the_bars_show_on_the_narrowest_phone() {
    let mut r = set_up(Setup::Timeline, SIZES[2]);
    assert!(r.e.fill_layer(Rgba::BLACK));
    act(&mut r, Action::SelectAll);
    act(&mut r, Action::Copy);
    for a in [Action::BarPalette(8), Action::Paste] {
        let b = r.rect(Hit::Act(a));
        assert!(b.w > 24.0 && b.right() <= r.ui.area.right() + 0.1, "{a:?} {b:?}");
    }
}

#[test]
fn the_font_list_fits_a_low_phone_on_its_side() {
    let mut r = typing_beside_the_settings((600.0, 256.0));
    reach(&mut r, Hit::Choice(ChoiceId::Prop(optools::FONT)), ScrollId::Settings);
    r.frame();
    // as many faces as a device has
    let popup = r.ui.popup.as_mut().expect("the font list");
    popup.items = (0..40).map(|i| format!("Face {i}")).collect();
    r.frame();
    assert!(r.ui.hits.iter().filter(|(_, h)| matches!(h, Hit::PopupItem(_))).count() >= 6);
    inside(&r, "the fonts");
}

#[test]
fn the_text_list_fits_a_small_phone_with_every_character_in_reach() {
    for size in SIZES {
        let mut r = typing_beside_the_settings(size);
        reach(&mut r, Hit::Choice(ChoiceId::Prop(optools::TEXT_LIST)), ScrollId::Settings);
        r.frame();
        assert!(r.ui.text_list.is_some(), "{size:?}");
        inside(&r, &format!("{size:?}"));
        let cells = r.ui.hits.iter().filter(|(b, h)| matches!(h, Hit::TextListChar(_)) && b.w > 14.0 && b.h > 14.0);
        assert!(cells.count() > 100, "{size:?}");
        let letter = r.rect(Hit::TextListChar(u32::from('A')));
        press(&mut r, letter);
        assert_eq!(r.e.editing_text().map(|t| t.3).as_deref(), Some("A"), "{size:?}");
    }
}

#[test]
fn every_button_of_the_timeline_is_in_reach_on_a_phone_and_none_lies_on_another() {
    for size in SIZES.into_iter().chain([(420.0, 838.0)]) {
        let mut r = set_up(Setup::Timeline, size);
        act(&mut r, Action::BarPalette(8));
        r.frame();
        inside(&r, &format!("{size:?}"));
        let live = r.ui.hits.iter().filter(|(_, h)| matches!(h, Hit::Act(Action::Anim(_)))).count();
        assert!(live >= 8, "{size:?}: {live}");
        // the pictures of all twenty stand apart, over the ruler
        // (the tracks under it take the same presses)
        let ruler = r.ui.hits.iter().find(|(_, h)| *h == Hit::TimelineRuler).expect("the ruler").0;
        let shapes = drawn(&mut r);
        let at: Vec<R> = shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Glyph { x, y, w, h, icon, .. } if format!("{icon:?}").starts_with("Tl") => {
                    Some(R::new(*x, *y, *w, *h))
                }
                _ => None,
            })
            .collect();
        assert!(at.len() >= 20, "{size:?} {}", at.len());
        for (i, a) in at.iter().enumerate() {
            assert!(a.x >= 0.0 && a.right() <= r.ui.area.right() && a.bottom() <= ruler.y + 1.0, "{size:?} {a:?}");
            for b in &at[i + 1..] {
                assert!((a.x - b.x).abs() > 12.0 || (a.y - b.y).abs() > 20.0, "{size:?} {a:?} {b:?}");
            }
        }
        let foot = r.rect(Hit::Scroll(ScrollId::TimelineFrames));
        let least = if size.0 < 330.0 { 0.0 } else { 30.0 };
        assert!(foot.y - ruler.bottom() >= least, "{size:?} room for the tracks: {ruler:?} {foot:?}");
    }
}

/// The last is as narrow as phones get (320 dp).
const SIZES: [(f32, f32); 3] = [UPRIGHT, SIDE, (256.0, 480.0)];

/// The words of the window whose title starts with `title` that run past the screen's sides.
fn words_past(r: &mut Rig, title: &str) -> Vec<String> {
    let shapes = drawn(r);
    let area = r.ui.area;
    let own = shapes.iter().skip_while(|s| !matches!(s, Shape::Text { text, .. } if text.starts_with(title)));
    let mut past = Vec::new();
    let mut any = false;
    for s in own {
        let Shape::Text { x, w, text, size, align, scale_x, .. } = s else { continue };
        any = true;
        let wide = build::text_width(text, *size) * scale_x.unwrap_or(1.0);
        let left = match align {
            Align::Left => *x,
            Align::Centre => x + (w - wide) / 2.0,
            Align::Right => x + w - wide,
        };
        if left < area.x - 0.5 || left + wide > area.right() + 0.5 {
            past.push(text.clone());
        }
    }
    assert!(any, "{title} isn't shown");
    past
}

/// A finger drags the list `id` up by `by` units.
fn drag_list(r: &mut Rig, id: ScrollId, by: f32) {
    let b = r.rect(Hit::Scroll(id));
    let d = r.ui.density;
    let (x, y) = (b.x + b.w * 0.5, b.y + b.h * 0.9);
    for (phase, y) in [(Phase::Down, y), (Phase::Move, y - by / 2.0), (Phase::Move, y - by), (Phase::Up, y - by)] {
        r.clock += 0.05;
        let ev = PointerEvent::new(3, phase, PointerKind::Touch, x * d, y * d, 1.0, 0.0, r.clock);
        assert!(r.ui.pointer(&mut r.e, &mut r.t, &ev));
    }
}

/// Presses `hit` with a finger, the list `id` dragged up until its middle shows.
#[track_caller]
fn reach(r: &mut Rig, hit: Hit, id: ScrollId) {
    for _ in 0..40 {
        let whole = shown(r, hit).filter(|b| {
            b.h > 10.0 && draw::Out::hit_at(&r.ui.hits, b.x + b.w / 2.0, b.y + b.h / 2.0).is_some_and(|h| h.1 == hit)
        });
        if let Some(b) = whole {
            press(r, b);
            return;
        }
        drag_list(r, id, 40.0);
    }
    panic!("{hit:?} can't be reached");
}

fn shown(r: &mut Rig, hit: Hit) -> Option<R> {
    r.frame();
    r.ui.hits.iter().rev().find(|(_, h)| *h == hit).map(|h| h.0)
}

#[test]
fn the_advanced_settings_fit_a_small_phone_with_every_category_and_button_in_reach() {
    for size in SIZES {
        let mut r = phone(size);
        act(&mut r, Action::Advanced);
        let n = crate::detail::categories(&r.e).len() as u8;
        // (all of them on the two phones, the first and the last on the other)
        let every = size == UPRIGHT || size == SIDE;
        for c in (0..n).filter(|c| every || *c == 0 || *c == n - 1) {
            // each category's row shows, or comes up by dragging the list
            for _ in 0..12 {
                if shown(&mut r, Hit::AdvancedCategory(c)).is_some_and(|b| b.h > 10.0) {
                    break;
                }
                drag_list(&mut r, ScrollId::AdvancedCategories, 40.0);
            }
            let row = shown(&mut r, Hit::AdvancedCategory(c)).unwrap_or_else(|| panic!("{size:?} category {c}"));
            press(&mut r, row);
            assert_eq!(r.ui.advanced.map(|a| a.category), Some(c), "{size:?}");
            r.frame();
            inside(&r, &format!("{size:?} category {c}"));
            assert_eq!(words_past(&mut r, "Advanced Tool Settings"), [""; 0], "{size:?} category {c}");
            let rows = r.rect(Hit::Scroll(ScrollId::Advanced));
            assert!(rows.h > 2.0 * 29.3 && rows.w > 130.0, "{size:?} the rows' room {rows:?}");
        }
        // the foot's three parts clear of one another
        let parts =
            [Hit::Toggle(ToggleId::ShowCategory), Hit::Act(Action::AskReset), Hit::Act(Action::SaveSubToolDefault)]
                .map(|h| r.rect(h));
        for (i, a) in parts.iter().enumerate() {
            for b in &parts[i + 1..] {
                let both = a.intersect(b);
                assert!(both.w <= 0.0 || both.h <= 0.0, "{size:?} {a:?} {b:?}");
            }
        }
        let close = r.rect(Hit::Act(Action::AdvancedClose));
        press(&mut r, close);
        assert!(r.ui.advanced.is_none());
    }
}

#[test]
fn the_advanced_settings_come_back_into_a_turned_phone() {
    let mut r = phone(SIDE);
    act(&mut r, Action::Advanced);
    // moved to the screen's right foot, then the phone is turned
    if let Some(a) = r.ui.advanced.as_mut() {
        a.at = (400.0, 200.0);
    }
    for (w, h) in [UPRIGHT, SIDE] {
        r.ui.set_window(&mut r.e, w * PX, h * PX, PX / super::super::mobile::UNIT_DP, [0.0; 4]);
        r.frame();
        inside(&r, &format!("{w} x {h}"));
    }
}

#[test]
fn the_reset_buttons_words_stand_clear_of_its_picture() {
    let (mut desktop, mut tablet) = (Rig::new(LayoutKind::Desktop), Rig::tablet(1024.0, 640.0));
    let mut rigs = [phone(UPRIGHT), phone(SIZES[2])];
    for r in [&mut desktop, &mut tablet].into_iter().chain(&mut rigs) {
        act(r, Action::Advanced);
        let b = r.rect(Hit::Act(Action::AskReset));
        let shapes = drawn(r);
        let picture = shapes.iter().find_map(|s| match s {
            Shape::Glyph { x, w, icon: Icon::ResetRotation, y, .. } if b.contains(*x + 1.0, y + 5.0) => Some(x + w),
            _ => None,
        });
        let words = shapes.iter().find_map(|s| match s {
            Shape::Text { x, w, text, size, scale_x, .. } if text == "Reset all settings to default" => {
                let wide = build::text_width(text, *size) * scale_x.unwrap_or(1.0);
                Some((x + (w - wide) / 2.0, x + (w + wide) / 2.0))
            }
            _ => None,
        });
        let (picture, words) = (picture.expect("its picture"), words.expect("its words"));
        assert!(words.0 >= picture && words.1 <= b.right(), "{picture} {words:?} {b:?}");
    }
}

#[test]
fn a_settings_dynamics_fit_a_small_phone_and_can_be_closed() {
    use craftstudiopaint_engine::dynamics::{PRESSURE, RANDOM};
    use craftstudiopaint_engine::subtool::item;
    for size in SIZES {
        let mut r = phone(size);
        act(&mut r, Action::Advanced);
        reach(&mut r, Hit::DynamicsButton(item::SIZE), ScrollId::Advanced);
        assert_eq!(r.ui.dynamics, Some(item::SIZE), "{size:?}");
        for input in [PRESSURE, RANDOM] {
            let was = r.e.settings().size_effector.uses(input);
            let at = shown(&mut r, Hit::Toggle(ToggleId::DynInput(item::SIZE, input))).expect("the input's box");
            press(&mut r, at);
            assert_eq!(r.e.settings().size_effector.uses(input), !was, "{size:?}");
            if was {
                press(&mut r, at);
            }
        }
        r.frame();
        inside(&r, &format!("{size:?}"));
        let track = r.rect(Hit::Slider(SliderId::Dyn(item::SIZE, crate::detail::DynNumber::Min(PRESSURE))));
        assert!(track.w >= 60.0, "{size:?} {track:?}");
        let a = r.ui.area;
        assert_eq!(words_past(&mut r, "Brush size Dynamics"), [""; 0], "{size:?}");
        // the last curve's foot, scrolled to, lies in the popup
        r.ui.scroll_to(ScrollId::Dynamics, 1000.0);
        let foot = drawn(&mut r).iter().find_map(|s| match s {
            Shape::Text { y, h, text, .. } if text == "Fast" => Some(y + h),
            _ => None,
        });
        assert!(foot.expect("the velocity curve's foot") <= a.bottom(), "{size:?} {foot:?}");
        let close =
            r.ui.hits
                .iter()
                .rev()
                .find(|(b, h)| *h == Hit::Act(Action::DynamicsClose) && b.w < a.w)
                .map(|h| h.0)
                .expect("its close button");
        press(&mut r, close);
        assert_eq!(r.ui.dynamics, None, "{size:?}");
    }
}

#[test]
fn the_starting_and_ending_targets_fit_a_small_phone_and_can_all_be_reached() {
    use crate::detail::TARGETS_LIST;
    for size in SIZES {
        let mut r = phone(size);
        act(&mut r, Action::Advanced);
        let c =
            crate::detail::categories(&r.e).iter().position(|c| c.0 == "Starting and ending").expect("its category");
        reach(&mut r, Hit::AdvancedCategory(c as u8), ScrollId::AdvancedCategories);
        reach(&mut r, Hit::Choice(ChoiceId::Prop(crate::detail::item::TARGETS)), ScrollId::Advanced);
        assert!(r.ui.targets, "{size:?}");
        for (t, name) in TARGETS_LIST {
            let hit = Hit::Toggle(ToggleId::Target(t));
            for _ in 0..12 {
                if shown(&mut r, hit).is_some_and(|b| b.h > 10.0) {
                    break;
                }
                drag_list(&mut r, ScrollId::Targets, 40.0);
            }
            let at = shown(&mut r, hit).unwrap_or_else(|| panic!("{size:?} {name}"));
            if !crate::detail::target_state(r.e.settings(), t).0 {
                press(&mut r, at);
            }
            assert!(crate::detail::target_state(r.e.settings(), t).0, "{size:?} {name}");
            r.frame();
            inside(&r, &format!("{size:?} {name}"));
            let track = r.rect(Hit::Slider(SliderId::TargetMin(t)));
            assert!(track.w >= 45.0, "{size:?} {track:?}");
        }
        let a = r.ui.area;
        assert_eq!(words_past(&mut r, "Starting and ending"), [""; 0], "{size:?}");
        let close = r.ui.hits.iter().rev().find(|(b, h)| *h == Hit::Act(Action::TargetsClose) && b.w < a.w);
        let close = close.map(|h| h.0).expect("its close button");
        press(&mut r, close);
        assert!(!r.ui.targets, "{size:?}");
    }
}

#[test]
fn a_filters_dialog_moved_off_a_turned_phone_comes_back() {
    let mut r = phone(SIDE);
    assert!(r.e.fill_layer(Rgba::BLACK));
    act(&mut r, Action::Adjust(super::super::adjust::AdjustKind::Gaussian));
    r.frame();
    match r.ui.dialog.as_mut() {
        Some(Dialog::Adjust(a)) => a.at = (300.0, 200.0),
        d => panic!("{d:?}"),
    }
    for (w, h) in [UPRIGHT, SIDE] {
        r.ui.set_window(&mut r.e, w * PX, h * PX, PX / super::super::mobile::UNIT_DP, [0.0; 4]);
        r.frame();
        inside(&r, &format!("{w} x {h}"));
    }
}
