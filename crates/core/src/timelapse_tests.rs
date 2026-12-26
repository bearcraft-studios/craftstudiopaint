use std::time::Instant;

use craftstudiopaint_engine::geom::Vec2;

use super::*;
use crate::editor::{Editor, PenState};

const RED: [u8; 4] = [220, 30, 30, 255];

fn fill(r: &mut Raster, (x0, y0, x1, y1): (u32, u32, u32, u32), px: [u8; 4]) {
    for y in y0..y1.min(r.height()) {
        for x in x0..x1.min(r.width()) {
            r.set_pixel(x, y, px);
        }
    }
}

fn page(w: u32, h: u32) -> Raster {
    let mut r = Raster::new(w, h);
    fill(&mut r, (0, 0, w, h), [255; 4]);
    r
}

/// The film of a page drawn on `n` times, a square further along each time.
fn film(n: u32, mode: LapseMode) -> (Film, Vec<Raster>) {
    let (mut film, mut working, mut r) = (Film::new(mode), Working::default(), page(300, 200));
    let mut pages = Vec::new();
    for i in 0..n {
        let (x, y) = (i * 16 % 288, i * 16 / 288 * 16 % 192);
        fill(&mut r, (x, y, x + 12, y + 12), [(i * 40 % 256) as u8, 90, 200, 255]);
        film.push(working.frame(&r, mode.jpeg()).expect("it changed"));
        pages.push(r.clone());
    }
    (film, pages)
}

fn shown(frames: &[Arc<Frame>], k: usize) -> Vec<u8> {
    let mut p = Player { frames: frames.to_vec(), next: 0, size: (0, 0), rgb: Vec::new() };
    p.show(k);
    p.rgb
}

/// What a recording shows that begins with the page `r`.
fn alone(r: &Raster, mode: LapseMode) -> Vec<u8> {
    shown(&[Arc::new(Working::default().frame(r, mode.jpeg()).unwrap())], 0)
}

fn rgb_of(r: &Raster) -> Vec<u8> {
    r.read_rect(r.bounds()).as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect()
}

/// How far apart two pictures are on average, a channel.
fn apart(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / a.len() as f64
}

/// The editor with a stroke from `a` to `b`, looked at as the window does after it.
fn draw(e: &mut Editor, a: (f32, f32), b: (f32, f32)) {
    let to = e.to_screen();
    assert!(e.stroke_begin(to.apply(Vec2::new(a.0, a.1)), PenState::new(1.0, 0.0)));
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        let at = to.apply(Vec2::new(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        e.stroke_to(at, PenState::new(1.0, f64::from(k) * 0.01));
        e.flush();
        e.mind_lapse();
    }
    e.stroke_end();
    e.flush();
    e.mind_lapse();
}

#[test]
fn a_frame_holds_the_changed_tiles_alone_and_plays_back_as_drawn() {
    let (film, pages) = film(12, LapseMode::Quality);
    assert!(film.frames[0].whole && film.frames[0].pieces.len() == 6, "300 x 200 in tiles of 128");
    for f in &film.frames[1..] {
        assert!(!f.whole && f.pieces.len() <= 4, "{} tiles", f.pieces.len());
    }
    for k in [0, 5, 11] {
        let d = apart(&shown(&film.frames, k), &rgb_of(&pages[k]));
        assert!(d < 0.5, "frame {k}: {d} apart");
        assert!(shown(&film.frames, k) == alone(&pages[k], LapseMode::Quality), "frame {k}: as one made of its page");
    }
    // nothing changed: no frame
    let mut w = Working::default();
    assert!(w.frame(&pages[3], 88).is_some());
    assert!(w.frame(&pages[3].clone(), 88).is_none());
}

#[test]
fn a_large_canvas_is_recorded_smaller_and_one_resized_goes_on() {
    let (mut w, mut film) = (Working::default(), Film::new(LapseMode::Quality));
    let mut r = page(2560, 640);
    film.push(w.frame(&r, 88).unwrap());
    assert_eq!(film.frames[0].size(), (1280, 320));
    fill(&mut r, (2000, 100, 2400, 300), RED);
    film.push(w.frame(&r, 88).unwrap());
    let px = shown(&film.frames, 1);
    let at = |x: usize, y: usize| [0, 1, 2].map(|c| px[(y * 1280 + x) * 3 + c]);
    assert!(at(1100, 100)[1] < 60 && at(1100, 100)[0] > 190, "{:?}", at(1100, 100));
    assert!(at(900, 100).iter().all(|v| *v > 240));
    film.push(w.frame(&page(500, 700), 88).unwrap());
    assert!(film.frames[2].whole);
    assert_eq!(film.frames[2].size(), (500, 700));
    assert_eq!(shown(&film.frames, 2).len(), 500 * 700 * 3);
    // the video keeps the last frame's shape, the others with bars beside them
    let v = TimelapseFilm::of(film, None, 720, None).unwrap();
    assert_eq!((v.width(), v.height(), v.frames()), (514, 720, 3));
    let first = v.next_rgb().unwrap();
    assert_eq!(&first[..3], &BARS, "over the wide canvas");
    let middle = (360 * 514 + 257) * 3;
    assert!(first[middle] > 240);
}

#[test]
fn what_is_kept_stays_within_its_bounds_and_still_begins_and_ends_right() {
    let (mut f, pages) = film(40, LapseMode::Quality);
    f.keep_within(10, usize::MAX);
    assert!(f.frames.len() == 6 && f.every == 8, "{} frames, {} changes each", f.frames.len(), f.every);
    let last = f.frames.len() - 1;
    for (k, page) in [(0, &pages[0]), (last, &pages[39])] {
        let d = apart(&shown(&f.frames, k), &rgb_of(page));
        assert!(d < 1.5, "frame {k}: {d} apart");
        assert!(shown(&f.frames, k) == alone(page, LapseMode::Quality), "frame {k}: as one made of its page");
    }
    assert_eq!(f.bytes, f.frames.iter().map(|f| f.bytes()).sum::<usize>());
    // by its size too, as it grows: nothing goes over
    let (small, _) = film(200, LapseMode::Size);
    let mut g = Film::new(LapseMode::Size);
    for (n, one) in small.frames.iter().enumerate() {
        g.push((**one).clone());
        g.keep_within(MOST_FRAMES, 40_000);
        assert!(g.bytes <= 40_000 || g.frames.len() <= 3, "{} bytes after {n}", g.bytes);
    }
    let last = g.frames.len() - 1;
    let end = shown(&small.frames, 199);
    assert!(apart(&shown(&g.frames, last), &end) < 0.01, "the last is the canvas as it is");
}

#[test]
fn a_recording_read_back_is_the_same_and_a_damaged_one_ends_where_it_breaks() {
    let (film, _) = film(60, LapseMode::Size);
    let mut d = Document::new(300, 200, 72);
    let whole: Arc<dyn std::any::Any + Send + Sync> = Shared::holding(film.clone());
    d.lapse = Some(Beside(whole));
    let parts = file_parts(&d).unwrap();
    let back = |parts: &[Vec<u8>]| {
        let mut d = Document::new(300, 200, 72);
        d.lapse = from_parts(parts.iter().map(Vec::as_slice));
        d.lapse.is_some().then(|| Lapse::taken(&mut d))
    };
    let kept = back(&parts).unwrap();
    assert_eq!(*kept.shared.film.lock(), film);
    assert_eq!((kept.mode(), kept.frames()), (LapseMode::Size, 60));
    // cut short anywhere, or a byte of its layout changed: some of its frames, never a panic
    let one: Vec<u8> = parts.concat();
    for cut in [0, 3, 5, 6, 13, 14, 40, one.len() / 2, one.len() - 1] {
        let n = back(&[one[..cut].to_vec()]).map(|l| l.frames());
        assert!(n.is_none_or(|n| n < 60), "cut at {cut}: {n:?}");
    }
    for at in 0..one.len().min(600) {
        let mut bad = one.clone();
        bad[at] ^= 0xFF;
        if let Some(l) = back(&[bad]) {
            let f = l.shared.film.lock().frames.clone();
            if !f.is_empty() {
                shown(&f, f.len() - 1);
            }
        }
    }
    assert!(back(&[b"something else".to_vec()]).is_none());
    assert!(back(&[]).is_none());
}

#[test]
fn a_canvas_records_between_strokes_only_and_goes_on_once_opened_again() {
    let mut e = Editor::new(Document::new(400, 300, 72));
    draw(&mut e, (50.0, 50.0), (200.0, 80.0));
    assert_eq!(e.lapse().frames(), 0, "off: nothing");
    assert!(e.document_to_keep().lapse.is_none());
    e.record_lapse(LapseMode::Quality);
    e.flush();
    e.mind_lapse();
    for i in 0..3 {
        draw(&mut e, (50.0, 100.0 + 40.0 * i as f32), (300.0, 100.0 + 40.0 * i as f32));
        e.lapse().settle();
    }
    // the canvas as it was, then a frame a stroke (none half way through one)
    assert_eq!(e.lapse().frames(), 4);
    e.undo();
    e.flush();
    e.mind_lapse();
    e.lapse().settle();
    assert_eq!(e.lapse().frames(), 5, "an undo shows too");
    // looked at again with nothing changed: no more
    e.flush();
    e.mind_lapse();
    e.lapse().settle();
    assert_eq!(e.lapse().frames(), 5);
    let doc = e.document_to_keep();
    let id = doc.layers[0].id;
    for (what, back) in [
        ("our file", crate::files::read_project(&crate::files::project_bytes(&doc, id)).unwrap().0),
        (".clip", crate::clip::read(&crate::clip::write(&doc, id)).unwrap().0),
    ] {
        let mut again = Editor::new(back);
        assert_eq!((again.lapse().mode(), again.lapse().frames()), (LapseMode::Quality, 5), "{what}");
        assert!(again.document().lapse.is_none(), "{what}: taken out of the document");
        again.flush();
        again.mind_lapse();
        again.lapse().settle();
        assert_eq!(again.lapse().frames(), 5, "{what}: opened, not changed");
        draw(&mut again, (20.0, 20.0), (380.0, 280.0));
        again.lapse().settle();
        assert_eq!(again.lapse().frames(), 6, "{what}: it goes on");
        let v = again.lapse().reel().film(None, 1280, None).unwrap();
        assert_eq!((v.width(), v.height(), v.frames()), (1280, 960, 6));
    }
    // off lets it go
    e.record_lapse(LapseMode::Off);
    assert_eq!(e.lapse().frames(), 0);
    assert!(e.document_to_keep().lapse.is_none());
}

#[test]
fn a_transform_under_way_is_not_recorded() {
    let mut e = Editor::new(Document::new(400, 300, 72));
    e.record_lapse(LapseMode::Quality);
    draw(&mut e, (50.0, 50.0), (200.0, 80.0));
    e.lapse().settle();
    let n = e.lapse().frames();
    assert!(e.transform_begin((false, false)), "something to transform");
    e.record_lapse(LapseMode::Size);
    e.flush();
    e.mind_lapse();
    e.lapse().settle();
    assert_eq!(e.lapse().frames(), n);
}

#[test]
fn the_videos_length_size_and_shape_are_the_ones_chosen() {
    let (film, _) = film(300, LapseMode::Quality);
    let of = |secs, side, aspect| {
        let v = TimelapseFilm::of(film.clone(), secs, side, aspect).unwrap();
        (v.width(), v.height(), v.frames())
    };
    assert_eq!(of(None, 1280, None), (1280, 854, 300));
    // at most as long as asked for: 5 s are 150 of its frames, 60 s all of them
    assert_eq!(of(Some(5), 1280, Some((16, 9))), (1280, 720, 150));
    assert_eq!(of(Some(60), 1080, Some((9, 16))), (608, 1080, 300));
    assert_eq!(of(None, 720, Some((1, 1))), (720, 720, 300));
    assert_eq!(of(None, 720, Some((4, 5))), (576, 720, 300));
    let v = TimelapseFilm::of(film.clone(), Some(5), 720, None).unwrap();
    assert_eq!((v.picks[0], v.picks[149]), (0, 299), "it begins and ends as the recording");
    // each frame once, its size right, none after the last
    for i in 0..150 {
        let f = v.next_bgrx().unwrap();
        assert_eq!((f.len(), v.done()), (720 * 480 * 4, i + 1));
    }
    assert!(v.next_bgrx().is_none());
    // stopped: none more
    let v = TimelapseFilm::of(film, None, 720, None).unwrap();
    assert!(v.next_yuv().is_some());
    v.stop();
    assert!(v.next_yuv().is_none() && v.stopped());
}

#[test]
fn yuv_frames_are_bt709_in_the_video_range() {
    let of = |c: [u8; 3]| {
        let px = yuv(&c.repeat(8), 4);
        assert_eq!(px.len(), 12);
        (px[0], px[8], px[10])
    };
    assert_eq!(of([0, 0, 0]), (16, 128, 128));
    assert_eq!(of([255, 255, 255]), (235, 128, 128));
    // (BT.709's published levels of the primaries)
    assert_eq!(of([255, 0, 0]), (63, 102, 240));
    assert_eq!(of([0, 255, 0]), (173, 42, 26));
    assert_eq!(of([0, 0, 255]), (32, 240, 118));
}

#[test]
fn recording_costs_the_drawing_thread_next_to_nothing() {
    // the same strokes with it off and on: what the thread that draws spends on a frame (the picture
    // handed over, its tiles shared) beside a stroke, and what the recording takes
    let (w, h) = (4000, 3000);
    let mut e = Editor::new(Document::new(w, h, 300));
    let stroke = |e: &mut Editor, i: u32| {
        let y = 200.0 + (i * 137 % 2600) as f32;
        let to = e.to_screen();
        let from = Instant::now();
        assert!(e.stroke_begin(to.apply(Vec2::new(200.0, y)), PenState::new(1.0, 0.0)));
        for k in 1..=40u8 {
            let at = to.apply(Vec2::new(200.0 + f32::from(k) * 90.0, y + f32::from(k % 7) * 9.0));
            e.stroke_to(at, PenState::new(1.0, f64::from(k) * 0.008));
        }
        e.stroke_end();
        e.flush();
        let drawn = from.elapsed();
        let from = Instant::now();
        e.mind_lapse();
        (drawn, from.elapsed())
    };
    let n = 30;
    for i in 0..n {
        stroke(&mut e, i);
    }
    let off: Vec<_> = (0..n).map(|i| stroke(&mut e, i)).collect();
    e.record_lapse(LapseMode::Quality);
    let mut on = Vec::new();
    for i in 0..n {
        on.push(stroke(&mut e, i + n));
        e.lapse().settle();
    }
    let middle = |mut v: Vec<Duration>| {
        v.sort();
        v[v.len() / 2]
    };
    let (without, with) = (middle(off.iter().map(|t| t.0).collect()), middle(on.iter().map(|t| t.0).collect()));
    let taken = middle(on.iter().map(|t| t.1).collect());
    let idle = middle(off.iter().map(|t| t.1).collect());
    let frames = e.lapse().frames();
    let each = e.lapse().bytes() / frames;
    println!(
        "a stroke on {w} x {h}: {without:?} without, {with:?} with; the hand-over {taken:?} (off: {idle:?}); \
         {frames} frames of {each} bytes on average"
    );
    assert_eq!(frames, n as usize);
    assert!(taken * 5 < with, "the hand-over takes {taken:?} beside a stroke's {with:?}");
    assert!(each < 300_000, "{each} bytes a frame");
}

#[test]
fn a_canvas_drawn_on_faster_than_frames_are_made_keeps_few_waiting() {
    let mut l = Lapse::default();
    l.set_mode(LapseMode::Quality);
    let mut r = page(2000, 1500);
    for i in 0..200 {
        fill(&mut r, (i * 9, 0, i * 9 + 9, 900), RED);
        l.take(u64::from(i) + 1, &r);
        assert!(l.shared.line.lock().waiting.len() <= WAITING);
    }
    l.settle();
    let f = l.shared.film.lock().frames.clone();
    let px = shown(&f, f.len() - 1);
    let at = |x: usize, y: usize| px[(y * 1280 + x) * 3 + 1];
    assert!(at(1100, 300) < 60 && at(1100, 800) > 240, "the last one shows the canvas as it ended");
}
