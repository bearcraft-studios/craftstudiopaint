//! The liquify tool on the canvas: a drag warps the chosen raster layers (a folder's, and the masks
//! linked to them) under its disc all alike, dab by
//! dab (the press only marks where the stroke starts), kept as one undo step when it lifts. With
//! the keys' "Flip liquify mode" (Alt as shipped) the drag works the opposite mode; with their
//! "Straight line" (Shift as shipped) the drag lays a line from the press, worked along it when it
//! lifts (as a drawing tool's straight line).
//!
//! The dabs wait for the next frame, which works them into the layer all at once: the pointer's
//! moves cost next to nothing however large the disc. What a drag did to the layer is kept as ways
//! rather than pixels, and the next drag goes on from those while nothing else changed the layer
//! (an undo goes back to its own): each pixel is read once from the picture as it was before the
//! first of them, so drag after drag stays sharp.

use craftstudiopaint_engine::document::{Document, LayerId};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::liquify::{Liquify, LiquifyMode, Warp};
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::subtool::MAX_SIZE;

use super::acting::Act;
use super::{Editor, Snapshot};

/// The undo step's name (ours: the tool's).
pub const STEP: &str = "Liquify";

/// The tool's size range (px; ours, as a brush's: the same slider sets both).
pub const SIZE_RANGE: (f32, f32) = (1.0, MAX_SIZE);

/// The finished drags' warps kept for the next to go on from (an undo or two back too), and the bytes
/// they may hold together; the last is kept whatever it holds, until something is drawn.
const KEPT: usize = 16;
const KEPT_BYTES: u64 = 128 << 20;

/// A liquify drag under way.
pub(crate) struct LiquifyDrag {
    /// The pictures it warps: a layer's own, or (true) its mask.
    on: Vec<(LayerId, bool)>,
    before: Snapshot,
    /// The last dab (canvas pixels).
    last: Vec2,
    /// The settings for this drag (the mode flipped when the keys ask).
    settings: Liquify,
    changed: bool,
    /// The dabs the next frame lays: from where, to where, how hard.
    waiting: Vec<(Vec2, Vec2, f32)>,
    /// What the drag did so far (none before its first dabs).
    warp: Option<Warp>,
    /// A straight line's press and where the pointer is now (canvas pixels), and its pressure.
    line: Option<(Vec2, Vec2, f32)>,
}

/// Picture `at` of `doc`.
fn picture(doc: &Document, at: (LayerId, bool)) -> Option<&Raster> {
    let l = doc.layer(at.0)?;
    if at.1 { l.mask.as_ref().map(|m| &m.hidden) } else { Some(&l.pixels) }
}

fn picture_mut(doc: &mut Document, at: (LayerId, bool)) -> Option<&mut Raster> {
    let l = doc.layer_mut(at.0)?;
    if at.1 { l.mask.as_mut().map(|m| &mut m.hidden) } else { Some(&mut l.pixels) }
}

impl LiquifyDrag {
    pub fn warp(&mut self) -> Option<&mut Warp> {
        self.warp.as_mut()
    }
}

impl Editor {
    /// The liquify tool's settings.
    pub fn liquify(&self) -> Liquify {
        self.liquify
    }

    /// New liquify settings, kept within their ranges (size 1 px to a brush's most, strength and
    /// hardness 1 to 100).
    pub fn set_liquify(&mut self, l: Liquify) {
        let clamp = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        self.liquify = Liquify {
            size: clamp(l.size, SIZE_RANGE.0, SIZE_RANGE.1),
            strength: clamp(l.strength.round(), 1.0, 100.0),
            hardness: clamp(l.hardness.round(), 1.0, 100.0),
            ..l
        };
    }

    /// The settings as kept between launches.
    pub(crate) fn liquify_json(&self) -> serde_json::Value {
        let l = self.liquify;
        let mode = LiquifyMode::ALL.iter().position(|m| *m == l.mode).unwrap_or(0);
        serde_json::json!({
            "size": l.size,
            "mode": mode,
            "strength": l.strength,
            "hardness": l.hardness,
            "antiAlias": l.anti_alias,
            "referDragged": l.refer_dragged,
        })
    }

    /// The settings kept between launches taken back (each missing or odd one left as it is).
    pub(crate) fn set_liquify_json(&mut self, v: &serde_json::Value) {
        let mut l = self.liquify;
        let num = |k: &str| v.get(k).and_then(serde_json::Value::as_f64).map(|x| x as f32);
        let flag = |k: &str| v.get(k).and_then(serde_json::Value::as_bool);
        l.size = num("size").unwrap_or(l.size);
        l.strength = num("strength").unwrap_or(l.strength);
        l.hardness = num("hardness").unwrap_or(l.hardness);
        l.anti_alias = flag("antiAlias").unwrap_or(l.anti_alias);
        l.refer_dragged = flag("referDragged").unwrap_or(l.refer_dragged);
        if let Some(m) = v.get("mode").and_then(serde_json::Value::as_u64).and_then(|i| usize::try_from(i).ok()) {
            l.mode = LiquifyMode::ALL.get(m).copied().unwrap_or(l.mode);
        }
        self.set_liquify(l);
    }

    /// A press of the liquify tool at screen point `at`: with a raster layer that can be drawn on among
    /// those chosen, or in a folder chosen (see [`super::acting`]), the drag starts there (`flip`: the
    /// opposite mode for this drag; `straight`: a straight
    /// line from here, worked when it lifts). False when nothing can be warped.
    pub fn liquify_press(&mut self, at: Vec2, flip: bool, straight: bool) -> bool {
        self.end_stroke();
        if self.liquifying() {
            self.liquify_release();
        }
        let Some(p) = self.screen_to_canvas(at) else { return false };
        if self.transforming() {
            return false;
        }
        let pictures = self.acted_on(Act::Liquify).into_iter();
        let on: Vec<(LayerId, bool)> = pictures
            .flat_map(|t| [t.own.then_some((t.layer, false)), t.mask.then_some((t.layer, true))])
            .flatten()
            .collect();
        if on.is_empty() {
            return false;
        }
        let mut settings = self.liquify;
        if flip {
            settings.mode = settings.mode.flipped();
        }
        let before = self.snapshot();
        let line = straight.then_some((p, p, 1.0));
        self.liquify_drag =
            Some(LiquifyDrag { on, before, last: p, settings, changed: false, waiting: Vec::new(), warp: None, line });
        true
    }

    /// The liquify drag goes on to screen point `at` at pressure `pressure` (0 to 1): a dab every
    /// spacing along the way; the swelling, pinching and twirling modes also work where the pen
    /// stands (ours: a dab each move short of the spacing).
    pub fn liquify_to(&mut self, at: Vec2, pressure: f32) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        // a straight line only follows the pointer until it lifts
        if let Some(LiquifyDrag { line: Some((_, to, force)), .. }) = self.liquify_drag.as_mut() {
            (*to, *force) = (p, pressure);
            self.mark_changed();
            return;
        }
        self.liquify_along(p, pressure);
    }

    /// The drag's dabs from its last to canvas point `p` at pressure `pressure`, for the next frame.
    fn liquify_along(&mut self, p: Vec2, pressure: f32) {
        let Some(d) = self.liquify_drag.as_mut() else { return };
        let step = d.settings.spacing();
        let had = d.waiting.len();
        while d.last.distance(p) >= step && d.waiting.len() < had + 10_000 {
            let next = d.last + (p - d.last) * (step / d.last.distance(p));
            d.waiting.push((d.last, next, pressure));
            d.last = next;
        }
        if d.waiting.len() == had && !d.settings.pushes() {
            d.waiting.push((d.last, p, pressure));
            d.last = p;
        }
        if d.waiting.len() > had {
            self.changed();
        }
    }

    /// Lays the drag's dabs since the last frame (see [`Editor::flush`]).
    pub(super) fn lay_liquify(&mut self) {
        let Some(d) = self.liquify_drag.as_mut().filter(|d| !d.waiting.is_empty()) else { return };
        let waiting = std::mem::take(&mut d.waiting);
        let pictures: Vec<&Raster> = d.on.iter().filter_map(|at| picture(&self.document, *at)).collect();
        if pictures.is_empty() || pictures.len() != d.on.len() {
            return;
        }
        // on from the ways that made the layers what they are, this drag's or an earlier one's; else from
        // their pixels
        let mut warp = match d.warp.take() {
            Some(w) if w.left_all(&pictures) => w,
            _ => match self.liquified.iter().rev().find(|w| w.left_all(&pictures)) {
                Some(w) => w.clone(),
                // (fewer of the layers an earlier drag took)
                None => {
                    let some = self.liquified.iter().rev().find_map(|w| w.for_some(&pictures));
                    some.unwrap_or_else(|| Warp::of_all(&pictures))
                }
            },
        };
        let selection = self.selection.as_ref().map(|s| &s.selection);
        for (from, at, pressure) in waiting {
            warp.dab(&d.settings, from, at, pressure, selection);
        }
        // (taken out of the document meanwhile, to be changed all at once)
        let mut taken: Vec<Raster> =
            d.on.iter()
                .filter_map(|at| Some(std::mem::replace(picture_mut(&mut self.document, *at)?, Raster::new(1, 1))))
                .collect();
        d.changed |= warp.lay_all(&mut taken.iter_mut().collect::<Vec<_>>(), d.settings.anti_alias);
        for (at, r) in d.on.iter().zip(taken) {
            if let Some(place) = picture_mut(&mut self.document, *at) {
                *place = r;
            }
        }
        d.warp = Some(warp);
    }

    /// The liquify drag lifts: a straight line worked from its press to where it lifts; one undo
    /// step when it changed a pixel.
    pub fn liquify_release(&mut self) {
        if let Some((_, to, force)) = self.liquify_drag.as_ref().and_then(|d| d.line) {
            self.liquify_along(to, force);
        }
        self.lay_liquify();
        let Some(d) = self.liquify_drag.take() else { return };
        if d.changed {
            self.history.record(d.before, STEP.to_owned());
            self.edits += 1;
            if let Some(w) = d.warp {
                self.liquified.push(w);
                self.keep_liquified();
            }
        }
        self.changed();
    }

    /// Lets the oldest of the finished drags' warps go until those left keep to [`KEPT`] and [`KEPT_BYTES`].
    fn keep_liquified(&mut self) {
        let (mut bytes, mut from) = (0, 0);
        for (i, w) in self.liquified.iter().enumerate().rev() {
            // (one drag's ways are mostly the next one's too)
            bytes += w.bytes_beside(self.liquified.get(i + 1));
            if self.liquified.len() - i > KEPT || (bytes > KEPT_BYTES && i + 1 < self.liquified.len()) {
                from = i + 1;
                break;
            }
        }
        self.liquified.drain(..from);
    }

    /// Whether a liquify drag is under way.
    pub fn liquifying(&self) -> bool {
        self.liquify_drag.is_some()
    }

    /// A straight line being dragged out with the liquify tool, on the screen (screen pixels:
    /// from its press to the pointer).
    pub fn liquify_line(&self) -> Option<(Vec2, Vec2)> {
        let (from, to, _) = self.liquify_drag.as_ref()?.line?;
        let s = self.to_screen();
        Some((s.apply(from), s.apply(to)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    /// A 300 x 200 canvas with a black column at x = 148..152 on the chosen layer, the view one
    /// to one.
    fn column() -> Editor {
        let mut e = Editor::new(Document::new(300, 200, 72));
        e.set_viewport(crate::editor::Viewport { width: 300.0, height: 200.0, density: 1.0, insets: [0.0; 4] });
        let id = e.layer();
        if let Some(l) = e.document.layer_mut(id) {
            for y in 0..200 {
                for x in 148..152 {
                    l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        e
    }

    fn ink_x(e: &Editor, y: u32) -> f32 {
        let px = &e.document().layer(e.layer()).unwrap().pixels;
        let (mut sum, mut n) = (0.0, 0.0);
        for x in 0..300 {
            let a = f32::from(px.pixel(x, y)[3]);
            sum += a * (x as f32 + 0.5);
            n += a;
        }
        sum / n
    }

    #[test]
    fn a_liquify_drag_pushes_the_layer_and_is_one_step() {
        let mut e = column();
        e.set_liquify(Liquify { size: 80.0, hardness: 100.0, ..Liquify::default() });
        let s = e.to_screen();
        let steps = e.history_done();
        assert!(e.liquify_press(s.apply(Vec2::new(120.0, 100.0)), false, false));
        e.liquify_to(s.apply(Vec2::new(170.0, 100.0)), 1.0);
        e.liquify_release();
        // the column's middle row went right with the drag, its far rows stayed
        assert!(ink_x(&e, 100) > 155.0, "{}", ink_x(&e, 100));
        assert!((ink_x(&e, 5) - 150.0).abs() < 1e-3);
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(STEP));
        assert!(e.undo() && (ink_x(&e, 100) - 150.0).abs() < 1e-3);
        // a drag that moved nothing is no step
        assert!(e.liquify_press(s.apply(Vec2::new(20.0, 20.0)), false, false));
        e.liquify_release();
        assert_eq!(e.history_done(), steps);
    }

    #[test]
    fn the_liquify_rows_set_its_settings() {
        use crate::panels::{liquify_item::*, liquify_rows, set_property};
        let mut e = column();
        let labels: Vec<String> = liquify_rows(&e).iter().map(|r| r.label.clone()).collect();
        assert_eq!(labels, ["Brush size", "Mode", "Strength", "Hardness", "Anti-aliasing"]);
        assert!(set_property(&mut e, MODE, 5.0) && e.liquify().mode == LiquifyMode::TwirlClockwise);
        assert!(set_property(&mut e, STRENGTH, 250.0) && e.liquify().strength == 100.0);
        assert!(set_property(&mut e, SIZE, 40.0) && e.liquify().size == 40.0);
        assert!(set_property(&mut e, ANTI_ALIAS, 0.0) && !e.liquify().anti_alias);
        // the stored defaults
        assert_eq!(
            (Liquify::default().size, Liquify::default().strength, Liquify::default().hardness),
            (100.0, 70.0, 50.0)
        );
    }

    #[test]
    fn a_pen_drags_the_liquify_tool_and_alt_flips_its_mode() {
        use crate::touch::{HeldKeys, Phase, PointerEvent, PointerKind, ToolMode, Touches};
        let mut e = column();
        e.set_liquify(Liquify { size: 80.0, strength: 100.0, mode: LiquifyMode::Pinch, ..Liquify::default() });
        let mut t = Touches::default();
        t.mode = ToolMode::Liquify;
        let m = e.to_screen();
        let ev = |phase: Phase, x: f32, time: f64| {
            let p = m.apply(Vec2::new(x, 100.0));
            PointerEvent::new(1, phase, PointerKind::Pen, p.x, p.y, 1.0, 0.0, time)
        };
        let drag = |t: &mut Touches, e: &mut Editor| {
            t.handle(e, ev(Phase::Down, 130.0, 0.0));
            t.handle(e, ev(Phase::Move, 130.5, 0.1));
            t.handle(e, ev(Phase::Up, 130.5, 0.2));
        };
        // pinching beside the column pulls it in
        drag(&mut t, &mut e);
        assert!(ink_x(&e, 100) < 150.0, "{}", ink_x(&e, 100));
        assert!(e.undo());
        // Alt (Flip liquify mode as shipped): it swells away instead
        t.keys = HeldKeys { alt: true, ..HeldKeys::default() };
        drag(&mut t, &mut e);
        assert!(ink_x(&e, 100) > 150.0, "{}", ink_x(&e, 100));
    }

    #[test]
    fn with_shift_a_liquify_drag_works_along_a_straight_line_when_it_lifts() {
        use crate::touch::{HeldKeys, Phase, PointerEvent, PointerKind, ToolMode, Touches};
        let mut e = column();
        e.set_liquify(Liquify { size: 60.0, hardness: 100.0, ..Liquify::default() });
        let mut t = Touches::default();
        t.mode = ToolMode::Liquify;
        let m = e.to_screen();
        let ev = |phase: Phase, x: f32, y: f32, time: f64| {
            let p = m.apply(Vec2::new(x, y));
            PointerEvent::new(1, phase, PointerKind::Pen, p.x, p.y, 1.0, 0.0, time)
        };
        // a drag from (120, 100) round by (150, 160) to (180, 100)
        let drag = |t: &mut Touches, e: &mut Editor| {
            t.handle(e, ev(Phase::Down, 120.0, 100.0, 0.0));
            t.handle(e, ev(Phase::Move, 150.0, 160.0, 0.1));
            t.handle(e, ev(Phase::Move, 180.0, 100.0, 0.2));
        };
        let steps = e.history_done();
        // Shift ("Straight line" as shipped): nothing moves until it lifts, the line shows from the
        // press to the pointer
        t.keys = HeldKeys { shift: true, ..HeldKeys::default() };
        drag(&mut t, &mut e);
        assert!((ink_x(&e, 100) - 150.0).abs() < 1e-3 && (ink_x(&e, 135) - 150.0).abs() < 1e-3);
        let (a, b) = e.liquify_line().unwrap();
        assert!(a.distance(m.apply(Vec2::new(120.0, 100.0))) < 0.01);
        assert!(b.distance(m.apply(Vec2::new(180.0, 100.0))) < 0.01);
        t.handle(&mut e, ev(Phase::Up, 180.0, 100.0, 0.3));
        // worked along the line: the row it ran along pushed right, the rows the pointer went round
        // by untouched; one step
        assert!(ink_x(&e, 100) > 155.0, "{}", ink_x(&e, 100));
        assert!((ink_x(&e, 135) - 150.0).abs() < 1e-3, "{}", ink_x(&e, 135));
        assert!(e.liquify_line().is_none());
        assert_eq!(e.history_done(), steps + 1);
        // without it the drag works where the pointer went
        assert!(e.undo());
        t.keys = HeldKeys::default();
        drag(&mut t, &mut e);
        assert!(e.liquify_line().is_none());
        t.handle(&mut e, ev(Phase::Up, 180.0, 100.0, 0.3));
        assert!((ink_x(&e, 135) - 150.0).abs() > 0.5, "{}", ink_x(&e, 135));
    }

    #[test]
    fn the_flip_key_works_the_opposite_mode_and_locked_layers_stay() {
        let mut e = column();
        let at = Vec2::new(130.0, 100.0);
        e.set_liquify(Liquify { size: 80.0, strength: 100.0, mode: LiquifyMode::Expand, ..Liquify::default() });
        let s = e.to_screen();
        // expanding beside the column pushes it away; flipped, it pinches it in
        assert!(e.liquify_press(s.apply(at), false, false));
        e.liquify_to(s.apply(at + Vec2::new(0.5, 0.0)), 1.0);
        e.liquify_release();
        assert!(ink_x(&e, 100) > 150.0, "{}", ink_x(&e, 100));
        assert!(e.undo());
        assert!(e.liquify_press(s.apply(at), true, false));
        e.liquify_to(s.apply(at + Vec2::new(0.5, 0.0)), 1.0);
        e.liquify_release();
        assert!(ink_x(&e, 100) < 150.0, "{}", ink_x(&e, 100));
        // the settings' ranges
        e.set_liquify(Liquify { size: 5000.0, strength: 0.0, hardness: 300.0, ..e.liquify() });
        assert_eq!((e.liquify().size, e.liquify().strength, e.liquify().hardness), (MAX_SIZE, 1.0, 100.0));
        // a locked layer can't be warped
        let id = e.layer();
        if let Some(l) = e.document.layer_mut(id) {
            l.locked = true;
        }
        assert!(!e.liquify_press(s.apply(at), false, false));
    }

    /// A canvas of `side` x `side` with stripes 4 px wide, the view one to one.
    fn stripes(side: u32) -> Editor {
        let mut e = Editor::new(Document::new(side, side, 72));
        let screen = side as f32;
        e.set_viewport(crate::editor::Viewport { width: screen, height: screen, density: 1.0, insets: [0.0; 4] });
        let id = e.layer();
        let l = e.document.layer_mut(id).unwrap();
        for y in 0..side {
            for x in (0..side).filter(|x| x / 4 % 2 == 0) {
                l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        e
    }

    /// How sharp the stripes are round the middle: each row's strongest step, their mean (1: whole).
    fn sharp(e: &Editor) -> f32 {
        let px = &e.document().layer(e.layer()).unwrap().pixels;
        let a = |x: u32, y: u32| f32::from(px.pixel(x, y)[3]) / 255.0;
        let m = px.width() / 2;
        let row = |y: u32| (m - 40..m + 40).map(|x| (a(x + 1, y) - a(x, y)).abs()).fold(0.0, f32::max);
        (m - 30..m + 30).map(row).sum::<f32>() / 60.0
    }

    /// The `k`th drag to and fro across the middle.
    fn to_and_fro(e: &mut Editor, k: usize) {
        let m = e.document().width as f32 / 2.0;
        let (a, b) = (Vec2::new(m - 60.0, m), Vec2::new(m + 60.0, m));
        let (a, b) = if k.is_multiple_of(2) { (a, b) } else { (b, a) };
        let s = e.to_screen();
        assert!(e.liquify_press(s.apply(a), false, false));
        for i in 1..=10 {
            e.liquify_to(s.apply(a.lerp(b, i as f32 / 10.0)), 1.0);
            if i % 2 == 0 {
                e.flush();
            }
        }
        e.liquify_release();
    }

    #[test]
    fn drag_after_drag_leaves_the_picture_sharp_an_undo_between_them_too() {
        let mut e = stripes(300);
        e.set_liquify(Liquify { size: 147.0, strength: 60.0, hardness: 98.0, ..Liquify::default() });
        let steps = e.history_done();
        for k in 0..12 {
            to_and_fro(&mut e, k);
        }
        assert_eq!(e.history_done(), steps + 12);
        assert!(sharp(&e) > 0.95, "{}", sharp(&e));
        // back two steps, and on from there: those steps' own ways
        let twelve = e.document().layer(e.layer()).unwrap().pixels.clone();
        assert!(e.undo() && e.undo());
        for k in 10..14 {
            to_and_fro(&mut e, k);
        }
        assert!(sharp(&e) > 0.95, "{}", sharp(&e));
        assert!(e.undo() && e.undo());
        assert!(e.document().layer(e.layer()).unwrap().pixels == twelve, "the same drags again, the same picture");
        // a drag on after something else was drawn starts from the pixels as they are now
        let id = e.layer();
        for i in 0..64 {
            e.document.layer_mut(id).unwrap().pixels.set_pixel(146 + i % 8, 146 + i / 8, [255, 0, 0, 255]);
        }
        to_and_fro(&mut e, 12);
        let px = &e.document().layer(id).unwrap().pixels;
        let red = (0..300 * 300).filter(|i| px.pixel(i % 300, i / 300)[0] > 128).map(|i| (i % 300) as f32);
        let (n, x) = red.fold((0.0, 0.0), |(n, sum), x| (n + 1.0, sum + x));
        assert!(n > 10.0 && x / n > 170.0, "the dot went along: {n} px, about {}", x / n);
    }

    #[test]
    fn a_drag_goes_on_sharp_from_layers_packed_since_the_last() {
        use craftstudiopaint_engine::raster::Rest;
        let drags = |packed: bool| {
            let mut e = stripes(300);
            e.set_liquify(Liquify { size: 147.0, strength: 60.0, hardness: 98.0, ..Liquify::default() });
            for k in 0..6 {
                to_and_fro(&mut e, k);
                if !packed {
                    continue;
                }
                let mut grids = Vec::new();
                e.each_picture(&mut |r, _| grids.push(r.tiles_held()));
                let mut rest = Rest::of(&grids, &[], true);
                assert!(rest.tiles() > 0);
                e.settle_tiles(&mut rest);
                // the picture the drag's ways read from is packed with the rest, not held open beside it
                let mut open = 0;
                let last = e.liquified.last_mut().unwrap();
                last.each_picture(&mut |r| {
                    let (cols, rows) = r.grid();
                    let at = (0..cols * rows).map(|i| r.tile(i % cols, i / cols));
                    open += at.flatten().filter(|t| t.px.is_open()).count();
                });
                assert_eq!(open, 0);
            }
            assert!(sharp(&e) > 0.95, "{}", sharp(&e));
            assert_eq!(e.liquified.len(), 6);
            e.document().layer(e.layer()).unwrap().pixels.clone()
        };
        assert!(drags(true) == drags(false));
    }

    #[test]
    fn a_drags_dabs_wait_for_the_frame() {
        let mut e = column();
        e.set_liquify(Liquify { size: 80.0, hardness: 100.0, ..Liquify::default() });
        let s = e.to_screen();
        let revision = e.revision();
        assert!(e.liquify_press(s.apply(Vec2::new(120.0, 100.0)), false, false));
        e.liquify_to(s.apply(Vec2::new(170.0, 100.0)), 1.0);
        // the pointer's move only leaves them for the frame, which it asks for
        assert!((ink_x(&e, 100) - 150.0).abs() < 1e-3);
        assert_ne!(e.revision(), revision);
        e.flush();
        let shown = ink_x(&e, 100);
        assert!(shown > 155.0, "{shown}");
        e.liquify_release();
        assert_eq!(ink_x(&e, 100), shown);
    }

    #[test]
    fn the_warps_kept_are_the_last_few_until_something_is_drawn() {
        let mut e = stripes(300);
        e.set_liquify(Liquify { size: 60.0, ..Liquify::default() });
        for k in 0..KEPT + 4 {
            to_and_fro(&mut e, k);
        }
        assert_eq!(e.liquified.len(), KEPT);
        // they share what they have in common
        let bytes: u64 = e.liquified.iter().enumerate().map(|(i, w)| w.bytes_beside(e.liquified.get(i + 1))).sum();
        assert!(bytes < KEPT_BYTES);
        let s = e.to_screen();
        assert!(e.stroke_begin(s.apply(Vec2::new(20.0, 20.0)), crate::editor::PenState::new(1.0, 0.0)));
        e.stroke_end();
        assert!(e.liquified.is_empty());
    }
}
