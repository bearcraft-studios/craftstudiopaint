//! The comic tool's balloon, flash, focus line and speed line sub tools (measured): balloons
//! dragged corner to corner, pressed out point by point (a double press closes the curve) or
//! drawn with the balloon pen, going onto the chosen balloon layer or a new "Balloon n"; tails
//! dragged from inside a balloon; focus lines and flashes from a dragged ellipse, speed lines and
//! curved focus lines from points pressed out (a double press ends them), each onto a layer of
//! their own named after the sub tool (or the editing layer, as the tool says).

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::comic::{
    self, Balloon, BalloonShape, BasePoint, StreamKind, StreamSettings, Streams, Tail, TailBend,
};
use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;

use craftstudiopaint_engine::vector::CurveKind;

use super::Editor;
use super::frames::{CLOSE_REACH, FrameSketch, Mark};
use super::laying::{Held, LaidLine, Pressed, Reach};
use super::rulers::{CURVE_BEZIER, CURVE_POLYLINE, CURVE_QUADRATIC, CURVE_SPLINE};

/// The comic tool's groups, in the measured order.
pub const COMIC_GROUPS: [&str; 5] = ["Balloon", "Frame border", "Flash", "Focus lines", "Speed lines"];
pub const BALLOON: u8 = 0;
pub const FRAME_BORDER: u8 = 1;
pub const FLASH: u8 = 2;
pub const FOCUS: u8 = 3;
pub const SPEED: u8 = 4;
/// The balloon group's sub tools (measured).
pub const BALLOON_SUBS: [&str; 8] = [
    "Rounded balloon",
    "Rough rounded balloon",
    "Ellipse balloon",
    "Curve balloon",
    "Rectangle balloon",
    "Balloon pen",
    "Balloon tail",
    "Thought balloon tail",
];
pub const CURVE_BALLOON: u8 = 3;
pub const BALLOON_PEN: u8 = 5;
pub const TAIL: u8 = 6;
pub const THOUGHT_TAIL: u8 = 7;
/// The flash, focus line and speed line sub tools, one list (measured), each with its group.
pub const STREAM_SUBS: [(u8, &str); 14] = [
    (FLASH, "Flash pattern"),
    (FLASH, "Flash"),
    (FLASH, "Dense flash"),
    (FLASH, "Sea urchin flash"),
    (FLASH, "Firework"),
    (FOCUS, "Scattered focus lines"),
    (FOCUS, "Dark focus lines (curved)"),
    (FOCUS, "Dense focus lines"),
    (FOCUS, "Brightness"),
    (FOCUS, "Burst"),
    (SPEED, "Scattered speed lines"),
    (SPEED, "Dark speed lines"),
    (SPEED, "Gloom"),
    (SPEED, "Rain"),
];

/// The sub tools of comic group `group` (the frame border group's are `frames::FRAME_SUBS`).
pub fn group_subs(group: u8) -> Vec<&'static str> {
    match group {
        BALLOON => BALLOON_SUBS.to_vec(),
        FRAME_BORDER => super::frames::FRAME_SUBS.to_vec(),
        g => STREAM_SUBS.iter().filter(|(k, _)| *k == g).map(|(_, n)| *n).collect(),
    }
}

/// The index in [`STREAM_SUBS`] of group `group`'s sub tool `sub`.
pub fn stream_index(group: u8, sub: u8) -> Option<u8> {
    STREAM_SUBS.iter().enumerate().filter(|(_, (k, _))| *k == group).nth(usize::from(sub)).map(|(i, _)| i as u8)
}

/// Where a colour comes from (measured: main, sub, or the tool's own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourFrom {
    Main,
    Sub,
    Own,
}

impl ColourFrom {
    pub fn from_index(i: usize) -> ColourFrom {
        match i {
            1 => ColourFrom::Sub,
            2 => ColourFrom::Own,
            _ => ColourFrom::Main,
        }
    }

    pub fn index(self) -> usize {
        match self {
            ColourFrom::Main => 0,
            ColourFrom::Sub => 1,
            ColourFrom::Own => 2,
        }
    }
}

/// A balloon sub tool's settings (the measured rows and stored defaults).
#[derive(Clone, Debug, PartialEq)]
pub struct BalloonTool {
    pub line_colour: ColourFrom,
    pub fill_colour: ColourFrom,
    pub own_line: Rgba,
    pub own_fill: Rgba,
    /// A balloon goes onto the chosen balloon layer (else a new layer).
    pub add_to_selected: bool,
    pub toning: bool,
    /// 0 rectangle, 1 ellipse, 2 polygon.
    pub figure: u8,
    pub corners: u32,
    /// Roundness of corner, percent (none: square corners).
    pub round: Option<f32>,
    /// The line's width, pixels (millimetres when `mm`).
    pub size: f32,
    /// The size is in millimetres, made pixels by the canvas's resolution when a balloon is drawn
    /// (the rough rounded balloon's, stored so).
    pub mm: bool,
    pub anti_aliasing: u8,
    pub rough: bool,
    /// The curve balloon's curve (see [`CURVES`]).
    pub curve: u8,
}

/// Millimetres an inch.
const MM_PER_INCH: f32 = 25.4;

impl BalloonTool {
    /// The line's width in pixels on a canvas of `dpi` dots an inch.
    pub fn line_px(&self, dpi: u32) -> f32 {
        if self.mm { self.size * dpi.max(1) as f32 / MM_PER_INCH } else { self.size }
    }
}

/// A tail sub tool's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TailTool {
    pub bend: TailBend,
    pub width: f32,
}

/// How a lines tool takes its reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamInput {
    /// An ellipse dragged out from its middle.
    FromMiddle,
    /// An ellipse in the box dragged corner to corner.
    Box,
    /// Points pressed out, a double press ending them.
    Points,
}

/// A flash, focus line or speed line sub tool's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamTool {
    pub kind: StreamKind,
    pub input: StreamInput,
    /// 0 draw on the editing layer, 1 always a new layer, 2 onto the chosen lines layer.
    pub destination: u8,
    pub make_curve: bool,
    pub toning: bool,
    pub settings: StreamSettings,
}

/// Every comic sub tool's settings (balloons, tails, flashes, focus and speed lines).
#[derive(Clone, Debug, PartialEq)]
pub struct ComicSettings {
    pub balloons: Vec<BalloonTool>,
    pub tails: [TailTool; 2],
    pub streams: Vec<StreamTool>,
    /// The lines tools' "+" rows open, a bit for each row (measured: shared between the tools).
    pub open: u32,
}

fn balloon_tool(figure: u8, round: Option<f32>, rough: bool) -> BalloonTool {
    BalloonTool {
        line_colour: ColourFrom::Main,
        fill_colour: ColourFrom::Sub,
        own_line: Rgba::BLACK,
        own_fill: Rgba::WHITE,
        add_to_selected: true,
        toning: false,
        figure,
        corners: 6,
        round,
        // the rough rounded balloon's line is stored as 0.5 mm, the others' as 5 px
        size: if rough { 0.5 } else { 5.0 },
        mm: rough,
        anti_aliasing: 2,
        rough,
        curve: CURVE_SPLINE,
    }
}

/// The settings of a lines tool from its stored numbers (as named in the comments).
#[allow(clippy::too_many_arguments)]
fn stream(
    kind: StreamKind,
    input: StreamInput,
    destination: u8,
    size: f32,
    size_disarray: Option<f32>,
    gap: (f32, bool, Option<f32>),
    group: Option<(f32, Option<f32>, f32)>,
    length: (f32, Option<f32>, bool),
    base: u8,
    start_disarray: Option<f32>,
    jag: Option<(u32, f32)>,
    taper: (Option<f32>, Option<f32>),
    fill: Option<f32>,
    angle: f32,
) -> StreamTool {
    StreamTool {
        kind,
        input,
        destination,
        make_curve: false,
        toning: false,
        settings: StreamSettings {
            size,
            size_disarray,
            gap: gap.0,
            gap_by_angle: gap.1,
            gap_disarray: gap.2,
            group,
            length: length.0,
            length_disarray: length.1,
            extend: length.2,
            base: BasePoint::from_code(base),
            start_disarray,
            jag,
            taper_in: taper.0,
            taper_out: taper.1,
            fill,
            angle,
            max_lines: if kind == StreamKind::Speed { 200 } else { 20_000 },
            anti_aliasing: false,
            taper_least: 0.0,
            dots: None,
        },
    }
}

impl Default for ComicSettings {
    /// The comic sub tools' defaults as measured: each one's sizes, gaps, groups, lengths,
    /// positions, tapers and fills.
    fn default() -> ComicSettings {
        use StreamInput::{Box as Drag, FromMiddle as Middle, Points};
        use StreamKind::{Focus, Speed};
        let mut streams = vec![
            // Flash pattern
            stream(
                Focus,
                Drag,
                1,
                10.0,
                None,
                (10.0, false, None),
                None,
                (2000.0, None, false),
                2,
                None,
                Some((32, 200.0)),
                (None, Some(0.1)),
                None,
                0.0,
            ),
            // Flash
            stream(
                Focus,
                Drag,
                1,
                10.0,
                None,
                (60.0, false, Some(0.75)),
                None,
                (300.0, Some(0.25), false),
                1,
                Some(10.0),
                None,
                (Some(0.5), Some(0.5)),
                Some(1.0),
                0.0,
            ),
            // Dense flash
            stream(
                Focus,
                Drag,
                1,
                8.0,
                None,
                (15.0, false, None),
                None,
                (400.0, Some(0.25), false),
                0,
                None,
                None,
                (None, Some(1.0)),
                Some(1.0),
                0.0,
            ),
            // Sea urchin flash
            stream(
                Focus,
                Drag,
                1,
                8.0,
                None,
                (8.0, false, None),
                None,
                (300.0, None, false),
                1,
                Some(20.0),
                Some((24, 100.0)),
                (Some(0.4), Some(0.4)),
                Some(1.0),
                0.0,
            ),
            // Firework
            stream(
                Focus,
                Drag,
                1,
                50.0,
                None,
                (30.0, true, Some(0.5)),
                None,
                (300.0, Some(0.25), false),
                0,
                Some(30.0),
                None,
                (Some(1.0), None),
                Some(1.0),
                0.0,
            ),
            // Scattered focus lines
            stream(
                Focus,
                Middle,
                1,
                8.0,
                None,
                (2.0, true, Some(0.5)),
                Some((5.0, Some(0.25), 8.0)),
                (500.0, None, true),
                0,
                Some(100.0),
                None,
                (Some(1.0), None),
                None,
                0.0,
            ),
            // Dark focus lines (curved)
            stream(
                Focus,
                Points,
                2,
                20.0,
                Some(1.0),
                (10.0, false, Some(0.75)),
                Some((10.0, Some(0.75), 4.0)),
                (500.0, None, true),
                0,
                Some(100.0),
                None,
                (Some(1.0), None),
                None,
                0.0,
            ),
            // Dense focus lines
            stream(
                Focus,
                Middle,
                1,
                8.0,
                None,
                (15.0, false, Some(0.5)),
                None,
                (500.0, None, true),
                0,
                Some(50.0),
                Some((36, 300.0)),
                (Some(1.0), None),
                None,
                0.0,
            ),
            // Brightness
            stream(
                Focus,
                Middle,
                1,
                3.0,
                Some(0.25),
                (5.0, false, Some(0.5)),
                None,
                (30.0, Some(0.5), false),
                0,
                Some(400.0),
                None,
                (Some(0.5), Some(0.3)),
                None,
                0.0,
            ),
            // Burst
            stream(
                Focus,
                Middle,
                1,
                10.0,
                Some(0.5),
                (10.0, false, Some(0.5)),
                None,
                (300.0, Some(0.5), false),
                2,
                Some(200.0),
                None,
                (Some(0.5), Some(0.5)),
                None,
                0.0,
            ),
            // Scattered speed lines
            stream(
                Speed,
                Points,
                1,
                4.0,
                Some(0.5),
                (30.0, false, Some(0.5)),
                Some((3.0, Some(0.25), 4.0)),
                (500.0, None, true),
                1,
                Some(50.0),
                None,
                (None, None),
                None,
                0.0,
            ),
            // Dark speed lines
            stream(
                Speed,
                Points,
                2,
                8.0,
                Some(0.75),
                (13.0, false, Some(0.5)),
                Some((10.0, Some(0.75), 4.0)),
                (500.0, None, true),
                1,
                Some(100.0),
                None,
                (None, None),
                None,
                0.0,
            ),
            // Gloom
            stream(
                Speed,
                Points,
                1,
                5.0,
                None,
                (12.0, false, Some(0.1)),
                None,
                (500.0, None, true),
                2,
                Some(50.0),
                None,
                (None, Some(0.3)),
                None,
                90.0,
            ),
            // Rain
            stream(
                Speed,
                Points,
                1,
                3.0,
                Some(0.5),
                (20.0, false, Some(0.5)),
                None,
                (100.0, Some(0.5), false),
                1,
                Some(1000.0),
                None,
                (Some(0.4), Some(0.4)),
                None,
                90.0,
            ),
        ];
        // the speed lines' most lines (stored: 200, the dark ones 300)
        if let Some(s) = streams.get_mut(11) {
            s.settings.max_lines = 300;
        }
        // the firework alone is toned (stored), its lines soft dots growing from 30 % of their
        // size, each the next two of its sizes on (measured)
        if let Some(s) = streams.get_mut(4) {
            s.toning = true;
            s.settings.taper_least = 0.3;
            s.settings.dots = Some((2.0, 0.3));
        }
        ComicSettings {
            balloons: vec![
                balloon_tool(0, Some(100.0), false),
                balloon_tool(0, Some(95.0), true),
                balloon_tool(1, None, false),
                balloon_tool(0, None, false),
                balloon_tool(0, None, false),
                balloon_tool(0, None, false),
            ],
            tails: [
                TailTool { bend: TailBend::Straight, width: 20.0 },
                TailTool { bend: TailBend::Straight, width: 30.0 },
            ],
            streams,
            open: 0,
        }
    }
}

/// A comic shape being made.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ComicMaking {
    /// Dragged from `from` to `to` (a balloon's box, a tail, an ellipse).
    Drag { mode: ComicTool, from: Vec2, to: Vec2 },
    /// Points pressed out (a curve balloon, a bent tail, speed lines, curved focus lines).
    Points { mode: ComicTool, line: LaidLine },
    /// The balloon pen's path so far.
    Pen(Vec<Vec2>),
}

/// Which comic sub tool is in hand: a balloon sub tool, or a lines sub tool (its place in
/// [`STREAM_SUBS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComicTool {
    Balloon(u8),
    Stream(u8),
}

impl ComicTool {
    /// Its name (the undo step's last part and a lines layer's name).
    pub fn name(self) -> &'static str {
        match self {
            ComicTool::Balloon(s) => BALLOON_SUBS.get(usize::from(s)).copied().unwrap_or("Rounded balloon"),
            ComicTool::Stream(s) => STREAM_SUBS.get(usize::from(s)).map_or("Scattered focus lines", |x| x.1),
        }
    }

    fn group_name(self) -> &'static str {
        match self {
            ComicTool::Balloon(_) => "Balloon",
            ComicTool::Stream(s) => {
                let g = STREAM_SUBS.get(usize::from(s)).map_or(FOCUS, |x| x.0);
                COMIC_GROUPS.get(usize::from(g)).copied().unwrap_or("Focus lines")
            }
        }
    }
}

impl Editor {
    pub fn comic_settings(&self) -> &ComicSettings {
        &self.comic
    }

    pub fn comic_settings_mut(&mut self) -> &mut ComicSettings {
        self.mark_changed();
        &mut self.comic
    }

    fn colour_from(&self, from: ColourFrom, own: Rgba) -> Rgba {
        match from {
            ColourFrom::Main => self.colour,
            ColourFrom::Sub => self.sub_colour,
            ColourFrom::Own => own,
        }
    }

    /// How a press with `tool` begins: dragged, or pressed out point by point.
    fn comic_points(&self, tool: ComicTool) -> bool {
        match tool {
            ComicTool::Balloon(CURVE_BALLOON) => true,
            ComicTool::Balloon(TAIL | THOUGHT_TAIL) => {
                let k = usize::from(matches!(tool, ComicTool::Balloon(THOUGHT_TAIL)));
                self.comic.tails.get(k).is_some_and(|t| t.bend != TailBend::Straight)
            }
            ComicTool::Balloon(_) => false,
            // focus lines with Make curve ticked take their reference from pressed points
            // (measured), as the curved focus lines always do
            ComicTool::Stream(s) => self
                .comic
                .streams
                .get(usize::from(s))
                .is_some_and(|t| t.input == StreamInput::Points || (t.kind == StreamKind::Focus && t.make_curve)),
        }
    }

    /// The kind of line comic sub tool `tool` lays point by point.
    fn comic_line(&self, tool: ComicTool) -> CurveKind {
        match tool {
            ComicTool::Balloon(s @ CURVE_BALLOON) => match self.comic.balloons.get(usize::from(s)).map(|b| b.curve) {
                Some(CURVE_POLYLINE) => CurveKind::Polyline,
                Some(CURVE_QUADRATIC) => CurveKind::Quadratic,
                Some(CURVE_BEZIER) => CurveKind::Cubic,
                _ => CurveKind::Spline,
            },
            _ => CurveKind::Polyline,
        }
    }

    /// A press with comic sub tool `tool` at screen point `at`; true when it took it.
    pub fn comic_begin(&mut self, at: Vec2, tool: ComicTool) -> bool {
        let Some(p) = self.screen_to_canvas(at) else { return false };
        self.end_stroke();
        let kind = self.comic_line(tool);
        match self.comic_making.take() {
            Some(ComicMaking::Points { mode, mut line }) if mode == tool && line.kind == kind => {
                let m = self.to_screen();
                let (first, last) = (self.first_reach(CLOSE_REACH), self.last_reach(CLOSE_REACH));
                let reach = Reach {
                    first,
                    // (a later tap on it turns it into a corner)
                    last: if line.closes { last.max(first) } else { last },
                    twice: self.pressed_twice() && self.prefs.double_press_shape,
                };
                match line.press(p, at, reach, |q| m.apply(q)) {
                    Pressed::Done => {
                        self.comic_finish_points(tool, line);
                    }
                    Pressed::On => self.comic_making = Some(ComicMaking::Points { mode, line }),
                }
            }
            _ if self.comic_points(tool) => {
                let closes = tool == ComicTool::Balloon(CURVE_BALLOON);
                self.comic_making = Some(ComicMaking::Points { mode: tool, line: LaidLine::new(kind, closes, p, at) })
            }
            _ if tool == ComicTool::Balloon(BALLOON_PEN) => self.comic_making = Some(ComicMaking::Pen(vec![p])),
            _ => self.comic_making = Some(ComicMaking::Drag { mode: tool, from: p, to: p }),
        }
        self.mark_changed();
        true
    }

    /// The comic shape being dragged goes on to screen point `at`.
    pub fn comic_to(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        let slack = self.slack();
        match self.comic_making.as_mut() {
            Some(ComicMaking::Points { line, .. }) if line.held != Held::Nothing => line.follow(p, at, slack),
            Some(ComicMaking::Drag { to, .. }) => *to = p,
            Some(ComicMaking::Pen(pts)) => {
                if pts.last().is_none_or(|q| q.distance(p) >= 1.0) {
                    pts.push(p);
                }
            }
            _ => return,
        }
        self.mark_changed();
    }

    /// The pointer is let go: a dragged shape is made; points wait for the next press.
    pub fn comic_release(&mut self) -> bool {
        match self.comic_making.take() {
            Some(ComicMaking::Drag { mode, from, to }) => self.comic_drag_done(mode, from, to),
            Some(ComicMaking::Pen(pts)) => {
                let pts = super::frames::thin(&pts, 1.0);
                if pts.len() < 3 || comic::bounds(&pts).is_none_or(|(x0, y0, x1, y1)| x1 - x0 < 1.0 || y1 - y0 < 1.0) {
                    self.mark_changed();
                    return false;
                }
                self.comic_balloon(ComicTool::Balloon(BALLOON_PEN), BalloonShape::Path(pts))
            }
            Some(ComicMaking::Points { mode, mut line }) => {
                line.lift();
                self.comic_making = Some(ComicMaking::Points { mode, line });
                self.mark_changed();
                false
            }
            None => false,
        }
    }

    /// The press under way is called off (its pointer was lost): the point it laid goes again; what is
    /// dragged ends where it got to.
    pub fn comic_press_off(&mut self) {
        match self.comic_making.as_mut() {
            Some(ComicMaking::Points { line, .. }) => {
                if !line.press_off() {
                    self.comic_making = None;
                }
                self.mark_changed();
            }
            _ => {
                self.comic_release();
            }
        }
    }

    pub(super) fn comic_lays_points(&self) -> bool {
        matches!(self.comic_making, Some(ComicMaking::Points { .. }))
    }

    /// The last point laid is taken back; false when none is being laid.
    pub(super) fn comic_point_back(&mut self) -> bool {
        let Some(ComicMaking::Points { line, .. }) = self.comic_making.as_mut() else { return false };
        if !line.back() {
            self.comic_making = None;
        }
        true
    }

    /// Points pressed out are done (Enter).
    pub fn comic_done(&mut self) -> bool {
        match self.comic_making.take() {
            Some(ComicMaking::Points { mode, line }) => self.comic_finish_points(mode, line),
            other => {
                self.comic_making = other;
                false
            }
        }
    }

    /// The comic shape being made is called off (Esc).
    pub fn comic_cancel(&mut self) -> bool {
        let had = self.comic_making.take().is_some();
        if had {
            self.mark_changed();
        }
        had
    }

    /// Whether a comic shape is being made.
    pub fn comic_making(&self) -> bool {
        self.comic_making.is_some()
    }

    /// What shows of a comic shape being made (canvas): its outline thin and dark, as a frame's.
    pub fn comic_sketch(&self) -> Option<FrameSketch> {
        match self.comic_making.as_ref()? {
            ComicMaking::Drag { mode: ComicTool::Balloon(s), from, to } if *s < TAIL => {
                let tool = self.comic.balloons.get(usize::from(*s))?;
                let shape = self.balloon_shape(tool, *from, *to);
                Some(FrameSketch::Outline { points: comic::outline(&shape), closed: true, centre: None })
            }
            ComicMaking::Drag { mode: ComicTool::Balloon(_), from, to } => {
                Some(FrameSketch::Outline { points: vec![*from, *to], closed: false, centre: None })
            }
            ComicMaking::Drag { mode: ComicTool::Stream(s), from, to } => {
                let (c, r) = self.stream_ellipse(*s, *from, *to);
                Some(FrameSketch::Outline { points: comic::ellipse_points(c, r.x, r.y), closed: true, centre: Some(c) })
            }
            ComicMaking::Points { mode, line } => {
                let path = line.path(self.hover);
                let path = if self.comic_bends(*mode) { comic::open_spline(&path) } else { path };
                let mark = |corner: bool| match (*mode == ComicTool::Balloon(CURVE_BALLOON), corner) {
                    (false, _) => Mark::Square,
                    (true, true) => Mark::Corner,
                    (true, false) => Mark::Circle,
                };
                let points = line.points.iter().map(|p| (p.at, mark(p.corner))).collect();
                Some(FrameSketch::Line { path, points, handles: line.handles() })
            }
            ComicMaking::Pen(pts) => Some(FrameSketch::Pen { points: pts.clone(), width: 1.0 }),
        }
    }

    /// Whether what `tool` makes of its points is a smooth curve through them (a tail bent so, speed lines
    /// with Make curve).
    fn comic_bends(&self, tool: ComicTool) -> bool {
        match tool {
            ComicTool::Balloon(s @ (TAIL | THOUGHT_TAIL)) => {
                self.comic.tails.get(usize::from(s == THOUGHT_TAIL)).is_some_and(|t| t.bend == TailBend::Spline)
            }
            ComicTool::Balloon(_) => false,
            ComicTool::Stream(s) => self.comic.streams.get(usize::from(s)).is_some_and(|t| t.make_curve),
        }
    }

    /// The box balloon a drag from `from` to `to` makes with `tool`.
    fn balloon_shape(&self, tool: &BalloonTool, from: Vec2, to: Vec2) -> BalloonShape {
        match tool.figure {
            1 => BalloonShape::Box { from, to, round: 0.0, ellipse: true },
            2 => {
                let c = (from + to) * 0.5;
                let (rx, ry) = ((to.x - from.x).abs() / 2.0, (to.y - from.y).abs() / 2.0);
                let n = tool.corners.clamp(3, 64);
                BalloonShape::Path(
                    (0..n)
                        .map(|i| {
                            let a = std::f32::consts::TAU * i as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
                            Vec2::new(c.x + rx * a.cos(), c.y + ry * a.sin())
                        })
                        .collect(),
                )
            }
            _ => BalloonShape::Box { from, to, round: tool.round.map_or(0.0, |r| r / 100.0), ellipse: false },
        }
    }

    /// The ellipse (middle and half axes) a drag from `from` to `to` lays for lines tool `s`.
    fn stream_ellipse(&self, s: u8, from: Vec2, to: Vec2) -> (Vec2, Vec2) {
        let input = self.comic.streams.get(usize::from(s)).map_or(StreamInput::Box, |t| t.input);
        match input {
            StreamInput::FromMiddle => (from, Vec2::new((to.x - from.x).abs(), (to.y - from.y).abs())),
            _ => ((from + to) * 0.5, Vec2::new((to.x - from.x).abs() / 2.0, (to.y - from.y).abs() / 2.0)),
        }
    }

    fn comic_drag_done(&mut self, mode: ComicTool, from: Vec2, to: Vec2) -> bool {
        match mode {
            ComicTool::Balloon(s @ (TAIL | THOUGHT_TAIL)) => {
                if from.distance(to) < 2.0 {
                    self.mark_changed();
                    return false;
                }
                self.comic_tail(s == THOUGHT_TAIL, vec![from, to])
            }
            ComicTool::Balloon(s) => {
                if (to.x - from.x).abs() < 1.0 || (to.y - from.y).abs() < 1.0 {
                    self.mark_changed();
                    return false;
                }
                let Some(tool) = self.comic.balloons.get(usize::from(s)).cloned() else { return false };
                let shape = self.balloon_shape(&tool, from, to);
                self.comic_balloon(mode, shape)
            }
            ComicTool::Stream(s) => {
                let (c, r) = self.stream_ellipse(s, from, to);
                if r.x < 1.0 || r.y < 1.0 {
                    self.mark_changed();
                    return false;
                }
                self.comic_streams(s, c, r, Vec::new())
            }
        }
    }

    fn comic_finish_points(&mut self, mode: ComicTool, line: LaidLine) -> bool {
        let points = line.places();
        match mode {
            ComicTool::Balloon(CURVE_BALLOON) if line.enough() => self.comic_balloon(mode, line.balloon()),
            ComicTool::Balloon(s @ (TAIL | THOUGHT_TAIL)) if points.len() >= 2 => {
                self.comic_tail(s == THOUGHT_TAIL, points)
            }
            ComicTool::Stream(s) if points.len() >= 2 => {
                let (x0, y0, x1, y1) = comic::bounds(&points).unwrap_or((0.0, 0.0, 1.0, 1.0));
                let centre = Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                let radii = Vec2::new(((x1 - x0) / 2.0).max(1.0), ((y1 - y0) / 2.0).max(1.0));
                self.comic_streams(s, centre, radii, points)
            }
            _ => {
                self.mark_changed();
                false
            }
        }
    }

    /// The balloon layer a new balloon goes onto: the chosen balloon (or text) layer when the
    /// tool adds to it (measured), else none (a new one).
    fn balloon_target(&self, tool: &BalloonTool) -> Option<LayerId> {
        let l = self.document.layer(self.layer)?;
        (tool.add_to_selected && !l.fixed() && matches!(l.kind, LayerKind::Balloon | LayerKind::Text)).then_some(l.id)
    }

    /// A balloon of `shape` made with `tool`: onto the chosen balloon layer (a text layer
    /// becomes one), or a new "Balloon n" above the chosen layer, chosen. One step.
    fn comic_balloon(&mut self, tool: ComicTool, shape: BalloonShape) -> bool {
        let ComicTool::Balloon(s) = tool else { return false };
        let Some(t) = self.comic.balloons.get(usize::from(s)).cloned() else { return false };
        let mut b = Balloon::new(
            shape,
            t.line_px(self.document.dpi),
            self.colour_from(t.line_colour, t.own_line),
            self.colour_from(t.fill_colour, t.own_fill),
        );
        b.rough = t.rough;
        b.edge = comic::balloon_edge(t.anti_aliasing);
        if t.toning {
            b.line_colour = grey(b.line_colour);
            b.fill_colour = grey(b.fill_colour);
        }
        let before = self.snapshot();
        match self.balloon_target(&t) {
            Some(id) => {
                if let Some(l) = self.document.layer_mut(id) {
                    l.kind = LayerKind::Balloon;
                    l.balloons.push(b);
                }
                self.document.redraw(id);
            }
            None => {
                self.layer = self.document.add_balloon(Some(self.layer), b);
                self.on_mask = false;
            }
        }
        self.history.record(before, format!("Comic/{}/{}", tool.group_name(), tool.name()));
        self.edits += 1;
        self.changed();
        true
    }

    /// The balloon layer and balloon under canvas point `p`: the chosen layer's first, else the
    /// topmost shown, unlocked balloon layer's.
    pub fn balloon_under(&self, p: Vec2) -> Option<(LayerId, usize)> {
        let chosen = self.document.layer(self.layer).filter(|l| l.kind == LayerKind::Balloon && l.visible);
        chosen
            .into_iter()
            .chain(
                self.document
                    .all()
                    .into_iter()
                    .rev()
                    .filter(|l| l.kind == LayerKind::Balloon && l.visible && !l.fixed()),
            )
            .find_map(|l| comic::balloon_at(&l.balloons, p).map(|i| (l.id, i)))
    }

    /// A tail along `points` from a press inside a balloon (a thought tail's bubbles when
    /// `thought`): joined to that balloon, its layer chosen. Nothing when the press isn't in a
    /// balloon. One step.
    fn comic_tail(&mut self, thought: bool, points: Vec<Vec2>) -> bool {
        let Some(first) = points.first().copied() else { return false };
        let Some((id, i)) = self.balloon_under(first) else {
            self.mark_changed();
            return false;
        };
        let t = self
            .comic
            .tails
            .get(usize::from(thought))
            .copied()
            .unwrap_or(TailTool { bend: TailBend::Straight, width: 20.0 });
        let before = self.snapshot();
        if let Some(b) = self.document.layer_mut(id).and_then(|l| l.balloons.get_mut(i)) {
            b.tails.push(Tail { points, bend: t.bend, width: t.width, thought });
        }
        self.document.redraw(id);
        self.layer = id;
        self.on_mask = false;
        let tool = ComicTool::Balloon(if thought { THOUGHT_TAIL } else { TAIL });
        self.history.record(before, format!("Comic/Balloon/{}", tool.name()));
        self.edits += 1;
        self.changed();
        true
    }

    /// Lines of tool `s` about the ellipse at `centre` with half axes `radii` (or along
    /// `points`): onto the editing layer, a new lines layer named after the tool, or the chosen
    /// lines layer's reference replaced, as the tool says (measured). One step.
    fn comic_streams(&mut self, s: u8, centre: Vec2, radii: Vec2, points: Vec<Vec2>) -> bool {
        let Some(t) = self.comic.streams.get(usize::from(s)).cloned() else { return false };
        let tool = ComicTool::Stream(s);
        // a seed from the place and the edits so far: each drag its own lines
        let seed =
            (centre.x.to_bits() as u64) << 32 ^ (centre.y.to_bits() as u64) ^ self.edits.wrapping_mul(0x9E37_79B9);
        let (colour, fill) =
            if t.toning { (grey(self.colour), grey(self.sub_colour)) } else { (self.colour, self.sub_colour) };
        let mut settings = t.settings.clone();
        if t.kind == StreamKind::Focus && points.len() >= 2 {
            // a curve's lines start from its outline round its middle
            settings.base = BasePoint::Start;
        }
        let streams = Streams {
            kind: t.kind,
            settings,
            centre,
            radii,
            points: if t.kind == StreamKind::Speed || points.len() >= 3 { points } else { Vec::new() },
            seed,
            colour,
            fill_colour: fill,
            focus: None,
            turn: None,
            curve: t.make_curve,
        };
        let before = self.snapshot();
        let chosen = self.document.layer(self.layer);
        match t.destination {
            0 => {
                let Some(id) = self.paintable_raster() else {
                    self.mark_changed();
                    return false;
                };
                let (w, h) = self.canvas_size();
                let lines = streams.render(w, h);
                if let Some(l) = self.document.layer_mut(id) {
                    comic::lay_over(&mut l.pixels, &lines);
                }
            }
            2 if chosen.is_some_and(|l| {
                l.kind == LayerKind::Streams && l.streams.as_ref().is_some_and(|x| x.kind == t.kind)
            }) =>
            {
                let id = self.layer;
                if let Some(old) = self.document.layer_mut(id).and_then(|l| l.streams.as_mut()) {
                    // the reference redrawn, the layer's own settings kept (measured)
                    old.centre = streams.centre;
                    old.radii = streams.radii;
                    old.points = streams.points;
                    old.seed = streams.seed;
                }
                self.document.redraw(id);
            }
            _ => {
                // a toned tool's layer carries the tone (measured: the firework's "60.0 LPI
                // Firework", 60 lines per inch, circles at 45°, shown grey)
                let name = if t.toning {
                    format!("{:.1} LPI {}", craftstudiopaint_engine::fills::TONE_FREQUENCY, tool.name())
                } else {
                    tool.name().to_owned()
                };
                self.layer = self.document.add_streams(Some(self.layer), streams, &name);
                if t.toning
                    && let Some(l) = self.document.layer_mut(self.layer)
                {
                    l.tone = Some(craftstudiopaint_engine::fills::Tone::default());
                    l.expression = craftstudiopaint_engine::fills::Expression::Grey;
                }
                self.document.redraw(self.layer);
                self.on_mask = false;
            }
        }
        self.history.record(before, format!("Comic/{}/{}", tool.group_name(), tool.name()));
        self.edits += 1;
        self.changed();
        true
    }
}

/// A colour as the grey of its brightness (a toned layer's lines and fills show grey), the same
/// brightness the grey expression shows.
fn grey(c: Rgba) -> Rgba {
    let v = craftstudiopaint_engine::fills::luma(c.r, c.g, c.b);
    Rgba::new(v, v, v, c.a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{Editor, Viewport};
    use craftstudiopaint_engine::document::Document;

    #[test]
    fn toned_lines_turn_grey_by_the_stored_luma_weights() {
        // blue's share of the brightness is 0.114478 (not 0.114), and the opacity stays
        let g = grey(Rgba::new(0.0, 0.0, 1.0, 0.5));
        assert!((g.r - 0.114478).abs() < 1e-6 && g.r == g.g && g.g == g.b && g.a == 0.5, "{g:?}");
        let g = grey(Rgba::new(1.0, 0.0, 0.0, 1.0));
        assert!((g.r - 0.298912).abs() < 1e-6, "{g:?}");
    }

    #[test]
    fn flash_defaults_have_the_stored_gap_and_jag_switches() {
        let s = ComicSettings::default();
        // Dense flash: the gap's disarray is stored off; Sea urchin flash: jag on, 24 at 100
        let (dense, urchin) = (&s.streams[2].settings, &s.streams[3].settings);
        assert_eq!((dense.gap, dense.gap_disarray), (15.0, None));
        assert_eq!(urchin.jag, Some((24, 100.0)));
        // the others stay as stored: Flash pattern's jag on, Flash's and Firework's off
        assert_eq!(s.streams[0].settings.jag, Some((32, 200.0)));
        assert_eq!((s.streams[1].settings.jag, s.streams[4].settings.jag), (None, None));
    }

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(400, 300, 72));
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        e
    }

    fn drag(e: &mut Editor, tool: ComicTool, a: Vec2, b: Vec2) {
        let m = e.to_screen();
        assert!(e.comic_begin(m.apply(a), tool));
        e.comic_to(m.apply(b));
        e.comic_release();
    }

    #[test]
    fn a_rounded_balloon_makes_balloon_1_and_the_next_joins_it() {
        let mut e = editor();
        drag(&mut e, ComicTool::Balloon(0), Vec2::new(40.0, 40.0), Vec2::new(200.0, 120.0));
        let id = e.layer();
        let l = e.document().layer(id).unwrap();
        assert_eq!((l.kind, l.name.as_str(), l.balloons.len()), (LayerKind::Balloon, "Balloon 1", 1));
        // the measured look: a 5 px black line, a white fill
        assert_eq!(l.pixels.pixel(120, 80), [255, 255, 255, 255]);
        assert!(l.pixels.pixel(120, 40)[3] > 200 && l.pixels.pixel(120, 40)[0] < 40);
        // with the balloon layer chosen the next balloon goes onto it
        drag(&mut e, ComicTool::Balloon(2), Vec2::new(220.0, 150.0), Vec2::new(360.0, 260.0));
        assert_eq!(e.layer(), id);
        assert_eq!(e.document().layer(id).unwrap().balloons.len(), 2);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Comic/Balloon/Ellipse balloon"));
    }

    #[test]
    fn the_rough_rounded_balloons_line_is_half_a_millimetre_at_the_canvass_resolution() {
        let s = ComicSettings::default();
        let rough = &s.balloons[1];
        assert!(rough.rough && rough.mm && rough.size == 0.5);
        assert!((rough.line_px(350) - 6.8898).abs() < 1e-3, "{}", rough.line_px(350));
        assert!((rough.line_px(72) - 1.4173).abs() < 1e-3 && s.balloons[0].line_px(350) == 5.0);
        // its size row in millimetres, the others' as they were
        let mut e = Editor::new(Document::new(400, 300, 350));
        e.set_viewport(Viewport { width: 400.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        let unit = |e: &Editor, sub: u8| {
            crate::panels::balloon_rows(e, sub).into_iter().find(|r| r.label == "Brush Size").map(|r| r.control)
        };
        assert!(
            matches!(unit(&e, 1), Some(crate::panels::Control::Slider { unit, value, .. }) if unit == "mm" && value == 0.5)
        );
        assert!(matches!(unit(&e, 0), Some(crate::panels::Control::Slider { unit, .. }) if unit.is_empty()));
        // drawn on a 350 dpi canvas: a 6.89 px line
        drag(&mut e, ComicTool::Balloon(1), Vec2::new(40.0, 40.0), Vec2::new(200.0, 120.0));
        let l = e.document().layer(e.layer()).unwrap();
        assert!((l.balloons[0].line - 6.8898).abs() < 1e-3, "{}", l.balloons[0].line);
    }

    #[test]
    fn a_tail_needs_a_press_inside_a_balloon() {
        let mut e = editor();
        drag(&mut e, ComicTool::Balloon(0), Vec2::new(40.0, 40.0), Vec2::new(200.0, 120.0));
        // outside every balloon: nothing
        drag(&mut e, ComicTool::Balloon(TAIL), Vec2::new(300.0, 250.0), Vec2::new(350.0, 280.0));
        assert!(e.document().layer(e.layer()).unwrap().balloons[0].tails.is_empty());
        drag(&mut e, ComicTool::Balloon(TAIL), Vec2::new(120.0, 100.0), Vec2::new(180.0, 220.0));
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!(l.balloons[0].tails.len(), 1);
        // the tail's line shows below the balloon
        assert!((140..180).any(|x| l.pixels.pixel(x, 170)[3] > 200));
    }

    #[test]
    fn a_curve_balloon_closes_on_a_double_press() {
        let mut e = editor();
        let m = e.to_screen();
        for p in [Vec2::new(50.0, 50.0), Vec2::new(150.0, 40.0), Vec2::new(170.0, 140.0), Vec2::new(60.0, 150.0)] {
            e.comic_begin(m.apply(p), ComicTool::Balloon(CURVE_BALLOON));
            e.comic_release();
        }
        assert!(e.comic_making());
        e.comic_begin(m.apply(Vec2::new(60.0, 150.0)), ComicTool::Balloon(CURVE_BALLOON));
        assert!(!e.comic_making());
        assert!(
            matches!(e.document().layer(e.layer()).unwrap().balloons[0].shape, BalloonShape::Curve(ref p) if p.len() == 4)
        );
    }

    #[test]
    fn focus_lines_go_on_a_layer_named_after_the_tool() {
        let mut e = editor();
        let s = stream_index(FOCUS, 0).unwrap();
        drag(&mut e, ComicTool::Stream(s), Vec2::new(200.0, 150.0), Vec2::new(260.0, 190.0));
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!((l.kind, l.name.as_str()), (LayerKind::Streams, "Scattered focus lines"));
        let st = l.streams.as_ref().unwrap();
        assert_eq!((st.centre, st.radii), (Vec2::new(200.0, 150.0), Vec2::new(60.0, 40.0)));
        // lines reach the canvas's corners; its middle stays clear
        assert!(!l.pixels.is_clear());
        assert_eq!(l.pixels.pixel(200, 150)[3], 0);
    }

    #[test]
    fn focus_lines_with_make_curve_take_pressed_points() {
        // measured: for focus lines Make curve is the points-pressed input, a double press ending it
        let mut e = editor();
        let s = stream_index(FOCUS, 0).unwrap();
        e.comic_settings_mut().streams[usize::from(s)].make_curve = true;
        let m = e.to_screen();
        let pts = [Vec2::new(150.0, 100.0), Vec2::new(260.0, 120.0), Vec2::new(250.0, 210.0), Vec2::new(140.0, 190.0)];
        for p in pts {
            e.comic_begin(m.apply(p), ComicTool::Stream(s));
            e.comic_release();
            assert!(e.comic_making());
        }
        e.comic_begin(m.apply(pts[3]), ComicTool::Stream(s));
        assert!(!e.comic_making());
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!((l.kind, l.name.as_str()), (LayerKind::Streams, "Scattered focus lines"));
        let got = &l.streams.as_ref().unwrap().points;
        assert_eq!(got.len(), 4);
        assert!(got.iter().zip(pts).all(|(a, b)| a.distance(b) < 0.01), "{got:?}");
        assert!(!l.pixels.is_clear());
        // unticked: the drag's ellipse again, a press alone making nothing
        let mut e = editor();
        e.comic_begin(m.apply(pts[0]), ComicTool::Stream(s));
        e.comic_release();
        assert!(!e.comic_making());
    }

    #[test]
    fn the_firework_goes_on_a_toned_layer_as_measured() {
        let mut e = editor();
        let s = stream_index(FLASH, 4).unwrap();
        drag(&mut e, ComicTool::Stream(s), Vec2::new(50.0, 40.0), Vec2::new(350.0, 260.0));
        let l = e.document().layer(e.layer()).unwrap();
        // measured: "60.0 LPI Firework", 60 lines per inch at 45° in circles, shown grey
        assert_eq!(l.name, "60.0 LPI Firework");
        assert_eq!(l.tone, Some(craftstudiopaint_engine::fills::Tone::default()));
        assert_eq!(l.expression, craftstudiopaint_engine::fills::Expression::Grey);
    }

    #[test]
    fn speed_lines_end_on_a_double_press() {
        let mut e = editor();
        let s = stream_index(SPEED, 0).unwrap();
        let m = e.to_screen();
        e.comic_begin(m.apply(Vec2::new(200.0, 60.0)), ComicTool::Stream(s));
        e.comic_release();
        e.comic_begin(m.apply(Vec2::new(200.0, 240.0)), ComicTool::Stream(s));
        e.comic_release();
        e.comic_begin(m.apply(Vec2::new(200.0, 240.0)), ComicTool::Stream(s));
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!((l.kind, l.name.as_str()), (LayerKind::Streams, "Scattered speed lines"));
        assert!(!l.pixels.is_clear());
    }

    #[test]
    fn text_typed_in_a_balloon_stays_centred_and_names_the_layer() {
        let mut e = editor();
        drag(&mut e, ComicTool::Balloon(2), Vec2::new(40.0, 40.0), Vec2::new(240.0, 160.0));
        let id = e.layer();
        e.select_tool_named("Text");
        let at = e.to_screen().apply(Vec2::new(80.0, 90.0));
        assert!(e.stroke_begin(at, crate::editor::PenState::new(1.0, 0.0)));
        e.stroke_end();
        // the balloon's own layer takes the text (measured), its name kept while typing
        assert_eq!(e.editing_text().map(|t| t.0), Some(id));
        assert!(e.set_editing_text("Hello there"));
        assert_eq!(e.document().layer(id).unwrap().name, "Balloon 1");
        let centre = |e: &Editor| {
            let b = e.editing_text_bounds().unwrap();
            Vec2::new((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0)
        };
        assert!(centre(&e).distance(Vec2::new(140.0, 100.0)) < 0.5, "{:?}", centre(&e));
        // a second line: the block grows both ways about the middle
        assert!(e.set_editing_text(
            "Hello there
a longer line"
        ));
        assert!(centre(&e).distance(Vec2::new(140.0, 100.0)) < 0.5);
        assert!(e.text_commit());
        let l = e.document().layer(id).unwrap();
        assert_eq!((l.kind, l.name.as_str()), (LayerKind::Balloon, "Hello there a longer line"));
        assert_eq!(l.balloons.len(), 1);
    }

    /// Our drawings of the measured scenes, for the comparison sheets (run by hand:
    /// `COMIC_OUT=<folder> cargo test -p craftstudiopaint-core --lib comic_scenes -- --ignored`).
    #[test]
    #[ignore]
    fn comic_scenes() {
        let Ok(dir) = std::env::var("COMIC_OUT") else { return };
        let save = |e: &Editor, name: &str| {
            let bytes = crate::files::png_bytes(e.document()).unwrap();
            std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
        };
        let mut e = Editor::new(Document::new(1600, 1200, 72));
        e.set_viewport(Viewport { width: 1600.0, height: 1200.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        // the balloons as dragged in the reference (canvas pixels)
        let v = Vec2::new;
        drag(&mut e, ComicTool::Balloon(0), v(200.0, 150.0), v(600.0, 400.0));
        drag(&mut e, ComicTool::Balloon(0), v(800.0, 150.0), v(1000.0, 230.0));
        drag(&mut e, ComicTool::Balloon(2), v(200.0, 500.0), v(600.0, 700.0));
        drag(&mut e, ComicTool::Balloon(4), v(800.0, 500.0), v(1100.0, 700.0));
        drag(&mut e, ComicTool::Balloon(1), v(1200.0, 150.0), v(1500.0, 400.0));
        drag(&mut e, ComicTool::Balloon(0), v(500.0, 330.0), v(750.0, 450.0));
        let m = e.to_screen();
        for p in [v(250.0, 850.0), v(450.0, 800.0), v(600.0, 900.0), v(500.0, 1050.0), v(300.0, 1000.0)] {
            e.comic_begin(m.apply(p), ComicTool::Balloon(CURVE_BALLOON));
            e.comic_release();
        }
        e.comic_done();
        let pen = [
            v(800.0, 850.0),
            v(950.0, 800.0),
            v(1100.0, 850.0),
            v(1120.0, 950.0),
            v(1000.0, 1050.0),
            v(850.0, 1020.0),
            v(790.0, 930.0),
            v(805.0, 860.0),
        ];
        e.comic_begin(m.apply(pen[0]), ComicTool::Balloon(BALLOON_PEN));
        for w in pen.windows(2) {
            for k in 1..=20 {
                e.comic_to(m.apply(w[0].lerp(w[1], k as f32 / 20.0)));
            }
        }
        e.comic_release();
        drag(&mut e, ComicTool::Balloon(TAIL), v(500.0, 620.0), v(720.0, 760.0));
        drag(&mut e, ComicTool::Balloon(THOUGHT_TAIL), v(1000.0, 620.0), v(1350.0, 760.0));
        save(&e, "ours_balloons.png");
        // the same as the measured exports: a PNG with its profile and a PDF
        let o = crate::files::ExportOptions::default();
        for (kind, name) in
            [(crate::ui::FileKind::Png, "ours_export.png"), (crate::ui::FileKind::Pdf, "ours_export.pdf")]
        {
            let bytes = crate::files::export_bytes(e.document(), kind, &o).unwrap();
            std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
        }
        // focus lines, speed lines and flashes on clear canvases, as drawn there
        for (name, group, sub, a, b) in [
            ("ours_focus_scatter.png", FOCUS, 0, v(800.0, 600.0), v(1000.0, 750.0)),
            ("ours_focus_dense.png", FOCUS, 2, v(800.0, 600.0), v(1000.0, 750.0)),
            ("ours_focus_bright.png", FOCUS, 3, v(800.0, 600.0), v(1000.0, 750.0)),
            ("ours_focus_burst.png", FOCUS, 4, v(800.0, 600.0), v(1000.0, 750.0)),
            ("ours_flash.png", FLASH, 1, v(600.0, 450.0), v(1000.0, 750.0)),
            ("ours_flash_pattern.png", FLASH, 0, v(600.0, 450.0), v(1000.0, 750.0)),
            ("ours_flash_urchin.png", FLASH, 3, v(600.0, 450.0), v(1000.0, 750.0)),
            ("ours_firework.png", FLASH, 4, v(500.0, 300.0), v(1100.0, 900.0)),
        ] {
            let mut f = Editor::new(Document::new(1600, 1200, 72));
            f.set_viewport(Viewport { width: 1600.0, height: 1200.0, density: 1.0, insets: [0.0; 4] });
            f.actual_size();
            drag(&mut f, ComicTool::Stream(stream_index(group, sub).unwrap()), a, b);
            save(&f, name);
        }
        let mut f = Editor::new(Document::new(1600, 1200, 72));
        f.set_viewport(Viewport { width: 1600.0, height: 1200.0, density: 1.0, insets: [0.0; 4] });
        f.actual_size();
        // the reference's raster stroke traced as Convert Layer to vector does
        if let Ok(bytes) = std::fs::read(std::path::Path::new(&dir).join("trace_in.png")) {
            let (doc, id) = crate::imports::read_png("trace_in.png", &bytes).unwrap();
            let mut t = Editor::new(doc);
            t.set_viewport(Viewport { width: 1600.0, height: 1200.0, density: 1.0, insets: [0.0; 4] });
            t.select_layer(id);
            t.convert_layer_to_vector(
                "traced",
                craftstudiopaint_engine::document::LayerBlend::Mode(
                    craftstudiopaint_engine::subtool::BlendMode::Normal,
                ),
                false,
                &craftstudiopaint_engine::trace::TraceSettings::default(),
                craftstudiopaint_engine::subtool::AntiAliasing::None,
                true,
            );
            let l = t.document().layer(t.layer()).unwrap();
            let report: Vec<String> = l
                .strokes
                .iter()
                .map(|s| {
                    let pts: Vec<String> = s
                        .path
                        .iter()
                        .map(|p| format!("({:.0},{:.0} w{:.1})", p.x, p.y, p.scale * s.settings.size_px()))
                        .collect();
                    format!("{} points: {}", s.path.len(), pts.join(" "))
                })
                .collect();
            std::fs::write(
                std::path::Path::new(&dir).join("trace_out.txt"),
                report.join(
                    "
",
                ),
            )
            .unwrap();
            save(&t, "ours_traced.png");
        }
        let s = ComicTool::Stream(stream_index(SPEED, 0).unwrap());
        let m = f.to_screen();
        f.comic_begin(m.apply(v(800.0, 300.0)), s);
        f.comic_release();
        f.comic_begin(m.apply(v(800.0, 900.0)), s);
        f.comic_release();
        f.comic_done();
        save(&f, "ours_speed_scatter.png");
    }
}
