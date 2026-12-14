//! The liquify tool on the canvas: a drag warps the chosen raster layer under its disc, dab by
//! dab (the press only marks where the stroke starts), kept as one undo step when it lifts. With
//! the keys' "Flip liquify mode" (Alt as shipped) the drag works the opposite mode.

use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::liquify::{self, Liquify, LiquifyMode};

use super::{Editor, Snapshot};

/// The undo step's name (ours: the tool's).
pub const STEP: &str = "Liquify";

/// The tool's size range (px; ours, as a brush's).
pub const SIZE_RANGE: (f32, f32) = (1.0, 1000.0);

/// A liquify drag under way.
pub(crate) struct LiquifyDrag {
    layer: LayerId,
    before: Snapshot,
    /// The last dab (canvas pixels).
    last: Vec2,
    /// The settings for this drag (the mode flipped when the keys ask).
    settings: Liquify,
    changed: bool,
}

impl Editor {
    /// The liquify tool's settings.
    pub fn liquify(&self) -> Liquify {
        self.liquify
    }

    /// New liquify settings, kept within their ranges (size 1 to 1000 px, strength and hardness 1
    /// to 100).
    pub fn set_liquify(&mut self, l: Liquify) {
        let clamp = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        self.liquify = Liquify {
            size: clamp(l.size, SIZE_RANGE.0, SIZE_RANGE.1),
            strength: clamp(l.strength.round(), 1.0, 100.0),
            hardness: clamp(l.hardness.round(), 1.0, 100.0),
            ..l
        };
    }

    /// A press of the liquify tool at screen point `at`: on a raster layer that can be drawn on,
    /// the drag starts there (`flip`: the opposite mode for this drag). False when nothing can be
    /// warped.
    pub fn liquify_press(&mut self, at: Vec2, flip: bool) -> bool {
        self.end_stroke();
        self.liquify_drag = None;
        let Some(p) = self.screen_to_canvas(at) else { return false };
        let ok = self.document.layer(self.layer).is_some_and(|l| l.kind == LayerKind::Raster && l.visible && !l.locked);
        if !ok || self.on_mask || self.transforming() {
            return false;
        }
        let mut settings = self.liquify;
        if flip {
            settings.mode = settings.mode.flipped();
        }
        let before = self.snapshot();
        self.liquify_drag = Some(LiquifyDrag { layer: self.layer, before, last: p, settings, changed: false });
        true
    }

    /// The liquify drag goes on to screen point `at` at pressure `pressure` (0 to 1): a dab every
    /// spacing along the way; the swelling, pinching and twirling modes also work where the pen
    /// stands (ours: a dab each move short of the spacing).
    pub fn liquify_to(&mut self, at: Vec2, pressure: f32) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        let Some(d) = self.liquify_drag.as_mut() else { return };
        let Some(layer) = self.document.layer_mut(d.layer) else { return };
        let selection = self.selection.as_ref().map(|s| &s.selection);
        let step = d.settings.spacing();
        let mut dabs = 0;
        while d.last.distance(p) >= step && dabs < 10_000 {
            let next = d.last + (p - d.last) * (step / d.last.distance(p));
            let r = liquify::dab(&mut layer.pixels, &d.settings, d.last, next, pressure, selection);
            d.changed |= !r.is_empty();
            d.last = next;
            dabs += 1;
        }
        let in_place = !matches!(d.settings.mode, LiquifyMode::Push | LiquifyMode::PushLeft | LiquifyMode::PushRight);
        if dabs == 0 && in_place {
            let r = liquify::dab(&mut layer.pixels, &d.settings, d.last, p, pressure, selection);
            d.changed |= !r.is_empty();
            d.last = p;
        }
        self.changed();
    }

    /// The liquify drag lifts: one undo step when it changed a pixel.
    pub fn liquify_release(&mut self) {
        let Some(d) = self.liquify_drag.take() else { return };
        if d.changed {
            self.history.record(d.before, STEP.to_owned());
            self.edits += 1;
        }
        self.changed();
    }

    /// Whether a liquify drag is under way.
    pub fn liquifying(&self) -> bool {
        self.liquify_drag.is_some()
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
        assert!(e.liquify_press(s.apply(Vec2::new(120.0, 100.0)), false));
        e.liquify_to(s.apply(Vec2::new(170.0, 100.0)), 1.0);
        e.liquify_release();
        // the column's middle row went right with the drag, its far rows stayed
        assert!(ink_x(&e, 100) > 155.0, "{}", ink_x(&e, 100));
        assert!((ink_x(&e, 5) - 150.0).abs() < 1e-3);
        assert_eq!(e.history_done(), steps + 1);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some(STEP));
        assert!(e.undo() && (ink_x(&e, 100) - 150.0).abs() < 1e-3);
        // a drag that moved nothing is no step
        assert!(e.liquify_press(s.apply(Vec2::new(20.0, 20.0)), false));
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
    fn the_flip_key_works_the_opposite_mode_and_locked_layers_stay() {
        let mut e = column();
        let at = Vec2::new(130.0, 100.0);
        e.set_liquify(Liquify { size: 80.0, strength: 100.0, mode: LiquifyMode::Expand, ..Liquify::default() });
        let s = e.to_screen();
        // expanding beside the column pushes it away; flipped, it pinches it in
        assert!(e.liquify_press(s.apply(at), false));
        e.liquify_to(s.apply(at + Vec2::new(0.5, 0.0)), 1.0);
        e.liquify_release();
        assert!(ink_x(&e, 100) > 150.0, "{}", ink_x(&e, 100));
        assert!(e.undo());
        assert!(e.liquify_press(s.apply(at), true));
        e.liquify_to(s.apply(at + Vec2::new(0.5, 0.0)), 1.0);
        e.liquify_release();
        assert!(ink_x(&e, 100) < 150.0, "{}", ink_x(&e, 100));
        // the settings' ranges
        e.set_liquify(Liquify { size: 5000.0, strength: 0.0, hardness: 300.0, ..e.liquify() });
        assert_eq!((e.liquify().size, e.liquify().strength, e.liquify().hardness), (1000.0, 1.0, 100.0));
        // a locked layer can't be warped
        let id = e.layer();
        if let Some(l) = e.document.layer_mut(id) {
            l.locked = true;
        }
        assert!(!e.liquify_press(s.apply(at), false));
    }
}
