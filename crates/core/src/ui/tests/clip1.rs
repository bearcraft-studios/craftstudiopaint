//! Preferences › Performance in the tablet app: its own page as read from its library and
//! interface resource (5.2.1), with Clipboard's check (copied images on the system's clipboard
//! too, off at first); Copy and Cut then hand the copy's picture to the system's clipboard, and
//! Paste in the app still takes its own copy.

use super::super::dialog::{PERFORMANCE_PAGE, PREF_COPY_PICTURE, PREF_UNDO_LEVELS};
use super::super::icons::Icon;
use super::super::prefs::P;
use super::*;
use craftstudiopaint_engine::colour::Rgba;

const CLIPBOARD_CHECK: &str = "Also put copied images on the system clipboard";

/// Every word drawn.
fn words(r: &mut Rig) -> Vec<String> {
    r.frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

/// Whether a tick is drawn on the check box at the left of `b` (as tall as it is wide): its middle
/// inside the box.
fn ticked(r: &mut Rig, b: R) -> bool {
    r.frame().shapes.iter().any(|s| {
        matches!(s, Shape::Glyph { x, y, w, h, icon: Icon::Check, .. }
            if (x + w / 2.0 - b.x - b.h / 2.0).abs() < 1.0 && (y + h / 2.0 - b.y - b.h / 2.0).abs() < 1.0)
    })
}

#[test]
fn the_tablet_apps_performance_page_is_its_own_with_the_clipboard_check_off() {
    // read: the page's set-up stacks its blocks: Memory (only the memory warning: the virtual
    // memory, size and restart rows hidden), Undo with its note, On-screen rendering, Clipboard,
    // the AI engine; each group's rim (units) 120, 135, 96, 96, 105, its block 10 more. Mapped as
    // the desktop's measured page maps the same resource: 60 px + 1.5 a unit down, rims from 11 px
    // under their block's top
    let (items, height) = super::super::prefs::app_page(PERFORMANCE_PAGE).expect("the page");
    let groups: Vec<(f32, f32, &str)> = items
        .iter()
        .filter_map(|i| match *i {
            P::Group(_, y0, _, y1, name) => Some((y0, y1, name)),
            _ => None,
        })
        .collect();
    let names: Vec<&str> = groups.iter().map(|g| g.2).collect();
    assert_eq!(names, ["Memory", "Undo", "On-screen rendering", "Clipboard", "AI engine"]);
    let rims: Vec<f32> = groups.iter().map(|g| (g.1 - g.0 + 11.0) / 1.5).collect();
    assert_eq!(rims, [120.0, 135.0, 96.0, 96.0, 105.0]);
    assert_eq!(groups[0].0, 60.0 + 11.0);
    for pair in groups.windows(2) {
        assert_eq!(pair[1].0, pair[0].1 + 15.0 + 11.0, "{pair:?}");
    }
    assert_eq!(height, groups[4].1 + 13.0);
    for item in items {
        let (x0, y0, x1, y1) = super::super::prefs::extent(item);
        assert!(x0 >= 218.0 && x1 <= 958.0 && y0 >= 51.0 && y1 <= height, "{item:?} outside");
    }
    // the other pages are the desktop's
    assert_eq!(super::super::prefs::app_page(9).map(|p| p.1), super::super::prefs::page(9).map(|p| p.1));
    let px = |v: f32| v / 1.5;
    // upright (the narrow dialog) and in landscape
    for (w, h) in [(640.0, 984.8), (1024.0, 600.0)] {
        let mut r = Rig::tablet(w, h);
        r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
        r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(PERFORMANCE_PAGE));
        let shown = words(&mut r);
        for word in
            ["Memory", "Warn about memory use", "Undo levels:", "On-screen rendering", "Clipboard", CLIPBOARD_CHECK]
        {
            assert!(shown.iter().any(|s| s == word), "{w}: {word} missing");
        }
        for gone in ["Virtual memory folder:", "Free space:", "Memory for this app:", "Memory to use:"] {
            assert!(!shown.iter().any(|s| s == gone), "{w}: {gone} drawn");
        }
        // the check from 18 units in, its middle 26 units under its block's top (381 units down);
        // the undo levels' field 30 units under its block's (130)
        let view = r.rect(Hit::Scroll(ScrollId::Preferences));
        let check = r.rect(Hit::Toggle(ToggleId::Pref(PREF_COPY_PICTURE)));
        assert!((check.x - view.x - px(255.0 - 218.0)).abs() < 0.01, "{w}: {check:?} {view:?}");
        assert!((check.y + check.h / 2.0 - view.y - px(60.0 + 1.5 * (381.0 + 26.0) - 51.0)).abs() < 0.01);
        let undo = r.rect(Hit::Field(FieldId::Pref(PREF_UNDO_LEVELS)));
        assert!(
            (undo.x - view.x - px(783.0 - 218.0)).abs() < 0.01 && (undo.y - view.y - px(300.0 - 51.0)).abs() < 0.01
        );
        // off at first; a press ticks it, OK keeps it, and the page shows it ticked again
        assert!(!r.e.prefs().copy_picture);
        assert!(!ticked(&mut r, check), "{w}: ticked at first");
        r.click(Hit::Toggle(ToggleId::Pref(PREF_COPY_PICTURE)));
        assert!(ticked(&mut r, check));
        r.click(Hit::Act(Action::DialogOk));
        assert!(r.e.prefs().copy_picture);
        r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
        r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(PERFORMANCE_PAGE));
        let check = r.rect(Hit::Toggle(ToggleId::Pref(PREF_COPY_PICTURE)));
        assert!(ticked(&mut r, check));
        // Cancel after a press leaves it as it was
        r.click(Hit::Toggle(ToggleId::Pref(PREF_COPY_PICTURE)));
        r.click(Hit::Act(Action::DialogCancel));
        assert!(r.e.prefs().copy_picture);
    }
    // the desktop keeps its measured page: no Clipboard, the undo levels where measured
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(PERFORMANCE_PAGE)));
    let shown = words(&mut r);
    assert!(!shown.iter().any(|s| s == "Clipboard" || s == CLIPBOARD_CHECK));
    assert!(shown.iter().any(|s| s == "Virtual memory folder:"));
    assert!(r.find(Hit::Toggle(ToggleId::Pref(PREF_COPY_PICTURE))).is_none());
    let view = r.rect(Hit::Scroll(ScrollId::Preferences));
    let undo = r.rect(Hit::Field(FieldId::Pref(PREF_UNDO_LEVELS)));
    assert!((undo.y - view.y - px(420.0 - 51.0)).abs() < 0.01);
}

#[test]
fn copy_and_cut_hand_their_picture_to_the_system_clipboard_when_the_preference_asks() {
    let mut r = Rig::tablet(1024.0, 600.0);
    r.ui.system_clipboard = true;
    assert!(r.e.fill_layer(Rgba::new(1.0, 0.0, 0.0, 1.0)));
    // off: the system's clipboard lets go of what it held, as before
    r.ui.act(&mut r.e, &mut r.t, Action::Copy);
    assert_eq!(r.ui.take_requests(), vec![UiRequest::ClaimClipboard]);
    // on: Copy and Cut ask for the copy's picture there
    let on = crate::prefs::Prefs { copy_picture: true, ..r.e.prefs().clone() };
    r.e.set_prefs(on);
    r.ui.act(&mut r.e, &mut r.t, Action::Copy);
    assert_eq!(r.ui.take_requests(), vec![UiRequest::CopyPicture]);
    r.ui.act(&mut r.e, &mut r.t, Action::Cut);
    assert_eq!(r.ui.take_requests(), vec![UiRequest::CopyPicture]);
    // an app that doesn't read the system's clipboard is asked nothing
    r.ui.system_clipboard = false;
    r.ui.act(&mut r.e, &mut r.t, Action::Copy);
    assert_eq!(r.ui.take_requests(), Vec::<UiRequest>::new());
}

#[test]
fn the_copys_picture_pasted_back_in_the_app_is_its_own_copy() {
    let s = crate::Session::with_canvas(64, 48, 72);
    s.set_system_clipboard(true);
    let layers = || s.with_editor(|e| e.document().layers.len());
    s.with_editor(|e| {
        e.set_prefs(crate::prefs::Prefs { copy_picture: true, ..e.prefs().clone() });
        assert!(e.fill_layer(Rgba::new(0.0, 0.0, 1.0, 1.0)));
    });
    assert_eq!(s.copied_picture(), None, "nothing copied yet");
    s.with_ui(|ui, e, t| ui.act(e, t, Action::Copy));
    assert_eq!(s.take_requests(), vec![UiRequest::CopyPicture]);
    let png = s.copied_picture().expect("the copy's PNG");
    let (w, h, rgba) = crate::imports::picture_rgba("copy", &png).expect("a picture");
    assert_eq!((w, h), (64, 48));
    assert_eq!(rgba[..4], [0, 0, 255, 255]);
    // pasted back: not a picture from another app (the app then pastes its own copy)
    let before = layers();
    assert!(!s.paste_picture(png.clone(), false));
    assert_eq!(layers(), before);
    assert!(s.paste_own(false));
    assert_eq!(layers(), before + 1);
    let chosen = s.with_editor(|e| e.document().layer(e.layer()).map(|l| l.name.clone()));
    assert_eq!(chosen.as_deref(), Some("Layer 1 Copy"));
    // another app's picture pastes as a picture
    let other = crate::editor::clipboard::png_of(2, 2, &[255; 16], 72).expect("a PNG");
    assert!(s.paste_picture(other, false));
    assert_eq!(layers(), before + 2);
    // Create New from Clipboard makes a document of the copy's picture
    assert!(s.paste_picture(png, true));
    assert_eq!(s.document_names().len(), 2);
    assert_eq!(s.with_editor(|e| e.canvas_size()), (64, 48));
    // the desktop's pixels the same
    s.with_ui(|ui, e, t| ui.act(e, t, Action::Copy));
    let (w, h, rgba) = s.copied_pixels().expect("the copy's pixels");
    assert!(!s.paste_pixels(w, h, rgba.clone(), false));
    let mut changed = rgba;
    changed[3] = 0;
    assert!(s.paste_pixels(w, h, changed, false));
}
