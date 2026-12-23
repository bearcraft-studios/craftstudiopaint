//! Files larger than the device's memory, opened: refused with words, never read until the system ends the
//! app.

use std::sync::Arc;

use craftstudiopaint_engine::document::{Document, LayerKind};
use craftstudiopaint_engine::raster::{TILE, TILE_BYTES, Tile, next_version};
use serde_json::{Value, json};

use crate::memory::{Memory, Room};
use crate::ui::Dialog;
use crate::ui::layout::LayoutKind;
use crate::{Session, clip, files};

const MB: u64 = 1 << 20;
const GB: u64 = 1 << 30;

/// The memory asked for, however much is held: none free is told.
fn unknown(_: u64) -> Option<Memory> {
    None
}

/// A canvas of `side` px with `layers` layers, each painted all over its first `rows` rows of tiles (one tile
/// a layer stands at every place, so making it takes next to nothing).
fn large(side: u32, layers: u32, rows: u32) -> Document {
    let mut d = Document::new(side, side, 350);
    d.layers.clear();
    for i in 0..layers {
        let mut l = d.blank_layer(u64::from(i) + 1, format!("Layer {}", i + 1), LayerKind::Raster);
        let px: Vec<u8> = [i as u8, 60, 90, 255].repeat(TILE_BYTES / 4);
        let tile = Arc::new(Tile { px: px.into(), version: next_version() });
        for ty in 0..rows {
            (0..side / TILE).for_each(|tx| l.pixels.set_tile(tx, ty, Some(Arc::clone(&tile))));
        }
        d.layers.push(l);
    }
    d
}

/// The project file of [`large`]: its layers all name one picture, so that it is made at once.
fn large_project(side: u32, layers: u32, rows: u32) -> Vec<u8> {
    let one = files::project_bytes(&large(side, 1, rows), 1);
    let n = u32::from_be_bytes(one[12..16].try_into().unwrap()) as usize;
    let mut head: Value = serde_json::from_slice(&one[16..16 + n]).unwrap();
    let layer = head["layers"][0].clone();
    let all = (0..layers).map(|i| {
        let mut l = layer.clone();
        l["id"] = json!(i + 1);
        l
    });
    head["layers"] = Value::Array(all.collect());
    let text = head.to_string();
    let mut out = one[..12].to_vec();
    out.extend_from_slice(&(text.len() as u32).to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    out.extend_from_slice(&one[16 + n..]);
    out
}

fn message(s: &Session) -> Option<String> {
    s.with_ui(|ui, _, _| match &ui.dialog {
        Some(Dialog::Message(m)) => Some(m.clone()),
        _ => None,
    })
}

/// A tablet's app of `total` bytes of memory.
fn tablet(total: u64) -> Arc<Session> {
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.set_device_memory(total);
    s
}

/// 10,000 px square, 100 layers a quarter covered: about 10 GB of tiles from a file of a few MB. A tablet of
/// 8 GB refuses it before the first layer is unpacked; a PC that has the memory isn't asked.
#[test]
fn a_clip_whose_layers_dont_fit_is_refused_before_any_is_unpacked() {
    let bytes = Arc::new(clip::write(&large(10_000, 100, 39), 1));
    let room = Room::test(8 * GB, unknown);
    let began = std::time::Instant::now();
    let why = clip::read_within(&bytes, &room).map(|_| ()).unwrap_err();
    let ms = began.elapsed().as_millis();
    println!("the file {} MB, refused in {ms} ms, {} MB taken: {why}", bytes.len() as u64 / MB, room.held() / MB);
    assert!(why.contains("about 10.") && why.contains("8.0 GB"), "{why}");
    assert_eq!(room.held(), 0);
    assert!(ms < 2_000, "{ms} ms");
}

/// A project file doesn't say how much its pictures take: it is refused once they took what there is.
#[test]
fn a_project_whose_layers_dont_fit_takes_no_more_than_its_room() {
    let bytes = large_project(4_000, 100, 16);
    let room = Room::test(GB, unknown);
    let why = files::read_project_within(&bytes, &room).map(|_| ()).unwrap_err().to_string();
    assert!(why.contains("more than 0.5 GB") && why.contains("1.0 GB"), "{why}");
    // (the piece each thread was at when there was none left)
    assert!(room.held() < 512 * MB, "{} MB", room.held() / MB);
    // the same canvas with fewer layers opens
    let room = Room::test(GB, unknown);
    let (d, ..) = files::read_project_within(&large_project(4_000, 10, 16), &room).unwrap();
    assert_eq!((d.layers.len(), room.held()), (10, 10 * 16 * 62 * TILE_BYTES as u64));
    assert_eq!(d.layers.iter().map(|l| l.pixels.held_bytes()).sum::<u64>(), room.held());
}

/// The memory free is looked at as the layers come: other apps may hold what the device has.
#[test]
fn a_file_is_refused_when_the_memory_free_runs_out() {
    // 700 MB free as it begins, of a tablet's 8 GB
    let room = Room::test(8 * GB, |held| {
        Some(Memory { total: 8 * GB, available: (700 * MB).saturating_sub(held), ours: held })
    });
    let bytes = Arc::new(clip::write(&large(4_000, 40, 16), 1));
    let why = clip::read_within(&bytes, &room).map(|_| ()).unwrap_err();
    assert!(why.contains("memory free"), "{why}");
    // 256 MB is left to the system (the picture of all the layers, 64 MB, would come after; the memory is
    // asked for every 64 MB)
    assert!((200 * MB..444 * MB).contains(&room.held()), "{} MB", room.held() / MB);
}

#[test]
fn a_file_too_large_is_told_and_what_was_open_stays() {
    let dir = std::env::temp_dir().join(format!("craftstudiopaint-large-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = |n: &str| dir.join(n).to_string_lossy().into_owned();
    std::fs::write(path("Large.craft"), large_project(4_000, 100, 16)).unwrap();
    std::fs::write(path("Small.craft"), large_project(400, 3, 2)).unwrap();
    let s = tablet(GB);
    let docs = s.document_names().len();
    assert!(!s.open_file_from("Large.craft".into(), String::new(), path("Large.craft")));
    let why = message(&s).unwrap();
    assert!(why.contains("too much for this device's 1.0 GB"), "{why}");
    assert_eq!(s.document_names().len(), docs);
    // one that fits opens from its path as from its bytes, and one that isn't there is told
    let place = "content://files/1".to_owned();
    assert!(s.open_file_from("Small.craft".into(), place, path("Small.craft")));
    assert_eq!(s.with_editor(|e| (e.document().size(), e.document().layers.len())), ((400, 400), 3));
    assert!(!s.unsaved());
    assert!(!s.open_file_from("Gone.craft".into(), String::new(), path("Gone.craft")));
    assert!(message(&s).unwrap().starts_with("Gone.craft couldn't be read"));
    // a dropped one the same way
    assert!(!tablet(GB).drop_file_from("Large.craft".into(), String::new(), path("Large.craft")));
    assert!(tablet(GB).drop_file_from("Small.craft".into(), String::new(), path("Small.craft")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A mistake of a reader's own (it panics): told, and the app and what is open in it stay.
#[test]
fn a_file_that_trips_its_reader_is_told_and_the_app_goes_on() {
    let s = tablet(8 * GB);
    let before = s.with_ui(|ui, _, _| ui.doc_names().0);
    let mut file = crate::TRIPS.to_vec();
    file.resize(200, 7);
    assert!(!s.open_file_at("Page.clip".into(), "content://a/1".into(), file));
    assert_eq!(message(&s).as_deref(), Some("It can't be read."));
    assert_eq!(s.with_ui(|ui, _, _| ui.doc_names().0), before);
}

/// What opening takes at most, measured from outside: `CSP_LARGE` names the file (made when it isn't there: 10,000
/// px, 100 layers a sixteenth covered), `CSP_ROOM` the device's memory in GB (none: no limit, as it was).
#[test]
#[ignore = "takes GBs of memory"]
fn a_large_file_opened_measured() {
    let path = std::env::var("CSP_LARGE").unwrap();
    if !std::path::Path::new(&path).exists() {
        let d = large(10_000, 100, 10);
        let bytes = if path.ends_with(".clip") { clip::write(&d, 1) } else { files::project_bytes(&d, 1) };
        std::fs::write(&path, bytes).unwrap();
        return;
    }
    let room =
        std::env::var("CSP_ROOM").map_or_else(|_| Room::any(), |r| Room::test(r.parse::<u64>().unwrap() * GB, unknown));
    let bytes = Arc::new(std::fs::read(&path).unwrap());
    let began = std::time::Instant::now();
    let read = if clip::is_clip(&bytes) {
        clip::read_within(&bytes, &room).map(|d| d.0)
    } else {
        files::read_project_within(&bytes, &room).map(|d| d.0).map_err(|e| e.to_string())
    };
    let said = read.as_ref().map_or_else(Clone::clone, |d| format!("{} layers open", d.layers.len()));
    println!(
        "{} MB read in {} ms, {} MB taken: {said}",
        bytes.len() >> 20,
        began.elapsed().as_millis(),
        room.held() >> 20
    );
}
