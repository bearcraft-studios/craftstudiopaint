//! The freeform gradient's Output Settings (its row's button): a popup of the output curve in a
//! graph, the lighter colour's share up and its closeness across (the darker colour's edge at the
//! left, the lighter's at the right), its points dragged as the mixing rate curves' are (32 at most),
//! the sub tool in hand taking the curve as it changes. Read: a view 200 x 180 with no buttons, the
//! graph's axis names "Darker line" and "Lighter line", a generic curve editor capped at 32 points.
//! GUESSES: the graph 130 square (a number in its resource), the heading and the places; a press
//! outside closes it.

use craftstudiopaint_engine::curve::Curve;

use super::curve_edit::{Spot, follow, graph};
use super::draw::{Align, Out, R};
use super::hits::{Hit, SliderId};
use super::layout::TEXT;
use super::theme::Theme;

/// The popup's size, units (read).
pub const SIZE: (f32, f32) = (200.0, 180.0);
/// The graph's side and its place in the popup, units (GUESS: 130 is among its resource's numbers).
pub const GRAPH: f32 = 130.0;
const GRAPH_AT: (f32, f32) = (35.0, 22.0);

/// The curve being edited and the point being dragged.
#[derive(Clone, Debug, PartialEq)]
pub struct OutputCurve {
    pub points: Vec<(f32, f32)>,
    pub grab: Option<usize>,
}

impl OutputCurve {
    pub fn new(curve: &Curve) -> OutputCurve {
        OutputCurve { points: curve.points().to_vec(), grab: None }
    }

    /// The graph pressed or dragged.
    pub(crate) fn slide(&mut self, spot: &Spot) {
        follow(&mut self.points, &mut self.grab, spot, super::adjust::MIX_POINTS);
    }

    /// The curve as set.
    pub fn curve(&self) -> Curve {
        Curve::new(&self.points)
    }
}

/// The graph in the popup `r`.
pub fn graph_rect(r: R) -> R {
    R::new(r.x + GRAPH_AT.0, r.y + GRAPH_AT.1, GRAPH, GRAPH)
}

/// Draws the popup `r` over the screen `area`: a press outside closes it.
pub fn draw_popup(out: &mut Out, area: R, r: R, c: &OutputCurve, th: &Theme) {
    out.hit(area, Hit::Act(super::hits::Action::DialogCancel));
    out.rect_a(R::new(r.x + 2.0, r.y + 2.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    out.hit(r, Hit::Block);
    out.text(R::new(r.x + 6.0, r.y + 2.0, r.w - 12.0, 18.0), "Output Settings", TEXT, th.text_dim, Align::Left);
    draw(out, r, c, th);
}

/// Draws the graph, its curve and points, and the axes' names in the popup `r`.
pub fn draw(out: &mut Out, r: R, c: &OutputCurve, th: &Theme) {
    let g = graph_rect(r);
    out.rect(g, th.list);
    out.outline(g, th.separator, 0.7, 0.0);
    for k in 1..4 {
        let (x, y) = (g.x + g.w * k as f32 / 4.0, g.y + g.h * k as f32 / 4.0);
        out.line(x, g.y, x, g.bottom(), th.separator, 0.7);
        out.line(g.x, y, g.right(), y, th.separator, 0.7);
    }
    let to = |p: (f32, f32)| (g.x + p.0 * g.w, g.bottom() - p.1 * g.h);
    for w in c.points.windows(2) {
        if let [a, b] = w {
            let (p, q) = (to(*a), to(*b));
            out.line(p.0, p.1, q.0, q.1, 0x8080FF, 0.7);
        }
    }
    let curve = c.curve();
    let steps = 64;
    for i in 0..steps {
        let (x0, x1) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
        let (p, q) = (to((x0, curve.eval(x0))), to((x1, curve.eval(x1))));
        out.line(p.0, p.1, q.0, q.1, th.text, 1.3);
    }
    for (i, p) in c.points.iter().enumerate() {
        let (x, y) = to(*p);
        let colour = if c.grab == Some(i) { 0xFF8080 } else { 0x9C9CFF };
        out.rect(R::new(x - 3.0, y - 3.0, 6.0, 6.0), colour);
    }
    let names = R::new(g.x - 25.0, g.bottom() + 4.0, g.w / 2.0 + 25.0, 18.0);
    out.text(names, "Darker line", TEXT, th.text, Align::Left);
    let names = R::new(g.x + g.w / 2.0, g.bottom() + 4.0, g.w / 2.0 + 25.0, 18.0);
    out.text(names, "Lighter line", TEXT, th.text, Align::Right);
    graph(out, g, SliderId::OutputCurve);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_output_curve_takes_points_as_the_mixing_rate_curves_do() {
        let mut c = OutputCurve::new(&Curve::linear());
        // a press away from both ends adds a point that then follows
        let press = Spot::at(0.5, 0.9);
        c.slide(&press);
        c.slide(&press.to(0.4, 0.95));
        assert_eq!(c.points, [(0.0, 0.0), (0.4, 0.95), (1.0, 1.0)]);
        c.grab = None;
        // an end moves up and down only
        let press = Spot::at(0.01, 0.02);
        c.slide(&press);
        c.slide(&press.to(0.3, 0.2));
        assert_eq!(c.points.first(), Some(&(0.0, 0.2)));
        assert!(c.curve().eval(0.5) > 0.8);
    }
}
