//! The export settings' output size: a scale ratio, a width and height read in the unit of the
//! list between them, or a resolution (measured). The boxes' words, what a typed number does and
//! their ranges, the picture's longer side kept within the most an export may have.

use super::dialog::{ExportSettings, NEW_UNIT_MM, NEW_UNITS};
use super::hits::FieldId;
use crate::files::{MAX_SIDE, OUTPUT_DPI, OutputSize};

/// The unit list between the width and the height (`ChoiceId::AdjustList`): the New dialog's
/// units, live only while the output size is given (measured).
pub const UNIT_LIST: u8 = 107;

/// The scale ratio's most, whole per cent: 1000 % (GUESS: its button's record's), cut down to a
/// whole per cent where the canvas's longer side would pass [`MAX_SIDE`] (measured: 854 % on a
/// 1080 x 2340 canvas).
pub fn max_scale(doc: (u32, u32, u32)) -> u32 {
    let longer = u64::from(doc.0.max(doc.1).max(1));
    (u64::from(MAX_SIDE) * 100 / longer).clamp(1, 1000) as u32
}

/// The width's (`down` false) or the height's range in pixels: the scale ratio's range, 1 % to
/// its most, of the canvas's side (measured: 11 to 9223 across a 1080 x 2340 canvas).
pub fn side_range(doc: (u32, u32, u32), down: bool) -> (u32, u32) {
    let side = u64::from(if down { doc.1 } else { doc.0 }.max(1));
    let lo = ((side + 50) / 100).max(1) as u32;
    let hi = (side * u64::from(max_scale(doc)) / 100).max(1) as u32;
    (lo, hi.max(lo))
}

/// The unit the width and height read in: the list's, or millimetres while the resolution is
/// given (measured: the print size then, 381.00 x 825.50 for 1080 x 2340 px at 72 dpi. GUESS:
/// always millimetres then, not the last length unit chosen).
pub fn shown_unit(x: &ExportSettings) -> usize {
    match x.options.size {
        OutputSize::Dpi(_) => NEW_UNIT_MM,
        _ => x.options.unit.min(NEW_UNITS.len() - 1),
    }
}

/// Whether unit `u` is pixels (whole numbers; the others with two decimals).
pub fn is_px(u: usize) -> bool {
    NEW_UNITS.get(u).is_none_or(|u| u.1.is_none())
}

/// `px` pixels in unit `u` at `dpi` dots per inch.
pub fn in_unit(px: f64, u: usize, dpi: u32) -> f64 {
    match NEW_UNITS.get(u).and_then(|u| u.1) {
        Some(per_inch) => px / f64::from(dpi.max(1)) * per_inch,
        None => px,
    }
}

/// `v` of unit `u` in pixels at `dpi` dots per inch.
pub fn to_px(v: f64, u: usize, dpi: u32) -> f64 {
    match NEW_UNITS.get(u).and_then(|u| u.1) {
        Some(per_inch) => v * f64::from(dpi.max(1)) / per_inch,
        None => v,
    }
}

/// The width (`down` false) or the height in the shown unit: the picture's side at the canvas's
/// resolution, or the canvas's print size while the resolution is given (measured: it stays
/// 381.00 x 825.50 mm however the resolution moves).
pub fn side(x: &ExportSettings, down: bool) -> f64 {
    let (w, h) = match x.options.size {
        OutputSize::Dpi(_) => (x.doc.0, x.doc.1),
        _ => x.out_size(),
    };
    in_unit(f64::from(if down { h } else { w }), shown_unit(x), x.doc.2)
}

/// The ratio the scale box shows: its own, the width's share of the canvas's while the size is
/// given (measured: 853.98 beside 9223 px of 1080), else 100.
pub fn shown_scale(x: &ExportSettings) -> f64 {
    match x.options.size {
        OutputSize::Scale(p) => f64::from(p),
        OutputSize::Pixels(..) => f64::from(x.out_size().0) * 100.0 / f64::from(x.doc.0.max(1)),
        OutputSize::Dpi(_) => 100.0,
    }
}

/// The words in box `id` when it is one of the output size's (the scale ratio, the width, the
/// height, the resolution).
pub fn field(x: &ExportSettings, id: FieldId) -> Option<String> {
    Some(match id {
        FieldId::DialogAmount => format!("{:.2}", shown_scale(x)),
        FieldId::DialogWidth | FieldId::DialogHeight => {
            let v = side(x, id == FieldId::DialogHeight);
            if is_px(shown_unit(x)) { format!("{}", v.round() as i64) } else { format!("{v:.2}") }
        }
        FieldId::DialogDpi => x.options.out_dpi(x.doc.2).to_string(),
        _ => return None,
    })
}

/// Box `id` typed `v` (false: not one of the output size's). Each kept within its range; the
/// height follows the width and the width the height, the canvas's shape kept (measured: 11 px
/// across takes 24 down on a 1080 x 2340 canvas); a length in another unit at the canvas's
/// resolution, in whole pixels.
pub fn set_field(x: &mut ExportSettings, id: FieldId, v: f64) -> bool {
    let doc = x.doc;
    let unit = shown_unit(x);
    let o = &mut x.options;
    match id {
        FieldId::DialogAmount => o.size = OutputSize::Scale((v as f32).clamp(1.0, max_scale(doc) as f32)),
        FieldId::DialogWidth | FieldId::DialogHeight => {
            let down = id == FieldId::DialogHeight;
            let (lo, hi) = side_range(doc, down);
            let typed = to_px(v, unit, doc.2).round().clamp(f64::from(lo), f64::from(hi));
            let (from, to) = if down { (doc.1, doc.0) } else { (doc.0, doc.1) };
            let other = (typed * f64::from(to) / f64::from(from.max(1))).round().clamp(1.0, f64::from(MAX_SIDE));
            let (typed, other) = (typed as u32, other as u32);
            o.size = if down { OutputSize::Pixels(other, typed) } else { OutputSize::Pixels(typed, other) };
        }
        FieldId::DialogDpi => o.size = OutputSize::Dpi((v.round() as u32).clamp(OUTPUT_DPI.0, OUTPUT_DPI.1)),
        _ => return false,
    }
    true
}

/// The output size's choice `k` made (0 the scale ratio, 1 the size, 2 the resolution): the newly
/// live boxes keep what they showed (ours), the resolution starts at the canvas's.
pub fn choose(x: &mut ExportSettings, k: u8) {
    let doc = x.doc;
    x.options.size = match (k, x.options.size) {
        (0, OutputSize::Scale(p)) => OutputSize::Scale(p),
        (0, _) => {
            let p = (shown_scale(x) * 100.0).round() / 100.0;
            OutputSize::Scale((p as f32).clamp(1.0, max_scale(doc) as f32))
        }
        (1, OutputSize::Pixels(w, h)) => OutputSize::Pixels(w, h),
        (1, _) => {
            let (w, h) = x.out_size();
            let ((wl, wh), (hl, hh)) = (side_range(doc, false), side_range(doc, true));
            OutputSize::Pixels(w.clamp(wl, wh), h.clamp(hl, hh))
        }
        (_, OutputSize::Dpi(d)) => OutputSize::Dpi(d),
        _ => OutputSize::Dpi(doc.2.clamp(OUTPUT_DPI.0, OUTPUT_DPI.1)),
    };
}

/// The unit list's lines and the one chosen (the resolution's millimetres while it is given).
pub fn choices(x: &ExportSettings) -> (Vec<String>, Option<usize>) {
    (NEW_UNITS.iter().map(|u| u.0.to_owned()).collect(), Some(shown_unit(x)))
}

/// The unit list's line `i` chosen.
pub fn choose_unit(x: &mut ExportSettings, i: usize) {
    x.options.unit = i.min(NEW_UNITS.len() - 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_and_the_sides_keep_the_longer_side_within_twenty_thousand_pixels() {
        // measured on a 1080 x 2340 canvas: 854 % (853.7 cut down), the width 11 to 9223
        assert_eq!(max_scale((1080, 2340, 72)), 854);
        assert_eq!(side_range((1080, 2340, 72), false), (11, 9223));
        assert_eq!(side_range((1080, 2340, 72), true), (23, 19983));
        // a small canvas stops at 1000 %; a long one lower, a huge one at 1 %
        assert_eq!(max_scale((1600, 1200, 72)), 1000);
        assert_eq!(side_range((1600, 1200, 72), false), (16, 16_000));
        assert_eq!(max_scale((40_000, 10, 72)), 50);
        assert_eq!((side_range((40_000, 10, 72), false), side_range((40_000, 10, 72), true)), ((400, 20_000), (1, 5)));
        assert_eq!(max_scale((3_000_000, 10, 72)), 1);
        // the units: cm 2.54 to the inch, pt 72
        assert!((in_unit(1080.0, NEW_UNIT_MM, 72) - 381.0).abs() < 1e-9);
        assert!((in_unit(72.0, 0, 72) - 2.54).abs() < 1e-9 && (in_unit(72.0, 4, 144) - 36.0).abs() < 1e-9);
        assert!((to_px(381.0, NEW_UNIT_MM, 72) - 1080.0).abs() < 1e-9 && (to_px(5.0, 3, 72) - 5.0).abs() < 1e-12);
        assert!(is_px(3) && !is_px(0) && is_px(99));
    }
}
