//! The phone layout's menus as sheets (measured on a phone, 2.57 px a unit): a palette's menu from the
//! screen's top down to the palette, its rows without pictures; the canvas's menu over the whole
//! screen; the main menu's commands' quick access marks; the system's back going up a list.

use super::super::mobile::menu::{self, Sheet};
use super::*;
use crate::modkeys::{self, Process};

const PHONE: (f32, f32, f32) = (1080.0, 2156.0, 2.056);

fn phone() -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(1080, 2340, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    let (w, h, d) = PHONE;
    r.ui.set_window(&mut r.e, w, h, d, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.frame();
    r
}

fn px_of(r: &mut Rig, hit: Hit) -> [f32; 4] {
    r.frame();
    r.ui.hit_pixels(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown"))
}

/// A press and lift at (x, y) px by `kind` with `buttons` held.
fn press(r: &mut Rig, (x, y): (f32, f32), kind: PointerKind, buttons: u32) -> bool {
    r.t.buttons = buttons;
    let mut took = false;
    for phase in [Phase::Down, Phase::Up] {
        r.clock += 0.05;
        let ev = PointerEvent::new(5, phase, kind, x, y, 1.0, 0.0, r.clock);
        if phase == Phase::Down {
            took = r.ui.pointer(&mut r.e, &mut r.t, &ev);
        } else if took {
            r.ui.pointer(&mut r.e, &mut r.t, &ev);
        }
        if !took {
            r.t.handle(&mut r.e, ev);
            r.ui.canvas_menu_from(&mut r.t);
        }
    }
    r.t.buttons = 0;
    took
}

fn tap(r: &mut Rig, hit: Hit) {
    let [x, y, w, h] = px_of(r, hit);
    assert!(press(r, (x + w / 2.0, y + h / 2.0), PointerKind::Touch, 0), "{hit:?} not taken");
}

fn near(got: f32, want: f32, by: f32) -> bool {
    (got - want).abs() <= by
}

/// The first line of the sheet shown that runs a command.
fn first_command(r: &Rig) -> u8 {
    let sheet = r.ui.mobile.menu.clone().expect("a sheet");
    let (items, ..) = menu::shown(&r.ui, &r.e, &sheet);
    items.iter().position(|i| !i.separator && i.enabled && i.sub.is_empty() && i.action.is_some()).expect("a command")
        as u8
}

#[test]
fn a_palettes_menu_fills_the_screen_from_the_top_down_to_the_palette_in_the_menus_form() {
    let mut r = phone();
    tap(&mut r, Hit::Act(Action::BarPalette(1)));
    tap(&mut r, Hit::MenuTitle(LAYER_MENU));
    assert_eq!(r.ui.mobile.menu, Some(Sheet::of(LAYER_MENU)));
    assert!(r.ui.menu.is_none() && r.ui.mobile.open == Some(1), "no dropdown, the palette stays");
    let d = r.ui.density;
    // measured: its title row from the screen's top, the first row 27 px under it (104 px), the
    // sheet down to the palette's top (1232 px)
    let sheet = Sheet::of(LAYER_MENU);
    let (head, body) = menu::panel(&r.ui, &sheet);
    assert!(near(head.y * d, 0.0, 0.5) && near(head.h * d, 77.0, 0.5), "{head:?}");
    assert!(near(body.bottom() * d, 1232.0, 1.5), "{body:?}");
    let first = r.ui.hits.iter().find_map(|(_, h)| match h {
        Hit::Act(Action::MainMenuRow(i)) => Some(*i),
        _ => None,
    });
    let [x, y, _, h] = px_of(&mut r, Hit::Act(Action::MainMenuRow(first.expect("a row"))));
    assert!(near(x, 27.0, 1.0) && near(y, 104.0, 1.5) && near(h, 77.0, 1.0), "{x} {y} {h}");
    // the palette under it still shows and works
    assert!(r.ui.hit_pixels(Hit::Act(Action::PinPalette)).is_some());
    // a command runs and the sheet goes, the palette staying
    let i = first_command(&r);
    tap(&mut r, Hit::Act(Action::MainMenuRow(i)));
    assert_eq!((r.ui.mobile.menu.clone(), r.ui.mobile.open), (None, Some(1)));
    // its close button
    tap(&mut r, Hit::MenuTitle(LAYER_MENU));
    let [x, y, ..] = px_of(&mut r, Hit::Act(Action::MainMenu));
    assert!(x > 900.0 && y < 77.0, "{x} {y}");
    tap(&mut r, Hit::Act(Action::MainMenu));
    assert_eq!(r.ui.mobile.menu, None);
    // the tablet layout keeps its dropdown
    let mut t = Rig::tablet(1280.0, 800.0);
    t.ui.toggle_menu(LAYER_MENU, R::new(10.0, 10.0, 10.0, 10.0));
    assert_eq!((t.ui.menu.map(|m| m.menu), t.ui.mobile.menu.clone()), (Some(LAYER_MENU), None));
}

#[test]
fn a_palettes_menu_has_no_pictures_or_quick_access_marks_and_the_main_menus_commands_have_both() {
    let mut r = phone();
    let glyphs_in = |r: &mut Rig, row: [f32; 4]| -> usize {
        let f = r.frame();
        let z = r.ui.zoom();
        let d = r.ui.density;
        // (the frame's shapes are in the app's units: the interface's times the zoom)
        f.shapes
            .iter()
            .filter(|s| match s {
                Shape::Glyph { x, y, w, h, .. } => {
                    let (cx, cy) = ((x + w / 2.0) / z * d, (y + h / 2.0) / z * d);
                    // (right of the edit bar's icons under the sheet)
                    cx > 80.0 && cx < row[0] + row[2] && cy > row[1] && cy < row[1] + row[3]
                }
                _ => false,
            })
            .count()
    };
    tap(&mut r, Hit::Act(Action::BarPalette(1)));
    tap(&mut r, Hit::MenuTitle(LAYER_MENU));
    let i = first_command(&r);
    let row = px_of(&mut r, Hit::Act(Action::MainMenuRow(i)));
    assert_eq!(glyphs_in(&mut r, row), 0, "words alone");
    // the main menu's command: its picture, then the quick access mark at the right (Quick Access
    // isn't built: it says so)
    tap(&mut r, Hit::Act(Action::MainMenu));
    tap(&mut r, Hit::Act(Action::MainMenu));
    assert_eq!(r.ui.mobile.menu, Some(Sheet::main()));
    let row = px_of(&mut r, Hit::Act(Action::MainMenuRow(1)));
    assert_eq!(glyphs_in(&mut r, row), 2);
    let [x, y, w, h] = px_of(&mut r, Hit::Act(Action::NotYet));
    let (mx, my) = (x + w / 2.0, y + h / 2.0);
    assert!(near(mx, 1053.0 - 36.0, 2.0) && near(my, row[1] + row[3] / 2.0, 1.0), "{mx} {my}");
    // a submenu's row has its chevron, no mark
    let file = px_of(&mut r, Hit::Act(Action::MainMenuRow(4)));
    assert!(!r.ui.hits.iter().any(|(b, h)| *h == Hit::Act(Action::NotYet)
        && (b.y + b.h / 2.0) * r.ui.density > file[1]
        && (b.y + b.h / 2.0) * r.ui.density < file[1] + file[3]));
    // (the last drawn: the command bar's back arrow, also not built, lies under the sheet)
    let mark = r.ui.hits.iter().rev().find(|(_, h)| *h == Hit::Act(Action::NotYet)).map(|(b, _)| *b);
    let mark = mark.expect("a mark");
    let d = r.ui.density;
    press(&mut r, ((mark.x + mark.w / 2.0) * d, (mark.y + mark.h / 2.0) * d), PointerKind::Touch, 0);
    assert_eq!(r.ui.dialog, Some(Dialog::Message(NOT_YET.to_owned())));
}

#[test]
fn the_canvas_menu_opens_as_a_sheet_over_the_whole_screen_on_the_phone() {
    let mut r = phone();
    let mut p = r.e.prefs().clone();
    p.modifier_keys.replace(None, modkeys::RIGHT_CLICK, &[Process::ShowMenu]);
    r.e.set_prefs(p);
    assert!(!press(&mut r, (500.0, 900.0), PointerKind::Mouse, modkeys::RIGHT_CLICK));
    assert_eq!(r.ui.mobile.menu, Some(Sheet::of(CANVAS_MENU)));
    assert!(r.ui.menu.is_none());
    let (head, body) = menu::panel(&r.ui, &Sheet::of(CANVAS_MENU));
    assert_eq!((head.y, body.bottom()), (r.ui.area.y, r.ui.area.bottom()));
    // the tablet layout's stays a menu at the press
    let mut t = Rig::tablet(1280.0, 800.0);
    t.e.set_prefs(r.e.prefs().clone());
    t.t.buttons = modkeys::RIGHT_CLICK;
    t.click_at(600.0, 400.0);
    t.t.buttons = 0;
    assert_eq!((t.ui.menu.map(|m| m.menu), t.ui.mobile.menu.clone()), (Some(CANVAS_MENU), None));
}

#[test]
fn the_systems_back_goes_up_a_list_then_shuts_the_sheet() {
    let mut r = phone();
    tap(&mut r, Hit::Act(Action::MainMenu));
    tap(&mut r, Hit::Act(Action::MainMenuRow(4)));
    assert_eq!(r.ui.mobile.menu.as_ref().map(|s| s.path.len()), Some(1));
    assert!(r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false));
    assert_eq!(r.ui.mobile.menu, Some(Sheet::main()));
    assert!(r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false));
    assert_eq!(r.ui.mobile.menu, None);
}

/// Measured on the phone beside ours (12-17): the light interface, the layer rows, Save lit.
#[test]
fn a_phone_starts_in_the_light_interface_a_tablet_in_the_dark_and_a_kept_one_wins() {
    let facts = |w: u32, h: u32, dpi: f32| super::super::layouts::DeviceFacts {
        width: w,
        height: h,
        dpi_x: dpi,
        dpi_y: dpi,
        ..Default::default()
    };
    let dir = std::env::temp_dir().join(format!("craftpaint-mobile2-theme-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    let start = |d: super::super::layouts::DeviceFacts| {
        let s = crate::Session::for_app(LayoutKind::Tablet, false);
        s.set_device(d);
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        s
    };
    let s = start(facts(1080, 2340, 420.0));
    assert_eq!(s.with_ui(|ui, _, _| (ui.theme(), ui.work.kind)), (ThemeKind::Light, LayoutKind::Mobile));
    // the dark one chosen there comes back
    s.with_ui(|ui, e, t| ui.act(e, t, Action::Theme(ThemeKind::Dark)));
    s.keep_settings();
    assert_eq!(start(facts(1080, 2340, 420.0)).with_ui(|ui, _, _| ui.theme()), ThemeKind::Dark);
    let _ = std::fs::remove_dir_all(&dir);
    // a tablet, nothing kept: dark
    let t = crate::Session::for_app(LayoutKind::Tablet, false);
    t.set_device(facts(1600, 2560, 343.0));
    assert_eq!(t.with_ui(|ui, _, _| ui.theme()), ThemeKind::Dark);
}

#[test]
fn the_layer_rows_are_116_px_with_their_line_whatever_the_canvas_and_save_is_lit_on_a_new_canvas() {
    // Save lit with nothing changed (measured)
    let mut r = phone();
    assert!(!r.ui.unsaved(&r.e));
    r.frame();
    assert!(r.ui.hit_pixels(Hit::Act(Action::Save)).is_some());
    for size in [(1080, 2340), (1080, 1080)] {
        let mut r = phone();
        r.ui.add_doc(&mut r.e, Document::new(size.0, size.1, 72), "Rows", false, None, FileKind::Project);
        r.e.add_layer();
        tap(&mut r, Hit::Act(Action::BarPalette(1)));
        r.frame();
        let d = r.ui.density;
        let mut ys: Vec<f32> =
            r.ui.hits.iter().filter_map(|(b, h)| matches!(h, Hit::LayerRow(_)).then_some(b.y * d)).collect();
        ys.sort_by(f32::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        assert!(ys.len() >= 2, "{size:?}: {ys:?}");
        for w in ys.windows(2) {
            assert!(near(w[1] - w[0], 119.0, 1.5), "{size:?}: {ys:?}");
        }
    }
}

#[test]
fn a_canvas_with_a_timeline_gets_the_timeline_palettes_button_at_the_palette_bars_end() {
    let mut r = phone();
    r.frame();
    assert!(r.ui.hit_pixels(Hit::Act(Action::BarPalette(8))).is_none(), "none as shipped");
    assert!(r.e.new_timeline("Timeline 1", 24, 24, 1, 1, 6));
    let [x, y, w, h] = px_of(&mut r, Hit::Act(Action::BarPalette(8)));
    assert!(near(x + w / 2.0, 113.0 + 8.0 * 72.0, 1.5) && near(y + h / 2.0, 2040.0, 1.5), "{x} {y}");
    tap(&mut r, Hit::Act(Action::BarPalette(8)));
    assert_eq!(r.ui.mobile.open, Some(8));
    r.frame();
    assert!(r.ui.hits.iter().any(|(_, h)| *h == Hit::TimelineRuler), "the timeline popped up");
}
