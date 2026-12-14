//! The selection launcher's settings and the selection and gradient leftovers, driven as the apps
//! drive them.

use super::*;
use crate::ui::bar_settings::Bar;

/// A rectangle selected in the canvas's middle.
fn selected(r: &mut Rig) {
    r.e.select_all();
    r.e.shrink_selection(400.0, false, true);
    assert!(r.e.selection().is_some());
}

/// The launcher's buttons by key, group by group, as shown.
fn launcher_keys(r: &Rig) -> Vec<Vec<&'static str>> {
    build::launcher_groups(r.e.prefs().selection_launcher.as_deref())
        .iter()
        .map(|g| g.iter().map(|b| b.key).collect())
        .collect()
}

#[test]
fn the_launcher_as_made_is_its_measured_thirteen_buttons_the_last_after_a_line() {
    let r = Rig::tablet(1024.0, 600.8);
    let keys = launcher_keys(&r);
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0].len(), 12);
    assert_eq!(keys[1], ["launcherSettings"]);
    // as made: the measured width; a button and a group more or less move it by their room
    assert!((build::launcher_width(13, 2) - build::LAUNCHER_W).abs() < 1e-3);
    assert!((build::launcher_width(12, 2) - (build::LAUNCHER_W - build::LAUNCHER_PITCH)).abs() < 1e-3);
    assert!(build::launcher_width(0, 0) > build::LAUNCHER_PITCH);
}

#[test]
fn selection_launcher_settings_change_the_launcher_as_command_bar_settings_change_the_bar() {
    // the launcher's last button opens the command bar's dialog titled Selection Launcher Settings;
    // while it shows a press on a launcher button chooses it (it doesn't run): Delete takes it off,
    // Add Separator splits its group after it, Add puts the chosen line's command after it, Restore
    // default layout puts the launcher back as made; kept in the preferences apart from the bar
    let mut r = Rig::tablet(1024.0, 600.8);
    selected(&mut r);
    r.click(Hit::Act(Action::LauncherSettings));
    assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.bar == Bar::Launcher), "{:?}", r.ui.dialog);
    assert_eq!(r.ui.dialog.as_ref().map(Dialog::title), Some("Selection Launcher Settings"));
    let texts: Vec<String> = r
        .frame()
        .shapes
        .iter()
        .filter_map(|s| if let Shape::Text { text, .. } = s { Some(text.clone()) } else { None })
        .collect();
    assert!(texts.iter().any(|t| t == "Selection Launcher Settings"), "the title");
    assert!(texts.iter().any(|t| t.contains("Selection Launcher")), "its note");
    // Deselect chosen, not run: the selection stays
    r.click(Hit::BarButton(0, 0));
    assert!(r.e.selection().is_some());
    assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.button == Some((0, 0))));
    r.click(Hit::Act(Action::BarDelete));
    let keys = launcher_keys(&r);
    assert_eq!(keys[0][..2], ["crop", "invertSelection"]);
    assert_eq!(keys[0].len(), 11);
    assert_eq!(r.e.prefs().command_bar, None, "the command bar as made");
    let kept = r.e.prefs().selection_launcher.clone().expect("kept");
    assert_eq!(crate::prefs::Prefs::from_json(&r.e.prefs().to_json()).selection_launcher, Some(kept));
    // a line after Crop
    r.click(Hit::BarButton(0, 0));
    r.click(Hit::Act(Action::BarSeparator));
    let keys = launcher_keys(&r);
    assert_eq!(keys.len(), 3);
    assert_eq!(keys[0], ["crop"]);
    // Edit › Cut added after Crop
    let rows = |r: &Rig| match r.ui.dialog.as_ref() {
        Some(Dialog::BarSettings(b)) => bar_settings::shown(&r.ui, &r.e, b),
        d => panic!("{d:?}"),
    };
    let at = |r: &Rig, label: &str| {
        let i = rows(r).iter().position(|w| w.label == label).unwrap_or_else(|| panic!("{label}"));
        u16::try_from(i).unwrap_or_default()
    };
    let edit = at(&r, "Edit");
    r.click(Hit::BarRow(edit));
    let cut = at(&r, "Cut");
    r.click(Hit::BarRow(cut));
    r.click(Hit::BarButton(0, 0));
    r.click(Hit::Act(Action::BarAdd));
    assert_eq!(launcher_keys(&r)[0], ["crop", "cut"]);
    // a command the launcher holds now: Add greyed for it
    assert!(r.find(Hit::Act(Action::BarAdd)).is_none(), "Cut is on the launcher already");
    // the command bar's dialog leaves the launcher alone and the other way round
    assert_eq!(r.e.prefs().command_bar, None);
    // Restore default layout: the launcher as made
    r.click(Hit::Act(Action::BarRestore));
    assert_eq!(r.e.prefs().selection_launcher, None);
    assert_eq!(launcher_keys(&r)[0].len(), 12);
    // closed: the launcher's buttons run again
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.find(Hit::BarButton(0, 0)).is_none() && r.find(Hit::Act(Action::Deselect)).is_some());
}

#[test]
fn the_launcher_shows_its_kept_buttons_and_is_as_wide_as_they_need() {
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    let size = |r: &mut Rig, w: f32| {
        r.frame();
        r.ui.hits
            .iter()
            .any(|(q, h)| *h == Hit::Block && (q.w - w).abs() < 1e-3 && (q.h - build::LAUNCHER_H).abs() < 1e-3)
    };
    assert!(size(&mut r, build::LAUNCHER_W), "as made");
    let p = crate::prefs::Prefs {
        selection_launcher: Some(vec![vec!["deselect".into(), "nonsense".into()], vec!["undo".into(), "cut".into()]]),
        ..r.e.prefs().clone()
    };
    r.e.set_prefs(p);
    // unknown keys left out: three buttons in two groups
    assert!(size(&mut r, build::launcher_width(3, 2)));
    assert!(r.find(Hit::Act(Action::Cut)).is_some(), "Cut on the launcher");
    assert!(r.find(Hit::Act(Action::CropToSelection)).is_none(), "Crop taken off");
    // its settings button gone, View's line still opens the dialog
    let files = super::build::file_info(&r.ui);
    let view = super::menus::items(6, &r.e, LayoutKind::Desktop, true, &files);
    let line = view.iter().find(|i| i.label == "Selection Launcher Settings...").map(|i| (i.action, i.enabled));
    assert_eq!(line, Some((Some(Action::LauncherSettings), true)), "View's line lit");
    r.ui.act(&mut r.e, &mut r.t, Action::LauncherSettings);
    assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.bar == Bar::Launcher));
}

#[test]
fn a_command_dragged_from_the_tree_lands_on_the_launcher() {
    let mut r = Rig::tablet(1024.0, 600.8);
    selected(&mut r);
    r.click(Hit::Act(Action::LauncherSettings));
    let rows = |r: &Rig| match r.ui.dialog.as_ref() {
        Some(Dialog::BarSettings(b)) => bar_settings::shown(&r.ui, &r.e, b),
        d => panic!("{d:?}"),
    };
    let at = |r: &Rig, label: &str| {
        let i = rows(r).iter().position(|w| w.label == label).unwrap_or_else(|| panic!("{label}"));
        u16::try_from(i).unwrap_or_default()
    };
    let edit = at(&r, "Edit");
    r.click(Hit::BarRow(edit));
    let from = r.find(Hit::BarRow(at(&r, "Copy"))).expect("the Copy line");
    // dropped on the launcher's first button, a quarter of the way in: before it
    let first = r.rect(Hit::BarButton(0, 0));
    r.drag(from, (first.x + first.w / 4.0, first.y + first.h / 2.0));
    assert_eq!(launcher_keys(&r)[0][..2], ["copy", "deselect"]);
    assert_eq!(r.e.prefs().command_bar, None);
}

/// The gradient tool's Freeform gradient group, sub tool `name` in hand.
fn freeform(r: &mut Rig, name: &str) {
    r.e.select_tool_named("Gradient");
    assert_eq!(r.e.tools().tool().map(|t| t.name.as_str()), Some("Gradient"));
    let g = r.e.tools().tool().and_then(|t| t.groups.iter().position(|g| g.name == "Freeform gradient"));
    assert_eq!(g, Some(1), "the gradient tool's second group");
    r.e.tools_mut().select_group(1);
    assert_eq!(r.e.tools().group().map(|g| g.name.as_str()), Some("Freeform gradient"));
    let i = r.e.tools().group().and_then(|g| g.sub_tools.iter().position(|s| s.name == name)).expect("the sub tool");
    r.e.tools_mut().select_sub_tool(i);
}

#[test]
fn the_freeform_gradient_has_its_three_stored_sub_tools_and_rows() {
    let mut r = Rig::new(LayoutKind::Desktop);
    freeform(&mut r, "Normal paint");
    let names: Vec<String> =
        r.e.tools().group().map(|g| g.sub_tools.iter().map(|s| s.name.clone()).collect()).unwrap_or_default();
    assert_eq!(names, ["Normal paint", "The lightest shadow", "The deepest shadow"]);
    let rows: Vec<String> = crate::panels::property_rows(&r.e).into_iter().map(|row| row.label).collect();
    assert_eq!(rows, ["Black", "Transparent color", "Output Settings", "Close gap", "Tolerance", "Refer multiple"]);
    let choice = |r: &Rig, label: &str| {
        crate::panels::property_rows(&r.e).into_iter().find(|row| row.label == label).map(|row| row.control)
    };
    let picked = |c: Option<crate::panels::Control>| match c {
        Some(crate::panels::Control::Choice { selected, options }) => (selected, options.len()),
        c => panic!("{c:?}"),
    };
    assert_eq!(picked(choice(&r, "Black")), (0, 3));
    freeform(&mut r, "The deepest shadow");
    assert_eq!(picked(choice(&r, "Black")), (2, 3));
    assert_eq!(picked(choice(&r, "Transparent color")), (2, 3));
}

#[test]
fn a_press_with_the_freeform_gradient_fills_the_area_from_its_edge_colours() {
    // a white box ringed red on its left half and blue on its right, on the chosen layer: a press
    // inside fills the box from red at the left to blue at the right, one undo step
    let mut r = Rig::new(LayoutKind::Desktop);
    let mut d = Document::new(400, 300, 72);
    let id = d.add_layer();
    let (x0, y0, x1, y1) = (100u32, 100u32, 300u32, 200u32);
    if let Some(l) = d.layer_mut(id) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                let rim = x == x0 || x == x1 || y == y0 || y == y1;
                let px = match (rim, x < (x0 + x1) / 2) {
                    (true, true) => [255, 0, 0, 255],
                    (true, false) => [0, 0, 255, 255],
                    _ => [255, 255, 255, 255],
                };
                l.pixels.set_pixel(x, y, px);
            }
        }
    }
    r.e.replace_document(d);
    crate::layers::select(&mut r.e, id);
    freeform(&mut r, "Normal paint");
    // the box alone: the chosen layer referred to
    if let Some(craftstudiopaint_engine::optools::OpSettings::Fill(f)) = r.e.tools_mut().op_mut() {
        f.refer_multiple = false;
    }
    let undo = r.e.history_names().0.len();
    let m = r.e.to_screen();
    let at = m.apply(Vec2::new(200.5, 150.5));
    r.click_at(at.x, at.y);
    let px = |r: &Rig, x: u32, y: u32| r.e.document().layer(id).map_or([0; 4], |l| l.pixels.pixel(x, y));
    let left = px(&r, x0 + 2, 150);
    let right = px(&r, x1 - 2, 150);
    assert!(left[0] > 200 && left[2] < 60, "{left:?}");
    assert!(right[2] > 200 && right[0] < 60, "{right:?}");
    assert_eq!(px(&r, x0, 150), [255, 0, 0, 255], "the edge stays");
    assert_eq!(px(&r, 50, 50)[3], 0, "outside the box nothing");
    assert_eq!(r.e.history_names().0.len(), undo + 1);
    assert!(r.e.undo());
    assert_eq!(px(&r, x0 + 2, 150), [255, 255, 255, 255]);
}

#[test]
fn select_overlapping_vectors_takes_the_object_tool_and_keeps_the_selection() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.add_vector_layer();
    r.e.select_tool_named("Pen");
    let at = |r: &Rig, x: f32, y: f32| r.e.to_screen().apply(Vec2::new(x, y));
    let (a, b) = (at(&r, 100.0, 100.0), at(&r, 300.0, 100.0));
    r.e.stroke_begin_as(a, crate::editor::PenState::new(1.0, 0.0), false);
    for k in 1..=20 {
        r.e.stroke_to(a.lerp(b, k as f32 / 20.0), crate::editor::PenState::new(1.0, f64::from(k) * 0.01));
    }
    r.e.stroke_end();
    r.e.select_all();
    assert_ne!(r.t.mode, crate::touch::ToolMode::Operation(0));
    r.ui.act(&mut r.e, &mut r.t, Action::SelectVectors(false));
    assert_eq!(r.t.mode, crate::touch::ToolMode::Operation(0), "the object tool in hand");
    assert_eq!(r.e.picked().map(|p| p.lines.clone()), Some(vec![0]));
    assert!(r.e.selection().is_some(), "the selection stays");
}

#[test]
fn blur_border_softens_the_selection_by_the_width_typed_and_keeps_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::BlurBorder);
    assert!(r.ui.dialog.is_none(), "nothing selected");
    selected(&mut r);
    let before = r.e.selection().map(|s| s.selection.cover().to_vec()).expect("selected");
    r.ui.act(&mut r.e, &mut r.t, Action::BlurBorder);
    assert_eq!(r.ui.dialog.as_ref().map(Dialog::title), Some("Blur border"));
    r.click(Hit::Field(FieldId::DialogAmount));
    r.ui.set_field_text(&mut r.e, "7.5".into());
    r.ui.field_done(&mut r.e, true);
    r.click(Hit::Act(Action::DialogOk));
    let after = r.e.selection().map(|s| s.selection.cover().to_vec()).expect("still selected");
    let soft = |c: &[u8]| c.iter().filter(|v| **v > 0 && **v < 255).count();
    assert_eq!(soft(&before), 0);
    assert!(soft(&after) > 0, "a soft edge");
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Blur border"));
    // opened again: the width kept
    r.ui.act(&mut r.e, &mut r.t, Action::BlurBorder);
    assert_eq!(r.ui.dialog, Some(Dialog::BlurBorder(7.5)));
}

#[test]
fn output_settings_edits_the_freeform_gradients_curve() {
    use craftstudiopaint_engine::optools::OpSettings;
    let mut r = Rig::new(LayoutKind::Desktop);
    freeform(&mut r, "Normal paint");
    r.ui.act(&mut r.e, &mut r.t, Action::OutputCurve);
    assert_eq!(r.ui.dialog.as_ref().map(Dialog::title), Some("Output Settings"));
    // a press in the graph's middle, pulled up: a third point
    let g = r.rect(Hit::Slider(SliderId::OutputCurve));
    r.drag((g.x + g.w / 2.0, g.y + g.h / 2.0), (g.x + g.w / 2.0, g.y + g.h * 0.1));
    r.click(Hit::Act(Action::DialogOk));
    let Some(OpSettings::Fill(f)) = r.e.tools().op() else { panic!("the freeform gradient") };
    assert_eq!(f.graph.points().len(), 3);
    assert!(f.graph.eval(0.5) > 0.65, "{}", f.graph.eval(0.5));
    // Cancel leaves it
    r.ui.act(&mut r.e, &mut r.t, Action::OutputCurve);
    let g = r.rect(Hit::Slider(SliderId::OutputCurve));
    r.drag((g.x + g.w * 0.8, g.y + g.h * 0.2), (g.x + g.w * 0.8, g.y + g.h * 0.9));
    r.click(Hit::Act(Action::DialogCancel));
    let Some(OpSettings::Fill(f)) = r.e.tools().op() else { panic!("the freeform gradient") };
    assert_eq!(f.graph.points().len(), 3);
}
