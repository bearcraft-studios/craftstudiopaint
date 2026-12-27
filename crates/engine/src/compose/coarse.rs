//! The canvas while a gradient is dragged over it, worked out on a smaller copy of its layers: every pixel of
//! the canvas changes with each frame then, which at its full size takes longer than a frame has. A copy half
//! as wide and high takes a quarter of it, and a canvas seen smaller than it is shows little of the
//! difference; let go, the canvas is worked out in full again. The document itself stays as it was meanwhile.

use std::sync::Arc;
use std::time::Instant;

use super::{Composite, Seen, properties_key, shows_selection_layers};
use crate::document::{Document, Layer, LayerId, LayerKind};
use crate::fills::{Expression, Gradient};
use crate::geom::IRect;
use crate::optools::{Laying, draft_gradient};
use crate::raster::{Raster, TILE, TILE_BYTES, Tile, next_version};

/// The most times smaller a copy is.
const MOST: u32 = 16;

/// A smaller copy of a document whose layer a gradient is dragged on.
#[derive(Clone, Debug)]
pub struct Coarse {
    /// How many times smaller (a power of two).
    by: u32,
    layer: LayerId,
    /// What it was made from.
    seen: Seen,
    doc: Document,
    /// The layer without the gradient.
    was: Raster,
    picture: Composite,
    /// The picture as last put on the canvas's.
    put: u64,
}

impl Coarse {
    /// The copy of `doc`, `by` times smaller; none where `layer` isn't in it, or where something shows that
    /// can't be told from fewer pixels (a tone, a border, layers moved by keyframes).
    pub fn of(doc: &Document, layer: LayerId, by: u32) -> Option<Coarse> {
        if !(2..=MOST).contains(&by) || !by.is_power_of_two() || doc.animation.is_some() || shows_selection_layers(doc)
        {
            return None;
        }
        let mut small = Document::new(doc.width.div_ceil(by), doc.height.div_ceil(by), doc.dpi);
        small.paper = doc.paper;
        small.layers = doc.layers.iter().map(|l| smaller(l, by)).collect::<Option<_>>()?;
        let was = small.layer(layer)?.pixels.clone();
        let mut picture = Composite::new(small.width, small.height);
        picture.update(&small);
        let put = picture.picture().stamp();
        Some(Coarse { by, layer, seen: seen(doc), doc: small, was, picture, put })
    }

    /// Whether it still is `doc`'s copy, `by` times smaller, for a gradient on `layer`.
    pub fn is_of(&self, doc: &Document, layer: LayerId, by: u32) -> bool {
        (self.by, self.layer) == (by, layer) && self.seen == seen(doc)
    }

    /// Lays `g` on its layer as it was, where `area` (of the canvas) is.
    pub fn gradient(&mut self, g: &Gradient, by: Laying, area: IRect) {
        let side = self.by as i32;
        let up = |v: i32| v.saturating_add(side - 1).div_euclid(side);
        let area = IRect::new(area.x0.div_euclid(side), area.y0.div_euclid(side), up(area.x1), up(area.y1));
        if let Some(l) = self.doc.layer_mut(self.layer) {
            draft_gradient(&mut l.pixels, &self.was, g, by, area, 1, self.by);
        }
    }

    /// Puts what changed in it on the canvas's picture, as large as that is; how many of its tiles.
    pub fn show(&mut self, on: &mut Composite) -> usize {
        let started = Instant::now();
        self.picture.update(&self.doc);
        let picture = self.picture.picture();
        let small: Vec<(u32, u32)> = match picture.changed_since(self.put) {
            Some(changed) => changed.collect(),
            None => picture.tiles_in(picture.bounds()).collect(),
        };
        self.put = picture.stamp();
        let (cols, rows) = on.picture.grid();
        let n = self.by;
        let parts = |(tx, ty): (u32, u32)| (0..n * n).map(move |i| (tx * n + i % n, ty * n + i / n));
        let at: Vec<(u32, u32)> =
            small.into_iter().flat_map(parts).filter(|(tx, ty)| *tx < cols && *ty < rows).collect();
        let (w, h) = (on.picture.width(), on.picture.height());
        let made = crate::par::map(&at, |&(tx, ty)| {
            let from = picture.tile(tx / n, ty / n)?;
            Some(Arc::new(Tile {
                px: larger(from, tx % n, ty % n, n, (w - tx * TILE, h - ty * TILE)),
                version: next_version(),
            }))
        });
        let count = at.len();
        on.draft(at.into_iter().zip(made));
        on.times.add(started.elapsed(), count, Vec::new());
        count
    }
}

fn seen(doc: &Document) -> Seen {
    Seen::of(doc, properties_key(doc, &mut super::CorrectionKeys::default()))
}

/// Part (`px`, `py`) of a tile's `n` × `n`, each of its pixels `n` across and down; clear past `edge`.
fn larger(tile: &Tile, px: u32, py: u32, n: u32, edge: (u32, u32)) -> crate::raster::Px {
    let whole = edge.0 >= TILE && edge.1 >= TILE;
    if let Some(c) = tile.px.colour().filter(|_| whole) {
        return crate::raster::Px::flat(c);
    }
    let look = tile.px.look();
    let from = look.as_chunks::<4>().0;
    let mut out = vec![0u8; TILE_BYTES].into_boxed_slice();
    let side = (TILE / n) as usize;
    let (across, down) = (edge.0.min(TILE) as usize, edge.1.min(TILE) as usize);
    let rows = out.as_chunks_mut::<4>().0.as_chunks_mut::<{ TILE as usize }>().0.iter_mut();
    let mut line = vec![[0u8; 4]; TILE as usize];
    for (y, row) in rows.enumerate().take(down) {
        if y % n as usize == 0 {
            let start = (py as usize * side + y / n as usize) * TILE as usize + px as usize * side;
            let had = from.get(start..start + side).unwrap_or(&[]);
            line.chunks_exact_mut(n as usize).zip(had).for_each(|(o, p)| o.fill(*p));
        }
        row.iter_mut().zip(&line).take(across).for_each(|(o, p)| *o = *p);
    }
    crate::raster::Px::open(out)
}

/// A layer `by` times smaller, with its folder's layers; none when it shows something else than its pixels,
/// or a colour worked on them one by one.
fn smaller(l: &Layer, by: u32) -> Option<Layer> {
    let (w, h) = (l.pixels.width().div_ceil(by), l.pixels.height().div_ceil(by));
    let mut out = Layer {
        pixels: Raster::new(w, h),
        mask: None,
        children: Vec::new(),
        strokes: Vec::new(),
        rulers: Vec::new(),
        text: None,
        texts: Vec::new(),
        balloons: Vec::new(),
        streams: None,
        material: None,
        scene: None,
        ..l.clone()
    };
    if !l.shows() {
        return Some(out);
    }
    if l.moved.is_some()
        || l.tone.is_some()
        || l.border.on
        || l.expression != Expression::Colour
        || l.skin.is_some()
        || l.anim_folder
        || l.kind == LayerKind::Fill && l.selection
    {
        return None;
    }
    out.pixels = fewer(&l.pixels, by);
    if let Some(m) = &l.mask {
        out.mask = Some(crate::document::Mask { hidden: fewer(&m.hidden, by), ..m.clone() });
    }
    if let Some(g) = &mut out.gradient {
        let k = 1.0 / by as f32;
        (g.start, g.end) = ((g.start.0 * k, g.start.1 * k), (g.end.0 * k, g.end.1 * k));
    }
    out.children = l.children.iter().map(|c| smaller(c, by)).collect::<Option<_>>()?;
    Some(out)
}

/// A picture `by` times smaller, each pixel the mean of those it stands for.
fn fewer(r: &Raster, by: u32) -> Raster {
    let (w, h) = (r.width().div_ceil(by), r.height().div_ceil(by));
    let (cols, rows) = r.grid();
    let side = (TILE / by) as usize;
    let n = by as usize;
    Raster::by_tile(w, h, |tx, ty| {
        let mut out: Option<Box<[u8]>> = None;
        for (i, j) in (0..by * by).map(|k| (k % by, k / by)) {
            let (fx, fy) = (tx * by + i, ty * by + j);
            let Some(tile) = (fx < cols && fy < rows).then(|| r.tile(fx, fy)).flatten() else { continue };
            let out = out.get_or_insert_with(|| vec![0u8; TILE_BYTES].into_boxed_slice());
            let (left, top) = (i as usize * side, j as usize * side);
            let to = out.as_chunks_mut::<4>().0.as_chunks_mut::<{ TILE as usize }>().0.iter_mut().skip(top).take(side);
            // (what the canvas's edge cuts off isn't counted in)
            let (across, down) = ((r.width() - fx * TILE) as usize, (r.height() - fy * TILE) as usize);
            let look = tile.px.look();
            let from = look.as_chunks::<4>().0;
            for (y, row) in to.enumerate() {
                let tall = down.saturating_sub(y * n).min(n);
                for (x, o) in row.iter_mut().skip(left).take(side).enumerate() {
                    let wide = across.saturating_sub(x * n).min(n);
                    let count = (wide * tall) as u32;
                    if count == 0 {
                        continue;
                    }
                    let mut sum = [0u32; 4];
                    for v in 0..tall {
                        let start = (y * n + v) * TILE as usize + x * n;
                        for p in from.get(start..start + wide).unwrap_or(&[]) {
                            sum.iter_mut().zip(p).for_each(|(s, v)| *s += u32::from(*v));
                        }
                    }
                    *o = sum.map(|s| ((s + count / 2) / count) as u8);
                }
            }
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adjust::Correction;
    use crate::colour::Rgba;
    use crate::document::LayerBlend;
    use crate::fills::{GradientEdge, Tone};
    use crate::frames::FrameBorder;
    use crate::optools::paint_gradient;
    use crate::subtool::BlendMode;

    fn painted(w: u32, h: u32, k: u32) -> Raster {
        Raster::by_tile(w, h, |tx, ty| {
            if (tx * 3 + ty + k).is_multiple_of(5) {
                return None;
            }
            let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
            for (i, p) in (0..TILE * TILE).zip(px.as_chunks_mut::<4>().0) {
                let (x, y) = (tx * TILE + i % TILE, ty * TILE + i / TILE);
                if x < w && y < h && !(x / 23 + y / 17 + k).is_multiple_of(3) {
                    let a = 100 + (x + y * 2 + k * 40) % 156;
                    *p = [(a / 2) as u8, (a * (k % 4 + 1) / 5) as u8, a as u8, a as u8];
                }
            }
            Some(px)
        })
    }

    /// A page of `w` × `h` with a folder, a frame, clipped layers, masks, a correction, a fill and a gradient
    /// layer; the layer in its middle.
    fn page(w: u32, h: u32) -> (Document, LayerId) {
        let mut d = Document::new(w, h, 72);
        let first = d.layers[0].id;
        let fill = d.add_gradient(Some(first), Rgba::new(0.9, 0.8, 0.6, 1.0), Rgba::new(0.4, 0.6, 0.9, 0.5));
        let mut ids = vec![fill];
        for _ in 0..5 {
            ids.push(d.add_layer());
        }
        let (frame, inner) = d.add_frame_folder(ids.last().copied(), FrameBorder::whole_canvas(w, h, 9.0), true, false);
        for (k, id) in ids.iter().skip(1).chain([&first]).chain(&inner).enumerate() {
            d.layer_mut(*id).unwrap().pixels = painted(w, h, k as u32);
        }
        for (k, set) in [(2, 0.7), (4, 0.5)] {
            let l = d.layer_mut(ids[k]).unwrap();
            (l.clip, l.opacity, l.blend) = (k == 2, set, LayerBlend::Mode(BlendMode::Multiply));
        }
        d.layer_mut(ids[5]).unwrap().visible = false;
        d.redraw(frame);
        (d, ids[3])
    }

    fn off(a: &Raster, b: &Raster) -> f32 {
        // the mean over 4 x 4 pixels, as a canvas seen small shows them
        let mean = |r: &Raster, x: u32, y: u32| {
            let mut sum = [0f32; 4];
            for i in 0..16 {
                let p = r.pixel(x + i % 4, y + i / 4);
                sum.iter_mut().zip(p).for_each(|(s, v)| *s += f32::from(v) / 16.0);
            }
            sum
        };
        let (w, h) = (a.width() / 4, a.height() / 4);
        let at = (0..w * h).map(|i| (i % w * 4, i / w * 4));
        let off = |(x, y)| {
            let both = mean(a, x, y).into_iter().zip(mean(b, x, y));
            both.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
        };
        at.map(off).sum::<f32>() / (w * h) as f32
    }

    #[test]
    fn a_gradient_on_the_smaller_copy_looks_as_it_does_in_full() {
        // (a canvas that ends within the copy's pixels)
        let (d, id) = page(701, 453);
        let mut g = Gradient::new_layer(Rgba::new(1.0, 0.2, 0.1, 1.0), Rgba::new(0.1, 0.9, 0.3, 0.2), 701, 453);
        (g.start, g.end, g.edge) = ((100.0, 60.0), (500.0, 380.0), GradientEdge::Reflect);
        let laying = Laying { opacity: 0.8, mode: BlendMode::Normal, keep_alpha: false, selection: None };
        let mut full = d.clone();
        paint_gradient(&mut full.layer_mut(id).unwrap().pixels, &g, 0.8, BlendMode::Normal, false, None);
        let shown = |d: &Document| {
            let mut c = Composite::new(701, 453);
            c.update(d);
            c
        };
        let (before, want) = (shown(&d), shown(&full));
        for by in [2, 4] {
            let mut on = before.clone();
            let mut c = Coarse::of(&d, id, by).expect("a copy");
            assert!(c.is_of(&d, id, by) && !c.is_of(&d, id, 8) && !c.is_of(&full, id, by));
            c.gradient(&g, laying, d.layers[0].pixels.bounds());
            assert!(c.show(&mut on) > 0);
            let (far, was) = (off(on.picture(), want.picture()), off(before.picture(), want.picture()));
            assert!(far < 2.5 && was > 20.0, "{by}: {far} off, {was} before");
            assert!(on.picture() == on.plain());
            // nothing moved: nothing put
            assert_eq!(c.show(&mut on), 0);
            // the document's other changes leave what is dragged on it alone ...
            on.update_but_drafts(&d);
            assert!(off(on.picture(), want.picture()) == far);
            // ... until it is let go: the canvas in full, whether it was laid or called off
            let mut laid = on.clone();
            laid.update(&full);
            assert!(laid.picture() == want.picture() && laid.plain() == want.plain());
            on.update(&d);
            assert!(on.picture() == before.picture() && on.plain() == before.plain());
            assert_eq!(on.update(&d), 0);
        }
    }

    #[test]
    fn what_fewer_pixels_cant_tell_has_no_smaller_copy() {
        let (d, id) = page(300, 200);
        let with = |f: &dyn Fn(&mut Document)| {
            let mut d = d.clone();
            f(&mut d);
            Coarse::of(&d, id, 2).is_some()
        };
        assert!(with(&|_| ()));
        let hidden = |d: &mut Document| {
            d.layers[0].tone = Some(Tone::default());
            d.layers[0].visible = false;
        };
        assert!(with(&hidden), "hidden: it shows nothing");
        assert!(!with(&|d| d.layers[0].tone = Some(Tone::default())));
        assert!(!with(&|d| d.layers[0].border.on = true));
        assert!(!with(&|d| d.layers[0].expression = Expression::Grey));
        assert!(
            Coarse::of(&d, id, 1).is_none() && Coarse::of(&d, id, 3).is_none() && Coarse::of(&d, 9999, 2).is_none()
        );
        // a correction works on each colour by itself: it has one
        let corrected = |d: &mut Document| {
            let top = d.layers.last().map(|l| l.id);
            d.add_correction(top, Correction::Reverse);
        };
        assert!(with(&corrected));
    }
}
