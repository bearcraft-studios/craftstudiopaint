//! The tool settings' rows of a 3D layer with the object tool, by category as the official help lists
//! them: Object list, Primitive, Transform, Camera, Light source, Operation and Mouse / Gestures. The
//! tool settings show each category folded under its name, the advanced settings one at a time.
//!
//! GUESSES (unmeasured): the categories' order and which is open at first, every range, the object
//! list's order (camera, lights, objects as added) and its rows' look, colours set by a press from the
//! main colour as the other object rows', several objects set by as much as the one picked last. Rows
//! known but not built are greyed or left out: several cameras, Lens, shadows, textures, normal maps.

use craftstudiopaint_engine::scene3d::{
    CAMERA_PRESETS, Follow, Object3D, PERSPECTIVE_RANGE, PROJECTION_SCALE_RANGE, Part, Primitive, Projection, Scene, V3,
};

use super::{Control, PropertyRow, choice, log_slider, rgb, slider};
use crate::editor::Editor;
use crate::editor::model3d::Pivot;
use crate::ui::icons::Icon;

/// The rows' items. A category's head is `HEAD` and its number.
pub mod scene_item {
    pub const BASE: u32 = 12_000;
    pub const HEAD: u32 = BASE;
    // Primitive
    pub const DIVISIONS: u32 = BASE + 10;
    pub const COLOUR: u32 = BASE + 11;
    pub const FOLLOW: u32 = BASE + 12;
    // Transform
    pub const SCALE_X: u32 = BASE + 20;
    pub const SCALE_Y: u32 = BASE + 21;
    pub const SCALE_Z: u32 = BASE + 22;
    pub const FIXED_RATIO: u32 = BASE + 23;
    pub const RESET_SCALE: u32 = BASE + 24;
    pub const PLACE_X: u32 = BASE + 25;
    pub const PLACE_Y: u32 = BASE + 26;
    pub const PLACE_Z: u32 = BASE + 27;
    pub const GROUND: u32 = BASE + 28;
    pub const TURN_X: u32 = BASE + 29;
    pub const TURN_Y: u32 = BASE + 30;
    pub const TURN_Z: u32 = BASE + 31;
    pub const RESET_TURN: u32 = BASE + 32;
    // Camera
    pub const CAMERA: u32 = BASE + 40;
    pub const PRESET: u32 = BASE + 41;
    pub const CENTRE: u32 = BASE + 42;
    pub const PROJECTION: u32 = BASE + 43;
    pub const PERSPECTIVE: u32 = BASE + 44;
    pub const LINK: u32 = BASE + 45;
    pub const PROJECTION_SCALE: u32 = BASE + 46;
    pub const ROLL: u32 = BASE + 47;
    pub const CAMERA_X: u32 = BASE + 48;
    pub const CAMERA_Y: u32 = BASE + 49;
    pub const CAMERA_Z: u32 = BASE + 50;
    pub const FOCUS_X: u32 = BASE + 51;
    pub const FOCUS_Y: u32 = BASE + 52;
    pub const FOCUS_Z: u32 = BASE + 53;
    pub const ADAPT: u32 = BASE + 54;
    // Light source
    pub const LIGHT_WAY: u32 = BASE + 60;
    pub const LIGHT_ON: u32 = BASE + 61;
    pub const LIGHT_COLOUR: u32 = BASE + 62;
    pub const LIGHT_STRENGTH: u32 = BASE + 63;
    pub const SHADOWS: u32 = BASE + 64;
    pub const AMBIENT_COLOUR: u32 = BASE + 65;
    pub const AMBIENT_STRENGTH: u32 = BASE + 66;
    // Operation, Mouse / Gestures
    pub const SNAP: u32 = BASE + 70;
    pub const PIVOT: u32 = BASE + 71;
    pub const TOUCH_CAMERA: u32 = BASE + 72;
    // the launcher's buttons that are no rows
    pub const PREVIOUS: u32 = BASE + 80;
    pub const NEXT: u32 = BASE + 81;
    pub const SHOW_LIST: u32 = BASE + 82;
    // the object list: the camera, the ambient light, directional lights 1 and 2, then the objects
    pub const LIST: u32 = BASE + 100;
    pub const LIST_OBJECTS: u32 = LIST + 4;
    pub const END: u32 = BASE + 2000;
    /// An object list row's buttons.
    pub const EYE: u8 = 0;
    pub const LOCK: u8 = 1;
    pub const SELECTABLE: u8 = 2;
    pub const CHOOSE: u8 = 3;
    /// Its name pressed with Shift: chosen beside the others.
    pub const CHOOSE_TOO: u8 = 4;
}

/// The categories, in the tool settings' order (their bits in `SceneTools::open`).
pub const SCENE_CATEGORIES: [&str; 7] =
    ["Object list", "Primitive", "Transform", "Camera", "Light source", "Operation", "Mouse / Gestures"];

/// Whether row `id` is one of a 3D layer's.
pub fn is_scene_row(id: u32) -> bool {
    (scene_item::BASE..scene_item::END).contains(&id)
}

/// Category `c`'s rows (none: the chosen layer is no 3D layer of ours, or nothing it is about is
/// picked).
pub fn scene_rows(e: &Editor, c: usize) -> Vec<PropertyRow> {
    let Some(s) = e.scene().filter(|s| !s.foreign) else { return Vec::new() };
    let rows = match c {
        0 => list_rows(s),
        1 => primitive_rows(s),
        2 => transform_rows(e, s),
        3 => camera_rows(e, s),
        4 => light_rows(s),
        5 => vec![
            PropertyRow::new(scene_item::SNAP, "Snap to 3D models", Control::Toggle { on: e.scene_tools().snap }),
            PropertyRow::new(
                scene_item::PIVOT,
                "Pivot point for multiple objects",
                choice(&Pivot::ALL, e.scene_tools().pivot, Pivot::name),
            ),
        ],
        6 => vec![PropertyRow::new(
            scene_item::TOUCH_CAMERA,
            "Adjust camera with touch gestures",
            Control::Toggle { on: e.scene_tools().touch_camera },
        )],
        _ => Vec::new(),
    };
    // (a locked layer's space only shows)
    let still = !e.scene_editable();
    rows.into_iter().map(|r| r.greyed_if(still)).collect()
}

/// The tool settings' rows: each category's name, its rows under it while it is open, but those
/// their eyes hide.
pub(super) fn folded_rows(e: &Editor) -> Option<Vec<PropertyRow>> {
    e.scene().filter(|s| !s.foreign)?;
    let t = e.scene_tools();
    let mut out = Vec::new();
    for (c, name) in SCENE_CATEGORIES.iter().enumerate() {
        let mut rows = scene_rows(e, c);
        rows.retain(|r| !t.hidden.contains(&r.item));
        if rows.is_empty() {
            continue;
        }
        let open = t.open & (1 << c) != 0;
        let head = Control::Choice { options: vec![(*name).to_owned()], selected: 0 };
        out.push(PropertyRow::new(scene_item::HEAD + c as u32, "", head).plus(open));
        if open {
            let last = rows.len() - 1;
            out.extend(rows.into_iter().enumerate().map(|(i, r)| r.under(i == last)));
        }
    }
    Some(out)
}

/// Row `id`, its category open or not.
pub(super) fn scene_row(e: &Editor, id: u32) -> Option<PropertyRow> {
    use scene_item::*;
    if matches!(id, PREVIOUS | NEXT | SHOW_LIST) {
        return e.scene().map(|_| PropertyRow::new(id, "", Control::Label));
    }
    if (HEAD..HEAD + SCENE_CATEGORIES.len() as u32).contains(&id) {
        return folded_rows(e)?.into_iter().find(|r| r.item == id);
    }
    (0..SCENE_CATEGORIES.len()).flat_map(|c| scene_rows(e, c)).find(|r| r.item == id)
}

fn list_rows(s: &Scene) -> Vec<PropertyRow> {
    use scene_item::*;
    let l = &s.light;
    let entry =
        |id, name: &str, icon, part: Option<Part>, shown: Option<bool>, locked, selectable: Option<bool>, on| {
            let picked = part.map_or(on, |p| s.part == p);
            PropertyRow::new(id, name, Control::Entry { icon, picked, shown, locked, selectable })
        };
    let mut rows = vec![
        entry(LIST, "Camera", Icon::Camera3d, Some(Part::Camera), None, s.camera.locked, None, false),
        entry(
            LIST + 1,
            "Ambient light",
            Icon::Light3d,
            Some(Part::Ambient),
            Some(l.ambient_visible),
            l.ambient_locked,
            None,
            false,
        ),
        entry(
            LIST + 2,
            "Directional light 1",
            Icon::Light3d,
            Some(Part::Light(0)),
            Some(l.visible),
            l.locked,
            None,
            false,
        ),
        entry(
            LIST + 3,
            "Directional light 2",
            Icon::Light3d,
            Some(Part::Light(1)),
            Some(l.second.visible),
            l.second.locked,
            None,
            false,
        ),
    ];
    let most = (END - LIST_OBJECTS) as usize;
    rows.extend(s.objects.iter().take(most).enumerate().map(|(i, o)| {
        let icon = match o.shape {
            Primitive::Cube => Icon::Cube3d,
            Primitive::Sphere => Icon::Sphere3d,
            Primitive::Prism => Icon::Prism3d,
            Primitive::Pyramid => Icon::Pyramid3d,
            Primitive::Plane => Icon::Plane3d,
            Primitive::Polygon => Icon::Polygon3d,
        };
        let on = s.part == Part::Objects && s.picked.contains(&i);
        entry(LIST_OBJECTS + i as u32, &o.name, icon, None, Some(o.visible), o.locked, Some(o.selectable), on)
    }));
    rows
}

/// Whether the object the settings show can't be changed (locked, or hidden: read).
fn kept(o: &Object3D) -> bool {
    o.locked || !o.visible
}

fn primitive_rows(s: &Scene) -> Vec<PropertyRow> {
    use scene_item::*;
    let Some(o) = s.main() else { return Vec::new() };
    let (lo, hi) = o.shape.divisions_range();
    let mut rows = Vec::new();
    if lo < hi {
        let v = slider(lo as f32, hi as f32, 1.0, o.divisions as f32, "");
        rows.push(PropertyRow::new(DIVISIONS, "Number of divisions", v));
    }
    rows.push(PropertyRow::new(COLOUR, "Color", Control::Swatches { colours: vec![rgb(o.colour)], selected: 0 }));
    if o.follows() {
        rows.push(PropertyRow::new(FOLLOW, "Follow camera", choice(&Follow::ALL, o.follow, Follow::name)));
    }
    rows.into_iter().map(|r| r.greyed_if(kept(o))).collect()
}

/// A slider from `lo` to `hi` that widens to a number past its ends, so it is never shown as another.
fn wide(lo: f32, hi: f32, v: f32) -> Control {
    slider(lo.min(v), hi.max(v), 0.1, v, "")
}

fn push(icon: Icon) -> Control {
    Control::Buttons { icons: vec![icon], selected: u32::MAX }
}

fn transform_rows(e: &Editor, s: &Scene) -> Vec<PropertyRow> {
    use scene_item::*;
    let Some(o) = s.main() else { return Vec::new() };
    let percent = |v: f32| log_slider(0.1, 100_000.0, 0.1, v * 100.0, "");
    let place = |v: f32| wide(-1000.0, 1000.0, v);
    let turn = |v: f32| wide(-180.0, 180.0, v);
    let (z, p, r) = (o.scale, o.position, o.rotation);
    let row = PropertyRow::new;
    vec![
        row(SCALE_X, "Object scale X", percent(z.x)),
        row(SCALE_Y, "Object scale Y", percent(z.y)),
        row(SCALE_Z, "Object scale Z", percent(z.z)),
        row(FIXED_RATIO, "Fixed ratio", Control::Toggle { on: e.scene_tools().fixed_ratio }),
        row(RESET_SCALE, "Reset scale", push(Icon::ResetScale3d)),
        row(PLACE_X, "Position X", place(p.x)),
        row(PLACE_Y, "Position Y", place(p.y)),
        row(PLACE_Z, "Position Z", place(p.z)),
        row(GROUND, "Ground", push(Icon::Ground3d)),
        row(TURN_X, "Whole rotation X", turn(r.x)),
        row(TURN_Y, "Whole rotation Y", turn(r.y)),
        row(TURN_Z, "Whole rotation Z", turn(r.z)),
        row(RESET_TURN, "Reset rotation", push(Icon::ResetRotation3d)),
    ]
    .into_iter()
    .map(|r| r.greyed_if(kept(o)))
    .collect()
}

fn camera_rows(e: &Editor, s: &Scene) -> Vec<PropertyRow> {
    use scene_item::*;
    let (c, t) = (&s.camera, e.scene_tools());
    let flat = c.projection == Projection::Parallel;
    let place = |v: f32| wide(-1000.0, 1000.0, v);
    let (at, to) = (c.position(), c.focus);
    let presets = CAMERA_PRESETS.iter().map(|p| p.name.to_owned()).collect::<Vec<_>>();
    let selected = c.preset().unwrap_or(presets.len()) as u32;
    let (near, far) = PERSPECTIVE_RANGE;
    let (small, large) = PROJECTION_SCALE_RANGE;
    let row = PropertyRow::new;
    let still = c.locked;
    let mut rows = vec![
        row(CAMERA, "Current camera", Control::Choice { options: vec!["Camera".to_owned()], selected: 0 }).greyed(),
        row(PRESET, "Preset", Control::Choice { options: presets, selected }),
        row(CENTRE, "Center object", push(Icon::FocusTarget)).greyed_if(s.picked.is_empty()),
        row(
            PROJECTION,
            "Projection method",
            choice(&[Projection::Perspective, Projection::Parallel], c.projection, |p| match p {
                Projection::Perspective => "Perspective",
                Projection::Parallel => "Parallel",
            }),
        ),
        row(PERSPECTIVE, "Perspective", slider(near, far, 0.1, c.perspective, "")).greyed_if(flat),
        row(LINK, "Link camera advancing/retreating", Control::Toggle { on: t.link_perspective }).greyed_if(flat),
        row(PROJECTION_SCALE, "Projection scale", log_slider(small, large, 0.1, c.projection_scale, ""))
            .greyed_if(!flat),
        row(ROLL, "Roll", wide(-180.0, 180.0, c.roll)),
        row(CAMERA_X, "Camera position X", place(at.x)),
        row(CAMERA_Y, "Camera position Y", place(at.y)),
        row(CAMERA_Z, "Camera position Z", place(at.z)),
        row(FOCUS_X, "Focal point position X", place(to.x)),
        row(FOCUS_Y, "Focal point position Y", place(to.y)),
        row(FOCUS_Z, "Focal point position Z", place(to.z)),
    ];
    rows = rows.into_iter().map(|r| r.greyed_if(still)).collect();
    rows.push(row(ADAPT, "Adapt view to object", Control::Toggle { on: t.adapt_view }));
    rows
}

fn light_rows(s: &Scene) -> Vec<PropertyRow> {
    use scene_item::*;
    let l = &s.light;
    let second = s.part == Part::Light(1);
    let (way, colour, strength, locked, on) = if second {
        let d = &l.second;
        (d.direction, d.colour, d.intensity, d.locked, d.visible)
    } else {
        (l.direction, l.colour, l.intensity, l.locked, l.visible)
    };
    // the ball shows the light as the camera sees it, whether it follows the camera or not
    let w = s.way_of(way);
    let (f, r, u) = s.camera.basis();
    let ball = Control::Ball { x: w.dot(r), y: w.dot(u), front: w.dot(f) <= 0.0 };
    let percent = |v: f32| slider(0.0, 100.0, 1.0, (v * 100.0).round(), "");
    let row = PropertyRow::new;
    let (still, dim) = (locked || !on || !l.applied, l.ambient_locked || !l.ambient_visible || !l.applied);
    let swatch = |c| Control::Swatches { colours: vec![rgb(c)], selected: 0 };
    vec![
        row(LIGHT_WAY, if second { "Directional light 2" } else { "Directional light 1" }, ball).greyed_if(still),
        row(LIGHT_ON, "Apply light source", Control::Toggle { on: l.applied }),
        row(LIGHT_COLOUR, "Directional light color", swatch(colour)).greyed_if(still),
        row(LIGHT_STRENGTH, "Directional light intensity", percent(strength)).greyed_if(still),
        row(SHADOWS, "Shadows", Control::Choice { options: vec!["None".to_owned()], selected: 0 }).greyed(),
        row(AMBIENT_COLOUR, "Ambient light color", swatch(l.ambient)).greyed_if(dim),
        row(AMBIENT_STRENGTH, "Ambient light intensity", percent(l.ambient_intensity)).greyed_if(dim),
    ]
}

/// `v` with its part `axis` (0 X, 1 Y, 2 Z) set to `to`.
fn with(v: V3, axis: u32, to: f32) -> V3 {
    match axis {
        0 => V3::new(to, v.y, v.z),
        1 => V3::new(v.x, to, v.z),
        _ => V3::new(v.x, v.y, to),
    }
}

/// Sets row `id` (a slider's number, a toggle's 0 or 1, a list's index, a button pressed).
pub(super) fn set_scene_row(e: &mut Editor, id: u32, value: f32) -> bool {
    use scene_item::*;
    let on = value >= 0.5;
    let index = value.round().clamp(0.0, 255.0) as usize;
    let main = e.colour();
    let link = e.scene_tools().link_perspective;
    match id {
        DIVISIONS => e.scene_set(id, "3D primitive", |s, _, _| {
            s.each_picked(|o| {
                let (lo, hi) = o.shape.divisions_range();
                o.divisions = (value.round().max(0.0) as u32).clamp(lo, hi);
            })
        }),
        COLOUR => e.scene_set(id, "3D primitive", |s, _, _| s.each_picked(|o| o.colour = main)),
        FOLLOW => e.scene_set(id, "3D primitive", |s, _, _| {
            s.each_picked(|o| {
                if o.follows() {
                    o.follow = Follow::from_index(index);
                }
            })
        }),
        SCALE_X..=SCALE_Z => {
            let fixed = e.scene_tools().fixed_ratio;
            e.scene_set(id, "Scale 3D object", |s, _, _| {
                let axis = id - SCALE_X;
                let Some(z) = s.main().map(|o| o.scale) else { return false };
                let to = with(z, axis, value / 100.0);
                let (lo, hi) = craftstudiopaint_engine::scene3d::SCALE_RANGE;
                let part = |v: V3| [v.x, v.y, v.z].get(axis as usize).copied().unwrap_or(1.0);
                let by = part(to).clamp(lo, hi) / part(z).max(1e-6);
                s.each_picked(|o| {
                    let grown = if fixed { o.scale * by } else { with(o.scale, axis, part(o.scale) * by) };
                    o.scale = V3::new(grown.x.clamp(lo, hi), grown.y.clamp(lo, hi), grown.z.clamp(lo, hi));
                })
            })
        }
        PLACE_X..=PLACE_Z => e.scene_set(id, "Move 3D object", |s, _, _| {
            let Some(by) = s.main().map(|o| with(o.position, id - PLACE_X, value) - o.position) else { return false };
            s.each_picked(|o| o.position = o.position + by)
        }),
        TURN_X..=TURN_Z => e.scene_set(id, "Rotate 3D object", |s, _, _| {
            let Some(by) = s.main().map(|o| with(o.rotation, id - TURN_X, value) - o.rotation) else { return false };
            s.each_picked(|o| o.rotation = o.rotation + by)
        }),
        RESET_SCALE => e.reset_picked_3d(true),
        RESET_TURN => e.reset_picked_3d(false),
        GROUND => e.ground_picked(),
        CENTRE => e.focus_on_picked(),
        PRESET => e.camera_preset(index),
        PROJECTION..=PERSPECTIVE | PROJECTION_SCALE..=FOCUS_Z => e.scene_set(id, "Camera", |s, _, _| {
            let c = &mut s.camera;
            if c.locked {
                return false;
            }
            match id {
                PROJECTION if on => c.projection = Projection::Parallel,
                PROJECTION => c.projection = Projection::Perspective,
                PERSPECTIVE => c.set_perspective(value, link),
                PROJECTION_SCALE => {
                    c.projection_scale = value.clamp(PROJECTION_SCALE_RANGE.0, PROJECTION_SCALE_RANGE.1);
                }
                ROLL => c.roll = value,
                CAMERA_X..=CAMERA_Z => c.set_position(with(c.position(), id - CAMERA_X, value)),
                _ => c.set_focus(with(c.focus, id - FOCUS_X, value)),
            }
            true
        }),
        LIGHT_ON | LIGHT_COLOUR | LIGHT_STRENGTH | AMBIENT_COLOUR | AMBIENT_STRENGTH => {
            e.scene_set(id, "Light source", |s, _, _| {
                let second = s.part == Part::Light(1);
                let l = &mut s.light;
                let part = (value / 100.0).clamp(0.0, 1.0);
                match id {
                    LIGHT_ON => l.applied = on,
                    LIGHT_COLOUR if second => l.second.colour = main,
                    LIGHT_COLOUR => l.colour = main,
                    LIGHT_STRENGTH if second => l.second.intensity = part,
                    LIGHT_STRENGTH => l.intensity = part,
                    AMBIENT_COLOUR => l.ambient = main,
                    _ => l.ambient_intensity = part,
                }
                true
            })
        }
        FIXED_RATIO | LINK | ADAPT | SNAP | PIVOT | TOUCH_CAMERA => {
            let t = e.scene_tools_mut();
            match id {
                FIXED_RATIO => t.fixed_ratio = on,
                LINK => t.link_perspective = on,
                ADAPT => t.adapt_view = on,
                SNAP => t.snap = on,
                PIVOT => t.pivot = Pivot::ALL.get(index).copied().unwrap_or_default(),
                _ => t.touch_camera = on,
            }
            true
        }
        _ => false,
    }
}

/// The light's ball dragged to `x` (right), `y` (up), -1..1 across it: the light comes from there, in
/// front of the objects, or from behind them while `behind` (GUESS: past the ball's rim it comes from
/// the side).
pub fn set_light_way(e: &mut Editor, x: f32, y: f32, behind: bool) -> bool {
    if !(x.is_finite() && y.is_finite()) || !scene_row(e, scene_item::LIGHT_WAY).is_some_and(|r| r.enabled) {
        return false;
    }
    e.scene_set(scene_item::LIGHT_WAY, "Light source", |s, _, _| {
        let out = x.hypot(y).max(1.0);
        let (x, y) = (x / out, y / out);
        // (on the rim it stays a little in front or behind, so a drag there keeps its side)
        let z = (1.0 - x * x - y * y).max(0.0).sqrt().max(0.02) * if behind { -1.0 } else { 1.0 };
        let way = if s.light.follows_camera {
            V3::new(x, y, z)
        } else {
            let (f, r, u) = s.camera.basis();
            r * x + u * y - f * z
        };
        if s.part == Part::Light(1) {
            s.light.second.direction = way;
        } else {
            s.light.direction = way;
        }
        true
    })
}

/// Button `i` of row `id` pressed: an object list row's (see `scene_item::EYE`), a swatch, a button.
pub(super) fn press_scene_button(e: &mut Editor, id: u32, i: u8) -> bool {
    use scene_item::*;
    match id {
        PREVIOUS => return e.pick_next_3d(false),
        NEXT => return e.pick_next_3d(true),
        // (the interface opens the list; the ball's button moves the light behind or back in front)
        SHOW_LIST => return false,
        LIGHT_WAY => {
            let Some(Control::Ball { x, y, front }) = scene_row(e, id).map(|r| r.control) else { return false };
            return set_light_way(e, x, y, front);
        }
        _ if id < LIST => return set_scene_row(e, id, f32::from(i)),
        _ => {}
    }
    let k = (id - LIST) as usize;
    let part = match k {
        0 => Part::Camera,
        1 => Part::Ambient,
        2 | 3 => Part::Light(k as u8 - 2),
        _ => Part::Objects,
    };
    let object = k.saturating_sub(4);
    match i {
        CHOOSE | CHOOSE_TOO => {
            e.choose_in_scene(part, object, i == CHOOSE_TOO);
            true
        }
        _ => e.scene_set(id, if i == EYE { "Show/Hide 3D object" } else { "Lock 3D object" }, |s, _, _| {
            let (l, c) = (&mut s.light, &mut s.camera);
            let flag = match (part, i) {
                (Part::Camera, LOCK) => &mut c.locked,
                (Part::Ambient, EYE) => &mut l.ambient_visible,
                (Part::Ambient, LOCK) => &mut l.ambient_locked,
                (Part::Light(0), EYE) => &mut l.visible,
                (Part::Light(0), LOCK) => &mut l.locked,
                (Part::Light(_), EYE) => &mut l.second.visible,
                (Part::Light(_), LOCK) => &mut l.second.locked,
                (Part::Objects, _) => {
                    let Some(o) = s.objects.get_mut(object) else { return false };
                    match i {
                        EYE => &mut o.visible,
                        LOCK => &mut o.locked,
                        _ => &mut o.selectable,
                    }
                }
                _ => return false,
            };
            *flag = !*flag;
            true
        }),
    }
}

#[cfg(test)]
mod tests;
