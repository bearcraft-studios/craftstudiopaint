//! The command bar's own buttons: sub tools of the tools that don't draw put there, buttons moved,
//! taken off and their menu, and what Command Bar Settings' other lists put on it.

use super::super::bar_tools;
use super::super::{bar_lists, bar_settings};
use super::docks1::{KINDS, bar, before_undo, drag, tablet};
use super::*;

/// How long pointer `kind` holds a row still before it drags it.
fn hold(kind: PointerKind) -> f64 {
    if kind == PointerKind::Touch { 0.6 } else { 0.0 }
}

#[test]
fn a_sub_tool_of_a_tool_that_doesnt_draw_goes_on_the_command_bar_and_is_taken_from_it() {
    let comic = palettes::comic_mode(3, 1);
    for kind in KINDS {
        for (slot, group, sub, key, mode) in [
            (13, 0, 1, "subTool:Operation\tOperation\tSelect layer", ToolMode::Operation(1)),
            (14, 0, 1, "subTool:Figure\tFigure\tCurve", ToolMode::Figure(1)),
            (17, 0, 1, "subTool:Ruler\tRuler\tCurve ruler", ToolMode::Ruler(1)),
            (18, 0, 1, "subTool:Correct line\tCorrect line\tPinch vector line", ToolMode::Correct(1)),
            (19, 0, 1, "subTool:Move\tMove\tRotate", ToolMode::Rotate),
            (16, 3, 1, "subTool:Comic\tFocus lines\tDark focus lines (curved)", comic),
        ] {
            let mut r = Rig::new(LayoutKind::Desktop);
            r.click(Hit::Tool(slot));
            if group > 0 {
                r.click(Hit::Group(group));
            }
            let row = r.find(Hit::SubTool(sub)).expect("the sub tool");
            // let go over the canvas nothing is put anywhere and nothing drawn
            drag(&mut r, kind, row, (900.0, 500.0), hold(kind));
            assert!(r.e.prefs().command_bar.is_none() && !r.e.can_undo(), "{kind:?} {key}");
            let to = before_undo(&mut r);
            drag(&mut r, kind, row, to, hold(kind));
            let held = bar(&r).into_iter().find(|g| g.iter().any(|k| k == "undo")).expect("undo's group");
            assert_eq!(held[0], key, "{kind:?}");
            // another tool in hand; the button takes the sub tool, lit while it is in hand
            r.click(Hit::Tool(1));
            assert!(!bar_tools::in_hand(&r.ui, &r.e, key));
            let button = Hit::Act(Action::TakeTool(bar_tools::button(key).expect("a button").0));
            r.click(button);
            assert_eq!((r.ui.slot, u16::from(r.ui.mode_sub), r.t.mode), (slot, sub, mode), "{key}");
            assert!(bar_tools::in_hand(&r.ui, &r.e, key));
            // the tool's first sub tool in hand: not lit
            r.click(Hit::SubTool(0));
            assert!(!bar_tools::in_hand(&r.ui, &r.e, key), "{key}");
        }
    }
    // the settings' Tools list holds them too: every one has a button, no two the same key
    let r = tablet();
    let mut keys = Vec::new();
    for tool in bar_settings::tree(&r.ui, &r.e, bar_settings::TOOLS) {
        assert!(!tool.sub.is_empty(), "{}", tool.label);
        for sub in tool.sub.iter().flat_map(|g| g.sub.iter()) {
            let Some(Action::TakeTool(key)) = sub.action else { panic!("{}", sub.label) };
            assert!(bar_tools::button(key).is_some() && bar_tools::there(&r.e, key), "{key}");
            keys.push(key);
        }
    }
    let all = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), all);
    for (tool, n) in [("Operation", 2), ("Figure", 8), ("Ruler", 8), ("Correct line", 7), ("Move", 3)] {
        let own = format!("subTool:{tool}\t");
        assert_eq!(keys.iter().filter(|k| k.starts_with(&own)).count(), n, "{tool}");
    }
    assert!(bar_tools::button("subTool:Figure\tFigure\tNo such").is_none());
}

fn finger(r: &mut Rig, phase: Phase, (x, y): (f32, f32)) {
    super::docks1::send(r, PointerKind::Touch, phase, (x, y));
}

/// Where the command bar shows button `key`, greyed or not.
fn place(r: &mut Rig, key: &str) -> R {
    r.frame();
    let at = bar(r).iter().enumerate().find_map(|(g, group)| Some((g, group.iter().position(|k| k == key)?)));
    let laid = build::command_layout(&r.ui, r.e.prefs().command_bar.as_deref(), r.ui.layout_frame().command_bar);
    let at = at.unwrap_or_else(|| panic!("{key} on the bar"));
    laid.buttons.iter().find(|b| (b.0, b.1) == at).unwrap_or_else(|| panic!("{key} shown")).2
}

fn middle(b: R) -> (f32, f32) {
    (b.x + b.w / 2.0, b.y + b.h / 2.0)
}

/// The keys of the group holding `key`.
fn group_of(r: &Rig, key: &str) -> Vec<String> {
    bar(r).into_iter().find(|g| g.iter().any(|k| k == key)).unwrap_or_else(|| panic!("{key} on the bar"))
}

#[test]
fn a_command_bar_button_dragged_moves_along_the_bar_and_off_it_goes() {
    for kind in KINDS {
        for held in [true, false] {
            for mut r in [tablet(), Rig::new(LayoutKind::Desktop)] {
                let made = bar(&r);
                let docs = r.e.document().layers.len();
                // Ctrl held (the mouse's and the pen's), or the button held still first
                let ways = |r: &mut Rig| r.t.keys.ctrl = !held;
                let still = if held { 0.6 } else { 0.0 };
                // without either it is no drag: nothing moves
                let (new, undo) = (middle(place(&mut r, "new")), place(&mut r, "undo"));
                drag(&mut r, kind, new, (undo.right() - 2.0, new.1), 0.0);
                assert!(r.e.prefs().command_bar.is_none() && r.ui.dialog.is_none(), "{kind:?}");
                // New to after Undo: it leaves its group, nothing is run
                ways(&mut r);
                drag(&mut r, kind, new, (undo.right() - 2.0, new.1), still);
                assert_eq!(group_of(&r, "undo")[..3], ["undo", "new", "redo"], "{kind:?} {held}");
                assert_eq!(group_of(&r, "open")[0], "open");
                assert!(r.ui.dialog.is_none() && r.ui.bar_tool.is_none(), "{kind:?}: New not run");
                // Redo, greyed with nothing to redo, moves the same: before Undo
                let (redo, undo) = (middle(place(&mut r, "redo")), place(&mut r, "undo"));
                drag(&mut r, kind, redo, (undo.x + 2.0, redo.1), still);
                assert_eq!(group_of(&r, "undo")[..3], ["redo", "undo", "new"], "{kind:?} {held}");
                // the settings button left of its line: into the group before
                let kept = bar(&r);
                let last = kept.last().unwrap()[0].clone();
                let before = kept[kept.len() - 2].last().unwrap().clone();
                let (from, to) = (middle(place(&mut r, &last)), place(&mut r, &before));
                drag(&mut r, kind, from, (to.right() - 1.0, from.1), still);
                assert_eq!(group_of(&r, &last).last(), Some(&last));
                assert_eq!(group_of(&r, &last).len(), kept[kept.len() - 2].len() + 1);
                // let go just off the bar it stays; well off it, it is gone, and drawing nothing
                let kept = bar(&r);
                let new = place(&mut r, "new");
                drag(&mut r, kind, middle(new), (new.x, new.bottom() + 6.0), still);
                assert_eq!(bar(&r), kept);
                drag(&mut r, kind, middle(new), (new.x + 60.0, new.bottom() + 200.0), still);
                assert!(!bar(&r).iter().flatten().any(|k| k == "new"), "{kind:?} {held}");
                assert_eq!(bar(&r).iter().flatten().count(), made.iter().flatten().count() - 1);
                assert!(!r.e.can_undo() && r.e.document().layers.len() == docs);
                // kept with the settings
                let kept = r.e.prefs().command_bar.clone();
                assert_eq!(crate::prefs::Prefs::from_json(&r.e.prefs().to_json()).command_bar, kept);
            }
        }
    }
}

#[test]
fn a_bar_buttons_menu_deletes_it_by_the_right_button_or_a_held_finger() {
    let labels = |r: &Rig| -> Vec<String> {
        let menu = r.ui.menu.expect("a menu").menu;
        build::menu_items(&r.ui, &r.e, menu).into_iter().map(|i| i.label).collect()
    };
    for by_finger in [true, false] {
        for mut r in [tablet(), Rig::new(LayoutKind::Desktop)] {
            for key in ["new", "redo"] {
                let at = middle(place(&mut r, key));
                if by_finger {
                    finger(&mut r, Phase::Down, at);
                    // (it doesn't open under the finger, which may drag the button yet)
                    assert!(!r.ui.held_menu(&mut r.e, r.clock + 0.6));
                    r.clock += 0.6;
                    finger(&mut r, Phase::Up, at);
                } else {
                    r.t.buttons = crate::modkeys::RIGHT_CLICK;
                    r.click_at(at.0, at.1);
                    r.t.buttons = 0;
                }
                assert!(r.ui.dialog.is_none(), "not run");
                assert_eq!(labels(&r), ["Delete", "Command Bar Settings..."], "{key}");
                r.click(Hit::MenuItem(0, None));
                assert!(!bar(&r).iter().flatten().any(|k| k == key), "{key}");
                assert!(r.ui.menu.is_none());
            }
            // the bar's own ground, past its last button: its settings alone
            let line = r.ui.layout_frame().command_bar;
            let end = (line.right() - 4.0, line.y + line.h / 2.0);
            if build::bar_button_at(&r.ui, &r.e, bar_settings::Bar::Command, end.0, end.1).is_none() {
                r.t.buttons = crate::modkeys::RIGHT_CLICK;
                r.click_at(end.0, end.1);
                r.t.buttons = 0;
                assert_eq!(labels(&r), ["Command Bar Settings..."]);
                r.click(Hit::MenuItem(0, None));
                assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.bar == bar_settings::Bar::Command));
            }
        }
    }
    // a finger's short press still runs its button
    let mut r = tablet();
    let at = middle(place(&mut r, "new"));
    finger(&mut r, Phase::Down, at);
    finger(&mut r, Phase::Up, at);
    assert!(r.ui.dialog.is_some() && r.ui.menu.is_none());
}

#[test]
fn while_a_bars_settings_show_its_buttons_move_at_once() {
    // (read: in the dialog a button is dragged without a key held)
    for kind in KINDS {
        let mut r = tablet();
        r.click(Hit::Act(Action::BarSettings));
        r.click(Hit::BarButton(1, 0));
        let (new, undo) = (middle(r.rect(Hit::BarButton(1, 0))), r.rect(Hit::BarButton(2, 0)));
        drag(&mut r, kind, new, (undo.right() - 2.0, new.1), 0.0);
        assert_eq!(group_of(&r, "undo")[..3], ["undo", "new", "redo"], "{kind:?}");
        // the button chosen before isn't there any more: none is
        assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.button.is_none()));
        // the selection launcher's, in its own settings
        r.click(Hit::Act(Action::DialogCancel));
        r.ui.act(&mut r.e, &mut r.t, Action::LauncherSettings);
        let first = middle(r.rect(Hit::BarButton(0, 0)));
        let third = r.rect(Hit::BarButton(0, 2));
        drag(&mut r, kind, first, (third.right() - 2.0, first.1), 0.0);
        let launcher = bar_settings::Bar::Launcher.layout(r.ui.desktop, false, r.e.prefs());
        assert_eq!(launcher[0][..3], ["crop", "invertSelection", "deselect"], "{kind:?}");
        assert_eq!(group_of(&r, "undo")[..3], ["undo", "new", "redo"], "the command bar as it was");
    }
}

/// Taps `at` with pointer `kind`.
fn tap(r: &mut Rig, kind: PointerKind, at: (f32, f32)) {
    super::docks1::send(r, kind, Phase::Down, at);
    super::docks1::send(r, kind, Phase::Up, at);
}

/// Command Bar Settings' line `label` of list `source` put after New by Add; the dialog stays open.
fn add_line(r: &mut Rig, source: usize, label: &str) {
    if r.ui.dialog.is_none() {
        r.click(Hit::Act(Action::BarSettings));
    }
    let Some(Dialog::BarSettings(b)) = r.ui.dialog.as_mut() else { panic!("the dialog") };
    b.choose_source(source);
    let shown = b.clone();
    let rows = bar_settings::shown(&r.ui, &r.e, &shown);
    let row = rows.iter().find(|w| w.label == label).unwrap_or_else(|| panic!("{label}")).clone();
    let Some(Dialog::BarSettings(b)) = r.ui.dialog.as_mut() else { panic!("the dialog") };
    b.press(&row);
    b.button = Some((1, 0));
    r.click(Hit::Act(Action::BarAdd));
}

#[test]
fn a_pop_up_palettes_button_opens_that_palette_at_the_bar_and_a_press_outside_closes_it() {
    for kind in KINDS {
        for mut r in [tablet(), Rig::new(LayoutKind::Desktop)] {
            add_line(&mut r, 1, "Layer");
            assert_eq!(group_of(&r, "new")[..2], ["new", "palette:Layer"], "{kind:?}");
            assert!(r.find(Hit::Act(Action::BarAdd)).is_none(), "on the bar already");
            r.click(Hit::Act(Action::DialogCancel));
            let (docks, canvas) = (r.ui.work.right.clone(), r.ui.canvas_rect());
            let button = r.rect(Hit::Act(Action::PopPalette(Palette::Layer)));
            tap(&mut r, kind, middle(button));
            let win = r.ui.pop_at.expect("it opens");
            assert_eq!(r.ui.work.pop, Some(Palette::Layer));
            assert!((win.y - button.bottom()).abs() < 0.01 && win.x <= button.x + 0.01, "{win:?} {button:?}");
            assert!(win.bottom() <= r.ui.area.bottom() + 0.01 && win.right() <= r.ui.area.right() + 0.01);
            assert!(r.ui.work.right == docks && r.ui.canvas_rect() == canvas, "the docks as they were");
            // it works there and stays open
            let layers = r.e.document().layers.len();
            let new = r.rect(Hit::Act(Action::Layer(LayerAction::NewLayer)));
            assert!(win.contains(new.x, new.y), "{new:?}");
            tap(&mut r, kind, middle(new));
            assert_eq!((r.e.document().layers.len(), r.ui.work.pop), (layers + 1, Some(Palette::Layer)));
            // a press outside, and one on its button, closes it; nothing is drawn
            let edits = r.e.edits();
            for out in [(win.right() + 30.0, win.bottom() - 20.0), middle(button)] {
                r.ui.work.pop = Some(Palette::Layer);
                r.frame();
                tap(&mut r, kind, out);
                assert!(r.ui.work.pop.is_none() && r.ui.pop_at.is_none(), "{kind:?} {out:?}");
            }
            assert_eq!(r.e.edits(), edits);
        }
    }
    // every palette opens inside the window, on a low one too
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1024.0, 400.0)] {
        for p in Palette::all() {
            let key = format!("palette:{}", p.name());
            let bar = vec![vec!["new".to_owned(), key]];
            r.e.set_prefs(crate::prefs::Prefs { command_bar: Some(bar), ..r.e.prefs().clone() });
            let button = r.rect(Hit::Act(Action::PopPalette(p)));
            tap(&mut r, PointerKind::Mouse, middle(button));
            let (win, a) = (r.ui.pop_at.unwrap_or_else(|| panic!("{p:?}")), r.ui.area);
            assert!(win.x >= a.x && win.y >= a.y && win.w > 20.0 && win.h > 100.0, "{p:?} {win:?}");
            assert!(win.right() <= a.right() + 0.01 && win.bottom() <= a.bottom() + 0.01, "{p:?} {win:?}");
            r.ui.pop_from_bar(p);
            assert!(r.ui.work.pop.is_none());
        }
    }
}

#[test]
fn the_options_and_the_drawing_colours_go_on_the_bar_and_do_their_thing() {
    for mut r in [tablet(), Rig::new(LayoutKind::Desktop)] {
        r.e.set_colour(Rgba::from_rgb_hex(0x112233));
        r.e.set_sub_colour(Rgba::from_rgb_hex(0x445566));
        // the options: each has a button that a kept layout reads back
        let lines = bar_settings::tree(&r.ui, &r.e, 2);
        assert_eq!(lines.len(), 7);
        for line in &lines {
            let key = build::button_key(line.action.expect("an action")).expect("a key");
            assert_eq!(bar_lists::button(key).map(|b| b.2), line.action, "{}", line.label);
        }
        add_line(&mut r, 2, "Swap main and sub color");
        add_line(&mut r, 2, "Increase brush size");
        // the main colour as it is now, and one chosen in the color settings dialog
        add_line(&mut r, 5, "Main color");
        add_line(&mut r, 5, "Choose a color");
        let Some(Dialog::ColourPick(c)) = r.ui.dialog.as_mut() else { panic!("the color dialog") };
        assert_eq!(c.colour, 0x112233);
        c.colour = 0x3366CC;
        r.click(Hit::Act(Action::DialogOk));
        assert!(matches!(r.ui.dialog, Some(Dialog::BarSettings(_))), "the settings again");
        assert_eq!(
            group_of(&r, "new")[..5],
            ["new", "colour:3366CC", "colour:112233", "option:brushSizeUp", "option:swapColours"]
        );
        // cancelled, nothing is added
        let kept = bar(&r);
        add_line(&mut r, 5, "Choose a color");
        r.click(Hit::Act(Action::DialogCancel));
        assert!(matches!(r.ui.dialog, Some(Dialog::BarSettings(_))) && bar(&r) == kept);
        r.click(Hit::Act(Action::DialogCancel));
        // each does its thing
        r.click(Hit::Act(Action::SwapColours));
        assert_eq!((r.e.colour().rgb_hex(), r.e.sub_colour().rgb_hex()), (0x445566, 0x112233));
        let button = r.rect(Hit::Act(Action::TakeColour(0x3366CC)));
        let tile = |s: &Shape| matches!(s, Shape::Rect { x, y, colour, .. } if colour & 0xFF_FFFF == 0x3366CC && button.contains(*x, *y));
        assert!(r.ui.build(&r.e, &r.t).shapes.iter().any(tile), "the colour shows on its button");
        r.click(Hit::Act(Action::TakeColour(0x3366CC)));
        assert_eq!((r.e.colour().rgb_hex(), r.e.sub_colour().rgb_hex()), (0x3366CC, 0x112233));
        let size = r.e.settings().size_px();
        r.click(Hit::Act(Action::Cmd(crate::commands::Command::BrushSizeUp)));
        assert!(r.e.settings().size_px() > size, "{size}");
        // their words (a colour's its RGB values: read)
        let words = |a: Action| super::super::tips::text(&r.ui, &r.e, Hit::Act(a));
        assert_eq!(words(Action::TakeColour(0x3366CC)).as_deref(), Some("R51 G102 B204"));
        assert_eq!(words(Action::PopPalette(Palette::Layer)).as_deref(), Some("Layer"));
        assert_eq!(words(Action::SwapColours).as_deref(), Some("Swap main and sub color"));
        for bad in ["palette:None", "option:none", "colour:12", "colour:+12345"] {
            assert!(bar_lists::button(bad).is_none(), "{bad}");
        }
    }
}
