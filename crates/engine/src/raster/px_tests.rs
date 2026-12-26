use super::super::{Raster, Rest, next_version};
use super::*;
use crate::geom::IRect;

/// Numbers that look random, the same every time.
fn random(seed: u64) -> impl FnMut() -> u64 {
    let mut n = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    move || {
        n ^= n << 13;
        n ^= n >> 7;
        n ^= n << 17;
        n
    }
}

fn tile_of(mut at: impl FnMut(usize, usize) -> [u8; 4]) -> Box<[u8]> {
    let all: Vec<[u8; 4]> = (0..PIXELS).map(|i| at(i % SIDE, i / SIDE)).collect();
    all.as_flattened().into()
}

/// `n` colours scattered over a tile, every one of them there.
fn scattered(n: usize) -> Box<[u8]> {
    let mut r = random(n as u64);
    let colours: Vec<[u8; 4]> = (0..n).map(|i| [i as u8, (i >> 8) as u8, 77, 255]).collect();
    tile_of(|x, y| colours[if y * SIDE + x < n { y * SIDE + x } else { r() as usize % n }])
}

/// A soft black line across.
fn line_art() -> Box<[u8]> {
    tile_of(|x, y| {
        let from = (y as f32 - 20.0 - x as f32 * 0.4).abs() / (1.0 + 0.16f32).sqrt();
        [0, 0, 0, ((3.0 - from).clamp(0.0, 1.0) * 255.0).round() as u8]
    })
}

/// Paint: a soft slope of colour with a little grain, its edge soft.
fn painted(seed: u64) -> Box<[u8]> {
    let mut r = random(seed);
    tile_of(|x, y| {
        let a = (300 - 4 * x as i32).clamp(0, 255);
        let mut c = |v: usize| ((v as i32 + i32::from(r().is_multiple_of(16))) * a / 255) as u8;
        [c(90 + x), c(120 + y), c(60 + (x + y) / 2), a as u8]
    })
}

fn noise(seed: u64) -> Box<[u8]> {
    let mut r = random(seed);
    tile_of(|_, _| (r() as u32).to_le_bytes())
}

/// Every kind of tile there is, with the most it may take packed.
fn kinds() -> Vec<(&'static str, Box<[u8]>, usize)> {
    vec![
        ("clear", tile_of(|_, _| [0; 4]), 0),
        ("one colour", tile_of(|_, _| [9, 8, 7, 200]), 0),
        ("clear but for one pixel", tile_of(|x, y| if (x, y) == (63, 63) { [1, 2, 3, 4] } else { [0; 4] }), 40),
        ("line art", line_art(), 1_500),
        ("2 colours", scattered(2), 2_100),
        ("16 colours", scattered(16), 2_200),
        ("17 colours", scattered(17), 4_300),
        ("256 colours", scattered(256), 5_200),
        ("257 colours", scattered(257), 13_000),
        ("paint", painted(1), 9_500),
        ("noise", noise(1), TILE_BYTES),
    ]
}

#[test]
fn every_kind_of_tile_comes_out_of_its_packing_as_it_was() {
    for (name, px, most) in kinds() {
        let p = Px::packed(px.clone());
        let held = p.held() as usize;
        println!("{name}: {held} bytes");
        assert!(*p.read() == *px, "{name}");
        assert_eq!(p.is_open(), name == "noise", "{name}: looked at in passing it stays packed");
        assert!(held <= most + KEEPING as usize, "{name}: {held} bytes");
        assert_eq!(p.colour().is_some(), most == 0, "{name}");
        // opened by its borrower it stays open
        assert!(*p == *px, "{name}");
        assert!(p.is_open() && p.held() >= TILE_BYTES as u64, "{name}");
        // and packed again beside itself, it is the same
        let again = Px::open(px.clone());
        match again.rested() {
            Some(small) => assert!(!small.is_open() && *small.read() == *px && small == p, "{name}"),
            None => assert!(name == "noise" && !again.may_rest()),
        }
    }
    assert_eq!(lost_tiles(), 0);
}

#[test]
fn tiles_laid_again_and_again_stay_open_while_there_is_room() {
    for (name, px, most) in kinds() {
        let (p, full) = (Px::packed(px.clone()), Px::packed(px.clone()));
        let small = p.held();
        for time in 0..3 {
            assert!(*p.look_with(true) == *px && *full.look_with(false) == *px, "{name}");
            // (a flat one never opens, noise always is)
            let open = name == "noise" || (most > 0 && time > 0);
            assert_eq!((p.is_open(), full.is_open()), (open, name == "noise"), "{name}, time {time}");
        }
        // and packed again it takes what it did
        if let Some(again) = p.rested() {
            assert_eq!(again.held(), small, "{name}");
        }
    }
}

#[test]
fn a_change_goes_into_the_pixels_and_the_old_packing_is_dropped() {
    for (name, px, _) in kinds() {
        let mut p = Px::packed(px.clone());
        let kept = p.clone();
        p[4] = p[4].wrapping_add(1);
        let mut want = px.clone();
        want[4] = want[4].wrapping_add(1);
        assert!(*p.read() == *want && p.colour().is_none(), "{name}");
        assert!(p != kept && *kept.read() == *px, "{name}: a copy keeps its own");
        // packed again: with the change
        assert!(*Px::packed(p.read().to_vec().into()).read() == *want, "{name}");
        p[4] = p[4].wrapping_sub(1);
        assert!(p == kept, "{name}: the same again, however each is held");
    }
}

#[test]
fn tiles_are_alike_by_their_pixels_however_they_are_held() {
    let all = kinds();
    for (i, (a_name, a, _)) in all.iter().enumerate() {
        for (k, (b_name, b, _)) in all.iter().enumerate() {
            let ways = |px: &[u8]| {
                let both = Px::packed(px.into());
                assert_eq!(both.len(), TILE_BYTES);
                [Px::open(px.into()), Px::packed(px.into()), both]
            };
            for a in &ways(a) {
                for b in &ways(b) {
                    assert_eq!(a == b, i == k, "{a_name} and {b_name}");
                }
            }
        }
    }
}

/// What isn't a packed tile gives none or some pixels, never a fall.
#[test]
fn a_damaged_packing_is_told_and_never_trips() {
    for (name, px, _) in kinds() {
        let (all, _) = px.as_chunks::<4>();
        let Some(good) = encode(all) else { panic!("{name}") };
        assert!(decode(&good).is_some_and(|p| p == px), "{name}");
        let mut r = random(3);
        for _ in 0..400 {
            let mut bad = good.clone();
            let i = r() as usize % bad.len();
            bad[i] ^= 1 << (r() % 8);
            let _ = decode(&bad);
            bad.truncate(r() as usize % bad.len());
            assert!(decode(&bad).is_none_or(|p| p.len() == TILE_BYTES), "{name}");
        }
    }
    assert!(decode(&[]).is_none() && decode(&[9, 9, 9]).is_none());
}

/// A page of every kind of tile, some at several places.
fn page() -> Raster {
    let all = kinds();
    Raster::by_tile(64 * 9, 64 * 8, |tx, ty| {
        let k = (tx + ty * 9) as usize;
        (k % 13 < all.len()).then(|| all[k % 13].1.clone())
    })
}

fn open_tiles(r: &Raster) -> usize {
    let (cols, rows) = r.grid();
    (0..rows)
        .flat_map(|y| (0..cols).map(move |x| (x, y)))
        .filter(|(x, y)| r.tile(*x, *y).is_some_and(|t| t.px.is_open()))
        .count()
}

/// The tiles that stay open whatever is done: noise.
fn never_packed(r: &Raster) -> usize {
    let mut p = r.clone();
    p.pack();
    open_tiles(&p)
}

#[test]
fn a_picture_takes_its_tiles_packed_and_is_the_same_picture() {
    let mut r = page();
    let start = r.stamp();
    r.set_pixel(5, 5, [1, 2, 3, 255]);
    let (was, stamp) = (r.clone(), r.stamp());
    let bytes = was.read_rect(was.bounds());
    // two pictures that share all but one tile, as an undo step and its layer
    let mut next = r.clone();
    next.set_pixel(70, 5, [1, 2, 3, 255]);
    let mut rest = Rest::of(&[r.tiles_held(), next.tiles_held(), r.tiles_held()], &[], true);
    assert!(rest.tiles() > 40);
    let before = (r.held_bytes(), next.bytes_not_in(&r));
    assert!(r.settle(&mut rest) && next.settle(&mut rest) && !r.settle(&mut rest));
    println!("{} bytes held, {before:?} before", r.held_bytes());
    assert!(r.held_bytes() < before.0 / 2);
    assert_eq!(open_tiles(&r), never_packed(&was));
    // what they shared they still share
    assert!(Arc::ptr_eq(r.tile(0, 0).unwrap(), next.tile(0, 0).unwrap()));
    assert!(next.bytes_not_in(&r) <= before.1);
    // nothing takes it for a changed picture
    assert!(r == was && r.read_rect(r.bounds()) == bytes);
    assert_eq!(r.stamp(), stamp);
    let (cols, rows) = r.grid();
    for (x, y) in (0..rows).flat_map(|y| (0..cols).map(move |x| (x, y))) {
        assert_eq!(r.tile_version(x, y), was.tile_version(x, y));
    }
    assert_eq!(r.changed_since(start).map(|t| t.collect::<Vec<_>>()), Some(vec![(0, 0)]));
    // looked at whole it stays packed
    assert_eq!(r.painted_bounds(), was.painted_bounds());
    assert!(!r.is_clear() && r.cropped(IRect::new(3, 3, 400, 400)) == was.cropped(IRect::new(3, 3, 400, 400)));
    assert!(r.shifted(17, -9) == was.shifted(17, -9));
    assert_eq!(open_tiles(&r), never_packed(&was));
    // and painted on it goes on as it did
    let mut both = (r, was);
    for r in [&mut both.0, &mut both.1] {
        r.set_pixel(200, 100, [9, 9, 9, 255]);
    }
    assert!(both.0 == both.1 && both.0.pixel(200, 100) == [9, 9, 9, 255]);
}

#[test]
fn a_picture_painted_on_meanwhile_keeps_what_is_new_and_takes_the_rest() {
    let mut r = page();
    let mut rest = Rest::of(&[r.tiles_held()], &[], false);
    let before = open_tiles(&r);
    r.set_pixel(1, 1, [7, 7, 7, 255]);
    r.set_pixel(64 * 4, 1, [7, 7, 7, 255]);
    let (now, stamp) = (r.clone(), r.stamp());
    // (its undo step made meanwhile, sharing all with it)
    let mut step = r.clone();
    assert!(rest.tiles() > 40 && r.settle(&mut rest) && step.settle(&mut rest));
    assert!(r == now && step == now && r.stamp() == stamp);
    assert_eq!((r.pixel(1, 1), r.tile_version(0, 0)), ([7, 7, 7, 255], now.tile_version(0, 0)));
    assert!(r.tile(0, 0).unwrap().px.is_open() && r.tile(4, 0).unwrap().px.is_open());
    assert_eq!(open_tiles(&r), before - rest.tiles() + 2);
    assert_eq!(step.bytes_not_in(&r), 0, "still shared");
    // one that has none of them takes nothing
    assert!(!page().settle(&mut rest));
}

#[test]
fn the_tiles_of_a_picture_worked_on_stay_open_and_what_differs_in_its_undo_steps_is_packed() {
    let mut before = page();
    let mut after = before.clone();
    after.set_pixel(1, 1, [7, 7, 7, 255]);
    let mut rest = Rest::of(&[before.tiles_held(), after.tiles_held()], &[after.tiles_held()], false);
    assert_eq!(rest.tiles(), 1);
    assert!(before.settle(&mut rest) && !after.settle(&mut rest));
    assert!(!before.tile(0, 0).unwrap().px.is_open() && after.tile(0, 0).unwrap().px.is_open());
    assert!(Arc::ptr_eq(before.tile(1, 0).unwrap(), after.tile(1, 0).unwrap()));
}

#[test]
fn what_is_opened_of_a_picture_held_apart_goes_with_it() {
    let mut r = page();
    r.pack();
    let packed = (open_tiles(&r), r.held_bytes());
    let (apart, whole) = (r.apart(), page());
    for (x, y) in (0..64 * 8).step_by(9).flat_map(|y| (0..64 * 9).step_by(7).map(move |x| (x, y))) {
        assert_eq!(apart.pixel(x, y), whole.pixel(x, y));
    }
    assert!(open_tiles(&apart) > packed.0);
    drop(apart);
    assert_eq!((open_tiles(&r), r.held_bytes()), packed);
}

#[test]
fn tiles_laid_packed_share_their_flat_colours() {
    let mut r = Raster::new(640, 640);
    r.set_pixel(3, 3, [5, 5, 5, 255]);
    r.lay_packed(IRect::new(0, 0, 640, 320), |tx, ty, there| match (tx, ty) {
        (0, 0) => {
            assert_eq!(there.map(|t| t.px.read()[(3 * 64 + 3) * 4]), Some(5));
            None
        }
        (1, _) => Some(tile_of(|_, _| [0; 4])),
        (2, _) => Some(line_art()),
        _ => Some(tile_of(|_, _| [40, 50, 60, 255])),
    });
    assert_eq!(r.pixel(3, 3), [5, 5, 5, 255]);
    assert!(r.tile(1, 1).is_none() && r.tile(0, 7).is_none());
    assert!(Arc::ptr_eq(r.tile(3, 0).unwrap(), r.tile(9, 4).unwrap()));
    assert_eq!((r.pixel(200, 5), r.pixel(639, 319)), ([40, 50, 60, 255], [40, 50, 60, 255]));
    assert!(r.held_bytes() < TILE_BYTES as u64 + 5 * 1_600 + 11 * KEEPING, "{}", r.held_bytes());
}

#[test]
fn past_the_most_that_may_be_open_a_new_tile_is_packed_at_once() {
    assert!(Px::new(line_art(), false).is_open());
    let p = Px::new(line_art(), true);
    assert!(!p.is_open() && *p.read() == *line_art());
    let t = Tile { px: p, version: next_version() };
    assert!(!t.is_clear() && !t.px.is_open());
}
