//! The Auto Action palette: recording, playing, and the sets set in order.

use super::super::auto_action::{AutoAction, AutoDo, AutoSet, BLEND, CHOOSE, MOVE, OPACITY, Place, Step};
use super::super::hits::FieldId;
use super::super::layout::Palette as P;
use super::*;
use crate::layers::LayerAction;
use serde_json::{Value, json};

fn auto(r: &mut Rig, a: AutoDo) {
    r.ui.act(&mut r.e, &mut r.t, Action::Auto(a));
}

fn act(r: &mut Rig, a: Action) {
    r.ui.act(&mut r.e, &mut r.t, a);
}

/// A rig with the palette showing one set of `actions`, the first chosen.
fn rig(actions: &[(&str, Vec<Step>)]) -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    assert!(!r.ui.work.shows(P::AutoAction), "hidden as shipped");
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(P::AutoAction));
    assert!(r.ui.work.shows(P::AutoAction));
    let of = |(name, steps): &(&str, Vec<Step>)| AutoAction { name: (*name).into(), open: true, steps: steps.clone() };
    r.ui.auto.sets = vec![AutoSet { name: "Set".into(), actions: actions.iter().map(of).collect() }];
    r.ui.auto.chosen = vec![Place::Action(0)];
    r.frame();
    r
}

fn plain(key: &str) -> Step {
    Step::new(key, Value::Null)
}

fn keys(r: &Rig, a: usize) -> Vec<&str> {
    r.ui.auto.sets[r.ui.auto.current].actions[a].steps.iter().map(|s| s.key.as_str()).collect()
}

fn names(r: &Rig) -> Vec<&str> {
    r.ui.auto.sets[r.ui.auto.current].actions.iter().map(|a| a.name.as_str()).collect()
}

#[test]
fn what_is_done_while_recording_becomes_its_commands_and_plays_again() {
    let mut r = rig(&[("One", vec![])]);
    let first = r.e.layer();
    r.click(Hit::Act(Action::Auto(AutoDo::Record)));
    assert!(r.ui.auto.recording.is_some());
    act(&mut r, Action::Layer(LayerAction::NewLayer));
    // the opacity dragged: one command, as it was let go
    for o in [0.9, 0.7, 0.5] {
        r.e.set_layer_opacity(o);
        r.frame();
    }
    r.e.set_layer_blend(craftstudiopaint_engine::document::LayerBlend::from_code(2));
    act(&mut r, Action::Layer(LayerAction::Clip));
    r.e.rename_layer("Shade");
    r.frame();
    r.e.select_layer(first);
    act(&mut r, Action::SelectAll);
    // not recorded: undoing, the view
    act(&mut r, Action::Cmd(Command::ZoomIn));
    act(&mut r, Action::Cmd(Command::Undo));
    r.click(Hit::Act(Action::Auto(AutoDo::Record)));
    assert!(r.ui.auto.recording.is_none());
    act(&mut r, Action::Layer(LayerAction::NewFolder));
    let want = ["newRasterLayer", OPACITY, BLEND, "clipBelow", "layerName", CHOOSE, "selectAll"];
    assert_eq!(keys(&r, 0), want);
    let steps = r.ui.auto.sets[0].actions[0].steps.clone();
    assert_eq!(steps[1].with, json!({ "opacity": 50.0 }));
    assert_eq!(steps[3].with, json!({ "on": true }));
    assert_eq!(steps[4].with, json!({ "name": "Shade" }));

    // played on another picture: the same comes of it, in one step
    let mut r = rig(&[("One", steps)]);
    let (count, taken) = (r.e.document().all().len(), r.e.history_done());
    r.click(Hit::Act(Action::Auto(AutoDo::Play)));
    assert!(r.ui.dialog.is_none(), "{:?}", r.ui.dialog);
    let all = r.e.document().all();
    let made = all.iter().find(|l| l.name == "Shade").expect("made and named");
    assert_eq!((made.opacity, made.blend.code(), made.clip), (0.5, 2, true));
    assert!(r.e.selection().is_some());
    assert_eq!(r.e.document().layer(r.e.layer()).map(|l| l.name.as_str()), Some("Layer 1"));
    assert_eq!(r.e.history_done(), taken + 1);
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("One"));
    act(&mut r, Action::Cmd(Command::Undo));
    assert_eq!((r.e.document().all().len(), r.e.selection().is_some()), (count, false));
}

#[test]
fn a_settings_box_is_recorded_as_its_ok_leaves_it_and_shown_again_only_when_asked() {
    let mut r = rig(&[("Blur", vec![])]);
    r.e.fill_layer(Rgba::BLACK);
    auto(&mut r, AutoDo::Record);
    // called off: nothing
    act(&mut r, Action::Adjust(adjust::AdjustKind::HueSaturation));
    act(&mut r, Action::DialogCancel);
    act(&mut r, Action::Adjust(adjust::AdjustKind::HueSaturation));
    if let Some(Dialog::Adjust(a)) = r.ui.dialog.as_mut() {
        a.values = vec![0.0, 0.0, 100.0];
    }
    assert_eq!(keys(&r, 0), Vec::<&str>::new(), "not before its OK");
    act(&mut r, Action::DialogOk);
    assert_eq!(keys(&r, 0), Vec::<&str>::new(), "nor before it is worked out");
    r.worked();
    act(&mut r, Action::SelectAll);
    act(&mut r, Action::ShrinkSelection);
    if let Some(Dialog::Selection(c)) = r.ui.dialog.as_mut() {
        (c.width, c.at_edge) = (100.0, true);
    }
    act(&mut r, Action::DialogOk);
    auto(&mut r, AutoDo::Record);
    assert_eq!(keys(&r, 0), ["hueSaturation", "selectAll", "shrinkSelection"]);
    let steps = r.ui.auto.sets[0].actions[0].steps.clone();

    // its settings listed under it at its chevron
    r.click(Hit::AutoOpen(1));
    let lists = |r: &mut Rig, s: &str| {
        r.frame().shapes.iter().any(|x| matches!(x, Shape::Text { text, .. } if text.starts_with(s)))
    };
    assert!(lists(&mut r, "Luminosity : 100"));

    let start = |steps: &[Step]| {
        let mut r = rig(&[("Blur", steps.to_vec())]);
        r.e.fill_layer(Rgba::BLACK);
        r
    };
    let middle = |r: &Rig| r.e.document().layer(r.e.layer()).unwrap().pixels.pixel(800, 600);
    let mut r = start(&steps);
    auto(&mut r, AutoDo::Play);
    assert!(r.e.selection().is_none(), "the next command waits until it is worked out");
    r.worked();
    assert!(r.ui.dialog.is_none());
    assert_eq!(middle(&r), [255, 255, 255, 255], "at the settings recorded");
    let b = r.e.selection().expect("selected").bounds;
    assert_eq!((b.x0, b.y0, b.x1), (100, 100, 1500));

    // asked for: it opens as recorded, and the rest waits for its OK
    let mut r = start(&steps);
    r.click(Hit::AutoAsk(1));
    let taken = r.e.history_done();
    auto(&mut r, AutoDo::Play);
    match r.ui.dialog.as_mut() {
        Some(Dialog::Adjust(a)) => {
            assert_eq!(a.values, [0.0, 0.0, 100.0]);
            a.values[2] = 0.0;
        }
        d => panic!("{d:?}"),
    }
    assert!(r.e.selection().is_none(), "waits");
    act(&mut r, Action::DialogOk);
    r.worked();
    assert_eq!(middle(&r), [0, 0, 0, 255], "as set now");
    assert!(r.e.selection().is_some(), "went on");
    assert_eq!(r.e.history_done(), taken + 1, "one step still");

    // called off: it stops there
    let mut r = start(&steps);
    r.click(Hit::AutoAsk(1));
    auto(&mut r, AutoDo::Play);
    act(&mut r, Action::DialogCancel);
    assert!(r.e.selection().is_none() && r.ui.auto.playing.is_none() && r.ui.dialog.is_none());
}

#[test]
fn a_filter_with_no_box_is_recorded_once_it_is_worked_out_and_played() {
    let mut r = rig(&[("Turn", vec![])]);
    r.e.fill_layer(Rgba::BLACK);
    auto(&mut r, AutoDo::Record);
    act(&mut r, Action::Adjust(adjust::AdjustKind::Reverse));
    // called off while it is worked out: nothing recorded, nothing changed
    let middle = |r: &Rig| r.e.document().layer(r.e.layer()).unwrap().pixels.pixel(800, 600);
    act(&mut r, Action::DialogCancel);
    assert_eq!((middle(&r), keys(&r, 0).len()), ([0, 0, 0, 255], 0));
    act(&mut r, Action::Adjust(adjust::AdjustKind::Reverse));
    r.worked();
    act(&mut r, Action::SelectAll);
    auto(&mut r, AutoDo::Record);
    assert_eq!(keys(&r, 0).len(), 2);
    let steps = r.ui.auto.sets[0].actions[0].steps.clone();
    assert!(!steps[0].dialog);
    let mut r = rig(&[("Turn", steps)]);
    r.e.fill_layer(Rgba::BLACK);
    let taken = r.e.history_done();
    auto(&mut r, AutoDo::Play);
    r.worked();
    assert_eq!(middle(&r), [255, 255, 255, 255]);
    assert!(r.e.selection().is_some() && r.ui.auto.playing.is_none());
    assert_eq!(r.e.history_done(), taken + 1);
}

#[test]
fn a_command_that_cant_be_done_is_told_and_stops_it() {
    let steps = vec![plain("newRasterLayer"), plain("deselect"), plain("newLayerFolder")];
    let mut r = rig(&[("Stops", steps.clone())]);
    let count = r.e.document().all().len();
    let taken = r.e.history_done();
    auto(&mut r, AutoDo::Play);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m.contains("Deselect") && m.contains("Stops")));
    assert_eq!(r.e.document().all().len(), count + 1, "what came before stays, nothing after it is done");
    assert_eq!(r.e.history_done(), taken + 1);
    act(&mut r, Action::DialogOk);
    // left out by its tick, the rest runs
    let mut r = rig(&[("Stops", steps)]);
    r.click(Hit::AutoTick(2));
    auto(&mut r, AutoDo::Play);
    assert!(r.ui.dialog.is_none());
    assert_eq!(r.e.document().all().len(), count + 2);
    // a command from a newer app, a layer that isn't there, a tool that was deleted
    for s in [
        plain("neverHeardOf"),
        Step::new(CHOOSE, json!({ "name": "Nobody" })),
        plain("subTool:Pen\tNo group\tNo pen"),
        plain(""),
    ] {
        let mut r = rig(&[("Odd", vec![s.clone()])]);
        auto(&mut r, AutoDo::Play);
        assert!(matches!(r.ui.dialog, Some(Dialog::Message(_))), "{s:?}");
    }
    // settings that make no sense do no harm
    for with in [json!(3), json!({ "values": ["a", 1e99], "lists": [99], "centre": [1] }), json!({ "width": -5 })] {
        for key in ["hueSaturation", "gaussianBlur", "toneCurve", "canvasSize", "imageResolution", "layerName"] {
            let mut r = rig(&[("Odd", vec![Step::new(key, with.clone())])]);
            auto(&mut r, AutoDo::Play);
            r.worked();
            assert!(r.ui.auto.playing.is_none(), "{key}");
        }
    }
}

#[test]
fn a_layer_already_at_the_top_or_the_bottom_stops_nothing() {
    for (key, told) in [("layerTop", false), ("layerBottom", false), ("layerUp", true)] {
        let mut r = rig(&[("Ends", vec![plain(key), plain("selectAll")])]);
        assert_eq!(r.e.document().layers.len(), 1);
        auto(&mut r, AutoDo::Play);
        assert_eq!((r.ui.dialog.is_some(), r.e.selection().is_some()), (told, !told), "{key}");
    }
}

#[test]
fn the_list_fills_the_palette_between_its_two_bars() {
    for kind in [LayoutKind::Desktop, LayoutKind::Tablet] {
        let mut r = Rig::new(kind);
        act(&mut r, Action::TogglePalette(P::AutoAction));
        let set = r.rect(Hit::MenuTitle(super::super::AUTO_SET_MENU));
        let list = r.rect(Hit::Scroll(super::super::hits::ScrollId::AutoAction));
        let foot = r.rect(Hit::Act(Action::Auto(AutoDo::Add)));
        assert!(set.bottom() <= list.y && list.bottom() <= foot.y + 0.01, "{set:?} {list:?} {foot:?}");
        assert!(foot.h < 30.0 && list.h > 5.0 * foot.h, "{list:?} {foot:?}");
        assert!(r.find(Hit::AutoRow(4)).is_some(), "the shipped set's five rows");
    }
}

#[test]
fn every_command_recorded_has_its_button_and_a_name() {
    let r = rig(&[("x", vec![])]);
    for key in super::super::auto_action::recorded_keys() {
        assert!(super::super::auto_action::known(key), "{key} does nothing");
        assert_ne!(super::super::auto_action::title(&r.ui, &r.e, key), *key, "{key} has no name");
    }
}

#[test]
fn a_tool_a_moved_layer_and_a_delete_are_recorded_and_played() {
    let mut r = rig(&[("Tools", vec![])]);
    r.e.fill_layer(Rgba::BLACK);
    let eraser = super::super::palettes::SLOTS.iter().position(|s| s.name == "Eraser").unwrap() as u8;
    auto(&mut r, AutoDo::Record);
    r.click(Hit::Tool(eraser));
    r.click(Hit::SubTool(1));
    r.frame();
    let sub = r.e.tools().sub_tool().name.clone();
    assert_eq!(keys(&r, 0).len(), 1, "one tool after another with nothing between: the last");
    // the layer dragged with the object tool
    act(&mut r, Action::Cmd(Command::ActualSize));
    let at = |r: &Rig, x: f32| r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(x, 600.0));
    let (a, b) = (at(&r, 800.0), at(&r, 830.0));
    assert!(r.e.object_press(a));
    r.e.object_to(b);
    r.e.object_release();
    auto(&mut r, AutoDo::Record);
    assert_eq!(keys(&r, 0)[1..], [MOVE]);
    assert_eq!(r.ui.auto.sets[0].actions[0].steps[1].with, json!({ "x": 30, "y": 0, "unit": "px" }));

    let steps = r.ui.auto.sets[0].actions[0].steps.clone();
    let mut r = rig(&[("Tools", [steps, vec![plain("deleteLayer")]].concat())]);
    let (below, count) = (r.e.layer(), r.e.document().all().len());
    r.e.add_layer();
    r.e.fill_layer(Rgba::BLACK);
    r.ui.auto.sets[0].actions[0].steps[2].on = false;
    auto(&mut r, AutoDo::Play);
    assert_eq!((r.ui.slot, r.e.tools().sub_tool().name.as_str()), (eraser, sub.as_str()));
    assert_eq!(r.e.document().layer(r.e.layer()).unwrap().pixels.painted_bounds().x0, 30);
    // from a chosen command on
    r.ui.auto.sets[0].actions[0].steps[2].on = true;
    r.ui.auto.chosen = vec![Place::Step(0, 2)];
    auto(&mut r, AutoDo::Play);
    assert!(r.ui.dialog.is_none() && r.e.document().all().len() == count && r.e.layer() == below);
}

#[test]
fn rows_are_chosen_played_and_moved_by_the_pointer() {
    let three = || vec![plain("newRasterLayer"), plain("selectAll"), plain("deselect")];
    let mut r = rig(&[("A", three()), ("B", vec![plain("newLayerFolder")]), ("C", vec![])]);
    // rows: 0 A, 1..3 its commands, 4 B, 5 its command, 6 C
    r.click(Hit::AutoRow(1));
    r.clock += 5.0;
    r.t.keys.shift = true;
    r.click(Hit::AutoRow(3));
    r.t.keys.shift = false;
    let mut chosen = r.ui.auto.chosen.clone();
    chosen.sort_unstable();
    assert_eq!(chosen, [Place::Step(0, 0), Place::Step(0, 1), Place::Step(0, 2)]);
    r.t.keys.ctrl = true;
    r.click(Hit::AutoRow(2));
    // (commands of one auto action together, and never with an auto action)
    r.click(Hit::AutoRow(5));
    assert_eq!(r.ui.auto.chosen, [Place::Step(1, 0)]);
    r.click(Hit::AutoRow(1));
    r.clock += 5.0;
    r.click(Hit::AutoRow(3));
    r.t.keys.ctrl = false;
    assert_eq!(r.ui.auto.chosen, [Place::Step(0, 0), Place::Step(0, 2)]);
    // dragged onto the end of C: into it
    let row = |r: &mut Rig, i: u16| {
        let at = r.rect(Hit::AutoRow(i));
        (at.x + at.w - 20.0, at.y + at.h / 2.0)
    };
    let (from, to) = (row(&mut r, 3), row(&mut r, 6));
    r.drag(from, (to.0, to.1 + 9.0));
    assert_eq!((keys(&r, 0), keys(&r, 2)), (vec!["selectAll"], vec!["newRasterLayer", "deselect"]));
    assert_eq!(r.ui.auto.chosen, [Place::Step(2, 0), Place::Step(2, 1)]);
    // rows now: 0 A, 1, 2 B, 3, 4 C, 5, 6; C dragged to the top
    let (from, to) = (row(&mut r, 4), row(&mut r, 0));
    r.drag(from, (to.0, to.1 - 9.0));
    assert_eq!(names(&r), ["C", "A", "B"]);
    // B twice: played
    r.clock += 5.0;
    let folders = |r: &Rig| r.e.document().all().iter().filter(|l| l.is_folder()).count();
    let b = r.ui.auto.sets[0].actions.iter().take(2).map(|a| a.steps.len() as u16 + 1).sum::<u16>();
    r.click(Hit::AutoRow(b));
    assert_eq!(folders(&r), 0);
    r.click(Hit::AutoRow(b));
    assert_eq!(folders(&r), 1);
}

#[test]
fn auto_actions_are_added_named_copied_moved_and_deleted() {
    let mut r = rig(&[("A", vec![plain("selectAll")]), ("B", vec![])]);
    // a new one under the chosen one, its name typed on its row
    r.click(Hit::Act(Action::Auto(AutoDo::Add)));
    assert_eq!(names(&r), ["A", "Auto action 1", "B"]);
    assert!(matches!(&r.ui.field, Some((FieldId::AutoName, t)) if t == "Auto action 1"));
    assert!(r.find(Hit::Field(FieldId::AutoName)).is_some(), "on its row");
    r.ui.set_field_text(&mut r.e, "Mine".into());
    r.ui.key(&mut r.e, &mut r.t, "Enter", false, false, false);
    assert_eq!(names(&r), ["A", "Mine", "B"]);
    // an empty name, or Esc, leaves the one it had
    for (text, key) in [("  ", "Enter"), ("Other", "Escape")] {
        auto(&mut r, AutoDo::Rename);
        r.ui.set_field_text(&mut r.e, text.into());
        r.ui.key(&mut r.e, &mut r.t, key, false, false, false);
        assert_eq!(names(&r), ["A", "Mine", "B"]);
    }
    r.ui.auto.chosen = vec![Place::Action(0)];
    auto(&mut r, AutoDo::Duplicate);
    assert_eq!((names(&r), keys(&r, 1)), (vec!["A", "Copy of A", "Mine", "B"], vec!["selectAll"]));
    // a command's copy under it
    r.ui.auto.chosen = vec![Place::Step(1, 0)];
    auto(&mut r, AutoDo::Duplicate);
    assert_eq!((keys(&r, 1).len(), r.ui.auto.chosen.clone()), (2, vec![Place::Step(1, 1)]));
    // deleting asks first
    r.click(Hit::Act(Action::Auto(AutoDo::Delete)));
    assert!(matches!(r.ui.dialog, Some(Dialog::AutoDelete { set: false, .. })));
    act(&mut r, Action::DialogCancel);
    assert_eq!(keys(&r, 1).len(), 2);
    auto(&mut r, AutoDo::Delete);
    act(&mut r, Action::DialogOk);
    assert_eq!((keys(&r, 1).len(), r.ui.auto.chosen.clone()), (1, vec![Place::Step(1, 0)]));
    r.ui.auto.chosen = vec![Place::Action(1), Place::Action(3)];
    auto(&mut r, AutoDo::Delete);
    act(&mut r, Action::DialogOk);
    assert_eq!(names(&r), ["A", "Mine"]);

    // the sets: a new one has an auto action ready
    auto(&mut r, AutoDo::NewSet);
    assert!(matches!(&r.ui.dialog, Some(Dialog::AutoSet { new: true, name }) if name == "New auto action set 1"));
    act(&mut r, Action::DialogOk);
    assert_eq!((r.ui.auto.current, names(&r)), (1, vec!["Auto action 1"]));
    auto(&mut r, AutoDo::SetSettings);
    if let Some(Dialog::AutoSet { name, .. }) = r.ui.dialog.as_mut() {
        *name = "Second".into();
    }
    act(&mut r, Action::DialogOk);
    assert_eq!(r.ui.auto.sets[1].name, "Second");
    // from the list over the palette
    r.click(Hit::MenuTitle(super::super::AUTO_SET_MENU));
    r.click(Hit::MenuItem(0, None));
    assert_eq!(r.ui.auto.current, 0);
    r.ui.auto.chosen = vec![Place::Action(0)];
    auto(&mut r, AutoDo::CopyTo(1));
    auto(&mut r, AutoDo::MoveTo(1));
    assert_eq!(names(&r), ["Mine"]);
    auto(&mut r, AutoDo::Set(1));
    assert_eq!(names(&r), ["Auto action 1", "A", "A"]);
    auto(&mut r, AutoDo::DuplicateSet);
    assert_eq!((r.ui.auto.sets.len(), r.ui.auto.sets[2].name.as_str(), r.ui.auto.current), (3, "Copy of Second", 2));
    for left in [2, 1, 1] {
        auto(&mut r, AutoDo::DeleteSet);
        act(&mut r, Action::DialogOk);
        assert_eq!(r.ui.auto.sets.len(), left, "never the last one");
    }
}

#[test]
fn the_palettes_bars_and_button_mode_follow_its_menu() {
    let mut r = rig(&[("A", vec![plain("newRasterLayer")]), ("B", vec![])]);
    let items = |r: &Rig| build::menu_items(&r.ui, &r.e, super::super::AUTO_MENU);
    let live = |r: &Rig, label: &str| {
        items(r).iter().find(|i| i.label.starts_with(label)).unwrap_or_else(|| panic!("{label}")).enabled
    };
    assert!(live(&r, "Play") && live(&r, "Rename") && !live(&r, "Delete command") && !live(&r, "Delete set"));
    assert!(!live(&r, "Move auto action"), "no other set");
    assert!(!live(&r, "Loop") && !live(&r, "Register"), "not built");
    r.ui.auto.chosen = vec![Place::Step(0, 0)];
    assert!(live(&r, "Delete command") && !live(&r, "Delete auto action"));
    let field = Hit::MenuTitle(super::super::AUTO_SET_MENU);
    auto(&mut r, AutoDo::SettingBar);
    assert!(r.find(field).is_none());
    auto(&mut r, AutoDo::CommandBar);
    assert!(r.find(Hit::Act(Action::Auto(AutoDo::Play))).is_none());
    auto(&mut r, AutoDo::CommandBar);
    // a press plays, and nothing can be set
    auto(&mut r, AutoDo::Buttons);
    assert!(!live(&r, "Add") && !live(&r, "Start to record") && live(&r, "Button mode"));
    assert!(r.find(Hit::AutoTick(0)).is_none() && r.find(Hit::AutoRow(2)).is_none(), "the commands don't show");
    let count = r.e.document().all().len();
    r.click(Hit::AutoRow(0));
    assert_eq!(r.e.document().all().len(), count + 1);
    // the right button's menu on a row
    auto(&mut r, AutoDo::Buttons);
    r.t.buttons = crate::modkeys::RIGHT_CLICK;
    let (x, y) = r.find(Hit::AutoRow(2)).expect("B's row");
    r.ev(Phase::Down, x, y);
    r.t.buttons = 0;
    assert!(r.ui.menu.is_some_and(|m| m.menu == super::super::AUTO_MENU));
    assert_eq!(r.ui.auto.chosen, [Place::Action(1)]);
}

#[test]
fn a_recording_goes_after_the_chosen_command_and_nothing_else_changes_meanwhile() {
    let mut r = rig(&[("A", vec![plain("selectAll"), plain("deselect")])]);
    r.ui.auto.chosen = vec![Place::Step(0, 0)];
    auto(&mut r, AutoDo::Record);
    for a in [AutoDo::Add, AutoDo::Delete, AutoDo::Play, AutoDo::NewSet, AutoDo::DeleteSet] {
        auto(&mut r, a);
    }
    r.click(Hit::AutoTick(1));
    r.click(Hit::AutoRow(0));
    assert!(r.ui.dialog.is_none() && r.ui.auto.chosen == [Place::Step(0, 0)]);
    act(&mut r, Action::Fill);
    auto(&mut r, AutoDo::Record);
    assert_eq!(keys(&r, 0), ["selectAll", "fill", "deselect"]);
    assert!(r.ui.auto.sets[0].actions[0].steps[0].on);
}

#[test]
fn sets_are_kept_with_the_settings_and_brought_in_from_files() {
    let mut r = rig(&[("A", vec![plain("selectAll")])]);
    let mut m = serde_json::Map::new();
    super::super::auto_action::keep(&r.ui, &mut m);
    let mut other = Rig::new(LayoutKind::Desktop);
    super::super::auto_action::put_back(&mut other.ui, &Value::Object(m));
    assert_eq!(other.ui.auto.sets, r.ui.auto.sets);
    // as shipped: nothing kept
    let mut m = serde_json::Map::new();
    super::super::auto_action::keep(&Rig::new(LayoutKind::Desktop).ui, &mut m);
    assert!(m.is_empty());
    // out to a file and in again
    r.click(Hit::Act(Action::Auto(AutoDo::Import)));
    auto(&mut r, AutoDo::Export);
    let name = "Set.craftaction".to_owned();
    let asked = r.ui.take_requests();
    assert!(asked.contains(&UiRequest::ImportAutoActions) && asked.contains(&UiRequest::ExportAutoActions { name }));
    let file = r.ui.auto_action_file("Renamed.craftaction");
    assert!(r.ui.import_auto_actions(&mut r.e, "Renamed.craftaction", &file));
    assert_eq!((r.ui.auto.sets.len(), r.ui.auto.current, r.ui.auto.sets[1].name.as_str()), (2, 1, "Renamed"));
    assert_eq!(names(&r), ["A"]);
    assert!(!r.ui.import_auto_actions(&mut r.e, "Bad.laf", b"no"));
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m.contains("Bad.laf")));
    assert_eq!(r.ui.auto.sets.len(), 2);
}

#[test]
fn quick_access_and_the_command_bar_hold_auto_actions_and_follow_their_names() {
    let mut r = rig(&[("A", vec![plain("newRasterLayer")])]);
    let lines = super::super::quick_access::source_lines(&r.ui, &r.e, 4);
    assert_eq!(lines, [("autoAction:Set\tA".to_owned(), "Set: A".to_owned())]);
    let bar = super::super::bar_lists::lines(&r.ui, &r.e, 4);
    let a = bar[0].action.expect("it plays");
    assert_eq!(build::button_key(a), Some("autoAction:Set\tA"));
    assert!(build::command_enabled(&r.ui, &r.e, a));
    assert!(r.ui.quick.add(&lines[0].0));
    let count = r.e.document().all().len();
    act(&mut r, a);
    let n = r.ui.quick.sets[0].groups.iter().map(Vec::len).sum::<usize>() - 1;
    r.ui.quick_press(&mut r.e, &mut r.t, n as u16);
    assert_eq!(r.e.document().all().len(), count + 2);
    // renamed: its item still plays it
    auto(&mut r, AutoDo::Rename);
    r.ui.set_field_text(&mut r.e, "B".into());
    r.ui.key(&mut r.e, &mut r.t, "Enter", false, false, false);
    assert_eq!(r.ui.quick.sets[0].groups.iter().flatten().last().map(String::as_str), Some("autoAction:Set\tB"));
    r.ui.quick_press(&mut r.e, &mut r.t, n as u16);
    assert_eq!(r.e.document().all().len(), count + 3);
    assert!(!build::command_enabled(&r.ui, &r.e, a), "the old name's is greyed");
}

#[test]
fn the_shipped_auto_actions_all_play() {
    let r = Rig::new(LayoutKind::Desktop);
    let set = r.ui.auto.sets[0].clone();
    assert!(set.actions.len() >= 4);
    for a in set.actions {
        let mut r = rig(&[(a.name.as_str(), a.steps.clone())]);
        // a square on the only layer
        let v = craftstudiopaint_engine::geom::Vec2::new;
        let area =
            craftstudiopaint_engine::selection::Selection::rectangle(1600, 1200, v(9.0, 9.0), v(99.0, 99.0), false);
        r.e.set_selection_for_test(area);
        r.e.fill_layer(Rgba::BLACK);
        r.e.deselect();
        let (count, taken) = (r.e.document().all().len(), r.e.history_done());
        auto(&mut r, AutoDo::Play);
        // (its filters are worked out meanwhile)
        r.worked();
        assert!(r.ui.dialog.is_none(), "{}: {:?}", a.name, r.ui.dialog);
        assert_eq!(r.e.document().all().len(), count + 1, "{}", a.name);
        assert_eq!(r.e.history_done(), taken + 1, "{}", a.name);
        let l = r.e.document().layer(r.e.layer()).unwrap();
        assert!(a.name.contains("shadow") || !l.pixels.painted_bounds().is_empty(), "{}", a.name);
    }
}
