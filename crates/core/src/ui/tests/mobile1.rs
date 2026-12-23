//! The phone layout as measured on a phone (1080 x 2156 px between its status and navigation bars,
//! 2.056 px a dp, the interface's unit 2.57 px): its bars, the canvas window, palettes popping up,
//! the work only button, the edit bar's tools and sliders, and the main menu. Places in the phone's
//! pixels from the top of the app's area.

use super::super::dialog::INTERFACE_PAGE;
use super::super::layouts::{DeviceClass, LayoutChoice};
use super::super::mobile::menu::Sheet;
use super::super::mobile::{self, PX, UNIT_DP};
use super::*;

/// The measured phone's window between its bars and its pixels a dp.
const PHONE: (f32, f32, f32) = (1080.0, 2156.0, 2.056);

/// The tablet app on the phone in the phone layout, a canvas of the phone's screen.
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

/// Where `hit` takes presses now, the phone's pixels (x, y, width, height).
fn px_of(r: &mut Rig, hit: Hit) -> [f32; 4] {
    r.frame();
    r.ui.hit_pixels(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown"))
}

fn shows(r: &mut Rig, hit: Hit) -> bool {
    r.frame();
    r.ui.hit_pixels(hit).is_some()
}

/// The middle of where `hit` takes presses, the phone's pixels.
fn middle(r: &mut Rig, hit: Hit) -> (f32, f32) {
    let [x, y, w, h] = px_of(r, hit);
    (x + w / 2.0, y + h / 2.0)
}

/// A finger's press and lift at (x, y) px: on the interface, or on the canvas.
fn finger(r: &mut Rig, path: &[(f32, f32)]) -> bool {
    let mut took = false;
    for (k, (x, y)) in path.iter().enumerate() {
        r.clock += 0.05;
        let phase = match k {
            0 => Phase::Down,
            _ if k + 1 == path.len() => Phase::Up,
            _ => Phase::Move,
        };
        let ev = PointerEvent::new(3, phase, PointerKind::Touch, *x, *y, 1.0, 0.0, r.clock);
        if k == 0 {
            took = r.ui.pointer(&mut r.e, &mut r.t, &ev);
        } else if took {
            r.ui.pointer(&mut r.e, &mut r.t, &ev);
        }
        if !took {
            r.t.handle(&mut r.e, ev);
        }
    }
    took
}

fn tap(r: &mut Rig, hit: Hit) {
    let at = middle(r, hit);
    assert!(finger(r, &[at, at]), "{hit:?} not taken");
}

fn near(got: f32, want: f32, by: f32) -> bool {
    (got - want).abs() <= by
}

#[test]
fn a_phone_gets_the_phone_layout_and_the_list_offers_it_on_every_app() {
    assert_eq!(DeviceClass::Phone.layout(), LayoutKind::Mobile);
    assert_eq!(LayoutChoice::Mobile.label(), "Mobile");
    assert_eq!(LayoutChoice::Mobile.layout(LayoutKind::Tablet), LayoutKind::Mobile);
    assert_eq!(LayoutChoice::showing(LayoutKind::Mobile, LayoutKind::Tablet), LayoutChoice::Mobile);
    assert_eq!(LayoutChoice::showing(LayoutKind::Mobile, LayoutKind::Mobile), LayoutChoice::Automatic);
    // picked in Preferences on the tablet app and on the desktop, at once
    for mut r in [Rig::tablet(1024.0, 640.0), Rig::new(LayoutKind::Desktop)] {
        r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
        r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(INTERFACE_PAGE));
        r.click(Hit::Choice(ChoiceId::Pref(super::super::dialog::PREF_LAYOUT)));
        r.click(Hit::PopupItem(1));
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!((r.ui.work.kind, r.ui.layouts.choice), (LayoutKind::Mobile, LayoutChoice::Mobile));
        assert!(r.ui.work.left.is_empty() && r.ui.work.right.is_empty(), "no docks");
        r.frame();
        assert!(r.ui.hits.iter().any(|(_, h)| *h == Hit::Act(Action::MainMenu)));
    }
}

#[test]
fn the_phone_layouts_unit_is_a_quarter_larger_than_a_dp() {
    let r = phone();
    let (_, _, d) = PHONE;
    // measured: 2.57 px a unit on a 2.056 px a dp screen
    assert!(near(r.ui.density, d * UNIT_DP, 1e-4) && near(r.ui.density, PX, 0.005), "{}", r.ui.density);
    // with Interface Scaling too
    let mut r = phone();
    r.ui.set_scaling(&mut r.e, Scaling::Large);
    assert!(near(r.ui.density, d * UNIT_DP * 4.0 / 3.0, 1e-4));
    // Simple Mode on a phone is laid out in dp
    let mut r = phone();
    r.ui.act(&mut r.e, &mut r.t, Action::SimpleMode(true));
    assert!(near(r.ui.density, d, 1e-4), "{}", r.ui.density);
    r.ui.act(&mut r.e, &mut r.t, Action::SimpleMode(false));
    assert!(near(r.ui.density, d * UNIT_DP, 1e-4));
}

#[test]
fn the_bars_and_the_canvas_window_stand_where_measured() {
    let mut r = phone();
    let by = 1.5;
    // the canvas window inside its lines: x 78-1078, y 1-2000 (86-2085 on the screen)
    let c = r.ui.canvas_rect();
    let d = r.ui.density;
    let [cx, cy, cw, ch] = [c.x * d, c.y * d, c.w * d, c.h * d];
    assert!(
        near(cx, 78.0, by) && near(cy, 1.0, by) && near(cw, 1001.0, by) && near(ch, 2000.0, by),
        "{cx} {cy} {cw} {ch}"
    );
    // the edit bar's buttons' middles: 37.5, 185.5 (the tool in hand), 258, 330 px
    for (hit, want) in [
        (Hit::Act(Action::MainMenu), 37.5),
        (Hit::Act(Action::EditTool(0)), 185.5),
        (Hit::Act(Action::EditTool(1)), 258.0),
        (Hit::Act(Action::EditTool(2)), 330.0),
    ] {
        let (x, y) = middle(&mut r, hit);
        assert!(near(y, want, 2.5) && near(x, 38.5, 2.0), "{hit:?} at {x} {y}");
    }
    // the sliders' tracks: 473-1146 and 1294-1967 px
    let [_, y, _, h] = px_of(&mut r, Hit::Slider(SliderId::BrushSize));
    assert!(near(y, 473.0, 2.0) && near(y + h, 1146.0, 2.0), "{y} {h}");
    let [_, y, _, h] = px_of(&mut r, Hit::Slider(SliderId::Opacity));
    assert!(near(y, 1294.0, 2.0) && near(y + h, 1967.0, 2.0), "{y} {h}");
    // the palette bar's buttons 72 px apart from 113 px, level with its middle (2040 px); the
    // command bar's under them (2117 px)
    for i in 0..8u8 {
        let (x, y) = middle(&mut r, Hit::Act(Action::BarPalette(i)));
        assert!(near(x, 113.0 + 72.0 * f32::from(i), by) && near(y, 2040.0, by), "{i}: {x} {y}");
    }
    let (x, y) = middle(&mut r, Hit::Act(Action::Copy));
    assert!(near(x, 545.0, by) && near(y, 2117.5, by), "{x} {y}");
    let (x, _) = middle(&mut r, Hit::Act(Action::Cut));
    assert!(near(x, 617.0, by), "{x}");
    // the main colour's disc in the edit bar's column level with the palette bar
    let [x, y, w, h] = px_of(&mut r, Hit::MainColour);
    assert!(near(x + w / 2.0, 37.5, by) && near(y + h / 2.0, 2047.5, by) && near(w, 52.0, by), "{x} {y} {w} {h}");
    // the work only button at the canvas window's top right
    let [x, y, w, h] = px_of(&mut r, Hit::Act(Action::WorkOnly));
    assert!(near(x, 1013.0, by) && near(y, 11.0, by) && near(w, 55.0, by) && near(h, 57.0, by), "{x} {y} {w} {h}");
}

#[test]
fn a_palette_pops_up_over_the_canvas_and_goes_with_its_button_or_another() {
    let mut r = phone();
    assert_eq!(r.ui.mobile.open, None);
    tap(&mut r, Hit::Act(Action::BarPalette(1)));
    assert_eq!(r.ui.mobile.open, Some(1));
    // 769 px tall over the palette bar, from the edit bar to the right edge: its strip's pin at the
    // right, the layer palette under the strip
    let f = mobile::frame_of(&r.ui);
    let d = r.ui.density;
    assert!(near(f.popup.y * d, 1231.0, 1.5) && near(f.popup.h * d, 769.0, 1.0), "{:?}", f.popup);
    assert!(near(f.popup.x * d, 78.0, 1.0) && near(f.popup.right() * d, 1079.0, 1.0));
    let [x, ..] = px_of(&mut r, Hit::Act(Action::PinPalette));
    assert!(x > 950.0, "{x}");
    assert!(r.ui.hits.iter().any(|(_, h)| matches!(h, Hit::LayerRow(_))), "the layer palette's rows");
    // a row 119 px apart (116 px and its line)
    assert!(near(r.ui.work.metrics().layer_row * d, 119.0, 0.5));
    // again: put away
    tap(&mut r, Hit::Act(Action::BarPalette(1)));
    assert_eq!(r.ui.mobile.open, None);
    r.frame();
    assert!(!r.ui.hits.iter().any(|(_, h)| matches!(h, Hit::LayerRow(_))));
    // another's button: that one instead
    tap(&mut r, Hit::Act(Action::BarPalette(1)));
    tap(&mut r, Hit::Act(Action::BarPalette(3)));
    assert_eq!(r.ui.mobile.open, Some(3));
    // Quick Access and the first material palette too, each with its menu as a sheet
    for (i, part) in [(0, Hit::Field(FieldId::QuickSearch)), (7, Hit::Field(FieldId::MaterialSearch(0)))] {
        tap(&mut r, Hit::Act(Action::BarPalette(i)));
        assert_eq!((r.ui.mobile.open, r.ui.dialog.is_none()), (Some(i), true));
        let [x, y, w, h] = px_of(&mut r, part);
        assert!(x >= 78.0 && x + w <= 1080.0 && y > 1200.0 && y + h < 2156.0 - 155.0, "{part:?} in the palette: {y}");
        let menu = r.ui.hits.iter().find_map(|(_, h)| match h {
            Hit::MenuTitle(m) => Some(*m),
            _ => None,
        });
        tap(&mut r, Hit::MenuTitle(menu.expect("its menu mark")));
        assert!(r.ui.mobile.menu.as_ref().is_some_and(|s| s.menu == menu), "its lines as a sheet");
        tap(&mut r, Hit::Act(Action::MainMenu));
        assert!(r.ui.mobile.menu.is_none());
    }
}

#[test]
fn a_finger_scrolls_the_material_list_and_held_on_a_material_drags_it_to_the_canvas() {
    let mut r = phone();
    let layers = r.e.document().layers.len();
    tap(&mut r, Hit::Act(Action::BarPalette(7)));
    r.frame();
    let item = |r: &Rig| {
        let d = r.ui.density;
        let found = r.ui.hits.iter().find(|(_, h)| matches!(h, Hit::MatItem(..)));
        found.map(|(b, _)| ((b.x + b.w / 2.0) * d, (b.y + b.h / 2.0) * d)).expect("a material")
    };
    let send = |r: &mut Rig, phase: Phase, (x, y): (f32, f32), after: f64| {
        r.clock += after;
        let ev = PointerEvent::new(4, phase, PointerKind::Touch, x, y, 1.0, 0.0, r.clock);
        r.ui.pointer(&mut r.e, &mut r.t, &ev)
    };
    // moved at once: the list scrolls under the finger
    let (x, y) = item(&r);
    send(&mut r, Phase::Down, (x, y), 1.0);
    for k in 1..=4 {
        send(&mut r, Phase::Move, (x, y - 25.0 * k as f32), 0.05);
    }
    assert!(r.ui.materials.drag.is_none());
    send(&mut r, Phase::Up, (x, y - 100.0), 0.05);
    let top = r.ui.scroll.get(&ScrollId::MaterialList(0)).copied().unwrap_or(0.0);
    assert!((top * r.ui.density - 100.0).abs() < 2.0, "{top}");
    // held first: it follows the finger, and let go over the canvas it is put there
    r.frame();
    let at = item(&r);
    send(&mut r, Phase::Down, at, 1.0);
    send(&mut r, Phase::Move, (at.0, at.1 - 40.0), 0.6);
    assert!(r.ui.materials.drag.is_some(), "the material follows");
    send(&mut r, Phase::Move, (560.0, 500.0), 0.05);
    r.frame();
    send(&mut r, Phase::Up, (560.0, 500.0), 0.05);
    assert!(r.ui.materials.drag.is_none());
    assert_eq!(r.e.document().layers.len(), layers + 1, "a layer of it");
}

#[test]
fn an_unpinned_palette_goes_when_the_canvas_is_pressed_and_a_pinned_one_stays() {
    let mut r = phone();
    tap(&mut r, Hit::Act(Action::BarPalette(1)));
    // a press on the canvas above the palette
    assert!(!finger(&mut r, &[(500.0, 300.0), (500.0, 300.0)]));
    assert_eq!(r.ui.mobile.open, None);
    tap(&mut r, Hit::Act(Action::BarPalette(1)));
    tap(&mut r, Hit::Act(Action::PinPalette));
    assert!(r.ui.mobile.pinned);
    assert!(!finger(&mut r, &[(500.0, 300.0), (500.0, 300.0)]));
    assert_eq!(r.ui.mobile.open, Some(1));
    // a press on the palette is the palette's
    assert!(finger(&mut r, &[(500.0, 1500.0), (500.0, 1500.0)]));
}

#[test]
fn the_work_only_button_hides_the_bars_and_brings_them_back() {
    let mut r = phone();
    let before = r.ui.canvas_rect();
    tap(&mut r, Hit::Act(Action::BarPalette(4)));
    tap(&mut r, Hit::Act(Action::WorkOnly));
    assert!(r.ui.mobile.work_only && r.ui.mobile.open.is_none());
    assert_eq!(r.ui.canvas_rect(), r.ui.area);
    assert!(!shows(&mut r, Hit::Act(Action::MainMenu)) && !shows(&mut r, Hit::Act(Action::BarPalette(1))));
    // the button stays, at the screen's top right now
    let [x, y, ..] = px_of(&mut r, Hit::Act(Action::WorkOnly));
    assert!(near(x, 1080.0 - 11.0 - 55.0, 1.5) && near(y, 10.0, 1.5), "{x} {y}");
    tap(&mut r, Hit::Act(Action::WorkOnly));
    assert_eq!(r.ui.canvas_rect(), before);
    assert!(shows(&mut r, Hit::Act(Action::MainMenu)));
}

#[test]
fn the_edit_bar_takes_its_tools_and_its_switch_trades_the_tool_for_the_eraser() {
    let mut r = phone();
    let first = r.ui.slot;
    let named = |i: u8| palettes::SLOTS.get(usize::from(i)).map(|s| s.name);
    // the first tool is the one in hand; the other two as shipped
    let tools = mobile::edit_tools(&r.ui);
    assert_eq!(tools[0], first);
    assert_eq!(
        tools[1..].iter().map(|s| named(*s)).collect::<Vec<_>>(),
        vec![Some("Selection area"), Some("Operation")]
    );
    tap(&mut r, Hit::Act(Action::EditTool(1)));
    assert_eq!(named(r.ui.slot), Some("Selection area"));
    // the first tool stays while one of the two is in hand
    assert_eq!(mobile::edit_tools(&r.ui)[0], first);
    tap(&mut r, Hit::Act(Action::EditTool(0)));
    assert_eq!(r.ui.slot, first);
    tap(&mut r, Hit::Act(Action::ToolSwitch));
    assert_eq!(named(r.ui.slot), Some("Eraser"));
    assert_eq!(mobile::edit_tools(&r.ui)[0], first, "the eraser the switch took leaves the first tool");
    tap(&mut r, Hit::Act(Action::ToolSwitch));
    assert_eq!(r.ui.slot, first);
    // another tool taken (here by its key) takes the first place
    r.ui.take_slot(&mut r.e, &mut r.t, palettes::slot_of_tool("Brush"));
    r.frame();
    assert_eq!(named(mobile::edit_tools(&r.ui)[0]), Some("Brush"));
}

#[test]
fn the_edit_bars_sliders_set_the_brush_size_and_the_opacity() {
    let mut r = phone();
    let [x, y, w, h] = px_of(&mut r, Hit::Slider(SliderId::Opacity));
    let mx = x + w / 2.0;
    finger(&mut r, &[(mx, y + h * 0.9), (mx, y + h * 0.7), (mx, y + h * 0.5), (mx, y + h * 0.5)]);
    assert!(near(r.e.settings().ink.opacity, 50.0, 1.0), "{}", r.e.settings().ink.opacity);
    let size = r.e.settings().size_px();
    let [x, y, w, h] = px_of(&mut r, Hit::Slider(SliderId::BrushSize));
    let mx = x + w / 2.0;
    finger(&mut r, &[(mx, y + h * 0.5), (mx, y + h * 0.3), (mx, y + h * 0.1), (mx, y + h * 0.1)]);
    assert!(r.e.settings().size_px() > size * 2.0, "{} from {size}", r.e.settings().size_px());
}

#[test]
fn the_main_menu_fills_the_screen_and_opens_its_lines_and_runs_their_commands() {
    let mut r = phone();
    tap(&mut r, Hit::Act(Action::MainMenu));
    assert_eq!(r.ui.mobile.menu, Some(Sheet::main()));
    // rows 77 px tall, 27 px in, 103 px apart, 51 px between groups, the first 183 px down
    let [x, y, w, h] = px_of(&mut r, Hit::Act(Action::MainMenuRow(0)));
    assert!(near(x, 27.0, 1.0) && near(y, 183.0, 1.5) && near(w, 1026.0, 1.5) && near(h, 77.0, 1.0), "{x} {y} {w} {h}");
    let [_, y1, ..] = px_of(&mut r, Hit::Act(Action::MainMenuRow(1)));
    let [_, y3, ..] = px_of(&mut r, Hit::Act(Action::MainMenuRow(3)));
    assert!(near(y1, 286.0, 1.5) && near(y3, 414.0, 1.5), "{y1} {y3}");
    // the top list's lines: no Window; Story after Edit (ours: the measured grade has no Story)
    let (items, ..) = mobile::menu::shown(&r.ui, &r.e, &Sheet::main());
    let names: Vec<&str> = items.iter().filter(|i| !i.separator).map(|i| i.label.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "Return to Home",
            "Switch to Simple Mode",
            "App Settings",
            "File",
            "Edit",
            "Story",
            "Animation",
            "Layer",
            "Select",
            "View",
            "Filter",
            "Help"
        ]
    );
    // the canvas under it takes nothing
    assert!(finger(&mut r, &[(500.0, 1500.0), (500.0, 1500.0)]));
    // File opens in its place, its title File and a way back
    tap(&mut r, Hit::Act(Action::MainMenuRow(4)));
    assert_eq!(r.ui.mobile.menu, Some(Sheet { menu: None, path: vec![4] }));
    let (_, _, title, parent) = mobile::menu::shown(&r.ui, &r.e, &Sheet { menu: None, path: vec![4] });
    assert_eq!((title.as_str(), parent.as_deref()), ("File", Some("Menu")));
    tap(&mut r, Hit::Act(Action::MainMenuBack));
    assert_eq!(r.ui.mobile.menu, Some(Sheet::main()));
    // a command: the menu shuts at once and it runs (Edit › Undo after a step)
    tap(&mut r, Hit::Act(Action::MainMenu));
    r.e.add_layer();
    let layers = r.e.document().layers.len();
    tap(&mut r, Hit::Act(Action::MainMenu));
    tap(&mut r, Hit::Act(Action::MainMenuRow(5)));
    let (items, ..) = mobile::menu::shown(&r.ui, &r.e, &Sheet { menu: None, path: vec![5] });
    let undo = items.iter().position(|i| i.action == Some(Action::Cmd(crate::commands::Command::Undo))).expect("Undo");
    tap(&mut r, Hit::Act(Action::MainMenuRow(undo as u8)));
    assert_eq!(r.ui.mobile.menu, None);
    assert_eq!(r.e.document().layers.len(), layers - 1);
    // the close button
    tap(&mut r, Hit::Act(Action::MainMenu));
    let [x, ..] = px_of(&mut r, Hit::Act(Action::MainMenu));
    assert!(x > 900.0, "the close button at the title row's right: {x}");
    tap(&mut r, Hit::Act(Action::MainMenu));
    assert_eq!(r.ui.mobile.menu, None);
}

#[test]
fn the_edge_keyboard_keeps_its_size_in_dp_on_the_phone() {
    let r = phone();
    let k = r.ui.edge_scale();
    let b = r.ui.edge.button(r.ui.edge_area().scaled(1.0 / k)).scaled(k);
    // measured: its button 103 px across (50 dp)
    assert!(near(b.w * r.ui.density, 50.0 * PHONE.2, 0.5), "{}", b.w * r.ui.density);
    // three quarters down the area (measured on the phone: 1616.5 px of 2155), half past its right edge
    assert!(near((b.y + b.h / 2.0) * r.ui.density, 0.75 * PHONE.1, 2.0));
}

#[test]
fn the_phone_layout_has_the_navigation_bar_under_it_and_the_others_dont() {
    let mut r = phone();
    assert!(r.frame().navigation_bar);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Tablet));
    assert!(!r.frame().navigation_bar);
    // nor any floating mode switch on the phone layout (measured: off)
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    assert!(!shows(&mut r, Hit::Act(Action::SimpleMode(true))));
}

#[test]
fn reset_display_fits_the_canvas_ten_pixels_in_on_the_phone() {
    let mut r = phone();
    r.e.reset_display();
    // measured: the paper 9 and 10 px under and over the canvas window's top and foot
    let top = r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(0.0, 0.0));
    let foot = r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(0.0, 2340.0));
    assert!(near(top.y, 1.0 + 10.0, 1.0) && near(foot.y, 2001.0 - 10.0, 1.0), "{} {}", top.y, foot.y);
}

#[test]
fn a_new_canvas_fills_the_canvas_windows_width_on_the_phone() {
    let mut r = phone();
    let doc = Document::new(1080, 2340, 72);
    r.ui.add_doc(&mut r.e, doc, "Tall", false, None, FileKind::Project);
    // measured: 986 px across in the 1001 px window, from 86 px (7.5 px either side)
    let left = r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(0.0, 0.0));
    let right = r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(1080.0, 0.0));
    assert!(near(left.x, 78.0 + 7.5, 0.6) && near(right.x - left.x, 986.0, 1.0), "{} {}", left.x, right.x);
    // a wide one too, in the canvas window's middle
    let wide = Document::new(2000, 500, 72);
    r.ui.add_doc(&mut r.e, wide, "Wide", false, None, FileKind::Project);
    let left = r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(0.0, 0.0));
    let foot = r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(0.0, 500.0));
    assert!(near(left.x, 78.0 + 7.5, 0.6) && near((left.y + foot.y) / 2.0, 1.0 + 1000.0, 1.0), "{left:?} {foot:?}");
    // Reset Display fits it whole again, 10 px clear
    r.e.reset_display();
    let left = r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(0.0, 0.0));
    assert!(near(left.x, 78.0 + 10.0, 0.6), "{}", left.x);
}
