//! The correct line tool's control point sub tool (measured): with the pointer near a line of the
//! chosen vector layer, the line's path and control points show (its ends as squares); a press
//! works on the line by the process chosen: moves a point, adds one, takes one away, widens or
//! fades the line at one, or cuts the line there. Each is one step named after the tool. The
//! Pinch, Simplify and Connect vector line sub tools work by dragging.

use std::sync::Arc;

use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::geom::{IRect, Vec2};
use craftstudiopaint_engine::pixel_width::{PixelWidth, edge_steps, edges_moved};
use craftstudiopaint_engine::rulers::{self, Ruler};
use craftstudiopaint_engine::selection::Selection;
use craftstudiopaint_engine::vector::{self, VectorStroke};

use super::{Editor, Snapshot};

/// The control point sub tool's processes, in the measured order.
pub const POINT_PROCESSES: [&str; 7] = [
    "Move control points",
    "Add control point",
    "Delete control point",
    "Switch corner",
    "Adjust line width",
    "Adjust opacity",
    "Split line",
];
/// The process a new control point tool starts with (the stored default: Add control point).
pub const POINT_PROCESS_DEFAULT: u8 = 1;
/// The step every process makes (measured: the tool, its group and the sub tool).
pub const POINT_STEP: &str = "Correct line/Correct line/Control point";
/// How far (interface units) a drag across moves a line's width or opacity by a whole share
/// (measured: 0.011 a screen pixel at 150 %, the drags adding up).
pub const POINT_DRAG_SCALE: f32 = 60.0;

/// What a drag with the control point tool is doing.
pub(super) struct PointDrag {
    layer: LayerId,
    line: usize,
    k: usize,
    process: u8,
    /// Where it was pressed (screen pixels) and the line as it was.
    from: Vec2,
    original: Arc<VectorStroke>,
    before: Snapshot,
}

/// What the control point tool shows on the canvas (screen pixels): the line's path, its control
/// points and which of them are its ends.
#[derive(Clone, Debug, PartialEq)]
pub struct PointFrame {
    pub path: Vec<Vec2>,
    pub points: Vec<Vec2>,
    /// Which points are corners (drawn as squares: the ends and corners).
    pub corners: Vec<bool>,
}

/// The Simplify vector line and Connect vector lines sub tools' settings (the official manual's
/// Edit line rows; the stored defaults): what a drag over the lines of the chosen vector layer
/// does to the lines it touches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineFix {
    /// Simplify, and its level (1..100).
    pub simplify: bool,
    pub level: u8,
    /// Corners turned smooth too (off: sharp turns stay corners).
    pub smooth_corner: bool,
    /// Process whole line: a touched line is worked on whole, not only where it was touched.
    pub whole_line: bool,
    /// Connect lines, and how near their ends must be (canvas pixels).
    pub connect: bool,
    pub connect_level: u8,
    /// Connect lines with different properties.
    pub different: bool,
    /// Delete short lines, and up to what length (pixels).
    pub dust: bool,
    pub dust_size: f32,
    /// The tool's size, screen pixels (synced to the view).
    pub size: f32,
    /// Simplify's change of kind (`VectorChangeCurveKind` with `VectorCurveKindToChange`): the
    /// touched lines become this kind. Off in the stock tool, so no row shows it; a line keeps its
    /// kind then.
    pub change_kind: Option<vector::CurveKind>,
}

impl LineFix {
    /// Simplify vector line as stored: simplify at level 10, corners kept, 50 px.
    pub const SIMPLIFY: LineFix = LineFix {
        simplify: true,
        level: 10,
        smooth_corner: false,
        whole_line: false,
        connect: false,
        connect_level: 10,
        different: false,
        dust: false,
        dust_size: 5.0,
        size: 50.0,
        change_kind: None,
    };
    /// Connect vector lines as stored: connect at level 10, no simplifying, smooth corners.
    pub const CONNECT: LineFix = LineFix { simplify: false, smooth_corner: true, connect: true, ..LineFix::SIMPLIFY };
}

/// The levels' range (ours: the stored defaults sit at 10).
pub const LINE_FIX_LEVELS: (u8, u8) = (1, 100);

/// The correct line sub tools built, by their number in the measured order (0 is the control
/// point tool).
pub const PINCH_SUB: u8 = 1;
pub const SIMPLIFY_SUB: u8 = 2;
pub const CONNECT_SUB: u8 = 3;

/// The Pinch vector line sub tool's settings (the stored defaults): a press near a line grabs it
/// and a drag pulls that place of the line, the line about it following over a stretch set by
/// the level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pinch {
    /// Which ends are held (`vector::FIX_BOTH_ENDS`, `FIX_EITHER_END`: the end farther from the
    /// grabbed place, or `FREE_BOTH_ENDS`).
    pub fix_end: u8,
    /// The pinch level (1..100): the pull reaches max(0.4 L², 1) canvas pixels along the line
    /// either way (the strength), at any zoom.
    pub level: u8,
    /// The reach times the pen's pressure, as the pen goes.
    pub pressure: bool,
    /// How near the press must be to a line to grab it: a diameter, screen pixels.
    pub area: f32,
    /// Before the pull, the pieces of the line within the strength of the grabbed place longer
    /// than `vector::pinch_point_spacing` halved until none is.
    pub add_points: bool,
    /// Lines of every vector layer can be grabbed, not only the chosen layer's.
    pub all_layers: bool,
    /// With an end free to move, at the release each pulled line's ends joined to the ends of its
    /// layer's other lines drawn alike within [`REDRAW_JOIN`] screen pixels.
    pub connect: bool,
    /// The pull copied by the chosen layer's symmetry ruler: a line near a copy of the press is
    /// pulled the mirrored or turned way.
    pub symmetry: bool,
}

impl Pinch {
    /// As stored: both ends held, level 10 under the pen's pressure, 30 px, no points added,
    /// every layer, not connecting, the symmetry ruler followed.
    pub const DEFAULT: Pinch = Pinch {
        fix_end: vector::FIX_BOTH_ENDS,
        level: 10,
        pressure: true,
        area: 30.0,
        add_points: false,
        all_layers: true,
        connect: false,
        symmetry: true,
    };
}

pub const PINCH_STEP: &str = "Correct line/Correct line/Pinch vector line";

/// A drag with the Pinch vector line tool: the lines grabbed, where the pen last pulled (canvas
/// pixels; the press at first), the strength and whether the pen's pressure scales it, how near
/// Connect line joins ends (canvas pixels; none: not connecting) and the state before.
pub(super) struct PinchDrag {
    targets: Vec<PinchTarget>,
    /// Where the press was, on the screen (Shift holds the pen to the eight ways from it).
    press: Vec2,
    last: Vec2,
    strength: f32,
    pressure: bool,
    /// The symmetry ruler the pull follows.
    ruler: Option<Ruler>,
    join: Option<f32>,
    before: Snapshot,
}

/// A line a Pinch press grabbed: its layer and number, its pinch (where it was grabbed, the ends
/// held) and the symmetry ruler's copy of the press nearest it (none: the press itself).
pub(super) struct PinchTarget {
    layer: LayerId,
    line: usize,
    pinch: vector::Pinching,
    copy: Option<rulers::Copy>,
}

/// How far (canvas pixels, both ways) the pen must move from where the Pinch tool last pulled for
/// a move to pull again (the release always pulls).
pub const PINCH_MOVE: f32 = 1.0;

/// Screen point `to` held to the nearest of the eight ways from `from` (the Pinch tool's pen with
/// Shift held): its way's angle (0 to 360 degrees, y down) under 22.5 or from 337.5 across, from
/// 67.5 to 112.5 and 247.5 to 292.5 up or down (keeping that part of the move), else on a
/// diagonal, half the move's |dx| + |dy| each way.
pub fn eight_ways(from: Vec2, to: Vec2) -> Vec2 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    if !(dx.is_finite() && dy.is_finite()) {
        return to;
    }
    if dx == 0.0 {
        return Vec2::new(from.x, to.y);
    }
    let mut a = (dy / dx).atan().to_degrees();
    if dx < 0.0 {
        a += 180.0;
    } else if a < 0.0 {
        a += 360.0;
    }
    let m = 0.5 * (dx.abs() + dy.abs());
    let (x, y) = match a {
        a if a < 22.5 => (dx, 0.0),
        a if a < 67.5 => (m, m),
        a if a < 112.5 => (0.0, dy),
        a if a < 157.5 => (-m, m),
        a if a < 202.5 => (dx, 0.0),
        a if a < 247.5 => (-m, -m),
        a if a < 292.5 => (0.0, dy),
        a if a < 337.5 => (m, -m),
        _ => (dx, 0.0),
    };
    Vec2::new(from.x + x, from.y + y)
}

/// A drag with the Simplify or Connect vector line tool: the layer's lines as they were, which of
/// their path samples the tool has touched so far, and the state before.
pub(super) struct FixDrag {
    layer: LayerId,
    sub: u8,
    lines: Vec<Arc<VectorStroke>>,
    touched: Vec<Vec<bool>>,
    last: Vec2,
    before: Snapshot,
}

/// The steps the line tools make (the tool, its group and the sub tool, as the control point's).
pub const SIMPLIFY_STEP: &str = "Correct line/Correct line/Simplify vector line";
pub const CONNECT_STEP: &str = "Correct line/Correct line/Connect vector lines";
pub const WIDTH_STEP: &str = "Correct line/Correct line/Adjust line width";
pub const REDRAW_STEP: &str = "Correct line/Correct line/Redraw vector line";
pub const REDRAW_WIDTH_STEP: &str = "Correct line/Correct line/Redraw vector line width";

/// The Adjust line width, Redraw vector line and Redraw vector line width sub tools' numbers (the
/// measured order).
pub const WIDTH_SUB: u8 = 4;
pub const REDRAW_SUB: u8 = 5;
pub const REDRAW_WIDTH_SUB: u8 = 6;

/// The Adjust line width operations, by their stored codes.
pub const WIDTH_OPERATIONS: [&str; 5] = ["Thicken", "Narrow", "Scale up width", "Scale down width", "Fix width"];

/// The Adjust line width sub tool's settings (the stored defaults): the brush's drag over vector
/// lines changes the width of what lies under it by the chosen operation, once, at the release; on
/// a raster layer Thicken and Narrow move the edges of what is drawn under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineWidth {
    /// The operation (see [`WIDTH_OPERATIONS`]) and each one's amount: canvas pixels to add, to
    /// take away and to fix the width at, and the factors to scale up and down by.
    pub operation: u8,
    pub thicken: f32,
    pub narrow: f32,
    pub scale_up: f32,
    pub scale_down: f32,
    pub fixed: f32,
    /// Narrow on a raster layer leaves every line at least a pixel across.
    pub at_least_one: bool,
    /// A touched line changed whole (no taper).
    pub whole_line: bool,
    /// Points put in where a line crosses the brush's edge and the change tapered off straight
    /// along the line beside it, over `smooth_range` canvas pixels; off, no taper.
    pub add_points: bool,
    pub smooth_range: f32,
    /// The brush's diameter, screen pixels.
    pub size: f32,
}

impl LineWidth {
    /// As stored: Thicken; +1, −1, × 1.1, × 0.9 and 5 px; no line kept at a pixel; not the
    /// whole line; points added with a 70 px smoothening range; a 40 px brush.
    pub const DEFAULT: LineWidth = LineWidth {
        operation: 0,
        thicken: 1.0,
        narrow: 1.0,
        scale_up: 1.1,
        scale_down: 0.9,
        fixed: 5.0,
        at_least_one: false,
        whole_line: false,
        add_points: true,
        smooth_range: 70.0,
        size: 40.0,
    };

    /// The operation as a width change (lengths in canvas pixels: the stored lengths are the
    /// canvas's, whatever the zoom).
    pub fn change(&self) -> vector::WidthChange {
        match self.operation {
            0 => vector::WidthChange::Thicken(self.thicken),
            1 => vector::WidthChange::Narrow(self.narrow),
            2 => vector::WidthChange::Scale(self.scale_up),
            3 => vector::WidthChange::Scale(self.scale_down),
            _ => vector::WidthChange::Fix(self.fixed),
        }
    }

    /// What the operation does on a raster layer, and by how many pixels each edge moves (none:
    /// the scaling and fixing operations, which work on vector lines only).
    pub fn on_pixels(&self) -> Option<(PixelWidth, u32)> {
        match self.operation {
            0 => Some((PixelWidth::Thicken, edge_steps(self.thicken))),
            1 if self.at_least_one => Some((PixelWidth::NarrowKeepingLines, edge_steps(self.narrow))),
            1 => Some((PixelWidth::Narrow, edge_steps(self.narrow))),
            _ => None,
        }
    }
}

/// The Redraw vector line sub tool's settings (the stored defaults): a stroke started on a line
/// redraws it where the stroke runs along it (see `vector::Redrawing`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Redraw {
    /// Which ends are held (`vector::FIX_BOTH_ENDS`, `FIX_EITHER_END`, `FREE_BOTH_ENDS`).
    pub fix_end: u8,
    /// With an end free to move, a free end the stroke reaches taken to its layer's other lines
    /// within [`REDRAW_JOIN`] screen pixels, and at the release the redrawn line's ends joined to
    /// theirs (lines drawn alike only).
    pub connect: bool,
    /// Lines of every vector layer can be redrawn, not only the chosen layer's.
    pub all_layers: bool,
    /// The redrawn line simplified whole at this level at the release (the Simplify core's
    /// tolerance).
    pub simplify: bool,
    pub level: u8,
}

impl Redraw {
    /// As stored: the end farther from the stroke's start held, not connecting, every layer,
    /// Simplify off at 5.
    pub const DEFAULT: Redraw =
        Redraw { fix_end: vector::FIX_EITHER_END, connect: false, all_layers: true, simplify: false, level: 5 };
}

/// The Redraw vector line width sub tool's settings (the stored defaults): a stroke along a line
/// lays its width as the brush size times the pen's pressure where it passes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RedrawWidth {
    /// The brush size, canvas pixels (the width laid at full pressure).
    pub size: f32,
    /// The size times the pen's pressure (from nought); off, the size whatever the pressure.
    pub pressure: bool,
}

impl RedrawWidth {
    /// As stored: a 10 px brush, its size by pressure from nought.
    pub const DEFAULT: RedrawWidth = RedrawWidth { size: 10.0, pressure: true };
}

/// A drag with the Redraw vector line width tool: the line's layer and number, its redraw and the
/// state before.
pub(super) struct WidthRedrawDrag {
    layer: LayerId,
    line: usize,
    redraw: vector::WidthRedrawing,
    before: Snapshot,
}

/// The Fix end choices, by their stored codes.
pub const FIX_ENDS: [&str; 3] = ["Fix both ends", "Fix either end", "Free both ends"];

/// How near a Redraw press must be to a line to pick it, and the blends' cap (the line is pulled
/// after the stroke over up to two caps), screen pixels.
pub const REDRAW_PICK: f32 = 20.0;
pub const REDRAW_BLEND: f32 = 100.0;

/// How near another line's end a redrawn line's end must be for Connect line to join them, screen
/// pixels.
pub const REDRAW_JOIN: f32 = 8.0;

/// How far apart (canvas pixels) the points are put in between the only two points the Redraw
/// tool's pen was held at on a perspective ruler's layer once the way is chosen.
pub const REDRAW_AIM_FILL: f32 = 10.0;

/// The thinnest a balloon's line is narrowed to, pixels (a balloon's least line).
const BALLOON_LINE_LEAST: f32 = 0.1;

/// How far (canvas pixels) past its radius the Adjust line width brush still reaches a pixel's
/// middle on a raster layer: its soft edge (ours, half a pixel).
const RASTER_SOFT_EDGE: f32 = 0.5;

/// A drag with the Adjust line width tool: the layer, the pen's path (canvas pixels), whether the
/// layer is a raster one, and the state before; what lies under the brush changes at the release.
pub(super) struct WidthDrag {
    layer: LayerId,
    path: Vec<Vec2>,
    raster: bool,
    before: Snapshot,
}

/// A drag with the Redraw vector line tool: each picked line's redraw (the press's and each
/// symmetry copy's) with its layer, number and copy; the pen's last two points (canvas pixels);
/// the pen's moves (1 at the first, noted only; each later one numbers the steps it gives, even
/// none); the blends' cap; how near Connect line takes a free end (canvas pixels; none: not
/// connecting) and the state before.
pub(super) struct RedrawDrag {
    targets: Vec<(LayerId, usize, vector::Redrawing, Option<rulers::Copy>)>,
    ruler: Option<Ruler>,
    /// The ruler, guide or special ruler (as it shows on the screen) the pen's points are taken
    /// onto; on a perspective ruler's layer, the way it chose.
    snap: Option<Ruler>,
    /// On a perspective ruler's layer until its way is chosen: the ruler on the screen, the
    /// press's screen point and time (seconds).
    aim: Option<(Ruler, Vec2, f64)>,
    /// The pen's screen points while the perspective way is still to be chosen, each laid on it
    /// once it is.
    held: Vec<Vec2>,
    /// Snapping to the grid (none of those took the press, no perspective ruler, the grid shown
    /// and snapped to): the grid line the pen is on.
    grid: Option<Option<super::grid::GridOn>>,
    before_last: Vec2,
    last: Vec2,
    steps: u32,
    cap: f32,
    join: Option<f32>,
    before: Snapshot,
}

/// The lines as a line tool leaves them, from how they were and which of their path samples it
/// touched: touched lines simplified where touched (or whole), then their touched ends joined,
/// then touched lines shorter than the dust size taken away, as the settings say.
fn fix_lines(lines: &[Arc<VectorStroke>], touched: &[Vec<bool>], s: &LineFix) -> Vec<Arc<VectorStroke>> {
    let mut out = Vec::with_capacity(lines.len());
    let mut untouched = Vec::new();
    let mut ends = Vec::new();
    for (l, m) in lines.iter().zip(touched) {
        let Some(span) = m.iter().position(|t| *t).zip(m.iter().rposition(|t| *t)) else {
            untouched.push(l.clone());
            out.push(l.clone());
            continue;
        };
        for i in [0, m.len().saturating_sub(1)] {
            if m.get(i) == Some(&true)
                && let Some(p) = l.path.get(i)
            {
                ends.push((p.x, p.y));
            }
        }
        let simpler = if s.simplify {
            l.simplified_as(u32::from(s.level), s.smooth_corner, (!s.whole_line).then_some(span), s.change_kind)
        } else {
            None
        };
        out.push(simpler.map_or_else(|| l.clone(), Arc::new));
    }
    if s.connect {
        let at_end =
            |x: f32, y: f32| ends.iter().any(|e: &(f32, f32)| (e.0 - x).abs() < 1e-6 && (e.1 - y).abs() < 1e-6);
        if let Some(joined) = vector::connected(&out, at_end, f32::from(s.connect_level), s.different) {
            out = joined;
        }
    }
    if s.dust {
        let length =
            |l: &VectorStroke| l.path.windows(2).map(|w| if let [a, b] = w { a.distance(b) } else { 0.0 }).sum::<f32>();
        out.retain(|l| untouched.iter().any(|u| Arc::ptr_eq(u, l)) || length(l) >= s.dust_size);
    }
    out
}

/// How much of a pixel the selection must hold (of 255) for a line tool to count a place in it:
/// more than this, so more than half.
const SELECTED: u8 = 128;

/// Whether canvas point `p` lies in `selection` (none: everywhere), its pixel more than half
/// selected.
fn in_selection(selection: Option<&Selection>, p: Vec2) -> bool {
    selection.is_none_or(|s| s.at((p.x + 1e-8).floor() as i32, (p.y + 1e-8).floor() as i32) > SELECTED)
}

/// How far point `p` is from the segment `a`–`b`.
fn to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    let l2 = d.dot(d);
    let t = if l2 > 1e-9 { ((p - a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + d * t)
}

impl Editor {
    /// The correct line sub tool in hand (none: another tool): the control point tool shows its
    /// lines, the others work by dragging.
    pub fn set_correct_tool(&mut self, sub: Option<u8>) {
        self.set_point_tool(sub == Some(0));
        let s = sub.unwrap_or(0);
        if s != self.correct_sub {
            self.correct_sub = s;
            self.fix_drag = None;
            self.pinch_drag = None;
            self.width_drag = None;
            self.redraw_drag = None;
            self.width_redraw_drag = None;
            self.mark_changed();
        }
    }

    /// The correct line sub tool in hand (0 control point, then [`PINCH_SUB`], [`SIMPLIFY_SUB`]
    /// and [`CONNECT_SUB`]).
    pub fn correct_sub(&self) -> u8 {
        self.correct_sub
    }

    /// The Simplify ([`SIMPLIFY_SUB`]) or Connect ([`CONNECT_SUB`]) vector line tool's settings.
    pub fn line_fix(&self, sub: u8) -> LineFix {
        let i = usize::from(sub == CONNECT_SUB);
        self.line_fix.get(i).copied().unwrap_or(LineFix::SIMPLIFY)
    }

    /// The Pinch vector line tool's settings.
    pub fn pinch(&self) -> Pinch {
        self.pinch
    }

    pub fn set_pinch(&mut self, s: Pinch) {
        let (lo, hi) = LINE_FIX_LEVELS;
        let (min, max) = (craftstudiopaint_engine::subtool::MIN_SIZE, craftstudiopaint_engine::subtool::MAX_SIZE);
        let s = Pinch {
            fix_end: s.fix_end.min(vector::FREE_BOTH_ENDS),
            level: s.level.clamp(lo, hi),
            area: if s.area.is_finite() { s.area.clamp(min, max) } else { Pinch::DEFAULT.area },
            ..s
        };
        if s != self.pinch {
            self.pinch = s;
            self.mark_changed();
        }
    }

    /// A press with the Pinch vector line tool at screen point `at`: true when it grabbed a line.
    /// The layer is the one the line picker takes at the press; on it every line within
    /// the tool's area of the press, or of a copy the symmetry ruler makes of it, is grabbed, each
    /// once, where the copy nearest it meets it. The pen's pressure counts as it goes
    /// ([`Editor::pinch_to`]).
    pub fn pinch_press(&mut self, at: Vec2, _pressure: f32) -> bool {
        self.end_stroke();
        self.pinch_drag = None;
        let Some(p) = self.screen_to_canvas(at) else { return false };
        let s = self.pinch;
        let screen = self.screen_px();
        let radius = s.area * screen / 2.0;
        let Some((layer, ..)) = self.pinch_grab(p, radius, s.all_layers) else { return false };
        let ruler = if s.symmetry { self.symmetry_for() } else { None };
        let copies: Vec<Option<rulers::Copy>> = match &ruler {
            Some(r) => r.copies().into_iter().map(Some).collect(),
            None => vec![None],
        };
        let place = |c: Option<rulers::Copy>, q: Vec2| match (c, ruler.as_ref()) {
            (Some(c), Some(r)) => r.place(c, q, 0.0).0,
            _ => q,
        };
        let Some(l) = self.document.layer(layer) else { return false };
        let selection = self.selection.as_ref().map(|s| &s.selection);
        let mut targets: Vec<(usize, Arc<VectorStroke>, f32, Option<rulers::Copy>)> = Vec::new();
        for (i, line) in l.strokes.iter().enumerate() {
            // the reach shrinks to each nearer copy: the nearest wins, the first on a tie
            let mut reach = radius;
            let mut best: Option<(f32, Option<rulers::Copy>, Vec2)> = None;
            for c in &copies {
                let q = place(*c, p);
                if let Some((along, d)) = line.along_nearest(q.x, q.y)
                    && d < reach
                {
                    (reach, best) = (d, Some((along, *c, q)));
                }
            }
            // with a selection, only where it holds the grabbed place
            if let Some((along, copy, q)) = best
                && line.nearest_point(q.x, q.y).is_none_or(|at| in_selection(selection, at))
            {
                targets.push((i, line.clone(), along, copy));
            }
        }
        if targets.is_empty() {
            return false;
        }
        let strength = vector::pinch_strength(u32::from(s.level));
        let points = s.add_points.then_some((vector::pinch_point_spacing(strength), strength));
        // points added first, then the grab snaps by the line's kind (6 px on the screen), then
        // the ends held as Fix end says from where it snapped
        let near = vector::PINCH_SNAP * screen;
        let targets: Vec<PinchTarget> = targets
            .into_iter()
            .map(|(line, original, along, copy)| {
                let pinch = vector::Pinching::grab(&original, along, points, near, s.fix_end);
                PinchTarget { layer, line, pinch, copy }
            })
            .collect();
        // Connect line counts only when an end may move
        let join = (s.connect && s.fix_end != vector::FIX_BOTH_ENDS).then_some(REDRAW_JOIN * screen);
        let before = self.snapshot();
        self.pinch_drag =
            Some(PinchDrag { targets, press: at, last: p, strength, pressure: s.pressure, ruler, join, before });
        true
    }

    /// The line the Pinch and Redraw tools pick at canvas point `p`: the chosen vector layer's
    /// nearest closer than `radius`; else, when `all`, the nearest of every other vector layer's.
    /// With a selection, a line whose nearest place lies outside it is not picked. Its layer, its
    /// number, how far along it and the line.
    fn pinch_grab(&self, p: Vec2, radius: f32, all: bool) -> Option<(LayerId, usize, f32, Arc<VectorStroke>)> {
        let selection = self.selection.as_ref().map(|s| &s.selection);
        let nearest = |own: bool| {
            let mut best: Option<(f32, LayerId, usize, f32, &Arc<VectorStroke>)> = None;
            for l in &self.document.layers {
                if l.kind != LayerKind::Vector || !l.visible || l.fixed() || (l.id == self.layer) != own {
                    continue;
                }
                for (i, line) in l.strokes.iter().enumerate() {
                    if let Some((along, d)) = line.along_nearest(p.x, p.y)
                        && d < best.map_or(radius, |b| b.0)
                        && line.nearest_point(p.x, p.y).is_none_or(|q| in_selection(selection, q))
                    {
                        best = Some((d, l.id, i, along, line));
                    }
                }
            }
            best.map(|(_, layer, line, along, s)| (layer, line, along, s.clone()))
        };
        nearest(true).or_else(|| if all { nearest(false) } else { None })
    }

    /// The Pinch tool's drag goes on to screen point `at` with the pen's `pressure` (with Shift
    /// held, the pen held to the eight ways from the press: see [`eight_ways`]): a move of under
    /// [`PINCH_MOVE`] canvas pixels both ways from where the pen last pulled is let pass;
    /// otherwise each grabbed line is pulled by the pen's move since then (or the copied pen's),
    /// the pull reaching the strength, times this move's pressure when the level follows it.
    pub fn pinch_to(&mut self, at: Vec2, pressure: f32) {
        let Some(d) = self.pinch_drag.as_ref() else { return };
        let at = if self.held.0 { eight_ways(d.press, at) } else { at };
        let Some(p) = self.screen_to_canvas(at) else { return };
        if (p.x - d.last.x).abs() < PINCH_MOVE && (p.y - d.last.y).abs() < PINCH_MOVE {
            return;
        }
        self.pinch_pull(p, pressure);
    }

    /// Each grabbed line pulled by the pen's move from where it last pulled to canvas point `p` at
    /// `pressure`, laid in its layer.
    fn pinch_pull(&mut self, p: Vec2, pressure: f32) {
        let Some(mut d) = self.pinch_drag.take() else { return };
        let pressure = if pressure.is_finite() { pressure.clamp(0.0, 1.0) } else { 1.0 };
        let reach = if d.pressure { d.strength * pressure } else { d.strength };
        let mut layers: Vec<LayerId> = Vec::new();
        for t in &mut d.targets {
            let v = match (t.copy, d.ruler.as_ref()) {
                (Some(c), Some(r)) => r.place(c, p, 0.0).0 - r.place(c, d.last, 0.0).0,
                _ => p - d.last,
            };
            t.pinch.pull(v.x, v.y, reach);
            if let Some(slot) = self.document.layer_mut(t.layer).and_then(|l| l.strokes.get_mut(t.line)) {
                *slot = Arc::new(t.pinch.line().clone());
            }
            if !layers.contains(&t.layer) {
                layers.push(t.layer);
            }
        }
        d.last = p;
        self.pinch_drag = Some(d);
        for layer in layers {
            self.document.redraw(layer);
        }
        self.changed();
    }

    /// The Pinch tool's drag ends, the pen lifting at screen point `at` with its pressure (none:
    /// called off): a last pull there however short the move, then with Connect line each pulled
    /// line's ends joined to its layer's lines drawn alike; one step when it changed a line.
    pub fn pinch_release(&mut self, at: Option<(Vec2, f32)>) {
        let press = self.pinch_drag.as_ref().map(|d| d.press);
        let at = at.map(|(a, pressure)| match press {
            Some(from) if self.held.0 => (eight_ways(from, a), pressure),
            _ => (a, pressure),
        });
        if let Some((p, pressure)) = at.and_then(|(a, pressure)| Some((self.screen_to_canvas(a)?, pressure))) {
            self.pinch_pull(p, pressure);
        }
        let Some(d) = self.pinch_drag.take() else { return };
        if let Some(join) = d.join {
            let lines: Vec<(LayerId, Arc<VectorStroke>)> = d
                .targets
                .iter()
                .filter_map(|t| Some((t.layer, self.document.layer(t.layer)?.strokes.get(t.line)?.clone())))
                .collect();
            self.connect_lines(lines, join);
        }
        if d.before.document != self.document {
            self.history.record(d.before, PINCH_STEP.to_owned());
            self.edits += 1;
            self.changed();
        }
    }

    /// Canvas pixels a screen pixel.
    fn screen_px(&self) -> f32 {
        self.viewport.density.max(0.1) / self.zoom().max(1e-3)
    }

    /// The Adjust line width tool's settings.
    pub fn line_width(&self) -> LineWidth {
        self.line_width
    }

    pub fn set_line_width(&mut self, s: LineWidth) {
        let (min, max) = (craftstudiopaint_engine::subtool::MIN_SIZE, craftstudiopaint_engine::subtool::MAX_SIZE);
        let len = |v: f32, d: f32| if v.is_finite() { v.clamp(0.0, max) } else { d };
        let factor = |v: f32, d: f32| if v.is_finite() { v.clamp(0.01, 100.0) } else { d };
        let d = LineWidth::DEFAULT;
        let s = LineWidth {
            operation: s.operation.min(WIDTH_OPERATIONS.len() as u8 - 1),
            thicken: len(s.thicken, d.thicken),
            narrow: len(s.narrow, d.narrow),
            scale_up: factor(s.scale_up, d.scale_up),
            scale_down: factor(s.scale_down, d.scale_down),
            fixed: len(s.fixed, d.fixed),
            smooth_range: len(s.smooth_range, d.smooth_range),
            size: if s.size.is_finite() { s.size.clamp(min, max) } else { d.size },
            ..s
        };
        if s != self.line_width {
            self.line_width = s;
            self.mark_changed();
        }
    }

    /// A press with the Adjust line width tool at screen point `at`: true when the chosen layer is
    /// a vector or balloon layer it can work on, or a raster layer its operation works on (Thicken
    /// and Narrow; not on a layer mask or a layer whose transparent pixels are locked: ours).
    pub fn width_press(&mut self, at: Vec2) -> bool {
        self.end_stroke();
        self.width_drag = None;
        let Some(p) = self.screen_to_canvas(at) else { return false };
        let Some(l) = self.document.layer(self.layer).filter(|l| l.visible && !l.fixed()) else { return false };
        let raster = l.kind == LayerKind::Raster;
        if raster && (self.on_mask || l.lock_alpha || self.line_width.on_pixels().is_none()) {
            return false;
        }
        if !raster && !matches!(l.kind, LayerKind::Vector | LayerKind::Balloon) {
            return false;
        }
        let (layer, before) = (l.id, self.snapshot());
        self.width_drag = Some(WidthDrag { layer, path: vec![p], raster, before });
        true
    }

    /// The Adjust line width drag goes on to screen point `at` (its brush's path; nothing changes
    /// until the release).
    pub fn width_to(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        let Some(d) = self.width_drag.as_mut() else { return };
        if d.path.last() != Some(&p) {
            d.path.push(p);
        }
    }

    /// The Adjust line width drag ends: what lies under the brush's path changes now; one step
    /// when it changed a line or a pixel.
    pub fn width_release(&mut self) {
        let Some(d) = self.width_drag.take() else { return };
        let changed = if d.raster { self.width_pixels(d.layer, &d.path) } else { self.width_lines(d.layer, &d.path) };
        if changed {
            self.history.record(d.before, WIDTH_STEP.to_owned());
            self.edits += 1;
            self.changed();
        }
    }

    /// Vector or balloon layer `layer`'s lines (and balloons' outlines) under the Adjust line width
    /// brush along `path` (canvas pixels) changed by the tool's operation: true when one changed.
    /// A place is under the brush when the pixel it lies in is at least half covered: the pixel's
    /// middle within the brush's radius of the path. A balloon the brush reaches has its whole
    /// line changed (ours keeps one width a balloon).
    fn width_lines(&mut self, layer: LayerId, path: &[Vec2]) -> bool {
        let s = self.line_width;
        let reach = s.size * self.screen_px() / 2.0;
        let Some(l) = self.document.layer(layer).filter(|l| matches!(l.kind, LayerKind::Vector | LayerKind::Balloon))
        else {
            return false;
        };
        let segments: Vec<(Vec2, Vec2)> = match path {
            [only] => vec![(*only, *only)],
            _ => path.windows(2).filter_map(|s| if let [a, b] = s { Some((*a, *b)) } else { None }).collect(),
        };
        let inside = |x: f32, y: f32| {
            let mid = Vec2::new(x.floor() + 0.5, y.floor() + 0.5);
            segments.iter().any(|(a, b)| to_segment(mid, *a, *b) <= reach)
        };
        // Process whole line: no taper, no points put in
        let taper = (s.add_points && !s.whole_line).then_some(s.smooth_range);
        let change = s.change();
        let mut any = false;
        let lines: Vec<Arc<VectorStroke>> = l
            .strokes
            .iter()
            .map(|line| match line.width_adjusted(&inside, change, taper, s.whole_line) {
                Some(new) if new != **line => {
                    any = true;
                    Arc::new(new)
                }
                _ => line.clone(),
            })
            .collect();
        // the balloons' outlines are worked on with the lines
        let balloons: Vec<craftstudiopaint_engine::comic::Balloon> = l
            .balloons
            .iter()
            .map(|b| {
                let touched = b.draw_line && b.outline().iter().any(|p| inside(p.x, p.y));
                let line = change.apply(b.line).clamp(BALLOON_LINE_LEAST, 1000.0);
                if touched && line != b.line {
                    any = true;
                    craftstudiopaint_engine::comic::Balloon { line, ..b.clone() }
                } else {
                    b.clone()
                }
            })
            .collect();
        if !any {
            return false;
        }
        if let Some(l) = self.document.layer_mut(layer) {
            (l.strokes, l.balloons) = (lines, balloons);
        }
        self.document.redraw(layer);
        true
    }

    /// Raster layer `layer`'s pixels under the Adjust line width brush along `path` (canvas
    /// pixels) changed by the tool's operation: true when one changed. A pixel the brush reaches
    /// at all (its middle within the brush's radius and its half-pixel soft edge of the path), and
    /// the selection when there is one holds at all, takes the changed pixel whole; no mixing.
    /// Only what is drawn inside the brush's box grows or thins others.
    fn width_pixels(&mut self, layer: LayerId, path: &[Vec2]) -> bool {
        let s = self.line_width;
        let Some((how, r)) = s.on_pixels() else { return false };
        let reach = s.size * self.screen_px() / 2.0;
        let Some(l) = self.document.layer(layer).filter(|l| l.kind == LayerKind::Raster) else { return false };
        let (Some(first), Some(last)) = (path.first(), path.last()) else { return false };
        let low = |a: Vec2, b: Vec2| Vec2::new(a.x.min(b.x), a.y.min(b.y));
        let high = |a: Vec2, b: Vec2| Vec2::new(a.x.max(b.x), a.y.max(b.y));
        let (lo, hi) = path.iter().fold((*first, *first), |(lo, hi), p| (low(lo, *p), high(hi, *p)));
        let around = |lo: Vec2, hi: Vec2| {
            IRect::new(
                (lo.x - reach).floor() as i32,
                (lo.y - reach).floor() as i32,
                (hi.x + reach).ceil() as i32 + 1,
                (hi.y + reach).ceil() as i32 + 1,
            )
        };
        let area = around(lo, hi).intersect(l.pixels.bounds());
        if area.is_empty() {
            return false;
        }
        let w = area.width() as usize;
        let mut under = vec![false; w * area.height() as usize];
        let segments: Vec<(Vec2, Vec2)> = if path.len() < 2 {
            vec![(*last, *last)]
        } else {
            path.windows(2).filter_map(|s| if let [a, b] = s { Some((*a, *b)) } else { None }).collect()
        };
        for (a, b) in segments {
            let bx = around(low(a, b), high(a, b)).intersect(area);
            for y in bx.y0..bx.y1 {
                for x in bx.x0..bx.x1 {
                    if to_segment(Vec2::new(x as f32 + 0.5, y as f32 + 0.5), a, b) < reach + RASTER_SOFT_EDGE
                        && let Some(u) = under.get_mut((y - area.y0) as usize * w + (x - area.x0) as usize)
                    {
                        *u = true;
                    }
                }
            }
        }
        let out = edges_moved(&l.pixels, area, how, r);
        let selection = self.selection.as_ref().map(|s| &s.selection);
        let mut pixels = l.pixels.clone();
        let mut changed = false;
        for (i, (u, new)) in under.iter().zip(&out).enumerate() {
            let (x, y) = (area.x0 + (i % w) as i32, area.y0 + (i / w) as i32);
            let old = pixels.pixel(x as u32, y as u32);
            let k = selection.map_or(1.0, |s| s.amount(x, y));
            if !*u || k <= 0.0 || *new == old {
                continue;
            }
            pixels.set_pixel(x as u32, y as u32, *new);
            changed = true;
        }
        if !changed {
            return false;
        }
        pixels.drop_clear_tiles();
        if let Some(l) = self.document.layer_mut(layer) {
            l.pixels = pixels;
        }
        true
    }

    /// The Redraw vector line tool's settings.
    pub fn redraw(&self) -> Redraw {
        self.redraw
    }

    pub fn set_redraw(&mut self, s: Redraw) {
        let (lo, hi) = LINE_FIX_LEVELS;
        let s = Redraw { fix_end: s.fix_end.min(vector::FREE_BOTH_ENDS), level: s.level.clamp(lo, hi), ..s };
        if s != self.redraw {
            self.redraw = s;
            self.mark_changed();
        }
    }

    /// A press with the Redraw vector line tool at screen point `at`, `time` seconds: true when it
    /// picked a line (the nearest within [`REDRAW_PICK`] screen pixels; with the chosen layer's
    /// symmetry ruler, each copy of the press picks its own). The stroke starts where the press
    /// meets the line.
    pub fn redraw_press(&mut self, at: Vec2, time: f64) -> bool {
        self.end_stroke();
        self.redraw_drag = None;
        let Some(p) = self.screen_to_canvas(at) else { return false };
        let s = self.redraw;
        let screen = self.screen_px();
        let radius = REDRAW_PICK * screen;
        let Some((layer, line, _, original)) = self.pinch_grab(p, radius, s.all_layers) else { return false };
        // the stroke snaps as a brush stroke does (to a ruler near the press, else a guide, else a
        // special ruler, else the layer's perspective ruler, else the grid when it is shown and
        // snapped to), from where the press snapped; a perspective way is chosen as the drag goes
        let snap = self.ruler_for(at).or_else(|| self.guide_for(at)).or_else(|| self.special_for(at));
        let aim = if snap.is_none() { self.perspective_for().map(|r| (r, at, time)) } else { None };
        let on_grid = snap.is_none() && aim.is_none() && self.snap_grid && self.grid.shown;
        let (p, grid) = match (&snap, on_grid) {
            (Some(r), _) => (self.screen_to_canvas(self.onto_ruler(r, at)).unwrap_or(p), None),
            (None, true) => match self.grid_snap(None, at) {
                Some((line, _, q)) => (self.screen_to_canvas(q).unwrap_or(p), Some(Some(line))),
                None => (p, Some(None)),
            },
            (None, false) => (p, None),
        };
        let Some(first) = vector::Redrawing::new(original, p) else { return false };
        let mut targets = vec![(layer, line, first, None)];
        let ruler = self.symmetry_for();
        if let Some(r) = &ruler {
            for copy in r.copies().into_iter().skip(1) {
                let q = r.place(copy, p, 0.0).0;
                if let Some((l, i, _, o)) = self.pinch_grab(q, radius, s.all_layers)
                    && !targets.iter().any(|t| (t.0, t.1) == (l, i))
                    && let Some(d) = vector::Redrawing::new(o, q)
                {
                    targets.push((l, i, d, Some(copy)));
                }
            }
        }
        let before = self.snapshot();
        // Connect line counts only when an end may move
        let join = (s.connect && s.fix_end != vector::FIX_BOTH_ENDS).then_some(REDRAW_JOIN * screen);
        let cap = REDRAW_BLEND * screen;
        self.redraw_drag = Some(RedrawDrag {
            targets,
            ruler,
            snap,
            aim,
            held: Vec::new(),
            grid,
            before_last: p,
            last: p,
            steps: 0,
            cap,
            join,
            before,
        });
        true
    }

    /// The Redraw drag goes on to screen point `at`, `time` seconds: a move of the pen under a
    /// canvas pixel both ways from the last point is let pass; the first move is only noted (where
    /// its snap last put it, else where the pen is), each later one gives a step of every picked
    /// line (each symmetry copy's along the copied pen) for each point its snap gives (see
    /// [`Editor::redraw_points`]: on a perspective ruler's layer none until the way is chosen),
    /// or for the pen's own point when nothing snaps. Every move counts toward the steps' number,
    /// even one giving none.
    pub fn redraw_to(&mut self, at: Vec2, time: f64) {
        let Some(last) = self.redraw_drag.as_ref().map(|d| d.last) else { return };
        let Some(raw) = self.screen_to_canvas(at) else { return };
        if (raw.x - last.x).abs() < 1.0 && (raw.y - last.y).abs() < 1.0 {
            return;
        }
        let points = self.redraw_points(at, Some(time));
        let Some(d) = self.redraw_drag.as_mut() else { return };
        if d.steps == 0 {
            let p = points.as_ref().and_then(|ps| ps.last()).map_or(raw, |q| q.0);
            (d.before_last, d.last, d.steps) = (d.last, p, 1);
            return;
        }
        self.redraw_steps(raw, points);
        if let Some(d) = self.redraw_drag.as_mut() {
            d.steps += 1;
        }
    }

    /// Whether the Redraw drag's perspective way is still to be chosen with the pen at screen
    /// point `at` (`time` seconds; none: the pen lifts, which chooses it at once when it has moved
    /// at all); once chosen, it is the line the pen is taken onto.
    fn redraw_aiming(&mut self, at: Vec2, time: Option<f64>) -> bool {
        let Some((r, start, t0)) = self.redraw_drag.as_ref().and_then(|d| d.aim.clone()) else { return false };
        let held = time.map_or(f64::INFINITY, |t| t - t0);
        match self.perspective_line(&r, start, at, held) {
            Some(line) => {
                if let Some(d) = self.redraw_drag.as_mut() {
                    (d.snap, d.aim) = (Some(line), None);
                }
                false
            }
            None => true,
        }
    }

    /// The canvas points the Redraw drag's snap gives for the pen at screen point `at` (`time`
    /// seconds; none: the pen lifts), each with whether it is a corner; none when nothing snaps
    /// (the pen's own point is taken). On a perspective ruler's layer: nothing while the way is
    /// still to be chosen, then every point the pen was held at laid on the way (with only two,
    /// points every [`REDRAW_AIM_FILL`] canvas pixels put in between them); on the grid: the
    /// crossing the pen turns at when it changes lines (a corner), then its point on the line;
    /// else its point on the ruler, guide or special ruler the press snapped to (or the
    /// perspective way chosen).
    fn redraw_points(&mut self, at: Vec2, time: Option<f64>) -> Option<Vec<(Vec2, bool)>> {
        let d = self.redraw_drag.as_mut()?;
        if d.aim.is_some() {
            d.held.push(at);
            if self.redraw_aiming(at, time) {
                return Some(Vec::new());
            }
            let d = self.redraw_drag.as_mut()?;
            let (held, way) = (std::mem::take(&mut d.held), d.snap.clone()?);
            let held = self.redraw_filled(held);
            return Some(
                held.into_iter()
                    .filter_map(|q| Some((self.screen_to_canvas(self.onto_ruler(&way, q))?, false)))
                    .collect(),
            );
        }
        if let Some(on) = d.grid {
            let Some((line, turn, q)) = self.grid_snap(on, at) else {
                return Some(self.screen_to_canvas(at).map(|p| (p, false)).into_iter().collect());
            };
            if let Some(d) = self.redraw_drag.as_mut() {
                d.grid = Some(Some(line));
            }
            let turn = turn.and_then(|c| self.screen_to_canvas(c)).map(|c| (c, true));
            return Some(turn.into_iter().chain(self.screen_to_canvas(q).map(|p| (p, false))).collect());
        }
        let way = self.redraw_drag.as_ref()?.snap.clone()?;
        Some(self.screen_to_canvas(self.onto_ruler(&way, at)).map(|p| (p, false)).into_iter().collect())
    }

    /// The screen points the pen was held at on a perspective ruler's layer, with points every
    /// [`REDRAW_AIM_FILL`] canvas pixels put in evenly between them when there are only two.
    fn redraw_filled(&self, held: Vec<Vec2>) -> Vec<Vec2> {
        let [a, b] = held[..] else { return held };
        let gap = match (self.screen_to_canvas(a), self.screen_to_canvas(b)) {
            (Some(p), Some(q)) => (q - p).length() / REDRAW_AIM_FILL,
            _ => 0.0,
        };
        let n = if gap.is_finite() { gap.clamp(0.0, 10_000.0) as usize } else { 0 };
        let mut out = vec![a];
        out.extend((1..=n).map(|k| a.lerp(b, k as f32 / (n + 1) as f32)));
        out.push(b);
        out
    }

    /// The steps a Redraw move gives: one to each point its snap gave, a corner where that says
    /// (see `vector::Redrawing::step`), or one to the pen's own canvas point `raw` when nothing
    /// snaps.
    fn redraw_steps(&mut self, raw: Vec2, points: Option<Vec<(Vec2, bool)>>) {
        match points {
            Some(points) => {
                for (p, corner) in points {
                    self.redraw_step(p, Some(corner));
                }
            }
            None => self.redraw_step(raw, None),
        }
    }

    /// One step of the Redraw drag to canvas point `p` (from a snap: whether it is a corner),
    /// the picked lines laid in their layers.
    fn redraw_step(&mut self, p: Vec2, corner: Option<bool>) {
        let fix = self.redraw.fix_end;
        let Some(mut d) = self.redraw_drag.take() else { return };
        let mut layers: Vec<LayerId> = Vec::new();
        for (layer, line, r, copy) in &mut d.targets {
            let place = |q: Vec2| match (copy.as_ref(), d.ruler.as_ref()) {
                (Some(c), Some(ruler)) => ruler.place(*c, q, 0.0).0,
                _ => q,
            };
            let pen = [place(d.before_last), place(d.last), place(p)];
            // Connect line: the layer's other lines
            let others: Vec<Arc<VectorStroke>> = match (d.join, self.document.layer(*layer)) {
                (Some(_), Some(l)) => {
                    l.strokes.iter().enumerate().filter(|(i, _)| *i != *line).map(|(_, s)| s.clone()).collect()
                }
                _ => Vec::new(),
            };
            let reach = d.join.unwrap_or(0.0);
            let snap = |e: Vec2| vector::redraw_snap(&others, e, reach);
            if r.step(pen, d.steps, fix, d.cap, &snap, corner)
                && let Some(slot) = self.document.layer_mut(*layer).and_then(|l| l.strokes.get_mut(*line))
            {
                *slot = Arc::new(r.line().clone());
                if !layers.contains(layer) {
                    layers.push(*layer);
                }
            }
        }
        (d.before_last, d.last) = (d.last, p);
        self.redraw_drag = Some(d);
        for layer in layers {
            self.document.redraw(layer);
        }
        self.changed();
    }

    /// The picked lines as they are now, with their layers.
    fn redraw_targets(&self) -> Vec<(LayerId, Arc<VectorStroke>)> {
        let Some(d) = self.redraw_drag.as_ref() else { return Vec::new() };
        d.targets
            .iter()
            .filter_map(|(layer, line, _, _)| Some((*layer, self.document.layer(*layer)?.strokes.get(*line)?.clone())))
            .collect()
    }

    /// With Simplify on, each picked line simplified whole with tolerance max(0.1 L², 0.2).
    fn redraw_simplify(&mut self) {
        let level = u32::from(self.redraw.level);
        let mut layers: Vec<LayerId> = Vec::new();
        for (layer, line) in self.redraw_targets() {
            let Some(new) = line.simplified(level, false, None) else { continue };
            if let Some(slot) =
                self.document.layer_mut(layer).and_then(|l| l.strokes.iter_mut().find(|s| Arc::ptr_eq(s, &line)))
            {
                *slot = Arc::new(new);
                if !layers.contains(&layer) {
                    layers.push(layer);
                }
            }
        }
        for layer in layers {
            self.document.redraw(layer);
        }
    }

    /// With Connect line on, each picked line's ends joined to the ends of its layer's other lines
    /// drawn alike within the join distance.
    fn redraw_connect(&mut self) {
        let Some(join) = self.redraw_drag.as_ref().and_then(|d| d.join) else { return };
        let lines = self.redraw_targets();
        self.connect_lines(lines, join);
    }

    /// Each of `lines` (with its layer) has its ends joined to the ends of its layer's other lines
    /// drawn alike within `join` canvas pixels by the Connect vector lines core, nearest first (the
    /// Redraw and Pinch tools' Connect line at the release).
    fn connect_lines(&mut self, lines: Vec<(LayerId, Arc<VectorStroke>)>, join: f32) {
        let mut layers: Vec<LayerId> = Vec::new();
        for (layer, line) in lines {
            // a line already joined into another is left to that join
            let Some(l) = self.document.layer(layer).filter(|l| l.strokes.iter().any(|s| Arc::ptr_eq(s, &line))) else {
                continue;
            };
            let ends: Vec<(f32, f32)> =
                [line.path.first(), line.path.last()].into_iter().flatten().map(|p| (p.x, p.y)).collect();
            let near = |x: f32, y: f32| ends.iter().any(|e| (e.0 - x).hypot(e.1 - y) <= join + 1e-6);
            if let Some(joined) = vector::connected(&l.strokes, near, join, false) {
                if let Some(l) = self.document.layer_mut(layer) {
                    l.strokes = joined;
                }
                if !layers.contains(&layer) {
                    layers.push(layer);
                }
            }
        }
        for layer in layers {
            self.document.redraw(layer);
        }
    }

    /// The Redraw drag ends at screen point `at` (none: called off): a last step there however
    /// short the move, one for each point its snap gives (a perspective way still to be chosen is
    /// chosen now), then each picked line simplified and connected as the tool says; one step
    /// when a line changed.
    pub fn redraw_release(&mut self, at: Option<Vec2>) {
        if self.redraw_drag.is_none() {
            return;
        }
        if let Some(a) = at
            && let Some(raw) = self.screen_to_canvas(a)
        {
            let points = self.redraw_points(a, None);
            self.redraw_steps(raw, points);
        }
        if self.redraw.simplify {
            self.redraw_simplify();
        }
        self.redraw_connect();
        let Some(d) = self.redraw_drag.take() else { return };
        if d.before.document != self.document {
            self.history.record(d.before, REDRAW_STEP.to_owned());
            self.edits += 1;
        }
        self.changed();
    }

    /// The Redraw vector line width tool's settings.
    pub fn redraw_width(&self) -> RedrawWidth {
        self.redraw_width
    }

    pub fn set_redraw_width(&mut self, s: RedrawWidth) {
        let (min, max) = (craftstudiopaint_engine::subtool::MIN_SIZE, craftstudiopaint_engine::subtool::MAX_SIZE);
        let size = if s.size.is_finite() { s.size.clamp(min, max) } else { RedrawWidth::DEFAULT.size };
        let s = RedrawWidth { size, ..s };
        if s != self.redraw_width {
            self.redraw_width = s;
            self.mark_changed();
        }
    }

    /// The width the Redraw vector line width tool lays at pen pressure `pressure` (0 to 1),
    /// canvas pixels: the brush size times the pressure (as stored: straight, from nought), or the
    /// size with the pressure off.
    fn width_redraw_width(&self, pressure: f32) -> f32 {
        let p = if pressure.is_finite() { pressure.clamp(0.0, 1.0) } else { 1.0 };
        self.redraw_width.size * if self.redraw_width.pressure { p } else { 1.0 }
    }

    /// A press with the Redraw vector line width tool at screen point `at` with the pen's
    /// `pressure`: true when it picked a line of the chosen vector layer (the nearest within twice
    /// the brush size or [`REDRAW_PICK`] screen pixels, whichever is more). The width the pressure
    /// lays there is the last until the pen sets one; with a selection, only samples in it take
    /// widths.
    pub fn width_redraw_press(&mut self, at: Vec2, pressure: f32) -> bool {
        self.end_stroke();
        self.width_redraw_drag = None;
        let Some(p) = self.screen_to_canvas(at) else { return false };
        let reach = (2.0 * self.redraw_width.size).max(REDRAW_PICK * self.screen_px());
        let Some(l) =
            self.document.layer(self.layer).filter(|l| l.kind == LayerKind::Vector && l.visible && !l.fixed())
        else {
            return false;
        };
        let mut best: Option<(f32, usize)> = None;
        for (i, s) in l.strokes.iter().enumerate() {
            if let Some((_, d)) = s.along_nearest(p.x, p.y)
                && d <= reach
                && best.is_none_or(|b| d < b.0)
            {
                best = Some((d, i));
            }
        }
        let Some((_, line)) = best else { return false };
        let width = self.width_redraw_width(pressure);
        let Some(r) = l.strokes.get(line).and_then(|s| vector::WidthRedrawing::new(s, p, width)) else { return false };
        let (layer, before) = (l.id, self.snapshot());
        self.width_redraw_drag = Some(WidthRedrawDrag { layer, line, redraw: r, before });
        true
    }

    /// The Redraw vector line width drag goes on to screen point `at` at pen pressure `pressure`:
    /// the line's width set where the pen passes (see `vector::WidthRedrawing`).
    pub fn width_redraw_to(&mut self, at: Vec2, pressure: f32) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        let width = self.width_redraw_width(pressure);
        let selection = self.selection.as_ref().map(|s| s.selection.clone());
        let inside = |q: Vec2| in_selection(selection.as_ref(), q);
        let Some(d) = self.width_redraw_drag.as_mut() else { return };
        if d.redraw.step(p, width, &inside) {
            let (layer, line, new) = (d.layer, d.line, Arc::new(d.redraw.line().clone()));
            if let Some(slot) = self.document.layer_mut(layer).and_then(|l| l.strokes.get_mut(line)) {
                *slot = new;
            }
            self.document.redraw(layer);
            self.changed();
        }
    }

    /// The Redraw vector line width drag ends: the redrawn stretch's ends eased; one step when
    /// the line changed.
    pub fn width_redraw_release(&mut self) {
        let Some(mut d) = self.width_redraw_drag.take() else { return };
        if d.redraw.finish()
            && let Some(slot) = self.document.layer_mut(d.layer).and_then(|l| l.strokes.get_mut(d.line))
        {
            *slot = Arc::new(d.redraw.line().clone());
            self.document.redraw(d.layer);
        }
        if d.before.document != self.document {
            self.history.record(d.before, REDRAW_WIDTH_STEP.to_owned());
            self.edits += 1;
        }
        self.changed();
    }

    pub fn set_line_fix(&mut self, sub: u8, s: LineFix) {
        let (lo, hi) = LINE_FIX_LEVELS;
        let fit = |v: f32, lo: f32, hi: f32, d: f32| if v.is_finite() { v.clamp(lo, hi) } else { d };
        let s = LineFix {
            level: s.level.clamp(lo, hi),
            connect_level: s.connect_level.clamp(lo, hi),
            dust_size: fit(s.dust_size, 0.1, 1000.0, 5.0),
            size: fit(
                s.size,
                craftstudiopaint_engine::subtool::MIN_SIZE,
                craftstudiopaint_engine::subtool::MAX_SIZE,
                50.0,
            ),
            ..s
        };
        let i = usize::from(sub == CONNECT_SUB);
        if let Some(slot) = self.line_fix.get_mut(i)
            && *slot != s
        {
            *slot = s;
            self.mark_changed();
        }
    }

    /// The line tool's reach about the pointer, canvas pixels (its size is on the screen).
    fn fix_reach(&self, sub: u8) -> f32 {
        self.line_fix(sub).size * self.viewport.density.max(0.1) / 2.0 / self.zoom().max(1e-3)
    }

    /// A press with the Simplify or Connect vector line tool at screen point `at`: true when the
    /// chosen layer is a vector layer it can work on.
    pub fn fix_press(&mut self, at: Vec2) -> bool {
        self.end_stroke();
        self.fix_drag = None;
        let sub = self.correct_sub;
        if sub != SIMPLIFY_SUB && sub != CONNECT_SUB {
            return false;
        }
        let Some(p) = self.screen_to_canvas(at) else { return false };
        let Some(l) =
            self.document.layer(self.layer).filter(|l| l.kind == LayerKind::Vector && l.visible && !l.fixed())
        else {
            return false;
        };
        let lines = l.strokes.clone();
        let touched = lines.iter().map(|s| vec![false; s.path.len()]).collect();
        let before = self.snapshot();
        self.fix_drag = Some(FixDrag { layer: l.id, sub, lines, touched, last: p, before });
        self.fix_to(at);
        true
    }

    /// The line tool's drag goes on to screen point `at`: the lines it has touched worked on
    /// again from how they were.
    pub fn fix_to(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        let Some(sub) = self.fix_drag.as_ref().map(|d| d.sub) else { return };
        let reach = self.fix_reach(sub);
        let s = self.line_fix(sub);
        let Some(d) = self.fix_drag.as_mut() else { return };
        let from = d.last;
        d.last = p;
        let mut any = false;
        for (line, marks) in d.lines.iter().zip(d.touched.iter_mut()) {
            for (q, m) in line.path.iter().zip(marks.iter_mut()) {
                if !*m && to_segment(Vec2::new(q.x, q.y), from, p) <= reach {
                    *m = true;
                    any = true;
                }
            }
        }
        if !any && self.document.layer(d.layer).is_some_and(|l| !l.strokes.is_empty()) {
            return;
        }
        let worked = fix_lines(&d.lines, &d.touched, &s);
        let layer = d.layer;
        if let Some(l) = self.document.layer_mut(layer) {
            l.strokes = worked;
        }
        self.document.redraw(layer);
        self.changed();
    }

    /// The line tool's drag ends: one step when it changed the lines.
    pub fn fix_release(&mut self) {
        let Some(d) = self.fix_drag.take() else { return };
        if d.before.document != self.document {
            let name = if d.sub == CONNECT_SUB { CONNECT_STEP } else { SIMPLIFY_STEP };
            self.history.record(d.before, name.to_owned());
            self.edits += 1;
            self.changed();
        }
    }

    /// The control point tool's process (see [`POINT_PROCESSES`]).
    pub fn point_process(&self) -> u8 {
        self.point_process
    }

    pub fn set_point_process(&mut self, process: u8) {
        if usize::from(process) < POINT_PROCESSES.len() && process != self.point_process {
            self.point_process = process;
            self.mark_changed();
        }
    }

    /// The control point tool is in hand (its line shows under the pointer) or not.
    pub fn set_point_tool(&mut self, on: bool) {
        if self.point_tool != on {
            self.point_tool = on;
            self.point_hover = None;
            self.mark_changed();
        }
    }

    /// The line of the chosen vector layer within reach of canvas point `p` (`reach` canvas
    /// pixels).
    fn point_line_at(&self, p: Vec2, reach: f32) -> Option<(LayerId, usize)> {
        let l = self.document.layer(self.layer).filter(|l| l.kind == LayerKind::Vector && l.visible)?;
        vector::line_at(&l.strokes, p.x, p.y, reach).map(|i| (l.id, i))
    }

    fn point_reach(&self) -> (f32, f32) {
        let screen = self.handle_reach();
        (screen, screen / self.zoom().max(1e-3))
    }

    /// The line the pointer hovers near changed (or not): what shows is drawn again when it did.
    pub(super) fn point_hover_moved(&mut self) {
        if !self.point_tool {
            return;
        }
        let (_, reach) = self.point_reach();
        let now = self.hover.and_then(|p| self.point_line_at(p, reach)).map(|(_, i)| i);
        let dragging = self.point_drag.as_ref().map(|d| d.line);
        let now = dragging.or(now);
        if now != self.point_hover {
            self.point_hover = now;
            self.mark_changed();
        }
    }

    /// The hovered (or dragged) line's path and control points on the screen.
    pub fn point_frame(&self) -> Option<PointFrame> {
        if !self.point_tool {
            return None;
        }
        let i = self.point_hover?;
        let l = self.document.layer(self.layer).filter(|l| l.kind == LayerKind::Vector)?;
        let s = l.strokes.get(i)?;
        let m = self.to_screen();
        let at = |x: f32, y: f32| m.apply(Vec2::new(x, y));
        let path = s.path.iter().map(|p| at(p.x, p.y)).collect();
        let points = s.controls().into_iter().filter_map(|c| s.path.get(c)).map(|p| at(p.x, p.y)).collect();
        let corners = (0..s.controls().len()).map(|k| s.corner_at(k)).collect();
        Some(PointFrame { path, points, corners })
    }

    /// The control point of `line` nearest screen point `at` within reach.
    fn point_nearest(&self, s: &VectorStroke, at: Vec2) -> Option<usize> {
        let (reach, _) = self.point_reach();
        let m = self.to_screen();
        s.controls()
            .into_iter()
            .enumerate()
            .filter_map(|(k, c)| s.path.get(c).map(|p| (k, m.apply(Vec2::new(p.x, p.y)).distance(at))))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }

    /// A press with the control point tool at screen point `at`; true when it took it.
    pub fn point_press(&mut self, at: Vec2) -> bool {
        self.end_stroke();
        self.point_drag = None;
        let Some(p) = self.screen_to_canvas(at) else { return false };
        let (_, reach) = self.point_reach();
        let Some((layer, line)) = self.point_line_at(p, reach) else { return false };
        let Some(s) = self.document.layer(layer).and_then(|l| l.strokes.get(line)).cloned() else { return false };
        if self.document.layer(layer).is_some_and(|l| l.fixed()) {
            return false;
        }
        let before = self.snapshot();
        let process = self.point_process;
        let changed: Option<Vec<VectorStroke>> = match process {
            // adds a point where the line passes nearest
            1 => s.with_control_added(p.x, p.y).map(|(l, _)| vec![l]),
            2 => self.point_nearest(&s, at).and_then(|k| s.with_control_removed(k)).map(|l| vec![l]),
            // a corner made smooth, or back (the ends stay corners)
            3 => self.point_nearest(&s, at).map(|k| s.with_corner_switched(k)).filter(|l| *l != *s).map(|l| vec![l]),
            6 => self.point_nearest(&s, at).and_then(|k| s.split_at(k)).map(|(a, b)| vec![a, b]),
            // the drags: a point to move, widen or fade
            0 | 4 | 5 => {
                let Some(k) = self.point_nearest(&s, at) else { return false };
                self.point_drag = Some(PointDrag { layer, line, k, process, from: at, original: s, before });
                self.point_hover = Some(line);
                return true;
            }
            _ => None,
        };
        let Some(lines) = changed else { return false };
        if let Some(l) = self.document.layer_mut(layer)
            && line < l.strokes.len()
        {
            l.strokes.splice(line..=line, lines.into_iter().map(Arc::new));
        }
        self.document.redraw(layer);
        self.history.record(before, POINT_STEP.to_owned());
        self.edits += 1;
        self.changed();
        true
    }

    /// The control point tool's drag goes on to screen point `at`.
    pub fn point_to(&mut self, at: Vec2) {
        let Some(d) = self.point_drag.as_ref() else { return };
        let (layer, line) = (d.layer, d.line);
        let changed = match d.process {
            0 => {
                let (Some(a), Some(b)) = (self.screen_to_canvas(d.from), self.screen_to_canvas(at)) else { return };
                d.original.with_control_moved(d.k, b.x - a.x, b.y - a.y)
            }
            process => {
                // across the screen: right widens or strengthens, left narrows or fades, by a
                // share added for each 60 units (measured)
                let share = (at.x - d.from.x) / (POINT_DRAG_SCALE * self.viewport.density.max(0.1));
                if process == 4 {
                    d.original.with_width_added(d.k, share)
                } else {
                    d.original.with_opacity_added(d.k, share)
                }
            }
        };
        if let Some(slot) = self.document.layer_mut(layer).and_then(|l| l.strokes.get_mut(line)) {
            *slot = Arc::new(changed);
        }
        self.document.redraw(layer);
        self.changed();
    }

    /// The control point tool's drag ends: one step when it changed the line.
    pub fn point_release(&mut self) {
        let Some(d) = self.point_drag.take() else { return };
        if d.before.document != self.document {
            self.history.record(d.before, POINT_STEP.to_owned());
            self.edits += 1;
            self.changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::PenState;
    use craftstudiopaint_engine::document::Document;
    use craftstudiopaint_engine::stroke::PathPoint;

    /// A straight vector line from (300, 600) to (1300, 600) with its ends only for control points
    /// (a figure's straight line, as measured).
    fn straight() -> VectorStroke {
        let mut path = Vec::new();
        for i in 0..=1000 {
            path.push(PathPoint {
                x: 300.0 + i as f32,
                y: 600.0,
                pressure: 1.0,
                tilt: 1.0,
                azimuth: 0.0,
                twist: 0.0,
                time: f64::from(i) * 0.001,
                speed: 100.0,
                scale: 1.0,
                opacity: 1.0,
            });
        }
        let set = craftstudiopaint_engine::tools::ToolSet::defaults();
        VectorStroke {
            path,
            pins: Vec::new(),
            corners: Vec::new(),
            fitted: false,
            settings: std::sync::Arc::new(set.tools[0].groups[0].sub_tools[0].settings.clone()),
            colour: craftstudiopaint_engine::colour::Rgba::BLACK,
            sub: craftstudiopaint_engine::colour::Rgba::WHITE,
            zoom: 1.0,
            seed: 1,
            curve: Default::default(),
            held: None,
        }
    }

    #[test]
    fn an_added_point_is_a_corner_and_switched_it_bends_the_line() {
        let s = straight();
        let (s, k) = s.with_control_added(800.4, 600.0).expect("added");
        let idx = s.controls()[k];
        let num = |l: &VectorStroke| l.controls().iter().position(|c| *c == idx).expect("still a point");
        // added by hand: a corner (a square, as the ends); the drawn ones are smooth
        assert!(s.corner_at(k) && s.corner_at(0) && !s.corner_at(k + 3));
        // moved up 30, then made smooth: the line bends through it; back: a corner again
        let moved = s.with_control_moved(k, 0.0, -30.0);
        let smooth = moved.with_corner_switched(num(&moved));
        assert!(!smooth.corner_at(num(&smooth)) && smooth != moved);
        let back = smooth.with_corner_switched(num(&smooth));
        assert!(back.corner_at(num(&back)) && back != smooth);
        // the ends can't be switched
        assert_eq!(s.with_corner_switched(0), s);
    }

    #[test]
    fn width_drags_add_up_and_fall_off_straight_to_the_neighbours() {
        // measured: 50 px right ×1.55, 100 px ×2.1; a drag back takes off what was added
        let (s, k) = straight().with_control_added(800.4, 600.0).expect("added");
        let at = |l: &VectorStroke, x: f32| {
            l.path.iter().min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs())).map_or(f32::NAN, |p| p.scale)
        };
        let wide = s.with_width_added(k, 50.0 * 0.011);
        assert!((at(&wide, 800.4) - 1.55).abs() < 1e-3);
        assert!((at(&wide, 900.0) - 1.0).abs() < 1e-3, "only to the neighbours");
        assert!(
            (s.with_width_added(k, 100.0 * 0.011).path.iter().map(|p| p.scale).fold(0.0, f32::max) - 2.1).abs() < 1e-3
        );
        let back = wide.with_width_added(k, -50.0 * 0.011);
        assert!((at(&back, 800.4) - 1.0).abs() < 1e-3);
        let narrow = back.with_width_added(k, -50.0 * 0.011);
        assert!((at(&narrow, 800.4) - 0.45).abs() < 1e-3);
    }

    fn editor_with_line() -> (Editor, LayerId) {
        let mut e = Editor::new(Document::new(200, 200, 72));
        e.set_viewport(crate::editor::Viewport { width: 200.0, height: 200.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        e.add_vector_layer();
        e.select_tool_named("Pen");
        let m = e.to_screen();
        let (a, b) = (m.apply(Vec2::new(20.0, 100.0)), m.apply(Vec2::new(180.0, 100.0)));
        let pen = |t: f64| PenState::new(1.0, t);
        e.stroke_begin_as(a, pen(0.0), false);
        for k in 1..=40 {
            e.stroke_to(a.lerp(b, k as f32 / 40.0), pen(f64::from(k) * 0.01));
        }
        e.stroke_end();
        e.set_point_tool(true);
        let id = e.layer();
        (e, id)
    }

    fn line(e: &Editor, id: LayerId, i: usize) -> VectorStroke {
        (*e.document().layer(id).unwrap().strokes[i]).clone()
    }

    #[test]
    fn the_line_under_the_pointer_shows_its_points() {
        let (mut e, _) = editor_with_line();
        let m = e.to_screen();
        e.hover_at(Some(m.apply(Vec2::new(100.0, 160.0))));
        assert!(e.point_frame().is_none());
        e.hover_at(Some(m.apply(Vec2::new(100.0, 102.0))));
        let f = e.point_frame().unwrap();
        assert!(f.points.len() > 4 && f.path.len() > f.points.len());
        // another tool in hand: nothing shows
        e.set_point_tool(false);
        assert!(e.point_frame().is_none());
    }

    #[test]
    fn each_process_changes_the_line_as_one_step() {
        let (mut e, id) = editor_with_line();
        let m = e.to_screen();
        let n = line(&e, id, 0).controls().len();
        // the default process adds a point
        assert_eq!(e.point_process(), POINT_PROCESS_DEFAULT);
        let steps = e.history_done();
        assert!(e.point_press(m.apply(Vec2::new(101.3, 100.5))));
        assert_eq!(line(&e, id, 0).controls().len(), n + 1);
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(POINT_STEP));
        // a point dragged moves
        e.set_point_process(0);
        let s = line(&e, id, 0);
        let end = s.path[s.path.len() - 1];
        let at = m.apply(Vec2::new(end.x, end.y));
        assert!(e.point_press(at));
        e.point_to(at + Vec2::new(0.0, 30.0));
        e.point_release();
        let s = line(&e, id, 0);
        assert!((s.path[s.path.len() - 1].y - 130.0).abs() < 1.0);
        assert_eq!(e.history_done(), steps + 2);
        // deleted: one point fewer
        e.set_point_process(2);
        let before = line(&e, id, 0).controls().len();
        assert!(e.point_press(m.apply(Vec2::new(60.0, 100.0))));
        assert_eq!(line(&e, id, 0).controls().len(), before - 1);
        // widened by a drag to the right, faded by one to the left
        e.set_point_process(4);
        let at = m.apply(Vec2::new(40.0, 100.0));
        assert!(e.point_press(at));
        e.point_to(at + Vec2::new(POINT_DRAG_SCALE, 0.0));
        e.point_release();
        assert!(line(&e, id, 0).path.iter().any(|p| (p.scale - 2.0).abs() < 1e-3));
        // measured: a drag back the other way takes off what the first added
        assert!(e.point_press(at));
        e.point_to(at - Vec2::new(POINT_DRAG_SCALE / 2.0, 0.0));
        e.point_release();
        assert!(line(&e, id, 0).path.iter().any(|p| (p.scale - 1.5).abs() < 1e-3));
        e.set_point_process(5);
        assert!(e.point_press(at));
        e.point_to(at - Vec2::new(POINT_DRAG_SCALE / 2.0, 0.0));
        e.point_release();
        assert!(line(&e, id, 0).path.iter().any(|p| (p.opacity - 0.5).abs() < 1e-3));
        // split: two lines
        e.set_point_process(6);
        assert!(e.point_press(m.apply(Vec2::new(150.0, 100.0))));
        assert_eq!(e.document().layer(id).unwrap().strokes.len(), 2);
        assert_eq!(e.history_done(), steps + 7);
        // a press off the line does nothing
        assert!(!e.point_press(m.apply(Vec2::new(100.0, 170.0))));
        assert!(e.undo() && e.document().layer(id).unwrap().strokes.len() == 1);
    }

    /// A line along `pts` (canvas pixels), a path sample a pixel apart.
    fn line_along(pts: &[(f32, f32)]) -> Arc<VectorStroke> {
        let mut s = straight();
        let p0 = s.path[0];
        s.path = pts.iter().map(|&(x, y)| PathPoint { x, y, ..p0 }).collect();
        Arc::new(s)
    }

    /// `line` of no curve kind: a Pinch grab on it stays where it is pressed (away from its ends
    /// and corners), so the pull's shape shows as it is.
    fn plain(line: Arc<VectorStroke>) -> Arc<VectorStroke> {
        Arc::new(VectorStroke { curve: vector::CurveKind::Plain, ..(*line).clone() })
    }

    /// [`editor_with`] the Pinch tool in hand and `lines` of no curve kind (see [`plain`]).
    fn pinch_with(lines: Vec<Arc<VectorStroke>>) -> (Editor, LayerId) {
        editor_with(lines.into_iter().map(plain).collect(), PINCH_SUB)
    }

    /// A 200 × 200 canvas at 100 % with a vector layer holding `lines`, the correct line sub tool
    /// `sub` in hand.
    fn editor_with(lines: Vec<Arc<VectorStroke>>, sub: u8) -> (Editor, LayerId) {
        let mut e = Editor::new(Document::new(200, 200, 72));
        e.set_viewport(crate::editor::Viewport { width: 200.0, height: 200.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        e.add_vector_layer();
        let id = e.layer();
        e.document.layer_mut(id).unwrap().strokes = lines;
        e.set_correct_tool(Some(sub));
        (e, id)
    }

    #[test]
    fn simplify_vector_line_merges_the_touched_part_of_a_line_as_one_step() {
        // a 160 px line with a 2 px wobble every 20 px
        let pts: Vec<(f32, f32)> =
            (20..=180).map(|x| (x as f32, 100.0 + (x as f32 * std::f32::consts::PI / 10.0).sin())).collect();
        let (mut e, id) = editor_with(vec![line_along(&pts)], SIMPLIFY_SUB);
        assert_eq!(e.line_fix(SIMPLIFY_SUB), LineFix::SIMPLIFY);
        let n = line(&e, id, 0).controls().len();
        let m = e.to_screen();
        // a drag over its left half only (the tool 50 px across)
        let steps = e.history_done();
        assert!(e.fix_press(m.apply(Vec2::new(30.0, 100.0))));
        e.fix_to(m.apply(Vec2::new(60.0, 100.0)));
        e.fix_release();
        let s = line(&e, id, 0);
        assert!(s.controls().len() < n, "{} of {n}", s.controls().len());
        let right = |l: &VectorStroke| l.controls().into_iter().filter(|i| *i > 110).collect::<Vec<_>>();
        assert_eq!(right(&s), right(&line_along(&pts)));
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(SIMPLIFY_STEP));
        // Process whole line: a click anywhere works on all of it
        let mut whole = e.line_fix(SIMPLIFY_SUB);
        whole.whole_line = true;
        e.set_line_fix(SIMPLIFY_SUB, whole);
        assert!(e.undo());
        assert!(e.fix_press(m.apply(Vec2::new(30.0, 100.0))));
        e.fix_release();
        assert!(line(&e, id, 0).controls().len() <= 5, "{:?}", line(&e, id, 0).controls());
        // nothing touched: no step
        let steps = e.history_done();
        assert!(e.fix_press(m.apply(Vec2::new(100.0, 190.0))));
        e.fix_release();
        assert_eq!(e.history_done(), steps);
        // the control point tool in hand again: presses don't simplify
        e.set_correct_tool(Some(0));
        assert!(!e.fix_press(m.apply(Vec2::new(30.0, 100.0))));
    }

    #[test]
    fn simplify_vector_line_changes_the_kind_when_its_setting_names_one() {
        let pts: Vec<(f32, f32)> =
            (20..=180).map(|x| (x as f32, 100.0 + (x as f32 * std::f32::consts::PI / 10.0).sin())).collect();
        let (mut e, id) = editor_with(vec![line_along(&pts)], SIMPLIFY_SUB);
        let m = e.to_screen();
        // the stock tool has no change of kind: the line keeps its kind
        assert_eq!(e.line_fix(SIMPLIFY_SUB).change_kind, None);
        let before = line(&e, id, 0).curve;
        assert!(e.fix_press(m.apply(Vec2::new(30.0, 100.0))));
        e.fix_release();
        assert_eq!(line(&e, id, 0).curve, before);
        // with it set, the touched line becomes that kind in the same one step
        assert!(e.undo());
        let mut fix = e.line_fix(SIMPLIFY_SUB);
        fix.change_kind = Some(vector::CurveKind::Cubic);
        e.set_line_fix(SIMPLIFY_SUB, fix);
        let steps = e.history_done();
        assert!(e.fix_press(m.apply(Vec2::new(30.0, 100.0))));
        e.fix_release();
        assert_eq!(line(&e, id, 0).curve, vector::CurveKind::Cubic);
        assert_eq!(e.history_done(), steps + 1);
        // a kind of its own on a line with nothing to merge still changes it
        assert!(e.undo());
        fix.change_kind = Some(vector::CurveKind::Polyline);
        e.set_line_fix(SIMPLIFY_SUB, fix);
        assert!(e.fix_press(m.apply(Vec2::new(30.0, 100.0))));
        e.fix_release();
        assert_eq!(line(&e, id, 0).curve, vector::CurveKind::Polyline);
    }

    #[test]
    fn connect_vector_lines_joins_the_ends_dragged_over() {
        let a = line_along(&(20..=90).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let b = line_along(&(98..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let c = line_along(&(20..=180).map(|x| (x as f32, 150.0)).collect::<Vec<_>>());
        let (mut e, id) = editor_with(vec![a, b, c], CONNECT_SUB);
        assert_eq!(e.line_fix(CONNECT_SUB), LineFix::CONNECT);
        let m = e.to_screen();
        // a drag over the 8 px gap: one line from 20 to 180; the line below stays
        assert!(e.fix_press(m.apply(Vec2::new(94.0, 95.0))));
        e.fix_to(m.apply(Vec2::new(94.0, 105.0)));
        e.fix_release();
        let lines = &e.document().layer(id).unwrap().strokes;
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].path[0].x, lines[0].path.last().unwrap().x), (20.0, 180.0));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(CONNECT_STEP));
        // with Connect lines at 5 px, the 8 px gap stays open
        assert!(e.undo());
        let mut near = e.line_fix(CONNECT_SUB);
        near.connect_level = 5;
        e.set_line_fix(CONNECT_SUB, near);
        assert!(e.fix_press(m.apply(Vec2::new(94.0, 95.0))));
        e.fix_release();
        assert_eq!(e.document().layer(id).unwrap().strokes.len(), 3);
    }

    #[test]
    fn the_line_tools_rows_follow_their_settings() {
        use crate::panels::{correct_item, correct_rows, set_check, set_property};
        let (mut e, _) = editor_with(Vec::new(), SIMPLIFY_SUB);
        let labels = |e: &Editor, sub| correct_rows(e, sub).into_iter().map(|r| r.label).collect::<Vec<_>>();
        assert_eq!(
            labels(&e, SIMPLIFY_SUB),
            ["Simplify", "Smooth corner", "Process whole line", "Delete short lines", "Brush size"]
        );
        assert_eq!(
            labels(&e, CONNECT_SUB),
            [
                "Simplify",
                "Smooth corner",
                "Process whole line",
                "Connect lines",
                "Connect lines with different properties",
                "Brush size"
            ]
        );
        assert!(set_property(&mut e, correct_item::SIMPLIFY, 25.0));
        assert_eq!(e.line_fix(SIMPLIFY_SUB).level, 25);
        // unticked, its slider can't be set
        assert!(set_check(&mut e, correct_item::SIMPLIFY, false));
        assert!(!e.line_fix(SIMPLIFY_SUB).simplify && !set_property(&mut e, correct_item::SIMPLIFY, 30.0));
        assert!(set_property(&mut e, correct_item::SIZE, 80.0));
        assert_eq!(e.line_fix(SIMPLIFY_SUB).size, 80.0);
        // the Connect tool's settings are its own
        assert_eq!(e.line_fix(CONNECT_SUB), LineFix::CONNECT);
        // the Pinch tool's rows and settings
        assert_eq!(
            labels(&e, PINCH_SUB),
            [
                "",
                "Pinch level",
                "Pressure",
                "Area",
                "Add control points",
                "Edit all layers",
                "Connect line",
                "Snap to symmetry ruler"
            ]
        );
        // as stored: the level under the pen's pressure, the symmetry ruler followed
        assert_eq!(e.pinch(), Pinch::DEFAULT);
        assert!(e.pinch().pressure && e.pinch().symmetry);
        // its rows are set only with it in hand
        assert!(!set_property(&mut e, correct_item::PINCH_LEVEL, 50.0));
        e.set_correct_tool(Some(PINCH_SUB));
        assert!(set_property(&mut e, correct_item::PINCH_LEVEL, 500.0));
        assert!(set_property(&mut e, correct_item::PINCH_ADD, 1.0));
        assert!(set_property(&mut e, correct_item::PINCH_SYMMETRY, 0.0));
        assert_eq!((e.pinch().level, e.pinch().add_points, e.pinch().area), (100, true, 30.0));
        assert!(!e.pinch().symmetry && e.pinch().all_layers);
    }

    #[test]
    fn pinch_vector_line_follows_the_symmetry_ruler() {
        // lines along y = 100 and y = 200, a symmetry ruler along y = 150 mirroring across it
        let row = |y: f32| line_along(&(20..=180).map(|x| (x as f32, y)).collect::<Vec<_>>());
        let (mut e, id) = pinch_with(vec![row(100.0), row(200.0)]);
        let ruler = Ruler::Symmetry { a: Vec2::new(0.0, 150.0), b: Vec2::new(200.0, 150.0), lines: 2, mirror: true };
        e.document.layer_mut(id).unwrap().rulers.push(ruler);
        let m = e.to_screen();
        let y = |s: &VectorStroke, x: f32| s.path.iter().find(|p| (p.x - x).abs() < 1e-3).map_or(f32::NAN, |p| p.y);
        let (top, bottom) = (line(&e, id, 0), line(&e, id, 1));
        // the upper line pulled 20 px down: the lower one is pulled 20 px up, one step
        let steps = e.history_done();
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 110.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 130.0)), 1.0);
        e.pinch_release(None);
        let (a, b) = (line(&e, id, 0), line(&e, id, 1));
        assert!((y(&a, 100.0) - 120.0).abs() < 1e-3, "{}", y(&a, 100.0));
        assert!((y(&b, 100.0) - 180.0).abs() < 1e-3, "{}", y(&b, 100.0));
        assert!((y(&b, 20.0) - 200.0).abs() < 1e-3 && (y(&b, 80.0) - 190.0).abs() < 1e-3);
        assert_eq!(e.history_done(), steps + 1);
        assert!(e.undo());
        assert_eq!((line(&e, id, 0), line(&e, id, 1)), (top, bottom.clone()));
        // with the option off only the grabbed line moves
        e.set_pinch(Pinch { symmetry: false, ..Pinch::DEFAULT });
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 110.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 130.0)), 1.0);
        e.pinch_release(None);
        assert!((y(&line(&e, id, 0), 100.0) - 120.0).abs() < 1e-3 && line(&e, id, 1) == bottom);
    }

    #[test]
    fn pinch_moves_a_straight_piece_whole_snaps_near_its_ends_and_keeps_to_eight_ways_with_shift() {
        // a line of straight pieces from (20, 100) to (180, 100), its ends its control points
        let pts: Vec<(f32, f32)> = (20..=180).map(|x| (x as f32, 100.0)).collect();
        let straight =
            Arc::new(VectorStroke { curve: vector::CurveKind::Polyline, fitted: true, ..(*line_along(&pts)).clone() });
        let (mut e, id) = editor_with(vec![straight], PINCH_SUB);
        e.set_pinch(Pinch { fix_end: vector::FREE_BOTH_ENDS, pressure: false, ..Pinch::DEFAULT });
        let m = e.to_screen();
        let y_at =
            |e: &Editor, x: f32| line(e, id, 0).path.iter().find(|p| (p.x - x).abs() < 1e-3).map_or(f32::NAN, |p| p.y);
        // grabbed in its middle: the piece (the whole line) moves with the pen
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 105.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 125.0)), 1.0);
        e.pinch_release(None);
        assert!(line(&e, id, 0).path.iter().all(|p| (p.y - 120.0).abs() < 1e-3));
        assert!(e.undo());
        // grabbed 5 px from its start (under 6 px on the screen): the start pulled, the line
        // straight from there to its end out of reach
        assert!(e.pinch_press(m.apply(Vec2::new(25.0, 100.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(25.0, 120.0)), 1.0);
        e.pinch_release(None);
        let (a, b, c) = (line(&e, id, 0).path[0], y_at(&e, 100.0), line(&e, id, 0).path[160]);
        assert!(
            (a.y - 120.0).abs() < 1e-3 && (b - 110.0).abs() < 1e-3 && (c.y - 100.0).abs() < 1e-3,
            "{a:?} {b} {c:?}"
        );
        assert!(e.undo());
        // at 200 % the 6 px on the screen are 3 on the canvas: grabbed 5 px in, it moves whole
        e.zoom_to(2.0, m.apply(Vec2::new(25.0, 100.0)));
        let m2 = e.to_screen();
        assert!((e.screen_px() - 0.5).abs() < 1e-6);
        assert!(e.pinch_press(m2.apply(Vec2::new(25.0, 100.0)), 1.0));
        e.pinch_to(m2.apply(Vec2::new(25.0, 110.0)), 1.0);
        e.pinch_release(None);
        assert!(line(&e, id, 0).path.iter().all(|p| (p.y - 110.0).abs() < 1e-3));
        assert!(e.undo());
        e.zoom_to(1.0, m2.apply(Vec2::new(25.0, 100.0)));
        // with Shift held the pen keeps to the eight ways from the press: 10 across and 20 down
        // (63 degrees) goes down the diagonal, 15 each way
        let m = e.to_screen();
        e.set_held(true, false);
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 100.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(110.0, 120.0)), 1.0);
        e.pinch_release(Some((m.apply(Vec2::new(110.0, 120.0)), 1.0)));
        let s = line(&e, id, 0);
        assert!(s.path.iter().all(|p| (p.y - 115.0).abs() < 1e-3), "{:?}", s.path[80]);
        assert!((s.path[0].x - 35.0).abs() < 1e-3);
        e.set_held(false, false);
        // the eight ways: across, down, and the diagonals at half |dx| + |dy| each way
        let o = Vec2::new(0.0, 0.0);
        let way = |x: f32, y: f32| {
            let p = eight_ways(o, Vec2::new(x, y));
            (p.x, p.y)
        };
        assert_eq!((way(10.0, 4.0), way(-10.0, 4.0), way(0.0, -7.0)), ((10.0, 0.0), (-10.0, 0.0), (0.0, -7.0)));
        assert_eq!((way(3.0, 10.0), way(-3.0, -10.0)), ((0.0, 10.0), (0.0, -10.0)));
        assert_eq!((way(10.0, 6.0), way(-10.0, 6.0)), ((8.0, 8.0), (-8.0, 8.0)));
        assert_eq!((way(-10.0, -6.0), way(10.0, -6.0)), ((-8.0, -8.0), (8.0, -8.0)));
    }

    #[test]
    fn pinch_takes_shift_from_the_keys_held() {
        use crate::touch::{HeldKeys, Phase, PointerEvent, PointerKind, ToolMode, Touches};
        let pts: Vec<(f32, f32)> = (20..=180).map(|x| (x as f32, 100.0)).collect();
        let straight =
            Arc::new(VectorStroke { curve: vector::CurveKind::Polyline, fitted: true, ..(*line_along(&pts)).clone() });
        let (mut e, id) = editor_with(vec![straight], PINCH_SUB);
        e.set_pinch(Pinch { fix_end: vector::FREE_BOTH_ENDS, pressure: false, ..Pinch::DEFAULT });
        let mut t = Touches::default();
        t.mode = ToolMode::Correct(PINCH_SUB);
        t.keys = HeldKeys { shift: true, ..HeldKeys::default() };
        let m = e.to_screen();
        let ev = |phase: Phase, x: f32, y: f32, time: f64| {
            let p = m.apply(Vec2::new(x, y));
            PointerEvent::new(1, phase, PointerKind::Pen, p.x, p.y, 1.0, 0.0, time)
        };
        // Shift held: 10 across and 20 down from the press goes down the diagonal, 15 each way
        t.handle(&mut e, ev(Phase::Down, 100.0, 100.0, 0.0));
        t.handle(&mut e, ev(Phase::Move, 110.0, 120.0, 0.1));
        // already as the pen moves, not only where it lifts
        assert!(line(&e, id, 0).path.iter().all(|p| (p.y - 115.0).abs() < 1e-3));
        t.handle(&mut e, ev(Phase::Up, 110.0, 120.0, 0.2));
        let s = line(&e, id, 0);
        assert!(s.path.iter().all(|p| (p.y - 115.0).abs() < 1e-3) && (s.path[0].x - 35.0).abs() < 1e-3);
    }

    #[test]
    fn pinch_vector_line_pulls_a_stretch_of_the_line_as_one_step() {
        // a 160 px line along y = 100, a sample a pixel apart, and one on a second vector layer
        let row = |y: f32| line_along(&(20..=180).map(|x| (x as f32, y)).collect::<Vec<_>>());
        let (mut e, id) = pinch_with(vec![row(100.0)]);
        let m = e.to_screen();
        let original = line(&e, id, 0);
        // a press 10 px off the line grabs it (30 px across); dragged 20 px down
        let steps = e.history_done();
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 110.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 130.0)), 1.0);
        e.pinch_release(None);
        let s = line(&e, id, 0);
        let y = |s: &VectorStroke, x: f32| s.path.iter().find(|p| (p.x - x).abs() < 1e-3).map_or(f32::NAN, |p| p.y);
        let at = |s: &VectorStroke, x: f32, want: f32| (y(s, x) - want).abs() < 1e-3;
        // level 10 reaches 40 px either way at 100 %: the middle follows, the ends stay
        assert!(at(&s, 100.0, 120.0), "{}", y(&s, 100.0));
        assert!([20.0, 180.0, 60.0, 140.0].iter().all(|x| at(&s, *x, 100.0)));
        assert!(at(&s, 80.0, 110.0) && at(&s, 120.0, 110.0));
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(PINCH_STEP));
        // undone, the line is as it was
        assert!(e.undo());
        assert_eq!(line(&e, id, 0), original);
        // a press away from every line grabs nothing and makes no step
        assert!(!e.pinch_press(m.apply(Vec2::new(100.0, 150.0)), 1.0));
        // with the level under the pen's pressure, a light pen pulls a shorter stretch: the
        // pressure as the pen goes, not the press's
        e.set_pinch(Pinch { pressure: true, ..Pinch::DEFAULT });
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 100.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 120.0)), 0.5);
        e.pinch_release(None);
        assert!(at(&line(&e, id, 0), 75.0, 100.0) && at(&line(&e, id, 0), 90.0, 110.0));
        assert!(e.undo());
        // each move pulls by itself at its own pressure: pressed lightly, pulled 20 px hard (the
        // whole 40 px), then 10 px more lightly (10 px): the hard pull stays where the light one
        // does not reach
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 100.0)), 0.5));
        e.pinch_to(m.apply(Vec2::new(100.0, 120.0)), 1.0);
        assert!(at(&line(&e, id, 0), 80.0, 110.0) && at(&line(&e, id, 0), 70.0, 102.929));
        e.pinch_to(m.apply(Vec2::new(100.0, 130.0)), 0.25);
        e.pinch_release(None);
        let s = line(&e, id, 0);
        assert!(at(&s, 100.0, 130.0) && at(&s, 80.0, 110.0), "{} {}", y(&s, 100.0), y(&s, 80.0));
        assert!(at(&s, 95.0, 124.239), "{}", y(&s, 95.0));
        assert!(e.undo());
        // a move under a canvas pixel both ways is let pass; the lift pulls however short
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 100.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 100.75)), 1.0);
        assert!(at(&line(&e, id, 0), 100.0, 100.0));
        e.pinch_release(Some((m.apply(Vec2::new(100.0, 100.75)), 1.0)));
        assert!(at(&line(&e, id, 0), 100.0, 100.75), "{}", y(&line(&e, id, 0), 100.0));
        assert!(e.undo());
        // every layer: a line of another vector layer is grabbed too; off, only the chosen one's
        e.set_pinch(Pinch::DEFAULT);
        e.add_vector_layer();
        let other = e.layer();
        e.document.layer_mut(other).unwrap().strokes = vec![plain(row(50.0))];
        e.select_layer(id);
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 50.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 40.0)), 1.0);
        e.pinch_release(None);
        assert!(at(&line(&e, other, 0), 100.0, 40.0) && at(&line(&e, id, 0), 100.0, 100.0));
        e.set_pinch(Pinch { all_layers: false, ..Pinch::DEFAULT });
        assert!(!e.pinch_press(m.apply(Vec2::new(100.0, 40.0)), 1.0));
        // another correct line sub tool in hand: the drag is dropped
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 100.0)), 1.0));
        e.set_correct_tool(Some(SIMPLIFY_SUB));
        e.pinch_to(m.apply(Vec2::new(100.0, 140.0)), 1.0);
        assert!(at(&line(&e, id, 0), 100.0, 100.0));
    }

    #[test]
    fn adjust_line_width_changes_what_lies_under_the_brush_at_the_release_as_one_step() {
        use crate::panels::{correct_item, correct_rows, set_property};
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let size = row.settings.size_px();
        let (mut e, id) = editor_with(vec![row], WIDTH_SUB);
        let m = e.to_screen();
        let original = line(&e, id, 0);
        let w = |e: &Editor, x: f32| {
            line(e, id, 0).path.iter().find(|p| (p.x - x).abs() < 1e-3).map_or(f32::NAN, |p| p.scale * size)
        };
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        // as stored: Thicken by 1 px with a 40 px brush, tapering off over 70 px; dragged back and
        // forth over x = 100, nothing changes until the release, then the samples from 80 to
        // 122 px are thickened once
        assert_eq!(e.line_width(), LineWidth::DEFAULT);
        let steps = e.history_done();
        assert!(e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        for x in [102.0, 100.0, 102.0] {
            e.width_to(m.apply(Vec2::new(x, 100.0)));
        }
        assert_eq!(line(&e, id, 0), original);
        e.width_release();
        assert!(near(w(&e, 100.0), size + 1.0) && near(w(&e, 80.0), size + 1.0), "{}", w(&e, 100.0));
        assert!(near(w(&e, 122.0), size + 1.0), "{}", w(&e, 122.0));
        // the tapers run to the line's ends (under 70 px away): half way, half the change
        assert!(near(w(&e, 50.0), size + 0.5) && near(w(&e, 151.0), size + 0.5), "{}", w(&e, 151.0));
        assert!(near(w(&e, 20.0), size) && near(w(&e, 180.0), size));
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(WIDTH_STEP));
        assert!(e.undo());
        assert_eq!(line(&e, id, 0), original);
        // Narrow (code 1) without the taper: a sample changes when a piece beside it touches the
        // brush's area, the pixels at least half under the 40 px brush (their middles within 20
        // px of the press: x 80 to 119), so 79 to 120; the others stay
        set_property(&mut e, correct_item::WIDTH_OPERATION, 1.0);
        set_property(&mut e, correct_item::WIDTH_ADD, 0.0);
        assert!(e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        e.width_release();
        assert!(near(w(&e, 100.0), size - 1.0) && near(w(&e, 60.0), size));
        assert!(near(w(&e, 120.0), size - 1.0) && near(w(&e, 79.0), size - 1.0), "{}", w(&e, 120.0));
        assert!(near(w(&e, 121.0), size) && near(w(&e, 78.0), size), "{}", w(&e, 121.0));
        assert!(e.undo());
        // Scale down (code 3) by 0.9, then Fix width (code 4) at 5 px over the whole line
        set_property(&mut e, correct_item::WIDTH_OPERATION, 3.0);
        assert!(e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        e.width_release();
        assert!(near(w(&e, 110.0), size * 0.9));
        assert!(e.undo());
        set_property(&mut e, correct_item::WIDTH_OPERATION, 4.0);
        set_property(&mut e, correct_item::WIDTH_WHOLE, 1.0);
        assert!(e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        e.width_release();
        assert!(near(w(&e, 20.0), 5.0) && near(w(&e, 180.0), 5.0));
        let labels: Vec<String> = correct_rows(&e, WIDTH_SUB).into_iter().map(|r| r.label).collect();
        assert_eq!(
            labels,
            [
                "",
                "Thicken",
                "Narrow",
                "At least 1 pixel",
                "Scale up width",
                "Scale down width",
                "Fix width",
                "Process whole line",
                "Add control point and correct",
                "Smoothening range",
                "Brush size"
            ]
        );
    }

    #[test]
    fn adjust_line_width_widens_a_balloons_outline_the_brush_reaches() {
        use crate::panels::{correct_item, set_property};
        use craftstudiopaint_engine::comic::{Balloon, BalloonShape};
        let (mut e, id) = editor_with(Vec::new(), WIDTH_SUB);
        let shape =
            BalloonShape::Box { from: Vec2::new(40.0, 40.0), to: Vec2::new(160.0, 120.0), round: 0.0, ellipse: true };
        if let Some(l) = e.document.layer_mut(id) {
            l.kind = LayerKind::Balloon;
            l.balloons = vec![Balloon::new(
                shape,
                3.0,
                craftstudiopaint_engine::colour::Rgba::BLACK,
                craftstudiopaint_engine::colour::Rgba::WHITE,
            )];
        }
        e.document.redraw(id);
        let m = e.to_screen();
        let width = |e: &Editor| e.document().layer(id).unwrap().balloons[0].line;
        // as stored, Thicken by 1 px: a press on its outline (the ellipse's left end) widens it
        let steps = e.history_done();
        assert!(e.width_press(m.apply(Vec2::new(40.0, 80.0))));
        e.width_release();
        assert_eq!((width(&e), e.history_done()), (4.0, steps + 1));
        // a press inside, 30 px off the outline, reaches nothing
        assert!(e.width_press(m.apply(Vec2::new(100.0, 80.0))));
        e.width_release();
        assert_eq!((width(&e), e.history_done()), (4.0, steps + 1));
        // Fix width at 5 px; Narrow never below a tenth of a pixel
        set_property(&mut e, correct_item::WIDTH_OPERATION, 4.0);
        assert!(e.width_press(m.apply(Vec2::new(160.0, 80.0))));
        e.width_release();
        assert_eq!(width(&e), 5.0);
        set_property(&mut e, correct_item::WIDTH_OPERATION, 1.0);
        set_property(&mut e, correct_item::WIDTH_NARROW, 9.0);
        assert!(e.width_press(m.apply(Vec2::new(160.0, 80.0))));
        e.width_release();
        assert_eq!(width(&e), BALLOON_LINE_LEAST);
    }

    #[test]
    fn adjust_line_width_amounts_are_canvas_pixels_at_any_zoom() {
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let size = row.settings.size_px();
        let (mut e, id) = editor_with(vec![row], WIDTH_SUB);
        e.zoom_to(2.0, Vec2::new(100.0, 100.0));
        let m = e.to_screen();
        assert!(e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        e.width_release();
        let w = line(&e, id, 0).path.iter().find(|p| (p.x - 100.0).abs() < 1e-3).map_or(f32::NAN, |p| p.scale * size);
        assert!((w - (size + 1.0)).abs() < 1e-3, "{w} against {}", size + 1.0);
    }

    /// A 200 × 200 canvas at 100 % whose raster layer holds a red line `rows` pixels tall from
    /// y = 100 down, x 20 to 180, the Adjust line width tool in hand.
    fn editor_with_pixels(rows: u32) -> (Editor, LayerId) {
        let mut e = Editor::new(Document::new(200, 200, 72));
        e.set_viewport(crate::editor::Viewport { width: 200.0, height: 200.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        let id = e.layer();
        let l = e.document.layer_mut(id).unwrap();
        for y in 100..100 + rows {
            for x in 20..=180 {
                l.pixels.set_pixel(x, y, [255, 0, 0, 255]);
            }
        }
        e.set_correct_tool(Some(WIDTH_SUB));
        (e, id)
    }

    #[test]
    fn adjust_line_width_moves_a_raster_lines_edges_under_the_brush_as_one_step() {
        use crate::panels::{correct_item, correct_rows, set_property};
        let (mut e, id) = editor_with_pixels(1);
        let m = e.to_screen();
        let px = |e: &Editor, x: u32, y: u32| e.document().layer(id).unwrap().pixels.pixel(x, y);
        let drawn = |e: &Editor, x: u32, y: u32| px(e, x, y)[3] > 0;
        // as stored: Thicken by 1 px, each edge a pixel out in the line's colour, at the release,
        // where the 40 px brush went (pixels whose middles are within 20 px of its path)
        let steps = e.history_done();
        assert!(e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        e.width_to(m.apply(Vec2::new(110.0, 100.0)));
        assert!(!drawn(&e, 100, 99));
        e.width_release();
        assert_eq!(px(&e, 100, 99), [255, 0, 0, 255]);
        assert!(drawn(&e, 100, 101) && !drawn(&e, 100, 98) && !drawn(&e, 100, 102));
        assert!(drawn(&e, 80, 99) && !drawn(&e, 79, 99) && drawn(&e, 129, 101) && !drawn(&e, 130, 101));
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(WIDTH_STEP));
        assert!(e.undo());
        assert!(!drawn(&e, 100, 99));
        // Thicken by 4 px: two pixels each side
        set_property(&mut e, correct_item::WIDTH_THICKEN, 4.0);
        assert!(e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        e.width_release();
        assert!(drawn(&e, 100, 98) && drawn(&e, 100, 102) && !drawn(&e, 100, 97) && !drawn(&e, 100, 103));
        // the scaling and fixing operations work on vector lines only; nor on a layer whose
        // transparency is locked
        set_property(&mut e, correct_item::WIDTH_OPERATION, 2.0);
        assert!(!e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        set_property(&mut e, correct_item::WIDTH_OPERATION, 0.0);
        e.document.layer_mut(id).unwrap().lock_alpha = true;
        assert!(!e.width_press(m.apply(Vec2::new(100.0, 100.0))));

        // Narrow by 2 px on a line 3 px tall: a pixel off each side under the brush only
        let (mut e, id) = editor_with_pixels(3);
        let px = |e: &Editor, x: u32, y: u32| e.document().layer(id).unwrap().pixels.pixel(x, y);
        let drawn = |e: &Editor, x: u32, y: u32| px(e, x, y)[3] > 0;
        set_property(&mut e, correct_item::WIDTH_OPERATION, 1.0);
        set_property(&mut e, correct_item::WIDTH_NARROW, 2.0);
        assert!(e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        e.width_release();
        assert!(!drawn(&e, 100, 100) && drawn(&e, 100, 101) && !drawn(&e, 100, 102));
        assert!(drawn(&e, 60, 100) && drawn(&e, 60, 102));
        assert!(e.undo());
        // by 4 px it goes, unless At least 1 pixel keeps its middle row
        set_property(&mut e, correct_item::WIDTH_NARROW, 4.0);
        assert!(e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        e.width_release();
        assert!(!drawn(&e, 100, 100) && !drawn(&e, 100, 101) && !drawn(&e, 100, 102));
        assert!(e.undo());
        let row =
            |e: &Editor| correct_rows(e, WIDTH_SUB).into_iter().find(|r| r.item == correct_item::WIDTH_AT_LEAST_ONE);
        assert!(row(&e).is_some_and(|r| r.control == crate::panels::Control::Toggle { on: false } && r.enabled));
        set_property(&mut e, correct_item::WIDTH_AT_LEAST_ONE, 1.0);
        assert!(e.line_width().at_least_one);
        assert!(e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        e.width_release();
        assert!(!drawn(&e, 100, 100) && drawn(&e, 100, 101) && !drawn(&e, 100, 102));
        assert_eq!(px(&e, 100, 101), [255, 0, 0, 255]);
        // the row is greyed unless Narrow is chosen
        set_property(&mut e, correct_item::WIDTH_OPERATION, 0.0);
        assert!(row(&e).is_some_and(|r| !r.enabled));
    }

    #[test]
    fn redraw_vector_line_redraws_where_the_stroke_runs_as_one_step() {
        use crate::panels::{correct_item, correct_rows, set_property};
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let (mut e, id) = editor_with(vec![row], REDRAW_SUB);
        let m = e.to_screen();
        let original = line(&e, id, 0);
        let at = |e: &Editor, i: usize| {
            let p = line(e, id, 0).path[i];
            ((p.x * 1e2).round() / 1e2, (p.y * 1e2).round() / 1e2)
        };
        // the pen every 2 px (moves of a pixel come back from the screen a hair short of one)
        let redraw = |e: &mut Editor, at: f32| {
            let took = e.redraw_press(m.apply(Vec2::new(60.0, at)), 0.0);
            for x in (62..=140).step_by(2) {
                e.redraw_to(m.apply(Vec2::new(x as f32, at)), 0.0);
            }
            e.redraw_release(Some(m.apply(Vec2::new(140.0, at))));
            took
        };
        assert_eq!(e.redraw(), Redraw::DEFAULT);
        // a press 25 px off the line picks nothing; 15 px off picks it
        let steps = e.history_done();
        assert!(!redraw(&mut e, 125.0));
        assert_eq!(e.history_done(), steps);
        assert!(redraw(&mut e, 115.0));
        // every sample kept; those the stroke passed over (after its first step) laid on it,
        // those before and after pulled toward it, the far ones less
        let now = line(&e, id, 0);
        assert_eq!(now.path.len(), original.path.len());
        assert!((43..=120).all(|i| at(&e, i) == ((20 + i) as f32, 115.0)), "{:?}", at(&e, 43));
        let y = |e: &Editor, i: usize| line(e, id, 0).path[i].y;
        for (i, want) in [(0, 113.353), (20, 114.516), (140, 110.534), (160, 107.492)] {
            assert!((y(&e, i) - want).abs() < 0.01, "{i}: {}", y(&e, i));
            assert!((at(&e, i).0 - (20 + i) as f32).abs() < 0.02);
        }
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(REDRAW_STEP));
        assert!(e.undo());
        assert_eq!(line(&e, id, 0), original);
        // moves of under a canvas pixel both ways are let pass, and the first move only noted:
        // no step until the pen has moved twice
        assert!(e.redraw_press(m.apply(Vec2::new(60.0, 115.0)), 0.0));
        e.redraw_to(m.apply(Vec2::new(61.0, 115.0)), 0.0);
        e.redraw_to(m.apply(Vec2::new(61.5, 115.9)), 0.0);
        e.redraw_to(m.apply(Vec2::new(61.9, 115.5)), 0.0);
        e.redraw_release(None);
        assert_eq!((line(&e, id, 0), e.history_done()), (original.clone(), steps));
        // ... the release takes a step where the pen lifts
        assert!(e.redraw_press(m.apply(Vec2::new(60.0, 115.0)), 0.0));
        e.redraw_to(m.apply(Vec2::new(61.0, 115.0)), 0.0);
        e.redraw_release(Some(m.apply(Vec2::new(62.0, 115.0))));
        assert_ne!(line(&e, id, 0), original);
        assert!(e.undo());
        // both ends held: a stroke along the line's start does nothing there
        set_property(&mut e, correct_item::REDRAW_FIX, 0.0);
        assert!(e.redraw_press(m.apply(Vec2::new(20.0, 100.0)), 0.0));
        for x in [10.0, 0.0, -10.0] {
            e.redraw_to(m.apply(Vec2::new(x, 110.0)), 0.0);
        }
        e.redraw_release(Some(m.apply(Vec2::new(-10.0, 110.0))));
        assert_eq!((line(&e, id, 0), e.history_done()), (original.clone(), steps));
        let labels: Vec<String> = correct_rows(&e, REDRAW_SUB).into_iter().map(|r| r.label).collect();
        assert_eq!(labels, ["", "All layers", "Connect line", "Simplify"]);
    }

    #[test]
    fn redraw_vector_line_simplifies_the_whole_line_at_the_release() {
        use crate::panels::{correct_item, set_check};
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let (mut e, id) = editor_with(vec![row], REDRAW_SUB);
        // at 400 % the blends' cap is 25 canvas px: the stroke ends at 80 px, nothing past 130 px
        // moves
        e.zoom_to(4.0, Vec2::new(100.0, 100.0));
        let m = e.to_screen();
        let original = line(&e, id, 0);
        set_check(&mut e, correct_item::REDRAW_SIMPLIFY, true);
        assert!(e.redraw_press(m.apply(Vec2::new(40.0, 103.0)), 0.0));
        for x in 41..=80 {
            e.redraw_to(m.apply(Vec2::new(x as f32, 103.0)), 0.0);
        }
        e.redraw_release(Some(m.apply(Vec2::new(80.0, 103.0))));
        let now = line(&e, id, 0);
        assert!(now.fitted);
        // the straight part the stroke never reached merged too
        let far = |s: &VectorStroke| s.controls().into_iter().filter(|i| s.path[*i].x > 131.0).count();
        assert!(far(&now) < far(&original), "{} of {}", far(&now), far(&original));
    }

    #[test]
    fn redraw_vector_line_takes_a_free_end_to_another_line_and_connects_lines_drawn_alike() {
        use crate::panels::{correct_item, correct_rows, set_property};
        // a line to x = 150 and another from x = 160; a stroke from 100 to 156 px takes the first
        // one's free end with it
        let a = line_along(&(20..=150).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let b = line_along(&(160..=190).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let (mut e, id) = editor_with(vec![a, b.clone()], REDRAW_SUB);
        let m = e.to_screen();
        let redraw = |e: &mut Editor| {
            assert!(e.redraw_press(m.apply(Vec2::new(100.0, 100.0)), 0.0));
            for x in 101..=156 {
                e.redraw_to(m.apply(Vec2::new(x as f32, 100.0)), 0.0);
            }
            e.redraw_release(Some(m.apply(Vec2::new(156.0, 100.0))));
        };
        let count = |e: &Editor| e.document().layer(id).map_or(0, |l| l.strokes.len());
        let end =
            |e: &Editor| line(e, id, 0).path.last().map(|p| ((p.x * 1e2).round() / 1e2, (p.y * 1e2).round() / 1e2));
        // as stored: not connecting, the end where the pen lifted
        redraw(&mut e);
        assert_eq!((count(&e), end(&e)), (2, Some((156.0, 100.0))));
        assert!(e.undo());
        // Connect line on: the end taken to the other line's start within 8 px, then the lines
        // joined into one from 20 to 190 px, one step
        let steps = e.history_done();
        set_property(&mut e, correct_item::REDRAW_CONNECT, 1.0);
        redraw(&mut e);
        assert_eq!(count(&e), 1);
        assert_eq!(line(&e, id, 0).path.iter().map(|p| p.x).fold(f32::MIN, f32::max), 190.0);
        assert_eq!(e.history_done(), steps + 1);
        assert!(e.undo());
        assert_eq!(count(&e), 2);
        // a line drawn in another colour: the end still taken there, the lines not joined
        let mut red = (*b).clone();
        red.colour = craftstudiopaint_engine::colour::Rgba::new(1.0, 0.0, 0.0, 1.0);
        e.document.layer_mut(id).unwrap().strokes[1] = Arc::new(red);
        redraw(&mut e);
        assert_eq!((count(&e), end(&e)), (2, Some((160.0, 100.0))));
        assert!(e.undo());
        // the other line 10 px away: too far
        e.document.layer_mut(id).unwrap().strokes[1] =
            line_along(&(166..=190).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        redraw(&mut e);
        assert_eq!((count(&e), end(&e)), (2, Some((156.0, 100.0))));
        assert!(e.undo());
        // ends 5 px apart already: a stroke short of the end joins them at the release, unless
        // both ends are held (Connect line greyed then)
        e.document.layer_mut(id).unwrap().strokes[1] =
            line_along(&(155..=190).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let short = |e: &mut Editor| {
            assert!(e.redraw_press(m.apply(Vec2::new(100.0, 103.0)), 0.0));
            for x in 101..=140 {
                e.redraw_to(m.apply(Vec2::new(x as f32, 103.0)), 0.0);
            }
            e.redraw_release(Some(m.apply(Vec2::new(140.0, 103.0))));
        };
        set_property(&mut e, correct_item::REDRAW_FIX, 0.0);
        let row = correct_rows(&e, REDRAW_SUB).into_iter().find(|r| r.item == correct_item::REDRAW_CONNECT);
        assert!(row.is_some_and(|r| !r.enabled && r.control == crate::panels::Control::Toggle { on: true }));
        short(&mut e);
        assert_eq!(count(&e), 2);
        assert!(e.undo());
        set_property(&mut e, correct_item::REDRAW_FIX, 1.0);
        short(&mut e);
        assert_eq!(count(&e), 1);
    }

    #[test]
    fn redraw_vector_line_width_lays_the_brush_size_times_the_pressure_as_one_step() {
        use crate::panels::{correct_item, correct_rows, set_property};
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let size = row.settings.size_px();
        let (mut e, id) = editor_with(vec![row], REDRAW_WIDTH_SUB);
        let m = e.to_screen();
        let original = line(&e, id, 0);
        let w = |e: &Editor, x: f32| {
            line(e, id, 0).path.iter().find(|p| (p.x - x).abs() < 1e-3).map_or(f32::NAN, |p| p.scale * size)
        };
        assert_eq!(e.redraw_width(), RedrawWidth::DEFAULT);
        // a press 25 px off picks nothing (20 px on screen at 100 %, twice the 10 px brush); 15 px
        // off picks the line
        let steps = e.history_done();
        assert!(!e.width_redraw_press(m.apply(Vec2::new(60.0, 125.0)), 0.5));
        assert!(e.width_redraw_press(m.apply(Vec2::new(60.0, 115.0)), 0.5));
        for x in 61..=100 {
            e.width_redraw_to(m.apply(Vec2::new(x as f32, 115.0)), 0.5);
        }
        // the width shows as the pen goes
        assert!((w(&e, 60.0) - 5.0).abs() < 1e-3 && (w(&e, 100.0) - 5.0).abs() < 1e-3);
        e.width_redraw_release();
        // half pressure with the 10 px brush: 5 px where the pen passed, the rest as it was
        assert!((w(&e, 80.0) - 5.0).abs() < 1e-3, "{}", w(&e, 80.0));
        assert!((w(&e, 120.0) - size).abs() < 1e-3 && (w(&e, 59.0) - size).abs() < 1e-3);
        // the stretch kept (59 to 101 px, a sample either side of the pen's) eased into the line
        // over a quarter of its 43 px: from 59 px to 69 px and back from 101 px to 90 px
        let eased = |from: f32, to: f32, k: f32| from + (to - from) * k;
        assert!((w(&e, 60.0) - eased(size, 5.0, 0.1)).abs() < 1e-3, "{}", w(&e, 60.0));
        assert!((w(&e, 100.0) - eased(5.0, size, 10.0 / 11.0)).abs() < 1e-3, "{}", w(&e, 100.0));
        assert!((w(&e, 69.0) - 5.0).abs() < 1e-3 && (w(&e, 90.0) - 5.0).abs() < 1e-3);
        assert_eq!(line(&e, id, 0).path.len(), original.path.len());
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(REDRAW_WIDTH_STEP));
        assert!(e.undo());
        assert_eq!(line(&e, id, 0), original);
        // its rows: the brush size and, under it, its pressure (stored on); off, the whole size
        set_property(&mut e, correct_item::REDRAW_WIDTH_SIZE, 30.0);
        assert_eq!(e.redraw_width().size, 30.0);
        let labels: Vec<String> = correct_rows(&e, REDRAW_WIDTH_SUB).into_iter().map(|r| r.label).collect();
        assert_eq!(labels, ["Brush size", "Pressure"]);
        assert!(set_property(&mut e, correct_item::REDRAW_WIDTH_PRESSURE, 0.0));
        assert_eq!(e.redraw_width(), RedrawWidth { size: 30.0, pressure: false });
        assert!(e.width_redraw_press(m.apply(Vec2::new(60.0, 100.0)), 0.5));
        for x in 61..=100 {
            e.width_redraw_to(m.apply(Vec2::new(x as f32, 100.0)), 0.5);
        }
        e.width_redraw_release();
        assert!((w(&e, 80.0) - 30.0).abs() < 1e-3, "{}", w(&e, 80.0));
    }

    #[test]
    fn redraw_vector_line_width_sets_widths_only_in_the_selection() {
        use craftstudiopaint_engine::selection::Selection;
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let size = row.settings.size_px();
        let (mut e, id) = editor_with(vec![row], REDRAW_WIDTH_SUB);
        let m = e.to_screen();
        // selected wholly left of 80 px, half from 80 to 89 px (not enough), not at all past
        let cover: Vec<u8> = (0..200 * 200)
            .map(|k| match k % 200 {
                0..=79 => 255,
                80..=89 => 128,
                _ => 0,
            })
            .collect();
        e.selection = super::super::ops::Selected::new(Selection::from_cover(200, 200, cover).unwrap());
        assert!(e.width_redraw_press(m.apply(Vec2::new(60.0, 100.0)), 0.5));
        for x in 61..=120 {
            e.width_redraw_to(m.apply(Vec2::new(x as f32, 100.0)), 0.5);
        }
        let w =
            |x: f32| line(&e, id, 0).path.iter().find(|p| (p.x - x).abs() < 1e-3).map_or(f32::NAN, |p| p.scale * size);
        assert!((w(70.0) - 5.0).abs() < 1e-3 && (w(79.0) - 5.0).abs() < 1e-3, "{} {}", w(70.0), w(79.0));
        assert!((w(85.0) - size).abs() < 1e-3 && (w(100.0) - size).abs() < 1e-3, "{} {}", w(85.0), w(100.0));
    }

    #[test]
    fn pinch_and_redraw_pick_lines_only_where_the_selection_holds_them() {
        use craftstudiopaint_engine::selection::Selection;
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let (mut e, id) = pinch_with(vec![row]);
        let m = e.to_screen();
        // selected wholly right of 120 px, half from 110 to 119 px (not enough)
        let cover: Vec<u8> = (0..200 * 200)
            .map(|k| match k % 200 {
                0..=109 => 0,
                110..=119 => 128,
                _ => 255,
            })
            .collect();
        e.selection = super::super::ops::Selected::new(Selection::from_cover(200, 200, cover).unwrap());
        assert!(!e.pinch_press(m.apply(Vec2::new(100.0, 105.0)), 1.0));
        assert!(!e.pinch_press(m.apply(Vec2::new(115.0, 105.0)), 1.0));
        assert!(!e.redraw_press(m.apply(Vec2::new(115.0, 105.0)), 0.0));
        assert!(e.pinch_press(m.apply(Vec2::new(125.0, 105.0)), 1.0));
        e.pinch_release(None);
        e.set_correct_tool(Some(REDRAW_SUB));
        assert!(e.redraw_press(m.apply(Vec2::new(125.0, 105.0)), 0.0));
        e.redraw_release(None);
        // of the picked layer's lines the press grabs, one whose grabbed place is not selected
        // stays: a short upright line ending left of the selection, 3 px from the press
        let upright = line_along(&(90..=108).map(|y| (108.0, y as f32)).collect::<Vec<_>>());
        e.document.layer_mut(id).unwrap().strokes.push(upright.clone());
        e.set_correct_tool(Some(PINCH_SUB));
        assert!(e.pinch_press(m.apply(Vec2::new(121.0, 108.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(121.0, 118.0)), 1.0);
        e.pinch_release(None);
        assert_eq!(line(&e, id, 1), *upright);
        let y = line(&e, id, 0).path.iter().find(|p| (p.x - 121.0).abs() < 1e-3).map_or(f32::NAN, |p| p.y);
        assert!((y - 110.0).abs() < 1e-3, "{y}");
    }

    #[test]
    fn redraw_vector_line_width_starts_from_the_width_the_press_lays() {
        use crate::touch::{Phase, PointerEvent, PointerKind, ToolMode, Touches};
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let size = row.settings.size_px();
        let (mut e, id) = editor_with(vec![row], REDRAW_WIDTH_SUB);
        // a brush twice the line's width: half pressure lays the line's own width
        e.set_redraw_width(RedrawWidth { size: 2.0 * size, pressure: true });
        let m = e.to_screen();
        let mut t = Touches::default();
        t.mode = ToolMode::Correct(REDRAW_WIDTH_SUB);
        let pen = |phase: Phase, x: f32, p: f32| {
            let q = m.apply(Vec2::new(x, 100.0));
            PointerEvent::new(1, phase, PointerKind::Pen, q.x, q.y, p, 0.0, 0.0)
        };
        // pressed hard, then light: the first width changes nothing, so the press's stays the
        // last and the widths go from it
        t.handle(&mut e, pen(Phase::Down, 60.0, 1.0));
        for x in 61..=64 {
            t.handle(&mut e, pen(Phase::Move, x as f32, 0.5));
        }
        let w =
            |x: f32| line(&e, id, 0).path.iter().find(|p| (p.x - x).abs() < 1e-3).map_or(f32::NAN, |p| p.scale * size);
        assert!((w(60.0) - 2.0 * size).abs() < 1e-3 && (w(62.0) - 1.5 * size).abs() < 1e-3, "{} {}", w(60.0), w(62.0));
    }

    #[test]
    fn pinch_vector_line_pulls_where_the_pen_lifts() {
        use crate::touch::{Phase, PointerEvent, PointerKind, ToolMode, Touches};
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let (mut e, id) = editor_with(vec![row], PINCH_SUB);
        let m = e.to_screen();
        let mut t = Touches::default();
        t.mode = ToolMode::Correct(PINCH_SUB);
        let pen = |phase: Phase, y: f32| {
            let q = m.apply(Vec2::new(100.0, y));
            PointerEvent::new(1, phase, PointerKind::Pen, q.x, q.y, 1.0, 0.0, 0.0)
        };
        t.handle(&mut e, pen(Phase::Down, 100.0));
        t.handle(&mut e, pen(Phase::Move, 100.5));
        let y = |e: &Editor| line(e, id, 0).path.iter().find(|p| (p.x - 100.0).abs() < 1e-3).map_or(f32::NAN, |p| p.y);
        // a move under a pixel is let pass; lifted there, the line follows
        assert!((y(&e) - 100.0).abs() < 1e-3);
        t.handle(&mut e, pen(Phase::Up, 100.5));
        assert!((y(&e) - 100.5).abs() < 1e-3, "{}", y(&e));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(PINCH_STEP));
    }

    #[test]
    fn redraw_vector_line_width_takes_no_step_where_the_pen_lifts() {
        use crate::touch::{Phase, PointerEvent, PointerKind, ToolMode, Touches};
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let size = row.settings.size_px();
        let (mut e, id) = editor_with(vec![row], REDRAW_WIDTH_SUB);
        let m = e.to_screen();
        let mut t = Touches::default();
        t.mode = ToolMode::Correct(REDRAW_WIDTH_SUB);
        let pen = |phase: Phase, x: f32, p: f32| {
            let q = m.apply(Vec2::new(x, 100.0));
            PointerEvent::new(1, phase, PointerKind::Pen, q.x, q.y, p, 0.0, 0.0)
        };
        t.handle(&mut e, pen(Phase::Down, 60.0, 0.5));
        for x in 61..=100 {
            t.handle(&mut e, pen(Phase::Move, x as f32, 0.5));
        }
        // lifted 40 px further on, hard: the stretch to there keeps its width
        t.handle(&mut e, pen(Phase::Up, 140.0, 1.0));
        let w =
            |x: f32| line(&e, id, 0).path.iter().find(|p| (p.x - x).abs() < 1e-3).map_or(f32::NAN, |p| p.scale * size);
        assert!((w(80.0) - 5.0).abs() < 1e-3 && (w(120.0) - size).abs() < 1e-3, "{} {}", w(80.0), w(120.0));
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(REDRAW_WIDTH_STEP));
    }

    #[test]
    fn pinch_vector_line_holds_the_ends_as_fix_end_says() {
        use crate::panels::{correct_item, set_property};
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let (mut e, id) = pinch_with(vec![row]);
        let m = e.to_screen();
        let y =
            |e: &Editor, x: f32| line(e, id, 0).path.iter().find(|p| (p.x - x).abs() < 1e-3).map_or(f32::NAN, |p| p.y);
        let pull = |e: &mut Editor| {
            assert!(e.pinch_press(m.apply(Vec2::new(30.0, 100.0)), 1.0));
            e.pinch_to(m.apply(Vec2::new(30.0, 120.0)), 1.0);
            e.pinch_release(None);
        };
        // as stored both ends are held: grabbed 10 px from the start (level 10: 40 px reach), the
        // start stays and the pull falls to it by plain cos
        assert_eq!(e.pinch().fix_end, vector::FIX_BOTH_ENDS);
        pull(&mut e);
        assert!((y(&e, 20.0) - 100.0).abs() < 1e-3 && (y(&e, 25.0) - 114.142).abs() < 1e-2, "{}", y(&e, 25.0));
        assert!(e.undo());
        // either end: the end farther from the grab held, the start follows (cos² of 10 px)
        for fix in [1.0, 2.0] {
            set_property(&mut e, correct_item::PINCH_FIX, fix);
            pull(&mut e);
            assert!((y(&e, 20.0) - 117.071).abs() < 1e-2, "{fix}: {}", y(&e, 20.0));
            assert!(e.undo());
        }
        assert_eq!(e.pinch().fix_end, vector::FREE_BOTH_ENDS);
    }

    #[test]
    fn pinch_vector_line_reaches_canvas_pixels_at_any_zoom() {
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let (mut e, id) = pinch_with(vec![row]);
        // at 200 % level 10 still reaches 40 canvas px: 20 px out, half the pull
        e.zoom_to(2.0, Vec2::new(100.0, 100.0));
        let m = e.to_screen();
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 100.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 120.0)), 1.0);
        e.pinch_release(None);
        let y = |x: f32| line(&e, id, 0).path.iter().find(|p| (p.x - x).abs() < 1e-3).map_or(f32::NAN, |p| p.y);
        assert!((y(100.0) - 120.0).abs() < 1e-3 && (y(80.0) - 110.0).abs() < 1e-3, "{}", y(80.0));
        assert!((y(65.0) - 100.0).abs() > 0.1 && (y(60.0) - 100.0).abs() < 1e-3);
    }

    #[test]
    fn pinch_vector_line_grabs_every_line_near_the_press_on_the_chosen_layer_first() {
        // a line along y = 100 and one down x = 100 crossing it; a press 3 px from both grabs both
        let across = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let down = line_along(&(20..=180).map(|y| (100.0, y as f32)).collect::<Vec<_>>());
        let (mut e, id) = pinch_with(vec![across.clone(), down]);
        let m = e.to_screen();
        let steps = e.history_done();
        assert!(e.pinch_press(m.apply(Vec2::new(103.0, 103.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(103.0, 123.0)), 1.0);
        e.pinch_release(None);
        let a = line(&e, id, 0);
        let y = a.path.iter().find(|p| (p.x - 103.0).abs() < 1e-3).map_or(f32::NAN, |p| p.y);
        let b = line(&e, id, 1).path[83];
        assert!((y - 120.0).abs() < 1e-3 && (b.x, (b.y * 1e3).round() / 1e3) == (100.0, 123.0), "{y} {b:?}");
        assert_eq!(e.history_done(), steps + 1);
        // the chosen layer's line 12 px off wins over another layer's 1 px off
        let (mut e, id) = pinch_with(vec![across]);
        e.add_vector_layer();
        let other = e.layer();
        e.document.layer_mut(other).unwrap().strokes =
            vec![line_along(&(20..=180).map(|x| (x as f32, 113.0)).collect::<Vec<_>>())];
        let theirs = line(&e, other, 0);
        e.select_layer(id);
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 112.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 122.0)), 1.0);
        e.pinch_release(None);
        let ours = line(&e, id, 0).path.iter().find(|p| (p.x - 100.0).abs() < 1e-3).map_or(f32::NAN, |p| p.y);
        assert!((ours - 110.0).abs() < 1e-3 && line(&e, other, 0) == theirs, "{ours}");
    }

    #[test]
    fn pinch_vector_line_adds_points_by_halving_and_connects_lines_drawn_alike() {
        use crate::panels::{correct_item, correct_rows, set_property};
        // a line of two samples: pieces within 40 px of the grab halved until 12.6 px at most
        let (mut e, id) = pinch_with(vec![line_along(&[(20.0, 100.0), (180.0, 100.0)])]);
        let m = e.to_screen();
        e.set_pinch(Pinch { add_points: true, ..Pinch::DEFAULT });
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 100.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 110.0)), 1.0);
        e.pinch_release(None);
        let xs: Vec<f32> = line(&e, id, 0).path.iter().map(|p| (p.x * 1e3).round() / 1e3).collect();
        assert_eq!(xs, [20.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 120.0, 130.0, 140.0, 180.0]);
        // Connect line: a pulled line's free end joined to a line drawn alike within 8 px
        let a = line_along(&(20..=150).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let b = line_along(&(156..=190).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let (mut e, id) = pinch_with(vec![a, b]);
        let count = |e: &Editor| e.document().layer(id).map_or(0, |l| l.strokes.len());
        let pull = |e: &mut Editor| {
            assert!(e.pinch_press(m.apply(Vec2::new(140.0, 100.0)), 1.0));
            e.pinch_to(m.apply(Vec2::new(140.0, 101.0)), 1.0);
            e.pinch_release(None);
        };
        assert!(!e.pinch().connect);
        set_property(&mut e, correct_item::PINCH_FIX, 1.0);
        pull(&mut e);
        assert_eq!(count(&e), 2);
        assert!(e.undo());
        assert!(set_property(&mut e, correct_item::PINCH_CONNECT, 1.0));
        pull(&mut e);
        assert_eq!(count(&e), 1);
        assert_eq!(line(&e, id, 0).path.iter().map(|p| p.x).fold(f32::MIN, f32::max), 190.0);
        assert!(e.undo() && count(&e) == 2);
        // both ends held: Connect line greyed and not joining
        set_property(&mut e, correct_item::PINCH_FIX, 0.0);
        let row = correct_rows(&e, PINCH_SUB).into_iter().find(|r| r.item == correct_item::PINCH_CONNECT);
        assert!(row.is_some_and(|r| !r.enabled && r.control == crate::panels::Control::Toggle { on: true }));
        pull(&mut e);
        assert_eq!(count(&e), 2);
    }

    #[test]
    fn redraw_vector_line_snaps_to_a_ruler_near_the_press() {
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let (mut e, id) = editor_with(vec![row], REDRAW_SUB);
        e.document
            .layer_mut(id)
            .unwrap()
            .rulers
            .push(Ruler::Line { a: Vec2::new(0.0, 120.0), b: Vec2::new(200.0, 120.0) });
        let m = e.to_screen();
        // the pen 2 px over the ruler: the stroke it lays runs along the ruler
        assert!(e.redraw_press(m.apply(Vec2::new(60.0, 118.0)), 0.0));
        for x in (62..=140).step_by(2) {
            e.redraw_to(m.apply(Vec2::new(x as f32, 118.0)), 0.0);
        }
        e.redraw_release(Some(m.apply(Vec2::new(140.0, 118.0))));
        let s = line(&e, id, 0);
        for i in [60, 100] {
            assert!(
                (s.path[i].y - 120.0).abs() < 0.01 && (s.path[i].x - (20 + i) as f32).abs() < 0.02,
                "{i}: {:?}",
                s.path[i]
            );
        }
        // snapping off: along the pen
        assert!(e.undo());
        e.set_snap_rulers(false);
        assert!(e.redraw_press(m.apply(Vec2::new(60.0, 118.0)), 0.0));
        for x in (62..=140).step_by(2) {
            e.redraw_to(m.apply(Vec2::new(x as f32, 118.0)), 0.0);
        }
        e.redraw_release(Some(m.apply(Vec2::new(140.0, 118.0))));
        assert!((line(&e, id, 0).path[60].y - 118.0).abs() < 0.01);
    }

    #[test]
    fn redraw_vector_line_snaps_to_the_grid_when_nothing_else_takes_it() {
        // a line along y = 100 under the default grid (a line every 25 px), shown and snapped to
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let (mut e, id) = editor_with(vec![row.clone()], REDRAW_SUB);
        e.set_grid_shown(true);
        e.set_snap_grid(true);
        let m = e.to_screen();
        let redraw = |e: &mut Editor| {
            assert!(e.redraw_press(m.apply(Vec2::new(60.0, 108.0)), 0.0));
            for x in (62..=140).step_by(2) {
                e.redraw_to(m.apply(Vec2::new(x as f32, 108.0)), 0.0);
            }
            e.redraw_release(Some(m.apply(Vec2::new(140.0, 108.0))));
        };
        // the pen 8 px under the line: taken onto the grid line it is nearest, the line itself
        redraw(&mut e);
        assert!(line(&e, id, 0).path.iter().all(|p| (p.y - 100.0).abs() < 0.01), "{:?}", line(&e, id, 0).path[60]);
        // the grid not snapped to: along the pen
        let (mut e, id) = editor_with(vec![row], REDRAW_SUB);
        e.set_grid_shown(true);
        redraw(&mut e);
        assert!((line(&e, id, 0).path[60].y - 108.0).abs() < 0.01, "{:?}", line(&e, id, 0).path[60]);
    }

    #[test]
    fn redraw_vector_line_takes_the_perspective_way_the_pen_heads_along() {
        // a line along y = 100 on a layer with a one-point perspective ruler far above: its ways
        // toward the point, across and down
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        let persp = Ruler::Perspective {
            points: vec![Vec2::new(100.0, -900.0)],
            guides: Vec::new(),
            flags: craftstudiopaint_engine::rulers::PerspectiveFlags::default(),
        };
        let setup = || {
            let (mut e, id) = editor_with(vec![row.clone()], REDRAW_SUB);
            e.document.layer_mut(id).unwrap().rulers.push(persp.clone());
            (e, id)
        };
        // a pen wobbling 3 px either side of y = 104 as it goes right
        let wobble = |x: i32| 104.0 + if x % 4 == 0 { 3.0 } else { -3.0 };
        let redraw = |e: &mut Editor, time: f64| {
            let m = e.to_screen();
            assert!(e.redraw_press(m.apply(Vec2::new(60.0, 104.0)), 0.0));
            for x in (62..=140).step_by(2) {
                e.redraw_to(m.apply(Vec2::new(x as f32, wobble(x))), time);
            }
            e.redraw_release(Some(m.apply(Vec2::new(140.0, wobble(140)))));
        };
        // the way across, chosen once the pen is 32 px on: the redrawn stretch runs along the
        // press's row, the wobble gone
        let (mut e, id) = setup();
        redraw(&mut e, 0.0);
        let s = line(&e, id, 0);
        for i in [80, 95, 110] {
            assert!((s.path[i].y - 104.0).abs() < 0.01, "{i}: {:?}", s.path[i]);
        }
        // held: nothing redrawn before the pen has gone 32 px or 0.2 s have passed
        let (mut e, id) = setup();
        let m = e.to_screen();
        assert!(e.redraw_press(m.apply(Vec2::new(60.0, 104.0)), 0.0));
        for x in (62..=90).step_by(2) {
            e.redraw_to(m.apply(Vec2::new(x as f32, wobble(x))), 0.1);
        }
        assert!(line(&e, id, 0).path.iter().all(|p| p.y == 100.0));
        e.redraw_release(None);
        let (mut e, id) = setup();
        assert!(e.redraw_press(m.apply(Vec2::new(60.0, 104.0)), 0.0));
        e.redraw_to(m.apply(Vec2::new(66.0, 104.0)), 0.1);
        e.redraw_to(m.apply(Vec2::new(70.0, 104.0)), 0.19);
        assert!(line(&e, id, 0).path.iter().all(|p| p.y == 100.0));
        // 0.2 s after the press the way is chosen however short the move
        e.redraw_to(m.apply(Vec2::new(74.0, 104.0)), 0.2);
        assert!(line(&e, id, 0).path.iter().any(|p| p.y > 101.0));
        e.redraw_release(None);
        // the pen lifting chooses it at once
        let (mut e, id) = setup();
        assert!(e.redraw_press(m.apply(Vec2::new(60.0, 104.0)), 0.0));
        e.redraw_to(m.apply(Vec2::new(66.0, 104.0)), 0.0);
        e.redraw_to(m.apply(Vec2::new(70.0, 104.0)), 0.0);
        assert!(line(&e, id, 0).path.iter().all(|p| p.y == 100.0));
        e.redraw_release(Some(m.apply(Vec2::new(74.0, 104.0))));
        assert!(line(&e, id, 0).path.iter().any(|p| p.y > 101.0));
        // snapping to special rulers off: no perspective snap, along the pen
        let (mut e, id) = setup();
        e.set_snap_special(false);
        redraw(&mut e, 0.0);
        let s = line(&e, id, 0);
        assert!([80, 95, 110].iter().any(|i| (s.path[*i].y - 104.0).abs() > 1.0), "{:?}", s.path[95]);
        // snapping to rulers off: the perspective ruler still takes it
        let (mut e, id) = setup();
        e.set_snap_rulers(false);
        redraw(&mut e, 0.0);
        assert!((line(&e, id, 0).path[95].y - 104.0).abs() < 0.01);
    }

    #[test]
    fn redraw_vector_line_steps_through_every_point_its_snap_gives() {
        let row = line_along(&(20..=180).map(|x| (x as f32, 100.0)).collect::<Vec<_>>());
        // a perspective ruler's way chosen 32 px on: each point the pen was held at is laid on
        // the way (the wobble gone from where the pen first moved)
        let persp = Ruler::Perspective {
            points: vec![Vec2::new(100.0, -900.0)],
            guides: Vec::new(),
            flags: craftstudiopaint_engine::rulers::PerspectiveFlags::default(),
        };
        let (mut e, id) = editor_with(vec![row.clone()], REDRAW_SUB);
        e.document.layer_mut(id).unwrap().rulers.push(persp);
        let m = e.to_screen();
        let wobble = |x: i32| 104.0 + if x % 4 == 0 { 3.0 } else { -3.0 };
        assert!(e.redraw_press(m.apply(Vec2::new(60.0, 104.0)), 0.0));
        for x in (62..=92).step_by(2) {
            e.redraw_to(m.apply(Vec2::new(x as f32, wobble(x))), 0.0);
        }
        let s = line(&e, id, 0);
        assert!((50..=70).all(|i| (s.path[i].y - 104.0).abs() < 0.01), "{:?}", s.path[50]);
        e.redraw_release(None);
        // with only two points held, points every 10 canvas px put in between them
        let (a, b) = (m.apply(Vec2::new(66.0, 104.0)), m.apply(Vec2::new(100.0, 104.0)));
        let filled: Vec<f32> = e
            .redraw_filled(vec![a, b])
            .iter()
            .filter_map(|q| e.screen_to_canvas(*q))
            .map(|p| (p.x * 100.0).round() / 100.0)
            .collect();
        assert_eq!(filled, [66.0, 74.5, 83.0, 91.5, 100.0]);
        assert_eq!(e.redraw_filled(vec![a, a.lerp(b, 0.5), b]).len(), 3);
        // the grid: the pen turning from the line it was on to a line down the canvas steps to
        // their crossing first, a corner there (the line's control point nearest it)
        let turn = |snap: bool| {
            let (mut e, id) = editor_with(vec![row.clone()], REDRAW_SUB);
            e.set_grid_shown(true);
            e.set_snap_grid(snap);
            assert!(e.redraw_press(m.apply(Vec2::new(60.0, 108.0)), 0.0));
            for x in (64..=100).step_by(4) {
                e.redraw_to(m.apply(Vec2::new(x as f32, 108.0)), 0.0);
            }
            e.redraw_to(m.apply(Vec2::new(100.0, 125.0)), 0.0);
            e.redraw_release(None);
            let l = line(&e, id, 0);
            (l.corners.clone(), l.path[80])
        };
        let (corners, at) = turn(true);
        assert_eq!(corners, [78]);
        assert!((at.x - 100.0).abs() < 0.01 && at.y > 100.0, "{at:?}");
        // not snapped: no corner (the pen never stayed on one piece)
        assert!(turn(false).0.is_empty());
    }

    #[test]
    fn adjust_line_width_on_pixels_takes_what_the_brush_reaches_at_all_whole() {
        use craftstudiopaint_engine::selection::Selection;
        let (mut e, id) = editor_with_pixels(1);
        let m = e.to_screen();
        let px = |e: &Editor, x: u32, y: u32| e.document().layer(id).unwrap().pixels.pixel(x, y);
        // the brush's soft edge: a pixel whose middle is 20.3 px from the press is reached, 21.3
        // px not
        assert!(e.width_press(m.apply(Vec2::new(100.2, 100.0))));
        e.width_release();
        assert!(px(&e, 120, 99)[3] > 0 && px(&e, 121, 99)[3] == 0 && px(&e, 79, 99)[3] == 0);
        assert!(e.undo());
        // a selection holding every pixel half: the changed pixels taken whole, not mixed
        e.selection = super::super::ops::Selected::new(Selection::from_cover(200, 200, vec![128; 200 * 200]).unwrap());
        assert!(e.width_press(m.apply(Vec2::new(100.0, 100.0))));
        e.width_release();
        assert_eq!(px(&e, 100, 99), [255, 0, 0, 255]);
    }
}
