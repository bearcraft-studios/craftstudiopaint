//! Palettes dragged out to float and docked again, the material palettes and Quick Access, driven as
//! the apps drive them.

use super::super::materials::{MatAction, View};
use super::super::quick_access::QuickAction;
use super::*;

/// A press at `from`, moved in steps to `to`, let go there (units).
fn drag(r: &mut Rig, from: (f32, f32), to: (f32, f32)) {
    r.ev(Phase::Down, from.0, from.1);
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        r.ev(Phase::Move, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
    }
    r.ev(Phase::Up, to.0, to.1);
    r.frame();
}

const SLIDER: Hit = Hit::Tab { side: Side::Left, col: 1, booth: 1, tab: 1 };

#[test]
fn a_tab_dragged_onto_the_canvas_floats_and_its_window_docks_back_by_its_title_bar() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let at = r.find(SLIDER).expect("the Color Slider's tab");
    drag(&mut r, at, (900.0, 400.0));
    assert_eq!(r.ui.work.find_float(Palette::ColourSlider), Some((0, 0)));
    assert!(r.ui.work.shows(Palette::ColourSlider) && r.ui.work.shows(Palette::ColourWheel));
    // its window: its title bar under the pointer where it was let go (measured: 11 px over it)
    let title = r.find(Hit::FloatTitle(0)).expect("the floating window's title bar");
    assert!((title.1 - 400.0).abs() < 3.0, "{title:?}");
    // the Window menu ticks it
    assert!(super::super::build::file_info(&r.ui).shown.contains(&Palette::ColourSlider));
    // dragged by its title bar onto the colour wheel's tab row, after its tab: docked there, in front
    let wheel = r.find(Hit::Tab { side: Side::Left, col: 1, booth: 1, tab: 0 }).expect("the wheel's tab");
    drag(&mut r, title, (wheel.0 + 80.0, wheel.1));
    assert!(r.ui.work.floats.is_empty(), "{:?}", r.ui.work.floats);
    let (side, c, b, t) = r.ui.work.find(Palette::ColourSlider).expect("docked");
    assert_eq!((side, c, b, t), (Side::Left, 1, 1, 1));
    assert!(r.ui.work.shows(Palette::ColourSlider));
}

#[test]
fn a_closed_float_comes_back_where_it_was_and_locked_palettes_stay_put() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let at = r.find(SLIDER).expect("the Color Slider's tab");
    drag(&mut r, at, (900.0, 400.0));
    let (x, y) = (r.ui.work.floats[0].x, r.ui.work.floats[0].y);
    let close = r.find(Hit::FloatClose(0)).expect("its close button");
    r.click_at(close.0, close.1);
    assert!(!r.ui.work.shows(Palette::ColourSlider));
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::ColourSlider));
    assert!(r.ui.work.shows(Palette::ColourSlider));
    assert_eq!((r.ui.work.floats[0].x, r.ui.work.floats[0].y), (x, y));
    // folded to its title bar and back
    let fold = r.find(Hit::FloatFold(0)).expect("its fold button");
    r.click_at(fold.0, fold.1);
    assert!(r.ui.work.floats[0].folded);
    // Window › Palette dock › Lock palette position: a tab dragged stays
    r.ui.act(&mut r.e, &mut r.t, Action::PaletteDock(2));
    let before = r.ui.work.clone();
    let tool = r.find(Hit::Tab { side: Side::Left, col: 1, booth: 0, tab: 0 }).expect("the tool group's tab");
    drag(&mut r, tool, (900.0, 600.0));
    assert_eq!(r.ui.work.floats, before.floats);
    assert_eq!(r.ui.work.left, before.left);
}

#[test]
fn a_strip_material_button_opens_its_palette_on_the_docks_page_and_a_material_pastes() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let button = r.find(Hit::Act(Action::ShowMaterial(0))).expect("the strip's material button");
    // its tip names the palette (measured: "Material: Pose" on the last)
    assert_eq!(
        super::super::tips::text(&r.ui, &r.e, Hit::Act(Action::ShowMaterial(9))).as_deref(),
        Some("Material: Pose")
    );
    r.click_at(button.0, button.1);
    assert!(r.ui.work.shows(Palette::Material(0)));
    assert!(!r.ui.work.shows(Palette::Navigator) && !r.ui.work.shows(Palette::Layer), "the dock's page alone");
    // the strip's navigator tab brings the dock's own booths back
    let nav =
        r.ui.hits
            .iter()
            .rev()
            .find(|(h, k)| *k == Hit::Tab { side: Side::Right, col: 1, booth: 0, tab: 0 } && h.x > 1600.0)
            .map(|(h, _)| (h.x + h.w / 2.0, h.y + h.h / 2.0))
            .expect("the strip's navigator tab");
    r.click_at(nav.0, nav.1);
    assert!(r.ui.work.shows(Palette::Navigator));
    r.click_at(button.0, button.1);
    // our colour patterns, in small thumbnails; one chosen and pasted: an image material layer, the
    // operation tool's Object in hand (measured)
    let folder = r.ui.materials.lib.folder("All materials/Color pattern/Pattern/Other").expect("our patterns");
    r.ui.materials.views[0].folder = folder;
    r.ui.act(&mut r.e, &mut r.t, Action::Material(0, MatAction::View(View::Small)));
    let id = r.ui.materials.shown(0)[0].id;
    let item = r.find(Hit::MatItem(0, id)).expect("the material's cell");
    r.click_at(item.0, item.1);
    assert_eq!(r.ui.materials.views[0].chosen, Some(id));
    let layers = r.e.document().all().len();
    r.ui.act(&mut r.e, &mut r.t, Action::Material(0, MatAction::Paste));
    assert_eq!(r.e.document().all().len(), layers + 1);
    let l = r.e.document().layer(r.e.layer()).expect("the new layer");
    assert_eq!(l.kind, craftstudiopaint_engine::document::LayerKind::Image);
    assert_eq!(usize::from(r.ui.slot), super::super::operation_slot());
    assert_eq!(r.ui.materials.lib.recent.first(), Some(&id));
    // its tab names the folder (measured: "Material: Other" as the folder)
    assert_eq!(super::super::materials::palette_title(&r.ui, Palette::Material(0)), "Material: Other");
}

#[test]
fn a_material_dragged_onto_the_canvas_is_put_where_it_was_let_go() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::ShowMaterial(0));
    let folder = r.ui.materials.lib.folder("All materials/Image material/Illustration/Decoration").expect("ours");
    r.ui.materials.views[0].folder = folder;
    let id = r.ui.materials.shown(0)[0].id;
    let item = r.find(Hit::MatItem(0, id)).expect("the material's cell");
    let to = (800.0, 500.0);
    drag(&mut r, item, to);
    let l = r.e.document().layer(r.e.layer()).expect("the new layer");
    let m = l.material.as_ref().expect("an image material");
    let want = r.e.screen_to_canvas(Vec2::new(to.0, to.1)).expect("on the canvas");
    assert!((m.centre.x - want.x).abs() < 0.5 && (m.centre.y - want.y).abs() < 0.5, "{:?} {want:?}", m.centre);
    // dropped on the interface: nothing
    let layers = r.e.document().all().len();
    let item = r.find(Hit::MatItem(0, id)).expect("the material's cell");
    drag(&mut r, item, (item.0 - 30.0, item.1 + 40.0));
    assert_eq!(r.e.document().all().len(), layers);
}

#[test]
fn quick_access_shows_from_the_window_menu_and_its_items_do_their_commands() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::QuickAccess));
    assert!(r.ui.work.shows(Palette::QuickAccess));
    // Set 1 as shipped: undo, redo first
    r.ui.act(&mut r.e, &mut r.t, Action::Quick(QuickAction::AddColour));
    let n = r.ui.quick.sets[0].groups.iter().map(Vec::len).sum::<usize>();
    let colour = r.find(Hit::QuickItem((n - 1) as u16)).expect("the colour's item");
    r.e.set_colour(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x123456));
    r.click_at(colour.0, colour.1);
    assert_ne!(r.e.colour().rgb_hex(), 0x123456, "the kept colour taken");
    // Quick Access Settings: the command bar's dialog aimed at it
    r.ui.act(&mut r.e, &mut r.t, Action::Quick(QuickAction::Settings));
    match &r.ui.dialog {
        Some(Dialog::BarSettings(b)) => assert_eq!(b.bar, super::super::bar_settings::Bar::QuickAccess),
        other => panic!("{other:?}"),
    }
    // an item chosen while it shows, then deleted
    let first = r.find(Hit::QuickItem(0)).expect("the first item");
    r.click_at(first.0, first.1);
    assert_eq!(r.ui.quick.chosen, Some(0));
    r.ui.act(&mut r.e, &mut r.t, Action::BarDelete);
    assert_eq!(r.ui.quick.sets[0].groups[0], vec!["redo".to_owned()]);
}

/// Where `hit` takes presses, px at 150 %.
fn px_of(r: &Rig, hit: Hit) -> [f32; 4] {
    let at = r.ui.hits.iter().rev().find(|(_, h)| *h == hit).map(|(b, _)| *b);
    let b = at.unwrap_or_else(|| panic!("{hit:?} shows"));
    [b.x * 1.5, b.y * 1.5, b.right() * 1.5, b.bottom() * 1.5]
}

#[test]
fn the_material_palettes_rows_stand_as_measured_in_the_dock_as_shipped() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::ShowMaterial(0));
    let folder = r.ui.materials.lib.folder("All materials/Color pattern/Pattern/Other").expect("our patterns");
    r.ui.materials.views[0].folder = folder;
    let id = r.ui.materials.shown(0)[0].id;
    r.ui.materials.views[0].chosen = Some(id);
    r.frame();
    let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
    // measured from the palette's top: the search field 0-36 px, the tag field 42-78, the command row
    // 85-121; the search field ends 120 px before the tag field does
    let search = px_of(&r, Hit::Field(FieldId::MaterialSearch(0)));
    let tag = px_of(&r, Hit::Choice(ChoiceId::MaterialTag(0)));
    let pill = px_of(&r, Hit::Act(Action::Material(0, MatAction::Store)));
    assert!(near(search[3] - search[1], 36.0) && near(tag[3] - tag[1], 36.0), "{search:?} {tag:?}");
    assert!(near(tag[1] - search[1], 42.0) && near(pill[1] - search[1], 85.0), "{search:?} {tag:?} {pill:?}");
    assert!(near(tag[2] - search[2], 120.0), "{search:?} {tag:?}");
    // the words in their field, not under the next row
    let words = r.frame().shapes.iter().find_map(|s| match s {
        Shape::Text { y, h, text, .. } if text.starts_with("Search in ") => Some((y * 1.5, (y + h) * 1.5)),
        _ => None,
    });
    let words = words.expect("the search field's words");
    assert!(words.0 >= search[1] - 0.5 && words.1 <= search[3] + 0.5, "{words:?} {search:?}");
    // the narrow dock's pill gives way to the buttons (measured: 23 px before Paste's picture)
    let paste = px_of(&r, Hit::Act(Action::Material(0, MatAction::Paste)));
    assert!(pill[2] <= paste[0] + 2.5, "{pill:?} {paste:?}");
    // the dock's own booths, hidden behind the page, leave nothing of theirs over it: one tab row's band
    // (8 px of the bar's grey across the dock), the page's own
    let band = |s: &Shape| match s {
        Shape::Rect { x, w, h, colour, .. } => {
            *colour == 0xFF4E_4E4E
                && (h * 1.5 - 8.0).abs() < 0.6
                && *x * 1.5 > tag[0] - 8.0
                && (w * 1.5 - (tag[2] - tag[0])).abs() < 8.0
        }
        _ => false,
    };
    assert_eq!(r.frame().shapes.iter().filter(|s| band(s)).count(), 1, "the page's tab row alone");
    // and its one column of materials isn't cut off at the palette's side
    let cell = px_of(&r, Hit::MatItem(0, id));
    assert!(cell[2] <= tag[2] + 0.5, "{cell:?} {tag:?}");
}

#[test]
fn quick_access_has_a_strip_button_only_while_it_is_open() {
    // measured: over the material palettes' buttons, 61 px on from one to the next
    let mut r = Rig::new(LayoutKind::Desktop);
    r.frame();
    let quick = Hit::Act(Action::TogglePalette(Palette::QuickAccess));
    let first = px_of(&r, Hit::Act(Action::ShowMaterial(0)));
    assert!(r.ui.hits.iter().all(|(_, h)| *h != quick));
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::QuickAccess));
    r.frame();
    let (button, pushed) = (px_of(&r, quick), px_of(&r, Hit::Act(Action::ShowMaterial(0))));
    assert!((button[1] - first[1]).abs() <= 1.0 && (pushed[1] - first[1] - 61.0).abs() <= 1.0, "{button:?} {pushed:?}");
    assert_eq!(super::super::tips::text(&r.ui, &r.e, quick).as_deref(), Some("Quick Access"));
    let at = r.find(quick).expect("its button");
    r.click_at(at.0, at.1);
    r.frame();
    assert!(!r.ui.work.shows(Palette::QuickAccess) && r.ui.hits.iter().all(|(_, h)| *h != quick));
}

#[test]
fn a_palettes_ghost_over_open_room_lies_over_red_and_keeps_its_own_colours() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let at = r.find(SLIDER).expect("the Color Slider's tab");
    r.ev(Phase::Down, at.0, at.1);
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        r.ev(Phase::Move, at.0 + (900.0 - at.0) * t, at.1 + (400.0 - at.1) * t);
    }
    let shapes = r.frame().shapes;
    let rects: Vec<([f32; 4], u32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. } => Some(([*x, *y, *w, *h], *colour)),
            _ => None,
        })
        .collect();
    // the ghost's face: the bar's grey at half strength, and right under it the same box in half red
    // (measured: over white #A66666)
    let k = rects.iter().rposition(|(b, c)| *c == 0x804E_4E4E && b[2] > 150.0 && b[3] > 150.0).expect("the ghost");
    let (under, red) = rects[k - 1];
    assert_eq!(under, rects[k].0);
    assert_eq!((red & 0x00FF_FFFF, red >> 24), (0x00FF_0000, 0x80));
    let over = |bg: f32, c: u32, sh: u32| {
        let half = |under: f32, ink: f32| (under + ink) / 2.0;
        half(half(bg, ((red >> sh) & 255) as f32), ((c >> sh) & 255) as f32)
    };
    let face = [over(255.0, rects[k].1, 16), over(255.0, rects[k].1, 8), over(255.0, rects[k].1, 0)];
    for (got, want) in face.into_iter().zip([166.0, 102.0, 102.0]) {
        assert!((got - want).abs() <= 1.5, "{face:?}");
    }
    r.ev(Phase::Cancel, 900.0, 400.0);
}
