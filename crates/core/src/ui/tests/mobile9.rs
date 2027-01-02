//! The edge keyboard's keys under a finger, a pen and a mouse, on a phone and a tablet; what the phone's
//! palettes and Select tool are dragged by; Modifier Key Settings and Command Bar Settings as phone pages.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::geom::Vec2;

use super::super::bar_settings::{self, Bar, BarSettings};
use super::super::edge::{EdgeKey, ModifierMode};
use super::super::mobile::{self, form, menu, page, tool_page};
use super::super::modifier_keys::{self, ModifierKeysDialog};
use super::super::quick_access::QuickAction;
use super::*;
use crate::modkeys::{self, Process, TempTool};
use crate::touch::HeldKeys;

const KINDS: [PointerKind; 3] = [PointerKind::Touch, PointerKind::Pen, PointerKind::Mouse];
const MODES: [ModifierMode; 2] = [ModifierMode::Push, ModifierMode::Toggle];

/// The app on a small phone (720 x 1200 px) or on a tablet, a canvas of 600 x 600.
fn app(phone: bool) -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(600, 600, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 1.0,
    };
    if phone {
        r.ui.set_window(&mut r.e, 720.0, 1200.0, 1.36, [0.0; 4]);
        r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    } else {
        r.ui.set_window(&mut r.e, 1280.0, 800.0, 1.25, [0.0; 4]);
    }
    // (the bars that come up beside a selection or a line would stand in the strokes' way)
    (r.ui.selection_launcher, r.ui.object_launcher) = (false, false);
    r.frame();
    assert_eq!(r.ui.on_phone(), phone);
    r
}

/// One event through the door the apps use: the interface first, what it leaves the canvas's.
fn send(r: &mut Rig, id: u64, kind: PointerKind, phase: Phase, at: Vec2) -> bool {
    r.clock += 0.02;
    r.ui.set_clock(r.clock);
    let ev = PointerEvent::new(id, phase, kind, at.x, at.y, 1.0, 0.0, r.clock);
    let took = r.ui.pointer(&mut r.e, &mut r.t, &ev);
    if !took {
        r.t.handle(&mut r.e, ev);
        r.ui.canvas_menu_from(&mut r.t);
    }
    took
}

/// Pointer `kind` pressed at the first of `way` (screen pixels), moved through the rest and lifted.
fn stroke(r: &mut Rig, kind: PointerKind, way: &[Vec2]) {
    let id = 3 + kind as u64;
    assert!(!send(r, id, kind, Phase::Down, way[0]), "the interface took the press at {:?}", way[0]);
    for w in way.windows(2) {
        for k in 1..=8 {
            send(r, id, kind, Phase::Move, w[0].lerp(w[1], k as f32 / 8.0));
        }
    }
    send(r, id, kind, Phase::Up, way[way.len() - 1]);
    // (the next press is no double tap of this one)
    r.clock += 2.0;
}

/// The edge keyboard with its keys shown by a tap on its button.
fn keyboard(r: &mut Rig, mode: ModifierMode) {
    r.ui.edge.mode = mode;
    r.ui.edge_laid();
    let k = r.ui.edge_scale();
    let b = r.ui.edge.button(r.ui.edge_area().scaled(1.0 / k));
    let at = Vec2::new(b.x + 12.0, b.y + b.h / 2.0) * (k * r.ui.density);
    assert!(send(r, 90, PointerKind::Touch, Phase::Down, at) && send(r, 90, PointerKind::Touch, Phase::Up, at));
    assert!(r.ui.edge.open);
    r.frame();
}

/// Where the edge keyboard's `key` is, screen pixels.
fn key_at(r: &mut Rig, key: EdgeKey) -> Vec2 {
    r.ui.edge_laid();
    let k = r.ui.edge_scale();
    let keys = r.ui.edge.keys(r.ui.edge_area().scaled(1.0 / k));
    let b = keys.iter().find(|(q, _)| *q == key).unwrap_or_else(|| panic!("{key:?} isn't shown")).1;
    Vec2::new(b.x + b.w / 2.0, b.y + b.h / 2.0) * (k * r.ui.density)
}

/// Fingers put on `keys` (held, or tapped on where a tap latches them), or taken off them again.
fn hold(r: &mut Rig, keys: &[EdgeKey], on: bool) {
    let toggle = r.ui.edge.mode == ModifierMode::Toggle;
    for (i, key) in keys.iter().enumerate() {
        let (id, at) = (50 + i as u64, key_at(r, *key));
        if on || toggle {
            assert!(send(r, id, PointerKind::Touch, Phase::Down, at), "{key:?}");
        }
        if !on || toggle {
            assert!(send(r, id, PointerKind::Touch, Phase::Up, at), "{key:?}");
        }
    }
    let held = |k: EdgeKey| on && keys.contains(&k);
    let want = HeldKeys {
        ctrl: held(EdgeKey::Ctrl),
        shift: held(EdgeKey::Shift),
        alt: held(EdgeKey::Alt),
        space: held(EdgeKey::Space),
    };
    assert_eq!(r.t.keys, want);
    r.clock += 2.0;
}

/// The ink on the layer in hand at screen point `at`.
fn ink(r: &Rig, at: Vec2) -> u8 {
    let p = r.e.screen_to_canvas(at).expect("on the screen");
    r.e.document().layer(r.e.layer()).map_or(0, |l| l.pixels.pixel(p.x as u32, p.y as u32)[3])
}

/// Every pair of keys as shipped, done by pointer `kind` with a pen in hand; `press`: puts keys down and up.
fn every_pair(new: &dyn Fn() -> Rig, press: &dyn Fn(&mut Rig, &[EdgeKey], bool), kind: PointerKind, what: &str) {
    use EdgeKey::{Alt, Ctrl, Shift, Space};
    let v = Vec2::new;
    let untouched = |r: &Rig, keys: &str| assert!(!r.e.can_undo(), "{what}: {keys} drew or changed something");
    let origin = |r: &Rig| r.e.to_screen().apply(Vec2::ZERO);

    // Space: the hand
    let mut r = new();
    let c = r.e.view_centre();
    let before = origin(&r);
    press(&mut r, &[Space], true);
    stroke(&mut r, kind, &[c, c + v(40.0, -30.0)]);
    assert!(origin(&r).distance(before + v(40.0, -30.0)) < 1.5, "{what}: Space moves the canvas");
    untouched(&r, "Space");
    // let go: the same drag draws
    press(&mut r, &[Space], false);
    stroke(&mut r, kind, &[c, c + v(60.0, 0.0)]);
    assert!(r.e.can_undo() && ink(&r, c + v(30.0, 0.0)) > 0, "{what}: no key held draws");

    // Shift + Space: the canvas turned round its middle
    let mut r = new();
    press(&mut r, &[Shift, Space], true);
    stroke(&mut r, kind, &[c + v(90.0, 0.0), c + v(64.0, 64.0), c + v(0.0, 90.0)]);
    assert!((r.e.rotation_degrees() - 90.0).abs() < 3.0, "{what}: {} degrees", r.e.rotation_degrees());
    untouched(&r, "Shift + Space");

    // Ctrl + Space and a press: nearer; Alt + Space: farther
    for (key, nearer) in [(Ctrl, true), (Alt, false)] {
        let mut r = new();
        let z = r.e.zoom();
        press(&mut r, &[key, Space], true);
        stroke(&mut r, kind, &[c]);
        assert!(
            if nearer { r.e.zoom() > z } else { r.e.zoom() < z },
            "{what}: {key:?} + Space, {} from {z}",
            r.e.zoom()
        );
        untouched(&r, "a zoom");
    }

    // Alt: the colour under the press
    let mut r = new();
    r.e.set_colour(Rgba::from_rgb_hex(0x102030));
    press(&mut r, &[Alt], true);
    stroke(&mut r, kind, &[c]);
    assert_eq!(r.e.colour().rgb_hex(), 0xFF_FFFF, "{what}: Alt takes the paper's colour");
    untouched(&r, "Alt");

    // Ctrl + Alt and a drag across: the brush's size
    let mut r = new();
    let size = r.e.settings().size_px();
    press(&mut r, &[Ctrl, Alt], true);
    stroke(&mut r, kind, &[c, c + v(40.0, 0.0)]);
    let want = size + 40.0 / r.e.zoom();
    assert!((r.e.settings().size_px() - want).abs() < 0.6, "{what}: {} for {want}", r.e.settings().size_px());
    untouched(&r, "Ctrl + Alt");

    // Shift: a straight line from the press to the lift, the way there left out
    let mut r = new();
    press(&mut r, &[Shift], true);
    stroke(&mut r, kind, &[c - v(100.0, 0.0), c - v(0.0, 120.0), c + v(100.0, 0.0)]);
    assert!(ink(&r, c) > 0 && ink(&r, c + v(80.0, 0.0)) > 0, "{what}: Shift lays a straight line");
    assert_eq!((ink(&r, c - v(0.0, 120.0)), r.e.history_done()), (0, 1), "{what}: Shift");

    // Ctrl + Shift: the layer drawn where it is pressed
    let mut r = new();
    let first = r.e.layer();
    stroke(&mut r, kind, &[c - v(60.0, 0.0), c + v(60.0, 0.0)]);
    let second = r.e.add_layer();
    assert_eq!(r.e.layer(), second);
    let steps = r.e.history_done();
    press(&mut r, &[Ctrl, Shift], true);
    stroke(&mut r, kind, &[c]);
    assert_eq!((r.e.layer(), r.e.history_done()), (first, steps), "{what}: Ctrl + Shift picks the layer");

    // Ctrl: the object tool on a vector line. As with the tool itself the first press on it picks it, where
    // it is, and a drag from inside its box moves it, as one step that Undo takes back; where there is
    // none, nothing
    let mut r = new();
    r.e.add_vector_layer();
    stroke(&mut r, kind, &[c - v(100.0, 0.0), c + v(100.0, 0.0)]);
    let (steps, layer) = (r.e.history_done(), r.e.layer());
    let lines = |r: &Rig| r.e.document().layer(layer).map_or(0, |l| l.strokes.len());
    assert_eq!(lines(&r), 1);
    press(&mut r, &[Ctrl], true);
    stroke(&mut r, kind, &[c, c + v(0.0, 70.0)]);
    assert!(r.e.picked().is_some_and(|p| p.layer == layer && p.lines == [0]), "{what}: Ctrl picks the line");
    assert_eq!((lines(&r), r.e.history_done()), (1, steps), "{what}: picked, not changed");
    assert!(ink(&r, c) > 0 && ink(&r, c + v(0.0, 70.0)) == 0, "{what}: picked where it is");
    // (in the box, clear of the line's points and of the box's handles)
    let inside = c + v(50.0, 15.0 * r.ui.density);
    stroke(&mut r, kind, &[inside, inside + v(0.0, 70.0)]);
    assert_eq!((lines(&r), r.e.history_done()), (1, steps + 1), "{what}: Ctrl moves the line");
    for x in [-80.0, 0.0, 80.0] {
        let (was, is) = (ink(&r, c + v(x, 0.0)), ink(&r, c + v(x, 70.0)));
        assert!(was == 0 && is > 0, "{what}: the whole line went with the drag: {was} and {is} at {x}");
    }
    stroke(&mut r, kind, &[c - v(0.0, 150.0), c - v(40.0, 150.0)]);
    assert_eq!((lines(&r), r.e.history_done()), (1, steps + 1), "{what}: Ctrl beside the line draws nothing");
    assert!(r.e.picked().is_none() && r.e.undo(), "{what}");
    assert!(ink(&r, c) > 0 && ink(&r, c + v(0.0, 70.0)) == 0, "{what}: Undo takes the line back");
    assert_eq!((lines(&r), r.e.history_done()), (1, steps), "{what}: in one step");
}

#[test]
fn the_edge_keys_do_their_jobs_under_a_finger_a_pen_and_a_mouse_held_and_latched() {
    for phone in [true, false] {
        for mode in MODES {
            for kind in KINDS {
                let new = || {
                    let mut r = app(phone);
                    keyboard(&mut r, mode);
                    r
                };
                every_pair(&new, &hold, kind, &format!("phone {phone}, {mode:?}, {kind:?}"));
            }
        }
    }
}

#[test]
fn a_keyboards_own_keys_do_the_same_on_the_desktop() {
    let press = |r: &mut Rig, keys: &[EdgeKey], on: bool| {
        let held = |k: EdgeKey| on && keys.contains(&k);
        let keys = HeldKeys {
            ctrl: held(EdgeKey::Ctrl),
            shift: held(EdgeKey::Shift),
            alt: held(EdgeKey::Alt),
            space: held(EdgeKey::Space),
        };
        r.t.set_keys(&mut r.e, keys);
    };
    let new = || {
        let mut r = Rig {
            e: Editor::new(Document::new(600, 600, 72)),
            t: Touches::default(),
            ui: Ui::new(LayoutKind::Desktop, true),
            clock: 1.0,
        };
        r.ui.set_window(&mut r.e, 1707.0, 1019.0, 1.0, [0.0; 4]);
        (r.ui.selection_launcher, r.ui.object_launcher) = (false, false);
        r.frame();
        r
    };
    for kind in KINDS {
        every_pair(&new, &press, kind, &format!("the desktop, {kind:?}"));
    }
}

#[test]
fn a_finger_that_doesnt_draw_does_what_the_keys_say_and_nothing_without_them() {
    let mut r = app(true);
    keyboard(&mut r, ModifierMode::Toggle);
    r.t.settings.finger_drawing = false;
    // a swipe set to nothing: without keys a finger does nothing at all
    let mut p = r.e.prefs().clone();
    p.modifier_keys.set(None, modkeys::SINGLE_SWIPE, Process::None);
    r.e.set_prefs(p);
    let v = Vec2::new;
    let c = r.e.view_centre();
    let origin = |r: &Rig| r.e.to_screen().apply(Vec2::ZERO);
    let was = origin(&r);
    stroke(&mut r, PointerKind::Touch, &[c, c + v(50.0, 20.0)]);
    assert!(origin(&r).distance(was) < 0.01 && !r.e.can_undo());
    hold(&mut r, &[EdgeKey::Space], true);
    stroke(&mut r, PointerKind::Touch, &[c, c + v(50.0, 20.0)]);
    let by = origin(&r) - was;
    // (from where it was seen to move)
    assert!(by.x > 30.0 && by.x < 51.0 && by.y > 10.0 && by.y < 21.0, "moved by {by:?}");
    hold(&mut r, &[EdgeKey::Space], false);
    r.e.set_colour(Rgba::from_rgb_hex(0x102030));
    hold(&mut r, &[EdgeKey::Alt], true);
    stroke(&mut r, PointerKind::Touch, &[c]);
    assert_eq!(r.e.colour().rgb_hex(), 0xFF_FFFF, "a tap takes the colour");
    hold(&mut r, &[EdgeKey::Alt], false);
    // Shift's straight line is drawing: not a finger's
    hold(&mut r, &[EdgeKey::Shift], true);
    stroke(&mut r, PointerKind::Touch, &[c, c + v(80.0, 0.0)]);
    assert!(!r.e.can_undo());
}

#[test]
fn two_fingers_still_zoom_with_a_key_latched_and_leave_nothing_behind() {
    let v = Vec2::new;
    for keys in [&[EdgeKey::Space][..], &[EdgeKey::Alt], &[EdgeKey::Ctrl], &[EdgeKey::Shift, EdgeKey::Space]] {
        let mut r = app(true);
        keyboard(&mut r, ModifierMode::Toggle);
        r.e.set_colour(Rgba::from_rgb_hex(0x102030));
        hold(&mut r, keys, true);
        let (c, z) = (r.e.view_centre(), r.e.zoom());
        let touch = PointerKind::Touch;
        send(&mut r, 7, touch, Phase::Down, c - v(50.0, 0.0));
        send(&mut r, 8, touch, Phase::Down, c + v(50.0, 0.0));
        for k in 1..=10 {
            let by = v(10.0 * k as f32, 0.0);
            send(&mut r, 7, touch, Phase::Move, c - v(50.0, 0.0) - by);
            send(&mut r, 8, touch, Phase::Move, c + v(50.0, 0.0) + by);
            // the canvas follows once both places are in, as the session has it before each frame
            r.t.settle(&mut r.e);
        }
        send(&mut r, 7, touch, Phase::Up, c - v(150.0, 0.0));
        send(&mut r, 8, touch, Phase::Up, c + v(150.0, 0.0));
        assert!(r.e.zoom() > z * 1.8, "{keys:?}: {} from {z}", r.e.zoom());
        assert!(!r.e.can_undo() && !r.e.stroking(), "{keys:?}");
        // the next finger does what the keys say again
        hold(&mut r, keys, false);
        r.clock += 2.0;
        stroke(&mut r, touch, &[c, c + v(40.0, 0.0)]);
        assert!(r.e.can_undo(), "{keys:?}: let go, a finger draws");
    }
}

#[test]
fn a_selections_keys_add_take_and_move_under_a_finger() {
    let v = Vec2::new;
    for mode in MODES {
        let mut r = app(true);
        keyboard(&mut r, mode);
        let c = r.e.view_centre();
        let touch = PointerKind::Touch;
        // ink to move, then a selection round it
        stroke(&mut r, touch, &[c - v(120.0, 0.0), c - v(80.0, 0.0)]);
        assert!(r.e.select_tool_named("Selection area"));
        let subs = r.e.tools().group().map(|g| g.sub_tools.iter().position(|s| s.name == "Lasso"));
        let lasso = subs.flatten().expect("the lasso");
        r.e.tools_mut().select_sub_tool(lasso);
        let has = |r: &Rig, at: Vec2| {
            let p = r.e.screen_to_canvas(at).expect("on the screen");
            r.e.selection().is_some_and(|s| s.selection.at(p.x as i32, p.y as i32) > 127)
        };
        let (left, right) = (c - v(100.0, 0.0), c + v(100.0, 0.0));
        let round = |r: &mut Rig, at: Vec2, by: f32| {
            let way = [v(-by, -by), v(by, -by), v(by, by), v(-by, by), v(-by, -by)].map(|o| at + o);
            stroke(r, touch, &way);
        };
        round(&mut r, left, 45.0);
        assert!(has(&r, left) && !has(&r, right), "{mode:?}");
        hold(&mut r, &[EdgeKey::Shift], true);
        round(&mut r, right, 45.0);
        assert!(has(&r, left) && has(&r, right), "{mode:?}: Shift adds");
        hold(&mut r, &[EdgeKey::Shift], false);
        hold(&mut r, &[EdgeKey::Alt], true);
        round(&mut r, right, 60.0);
        assert!(has(&r, left) && !has(&r, right), "{mode:?}: Alt takes away");
        hold(&mut r, &[EdgeKey::Alt], false);
        // Ctrl: the selection dragged with its ink
        hold(&mut r, &[EdgeKey::Ctrl], true);
        stroke(&mut r, touch, &[left, left + v(0.0, 100.0)]);
        assert!(has(&r, left + v(0.0, 100.0)) && !has(&r, left), "{mode:?}: Ctrl moves the selection");
        assert!(ink(&r, left + v(0.0, 100.0)) > 0 && ink(&r, left) == 0, "{mode:?}: with its ink");
    }
}

// ---- what a phone's palettes are dragged by ----

/// Where `hit` takes presses, screen pixels.
#[track_caller]
fn px_of(r: &mut Rig, hit: Hit) -> [f32; 4] {
    r.frame();
    r.ui.hit_pixels(hit).unwrap_or_else(|| panic!("{hit:?} can't be pressed"))
}

#[track_caller]
fn middle(r: &mut Rig, hit: Hit) -> Vec2 {
    let [x, y, w, h] = px_of(r, hit);
    Vec2::new(x + w / 2.0, y + h / 2.0)
}

/// A finger's press on the interface, moved through `by` (from where it went down), let go unless `held`.
#[track_caller]
fn pull(r: &mut Rig, hit: Hit, by: &[Vec2], held: bool) {
    let from = middle(r, hit);
    assert!(send(r, 1, PointerKind::Touch, Phase::Down, from), "{hit:?}");
    let mut last = from;
    for b in by {
        for k in 1..=4 {
            send(r, 1, PointerKind::Touch, Phase::Move, last.lerp(from + *b, k as f32 / 4.0));
            r.frame();
        }
        last = from + *b;
    }
    if !held {
        send(r, 1, PointerKind::Touch, Phase::Up, last);
        r.clock += 1.0;
        r.ui.set_clock(r.clock);
    }
    r.frame();
}

#[track_caller]
fn tap(r: &mut Rig, hit: Hit) {
    pull(r, hit, &[], false);
}

/// The popped up palette's place, screen pixels.
fn popped(r: &Rig) -> R {
    mobile::frame_of(&r.ui).popup.scaled(r.ui.density)
}

#[test]
fn a_popped_up_palettes_grab_bar_makes_it_larger_and_smaller() {
    let mut r = app(true);
    let layers = Hit::Act(Action::BarPalette(1));
    tap(&mut r, layers);
    let was = popped(&r);
    let view = r.e.viewport();
    // live, under the finger
    pull(&mut r, Hit::PaletteGrab, &[Vec2::new(0.0, -120.0)], true);
    let now = popped(&r);
    assert!((was.y - now.y - 120.0).abs() < 1.0 && (now.bottom() - was.bottom()).abs() < 0.01, "{was:?} {now:?}");
    assert_eq!(r.e.viewport(), view, "the canvas keeps its place");
    let at = middle(&mut r, Hit::PaletteGrab);
    send(&mut r, 1, PointerKind::Touch, Phase::Up, at);
    assert_eq!(popped(&r), now, "let go it stays");
    // it doesn't go under a palette's least, nor over the canvas window
    pull(&mut r, Hit::PaletteGrab, &[Vec2::new(0.0, 2000.0)], false);
    assert!((popped(&r).h - mobile::POPUP_LEAST * r.ui.density).abs() < 0.5, "{:?}", popped(&r));
    pull(&mut r, Hit::PaletteGrab, &[Vec2::new(0.0, -3000.0)], false);
    let canvas = r.ui.canvas_rect().scaled(r.ui.density);
    assert!((popped(&r).y - canvas.y).abs() < 0.5 && popped(&r).bottom() <= canvas.bottom() + 0.5);
    // its marks still press, and another palette comes as large
    pull(&mut r, Hit::PaletteGrab, &[Vec2::new(0.0, 300.0)], false);
    let size = popped(&r);
    tap(&mut r, Hit::Act(Action::PinPalette));
    assert!(r.ui.mobile.pinned && popped(&r) == size);
    tap(&mut r, layers);
    tap(&mut r, Hit::Act(Action::BarPalette(3)));
    assert_eq!(popped(&r), size);
    // the phone on its side: the palette stands at the right and is dragged sideways, its width its own
    r.ui.set_window(&mut r.e, 1200.0, 720.0, 1.36, [0.0; 4]);
    r.frame();
    let was = popped(&r);
    pull(&mut r, Hit::PaletteGrab, &[Vec2::new(-90.0, 0.0)], false);
    let now = popped(&r);
    assert!((was.x - now.x - 90.0).abs() < 1.0 && (now.right() - was.right()).abs() < 0.01, "{was:?} {now:?}");
    pull(&mut r, Hit::PaletteGrab, &[Vec2::new(2000.0, 0.0)], false);
    assert!((popped(&r).w - mobile::POPUP_LEAST * r.ui.density).abs() < 0.5);
    r.ui.set_window(&mut r.e, 720.0, 1200.0, 1.36, [0.0; 4]);
    r.frame();
    assert_eq!(popped(&r), size, "upright again it is as tall as it was");
}

#[test]
fn select_tools_divider_is_dragged_sideways_and_the_panels_follow_once_it_is_let_go() {
    let mut r = app(true);
    let held = (0..3).find(|k| {
        r.frame();
        r.ui.act(&mut r.e, &mut r.t, Action::EditTool(*k));
        r.ui.mobile.tool_page.is_some()
    });
    assert!(held.is_some(), "the tool in hand opens Select tool");
    let d = r.ui.density;
    let widths = |r: &mut Rig| {
        let divider = px_of(r, Hit::ToolDivider);
        let (column, _, subs) = tool_page::panels(r.ui.area, r.ui.mobile.tools);
        assert!((divider[0] - column.right() * d).abs() < 0.5 && (subs.right() * d - 720.0).abs() < 40.0);
        (column.w * d, px_of(r, Hit::Tool(1)), px_of(r, Hit::Tool(2)))
    };
    let (was, pen, sketch) = widths(&mut r);
    assert!((sketch[1] - pen[1]).abs() > 1.0 || (sketch[0] - pen[0]).abs() > 1.0);
    // while it is dragged only a bar moves; let go, the column is that much wider and its tools fill it
    pull(&mut r, Hit::ToolDivider, &[Vec2::new(60.0, 0.0)], true);
    assert!((widths(&mut r).0 - was).abs() < 0.01 && r.ui.mobile.tools_to.is_some());
    let bar = tool_page::panels(r.ui.area, r.ui.mobile.tools_to.unwrap_or_default()).1;
    let bar = bar.scaled(mobile::UNIT_DP);
    let dark = r.frame().shapes.iter().any(|s| {
        matches!(s, Shape::Rect { x, w, colour, .. }
            if (*x - bar.x).abs() < 0.05 && (*w - bar.w).abs() < 0.05 && colour >> 24 == 0x80)
    });
    assert!(dark, "a dark bar under the finger");
    let at = middle(&mut r, Hit::ToolDivider) + Vec2::new(60.0, 0.0);
    send(&mut r, 1, PointerKind::Touch, Phase::Up, at);
    let (now, pen, _) = widths(&mut r);
    assert!((now - was - 60.0).abs() < 1.0, "{was} to {now}");
    let across = (now / pen[2]).round();
    assert!((pen[2] * across - now).abs() < 1.0, "the tools fill the column: {pen:?} in {now}");
    // as narrow as one tool, all of them in reach; as wide as leaves the sub tools a cell
    pull(&mut r, Hit::ToolDivider, &[Vec2::new(-600.0, 0.0)], false);
    let (least, pen, sketch) = widths(&mut r);
    assert!((least - pen[2]).abs() < 0.5 && sketch[1] > pen[1] + 10.0, "one across: {least} {pen:?} {sketch:?}");
    assert!(px_of(&mut r, Hit::SubTool(0))[2] > 60.0);
    pull(&mut r, Hit::ToolDivider, &[Vec2::new(900.0, 0.0)], false);
    assert!(widths(&mut r).0 > now && px_of(&mut r, Hit::SubTool(0))[2] > 60.0);
    // called off it stays as it was
    let was = r.ui.mobile.tools;
    pull(&mut r, Hit::ToolDivider, &[Vec2::new(-90.0, 0.0)], true);
    send(&mut r, 1, PointerKind::Touch, Phase::Cancel, Vec2::new(300.0, 400.0));
    assert!(r.ui.mobile.tools_to.is_none() && r.ui.mobile.tools == was);
}

// ---- the phone's pages ----

const PHONES: [(f32, f32); 4] = [(412.0, 915.0), (360.0, 640.0), (915.0, 412.0), (640.0, 360.0)];
const MAIN: ScrollId = ScrollId::Page(page::MAIN);
const SUB: ScrollId = ScrollId::Page(page::SUB);

/// A phone `w` x `h` dp (a pixel a dp).
fn phone_of(w: f32, h: f32) -> Rig {
    let mut r = Rig::tablet(w, h);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.frame();
    r
}

/// Everything a finger can press with the page's list `id` scrolled through, each at its tallest, dp.
fn presses(r: &mut Rig, id: ScrollId) -> Vec<(Hit, R)> {
    let mut all: Vec<(Hit, R)> = Vec::new();
    let mut top = 0.0;
    loop {
        r.ui.scroll_to(id, top);
        r.frame();
        let hits: Vec<Hit> = r.ui.hits.iter().map(|h| h.1).collect();
        for hit in hits {
            let press = matches!(hit, Hit::Choice(_) | Hit::Act(_) | Hit::BarRow(_) | Hit::BarButton(..));
            let Some([x, y, w, h]) = r.ui.hit_pixels(hit).filter(|_| press) else { continue };
            let b = R::new(x, y, w, h);
            match all.iter_mut().find(|(o, _)| *o == hit) {
                Some(o) if o.1.h < h => o.1 = b,
                Some(_) => {}
                None => all.push((hit, b)),
            }
        }
        let (content, view) = r.ui.extents.get(&id).copied().unwrap_or((0.0, 0.0));
        if top >= content - view {
            return all;
        }
        top = (top + 60.0).min(content - view);
    }
}

/// The page's words are large enough, inside the screen, and none lies over another.
#[track_caller]
fn words_fit(r: &mut Rig, w: f32, what: &str) {
    // (a frame's shapes are in dp; the page's own come after its ground)
    let shapes = r.frame().shapes;
    let title = shapes.iter().rposition(|s| matches!(s, Shape::Text { text, .. } if *text == what));
    let from = title.unwrap_or_else(|| panic!("no title {what:?}"));
    let mut placed: Vec<(R, String)> = Vec::new();
    let mut clip: Option<R> = None;
    for s in &shapes[from..] {
        match s {
            Shape::Clip { x, y, w, h } => clip = Some(R::new(*x, *y, *w, *h)),
            Shape::Unclip => clip = None,
            _ => {}
        }
        let Shape::Text { x, y, w: room, h, text, size, align, scale_x, .. } = s else { continue };
        assert!(*size > 10.0, "{what}: {text:?} is {size} dp");
        let tw = super::super::build::text_width(text, *size) * scale_x.unwrap_or(1.0);
        let left = match align {
            Align::Left => *x,
            Align::Centre => x + (room - tw) / 2.0,
            Align::Right => x + room - tw,
        };
        assert!(left > -0.5 && left + tw < w + 0.5, "{what}: {text:?} at {left}, {tw} wide");
        let mid = y + h / 2.0;
        let b = R::new(left, mid - size * 0.35, tw, size * 0.7);
        // (scrolled out of the list's room)
        if clip.is_some_and(|c| b.y < c.y || b.bottom() > c.bottom()) {
            continue;
        }
        let over = placed.iter().find(|(o, _)| {
            b.x < o.right() - 0.5 && o.x < b.right() - 0.5 && b.y < o.bottom() - 0.5 && o.y < b.bottom() - 0.5
        });
        assert!(over.is_none(), "{what}: {text:?} lies over {over:?}");
        placed.push((b, text.clone()));
    }
}

fn keys(r: &mut Rig) -> &mut ModifierKeysDialog {
    match r.ui.dialog.as_mut() {
        Some(Dialog::ModifierKeys(m)) => m,
        other => panic!("{other:?}"),
    }
}

/// `hit` tapped where scrolling list `id` brings it into reach.
#[track_caller]
fn tap_in(r: &mut Rig, id: ScrollId, hit: Hit) {
    let mut top = 0.0;
    loop {
        r.ui.scroll_to(id, top);
        r.frame();
        let whole = |b: [f32; 4]| b[3] >= 24.0;
        if r.ui.hit_pixels(hit).is_some_and(whole) {
            return tap(r, hit);
        }
        let (content, view) = r.ui.extents.get(&id).copied().unwrap_or((0.0, 0.0));
        assert!(top < content - view, "{hit:?} can't be reached");
        top = (top + 30.0).min(content - view);
    }
}

/// Line `label` of the list that opened taken by a finger.
#[track_caller]
fn take(r: &mut Rig, label: &str) {
    let items = r.ui.popup.as_ref().expect("its list").items.clone();
    let i = items.iter().position(|it| it == label).unwrap_or_else(|| panic!("{label} not in {items:?}"));
    tap_in(r, ScrollId::PageList, Hit::PopupItem(i as u16));
}

fn row_of(keys: u32) -> u8 {
    modkeys::ROWS.iter().position(|k| *k == keys).expect("a row") as u8
}

#[test]
fn modifier_key_settings_is_a_page_a_finger_can_use_on_every_phone() {
    for (w, h) in PHONES {
        for tool in [false, true] {
            let mut r = phone_of(w, h);
            r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeys(tool));
            r.frame();
            assert_eq!(r.ui.dialog_k, 1.0, "a page, not the tablet's dialog made small");
            words_fit(&mut r, w, "Modifier Key Settings");
            let have = presses(&mut r, MAIN);
            let mut want = vec![
                Hit::Act(Action::DialogOk),
                Hit::Act(Action::DialogCancel),
                Hit::Act(Action::ModifierKeysPage(!tool)),
                Hit::Act(Action::ModifierKeysReset),
            ];
            want.extend(modkeys::REFINE_BOXES.map(|b| Hit::Act(Action::ModifierKeysRefine(b))));
            want.extend((0..modkeys::ROWS.len()).map(|i| Hit::Choice(ChoiceId::AdjustList(i as u8))));
            if tool {
                want.push(Hit::Act(Action::ModifierKeysDetail(modifier_keys::SELECT_TOOL)));
                let lists = [modifier_keys::OUTPUT_LIST, modifier_keys::INPUT_LIST];
                want.extend(lists.map(|l| Hit::Choice(ChoiceId::AdjustList(l))));
            }
            for hit in want {
                let b = have.iter().find(|(o, _)| *o == hit).unwrap_or_else(|| panic!("{w} x {h}: no {hit:?}")).1;
                assert!(b.h >= 24.0 && b.w >= 60.0, "{w} x {h}: {hit:?} only {b:?}");
                assert!(b.x >= 0.0 && b.right() <= w + 0.5 && b.bottom() <= h + 0.5, "{w} x {h}: {hit:?} {b:?}");
            }
            // every one of the tablet's Settings buttons is there
            let live: Vec<u8> = {
                let m = keys(&mut r);
                let own = |k: &u32| m.shown(*k).1 && m.line(*k).detailed();
                modkeys::ROWS.iter().enumerate().filter(|(_, k)| own(k)).map(|(i, _)| i as u8).collect()
            };
            assert!(!live.is_empty());
            let mut lined = 0;
            for i in live {
                let hit = Hit::Act(Action::ModifierKeysDetail(i));
                assert!(have.iter().any(|(o, b)| *o == hit && b.h >= 24.0), "{w} x {h}: Settings of row {i}");
                // and the lines it opens, where they aren't the tools' tree
                r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeysDetail(i));
                let m = keys(&mut r);
                let picker = m.detail.as_ref().expect("its page").picker();
                let count = if picker { 0 } else { m.detail_lines().len() };
                assert!(picker || count > 0, "{w} x {h}: row {i}");
                let lines = if picker { Vec::new() } else { presses(&mut r, SUB) };
                for k in 0..count {
                    let hit = Hit::Act(Action::ModifierKeysDetailItem(k as u16));
                    let tall = lines.iter().any(|(o, b)| *o == hit && b.h >= 24.0 && b.w >= 60.0);
                    assert!(tall, "{w} x {h}: line {k} of row {i}: {lines:?}");
                }
                lined += usize::from(count > 0);
                r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeysDetailAnswer(false));
            }
            assert!(tool || lined > 0, "{w} x {h}: a wheel's view action is one of several lines");
        }
    }
}

#[test]
fn a_finger_changes_a_key_on_the_page_and_the_key_does_it() {
    for (w, h) in PHONES {
        let mut r = phone_of(w, h);
        r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeys(false));
        let space = row_of(modkeys::SPACE);
        // Space's tool chosen anew in the tools' tree: Rotate
        tap_in(&mut r, MAIN, Hit::Act(Action::ModifierKeysDetail(space)));
        assert!(keys(&mut r).detail.is_some());
        words_fit(&mut r, w, "Settings for \"Change tool temporarily\"");
        let i = keys(&mut r).tree.iter().position(|t| t.name == "Rotate" && t.target.is_some()).expect("Rotate");
        for up in (0..i).rev() {
            let (shown, t) = (keys(&mut r).tree_shown(), keys(&mut r).tree[up].clone());
            if !shown.contains(&i) && t.opens && shown.contains(&up) && t.depth < keys(&mut r).tree[i].depth {
                tap_in(&mut r, SUB, Hit::Act(Action::ModifierKeysDetailOpen(up as u16)));
            }
        }
        tap_in(&mut r, SUB, Hit::Act(Action::ModifierKeysDetailItem(i as u16)));
        tap(&mut r, Hit::Act(Action::ModifierKeysDetailAnswer(true)));
        assert!(keys(&mut r).detail.is_none());
        // a list: Ctrl + Space set to nothing
        tap_in(&mut r, MAIN, Hit::Choice(ChoiceId::AdjustList(row_of(modkeys::CTRL | modkeys::SPACE))));
        let none = r.ui.popup.as_ref().expect("its list").items[0].clone();
        take(&mut r, &none);
        tap(&mut r, Hit::Act(Action::DialogOk));
        assert!(r.ui.dialog.is_none());
        let p = &r.e.prefs().modifier_keys;
        assert_eq!(p.process(None, modkeys::SPACE), Process::Tool(TempTool::Rotate), "{w} x {h}");
        assert_eq!(p.process(None, modkeys::CTRL | modkeys::SPACE), Process::None, "{w} x {h}");
        // Reset asks on a page of its own; back drops the question alone
        r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeys(false));
        tap_in(&mut r, MAIN, Hit::Act(Action::ModifierKeysReset));
        assert!(keys(&mut r).asking);
        assert!(r.ui.key(&mut r.e, &mut r.t, "ESCAPE", false, false, false));
        assert!(!keys(&mut r).asking, "the page stays");
        tap_in(&mut r, MAIN, Hit::Act(Action::ModifierKeysReset));
        let no = px_of(&mut r, Hit::Act(Action::ModifierKeysResetAnswer(false)));
        assert!(no[3] >= 24.0);
        tap(&mut r, Hit::Act(Action::ModifierKeysResetAnswer(true)));
        tap(&mut r, Hit::Act(Action::DialogOk));
        let first = crate::prefs::Prefs::default().modifier_keys;
        assert_eq!(r.e.prefs().modifier_keys, first, "{w} x {h}: as at first");
    }
}

#[test]
fn a_tools_page_and_its_select_tool_work_by_touch() {
    let mut r = phone_of(360.0, 640.0);
    r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeys(false));
    tap(&mut r, Hit::Act(Action::ModifierKeysPage(true)));
    assert!(keys(&mut r).tool_page);
    tap(&mut r, Hit::Act(Action::ModifierKeysDetail(modifier_keys::SELECT_TOOL)));
    // a tool can't be chosen here: its whole row opens it and shuts it
    let first = keys(&mut r).tree_shown().len();
    assert!(!keys(&mut r).choosable(0));
    tap_in(&mut r, SUB, Hit::Act(Action::ModifierKeysDetailOpen(0)));
    assert!(keys(&mut r).tree_shown().len() < first);
    let b = px_of(&mut r, Hit::Act(Action::ModifierKeysDetailOpen(0)));
    assert!(b[2] > 200.0 && b[3] >= 35.0, "{b:?}");
    tap(&mut r, Hit::Act(Action::ModifierKeysDetailAnswer(false)));
    assert!(keys(&mut r).detail.is_none());
    // Refine: Space alone leaves the rows with Space
    let all = keys(&mut r).rows().len();
    tap_in(&mut r, MAIN, Hit::Act(Action::ModifierKeysRefine(modkeys::SPACE)));
    let left = keys(&mut r).rows();
    assert!(left.len() < all && left.iter().all(|i| modkeys::ROWS[*i] & modkeys::SPACE != 0));
    words_fit(&mut r, 360.0, "Modifier Key Settings");
}

/// The bar's settings open.
fn bar(r: &mut Rig) -> &mut BarSettings {
    match r.ui.dialog.as_mut() {
        Some(Dialog::BarSettings(b)) => b,
        other => panic!("{other:?}"),
    }
}

/// The tree's line `label` tapped.
#[track_caller]
fn tap_line(r: &mut Rig, label: &str) {
    let b = bar(r).clone();
    let rows = bar_settings::shown(&r.ui, &r.e, &b);
    let i = rows.iter().position(|q| q.label == label).unwrap_or_else(|| panic!("no line {label:?}"));
    tap_in(r, ScrollId::BarSettings, Hit::BarRow(i as u16));
}

/// The phone's command bar's keys, group by group.
fn phone_bar(r: &Rig) -> Vec<Vec<String>> {
    Bar::Phone.layout(r.ui.desktop, true, r.e.prefs())
}

#[test]
fn command_bar_settings_is_a_page_that_changes_the_phones_own_bar() {
    let shipped = ["save", "undo", "redo", "clear", "scaleRotate", "copy", "cut", "paste"];
    let foot = |r: &mut Rig, a: Action| {
        r.frame();
        r.ui.hit_pixels(Hit::Act(a))
    };
    for (w, h) in PHONES {
        let what = format!("{w} x {h}");
        let mut r = phone_of(w, h);
        assert_eq!(phone_bar(&r), [shipped]);
        r.ui.act(&mut r.e, &mut r.t, Action::BarSettings);
        r.frame();
        assert_eq!((bar(&mut r).bar, r.ui.dialog_k), (Bar::Phone, 1.0));
        words_fit(&mut r, w, "Command Bar Settings");
        // the bar's eight buttons, the lists, Close and what works with nothing chosen
        let have = presses(&mut r, ScrollId::BarSettings);
        let mut want = vec![Hit::Choice(ChoiceId::BarSource), Hit::Act(Action::DialogCancel)];
        want.push(Hit::Act(Action::BarRestore));
        want.extend((0..8).map(|i| Hit::BarButton(0, i)));
        want.push(Hit::BarRow(0));
        for hit in want {
            let b = have.iter().find(|(o, _)| *o == hit).unwrap_or_else(|| panic!("{what}: no {hit:?}")).1;
            assert!(b.h >= 31.0 && b.w >= 30.0, "{what}: {hit:?} only {b:?}");
            assert!(b.x >= 0.0 && b.right() <= w + 0.5 && b.bottom() <= h + 0.5, "{what}: {hit:?} {b:?}");
        }
        for a in [Action::BarAdd, Action::BarDelete, Action::BarSeparator] {
            assert!(foot(&mut r, a).is_none(), "{what}: {a:?} with nothing chosen");
        }
        let list = r.rect(Hit::Scroll(ScrollId::BarSettings));
        assert!(list.h >= 2.5 * menu::ROW, "{what}: {list:?}");
        // a command the tablet's bar comes with and the phone's doesn't: added after Redo
        tap(&mut r, Hit::BarButton(0, 2));
        tap_line(&mut r, "File");
        tap_line(&mut r, "New");
        tap(&mut r, Hit::Act(Action::BarAdd));
        assert_eq!(phone_bar(&r)[0][..5], ["save", "undo", "redo", "new", "clear"], "{what}");
        assert_eq!(r.e.prefs().command_bar, None, "{what}: the other layouts' bar is as it was");
        assert!(foot(&mut r, Action::BarAdd).is_none(), "{what}: it is on the bar now");
        // a line after Undo, Clear taken off
        tap(&mut r, Hit::BarButton(0, 1));
        tap(&mut r, Hit::Act(Action::BarSeparator));
        assert_eq!(phone_bar(&r)[0], ["save", "undo"], "{what}");
        let clear = phone_bar(&r)[1].iter().position(|k| k == "clear").expect("clear") as u8;
        tap(&mut r, Hit::BarButton(1, clear));
        tap(&mut r, Hit::Act(Action::BarDelete));
        assert!(!phone_bar(&r).iter().flatten().any(|k| k == "clear"), "{what}");
        // kept with the settings; the bar shows it, pressed where it stands
        let kept = r.e.prefs().phone_bar.clone();
        assert!(kept.is_some());
        assert_eq!(crate::prefs::Prefs::from_json(&r.e.prefs().to_json()).phone_bar, kept, "{what}");
        tap(&mut r, Hit::Act(Action::DialogCancel));
        assert!(r.ui.dialog.is_none());
        r.frame();
        assert!(r.ui.hit_pixels(Hit::Act(Action::Clear)).is_none(), "{what}: Clear is off the bar");
        tap(&mut r, Hit::Act(Action::New));
        assert!(matches!(r.ui.dialog, Some(Dialog::NewCanvas(_))), "{what}: New from the bar");
        // put back as at first, once asked
        r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
        r.ui.act(&mut r.e, &mut r.t, Action::BarSettings);
        for (answer, back) in [(Action::DialogCancel, false), (Action::DialogOk, true)] {
            tap(&mut r, Hit::Act(Action::BarRestore));
            let b = px_of(&mut r, Hit::Act(answer));
            assert!(b[3] >= 31.0, "{what}: {b:?}");
            tap(&mut r, Hit::Act(answer));
            assert!(!bar(&mut r).restore_ask);
            assert_eq!(phone_bar(&r) == [shipped], back, "{what}");
        }
    }
}

#[test]
fn the_other_bars_settings_are_pages_too() {
    for (w, h) in PHONES {
        let mut r = phone_of(w, h);
        r.ui.act(&mut r.e, &mut r.t, Action::LauncherSettings);
        r.frame();
        assert_eq!(bar(&mut r).bar, Bar::Launcher);
        words_fit(&mut r, w, "Selection Launcher Settings");
        let was = Bar::Launcher.layout(false, true, r.e.prefs());
        tap(&mut r, Hit::BarButton(0, 0));
        tap(&mut r, Hit::Act(Action::BarDelete));
        assert_eq!(Bar::Launcher.layout(false, true, r.e.prefs())[0][..], was[0][1..], "{w} x {h}");
        // Quick Access: the set's items in the strip
        let mut r = phone_of(w, h);
        r.ui.act(&mut r.e, &mut r.t, Action::Quick(QuickAction::Settings));
        r.frame();
        words_fit(&mut r, w, "Quick Access Settings");
        let count = |r: &Rig| r.ui.quick.sets[0].groups.iter().map(Vec::len).sum::<usize>();
        let n = count(&r);
        tap(&mut r, Hit::QuickItem(1));
        assert_eq!(r.ui.quick.chosen, Some(1), "{w} x {h}");
        tap(&mut r, Hit::Act(Action::BarDelete));
        assert_eq!(count(&r), n - 1, "{w} x {h}");
        let (row, foot) = (form::ROW, form::body(r.ui.area));
        assert!(foot.h > 4.0 * row, "{w} x {h}");
    }
}

#[test]
fn what_was_added_to_the_tablets_bar_shows_on_the_phones_until_that_is_changed_itself() {
    let mut r = phone_of(412.0, 915.0);
    let mut other = build::default_bar(false);
    other.push(vec!["cropMarks".to_owned()]);
    r.e.set_prefs(crate::prefs::Prefs { command_bar: Some(other.clone()), ..r.e.prefs().clone() });
    assert_eq!(phone_bar(&r)[0].last().map(String::as_str), Some("cropMarks"));
    // taken off on the phone: it stays on the tablet's
    r.ui.act(&mut r.e, &mut r.t, Action::BarSettings);
    tap(&mut r, Hit::BarButton(0, 8));
    tap(&mut r, Hit::Act(Action::BarDelete));
    assert_eq!(phone_bar(&r)[0].len(), 8);
    assert_eq!(r.e.prefs().command_bar, Some(other));
    // the tablet layout's settings are the tablet's bar's
    let mut t = Rig::tablet(1280.0, 900.0);
    t.ui.act(&mut t.e, &mut t.t, Action::BarSettings);
    assert_eq!(bar(&mut t).bar, Bar::Command);
}
