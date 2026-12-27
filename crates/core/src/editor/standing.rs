//! What the canvas shows while several big layers are moved or transformed together: a stand-in for the
//! document in which layers lying next to each other that all go along are one picture, worked out once
//! when the drag starts, so that a frame places one picture however many layers there are. The document
//! itself gets every layer's own pixels when the change is kept.

use craftstudiopaint_engine::compose::compose_layers;
use craftstudiopaint_engine::document::{Document, Layer, LayerBlend, LayerId, LayerKind};
use craftstudiopaint_engine::fills::Expression;
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::raster::{Raster, TILE};
use craftstudiopaint_engine::subtool::BlendMode;

use super::acting::Target;

/// The painted tiles (64 x 64 pixels) from which it is worth it: about four million pixels.
const TILES: usize = 1024;

/// The document as the canvas shows it meanwhile, and the pictures in it that go along.
#[derive(Clone, Debug)]
pub(super) struct Stand {
    doc: Document,
    pieces: Vec<Piece>,
}

#[derive(Clone, Debug)]
struct Piece {
    layer: LayerId,
    /// As it was before the change (none: it stays as it is, its mask alone goes along).
    picture: Option<Raster>,
    mask: Option<Raster>,
}

impl Stand {
    /// For `moved` of `doc`; none when they are few or small, or lie so that nothing would be saved.
    pub fn of(doc: &Document, moved: &[Target]) -> Option<Stand> {
        let pictures = moved.iter().filter(|t| t.own).count();
        let tiles: usize = moved.iter().filter_map(|t| doc.layer(t.layer)).map(|l| tiles(&l.pixels)).sum();
        if pictures < 2 || tiles < TILES {
            return None;
        }
        // (a gradient's ends, a frame's shape are no pictures; a placed picture has more than the canvas holds)
        let shapes = |t: &Target| {
            let shape = |l: &Layer| l.covers_all() || l.frame.is_some() || past_edges(l);
            t.own && doc.layer(t.layer).is_some_and(shape)
        };
        if moved.iter().any(shapes) {
            return None;
        }
        // (as far as any of them has paint past the canvas's edges; very far: too big a picture)
        let room = Room::of(moved.iter().filter_map(|t| doc.layer(t.layer)), doc);
        if i64::from(room.size.0) * i64::from(room.size.1) > 4 * i64::from(doc.width) * i64::from(doc.height) {
            return None;
        }
        let mut stand = Stand { doc: doc.clone(), pieces: Vec::new() };
        let mut layers = std::mem::take(&mut stand.doc.layers);
        stand.gather(&mut layers, moved, &room);
        stand.doc.layers = layers;
        (stand.pieces.len() < pictures).then_some(stand)
    }

    /// The document to show.
    pub fn shown(&self) -> &Document {
        &self.doc
    }

    /// Each picture that goes along put where `place` takes it from where it was.
    pub fn lay(&mut self, place: &dyn Fn(&Raster, bool) -> Raster) {
        for p in &self.pieces {
            let Some(l) = self.doc.layer_mut(p.layer) else { continue };
            if let Some(was) = &p.picture {
                l.pixels = place(was, false);
            }
            if let (Some(m), Some(was)) = (l.mask.as_mut(), &p.mask) {
                m.hidden = place(was, true);
            }
        }
    }

    /// The layers of one list that go along gathered into as few pictures as show the same.
    fn gather(&mut self, list: &mut Vec<Layer>, moved: &[Target], room: &Room) {
        let mut out: Vec<Layer> = Vec::new();
        // the layers next to each other gathered so far
        let mut run: Vec<Layer> = Vec::new();
        let mut rest = std::mem::take(list).into_iter().peekable();
        while let Some(base) = rest.next() {
            // with what is clipped to it
            let mut group = vec![base];
            while let Some(l) = rest.next_if(|l| l.clip) {
                group.push(l);
            }
            let joins = group.split_first().is_some_and(|(base, clipped)| {
                flat(base) && !base.clip && whole(base, moved) && clipped.iter().all(|l| inner(l) && whole(l, moved))
            });
            if joins {
                run.append(&mut group);
                continue;
            }
            self.end_run(&mut run, &mut out, room);
            for mut l in group {
                if let Some(t) = moved.iter().find(|t| t.layer == l.id && l.shows()) {
                    let mask = l.mask.as_ref().filter(|_| t.mask).map(|m| m.hidden.clone());
                    self.pieces.push(Piece { layer: l.id, picture: t.own.then(|| l.pixels.clone()), mask });
                }
                if l.is_folder() {
                    self.gather(&mut l.children, moved, room);
                }
                out.push(l);
            }
        }
        self.end_run(&mut run, &mut out, room);
        *list = out;
    }

    fn end_run(&mut self, run: &mut Vec<Layer>, out: &mut Vec<Layer>, room: &Room) {
        let Some(first) = run.first() else { return };
        let mut one = Layer::new(first.id, String::new(), LayerKind::Raster, room.canvas.0, room.canvas.1);
        one.pixels = room.composed(run);
        self.pieces.push(Piece { layer: one.id, picture: Some(one.pixels.clone()), mask: None });
        out.push(one);
        run.clear();
    }
}

/// Whether `l` is a placed picture that reaches past the canvas's edges, so that more of it comes in when it
/// is moved: it is drawn anew from its placing.
pub(super) fn past_edges(l: &Layer) -> bool {
    let (w, h) = (l.pixels.width() as f32, l.pixels.height() as f32);
    let out = |p: &Vec2| p.x < 0.0 || p.y < 0.0 || p.x > w || p.y > h;
    l.material.as_ref().is_some_and(|m| m.tiling || m.corners().iter().any(out))
}

/// The canvas with as much round it, in whole tiles, as the layers have painted past its edges.
struct Room {
    canvas: (u32, u32),
    /// How far its top left lies from the canvas's, pixels.
    before: (i32, i32),
    size: (u32, u32),
    dpi: u32,
}

impl Room {
    fn of<'a>(layers: impl Iterator<Item = &'a Layer>, doc: &Document) -> Room {
        let side = TILE as i32;
        let canvas = (doc.width, doc.height);
        let (mut x0, mut y0, mut x1, mut y1) = (0, 0, canvas.0 as i32, canvas.1 as i32);
        let masks = |l: &'a Layer| std::iter::once(&l.pixels).chain(l.mask.as_ref().map(|m| &m.hidden));
        for (tx, ty) in layers.flat_map(masks).flat_map(|r| r.off_tiles().map(|(at, _)| at)) {
            (x0, y0) = (x0.min(tx * side), y0.min(ty * side));
            (x1, y1) = (x1.max((tx + 1) * side), y1.max((ty + 1) * side));
        }
        Room { canvas, before: (-x0, -y0), size: ((x1 - x0) as u32, (y1 - y0) as u32), dpi: doc.dpi }
    }

    /// `run` as one picture of the canvas's size, with what of it lies past the edges.
    fn composed(&self, run: &mut [Layer]) -> Raster {
        let ((w, h), (x, y)) = (self.size, self.before);
        if self.size == self.canvas {
            return compose_layers(run, w, h, self.dpi);
        }
        for l in run.iter_mut() {
            self.widen(l);
        }
        compose_layers(run, w, h, self.dpi).placed(self.canvas.0, self.canvas.1, -x, -y)
    }

    fn widen(&self, l: &mut Layer) {
        let ((w, h), (x, y)) = (self.size, self.before);
        l.pixels = l.pixels.placed(w, h, x, y);
        if let Some(m) = &mut l.mask {
            m.hidden = m.hidden.placed(w, h, x, y);
        }
        for c in &mut l.children {
            self.widen(c);
        }
    }
}

fn tiles(r: &Raster) -> usize {
    let (cols, rows) = r.grid();
    let on = (0..rows)
        .flat_map(|ty| (0..cols).map(move |tx| (tx, ty)))
        .filter(|(tx, ty)| r.tile(*tx, *ty).is_some())
        .count();
    on + r.off_tiles().count()
}

/// Whether all of `l` (its mask, and what it holds) goes along; what it doesn't show counts as well.
fn whole(l: &Layer, moved: &[Target]) -> bool {
    let t = moved.iter().find(|t| t.layer == l.id);
    let own = l.is_folder() || t.is_some_and(|t| t.own);
    let mask = l.mask.is_none() || t.is_some_and(|t| t.mask);
    own && mask && l.children.iter().all(|c| !c.shows() || whole(c, moved))
}

/// Whether `l` can be worked out into a picture before it is moved instead of after: nothing in it
/// depends on the pixels' places or on what is under it.
fn inner(l: &Layer) -> bool {
    let plain = l.tone.is_none()
        && !l.border.on
        && !l.selection
        && !l.faint
        && l.frame.is_none()
        && l.expression == Expression::Colour
        && l.moved.is_none()
        && l.skin.is_none()
        && !l.covers_all()
        && !matches!(l.kind, LayerKind::Correction | LayerKind::Model3D);
    let through = l.is_folder() && l.blend == LayerBlend::Through;
    // (a folder let through is no picture of its own unless what it holds goes on plainly)
    let held = l.children.iter().filter(|c| c.shows());
    plain && held.clone().all(inner) && (!through || (l.opacity >= 1.0 && l.mask.is_none() && held.clone().all(flat)))
}

/// Whether `l` goes onto what is under it plainly, so that several such make one picture.
fn flat(l: &Layer) -> bool {
    let normal = matches!(l.blend, LayerBlend::Through | LayerBlend::Mode(BlendMode::Normal));
    normal && !l.clip && inner(l)
}
