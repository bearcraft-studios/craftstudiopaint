//! The paper's colour: chosen in New (its swatch), kept with the last new canvas and a preset, changed
//! in Canvas Properties and on the open canvas (a double press on the paper's thumbnail, the layer
//! menu's line, Simple Mode's sheet), one undo step each, in both kinds of file.

use super::super::mobile::page;
use super::super::new_presets::{self, CanvasPreset};
use super::*;

const CREAM: u32 = 0xF4E8D0;
const MINT: u32 = 0xCFEADB;

/// The colour settings dialog showing: `colour` picked in it, OK.
#[track_caller]
fn pick_colour(r: &mut Rig, was: u32, colour: u32) {
    match r.ui.dialog.as_mut() {
        Some(Dialog::ColourPick(c)) => {
            assert_eq!(c.start, was, "it opens on the paper's colour");
            c.colour = colour;
        }
        d => panic!("no colour settings: {d:?}"),
    }
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
}

fn new_of(r: &Rig) -> dialog::NewCanvas {
    match &r.ui.dialog {
        Some(Dialog::NewCanvas(n)) => n.clone(),
        d => panic!("{d:?}"),
    }
}

fn paper(r: &Rig) -> u32 {
    r.e.document().paper.colour.rgb_hex()
}

/// The desktop's window, the tablet's and the phone's.
fn rigs() -> [(&'static str, Rig); 3] {
    let mut phone = Rig::tablet(1080.0, 2156.0);
    phone.ui.set_window(&mut phone.e, 1080.0, 2156.0, 2.056, [0.0; 4]);
    phone.ui.act(&mut phone.e, &mut phone.t, Action::Layout(LayoutKind::Mobile));
    phone.frame();
    [("desktop", Rig::new(LayoutKind::Desktop)), ("tablet", Rig::tablet(640.0, 984.8)), ("phone", phone)]
}

/// A press of a finger (the desktop: the mouse) in the middle of `hit`, scrolled to where a phone's page
/// has it further down.
#[track_caller]
fn press(r: &mut Rig, hit: Hit) {
    let mut top = 0.0;
    r.frame();
    while r.ui.hit_pixels(hit).is_none() && top < 3000.0 {
        top += 60.0;
        r.ui.scroll_to(ScrollId::Page(page::MAIN), top);
        r.frame();
    }
    let [x, y, w, h] = r.ui.hit_pixels(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown"));
    let kind = if r.ui.desktop { PointerKind::Mouse } else { PointerKind::Touch };
    for phase in [Phase::Down, Phase::Up] {
        r.clock += 0.05;
        let ev = PointerEvent::new(4, phase, kind, x + w / 2.0, y + h / 2.0, 1.0, 0.0, r.clock);
        assert!(r.ui.pointer(&mut r.e, &mut r.t, &ev), "{hit:?}: {phase:?} not taken");
    }
}

/// `r` with a canvas whose paper is `colour`, `locked` or not.
fn with_paper(r: &mut Rig, colour: u32, locked: bool) {
    let mut d = Document::new(1600, 1200, 72);
    (d.paper.colour, d.paper.locked) = (Rgba::from_rgb_hex(colour), locked);
    r.e.replace_document(d);
    r.frame();
}

#[test]
fn news_swatch_opens_the_colour_settings_and_the_canvas_takes_the_colour() {
    for (what, mut r) in rigs() {
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        assert_eq!(new_of(&r).paper_colour, 0xFFFFFF);
        press(&mut r, Hit::Act(Action::NewPaperColour));
        pick_colour(&mut r, 0xFFFFFF, CREAM);
        let n = new_of(&r);
        assert_eq!((n.paper_colour, n.paper), (CREAM, true), "{what}: back in New");
        let shapes = r.frame().shapes;
        let shown = shapes.iter().filter(|s| matches!(s, Shape::Rect { colour, .. } if colour & 0xFF_FFFF == CREAM));
        assert!(shown.count() >= 2, "{what}: the swatch and the canvas's picture show it");
        // Cancel in the colour settings leaves it
        press(&mut r, Hit::Act(Action::NewPaperColour));
        if let Some(Dialog::ColourPick(c)) = r.ui.dialog.as_mut() {
            c.colour = MINT;
        }
        r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
        assert_eq!(new_of(&r).paper_colour, CREAM, "{what}: Cancel");
        r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
        assert_eq!((paper(&r), r.e.document().paper.visible), (CREAM, true), "{what}: the canvas");
        assert_eq!(r.e.history_done(), 0, "{what}: no step");
        // the next New starts with it
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        assert_eq!(new_of(&r).paper_colour, CREAM, "{what}: the next one");
    }
}

#[test]
fn a_preset_that_holds_the_paper_holds_its_colour() {
    let mut n = dialog::NewCanvas::sized("x".into(), 640, 480, 150);
    n.paper_colour = CREAM;
    let with = CanvasPreset::of("Cream".into(), [true; 6], &n);
    let mut m = dialog::NewCanvas::sized("y".into(), 10, 10, 72);
    with.apply(&mut m);
    assert_eq!(m.paper_colour, CREAM);
    assert!(with.agrees(&m));
    m.paper_colour = MINT;
    assert!(!with.agrees(&m));
    // read back as kept; one kept before there was a colour is white
    let kept = new_presets::NewPresets { list: vec![with], ticks: [true; 6], ..Default::default() };
    let mut json = new_presets::presets_json(&kept).expect("kept");
    assert_eq!(new_presets::presets_of(&json), kept);
    let text = json.to_string().replace(&format!("\"paperColour\":{CREAM}"), "\"was\":1");
    json = serde_json::from_str(&text).expect("json");
    assert_eq!(new_presets::presets_of(&json).list[0].paper_colour, 0xFFFFFF);
}

#[test]
fn canvas_properties_changes_the_open_canvass_paper_in_its_one_step() {
    let mut r = Rig::new(LayoutKind::Desktop);
    with_paper(&mut r, CREAM, false);
    r.ui.act(&mut r.e, &mut r.t, Action::CanvasProperties);
    assert_eq!(new_of(&r).paper_colour, CREAM, "it shows the canvas's");
    press(&mut r, Hit::Act(Action::NewPaperColour));
    pick_colour(&mut r, CREAM, MINT);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert_eq!((paper(&r), r.e.history_done()), (MINT, 1));
    assert!(r.e.undo());
    assert_eq!(paper(&r), CREAM);
}

#[test]
fn a_double_press_on_the_papers_thumbnail_changes_the_open_canvass_colour() {
    for (what, mut r) in rigs() {
        match what {
            "tablet" => r.ui.work.right[0].collapsed = false,
            "phone" => press(&mut r, Hit::Act(Action::BarPalette(1))),
            _ => {}
        }
        press(&mut r, Hit::PaperThumb);
        assert!(r.ui.dialog.is_none() && r.e.paper_chosen(), "{what}: one press chooses it");
        press(&mut r, Hit::PaperThumb);
        pick_colour(&mut r, 0xFFFFFF, CREAM);
        assert!(r.ui.dialog.is_none(), "{what}");
        assert_eq!((paper(&r), r.e.history_done()), (CREAM, 1), "{what}: one step");
        // the canvas shows it
        r.e.flush();
        let at = r.e.composite().pixel(800, 600);
        assert_eq!(at, [0xF4, 0xE8, 0xD0, 255], "{what}: on the canvas");
        assert!(r.e.undo() && paper(&r) == 0xFFFFFF, "{what}: undone");
        assert!(r.e.redo() && paper(&r) == CREAM, "{what}: and back");
        // two presses far apart aren't a double one
        for _ in 0..2 {
            r.clock += 10.0;
            press(&mut r, Hit::PaperThumb);
        }
        assert!(r.ui.dialog.is_none(), "{what}: apart");
    }
}

#[test]
fn the_layer_menu_changes_the_papers_colour_while_it_is_chosen_and_a_locked_one_keeps_its_own() {
    fn line(items: &[menus::Item], label: &str) -> Option<menus::Item> {
        items.iter().find_map(|it| if it.label == label { Some(it.clone()) } else { line(&it.sub, label) })
    }
    let mut r = Rig::new(LayoutKind::Desktop);
    let layer = |r: &Rig| -> Vec<menus::Item> { (0..12).flat_map(|i| build::menu_items(&r.ui, &r.e, i)).collect() };
    assert!(line(&layer(&r), "Change paper color...").is_none() && line(&layer(&r), "Change Layer Name...").is_some());
    r.e.select_paper();
    let it = line(&layer(&r), "Change paper color...").expect("the line");
    assert!(it.enabled && it.action == Some(Action::PaperColour));
    r.ui.act(&mut r.e, &mut r.t, Action::PaperColour);
    pick_colour(&mut r, 0xFFFFFF, MINT);
    assert_eq!(paper(&r), MINT);
    // the same colour again: no step
    let steps = r.e.history_done();
    r.ui.act(&mut r.e, &mut r.t, Action::PaperColour);
    pick_colour(&mut r, MINT, MINT);
    assert_eq!(r.e.history_done(), steps);
    with_paper(&mut r, MINT, true);
    r.e.select_paper();
    assert!(!line(&layer(&r), "Change paper color...").expect("the line").enabled);
    r.ui.act(&mut r.e, &mut r.t, Action::PaperColour);
    assert!(!matches!(r.ui.dialog, Some(Dialog::ColourPick(_))), "locked");
    assert!(!r.e.set_paper_colour(CREAM));
    assert_eq!(paper(&r), MINT);
}

#[test]
fn simple_modes_sheet_changes_the_papers_colour() {
    for layout in [LayoutKind::Tablet, LayoutKind::Mobile] {
        let mut r = Rig::tablet(1080.0, 2156.0);
        r.ui.set_window(&mut r.e, 1080.0, 2156.0, 2.056, [0.0; 4]);
        r.ui.act(&mut r.e, &mut r.t, Action::Layout(layout));
        r.ui.set_simple(&mut r.e, true);
        r.frame();
        // (the phone's strip of layers comes and goes by its button)
        r.ui.simple_layers = true;
        press(&mut r, Hit::Act(Action::PaperColour));
        pick_colour(&mut r, 0xFFFFFF, CREAM);
        assert_eq!((paper(&r), r.e.history_done()), (CREAM, 1), "{layout:?}");
        let shapes = r.frame().shapes;
        let shown = shapes.iter().any(|s| matches!(s, Shape::Rect { colour, .. } if colour & 0xFF_FFFF == CREAM));
        assert!(shown, "{layout:?}: the sheet in its colour");
    }
}

#[test]
fn the_papers_colour_is_saved_and_read_back_in_both_kinds_of_file() {
    let mut r = Rig::new(LayoutKind::Desktop);
    assert!(r.e.set_paper_colour(CREAM));
    let d = r.e.document_to_keep();
    let id = d.layers[0].id;
    let ours = crate::files::read_project(&crate::files::project_bytes(&d, id)).unwrap().0;
    let clip = crate::clip::read(&crate::clip::write(&d, id)).unwrap().0;
    assert_eq!((ours.paper.colour.rgb_hex(), clip.paper.colour.rgb_hex()), (CREAM, CREAM));
}
