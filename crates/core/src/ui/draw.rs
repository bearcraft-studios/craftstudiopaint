//! What the interface draws, as a list of plain shapes both apps paint in order (interface units
//! from the window's top left; colours `0xAARRGGBB`), and the rectangles that take the pointer.

use super::hits::Hit;
use super::icons::Icon;
use super::theme::opaque;

/// How a text sits in its box across (it is always centred up and down).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// One thing to paint.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum Shape {
    /// A filled rectangle, its corners rounded by `radius`.
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        colour: u32,
        radius: f32,
    },
    /// A rectangle's outline `width` thick, inside its bounds.
    Outline {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        colour: u32,
        width: f32,
        radius: f32,
    },
    Line {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        colour: u32,
        width: f32,
    },
    Disc {
        x: f32,
        y: f32,
        r: f32,
        colour: u32,
    },
    /// A circle's outline, `width` thick, centred on radius `r`.
    Ring {
        x: f32,
        y: f32,
        r: f32,
        colour: u32,
        width: f32,
    },
    /// Text in the interface's font, `size` units tall (its em), in its box. With `scale_x` it is
    /// drawn that many times as wide across (its letters squeezed sideways, their height kept),
    /// about the edge or middle `align` sets it by; without, as laid out.
    Text {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        text: String,
        size: f32,
        colour: u32,
        align: Align,
        scale_x: Option<f32>,
    },
    /// Text written up its box (turned a quarter turn to the left), centred in it.
    TextUp {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        text: String,
        size: f32,
        colour: u32,
    },
    /// An icon (see `icon_mask`) tinted `colour`, filling its square box.
    Glyph {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        icon: Icon,
        colour: u32,
    },
    /// A picture the core made (see `Session::ui_image`), stretched to its box.
    Image {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        id: u64,
        version: u64,
    },
    /// A checkerboard of `cell`-unit squares (transparent areas).
    Checker {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        cell: f32,
        a: u32,
        b: u32,
    },
    /// What follows is cut to this rectangle (inside any clip already set) until `Unclip`.
    Clip {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Unclip,
}

impl Shape {
    /// The shape `k` times as big (from the window's top left).
    pub fn scale(&mut self, k: f32) {
        match self {
            Shape::Rect { x, y, w, h, radius, .. } => {
                (*x, *y, *w, *h, *radius) = (*x * k, *y * k, *w * k, *h * k, *radius * k);
            }
            Shape::Outline { x, y, w, h, width, radius, .. } => {
                (*x, *y, *w, *h, *width, *radius) = (*x * k, *y * k, *w * k, *h * k, *width * k, *radius * k);
            }
            Shape::Line { x0, y0, x1, y1, width, .. } => {
                (*x0, *y0, *x1, *y1, *width) = (*x0 * k, *y0 * k, *x1 * k, *y1 * k, *width * k);
            }
            Shape::Disc { x, y, r, .. } => (*x, *y, *r) = (*x * k, *y * k, *r * k),
            Shape::Ring { x, y, r, width, .. } => (*x, *y, *r, *width) = (*x * k, *y * k, *r * k, *width * k),
            Shape::Text { x, y, w, h, size, .. } | Shape::TextUp { x, y, w, h, size, .. } => {
                (*x, *y, *w, *h, *size) = (*x * k, *y * k, *w * k, *h * k, *size * k);
            }
            Shape::Glyph { x, y, w, h, .. } | Shape::Image { x, y, w, h, .. } | Shape::Clip { x, y, w, h } => {
                (*x, *y, *w, *h) = (*x * k, *y * k, *w * k, *h * k);
            }
            Shape::Checker { x, y, w, h, cell, .. } => {
                (*x, *y, *w, *h, *cell) = (*x * k, *y * k, *w * k, *h * k, *cell * k);
            }
            Shape::Unclip => {}
        }
    }
}

/// A rectangle, interface units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl R {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> R {
        R { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }

    /// Shrunk by `d` on every side.
    /// Every coordinate times `k`.
    pub fn scaled(&self, k: f32) -> R {
        R::new(self.x * k, self.y * k, self.w * k, self.h * k)
    }

    pub fn inset(&self, d: f32) -> R {
        R::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }

    /// The part of this rectangle inside `o`.
    pub fn intersect(&self, o: &R) -> R {
        let (x0, y0) = (self.x.max(o.x), self.y.max(o.y));
        let (x1, y1) = (self.right().min(o.right()), self.bottom().min(o.bottom()));
        R::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
    }

    /// The top `h` of it, and the rest under.
    pub fn split_top(&self, h: f32) -> (R, R) {
        let h = h.clamp(0.0, self.h);
        (R::new(self.x, self.y, self.w, h), R::new(self.x, self.y + h, self.w, self.h - h))
    }

    /// The bottom `h` of it, and the rest above.
    pub fn split_bottom(&self, h: f32) -> (R, R) {
        let h = h.clamp(0.0, self.h);
        (R::new(self.x, self.bottom() - h, self.w, h), R::new(self.x, self.y, self.w, self.h - h))
    }

    /// The left `w` of it, and the rest beside.
    pub fn split_left(&self, w: f32) -> (R, R) {
        let w = w.clamp(0.0, self.w);
        (R::new(self.x, self.y, w, self.h), R::new(self.x + w, self.y, self.w - w, self.h))
    }

    /// The right `w` of it, and the rest beside.
    pub fn split_right(&self, w: f32) -> (R, R) {
        let w = w.clamp(0.0, self.w);
        (R::new(self.right() - w, self.y, w, self.h), R::new(self.x, self.y, self.w - w, self.h))
    }

    /// A `w` × `h` rectangle centred in this one.
    pub fn centred(&self, w: f32, h: f32) -> R {
        R::new(self.x + (self.w - w) / 2.0, self.y + (self.h - h) / 2.0, w, h)
    }
}

/// How much bigger an icon's square is drawn than the ink it is asked for (our drawings' ink
/// spans about three quarters of their square; measured on the tool palette: the reference's
/// tool icons 27 px of ink at 150 %, ours 18 before).
pub const GLYPH_SCALE: f32 = 1.35;

/// The shapes of a frame being built and the rectangles that take the pointer (later ones on
/// top).
#[derive(Debug, Default)]
pub struct Out {
    pub shapes: Vec<Shape>,
    pub hits: Vec<(R, Hit)>,
    /// The curves' graphs whole, whatever a clip leaves of them (`ui::curve_edit`).
    pub graphs: Vec<(super::hits::SliderId, R)>,
    /// The texts among `shapes` set as the system's menus set theirs (see [`UiFrame::system_text`]).
    ///
    /// [`UiFrame::system_text`]: super::UiFrame::system_text
    pub system_text: Vec<u32>,
    /// The other texts among `shapes` in the system's interface face (see [`UiFrame::system_face`]).
    ///
    /// [`UiFrame::system_face`]: super::UiFrame::system_face
    pub system_face: Vec<u32>,
    /// The clips set, innermost last.
    clips: Vec<R>,
    /// How large the canvas's handles are drawn (none: the middle size; see
    /// `Editor::handle_scale`).
    pub handles: Option<f32>,
    /// The selection's border is left out (see `build::over_canvas`).
    pub no_border: bool,
    /// Where the selection's border is among `shapes`.
    pub border: std::ops::Range<usize>,
    /// Which of `shapes` are what the tools show over the canvas.
    #[cfg(test)]
    pub over: std::ops::Range<usize>,
}

impl Out {
    /// None yet, the selection's border to be left out.
    pub fn without_border() -> Out {
        Out { no_border: true, ..Out::default() }
    }

    /// How large a handle on the canvas is drawn, beside the middle size.
    pub fn handle(&self) -> f32 {
        self.handles.unwrap_or(1.0)
    }

    pub fn rect(&mut self, r: R, rgb: u32) {
        self.rect_a(r, opaque(rgb), 0.0);
    }

    pub fn round(&mut self, r: R, rgb: u32, radius: f32) {
        self.rect_a(r, opaque(rgb), radius);
    }

    /// `fill` in a rim `line` thick, both rounded: the rim by `radius`, the fill by `inner`.
    pub fn rimmed(&mut self, r: R, rim: u32, fill: u32, line: f32, radius: f32, inner: f32) {
        self.round(r, rim, radius);
        self.round(r.inset(line), fill, inner);
    }

    /// A rectangle in an `0xAARRGGBB` colour.
    pub fn rect_a(&mut self, r: R, argb: u32, radius: f32) {
        if r.w > 0.0 && r.h > 0.0 {
            self.shapes.push(Shape::Rect { x: r.x, y: r.y, w: r.w, h: r.h, colour: argb, radius });
        }
    }

    /// A rectangle whose edges fall between the device's pixels, `pixel` units each: the pixels it
    /// covers in part drawn as strongly as it covers them (the apps put a plain rectangle's edges on
    /// whole pixels).
    pub fn soft_rect(&mut self, r: R, rgb: u32, pixel: f32) {
        // along one side: the part pixel before the whole ones, those, and the part one after, each
        // with how much of it is covered
        let parts = |from: f32, to: f32| {
            let (a, b) = (from / pixel, to / pixel);
            let (first, last) = ((a - 1e-3).ceil(), (b + 1e-3).floor());
            if last < first {
                // (within one pixel)
                return [(a.floor(), 1.0, b - a), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)];
            }
            [(first - 1.0, 1.0, first - a), (first, last - first, 1.0), (last, 1.0, b - last)]
        };
        for (y, h, down) in parts(r.y, r.bottom()) {
            for (x, w, across) in parts(r.x, r.right()) {
                let covered = down * across;
                if covered > 0.01 && w > 0.0 && h > 0.0 {
                    let at = R::new(x * pixel, y * pixel, w * pixel, h * pixel);
                    self.rect_a(at, super::theme::with_alpha(rgb, covered), 0.0);
                }
            }
        }
    }

    pub fn outline(&mut self, r: R, rgb: u32, width: f32, radius: f32) {
        self.shapes.push(Shape::Outline { x: r.x, y: r.y, w: r.w, h: r.h, colour: opaque(rgb), width, radius });
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: u32, width: f32) {
        self.line_a(x0, y0, x1, y1, opaque(rgb), width);
    }

    pub fn line_a(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, argb: u32, width: f32) {
        self.shapes.push(Shape::Line { x0, y0, x1, y1, colour: argb, width });
    }

    /// A horizontal line one unit thick along the top of `y`.
    pub fn hline(&mut self, x0: f32, x1: f32, y: f32, rgb: u32) {
        self.rect(R::new(x0, y, x1 - x0, 1.0), rgb);
    }

    /// A vertical line one unit thick along the left of `x`.
    pub fn vline(&mut self, x: f32, y0: f32, y1: f32, rgb: u32) {
        self.rect(R::new(x, y0, 1.0, y1 - y0), rgb);
    }

    pub fn disc(&mut self, x: f32, y: f32, r: f32, rgb: u32) {
        self.shapes.push(Shape::Disc { x, y, r, colour: opaque(rgb) });
    }

    pub fn ring(&mut self, x: f32, y: f32, r: f32, rgb: u32, width: f32) {
        self.shapes.push(Shape::Ring { x, y, r, colour: opaque(rgb), width });
    }

    pub fn text(&mut self, r: R, text: impl Into<String>, size: f32, rgb: u32, align: Align) {
        self.text_scaled(r, text.into(), size, rgb, align, None);
    }

    /// Text in the system's interface face, as [`Out::text`] sets it: a title, a tab's name, a tip
    /// (every other word of the app's own is in the words' face, the menus' lines marked by
    /// [`Out::system_text_since`]). Measure it with `build::text_width_unkerned`.
    pub fn system_words(&mut self, r: R, text: impl Into<String>, size: f32, rgb: u32, align: Align) {
        self.system_face.push(self.shapes.len() as u32);
        self.text(r, text, size, rgb, align);
    }

    /// Text squeezed sideways into `room` units across where it is wider (its letters keep their
    /// height; it is never stretched), set by `align` in `r` as [`Out::text`] sets it.
    pub fn text_fitted(&mut self, r: R, text: impl Into<String>, size: f32, rgb: u32, align: Align, room: f32) {
        let text = text.into();
        let k = fit_across(super::build::text_width(&text, size), room);
        self.text_scaled(r, text, size, rgb, align, k);
    }

    fn text_scaled(&mut self, r: R, text: String, size: f32, rgb: u32, align: Align, scale_x: Option<f32>) {
        self.shapes.push(Shape::Text {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            text,
            size,
            colour: opaque(rgb),
            align,
            scale_x,
        });
    }

    /// Text written up `r`, centred in it.
    pub fn text_up(&mut self, r: R, text: impl Into<String>, size: f32, rgb: u32) {
        self.shapes.push(Shape::TextUp {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            text: text.into(),
            size,
            colour: opaque(rgb),
        });
    }

    /// `icon` `size` units square, centred in `r`.
    pub fn icon(&mut self, r: R, icon: Icon, size: f32, rgb: u32) {
        // `size` is how far the drawing's ink reaches (measured: the reference's icons fill their
        // slot; our drawings keep a margin inside their 24-unit square)
        let size = size * GLYPH_SCALE;
        let b = r.centred(size, size);
        self.shapes.push(Shape::Glyph { x: b.x, y: b.y, w: b.w, h: b.h, icon, colour: opaque(rgb) });
    }

    pub fn image(&mut self, r: R, id: u64, version: u64) {
        self.shapes.push(Shape::Image { x: r.x, y: r.y, w: r.w, h: r.h, id, version });
    }

    pub fn checker(&mut self, r: R, cell: f32, a: u32, b: u32) {
        self.shapes.push(Shape::Checker { x: r.x, y: r.y, w: r.w, h: r.h, cell, a: opaque(a), b: opaque(b) });
    }

    /// Cuts what follows to `r` (within the clip already set).
    pub fn clip(&mut self, r: R) {
        let r = self.clips.last().map_or(r, |c| r.intersect(c));
        self.clips.push(r);
        self.shapes.push(Shape::Clip { x: r.x, y: r.y, w: r.w, h: r.h });
    }

    pub fn unclip(&mut self) {
        self.clips.pop();
        match self.clips.last() {
            Some(c) => self.shapes.push(Shape::Clip { x: c.x, y: c.y, w: c.w, h: c.h }),
            None => self.shapes.push(Shape::Unclip),
        }
    }

    /// The texts drawn since shape `from` are set as the system's menus set theirs.
    pub fn system_text_since(&mut self, from: usize) {
        let texts = self.shapes.iter().enumerate().skip(from).filter(|(_, s)| matches!(s, Shape::Text { .. }));
        self.system_text.extend(texts.map(|(i, _)| i as u32));
    }

    /// `r` takes the pointer for `hit` (only the part inside the clip set).
    pub fn hit(&mut self, r: R, hit: Hit) {
        let r = self.clips.last().map_or(r, |c| r.intersect(c));
        if r.w > 0.0 && r.h > 0.0 {
            self.hits.push((r, hit));
        }
    }

    /// The topmost hit at (`x`, `y`) and its rectangle.
    pub fn hit_at(hits: &[(R, Hit)], x: f32, y: f32) -> Option<(R, Hit)> {
        hits.iter().rev().find(|(r, _)| r.contains(x, y)).copied()
    }
}

/// How much narrower text `width` across is drawn to fit `room`: none where it fits already (or
/// either isn't a width).
pub fn fit_across(width: f32, room: f32) -> Option<f32> {
    (width.is_finite() && room.is_finite() && room > 0.0 && width > room).then(|| room / width)
}

/// The colour `0xRRGGBB` `shapes` paint at (x, y), laid in order over `under` (what shows beneath
/// them there). Lettering, icons and pictures are passed over: what is under them counts.
pub fn colour_at(shapes: &[Shape], x: f32, y: f32, under: u32) -> u32 {
    let over = |dst: u32, argb: u32| -> u32 {
        let a = argb >> 24;
        let mix = |s: u32| {
            let (c, d) = ((argb >> s) & 0xFF, (dst >> s) & 0xFF);
            ((c * a + d * (255 - a) + 127) / 255) << s
        };
        mix(16) | mix(8) | mix(0)
    };
    let mut clips: Vec<R> = Vec::new();
    let mut out = under & 0xFF_FFFF;
    for s in shapes {
        let inside = clips.last().is_none_or(|c| c.contains(x, y));
        let paint = match *s {
            Shape::Clip { x: cx, y: cy, w, h } => {
                clips.push(R::new(cx, cy, w, h));
                None
            }
            // each clip shape sets the clip (a nested one's end sets the outer one again), an
            // unclip lifts it all, as the renderers take them
            Shape::Unclip => {
                clips.clear();
                None
            }
            _ if !inside => None,
            Shape::Rect { x: rx, y: ry, w, h, colour, radius } => {
                // a rounded corner leaves out what lies past its circle
                let k = radius.min(w / 2.0).min(h / 2.0).max(0.0);
                let (qx, qy) = ((x - rx - k).min(rx + w - k - x), (y - ry - k).min(ry + h - k - y));
                let corner = qx < 0.0 && qy < 0.0 && qx.hypot(qy) > k;
                (R::new(rx, ry, w, h).contains(x, y) && !corner).then_some(colour)
            }
            Shape::Outline { x: rx, y: ry, w, h, colour, width, .. } => {
                let r = R::new(rx, ry, w, h);
                (r.contains(x, y) && !r.inset(width).contains(x, y)).then_some(colour)
            }
            Shape::Line { x0, y0, x1, y1, colour, width } => {
                let (dx, dy) = (x1 - x0, y1 - y0);
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 { (((x - x0) * dx + (y - y0) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                ((x - x0 - t * dx).hypot(y - y0 - t * dy) <= width / 2.0).then_some(colour)
            }
            Shape::Disc { x: cx, y: cy, r, colour } => ((x - cx).hypot(y - cy) <= r).then_some(colour),
            Shape::Ring { x: cx, y: cy, r, colour, width } => {
                (((x - cx).hypot(y - cy) - r).abs() <= width / 2.0).then_some(colour)
            }
            Shape::Checker { x: rx, y: ry, w, h, cell, a, b } => R::new(rx, ry, w, h).contains(x, y).then(|| {
                let c = cell.max(1e-3);
                let (i, j) = (((x - rx) / c) as i64, ((y - ry) / c) as i64);
                if (i + j) % 2 == 0 { a } else { b }
            }),
            Shape::Text { .. } | Shape::TextUp { .. } | Shape::Glyph { .. } | Shape::Image { .. } => None,
        };
        if let Some(c) = paint {
            out = over(out, c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangles_split_and_clip() {
        let r = R::new(10.0, 20.0, 100.0, 50.0);
        let (top, rest) = r.split_top(20.0);
        assert_eq!((top, rest), (R::new(10.0, 20.0, 100.0, 20.0), R::new(10.0, 40.0, 100.0, 30.0)));
        let (right, left) = r.split_right(30.0);
        assert_eq!((right.x, left.w), (80.0, 70.0));
        assert_eq!(r.centred(10.0, 10.0), R::new(55.0, 40.0, 10.0, 10.0));
        assert!(r.contains(10.0, 20.0) && !r.contains(110.0, 20.0));
        let mut out = Out::default();
        out.clip(R::new(0.0, 0.0, 50.0, 50.0));
        out.hit(r, Hit::Block);
        out.unclip();
        assert_eq!(out.hits[0].0, R::new(10.0, 20.0, 40.0, 30.0));
        assert_eq!(out.shapes.last(), Some(&Shape::Unclip));
        assert_eq!(Out::hit_at(&out.hits, 20.0, 30.0).map(|h| h.1), Some(Hit::Block));
        assert_eq!(Out::hit_at(&out.hits, 60.0, 30.0), None);
    }

    #[test]
    fn text_wider_than_its_room_is_squeezed_sideways_into_it() {
        // only narrower, never stretched, and nothing for a room or width that isn't one
        assert_eq!(fit_across(80.0, 60.0), Some(0.75));
        assert_eq!(fit_across(60.0, 60.0), None);
        assert_eq!(fit_across(40.0, 60.0), None);
        assert_eq!(fit_across(80.0, 0.0), None);
        assert_eq!(fit_across(f32::NAN, 60.0), None);
        let mut out = Out::default();
        let b = R::new(10.0, 10.0, 200.0, 20.0);
        let wide = super::super::build::text_width("System:", 12.0);
        assert!(wide > 20.0, "{wide}");
        out.text_fitted(b, "System:", 12.0, 0xFFFFFF, Align::Left, wide * 0.8);
        out.text_fitted(b, "System:", 12.0, 0xFFFFFF, Align::Right, wide + 1.0);
        out.text(b, "System:", 12.0, 0xFFFFFF, Align::Centre);
        let scales: Vec<_> = out
            .shapes
            .iter()
            .map(|s| match s {
                Shape::Text { scale_x, .. } => *scale_x,
                _ => panic!("{s:?}"),
            })
            .collect();
        assert_eq!(scales.len(), 3);
        // fitted, the text is exactly as wide as its room
        let k = scales[0].expect("squeezed");
        assert!((wide * k - wide * 0.8).abs() < 1e-3, "{k}");
        assert_eq!(&scales[1..], &[None, None]);
        // scaling the whole frame keeps the squeeze (a ratio)
        let mut s = out.shapes[0].clone();
        s.scale(1.5);
        assert!(matches!(s, Shape::Text { scale_x: Some(q), w, .. } if q == k && w == 300.0));
    }

    #[test]
    fn the_colour_shown_is_read_from_the_shapes_in_order() {
        let mut out = Out::default();
        out.rect(R::new(0.0, 0.0, 100.0, 100.0), 0x202020);
        out.round(R::new(10.0, 10.0, 40.0, 40.0), 0xFF0000, 10.0);
        out.text(R::new(10.0, 10.0, 40.0, 40.0), "A", 12.0, 0xFFFFFF, Align::Left);
        out.clip(R::new(60.0, 0.0, 40.0, 50.0));
        out.rect(R::new(50.0, 0.0, 50.0, 100.0), 0x00FF00);
        out.unclip();
        out.rect_a(R::new(0.0, 60.0, 50.0, 40.0), 0x8000_00FF, 0.0);
        out.disc(80.0, 80.0, 5.0, 0xFFFFFF);
        let at = |x, y| colour_at(&out.shapes, x, y, 0x123456);
        assert_eq!(at(200.0, 200.0), 0x123456);
        assert_eq!(at(5.0, 5.0), 0x202020);
        // the rounded rectangle's middle (its letter passed over), and its corner left out
        assert_eq!(at(30.0, 30.0), 0xFF0000);
        assert_eq!(at(11.0, 11.0), 0x202020);
        // the green cut to its clip
        assert_eq!(at(70.0, 20.0), 0x00FF00);
        assert_eq!(at(55.0, 20.0), 0x202020);
        assert_eq!(at(70.0, 70.0), 0x202020);
        // half-see-through blue over the grey, a disc over all
        assert_eq!(at(20.0, 70.0), 0x101090);
        assert_eq!(at(80.0, 80.0), 0xFFFFFF);
    }
}
