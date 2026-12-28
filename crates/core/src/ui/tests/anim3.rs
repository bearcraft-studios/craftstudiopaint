//! Animation as somebody new to it finds it: New's animated illustration, a timeline added to an
//! ordinary picture on a phone and played, Simple Mode's way there; Insert frame's checks, the names by
//! scene and shot, and the animation's own presets.

use super::super::animation::{self, AnimAction, AnimDialog};
use super::super::new_presets::{self, PresetAsk};
use super::*;

fn phone() -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(1080, 2340, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    r.ui.set_window(&mut r.e, 1080.0, 2156.0, 2.056, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.frame();
    r
}

fn rigs() -> [(&'static str, Rig); 3] {
    [("desktop", Rig::new(LayoutKind::Desktop)), ("tablet", Rig::tablet(1280.0, 900.0)), ("phone", phone())]
}

fn act(r: &mut Rig, a: Action) {
    r.ui.act(&mut r.e, &mut r.t, a);
    r.frame();
}

fn shows(r: &mut Rig, hit: Hit) -> bool {
    r.frame();
    r.ui.hits.iter().any(|(_, h)| *h == hit)
}

/// `hit` pressed (a phone's events are pixels, its places units).
#[track_caller]
fn click(r: &mut Rig, hit: Hit) {
    let (x, y) = r.find(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown"));
    let d = if r.ui.simple { 1.0 } else { r.ui.density };
    assert!(r.click_at(x * d, y * d), "{hit:?} not taken");
}

/// `hit` pressed, its page scrolled to it first.
#[track_caller]
fn press(r: &mut Rig, hit: Hit) {
    let page = ScrollId::Page(super::super::mobile::page::MAIN);
    for top in 0..60 {
        if shows(r, hit) {
            break;
        }
        r.ui.scroll_to(page, top as f32 * 40.0);
    }
    click(r, hit);
}

fn new_of(r: &Rig) -> NewCanvas {
    match &r.ui.dialog {
        Some(Dialog::NewCanvas(n)) => n.clone(),
        d => panic!("{d:?}"),
    }
}

fn tick(k: u8) -> Hit {
    Hit::Toggle(ToggleId::Anim(k))
}

fn list(k: u8) -> Hit {
    Hit::Choice(ChoiceId::Anim(k))
}

fn type_in(r: &mut Rig, id: FieldId, text: &str) {
    press(r, Hit::Field(id));
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

fn words(r: &mut Rig) -> Vec<String> {
    let shapes = r.frame().shapes;
    let word = |s: &Shape| match s {
        Shape::Text { text, .. } => Some(text.to_string()),
        _ => None,
    };
    shapes.iter().filter_map(word).collect()
}

fn frames(r: &Rig) -> Vec<Vec<u32>> {
    let t = r.e.timeline().expect("a timeline");
    t.tracks.iter().map(|t| t.keys.iter().map(|k| k.frame).collect()).collect()
}

#[test]
fn news_animated_illustration_makes_a_canvas_with_its_timeline_shown_and_cel_1_to_draw_on() {
    for (what, mut r) in rigs() {
        act(&mut r, Action::New);
        assert!(!shows(&mut r, list(animation::NEW_CELS)), "{what}: its settings once it is ticked");
        press(&mut r, tick(animation::T_ILLUSTRATED));
        let n = new_of(&r).illustrated;
        assert_eq!((n.on, n.cels, n.fps), (true, 8, 8), "{what}: the first ones");
        assert!(words(&mut r).iter().any(|w| w == "1.0 seconds"), "{what}");
        type_in(&mut r, FieldId::Anim(animation::F_CELS), "99");
        assert_eq!(new_of(&r).illustrated.cels, 24, "{what}: 24 at most");
        press(&mut r, list(animation::NEW_FPS));
        click(&mut r, Hit::PopupItem(1));
        press(&mut r, list(animation::NEW_CELS));
        click(&mut r, Hit::PopupItem(1));
        let (n, size) = (new_of(&r).illustrated, (new_of(&r).width, new_of(&r).height));
        assert_eq!((n.cels, n.fps), (10, 10), "{what}: a second of them at the rate chosen");
        press(&mut r, Hit::Act(Action::DialogOk));
        assert!(r.ui.dialog.is_none(), "{what}");
        let t = r.e.timeline().unwrap_or_else(|| panic!("{what}: a timeline"));
        assert_eq!((t.start, t.end, t.fps), (0, 10, 10), "{what}");
        assert_eq!(r.e.document().size(), size, "{what}: the canvas chosen");
        let cel = r.e.document().layer(r.e.layer()).map(|l| l.name.clone());
        assert_eq!(cel.as_deref(), Some("1"), "{what}: cel 1 chosen");
        assert!(r.e.chosen_anim_folder().is_some() && r.e.can_new_cel(), "{what}");
        assert!(shows(&mut r, Hit::Act(Action::Anim(AnimAction::PlayStop))), "{what}: the timeline is there to see");
        // another illustration opens New with it as it was left
        act(&mut r, Action::New);
        assert_eq!(new_of(&r).illustrated, n, "{what}");
    }
}

#[test]
fn news_animated_illustrations_settings_stay_in_the_dialog_on_low_screens() {
    let lapse = Hit::Choice(ChoiceId::NewTimelapse);
    for (tablet, w, h) in [(true, 1138.0, 711.0), (false, 1280.0, 672.0), (true, 640.0, 984.8), (false, 1600.0, 1000.0)]
    {
        let mut r = if tablet { Rig::tablet(w, h) } else { Rig::new(LayoutKind::Desktop) };
        r.ui.set_window(&mut r.e, w, h, 1.0, [0.0; 4]);
        act(&mut r, Action::New);
        click(&mut r, tick(animation::T_ILLUSTRATED));
        let over = r.rect(tick(animation::T_ILLUSTRATED));
        let under = r.rect(lapse);
        let parts = [Hit::Field(FieldId::Anim(animation::F_CELS)), list(animation::NEW_CELS), list(animation::NEW_FPS)];
        for hit in parts {
            let b = r.rect(hit);
            assert!(b.y >= over.bottom() - 1.0 && b.bottom() <= under.y, "{w} x {h}: {hit:?} {b:?} {over:?} {under:?}");
        }
    }
}

#[test]
fn a_canvas_made_already_is_not_offered_the_animated_illustration() {
    for (what, mut r) in rigs() {
        act(&mut r, Action::CanvasProperties);
        assert!(!shows(&mut r, tick(animation::T_ILLUSTRATED)), "{what}");
    }
}

#[test]
fn a_timeline_added_to_an_ordinary_picture_shows_takes_cels_and_plays_in_every_layout() {
    for (what, mut r) in rigs() {
        assert!(!r.e.can_new_cel(), "{what}: nothing to put a cel on yet");
        act(&mut r, Action::Anim(AnimAction::NewTimelineDialog));
        assert!(shows(&mut r, Hit::Act(Action::DialogOk)), "{what}");
        click(&mut r, Hit::Act(Action::DialogOk));
        assert!(r.e.timeline().is_some() && r.ui.dialog.is_none(), "{what}");
        // the palette is up, with the button to go on by lit
        click(&mut r, Hit::Act(Action::Anim(AnimAction::NewCel)));
        let cel = r.e.layer();
        let name = |r: &Rig, id| r.e.document().layer(id).map(|l| l.name.clone());
        assert_eq!(name(&r, cel).as_deref(), Some("1"), "{what}: the first cel");
        let folder = r.e.chosen_anim_folder().unwrap_or_else(|| panic!("{what}: in an animation folder"));
        assert_eq!(r.e.timeline().and_then(|t| t.track(folder)).map(|t| t.keys.len()), Some(1), "{what}");
        assert!(r.e.document().layers.iter().any(|l| l.name == "Layer 1"), "{what}: the picture under it stays");
        // the folder and its cel are one step
        r.e.undo();
        assert!(!r.e.document().all().iter().any(|l| l.anim_folder), "{what}: one undo takes both");
        r.e.redo();
        assert_eq!(r.e.layer(), cel, "{what}");
        click(&mut r, Hit::Act(Action::Anim(AnimAction::NewCel)));
        assert_eq!((name(&r, r.e.layer()).as_deref(), r.e.current_frame()), (Some("2"), Some(1)), "{what}");
        click(&mut r, Hit::Act(Action::Anim(AnimAction::PlayStop)));
        assert!(r.e.playing(), "{what}");
        click(&mut r, Hit::Act(Action::Anim(AnimAction::PlayStop)));
        assert!(!r.e.playing(), "{what}");
        // and it can go out
        assert!(r.e.document().animated(), "{what}");
        r.ui.export_chosen(&r.e, "a", "C:/x/a", FileKind::Gif);
        assert!(shows(&mut r, Hit::Act(Action::DialogOk)), "{what}: its settings");
    }
}

#[test]
fn a_cel_drawn_on_with_a_finger_beside_the_phones_timeline_is_the_one_new_cel_made() {
    let mut r = phone();
    act(&mut r, Action::Anim(AnimAction::NewTimelineDialog));
    click(&mut r, Hit::Act(Action::DialogOk));
    click(&mut r, Hit::Act(Action::Anim(AnimAction::NewCel)));
    let cel = r.e.layer();
    let c = r.ui.canvas_rect();
    let d = r.ui.density;
    let steps = r.e.history_names().0.len();
    for (k, phase) in [Phase::Down, Phase::Move, Phase::Move, Phase::Up].into_iter().enumerate() {
        r.clock += 0.05;
        let (x, y) = ((c.x + 60.0 + 20.0 * k as f32) * d, (c.y + 60.0) * d);
        let ev = PointerEvent::new(4, phase, PointerKind::Pen, x, y, 0.8, 0.0, r.clock);
        if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
            r.t.handle(&mut r.e, ev);
        }
    }
    assert_eq!(r.e.history_names().0.len(), steps + 1, "a stroke");
    let drawn = r.e.document().layer(cel).map(|l| l.pixels.painted_bounds().width() > 0);
    assert_eq!(drawn, Some(true), "on the cel");
}

#[test]
fn new_animation_pops_its_timeline_up_on_the_phone_alone() {
    for (what, mut r) in rigs() {
        act(&mut r, Action::New);
        act(&mut r, Action::Anim(AnimAction::NewKind(5)));
        act(&mut r, Action::DialogOk);
        assert!(r.e.timeline().is_some());
        let up = shows(&mut r, Hit::Act(Action::Anim(AnimAction::PlayStop)));
        assert_eq!(up, what == "phone", "{what}: hidden as shipped where there are docks (measured)");
    }
}

#[test]
fn simple_modes_create_animation_leads_to_a_timeline() {
    for (what, mut r) in rigs() {
        act(&mut r, Action::SimpleMode(true));
        act(&mut r, Action::SimpleMenu);
        let items = build::menu_items(&r.ui, &r.e, SIMPLE_MENU);
        let line = items.iter().find(|i| i.label == "Create animation").expect("its line");
        assert!(line.enabled, "{what}");
        act(&mut r, line.action.expect("does something"));
        assert!(r.ui.simple && r.ui.card == simple::Card::SwitchAsk, "{what}: asked first");
        click(&mut r, Hit::Act(Action::SimpleMode(false)));
        let asked = |r: &Rig| matches!(&r.ui.dialog, Some(Dialog::Anim(d)) if d.title() == "New timeline");
        assert!(!r.ui.simple && asked(&r), "{what}: {:?}", r.ui.dialog);
        click(&mut r, Hit::Act(Action::DialogOk));
        assert!(shows(&mut r, Hit::Act(Action::Anim(AnimAction::PlayStop))), "{what}");
        // the way back to Studio Mode alone asks for no timeline
        act(&mut r, Action::SimpleMode(true));
        act(&mut r, Action::SimpleAnimation);
        act(&mut r, Action::SimpleSwitch);
        act(&mut r, Action::SimpleMode(false));
        assert!(r.ui.dialog.is_none(), "{what}");
    }
}

/// An animation work with cels at frames 0 and 1 of its folder, the first shown.
fn two_cels() -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    act(&mut r, Action::New);
    act(&mut r, Action::Anim(AnimAction::NewKind(5)));
    act(&mut r, Action::DialogOk);
    r.e.new_animation_cel();
    r.e.new_animation_folder();
    r.e.new_animation_cel();
    r.e.go_to_frame(0);
    assert_eq!(frames(&r), [vec![0, 1], vec![1]]);
    r
}

#[test]
fn insert_frames_preview_shows_live_and_leaves_no_trace_until_ok() {
    let mut r = two_cels();
    let steps = r.e.history_names().0.len();
    act(&mut r, Action::Anim(AnimAction::InsertFramesDialog));
    click(&mut r, tick(animation::T_PREVIEW));
    assert_eq!((frames(&r), r.e.timeline().map(|t| t.end)), (vec![vec![0, 2], vec![2]], Some(121)), "shown");
    type_in(&mut r, FieldId::Anim(animation::F_COUNT), "3");
    assert_eq!(frames(&r), [vec![0, 4], vec![4]], "as it is changed");
    click(&mut r, tick(animation::T_SELECTED));
    assert_eq!((frames(&r), r.e.timeline().map(|t| t.end)), (vec![vec![0, 1], vec![4]], Some(120)), "one track's");
    click(&mut r, tick(animation::T_PREVIEW));
    assert_eq!(frames(&r), [vec![0, 1], vec![1]], "off: as it was");
    click(&mut r, tick(animation::T_PREVIEW));
    click(&mut r, Hit::Act(Action::DialogCancel));
    assert_eq!((frames(&r), r.e.history_names().0.len()), (vec![vec![0, 1], vec![1]], steps), "cancelled");
    // OK with it shown: once, one step
    act(&mut r, Action::Anim(AnimAction::InsertFramesDialog));
    click(&mut r, tick(animation::T_PREVIEW));
    click(&mut r, Hit::Act(Action::DialogOk));
    assert_eq!((frames(&r), r.e.history_names().0.len()), (vec![vec![0, 2], vec![2]], steps + 1));
    r.e.undo();
    assert_eq!(frames(&r), [vec![0, 1], vec![1]]);
}

#[test]
fn the_apng_exports_checks_are_live_and_on_at_first() {
    let mut r = two_cels();
    r.ui.export_chosen(&r.e, "a", "C:/x/a", FileKind::Apng);
    let set = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::Anim(d)) => match &**d {
            AnimDialog::Export { settings, .. } => (settings.trim, settings.reduce),
            d => panic!("{d:?}"),
        },
        d => panic!("{d:?}"),
    };
    assert_eq!(set(&r), (true, true), "measured");
    click(&mut r, tick(animation::T_TRIM));
    assert_eq!(set(&r), (false, true));
    click(&mut r, tick(animation::T_REDUCE));
    assert_eq!(set(&r), (false, false));
}

#[test]
fn an_animations_file_and_timeline_are_named_by_scene_and_shot_when_ticked() {
    for (what, mut r) in rigs() {
        act(&mut r, Action::New);
        act(&mut r, Action::Anim(AnimAction::NewKind(5)));
        press(&mut r, tick(animation::T_AUTO_FILE));
        press(&mut r, tick(animation::T_AUTO_NAME));
        type_in(&mut r, FieldId::Anim(animation::F_SHOT), "12");
        assert_eq!(new_of(&r).file_name(), "C-001-0012", "{what}: as the numbers stand");
        r.ui.scroll_to(ScrollId::Page(super::super::mobile::page::MAIN), 0.0);
        assert!(words(&mut r).iter().any(|w| w == "C-001-0012"), "{what}");
        press(&mut r, Hit::Act(Action::DialogOk));
        assert_eq!(r.ui.name, "C-001-0012", "{what}");
        assert_eq!(r.e.timeline().map(|t| t.name.clone()).as_deref(), Some("C-001-0012"), "{what}");
    }
}

#[test]
fn an_animations_presets_are_added_listed_and_deleted_apart_from_the_illustrations() {
    let add = Hit::Toggle(ToggleId::NewPreset(new_presets::ADD));
    let delete = Hit::Toggle(ToggleId::NewPreset(new_presets::DELETE));
    let item = |k: usize| Hit::Toggle(ToggleId::NewPreset(new_presets::TICK + k as u8));
    for (what, mut r) in rigs() {
        act(&mut r, Action::New);
        act(&mut r, Action::Anim(AnimAction::NewKind(5)));
        type_in(&mut r, FieldId::Anim(animation::F_OUT_W), "640");
        type_in(&mut r, FieldId::Anim(animation::F_FPS), "12");
        r.ui.scroll_to(ScrollId::Page(super::super::mobile::page::MAIN), 0.0);
        assert!(!shows(&mut r, delete), "{what}: none added yet");
        click(&mut r, add);
        for name in new_presets::WORK_NAMES {
            assert!(words(&mut r).iter().any(|w| w == name), "{what}: {name}");
        }
        click(&mut r, item(new_presets::WORK_FPS));
        click(&mut r, Hit::Field(FieldId::DialogName));
        r.ui.set_field_text(&mut r.e, "Shots".into());
        r.ui.field_done(&mut r.e, true);
        click(&mut r, Hit::Act(Action::DialogOk));
        let n = new_of(&r);
        assert!(n.user.add.is_none(), "{what}");
        assert_eq!((n.work_presets().last().map(String::as_str), n.shown_work()), (Some("Shots"), 6), "{what}");
        assert_eq!(r.ui.new_presets.works.len(), 1, "{what}: kept at once");
        // one of the app's own, and back to it: the size and the rate held
        click(&mut r, Hit::Choice(ChoiceId::NewPreset));
        click(&mut r, Hit::PopupItem(1));
        assert_eq!(new_of(&r).shown_work(), 1, "{what}");
        type_in(&mut r, FieldId::Anim(animation::F_FPS), "30");
        r.ui.scroll_to(ScrollId::Page(super::super::mobile::page::MAIN), 0.0);
        click(&mut r, Hit::Choice(ChoiceId::NewPreset));
        click(&mut r, Hit::PopupItem(6));
        let w = new_of(&r).animation.expect("an animation");
        assert_eq!((w.width, w.fps), (640, 12), "{what}");
        // an illustration lists its own alone, and refuses the name
        act(&mut r, Action::Anim(AnimAction::NewKind(0)));
        assert!(!new_of(&r).preset_names().contains(&"Shots".to_owned()), "{what}");
        click(&mut r, add);
        click(&mut r, Hit::Field(FieldId::DialogName));
        r.ui.set_field_text(&mut r.e, "Shots".into());
        r.ui.field_done(&mut r.e, true);
        click(&mut r, Hit::Act(Action::DialogOk));
        assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if *m == new_presets::other_kind_text()), "{what}");
        act(&mut r, Action::DialogOk);
        act(&mut r, Action::DialogCancel);
        // deleted, asked first
        act(&mut r, Action::Anim(AnimAction::NewKind(5)));
        click(&mut r, Hit::Choice(ChoiceId::NewPreset));
        click(&mut r, Hit::PopupItem(6));
        click(&mut r, delete);
        assert_eq!(new_of(&r).user.ask, Some(PresetAsk::Delete(0)), "{what}");
        click(&mut r, Hit::Act(Action::DialogOk));
        assert!(r.ui.new_presets.works.is_empty() && new_of(&r).work_presets().len() == 6, "{what}");
    }
}

#[test]
fn an_illustrations_preset_holds_the_animated_illustration_when_its_item_is_ticked() {
    let mut n = NewCanvas::sized("x".into(), 640, 480, 150);
    n.illustrated = crate::editor::animating::AnimatedIllustration { on: true, cels: 12, fps: 24 };
    let mut items = new_presets::FIRST_TICKS;
    let without = new_presets::CanvasPreset::of("A".into(), items, &n);
    items[new_presets::ANIMATION] = true;
    let with = new_presets::CanvasPreset::of("B".into(), items, &n);
    let mut plain = NewCanvas::sized("y".into(), 100, 100, 72);
    without.apply(&mut plain);
    assert!(!plain.illustrated.on && without.agrees(&plain) && !with.agrees(&plain));
    with.apply(&mut plain);
    assert_eq!(plain.illustrated, n.illustrated);
}
