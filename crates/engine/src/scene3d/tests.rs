use super::*;
use crate::geom::Vec2;

fn close(a: V3, b: V3, tol: f32) -> bool {
    (a - b).length() <= tol
}

fn cube_scene() -> Scene {
    let mut s = Scene::default();
    s.add(Primitive::Cube);
    s
}

#[test]
fn the_camera_stands_round_its_focal_point_and_back() {
    let mut c = Camera::default();
    let p = c.position();
    assert!(((p - c.focus).length() - c.distance).abs() < 1e-3);
    let mut d = c.clone();
    d.yaw = 0.0;
    d.pitch = 0.0;
    d.set_position(p);
    assert!((d.yaw - c.yaw).abs() < 1e-3 && (d.pitch - c.pitch).abs() < 1e-3 && (d.distance - c.distance).abs() < 1e-2);
    // from the front: looking down -z, right is +x, up is +y
    c.apply(&CAMERA_PRESETS[0]);
    let (f, r, u) = c.basis();
    assert!(close(f, V3::new(0.0, 0.0, -1.0), 1e-5) && close(r, V3::new(1.0, 0.0, 0.0), 1e-5));
    assert!(close(u, V3::new(0.0, 1.0, 0.0), 1e-5));
    // rolled a quarter: right becomes up
    c.roll = 90.0;
    let (_, r, _) = c.basis();
    assert!(close(r, V3::new(0.0, 1.0, 0.0), 1e-5), "{r:?}");
}

#[test]
fn orbit_pan_and_dolly_keep_to_their_limits() {
    let mut c = Camera::default();
    c.orbit(0.0, 500.0);
    assert_eq!(c.pitch, PITCH_LIMIT);
    c.orbit(400.0, 0.0);
    assert!(c.yaw > -180.0 && c.yaw <= 180.0);
    let before = c.focus;
    let (_, r, _) = c.basis();
    c.pan(10.0, 0.0);
    assert!(close(c.focus - before, r * 10.0, 1e-3));
    c.dolly(1e-9);
    assert_eq!(c.distance, DISTANCE_RANGE.0);
    c.dolly(f32::NAN);
    assert_eq!(c.distance, DISTANCE_RANGE.0);
}

#[test]
fn the_focal_point_shows_in_the_middle_and_rays_go_back_through_points() {
    for projection in [Projection::Perspective, Projection::Parallel] {
        let mut s = cube_scene();
        s.camera.projection = projection;
        let shot = s.shot(800, 600);
        let m = shot.project(s.camera.focus).unwrap();
        assert!((m.x - 400.0).abs() < 1e-3 && (m.y - 300.0).abs() < 1e-3);
        let p = V3::new(30.0, 80.0, -20.0);
        let at = shot.project(p).unwrap();
        let (o, d) = shot.ray(at);
        // the ray passes through p: the distance from p to the line is (almost) nothing
        let off = (p - o) - d * (p - o).dot(d);
        assert!(off.length() < 1e-2, "{projection:?} {off:?}");
    }
    // a point behind the camera doesn't show in perspective
    let s = cube_scene();
    let behind = s.camera.position() + (s.camera.position() - s.camera.focus);
    assert!(s.shot(800, 600).project(behind).is_none());
}

#[test]
fn closed_primitives_face_out_and_stand_on_the_ground() {
    for shape in [Primitive::Cube, Primitive::Sphere, Primitive::Prism, Primitive::Pyramid] {
        for div in [shape.divisions_range().0, shape.default_divisions(), 16] {
            let m = Mesh::of(shape, div);
            assert!(!m.tris.is_empty());
            let lowest = m.points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
            assert!(lowest.abs() < 1e-3, "{shape:?} stands at {lowest}");
            let centre = V3::new(0.0, 50.0, 0.0);
            for t in &m.tris {
                let [a, b, c] = t.map(|k| m.points[k as usize]);
                let n = (b - a).cross(c - a);
                if n.length() < 1e-6 {
                    continue;
                }
                let mid = (a + b + c) * (1.0 / 3.0);
                assert!(n.dot(mid - centre) > 0.0, "{shape:?}/{div}: a triangle faces in");
                assert!(
                    t.iter().all(|&k| m.normals[k as usize].dot(n.unit()) > 0.0),
                    "{shape:?}: normal against its face"
                );
            }
        }
    }
    assert_eq!(Mesh::of(Primitive::Cube, 1).tris.len(), 12);
    assert_eq!(Mesh::of(Primitive::Pyramid, 4).tris.len(), 4 + 2);
    assert_eq!(Mesh::of(Primitive::Polygon, 6).tris.len(), 4);
}

#[test]
fn an_object_placed_turned_and_scaled() {
    let mut o = Object3D::new(Primitive::Cube);
    o.position = V3::new(10.0, 0.0, 0.0);
    o.rotation = V3::new(0.0, 90.0, 0.0);
    o.scale = V3::new(2.0, 1.0, 1.0);
    // its own +x (scaled twice) turned a quarter about the upright points to -z
    assert!(close(o.place(V3::new(50.0, 0.0, 0.0)), V3::new(10.0, 0.0, -100.0), 1e-3));
    assert!(close(o.middle(), V3::new(10.0, 50.0, 0.0), 1e-3));
}

#[test]
fn a_cube_is_drawn_lit_and_clear_round_it() {
    let s = cube_scene();
    let r = s.render(400, 300);
    let mid = r.pixel(200, 150);
    assert_eq!(mid[3], 255, "the cube covers the middle");
    assert_eq!(r.pixel(2, 2), [0; 4], "nothing in the corner");
    // three faces show, each lit differently: their colours differ
    let shot = s.shot(400, 300);
    let o = &s.objects[0];
    let face = |p: V3| {
        let q = shot.project(o.place(p)).unwrap();
        r.pixel(q.x as u32, q.y as u32)
    };
    let (top, front, side) =
        (face(V3::new(0.0, 100.0, 0.0)), face(V3::new(0.0, 50.0, 50.0)), face(V3::new(50.0, 50.0, 0.0)));
    assert!(top[3] == 255 && front[3] == 255 && side[3] == 255);
    assert!(top != front && front != side && top != side, "{top:?} {front:?} {side:?}");
    // edges are smoothed: some pixel is partly covered
    assert!((0..300).any(|y| (0..400).any(|x| {
        let a = r.pixel(x, y)[3];
        a > 0 && a < 255
    })));
}

#[test]
fn the_nearer_object_hides_the_one_behind_and_is_the_one_picked() {
    let mut s = Scene::default();
    s.camera.apply(&CAMERA_PRESETS[0]);
    // (the one in front added first, so drawing in order alone would show the other)
    let front = s.add(Primitive::Sphere);
    s.objects[front].colour = Rgba::new(1.0, 0.0, 0.0, 1.0);
    let back = s.add(Primitive::Cube);
    s.objects[back].position = V3::new(0.0, 0.0, -150.0);
    s.objects[back].colour = Rgba::new(0.0, 0.0, 1.0, 1.0);
    let r = s.render(400, 300);
    let p = r.pixel(200, 150);
    assert!(p[0] > 0 && p[2] == 0, "red in front: {p:?}");
    assert_eq!(s.pick(400, 300, Vec2::new(200.0, 150.0)), Some(front));
    assert_eq!(s.pick(400, 300, Vec2::new(1.0, 1.0)), None);
    // hidden, the sphere lets the cube be picked and seen
    s.objects[front].visible = false;
    assert_eq!(s.pick(400, 300, Vec2::new(200.0, 150.0)), Some(back));
    assert!(s.render(400, 300).pixel(200, 150)[2] > 0);
}

#[test]
fn a_camera_inside_an_object_draws_without_breaking() {
    let mut s = cube_scene();
    s.camera.distance = 20.0;
    s.camera.focus = V3::new(0.0, 50.0, 0.0);
    let r = s.render(128, 96);
    // the faces round the camera fill the view, cut at the near plane
    assert_eq!(r.pixel(64, 48)[3], 255);
}

#[test]
fn a_parallel_camera_draws_the_same_size_at_any_distance() {
    let mut s = cube_scene();
    s.camera.projection = Projection::Parallel;
    let count = |s: &Scene| {
        let r = s.render(200, 200);
        (0..200).flat_map(|y| (0..200).map(move |x| (x, y))).filter(|&(x, y)| r.pixel(x, y)[3] > 127).count()
    };
    let near = count(&s);
    s.camera.distance *= 3.0;
    assert!(count(&s).abs_diff(near) <= near / 100, "the same size from further");
    s.camera.projection = Projection::Perspective;
    let p_near = count(&s);
    s.camera.distance *= 2.0;
    assert!(count(&s) < p_near / 2);
}

#[test]
fn the_light_follows_the_camera() {
    let mut s = cube_scene();
    let before = s.light_way();
    s.camera.orbit(90.0, 0.0);
    assert!(!close(s.light_way(), before, 1e-3));
    s.light.follows_camera = false;
    let fixed = s.light_way();
    s.camera.orbit(90.0, 0.0);
    assert!(close(s.light_way(), fixed, 1e-6));
}

/// Three different primitives, seen askew, the camera rolled a little.
fn uneven_scene() -> Scene {
    let mut s = cube_scene();
    s.objects[0].colour = Rgba::new(0.9, 0.3, 0.2, 1.0);
    let i = s.add(Primitive::Pyramid);
    s.objects[i].position = V3::new(110.0, 0.0, 30.0);
    let i = s.add(Primitive::Prism);
    s.objects[i].position = V3::new(-90.0, 0.0, -60.0);
    s.camera.roll = 10.0;
    s
}

/// How many pixels of `a` and `b` differ by more than 24 in a channel.
fn apart(a: &crate::raster::Raster, b: &crate::raster::Raster) -> usize {
    assert_eq!((a.width(), a.height()), (b.width(), b.height()));
    (0..a.height())
        .flat_map(|y| (0..a.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| a.pixel(x, y).iter().zip(b.pixel(x, y)).any(|(p, q)| p.abs_diff(q) > 24))
        .count()
}

#[test]
fn a_canvas_cut_stretched_turned_or_mirrored_takes_the_view_with_it() {
    use crate::canvas::{Turn, resampled, resized, turned};
    use crate::document::Document;
    let mut d = Document::new(300, 200, 72);
    let id = d.add_3d(None, uneven_scene());
    let covered = (0..200)
        .flat_map(|y| (0..300).map(move |x| (x, y)))
        .filter(|&(x, y)| d.layer(id).unwrap().pixels.pixel(x, y)[3] > 0)
        .count();
    assert!(covered > 6000, "{covered}");
    // drawn again from its space, the layer is what its picture became, edges aside
    let again = |mut t: Document, what: &str| {
        let was = t.layer(id).unwrap().pixels.clone();
        t.redraw(id);
        let n = apart(&was, &t.layer(id).unwrap().pixels);
        assert!(n * 50 < covered, "{what}: {n} of {covered} pixels moved");
        t
    };
    for turn in [Turn::Clockwise, Turn::Anticlockwise, Turn::Half, Turn::FlipHorizontal, Turn::FlipVertical] {
        let once = again(turned(&d, turn), &format!("{turn:?}"));
        // and one after another
        again(turned(&once, Turn::Clockwise), &format!("{turn:?}, clockwise"));
        again(turned(&once, Turn::FlipHorizontal), &format!("{turn:?}, mirrored"));
    }
    again(resized(&d, 220, 260, (0, 2)), "cut");
    // stretched: the same picture twice as large
    let big = resampled(&d, 600, 400, 144, crate::transform::Interp::Average);
    let (a, b) = (&d.layer(id).unwrap().pixels, &big.layer(id).unwrap().pixels);
    let n = (0..200)
        .flat_map(|y| (0..300).map(move |x| (x, y)))
        .filter(|&(x, y)| a.pixel(x, y)[3].abs_diff(b.pixel(x * 2, y * 2)[3]) > 200)
        .count();
    assert!(n * 50 < covered, "{n}");
}

#[test]
fn a_space_not_known_keeps_its_picture_through_a_change_of_resolution() {
    use crate::canvas::resampled;
    let mut d = crate::document::Document::new(100, 80, 72);
    let id = d.add_3d(None, cube_scene());
    d.layer_mut(id).unwrap().scene = Some(Box::new(Scene::foreign()));
    let big = resampled(&d, 200, 160, 144, crate::transform::Interp::Average);
    assert_eq!(big.layer(id).unwrap().pixels.pixel(100, 80)[3], 255);
}

#[test]
#[ignore = "a measurement: run in release with --nocapture"]
fn how_long_a_space_takes_to_draw() {
    let mut s = uneven_scene();
    s.camera.distance = 200.0;
    for (w, h) in [(1280, 800), (2894, 4093), (4960, 7016)] {
        let mut ms: Vec<f64> = (0..7)
            .map(|_| {
                let t = std::time::Instant::now();
                std::hint::black_box(s.render(w, h));
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        ms.sort_by(f64::total_cmp);
        println!("{w} x {h}: median {:.1} ms, worst {:.1} ms", ms[3], ms[6]);
    }
}
