//! csp-export-6: YCbCr, Lab and CMYK-JPEG TIFFs; 32-bit, masked, indexed, Lab, duotone and
//! multichannel PSDs; the Sub View's documents.

use super::export5::{FOUR, four_planes, layer_pixels, near, psd_head, psd_with, read, tiff_of};
use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// The tags of an uncompressed YCbCr TIFF, its chroma shared by `sub` blocks.
fn ycc_tags(rows: u32, sub: (u32, u32)) -> Vec<(u16, u16, Vec<u32>)> {
    vec![
        (258, 3, vec![8, 8, 8]),
        (259, 3, vec![1]),
        (262, 3, vec![6]),
        (277, 3, vec![3]),
        (278, 4, vec![rows]),
        (530, 3, vec![sub.0, sub.1]),
    ]
}

#[test]
fn ycbcr_tiffs_outside_jpeg_open_with_their_chroma_shared_by_blocks() {
    // red as Y 76, Cb 85, Cr 255; blue as Y 29, Cb 255, Cr 107 (the usual weights)
    // 4 x 2 in blocks of 2 x 2: each block its four lumas, then its chromas
    let strip = vec![76, 76, 76, 76, 85, 255, 29, 29, 29, 29, 255, 107];
    let px = read("y.tif", &tiff_of(4, 2, ycc_tags(2, (2, 2)), &[strip]));
    assert!(near(px[0], RED, 3) && near(px[5], RED, 3), "{px:?}");
    assert!(near(px[2], BLUE, 3) && near(px[7], BLUE, 3), "{px:?}");
    // blocks of 2 x 1, a strip of one row
    let strip = vec![76, 76, 85, 255, 29, 29, 255, 107];
    let px = read("y2.tif", &tiff_of(4, 1, ycc_tags(1, (2, 1)), &[strip]));
    assert!(near(px[1], RED, 3) && near(px[3], BLUE, 3), "{px:?}");
    // no sharing: three samples a pixel
    let strip = vec![76, 85, 255, 29, 255, 107];
    let px = read("y3.tif", &tiff_of(2, 1, ycc_tags(1, (1, 1)), &[strip]));
    assert!(near(px[0], RED, 3) && near(px[1], BLUE, 3), "{px:?}");
}

#[test]
fn lab_tiffs_open() {
    // lightness 0..255 for 0..100, a* and b* signed: white, black, red
    let tags =
        vec![(258, 3, vec![8, 8, 8]), (259, 3, vec![1]), (262, 3, vec![8]), (277, 3, vec![3]), (278, 4, vec![1])];
    let px = read("l.tif", &tiff_of(3, 1, tags, &[vec![255, 0, 0, 0, 0, 0, 136, 80, 67]]));
    assert!(near(px[0], [255, 255, 255, 255], 1) && near(px[1], [0, 0, 0, 255], 1), "{px:?}");
    assert!(near(px[2], RED, 6), "{px:?}");
}

/// An 8 x 8 CMYK JPEG of `inks` (each pixel's cyan, magenta, yellow and black): as the encoder
/// writes it (an Adobe marker, each ink turned over), or as a TIFF keeps it (no marker, the inks as
/// they are).
fn cmyk_jpeg(inks: [u8; 4], adobe: bool) -> Vec<u8> {
    let px: Vec<u8> = (0..64).flat_map(|_| if adobe { inks } else { inks.map(|v| 255 - v) }).collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 100).encode(&px, 8, 8, jpeg_encoder::ColorType::Cmyk).unwrap();
    if adobe {
        return out;
    }
    // the Adobe marker taken out
    let at = out.windows(7).position(|w| w[0] == 0xFF && w[1] == 0xEE && &w[4..7] == b"Ado").unwrap();
    let len = u16::from_be_bytes([out[at + 2], out[at + 3]]) as usize;
    out.drain(at..at + 2 + len);
    out
}

#[test]
fn cmyk_jpeg_tiffs_open() {
    let tags =
        || vec![(258, 3, vec![8, 8, 8, 8]), (259, 3, vec![7]), (262, 3, vec![5]), (277, 3, vec![4]), (278, 4, vec![8])];
    // no cyan, full magenta and yellow: red; the same with half black: a dark red
    for adobe in [false, true] {
        let px = read("c.tif", &tiff_of(8, 8, tags(), &[cmyk_jpeg([0, 255, 255, 0], adobe)]));
        assert!(near(px[9], RED, 8), "{adobe}: {:?}", px[9]);
        let px = read("d.tif", &tiff_of(8, 8, tags(), &[cmyk_jpeg([0, 255, 255, 128], adobe)]));
        assert!(near(px[9], [127, 0, 0, 255], 8), "{adobe}: {:?}", px[9]);
    }
}

/// A 32-bit plane of `v` floats zipped with each row's bytes as differences (each float's four
/// bytes a row's quarter apart), `w` a row.
fn zip32(v: &[f32], w: usize) -> Vec<u8> {
    let mut all = Vec::new();
    for row in v.chunks(w) {
        let be: Vec<[u8; 4]> = row.iter().map(|f| f.to_be_bytes()).collect();
        let shuffled: Vec<u8> = (0..4).flat_map(|k| be.iter().map(move |b| b[k])).collect();
        let mut before = 0u8;
        all.extend(shuffled.iter().map(|b| {
            let d = b.wrapping_sub(before);
            before = *b;
            d
        }));
    }
    [vec![0, 3], miniz_oxide::deflate::compress_to_vec_zlib(&all, 6)].concat()
}

/// The linear light whose sRGB is `v` (0..255).
fn linear(v: u8) -> f32 {
    let c = f32::from(v) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

#[test]
fn thirty_two_bit_psds_open_with_their_layers() {
    // the flattened picture: grey, raw floats, linear light made sRGB
    let mut b = psd_head(1, 1, (2, 1), 32, 1);
    b.extend(0u32.to_be_bytes());
    b.extend(0u16.to_be_bytes());
    b.extend([1.0f32, 0.5].iter().flat_map(|f| f.to_be_bytes()));
    let got = crate::imports::document_picture_rgba("g.psd", &b).unwrap().unwrap();
    assert_eq!(got.2, [255, 255, 255, 255, 188, 188, 188, 255]);
    // a layer in the 32-bit block, its channels zipped by rows (the alpha as it is)
    let channels: Vec<Vec<u8>> = four_planes()
        .iter()
        .enumerate()
        .map(|(c, p)| zip32(&p.map(|v| if c == 3 { f32::from(v) / 255.0 } else { linear(v) }), 2))
        .collect();
    assert_eq!(layer_pixels("f.psd", &psd_with(32, &one_layer(&channels, None), Some(b"Lr32"))), FOUR);
}

/// A layers' info block: one 2 x 2 layer "L" with red, green, blue and alpha `channels` (each its
/// compression word and data), and a mask (`rect` top, left, bottom, right; its colour outside it;
/// its flags; its channel) when given.
fn one_layer(channels: &[Vec<u8>], mask: Option<([i32; 4], u8, u8, Vec<u8>)>) -> Vec<u8> {
    let mut info = 1u16.to_be_bytes().to_vec();
    for v in [0i32, 0, 2, 2] {
        info.extend(v.to_be_bytes());
    }
    let mut ids: Vec<(i16, &Vec<u8>)> = [0i16, 1, 2, -1].into_iter().zip(channels).collect();
    if let Some((_, _, _, data)) = &mask {
        ids.push((-2, data));
    }
    info.extend((ids.len() as u16).to_be_bytes());
    for (id, c) in &ids {
        info.extend(id.to_be_bytes());
        info.extend((c.len() as u32).to_be_bytes());
    }
    info.extend(b"8BIMnorm");
    info.extend([255, 0, 0, 0]);
    let mut m = Vec::new();
    if let Some((rect, outside, flags, _)) = &mask {
        rect.iter().for_each(|v| m.extend(v.to_be_bytes()));
        m.extend([*outside, *flags, 0, 0]);
    }
    let extra = [(m.len() as u32).to_be_bytes().to_vec(), m, 0u32.to_be_bytes().to_vec(), vec![1, b'L', 0, 0]].concat();
    info.extend((extra.len() as u32).to_be_bytes());
    info.extend(extra);
    ids.iter().for_each(|(_, c)| info.extend(*c));
    info
}

#[test]
fn psd_layer_masks_open_as_the_layers_masks() {
    let channels: Vec<Vec<u8>> = four_planes().iter().map(|p| [vec![0, 0], p.to_vec()].concat()).collect();
    // a 1 x 1 mask at (1, 0) hiding it, showing everything else
    let mask = |flags: u8| Some(([0, 1, 1, 2], 255, flags, vec![0, 0, 0]));
    let (doc, _) = crate::imports::read_psd("m.psd", &psd_with(8, &one_layer(&channels, mask(0)), None)).unwrap();
    let m = doc.layers[0].mask.as_ref().expect("a mask");
    assert!(m.enabled);
    assert_eq!([m.hidden.pixel(1, 0)[3], m.hidden.pixel(0, 0)[3], m.hidden.pixel(1, 1)[3]], [255, 0, 0]);
    // its flags' second bit: off
    let (doc, _) = crate::imports::read_psd("n.psd", &psd_with(8, &one_layer(&channels, mask(2)), None)).unwrap();
    assert!(!doc.layers[0].mask.as_ref().expect("a mask").enabled);
    // none without
    let (doc, _) = crate::imports::read_psd("o.psd", &psd_with(8, &one_layer(&channels, None), None)).unwrap();
    assert!(doc.layers[0].mask.is_none());
}

/// A 2 x 1 PSD with no layers: its header (`mode`, `nch` channels, 8 bits), colour data `table`,
/// resources `res` and the flattened picture's raw `samples`.
fn flat_psd(mode: u16, nch: u16, table: &[u8], res: &[u8], samples: &[u8]) -> Vec<u8> {
    let mut b = psd_head(1, nch, (2, 1), 8, mode);
    b.truncate(b.len() - 8);
    b.extend((table.len() as u32).to_be_bytes());
    b.extend(table);
    b.extend((res.len() as u32).to_be_bytes());
    b.extend(res);
    b.extend(0u32.to_be_bytes());
    b.extend(0u16.to_be_bytes());
    b.extend(samples);
    b
}

fn flat(name: &str, b: &[u8]) -> Vec<u8> {
    crate::imports::document_picture_rgba(name, b).unwrap().unwrap().2
}

#[test]
fn indexed_lab_duotone_and_multichannel_psds_open() {
    // indexed: 256 reds, greens, blues; index 1 shown clear (its resource 1047)
    let mut table = vec![0u8; 768];
    table[0] = 255;
    table[512 + 1] = 255;
    let mut res = b"8BIM".to_vec();
    res.extend(1047u16.to_be_bytes());
    res.extend([0, 0]);
    res.extend(2u32.to_be_bytes());
    res.extend(1u16.to_be_bytes());
    assert_eq!(flat("i.psd", &flat_psd(2, 1, &table, &res, &[0, 1])), [255, 0, 0, 255, 0, 0, 0, 0]);
    assert_eq!(flat("j.psd", &flat_psd(2, 1, &table, &[], &[0, 1])), [255, 0, 0, 255, 0, 0, 255, 255]);
    // Lab: lightness 0..255, a and b about 128: white, red
    let px = flat("l.psd", &flat_psd(9, 3, &[], &[], &[255, 136, 128, 208, 128, 195]));
    assert!(near([px[0], px[1], px[2], px[3]], [255, 255, 255, 255], 1), "{px:?}");
    assert!(near([px[4], px[5], px[6], px[7]], RED, 6), "{px:?}");
    // duotone: grey
    assert_eq!(flat("d.psd", &flat_psd(8, 1, &[], &[], &[200, 40])), [200, 200, 200, 255, 40, 40, 40, 255]);
    // multichannel: the inks as CMYK's (each the white it leaves), one alone grey
    assert_eq!(flat("m.psd", &flat_psd(7, 3, &[], &[], &[255, 0, 0, 255, 0, 255])), [255, 0, 0, 255, 0, 255, 255, 255]);
    assert_eq!(flat("n.psd", &flat_psd(7, 1, &[], &[], &[90, 10])), [90, 90, 90, 255, 10, 10, 10, 255]);
}

#[test]
fn the_sub_view_takes_documents_as_their_flattened_pictures() {
    let mut d = Document::new(4, 2, 72);
    d.paper.present = false;
    let id = d.add_layer();
    if let Some(l) = d.layer_mut(id) {
        l.pixels.set_pixel(3, 1, [0, 0, 255, 255]);
    }
    for (name, bytes) in [("d.psd", crate::files::psd_bytes(&d)), ("d.clip", crate::clip::write(&d, id))] {
        let p = crate::subview::Picture::read(name, bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!((p.width, p.height), (4, 2), "{name}");
        assert_eq!(p.rgba[(4 + 3) * 4..(4 + 3) * 4 + 4], BLUE, "{name}");
        // kept as a picture
        assert!(p.bytes.starts_with(b"\x89PNG"), "{name}");
    }
    // Import asks for a picture or a document
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::SubView);
    r.click(Hit::Act(Action::SubImport));
    assert!(r.ui.take_requests().contains(&UiRequest::OpenMatchPicture));
}

#[test]
fn each_formats_own_rows_sit_in_its_group_under_the_preview() {
    use crate::ui::dialog::{EXPORT_BACKGROUND, EXPORT_PREVIEW};
    for (kind, group, row) in [
        (FileKind::Jpeg, "JPEG settings", Hit::Field(FieldId::Adjust(0))),
        (FileKind::Webp, "WebP Settings", Hit::Field(FieldId::Adjust(0))),
        (FileKind::Psd, "Photoshop file settings", Hit::Toggle(ToggleId::Export(EXPORT_BACKGROUND))),
    ] {
        let mut r = Rig::new(LayoutKind::Desktop);
        r.ui.act(&mut r.e, &mut r.t, Action::Export(kind));
        r.ui.take_requests();
        r.ui.export_chosen(&r.e, "p", "/x/p", kind);
        if kind == FileKind::Webp {
            // its quality live with the smaller file
            r.click(Hit::Toggle(ToggleId::Export(crate::ui::dialog::EXPORT_WEBP_SIZE)));
        }
        let f = r.frame();
        // a text's middle line (a header's rule runs there)
        let y_of = |label: &str| {
            f.shapes
                .iter()
                .find_map(|s| match s {
                    Shape::Text { text, y, h, .. } if text == label => Some(*y + *h / 2.0),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{kind:?}: {label}"))
        };
        let (top, next) = (y_of(group), y_of("Output image"));
        let field = r.rect(row);
        let preview = r.rect(Hit::Toggle(ToggleId::Export(EXPORT_PREVIEW)));
        assert!(
            field.y > top && field.bottom() < next && field.y >= preview.bottom(),
            "{kind:?}: {field:?} between {top} and {next}"
        );
        if kind == FileKind::Jpeg {
            // the group as tall as the sheet's (88 px at 1.49 px a unit)
            assert!((next - top - 59.0).abs() < 0.5, "the JPEG group {}", next - top);
        }
        if kind != FileKind::Psd {
            let label = y_of("Quality:");
            assert!(label > top && label < next, "{kind:?}: the label at {label}");
        }
        if kind == FileKind::Jpeg {
            // its popup slider's arrow beside the field
            let arrow = f.shapes.iter().any(|s| {
                matches!(s, Shape::Glyph { x, y, icon: crate::ui::icons::Icon::ChevronRight, .. }
                    if *x > field.right() && *y >= field.y && *y < field.bottom())
            });
            assert!(arrow, "the quality's arrow");
        }
    }
}
