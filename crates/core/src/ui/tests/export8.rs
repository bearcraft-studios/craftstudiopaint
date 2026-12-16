//! csp-export-8: the output size's unit list, the longer side kept within 20,000 px with the
//! height following the width, the resolution's range, the boxes and lists 25 units high; PSD
//! layers with a user mask beside a vector mask.

use super::*;
use crate::files::{ExportOptions, OutputSize};
use crate::ui::dialog::{EXPORT_DPI, EXPORT_PIXELS, EXPORT_SCALE};
use crate::ui::export_popup::{CLOSE, DPI, OPEN, SCALE, STEP, WIDTH};
use crate::ui::export_size::UNIT_LIST;

const UNITS: Hit = Hit::Choice(ChoiceId::AdjustList(UNIT_LIST));

/// The export settings for a PNG of a `w` x `h` canvas at `dpi`.
fn settings(w: u32, h: u32, dpi: u32) -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.replace_document(Document::new(w, h, dpi));
    r.ui.act(&mut r.e, &mut r.t, Action::Export(FileKind::Png));
    r.ui.take_requests();
    r.ui.export_chosen(&r.e, "p", "/x/p", FileKind::Png);
    r
}

fn options(r: &Rig) -> ExportOptions {
    match &r.ui.dialog {
        Some(Dialog::ExportSettings(x)) => x.options.clone(),
        d => panic!("{d:?}"),
    }
}

fn size(r: &Rig) -> OutputSize {
    options(r).size
}

/// Box `id`'s words.
fn shown(r: &Rig, id: FieldId) -> String {
    r.ui.dialog.as_ref().map(|d| d.field(id)).unwrap_or_default()
}

fn typed(r: &mut Rig, id: FieldId, text: &str) {
    r.click(Hit::Field(id));
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

fn choice(r: &mut Rig, k: u8) {
    r.click(Hit::Toggle(ToggleId::Export(k)));
}

fn step(r: &mut Rig, k: u8) {
    r.click(Hit::Toggle(ToggleId::Export(STEP + k)));
}

/// The open pop-up's track dragged to its foot (`top` false) or its top.
fn slide_to(r: &mut Rig, top: bool) {
    let track = r.rect(Hit::Slider(SliderId::ExportPopup));
    let x = track.x + track.w / 2.0;
    let (from, to) = if top { (track.bottom() - 1.0, track.y - 20.0) } else { (track.y + 1.0, track.bottom() + 20.0) };
    r.drag((x, from), (x, to));
}

/// The words drawn inside `b`.
fn words_in(r: &mut Rig, b: R) -> Vec<String> {
    r.frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, x, y, .. } if *x >= b.x && *x < b.right() && *y >= b.y - 2.0 && *y < b.bottom() => {
                Some(text.clone())
            }
            _ => None,
        })
        .collect()
}

/// The colour of the label `label` (the last drawn: the dialog's, over everything).
fn label_colour(r: &mut Rig, label: &str) -> Option<u32> {
    r.frame().shapes.iter().rev().find_map(|s| match s {
        Shape::Text { text, colour, .. } if text == label => Some(*colour),
        _ => None,
    })
}

#[test]
fn the_unit_list_stands_between_the_rows_live_with_the_output_size() {
    let mut r = settings(1600, 1200, 72);
    // greyed while the scale ratio is chosen, the labels with it
    assert!(r.find(UNITS).is_none(), "greyed with the boxes");
    let grey = label_colour(&mut r, "Width:");
    choice(&mut r, EXPORT_PIXELS);
    assert!(grey.is_some() && label_colour(&mut r, "Width:") != grey, "the labels lit with their boxes");
    assert_eq!(label_colour(&mut r, "Height:"), label_colour(&mut r, "Width:"));
    // read: 65 across, 105 after the boxes' left, between the two rows; 25 high
    let (w, h, list) =
        (r.rect(Hit::Field(FieldId::DialogWidth)), r.rect(Hit::Field(FieldId::DialogHeight)), r.rect(UNITS));
    assert!(
        (list.x - w.x - 105.0).abs() < 1e-3 && (list.w - 65.0).abs() < 1e-3 && (list.h - 25.0).abs() < 1e-3,
        "{list:?}"
    );
    let mid = |b: R| b.y + b.h / 2.0;
    assert!((mid(list) - (mid(w) + mid(h)) / 2.0).abs() < 1e-3, "{list:?} between {w:?} and {h:?}");
    assert!(words_in(&mut r, list).iter().any(|t| t == "px"), "{:?}", words_in(&mut r, list));
    // measured: cm, mm, in, px, pt; px at first
    let units = r.ui.dialog.as_ref().map(|d| d.choices(ChoiceId::AdjustList(UNIT_LIST))).expect("open");
    assert_eq!(units, (["cm", "mm", "in", "px", "pt"].map(String::from).to_vec(), Some(3)));
    assert_eq!((shown(&r, FieldId::DialogWidth), shown(&r, FieldId::DialogHeight)), ("1600".into(), "1200".into()));
    // centimetres at the canvas's 72 dpi, two decimals; the pixels kept
    r.ui.choose(&mut r.e, ChoiceId::AdjustList(UNIT_LIST), 0);
    assert_eq!((shown(&r, FieldId::DialogWidth), shown(&r, FieldId::DialogHeight)), ("56.44".into(), "42.33".into()));
    assert_eq!(size(&r), OutputSize::Pixels(1600, 1200));
    assert!(words_in(&mut r, list).iter().any(|t| t == "cm"));
    // millimetres, inches and points
    for (i, words) in [(1, "564.44"), (2, "22.22"), (4, "1600.00")] {
        r.ui.choose(&mut r.e, ChoiceId::AdjustList(UNIT_LIST), i);
        assert_eq!(shown(&r, FieldId::DialogWidth), words, "unit {i}");
    }
}

#[test]
fn the_width_typed_and_stepped_in_another_unit_keeps_whole_pixels_and_the_unit_is_kept() {
    let mut r = settings(1600, 1200, 72);
    choice(&mut r, EXPORT_PIXELS);
    r.ui.choose(&mut r.e, ChoiceId::AdjustList(UNIT_LIST), 0);
    // typed in centimetres: whole pixels, the height following
    typed(&mut r, FieldId::DialogWidth, "10");
    assert_eq!(size(&r), OutputSize::Pixels(283, 212));
    assert_eq!(shown(&r, FieldId::DialogWidth), "9.98");
    // the pop-up steps by 1.00 and 0.10 (read: hundredths, 100 and 10); a step that comes back to
    // the same pixel goes on to the next
    r.click(Hit::Toggle(ToggleId::Export(OPEN + WIDTH)));
    for (k, want, words) in [(1u8, 286, "10.09"), (0, 312, "11.01"), (2, 309, "10.90")] {
        step(&mut r, k);
        assert_eq!(size(&r), OutputSize::Pixels(want, (f64::from(want) * 0.75).round() as u32), "step {k}");
        assert_eq!(shown(&r, FieldId::DialogWidth), words, "step {k}");
    }
    // the slider in hundredths of a centimetre: 1 % to 1000 % of the canvas's side
    slide_to(&mut r, false);
    assert_eq!(size(&r), OutputSize::Pixels(16, 12));
    slide_to(&mut r, true);
    assert_eq!(size(&r), OutputSize::Pixels(16_000, 12_000));
    r.click(Hit::Toggle(ToggleId::Export(CLOSE)));
    // the list's unit kept for the next time (with the export's other settings)
    r.ui.choose(&mut r.e, ChoiceId::AdjustList(UNIT_LIST), 4);
    typed(&mut r, FieldId::DialogWidth, "100");
    assert_eq!((size(&r), shown(&r, FieldId::DialogWidth)), (OutputSize::Pixels(100, 75), "100.00".into()));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert_eq!(r.ui.export_options.unit, 4);
}

#[test]
fn the_resolution_given_shows_the_print_size_in_millimetres() {
    // measured: the list greyed reading mm, the boxes the canvas's print size however the
    // resolution moves (381.00 x 825.50 for 1080 x 2340 px at 72 dpi)
    let mut r = settings(1080, 2340, 72);
    choice(&mut r, EXPORT_PIXELS);
    let list = r.rect(UNITS);
    choice(&mut r, EXPORT_DPI);
    assert!(r.find(UNITS).is_none(), "greyed");
    assert!(words_in(&mut r, list).iter().any(|t| t == "mm"), "{:?}", words_in(&mut r, list));
    assert_eq!((shown(&r, FieldId::DialogWidth), shown(&r, FieldId::DialogHeight)), ("381.00".into(), "825.50".into()));
    typed(&mut r, FieldId::DialogDpi, "1200");
    assert_eq!(size(&r), OutputSize::Dpi(1200));
    assert_eq!((shown(&r, FieldId::DialogWidth), shown(&r, FieldId::DialogHeight)), ("381.00".into(), "825.50".into()));
}

#[test]
fn the_longer_side_stays_within_twenty_thousand_pixels_and_the_height_follows_the_width() {
    // measured on a 1080 x 2340 canvas at 72 dpi
    let mut r = settings(1080, 2340, 72);
    // the scale ratio's most cut down to a whole per cent
    typed(&mut r, FieldId::DialogAmount, "2000");
    assert_eq!((size(&r), shown(&r, FieldId::DialogAmount)), (OutputSize::Scale(854.0), "854.00".into()));
    typed(&mut r, FieldId::DialogAmount, "0.5");
    assert_eq!(size(&r), OutputSize::Scale(1.0));
    r.click(Hit::Toggle(ToggleId::Export(OPEN + SCALE)));
    slide_to(&mut r, true);
    assert_eq!(size(&r), OutputSize::Scale(854.0));
    r.click(Hit::Toggle(ToggleId::Export(CLOSE)));
    // the size given: the boxes keep what they showed, within their ranges; the scale box shows
    // the width's ratio (measured: 853.98 beside 9223)
    choice(&mut r, EXPORT_PIXELS);
    assert_eq!(size(&r), OutputSize::Pixels(9223, 19_983));
    assert_eq!(shown(&r, FieldId::DialogAmount), "853.98");
    // measured: the width 11 to 9223, the height following (24 to 19983)
    typed(&mut r, FieldId::DialogWidth, "1");
    assert_eq!(size(&r), OutputSize::Pixels(11, 24));
    typed(&mut r, FieldId::DialogWidth, "99999");
    assert_eq!(size(&r), OutputSize::Pixels(9223, 19_983));
    typed(&mut r, FieldId::DialogHeight, "2340");
    assert_eq!(size(&r), OutputSize::Pixels(1080, 2340));
    typed(&mut r, FieldId::DialogHeight, "30000");
    assert_eq!(size(&r), OutputSize::Pixels(9223, 19_983));
    r.click(Hit::Toggle(ToggleId::Export(OPEN + WIDTH)));
    slide_to(&mut r, false);
    assert_eq!(size(&r), OutputSize::Pixels(11, 24));
    slide_to(&mut r, true);
    assert_eq!(size(&r), OutputSize::Pixels(9223, 19_983));
    r.click(Hit::Toggle(ToggleId::Export(CLOSE)));
    // the scale ratio chosen again keeps the ratio it showed
    choice(&mut r, EXPORT_SCALE);
    assert_eq!(size(&r), OutputSize::Scale(853.98));
}

#[test]
fn what_goes_out_never_passes_twenty_thousand_pixels_on_its_longer_side() {
    // the shape kept (ours: a resolution past it shrinks the whole picture)
    let o = |size| ExportOptions { size, ..ExportOptions::default() };
    assert_eq!(o(OutputSize::Dpi(1200)).out_size(1080, 2340, 72), (9231, 20_000));
    assert_eq!(o(OutputSize::Scale(1000.0)).out_size(1080, 2340, 72), (9231, 20_000));
    assert_eq!(o(OutputSize::Pixels(40_000, 9)).out_size(1080, 2340, 72), (20_000, 9));
    assert_eq!(o(OutputSize::Scale(1000.0)).out_size(1600, 1200, 72), (16_000, 12_000));
}

#[test]
fn the_resolution_runs_from_72_to_1200_dpi() {
    // measured: the slider 72 to 1200 on a 72 dpi canvas
    let mut r = settings(1600, 1200, 72);
    choice(&mut r, EXPORT_DPI);
    assert_eq!(size(&r), OutputSize::Dpi(72));
    typed(&mut r, FieldId::DialogDpi, "5000");
    assert_eq!(size(&r), OutputSize::Dpi(1200));
    typed(&mut r, FieldId::DialogDpi, "10");
    assert_eq!(size(&r), OutputSize::Dpi(72));
    r.click(Hit::Toggle(ToggleId::Export(OPEN + DPI)));
    slide_to(&mut r, true);
    assert_eq!(size(&r), OutputSize::Dpi(1200));
    slide_to(&mut r, false);
    assert_eq!(size(&r), OutputSize::Dpi(72));
    step(&mut r, 3);
    assert_eq!(size(&r), OutputSize::Dpi(72), "no lower");
    // a canvas's own resolution within it starts the box; one past it starts at the end
    let mut r = settings(1600, 1200, 350);
    choice(&mut r, EXPORT_DPI);
    assert_eq!(size(&r), OutputSize::Dpi(350));
    let mut r = settings(160, 120, 2400);
    choice(&mut r, EXPORT_DPI);
    assert_eq!((size(&r), shown(&r, FieldId::DialogDpi)), (OutputSize::Dpi(1200), "1200".into()));
}

#[test]
fn a_preset_holding_the_output_size_holds_its_unit_and_its_resolution_within_the_range() {
    use crate::ui::export_presets::{ExportPreset, GROUPS, preset_json, preset_of};
    let mut p = ExportPreset {
        name: "p".into(),
        kind: FileKind::Png,
        groups: [true; GROUPS],
        options: ExportOptions { size: OutputSize::Dpi(350), unit: 0, ..ExportOptions::default() },
    };
    assert_eq!(p.apply(&ExportOptions::default(), (1600, 1200)).unit, 0);
    let back = preset_of(&preset_json(&p)).expect("read");
    assert_eq!((back.options.size, back.options.unit), (OutputSize::Dpi(350), 0));
    // a kept preset's resolution read back within the range
    p.options.size = OutputSize::Dpi(9000);
    assert_eq!(preset_of(&preset_json(&p)).expect("read").options.size, OutputSize::Dpi(1200));
}

#[test]
fn the_export_settings_boxes_and_lists_are_25_units_high_centred_where_they_stood() {
    let mut r = settings(1600, 1200, 72);
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    // read: every control 25 high; the middles as measured before (a PNG's rows from 107)
    let preset = r.rect(Hit::Choice(ChoiceId::AdjustList(crate::ui::export_presets::PRESET_LIST)));
    assert!((preset.y - d.y - 37.5).abs() < 1e-3 && (preset.h - 25.0).abs() < 1e-3, "{preset:?}");
    let colour = r.rect(Hit::Choice(ChoiceId::AdjustList(100)));
    assert!((colour.y - d.y - (107.0 + 156.5)).abs() < 1e-3 && (colour.h - 25.0).abs() < 1e-3, "{colour:?}");
    let scale = r.rect(Hit::Field(FieldId::DialogAmount));
    let arrow = r.rect(Hit::Toggle(ToggleId::Export(OPEN + SCALE)));
    assert!((scale.y - d.y - (107.0 + 299.5)).abs() < 1e-3 && (scale.h - 25.0).abs() < 1e-3, "{scale:?}");
    assert!((arrow.y - scale.y).abs() < 1e-3 && (arrow.h - 25.0).abs() < 1e-3, "{arrow:?}");
    choice(&mut r, EXPORT_PIXELS);
    let (w, h) = (r.rect(Hit::Field(FieldId::DialogWidth)), r.rect(Hit::Field(FieldId::DialogHeight)));
    assert!((w.y - d.y - (107.0 + 328.5)).abs() < 1e-3 && (h.y - d.y - (107.0 + 358.5)).abs() < 1e-3, "{w:?} {h:?}");
    assert!((w.h - 25.0).abs() < 1e-3 && (h.h - 25.0).abs() < 1e-3);
    choice(&mut r, EXPORT_DPI);
    let dpi = r.rect(Hit::Field(FieldId::DialogDpi));
    assert!((dpi.y - d.y - (107.0 + 388.5)).abs() < 1e-3 && (dpi.h - 25.0).abs() < 1e-3, "{dpi:?}");
    // JPEG's quality the same
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Export(FileKind::Jpeg));
    r.ui.take_requests();
    r.ui.export_chosen(&r.e, "p", "/x/p", FileKind::Jpeg);
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    let q = r.rect(Hit::Field(FieldId::Adjust(0)));
    assert!((q.y - d.y - (107.0 + 42.5)).abs() < 1e-3 && (q.h - 25.0).abs() < 1e-3, "{q:?}");
}

/// A layers' info block: one 2 x 2 layer of `channels` with a vector mask drawn as pixels hiding
/// (1, 0) and the user's own mask hiding (0, 1) (its flags `real`), the masks' parameters
/// `params` (which, then their bytes) between.
fn two_masks(channels: &[Vec<u8>], real: u8, params: &[u8]) -> Vec<u8> {
    let mut info = 1u16.to_be_bytes().to_vec();
    for v in [0i32, 0, 2, 2] {
        info.extend(v.to_be_bytes());
    }
    let hide = vec![0u8, 0, 0];
    let mut ids: Vec<(i16, &Vec<u8>)> = [0i16, 1, 2, -1].into_iter().zip(channels).collect();
    ids.extend([(-2, &hide), (-3, &hide)]);
    info.extend((ids.len() as u16).to_be_bytes());
    for (id, c) in &ids {
        info.extend(id.to_be_bytes());
        info.extend((c.len() as u32).to_be_bytes());
    }
    info.extend(b"8BIMnorm");
    info.extend([255, 0, 0, 0]);
    let mut m = Vec::new();
    [0i32, 1, 1, 2].iter().for_each(|v| m.extend(v.to_be_bytes()));
    m.extend([255, if params.is_empty() { 8 } else { 8 | 0x10 }]);
    m.extend(params);
    m.extend([real, 255]);
    [1i32, 0, 2, 1].iter().for_each(|v| m.extend(v.to_be_bytes()));
    let extra = [(m.len() as u32).to_be_bytes().to_vec(), m, 0u32.to_be_bytes().to_vec(), vec![1, b'L', 0, 0]].concat();
    info.extend((extra.len() as u32).to_be_bytes());
    info.extend(extra);
    ids.iter().for_each(|(_, c)| info.extend(*c));
    info
}

#[test]
fn a_psd_layers_own_mask_beside_its_vector_mask_opens_with_both() {
    use super::export5::{four_planes, psd_with};
    let channels: Vec<Vec<u8>> = four_planes().iter().map(|p| [vec![0, 0], p.to_vec()].concat()).collect();
    let hidden = |real: u8, params: &[u8]| {
        let b = psd_with(8, &two_masks(&channels, real, params), None);
        let (doc, _) = crate::imports::read_psd("m.psd", &b).unwrap();
        let m = doc.layers[0].mask.clone().expect("a mask");
        (m.enabled, [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| m.hidden.pixel(x, y)[3]))
    };
    // the public format's: channel -3 the user's own mask in the block's second place, -2 the
    // vector mask drawn; what either hides is hidden
    assert_eq!(hidden(0, &[]), (true, [0, 255, 255, 0]));
    // the user's own off: the vector mask alone
    assert_eq!(hidden(2, &[]), (true, [0, 255, 0, 0]));
    // the masks' parameters before it (a density each: two bytes)
    assert_eq!(hidden(0, &[5, 200, 100]), (true, [0, 255, 255, 0]));
}
