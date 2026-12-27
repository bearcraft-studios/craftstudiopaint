//! What becomes of the user's files, through the calls the apps make: saved whole, whichever canvas
//! shows; asked before something of them is lost; a damaged one never written over; what isn't saved
//! kept and open again.

use std::sync::Arc;

use craftstudiopaint_engine::document::{Document, LayerKind};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::materials;
use craftstudiopaint_engine::rulers::Ruler;
use craftstudiopaint_engine::stroke::PathPoint;
use craftstudiopaint_engine::subtool::{AntiAliasing, BrushSettings};
use craftstudiopaint_engine::vector::{CurveKind, VectorStroke};
use serde_json::Value;

use crate::ui::{Action, Dialog, FileKind, LayoutKind};
use crate::{FileCheck, Session, UiRequest, files, imports};

fn message(s: &Session) -> Option<String> {
    s.with_ui(|ui, _, _| match &ui.dialog {
        Some(Dialog::Message(m)) => Some(m.clone()),
        _ => None,
    })
}

fn act(s: &Session, a: Action) -> Vec<UiRequest> {
    s.with_ui(|ui, e, t| ui.act(e, t, a));
    s.take_requests()
}

/// The question about a `.clip`, when it shows.
fn asked(s: &Session) -> Option<String> {
    s.with_ui(|ui, _, _| match &ui.dialog {
        Some(Dialog::WorkAsk { why, .. }) => Some(why.clone()),
        _ => None,
    })
}

fn project(d: &Document) -> Vec<u8> {
    files::project_bytes(d, d.layers[0].id)
}

fn painted() -> Document {
    let mut d = Document::new(200, 160, 72);
    for x in 0..200 {
        d.layers[0].pixels.set_pixel(x, 5, [255, 0, 0, 255]);
        d.layers[0].pixels.set_pixel(x, 150, [0, 0, 255, 255]);
    }
    d
}

/// A project file's contents and its parts, and the file put together again.
fn taken_apart(bytes: &[u8]) -> (Value, Vec<u8>) {
    let n = u32::from_be_bytes(bytes[12..16].try_into().unwrap()) as usize;
    (serde_json::from_slice(&bytes[16..16 + n]).unwrap(), bytes[16 + n..].to_vec())
}

fn put_together(like: &[u8], head: &Value, parts: &[u8]) -> Vec<u8> {
    let text = head.to_string();
    let mut out = like[..12].to_vec();
    out.extend_from_slice(&(text.len() as u32).to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    out.extend_from_slice(parts);
    out
}

/// A canvas with one vector line drawn with `s`.
fn lined(s: &BrushSettings) -> Document {
    let mut d = Document::new(200, 160, 72);
    let id = d.layers[0].id + 1;
    let mut l = d.blank_layer(id, "Lines".into(), LayerKind::Vector);
    let point = |x: f32, y: f32| PathPoint {
        x,
        y,
        pressure: 1.0,
        tilt: 1.0,
        azimuth: 0.0,
        twist: 0.0,
        time: f64::from(x) / 100.0,
        speed: 0.0,
        scale: 1.0,
        opacity: 1.0,
    };
    l.strokes.push(Arc::new(VectorStroke {
        path: (0..80).map(|i| point(20.0 + i as f32 * 2.0, 40.0 + i as f32)).collect(),
        pins: Vec::new(),
        corners: Vec::new(),
        fitted: false,
        settings: Arc::new(s.clone()),
        colour: craftstudiopaint_engine::colour::Rgba::BLACK,
        sub: craftstudiopaint_engine::colour::Rgba::WHITE,
        zoom: 1.0,
        seed: 7,
        curve: CurveKind::Quadratic,
        held: None,
    }));
    d.layers.push(l);
    d.redraw(id);
    d
}

#[test]
fn a_vector_line_keeps_its_own_brush_in_a_project_and_an_earlier_file_opens_as_before() {
    let leaf: Vec<u8> =
        (0..materials::TIP_SIZE * materials::TIP_SIZE).map(|i| if i / 8 % 3 == 0 { 255 } else { 0 }).collect();
    let mut s = BrushSettings::round(24.0);
    s.tip.pictures = vec![materials::add_tip(leaf, "Leaf of a test").unwrap()];
    s.anti_aliasing = AntiAliasing::None;
    s.correction.stabilization = 37;
    s.ink.opacity = 60.0;
    let d = lined(&s);
    let bytes = project(&d);
    let session = Session::new();
    assert!(session.open_file("Lines.craft".into(), bytes.clone()));
    session.with_editor(|e| {
        let l = &e.document().layers[1];
        assert_eq!(*l.strokes[0].settings, s);
        assert!(l.pixels == d.layers[1].pixels, "drawn the same");
    });
    // a file from before the brushes were kept: its line's default sub tool by name, else the pen's
    let (mut head, parts) = taken_apart(&bytes);
    let o = head.as_object_mut().unwrap();
    o.remove("brushes");
    o.remove("brushPictures");
    o["layers"][1]["strokes"][0].as_object_mut().unwrap().remove("brush");
    let (old, _) = files::read_project(&put_together(&bytes, &head, &parts)).unwrap();
    let line = &old.layers[1].strokes[0];
    assert_eq!((line.settings.size.value, line.settings.ink.opacity, line.path.len()), (24.0, 60.0, 80));
}

#[test]
fn a_very_long_project_opens_again() {
    let mut d = painted();
    d.layers[0].name = "n".repeat(66 << 20);
    let s = Session::new();
    assert!(s.open_file("Long.craft".into(), project(&d)), "{:?}", message(&s));
}

#[test]
fn a_project_cut_short_opens_with_what_is_there_and_isnt_written_over() {
    let whole = project(&painted());
    let s = Session::new();
    s.open_file_at("Whole.craft".into(), "C:/art/Whole.craft".into(), whole.clone());
    assert_eq!(message(&s), None);
    let there = act(&s, Action::Save);
    assert!(matches!(&there[..], [UiRequest::Save { ask: false, .. }]), "{there:?}");
    s.open_file_at("Cut.craft".into(), "C:/art/Cut.craft".into(), whole[..whole.len() - 12].to_vec());
    assert!(message(&s).is_some_and(|m| m.contains("Cut.craft") && m.contains("damaged")));
    s.with_ui(|ui, _, _| ui.dialog = None);
    s.with_editor(|e| assert_eq!(e.document().layers[0].pixels.pixel(9, 5), [255, 0, 0, 255], "what is there"));
    let elsewhere = act(&s, Action::Save);
    assert!(matches!(&elsewhere[..], [UiRequest::Save { ask: true, location: None, .. }]), "{elsewhere:?}");
}

fn ruled(s: &Session, kind: FileKind) {
    let mut d = painted();
    d.layers[0].rulers.push(Ruler::Line { a: Vec2::ZERO, b: Vec2::new(9.0, 9.0) });
    let chosen = d.layers[0].id;
    let place = format!("C:/art/Page.{}", kind.extension());
    s.with_ui(|ui, e, _| {
        ui.open_document(e, d, chosen, "Page", kind == FileKind::Project, kind, Some(place));
    });
}

#[test]
fn a_save_as_clip_that_would_lose_something_asks_first_wherever_the_format_is_chosen() {
    // the format known before the place is
    let s = Session::new();
    ruled(&s, FileKind::Clip);
    for ask in [Action::SaveAs, Action::Save, Action::Export(FileKind::Clip)] {
        assert!(act(&s, ask).is_empty(), "{ask:?}");
        assert!(asked(&s).is_some_and(|w| w.contains("rulers") && w.ends_with("Save it as .clip all the same?")));
        assert!(act(&s, Action::DialogCancel).is_empty());
    }
    act(&s, Action::SaveAs);
    let go = act(&s, Action::DialogOk);
    assert!(matches!(&go[..], [UiRequest::Save { kind: FileKind::Clip, ask: true, .. }]), "{go:?}");
    assert!(s.place_chosen("Page.clip".into(), "C:/art/Page.clip".into(), FileKind::Clip), "asked once");
    s.file_bytes(FileKind::Clip).unwrap();
    s.saved_at("Page.clip".into(), "C:/art/Page.clip".into(), FileKind::Clip);
    s.with_editor(|e| e.add_layer());
    assert_eq!(act(&s, Action::Save).len(), 1, "nor once it is saved without them");

    // the format told by the name typed
    let s = Session::new();
    ruled(&s, FileKind::Project);
    let request = act(&s, Action::SaveAs);
    assert!(matches!(&request[..], [UiRequest::Save { kind: FileKind::Project, ask: true, .. }]));
    assert!(s.place_chosen("P.craft".into(), "C:/art/P.craft".into(), FileKind::Project));
    assert!(!s.place_chosen("P.clip".into(), "C:/art/P.clip".into(), FileKind::Clip));
    assert!(asked(&s).is_some());
    let go = act(&s, Action::DialogOk);
    let there = "C:/art/P.clip".to_owned();
    assert_eq!(
        go,
        [UiRequest::Save { name: "P.clip".into(), kind: FileKind::Clip, ask: false, location: Some(there) }]
    );
    // the file at that place isn't the one opened: no word of another program
    assert_eq!(s.changed_outside(String::new(), Some(0), Some(5)), FileCheck::Same);
    // nothing lost: nothing asked
    let s = Session::new();
    act(&s, Action::SaveAs);
    assert!(s.place_chosen("Q.clip".into(), "C:/art/Q.clip".into(), FileKind::Clip));
}

#[test]
fn a_save_writes_the_canvas_it_was_asked_for_whichever_shows_by_then() {
    let s = Session::new();
    s.open_file_at("A.craft".into(), "C:/art/A.craft".into(), project(&painted()));
    s.with_editor(|e| e.rename_layer("Of A"));
    assert_eq!(act(&s, Action::Save).len(), 1);
    let a = s.asked_document();
    s.open_file_at("B.craft".into(), "C:/art/B.craft".into(), project(&Document::new(60, 60, 72)));
    s.with_editor(|e| e.rename_layer("Of B"));
    assert_eq!(s.document_changed_outside(a, None, Some(3)), FileCheck::Read);
    let dir = std::env::temp_dir().join(format!("craftstudiopaint-asked-{}", std::process::id()));
    let folder = dir.to_string_lossy().into_owned();
    let id = s.keep_file(folder.clone(), "C:/art/A.craft".into(), "A.craft".into(), FileKind::Project, a).unwrap();
    let bytes = std::fs::read(crate::saving::kept_save_path(folder.clone(), id)).unwrap();
    let (doc, _) = files::read_project(&bytes).unwrap();
    assert_eq!((doc.size(), doc.layers[0].name.as_str()), ((200, 160), "Of A"));
    s.saved_at("A.craft".into(), "C:/art/A.craft".into(), FileKind::Project);
    s.with_ui(|ui, e, _| assert!(ui.unsaved(e) && !ui.doc_unsaved(e, 1), "A is saved, B isn't"));
    // closed meanwhile: said, nothing written
    assert!(s.keep_file(folder, "C:/art/A.craft".into(), "A.craft".into(), FileKind::Project, 999).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_canvas_isnt_held_up_while_a_file_is_made() {
    let s = Session::new();
    let mut d = Document::new(1600, 1600, 72);
    let mut n = 1u32;
    for y in 0..1600 {
        for x in 0..1600 {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            d.layers[0].pixels.set_pixel(x, y, [(n >> 24) as u8, (n >> 16) as u8, 9, 255]);
        }
    }
    let chosen = d.layers[0].id;
    s.with_ui(|ui, e, _| ui.open_document(e, d, chosen, "Noise", true, FileKind::Project, None));
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|t| {
        let saving = t.spawn(|| {
            let began = std::time::Instant::now();
            s.file_bytes(FileKind::Project).unwrap();
            done.store(true, std::sync::atomic::Ordering::SeqCst);
            began.elapsed()
        });
        let mut longest = std::time::Duration::ZERO;
        while !done.load(std::sync::atomic::Ordering::SeqCst) {
            let began = std::time::Instant::now();
            s.typing();
            longest = longest.max(began.elapsed());
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let whole = saving.join().unwrap();
        assert!(longest < whole / 3, "held up {longest:?} of {whole:?}");
    });
}

#[test]
fn a_file_moved_or_deleted_is_told_and_its_next_save_asks_where() {
    let s = Session::new();
    let place = "content://files/A.craft".to_owned();
    s.open_file_at("A.craft".into(), place.clone(), project(&painted()));
    act(&s, Action::Save);
    let doc = s.asked_document();
    s.save_failed(doc, "A.craft".into(), place.clone(), "no space".into(), false);
    assert!(message(&s).is_some_and(|m| m.contains("no space")));
    assert!(matches!(&act(&s, Action::Save)[..], [UiRequest::Save { ask: false, .. }]));
    s.save_failed(doc, "A.craft".into(), place, "denied".into(), true);
    assert!(message(&s).is_some_and(|m| m.contains("moved")));
    assert!(matches!(&act(&s, Action::Save)[..], [UiRequest::Save { ask: true, location: None, .. }]));
}

#[test]
fn a_duplicate_that_failed_isnt_the_next_save() {
    let s = Session::new();
    s.open_file_at("A.craft".into(), "C:/art/A.craft".into(), project(&painted()));
    act(&s, Action::Export(FileKind::Project));
    s.tell("A.craft couldn't be saved".into());
    s.with_editor(|e| e.add_layer());
    act(&s, Action::Save);
    s.file_bytes(FileKind::Project).unwrap();
    s.saved_at("A.craft".into(), "C:/art/A.craft".into(), FileKind::Project);
    s.with_ui(|ui, e, _| assert!(!ui.unsaved(e)));
}

#[test]
fn the_copy_of_a_save_cut_short_opens_not_saved() {
    let s = Session::new();
    assert!(s.open_kept("A.craft".into(), project(&painted())));
    s.with_ui(|ui, e, _| assert!(ui.unsaved(e)));
    assert!(!s.open_kept("A.craft".into(), b"nothing".to_vec()));
}

#[test]
fn the_copy_of_a_save_cut_short_opens_from_its_file_without_passing_through_the_app() {
    let dir = std::env::temp_dir().join(format!("craftstudiopaint-kept-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let folder = dir.to_string_lossy().into_owned();
    let id =
        crate::saving::keep_save(folder.clone(), "content://a/1".into(), "A.craft".into(), true, project(&painted()))
            .unwrap();
    let s = Session::new();
    assert!(s.open_kept_at("A.craft".into(), crate::saving::kept_save_path(folder.clone(), id)));
    s.with_ui(|ui, e, _| assert!(ui.unsaved(e)));
    // one that isn't there, or isn't a document: nothing opens
    assert!(!s.open_kept_at("A.craft".into(), crate::saving::kept_save_path(folder.clone(), id + 1)));
    crate::saving::save_done(folder, id);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_opened_while_a_filter_previews_leaves_its_canvas_as_it_was() {
    let s = Session::new();
    s.open_file("A.craft".into(), project(&painted()));
    let before = s.with_editor(|e| e.document().layers[0].pixels.clone());
    act(&s, Action::Adjust(crate::ui::adjust::AdjustKind::BrightnessContrast));
    s.with_ui(|ui, _, _| assert!(ui.dialog.is_some()));
    s.open_file("B.craft".into(), project(&Document::new(60, 60, 72)));
    s.with_ui(|ui, e, _| {
        assert!(ui.dialog.is_none() && e.document().size() == (60, 60));
        ui.switch_doc(e, 1);
        assert!(e.document().layers[0].pixels == before && !ui.unsaved(e));
    });
}

#[test]
fn a_keyboards_quit_leaves_an_app_the_system_closes_open() {
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.key("Q".into(), true, false, false);
    assert!(s.take_requests().is_empty());
    let s = Session::for_app(LayoutKind::Desktop, true);
    s.key("Q".into(), true, false, false);
    assert_eq!(s.take_requests(), [UiRequest::Quit]);
}

// ---- pictures ----

/// A 48 × 32 picture, red at its top left and blue at its top right, as a JPEG taken with the camera
/// turned as `turn` says.
fn photo(turn: u8, big: bool) -> Vec<u8> {
    let mut rgb = vec![255u8; 48 * 32 * 3];
    for y in 0..16 {
        for x in 0..16 {
            rgb[(y * 48 + x) * 3..][..3].copy_from_slice(&[255, 0, 0]);
            rgb[(y * 48 + x + 32) * 3..][..3].copy_from_slice(&[0, 0, 255]);
        }
    }
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 95).encode(&rgb, 48, 32, jpeg_encoder::ColorType::Rgb).unwrap();
    let tiff: &[u8] = if big {
        &[b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1, 1, 0x12, 0, 3, 0, 0, 0, 1, 0, turn, 0, 0, 0, 0, 0, 0]
    } else {
        &[b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, turn, 0, 0, 0, 0, 0, 0, 0]
    };
    let mut out = jpeg[..2].to_vec();
    out.extend_from_slice(&[0xFF, 0xE1, 0, (tiff.len() + 8) as u8]);
    out.extend_from_slice(b"Exif\0\0");
    out.extend_from_slice(tiff);
    out.extend_from_slice(&jpeg[2..]);
    out
}

#[test]
fn a_photo_opens_the_way_up_it_was_taken() {
    // where red and blue go: each corner as (right, bottom)
    let places = [
        (1, (0, 0), (1, 0)),
        (2, (1, 0), (0, 0)),
        (3, (1, 1), (0, 1)),
        (4, (0, 1), (1, 1)),
        (5, (0, 0), (0, 1)),
        (6, (1, 0), (1, 1)),
        (7, (1, 1), (1, 0)),
        (8, (0, 1), (0, 0)),
        // not one of them: as it is
        (9, (0, 0), (1, 0)),
    ];
    for (turn, red, blue) in places {
        for big in [false, true] {
            let (doc, _) = imports::read_jpeg("Photo.jpg", &photo(turn, big)).unwrap();
            let size = if (5..=8).contains(&turn) { (32, 48) } else { (48, 32) };
            assert_eq!(doc.size(), size, "{turn}");
            let at = |(r, b): (u32, u32)| doc.layers[0].pixels.pixel(4 + r * (size.0 - 9), 4 + b * (size.1 - 9));
            let (r, b) = (at(red), at(blue));
            assert!(r[0] > 200 && r[2] < 60, "{turn}: red {r:?}");
            assert!(b[2] > 200 && b[0] < 60, "{turn}: blue {b:?}");
        }
    }
}

#[test]
fn a_photoshop_cmyk_jpeg_isnt_a_negative() {
    // magenta and yellow ink: red
    let ink = [0u8, 255, 255, 0].repeat(16 * 16);
    for kind in [jpeg_encoder::ColorType::Cmyk, jpeg_encoder::ColorType::CmykAsYcck] {
        let mut jpeg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpeg, 95).encode(&ink, 16, 16, kind).unwrap();
        let (doc, _) = imports::read_jpeg("Print.jpg", &jpeg).unwrap();
        let p = doc.layers[0].pixels.pixel(8, 8);
        assert!(p[0] > 230 && p[1] < 25 && p[2] < 25, "{p:?}");
    }
}

#[test]
fn a_damaged_psd_makes_nothing_of_its_sizes_and_one_cut_short_says_so() {
    let psd = files::psd_bytes(&painted());
    let whole = imports::read_psd("A.psd", &psd).unwrap().0;
    assert_eq!(whole.layers.last().unwrap().pixels.pixel(9, 5), [255, 0, 0, 255]);
    let len = |at: usize| u32::from_be_bytes(psd[at..at + 4].try_into().unwrap()) as usize;
    let resources = 30 + len(26);
    let layers = resources + 4 + len(resources);
    // the first layer's rectangle, after the section's and the list's lengths and the count
    let rect = layers + 10;
    let wild: [[i32; 4]; 4] = [
        [i32::MIN, i32::MIN, i32::MAX, i32::MAX],
        [0, 0, 30_000, 30_000],
        [i32::MAX - 5, 0, i32::MAX, 200],
        [100, 100, 0, 0],
    ];
    for r in wild {
        let mut bad = psd.clone();
        for (k, v) in r.iter().enumerate() {
            bad[rect + k * 4..][..4].copy_from_slice(&v.to_be_bytes());
        }
        assert!(imports::read_psd("A.psd", &bad).is_ok(), "{r:?}");
    }
    assert!(imports::read_psd("A.psd", &psd[..layers + 6]).is_err_and(|e| e.contains("cut short")));
}

// ---- recovery ----

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("craftstudiopaint-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn started(dir: &std::path::Path) -> Arc<Session> {
    let s = Session::new();
    s.set_settings_folder(dir.to_string_lossy().into_owned());
    s
}

fn count(s: &Session) -> usize {
    s.with_ui(|ui, _, _| ui.doc_count())
}

#[test]
fn a_step_made_while_the_data_is_written_is_kept_as_the_app_is_left() {
    let dir = folder("again");
    let s = started(&dir);
    s.with_editor(|e| e.add_layer());
    s.keep_settings();
    // (whether the first is still being written or not)
    s.with_editor(|e| {
        e.add_layer();
        e.rename_layer("Last");
    });
    s.keep_settings();
    s.finish_recovery();
    drop(s);
    let s = started(&dir);
    s.with_editor(|e| assert!(e.document().layers.iter().any(|l| l.name == "Last")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_document_that_stops_the_app_as_it_opens_doesnt_keep_it_from_starting() {
    let dir = folder("loop");
    let s = started(&dir);
    s.with_editor(|e| e.add_layer());
    s.keep_settings();
    s.finish_recovery();
    drop(s);
    // opened twice, the app stopped at once each time
    for _ in 0..2 {
        assert_eq!(count(&started(&dir)), 2);
    }
    let s = started(&dir);
    assert_eq!(count(&s), 1);
    assert!(message(&s).is_some_and(|m| m.contains("kept")));
    drop(s);
    // nothing is gone: the next start tries again, and one that lasts is no longer counted
    for _ in 0..4 {
        let s = started(&dir);
        assert_eq!(count(&s), 2);
        s.look_at_recovery(30.0);
        s.finish_recovery();
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn recents(s: &Session) -> Vec<(String, String)> {
    s.with_ui(|ui, _, _| ui.recent.iter().map(|r| (r.name.clone(), r.location.clone())).collect())
}

#[test]
fn a_notice_shown_over_an_unread_one_gives_it_back() {
    let s = Session::new();
    for m in ["Page.craft wasn't saved.", "Something else.", "Something else."] {
        s.tell(m.into());
    }
    assert_eq!(message(&s).as_deref(), Some("Something else."));
    act(&s, Action::DialogOk);
    assert_eq!(message(&s).as_deref(), Some("Page.craft wasn't saved."));
    act(&s, Action::DialogOk);
    assert_eq!(message(&s), None);
}

#[test]
fn an_empty_file_says_so() {
    let s = Session::new();
    assert!(!s.open_file_at("Page.craft".into(), "content://files/7".into(), Vec::new()));
    assert!(message(&s).is_some_and(|m| m.contains("Page.craft") && m.contains("is empty")), "{:?}", message(&s));
    assert!(recents(&s).is_empty());
}

#[test]
fn a_listed_file_that_is_gone_is_told_by_its_name_and_what_to_do() {
    let s = Session::new();
    let place = "content://files/document/22".to_owned();
    s.open_file_at("My page.craft".into(), place.clone(), project(&painted()));
    // (the system knows it no more: all the app has is its address)
    s.open_failed("22".into(), place.clone(), "Permission Denial".into(), true);
    let m = message(&s).unwrap();
    assert!(m.contains("My page.craft") && m.contains("moved, renamed or deleted") && !m.contains("22"), "{m}");
    act(&s, Action::DialogOk);
    s.open_failed("22".into(), place, "no connection.".into(), false);
    assert!(message(&s).unwrap().ends_with("My page.craft\u{201D} couldn't be opened: no connection."));
}

#[test]
fn a_file_lent_for_now_isnt_listed_and_still_saves_back() {
    let s = Session::new();
    let place = "content://files/document/98".to_owned();
    s.set_lent(place.clone(), true);
    s.open_file_at("Lent.craft".into(), place.clone(), project(&painted()));
    assert!(recents(&s).is_empty());
    s.with_editor(|e| e.add_layer());
    let asked = act(&s, Action::Save);
    assert!(matches!(&asked[..], [UiRequest::Save { ask: false, location: Some(l), .. }] if *l == place), "{asked:?}");
    s.file_bytes(FileKind::Project).unwrap();
    s.saved_at("Lent.craft".into(), place.clone(), FileKind::Project);
    assert!(recents(&s).is_empty());
    // picked by the user since: it can be opened again
    s.set_lent(place.clone(), false);
    s.open_file_at("Lent.craft".into(), place.clone(), project(&painted()));
    assert_eq!(recents(&s), [("Lent.craft".to_owned(), place)]);
}

#[test]
fn a_place_picked_and_then_not_wanted_is_given_back() {
    let s = Session::new();
    let place = "content://files/document/5".to_owned();
    let unused = [UiRequest::PlaceUnused { location: place.clone() }];
    let settings = || {
        s.export_chosen("Page.png".into(), place.clone(), FileKind::Png);
        assert!(s.take_requests().is_empty(), "its settings are asked");
    };
    // an export's settings called off
    settings();
    s.with_ui(|ui, e, t| ui.act(e, t, Action::DialogCancel));
    assert!(s.with_ui(|ui, _, _| ui.asks()), "the app is told there is something to do");
    assert_eq!(s.take_requests(), unused);
    assert!(s.take_requests().is_empty(), "once");
    // gone through with: written, not taken away
    settings();
    let mut asked = Vec::new();
    for _ in 0..3 {
        asked.extend(act(&s, Action::DialogOk));
    }
    assert!(matches!(&asked[..], [UiRequest::Save { location: Some(l), .. }] if *l == place), "{asked:?}");
    // the question about a .clip's losses called off
    let s = Session::new();
    ruled(&s, FileKind::Project);
    act(&s, Action::SaveAs);
    assert!(!s.place_chosen("Page.clip".into(), place.clone(), FileKind::Clip));
    assert!(s.take_requests().is_empty(), "it is asked about");
    assert_eq!(act(&s, Action::DialogCancel), unused);
}
