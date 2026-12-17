//! The export settings' Advanced color settings page: the layers' tone effect and its frequency
//! (live), the draft information's and the camera path's colours (greyed: the app draws neither).
//! The rows read; their places ours.

use super::dialog::ExportSettings;
use super::draw::{Align, Out, R};
use super::hits::{ChoiceId, Hit, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;

/// The page's buttons (`ToggleId::Export`): the settings' button opening it, its OK and Cancel,
/// Enable tone effect for layer.
pub const FIRST: u8 = 70;
pub const OPEN: u8 = 70;
pub const OK: u8 = 71;
pub const CANCEL: u8 = 72;
pub const LAYER_TONE: u8 = 73;
pub const LAST: u8 = 79;
/// The Frequency list (`ChoiceId::AdjustList`).
pub const FREQUENCY_LIST: u8 = 106;
/// The Frequency list's items, Follow layer settings first.
pub const FREQUENCIES: [&str; 2] = ["Follow layer settings", "Depend on export scale"];

/// A button of the page pressed (`k`) with the settings `x`.
pub fn press(x: &mut ExportSettings, k: u8) {
    let o = &mut x.options;
    match k {
        OPEN if x.colour_before.is_none() => x.colour_before = Some((o.layer_tone, o.tone_by_scale)),
        OK => x.colour_before = None,
        CANCEL => {
            if let Some((tone, by_scale)) = x.colour_before.take() {
                (o.layer_tone, o.tone_by_scale) = (tone, by_scale);
            }
        }
        LAYER_TONE => o.layer_tone = !o.layer_tone,
        _ => {}
    }
}

/// The Frequency list's items and the one shown.
pub fn choices(x: &ExportSettings) -> (Vec<String>, Option<usize>) {
    (FREQUENCIES.iter().map(|s| (*s).to_owned()).collect(), Some(usize::from(x.options.tone_by_scale)))
}

/// Item `i` of the Frequency list chosen.
pub fn choose(x: &mut ExportSettings, i: usize) {
    if i < FREQUENCIES.len() {
        x.options.tone_by_scale = i == 1;
    }
}

/// The page's box over the settings dialog at `r`.
pub fn page_rect(r: R) -> R {
    let (w, h) = (420.0, 300.0);
    R::new(r.x + (r.w - w) / 2.0, r.y + 120.0, w, h)
}

/// The page drawn over the settings.
pub fn draw_page(out: &mut Out, r: R, x: &ExportSettings, th: &Theme) {
    let o = &x.options;
    let b = page_rect(r);
    out.hit(r, Hit::Block);
    out.rect_a(R::new(b.x + 3.0, b.y + 3.0, b.w, b.h), 0x5000_0000, 2.0);
    out.rect(b, th.bar);
    out.outline(b, th.menu_rim, 1.0, 0.0);
    let (bar, _) = b.split_top(21.0);
    out.rect(bar, th.header);
    out.system_words(bar, "Advanced color settings", TEXT, th.text_dim, Align::Centre);
    out.hit(b, Hit::Block);
    let header = |out: &mut Out, y: f32, label: &str, live: bool| {
        let colour = if live { th.text } else { th.text_disabled };
        out.text(R::new(b.x + 10.0, b.y + y - 9.0, 300.0, 18.0), label, TEXT, colour, Align::Left);
        let after = b.x + 10.0 + super::build::text_width(label, TEXT) + 6.0;
        out.hline(after, b.right() - 10.0, b.y + y, th.separator);
    };
    let dropdown = |out: &mut Out, y: f32, text: &str, list: Option<u8>| {
        let d = R::new(b.x + 150.0, b.y + y, 250.0, 20.0);
        out.round(d, th.field, 2.0);
        let colour = if list.is_some() { th.text } else { th.text_disabled };
        out.text(R::new(d.x, d.y, d.w - 18.0, d.h), text, TEXT, colour, Align::Centre);
        out.icon(R::new(d.right() - 20.0, d.y, 18.0, d.h), Icon::ChevronDown, 14.0, th.icon);
        out.hit(d, list.map_or(Hit::Block, |l| Hit::Choice(ChoiceId::AdjustList(l))));
    };
    let label = |out: &mut Out, y: f32, text: &str, live: bool| {
        let colour = if live { th.text } else { th.text_disabled };
        out.text(R::new(b.x + 10.0, b.y + y, 134.0, 20.0), text, TEXT, colour, Align::Right);
    };
    // the draft information's colours (the app draws no crop marks or borders: greyed)
    header(out, 40.0, "Export settings for draft information", false);
    label(out, 52.0, "Crop marks/inner border/safety margins", false);
    dropdown(out, 52.0, "Export in displayed colors", None);
    // the layers' tone effect and its frequency
    header(out, 96.0, "Export settings for tone", true);
    let t = R::new(b.x + 20.0, b.y + 112.0, 14.0, 14.0);
    out.rect(t, th.list);
    out.outline(t, th.separator, 1.0, 0.0);
    if o.layer_tone {
        out.icon(t, Icon::Check, 12.0, th.text);
    }
    out.text(
        R::new(t.right() + 6.0, b.y + 109.0, 300.0, 20.0),
        "Enable tone effect for layer",
        TEXT,
        th.text,
        Align::Left,
    );
    out.hit(R::new(t.x, b.y + 109.0, 240.0, 20.0), Hit::Toggle(ToggleId::Export(LAYER_TONE)));
    label(out, 136.0, "Frequency:", o.layer_tone);
    let shown = if o.tone_by_scale { FREQUENCIES[1] } else { FREQUENCIES[0] };
    dropdown(out, 136.0, shown, o.layer_tone.then_some(FREQUENCY_LIST));
    // the camera path (the app has no cameras: greyed)
    header(out, 180.0, "Export settings for camera path", false);
    label(out, 192.0, "Camera path:", false);
    dropdown(out, 192.0, "Export in displayed colors", None);
    let foot = b.bottom() - 33.0;
    for (i, (text, k, chosen)) in [("OK", OK, true), ("Cancel", CANCEL, false)].into_iter().enumerate() {
        let at = R::new(b.right() - 170.0 + i as f32 * 84.0, foot, 74.0, 21.0);
        out.round(at, if chosen { th.chosen } else { th.field }, 2.0);
        out.text(at, text, TEXT, th.text, Align::Centre);
        out.hit(at, Hit::Toggle(ToggleId::Export(k)));
    }
}
