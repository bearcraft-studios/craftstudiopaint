//! The watermark's frame as an image transform's (Shift, Alt, the knob, the turn's angle), its
//! opacity's slider, the noise pattern's strength and its popup slider, and the picture kinds the
//! watermark, Color Match and the Sub View read, driven as the apps drive them.

use super::*;
use crate::ui::export_watermark as wm;

/// An export's settings open with the watermark page over them and a 160 x 120 picture laid.
fn page() -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Export(FileKind::Png));
    r.ui.take_requests();
    r.ui.export_chosen(&r.e, "p", "/x/p", FileKind::Png);
    r.click(Hit::Toggle(ToggleId::Export(wm::ON)));
    r.click(Hit::Toggle(ToggleId::Export(wm::OPEN)));
    let mut d = Document::new(160, 120, 72);
    d.paper.present = false;
    let id = d.add_layer();
    if let Some(l) = d.layer_mut(id) {
        for y in 0..120 {
            for x in 0..160 {
                l.pixels.set_pixel(x, y, [255, 0, 0, 255]);
            }
        }
    }
    assert!(r.ui.watermark_picture("mark.png", &crate::files::png_bytes(&d).unwrap()));
    r
}

fn settings(r: &Rig) -> dialog::ExportSettings {
    match &r.ui.dialog {
        Some(Dialog::ExportSettings(x)) => (**x).clone(),
        other => panic!("no export settings: {other:?}"),
    }
}

fn mark(r: &Rig) -> crate::watermark::Watermark {
    settings(r).options.watermark
}

fn mid(r: R) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

/// The preview's units per output pixel (the output 1600 x 1200).
fn units(r: &mut Rig) -> (R, f32) {
    let view = r.rect(Hit::Slider(SliderId::Watermark(wm::TURN)));
    let pic = wm::picture_rect(view, (1600, 1200));
    (view, pic.w / 1600.0)
}

/// The watermark's middle in the preview `view`.
fn centre(view: R, w: &crate::watermark::Watermark) -> (f32, f32) {
    let pic = wm::picture_rect(view, (1600, 1200));
    (pic.x + w.position.0 * pic.w, pic.y + w.position.1 * pic.h)
}

fn near(a: (f32, f32), b: (f32, f32), by: f32) -> bool {
    (a.0 - b.0).abs() <= by && (a.1 - b.1).abs() <= by
}

/// A point 12 units out from the middle of side `side` (`wm::SIDE..`) of the watermark `w`'s frame
/// in the preview `view`: in the band just outside it that turns it, off the handles' grips.
fn outside(view: R, w: &crate::watermark::Watermark, side: u8) -> (f32, f32) {
    let f = wm::frame(w, wm::picture_rect(view, (1600, 1200)), (1600, 1200));
    let c = centre(view, w);
    let m = wm::handle_at(&f, side);
    let len = (m.0 - c.0).hypot(m.1 - c.1);
    (m.0 + (m.0 - c.0) / len * 12.0, m.1 + (m.1 - c.1) / len * 12.0)
}

#[test]
fn the_watermarks_corners_and_sides_scale_it_from_the_opposite_one() {
    let mut r = page();
    let (_, k) = units(&mut r);
    let out = (1600, 1200);
    // the bottom right corner pulled 20 units across: wider only, by 10 units a half-width of
    // 80 px, its top left corner where it was
    let before = mark(&r).corners(out);
    let c = mid(r.rect(Hit::Slider(SliderId::Watermark(wm::CORNER + 2))));
    r.drag(c, (c.0 + 20.0, c.1));
    let w = mark(&r);
    let want = 100.0 * (1.0 + 10.0 / (80.0 * k));
    assert!((w.scale.0 - want).abs() < 0.5 && (w.scale.1 - 100.0).abs() < 0.01, "{:?} {want}", w.scale);
    let after = w.corners(out);
    assert!(near(after[0], before[0], 0.6), "{after:?} {before:?}");
    assert!((after[2].0 - (before[2].0 + 20.0 / k)).abs() < 1.0, "{after:?}");
    // the top side pulled up: taller only, its bottom where it was
    let before = after;
    let top = mid(r.rect(Hit::Slider(SliderId::Watermark(wm::SIDE))));
    r.drag(top, (top.0, top.1 - 12.0));
    let w = mark(&r);
    assert!(w.scale.1 > 140.0 && (w.scale.0 - want).abs() < 0.5, "{:?}", w.scale);
    let after = w.corners(out);
    assert!(near(after[3], before[3], 0.6) && near(after[2], before[2], 0.6), "{after:?} {before:?}");
}

#[test]
fn shift_keeps_the_watermarks_shape_and_its_moves_straight_and_its_angle_in_45_degree_steps() {
    let mut r = page();
    let (view, k) = units(&mut r);
    // Shift on a corner pulled across: both ways alike, the opposite corner still put
    let before = mark(&r).corners((1600, 1200));
    r.t.keys.shift = true;
    let c = mid(r.rect(Hit::Slider(SliderId::Watermark(wm::CORNER + 2))));
    r.drag(c, (c.0 + 20.0, c.1));
    let w = mark(&r);
    let want = 100.0 * (1.0 + 10.0 / (80.0 * k));
    assert!((w.scale.0 - want).abs() < 0.5 && (w.scale.1 - want).abs() < 0.5, "{:?}", w.scale);
    assert!(near(w.corners((1600, 1200))[0], before[0], 0.6));
    // Shift on a side: the other way too
    let side = mid(r.rect(Hit::Slider(SliderId::Watermark(wm::SIDE + 1))));
    r.drag(side, (side.0 + 10.0, side.1));
    let w = mark(&r);
    assert!(w.scale.0 > want + 5.0 && (w.scale.0 - w.scale.1).abs() < 0.01, "{:?}", w.scale);
    // a move mostly across with Shift: across only
    let was = w.position;
    let inside = mid(r.rect(Hit::Slider(SliderId::Watermark(wm::MOVE))));
    r.drag(inside, (inside.0 + 30.0, inside.1 + 6.0));
    let w = mark(&r);
    assert!((w.position.0 - (was.0 + 30.0 / k / 1600.0)).abs() < 1e-3, "{:?}", w.position);
    assert!((w.position.1 - was.1).abs() < 1e-6, "{:?}", w.position);
    // turned about 50 degrees round its middle with Shift: the whole angle to 45
    let from = outside(view, &w, wm::SIDE + 1);
    let centre = centre(view, &w);
    let d = from.0 - centre.0;
    let a = 50f32.to_radians();
    r.drag(from, (centre.0 + d * a.cos(), centre.1 + d * a.sin()));
    assert_eq!(mark(&r).rotation, 45.0);
    r.t.keys.shift = false;
}

#[test]
fn alt_scales_the_watermark_about_its_middle() {
    let mut r = page();
    let (_, k) = units(&mut r);
    r.t.keys.alt = true;
    let was = mark(&r).position;
    let c = mid(r.rect(Hit::Slider(SliderId::Watermark(wm::CORNER + 2))));
    r.drag(c, (c.0 + 20.0, c.1));
    let w = mark(&r);
    // its middle stays; the corner's 20 units on a half-width of 80 px
    assert!(near(w.position, was, 1e-4), "{:?}", w.position);
    assert!((w.scale.0 - 100.0 * (1.0 + 20.0 / (80.0 * k))).abs() < 0.5 && (w.scale.1 - 100.0).abs() < 0.01);
    r.t.keys.alt = false;
}

#[test]
fn the_watermark_turns_from_just_outside_its_frame_its_angle_kept_round() {
    let mut r = page();
    let (view, _) = units(&mut r);
    let centre = centre(view, &mark(&r));
    // a quarter turn back (anticlockwise): 270, not -90
    let right = outside(view, &mark(&r), wm::SIDE + 1);
    let d = right.0 - centre.0;
    r.drag(right, (centre.0, centre.1 - d));
    let w = mark(&r);
    assert!((w.rotation - 270.0).abs() < 0.5, "{}", w.rotation);
    // a quarter on (its right side now on top): 180
    let top = outside(view, &w, wm::SIDE + 1);
    let d = centre.1 - top.1;
    r.drag(top, (centre.0 - d, centre.1));
    let w = mark(&r);
    assert!((w.rotation - 180.0).abs() < 0.5, "{}", w.rotation);
    let f = wm::frame(&w, wm::picture_rect(view, (1600, 1200)), (1600, 1200));
    // turned 45: a press inside the box round it but outside the frame itself turns, not moves
    let above = outside(view, &w, wm::SIDE + 2);
    let d = centre.1 - above.1;
    let r45 = |v: f32| (centre.0 + v * 45f32.to_radians().cos(), centre.1 + v * 45f32.to_radians().sin());
    r.drag(above, r45(d));
    let w = mark(&r);
    assert!((w.rotation - 315.0).abs() < 0.5, "{}", w.rotation);
    let f45 = wm::frame(&w, wm::picture_rect(view, (1600, 1200)), (1600, 1200));
    let (x0, y0) = f45.iter().fold((f32::MAX, f32::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)));
    let corner = (x0 + 0.5, y0 + 0.5);
    assert!(!wm::inside(&f45, corner) && wm::inside(&f45, centre));
    let was = w.position;
    r.drag(corner, (corner.0 + 6.0, corner.1 - 6.0));
    let w = mark(&r);
    assert_eq!(w.position, was);
    assert!((w.rotation - 315.0).abs() > 1.0, "{}", w.rotation);
    // the knob: the canvas transform's 30 units out from the top's middle, square to it
    let top = wm::handle_at(&f, wm::SIDE);
    let (kx, ky) = wm::knob(&f);
    assert!(((kx - top.0).hypot(ky - top.1) - 30.0).abs() < 1e-3);
}

#[test]
fn the_watermarks_opacity_is_a_slider_from_0_to_100_with_its_number_and_arrows() {
    let mut r = page();
    let bar = r.rect(Hit::Slider(SliderId::Watermark(wm::OPACITY_BAR)));
    // a press a quarter of the way along: 25; the ends 0 and 100
    r.click_at(bar.x + bar.w * 0.25, bar.y + bar.h / 2.0);
    assert_eq!(mark(&r).opacity, 25);
    r.drag(mid(bar), (bar.x - 40.0, bar.y));
    assert_eq!(mark(&r).opacity, 0);
    r.drag(mid(bar), (bar.right() + 40.0, bar.y));
    assert_eq!(mark(&r).opacity, 100);
    // its arrows: a percent each, kept within 0 to 100
    r.click(Hit::Spin(SliderId::Watermark(wm::OPACITY_BAR), false));
    assert_eq!(mark(&r).opacity, 99);
    r.click(Hit::Spin(SliderId::Watermark(wm::OPACITY_BAR), true));
    r.click(Hit::Spin(SliderId::Watermark(wm::OPACITY_BAR), true));
    assert_eq!(mark(&r).opacity, 100);
    // its number typed still
    r.click(Hit::Field(FieldId::Adjust(wm::OPACITY)));
    r.ui.set_field_text(&mut r.e, "40".into());
    r.ui.field_done(&mut r.e, true);
    assert_eq!((mark(&r).opacity, mark(&r).level()), (40, 102));
}

#[test]
fn the_noise_strength_runs_from_1_to_100_on_its_popup_slider_and_is_kept_in_hundredths() {
    let mut r = page();
    // off: its popup's button does nothing
    assert!(!settings(&r).strength_popup);
    r.click(Hit::Toggle(ToggleId::Export(wm::NOISE)));
    let x = settings(&r);
    // nothing set yet shows as 1 (read: the field's least)
    assert_eq!((x.options.noise.strength, wm::field(&x, wm::STRENGTH).as_deref()), (0, Some("1")));
    // typed under and over: 1 and 100
    for (typed, kept) in [("0", 1), ("250", 100), ("37", 37)] {
        r.click(Hit::Field(FieldId::Adjust(wm::STRENGTH)));
        r.ui.set_field_text(&mut r.e, typed.into());
        r.ui.field_done(&mut r.e, true);
        assert_eq!(settings(&r).options.noise.strength, kept, "{typed}");
    }
    // the button opens the popup slider; its left end is 1, its right 100, let go it closes
    r.click(Hit::Toggle(ToggleId::Export(wm::STRENGTH_POP)));
    assert!(settings(&r).strength_popup);
    let track = r.rect(Hit::Slider(SliderId::Watermark(wm::STRENGTH_BAR)));
    let y = track.y + track.h / 2.0;
    r.drag((track.x + track.w / 2.0, y), (track.x - 30.0, y));
    assert_eq!((settings(&r).options.noise.strength, settings(&r).strength_popup), (1, false));
    r.click(Hit::Toggle(ToggleId::Export(wm::STRENGTH_POP)));
    let track = r.rect(Hit::Slider(SliderId::Watermark(wm::STRENGTH_BAR)));
    r.drag((track.x + 2.0, y), (track.x + track.w * 0.25, y));
    assert_eq!(settings(&r).options.noise.strength, 26);
    // kept as a hundredth of the field (read: `intensity`, a fraction), read back as the field
    let o =
        crate::files::ExportOptions { noise: crate::watermark::Noise { on: true, strength: 80 }, ..Default::default() };
    let v = crate::settings::export_json(&o);
    assert_eq!(v["aidisturbance"]["intensity"].as_f64(), Some(0.8));
    let mut back = crate::files::ExportOptions::default();
    crate::settings::export_of(&v, &mut back, &|_, _| None);
    assert_eq!(back.noise, o.noise);
    // one kept as a percent before reads as that percent
    assert_eq!((crate::watermark::Noise::strength_of(30.0), crate::watermark::Noise::strength_of(0.3)), (30, 30));
}

// ---- the picture kinds ----

/// A TIFF of one strip holding `strip`, with `tags` (tag, kind 3 or 4, values) besides its size
/// and the strip's place.
fn tiff(le: bool, w: u32, h: u32, mut tags: Vec<(u16, u16, Vec<u32>)>, strip: &[u8]) -> Vec<u8> {
    let u16b = |v: u16| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    let u32b = |v: u32| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    let mut out = Vec::new();
    out.extend_from_slice(if le { b"II" } else { b"MM" });
    out.extend_from_slice(&u16b(42));
    let pad = strip.len() % 2;
    let ifd = 8 + (strip.len() + pad) as u32;
    out.extend_from_slice(&u32b(ifd));
    out.extend_from_slice(strip);
    out.extend(std::iter::repeat_n(0, pad));
    tags.extend([(256, 4, vec![w]), (257, 4, vec![h]), (273, 4, vec![8]), (279, 4, vec![strip.len() as u32])]);
    tags.sort_by_key(|t| t.0);
    let extra_at = ifd + 2 + 12 * tags.len() as u32 + 4;
    let mut extra = Vec::new();
    out.extend_from_slice(&u16b(tags.len() as u16));
    for (tag, kind, vals) in &tags {
        out.extend_from_slice(&u16b(*tag));
        out.extend_from_slice(&u16b(*kind));
        out.extend_from_slice(&u32b(vals.len() as u32));
        let bytes: Vec<u8> =
            vals.iter().flat_map(|v| if *kind == 3 { u16b(*v as u16).to_vec() } else { u32b(*v).to_vec() }).collect();
        if bytes.len() <= 4 {
            out.extend(bytes.iter().copied().chain(std::iter::repeat(0)).take(4));
        } else {
            out.extend_from_slice(&u32b(extra_at + extra.len() as u32));
            extra.extend(bytes);
        }
    }
    out.extend_from_slice(&u32b(0));
    out.extend(extra);
    out
}

/// TIFF's LZW (codes highest bit first, a clear first, the width one code early, an end).
fn lzw(data: &[u8]) -> Vec<u8> {
    let mut dict: std::collections::HashMap<Vec<u8>, u16> = (0..=255u8).map(|b| (vec![b], u16::from(b))).collect();
    let (mut next, mut width) = (258u32, 9u32);
    let (mut out, mut acc, mut n) = (Vec::new(), 0u64, 0u32);
    let mut put = |code: u32, width: u32| {
        acc = acc << width | u64::from(code);
        n += width;
        while n >= 8 {
            out.push((acc >> (n - 8)) as u8);
            n -= 8;
        }
    };
    put(256, width);
    let mut w: Vec<u8> = Vec::new();
    for &c in data {
        let mut wc = w.clone();
        wc.push(c);
        if dict.contains_key(&wc) {
            w = wc;
            continue;
        }
        put(u32::from(dict[&w]), width);
        dict.insert(wc, next as u16);
        next += 1;
        if next >= 1 << width {
            width += 1;
        }
        w = vec![c];
    }
    put(u32::from(dict[&w]), width);
    if next + 1 >= 1 << width {
        width += 1;
    }
    put(257, width);
    put(0, 7);
    out
}

/// A `w` x `h` picture of many colours, runs among them (so codes repeat and the widths grow).
fn busy(w: u32, h: u32) -> Vec<[u8; 3]> {
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            if (x / 4 + y) % 3 == 0 { [200, 10, 10] } else { [(x * 7) as u8, (y * 13) as u8, ((x ^ y) * 5) as u8] }
        })
        .collect()
}

fn rgba(px: &[[u8; 3]]) -> Vec<u8> {
    px.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect()
}

#[test]
fn tiffs_in_lzw_deflate_or_16_bits_with_the_predictor_or_a_colour_map_are_read() {
    let (w, h) = (40u32, 30u32);
    let px = busy(w, h);
    let flat: Vec<u8> = px.iter().flatten().copied().collect();
    let rgb = |c: u32| vec![(258, 3, vec![8, 8, 8]), (259, 3, vec![c]), (262, 3, vec![2]), (277, 3, vec![3])];
    // LZW, both byte orders; its codes reach 10 bits
    let packed = lzw(&flat);
    assert!(packed.len() * 8 > 600 * 9, "{}", packed.len());
    for le in [true, false] {
        let (fw, fh, got) = crate::imports::any_picture_rgba("l.tif", &tiff(le, w, h, rgb(5), &packed)).unwrap();
        assert_eq!((fw, fh), (w, h));
        assert!(got == rgba(&px), "LZW, little end first: {le}");
    }
    // Deflate
    let z = miniz_oxide::deflate::compress_to_vec_zlib(&flat, 6);
    assert_eq!(crate::imports::any_picture_rgba("d.tif", &tiff(true, w, h, rgb(8), &z)).unwrap().2, rgba(&px));
    // LZW with the horizontal predictor: each sample the difference from the one before it
    let mut diff = flat.clone();
    for line in diff.chunks_mut(w as usize * 3) {
        for i in (3..line.len()).rev() {
            line[i] = line[i].wrapping_sub(line[i - 3]);
        }
    }
    let mut tags = rgb(5);
    tags.push((317, 3, vec![2]));
    assert_eq!(crate::imports::any_picture_rgba("p.tif", &tiff(true, w, h, tags, &lzw(&diff))).unwrap().2, rgba(&px));
    // 16 bits a sample, big end first: taken to 8 rounded
    let wide: Vec<u8> = flat.iter().flat_map(|v| (u16::from(*v) * 257).to_be_bytes()).collect();
    let tags = vec![(258, 3, vec![16, 16, 16]), (259, 3, vec![1]), (262, 3, vec![2]), (277, 3, vec![3])];
    assert_eq!(crate::imports::any_picture_rgba("s.tif", &tiff(false, w, h, tags, &wide)).unwrap().2, rgba(&px));
    // 8 bits through a colour map (red, green, blue, 256 each, 16 bits)
    let map: Vec<u32> = (0..256u32)
        .map(|i| i << 8)
        .chain((0..256u32).map(|i| (255 - i) << 8))
        .chain(std::iter::repeat_n(0x8000, 256))
        .collect();
    let tags = vec![(258, 3, vec![8]), (259, 3, vec![1]), (262, 3, vec![3]), (277, 3, vec![1]), (320, 3, map)];
    let (_, _, got) = crate::imports::any_picture_rgba("m.tif", &tiff(true, 2, 1, tags, &[0, 200])).unwrap();
    assert_eq!(got, [0, 255, 128, 255, 200, 55, 128, 255]);
}

/// A BMP with a 40-byte header: `extra` (bit fields or a colour table) after it, then `rows`
/// (bottom up, each padded to 4 bytes).
fn bmp(w: i32, h: i32, bits: u16, compression: u32, extra: &[u8], rows: &[Vec<u8>]) -> Vec<u8> {
    let data = 54 + extra.len() as u32;
    let mut px = Vec::new();
    for r in rows {
        px.extend_from_slice(r);
        px.extend(std::iter::repeat_n(0, (4 - r.len() % 4) % 4));
    }
    let mut out = b"BM".to_vec();
    out.extend((data + px.len() as u32).to_le_bytes());
    out.extend([0; 4]);
    out.extend(data.to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(bits.to_le_bytes());
    out.extend(compression.to_le_bytes());
    out.extend([0; 20]);
    out.extend_from_slice(extra);
    out.extend(px);
    out
}

/// A Targa's 18-byte header and `rest`.
fn tga(kind: u8, map: (u16, u16, u8), (w, h): (u16, u16), bits: u8, desc: u8, rest: &[u8]) -> Vec<u8> {
    let mut out = vec![0, u8::from(map.1 > 0), kind];
    out.extend(map.0.to_le_bytes());
    out.extend(map.1.to_le_bytes());
    out.push(map.2);
    out.extend([0; 4]);
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    out.extend([bits, desc]);
    out.extend_from_slice(rest);
    out
}

#[test]
fn bmps_with_bit_fields_16_bits_or_small_tables_and_targas_through_a_map_or_grey_are_read() {
    let read = |name: &str, b: &[u8]| crate::imports::any_picture_rgba(name, b).map(|p| p.2);
    // 16 bits, 5-6-5 by its bit fields: red, then green
    let masks: Vec<u8> = [0xF800u32, 0x07E0, 0x001F].iter().flat_map(|m| m.to_le_bytes()).collect();
    let row: Vec<u8> = [0xF800u16, 0x07E0].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(read("a.bmp", &bmp(2, 1, 16, 3, &masks, &[row])).unwrap(), [255, 0, 0, 255, 0, 255, 0, 255]);
    // 16 bits plain: 5-5-5
    let row: Vec<u8> = [0x7C00u16, 0x001F].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(read("b.bmp", &bmp(2, 1, 16, 0, &[], &[row])).unwrap(), [255, 0, 0, 255, 0, 0, 255, 255]);
    // 32 bits by bit fields in red, green, blue, alpha byte order
    let mut masks: Vec<u8> = [0xFFu32, 0xFF00, 0xFF_0000].iter().flat_map(|m| m.to_le_bytes()).collect();
    masks.extend(0xFF00_0000u32.to_le_bytes());
    let mut v5 = bmp(1, 1, 32, 6, &masks, &[vec![10, 20, 30, 128]]);
    assert_eq!(read("c.bmp", &v5).unwrap(), [10, 20, 30, 128]);
    v5[30] = 9;
    assert!(read("c.bmp", &v5).is_err(), "an unknown compression is refused");
    // 4 and 1 bits through their tables, top down
    let table: Vec<u8> = [[0u8, 0, 255, 0], [0, 255, 0, 0]].into_iter().flatten().collect();
    assert_eq!(
        read("d.bmp", &bmp(3, -1, 4, 0, &table, &[vec![0x01, 0x10]])).unwrap(),
        [255, 0, 0, 255, 0, 255, 0, 255, 0, 255, 0, 255]
    );
    assert_eq!(
        read("e.bmp", &bmp(2, 1, 1, 0, &table, &[vec![0b0100_0000]])).unwrap(),
        [255, 0, 0, 255, 0, 255, 0, 255]
    );
    // a Targa through its colour map (24-bit entries, the first numbered 1), run-length
    let mut rest: Vec<u8> = [[0u8, 0, 255], [255, 0, 0]].into_iter().flatten().collect();
    rest.extend([0x81, 2, 0x00, 1]);
    assert_eq!(
        read("f.tga", &tga(9, (1, 2, 24), (3, 1), 8, 0x20, &rest)).unwrap(),
        [0, 0, 255, 255, 0, 0, 255, 255, 255, 0, 0, 255]
    );
    // grey, right to left, bottom up
    assert_eq!(
        read("g.tga", &tga(3, (0, 0, 0), (2, 2), 8, 0x10, &[1, 2, 3, 4])).unwrap(),
        [4, 4, 4, 255, 3, 3, 3, 255, 2, 2, 2, 255, 1, 1, 1, 255]
    );
    // 16 bits true colour, its alpha bit unused: opaque
    let rest: Vec<u8> = [0x7C00u16, 0x03E0].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(read("h.tga", &tga(2, (0, 0, 0), (2, 1), 16, 0x21, &rest)).unwrap(), [255, 0, 0, 255, 0, 255, 0, 255]);
}

#[test]
fn color_match_and_the_sub_view_take_every_picture_kind_the_watermark_does() {
    use crate::ui::adjust::AdjustKind;
    let mut r = Rig::new(LayoutKind::Desktop);
    let mut d = Document::new(3, 2, 72);
    d.paper.present = false;
    let id = d.add_layer();
    if let Some(l) = d.layer_mut(id) {
        l.pixels.set_pixel(0, 0, [255, 0, 0, 255]);
    }
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::ColorMatch));
    for (name, bytes) in [
        ("m.bmp", crate::files::bmp_bytes(&d)),
        ("m.tga", crate::files::tga_bytes(&d)),
        ("m.tif", crate::files::tiff_bytes(&d)),
    ] {
        assert!(r.ui.add_match_picture(&mut r.e, name, &bytes), "Color Match: {name}");
        assert!(crate::subview::Picture::read(name, bytes).is_ok(), "the Sub View: {name}");
    }
    let Some(Dialog::Adjust(a)) = &r.ui.dialog else { panic!("no dialog") };
    assert_eq!(a.sources.as_ref().map(|s| s.pictures.len()), Some(11));
}
