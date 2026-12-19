//! Keyframes on a layer, an animation folder or a layer folder: turning them on, setting, removing
//! and stepping through its keys, and the object tool's box round it on the canvas, whose handles
//! set the key at the frame shown (the official help): its corners and sides scale it, the handle
//! over it turns it about its centre of rotation, its frame or its drawing moves it, the cross
//! moves the centre of rotation with the picture staying where it is.

use craftstudiopaint_engine::animation::{Animation, Channel, Interp, KeyRow, LayerKeys, Motion, RowKey};
use craftstudiopaint_engine::document::{LayerId, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::transform::Placement;

use super::object::{OBJECT_TURN, inside_quad};
use super::{Edit, Editor, Snapshot};

/// The undo step of a key changed on the canvas or in the tool settings (GUESS: its name).
const STEP: &str = "Change keyframe";

/// The smallest scale a handle leaves, percent (ours: at nothing there is no way back).
const LEAST_SCALE: f32 = 0.1;

/// The object tool's box round a keyed layer on the screen (screen pixels): its corners (top left,
/// top right, bottom right, bottom left), the handle turning it and the centre of rotation's cross.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyBox {
    pub corners: [Vec2; 4],
    pub turn: Vec2,
    pub centre: Vec2,
}

impl KeyBox {
    /// Its eight handles, clockwise from the top left.
    fn handles(&self) -> [Vec2; 8] {
        let [tl, tr, br, bl] = self.corners;
        let mid = |a: Vec2, b: Vec2| (a + b) * 0.5;
        [tl, mid(tl, tr), tr, mid(tr, br), br, mid(br, bl), bl, mid(bl, tl)]
    }
}

/// What a press on the box took.
#[derive(Clone, Copy, Debug, PartialEq)]
enum KeyGrab {
    Move,
    Turn,
    /// Handle `0..8`, clockwise from the top left.
    Scale(usize),
    Centre,
}

/// A drag of a keyed layer's box under way: the keys as they were, where the layer stood, where the
/// press was (canvas).
pub(super) struct KeyDrag {
    target: LayerId,
    frame: u32,
    grab: KeyGrab,
    from: Vec2,
    was: LayerKeys,
    start: Motion,
    before: Snapshot,
}

impl Editor {
    /// The layer whose keyframes the chosen layer's are: the chosen cel's animation folder, a keyed
    /// folder holding it, else itself (the official help).
    pub fn key_target(&self) -> LayerId {
        self.document.key_target(self.layer)
    }

    /// The chosen layer's keyframes (its folder's when that has them), while they are on.
    pub fn chosen_keys(&self) -> Option<&LayerKeys> {
        self.timeline()?.keys(self.key_target())
    }

    /// Whether the chosen layer's keyframes are on (on the timeline shown).
    pub fn keyframes_on(&self) -> bool {
        self.chosen_keys().is_some()
    }

    /// The chosen layer's key on `row` at the frame shown.
    pub fn row_key(&self, row: KeyRow) -> Option<RowKey> {
        self.chosen_keys()?.key_at(row, self.current_frame()?)
    }

    /// The chosen layer's key at the frame shown: its transform's, else its opacity's.
    pub fn key_here_on_layer(&self) -> Option<RowKey> {
        self.row_key(KeyRow::Transform).or_else(|| self.row_key(KeyRow::Opacity))
    }

    /// Whether Add keyframe can go: keyframes on and no whole transform key at the frame shown.
    pub fn can_add_keyframe(&self) -> bool {
        self.keyframes_on() && self.row_key(KeyRow::Transform).is_none_or(|k| !k.whole)
    }

    /// Whether `row` has a key before or after the frame shown.
    pub fn row_neighbours(&self, row: KeyRow) -> (bool, bool) {
        let Some((k, now)) = self.chosen_keys().zip(self.current_frame()) else { return (false, false) };
        let frames = k.frames(row);
        (frames.iter().any(|f| *f < now), frames.iter().any(|f| *f > now))
    }

    /// How a new key moves on to the next one: chosen from the timeline's list before the key is set
    /// (the official help; smooth at first).
    pub fn key_interp(&self) -> Interp {
        self.key_interp
    }

    /// The chosen layer's keys changed by `f` at the frame shown, as one step called `name` (a run of
    /// the same change one step).
    fn edit_keys(
        &mut self,
        name: &'static str,
        run: Option<Edit>,
        f: impl FnOnce(&mut LayerKeys, u32) -> bool,
    ) -> bool {
        let target = self.key_target();
        if !self.keyframes_on() {
            return false;
        }
        self.name_step(name);
        self.edit_document(run, |e| {
            let Some(t) = e.document.animation.as_mut().and_then(Animation::timeline_mut) else { return false };
            let frame = t.current;
            t.keys_mut(target).is_some_and(|k| f(k, frame))
        })
    }

    /// Edit track › Enable keyframes on this layer: on (the keys it had before it was turned off are
    /// back) or off (its keys kept, nothing following them: the official help).
    pub fn toggle_keyframes(&mut self) -> bool {
        let id = self.key_target();
        let Some(opacity) = self.document.layer(id).map(|l| l.opacity) else { return false };
        if self.timeline().is_none() {
            return false;
        }
        let centre = self.document.first_centre();
        self.name_step("Enable keyframes on this layer");
        self.edit_document(None, |e| {
            let Some(a) = e.document.animation.as_mut() else { return false };
            a.editing = None;
            let Some(t) = a.timeline_mut() else { return false };
            match t.keyed.iter_mut().find(|k| k.layer == id) {
                Some(k) => {
                    k.on = !k.on;
                    if k.on {
                        k.set_own_opacity(opacity);
                    }
                }
                None => t.keyed.push(LayerKeys::new(id, centre, opacity)),
            }
            true
        })
    }

    /// Layer `id`'s opacity set to `v` (inside the opacity's own edit): keyed at the frame shown while
    /// its keyframes are on, else kept as its own for when they go off again.
    pub(crate) fn key_opacity(&mut self, id: LayerId, v: f32) {
        let interp = self.key_interp;
        let Some(a) = self.document.animation.as_mut() else { return };
        if a.active()
            && let Some(t) = a.timeline_mut()
        {
            let frame = t.current;
            if let Some(k) = t.keys_mut(id) {
                k.set(Channel::Opacity, frame, v, interp);
                return;
            }
        }
        for k in a.timelines.iter_mut().flat_map(|t| &mut t.keyed).filter(|k| k.layer == id) {
            k.set_own_opacity(v);
        }
    }

    /// The tool settings' Layer opacity with a keyed layer chosen: its keyframes' layer's, 0..1.
    pub fn set_key_opacity(&mut self, v: f32) -> bool {
        let id = self.key_target();
        self.set_opacity_of(id, v)
    }

    /// Edit track › Add keyframe: the chosen layer's transform as it stands keyed at the frame shown
    /// (GUESS: the transform alone, the row its track shows; the opacity has a key of its own).
    pub fn add_keyframe(&mut self) -> bool {
        self.toggle_row_key(KeyRow::Transform, false)
    }

    /// The tool settings' key button on `row`: a whole key at the frame shown taken away (when
    /// `remove`), else one set there as the layer stands.
    pub fn toggle_row_key(&mut self, row: KeyRow, remove: bool) -> bool {
        if self.row_key(row).is_some_and(|k| k.whole) {
            return remove && self.edit_keys("Delete keyframe", None, |k, f| k.remove_key(row, f));
        }
        let interp = self.key_interp;
        self.edit_keys("Add keyframe", None, |k, f| k.add_key(row, f, interp))
    }

    /// The timeline's Keyframe interpolation, and Edit track › Switch keyframe to hold / linear /
    /// smooth interpolation: the key at the frame shown, and the keys set from now on.
    pub fn set_key_interp(&mut self, interp: Interp) -> bool {
        self.key_interp = interp;
        self.mark_changed();
        if self.key_here_on_layer().is_none() {
            return false;
        }
        self.edit_keys("Keyframe interpolation", None, |k, f| {
            k.set_interp(KeyRow::Transform, f, interp) | k.set_interp(KeyRow::Opacity, f, interp)
        })
    }

    /// Edit track › Delete all keyframes (the layer's keyframes stay on).
    pub fn delete_all_keyframes(&mut self) -> bool {
        self.edit_keys("Delete all keyframes", None, |k, _| {
            let any = k.any_key();
            k.move_frames(|_| None);
            any
        })
    }

    /// The timeline's Delete keyframe: the chosen layer's key at the frame shown.
    pub fn delete_keyframe(&mut self) -> bool {
        self.edit_keys("Delete keyframe", None, |k, f| {
            k.remove_key(KeyRow::Transform, f) | k.remove_key(KeyRow::Opacity, f)
        })
    }

    /// Move frame › Previous / Next keyframe: the chosen layer's key before or after the frame shown.
    pub fn go_to_key(&mut self, next: bool) -> bool {
        self.go_to_key_of(&[KeyRow::Transform, KeyRow::Opacity], next)
    }

    /// The nearest key of `rows` before or after the frame shown gone to.
    pub fn go_to_key_of(&mut self, rows: &[KeyRow], next: bool) -> bool {
        let Some((k, now)) = self.chosen_keys().zip(self.current_frame()) else { return false };
        let frames = rows.iter().flat_map(|r| k.frames(*r));
        let to = if next { frames.filter(|f| *f > now).min() } else { frames.filter(|f| *f < now).max() };
        to.is_some_and(|f| self.go_to_frame(f))
    }

    // ---- where it stands, by numbers ----

    /// Where the chosen keyed layer stands at the frame shown.
    pub fn key_motion(&self) -> Option<Motion> {
        Some(self.chosen_keys()?.motion_at(self.current_frame()?))
    }

    /// Whether the chosen keyed layer scales whole only, its two ways together: a layer folder or a
    /// gradient layer (the official help).
    pub fn key_scales_whole(&self) -> bool {
        self.document
            .layer(self.key_target())
            .is_some_and(|l| l.kind == LayerKind::Gradient || (l.is_folder() && !l.anim_folder))
    }

    /// Whether scaling it keeps its proportions.
    pub fn key_keeps_aspect(&self) -> bool {
        self.key_scales_whole() || self.chosen_keys().is_some_and(|k| k.keep_aspect)
    }

    pub fn set_key_aspect(&mut self, on: bool) -> bool {
        self.edit_keys("Keep aspect ratio", None, |k, _| std::mem::replace(&mut k.keep_aspect, on) != on)
    }

    /// One number of where it stands typed or slid in the tool settings: keyed at the frame shown. A
    /// scale takes the other way with it while the proportions are kept; the centre of rotation moves
    /// with the picture staying where it is, as on the canvas (GUESS).
    pub fn set_key_number(&mut self, c: Channel, v: f32) -> bool {
        if c == Channel::Opacity {
            return self.set_key_opacity(v);
        }
        if !v.is_finite() {
            return false;
        }
        let (keep, interp) = (self.key_keeps_aspect(), self.key_interp);
        let run = Edit::Key(self.key_target(), c as u8, self.current_frame().unwrap_or(0));
        self.edit_keys(STEP, Some(run), |k, f| {
            let now = k.motion_at(f);
            let mut to = now;
            let follow = |old: f32, other: f32| if old.abs() > 1e-3 { other * v / old } else { v };
            match c {
                Channel::PlaceX => to.place.x = v,
                Channel::PlaceY => to.place.y = v,
                Channel::ScaleX => {
                    to.scale = Vec2::new(v, if keep { follow(now.scale.x, now.scale.y) } else { now.scale.y });
                }
                Channel::ScaleY => {
                    to.scale = Vec2::new(if keep { follow(now.scale.y, now.scale.x) } else { now.scale.x }, v);
                }
                Channel::Turn => to.turn = v,
                Channel::CentreX => to = now.with_centre(Vec2::new(v, now.centre.y)),
                Channel::CentreY => to = now.with_centre(Vec2::new(now.centre.x, v)),
                Channel::Opacity => {}
            }
            to != now && k.set_motion(f, to, interp)
        })
    }

    /// Whether the tool settings show the Transform rows' parts under their "+" (open at first: the
    /// official help's picture).
    pub fn key_rows_open(&self) -> bool {
        self.key_rows_open
    }

    pub fn toggle_key_rows_open(&mut self) {
        self.key_rows_open = !self.key_rows_open;
        self.mark_changed();
    }

    // ---- drawing on a keyed layer ----

    /// Whether Edit layers with active keyframes is on.
    pub fn key_editing(&self) -> bool {
        self.animation().is_some_and(|a| a.editing.is_some())
    }

    /// Edit track › Edit layers with active keyframes: the chosen keyed layer can be drawn on, shown
    /// as it is before its keys move it, the others faint (the official help; no undo step, never
    /// kept in a file).
    pub fn toggle_key_editing(&mut self) -> bool {
        let target = self.key_target();
        if !self.keyframes_on() {
            return false;
        }
        self.stop_playing();
        let Some(a) = self.document.animation.as_mut() else { return false };
        a.editing = if a.editing.is_some() { None } else { Some(target) };
        self.changed();
        true
    }

    /// Edit layers with active keyframes goes off when another track is chosen (the official help).
    pub(super) fn key_editing_follows(&mut self) {
        let target = self.key_target();
        if let Some(a) = self.document.animation.as_mut()
            && a.editing.is_some_and(|id| id != target)
        {
            a.editing = None;
        }
    }

    // ---- the box on the canvas ----

    /// The part of a keyed layer's own picture its box goes round: the output frame (the official
    /// help), else the canvas.
    fn key_area(&self) -> [f32; 4] {
        let whole = craftstudiopaint_engine::geom::IRect::from_size(self.document.width, self.document.height);
        let f = self.animation().and_then(|a| a.frame).filter(|f| !f.is_empty()).unwrap_or(whole);
        [f.x0, f.y0, f.x1, f.y1].map(|v| v as f32)
    }

    /// The object tool's box round the chosen keyed layer (none: its keyframes are off, the timeline
    /// is, the layer is being drawn on or the animation plays).
    pub fn key_box(&self) -> Option<KeyBox> {
        if self.playing() || self.key_editing() || !self.animation().is_some_and(Animation::active) {
            return None;
        }
        let motion = self.key_motion()?;
        let [x0, y0, x1, y1] = self.key_area();
        let m = motion.map().then(self.to_screen());
        let corners = [Vec2::new(x0, y0), Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1)].map(|p| m.apply(p));
        if !corners.iter().all(|c| c.is_finite()) {
            return None;
        }
        // the turning handle stands off the top's middle, away from the foot's
        let [tl, tr, br, bl] = corners;
        let (top, foot) = ((tl + tr) * 0.5, (bl + br) * 0.5);
        let up = (top - foot).normalized_or(Vec2::new(0.0, -1.0));
        let turn = top + up * (OBJECT_TURN * self.viewport.density.max(0.1));
        Some(KeyBox { corners, turn, centre: self.to_screen().apply(motion.place) })
    }

    /// Move within transformation frame by dragging › Enable on all layers (as shipped off: the
    /// official help): a drag inside a keyed layer's box where nothing of it is drawn moves it too.
    pub fn object_move_all(&self) -> bool {
        self.object_move_all
    }

    pub fn set_object_move_all(&mut self, on: bool) {
        if on != self.object_move_all {
            self.object_move_all = on;
            self.mark_changed();
        }
    }

    /// A press with the object tool at screen point `at` (`p` on the canvas) on the chosen keyed
    /// layer's box: whether it took it.
    pub(super) fn key_press(&mut self, at: Vec2, p: Vec2) -> bool {
        let Some(b) = self.key_box() else { return false };
        let reach = self.handle_reach();
        let edge = |i: usize| {
            let (Some(a), Some(c)) = (b.corners.get(i), b.corners.get((i + 1) % 4)) else { return false };
            segment_distance(at, *a, *c) <= reach / 2.0
        };
        let (cx, cy) = (p.x.floor() as i32, p.y.floor() as i32);
        let grab = if let Some(h) = b.handles().iter().position(|q| q.distance(at) <= reach) {
            KeyGrab::Scale(h)
        } else if b.turn.distance(at) <= reach {
            KeyGrab::Turn
        } else if b.centre.distance(at) <= reach {
            KeyGrab::Centre
        } else if (0..4).any(edge)
            || self.document.drawn_in(self.key_target(), cx, cy)
            || (self.object_move_all && inside_quad(&b.corners, at))
        {
            KeyGrab::Move
        } else {
            return false;
        };
        self.key_start(grab, p)
    }

    /// The chosen keyed layer's drawing pressed at canvas point `p`: it moves.
    pub(super) fn key_press_drawing(&mut self, p: Vec2) -> bool {
        self.key_box().is_some() && self.key_start(KeyGrab::Move, p)
    }

    fn key_start(&mut self, grab: KeyGrab, from: Vec2) -> bool {
        let (Some(was), Some(start), Some(frame)) =
            (self.chosen_keys().cloned(), self.key_motion(), self.current_frame())
        else {
            return false;
        };
        let before = self.snapshot();
        self.key_drag = Some(KeyDrag { target: self.key_target(), frame, grab, from, was, start, before });
        true
    }

    /// The drag goes on to screen point `at`: the key at the frame shown made or changed.
    pub(super) fn key_drag_to(&mut self, at: Vec2) {
        let Some(p) = self.screen_to_canvas(at) else { return };
        let (keep, area, interp) = (self.key_keeps_aspect(), self.key_area(), self.key_interp);
        let Some(d) = self.key_drag.as_ref() else { return };
        let by = p - d.from;
        let s = d.start;
        let to = match d.grab {
            KeyGrab::Move => Motion { place: s.place + by, ..s },
            KeyGrab::Turn => {
                let angle = |q: Vec2| (q - s.place).y.atan2((q - s.place).x).to_degrees();
                let turned = (angle(p) - angle(d.from) + 180.0).rem_euclid(360.0) - 180.0;
                Motion { turn: s.turn + turned, ..s }
            }
            KeyGrab::Scale(h) => scaled(s, area, h, by, keep),
            KeyGrab::Centre => match s.map().inverse() {
                Some(back) => s.with_centre(back.apply(s.place + by)),
                None => s,
            },
        };
        let (target, frame, mut keys) = (d.target, d.frame, d.was.clone());
        // (let go where it was pressed, it keys nothing)
        if to != s {
            keys.set_motion(frame, to, interp);
        }
        if let Some(k) =
            self.document.animation.as_mut().and_then(Animation::timeline_mut).and_then(|t| t.keys_mut(target))
        {
            *k = keys;
        }
        self.changed();
    }

    /// The drag ends: one undo step when it changed anything.
    pub(super) fn key_release(&mut self) {
        let Some(d) = self.key_drag.take() else { return };
        if d.before.document != self.document {
            self.history.record(d.before, STEP.to_owned());
            self.edits += 1;
            self.changed();
        }
    }

    pub(super) fn key_dragging(&self) -> bool {
        self.key_drag.is_some()
    }
}

/// Where a layer standing at `s` stands with handle `h` of the box round `area` (its own pixels)
/// dragged `by` on the canvas: the opposite side stays where it is, as the transform's box has it.
fn scaled(s: Motion, area: [f32; 4], h: usize, by: Vec2, keep: bool) -> Motion {
    let mut now = Placement::new(area);
    now.scale = (s.scale.x / 100.0, s.scale.y / 100.0);
    now.angle = s.turn;
    let middle = now.centre();
    now.offset = s.map().apply(middle) - middle;
    let corners = KeyBox { corners: now.corners(), turn: Vec2::ZERO, centre: Vec2::ZERO };
    let Some(handle) = corners.handles().get(h).copied() else { return s };
    let mut to = super::transforming::scaled_by_handle(now, h, handle + by, keep);
    let least = |v: f32| if v.abs() < LEAST_SCALE / 100.0 { (LEAST_SCALE / 100.0).copysign(v) } else { v };
    if !(to.scale.0.is_finite() && to.scale.1.is_finite() && to.offset.is_finite()) {
        return s;
    }
    to.scale = (least(to.scale.0), least(to.scale.1));
    Motion { scale: Vec2::new(to.scale.0 * 100.0, to.scale.1 * 100.0), place: to.map().apply(s.centre), ..s }
}

/// How far `p` is from the line between `a` and `b`.
fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    let t = if d.dot(d) > 1e-9 { ((p - a).dot(d) / d.dot(d)).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + d * t)
}

#[cfg(test)]
#[path = "keying_tests.rs"]
mod tests;
