//! Shortcut Settings and the keys it sets: every command's and tool's, moved, added and taken away, in the
//! menus and between launches.

use super::*;
use crate::prefs::Prefs;
use crate::shortcuts::{KeyMap, Keys};
use crate::ui::auto_action::{AutoDo, Place};
use crate::ui::shortcut_settings::{Ask, ShortcutAction as S, ShortcutSettings, lines};

fn k(text: &str) -> Keys {
    Keys::parse(text).unwrap_or_else(|| panic!("{text} is no key"))
}

/// Keys pressed as the apps tell them: true when they did something.
fn press(r: &mut Rig, text: &str) -> bool {
    let keys = k(text);
    let took = r.ui.key(&mut r.e, &mut r.t, keys.key(), keys.ctrl, keys.shift, keys.alt);
    r.clock += 0.01;
    took || r.ui.later_key(&mut r.e, &mut r.t, &keys, r.clock)
}

/// ... and let go `after` seconds.
fn let_go(r: &mut Rig, text: &str, after: f64) -> bool {
    r.clock += after;
    r.ui.tool_key_up(&mut r.e, &mut r.t, k(text).key(), r.clock)
}

fn slot(r: &Rig) -> &'static str {
    palettes::SLOTS[usize::from(r.ui.slot)].name
}

fn click(r: &mut Rig, a: S) {
    r.click(Hit::Act(Action::Shortcuts(a)));
}

fn dialog(r: &Rig) -> &ShortcutSettings {
    match &r.ui.dialog {
        Some(Dialog::Shortcuts(d)) => d,
        other => panic!("{other:?}"),
    }
}

/// The row of line `label` in the list as it is open.
fn row(r: &Rig, label: &str) -> usize {
    let all = lines(&r.ui, &r.e, dialog(r));
    all.iter().position(|l| l.row.label == label).unwrap_or_else(|| panic!("{label} not among {all:?}"))
}

/// Presses line `label`'s row, scrolled to.
fn choose(r: &mut Rig, label: &str) {
    let i = row(r, label);
    choose_row(r, i);
}

fn choose_row(r: &mut Rig, i: usize) {
    r.ui.scroll.insert(ScrollId::BarSettings, i as f32 * shortcut_settings::ROW);
    r.click(Hit::BarRow(i as u16));
}

fn open(r: &mut Rig, category: usize) {
    r.ui.act(&mut r.e, &mut r.t, Action::Shortcuts(S::Open));
    if category != 0 {
        r.click(Hit::Choice(ChoiceId::BarSource));
        r.click(Hit::PopupItem(category as u16));
    }
    r.frame();
}

/// The keys of the row of `label`.
fn keys_shown(r: &Rig, label: &str) -> String {
    let i = row(r, label);
    lines(&r.ui, &r.e, dialog(r))[i].keys.clone()
}

/// The menu line that does `a`.
fn menu_keys(r: &Rig, menu: u8, a: Action) -> &'static str {
    fn find(v: &[menus::Item], a: Action) -> Option<&'static str> {
        v.iter().find_map(|it| if it.action == Some(a) { Some(it.keys) } else { find(&it.sub, a) })
    }
    find(&build::menu_items(&r.ui, &r.e, menu), a).unwrap_or_else(|| panic!("{a:?} not in menu {menu}"))
}

#[test]
fn it_opens_from_every_layouts_menu_with_the_measured_places_and_lists() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let line = build::menu_items(&r.ui, &r.e, 0).into_iter().find(|i| i.label == "Shortcut Settings...").expect("line");
    assert!(line.enabled && line.keys == "Ctrl+Shift+Alt+K");
    for items in [menus::logo_items(), menus::phone_app_items()] {
        let it = items.into_iter().find(|i| i.label == "Shortcut Settings...").expect("its line");
        assert!(it.enabled && it.action == Some(Action::Shortcuts(S::Open)));
    }
    assert!(press(&mut r, "Ctrl+Shift+Alt+K"));
    let ok = r.rect(Hit::Act(Action::DialogOk));
    let from = |q: R| (q.x - ok.x + 605.0, q.y - ok.y + 34.0, q.w, q.h);
    let reset = r.rect(Hit::Act(Action::Shortcuts(S::Reset)));
    assert_eq!((from(ok), from(reset)), ((605.0, 34.0, 80.0, 25.0), (605.0, 104.0, 80.0, 25.0)));
    // greyed until a command is chosen; a menu's own line isn't one
    assert!(r.find(Hit::Act(Action::Shortcuts(S::Edit))).is_none());
    choose(&mut r, "File");
    assert!(r.find(Hit::Act(Action::Shortcuts(S::Edit))).is_none());
    choose(&mut r, "New");
    assert_eq!(from(r.rect(Hit::Act(Action::Shortcuts(S::Edit)))), (470.0, 79.0, 120.0, 25.0));
    assert_eq!(keys_shown(&r, "New"), "Ctrl+N");
    // a command's other keys on rows of their own
    let at = row(&r, "Save as");
    let all = lines(&r.ui, &r.e, dialog(&r));
    let three: Vec<&str> = all[at..at + 3].iter().map(|l| l.keys.as_str()).collect();
    assert_eq!(three, ["Shift+Alt+S", "Ctrl+Shift+S", "Ctrl+Alt+S"]);
    // the five categories, the pop-up palettes under a line of theirs that is open
    r.click(Hit::Choice(ChoiceId::BarSource));
    let names = r.ui.popup.as_ref().expect("its list").items.clone();
    assert_eq!(names, ["Menu commands", "Pop-up palettes", "Options", "Tools", "Auto actions"]);
    r.click(Hit::PopupItem(1));
    assert!(lines(&r.ui, &r.e, dialog(&r)).iter().any(|l| l.row.depth == 1 && l.id == Some("palette:Navigator")));
    // the auto actions, a line each with no key as the app comes
    r.click(Hit::Choice(ChoiceId::BarSource));
    r.click(Hit::PopupItem(4));
    let shown = lines(&r.ui, &r.e, dialog(&r));
    let actions = r.ui.auto.keys();
    assert!(!actions.is_empty() && shown.len() == actions.len());
    for (line, (key, name)) in shown.iter().zip(&actions) {
        assert_eq!((line.row.label.as_str(), line.id, line.keys.as_str()), (name.as_str(), Some(key.as_str()), ""));
    }
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none());
}

#[test]
fn every_key_the_app_comes_with_belongs_to_one_line_of_the_lists() {
    // (every tool in hand once: the lists hold them all)
    for desktop in [true, false] {
        let mut r = if desktop { Rig::new(LayoutKind::Desktop) } else { Rig::tablet(1280.0, 800.0) };
        r.ui.act(&mut r.e, &mut r.t, Action::Shortcuts(S::Open));
        let mut listed = std::collections::BTreeMap::new();
        for source in 0..shortcut_settings::CATEGORIES {
            fn ids(v: &[menus::Item], out: &mut std::collections::BTreeMap<&'static str, String>) {
                for it in v {
                    if let Some(id) = it.action.and_then(keys::id_of) {
                        out.insert(id, it.label.clone());
                    }
                    ids(&it.sub, out);
                }
            }
            ids(&keys::tree(&r.ui, &r.e, source), &mut listed);
        }
        let mut seen = std::collections::BTreeMap::new();
        for id in listed.keys().filter(|id| !bar_tools::is_tool(id)) {
            for key in keys::made_for(&r.e, id) {
                assert_eq!(seen.insert(key.clone(), *id), None, "{} twice", key.text());
            }
        }
        // each key the tables answer has its line, but those of lines this app's menus don't have
        let mut lost = Vec::new();
        for name in crate::shortcuts::names() {
            for held in 0..8u8 {
                let (c, s, a) = (held & 1 != 0, held & 2 != 0, held & 4 != 0);
                let key = Keys::new(&name, c, s, a).expect("a key");
                // (the pen's and the eraser's are their tools')
                let view = crate::commands::shortcut(&name, c, s, a)
                    .is_some_and(|c| !matches!(c, Command::Pen | Command::Eraser));
                if (view || menus::shortcut(&name, c, s, a).is_some()) && !seen.contains_key(&key) {
                    lost.push(key.text());
                }
            }
        }
        lost.retain(|k| desktop || k != "Ctrl+Q");
        assert!(lost.is_empty(), "no line has {lost:?} (desktop {desktop})");
        // the tools' letters, as measured
        let letters = |c: &str| -> Vec<&str> {
            let with = listed.keys().filter(|id| bar_tools::is_tool(id) && keys::made_for(&r.e, id).contains(&k(c)));
            with.copied().collect()
        };
        assert_eq!(letters("H"), ["subTool:Move\tMove\tHand"]);
        assert_eq!(letters("I"), ["tool:Eyedropper"]);
        assert_eq!(letters("U"), ["tool:Figure", "tool:Ruler"]);
        assert_eq!(letters("P"), ["tool:Pen", "tool:Sketch"]);
        for id in listed.keys() {
            assert!(!id.contains("Own("), "{id}");
        }
    }
}

#[test]
fn a_key_edited_is_kept_by_ok_and_shows_in_the_menu() {
    let mut r = Rig::new(LayoutKind::Desktop);
    assert_eq!(menu_keys(&r, 0, Action::New), "Ctrl+N");
    open(&mut r, 0);
    choose(&mut r, "File");
    choose(&mut r, "New");
    click(&mut r, S::Edit);
    // Esc leaves it; the dialog stays
    assert!(press(&mut r, "F5"));
    assert!(r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false));
    assert_eq!(keys_shown(&r, "New"), "Ctrl+N");
    // the last key pressed counts, Enter takes it; a key that can't be one changes nothing
    click(&mut r, S::Edit);
    press(&mut r, "F5");
    press(&mut r, "Ctrl+Shift+Alt+F9");
    r.ui.key(&mut r.e, &mut r.t, "Space", false, false, false);
    r.ui.key(&mut r.e, &mut r.t, "Enter", false, false, false);
    assert_eq!(keys_shown(&r, "New"), "Ctrl+Shift+Alt+F9");
    // one more, taken by a press on the dialog
    click(&mut r, S::Add);
    press(&mut r, "F5");
    let ok = r.rect(Hit::Act(Action::DialogOk));
    r.click_at(ok.x, ok.y + 300.0);
    let at = row(&r, "New");
    assert_eq!(lines(&r.ui, &r.e, dialog(&r))[at + 1].keys, "F5");
    // nothing kept before OK
    assert!(r.e.prefs().shortcuts.is_empty());
    let before = r.e.setting_changes();
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.dialog.is_none() && r.e.setting_changes() != before);
    let own = r.e.prefs().shortcuts.get("menu:New").map(<[Keys]>::to_vec);
    assert_eq!(own, Some(vec![k("Ctrl+Shift+Alt+F9"), k("F5")]));
    assert_eq!(menu_keys(&r, 0, Action::New), "Ctrl+Shift+Alt+F9");
    // the old key does nothing, both new ones do; the rest as they were
    assert!(!press(&mut r, "Ctrl+N"));
    for key in ["F5", "Ctrl+Shift+Alt+F9"] {
        assert!(press(&mut r, key), "{key}");
        assert!(matches!(r.ui.dialog.take(), Some(Dialog::NewCanvas(_))), "{key}");
    }
    assert!(press(&mut r, "Ctrl+K") && matches!(r.ui.dialog.take(), Some(Dialog::Preferences { .. })));
    // only what was changed is written out, and it reads back
    let json = r.e.prefs().to_json();
    assert_eq!(json["shortcuts"].as_object().map(|m| m.len()), Some(1));
    assert_eq!(Prefs::from_json(&json).shortcuts, r.e.prefs().shortcuts);
    assert!(Prefs::default().to_json().get("shortcuts").is_none());
}

#[test]
fn a_key_somebody_has_is_moved_only_when_said_so() {
    let mut r = Rig::new(LayoutKind::Desktop);
    open(&mut r, 0);
    choose(&mut r, "File");
    choose(&mut r, "New");
    for yes in [false, true] {
        click(&mut r, S::Edit);
        press(&mut r, "Ctrl+O");
        r.ui.key(&mut r.e, &mut r.t, "Enter", false, false, false);
        match &dialog(&r).ask {
            Some(Ask::Taken { lines, .. }) => {
                assert!(lines[0].contains("Ctrl+O") && lines[0].contains("Open") && lines[1].contains("New"));
            }
            other => panic!("{other:?}"),
        }
        if !yes {
            r.click(Hit::Act(Action::DialogCancel));
            assert_eq!((keys_shown(&r, "New"), keys_shown(&r, "Open")), ("Ctrl+N".into(), "Ctrl+O".into()));
        }
    }
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!((keys_shown(&r, "New"), keys_shown(&r, "Open")), ("Ctrl+O".into(), String::new()));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(menu_keys(&r, 0, Action::Open), "");
    assert!(press(&mut r, "Ctrl+O") && matches!(r.ui.dialog.take(), Some(Dialog::NewCanvas(_))));
    // Reset, asked first, puts all of them back; OK keeps that
    open(&mut r, 0);
    click(&mut r, S::Reset);
    assert_eq!(dialog(&r).ask, Some(Ask::Reset));
    r.click(Hit::Act(Action::DialogOk));
    assert!(dialog(&r).map.is_empty() && !r.e.prefs().shortcuts.is_empty());
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.e.prefs().shortcuts.is_empty());
    assert_eq!(menu_keys(&r, 0, Action::Open), "Ctrl+O");
}

#[test]
fn keys_taken_away_do_nothing_and_a_greyed_command_neither() {
    let mut r = Rig::new(LayoutKind::Desktop);
    open(&mut r, 0);
    choose(&mut r, "Edit");
    choose(&mut r, "Undo");
    click(&mut r, S::Delete);
    assert_eq!(keys_shown(&r, "Undo"), "");
    assert!(r.find(Hit::Act(Action::Shortcuts(S::Delete))).is_none());
    choose(&mut r, "Redo");
    click(&mut r, S::Edit);
    press(&mut r, "F6");
    // (OK takes the key pressed too)
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.dialog.is_none());
    let c = r.ui.canvas_rect();
    r.drag((c.x + 100.0, c.y + 100.0), (c.x + 300.0, c.y + 200.0));
    assert!(r.e.can_undo());
    assert!(!press(&mut r, "Ctrl+Z") && r.e.can_undo());
    // redo greyed: its key is taken and nothing happens; undone, it does it again
    assert!(press(&mut r, "F6") && r.e.can_undo());
    assert!(r.e.undo() && !r.e.can_undo());
    assert!(press(&mut r, "F6") && r.e.can_undo());
}

#[test]
fn tools_groups_and_sub_tools_take_keys_and_share_them() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let name = |r: &Rig| r.e.tools().sub_tool().name.clone();
    // as the app comes: P goes from the pencil's tool round to the pen
    assert_eq!(slot(&r), "Sketch");
    assert!(press(&mut r, "P") && slot(&r) == "Pen");
    let own = name(&r);
    assert!(!let_go(&mut r, "P", 0.1));
    assert!(press(&mut r, "P") && slot(&r) == "Sketch");
    assert!(!let_go(&mut r, "P", 0.1));
    // another sub tool of the pen's than the one it has in hand, whatever it is called
    let there = keys::tree(&r.ui, &r.e, bar_settings::TOOLS);
    let pen = there.iter().find(|t| t.label == "Pen").expect("the pen");
    let group = pen.sub.first().expect("its group");
    let other = group.sub.iter().find(|s| s.label != own).expect("another sub tool").clone();
    let id = other.action.and_then(keys::id_of).expect("its name");
    // that one gets Q in the dialog, and the pen X, which was the colours'
    open(&mut r, bar_settings::TOOLS);
    choose(&mut r, "Pen");
    assert_eq!(keys_shown(&r, "Pen"), "P");
    click(&mut r, S::Add);
    press(&mut r, "X");
    r.ui.key(&mut r.e, &mut r.t, "Enter", false, false, false);
    assert!(matches!(dialog(&r).ask, Some(Ask::Taken { .. })));
    r.click(Hit::Act(Action::DialogOk));
    // (the group may have its tool's name)
    let under = lines(&r.ui, &r.e, dialog(&r)).iter().position(|l| l.row.depth == 1).expect("the group's row");
    choose_row(&mut r, under);
    choose(&mut r, &other.label);
    click(&mut r, S::Edit);
    press(&mut r, "Q");
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().shortcuts.get(id), Some(&[k("Q")][..]));
    // held, it gives back the tool before and leaves the pen's own sub tool as it was
    assert!(press(&mut r, "Q"));
    assert_eq!((slot(&r), name(&r)), ("Pen", other.label.clone()));
    assert!(press(&mut r, "Q"), "its repeats are taken");
    assert!(let_go(&mut r, "Q", 1.0));
    assert_eq!(slot(&r), "Sketch");
    assert!(press(&mut r, "X") && slot(&r) == "Pen");
    assert_eq!(name(&r), own);
    assert!(!let_go(&mut r, "X", 0.1));
    // the colours' X is gone, their other key none
    assert_eq!(r.e.prefs().shortcuts.get("option:swapColours"), Some(&[][..]));
    // a renamed sub tool keeps its key
    assert!(press(&mut r, "Q"));
    assert!(!let_go(&mut r, "Q", 0.1));
    let before = bar_tools::names_in_hand(&r.e);
    r.e.tools_mut().set_properties("Renamed", None);
    bar_tools::follow_names(&mut r.e, &before);
    assert!(press(&mut r, "P"));
    assert!(!let_go(&mut r, "P", 0.1));
    assert!(press(&mut r, "Q") && name(&r) == "Renamed");
}

#[test]
fn a_tool_key_held_gives_back_what_was_in_hand_and_a_tap_doesnt() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Tool(13));
    r.click(Hit::SubTool(1));
    assert_eq!(r.t.mode, ToolMode::Operation(1));
    // held: the hand for the moment, then the operation tool's second sub tool again
    assert!(press(&mut r, "H") && r.t.mode == ToolMode::Hand);
    assert!(let_go(&mut r, "H", 0.8));
    assert_eq!((slot(&r), r.t.mode), ("Operation", ToolMode::Operation(1)));
    // a tap: the hand stays; R turns to its neighbour
    assert!(press(&mut r, "H") && !let_go(&mut r, "H", 0.2));
    assert_eq!((slot(&r), r.t.mode), ("Move", ToolMode::Hand));
    assert!(press(&mut r, "R") && r.t.mode == ToolMode::Rotate);
    assert!(!let_go(&mut r, "R", 0.2));
    // the tools sharing a letter one after the other, the drawing ones and the others alike
    assert!(press(&mut r, "J") && slot(&r) == "Blend");
    assert!(!let_go(&mut r, "J", 0.1));
    assert!(press(&mut r, "J") && slot(&r) == "Liquify" && r.t.mode == ToolMode::Liquify);
    assert!(!let_go(&mut r, "J", 0.1));
    assert!(press(&mut r, "J") && slot(&r) == "Blend" && r.t.mode == ToolMode::Draw);
    assert!(!let_go(&mut r, "J", 0.1));
    // the switch turned off, or a longer time asked: it stays
    r.e.set_prefs(Prefs { tool_hold: false, ..r.e.prefs().clone() });
    assert!(press(&mut r, "E") && !let_go(&mut r, "E", 5.0) && slot(&r) == "Eraser");
    r.e.set_prefs(Prefs { tool_hold: true, tool_hold_ms: 2000, ..r.e.prefs().clone() });
    assert!(press(&mut r, "J") && !let_go(&mut r, "J", 1.5) && slot(&r) == "Blend");
    // with Ctrl it isn't the tool's key, and another key let go isn't it either
    assert!(!press(&mut r, "Ctrl+J"));
    assert!(press(&mut r, "E") && !let_go(&mut r, "J", 5.0) && let_go(&mut r, "E", 0.0));
    assert_eq!(slot(&r), "Blend");
}

#[test]
fn a_pop_up_palette_opens_by_its_key_where_the_pointer_is() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let mut map = KeyMap::default();
    map.set("palette:Navigator", vec![k("F8")], &[]);
    map.set("option:brushSizeUp", vec![k("Up")], &[]);
    r.e.set_prefs(Prefs { shortcuts: map, ..r.e.prefs().clone() });
    r.ev(Phase::Move, 700.0, 300.0);
    r.ui.pointer_at = (700.0, 300.0);
    assert!(press(&mut r, "F8"));
    r.frame();
    assert_eq!(r.ui.work.pop, Some(Palette::Navigator));
    let at = r.ui.pop_at.expect("it shows");
    assert_eq!((at.x, at.y), (700.0, 300.0));
    // it stays there while the pointer goes; its key closes it
    r.ui.pointer_at = (900.0, 500.0);
    r.frame();
    assert_eq!(r.ui.pop_at.map(|q| (q.x, q.y)), Some((700.0, 300.0)));
    assert!(press(&mut r, "F8"));
    r.frame();
    assert_eq!(r.ui.work.pop, None);
}

#[test]
fn an_auto_action_plays_by_the_key_it_was_given_and_keeps_it_when_renamed() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let (id, name) = r.ui.auto.keys().into_iter().next().expect("an auto action");
    assert!(!press(&mut r, "F9"));
    open(&mut r, bar_lists::AUTO_ACTIONS);
    choose(&mut r, &name);
    click(&mut r, S::Edit);
    press(&mut r, "F9");
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().shortcuts.get(&id), Some(&[k("F9")][..]));
    assert!(press(&mut r, "F9"));
    r.ui.dialog = None;
    r.ui.auto.chosen = vec![Place::Action(0)];
    r.ui.act(&mut r.e, &mut r.t, Action::Auto(AutoDo::Rename));
    r.ui.set_field_text(&mut r.e, "Mine".into());
    r.ui.key(&mut r.e, &mut r.t, "Enter", false, false, false);
    let now = r.ui.auto.keys().swap_remove(0).0;
    assert!(now != id && now.ends_with("Mine"), "{now}");
    let kept = &r.e.prefs().shortcuts;
    assert_eq!((kept.get(&now), kept.get(&id)), (Some(&[k("F9")][..]), None));
    assert!(press(&mut r, "F9"));
}

#[test]
fn a_field_being_typed_in_keeps_its_letters() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let mut map = KeyMap::default();
    map.set("menu:New", vec![k("N"), k("F5")], &[]);
    r.e.set_prefs(Prefs { shortcuts: map, ..r.e.prefs().clone() });
    r.ui.field = Some((FieldId::QuickSearch, String::new()));
    // taken by the field: no command, no tool
    for key in ["N", "F5", "P", "H"] {
        assert!(r.ui.key(&mut r.e, &mut r.t, k(key).key(), false, false, false), "{key}");
        assert!(r.ui.dialog.is_none() && slot(&r) == "Sketch", "{key}");
    }
    r.ui.field = None;
    assert!(press(&mut r, "N") && r.ui.dialog.is_some());
}

/// Every name keys were ever kept by, a line each, in order.
const KEPT: &str = include_str!("kept_names.txt");

/// The names of the commands and tools that have a key or a line today, in the desktop's and the tablet's
/// menus and lists. (The sub tools' and groups' own names are the person's, but for those with a letter.)
fn names_today() -> std::collections::BTreeSet<&'static str> {
    fn walk(items: &[menus::Item], out: &mut std::collections::BTreeSet<&'static str>) {
        for it in items {
            out.extend(it.action.and_then(keys::id_of).filter(|id| !id.contains('\t')));
            walk(&it.sub, out);
        }
    }
    let mut all = std::collections::BTreeSet::new();
    for r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1280.0, 800.0)] {
        for source in 0..shortcut_settings::CATEGORIES {
            walk(&keys::tree(&r.ui, &r.e, source), &mut all);
        }
    }
    all.extend(keys::names_made());
    // lines that only show with something open
    use crate::ui::importing::ImportFrom;
    let hidden = [
        Action::OpenRecent(0),
        Action::Story(crate::ui::story::StoryAction::ExportWebtoon),
        Action::PaperColour,
        // (and those only on the iPad)
        Action::Import(ImportFrom::Photo),
        Action::Import(ImportFrom::NewFromPhoto),
    ];
    all.extend(hidden.into_iter().filter_map(keys::id_of));
    all
}

#[test]
fn a_name_keys_are_kept_by_never_goes_without_a_former_name() {
    let today = names_today();
    let kept: Vec<&str> = KEPT.lines().collect();
    let gone: Vec<&str> = kept
        .iter()
        .filter(|n| !today.contains(crate::shortcuts::called_now(n, crate::shortcuts::FORMER)))
        .copied()
        .collect();
    assert!(
        gone.is_empty(),
        "A kept name changed: people's own shortcuts are kept by it and would be lost. Add the old name and the \
         new one to shortcuts::FORMER, which the settings are read through, and leave the old line in \
         ui/tests/kept_names.txt. (Only a command taken out of the app altogether has its line taken out.)\n{}",
        gone.join("\n")
    );
    let new: Vec<String> = today.iter().filter(|n| !kept.contains(n)).map(|n| format!("new: {n}")).collect();
    assert!(
        new.is_empty(),
        "Commands with names not in ui/tests/kept_names.txt: add each on a line of its own, in order. (Is one of \
         them an older command renamed? Then its old name goes to shortcuts::FORMER too.)\n{}",
        new.join("\n")
    );
    assert!(kept.is_sorted(), "ui/tests/kept_names.txt is out of order");
}

/// A phone `w` x `h` dp with the dialog open.
fn on_phone(w: f32, h: f32) -> Rig {
    let mut r = Rig::tablet(w, h);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.ui.act(&mut r.e, &mut r.t, Action::Shortcuts(S::Open));
    r.frame();
    assert!(r.ui.on_phone() && r.ui.dialog.is_some());
    r
}

/// Where `hit` can be pressed, dp: none when it is covered or not there.
fn at(r: &mut Rig, hit: Hit) -> Option<R> {
    r.frame();
    r.ui.hit_pixels(hit).map(|[x, y, w, h]| R::new(x, y, w, h))
}

/// A finger's tap on `hit`.
fn tap(r: &mut Rig, hit: Hit) {
    let q = at(r, hit).unwrap_or_else(|| panic!("{hit:?} can't be pressed"));
    let (x, y) = (q.x + q.w / 2.0, q.y + q.h / 2.0);
    finger(r, &[(x, y), (x, y)]);
}

/// ... and on line `label`'s row.
fn tap_row(r: &mut Rig, label: &str) {
    let i = row(r, label);
    tap(r, Hit::BarRow(i as u16));
}

/// A finger put down, moved along `way` and lifted.
fn finger(r: &mut Rig, way: &[(f32, f32)]) {
    for (i, (x, y)) in way.iter().enumerate() {
        let phase = match i {
            0 => Phase::Down,
            i if i + 1 == way.len() => Phase::Up,
            _ => Phase::Move,
        };
        r.clock += 0.02;
        let ev = PointerEvent::new(1, phase, PointerKind::Touch, *x, *y, 1.0, 0.0, r.clock);
        let took = r.ui.pointer(&mut r.e, &mut r.t, &ev);
        assert!(took || phase != Phase::Down, "nothing at {x}, {y}");
        r.frame();
    }
}

const PHONES: [(f32, f32); 4] = [(412.0, 915.0), (360.0, 640.0), (915.0, 412.0), (640.0, 360.0)];

#[test]
fn a_phones_page_shows_all_of_it_at_a_fingers_size() {
    for (w, h) in PHONES {
        let mut r = on_phone(w, h);
        // a list line, then one of its commands: every button lives
        tap_row(&mut r, "File");
        tap_row(&mut r, "New");
        let new = Hit::BarRow(row(&r, "New") as u16);
        let acts = [S::Edit, S::Add, S::Delete, S::Reset].map(|a| Hit::Act(Action::Shortcuts(a)));
        let foot = [Action::DialogOk, Action::DialogCancel].map(Hit::Act);
        let category = Hit::Choice(ChoiceId::BarSource);
        let mut placed: Vec<R> = Vec::new();
        for hit in acts.into_iter().chain([foot[0], category, new]) {
            let q = at(&mut r, hit).unwrap_or_else(|| panic!("{w} x {h}: {hit:?} can't be pressed"));
            assert!(q.x >= 0.0 && q.y >= 0.0 && q.right() <= w && q.bottom() <= h, "{w} x {h}: {hit:?} {q:?}");
            // (as tall as the phone's other pages have them: 72 px of the measured, 64 a list's box)
            let least = if hit == category { 31.0 } else { 35.0 };
            assert!(q.h >= least && q.w >= 100.0, "{w} x {h}: {hit:?} only {q:?}");
            let apart =
                |o: &R| q.right() <= o.x || o.right() <= q.x || q.bottom() <= o.y + 0.01 || o.bottom() <= q.y + 0.01;
            assert!(placed.iter().all(apart), "{w} x {h}: {hit:?} at {q:?} lies over one of {placed:?}");
            placed.push(q);
        }
        assert!(at(&mut r, foot[1]).is_some(), "Cancel");
        // the list has room for some lines, and the words are the other pages' size
        let list = r.rect(Hit::Scroll(ScrollId::BarSettings));
        assert!(list.h >= 3.0 * mobile::menu::ROW, "{w} x {h}: {list:?}");
        let k = r.ui.density;
        let shapes = r.frame().shapes;
        let title = |s: &Shape| matches!(s, Shape::Text { text, .. } if text == "Shortcut Settings");
        let from = shapes.iter().position(title).expect("the page's title");
        for s in &shapes[from..] {
            if let Shape::Text { text, size, .. } = s {
                assert!(size * k > 10.0, "{w} x {h}: {text:?} is {} dp", size * k);
            }
        }
    }
}

#[test]
fn a_phones_page_sets_a_key_asks_and_keeps_it() {
    for (w, h) in PHONES {
        let mut r = on_phone(w, h);
        let said = |r: &mut Rig, words: &str| {
            let all: Vec<String> = r
                .frame()
                .shapes
                .iter()
                .filter_map(|s| if let Shape::Text { text, .. } = s { Some(text.clone()) } else { None })
                .collect();
            assert!(all.join(" ").contains(words), "{w} x {h}: {words:?} not in {all:?}");
        };
        // the category's list opens over the page
        tap(&mut r, Hit::Choice(ChoiceId::BarSource));
        tap(&mut r, Hit::PopupItem(3));
        assert_eq!(dialog(&r).source, 3);
        tap(&mut r, Hit::Choice(ChoiceId::BarSource));
        tap(&mut r, Hit::PopupItem(0));
        // File opened, its list scrolled by a finger
        tap_row(&mut r, "File");
        let file = dialog(&r).chosen.clone();
        assert!(file.is_some());
        let list = at(&mut r, Hit::BarRow(1)).expect("a row");
        let (x, y) = (list.x + 40.0, list.bottom() + 40.0);
        finger(&mut r, &[(x, y), (x, y - 20.0), (x, y - 60.0), (x, y - 60.0)]);
        assert!(r.ui.scroll.get(&ScrollId::BarSettings).is_some_and(|s| *s > 20.0), "{w} x {h}");
        // (a row is chosen by a tap, not by the scrolling)
        assert_eq!(dialog(&r).chosen, file);
        r.ui.scroll.insert(ScrollId::BarSettings, 0.0);
        // a key of its own, taken by a tap on the list
        tap_row(&mut r, "New");
        tap(&mut r, Hit::Act(Action::Shortcuts(S::Edit)));
        assert!(press(&mut r, "Ctrl+Alt+F9"));
        said(&mut r, "Ctrl+Alt+F9");
        assert_eq!(keys_shown(&r, "New"), "Ctrl+N", "not before it is taken");
        tap(&mut r, Hit::Act(Action::Shortcuts(S::Take)));
        assert_eq!(keys_shown(&r, "New"), "Ctrl+Alt+F9");
        // somebody's key: asked on a page of its own, whose buttons can be pressed
        tap(&mut r, Hit::Act(Action::Shortcuts(S::Add)));
        assert!(press(&mut r, "Ctrl+O"));
        tap(&mut r, Hit::Act(Action::Shortcuts(S::Take)));
        assert!(matches!(dialog(&r).ask, Some(Ask::Taken { .. })));
        said(&mut r, "Ctrl+O is already used by");
        for yes in [Action::DialogCancel, Action::DialogOk] {
            let q = at(&mut r, Hit::Act(yes)).expect("its button");
            assert!(q.h >= 35.0 && q.bottom() <= h, "{w} x {h}: {q:?}");
        }
        tap(&mut r, Hit::Act(Action::DialogOk));
        assert_eq!(keys_shown(&r, "Create new from device storage"), "");
        tap(&mut r, Hit::Act(Action::DialogOk));
        assert!(r.ui.dialog.is_none());
        assert_eq!(keys::keys_of(&r.e, &r.e.prefs().shortcuts, "menu:New").len(), 2, "{w} x {h}");
        // Reset asks the same way; No leaves the keys
        r.ui.act(&mut r.e, &mut r.t, Action::Shortcuts(S::Open));
        tap(&mut r, Hit::Act(Action::Shortcuts(S::Reset)));
        said(&mut r, "its first shortcuts again?");
        tap(&mut r, Hit::Act(Action::DialogCancel));
        assert!(r.ui.dialog.is_some() && dialog(&r).ask.is_none());
        tap_row(&mut r, "File");
        assert_eq!(keys_shown(&r, "New"), "Ctrl+Alt+F9");
    }
}
