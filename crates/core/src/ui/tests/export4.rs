//! Which part of the watermark's frame a press takes (the knob, a handle's grip for a mouse and a
//! finger, the sides, the band just outside that turns), its move by whole output pixels, and the
//! pictures Color Match and the readers take, driven as the apps drive them.

use super::*;
use crate::ui::export_watermark as wm;

const OUT: (u32, u32) = (1600, 1200);

/// An export's settings open with the watermark page over them, a 160 x 120 picture laid at
/// `scale` percent.
fn page(scale: f32) -> Rig {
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
        x.options.watermark.scale = (scale, scale);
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

/// A drag by a finger (one pointer, as the tablet hands it).
fn finger_drag(r: &mut Rig, from: (f32, f32), to: (f32, f32)) {
    let send = |r: &mut Rig, phase: Phase, (x, y): (f32, f32)| {
        r.clock += 0.01;
        let ev = PointerEvent::new(7, phase, PointerKind::Touch, x, y, 1.0, 0.0, r.clock);
        r.ui.pointer(&mut r.e, &mut r.t, &ev);
    };
    send(r, Phase::Down, from);
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        send(r, Phase::Move, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    send(r, Phase::Up, to);
}

/// `p` turned by `deg` degrees round `c`.
fn turned(p: (f32, f32), c: (f32, f32), deg: f32) -> (f32, f32) {
    let (s, co) = deg.to_radians().sin_cos();
    let (dx, dy) = (p.0 - c.0, p.1 - c.1);
    (c.0 + dx * co - dy * s, c.1 + dx * s + dy * co)
}

fn middle(f: &[(f32, f32); 4]) -> (f32, f32) {
    ((f[0].0 + f[2].0) / 2.0, (f[0].1 + f[2].1) / 2.0)
}

#[test]
fn a_press_just_outside_the_watermarks_frame_turns_it_and_one_farther_out_does_nothing() {
    let mut r = page(100.0);
    let (_, f) = frame(&mut r);
    let c = middle(&f);
    // 15 units right of the right side, 3 down from the top: off every handle's grip, in the band
    let near = (f[1].0 + 15.0, f[1].1 + 3.0);
    r.drag(near, turned(near, c, 30.0));
    let w = mark(&r);
    assert!((w.rotation - 30.0).abs() < 0.5, "{}", w.rotation);
    // 30 units out, past the band: nothing moves or turns
    let (_, f) = frame(&mut r);
    let c = middle(&f);
    let (mx, my) = wm::handle_at(&f, wm::SIDE + 1);
    let out =
        (mx + (mx - c.0) / (mx - c.0).hypot(my - c.1) * 30.0, my + (my - c.1) / (mx - c.0).hypot(my - c.1) * 30.0);
    r.drag(out, turned(out, c, 40.0));
    let after = mark(&r);
    assert_eq!((after.rotation, after.position, after.scale), (w.rotation, w.position, w.scale));
}

#[test]
fn a_press_on_the_watermarks_side_moves_it() {
    let mut r = page(400.0);
    let (_, f) = frame(&mut r);
    let was = mark(&r);
    // 3 units above the top side, a quarter of the way along it: no handle there
    let at = (f[0].0 + (f[1].0 - f[0].0) / 4.0, f[0].1 - 3.0);
    assert_eq!(wm::hit(&was, frame(&mut r).0, OUT, at, false), Some(wm::MOVE));
    r.drag(at, (at.0 + 10.0, at.1));
    let w = mark(&r);
    assert!(w.position.0 > was.position.0 && w.position.1 == was.position.1, "{:?}", w.position);
    assert_eq!((w.rotation, w.scale), (was.rotation, was.scale));
}

#[test]
fn a_fingers_grip_reaches_further_past_a_handle_than_a_mouses() {
    let mut r = page(400.0);
    let (pic, f) = frame(&mut r);
    let br = f[2];
    let at = (br.0 + 20.0, br.1 + 20.0);
    let was = mark(&r);
    // a mouse 20 units out both ways from the corner: past its grip and the band, nothing
    assert_eq!(wm::hit(&was, pic, OUT, at, false), None);
    r.drag(at, (at.0 + 10.0, at.1));
    assert_eq!(mark(&r).scale, was.scale);
    // a finger there takes the corner and scales it
    assert_eq!(wm::hit(&was, pic, OUT, at, true), Some(wm::CORNER + 2));
    finger_drag(&mut r, at, (at.0 + 10.0, at.1));
    let w = mark(&r);
    assert!(w.scale.0 > was.scale.0 + 1.0 && w.rotation == was.rotation, "{:?}", w.scale);
}

#[test]
fn the_knob_takes_a_press_past_the_turning_band() {
    let mut r = page(100.0);
    let (pic, f) = frame(&mut r);
    let c = middle(&f);
    let (kx, ky) = wm::knob(&f);
    // 7 units past the knob, away from the frame: 37 units off its top side, on the knob's grip
    let at = (kx, ky - 7.0);
    assert_eq!(wm::hit(&mark(&r), pic, OUT, at, false), Some(wm::TURN));
    r.drag(at, turned(at, c, 20.0));
    assert!((mark(&r).rotation - 20.0).abs() < 0.5, "{}", mark(&r).rotation);
}

#[test]
fn the_watermark_moves_by_whole_output_pixels() {
    let mut r = page(100.0);
    let (pic, f) = frame(&mut r);
    let k = pic.w / OUT.0 as f32;
    let was = mark(&r);
    let c = middle(&f);
    let (dx, dy) = (7.3, 2.2);
    r.drag(c, (c.0 + dx, c.1 + dy));
    let w = mark(&r);
    let moved = ((w.position.0 - was.position.0) * OUT.0 as f32, (w.position.1 - was.position.1) * OUT.1 as f32);
    // the pointer's place and the press's each rounded to an output pixel
    let px = |x: f32, o: f32| (x - o) / k;
    let want =
        (px(c.0 + dx, pic.x).round() - px(c.0, pic.x).round(), px(c.1 + dy, pic.y).round() - px(c.1, pic.y).round());
    assert!((moved.0 - want.0).abs() < 0.02 && (moved.1 - want.1).abs() < 0.02, "{moved:?} {want:?}");
    assert!((moved.0 - moved.0.round()).abs() < 0.02 && (moved.1 - moved.1.round()).abs() < 0.02, "{moved:?}");
}

/// A large-document file (PSB) `w` x `h` all `rgb`: no layers, its flattened picture raw.
fn psb_of(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut b = b"8BPS".to_vec();
    b.extend(2u16.to_be_bytes());
    b.extend([0; 6]);
    b.extend(3u16.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.extend(w.to_be_bytes());
    b.extend(8u16.to_be_bytes());
    b.extend(3u16.to_be_bytes());
    // no colour mode data, no image resources, an empty layers' section (8-byte length)
    b.extend(0u32.to_be_bytes());
    b.extend(0u32.to_be_bytes());
    b.extend(0u64.to_be_bytes());
    // the flattened picture: PackBits rows, their sizes in 4 bytes, plane by plane
    b.extend(1u16.to_be_bytes());
    let row = |v: u8| vec![(1 - w as i16) as u8, v];
    for _ in 0..3 * h {
        b.extend((row(0).len() as u32).to_be_bytes());
    }
    for c in rgb {
        for _ in 0..h {
            b.extend(row(c));
        }
    }
    b
}

#[test]
fn color_match_takes_clip_psd_and_psb_documents_flattened() {
    use crate::ui::adjust::AdjustKind;
    let mut r = Rig::new(LayoutKind::Desktop);
    let mut d = Document::new(64, 48, 72);
    d.paper.present = false;
    let id = d.add_layer();
    if let Some(l) = d.layer_mut(id) {
        for y in 0..48 {
            for x in 0..64 {
                l.pixels.set_pixel(x, y, [0, 200, 0, 255]);
            }
        }
    }
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::ColorMatch));
    r.click(Hit::Act(Action::MatchAdd));
    assert!(r.ui.take_requests().contains(&UiRequest::OpenMatchPicture));
    let before = r.ui.match_pictures.len();
    let files = [
        ("a.clip", crate::clip::write(&d, id)),
        ("b.psd", crate::files::psd_bytes(&d)),
        ("c.psb", psb_of(64, 48, [0, 200, 0])),
    ];
    for (name, bytes) in files {
        assert!(r.ui.add_match_picture(&mut r.e, name, &bytes), "{name}");
        let p = r.ui.match_pictures.last().expect("a picture");
        assert!(p.rgb.iter().all(|c| c[0] < 30 && c[1] > 170 && c[2] < 30), "{name}: {:?}", p.rgb.first());
    }
    assert_eq!(r.ui.match_pictures.len(), before + 3);
    // the watermark's and the Sub View's picker stays pictures only
    assert!(crate::imports::any_picture_rgba("b.psd", &crate::files::psd_bytes(&d)).is_err());
}

/// A BMP: the file header, then `head` (its info header, the table after it) and `data`.
fn bmp_file(head: &[u8], data: &[u8]) -> Vec<u8> {
    let mut b = b"BM".to_vec();
    b.extend(((14 + head.len() + data.len()) as u32).to_le_bytes());
    b.extend([0; 4]);
    b.extend(((14 + head.len()) as u32).to_le_bytes());
    b.extend(head);
    b.extend(data);
    b
}

/// A 40-byte BMP header `w` x `h` (`bits`, `compression`) and its colour table.
fn bmp_head(w: i32, h: i32, bits: u16, compression: u32, table: &[[u8; 3]]) -> Vec<u8> {
    let mut b = 40u32.to_le_bytes().to_vec();
    b.extend(w.to_le_bytes());
    b.extend(h.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(bits.to_le_bytes());
    b.extend(compression.to_le_bytes());
    b.extend([0; 12]);
    b.extend((table.len() as u32).to_le_bytes());
    b.extend([0; 4]);
    for [r, g, bl] in table {
        b.extend([*bl, *g, *r, 0]);
    }
    b
}

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0; 4];

fn read(name: &str, bytes: &[u8]) -> Vec<[u8; 4]> {
    let (_, _, px) = crate::imports::any_picture_rgba(name, bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
    px.as_chunks::<4>().0.to_vec()
}

#[test]
fn bmps_run_length_or_with_the_old_12_byte_header_are_read() {
    let table = [[0, 0, 0], [255, 0, 0], [0, 0, 255]];
    // 8 bits run-length, 4 x 2: the bottom row three of 1 and one of 2; the top row 2, 1, 2 as
    // they are (padded), then the end: its last pixel never reached, clear
    let runs = [3, 1, 1, 2, 0, 0, 0, 3, 2, 1, 2, 0, 0, 1];
    let px = read("a.bmp", &bmp_file(&bmp_head(4, 2, 8, 1, &table), &runs));
    assert_eq!(px, [BLUE, RED, BLUE, CLEAR, RED, RED, RED, BLUE]);
    // 4 bits run-length: two numbers a byte, a jump over the first pixel of a second row
    let runs = [3, 0x12, 0, 0, 0, 2, 1, 0, 2, 0x22, 0, 1];
    let px = read("b.bmp", &bmp_file(&bmp_head(3, 2, 4, 2, &table), &runs));
    assert_eq!(px, [CLEAR, BLUE, BLUE, RED, BLUE, RED]);
    // the old 12-byte header: 16-bit sizes, the table's colours in three bytes, 24 bits too
    let mut head = 12u32.to_le_bytes().to_vec();
    head.extend(2u16.to_le_bytes());
    head.extend(1u16.to_le_bytes());
    head.extend(1u16.to_le_bytes());
    head.extend(8u16.to_le_bytes());
    for [r, g, bl] in table {
        head.extend([bl, g, r]);
    }
    head.extend(std::iter::repeat_n(0, 3 * 253));
    assert_eq!(read("c.bmp", &bmp_file(&head, &[2, 1, 0, 0])), [BLUE, RED]);
    let mut head = 12u32.to_le_bytes().to_vec();
    head.extend([2, 0, 1, 0, 1, 0, 24, 0]);
    assert_eq!(read("d.bmp", &bmp_file(&head, &[255, 0, 0, 0, 0, 255, 0, 0])), [BLUE, RED]);
}

/// A little-endian TIFF `w` x `h` with `tags` (tag, 3 short or 4 long, values) and its pieces laid
/// after the directory, the offsets and sizes tags (strips', or tiles' when `tiles`) filled in.
fn tiff_of(w: u32, h: u32, mut tags: Vec<(u16, u16, Vec<u32>)>, pieces: &[Vec<u8>], tiles: bool) -> Vec<u8> {
    let (offsets, sizes) = if tiles { (324, 325) } else { (273, 279) };
    tags.extend([(256, 4, vec![w]), (257, 4, vec![h])]);
    tags.push((sizes, 4, pieces.iter().map(|p| p.len() as u32).collect()));
    tags.push((offsets, 4, vec![0; pieces.len()]));
    tags.sort_by_key(|t| t.0);
    let bytes = |t: &(u16, u16, Vec<u32>)| -> Vec<u8> {
        t.2.iter()
            .flat_map(|v| if t.1 == 3 { (*v as u16).to_le_bytes().to_vec() } else { v.to_le_bytes().to_vec() })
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
    for p in pieces {
        starts.push(at as u32);
        at += p.len();
    }
    if let Some(t) = tags.iter_mut().find(|t| t.0 == offsets) {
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
    pieces.iter().for_each(|p| b.extend(p));
    b
}

#[test]
fn tiffs_in_tiles_separate_planes_cmyk_or_16_bit_colour_maps_are_read() {
    // 5 x 3 RGB in 4 x 2 tiles: two across, two down, the edges padded
    let colour = |x: u32, y: u32| [x as u8 * 40, y as u8 * 80, 7];
    let mut tiles = Vec::new();
    for ty in 0..2 {
        for tx in 0..2 {
            let mut t = Vec::new();
            for y in 0..2 {
                for x in 0..4 {
                    let (px, py) = (tx * 4 + x, ty * 2 + y);
                    t.extend(if px < 5 && py < 3 { colour(px, py) } else { [99; 3] });
                }
            }
            tiles.push(t);
        }
    }
    let tags =
        vec![(258, 3, vec![8, 8, 8]), (262, 3, vec![2]), (277, 3, vec![3]), (322, 4, vec![4]), (323, 4, vec![2])];
    let px = read("t.tif", &tiff_of(5, 3, tags, &tiles, true));
    let want: Vec<[u8; 4]> =
        (0..3).flat_map(|y| (0..5).map(move |x| colour(x, y))).map(|[r, g, b]| [r, g, b, 255]).collect();
    assert_eq!(px, want);
    // 2 x 2 RGB in separate planes: red's, green's and blue's strips
    let planes = vec![vec![255, 0, 0, 10], vec![0, 255, 0, 20], vec![0, 0, 255, 30]];
    let tags =
        vec![(258, 3, vec![8, 8, 8]), (262, 3, vec![2]), (277, 3, vec![3]), (278, 4, vec![2]), (284, 3, vec![2])];
    let px = read("p.tif", &tiff_of(2, 2, tags, &planes, false));
    assert_eq!(px, [RED, [0, 255, 0, 255], BLUE, [10, 20, 30, 255]]);
    // CMYK: no ink white, magenta and yellow red, full black black, half black a mid grey
    let inks = vec![vec![0, 0, 0, 0, 0, 255, 255, 0, 0, 0, 0, 255, 0, 0, 0, 128]];
    let tags = vec![(258, 3, vec![8; 4]), (262, 3, vec![5]), (277, 3, vec![4])];
    let px = read("c.tif", &tiff_of(4, 1, tags, &inks, false));
    assert_eq!(px, [[255; 4], RED, [0, 0, 0, 255], [127, 127, 127, 255]]);
    // 16-bit numbers through a colour map of 3 x 65536
    let mut map = vec![0u32; 3 * 65_536];
    (map[300], map[65_536 + 300], map[2 * 65_536 + 300]) = (0xFFFF, 0x8000, 0);
    let tags = vec![(258, 3, vec![16]), (262, 3, vec![3]), (277, 3, vec![1]), (320, 3, map)];
    let px = read("m.tif", &tiff_of(1, 1, tags, &[300u16.to_le_bytes().to_vec()], false));
    assert_eq!(px, [[255, 128, 0, 255]]);
}
