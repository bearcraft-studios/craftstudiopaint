use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::{Document, LayerKind};
use craftstudiopaint_engine::scene3d::{Follow, Primitive, Scene, V3};

#[test]
fn a_3d_layer_goes_through_a_clip_and_back() {
    let mut doc = Document::new(300, 200, 72);
    let mut s = Scene::default();
    s.add(Primitive::Cube);
    let i = s.add(Primitive::Pyramid);
    s.objects[i].position = V3::new(120.0, 0.0, 0.0);
    s.objects[i].divisions = 5;
    s.camera.orbit(15.0, 5.0);
    s.picked.clear();
    // everything the settings and the object list change is kept too
    let plane = s.add(Primitive::Plane);
    s.picked.clear();
    s.objects[plane].follow = Follow::Horizontal;
    s.objects[plane].selectable = false;
    s.objects[i].locked = true;
    s.camera.set_perspective(48.0, true);
    s.camera.roll = -20.0;
    s.camera.locked = true;
    s.light.second.visible = true;
    s.light.second.colour = Rgba::new(1.0, 0.5, 0.25, 1.0);
    s.light.second.locked = true;
    s.light.ambient_visible = false;
    let id = doc.add_3d(None, s.clone());
    let bytes = super::write(&doc, id);
    let (back, _, _) = super::read(&bytes).unwrap();
    let l = back.all().into_iter().find(|l| l.kind == LayerKind::Model3D).expect("a 3D layer read back");
    assert_eq!(l.scene.as_deref(), Some(&s));
    // its picture goes too (what other readers show)
    let was = &doc.layer(id).unwrap().pixels;
    for (x, y) in [(150, 100), (10, 10), (200, 120)] {
        let (a, b) = (was.pixel(x, y), l.pixels.pixel(x, y));
        assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1), "({x}, {y}): {a:?} {b:?}");
    }
    assert!(!l.pixels.is_clear());
    // written again, it is still the same space
    let again = super::write(&back, l.id);
    let (third, _, _) = super::read(&again).unwrap();
    assert!(third.all().iter().any(|l| l.scene.as_deref() == Some(&s)));
}
