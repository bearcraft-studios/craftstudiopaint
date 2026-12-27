//! The shapes a layer keeps (its lines, text, balloons, picture's placing, frames, gradient) carried
//! along when a transform takes its picture somewhere else: every point goes where the transform takes
//! it, and what is no point (a text's size and turn, a placed picture's scale) follows the transform as
//! near as it can.

use std::f32::consts::PI;

use crate::canvas::map_shapes;
use crate::comic::{BalloonShape, editable};
use crate::document::Layer;
use crate::geom::Vec2;
use crate::image_layer::ImageMaterial;
use crate::text::TextBox;

/// What a transform does to directions and sizes, taken over its whole box: where a step of one pixel
/// to the right and one of a pixel down lead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Linear {
    pub right: Vec2,
    pub down: Vec2,
}

impl Linear {
    /// Of the box `from` whose corners (top left, top right, bottom right, bottom left) go to `to`: the
    /// mean of its opposite sides.
    pub fn of(from: [f32; 4], to: [Vec2; 4]) -> Linear {
        let [x0, y0, x1, y1] = from;
        let [a, b, c, d] = to;
        let (w, h) = ((x1 - x0).max(1e-3), (y1 - y0).max(1e-3));
        Linear { right: ((b - a) + (c - d)) * (0.5 / w), down: ((d - a) + (c - b)) * (0.5 / h) }
    }

    fn area(self) -> f32 {
        self.right.cross(self.down)
    }

    /// How much larger things get.
    pub fn scale(self) -> f32 {
        let s = self.area().abs().sqrt();
        if s.is_finite() { s.max(1e-3) } else { 1.0 }
    }

    /// The turn (radians, clockwise as it shows) nearest to it, and whether it mirrors across or down
    /// first (whichever leaves the smaller turn).
    pub fn turn(self) -> (f32, bool, bool) {
        let angle = |r: Vec2, d: Vec2| (r.y - d.x).atan2(r.x + d.y);
        if self.area() >= 0.0 {
            return (angle(self.right, self.down), false, false);
        }
        let (across, down) = (angle(self.right * -1.0, self.down), angle(self.right, self.down * -1.0));
        if across.abs() <= down.abs() { (across, true, false) } else { (down, false, true) }
    }

    /// Whether what stands upright still does (nothing turned or slanted).
    fn upright(self) -> bool {
        self.right.y.abs() < 1e-4 * self.right.length() && self.down.x.abs() < 1e-4 * self.down.length()
    }
}

/// Carries what layer `l` keeps itself (not what a folder holds, nor its rulers, which stay) by `to`,
/// sizes and turns by `by`; its picture is for the caller to draw again.
pub fn carry(l: &mut Layer, to: &dyn Fn(Vec2) -> Vec2, by: Linear, dpi: u32) {
    let rulers = std::mem::take(&mut l.rulers);
    let held = std::mem::take(&mut l.children);
    // a box turned is no upright box any more: its outline by its points
    if !by.upright() {
        for b in &mut l.balloons {
            if matches!(b.shape, BalloonShape::Box { .. }) {
                b.shape = editable(&b.shape);
            }
        }
    }
    let texts: Vec<Vec2> = l.text.iter().chain(&l.texts).map(|t| middle(t, dpi)).collect();
    let material = l.material.clone();
    let reach = l.streams.as_ref().map(|s| (s.radii, s.focus, s.turn));
    map_shapes(std::slice::from_mut(l), to, by.scale());
    let turn = by.turn().0;
    for (t, was) in l.text.iter_mut().chain(&mut l.texts).zip(texts) {
        // (a text can't be mirrored: it stays readable)
        let angle = t.turn() + turn;
        t.angle = (angle + PI).rem_euclid(2.0 * PI) - PI;
        let (now, there) = (middle(t, dpi), to(was));
        t.x += there.x - now.x;
        t.y += there.y - now.y;
    }
    if let (Some(m), Some(was)) = (l.material.as_mut(), material) {
        place(m, &was, to(was.centre), by);
    }
    if let (Some(s), Some((radii, focus, first))) = (l.streams.as_mut(), reach) {
        s.radii = Vec2::new(radii.x * by.right.length(), radii.y * by.down.length());
        s.focus = focus.map(to);
        s.turn = first.map(|a| a + turn);
    }
    l.rulers = rulers;
    l.children = held;
}

fn middle(t: &TextBox, dpi: u32) -> Vec2 {
    let (x, y) = t.pivot(dpi);
    Vec2::new(x, y)
}

/// `m` as `was` was, its middle at `centre`, scaled, turned and mirrored by `by` (a slant is left out: a
/// placed picture has none).
fn place(m: &mut ImageMaterial, was: &ImageMaterial, centre: Vec2, by: Linear) {
    let sign = |f: bool| if f { -1.0 } else { 1.0 };
    let (sin, cos) = was.angle.to_radians().sin_cos();
    let through = |x: f32, y: f32| by.right * x + by.down * y;
    // where the picture's own right and down lead, mirrored or not as it was
    let right = through(cos, sin) * sign(was.flip_x);
    let down = through(-sin, cos) * sign(was.flip_y);
    // its mirrors kept, or one more turned over
    let mirrored = by.area() < 0.0;
    let (_, across, _) = by.turn();
    let flips = if mirrored && across {
        (!was.flip_x, was.flip_y)
    } else if mirrored {
        (was.flip_x, !was.flip_y)
    } else {
        (was.flip_x, was.flip_y)
    };
    let (r, d) = (right * sign(flips.0), down * sign(flips.1));
    let angle = (r.y - d.x).atan2(r.x + d.y).to_degrees();
    m.centre = centre;
    m.scale_x = (was.scale_x * right.length()).clamp(0.01, 100_000.0);
    m.scale_y = (was.scale_y * down.length()).clamp(0.01, 100_000.0);
    (m.flip_x, m.flip_y) = flips;
    if angle.is_finite() {
        m.angle = angle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::LayerKind;
    use crate::raster::Raster;
    use crate::transform::Placement;

    /// The transform's map and what it does to sizes.
    fn of(p: &Placement) -> (impl Fn(Vec2) -> Vec2, Linear) {
        let m = p.map();
        (move |q| m.apply(q), Linear::of(p.from, p.corners()))
    }

    fn placement(scale: (f32, f32), angle: f32, offset: (f32, f32)) -> Placement {
        Placement { scale, angle, offset: Vec2::new(offset.0, offset.1), ..Placement::new([20.0, 20.0, 180.0, 120.0]) }
    }

    #[test]
    fn a_placed_picture_lands_where_its_pixels_would() {
        let picture = Raster::new(40, 20);
        for p in [
            placement((2.0, 2.0), 30.0, (5.0, -8.0)),
            placement((-1.0, 1.0), 0.0, (0.0, 0.0)),
            placement((1.0, -1.5), 0.0, (3.0, 0.0)),
            placement((-0.5, -0.5), 200.0, (0.0, 9.0)),
            placement((-1.5, 1.5), 70.0, (0.0, 9.0)),
        ] {
            for (angle, flip_x) in [(0.0, false), (90.0, true), (25.0, false)] {
                // (a turned picture scaled unevenly would slant)
                if angle == 25.0 && p.scale.0.abs() != p.scale.1.abs() {
                    continue;
                }
                let mut l = Layer::new(1, String::new(), LayerKind::Image, 200, 200);
                let mut m = ImageMaterial::new(picture.clone(), 50.0, 50.0);
                (m.angle, m.flip_x) = (angle, flip_x);
                let was = m.corners();
                l.material = Some(m);
                let (to, by) = of(&p);
                carry(&mut l, &to, by, 72);
                let now = l.material.unwrap().corners();
                for (a, b) in was.iter().zip(now) {
                    assert!(to(*a).distance(b) < 0.05, "{p:?} {angle} {flip_x}: {a:?} to {:?}, not {b:?}", to(*a));
                }
            }
        }
    }

    #[test]
    fn a_text_grows_and_turns_about_its_own_middle_and_is_never_mirrored() {
        let mut l = Layer::new(1, String::new(), LayerKind::Text, 200, 200);
        l.text = Some(TextBox::new("Hello", 60.0, 60.0, 12.0, crate::colour::Rgba::BLACK));
        let was = l.text.clone().unwrap();
        let p = placement((-2.0, 2.0), 90.0, (10.0, 0.0));
        let (to, by) = of(&p);
        carry(&mut l, &to, by, 72);
        let now = l.text.unwrap();
        assert!((now.size - 24.0).abs() < 1e-3);
        assert!((now.angle.abs() - PI / 2.0).abs() < 1e-3, "{}", now.angle);
        assert!(middle(&now, 72).distance(to(middle(&was, 72))) < 0.1);
    }

    #[test]
    fn a_turned_round_balloon_turns_and_rulers_stay() {
        use crate::rulers::Ruler;
        let mut l = Layer::new(1, String::new(), LayerKind::Balloon, 200, 200);
        let ruler = Ruler::Line { a: Vec2::new(1.0, 2.0), b: Vec2::new(30.0, 2.0) };
        l.rulers.push(ruler.clone());
        let (from, to) = (Vec2::new(50.0, 60.0), Vec2::new(150.0, 80.0));
        let shape = BalloonShape::Box { from, to, round: 0.0, ellipse: true };
        let (black, white) = (crate::colour::Rgba::BLACK, crate::colour::Rgba::WHITE);
        l.balloons.push(crate::comic::Balloon::new(shape, 1.0, black, white));
        let p = placement((1.0, 1.0), 90.0, (0.0, 0.0));
        let (to, by) = of(&p);
        carry(&mut l, &to, by, 72);
        // about the box's middle (100, 70): as tall now as it was wide
        let (x0, y0, x1, y1) = l.balloons[0].bounds().unwrap();
        assert!((x1 - x0 - 20.0).abs() < 4.0 && (y1 - y0 - 100.0).abs() < 4.0, "{x0} {y0} {x1} {y1}");
        assert_eq!(l.rulers, [ruler]);
    }
}
