//! The phone layout's full pages: New with its forms, Preferences, the export settings and the colour
//! settings, their parts where measured on the phone, every press of the tablet's dialogs among them;
//! their lists, their pop-up slider, their scrolling, the box typed in over the keyboard; a palette's and
//! a menu's fade.

use super::super::mobile::{PX, form, new_page, page, slider};
use super::super::{export_popup, export_presets as ep};
use super::*;

const PHONE: (f32, f32, f32) = (1080.0, 2156.0, 2.056);
/// The pages' own scrolling.
const BODY: ScrollId = ScrollId::Page(page::MAIN);

fn phone_of(w: f32, h: f32, d: f32) -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(1080, 2340, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    r.ui.set_window(&mut r.e, w, h, d, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.frame();
    r
}

/// The phone measured, the dialog `action` opens on it.
fn phone(action: Action) -> Rig {
    let (w, h, d) = PHONE;
    let mut r = phone_of(w, h, d);
    r.ui.act(&mut r.e, &mut r.t, action);
    r.frame();
    r
}

fn tablet(action: Action) -> Rig {
    let mut r = Rig::tablet(1280.0, 900.0);
    r.ui.act(&mut r.e, &mut r.t, action);
    r.frame();
    r
}

fn export(r: &mut Rig, kind: FileKind) {
    r.ui.act(&mut r.e, &mut r.t, Action::Export(kind));
    r.ui.take_requests();
    r.ui.export_chosen(&r.e, "p", "/x/p", kind);
    r.frame();
}

/// Where `hit` takes presses, screen pixels (the last drawn with it).
#[track_caller]
fn px_of(r: &mut Rig, hit: Hit) -> [f32; 4] {
    r.frame();
    let d = r.ui.density;
    let b = r.ui.hits.iter().rev().find(|(_, h)| *h == hit).map(|(b, _)| *b);
    let b = b.unwrap_or_else(|| panic!("{hit:?} isn't shown"));
    [b.x * d, b.y * d, b.w * d, b.h * d]
}

fn shows(r: &mut Rig, hit: Hit) -> bool {
    r.frame();
    r.ui.hits.iter().any(|(_, h)| *h == hit)
}

/// A finger's press at (`x`, `y`) screen pixels and on through `to`, let go there.
#[track_caller]
fn finger(r: &mut Rig, x: f32, y: f32, to: &[(f32, f32)]) {
    let last = to.last().copied().unwrap_or((x, y));
    let path = std::iter::once((Phase::Down, (x, y)))
        .chain(to.iter().map(|p| (Phase::Move, *p)))
        .chain(std::iter::once((Phase::Up, last)));
    for (phase, (x, y)) in path {
        r.clock += 0.05;
        let ev = PointerEvent::new(4, phase, PointerKind::Touch, x, y, 1.0, 0.0, r.clock);
        assert!(r.ui.pointer(&mut r.e, &mut r.t, &ev), "{phase:?} at {x} {y} not taken");
    }
}

#[track_caller]
fn tap(r: &mut Rig, hit: Hit) {
    let [x, y, w, h] = px_of(r, hit);
    finger(r, x + w / 2.0, y + h / 2.0, &[]);
}

fn type_in(r: &mut Rig, id: FieldId, text: &str) {
    tap(r, Hit::Field(id));
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

/// `got` (screen pixels) where the capture has it (its pixels from the page's top), within `by`.
#[track_caller]
fn at(got: [f32; 4], want: [f32; 4], by: f32) {
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() <= by), "{got:?} for {want:?}");
}

/// What the dialog shown offers to press (lists, boxes, checks, buttons), all of list `id` scrolled
/// through.
fn offered(r: &mut Rig, id: ScrollId) -> Vec<Hit> {
    let mut all: Vec<Hit> = Vec::new();
    let mut top = 0.0;
    loop {
        r.ui.scroll_to(id, top);
        r.frame();
        // its presses come after the hold on everything under it (a page's own box as large)
        let from = r.ui.hits.iter().rposition(|(b, h)| *h == Hit::Block && b.w * b.h > 60_000.0);
        let from = from.expect("a dialog holding the window");
        for (_, h) in r.ui.hits.iter().skip(from) {
            let press = matches!(h, Hit::Toggle(_) | Hit::Choice(_) | Hit::Field(_) | Hit::Act(_));
            if press && !all.contains(h) {
                all.push(*h);
            }
        }
        let (content, view) = r.ui.extents.get(&id).copied().unwrap_or((0.0, 0.0));
        if top >= content - view {
            return all;
        }
        top = (top + 60.0).min(content - view);
    }
}

/// The tablet's own ways to what the page has its own way to: its pop-up sliders' ">", its page list, the
/// button to Simple Mode over everything.
fn tablets_own(h: &Hit) -> bool {
    match h {
        Hit::Toggle(ToggleId::WidthPopup) => true,
        Hit::Toggle(ToggleId::Export(k)) => (export_popup::OPEN..=export_popup::LAST).contains(k),
        Hit::Act(Action::PreferencesPage(_) | Action::PickStepper(_) | Action::SimpleMode(_)) => true,
        _ => false,
    }
}

/// Every press the tablet's dialog offers is on the phone's page (but for `but`).
#[track_caller]
fn same_presses(tablet: &mut Rig, its: ScrollId, phone: &mut Rig, what: &str, but: &dyn Fn(&Hit) -> bool) {
    let want = offered(tablet, its);
    let have = offered(phone, BODY);
    assert!(want.len() > 3, "{what}: {want:?}");
    let missing: Vec<&Hit> = want.iter().filter(|h| !tablets_own(h) && !but(h) && !have.contains(h)).collect();
    assert!(missing.is_empty(), "{what}: the page lacks {missing:?}");
}

fn new_of(r: &Rig) -> NewCanvas {
    match &r.ui.dialog {
        Some(Dialog::NewCanvas(n)) => n.clone(),
        d => panic!("{d:?}"),
    }
}

// ---- New ----

#[test]
fn new_is_a_page_with_its_rows_where_measured() {
    let mut r = phone(Action::New);
    assert_eq!(r.ui.dialog_k, 1.0, "laid out for the phone, not fitted");
    // (measured from the page's top, the status bar's 85 px taken off)
    for (hit, want) in [
        (Hit::Choice(ChoiceId::NewKinds), [477.0, 102.0, 563.0, 128.0]),
        (Hit::Choice(ChoiceId::NewTimelapse), [577.0, 256.0, 463.0, 51.0]),
        (Hit::Choice(ChoiceId::NewUnit), [911.0, 333.0, 129.0, 64.0]),
        (Hit::Field(FieldId::DialogName), [40.0, 458.0, 1000.0, 64.0]),
        (Hit::Choice(ChoiceId::NewPreset), [40.0, 583.0, 855.0, 64.0]),
        (Hit::Toggle(ToggleId::NewPreset(0)), [903.0, 583.0, 64.0, 64.0]),
        (Hit::Field(FieldId::DialogWidth), [530.0, 727.0, 379.0, 64.0]),
        (Hit::Field(FieldId::DialogHeight), [530.0, 804.0, 379.0, 64.0]),
        (Hit::Act(Action::DialogSwap), [88.0, 740.0, 51.0, 103.0]),
        (Hit::Choice(ChoiceId::DialogSize), [80.0, 884.0, 920.0, 64.0]),
        (Hit::Field(FieldId::DialogDpi), [530.0, 1360.0, 393.0, 64.0]),
        (Hit::Choice(ChoiceId::DialogDpi), [935.0, 1360.0, 65.0, 64.0]),
        (Hit::Choice(ChoiceId::NewExpression), [530.0, 1437.0, 335.0, 64.0]),
        (Hit::Choice(ChoiceId::WorkingProfile), [530.0, 1743.0, 470.0, 64.0]),
    ] {
        at(px_of(&mut r, hit), want, 3.0);
    }
    // its body runs as far as measured on it scrolled down (2225 px, 1956 of them shown)
    let (content, view) = r.ui.extents.get(&BODY).copied().expect("scrolled");
    assert!((view * PX - 1956.0).abs() < 2.0 && (content * PX - 2225.0).abs() < 3.0, "{content} {view}");
    // the canvas's settings on the darker panel, the page beside it
    let f = r.frame();
    let under = |x: f32, y: f32| super::super::draw::colour_at(&f.shapes, x / PHONE.2, y / PHONE.2, 0) & 0xFF_FFFF;
    let th = r.ui.theme.colours();
    assert_eq!((under(60.0, 1200.0), under(20.0, 1200.0)), (th.list, th.bar));
}

#[test]
fn every_press_of_the_tablets_new_is_on_the_phones_page_in_all_its_forms() {
    use super::super::{animation::AnimAction, story::StoryAction};
    let kinds =
        |h: &Hit| matches!(h, Hit::Act(Action::Story(StoryAction::Kind(_)) | Action::Anim(AnimAction::NewKind(_))));
    let comic = Action::Story(StoryAction::Kind(2));
    let anim = Action::Anim(AnimAction::NewKind(5));
    for (what, kind) in [("illustration", None), ("comic", Some(comic)), ("animation", Some(anim))] {
        let (mut t, mut p) = (tablet(Action::New), phone(Action::New));
        for r in [&mut t, &mut p] {
            if let Some(a) = kind {
                r.ui.act(&mut r.e, &mut r.t, a);
            }
        }
        let its = if what == "comic" { ScrollId::StoryDialog } else { BODY };
        // (the two forms' greyed lines say "not yet" on the tablet, nothing on the phone)
        let but = |h: &Hit| kinds(h) || (what != "illustration" && *h == Hit::Act(Action::NotYet));
        same_presses(&mut t, its, &mut p, what, &but);
        // the strip's other built forms take a press
        let live = offered(&mut p, BODY);
        let live: Vec<&Hit> = live.iter().filter(|h| kinds(h)).collect();
        assert_eq!(live.len(), 2, "{what}: {live:?}");
    }
    // Canvas Properties: no kinds, name or preset, no gap left for them (measured)
    let mut p = phone(Action::CanvasProperties);
    let have = offered(&mut p, BODY);
    assert!(!have.contains(&Hit::Field(FieldId::DialogName)) && !have.contains(&Hit::Choice(ChoiceId::NewKinds)));
    p.ui.scroll_to(BODY, 0.0);
    at(px_of(&mut p, Hit::Choice(ChoiceId::NewUnit)), [911.0, 179.0, 129.0, 64.0], 3.0);
    at(px_of(&mut p, Hit::Field(FieldId::DialogWidth)), [530.0, 305.0, 379.0, 64.0], 3.0);
}

#[test]
fn the_kinds_list_opens_each_form_and_says_what_isnt_built() {
    let mut r = phone(Action::New);
    let pick = |r: &mut Rig, i: u16| {
        // (the strip's mark at its right: the kinds take the presses on them)
        let [x, y, w, h] = px_of(r, Hit::Choice(ChoiceId::NewKinds));
        finger(r, x + w - 15.0, y + h / 2.0, &[]);
        assert!(r.ui.popup.is_some(), "its list");
        tap(r, Hit::PopupItem(i));
        r.frame();
    };
    let kind = |r: &Rig| r.ui.dialog.as_ref().and_then(new_page::shown_kind);
    assert_eq!(kind(&r), Some(0));
    for (i, want) in [(2, 2), (4, 5), (0, 0), (4, 5), (2, 2), (0, 0)] {
        pick(&mut r, i);
        assert_eq!(kind(&r), Some(want), "line {i}");
    }
    // Webtoon isn't built: said as a page, New back under it where it was
    r.ui.scroll_to(BODY, 40.0);
    r.frame();
    pick(&mut r, 1);
    assert_eq!(r.ui.dialog, Some(Dialog::Message(NOT_YET.to_owned())));
    tap(&mut r, Hit::Act(Action::DialogOk));
    r.frame();
    assert_eq!(kind(&r), Some(0));
    assert_eq!(r.ui.scroll.get(&BODY).copied(), Some(40.0), "scrolled as it was");
}

#[test]
fn new_lists_the_phones_presets_and_starts_at_the_screens_size() {
    let mut r = phone(Action::New);
    let n = new_of(&r);
    assert_eq!((n.width, n.height, n.preset()), (1080, 2156, Some(0)));
    tap(&mut r, Hit::Choice(ChoiceId::NewPreset));
    let names = r.ui.popup.as_ref().map(|p| p.items.clone()).expect("the list");
    let want = ["Screen size (1080 x 2156px)", "Square (1080 x 1080px)", "4:3 (1600 x 1200px)", "16:9 (1920 x 1080px)"];
    assert_eq!(names.iter().take(4).map(String::as_str).collect::<Vec<_>>(), want);
    assert_eq!(names.len(), 6);
    // the fourth: its own size, named in the box
    tap(&mut r, Hit::PopupItem(3));
    let n = new_of(&r);
    assert_eq!((n.width, n.height, n.preset()), (1920, 1080, Some(3)));
    // a preset added goes after them
    tap(&mut r, Hit::Toggle(ToggleId::NewPreset(0)));
    assert!(shows(&mut r, Hit::Field(FieldId::DialogName)) && !shows(&mut r, Hit::Field(FieldId::DialogWidth)));
    // (measured: the name's box under its words, the first check 51 px in, the last two not)
    at(px_of(&mut r, Hit::Field(FieldId::DialogName)), [40.0, 137.0, 1000.0, 64.0], 3.0);
    for (k, x, y) in [(0u8, 91.0, 315.0), (3, 91.0, 516.0), (4, 40.0, 583.0)] {
        let got = px_of(&mut r, Hit::Toggle(ToggleId::NewPreset(super::super::new_presets::TICK + k)));
        at([got[0], got[1], 0.0, 0.0], [x, y, 0.0, 0.0], 5.0);
    }
    tap(&mut r, Hit::Act(Action::DialogOk));
    let n = new_of(&r);
    assert_eq!((n.shown_user(), n.preset_names().len()), (Some(0), 7));
    // deleting it is asked as a page: its buttons all the page's width, one over another
    tap(&mut r, Hit::Toggle(ToggleId::NewPreset(1)));
    let [x, y, w, h] = px_of(&mut r, Hit::Act(Action::DialogOk));
    at([x, w, h, 0.0], [67.0, 946.0, 72.0, 0.0], 2.0);
    assert!((1000.0..1100.0).contains(&y), "{y}");
    tap(&mut r, Hit::Act(Action::DialogOk));
    assert_eq!(new_of(&r).preset_names().len(), 6);
    // the tablet's list as it was
    assert_eq!(new_of(&tablet(Action::New)).preset_names().len(), dialog::NEW_PRESETS.len());
}

// ---- the lists ----

#[test]
fn a_pages_list_hangs_under_its_box_at_its_width_or_over_it_and_lights_the_box() {
    let mut r = phone(Action::New);
    let b = px_of(&mut r, Hit::Choice(ChoiceId::NewUnit));
    tap(&mut r, Hit::Choice(ChoiceId::NewUnit));
    // (measured: rows of 50 px from 2 px under the box, as wide as it)
    for i in 0..5u16 {
        at(px_of(&mut r, Hit::PopupItem(i)), [b[0], b[1] + b[3] + 2.0 + 50.0 * f32::from(i), b[2], 50.0], 1.5);
    }
    tap(&mut r, Hit::PopupItem(1));
    assert_eq!(new_of(&r).unit, 1);
    // the box stays rimmed dark after (measured)
    let f = r.frame();
    let lit = form::look(r.ui.theme, r.ui.theme.colours()).lit_rim;
    let rim = f.shapes.iter().any(|s| {
        matches!(s, Shape::Rect { x, y, colour, .. }
            if (x * PHONE.2 - b[0]).abs() < 1.0 && (y * PHONE.2 - b[1]).abs() < 1.0 && colour & 0xFF_FFFF == lit)
    });
    assert!(rim, "the last list's box");
    // at the page's foot: over its box (measured: the export's unit list)
    let mut r = phone_of(PHONE.0, PHONE.1, PHONE.2);
    export(&mut r, FileKind::Webp);
    if let Some(d) = r.ui.dialog.as_mut() {
        d.toggle(ToggleId::Export(dialog::EXPORT_PIXELS));
    }
    r.ui.scroll_to(BODY, 1e6);
    let list = Hit::Choice(ChoiceId::AdjustList(super::super::export_size::UNIT_LIST));
    let y = px_of(&mut r, list)[1];
    let top = r.ui.scroll.get(&BODY).copied().unwrap_or(0.0);
    r.ui.scroll_to(BODY, top - (1940.0 - y) / r.ui.density);
    let b = px_of(&mut r, list);
    assert!(b[1] + b[3] + 5.0 * 50.0 > PHONE.1, "no room under it: {b:?}");
    tap(&mut r, list);
    let last = px_of(&mut r, Hit::PopupItem(4));
    assert!((last[1] + last[3] + 2.0 - b[1]).abs() < 1.5, "{last:?} over {b:?}");
}

// ---- the pop-up slider ----

const WIDTH: FieldId = FieldId::DialogWidth;

fn shown_width(r: &Rig) -> String {
    r.ui.dialog.as_ref().map(|d| d.field(WIDTH)).unwrap_or_default()
}

#[test]
fn a_pages_pop_up_slider_is_twice_the_tablets_by_its_button_and_sets_its_number() {
    let mut r = phone(Action::New);
    let [x, y, w, h] = px_of(&mut r, Hit::Toggle(ToggleId::PageSlider(WIDTH)));
    // (measured: the ">" at 952, its pop-up 195 px wide from 832 whatever the press)
    assert!((x + w / 2.0 - 953.0).abs() < 2.0, "{x} {w}");
    let press = (x + w / 2.0 + 14.0, y + h / 2.0);
    finger(&mut r, press.0, press.1, &[]);
    let s = r.ui.mobile.slider.expect("open");
    let d = r.ui.density;
    let panel = s.panel(r.ui.area);
    at([panel.x * d, panel.w * d, panel.h * d, 0.0], [833.0, 195.0, 391.0, 0.0], 2.0);
    // the knob level with the press
    let track = px_of(&mut r, Hit::Slider(SliderId::PageSlider));
    let place = slider::place(r.ui.dialog.as_ref().expect("New"), WIDTH);
    assert!((track[1] + (1.0 - place) * track[3] - press.1).abs() < 1.5, "{track:?} {place}");
    // its least and its most (measured: 1 to 20000) and the steps (measured: from 1 a big one gives 100, a
    // small one 2)
    let (x, foot) = (track[0] + track[2] / 2.0, track[1] + track[3]);
    finger(&mut r, x, foot - 1.0, &[(x, foot + 300.0)]);
    assert_eq!(shown_width(&r), "1");
    for (k, want) in [(1, "2"), (0, "100"), (3, "1")] {
        tap(&mut r, Hit::Toggle(ToggleId::PageStep(k)));
        assert_eq!(shown_width(&r), want, "step {k}");
    }
    finger(&mut r, x, foot - 1.0, &[(x, track[1] - 300.0)]);
    assert_eq!(shown_width(&r), "20000");
    // a press beside it closes it, the number kept, nothing under it pressed
    finger(&mut r, 300.0, 610.0, &[]);
    assert_eq!((r.ui.mobile.slider, r.ui.popup.is_none()), (None, true));
    assert_eq!(shown_width(&r), "20000");
}

#[test]
fn a_held_greater_than_drags_its_narrow_pop_up_until_let_go() {
    let mut r = phone(Action::New);
    type_in(&mut r, WIDTH, "10000");
    let [x, y, w, h] = px_of(&mut r, Hit::Toggle(ToggleId::PageSlider(WIDTH)));
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    let ev = |r: &mut Rig, phase: Phase, y: f32| {
        r.clock += 0.05;
        let ev = PointerEvent::new(4, phase, PointerKind::Touch, x, y, 1.0, 0.0, r.clock);
        r.ui.pointer(&mut r.e, &mut r.t, &ev);
    };
    ev(&mut r, Phase::Down, y);
    r.ui.set_clock(10.0);
    r.ui.set_clock(10.4);
    assert!(r.ui.mobile.slider.is_none(), "not before half a second");
    r.ui.set_clock(10.5);
    let s = r.ui.mobile.slider.expect("the hold kind");
    let left = s.panel(r.ui.area).x * r.ui.density;
    assert!(s.hold && (left - (x - 12.0)).abs() < 1.5, "{left} for {x}");
    assert!(!shows(&mut r, Hit::Toggle(ToggleId::PageStep(0))), "no step buttons");
    // a quarter of its travel up (329 px): a quarter of the range more
    ev(&mut r, Phase::Move, y - 329.0 / 4.0);
    let v: f32 = shown_width(&r).parse().expect("a number");
    assert!((v - 15_000.0).abs() < 100.0, "{v}");
    ev(&mut r, Phase::Up, y - 329.0 / 4.0);
    assert!(r.ui.mobile.slider.is_none(), "let go: closed, the value kept");
    assert_eq!(shown_width(&r).parse::<f32>().expect("a number"), v);
}

#[test]
fn every_number_with_a_live_greater_than_on_a_page_has_a_slider_that_sets_it() {
    let mut count = 0;
    let pages = [Action::New, Action::Preferences, Action::BlurBorder, Action::ExpandSelection];
    for action in pages {
        let mut r = phone(action);
        if r.ui.dialog.is_none() {
            // (the selection's dialogs ask for a selection)
            r.ui.dialog = Some(match action {
                Action::BlurBorder => Dialog::BlurBorder(1.0, crate::prefs::LengthUnit::Px, None),
                _ => Dialog::selection_change(false),
            });
        }
        for h in offered(&mut r, BODY) {
            let Hit::Toggle(ToggleId::PageSlider(id)) = h else { continue };
            let d = r.ui.dialog.as_ref().expect("open");
            let range = slider::range(d, id).unwrap_or_else(|| panic!("{action:?}: {id:?}"));
            assert!(range.hi > range.lo && range.big >= range.small, "{action:?}: {range:?}");
            let was = d.field(id);
            r.ui.scroll_to(BODY, 0.0);
            r.frame();
            r.ui.flip_page_slider(id);
            assert!(r.ui.mobile.slider.is_some(), "{action:?}: {id:?} opens nothing");
            for k in [0, 3, 1] {
                r.ui.step_page_slider(k);
            }
            let now = r.ui.dialog.as_ref().map(|d| d.field(id)).expect("open");
            assert_ne!(now, was, "{action:?}: {id:?}");
            r.ui.mobile.slider = None;
            count += 1;
        }
    }
    // New's width and height, the hold time and the drag length, the two selection dialogs' widths
    assert_eq!(count, 7);
}

// ---- Preferences ----

#[test]
fn every_number_of_every_page_of_preferences_has_its_slider() {
    let mut numbers = Vec::new();
    for (n, name) in dialog::PREFERENCE_PAGES.iter().enumerate() {
        let mut r = phone(Action::Preferences);
        r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(n as u8));
        r.frame();
        let have = offered(&mut r, BODY);
        for h in &have {
            let Hit::Field(id @ FieldId::Pref(k)) = h else { continue };
            assert!(have.contains(&Hit::Toggle(ToggleId::PageSlider(*id))), "{name}: {k} has no slider");
            numbers.push(*k);
        }
    }
    for k in [crate::prefs_more::UNDO_GAP, dialog::PREF_UNDO_LEVELS, dialog::PREF_SCALE] {
        assert!(numbers.contains(&k), "{k} is on no page: {numbers:?}");
    }
}

#[test]
fn preferences_rows_stand_where_measured() {
    use dialog::{PREF_LENGTH_UNIT, PREF_MIN_DRAG, PREF_TOOL_HOLD, PREF_TOOL_HOLD_MS};
    let mut r = phone(Action::Preferences);
    assert_eq!(r.ui.dialog_k, 1.0);
    for (hit, want) in [
        (Hit::Choice(ChoiceId::PrefsPage), [40.0, 102.0, 1000.0, 64.0]),
        (Hit::Field(FieldId::Pref(PREF_TOOL_HOLD_MS)), [757.0, 312.0, 211.0, 64.0]),
        (Hit::Field(FieldId::Pref(PREF_MIN_DRAG)), [757.0, 456.0, 211.0, 64.0]),
    ] {
        at(px_of(&mut r, hit), want, 3.0);
    }
    let [x, y, _, h] = px_of(&mut r, Hit::Toggle(ToggleId::Pref(PREF_TOOL_HOLD)));
    at([x, y, h, 0.0], [40.0, 245.0, 41.0, 0.0], 2.0);
    // Ruler/Unit: the wells 283 px wide, 90 apart, the units' lists 167 px
    r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(dialog::RULER_PAGE));
    for k in 0..6u8 {
        let want = [757.0, 245.0 + 90.0 * f32::from(k), 283.0, 64.0];
        at(px_of(&mut r, Hit::Act(Action::PrefRulerColour(k))), want, 3.0);
    }
    let [x, _, w, h] = px_of(&mut r, Hit::Choice(ChoiceId::Pref(PREF_LENGTH_UNIT)));
    at([x, w, h, 0.0], [873.0, 167.0, 64.0, 0.0], 3.0);
    // Canvas: every step of the scale list shown, 50 px a row, the page scrolling
    r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(dialog::CANVAS_PAGE));
    at(px_of(&mut r, Hit::Act(Action::PreferencesScale(0))), [40.0, 603.0, 1000.0, 50.0], 1.5);
    at(px_of(&mut r, Hit::Act(Action::PreferencesScale(15))), [40.0, 603.0 + 750.0, 1000.0, 50.0], 1.5);
    // the scale typed and its buttons under it, then the angle's step: as far down as measured
    at(px_of(&mut r, Hit::Field(FieldId::Pref(dialog::PREF_SCALE))), [757.0, 1413.0, 211.0, 65.0], 1.5);
    at(px_of(&mut r, Hit::Act(Action::PreferencesScaleButton(3))), [782.0, 1702.0, 257.0, 64.0], 1.5);
    at(px_of(&mut r, Hit::Field(FieldId::Pref(dialog::PREF_ROTATION_STEP))), [757.0, 1912.0, 211.0, 65.0], 1.5);
}

#[test]
fn every_live_setting_of_the_tablets_preferences_is_on_the_phones_pages() {
    for (n, name) in dialog::PREFERENCE_PAGES.iter().enumerate() {
        let (mut t, mut p) = (tablet(Action::Preferences), phone(Action::Preferences));
        for r in [&mut t, &mut p] {
            r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(n as u8));
        }
        same_presses(&mut t, ScrollId::Preferences, &mut p, name, &|_| false);
        // another page opens at its top
        p.ui.scroll_to(BODY, 1e6);
        p.frame();
        p.ui.choose(&mut p.e, ChoiceId::PrefsPage, (n + 1) % dialog::PREFERENCE_PAGES.len());
        p.frame();
        assert_eq!(p.ui.scroll.get(&BODY).copied(), Some(0.0), "{name}");
    }
}

#[test]
fn a_preference_set_on_the_page_is_kept_and_its_colour_comes_back_to_where_it_was() {
    let mut r = phone(Action::Preferences);
    r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(dialog::CANVAS_PAGE));
    type_in(&mut r, FieldId::Pref(dialog::PREF_ROTATION_STEP), "15");
    r.ui.scroll_to(BODY, 30.0);
    r.frame();
    tap(&mut r, Hit::Act(Action::PrefChecker(1)));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ColourPick(_))), "{:?}", r.ui.dialog);
    type_in(&mut r, FieldId::Adjust(dialog::PICK_HEX as u8), "123456");
    tap(&mut r, Hit::Act(Action::DialogOk));
    r.frame();
    assert!(matches!(&r.ui.dialog, Some(Dialog::Preferences { live, .. }) if live.prefs.checker[1] == 0x123456));
    assert_eq!(r.ui.scroll.get(&BODY).copied(), Some(30.0), "back where it was");
    tap(&mut r, Hit::Act(Action::DialogOk));
    assert_eq!((r.e.prefs().rotation_step, r.e.prefs().checker[1]), (15.0, 0x123456));
}

// ---- the export settings ----

#[test]
fn every_press_of_the_tablets_export_settings_is_on_the_phones_page() {
    use super::super::{export_colour as ec, export_watermark as wm};
    let rigs = || (Rig::tablet(1280.0, 900.0), phone_of(PHONE.0, PHONE.1, PHONE.2));
    let toggle = |r: &mut Rig, k: u8| {
        if let Some(d) = r.ui.dialog.as_mut() {
            d.toggle(ToggleId::Export(k));
        }
    };
    for kind in [FileKind::Png, FileKind::Jpeg, FileKind::Webp, FileKind::Psd, FileKind::Tiff, FileKind::Pdf] {
        let (mut t, mut p) = rigs();
        export(&mut t, kind);
        export(&mut p, kind);
        if kind != FileKind::Pdf {
            // the watermark's settings wait for its tick on the phone (measured), not on the tablet
            assert!(!offered(&mut p, BODY).contains(&Hit::Toggle(ToggleId::Export(wm::OPEN))), "{kind:?}");
        }
        toggle(&mut t, wm::ON);
        toggle(&mut p, wm::ON);
        same_presses(&mut t, BODY, &mut p, &format!("{kind:?}"), &|_| false);
        // the size typed, then the resolution: their boxes live in turn
        for k in [dialog::EXPORT_PIXELS, dialog::EXPORT_DPI] {
            toggle(&mut t, k);
            toggle(&mut p, k);
            same_presses(&mut t, BODY, &mut p, &format!("{kind:?}, {k}"), &|_| false);
        }
    }
    // the pages over it
    for k in [ep::ADD, ep::EDIT, wm::OPEN, ec::OPEN] {
        let (mut t, mut p) = rigs();
        for r in [&mut t, &mut p] {
            export(r, FileKind::Png);
            toggle(r, k);
        }
        let have = offered(&mut p, ScrollId::Page(page::SUB));
        // (the strength's slider under its box is the page's pop-up slider)
        let own = |h: &Hit| tablets_own(h) || *h == Hit::Toggle(ToggleId::Export(wm::STRENGTH_POP));
        let want = offered(&mut t, BODY);
        let missing: Vec<&Hit> = want.iter().filter(|h| !own(h) && !have.contains(h)).collect();
        assert!(missing.is_empty() && want.len() > 3, "page {k}: {missing:?} of {want:?}");
    }
}

#[test]
fn webps_export_rows_stand_where_measured_and_the_size_not_chosen_is_greyed() {
    let mut r = phone_of(PHONE.0, PHONE.1, PHONE.2);
    export(&mut r, FileKind::Webp);
    at(px_of(&mut r, Hit::Choice(ChoiceId::AdjustList(ep::PRESET_LIST))), [40.0, 137.0, 855.0, 64.0], 3.0);
    at(px_of(&mut r, Hit::Toggle(ToggleId::Export(ep::EDIT))), [976.0, 137.0, 64.0, 64.0], 3.0);
    let [x, y, _, h] = px_of(&mut r, Hit::Toggle(ToggleId::Export(dialog::EXPORT_DRAFT)));
    at([x, y, h, 0.0], [40.0, 676.0, 41.0, 0.0], 2.0);
    let [x, _, w, _] = px_of(&mut r, Hit::Choice(ChoiceId::AdjustList(dialog::EXPORT_COLOUR_LIST)));
    at([x, w, 0.0, 0.0], [295.0, 745.0, 0.0, 0.0], 2.0);
    // the quality greyed while it comes first; the scale's box live, the width's not
    let have = offered(&mut r, BODY);
    assert!(!have.contains(&Hit::Field(FieldId::Adjust(0))) && !have.contains(&Hit::Field(FieldId::DialogWidth)));
    assert!(have.contains(&Hit::Field(FieldId::DialogAmount)));
    // the scale typed, then stepped on its pop-up slider
    type_in(&mut r, FieldId::DialogAmount, "50");
    tap(&mut r, Hit::Toggle(ToggleId::PageSlider(FieldId::DialogAmount)));
    tap(&mut r, Hit::Toggle(ToggleId::PageStep(0)));
    let shown = r.ui.dialog.as_ref().map(|d| d.field(FieldId::DialogAmount));
    assert_eq!(shown.as_deref(), Some("60.00"));
}

// ---- the colour settings ----

#[test]
fn the_colour_settings_page_takes_a_colour_from_its_square_its_numbers_and_the_canvas() {
    let mut r = phone_of(PHONE.0, PHONE.1, PHONE.2);
    let start = dialog::ColourPick::new(0x3366CC, ColourTarget::Palette, None);
    r.ui.dialog = Some(Dialog::ColourPick(Box::new(start)));
    r.frame();
    assert_eq!(r.ui.dialog_k, 1.0);
    let colour = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::ColourPick(c)) => c.colour,
        d => panic!("{d:?}"),
    };
    // the square as large as there is room for: more than the tablet's 242 units
    let [x, y, w, h] = px_of(&mut r, Hit::PickSquare);
    assert!(w > 242.0 * r.ui.density && (w - h).abs() < 1.0, "{w} {h}");
    finger(&mut r, x + 5.0, y + 5.0, &[(x - 50.0, y - 50.0)]);
    assert_eq!(colour(&r), 0xFFFFFF, "its top left is white");
    // a number typed, then stepped on its pop-up slider
    type_in(&mut r, FieldId::Adjust(3), "10");
    assert_eq!(colour(&r) >> 16, 10);
    tap(&mut r, Hit::Toggle(ToggleId::PageSlider(FieldId::Adjust(3))));
    tap(&mut r, Hit::Toggle(ToggleId::PageStep(1)));
    assert_eq!(colour(&r) >> 16, 11);
    r.ui.mobile.slider = None;
    // each way shows its picture or its tiles
    for (k, hit) in [(1, Hit::PickRing), (2, Hit::PickDisc), (3, Hit::PickTile(0)), (0, Hit::PickHue)] {
        tap(&mut r, Hit::Act(Action::PickWay(k)));
        assert!(shows(&mut r, hit), "way {k}");
    }
    // the eyedropper: the page makes way for the canvas, a press there takes its colour, the page back
    tap(&mut r, Hit::Act(Action::PickDropper));
    assert!(!shows(&mut r, Hit::Act(Action::DialogOk)), "the canvas shows");
    let (c, d) = (r.ui.canvas_rect(), r.ui.density);
    let (x, y) = ((c.x + c.w / 2.0) * d, (c.y + c.h / 2.0) * d);
    let undo = r.e.can_undo();
    for phase in [Phase::Down, Phase::Up] {
        r.clock += 0.05;
        let ev = PointerEvent::new(4, phase, PointerKind::Touch, x, y, 1.0, 0.0, r.clock);
        // (its lift is nobody's: the canvas gets it, with no press of its own)
        if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
            assert_eq!(phase, Phase::Up);
            r.t.handle(&mut r.e, ev);
        }
    }
    assert_eq!((colour(&r), r.e.can_undo()), (0xFFFFFF, undo), "the paper's, nothing drawn");
    assert!(shows(&mut r, Hit::Act(Action::DialogOk)), "the page again");
}

// ---- scrolling, typing, narrow screens ----

#[test]
fn a_finger_scrolls_a_page_and_a_low_box_typed_in_stands_in_the_upper_half() {
    let mut r = phone(Action::New);
    let before = px_of(&mut r, Hit::Choice(ChoiceId::DialogSize))[1];
    // a drag from a box scrolls, and presses nothing
    let [x, y, w, h] = px_of(&mut r, Hit::Field(FieldId::DialogDpi));
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    finger(&mut r, x, y, &[(x, y - 60.0), (x, y - 100.0)]);
    let after = px_of(&mut r, Hit::Choice(ChoiceId::DialogSize))[1];
    assert!((before - after - 100.0).abs() < 1.5, "{before} {after}");
    assert!(r.ui.field.is_none());
    // the resolution's box is low on the page: typed in, it stands over the keyboard
    assert!(px_of(&mut r, Hit::Field(FieldId::DialogDpi))[1] > PHONE.1 / 2.0);
    tap(&mut r, Hit::Field(FieldId::DialogDpi));
    let f = r.frame().field.expect("typing");
    let b = px_of(&mut r, Hit::Field(FieldId::DialogDpi));
    assert!(b[1] + b[3] < PHONE.1 / 2.0, "{b:?}");
    assert!((f.y * PHONE.2 - b[1]).abs() < 1.0, "the typing field on it");
    r.ui.field_done(&mut r.e, true);
    let back = px_of(&mut r, Hit::Choice(ChoiceId::DialogSize))[1];
    assert!((back - after).abs() < 1.0, "back as scrolled: {back}");
    // one high up stays where it is
    let name = px_of(&mut r, Hit::Field(FieldId::DialogName));
    tap(&mut r, Hit::Field(FieldId::DialogName));
    assert_eq!(px_of(&mut r, Hit::Field(FieldId::DialogName)), name);
}

#[test]
fn on_a_narrow_phone_every_word_keeps_inside_the_screen() {
    // 360 dp across: labels and boxes share their row
    let wide = 360.0;
    let inside = |r: &mut Rig, what: &str| {
        for s in &r.frame().shapes {
            if let Shape::Text { x, w, text, size, align, scale_x, .. } = s {
                let tw = super::super::build::text_width(text, *size) * scale_x.unwrap_or(1.0);
                let left = match align {
                    Align::Left => *x,
                    Align::Centre => x + (w - tw) / 2.0,
                    Align::Right => x + w - tw,
                };
                assert!(left > -0.5 && left + tw < wide + 0.5, "{what}: {text:?} from {left}, {tw} wide");
            }
        }
    };
    let narrow = || phone_of(1080.0, 2300.0, 3.0);
    let mut r = narrow();
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    inside(&mut r, "New");
    let mut r = narrow();
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    for (n, name) in dialog::PREFERENCE_PAGES.iter().enumerate() {
        r.ui.act(&mut r.e, &mut r.t, Action::PreferencesPage(n as u8));
        inside(&mut r, name);
    }
    for kind in [FileKind::Webp, FileKind::Png] {
        let mut r = narrow();
        export(&mut r, kind);
        inside(&mut r, "the export settings");
    }
}

// ---- the palette bar's Quick Access and Material ----

#[test]
fn quick_access_and_the_materials_pop_up_from_the_palette_bar_in_the_light_interfaces_colours() {
    use super::super::Palette;
    for (k, palette, field) in [
        (0, Palette::QuickAccess, Hit::Field(FieldId::QuickSearch)),
        (7, Palette::Material(0), Hit::Field(FieldId::MaterialSearch(0))),
    ] {
        let mut r = phone_of(PHONE.0, PHONE.1, PHONE.2);
        r.ui.theme = ThemeKind::Light;
        r.ui.act(&mut r.e, &mut r.t, Action::BarPalette(k));
        let f = r.frame();
        assert!(shows(&mut r, field), "{palette:?}");
        // nothing on it keeps the dark interface's grey boxes
        let dark = [0x67_6767, 0x58_5858, 0x22_2222];
        let left =
            f.shapes.iter().find(|s| matches!(s, Shape::Rect { colour, .. } if dark.contains(&(colour & 0xFF_FFFF))));
        assert!(left.is_none(), "{palette:?}: {left:?}");
    }
}

// ---- the fade ----

#[test]
fn a_palette_and_a_menu_fade_in_over_a_seventh_of_a_second_and_go_at_once() {
    let mut r = phone_of(PHONE.0, PHONE.1, PHONE.2);
    r.ui.set_clock(5.0);
    let still = r.frame();
    assert_eq!((still.fade_from, still.fade_to, still.fade), (0, 0, 1.0));
    for open in [Action::BarPalette(1), Action::MainMenu] {
        r.ui.act(&mut r.e, &mut r.t, open);
        r.ui.set_clock(6.0);
        let f = r.frame();
        assert!(f.fade_to > f.fade_from && f.fade == 0.0, "{open:?}: nothing of it at first, {}", f.fade);
        assert!(f.fade_to as usize <= f.shapes.len());
        let wake = r.ui.wake_after(&r.e, 6.0).expect("the next frame soon");
        assert!(wake < 0.02, "{wake}");
        r.ui.set_clock(6.1);
        r.ui.set_clock(6.175);
        let half = r.frame().fade;
        assert!((half - 0.5).abs() < 0.05, "{half}");
        r.ui.set_clock(6.3);
        let f = r.frame();
        assert_eq!((f.fade_from, f.fade_to, f.fade), (0, 0, 1.0), "there");
        assert!(r.ui.wake_after(&r.e, 6.3).is_none_or(|w| w > 0.02));
        // away in one frame
        r.ui.act(&mut r.e, &mut r.t, open);
        assert_eq!(r.frame().fade, 1.0);
        r.ui.set_clock(5.0);
    }
}
