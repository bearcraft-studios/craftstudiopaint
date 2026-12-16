//! The watermark frame's handle grips as the image transform's hit test makes them (a mouse's
//! square on the screen, a finger's stretched away from the frame, the knob's half as far, the
//! sides' order) and the press that becomes a drag only past a few units or held, driven as the
//! apps drive them.

use super::*;
use crate::ui::export_watermark as wm;

const OUT: (u32, u32) = (1600, 1200);

/// An export's settings open with the watermark page over them, a 160 x 120 picture laid at
/// `scale` percent across and down, turned `turn` degrees.
fn page(scale: (f32, f32), turn: f32) -> Rig {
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
    if let Some(Dialog::ExportSettings(x)) = r.ui.dialog.as_mut() {
        x.options.watermark.scale = scale;
        x.options.watermark.rotation = turn;
    }
    r
}

fn mark(r: &Rig) -> crate::watermark::Watermark {
    match &r.ui.dialog {
        Some(Dialog::ExportSettings(x)) => x.options.watermark.clone(),
        other => panic!("no export settings: {other:?}"),
    }
}

/// The picture's box in the preview and the watermark's frame on it.
fn frame(r: &mut Rig) -> (R, [(f32, f32); 4]) {
    let view = r.rect(Hit::Slider(SliderId::Watermark(wm::TURN)));
    let pic = wm::picture_rect(view, OUT);
    (pic, wm::frame(&mark(r), pic, OUT))
}

fn middle(f: &[(f32, f32); 4]) -> (f32, f32) {
    ((f[0].0 + f[2].0) / 2.0, (f[0].1 + f[2].1) / 2.0)
}

/// One pointer's events (a finger's or a mouse's): down at `path[0]`, through the rest, up at
/// the last, `gap` seconds apart.
fn send(r: &mut Rig, kind: PointerKind, path: &[(f32, f32)], gap: f64) {
    let last = path.len().saturating_sub(1);
    for (i, &(x, y)) in path.iter().enumerate() {
        r.clock += gap;
        let phase = match i {
            0 => Phase::Down,
            i if i == last => Phase::Up,
            _ => Phase::Move,
        };
        let ev = PointerEvent::new(7, phase, kind, x, y, 1.0, 0.0, r.clock);
        r.ui.pointer(&mut r.e, &mut r.t, &ev);
    }
}

#[test]
fn a_mouses_grip_on_a_turned_frame_is_a_square_on_the_screen() {
    let mut r = page((400.0, 400.0), 45.0);
    let (pic, f) = frame(&mut r);
    let was = mark(&r);
    let tl = f[0];
    // 8 units right and down of the top left corner: inside its screen square, though 11 units
    // along the turned frame's top
    let at = (tl.0 + 8.0, tl.1 + 8.0);
    assert_eq!(wm::hit(&was, pic, OUT, at, false), Some(wm::CORNER));
    // 11 units straight down from it: inside the turned square but not the screen's, so inside
    // the frame it moves
    assert_eq!(wm::hit(&was, pic, OUT, (tl.0, tl.1 + 11.0), false), Some(wm::MOVE));
    // the corner taken by the mouse scales the frame
    r.drag(at, (at.0 - 10.0, at.1 - 10.0));
    let w = mark(&r);
    assert!(w.scale.0 > was.scale.0 + 1.0 && (w.rotation - was.rotation).abs() < 1e-3, "{:?}", w.scale);
}

#[test]
fn a_fingers_grip_reaches_away_from_the_frame_and_not_into_it() {
    let mut r = page((400.0, 400.0), 0.0);
    let (pic, f) = frame(&mut r);
    let was = mark(&r);
    let br = f[2];
    // out past the bottom right corner: its grip
    assert_eq!(wm::hit(&was, pic, OUT, (br.0 + 20.0, br.1 + 20.0), true), Some(wm::CORNER + 2));
    // 15 units in from it both ways: inside the frame, near its sides: the move
    let inside = (br.0 - 15.0, br.1 - 15.0);
    assert_eq!(wm::hit(&was, pic, OUT, inside, true), Some(wm::MOVE));
    // the top side's handle: 11 units above it is its grip (farther, the knob's), 12 below it
    // (inside) the move
    let top = wm::handle_at(&f, wm::SIDE);
    assert_eq!(wm::hit(&was, pic, OUT, (top.0, top.1 - 11.0), true), Some(wm::SIDE));
    assert_eq!(wm::hit(&was, pic, OUT, (top.0, top.1 + 12.0), true), Some(wm::MOVE));
    // a finger dragging from inside near the corner moves the frame, its size kept
    send(&mut r, PointerKind::Touch, &[inside, (inside.0 + 5.0, inside.1), (inside.0 + 10.0, inside.1)], 0.01);
    let w = mark(&r);
    assert!(w.position.0 > was.position.0 && w.scale == was.scale, "{:?} {:?}", w.position, w.scale);
}

#[test]
fn the_knobs_finger_grip_reaches_half_as_far() {
    let mut r = page((100.0, 100.0), 0.0);
    let (pic, f) = frame(&mut r);
    let was = mark(&r);
    let (kx, ky) = wm::knob(&f);
    // 15 units above the knob a finger still takes it; 20 above it nothing (past the band)
    assert_eq!(wm::hit(&was, pic, OUT, (kx, ky - 15.0), true), Some(wm::TURN));
    assert_eq!(wm::hit(&was, pic, OUT, (kx, ky - 20.0), true), None);
    let c = middle(&f);
    let at = (kx, ky - 20.0);
    send(&mut r, PointerKind::Touch, &[at, (at.0 + 20.0, at.1 + 5.0), (c.0 + 40.0, c.1)], 0.01);
    assert_eq!(mark(&r).rotation, was.rotation);
}

#[test]
fn the_sides_handles_are_tried_top_bottom_left_right() {
    // a frame 10 units wide and 190 tall: its left and right handles' grips overlap in the middle
    let mut r = page((35.0, 900.0), 0.0);
    let (pic, f) = frame(&mut r);
    let w = mark(&r);
    let (l, rt) = (wm::handle_at(&f, wm::SIDE + 3), wm::handle_at(&f, wm::SIDE + 1));
    assert!((rt.0 - l.0) < 2.0 * 8.5 && (rt.0 - l.0) > 5.0, "{l:?} {rt:?}");
    assert_eq!(wm::hit(&w, pic, OUT, middle(&f), false), Some(wm::SIDE + 3));
}

#[test]
fn a_press_drags_the_frame_only_once_it_has_gone_three_units_or_been_held() {
    let mut r = page((400.0, 400.0), 0.0);
    let (_, f) = frame(&mut r);
    let was = mark(&r);
    let c = middle(&f);
    // under a unit: never a drag, however long held
    send(&mut r, PointerKind::Mouse, &[c, (c.0 + 0.4, c.1), (c.0 + 0.8, c.1)], 0.5);
    assert_eq!(mark(&r).position, was.position);
    // 2 units at once: not yet
    send(&mut r, PointerKind::Mouse, &[c, (c.0 + 2.0, c.1), (c.0 + 2.0, c.1)], 0.01);
    assert_eq!(mark(&r).position, was.position);
    // 2 units after a third of a second held: held long enough, it moves
    send(&mut r, PointerKind::Mouse, &[c, (c.0, c.1), (c.0 + 2.0, c.1), (c.0 + 2.0, c.1)], 0.15);
    let w = mark(&r);
    assert!(w.position.0 > was.position.0, "{:?}", w.position);
    // 3.5 units at once: a drag
    let was = w;
    send(&mut r, PointerKind::Mouse, &[c, (c.0 + 3.5, c.1), (c.0 + 3.5, c.1)], 0.01);
    assert!(mark(&r).position.0 > was.position.0, "{:?}", mark(&r).position);
}

#[test]
fn the_drags_start_takes_the_way_gone_and_the_time_held() {
    // across and down added; under 1 nothing, from 3 at once, between when held long enough
    assert!(!wm::drag_starts((0.0, 0.0), (0.5, 0.4), 10.0));
    assert!(wm::drag_starts((0.0, 0.0), (1.5, 1.5), 0.0));
    assert!(!wm::drag_starts((0.0, 0.0), (2.0, 0.0), 0.2));
    assert!(wm::drag_starts((0.0, 0.0), (2.0, 0.0), 0.26));
    assert!(!wm::drag_starts((0.0, 0.0), (1.0, 0.0), 0.49));
    assert!(wm::drag_starts((0.0, 0.0), (1.0, 0.0), 0.51));
}

pub(super) fn read(name: &str, bytes: &[u8]) -> Vec<[u8; 4]> {
    let (_, _, px) = crate::imports::any_picture_rgba(name, bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
    px.as_chunks::<4>().0.to_vec()
}

pub(super) fn near(a: [u8; 4], b: [u8; 4], by: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= by)
}

/// A little-endian TIFF `w` x `h` with `tags` (tag, kind 3 short, 4 long or 7 bytes, values) and its
/// strips laid after the directory, the strips' offsets and sizes filled in.
pub(super) fn tiff_of(w: u32, h: u32, mut tags: Vec<(u16, u16, Vec<u32>)>, strips: &[Vec<u8>]) -> Vec<u8> {
    tags.extend([(256, 4, vec![w]), (257, 4, vec![h])]);
    tags.push((279, 4, strips.iter().map(|p| p.len() as u32).collect()));
    tags.push((273, 4, vec![0; strips.len()]));
    tags.sort_by_key(|t| t.0);
    let bytes = |t: &(u16, u16, Vec<u32>)| -> Vec<u8> {
        t.2.iter()
            .flat_map(|v| match t.1 {
                3 => (*v as u16).to_le_bytes().to_vec(),
                7 => vec![*v as u8],
                _ => v.to_le_bytes().to_vec(),
            })
            .collect()
    };
    let mut at = 8 + 2 + 12 * tags.len() + 4;
    let mut kept = Vec::new();
    for t in &tags {
        let n = bytes(t).len();
        kept.push((n > 4).then_some(at));
        at += if n > 4 { n } else { 0 };
    }
    let mut starts = Vec::new();
    for p in strips {
        starts.push(at as u32);
        at += p.len();
    }
    if let Some(t) = tags.iter_mut().find(|t| t.0 == 273) {
        t.2 = starts;
    }
    let mut b = b"II".to_vec();
    b.extend(42u16.to_le_bytes());
    b.extend(8u32.to_le_bytes());
    b.extend((tags.len() as u16).to_le_bytes());
    for (t, k) in tags.iter().zip(&kept) {
        b.extend(t.0.to_le_bytes());
        b.extend(t.1.to_le_bytes());
        b.extend((t.2.len() as u32).to_le_bytes());
        let mut v = match k {
            Some(at) => (*at as u32).to_le_bytes().to_vec(),
            None => bytes(t),
        };
        v.resize(4, 0);
        b.extend(v);
    }
    b.extend(0u32.to_le_bytes());
    for (t, k) in tags.iter().zip(&kept) {
        if k.is_some() {
            b.extend(bytes(t));
        }
    }
    strips.iter().for_each(|p| b.extend(p));
    b
}

/// A JPEG of `w` x `h` RGB pixels, the best quality.
fn jpeg_of(w: u16, h: u16, rgb: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 100).encode(rgb, w, h, jpeg_encoder::ColorType::Rgb).unwrap();
    out
}

/// A JPEG split as a TIFF keeps it with shared tables: its quantisation and Huffman tables in a
/// stream of their own (start and end markers round them), the rest without them.
fn split_tables(jpg: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let (mut tables, mut rest) = (vec![0xFF, 0xD8], vec![0xFF, 0xD8]);
    let mut i = 2;
    while i + 4 <= jpg.len() {
        let marker = jpg[i + 1];
        if marker == 0xDA {
            rest.extend_from_slice(&jpg[i..]);
            break;
        }
        let len = u16::from_be_bytes([jpg[i + 2], jpg[i + 3]]) as usize;
        let seg = &jpg[i..i + 2 + len];
        if marker == 0xDB || marker == 0xC4 {
            tables.extend_from_slice(seg)
        } else {
            rest.extend_from_slice(seg)
        }
        i += 2 + len;
    }
    tables.extend([0xFF, 0xD9]);
    (tables, rest)
}

const RED: [u8; 4] = [220, 30, 30, 255];
const BLUE: [u8; 4] = [30, 30, 220, 255];

/// 16 x 8 pixels, the left half red and the right blue.
fn halves() -> Vec<u8> {
    (0..8).flat_map(|_| (0..16).flat_map(|x| if x < 8 { [220, 30, 30] } else { [30, 30, 220] })).collect()
}

/// The YCbCr (6) JPEG (7) TIFF tags for `rows` a strip, with more.
fn jpeg_tags(rows: u32, more: Vec<(u16, u16, Vec<u32>)>) -> Vec<(u16, u16, Vec<u32>)> {
    let mut t =
        vec![(258, 3, vec![8, 8, 8]), (259, 3, vec![7]), (262, 3, vec![6]), (277, 3, vec![3]), (278, 4, vec![rows])];
    t.extend(more);
    t
}

#[test]
fn jpeg_compressed_tiffs_are_read_in_strips() {
    // one strip: a whole JPEG
    let px = read("j.tif", &tiff_of(16, 8, jpeg_tags(8, vec![]), &[jpeg_of(16, 8, &halves())]));
    assert!(near(px[0], RED, 12) && near(px[15], BLUE, 12) && near(px[16 * 7 + 3], RED, 12), "{:?}", &px[..16]);
    // two strips of 8 rows, each its own JPEG: red above, blue below
    let (top, bottom): (Vec<u8>, Vec<u8>) = ([220u8, 30, 30].repeat(16 * 8), [30u8, 30, 220].repeat(16 * 8));
    let strips = [jpeg_of(16, 8, &top), jpeg_of(16, 8, &bottom)];
    let px = read("k.tif", &tiff_of(16, 16, jpeg_tags(8, vec![]), &strips));
    assert!(near(px[5], RED, 12) && near(px[16 * 15 + 5], BLUE, 12), "{:?} {:?}", px[5], px[16 * 15 + 5]);
}

#[test]
fn jpeg_compressed_tiffs_take_the_files_shared_tables() {
    let (tables, rest) = split_tables(&jpeg_of(16, 8, &halves()));
    let tags = jpeg_tags(8, vec![(347, 7, tables.iter().map(|b| u32::from(*b)).collect())]);
    let px = read("s.tif", &tiff_of(16, 8, tags, &[rest]));
    assert!(near(px[0], RED, 12) && near(px[15], BLUE, 12), "{:?}", &px[..16]);
}

/// A document of two layers (no paper): the lower all red, the upper blue on its left half.
fn two_layers(w: u32, h: u32) -> Document {
    let mut d = Document::new(w, h, 72);
    d.paper.present = false;
    let low = d.add_layer();
    let high = d.add_layer();
    for (id, left_only, c) in [(low, false, [255, 0, 0, 255]), (high, true, [0, 0, 255, 255])] {
        if let Some(l) = d.layer_mut(id) {
            for y in 0..h {
                for x in 0..if left_only { w / 2 } else { w } {
                    l.pixels.set_pixel(x, y, c);
                }
            }
        }
    }
    d
}

#[test]
fn psbs_open_with_their_layers() {
    // a new document's own empty layer, then the two drawn
    let d = two_layers(6, 4);
    let (doc, _) = crate::imports::read_psd("x.psb", &crate::files::psb_bytes(&d)).unwrap();
    let n = d.layers.len();
    assert_eq!(doc.layers.len(), n);
    let px = |i: usize, x: u32, y: u32| doc.layers[i].pixels.pixel(x, y);
    assert_eq!((px(n - 2, 5, 3), px(n - 1, 0, 0)), ([255, 0, 0, 255], [0, 0, 255, 255]));
    assert_eq!(px(n - 1, 5, 0)[3], 0);
}

fn be16(v: &[u16]) -> Vec<u8> {
    v.iter().flat_map(|s| s.to_be_bytes()).collect()
}

/// A PSD's start: its header (`version`, channels, size, `depth`, `mode`), no colour data, no
/// resources.
pub(super) fn psd_head(version: u16, nch: u16, (w, h): (u32, u32), depth: u16, mode: u16) -> Vec<u8> {
    let mut b = b"8BPS".to_vec();
    b.extend(version.to_be_bytes());
    b.extend([0; 6]);
    b.extend(nch.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.extend(w.to_be_bytes());
    b.extend(depth.to_be_bytes());
    b.extend(mode.to_be_bytes());
    b.extend(0u32.to_be_bytes());
    b.extend(0u32.to_be_bytes());
    b
}

/// A layers' info block: one 2 x 2 layer named "L" with the red, green, blue and alpha `channels`
/// (each its compression word and data).
fn one_layer(channels: &[Vec<u8>]) -> Vec<u8> {
    let mut info = 1u16.to_be_bytes().to_vec();
    for v in [0i32, 0, 2, 2] {
        info.extend(v.to_be_bytes());
    }
    info.extend(4u16.to_be_bytes());
    for (id, c) in [0i16, 1, 2, -1].iter().zip(channels) {
        info.extend(id.to_be_bytes());
        info.extend((c.len() as u32).to_be_bytes());
    }
    info.extend(b"8BIMnorm");
    info.extend([255, 0, 0, 0]);
    let extra = [0u32.to_be_bytes().to_vec(), 0u32.to_be_bytes().to_vec(), vec![1, b'L', 0, 0]].concat();
    info.extend((extra.len() as u32).to_be_bytes());
    info.extend(extra);
    channels.iter().for_each(|c| info.extend(c));
    info
}

/// A 2 x 2 RGB PSD (`depth` bits) with the layers' `info` either in its place or, empty there, in
/// a block of its own (`block`, "Lr16"); its flattened picture all black.
pub(super) fn psd_with(depth: u16, info: &[u8], block: Option<&[u8; 4]>) -> Vec<u8> {
    let mut section = Vec::new();
    match block {
        Some(key) => {
            section.extend([0u32.to_be_bytes(), 0u32.to_be_bytes()].concat());
            section.extend(b"8BIM");
            section.extend(key);
            section.extend((info.len() as u32).to_be_bytes());
            section.extend(info);
        }
        None => {
            section.extend((info.len() as u32).to_be_bytes());
            section.extend(info);
            section.extend(0u32.to_be_bytes());
        }
    }
    let mut b = psd_head(1, 3, (2, 2), depth, 3);
    b.extend((section.len() as u32).to_be_bytes());
    b.extend(section);
    b.extend(0u16.to_be_bytes());
    b.extend(vec![0; 3 * 4 * usize::from(depth / 8)]);
    b
}

/// The four pixels of the first layer of a PSD read.
pub(super) fn layer_pixels(name: &str, b: &[u8]) -> [[u8; 4]; 4] {
    let (doc, _) = crate::imports::read_psd(name, b).unwrap();
    assert_eq!(doc.layers.len(), 1, "{name}");
    let l = &doc.layers[0];
    [l.pixels.pixel(0, 0), l.pixels.pixel(1, 0), l.pixels.pixel(0, 1), l.pixels.pixel(1, 1)]
}

/// Red, green, blue and half grey, opaque.
pub(super) const FOUR: [[u8; 4]; 4] = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [128, 128, 128, 255]];

/// The four colours' red, green, blue and alpha planes, 8 bits.
pub(super) fn four_planes() -> [[u8; 4]; 4] {
    [0, 1, 2, 3].map(|c| FOUR.map(|p| p[c]))
}

#[test]
fn psd_layers_kept_in_a_block_of_their_own_open() {
    let channels: Vec<Vec<u8>> = four_planes().iter().map(|p| [vec![0, 0], p.to_vec()].concat()).collect();
    assert_eq!(layer_pixels("b.psd", &psd_with(8, &one_layer(&channels), Some(b"Lr16"))), FOUR);
}

#[test]
fn zipped_psd_layers_open() {
    let zipped = |p: &[u8; 4]| [vec![0, 2], miniz_oxide::deflate::compress_to_vec_zlib(p, 6)].concat();
    let channels: Vec<Vec<u8>> = four_planes().iter().map(zipped).collect();
    assert_eq!(layer_pixels("z.psd", &psd_with(8, &one_layer(&channels), None)), FOUR);
}

#[test]
fn sixteen_bit_psds_with_their_layers_zipped_by_rows_open() {
    // 16 bits a sample, in the 16-bit layers' block, each channel zipped with each row's differences
    let zipped = |p: &[u8; 4]| {
        let s = p.map(|v| if v == 128 { 32_768 } else { u16::from(v) * 257 });
        let rows = [s[0], s[1].wrapping_sub(s[0]), s[2], s[3].wrapping_sub(s[2])];
        [vec![0, 3], miniz_oxide::deflate::compress_to_vec_zlib(&be16(&rows), 6)].concat()
    };
    let channels: Vec<Vec<u8>> = four_planes().iter().map(zipped).collect();
    assert_eq!(layer_pixels("s.psd", &psd_with(16, &one_layer(&channels), Some(b"Lr16"))), FOUR);
}

#[test]
fn sixteen_bit_psd_pictures_open() {
    // grey, 2 x 1, no layers, raw: white then black
    let mut b = psd_head(1, 1, (2, 1), 16, 1);
    b.extend(0u32.to_be_bytes());
    b.extend(0u16.to_be_bytes());
    b.extend(be16(&[65_535, 0]));
    let got = crate::imports::document_picture_rgba("g.psd", &b).unwrap().unwrap();
    assert_eq!(got.2, [255, 255, 255, 255, 0, 0, 0, 255]);
}

#[test]
fn cmyk_psds_open_as_rgb() {
    // 2 x 1, no layers, raw: no cyan, full magenta and yellow, no black = red; no ink with half
    // the white left by black = a mid grey (each ink kept as the white it leaves)
    let mut b = psd_head(1, 4, (2, 1), 8, 4);
    b.extend(0u32.to_be_bytes());
    b.extend(0u16.to_be_bytes());
    b.extend([255, 255, 0, 255, 0, 255, 255, 128]);
    let (doc, _) = crate::imports::read_psd("c.psd", &b).unwrap();
    let l = &doc.layers[0];
    assert_eq!([l.pixels.pixel(0, 0), l.pixels.pixel(1, 0)], [[255, 0, 0, 255], [128, 128, 128, 255]]);
    // still a document, not a picture, for the pictures-only pickers
    assert!(crate::imports::any_picture_rgba("c.psd", &b).is_err());
}
