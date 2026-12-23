//! A 3D layer's overlay with the object tool: the ground's grid, the picked object's box and its
//! root manipulator (GUESSES: colours and sizes unmeasured, the arms red X, green Y, blue Z).

use super::draw::{Out, R};
use crate::editor::model3d::Manipulator3d;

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
