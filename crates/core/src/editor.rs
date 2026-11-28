//! The editor: a document open with a layer chosen, a tool in hand, the view onto the canvas, and
//! every command the interfaces offer (drawing, erasing, undo and redo, moving the view), as plain
//! Rust both apps and the tests drive.

use craftstudiopaint_engine::brush::{AntiAliasing, Dab, RoundTip, Sample, StrokeBuilder};
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::{Document, LayerId};
use craftstudiopaint_engine::geom::{Affine, Vec2};
use craftstudiopaint_engine::history::History;
use craftstudiopaint_engine::paint::{PaintMode, StrokePaint};
use craftstudiopaint_engine::view::View;
use craftstudiopaint_gpu::{Frame, FrameLayer};

/// The tools in hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum Tool {
    Pen,
    Eraser,
}

/// How many steps can be undone.
pub const UNDO_STEPS: usize = 200;

/// The gap kept round the canvas when it is fitted to the screen, interface units.
pub const FIT_MARGIN: f32 = 16.0;

/// The zoom steps of zooming in and out (screen pixels per canvas pixel), smallest first.
pub const ZOOM_STEPS: [f32; 28] = [
    0.01, 0.015, 0.02, 0.03, 0.04, 0.05, 0.0625, 0.0833, 0.10, 0.125, 0.167, 0.20, 0.25, 0.333, 0.40, 0.50, 0.667, 1.0,
    1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0,
];

/// The first and last zoom steps.
pub const MIN_ZOOM_STEP: f32 = 0.01;
pub const MAX_ZOOM_STEP: f32 = 32.0;

/// How far the rotate commands (and a notch of the wheel with Shift) turn the canvas, degrees.
pub const ROTATION_STEP: f32 = 5.0;

/// What an undo step puts back: the document and the layer chosen in it.
#[derive(Clone, Debug, PartialEq)]
struct Snapshot {
    document: Document,
    layer: LayerId,
}

/// A stroke under way.
struct Stroke {
    builder: StrokeBuilder,
    paint: StrokePaint,
    layer: LayerId,
    /// The editor before the stroke.
    before: Snapshot,
}

/// The screen the canvas shows on: its size and the interface's parts over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
    /// Screen units per interface unit.
    pub density: f32,
    /// What the bars cover: left, top, right, bottom (screen units).
    pub insets: [f32; 4],
}

impl Default for Viewport {
    fn default() -> Viewport {
        Viewport { width: 1.0, height: 1.0, density: 1.0, insets: [0.0; 4] }
    }
}

pub struct Editor {
    document: Document,
    layer: LayerId,
    history: History<Snapshot>,
    tool: Tool,
    pen: RoundTip,
    eraser: RoundTip,
    colour: Rgba,
    view: View,
    /// The canvas is shown mirrored left to right.
    flipped: bool,
    viewport: Viewport,
    /// The view is the fitted one, and follows the screen's changes.
    fitted: bool,
    stroke: Option<Stroke>,
    revision: u64,
}

impl Editor {
    pub fn new(document: Document) -> Editor {
        let layer = document.layers.last().map_or(0, |l| l.id);
        let mut e = Editor {
            document,
            layer,
            history: History::new(UNDO_STEPS),
            tool: Tool::Pen,
            pen: RoundTip::PEN,
            eraser: RoundTip::ERASER,
            colour: Rgba::BLACK,
            view: View::fit((1, 1), (1, 1)),
            flipped: false,
            viewport: Viewport::default(),
            fitted: true,
            stroke: None,
            revision: 1,
        };
        e.fit();
        e
    }

    fn changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Changes whenever anything shown changes.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn canvas_size(&self) -> (u32, u32) {
        self.document.size()
    }

    /// The layer painted on.
    pub fn layer(&self) -> LayerId {
        self.layer
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { document: self.document.clone(), layer: self.layer }
    }

    fn restore(&mut self, s: Snapshot) {
        self.document = s.document;
        self.layer = s.layer;
        if self.document.layer(self.layer).is_none() {
            self.layer = self.document.layers.last().map_or(0, |l| l.id);
        }
        self.changed();
    }

    // ---- undo ----

    pub fn undo(&mut self) -> bool {
        self.end_stroke();
        let mut current = self.snapshot();
        if self.history.undo(&mut current) {
            self.restore(current);
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        self.end_stroke();
        let mut current = self.snapshot();
        if self.history.redo(&mut current) {
            self.restore(current);
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    // ---- tools ----

    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub fn set_tool(&mut self, tool: Tool) {
        if self.tool != tool {
            self.end_stroke();
            self.tool = tool;
            self.changed();
        }
    }

    /// The settings of the tool in hand.
    pub fn tip(&self) -> &RoundTip {
        match self.tool {
            Tool::Pen => &self.pen,
            Tool::Eraser => &self.eraser,
        }
    }

    fn tip_mut(&mut self) -> &mut RoundTip {
        match self.tool {
            Tool::Pen => &mut self.pen,
            Tool::Eraser => &mut self.eraser,
        }
    }

    /// The brush size of the tool in hand, pixels (kept within its limits).
    pub fn set_brush_size(&mut self, px: f32) {
        if px.is_finite() {
            let tip = self.tip_mut();
            *tip = RoundTip { size: px, ..*tip }.clamped();
            self.changed();
        }
    }

    /// The opacity of the tool in hand, 0..1.
    pub fn set_opacity(&mut self, v: f32) {
        if v.is_finite() {
            self.tip_mut().opacity = v.clamp(0.0, 1.0);
            self.changed();
        }
    }

    pub fn set_anti_aliasing(&mut self, aa: AntiAliasing) {
        self.tip_mut().anti_aliasing = aa;
        self.changed();
    }

    /// The stabilization of the tool in hand.
    pub fn set_stabilization(&mut self, v: u32) {
        let tip = self.tip_mut();
        *tip = RoundTip { stabilization: v, ..*tip }.clamped();
        self.changed();
    }

    pub fn colour(&self) -> Rgba {
        self.colour
    }

    pub fn set_colour(&mut self, c: Rgba) {
        self.colour = c.clamped();
        self.changed();
    }

    // ---- the view ----

    pub fn view(&self) -> View {
        self.view
    }

    /// The canvas-to-screen map, the mirror included.
    pub fn to_screen(&self) -> Affine {
        if self.flipped {
            let (w, _) = self.canvas_size();
            let mirror = Affine { a: -1.0, b: 0.0, c: 0.0, d: 1.0, e: w as f32, f: 0.0 };
            mirror.then(self.view.to_screen())
        } else {
            self.view.to_screen()
        }
    }

    /// The canvas point under screen point `p`.
    pub fn screen_to_canvas(&self, p: Vec2) -> Option<Vec2> {
        self.to_screen().inverse().map(|m| m.apply(p))
    }

    pub fn flipped(&self) -> bool {
        self.flipped
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// The screen changed size or the bars moved: a fitted canvas is fitted again.
    pub fn set_viewport(&mut self, vp: Viewport) {
        let ok = |v: f32| v.is_finite() && v > 0.0;
        if !(ok(vp.width) && ok(vp.height) && ok(vp.density)) {
            return;
        }
        let insets = vp.insets.map(|v| if v.is_finite() { v.max(0.0) } else { 0.0 });
        let vp = Viewport { insets, ..vp };
        if vp != self.viewport {
            self.viewport = vp;
            if self.fitted {
                self.fit();
            }
            self.changed();
        }
    }

    /// The middle of the screen clear of the bars, screen units.
    pub fn view_centre(&self) -> Vec2 {
        let vp = self.viewport;
        let [l, t, r, b] = vp.insets;
        Vec2::new(l + (vp.width - l - r).max(1.0) / 2.0, t + (vp.height - t - b).max(1.0) / 2.0)
    }

    /// The whole canvas centred in the screen clear of the bars, a margin round it, turned and
    /// mirrored as it was.
    pub fn fit(&mut self) {
        self.fit_turned(self.view.rotation());
    }

    fn fit_turned(&mut self, rotation: f32) {
        let vp = self.viewport;
        let m = FIT_MARGIN * vp.density;
        let [l, t, r, b] = vp.insets;
        let screen = (vp.width.round().max(1.0) as u32, vp.height.round().max(1.0) as u32);
        self.view = View::fit_rotated(self.canvas_size(), screen, [l + m, t + m, r + m, b + m], rotation);
        self.fitted = true;
        self.changed();
    }

    /// The view as it starts: upright, not mirrored, the whole canvas fitted.
    pub fn reset_display(&mut self) {
        self.flipped = false;
        self.fit_turned(0.0);
    }

    /// One step of a gesture (see [`View::gesture`]).
    pub fn gesture(&mut self, pivot: Vec2, pan: Vec2, scale: f32, rotation: f32) {
        self.view.gesture(pivot, pan, scale, rotation);
        self.fitted = false;
        self.changed();
    }

    /// The zoom: screen pixels per canvas pixel.
    pub fn zoom(&self) -> f32 {
        self.view.zoom()
    }

    /// Zooms to `zoom` round screen point `pivot`.
    pub fn zoom_to(&mut self, zoom: f32, pivot: Vec2) {
        let now = self.zoom();
        if zoom.is_finite() && zoom > 0.0 && now > 0.0 {
            self.gesture(pivot, Vec2::ZERO, zoom / now, 0.0);
        }
    }

    /// Zooms in to the next step round `pivot` (the screen's middle if none).
    pub fn zoom_in(&mut self, pivot: Option<Vec2>) {
        let now = self.zoom();
        let next = ZOOM_STEPS.iter().copied().find(|z| *z > now * 1.001).unwrap_or(MAX_ZOOM_STEP);
        let pivot = pivot.unwrap_or_else(|| self.view_centre());
        self.zoom_to(next, pivot);
    }

    /// Zooms out to the step before round `pivot` (the screen's middle if none).
    pub fn zoom_out(&mut self, pivot: Option<Vec2>) {
        let now = self.zoom();
        let next = ZOOM_STEPS.iter().rev().copied().find(|z| *z < now / 1.001).unwrap_or(MIN_ZOOM_STEP);
        let pivot = pivot.unwrap_or_else(|| self.view_centre());
        self.zoom_to(next, pivot);
    }

    /// The canvas at its own size (one canvas pixel a screen pixel), round the screen's middle.
    pub fn actual_size(&mut self) {
        let centre = self.view_centre();
        self.zoom_to(1.0, centre);
    }

    /// The canvas's turn on the screen, degrees, -180..180 (clockwise positive).
    pub fn rotation_degrees(&self) -> f32 {
        let r = self.view.rotation().to_degrees();
        if r.is_finite() { r } else { 0.0 }
    }

    /// Turns the canvas by `degrees` (clockwise) round the screen's middle.
    pub fn rotate_by(&mut self, degrees: f32) {
        if degrees.is_finite() {
            let centre = self.view_centre();
            self.gesture(centre, Vec2::ZERO, 1.0, degrees.to_radians());
        }
    }

    /// Turns the canvas upright again round the screen's middle.
    pub fn reset_rotation(&mut self) {
        let r = -self.rotation_degrees();
        self.rotate_by(r);
    }

    /// Mirrors the canvas on the screen left to right, round the screen's middle.
    pub fn flip_horizontal(&mut self) {
        let centre = self.view_centre();
        let under = self.screen_to_canvas(centre);
        self.flipped = !self.flipped;
        // the canvas point that was in the middle stays there
        if let Some(under) = under {
            let now = self.to_screen().apply(under);
            self.view.gesture(Vec2::ZERO, centre - now, 1.0, 0.0);
        }
        self.fitted = false;
        self.changed();
    }

    // ---- strokes ----

    /// A stroke starts at screen point `at`, `pressure` 0..1. False when the layer can't be
    /// painted (none, or hidden).
    pub fn stroke_begin(&mut self, at: Vec2, pressure: f32) -> bool {
        self.end_stroke();
        let mode = match self.tool {
            Tool::Pen => PaintMode::Paint,
            Tool::Eraser => PaintMode::Erase,
        };
        let Some(target) = self.document.layer(self.layer) else { return false };
        if !target.visible {
            return false;
        }
        let tip = *self.tip();
        let paint = StrokePaint::new(&target.pixels, self.colour, &tip, mode);
        let before = self.snapshot();
        self.stroke = Some(Stroke { builder: StrokeBuilder::new(tip), paint, layer: self.layer, before });
        self.stroke_to(at, pressure);
        true
    }

    /// The stroke goes on to screen point `at`.
    pub fn stroke_to(&mut self, at: Vec2, pressure: f32) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        let Some(stroke) = self.stroke.as_mut() else { return };
        let dabs = stroke.builder.add(Sample { x: p.x, y: p.y, pressure });
        self.paint_dabs(&dabs);
    }

    fn paint_dabs(&mut self, dabs: &[Dab]) {
        if dabs.is_empty() {
            return;
        }
        let Some(stroke) = self.stroke.as_mut() else { return };
        let rect = stroke.paint.add_dabs(dabs);
        if rect.is_empty() {
            return;
        }
        if let Some(layer) = self.document.layer_mut(stroke.layer) {
            stroke.paint.apply(&mut layer.pixels, rect);
        }
        self.changed();
    }

    /// The stroke ends: it becomes an undo step.
    pub fn stroke_end(&mut self) {
        let Some(mut stroke) = self.stroke.take() else { return };
        let dabs = stroke.builder.finish();
        let before = stroke.before.clone();
        let touched = !stroke.paint.touched().is_empty() || !dabs.is_empty();
        self.stroke = Some(stroke);
        self.paint_dabs(&dabs);
        self.stroke = None;
        if touched && before.document != self.document {
            self.history.record(before);
        }
        self.changed();
    }

    fn end_stroke(&mut self) {
        if self.stroke.is_some() {
            self.stroke_end();
        }
    }

    /// The stroke is called off (a second finger came: a gesture, not a stroke): the document goes
    /// back to how it was before it.
    pub fn cancel_stroke(&mut self) {
        if let Some(stroke) = self.stroke.take() {
            self.restore(stroke.before);
        }
    }

    pub fn stroking(&self) -> bool {
        self.stroke.is_some()
    }

    // ---- drawing ----

    /// What the canvas shows, for the renderer.
    pub fn render_frame(&self) -> Frame<'_> {
        let d = &self.document;
        let paper = d.paper.visible.then_some([d.paper.colour.r, d.paper.colour.g, d.paper.colour.b]);
        let layers = d
            .layers
            .iter()
            .filter(|l| l.visible)
            .map(|l| FrameLayer { id: l.id, pixels: &l.pixels, opacity: l.opacity, tint: None })
            .collect();
        Frame { canvas: d.size(), paper, layers, revision: self.revision }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(200, 100, 72));
        e.set_viewport(Viewport { width: 232.0, height: 132.0, density: 1.0, insets: [0.0; 4] });
        e
    }

    fn line(e: &mut Editor, y: f32) {
        e.stroke_begin(Vec2::new(50.0, y), 1.0);
        e.stroke_to(Vec2::new(150.0, y), 1.0);
        e.stroke_end();
    }

    fn pixel(e: &Editor, x: u32, y: u32) -> [u8; 4] {
        e.document().layer(e.layer()).unwrap().pixels.pixel(x, y)
    }

    #[test]
    fn a_new_editor_fits_the_canvas_with_the_pen_in_hand() {
        let e = editor();
        // 200 x 100 in 232 x 132 less 16 all round: exactly its own size
        assert!((e.zoom() - 1.0).abs() < 1e-4);
        assert_eq!(e.to_screen().apply(Vec2::ZERO), Vec2::new(16.0, 16.0));
        assert_eq!((e.tool(), e.tip().size, e.colour()), (Tool::Pen, 10.0, Rgba::BLACK));
        assert!(!e.can_undo() && !e.can_redo());
    }

    #[test]
    fn the_pen_draws_the_eraser_erases_and_each_stroke_undoes() {
        let mut e = editor();
        line(&mut e, 66.0);
        // screen (100, 66) is canvas (84, 50)
        assert_eq!(pixel(&e, 84, 50), [0, 0, 0, 255]);
        e.set_tool(Tool::Eraser);
        line(&mut e, 66.0);
        assert_eq!(pixel(&e, 84, 50), [0, 0, 0, 0]);
        assert!(e.undo());
        assert_eq!(pixel(&e, 84, 50), [0, 0, 0, 255]);
        assert!(e.undo());
        assert!(e.document().layers[0].pixels.is_clear());
        assert!(!e.undo());
        assert!(e.redo() && e.redo());
        assert_eq!(pixel(&e, 84, 50), [0, 0, 0, 0]);
        assert!(!e.redo());
        // a new stroke drops what could be redone
        e.undo();
        e.set_tool(Tool::Pen);
        line(&mut e, 30.0);
        assert!(!e.can_redo());
    }

    #[test]
    fn a_called_off_stroke_leaves_nothing_and_no_step() {
        let mut e = editor();
        e.stroke_begin(Vec2::new(50.0, 50.0), 1.0);
        e.stroke_to(Vec2::new(90.0, 50.0), 1.0);
        assert!(!e.document().layers[0].pixels.is_clear());
        e.cancel_stroke();
        assert!(e.document().layers[0].pixels.is_clear() && !e.can_undo() && !e.stroking());
    }

    #[test]
    fn erasing_a_clear_layer_is_no_step() {
        let mut e = editor();
        e.set_tool(Tool::Eraser);
        line(&mut e, 50.0);
        assert!(!e.can_undo());
    }

    #[test]
    fn a_hidden_layer_isnt_painted() {
        let mut e = editor();
        let id = e.layer();
        e.document.layer_mut(id).unwrap().visible = false;
        assert!(!e.stroke_begin(Vec2::new(50.0, 50.0), 1.0));
    }

    #[test]
    fn pressure_sets_the_pens_size() {
        let mut e = editor();
        e.set_brush_size(20.0);
        e.stroke_begin(Vec2::new(30.0, 40.0), 1.0);
        e.stroke_end();
        e.stroke_begin(Vec2::new(130.0, 40.0), 0.25);
        e.stroke_end();
        let layer = &e.document().layers[0].pixels;
        let width = |x0: u32| (x0..x0 + 40).filter(|&x| layer.pixel(x, 24)[3] > 127).count();
        // a 20 px dot at full pressure, 5 px at a quarter
        assert!((19..=21).contains(&width(0)), "{}", width(0));
        assert!((4..=6).contains(&width(100)), "{}", width(100));
    }

    #[test]
    fn the_zoom_steps_ends_are_named() {
        assert_eq!((ZOOM_STEPS[0], ZOOM_STEPS[ZOOM_STEPS.len() - 1]), (MIN_ZOOM_STEP, MAX_ZOOM_STEP));
        assert!(ZOOM_STEPS.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn zoom_steps_rotation_and_the_mirror() {
        let mut e = editor();
        e.zoom_in(None);
        assert!((e.zoom() - 1.5).abs() < 1e-4);
        e.zoom_out(None);
        e.zoom_out(None);
        assert!((e.zoom() - 0.667).abs() < 1e-4);
        e.actual_size();
        assert!((e.zoom() - 1.0).abs() < 1e-4);
        for _ in 0..200 {
            e.zoom_in(None);
        }
        assert!((e.zoom() - 32.0).abs() < 1e-3);
        e.fit();
        e.rotate_by(ROTATION_STEP);
        assert!((e.rotation_degrees() - 5.0).abs() < 1e-3);
        // the middle of the screen stays put while turning
        let centre = e.view_centre();
        let under = e.screen_to_canvas(centre).unwrap();
        e.rotate_by(-45.0);
        assert!(e.to_screen().apply(under).distance(centre) < 1e-2);
        e.reset_rotation();
        assert!(e.rotation_degrees().abs() < 1e-3);
        // mirrored, the canvas's left edge shows on the right and the middle stays
        e.fit();
        e.flip_horizontal();
        assert!(e.flipped());
        let left = e.to_screen().apply(Vec2::new(0.0, 0.0));
        assert!((left.x - 216.0).abs() < 1e-3, "{left:?}");
        assert!(e.to_screen().apply(under).distance(centre) < 1e-2);
        // drawing goes where the pen is on the mirrored canvas
        line(&mut e, 66.0);
        assert_eq!(pixel(&e, 115, 50), [0, 0, 0, 255]);
        e.flip_horizontal();
        assert!(!e.flipped());
    }

    #[test]
    fn fit_keeps_the_turn_and_mirror_and_reset_display_clears_them() {
        let mut e = editor();
        e.rotate_by(90.0);
        e.flip_horizontal();
        e.zoom_in(None);
        e.fit();
        assert!((e.rotation_degrees() - 90.0).abs() < 1e-3 && e.flipped());
        // 200 x 100 on its side in 200 x 100 (the screen less the margin): half the size
        assert!((e.zoom() - 0.5).abs() < 1e-4, "{}", e.zoom());
        e.reset_display();
        assert!(e.rotation_degrees().abs() < 1e-3 && !e.flipped());
        assert!((e.zoom() - 1.0).abs() < 1e-4);
        assert_eq!(e.to_screen().apply(Vec2::ZERO), Vec2::new(16.0, 16.0));
    }

    #[test]
    fn a_fitted_view_follows_the_screen_and_a_moved_one_stays() {
        let mut e = editor();
        e.set_viewport(Viewport { width: 432.0, height: 232.0, density: 1.0, insets: [0.0; 4] });
        assert!((e.zoom() - 2.0).abs() < 1e-4);
        e.gesture(Vec2::ZERO, Vec2::new(5.0, 0.0), 1.0, 0.0);
        let moved = e.view();
        e.set_viewport(Viewport { width: 500.0, height: 300.0, density: 1.0, insets: [0.0; 4] });
        assert_eq!(e.view(), moved);
    }

    #[test]
    fn settings_of_each_tool_are_their_own() {
        let mut e = editor();
        e.set_brush_size(55.0);
        e.set_opacity(0.4);
        e.set_tool(Tool::Eraser);
        assert_eq!(e.tip().size, RoundTip::ERASER.size);
        e.set_brush_size(f32::NAN);
        e.set_brush_size(1e9);
        assert_eq!(e.tip().size, craftstudiopaint_engine::brush::MAX_SIZE);
        e.set_tool(Tool::Pen);
        assert_eq!((e.tip().size, e.tip().opacity), (55.0, 0.4));
        e.set_stabilization(500);
        assert_eq!(e.tip().stabilization, 100);
        e.set_anti_aliasing(AntiAliasing::None);
        assert_eq!(e.tip().anti_aliasing, AntiAliasing::None);
    }

    #[test]
    fn the_frame_shows_the_visible_layers_over_the_paper() {
        let mut e = editor();
        let f = e.render_frame();
        assert_eq!((f.canvas, f.paper, f.layers.len()), ((200, 100), Some([1.0, 1.0, 1.0]), 1));
        let id = e.layer();
        e.document.layer_mut(id).unwrap().visible = false;
        e.document.paper.visible = false;
        let f = e.render_frame();
        assert_eq!((f.paper, f.layers.len()), (None, 0));
    }
}
