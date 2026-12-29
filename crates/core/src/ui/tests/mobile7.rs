//! The phone on its side, Simple Mode in the light interface and the export pages, as measured on a phone
//! (2.57 px a unit; on its side the app 2156 x 1031 px from (85, 49)).

use super::super::hits::ScrollId;
use super::super::icons::Icon;
use super::super::mobile::{self, PX, tool_page};
use super::super::palettes::SLOTS;
use super::super::simple;
use super::*;

const D: f32 = 2.05625;
const UPRIGHT: (f32, f32) = (1080.0, 2155.0);
const SIDE: (f32, f32) = (2156.0, 1031.0);

fn phone(theme: ThemeKind) -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(1080, 1080, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    turn(&mut r, UPRIGHT);
    act(&mut r, Action::Layout(LayoutKind::Mobile));
    act(&mut r, Action::Theme(theme));
    r.frame();
    r
}

fn turn(r: &mut Rig, (w, h): (f32, f32)) {
    r.ui.set_window(&mut r.e, w, h, D, [0.0; 4]);
    r.frame();
}

fn act(r: &mut Rig, a: Action) {
    r.ui.act(&mut r.e, &mut r.t, a);
}

fn send(r: &mut Rig, phase: Phase, x: f32, y: f32) {
    send_by(r, PointerKind::Touch, phase, x, y);
}

fn send_by(r: &mut Rig, kind: PointerKind, phase: Phase, x: f32, y: f32) {
    r.clock += 0.05;
    let ev = PointerEvent::new(3, phase, kind, x, y, 1.0, 0.0, r.clock);
    if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
        r.t.handle(&mut r.e, ev);
    }
}

fn tap(r: &mut Rig, hit: Hit) {
    let [x, y, w, h] = px_of(r, hit);
    for phase in [Phase::Down, Phase::Up] {
        send(r, phase, x + w / 2.0, y + h / 2.0);
    }
    r.clock += 1.0;
    r.ui.set_clock(r.clock);
    r.frame();
}

fn px_of(r: &mut Rig, hit: Hit) -> [f32; 4] {
    r.frame();
    r.ui.hit_pixels(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown"))
}

/// The middle of `hit` in the measured phone's pixels.
fn middle(r: &mut Rig, hit: Hit) -> (f32, f32) {
    let [x, y, w, h] = px_of(r, hit);
    (x + w / 2.0, y + h / 2.0)
}

#[track_caller]
fn near(got: f32, want: f32, by: f32) {
    assert!((got - want).abs() <= by, "got {got}, measured {want}");
}

fn says(r: &mut Rig, words: &str) -> bool {
    r.frame().shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == words))
}

#[test]
fn on_its_side_the_bars_run_down_the_right_and_the_palette_pops_up_beside_them() {
    let mut r = phone(ThemeKind::Light);
    turn(&mut r, SIDE);
    // measured in the capture, the app from (85, 49)
    for (i, y) in [84.5, 156.5, 228.5, 300.5, 372.5, 444.5, 516.5, 588.5].into_iter().enumerate() {
        let (x, at) = middle(&mut r, Hit::Act(Action::BarPalette(i as u8)));
        near(x, 2124.0 - 85.0, 1.5);
        near(at, y - 49.0, 1.5);
    }
    for (a, y) in [(Action::WorkOnly, 87.5), (Action::Transform(0), 522.5)] {
        let (x, at) = middle(&mut r, Hit::Act(a));
        near(x, 2201.5 - 85.0, 2.5);
        near(at, y - 49.0, 3.0);
    }
    near(middle(&mut r, Hit::MainColour).1, 972.0 - 49.0, 1.5);
    for (k, y) in [828.0, 899.5].into_iter().enumerate() {
        near(middle(&mut r, Hit::Act(Action::PhoneBubble(k as u8))).1, y - 49.0, 1.5);
    }
    let f = mobile::frame_of(&r.ui);
    near(f.canvas.x * PX, 163.0 - 85.0, 1.5);
    near(f.canvas.right() * PX, 2084.0 - 85.0, 1.5);
    tap(&mut r, Hit::Act(Action::BarPalette(1)));
    let f = mobile::frame_of(&r.ui);
    near(f.popup.x * PX, 1315.0 - 85.0, 1.5);
    near(f.popup.right() * PX, 2084.0 - 85.0, 1.5);
    near(f.popup.h * PX, 1030.0, 1.5);
    let (x, y) = middle(&mut r, Hit::Act(Action::PinPalette));
    near(x, 1340.5 - 85.0, 1.5);
    near(y, 1030.0 - 49.0, 1.5);
    // the palette's menu doesn't run under it
    tap(&mut r, Hit::Act(Action::PinPalette));
    turn(&mut r, UPRIGHT);
    assert_eq!(r.ui.mobile.open, Some(1), "the palette stays as the phone turns");
    let f = mobile::frame_of(&r.ui);
    assert!(!f.side && f.palette_bar.w > f.palette_bar.h);
}

#[test]
fn on_its_side_a_bubble_brings_its_slider_up_and_the_size_can_be_changed() {
    let mut r = phone(ThemeKind::Light);
    turn(&mut r, SIDE);
    assert!(r.ui.hit_pixels(Hit::Slider(SliderId::BrushSize)).is_none());
    tap(&mut r, Hit::Act(Action::PhoneBubble(0)));
    let was = r.e.settings().size_px();
    let [x, y, w, h] = px_of(&mut r, Hit::Slider(SliderId::BrushSize));
    assert!(y >= 0.0 && y + h <= SIDE.1);
    for phase in [Phase::Down, Phase::Up] {
        send(&mut r, phase, x + w / 2.0, y + h * 0.1);
    }
    assert!(r.e.settings().size_px() > was * 2.0, "{was} then {}", r.e.settings().size_px());
    // the steps: 0.1 and 1 px, 1 and 10 % (measured)
    act(&mut r, Action::PhoneBubble(0));
    act(&mut r, Action::PhoneBubble(0));
    r.e.set_brush_size(10.0);
    for (i, want) in [(0, 11.0), (1, 11.1), (2, 11.0), (3, 10.0)] {
        tap(&mut r, Hit::Act(Action::PhoneStep(0, i)));
        near(r.e.settings().size_px(), want, 0.01);
    }
    tap(&mut r, Hit::Act(Action::PhoneBubble(1)));
    assert!(r.ui.hit_pixels(Hit::Slider(SliderId::Opacity)).is_some());
    tap(&mut r, Hit::Act(Action::PhoneBubble(1)));
    assert!(r.ui.hit_pixels(Hit::Slider(SliderId::Opacity)).is_none());
}

#[test]
fn on_its_side_the_tools_scroll_clear_of_close_and_six_sub_tools_stand_side_by_side() {
    let mut r = phone(ThemeKind::Light);
    turn(&mut r, SIDE);
    act(&mut r, Action::ToolPage(1));
    let (column, _, subs) = tool_page::panels(r.ui.area, r.ui.mobile.tools);
    // the last tool: out of sight, never over Close
    let last = Hit::Tool(SLOTS.len() as u8 - 1);
    r.frame();
    assert!(r.ui.hit_pixels(last).is_none());
    for (b, h) in &r.ui.hits {
        assert!(!matches!(h, Hit::Tool(_)) || b.bottom() <= column.bottom() + 0.01, "{h:?} at {b:?}");
    }
    r.ui.scroll_by(ScrollId::Tools, 2000.0);
    r.frame();
    assert!(r.ui.hit_pixels(last).is_some(), "the last tool can't be reached");
    assert_eq!(tool_page::cells_across(subs.w), 6);
    turn(&mut r, UPRIGHT);
    assert_eq!(tool_page::cells_across(tool_page::panels(r.ui.area, r.ui.mobile.tools).2.w), 2);
}

#[test]
fn on_its_side_the_menu_has_the_list_above_beside_the_one_open() {
    let mut r = phone(ThemeKind::Light);
    turn(&mut r, SIDE);
    act(&mut r, Action::MainMenu);
    act(&mut r, Action::MainMenuRow(4));
    let ([left, ..], [right, ..]) =
        (px_of(&mut r, Hit::Act(Action::MainMenuBeside(4))), px_of(&mut r, Hit::Act(Action::MainMenuRow(0))));
    near(left, 191.0 - 85.0, 4.0);
    near(right, 1229.0 - 85.0, 4.0);
    // another of the rows above opens its own list
    assert!(!says(&mut r, "Undo"));
    tap(&mut r, Hit::Act(Action::MainMenuBeside(5)));
    assert!(says(&mut r, "Undo") && says(&mut r, "File"));
    turn(&mut r, UPRIGHT);
    assert!(says(&mut r, "Undo") && !says(&mut r, "File"), "upright one list");
}

#[test]
fn a_stroke_going_as_the_phone_turns_is_kept_and_the_next_one_draws() {
    let mut r = phone(ThemeKind::Light);
    let steps = |r: &Rig| r.e.can_undo();
    assert!(!steps(&r));
    let c = mobile::frame_of(&r.ui).canvas;
    let d = r.ui.density;
    let (x, y) = ((c.x + c.w / 2.0) * d, (c.y + c.h / 2.0) * d);
    send_by(&mut r, PointerKind::Pen, Phase::Down, x, y);
    for k in 1..8 {
        send_by(&mut r, PointerKind::Pen, Phase::Move, x + 12.0 * k as f32, y);
    }
    turn(&mut r, SIDE);
    send_by(&mut r, PointerKind::Pen, Phase::Up, x + 90.0, y);
    r.frame();
    assert!(steps(&r), "the stroke is lost");
}

#[test]
fn simple_mode_on_a_phone_keeps_the_light_interface_and_is_light_in_it() {
    let mut r = phone(ThemeKind::Light);
    act(&mut r, Action::SimpleMode(true));
    assert_eq!(r.ui.theme(), ThemeKind::Light);
    let dark = [0x202020, 0x1F1F1F, 0x212121, 0x414141, 0x3A3A3A, 0x474747, 0xE0E0E0];
    let mut shapes = Vec::new();
    for k in 0..5u8 {
        act(&mut r, Action::SimpleFoot(k));
        shapes.extend(r.frame().shapes);
    }
    act(&mut r, Action::SimpleMenu);
    shapes.extend(r.frame().shapes);
    for a in [Action::SimpleStart, Action::SimpleSwitch] {
        act(&mut r, a);
        shapes.extend(r.frame().shapes);
    }
    for s in &shapes {
        let (Shape::Rect { colour, .. }
        | Shape::Text { colour, .. }
        | Shape::Glyph { colour, .. }
        | Shape::Outline { colour, .. }) = s
        else {
            continue;
        };
        assert!(!dark.contains(&(colour & 0xFF_FFFF)), "still dark: {s:?}");
    }
    // the dark one stays as it was
    let mut r = phone(ThemeKind::Dark);
    act(&mut r, Action::SimpleMode(true));
    assert_eq!(r.ui.theme(), ThemeKind::Dark);
    let f = r.frame();
    assert!(f.shapes.iter().any(|s| matches!(s, Shape::Glyph { colour, .. } if colour & 0xFF_FFFF == 0xE0E0E0)));
}

#[test]
fn simple_mode_on_its_side_keeps_the_phones_form_and_everything_on_its_cards_can_be_reached() {
    let mut r = phone(ThemeKind::Light);
    act(&mut r, Action::SimpleMode(true));
    turn(&mut r, SIDE);
    // the foot's five buttons, measured across the screen
    for (i, x) in [317.0, 740.0, 1163.0, 1586.0, 2009.0].into_iter().enumerate() {
        let (at, y) = middle(&mut r, Hit::Act(Action::SimpleFoot(i as u8)));
        near(at, x - 85.0, 3.0);
        near(y, 1004.0 - 49.0, 3.0);
    }
    let foot = px_of(&mut r, Hit::Act(Action::SimpleFoot(0)))[1];
    act(&mut r, Action::SimpleFoot(2));
    let (_, last) = simple::CATEGORIES[simple::CATEGORIES.len() - 1];
    r.frame();
    assert!(r.ui.hit_pixels(Hit::Act(Action::SimpleCategory(last))).is_none());
    r.ui.scroll_by(ScrollId::SimpleCategories, 2000.0);
    let [_, y, _, h] = px_of(&mut r, Hit::Act(Action::SimpleCategory(last)));
    assert!(h > 60.0 && y + h <= foot + 1.0);
    // the colour card: its set under the ring, scrolled to
    act(&mut r, Action::SimpleFoot(3));
    r.frame();
    let whole = |r: &Rig| {
        let (b, _) = r.ui.hits.iter().find(|(_, h)| *h == Hit::ColourRing).expect("the ring");
        [b.x, b.y, b.w, b.h].map(|v| v * r.ui.density)
    };
    let ring = whole(&r);
    near(ring[2], ring[3], 0.5);
    let shown = r.ui.hit_pixels(Hit::Swatch(0));
    assert!(shown.is_none_or(|s| s[1] >= foot - 2.0), "{shown:?}");
    r.ui.scroll_by(ScrollId::SimpleColours, 2000.0);
    let [_, y, _, h] = px_of(&mut r, Hit::Swatch(0));
    assert!(y > 0.0 && y + h <= foot + 1.0, "the colour set can't be reached");
    let up = whole(&r);
    assert!(up[1] < ring[1] - 100.0);
    near(up[3], ring[3], 0.5);
}

#[test]
fn a_picture_of_its_own_exports_without_a_range_and_files_lines_have_their_own_pictures() {
    let mut r = phone(ThemeKind::Light);
    act(&mut r, Action::Export(FileKind::Webp));
    r.ui.take_requests();
    r.ui.export_chosen(&r.e, "p", "/x/p", FileKind::Webp);
    r.frame();
    assert!(says(&mut r, "Expression color:") && !says(&mut r, "Export range:"));
    let mut r = phone(ThemeKind::Light);
    act(&mut r, Action::MainMenu);
    act(&mut r, Action::MainMenuRow(4));
    assert!(says(&mut r, "Recent"));
    for icon in [Icon::PageClock, Icon::Duplicate, Icon::SavePicture] {
        let n = r.frame().shapes.iter().filter(|s| matches!(s, Shape::Glyph { icon: i, .. } if *i == icon)).count();
        assert!(n >= 1, "{icon:?}");
    }
}
