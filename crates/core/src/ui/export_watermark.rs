//! The export settings' Watermark group and its Watermark settings page: a preview of the output
//! with the watermark on it, moved, scaled and turned by its frame's handles; the picture, its
//! blend mode and opacity, tiling, the noise pattern and its strength, Reset transformation (the
//! rows read; their places, the preview's size and the handles' ways ours).

use craftstudiopaint_engine::document::LAYER_MODES;

use super::dialog::ExportSettings;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, SliderId, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use crate::watermark::{TILE_DIRECTIONS, TILE_MODES, Watermark};

/// The first of the watermark's buttons (`ToggleId::Export`): the group's check, the button
/// opening the page, the page's OK and Cancel, its Tiling check and Reset transformation; the
/// noise pattern's checks (the group's and the page's); the no-picture question's Yes and No.
pub const FIRST: u8 = 60;
pub const ON: u8 = 60;
pub const OPEN: u8 = 61;
pub const OK: u8 = 62;
pub const CANCEL: u8 = 63;
pub const TILING: u8 = 65;
pub const RESET: u8 = 66;
pub const NOISE: u8 = 67;
pub const ASK_YES: u8 = 68;
pub const ASK_NO: u8 = 69;
/// The page's lists (`ChoiceId::AdjustList`).
pub const BLEND_LIST: u8 = 103;
pub const MODE_LIST: u8 = 104;
pub const DIRECTION_LIST: u8 = 105;
/// The page's number fields (`FieldId::Adjust`): opacity and the noise's strength.
pub const OPACITY: u8 = 10;
pub const STRENGTH: u8 = 15;

/// The preview's handles (`SliderId::Watermark`): inside the frame moves it, the corners scale it
/// both ways keeping its shape, the sides one way, anywhere else in the preview turns it (ours).
pub const MOVE: u8 = 0;
/// Corners 1..=4 (top left, top right, bottom right, bottom left), sides 5..=8 (top, right,
/// bottom, left).
pub const CORNER: u8 = 1;
pub const SIDE: u8 = 5;
pub const TURN: u8 = 9;

/// A watermark button pressed (`k`) with the settings `x`.
pub fn press(x: &mut ExportSettings, k: u8) {
    let out = x.out_size();
    match k {
        ON => x.options.watermark.on = !x.options.watermark.on,
        NOISE => x.options.noise.on = !x.options.noise.on,
        OPEN if x.watermark_before.is_none() => {
            x.watermark_before = Some((x.options.watermark.clone(), x.options.noise))
        }
        OK => x.watermark_before = None,
        CANCEL => {
            if let Some((before, noise)) = x.watermark_before.take() {
                (x.options.watermark, x.options.noise) = (before, noise);
            }
        }
        TILING => x.options.watermark.tiling = !x.options.watermark.tiling,
        RESET => x.options.watermark.reset_transform(out),
        _ => {}
    }
}

/// A field's text as the page shows it.
pub fn field(x: &ExportSettings, id: u8) -> Option<String> {
    Some(match id {
        OPACITY => x.options.watermark.opacity.to_string(),
        STRENGTH => x.options.noise.strength.to_string(),
        _ => return None,
    })
}

/// A field typed (ours: opacity and strength whole numbers 0 to 100); whether it was one of the
/// page's.
pub fn set_field(x: &mut ExportSettings, id: u8, text: &str) -> bool {
    if id != OPACITY && id != STRENGTH {
        return false;
    }
    let t = text.trim().trim_end_matches('%').trim().replace(',', ".");
    let Some(v) = t.parse::<f32>().ok().filter(|v| v.is_finite()) else { return true };
    let v = v.round().clamp(0.0, 100.0) as u8;
    if id == OPACITY {
        x.options.watermark.opacity = v;
    } else {
        x.options.noise.strength = v;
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
    let (w, h) = (548.0, 380.0);
    R::new(r.x + (r.w - w) / 2.0, r.y + 50.0, w, h)
}

/// The preview's box on the page `b`.
pub fn preview_rect(b: R) -> R {
    R::new(b.x + 12.0, b.y + 32.0, 300.0, 300.0)
}

/// Where the output `out` (pixels across, down) is drawn in the preview `v`: fitted, in its middle.
pub fn picture_rect(v: R, out: (u32, u32)) -> R {
    let (w, h) = (out.0.max(1) as f32, out.1.max(1) as f32);
    let k = ((v.w - 16.0) / w).min((v.h - 16.0) / h);
    R::new(v.x + (v.w - w * k) / 2.0, v.y + (v.h - h * k) / 2.0, w * k, h * k)
}

/// The watermark's frame in the preview: its corners (as `Watermark::corners`) on the picture
/// drawn at `pic` for an output `out`.
pub fn frame(w: &Watermark, pic: R, out: (u32, u32)) -> [(f32, f32); 4] {
    let k = pic.w / out.0.max(1) as f32;
    w.corners(out).map(|(x, y)| (pic.x + x * k, pic.y + y * k))
}

/// A handle's grip, units across.
const GRIP: f32 = 9.0;

/// The handle `k` (`CORNER..`, `SIDE..`) of a frame `f`: where it is.
pub fn handle_at(f: &[(f32, f32); 4], k: u8) -> (f32, f32) {
    let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let [tl, tr, br, bl] = *f;
    match k {
        1 => tl,
        2 => tr,
        3 => br,
        4 => bl,
        5 => mid(tl, tr),
        6 => mid(tr, br),
        7 => mid(br, bl),
        8 => mid(bl, tl),
        _ => mid(tl, br),
    }
}

/// The watermark dragged by handle `k` from `from` to `to` (units, in the preview), the pointer
/// having gone down with the watermark as `start`, its picture at `pic` for an output `out`.
pub fn drag(w: &mut Watermark, start: &Watermark, k: u8, from: (f32, f32), to: (f32, f32), pic: R, out: (u32, u32)) {
    if start.picture.is_none() {
        return;
    }
    let (ow, oh) = (out.0.max(1) as f32, out.1.max(1) as f32);
    let kx = pic.w / ow;
    // the frame's middle in the preview
    let c = (pic.x + start.position.0 * ow * kx, pic.y + start.position.1 * oh * kx);
    let (s, co) = start.rotation.to_radians().sin_cos();
    // a point in the picture's own turned frame, from its middle, units
    let local = |q: (f32, f32)| {
        let (dx, dy) = (q.0 - c.0, q.1 - c.1);
        (dx * co + dy * s, -dx * s + dy * co)
    };
    match k {
        MOVE => {
            *w = start.clone();
            w.position =
                (start.position.0 + (to.0 - from.0) / (ow * kx), start.position.1 + (to.1 - from.1) / (oh * kx));
        }
        1..=4 => {
            // the corner's distance from the middle scales both ways alike
            let (a, b) = (local(from), local(to));
            let (la, lb) = (a.0.hypot(a.1), b.0.hypot(b.1));
            if la > 1e-3 {
                let f = lb / la;
                *w = start.clone();
                w.scale = ((start.scale.0 * f).clamp(1.0, 10_000.0), (start.scale.1 * f).clamp(1.0, 10_000.0));
            }
        }
        5..=8 => {
            // a side scales its own way only, by how far it now stands from the middle
            let (a, b) = (local(from), local(to));
            *w = start.clone();
            let across = k == SIDE + 1 || k == SIDE + 3;
            let (was, now) = if across { (a.0, b.0) } else { (a.1, b.1) };
            if was.abs() > 1e-3 {
                let f = (now / was).max(0.0);
                if across {
                    w.scale.0 = (start.scale.0 * f).clamp(1.0, 10_000.0);
                } else {
                    w.scale.1 = (start.scale.1 * f).clamp(1.0, 10_000.0);
                }
            }
        }
        _ => {
            // turned by the angle the pointer swept round the middle
            let (a0, a1) = ((from.1 - c.1).atan2(from.0 - c.0), (to.1 - c.1).atan2(to.0 - c.0));
            *w = start.clone();
            let turn = (start.rotation + (a1 - a0).to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
            w.rotation = (turn * 10.0).round() / 10.0;
        }
    }
}

/// The page drawn over the settings (`image`: the preview's picture as the frame names it).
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
    // the preview: the output fitted, the watermark on it, its frame and handles
    let view = preview_rect(b);
    out.rect(view, 0x2C2C2C);
    out.outline(view, th.splitter, 1.0, 0.0);
    let size = x.out_size();
    let pic = picture_rect(view, size);
    out.hit(view, Hit::Slider(SliderId::Watermark(TURN)));
    if let Some((id, version)) = x.watermark_image {
        out.image(pic, id, version);
    } else {
        out.rect(pic, 0xFFFFFF);
    }
    if w.picture.is_some() {
        let f = frame(w, pic, size);
        out.clip(view);
        for (a, c) in f.iter().zip(f.iter().cycle().skip(1)) {
            out.line(a.0, a.1, c.0, c.1, 0x4A90E2, 1.0);
        }
        let (x0, y0, x1, y1) = f.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |m, p| {
            (m.0.min(p.0), m.1.min(p.1), m.2.max(p.0), m.3.max(p.1))
        });
        out.hit(R::new(x0, y0, x1 - x0, y1 - y0), Hit::Slider(SliderId::Watermark(MOVE)));
        for k in CORNER..TURN {
            let (hx, hy) = handle_at(&f, k);
            let g = R::new(hx - GRIP / 2.0, hy - GRIP / 2.0, GRIP, GRIP);
            out.rect(g, 0xFFFFFF);
            out.outline(g, 0x4A90E2, 1.0, 0.0);
            out.hit(g.inset(-2.0), Hit::Slider(SliderId::Watermark(k)));
        }
        out.unclip();
    }
    let col = b.x + 326.0;
    let label = |out: &mut Out, y: f32, text: &str, live: bool| {
        let colour = if live { th.text } else { th.text_disabled };
        out.text(R::new(col, b.y + y, 100.0, 20.0), text, TEXT, colour, Align::Left);
    };
    let button = |out: &mut Out, at: R, text: &str, hit: Hit, chosen: bool| {
        out.round(at, if chosen { th.chosen } else { th.field }, 2.0);
        out.text(at, text, TEXT, th.text, Align::Centre);
        out.hit(at, hit);
    };
    let dropdown = |out: &mut Out, y: f32, text: &str, list: u8, live: bool| {
        let d = R::new(col + 98.0, b.y + y, 112.0, 20.0);
        out.round(d, th.field, 2.0);
        let colour = if live { th.text } else { th.text_disabled };
        out.text(R::new(d.x, d.y, d.w - 18.0, d.h), text, TEXT, colour, Align::Centre);
        out.icon(R::new(d.right() - 20.0, d.y, 18.0, d.h), Icon::ChevronDown, 14.0, th.icon);
        out.hit(d, if live { Hit::Choice(ChoiceId::AdjustList(list)) } else { Hit::Block });
    };
    let number = |out: &mut Out, y: f32, id: u8, live: bool| {
        let f = R::new(col + 98.0, b.y + y, 56.0, 20.0);
        out.rect(f, th.list);
        out.outline(f, th.splitter, 1.0, 0.0);
        if typing != Some(FieldId::Adjust(id)) {
            let text = field(x, id).unwrap_or_default();
            let colour = if live { th.text } else { th.text_disabled };
            out.text(R::new(f.x + 4.0, f.y, f.w - 6.0, f.h), text, TEXT, colour, Align::Left);
        }
        out.hit(f, if live { Hit::Field(FieldId::Adjust(id)) } else { Hit::Block });
    };
    let tick = |out: &mut Out, y: f32, on: bool, text: &str, k: u8| {
        let t = R::new(col, b.y + y + 3.0, 14.0, 14.0);
        out.rect(t, th.list);
        out.outline(t, th.separator, 1.0, 0.0);
        if on {
            out.icon(t, Icon::Check, 12.0, th.text);
        }
        out.text(R::new(t.right() + 6.0, b.y + y, 180.0, 20.0), text, TEXT, th.text, Align::Left);
        out.hit(R::new(t.x, b.y + y, 160.0, 20.0), Hit::Toggle(ToggleId::Export(k)));
    };
    // the picture: its name and the button choosing its file
    label(out, 32.0, "Image:", true);
    let name = w.picture.as_ref().map_or("None", |p| p.name.as_str());
    let at = R::new(col + 40.0, b.y + 32.0, 170.0, 20.0);
    out.clip(at);
    out.text(at, name, TEXT, th.text, Align::Left);
    out.unclip();
    button(out, R::new(col + 98.0, b.y + 56.0, 112.0, 21.0), "Files", Hit::Act(Action::WatermarkPicture), false);
    label(out, 86.0, "Blending mode:", true);
    dropdown(out, 86.0, w.blend.name(), BLEND_LIST, true);
    label(out, 112.0, "Opacity:", true);
    number(out, 112.0, OPACITY, true);
    out.text(R::new(col + 160.0, b.y + 112.0, 30.0, 20.0), "%", TEXT, th.text_dim, Align::Left);
    // tiling: its check, then how and which way (live once ticked)
    tick(out, 140.0, w.tiling, "Tiling", TILING);
    let mode = TILE_MODES.iter().find(|m| m.0 == w.mode).map_or("", |m| m.1);
    label(out, 164.0, "Tiling mode:", w.tiling);
    dropdown(out, 164.0, mode, MODE_LIST, w.tiling);
    let direction = TILE_DIRECTIONS.iter().find(|m| m.0 == w.direction).map_or("", |m| m.1);
    label(out, 190.0, "Tiling direction:", w.tiling);
    dropdown(out, 190.0, direction, DIRECTION_LIST, w.tiling);
    // the noise pattern and its strength (live once ticked)
    tick(out, 222.0, x.options.noise.on, "Noise pattern", NOISE);
    label(out, 246.0, "Strength:", x.options.noise.on);
    number(out, 246.0, STRENGTH, x.options.noise.on);
    button(
        out,
        R::new(col, b.y + 290.0, 210.0, 21.0),
        "Reset transformation",
        Hit::Toggle(ToggleId::Export(RESET)),
        false,
    );
    let foot = b.bottom() - 33.0;
    button(out, R::new(b.right() - 170.0, foot, 74.0, 21.0), "OK", Hit::Toggle(ToggleId::Export(OK)), true);
    button(out, R::new(b.right() - 86.0, foot, 74.0, 21.0), "Cancel", Hit::Toggle(ToggleId::Export(CANCEL)), false);
}

/// The question asked when the export goes ahead with the watermark on and no picture chosen:
/// export without one (Yes), or go back (No). Its words ours.
pub fn draw_ask(out: &mut Out, r: R, th: &Theme) {
    let b = R::new(r.x + (r.w - 380.0) / 2.0, r.y + 200.0, 380.0, 110.0);
    out.hit(r, Hit::Block);
    out.rect_a(R::new(b.x + 3.0, b.y + 3.0, b.w, b.h), 0x5000_0000, 2.0);
    out.rect(b, th.bar);
    out.outline(b, th.menu_rim, 1.0, 0.0);
    out.hit(b, Hit::Block);
    out.text(
        R::new(b.x + 16.0, b.y + 16.0, b.w - 32.0, 20.0),
        "No watermark picture is chosen.",
        TEXT,
        th.text,
        Align::Left,
    );
    out.text(
        R::new(b.x + 16.0, b.y + 36.0, b.w - 32.0, 20.0),
        "Export without the watermark?",
        TEXT,
        th.text,
        Align::Left,
    );
    for (i, (text, k, chosen)) in [("Yes", ASK_YES, true), ("No", ASK_NO, false)].into_iter().enumerate() {
        let at = R::new(b.right() - 170.0 + i as f32 * 84.0, b.bottom() - 33.0, 74.0, 21.0);
        out.round(at, if chosen { th.chosen } else { th.field }, 2.0);
        out.text(at, text, TEXT, th.text, Align::Centre);
        out.hit(at, Hit::Toggle(ToggleId::Export(k)));
    }
}
