//! Which layout shows: the rule by the device (read), the choice in Preferences › Interface and
//! what a switch keeps (the documents, the view and each layout's palettes), and the kept settings.

use super::super::dialog::{INTERFACE_PAGE, PREF_LAYOUT};
use super::super::layouts::{DeviceClass, DeviceFacts, LayoutChoice};
use super::*;
use crate::Session;
use serde_json::{Value, json};

const LIST: Hit = Hit::Choice(ChoiceId::Pref(PREF_LAYOUT));

fn device(width: u32, height: u32, dpi: (f32, f32), brand: &str, model: &str) -> DeviceFacts {
    DeviceFacts {
        chrome_os: false,
        width,
        height,
        dpi_x: dpi.0,
        dpi_y: dpi.1,
        brand: brand.to_owned(),
        model: model.to_owned(),
    }
}

fn phone() -> DeviceFacts {
    device(1080, 2340, (420.0, 420.0), "samsung", "SM-S938B")
}

fn tablet() -> DeviceFacts {
    device(1600, 2560, (343.0, 343.0), "Lenovo", "TB321FU")
}

#[test]
fn a_devices_class_goes_by_its_screens_real_size_its_model_and_chromeos() {
    use DeviceClass::{Phone, Tablet};
    let of = |d: &DeviceFacts| DeviceClass::of(d);
    // the devices the rule was worked out for (read: 746 and 441 of 160 an inch across)
    assert_eq!(of(&tablet()), Tablet);
    assert_eq!(of(&device(2560, 1600, (343.0, 343.0), "Lenovo", "TB321FU")), Tablet, "either way up");
    assert_eq!(of(&device(948, 1048, (344.0, 341.3), "x", "cover")), Phone);
    assert_eq!(of(&phone()), Phone);
    // the edge (read: 599 a phone, 600 a tablet), rounded
    assert_eq!(of(&device(599, 2000, (160.0, 160.0), "", "")), Phone);
    assert_eq!(of(&device(600, 2000, (160.0, 160.0), "", "")), Tablet);
    assert_eq!(of(&device(5994, 20000, (1600.0, 1600.0), "", "")), Phone, "599.4 rounds down");
    assert_eq!(of(&device(5996, 20000, (1600.0, 1600.0), "", "")), Tablet, "599.6 rounds up");
    // each way by its own dots an inch
    assert_eq!(of(&device(1000, 1000, (160.0, 320.0), "", "")), Phone);
    // phones that fold open keep a phone's whatever their inner screen measures
    for (brand, model) in [
        ("samsung", "SM-F966B"),
        ("samsung", "SM-F766U1"),
        ("google", "Pixel 9 Pro Fold"),
        ("motorola", "motorola razr fold"),
    ] {
        assert_eq!(of(&device(1968, 2184, (368.0, 368.0), brand, model)), Phone, "{model}");
    }
    assert_eq!(of(&device(1968, 2184, (368.0, 368.0), "samsung", "SM-X910")), Tablet);
    // ChromeOS a tablet's, however small its screen
    assert_eq!(of(&DeviceFacts { chrome_os: true, ..phone() }), Tablet);
    // dots an inch not said: one way stands in for the other, neither leaves a tablet
    assert_eq!(of(&device(1080, 2340, (f32::NAN, 420.0), "", "")), Phone);
    assert_eq!(of(&device(1080, 2340, (0.0, 0.0), "", "")), Tablet);
    assert_eq!(of(&device(0, 0, (420.0, 420.0), "", "")), Tablet);
    // the layout each gets: a phone its own
    assert_eq!(
        [Phone, Tablet, DeviceClass::Desktop].map(DeviceClass::layout),
        [LayoutKind::Mobile, LayoutKind::Tablet, LayoutKind::Desktop]
    );
}

/// Picks line `i` of the layout's list in Preferences and presses OK.
fn pick(r: &mut Rig, i: u16) {
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(INTERFACE_PAGE));
    r.click(LIST);
    r.click(Hit::PopupItem(i));
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.dialog.is_none());
}

#[test]
fn preferences_switch_the_layout_at_once_on_either_app_and_each_keeps_its_palettes() {
    for mut r in [Rig::tablet(1024.0, 640.0), Rig::new(LayoutKind::Desktop)] {
        let app = !r.ui.desktop;
        let first = r.ui.work.kind;
        assert_eq!(first, if app { LayoutKind::Tablet } else { LayoutKind::Desktop });
        assert_eq!(r.ui.layouts.choice, LayoutChoice::Automatic);
        // the palettes moved about: one hidden, a column folded
        r.ui.hide_palette(&mut r.e, Palette::LayerProperty);
        r.click(Hit::Collapse { side: Side::Left, col: 0 });
        assert!(r.ui.work.left[0].collapsed);
        let mine = r.ui.workspace().clone();
        let (zoom, middle) = (r.e.zoom(), r.e.view_centre());
        let under = r.e.screen_to_canvas(middle).expect("canvas");
        // the other layout (the list: Automatic, Mobile, Tablet, Desktop)
        let (other, line) = if app { (LayoutKind::Desktop, 3) } else { (LayoutKind::Tablet, 2) };
        pick(&mut r, line);
        r.frame();
        assert_eq!(*r.ui.workspace(), super::layout::Workspace::for_app(other, InterfaceSize::Touch, !app));
        assert_eq!(r.ui.layouts.choice.layout(first), other);
        assert!((r.e.zoom() - zoom).abs() < 1e-6, "the canvas keeps its zoom");
        let now = r.e.screen_to_canvas(r.e.view_centre()).expect("canvas");
        assert!((now.x - under.x).abs() < 0.5 && (now.y - under.y).abs() < 0.5, "{now:?} {under:?}");
        // its palettes moved too, then back by Automatic: as they were left, both ways
        r.ui.hide_palette(&mut r.e, Palette::History);
        let theirs = r.ui.workspace().clone();
        pick(&mut r, 0);
        assert_eq!((r.ui.layouts.choice, r.ui.workspace()), (LayoutChoice::Automatic, &mine), "app {app}");
        pick(&mut r, line);
        assert_eq!(*r.ui.workspace(), theirs, "app {app}");
        // OK with nothing changed leaves everything
        r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!(*r.ui.workspace(), theirs);
        // and a pick let go with Cancel
        r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
        r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(INTERFACE_PAGE));
        r.click(LIST);
        r.click(Hit::PopupItem(0));
        r.click(Hit::Act(Action::DialogCancel));
        assert_eq!((r.ui.work.kind, r.ui.workspace()), (other, &theirs));
    }
}

#[test]
fn switching_the_layout_keeps_the_open_documents_their_changes_and_their_steps() {
    let mut r = Rig::tablet(640.0, 1024.0);
    r.e.add_layer();
    let second = Document::new(300, 200, 72);
    r.ui.add_doc(&mut r.e, second, "Second", false, None, FileKind::Project);
    r.e.add_layer();
    r.e.add_layer();
    let state = |r: &Rig| {
        let layers = r.e.document().layers.len();
        (r.ui.doc_names(), r.ui.unsaved_count(&r.e), r.e.edits(), layers, r.e.can_undo(), r.e.canvas_size())
    };
    let before = state(&r);
    assert_eq!((before.0.0.len(), before.1, before.5), (2, 2, (300, 200)));
    for line in [3, 2, 3, 0] {
        pick(&mut r, line);
        assert_eq!(state(&r), before, "after line {line}");
    }
    // the steps are still there to take back, in both documents
    assert!(r.e.undo() && r.e.undo());
    assert!(r.ui.switch_doc(&mut r.e, 0) && r.e.can_undo() && r.e.undo());
}

#[test]
fn every_open_document_works_by_the_same_preferences() {
    let mut r = Rig::tablet(640.0, 1024.0);
    let mut p = r.e.prefs().clone();
    p.more.page_tabs = false;
    p.undo_levels = 7;
    r.e.set_prefs(p.clone());
    // a document opened after works by them too
    r.ui.add_doc(&mut r.e, Document::new(300, 200, 72), "Second", false, None, FileKind::Project);
    assert_eq!((r.e.prefs().more.page_tabs, r.e.prefs().undo_levels), (false, 7));
    // changed there, they hold for the first one when it shows again
    p.more.save_page_left = true;
    r.e.set_prefs(p);
    assert!(r.ui.switch_doc(&mut r.e, 0));
    let shown = r.e.prefs();
    assert_eq!((shown.more.page_tabs, shown.more.save_page_left, shown.undo_levels), (false, true, 7));
}

#[test]
fn the_mobile_layout_is_listed_as_the_others_are_and_picking_it_shows_it() {
    let mut r = Rig::tablet(640.0, 1024.0);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(INTERFACE_PAGE));
    r.click(LIST);
    // its line as the others are
    let row = r.rect(Hit::PopupItem(1));
    let inks: Vec<(String, u32)> = r
        .frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, x, colour, .. } if (*x - row.x).abs() < 12.0 => Some((text.clone(), *colour)),
            _ => None,
        })
        .collect();
    let ink = |name: &str| inks.iter().find(|(t, _)| t == name).unwrap_or_else(|| panic!("{name} in {inks:?}")).1;
    assert_eq!(ink("Mobile"), ink("Tablet"));
    assert_eq!(ink("Desktop"), ink("Tablet"));
    r.click(Hit::PopupItem(1));
    assert!(
        matches!(&r.ui.dialog, Some(Dialog::Preferences { live, .. }) if live.layout.choice == LayoutChoice::Mobile)
    );
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!((r.ui.layouts.choice, r.ui.work.kind), (LayoutChoice::Mobile, LayoutKind::Mobile));
}

#[test]
fn the_desktops_tablet_layout_check_puts_the_palettes_back_as_measured_and_moves_the_list() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let first = r.ui.workspace().clone();
    r.ui.hide_palette(&mut r.e, Palette::History);
    let open = |r: &mut Rig| {
        r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
        r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(INTERFACE_PAGE));
    };
    let chosen = |r: &Rig| match &r.ui.dialog {
        Some(d) => d.choices(ChoiceId::Pref(PREF_LAYOUT)).1,
        None => None,
    };
    open(&mut r);
    assert_eq!(chosen(&r), Some(0));
    r.click(Hit::Toggle(ToggleId::TabletLayout));
    assert_eq!(chosen(&r), Some(2), "the list says what the check chose");
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.work.kind, LayoutKind::Tablet);
    // unticked: the desktop's palettes as they were at first (measured), not as they were left
    open(&mut r);
    r.click(Hit::Toggle(ToggleId::TabletLayout));
    assert_eq!(chosen(&r), Some(0));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(*r.ui.workspace(), first);
    // the list moves the check with it
    open(&mut r);
    r.click(LIST);
    r.click(Hit::PopupItem(2));
    assert!(matches!(&r.ui.dialog, Some(Dialog::Preferences { kind: LayoutKind::Tablet, .. })));
    // the tablet has the list alone (the check is the desktop's, read), where its check would be
    let mut t = Rig::tablet(640.0, 1024.0);
    open(&mut t);
    assert!(t.find(Hit::Toggle(ToggleId::TabletLayout)).is_none() && t.find(LIST).is_some());
}

#[test]
fn the_layouts_list_stands_clear_of_the_check_inside_the_groups_rim() {
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(640.0, 1024.0), Rig::tablet(1024.0, 640.0)] {
        r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
        r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(INTERFACE_PAGE));
        // its title bar as wide as the dialog, its close button in it
        let ok = r.rect(Hit::Act(Action::DialogOk));
        let cancels = r.ui.hits.iter().filter(|(_, h)| *h == Hit::Act(Action::DialogCancel)).map(|(b, _)| *b);
        let close = cancels.min_by(|a, b| a.y.total_cmp(&b.y)).expect("its close button");
        assert!(close.bottom() < ok.y && close.right() > ok.right() && close.right() < ok.right() + 20.0, "{close:?}");
        let list = r.rect(LIST);
        let theme = r.rect(Hit::Choice(ChoiceId::Theme));
        // the group's rim 16 px in from the sheet's (measured: 228 to 947 px, the colour list's
        // left at 483)
        let (left, right) = (theme.x - (483.0 - 228.0) / 1.5, theme.x + (947.0 - 483.0) / 1.5);
        assert!(list.x > left && list.right() < right - 4.0, "{list:?} in {left}..{right}");
        if let Some((x, _)) = r.find(Hit::Toggle(ToggleId::TabletLayout)) {
            let check = r.rect(Hit::Toggle(ToggleId::TabletLayout));
            let words = r.frame().shapes.iter().find_map(|s| match s {
                Shape::Text { text, x, .. } if text == "Layout:" => Some(*x),
                _ => None,
            });
            assert!(words.is_some_and(|w| w > check.right()), "{words:?} after {check:?} ({x})");
        }
    }
}

#[test]
fn the_window_menus_layout_lines_choose_the_layout_and_the_one_shown_is_left_alone() {
    let mut r = Rig::tablet(1024.0, 640.0);
    r.ui.hide_palette(&mut r.e, Palette::History);
    let mine = r.ui.workspace().clone();
    let act = |r: &mut Rig, k| r.ui.act(&mut r.e, &mut r.t, Action::Layout(k));
    act(&mut r, LayoutKind::Tablet);
    assert_eq!((r.ui.layouts.choice, r.ui.workspace()), (LayoutChoice::Automatic, &mine));
    act(&mut r, LayoutKind::Desktop);
    assert_eq!((r.ui.layouts.choice, r.ui.work.kind), (LayoutChoice::Desktop, LayoutKind::Desktop));
    act(&mut r, LayoutKind::Tablet);
    assert_eq!((r.ui.layouts.choice, r.ui.workspace()), (LayoutChoice::Automatic, &mine));
    // the desktop layout has the canvas window's bars on the tablet too, the tablet's none
    let bars = |app: bool, kind| super::layout::Workspace::for_app(kind, InterfaceSize::Touch, !app).canvas_bars;
    assert!(bars(true, LayoutKind::Desktop) && bars(false, LayoutKind::Tablet));
    assert!(!bars(true, LayoutKind::Tablet));
}

#[test]
fn the_desktop_layout_leaves_the_canvas_room_on_an_upright_tablet_and_a_phone() {
    let share = |r: &mut Rig| {
        let f = r.frame();
        f.canvas_w / r.ui.window.0
    };
    let folded = |r: &Rig| {
        [Palette::Layer, Palette::ToolGroup].map(|p| {
            let (side, c, ..) = r.ui.work.find(p).expect("a palette");
            r.ui.work.column(side, c).is_some_and(|c| c.collapsed)
        })
    };
    for (w, h, want) in [
        (1024.0, 640.0, [false, false]),
        (640.0, 1024.0, [true, false]),
        (411.0, 914.0, [true, true]),
        (914.0, 411.0, [true, false]),
    ] {
        let mut r = Rig::tablet(w, h);
        r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Desktop));
        assert_eq!(folded(&r), want, "{w} x {h}");
        assert!(share(&mut r) >= super::super::layouts::CANVAS_SHARE, "{w} x {h}: {}", share(&mut r));
        // the switch to Simple Mode at the canvas's corner, off the tool palette's colours
        let switch = r.rect(Hit::Act(Action::SimpleMode(true)));
        let tools = r.ui.work.left[0].width;
        assert!(switch.x > tools, "{w} x {h}: {switch:?}");
        // opened by hand it stays open, its place kept over a switch; Reset folds it again
        if want[0] {
            let (side, c, ..) = r.ui.work.find(Palette::Layer).expect("the layers");
            r.click(Hit::Collapse { side, col: c });
            assert!(!folded(&r)[0]);
            r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Tablet));
            r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Desktop));
            assert!(!folded(&r)[0]);
            r.ui.act(&mut r.e, &mut r.t, Action::ResetLayout);
            assert_eq!(folded(&r), want);
        }
    }
    // the desktop app's window starts whole however narrow (as measured)
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.set_window(&mut d.e, 700.0, 700.0, 1.0, [0.0; 4]);
    d.ui.act(&mut d.e, &mut d.t, Action::ResetLayout);
    assert_eq!(folded(&d), [false, false]);
}

struct Folder(std::path::PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("craftpaint-layouts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        Folder(dir)
    }

    /// The app started here as the tablet app on device `d`.
    fn start(&self, d: DeviceFacts) -> std::sync::Arc<Session> {
        let s = Session::for_app(LayoutKind::Tablet, false);
        s.set_device(d);
        s.set_settings_folder(self.0.to_string_lossy().into_owned());
        s.set_viewport(1600.0, 2560.0, 2.5, 0.0, 98.0, 0.0, 0.0);
        s
    }

    fn read(&self) -> Value {
        crate::settings::written();
        let bytes = std::fs::read(self.0.join(crate::settings::FILE)).expect("kept settings");
        serde_json::from_slice(&bytes).expect("json")
    }

    fn write(&self, v: &Value) {
        crate::settings::written();
        std::fs::write(self.0.join(crate::settings::FILE), v.to_string()).expect("written");
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn shown(s: &Session) -> (LayoutChoice, LayoutKind) {
    s.with_ui(|ui, _, _| (ui.layouts.choice, ui.work.kind))
}

#[test]
fn the_layout_chosen_and_every_layouts_palettes_come_back_at_the_next_start() {
    let dir = Folder::new("kept");
    let s = dir.start(tablet());
    assert_eq!(shown(&s), (LayoutChoice::Automatic, LayoutKind::Tablet));
    let (tablet_palettes, desktop_palettes) = s.with_ui(|ui, e, t| {
        ui.hide_palette(e, Palette::History);
        let a = ui.workspace().clone();
        ui.act(e, t, Action::Layout(LayoutKind::Desktop));
        ui.hide_palette(e, Palette::Navigator);
        (a, ui.workspace().clone())
    });
    s.keep_settings();
    let again = dir.start(tablet());
    assert_eq!(shown(&again), (LayoutChoice::Desktop, LayoutKind::Desktop));
    again.with_ui(|ui, e, t| {
        assert_eq!(*ui.workspace(), desktop_palettes);
        ui.act(e, t, Action::Layout(LayoutKind::Tablet));
        assert_eq!(*ui.workspace(), tablet_palettes);
    });
}

#[test]
fn a_kept_layout_that_cant_be_read_or_is_a_newer_versions_is_automatic_and_loses_no_palettes() {
    let dir = Folder::new("odd");
    let s = dir.start(tablet());
    let mine = s.with_ui(|ui, e, t| {
        ui.act(e, t, Action::Layout(LayoutKind::Desktop));
        ui.hide_palette(e, Palette::Navigator);
        ui.workspace().clone()
    });
    s.keep_settings();
    let kept = dir.read();
    assert_eq!((&kept["layoutChoice"], &kept["layout"]), (&json!("desktop"), &json!("desktop")));
    for odd in [json!("a newer one"), json!("phone"), json!(7), json!(null), json!({ "a": 1 })] {
        let mut v = kept.clone();
        v["layoutChoice"] = odd.clone();
        dir.write(&v);
        let s = dir.start(tablet());
        assert_eq!(shown(&s), (LayoutChoice::Automatic, LayoutKind::Tablet), "{odd}");
        // the desktop layout's palettes wait as they were left
        s.with_ui(|ui, e, t| {
            ui.act(e, t, Action::Layout(LayoutKind::Desktop));
            assert_eq!(*ui.workspace(), mine, "{odd}");
        });
    }
    // an unreadable layout and palettes beside a good choice do no harm
    let mut v = kept.clone();
    v["layout"] = json!([]);
    v["workspace"] = json!("x");
    v["otherWorkspaces"] = json!([1]);
    v["deviceClass"] = json!("a fridge");
    dir.write(&v);
    assert_eq!(shown(&dir.start(tablet())), (LayoutChoice::Desktop, LayoutKind::Desktop));
}

#[test]
fn settings_from_before_there_was_a_choice_keep_the_layout_they_showed() {
    let dir = Folder::new("before");
    let s = dir.start(tablet());
    let mine = s.with_ui(|ui, e, _| {
        ui.hide_palette(e, Palette::History);
        ui.workspace().clone()
    });
    s.keep_settings();
    let mut old = dir.read();
    let fields = old.as_object_mut().expect("an object");
    for new in ["layoutChoice", "deviceClass", "otherWorkspaces"] {
        fields.remove(new);
    }
    dir.write(&old);
    let s = dir.start(tablet());
    assert_eq!(shown(&s), (LayoutChoice::Automatic, LayoutKind::Tablet));
    s.with_ui(|ui, _, _| assert_eq!(*ui.workspace(), mine));
    // the desktop's, turned on in the old Preferences
    old["layout"] = json!("desktop");
    old.as_object_mut().expect("an object").remove("workspace");
    dir.write(&old);
    assert_eq!(shown(&dir.start(tablet())), (LayoutChoice::Desktop, LayoutKind::Desktop));
}

#[test]
fn the_devices_class_is_found_at_the_first_start_and_kept_until_automatic_is_chosen_again() {
    let dir = Folder::new("class");
    let s = dir.start(phone());
    // a phone's own
    assert_eq!(shown(&s), (LayoutChoice::Automatic, LayoutKind::Mobile));
    s.keep_settings();
    assert_eq!(dir.read()["deviceClass"], json!("phone"));
    // read: the first start's answer is kept, whatever screen the app starts on later
    let s = dir.start(tablet());
    s.keep_settings();
    assert_eq!(dir.read()["deviceClass"], json!("phone"));
    // Automatic chosen again looks afresh
    s.with_ui(|ui, e, t| {
        ui.act(e, t, Action::Layout(LayoutKind::Desktop));
        ui.act(e, t, Action::Layout(LayoutKind::Mobile));
    });
    s.keep_settings();
    assert_eq!(dir.read()["deviceClass"], json!("tablet"));
    // the desktop app is a desktop, whatever a settings file says
    let d = Session::new();
    d.set_settings_folder(dir.0.to_string_lossy().into_owned());
    assert_eq!(shown(&d), (LayoutChoice::Automatic, LayoutKind::Desktop));
}

#[test]
fn a_phone_that_ran_the_tablet_layout_by_itself_now_gets_its_own_and_one_chosen_in_the_list_keeps_it() {
    let dir = Folder::new("phone-update");
    let s = dir.start(phone());
    s.keep_settings();
    // as the version before kept a phone on Automatic (the tablet layout shown, chosen from the
    // Window menu or never chosen): the phone layout now, the tablet's palettes waiting as they were
    let mut v = dir.read();
    v["layoutChoice"] = json!("automatic");
    v["layout"] = json!("tablet");
    let mine = s.with_ui(|ui, e, t| {
        ui.act(e, t, Action::Layout(LayoutKind::Tablet));
        ui.hide_palette(e, Palette::History);
        crate::settings::workspace_json(ui.workspace())
    });
    v["workspace"] = mine;
    dir.write(&v);
    let s = dir.start(phone());
    assert_eq!(shown(&s), (LayoutChoice::Automatic, LayoutKind::Mobile));
    s.with_ui(|ui, e, t| {
        ui.act(e, t, Action::Layout(LayoutKind::Tablet));
        assert!(!ui.workspace().shows(Palette::History) && ui.workspace().find(Palette::History).is_none());
    });
    // the list's Tablet kept as Tablet
    v["layoutChoice"] = json!("tablet");
    dir.write(&v);
    assert_eq!(shown(&dir.start(phone())), (LayoutChoice::Tablet, LayoutKind::Tablet));
    // and the phone layout chosen comes back
    v["layoutChoice"] = json!("mobile");
    v["layout"] = json!("mobile");
    dir.write(&v);
    assert_eq!(shown(&dir.start(tablet())), (LayoutChoice::Mobile, LayoutKind::Mobile));
}

/// Opens Preferences on the Interface page.
fn interface_page(r: &mut Rig) {
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(INTERFACE_PAGE));
}

/// Presses `hit` where it shows in the app's units (the rig's own clicks are in the interface's).
fn press(r: &mut Rig, hit: Hit) {
    let (x, y) = r.find(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown"));
    let k = r.ui.density;
    assert!(r.click_at(x * k, y * k), "{hit:?} not taken");
}

#[test]
fn interface_scaling_draws_the_tablet_app_smaller_or_larger_at_once_and_moves_no_palette() {
    let mut r = Rig::tablet(1024.0, 640.0);
    r.ui.hide_palette(&mut r.e, Palette::History);
    let mine = r.ui.workspace().clone();
    let under = |r: &Rig| r.e.screen_to_canvas(r.e.view_centre()).expect("canvas");
    let (zoom, middle) = (r.e.zoom(), under(&r));
    let top = r.frame().canvas_y;
    for (s, k) in [(Scaling::Small, 0.75), (Scaling::Large, 4.0 / 3.0), (Scaling::Default, 1.0)] {
        interface_page(&mut r);
        press(&mut r, Hit::Toggle(ToggleId::Scaling(s)));
        press(&mut r, Hit::Act(Action::DialogOk));
        let f = r.frame();
        assert!((f.canvas_y - top * k).abs() < 0.01, "{s:?}: {} not {}", f.canvas_y, top * k);
        // every bar and row alike: the window's frame in its own units stays as it was
        assert_eq!(*r.ui.workspace(), mine, "{s:?}");
        assert!((r.e.zoom() - zoom).abs() < 1e-5, "{s:?}");
        let now = under(&r);
        assert!((now.x - middle.x).abs() < 0.5 && (now.y - middle.y).abs() < 0.5, "{s:?} {now:?} {middle:?}");
        // a press lands on what shows there now
        press(&mut r, Hit::MenuTitle(0));
        assert_eq!(r.ui.menu.map(|m| m.menu), Some(0), "{s:?}");
        r.ui.menu = None;
    }
}

#[test]
fn the_scaling_buttons_stand_in_order_and_the_way_back_shows_on_a_phone_at_any_scaling() {
    for app in [true, false] {
        let mut r = if app { Rig::tablet(640.0, 1024.0) } else { Rig::new(LayoutKind::Desktop) };
        interface_page(&mut r);
        let [small, default, large] = Scaling::ALL.map(|s| r.rect(Hit::Toggle(ToggleId::Scaling(s))));
        assert!(small.right() < default.x && default.right() < large.x, "app {app}");
        assert!(small.w < default.w && default.w < large.w);
        // each stands for its own size, on one line
        assert!(((small.w / default.w) - 0.75).abs() < 1e-3 && ((large.w / default.w) - 4.0 / 3.0).abs() < 1e-3);
        for b in [small, large] {
            assert!((b.y + b.h / 2.0 - default.y - default.h / 2.0).abs() < 1.0, "app {app}");
        }
    }
    for (w, h) in [(411.0, 914.0), (360.0, 780.0)] {
        for s in Scaling::ALL {
            let mut r = Rig::tablet(w, h);
            r.ui.set_scaling(&mut r.e, s);
            r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
            press(&mut r, Hit::Choice(ChoiceId::PrefsPage));
            press(&mut r, Hit::PopupItem(u16::from(INTERFACE_PAGE)));
            r.frame();
            for hit in [
                Hit::Toggle(ToggleId::Scaling(Scaling::Small)),
                Hit::Toggle(ToggleId::Scaling(Scaling::Default)),
                LIST,
                Hit::Act(Action::DialogOk),
            ] {
                let [x, y, bw, bh] = r.ui.hit_pixels(hit).unwrap_or_else(|| panic!("{hit:?} hidden at {w} {s:?}"));
                assert!(x >= 0.0 && y >= 0.0 && x + bw / 2.0 <= w && y + bh <= h, "{hit:?} at {w} {s:?}: {x} {y}");
            }
        }
    }
}

#[test]
fn the_tablet_apps_touch_check_is_its_desktop_layouts_alone() {
    let mut r = Rig::tablet(1024.0, 640.0);
    r.ui.hide_palette(&mut r.e, Palette::History);
    let mine = r.ui.workspace().clone();
    // in the tablet layout: greyed (nothing to press), the scaling live
    interface_page(&mut r);
    let touch = Hit::Toggle(ToggleId::TouchSize);
    assert!(r.find(touch).is_none() && r.find(Hit::Toggle(ToggleId::Scaling(Scaling::Small))).is_some());
    // the desktop layout chosen, it starts touch-sized and can do without
    r.click(LIST);
    r.click(Hit::PopupItem(3));
    assert!(r.find(touch).is_some());
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!((r.ui.work.kind, r.ui.work.size), (LayoutKind::Desktop, InterfaceSize::Touch));
    interface_page(&mut r);
    r.click(touch);
    assert!(r.find(Hit::Toggle(ToggleId::Scaling(Scaling::Small))).is_none(), "no scaling without touch sizes");
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!((r.ui.work.kind, r.ui.work.size), (LayoutKind::Desktop, InterfaceSize::Mouse));
    // the desktop's own mouse sizes: its chosen tool's square no taller than its place (the tablet's
    // 92 px square drew over the separators)
    let m = r.ui.work.metrics();
    let d = super::layout::Workspace::for_app(LayoutKind::Desktop, InterfaceSize::Mouse, true).metrics();
    assert_eq!(
        (m.slot, m.slot_square, m.layer_row, m.command_bar),
        (d.slot, d.slot_square, d.layer_row, d.command_bar)
    );
    let slots = [1, 2].map(|i| r.rect(Hit::Tool(i)));
    // (a short window packs the slots closer: they never overlap)
    assert!(slots[1].y >= slots[0].bottom() - 0.01 && m.slot_square <= m.slot, "{slots:?}");
    // the tablet layout is touch-sized still, its palettes as they were left
    pick(&mut r, 2);
    assert_eq!(*r.ui.workspace(), mine);
    pick(&mut r, 3);
    assert_eq!((r.ui.work.kind, r.ui.work.size), (LayoutKind::Desktop, InterfaceSize::Mouse));
}

#[test]
fn the_interfaces_sizes_come_back_at_the_next_start_of_the_tablet_app() {
    let dir = Folder::new("sizes");
    let sizes = |s: &Session| s.with_ui(|ui, _, _| (ui.size, ui.scaling));
    let s = dir.start(tablet());
    assert_eq!(sizes(&s), (InterfaceSize::Touch, Scaling::Default), "touch sizes at first");
    s.with_ui(|ui, e, _| ui.set_scaling(e, Scaling::Small));
    s.keep_settings();
    assert_eq!(dir.read()["scaling"], json!("small"));
    assert_eq!(sizes(&dir.start(tablet())), (InterfaceSize::Touch, Scaling::Small));
    // one this version doesn't know
    let mut v = dir.read();
    v["scaling"] = json!("gigantic");
    dir.write(&v);
    assert_eq!(sizes(&dir.start(tablet())), (InterfaceSize::Touch, Scaling::Default));
}

// ---- fingers in the desktop layout ----

/// One finger event at screen point (x, y), `t` seconds into the session, as the session hands it on.
fn finger(r: &mut Rig, id: u64, phase: Phase, (x, y): (f32, f32), t: f64) {
    let ev = PointerEvent::new(id, phase, PointerKind::Touch, x, y, 1.0, 4.0, t);
    if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
        r.t.handle(&mut r.e, ev);
        r.ui.canvas_menu_from(&mut r.t);
    }
}

/// The session's clock read at `t` seconds, as the apps read it while nothing moves.
fn clock(r: &mut Rig, t: f64) {
    r.ui.set_clock(t);
    r.frame();
}

/// The tablet app in its desktop layout.
fn desktop_on_a_tablet() -> Rig {
    let mut r = Rig::tablet(1024.0, 640.0);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Desktop));
    r.frame();
    r
}

#[test]
fn a_finger_held_on_a_button_shows_its_tip_and_lifting_then_doesnt_press_it() {
    let mut r = desktop_on_a_tablet();
    let slot = Hit::Tool(palettes::slot_of_tool("Fill"));
    let at = r.find(slot).expect("the tool");
    let hand = r.ui.slot;
    finger(&mut r, 1, Phase::Down, at, 1.0);
    assert!(r.ui.wake_after(&r.e, 1.0).is_some_and(|s| (s - super::super::tips::DELAY).abs() < 0.02));
    clock(&mut r, 1.4);
    assert!(!r.ui.tip_shown);
    clock(&mut r, 1.7);
    let says = r.frame().shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text.starts_with("Fill(")));
    assert!(r.ui.tip_shown && says);
    finger(&mut r, 1, Phase::Up, at, 1.8);
    assert!(!r.ui.tip_shown && r.ui.tip.is_none());
    assert_eq!(r.ui.slot, hand, "asked, not pressed");
    // a tap presses it, and no tip comes after
    finger(&mut r, 2, Phase::Down, at, 3.0);
    finger(&mut r, 2, Phase::Up, at, 3.1);
    clock(&mut r, 4.0);
    assert!(!r.ui.tip_shown);
    assert_ne!(r.ui.slot, hand);
    // the tablet layout has no such tips (as before)
    let mut t = Rig::tablet(1024.0, 640.0);
    let at = t.find(slot).expect("the tool");
    finger(&mut t, 1, Phase::Down, at, 1.0);
    clock(&mut t, 2.0);
    assert!(!t.ui.tip_shown);
}

#[test]
fn every_menus_submenu_opens_with_a_tap_alone_in_the_desktop_layout() {
    let mut r = desktop_on_a_tablet();
    let mut opened = 0;
    for menu in 0..11u8 {
        r.ui.menu = None;
        let Some(title) = r.find(Hit::MenuTitle(menu)) else { continue };
        finger(&mut r, 1, Phase::Down, title, 1.0);
        finger(&mut r, 1, Phase::Up, title, 1.1);
        assert!(r.ui.menu.is_some_and(|m| m.menu == menu), "menu {menu}");
        let items = build::menu_items(&r.ui, &r.e, menu);
        for (i, item) in items.iter().enumerate().filter(|(_, it)| it.enabled && !it.sub.is_empty()) {
            let line = Hit::MenuItem(i as u8, None);
            let Some(at) = r.find(line) else { continue };
            finger(&mut r, 1, Phase::Down, at, 2.0);
            finger(&mut r, 1, Phase::Up, at, 2.1);
            let Some(first) = item.sub.iter().position(|s| s.enabled && !s.separator) else { continue };
            assert!(r.find(Hit::MenuItem(i as u8, Some(first as u8))).is_some(), "menu {menu}, {}", item.label);
            opened += 1;
        }
    }
    assert!(opened > 10, "{opened}");
}

// ---- Simple Mode on the desktop ----

#[test]
fn the_desktop_switches_to_simple_mode_and_back_under_its_own_title_bar() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_own_title_bar(&mut r.e, true);
    assert!(!r.ui.simple, "Studio Mode at first");
    r.ui.hide_palette(&mut r.e, Palette::History);
    r.e.add_layer();
    let (mine, edits) = (r.ui.workspace().clone(), r.e.edits());
    // Window > Workspace > Switch to Simple Mode (the tablet has its own switch)
    let line = |desktop: bool, e: &Editor| {
        let files = menus::FileInfo::default();
        let window = menus::items(8, e, LayoutKind::Desktop, desktop, &files);
        let workspace = window.into_iter().find(|i| i.label == "Workspace").expect("Workspace");
        workspace.sub.into_iter().find(|i| i.action == Some(Action::SimpleMode(true)))
    };
    assert!(line(true, &r.e).is_some_and(|i| i.enabled) && line(false, &r.e).is_none());
    r.ui.act(&mut r.e, &mut r.t, Action::SimpleMode(true));
    // the window can still be moved and closed, its title bar over Simple Mode's controls and canvas
    let title = r.rect(Hit::TitleBar);
    assert_eq!((title.x, title.y, title.h), (0.0, 0.0, layout::TITLE_BAR));
    assert!(r.find(Hit::Act(Action::WindowClose)).is_some_and(|(_, y)| y < title.bottom()));
    let logo = r.rect(Hit::Act(Action::SimpleStart));
    assert!(logo.y >= title.bottom(), "{logo:?}");
    let f = r.frame();
    assert_eq!((f.canvas_y, f.canvas_h), (title.bottom(), 1019.0 - title.bottom()));
    let top = r.rect(Hit::WindowEdge(WindowEdge::North));
    assert_eq!(top.y, 0.0, "resized from the window's edge, not under the title bar");
    // back, without its question once told: the studio's palettes and the picture as they were
    r.ui.simple_switch_asks = false;
    r.click(Hit::Act(Action::SimpleSwitch));
    r.frame();
    assert!(!r.ui.simple);
    assert_eq!((r.ui.workspace(), r.e.edits()), (&mine, edits));
    assert_eq!(r.rect(Hit::TitleBar).h, layout::TITLE_BAR);
}
