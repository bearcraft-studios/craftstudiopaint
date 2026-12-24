//! A 3D layer's overlay with the object tool: the ground's grid, the picked object's box and its
//! root manipulator (GUESSES: colours and sizes unmeasured, the arms red X, green Y, blue Z), and its
//! two bars: the **movement manipulator** over what is picked, the **object launcher** under it (read:
//! the places, the buttons and their order).
//!
//! GUESSES (unmeasured): the bars' look (the selection launcher's), their buttons' size (a finger's,
//! [`TOUCH_PITCH`], on a phone and a tablet), the movement manipulator at the canvas's top while
//! nothing is picked, the launcher only under picked objects.

use super::Ui;
use super::build::{LAUNCHER_H, LAUNCHER_PITCH};
use super::draw::{Out, R};
use super::hits::{ChoiceId, Hit};
use super::icons::Icon;
use super::theme::{Theme, ThemeKind};
use crate::editor::Editor;
use crate::editor::model3d::{Manipulator3d, MoveMode};
use crate::panels::{self, scene_item};

/// The movement manipulator's buttons: its modes in order, then Snap to 3D models.
pub(super) const MOVE_BUTTONS: [(Icon, &str); 9] = [
    (Icon::TurnCamera3d, "Rotate camera"),
    (Icon::MoveCamera3d, "Translate camera"),
    (Icon::CameraNear3d, "Move camera back and forth"),
    (Icon::MovePlane3d, "Move on plane"),
    (Icon::TurnView3d, "Rotate camera view"),
    (Icon::TurnPlane3d, "Rotate plane"),
    (Icon::TurnSpace3d, "Rotate in 3D space"),
    (Icon::SnapMove3d, "Snap and move"),
    (Icon::Snap3d, "Snap to 3D models"),
];

/// The object launcher's buttons (its Register button is not built).
pub(super) const LAUNCHER_BUTTONS: [(u32, Icon, &str); 8] = [
    (scene_item::PREVIOUS, Icon::ChevronLeft, "Previous object"),
    (scene_item::NEXT, Icon::ChevronRight, "Next object"),
    (scene_item::SHOW_LIST, Icon::ObjectList3d, "Object list"),
    (scene_item::PRESET, Icon::Camera3d, "Camera angle"),
    (scene_item::CENTRE, Icon::FocusTarget, "Focus on editing target"),
    (scene_item::GROUND, Icon::Ground3d, "Ground"),
    (scene_item::RESET_SCALE, Icon::ResetScale3d, "Reset scale"),
    (scene_item::RESET_TURN, Icon::ResetRotation3d, "Reset rotation"),
];

/// A button's width and height where fingers press it (narrower where the canvas is).
pub(crate) const TOUCH_PITCH: f32 = 40.0;
/// How tall it takes a finger, past the bar's edges.
pub(crate) const TOUCH_REACH: f32 = 44.0;
/// Between a bar and what is picked.
const GAP: f32 = 12.0;
/// Between the two bars at least.
const APART: f32 = 6.0;
/// Round the manipulator's handles (a bar never covers one).
const HANDLE_ROOM: f32 = 10.0;

/// The movement manipulator's place and the launcher's (while objects are picked), and a button's
/// width, over the chosen 3D layer in the canvas window `canvas`.
pub(super) fn places(ui: &Ui, e: &Editor, canvas: R) -> Option<(R, Option<R>, f32)> {
    if !e.scene_editable() {
        return None;
    }
    let m = e.manipulator_3d()?;
    let d = ui.density.max(1e-3);
    let touch = ui.work.app || ui.mobile_shown();
    let n = MOVE_BUTTONS.len() as f32;
    let (pitch, h) =
        if touch { (TOUCH_PITCH.min((canvas.w - 8.0) / n), TOUCH_PITCH) } else { (LAUNCHER_PITCH, LAUNCHER_H) };
    let w = pitch * n + 2.0;
    let canvas = if ui.simple { super::simple::launcher_room(ui, w, 2.0 * h + APART) } else { canvas };
    let left = |w: f32, mid: f32| (mid - w / 2.0).clamp(canvas.x, (canvas.right() - w).max(canvas.x));
    let last = (canvas.bottom() - h - 2.0).max(canvas.y);
    let picked = m.bounds.map(|(lo, hi)| {
        let mut b = (lo.x / d, lo.y / d, hi.x / d, hi.y / d);
        let points = m.handles.iter().flat_map(|h| h.axes.into_iter().chain([h.turn, h.scale]));
        for p in points {
            let (y0, y1) = (p.y / d - HANDLE_ROOM, p.y / d + HANDLE_ROOM);
            (b.1, b.3) = (b.1.min(y0), b.3.max(y1));
        }
        b
    });
    let Some((x0, y0, x1, y1)) = picked.filter(|b| [b.0, b.1, b.2, b.3].iter().all(|v| v.is_finite())) else {
        return Some((R::new(left(w, canvas.x + canvas.w / 2.0), canvas.y + GAP, w, h), None, pitch));
    };
    let mid = (x0 + x1) / 2.0;
    let mut top = (y0 - GAP - h).clamp(canvas.y + 2.0, last.max(canvas.y + 2.0));
    let mut under = (y1 + GAP).clamp(canvas.y, last);
    if under < top + h + APART {
        under = (top + h + APART).min(last);
        top = under - h - APART;
    }
    let lw = pitch * LAUNCHER_BUTTONS.len() as f32 + 2.0;
    let launcher = ui.object_launcher.then(|| R::new(left(lw, mid), under, lw, h));
    Some((R::new(left(w, mid), top, w, h), launcher, pitch))
}

/// The object tool's two bars over the chosen 3D layer.
pub(super) fn bars(out: &mut Out, ui: &Ui, e: &Editor, canvas: R, th: &Theme) {
    let Some((modes, launcher, pitch)) = places(ui, e, canvas) else { return };
    let light = ui.mobile_shown() && ui.theme() == ThemeKind::Light;
    let ground = if light { super::mobile::LAUNCHER } else { th.launcher };
    let size = if pitch > LAUNCHER_PITCH { 22.0 } else { 18.0 };
    let mut button = |bar: R, k: usize, icon: Icon, hit: Hit, on: bool, enabled: bool| {
        if k == 0 {
            out.rect(bar, th.launcher_rim);
            out.rect(bar.inset(1.0 / 1.5), ground);
            out.hit(bar, Hit::Block);
        }
        let b = R::new(bar.x + 1.0 + k as f32 * pitch, bar.y, pitch, bar.h);
        if on {
            out.rect(b.inset(1.0), th.chosen);
        } else if enabled && ui.hover == Some(hit) {
            out.rect(b.inset(1.0), th.hover);
        }
        out.icon(b, icon, size, if enabled { th.icon } else { th.text_disabled });
        if enabled {
            let more = if pitch > LAUNCHER_PITCH { (TOUCH_REACH - b.h).max(0.0) / 2.0 } else { 0.0 };
            out.hit(R::new(b.x, b.y - more, b.w, b.h + 2.0 * more), hit);
        }
    };
    let tools = e.scene_tools();
    let locked = e.scene().is_some_and(|s| s.camera.locked);
    let picked = e.scene().is_some_and(|s| !s.picked.is_empty());
    for (k, (icon, _)) in MOVE_BUTTONS.iter().enumerate() {
        let mode = MoveMode::ALL.get(k).copied();
        let on = mode.map_or(tools.snap, |m| tools.mode == Some(m));
        // the camera's three while it isn't locked; the objects' while some are picked
        let enabled = if k < 3 { !locked } else { picked || mode.is_none() };
        button(modes, k, *icon, Hit::Move3d(k as u8), on, enabled || on);
    }
    let Some(bar) = launcher else { return };
    for (k, (item, icon, _)) in LAUNCHER_BUTTONS.iter().enumerate() {
        let enabled = panels::find_row(e, *item).is_some_and(|r| r.enabled);
        let list = *item == scene_item::PRESET;
        let hit = if list { Hit::Choice(ChoiceId::Prop(*item)) } else { Hit::PropButton(*item, 0) };
        button(bar, k, *icon, hit, false, enabled);
    }
}

const GRID: u32 = 0x8C8C8C;
const BOX: u32 = 0x3C8CFF;
const AXES: [u32; 3] = [0xE03030, 0x30B030, 0x3060E0];

/// Draws `m` (screen pixels) over the canvas at density `d`.
pub(super) fn manipulator(out: &mut Out, m: &Manipulator3d, d: f32) {
    for (a, b) in &m.grid {
        out.line(a.x / d, a.y / d, b.x / d, b.y / d, GRID, 1.0);
    }
    for (a, b) in &m.edges {
        out.line(a.x / d, a.y / d, b.x / d, b.y / d, BOX, 1.0);
    }
    let Some(h) = m.handles else { return };
    let (cx, cy) = (h.middle.x / d, h.middle.y / d);
    for (end, colour) in h.axes.iter().zip(AXES) {
        out.line(cx, cy, end.x / d, end.y / d, colour, 2.0);
        out.disc(end.x / d, end.y / d, 4.5, 0xFFFFFF);
        out.disc(end.x / d, end.y / d, 3.5, colour);
    }
    out.disc(cx, cy, 3.0, 0xFFFFFF);
    out.disc(h.turn.x / d, h.turn.y / d, 6.0, 0xFFFFFF);
    out.ring(h.turn.x / d, h.turn.y / d, 6.0, AXES[1], 1.5);
    let r = R::new(h.scale.x / d - 5.0, h.scale.y / d - 5.0, 10.0, 10.0);
    out.rect(r, 0xFFFFFF);
    out.outline(r, BOX, 1.5, 0.0);
}
