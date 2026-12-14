//! The freeform gradient's Output Settings (its row's button): the output curve in a graph, the
//! lighter colour's share up and its closeness across (the darker colour's edge at the left, the
//! lighter's at the right), its points dragged as the mixing rate curves' are; OK gives the sub tool
//! in hand the curve, Cancel leaves it. The graph's names are the reference's ("Darker line",
//! "Lighter line"); the dialog's size and layout are ours.

use craftstudiopaint_engine::curve::Curve;

use super::draw::{Align, Out, R};
use super::hits::{Hit, SliderId};
use super::layout::TEXT;
use super::theme::Theme;

/// The dialog's size, units (ours).
pub const SIZE: (f32, f32) = (330.0, 330.0);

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

    /// The graph pressed or dragged at (`x`, `y`), 0..1 across and up.
    pub fn slide(&mut self, x: f32, y: f32) {
        if let Some(i) = super::adjust::drag_point(&mut self.points, self.grab, x, y) {
            self.grab = Some(i);
        }
    }

    /// The curve as set.
    pub fn curve(&self) -> Curve {
        Curve::new(&self.points)
    }
}

/// The graph in the dialog's body `body` (left of its buttons).
pub fn graph_rect(body: R) -> R {
    R::new(body.x + 18.0, body.y + 4.0, 190.0, 190.0)
}

/// Draws the graph, its curve and points, and the axes' names in `body`.
pub fn draw(out: &mut Out, body: R, c: &OutputCurve, th: &Theme) {
    let g = graph_rect(body);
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
    out.text(R::new(g.x, g.bottom() + 4.0, g.w / 2.0, 20.0), "Darker line", TEXT, th.text, Align::Left);
    out.text(R::new(g.x + g.w / 2.0, g.bottom() + 4.0, g.w / 2.0, 20.0), "Lighter line", TEXT, th.text, Align::Right);
    out.hit(g, Hit::Slider(SliderId::OutputCurve));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_output_curve_takes_points_as_the_mixing_rate_curves_do() {
        let mut c = OutputCurve::new(&Curve::linear());
        // a press away from both ends adds a point that then follows
        c.slide(0.5, 0.9);
        c.slide(0.4, 0.95);
        assert_eq!(c.points, [(0.0, 0.0), (0.4, 0.95), (1.0, 1.0)]);
        c.grab = None;
        // an end moves up and down only
        c.slide(0.01, 0.02);
        c.slide(0.3, 0.2);
        assert_eq!(c.points.first(), Some(&(0.0, 0.2)));
        assert!(c.curve().eval(0.5) > 0.8);
    }
}
