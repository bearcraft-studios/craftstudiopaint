//! Balloon layers drawn tile by tile: to the bit what working the box round all of them out at once gave, at a
//! fraction of it; and the curves of balloons laid point by point.

use std::time::Instant;

use super::*;
use crate::rulers::quadratic_path;

/// The way before: the distance to each outline over the box round all the balloons, one after the other.
fn by_box(balloons: &[Balloon], width: u32, height: u32) -> Raster {
    let mut r = Raster::new(width, height);
    let Some(all) = balloons
        .iter()
        .filter_map(Balloon::bounds)
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
    else {
        return r;
    };
    let b = (
        (all.0.floor() as i32).max(0),
        (all.1.floor() as i32).max(0),
        (all.2.ceil() as i32 + 1).min(width as i32),
        (all.3.ceil() as i32 + 1).min(height as i32),
    );
    if b.0 >= b.2 || b.1 >= b.3 {
        return r;
    }
    // the merged signed distance and which balloon each pixel's nearest outline is
    let mut sd = Field::new(b.0, b.1, b.2, b.3, f32::INFINITY);
    let mut owner = Field::new(b.0, b.1, b.2, b.3, -1.0);
    for (i, bl) in balloons.iter().enumerate() {
        let reach = bl.line * 0.75 + 2.0;
        let mut parts = vec![bl.outline()];
        parts.extend(bl.tails.iter().filter(|t| !t.thought).map(|t| wedge(&t.points, t.bend, t.width)));
        for poly in parts.iter().filter(|p| p.len() >= 3) {
            let d = signed_distance(poly, b, reach);
            for (k, v) in d.v.iter().enumerate() {
                if let (Some(s), Some(o)) = (sd.v.get_mut(k), owner.v.get_mut(k))
                    && *v < *s
                {
                    *s = *v;
                    *o = i as f32;
                }
            }
        }
    }
    for y in b.1..b.3 {
        for x in b.0..b.2 {
            let (Some(d), Some(o)) = (sd.get(x, y), owner.get(x, y)) else { continue };
            let Some(bl) = (o >= 0.0).then(|| balloons.get(o as usize)).flatten() else { continue };
            if !d.is_finite() && d > 0.0 {
                continue;
            }
            if bl.draw_fill {
                let cover = (0.5 - d).clamp(0.0, 1.0);
                lay(&mut r, x, y, bl.fill_colour, cover * bl.fill_opacity.clamp(0.0, 1.0));
            }
            if bl.draw_line && d.is_finite() {
                let mut half = bl.line / 2.0;
                if bl.rough {
                    // measured on the rough balloon: its ink 4.7 px wide on average, varying by
                    // 1.0 px over about 17 px of outline
                    half *= 1.16 + 0.6 * value_noise(x as f32 / 18.0, y as f32 / 18.0, 0x5EED);
                }
                lay(&mut r, x, y, bl.line_colour, band(d, half, bl.edge));
            }
        }
    }
    // the thought tails' bubbles, each its own fill and line, over the balloons
    for bl in balloons {
        for t in bl.tails.iter().filter(|t| t.thought) {
            for (c, w, h) in thought_bubbles(&t.points, t.width) {
                let poly = ellipse_points(c, w / 2.0, h / 2.0);
                let m = bl.line / 2.0 + 2.0;
                let bb = (
                    ((c.x - w / 2.0 - m).floor() as i32).max(0),
                    ((c.y - h / 2.0 - m).floor() as i32).max(0),
                    ((c.x + w / 2.0 + m).ceil() as i32).min(width as i32),
                    ((c.y + h / 2.0 + m).ceil() as i32).min(height as i32),
                );
                if bb.0 >= bb.2 || bb.1 >= bb.3 {
                    continue;
                }
                let d = signed_distance(&poly, bb, bl.line * 0.75 + 2.0);
                for y in bb.1..bb.3 {
                    for x in bb.0..bb.2 {
                        let Some(v) = d.get(x, y) else { continue };
                        if bl.draw_fill {
                            lay(&mut r, x, y, bl.fill_colour, (0.5 - v).clamp(0.0, 1.0) * bl.fill_opacity);
                        }
                        if bl.draw_line && v.is_finite() {
                            lay(&mut r, x, y, bl.line_colour, band(v, bl.line / 2.0, bl.edge));
                        }
                    }
                }
            }
        }
    }
    r.drop_clear_tiles();
    r
}

/// Balloons of every shape scattered over `w` × `h` (some past its edges), `n` of them.
fn scattered(n: usize, w: f32, h: f32, seed: u64) -> Vec<Balloon> {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut r = move |a: f32, b: f32| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        a + (b - a) * ((state >> 40) as f32 / (1u64 << 24) as f32)
    };
    (0..n)
        .map(|i| {
            let c = Vec2::new(r(-0.02, 1.02) * w, r(-0.02, 1.02) * h);
            let size = Vec2::new(r(20.0, 150.0), r(15.0, 110.0));
            let (from, to) = (c - size, c + size);
            let around = |k: usize, m: usize, far: f32| {
                let a = std::f32::consts::TAU * k as f32 / m as f32;
                Vec2::new(c.x + size.x * far * a.cos(), c.y + size.y * far * a.sin())
            };
            let shape = match i % 6 {
                0 => BalloonShape::Box { from, to, round: r(0.0, 1.0), ellipse: false },
                1 => BalloonShape::Box { from, to, round: 0.0, ellipse: true },
                2 => BalloonShape::Curve((0..7).map(|k| around(k, 7, r(0.5, 1.1))).collect()),
                // (crossing itself: inside by turns)
                3 => BalloonShape::Path((0..5).map(|k| around(k * 2, 5, 1.0)).collect()),
                4 => editable(&BalloonShape::Box { from, to, round: 1.0, ellipse: false }),
                _ => BalloonShape::Curved {
                    kind: CurveKind::Spline,
                    points: (0..6).map(|k| CurvePoint::new(around(k, 6, r(0.6, 1.0)), k % 3 == 0)).collect(),
                },
            };
            let colour = |a: f32, b: f32, c: f32, d: f32| Rgba::new(a, b, c, d);
            let mut b = Balloon::new(
                shape,
                [0.1, 2.0, 5.0, 7.3, 40.0][i % 5],
                colour(r(0.0, 1.0), r(0.0, 1.0), 0.2, if i % 4 == 0 { 0.6 } else { 1.0 }),
                colour(1.0, r(0.0, 1.0), r(0.0, 1.0), 1.0),
            );
            b.edge = balloon_edge((i % 4) as u8);
            b.rough = i % 7 == 3;
            b.draw_fill = i % 11 != 5;
            b.draw_line = i % 13 != 6;
            b.fill_opacity = if i % 5 == 2 { 0.4 } else { 1.0 };
            for t in 0..i % 3 {
                b.tails.push(Tail {
                    points: vec![
                        c,
                        c + Vec2::new(r(-200.0, 200.0), r(-160.0, 160.0)),
                        c + Vec2::new(r(-200.0, 200.0), 170.0),
                    ],
                    bend: [TailBend::Straight, TailBend::Polyline, TailBend::Spline][(i + t) % 3],
                    width: r(5.0, 60.0),
                    thought: i % 4 == 1,
                });
            }
            b
        })
        .collect()
}

#[test]
fn a_balloon_layer_drawn_tile_by_tile_is_what_the_whole_box_at_once_gave() {
    for (n, w, h, seed) in [(1, 300, 200, 5), (2, 640, 512, 6), (9, 700, 500, 7), (24, 1000, 777, 8), (40, 500, 400, 9)]
    {
        let balloons = scattered(n, w as f32, h as f32, seed);
        let (new, old) = (render_balloons(&balloons, w, h), by_box(&balloons, w, h));
        assert!(!new.is_clear());
        assert!(new == old, "{n} balloons on {w} x {h}");
    }
    // none, and one off the canvas
    assert!(render_balloons(&[], 100, 100).is_clear());
    let mut off = scattered(1, 300.0, 200.0, 3);
    off[0] = off[0].moved(Vec2::new(9000.0, 0.0));
    assert!(render_balloons(&off, 300, 200).is_clear());
}

/// A page's balloons, one in each cell of a grid `across` wide.
fn page(across: usize, w: f32, h: f32) -> Vec<Balloon> {
    let cell = Vec2::new(w / across as f32, h / across as f32);
    (0..across * across)
        .map(|i| {
            let c = Vec2::new((i % across) as f32 + 0.5, (i / across) as f32 + 0.5);
            let c = Vec2::new(c.x * cell.x, c.y * cell.y);
            let (from, to) = (c - cell * 0.3, c + cell * 0.3);
            let mut b = Balloon::new(
                BalloonShape::Box { from, to, round: 1.0, ellipse: i % 2 == 1 },
                5.0,
                Rgba::BLACK,
                Rgba::WHITE,
            );
            b.tails.push(Tail {
                points: vec![c, c + cell * 0.45],
                bend: TailBend::Straight,
                width: 20.0,
                thought: false,
            });
            b
        })
        .collect()
}

#[test]
fn a_page_of_balloons_costs_a_quarter_of_the_whole_boxes_at_the_most() {
    let balloons = page(4, 1500.0, 2000.0);
    let time = |f: &dyn Fn() -> Raster| {
        (0..2)
            .map(|_| {
                let t = Instant::now();
                assert!(!f().is_clear());
                t.elapsed()
            })
            .min()
            .unwrap()
    };
    let old = time(&|| by_box(&balloons, 1500, 2000));
    let new = time(&|| render_balloons(&balloons, 1500, 2000));
    println!("16 balloons on 1500 x 2000: the whole box {old:?}, tile by tile {new:?}");
    assert!(new * 4 < old, "{new:?} of {old:?}");
}

#[test]
fn a_curve_balloon_runs_where_the_measured_one_does() {
    // measured: a curve balloon's five points, and the middle of its line's ink a quarter, half and three
    // quarters of the way along each piece
    let pts = [(250.0, 850.0), (450.0, 800.0), (600.0, 900.0), (500.0, 1050.0), (300.0, 1000.0)];
    let ink = [
        (282.4, 824.2),
        (334.3, 806.6),
        (394.1, 798.1),
        (501.6, 812.1),
        (548.5, 834.3),
        (583.6, 864.4),
        (597.6, 940.8),
        (576.2, 986.3),
        (541.8, 1026.3),
        (451.4, 1057.4),
        (396.5, 1048.5),
        (343.3, 1027.8),
        (266.9, 965.4),
        (244.4, 924.2),
        (237.2, 883.5),
    ];
    let line = outline(&BalloonShape::Curve(pts.iter().map(|p| Vec2::new(p.0, p.1)).collect()));
    let away = |p: Vec2| {
        let ends = line.iter().zip(line.iter().skip(1).chain(line.first()));
        ends.map(|(a, b)| {
            let (ab, ap) = (*b - *a, p - *a);
            let t = (ap.dot(ab) / ab.dot(ab).max(1e-9)).clamp(0.0, 1.0);
            p.distance(*a + ab * t)
        })
        .fold(f32::INFINITY, f32::min)
    };
    for (x, y) in ink {
        assert!(away(Vec2::new(x, y)) < 0.25, "({x}, {y}): {} px off", away(Vec2::new(x, y)));
    }
}

#[test]
fn a_corner_breaks_the_curve_and_the_other_kinds_follow_their_handles() {
    let v = Vec2::new;
    let square = [v(100.0, 100.0), v(300.0, 100.0), v(300.0, 300.0), v(100.0, 300.0)];
    // all corners: straight sides
    let spline = |corner: bool| -> Vec<CurvePoint> { square.iter().map(|p| CurvePoint::new(*p, corner)).collect() };
    let sharp = curve_line(CurveKind::Spline, &spline(true), true);
    assert!(sharp.iter().all(|p| {
        let near = |a: f32| (a - 100.0).abs() < 0.01 || (a - 300.0).abs() < 0.01;
        near(p.x) || near(p.y)
    }));
    assert_eq!(curve_line(CurveKind::Spline, &spline(false), true), closed_spline(&square));
    // one corner: its own two pieces leave it straight for the next point's sake, and it stays put
    let mut one = spline(false);
    one[1].corner = true;
    let line = curve_line(CurveKind::Spline, &one, true);
    assert!(line.contains(&square[1]) && line != closed_spline(&square));
    // open: from the first point to the last, no way back
    let open = curve_line(CurveKind::Spline, &spline(false), false);
    assert_eq!((open.first(), open.last()), (Some(&square[0]), Some(&square[3])));
    assert!(open.iter().all(|p| p.x > 150.0 || p.y < 110.0 || p.y > 290.0), "nothing down the open side");
    // a quadratic piece runs as the ruler of its three points does
    let q = CurvePoint { at: square[0], handles: [Some(square[1]), None], corner: false };
    let line = curve_line(CurveKind::Quadratic, &[q, CurvePoint::new(square[2], false)], false);
    let ruler = quadratic_path(&square[..3]);
    assert!(ruler.iter().all(|r| line.iter().any(|p| p.distance(*r) < 1.0)));
}

#[test]
fn an_edited_curve_keeps_its_kind_and_its_corners() {
    let v = Vec2::new;
    let points = vec![
        CurvePoint { at: v(50.0, 50.0), handles: [Some(v(90.0, 20.0)), Some(v(130.0, 30.0))], corner: false },
        CurvePoint { at: v(150.0, 60.0), handles: [Some(v(170.0, 90.0)), Some(v(150.0, 130.0))], corner: true },
        CurvePoint { at: v(90.0, 150.0), handles: [Some(v(40.0, 150.0)), Some(v(20.0, 80.0))], corner: false },
    ];
    let b = Balloon::new(BalloonShape::Curved { kind: CurveKind::Cubic, points }, 5.0, Rgba::BLACK, Rgba::WHITE);
    assert_eq!(b.controls(), [v(50.0, 50.0), v(150.0, 60.0), v(90.0, 150.0)]);
    let BalloonShape::Curved { kind, points } = b.with_control_moved(1, v(160.0, 65.0)).shape else { panic!() };
    assert_eq!((kind, points[1].at, points[1].corner), (CurveKind::Cubic, v(160.0, 65.0), true));
    // both its handles went along, the others' stayed
    assert_eq!((points[1].handles[0], points[0].handles[1]), (Some(v(180.0, 95.0)), Some(v(140.0, 35.0))));
    assert_eq!((points[0].handles[0], points[1].handles[1]), (Some(v(90.0, 20.0)), Some(v(150.0, 130.0))));
    let moved = b.moved(v(10.0, 0.0));
    assert!(matches!(&moved.shape, BalloonShape::Curved { points, .. } if points[2].handles[1] == Some(v(30.0, 80.0))));
}

#[test]
fn a_balloon_layer_drawn_anew_changes_only_the_tiles_it_differs_in() {
    let mut balloons = page(3, 900.0, 900.0);
    let was = render_balloons(&balloons, 900, 900);
    let same = render_balloons(&balloons, 900, 900).in_place_of(&was);
    assert_eq!(same.stamp(), was.stamp(), "nothing changed");
    balloons[0] = balloons[0].moved(Vec2::new(8.0, 3.0));
    let anew = render_balloons(&balloons, 900, 900);
    let now = anew.clone().in_place_of(&was);
    assert!(now == anew);
    let changed = now.changed_since(was.stamp()).map(Iterator::count);
    assert!(changed.is_some_and(|n| n > 0 && n <= 36), "{changed:?} tiles of {}", 15 * 15);
}
