//! Changes to the whole canvas (the Edit menu, as measured): its size changed about a reference
//! point (the paper growing with it), its resolution changed (every picture resampled, every
//! shape scaled), turned by quarter turns or mirrored. Every layer's pictures, masks and shapes
//! (vector lines, gradients, text, rulers, frames) go with it.

use std::sync::Arc;

use crate::document::{Document, Layer, LayerId, LayerKind};
use crate::geom::{IRect, Vec2};
use crate::raster::{Raster, Reading, TILE, TILE_BYTES};
use crate::text::{CIRCLE_MAX, CIRCLE_MIN, TextBox};
use crate::transform::{Interp, Placement};

/// A quarter turn or a mirror of the whole canvas (Edit › Rotate/Flip canvas, measured order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Clockwise,
    Half,
    Anticlockwise,
    FlipHorizontal,
    FlipVertical,
}

impl Turn {
    pub const ALL: [Turn; 5] =
        [Turn::Clockwise, Turn::Half, Turn::Anticlockwise, Turn::FlipHorizontal, Turn::FlipVertical];

    /// Its menu item's name.
    pub fn label(self) -> &'static str {
        match self {
            Turn::Clockwise => "Rotate by 90 Degrees Clockwise",
            Turn::Half => "Rotate 180",
            Turn::Anticlockwise => "Rotate by 90 Degrees Counterclockwise",
            Turn::FlipHorizontal => "Flip Horizontal",
            Turn::FlipVertical => "Flip Vertical",
        }
    }

    /// Its undo step's name (measured: "Rotate Canvas by 90 Degrees Clockwise").
    pub fn step(self) -> &'static str {
        match self {
            Turn::Clockwise => "Rotate Canvas by 90 Degrees Clockwise",
            Turn::Half => "Rotate Canvas 180",
            Turn::Anticlockwise => "Rotate Canvas by 90 Degrees Counterclockwise",
            Turn::FlipHorizontal => "Flip Canvas Horizontally",
            Turn::FlipVertical => "Flip Canvas Vertically",
        }
    }

    /// Whether it swaps the canvas's width and height.
    pub fn swaps(self) -> bool {
        matches!(self, Turn::Clockwise | Turn::Anticlockwise)
    }

    /// The turn that takes this one back.
    fn back(self) -> Turn {
        match self {
            Turn::Clockwise => Turn::Anticlockwise,
            Turn::Anticlockwise => Turn::Clockwise,
            Turn::Half | Turn::FlipHorizontal | Turn::FlipVertical => self,
        }
    }

    /// Where pixel (`x`, `y`) of a `w` × `h` picture goes.
    fn pixel(self, x: u32, y: u32, w: u32, h: u32) -> (u32, u32) {
        match self {
            Turn::Clockwise => (h - 1 - y, x),
            Turn::Half => (w - 1 - x, h - 1 - y),
            Turn::Anticlockwise => (y, w - 1 - x),
            Turn::FlipHorizontal => (w - 1 - x, y),
            Turn::FlipVertical => (x, h - 1 - y),
        }
    }

    /// Where canvas point `p` of a `w` × `h` canvas goes.
    pub fn point(self, p: Vec2, w: f32, h: f32) -> Vec2 {
        match self {
            Turn::Clockwise => Vec2::new(h - p.y, p.x),
            Turn::Half => Vec2::new(w - p.x, h - p.y),
            Turn::Anticlockwise => Vec2::new(p.y, w - p.x),
            Turn::FlipHorizontal => Vec2::new(w - p.x, p.y),
            Turn::FlipVertical => Vec2::new(p.x, h - p.y),
        }
    }
}

/// A picture turned or mirrored whole (exactly, pixel for pixel).
pub fn turn_raster(r: &Raster, turn: Turn) -> Raster {
    let (w, h) = (r.width(), r.height());
    let (nw, nh) = if turn.swaps() { (h, w) } else { (w, h) };
    // each new tile from the pixels that come to it
    let back = turn.back();
    let mut out = Raster::by_tile(nw, nh, |tx, ty| {
        let (x0, y0) = (tx * TILE, ty * TILE);
        let (x1, y1) = ((x0 + TILE).min(nw), (y0 + TILE).min(nh));
        let (a, b) = (back.pixel(x0, y0, nw, nh), back.pixel(x1 - 1, y1 - 1, nw, nh));
        let from = |a: u32, b: u32| (a.min(b) / TILE, a.max(b) / TILE);
        let ((c0, c1), (r0, r1)) = (from(a.0, b.0), from(a.1, b.1));
        // (up to four of the old ones)
        let tiles: Vec<Option<Reading>> = (r0..=r1)
            .flat_map(|r| (c0..=c1).map(move |c| (c, r)))
            .map(|(c, r_)| r.tile(c, r_).map(|t| t.px.read()))
            .collect();
        if tiles.iter().all(Option::is_none) {
            return None;
        }
        let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
        for y in y0..y1 {
            for x in x0..x1 {
                let (ox, oy) = back.pixel(x, y, nw, nh);
                let tile = ((oy / TILE - r0) * (c1 - c0 + 1) + ox / TILE - c0) as usize;
                let at = (((oy % TILE) * TILE + ox % TILE) * 4) as usize;
                let to = (((y - y0) * TILE + x - x0) * 4) as usize;
                if let (Some(Some(from)), Some(to)) = (tiles.get(tile), px.get_mut(to..to + 4))
                    && let Some(from) = from.get(at..at + 4)
                {
                    to.copy_from_slice(from);
                }
            }
        }
        Some(px)
    });
    // what is kept off the edges goes round with it
    let side = TILE as i32;
    for ((tx, ty), tile) in r.off_tiles() {
        for (i, p) in tile.px.read().as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (tx * side + i as i32 % side, ty * side + i as i32 / side);
            let on = x >= 0 && y >= 0 && x < w as i32 && y < h as i32;
            if p[3] > 0 && !on {
                let q = turn.point(Vec2::new(x as f32 + 0.5, y as f32 + 0.5), w as f32, h as f32);
                out.set_pixel_at(q.x.floor() as i32, q.y.floor() as i32, *p);
            }
        }
    }
    out
}

/// A picture resampled to `w` × `h` (its whole area stretched onto the new one).
pub fn resample_raster(r: &Raster, w: u32, h: u32, interp: Interp) -> Raster {
    if (r.width(), r.height()) == (w, h) {
        return r.clone();
    }
    let (ow, oh) = (r.width() as f32, r.height() as f32);
    let mut p = Placement::new([0.0, 0.0, ow, oh]);
    p.quad =
        Some([Vec2::new(0.0, 0.0), Vec2::new(w as f32, 0.0), Vec2::new(w as f32, h as f32), Vec2::new(0.0, h as f32)]);
    // (the tiles it opens go with it, not with the layer)
    crate::transform::place(&r.apart(), &Raster::new(w, h), &p, interp)
}

/// The 3D layers' views (on a canvas of `w` x `h`) moved with the canvas by `f` (see
/// [`crate::scene3d::Scene::canvas_mapped`]).
pub fn map_spaces(list: &mut [Layer], (w, h): (u32, u32), f: &dyn Fn(Vec2) -> Vec2, scale: f32) {
    for l in list {
        if let Some(s) = l.scene.as_mut() {
            s.canvas_mapped(w, h, f, scale);
        }
        map_spaces(&mut l.children, (w, h), f, scale);
    }
}

/// Every shape the layers keep (vector lines, gradients, text boxes, rulers, frames) moved by
/// `f`, sizes (lines' widths, text sizes, frame lines) times `scale`.
pub fn map_shapes(list: &mut [Layer], f: &dyn Fn(Vec2) -> Vec2, scale: f32) {
    for l in list {
        for s in &mut l.strokes {
            let s = Arc::make_mut(s);
            s.move_held(f);
            for p in &mut s.path {
                let q = f(Vec2::new(p.x, p.y));
                p.x = q.x;
                p.y = q.y;
            }
            if (scale - 1.0).abs() > 1e-6 {
                let size = s.settings.size_px() * scale;
                Arc::make_mut(&mut s.settings).set_size_px(size);
            }
        }
        if let Some(g) = l.gradient.as_mut() {
            let (a, b) = (f(Vec2::new(g.start.0, g.start.1)), f(Vec2::new(g.end.0, g.end.1)));
            g.start = (a.x, a.y);
            g.end = (b.x, b.y);
        }
        for t in l.text.iter_mut().chain(&mut l.texts) {
            let q = f(Vec2::new(t.x, t.y));
            t.x = q.x;
            t.y = q.y;
            if (scale - 1.0).abs() > 1e-6 {
                scale_points(t, scale);
                t.frame = t.frame.map(|(w, h)| (w * scale, h * scale));
                for c in t.circle.iter_mut().chain(&mut t.circle_kept) {
                    c.radius = (c.radius * scale).clamp(CIRCLE_MIN, CIRCLE_MAX);
                }
            }
        }
        for r in &mut l.rulers {
            *r = r.mapped(f);
        }
        if let Some(fr) = l.frame.as_mut() {
            for frame in &mut fr.frames {
                for p in frame.iter_mut() {
                    *p = f(*p);
                }
            }
            fr.width = crate::frames::clean_width(fr.width * scale);
        }
        for b in &mut l.balloons {
            let mut m = b.mapped(f);
            m.line = (m.line * scale).clamp(0.1, 1000.0);
            for t in &mut m.tails {
                t.width = (t.width * scale).clamp(0.0, 10_000.0);
            }
            *b = m;
        }
        if let Some(m) = l.material.as_mut() {
            m.centre = f(m.centre);
            m.scale_x = (m.scale_x * scale).clamp(0.01, 100_000.0);
            m.scale_y = (m.scale_y * scale).clamp(0.01, 100_000.0);
        }
        if let Some(s) = l.streams.as_mut() {
            let c = f(s.centre);
            let corner = f(s.centre + s.radii);
            s.centre = c;
            s.radii = Vec2::new((corner.x - c.x).abs(), (corner.y - c.y).abs());
            for p in &mut s.points {
                *p = f(*p);
            }
            s.settings.size = (s.settings.size * scale).max(0.1);
        }
        map_shapes(&mut l.children, f, scale);
    }
}

/// What `t` measures in points, times `k`.
fn scale_points(t: &mut TextBox, k: f32) {
    t.size *= k;
    for c in &mut t.styles {
        c.size *= k;
    }
    for r in &mut t.readings {
        r.space *= k;
        r.adjust *= k;
        r.distance *= k;
    }
}

/// The texts' sizes in points for a resolution `k` times lower: as many pixels as before.
fn text_points(list: &mut [Layer], k: f32) {
    for l in list {
        for t in l.text.iter_mut().chain(&mut l.texts) {
            scale_points(t, k);
        }
        text_points(&mut l.children, k);
    }
}

/// Draws the vector, text and frame layers again from their shapes.
fn redraw_all(doc: &mut Document) {
    let mut ids = Vec::new();
    fn walk(list: &[Layer], out: &mut Vec<(LayerId, LayerKind, bool)>) {
        for l in list {
            out.push((l.id, l.kind, l.frame.is_some()));
            walk(&l.children, out);
        }
    }
    walk(&doc.layers, &mut ids);
    for (id, kind, frame) in ids {
        if frame {
            doc.refresh_frame(id);
        } else if kind.drawn() {
            doc.redraw(id);
        }
    }
}

/// The canvas made `width` × `height` about reference point `anchor` (0, 1, 2 across and down:
/// left / middle / right, top / middle / bottom; measured: the middle at first, a canvas made
/// 100 px wider growing 50 px each side); what lies off the new canvas is cut away, the paper
/// grows with it.
pub fn resized(doc: &Document, width: u32, height: u32, anchor: (u8, u8)) -> Document {
    let place = |old: u32, new: u32, a: u8| -> i32 {
        let d = old as i64 - new as i64;
        match a {
            0 => 0,
            2 => d as i32,
            _ => (d / 2) as i32,
        }
    };
    let x0 = place(doc.width, width, anchor.0);
    let y0 = place(doc.height, height, anchor.1);
    doc.cropped(IRect::new(x0, y0, x0 + width as i32, y0 + height as i32))
}

/// The canvas resampled to `width` × `height` at `dpi` (Edit › Change Image Resolution): every
/// picture and mask stretched, every shape scaled; the vector, text and frame layers drawn again.
pub fn resampled(doc: &Document, width: u32, height: u32, dpi: u32, interp: Interp) -> Document {
    let (sx, sy) = (width as f32 / doc.width.max(1) as f32, height as f32 / doc.height.max(1) as f32);
    fn pictures(list: &mut [Layer], w: u32, h: u32, interp: Interp) {
        for l in list {
            // (a space read but not known has only its picture)
            if l.frame.is_none() && (!l.kind.drawn() || l.scene.as_ref().is_some_and(|s| s.foreign)) {
                l.pixels = resample_raster(&l.pixels, w, h, interp);
            } else {
                l.pixels = Raster::new(w, h);
            }
            if let Some(m) = l.mask.as_mut() {
                m.hidden = resample_raster(&m.hidden, w, h, interp);
            }
            pictures(&mut l.children, w, h, interp);
        }
    }
    let mut layers = doc.layers.clone();
    pictures(&mut layers, width, height, interp);
    map_shapes(&mut layers, &|p| Vec2::new(p.x * sx, p.y * sy), (sx * sy).sqrt());
    // (a point is more pixels at a higher resolution: the text grows with the canvas alone)
    text_points(&mut layers, doc.dpi.max(1) as f32 / dpi.max(1) as f32);
    map_spaces(&mut layers, (doc.width, doc.height), &|p| Vec2::new(p.x * sx, p.y * sy), (sx * sy).sqrt());
    let mut out = Document::from_parts(width, height, dpi, doc.paper, layers);
    out.basic = doc.basic;
    out.kept = doc.kept.as_ref().map(crate::document::Kept::reshaped);
    out.comps = doc.comps.clone();
    // an animation's timelines stay, its output frame scaled with the canvas
    out.animation = doc.animation.clone().map(|mut a| {
        a.frame = a.frame.map(|f| crate::geom::IRect {
            x0: (f.x0 as f32 * sx).round() as i32,
            y0: (f.y0 as f32 * sy).round() as i32,
            x1: (f.x1 as f32 * sx).round() as i32,
            y1: (f.y1 as f32 * sy).round() as i32,
        });
        a.follow_canvas(&|p| Vec2::new(p.x * sx, p.y * sy), false, false);
        a
    });
    redraw_all(&mut out);
    out.show_frame();
    out
}

/// Whether any layer is a text layer (turning the canvas makes them raster layers first, after
/// asking: measured).
pub fn has_text(doc: &Document) -> bool {
    fn any(list: &[Layer]) -> bool {
        list.iter().any(|l| {
            l.kind == LayerKind::Text || (l.kind == LayerKind::Balloon && l.text.is_some()) || any(&l.children)
        })
    }
    any(&doc.layers)
}

/// The canvas turned or mirrored (Edit › Rotate/Flip canvas): every picture and mask turned
/// exactly, every shape moved with it; text layers become raster layers of what they show.
pub fn turned(doc: &Document, turn: Turn) -> Document {
    let (w, h) = (doc.width as f32, doc.height as f32);
    fn pictures(list: &mut [Layer], turn: Turn) {
        for l in list {
            if l.kind == LayerKind::Text || (l.kind == LayerKind::Balloon && l.text.is_some()) {
                l.kind = LayerKind::Raster;
                l.text = None;
                l.balloons.clear();
            }
            l.pixels = turn_raster(&l.pixels, turn);
            if let Some(m) = l.mask.as_mut() {
                m.hidden = turn_raster(&m.hidden, turn);
            }
            pictures(&mut l.children, turn);
        }
    }
    let mut layers = doc.layers.clone();
    pictures(&mut layers, turn);
    map_shapes(&mut layers, &|p| turn.point(p, w, h), 1.0);
    map_spaces(&mut layers, (doc.width, doc.height), &|p| turn.point(p, w, h), 1.0);
    let (nw, nh) = if turn.swaps() { (doc.height, doc.width) } else { (doc.width, doc.height) };
    let mut out = Document::from_parts(nw, nh, doc.dpi, doc.paper, layers);
    out.basic = doc.basic;
    out.kept = doc.kept.as_ref().map(crate::document::Kept::reshaped);
    out.comps = doc.comps.clone();
    // an animation's timelines stay (its output frame left as it was: GUESS)
    out.animation = doc.animation.clone();
    if let Some(a) = out.animation.as_mut() {
        a.follow_canvas(
            &|p| turn.point(p, w, h),
            turn.swaps(),
            matches!(turn, Turn::FlipHorizontal | Turn::FlipVertical),
        );
    }
    out.show_frame();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colour::Rgba;
    use crate::rulers::Ruler;

    fn doc_with_dot() -> (Document, LayerId) {
        let mut d = Document::new(40, 20, 72);
        let id = d.layers[0].id;
        d.layer_mut(id).unwrap().pixels.set_pixel(3, 2, [255, 0, 0, 255]);
        (d, id)
    }

    #[test]
    fn a_picture_turns_by_the_tile_and_every_pixel_lands_where_it_should() {
        let (w, h) = (150, 203);
        let mut r = Raster::new(w, h);
        // (a corner tile left empty)
        for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| *x > 63 || *y > 63) {
            r.set_pixel(x, y, [x as u8, y as u8, 9, 255]);
        }
        let r = r.shifted(5, -9);
        for turn in [Turn::Clockwise, Turn::Half, Turn::Anticlockwise, Turn::FlipHorizontal, Turn::FlipVertical] {
            let before = crate::raster::SINGLY.with(std::cell::Cell::get);
            let on = {
                let mut on = r.clone();
                on.drop_off();
                turn_raster(&on, turn)
            };
            assert_eq!(crate::raster::SINGLY.with(std::cell::Cell::get), before, "no pixel turned one by one");
            let whole = turn_raster(&r, turn);
            for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
                let (nx, ny) = turn.pixel(x, y, w, h);
                assert_eq!((on.pixel(nx, ny), whole.pixel(nx, ny)), (r.pixel(x, y), r.pixel(x, y)), "{turn:?} {x} {y}");
            }
            assert!(turn_raster(&whole, turn.back()) == r, "{turn:?} and back, what lies off the edges too");
        }
    }

    #[test]
    fn quarter_turns_and_mirrors_move_every_pixel_and_shape_exactly() {
        let (mut d, id) = doc_with_dot();
        d.layer_mut(id).unwrap().rulers.push(Ruler::Line { a: Vec2::new(0.0, 0.0), b: Vec2::new(10.0, 0.0) });
        let t = turned(&d, Turn::Clockwise);
        assert_eq!(t.size(), (20, 40));
        let l = t.layer(id).unwrap();
        // (3, 2) of 40 × 20 turned clockwise: (20 - 1 - 2, 3)
        assert_eq!(l.pixels.pixel(17, 3), [255, 0, 0, 255]);
        assert_eq!(l.rulers[0], Ruler::Line { a: Vec2::new(20.0, 0.0), b: Vec2::new(20.0, 10.0) });
        // four quarter turns, and two mirrors, come back to the start
        let mut back = d.clone();
        for _ in 0..4 {
            back = turned(&back, Turn::Clockwise);
        }
        assert_eq!(back.layer(id).unwrap().pixels.pixel(3, 2), [255, 0, 0, 255]);
        assert_eq!(back.layer(id).unwrap().rulers, d.layer(id).unwrap().rulers);
        let m = turned(&turned(&d, Turn::FlipHorizontal), Turn::FlipHorizontal);
        assert_eq!(m.layer(id).unwrap().pixels.pixel(3, 2), [255, 0, 0, 255]);
        assert_eq!(turned(&d, Turn::FlipVertical).layer(id).unwrap().pixels.pixel(3, 17), [255, 0, 0, 255]);
        let a = turned(&d, Turn::Anticlockwise);
        assert_eq!(a.layer(id).unwrap().pixels.pixel(2, 36), [255, 0, 0, 255]);
        assert_eq!(turned(&d, Turn::Half).layer(id).unwrap().pixels.pixel(36, 17), [255, 0, 0, 255]);
    }

    #[test]
    fn turning_makes_text_layers_raster_and_resizing_keeps_the_middle() {
        let mut d = Document::new(64, 64, 72);
        let one = d.layers[0].id;
        let mut tb = crate::text::TextBox::new("A", 4.0, 4.0, 20.0, Rgba::BLACK);
        tb.font.clear();
        let text = d.add_text(Some(one), tb);
        assert!(has_text(&d));
        let t = turned(&d, Turn::Half);
        assert!(!has_text(&t) && t.layer(text).is_some_and(|l| l.kind == LayerKind::Raster && !l.pixels.is_clear()));
        // measured: 100 px wider about the middle grows 50 px each side
        let (d, id) = doc_with_dot();
        let r = resized(&d, 140, 20, (1, 1));
        assert_eq!(r.size(), (140, 20));
        assert_eq!(r.layer(id).unwrap().pixels.pixel(53, 2), [255, 0, 0, 255]);
        // the top left kept: nothing moves; the bottom right: everything moves by the growth
        assert_eq!(resized(&d, 50, 30, (0, 0)).layer(id).unwrap().pixels.pixel(3, 2), [255, 0, 0, 255]);
        assert_eq!(resized(&d, 50, 30, (2, 2)).layer(id).unwrap().pixels.pixel(13, 12), [255, 0, 0, 255]);
        // smaller: what lies off it goes
        assert!(resized(&d, 10, 10, (2, 2)).layer(id).unwrap().pixels.is_clear());
    }

    #[test]
    fn a_new_resolution_stretches_pictures_and_scales_shapes() {
        let mut d = Document::new(40, 40, 72);
        let id = d.layers[0].id;
        {
            let l = d.layer_mut(id).unwrap();
            for y in 10..20 {
                for x in 10..20 {
                    l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
            l.rulers.push(Ruler::Line { a: Vec2::new(10.0, 10.0), b: Vec2::new(20.0, 10.0) });
        }
        let r = resampled(&d, 80, 80, 144, Interp::Average);
        assert_eq!((r.size(), r.dpi), ((80, 80), 144));
        let l = r.layer(id).unwrap();
        assert_eq!(l.pixels.pixel(30, 30)[3], 255);
        assert_eq!(l.pixels.pixel(10, 10)[3], 0);
        assert_eq!(l.rulers[0], Ruler::Line { a: Vec2::new(20.0, 20.0), b: Vec2::new(40.0, 20.0) });
        let b = l.pixels.painted_bounds();
        assert!((b.x0 - 20).abs() <= 2 && (b.x1 - 40).abs() <= 2, "{b:?}");
        assert!(l.pixels.pixel(18, 30)[3] < 40 && l.pixels.pixel(21, 30)[3] > 200);
    }
}
