//! The editor's tools that lay no strokes: drawing selections (rectangle, ellipse, lasso,
//! polyline; added to, taken from or kept where they overlap the last), the Select menu's
//! commands and the selection launcher's (deselect, invert, grow, shrink, delete inside or outside,
//! fill, cut or copy to a new layer, a new tone in its shape), the fill tool, the gradient tool
//! and typing text on the canvas. Every change is an undo step.

use std::sync::Arc;

use craftstudiopaint_engine::area::{Cover, Fence};
use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::compose::{ByTile, Coarse, Composite, Seen};
use craftstudiopaint_engine::document::{Document, Layer, LayerBlend, LayerId, LayerKind};
use craftstudiopaint_engine::fills::Gradient;
use craftstudiopaint_engine::flood;
use craftstudiopaint_engine::geom::{IRect, Vec2};
use craftstudiopaint_engine::optools::{
    self, FillKind, FillTool, GradientForm, GradientTool, Laying, OpSettings, Refer, ReferExclude, SelectShape,
    SelectTool, TextColour, TextTool,
};
use craftstudiopaint_engine::raster::{Raster, TILE};
use craftstudiopaint_engine::selection::{BorderPlace, SelectMode, Selection, ellipse_points};
use craftstudiopaint_engine::subtool::{AntiAliasing, AntiOverflow, BlendMode};
use craftstudiopaint_engine::text::TextBox;

use super::acting::Act;
use super::previewing::Seen as OnScreen;
use super::{Editor, Snapshot};

/// Edit › Outline Selection's values, kept from one use to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    /// The line's width, pixels.
    pub width: f32,
    pub place: BorderPlace,
    /// Round corners (else square).
    pub round: bool,
    /// Anti-aliasing.
    pub smooth: bool,
    /// The canvas's edge counts as an edge of the selection.
    pub at_edge: bool,
}

/// What the dialog first shows: a line 10 px wide, the second border type (on the border), round
/// corners, no anti-aliasing, the canvas's edge drawn.
impl Default for Outline {
    fn default() -> Outline {
        Outline { width: 10.0, place: BorderPlace::Centre, round: true, smooth: false, at_edge: true }
    }
}

/// What a selection layer's selected area shows as: its layer colour, green (read: #008000).
pub const SELECTION_LAYER_COLOUR: Rgba = Rgba::new(0.0, 128.0 / 255.0, 0.0, 1.0);

/// A new selection layer's opacity from the preference `percent` (read: kept in 256ths, the
/// percent times 256 over 100 cut to a whole number; 50 % at first).
pub fn selection_layer_opacity(percent: u32) -> f32 {
    (percent.min(100) * 256 / 100) as f32 / 256.0
}

/// The reference layers' lines a stroke stopped at (see [`Editor::fence_for`]): what they were read from and
/// how, and what was worked out of them.
pub(super) struct Fenced {
    pub(super) seen: Seen,
    pub(super) with: AntiOverflow,
    pub(super) fence: Arc<Fence>,
}

/// A selection with its border and bounds worked out once.
#[derive(Clone, Debug, PartialEq)]
pub struct Selected {
    pub selection: Selection,
    /// The border's segments, canvas pixels (x0, y0, x1, y1), each with the step into the selected
    /// side (nx, ny).
    pub outline: Arc<Vec<[f32; 6]>>,
    pub bounds: IRect,
}

impl Selected {
    /// None when nothing is selected.
    pub(super) fn new(selection: Selection) -> Option<Selected> {
        let bounds = selection.bounds();
        if bounds.is_empty() {
            return None;
        }
        let outline = Arc::new(selection.border());
        Some(Selected { selection, outline, bounds })
    }

    /// Whether it belongs to a canvas of `size`.
    pub(super) fn fits(&self, size: (u32, u32)) -> bool {
        self.selection.size() == size
    }
}

/// A selection, polyline or gradient being drawn (canvas pixels).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Job {
    Shape {
        shape: SelectShape,
        mode: SelectMode,
        from: Vec2,
        to: Vec2,
        points: Vec<Vec2>,
    },
    /// A polyline's corners, or a lasso taking several presses (`freehand`: drags add their
    /// path too); each point's snap onto a vector line kept (the magnetic lasso: the line and the
    /// place on its path).
    Polyline {
        mode: SelectMode,
        points: Vec<Vec2>,
        last: f64,
        freehand: bool,
        snaps: Vec<Option<(usize, usize)>>,
    },
    Gradient {
        from: Vec2,
        to: Vec2,
        shown: Option<Shown>,
    },
    /// An ellipse gradient whose size the drag set, turned round `centre` by the pointer until a
    /// press without a drag lays it: its radii along the canvas's width and height before the
    /// turn, the pointer's direction at the drag's end (radians), the turn, and a press's point.
    GradientTurn {
        centre: Vec2,
        radii: (f32, f32),
        base: f32,
        angle: f32,
        press: Option<Vec2>,
        shown: Option<Shown>,
    },
    /// The lasso fill's shape being drawn, or Enclose and fill's lasso, or the Leftover pen's
    /// stroke (`closed`: which of those two).
    LassoFill {
        points: Vec<Vec2>,
        closed: Option<FillTool>,
    },
    /// A text box being dragged out (canvas pixels).
    TextBox {
        from: Vec2,
        to: Vec2,
    },
    /// Characters of the text being typed selected by a drag from the place `anchor`.
    TextSelect {
        anchor: usize,
    },
}

/// What a gradient being dragged shows on the canvas until it is laid, a draft for the part of the canvas
/// seen: the raster layer it paints with that layer's pixels before it, or the gradient layer made to show it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Shown {
    Painted(LayerId, Raster, OnScreen),
    Layer(LayerId, OnScreen),
}

/// A drag shorter than this (screen units) makes a text where it was pressed, not a box.
const TEXT_BOX_DRAG: f32 = 4.0;

/// A text being typed: its layer and the editor before it was made.
#[derive(Clone, Debug)]
pub(super) struct TextEdit {
    layer: LayerId,
    before: Snapshot,
    /// The characters selected in the typing field (from, to; equal: just the caret).
    selection: (usize, usize),
    /// The turn the text had when its turning handle was taken (radians).
    turn_from: f32,
    /// A text typed into a balloon stays centred on this point (the balloon's middle) as it
    /// grows (measured).
    anchor: Option<Vec2>,
}

/// What a job in hand shows over the canvas: its outline (canvas pixels), closed or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    pub points: Vec<Vec2>,
    pub closed: bool,
    /// Drawn as a plain line of this colour (a lasso taking several presses: measured 2 px
    /// `#00CCFF`; a selection rectangle dragged out: 1 px `#555555`) rather than dashed.
    pub solid: Option<u32>,
}

impl Overlay {
    /// The plain line's width, screen pixels.
    pub fn line_width(&self) -> f32 {
        if self.solid == Some(LASSO_LINE) { 2.0 } else { 1.0 }
    }
}

/// A selection rectangle being dragged out: its line (measured: 1 px, `#555555` over white paper,
/// no dashes until the pointer lets go).
pub const DRAG_LINE: u32 = 0x555555;

/// A lasso taking several presses: its live line (measured 2 px `#00CCFF`).
pub const LASSO_LINE: u32 = 0x00CCFF;

/// How near (interface units) a polyline's press must come to its first corner to close it, and
/// how soon a second press must follow to close it there.
const CLOSE_REACH: f32 = 8.0;
const DOUBLE_PRESS: f64 = 0.4;

impl Editor {
    /// Shift and Alt held now (from the app's keys).
    pub fn set_held(&mut self, shift: bool, alt: bool) {
        self.held = (shift, alt);
    }

    /// Whether the presses from now on are a finger's (else a pen's or a mouse's).
    pub fn set_finger(&mut self, on: bool) {
        self.finger = on;
    }

    /// Whether strokes are stabilized as on a tablet (from the start on Android and iPad) or as at
    /// a desk.
    pub fn set_on_tablet(&mut self, on: bool) {
        self.on_tablet = on;
    }

    /// Whether the presses from now on have no pressure of their own (a finger's, a mouse's).
    pub fn set_unpressed(&mut self, on: bool) {
        self.unpressed = on;
    }

    /// How large the handles of boxes, lines and rulers are drawn and taken (Preferences › Tools ›
    /// Handle size), beside the middle size.
    pub fn handle_scale(&self) -> f32 {
        self.prefs.more.handle_scale()
    }

    /// How far (screen pixels) a press may land from a line, a point or a handle and still take it.
    pub(super) fn handle_reach(&self) -> f32 {
        super::object::OBJECT_REACH * self.handle_scale() * self.viewport.density.max(0.1)
    }

    /// The selection, if anything is selected.
    pub fn selection(&self) -> Option<&Selected> {
        self.selection.as_ref()
    }

    /// Whether there was a selection to bring back.
    pub fn can_reselect(&self) -> bool {
        self.last_selection.is_some() && self.selection.is_none()
    }

    /// The pointer hovers at screen point `at` (none: it left): a polyline's next side follows it.
    /// True when what shows changed.
    /// The canvas pixel under the pointer (none off the canvas or with no pointer over it).
    pub fn pointer_pixel(&self) -> Option<(u32, u32)> {
        let p = self.hover?;
        let (w, h) = self.canvas_size();
        let (x, y) = (p.x.floor(), p.y.floor());
        (x >= 0.0 && y >= 0.0 && x < w as f32 && y < h as f32).then_some((x as u32, y as u32))
    }

    pub fn hover_at(&mut self, at: Option<Vec2>) -> bool {
        let p = at.and_then(|a| self.screen_to_canvas(a));
        if self.hover == p {
            return false;
        }
        self.hover = p;
        self.point_hover_moved();
        self.ruler_hover(p);
        // a polyline (or a frame or ruler made press by press) runs on to the pointer
        if matches!(self.job, Some(Job::Polyline { .. })) || self.frame_making() || self.comic_making() {
            self.mark_changed();
            return true;
        }
        // an ellipse gradient turns with the pointer
        if let Some(p) = p
            && matches!(self.job, Some(Job::GradientTurn { .. }))
        {
            self.gradient_turn_to(p);
            self.gradient_follows();
            self.mark_changed();
            return true;
        }
        false
    }

    /// An ellipse gradient waiting for its press turned by the pointer at canvas point `p`: by how
    /// far `p` has gone round its centre from where the drag ended, by the tool's angle step when
    /// it snaps.
    fn gradient_turn_to(&mut self, p: Vec2) {
        let snap = match self.tools.op() {
            Some(OpSettings::Gradient(g)) if g.snap && g.snap_step > 0.0 => Some(g.snap_step.to_radians()),
            _ => None,
        };
        if let Some(Job::GradientTurn { centre, base, angle, .. }) = self.job.as_mut() {
            let d = p - *centre;
            if d.length() < 1e-3 {
                return;
            }
            let a = d.y.atan2(d.x) - *base;
            *angle = snap.map_or(a, |step| (a / step).round() * step);
        }
    }

    /// The job in hand's outline, to show over the canvas.
    pub fn job_overlay(&self) -> Option<Overlay> {
        match self.job.as_ref()? {
            Job::Shape { shape, from, to, points, .. } => match shape {
                SelectShape::Rectangle => {
                    let (from, to) = self.shape_span(*from, *to);
                    Some(Overlay { points: corners(from, to), closed: true, solid: Some(DRAG_LINE) })
                }
                SelectShape::Ellipse => {
                    let (from, to) = self.shape_span(*from, *to);
                    Some(Overlay { points: ellipse_points(from, to), closed: true, solid: None })
                }
                _ => Some(Overlay { points: points.clone(), closed: false, solid: None }),
            },
            Job::Polyline { points, freehand, .. } => {
                let mut p = points.clone();
                p.extend(self.hover);
                Some(Overlay { points: p, closed: false, solid: freehand.then_some(LASSO_LINE) })
            }
            Job::Gradient { from, to, .. } => Some(Overlay { points: vec![*from, *to], closed: false, solid: None }),
            Job::GradientTurn { centre, radii, angle, .. } => {
                let (c, s) = (angle.cos(), angle.sin());
                let points = (0..64)
                    .map(|i| {
                        let a = i as f32 / 64.0 * std::f32::consts::TAU;
                        let (x, y) = (radii.0 * a.cos(), radii.1 * a.sin());
                        Vec2::new(centre.x + x * c - y * s, centre.y + x * s + y * c)
                    })
                    .collect();
                Some(Overlay { points, closed: true, solid: None })
            }
            Job::LassoFill { points, .. } => Some(Overlay { points: points.clone(), closed: false, solid: None }),
            Job::TextBox { from, to } => Some(Overlay { points: corners(*from, *to), closed: true, solid: None }),
            Job::TextSelect { .. } => None,
        }
    }

    /// A change to what is selected, as an undo step (nothing selected when `new` is empty).
    fn change_selection(&mut self, new: Option<Selection>) -> bool {
        let new = new.and_then(Selected::new);
        if new == self.selection {
            return false;
        }
        self.end_work();
        let before = self.snapshot();
        if self.selection.is_some() {
            self.last_selection.clone_from(&self.selection);
        }
        self.selection = new;
        let name = self.take_step_name();
        self.history.record(before, name);
        self.changed();
        true
    }

    fn canvas_selection(&self, f: impl FnOnce(u32, u32) -> Selection) -> Selection {
        let (w, h) = self.canvas_size();
        f(w, h)
    }

    /// Layer › Selection from Layer: the chosen layer's opaque parts selected (`mode`: anew,
    /// added, taken away, or where they overlap the selection; measured list).
    pub fn selection_from_layer(&mut self, mode: SelectMode) -> bool {
        let (w, h) = self.canvas_size();
        let dpi = self.document.dpi;
        let Some(l) = self.document.layer(self.layer).filter(|l| !l.is_folder()) else { return false };
        // (a layer its keyframes move: where it shows)
        let moved = self.document.shown_map(l.id).map(|m| craftstudiopaint_engine::compose::layer_through(l, m));
        let picture = craftstudiopaint_engine::compose::layer_picture(moved.as_ref().unwrap_or(l), w, h, dpi);
        let from = Selection::from_picture(&picture);
        let new = match (&self.selection, mode) {
            (Some(now), SelectMode::Add | SelectMode::Remove | SelectMode::Intersect) => {
                now.selection.combine(&from, mode)
            }
            (None, SelectMode::Add) | (_, SelectMode::New) => from,
            (None, _) => return false,
        };
        self.name_step(match mode {
            SelectMode::New => "Create Selection",
            SelectMode::Add => "Add Selection",
            SelectMode::Remove => "Delete Selection",
            SelectMode::Intersect => "Select Overlapping Area",
        });
        self.change_selection(Some(new))
    }

    pub fn select_all(&mut self) -> bool {
        self.name_step("Select All");
        let all = self.canvas_selection(Selection::all);
        self.change_selection(Some(all))
    }

    pub fn deselect(&mut self) -> bool {
        self.name_step("Deselect");
        self.change_selection(None)
    }

    /// The selection last let go, back.
    pub fn reselect(&mut self) -> bool {
        self.name_step("Reselect");
        match self.last_selection.clone() {
            Some(s) if self.selection.is_none() && s.fits(self.canvas_size()) => {
                self.change_selection(Some(s.selection))
            }
            _ => false,
        }
    }

    pub fn invert_selection(&mut self) -> bool {
        self.name_step("Invert selected area");
        let new = match &self.selection {
            Some(s) => s.selection.inverted(),
            None => self.canvas_selection(Selection::all),
        };
        self.change_selection(Some(new))
    }

    /// The canvas cut to the selection's bounds (the launcher's crop): one undo step; nothing
    /// is selected after.
    pub fn crop_to_selection(&mut self) -> bool {
        let Some(sel) = self.selection.as_ref() else { return false };
        let b = sel.bounds;
        if b.is_empty() || (b.x0, b.y0, b.x1, b.y1) == (0, 0, self.document.width as i32, self.document.height as i32) {
            return false;
        }
        self.end_work();
        self.name_step("Crop");
        let before = self.snapshot();
        let doc = self.document.cropped(b);
        self.composite = Composite::new(doc.width, doc.height);
        self.document = doc;
        self.selection = None;
        self.last_selection = None;
        self.quick_mask = None;
        if self.chosen_gone() {
            self.layer = self.document.layers.last().map_or(0, |l| l.id);
        }
        self.record(before);
        self.fit();
        true
    }

    /// Whether Quick Mask is on.
    pub fn quick_mask_on(&self) -> bool {
        self.quick_mask.is_some()
    }

    /// The Quick Mask's layer while Quick Mask is on.
    pub fn quick_mask_layer(&self) -> Option<LayerId> {
        self.quick_mask.map(|(id, _)| id)
    }

    /// Quick Mask on: the selection becomes a selection layer of its own ("Quick Mask", at the
    /// selection layers' opacity (read: made as one), 50 % at first, its layer colour red: the
    /// selected area shows red), chosen to paint more of it or erase some, and
    /// nothing is selected meanwhile; off: the layer's pixels become the selection again and the
    /// layer goes (measured). Each an undo step.
    pub fn toggle_quick_mask(&mut self) -> bool {
        self.end_work();
        let before = self.snapshot();
        self.name_step("Quick Mask");
        let (w, h) = self.canvas_size();
        match self.quick_mask.take() {
            None => {
                let sel = self.selection.take();
                let prev = self.layer;
                let opacity = selection_layer_opacity(self.prefs.selection_opacity);
                let id = self.document.add_above(Some(self.layer), LayerKind::Raster);
                if let Some(l) = self.document.layer_mut(id) {
                    l.name = "Quick Mask".to_owned();
                    l.selection = true;
                    l.opacity = opacity;
                    l.colour.on = true;
                    l.colour.main = Rgba::new(1.0, 0.0, 0.0, 1.0);
                    if let Some(s) = sel.as_ref() {
                        for y in 0..h {
                            for x in 0..w {
                                let a = s.selection.at(x as i32, y as i32);
                                if a > 0 {
                                    l.pixels.set_pixel(x, y, [0, 0, 0, a]);
                                }
                            }
                        }
                    }
                    l.pixels.drop_clear_tiles();
                }
                if sel.is_some() {
                    self.last_selection = sel;
                }
                self.layer = id;
                self.on_mask = false;
                self.quick_mask = Some((id, prev));
            }
            Some((id, prev)) => {
                let cover: Vec<u8> = match self.document.layer(id) {
                    Some(l) => {
                        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| l.pixels.pixel(x, y)[3]).collect()
                    }
                    None => vec![0; w as usize * h as usize],
                };
                self.document.remove(id);
                self.selection = Selection::from_cover(w, h, cover).and_then(Selected::new);
                if self.document.layer(prev).is_some() || (prev == 0 && self.document.paper.present) {
                    // back to the layer (or the paper) chosen before
                    self.layer = prev;
                } else if self.document.layer(self.layer).is_none() {
                    self.layer = self.document.layers.last().map_or(0, |l| l.id);
                }
                self.on_mask = false;
            }
        }
        self.record(before);
        true
    }

    /// The Quick Mask's layer `id` turned into an ordinary selection layer in place (read: Delete
    /// Layer, Change Layer Name, Lock Layer and Lock transparent pixels do so before acting on it):
    /// Quick Mask ends, nothing becomes selected, the layer takes the selection layers' colour and
    /// the next free "Selection n" name (GUESS: New Selection Layer's). Nothing for another layer.
    pub(crate) fn quick_mask_to_selection_layer(&mut self, id: LayerId) {
        if self.quick_mask.is_none_or(|(q, _)| q != id) {
            return;
        }
        self.quick_mask = None;
        let name = self.next_selection_name();
        if let Some(l) = self.document.layer_mut(id) {
            l.selection = true;
            l.colour.on = true;
            l.colour.main = SELECTION_LAYER_COLOUR;
            l.name = name;
        }
    }

    /// The first "Selection n" no layer is called (read: New Selection Layer's names).
    fn next_selection_name(&self) -> String {
        let mut names = Vec::new();
        let mut walk = self.document.layers.iter().collect::<Vec<_>>();
        while let Some(l) = walk.pop() {
            names.push(l.name.clone());
            walk.extend(l.children.iter());
        }
        let n = (1..).find(|n| !names.contains(&format!("Selection {n}"))).unwrap_or(1);
        format!("Selection {n}")
    }

    /// Whether the chosen layer is a selection layer.
    pub fn on_selection_layer(&self) -> bool {
        self.document.layer(self.layer).is_some_and(|l| l.selection)
    }

    /// Select › Convert to Selection Layer: the selection kept as a layer of its own above the
    /// chosen one in its folder (read: never inside a frame border folder, stepping out of them; a
    /// chosen open folder takes it inside, at its top), named "Selection n" (the first number
    /// free), its selected area shown in [`SELECTION_LAYER_COLOUR`] at the preferences' selection
    /// layer opacity, chosen; the selection stays. One step.
    pub fn to_selection_layer(&mut self) -> bool {
        self.end_work();
        let Some(sel) = self.selection.clone() else { return false };
        self.name_step("Convert to Selection Layer");
        let (w, h) = self.canvas_size();
        let name = self.next_selection_name();
        let opacity = selection_layer_opacity(self.prefs.selection_opacity);
        self.add_with(
            |e| {
                let d = &e.document;
                let frame = |id: &LayerId| d.layer(*id).is_some_and(|f| f.frame.is_some());
                let mut at = e.layer;
                while let Some(folder) = d.place(at).and_then(|p| p.parent).filter(frame) {
                    at = folder;
                }
                // an open folder whose folders are open too (shown open in the palette)
                let mut open = d.layer(at).is_some_and(|l| l.is_folder() && l.open && l.frame.is_none());
                let mut up = d.place(at).and_then(|p| p.parent);
                while let Some(f) = up {
                    open &= d.layer(f).is_some_and(|l| l.open);
                    up = d.place(f).and_then(|p| p.parent);
                }
                let id = e.document.add_above(Some(at), LayerKind::Raster);
                if open {
                    e.document.move_to(id, at, craftstudiopaint_engine::document::Drop::Into);
                }
                if let Some(l) = e.document.layer_mut(id) {
                    l.name = name;
                    l.selection = true;
                    l.opacity = opacity;
                    l.colour.on = true;
                    l.colour.main = SELECTION_LAYER_COLOUR;
                    for y in 0..h {
                        for x in 0..w {
                            let a = sel.selection.at(x as i32, y as i32);
                            if a > 0 {
                                l.pixels.set_pixel(x, y, [0, 0, 0, a]);
                            }
                        }
                    }
                    l.pixels.drop_clear_tiles();
                }
                id
            },
            false,
        );
        true
    }

    /// The selection layers Select › Convert Selection Layer to Selection takes (read): those picked
    /// in the layer palette (the chosen layer and the others picked with it), else every one shown
    /// (it and its folders shown); never the Quick Mask.
    fn stock_layers(&self) -> Vec<LayerId> {
        let quick = self.quick_mask.map(|(id, _)| id);
        let stock = |id: LayerId| Some(id) != quick && self.document.layer(id).is_some_and(|l| l.selection);
        let picked: Vec<LayerId> = self.selected_layers().into_iter().filter(|id| stock(*id)).collect();
        if !picked.is_empty() {
            return picked;
        }
        let mut shown = Vec::new();
        let mut walk: Vec<&Layer> = self.document.layers.iter().filter(|l| l.visible).collect();
        while let Some(l) = walk.pop() {
            if stock(l.id) {
                shown.push(l.id);
            }
            walk.extend(l.children.iter().filter(|c| c.visible));
        }
        shown
    }

    /// Whether Select › Convert Selection Layer to Selection can be used: a selection layer is
    /// picked or shown (read).
    pub fn can_selection_layer_to_selection(&self) -> bool {
        !self.stock_layers().is_empty()
    }

    /// Select › Convert Selection Layer to Selection: the area of the selection layers it takes
    /// ([`Self::stock_layers`]; several make one area: GUESS their pixels' greatest opacity) becomes
    /// the selection, the one there before replaced (read); the layers stay. One step.
    pub fn selection_layer_to_selection(&mut self) -> bool {
        let ids = self.stock_layers();
        if ids.is_empty() {
            return false;
        }
        let (w, h) = self.canvas_size();
        let mut cover = vec![0u8; w as usize * h as usize];
        for l in ids.iter().filter_map(|id| self.document.layer(*id)) {
            let at = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
            for (c, (x, y)) in cover.iter_mut().zip(at) {
                *c = (*c).max(l.pixels.pixel(x, y)[3]);
            }
        }
        self.name_step("Convert Selection Layer to Selection");
        self.change_selection(Selection::from_cover(w, h, cover))
    }

    /// Whether Select Overlapping Vectors and Select Vectors Within Area can be used: something is
    /// selected and the chosen layer is a vector layer.
    pub fn can_select_vectors(&self) -> bool {
        self.selection.is_some() && self.document.layer(self.layer).is_some_and(|l| l.kind == LayerKind::Vector)
    }

    /// Select › Select Overlapping Vectors (a line with any point of its path on a selected
    /// pixel) or Select Vectors Within Area (`whole`: every point of it on one): the chosen vector
    /// layer's lines picked as the object tool picks them (read: by the path, its points and about
    /// one more a pixel along each piece, never the drawn width; a pixel at least half selected
    /// counts). The selection stays (no call letting it go was read). True when a line was picked.
    pub fn select_vectors(&mut self, whole: bool) -> bool {
        if !self.can_select_vectors() {
            return false;
        }
        let Some(sel) = self.selection.clone() else { return false };
        let layer = self.layer;
        let Some(l) = self.document.layer(layer) else { return false };
        let on = |p: Vec2| sel.selection.at(p.x.floor() as i32, p.y.floor() as i32) >= 128;
        let lines: Vec<usize> = l
            .strokes
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                let pts = path_samples(&s.path);
                !pts.is_empty() && if whole { pts.iter().all(|p| on(*p)) } else { pts.iter().any(|p| on(*p)) }
            })
            .map(|(i, _)| i)
            .collect();
        if lines.is_empty() {
            return false;
        }
        self.picked = Some(super::layering::Picked { layer, lines, point: None });
        self.mark_changed();
        true
    }

    /// The selection grown by `px` pixels, its corners square or `round`.
    pub fn expand_selection(&mut self, px: f32, round: bool) -> bool {
        self.name_step("Expand selected area");
        let Some(s) = &self.selection else { return false };
        let new = s.selection.grown(px, round);
        self.change_selection(Some(new))
    }

    /// Select › Blur border: the selection's edge softened `px` pixels across (fractional; under
    /// one nothing changes). One step.
    pub fn blur_selection(&mut self, px: f32) -> bool {
        self.name_step("Blur border");
        let Some(s) = &self.selection else { return false };
        let new = s.selection.blurred(px);
        self.change_selection(Some(new))
    }

    /// The selection shrunk by `px` pixels; the canvas's edge shrinks it too when `at_edge`.
    pub fn shrink_selection(&mut self, px: f32, round: bool, at_edge: bool) -> bool {
        self.name_step("Shrink selected area");
        let Some(s) = &self.selection else { return false };
        let new = s.selection.shrunk(px, round, at_edge);
        self.change_selection(Some(new))
    }

    /// The selection tool's mode with the held keys: Shift adds, Alt takes away, both keep the
    /// overlap.
    fn held_mode(&self, mode: SelectMode) -> SelectMode {
        match self.held {
            (true, true) => SelectMode::Intersect,
            (true, false) => SelectMode::Add,
            (false, true) => SelectMode::Remove,
            _ => mode,
        }
    }

    /// The far corner of a rectangle or ellipse dragged from `from` to `to`: square with Shift
    /// held, else at the tool's fixed ratio when it keeps one.
    fn constrained(&self, from: Vec2, to: Vec2) -> Vec2 {
        let ratio = match self.tools.op() {
            Some(OpSettings::Select(s)) if s.fixed_aspect => Some(s.aspect),
            _ => None,
        };
        let ratio = if self.held.0 { Some((1.0, 1.0)) } else { ratio };
        let Some((rw, rh)) = ratio.filter(|(w, h)| *w > 0.0 && *h > 0.0) else { return to };
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let k = (dx.abs() / rw).max(dy.abs() / rh);
        Vec2::new(from.x + k * rw * dx.signum(), from.y + k * rh * dy.signum())
    }

    /// The two corners of a rectangle or ellipse dragged from `from` to `to`: from the press, or
    /// round it as the middle when the sub tool starts from the center.
    fn shape_span(&self, from: Vec2, to: Vec2) -> (Vec2, Vec2) {
        let to = self.constrained(from, to);
        match self.tools.op() {
            Some(OpSettings::Select(s)) if s.start_centre => (from * 2.0 - to, to),
            _ => (from, to),
        }
    }

    /// A tool that lays no strokes is pressed at screen point `at`: true when it goes on with the
    /// pointer (a selection, polyline or gradient being drawn).
    pub(super) fn op_begin(&mut self, at: Vec2, time: f64) -> bool {
        // what the tool makes takes the tool's name
        self.step_name = None;
        let Some(p) = self.screen_to_canvas(at) else { return false };
        let Some(op) = self.tools.op().cloned() else { return false };
        // a waiting ellipse gradient: a drag turns it on, a press lays it
        if let Some(Job::GradientTurn { press, .. }) = self.job.as_mut() {
            *press = Some(p);
            self.hover = Some(p);
            self.gradient_turn_to(p);
            self.mark_changed();
            return true;
        }
        match op {
            OpSettings::Select(s) => self.select_press(&s, at, p, time),
            OpSettings::Fill(f) if f.kind == FillKind::Press => {
                self.fill_at(p, &f);
                false
            }
            OpSettings::Fill(f) if f.kind == FillKind::Select => {
                self.auto_select_at(p, &f);
                false
            }
            OpSettings::Fill(f) if f.kind == FillKind::Freeform => {
                self.freeform_at(p, &f);
                false
            }
            OpSettings::Fill(f) => {
                self.job = Some(Job::LassoFill { points: vec![p], closed: Some(f) });
                self.mark_changed();
                true
            }
            OpSettings::Gradient(_) => {
                self.job = Some(Job::Gradient { from: p, to: p, shown: None });
                self.mark_changed();
                true
            }
            OpSettings::LassoFill(_) => {
                self.job = Some(Job::LassoFill { points: vec![p], closed: None });
                self.mark_changed();
                true
            }
            OpSettings::Text(_) => {
                // a press on the text being typed: the caret there, a drag selects characters
                // (measured)
                let dpi = self.document.dpi;
                let on_text =
                    self.editing_text_box().filter(|t| t.contains(p.x, p.y, dpi)).map(|t| t.index_at(p.x, p.y, dpi));
                if let Some(i) = on_text {
                    self.select_text_from_canvas(i, i);
                    self.job = Some(Job::TextSelect { anchor: i });
                    return true;
                }
                if self.text_edit.is_some() {
                    self.text_commit();
                    return false;
                }
                // a press on a text: typed in again (measured); a balloon layer's other text is
                // brought forward first
                if let Some(id) = self.text_at(p) {
                    self.text_again(id);
                    return false;
                }
                if let Some((id, k)) = self.balloon_text_at(p) {
                    self.bring_balloon_text(id, k);
                    self.text_again(id);
                    return false;
                }
                // else a text where it was pressed, or a box dragged out (measured)
                self.job = Some(Job::TextBox { from: p, to: p });
                self.mark_changed();
                true
            }
        }
    }

    fn select_press(&mut self, s: &SelectTool, at: Vec2, p: Vec2, time: f64) -> bool {
        let mode = self.held_mode(s.mode);
        // a lasso taking several presses goes as a polyline whose drags add their path
        let multi = s.shape == SelectShape::Lasso && s.lasso_multi;
        if s.shape != SelectShape::Polyline && !multi {
            self.job = Some(Job::Shape { shape: s.shape, mode, from: p, to: p, points: vec![p] });
            self.mark_changed();
            return true;
        }
        let (first_reach, last_reach) = (self.first_reach(CLOSE_REACH), self.last_reach(CLOSE_REACH));
        let m = self.to_screen();
        let close = match &self.job {
            Some(Job::Polyline { points, last, .. }) => {
                let near_first = points.first().is_some_and(|f| m.apply(*f).distance(at) <= first_reach);
                let double = time - *last <= DOUBLE_PRESS
                    && points.last().is_some_and(|l| m.apply(*l).distance(at) <= last_reach);
                points.len() >= 3 && (near_first || double)
            }
            _ => false,
        };
        if close {
            self.polyline_done();
            return false;
        }
        // the magnetic lasso's press: onto the nearest vector line's path within reach; between
        // two presses on the same line, along it (measured)
        let magnet = multi && s.magnetic && s.magnet_vectors;
        let snap = if magnet { self.magnet(p) } else { None };
        let p = snap.map_or(p, |(_, _, q)| q);
        let snap = snap.map(|(line, i, _)| (line, i));
        let prev = match &self.job {
            Some(Job::Polyline { snaps, .. }) => snaps.last().copied().flatten(),
            _ => None,
        };
        let along = match (snap, prev) {
            (Some((line, i)), Some((pl, pi))) if line == pl => self.magnet_path(line, pi, i),
            _ => Vec::new(),
        };
        match self.job.as_mut() {
            Some(Job::Polyline { points, last, snaps, .. }) => {
                for q in along {
                    points.push(q);
                    snaps.push(None);
                }
                points.push(p);
                snaps.push(snap);
                *last = time;
            }
            _ => {
                self.job = Some(Job::Polyline { mode, points: vec![p], last: time, freehand: multi, snaps: vec![snap] })
            }
        }
        self.hover = Some(p);
        self.mark_changed();
        true
    }

    /// The pointer moves on to screen point `at` while pressed.
    pub(super) fn op_to(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        match self.job.as_mut() {
            Some(Job::Shape { to, points, .. }) => {
                *to = p;
                if points.last().is_none_or(|l| l.distance(p) >= 0.5) {
                    points.push(p);
                }
            }
            Some(Job::Gradient { to, .. }) => {
                *to = p;
                self.gradient_follows();
            }
            Some(Job::TextBox { to, .. }) => *to = p,
            Some(Job::GradientTurn { .. }) => {
                self.gradient_turn_to(p);
                self.hover = Some(p);
                self.gradient_follows();
            }
            Some(Job::LassoFill { points, .. }) => {
                if points.last().is_none_or(|l| l.distance(p) >= 0.5) {
                    points.push(p);
                }
            }
            // a lasso taking several presses: a drag adds its path
            Some(Job::Polyline { points, freehand: true, snaps, .. }) => {
                if points.last().is_none_or(|l| l.distance(p) >= 0.5) {
                    points.push(p);
                    snaps.push(None);
                }
                self.hover = Some(p);
            }
            Some(Job::Polyline { .. }) => self.hover = Some(p),
            Some(Job::TextSelect { anchor }) => {
                let anchor = *anchor;
                let dpi = self.document.dpi;
                if let Some(i) = self.editing_text_box().map(|t| t.index_at(p.x, p.y, dpi)) {
                    self.select_text_from_canvas(anchor, i);
                }
            }
            None => return,
        }
        self.mark_changed();
    }

    /// The pointer lifts: a shape becomes the selection, a gradient is laid; a polyline waits for
    /// its next corner.
    pub(super) fn op_end(&mut self) {
        self.step_name = None;
        let Some(job) = self.job.take() else { return };
        match job {
            Job::Shape { shape, mode, from, to, points } => {
                let smooth = match self.tools.op() {
                    Some(OpSettings::Select(s)) => s.anti_aliasing != AntiAliasing::None,
                    _ => true,
                };
                let (from, to) = match shape {
                    SelectShape::Rectangle | SelectShape::Ellipse => self.shape_span(from, to),
                    _ => (from, to),
                };
                let (w, h) = self.canvas_size();
                let shape_sel = match shape {
                    SelectShape::Rectangle if (to.x - from.x).abs() >= 1.0 && (to.y - from.y).abs() >= 1.0 => {
                        Some(Selection::rectangle(w, h, from, to, smooth))
                    }
                    SelectShape::Ellipse if (to.x - from.x).abs() >= 1.0 && (to.y - from.y).abs() >= 1.0 => {
                        Some(Selection::ellipse(w, h, from, to, smooth))
                    }
                    SelectShape::Lasso if points.len() >= 3 => Some(Selection::polygon(w, h, &points, smooth)),
                    SelectShape::Shrink if points.len() >= 3 => self.shrunk_to_drawing(&points),
                    SelectShape::Pen if !points.is_empty() => {
                        let s = self.tools.settings();
                        let steady = steadied(&points, usize::from(s.correction.stabilization));
                        Some(Selection::pen(w, h, &steady, s.size_px(), smooth, s.tip.hardness, s.tip.flow))
                    }
                    _ => None,
                };
                match shape_sel {
                    Some(sel) => {
                        self.apply_shape(sel, mode);
                    }
                    // a press without a drag lets the selection go
                    None if mode == SelectMode::New => {
                        self.deselect();
                    }
                    None => {}
                }
                self.mark_changed();
            }
            Job::Polyline { .. } => self.job = Some(job),
            // an ellipse's drag sets its two radii; the pointer then turns it until a press
            Job::Gradient { from, to, shown } if matches!(self.tools.op(), Some(OpSettings::Gradient(g)) if g.form == GradientForm::Ellipse) =>
            {
                if from.distance(to) >= 1.0 {
                    let d = to - from;
                    self.job = Some(Job::GradientTurn {
                        centre: from,
                        radii: (d.x.abs(), d.y.abs()),
                        base: d.y.atan2(d.x),
                        angle: 0.0,
                        press: None,
                        shown,
                    });
                } else {
                    self.unshow(shown);
                }
                self.mark_changed();
            }
            Job::Gradient { from, to, shown } => {
                self.unshow(shown);
                self.gradient_between(from, to);
                self.mark_changed();
            }
            // a drag turned it on; a press lays it
            Job::GradientTurn { press: Some(q), centre, radii, base, angle, shown } => {
                let m = self.to_screen();
                let last = self.hover.unwrap_or(q);
                if m.apply(q).distance(m.apply(last)) >= TEXT_BOX_DRAG * self.viewport().density {
                    self.job = Some(Job::GradientTurn { centre, radii, base, angle, press: None, shown });
                } else {
                    self.unshow(shown);
                    self.gradient_ellipse(centre, radii, angle);
                }
                self.mark_changed();
            }
            Job::GradientTurn { .. } => self.job = Some(job),
            Job::LassoFill { points, closed: None } => {
                self.lasso_fill(&points);
                self.mark_changed();
            }
            Job::LassoFill { points, closed: Some(f) } => {
                self.closed_fill(&points, &f);
                self.mark_changed();
            }
            // the characters dragged over stay selected
            Job::TextSelect { .. } => self.mark_changed(),
            Job::TextBox { from, to } => {
                let Some(OpSettings::Text(t)) = self.tools.op().cloned() else { return };
                // the drag on the screen: a short one is a press
                let m = self.to_screen();
                let dragged = m.apply(from).distance(m.apply(to)) >= TEXT_BOX_DRAG * self.viewport().density;
                let (mut x0, mut y0) = (from.x.min(to.x), from.y.min(to.y));
                let (mut w, mut h) = ((to.x - from.x).abs(), (to.y - from.y).abs());
                // on a turned view the box is the one dragged on the screen (the text is turned
                // back to it): its sides measured along the screen, about the same middle
                let (sa, sb) = (m.apply(from), m.apply(to));
                let per = from.distance(to) / sa.distance(sb).max(1e-6);
                if self.rotation_degrees().abs() > 1e-6 && per.is_finite() {
                    let mid = (from + to) * 0.5;
                    (w, h) = ((sb.x - sa.x).abs() * per, (sb.y - sa.y).abs() * per);
                    (x0, y0) = (mid.x - w / 2.0, mid.y - h / 2.0);
                }
                // a box only when the tool's drag makes one (measured list: a box, select text,
                // none; the last two leave a press's text)
                // a press inside a balloon types into it (measured: centred on its middle)
                let balloon = self.balloon_under(from);
                if dragged && w >= 1.0 && h >= 1.0 && t.drag == 0 {
                    self.text_begin_framed(Vec2::new(x0, y0), Some((w, h)), &t);
                } else if let Some((id, i)) = balloon {
                    self.text_begin_in_balloon(id, i, &t);
                } else {
                    self.text_begin(from, &t);
                }
                self.mark_changed();
            }
        }
    }

    /// Fills the shape drawn through `points` (closed back to the first) on the chosen layer
    /// with the main colour, as the lasso fill's settings say; inside the selection when there
    /// is one.
    fn lasso_fill(&mut self, points: &[Vec2]) -> bool {
        let Some(OpSettings::LassoFill(t)) = self.tools.op().cloned() else { return false };
        if points.len() < 3 {
            return false;
        }
        let Some(id) = self.paintable_raster() else { return false };
        let (w, h) = self.canvas_size();
        let steady = steadied(points, usize::from(t.stabilization));
        let shape = Selection::polygon(w, h, &steady, t.anti_aliasing != AntiAliasing::None);
        let Some(cover) = Cover::from_rows(w, h, shape.cover()) else { return false };
        let before = self.snapshot();
        let (colour, white) = (self.colour, self.prefs.transparent_white);
        let sel = self.selection.as_ref().map(|s| s.selection.clone());
        let Some(l) = self.document.layer_mut(id) else { return false };
        let (keep, colour) = (l.lock_alpha, l.drawing_colour(colour));
        let changed =
            lay_cover(self.clear_colour, white, &mut l.pixels, &cover, colour, t.opacity / 100.0, keep, sel.as_ref());
        if changed.is_empty() {
            return false;
        }
        self.record(before);
        true
    }

    /// Enclose and fill (`points` a lasso: the closed areas wholly inside it) or the Leftover pen
    /// (`points` a stroke of its size: the closed areas it covers all of), filled on the chosen
    /// layer with the main colour (measured).
    fn closed_fill(&mut self, points: &[Vec2], f: &FillTool) -> bool {
        let Some(id) = self.paintable_raster() else { return false };
        let (w, h) = self.canvas_size();
        let shape = match f.kind {
            FillKind::Leftover if !points.is_empty() => {
                Selection::pen(w, h, points, f.size.clamp(1.0, 1000.0), false, 100.0, 100.0)
            }
            _ if points.len() >= 3 => Selection::polygon(w, h, points, false),
            _ => return false,
        };
        let within: Vec<bool> = shape.cover().iter().map(|v| *v >= 128).collect();
        let reference = if self.refers_multiple(f.refer_multiple) {
            self.reference_picture(f.refer, f.exclude, f.vector_path)
        } else {
            match self.document.layer(id) {
                Some(l) => l.pixels.clone(),
                None => return false,
            }
        };
        let (kept, _) = flood::closed_areas(&reference, &within, &f.fill_settings());
        let cover: Vec<u8> = kept.iter().map(|k| if *k { 255 } else { 0 }).collect();
        let Some(cover) = Cover::from_rows(w, h, &cover) else { return false };
        let before = self.snapshot();
        let (colour, white) = (self.colour, self.prefs.transparent_white);
        let sel = self.selection.as_ref().map(|s| s.selection.clone());
        let Some(l) = self.document.layer_mut(id) else { return false };
        let (keep, colour) = (l.lock_alpha, l.drawing_colour(colour));
        let changed =
            lay_cover(self.clear_colour, white, &mut l.pixels, &cover, colour, f.opacity / 100.0, keep, sel.as_ref());
        if changed.is_empty() {
            return false;
        }
        self.record(before);
        true
    }

    /// Shrink selection: the lassoed shape less the clear area reaching its edge (measured),
    /// looking at every layer.
    fn shrunk_to_drawing(&self, points: &[Vec2]) -> Option<Selection> {
        let (w, h) = self.canvas_size();
        let shape = Selection::polygon(w, h, points, false);
        let within: Vec<bool> = shape.cover().iter().map(|v| *v >= 128).collect();
        let reference = self.reference_picture(Refer::All, ReferExclude::STORED, false);
        let (_, outside) = flood::closed_areas(&reference, &within, &optools::shrink_settings());
        let cover: Vec<u8> = within.iter().zip(&outside).map(|(i, o)| if *i && !*o { 255 } else { 0 }).collect();
        Selection::from_cover(w, h, cover)
    }

    /// The polyline under way is closed and becomes the selection (Enter, a double press, or a
    /// press on its first corner).
    pub fn polyline_done(&mut self) -> bool {
        self.step_name = None;
        let Some(Job::Polyline { mode, points, .. }) = self.job.take() else { return false };
        self.mark_changed();
        if points.len() < 3 {
            return false;
        }
        let smooth = match self.tools.op() {
            Some(OpSettings::Select(s)) => s.anti_aliasing != AntiAliasing::None,
            _ => true,
        };
        let (w, h) = self.canvas_size();
        let sel = Selection::polygon(w, h, &points, smooth);
        self.apply_shape(sel, mode)
    }

    /// The magnetic lasso's snap for canvas point `p`: the nearest point of a vector line's path
    /// within [`optools::MAGNET_REACH`] on the reference layer (else the chosen one): the line,
    /// the place on its path and the point.
    fn magnet(&self, p: Vec2) -> Option<(usize, usize, Vec2)> {
        let layer = self
            .document
            .all()
            .into_iter()
            .find(|l| l.reference && l.kind == craftstudiopaint_engine::document::LayerKind::Vector && l.visible)
            .or_else(|| self.document.layer(self.layer))?;
        let mut best: Option<(usize, usize, Vec2, f32)> = None;
        for (k, s) in layer.strokes.iter().enumerate() {
            for (i, q) in s.path.iter().enumerate() {
                let d = Vec2::new(q.x, q.y).distance(p);
                if d <= optools::MAGNET_REACH && best.is_none_or(|b| d < b.3) {
                    best = Some((k, i, Vec2::new(q.x, q.y), d));
                }
            }
        }
        best.map(|(k, i, q, _)| (k, i, q))
    }

    /// The points of line `line`'s path strictly between places `from` and `to` (either way),
    /// on the layer the magnetic lasso snaps to.
    fn magnet_path(&self, line: usize, from: usize, to: usize) -> Vec<Vec2> {
        let layer = self
            .document
            .all()
            .into_iter()
            .find(|l| l.reference && l.kind == craftstudiopaint_engine::document::LayerKind::Vector && l.visible)
            .or_else(|| self.document.layer(self.layer));
        let Some(s) = layer.and_then(|l| l.strokes.get(line)) else { return Vec::new() };
        let pts = |r: &mut dyn Iterator<Item = usize>| -> Vec<Vec2> {
            r.filter_map(|i| s.path.get(i)).map(|q| Vec2::new(q.x, q.y)).collect()
        };
        if from < to { pts(&mut (from + 1..to)) } else { pts(&mut (to + 1..from).rev()) }
    }

    /// A job under way is called off (Esc). True when there was one.
    pub fn cancel_job(&mut self) -> bool {
        let had = self.drop_job();
        if had {
            self.mark_changed();
        }
        // a ruler or frame being made over several presses goes too
        had | (self.ruler_making() && self.ruler_cancel()) | self.frame_cancel() | self.comic_cancel()
    }

    /// Whether a polyline is being drawn.
    pub fn drawing_polyline(&self) -> bool {
        matches!(self.job, Some(Job::Polyline { .. }))
    }

    fn apply_shape(&mut self, new: Selection, mode: SelectMode) -> bool {
        let combined = match (&self.selection, mode) {
            (None, SelectMode::New | SelectMode::Add) => new,
            (None, _) => self.canvas_selection(Selection::none),
            (Some(s), m) => s.selection.combine(&new, m),
        };
        self.change_selection(Some(combined))
    }

    // ---- the pixels inside the selection ----

    /// The chosen raster layer's pixels, for changing (none when it can't be painted).
    pub(super) fn paintable_raster(&self) -> Option<LayerId> {
        let l = self.document.layer(self.layer)?;
        (l.kind == LayerKind::Raster && l.paintable() && !self.on_mask).then_some(l.id)
    }

    /// Edit › Convert to drawing color: the chosen raster layer's drawn pixels take the main
    /// colour, their opacity kept (inside the selection when there is one); a vector layer's
    /// lines take it, those crossing the selection's edge cut there.
    pub fn to_drawing_colour(&mut self) -> bool {
        self.end_work();
        self.name_step("Convert to drawing color");
        let colour = self.colour();
        let sel = self.selection.clone();
        let sel = sel.as_ref().map(|s| &s.selection);
        if let Some(id) = self.paintable_vector() {
            let before = self.snapshot();
            let Some(l) = self.document.layer_mut(id) else { return false };
            let strokes = craftstudiopaint_engine::vector::recoloured(&l.strokes, colour, sel);
            if strokes == l.strokes {
                return false;
            }
            l.strokes = strokes;
            self.document.redraw(id);
            self.record(before);
            return true;
        }
        let Some(id) = self.paintable_raster() else { return false };
        let before = self.snapshot();
        let Some(l) = self.document.layer_mut(id) else { return false };
        if !craftstudiopaint_engine::fills::to_colour(&mut l.pixels, colour.rgb_hex(), sel) {
            return false;
        }
        self.record(before);
        true
    }

    /// The chosen vector layer, for changing its lines (none when it can't be painted).
    fn paintable_vector(&self) -> Option<LayerId> {
        let l = self.document.layer(self.layer)?;
        (l.kind == LayerKind::Vector && l.paintable() && !self.on_mask).then_some(l.id)
    }

    /// Edit › Convert brightness to opacity: the chosen raster layer's drawn pixels turn black,
    /// as opaque as they were dark (inside the selection when there is one).
    pub fn brightness_to_opacity(&mut self) -> bool {
        self.end_work();
        self.name_step("Convert brightness to opacity");
        let Some(id) = self.paintable_raster() else { return false };
        let sel = self.selection.clone();
        let before = self.snapshot();
        let Some(l) = self.document.layer_mut(id) else { return false };
        if !craftstudiopaint_engine::fills::brightness_to_opacity(&mut l.pixels, sel.as_ref().map(|s| &s.selection)) {
            return false;
        }
        self.record(before);
        true
    }

    /// The raster layers `act` changes inside the selection: those that show.
    fn acted_on_in_selection(&self, act: Act) -> Vec<LayerId> {
        let shows =
            |id: &LayerId| self.document.layer(*id).is_some_and(|l| l.kind == LayerKind::Raster && l.paintable());
        self.acted_on(act).into_iter().filter(|t| t.own).map(|t| t.layer).filter(shows).collect()
    }

    /// Deletes the chosen layers' pixels inside the selection (outside it with `outside`).
    pub fn clear_selected(&mut self, outside: bool) -> bool {
        self.end_work();
        self.name_step(if outside { "Delete Outside Selection" } else { "Delete" });
        let Some(sel) = self.selection.clone() else { return false };
        let before = self.snapshot();
        let mut changed = false;
        for id in self.acted_on_in_selection(Act::Clear) {
            let Some(l) = self.document.layer_mut(id) else { continue };
            // what stays: outside the selection (deleting inside), or inside it
            let kept = masked(&l.pixels, &sel.selection, !outside);
            if kept != l.pixels {
                l.pixels = kept;
                changed = true;
            }
        }
        if changed {
            self.record(before);
        }
        changed
    }

    /// Fills the selection on the chosen layers with `colour`.
    pub fn fill_selected(&mut self, colour: Rgba) -> bool {
        self.end_work();
        self.name_step("Fill");
        let Some(sel) = self.selection.clone() else { return false };
        let before = self.snapshot();
        let mut changed = false;
        for id in self.acted_on_in_selection(Act::Fill) {
            let Some(l) = self.document.layer_mut(id) else { continue };
            let (keep, colour) = (l.lock_alpha, l.drawing_colour(colour));
            changed |= !flood::fill_selection(&mut l.pixels, colour, keep, &sel.selection).is_empty();
        }
        if changed {
            self.record(before);
        }
        changed
    }

    /// Edit › Outline Selection: a line `o.width` pixels wide along the selection's edge, in the
    /// main colour, on the chosen raster layer (not kept inside the selection); on a vector layer
    /// vector lines of that width, square cornered, round each selected area.
    pub fn outline_selection(&mut self, o: &Outline) -> bool {
        self.end_work();
        self.name_step("Outline Selection");
        // read: the width in whole pixels, half away from zero, at least one
        let o = &Outline { width: if o.width.is_finite() { o.width.round().max(1.0) } else { 1.0 }, ..*o };
        let Some(sel) = self.selection.clone() else { return false };
        if let Some(id) = self.paintable_vector() {
            return self.outline_selection_in_lines(id, &sel.selection, o);
        }
        let Some(id) = self.paintable_raster() else { return false };
        let line = sel.selection.border_area(o.width, o.place, o.round, o.smooth, o.at_edge);
        let Some(cover) = line else { return false };
        let before = self.snapshot();
        let colour = self.colour();
        let clear = self.clear_colour;
        let Some(l) = self.document.layer_mut(id) else { return false };
        let (keep, colour) = (l.lock_alpha, l.drawing_colour(colour));
        if lay_cover(clear, false, &mut l.pixels, &cover, colour, 1.0, keep, None).is_empty() {
            return false;
        }
        self.record(before);
        true
    }

    /// Outline Selection on vector layer `id`: a plain round line `o.width` wide along each
    /// stretch of the selection's border, moved out or in by its border type, every turn a corner
    /// control point.
    fn outline_selection_in_lines(&mut self, id: LayerId, sel: &Selection, o: &Outline) -> bool {
        use craftstudiopaint_engine::selection::offset_line;
        use craftstudiopaint_engine::stroke::PathPoint;
        use craftstudiopaint_engine::subtool::BrushSettings;
        use craftstudiopaint_engine::vector::VectorStroke;
        if !(o.width.is_finite() && o.width > 0.0) {
            return false;
        }
        let lines = sel.border_lines(o.at_edge);
        if lines.is_empty() {
            return false;
        }
        let before = self.snapshot();
        let mut settings = BrushSettings::round(o.width);
        settings.anti_aliasing = if o.smooth { AntiAliasing::Middle } else { AntiAliasing::None };
        let settings = Arc::new(settings);
        let (main, sub) = (self.colour(), self.sub_colour());
        let d = o.place.line_offset(o.width);
        let Some(l) = self.document.layer_mut(id) else { return false };
        let colour = l.drawing_colour(main);
        for (points, closed) in lines {
            let mut points = offset_line(&points, closed, d);
            if closed && let Some(p) = points.first().copied() {
                points.push(p);
            }
            let path: Vec<PathPoint> = points
                .iter()
                .enumerate()
                .map(|(i, p)| PathPoint {
                    x: p.x,
                    y: p.y,
                    pressure: 1.0,
                    tilt: 1.0,
                    azimuth: 0.0,
                    twist: 0.0,
                    time: i as f64 * 0.01,
                    speed: 0.0,
                    scale: 1.0,
                    opacity: 1.0,
                })
                .collect();
            let every: Vec<usize> = (0..path.len()).collect();
            l.strokes.push(Arc::new(VectorStroke {
                path,
                pins: every.clone(),
                corners: every,
                fitted: true,
                settings: settings.clone(),
                colour,
                sub,
                zoom: 1.0,
                seed: 0,
                // Outline Selection lays splines
                curve: craftstudiopaint_engine::vector::CurveKind::Spline,
                held: None,
            }));
        }
        self.document.redraw(id);
        self.record(before);
        true
    }

    /// The selected pixels of the chosen layer onto a new layer above it, chosen (taken off the
    /// layer too when `cut`).
    pub fn paste_selected(&mut self, cut: bool) -> bool {
        self.name_step(if cut { "Cut and paste" } else { "Copy and paste" });
        let Some(sel) = self.selection.clone() else { return false };
        let Some(source) = self.document.layer(self.layer) else { return false };
        if !matches!(source.kind, LayerKind::Raster | LayerKind::Vector | LayerKind::Text) {
            return false;
        }
        let copied = masked(&source.pixels, &sel.selection, false);
        let cut_from = if cut { self.paintable_raster() } else { None };
        let below = self.layer;
        self.add_with(
            |e| {
                if let Some(id) = cut_from
                    && let Some(l) = e.document.layer_mut(id)
                {
                    l.pixels = masked(&l.pixels, &sel.selection, true);
                }
                let id = e.document.add_above(Some(below), LayerKind::Raster);
                if let Some(l) = e.document.layer_mut(id) {
                    l.pixels = copied;
                }
                id
            },
            false,
        );
        true
    }

    /// A new tone layer showing only inside the selection.
    pub fn tone_from_selection(&mut self) -> bool {
        self.name_step("New Tone");
        let Some(sel) = self.selection.clone() else { return false };
        self.add_with(
            |e| {
                let id = e.document.add_tone(Some(e.layer));
                if let Some(m) = e.document.layer_mut(id).and_then(|l| l.mask.as_mut()) {
                    m.hidden = hidden_outside(&sel.selection);
                }
                id
            },
            true,
        );
        true
    }

    /// The step `before` goes on the undo list and the document counts as changed.
    fn record(&mut self, before: Snapshot) {
        let name = self.take_step_name();
        self.history.record(before, name);
        self.edits += 1;
        self.changed();
    }

    // ---- fill ----

    /// What a fill referring to other layers looks at: the layers worked out together without
    /// the kinds `exclude` leaves out (only the reference layers, when that is asked and there
    /// are some).
    fn reference_picture(&self, refer: Refer, exclude: ReferExclude, vector_path: bool) -> Raster {
        let (doc, named) = self.reference_document(refer, exclude, vector_path);
        let mut c = Composite::new(doc.width, doc.height);
        c.update(&doc);
        if named { c.picture().clone() } else { c.plain().clone() }
    }

    /// The reference layers' lines a stroke set to `o` stops at (none: it isn't set so, or no layer is a
    /// reference layer: it draws freely then, GUESS, where a fill would look at every layer instead). They
    /// are read as a fill reads them, as they stand when the stroke starts; the paper is left out, a draft
    /// layer made a reference isn't (GUESS: a brush has no setting to leave kinds of layer out).
    pub(super) fn fence_for(&mut self, o: &AntiOverflow) -> Option<Arc<Fence>> {
        let exclude = ReferExclude { draft: false, ..ReferExclude::STORED };
        if !o.on || !self.document.all().iter().any(|l| l.reference) {
            self.fence = None;
            return None;
        }
        let read = |e: &Editor, path: bool| {
            let (doc, named) = e.reference_document(Refer::Reference, exclude, path);
            ByTile::new(doc, named)
        };
        let picture = read(self, false);
        let seen = picture.seen();
        if let Some(was) = self.fence.as_ref().filter(|f| f.seen == seen && f.with == *o) {
            return Some(was.fence.clone());
        }
        let picture = if o.vector_path { read(self, true) } else { picture };
        let fence = Arc::new(Fence::new(Arc::new(picture), o));
        self.fence = Some(Fenced { seen, with: o.clone(), fence: fence.clone() });
        Some(fence)
    }

    /// The document [`Editor::reference_picture`] works out, and whether its selection layers show; its
    /// vector layers' lines as their paths alone (`vector_path`, "Fill up to vector path").
    fn reference_document(&self, refer: Refer, exclude: ReferExclude, vector_path: bool) -> (Document, bool) {
        let mut doc = self.document.clone();
        if exclude.paper {
            doc.paper.visible = false;
        }
        fn drop_left_out(list: &mut Vec<Layer>, exclude: &ReferExclude, editing: LayerId) {
            list.retain(|l| !exclude.drops(l, editing));
            for l in list.iter_mut() {
                drop_left_out(&mut l.children, exclude, editing);
            }
        }
        drop_left_out(&mut doc.layers, &exclude, self.layer);
        if refer == Refer::Reference && doc.all().iter().any(|l| l.reference) {
            fn keep_reference(list: &mut Vec<Layer>) {
                list.retain(|l| l.reference || (l.is_folder() && has_reference(&l.children)));
                for l in list.iter_mut().filter(|l| !l.reference) {
                    keep_reference(&mut l.children);
                }
            }
            fn has_reference(list: &[Layer]) -> bool {
                list.iter().any(|l| l.reference || has_reference(&l.children))
            }
            keep_reference(&mut doc.layers);
        }
        // the selected layers (one chosen at a time: the editing layer), or those in its folder;
        // the folders holding them kept round them
        fn keep_within(list: &mut Vec<Layer>, keep: LayerId) {
            list.retain(|l| l.id == keep || (l.is_folder() && holds(&l.children, keep)));
            for l in list.iter_mut().filter(|l| l.id != keep) {
                keep_within(&mut l.children, keep);
            }
        }
        fn holds(list: &[Layer], id: LayerId) -> bool {
            list.iter().any(|l| l.id == id || holds(&l.children, id))
        }
        match refer {
            Refer::Selected => keep_within(&mut doc.layers, self.layer),
            Refer::Folder => {
                if let Some(folder) = self.document.place(self.layer).and_then(|p| p.parent) {
                    keep_within(&mut doc.layers, folder);
                }
            }
            Refer::All | Refer::Reference => {}
        }
        // the selection layers laid over the picture aren't in it (GUESS from the read render: it
        // leaves them out unless it names them, as referring to the chosen selection layer alone)
        let named = refer == Refer::Selected && self.document.layer(self.layer).is_some_and(|l| l.selection);
        if vector_path {
            // (whole however faint the layer is, without a border's band: the path alone counts, GUESS)
            fn to_paths(list: &mut [Layer], (w, h): (u32, u32)) {
                for l in list {
                    if l.kind == LayerKind::Vector && l.shows() {
                        l.pixels = craftstudiopaint_engine::vector::centre_lines(&l.strokes, w, h);
                        l.opacity = 1.0;
                        l.border.on = false;
                    }
                    to_paths(&mut l.children, (w, h));
                }
            }
            let size = doc.size();
            to_paths(&mut doc.layers, size);
        }
        (doc, named)
    }

    /// The area `s` finds pressed at canvas point `p` on what `refer` names (none: on layer `own`), its
    /// vector lines counting by their paths alone with `vector_path`.
    fn area_at(
        &self,
        p: Vec2,
        refer: Option<(Refer, ReferExclude)>,
        own: LayerId,
        s: &flood::FillSettings,
        vector_path: bool,
    ) -> Option<Cover> {
        let (x, y) = (p.x as u32, p.y as u32);
        match refer {
            Some((refer, exclude)) => {
                let (doc, named) = self.reference_document(refer, exclude, vector_path);
                flood::region(&ByTile::new(doc, named), x, y, s)
            }
            None => {
                let l = self.document.layer(own)?;
                if vector_path && l.kind == LayerKind::Vector {
                    let (w, h) = self.canvas_size();
                    let paths = craftstudiopaint_engine::vector::centre_lines(&l.strokes, w, h);
                    return flood::region(&paths, x, y, s);
                }
                flood::region(&l.pixels, x, y, s)
            }
        }
    }

    /// Fills from canvas point `p` with the fill tool's settings in the main colour.
    pub(super) fn fill_at(&mut self, p: Vec2, f: &FillTool) -> bool {
        let (w, h) = self.canvas_size();
        if !(p.x >= 0.0 && p.y >= 0.0 && p.x < w as f32 && p.y < h as f32) {
            return false;
        }
        let Some(id) = self.paintable_raster() else { return false };
        let refer = self.refers_multiple(f.refer_multiple).then_some((f.refer, f.exclude));
        let Some(cover) = self.area_at(p, refer, id, &f.fill_settings(), f.vector_path) else { return false };
        let before = self.snapshot();
        let (colour, white) = (self.colour, self.prefs.transparent_white);
        let sel = self.selection.as_ref().map(|s| s.selection.clone());
        let Some(l) = self.document.layer_mut(id) else { return false };
        let (keep, colour) = (l.lock_alpha, l.drawing_colour(colour));
        let changed =
            lay_cover(self.clear_colour, white, &mut l.pixels, &cover, colour, f.opacity / 100.0, keep, sel.as_ref());
        if changed.is_empty() {
            return false;
        }
        self.record(before);
        true
    }

    /// The freeform gradient pressed at canvas point `p`: the area the fill's settings find there
    /// (inside the selection, when there is one) filled with a gradient of the chosen layer's two
    /// main colours round it (see `freeform`), one undo step; nothing when the edge holds no colour
    /// to use.
    pub(super) fn freeform_at(&mut self, p: Vec2, f: &FillTool) -> bool {
        let (w, h) = self.canvas_size();
        if !(p.x >= 0.0 && p.y >= 0.0 && p.x < w as f32 && p.y < h as f32) {
            return false;
        }
        let Some(id) = self.paintable_raster() else { return false };
        let refer = self.refers_multiple(f.refer_multiple).then_some((f.refer, f.exclude));
        let Some(cover) = self.area_at(p, refer, id, &f.fill_settings(), f.vector_path) else { return false };
        let mut mask = cover.to_rows();
        // any covered pixel counts whole; a selection keeps the area within it (ours)
        if let Some(sel) = self.selection.as_ref() {
            for (i, v) in mask.iter_mut().enumerate() {
                let (x, y) = ((i % w as usize) as i32, (i / w as usize) as i32);
                if sel.selection.amount(x, y) <= 0.0 {
                    *v = 0;
                }
            }
        }
        let before = self.snapshot();
        let main = self.colour.clamped().rgb_hex();
        let Some(l) = self.document.layer_mut(id) else { return false };
        let settings = craftstudiopaint_engine::freeform::Freeform {
            black: f.black,
            transparent: f.transparent,
            graph: &f.graph,
            drawing: [(main >> 16) as u8, (main >> 8) as u8, main as u8],
            white: self.prefs.transparent_white,
        };
        let keep = l.lock_alpha;
        let changed =
            craftstudiopaint_engine::freeform::fill(&mut l.pixels, &mask, (p.x as u32, p.y as u32), &settings, keep);
        if changed.is_empty() {
            return false;
        }
        self.record(before);
        true
    }

    /// The auto select tool pressed at canvas point `p`: the area the fill tool's settings find
    /// there (on the layers it refers to) joins the selection by its mode (Shift adds, Alt takes
    /// away). Measured: the area of the fill tool's, up to the lines' darkest pixels.
    pub(super) fn auto_select_at(&mut self, p: Vec2, f: &FillTool) -> bool {
        let (w, h) = self.canvas_size();
        if !(p.x >= 0.0 && p.y >= 0.0 && p.x < w as f32 && p.y < h as f32) {
            return false;
        }
        let refer = self.refers_multiple(f.refer_multiple).then_some((f.refer, f.exclude));
        let Some(cover) = self.area_at(p, refer, self.layer, &f.fill_settings(), f.vector_path) else { return false };
        let Some(new) = Selection::from_cover(w, h, cover.to_rows()) else { return false };
        let mode = self.held_mode(f.mode);
        self.apply_shape(new, mode)
    }

    /// Select › Color Gamut pressed at canvas point `p`: the colour there (on the chosen layer, or
    /// on the layers `refer` names) is picked and every pixel within `margin` (0..100) of it,
    /// joined or not, joins the selection by `mode` (measured: the press picks and selects at
    /// once). One undo step when the selection changes.
    pub fn select_colour_gamut(&mut self, p: Vec2, margin: f32, mode: SelectMode, refer: Option<Refer>) -> bool {
        let (w, h) = self.canvas_size();
        if !(p.x >= 0.0 && p.y >= 0.0 && p.x < w as f32 && p.y < h as f32) {
            return false;
        }
        let s = flood::FillSettings {
            connected: false,
            close_gap: None,
            narrow: false,
            skip: None,
            tolerance: margin,
            scaling: None,
            smooth: false,
        };
        let refer = refer.map(|r| (r, ReferExclude::STORED));
        let Some(cover) = self.area_at(p, refer, self.layer, &s, false) else { return false };
        let Some(new) = Selection::from_cover(w, h, cover.to_rows()) else { return false };
        self.apply_shape(new, mode)
    }

    // ---- gradient ----

    /// The job in hand let go, what a gradient being dragged showed taken back. True when there
    /// was one.
    pub(super) fn drop_job(&mut self) -> bool {
        match self.job.take() {
            Some(Job::Gradient { shown, .. }) | Some(Job::GradientTurn { shown, .. }) => {
                self.unshow(shown);
                true
            }
            Some(_) => true,
            None => false,
        }
    }

    /// The canvas back as it was before a gradient being dragged showed on it.
    fn unshow(&mut self, shown: Option<Shown>) {
        match shown {
            Some(Shown::Painted(id, original, _)) => {
                if let Some(l) = self.document.layer_mut(id) {
                    l.pixels = original;
                }
            }
            Some(Shown::Layer(id, _)) => {
                self.document.remove(id);
            }
            None => {}
        }
    }

    /// What the gradient being dragged shows.
    fn gradient_shown(&self) -> Option<&Shown> {
        match self.job.as_ref() {
            Some(Job::Gradient { shown, .. } | Job::GradientTurn { shown, .. }) => shown.as_ref(),
            _ => None,
        }
    }

    /// Whether a gradient is being dragged out, or an ellipse of one turned.
    pub(super) fn gradient_dragging(&self) -> bool {
        matches!(self.job, Some(Job::Gradient { .. } | Job::GradientTurn { .. }))
    }

    /// Whether the draft shown of the gradient being dragged was made for another view of the canvas.
    pub(super) fn gradient_is_old(&self) -> bool {
        self.gradient_shown().is_some_and(|s| {
            let (Shown::Painted(.., seen) | Shown::Layer(_, seen)) = s;
            *seen != self.adjust_seen()
        })
    }

    /// `d`, a copy of the document, without the gradient being dragged.
    pub(super) fn without_dragged_gradient(&self, d: &mut Document) {
        match self.gradient_shown() {
            Some(Shown::Painted(id, original, _)) => {
                if let Some(l) = d.layer_mut(*id) {
                    l.pixels.clone_from(original);
                }
            }
            Some(Shown::Layer(id, _)) => {
                d.remove(*id);
            }
            None => {}
        }
    }

    /// The gradient follows the pointer: drawn at the next frame. The layer made for it shows in the layer
    /// list at once.
    fn gradient_follows(&mut self) {
        if self.gradient_shown().is_none() && matches!(self.tools.op(), Some(OpSettings::Gradient(g)) if g.new_layer) {
            self.gradient_show();
        } else {
            self.waiting.gradient = true;
        }
    }

    /// The smaller copy of the canvas to drag a gradient on layer `id` on, that layer holding `original` (none:
    /// nothing) in the document meanwhile; none where the canvas is seen about as large as it is, or has no such copy.
    fn coarse_for(&mut self, id: LayerId, original: Option<&Raster>) -> Option<Box<Coarse>> {
        let had = self.coarse.take();
        // (one whose pixels are up to half as large again as the screen's)
        let shrink = (1.5 / self.zoom().max(1e-3)).clamp(1.0, 16.0);
        let by = 1u32 << (shrink as u32).ilog2();
        if by < 2 {
            return None;
        }
        if let Some(l) = self.document.layer_mut(id) {
            match original {
                Some(o) if o.stamp() != l.pixels.stamp() => l.pixels.clone_from(o),
                None if !l.pixels.is_clear() => l.pixels = Raster::new(l.pixels.width(), l.pixels.height()),
                _ => {}
            }
        }
        had.filter(|c| c.is_of(&self.document, id, by)).or_else(|| Coarse::of(&self.document, id, by).map(Box::new))
    }

    /// The gradient being dragged (or an ellipse being turned) shown on the canvas as it would be
    /// laid now, no finer than the screen shows it: painted on the chosen raster layer, or on a gradient
    /// layer of its own above it; nothing until the drag is a pixel long. Not a step of its own.
    pub(super) fn gradient_show(&mut self) {
        let Some(OpSettings::Gradient(g)) = self.tools.op().cloned() else { return };
        let (main, sub) = (self.colour, self.sub_colour);
        let grad = match self.job.as_ref() {
            Some(Job::Gradient { from, to, .. }) if from.distance(*to) >= 1.0 => {
                Some(if g.form == GradientForm::Ellipse {
                    let d = *to - *from;
                    g.ellipse(main, sub, (from.x, from.y), (d.x.abs(), d.y.abs()), 0.0)
                } else {
                    let end = if g.snap {
                        optools::snap_angle((from.x, from.y), (to.x, to.y), g.snap_step)
                    } else {
                        (to.x, to.y)
                    };
                    g.gradient(main, sub, (from.x, from.y), end)
                })
            }
            Some(Job::Gradient { .. }) => None,
            Some(Job::GradientTurn { centre, radii, angle, .. }) => {
                Some(g.ellipse(main, sub, (centre.x, centre.y), *radii, *angle))
            }
            _ => return,
        };
        let shown = match self.job.as_mut() {
            Some(Job::Gradient { shown, .. }) | Some(Job::GradientTurn { shown, .. }) => shown.take(),
            _ => None,
        };
        let Some(grad) = grad else {
            self.coarse = None;
            return self.unshow(shown);
        };
        let seen = self.adjust_seen();
        let sel = self.selection.as_ref().map(|s| &s.selection);
        let shown = if g.new_layer {
            let id = match shown {
                Some(Shown::Layer(id, _)) if self.document.layer(id).is_some() => id,
                other => {
                    let sel = sel.cloned();
                    self.unshow(other);
                    let id = self.document.add_gradient(Some(self.layer), main, sub);
                    if let Some(l) = self.document.layer_mut(id) {
                        l.gradient = None;
                        l.opacity = (g.opacity / 100.0).clamp(0.0, 1.0);
                        l.blend = LayerBlend::Mode(g.blend);
                        if let (Some(m), Some(s)) = (l.mask.as_mut(), sel.as_ref()) {
                            m.hidden = hidden_outside(s);
                        }
                    }
                    id
                }
            };
            let by = Laying { opacity: 1.0, mode: BlendMode::Normal, keep_alpha: false, selection: None };
            if let Some(mut c) = self.coarse_for(id, None) {
                c.gradient(&grad, by, seen.area);
                self.coarse = Some(c);
            } else if let Some(l) = self.document.layer_mut(id) {
                let clear = Raster::new(l.pixels.width(), l.pixels.height());
                optools::draft_gradient(&mut l.pixels, &clear, &grad, by, seen.area, seen.shrink, 1);
            }
            Shown::Layer(id, seen)
        } else {
            let Some(id) = self.paintable_raster() else { return self.unshow(shown) };
            let original = match shown {
                Some(Shown::Painted(was, original, _)) if was == id => original,
                other => {
                    self.unshow(other);
                    match self.document.layer(id) {
                        Some(l) => l.pixels.clone(),
                        None => return,
                    }
                }
            };
            let coarse = self.coarse_for(id, Some(&original));
            let sel = self.selection.as_ref().map(|s| &s.selection);
            let keep_alpha = self.document.layer(id).is_some_and(|l| l.lock_alpha);
            let by = Laying { opacity: g.opacity / 100.0, mode: g.blend, keep_alpha, selection: sel };
            if let Some(mut c) = coarse {
                c.gradient(&grad, by, seen.area);
                self.coarse = Some(c);
            } else if let Some(l) = self.document.layer_mut(id) {
                optools::draft_gradient(&mut l.pixels, &original, &grad, by, seen.area, seen.shrink, 1);
            }
            Shown::Painted(id, original, seen)
        };
        if let Some(Job::Gradient { shown: slot, .. }) | Some(Job::GradientTurn { shown: slot, .. }) = self.job.as_mut()
        {
            *slot = Some(shown);
        }
    }

    /// Lays the gradient tool's gradient from `from` to `to` (canvas pixels): on the chosen layer,
    /// or as a new gradient layer.
    fn gradient_between(&mut self, from: Vec2, to: Vec2) -> bool {
        let Some(OpSettings::Gradient(g)) = self.tools.op().cloned() else { return false };
        if from.distance(to) < 1.0 {
            return false;
        }
        let end = if g.snap { optools::snap_angle((from.x, from.y), (to.x, to.y), g.snap_step) } else { (to.x, to.y) };
        let grad = g.gradient(self.colour, self.sub_colour, (from.x, from.y), end);
        self.lay_gradient(&g, grad)
    }

    /// Lays the gradient tool's ellipse round `centre` with `radii` turned by `angle` (radians).
    fn gradient_ellipse(&mut self, centre: Vec2, radii: (f32, f32), angle: f32) -> bool {
        let Some(OpSettings::Gradient(g)) = self.tools.op().cloned() else { return false };
        let grad = g.ellipse(self.colour, self.sub_colour, (centre.x, centre.y), radii, angle);
        self.lay_gradient(&g, grad)
    }

    /// Lays `grad` by the gradient tool `g`'s settings: on the chosen layer, or as a new gradient
    /// layer.
    fn lay_gradient(&mut self, g: &GradientTool, grad: Gradient) -> bool {
        let sel = self.selection.as_ref().map(|s| s.selection.clone());
        if g.new_layer {
            let (opacity, blend) = (g.opacity / 100.0, g.blend);
            self.add_with(
                |e| {
                    let id = e.document.add_gradient(Some(e.layer), e.colour, e.sub_colour);
                    if let Some(l) = e.document.layer_mut(id) {
                        l.gradient = Some(grad);
                        l.opacity = opacity.clamp(0.0, 1.0);
                        l.blend = LayerBlend::Mode(blend);
                        if let (Some(m), Some(s)) = (l.mask.as_mut(), sel.as_ref()) {
                            m.hidden = hidden_outside(s);
                        }
                    }
                    id
                },
                true,
            );
            return true;
        }
        let Some(id) = self.paintable_raster() else { return false };
        let before = self.snapshot();
        let Some(l) = self.document.layer_mut(id) else { return false };
        let keep = l.lock_alpha;
        let changed = optools::paint_gradient(&mut l.pixels, &grad, g.opacity / 100.0, g.blend, keep, sel.as_ref());
        if changed.is_empty() {
            return false;
        }
        self.record(before);
        true
    }

    // ---- text ----

    /// A text starts at canvas point `p`: a new text layer above the chosen one.
    fn text_begin(&mut self, p: Vec2, t: &TextTool) {
        self.text_begin_framed(p, None, t);
    }

    /// The topmost shown text layer whose text (or box) is under canvas point `p`.
    fn text_at(&self, p: Vec2) -> Option<LayerId> {
        let dpi = self.document.dpi;
        self.document
            .all()
            .into_iter()
            .rev()
            .filter(|l| l.visible && !l.fixed())
            .find(|l| l.text.as_ref().is_some_and(|t| t.contains(p.x, p.y, dpi)))
            .map(|l| l.id)
    }

    /// The shown balloon layer and the place among its other texts of the text under canvas
    /// point `p`.
    fn balloon_text_at(&self, p: Vec2) -> Option<(LayerId, usize)> {
        let dpi = self.document.dpi;
        self.document
            .all()
            .into_iter()
            .rev()
            .filter(|l| l.visible && !l.fixed() && l.kind == LayerKind::Balloon)
            .find_map(|l| l.texts.iter().position(|t| t.contains(p.x, p.y, dpi)).map(|k| (l.id, k)))
    }

    /// A balloon layer's other text `k` made the one typed (the one typed until now kept among
    /// the others).
    fn bring_balloon_text(&mut self, id: LayerId, k: usize) {
        let Some(l) = self.document.layer_mut(id) else { return };
        if k >= l.texts.len() {
            return;
        }
        let t = l.texts.remove(k);
        if let Some(old) = l.text.replace(t).filter(|t| !t.text.is_empty()) {
            l.texts.insert(k, old);
        }
    }

    /// Text layer `id` typed in again: chosen, its text in the field (one undo step when done).
    fn text_again(&mut self, id: LayerId) {
        let before = self.snapshot();
        self.layer = id;
        self.on_mask = false;
        let n = self.document.layer(id).and_then(|l| l.text.as_ref()).map_or(0, |t| t.text.chars().count());
        let turn_from = self.document.layer(id).and_then(|l| l.text.as_ref()).map_or(0.0, TextBox::turn);
        self.text_edit = Some(TextEdit { layer: id, before, selection: (n, n), turn_from, anchor: None });
        self.changed();
    }

    /// A text starts at canvas point `p` (its box's corner when `frame` gives its size): a new
    /// text layer above the chosen one.
    fn text_begin_framed(&mut self, p: Vec2, frame: Option<(f32, f32)>, t: &TextTool) {
        let (w, h) = self.canvas_size();
        if !(p.x >= 0.0 && p.y >= 0.0 && p.x < w as f32 && p.y < h as f32) {
            return;
        }
        let before = self.snapshot();
        let colour = match t.colour {
            TextColour::Main => self.colour,
            TextColour::Sub => self.sub_colour,
            TextColour::Own => t.own,
        };
        let mut text = TextBox::new("", p.x, p.y, t.size, colour);
        text.frame = frame;
        // the tool's font (its first: the system's text font), alignment and direction
        text.font = craftstudiopaint_engine::fonts::chosen(&t.font).info.postscript.clone();
        text.align = craftstudiopaint_engine::text::TextAlign::from_code(t.alignment);
        text.vertical = t.vertical;
        (text.bold, text.italic, text.underline, text.strike) = (t.bold, t.italic, t.underline, t.strike);
        // round a circle about the press when the tool sets texts round one; a box dragged out
        // gives it its radius, half the box's shorter side, about the box's middle
        text.circle = t.circle();
        if let (Some(c), Some((w, h))) = (text.circle.as_mut(), frame) {
            use craftstudiopaint_engine::text::{CIRCLE_MAX, CIRCLE_MIN};
            c.radius = (w.min(h) / 2.0).clamp(CIRCLE_MIN, CIRCLE_MAX);
            (text.x, text.y, text.frame) = (p.x + w / 2.0, p.y + h / 2.0, None);
        }
        // made on a turned view, it is turned back to stand upright on the screen, its point kept
        // where it was pressed (its box's middle for a box)
        let view = self.rotation_degrees().to_radians();
        if view.abs() > 1e-8 {
            let dpi = self.document.dpi;
            let (px, py) = (text.x, text.y);
            text.angle = -view;
            if text.frame.is_none() {
                let (sx, sy) = text.turned_point(px, py, dpi);
                text.x += px - sx;
                text.y += py - sy;
            }
        }
        let id = self.document.add_text(Some(self.layer), text);
        self.layer = id;
        self.on_mask = false;
        self.text_edit = Some(TextEdit { layer: id, before, selection: (0, 0), turn_from: 0.0, anchor: None });
        self.changed();
    }

    /// A text typed into balloon `i` of balloon layer `id` (that layer's own text): set as the
    /// text tool says, centred on the balloon's middle as it grows (measured).
    fn text_begin_in_balloon(&mut self, id: LayerId, i: usize, t: &TextTool) {
        let Some(middle) = self.document.layer(id).and_then(|l| l.balloons.get(i)).map(|b| b.middle()) else { return };
        let before = self.snapshot();
        let colour = match t.colour {
            TextColour::Main => self.colour,
            TextColour::Sub => self.sub_colour,
            TextColour::Own => t.own,
        };
        let mut text = TextBox::new("", middle.x, middle.y, t.size, colour);
        text.font = craftstudiopaint_engine::fonts::chosen(&t.font).info.postscript.clone();
        text.align = craftstudiopaint_engine::text::TextAlign::from_code(t.alignment);
        text.vertical = t.vertical;
        (text.bold, text.italic, text.underline, text.strike) = (t.bold, t.italic, t.underline, t.strike);
        // the empty text's line centred on the middle
        let dpi = self.document.dpi;
        let [x0, y0, x1, y1] = text.bounds(dpi);
        if [x0, y0, x1, y1].iter().all(|v| v.is_finite()) {
            text.x += middle.x - (x0 + x1) / 2.0;
            text.y += middle.y - (y0 + y1) / 2.0;
        }
        if let Some(l) = self.document.layer_mut(id) {
            // measured: a second text goes onto the same balloon layer
            if let Some(old) = l.text.replace(text).filter(|t| !t.text.trim().is_empty()) {
                l.texts.push(old);
            }
        }
        self.document.redraw(id);
        self.layer = id;
        self.on_mask = false;
        self.text_edit = Some(TextEdit { layer: id, before, selection: (0, 0), turn_from: 0.0, anchor: Some(middle) });
        self.changed();
    }

    /// The text being typed (into a balloon) centred again on its anchor.
    fn recentre_text(&mut self) {
        let Some((id, Some(c))) = self.text_edit.as_ref().map(|t| (t.layer, t.anchor)) else { return };
        let dpi = self.document.dpi;
        let Some(t) = self.document.layer_mut(id).and_then(|l| l.text.as_mut()) else { return };
        let [x0, y0, x1, y1] = t.bounds(dpi);
        if [x0, y0, x1, y1].iter().all(|v| v.is_finite()) && x1 >= x0 && y1 >= y0 {
            t.x += c.x - (x0 + x1) / 2.0;
            t.y += c.y - (y0 + y1) / 2.0;
        }
        self.document.redraw(id);
    }

    /// The text being typed: its layer, its box's corner (canvas pixels) and its line height.
    pub fn editing_text(&self) -> Option<(LayerId, Vec2, f32, String)> {
        let te = self.text_edit.as_ref()?;
        let l = self.document.layer(te.layer)?;
        let t = l.text.as_ref()?;
        Some((te.layer, Vec2::new(t.x, t.y), t.size_px(self.document.dpi), t.text.clone()))
    }

    /// The box of the text being typed resized by its handle `k` (corners and sides clockwise from
    /// the top left) dragged to canvas point `p`: the side or corner follows, the opposite one
    /// stays, the lines wrap again (measured). A text that isn't a box has no handles.
    pub fn resize_editing_text(&mut self, k: u8, p: Vec2) -> bool {
        let pad = crate::ui::TEXT_BOX_PAD;
        let dpi = self.document.dpi;
        self.style_editing_text(|t| {
            let Some((w, h)) = t.frame_size() else { return };
            // a turned box: the pointer read in the box's own upright frame, and the box moved
            // after so that what didn't change stays where it shows
            let turn = t.turn();
            let pivot = t.pivot(dpi);
            let p = if turn != 0.0 {
                let (x, y) = t.upright_point(p.x, p.y, dpi);
                Vec2::new(x, y)
            } else {
                p
            };
            let (mut x0, mut y0, mut x1, mut y1) = (t.x, t.y, t.x + w, t.y + h);
            // the handles sit on the frame, a pad outside the box
            let (left, right) = (matches!(k, 0 | 6 | 7), matches!(k, 2..=4));
            let (top, bottom) = (matches!(k, 0..=2), matches!(k, 4..=6));
            if left {
                x0 = (p.x + pad).min(x1 - 1.0);
            }
            if right {
                x1 = (p.x - pad).max(x0 + 1.0);
            }
            if top {
                y0 = (p.y + pad).min(y1 - 1.0);
            }
            if bottom {
                y1 = (p.y - pad).max(y0 + 1.0);
            }
            if [x0, y0, x1, y1].iter().all(|v| v.is_finite()) {
                (t.x, t.y) = (x0, y0);
                t.frame = Some((x1 - x0, y1 - y0));
                if turn != 0.0 {
                    // (I - R)(old middle - new middle) keeps the unchanged sides in place
                    let now = t.pivot(dpi);
                    let (dx, dy) = (pivot.0 - now.0, pivot.1 - now.1);
                    let (sn, cs) = turn.sin_cos();
                    t.x += dx - (dx * cs - dy * sn);
                    t.y += dy - (dx * sn + dy * cs);
                }
            }
        })
    }

    /// The turning handle taken: the turn so far is kept to add the pointer's to.
    pub fn text_turn_begin(&mut self) {
        let turn = self.editing_text_box().map_or(0.0, TextBox::turn);
        if let Some(te) = self.text_edit.as_mut() {
            te.turn_from = turn;
        }
    }

    /// The text being typed turned by its handle, taken at canvas point `from` and now at `to`:
    /// by how far the pointer has gone round the box's middle (measured: the handle's own angle
    /// round it), any amount.
    pub fn turn_editing_text(&mut self, from: Vec2, to: Vec2) -> bool {
        let Some(base) = self.text_edit.as_ref().map(|t| t.turn_from) else { return false };
        let dpi = self.document.dpi;
        self.style_editing_text(|t| {
            let (cx, cy) = t.pivot(dpi);
            let (a0, a1) = ((from.y - cy).atan2(from.x - cx), (to.y - cy).atan2(to.x - cx));
            let mut angle = base + (a1 - a0);
            // kept within half a turn either way
            let tau = std::f32::consts::TAU;
            angle = (angle + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI;
            if angle.is_finite() && (from.x - cx).hypot(from.y - cy) > 0.5 && (to.x - cx).hypot(to.y - cy) > 0.5 {
                t.angle = angle;
            }
        })
    }

    /// The box of the text being typed as it shows: its corners (top left, top right, bottom
    /// right, bottom left, canvas pixels, `pad` outside it) and its turn.
    pub fn editing_text_corners(&self, pad: f32) -> Option<([Vec2; 4], f32)> {
        let t = self.editing_text_box()?;
        Some((t.corners(self.document.dpi, pad).map(|(x, y)| Vec2::new(x, y)), t.turn()))
    }

    /// "Wrap text at frame" for the text being typed: off, its lines run as typed and its box
    /// fits them; on again, the box holds them as they lie (measured; down the page alike). A
    /// text round a circle has none.
    pub fn set_editing_text_wrap(&mut self, on: bool) -> bool {
        let dpi = self.document.dpi;
        self.style_editing_text(|t| {
            if t.circle.is_some() {
                return;
            }
            if on && t.frame.is_none() {
                let [x0, y0, x1, y1] = t.bounds(dpi);
                if [x0, y0, x1, y1].iter().all(|v| v.is_finite()) && x1 > x0 && y1 > y0 {
                    (t.x, t.y) = (x0, y0);
                    t.frame = Some((x1 - x0, y1 - y0));
                }
            } else if !on {
                t.frame = None;
            }
        })
    }

    /// Circular text for the text being typed: on, it is set round a circle about its own point:
    /// the first time with the tool's radius, direction and spacing and a stretch as its
    /// alignment sets it, after that as it was (its box's wrapping left aside); off, across again.
    pub fn set_editing_text_circular(&mut self, on: bool) -> bool {
        let tool = match self.tools.op() {
            Some(OpSettings::Text(t)) => t.clone(),
            _ => craftstudiopaint_engine::optools::text_defaults(),
        };
        self.style_editing_text(|t| match (on, t.circle) {
            (true, None) => {
                let (align, vertical) = (t.align, t.vertical);
                t.circle = t.circle_kept.take().or_else(|| {
                    Some(craftstudiopaint_engine::text::TextCircle::new(
                        tool.radius,
                        tool.clockwise,
                        tool.even,
                        align,
                        vertical,
                    ))
                });
            }
            (false, Some(_)) => t.circle_kept = t.circle.take(),
            _ => {}
        })
    }

    /// The circle of the text being typed changed by `f` (none when it isn't round one).
    pub fn edit_editing_text_circle(&mut self, f: impl FnOnce(&mut craftstudiopaint_engine::text::TextCircle)) -> bool {
        self.style_editing_text(|t| {
            if let Some(c) = t.circle.as_mut() {
                f(c);
            }
        })
    }

    /// The text being typed round a circle: its circle's middle and radius, and the start and end
    /// of its stretch, canvas pixels as they show.
    pub fn editing_text_circle(&self) -> Option<(Vec2, f32, Vec2, Vec2)> {
        let t = self.editing_text_box()?;
        let c = t.circle?;
        let dpi = self.document.dpi;
        let show = |(x, y): (f32, f32)| {
            let (x, y) = if t.turn() != 0.0 { t.turned_point(x, y, dpi) } else { (x, y) };
            Vec2::new(x, y)
        };
        let ends = [c.start, c.end].map(|a| show(c.point(t.x, t.y, a.to_radians(), 0.0)));
        Some((show((t.x, t.y)), c.r(), ends[0], ends[1]))
    }

    /// The start (`k` 0) or the end (1) of the stretch of the circle the text being typed is set
    /// on dragged to canvas point `p`: to the pointer's angle round the circle's middle, whole
    /// degrees.
    pub fn drag_editing_text_arc(&mut self, k: u8, p: Vec2) -> bool {
        let dpi = self.document.dpi;
        let Some(t) = self.editing_text_box() else { return false };
        let (x, y) = if t.turn() != 0.0 { t.upright_point(p.x, p.y, dpi) } else { (p.x, p.y) };
        let (dx, dy) = (x - t.x, y - t.y);
        if dx.hypot(dy) < 0.5 {
            return false;
        }
        let a = dx.atan2(-dy).to_degrees().round();
        self.edit_editing_text_circle(|c| if k == 0 { c.start = a } else { c.end = a })
    }

    /// The caret's line in the text being typed (nothing selected), canvas pixels as it shows.
    pub fn editing_text_caret(&self) -> Option<(Vec2, Vec2)> {
        let (a, _) = self.text_selection().filter(|(a, b)| a == b)?;
        let ((x0, y0), (x1, y1)) = self.editing_text_box()?.caret(a, self.document.dpi);
        Some((Vec2::new(x0, y0), Vec2::new(x1, y1)))
    }

    /// The text being typed, as it is set.
    pub fn editing_text_box(&self) -> Option<&TextBox> {
        let te = self.text_edit.as_ref()?;
        self.document.layer(te.layer)?.text.as_ref()
    }

    /// The box the text being typed fills on the canvas (x0, y0, x1, y1, canvas pixels).
    pub fn editing_text_bounds(&self) -> Option<[f32; 4]> {
        self.editing_text_box().map(|t| t.bounds(self.document.dpi))
    }

    /// Changes how the text being typed is set (its font, size, alignment or direction): that
    /// text alone, the tool's settings staying as they are (measured).
    pub fn style_editing_text(&mut self, f: impl FnOnce(&mut TextBox)) -> bool {
        let Some(id) = self.text_edit.as_ref().map(|t| t.layer) else { return false };
        let dpi = self.document.dpi;
        let Some(t) = self.document.layer_mut(id).and_then(|l| l.text.as_mut()) else { return false };
        let before = t.clone();
        f(t);
        if *t == before {
            return false;
        }
        // its look changed in place (not its box, turn or place): a turned text keeps its own
        // point where it shows
        if (t.x, t.y, t.frame, t.angle) == (before.x, before.y, before.frame, before.angle) {
            keep_turned_corner(&before, t, dpi);
        }
        self.document.redraw(id);
        self.recentre_text();
        self.changed();
        true
    }

    /// The text being typed now reads `text`.
    pub fn set_editing_text(&mut self, text: &str) -> bool {
        let Some(id) = self.text_edit.as_ref().map(|t| t.layer) else { return false };
        let dpi = self.document.dpi;
        let Some(l) = self.document.layer_mut(id) else { return false };
        let Some(t) = l.text.as_mut().filter(|t| t.text != text) else { return false };
        let before = t.clone();
        // the characters kept keep their own styles; those typed take the one before's
        t.replace_text(text);
        // a turned text grows from its own point, which stays where it shows (a balloon's is
        // centred again below)
        keep_turned_corner(&before, t, dpi);
        // a balloon layer takes its text's name once the text is done (measured)
        if l.kind != LayerKind::Balloon {
            l.name = t.name();
        }
        self.document.redraw(id);
        self.recentre_text();
        self.changed();
        true
    }

    /// The characters selected in the typing field changed (from, to, in characters).
    pub fn set_text_selection(&mut self, from: usize, to: usize) {
        let n = self.editing_text_box().map_or(0, |t| t.text.chars().count());
        let Some(te) = self.text_edit.as_mut() else { return };
        let sel = (from.min(to).min(n), from.max(to).min(n));
        if te.selection != sel {
            te.selection = sel;
            self.mark_changed();
        }
    }

    /// Characters selected on the canvas (a drag over the text being typed) from place `a` to
    /// `b`: the typing field is told to select them too.
    fn select_text_from_canvas(&mut self, a: usize, b: usize) {
        let n = self.editing_text_box().map_or(0, |t| t.text.chars().count());
        let Some(te) = self.text_edit.as_mut() else { return };
        let sel = (a.min(b).min(n), a.max(b).min(n));
        if te.selection != sel {
            te.selection = sel;
            self.text_select_version = self.text_select_version.wrapping_add(1);
            self.mark_changed();
        }
    }

    /// A character typed into the text being typed from the text list (none: Backspace): it
    /// takes the selection's place, or goes at the caret; the caret after it.
    pub fn type_into_editing_text(&mut self, c: Option<char>) -> bool {
        let Some((a, b)) = self.text_selection() else { return false };
        let Some(text) = self.editing_text_box().map(|t| t.text.clone()) else { return false };
        let chars: Vec<char> = text.chars().collect();
        let (a, b) = (a.min(chars.len()), b.min(chars.len()));
        let (from, to, caret) = match c {
            Some(_) => (a, b, a + 1),
            None if a < b => (a, b, a),
            None if a > 0 => (a - 1, a, a - 1),
            None => return false,
        };
        let mut out: String = chars.iter().take(from).collect();
        out.extend(c);
        out.extend(chars.iter().skip(to));
        if !self.set_editing_text(&out) {
            return false;
        }
        self.select_text_from_canvas(caret, caret);
        // the field follows even when the place is the same
        self.text_select_version = self.text_select_version.wrapping_add(1);
        true
    }

    /// Counts the selections made on the canvas (the apps' fields follow each new one).
    pub fn text_select_version(&self) -> u64 {
        self.text_select_version
    }

    /// The characters selected in the text being typed (from, to; equal: nothing selected).
    pub fn text_selection(&self) -> Option<(usize, usize)> {
        self.text_edit.as_ref().map(|t| t.selection)
    }

    /// The boxes of the selected characters of the text being typed, canvas pixels (x0, y0, x1,
    /// y1).
    pub fn text_selection_boxes(&self) -> Vec<[f32; 4]> {
        let Some((a, b)) = self.text_selection().filter(|(a, b)| a != b) else { return Vec::new() };
        self.editing_text_box().map_or_else(Vec::new, |t| t.char_boxes(a, b, self.document.dpi))
    }

    /// Whether style `which` (0 bold, 1 italic, 2 underline, 3 strike) is on for the selected
    /// characters of the text being typed (nothing selected: the whole text).
    pub fn text_style_on(&self, which: u8) -> Option<bool> {
        let (a, b) = self.text_selection()?;
        self.editing_text_box().map(|t| t.style_on(a, b, which))
    }

    /// Turns style `which` on or off for the selected characters of the text being typed, or the
    /// whole text when nothing is selected (measured).
    pub fn set_text_style(&mut self, which: u8, on: bool) -> bool {
        let Some((a, b)) = self.text_selection() else { return false };
        self.style_editing_text(|t| t.set_style(a, b, which, on))
    }

    /// The selected characters of the text being typed and the reading over exactly them (empty
    /// without one), as Reading setting shows them; none with nothing selected or round a circle.
    pub fn editing_reading(&self) -> Option<(String, String)> {
        let (a, b) = self.text_selection().filter(|(a, b)| a != b)?;
        let t = self.editing_text_box().filter(|t| t.circle.is_none())?;
        let target: String = t.text.chars().skip(a).take(b - a).collect();
        Some((target, t.reading_over(a, b).map_or_else(String::new, |r| r.text.clone())))
    }

    /// The selected characters of the text being typed read `text` (empty: their readings go),
    /// a new reading set as the text tool sets new ones.
    pub fn set_editing_reading(&mut self, text: &str) -> bool {
        let Some((a, b)) = self.text_selection().filter(|(a, b)| a != b) else { return false };
        let like = match self.tools().op() {
            Some(OpSettings::Text(t)) => t.reading.clone(),
            _ => craftstudiopaint_engine::text::Reading::new(0, 0, ""),
        };
        let kept = self.editing_text_box().and_then(|t| t.reading_over(a, b)).cloned();
        self.style_editing_text(|t| {
            // a reading typed again keeps its own look
            t.set_reading(a, b, text, kept.as_ref().unwrap_or(&like));
        })
    }

    /// The text is done: it stays as one undo step (an empty one goes).
    pub fn text_commit(&mut self) -> bool {
        self.step_name = None;
        let Some(te) = self.text_edit.take() else { return false };
        let empty =
            self.document.layer(te.layer).and_then(|l| l.text.as_ref()).is_none_or(|t| t.text.trim().is_empty());
        if empty {
            self.restore(te.before);
            return false;
        }
        if let Some(l) = self.document.layer_mut(te.layer)
            && l.kind == LayerKind::Balloon
            && l.texts.is_empty()
            && let Some(name) = l.text.as_ref().map(TextBox::name)
        {
            // measured: the layer keeps its first text's name
            l.name = name;
        }
        self.record(te.before);
        true
    }

    /// The text is called off: it and its layer go.
    pub fn text_cancel(&mut self) -> bool {
        let Some(te) = self.text_edit.take() else { return false };
        self.restore(te.before);
        true
    }
}

/// A turned text whose box changed from `before`'s: moved so that its own point (where it was
/// pressed: the layout turns about it) stays where it shows, though the box's middle it is drawn
/// turned about moves.
fn keep_turned_corner(before: &TextBox, t: &mut TextBox, dpi: u32) {
    let turn = t.turn();
    if turn == 0.0 || before.turn() != turn {
        return;
    }
    let (p0, p1) = (before.pivot(dpi), t.pivot(dpi));
    let (dx, dy) = (p0.0 - p1.0, p0.1 - p1.1);
    if !(dx.is_finite() && dy.is_finite()) {
        return;
    }
    // (I - R)(old middle - new middle)
    let (sn, cs) = turn.sin_cos();
    t.x += dx - (dx * cs - dy * sn);
    t.y += dy - (dx * sn + dy * cs);
}

/// `points` steadied as the brushes' stabilization steadies a pen: each the mean of the `level`
/// points round it (measured on strokes), the ends kept.
fn steadied(points: &[Vec2], level: usize) -> Vec<Vec2> {
    if level <= 1 || points.len() < 3 {
        return points.to_vec();
    }
    let half = level / 2;
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (i.saturating_sub(half), (i + half).min(n - 1));
            let span = points.get(a..=b).unwrap_or_default();
            let k = span.len().max(1) as f32;
            let sum = span.iter().fold(Vec2::ZERO, |s, p| Vec2::new(s.x + p.x, s.y + p.y));
            Vec2::new(sum.x / k, sum.y / k)
        })
        .collect()
}

/// The corners of the box from `a` to `b`.
fn corners(a: Vec2, b: Vec2) -> Vec<Vec2> {
    vec![Vec2::new(a.x, a.y), Vec2::new(b.x, a.y), Vec2::new(b.x, b.y), Vec2::new(a.x, b.y)]
}

/// `r` kept where `sel` selects it (where it doesn't, with `outside`), by how much.
pub(super) fn masked(r: &Raster, sel: &Selection, outside: bool) -> Raster {
    let mut out = r.clone();
    if !outside {
        // nothing is selected off the canvas
        out.drop_off();
    }
    let (cols, rows) = r.grid();
    for ty in 0..rows {
        for tx in 0..cols {
            if r.tile(tx, ty).is_none() {
                continue;
            }
            let Some(tile) = out.tile_mut(tx, ty) else { continue };
            for (i, p) in tile.px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = ((tx * TILE + i as u32 % TILE) as i32, (ty * TILE + i as u32 / TILE) as i32);
                let s = u32::from(sel.at(x, y));
                let k = if outside { 255 - s } else { s };
                if k < 255 {
                    *p = p.map(|v| ((u32::from(v) * k + 127) / 255) as u8);
                }
            }
        }
    }
    out.drop_clear_tiles();
    out
}

/// A mask hiding what `sel` doesn't select.
fn hidden_outside(sel: &Selection) -> Raster {
    let (w, h) = sel.size();
    let mut r = Raster::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let a = 255 - sel.at(x as i32, y as i32);
            if a > 0 {
                r.set_pixel(x, y, [0, 0, 0, a]);
            }
        }
    }
    r.drop_clear_tiles();
    r
}

/// Lays `cover` in the colour in use: `colour`, or the clear colour (`clear`) taking pixels away.
/// The points a line is tested by against a selection: each point of its path, and between two
/// of them `n - 1` more evenly along the piece, `n` its length rounded (none under 2).
fn path_samples(path: &[craftstudiopaint_engine::stroke::PathPoint]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = path.iter().map(|p| Vec2::new(p.x, p.y)).collect();
    for w in path.windows(2) {
        if let [a, b] = w {
            let n = (b.x - a.x).hypot(b.y - a.y).round() as u32;
            if n >= 2 {
                out.extend((1..n).map(|k| {
                    let t = k as f32 / n as f32;
                    Vec2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
                }));
            }
        }
    }
    out
}

/// With the clear colour on a layer whose transparent pixels are locked and the preference that
/// paints it white (`white`), the cover is laid in opaque white instead (read: the fill tools).
#[allow(clippy::too_many_arguments)]
fn lay_cover(
    clear: bool,
    white: bool,
    pixels: &mut Raster,
    cover: &Cover,
    colour: Rgba,
    opacity: f32,
    keep: bool,
    sel: Option<&Selection>,
) -> IRect {
    if clear && keep && white {
        flood::apply_cover(pixels, cover, Rgba::WHITE, opacity, keep, sel)
    } else if clear {
        flood::clear_cover(pixels, cover, opacity, keep, sel)
    } else {
        flood::apply_cover(pixels, cover, colour, opacity, keep, sel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{PenState, Viewport};
    use craftstudiopaint_engine::document::Document;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(200, 100, 72));
        // one screen pixel a canvas pixel: the canvas at the window's top left
        e.set_viewport(Viewport { width: 200.0, height: 100.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        e
    }

    /// Takes tool `name`'s sub tool `sub` in hand.
    fn take(e: &mut Editor, name: &str, sub: usize) {
        let here = e.tools().tool().is_some_and(|t| t.name == name);
        assert!(here || e.select_tool_named(name), "{name}");
        e.tools_mut().select_sub_tool(sub);
    }

    fn drag(e: &mut Editor, from: (f32, f32), to: (f32, f32)) -> bool {
        let at = |p: (f32, f32)| e.to_screen().apply(Vec2::new(p.0, p.1));
        let (a, b) = (at(from), at(to));
        let began = e.stroke_begin(a, PenState::new(1.0, 0.0));
        e.stroke_to(b, PenState::new(1.0, 0.01));
        e.stroke_end();
        began
    }

    fn selected(e: &Editor) -> usize {
        e.selection().map_or(0, |s| s.selection.cover().iter().filter(|v| **v >= 128).count())
    }

    #[test]
    fn a_selection_layer_is_the_read_green_at_the_preferences_opacity() {
        // read: the layer colour #008000; the opacity the preference's percent in 256ths, cut down
        assert_eq!(SELECTION_LAYER_COLOUR.rgb_hex(), 0x008000);
        assert_eq!(selection_layer_opacity(50), 0.5);
        assert_eq!(selection_layer_opacity(33), 84.0 / 256.0);
        assert_eq!(selection_layer_opacity(100), 1.0);
        let mut e = editor();
        take(&mut e, "Selection area", 1);
        drag(&mut e, (20.0, 20.0), (60.0, 50.0));
        e.set_prefs(crate::prefs::Prefs { selection_opacity: 33, ..e.prefs().clone() });
        assert!(e.to_selection_layer());
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!((l.opacity, l.colour.main.rgb_hex()), (84.0 / 256.0, 0x008000));
        // Quick Mask is made by the same builder: red at the same opacity
        assert!(e.toggle_quick_mask());
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!((l.name.as_str(), l.opacity, l.colour.main.rgb_hex()), ("Quick Mask", 84.0 / 256.0, 0xFF0000));
    }

    #[test]
    fn a_selection_kept_as_a_layer_comes_back_as_the_selection() {
        let mut e = editor();
        let below = e.layer();
        take(&mut e, "Selection area", 1);
        drag(&mut e, (20.0, 20.0), (60.0, 50.0));
        let area = selected(&e);
        assert!(area > 1000);
        let steps = e.history_done();
        // kept as "Selection 1" above, chosen, its area green at 50 %; the selection stays
        assert!(e.to_selection_layer());
        let id = e.layer();
        let l = e.document().layer(id).unwrap();
        assert!(l.selection && l.name == "Selection 1" && id != below);
        assert!(l.colour.on && l.colour.main == SELECTION_LAYER_COLOUR && l.opacity == 0.5);
        assert!(l.pixels.pixel(30, 30)[3] == 255 && l.pixels.pixel(100, 80)[3] == 0);
        assert_eq!((selected(&e), e.history_done()), (area, steps + 1));
        assert!(e.on_selection_layer());
        // a second one numbered on
        e.to_selection_layer();
        assert_eq!(e.document().layer(e.layer()).unwrap().name, "Selection 2");
        // let go, then back from the first layer, which stays
        e.deselect();
        e.select_layer(id);
        assert!(e.selection_layer_to_selection());
        assert_eq!(selected(&e), area);
        assert!(e.document().layer(id).is_some());
        // read: with no selection layer picked, the shown ones give theirs; none shown, none
        e.deselect();
        e.select_layer(below);
        assert!(!e.on_selection_layer() && e.can_selection_layer_to_selection());
        assert!(e.selection_layer_to_selection());
        assert_eq!(selected(&e), area);
        let second = e.document().layers.iter().find(|l| l.name == "Selection 2").map(|l| l.id).unwrap();
        for l in [id, second] {
            assert!(e.set_layer_visible(l, false));
        }
        assert!(!e.can_selection_layer_to_selection() && !e.selection_layer_to_selection());
    }

    #[test]
    fn the_eyedropper_takes_the_picture_without_the_selection_layers() {
        // read: the eyedropper's render lays no selection layer over the picture; the canvas does
        let mut e = editor();
        e.select_all();
        assert!(e.to_selection_layer());
        let id = e.layer();
        let at = e.to_screen().apply(Vec2::new(10.0, 10.0));
        let (seen, shown) = (e.colour_under(at), e.colour_shown(at, 0x000000));
        assert!(e.set_layer_visible(id, false));
        assert_eq!(e.colour_under(at), seen, "the same with it hidden");
        assert_ne!(e.colour_shown(at, 0x000000), shown, "the canvas shows it");
    }

    #[test]
    fn vector_lines_are_picked_by_the_selection_they_overlap_or_lie_in() {
        let mut e = editor();
        e.add_vector_layer();
        e.select_tool_named("Pen");
        let at = |e: &Editor, p: (f32, f32)| e.to_screen().apply(Vec2::new(p.0, p.1));
        // three lines across: at y 20 from x 10 to 40, at y 50 from 10 to 190, at y 80 from 150 to 190
        for (y, x0, x1) in [(20.0, 10.0, 40.0), (50.0, 10.0, 190.0), (80.0, 150.0, 190.0)] {
            let (a, b) = (at(&e, (x0, y)), at(&e, (x1, y)));
            e.stroke_begin_as(a, PenState::new(1.0, 0.0), false);
            for k in 1..=20 {
                e.stroke_to(a.lerp(b, k as f32 / 20.0), PenState::new(1.0, f64::from(k) * 0.01));
            }
            e.stroke_end();
        }
        assert_eq!(e.document().layer(e.layer()).unwrap().strokes.len(), 3);
        // nothing selected: not offered
        assert!(!e.can_select_vectors());
        take(&mut e, "Selection area", 1);
        drag(&mut e, (0.0, 0.0), (100.0, 60.0));
        assert!(e.can_select_vectors());
        let steps = e.history_done();
        // wholly inside: only the short line; the selection stays, no step
        assert!(e.select_vectors(true));
        assert_eq!(e.picked().map(|p| p.lines.clone()), Some(vec![0]));
        assert!(e.selection().is_some() && e.history_done() == steps);
        // overlapping: the long line too, not the third
        assert!(e.select_vectors(false));
        assert_eq!(e.picked().map(|p| p.lines.clone()), Some(vec![0, 1]));
    }

    #[test]
    fn a_vector_line_is_tested_along_its_pieces_on_pixels_at_least_half_selected() {
        // a two-point line from (10, 50) to (190, 50): its middle crosses the selection though
        // neither end does; a selection only a quarter on counts for nothing
        let mut e = editor();
        e.add_vector_layer();
        e.select_tool_named("Pen");
        let at = |e: &Editor, p: (f32, f32)| e.to_screen().apply(Vec2::new(p.0, p.1));
        e.stroke_begin_as(at(&e, (10.0, 50.0)), PenState::new(1.0, 0.0), false);
        e.stroke_to(at(&e, (190.0, 50.0)), PenState::new(1.0, 0.01));
        e.stroke_end();
        let id = e.layer();
        if let Some(l) = e.document.layer_mut(id)
            && let Some(s) = l.strokes.first_mut()
        {
            let mut line = (**s).clone();
            line.path.truncate(1);
            let mut end = line.path[0];
            end.x = 190.0;
            line.path.push(end);
            *s = std::sync::Arc::new(line);
        }
        let (w, h) = e.canvas_size();
        let band = |v: u8| {
            let cover: Vec<u8> = (0..h)
                .flat_map(|y| (0..w).map(move |x| if (90..110).contains(&x) && (40..60).contains(&y) { v } else { 0 }))
                .collect();
            Selection::from_cover(w, h, cover)
        };
        e.change_selection(band(128));
        assert!(e.select_vectors(false), "the piece's middle on the selection");
        e.unpick();
        e.change_selection(band(127));
        assert!(!e.select_vectors(false), "under half selected: nothing");
    }

    #[test]
    fn the_magnetic_lasso_snaps_its_presses_onto_vector_lines() {
        let mut e = Editor::new(Document::new(600, 600, 72));
        e.set_viewport(Viewport { width: 600.0, height: 600.0, density: 1.0, insets: [0.0; 4] });
        e.actual_size();
        // a vector line across at y 50
        e.add_vector_layer();
        e.select_tool_named("Pen");
        let at = |e: &Editor, p: (f32, f32)| e.to_screen().apply(Vec2::new(p.0, p.1));
        let (a, b) = (at(&e, (10.0, 50.0)), at(&e, (190.0, 50.0)));
        e.stroke_begin_as(a, PenState::new(1.0, 0.0), false);
        for k in 1..=60 {
            e.stroke_to(a.lerp(b, k as f32 / 60.0), PenState::new(1.0, f64::from(k) * 0.01));
        }
        e.stroke_end();
        // the magnetic lasso: the last sub tool, several presses (measured)
        let n = e.tools().group().map_or(0, |g| g.sub_tools.len());
        assert!(e.select_tool_named("Selection area"));
        let n = e.tools().group().map_or(n, |g| g.sub_tools.len());
        e.tools_mut().select_sub_tool(n - 1);
        assert!(matches!(e.tools().op(), Some(OpSettings::Select(s)) if s.magnetic && s.lasso_multi));
        let press = |e: &mut Editor, p: (f32, f32), t: f64| {
            let q = at(e, p);
            e.stroke_begin(q, PenState::new(1.0, t));
            e.stroke_end();
        };
        // two presses 12 px over the line go onto it, the edge between follows it; two far below
        // stay where pressed; a press on the first corner closes
        press(&mut e, (40.0, 38.0), 0.0);
        press(&mut e, (160.0, 38.0), 1.0);
        assert!(matches!(e.job_overlay(), Some(Overlay { solid: Some(LASSO_LINE), .. })));
        press(&mut e, (160.0, 300.0), 2.0);
        press(&mut e, (40.0, 300.0), 3.0);
        let first = e.job_overlay().and_then(|o| o.points.first().copied()).expect("corners");
        assert!((first.y - 50.0).abs() < 1.0, "snapped: {first:?}");
        press(&mut e, (first.x, first.y), 4.0);
        let sel = e.selection().expect("selected").selection.clone();
        let cover = sel.cover();
        let at_px = |x: usize, y: usize| cover.get(y * 600 + x).copied().unwrap_or(0);
        assert!(at_px(100, 60) > 128 && at_px(100, 45) < 128, "from the line down");
    }

    #[test]
    fn rectangles_and_ellipses_select_and_keys_add_or_take_away() {
        let mut e = editor();
        take(&mut e, "Selection area", 1);
        assert!(drag(&mut e, (10.0, 10.0), (50.0, 40.0)));
        assert_eq!(selected(&e), 40 * 30);
        assert_eq!(e.selection().unwrap().bounds, IRect::new(10, 10, 50, 40));
        // Shift adds a second one, Alt takes a part away
        e.set_held(true, false);
        drag(&mut e, (100.0, 10.0), (110.0, 20.0));
        // Shift squares the shape too: 10 × 10
        assert_eq!(selected(&e), 40 * 30 + 100);
        e.set_held(false, true);
        drag(&mut e, (10.0, 10.0), (30.0, 40.0));
        assert_eq!(selected(&e), 20 * 30 + 100);
        e.set_held(false, false);
        // each change undoes, the last undo bringing back nothing selected
        assert!(e.undo() && selected(&e) == 40 * 30 + 100);
        assert!(e.undo() && e.undo() && e.selection().is_none());
        // a press without a drag lets go
        drag(&mut e, (10.0, 10.0), (50.0, 40.0));
        drag(&mut e, (5.0, 5.0), (5.0, 5.0));
        assert!(e.selection().is_none() && e.can_reselect());
        assert!(e.reselect() && selected(&e) == 1200);
        // an ellipse, smoothed
        take(&mut e, "Selection area", 2);
        drag(&mut e, (100.0, 0.0), (200.0, 100.0));
        let n = selected(&e) as f32;
        assert!((n - std::f32::consts::PI * 2500.0).abs() < 60.0, "{n}");
    }

    #[test]
    fn the_lasso_and_the_polyline_select_what_they_go_round() {
        let mut e = editor();
        take(&mut e, "Selection area", 0);
        let at = |e: &Editor, x: f32, y: f32| e.to_screen().apply(Vec2::new(x, y));
        let a = at(&e, 10.0, 10.0);
        e.stroke_begin(a, PenState::new(1.0, 0.0));
        for (x, y) in [(50.0, 10.0), (50.0, 50.0), (10.0, 50.0)] {
            let p = at(&e, x, y);
            e.stroke_to(p, PenState::new(1.0, 0.0));
        }
        e.stroke_end();
        let n = selected(&e);
        assert!((1550..=1650).contains(&n), "{n}");
        // the polyline: a corner a press, closed on the first corner
        e.deselect();
        take(&mut e, "Selection area", 3);
        for (i, (x, y)) in [(10.0, 10.0), (60.0, 10.0), (60.0, 60.0), (10.0, 60.0)].into_iter().enumerate() {
            let p = at(&e, x, y);
            assert!(e.stroke_begin(p, PenState::new(1.0, i as f64)));
            e.stroke_end();
            assert!(e.drawing_polyline() && e.selection().is_none());
        }
        assert_eq!(e.job_overlay().unwrap().points.len(), 5);
        let first = at(&e, 11.0, 11.0);
        assert!(!e.stroke_begin(first, PenState::new(1.0, 9.0)));
        assert!(!e.drawing_polyline());
        assert_eq!(selected(&e), 50 * 50);
        // Esc calls one off
        let p = at(&e, 5.0, 5.0);
        e.stroke_begin(p, PenState::new(1.0, 20.0));
        assert!(e.cancel_job() && !e.drawing_polyline());
    }

    #[test]
    fn outline_selection_draws_a_frame_of_its_width_in_the_main_colour() {
        let mut e = editor();
        let o = Outline { width: 10.0, place: BorderPlace::Inside, round: false, smooth: false, at_edge: false };
        assert!(!e.outline_selection(&o), "nothing selected");
        e.add_layer();
        take(&mut e, "Selection area", 1);
        drag(&mut e, (50.0, 20.0), (80.0, 50.0));
        assert_eq!(selected(&e), 30 * 30);
        e.set_colour(Rgba::BLACK);
        assert!(e.outline_selection(&o));
        let opaque = |e: &Editor| {
            let l = e.document().layer(e.layer()).unwrap();
            (0..100)
                .flat_map(|y| (0..200).map(move |x| (x, y)))
                .filter(|(x, y)| l.pixels.pixel(*x, *y)[3] == 255)
                .count()
        };
        assert_eq!(opaque(&e), 30 * 30 - 10 * 10);
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!((l.pixels.pixel(50, 20)[3], l.pixels.pixel(65, 35)[3], l.pixels.pixel(49, 35)[3]), (255, 0, 0));
        // outside the selection too: the line is not kept inside it
        assert!(e.outline_selection(&Outline { width: 3.0, place: BorderPlace::Outside, ..o }));
        assert_eq!(opaque(&e), 36 * 36 - 10 * 10);
        assert_eq!(selected(&e), 30 * 30);
    }

    #[test]
    fn outline_selections_width_is_whole_pixels_the_odd_one_inside() {
        // read: 2.5 px goes as 3, on the border one outside and two inside
        let mut e = editor();
        e.add_layer();
        take(&mut e, "Selection area", 1);
        drag(&mut e, (50.0, 20.0), (80.0, 50.0));
        e.set_colour(Rgba::BLACK);
        let o = Outline { width: 2.5, place: BorderPlace::Centre, round: false, smooth: false, at_edge: false };
        assert!(e.outline_selection(&o));
        let l = e.document().layer(e.layer()).unwrap();
        let opaque = (0..100)
            .flat_map(|y| (0..200).map(move |x| (x, y)))
            .filter(|(x, y)| l.pixels.pixel(*x, *y)[3] == 255)
            .count();
        assert_eq!(opaque, 32 * 32 - 26 * 26);
        assert_eq!((l.pixels.pixel(49, 35)[3], l.pixels.pixel(48, 35)[3], l.pixels.pixel(51, 35)[3]), (255, 0, 255));
    }

    #[test]
    fn outline_selection_on_a_vector_layer_adds_a_closed_line_round_the_selection() {
        let mut e = editor();
        let id = e.add_vector_layer();
        take(&mut e, "Selection area", 1);
        drag(&mut e, (50.0, 20.0), (80.0, 50.0));
        e.set_colour(Rgba::from_rgb_hex(0xFF0000));
        let o = Outline { width: 4.0, place: BorderPlace::Outside, round: false, smooth: false, at_edge: false };
        assert!(e.outline_selection(&o));
        let l = e.document().layer(id).unwrap();
        assert_eq!(l.strokes.len(), 1);
        let s = &l.strokes[0];
        let at: Vec<(f32, f32)> = s.path.iter().map(|p| (p.x, p.y)).collect();
        // 2 px out from the edge (the line's middle), closed, a corner at every turn
        assert_eq!(at, vec![(48.0, 18.0), (82.0, 18.0), (82.0, 52.0), (48.0, 52.0), (48.0, 18.0)]);
        assert_eq!((s.settings.size_px(), s.colour.rgb_hex(), s.corners.len()), (4.0, 0xFF0000, 5));
        // its lines are splines
        assert_eq!(s.curve, craftstudiopaint_engine::vector::CurveKind::Spline);
        // drawn: the line covers 46..50 above the top, nothing inside the selection
        assert_eq!((l.pixels.pixel(65, 17)[3], l.pixels.pixel(65, 35)[3], l.pixels.pixel(65, 21)[3]), (255, 0, 0));
        // inside: in by half the width; one undo takes it off
        assert!(e.outline_selection(&Outline { place: BorderPlace::Inside, ..o }));
        let l = e.document().layer(id).unwrap();
        assert_eq!((l.strokes[1].path[0].x, l.strokes[1].path[0].y), (52.0, 22.0));
        assert!(e.undo());
        assert_eq!(e.document().layer(id).unwrap().strokes.len(), 1);
    }

    #[test]
    fn strokes_fill_and_clear_keep_inside_the_selection() {
        let mut e = editor();
        e.add_layer();
        take(&mut e, "Selection area", 1);
        drag(&mut e, (0.0, 0.0), (100.0, 100.0));
        // the pen across the whole canvas paints only the left half
        take(&mut e, "Pen", 0);
        drag(&mut e, (5.0, 50.0), (195.0, 50.0));
        let l = e.document().layer(e.layer()).unwrap();
        assert!(l.pixels.pixel(50, 50)[3] > 200 && l.pixels.pixel(150, 50)[3] == 0);
        // fill: the selection only; delete outside clears the rest, delete clears inside
        assert!(e.fill_layer(Rgba::BLACK));
        let l = e.document().layer(e.layer()).unwrap();
        assert_eq!((l.pixels.pixel(10, 10)[3], l.pixels.pixel(150, 10)[3]), (255, 0));
        assert!(e.paste_selected(false));
        let copy = e.document().layer(e.layer()).unwrap();
        assert_eq!((copy.pixels.pixel(10, 10)[3], copy.pixels.pixel(150, 10)[3]), (255, 0));
        assert!(e.clear_selected(false));
        assert!(e.document().layer(e.layer()).unwrap().pixels.is_clear());
        assert!(e.invert_selection() && selected(&e) == 100 * 100);
        assert!(e.expand_selection(10.0, false) && selected(&e) == 110 * 100);
        assert!(e.shrink_selection(10.0, false, true) && selected(&e) == 90 * 80);
        assert!(e.tone_from_selection());
        let tone = e.document().layer(e.layer()).unwrap();
        assert!(tone.mask.as_ref().is_some_and(|m| m.hidden.pixel(0, 0)[3] == 255 && m.hidden.pixel(150, 50)[3] == 0));
    }

    #[test]
    fn convert_to_drawing_color_recolours_the_layer_as_one_step() {
        let mut e = editor();
        let id = e.add_layer();
        if let Some(l) = e.document.layer_mut(id) {
            l.pixels.set_pixel(5, 5, [0, 0, 0, 255]);
            l.pixels.set_pixel(6, 5, [20, 20, 20, 102]);
        }
        e.set_colour(Rgba::from_rgb_hex(0x00FF00));
        assert!(e.to_drawing_colour());
        let px = |e: &Editor, x| e.document().layer(id).unwrap().pixels.pixel(x, 5);
        assert_eq!((px(&e, 5), px(&e, 6), px(&e, 7)), ([0, 255, 0, 255], [0, 102, 0, 102], [0; 4]));
        // one undo step brings the black back
        assert!(e.undo());
        assert_eq!(px(&e, 5), [0, 0, 0, 255]);
        // a locked layer isn't changed
        if let Some(l) = e.document.layer_mut(id) {
            l.locked = true;
        }
        assert!(!e.to_drawing_colour());
    }

    #[test]
    fn convert_to_drawing_color_recolours_a_vector_layers_lines() {
        use craftstudiopaint_engine::stroke::PathPoint;
        let mut e = editor();
        let id = e.add_vector_layer();
        let p = |x: f32| PathPoint {
            x,
            y: 20.0,
            pressure: 1.0,
            tilt: 1.0,
            azimuth: 0.0,
            twist: 0.0,
            time: 0.0,
            speed: 0.0,
            scale: 1.0,
            opacity: 1.0,
        };
        let line = craftstudiopaint_engine::vector::VectorStroke {
            path: vec![p(10.0), p(60.0)],
            pins: vec![],
            corners: vec![],
            fitted: false,
            settings: std::sync::Arc::new(craftstudiopaint_engine::subtool::BrushSettings::round(4.0)),
            colour: Rgba::BLACK,
            sub: Rgba::BLACK,
            zoom: 1.0,
            seed: 1,
            curve: Default::default(),
            held: None,
        };
        if let Some(l) = e.document.layer_mut(id) {
            l.strokes = vec![std::sync::Arc::new(line)];
        }
        e.document.redraw(id);
        e.set_colour(Rgba::from_rgb_hex(0x00FF00));
        assert!(e.to_drawing_colour());
        let l = e.document().layer(id).unwrap();
        assert_eq!(l.strokes[0].colour.rgb_hex(), 0x00FF00);
        // its pixels drawn again in the new colour
        let px = l.pixels.pixel(30, 20);
        assert!(px[3] > 0 && px[1] > 0 && px[0] == 0, "{px:?}");
        // again: nothing to change; one undo brings the black back
        assert!(!e.to_drawing_colour());
        assert!(e.undo());
        assert_eq!(e.document().layer(id).unwrap().strokes[0].colour, Rgba::BLACK);
    }

    #[test]
    fn convert_brightness_to_opacity_is_one_step_on_raster_layers() {
        let mut e = editor();
        let id = e.add_layer();
        if let Some(l) = e.document.layer_mut(id) {
            l.pixels.set_pixel(5, 5, [255, 50, 100, 255]);
        }
        assert!(e.brightness_to_opacity());
        assert_eq!(e.document().layer(id).unwrap().pixels.pixel(5, 5), [0, 0, 0, 138]);
        assert!(e.undo());
        assert_eq!(e.document().layer(id).unwrap().pixels.pixel(5, 5), [255, 50, 100, 255]);
        // a vector layer isn't offered it
        e.add_vector_layer();
        assert!(!e.brightness_to_opacity());
    }

    #[test]
    fn the_fill_tool_fills_the_area_pressed_on_the_layer_or_all_layers() {
        let mut e = editor();
        let lines = e.add_layer();
        // a box drawn on one layer, filled on another referring to all layers
        if let Some(l) = e.document.layer_mut(lines) {
            for i in 20..80 {
                for (x, y) in [(i, 20), (i, 79), (20, i), (79, i)] {
                    l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        let paint = e.add_layer();
        take(&mut e, "Fill", 0);
        let at = e.to_screen().apply(Vec2::new(50.0, 50.0));
        assert!(!e.stroke_begin(at, PenState::new(1.0, 0.0)));
        let l = e.document().layer(paint).unwrap();
        assert!(l.pixels.pixel(50, 50)[3] == 255 && l.pixels.pixel(10, 10)[3] == 0);
        // grown onto the line (to the darkest pixel)
        assert_eq!(l.pixels.pixel(20, 50)[3], 255);
        assert!(e.undo());
        // referring only to the empty editing layer: the whole layer
        take(&mut e, "Fill", 1);
        e.stroke_begin(at, PenState::new(1.0, 0.0));
        let l = e.document().layer(paint).unwrap();
        assert_eq!((l.pixels.pixel(10, 10)[3], l.pixels.pixel(199, 99)[3]), (255, 255));
    }

    #[test]
    fn the_clear_colour_paints_white_on_a_locked_layer_with_the_preference() {
        // read: with "Don't paint transparent color on layers with locked transparency" on, the
        // clear colour on a layer whose transparent pixels are locked fills (and draws) opaque white;
        // off, it takes pixels away, which the lock keeps: nothing changes
        let mut e = editor();
        let paint = e.add_layer();
        if let Some(l) = e.document.layer_mut(paint) {
            for y in 0..100 {
                for x in 0..200 {
                    l.pixels.set_pixel(x, y, [40, 80, 120, 255]);
                }
            }
            l.lock_alpha = true;
        }
        e.set_clear_colour(true);
        take(&mut e, "Fill", 1);
        let at = e.to_screen().apply(Vec2::new(50.0, 50.0));
        e.stroke_begin(at, PenState::new(1.0, 0.0));
        assert_eq!(e.document().layer(paint).unwrap().pixels.pixel(50, 50), [40, 80, 120, 255]);
        e.set_prefs(crate::prefs::Prefs { transparent_white: true, ..e.prefs().clone() });
        e.stroke_begin(at, PenState::new(1.0, 0.0));
        assert_eq!(e.document().layer(paint).unwrap().pixels.pixel(50, 50), [255, 255, 255, 255]);
        assert!(e.undo());
        // a pen's stroke too
        take(&mut e, "Pen", 0);
        assert!(drag(&mut e, (30.0, 30.0), (90.0, 30.0)));
        let p = e.document().layer(paint).unwrap().pixels.pixel(60, 30);
        assert!(p[..3].iter().all(|v| *v > 230) && p[3] == 255, "{p:?}");
        assert!(e.undo());
        // the layer not locked: the clear colour takes the pixels away as before
        e.document.layer_mut(paint).unwrap().lock_alpha = false;
        take(&mut e, "Fill", 1);
        e.stroke_begin(at, PenState::new(1.0, 0.0));
        assert_eq!(e.document().layer(paint).unwrap().pixels.pixel(50, 50)[3], 0);
    }

    #[test]
    fn the_fill_leaves_out_the_kinds_of_layer_it_is_told_to() {
        let mut e = editor();
        let lines = e.add_layer();
        if let Some(l) = e.document.layer_mut(lines) {
            for i in 20..80 {
                for (x, y) in [(i, 20), (i, 79), (20, i), (79, i)] {
                    l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        let paint = e.add_layer();
        take(&mut e, "Fill", 0);
        let Some(OpSettings::Fill(tool)) = e.tools_mut().op_mut().cloned() else { panic!("no fill") };
        // whether a press inside the box fills out past it, the box's layer `lines` set by
        // `layer` and the tool's exclusions by `exclude`
        let leaks = |e: &mut Editor, layer: &dyn Fn(&mut Layer), exclude: &dyn Fn(&mut ReferExclude)| {
            if let Some(l) = e.document.layer_mut(lines) {
                layer(l);
            }
            let mut f = tool.clone();
            exclude(&mut f.exclude);
            assert!(e.fill_at(Vec2::new(50.0, 50.0), &f));
            let out = e.document().layer(paint).map_or(0, |l| l.pixels.pixel(10, 10)[3]);
            assert!(e.undo());
            out == 255
        };
        assert!(!leaks(&mut e, &|_| {}, &|_| {}));
        // a locked layer stops the fill until locked layers are left out
        assert!(!leaks(&mut e, &|l| l.locked = true, &|_| {}));
        assert!(leaks(&mut e, &|_| {}, &|x| x.locked = true));
        // a draft layer is left out as stored, and stops the fill once drafts count
        assert!(leaks(&mut e, &|l| (l.locked, l.draft) = (false, true), &|_| {}));
        assert!(!leaks(&mut e, &|_| {}, &|x| x.draft = false));
        // the text toggle drops text and balloon layers, the editing toggle the layer filled
        let mut l = e.document().layer(lines).cloned().unwrap();
        let all = ReferExclude { text: true, editing: true, paper: true, locked: true, draft: true };
        l.draft = false;
        assert!(!all.drops(&l, paint) && all.drops(&l, lines));
        for kind in [LayerKind::Text, LayerKind::Balloon] {
            l.kind = kind;
            assert!(all.drops(&l, paint) && !ReferExclude::STORED.drops(&l, paint));
        }
    }

    #[test]
    fn the_clear_colour_makes_the_pen_and_the_fill_take_pixels_away() {
        let mut e = editor();
        let id = e.add_layer();
        if let Some(l) = e.document.layer_mut(id) {
            for y in 0..100 {
                for x in 0..200 {
                    l.pixels.set_pixel(x, y, [255, 0, 0, 255]);
                }
            }
        }
        e.set_clear_colour(true);
        // the pen erases along its line, the rest stays
        take(&mut e, "Pen", 0);
        drag(&mut e, (5.0, 50.0), (195.0, 50.0));
        let l = e.document().layer(id).unwrap();
        assert!(l.pixels.pixel(100, 50)[3] < 30, "the line erased: {:?}", l.pixels.pixel(100, 50));
        assert_eq!(l.pixels.pixel(100, 10), [255, 0, 0, 255]);
        // erasing puts no colour into the history
        assert!(e.colours().history.is_empty());
        // the fill tool clears the area pressed (referring to the editing layer: all of it)
        take(&mut e, "Fill", 1);
        let at = e.to_screen().apply(Vec2::new(100.0, 10.0));
        e.stroke_begin(at, PenState::new(1.0, 0.0));
        assert_eq!(e.document().layer(id).unwrap().pixels.pixel(100, 10)[3], 0);
        // a colour chosen is in use again: the pen paints
        e.set_colour(Rgba::BLACK);
        assert!(!e.clear_colour());
        take(&mut e, "Pen", 0);
        drag(&mut e, (5.0, 80.0), (195.0, 80.0));
        assert!(e.document().layer(id).unwrap().pixels.pixel(100, 80)[3] > 200);
    }

    #[test]
    fn colour_gamut_selects_every_pixel_near_the_colour_pressed() {
        let mut e = editor();
        let id = e.add_layer();
        if let Some(l) = e.document.layer_mut(id) {
            // two red patches apart, a near red one, a blue one
            for y in 10..20 {
                for x in 10..20 {
                    l.pixels.set_pixel(x, y, [255, 0, 0, 255]);
                    l.pixels.set_pixel(x + 100, y, [255, 0, 0, 255]);
                    l.pixels.set_pixel(x + 40, y + 40, [235, 10, 0, 255]);
                    l.pixels.set_pixel(x + 140, y + 40, [0, 0, 255, 255]);
                }
            }
        }
        let steps = e.history_names().0.len();
        assert!(e.select_colour_gamut(Vec2::new(12.0, 12.0), 10.0, SelectMode::New, None));
        assert_eq!(e.history_names().0.len(), steps + 1);
        let at = |e: &Editor, x: i32, y: i32| e.selection().map_or(0, |s| s.selection.at(x, y));
        // both red patches (not joined), the near red within 10 % (25 a channel), not the blue
        assert_eq!(
            [at(&e, 15, 15), at(&e, 115, 15), at(&e, 55, 55), at(&e, 155, 55), at(&e, 5, 5)],
            [255, 255, 255, 0, 0]
        );
        // a margin of 5 (13 a channel) leaves the near red out
        assert!(e.select_colour_gamut(Vec2::new(12.0, 12.0), 5.0, SelectMode::New, None));
        assert_eq!([at(&e, 15, 15), at(&e, 55, 55)], [255, 0]);
        // added, then taken away
        assert!(e.select_colour_gamut(Vec2::new(152.0, 52.0), 10.0, SelectMode::Add, None));
        assert_eq!([at(&e, 15, 15), at(&e, 155, 55)], [255, 255]);
        assert!(e.select_colour_gamut(Vec2::new(12.0, 12.0), 10.0, SelectMode::Remove, None));
        assert_eq!([at(&e, 15, 15), at(&e, 115, 15), at(&e, 155, 55)], [0, 0, 255]);
        // off the canvas: nothing
        assert!(!e.select_colour_gamut(Vec2::new(-1.0, 5.0), 10.0, SelectMode::New, None));
        // referring to all layers, an empty layer chosen still finds the red
        e.add_layer();
        assert!(e.select_colour_gamut(Vec2::new(12.0, 12.0), 0.0, SelectMode::New, Some(Refer::All)));
        assert_eq!([at(&e, 15, 15), at(&e, 115, 15), at(&e, 55, 55)], [255, 255, 0]);
    }

    #[test]
    fn colour_gamut_margin_is_the_largest_channel_gap_rounded_as_measured() {
        // measured on grey 128: at 10 a gap of 26 joins (in one channel or all three), 27 does not;
        // 10.2 still stops at 26; at 50 from black, 128 joins and 136 does not
        let mut e = editor();
        let id = e.add_layer();
        let patches: [(u32, [u8; 3]); 8] = [
            (0, [128, 128, 128]),
            (1, [154, 128, 128]),
            (2, [102, 128, 128]),
            (3, [154, 154, 154]),
            (4, [128, 128, 154]),
            (5, [155, 128, 128]),
            (6, [0, 0, 0]),
            (7, [136, 136, 136]),
        ];
        if let Some(l) = e.document.layer_mut(id) {
            for (i, [r, g, b]) in patches {
                for y in 0..10 {
                    for x in 0..10 {
                        l.pixels.set_pixel(i * 20 + x, y, [r, g, b, 255]);
                    }
                }
            }
        }
        let at = |e: &Editor, i: i32| e.selection().map_or(0, |s| s.selection.at(i * 20 + 5, 5));
        let row = |e: &Editor| (0..8).map(|i| at(e, i)).collect::<Vec<_>>();
        for (i, margin) in [10.0, 10.2].into_iter().enumerate() {
            // the second picks the same pixels: no change, no step
            let changed = e.select_colour_gamut(Vec2::new(5.0, 5.0), margin, SelectMode::New, None);
            assert_eq!(changed, i == 0);
            assert_eq!(row(&e), [255, 255, 255, 255, 255, 0, 0, 255], "margin {margin}");
        }
        assert!(e.select_colour_gamut(Vec2::new(125.0, 5.0), 50.0, SelectMode::New, None));
        assert_eq!(row(&e), [255, 0, 255, 0, 0, 0, 255, 0]);
    }

    #[test]
    fn auto_select_selects_the_area_pressed_up_to_the_lines() {
        let mut e = editor();
        let lines = e.add_layer();
        if let Some(l) = e.document.layer_mut(lines) {
            for i in 20..80 {
                for (x, y) in [(i, 20), (i, 79), (20, i), (79, i)] {
                    l.pixels.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        e.add_layer();
        // measured: the area the fill finds, up to the line's darkest pixels; one step named
        // after the sub tool
        take(&mut e, "Auto select", 0);
        let at = e.to_screen().apply(Vec2::new(50.0, 50.0));
        assert!(!e.stroke_begin(at, PenState::new(1.0, 0.0)));
        let sel = &e.selection().expect("selected").selection;
        assert!(sel.at(50, 50) == 255 && sel.at(20, 50) == 255 && sel.at(10, 10) == 0 && sel.at(90, 50) == 0);
        assert_eq!(e.history_names().0.last().map(String::as_str), Some("Auto select/Auto select/Refer to all layers"));
        // with Shift the outside joins it
        e.set_held(true, false);
        let out = e.to_screen().apply(Vec2::new(5.0, 5.0));
        e.stroke_begin(out, PenState::new(1.0, 0.0));
        e.set_held(false, false);
        let sel = &e.selection().expect("selected").selection;
        assert!(sel.at(50, 50) == 255 && sel.at(5, 5) == 255);
        // referring to the empty editing layer only: everything
        e.deselect();
        take(&mut e, "Auto select", 1);
        e.stroke_begin(at, PenState::new(1.0, 0.0));
        let sel = &e.selection().expect("selected").selection;
        assert!(sel.at(5, 5) == 255 && sel.at(199, 99) == 255);
    }

    #[test]
    fn gradients_go_on_the_layer_or_make_their_own() {
        let mut e = editor();
        let id = e.add_layer();
        take(&mut e, "Gradient", 0);
        assert!(drag(&mut e, (0.0, 0.0), (100.0, 0.0)));
        let l = e.document().layer(id).unwrap();
        assert!(l.pixels.pixel(1, 50)[3] > 240 && l.pixels.pixel(60, 50)[3] < 120 && l.pixels.pixel(150, 50)[3] == 0);
        assert!(e.can_undo());
        if let Some(OpSettings::Gradient(g)) = e.tools_mut().op_mut() {
            g.new_layer = true;
        }
        let n = e.document().all().len();
        drag(&mut e, (0.0, 0.0), (0.0, 100.0));
        assert_eq!(e.document().all().len(), n + 1);
        assert!(e.document().layer(e.layer()).unwrap().gradient.is_some());
        // a click lays nothing
        let before = e.document().clone();
        drag(&mut e, (5.0, 5.0), (5.0, 5.0));
        assert_eq!(e.document(), &before);
    }

    #[test]
    fn an_ellipse_gradient_takes_its_radii_from_the_drag_then_turns_until_a_press() {
        let mut e = editor();
        let id = e.add_layer();
        take(&mut e, "Gradient", 0);
        if let Some(OpSettings::Gradient(g)) = e.tools_mut().op_mut() {
            g.form = GradientForm::Ellipse;
        }
        let steps = e.history_done();
        // the drag sets radii 40 across and 20 down; nothing is laid yet (it shows on the layer),
        // its outline shows
        drag(&mut e, (100.0, 50.0), (140.0, 70.0));
        assert_eq!(e.history_done(), steps);
        let o = e.job_overlay().expect("the ellipse's outline");
        assert!(o.closed && o.points.iter().any(|p| p.distance(Vec2::new(140.0, 50.0)) < 0.5));
        // the pointer goes a quarter turn round the centre from where the drag ended
        let base = 20f32.atan2(40.0);
        let round = |turn: f32, r: f32| (100.0 + r * (base + turn).cos(), 50.0 + r * (base + turn).sin());
        let quarter = std::f32::consts::FRAC_PI_2;
        let screen = |e: &Editor, p: (f32, f32)| e.to_screen().apply(Vec2::new(p.0, p.1));
        let h = screen(&e, round(quarter, 40.0));
        assert!(e.hover_at(Some(h)));
        // a drag (a finger's way) turns it on without laying it
        drag(&mut e, round(1.0, 40.0), round(quarter, 45.0));
        assert_eq!(e.history_done(), steps);
        // a press lays it: the 40 px radius now runs down, the 20 px one across
        let q = screen(&e, round(quarter, 45.0));
        assert!(e.stroke_begin(q, PenState::new(1.0, 1.0)));
        e.stroke_end();
        assert!(e.job_overlay().is_none());
        let l = e.document().layer(id).unwrap();
        let (down, across) = (l.pixels.pixel(100, 80)[3], l.pixels.pixel(130, 50)[3]);
        assert!(down > 40 && across == 0, "down {down}, across {across}");
        assert!(l.pixels.pixel(100, 50)[3] > 240 && l.pixels.pixel(100, 95)[3] == 0);
        assert!(e.can_undo());
    }

    /// Dragged through ten places between two frames from `from` on, the layer waits for the frame and
    /// then shows the last: what one move there shows.
    fn laid_once_a_frame(mut e: Editor, mut to: impl FnMut(&mut Editor, f32)) {
        let id = e.layer();
        let stamp = |e: &Editor| e.document().layer(id).unwrap().pixels.stamp();
        e.flush();
        for frame in 0..3 {
            let (was, shown) = (stamp(&e), e.revision());
            for k in 0..10 {
                to(&mut e, 3.0 + (frame * 10 + k) as f32);
                assert_eq!(stamp(&e), was, "sample {k} laid the layer again");
            }
            assert_ne!(e.revision(), shown, "a frame is asked for");
            e.flush();
            assert_ne!(stamp(&e), was);
            let laid = stamp(&e);
            e.flush();
            assert_eq!(stamp(&e), laid, "nothing moved: nothing laid");
        }
    }

    #[test]
    fn a_dragged_transform_gradient_and_layer_are_laid_once_a_frame() {
        let filled = || {
            let mut e = editor();
            e.add_layer();
            e.fill_layer(Rgba::new(1.0, 0.0, 0.0, 1.0));
            e
        };
        let mut e = filled();
        assert!(e.transform_begin((false, false)));
        laid_once_a_frame(e, |e, x| e.transform_set(|p, _, _| p.offset = Vec2::new(x, 0.0)));
        let mut e = filled();
        take(&mut e, "Gradient", 0);
        let at = |e: &Editor, x: f32| e.to_screen().apply(Vec2::new(x, 50.0));
        let a = at(&e, 0.0);
        assert!(e.stroke_begin(a, PenState::new(1.0, 0.0)));
        laid_once_a_frame(e, |e, x| {
            let p = at(e, x);
            e.stroke_to(p, PenState::new(1.0, f64::from(x) / 100.0));
        });
        let mut e = filled();
        let was = Box::new(e.document().layer(e.layer()).unwrap().clone());
        let from = Vec2::new(0.0, 50.0);
        let before = e.snapshot();
        let kind = crate::editor::object::ObjDrag::Pixels { layer: e.layer(), from, was };
        e.object_drag = Some(crate::editor::object::ObjectDrag { kind, originals: Vec::new(), before });
        laid_once_a_frame(e, |e, x| {
            let p = at(e, x);
            e.object_to(p);
        });
    }

    #[test]
    fn a_layer_let_go_before_the_next_frame_stays_where_the_pointer_left_it() {
        let mut e = editor();
        let id = e.add_layer();
        e.fill_layer(Rgba::new(1.0, 0.0, 0.0, 1.0));
        let was = Box::new(e.document().layer(id).unwrap().clone());
        let kind = crate::editor::object::ObjDrag::Pixels { layer: id, from: Vec2::new(0.0, 0.0), was };
        let before = e.snapshot();
        e.object_drag = Some(crate::editor::object::ObjectDrag { kind, originals: Vec::new(), before });
        let p = e.to_screen().apply(Vec2::new(30.0, 0.0));
        e.object_to(p);
        e.object_release();
        assert_eq!(e.document().layer(id).unwrap().pixels.painted_bounds().x0, 30);
        assert!(e.undo());
        assert_eq!(e.document().layer(id).unwrap().pixels.painted_bounds().x0, 0);
    }

    #[test]
    fn a_gradient_shows_while_it_is_dragged_and_goes_if_called_off() {
        let mut e = editor();
        let id = e.add_layer();
        take(&mut e, "Gradient", 0);
        let (steps, before) = (e.history_done(), e.document().clone());
        let at = |e: &Editor, p: (f32, f32)| e.to_screen().apply(Vec2::new(p.0, p.1));
        // pressed and dragged 100 px across: the gradient shows on the layer, no step yet
        let (a, b) = (at(&e, (0.0, 50.0)), at(&e, (100.0, 50.0)));
        assert!(e.stroke_begin(a, PenState::new(1.0, 0.0)));
        e.stroke_to(b, PenState::new(1.0, 0.01));
        e.flush();
        let shown = |e: &Editor| e.document().layer(id).unwrap().pixels.pixel(10, 20)[3];
        assert!(shown(&e) > 200, "{}", shown(&e));
        assert_eq!(e.history_done(), steps);
        // dragged on: it follows (now 20 px long, so past 20 px it is clear)
        e.stroke_to(at(&e, (20.0, 50.0)), PenState::new(1.0, 0.02));
        e.flush();
        assert_eq!(e.document().layer(id).unwrap().pixels.pixel(60, 20)[3], 0);
        // called off: the layer as it was
        assert!(e.cancel_job());
        assert_eq!(e.document(), &before);
        assert_eq!(e.history_done(), steps);
        // laid: what showed, one step
        drag(&mut e, (0.0, 50.0), (100.0, 50.0));
        assert!(shown(&e) > 200 && e.history_done() == steps + 1);
        e.undo();
        assert_eq!(e.document(), &before);
        // made as a gradient layer: shown on a layer of its own, gone when called off
        if let Some(OpSettings::Gradient(g)) = e.tools_mut().op_mut() {
            g.new_layer = true;
        }
        let n = e.document().all().len();
        assert!(e.stroke_begin(a, PenState::new(1.0, 0.0)));
        e.stroke_to(b, PenState::new(1.0, 0.01));
        assert_eq!(e.document().all().len(), n + 1);
        assert_eq!(e.history_done(), steps);
        e.cancel_stroke();
        assert_eq!(e.document().all().len(), n);
        // laid, one layer and one step
        drag(&mut e, (0.0, 50.0), (100.0, 50.0));
        assert_eq!((e.document().all().len(), e.history_done()), (n + 1, steps + 1));
    }

    #[test]
    fn text_is_typed_at_the_press_and_kept_or_called_off() {
        let mut e = editor();
        take(&mut e, "Text", 0);
        let n = e.document().all().len();
        let at = e.to_screen().apply(Vec2::new(30.0, 20.0));
        // a press (and lift) makes a text there
        assert!(e.stroke_begin(at, PenState::new(1.0, 0.0)));
        e.stroke_end();
        let (id, corner, height, text) = e.editing_text().unwrap();
        assert_eq!((corner, height, text.as_str()), (Vec2::new(30.0, 20.0), 30.0, ""));
        assert!(e.editing_text_box().unwrap().frame.is_none());
        assert!(e.set_editing_text("Hi"));
        assert_eq!(e.document().layer(id).unwrap().name, "Hi");
        assert!(e.text_commit() && e.document().all().len() == n + 1);
        assert!(e.undo() && e.document().all().len() == n);
        // called off: nothing left, no step
        e.stroke_begin(at, PenState::new(1.0, 1.0));
        e.stroke_end();
        e.set_editing_text("Gone");
        assert!(e.text_cancel());
        assert_eq!(e.document().all().len(), n);
        // done with nothing typed: nothing left
        e.stroke_begin(at, PenState::new(1.0, 2.0));
        e.stroke_end();
        assert!(!e.text_commit() && e.document().all().len() == n);
    }

    #[test]
    fn a_drag_over_the_text_being_typed_selects_its_characters() {
        let mut e = editor();
        take(&mut e, "Text", 0);
        let m = e.to_screen();
        assert!(e.stroke_begin(m.apply(Vec2::new(30.0, 20.0)), PenState::new(1.0, 0.0)));
        e.stroke_end();
        assert!(e.set_editing_text("Hello there"));
        let boxes = e.editing_text_box().unwrap().char_boxes(0, 11, 72);
        let mid = |b: [f32; 4]| Vec2::new((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let version = e.text_select_version();
        // from the left of "H" to the right of the second "l": "Hell" selected (measured: a drag
        // selects as it goes); the text stays in hand
        let (a, b) = (mid(boxes[0]) - Vec2::new(3.0, 0.0), mid(boxes[3]) + Vec2::new(3.0, 0.0));
        assert!(e.stroke_begin(m.apply(a), PenState::new(1.0, 1.0)));
        e.stroke_to(m.apply(b), PenState::new(1.0, 1.1));
        e.stroke_end();
        assert_eq!(e.text_selection(), Some((0, 4)));
        assert!(e.text_select_version() > version);
        assert!(e.editing_text().is_some());
        // a press off the text ends the typing as before
        e.stroke_begin(m.apply(Vec2::new(300.0, 200.0)), PenState::new(1.0, 2.0));
        e.stroke_end();
        assert!(e.editing_text().is_none());
    }

    #[test]
    fn a_drag_makes_a_text_box_and_a_press_on_a_text_types_in_it_again() {
        let mut e = editor();
        take(&mut e, "Text", 0);
        let m = e.to_screen();
        // a drag from (20, 10) to (150, 60): a box of the dragged rectangle (measured)
        assert!(e.stroke_begin(m.apply(Vec2::new(20.0, 10.0)), PenState::new(1.0, 0.0)));
        e.stroke_to(m.apply(Vec2::new(150.0, 60.0)), PenState::new(1.0, 0.1));
        e.stroke_end();
        let t = e.editing_text_box().unwrap().clone();
        assert_eq!((t.x, t.y, t.frame), (20.0, 10.0, Some((130.0, 50.0))));
        assert!(e.set_editing_text("one two three four five six seven"));
        // the box keeps its size (measured), the lines wrap in it
        let b = e.editing_text_bounds().unwrap();
        assert!((b[2] - b[0] - 130.0).abs() < 1e-3 && (b[3] - b[1] - 50.0).abs() < 1e-3, "{b:?}");
        // its right side dragged in: narrower (the handle sits on the frame, 5 px out)
        assert!(e.resize_editing_text(3, Vec2::new(105.0, 30.0)));
        assert_eq!(e.editing_text_box().unwrap().frame, Some((80.0, 50.0)));
        assert!(e.text_commit());
        let id = e.layer();
        // a press on the text: typed in again, the caret at its end, one step when done
        let steps = e.history_names().0.len();
        assert!(!e.stroke_begin(m.apply(Vec2::new(40.0, 20.0)), PenState::new(1.0, 1.0)));
        assert_eq!(e.editing_text().map(|t| t.0), Some(id));
        assert!(e.set_editing_text("changed"));
        assert!(e.text_commit());
        assert_eq!(e.history_names().0.len(), steps + 1);
        assert_eq!(e.document().layer(id).and_then(|l| l.text.as_ref()).map(|t| t.text.as_str()), Some("changed"));
    }

    #[test]
    fn a_text_box_turns_by_its_handle_and_its_rows_work_on_it() {
        let mut e = editor();
        take(&mut e, "Text", 0);
        let m = e.to_screen();
        e.stroke_begin(m.apply(Vec2::new(20.0, 10.0)), PenState::new(1.0, 0.0));
        e.stroke_to(m.apply(Vec2::new(220.0, 60.0)), PenState::new(1.0, 0.1));
        e.stroke_end();
        assert!(e.set_editing_text("turn me"));
        // the handle over the top's middle taken and carried a quarter round the middle
        let (cx, cy) = (120.0, 35.0);
        e.text_turn_begin();
        assert!(e.turn_editing_text(Vec2::new(cx, cy - 50.0), Vec2::new(cx + 50.0, cy)));
        let t = e.editing_text_box().unwrap();
        assert!((t.turn() - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "{}", t.turn());
        // its corners turned with it, the middle kept
        let (c, turn) = e.editing_text_corners(0.0).unwrap();
        assert!((turn - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        assert!((c[0].x - (cx + 25.0)).abs() < 1e-3 && (c[0].y - (cy - 100.0)).abs() < 1e-3, "{c:?}");
        // a second turn adds to the first
        e.text_turn_begin();
        e.turn_editing_text(Vec2::new(cx + 50.0, cy), Vec2::new(cx, cy + 50.0));
        assert!((e.editing_text_box().unwrap().turn().abs() - std::f32::consts::PI).abs() < 1e-3);
        e.text_turn_begin();
        e.turn_editing_text(Vec2::new(cx, cy + 50.0), Vec2::new(cx + 50.0, cy));
        // a turned box resized by its right side: its left side stays where it shows
        let before = e.editing_text_corners(0.0).unwrap().0;
        let right_mid = Vec2::new(cx, cy + 100.0 + crate::ui::TEXT_BOX_PAD);
        assert!(e.resize_editing_text(3, Vec2::new(right_mid.x, right_mid.y - 40.0)));
        let after = e.editing_text_corners(0.0).unwrap().0;
        assert!(before[0].distance(after[0]) < 1e-2 && before[3].distance(after[3]) < 1e-2, "{before:?} {after:?}");
        assert!((e.editing_text_box().unwrap().frame.unwrap().0 - 160.0).abs() < 1e-2);
        // wrap off: the lines run as typed and the box goes; on again: a box of what shows
        assert!(e.set_editing_text_wrap(false));
        assert!(e.editing_text_box().unwrap().frame.is_none());
        assert!(e.set_editing_text_wrap(true));
        assert!(e.editing_text_box().unwrap().frame.is_some());
        assert!(e.text_commit());
        // the drag choice "None": a drag leaves a press's text, no box
        let mut e = editor();
        take(&mut e, "Text", 0);
        if let Some(OpSettings::Text(t)) = e.tools_mut().op_mut() {
            t.drag = 2;
        }
        let m = e.to_screen();
        e.stroke_begin(m.apply(Vec2::new(30.0, 20.0)), PenState::new(1.0, 1.0));
        e.stroke_to(m.apply(Vec2::new(150.0, 80.0)), PenState::new(1.0, 1.1));
        e.stroke_end();
        let t = e.editing_text_box().unwrap();
        assert!(t.frame.is_none() && (t.x, t.y) == (30.0, 20.0));
    }

    #[test]
    fn a_turned_text_grows_from_its_own_point_as_it_is_typed_into() {
        let mut e = editor();
        take(&mut e, "Text", 0);
        let m = e.to_screen();
        assert!(e.stroke_begin(m.apply(Vec2::new(40.0, 30.0)), PenState::new(1.0, 0.0)));
        e.stroke_end();
        assert!(e.set_editing_text("Hi"));
        // turned a quarter (about its box's middle, as its handle turns it)
        assert!(e.style_editing_text(|t| t.angle = std::f32::consts::FRAC_PI_2));
        let shown = |e: &Editor| {
            let t = e.editing_text_box().unwrap();
            (t.turned_point(t.x, t.y, 72), t.caret(1, 72).0, t.pivot(72))
        };
        let (p0, c0, mid0) = shown(&e);
        // typed into, longer and on two lines: its point and its first characters stay where they
        // show while its middle moves
        assert!(e.set_editing_text("Hi there\nand a second line"));
        let (p1, c1, mid1) = shown(&e);
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-2;
        assert!(near(p0, p1) && near(c0, c1), "{p0:?} {p1:?} {c0:?} {c1:?}");
        assert!(!near(mid0, mid1), "{mid0:?} {mid1:?}");
        // its size changed: the point stays too
        assert!(e.style_editing_text(|t| t.set_size(0, 0, 48.0)));
        assert!(near(p0, shown(&e).0));
        // its turn kept
        assert!((e.editing_text_box().unwrap().turn() - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        // a text not turned grows from its point as before
        assert!(e.style_editing_text(|t| t.angle = 0.0));
        let at = e.editing_text_box().map(|t| (t.x, t.y)).unwrap();
        assert!(e.set_editing_text("short"));
        assert_eq!(e.editing_text_box().map(|t| (t.x, t.y)), Some(at));
    }

    #[test]
    fn the_circular_text_sub_tool_sets_a_presss_text_round_a_circle_about_it() {
        use craftstudiopaint_engine::optools::item as op;
        let mut e = editor();
        take(&mut e, "Text", 1);
        assert_eq!(e.tools().sub_tool().name, "Circular text");
        // a press: a text round a circle about it, the sub tool's radius and direction, centred
        let m = e.to_screen();
        assert!(e.stroke_begin(m.apply(Vec2::new(100.0, 50.0)), PenState::new(1.0, 0.0)));
        e.stroke_end();
        assert!(e.set_editing_text("round"));
        let t = e.editing_text_box().unwrap().clone();
        let c = t.circle.expect("round a circle");
        assert_eq!((t.x, t.y, c.radius, c.clockwise, c.even), (100.0, 50.0, 100.0, true, false));
        assert_eq!(t.align, craftstudiopaint_engine::text::TextAlign::Centre);
        assert!(t.frame_size().is_none());
        // its rows: on, live under it; wrapping greyed
        let row = |e: &Editor, id| crate::panels::find_row(e, id).unwrap();
        assert!(matches!(row(&e, op::CIRCULAR).control, crate::panels::Control::Toggle { on: true }));
        assert!(row(&e, op::CIRCLE_RADIUS).enabled && !row(&e, op::WRAP).enabled);
        assert!(crate::panels::set_property(&mut e, op::CIRCLE_RADIUS, 40.0));
        assert!(crate::panels::set_property(&mut e, op::CIRCLE_DIRECTION, 1.0));
        assert!(crate::panels::set_property(&mut e, op::CIRCLE_EVEN, 1.0));
        let c = e.editing_text_box().unwrap().circle.unwrap();
        assert_eq!((c.radius, c.clockwise, c.even), (40.0, false, true));
        // the sub tool's own settings stay (the text's alone change, as its direction does)
        let Some(OpSettings::Text(tool)) = e.tools().op() else { panic!() };
        assert_eq!((tool.radius, tool.clockwise, tool.even, tool.circular), (100.0, true, false, true));
        // the stretch's start dragged to the circle's right: 90 degrees round from the top
        assert!(e.drag_editing_text_arc(0, Vec2::new(150.0, 50.0)));
        assert_eq!(e.editing_text_box().unwrap().circle.unwrap().start, 90.0);
        let (mid, r, start, _) = e.editing_text_circle().unwrap();
        assert_eq!((mid, r), (Vec2::new(100.0, 50.0), 40.0));
        assert!(start.distance(Vec2::new(140.0, 50.0)) < 1e-3, "{start:?}");
        // off: across again, the radius greyed
        assert!(crate::panels::set_property(&mut e, op::CIRCULAR, 0.0));
        assert!(e.editing_text_box().unwrap().circle.is_none());
        assert!(!row(&e, op::CIRCLE_RADIUS).enabled);
        assert!(e.text_commit());
        // the plain text sub tool sets texts across
        take(&mut e, "Text", 0);
        e.stroke_begin(m.apply(Vec2::new(30.0, 20.0)), PenState::new(1.0, 1.0));
        e.stroke_end();
        assert!(e.editing_text_box().unwrap().circle.is_none());
    }

    #[test]
    fn a_reading_typed_for_the_selected_characters_takes_the_tools_look_and_its_rows_change_it() {
        use crate::panels::Control;
        use craftstudiopaint_engine::optools::item as op;
        let mut e = editor();
        take(&mut e, "Text", 0);
        let m = e.to_screen();
        e.stroke_begin(m.apply(Vec2::new(40.0, 50.0)), PenState::new(1.0, 0.0));
        e.stroke_end();
        assert!(e.set_editing_text("Hello world"));
        let row = |e: &Editor, id| crate::panels::find_row(e, id).unwrap();
        // nothing selected: nothing to read, Reading setting greyed; the tool's stored look shown
        assert!(!row(&e, op::READING).enabled && e.editing_reading().is_none());
        assert!(matches!(row(&e, op::READING_SPACE).control, Control::Choice { selected: 3, .. }));
        assert!(matches!(row(&e, op::READING_SIZE).control, Control::Slider { value: 50.0, .. }));
        assert!(row(&e, op::READING_SPACE_VALUE).enabled);
        // characters selected: their reading typed takes the tool's look
        e.set_text_selection(6, 11);
        assert!(row(&e, op::READING).enabled);
        assert_eq!(e.editing_reading(), Some(("world".to_owned(), String::new())));
        assert!(e.set_editing_reading("wd"));
        assert_eq!(e.editing_reading(), Some(("world".to_owned(), "wd".to_owned())));
        let r = e.editing_text_box().unwrap().readings[0].clone();
        assert_eq!((r.start, r.len, r.size, r.align, r.spacing), (6, 5, 50.0, 0, 0));
        // its rows change it alone (the tool's look stays)
        assert!(crate::panels::set_property(&mut e, op::READING_SIZE, 70.0));
        assert!(crate::panels::set_property(&mut e, op::READING_POSITION, 1.0));
        assert!(crate::panels::set_property(&mut e, op::READING_SPACE, 0.0));
        assert!(!row(&e, op::READING_SPACE_VALUE).enabled);
        let r = e.editing_text_box().unwrap().readings[0].clone();
        assert_eq!((r.size, r.align, r.spacing), (70.0, 1, 1));
        let tool = |e: &Editor| match e.tools().op() {
            Some(OpSettings::Text(t)) => t.reading.clone(),
            _ => panic!("the text tool"),
        };
        assert_eq!((tool(&e).size, tool(&e).align, tool(&e).spacing), (50.0, 0, 0));
        // typed again it keeps its look; the caret elsewhere: the rows set the look new ones take
        assert!(e.set_editing_reading("w"));
        assert_eq!(e.editing_text_box().unwrap().readings[0].size, 70.0);
        e.set_text_selection(2, 2);
        assert!(crate::panels::set_property(&mut e, op::READING_DISTANCE, 2.5));
        assert_eq!((tool(&e).distance, e.editing_text_box().unwrap().readings[0].distance), (2.5, 0.0));
        // kept with the text, one step
        assert!(e.text_commit());
        let id = e.layer();
        assert_eq!(e.document().layer(id).and_then(|l| l.text.as_ref()).map(|t| t.readings.len()), Some(1));
        // round a circle: no reading to set
        take(&mut e, "Text", 1);
        e.stroke_begin(m.apply(Vec2::new(20.0, 92.0)), PenState::new(1.0, 0.0));
        e.stroke_end();
        assert!(e.set_editing_text("round"));
        e.set_text_selection(0, 2);
        assert!(e.editing_reading().is_none() && !row(&e, op::READING).enabled);
    }

    #[test]
    fn circular_text_turned_on_takes_a_stretch_its_alignment_sets_and_keeps_it_after() {
        use craftstudiopaint_engine::optools::item as op;
        use craftstudiopaint_engine::text::TextAlign;
        let mut e = editor();
        take(&mut e, "Text", 0);
        let m = e.to_screen();
        e.stroke_begin(m.apply(Vec2::new(100.0, 50.0)), PenState::new(1.0, 0.0));
        e.stroke_end();
        assert!(e.set_editing_text("round"));
        assert!(e.style_editing_text(|t| t.align = TextAlign::Right));
        // on: right-aligned, clockwise, its end at the circle's right
        assert!(e.set_editing_text_circular(true));
        let ends = |e: &Editor| e.editing_text_box().and_then(|t| t.circle).map(|c| (c.start, c.end, c.clockwise));
        assert_eq!(ends(&e), Some((120.0, 90.0, true)));
        // its start dragged to the top; off and on again: as it was, the alignment's change aside
        assert!(e.drag_editing_text_arc(0, Vec2::new(100.0, 0.0)));
        assert!(e.set_editing_text_circular(false));
        assert!(e.style_editing_text(|t| t.align = TextAlign::Centre));
        assert!(e.set_editing_text_circular(true));
        assert_eq!(ends(&e), Some((0.0, 90.0, true)));
        // the other direction: the start and the end change places
        assert!(crate::panels::set_property(&mut e, op::CIRCLE_DIRECTION, 1.0));
        assert_eq!(ends(&e), Some((90.0, 0.0, false)));
        // kept with the text
        assert!(e.set_editing_text_circular(false));
        assert!(e.editing_text_box().is_some_and(|t| t.circle.is_none() && t.circle_kept.is_some()));
        // a new circular text: its stretch centred on the top
        assert!(e.text_commit());
        take(&mut e, "Text", 1);
        e.stroke_begin(m.apply(Vec2::new(20.0, 80.0)), PenState::new(1.0, 0.0));
        e.stroke_end();
        assert_eq!(ends(&e), Some((195.0, 165.0, true)));
    }

    #[test]
    fn a_box_dragged_for_circular_text_gives_its_circle_half_the_shorter_side() {
        let mut e = editor();
        take(&mut e, "Text", 1);
        if let Some(OpSettings::Text(t)) = e.tools_mut().op_mut() {
            t.drag = 0;
        }
        let m = e.to_screen();
        e.stroke_begin(m.apply(Vec2::new(20.0, 10.0)), PenState::new(1.0, 0.0));
        e.stroke_to(m.apply(Vec2::new(180.0, 90.0)), PenState::new(1.0, 0.1));
        e.stroke_end();
        let t = e.editing_text_box().unwrap().clone();
        let c = t.circle.expect("round a circle");
        assert_eq!((t.x, t.y, c.radius, t.frame), (100.0, 50.0, 40.0, None));
    }

    #[test]
    fn a_text_made_on_a_turned_view_is_turned_back_to_stand_upright_on_the_screen() {
        let mut e = editor();
        take(&mut e, "Text", 0);
        e.rotate_by(30.0);
        let m = e.to_screen();
        let p = Vec2::new(120.0, 80.0);
        e.stroke_begin(m.apply(p), PenState::new(1.0, 0.0));
        e.stroke_end();
        let t = e.editing_text_box().unwrap().clone();
        assert!((t.turn() + 30f32.to_radians()).abs() < 1e-4, "{}", t.turn());
        // its point where it was pressed
        let (x, y) = t.turned_point(t.x, t.y, e.document().dpi);
        assert!(Vec2::new(x, y).distance(p) < 1e-3, "{x} {y}");
        // across on the screen: its baseline level there
        let (a, b) = (m.apply(Vec2::new(x, y)), {
            let (x1, y1) = t.turned_point(t.x + 50.0, t.y, e.document().dpi);
            m.apply(Vec2::new(x1, y1))
        });
        assert!((a.y - b.y).abs() < 1e-2 && b.x > a.x, "{a:?} {b:?}");
    }

    #[test]
    fn a_box_dragged_on_a_turned_view_shows_as_dragged_on_the_screen() {
        let mut e = editor();
        take(&mut e, "Text", 0);
        e.rotate_by(30.0);
        let m = e.to_screen();
        let (s0, s1) = (Vec2::new(80.0, 40.0), Vec2::new(140.0, 70.0));
        e.stroke_begin(s0, PenState::new(1.0, 0.0));
        e.stroke_to(s1, PenState::new(1.0, 0.1));
        e.stroke_end();
        let (corners, _) = e.editing_text_corners(0.0).unwrap();
        let (tl, br) = (m.apply(corners[0]), m.apply(corners[2]));
        assert!(tl.distance(s0) < 0.5 && br.distance(s1) < 0.5, "{tl:?} {br:?}");
    }

    #[test]
    fn a_drag_down_the_page_makes_a_box_its_columns_wrap_in() {
        let mut e = editor();
        take(&mut e, "Text", 0);
        if let Some(OpSettings::Text(t)) = e.tools_mut().op_mut() {
            t.vertical = true;
        }
        let m = e.to_screen();
        e.stroke_begin(m.apply(Vec2::new(20.0, 10.0)), PenState::new(1.0, 0.0));
        e.stroke_to(m.apply(Vec2::new(180.0, 90.0)), PenState::new(1.0, 0.1));
        e.stroke_end();
        let t = e.editing_text_box().unwrap().clone();
        assert!(t.vertical && t.frame_size() == Some((160.0, 80.0)));
        assert!(e.set_editing_text("あいうえおかきくけこ"));
        // two cells a column (80 tall at 30 px): five columns, the box its own size
        assert_eq!(e.editing_text_bounds(), Some([20.0, 10.0, 180.0, 90.0]));
        let b = e.editing_text_box().unwrap().char_boxes(0, 10, 72);
        let col = |k: usize| (b[k][0] + b[k][2]) / 2.0;
        assert!((col(0) - col(1)).abs() < 1.0 && (col(0) - col(2) - 36.0).abs() < 1.0, "{b:?}");
        // wrapping off: one column as typed; on again: a box of what shows, the column kept
        assert!(e.set_editing_text_wrap(false));
        let one = e.editing_text_box().unwrap().char_boxes(0, 10, 72);
        assert!(one.iter().all(|c| (c[0] - one[0][0]).abs() < 1.0));
        assert!(e.set_editing_text_wrap(true));
        let again = e.editing_text_box().unwrap().char_boxes(0, 10, 72);
        assert!(again.iter().zip(&one).all(|(a, b)| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3));
        assert!(e.editing_text_box().unwrap().frame_size().is_some());
        // its side dragged in: narrower, the box's right side kept
        assert!(e.text_commit());
    }

    #[test]
    fn tools8_start_from_center_drags_the_rectangle_and_ellipse_out_from_their_middle() {
        let set_centre = |e: &mut Editor, on: bool| {
            if let Some(OpSettings::Select(s)) = e.tools_mut().op_mut() {
                s.start_centre = on;
            }
        };
        let mut e = editor();
        take(&mut e, "Selection area", 1);
        // as stored: from the press's corner
        drag(&mut e, (50.0, 50.0), (70.0, 60.0));
        let b = e.selection().unwrap().selection.bounds();
        assert_eq!((b.x0, b.y0, b.x1, b.y1), (50, 50, 70, 60));
        // from the middle: as far again the other way, shown so while dragged
        set_centre(&mut e, true);
        let at = |e: &Editor, p: (f32, f32)| e.to_screen().apply(Vec2::new(p.0, p.1));
        let (a, z) = (at(&e, (50.0, 50.0)), at(&e, (70.0, 60.0)));
        e.stroke_begin(a, PenState::new(1.0, 0.0));
        e.stroke_to(z, PenState::new(1.0, 0.01));
        let shown = e.job_overlay().unwrap().points;
        assert!(shown.iter().any(|p| p.distance(Vec2::new(30.0, 40.0)) < 0.01), "{shown:?}");
        e.stroke_end();
        let b = e.selection().unwrap().selection.bounds();
        assert_eq!((b.x0, b.y0, b.x1, b.y1), (30, 40, 70, 60));
        // the ellipse alike
        take(&mut e, "Selection area", 2);
        set_centre(&mut e, true);
        drag(&mut e, (100.0, 50.0), (120.0, 70.0));
        let b = e.selection().unwrap().selection.bounds();
        assert!((b.x0 - 80).abs() <= 1 && (b.x1 - 120).abs() <= 1 && (b.y0 - 30).abs() <= 1, "{b:?}");
    }

    #[test]
    fn the_tools_referring_to_other_layers_leave_the_selection_layers_out() {
        // GUESS from the read render (it lays them over the picture only for a layer it names):
        // what the fill, auto select and Color Gamut refer to has no selection layer in it, but
        // for one referred to alone as the selected layer
        let mut e = editor();
        let base = e.add_layer();
        if let Some(l) = e.document.layer_mut(base) {
            for y in 0..100 {
                for x in 0..200 {
                    l.pixels.set_pixel(x, y, [255, 0, 0, 255]);
                }
            }
        }
        take(&mut e, "Selection area", 1);
        drag(&mut e, (0.0, 0.0), (100.0, 100.0));
        assert!(e.to_selection_layer());
        let stock = e.layer();
        e.set_layer_opacity(1.0);
        e.deselect();
        e.flush();
        assert_ne!(e.composite().pixel(50, 50), [255, 0, 0, 255], "the canvas shows it over the red");
        // every red pixel, the selection layer's half too
        assert!(e.select_colour_gamut(Vec2::new(150.0, 50.0), 0.0, SelectMode::New, Some(Refer::All)));
        assert_eq!(selected(&e), 200 * 100);
        e.deselect();
        assert!(e.select_colour_gamut(Vec2::new(150.0, 50.0), 0.0, SelectMode::New, Some(Refer::Folder)));
        assert_eq!(selected(&e), 200 * 100);
        // the chosen selection layer referred to alone: its own pixels count
        assert!(e.select_layer(stock));
        e.deselect();
        assert!(e.select_colour_gamut(Vec2::new(150.0, 50.0), 0.0, SelectMode::New, Some(Refer::Selected)));
        assert_eq!(selected(&e), 100 * 100, "its clear half");
    }

    #[test]
    fn delete_rename_and_lock_on_the_quick_mask_make_it_an_ordinary_selection_layer_first() {
        // read: the Quick Mask is made as a selection layer; Delete Layer, Change Layer Name, Lock
        // Layer and Lock transparent pixels on it first turn it into an ordinary selection layer in
        // place (Quick Mask over, its colour and name a selection layer's), in the same step
        use crate::editor::LayerFlag;
        let start = |e: &mut Editor| {
            take(e, "Selection area", 1);
            drag(e, (20.0, 20.0), (60.0, 50.0));
            assert!(e.toggle_quick_mask());
            let q = e.layer();
            let l = e.document().layer(q).unwrap();
            assert!(l.selection && l.name == "Quick Mask" && l.colour.main.rgb_hex() == 0xFF0000);
            (q, e.history_done())
        };
        let ordinary = |e: &Editor, q: LayerId, name: &str| {
            let l = e.document().layer(q).expect("kept in place");
            assert!(!e.quick_mask_on() && e.selection().is_none());
            assert!(l.selection && l.name == name && l.colour.on && l.colour.main == SELECTION_LAYER_COLOUR);
            assert!(l.pixels.pixel(30, 30)[3] == 255 && l.pixels.pixel(100, 80)[3] == 0, "its pixels kept");
        };
        for flag in [LayerFlag::Lock, LayerFlag::LockAlpha] {
            let mut e = editor();
            let (q, steps) = start(&mut e);
            assert!(e.toggle_layer_flag(flag));
            ordinary(&e, q, "Selection 1");
            let l = e.document().layer(q).unwrap();
            assert!(if flag == LayerFlag::Lock { l.locked } else { l.lock_alpha }, "{flag:?}");
            assert_eq!(e.history_done(), steps + 1, "one step");
            assert!(e.undo() && e.quick_mask_on());
            assert_eq!(e.document().layer(q).unwrap().name, "Quick Mask");
        }
        let mut e = editor();
        let (q, _) = start(&mut e);
        assert!(e.rename_layer("Mine"));
        ordinary(&e, q, "Mine");
        // a selection layer already there: the next number
        let mut e = editor();
        take(&mut e, "Selection area", 1);
        drag(&mut e, (20.0, 20.0), (60.0, 50.0));
        assert!(e.to_selection_layer());
        let (q, _) = start(&mut e);
        assert!(e.toggle_layer_flag(LayerFlag::Lock));
        ordinary(&e, q, "Selection 2");
        // deleted: Quick Mask over, the layer gone, nothing selected; undone, back
        let mut e = editor();
        let (q, _) = start(&mut e);
        assert!(e.delete_layer());
        assert!(!e.quick_mask_on() && e.document().layer(q).is_none() && e.selection().is_none());
        assert!(e.undo() && e.quick_mask_on() && e.document().layer(q).is_some());
        // the other flags leave it the Quick Mask
        assert!(e.select_layer(q) && e.toggle_layer_flag(LayerFlag::Reference));
        assert!(e.quick_mask_on());
        assert_eq!(e.document().layer(q).unwrap().name, "Quick Mask");
    }
}
