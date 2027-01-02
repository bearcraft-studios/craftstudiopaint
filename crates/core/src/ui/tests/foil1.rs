//! Layer › New Layer › Share › Foil layer: the menu's third level, the window and its picture, the layer
//! it makes and changes, and what becomes of the layer in files, exports and merges.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::LayerKind;
use craftstudiopaint_engine::foil::{self as metal, Finish};
use craftstudiopaint_engine::selection::Selection;

use super::super::foil::{self, FoilDialog};
use super::super::images::FOIL_PREVIEW;
use super::*;

const LAYER: u8 = 4;

fn act(r: &mut Rig, a: Action) {
    r.ui.act(&mut r.e, &mut r.t, a);
}

fn phone() -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(1600, 1200, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    r.ui.set_window(&mut r.e, 1080.0, 2156.0, 2.056, [0.0; 4]);
    act(&mut r, Action::Layout(LayoutKind::Mobile));
    r.frame();
    r
}

/// A press at (`x`, `y`) units, on a phone in its screen's pixels.
fn ev(r: &mut Rig, phase: Phase, x: f32, y: f32) {
    r.clock += 0.01;
    let k = if r.ui.on_phone() { r.ui.density } else { 1.0 };
    let ev = PointerEvent::new(1, phase, PointerKind::Mouse, x * k, y * k, 1.0, 0.0, r.clock);
    assert!(r.ui.pointer(&mut r.e, &mut r.t, &ev), "the interface's");
}

fn click(r: &mut Rig, hit: Hit) {
    let b = r.rect(hit);
    let (x, y) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    ev(r, Phase::Down, x, y);
    ev(r, Phase::Up, x, y);
}

fn drag(r: &mut Rig, from: (f32, f32), to: (f32, f32)) {
    ev(r, Phase::Down, from.0, from.1);
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        ev(r, Phase::Move, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
    }
    ev(r, Phase::Up, to.0, to.1);
}

fn rigs() -> [Rig; 3] {
    [Rig::new(LayoutKind::Desktop), Rig::tablet(1280.0, 800.0), phone()]
}

/// The left half of the canvas selected (its middle column too).
fn select_half(r: &mut Rig) {
    let (w, h) = r.e.canvas_size();
    let cover = (0..w * h).map(|i| if i % w < w / 2 { 255 } else { 0 }).collect();
    r.e.set_selection_for_test(Selection::from_cover(w, h, cover).unwrap());
    assert!(r.e.selection().is_some());
}

fn window(r: &Rig) -> FoilDialog {
    match &r.ui.dialog {
        Some(Dialog::Foil(d)) => d.clone(),
        other => panic!("{other:?}"),
    }
}

/// Opened, its picture made.
fn open(r: &mut Rig) {
    act(r, Action::FoilLayer);
    r.frame();
    settled(r);
}

fn settled(r: &mut Rig) {
    for _ in 0..2000 {
        if r.ui.foil_ready() {
            r.frame();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        tick(r, 0.04);
    }
    panic!("the foil's picture was never made");
}

fn tick(r: &mut Rig, dt: f64) {
    r.clock += dt;
    r.ui.set_clock(r.clock);
    r.frame();
}

/// The window's picture as the app gets it.
fn shown(r: &mut Rig) -> super::super::images::UiImage {
    r.frame();
    r.ui.images.get(FOIL_PREVIEW, &r.e).expect("a picture")
}

/// The line called `label` of `items`.
fn line(items: &[menus::Item], label: &str) -> u8 {
    items.iter().position(|i| i.label == label).unwrap_or_else(|| panic!("no {label}")) as u8
}

#[test]
fn the_menu_opens_it_three_levels_down() {
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1280.0, 800.0)] {
        let items = build::menu_items(&r.ui, &r.e, LAYER);
        let new = line(&items, "New Layer");
        let share = line(&items[new as usize].sub, "Share");
        let shapes = line(&items[new as usize].sub, "3D primitive");
        assert_eq!(items[new as usize].sub[share as usize].sub.len(), 1);
        click(&mut r, Hit::MenuTitle(LAYER));
        click(&mut r, Hit::MenuItem(new, None));
        // pressed, its own submenu opens beside it, and the other's in its place
        click(&mut r, Hit::MenuItem(new, Some(shapes)));
        let ball = r.rect(Hit::MenuDeep(new, shapes, 0));
        assert!(r.find(Hit::MenuDeep(new, shapes, 1)).is_some());
        click(&mut r, Hit::MenuItem(new, Some(share)));
        assert!(r.find(Hit::MenuDeep(new, shapes, 0)).is_none());
        let (parent, own) = (r.rect(Hit::MenuItem(new, Some(share))), r.rect(Hit::MenuDeep(new, share, 0)));
        assert!(own.x > parent.right() - 8.0 || own.right() < parent.x + 8.0, "beside it: {own:?} {parent:?}");
        assert!((own.y - parent.y).abs() < 8.0 && ball.y < own.y);
        click(&mut r, Hit::MenuDeep(new, share, 0));
        assert!(r.ui.menu.is_none());
        assert_eq!(r.ui.dialog, Some(Dialog::Message(foil::SELECT_FIRST.to_owned())), "nothing is selected");
        // a 3D shape's line works too (its submenu never opened before)
        act(&mut r, Action::DialogOk);
        click(&mut r, Hit::MenuTitle(LAYER));
        click(&mut r, Hit::MenuItem(new, None));
        click(&mut r, Hit::MenuItem(new, Some(shapes)));
        click(&mut r, Hit::MenuDeep(new, shapes, 0));
        assert!(r.e.document().all().iter().any(|l| l.kind == LayerKind::Model3D));
    }
}

#[test]
fn a_mouse_over_a_line_opens_its_submenus_submenu() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let items = build::menu_items(&r.ui, &r.e, LAYER);
    let new = line(&items, "New Layer");
    let share = line(&items[new as usize].sub, "Share");
    click(&mut r, Hit::MenuTitle(LAYER));
    let over = |r: &mut Rig, hit: Hit| {
        let (x, y) = r.find(hit).unwrap_or_else(|| panic!("{hit:?}"));
        r.ui.hover(&mut r.e, x, y);
        r.frame();
    };
    over(&mut r, Hit::MenuItem(new, None));
    over(&mut r, Hit::MenuItem(new, Some(share)));
    over(&mut r, Hit::MenuDeep(new, share, 0));
    assert!(r.find(Hit::MenuDeep(new, share, 0)).is_some(), "it stays while the mouse is on it");
    over(&mut r, Hit::MenuItem(new, Some(0)));
    assert!(r.find(Hit::MenuDeep(new, share, 0)).is_none(), "and goes with its line");
}

/// The command's key among the command bar's buttons.
const KEY: &str = "newFoilLayer";

#[test]
fn a_phones_menu_goes_down_to_it_with_its_own_picture_and_its_quick_access_mark() {
    let mut r = phone();
    select_half(&mut r);
    act(&mut r, Action::MainMenu);
    for label in ["Layer", "New Layer", "Share"] {
        let sheet = r.ui.mobile.menu.clone().expect("the menu");
        let (items, ..) = super::super::mobile::menu::shown(&r.ui, &r.e, &sheet);
        act(&mut r, Action::MainMenuRow(line(&items, label)));
    }
    let shapes = r.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: Icon::NewFoilLayer, .. })), "its picture");
    let mark = Hit::Act(Action::Quick(super::super::quick_access::QuickAction::AddKey(KEY)));
    assert!(r.find(mark).is_some(), "its mark puts it in Quick Access");
    act(&mut r, Action::MainMenuRow(0));
    assert!(r.ui.mobile.menu.is_none());
    window(&r);
}

#[test]
fn the_command_bar_and_quick_accesss_search_have_it() {
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1280.0, 800.0)] {
        select_half(&mut r);
        if !r.ui.work.shows(Palette::QuickAccess) {
            act(&mut r, Action::TogglePalette(Palette::QuickAccess));
        }
        let glyph = |r: &mut Rig| {
            let shapes = r.frame().shapes;
            shapes.iter().filter(|s| matches!(s, Shape::Glyph { icon: Icon::NewFoilLayer, .. })).count()
        };
        assert_eq!(glyph(&mut r), 0, "on neither as shipped");
        r.ui.quick.search = "foil".to_owned();
        assert_eq!(glyph(&mut r), 1, "found by its name");
        r.ui.quick.search.clear();
        let mut prefs = r.e.prefs().clone();
        prefs.command_bar = Some(vec![vec![KEY.to_owned()]]);
        r.e.set_prefs(prefs);
        assert_eq!(glyph(&mut r), 1, "on the bar");
        assert_eq!(super::super::tips::text(&r.ui, &r.e, Hit::Act(Action::FoilLayer)).as_deref(), Some("Foil layer"));
        let at = r.find(Hit::Act(Action::FoilLayer)).expect("its button");
        r.click_at(at.0, at.1);
        window(&r);
    }
}

#[test]
fn it_needs_a_selection_and_says_so() {
    for mut r in rigs() {
        act(&mut r, Action::FoilLayer);
        assert_eq!(r.ui.dialog, Some(Dialog::Message(foil::SELECT_FIRST.to_owned())));
        assert_eq!(r.e.document().all().len(), 1);
    }
}

#[test]
fn ok_makes_a_fill_layer_masked_by_the_selection_on_top_of_everything_in_one_step() {
    for mut r in rigs() {
        act(&mut r, Action::Layer(LayerAction::NewLayer));
        let below = r.e.document().layers[0].id;
        r.e.select_layer(below);
        r.e.set_colour(Rgba::from_rgb_hex(0xC08020));
        select_half(&mut r);
        open(&mut r);
        let d = window(&r);
        assert_eq!((d.layer, d.colour, d.finish), (None, 0xC08020, Finish::Flat));
        let (before, had) = (r.e.history_names().0.len(), r.e.document().layers.len());
        click(&mut r, Hit::Choice(ChoiceId::AdjustList(foil::FINISH_LIST)));
        assert_eq!(r.ui.popup.as_ref().unwrap().items, Finish::ALL.map(|f| f.name().to_owned()));
        click(&mut r, Hit::PopupItem(1));
        click(&mut r, Hit::Act(Action::DialogOk));
        assert!(r.ui.dialog.is_none());
        let doc = r.e.document();
        assert_eq!(doc.layers.len(), had + 1);
        let l = doc.layers.last().unwrap();
        assert_eq!((l.kind, l.foil, l.name.as_str()), (LayerKind::Fill, Some(Finish::EmbossedMedium), metal::NAME));
        assert_eq!(l.fill.rgb_hex(), 0xC08020);
        let hidden = &l.mask.as_ref().unwrap().hidden;
        assert_eq!((hidden.pixel(10, 10)[3], hidden.pixel(799, 600)[3], hidden.pixel(800, 600)[3]), (0, 0, 255));
        assert!(r.e.layer() == l.id && r.e.on_mask(), "drawing goes onto its mask");
        assert_eq!(r.e.history_names().0.len(), before + 1);
        assert!(r.e.undo());
        assert_eq!(r.e.document().layers.len(), had);
        assert!(r.e.selection().is_some());
    }
}

#[test]
fn cancel_changes_nothing() {
    let mut r = Rig::new(LayoutKind::Desktop);
    select_half(&mut r);
    let was = (r.e.edits(), r.e.document().clone());
    open(&mut r);
    click(&mut r, Hit::Choice(ChoiceId::AdjustList(foil::FINISH_LIST)));
    click(&mut r, Hit::PopupItem(6));
    click(&mut r, Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none() && was == (r.e.edits(), r.e.document().clone()));
    // and what its picture took is let go
    tick(&mut r, 0.1);
    assert!(!r.ui.foil_ready() && r.ui.wake_after(&r.e, r.clock).is_none_or(|w| w > 0.5));
}

#[test]
fn its_colour_goes_through_the_colour_settings() {
    for mut r in rigs() {
        r.e.set_colour(Rgba::from_rgb_hex(0xC08020));
        select_half(&mut r);
        open(&mut r);
        let gold = shown(&mut r);
        click(&mut r, Hit::Act(Action::FoilColour));
        match r.ui.dialog.as_mut() {
            Some(Dialog::ColourPick(c)) => {
                assert_eq!((c.colour, c.target), (0xC08020, dialog::ColourTarget::Foil));
                c.colour = 0x2050E0;
            }
            other => panic!("{other:?}"),
        }
        tick(&mut r, 0.1);
        act(&mut r, Action::DialogOk);
        assert_eq!(window(&r).colour, 0x2050E0);
        assert!(r.ui.foil_ready(), "its picture is still there");
        let blue = shown(&mut r);
        assert!(blue.version != gold.version && blue.rgba != gold.rgba, "seen at once");
        // called off, it stays
        click(&mut r, Hit::Act(Action::FoilColour));
        act(&mut r, Action::DialogCancel);
        assert_eq!(window(&r).colour, 0x2050E0);
        assert_eq!(r.e.colour().rgb_hex(), 0xC08020, "the drawing colour is another matter");
    }
}

#[test]
fn the_same_command_opens_the_layer_on_top_again() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.set_colour(Rgba::from_rgb_hex(0xC08020));
    select_half(&mut r);
    open(&mut r);
    act(&mut r, Action::DialogOk);
    let id = r.e.document().layers.last().unwrap().id;
    act(&mut r, Action::DialogCancel);
    r.e.deselect();
    // nothing selected, another layer chosen, another drawing colour
    let first = r.e.document().layers[0].id;
    r.e.select_layer(first);
    r.e.set_colour(Rgba::from_rgb_hex(0x111111));
    open(&mut r);
    assert_eq!((window(&r).layer, window(&r).colour), (Some(id), 0xC08020));
    // looked at and closed by OK: no step
    let steps = r.e.history_names().0.len();
    act(&mut r, Action::DialogOk);
    assert_eq!(r.e.history_names().0.len(), steps);
    // changed: one step, the same layer
    open(&mut r);
    click(&mut r, Hit::Choice(ChoiceId::AdjustList(foil::FINISH_LIST)));
    click(&mut r, Hit::PopupItem(4));
    act(&mut r, Action::DialogOk);
    assert_eq!(r.e.history_names().0.len(), steps + 1);
    assert_eq!(r.e.document().layer(id).unwrap().foil, Some(Finish::DebossedThin));
    open(&mut r);
    assert_eq!(window(&r).finish, Finish::DebossedThin, "kept with the layer");
    act(&mut r, Action::DialogCancel);
    // locked: told, not changed
    r.e.select_layer(id);
    act(&mut r, Action::Layer(LayerAction::Lock));
    assert!(r.e.document().layer(id).unwrap().locked);
    open(&mut r);
    click(&mut r, Hit::Choice(ChoiceId::AdjustList(foil::FINISH_LIST)));
    click(&mut r, Hit::PopupItem(0));
    act(&mut r, Action::DialogOk);
    assert_eq!(r.ui.dialog, Some(Dialog::Message(foil::LOCKED.to_owned())));
    assert_eq!(r.e.document().layer(id).unwrap().foil, Some(Finish::DebossedThin));
    // under another layer it doesn't work any more: a new one is asked for
    act(&mut r, Action::DialogOk);
    act(&mut r, Action::Layer(LayerAction::NewLayer));
    act(&mut r, Action::FoilLayer);
    assert_eq!(r.ui.dialog, Some(Dialog::Message(foil::SELECT_FIRST.to_owned())));
}

#[test]
fn it_tilts_by_itself_and_by_a_drag() {
    for mut r in rigs() {
        select_half(&mut r);
        open(&mut r);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..30 {
            tick(&mut r, 0.1);
            assert!(r.ui.wake_after(&r.e, r.clock).is_some_and(|w| w <= 0.6), "it goes on");
            seen.insert(shown(&mut r).version);
        }
        assert!(seen.len() > 10, "{} pictures in 3 s", seen.len());
        // held, it stands but for what the drag turns it by
        let view = r.rect(Hit::Slider(SliderId::FoilTurn));
        let (x, y) = (view.x + view.w / 2.0, view.y + view.h / 2.0);
        ev(&mut r, Phase::Down, x, y);
        let held = r.ui.foil_pose();
        tick(&mut r, 0.2);
        tick(&mut r, 0.2);
        assert_eq!(r.ui.foil_pose(), held);
        ev(&mut r, Phase::Move, x + view.w * 0.2, y + view.h * 0.1);
        let turned = r.ui.foil_pose();
        assert!(turned.0 > held.0 + 0.2 && turned.1 > held.1 + 0.05, "{held:?} {turned:?}");
        ev(&mut r, Phase::Move, x + view.w * 0.2, y);
        ev(&mut r, Phase::Up, x + view.w * 0.2, y);
        // let go, it sways again and comes back to where it was
        for _ in 0..80 {
            tick(&mut r, 0.1);
        }
        let now = r.ui.foil_pose();
        assert!(now.0.abs() < 0.37 && now.1.abs() < 0.17, "{now:?}");
    }
}

#[test]
fn with_less_motion_it_stands_still_until_it_is_dragged() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_reduce_motion(true);
    select_half(&mut r);
    open(&mut r);
    let v = shown(&mut r).version;
    for _ in 0..20 {
        tick(&mut r, 0.1);
        assert_eq!(shown(&mut r).version, v);
        assert!(r.ui.wake_after(&r.e, r.clock).is_none_or(|w| w > 0.5), "nothing to wake for");
    }
    let view = r.rect(Hit::Slider(SliderId::FoilTurn));
    let (x, y) = (view.x + view.w / 2.0, view.y + view.h / 2.0);
    drag(&mut r, (x, y), (x + 60.0, y));
    let turned = shown(&mut r).version;
    assert_ne!(turned, v);
    tick(&mut r, 1.0);
    assert_eq!(shown(&mut r).version, turned, "and stays as it was turned");
}

#[test]
fn its_picture_is_no_larger_than_it_shows_and_bounded_while_it_moves() {
    for mut r in rigs() {
        select_half(&mut r);
        open(&mut r);
        let view = r.rect(Hit::Slider(SliderId::FoilTurn));
        let i = shown(&mut r);
        let (w, h) = (view.w * r.ui.density, view.h * r.ui.density);
        assert!(i.width as f32 <= w + 1.0 && i.height as f32 <= h + 1.0, "{} x {} for {w} x {h}", i.width, i.height);
        assert!(i.width * i.height <= 650_000, "{} x {}", i.width, i.height);
        assert!((i.width as f32 / i.height as f32 - w / h).abs() < 0.05);
        assert!(i.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 0), "the window shows round the card");
    }
}

#[test]
fn a_drawing_too_slow_for_every_frame_is_drawn_smaller_and_less_often() {
    let mut r = Rig::new(LayoutKind::Desktop);
    select_half(&mut r);
    open(&mut r);
    let first = shown(&mut r);
    r.ui.images.pretend_foil_took(200.0);
    tick(&mut r, 0.05);
    let smaller = shown(&mut r);
    assert!(smaller.width * 2 < first.width, "{} then {}", first.width, smaller.width);
    let w = r.ui.wake_after(&r.e, r.clock).unwrap();
    assert!(w > 0.3, "200 ms of work leave the machine twice that: {w}");
    // frames that come late (a software renderer) make them rarer as well
    r.ui.images.pretend_foil_took(1.0);
    for _ in 0..20 {
        tick(&mut r, 0.6);
    }
    assert!(r.ui.wake_after(&r.e, r.clock).unwrap() > 0.15);
}

#[test]
fn the_window_grows_by_its_edges_and_is_as_large_the_next_time() {
    let mut r = Rig::new(LayoutKind::Desktop);
    select_half(&mut r);
    open(&mut r);
    let was = window(&r).size;
    let e = r.rect(Hit::Slider(SliderId::FoilEdge(2)));
    let (x, y) = (e.x + e.w / 2.0, e.y + e.h / 3.0);
    drag(&mut r, (x, y), (x + 80.0, y));
    let now = window(&r).size;
    assert!((now.0 - was.0 - 160.0).abs() < 1.0 && now.1 == was.1, "{was:?} {now:?}");
    let e = r.rect(Hit::Slider(SliderId::FoilEdge(2)));
    assert!((e.x + e.w / 2.0 - x - 80.0).abs() < 1.0, "the edge under the pointer");
    let c = r.rect(Hit::Slider(SliderId::FoilEdge(10)));
    let (x, y) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
    drag(&mut r, (x, y), (x - 4000.0, y - 4000.0));
    assert_eq!(window(&r).size, foil::LEAST);
    for hit in [Hit::Act(Action::DialogOk), Hit::Act(Action::FoilColour), Hit::Slider(SliderId::FoilTurn)] {
        assert!(r.rect(hit).h > 20.0);
    }
    act(&mut r, Action::DialogCancel);
    open(&mut r);
    assert_eq!(window(&r).size, foil::LEAST);
}

#[test]
fn a_window_opened_again_never_names_an_old_picture() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_reduce_motion(true);
    select_half(&mut r);
    let mut seen = std::collections::HashSet::new();
    for colour in [0xC08020, 0x2050E0, 0x20A040] {
        r.e.set_colour(Rgba::from_rgb_hex(colour));
        open(&mut r);
        assert!(seen.insert(shown(&mut r).version), "{colour:06X}");
        act(&mut r, Action::DialogCancel);
        tick(&mut r, 0.1);
    }
}

#[test]
fn a_phones_window_fills_its_screen_both_ways() {
    let mut r = phone();
    select_half(&mut r);
    open(&mut r);
    for (w, h) in [(1080.0, 2156.0), (2156.0, 1080.0)] {
        r.ui.set_window(&mut r.e, w, h, 2.056, [0.0; 4]);
        r.frame();
        r.frame();
        let d = Dialog::Foil(window(&r)).rect_in(r.ui.area, 0.0);
        assert!(d.w > r.ui.area.w * 0.99 && d.h > r.ui.area.h * 0.99, "{d:?} in {:?}", r.ui.area);
        let ok = r.rect(Hit::Act(Action::DialogOk));
        assert!(ok.bottom() < d.bottom() && ok.right() < d.right());
        assert!(r.find(Hit::Slider(SliderId::FoilEdge(2))).is_none(), "nothing to drag it by");
    }
}

#[test]
fn a_project_keeps_the_finish_and_an_export_is_the_flat_colour() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.set_colour(Rgba::from_rgb_hex(0xC08020));
    select_half(&mut r);
    let id = r.e.add_foil_layer(r.e.colour(), Finish::EmbossedThick).unwrap();
    let bytes = crate::files::project_bytes(r.e.document(), id);
    let (back, _) = crate::files::read_project(&bytes).unwrap();
    let l = back.layers.last().unwrap();
    assert_eq!((l.foil, l.fill.rgb_hex(), l.kind), (Some(Finish::EmbossedThick), 0xC08020, LayerKind::Fill));
    assert_eq!(back.layers[0].foil, None);
    let flat = crate::files::flattened(&back);
    assert_eq!(flat.pixel(100, 100), [0xC0, 0x80, 0x20, 255]);
    assert_eq!(flat.pixel(1200, 100), [255, 255, 255, 255]);
    // made a raster layer, its mask worked in, or merged: its colour and nothing of the foil
    for way in 0..3 {
        let mut d = back.clone();
        let first = d.layers[0].id;
        match way {
            0 => assert!(d.rasterize(id)),
            1 => assert!(d.apply_mask(id)),
            _ => assert!(d.merge(&[first, id], first, false)),
        }
        let l = d.layers.last().unwrap();
        assert_eq!((l.kind, l.foil, l.pixels.pixel(100, 100)), (LayerKind::Raster, None, [0xC0, 0x80, 0x20, 255]));
    }
}

#[test]
fn each_finish_shows_at_once() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_reduce_motion(true);
    r.e.foil_sample();
    open(&mut r);
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for i in 0..Finish::ALL.len() {
        click(&mut r, Hit::Choice(ChoiceId::AdjustList(foil::FINISH_LIST)));
        click(&mut r, Hit::PopupItem(i as u16));
        let now = shown(&mut r).rgba;
        assert!(seen.iter().all(|s| *s != now), "{i}");
        seen.push(now);
    }
}
