//! The tool settings' rows of a layer its keyframes move, with the object tool: where it stands at
//! the frame shown and a key button beside each.

use craftstudiopaint_engine::animation::{Channel, Interp, KeyRow};

use super::{Control, KeyMark, PropertyRow, operation_item, slider};
use crate::editor::Editor;

/// The key row whose button is on tool settings row `id`.
pub(super) fn key_row_of(id: u32) -> Option<KeyRow> {
    use operation_item::*;
    match id {
        KEY_TRANSFORM => Some(KeyRow::Transform),
        KEY_PLACE => Some(KeyRow::Place),
        KEY_SCALE => Some(KeyRow::Scale),
        KEY_TURN => Some(KeyRow::Turn),
        KEY_CENTRE => Some(KeyRow::Centre),
        KEY_OPACITY => Some(KeyRow::Opacity),
        _ => None,
    }
}

/// Whether row `id` is one of a keyed layer's, which leave room for the key buttons.
pub fn is_key_row(id: u32) -> bool {
    (operation_item::KEY_TRANSFORM..=operation_item::KEY_OPACITY).contains(&id)
}

/// The colour a key moving on by `interp` is drawn in (measured in the official help's pictures).
pub fn key_colour(interp: Interp) -> u32 {
    match interp {
        Interp::Hold => 0xC0C000,
        Interp::Linear => 0x40C060,
        Interp::Smooth => 0xB0B0FF,
    }
}

/// A keyed layer's rows with the object tool (the official help's "Transform image" and "Layer"
/// categories, in their order): what each stands at at the frame shown, a key button beside each.
pub(super) fn key_rows(e: &Editor) -> Option<Vec<PropertyRow>> {
    use operation_item::*;
    let m = e.key_motion().filter(|_| !e.key_editing())?;
    let mark = |row: KeyRow| {
        let here = e.row_key(row);
        let (before, after) = e.row_neighbours(row);
        KeyMark {
            whole: here.is_some_and(|k| k.whole),
            part: here.is_some_and(|k| !k.whole),
            colour: key_colour(here.map_or(Interp::Smooth, |k| k.interp)),
            before,
            after,
        }
    };
    let (w, h) = e.canvas_size();
    // a number past its slider's ends widens them, so it is never shown as another
    let wide = |lo: f32, hi: f32, v: f32| slider(lo.min(v), hi.max(v), 0.1, v, "");
    // (GUESS: the sliders' ranges: twice the canvas either side of it, a thousand percent, two turns)
    let place = |side: u32, v: f32| wide(-2.0 * side as f32, 3.0 * side as f32, v);
    let percent = |v: f32| wide(1.0, 1000.0, v);
    let heading = |id, label: &str, row| PropertyRow::new(id, label, Control::Label).under(false).keyed(mark(row));
    let open = e.key_rows_open();
    let mut rows =
        vec![PropertyRow::new(KEY_TRANSFORM, "Transform", Control::Label).plus(open).keyed(mark(KeyRow::Transform))];
    if open {
        rows.extend([
            heading(KEY_PLACE, "Position", KeyRow::Place),
            PropertyRow::new(KEY_PLACE_X, "X", place(w, m.place.x)).under(false),
            PropertyRow::new(KEY_PLACE_Y, "Y", place(h, m.place.y)).under(false),
            heading(KEY_SCALE, "Scale ratio", KeyRow::Scale),
        ]);
        // (the official help: a layer folder or a gradient layer scales whole, without the tick)
        if e.key_scales_whole() {
            rows.push(PropertyRow::new(KEY_SCALE_W, "Scale ratio", percent(m.scale.x)).under(false));
        } else {
            rows.extend([
                PropertyRow::new(KEY_SCALE_W, "W", percent(m.scale.x)).under(false),
                PropertyRow::new(KEY_SCALE_H, "H", percent(m.scale.y)).under(false),
                PropertyRow::new(KEY_ASPECT, "Keep aspect ratio", Control::Toggle { on: e.key_keeps_aspect() })
                    .under(false),
            ]);
        }
        rows.extend([
            PropertyRow::new(KEY_TURN, "Rotation angle", wide(-720.0, 720.0, m.turn))
                .under(false)
                .keyed(mark(KeyRow::Turn)),
            heading(KEY_CENTRE, "Center of rotation", KeyRow::Centre),
            PropertyRow::new(KEY_CENTRE_X, "X", place(w, m.centre.x)).under(false),
            PropertyRow::new(KEY_CENTRE_Y, "Y", place(h, m.centre.y)).under(true),
        ]);
    }
    let opacity = e.document().layer(e.key_target()).map_or(1.0, |l| l.opacity);
    rows.push(
        PropertyRow::new(KEY_OPACITY, "Layer opacity", slider(0.0, 100.0, 1.0, (opacity * 100.0).round(), ""))
            .keyed(mark(KeyRow::Opacity)),
    );
    Some(rows)
}

/// A keyed layer's row set: its number at the frame shown.
pub(super) fn set_key_row(e: &mut Editor, id: u32, value: f32) -> bool {
    use operation_item::*;
    let channel = match id {
        KEY_PLACE_X => Channel::PlaceX,
        KEY_PLACE_Y => Channel::PlaceY,
        KEY_SCALE_W => Channel::ScaleX,
        KEY_SCALE_H => Channel::ScaleY,
        KEY_TURN => Channel::Turn,
        KEY_CENTRE_X => Channel::CentreX,
        KEY_CENTRE_Y => Channel::CentreY,
        KEY_OPACITY => return e.set_key_opacity(value / 100.0),
        KEY_ASPECT => return e.set_key_aspect(value >= 0.5),
        _ => return false,
    };
    e.set_key_number(channel, value)
}
