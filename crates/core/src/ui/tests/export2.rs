//! The export's watermark page (its preview and handles, the question with no picture), the
//! noise pattern, Advanced color settings and the preview's quality popup slider, driven as the
//! apps drive them.

use super::*;
use crate::ui::export_colour as ec;
use crate::ui::export_watermark as wm;

/// An export of `kind` chosen and its settings open.
fn settings(r: &mut Rig, kind: FileKind) {
    r.ui.act(&mut r.e, &mut r.t, Action::Export(kind));
    r.ui.take_requests();
    r.ui.export_chosen(&r.e, "p", "/x/p", kind);
    assert!(matches!(&r.ui.dialog, Some(Dialog::ExportSettings(x)) if x.kind == kind));
}

fn export_settings(r: &Rig) -> dialog::ExportSettings {
    match &r.ui.dialog {
        Some(Dialog::ExportSettings(x)) => (**x).clone(),
        other => panic!("no export settings: {other:?}"),
    }
}

fn press(r: &mut Rig, k: u8) {
    r.click(Hit::Toggle(ToggleId::Export(k)));
}

/// A `w` x `h` PNG of one colour.
fn png(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
    let mut d = Document::new(w, h, 72);
    d.paper.present = false;
    let id = d.add_layer();
    if let Some(l) = d.layer_mut(id) {
        for y in 0..h {
            for x in 0..w {
                l.pixels.set_pixel(x, y, rgba);
            }
        }
    }
    crate::files::png_bytes(&d).unwrap()
}

fn mid(r: R) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

#[test]
fn the_watermark_page_previews_it_and_its_handles_move_scale_and_turn_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    settings(&mut r, FileKind::Png);
    press(&mut r, wm::ON);
    press(&mut r, wm::OPEN);
    // a picture smaller than the output lies in the middle as it is
    r.click(Hit::Act(Action::WatermarkPicture));
    assert!(r.ui.picture_is_for(crate::ui::importing::PictureFor::Watermark));
    assert!(r.ui.watermark_picture("mark.png", &png(160, 120, [255, 0, 0, 255])));
    let w = export_settings(&r).options.watermark;
    assert_eq!((w.scale, w.position, w.rotation), ((100.0, 100.0), (0.5, 0.5), 0.0));
    // the preview: the output fitted in its view, the watermark red in its middle
    let view = r.rect(Hit::Slider(SliderId::Watermark(wm::TURN)));
    let pic = wm::picture_rect(view, (1600, 1200));
    let k = pic.w / 1600.0;
    let img = r.ui.images.get(super::images::WATERMARK_PREVIEW, &r.e).expect("made");
    let at = |x: u32, y: u32| {
        let i = ((y * img.width + x) * 4) as usize;
        [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]]
    };
    assert_eq!(at(img.width / 2, img.height / 2), [255, 0, 0]);
    assert_eq!(at(2, 2), [255, 255, 255]);
    // dragged inside its frame: moved as far in the output as the pointer went in the preview
    let inside = mid(r.rect(Hit::Slider(SliderId::Watermark(wm::MOVE))));
    r.drag(inside, (inside.0 + 30.0, inside.1 - 15.0));
    let w = export_settings(&r).options.watermark;
    assert!((w.position.0 - (0.5 + 30.0 / k / 1600.0)).abs() < 1e-3, "{:?}", w.position);
    assert!((w.position.1 - (0.5 - 15.0 / k / 1200.0)).abs() < 1e-3, "{:?}", w.position);
    assert_eq!(w.scale, (100.0, 100.0));
    // with Alt (about its middle) its corner pulled to twice as far from its middle: twice the
    // size both ways
    r.t.keys.alt = true;
    let centre = (pic.x + w.position.0 * 1600.0 * k, pic.y + w.position.1 * 1200.0 * k);
    let corner = mid(r.rect(Hit::Slider(SliderId::Watermark(wm::CORNER + 2))));
    let out = (centre.0 + (corner.0 - centre.0) * 2.0, centre.1 + (corner.1 - centre.1) * 2.0);
    r.drag(corner, out);
    let w = export_settings(&r).options.watermark;
    assert!((w.scale.0 - 200.0).abs() < 1.0 && (w.scale.1 - 200.0).abs() < 1.0, "{:?}", w.scale);
    // its right side pulled out half as far again: wider only
    let side = mid(r.rect(Hit::Slider(SliderId::Watermark(wm::SIDE + 1))));
    r.drag(side, (centre.0 + (side.0 - centre.0) * 1.5, side.1));
    let w = export_settings(&r).options.watermark;
    assert!((w.scale.0 - 300.0).abs() < 2.0 && (w.scale.1 - 200.0).abs() < 1.0, "{:?}", w.scale);
    r.t.keys.alt = false;
    // dragged round its middle from just outside the frame: turned a quarter clockwise
    let (rx, ry) = wm::handle_at(&wm::frame(&w, pic, (1600, 1200)), wm::SIDE + 1);
    let right = (rx + 12.0, ry);
    let below = (centre.0, centre.1 + (right.0 - centre.0));
    r.drag(right, below);
    let w = export_settings(&r).options.watermark;
    assert!((w.rotation - 90.0).abs() < 1.0, "{}", w.rotation);
    // Reset transformation: in the middle as it first lay
    press(&mut r, wm::RESET);
    let w = export_settings(&r).options.watermark;
    assert_eq!((w.scale, w.position, w.rotation), ((100.0, 100.0), (0.5, 0.5), 0.0));
    // a picture larger than the output both ways first covers it
    r.click(Hit::Act(Action::WatermarkPicture));
    assert!(r.ui.picture_is_for(crate::ui::importing::PictureFor::Watermark));
    assert!(r.ui.watermark_picture("big.png", &png(3200, 4800, [0, 0, 255, 255])));
    let w = export_settings(&r).options.watermark;
    assert!((w.scale.0 - 50.0).abs() < 0.01 && w.scale.0 == w.scale.1, "{:?}", w.scale);
}

#[test]
fn the_watermark_picture_may_be_a_bmp_targa_tiff_or_webp() {
    let mut r = Rig::new(LayoutKind::Desktop);
    settings(&mut r, FileKind::Png);
    press(&mut r, wm::OPEN);
    let mut d = Document::new(3, 2, 72);
    d.paper.present = false;
    let id = d.add_layer();
    if let Some(l) = d.layer_mut(id) {
        l.pixels.set_pixel(0, 0, [255, 0, 0, 255]);
        l.pixels.set_pixel(2, 1, [0, 0, 255, 255]);
    }
    let webp = {
        let mut out = Vec::new();
        let rgba: Vec<u8> =
            [[255, 0, 0, 255], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 255, 255]]
                .into_iter()
                .flatten()
                .collect();
        image_webp::WebPEncoder::new(&mut out).encode(&rgba, 3, 2, image_webp::ColorType::Rgba8).unwrap();
        out
    };
    for (name, bytes, clear) in [
        ("m.bmp", crate::files::bmp_bytes(&d), [255, 255, 255, 255]),
        ("m.tga", crate::files::tga_bytes(&d), [0, 0, 0, 0]),
        ("m.tif", crate::files::tiff_bytes(&d), [0, 0, 0, 0]),
        ("m.webp", webp, [0, 0, 0, 0]),
    ] {
        assert!(r.ui.watermark_picture(name, &bytes), "{name}");
        let p = export_settings(&r).options.watermark.picture.expect(name);
        assert_eq!((p.width, p.height, p.name.as_str()), (3, 2, name));
        let px = |x: usize, y: usize| -> [u8; 4] { p.rgba[(y * 3 + x) * 4..(y * 3 + x) * 4 + 4].try_into().unwrap() };
        assert_eq!((px(0, 0), px(2, 1), px(1, 0)), ([255, 0, 0, 255], [0, 0, 255, 255], clear), "{name}");
    }
    // a run-length Targa, stored bottom up
    let mut rle = vec![0, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 2, 0, 24, 0];
    rle.extend_from_slice(&[0x81, 0, 255, 0, 0x01, 255, 0, 0, 0, 0, 255]);
    let (w, h, px) = crate::imports::any_picture_rgba("r.tga", &rle).unwrap();
    assert_eq!((w, h), (2, 2));
    assert_eq!(px, [[0, 0, 255, 255], [255, 0, 0, 255], [0, 255, 0, 255], [0, 255, 0, 255]].concat());
    // something else: told, the picture kept
    assert!(!r.ui.watermark_picture("x.gif", b"GIF89a...."));
}

#[test]
fn the_watermark_on_with_no_picture_asks_before_the_export_goes_on() {
    let mut r = Rig::new(LayoutKind::Desktop);
    settings(&mut r, FileKind::Png);
    press(&mut r, wm::ON);
    // OK asks; No goes back to the settings
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(export_settings(&r).no_picture_ask);
    press(&mut r, wm::ASK_NO);
    assert!(!export_settings(&r).no_picture_ask);
    // asked again; Yes goes on to the preview, no watermark laid
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(export_settings(&r).no_picture_ask);
    press(&mut r, wm::ASK_YES);
    assert!(matches!(&r.ui.dialog, Some(Dialog::ExportPreview(_))), "{:?}", r.ui.dialog);
    // with the watermark off nothing is asked
    let mut r = Rig::new(LayoutKind::Desktop);
    settings(&mut r, FileKind::Png);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(matches!(&r.ui.dialog, Some(Dialog::ExportPreview(_))));
}

#[test]
fn the_noise_pattern_is_ticked_and_its_strength_typed_and_laid_on_the_export() {
    let mut r = Rig::new(LayoutKind::Desktop);
    settings(&mut r, FileKind::Png);
    // the group's Noise pattern check is live and is the page's too
    press(&mut r, wm::NOISE);
    assert!(export_settings(&r).options.noise.on);
    press(&mut r, wm::OPEN);
    r.click(Hit::Field(FieldId::Adjust(wm::STRENGTH)));
    r.ui.set_field_text(&mut r.e, "80".into());
    r.ui.field_done(&mut r.e, true);
    let x = export_settings(&r);
    assert_eq!(x.options.noise, crate::watermark::Noise { on: true, strength: 80 });
    // Cancel puts it back with the watermark
    press(&mut r, wm::CANCEL);
    assert_eq!(export_settings(&r).options.noise, crate::watermark::Noise { on: true, strength: 0 });
    let doc = r.e.document().clone();
    let o = crate::files::ExportOptions { noise: crate::watermark::Noise { on: true, strength: 80 }, ..x.options };
    let with = crate::files::export_picture(&doc, &o);
    let without = crate::files::export_picture(&doc, &crate::files::ExportOptions { noise: Default::default(), ..o });
    assert_ne!(with, without);
}

#[test]
fn advanced_color_settings_leave_out_or_scale_the_layers_tones() {
    let mut r = Rig::new(LayoutKind::Desktop);
    settings(&mut r, FileKind::Png);
    // the button opens the page: the tone effect on, Follow layer settings
    press(&mut r, ec::OPEN);
    let x = export_settings(&r);
    assert_eq!((x.colour_before, x.options.layer_tone, x.options.tone_by_scale), (Some((true, false)), true, false));
    assert_eq!(x.colour_before, Some((true, false)));
    r.ui.choose(&mut r.e, ChoiceId::AdjustList(ec::FREQUENCY_LIST), 1);
    press(&mut r, ec::LAYER_TONE);
    let x = export_settings(&r);
    assert_eq!((x.options.layer_tone, x.options.tone_by_scale), (false, true));
    // Cancel puts them back; OK keeps them
    press(&mut r, ec::CANCEL);
    let x = export_settings(&r);
    assert_eq!((x.colour_before, x.options.layer_tone, x.options.tone_by_scale), (None, true, false));
    press(&mut r, ec::OPEN);
    r.ui.choose(&mut r.e, ChoiceId::AdjustList(ec::FREQUENCY_LIST), 1);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let x = export_settings(&r);
    assert_eq!((x.colour_before, x.options.tone_by_scale), (None, true));
    // a layer with a tone: left out, the export shows its greys; scaled to twice the size with
    // Depend on export scale, its frequency halves (the dots twice as big)
    let mut doc = Document::new(40, 40, 72);
    let id = doc.add_layer();
    if let Some(l) = doc.layer_mut(id) {
        l.tone = Some(craftstudiopaint_engine::fills::Tone { frequency: 20.0, ..Default::default() });
    }
    let o = crate::files::ExportOptions { size: crate::files::OutputSize::Scale(200.0), ..Default::default() };
    let tone = |o: &crate::files::ExportOptions| {
        crate::files::export_document(&doc, o).layer(id).and_then(|l| l.tone.as_ref()).map(|t| t.frequency)
    };
    assert_eq!(tone(&crate::files::ExportOptions { layer_tone: false, ..o.clone() }), None);
    assert_eq!(tone(&o), Some(20.0));
    assert_eq!(tone(&crate::files::ExportOptions { tone_by_scale: true, ..o.clone() }), Some(10.0));
}

#[test]
fn the_previews_quality_popup_slider_sets_it_and_the_title_shows_the_size_in_pixels() {
    let mut r = Rig::new(LayoutKind::Desktop);
    settings(&mut r, FileKind::Jpeg);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let p = match &r.ui.dialog {
        Some(Dialog::ExportPreview(p)) => (**p).clone(),
        other => panic!("{other:?}"),
    };
    assert!(!p.quality_popup && p.quality() == Some(100));
    // its button opens the slider; a drag to a quarter of the way sets 26 and lets go closing it
    r.click(Hit::Act(Action::PreviewZoom(batch::QUALITY_POPUP)));
    let track = r.rect(Hit::Slider(SliderId::PreviewQuality));
    let y = track.y + track.h / 2.0;
    r.drag((track.right() - 1.0, y), (track.x + track.w * 0.25, y));
    r.written();
    match &r.ui.dialog {
        Some(Dialog::ExportPreview(p)) => {
            assert_eq!((p.quality(), p.quality_popup), (Some(26), false));
            assert!(p.size.is_some());
        }
        other => panic!("{other:?}"),
    }
    // the title: the zoom alone at a scale; with the size and resolution in pixels
    assert_eq!(batch::quality_at(0.0), 1);
    assert_eq!(batch::quality_at(1.0), 100);
    let mut p = p.clone();
    assert!(batch::preview_title(&p, (1600, 1200), 0.392).ends_with("(39.2%)"));
    p.settings.options.size = crate::files::OutputSize::Pixels(800, 600);
    assert_eq!(batch::preview_title(&p, (800, 600), 0.5), "Export preview(800 x 600px 72dpi 50.0%)");
}
