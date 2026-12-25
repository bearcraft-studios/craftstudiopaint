//! The export leftovers: WebP's smaller file and its quality, the export preview's quality and
//! file size, its zoom slider, zoom steps and print size, driven as the apps drive them.

use super::*;

/// An export of `kind` chosen and its settings open.
fn settings(r: &mut Rig, kind: FileKind) {
    r.ui.act(&mut r.e, &mut r.t, Action::Export(kind));
    r.ui.take_requests();
    r.ui.export_chosen(&r.e, "p", "/x/p", kind);
    assert!(matches!(&r.ui.dialog, Some(Dialog::ExportSettings(x)) if x.kind == kind));
}

fn typed(r: &mut Rig, id: FieldId, text: &str) {
    r.click(Hit::Field(id));
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

/// A small document of grain (every pixel its own colour), so a file's size follows its quality.
fn grainy_document(r: &mut Rig) {
    let mut d = Document::new(96, 64, 72);
    let id = d.add_layer();
    let mut seed = 7u32;
    if let Some(l) = d.layer_mut(id) {
        for y in 0..64 {
            for x in 0..96 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let v = (seed >> 16) as u8;
                l.pixels.set_pixel(x, y, [v, v.wrapping_mul(3), v.wrapping_add(90), 255]);
            }
        }
    }
    r.e.replace_document(d);
}

fn preview(r: &Rig) -> batch::PreviewDialog {
    match &r.ui.dialog {
        Some(Dialog::ExportPreview(p)) => (**p).clone(),
        other => panic!("no preview: {other:?}"),
    }
}

#[test]
fn a_webp_whose_size_comes_first_takes_its_quality_and_its_preview_sizes_the_file() {
    let mut r = Rig::new(LayoutKind::Desktop);
    grainy_document(&mut r);
    settings(&mut r, FileKind::Webp);
    // with the quality first its field is greyed (measured); the size first, it takes a number
    assert!(r.find(Hit::Field(FieldId::Adjust(0))).is_none());
    r.click(Hit::Toggle(ToggleId::Export(dialog::EXPORT_WEBP_SIZE)));
    assert!(r.find(Hit::Field(FieldId::Adjust(0))).is_some());
    typed(&mut r, FieldId::Adjust(0), "60");
    assert!(
        matches!(&r.ui.dialog, Some(Dialog::ExportSettings(x)) if x.options.webp_quality == 60 && x.options.quality == 100)
    );
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    // the preview: its quality live at 60, the written file's size shown
    r.written();
    let p = preview(&r);
    assert_eq!(p.quality(), Some(60));
    let o = crate::files::ExportOptions { png_level: r.e.prefs().png_level, ..p.settings.options.clone() };
    let at60 = crate::files::export_bytes(r.e.document(), FileKind::Webp, &o).unwrap().len();
    assert_eq!(p.size, Some(at60));
    assert_eq!(p.size_text(), format!("{:4.2} [KByte]", at60 as f64 / 1024.0));
    // a lower quality typed there makes a smaller file, which is what's written and kept
    typed(&mut r, FieldId::Adjust(0), "10");
    r.written();
    let p = preview(&r);
    assert_eq!(p.quality(), Some(10));
    assert!(p.size.unwrap() < at60, "{:?} against {at60}", p.size);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(r.ui.take_requests().iter().any(|q| matches!(q, UiRequest::Save { kind: FileKind::Webp, .. })));
    assert_eq!((r.ui.export_options.small_webp, r.ui.export_options.webp_quality), (true, 10));
}

#[test]
fn a_pngs_preview_greys_its_quality_and_a_jpegs_sets_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    settings(&mut r, FileKind::Png);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let p = preview(&r);
    assert_eq!((p.quality(), p.size, p.size_text().as_str()), (None, None, "----- [KByte]"));
    assert!(r.find(Hit::Field(FieldId::Adjust(0))).is_none());
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    settings(&mut r, FileKind::Jpeg);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r.written();
    assert_eq!(preview(&r).quality(), Some(100));
    let at100 = preview(&r).size.unwrap();
    typed(&mut r, FieldId::Adjust(0), "30");
    r.written();
    let p = preview(&r);
    assert_eq!(p.settings.options.quality, 30);
    assert!(p.size.unwrap() < at100);
    // the picture shown is the file as written: a JPEG's, read back
    let shown = crate::files::written_picture(r.e.document(), FileKind::Jpeg, &p.settings.options).unwrap();
    assert_eq!((shown.width, shown.height), (r.e.document().width, r.e.document().height));
    assert!(crate::files::written_picture(r.e.document(), FileKind::Png, &p.settings.options).is_none());
}

#[test]
fn the_previews_slider_steps_and_print_size_set_its_zoom() {
    // the slider undoes the knob's measured scale: a press puts the knob's middle under it
    for tx in [0.2f32, 0.35, 0.6, 0.85] {
        let z = batch::preview_slider_zoom(tx);
        let px = 28.0 + tx * 109.0;
        assert!((batch::preview_knob_px(z) - px).abs() < 0.05, "{tx}: {z}");
    }
    assert!((batch::preview_slider_zoom(69.5 / 109.0) - 1.0).abs() < 1e-3);
    assert!(batch::preview_slider_zoom(1.0) <= crate::editor::MAX_ZOOM_STEP);
    assert_eq!(batch::preview_slider_zoom(0.0), crate::editor::MIN_ZOOM_STEP);
    // the steps: the canvas's scale list, its ends staying
    let steps = crate::editor::ZOOM_STEPS;
    assert_eq!(batch::preview_step(&steps, 1.0, true), 1.5);
    assert_eq!(batch::preview_step(&steps, 1.0, false), 2.0 / 3.0);
    assert_eq!(batch::preview_step(&steps, 0.392, true), 0.5);
    assert_eq!(batch::preview_step(&steps, 32.0, true), 32.0);
    // print size: 72 dpi with no display resolution set (the measured 100 % at 72 dpi), else the
    // display's
    assert_eq!(batch::preview_print_zoom(None, 72), 1.0);
    assert_eq!(batch::preview_print_zoom(None, 144), 0.5);
    assert_eq!(batch::preview_print_zoom(Some(198.0), 72), 2.75);
    // driven: a drag along the slider, then the buttons
    let mut r = Rig::new(LayoutKind::Desktop);
    settings(&mut r, FileKind::Png);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let s = r.rect(Hit::Slider(SliderId::PreviewZoom));
    let y = s.y + s.h / 2.0;
    r.drag((s.x + s.w * 0.2, y), (s.x + s.w * 0.8, y));
    let z = preview(&r).zoom.unwrap();
    assert!((z - batch::preview_slider_zoom(0.8)).abs() < 0.02 * z, "{z}");
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(2));
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(1));
    assert_eq!(preview(&r).zoom, Some(1.5));
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(0));
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(0));
    assert_eq!(preview(&r).zoom, Some(2.0 / 3.0));
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(5));
    let dpi = r.e.document().dpi;
    assert_eq!(preview(&r).zoom, Some(batch::preview_print_zoom(r.e.prefs().display_dpi, dpi)));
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

#[test]
fn presets_are_added_chosen_renamed_and_deleted_for_their_format() {
    use crate::ui::export_presets::{self as ep, PresetPage};
    let mut r = Rig::new(LayoutKind::Desktop);
    settings(&mut r, FileKind::Jpeg);
    // nothing kept yet: the list holds Custom alone (measured), and shows it
    assert_eq!(
        r.ui.dialog.as_ref().unwrap().choices(ChoiceId::AdjustList(ep::PRESET_LIST)),
        (vec!["Custom".to_owned()], Some(0))
    );
    // settings changed, then Add to presets: a name ready, every group it can hold ticked (the
    // watermark's greyed), JPEG's block among them
    typed(&mut r, FieldId::Adjust(0), "70");
    r.click(Hit::Toggle(ToggleId::Export(dialog::EXPORT_TEXT)));
    press(&mut r, ep::ADD);
    let Some(PresetPage::Add { name, groups, .. }) = export_settings(&r).preset_page else { panic!("no page") };
    assert_eq!(name, "Preset 1");
    assert_eq!(groups, [true; 6]);
    // the size left out, a name typed, OK: kept at once
    press(&mut r, ep::TICK + ep::G_SIZE as u8);
    typed(&mut r, FieldId::DialogName, "Web small");
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let x = export_settings(&r);
    assert!(x.preset_page.is_none());
    assert_eq!(r.ui.export_presets.len(), 1);
    assert_eq!((r.ui.export_presets[0].name.as_str(), r.ui.export_presets[0].kind), ("Web small", FileKind::Jpeg));
    // the list shows it while the settings agree; changed, Custom
    assert_eq!(x.preset_shown(), Some(0));
    typed(&mut r, FieldId::Adjust(0), "90");
    assert_eq!(export_settings(&r).preset_shown(), None);
    // chosen again: its groups back (the quality, the text), the size left alone
    r.click(Hit::Toggle(ToggleId::Export(dialog::EXPORT_PIXELS)));
    let size = export_settings(&r).options.size;
    r.ui.choose(&mut r.e, ChoiceId::AdjustList(ep::PRESET_LIST), 0);
    let x = export_settings(&r);
    assert_eq!((x.options.quality, x.options.text, x.options.size), (70, false, size));
    // a second with the same name is asked about once, then put in its place
    press(&mut r, ep::ADD);
    typed(&mut r, FieldId::DialogName, "Web small");
    press(&mut r, ep::PAGE_OK);
    assert!(matches!(export_settings(&r).preset_page, Some(PresetPage::Add { asked: true, .. })));
    press(&mut r, ep::PAGE_OK);
    assert_eq!(r.ui.export_presets.len(), 1);
    // another format's list doesn't show it
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    settings(&mut r, FileKind::Png);
    assert_eq!(
        r.ui.dialog.as_ref().unwrap().choices(ChoiceId::AdjustList(ep::PRESET_LIST)).0,
        vec!["Custom".to_owned()]
    );
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    // Edit preset: renamed, then deleted
    settings(&mut r, FileKind::Jpeg);
    press(&mut r, ep::EDIT);
    assert!(
        matches!(export_settings(&r).preset_page, Some(PresetPage::Edit { chosen: Some(0), ref name }) if name == "Web small")
    );
    typed(&mut r, FieldId::DialogName, "Web");
    press(&mut r, ep::RENAME);
    assert_eq!(r.ui.export_presets[0].name, "Web");
    press(&mut r, ep::DELETE);
    assert!(r.ui.export_presets.is_empty());
    // Esc closes the page alone
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    assert!(export_settings(&r).preset_page.is_none());
}

#[test]
fn a_presets_output_size_follows_the_canvas_shape_and_presets_read_back() {
    use crate::files::{ExportOptions, OutputSize};
    use crate::ui::export_presets::{self as ep, ExportPreset};
    let p = ExportPreset {
        name: "Square".into(),
        kind: FileKind::Webp,
        groups: [false, true, true, false, false, true],
        options: ExportOptions {
            size: OutputSize::Pixels(500, 500),
            small_webp: true,
            webp_quality: 40,
            icc: false,
            ..ExportOptions::default()
        },
    };
    // a 1600 x 1200 canvas: the width kept, the height in its shape
    let o = p.apply(&ExportOptions::default(), (1600, 1200));
    assert_eq!((o.size, o.small_webp, o.webp_quality, o.icc), (OutputSize::Pixels(500, 375), true, 40, false));
    assert_eq!(p.apply(&ExportOptions::default(), (800, 800)).size, OutputSize::Pixels(500, 500));
    // written and read back as kept with the settings (the watermark held too)
    let back = ep::preset_of(&ep::preset_json(&p)).unwrap();
    assert_eq!(back, p);
    let mut held = p.clone();
    held.groups[ep::G_WATERMARK] = true;
    assert_eq!(ep::preset_of(&ep::preset_json(&held)).unwrap().groups, held.groups);
    assert!(ep::preset_of(&serde_json::json!({ "name": "x", "extension": "clip", "groups": [] })).is_none());
}

#[test]
fn the_watermark_is_picked_set_and_laid_on_the_export() {
    use crate::ui::export_watermark as wm;
    let mut r = Rig::new(LayoutKind::Desktop);
    settings(&mut r, FileKind::Png);
    // the group's check is live; Watermark settings opens its page
    press(&mut r, wm::ON);
    assert!(export_settings(&r).options.watermark.on);
    press(&mut r, wm::OPEN);
    let before = export_settings(&r).watermark_before.clone().expect("open");
    // Files asks for a picture, which becomes the watermark's
    r.click(Hit::Act(Action::WatermarkPicture));
    assert!(r.ui.take_requests().contains(&UiRequest::OpenPicture));
    assert!(
        r.ui.picture_is_for(crate::ui::importing::PictureFor::Watermark)
            && !r.ui.picture_is_for(crate::ui::importing::PictureFor::Watermark)
    );
    let mut mark = Document::new(4, 4, 72);
    mark.paper.present = false;
    let id = mark.add_layer();
    if let Some(l) = mark.layer_mut(id) {
        for y in 0..4 {
            for x in 0..4 {
                l.pixels.set_pixel(x, y, [255, 0, 0, 255]);
            }
        }
    }
    let png = crate::files::png_bytes(&mark).unwrap();
    assert!(r.ui.watermark_picture("mark.png", &png));
    assert!(!r.ui.watermark_picture("bad.png", b"not a picture"));
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(_))));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    // its rows typed and chosen
    typed(&mut r, FieldId::Adjust(wm::OPACITY), "40");
    let multiply = craftstudiopaint_engine::document::LAYER_MODES
        .iter()
        .position(|m| *m == craftstudiopaint_engine::subtool::BlendMode::Multiply)
        .unwrap();
    r.ui.choose(&mut r.e, ChoiceId::AdjustList(wm::BLEND_LIST), multiply);
    press(&mut r, wm::TILING);
    r.ui.choose(&mut r.e, ChoiceId::AdjustList(wm::MODE_LIST), 1);
    let w = export_settings(&r).options.watermark;
    assert_eq!((w.opacity, w.scale, w.rotation, w.position.0, w.tiling), (40, (100.0, 100.0), 0.0, 0.5, true));
    assert_eq!(
        (w.blend, w.mode, w.picture.as_ref().map(|p| (p.width, p.height))),
        (craftstudiopaint_engine::subtool::BlendMode::Multiply, crate::watermark::TileMethod::Reverse, Some((4, 4)))
    );
    // Cancel puts it back as it was; Reset transformation the turn, scale and place
    press(&mut r, wm::CANCEL);
    let x = export_settings(&r);
    assert!(x.watermark_before.is_none());
    assert_eq!((x.options.watermark.clone(), x.options.noise), before);
    press(&mut r, wm::OPEN);
    r.click(Hit::Act(Action::WatermarkPicture));
    assert!(
        r.ui.picture_is_for(crate::ui::importing::PictureFor::Watermark) && r.ui.watermark_picture("mark.png", &png)
    );
    if let Some(Dialog::ExportSettings(x)) = r.ui.dialog.as_mut() {
        x.options.watermark.scale = (50.0, 50.0);
    }
    press(&mut r, wm::RESET);
    assert_eq!(export_settings(&r).options.watermark.scale, (100.0, 100.0));
    // OK keeps it, and the export lays it: red over the paper in the middle
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let x = export_settings(&r);
    assert!(x.watermark_before.is_none() && x.options.watermark.shows());
    let doc = r.e.document().clone();
    let (mx, my) = (doc.width / 2, doc.height / 2);
    let with = crate::files::export_picture(&doc, &x.options);
    let without = crate::files::export_picture(
        &doc,
        &crate::files::ExportOptions { watermark: Default::default(), ..x.options.clone() },
    );
    assert_eq!(with.pixel(mx, my), [255, 0, 0, 255]);
    assert_ne!(without.pixel(mx, my), [255, 0, 0, 255]);
    assert_eq!(with.pixel(0, 0), without.pixel(0, 0));
}
