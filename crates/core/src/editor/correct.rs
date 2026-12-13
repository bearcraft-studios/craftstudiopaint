//! The correct line tool's control point sub tool (measured): with the pointer near a line of the
//! chosen vector layer, the line's path and control points show (its ends as squares); a press
//! works on the line by the process chosen: moves a point, adds one, takes one away, widens or
//! fades the line at one, or cuts the line there. Each is one step named after the tool. The
//! Pinch, Simplify and Connect vector line sub tools work by dragging.

use std::sync::Arc;

use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::rulers::{self, Ruler};
use craftstudiopaint_engine::vector::{self, VectorStroke};

use super::object::OBJECT_REACH;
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
    /// The pinch level (1..100): the pull reaches max(0.4 L², 1) screen pixels along the line
    /// either way (the strength's formula; ours as a reach).
    pub level: u8,
    /// The level scaled by the pen's pressure.
    pub pressure: bool,
    /// How near the press must be to a line to grab it: a diameter, screen pixels.
    pub area: f32,
    /// Control points added where the pulled stretch needs them (every 8 screen pixels).
    pub add_points: bool,
    /// Lines of every vector layer can be grabbed, not only the chosen layer's.
    pub all_layers: bool,
    /// The pull copied by the chosen layer's symmetry ruler: each copy of the press grabs the
    /// line nearest it and pulls it the mirrored or turned way.
    pub symmetry: bool,
}

impl Pinch {
    /// As stored: level 10 under the pen's pressure, 30 px, no points added, every layer, the
    /// symmetry ruler followed.
    pub const DEFAULT: Pinch =
        Pinch { level: 10, pressure: true, area: 30.0, add_points: false, all_layers: true, symmetry: true };
}

/// How far apart (screen pixels) the Pinch tool's added points are.
pub const PINCH_POINT_STEP: f32 = 8.0;
pub const PINCH_STEP: &str = "Correct line/Correct line/Pinch vector line";

/// A drag with the Pinch vector line tool: the line grabbed as it was, where along it, where the
/// press was (canvas pixels), how far the pull reaches and the state before.
pub(super) struct PinchDrag {
    layer: LayerId,
    line: usize,
    original: Arc<VectorStroke>,
    along: f32,
    from: Vec2,
    reach: f32,
    step: Option<f32>,
    /// The symmetry ruler the pull follows, and the lines its copies of the press grabbed.
    ruler: Option<Ruler>,
    copies: Vec<PinchCopy>,
    before: Snapshot,
}

/// A line a symmetry ruler's copy of a Pinch press grabbed: the line as it was, where along it,
/// and the copy.
pub(super) struct PinchCopy {
    layer: LayerId,
    line: usize,
    original: Arc<VectorStroke>,
    along: f32,
    copy: rulers::Copy,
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
            l.simplified(u32::from(s.level), s.smooth_corner, (!s.whole_line).then_some(span))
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
            level: s.level.clamp(lo, hi),
            area: if s.area.is_finite() { s.area.clamp(min, max) } else { Pinch::DEFAULT.area },
            ..s
        };
        if s != self.pinch {
            self.pinch = s;
            self.mark_changed();
        }
    }

    /// A press with the Pinch vector line tool at screen point `at` with the pen's `pressure`:
    /// true when it grabbed a line (the nearest within the tool's area, of the chosen vector
    /// layer or of every one).
    pub fn pinch_press(&mut self, at: Vec2, pressure: f32) -> bool {
        self.end_stroke();
        self.pinch_drag = None;
        let Some(p) = self.screen_to_canvas(at) else { return false };
        let s = self.pinch;
        let screen = self.viewport.density.max(0.1) / self.zoom().max(1e-3);
        let radius = s.area * screen / 2.0;
        let Some((layer, line, along, original)) = self.pinch_grab(p, radius) else { return false };
        let strength = vector::pinch_strength(u32::from(s.level));
        let strength = if s.pressure { strength * pressure.clamp(0.0, 1.0) } else { strength };
        let reach = strength.max(1.0) * screen;
        let step = s.add_points.then_some(PINCH_POINT_STEP * screen);
        // each other copy the symmetry ruler makes of the press grabs its own line (one already
        // grabbed is left to the first pull)
        let ruler = if s.symmetry { self.symmetry_for() } else { None };
        let mut copies: Vec<PinchCopy> = Vec::new();
        if let Some(r) = &ruler {
            for copy in r.copies().into_iter().skip(1) {
                let Some((l, i, a, o)) = self.pinch_grab(r.place(copy, p, 0.0).0, radius) else { continue };
                if (l, i) != (layer, line) && !copies.iter().any(|k| (k.layer, k.line) == (l, i)) {
                    copies.push(PinchCopy { layer: l, line: i, original: o, along: a, copy });
                }
            }
        }
        let before = self.snapshot();
        self.pinch_drag = Some(PinchDrag { layer, line, original, along, from: p, reach, step, ruler, copies, before });
        true
    }

    /// The line nearest canvas point `p` within `radius` the Pinch tool can grab (of the chosen
    /// vector layer or of every one): its layer, its number, how far along it and the line.
    fn pinch_grab(&self, p: Vec2, radius: f32) -> Option<(LayerId, usize, f32, Arc<VectorStroke>)> {
        let all = self.pinch.all_layers;
        let mut best: Option<(f32, LayerId, usize, f32, &Arc<VectorStroke>)> = None;
        for l in &self.document.layers {
            if l.kind != LayerKind::Vector || !l.visible || l.locked || (!all && l.id != self.layer) {
                continue;
            }
            for (i, line) in l.strokes.iter().enumerate() {
                if let Some((along, d)) = line.along_nearest(p.x, p.y)
                    && d <= radius
                    && best.is_none_or(|b| d < b.0)
                {
                    best = Some((d, l.id, i, along, line));
                }
            }
        }
        best.map(|(_, layer, line, along, s)| (layer, line, along, s.clone()))
    }

    /// The Pinch tool's drag goes on to screen point `at`: the grabbed place follows the pen, and
    /// each symmetry copy's place the copied pen.
    pub fn pinch_to(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        let Some(d) = self.pinch_drag.as_ref() else { return };
        let delta = p - d.from;
        let mut pulls = vec![(d.layer, d.line, d.original.pinched(d.along, delta.x, delta.y, d.reach, d.step))];
        if let Some(r) = &d.ruler {
            for c in &d.copies {
                let v = r.place(c.copy, p, 0.0).0 - r.place(c.copy, d.from, 0.0).0;
                pulls.push((c.layer, c.line, c.original.pinched(c.along, v.x, v.y, d.reach, d.step)));
            }
        }
        let mut layers: Vec<LayerId> = Vec::new();
        for (layer, line, pulled) in pulls {
            if let Some(slot) = self.document.layer_mut(layer).and_then(|l| l.strokes.get_mut(line)) {
                *slot = Arc::new(pulled);
            }
            if !layers.contains(&layer) {
                layers.push(layer);
            }
        }
        for layer in layers {
            self.document.redraw(layer);
        }
        self.changed();
    }

    /// The Pinch tool's drag ends: one step when it moved the line.
    pub fn pinch_release(&mut self) {
        let Some(d) = self.pinch_drag.take() else { return };
        if d.before.document != self.document {
            self.history.record(d.before, PINCH_STEP.to_owned());
            self.edits += 1;
            self.changed();
        }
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
        let Some(l) = self.document.layer(self.layer).filter(|l| l.kind == LayerKind::Vector && l.visible && !l.locked)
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
        let screen = OBJECT_REACH * self.viewport.density.max(0.1);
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
        if self.document.layer(layer).is_some_and(|l| l.locked) {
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
            ["Pinch level", "Pressure", "Area", "Add control points", "Edit all layers", "Snap to symmetry ruler"]
        );
        // as stored: the level under the pen's pressure, the symmetry ruler followed
        assert_eq!(e.pinch(), Pinch::DEFAULT);
        assert!(Pinch::DEFAULT.pressure && Pinch::DEFAULT.symmetry);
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
        let (mut e, id) = editor_with(vec![row(100.0), row(200.0)], PINCH_SUB);
        let ruler = Ruler::Symmetry { a: Vec2::new(0.0, 150.0), b: Vec2::new(200.0, 150.0), lines: 2, mirror: true };
        e.document.layer_mut(id).unwrap().rulers.push(ruler);
        let m = e.to_screen();
        let y = |s: &VectorStroke, x: f32| s.path.iter().find(|p| (p.x - x).abs() < 1e-3).map_or(f32::NAN, |p| p.y);
        let (top, bottom) = (line(&e, id, 0), line(&e, id, 1));
        // the upper line pulled 20 px down: the lower one is pulled 20 px up, one step
        let steps = e.history_done();
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 110.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 130.0)));
        e.pinch_release();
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
        e.pinch_to(m.apply(Vec2::new(100.0, 130.0)));
        e.pinch_release();
        assert!((y(&line(&e, id, 0), 100.0) - 120.0).abs() < 1e-3 && line(&e, id, 1) == bottom);
    }

    #[test]
    fn pinch_vector_line_pulls_a_stretch_of_the_line_as_one_step() {
        // a 160 px line along y = 100, a sample a pixel apart, and one on a second vector layer
        let row = |y: f32| line_along(&(20..=180).map(|x| (x as f32, y)).collect::<Vec<_>>());
        let (mut e, id) = editor_with(vec![row(100.0)], PINCH_SUB);
        let m = e.to_screen();
        let original = line(&e, id, 0);
        // a press 10 px off the line grabs it (30 px across); dragged 20 px down
        let steps = e.history_done();
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 110.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 130.0)));
        e.pinch_release();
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
        // with the level under the pen's pressure, a light press pulls a shorter stretch
        e.set_pinch(Pinch { pressure: true, ..Pinch::DEFAULT });
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 100.0)), 0.5));
        e.pinch_to(m.apply(Vec2::new(100.0, 120.0)));
        e.pinch_release();
        assert!(at(&line(&e, id, 0), 75.0, 100.0) && at(&line(&e, id, 0), 90.0, 110.0));
        assert!(e.undo());
        // every layer: a line of another vector layer is grabbed too; off, only the chosen one's
        e.set_pinch(Pinch::DEFAULT);
        e.add_vector_layer();
        let other = e.layer();
        e.document.layer_mut(other).unwrap().strokes = vec![row(50.0)];
        e.select_layer(id);
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 50.0)), 1.0));
        e.pinch_to(m.apply(Vec2::new(100.0, 40.0)));
        e.pinch_release();
        assert!(at(&line(&e, other, 0), 100.0, 40.0) && at(&line(&e, id, 0), 100.0, 100.0));
        e.set_pinch(Pinch { all_layers: false, ..Pinch::DEFAULT });
        assert!(!e.pinch_press(m.apply(Vec2::new(100.0, 40.0)), 1.0));
        // another correct line sub tool in hand: the drag is dropped
        assert!(e.pinch_press(m.apply(Vec2::new(100.0, 100.0)), 1.0));
        e.set_correct_tool(Some(SIMPLIFY_SUB));
        e.pinch_to(m.apply(Vec2::new(100.0, 140.0)));
        assert!(at(&line(&e, id, 0), 100.0, 100.0));
    }
}
