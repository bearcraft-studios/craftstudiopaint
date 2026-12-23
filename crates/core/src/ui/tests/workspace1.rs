//! Window › Workspace: registering, loading, managing, and workspaces in files.

use super::super::workspaces::{ImportChoice, STOCK, TICK_ASK, TICK_BAR, TICK_UNITS, Which, WorkspaceDialog};
use super::*;
use crate::prefs::{LengthUnit, Prefs, TextUnit};

fn lines(r: &Rig) -> Vec<menus::Item> {
    let items = menus::items(8, &r.e, r.ui.work.kind, r.ui.desktop, &build::file_info(&r.ui));
    items.into_iter().find(|i| i.label == "Workspace").expect("Workspace").sub
}

fn line(r: &Rig, label: &str) -> menus::Item {
    lines(r).into_iter().find(|i| i.label == label).unwrap_or_else(|| panic!("no {label}"))
}

fn act(r: &mut Rig, a: Action) {
    r.ui.act(&mut r.e, &mut r.t, a);
}

/// Registers the workspace as it stands under `name`.
fn register(r: &mut Rig, name: &str) {
    act(r, Action::WorkspaceRegister);
    let Some(Dialog::Workspace(d)) = r.ui.dialog.as_mut() else { panic!("no dialog") };
    d.set_field(name);
    r.ui.field = None;
    r.click(Hit::Act(Action::DialogOk));
}

/// Workspace `w` loaded, its import settings answered with OK.
fn load(r: &mut Rig, w: Which) {
    act(r, Action::WorkspaceLoad(w));
    if r.ui.dialog.is_some() {
        r.click(Hit::Act(Action::DialogOk));
    }
}

fn bar(r: &Rig) -> Option<Vec<Vec<String>>> {
    r.e.prefs().command_bar.clone()
}

fn my_bar() -> Option<Vec<Vec<String>>> {
    Some(vec![vec!["undo".to_owned(), "redo".to_owned()]])
}

/// A rig arranged by hand: History hidden, the Color Set floating far to the right, two buttons on the
/// bar, lengths in mm.
fn arranged() -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.hide_palette(&mut r.e, Palette::History);
    let mut v = crate::settings::workspace_json(&r.ui.work);
    for col in v["left"].as_array_mut().expect("columns") {
        for booth in col["booths"].as_array_mut().expect("booths") {
            for k in ["tabs", "all"] {
                booth[k].as_array_mut().expect("names").retain(|n| n != "Color Set");
            }
        }
    }
    v["floats"] = serde_json::json!([{ "tabs": ["Color Set"], "all": ["Color Set"], "front": 0, "height": null,
        "x": 5000.0, "y": 60.0, "w": 200.0, "h": 180.0, "folded": false }]);
    crate::settings::apply_workspace(&mut r.ui.work, &v);
    assert!(r.ui.work.floats.iter().any(|f| f.booth.tabs == [Palette::ColourSet]));
    r.e.set_prefs(Prefs { command_bar: my_bar(), length_unit: LengthUnit::Mm, ..r.e.prefs().clone() });
    r
}

#[test]
fn a_workspace_is_registered_loaded_and_reloaded_from_the_menu() {
    let mut r = arranged();
    assert!(!line(&r, "Reload workspace").enabled && !line(&r, "Manage Workspace...").enabled);
    register(&mut r, "Inking");
    assert!(r.ui.dialog.is_none());
    let mine = r.ui.work.clone();
    let own = line(&r, "Inking");
    assert!(own.checked && own.action == Some(Action::WorkspaceLoad(Which::Own(0))));
    // changed since: Reload asks what to bring, then puts it back
    act(&mut r, Action::ResetLayout);
    assert!(!line(&r, "Inking").checked);
    r.e.set_prefs(Prefs { command_bar: None, length_unit: LengthUnit::Px, ..r.e.prefs().clone() });
    assert_ne!(r.ui.work.find(Palette::History), mine.find(Palette::History));
    load(&mut r, Which::Own(0));
    assert_eq!(r.ui.work.left, mine.left);
    assert_eq!(r.ui.work.right, mine.right);
    assert_eq!((bar(&r), r.e.prefs().length_unit), (my_bar(), LengthUnit::Mm));
    // its floating window is brought back into this one
    let f = r.ui.work.floats.iter().find(|f| f.booth.tabs == [Palette::ColourSet]).expect("floating");
    assert!(f.x + f.w <= r.ui.area.w && f.x >= 0.0, "{} of {}", f.x + f.w, r.ui.area.w);
    r.ui.hide_palette(&mut r.e, Palette::Layer);
    assert!(line(&r, "Reload \"Inking\"").enabled);
    act(&mut r, Action::WorkspaceReload);
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.work.shows(Palette::Layer));
}

#[test]
fn the_import_settings_choose_what_a_load_brings_and_whether_it_asks() {
    let mut r = arranged();
    register(&mut r, "Inking");
    act(&mut r, Action::ResetLayout);
    r.e.set_prefs(Prefs { command_bar: None, length_unit: LengthUnit::Px, ..r.e.prefs().clone() });
    // cancelled: nothing changes
    let before = r.ui.work.clone();
    act(&mut r, Action::WorkspaceLoad(Which::Own(0)));
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!((&r.ui.work, r.ui.workspaces.current), (&before, None));
    // neither the bar nor the units, and not asked again
    act(&mut r, Action::WorkspaceLoad(Which::Own(0)));
    for k in [TICK_BAR, TICK_UNITS, TICK_ASK] {
        r.click(Hit::Toggle(ToggleId::Workspace(k)));
    }
    r.click(Hit::Act(Action::DialogOk));
    assert!(!r.ui.work.shows(Palette::History));
    assert_eq!((bar(&r), r.e.prefs().length_unit), (None, LengthUnit::Px));
    act(&mut r, Action::ResetLayout);
    act(&mut r, Action::WorkspaceLoad(Which::Own(0)));
    assert!(r.ui.dialog.is_none() && !r.ui.work.shows(Palette::History));
    // the menu's own line changes them without loading
    act(&mut r, Action::WorkspaceImportSettings);
    r.click(Hit::Toggle(ToggleId::Workspace(TICK_UNITS)));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.workspaces.import, ImportChoice { bar: false, units: true, ask: false });
    assert_eq!(r.e.prefs().length_unit, LengthUnit::Px);
}

#[test]
fn workspaces_are_renamed_and_deleted_in_manage_and_a_taken_name_is_asked_about() {
    let mut r = Rig::new(LayoutKind::Desktop);
    for n in ["One", "Two", "Three"] {
        register(&mut r, n);
    }
    // a name taken: OK twice registers over it
    register(&mut r, "Two");
    assert!(matches!(&r.ui.dialog, Some(Dialog::Workspace(WorkspaceDialog::Register { asked: true, .. }))));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.workspaces.names().own, ["One", "Two", "Three"]);
    assert_eq!(r.ui.workspaces.current, Some(Which::Own(1)));
    act(&mut r, Action::WorkspaceManage);
    r.click(Hit::WorkspaceRow(0));
    r.click(Hit::Act(Action::WorkspaceDelete));
    r.click(Hit::WorkspaceRow(1));
    r.click(Hit::Act(Action::WorkspaceRename));
    assert!(matches!(&r.ui.field, Some((FieldId::DialogName, n)) if n == "Three"));
    r.ui.field = None;
    let Some(Dialog::Workspace(d)) = r.ui.dialog.as_mut() else { panic!("closed") };
    d.set_field("Two");
    assert_eq!(d.field(), "Three", "a name taken");
    d.set_field("Third");
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.workspaces.names().own, ["Two", "Third"]);
    // the one loaded last is still the ticked one, at its new place
    assert_eq!(r.ui.workspaces.current, Some(Which::Own(0)));
}

#[test]
fn a_workspace_file_opens_on_another_device_in_its_own_layout() {
    let teacher = arranged();
    let file = teacher.ui.workspace_file(&teacher.e, "Lesson 1.craftworkspace");
    // a student's tablet in the tablet layout, a smaller window
    let mut r = Rig::tablet(1100.0, 700.0);
    assert!(r.ui.import_workspace(&mut r.e, "Lesson 1 (2).craftworkspace", &file));
    assert_eq!(r.ui.workspaces.names().own, ["Lesson 1"]);
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.work.kind, LayoutKind::Desktop);
    assert_eq!((&r.ui.work.left, &r.ui.work.right), (&teacher.ui.work.left, &teacher.ui.work.right));
    assert_eq!((bar(&r), r.e.prefs().length_unit), (my_bar(), LengthUnit::Mm));
    assert!(r.ui.work.floats.iter().all(|f| f.x + f.w <= r.ui.area.w && f.y + f.h <= r.ui.area.h));
    // opened again it doesn't replace the first
    assert!(r.ui.import_workspace(&mut r.e, "Lesson 1.craftworkspace", &file));
    assert_eq!(r.ui.workspaces.names().own, ["Lesson 1", "Lesson 1 2"]);
}

#[test]
fn broken_workspace_files_are_refused_with_words_and_change_nothing() {
    let mut r = arranged();
    let whole = r.ui.workspace_file(&r.e, "W.craftworkspace");
    let before = r.ui.work.clone();
    let text = String::from_utf8(whole.clone()).expect("text");
    let many = format!("\"left\": [{}{{}}],", "{},".repeat(5000));
    let bad: [Vec<u8>; 8] = [
        Vec::new(),
        b"[1, 2]".to_vec(),
        whole[..whole.len() / 2].to_vec(),
        text.replace("\"craftWorkspace\": 1", "\"craftWorkspace\": 2").into_bytes(),
        text.replace("\"tree\": 2", "\"tree\": 99").into_bytes(),
        text.replace("\"layout\": \"desktop\"", "\"layout\": \"wall\"").into_bytes(),
        text.replace("\"left\":", &format!("{many} \"was\":")).into_bytes(),
        vec![b' '; super::super::workspaces::MAX_FILE + 1],
    ];
    for (i, b) in bad.iter().enumerate() {
        assert_ne!(*b, whole, "{i}");
        assert!(!r.ui.import_workspace(&mut r.e, "W.craftworkspace", b), "{i}");
        assert!(matches!(r.ui.dialog.take(), Some(Dialog::Message(m)) if m.starts_with("W.craftworkspace ")), "{i}");
        assert!(r.ui.workspaces.list.is_empty() && r.ui.work == before, "{i}");
    }
}

#[test]
fn the_shipped_workspaces_lay_every_palette_out_once_on_both_apps() {
    for desktop in [true, false] {
        for (i, name) in STOCK.iter().enumerate() {
            let mut r = if desktop { Rig::new(LayoutKind::Desktop) } else { Rig::tablet(1400.0, 900.0) };
            load(&mut r, Which::Stock(i as u8));
            assert!(line(&r, name).checked);
            for p in Palette::all() {
                let w = &r.ui.work;
                let booths = w.left.iter().chain(&w.right).flat_map(|c| &c.booths);
                let all = booths.chain(w.floats.iter().map(|f| &f.booth)).chain([&w.foot]);
                assert_eq!(all.filter(|b| b.all.contains(&p)).count(), 1, "{name} {desktop} {p:?}");
            }
            for p in [Palette::Tool, Palette::ToolGroup, Palette::Layer, Palette::Navigator, Palette::ToolSlider] {
                assert!(r.ui.work.shows(p), "{name} {desktop} {p:?}");
            }
            assert_eq!(r.ui.work.shows(Palette::ColourWheel), i == 0, "{name}");
            r.frame();
        }
    }
    // Comic's units
    let mut r = Rig::new(LayoutKind::Desktop);
    load(&mut r, Which::Stock(1));
    assert_eq!((r.e.prefs().length_unit, r.e.prefs().text_unit), (LengthUnit::Mm, TextUnit::Q));
}

#[test]
fn the_registered_workspaces_are_kept_between_launches() {
    let s = crate::Session::new();
    s.with_ui(|ui, e, t| {
        for n in ["Inking", "Colour"] {
            ui.act(e, t, Action::WorkspaceRegister);
            let Some(Dialog::Workspace(d)) = ui.dialog.as_mut() else { panic!("no dialog") };
            d.set_field(n);
            ui.field = None;
            ui.act(e, t, Action::DialogOk);
        }
        ui.workspaces.import.units = false;
    });
    let mut v = s.with(crate::settings::snapshot);
    let back = |v: &serde_json::Value| {
        let s = crate::Session::new();
        s.with(|st| crate::settings::apply_all_but_tools(st, v));
        s.with_ui(|ui, _, _| ui.workspaces.clone())
    };
    let mine = s.with_ui(|ui, _, _| ui.workspaces.clone());
    assert_eq!(back(&v), mine);
    // one that can't be read is left out, the ticked one still right
    v["workspaces"]["list"][0]["layout"] = serde_json::json!(5);
    let left = back(&v);
    assert_eq!((left.names().own, left.current), (vec!["Colour".to_owned()], Some(Which::Own(0))));
}

#[test]
fn a_spws_file_lays_its_palettes_out_and_leaves_the_command_bar_as_it_is() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.set_prefs(Prefs { command_bar: my_bar(), ..r.e.prefs().clone() });
    assert!(r.ui.import_workspace(&mut r.e, "office.spws", &super::super::spws::tests::file()));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.workspaces.names().own, ["Mein Büro"]);
    let w = &r.ui.work;
    assert_eq!((w.left.len(), w.right.len()), (1, 2));
    assert!(w.shows(Palette::Tool) && w.shows(Palette::Layer) && !w.shows(Palette::History));
    // the ones the file doesn't name are there, hidden
    assert!(w.floats.iter().any(|f| f.booth.tabs.is_empty() && f.booth.all.contains(&Palette::ToolGroup)));
    assert_eq!((bar(&r), r.e.prefs().length_unit, r.e.prefs().text_unit), (my_bar(), LengthUnit::Mm, TextUnit::Q));
}
