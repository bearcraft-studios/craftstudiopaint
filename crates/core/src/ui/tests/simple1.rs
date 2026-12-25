//! Simple Mode as a hand works it, on a phone (720 x 1600 px, at two densities) and a tablet: every
//! tool of its bar pressed and used on the canvas by a finger and by a pen, its brush list's stroke
//! pictures and its sliders over a white canvas.

use super::*;

/// The screens: wide and high in pixels, the pixels a unit, the status bar's pixels.
const PHONE: (f32, f32, f32, f32) = (720.0, 1600.0, 2.0, 48.0);
const PHONE_SMALL_UNITS: (f32, f32, f32, f32) = (720.0, 1600.0, 1.23, 48.0);
/// The same phone with everything drawn larger, and the one the phone's form was measured on (its window
/// from under the status bar to over the navigation bar).
const PHONE_LARGE_UNITS: (f32, f32, f32, f32) = (720.0, 1600.0, 2.25, 54.0);
const PHONE_MEASURED: (f32, f32, f32, f32) = (1080.0, 2155.0, 2.056, 0.0);
const TABLET: (f32, f32, f32, f32) = (1600.0, 2560.0, 2.5, 100.0);
const WHITE: u32 = 0xFFFFFF;

struct Hand {
    r: Rig,
    kind: PointerKind,
}

impl Hand {
    fn new(screen: (f32, f32, f32, f32), kind: PointerKind) -> Hand {
        Hand::laid_out(screen, kind, LayoutKind::Tablet)
    }

    /// The phone's own form.
    fn phone(screen: (f32, f32, f32, f32), kind: PointerKind) -> Hand {
        Hand::laid_out(screen, kind, LayoutKind::Mobile)
    }

    fn phones() -> Vec<Hand> {
        [PHONE, PHONE_SMALL_UNITS, PHONE_LARGE_UNITS, PHONE_MEASURED]
            .into_iter()
            .flat_map(|s| [PointerKind::Touch, PointerKind::Pen].map(|k| Hand::phone(s, k)))
            .collect()
    }

    fn laid_out((w, h, d, bar): (f32, f32, f32, f32), kind: PointerKind, layout: LayoutKind) -> Hand {
        let mut r = Rig {
            e: Editor::new(Document::new(w as u32, h as u32, 72)),
            t: Touches::default(),
            ui: Ui::new(LayoutKind::Tablet, false),
            clock: 0.0,
        };
        r.ui.set_window(&mut r.e, w, h, d, [0.0, bar, 0.0, 0.0]);
        if layout == LayoutKind::Mobile {
            r.ui.act(&mut r.e, &mut r.t, Action::Layout(layout));
        }
        r.ui.set_simple(&mut r.e, true);
        r.frame();
        Hand { r, kind }
    }

    fn all() -> Vec<Hand> {
        [PHONE, PHONE_SMALL_UNITS, TABLET]
            .into_iter()
            .flat_map(|s| [PointerKind::Touch, PointerKind::Pen].map(|k| Hand::new(s, k)))
            .collect()
    }

    /// The pointer at (`x`, `y`) units; whether the interface took it.
    fn ev(&mut self, phase: Phase, (x, y): (f32, f32)) -> bool {
        let r = &mut self.r;
        r.clock += 0.02;
        let d = r.ui.density;
        let ev = PointerEvent::new(7, phase, self.kind, x * d, y * d, 0.8, 0.0, r.clock);
        let took = r.ui.pointer(&mut r.e, &mut r.t, &ev);
        if !took {
            r.t.handle(&mut r.e, ev);
            r.ui.canvas_menu_from(&mut r.t);
        }
        r.frame();
        took
    }

    #[track_caller]
    fn tap(&mut self, hit: Hit) {
        let at = self.r.find(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown"));
        assert!(self.ev(Phase::Down, at), "{hit:?} not taken");
        self.ev(Phase::Up, at);
    }

    #[track_caller]
    fn tool(&mut self, i: u8) {
        self.tap(Hit::Act(Action::SimpleTool(i)));
    }

    /// Down at the first point and on along the others, the pointer still down.
    fn along(&mut self, points: &[(f32, f32)]) {
        assert!(!self.ev(Phase::Down, points[0]), "the interface took a press on the canvas");
        for w in points.windows(2) {
            for k in 1..=6 {
                let t = k as f32 / 6.0;
                self.ev(Phase::Move, (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t));
            }
        }
    }

    fn draw(&mut self, points: &[(f32, f32)]) {
        self.along(points);
        self.ev(Phase::Up, *points.last().expect("points"));
    }

    /// A tap on the canvas.
    fn dab(&mut self, at: (f32, f32)) {
        assert!(!self.ev(Phase::Down, at), "the interface took a press on the canvas");
        self.ev(Phase::Up, at);
    }

    fn colour(&mut self, (x, y): (f32, f32)) -> u32 {
        let d = self.r.ui.density;
        self.r.e.colour_under(Vec2::new(x * d, y * d)).expect("on the canvas")
    }

    /// Whether the colour drawn with at first, a dark grey, covers `at` well.
    fn inked(&mut self, at: (f32, f32)) -> bool {
        self.colour(at) & 0xFF < 0x90
    }

    /// Whether the interface shows something over the white canvas anywhere from `a` to `b`.
    fn shows(&mut self, a: (f32, f32), b: (f32, f32)) -> bool {
        let f = self.r.frame();
        (0..=200).any(|k| {
            let t = k as f32 / 200.0;
            draw::colour_at(&f.shapes, a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, WHITE) != WHITE
        })
    }

    /// A point of the canvas clear of the controls: `x` and `y` units into the part between them.
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let a = self.r.ui.area;
        (a.x + 80.0 + x, a.y + 360.0 + y)
    }
}

#[test]
fn simple_modes_brush_and_eraser_draw_and_erase_under_a_hand() {
    for mut h in Hand::all() {
        let (a, mid, b) = (h.at(10.0, 60.0), h.at(80.0, 60.0), h.at(150.0, 60.0));
        assert_eq!(h.colour(mid), WHITE);
        h.r.e.set_brush_size(24.0);
        h.draw(&[a, b]);
        assert!(h.inked(mid), "{:?}", h.kind);
        h.tool(1);
        h.r.e.set_brush_size(60.0);
        h.draw(&[a, b]);
        let left = h.colour(mid);
        assert!(left > 0xE0E0E0, "{:?} {left:06X}", h.kind);
        // the brush button gives the brush back at once, without its list
        h.tool(0);
        assert_eq!(h.r.ui.card, simple::Card::None);
        h.draw(&[a, b]);
        assert!(h.inked(mid));
    }
}

#[test]
fn simple_modes_object_button_moves_what_is_drawn() {
    for mut h in Hand::all() {
        let (a, mid, b) = (h.at(10.0, 40.0), h.at(80.0, 40.0), h.at(150.0, 40.0));
        h.r.e.set_brush_size(60.0);
        // nothing drawn yet: nothing to move, no box
        h.tool(2);
        assert!(!h.r.e.transforming());
        h.tool(0);
        h.draw(&[a, b]);
        let edits = h.r.e.edits();
        h.tool(2);
        let d = h.r.ui.density;
        let (corners, _) = h.r.e.transform_frame().expect("a box");
        let [p, q] = [corners[0], corners[1]].map(|c| (c.x / d, c.y / d));
        assert!(h.shows(p, q), "{:?}: no box", h.kind);
        // pressed again it is done, nothing changed
        h.tool(2);
        assert!(!h.r.e.transforming() && h.r.e.edits() == edits);
        // dragged from inside it (clear of its middle's reference point), then the brush taken: the drawing
        // stands where it was put (a pencil's grain there)
        h.tool(2);
        let from = h.at(45.0, 40.0);
        h.draw(&[from, (from.0, from.1 + 100.0)]);
        h.tool(0);
        assert!(!h.r.e.transforming());
        let left = h.colour(mid);
        // (it may have snapped a little aside)
        let put = (-12..=12).any(|k| {
            let at = h.at(80.0, 140.0 + k as f32);
            h.inked(at)
        });
        assert!(left == WHITE && put, "{:?} at {}: {left:06X}", h.kind, h.r.ui.density);
    }
}

#[test]
fn simple_modes_lasso_shows_its_line_and_the_selections_launcher() {
    for mut h in Hand::all() {
        // Studio Mode's rectangle left chosen: the button is the lasso all the same
        h.tool(3);
        h.r.e.tools_mut().select_sub_tool(1);
        h.tool(0);
        h.tool(3);
        assert_eq!(h.r.e.tools().sub_tool().name, "Lasso");
        let (a, b, c) = (h.at(20.0, 20.0), h.at(150.0, 30.0), h.at(80.0, 160.0));
        h.along(&[a, b, c]);
        assert!(h.shows(a, b), "{:?}: the lasso's line isn't shown", h.kind);
        h.ev(Phase::Up, c);
        assert!(h.r.e.selection().is_some());
        // its launcher stands clear of the tool bar, the top row, the layer strip and the sliders
        let canvas = h.r.ui.canvas_rect();
        let bar = build::launcher_rect(&h.r.ui, &h.r.e, canvas).expect("a launcher");
        let area = h.r.ui.area;
        let apart = |r: R| bar.right() <= r.x || r.right() <= bar.x || bar.bottom() <= r.y || r.bottom() <= bar.y;
        assert!(bar.x >= area.x && bar.right() <= area.right() + 0.01, "{bar:?} in {area:?}");
        assert!(apart(simple::bar_rect(area)) && apart(simple::pill(area)) && apart(simple::layers_rect(area, 1)));
        assert!(apart(simple::track(area, 0)) && apart(simple::track(area, 1)), "{bar:?}");
        // the bar's own first button takes a tap: nothing is selected any more
        let at = (bar.x + 14.0, bar.y + bar.h / 2.0);
        assert!(h.ev(Phase::Down, at), "{:?}: the launcher isn't there", h.kind);
        h.ev(Phase::Up, at);
        assert!(h.r.e.selection().is_none());
    }
}

#[test]
fn simple_modes_fill_fills_and_its_eyedropper_takes_colours() {
    for mut h in Hand::all() {
        let (spot, other) = (h.at(60.0, 60.0), h.at(120.0, 120.0));
        let red = Rgba::from_rgb_hex(0xFF0000);
        h.r.e.set_colour(red);
        h.tool(4);
        h.dab(spot);
        assert_eq!((h.colour(spot), h.colour(other)), (0xFF0000, 0xFF0000), "{:?}", h.kind);
        h.r.e.set_colour(Rgba::from_rgb_hex(0x00FF00));
        h.tool(7);
        h.dab(other);
        assert_eq!(h.r.e.colour().rgb_hex(), 0xFF0000, "{:?}", h.kind);
    }
}

#[test]
fn simple_modes_ruler_lays_a_ruler_and_its_line_a_line() {
    for mut h in Hand::all() {
        let (a, mid, b) = (h.at(10.0, 60.0), h.at(80.0, 60.0), h.at(150.0, 60.0));
        let (above, under) = (h.at(80.0, 50.0), h.at(80.0, 70.0));
        assert!(!h.shows(a, b));
        h.tool(5);
        h.along(&[a, b]);
        assert!(h.shows(above, under), "{:?}: the ruler isn't shown", h.kind);
        h.ev(Phase::Up, b);
        assert_eq!(h.r.e.rulers_shown().len(), 1);
        assert!(h.shows(above, under), "{:?}: the ruler laid isn't shown", h.kind);
        // the figure's straight line
        let mut h = Hand::new((h.r.ui.window.0, h.r.ui.window.1, h.r.ui.density, 48.0), h.kind);
        h.r.e.set_brush_size(24.0);
        h.tool(6);
        h.along(&[a, b]);
        assert!(h.shows(above, under), "{:?}: the line isn't shown", h.kind);
        h.ev(Phase::Up, b);
        assert!(h.inked(mid), "{:?}", h.kind);
    }
}

#[test]
fn simple_modes_filter_button_opens_filters_that_fit_the_screen_and_work() {
    for mut h in Hand::all() {
        h.r.e.set_brush_size(24.0);
        h.draw(&[h.at(10.0, 60.0), h.at(150.0, 60.0)]);
        h.tool(8);
        assert!(h.r.ui.menu.is_some());
        let area = h.r.ui.area;
        let on_screen = |h: &Hand| {
            for (r, hit) in &h.r.ui.hits {
                if matches!(hit, Hit::MenuItem(..)) {
                    let inside = r.x >= area.x - 0.1 && r.right() <= area.right() + 0.1;
                    assert!(inside && r.y >= area.y - 0.1 && r.bottom() <= area.bottom() + 0.1, "{hit:?} {r:?}");
                }
            }
        };
        on_screen(&h);
        // Blur, then its Gaussian blur
        h.tap(Hit::MenuItem(3, None));
        on_screen(&h);
        h.tap(Hit::MenuItem(3, Some(2)));
        assert!(matches!(h.r.ui.dialog, Some(Dialog::Adjust(_))), "{:?}: no filter came", h.kind);
    }
}

#[test]
fn simple_modes_bar_takes_over_from_a_tool_only_studio_mode_has() {
    let mut h = Hand::new(PHONE, PointerKind::Touch);
    h.r.ui.set_simple(&mut h.r.e, false);
    h.r.ui.take_slot(&mut h.r.e, &mut h.r.t, 8);
    h.r.ui.set_simple(&mut h.r.e, true);
    assert_eq!(simple::tool_of_slot(h.r.ui.slot), None);
    // the brush button takes the brush, it doesn't open its list with the other tool still in hand
    h.tool(0);
    assert_eq!((h.r.ui.card, h.r.t.mode), (simple::Card::None, ToolMode::Draw));
    let (a, mid, b) = (h.at(10.0, 60.0), h.at(80.0, 60.0), h.at(150.0, 60.0));
    h.r.e.set_brush_size(24.0);
    h.draw(&[a, b]);
    assert!(h.inked(mid));
}

#[test]
fn simple_modes_brush_list_shows_each_sub_tools_stroke_and_scrolls() {
    for mut h in Hand::all() {
        h.tool(0);
        h.tap(Hit::Act(Action::SimpleCategory(1)));
        let card = simple::brush_card_rect(h.r.ui.area);
        let area = h.r.ui.area;
        assert!(card.right() <= area.right() && card.bottom() <= area.bottom(), "{card:?} in {area:?}");
        let f = h.r.frame();
        let count = h.r.e.tools().group().expect("a group").sub_tools.len();
        for i in 0..3 {
            let sub = &h.r.e.tools().group().expect("a group").sub_tools[i];
            let id = super::super::images::sub_tool_picture(super::super::images::PREVIEW, sub);
            let b = h.r.rect(Hit::SubTool(i as u16));
            let inside = f.shapes.iter().any(|s| {
                matches!(s, Shape::Image { x, y, w, h, id: n, .. }
                    if *n == id && *x >= b.x && *y >= b.y && x + w <= b.right() && y + h <= b.bottom())
            });
            assert!(inside, "{i}: no picture in {b:?}");
            // a light stroke on the box, seen
            let img = h.r.ui.images.get(id, &h.r.e).expect("made");
            let ink = img.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 128 && p[0] > 128).count();
            assert!(ink * 50 > img.rgba.len() / 4, "{i}: {ink} of {}", img.rgba.len() / 4);
        }
        // the last one, brought up by dragging the list, is taken by a tap
        let last = Hit::SubTool(count as u16 - 1);
        let box_h = h.r.rect(Hit::SubTool(0)).h;
        let chosen = h.r.e.tools().sub_tool().name.clone();
        for _ in 0..4 {
            if h.r.find(last).is_some() && h.r.rect(last).h > box_h - 0.1 {
                break;
            }
            let from = (card.right() - 60.0, card.bottom() - 40.0);
            assert!(h.ev(Phase::Down, from));
            for k in 1..=8 {
                h.ev(Phase::Move, (from.0, from.1 - 25.0 * k as f32));
            }
            h.ev(Phase::Up, (from.0, from.1 - 200.0));
            assert_eq!(h.r.e.tools().sub_tool().name, chosen, "the drag chose a sub tool");
        }
        h.tap(last);
        assert_eq!(h.r.e.tools().group().map(|g| g.selected), Some(count - 1));
    }
}

#[test]
fn simple_modes_sliders_stand_out_over_a_white_canvas() {
    for screen in [PHONE, PHONE_SMALL_UNITS, TABLET] {
        let mut h = Hand::new(screen, PointerKind::Touch);
        let f = h.r.frame();
        if screen.0 < 1000.0 {
            // on a phone the mode switch button doesn't lie on the size slider
            let (t, s) = (simple::track(h.r.ui.area, 0), simple::switch_rect(h.r.ui.area));
            assert!(t.bottom() <= s.y, "{t:?} {s:?}");
        }
        for i in 0..2 {
            let t = simple::track(h.r.ui.area, i);
            let cy = t.y + t.h / 2.0;
            // down from the track's middle there is an edge at least half dark, all along
            for k in [0.1, 0.3, 0.6, 0.9] {
                let x = t.x + t.w * k;
                let darkest = (0..140)
                    .map(|s| draw::colour_at(&f.shapes, x, cy + s as f32 * 0.1, WHITE) & 0xFF)
                    .min()
                    .expect("steps");
                assert!(darkest <= 0x90, "{i} at {k}: {darkest:02X}");
            }
            // and the knob's rim, above it
            let knob = f.shapes.iter().any(|s| {
                matches!(s, Shape::Ring { x, y, colour, .. }
                    if *x >= t.x - 0.1 && *x <= t.right() + 0.1 && (y - cy).abs() < 0.1 && *colour == simple::LIGHT_RIM)
            });
            assert!(knob, "{i}: the knob has no rim");
        }
    }
}

// ---- the phone's own form ----

const FOOT: [Hit; 5] = [
    Hit::Act(Action::SimpleFoot(0)),
    Hit::Act(Action::SimpleFoot(1)),
    Hit::Act(Action::SimpleFoot(2)),
    Hit::Act(Action::SimpleFoot(3)),
    Hit::Act(Action::SimpleFoot(4)),
];

/// The top row's buttons and the sliders.
const HEAD: [Hit; 4] = [
    Hit::Act(Action::SimpleStart),
    Hit::Act(Action::Cmd(Command::Undo)),
    Hit::Act(Action::Cmd(Command::Redo)),
    Hit::Act(Action::SimpleMenu),
];
const SLIDERS: [Hit; 2] = [Hit::Slider(SliderId::SimpleSize), Hit::Slider(SliderId::SimpleOpacity)];

/// The tool palette's slot named `name`.
fn slot(name: &str) -> u8 {
    palettes::SLOTS.iter().position(|s| s.name == name).expect("a tool") as u8
}

fn near(got: f32, measured: f32) {
    assert!((got - measured).abs() <= 2.0, "got {got} px, measured {measured}");
}

#[test]
fn simple_modes_buttons_take_the_tools_they_show() {
    // each button's picture is its slot's own, whatever place the tool has in the palette
    for (icon, s) in simple::TOOLS {
        let Some(s) = s else { continue };
        // (moving has a picture of its own)
        assert!(palettes::SLOTS[usize::from(s)].icon == icon || icon == super::super::icons::Icon::MoveWays);
    }
    assert_eq!((simple::SELECTION, simple::ERASER), (slot("Selection area"), slot("Eraser")));
    for (name, s) in simple::CATEGORIES {
        let tool = palettes::SLOTS[usize::from(s)].name;
        let want = match name {
            "Download" => "Downloads",
            "Spray" => "Airbrush",
            n => n,
        };
        assert_eq!(tool, want);
    }
    assert_eq!(menus::TITLES[usize::from(simple::FILTER_MENU)], "Filter");
}

#[test]
fn the_phones_simple_mode_stands_as_measured() {
    let mut h = Hand::phone(PHONE_MEASURED, PointerKind::Touch);
    let d = h.r.ui.density;
    assert!((d - 2.056).abs() < 1e-4, "laid out in dp");
    let px = |r: R| R::new(r.x * d, r.y * d, r.w * d, r.h * d);
    // (pixels of the window, 85 under the screen's top)
    let menu = px(h.r.rect(HEAD[3]));
    near(menu.x, 986.0);
    near(menu.y, 98.0 - 85.0);
    near(menu.w, 82.0);
    for (hit, x) in FOOT.into_iter().zip([125.0, 332.0, 541.0, 748.0, 956.0]) {
        let r = px(h.r.rect(hit));
        near(r.x + r.w / 2.0, x);
        near(r.y, 2110.0 - 85.0);
        near(r.h, 110.0);
    }
    for (hit, y) in SLIDERS.into_iter().zip([1963.0, 2050.0]) {
        let r = px(h.r.rect(hit));
        near(r.y + r.h / 2.0, y - 85.0);
        near(r.x, 54.0);
        near(r.right(), 905.0);
    }
    // the cards' tops, and the places in them
    h.tap(FOOT[1]);
    let area = h.r.ui.area;
    let top = |h: &Hand, card| simple::phone::card_rect(h.r.ui.area, card).expect("a card").y * d;
    near(top(&h, simple::Card::Tools), 1682.0 - 85.0);
    let fill = px(h.r.rect(Hit::Act(Action::SimpleSlot(slot("Fill")))));
    near(fill.x + fill.w / 2.0, 670.5);
    h.tap(FOOT[2]);
    near(top(&h, simple::Card::Brushes), 250.0 - 85.0);
    let first = px(h.r.rect(Hit::SubTool(0)));
    near(first.x, 204.0);
    near(first.right(), 1016.0);
    near(first.y, 351.0 - 85.0);
    h.tap(FOOT[3]);
    near(top(&h, simple::Card::Colour), 892.0 - 85.0);
    let ring = px(h.r.rect(Hit::ColourRing));
    near(ring.x + ring.w / 2.0, 538.5);
    near(ring.y + ring.h / 2.0, 1311.0 - 85.0);
    h.tap(FOOT[4]);
    let strip = simple::phone::strip_rect(area, 1);
    near(strip.x * d, 926.0);
    near(strip.y * d, 219.0 - 85.0);
    near(strip.bottom() * d, 640.0 - 85.0);
}

#[test]
fn the_phones_controls_are_in_reach_apart_and_seen_over_white() {
    for mut h in Hand::phones() {
        let area = h.r.ui.area;
        let f = h.r.frame();
        let all: Vec<(Hit, R)> = HEAD.into_iter().chain(SLIDERS).chain(FOOT).map(|x| (x, h.r.rect(x))).collect();
        for (i, (hit, r)) in all.iter().enumerate() {
            assert!(r.x >= area.x && r.right() <= area.right() && r.y >= area.y && r.bottom() <= area.bottom());
            assert!(r.w >= 40.0 && r.h >= 40.0, "{hit:?} too small for a thumb: {r:?}");
            for (other, o) in &all[i + 1..] {
                let apart = r.right() <= o.x + 0.01
                    || o.right() <= r.x + 0.01
                    || r.bottom() <= o.y + 0.01
                    || o.bottom() <= r.y + 0.01;
                assert!(apart, "{hit:?} {r:?} lies on {other:?} {o:?}");
            }
        }
        // the tools, colours and sliders in the lower third, where the thumb is
        for hit in SLIDERS.into_iter().chain(FOOT) {
            assert!(h.r.rect(hit).y > area.y + area.h * 2.0 / 3.0);
        }
        // over a white canvas each button stands on dark ground with light ink in it
        for hit in HEAD.into_iter().chain(FOOT) {
            let r = h.r.rect(hit);
            let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            let ground = draw::colour_at(&f.shapes, cx, cy - 18.5, WHITE) & 0xFF;
            assert!(ground < 0x60, "{hit:?}: {ground:02X}");
        }
        for i in 0..2 {
            let (t, value) = simple::phone::slider(area, i);
            let cy = t.y + t.h / 2.0;
            for k in [0.1, 0.3, 0.6, 0.9] {
                let dark = (0..140)
                    .map(|s| draw::colour_at(&f.shapes, t.x + t.w * k, cy + s as f32 * 0.1, WHITE) & 0xFF)
                    .min()
                    .expect("steps");
                assert!(dark <= 0x90, "{i} at {k}: {dark:02X}");
            }
            assert!(draw::colour_at(&f.shapes, value.x + 9.0, cy, WHITE) & 0xFF < 0x40);
        }
    }
}

#[test]
fn the_phones_tools_card_takes_every_tool_it_shows() {
    for mut h in Hand::phones() {
        let tools = [
            ("Selection area", ToolMode::Draw),
            ("Liquify", ToolMode::Liquify),
            ("Figure", ToolMode::Figure(0)),
            ("Eraser", ToolMode::Draw),
            ("Fill", ToolMode::Draw),
            ("Eyedropper", ToolMode::Eyedropper),
            ("Text", ToolMode::Draw),
            ("Operation", ToolMode::Operation(0)),
        ];
        for (name, mode) in tools {
            h.tap(FOOT[1]);
            assert_eq!(h.r.ui.card, simple::Card::Tools);
            // (the top row and the sliders make room for the card)
            assert!(h.r.find(HEAD[3]).is_none() && h.r.find(SLIDERS[0]).is_none());
            h.tap(Hit::Act(Action::SimpleSlot(slot(name))));
            assert_eq!((h.r.ui.slot, h.r.t.mode, h.r.ui.card), (slot(name), mode, simple::Card::None), "{name}");
        }
        // the filters' menu, on the screen
        h.tap(FOOT[1]);
        h.tap(Hit::Act(Action::SimpleFilters));
        let area = h.r.ui.area;
        let lines: Vec<R> =
            h.r.ui.hits.iter().filter(|(_, x)| matches!(x, Hit::MenuItem(..))).map(|(r, _)| *r).collect();
        assert!(!lines.is_empty() && lines.iter().all(|r| r.h >= 36.0 && r.y >= area.y && r.bottom() <= area.bottom()));
        assert!(lines.iter().all(|r| r.x >= area.x - 0.1 && r.right() <= area.right() + 0.1));
        // a filter's dialog fits the screen's width too
        h.r.e.set_brush_size(24.0);
        h.tap(Hit::MenuItem(3, None));
        h.tap(Hit::MenuItem(3, Some(2)));
        assert!(matches!(h.r.ui.dialog, Some(Dialog::Adjust(_))));
        let d = h.r.ui.dialog.clone().expect("a dialog").rect_in(h.r.ui.area, 0.0);
        let area = h.r.ui.area;
        assert!(d.x >= area.x - 0.1 && d.right() <= area.right() + 0.1 && d.bottom() <= area.bottom() + 0.1);
    }
}

#[test]
fn the_phones_first_button_changes_pen_and_eraser() {
    for mut h in Hand::phones() {
        let (a, mid, b) = (h.at(10.0, 0.0), h.at(80.0, 0.0), h.at(150.0, 0.0));
        let brush = h.r.ui.slot;
        h.r.e.set_brush_size(24.0);
        h.draw(&[a, b]);
        // (a pencil's grain leaves lighter spots)
        let inked = |h: &mut Hand| (-8..=8).any(|k| h.inked((mid.0 + k as f32, mid.1)));
        assert!(inked(&mut h), "{:?} at {}", h.kind, h.r.ui.density);
        h.tap(FOOT[0]);
        assert_eq!(h.r.ui.slot, simple::ERASER);
        h.r.e.set_brush_size(60.0);
        h.draw(&[a, b]);
        assert!(h.colour(mid) > 0xE0E0E0);
        h.tap(FOOT[0]);
        assert_eq!(h.r.ui.slot, brush);
        // from a tool that is neither, the brush
        h.r.ui.act(&mut h.r.e, &mut h.r.t, Action::SimpleSlot(slot("Fill")));
        h.tap(FOOT[0]);
        assert_eq!(h.r.ui.slot, brush);
    }
}

/// Scrolls the brush list until `hit` shows whole and presses it.
#[track_caller]
fn tap_in_list(h: &mut Hand, card: R, hit: Hit) {
    for _ in 0..60 {
        if h.r.find(hit).is_some() && h.r.rect(hit).h > 59.0 {
            break;
        }
        let from = (card.right() - 60.0, card.y + card.h * 0.7);
        assert!(h.ev(Phase::Down, from));
        for k in 1..=8 {
            h.ev(Phase::Move, (from.0, from.1 - 20.0 * k as f32));
        }
        h.ev(Phase::Up, (from.0, from.1 - 160.0));
    }
    h.tap(hit);
}

#[test]
fn every_group_of_a_tool_is_in_simple_modes_brush_list() {
    let mut seen = 0;
    for mut h in Hand::all().into_iter().chain(Hand::phones()) {
        let phone = h.r.ui.simple_phone();
        for (_, s) in simple::CATEGORIES.into_iter().skip(1) {
            let (last, name, count) = {
                h.r.ui.act(&mut h.r.e, &mut h.r.t, Action::SimpleSlot(s));
                let tool = h.r.e.tools().tool().expect("a tool");
                let g = tool.groups.len() - 1;
                let i = tool.groups[g].sub_tools.len() - 1;
                let count: usize = tool.groups.iter().map(|g| g.sub_tools.len()).sum();
                ((g, i), tool.groups[g].sub_tools[i].name.clone(), count)
            };
            assert_eq!(simple::sub_rows(&h.r.ui, &h.r.e).len(), count);
            if last.0 == 0 {
                continue;
            }
            seen += 1;
            let card = if phone {
                h.tap(FOOT[2]);
                let c = simple::phone::card_rect(h.r.ui.area, simple::Card::Brushes).expect("a card");
                R::new(c.x, c.y, c.w, simple::phone::foot_rect(h.r.ui.area).y - c.y)
            } else {
                h.tool(if s == simple::ERASER { 1 } else { 0 });
                simple::brush_card_rect(h.r.ui.area)
            };
            assert_eq!(h.r.ui.card, simple::Card::Brushes);
            tap_in_list(&mut h, card, Hit::Act(Action::SimpleSub(last.0 as u16, last.1 as u16)));
            assert_eq!(h.r.e.tools().tool().expect("a tool").selected, last.0);
            assert_eq!(h.r.e.tools().sub_tool().name, name);
            // opened again the list stands where the sub tool in hand shows
            h.r.ui.act(&mut h.r.e, &mut h.r.t, Action::SimpleCategory(s));
            h.r.frame();
            assert!(h.r.find(Hit::SubTool(last.1 as u16)).is_some(), "{name} isn't shown");
            h.r.ui.act(&mut h.r.e, &mut h.r.t, Action::SimpleCloseCard);
        }
    }
    assert!(seen >= 14, "only {seen} tools with more than one group");
}

#[test]
fn the_phones_sub_tools_button_shows_any_tools_sub_tools() {
    for mut h in Hand::phones() {
        h.r.ui.act(&mut h.r.e, &mut h.r.t, Action::SimpleSlot(slot("Figure")));
        h.tap(FOOT[2]);
        h.tap(Hit::SubTool(1));
        assert_eq!(h.r.t.mode, ToolMode::Figure(1));
        h.tap(Hit::Act(Action::SimpleCategory(slot("Pen"))));
        assert_eq!((h.r.ui.slot, h.r.t.mode, h.r.ui.card), (slot("Pen"), ToolMode::Draw, simple::Card::Brushes));
        // a press on the canvas over the card closes it
        let a = h.r.ui.area;
        assert!(h.ev(Phase::Down, (a.x + a.w / 2.0, a.y + 4.0)));
        h.ev(Phase::Up, (a.x + a.w / 2.0, a.y + 4.0));
        assert_eq!(h.r.ui.card, simple::Card::None);
    }
}

#[test]
fn the_phones_colour_card_takes_colours() {
    for mut h in Hand::phones() {
        let area = h.r.ui.area;
        h.tap(FOOT[3]);
        let square = h.r.rect(Hit::ColourSquare);
        let ring = h.r.rect(Hit::ColourRing);
        assert!(ring.x >= area.x && ring.right() <= area.right() && ring.y >= area.y);
        // the discs and the hex clear of the ring
        let (cx, cy, r) = (ring.x + ring.w / 2.0, ring.y + ring.h / 2.0, ring.w / 2.0);
        for hit in [Hit::MainColour, Hit::SubColour, Hit::ClearColour] {
            let d = h.r.rect(hit);
            let away = (d.x + d.w / 2.0 - cx).hypot(d.y + d.h / 2.0 - cy);
            assert!(away >= r + d.w / 2.0, "{hit:?} on the ring");
        }
        let at = (square.right() - 1.0, square.y + 1.0);
        h.ev(Phase::Down, at);
        h.ev(Phase::Up, at);
        assert_ne!(h.r.e.colour().rgb_hex() >> 16, 0);
        let main = h.r.e.colour();
        h.tap(Hit::SubColour);
        assert!(h.r.ui.sub_active);
        // the discs keep their colours whichever is drawn with
        let f = h.r.frame();
        let d = h.r.rect(Hit::MainColour);
        assert_eq!(draw::colour_at(&f.shapes, d.x + 8.0, d.y + d.h / 2.0, WHITE), main.rgb_hex());
        h.tap(Hit::MainColour);
        // a tile, on the screen over the foot
        let tile = h.r.rect(Hit::Swatch(3));
        assert!(tile.w > 30.0 && tile.bottom() <= simple::phone::foot_rect(area).y);
        h.tap(Hit::Swatch(3));
        h.tap(Hit::Act(Action::SimpleColourTab(1)));
        let red = h.r.rect(Hit::Slider(SliderId::Hue));
        assert!(red.x >= area.x && red.right() <= area.right() - 50.0);
        h.tap(Hit::ClearColour);
        assert!(h.r.e.clear_colour());
    }
}

#[test]
fn the_tablets_colour_discs_keep_their_colours_whichever_is_drawn_with() {
    let mut h = Hand::new(TABLET, PointerKind::Touch);
    h.r.e.set_colour(Rgba::from_rgb_hex(0xFF0000));
    h.r.e.set_sub_colour(Rgba::from_rgb_hex(0x00FF00));
    for i in [0, 1, 0] {
        h.r.ui.act(&mut h.r.e, &mut h.r.t, Action::SimpleColour(i));
        let f = h.r.frame();
        let at = |i| simple::colour_mid(h.r.ui.area, i);
        assert_eq!(draw::colour_at(&f.shapes, at(0).0, at(0).1, WHITE), 0xFF0000);
        assert_eq!(draw::colour_at(&f.shapes, at(1).0, at(1).1 + 11.5, WHITE), 0x00FF00);
    }
}

#[test]
fn the_phones_layer_strip_scrolls_when_there_are_many() {
    // the tablet's too
    for mut h in Hand::phones().into_iter().chain([Hand::new(TABLET, PointerKind::Touch)]) {
        let first = h.r.e.layer();
        for _ in 0..30 {
            h.r.ui.act(&mut h.r.e, &mut h.r.t, Action::Layer(LayerAction::NewLayer));
        }
        h.r.frame();
        if h.r.ui.simple_phone() {
            assert!(h.r.find(Hit::LayerRow(first)).is_none());
            h.tap(FOOT[4]);
            assert!(simple::phone::strip_rect(h.r.ui.area, 31).bottom() <= h.r.rect(SLIDERS[0]).y);
        }
        assert!(h.r.find(Hit::LayerRow(first)).is_none(), "the lowest of 31 layers needs scrolling");
        let at = {
            let r = h.r.rect(Hit::LayerRow(h.r.e.layer()));
            (r.x + r.w / 2.0, r.y + 230.0)
        };
        for _ in 0..12 {
            h.ev(Phase::Down, at);
            for k in 1..=10 {
                h.ev(Phase::Move, (at.0, at.1 - 20.0 * k as f32));
            }
            h.ev(Phase::Up, (at.0, at.1 - 200.0));
        }
        if h.kind == PointerKind::Touch {
            h.tap(Hit::LayerRow(first));
            assert_eq!(h.r.e.layer(), first);
            // pressed again its settings, all on the screen
            h.tap(Hit::LayerRow(first));
            assert_eq!(h.r.ui.card, simple::Card::Layer);
            let (area, knob) = (h.r.ui.area, h.r.rect(Hit::Slider(SliderId::LayerOpacity)));
            assert!(knob.x >= area.x && knob.w > 60.0, "{knob:?}");
        }
    }
}

/// A split screen or a window drawn small: down to a few units of height.
#[test]
fn the_layer_card_opens_in_a_window_however_low() {
    for layout in [LayoutKind::Tablet, LayoutKind::Mobile] {
        for high in (4..=130).step_by(3) {
            let mut h = Hand::laid_out((1600.0, high as f32 * 2.0, 2.0, 0.0), PointerKind::Touch, layout);
            h.r.ui.open_layer_card();
            h.r.frame();
            assert_eq!(h.r.ui.card, simple::Card::Layer, "{layout:?} {high}");
        }
    }
}

#[test]
fn the_phones_menu_pages_and_dialogs_fit_its_screen() {
    for mut h in Hand::phones() {
        let area = h.r.ui.area;
        h.tap(HEAD[3]);
        let lines: Vec<R> =
            h.r.ui.hits.iter().filter(|(_, x)| matches!(x, Hit::MenuItem(..))).map(|(r, _)| *r).collect();
        assert_eq!(lines.len(), 12);
        assert!(lines.iter().all(|r| r.x >= area.x && r.y >= area.y && r.bottom() <= area.bottom()));
        // Preferences fills the screen as in Studio Mode, and the canvas stays where it was
        let view = h.r.e.viewport();
        let before = h.r.e.to_screen();
        let unit = h.r.ui.density;
        h.tap(Hit::MenuItem(12, None));
        assert!(matches!(h.r.ui.dialog, Some(Dialog::Preferences { .. })));
        assert!((h.r.ui.density / unit - mobile::UNIT_DP).abs() < 1e-4, "not as large as in Studio Mode");
        let area = h.r.ui.area;
        // (the close mark's place for a finger reaches 2.6 units past the edge, as in Studio Mode)
        let off = |r: &R| r.x < area.x - 0.5 || r.right() > area.right() + 3.0;
        let wide: Vec<_> = h.r.ui.hits.iter().filter(|(r, x)| off(r) && !matches!(x, Hit::Block)).collect();
        assert!(wide.is_empty(), "off the screen: {wide:?}");
        assert_eq!(format!("{:?}{:?}", h.r.e.viewport(), h.r.e.to_screen()), format!("{view:?}{before:?}"));
        h.r.ui.dialog = None;
        h.r.frame();
        // the way out's page: its tiles on the screen, and the way back
        h.tap(HEAD[0]);
        assert_eq!(h.r.ui.card, simple::Card::Start);
        let area = h.r.ui.area;
        let tiles: Vec<R> =
            h.r.ui.hits.iter().filter(|(_, x)| matches!(x, Hit::Act(Action::SimpleTile(_)))).map(|(r, _)| *r).collect();
        assert!(tiles.len() >= 3 && tiles.iter().all(|r| r.x >= area.x && r.right() <= area.right()));
        h.tap(Hit::Act(Action::SimpleCloseCard));
        assert_eq!(h.r.ui.card, simple::Card::None);
        // the question before Studio Mode
        h.r.ui.act(&mut h.r.e, &mut h.r.t, Action::SimpleSwitch);
        h.r.frame();
        let yes = h.r.rect(Hit::Act(Action::SimpleMode(false)));
        assert!(yes.x >= area.x && yes.right() <= area.right() && yes.y > area.y + area.h / 2.0);
    }
}

#[test]
fn the_phones_launcher_keeps_clear_of_its_controls() {
    for mut h in Hand::phones() {
        for layers in [false, true] {
            h.r.ui.simple_layers = layers;
            h.r.frame();
            h.r.ui.act(&mut h.r.e, &mut h.r.t, Action::SelectAll);
            h.r.frame();
            let area = h.r.ui.area;
            let canvas = h.r.ui.canvas_rect();
            let bar = build::launcher_rect(&h.r.ui, &h.r.e, canvas).expect("a launcher");
            assert!(bar.x >= area.x && bar.right() <= area.right() + 0.01, "{bar:?} in {area:?}");
            let strip = layers.then(|| simple::phone::strip_rect(area, 1));
            for r in HEAD.into_iter().chain(SLIDERS).map(|x| h.r.rect(x)).chain(strip) {
                let apart = bar.right() <= r.x || r.right() <= bar.x || bar.bottom() <= r.y || r.bottom() <= bar.y;
                assert!(apart, "{bar:?} on {r:?}");
            }
        }
    }
}

#[test]
fn a_phone_on_its_side_keeps_its_form_and_other_layouts_take_the_tablets() {
    let (w, h, d, bar) = PHONE;
    assert!(Hand::phone((h, w, d, bar), PointerKind::Touch).r.ui.simple_phone());
    assert!(!Hand::new(PHONE, PointerKind::Touch).r.ui.simple_phone());
    let mut p = Hand::phone(PHONE, PointerKind::Touch);
    assert!(p.r.ui.simple_phone());
    p.r.ui.set_simple(&mut p.r.e, false);
    assert!(!p.r.ui.simple_phone() && p.r.ui.mobile_shown());
}
