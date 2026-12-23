//! Selection layers, the launcher's and the bars' leftovers, Blur border's dialog and the freeform
//! gradient's leftovers, driven as the apps drive them.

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
    build::launcher_groups(r.e.prefs().selection_launcher.as_deref(), false)
        .iter()
        .map(|g| g.iter().map(|b| b.key).collect())
        .collect()
}

/// The words drawn in the last frame.
fn texts(r: &mut Rig) -> Vec<String> {
    r.frame()
        .shapes
        .iter()
        .filter_map(|s| if let Shape::Text { text, .. } = s { Some(text.clone()) } else { None })
        .collect()
}

#[test]
fn the_launcher_as_made_holds_the_read_twelve_then_its_settings_button() {
    // read: the tablet layout's list, in order, the settings button alone in a second group
    let r = Rig::tablet(1024.0, 600.8);
    assert_eq!(
        launcher_keys(&r),
        [
            vec![
                "deselect",
                "crop",
                "invertSelection",
                "expandSelection",
                "shrinkSelection",
                "clear",
                "clearOutside",
                "cutPaste",
                "copyPaste",
                "scaleRotate",
                "fill",
                "toneFromSelection",
            ],
            vec!["launcherSettings"],
        ]
    );
}

#[test]
fn restore_default_layout_asks_first_and_only_yes_puts_the_bar_back() {
    // read: Restore default layout asks, naming the bar; only Yes puts it back as made
    for bar in [Bar::Launcher, Bar::Command] {
        let mut r = Rig::tablet(1024.0, 600.8);
        selected(&mut r);
        let open = if bar == Bar::Launcher { Action::LauncherSettings } else { Action::BarSettings };
        r.click(Hit::Act(open));
        let kept = |r: &Rig| bar.kept(r.e.prefs()).map(<[Vec<String>]>::to_vec);
        r.click(Hit::BarButton(0, 0));
        r.click(Hit::Act(Action::BarDelete));
        let changed = kept(&r).expect("kept");
        r.click(Hit::Act(Action::BarRestore));
        assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.restore_ask), "{bar:?}");
        let words = texts(&mut r);
        let [first, _] = bar_settings::restore_lines(bar);
        assert!(first.contains(bar.name()) && words.contains(&first), "{bar:?} {words:?}");
        assert!(words.iter().any(|t| t == "Yes") && words.iter().any(|t| t == "No"));
        assert_eq!(kept(&r), Some(changed.clone()), "nothing changes while it asks");
        // No: back to the dialog, the bar as it was
        r.click(Hit::Act(Action::DialogCancel));
        assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if !b.restore_ask && b.bar == bar));
        assert_eq!(kept(&r), Some(changed));
        // Yes: the bar as made, the dialog still open
        r.click(Hit::Act(Action::BarRestore));
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!(kept(&r), None, "{bar:?}");
        assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if !b.restore_ask));
    }
}

#[test]
fn a_selection_layer_shows_its_own_mark_in_the_layer_palette() {
    // ours (the reference's row not found): a selection layer's row marks it beside its thumbnail
    // instead of the layer colour's mark
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    let marks = |r: &mut Rig, icon: Icon| {
        r.frame().shapes.iter().filter(|s| matches!(s, Shape::Glyph { icon: i, .. } if *i == icon)).count()
    };
    let (before, colour) = (marks(&mut r, Icon::ToSelectionLayer), marks(&mut r, Icon::LayerColour));
    assert!(r.e.to_selection_layer());
    assert_eq!(marks(&mut r, Icon::ToSelectionLayer), before + 1);
    assert_eq!(marks(&mut r, Icon::LayerColour), colour);
    let rows = crate::layers::layer_panel(&r.e).rows;
    assert!(rows.iter().any(|w| w.flags == "selection"), "{:?}", rows.iter().map(|w| &w.flags).collect::<Vec<_>>());
}

#[test]
fn blur_borders_dialog_is_laid_out_as_read_and_takes_1_to_200_to_hundredths() {
    // read: a window 341 x 102, "Strength" with its box, the slider's button and "px", OK over
    // Cancel at the right; 1 to 200 px in hundredths, 1 at first
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    r.ui.act(&mut r.e, &mut r.t, Action::BlurBorder);
    assert_eq!(r.ui.dialog, Some(Dialog::BlurBorder(1.0, crate::prefs::LengthUnit::Px, None)));
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    assert_eq!((d.w, d.h), (341.0, 102.0));
    let near = |q: R, want: [f32; 4]| {
        let got = [q.x - d.x, q.y - d.y, q.w, q.h];
        assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-3), "{got:?} {want:?}");
    };
    near(r.rect(Hit::Act(Action::DialogOk)), [248.0, 34.0, 80.0, 25.0]);
    near(r.rect(Hit::Field(FieldId::DialogAmount)), [108.0, 34.0, 65.0, 25.0]);
    let words = texts(&mut r);
    assert!(words.iter().any(|t| t == "Strength") && words.iter().any(|t| t == "px"), "{words:?}");
    for (typed, kept) in [("0.2", 1.0), ("12.345", 12.35), ("250", 200.0), ("7.5", 7.5)] {
        r.click(Hit::Field(FieldId::DialogAmount));
        r.ui.set_field_text(&mut r.e, typed.into());
        r.ui.field_done(&mut r.e, true);
        assert_eq!(r.ui.dialog, Some(Dialog::BlurBorder(kept, crate::prefs::LengthUnit::Px, None)), "{typed}");
    }
    // measured: two decimals to the end ("1.00" first); Expand's and Shrink's pixels whole
    let px = crate::prefs::LengthUnit::Px;
    assert_eq!(dialog::width_text(12.35, true, px), "12.35");
    assert_eq!(dialog::width_text(7.5, true, px), "7.50");
    assert_eq!(dialog::width_text(1.0, true, px), "1.00");
    assert_eq!(dialog::width_text(3.0, false, px), "3");
    assert_eq!(dialog::width_text(0.5, false, crate::prefs::LengthUnit::Mm), "0.50");
    let words = texts(&mut r);
    assert!(words.iter().any(|t| t == "7.50"), "{words:?}");
}

#[test]
fn expand_and_shrink_take_whole_pixels_from_1_to_500() {
    // read: the typed width rounded half away to whole pixels and kept within 1 to 500
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    r.ui.act(&mut r.e, &mut r.t, Action::ExpandSelection);
    for (typed, kept) in [("2.5", 3.0), ("0.2", 1.0), ("900", 500.0), ("12.4", 12.0)] {
        r.click(Hit::Field(FieldId::DialogAmount));
        r.ui.set_field_text(&mut r.e, typed.into());
        r.ui.field_done(&mut r.e, true);
        assert!(matches!(&r.ui.dialog, Some(Dialog::Selection(c)) if c.width == kept), "{typed}: {:?}", r.ui.dialog);
    }
}

#[test]
fn output_settings_is_a_popup_of_the_read_size_with_no_buttons() {
    // read: 200 x 180, no OK, Cancel or Reset; the axis names; the curve taken as it changes
    use craftstudiopaint_engine::optools::OpSettings;
    let mut r = Rig::new(LayoutKind::Desktop);
    assert!(r.e.select_tool_named("Gradient"));
    let group = r.e.tools().tool().and_then(|t| t.groups.iter().position(|g| g.name == "Freeform gradient"));
    r.e.tools_mut().select_group(group.expect("the freeform group"));
    r.ui.act(&mut r.e, &mut r.t, Action::OutputCurve);
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    assert_eq!((d.w, d.h), (200.0, 180.0));
    r.frame();
    assert!(r.ui.hits.iter().all(|(_, h)| *h != Hit::Act(Action::DialogOk)), "no OK");
    let words = texts(&mut r);
    assert!(["Output Settings", "Darker line", "Lighter line"].iter().all(|w| words.iter().any(|t| t == w)));
    assert!(!words.iter().any(|t| t == "OK" || t == "Cancel"), "{words:?}");
    let g = r.rect(Hit::Slider(SliderId::OutputCurve));
    assert_eq!((g.w, g.h), (output_curve::GRAPH, output_curve::GRAPH));
    assert!(g.x >= d.x && g.right() <= d.right() && g.bottom() <= d.bottom());
    r.drag((g.x + g.w * 0.25, g.y + g.h * 0.5), (g.x + g.w * 0.25, g.y + g.h * 0.2));
    let Some(OpSettings::Fill(f)) = r.e.tools().op() else { panic!("the freeform gradient") };
    assert!(f.graph.eval(0.25) > 0.4, "{}", f.graph.eval(0.25));
}

#[test]
fn the_layer_palettes_thumbnail_display_settings_hold_their_read_lines() {
    // read: Show whole canvas, Show only layer area, a line, Display transparent area (on at first;
    // the whole canvas shown at first, as the reset and the stock workspaces have it)
    let r = Rig::new(LayoutKind::Desktop);
    let menu = build::menu_items(&r.ui, &r.e, crate::ui::LAYER_MENU);
    let display = menu.iter().find(|i| i.label == "Thumbnail display settings").expect("its line");
    let lines: Vec<(&str, bool)> =
        display.sub.iter().map(|i| (if i.separator { "-" } else { i.label.as_str() }, i.checked)).collect();
    assert_eq!(
        lines,
        [
            ("Show whole canvas", true),
            ("Show only layer area", false),
            ("-", false),
            ("Display transparent area", true)
        ]
    );
    let after: Vec<&str> = menu
        .iter()
        .skip_while(|i| i.label != "Thumbnail display settings")
        .skip(1)
        .take(3)
        .map(|i| i.label.as_str())
        .collect();
    assert_eq!(after, ["Show properties bar(K)", "Show command bar", "Set command bar below list(Q)"]);
}

#[test]
fn preferences_set_a_selection_layers_opacity_and_the_clear_colour_as_white() {
    // read: Layer/Frame's "Selection layer opacity" 50 at first (1 to 100) and Tools' check for the
    // clear colour on locked layers (off as measured), both live and kept
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(dialog::LAYER_PAGE)));
    let opacity = FieldId::Pref(dialog::PREF_SELECTION_OPACITY);
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.field(opacity)).as_deref(), Some("50"));
    r.click(Hit::Field(opacity));
    r.ui.set_field_text(&mut r.e, "35".into());
    r.ui.field_done(&mut r.e, true);
    r.click(Hit::Act(Action::PreferencesPage(dialog::TOOLS_PAGE)));
    // its Color group sits below the page's first view: scrolled to
    r.ui.scroll.insert(ScrollId::Preferences, 1000.0);
    r.click(Hit::Toggle(ToggleId::Pref(dialog::PREF_TRANSPARENT_WHITE)));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!((r.e.prefs().selection_opacity, r.e.prefs().transparent_white), (35, true));
    // a selection layer made now starts at 35 % (in 256ths: 89)
    selected(&mut r);
    assert!(r.e.to_selection_layer());
    let l = r.e.document().layer(r.e.layer()).expect("the layer");
    assert_eq!(l.opacity, 89.0 / 256.0);
}
