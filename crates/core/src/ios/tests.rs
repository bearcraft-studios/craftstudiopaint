use super::keys::Held;
use super::*;

use std::f64::consts::PI;
use std::sync::Arc;

use crate::ui::layout::LayoutKind;
use crate::{Phase, PointerKind, Session};

/// An iPad mini's view, points, and its pixels to one.
const VIEW: (f64, f64) = (1133.0, 744.0);
const SCALE: f64 = 2.0;

fn app() -> (Arc<Session>, Arc<SystemTouches>) {
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.set_viewport((VIEW.0 * SCALE) as f32, (VIEW.1 * SCALE) as f32, SCALE as f32, 0.0, 0.0, 0.0, 0.0);
    s.with_editor(|e| {
        e.add_layer();
    });
    s.ui_frame();
    let touches = SystemTouches::new(Arc::clone(&s));
    touches.set_scale(SCALE);
    (s, touches)
}

/// A touch in the middle of the canvas, moved `x` points right of there, at `time`.
fn touch(kind: PointerKind, phase: Phase, x: f64, time: f64) -> SystemTouch {
    let pen = kind == PointerKind::Pen;
    SystemTouch {
        id: 7,
        phase,
        kind,
        x: VIEW.0 * 0.5 + x,
        y: VIEW.1 * 0.5,
        force: if pen { 1.0 } else { 0.0 },
        most_force: if pen { 4.0 + 1.0 / 6.0 } else { 0.0 },
        altitude: PI / 3.0,
        azimuth: 0.5,
        roll: 0.0,
        radius: if pen { 0.0 } else { 20.0 },
        time,
        expects: None,
    }
}

fn pencil(phase: Phase, x: f64, time: f64) -> SystemTouch {
    touch(PointerKind::Pen, phase, x, time)
}

/// How dark the canvas is: the sum of the layer's alpha.
fn ink(s: &Session) -> u64 {
    s.with_editor(|e| {
        let layer = e.document().layers.last().map(|l| l.pixels.clone()).expect("a layer");
        let b = layer.painted_bounds();
        let at = |x: i32, y: i32| u64::from(layer.pixel(x.unsigned_abs(), y.unsigned_abs())[3]);
        (b.y0..b.y1).map(|y| (b.x0..b.x1).map(|x| at(x, y)).sum::<u64>()).sum()
    })
}

#[test]
fn a_pencils_force_gives_the_pressure_from_none_to_full() {
    let most = 4.0 + 1.0 / 6.0;
    assert_eq!((pressure(0.0, most), pressure(most, most), pressure(9.0, most)), (0.0, 1.0, 1.0));
    // an ordinary press, and harder always more
    assert!((0.38..0.46).contains(&pressure(1.0, most)), "{}", pressure(1.0, most));
    let all: Vec<f32> = (0..=100).map(|k| pressure(f64::from(k) / 100.0 * most, most)).collect();
    assert!(all.is_sorted_by(|a, b| a < b));
    // nothing told of the force: a whole press; nonsense: none
    assert_eq!((pressure(0.0, 0.0), pressure(1.0, f64::NAN), pressure(f64::NAN, most)), (1.0, 1.0, 0.0));
    assert_eq!(pressure(-1.0, most), 0.0);
}

#[test]
fn a_pencil_leans_by_what_it_lacks_of_upright() {
    assert_eq!(tilt(PI / 2.0), 0.0);
    assert!((tilt(PI / 6.0) - (PI / 3.0) as f32).abs() < 1e-6);
    assert_eq!((tilt(-0.1), tilt(2.0)), ((PI / 2.0) as f32, 0.0));
    assert!(tilt(f64::NAN).is_nan());
}

#[test]
fn a_pencil_draws_with_its_force_and_a_finger_moves_the_canvas_with_another() {
    let drawn = |force: f64| {
        let (s, t) = app();
        let at = |phase, x, time| SystemTouch { force, ..pencil(phase, x, time) };
        let down = t.touched(vec![at(Phase::Down, 0.0, 10.0)], 10.0);
        assert!(!down.moving && down.report.is_some() && down.again < 0.0);
        // four samples a report, as a fast Pencil's come
        for k in 0..5 {
            let samples = (0..4).map(|i| at(Phase::Move, f64::from(k * 4 + i) * 3.0, 10.0 + f64::from(k) * 0.016));
            assert!(t.touched(samples.collect(), 10.0 + f64::from(k) * 0.016).moving);
        }
        t.touched(vec![at(Phase::Up, 60.0, 10.1)], 10.1);
        assert!(s.with_editor(|e| !e.stroking()));
        ink(&s)
    };
    let (light, hard) = (drawn(0.3), drawn(4.0));
    assert!(light > 0 && hard > light * 3 / 2, "{light} and {hard}");

    // two fingers apart by twice as much: the canvas twice as large
    let (s, t) = app();
    let was = s.view_map()[0];
    let finger = |id: u64, phase, x| SystemTouch { id, ..touch(PointerKind::Touch, phase, x, 20.0) };
    t.touched(vec![finger(1, Phase::Down, -40.0), finger(2, Phase::Down, 40.0)], 20.0);
    for k in 1..=10 {
        let x = 40.0 + 4.0 * f64::from(k);
        t.touched(vec![finger(1, Phase::Move, -x), finger(2, Phase::Move, x)], 20.0);
    }
    t.touched(vec![finger(1, Phase::Up, -80.0), finger(2, Phase::Up, 80.0)], 20.0);
    let grown = s.view_map()[0] / was;
    assert!((1.6..2.2).contains(&grown), "{grown}");
    assert_eq!(ink(&s), 0);
}

#[test]
fn a_strokes_start_waits_for_the_pencils_first_true_force() {
    let (s, t) = app();
    let guess = |phase, x, time, n| SystemTouch { force: 0.33, expects: Some(n), ..pencil(phase, x, time) };
    let first = t.touched(vec![guess(Phase::Down, 0.0, 5.0, 1)], 5.0);
    assert_eq!(first.report, None);
    assert!((first.again - 0.05).abs() < 1e-9, "{}", first.again);
    assert!(s.with_editor(|e| !e.stroking()));
    // more of it meanwhile, and a finger's touch, which waits for nothing
    let more = t.touched(vec![guess(Phase::Move, 2.0, 5.008, 2), guess(Phase::Move, 4.0, 5.012, 3)], 5.012);
    assert_eq!(more.report, None);
    // an update of some other sample's says nothing of these
    let other = t.known(vec![KnownForce { update: 99, force: 2.0, most_force: 4.0 }], 5.013);
    assert_eq!(other.report, None);
    let begun = t.known(vec![KnownForce { update: 1, force: 2.0, most_force: 4.0 }], 5.016);
    assert!(begun.report.is_some() && !begun.moving && begun.again < 0.0, "{begun:?}");
    assert!(s.with_editor(|e| e.stroking()));
    // from then on nothing waits
    let on = t.touched(vec![guess(Phase::Move, 8.0, 5.02, 4)], 5.02);
    assert!(on.report.is_some() && on.moving);
    t.touched(vec![pencil(Phase::Up, 9.0, 5.03)], 5.03);
    assert!(s.with_editor(|e| !e.stroking()));
    assert!(ink(&s) > 0);
}

/// The samples a stroke waiting for its first true force hands on.
#[test]
fn the_first_true_force_stands_for_the_guesses_before_it() {
    let tap = |update: Option<f64>| {
        let (s, t) = app();
        let down = SystemTouch { force: 0.33, expects: Some(1), ..pencil(Phase::Down, 0.0, 5.0) };
        t.touched(vec![down], 5.0);
        // a lift tells no force: that isn't the press's
        let up = t.touched(vec![SystemTouch { force: 0.0, ..pencil(Phase::Up, 0.5, 5.01) }], 5.01);
        assert_eq!(up.report, None);
        assert_eq!(ink(&s), 0);
        match update {
            Some(force) => t.known(vec![KnownForce { update: 1, force, most_force: 4.0 }], 5.02),
            None => {
                // too early, nothing goes on; then the guess does
                assert_eq!(t.waited(5.03).report, None);
                t.waited(5.051)
            }
        };
        assert!(s.with_editor(|e| !e.stroking()));
        ink(&s)
    };
    let (soft, hard, guessed) = (tap(Some(0.2)), tap(Some(4.0)), tap(None));
    assert!(soft > 0 && soft < guessed && guessed < hard, "{soft}, {guessed}, {hard}");
}

#[test]
fn a_touch_the_system_takes_back_before_its_stroke_began_leaves_nothing() {
    let (s, t) = app();
    t.touched(vec![SystemTouch { expects: Some(1), ..pencil(Phase::Down, 0.0, 5.0) }], 5.0);
    let gone = t.touched(vec![pencil(Phase::Cancel, 0.0, 5.01)], 5.01);
    assert_eq!((gone.report, gone.again), (None, -1.0));
    assert_eq!(t.waited(6.0).report, None);
    // and one let go of as the canvas goes away
    t.touched(vec![SystemTouch { expects: Some(2), ..pencil(Phase::Down, 0.0, 7.0) }], 7.0);
    t.forget();
    assert_eq!(t.waited(8.0).report, None);
    assert_eq!(ink(&s), 0);
    assert!(s.with_editor(|e| !e.stroking()));
}

#[test]
fn two_taps_on_the_pencil_take_the_eraser_and_give_it_back() {
    let (s, t) = app();
    let tool = || s.tool_state().tool;
    let first = tool();
    assert_ne!(first, "Eraser");
    t.tapped_twice();
    assert_eq!(tool(), "Eraser");
    t.tapped_twice();
    assert_eq!(tool(), first);
    // the eraser chosen in the palette, never by the Pencil: back to the pen
    assert!(s.with_editor(|e| e.select_tool_named("Eraser")));
    t.tapped_twice();
    assert_eq!(tool(), "Pen");
}

#[test]
fn keys_go_by_what_the_layout_types_and_the_others_by_their_place() {
    let name = |usage: u32, typed: &str| key_name(usage, typed.to_owned());
    let is = |usage, typed, want: &str| assert_eq!(name(usage, typed).as_deref(), Some(want), "{usage:#x} {typed:?}");
    is(0x04, "a", "A");
    // the same key on a French keyboard, whose digits are typed with Shift
    is(0x04, "q", "Q");
    is(0x1E, "&", "1");
    is(0x27, "à", "0");
    is(0x2E, "=", "Plus");
    is(0x2D, "_", "Minus");
    is(0x2F, "{", "BracketLeft");
    is(0x1F, "@", "At");
    is(0x28, "\r", "Enter");
    is(0x29, "UIKeyInputEscape", "Escape");
    is(0x2A, "\u{8}", "Backspace");
    is(0x4C, "", "Delete");
    is(0x50, "UIKeyInputLeftArrow", "ArrowLeft");
    is(0x3A, "", "F1");
    is(0x45, "", "F12");
    is(0x59, "", "1");
    is(0x61, "9", "9");
    // held keys and the rest have no name of their own
    for none in [0x2C, 0x39, 0xE0, 0xE1, 0xE7, 0, u32::MAX] {
        assert_eq!(name(none, ""), None, "{none:#x}");
    }
    // each is a name the shortcuts know
    for usage in 0x04..=0x52 {
        let Some(n) = name(usage, "") else { continue };
        let known = crate::shortcuts::Keys::new(&n, true, false, false).is_some();
        assert!(known || matches!(n.as_str(), "Enter" | "Escape"), "{n}");
    }
}

const CMD: u32 = 0xE3;
const RIGHT_CMD: u32 = 0xE7;
const NONE: SystemModifiers = SystemModifiers { shift: false, control: false, option: false, command: false };
const COMMAND: SystemModifiers = SystemModifiers { command: true, ..NONE };

/// The key `usage` typing `typed`, the system naming `with` held.
fn press(usage: u32, typed: &str, with: SystemModifiers) -> SystemKey {
    SystemKey { usage, characters: typed.to_owned(), with }
}

/// A short stroke of the Pencil from `time` on; how much more ink there is after it.
fn stroke(s: &Session, t: &SystemTouches, time: f64) -> u64 {
    let was = ink(s);
    t.touched(vec![pencil(Phase::Down, 0.0, time)], time);
    for k in 1..=8 {
        let now = time + f64::from(k) * 0.008;
        t.touched(vec![pencil(Phase::Move, f64::from(k) * 6.0, now)], now);
    }
    t.touched(vec![pencil(Phase::Up, 48.0, time + 0.08)], time + 0.08);
    ink(s).saturating_sub(was)
}

#[test]
fn the_pencil_draws_on_after_an_undo_by_keys() {
    let z = |with| press(0x1D, "z", with);
    let cmd = |with| press(CMD, "", with);
    // what the system tells as the keys are let go: Z's let-go names Command, held when Z went down
    let let_go: [(&str, Vec<Vec<SystemKey>>); 4] = [
        ("z first", vec![vec![z(COMMAND)], vec![cmd(NONE)]]),
        ("command first", vec![vec![cmd(NONE)], vec![z(COMMAND)]]),
        ("both at once", vec![vec![cmd(NONE), z(COMMAND)]]),
        ("both at once, z first", vec![vec![z(COMMAND), cmd(COMMAND)]]),
    ];
    for (how, reports) in let_go {
        let (s, t) = app();
        let k = SystemKeyboard::new(Arc::clone(&s));
        assert!(stroke(&s, &t, 1.0) > 0, "{how}");
        k.pressed(vec![cmd(COMMAND)]);
        let told = k.pressed(vec![z(COMMAND)]);
        assert_eq!(told, KeysTold { taken: vec![true], changed: true }, "{how}");
        assert_eq!(ink(&s), 0, "{how}: undone");
        for keys in reports {
            k.let_go(keys);
        }
        assert_eq!(k.state.lock().held, Held::default(), "{how}");
        assert!(stroke(&s, &t, 3.0) > 0, "{how}: the pencil draws nothing");
    }
}

#[test]
fn keys_held_are_known_by_their_own_press_and_let_go() {
    let (s, _t) = app();
    let k = SystemKeyboard::new(s);
    let held = |k: &SystemKeyboard| {
        let h = k.state.lock().held.keys();
        (h.space, h.shift, h.ctrl, h.alt)
    };
    let nothing = (false, false, false, false);
    let ctrl = (false, false, true, false);
    // both of a kind down: held until the second is let go
    k.pressed(vec![press(CMD, "", COMMAND)]);
    k.pressed(vec![press(RIGHT_CMD, "", COMMAND)]);
    k.let_go(vec![press(CMD, "", COMMAND)]);
    assert_eq!(held(&k), ctrl);
    k.let_go(vec![press(RIGHT_CMD, "", NONE)]);
    assert_eq!(held(&k), nothing);
    // Space is the app's own; the modifier keys are the system's too
    let told = k.pressed(vec![press(0x2C, " ", NONE), press(0xE1, "", NONE), press(0xE2, "", NONE)]);
    assert_eq!(told, KeysTold { taken: vec![true, false, false], changed: false });
    assert_eq!(held(&k), (true, true, false, true));
    k.let_go(vec![press(0xE1, "", NONE), press(0xE2, "", NONE), press(0x2C, " ", NONE)]);
    assert_eq!(held(&k), nothing);
    // held before the app had the keys: known by the next key, let go by its own let-go
    k.pressed(vec![press(0x04, "a", COMMAND)]);
    assert_eq!(held(&k), ctrl);
    k.let_go(vec![press(0x04, "a", COMMAND)]);
    assert_eq!(held(&k), ctrl);
    k.let_go(vec![press(CMD, "", NONE)]);
    assert_eq!(held(&k), nothing);
    // let go where the app didn't see it: known by the next key
    k.pressed(vec![press(CMD, "", COMMAND)]);
    k.pressed(vec![press(0x05, "b", NONE)]);
    assert_eq!(held(&k), nothing);
    // a modifier key and another in one report are held together, whatever is named with them
    k.pressed(vec![press(0x05, "b", NONE), press(0xE1, "", NONE)]);
    assert_eq!(held(&k), (false, true, false, false));
    // the window lets go of them all
    k.forget();
    assert_eq!(held(&k), nothing);
}

#[test]
fn a_key_whose_let_go_never_came_is_let_go_by_a_touch() {
    let (s, t) = app();
    let k = SystemKeyboard::new(Arc::clone(&s));
    // until the system names keys with a touch nothing is made of its silence
    k.pressed(vec![press(CMD, "", COMMAND)]);
    k.touched(NONE);
    assert!(k.state.lock().held.keys().ctrl);
    k.touched(COMMAND);
    assert!(k.state.lock().held.keys().ctrl);
    // its let-go kept by the system (another app's switcher): the pencil draws all the same
    k.touched(NONE);
    assert!(!k.state.lock().held.keys().ctrl);
    assert!(stroke(&s, &t, 1.0) > 0);
}

#[test]
fn a_field_typed_in_has_the_keys_but_theirs_let_go_there_are_let_go() {
    let (s, _t) = app();
    let k = SystemKeyboard::new(Arc::clone(&s));
    k.pressed(vec![press(CMD, "", COMMAND)]);
    s.with(|st| st.ui.field = Some((crate::ui::FieldId::DialogName, String::new())));
    assert!(s.typing());
    let told = k.pressed(vec![press(0x1D, "z", COMMAND), press(0x2C, " ", COMMAND)]);
    assert_eq!(told, KeysTold { taken: vec![false, false], changed: false });
    assert_eq!(k.let_go(vec![press(CMD, "", NONE)]).taken, vec![false]);
    assert_eq!(k.state.lock().held, Held::default());
}

#[test]
fn a_scroll_of_a_wheels_notch_is_one() {
    assert_eq!((scroll_notches(120.0), scroll_notches(-60.0), scroll_notches(f64::NAN)), (1.0, -0.5, 0.0));
}

#[test]
fn ipads_take_the_tablets_layout_and_iphones_the_phones() {
    use crate::ui::layouts::DeviceClass;
    let class = |model: &str, w, h, scale| DeviceClass::of(&device_facts(model.to_owned(), w, h, scale));
    // the smallest and the largest, either way up
    assert_eq!(class("iPad14,1", 1488, 2266, 2.0), DeviceClass::Tablet);
    assert_eq!(class("iPad16,1", 2266, 1488, 2.0), DeviceClass::Tablet);
    assert_eq!(class("iPad11,1", 1536, 2048, 2.0), DeviceClass::Tablet);
    assert_eq!(class("iPad16,6", 2064, 2752, 2.0), DeviceClass::Tablet);
    assert_eq!(class("iPhone16,2", 1290, 2796, 3.0), DeviceClass::Phone);
    assert_eq!(class("iPhone14,6", 750, 1334, 2.0), DeviceClass::Phone);
    let mini = device_facts("iPad14,1".into(), 1488, 2266, 2.0);
    assert_eq!((mini.dpi_x, mini.dpi_y, mini.brand.as_str()), (326.0, 326.0, "Apple"));
    // a small one of a year to come, by its pixels
    assert_eq!(device_facts("iPad99,1".into(), 2266, 1488, 2.0).dpi_x, 326.0);
    assert_eq!(device_facts("iPad13,4".into(), 1668, 2388, 2.0).dpi_x, 264.0);
}

#[test]
fn the_systems_heat_is_told_in_the_logs_steps() {
    assert_eq!([-1, 0, 1, 2, 3, 9].map(heat), [0, 0, 1, 3, 4, 4]);
}

#[test]
fn files_are_made_under_plain_names() {
    let plain = |n: &str| plain_file_name(n.to_owned());
    assert_eq!(plain("Illustration 2026-12-24.craft"), "Illustration 2026-12-24.craft");
    assert_eq!(plain("a/b:c\\d\ne.png"), "a-b-c-d-e.png");
    assert_eq!(plain(" ..hidden.psd"), "hidden.psd");
    assert_eq!((plain(""), plain("...")), ("Untitled".into(), "Untitled".into()));
    // cut between letters, its ending kept
    let long = plain(&format!("{}.clip", "絵".repeat(300)));
    assert!(long.len() <= 200 && long.ends_with("絵.clip"), "{long}");
    assert_eq!(numbered_file_name("Page.png".into(), 0), "Page.png");
    assert_eq!(numbered_file_name("Page 1.2.png".into(), 2), "Page 1.2 (2).png");
    assert_eq!(numbered_file_name("Page".into(), 3), "Page (3)");
}

#[test]
fn a_works_files_stay_in_its_folder() {
    let steps = |n: &str| steps_in_folder(n.to_owned());
    assert_eq!(steps("Comic/page0001.clip"), ["Comic", "page0001.clip"]);
    assert_eq!(steps("../../Comic/./page.clip"), ["Comic", "page.clip"]);
    assert_eq!(steps("/a//b"), ["a", "b"]);
    assert!(steps("..").is_empty() && steps("").is_empty());
}

#[test]
fn tool_files_are_told_from_documents_by_their_names() {
    for tool in ["Ink.sut", "Set.SUTG", "Brushes.abr", "all.Zip"] {
        assert!(is_tool_file(tool.to_owned()), "{tool}");
    }
    for document in ["Page.clip", "Drawing.craft", "photo.png", "sut", "a.sut.png"] {
        assert!(!is_tool_file(document.to_owned()), "{document}");
    }
}

#[test]
fn a_file_in_the_apps_own_folder_is_found_after_an_update() {
    let now = |place: &str| {
        super::place_after_update(place.to_owned(), "/var/mobile/Containers/Data/Application/BBBB-22".to_owned())
    };
    assert_eq!(
        now("file:///private/var/mobile/Containers/Data/Application/AAAA-11/Documents/my%20page.craft").as_deref(),
        Some("file:///private/var/mobile/Containers/Data/Application/BBBB-22/Documents/my%20page.craft")
    );
    // where it is already, and files elsewhere
    assert_eq!(now("file:///private/var/mobile/Containers/Data/Application/BBBB-22/Documents/a.craft"), None);
    assert_eq!(now("file:///private/var/mobile/Library/Mobile%20Documents/a.craft"), None);
    assert_eq!(now("file:///private/var/mobile/Containers/Shared/AppGroup/AAAA-11/a.craft"), None);
}
