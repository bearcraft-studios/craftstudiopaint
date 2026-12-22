//! Simple Mode as a hand works it, on a phone (720 x 1600 px, at two densities) and a tablet: every
//! tool of its bar pressed and used on the canvas by a finger and by a pen, its brush list's stroke
//! pictures and its sliders over a white canvas.

use super::*;

/// The screens: wide and high in pixels, the pixels a unit, the status bar's pixels.
const PHONE: (f32, f32, f32, f32) = (720.0, 1600.0, 2.0, 48.0);
const PHONE_SMALL_UNITS: (f32, f32, f32, f32) = (720.0, 1600.0, 1.23, 48.0);
const TABLET: (f32, f32, f32, f32) = (1600.0, 2560.0, 2.5, 100.0);
const WHITE: u32 = 0xFFFFFF;

struct Hand {
    r: Rig,
    kind: PointerKind,
}

impl Hand {
    fn new((w, h, d, bar): (f32, f32, f32, f32), kind: PointerKind) -> Hand {
        let mut r = Rig {
            e: Editor::new(Document::new(w as u32, h as u32, 72)),
            t: Touches::default(),
            ui: Ui::new(LayoutKind::Tablet, false),
            clock: 0.0,
        };
        r.ui.set_window(&mut r.e, w, h, d, [0.0, bar, 0.0, 0.0]);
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
            let id = palettes::stroke_picture(&h.r.e, i).expect("a stroke");
            let b = h.r.rect(Hit::SubTool(i as u8));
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
        let last = Hit::SubTool(count as u8 - 1);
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
