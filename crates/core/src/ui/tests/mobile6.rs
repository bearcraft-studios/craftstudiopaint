//! What a phone showed beside the reference: the edge keyboard over the canvas, the palettes' own
//! words, sliders, tiles and wheel, the menu's words, the light interface's colours (measured on the
//! phone, 2.57 px a unit, 2.056 px a dp, the app from 85 px down the screen).

use super::super::edge;

use super::*;

/// The app's room between the status and the navigation bars as the phone gives it.
const PHONE: (f32, f32, f32) = (1080.0, 2155.0, 2.05625);

fn phone(canvas: (u32, u32)) -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(canvas.0, canvas.1, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    let (w, h, d) = PHONE;
    r.ui.set_window(&mut r.e, w, h, d, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Mobile));
    r.ui.act(&mut r.e, &mut r.t, Action::Theme(ThemeKind::Light));
    r.frame();
    r
}

fn press(r: &mut Rig, x: f32, y: f32) {
    for phase in [Phase::Down, Phase::Up] {
        r.clock += 0.05;
        let ev = PointerEvent::new(3, phase, PointerKind::Touch, x, y, 1.0, 0.0, r.clock);
        r.ui.pointer(&mut r.e, &mut r.t, &ev);
    }
    r.clock += 1.0;
    r.ui.set_clock(r.clock);
    r.frame();
}

fn px_of(r: &mut Rig, hit: Hit) -> [f32; 4] {
    r.frame();
    r.ui.hit_pixels(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown"))
}

fn tap(r: &mut Rig, hit: Hit) {
    let [x, y, w, h] = px_of(r, hit);
    press(r, x + w / 2.0, y + h / 2.0);
}

#[track_caller]
fn near(got: f32, want: f32, by: f32) {
    assert!((got - want).abs() <= by, "got {got}, measured {want}");
}

/// The words' size and left in the phone's pixels.
fn words(r: &mut Rig, wanted: &str) -> (f32, f32) {
    let d = PHONE.2;
    let f = r.frame();
    f.shapes
        .iter()
        .find_map(|s| match s {
            Shape::Text { text, size, x, .. } if text == wanted => Some((size * d, x * d)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{wanted} isn't shown"))
}

/// Shows the edge keyboard's keys (the button's middle is on the screen's edge).
fn open_keys(r: &mut Rig) {
    let k = r.ui.edge_scale() * r.ui.density;
    let b = r.ui.edge.button(r.ui.edge_area().scaled(1.0 / r.ui.edge_scale())).scaled(k);
    press(r, b.x + 10.0, b.y + b.h / 2.0);
    assert!(r.ui.edge.open);
}

#[test]
fn the_edge_keys_lie_over_the_canvas_on_a_phone_which_stays_where_it_is() {
    let mut r = phone((1080, 1080));
    let (area, view) = (r.ui.area, r.e.to_screen());
    let k = r.ui.edge_scale() * r.ui.density;
    let b = r.ui.edge.button(r.ui.edge_area().scaled(1.0 / r.ui.edge_scale())).scaled(k);
    // measured: the button's middle 1616.5 px down the room
    near(b.y + b.h / 2.0, 1616.5, 1.0);
    open_keys(&mut r);
    assert_eq!(r.ui.area, area);
    // the canvas doesn't move
    let now = r.e.to_screen();
    near(now.a, view.a, 1e-5);
    near(now.e, view.e, 0.01);
    near(now.f, view.f, 0.01);
    // the keys 132 px square down the right edge from the top, on whole pixels: T11 as measured
    let keys = r.ui.edge.keys(r.ui.edge_area().scaled(1.0 / r.ui.edge_scale()));
    for (i, (_, c)) in keys.iter().enumerate() {
        let c = c.scaled(k);
        near(c.x, 948.0, 0.05);
        near(c.y, 132.0 * i as f32, 0.05);
        near(c.h, 132.0, 0.05);
    }
    assert_eq!(keys.len(), 16);
    // a press on the column is the keyboard's; beside it the canvas's
    let finger = |x| PointerEvent::new(9, Phase::Down, PointerKind::Touch, x, 1200.0, 1.0, 0.0, 9.0);
    assert!(r.ui.pointer(&mut r.e, &mut r.t, &finger(960.0)));
    let up = PointerEvent::new(9, Phase::Up, PointerKind::Touch, 960.0, 1200.0, 1.0, 0.0, 9.1);
    r.ui.pointer(&mut r.e, &mut r.t, &up);
    assert!(!r.ui.pointer(&mut r.e, &mut r.t, &finger(940.0)));
}

#[test]
fn the_edge_keys_take_the_interfaces_colours_and_the_phones_chevron_keeps_its_way() {
    let mut r = phone((1080, 1080));
    open_keys(&mut r);
    let shapes = r.frame().shapes.clone();
    // measured: `#D1D1D1` over the surround, a little of it showing through; dark lines
    let cells = shapes.iter().filter(|s| matches!(s, Shape::Rect { colour: 0xF2D2_D2D2, .. })).count();
    assert!(cells >= 16, "{cells}");
    assert!(shapes.iter().any(|s| matches!(s, Shape::Ring { colour: 0xFF33_3333, .. })));
    // the chevron's point the farthest left of its lines, the keys open or not
    let point = |shapes: &[Shape]| {
        let lines: Vec<(f32, f32)> = shapes
            .iter()
            .rev()
            .filter_map(|s| if let Shape::Line { x0, x1, .. } = s { Some((*x0, *x1)) } else { None })
            .take(2)
            .collect();
        lines.iter().all(|(from, to)| to < from)
    };
    assert!(point(&shapes));
    // T1's name twice, a hair apart: bold (measured)
    let t1: Vec<f32> = shapes
        .iter()
        .filter_map(|s| if let Shape::Text { text, x, .. } = s { (text == "T1").then_some(*x) } else { None })
        .collect();
    assert!(matches!(t1[..], [a, b] if b > a && b - a < 1.0), "{t1:?}");
    // the tablet's squares stay as they are
    let mut t = edge::EdgeKeyboard::default();
    t.on(2.5, false);
    assert_eq!(t.cell, edge::CELL);
}

#[test]
fn a_phones_tool_settings_reach_across_the_palette_in_the_light_interfaces_colours() {
    let mut r = phone((1080, 1080));
    tap(&mut r, Hit::Act(Action::BarPalette(3)));
    let d = r.ui.density;
    let slider = r.ui.hits.iter().find_map(|(b, h)| matches!(h, Hit::Slider(SliderId::Prop(_))).then_some(b.scaled(d)));
    let s = slider.expect("the brush size's slider");
    // measured: from 171 to 914 px across the screen
    near(s.x, 171.0, 2.0);
    near(s.right(), 914.0, 2.5);
    near(words(&mut r, "Brush Size").0, 20.6, 0.1);
    let shapes = r.frame().shapes.clone();
    let has = |c: u32| shapes.iter().any(|s| matches!(s, Shape::Rect { colour, .. } if *colour == 0xFF00_0000 | c));
    assert!(has(0xF5F5F5) && !has(0x585858), "the boxes light, none of the dark interface's");
    let d = PHONE.2;
    // the strip's grey down the right (measured from 1054 px)
    let side = shapes.iter().any(|s| {
        matches!(s, Shape::Rect { x, w, h, colour: 0xFFE0_E0E0, .. }
        if (x * d - 1054.0).abs() < 1.5 && (w * d - 25.0).abs() < 1.0 && h * d > 600.0)
    });
    assert!(side);
}

#[test]
fn a_phones_colour_tiles_are_square_and_its_wheel_fills_the_palette() {
    let mut r = phone((1080, 1080));
    tap(&mut r, Hit::Act(Action::BarPalette(5)));
    let [_, _, w, h] = px_of(&mut r, Hit::Swatch(9));
    // (measured: 121 px either way with the line)
    near(w, 121.0, 1.5);
    near(h, 121.0, 1.5);
    tap(&mut r, Hit::Act(Action::BarPalette(4)));
    let d = PHONE.2;
    let ring = r
        .frame()
        .shapes
        .iter()
        .filter_map(|s| if let Shape::Ring { r, .. } = s { Some(r * d) } else { None })
        .fold(0.0, f32::max);
    near(ring, 339.0, 3.0);
    let [x, .., w, h] = px_of(&mut r, Hit::MainColour);
    // the main colour's disc 61 px in radius, its middle 148 px in
    near(w, 122.0, 2.0);
    near(h, 122.0, 2.0);
    near(x + w / 2.0, 148.0, 1.5);
}

#[test]
fn a_phones_layer_rows_have_the_paper_under_its_mark_and_light_rims() {
    let mut r = phone((1080, 1080));
    tap(&mut r, Hit::Act(Action::BarPalette(1)));
    let (size, x) = words(&mut r, "Layer 1");
    near(size, 20.6, 0.1);
    near(words(&mut r, "Paper").1, x, 0.1);
    let shapes = r.frame().shapes.clone();
    assert!(
        !shapes.iter().any(|s| matches!(s, Shape::Rect { colour: 0xFF22_2222, .. })),
        "a dark rim in the light interface"
    );
    // the mode's box and the opacity's bar as wide as measured (377 px; the bar's right 1000 px)
    let [mx, _, mw, _] = px_of(&mut r, Hit::Choice(ChoiceId::LayerBlend));
    near(mx, 190.0, 2.0);
    near(mw, 377.0, 3.0);
    let [ox, _, ow, _] = px_of(&mut r, Hit::Slider(SliderId::LayerOpacity));
    near(ox + ow, 1000.0, 3.0);
}

#[test]
fn a_long_list_on_a_phone_has_a_thin_bar_and_no_track() {
    let mut r = phone((1080, 1080));
    tap(&mut r, Hit::Act(Action::BarPalette(5)));
    let d = PHONE.2;
    let bars: Vec<R> = r
        .frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour: 0x9600_0000, .. } => Some(R::new(*x, *y, *w, *h).scaled(d)),
            _ => None,
        })
        .collect();
    assert!(matches!(bars[..], [b] if (b.w - 5.0).abs() < 0.1 && (b.right() - 1050.0).abs() < 1.5), "{bars:?}");
    assert!(r.ui.late_bars.is_empty());
}

#[test]
fn a_phones_menu_has_its_words_as_wide_as_measured_and_the_apps_lines_last() {
    let mut r = phone((1080, 1080));
    tap(&mut r, Hit::Act(Action::MainMenu));
    // (sized by the ink on the phone itself, 181 px of "Return to Home": the app's face there isn't the PC's)
    near(words(&mut r, "Return to Home").0, 25.7, 0.1);
    // the app's settings: the settings first, the app's own lines last (measured)
    let items = super::super::menus::phone_app_items();
    let at = |name: &str| items.iter().position(|i| i.label.starts_with(name)).expect(name);
    assert_eq!(at("Preferences"), 0);
    assert_eq!(at("Version information"), items.len() - 1);
    assert_eq!(items.len(), super::super::menus::logo_items().len());
}

#[test]
fn new_on_a_phone_takes_the_whole_screens_size_and_turns_with_it() {
    use super::super::layouts::DeviceFacts;
    let mut r = phone((1080, 1080));
    let facts = DeviceFacts {
        chrome_os: false,
        width: 1080,
        height: 2340,
        dpi_x: 450.0,
        dpi_y: 450.0,
        brand: String::new(),
        model: String::new(),
    };
    r.ui.layouts.device = Some(facts);
    let size = |r: &mut Rig| {
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        let Some(Dialog::NewCanvas(n)) = &r.ui.dialog else { panic!("New isn't shown") };
        (n.width, n.height)
    };
    assert_eq!(size(&mut r), (1080, 2340));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    r.ui.set_window(&mut r.e, 2155.0, 1080.0, PHONE.2, [0.0; 4]);
    assert_eq!(size(&mut r), (2340, 1080));
}

#[test]
fn a_phones_quick_access_lists_two_across_and_layer_property_names_its_effects() {
    let mut r = phone((1080, 1080));
    tap(&mut r, Hit::Act(Action::BarPalette(0)));
    // measured: 487 px across, 62 px tall
    let [x0, y0, w, h] = px_of(&mut r, Hit::QuickItem(0));
    near(w, 488.0, 1.5);
    near(h, 62.0, 0.5);
    let [x1, y1, ..] = px_of(&mut r, Hit::QuickItem(1));
    near(x1 - x0, w, 0.5);
    near(y1, y0, 0.1);
    tap(&mut r, Hit::Act(Action::BarPalette(2)));
    let (_, border) = words(&mut r, "Border effect");
    let (_, tone) = words(&mut r, "Tone");
    let (_, colour) = words(&mut r, "Layer color");
    // measured: the names from 164, 477 and 788 px
    near(border, 164.0, 3.0);
    near(tone, 477.0, 4.0);
    near(colour, 788.0, 4.0);
    let [x, _, w, h] = px_of(&mut r, Hit::Choice(ChoiceId::Expression));
    near(x, 116.0, 1.5);
    near(w, 800.0, 3.0);
    near(h, 62.0, 1.0);
}

#[test]
fn a_transform_on_a_phone_has_cancel_and_ok_in_words_and_greys_the_other_commands() {
    let mut r = phone((1080, 1080));
    r.ui.act(&mut r.e, &mut r.t, Action::Fill);
    r.ui.act(&mut r.e, &mut r.t, Action::Transform(0));
    assert!(r.e.transforming());
    let [x, y, w, h] = px_of(&mut r, Hit::Act(Action::TransformCancel));
    let [ox, oy, ow, _] = px_of(&mut r, Hit::Act(Action::TransformOk));
    // measured: 485 x 74 px, Cancel first
    near(ox - x, w, 0.5);
    near(w + ow, 485.0, 1.0);
    near(h, 74.0, 0.5);
    near(oy, y, 0.1);
    words(&mut r, "Cancel");
    assert!(!shows(&mut r, Hit::Act(Action::Copy)), "the commands are greyed meanwhile");
    tap(&mut r, Hit::Act(Action::TransformCancel));
    assert!(!r.e.transforming());
    assert!(shows(&mut r, Hit::Act(Action::Copy)));
}

fn shows(r: &mut Rig, hit: Hit) -> bool {
    r.frame();
    r.ui.hit_pixels(hit).is_some()
}

#[test]
fn a_phones_selection_launcher_has_six_buttons_a_tablets_all() {
    use super::super::build::launcher_groups;
    let keys: Vec<&str> = launcher_groups(None, true).iter().flatten().map(|b| b.key).collect();
    assert_eq!(keys, ["deselect", "crop", "invertSelection", "expandSelection", "shrinkSelection", "launcherSettings"]);
    assert_eq!(launcher_groups(None, false).iter().flatten().count(), 13);
}

#[test]
fn a_tool_without_a_brush_has_plain_bubbles_on_a_phone() {
    let mut r = phone((1080, 1080));
    let size = Hit::Slider(SliderId::BrushSize);
    assert!(shows(&mut r, size));
    press(&mut r, 37.0, 340.0 - 85.0);
    assert!(!shows(&mut r, size) && !shows(&mut r, Hit::Slider(SliderId::Opacity)));
    // both bubbles and the tracks still stand there (measured)
    let grey = r.frame().shapes.iter().filter(|s| matches!(s, Shape::Disc { colour: 0xFF95_9595, .. })).count();
    assert_eq!(grey, 2);
}

#[test]
fn a_sub_tools_stroke_is_dark_in_the_light_interface() {
    let mut r = phone((1080, 1080));
    r.ui.act(&mut r.e, &mut r.t, Action::ToolPage(1));
    let id = |r: &mut Rig| {
        r.frame()
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Image { id, .. }
                    if (super::super::images::PREVIEW..super::super::images::THUMBNAIL).contains(id) =>
                {
                    Some(*id)
                }
                _ => None,
            })
            .expect("a sub tool's picture")
    };
    let brightest = |r: &mut Rig| {
        let id = id(r);
        let img = r.ui.images.get(id, &r.e).expect("made");
        img.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 128).map(|p| p[0]).max().unwrap_or(0)
    };
    assert_eq!(brightest(&mut r), 0);
    r.ui.act(&mut r.e, &mut r.t, Action::Theme(ThemeKind::Dark));
    assert!(brightest(&mut r) > 200, "white in the dark interface");
}

#[test]
fn typing_on_a_phones_canvas_puts_the_bars_away_and_leaves_the_canvas() {
    let mut r = phone((1080, 1080));
    r.e.select_tool_named("Text");
    r.frame();
    assert!(shows(&mut r, Hit::Act(Action::MainMenu)) && shows(&mut r, Hit::Act(Action::WorkOnly)));
    let c = r.ui.canvas_rect();
    let d = r.ui.density;
    r.click_at((c.x + c.w / 2.0) * d, (c.y + c.h / 2.0) * d);
    assert!(r.e.editing_text().is_some());
    for hit in [Action::MainMenu, Action::WorkOnly, Action::BarPalette(1), Action::Copy].map(Hit::Act) {
        assert!(!shows(&mut r, hit), "{hit:?}");
    }
    assert_eq!(r.ui.canvas_rect(), c);
}
