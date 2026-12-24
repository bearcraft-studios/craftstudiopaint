//! A line's starting and ending as its points keep it, worked out once when the line is made.
//!
//! Each point keeps a share, 0..1, that the dynamics of the settings the starting and ending
//! targets read as one more input: a setting at its target's minimum where the share is 0, whole
//! where it is 1, straight between.
//!
//! - **A fade** (its ending on): 1 − d ÷ L at the length d along the line, 0 from L on (L the
//!   ending's length).
//! - **A starting and an ending**: sin(90° × d ÷ in) within `in` of the start and sin(90° × e ÷
//!   out) within `out` of the end (e the length from the end), 1 between. Percentages are shares of
//!   the line's length. By speed (a drawn stroke only), the starting reaches no further than the
//!   stroke's first max(⌊in ÷ 25⌋, 1) pieces as drawn, the ending likewise from the end, so a slow
//!   stroke's short pieces give a short one. When the two add up to more than the line, both are
//!   shortened alike to fit; one of half a pixel or less is none.
//!
//! A line's own settings are fixed to these lengths when it is made ([`baked_start_end`]), so it
//! keeps them as it is edited. As a document keeps it ([`VectorStroke::kept_points_shared`]), each
//! of its points carries its share, with points put in so the starting and the ending run smoothly
//! between them: a piece longer than a quarter of the length is cut a quarter of it on (at most
//! half way) and the piece passing the length is cut where it reaches it; a spline instead gets
//! points at even steps along its pieces, a quarter of the length apart.

use super::kept::{KeptPoint, piece_at, spline_six};
use super::{CurveKind, VectorStroke, lengths};
use crate::dynamics::Input;
use crate::geom::Vec2;
use crate::stroke::PathPoint;
use crate::subtool::{InOutKind, Length, StartEnd, target};

/// A line's starting and ending, worked out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineEnds {
    /// Nothing changes along the line.
    Off,
    /// Fading out over this many pixels from the start.
    Fade(f32),
    /// Rising over `start` pixels from the start and falling over `end` pixels to the end (0: none).
    Ramps { start: f32, end: f32 },
}

/// By speed, a starting or an ending reaches over one drawn piece for each this many pixels of its
/// length.
pub const BY_SPEED_SPAN: f32 = 25.0;
/// A starting or an ending this long or shorter is none.
pub const LEAST_RAMP: f32 = 0.5;
/// A spline's point just short of where a starting or an ending reaches keeps its share only when
/// the piece after it passes that place by no more than this.
const SPLINE_OVER: f32 = 0.5;
/// The most points put in along one line.
const MOST_ADDED: usize = 4096;

/// The starting and ending `se` makes along a line whose points lie at the lengths `along` (the
/// first 0, the last its length); `drawn`: a stroke as drawn, whose pieces a by-speed starting and
/// ending count (a figure's lines take no speed).
pub fn line_ends(se: &StartEnd, along: &[f32], drawn: bool) -> LineEnds {
    let total = along.last().copied().unwrap_or(0.0);
    if !se.any_target() || !(total.is_finite() && total > 0.0) {
        return LineEnds::Off;
    }
    if se.kind == InOutKind::Fade {
        let l = se.end_length.pixels();
        return if se.end && l.is_finite() && l > 0.0 { LineEnds::Fade(l) } else { LineEnds::Off };
    }
    let part = |on: bool, length: Length, percent: f32| {
        let v = match (on, se.kind) {
            (false, _) => 0.0,
            (true, InOutKind::Percent) => total * percent / 100.0,
            (true, _) => length.pixels(),
        };
        if v.is_finite() { v.max(0.0) } else { 0.0 }
    };
    let mut start = part(se.start, se.start_length, se.start_percent);
    let mut end = part(se.end, se.end_length, se.end_percent);
    if drawn && se.by_speed {
        start = by_speed(start, along.iter().copied());
        end = by_speed(end, along.iter().rev().map(|a| total - a));
    }
    if start + end > total {
        let k = total / (start + end);
        (start, end) = (start * k, end * k);
    }
    let kept = |v: f32| if v > LEAST_RAMP { v } else { 0.0 };
    match (kept(start), kept(end)) {
        (s, e) if s <= 0.0 && e <= 0.0 => LineEnds::Off,
        (start, end) => LineEnds::Ramps { start, end },
    }
}

/// `reach` no further than the first max(⌊reach ÷ [`BY_SPEED_SPAN`]⌋, 1) pieces, `from` each
/// point's length from the end it is measured from (the first 0); as it is with fewer pieces.
fn by_speed(reach: f32, mut from: impl Iterator<Item = f32>) -> f32 {
    let n = (reach / BY_SPEED_SPAN).floor().clamp(1.0, 1e6) as usize;
    match from.nth(n) {
        Some(d) if d.is_finite() && d < reach => d,
        _ => reach,
    }
}

/// The share at length `d` along a line `total` long with `ends`.
pub fn share_at(ends: LineEnds, d: f32, total: f32) -> f32 {
    let quarter = |x: f32| (std::f32::consts::FRAC_PI_2 * x.clamp(0.0, 1.0)).sin();
    match ends {
        LineEnds::Off => 1.0,
        LineEnds::Fade(l) if d < l => 1.0 - d / l,
        LineEnds::Fade(_) => 0.0,
        LineEnds::Ramps { start, .. } if start > 0.0 && d < start => quarter(d / start),
        LineEnds::Ramps { end, .. } if end > 0.0 && total - d < end => quarter((total - d) / end),
        LineEnds::Ramps { .. } => 1.0,
    }
}

/// `se` fixed as a line made along `path` takes it (see [`line_ends`]): a fade or a starting and
/// ending of its worked-out lengths in pixels, by speed no more; unchanged when no target is on.
pub fn baked_start_end(se: &StartEnd, path: &[PathPoint], drawn: bool) -> StartEnd {
    if !se.any_target() {
        return se.clone();
    }
    let mut out = se.clone();
    match line_ends(se, &lengths(path), drawn) {
        LineEnds::Off => {
            out.kind = InOutKind::Length;
            (out.start, out.end) = (false, false);
            (out.start_length, out.end_length) = (Length::px(0.0), Length::px(0.0));
        }
        LineEnds::Fade(l) => {
            out.end = true;
            out.end_length = Length::px(l);
        }
        LineEnds::Ramps { start, end } => {
            out.kind = InOutKind::Length;
            (out.start, out.end) = (start > 0.0, end > 0.0);
            (out.start_length, out.end_length) = (Length::px(start), Length::px(end));
        }
    }
    out.by_speed = false;
    out
}

/// The six points a spline piece is worked out from (none for other kinds).
fn six_of(kind: CurveKind, points: &[KeptPoint], i: usize, closed: bool) -> [Vec2; 6] {
    if kind == CurveKind::Spline { spline_six(points, i, closed) } else { [Vec2::ZERO; 6] }
}

/// The piece from point `i` to the next cut into even steps of its parameter (as many as a
/// quarter of its length, 4 to 255): each step's parameter and the length so far.
fn chords(kind: CurveKind, points: &[KeptPoint], i: usize, closed: bool) -> Vec<(f32, f32)> {
    let (Some(a), Some(b)) = (points.get(i), points.get(i + 1)) else { return vec![(0.0, 0.0)] };
    let six = six_of(kind, points, i, closed);
    let walk = |n: usize| {
        let mut out = Vec::with_capacity(n + 1);
        let (mut len, mut prev) = (0.0f32, a.at);
        out.push((0.0, 0.0));
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let q = piece_at(kind, a, b, &six, t);
            len += prev.distance(q);
            prev = q;
            out.push((t, len));
        }
        out
    };
    let rough = walk(16).last().map_or(0.0, |c| c.1);
    let n = if rough.is_finite() { ((rough / 4.0).floor() as usize).clamp(4, 255) } else { 4 };
    walk(n)
}

fn piece_length(kind: CurveKind, points: &[KeptPoint], i: usize, closed: bool) -> f32 {
    chords(kind, points, i, closed).last().map_or(0.0, |c| c.1)
}

/// The parameter where the piece from point `i` reaches length `s` along it.
fn parameter_at(kind: CurveKind, points: &[KeptPoint], i: usize, closed: bool, s: f32) -> f32 {
    let c = chords(kind, points, i, closed);
    let mut prev = (0.0f32, 0.0f32);
    for &(t, len) in &c {
        if len >= s {
            let span = len - prev.1;
            return if span > 1e-9 { prev.0 + (t - prev.0) * (s - prev.1) / span } else { t };
        }
        prev = (t, len);
    }
    1.0
}

/// The point `t` along the piece from `a` to `b` (its place on the curve, its numbers straight
/// between theirs), put in: a smooth point, no spike.
fn between(kind: CurveKind, a: &KeptPoint, b: &KeptPoint, six: &[Vec2; 6], t: f32) -> KeptPoint {
    let l = |x: f32, y: f32| x + (y - x) * t;
    KeptPoint {
        at: piece_at(kind, a, b, six, t),
        handles: [None; 2],
        corner: false,
        pressure: l(a.pressure, b.pressure),
        tilt: l(a.tilt, b.tilt),
        velocity: l(a.velocity, b.velocity),
        width: l(a.width, b.width),
        opacity: l(a.opacity, b.opacity),
        spike: None,
        in_out: l(a.in_out, b.in_out),
        added: true,
    }
}

/// Cuts the piece from point `i` at parameter `t` (a Bézier piece's handles split so the line
/// keeps its shape); the new point is `i + 1`.
fn cut(kind: CurveKind, points: &mut Vec<KeptPoint>, i: usize, closed: bool, t: f32) {
    if t.is_nan() || t <= 1e-4 || t >= 1.0 - 1e-4 {
        return;
    }
    let six = six_of(kind, points, i, closed);
    let (Some(a), Some(b)) = (points.get(i).copied(), points.get(i + 1).copied()) else { return };
    let mut q = between(kind, &a, &b, &six, t);
    let mut first = a.handles;
    match (kind, a.handles) {
        (CurveKind::Quadratic, [Some(h), _]) => {
            first = [Some(a.at.lerp(h, t)), None];
            q.handles = [Some(h.lerp(b.at, t)), None];
        }
        (CurveKind::Cubic, [Some(h1), Some(h2)]) => {
            let (ab, bc, cd) = (a.at.lerp(h1, t), h1.lerp(h2, t), h2.lerp(b.at, t));
            let (abc, bcd) = (ab.lerp(bc, t), bc.lerp(cd, t));
            first = [Some(ab), Some(abc)];
            q.handles = [Some(bcd), Some(cd)];
        }
        _ => {}
    }
    if let Some(p) = points.get_mut(i) {
        p.handles = first;
    }
    points.insert(i + 1, q);
}

/// Puts points in along `reach` of the line from its start (or its end): see the module's notes.
fn put_in(kind: CurveKind, points: &mut Vec<KeptPoint>, closed: bool, reach: f32, from_end: bool) {
    if !(reach.is_finite() && reach > 0.0) || points.len() < 2 {
        return;
    }
    let quarter = reach / 4.0;
    let most = points.len() + MOST_ADDED;
    if kind == CurveKind::Spline {
        // the points along each piece the reach covers, at even steps of its parameter
        let pieces = points.len() - 1;
        let mut adds: Vec<(usize, Vec<f32>)> = Vec::new();
        let mut d = 0.0f32;
        for k in 0..pieces {
            let i = if from_end { pieces - 1 - k } else { k };
            let piece = piece_length(kind, points, i, closed);
            let over = d + piece > reach;
            let outside = if over { d + piece - reach } else { 0.0 };
            let n = ((piece - outside) / quarter).round().clamp(0.0, 1e4) as usize;
            if n >= 1 {
                let ts: Vec<f32> = if from_end {
                    let t0 = if over { parameter_at(kind, points, i, closed, outside) } else { 0.0 };
                    let step = (1.0 - t0) / (n + 1) as f32;
                    (1..=n).rev().map(|j| 1.0 - j as f32 * step).collect()
                } else {
                    let t1 = if over { parameter_at(kind, points, i, closed, reach - d) } else { 1.0 };
                    let step = t1 / (n + 1) as f32;
                    (1..=n).map(|j| j as f32 * step).collect()
                };
                adds.push((i, ts));
            }
            if over {
                break;
            }
            d += piece;
        }
        // from the last piece back, so the earlier pieces' places hold
        adds.sort_by_key(|a| std::cmp::Reverse(a.0));
        for (i, ts) in adds {
            let six = six_of(kind, points, i, closed);
            let (Some(a), Some(b)) = (points.get(i).copied(), points.get(i + 1).copied()) else { continue };
            let made: Vec<KeptPoint> = ts.iter().map(|&t| between(kind, &a, &b, &six, t)).collect();
            points.splice(i + 1..i + 1, made);
        }
        return;
    }
    let mut d = 0.0f32;
    if !from_end {
        let mut i = 0usize;
        while i + 1 < points.len() && points.len() < most {
            let mut piece = piece_length(kind, points, i, closed);
            if piece > quarter {
                cut(kind, points, i, closed, (quarter / piece).min(0.5));
                piece = piece_length(kind, points, i, closed);
            }
            if d + piece > reach {
                let t = parameter_at(kind, points, i, closed, reach - d);
                cut(kind, points, i, closed, t);
                return;
            }
            d += piece;
            i += 1;
        }
    } else {
        // `j` the later point of the piece looked at
        let mut j = points.len() - 1;
        while j > 0 && points.len() < most {
            let mut i = j - 1;
            let mut piece = piece_length(kind, points, i, closed);
            if piece > quarter {
                let before = points.len();
                cut(kind, points, i, closed, (1.0 - quarter / piece).max(0.5));
                if points.len() > before {
                    // the piece looked at now runs from the new point
                    i += 1;
                    piece = piece_length(kind, points, i, closed);
                }
            }
            if d + piece > reach {
                let t = parameter_at(kind, points, i, closed, d + piece - reach);
                cut(kind, points, i, closed, t);
                return;
            }
            d += piece;
            j = i;
        }
    }
}

/// `points` (a line of kind `kind`; closed: on round to its first) with points put in for `ends`
/// and every point's share of them (see the module's notes; the closing piece takes none).
pub fn kept_with_shares(kind: CurveKind, mut points: Vec<KeptPoint>, closed: bool, ends: LineEnds) -> Vec<KeptPoint> {
    match ends {
        LineEnds::Off => return points,
        LineEnds::Fade(l) => put_in(kind, &mut points, closed, l, false),
        LineEnds::Ramps { start, end } => {
            put_in(kind, &mut points, closed, start, false);
            put_in(kind, &mut points, closed, end, true);
        }
    }
    let mut along = Vec::with_capacity(points.len());
    let mut d = 0.0f32;
    for i in 0..points.len() {
        along.push(d);
        d += piece_length(kind, &points, i, closed);
    }
    // the open line's length: to its last point
    let total = along.last().copied().unwrap_or(0.0);
    let spline = kind == CurveKind::Spline;
    for (k, p) in points.iter_mut().enumerate() {
        let at = along.get(k).copied().unwrap_or(0.0);
        let next = along.get(k + 1).copied();
        let prev = k.checked_sub(1).and_then(|j| along.get(j).copied());
        match ends {
            LineEnds::Off => {}
            LineEnds::Fade(_) => p.in_out = share_at(ends, at, total),
            LineEnds::Ramps { start, end } => {
                // a spline's point short of the reach whose piece passes it by more than half a
                // pixel keeps its share
                let starting = start > 0.0 && at < start && !(spline && next.is_some_and(|n| n - start > SPLINE_OVER));
                let from_end = total - at;
                let ending =
                    end > 0.0 && from_end < end && !(spline && prev.is_some_and(|q| (total - q) - end > SPLINE_OVER));
                if starting || ending {
                    p.in_out = share_at(ends, at, total);
                }
            }
        }
    }
    points
}

impl VectorStroke {
    /// [`VectorStroke::kept_points`] with its starting and ending: points put in and every point's
    /// share (see [`kept_with_shares`]; its own settings' starting and ending along its path), a
    /// corner's spike reaching as far as the edges there (the size's share taken in) lie out.
    pub fn kept_points_shared(&self, width: &dyn Fn(&PathPoint) -> f32) -> (Vec<KeptPoint>, bool) {
        let (points, closed) = self.kept_points(width);
        let se = &self.settings.start_end;
        let ends = line_ends(se, &lengths(&self.path), true);
        let mut points = kept_with_shares(self.curve, points, closed, ends);
        if let Some(m) = se.target(target::SIZE) {
            for p in &mut points {
                let Some((way, len)) = p.spike else { continue };
                // a spike's length goes with its edges' reach
                let input = Input { pressure: p.pressure, tilt: p.tilt, velocity: p.velocity, random: 1.0 };
                let whole = self.spike_reach(&input, p.width);
                let here = self.spike_reach(&input, p.width * (m + (1.0 - m) * p.in_out.clamp(0.0, 1.0)));
                let len = if whole > 0.0 { len * here / whole } else { len };
                p.spike = (len.is_finite() && len >= 0.1).then_some((way, len));
            }
        }
        (points, closed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subtool::BrushSettings;

    fn kept(pts: &[(f32, f32)]) -> Vec<KeptPoint> {
        pts.iter()
            .map(|&(x, y)| KeptPoint {
                at: Vec2::new(x, y),
                handles: [None; 2],
                corner: false,
                pressure: 1.0,
                tilt: 1.0,
                velocity: 0.0,
                width: 1.0,
                opacity: 1.0,
                spike: None,
                in_out: 1.0,
                added: false,
            })
            .collect()
    }

    fn ends_on(kind: InOutKind) -> StartEnd {
        let mut se = StartEnd::off();
        se.set_target(target::SIZE, true, 20.0);
        se.kind = kind;
        se.by_speed = false;
        se.start_length = Length::px(40.0);
        se.end_length = Length::px(20.0);
        se
    }

    #[test]
    fn a_lines_starting_and_ending_are_worked_out_as_the_line_ends() {
        let along: Vec<f32> = (0..=100).map(|k| k as f32 * 2.0).collect();
        // lengths in pixels; percentages of the line
        assert_eq!(line_ends(&ends_on(InOutKind::Length), &along, true), LineEnds::Ramps { start: 40.0, end: 20.0 });
        let mut pc = ends_on(InOutKind::Percent);
        (pc.start_percent, pc.end_percent) = (10.0, 25.0);
        assert_eq!(line_ends(&pc, &along, false), LineEnds::Ramps { start: 20.0, end: 50.0 });
        // more than the line: both shortened alike to fit
        (pc.start_percent, pc.end_percent) = (90.0, 60.0);
        let LineEnds::Ramps { start, end } = line_ends(&pc, &along, false) else { panic!() };
        assert!((start - 120.0).abs() < 1e-3 && (end - 80.0).abs() < 1e-3, "{start} {end}");
        // by speed: no further than one drawn piece each 25 px (2 px pieces here: 40 px over 1
        // piece, 20 px over 1)
        let mut fast = ends_on(InOutKind::Length);
        fast.by_speed = true;
        assert_eq!(line_ends(&fast, &along, true), LineEnds::Ramps { start: 2.0, end: 2.0 });
        // a figure's lines take no speed; long pieces don't shorten it
        assert_eq!(line_ends(&fast, &along, false), LineEnds::Ramps { start: 40.0, end: 20.0 });
        let coarse: Vec<f32> = (0..=4).map(|k| k as f32 * 50.0).collect();
        assert_eq!(line_ends(&fast, &coarse, true), LineEnds::Ramps { start: 40.0, end: 20.0 });
        // half a pixel or less is none; no target on: none
        let mut tiny = ends_on(InOutKind::Length);
        (tiny.start_length, tiny.end_length) = (Length::px(0.5), Length::px(0.4));
        assert_eq!(line_ends(&tiny, &along, true), LineEnds::Off);
        assert_eq!(line_ends(&StartEnd::off(), &along, true), LineEnds::Off);
        // a fade needs its ending on
        assert_eq!(line_ends(&ends_on(InOutKind::Fade), &along, true), LineEnds::Fade(20.0));
        let mut no_end = ends_on(InOutKind::Fade);
        no_end.end = false;
        assert_eq!(line_ends(&no_end, &along, true), LineEnds::Off);
        // the shares: a quarter sine from each end, 1 between; a fade straight down, then 0
        let r = LineEnds::Ramps { start: 40.0, end: 20.0 };
        assert_eq!(share_at(r, 0.0, 200.0), 0.0);
        assert!((share_at(r, 20.0, 200.0) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        assert_eq!(share_at(r, 100.0, 200.0), 1.0);
        assert!((share_at(r, 190.0, 200.0) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        assert_eq!(share_at(LineEnds::Fade(20.0), 5.0, 200.0), 0.75);
        assert_eq!(share_at(LineEnds::Fade(20.0), 25.0, 200.0), 0.0);
    }

    #[test]
    fn a_lines_settings_keep_its_worked_out_lengths() {
        let p = |x: f32| PathPoint {
            x,
            y: 0.0,
            pressure: 1.0,
            tilt: 1.0,
            azimuth: 0.0,
            twist: 0.0,
            time: 0.0,
            speed: 0.0,
            scale: 1.0,
            opacity: 1.0,
        };
        let path: Vec<PathPoint> = (0..=50).map(|k| p(k as f32 * 4.0)).collect();
        let mut se = ends_on(InOutKind::Percent);
        (se.start_percent, se.end_percent, se.by_speed) = (10.0, 5.0, true);
        let b = baked_start_end(&se, &path, false);
        assert_eq!((b.kind, b.start, b.end, b.by_speed), (InOutKind::Length, true, true, false));
        assert_eq!((b.start_length, b.end_length), (Length::px(20.0), Length::px(10.0)));
        // nothing on: as it was
        assert_eq!(baked_start_end(&StartEnd::off(), &path, true), StartEnd::off());
    }

    #[test]
    fn kept_points_carry_their_shares_with_points_put_in() {
        // a straight 100 px line of two points, a 40 px starting and a 20 px ending
        let pts = kept(&[(0.0, 0.0), (100.0, 0.0)]);
        let out = kept_with_shares(CurveKind::Polyline, pts, false, LineEnds::Ramps { start: 40.0, end: 20.0 });
        let xs: Vec<f32> = out.iter().map(|p| p.at.x).collect();
        // a quarter of each length apart, a point where each reaches
        for x in [0.0, 10.0, 20.0, 30.0, 40.0, 80.0, 85.0, 90.0, 95.0, 100.0] {
            assert!(xs.iter().any(|a| (a - x).abs() < 1e-3), "{x} {xs:?}");
        }
        assert!(xs.windows(2).all(|w| w[1] > w[0]), "{xs:?}");
        // each point's share as the line's starting and ending give it there
        let r = LineEnds::Ramps { start: 40.0, end: 20.0 };
        for p in &out {
            assert!((p.in_out - share_at(r, p.at.x, 100.0)).abs() < 1e-3, "{p:?}");
        }
        assert!(out[1].added && !out[0].added && !out.last().unwrap().added);
        // a quadratic piece cut keeps its curve: the new points lie on it
        let mut q = kept(&[(0.0, 0.0), (100.0, 0.0)]);
        q[0].handles = [Some(Vec2::new(50.0, 50.0)), None];
        let six = [Vec2::ZERO; 6];
        let on = |t: f32| piece_at(CurveKind::Quadratic, &q[0], &q[1], &six, t);
        let out = kept_with_shares(CurveKind::Quadratic, q.clone(), false, LineEnds::Fade(30.0));
        for w in out.windows(2) {
            for k in 0..=8 {
                let p = piece_at(CurveKind::Quadratic, &w[0], &w[1], &six, k as f32 / 8.0);
                let near = (0..=400).map(|s| on(s as f32 / 400.0).distance(p)).fold(f32::MAX, f32::min);
                assert!(near < 0.3, "{p:?} {near}");
            }
        }
        // the fade: straight down to 0 where it reaches, 0 after
        assert_eq!(out[0].in_out, 1.0);
        assert!(out.iter().any(|p| p.added && p.in_out < 1e-3));
        assert_eq!(out.last().unwrap().in_out, 0.0);
    }

    #[test]
    fn a_lines_kept_points_take_its_own_starting_and_ending() {
        let p = |x: f32| PathPoint {
            x,
            y: 0.0,
            pressure: 1.0,
            tilt: 1.0,
            azimuth: 0.0,
            twist: 0.0,
            time: 0.0,
            speed: 0.0,
            scale: 1.0,
            opacity: 1.0,
        };
        let mut s = BrushSettings::round(4.0);
        s.start_end = ends_on(InOutKind::Length);
        let line = VectorStroke {
            path: (0..=100).map(|k| p(k as f32)).collect(),
            pins: Vec::new(),
            corners: Vec::new(),
            fitted: true,
            settings: std::sync::Arc::new(s),
            colour: crate::colour::Rgba::new(0.0, 0.0, 0.0, 1.0),
            sub: crate::colour::Rgba::new(1.0, 1.0, 1.0, 1.0),
            zoom: 1.0,
            seed: 1,
            curve: CurveKind::Polyline,
            held: None,
        };
        let (pts, _) = line.kept_points_shared(&|p| p.scale);
        assert_eq!(pts.first().unwrap().in_out, 0.0);
        assert_eq!(pts.last().unwrap().in_out, 0.0);
        assert!(pts.len() > 2 && pts.iter().any(|p| p.in_out == 1.0));
    }
}
