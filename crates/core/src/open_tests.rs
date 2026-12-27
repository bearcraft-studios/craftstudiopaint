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

/// Grain: a tile that takes `TILE_BYTES` however it is held.
fn grain(seed: u32) -> Vec<u8> {
    let mut n = seed.wrapping_mul(2) + 1;
    let mut next = || {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        // (premultiplied: no colour is more than the opacity)
        [(n >> 25) as u8, (n >> 18) as u8 & 127, (n >> 11) as u8 & 127, 128 + ((n >> 5) as u8 & 127)]
    };
    (0..TILE_BYTES / 4).flat_map(|_| next()).collect()
}

/// A canvas of `side` px with `layers` layers, each painted all over its first `rows` rows of tiles with grain,
/// or one `flat` colour (one tile a layer stands at every place, so making it takes next to nothing).
fn painted(side: u32, layers: u32, rows: u32, flat: bool) -> Document {
    let mut d = Document::new(side, side, 350);
    d.layers.clear();
    for i in 0..layers {
        let mut l = d.blank_layer(u64::from(i) + 1, format!("Layer {}", i + 1), LayerKind::Raster);
        let px = if flat { [i as u8, 60, 90, 255].repeat(TILE_BYTES / 4) } else { grain(i) };
        let tile = Arc::new(Tile { px: px.into(), version: next_version() });
        for ty in 0..rows {
            (0..side / TILE).for_each(|tx| l.pixels.set_tile(tx, ty, Some(Arc::clone(&tile))));
        }
        d.layers.push(l);
    }
    d
}

/// One of grain.
fn large(side: u32, layers: u32, rows: u32) -> Document {
    painted(side, layers, rows, false)
}

/// The project file of [`large`].
fn large_project(side: u32, layers: u32, rows: u32) -> Vec<u8> {
    project_of(side, layers, rows, false)
}

/// The project file of [`painted`]: its layers all name one picture, so that it is made at once.
fn project_of(side: u32, layers: u32, rows: u32, flat: bool) -> Vec<u8> {
    let one = files::project_bytes(&painted(side, 1, rows, flat), 1);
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

/// Layers that take more than there is however they are held (grain all over): refused by what the file has
/// stored, before the first is unpacked; a PC that has the memory isn't asked.
#[test]
fn a_clip_whose_layers_dont_fit_is_refused_before_any_is_unpacked() {
    // (four tiles side by side, none like another: one over and over takes a quarter of it in the file)
    let mut d = large(1_024, 20, 16);
    for (i, l) in (0..).zip(&mut d.layers) {
        let tiles = [0, 1, 2, 3].map(|k| Arc::new(Tile { px: grain(4 * i + k).into(), version: next_version() }));
        for (tx, tile) in (0..16).zip(tiles.iter().cycle()) {
            (0..16).for_each(|ty| l.pixels.set_tile(tx, ty, Some(Arc::clone(tile))));
        }
    }
    let bytes = Arc::new(clip::write(&d, 1));
    let room = Room::test(64 * MB, unknown);
    let began = std::time::Instant::now();
    let why = clip::read_within(&bytes, &room).map(|_| ()).unwrap_err();
    let ms = began.elapsed().as_millis();
    println!("the file {} MB, refused in {ms} ms, {} MB taken: {why}", bytes.len() as u64 / MB, room.held() / MB);
    assert!(why.starts_with("This file takes more than") && why.contains("this device's 0.1 GB"), "{why}");
    assert_eq!(room.held(), 0);
    assert!(ms < 2_000, "{ms} ms");
}

/// 10,000 px square, 50 layers a quarter covered: 5 GB of pixels, refused on a tablet of 8 GB while layers were
/// held as they are. Packed they take a few MB, and it opens.
#[test]
fn a_file_of_more_pixels_than_the_memory_has_opens_where_its_layers_pack() {
    let (side, layers, rows) = (10_000, 50, 39);
    let unpacked = u64::from(layers * rows * (side / TILE)) * TILE_BYTES as u64;
    let pictures = 2 * u64::from(side) * u64::from(side) * 4;
    assert!(unpacked + pictures > 4 * GB, "more than half of the memory");
    // (`one`: every layer names the first one's picture, as `project_of` makes them)
    let check = |d: &Document, room: &Room, what: &str, one: bool| {
        let held: u64 = d.layers.iter().map(|l| l.pixels.held_bytes()).sum();
        println!("{what}: {} MB of pixels in {} KB, {} KB taken", unpacked / MB, held >> 10, room.held() >> 10);
        assert_eq!(d.layers.len(), layers as usize);
        assert!(held < 8 * MB && room.held() < 8 * MB, "{held} bytes held, {} taken", room.held());
        for (i, l) in d.layers.iter().enumerate() {
            let (here, at) = ([if one { 0 } else { i as u8 }, 60, 90, 255], |x, y| l.pixels.pixel(x, y));
            assert_eq!((at(0, 0), at(9_983, 2_495), at(5, 2_496)), (here, here, [0; 4]));
        }
    };
    let bytes = Arc::new(clip::write(&painted(side, layers, rows, true), 1));
    let room = Room::test(8 * GB, unknown);
    let (d, _, whole) = clip::read_within(&bytes, &room).unwrap();
    assert!(whole);
    check(&d, &room, "a .clip", false);
    let room = Room::test(8 * GB, unknown);
    let (d, ..) = files::read_project_within(&project_of(side, layers, rows, true), &room).unwrap();
    check(&d, &room, "a project", true);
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
    let bytes = Arc::new(clip::write(&large(4_000, 28, 16), 1));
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
    assert!(message(&s).unwrap().contains("Gone.craft\u{201D} couldn't be opened: it was moved"));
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
