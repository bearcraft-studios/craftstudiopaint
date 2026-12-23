//! Palettes docked by a finger, the pen and the mouse where there is no open column to take them, the
//! right strip's material buttons moved and taken off, and tools put on the command bar.

use super::super::bar_settings::{self, Bar};
use super::super::docking::{Dragged, Spot, spot_at};
use super::*;

pub(super) const KINDS: [PointerKind; 3] = [PointerKind::Touch, PointerKind::Pen, PointerKind::Mouse];

pub(super) fn send(r: &mut Rig, kind: PointerKind, phase: Phase, (x, y): (f32, f32)) {
    r.clock += 0.01;
    let ev = PointerEvent::new(1, phase, kind, x, y, 1.0, 0.0, r.clock);
    if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
        r.t.handle(&mut r.e, ev);
    }
    r.frame();
}

/// A drag with pointer `kind` from `from` to `to`, held still `hold` seconds first.
pub(super) fn drag(r: &mut Rig, kind: PointerKind, from: (f32, f32), to: (f32, f32), hold: f64) {
    send(r, kind, Phase::Down, from);
    r.clock += hold;
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        send(r, kind, Phase::Move, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    send(r, kind, Phase::Up, to);
}

pub(super) fn tablet() -> Rig {
    Rig::tablet(1024.0, 640.0)
}

/// Palette `p` in a window of its own at (400, 300).
fn float(r: &mut Rig, p: Palette) {
    assert!(r.ui.work.dock(Dragged::Palette(p), None, (200.0, 180.0), (400.0, 300.0)));
    r.frame();
}

fn title(r: &mut Rig) -> (f32, f32) {
    r.find(Hit::FloatTitle(0)).expect("the window's title bar")
}

#[test]
fn the_tool_palette_moved_out_goes_back_to_the_windows_edge() {
    for kind in KINDS {
        let mut r = tablet();
        let before = r.ui.work.clone();
        let tab = r.find(Hit::Tab { side: Side::Left, col: 0, booth: 0, tab: 0 }).expect("the Tool palette's tab");
        drag(&mut r, kind, tab, (500.0, 300.0), 0.0);
        assert_eq!((r.ui.work.left.len(), r.ui.work.floats.len()), (2, 1), "{kind:?}: out");
        let at = title(&mut r);
        // against the window's edge, beside the tool group's column folded to its 14 unit bar
        drag(&mut r, kind, at, (2.0, 320.0), 0.0);
        assert!(r.ui.work.floats.is_empty(), "{kind:?}: docked");
        assert_eq!(r.ui.work.left, before.left, "{kind:?}: as it was");
    }
}

#[test]
fn a_narrow_windows_marks_drag_it_and_still_fold_and_close_it() {
    for kind in KINDS {
        for close in [false, true] {
            let mark = if close { Hit::FloatClose(0) } else { Hit::FloatFold(0) };
            let mut r = tablet();
            assert!(r.ui.work.dock(Dragged::Palette(Palette::Tool), None, (41.0, 400.0), (400.0, 100.0)));
            // the marks cover the middle of its title bar, 51.7 units across
            let bar = r.rect(Hit::FloatTitle(0));
            let middle = (bar.x + bar.w / 2.0, bar.y + bar.h / 2.0);
            assert_eq!(draw::Out::hit_at(&r.ui.hits, middle.0, middle.1).map(|h| h.1), Some(Hit::FloatFold(0)));
            let at = r.find(mark).expect("the mark");
            drag(&mut r, kind, at, (at.0 + 120.0, at.1 + 80.0), 0.0);
            let f = &r.ui.work.floats[0];
            assert!((f.x - 520.0).abs() < 0.01 && (f.y - 180.0).abs() < 0.01, "{kind:?}: {} {}", f.x, f.y);
            assert!(!f.folded && f.booth.tabs == [Palette::Tool], "{kind:?}: neither folded nor closed");
            // pressed without a drag they do as they show
            let at = r.find(mark).expect("the mark");
            drag(&mut r, kind, at, (at.0 + 1.0, at.1), 0.0);
            let f = &r.ui.work.floats[0];
            assert_eq!((f.folded, f.booth.tabs.is_empty()), (!close, close), "{kind:?}");
        }
    }
}

#[test]
fn a_tool_list_too_long_for_its_room_scrolls_and_gives_up_a_tool_dragged_sideways() {
    for kind in [PointerKind::Pen, PointerKind::Mouse] {
        let mut r = Rig::new(LayoutKind::Desktop);
        r.ui.set_window(&mut r.e, 1707.0, 500.0, 1.0, [0.0; 4]);
        let at = r.find(Hit::Tool(6)).expect("a tool");
        // up along the list and on over the command bar: it scrolls, the bar stays as it was
        let over = (at.0, r.ui.layout_frame().command_bar.y + 4.0);
        drag(&mut r, kind, at, over, 0.0);
        assert!(r.ui.scroll.get(&ScrollId::Tools).copied().unwrap_or(0.0) > 30.0, "{kind:?}");
        assert_eq!(r.e.prefs().command_bar, None, "{kind:?}");
        // moved sideways, slantwise off the list's side, or held first, the tool comes along
        for (way, hold) in [(0, 0.0), (1, 0.0), (2, 0.6)] {
            let mut r = Rig::new(LayoutKind::Desktop);
            r.ui.set_window(&mut r.e, 1707.0, 500.0, 1.0, [0.0; 4]);
            let at = r.find(Hit::Tool(6)).expect("a tool");
            let to = before_undo(&mut r);
            if way < 2 {
                send(&mut r, kind, Phase::Down, at);
                let first = if way == 0 { (at.0 + 40.0, at.1) } else { (at.0 + 5.0, at.1 - 20.0) };
                send(&mut r, kind, Phase::Move, first);
                send(&mut r, kind, Phase::Move, to);
                send(&mut r, kind, Phase::Up, to);
            } else {
                drag(&mut r, kind, at, to, hold);
            }
            let held = bar(&r).iter().flatten().filter(|k| k.starts_with("tool:")).count();
            assert_eq!(held, 1, "{kind:?} {way}");
        }
    }
}

#[test]
fn a_finger_reaches_a_docks_side_from_further_over_the_canvas_than_the_mouse() {
    for (kind, docks) in [(PointerKind::Touch, true), (PointerKind::Mouse, false), (PointerKind::Pen, false)] {
        let mut r = tablet();
        float(&mut r, Palette::ColourWheel);
        let edge = r.ui.layout_frame().canvas.x;
        let at = title(&mut r);
        drag(&mut r, kind, at, (edge + 18.0, 400.0), 0.0);
        assert_eq!(r.ui.work.floats.is_empty(), docks, "{kind:?}");
        assert_eq!(r.ui.work.left.len(), if docks { 4 } else { 3 }, "{kind:?}");
    }
    // the mouse's as measured: 8 units
    let mut r = tablet();
    float(&mut r, Palette::ColourWheel);
    let edge = r.ui.layout_frame().canvas.x;
    let at = title(&mut r);
    drag(&mut r, PointerKind::Mouse, at, (edge + 6.0, 400.0), 0.0);
    assert_eq!(r.ui.work.find(Palette::ColourWheel), Some((Side::Left, 3, 0, 0)));
}

#[test]
fn a_palette_docks_into_a_folded_column_and_a_strip_of_icons() {
    for kind in KINDS {
        // the tool group's column folded to its bar: into its first booth, the column opened for it
        let mut r = tablet();
        assert!(r.ui.work.left[1].collapsed);
        float(&mut r, Palette::Layer);
        let bar = r.ui.layout_frame().left[1].0;
        let at = title(&mut r);
        drag(&mut r, kind, at, (bar.x + bar.w / 2.0, 400.0), 0.0);
        assert_eq!(r.ui.work.find(Palette::Layer), Some((Side::Left, 1, 0, 3)), "{kind:?}");
        assert!(r.ui.work.shows(Palette::Layer) && !r.ui.work.left[1].collapsed);
        // the right strip's icons: after the one it is let go on the lower half of
        let mut r = tablet();
        float(&mut r, Palette::ColourWheel);
        let icon = r.rect(Hit::StripIcon { side: Side::Right, col: 0, booth: 0, tab: 0 });
        let at = title(&mut r);
        drag(&mut r, kind, at, (icon.x + icon.w / 2.0, icon.y + icon.h * 0.75), 0.0);
        assert_eq!(r.ui.work.find(Palette::ColourWheel), Some((Side::Right, 0, 0, 1)), "{kind:?}");
        assert!(r.ui.work.shows(Palette::ColourWheel));
    }
}

#[test]
fn a_side_with_nothing_left_takes_a_palette_at_the_windows_edge() {
    for kind in KINDS {
        let mut r = Rig::new(LayoutKind::Desktop);
        for p in Palette::all() {
            if p != Palette::Navigator {
                r.ui.hide_palette(&mut r.e, p);
            }
        }
        float(&mut r, Palette::Navigator);
        let f = r.ui.layout_frame();
        assert!(f.left.iter().chain(&f.right).all(|(c, _)| c.w == 0.0), "{kind:?}: {:?} {:?}", f.left, f.right);
        let at = title(&mut r);
        drag(&mut r, kind, at, (1.0, 500.0), 0.0);
        assert_eq!(r.ui.work.find(Palette::Navigator).map(|p| p.0), Some(Side::Left), "{kind:?}");
        assert!(r.ui.work.floats.iter().all(|f| f.booth.tabs.is_empty()));
        // and over to the other edge by its tab
        let (side, col, booth, tab) = r.ui.work.find(Palette::Navigator).unwrap();
        let tab = r.find(Hit::Tab { side, col, booth, tab }).expect("its tab");
        let right = r.ui.area.right();
        drag(&mut r, kind, tab, (right - 1.0, 500.0), 0.0);
        assert_eq!(r.ui.work.find(Palette::Navigator).map(|p| p.0), Some(Side::Right), "{kind:?}");
        assert!(r.ui.work.shows(Palette::Navigator));
    }
}

#[test]
fn a_press_on_a_windows_title_bar_docks_nothing() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let dock = r.ui.layout_frame().right[1].0;
    assert!(r.ui.work.dock(Dragged::Palette(Palette::ColourSlider), None, (150.0, 100.0), (dock.x + 20.0, 400.0)));
    let at = title(&mut r);
    drag(&mut r, PointerKind::Touch, at, (at.0 + 3.0, at.1 + 2.0), 0.0);
    assert_eq!(r.ui.work.floats.len(), 1);
}

#[test]
fn a_strips_material_button_drags_its_palette_to_the_left() {
    let button = Hit::Act(Action::ShowMaterial(0));
    for (kind, tab) in KINDS.into_iter().flat_map(|k| [(k, true), (k, false)]) {
        for mut r in [tablet(), Rig::new(LayoutKind::Desktop)] {
            let before = r.ui.work.clone();
            let at = r.find(button).expect("the strip's material button");
            // let go on its own button after a wobble, it stays
            drag(&mut r, kind, at, (at.0 + 2.0, at.1 + 12.0), 0.0);
            assert_eq!(r.ui.work, before, "{kind:?}");
            // by its button, or opened and by its tab
            let from = if tab {
                r.click(button);
                let (side, col, booth, tab) = r.ui.work.find(Palette::Material(0)).expect("open");
                r.find(Hit::Tab { side, col, booth, tab }).expect("its tab")
            } else {
                at
            };
            drag(&mut r, kind, from, (2.0, 400.0), 0.0);
            assert_eq!(r.ui.work.find(Palette::Material(0)), Some((Side::Left, 0, 0, 0)), "{kind:?} {tab}");
            assert!(r.ui.work.shows(Palette::Material(0)));
            // its button went with it, the other three stay; the dock's own palettes are back
            assert!(r.find(button).is_none() && r.find(Hit::Act(Action::ShowMaterial(7))).is_some());
            let dock = r.ui.work.right.iter().find(|c| !c.booths.is_empty()).expect("the dock");
            assert_eq!(dock.page, None, "{kind:?} {tab}");
            // folded, the new column shows the palette's icon
            r.ui.work.left[0].collapsed = true;
            assert!(r.find(Hit::StripIcon { side: Side::Left, col: 0, booth: 0, tab: 0 }).is_some());
        }
    }
}

#[test]
fn hidden_material_palettes_leave_the_strip_and_the_right_side_goes_with_the_last_one() {
    for kind in [LayoutKind::Tablet, LayoutKind::Desktop] {
        let mut r = if kind == LayoutKind::Tablet { tablet() } else { Rig::new(kind) };
        let button = |k: u8| Hit::Act(Action::ShowMaterial(k));
        // the strip's button opens and shuts its palette, and stays
        r.click(button(0));
        r.click(button(0));
        assert!(!r.ui.work.shows(Palette::Material(0)) && r.find(button(0)).is_some());
        // shown and hidden from the Window menu, the button goes too
        for k in [0, 7, 8, 9] {
            let line = Action::TogglePalette(Palette::Material(k));
            r.ui.act(&mut r.e, &mut r.t, line);
            assert!(r.ui.work.shows(Palette::Material(k)));
            r.ui.act(&mut r.e, &mut r.t, line);
            assert!(r.find(button(k)).is_none(), "{kind:?} {k}");
        }
        let canvas = r.ui.layout_frame().canvas.right();
        for p in Palette::all() {
            if r.ui.work.find(p).is_some_and(|f| f.0 == Side::Right) {
                r.ui.hide_palette(&mut r.e, p);
            }
        }
        r.frame();
        let f = r.ui.layout_frame();
        assert!(f.right.iter().all(|(c, s)| c.w == 0.0 && s.w == 0.0), "{kind:?} {:?}", f.right);
        assert!(f.canvas.right() > canvas && r.ui.area.right() - f.canvas.right() < 13.0, "{kind:?}");
        // kept between launches; the line brings a button back in its place
        let kept = crate::settings::workspace_json(&r.ui.work);
        let mut back = layout::Workspace::for_app(kind, r.ui.work.size, r.ui.desktop);
        crate::settings::apply_workspace(&mut back, &kept);
        assert_eq!(back.strip_materials, Vec::<u8>::new());
        for k in [8, 0] {
            r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::Material(k)));
        }
        assert_eq!(r.ui.work.strip_materials, vec![0, 8]);
        assert!(r.find(button(0)).is_some() && r.find(button(8)).is_some());
    }
}

pub(super) fn bar(r: &Rig) -> Vec<Vec<String>> {
    Bar::Command.layout(r.ui.desktop, false, r.e.prefs())
}

/// The middle of the command bar's button Undo's left half: what lands there goes before it.
pub(super) fn before_undo(r: &mut Rig) -> (f32, f32) {
    // (from the bar's own layout: with nothing to undo the button is greyed and takes no press)
    r.frame();
    let (g, i) = bar(r)
        .iter()
        .enumerate()
        .find_map(|(g, group)| Some((g, group.iter().position(|k| k == "undo")?)))
        .expect("undo on the bar");
    let laid = build::command_layout(&r.ui, r.e.prefs().command_bar.as_deref(), r.ui.layout_frame().command_bar);
    let u = laid.buttons.iter().find(|b| (b.0, b.1) == (g, i)).expect("undo shown").2;
    (u.x + u.w * 0.25, u.y + u.h / 2.0)
}

/// The tool group column open, the Pen in hand.
fn with_pen(mut r: Rig) -> Rig {
    r.ui.work.left[1].collapsed = false;
    r.click(Hit::Tool(1));
    r
}

#[test]
fn a_sub_tool_dragged_onto_the_command_bar_is_a_button_that_takes_it() {
    for (n, kind) in KINDS.into_iter().enumerate() {
        for desktop in [true, false] {
            let mut r = with_pen(if desktop { Rig::new(LayoutKind::Desktop) } else { tablet() });
            let row = r.find(Hit::SubTool(1)).expect("the second sub tool");
            let to = before_undo(&mut r);
            let names: Vec<String> = r.e.tools().group().unwrap().sub_tools.iter().map(|s| s.name.clone()).collect();
            // a finger holds the row still first: moved at once it scrolls the list
            if n == 0 {
                drag(&mut r, kind, row, to, 0.0);
                assert_eq!(r.e.prefs().command_bar, None, "scrolled");
                r.ui.scroll.clear();
                r.frame();
            }
            drag(&mut r, kind, row, to, if n == 0 { 0.6 } else { 0.0 });
            let now: Vec<String> = r.e.tools().group().unwrap().sub_tools.iter().map(|s| s.name.clone()).collect();
            assert_eq!(now, names, "the list keeps its order");
            let group = bar(&r).into_iter().find(|g| g.iter().any(|k| k == "undo")).expect("undo's group");
            assert_eq!(group.len(), 3, "{kind:?} {desktop}: {group:?}");
            let key = super::super::bar_tools::button(&group[0]).expect("a tool's key").0;
            assert_eq!(super::super::bar_tools::label(key), names[1]);
            // kept, and dragged there again only moved
            assert_eq!(crate::prefs::Prefs::from_json(&r.e.prefs().to_json()).command_bar, r.e.prefs().command_bar);
            drag(&mut r, kind, row, to, 0.6);
            assert_eq!(bar(&r).iter().flatten().filter(|k| *k == key).count(), 1);
            // another tool in hand; the button takes the sub tool, lit while it is in hand
            let button = Hit::Act(Action::TakeTool(key));
            r.click(Hit::Tool(4));
            assert!(!super::super::bar_tools::in_hand(&r.ui, &r.e, key));
            r.click(button);
            assert_eq!((r.ui.slot, r.e.tools().sub_tool().name.clone()), (1, names[1].clone()));
            assert!(super::super::bar_tools::in_hand(&r.ui, &r.e, key));
            assert_eq!(super::super::tips::text(&r.ui, &r.e, button), Some(names[1].clone()));
        }
    }
}

#[test]
fn tools_and_tool_groups_go_on_the_command_bar_too_and_a_drag_elsewhere_changes_nothing() {
    for (kind, hold) in [(PointerKind::Touch, 0.6), (PointerKind::Pen, 0.0), (PointerKind::Mouse, 0.0)] {
        // the Brush: the first tool as shipped with two groups, its first in hand
        let mut r = Rig::new(LayoutKind::Desktop);
        r.click(Hit::Tool(3));
        assert_eq!(r.e.tools().tool().map(|t| (t.groups.len(), t.selected)), Some((2, 0)));
        let to = before_undo(&mut r);
        let tool = r.find(Hit::Tool(13)).expect("the Operation tool");
        drag(&mut r, kind, tool, (900.0, 500.0), hold);
        assert!(r.e.prefs().command_bar.is_none() && r.ui.slot == 3 && !r.e.can_undo(), "{kind:?}");
        drag(&mut r, kind, tool, to, hold);
        let group = r.find(Hit::Group(1)).expect("the second group");
        let name = r.e.tools().tool().unwrap().groups[1].name.clone();
        let to = before_undo(&mut r);
        drag(&mut r, kind, group, to, hold);
        let keys = bar(&r).into_iter().find(|g| g.iter().any(|k| k == "undo")).expect("undo's group");
        assert_eq!(keys[..2], ["tool:Operation".to_owned(), format!("toolGroup:Brush\t{name}")], "{kind:?}");
        let take = |r: &mut Rig, key: &str| {
            let k = super::super::bar_tools::button(key).unwrap().0;
            r.click(Hit::Act(Action::TakeTool(k)));
        };
        take(&mut r, &keys[0]);
        assert_eq!(r.ui.slot, 13);
        take(&mut r, &keys[1]);
        assert_eq!((r.ui.slot, r.e.tools().tool().unwrap().selected), (3, 1));
    }
}

#[test]
fn command_bar_settings_adds_tools_from_its_list_and_renamed_ones_are_followed() {
    let mut r = with_pen(tablet());
    r.click(Hit::Act(Action::BarSettings));
    if let Some(Dialog::BarSettings(b)) = r.ui.dialog.as_mut() {
        b.choose_source(bar_settings::TOOLS);
    }
    let rows = |r: &Rig| match r.ui.dialog.as_ref() {
        Some(Dialog::BarSettings(b)) => bar_settings::shown(&r.ui, &r.e, b),
        d => panic!("{d:?}"),
    };
    // the Tool palette's tools (its greyed first slot left out), each opening on its groups
    assert_eq!(rows(&r).len(), super::super::palettes::SLOTS.len() - 1);
    assert_eq!(rows(&r)[0].label, "Pen");
    r.click(Hit::BarRow(0));
    r.click(Hit::BarRow(1));
    let sub = r.e.tools().tools.iter().find(|t| t.name == "Pen").unwrap().groups[0].sub_tools[0].name.clone();
    assert_eq!((rows(&r)[2].label.clone(), rows(&r)[2].depth), (sub.clone(), 2));
    r.click(Hit::BarRow(2));
    r.click(Hit::BarButton(2, 0));
    r.click(Hit::Act(Action::BarAdd));
    let key = bar(&r)[2][1].clone();
    assert_eq!(super::super::bar_tools::label(&key), sub);
    assert!(r.find(Hit::Act(Action::BarAdd)).is_none(), "already on the bar");
    // a line dragged by a finger held on it lands on the bar as the mouse's does
    let line = r.find(Hit::BarRow(0)).expect("the Pen's line");
    let first = r.rect(Hit::BarButton(1, 0));
    drag(&mut r, PointerKind::Touch, line, (first.x + 2.0, first.y + 4.0), 0.6);
    assert_eq!(bar(&r)[1][0], "tool:Pen");
    r.click(Hit::Act(Action::DialogCancel));
    // renamed, its button follows; deleted, it stays greyed
    r.e.tools_mut().select_group(0);
    r.e.tools_mut().select_sub_tool(0);
    let names = super::super::bar_tools::names_in_hand(&r.e);
    assert!(r.e.tools_mut().set_properties("Inky", None));
    super::super::bar_tools::follow_names(&mut r.e, &names);
    let key = bar(&r)[2][1].clone();
    assert_eq!(super::super::bar_tools::label(&key), "Inky");
    let button = Hit::Act(Action::TakeTool(super::super::bar_tools::button(&key).unwrap().0));
    assert!(r.find(button).is_some());
    assert!(r.e.tools_mut().delete_sub_tool());
    assert!(r.find(button).is_none() && bar(&r)[2][1] == key);
    // keys that name no tool are left out as the unknown ones are
    for bad in ["tool:Nothing", "tool:Downloads", "subTool:Pen", "toolGroup:", "subTool:No\tA\tB"] {
        assert!(super::super::bar_tools::button(bad).is_none(), "{bad}");
    }
}

#[test]
fn the_open_docks_spots_are_the_measured_ones_beside_folded_columns() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.frame();
    let what = Dragged::Palette(Palette::Navigator);
    let f = r.ui.layout_frame();
    // 12 px at 150 %: 8.5 px in from a column's side is the side, 15.5 px in the room
    let edge = f.left[1].0.x;
    let at = |px: f32| spot_at(&r.ui, what, edge + px / 1.5, 700.0).map(|s| s.0);
    assert_eq!(at(8.5), Some(Spot::Column { side: Side::Left, at: 1 }));
    assert!(matches!(at(15.5), Some(Spot::Room { side: Side::Left, col: 1, .. })));
    // folded, its icons take a palette between them; the lines either side still take a column
    r.click(Hit::Fold { side: Side::Left, col: 1 });
    let strip = r.ui.layout_frame().left[1].0;
    let side = |x: f32| spot_at(&r.ui, what, x, 500.0).map(|s| s.0);
    assert_eq!(side(strip.x + 1.0), Some(Spot::Column { side: Side::Left, at: 1 }));
    assert_eq!(side(strip.right() - 1.0), Some(Spot::Column { side: Side::Left, at: 2 }));
    assert!(matches!(side(strip.x + strip.w / 2.0), Some(Spot::Tabs { col: 1, .. } | Spot::Room { col: 1, .. })));
}
