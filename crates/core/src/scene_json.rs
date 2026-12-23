//! A 3D layer's space as JSON: kept in the project file and, in a `.clip`, in a table of this
//! app's own (see `clip::scene3d`). Read leniently: what is missing or out of range takes its
//! default.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::scene3d::{
    Camera, DISTANCE_RANGE, Frame, Light, Object3D, PERSPECTIVE_RANGE, PITCH_LIMIT, Primitive, Projection, Scene, V3,
};
use serde_json::{Value, json};

fn v3(v: V3) -> Value {
    json!([v.x, v.y, v.z])
}

fn v3_from(v: Option<&Value>, default: V3) -> V3 {
    let Some(a) = v.and_then(Value::as_array) else { return default };
    let at =
        |i: usize, d: f32| a.get(i).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).unwrap_or(d);
    V3::new(at(0, default.x), at(1, default.y), at(2, default.z))
}

fn rgba(c: Rgba) -> Value {
    json!([c.r, c.g, c.b, c.a])
}

fn rgba_from(v: Option<&Value>, default: Rgba) -> Rgba {
    let Some(a) = v.and_then(Value::as_array) else { return default };
    let at = |i: usize, d: f32| {
        a.get(i).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).map_or(d, |x| x.clamp(0.0, 1.0))
    };
    Rgba::new(at(0, default.r), at(1, default.g), at(2, default.b), at(3, default.a))
}

fn num(v: &Value, k: &str, default: f32) -> f32 {
    v.get(k).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).unwrap_or(default)
}

pub fn scene_json(s: &Scene) -> Value {
    if s.foreign {
        return json!({ "foreign": true });
    }
    let c = &s.camera;
    let l = &s.light;
    json!({
        "objects": s.objects.iter().map(|o| json!({
            "name": o.name,
            "shape": o.shape.name(),
            "divisions": o.divisions,
            "colour": rgba(o.colour),
            "position": v3(o.position),
            "rotation": v3(o.rotation),
            "scale": v3(o.scale),
            "visible": o.visible,
        })).collect::<Vec<_>>(),
        "camera": {
            "focus": v3(c.focus),
            "yaw": c.yaw,
            "pitch": c.pitch,
            "distance": c.distance,
            "roll": c.roll,
            "parallel": c.projection == Projection::Parallel,
            "perspective": c.perspective,
            "projectionScale": c.projection_scale,
        },
        "light": {
            "direction": v3(l.direction),
            "colour": rgba(l.colour),
            "intensity": l.intensity,
            "ambient": rgba(l.ambient),
            "ambientIntensity": l.ambient_intensity,
            "followsCamera": l.follows_camera,
        },
        "frame": s.frame.map(|f| json!({
            "centre": [f.centre.x, f.centre.y],
            "height": f.height,
            "mirror": f.mirror,
        })),
    })
}

pub fn scene_from(v: &Value) -> Option<Scene> {
    if !v.is_object() {
        return None;
    }
    if v.get("foreign").and_then(Value::as_bool) == Some(true) {
        return Some(Scene::foreign());
    }
    let objects = v
        .get("objects")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(object_from).collect())
        .unwrap_or_default();
    let mut camera = Camera::default();
    if let Some(c) = v.get("camera") {
        camera.focus = v3_from(c.get("focus"), camera.focus);
        camera.yaw = num(c, "yaw", camera.yaw);
        camera.pitch = num(c, "pitch", camera.pitch).clamp(-PITCH_LIMIT, PITCH_LIMIT);
        camera.distance = num(c, "distance", camera.distance).clamp(DISTANCE_RANGE.0, DISTANCE_RANGE.1);
        camera.roll = num(c, "roll", camera.roll);
        if c.get("parallel").and_then(Value::as_bool) == Some(true) {
            camera.projection = Projection::Parallel;
        }
        camera.perspective = num(c, "perspective", camera.perspective).clamp(PERSPECTIVE_RANGE.0, PERSPECTIVE_RANGE.1);
        camera.projection_scale = num(c, "projectionScale", camera.projection_scale).clamp(1.0, 1_000_000.0);
    }
    let mut light = Light::default();
    if let Some(l) = v.get("light") {
        light.direction = v3_from(l.get("direction"), light.direction);
        light.colour = rgba_from(l.get("colour"), light.colour);
        light.intensity = num(l, "intensity", light.intensity).clamp(0.0, 1.0);
        light.ambient = rgba_from(l.get("ambient"), light.ambient);
        light.ambient_intensity = num(l, "ambientIntensity", light.ambient_intensity).clamp(0.0, 1.0);
        light.follows_camera = l.get("followsCamera").and_then(Value::as_bool).unwrap_or(light.follows_camera);
    }
    let frame = v.get("frame").filter(|f| f.is_object()).and_then(|f| {
        let c = f.get("centre")?.as_array()?;
        let at = |i: usize| c.get(i).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite());
        Some(Frame {
            centre: craftstudiopaint_engine::geom::Vec2::new(at(0)?, at(1)?),
            height: num(f, "height", 1000.0).clamp(1.0, 1_000_000.0),
            mirror: f.get("mirror").and_then(Value::as_bool).unwrap_or(false),
        })
    });
    Some(Scene { objects, camera, light, frame, picked: None, foreign: false })
}

fn object_from(v: &Value) -> Option<Object3D> {
    let shape = Primitive::from_name(v.get("shape")?.as_str()?)?;
    let mut o = Object3D::new(shape);
    if let Some(n) = v.get("name").and_then(Value::as_str) {
        n.clone_into(&mut o.name);
    }
    let (lo, hi) = shape.divisions_range();
    o.divisions =
        v.get("divisions").and_then(Value::as_u64).map_or(o.divisions, |d| (d.min(u64::from(hi)) as u32).max(lo));
    o.colour = rgba_from(v.get("colour"), o.colour);
    o.position = v3_from(v.get("position"), o.position);
    o.rotation = v3_from(v.get("rotation"), o.rotation);
    let s = v3_from(v.get("scale"), o.scale);
    let keep = |x: f32| x.clamp(0.001, 1000.0);
    o.scale = V3::new(keep(s.x), keep(s.y), keep(s.z));
    o.visible = v.get("visible").and_then(Value::as_bool).unwrap_or(true);
    Some(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_space_goes_through_json_and_back() {
        let mut s = Scene::default();
        let i = s.add(Primitive::Prism);
        s.objects[i].divisions = 32;
        s.objects[i].position = V3::new(10.0, 0.0, -20.0);
        s.objects[i].rotation = V3::new(5.0, 45.0, 0.0);
        s.objects[i].scale = V3::new(1.0, 2.0, 1.0);
        s.objects[i].colour = Rgba::new(0.5, 0.25, 1.0, 1.0);
        s.add(Primitive::Sphere);
        s.camera.orbit(20.0, -10.0);
        s.camera.projection = Projection::Parallel;
        s.light.follows_camera = false;
        s.frame =
            Some(Frame { centre: craftstudiopaint_engine::geom::Vec2::new(12.5, 40.0), height: 480.0, mirror: true });
        let mut back = scene_from(&scene_json(&s)).unwrap();
        assert_eq!(back.picked, None);
        back.picked = s.picked;
        assert_eq!(back, s);
        // read leniently: nonsense takes defaults and limits
        let odd = json!({"objects": [{"shape": "cube", "divisions": 999, "scale": [0, "x", 1e9]}, {"shape": "teapot"}],
                         "camera": {"pitch": 400.0, "distance": -5}});
        let o = scene_from(&odd).unwrap();
        assert_eq!(o.objects.len(), 1);
        assert_eq!((o.objects[0].divisions, o.objects[0].scale), (1, V3::new(0.001, 1.0, 1000.0)));
        assert_eq!((o.camera.pitch, o.camera.distance), (PITCH_LIMIT, DISTANCE_RANGE.0));
        assert!(scene_from(&json!({"foreign": true})).unwrap().foreign);
        assert!(scene_from(&json!(3)).is_none());
    }
}
