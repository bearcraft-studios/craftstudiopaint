//! Stabilization, which steadies a stroke as it comes: each point of the line is the mean of the
//! newest samples, their places and their pressures alike, so the line trails the pen by half that
//! window.
//!
//! - **The window** counts samples, not time: one a level with a pen at a desk (measured), 1.3 with a
//!   tablet's pen, 0.4 with its finger. A stroke doesn't start with all of it: at a desk with 2 samples
//!   (measured), on a tablet with half the window, 15 at most. A sample widens it by half a sample at
//!   most: a short quick stroke keeps the hand's corners at any level. A sample older than a second no
//!   longer counts (a pen's).
//! - **Adjust by speed**, "less when fast": the window widens more slowly the further the pen moves
//!   from sample to sample, and narrows past a distance the level sets. "More when slow": low
//!   levels go by the last 30 samples, from none, and widen up to 50 where they lie less than
//!   2.5 screen pixels apart and run straight.
//! - **When a pen lifts** it counts as staying where it is without pressure: the line runs on to it
//!   while the mean pressure falls to nothing. So the end thins as far as the sub tool's size
//!   follows the pressure (measured at a desk: as the square root of what is left of half the window),
//!   and not at all where it doesn't. A finger has no pressure to lose: its line runs on at its full
//!   width.
//! - **While the pen is held** at a desk, the line is shown on to it as the lift would lay it
//!   (measured: the lift changes nothing). On a tablet a thin line stabilized little is shown on to it,
//!   its end as wide as the rest ([`Steady::trail`]); any other ends where it got to, half a window
//!   behind the pen.

use std::collections::VecDeque;

use crate::stroke::PathPoint;
use crate::subtool::{Correction, StabilizationMode};

/// Samples a level: those of a pen at a desk (measured), of a tablet's pen and of its finger.
pub const DESK_SHARE: f32 = 1.0;
pub const PEN_SHARE: f32 = 1.3;
pub const FINGER_SHARE: f32 = 0.4;
/// The widest window a stroke starts with, samples: at a desk (measured), on a tablet.
pub const DESK_FIRST_WINDOW: f32 = 2.0;
pub const FIRST_WINDOW: f32 = 15.0;
/// How much a sample widens the window, samples: at most; and in "more when slow" once more.
const WIDENS: f32 = 0.5;
const SLOW_WIDENS: f32 = 0.25;
/// "More when slow": the samples it looks at (and the widest window it gives), the distance between
/// them from which it adds nothing (screen pixels), and the samples it adds a pixel below that.
const SLOW_LOOKS_AT: usize = 30;
const SLOW_STEP: f32 = 2.5;
const SLOW_ADDS: f32 = 20.0;
/// How long a pen's sample counts, seconds.
const COUNTS_FOR: f64 = 1.0;
/// Pressures falling by more than this from sample to sample go on falling past the lift, down to
/// the second number, so the line ends the sooner.
const FALLING: f32 = 0.02;
const LOWEST: f32 = -0.2;
/// How far the line, shown on to a held pen, first goes on its own way: a share of the distance.
const OWN_WAY: f32 = 0.67;

/// What draws the stroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// A pen at a desk.
    DeskPen,
    /// A tablet's pen.
    Pen,
    /// A finger on a tablet.
    Finger,
}

impl Hand {
    /// The samples of `level`'s window.
    fn whole(self, level: u8) -> f32 {
        let share = match self {
            Hand::DeskPen => DESK_SHARE,
            Hand::Pen => PEN_SHARE,
            Hand::Finger => FINGER_SHARE,
        };
        (f32::from(level.min(100)) * share).round()
    }

    /// The window a stroke starts with, of the level's `whole`.
    fn first_window(self, whole: f32) -> f32 {
        let widest = if self == Hand::DeskPen { DESK_FIRST_WINDOW } else { FIRST_WINDOW };
        if whole < 3.0 { whole } else { (whole / 2.0).floor().clamp(2.0, widest) }
    }
}

/// How the window goes with the pen's speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Goes {
    Whatever,
    LessWhenFast,
    MoreWhenSlow,
}

/// One stroke's stabilization.
#[derive(Clone, Debug)]
pub struct Steady {
    hand: Hand,
    /// Screen pixels a canvas pixel.
    zoom: f32,
    goes: Goes,
    /// The level's window and the one in use, samples.
    whole: f32,
    window: f32,
    /// The newest samples, as many as a window can reach back.
    samples: VecDeque<PathPoint>,
    /// The line's last two points.
    before: Option<PathPoint>,
    at: Option<PathPoint>,
}

impl Steady {
    pub fn new(c: &Correction, hand: Hand, zoom: f32) -> Steady {
        let whole = hand.whole(c.stabilization);
        let goes = match c.mode {
            _ if !c.by_speed => Goes::Whatever,
            StabilizationMode::LessWhenFast if whole >= 3.0 => Goes::LessWhenFast,
            StabilizationMode::MoreWhenSlow if whole <= SLOW_LOOKS_AT as f32 => Goes::MoreWhenSlow,
            _ => Goes::Whatever,
        };
        let window = hand.first_window(whole);
        Steady { hand, zoom, goes, whole, window, samples: VecDeque::new(), before: None, at: None }
    }

    /// Whether it is a stroke at a desk.
    pub fn at_desk(&self) -> bool {
        self.hand == Hand::DeskPen
    }

    /// Whether a pen draws it, which has a pressure to lose.
    pub fn by_pen(&self) -> bool {
        self.hand != Hand::Finger
    }

    /// The window in use, samples.
    pub fn window(&self) -> f32 {
        self.window
    }

    /// Takes the next sample; the line's next point.
    pub fn push(&mut self, s: PathPoint) -> PathPoint {
        let p = self.next(s);
        PathPoint { pressure: p.pressure.max(0.0), ..p }
    }

    /// [`Steady::push`], its pressure less than none once it is gone.
    fn next(&mut self, mut s: PathPoint) -> PathPoint {
        if s.pressure <= 0.0 {
            s.pressure = self.falling_on();
        }
        self.samples.push_back(s);
        let kept = (self.whole.max(SLOW_LOOKS_AT as f32) as usize) + 2;
        while self.samples.len() > kept {
            self.samples.pop_front();
        }
        if self.samples.len() > 1 {
            self.widen();
        }
        let p = self.mean(self.window, s);
        self.before = self.at.replace(p);
        p
    }

    /// The pressure of a sample without any: none, or less than none after one that fell.
    fn falling_on(&self) -> f32 {
        let mut newest = self.samples.iter().rev().map(|s| s.pressure);
        match (newest.next(), newest.next()) {
            (Some(last), Some(before)) if before - last > FALLING => (2.0 * last - before).clamp(LOWEST, 0.0),
            _ => 0.0,
        }
    }

    /// The window for the newest sample.
    fn widen(&mut self) {
        let (whole, now) = (self.whole, self.window);
        self.window = match self.goes {
            Goes::Whatever if now < whole => (now + ((whole - now + 1.0) / whole).min(WIDENS)).min(whole),
            Goes::Whatever => now,
            Goes::LessWhenFast => {
                let mut newest = self.samples.iter().rev();
                let step = match (newest.next(), newest.next()) {
                    (Some(a), Some(b)) => a.distance(b) * self.zoom,
                    _ => 0.0,
                };
                let reach = 2.0 * whole + 100.0;
                let by = (reach - step) / reach;
                (now + if by > 0.0 { by * WIDENS } else { by }).max(2.0).min(whole)
            }
            Goes::MoreWhenSlow => {
                let there = self.samples.len().min(SLOW_LOOKS_AT) as f32;
                let goal = self.slow_window().map_or(now, |w| w.max(whole));
                (now + (goal - now).clamp(-SLOW_WIDENS, SLOW_WIDENS)).min(there)
            }
        };
    }

    /// "More when slow": the window the last samples ask for (none while the pen stays still).
    fn slow_window(&self) -> Option<f32> {
        let look = || self.samples.iter().rev().take(SLOW_LOOKS_AT);
        let (mut run, mut steps) = (0.0f32, 0.0f32);
        for (a, b) in look().zip(look().skip(1)) {
            let d = a.distance(b) * self.zoom;
            if d > 0.0 {
                run += d;
                steps += 1.0;
            }
        }
        if steps < 1.0 {
            return None;
        }
        let span = |of: &dyn Fn(&PathPoint) -> f32| {
            let (low, high) = look().map(of).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
            (high - low) * self.zoom
        };
        let straight = span(&|p| p.x).hypot(span(&|p| p.y)) / run;
        Some((SLOW_ADDS * (SLOW_STEP - run / steps).max(0.0) * straight).trunc())
    }

    /// The oldest sample that still counts within `window`, by its place back from the newest.
    fn oldest(&self, window: f32) -> usize {
        let Some(newest) = self.samples.back() else { return 0 };
        let counts = |s: &&PathPoint| !self.by_pen() || newest.time - s.time <= COUNTS_FOR;
        let reach = (window.ceil() as usize).min(self.samples.len());
        self.samples.iter().rev().take(reach).take_while(counts).count().saturating_sub(1)
    }

    /// The mean place and pressure over the newest `window` samples (a part of one counts as that
    /// part; the oldest there is stands in for those before the stroke), the rest as `own` has it.
    fn mean(&self, window: f32, own: PathPoint) -> PathPoint {
        if window < 1.0 {
            return own;
        }
        let oldest = self.oldest(window);
        let (mut x, mut y, mut pressure) = (0.0f32, 0.0f32, 0.0f32);
        for (back, s) in self.samples.iter().rev().enumerate().take(oldest + 1) {
            let share = if back == oldest { window - back as f32 } else { 1.0 };
            x += s.x * share;
            y += s.y * share;
            pressure += s.pressure * share;
        }
        PathPoint { x: x / window, y: y / window, pressure: pressure / window, ..own }
    }

    /// The line on from its last point to the pen, as shown while it is held: through the means of
    /// ever fewer of the newest samples, on its own way first.
    pub fn trail(&self) -> Vec<PathPoint> {
        let (Some(at), Some(newest)) = (self.at, self.samples.back()) else { return Vec::new() };
        if self.window < 1.0 || self.samples.len() < 2 {
            return Vec::new();
        }
        let count = if self.by_pen() {
            // those of the window's newer half, by their times
            let first = self.samples.iter().rev().nth(self.oldest(self.window)).map_or(newest.time, |s| s.time);
            let middle = (first + newest.time) / 2.0;
            self.samples.iter().rev().take_while(|s| s.time >= middle).count()
        } else {
            ((self.window / 2.0).round() as usize).min(self.samples.len())
        };
        // where the line heads: on as it was going, most of the way to the pen's height
        let ahead = self.before.map(|b| (at.x - b.x, at.y - b.y)).and_then(|(dx, dy)| {
            let long = dx.hypot(dy);
            let along = ((newest.x - at.x) * dx + (newest.y - at.y) * dy) / long;
            (long > 0.0 && along > 0.0)
                .then(|| (at.x + dx / long * along * OWN_WAY, at.y + dy / long * along * OWN_WAY))
        });
        let (hx, hy) = ahead.unwrap_or((newest.x, newest.y));
        // the means of the newest one, two, three ... samples
        let (mut x, mut y, mut pressure) = (0.0f32, 0.0f32, 0.0f32);
        let mut out: Vec<PathPoint> = Vec::with_capacity(count);
        for (back, s) in self.samples.iter().rev().enumerate().take(count) {
            x += s.x;
            y += s.y;
            pressure += s.pressure;
            let n = (back + 1) as f32;
            let t = (count - back) as f32 / count as f32;
            let blend = |from: f32, head: f32, to: f32| ((1.0 - t) * from + t * head) * (1.0 - t) + t * to;
            let (px, py) = (blend(at.x, hx, x / n), blend(at.y, hy, y / n));
            out.push(PathPoint { x: px, y: py, pressure: (pressure / n).max(0.0), ..*s });
        }
        out.reverse();
        out
    }

    /// The pen turned sharply at the newest sample: the line on to it, and a new start from there.
    pub fn turn(&mut self) -> Vec<PathPoint> {
        let out = self.trail();
        if let Some(corner) = self.samples.back().copied() {
            self.samples.clear();
            self.samples.push_back(corner);
            self.window = self.hand.first_window(self.whole);
            (self.before, self.at) = (None, Some(corner));
        }
        out
    }

    /// The pen lifts: the line's last points, on to where it was.
    pub fn lift(&mut self) -> Vec<PathPoint> {
        let mut out = Vec::new();
        let Some(end) = self.samples.back().copied() else { return out };
        for _ in 0..2 * self.samples.len().max(self.window.ceil() as usize) {
            let Some(last) = self.at else { break };
            let there = last.distance(&end) < 1e-3;
            if there || (self.by_pen() && last.pressure <= 0.0) {
                break;
            }
            let p = self.next(PathPoint { pressure: if self.by_pen() { 0.0 } else { end.pressure }, ..end });
            if p.pressure > 0.0 {
                out.push(p);
                continue;
            }
            // it ends where the pressure is gone
            let t = last.pressure / (last.pressure - p.pressure).max(1e-6);
            out.push(PathPoint { pressure: 0.0, ..last.lerp(&p, t.clamp(0.0, 1.0)) });
            break;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colour::Rgba;
    use crate::dynamics::Effector;
    use crate::stroke::{Dab, Sample, StrokeEngine};
    use crate::subtool::BrushSettings;

    /// A 40 px pen whose size follows the pressure from nothing, stabilized at `level`.
    fn pen(level: u8) -> BrushSettings {
        let mut s = BrushSettings::round(40.0);
        s.size_effector = Effector::pressure(0.0);
        s.correction.stabilization = level;
        s.correction.by_speed = false;
        s
    }

    fn engine(s: &BrushSettings) -> StrokeEngine {
        StrokeEngine::new(s, Rgba::BLACK, Rgba::WHITE, 1.0, 1)
    }

    /// `count` samples `step` px apart, `rate` a second.
    fn line(e: &mut StrokeEngine, count: usize, step: f32, rate: f64) -> Vec<Dab> {
        (0..count).flat_map(|i| e.add(Sample::new(i as f32 * step, 0.0, 1.0, i as f64 / rate))).collect()
    }

    /// The window after 1, 25, 121 and 600 samples 2 px apart, at `zoom`.
    fn windows_at(s: &BrushSettings, hand: Hand, zoom: f32) -> [f32; 4] {
        let mut st = Steady::new(&s.correction, hand, zoom);
        let mut after = Vec::new();
        for i in 0..600 {
            st.push(PathPoint {
                x: i as f32 * 2.0,
                y: 0.0,
                pressure: 1.0,
                tilt: 1.0,
                azimuth: 0.0,
                twist: 0.0,
                time: f64::from(i) / 240.0,
                speed: 480.0,
                scale: 1.0,
                opacity: 1.0,
            });
            after.push(st.window());
        }
        [0, 24, 120, 599].map(|i| after[i])
    }

    fn windows(s: &BrushSettings, hand: Hand) -> [f32; 4] {
        windows_at(s, hand, 1.0)
    }

    #[test]
    fn a_strokes_window_starts_with_half_and_widens_to_the_levels() {
        let near = |got: [f32; 4], want: [f32; 4]| {
            assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.02), "{got:?}, not {want:?}");
        };
        // 1.3 samples a level with a pen, 0.4 with a finger
        near(windows(&pen(78), Hand::Pen), [15.0, 27.0, 70.36, 101.0]);
        near(windows(&pen(78), Hand::Finger), [15.0, 24.21, 31.0, 31.0]);
        near(windows(&pen(6), Hand::Pen), [4.0, 8.0, 8.0, 8.0]);
        // one with a pen at a desk, from 2
        near(windows(&pen(78), Hand::DeskPen), [2.0, 14.0, 56.89, 78.0]);
        near(windows(&pen(2), Hand::DeskPen), [2.0; 4]);
        near(windows(&pen(0), Hand::Pen), [0.0; 4]);
        // more when slow: 2 px apart and straight, half a pixel below 2.5, asks for 10
        let mut slow = pen(6);
        slow.correction.by_speed = true;
        slow.correction.mode = StabilizationMode::MoreWhenSlow;
        near(windows(&slow, Hand::Pen), [4.0, 7.75, 10.0, 10.0]);
        // (on the screen: zoomed out to a quarter they lie half a pixel apart, which asks for 40)
        near(windows_at(&slow, Hand::Pen, 0.25), [4.0, 7.75, 30.0, 30.0]);
        // less when fast: past 302 px from sample to sample (level 78) it narrows
        let mut fast = pen(78);
        fast.correction.by_speed = true;
        fast.correction.mode = StabilizationMode::LessWhenFast;
        near(windows(&fast, Hand::Pen), [15.0, 26.92, 74.6, 101.0]);
        near(windows_at(&fast, Hand::Pen, 200.0), [15.0, 7.21, 2.0, 2.0]);
    }

    #[test]
    fn a_quick_turn_keeps_its_corner() {
        // there and back over 100 px in 0.4 s, 240 samples a second, at level 78: how far the line
        // comes toward the corner
        let reach = |s: &BrushSettings, tablet: bool| {
            let mut e = if tablet { engine(s).on_tablet(true) } else { engine(s) };
            for i in 0..=96 {
                let t = i as f32 / 48.0;
                let (x, y) = if t <= 1.0 { (100.0 * t, 0.0) } else { (200.0 - 100.0 * t, 20.0 * (t - 1.0)) };
                e.add(Sample::new(x, y, 1.0, f64::from(i) / 240.0));
            }
            let end = e.finish();
            end.path.iter().map(|p| p.x).fold(0.0f32, f32::max)
        };
        let (tablet, desk) = (reach(&pen(78), true), reach(&pen(78), false));
        assert!((tablet - 74.0).abs() < 1.5 && (desk - 82.6).abs() < 1.5, "{tablet} on a tablet, {desk} at a desk");
        // with sharp angles kept, all the way
        let mut sharp = pen(78);
        sharp.correction.sharp_corners = true;
        assert!(reach(&sharp, true) > 99.0, "{}", reach(&sharp, true));
    }

    #[test]
    fn the_line_is_as_wide_as_the_rest_while_held_and_thins_when_the_pen_lifts() {
        let s = pen(78);
        let mut e = engine(&s).on_tablet(true);
        let laid = line(&mut e, 700, 2.0, 240.0);
        // the line trails by half the window of 101 samples, all as wide, and ends there
        let behind = 1398.0 - laid.last().unwrap().x;
        assert!((97.0..108.0).contains(&behind), "{behind}");
        let held = e.tail();
        assert!(held.iter().all(|d| (d.radius - 20.0).abs() < 0.01), "{:?}", held.last());
        assert!(held.iter().all(|d| d.x < 1398.0 - 96.0), "{:?}", held.last());
        // a thin one at a low level is shown on to the pen
        let mut thin = pen(6);
        thin.set_size_px(30.0);
        let mut f = engine(&thin).on_tablet(true);
        line(&mut f, 700, 2.0, 240.0);
        let held = f.tail();
        assert!(held.iter().all(|d| (d.radius - 15.0).abs() < 0.01), "{:?}", held.last());
        assert!((held.last().unwrap().x - 1398.0).abs() < 4.0, "{:?}", held.last());
        // lifted, it thins to the pen as the square root of what is left (measured at a desk)
        let end = e.finish().more;
        for d in [80.0f32, 56.0, 40.0, 26.0, 15.0, 7.0] {
            let dab = end.iter().min_by(|a, b| (a.x - 1398.0 + d).abs().total_cmp(&(b.x - 1398.0 + d).abs())).unwrap();
            let (share, want) = (dab.radius / 20.0, (d / 100.0).sqrt());
            assert!((share - want).abs() < 0.05, "{d} px before the pen: {share}, not {want}");
        }
        // a pen whose size doesn't follow the pressure, and a finger's line, stay as wide to the end
        let mut plain = pen(78);
        plain.size_effector = Effector::off();
        for (s, by_pen) in [(plain, true), (pen(78), false)] {
            let mut e = engine(&s).on_tablet(by_pen);
            line(&mut e, 700, 2.0, 240.0);
            let end = e.finish().more;
            assert!(end.iter().all(|d| (d.radius - 20.0).abs() < 0.01), "pen {by_pen}: {:?}", end.last());
            assert!((end.last().unwrap().x - 1398.0).abs() < 6.0, "pen {by_pen}: {:?}", end.last());
        }
    }

    #[test]
    fn a_held_line_at_a_high_level_only_ever_grows() {
        // a loop drawn at 240 samples a second, 42 px wide at level 82: what shows while the pen is held is
        // the line that stays, never a piece on to the pen that the next samples bend another way
        let mut s = pen(82);
        s.set_size_px(42.0);
        s.correction.by_speed = true;
        s.correction.mode = StabilizationMode::LessWhenFast;
        let at = |i: i32| {
            let t = i as f32 / 240.0;
            (300.0 * (t * 4.0).cos() + 400.0 * t, 300.0 * (t * 4.0).sin())
        };
        let mut e = engine(&s).on_tablet(true);
        let mut shown: Vec<(f32, f32)> = Vec::new();
        let mut laid: Vec<Dab> = Vec::new();
        for i in 0..480 {
            let (x, y) = at(i);
            laid.extend(e.add(Sample::new(x, y, 1.0, f64::from(i) / 240.0)));
            shown.extend(e.tail().last().map(|d| (d.x, d.y)));
        }
        laid.extend(e.finish().more);
        let near = |x: f32, y: f32| laid.iter().map(|d| (d.x - x).hypot(d.y - y)).fold(f32::MAX, f32::min);
        let worst = shown.iter().map(|(x, y)| near(*x, *y)).fold(0.0f32, f32::max);
        assert!(!shown.is_empty() && worst < 4.0, "an end shown {worst} px off the line that stays");
        // lifted, the line comes to the pen
        let (x, y) = at(479);
        assert!(near(x, y) < 6.0, "{}", near(x, y));
    }

    #[test]
    fn which_lines_are_shown_on_to_the_pen() {
        let ahead = |change: &dyn Fn(&mut BrushSettings)| {
            let mut s = pen(10);
            s.set_size_px(14.0);
            change(&mut s);
            let mut e = engine(&s).on_tablet(true);
            line(&mut e, 300, 2.0, 240.0);
            e.tail().last().is_some_and(|d| d.x > 590.0)
        };
        assert!(ahead(&|_| ()));
        // too much stabilization for its width, a soft tip sooner; too wide at any level
        assert!(ahead(&|s| s.set_size_px(25.0)) && !ahead(&|s| s.set_size_px(26.0)));
        assert!(!ahead(&|s| (s.tip.hardness, s.correction.stabilization) = (50.0, 11)));
        assert!(!ahead(&|s| {
            s.set_size_px(51.0);
            s.correction.stabilization = 4;
        }));
        // dabs set apart, a second brush
        assert!(!ahead(&|s| (s.stroke.gap, s.stroke.interval) = (crate::subtool::Gap::Fixed, 21.0)));
        assert!(!ahead(&|s| s.dual.on = true));
    }

    #[test]
    fn a_level_counts_samples_whatever_their_rate() {
        // the same places at 120, 240 and 480 a second are the same line
        let path = |rate: f64| {
            let mut e = engine(&pen(40)).on_tablet(true);
            line(&mut e, 300, 2.0, rate);
            let behind = 598.0 - e.path().last().unwrap().x;
            (e.finish().path.iter().map(|p| (p.x, p.y, p.pressure)).collect::<Vec<_>>(), behind)
        };
        let (at_120, behind) = path(120.0);
        assert!(at_120 == path(240.0).0 && at_120 == path(480.0).0);
        // so level 40 keeps the line 25.5 samples behind: 213 ms at 120 a second, 53 at 480
        assert!((51.0..55.1).contains(&behind), "{behind}");
    }
}
