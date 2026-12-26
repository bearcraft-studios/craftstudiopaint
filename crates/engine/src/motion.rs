//! Keyframed movement: a layer's or folder's place, scale, turn and opacity keyed on a timeline,
//! the map its picture is drawn through at a frame, and a picture's tiles drawn through such a map.
//!
//! A keyed layer keeps its own pixels untouched. Each frame is drawn from them through the frame's
//! map alone, and a keyed folder's map is joined to its layers' own before anything is drawn: no
//! picture is ever resampled twice.

use crate::animation::{Interp, NumKey, value_at};
use crate::blend::Px;
use crate::document::LayerId;
use crate::geom::{Affine, IRect, Vec2};
use crate::raster::{Raster, Reading, TILE};

/// What a keyed layer's keys can set, each on a curve of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// Where the centre of rotation stands on the canvas, pixels.
    PlaceX,
    PlaceY,
    /// The scale across and down, percent.
    ScaleX,
    ScaleY,
    /// The turn, degrees clockwise.
    Turn,
    /// The centre of rotation on the picture before it is moved, pixels.
    CentreX,
    CentreY,
    /// 0..1.
    Opacity,
}

/// How many channels there are.
pub const CHANNELS: usize = 8;

impl Channel {
    pub const ALL: [Channel; CHANNELS] = [
        Channel::PlaceX,
        Channel::PlaceY,
        Channel::ScaleX,
        Channel::ScaleY,
        Channel::Turn,
        Channel::CentreX,
        Channel::CentreY,
        Channel::Opacity,
    ];
    /// The name the project file keeps its curve under.
    pub const NAMES: [&'static str; CHANNELS] = ["x", "y", "scaleX", "scaleY", "turn", "centreX", "centreY", "opacity"];

    /// `v` kept to what the channel can be.
    pub fn clean(self, v: f32) -> f32 {
        let v = if v.is_finite() { v } else { self.still() };
        match self {
            Channel::Opacity => v.clamp(0.0, 1.0),
            Channel::ScaleX | Channel::ScaleY => v.clamp(-MOST_SCALE, MOST_SCALE),
            Channel::Turn => v.clamp(-MOST_TURN, MOST_TURN),
            _ => v.clamp(-MOST_PLACE, MOST_PLACE),
        }
    }

    /// Its value on a layer nothing has moved, a place apart.
    fn still(self) -> f32 {
        match self {
            Channel::ScaleX | Channel::ScaleY => 100.0,
            Channel::Opacity => 1.0,
            _ => 0.0,
        }
    }
}

/// The limits kept to (GUESS: ours, wide enough for anything drawn): percent, degrees, pixels.
const MOST_SCALE: f32 = 10_000.0;
const MOST_TURN: f32 = 36_000.0;
const MOST_PLACE: f32 = 1_000_000.0;

/// The rows the tool settings and the timeline show a layer's keys in: the whole transform, its
/// parts (the place, the scale, the turn, the centre of rotation) and the opacity (the official
/// help).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyRow {
    Transform,
    Place,
    Scale,
    Turn,
    Centre,
    Opacity,
}

impl KeyRow {
    pub const ALL: [KeyRow; 6] =
        [KeyRow::Transform, KeyRow::Place, KeyRow::Scale, KeyRow::Turn, KeyRow::Centre, KeyRow::Opacity];

    /// The channels its keys set.
    pub fn channels(self) -> &'static [Channel] {
        use Channel::*;
        match self {
            KeyRow::Transform => &[PlaceX, PlaceY, ScaleX, ScaleY, Turn, CentreX, CentreY],
            KeyRow::Place => &[PlaceX, PlaceY],
            KeyRow::Scale => &[ScaleX, ScaleY],
            KeyRow::Turn => &[Turn],
            KeyRow::Centre => &[CentreX, CentreY],
            KeyRow::Opacity => &[Opacity],
        }
    }
}

/// A row's key at a frame: every channel of the row keyed there, or only some (drawn smaller: the
/// official help).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowKey {
    pub whole: bool,
    pub interp: Interp,
}

/// Where a keyed layer stands at a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub place: Vec2,
    /// Percent across and down.
    pub scale: Vec2,
    /// Degrees clockwise.
    pub turn: f32,
    pub centre: Vec2,
}

impl Motion {
    /// Standing still about `centre`.
    pub fn still(centre: Vec2) -> Motion {
        Motion { place: centre, scale: Vec2::new(100.0, 100.0), turn: 0.0, centre }
    }

    /// The map from the layer's own pixels to the canvas (the format's public description: the
    /// point off the centre scaled, then turned, then put off the place).
    pub fn map(&self) -> Affine {
        let (s, c) = turn_sin_cos(self.turn);
        let (kx, ky) = (self.scale.x / 100.0, self.scale.y / 100.0);
        let (a, b, cc, d) = (c * kx, s * kx, -s * ky, c * ky);
        Affine {
            a,
            b,
            c: cc,
            d,
            e: self.place.x - (a * self.centre.x + cc * self.centre.y),
            f: self.place.y - (b * self.centre.x + d * self.centre.y),
        }
    }

    /// The centre of rotation put at `centre` (the layer's own pixels) with the picture staying
    /// where it is: the place follows it.
    pub fn with_centre(&self, centre: Vec2) -> Motion {
        Motion { place: self.map().apply(centre), centre, ..*self }
    }

    fn get(&self, c: Channel) -> f32 {
        match c {
            Channel::PlaceX => self.place.x,
            Channel::PlaceY => self.place.y,
            Channel::ScaleX => self.scale.x,
            Channel::ScaleY => self.scale.y,
            Channel::Turn => self.turn,
            Channel::CentreX => self.centre.x,
            Channel::CentreY => self.centre.y,
            Channel::Opacity => 1.0,
        }
    }
}

/// The sine and cosine of `degrees`, exact at the quarter turns (so a layer turned by one keeps
/// its pixels whole).
fn turn_sin_cos(degrees: f32) -> (f32, f32) {
    match degrees.rem_euclid(360.0) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        d => d.to_radians().sin_cos(),
    }
}

/// A layer with keyframes on a timeline: each channel's keys in frame order, and its value where it
/// has none.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerKeys {
    pub layer: LayerId,
    /// Enable keyframes on this layer: off, the keys are kept but nothing follows them (the
    /// official help: on again, they are back).
    pub on: bool,
    /// Each channel's value without keys; the opacity's is the layer's own, shown while it has no
    /// opacity key or its keyframes are off.
    pub base: [f32; CHANNELS],
    pub curves: [Vec<NumKey>; CHANNELS],
    /// Scaling keeps its proportions (Keep aspect ratio; measured on as shipped).
    pub keep_aspect: bool,
}

impl LayerKeys {
    /// Layer `layer` with its keyframes on and no key yet, its centre of rotation at `centre`
    /// (measured: the canvas's middle), `opacity` its own.
    pub fn new(layer: LayerId, centre: Vec2, opacity: f32) -> LayerKeys {
        let still = Motion::still(centre);
        LayerKeys {
            layer,
            on: true,
            base: Channel::ALL.map(|c| if c == Channel::Opacity { opacity } else { still.get(c) }),
            curves: Default::default(),
            keep_aspect: true,
        }
    }

    pub fn curve(&self, c: Channel) -> &[NumKey] {
        self.curves.get(c as usize).map_or(&[], Vec::as_slice)
    }

    pub fn curve_mut(&mut self, c: Channel) -> Option<&mut Vec<NumKey>> {
        self.curves.get_mut(c as usize)
    }

    fn base_of(&self, c: Channel) -> f32 {
        self.base.get(c as usize).copied().unwrap_or(c.still())
    }

    /// The layer's own opacity (see [`LayerKeys::base`]).
    pub fn own_opacity(&self) -> f32 {
        self.base_of(Channel::Opacity)
    }

    pub fn set_own_opacity(&mut self, v: f32) {
        if let Some(b) = self.base.get_mut(Channel::Opacity as usize) {
            *b = Channel::Opacity.clean(v);
        }
    }

    /// Channel `c`'s value at `frame`: the first key's before it, the last's after, between two by
    /// the first's way of moving on; without keys its own value.
    pub fn value(&self, c: Channel, frame: u32) -> f32 {
        value_at(self.curve(c), frame).unwrap_or_else(|| self.base_of(c))
    }

    /// The keyed opacity at `frame` (none without opacity keys: the layer's own shows).
    pub fn opacity_at(&self, frame: u32) -> Option<f32> {
        value_at(self.curve(Channel::Opacity), frame)
    }

    pub fn motion_at(&self, frame: u32) -> Motion {
        let v = |c| self.value(c, frame);
        Motion {
            place: Vec2::new(v(Channel::PlaceX), v(Channel::PlaceY)),
            scale: Vec2::new(v(Channel::ScaleX), v(Channel::ScaleY)),
            turn: v(Channel::Turn),
            centre: Vec2::new(v(Channel::CentreX), v(Channel::CentreY)),
        }
    }

    /// The map drawing the layer at `frame` (none: it stands where it is).
    pub fn map_at(&self, frame: u32) -> Option<Affine> {
        Some(self.motion_at(frame).map()).filter(|m| *m != Affine::IDENTITY && m.is_finite())
    }

    /// Channel `c` keyed at `frame`: a key there takes the value and keeps its way of moving on, a
    /// new one moves on by `interp`.
    pub fn set(&mut self, c: Channel, frame: u32, value: f32, interp: Interp) {
        let value = c.clean(value);
        let Some(keys) = self.curve_mut(c) else { return };
        match keys.binary_search_by_key(&frame, |k| k.frame) {
            Ok(i) => {
                if let Some(k) = keys.get_mut(i) {
                    k.value = value;
                }
            }
            Err(i) => keys.insert(i, NumKey { frame, value, interp }),
        }
    }

    /// The layer stood at `to` at `frame`. Its first transform key keys every part; after it, only
    /// the parts that change there (the official help: a key whose other parts stay as the key
    /// before set them is a small one). Whether anything was keyed.
    pub fn set_motion(&mut self, frame: u32, to: Motion, interp: Interp) -> bool {
        let first = KeyRow::Transform.channels().iter().all(|c| self.curve(*c).is_empty());
        let now = self.motion_at(frame);
        let mut any = false;
        for row in [KeyRow::Place, KeyRow::Scale, KeyRow::Turn, KeyRow::Centre] {
            let moved = row.channels().iter().any(|c| to.get(*c) != now.get(*c));
            if first || moved {
                for c in row.channels() {
                    self.set(*c, frame, to.get(*c), interp);
                }
                any = true;
            }
        }
        any
    }

    /// `row`'s key at `frame` (none: no channel of it is keyed there).
    pub fn key_at(&self, row: KeyRow, frame: u32) -> Option<RowKey> {
        let mut keys = row.channels().iter().map(|c| self.curve(*c).iter().find(|k| k.frame == frame));
        let whole = keys.clone().all(|k| k.is_some());
        keys.find_map(|k| k).map(|k| RowKey { whole, interp: k.interp })
    }

    /// Every channel of `row` keyed at `frame` as it stands there; whether a key was missing.
    pub fn add_key(&mut self, row: KeyRow, frame: u32, interp: Interp) -> bool {
        let mut any = false;
        for c in row.channels() {
            if !self.curve(*c).iter().any(|k| k.frame == frame) {
                self.set(*c, frame, self.value(*c, frame), interp);
                any = true;
            }
        }
        any
    }

    /// `row`'s keys at `frame` taken away; whether there were any.
    pub fn remove_key(&mut self, row: KeyRow, frame: u32) -> bool {
        let mut any = false;
        for c in row.channels() {
            let Some(keys) = self.curve_mut(*c) else { continue };
            let before = keys.len();
            keys.retain(|k| k.frame != frame);
            any |= keys.len() != before;
        }
        any
    }

    /// `row`'s keys at `frame` moving on by `interp`; whether that changed any.
    pub fn set_interp(&mut self, row: KeyRow, frame: u32, interp: Interp) -> bool {
        let mut any = false;
        for c in row.channels() {
            for k in self.curve_mut(*c).into_iter().flatten().filter(|k| k.frame == frame && k.interp != interp) {
                k.interp = interp;
                any = true;
            }
        }
        any
    }

    /// The frames `row` has a key at, in order.
    pub fn frames(&self, row: KeyRow) -> Vec<u32> {
        let mut out: Vec<u32> = row.channels().iter().flat_map(|c| self.curve(*c).iter().map(|k| k.frame)).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Whether it has any key at all.
    pub fn any_key(&self) -> bool {
        self.curves.iter().any(|c| !c.is_empty())
    }

    /// Every key's frame put through `f` (none: the key goes), the keys kept in order and one to a
    /// frame.
    pub fn move_frames(&mut self, f: impl Fn(u32) -> Option<u32>) {
        for keys in &mut self.curves {
            let mut out: Vec<NumKey> =
                keys.iter().filter_map(|k| f(k.frame).map(|frame| NumKey { frame, ..*k })).collect();
            out.sort_by_key(|k| k.frame);
            out.dedup_by_key(|k| k.frame);
            *keys = out;
        }
    }

    /// The keys following a change of the whole canvas: places and centres put through `point` (a
    /// map taking each axis on its own), the two ways swapped when the canvas is turned on its side
    /// (`swap`), the turns the other way when it is mirrored (`mirror`).
    pub fn follow_canvas(&mut self, point: &dyn Fn(Vec2) -> Vec2, swap: bool, mirror: bool) {
        let across = |v: f32| if swap { point(Vec2::new(0.0, v)).x } else { point(Vec2::new(v, 0.0)).x };
        let down = |v: f32| if swap { point(Vec2::new(v, 0.0)).y } else { point(Vec2::new(0.0, v)).y };
        let pairs = [
            (Channel::PlaceX as usize, Channel::PlaceY as usize),
            (Channel::CentreX as usize, Channel::CentreY as usize),
        ];
        if swap {
            for (x, y) in pairs.into_iter().chain([(Channel::ScaleX as usize, Channel::ScaleY as usize)]) {
                self.curves.swap(x, y);
                self.base.swap(x, y);
            }
        }
        for (x, y) in pairs {
            for (c, f) in [(x, &across as &dyn Fn(f32) -> f32), (y, &down)] {
                if let Some(b) = self.base.get_mut(c) {
                    *b = f(*b);
                }
                for k in self.curves.get_mut(c).into_iter().flatten() {
                    k.value = f(k.value);
                }
            }
        }
        if mirror {
            if let Some(b) = self.base.get_mut(Channel::Turn as usize) {
                *b = -*b;
            }
            for k in self.curve_mut(Channel::Turn).into_iter().flatten() {
                k.value = -k.value;
            }
        }
    }
}

/// `own`, then `outer` (a layer's map within its folder's): none when neither moves anything.
pub fn joined(own: Option<Affine>, outer: Option<Affine>) -> Option<Affine> {
    match (own, outer) {
        (Some(a), Some(b)) => Some(a.then(b)),
        (a, b) => a.or(b),
    }
}

/// What lies past a picture's edges as it is moved: nothing, or its edge going on (a mask's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Past {
    Clear,
    Edge,
}

/// The part of a picture tile (`tx`, `ty`) is drawn from when `back` (a map's inverse) leads from
/// the canvas to it, with the neighbours a point between pixels reads.
fn source_area(back: Affine, tx: u32, ty: u32, reach: f32) -> IRect {
    let (x0, y0) = ((tx * TILE) as f32 - reach, (ty * TILE) as f32 - reach);
    let side = TILE as f32 + 2.0 * reach;
    let mut lo = Vec2::new(f32::INFINITY, f32::INFINITY);
    let mut hi = Vec2::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
    for (dx, dy) in [(0.0, 0.0), (side, 0.0), (0.0, side), (side, side)] {
        let p = back.apply(Vec2::new(x0 + dx, y0 + dy));
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    if !(lo.is_finite() && hi.is_finite()) {
        return IRect::EMPTY;
    }
    // (a float past a whole number's range stops at its end)
    IRect::new(
        (lo.x.floor() as i32).saturating_sub(1),
        (lo.y.floor() as i32).saturating_sub(1),
        (hi.x.ceil() as i32).saturating_add(1),
        (hi.y.ceil() as i32).saturating_add(1),
    )
}

/// The part of `area` a picture within `bounds` has (with its edge going on, the edge's pixels the
/// area reads past it).
fn readable(area: IRect, bounds: IRect, past: Past) -> IRect {
    match past {
        Past::Clear => area.intersect(bounds),
        Past::Edge => IRect::new(
            area.x0.clamp(0, bounds.x1 - 1),
            area.y0.clamp(0, bounds.y1 - 1),
            area.x1.clamp(1, bounds.x1),
            area.y1.clamp(1, bounds.y1),
        ),
    }
}

/// What tile (`tx`, `ty`) of picture `r` drawn through `m` is drawn from, each stored tile's version
/// handed to `seen` (`reach`: the pixels round the tile it also looks at); whether any is stored.
pub fn moved_versions(
    r: &Raster,
    m: Affine,
    (tx, ty): (u32, u32),
    reach: f32,
    past: Past,
    seen: &mut dyn FnMut(u64),
) -> bool {
    let Some(back) = m.inverse() else { return false };
    let mut any = false;
    for (sx, sy) in r.tiles_in(readable(source_area(back, tx, ty, reach), r.bounds(), past)) {
        let v = r.tile_version(sx, sy);
        seen(v);
        any |= v != 0;
    }
    any
}

/// Tile (`tx`, `ty`) of picture `r` drawn through `m`: each pixel read back from the picture between
/// the four nearest (the format's public description: that close to the pixels the app writes),
/// premultiplied 0..1. None when nothing of it lands there.
pub fn moved_tile(r: &Raster, m: Affine, tx: u32, ty: u32, past: Past) -> Option<Vec<Px>> {
    let back = m.inverse()?;
    let bounds = r.bounds();
    let area = readable(source_area(back, tx, ty, 0.0), bounds, past);
    if area.is_empty() {
        return None;
    }
    // the tiles read, looked up once
    let (t0x, t0y) = (area.x0 as u32 / TILE, area.y0 as u32 / TILE);
    let (t1x, t1y) = ((area.x1 as u32 - 1) / TILE, (area.y1 as u32 - 1) / TILE);
    let cols = (t1x - t0x + 1) as usize;
    let read = |x: u32, y: u32| r.tile(x, y).map(|t| t.px.look());
    let tiles: Vec<Option<Reading>> = (t0y..=t1y).flat_map(|y| (t0x..=t1x).map(move |x| read(x, y))).collect();
    if tiles.iter().all(Option::is_none) {
        return None;
    }
    // a pixel's bytes
    let texel = |x: i32, y: i32| -> Px {
        let (x, y) = match past {
            Past::Clear if x < 0 || y < 0 || x >= bounds.x1 || y >= bounds.y1 => return [0.0; 4],
            Past::Clear => (x as u32, y as u32),
            Past::Edge => (x.clamp(0, bounds.x1 - 1) as u32, y.clamp(0, bounds.y1 - 1) as u32),
        };
        let (cx, cy) = (x / TILE, y / TILE);
        if cx < t0x || cy < t0y || cx > t1x || cy > t1y {
            return [0.0; 4];
        }
        let i = (cy - t0y) as usize * cols + (cx - t0x) as usize;
        let Some(Some(tile)) = tiles.get(i) else { return [0.0; 4] };
        let at = ((y % TILE) * TILE + x % TILE) as usize;
        tile.as_chunks::<4>().0.get(at).map_or([0.0; 4], |p| p.map(f32::from))
    };
    let side = TILE as i32;
    let mut out = Vec::with_capacity((side * side) as usize);
    for y in 0..side {
        for x in 0..side {
            let (cx, cy) = ((tx * TILE) as f32 + x as f32 + 0.5, (ty * TILE) as f32 + y as f32 + 0.5);
            let q = back.apply(Vec2::new(cx, cy));
            let (u, v) = (q.x - 0.5, q.y - 0.5);
            let (fx, fy) = (u.floor(), v.floor());
            let (kx, ky) = (settle(u - fx), settle(v - fy));
            let (ix, iy) = (fx as i32, fy as i32);
            let mut px = [0.0; 4];
            for (dx, dy, w) in
                [(0, 0, (1.0 - kx) * (1.0 - ky)), (1, 0, kx * (1.0 - ky)), (0, 1, (1.0 - kx) * ky), (1, 1, kx * ky)]
            {
                if w > 0.0 {
                    let t = texel(ix.saturating_add(dx), iy.saturating_add(dy));
                    for (o, v) in px.iter_mut().zip(t) {
                        *o += v * w;
                    }
                }
            }
            out.push(px.map(|v| v / 255.0));
        }
    }
    Some(out)
}

/// A share between two pixels with a map's rounding taken off: a layer moved by whole pixels reads
/// each pixel whole. (Shares under a thousandth change no byte.)
fn settle(k: f32) -> f32 {
    if k < 1e-3 {
        0.0
    } else if k > 1.0 - 1e-3 {
        1.0
    } else {
        k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Vec2, x: f32, y: f32) -> bool {
        a.distance(Vec2::new(x, y)) < 1e-3
    }

    #[test]
    fn a_layer_is_scaled_then_turned_about_its_centre_and_put_at_its_place() {
        // the format's public description: place + turn (scale (p - centre)), clockwise on screen
        let m = Motion {
            place: Vec2::new(200.0, 100.0),
            scale: Vec2::new(200.0, 50.0),
            turn: 90.0,
            centre: Vec2::new(10.0, 20.0),
        };
        let map = m.map();
        assert!(near(map.apply(Vec2::new(10.0, 20.0)), 200.0, 100.0), "the centre goes to the place");
        // 5 right of the centre: 10 across after scaling, down after a quarter turn clockwise
        assert!(near(map.apply(Vec2::new(15.0, 20.0)), 200.0, 110.0));
        assert!(near(map.apply(Vec2::new(10.0, 24.0)), 198.0, 100.0), "4 under it: 2 down, then left");
        assert_eq!(Motion::still(Vec2::new(432.0, 324.0)).map(), Affine::IDENTITY);
        // the centre moved on a layer that is moved: the picture stays, the place follows
        let c = m.with_centre(Vec2::new(33.0, -7.0));
        for p in [Vec2::ZERO, Vec2::new(50.0, 70.0), Vec2::new(-20.0, 9.0)] {
            assert!(c.map().apply(p).distance(map.apply(p)) < 1e-2);
        }
        assert_eq!(c.centre, Vec2::new(33.0, -7.0));
    }

    fn keys() -> LayerKeys {
        LayerKeys::new(7, Vec2::new(50.0, 40.0), 1.0)
    }

    #[test]
    fn places_scales_and_turns_ease_between_their_keys_as_the_opacity_does() {
        let mut k = keys();
        assert_eq!(k.map_at(5), None, "no keys: it stands where it is");
        let from = k.motion_at(0);
        k.set_motion(0, from, Interp::Smooth);
        k.set_motion(
            10,
            Motion { place: Vec2::new(150.0, 40.0), scale: Vec2::new(200.0, 200.0), turn: 90.0, ..from },
            Interp::Smooth,
        );
        // the smooth easing measured on the opacity: 10.4 % of the way two frames in, 89.6 % eight in
        let at = |f: u32| k.motion_at(f);
        for (f, share) in [(0, 0.0), (2, 0.104), (5, 0.5), (8, 0.896), (10, 1.0), (30, 1.0)] {
            assert!((at(f).place.x - (50.0 + 100.0 * share)).abs() < 1e-3, "frame {f}: {:?}", at(f));
            assert!((at(f).scale.y - (100.0 + 100.0 * share)).abs() < 1e-3);
            assert!((at(f).turn - 90.0 * share).abs() < 1e-3);
        }
        assert_eq!(at(5).place.y, 40.0);
        assert!(k.set_interp(KeyRow::Transform, 0, Interp::Linear));
        assert!((k.motion_at(2).turn - 18.0).abs() < 1e-4, "straight");
        assert!(k.set_interp(KeyRow::Transform, 0, Interp::Hold));
        assert_eq!(k.map_at(9), None, "held where it was until the next key");
        assert!(k.map_at(10).is_some());
    }

    #[test]
    fn the_first_key_sets_every_part_and_later_ones_only_what_changes() {
        let mut k = keys();
        let from = k.motion_at(0);
        assert!(k.set_motion(0, Motion { turn: 10.0, ..from }, Interp::Smooth));
        assert_eq!(k.key_at(KeyRow::Transform, 0), Some(RowKey { whole: true, interp: Interp::Smooth }));
        let now = k.motion_at(8);
        assert!(!k.set_motion(8, now, Interp::Smooth), "nothing changed: no key");
        assert!(k.set_motion(8, Motion { place: Vec2::new(9.0, 40.0), ..now }, Interp::Linear));
        // a small key: the place alone (the official help)
        assert_eq!(k.key_at(KeyRow::Transform, 8), Some(RowKey { whole: false, interp: Interp::Linear }));
        assert!(k.key_at(KeyRow::Place, 8).is_some_and(|k| k.whole) && k.key_at(KeyRow::Turn, 8).is_none());
        assert!(k.add_key(KeyRow::Transform, 8, Interp::Smooth) && !k.add_key(KeyRow::Transform, 8, Interp::Smooth));
        assert!(k.key_at(KeyRow::Transform, 8).is_some_and(|k| k.whole));
        assert_eq!(k.frames(KeyRow::Transform), [0, 8]);
        assert!(k.remove_key(KeyRow::Transform, 8) && k.frames(KeyRow::Transform) == [0]);
        assert!(k.key_at(KeyRow::Opacity, 0).is_none());
        // frames moved on and cut, as inserting and deleting frames do
        k.set(Channel::Opacity, 4, 0.5, Interp::Smooth);
        k.move_frames(|f| (f != 0).then_some(f + 3));
        assert_eq!((k.frames(KeyRow::Transform).len(), k.frames(KeyRow::Opacity)), (0, vec![7]));
    }

    #[test]
    fn keys_follow_the_canvas_cut_turned_and_mirrored() {
        // the same point of the picture lands on the same spot of the new canvas, whatever it is
        // (a 200 x 120 canvas)
        let mut k = keys();
        k.set_motion(0, Motion { place: Vec2::new(60.0, 30.0), ..k.motion_at(0) }, Interp::Smooth);
        let to = Motion {
            place: Vec2::new(120.0, 80.0),
            scale: Vec2::new(50.0, 150.0),
            turn: 30.0,
            centre: Vec2::new(70.0, 20.0),
        };
        k.set_motion(10, to, Interp::Smooth);
        type Case = (&'static str, fn(Vec2) -> Vec2, bool, bool);
        let cases: [Case; 4] = [
            ("cut", |p| Vec2::new(p.x - 12.0, p.y - 7.0), false, false),
            ("a quarter turn", |p| Vec2::new(120.0 - p.y, p.x), true, false),
            ("half a turn", |p| Vec2::new(200.0 - p.x, 120.0 - p.y), false, false),
            ("mirrored", |p| Vec2::new(200.0 - p.x, p.y), false, true),
        ];
        for (what, f, swap, mirror) in cases {
            let mut after = k.clone();
            after.follow_canvas(&f, swap, mirror);
            for frame in [0, 3, 7, 10, 14] {
                for p in [Vec2::new(5.0, 6.0), Vec2::new(90.0, 61.0)] {
                    let was = f(k.motion_at(frame).map().apply(p));
                    let now = after.motion_at(frame).map().apply(f(p));
                    assert!(was.distance(now) < 2e-2, "{what}, frame {frame}: {was:?} {now:?}");
                }
            }
        }
    }

    fn marked() -> Raster {
        let mut r = Raster::new(200, 130);
        for (x, y, c) in [(10, 10, [255, 0, 0, 255]), (63, 20, [0, 255, 0, 255]), (64, 20, [0, 0, 255, 255])] {
            r.set_pixel(x, y, c);
        }
        r
    }

    fn at(r: &Raster, m: Affine, x: u32, y: u32) -> [u8; 4] {
        moved_tile(r, m, x / TILE, y / TILE, Past::Clear)
            .map_or([0; 4], |t| t[((y % TILE) * TILE + x % TILE) as usize].map(|v| (v * 255.0).round() as u8))
    }

    #[test]
    fn whole_pixel_moves_and_quarter_turns_keep_every_pixel_and_half_moves_share_two() {
        let r = marked();
        let by = |x: f32, y: f32| Affine::translate(Vec2::new(x, y));
        // across a tile's edge, each pixel itself
        assert_eq!(at(&r, by(60.0, 70.0), 70, 80), [255, 0, 0, 255]);
        assert_eq!(
            (at(&r, by(60.0, 70.0), 123, 90), at(&r, by(60.0, 70.0), 124, 90)),
            ([0, 255, 0, 255], [0, 0, 255, 255])
        );
        assert_eq!(at(&r, by(60.0, 70.0), 71, 80)[3], 0);
        let turn = Motion { place: Vec2::new(100.0, 60.0), turn: 90.0, ..Motion::still(Vec2::new(60.0, 30.0)) }.map();
        // (10, 10)'s middle is 49.5 left of and 19.5 over the centre: 19.5 right and 49.5 up
        assert_eq!(at(&r, turn, 119, 10), [255, 0, 0, 255]);
        // half a pixel along: both neighbours half covered
        assert_eq!((at(&r, by(0.5, 0.0), 10, 10)[3], at(&r, by(0.5, 0.0), 11, 10)[3]), (128, 128));
        // nothing lands far off it, nor through a map with no way back
        assert!(moved_tile(&r, by(1000.0, 0.0), 0, 0, Past::Clear).is_none());
        assert!(moved_tile(&r, Affine::scale(0.0), 0, 0, Past::Clear).is_none());
    }

    #[test]
    fn a_masks_edge_goes_on_past_it_and_a_tile_knows_what_it_is_drawn_from() {
        let mut r = Raster::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                r.set_pixel(x, y, [0, 0, 0, if x < 8 { 255 } else { 0 }]);
            }
        }
        // moved 20 right: the hidden left edge goes on to the canvas's
        let m = Affine::translate(Vec2::new(20.0, 0.0));
        let t = moved_tile(&r, m, 0, 0, Past::Edge).unwrap();
        assert_eq!((t[0][3], t[27][3], t[28][3]), (1.0, 1.0, 0.0));
        assert_eq!(moved_tile(&r, m, 0, 0, Past::Clear).unwrap()[0][3], 0.0);
        // the versions: the tile drawn from, and nothing where nothing lands
        let mut seen = Vec::new();
        let big = marked();
        let right = |x: f32| Affine::translate(Vec2::new(x, 0.0));
        assert!(moved_versions(&big, right(128.0), (2, 0), 0.0, Past::Clear, &mut |v| seen.push(v)));
        assert!(seen.contains(&big.tile_version(0, 0)));
        assert!(!moved_versions(&big, right(900.0), (0, 0), 0.0, Past::Clear, &mut |_| ()));
        // a mask's edge is read however far it has gone
        assert!(moved_versions(&r, right(900.0), (0, 0), 0.0, Past::Edge, &mut |_| ()));
    }
}
