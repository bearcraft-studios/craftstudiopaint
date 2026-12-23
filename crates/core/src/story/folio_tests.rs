//! A work's page numbers: kept in its management file, where they stand on a page, on what an
//! export takes.

use super::super::{Binding, PageSetup, read_cmc};
use super::*;

fn setup() -> PageSetup {
    PageSetup {
        canvas: (100.0, 140.0),
        dpi: 254,
        trim: (80.0, 110.0),
        bleed: 5.0,
        inner: (60.0, 90.0),
        expression: 0,
        paper: true,
    }
}

/// Left bound, page 1 on the right, so an even page is a left one.
fn work(count: u32, spreads: bool) -> Work {
    Work::new("Comic", setup(), Binding::Left, Side::Right, count, spreads)
}

fn all_set() -> Folio {
    Folio {
        start: 11,
        white: true,
        edged: true,
        edge: Length { value: 1.5, unit: 5 },
        shown: true,
        place: 3,
        before: "- ".into(),
        after: " -".into(),
        gap: (Length { value: 0.4, unit: 1 }, Length::of_mm(2.0)),
        font: "Some Face".into(),
        postscript: Some("SomeFace-Regular".into()),
        size: 12.5,
        blind: true,
        number: true,
        number_start: 7,
        number_place: 2,
    }
}

#[test]
fn a_new_works_numbers_are_as_measured_and_all_of_them_come_back_from_its_file() {
    let mut w = work(2, false);
    let l = read_cmc(&w.cmc_bytes()).unwrap();
    assert_eq!(l.folio, Folio::default());
    let f = &l.folio;
    assert_eq!((f.start, f.place, f.size, f.font.as_str(), f.shown), (1, 5, 9.0, "Tahoma", false));
    assert_eq!((f.gap.0.mm(600), f.gap.1.mm(600), f.edge.mm(600)), (5.0, 0.0, 0.3));
    w.folio = all_set();
    let bytes = w.cmc_bytes();
    assert_eq!(read_cmc(&bytes).unwrap().folio, w.folio);
    // changed over a file read: only the changed ones, in the units it had
    w.keep_cmc(&bytes);
    w.folio.start = 3;
    let (again, whole) = w.cmc();
    assert!(whole);
    assert_eq!(read_cmc(&again).unwrap().folio, Folio { start: 3, ..all_set() });
}

#[test]
fn lengths_read_in_every_unit_the_file_keeps() {
    let mm = |value: f64, unit: i64| Length { value, unit }.mm(254);
    assert_eq!([mm(1.0, 1), mm(2.0, 2), mm(1.0, 3)], [10.0, 2.0, 25.4]);
    assert!((mm(72.0, 5) - 25.4).abs() < 1e-9 && (mm(10.0, 0) - 1.0).abs() < 1e-9);
}

/// A mark's box, canvas pixels.
fn boxed(m: &Mark) -> [f32; 4] {
    m.text.bounds(254)
}

#[test]
fn a_folio_stands_by_the_inner_border_at_each_of_its_places() {
    // 10 px a millimetre: the inner border from 200 to 800 across, 250 to 1150 down
    let mut w = work(4, false);
    w.folio.shown = true;
    let near = |a: f32, b: f32| (a - b).abs() < 1.0;
    // the foot's middle, 5 mm under it, on every page alike
    for (i, n) in [(0, "1"), (1, "2"), (3, "4")] {
        let marks = w.marks(i, 1000, 1400, 254);
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].text.text, n);
        let [x0, y0, x1, _] = boxed(&marks[0]);
        assert!(near((x0 + x1) / 2.0, 500.0) && near(y0, 1200.0), "{x0} {x1} {y0}");
    }
    // page 1 is a right page: its gutter on its left; page 2 a left one
    w.folio.gap = (Length::of_mm(5.0), Length::of_mm(1.0));
    for (place, right_page, left_page) in [(1, true, false), (3, false, true), (4, true, false), (6, false, true)] {
        w.folio.place = place;
        for (i, at_left) in [(0, right_page), (1, left_page)] {
            let [x0, y0, x1, y1] = boxed(&w.marks(i, 1000, 1400, 254)[0]);
            assert!(if at_left { near(x0, 190.0) } else { near(x1, 810.0) }, "place {place} page {i}: {x0} {x1}");
            assert!(if place <= 3 { near(y1, 200.0) } else { near(y0, 1200.0) }, "place {place}: {y0} {y1}");
        }
    }
    // the number goes on from its start, with what stands round it
    w.folio.start = 11;
    (w.folio.before, w.folio.after) = ("<".into(), ">".into());
    assert_eq!(w.marks(3, 1000, 1400, 254)[0].text.text, "<14>");
}

#[test]
fn a_spread_has_a_folio_on_each_page_and_a_cover_none() {
    let mut w = work(4, true);
    w.folio.shown = true;
    w.folio.place = 6;
    let marks = w.marks(1, 2000, 1400, 254);
    assert_eq!(marks.iter().map(|m| m.text.text.as_str()).collect::<Vec<_>>(), ["2", "3"]);
    let (a, b) = (boxed(&marks[0]), boxed(&marks[1]));
    // the outside: the left page's left, the right page's right
    assert!((a[0] - 200.0).abs() < 1.0 && (b[2] - 1800.0).abs() < 1.0, "{a:?} {b:?}");
    // bound on the right page 2 is the spread's right one
    let mut w = Work::new("Comic", setup(), Binding::Right, Side::Left, 4, true);
    w.folio.shown = true;
    let marks = w.marks(1, 2000, 1400, 254);
    assert!(marks[0].text.text == "2" && boxed(&marks[0])[0] > 1000.0);
    // the cover's four pages carry none, the body between them goes on counting
    let mut w = Work::new_covered("Comic", setup(), Binding::Left, 6, false);
    w.folio.shown = true;
    let shown: Vec<Vec<String>> =
        (0..6).map(|i| w.marks(i, 1000, 1400, 254).into_iter().map(|m| m.text.text).collect()).collect();
    let none: Vec<String> = Vec::new();
    assert_eq!(shown, [none.clone(), none.clone(), vec!["3".into()], vec!["4".into()], none.clone(), none]);
}

#[test]
fn the_blind_folio_stands_by_the_gutter_and_the_story_number_outside_the_bleed() {
    let mut w = work(2, false);
    (w.folio.blind, w.folio.number) = (true, true);
    // the trim from 100 to 900 across, 150 to 1250 down, the bleed 50 round it
    let one = w.marks(0, 1000, 1400, 254);
    let two = w.marks(1, 1000, 1400, 254);
    assert_eq!(one.iter().map(|m| m.story).collect::<Vec<_>>(), [false, true]);
    assert!(boxed(&one[0])[0] >= 100.0 && boxed(&one[0])[2] < 200.0, "{:?}", boxed(&one[0]));
    assert!(boxed(&two[0])[2] <= 900.0 && boxed(&two[0])[0] > 800.0, "{:?}", boxed(&two[0]));
    for m in [&one[1], &two[1]] {
        let b = boxed(m);
        assert!(b[1] > 1300.0 && (b[2] - 900.0).abs() < 1.0, "{b:?}");
    }
    w.folio.number_place = 1;
    assert!((boxed(&w.marks(0, 1000, 1400, 254)[1])[0] - 100.0).abs() < 1.0);
}

#[test]
fn the_numbers_lie_over_a_page_an_export_takes_where_they_are_marked() {
    let mut w = work(1, false);
    w.folio.shown = true;
    let (doc, _) = w.document(0).unwrap();
    assert_eq!((doc.width, doc.height), (1000, 1400));
    let dark = |d: &Document| {
        let r = crate::files::flattened(d);
        let mut box_ = [u32::MAX, u32::MAX, 0, 0];
        for y in 0..1400 {
            for x in 0..1000 {
                if r.pixel(x, y)[0] < 128 {
                    box_ = [box_[0].min(x), box_[1].min(y), box_[2].max(x), box_[3].max(y)];
                }
            }
        }
        box_
    };
    assert_eq!(dark(&doc)[2], 0, "a blank page");
    let with = w.numbered(0, &doc, true, true);
    assert_eq!(with.layers.len(), doc.layers.len() + 1);
    let ink = dark(&with);
    let b = boxed(&w.marks(0, 1000, 1400, 254)[0]).map(|v| v as u32);
    assert!(ink[0] + 2 >= b[0] && ink[2] <= b[2] + 2 && ink[1] >= b[1] && ink[3] <= b[3] + 2, "{ink:?} in {b:?}");
    assert!(ink[3] > ink[1] + 10, "digits, not a speck: {ink:?}");
    // asked to stay away, it does
    assert_eq!(w.numbered(0, &doc, false, true).layers.len(), doc.layers.len());
    // white digits with their line: the line black, so the dark box is wider than the digits'
    w.folio.white = true;
    assert_eq!(dark(&w.numbered(0, &doc, true, true))[2], 0, "white on white");
    w.folio.edged = true;
    let edged = dark(&w.numbered(0, &doc, true, true));
    assert!(edged[0] < ink[0] && edged[3] > ink[3], "{edged:?} round {ink:?}");
}
