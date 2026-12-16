//! The layer palette's display options (its bars, its thumbnails, the list in two panes), driven as
//! the apps drive them.

use super::*;
use crate::layers::LayerAction;
use crate::ui::layout::LayerViewLine as L;

/// The layer palette menu's display lines: (label, lit, ticked, its action).
fn display_lines(r: &Rig) -> Vec<(String, bool, bool, Option<Action>)> {
    let menu = build::menu_items(&r.ui, &r.e, crate::ui::LAYER_MENU);
    let display = menu.iter().find(|i| i.label == "Thumbnail display settings").expect("its line");
    let bars = menu.iter().skip_while(|i| i.label != "Thumbnail display settings").skip(1).take(3);
    display
        .sub
        .iter()
        .filter(|i| !i.separator)
        .chain(bars)
        .map(|i| (i.label.clone(), i.enabled, i.checked, i.action))
        .collect()
}

#[test]
fn the_layer_palettes_menu_ends_the_layer_menus_lines_at_flatten_image_and_its_own_carry_their_letters() {
    // measured at 150 %: Flatten image, a line, then the palette's own (no Layer Order or Change
    // Selected Layer), the letters as read
    let r = Rig::new(LayoutKind::Desktop);
    let menu = build::menu_items(&r.ui, &r.e, crate::ui::LAYER_MENU);
    let tail: Vec<&str> = menu
        .iter()
        .skip_while(|i| i.label != "Merge visible to new layer(X)")
        .map(|i| if i.separator { "-" } else { i.label.as_str() })
        .collect();
    let want = [
        "Merge visible to new layer(X)",
        "Flatten image",
        "-",
        "Thumbnail size",
        "Thumbnail display settings",
        "Show properties bar(K)",
        "Show command bar",
        "Set command bar below list(Q)",
        "-",
        "Hide Layer palette",
        "Show Layer Properties palette",
        "Show History palette",
        "Show Search Layer palette(F)",
        "Show Animation cels palette",
        "Show Align/Distribute palette(1)",
        "Show Layer Comps palette(2)",
        "Show Auto Action palette",
    ];
    assert_eq!(tail, want);
    // the Layer menu itself keeps them
    let layer = build::menu_items(&r.ui, &r.e, 4);
    assert!(
        layer.iter().any(|i| i.label == "Layer Order") && layer.iter().any(|i| i.label == "Change Selected Layer(I)")
    );
}

#[test]
fn the_layer_palettes_display_lines_are_live_with_their_read_ticks() {
    // read: Show whole canvas / Show only layer area one choice, Display transparent area, Show
    // properties bar and Show command bar on, Set command bar below list off
    let mut r = Rig::new(LayoutKind::Desktop);
    let ticks = |r: &Rig| display_lines(r).iter().map(|l| l.2).collect::<Vec<_>>();
    let lines = display_lines(&r);
    let want = [
        ("Show whole canvas", L::WholeCanvas),
        ("Show only layer area", L::LayerArea),
        ("Display transparent area", L::Transparent),
        ("Show properties bar(K)", L::PropertyBar),
        ("Show command bar", L::CommandBar),
        ("Set command bar below list(Q)", L::CommandBelow),
    ];
    for ((label, lit, _, action), (name, line)) in lines.iter().zip(want) {
        assert_eq!((label.as_str(), *lit, *action), (name, true, Some(Action::LayerView(line))));
    }
    assert_eq!(ticks(&r), [true, false, true, true, true, false]);
    r.ui.act(&mut r.e, &mut r.t, Action::LayerView(L::LayerArea));
    assert_eq!(ticks(&r)[..2], [false, true], "one choice");
    r.ui.act(&mut r.e, &mut r.t, Action::LayerView(L::LayerArea));
    assert_eq!(ticks(&r)[..2], [false, true], "chosen again it stays");
    r.ui.act(&mut r.e, &mut r.t, Action::LayerView(L::WholeCanvas));
    for (k, l) in [L::Transparent, L::PropertyBar, L::CommandBar, L::CommandBelow].into_iter().enumerate() {
        r.ui.act(&mut r.e, &mut r.t, Action::LayerView(l));
        assert_ne!(ticks(&r)[2 + k], [true, true, true, false][k], "{l:?} turns");
    }
}

#[test]
fn hiding_the_bars_gives_their_rows_to_the_list_and_the_command_bar_goes_under_it() {
    // read: the properties bar (the mode and opacity, the flags) and the command bar (the actions)
    // shown or not, the command bar under the list when set so
    for tablet in [false, true] {
        let mut r = if tablet {
            let mut r = Rig::tablet(640.0, 984.8);
            r.ui.work.right[0].collapsed = false;
            r
        } else {
            Rig::new(LayoutKind::Desktop)
        };
        let id = r.e.layer();
        let (opacity, clip, new) = (
            Hit::Slider(SliderId::LayerOpacity),
            Hit::Act(Action::Layer(LayerAction::Clip)),
            Hit::Act(Action::Layer(LayerAction::NewLayer)),
        );
        let row = |r: &mut Rig| r.rect(Hit::LayerRow(id));
        let (row0, clip0, new0) = (row(&mut r), r.rect(clip), r.rect(new));
        let pitch = new0.y - clip0.y;
        assert!(pitch > 20.0 && row0.y > new0.bottom(), "{tablet} {pitch} {row0:?} {new0:?}");
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        // the properties bar hidden: its two rows go, the command bar and the list move up into them
        r.ui.act(&mut r.e, &mut r.t, Action::LayerView(L::PropertyBar));
        assert!(r.find(opacity).is_none() && r.find(clip).is_none(), "{tablet}");
        assert!(near(r.rect(new).y, new0.y - 2.0 * pitch), "{tablet}");
        assert!(near(row(&mut r).y, row0.y - 2.0 * pitch), "{tablet}");
        // the command bar below the list: the list from the palette's top, the bar under its rows
        r.ui.act(&mut r.e, &mut r.t, Action::LayerView(L::CommandBelow));
        let (top, under) = (row(&mut r), r.rect(new));
        let up = row0.y - top.y;
        assert!(up >= 3.0 * pitch - 1e-3 && up <= 3.0 * pitch + 2.0 + 1e-3, "{tablet} {up} {pitch}");
        assert!(under.y > top.bottom() + pitch, "{tablet} {under:?} {top:?}");
        // the command bar hidden as well: no actions, the list as it was
        r.ui.act(&mut r.e, &mut r.t, Action::LayerView(L::CommandBar));
        assert!(r.find(new).is_none() && near(row(&mut r).y, top.y), "{tablet}");
        // the properties bar back: the list under its two rows
        r.ui.act(&mut r.e, &mut r.t, Action::LayerView(L::PropertyBar));
        assert!(r.find(opacity).is_some() && near(r.rect(clip).y, clip0.y), "{tablet}");
        assert!(near(row(&mut r).y, row0.y - pitch), "{tablet}");
    }
}

#[test]
fn the_mouse_sizes_layer_list_button_shows_the_list_in_two_panes() {
    // read: the button at the actions' left is Show layer in 2 panes (kept, off at first); at the
    // mouse sizes as on the tablet: on, the list splits, the lower pane opened by dragging its bar
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_touch_screen(&mut r.e, false);
    assert!(r.ui.layer_split.is_none() && r.find(Hit::LayerSplitBar).is_none());
    r.click(Hit::Toggle(ToggleId::LayerSplit));
    assert!(r.ui.layer_split.is_some());
    let bar = r.rect(Hit::LayerSplitBar);
    let id = r.e.layer();
    let rows = |r: &mut Rig| {
        r.frame();
        r.ui.hits.iter().filter(|(_, h)| *h == Hit::LayerRow(id)).count()
    };
    assert_eq!(rows(&mut r), 1);
    let x = bar.x + bar.w / 3.0;
    r.drag((x, bar.y + bar.h / 2.0), (x, bar.y - 80.0));
    assert_eq!(rows(&mut r), 2, "the same layer in both panes");
    r.click(Hit::Toggle(ToggleId::LayerSplit));
    assert!(r.ui.layer_split.is_none() && rows(&mut r) == 1);
}

#[test]
fn the_layer_bars_stand_as_the_options_place_them() {
    // read: the properties bar's two rows over the command bar's one, the list under them; the
    // command bar under the list when set so
    use crate::ui::layout::LayerView;
    use crate::ui::palettes::layer_bars;
    let r = R::new(0.0, 100.0, 300.0, 500.0);
    let bars = |v: LayerView| {
        let b = layer_bars(v, r, 10.0);
        (b.props, b.command, b.list)
    };
    let on = LayerView::default();
    assert_eq!(bars(on), (Some(100.0), Some(120.0), (130.0, 600.0)));
    assert_eq!(bars(LayerView { command_below: true, ..on }), (Some(100.0), Some(590.0), (120.0, 590.0)));
    assert_eq!(bars(LayerView { property_bar: false, ..on }), (None, Some(100.0), (110.0, 600.0)));
    assert_eq!(bars(LayerView { property_bar: false, command_bar: false, ..on }), (None, None, (100.0, 600.0)));
    assert_eq!(bars(LayerView { command_bar: false, command_below: true, ..on }), (Some(100.0), None, (120.0, 600.0)));
}

#[test]
fn a_narrow_palette_leaves_out_the_two_pane_button_then_apply_mask_then_new_vector() {
    // read: with the tablet's scaled buttons, 8 whole buttons across or fewer leave out the two-pane
    // button, 7 Apply mask as well, 6 New vector as well; unscaled only the two-pane button goes,
    // when a ninth of the width is under a button; the rest close up against the right
    use crate::ui::palettes::{CommandFit, TABLET_LAYER_BUTTON, command_fit};
    let f = |w: f32| {
        let c = command_fit(w, 28.0, true);
        (c.two_panes, c.apply_mask, c.new_vector)
    };
    assert_eq!(f(9.0 * 28.0), (true, true, true));
    assert_eq!(f(9.0 * 28.0 - 1.0), (false, true, true));
    assert_eq!(f(8.0 * 28.0 - 1.0), (false, false, true));
    assert_eq!(f(7.0 * 28.0 - 1.0), (false, false, false));
    assert_eq!(command_fit(9.0 * 25.0, 25.0, false), CommandFit::ALL);
    assert_eq!(command_fit(9.0 * 25.0 - 1.0, 25.0, false), CommandFit { two_panes: false, ..CommandFit::ALL });
    // drawn on the tablet: a palette under 8 buttons wide keeps 6 actions, closed up at the right
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.right[0].collapsed = false;
    // a mask, so Apply mask takes presses
    assert!(r.e.add_mask());
    let act = |a: LayerAction| Hit::Act(Action::Layer(a));
    let (delete, toggle) = (r.rect(act(LayerAction::Delete)), r.rect(Hit::Toggle(ToggleId::LayerSplit)));
    assert!(r.find(act(LayerAction::ApplyMask)).is_some());
    // the palette from the two-pane button's left (a device pixel in) to Delete's right: narrowed to
    // seven and a half buttons
    let wide = delete.right() - toggle.x + crate::ui::layout::DEVICE_LINE;
    r.ui.work.right[0].width -= wide - 7.5 * TABLET_LAYER_BUTTON;
    let shown: Vec<bool> = [LayerAction::ApplyMask, LayerAction::NewVector, LayerAction::NewLayer]
        .into_iter()
        .map(|a| r.find(act(a)).is_some())
        .collect();
    assert_eq!(shown, [false, true, true], "palette {} wide", r.ui.work.right[0].width);
    assert!(r.find(Hit::Toggle(ToggleId::LayerSplit)).is_none());
    let (mask, last) = (r.rect(act(LayerAction::Mask)), r.rect(act(LayerAction::Delete)));
    assert!((last.x - mask.right()).abs() < 1e-3, "Delete closed up to Mask");
    assert!((last.w - delete.w).abs() < 1e-3);
}

/// A rectangle selected in the canvas's middle.
fn selected(r: &mut Rig) {
    r.e.select_all();
    r.e.shrink_selection(400.0, false, true);
    assert!(r.e.selection().is_some());
}

#[test]
fn selection_layers_merge_only_with_each_other_never_become_drafts_and_stay_out_of_merge_visible() {
    // read: Merge with layer below greyed when the two differ in being selection layers (or drafts);
    // a selection layer is never made a draft; Merge visible layers leaves drafts and selection
    // layers where they are, and is greyed on one
    use crate::editor::LayerFlag;
    let mut r = Rig::new(LayoutKind::Desktop);
    let first = r.e.layer();
    selected(&mut r);
    assert!(r.e.to_selection_layer());
    let low = r.e.layer();
    assert!(!r.e.can_merge_down() && !r.e.merge_down(), "a selection layer onto an ordinary one");
    assert!(!r.e.toggle_layer_flag(LayerFlag::Draft));
    assert!(!r.e.document().layer(low).expect("it").draft);
    // two selection layers: one, the lower, holding both areas
    r.e.select_all();
    assert!(r.e.to_selection_layer());
    let high = r.e.layer();
    assert!(r.e.can_merge_down() && r.e.merge_down());
    let l = r.e.document().layer(low).expect("the lower");
    assert!(r.e.document().layer(high).is_none() && r.e.layer() == low && l.selection);
    assert_eq!((l.pixels.pixel(0, 0)[3], l.pixels.pixel(800, 600)[3]), (255, 255));
    // a draft and an ordinary layer don't merge either
    r.e.select_layer(first);
    let draft = r.e.add_layer();
    assert!(r.e.toggle_layer_flag(LayerFlag::Draft));
    assert!(!r.e.can_merge_down());
    // merge visible: greyed on the selection layer or the draft; else both left where they are
    r.e.select_layer(low);
    assert!(!r.e.can_merge_visible() && !r.e.merge_visible());
    r.e.select_layer(first);
    assert!(r.e.can_merge_visible() && r.e.merge_visible());
    let d = r.e.document();
    assert!(d.layer(low).is_some_and(|l| l.selection) && d.layer(draft).is_some_and(|l| l.draft));
    assert_eq!(d.layers.len(), 3);
}

#[test]
fn a_new_selection_layer_goes_above_the_chosen_layer_or_into_a_chosen_open_folder() {
    // read: just above the chosen layer in its folder; a chosen open folder takes it inside, at
    // its top; never inside a frame border folder
    let mut r = Rig::new(LayoutKind::Desktop);
    selected(&mut r);
    let first = r.e.layer();
    let place = |r: &Rig, id: u64| r.e.document().place(id).map(|p| (p.parent, p.index)).expect("placed");
    assert!(r.e.to_selection_layer());
    assert_eq!(place(&r, r.e.layer()), (None, place(&r, first).1 + 1));
    let folder = r.e.add_folder();
    assert!(r.e.to_selection_layer());
    assert_eq!(place(&r, r.e.layer()), (Some(folder), 0), "inside the open folder, at its top");
    r.e.select_layer(folder);
    assert!(r.e.set_folder_open(folder, false));
    assert!(r.e.to_selection_layer());
    assert_eq!(place(&r, r.e.layer()), (None, place(&r, folder).1 + 1), "a closed folder: above it");
    let frame = r.e.new_frame_folder("Frame 1", true, 5.0);
    assert!(r.e.to_selection_layer());
    assert_eq!(place(&r, r.e.layer()), (None, place(&r, frame).1 + 1), "never inside a frame folder");
}

#[test]
fn restore_default_layouts_question_puts_yes_before_no() {
    // read: a Yes / No message box, Yes first
    let mut r = Rig::tablet(1024.0, 600.8);
    selected(&mut r);
    r.click(Hit::Act(Action::LauncherSettings));
    r.click(Hit::Act(Action::BarRestore));
    assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.restore_ask));
    let (yes, no) = (r.rect(Hit::Act(Action::DialogOk)), r.rect(Hit::Act(Action::DialogCancel)));
    assert!(yes.right() <= no.x && (yes.y - no.y).abs() < 1e-3, "{yes:?} {no:?}");
}
