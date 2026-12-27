//! Lines laid point by point, as a pen, a finger and a mouse lay them: each point goes with the pointer until
//! it lifts, the line shows open through what is laid, and the last point can be taken back.

use craftstudiopaint_engine::comic::{self, BalloonShape};
use craftstudiopaint_engine::document::Document;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::vector::CurveKind;

use super::comic::{CURVE_BALLOON, SPEED, TAIL, stream_index};
use super::figures::{BEZIER, CONTINUOUS};
use super::frames::{FrameSketch, Mark, POLYLINE};
use super::rulers::{CURVE_BEZIER, CURVE_POLYLINE, CURVE_QUADRATIC, RulerSketch};
use super::{Editor, Viewport};
use crate::touch::{Phase, PointerEvent, PointerKind, ToolMode, Touches};

const PEN: PointerKind = PointerKind::Pen;

struct Hand {
    e: Editor,
    t: Touches,
    now: f64,
    kind: PointerKind,
}

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

impl Hand {
    /// A canvas of 800 x 600 at its actual size, `mode` in hand.
    fn new(mode: ToolMode, kind: PointerKind) -> Hand {
        let mut e = Editor::new(Document::new(800, 600, 72));
        e.set_viewport(Viewport { width: 800.0, height: 600.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        let mut t = Touches::default();
        t.mode = mode;
        Hand { e, t, now: 1.0, kind }
    }

    fn event(&mut self, phase: Phase, p: Vec2) {
        let at = self.e.to_screen().apply(p);
        self.t.handle(&mut self.e, PointerEvent::new(5, phase, self.kind, at.x, at.y, 0.7, 0.0, self.now));
    }

    /// A press at `a` dragged to `b` (canvas), a second after the last.
    fn drag(&mut self, a: Vec2, b: Vec2) {
        self.now += 1.0;
        self.event(Phase::Down, a);
        for k in 1..=8 {
            self.now += 0.02;
            self.event(Phase::Move, a.lerp(b, k as f32 / 8.0));
        }
        self.event(Phase::Up, b);
    }

    /// A tap at `p` so long after the last one lifted.
    fn tap(&mut self, p: Vec2, after: f64) {
        self.now += after;
        self.event(Phase::Down, p);
        self.now += 0.05;
        self.event(Phase::Up, p);
    }

    fn line(&self) -> (Vec<Vec2>, Vec<(Vec2, Mark)>) {
        match self.e.comic_sketch() {
            Some(FrameSketch::Line { path, points, .. }) => (path, points),
            other => panic!("{other:?}"),
        }
    }

    fn shapes(&self) -> Vec<BalloonShape> {
        let l = self.e.document().layer(self.e.layer()).unwrap();
        l.balloons.iter().map(|b| b.shape.clone()).collect()
    }
}

fn near(a: Vec2, b: Vec2) -> bool {
    a.distance(b) < 0.6
}

fn all_near(a: &[Vec2], b: &[Vec2]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(*a, *b))
}

/// The points the line shows are `want`.
fn at(points: &[(Vec2, Mark)], want: &[Vec2]) -> bool {
    all_near(&points.iter().map(|p| p.0).collect::<Vec<_>>(), want)
}

#[test]
fn a_curve_balloons_points_go_with_the_pointer_and_its_line_stays_open() {
    for kind in [PEN, PointerKind::Touch, PointerKind::Mouse] {
        let mut h = Hand::new(ToolMode::Balloon(CURVE_BALLOON), kind);
        // the first press lays the first point, its drag the second under the pointer
        h.now += 1.0;
        h.event(Phase::Down, v(200.0, 150.0));
        for (k, p) in [v(230.0, 190.0), v(260.0, 280.0), v(180.0, 330.0)].into_iter().enumerate() {
            h.now += 0.02;
            h.event(Phase::Move, p);
            let (path, points) = h.line();
            assert!(at(&points, &[v(200.0, 150.0), p]), "{kind:?} {k}: {points:?}");
            assert!(near(path[0], v(200.0, 150.0)) && near(path[path.len() - 1], p));
        }
        h.event(Phase::Up, v(180.0, 330.0));
        // a press's point goes with the pointer until it lifts
        h.now += 1.0;
        h.event(Phase::Down, v(400.0, 400.0));
        h.event(Phase::Move, v(450.0, 380.0));
        h.event(Phase::Move, v(480.0, 300.0));
        let laid = [v(200.0, 150.0), v(180.0, 330.0), v(480.0, 300.0)];
        assert!(at(&h.line().1, &laid), "{kind:?}: {:?}", h.line().1);
        h.event(Phase::Up, v(480.0, 300.0));
        // the line through them, from the first to the last and not back, nor out to anywhere else
        let (path, points) = h.line();
        assert!(at(&points, &laid) && points.iter().all(|p| p.1 == Mark::Circle));
        assert!(near(path[0], laid[0]) && near(path[path.len() - 1], laid[2]), "{kind:?}: open");
        let (x0, y0, x1, y1) = comic::bounds(&path).unwrap();
        assert!(x0 > 120.0 && y0 > 140.0 && x1 < 500.0 && y1 < 430.0, "{kind:?}: {x0} {y0} {x1} {y1}");
        assert!(h.shapes().is_empty());
    }
}

#[test]
fn where_the_pen_was_before_is_no_place_the_line_goes_to() {
    let mut h = Hand::new(ToolMode::Balloon(CURVE_BALLOON), PEN);
    // the pen hovers far off, then draws
    let far = h.e.to_screen().apply(v(780.0, 20.0));
    h.e.hover_at(Some(far));
    h.drag(v(200.0, 150.0), v(180.0, 330.0));
    h.tap(v(400.0, 400.0), 1.0);
    let path = h.line().0;
    assert!(near(path[path.len() - 1], v(400.0, 400.0)));
    assert!(path.iter().all(|p| p.x < 420.0));
    // over the canvas again (a mouse, a pen that hovers): the line ahead, to where it is
    let over = h.e.to_screen().apply(v(500.0, 200.0));
    h.e.hover_at(Some(over));
    let (path, points) = h.line();
    assert!(near(path[path.len() - 1], v(500.0, 200.0)) && points.len() == 3);
}

#[test]
fn a_tap_by_the_first_point_closes_a_curve_balloon() {
    for (kind, off) in [(PEN, 8.0), (PointerKind::Touch, 14.0), (PointerKind::Mouse, 4.0)] {
        let mut h = Hand::new(ToolMode::Balloon(CURVE_BALLOON), kind);
        let steps = h.e.history_done();
        h.drag(v(200.0, 150.0), v(180.0, 330.0));
        // (two points make no balloon: this lays a third)
        h.tap(v(400.0, 400.0), 1.0);
        h.tap(v(420.0, 200.0), 1.0);
        assert!(h.e.comic_making());
        h.tap(v(200.0 + off, 150.0), 1.0);
        assert!(!h.e.comic_making(), "{kind:?}");
        let BalloonShape::Curve(points) = &h.shapes()[0] else { panic!("{:?}", h.shapes()) };
        let want = [v(200.0, 150.0), v(180.0, 330.0), v(400.0, 400.0), v(420.0, 200.0)];
        assert!(all_near(points, &want), "no point where it was closed: {points:?}");
        assert_eq!(h.e.history_done(), steps + 1);
    }
}

#[test]
fn a_tap_on_the_last_point_makes_it_a_corner_and_a_double_tap_ends_the_line() {
    let mut h = Hand::new(ToolMode::Balloon(CURVE_BALLOON), PEN);
    h.drag(v(200.0, 150.0), v(180.0, 330.0));
    // soon after a drag whose point it is, too
    h.tap(v(182.0, 331.0), 0.2);
    let (_, points) = h.line();
    assert_eq!(points.iter().map(|p| p.1).collect::<Vec<_>>(), [Mark::Circle, Mark::Corner]);
    // and back
    h.tap(v(180.0, 330.0), 1.0);
    assert!(h.line().1.iter().all(|p| p.1 == Mark::Circle));
    h.tap(v(180.0, 330.0), 1.0);
    h.tap(v(400.0, 400.0), 1.0);
    h.tap(v(420.0, 200.0), 1.0);
    // a double tap on the last point, laid a while ago: done, and that point no corner for it
    h.tap(v(420.0, 200.0), 1.0);
    h.tap(v(421.0, 200.0), 0.2);
    assert!(!h.e.comic_making());
    let shapes = h.shapes();
    let BalloonShape::Curved { kind: CurveKind::Spline, points } = &shapes[0] else { panic!("{shapes:?}") };
    assert_eq!(points.iter().map(|p| p.corner).collect::<Vec<_>>(), [false, true, false, false]);
    // laid and doubled at once, as well
    h.tap(v(500.0, 100.0), 1.0);
    h.tap(v(600.0, 100.0), 1.0);
    h.tap(v(600.0, 200.0), 1.0);
    h.tap(v(600.0, 200.0), 0.2);
    assert!(!h.e.comic_making() && h.shapes().len() == 2);
    assert!(matches!(&h.shapes()[1], BalloonShape::Curve(p) if p.len() == 3));
}

#[test]
fn the_last_point_is_taken_back_by_undo_two_fingers_and_the_right_button() {
    let mut h = Hand::new(ToolMode::Balloon(CURVE_BALLOON), PEN);
    let steps = h.e.history_done();
    h.drag(v(200.0, 150.0), v(180.0, 330.0));
    for p in [v(400.0, 400.0), v(420.0, 200.0), v(300.0, 100.0)] {
        h.tap(p, 1.0);
    }
    assert!(h.e.can_undo() && h.e.undo());
    assert_eq!(h.line().1.len(), 4);
    // two fingers tapped
    h.now += 1.0;
    let mut finger = |id: u64, phase: Phase, x: f32, after: f64| {
        h.now += after;
        h.t.handle(&mut h.e, PointerEvent::new(id, phase, PointerKind::Touch, x, 300.0, 1.0, 0.0, h.now));
    };
    finger(11, Phase::Down, 300.0, 1.0);
    finger(12, Phase::Down, 360.0, 0.02);
    finger(11, Phase::Up, 300.0, 0.05);
    finger(12, Phase::Up, 360.0, 0.02);
    assert_eq!(h.line().1.len(), 3);
    // the mouse's right button, wherever it is
    h.kind = PointerKind::Mouse;
    h.t.buttons = crate::modkeys::RIGHT_CLICK;
    h.tap(v(600.0, 500.0), 1.0);
    assert!(at(&h.line().1, &[v(200.0, 150.0), v(180.0, 330.0)]));
    h.t.buttons = 0;
    // all of them: none is being laid, and the steps before are undone again
    assert!(h.e.take_point_back() && h.e.take_point_back());
    assert!(!h.e.comic_making() && !h.e.take_point_back());
    assert_eq!(h.e.history_done(), steps);
}

#[test]
fn a_press_lost_lays_no_point() {
    let mut h = Hand::new(ToolMode::Balloon(CURVE_BALLOON), PEN);
    h.drag(v(200.0, 150.0), v(180.0, 330.0));
    h.now += 1.0;
    h.event(Phase::Down, v(400.0, 400.0));
    h.event(Phase::Move, v(500.0, 500.0));
    h.event(Phase::Cancel, v(500.0, 500.0));
    assert!(at(&h.line().1, &[v(200.0, 150.0), v(180.0, 330.0)]));
}

#[test]
fn each_kind_of_curve_makes_its_own_balloon() {
    let corners = [v(200.0, 150.0), v(500.0, 150.0), v(500.0, 450.0), v(200.0, 450.0)];
    let laid = |curve: u8| {
        let mut h = Hand::new(ToolMode::Balloon(CURVE_BALLOON), PEN);
        h.e.comic_settings_mut().balloons[usize::from(CURVE_BALLOON)].curve = curve;
        corners.iter().for_each(|p| h.tap(*p, 1.0));
        h
    };
    let done = |mut h: Hand| {
        assert!(h.e.comic_done());
        h.shapes().remove(0)
    };
    // straight sides; a tap on the last point takes it back
    let mut h = laid(CURVE_POLYLINE);
    h.tap(corners[3], 1.0);
    assert_eq!(h.line().1.len(), 3);
    h.tap(corners[3], 1.0);
    let BalloonShape::Path(p) = done(h) else { panic!() };
    assert!(all_near(&p, &corners));
    // quadratic: from its first point round by the others, through the middles between them
    let h = laid(CURVE_QUADRATIC);
    let open = h.line().0;
    assert!(near(open[0], corners[0]) && near(open[open.len() - 1], corners[3]));
    let shape = done(h);
    let line = comic::outline(&shape);
    let nearest = |p: Vec2| line.iter().map(|q| q.distance(p)).fold(f32::INFINITY, f32::min);
    assert!(nearest(v(500.0, 300.0)) < 1.5 && nearest(v(350.0, 450.0)) < 1.5 && nearest(corners[0]) < 1.5);
    assert!(nearest(corners[1]) > 20.0, "the points between draw it near, it doesn't reach them");
    // cubic: a drag sets the handle, and its opposite
    let mut h = Hand::new(ToolMode::Balloon(CURVE_BALLOON), PEN);
    h.e.comic_settings_mut().balloons[usize::from(CURVE_BALLOON)].curve = CURVE_BEZIER;
    h.drag(v(200.0, 300.0), v(200.0, 200.0));
    h.drag(v(500.0, 300.0), v(500.0, 400.0));
    let FrameSketch::Line { path, points, handles } = h.e.comic_sketch().unwrap() else { panic!() };
    assert!(at(&points, &[v(200.0, 300.0), v(500.0, 300.0)]) && handles.len() == 4);
    assert!(path.iter().any(|p| near(*p, v(350.0, 225.0)) || p.distance(v(350.0, 225.0)) < 1.5), "over both handles");
    let BalloonShape::Curved { kind, points } = done(h) else { panic!() };
    assert!(kind == CurveKind::Cubic && points.len() == 2);
    assert!(
        near(points[0].handles[0].unwrap(), v(200.0, 200.0)) && near(points[0].handles[1].unwrap(), v(500.0, 200.0))
    );
    assert!(near(points[1].handles[1].unwrap(), v(200.0, 400.0)));
}

#[test]
fn tails_lines_figures_rulers_and_frames_are_laid_the_same_way() {
    // speed lines, dragged from their start to their end, ended by a tap on it
    let speed = stream_index(SPEED, 0).unwrap();
    let mut h = Hand::new(ToolMode::Stream(speed), PEN);
    h.drag(v(200.0, 150.0), v(220.0, 450.0));
    assert!(at(&h.line().1, &[v(200.0, 150.0), v(220.0, 450.0)]));
    h.tap(v(220.0, 450.0), 1.0);
    let l = h.e.document().layer(h.e.layer()).unwrap();
    assert!(all_near(&l.streams.as_ref().unwrap().points, &[v(200.0, 150.0), v(220.0, 450.0)]));
    // a tail bent as a spline, on a balloon
    let mut h = Hand::new(ToolMode::Balloon(0), PEN);
    h.drag(v(100.0, 100.0), v(400.0, 300.0));
    h.t.mode = ToolMode::Balloon(TAIL);
    h.e.comic_settings_mut().tails[0].bend = comic::TailBend::Spline;
    h.drag(v(250.0, 250.0), v(300.0, 400.0));
    h.drag(v(330.0, 420.0), v(420.0, 430.0));
    assert!(at(&h.line().1, &[v(250.0, 250.0), v(300.0, 400.0), v(420.0, 430.0)]));
    assert!(h.e.comic_done());
    let l = h.e.document().layer(h.e.layer()).unwrap();
    assert_eq!(l.balloons[0].tails[0].points.len(), 3);
    // the figure tool's curves
    for sub in [CONTINUOUS, BEZIER] {
        let mut h = Hand::new(ToolMode::Figure(sub), PEN);
        h.drag(v(200.0, 150.0), v(220.0, 350.0));
        h.drag(v(400.0, 300.0), v(420.0, 360.0));
        let laid = match h.e.ruler_sketch() {
            Some(RulerSketch::Curve { points, .. }) => points,
            Some(RulerSketch::Bezier { anchors, .. }) => anchors.iter().map(|a| a.0).collect(),
            other => panic!("{other:?}"),
        };
        let (curve, bezier) = ([v(200.0, 150.0), v(220.0, 350.0), v(420.0, 360.0)], [v(200.0, 150.0), v(400.0, 300.0)]);
        assert!(all_near(&laid, if sub == BEZIER { &bezier } else { &curve }), "{sub}: {laid:?}");
        assert!(h.e.undo());
        assert!(h.e.ruler_making() && h.e.history_done() == 0);
    }
    // a polyline frame's corners (on the pixels' middles)
    let mut h = Hand::new(ToolMode::Frame(POLYLINE), PEN);
    h.drag(v(200.0, 150.0), v(220.0, 350.0));
    h.drag(v(400.0, 300.0), v(420.0, 360.0));
    let points = |h: &Hand| match h.e.frame_sketch() {
        Some(FrameSketch::Line { points, .. }) => points.iter().map(|p| p.0).collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    assert_eq!(points(&h), [v(200.5, 150.5), v(220.5, 350.5), v(420.5, 360.5)]);
    assert!(h.e.undo() && points(&h).len() == 2);
}
