//! When an app reads the interface again round the pointers, counted (not timed), and that nothing
//! it shows is late or missing for being read less: a tablet and a phone, in both modes, the app's
//! own steps as the Android app takes them.

use super::*;
use crate::ui::draw::Shape;
use std::collections::HashSet;

/// The Android app round a session: what it does with each report of the pointers.
struct App {
    s: Arc<Session>,
    /// The screen's middle on the canvas, pixels.
    mid: (f32, f32),
    seen: u64,
    shown: UiFrame,
    reads: u32,
    /// What the tools showed over the canvas then.
    over: Vec<Shape>,
    /// What it should have read and didn't.
    missed: Vec<String>,
    checks: u32,
}

impl App {
    fn new(kind: LayoutKind, simple: bool, screen: (f32, f32)) -> App {
        let s = Session::for_app(kind, false);
        s.set_viewport(screen.0, screen.1, 2.0, 0.0, 0.0, 0.0, 0.0);
        if simple {
            s.with_ui(|ui, e, _| ui.set_simple(e, true));
        }
        let (w, h) = s.with_editor(|e| e.canvas_size());
        let m = s.with_editor(|e| {
            e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(w as f32 / 2.0, h as f32 / 2.0))
        });
        let shown = s.ui_frame();
        let mut app =
            App { s, mid: (m.x, m.y), seen: 0, shown, over: Vec::new(), reads: 0, missed: Vec::new(), checks: 0 };
        app.read();
        app
    }

    fn read(&mut self) {
        self.seen = self.s.ui_revision();
        self.shown = self.s.ui_frame();
        self.s.take_requests();
        self.s.ui_wake_after();
        self.over = self.over_now();
        self.reads += 1;
    }

    fn report(&mut self, what: &str, samples: Vec<PointerSample>) {
        let moving = samples.iter().all(|s| s.phase == Phase::Move);
        let after = self.s.pointer_report(samples);
        if if moving { after.revision != self.seen } else { after.read } {
            self.read();
        } else if !moving {
            self.check(what);
        } else {
            self.check_over(what);
        }
    }

    fn over_now(&self) -> Vec<Shape> {
        self.s.look(|st| st.ui.peek_over(&st.editor, &st.touches))
    }

    /// The pointers moved and the interface wasn't read: what shows over the canvas is as it was.
    fn check_over(&mut self, what: &str) {
        let now = self.over_now();
        if now != self.over {
            let at = now.iter().zip(&self.over).position(|(a, b)| a != b);
            let word = |f: &[Shape]| at.and_then(|i| f.get(i)).map(|s| format!("{s:?}")).unwrap_or_default();
            self.missed.push(format!(
                "{what}, moving, over the canvas: {:.100} for {:.100}",
                word(&now),
                word(&self.over)
            ));
        }
    }

    /// The interface wasn't read: a frame read now would be the one shown.
    fn check(&mut self, what: &str) {
        self.checks += 1;
        let (mut now, busy) = self.s.look(|st| {
            st.editor.flush();
            (st.ui.peek(&st.editor, &st.touches), st.editor.stroking() || st.touches.moving_canvas())
        });
        let mut shown = self.shown.clone();
        // (the border marches by itself: see `ui_border`; its dashes are now more, now fewer)
        for f in [&mut now, &mut shown] {
            let (from, to) = (f.border_from, f.border_to);
            f.shapes.drain(from as usize..to as usize);
            let places = f.system_text.iter_mut().chain(&mut f.system_face);
            for i in places.chain([&mut f.fade_from, &mut f.fade_to, &mut f.border_to]) {
                assert!(*i <= from || *i >= to, "nothing else is told of the border's shapes");
                *i = if *i >= to { *i - (to - from) } else { *i };
            }
        }
        if busy {
            // the thumbnails follow a stroke once it is over
            for s in now.shapes.iter_mut().chain(&mut shown.shapes) {
                if let Shape::Image { version, .. } = s {
                    *version = 0;
                }
            }
        }
        if now != shown {
            let at = now.shapes.iter().zip(&shown.shapes).position(|(a, b)| a != b);
            let words = |f: &UiFrame| at.and_then(|i| f.shapes.get(i)).map(|s| format!("{s:?}")).unwrap_or_default();
            self.missed.push(format!(
                "{what}: {} shapes for {}, {at:?}: {:.140} for {:.140}",
                now.shapes.len(),
                shown.shapes.len(),
                words(&now),
                words(&shown)
            ));
        }
    }

    fn at(&self, id: u64, phase: Phase, kind: PointerKind, dx: f32, dy: f32) -> PointerSample {
        let (x, y) = (self.mid.0 + dx, self.mid.1 + dy);
        let (pressure, radius) = if kind == PointerKind::Pen { (0.7, 0.0) } else { (1.0, 20.0) };
        PointerSample { id, phase, kind, x, y, pressure, radius, tilt: f32::NAN, azimuth: f32::NAN, age: 0.0 }
    }

    fn one(&mut self, what: &str, phase: Phase, kind: PointerKind, dx: f32, dy: f32) {
        self.s.set_pointer_buttons(PointerButtons::default());
        let s = self.at(1, phase, kind, dx, dy);
        self.report(&format!("{what} {phase:?}"), vec![s]);
    }

    fn stroke(&mut self, what: &str, kind: PointerKind) {
        self.one(what, Phase::Down, kind, -60.0, 0.0);
        for i in 1..=5 {
            self.one(what, Phase::Move, kind, -60.0 + i as f32 * 20.0, i as f32 * 5.0);
        }
        self.one(what, Phase::Up, kind, 40.0, 25.0);
    }

    fn two_fingers(&mut self, what: &str) {
        // (straight after a pen they are the hand beside it, and move nothing)
        self.s.look(|st| st.touches.pen_long_gone());
        let (one, two) = (format!("{what} first finger"), format!("{what} second finger"));
        let finger = |app: &App, id: u64, phase: Phase, dx: f32| app.at(id, phase, PointerKind::Touch, dx, 0.0);
        self.report(&one, vec![finger(self, 1, Phase::Down, -80.0)]);
        self.report(&two, vec![finger(self, 2, Phase::Down, 80.0)]);
        for i in 1..=10 {
            let d = 80.0 + i as f32 * 8.0;
            self.report(what, vec![finger(self, 1, Phase::Move, -d), finger(self, 2, Phase::Move, d)]);
        }
        self.report(&two, vec![finger(self, 2, Phase::Up, 160.0)]);
        self.report(&one, vec![finger(self, 1, Phase::Up, -160.0)]);
    }

    fn builds(&self) -> u32 {
        self.s.look(|st| st.ui.builds)
    }
}

const TABLET: (f32, f32) = (2560.0, 1600.0);
const PHONE: (f32, f32) = (720.0, 1600.0);

/// Every form of the interface: its name, layout, Simple Mode, screen.
const FORMS: [(&str, LayoutKind, bool, (f32, f32)); 4] = [
    ("tablet", LayoutKind::Tablet, false, TABLET),
    ("tablet, simple", LayoutKind::Tablet, true, TABLET),
    ("phone", LayoutKind::Mobile, false, PHONE),
    ("phone, simple", LayoutKind::Mobile, true, PHONE),
];

#[test]
fn a_press_on_the_canvas_builds_nothing_before_the_strokes_first_samples() {
    for (name, kind, simple, screen) in FORMS {
        // (builds and reads by the press itself; by the whole stroke; by two fingers)
        let run = |always: bool| {
            let mut app = App::new(kind, simple, screen);
            // a finger draws nothing here: two of them only move the canvas
            app.s.set_gesture_settings(GestureSettings { finger_drawing: false, ..app.s.gesture_settings() });
            app.s.look(|st| st.ui.read_always = always);
            app.stroke("warm up", PointerKind::Pen);
            app.read();
            let from = |app: &App| (app.builds(), app.reads);
            let since = |app: &App, was: (u32, u32)| (app.builds() - was.0, app.reads - was.1);
            let was = from(&app);
            app.one("pen", Phase::Down, PointerKind::Pen, -60.0, 0.0);
            let press = since(&app, was);
            for i in 1..=40 {
                app.one("pen", Phase::Move, PointerKind::Pen, -60.0 + i as f32 * 3.0, i as f32);
            }
            app.one("pen", Phase::Up, PointerKind::Pen, 60.0, 40.0);
            let stroke = since(&app, was);
            assert!(app.s.with_editor(|e| e.can_undo() && !e.stroking()));
            app.read();
            let was = from(&app);
            app.two_fingers("fingers");
            let fingers = since(&app, was);
            assert_eq!(app.missed, Vec::<String>::new());
            (press, stroke, fingers)
        };
        let (before, now) = (run(true), run(false));
        eprintln!(
            "LAG interface, {name}: (builds, reads) by a press {:?} -> {:?}, a whole stroke {:?} -> {:?}, two fingers {:?} -> {:?}",
            before.0, now.0, before.1, now.1, before.2, now.2
        );
        assert_eq!(before, ((2, 1), (3, 2), (6, 4)), "{name}: as it was");
        assert_eq!(now.0, (0, 0), "{name}: a press before the stroke's first samples");
        assert_eq!(now.1, (1, 1), "{name}: a stroke shows once, when it is over");
        assert_eq!(now.2, (1, 1), "{name}: two fingers show once, when they are done");
    }
}

#[test]
fn whatever_a_press_changes_is_read_whichever_tool_is_in_hand() {
    let (mut missed, mut checks, mut reads) = (Vec::new(), 0, 0);
    // (on the tablet with a selection showing too)
    let forms = FORMS.map(|f| (f, false)).into_iter().chain([(FORMS[0], true)]);
    for ((name, kind, simple, screen), selected) in forms {
        let name = if selected { "tablet, a selection" } else { name };
        let tools: Vec<(usize, usize, usize)> = Session::for_app(kind, false).with_editor(|e| {
            let mut all = Vec::new();
            for (t, tool) in e.tools().tools.iter().enumerate() {
                for (g, group) in tool.groups.iter().enumerate() {
                    // (brushes alike but for their settings: a few of each group)
                    all.extend((0..group.sub_tools.len().min(3)).map(|s| (t, g, s)));
                }
            }
            all
        });
        assert!(tools.len() > 40, "{}", tools.len());
        for (t, g, k) in tools {
            let mut app = App::new(kind, simple, screen);
            let words = app.s.with_ui(|ui, e, touches| {
                let tools = e.tools_mut();
                tools.select_tool(t);
                tools.select_group(g);
                tools.select_sub_tool(k);
                ui.follow_tool(e, touches);
                format!("{name}, {} \u{203a} {}", e.tools().tool().map_or("", |t| &t.name), e.tools().sub_tool().name)
            });
            app.read();
            if selected {
                mark_canvas(&mut app, "a selection");
            }
            app.s.hover(app.mid.0 - 60.0, app.mid.1);
            if app.s.ui_revision() != app.seen {
                app.read();
            }
            app.stroke(&format!("{words}: pen"), PointerKind::Pen);
            // a tap, and one more on what the first left (a line's next corner, a box's handle)
            for n in ["tap", "second tap"] {
                app.one(&format!("{words}: {n}"), Phase::Down, PointerKind::Pen, 10.0, 10.0);
                app.one(&format!("{words}: {n}"), Phase::Up, PointerKind::Pen, 10.0, 10.0);
            }
            app.stroke(&format!("{words}: finger"), PointerKind::Touch);
            app.two_fingers(&format!("{words}: two fingers"));
            missed.append(&mut app.missed);
            checks += app.checks;
            reads += app.reads;
        }
    }
    eprintln!("LAG interface, every tool: {reads} reads, {checks} presses and lifts left it as it was");
    for m in missed.iter().take(60) {
        eprintln!("MISSED {m}");
    }
    assert!(missed.is_empty(), "{} not shown", missed.len());
    assert!(checks > 500, "{checks}");
}

/// Something of each kind over the canvas.
fn mark_canvas(app: &mut App, what: &str) {
    use craftstudiopaint_engine::geom::Vec2;
    app.s.with_ui(|ui, e, _| match what {
        "a selection" => {
            e.select_all();
            e.shrink_selection(200.0, false, true);
        }
        "the grid" => {
            e.set_grid_shown(true);
        }
        "the ruler bars" => ui.ruler_bar = true,
        "a ruler" => {
            let (a, b) = (Vec2::new(300.0, 0.0), Vec2::new(300.0, 100.0));
            let ruler = craftstudiopaint_engine::rulers::Ruler::Symmetry { a, b, lines: 2, mirror: true };
            let (mut doc, id) = (e.document().clone(), e.layer());
            doc.layer_mut(id).unwrap().rulers.push(ruler);
            e.replace_document(doc);
        }
        _ => {}
    });
    app.read();
}

#[test]
fn a_stroke_under_a_selection_rulers_or_the_grid_reads_nothing_and_they_follow_two_fingers() {
    for what in ["nothing", "a selection", "the grid", "the ruler bars", "a ruler"] {
        for (name, kind, simple, screen) in FORMS {
            if what == "the ruler bars" && name != "tablet" {
                continue;
            }
            let run = |by_revision: bool| {
                let mut app = App::new(kind, simple, screen);
                app.s.set_gesture_settings(GestureSettings { finger_drawing: false, ..app.s.gesture_settings() });
                app.stroke("warm up", PointerKind::Pen);
                mark_canvas(&mut app, what);
                app.s.look(|st| st.ui.over_by_revision = by_revision);
                app.read();
                assert_eq!(
                    app.over.iter().any(|s| !matches!(s, Shape::Clip { .. } | Shape::Unclip)),
                    !matches!(what, "nothing" | "the ruler bars"),
                    "{name}, {what}"
                );
                let ants = |app: &App| app.s.look(|st| st.ui.ants) as u32;
                let (reads, marched) = (app.reads, ants(&app));
                app.one("pen", Phase::Down, PointerKind::Pen, -60.0, 0.0);
                for i in 1..=40 {
                    app.one("pen", Phase::Move, PointerKind::Pen, -60.0 + i as f32 * 3.0, i as f32);
                }
                let stroke = (app.reads - reads, ants(&app) - marched);
                app.one("pen", Phase::Up, PointerKind::Pen, 60.0, 40.0);
                app.read();
                let reads = app.reads;
                app.two_fingers("fingers");
                (stroke, app.reads - reads, app.missed)
            };
            let (before, now) = (run(true), run(false));
            eprintln!(
                "LAG interface, {name}, {what} over the canvas: reads by a stroke's 41 samples {} -> {} ({} steps of the border), by two fingers' 10 {} -> {}, left behind {} -> {}",
                before.0.0,
                now.0.0,
                now.0.1,
                before.1,
                now.1,
                before.2.len(),
                now.2.len()
            );
            assert_eq!(now.2, Vec::<String>::new(), "{name}, {what}");
            assert_eq!(now.0.0, 0, "{name}, {what}: the border's {} steps read nothing", now.0.1);
            if what == "a selection" {
                assert!(before.0.0 >= 30, "{name}: as it was {:?}", before.0);
            }
            if what != "nothing" {
                assert!(now.1 >= 5, "{name}, {what}: they follow the canvas");
            }
        }
    }
}

#[test]
fn a_report_of_many_samples_locks_and_looks_after_the_state_once() {
    // two fingers with eight samples each gathered since the last report, sixty reports
    let run = |at_once: bool| {
        let app = App::new(LayoutKind::Tablet, false, TABLET);
        for (id, dx) in [(1, -80.0), (2, 80.0)] {
            app.s.pointer_report(vec![app.at(id, Phase::Down, PointerKind::Touch, dx, 0.0)]);
        }
        app.s.look(|st| st.counts = Counts::default());
        for i in 0..60 {
            let mut samples = Vec::new();
            for (id, side) in [(1, -1.0), (2, 1.0)] {
                for k in 0..8 {
                    let d = 80.0 + (i * 8 + k) as f32 * 0.5;
                    samples.push(app.at(id, Phase::Move, PointerKind::Touch, side * d, 0.0));
                }
            }
            if at_once {
                app.s.pointer_report(samples);
            } else {
                for s in samples {
                    app.s.pointer_sample(
                        s.id, s.phase, s.kind, s.x, s.y, s.pressure, s.radius, s.tilt, s.azimuth, s.age,
                    );
                }
                app.s.ui_revision();
            }
        }
        (app.s.look(|st| st.counts), app.s.with_editor(|e| e.zoom()))
    };
    let ((before, zoom_before), (now, zoom)) = (run(false), run(true));
    eprintln!(
        "LAG session, 60 reports of 16 samples: locks {} -> {}, looked after and woken {} -> {}",
        before.locks, now.locks, before.looked_after, now.looked_after
    );
    // (the lock that reads the counts is one of them)
    assert_eq!(before, Counts { locks: 60 * 17 + 1, looked_after: 60 * 17 });
    assert_eq!(now, Counts { locks: 60 + 1, looked_after: 60 });
    assert!((zoom / zoom_before - 1.0).abs() < 1e-4, "the canvas follows alike: {zoom} {zoom_before}");
}

#[test]
fn an_app_keeps_more_texts_than_every_palette_open_at_once_shows() {
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.set_viewport(TABLET.0, TABLET.1, 2.0, 0.0, 0.0, 0.0, 0.0);
    // laid out again for another size, not for another colour
    let texts = |f: &UiFrame| -> HashSet<(String, u32)> {
        f.shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, size, .. } | Shape::TextUp { text, size, .. } => {
                    Some((text.clone(), size.to_bits()))
                }
                _ => None,
            })
            .collect()
    };
    let shipped = texts(&s.ui_frame()).len();
    // each palette in a window of its own, as tall as the screen
    s.with_ui(|ui, _, _| {
        for (i, p) in ui::layout::Palette::all().into_iter().enumerate() {
            ui.work.bring(p);
            let at = (20.0 + i as f32 * 30.0, 40.0);
            ui.work.dock(ui::docking::Dragged::Palette(p), None, (300.0, 700.0), at);
        }
    });
    let open = texts(&s.ui_frame());
    let floats = s.with_ui(|ui, _, _| ui.work.floats.len());
    assert!(floats >= 15, "{floats}");
    // and what the menus add, each opened over them
    let mut all = open.clone();
    for menu in 0..10 {
        s.with_ui(|ui, _, _| ui.open_menu(menu));
        all.extend(texts(&s.ui_frame()));
        s.with_ui(|ui, _, _| ui.menu = None);
    }
    eprintln!(
        "LAG texts: {shipped} different ones as shipped, {} with {floats} palettes open, {} with every menu too; {TEXTS_KEPT} kept (256 before)",
        open.len(),
        all.len()
    );
    assert!(open.len() > shipped);
    assert!(all.len() < TEXTS_KEPT as usize, "{}", all.len());
}

/// Where the last text showing that reads `label` is, pixels: a list too long for the screen is
/// drawn up with a finger until it shows.
fn find_text(app: &mut App, screen: (f32, f32), label: &str) -> (f32, f32) {
    for _ in 0..12 {
        let at = app.shown.shapes.iter().rev().find_map(|s| match s {
            Shape::Text { text, x, y, w, h, .. } if text == label => Some(((x + w / 2.0) * 2.0, (y + h / 2.0) * 2.0)),
            _ => None,
        });
        if let Some((x, y)) = at.filter(|(_, y)| *y < screen.1 - 10.0) {
            assert!((0.0..screen.0).contains(&x) && y > 0.0, "{label} at {x}, {y} on {screen:?}");
            return (x, y);
        }
        // (on a phone's side the list is the right half)
        let (x, y) = (screen.0 * 0.75 - app.mid.0, screen.1 * 0.75 - app.mid.1);
        let step = screen.1 / 40.0;
        for (phase, k) in [(Phase::Down, 0.0), (Phase::Move, 5.0), (Phase::Move, 10.0), (Phase::Up, 10.0)] {
            let s = app.at(1, phase, PointerKind::Touch, x, y - step * k);
            app.report(label, vec![s]);
        }
        app.read();
    }
    panic!("{label} doesn't show");
}

#[test]
fn the_log_is_shared_from_simple_mode_and_on_phones_too() {
    let screens = [
        ("tablet, simple", LayoutKind::Tablet, true, TABLET),
        ("phone, simple", LayoutKind::Mobile, true, PHONE),
        ("phone on its side, simple", LayoutKind::Mobile, true, (1600.0, 720.0)),
        ("phone", LayoutKind::Mobile, false, PHONE),
        ("phone on its side", LayoutKind::Mobile, false, (1600.0, 720.0)),
    ];
    for (name, kind, simple, screen) in screens {
        let mut app = App::new(kind, simple, screen);
        app.s.with_ui(|ui, e, t| if simple { ui.act(e, t, ui::Action::SimpleMenu) } else { ui.main_menu() });
        app.read();
        if !simple {
            let (x, y) = find_text(&mut app, screen, "Help");
            for phase in [Phase::Down, Phase::Up] {
                let s = app.at(1, phase, PointerKind::Touch, x - app.mid.0, y - app.mid.1);
                app.report("Help", vec![s]);
            }
        }
        // (the app takes what is asked with the read after the lift: asked here before that)
        let (x, y) = find_text(&mut app, screen, "Share Log...");
        for phase in [Phase::Down, Phase::Up] {
            app.s.pointer_now(1, phase, PointerKind::Touch, x, y, 1.0, 20.0);
        }
        assert!(matches!(app.s.take_requests().as_slice(), [UiRequest::ShareLog]), "{name}");
    }
}

/// After a crash each layout offers the log over the canvas: Share Log hands it over, and it goes when
/// pressed, or by itself; a dialog hides it and nothing waits for it.
#[test]
fn a_crashed_run_s_log_is_offered_in_every_layout() {
    let screens = [
        ("desktop", LayoutKind::Desktop, false, TABLET),
        ("tablet", LayoutKind::Tablet, false, TABLET),
        ("tablet, simple", LayoutKind::Tablet, true, TABLET),
        ("phone", LayoutKind::Mobile, false, PHONE),
        ("phone, simple", LayoutKind::Mobile, true, PHONE),
    ];
    for (name, kind, simple, screen) in screens {
        for (label, asked) in [("Share Log...", true), ("Close", false)] {
            let mut app = App::new(kind, simple, screen);
            app.s.with_ui(|ui, _, _| ui.offer_log());
            app.read();
            let (x, y) = find_text(&mut app, screen, label);
            for phase in [Phase::Down, Phase::Up] {
                app.s.pointer_now(1, phase, PointerKind::Touch, x, y, 1.0, 20.0);
            }
            assert_eq!(app.s.take_requests().contains(&UiRequest::ShareLog), asked, "{name}: {label}");
            assert!(app.s.with_ui(|ui, _, _| ui.log_offer.is_none()), "{name}: {label}");
        }
    }
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.with_ui(|ui, _, _| {
        ui.offer_log();
        ui.set_clock(10.0);
        ui.tell("a dialog".to_owned());
        ui.set_clock(100.0);
        assert!(ui.log_offer.is_some());
        ui.dialog = None;
        ui.set_clock(101.0);
        ui.set_clock(130.0);
        assert!(ui.log_offer.is_some());
        ui.set_clock(131.0);
        assert!(ui.log_offer.is_none());
    });
}

/// The next start after a crash has the offer, one after a run that ended well not.
#[test]
fn a_start_after_a_crash_offers_the_log_once() {
    let dir = std::env::temp_dir().join(format!("csp-log-offer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    crate::applog::runs::crashed();
    for offered in [true, false] {
        let s = Session::for_app(LayoutKind::Tablet, false);
        s.use_settings_folder(dir.to_string_lossy().into_owned());
        assert_eq!(s.with_ui(|ui, _, _| ui.log_offer.is_some()), offered);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_marching_border_is_drawn_anew_and_nothing_else_is_built() {
    for (name, kind, simple, screen) in FORMS {
        let mut app = App::new(kind, simple, screen);
        mark_canvas(&mut app, "a selection");
        app.read();
        let builds = |app: &App| app.s.look(|st| st.ui.builds);
        let before = builds(&app);
        let mut phases = Vec::new();
        for step in 0..8 {
            let (border, mut whole) = app.s.look(|st| {
                let now = 100.0 + (f64::from(step) + 0.5) * ui::ANTS_STEP;
                let border = st.ui.border(&st.editor, now).expect("a selection's border");
                // the frame built whole at that time
                (border, st.ui.peek(&st.editor, &st.touches))
            });
            assert!((border.after - ui::ANTS_STEP / 2.0).abs() < 1e-6, "{name}: {}", border.after);
            let (from, to) = (whole.border_from as usize, whole.border_to as usize);
            assert!(from < to, "{name}: a border in the frame");
            assert!(border.shapes == whole.shapes[from..to], "{name}, step {step}: the frame's own border");
            // all else is the frame read before it marched, under the same clip
            assert_eq!(from, app.shown.border_from as usize);
            assert!(whole.shapes[to..] == app.shown.shapes[app.shown.border_to as usize..], "{name}, step {step}");
            assert!(whole.shapes.drain(..from).eq(app.shown.shapes[..from].iter().cloned()), "{name}, step {step}");
            phases.push(border.shapes);
        }
        phases.dedup();
        assert_eq!(phases.len(), 8, "{name}: it marches");
        assert_eq!(builds(&app), before, "{name}: nothing built");
        // what a step wakes: the border alone (before: the interface, built whole)
        let unread = app.s.look(|st| {
            st.ui.ants += 1;
            st.ui.unread(&st.editor, &st.touches)
        });
        assert!(!unread && app.s.ui_border().is_some(), "{name}");
        assert_eq!(builds(&app), before, "{name}");
        app.s.with_ui(|ui, _, _| ui.selection_border = false);
        assert!(app.s.ui_border().is_none());
        let off = app.s.ui_frame_if_new().expect("another frame");
        assert_eq!(off.border_from, off.border_to);
    }
}
