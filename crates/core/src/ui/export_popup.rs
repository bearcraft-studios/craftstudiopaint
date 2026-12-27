//! The export settings' pop-up sliders: the ">" beside the quality's box (JPEG's and WebP's) and
//! beside the output size's scale ratio, width, height and resolution boxes. Each opens the pop-up
//! slider the selection dialogs use (read: the same kind of button: the tap kind opened where the
//! press is let go, the hold kind under a press held half a second, see `popup_hold`; the box's
//! range copied into it, the button's own big and small steps).

use super::FileKind;
use super::dialog::{ExportSettings, SliderPopup, set_export_field, slider_at, slider_step};
use super::draw::{Out, R};
use super::hits::{FieldId, Hit, SliderId, ToggleId};
use super::theme::Theme;
use crate::files::{OUTPUT_DPI, OutputSize};

/// The pop-up buttons (`ToggleId::Export`): `OPEN + n` opens box n's (`QUALITY`..`DPI`), `CLOSE`
/// is a press beside the open pop-up, `STEP + k` its step buttons (0 up by the big step, 1 up by
/// the small one, 2 down by the small one, 3 down by the big one).
pub const OPEN: u8 = 80;
pub const CLOSE: u8 = 85;
pub const STEP: u8 = 86;
pub const LAST: u8 = 89;
/// The boxes with a pop-up slider: the quality (JPEG's, or WebP's once the file's size comes
/// first), the scale ratio, the width, the height and the resolution.
pub const QUALITY: u8 = 0;
pub const SCALE: u8 = 1;
pub const WIDTH: u8 = 2;
pub const HEIGHT: u8 = 3;
pub const DPI: u8 = 4;

/// A box's pop-up slider: how many slider steps make one of the box's units, the least and the
/// most (the box's range: read, the box's range wins at opening), the big and the small step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slider {
    pub per_unit: i64,
    pub lo: i64,
    pub hi: i64,
    pub big: i64,
    pub small: i64,
}

/// Box `n`'s pop-up slider, none while the box is greyed (read: the quality 10 and 1; the scale
/// ratio in hundredths, 1000 and 100, i.e. 10 % and 1 %; the width and height in pixels 100 and 1,
/// in another unit in hundredths 100 and 10, i.e. 1.00 and 0.10; the resolution 100 and 10. The
/// ranges the boxes' own (measured): 1 to 100, 1 % to the scale's most, the width and height
/// within it, 72 to 1200 dpi).
pub fn slider(x: &ExportSettings, n: u8) -> Option<Slider> {
    use super::export_size as es;
    let o = &x.options;
    let s = |per_unit, lo, hi, big, small| Some(Slider { per_unit, lo, hi, big, small });
    match (n, o.size) {
        (QUALITY, _) if x.kind == FileKind::Jpeg || (x.kind == FileKind::Webp && o.small_webp) => s(1, 1, 100, 10, 1),
        (SCALE, OutputSize::Scale(_)) => s(100, 100, i64::from(es::max_scale(x.doc)) * 100, 1000, 100),
        (WIDTH | HEIGHT, OutputSize::Pixels(..)) => {
            let (lo, hi) = es::side_range(x.doc, n == HEIGHT);
            let unit = es::shown_unit(x);
            if es::is_px(unit) {
                s(1, i64::from(lo), i64::from(hi), 100, 1)
            } else {
                let at = |px: u32| es::in_unit(f64::from(px), unit, x.doc.2) * 100.0;
                s(100, at(lo).ceil() as i64, at(hi).floor() as i64, 100, 10)
            }
        }
        (DPI, OutputSize::Dpi(_)) => s(1, i64::from(OUTPUT_DPI.0), i64::from(OUTPUT_DPI.1), 100, 10),
        _ => None,
    }
}

/// Box `n`'s number, in the box's units.
pub fn value(x: &ExportSettings, n: u8) -> f32 {
    use super::export_size as es;
    let o = &x.options;
    match n {
        QUALITY if x.kind == FileKind::Webp => f32::from(o.webp_quality),
        QUALITY => f32::from(o.quality),
        SCALE => es::shown_scale(x) as f32,
        WIDTH | HEIGHT => es::side(x, n == HEIGHT) as f32,
        _ => o.out_dpi(x.doc.2) as f32,
    }
}

/// Box `n`'s field.
fn field(n: u8) -> FieldId {
    match n {
        QUALITY => FieldId::Adjust(0),
        SCALE => FieldId::DialogAmount,
        WIDTH => FieldId::DialogWidth,
        HEIGHT => FieldId::DialogHeight,
        _ => FieldId::DialogDpi,
    }
}

/// Box `n` set to `steps` of its slider (as if typed: the box keeps it within its range).
fn set(x: &mut ExportSettings, n: u8, steps: i64, s: Slider) {
    let v = steps.clamp(s.lo, s.hi);
    let text = if s.per_unit == 1 { v.to_string() } else { format!("{:.2}", v as f64 / s.per_unit as f64) };
    set_export_field(x, field(n), &text);
}

/// Box `n`'s place on its slider: 0 at its least, 1 at its most.
pub fn place(x: &ExportSettings, n: u8) -> f32 {
    let Some(s) = slider(x, n) else { return 0.0 };
    let v = (value(x, n) * s.per_unit as f32).round() - s.lo as f32;
    (v / (s.hi - s.lo).max(1) as f32).clamp(0.0, 1.0)
}

/// Box `n`'s ">" pressed and let go at `at` (units from the dialog's corner): its pop-up opens
/// there (read: its left 9 units before the point and its knob level with it), or closes when one
/// is open. Nothing for a greyed box.
pub fn flip(x: &mut ExportSettings, n: u8, at: (f32, f32)) {
    if x.popup.is_some() {
        x.popup = None;
    } else if slider(x, n).is_some() {
        x.popup = Some((n, SliderPopup::opened(at, place(x, n), false)));
    }
}

/// Box `n`'s ">" held half a second at `at` (read): the hold kind opens there, its knob under the
/// press. Its track's press place (units from the dialog's corner) and the knob's place; none for
/// a greyed box.
pub fn hold(x: &mut ExportSettings, n: u8, at: (f32, f32)) -> Option<(R, f32)> {
    slider(x, n)?;
    let knob = place(x, n);
    let open = SliderPopup::opened(at, knob, true);
    x.popup = Some((n, open));
    Some((open.track(), knob))
}

/// The open pop-up's track pressed or dragged, `t` from its top (its most) to its foot (its
/// least): the box takes the value there (read: linear, whole slider steps, the box following).
pub fn slide(x: &mut ExportSettings, t: f32) {
    let Some((n, _)) = x.popup else { return };
    let Some(s) = slider(x, n) else { return };
    set(x, n, slider_at(t, s.lo, s.hi), s);
}

/// The open pop-up's step button `k`: the next whole step above or below (read: 137 by 10 goes to
/// 140 or 130), within the range. A length in another unit is kept in whole pixels: a step that
/// comes back to the same pixel goes on to the next (ours).
pub fn step(x: &mut ExportSettings, k: u8) {
    let Some((n, _)) = x.popup else { return };
    let Some(s) = slider(x, n) else { return };
    let at = |x: &ExportSettings| (value(x, n) * s.per_unit as f32).round() as i64;
    let (was, mut v) = (at(x), at(x));
    for _ in 0..1000 {
        let to = slider_step(v, k, s.big, s.small, s.lo, s.hi);
        set(x, n, to, s);
        if at(x) != was || to <= s.lo || to >= s.hi {
            break;
        }
        v = to;
    }
}

/// A press on the pop-up's buttons or beside it (`ToggleId::Export(CLOSE..=LAST)`).
pub fn press(x: &mut ExportSettings, k: u8) {
    match k {
        CLOSE => x.popup = None,
        STEP..=LAST => step(x, k - STEP),
        _ => {}
    }
}

/// The open pop-up over the dialog `r`, drawn over everything in it.
pub fn draw(out: &mut Out, r: R, x: &ExportSettings, th: &Theme) {
    let Some((n, popup)) = x.popup else { return };
    let steps = [0u8, 1, 2, 3].map(|k| Hit::Toggle(ToggleId::Export(STEP + k)));
    let (outside, track) = (Hit::Toggle(ToggleId::Export(CLOSE)), Hit::Slider(SliderId::ExportPopup));
    super::dialog::slider_popup(out, r, Some(popup), place(x, n), (outside, track, steps), th);
}
