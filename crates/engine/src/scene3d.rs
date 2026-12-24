//! 3D layers: a space of primitives (cube, sphere, prism, pyramid, plane, polygon, their shapes
//! made here), one camera looking at a focal point (turned round it, moved across, brought nearer,
//! rolled, in perspective or parallel), a directional light and an ambient one, drawn into the
//! layer's picture (`draw`). A layer read from another app's file whose space isn't known keeps
//! that file's picture as its own (`foreign`).
//!
//! Units: one unit is a centimetre, the ground is at height 0, `y` points up, the front looks
//! down `-z` (GUESS, unmeasured). A primitive is 100 units across, standing on its base.

mod draw;
mod mesh;

pub use draw::{ScreenTri, Shot};
pub use mesh::Mesh;

use std::ops::{Add, Mul, Neg, Sub};

use crate::colour::Rgba;
use crate::geom::Vec2;

/// A point or a direction in the space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl V3 {
    pub const fn new(x: f32, y: f32, z: f32) -> V3 {
        V3 { x, y, z }
    }

    /// Turned about `axis` (one long) by `degrees`.
    pub fn turned(self, axis: V3, degrees: f32) -> V3 {
        let (s, c) = degrees.to_radians().sin_cos();
        self * c + axis.cross(self) * s + axis * (axis.dot(self) * (1.0 - c))
    }

    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: V3) -> V3 {
        V3::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// The same way, one long (zero stays zero).
    pub fn unit(self) -> V3 {
        let l = self.length();
        if l > 1e-12 { self * (1.0 / l) } else { V3::default() }
    }

    /// Each part times `o`'s.
    pub fn times(self, o: V3) -> V3 {
        V3::new(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        V3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        V3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, s: f32) -> V3 {
        V3::new(self.x * s, self.y * s, self.z * s)
    }
}

impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        V3::new(-self.x, -self.y, -self.z)
    }
}

/// The primitives offered, each made here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Primitive {
    Cube,
    Sphere,
    /// A prism of `divisions` sides (many sides: a cylinder).
    Prism,
    /// A pyramid on a base of `divisions` sides (many sides: a cone).
    Pyramid,
    /// A square standing upright, facing the front.
    Plane,
    /// A flat polygon of `divisions` corners standing upright, facing the front.
    Polygon,
}

impl Primitive {
    pub const ALL: [Primitive; 6] = [
        Primitive::Cube,
        Primitive::Sphere,
        Primitive::Prism,
        Primitive::Pyramid,
        Primitive::Plane,
        Primitive::Polygon,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Primitive::Cube => "Cube",
            Primitive::Sphere => "Sphere",
            Primitive::Prism => "Prism",
            Primitive::Pyramid => "Pyramid",
            Primitive::Plane => "Plane",
            Primitive::Polygon => "Polygon",
        }
    }

    pub fn from_name(s: &str) -> Option<Primitive> {
        Primitive::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(s))
    }

    /// Its number of divisions when added (GUESS: unmeasured).
    pub fn default_divisions(self) -> u32 {
        match self {
            Primitive::Sphere => 24,
            Primitive::Prism | Primitive::Polygon => 6,
            Primitive::Pyramid => 4,
            Primitive::Cube | Primitive::Plane => 1,
        }
    }

    /// The fewest and most divisions it takes (GUESS).
    pub fn divisions_range(self) -> (u32, u32) {
        match self {
            Primitive::Sphere => (4, 64),
            Primitive::Prism | Primitive::Pyramid | Primitive::Polygon => (3, 64),
            Primitive::Cube | Primitive::Plane => (1, 1),
        }
    }
}

/// Whether a plane or polygon turns to face the camera ("Follow camera").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Follow {
    #[default]
    Off,
    /// Always facing the camera.
    On,
    /// Turned about the upright only.
    Horizontal,
}

impl Follow {
    pub const ALL: [Follow; 3] = [Follow::Off, Follow::On, Follow::Horizontal];

    pub fn name(self) -> &'static str {
        match self {
            Follow::Off => "Off",
            Follow::On => "On",
            Follow::Horizontal => "Only horizontal",
        }
    }

    pub fn from_index(i: usize) -> Follow {
        Follow::ALL.get(i).copied().unwrap_or_default()
    }
}

/// How large or small an object's scale may be.
pub const SCALE_RANGE: (f32, f32) = (0.001, 1000.0);

/// An object in the space: a primitive placed, turned and scaled.
#[derive(Clone, Debug, PartialEq)]
pub struct Object3D {
    pub name: String,
    pub shape: Primitive,
    pub divisions: u32,
    pub colour: Rgba,
    /// Where the middle of its base stands.
    pub position: V3,
    /// Its turn about the X, Y and Z axes, degrees (applied Z, then X, then Y).
    pub rotation: V3,
    /// Its scale along its own X, Y and Z (1: 100 units).
    pub scale: V3,
    pub visible: bool,
    /// Kept from being edited.
    pub locked: bool,
    /// Whether a press on the canvas picks it (the object list always can).
    pub selectable: bool,
    /// A plane's or polygon's "Follow camera".
    pub follow: Follow,
}

impl Object3D {
    /// A primitive as it is added: on the ground in the middle, light grey (GUESS).
    pub fn new(shape: Primitive) -> Object3D {
        Object3D {
            name: shape.name().to_owned(),
            shape,
            divisions: shape.default_divisions(),
            colour: Rgba::new(0.86, 0.86, 0.86, 1.0),
            position: V3::default(),
            rotation: V3::default(),
            scale: V3::new(1.0, 1.0, 1.0),
            visible: true,
            locked: false,
            selectable: true,
            follow: Follow::Off,
        }
    }

    /// Whether "Follow camera" is a setting of its shape's.
    pub fn follows(&self) -> bool {
        matches!(self.shape, Primitive::Plane | Primitive::Polygon)
    }

    /// The object as camera `c` sees it: turned to face it where it follows it.
    pub fn facing(&self, c: &Camera) -> Object3D {
        let mut o = self.clone();
        if self.follows() && self.follow != Follow::Off {
            let pitch = if self.follow == Follow::On { -c.pitch } else { 0.0 };
            o.rotation = V3::new(pitch, c.yaw, 0.0);
        }
        o
    }

    /// Turned about the space's `axis` (one long) by `degrees`, on top of its own turn; its place
    /// stays.
    pub fn turn_about(&mut self, axis: V3, degrees: f32) {
        let [ax, ay, az] = self.axes().map(|a| a.turned(axis, degrees));
        let tilt = (-az.y).clamp(-1.0, 1.0).asin();
        let (turn, roll) = if tilt.cos() > 1e-4 {
            (az.x.atan2(az.z), ax.y.atan2(ay.y))
        } else {
            // looking straight up or down the turn and the roll are one
            ((-ax.z).atan2(ax.x), 0.0)
        };
        self.rotation = V3::new(tilt.to_degrees(), turn.to_degrees(), roll.to_degrees());
    }

    /// Its box's lowest and highest corner in the space.
    pub fn extent(&self) -> (V3, V3) {
        self.box_corners().iter().fold(
            (
                V3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY),
                -V3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY),
            ),
            |(lo, hi), c| {
                (
                    V3::new(lo.x.min(c.x), lo.y.min(c.y), lo.z.min(c.z)),
                    V3::new(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(c.z)),
                )
            },
        )
    }

    /// Its turn as a matrix's three columns (where its own X, Y and Z axes point).
    pub fn axes(&self) -> [V3; 3] {
        let r = self.rotation * (std::f32::consts::PI / 180.0);
        let rot = |v: V3| {
            let (s, c) = r.z.sin_cos();
            let v = V3::new(v.x * c - v.y * s, v.x * s + v.y * c, v.z);
            let (s, c) = r.x.sin_cos();
            let v = V3::new(v.x, v.y * c - v.z * s, v.y * s + v.z * c);
            let (s, c) = r.y.sin_cos();
            V3::new(v.x * c + v.z * s, v.y, -v.x * s + v.z * c)
        };
        [rot(V3::new(1.0, 0.0, 0.0)), rot(V3::new(0.0, 1.0, 0.0)), rot(V3::new(0.0, 0.0, 1.0))]
    }

    /// Point `p` of its own shape placed in the space.
    pub fn place(&self, p: V3) -> V3 {
        let [ax, ay, az] = self.axes();
        let s = p.times(self.scale);
        self.position + ax * s.x + ay * s.y + az * s.z
    }

    /// Its shape placed in the space (normals turned with it).
    pub fn placed_mesh(&self) -> Mesh {
        let mut m = Mesh::of(self.shape, self.divisions);
        let [ax, ay, az] = self.axes();
        let inv = V3::new(1.0 / nonzero(self.scale.x), 1.0 / nonzero(self.scale.y), 1.0 / nonzero(self.scale.z));
        for p in &mut m.points {
            *p = self.place(*p);
        }
        for n in &mut m.normals {
            let s = n.times(inv);
            *n = (ax * s.x + ay * s.y + az * s.z).unit();
        }
        m
    }

    /// Its box's eight corners in the space (its own shape's bounds, placed).
    pub fn box_corners(&self) -> [V3; 8] {
        let (lo, hi) = Mesh::bounds_of(self.shape);
        let mut out = [V3::default(); 8];
        for (i, c) in out.iter_mut().enumerate() {
            let pick = |bit: usize, a: f32, b: f32| if i & bit == 0 { a } else { b };
            *c = self.place(V3::new(pick(1, lo.x, hi.x), pick(2, lo.y, hi.y), pick(4, lo.z, hi.z)));
        }
        out
    }

    /// Its middle in the space (its box's).
    pub fn middle(&self) -> V3 {
        let (lo, hi) = Mesh::bounds_of(self.shape);
        self.place((lo + hi) * 0.5)
    }
}

fn nonzero(v: f32) -> f32 {
    if v.abs() < 1e-6 { 1e-6 } else { v }
}

/// Where the camera's view lies on the canvas, once the canvas was cut, stretched, turned or
/// mirrored after the space was made (before: the whole canvas).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Where the camera's middle shows, canvas pixels.
    pub centre: Vec2,
    /// How tall its view is, canvas pixels.
    pub height: f32,
    /// Shown mirrored, left for right.
    pub mirror: bool,
}

/// How the camera projects the space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    Perspective,
    Parallel,
}

/// The camera: on a sphere round its focal point.
#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    pub focus: V3,
    /// Its turn round the upright through the focal point, degrees (0: from the front).
    pub yaw: f32,
    /// How far above the focal point's level it looks from, degrees (-89..89).
    pub pitch: f32,
    pub distance: f32,
    /// Its turn about the way it looks, degrees.
    pub roll: f32,
    pub projection: Projection,
    /// Perspective: the view's angle top to bottom, degrees (GUESS: the slider's meaning).
    pub perspective: f32,
    /// Parallel: the view's height in units.
    pub projection_scale: f32,
    /// Kept as it is: nothing moves it.
    pub locked: bool,
}

/// The camera's limits (GUESS).
pub const PITCH_LIMIT: f32 = 89.0;
pub const PERSPECTIVE_RANGE: (f32, f32) = (10.0, 120.0);
pub const DISTANCE_RANGE: (f32, f32) = (10.0, 100_000.0);
pub const PROJECTION_SCALE_RANGE: (f32, f32) = (1.0, 10_000.0);

impl Default for Camera {
    /// From the front, a little to the right and above, looking at a primitive's middle (GUESS).
    fn default() -> Camera {
        Camera {
            focus: V3::new(0.0, 50.0, 0.0),
            yaw: 30.0,
            pitch: 20.0,
            distance: 400.0,
            roll: 0.0,
            projection: Projection::Perspective,
            perspective: 45.0,
            projection_scale: 300.0,
            locked: false,
        }
    }
}

/// A camera angle offered by the preset list (GUESS: names and angles unmeasured).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraPreset {
    pub name: &'static str,
    pub yaw: f32,
    pub pitch: f32,
}

pub const CAMERA_PRESETS: [CameraPreset; 8] = [
    CameraPreset { name: "Front", yaw: 0.0, pitch: 0.0 },
    CameraPreset { name: "Back", yaw: 180.0, pitch: 0.0 },
    CameraPreset { name: "Left", yaw: -90.0, pitch: 0.0 },
    CameraPreset { name: "Right", yaw: 90.0, pitch: 0.0 },
    CameraPreset { name: "Top", yaw: 0.0, pitch: 89.0 },
    CameraPreset { name: "Bottom", yaw: 0.0, pitch: -89.0 },
    CameraPreset { name: "High angle", yaw: 30.0, pitch: 45.0 },
    CameraPreset { name: "Low angle", yaw: 30.0, pitch: -30.0 },
];

impl Camera {
    /// Where the camera stands ("Camera position" X, Y, Z).
    pub fn position(&self) -> V3 {
        let (yaw, pitch) = (self.yaw.to_radians(), self.pitch.to_radians());
        self.focus + V3::new(pitch.cos() * yaw.sin(), pitch.sin(), pitch.cos() * yaw.cos()) * self.distance
    }

    /// Stands the camera at `p`, still looking at the focal point.
    pub fn set_position(&mut self, p: V3) {
        let d = p - self.focus;
        let dist = d.length();
        if dist < 1e-3 {
            return;
        }
        self.distance = dist.clamp(DISTANCE_RANGE.0, DISTANCE_RANGE.1);
        self.pitch = (d.y / dist).clamp(-1.0, 1.0).asin().to_degrees().clamp(-PITCH_LIMIT, PITCH_LIMIT);
        self.yaw = d.x.atan2(d.z).to_degrees();
    }

    /// Puts the focal point at `p`, the camera staying where it stands.
    pub fn set_focus(&mut self, p: V3) {
        let at = self.position();
        self.focus = p;
        self.set_position(at);
    }

    /// Sets how wide it sees (perspective, degrees); `linked`: the camera comes nearer or goes
    /// further by as much, so what is at the focal point keeps its size.
    pub fn set_perspective(&mut self, degrees: f32, linked: bool) {
        let half = |d: f32| (d.clamp(PERSPECTIVE_RANGE.0, PERSPECTIVE_RANGE.1).to_radians() / 2.0).tan();
        let was = half(self.perspective);
        self.perspective = degrees.clamp(PERSPECTIVE_RANGE.0, PERSPECTIVE_RANGE.1);
        if linked {
            self.dolly(was / half(self.perspective));
        }
    }

    /// The preset angle it stands at, if any.
    pub fn preset(&self) -> Option<usize> {
        let near = |a: f32, b: f32| ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs() < 0.05;
        CAMERA_PRESETS.iter().position(|p| near(p.yaw, self.yaw) && near(p.pitch, self.pitch) && near(self.roll, 0.0))
    }

    /// The way it looks, its right and its up (rolled).
    pub fn basis(&self) -> (V3, V3, V3) {
        let f = (self.focus - self.position()).unit();
        let r = f.cross(V3::new(0.0, 1.0, 0.0)).unit();
        let u = r.cross(f);
        let (s, c) = self.roll.to_radians().sin_cos();
        (f, r * c + u * s, u * c - r * s)
    }

    /// Turned round the focal point by `dyaw` and `dpitch` degrees.
    pub fn orbit(&mut self, dyaw: f32, dpitch: f32) {
        self.yaw = (self.yaw + dyaw).rem_euclid(360.0);
        if self.yaw > 180.0 {
            self.yaw -= 360.0;
        }
        self.pitch = (self.pitch + dpitch).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Moved across the view (camera and focal point together) by `right` and `up` units.
    pub fn pan(&mut self, right: f32, up: f32) {
        let (_, r, u) = self.basis();
        self.focus = self.focus + r * right + u * up;
    }

    /// Turned by a drag of `right` and `up` across the view, `k` degrees each, whatever its roll.
    pub fn orbit_by_drag(&mut self, right: f32, up: f32, k: f32) {
        let (s, c) = self.roll.to_radians().sin_cos();
        self.orbit(-(right * c - up * s) * k, -(right * s + up * c) * k);
    }

    /// Brought nearer the focal point (`by` < 1) or further (`by` > 1).
    pub fn dolly(&mut self, by: f32) {
        if by.is_finite() && by > 0.0 {
            self.distance = (self.distance * by).clamp(DISTANCE_RANGE.0, DISTANCE_RANGE.1);
        }
    }

    pub fn apply(&mut self, p: &CameraPreset) {
        self.yaw = p.yaw;
        self.pitch = p.pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
        self.roll = 0.0;
    }

    /// How many units one canvas pixel spans at the focal point, its view `height` pixels tall.
    pub fn units_per_pixel(&self, height: f32) -> f32 {
        let h = height.max(1.0);
        match self.projection {
            Projection::Perspective => {
                2.0 * self.distance
                    * (self.perspective.clamp(PERSPECTIVE_RANGE.0, PERSPECTIVE_RANGE.1).to_radians() / 2.0).tan()
                    / h
            }
            Projection::Parallel => self.projection_scale.max(1e-3) / h,
        }
    }
}

/// A second directional light.
#[derive(Clone, Debug, PartialEq)]
pub struct Directional {
    pub direction: V3,
    pub colour: Rgba,
    pub intensity: f32,
    pub visible: bool,
    pub locked: bool,
}

impl Default for Directional {
    /// From the lower right, in front, off (GUESS).
    fn default() -> Directional {
        Directional {
            direction: V3::new(0.6, -0.3, 0.74).unit(),
            colour: Rgba::WHITE,
            intensity: 0.4,
            visible: false,
            locked: false,
        }
    }
}

/// The lights: two directional, one ambient.
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    /// Towards the light: in the camera's terms (right, up, towards the viewer) when it follows
    /// the camera, else in the space's.
    pub direction: V3,
    pub colour: Rgba,
    /// 0..1.
    pub intensity: f32,
    pub ambient: Rgba,
    pub ambient_intensity: f32,
    /// On at first (read in Preferences › 3D).
    pub follows_camera: bool,
    /// "Apply light source": off, every object shows in its plain colour (GUESS).
    pub applied: bool,
    /// Directional light 1 and the ambient light: shown, kept as they are.
    pub visible: bool,
    pub locked: bool,
    pub ambient_visible: bool,
    pub ambient_locked: bool,
    /// Directional light 2.
    pub second: Directional,
}

impl Default for Light {
    /// From the upper left, in front (GUESS: unmeasured strengths).
    fn default() -> Light {
        Light {
            direction: V3::new(-0.45, 0.6, 0.66).unit(),
            colour: Rgba::WHITE,
            intensity: 0.75,
            ambient: Rgba::WHITE,
            ambient_intensity: 0.35,
            follows_camera: true,
            applied: true,
            visible: true,
            locked: false,
            ambient_visible: true,
            ambient_locked: false,
            second: Directional::default(),
        }
    }
}

/// What the object list has chosen, and so what the settings show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    /// The objects picked (`Scene::picked`).
    #[default]
    Objects,
    Camera,
    Ambient,
    /// Directional light 1 (0) or 2 (1).
    Light(u8),
}

/// A 3D layer's space.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Scene {
    pub objects: Vec<Object3D>,
    pub camera: Camera,
    pub light: Light,
    pub frame: Option<Frame>,
    /// The objects picked (with the object tool), the first picked first.
    pub picked: Vec<usize>,
    /// What the object list has chosen.
    pub part: Part,
    /// Read from a file whose space this app doesn't know: the layer shows the file's own
    /// picture, and the space can't be edited.
    pub foreign: bool,
}

impl Scene {
    /// A space read from a file but not known (see `foreign`).
    pub fn foreign() -> Scene {
        Scene { foreign: true, ..Scene::default() }
    }

    /// Adds primitive `shape` on the ground (GUESS: at the focal point's ground, next to the
    /// last one added), picks it and returns its index.
    pub fn add(&mut self, shape: Primitive) -> usize {
        let mut o = Object3D::new(shape);
        o.position = V3::new(self.camera.focus.x, 0.0, self.camera.focus.z);
        let n = self.objects.iter().filter(|x| x.shape == shape).count();
        if n > 0 {
            o.name = format!("{} {}", shape.name(), n + 1);
        }
        self.objects.push(o);
        let i = self.objects.len() - 1;
        self.pick_only(i);
        i
    }

    /// Object `i` alone picked.
    pub fn pick_only(&mut self, i: usize) {
        self.picked = if i < self.objects.len() { vec![i] } else { Vec::new() };
        self.part = Part::Objects;
    }

    /// Object `i` picked beside the others, or let go when it already was.
    pub fn pick_too(&mut self, i: usize) {
        self.part = Part::Objects;
        if self.picked.contains(&i) {
            self.picked.retain(|k| *k != i);
        } else if i < self.objects.len() {
            self.picked.push(i);
        }
    }

    /// The object the settings show: the one picked last.
    pub fn main(&self) -> Option<&Object3D> {
        self.picked.last().and_then(|i| self.objects.get(*i))
    }

    /// The picked objects as the camera sees them.
    pub fn picked_objects(&self) -> impl Iterator<Item = Object3D> + '_ {
        self.picked.iter().filter_map(|i| self.objects.get(*i)).map(|o| o.facing(&self.camera))
    }

    /// Changes every picked object that isn't locked; false when there is none.
    pub fn each_picked(&mut self, mut f: impl FnMut(&mut Object3D)) -> bool {
        let mut any = false;
        for i in &self.picked {
            if let Some(o) = self.objects.get_mut(*i).filter(|o| !o.locked) {
                f(o);
                any = true;
            }
        }
        any
    }

    /// Takes the picked objects away (the locked ones stay); false when there was none to take.
    pub fn delete_picked(&mut self) -> bool {
        let before = self.objects.len();
        let picked = std::mem::take(&mut self.picked);
        for (i, o) in std::mem::take(&mut self.objects).into_iter().enumerate() {
            let chosen = picked.contains(&i);
            if chosen && !o.locked {
                continue;
            }
            if chosen {
                self.picked.push(self.objects.len());
            }
            self.objects.push(o);
        }
        self.objects.len() != before
    }

    /// Where the camera's view lies on a canvas of `width` x `height`.
    pub fn frame_on(&self, width: u32, height: u32) -> Frame {
        self.frame.unwrap_or(Frame {
            centre: Vec2::new(width as f32 / 2.0, height as f32 / 2.0),
            height: height.max(1) as f32,
            mirror: false,
        })
    }

    /// The canvas (`width` x `height` before) was mapped by `f`, growing `scale` times: the view
    /// goes with it, its quarter turns into the camera's roll.
    pub fn canvas_mapped(&mut self, width: u32, height: u32, f: &dyn Fn(Vec2) -> Vec2, scale: f32) {
        let mut fr = self.frame_on(width, height);
        let o = f(fr.centre);
        let (x, y) = (f(fr.centre + Vec2::new(1.0, 0.0)) - o, f(fr.centre + Vec2::new(0.0, 1.0)) - o);
        let mirrored = x.x * y.y - x.y * y.x < 0.0;
        let turn = if mirrored { x.y.atan2(-x.x) } else { x.y.atan2(x.x) }.to_degrees();
        let roll = if fr.mirror { -turn } else { turn };
        self.camera.roll += roll;
        // (a light that follows the camera is turned back by as much: it lights the same sides)
        if self.light.follows_camera {
            let (s, c) = roll.to_radians().sin_cos();
            for d in [&mut self.light.direction, &mut self.light.second.direction] {
                *d = V3::new(d.x * c + d.y * s, d.y * c - d.x * s, d.z);
            }
        }
        fr.mirror ^= mirrored;
        fr.centre = o;
        fr.height = (fr.height * scale).max(1.0);
        self.frame = Some(fr);
    }

    /// The direction towards directional light 1 in the space.
    pub fn light_way(&self) -> V3 {
        self.way_of(self.light.direction)
    }

    /// The direction towards a light at `direction` (see [`Light::direction`]) in the space.
    pub fn way_of(&self, direction: V3) -> V3 {
        let d = direction.unit();
        if self.light.follows_camera {
            let (f, r, u) = self.camera.basis();
            (r * d.x + u * d.y - f * d.z).unit()
        } else {
            d
        }
    }
}

#[cfg(test)]
mod tests;
