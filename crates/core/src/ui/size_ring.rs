//! The brush's size shown on the canvas while it is dragged (Preferences › Tools › Brush/line): a ring
//! as wide as the brush where the drag started, a dark line beside a light one so that it shows on
//! any picture. GUESS: its place and look (the setting is read, its ring isn't measured).

use super::Ui;
use super::draw::Out;
use crate::editor::Editor;
use crate::touch::Touches;

const DARK: u32 = 0x202020;
const LIGHT: u32 = 0xF0F0F0;

pub(super) fn draw(out: &mut Out, ui: &Ui, e: &Editor, t: &Touches) {
    let Some(at) = t.size_drag().filter(|_| e.prefs().more.size_ring) else { return };
    let (d, line) = (ui.density, 1.0 / ui.density);
    let r = e.settings().size_px() * e.zoom() / 2.0 / d;
    let canvas = ui.layout_frame().canvas;
    out.clip(canvas);
    out.ring(at.x / d, at.y / d, r, DARK, line);
    out.ring(at.x / d, at.y / d, r + line, LIGHT, line);
    out.unclip();
}
