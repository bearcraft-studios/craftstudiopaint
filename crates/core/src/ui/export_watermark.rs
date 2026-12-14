//! The export settings' Watermark group and its Watermark settings page: the picture, its blend
//! mode and opacity, tiling, its turn, scale and place (the rows read; their places and ranges
//! ours).

use craftstudiopaint_engine::document::LAYER_MODES;

use super::dialog::ExportSettings;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use crate::watermark::{TILE_DIRECTIONS, TILE_MODES, Watermark};

/// The first of the watermark's buttons (`ToggleId::Export`): the group's check, the button
/// opening the page, the page's OK and Cancel, its Tiling check and Reset transformation.
pub const FIRST: u8 = 60;
pub const ON: u8 = 60;
pub const OPEN: u8 = 61;
pub const OK: u8 = 62;
pub const CANCEL: u8 = 63;
pub const TILING: u8 = 65;
pub const RESET: u8 = 66;
/// The page's lists (`ChoiceId::AdjustList`).
pub const BLEND_LIST: u8 = 103;
pub const MODE_LIST: u8 = 104;
pub const DIRECTION_LIST: u8 = 105;
/// The page's number fields (`FieldId::Adjust`): opacity, rotation angle, scale ratio, the
/// place across and down.
pub const OPACITY: u8 = 10;
pub const ROTATION: u8 = 11;
pub const SCALE: u8 = 12;
pub const POS_X: u8 = 13;
pub const POS_Y: u8 = 14;

/// A watermark button pressed (`k`) with the settings `x`.
pub fn press(x: &mut ExportSettings, k: u8) {
    let w = &mut x.options.watermark;
    match k {
        ON => w.on = !w.on,
        OPEN if x.watermark_before.is_none() => x.watermark_before = Some(w.clone()),
        OK => x.watermark_before = None,
        CANCEL => {
            if let Some(before) = x.watermark_before.take() {
                *w = before;
            }
        }
        TILING => w.tiling = !w.tiling,
        RESET => w.reset_transform(),
        _ => {}
    }
}

/// A field's text as the page shows it.
pub fn field(w: &Watermark, id: u8) -> Option<String> {
    let short = |v: f32| {
        let s = format!("{:.1}", v + 0.0);
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    Some(match id {
        OPACITY => w.opacity.to_string(),
        ROTATION => short(w.rotation),
        SCALE => short(w.scale),
        POS_X => short(w.position.0 * 100.0),
        POS_Y => short(w.position.1 * 100.0),
        _ => return None,
    })
}

/// A field typed (ours: opacity 0 to 100, the turn -360 to 360 degrees, the scale 1 to 1000 %,
/// the place 0 to 100 % of the picture across and down); whether it was one of the page's.
pub fn set_field(w: &mut Watermark, id: u8, text: &str) -> bool {
    if !(OPACITY..=POS_Y).contains(&id) {
        return false;
    }
    let t = text.trim().trim_end_matches(['%', '°']).trim().replace(',', ".");
    let Some(v) = t.parse::<f32>().ok().filter(|v| v.is_finite()) else { return true };
    match id {
        OPACITY => w.opacity = v.round().clamp(0.0, 100.0) as u8,
        ROTATION => w.rotation = v.clamp(-360.0, 360.0),
        SCALE => w.scale = v.clamp(1.0, 1000.0),
        POS_X => w.position.0 = (v / 100.0).clamp(0.0, 1.0),
        _ => w.position.1 = (v / 100.0).clamp(0.0, 1.0),
    }
    true
}

/// Whether `list` is one of the page's.
pub fn is_list(list: u8) -> bool {
    matches!(list, BLEND_LIST | MODE_LIST | DIRECTION_LIST)
}

/// The page's lists' items and the one shown.
pub fn choices(w: &Watermark, list: u8) -> Option<(Vec<String>, Option<usize>)> {
    Some(match list {
        BLEND_LIST => {
            (LAYER_MODES.iter().map(|m| m.name().to_owned()).collect(), LAYER_MODES.iter().position(|m| *m == w.blend))
        }
        MODE_LIST => {
            (TILE_MODES.iter().map(|m| m.1.to_owned()).collect(), TILE_MODES.iter().position(|m| m.0 == w.mode))
        }
        DIRECTION_LIST => (
            TILE_DIRECTIONS.iter().map(|m| m.1.to_owned()).collect(),
            TILE_DIRECTIONS.iter().position(|m| m.0 == w.direction),
        ),
        _ => return None,
    })
}

/// Item `i` of one of the page's lists chosen.
pub fn choose(w: &mut Watermark, list: u8, i: usize) {
    match list {
        BLEND_LIST => w.blend = LAYER_MODES.get(i).copied().unwrap_or(w.blend),
        MODE_LIST => w.mode = TILE_MODES.get(i).map_or(w.mode, |m| m.0),
        DIRECTION_LIST => w.direction = TILE_DIRECTIONS.get(i).map_or(w.direction, |m| m.0),
        _ => {}
    }
}

/// The page's box over the settings dialog at `r`.
pub fn page_rect(r: R) -> R {
    let (w, h) = (420.0, 320.0);
    R::new(r.x + (r.w - w) / 2.0, r.y + 60.0, w, h)
}

/// The page drawn over the settings.
pub fn draw_page(out: &mut Out, r: R, x: &ExportSettings, th: &Theme, typing: Option<FieldId>) {
    let w = &x.options.watermark;
    let b = page_rect(r);
    out.hit(r, Hit::Block);
    out.rect_a(R::new(b.x + 3.0, b.y + 3.0, b.w, b.h), 0x5000_0000, 2.0);
    out.rect(b, th.bar);
    out.outline(b, th.menu_rim, 1.0, 0.0);
    let (bar, _) = b.split_top(21.0);
    out.rect(bar, th.header);
    out.text(bar, "Watermark settings", TEXT, th.text_dim, Align::Centre);
    out.hit(b, Hit::Block);
    let label = |out: &mut Out, y: f32, text: &str, live: bool| {
        let colour = if live { th.text } else { th.text_disabled };
        out.text(R::new(b.x + 12.0, b.y + y, 106.0, 20.0), text, TEXT, colour, Align::Left);
    };
    let button = |out: &mut Out, at: R, text: &str, hit: Hit, chosen: bool| {
        out.round(at, if chosen { th.chosen } else { th.field }, 2.0);
        out.text(at, text, TEXT, th.text, Align::Centre);
        out.hit(at, hit);
    };
    let dropdown = |out: &mut Out, y: f32, text: &str, list: u8, live: bool| {
        let d = R::new(b.x + 120.0, b.y + y, 200.0, 20.0);
        out.round(d, th.field, 2.0);
        let colour = if live { th.text } else { th.text_disabled };
        out.text(R::new(d.x, d.y, d.w - 18.0, d.h), text, TEXT, colour, Align::Centre);
        out.icon(R::new(d.right() - 20.0, d.y, 18.0, d.h), Icon::ChevronDown, 14.0, th.icon);
        out.hit(d, if live { Hit::Choice(ChoiceId::AdjustList(list)) } else { Hit::Block });
    };
    let number = |out: &mut Out, y: f32, id: u8, unit: &str| {
        let f = R::new(b.x + 120.0, b.y + y, 72.0, 20.0);
        out.rect(f, th.list);
        out.outline(f, th.splitter, 1.0, 0.0);
        if typing != Some(FieldId::Adjust(id)) {
            let text = field(w, id).unwrap_or_default();
            out.text(R::new(f.x + 4.0, f.y, f.w - 6.0, f.h), text, TEXT, th.text, Align::Left);
        }
        out.hit(f, Hit::Field(FieldId::Adjust(id)));
        out.text(R::new(f.right() + 6.0, f.y, 30.0, f.h), unit, TEXT, th.text_dim, Align::Left);
    };
    // the picture: its name and the button choosing its file
    label(out, 30.0, "Image:", true);
    let name = w.picture.as_ref().map_or("None", |p| p.name.as_str());
    out.clip(R::new(b.x + 120.0, b.y + 30.0, 180.0, 20.0));
    out.text(R::new(b.x + 120.0, b.y + 30.0, 180.0, 20.0), name, TEXT, th.text, Align::Left);
    out.unclip();
    button(out, R::new(b.x + 310.0, b.y + 30.0, 98.0, 21.0), "Files", Hit::Act(Action::WatermarkPicture), false);
    label(out, 56.0, "Blending mode:", true);
    dropdown(out, 56.0, w.blend.name(), BLEND_LIST, true);
    label(out, 82.0, "Opacity:", true);
    number(out, 82.0, OPACITY, "%");
    // tiling: its check, then how and which way (live once ticked)
    let tick = R::new(b.x + 12.0, b.y + 111.0, 14.0, 14.0);
    out.rect(tick, th.list);
    out.outline(tick, th.separator, 1.0, 0.0);
    if w.tiling {
        out.icon(tick, Icon::Check, 12.0, th.text);
    }
    out.text(R::new(tick.right() + 6.0, b.y + 108.0, 200.0, 20.0), "Tiling", TEXT, th.text, Align::Left);
    out.hit(R::new(tick.x, b.y + 108.0, 90.0, 20.0), Hit::Toggle(ToggleId::Export(TILING)));
    let mode = TILE_MODES.iter().find(|m| m.0 == w.mode).map_or("", |m| m.1);
    label(out, 134.0, "Tiling mode:", w.tiling);
    dropdown(out, 134.0, mode, MODE_LIST, w.tiling);
    let direction = TILE_DIRECTIONS.iter().find(|m| m.0 == w.direction).map_or("", |m| m.1);
    label(out, 160.0, "Tiling direction:", w.tiling);
    dropdown(out, 160.0, direction, DIRECTION_LIST, w.tiling);
    // the turn, the scale and the place
    label(out, 186.0, "Rotation angle:", true);
    number(out, 186.0, ROTATION, "°");
    label(out, 212.0, "Scale ratio:", true);
    number(out, 212.0, SCALE, "%");
    label(out, 238.0, "Position (X):", true);
    number(out, 238.0, POS_X, "%");
    label(out, 264.0, "Position (Y):", true);
    number(out, 264.0, POS_Y, "%");
    let foot = b.y + 290.0;
    button(
        out,
        R::new(b.x + 12.0, foot, 150.0, 21.0),
        "Reset transformation",
        Hit::Toggle(ToggleId::Export(RESET)),
        false,
    );
    button(out, R::new(b.x + 250.0, foot, 74.0, 21.0), "OK", Hit::Toggle(ToggleId::Export(OK)), true);
    button(out, R::new(b.x + 334.0, foot, 74.0, 21.0), "Cancel", Hit::Toggle(ToggleId::Export(CANCEL)), false);
}
