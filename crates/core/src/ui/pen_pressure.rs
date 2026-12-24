//! Pen Pressure Settings (File, the tablet's own menu): two steps in one window that floats over the
//! canvas and holds nothing up, so that strokes are drawn on the canvas while it shows. First strokes
//! are drawn as usual and Check adjusted settings makes a curve of their pressures; then more strokes try
//! it, Stronger and Lighter change it, and Done keeps it for every tool. "Show pen pressure graph" shows
//! the curve, its points dragged by hand. What it works with is `crate::penpressure`'s.
//!
//! Measured (the official help's pictures, at 100 %, px from the window's top left): 505 wide, 158 tall
//! (356 with the graph), frame 3, title bar 24; the right column's buttons 140 wide at 353, the first
//! 45 tall at 34, the next two 25 tall at 84 and 114; Stronger at 33 and Lighter at 183, 25 tall at 99; the
//! check box 16 px at (13, 129); the graph 202 x 176 at (57, 148), its lines in quarters. GUESSES: the
//! words (our own), Enter pressing the blue button and Esc calling it off, Reset to default going on to
//! the second step; the narrow window (a phone's) and the lower graph on a low screen are ours.

use super::adjust::{button, drag_point};
use super::draw::{Align, Out, R};
use super::hits::{Action, Hit, SliderId};
use super::icons::Icon;
use super::layout::TEXT;
use super::mobile::form;
use super::theme::Theme;
use super::{Ui, build, menus};
use crate::editor::Editor;
use crate::penpressure::{self, Trial};
use crate::prefs::Prefs;
use crate::touch::Touches;
use craftstudiopaint_engine::curve::Curve;

/// The window's size without and with the graph.
pub const SIZE: (f32, f32) = (505.0, 158.0);
/// How much more of the narrow window's row its second button takes than half (ours).
const WIDER: f32 = 0.08;
const GRAPH_H: f32 = 198.0;
const TITLE: f32 = 24.0;
const FRAME: f32 = 3.0;
/// The graph in the window, as measured, and as low as it gets (ours).
const GRAPH: R = R::new(57.0, 148.0, 202.0, 176.0);
const LEAST_GRAPH: f32 = 60.0;
/// The words' lines (ours: far enough apart for every script's marks).
const LINE: f32 = 14.0;
/// The narrow window's buttons' height and gaps (ours: a finger's).
const NARROW_BUTTON: f32 = 30.0;
const GAP: f32 = 6.0;
/// The curve's points and the line through them.
const POINT: u32 = 0x9C9CFF;
const POINT_HELD: u32 = 0xFF8080;
const POINT_LINE: u32 = 0x8080FF;

/// What the window's buttons do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PressureAction {
    Open,
    /// Check adjusted settings: the strokes' curve, tried.
    Check,
    Back,
    Done,
    Cancel,
    Reset,
    Stronger,
    Lighter,
    /// Show pen pressure graph.
    Graph,
}

/// The window's state: where it is (from the area's top left), its step, and the graph's points.
#[derive(Clone, Debug, PartialEq)]
pub struct PenPressure {
    pub at: (f32, f32),
    pub checking: bool,
    pub graph: bool,
    pub points: Vec<(f32, f32)>,
    pub grab: Option<usize>,
    /// The first step's strokes told too little to make a curve of.
    pub untold: bool,
}

/// Where the window's parts are.
struct Places {
    window: R,
    words: Vec<(R, String)>,
    /// The step's three buttons, then Stronger and Lighter.
    buttons: [R; 5],
    check: R,
    graph: R,
}

impl PenPressure {
    fn new(area: R, curve: &Curve) -> PenPressure {
        let mut w = PenPressure {
            at: (0.0, 0.0),
            checking: false,
            graph: false,
            points: curve.points().to_vec(),
            grab: None,
            untold: false,
        };
        let r = w.places(area).window;
        // (its place isn't measured: in the middle, high up, the canvas free under it)
        w.at = (((area.w - r.w) / 2.0).max(0.0).round(), (area.h * 0.12).round());
        w
    }

    /// The curve as the graph has it.
    pub fn curve(&self) -> Curve {
        penpressure::tidy(&self.points)
    }

    /// The step's words.
    fn told(&self) -> [&'static str; 2] {
        match (self.checking, self.untold) {
            (false, _) => [
                "Draw a few lines on the canvas the way you always do, some pressed lightly and some hard.",
                "[Check adjusted settings] then fits the pressure to your hand.",
            ],
            (true, false) => [
                "Draw again to try it. Lines too thin or too thick? Press the buttons below.",
                "[Done] keeps the setting for every tool.",
            ],
            (true, true) => [
                "No pen strokes were drawn, or the pen tells no pressure: the setting is as it was.",
                "Change it with the buttons below or the graph. [Done] keeps it.",
            ],
        }
    }

    /// Moved up, if it must, so that the step just turned to (or the graph) is all on the screen.
    fn whole(&mut self, area: R) {
        let h = self.places(area).window.h;
        self.at.1 = self.at.1.min((area.h - h).max(0.0));
    }

    fn places(&self, area: R) -> Places {
        let narrow = area.w < SIZE.0;
        let w = if narrow { area.w } else { SIZE.0 };
        let top = TITLE + 12.0;
        // the words in their column, a gap between the two parts
        let room = if narrow { w - 24.0 } else { 330.0 };
        let mut words = Vec::new();
        let mut y = top;
        for part in self.told() {
            for line in form::wrapped_at(part, TEXT, room) {
                words.push((R::new(12.0, y, room, LINE), line));
                y += LINE;
            }
            y += 4.0;
        }
        let (buttons, check) = if narrow {
            y += GAP;
            let (x, full) = (12.0, w - 24.0);
            let half = (full - GAP) / 2.0;
            let row = |y: f32| [R::new(x, y, half, NARROW_BUTTON), R::new(x + half + GAP, y, half, NARROW_BUTTON)];
            let step = NARROW_BUTTON + GAP;
            // (Stronger at the left, as in the window measured)
            let [stronger, lighter] = row(y);
            let y = if self.checking { y + step } else { y };
            // (the second button's words are longer than half the row on a small phone)
            let [mut second, mut third] = row(y + step);
            let more = (full * WIDER).round();
            (second.w, third.x, third.w) = (second.w + more, third.x + more, third.w - more);
            let first = R::new(x, y, full, NARROW_BUTTON);
            ([first, second, third, stronger, lighter], R::new(13.0, y + 2.0 * step + 4.0, 16.0, 16.0))
        } else {
            let b = |x: f32, y: f32, h: f32| R::new(x, y, 140.0, h);
            let all = [
                b(353.0, 34.0, 45.0),
                b(353.0, 84.0, 25.0),
                b(353.0, 114.0, 25.0),
                b(33.0, 99.0, 25.0),
                b(183.0, 99.0, 25.0),
            ];
            (all, R::new(13.0, 129.0, 16.0, 16.0))
        };
        let plain = check.bottom() + 13.0;
        // (on a low screen the graph is as low as what is left asks)
        let left = (area.h - plain - GRAPH_H).min(0.0);
        let g_h = (GRAPH.h + left).max(LEAST_GRAPH);
        let graph = R::new(GRAPH.x, check.bottom() + 3.0, GRAPH.w.min(w - GRAPH.x - 20.0), g_h);
        let h = if self.graph { plain + GRAPH_H - GRAPH.h + g_h } else { plain };
        // the title bar stays in reach; a window as wide as the screen stays whole
        let (x, y) = (area.x + self.at.0, area.y + self.at.1);
        let x = if narrow { area.x } else { x.clamp(area.x - w + 60.0, (area.right() - 60.0).max(area.x)) };
        let y = y.clamp(area.y, (area.bottom() - TITLE).max(area.y));
        Places { window: R::new(x, y, w, h), words, buttons, check, graph }
    }
}

/// Draws the window when it is open.
pub fn draw(out: &mut Out, ui: &Ui, th: &Theme) {
    let Some(p) = &ui.pen_pressure else { return };
    let l = p.places(ui.area);
    let r = l.window;
    let at = |q: R| R::new(r.x + q.x, r.y + q.y, q.w, q.h);
    let act = |a: PressureAction| Some(Action::PenPressure(a));
    let named = |label: &str| if ui.desktop { label.to_owned() } else { menus::tablet_words(label) };
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.header);
    out.hit(r, Hit::Block);
    let title = R::new(r.x, r.y, r.w, TITLE);
    let name = if p.checking { "Check adjusted settings" } else { "Adjust pen pressure" };
    out.system_words(title, name, TEXT, th.text_dim, Align::Centre);
    out.hit(title, Hit::PenPressureMove);
    let close = R::new(title.right() - TITLE, title.y, TITLE, TITLE);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::PenPressure(PressureAction::Cancel)));
    out.rect(R::new(r.x + FRAME, r.y + TITLE, r.w - 2.0 * FRAME, r.h - TITLE - FRAME), th.bar);
    for (q, line) in &l.words {
        out.text(at(*q), line.as_str(), TEXT, th.text, Align::Left);
    }
    let [one, two, three, stronger, lighter] = l.buttons;
    if p.checking {
        button(out, at(one), &named("Done(F)"), act(PressureAction::Done), true, th);
        button(out, at(two), "Back to previous screen", act(PressureAction::Back), false, th);
        button(out, at(three), "Cancel", act(PressureAction::Cancel), false, th);
        button(out, at(stronger), &named("Stronger(H)"), act(PressureAction::Stronger), false, th);
        button(out, at(lighter), &named("Lighter(S)"), act(PressureAction::Lighter), false, th);
    } else {
        button(out, at(one), "Check adjusted settings", act(PressureAction::Check), true, th);
        button(out, at(two), "Cancel", act(PressureAction::Cancel), false, th);
        button(out, at(three), "Reset to default", act(PressureAction::Reset), false, th);
    }
    let tick = at(l.check);
    out.rect(tick, th.field);
    out.outline(tick, th.button_rim, 1.0, 0.0);
    if p.graph {
        out.icon(tick, Icon::Check, 14.0, th.text);
    }
    let label = "Show pen pressure graph";
    let words = R::new(tick.right() + 6.0, tick.y - 2.0, build::text_width(label, TEXT) + 4.0, 20.0);
    out.text(words, label, TEXT, th.text, Align::Left);
    let whole = R::new(tick.x - 2.0, tick.y - 2.0, words.right() - tick.x + 4.0, 20.0);
    out.hit(whole, Hit::Act(Action::PenPressure(PressureAction::Graph)));
    if p.graph {
        draw_graph(out, at(l.graph), p, th);
    }
}

/// The graph: what the pen presses across, what the brushes get up.
fn draw_graph(out: &mut Out, g: R, p: &PenPressure, th: &Theme) {
    out.outline(g, th.splitter, 1.0, 0.0);
    for k in 1..4 {
        let (x, y) = (g.x + g.w * k as f32 / 4.0, g.y + g.h * k as f32 / 4.0);
        out.vline(x, g.y, g.bottom(), th.separator);
        out.hline(g.x, g.right(), y, th.separator);
    }
    let up = |y: f32, words: &str, out: &mut Out| {
        out.text(R::new(g.x - 53.0, y, 48.0, 14.0), words, TEXT, th.text, Align::Right);
    };
    up(g.y - 3.0, "100%", out);
    up(g.y + g.h / 2.0 - 7.0, "Output", out);
    up(g.bottom() - 11.0, "0%", out);
    let foot = |x: f32, w: f32| R::new(x, g.bottom() + 4.0, w, 16.0);
    out.text(foot(g.x, 40.0), "0%", TEXT, th.text, Align::Left);
    out.text(foot(g.x + 30.0, g.w - 60.0), "Pen pressure", TEXT, th.text, Align::Centre);
    out.text(foot(g.right() - 40.0, 40.0), "100%", TEXT, th.text, Align::Right);
    let to = |p: (f32, f32)| (g.x + p.0 * g.w, g.bottom() - p.1 * g.h);
    for w in p.points.windows(2) {
        if let [a, b] = w {
            let (a, b) = (to(*a), to(*b));
            out.line(a.0, a.1, b.0, b.1, POINT_LINE, 1.0);
        }
    }
    let curve = p.curve();
    let steps = 64;
    for i in 0..steps {
        let at = |i: i32| {
            let x = i as f32 / steps as f32;
            to((x, curve.eval(x)))
        };
        let (a, b) = (at(i), at(i + 1));
        out.line(a.0, a.1, b.0, b.1, th.text, 1.3);
    }
    for (i, q) in p.points.iter().enumerate() {
        let (x, y) = to(*q);
        out.rect(R::new(x - 3.0, y - 3.0, 6.0, 6.0), if p.grab == Some(i) { POINT_HELD } else { POINT });
    }
    out.hit(g, Hit::Slider(SliderId::PenPressure));
}

impl Ui {
    /// A press on the window's button `a`, or its menu line.
    pub(crate) fn pen_pressure_act(&mut self, e: &mut Editor, t: &mut Touches, a: PressureAction) {
        if a == PressureAction::Open {
            // (its line again: from the start)
            self.pen_pressure = Some(PenPressure::new(self.area, &e.prefs().pen_pressure));
            t.trial = None;
            return;
        }
        let Some(p) = self.pen_pressure.as_mut() else { return };
        match a {
            PressureAction::Open => {}
            PressureAction::Check => {
                // (a graph dragged by hand is what is tried, whatever was drawn)
                let drawn = t.trial.as_ref().filter(|t| !t.by_hand);
                let made = drawn.and_then(Trial::fitted);
                p.untold = drawn.is_some() && made.is_none();
                if let Some(c) = made {
                    p.points = c.points().to_vec();
                }
                p.checking = true;
            }
            PressureAction::Back => {
                p.checking = false;
                if let Some(t) = t.trial.as_mut() {
                    t.forget();
                }
            }
            PressureAction::Reset => {
                p.points = Curve::linear().points().to_vec();
                p.untold = false;
                p.checking = true;
            }
            PressureAction::Stronger | PressureAction::Lighter => {
                p.points = penpressure::stepped(&p.points, a == PressureAction::Stronger);
            }
            PressureAction::Graph => p.graph = !p.graph,
            PressureAction::Cancel => self.pen_pressure = None,
            PressureAction::Done => {
                let curve = p.curve();
                self.pen_pressure = None;
                if curve != e.prefs().pen_pressure {
                    crate::applog::tell("settings", &format!("pen pressure {}", penpressure::said(&curve)));
                    e.set_prefs(Prefs { pen_pressure: curve, ..e.prefs().clone() });
                    e.mark_settings_changed();
                }
            }
        }
        if let Some(p) = self.pen_pressure.as_mut() {
            p.whole(self.area);
        }
    }

    /// The graph pressed or dragged at (`x`, `y`), 0..1 across and up.
    pub(crate) fn pen_pressure_slide(&mut self, x: f32, y: f32) {
        if let Some(p) = self.pen_pressure.as_mut()
            && let Some(i) = drag_point(&mut p.points, p.grab, x, y)
        {
            p.grab = Some(i);
        }
    }

    /// The strokes go by the window's curve while it shows, by the preferences' else.
    pub(crate) fn pen_pressure_sync(&mut self, t: &mut Touches) {
        // (Simple Mode shows none of these windows)
        let Some(p) = self.pen_pressure.as_ref().filter(|_| !self.simple) else {
            self.pen_pressure = None;
            t.trial = None;
            return;
        };
        let trial = t.trial.get_or_insert_with(|| Trial::new(p.curve()));
        if p.grab.is_some() && !p.checking {
            trial.by_hand = true;
        }
        trial.collecting = !p.checking;
        if trial.curve.points() != p.points.as_slice() {
            trial.curve = p.curve();
        }
    }
}
