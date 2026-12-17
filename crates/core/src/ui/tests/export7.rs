//! csp-export-7: the export settings' pop-up sliders; ICC and ITU Lab TIFFs, 16-bit YCbCr TIFFs
//! in blocks, bitmap PSDs.

use super::export5::{near, psd_head, read, tiff_of};
use super::*;
use crate::ui::export_popup::{CLOSE, DPI, HEIGHT, OPEN, QUALITY, SCALE, STEP, WIDTH};

/// The export settings for `kind` open (the file already chosen).
fn settings(kind: FileKind) -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Export(kind));
    r.ui.take_requests();
    r.ui.export_chosen(&r.e, "p", "/x/p", kind);
    r
}

/// The open pop-up: its box and top left, units from the dialog's corner.
type Open = Option<(u8, (f32, f32))>;

/// The open pop-up and the options.
fn now(r: &Rig) -> (Open, crate::files::ExportOptions) {
    match &r.ui.dialog {
        Some(Dialog::ExportSettings(x)) => (x.popup.map(|(n, p)| (n, p.at)), x.options.clone()),
        d => panic!("{d:?}"),
    }
}

fn texts(r: &mut Rig) -> Vec<String> {
    r.frame()
        .shapes
        .iter()
        .filter_map(|s| if let Shape::Text { text, .. } = s { Some(text.clone()) } else { None })
        .collect()
}

/// Where the words `label` start on the row of box `b`.
fn unit_at(r: &mut Rig, label: &str, b: R) -> Option<f32> {
    r.frame().shapes.iter().find_map(|s| match s {
        Shape::Text { text, x, y, .. } if text == label && *y >= b.y - 2.0 && *y < b.bottom() => Some(*x),
        _ => None,
    })
}

fn button(n: u8) -> Hit {
    Hit::Toggle(ToggleId::Export(OPEN + n))
}

fn step(r: &mut Rig, k: u8) {
    r.click(Hit::Toggle(ToggleId::Export(STEP + k)));
}

#[test]
fn the_qualitys_button_opens_a_pop_up_slider_where_let_go_and_the_box_follows_it() {
    // read: the button 10 units after the box, 25 across; the tap kind opens with its left 9 units
    // before the release point and its knob level with it, its track 60 long from 8 down; the
    // track linear in whole steps, the most at the top; the steps the button's own (10 and 1)
    let mut r = settings(FileKind::Jpeg);
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    let field = r.rect(Hit::Field(FieldId::Adjust(0)));
    let b = r.rect(button(QUALITY));
    assert!((b.x - field.right() - 10.0).abs() < 1e-3 && (b.w - 25.0).abs() < 1e-3, "{b:?} by {field:?}");
    r.click(button(QUALITY));
    let (cx, cy) = (b.x + b.w / 2.0 - d.x, b.y + b.h / 2.0 - d.y);
    let (n, (left, top)) = now(&r).0.expect("opened");
    // 100 is the most: the knob at the track's top, level with the release
    assert_eq!(n, QUALITY);
    assert!((left - (cx - 9.0)).abs() < 1e-3 && (top - (cy - 8.0)).abs() < 1e-3, "{left} {top}");
    let track = r.rect(Hit::Slider(SliderId::ExportPopup));
    assert!(((track.y - d.y) - (top + 8.0)).abs() < 1e-3 && (track.h - 60.0).abs() < 1e-3, "{track:?}");
    let x = track.x + track.w / 2.0;
    r.drag((x, track.y + track.h * 0.5), (x, track.y + track.h * 0.25));
    assert_eq!(now(&r).1.quality, 75, "1 + 99 x 3/4, whole");
    assert!(texts(&mut r).iter().any(|t| t == "75"), "the box follows");
    for (k, want) in [(0u8, 80u8), (1, 81), (2, 80), (3, 70), (3, 60), (0, 70)] {
        step(&mut r, k);
        assert_eq!(now(&r).1.quality, want, "step {k}");
    }
    // a press beside it closes it, the dialog left as it was
    r.click_at(d.x + 4.0, d.bottom() - 4.0);
    assert_eq!(now(&r).0, None, "closed by a press beside it");
    assert!(r.ui.dialog.is_some());
    // opened again: the knob still level with the release
    r.click(button(QUALITY));
    let (_, (_, top)) = now(&r).0.expect("opened");
    assert!((top - (cy - 68.0 + 69.0 / 99.0 * 60.0)).abs() < 1e-3, "{top}");
    r.click(Hit::Toggle(ToggleId::Export(CLOSE)));
    assert_eq!(now(&r).0, None);
    // WebP's: greyed until the file's size comes first
    let mut r = settings(FileKind::Webp);
    assert!(r.find(button(QUALITY)).is_none(), "WebP's quality greyed");
    r.click(Hit::Toggle(ToggleId::Export(crate::ui::dialog::EXPORT_WEBP_SIZE)));
    let field = r.rect(Hit::Field(FieldId::Adjust(0)));
    let b = r.rect(button(QUALITY));
    assert!((b.x - field.right() - 10.0).abs() < 1e-3 && (field.w - 65.0).abs() < 1e-3, "{b:?} by {field:?}");
    let before = now(&r).1.webp_quality;
    r.click(button(QUALITY));
    step(&mut r, 3);
    assert_eq!(now(&r).1.webp_quality, (before - 1) / 10 * 10, "WebP's quality down by ten");
}

#[test]
fn the_output_sizes_boxes_have_buttons_greyed_with_them_stepping_by_their_own_steps() {
    use crate::files::OutputSize;
    use crate::ui::dialog::{EXPORT_DPI, EXPORT_PIXELS};
    let mut r = settings(FileKind::Png);
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), false)).expect("open");
    // read: the boxes 65 across, the buttons 10 after them, the unit 40 after the box
    let scale = r.rect(Hit::Field(FieldId::DialogAmount));
    let b = r.rect(button(SCALE));
    assert!((scale.x - d.x - 245.0).abs() < 1e-3 && (scale.w - 65.0).abs() < 1e-3, "{scale:?}");
    assert!((b.x - scale.right() - 10.0).abs() < 1e-3 && (b.w - 25.0).abs() < 1e-3, "{b:?}");
    assert_eq!(unit_at(&mut r, "%", scale), Some(scale.right() + 40.0), "the per cent sign");
    // no quality here; the width, height and resolution greyed with their boxes
    for n in [QUALITY, WIDTH, HEIGHT, DPI] {
        assert!(r.find(button(n)).is_none(), "{n} greyed");
    }
    // the scale ratio in hundredths, by 10 % and 1 %
    r.click(button(SCALE));
    for (k, want) in [(1u8, 101.0), (0, 110.0), (0, 120.0), (2, 119.0), (3, 110.0)] {
        step(&mut r, k);
        assert_eq!(now(&r).1.size, OutputSize::Scale(want), "step {k}");
    }
    assert!(texts(&mut r).iter().any(|t| t == "110.00"), "the box follows");
    r.click(Hit::Toggle(ToggleId::Export(CLOSE)));
    // the width and height in pixels by 100 and 1, from the size the scale gave (110 %), the
    // other side following in the canvas's shape
    r.click(Hit::Toggle(ToggleId::Export(EXPORT_PIXELS)));
    assert!(r.find(button(SCALE)).is_none(), "the scale ratio greyed now");
    r.click(button(WIDTH));
    for (k, want) in [(0u8, 1800), (1, 1801), (3, 1800), (2, 1799), (3, 1700)] {
        step(&mut r, k);
        assert_eq!(now(&r).1.size, OutputSize::Pixels(want, (want as f32 * 0.75).round() as u32), "step {k}");
    }
    r.click(Hit::Toggle(ToggleId::Export(CLOSE)));
    r.click(button(HEIGHT));
    step(&mut r, 0);
    assert_eq!(now(&r).1.size, OutputSize::Pixels(1733, 1300));
    // the slider's ends: the least at its foot, the most at its top, within the box's range
    // (1 % to 1000 % of the canvas's side)
    let track = r.rect(Hit::Slider(SliderId::ExportPopup));
    let x = track.x + track.w / 2.0;
    r.drag((x, track.y + 1.0), (x, track.bottom() + 20.0));
    assert_eq!(now(&r).1.size, OutputSize::Pixels(16, 12));
    r.drag((x, track.bottom() - 1.0), (x, track.y - 20.0));
    assert_eq!(now(&r).1.size, OutputSize::Pixels(16_000, 12_000));
    r.click(Hit::Toggle(ToggleId::Export(CLOSE)));
    // the resolution by 100 and 10
    r.click(Hit::Toggle(ToggleId::Export(EXPORT_DPI)));
    let dpi = r.rect(Hit::Field(FieldId::DialogDpi));
    assert_eq!(unit_at(&mut r, "dpi", dpi), Some(dpi.right() + 40.0), "the unit");
    r.click(button(DPI));
    for (k, want) in [(0u8, 100), (1, 110), (2, 100), (3, 72), (1, 80)] {
        step(&mut r, k);
        assert_eq!(now(&r).1.size, OutputSize::Dpi(want), "step {k}");
    }
}

const RED: [u8; 4] = [255, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

/// The tags of an uncompressed three-sample TIFF `bits` deep, photometric `kind`.
fn three(kind: u32, bits: u32) -> Vec<(u16, u16, Vec<u32>)> {
    vec![(258, 3, vec![bits; 3]), (259, 3, vec![1]), (262, 3, vec![kind]), (277, 3, vec![3]), (278, 4, vec![1])]
}

/// 16-bit samples as a little-endian strip.
fn wide(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|s| (*s as u16).to_le_bytes()).collect()
}

#[test]
fn icc_and_itu_lab_tiffs_open() {
    // ICC: a* and b* about the middle (8 bits: white, red)
    let px = read("i.tif", &tiff_of(2, 1, three(9, 8), &[vec![255, 128, 128, 136, 208, 195]]));
    assert!(near(px[0], WHITE, 1) && near(px[1], RED, 6), "{px:?}");
    // 16 bits: 257 a step
    let strip = wide(&[65_535, 32_896, 32_896, 34_891, 53_456, 50_115]);
    let px = read("i16.tif", &tiff_of(2, 1, three(9, 16), &[strip]));
    assert!(near(px[0], WHITE, 1) && near(px[1], RED, 6), "{px:?}");
    // a lightness alone is grey
    let tags = vec![(258, 3, vec![8]), (259, 3, vec![1]), (262, 3, vec![9]), (277, 3, vec![1]), (278, 4, vec![1])];
    let px = read("g.tif", &tiff_of(2, 1, tags, &[vec![255, 0]]));
    assert!(near(px[0], WHITE, 1) && near(px[1], [0, 0, 0, 255], 1), "{px:?}");
    // ITU: lightness 0..100, a* -85..85 and b* -75..125 over the samples' range (white, red)
    let px = read("t.tif", &tiff_of(2, 1, three(10, 8), &[vec![255, 128, 96, 136, 248, 181]]));
    assert!(near(px[0], WHITE, 2) && near(px[1], RED, 6), "{px:?}");
}

#[test]
fn sixteen_bit_ycbcr_tiffs_open_alone_and_in_blocks() {
    // red as Y 76, Cb 85, Cr 255 and blue as Y 29, Cb 255, Cr 107, each 257 times as much
    let k = |v: &[u32]| wide(&v.iter().map(|s| s * 257).collect::<Vec<_>>());
    let tags = |rows: u32, sub: (u32, u32)| {
        let mut t = three(6, 16);
        t.push((530, 3, vec![sub.0, sub.1]));
        t.iter_mut().for_each(|t| {
            if t.0 == 278 {
                t.2 = vec![rows];
            }
        });
        t
    };
    let px = read("y.tif", &tiff_of(2, 1, tags(1, (1, 1)), &[k(&[76, 85, 255, 29, 255, 107])]));
    assert!(near(px[0], RED, 3) && near(px[1], [0, 0, 255, 255], 3), "{px:?}");
    // blocks of 2 x 2: each block its four lumas, then its chromas
    let strip = k(&[76, 76, 76, 76, 85, 255, 29, 29, 29, 29, 255, 107]);
    let px = read("y2.tif", &tiff_of(4, 2, tags(2, (2, 2)), &[strip]));
    assert!(near(px[0], RED, 3) && near(px[5], RED, 3), "{px:?}");
    assert!(near(px[2], [0, 0, 255, 255], 3) && near(px[7], [0, 0, 255, 255], 3), "{px:?}");
}

#[test]
fn bitmap_psds_open_a_set_bit_black() {
    // 10 x 2, rows two bytes each: the first row black at 0, 2, 8 and 9, the second at 9
    let mut b = psd_head(1, 1, (10, 2), 1, 0);
    b.extend(0u32.to_be_bytes());
    b.extend(0u16.to_be_bytes());
    b.extend([0xA0, 0xC0, 0x00, 0x40]);
    let px = crate::imports::document_picture_rgba("b.psd", &b).unwrap().unwrap().2;
    let black: Vec<usize> =
        px.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| **p == [0, 0, 0, 255]).map(|(i, _)| i).collect();
    assert_eq!(black, [0, 2, 8, 9, 19]);
    assert!(px.as_chunks::<4>().0.iter().all(|p| *p == [0, 0, 0, 255] || *p == [255; 4]), "{px:?}");
    // one bit is a bitmap's alone
    let mut b = psd_head(1, 1, (10, 2), 1, 1);
    b.extend(0u32.to_be_bytes());
    b.extend(0u16.to_be_bytes());
    b.extend([0; 4]);
    assert!(crate::imports::read_psd("g.psd", &b).is_err());
}
