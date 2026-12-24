//! Aligning and distributing the chosen layers and the objects picked on one (Edit > Align/Distribute and
//! its palette), as the public manual has them: against the objects themselves, the canvas, the selection,
//! a guide, or what fits by itself.

use craftstudiopaint_engine::comic;
use craftstudiopaint_engine::document::{Document, Layer, LayerId, LayerKind, shown_part};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::rulers::Ruler;
use serde_json::{Value, json};
use std::sync::Arc;

use super::Editor;
use super::comic_edit::{ComicPick, text_middle};

/// What things are aligned to (the palette's five buttons, in their order).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AlignBase {
    Objects,
    Canvas,
    Selection,
    Guide,
    #[default]
    Auto,
}

impl AlignBase {
    pub const ALL: [AlignBase; 5] =
        [AlignBase::Objects, AlignBase::Canvas, AlignBase::Selection, AlignBase::Guide, AlignBase::Auto];

    /// Its name in the palette.
    pub fn name(self) -> &'static str {
        match self {
            AlignBase::Objects => "Alignment object",
            AlignBase::Canvas => "Canvas",
            AlignBase::Selection => "Selection area",
            AlignBase::Guide => "Guide",
            AlignBase::Auto => "Auto",
        }
    }

    /// Its line in the menu.
    pub fn line(self) -> &'static str {
        match self {
            AlignBase::Objects => "Use alignment object",
            AlignBase::Canvas => "Use canvas as base",
            AlignBase::Selection => "Use selection area as base",
            AlignBase::Guide => "Use guide as base",
            AlignBase::Auto => "Auto-detect base",
        }
    }

    fn key(self) -> &'static str {
        match self {
            AlignBase::Objects => "objects",
            AlignBase::Canvas => "canvas",
            AlignBase::Selection => "selection",
            AlignBase::Guide => "guide",
            AlignBase::Auto => "auto",
        }
    }
}

/// The part of each thing that is lined up. (Vertical centres are middles up and down: things level with
/// one another.)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
    VerticalCentre,
    HorizontalCentre,
}

impl Edge {
    fn down(self) -> bool {
        matches!(self, Edge::Top | Edge::Bottom | Edge::VerticalCentre)
    }

    /// Where along (low, high) it is: 0 the low side, 1 the high one.
    fn share(self) -> f32 {
        match self {
            Edge::Top | Edge::Left => 0.0,
            Edge::Bottom | Edge::Right => 1.0,
            Edge::VerticalCentre | Edge::HorizontalCentre => 0.5,
        }
    }
}

/// A way to lay things out (the menu's and the palette's commands).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Arrange {
    Align(Edge),
    Distribute(Edge),
    /// The gaps between them made the same: down (true) or across.
    Space(bool),
}

impl Arrange {
    /// Every one, in the menu's order.
    pub const ALL: [Arrange; 14] = [
        Arrange::Align(Edge::Top),
        Arrange::Align(Edge::Bottom),
        Arrange::Align(Edge::Left),
        Arrange::Align(Edge::Right),
        Arrange::Align(Edge::VerticalCentre),
        Arrange::Align(Edge::HorizontalCentre),
        Arrange::Distribute(Edge::Top),
        Arrange::Distribute(Edge::Bottom),
        Arrange::Distribute(Edge::Left),
        Arrange::Distribute(Edge::Right),
        Arrange::Distribute(Edge::VerticalCentre),
        Arrange::Distribute(Edge::HorizontalCentre),
        Arrange::Space(true),
        Arrange::Space(false),
    ];

    /// Its menu line, and its step in the history (GUESS: the same words).
    pub fn name(self) -> &'static str {
        match self {
            Arrange::Align(Edge::Top) => "Align top edges",
            Arrange::Align(Edge::Bottom) => "Align bottom edges",
            Arrange::Align(Edge::Left) => "Align left edges",
            Arrange::Align(Edge::Right) => "Align right edges",
            Arrange::Align(Edge::VerticalCentre) => "Align vertical centers",
            Arrange::Align(Edge::HorizontalCentre) => "Align horizontal centers",
            Arrange::Distribute(Edge::Top) => "Distribute top edges",
            Arrange::Distribute(Edge::Bottom) => "Distribute bottom edges",
            Arrange::Distribute(Edge::Left) => "Distribute left edges",
            Arrange::Distribute(Edge::Right) => "Distribute right edges",
            Arrange::Distribute(Edge::VerticalCentre) => "Distribute vertical centers",
            Arrange::Distribute(Edge::HorizontalCentre) => "Distribute horizontal centers",
            Arrange::Space(true) => "Distribute vertical spacing",
            Arrange::Space(false) => "Distribute horizontal spacing",
        }
    }

    fn down(self) -> bool {
        match self {
            Arrange::Align(e) | Arrange::Distribute(e) => e.down(),
            Arrange::Space(down) => down,
        }
    }
}

/// The palette's settings, kept with the preferences.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlignSettings {
    pub base: AlignBase,
    /// Text by its letters' pixels (on at first: the manual's picture), else by its box.
    pub text_pixels: bool,
    /// Lines, balloons and frames by their paths (off at first), else by what is drawn.
    pub paths: bool,
}

impl Default for AlignSettings {
    fn default() -> AlignSettings {
        AlignSettings { base: AlignBase::Auto, text_pixels: true, paths: false }
    }
}

impl AlignSettings {
    pub fn to_json(self) -> Value {
        json!({ "base": self.base.key(), "textPixels": self.text_pixels, "paths": self.paths })
    }

    /// Kept settings read back, what can't be read as at first.
    pub fn from_json(v: &Value) -> AlignSettings {
        let d = AlignSettings::default();
        let on = |k: &str, or: bool| v.get(k).and_then(Value::as_bool).unwrap_or(or);
        let base = v.get("base").and_then(Value::as_str);
        AlignSettings {
            base: AlignBase::ALL.into_iter().find(|b| Some(b.key()) == base).unwrap_or(d.base),
            text_pixels: on("textPixels", d.text_pixels),
            paths: on("paths", d.paths),
        }
    }
}

/// Why nothing was laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignRefusal {
    /// Nothing is chosen.
    Nothing,
    /// It takes at least this many things.
    Few(usize),
    /// Something chosen can't be moved so (its kind, locked, or nothing on it).
    Cannot,
    /// There is no selection, or no guide, to go by.
    NoSelection,
    NoGuide,
}

impl AlignRefusal {
    /// What is said (our own words).
    pub fn words(self) -> String {
        match self {
            AlignRefusal::Nothing => "Choose the layers to line up first.".to_owned(),
            AlignRefusal::Few(n) => format!("This needs at least {n} layers or objects chosen."),
            AlignRefusal::Cannot => {
                "One of the chosen layers can't be moved: it is locked, empty, or has nothing to line up by.".to_owned()
            }
            AlignRefusal::NoSelection => "There is no selection to line things up with.".to_owned(),
            AlignRefusal::NoGuide => "There is no guide to line things up with.".to_owned(),
        }
    }
}

/// One thing laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    Layer(LayerId),
    /// An unlinked mask, chosen in the layer palette.
    Mask(LayerId),
    /// A picked line of a vector layer.
    Line(LayerId, usize),
    /// The picked balloon.
    Balloon(LayerId, usize),
}

/// (x0, y0, x1, y1), canvas pixels.
type Area = [f32; 4];

fn join(a: Area, b: Area) -> Area {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn round_all(areas: impl IntoIterator<Item = Area>) -> Option<Area> {
    areas.into_iter().filter(|a| a.iter().all(|v| v.is_finite())).reduce(join)
}

fn area((x0, y0, x1, y1): (f32, f32, f32, f32)) -> Area {
    [x0, y0, x1, y1]
}

/// The side of `a` across or down: (low, high).
fn side(a: Area, down: bool) -> (f32, f32) {
    if down { (a[1], a[3]) } else { (a[0], a[2]) }
}

/// A balloon by its outlines alone, the line's middle.
fn balloon_path(b: &comic::Balloon) -> Option<Area> {
    let tails = b.tails.iter().flat_map(|t| t.points.iter().copied());
    comic::bounds(&b.outline().into_iter().chain(tails).collect::<Vec<_>>()).map(area)
}

/// Layer `l`'s area as it is lined up.
fn layer_area(d: &Document, l: &Layer, s: AlignSettings) -> Option<Area> {
    let texts = || {
        let boxes = l.text.iter().chain(&l.texts).filter(|t| !t.text.is_empty()).map(|t| t.bounds(d.dpi));
        round_all(boxes)
    };
    let by_shape = match l.kind {
        LayerKind::Text if !s.text_pixels => texts(),
        LayerKind::Vector if s.paths => round_all(l.strokes.iter().filter_map(|s| s.bounds()).map(area)),
        LayerKind::Balloon if s.paths => round_all(l.balloons.iter().filter_map(balloon_path)),
        LayerKind::Folder if s.paths => l.frame.as_ref().and_then(|f| f.bounds()).map(area),
        // (the manual: by the reference line, however far the lines run)
        LayerKind::Streams => l.streams.as_ref().and_then(|s| {
            let line = if s.kind == comic::StreamKind::Focus { s.outline() } else { s.points.clone() };
            comic::bounds(&line).map(area)
        }),
        _ => None,
    };
    let shown = || d.shown_box(l.id).map(|b| [b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32]);
    let a = by_shape.or_else(shown)?;
    // a layer following its keys: where it stands at the frame shown
    let Some(m) = l.moved else { return Some(a) };
    let corners = [(a[0], a[1]), (a[2], a[1]), (a[2], a[3]), (a[0], a[3])].map(|(x, y)| m.apply(Vec2::new(x, y)));
    comic::bounds(&corners).map(area)
}

/// How far each of `things` (its low and high side) goes along one way: `base` what they are laid out in,
/// `own` whether that is their own area.
fn moves(how: Arrange, things: &[(f32, f32)], base: (f32, f32), own: bool) -> Vec<f32> {
    let at = |(lo, hi): (f32, f32), share: f32| lo + (hi - lo) * share;
    match how {
        Arrange::Align(e) => things.iter().map(|t| at(base, e.share()) - at(*t, e.share())).collect(),
        Arrange::Distribute(_) | Arrange::Space(_) => {
            let share = if let Arrange::Distribute(e) = how { e.share() } else { 0.5 };
            let mut order: Vec<usize> = (0..things.len()).collect();
            let of = |i: usize| things.get(i).copied().unwrap_or_default();
            order.sort_by(|a, b| at(of(*a), share).total_cmp(&at(of(*b), share)));
            let (Some(first), Some(last)) = (order.first().copied(), order.last().copied()) else { return Vec::new() };
            // by themselves the first and the last stay; else the first goes to the base's low side and the
            // last to its high one (GUESS)
            let (from, to) = if own {
                (of(first), of(last))
            } else {
                let wide = |t: (f32, f32)| t.1 - t.0;
                ((base.0, base.0 + wide(of(first))), (base.1 - wide(of(last)), base.1))
            };
            let steps = (order.len().saturating_sub(1)).max(1) as f32;
            let mut out = vec![0.0; things.len()];
            let mut put = |i: usize, d: f32| {
                if let Some(o) = out.get_mut(i) {
                    *o = d;
                }
            };
            if matches!(how, Arrange::Space(_)) {
                let filled: f32 = order.iter().map(|i| of(*i).1 - of(*i).0).sum();
                let gap = (to.1 - from.0 - filled) / steps;
                let mut x = from.0;
                for i in &order {
                    put(*i, x - of(*i).0);
                    x += of(*i).1 - of(*i).0 + gap;
                }
            } else {
                let (a, b) = (at(from, share), at(to, share));
                for (k, i) in order.iter().enumerate() {
                    put(*i, a + (b - a) * k as f32 / steps - at(of(*i), share));
                }
            }
            out
        }
    }
}

impl Editor {
    pub fn align_settings(&self) -> AlignSettings {
        self.prefs.align
    }

    pub fn set_align_settings(&mut self, s: AlignSettings) {
        self.prefs.align = s;
        self.mark_settings_changed();
        self.mark_changed();
    }

    /// What is chosen to lay out: the lines picked on the one layer chosen, its picked balloon, its
    /// unlinked mask while that is worked on, else the layers chosen (one inside a chosen folder goes with
    /// the folder).
    fn things(&self) -> Vec<Thing> {
        let layers = self.selected_layers();
        if let [only] = layers.as_slice() {
            if self.on_mask && self.document.layer(*only).and_then(|l| l.mask.as_ref()).is_some_and(|m| !m.linked) {
                return vec![Thing::Mask(*only)];
            }
            if let Some(p) = self.picked.as_ref().filter(|p| p.layer == *only && !p.lines.is_empty()) {
                return p.lines.iter().map(|i| Thing::Line(*only, *i)).collect();
            }
            if let Some(ComicPick::Balloon { layer, index, .. }) = self.comic_pick()
                && layer == *only
            {
                return vec![Thing::Balloon(layer, index)];
            }
        }
        let held = |id: LayerId| layers.iter().any(|f| *f != id && self.document.is_within(id, *f));
        layers.iter().filter(|id| !held(**id)).map(|id| Thing::Layer(*id)).collect()
    }

    /// Where `t` is; none when it can't be laid out.
    fn area_of(&self, t: Thing) -> Option<Area> {
        let (d, s) = (&self.document, self.prefs.align);
        let (Thing::Layer(id) | Thing::Mask(id) | Thing::Line(id, _) | Thing::Balloon(id, _)) = t;
        let l = d.layer(id)?;
        match t {
            Thing::Layer(_) => {
                // GUESS: a 3D layer's space isn't laid out; a locked layer, or a folder with one in it or with
                // keyed ones, stays where it is
                let held_fast =
                    |id: LayerId| d.all().iter().any(|x| x.id != id && d.is_within(x.id, id) && (x.locked || x.keyed));
                let keyed_apart = l.keyed && self.timeline().and_then(|t| t.keys(id)).is_none();
                if l.locked || keyed_apart || l.kind == LayerKind::Model3D || (l.is_folder() && held_fast(id)) {
                    return None;
                }
                let tiled = l.material.as_ref().is_some_and(|m| m.tiling);
                if tiled && l.mask.is_none() {
                    return None;
                }
                layer_area(d, l, s)
            }
            Thing::Mask(_) if !l.fixed() => {
                let b = shown_part(&l.mask.as_ref()?.hidden, None);
                (!b.is_empty()).then_some([b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32])
            }
            Thing::Line(_, i) if !l.fixed() => {
                let line = l.strokes.get(i)?;
                let path = area(line.bounds()?);
                if s.paths {
                    return Some(path);
                }
                let inside =
                    path[0] >= 0.0 && path[1] >= 0.0 && path[2] <= d.width as f32 && path[3] <= d.height as f32;
                let drawn = craftstudiopaint_engine::vector::render(std::slice::from_ref(line), d.width, d.height)
                    .painted_bounds();
                if inside && !drawn.is_empty() {
                    return Some([drawn.x0 as f32, drawn.y0 as f32, drawn.x1 as f32, drawn.y1 as f32]);
                }
                // (a line running off the canvas: its path and half its width)
                let half = line.settings.size_px() / 2.0;
                Some([path[0] - half, path[1] - half, path[2] + half, path[3] + half])
            }
            Thing::Balloon(_, i) if !l.fixed() => {
                let b = l.balloons.get(i)?;
                if s.paths { balloon_path(b) } else { b.bounds().map(area) }
            }
            _ => None,
        }
    }

    /// What Auto goes by now, for the things chosen (GUESS: the selection when there is one, else several
    /// things by themselves, else the canvas); another base as it is.
    pub fn align_base_now(&self) -> AlignBase {
        match self.prefs.align.base {
            AlignBase::Auto if self.selection.is_some() => AlignBase::Selection,
            AlignBase::Auto if self.things().len() > 1 => AlignBase::Objects,
            AlignBase::Auto => AlignBase::Canvas,
            b => b,
        }
    }

    /// The guide lines on the layers shown nearest `x` and `y` (down ones for x).
    fn nearest_guide(&self, at: f32, down: bool) -> Option<f32> {
        fn shown(list: &[Layer], out: &mut Vec<Ruler>) {
            for l in list.iter().filter(|l| l.visible) {
                out.extend(l.rulers.iter().filter(|r| matches!(r, Ruler::Guide { .. })).cloned());
                shown(&l.children, out);
            }
        }
        let mut guides = Vec::new();
        shown(&self.document.layers, &mut guides);
        guides
            .into_iter()
            .filter_map(|g| match g {
                Ruler::Guide { at, across } if across == down => Some(if down { at.y } else { at.x }),
                _ => None,
            })
            .min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()))
    }

    /// Lays the chosen things out as `how` says, one step.
    pub fn arrange(&mut self, how: Arrange) -> Result<(), AlignRefusal> {
        self.end_work();
        let things = self.things();
        if things.is_empty() {
            return Err(AlignRefusal::Nothing);
        }
        let base = self.align_base_now();
        let need = match how {
            Arrange::Align(_) if base == AlignBase::Objects => 2,
            Arrange::Align(_) => 1,
            _ => 3,
        };
        if things.len() < need {
            return Err(AlignRefusal::Few(need));
        }
        let areas: Vec<Area> =
            things.iter().map(|t| self.area_of(*t)).collect::<Option<_>>().ok_or(AlignRefusal::Cannot)?;
        let all = areas.iter().copied().reduce(join).ok_or(AlignRefusal::Nothing)?;
        let down = how.down();
        let own = side(all, down);
        let room = match base {
            AlignBase::Objects | AlignBase::Auto => own,
            AlignBase::Canvas => side([0.0, 0.0, self.document.width as f32, self.document.height as f32], down),
            AlignBase::Selection => {
                let b = self.selection.as_ref().ok_or(AlignRefusal::NoSelection)?.bounds;
                side([b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32], down)
            }
            // the nearest guide (GUESS: to the things' own edge lined up; distributing, the nearest each
            // side, one guide alone holding nothing apart)
            AlignBase::Guide => match how {
                Arrange::Align(e) => {
                    let to = own.0 + (own.1 - own.0) * e.share();
                    let g = self.nearest_guide(to, down).ok_or(AlignRefusal::NoGuide)?;
                    (g, g)
                }
                _ => {
                    let g = |v: f32| self.nearest_guide(v, down).ok_or(AlignRefusal::NoGuide);
                    let (a, b) = (g(own.0)?, g(own.1)?);
                    if b > a { (a, b) } else { own }
                }
            },
        };
        let sides: Vec<(f32, f32)> = areas.iter().map(|a| side(*a, down)).collect();
        let by = moves(how, &sides, room, base == AlignBase::Objects);
        self.name_step(how.name());
        self.edit_document(None, |e| {
            let mut moved = false;
            let mut lines = None;
            for (t, d) in things.iter().zip(by) {
                moved |= e.move_thing(*t, if down { Vec2::new(0.0, d) } else { Vec2::new(d, 0.0) }, &mut lines);
            }
            if let Some(id) = lines {
                e.document.redraw(id);
            }
            moved
        });
        Ok(())
    }

    /// Moves `t` by `d` (whole pixels for what is made of them); a layer of lines to draw again goes in
    /// `redraw`.
    fn move_thing(&mut self, t: Thing, d: Vec2, redraw: &mut Option<LayerId>) -> bool {
        let (dx, dy) = (d.x.round() as i32, d.y.round() as i32);
        let whole = (dx, dy) != (0, 0);
        let any = d.x.abs() > 1e-3 || d.y.abs() > 1e-3;
        match t {
            Thing::Layer(id) if self.document.layer(id).is_some_and(|l| l.keyed) => {
                // a key at the frame shown (the manual)
                let interp = self.key_interp;
                let Some(t) = self.document.animation.as_mut().and_then(|a| a.timeline_mut()) else { return false };
                let frame = t.current;
                let Some(k) = t.keys_mut(id).filter(|_| whole) else { return false };
                let mut to = k.motion_at(frame);
                to.place = to.place + Vec2::new(dx as f32, dy as f32);
                k.set_motion(frame, to, interp)
            }
            Thing::Layer(id) => whole && self.document.shift_whole(id, dx, dy),
            Thing::Mask(id) => {
                let Some(m) = self.document.layer_mut(id).and_then(|l| l.mask.as_mut()).filter(|_| whole) else {
                    return false;
                };
                m.hidden = m.hidden.shifted(dx, dy);
                true
            }
            Thing::Line(id, i) => {
                let Some(s) = self.document.layer_mut(id).and_then(|l| l.strokes.get_mut(i)).filter(|_| any) else {
                    return false;
                };
                *s = Arc::new(s.mapped(|x, y| (x + d.x, y + d.y), 1.0));
                *redraw = Some(id);
                true
            }
            Thing::Balloon(id, i) => {
                let dpi = self.document.dpi;
                let Some(l) = self.document.layer_mut(id).filter(|_| any) else { return false };
                let Some(was) = l.balloons.get(i).cloned() else { return false };
                // (the texts in it go with it, as when it is dragged)
                for t in l.text.iter_mut().chain(&mut l.texts).filter(|t| was.contains(text_middle(t, dpi))) {
                    (t.x, t.y) = (t.x + d.x, t.y + d.y);
                }
                if let Some(b) = l.balloons.get_mut(i) {
                    *b = was.moved(d);
                }
                *redraw = Some(id);
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{PenState, Selected, Viewport};
    use craftstudiopaint_engine::selection::Selection;

    /// A 200 px canvas, a pixel a canvas pixel.
    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(200, 200, 72));
        e.set_viewport(Viewport { width: 300.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        e
    }

    fn paint(e: &mut Editor, id: LayerId, (x0, y0, x1, y1): (i32, i32, i32, i32)) {
        let l = e.document.layer_mut(id).unwrap();
        for y in y0..y1 {
            for x in x0..x1 {
                l.pixels.set_pixel_at(x, y, [200, 0, 0, 255]);
            }
        }
    }

    /// A layer with a square on it for each of `at`, all of them chosen.
    fn squares(e: &mut Editor, at: &[(i32, i32, i32, i32)]) -> Vec<LayerId> {
        let ids: Vec<LayerId> = at
            .iter()
            .map(|r| {
                let id = e.add_layer();
                paint(e, id, *r);
                id
            })
            .collect();
        e.select_layer(ids[0]);
        for id in &ids[1..] {
            e.toggle_selected(*id);
        }
        ids
    }

    fn boxes(e: &Editor, ids: &[LayerId]) -> Vec<(i32, i32, i32, i32)> {
        let b = |id: &LayerId| e.document.layer(*id).unwrap().pixels.painted_bounds();
        ids.iter().map(b).map(|b| (b.x0, b.y0, b.x1, b.y1)).collect()
    }

    fn base(e: &mut Editor, base: AlignBase) {
        e.set_align_settings(AlignSettings { base, ..e.align_settings() });
    }

    #[test]
    fn layers_line_up_by_the_edge_asked_in_one_step() {
        let start = [(10, 10, 30, 20), (50, 40, 60, 80), (100, 90, 140, 100)];
        let xs = |v: Vec<(i32, i32, i32, i32)>| v.into_iter().map(|b| (b.0, b.2)).collect::<Vec<_>>();
        let ys = |v: Vec<(i32, i32, i32, i32)>| v.into_iter().map(|b| (b.1, b.3)).collect::<Vec<_>>();
        for (edge, want) in [
            (Edge::Left, [(10, 30), (10, 20), (10, 50)]),
            (Edge::Right, [(120, 140), (130, 140), (100, 140)]),
            (Edge::HorizontalCentre, [(65, 85), (70, 80), (55, 95)]),
        ] {
            let mut e = editor();
            let ids = squares(&mut e, &start);
            base(&mut e, AlignBase::Objects);
            let steps = e.history_done();
            assert_eq!(e.arrange(Arrange::Align(edge)), Ok(()));
            assert_eq!(xs(boxes(&e, &ids)), want, "{edge:?}");
            assert_eq!(ys(boxes(&e, &ids)), [(10, 20), (40, 80), (90, 100)], "across only");
            assert_eq!(e.history_done(), steps + 1, "one step for all of them");
            assert!(e.undo());
            assert_eq!(boxes(&e, &ids), start);
        }
        for (edge, want) in [
            (Edge::Top, [(10, 20), (10, 50), (10, 20)]),
            (Edge::Bottom, [(90, 100), (60, 100), (90, 100)]),
            (Edge::VerticalCentre, [(50, 60), (35, 75), (50, 60)]),
        ] {
            let mut e = editor();
            let ids = squares(&mut e, &start);
            base(&mut e, AlignBase::Objects);
            assert_eq!(e.arrange(Arrange::Align(edge)), Ok(()));
            assert_eq!(ys(boxes(&e, &ids)), want, "{edge:?}");
        }
    }

    #[test]
    fn distributing_keeps_the_ends_and_shares_the_rest() {
        // 10, 20 and 40 wide
        let start = [(10, 0, 20, 10), (25, 0, 45, 10), (150, 0, 190, 10)];
        let lefts = |e: &Editor, ids: &[LayerId]| boxes(e, ids).iter().map(|b| b.0).collect::<Vec<_>>();
        for (how, want) in [
            (Arrange::Distribute(Edge::Left), [10, 80, 150]),
            // right sides 20, 45 and 190: the second's at 105
            (Arrange::Distribute(Edge::Right), [10, 85, 150]),
            // middles 15 and 170: the second's at 92.5
            (Arrange::Distribute(Edge::HorizontalCentre), [10, 83, 150]),
            // 180 wide, 70 filled: gaps of 55
            (Arrange::Space(false), [10, 75, 150]),
        ] {
            let mut e = editor();
            let ids = squares(&mut e, &start);
            base(&mut e, AlignBase::Objects);
            assert_eq!(e.arrange(how), Ok(()));
            assert_eq!(lefts(&e, &ids), want, "{how:?}");
        }
        // to the canvas: the ends go to its sides
        let mut e = editor();
        let ids = squares(&mut e, &start);
        base(&mut e, AlignBase::Canvas);
        assert_eq!(e.arrange(Arrange::Space(false)), Ok(()));
        assert_eq!(lefts(&e, &ids), [0, 75, 160]);
    }

    #[test]
    fn a_layer_lines_up_with_the_canvas_the_selection_and_a_guide() {
        let mut e = editor();
        let ids = squares(&mut e, &[(10, 10, 30, 20)]);
        base(&mut e, AlignBase::Canvas);
        assert_eq!(e.arrange(Arrange::Align(Edge::HorizontalCentre)), Ok(()));
        assert_eq!(boxes(&e, &ids), [(90, 10, 110, 20)]);
        base(&mut e, AlignBase::Selection);
        assert_eq!(e.arrange(Arrange::Align(Edge::Bottom)), Err(AlignRefusal::NoSelection));
        let area = Selection::rectangle(200, 200, Vec2::new(50.0, 60.0), Vec2::new(150.0, 160.0), false);
        e.selection = Selected::new(area);
        assert_eq!(e.arrange(Arrange::Align(Edge::Bottom)), Ok(()));
        assert_eq!(boxes(&e, &ids), [(90, 150, 110, 160)]);
        base(&mut e, AlignBase::Guide);
        assert_eq!(e.arrange(Arrange::Align(Edge::Left)), Err(AlignRefusal::NoGuide));
        let rulers = &mut e.document.layer_mut(ids[0]).unwrap().rulers;
        rulers.push(Ruler::Guide { at: Vec2::new(40.0, 0.0), across: false });
        rulers.push(Ruler::Guide { at: Vec2::new(120.0, 0.0), across: false });
        // the nearest to its left side
        assert_eq!(e.arrange(Arrange::Align(Edge::Left)), Ok(()));
        assert_eq!(boxes(&e, &ids), [(120, 150, 140, 160)]);
    }

    #[test]
    fn auto_goes_by_what_fits() {
        let mut e = editor();
        squares(&mut e, &[(10, 10, 30, 20)]);
        assert_eq!((e.align_settings().base, e.align_base_now()), (AlignBase::Auto, AlignBase::Canvas));
        squares(&mut e, &[(10, 10, 30, 20), (50, 50, 60, 60)]);
        assert_eq!(e.align_base_now(), AlignBase::Objects);
        e.select_all();
        assert_eq!(e.align_base_now(), AlignBase::Selection);
        base(&mut e, AlignBase::Guide);
        assert_eq!(e.align_base_now(), AlignBase::Guide);
    }

    #[test]
    fn what_cannot_be_laid_out_is_told_and_nothing_moves() {
        let mut e = editor();
        base(&mut e, AlignBase::Objects);
        let ids = squares(&mut e, &[(10, 10, 30, 20)]);
        let steps = e.history_done();
        assert_eq!(e.arrange(Arrange::Align(Edge::Top)), Err(AlignRefusal::Few(2)));
        assert_eq!(e.arrange(Arrange::Space(true)), Err(AlignRefusal::Few(3)));
        base(&mut e, AlignBase::Canvas);
        e.document.layer_mut(ids[0]).unwrap().locked = true;
        assert_eq!(e.arrange(Arrange::Align(Edge::Top)), Err(AlignRefusal::Cannot));
        e.document.layer_mut(ids[0]).unwrap().locked = false;
        e.add_layer();
        assert_eq!(e.arrange(Arrange::Align(Edge::Top)), Err(AlignRefusal::Cannot), "nothing on it");
        assert_eq!((e.history_done(), boxes(&e, &ids)), (steps + 1, vec![(10, 10, 30, 20)]));
        for r in [AlignRefusal::Nothing, AlignRefusal::Few(3), AlignRefusal::Cannot, AlignRefusal::NoGuide] {
            assert!(r.words().ends_with('.'));
        }
    }

    #[test]
    fn a_folder_goes_as_one_with_all_in_it() {
        let mut e = editor();
        let ids = squares(&mut e, &[(10, 10, 30, 20), (50, 40, 60, 80)]);
        assert!(e.group_selected());
        let folder = e.layer();
        assert!(e.document.layer(folder).unwrap().is_folder());
        base(&mut e, AlignBase::Canvas);
        assert_eq!(e.arrange(Arrange::Align(Edge::Left)), Ok(()));
        assert_eq!(boxes(&e, &ids), [(0, 10, 20, 20), (40, 40, 50, 80)]);
    }

    #[test]
    fn an_unlinked_mask_is_laid_out_alone_and_a_linked_one_goes_along() {
        // a drawing from 20 to 120, all but 40 to 60 of it hidden
        let masked = || {
            let mut e = editor();
            let ids = squares(&mut e, &[(20, 20, 120, 120)]);
            let area = Selection::rectangle(200, 200, Vec2::new(40.0, 40.0), Vec2::new(60.0, 60.0), false);
            e.selection = Selected::new(area);
            assert!(e.mask_selection(true));
            e.selection = None;
            base(&mut e, AlignBase::Canvas);
            (e, ids)
        };
        let hides = |e: &Editor, x: i32, y: i32| {
            e.document.layer(e.layer).unwrap().mask.as_ref().unwrap().hidden.pixel_at(x, y)[3]
        };
        let (mut e, ids) = masked();
        e.edit_mask(false);
        assert_eq!((hides(&e, 50, 50), hides(&e, 30, 50)), (0, 255));
        assert_eq!(e.arrange(Arrange::Align(Edge::Left)), Ok(()));
        assert_eq!(boxes(&e, &ids), [(0, 20, 80, 120)], "by what shows of it");
        assert_eq!((hides(&e, 10, 50), hides(&e, 30, 50)), (0, 255));
        let (mut e, ids) = masked();
        assert!(e.toggle_mask_link(ids[0]));
        e.edit_mask(true);
        assert_eq!(e.arrange(Arrange::Align(Edge::Left)), Ok(()));
        assert_eq!(boxes(&e, &ids), [(20, 20, 120, 120)], "the drawing stays");
        assert_eq!((hides(&e, 10, 50), hides(&e, 50, 50)), (0, 255));
    }

    #[test]
    fn lines_picked_on_one_layer_line_up_with_each_other() {
        let mut e = editor();
        let id = e.add_vector_layer();
        for (x0, x1, y) in [(20.0, 60.0, 30.0), (80.0, 100.0, 90.0)] {
            let m = e.to_screen();
            e.stroke_begin(m.apply(Vec2::new(x0, y)), PenState::new(1.0, 0.0));
            e.stroke_to(m.apply(Vec2::new(x1, y)), PenState::new(1.0, 0.02));
            e.stroke_end();
            e.flush();
        }
        assert_eq!(e.document.layer(id).unwrap().strokes.len(), 2);
        e.picked = Some(crate::editor::layering::Picked { layer: id, lines: vec![0, 1], point: None });
        e.set_align_settings(AlignSettings { base: AlignBase::Objects, paths: true, ..e.align_settings() });
        assert_eq!(e.arrange(Arrange::Align(Edge::Left)), Ok(()));
        let left = |e: &Editor, i: usize| e.document.layer(id).unwrap().strokes[i].bounds().unwrap().0;
        assert!((left(&e, 0) - left(&e, 1)).abs() < 0.01, "{} {}", left(&e, 0), left(&e, 1));
        let drawn = e.document.layer(id).unwrap().pixels.painted_bounds();
        assert!(drawn.x1 < 75, "drawn again where they are now: {drawn:?}");
    }

    #[test]
    fn a_layer_with_keys_gets_one_at_the_frame_shown() {
        let w = crate::editor::animating::AnimationWork { width: 320, height: 240, ..Default::default() };
        let mut doc = w.document();
        let ball = doc.add_above(doc.layers.last().map(|l| l.id), LayerKind::Raster);
        let mut e = Editor::new(doc);
        paint(&mut e, ball, (100, 80, 120, 100));
        e.select_layer(ball);
        assert!(e.toggle_keyframes());
        base(&mut e, AlignBase::Canvas);
        let own = e.document.layer(ball).unwrap().pixels.clone();
        assert_eq!(e.arrange(Arrange::Align(Edge::Left)), Ok(()));
        assert!(e.document.layer(ball).unwrap().pixels == own, "its own pixels untouched");
        assert!(e.chosen_keys().is_some_and(|k| k.any_key()), "a key holds its new place");
    }

    #[test]
    fn the_settings_are_kept_and_read_as_far_as_they_go() {
        let mut e = editor();
        let s = AlignSettings { base: AlignBase::Guide, text_pixels: false, paths: true };
        e.set_align_settings(s);
        assert_eq!(crate::prefs::Prefs::from_json(&e.prefs().to_json()).align, s);
        assert_eq!(AlignSettings::from_json(&Value::Null), AlignSettings::default());
        let odd = json!({ "base": "moon", "paths": true, "textPixels": 3 });
        assert_eq!(AlignSettings::from_json(&odd), AlignSettings { paths: true, ..AlignSettings::default() });
    }
}
