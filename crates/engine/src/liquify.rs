//! The liquify tool: each dab of a stroke pushes, swells, pinches or twirls what lies under a disc.
//!
//! The dabs move no pixels: a [`Warp`] keeps how far from each pixel the paint it shows was, the dabs
//! change that, and the pixels are read once from the picture as it was before. Read again by every dab
//! instead, a picture gets a little blurrier with each: forty strokes left nothing sharp under them.
//!
//! Known: the seven modes in their stored order and which way each goes, the amounts (a push
//! 0.75 times the strength along the move; a swell, pinch or twirl the strength times the move
//! over the size, never under 0.025 of it), the disc's rim ramp (at most 2.5 px, where nothing would
//! fold over it), strength and hardness 1 to 100. Ours: how the hardness shapes the disc, the dab
//! spacing, the pushes' disc swept along the way, the bilinear read with anti-aliasing (the nearest
//! pixel without).

use std::sync::Arc;

use crate::geom::{IRect, Vec2};
use crate::raster::{Px, Raster, TILE, TILE_BYTES, Tile, next_version};
use crate::selection::Selection;

/// The modes, in their stored order (0 to 6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LiquifyMode {
    #[default]
    Push,
    Expand,
    Pinch,
    PushLeft,
    PushRight,
    TwirlClockwise,
    TwirlAntiClockwise,
}

impl LiquifyMode {
    pub const ALL: [LiquifyMode; 7] = [
        LiquifyMode::Push,
        LiquifyMode::Expand,
        LiquifyMode::Pinch,
        LiquifyMode::PushLeft,
        LiquifyMode::PushRight,
        LiquifyMode::TwirlClockwise,
        LiquifyMode::TwirlAntiClockwise,
    ];
    pub const NAMES: [&'static str; 7] =
        ["Push", "Expand", "Pinch", "Push Left", "Push Right", "Twirl Clockwise", "Twirl Anti-Clockwise"];

    /// The mode with its opposite's effect (the tool's Alt): expand and pinch, the two sideways
    /// pushes and the two twirls change places; a push stays (ours).
    pub fn flipped(self) -> LiquifyMode {
        match self {
            LiquifyMode::Push => LiquifyMode::Push,
            LiquifyMode::Expand => LiquifyMode::Pinch,
            LiquifyMode::Pinch => LiquifyMode::Expand,
            LiquifyMode::PushLeft => LiquifyMode::PushRight,
            LiquifyMode::PushRight => LiquifyMode::PushLeft,
            LiquifyMode::TwirlClockwise => LiquifyMode::TwirlAntiClockwise,
            LiquifyMode::TwirlAntiClockwise => LiquifyMode::TwirlClockwise,
        }
    }
}

/// The tool's settings: brush size (px), mode, strength and hardness (1 to 100), anti-aliasing,
/// and "only refer to editing area" (stored; ours: no other effect yet).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Liquify {
    pub size: f32,
    pub mode: LiquifyMode,
    pub strength: f32,
    pub hardness: f32,
    pub anti_alias: bool,
    pub refer_dragged: bool,
}

impl Default for Liquify {
    /// The stored defaults: size 100, strength 70, hardness 50, refer dragged area off (ours:
    /// anti-aliasing on).
    fn default() -> Liquify {
        Liquify {
            size: 100.0,
            mode: LiquifyMode::Push,
            strength: 70.0,
            hardness: 50.0,
            anti_alias: true,
            refer_dragged: false,
        }
    }
}

/// The level cells under the strength and hardness rows.
pub const LEVELS: [f32; 5] = [10.0, 25.0, 50.0, 75.0, 100.0];

/// The disc's rim ramp (px), where a dab moves the paint less far than would fold it over there.
const RIM: f32 = 2.5;

/// Two pixels side by side from places further apart than this (px) are on two sides of a cut.
const CUT: f32 = 8.0;

/// How far (px) from a pixel's middle the paint it shows was.
type Shift = [f32; 2];

/// The pixels in a tile.
const TILE_PIXELS: usize = (TILE * TILE) as usize;

impl Liquify {
    /// Whether the mode carries the paint with the pen or sideways of it (the others work round the disc's middle).
    pub fn pushes(&self) -> bool {
        matches!(self.mode, LiquifyMode::Push | LiquifyMode::PushLeft | LiquifyMode::PushRight)
    }

    /// How far apart (px) a stroke's dabs fall (ours: a tenth of the size for the push, whose disc is
    /// swept from one to the next; half of it for the others, whose steps would show; a pixel at least).
    pub fn spacing(&self) -> f32 {
        (self.size / if self.mode == LiquifyMode::Push { 10.0 } else { 20.0 }).max(1.0)
    }

    /// The amount a dab carries along `moved` (canvas px since the last dab) at pressure-scaled
    /// strength `s` (0 to 1), signed as each mode takes it.
    fn amount(&self, moved: f32, s: f32) -> f32 {
        match self.mode {
            LiquifyMode::Push => 0.75 * s,
            LiquifyMode::PushLeft | LiquifyMode::PushRight => s,
            m => {
                let size = self.size.max(1.0);
                let a = if moved > 0.1f32.sqrt() && size > 1.0 { s * (moved / size).max(0.025) } else { 0.025 * s };
                if matches!(m, LiquifyMode::Expand | LiquifyMode::TwirlClockwise) { -a } else { a }
            }
        }
    }
}

/// One dab: its disc, and which way it takes what is under it.
struct Dab {
    mode: LiquifyMode,
    /// The stroke's last dab, this one, the way between them (length 1) and how long it is.
    from: Vec2,
    at: Vec2,
    along: Vec2,
    moved: f32,
    radius: f32,
    /// The rim's ramp (px) and the hardness (0 to 1).
    rim: f32,
    hardness: f32,
    amount: f32,
}

impl Dab {
    /// None when it moves nothing.
    fn new(l: &Liquify, from: Vec2, at: Vec2, pressure: f32) -> Option<Dab> {
        let radius = (l.size / 2.0).max(0.5);
        let s = (l.strength / 100.0).clamp(0.0, 1.0) * pressure.clamp(0.0, 1.0);
        let way = at - from;
        let moved = way.length();
        let amount = l.amount(moved, s);
        if !(from.is_finite() && at.is_finite() && radius.is_finite() && amount.is_finite())
            || amount == 0.0
            || (l.pushes() && moved <= 1e-3)
        {
            return None;
        }
        // Paint taken towards the rim or away from it would fold over there, and be torn, were the ramp
        // shorter than the way it goes: twice as long is smooth (ours). A push goes along the swept
        // disc's sides, and at its ends the disc's mean falls off over the way from dab to dab, longer
        // than the push itself: the ramp is on its sides alone.
        let furthest = match l.mode {
            LiquifyMode::Push => 0.0,
            LiquifyMode::PushLeft | LiquifyMode::PushRight => amount.abs() * moved,
            _ => amount.abs() * radius,
        };
        Some(Dab {
            mode: l.mode,
            from,
            at,
            along: way.normalized_or(Vec2::ZERO),
            moved,
            radius,
            rim: (2.0 * furthest).max(RIM).min(radius),
            hardness: (l.hardness / 100.0).clamp(0.0, 1.0),
            amount,
        })
    }

    fn pushes(&self) -> bool {
        matches!(self.mode, LiquifyMode::Push | LiquifyMode::PushLeft | LiquifyMode::PushRight)
    }

    /// The hardness's shape `r` px from the middle, without the rim's ramp (ours: full at 100, a bump
    /// gathered at the middle as it falls).
    fn shape(&self, r: f32) -> f32 {
        let t = r / self.radius;
        let bump = (1.0 - t * t) * (1.0 - t * t);
        bump + (1.0 - bump) * self.hardness
    }

    /// The rim's straight ramp `r` px from the middle.
    fn ramp(&self, r: f32) -> f32 {
        ((self.radius - r) / self.rim.max(1e-3)).clamp(0.0, 1.0)
    }

    /// The weight (0 to 1) of the point `p`. A push's is the disc's mean while it goes from the last dab
    /// to this one: laid whole at each dab instead, points near the rim come under one dab more or less
    /// than their neighbours, and an edge pushed there gets teeth as long as a dab's push.
    fn weight(&self, p: Vec2) -> f32 {
        if !self.pushes() {
            let r = p.distance(self.at);
            return if r >= self.radius { 0.0 } else { self.shape(r) * self.ramp(r) };
        }
        let d = p - self.from;
        let (x, y) = (d.dot(self.along), d.cross(self.along));
        let from_way = if self.mode == LiquifyMode::Push { 0.0 } else { x - x.clamp(0.0, self.moved) };
        let nearest = y.hypot(from_way);
        // along the way (in radii, seen from the point) the middle goes from `x` to `x - moved`; the disc is
        // over the point within `half` of it, and its shape there is h + (1 - h)(k - z^2)^2
        let k = 1.0 - (y / self.radius) * (y / self.radius);
        let half = k.max(0.0).sqrt();
        let (low, high) = (((x - self.moved) / self.radius).max(-half), (x / self.radius).min(half));
        if high <= low {
            return 0.0;
        }
        let sum = |z: f32| {
            let z2 = z * z;
            self.hardness * z + (1.0 - self.hardness) * z * (k * k - z2 * (2.0 / 3.0 * k - z2 / 5.0))
        };
        let mean = (sum(high) - sum(low)) * self.radius / self.moved;
        mean.clamp(0.0, 1.0) * self.ramp(nearest)
    }

    /// Where a point under the disc's full weight reads from: against the move for the pushes (the paint
    /// goes with the pen), out from or in to the middle, or round it.
    fn way(&self, p: Vec2) -> Vec2 {
        let a = self.amount;
        let v = self.at - self.from;
        let d = p - self.at;
        match self.mode {
            LiquifyMode::Push => v * -a,
            LiquifyMode::PushLeft => Vec2::new(-v.y, v.x) * a,
            LiquifyMode::PushRight => Vec2::new(v.y, -v.x) * a,
            LiquifyMode::Expand | LiquifyMode::Pinch => d * a,
            LiquifyMode::TwirlClockwise | LiquifyMode::TwirlAntiClockwise => Vec2::new(-d.y, d.x) * a,
        }
    }

    /// The pixels it can reach.
    fn area(&self) -> IRect {
        let there = IRect::around(self.at, self.radius);
        if self.pushes() { there.union(IRect::around(self.from, self.radius)) } else { there }
    }

    /// Whether it reaches into the tile whose middle is `middle`.
    fn reaches(&self, middle: Vec2) -> bool {
        let from = if self.pushes() { self.from } else { self.at };
        let t = (middle - from).dot(self.along).clamp(0.0, if self.pushes() { self.moved } else { 0.0 });
        middle.distance(from + self.along * t) < self.radius + TILE as f32 * std::f32::consts::FRAC_1_SQRT_2
    }
}

/// One picture or several of the same size as they were (the layers one drag works on), and how far from
/// each of their pixels the paint it shows now was then: what one liquify stroke after another does to
/// them, its pixels read once however many there were. The dabs
/// change the ways ([`Warp::dab`]); [`Warp::lay`] works the pixels out from them.
///
/// A copy shares the tiles neither has changed since.
#[derive(Clone, Debug)]
pub struct Warp {
    before: Vec<Raster>,
    /// The pictures' width and height.
    size: (u32, u32),
    /// By tile, row by row; none where nothing moved.
    ways: Vec<Option<Arc<Vec<Shift>>>>,
    /// The tiles changed since the pixels were last worked out.
    stale: Vec<(u32, u32)>,
    /// The pictures' stamps as this last left them.
    left: Vec<u64>,
}

impl Warp {
    /// `picture` as it is, nothing moved.
    pub fn of(picture: &Raster) -> Warp {
        Warp::of_all(&[picture])
    }

    /// `pictures` (all of one size) as they are, nothing moved.
    pub fn of_all(pictures: &[&Raster]) -> Warp {
        let (cols, rows) = pictures.first().map_or((0, 0), |p| p.grid());
        Warp {
            before: pictures.iter().map(|p| (*p).clone()).collect(),
            size: pictures.first().map_or((0, 0), |p| (p.width(), p.height())),
            ways: vec![None; cols as usize * rows as usize],
            stale: Vec::new(),
            left: pictures.iter().map(|p| p.stamp()).collect(),
        }
    }

    /// Whether `picture` is just as this left it: the next stroke can go on from here.
    pub fn left(&self, picture: &Raster) -> bool {
        self.left_all(&[picture])
    }

    /// Whether `pictures` are, in their order, just as this left them, and it worked on no others.
    pub fn left_all(&self, pictures: &[&Raster]) -> bool {
        self.stale.is_empty() && self.left.iter().copied().eq(pictures.iter().map(|p| p.stamp()))
    }

    /// This warp for `pictures` alone, all of them among those it left: the next stroke goes on from here
    /// with fewer layers chosen. None when one of them isn't as it left it.
    pub fn for_some(&self, pictures: &[&Raster]) -> Option<Warp> {
        if !self.stale.is_empty() || pictures.is_empty() {
            return None;
        }
        let which: Option<Vec<usize>> =
            pictures.iter().map(|p| self.left.iter().position(|s| *s == p.stamp())).collect();
        let before: Option<Vec<Raster>> = which?.into_iter().map(|i| self.before.get(i).cloned()).collect();
        Some(Warp {
            before: before?,
            size: self.size,
            ways: self.ways.clone(),
            stale: Vec::new(),
            left: pictures.iter().map(|p| p.stamp()).collect(),
        })
    }

    /// The bytes it holds that `other` doesn't, besides the picture's.
    pub fn bytes_beside(&self, other: Option<&Warp>) -> u64 {
        let shared = |i: usize, t: &Arc<Vec<Shift>>| {
            other.and_then(|o| o.ways.get(i)).and_then(Option::as_ref).is_some_and(|o| Arc::ptr_eq(o, t))
        };
        let own = self.ways.iter().enumerate().filter(|(i, t)| t.as_ref().is_some_and(|t| !shared(*i, t)));
        own.count() as u64 * size_of::<Shift>() as u64 * TILE_PIXELS as u64
    }

    /// Hands the pictures it reads from to `f` (to be packed with the app's other pictures).
    pub fn each_picture(&mut self, f: &mut impl FnMut(&mut Raster)) {
        self.before.iter_mut().for_each(f);
    }

    fn slot(&self, (tx, ty): (u32, u32)) -> usize {
        ty as usize * self.size.0.div_ceil(TILE) as usize + tx as usize
    }

    /// One dab at `at` (canvas px), the stroke's last dab at `from`, pressure `pressure` (0 to 1): what
    /// lies under the disc comes from where the mode takes it (only inside `selection` when there is
    /// one). Seen in the pixels once they are laid.
    pub fn dab(&mut self, l: &Liquify, from: Vec2, at: Vec2, pressure: f32, selection: Option<&Selection>) {
        let Some(dab) = Dab::new(l, from, at, pressure) else { return };
        let side = TILE as f32;
        let Some(any) = self.before.first() else { return };
        let tiles: Vec<(u32, u32)> = any
            .tiles_in(dab.area())
            .filter(|&(tx, ty)| dab.reaches(Vec2::new((tx as f32 + 0.5) * side, (ty as f32 + 0.5) * side)))
            .collect();
        let made = crate::par::map(&tiles, |t| self.moved_on(&dab, *t, selection));
        for (t, ways) in tiles.into_iter().zip(made) {
            let at = self.slot(t);
            if let (Some(ways), Some(slot)) = (ways, self.ways.get_mut(at)) {
                *slot = Some(Arc::new(ways));
                self.stale.push(t);
            }
        }
    }

    /// Tile `(tx, ty)`'s ways after `dab`: each point's way under it, then on by what the point it leads to
    /// had. None when the dab leaves the tile alone.
    fn moved_on(&self, dab: &Dab, (tx, ty): (u32, u32), selection: Option<&Selection>) -> Option<Vec<Shift>> {
        let had = self.ways.get(self.slot((tx, ty))).and_then(Option::as_ref);
        let mut made = None;
        let (x0, y0) = ((tx * TILE) as i32, (ty * TILE) as i32);
        let (w, h) = (self.size.0 as i32, self.size.1 as i32);
        for i in 0..TILE_PIXELS {
            let (x, y) = (x0 + (i as u32 % TILE) as i32, y0 + (i as u32 / TILE) as i32);
            if x >= w || y >= h {
                continue;
            }
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let k = dab.weight(p);
            let k = if k > 0.0 { k * selection.map_or(1.0, |s| s.amount(x, y)) } else { k };
            if k <= 0.0 {
                continue;
            }
            let way = dab.way(p) * k;
            let [dx, dy] = self.way_between(p + way);
            let made =
                made.get_or_insert_with(|| had.map_or_else(|| vec![[0.0; 2]; TILE_PIXELS], |t| t.as_ref().clone()));
            if let Some(slot) = made.get_mut(i) {
                *slot = [way.x + dx, way.y + dy];
            }
        }
        made
    }

    /// Pixel `(x, y)`'s way; past the picture's edges the edge's.
    fn way_at(&self, x: i32, y: i32) -> Shift {
        let x = x.clamp(0, (self.size.0 as i32 - 1).max(0)) as u32;
        let y = y.clamp(0, (self.size.1 as i32 - 1).max(0)) as u32;
        let Some(Some(t)) = self.ways.get(self.slot((x / TILE, y / TILE))) else { return [0.0; 2] };
        t.get((y % TILE * TILE + x % TILE) as usize).copied().unwrap_or_default()
    }

    /// The way at `p`, between the pixels' middles round it.
    fn way_between(&self, p: Vec2) -> Shift {
        let (x, y) = (p.x - 0.5, p.y - 0.5);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let (ix, iy) = (x.floor() as i32, y.floor() as i32);
        let four = match self.inside_a_tile(ix, iy) {
            Some((tile, at)) => {
                let Some(Some(t)) = self.ways.get(self.slot(tile)) else { return [0.0; 2] };
                match (t.get(at..at + 2), t.get(at + TILE as usize..at + TILE as usize + 2)) {
                    (Some(&[a, b]), Some(&[c, d])) => [a, b, c, d],
                    _ => return [0.0; 2],
                }
            }
            None => {
                let (jx, jy) = (ix.saturating_add(1), iy.saturating_add(1));
                [self.way_at(ix, iy), self.way_at(jx, iy), self.way_at(ix, jy), self.way_at(jx, jy)]
            }
        };
        let [[ax, ay], [bx, by], [cx, cy], [dx, dy]] = four;
        let mix = |a: f32, b: f32, c: f32, d: f32| {
            let (top, bottom) = (a + (b - a) * fx, c + (d - c) * fx);
            top + (bottom - top) * fy
        };
        [mix(ax, bx, cx, dx), mix(ay, by, cy, dy)]
    }

    /// The tile pixel `(x, y)` and its three next neighbours (right, below) lie in, and which of its
    /// pixels it is; none when they don't lie in one.
    fn inside_a_tile(&self, x: i32, y: i32) -> Option<((u32, u32), usize)> {
        let (w, h) = self.size;
        let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
        let (px, py) = (x % TILE, y % TILE);
        (x < w - 1 && y < h - 1 && px != TILE - 1 && py != TILE - 1)
            .then_some(((x / TILE, y / TILE), (py * TILE + px) as usize))
    }

    /// Works the pixels of `picture` out where dabs moved them since this was last done: smoothed
    /// (`smooth`: read between the pixels, several times over where much came together) or each the
    /// nearest pixel as it was. True when that changed any.
    pub fn lay(&mut self, picture: &mut Raster, smooth: bool) -> bool {
        self.lay_all(&mut [picture], smooth)
    }

    /// [`Warp::lay`] for the pictures it was made of, in their order.
    pub fn lay_all(&mut self, pictures: &mut [&mut Raster], smooth: bool) -> bool {
        let mut stale = std::mem::take(&mut self.stale);
        stale.sort_unstable();
        stale.dedup();
        let from: Vec<IRect> = stale.iter().map(|t| self.read_from(*t)).collect();
        let at: Vec<(usize, (u32, u32), IRect)> =
            (0..self.before.len()).flat_map(|i| stale.iter().zip(&from).map(move |(t, r)| (i, *t, *r))).collect();
        // (none: clear)
        let made = crate::par::map(&at, |(i, t, from)| {
            let b = self.before.get(*i)?;
            // nothing painted where this tile comes from
            if b.tiles_in(*from).all(|(tx, ty)| b.tile(tx, ty).is_none()) {
                return None;
            }
            Some(self.read_tile(b, *t, smooth)).filter(|px| px.iter().any(|v| *v != 0))
        });
        let mut changed = false;
        for ((i, (tx, ty), _), px) in at.into_iter().zip(made) {
            let Some(picture) = pictures.get_mut(i) else { continue };
            let same = match (picture.tile(tx, ty), &px) {
                (Some(was), Some(px)) => *was.px.read() == **px,
                (Some(was), None) => was.px.read().iter().all(|v| *v == 0),
                (None, px) => px.is_none(),
            };
            if same {
                continue;
            }
            picture.set_tile(tx, ty, px.map(|px| Arc::new(Tile { px: Px::from(px), version: next_version() })));
            changed = true;
        }
        self.left = pictures.iter().map(|p| p.stamp()).collect();
        changed
    }

    /// Where the paint tile `(tx, ty)` shows may have been.
    fn read_from(&self, (tx, ty): (u32, u32)) -> IRect {
        let (x0, y0) = ((tx * TILE) as i32, (ty * TILE) as i32);
        let far = |d: f32| (d.min(1e6).ceil() as i32) + 3;
        let ways = self.ways.get(self.slot((tx, ty))).and_then(Option::as_ref);
        let (dx, dy) = ways.map_or((0.0, 0.0), |t| {
            t.iter().fold((0.0f32, 0.0f32), |(x, y), [dx, dy]| (x.max(dx.abs()), y.max(dy.abs())))
        });
        let (dx, dy, side) = (far(dx), far(dy), TILE as i32);
        IRect::new(x0 - dx, y0 - dy, x0 + side + dx, y0 + side + dy)
    }

    /// Tile `(tx, ty)`'s pixels of the picture that was `before`.
    fn read_tile(&self, before: &Raster, (tx, ty): (u32, u32), smooth: bool) -> Box<[u8]> {
        let was = before.tile(tx, ty);
        let mut px: Box<[u8]> = was.map_or_else(|| Box::from([0; TILE_BYTES]), |t| Box::from(&*t.px.read()));
        let Some(Some(ways)) = self.ways.get(self.slot((tx, ty))) else { return px };
        let (x0, y0) = ((tx * TILE) as i32, (ty * TILE) as i32);
        let (w, h) = (self.size.0 as i32, self.size.1 as i32);
        for (i, (&[dx, dy], out)) in ways.iter().zip(px.as_chunks_mut::<4>().0).enumerate() {
            let (x, y) = (x0 + (i as u32 % TILE) as i32, y0 + (i as u32 / TILE) as i32);
            if (dx == 0.0 && dy == 0.0) || x >= w || y >= h {
                continue;
            }
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let read = if smooth {
                match self.gathered(x, y, [dx, dy]) {
                    1 => self.between(before, p + Vec2::new(dx, dy)),
                    n => self.gather(before, p, n),
                }
            } else {
                self.nearest(before, p + Vec2::new(dx, dy))
            };
            *out = read.map(|c| c.round().clamp(0.0, 255.0) as u8);
        }
        px
    }

    /// How many reads each way pixel `(x, y)`, whose way is `way`, takes: as many as the pixels between it and
    /// its neighbours' places, four at most, one until there are half as many again. A neighbour from
    /// further than [`CUT`] lies past a cut (a selection's edge, a hard rim), nothing between them to read.
    fn gathered(&self, x: i32, y: i32, [dx, dy]: Shift) -> u32 {
        let apart = |ox: i32, oy: i32| {
            let [nx, ny] = self.way_at(x + ox, y + oy);
            let (ax, ay) = (ox as f32 + nx - dx, oy as f32 + ny - dy);
            ax * ax + ay * ay
        };
        let round = [apart(1, 0), apart(-1, 0), apart(0, 1), apart(0, -1)];
        let far = round.into_iter().filter(|a| *a <= CUT * CUT).fold(0.0, f32::max);
        if far <= 1.5 * 1.5 { 1 } else { (far.sqrt().ceil() as u32).clamp(2, 4) }
    }

    /// The mean of `n` x `n` reads over the pixel at `p`.
    fn gather(&self, before: &Raster, p: Vec2, n: u32) -> [f32; 4] {
        let mut sum = [0.0; 4];
        for j in 0..n {
            for i in 0..n {
                let at = |k: u32| (k as f32 + 0.5) / n as f32 - 0.5;
                let q = p + Vec2::new(at(i), at(j));
                let [dx, dy] = self.way_between(q);
                for (s, v) in sum.iter_mut().zip(self.between(before, q + Vec2::new(dx, dy))) {
                    *s += v;
                }
            }
        }
        sum.map(|v| v / (n * n) as f32)
    }

    /// The picture as it was, the pixel nearest `p` (clear outside it).
    fn nearest(&self, before: &Raster, p: Vec2) -> [f32; 4] {
        self.was(before, p.x.floor() as i32, p.y.floor() as i32)
    }

    /// Pixel `(x, y)` of the picture as it was, clear outside it.
    fn was(&self, before: &Raster, x: i32, y: i32) -> [f32; 4] {
        match (u32::try_from(x), u32::try_from(y)) {
            (Ok(x), Ok(y)) if x < self.size.0 && y < self.size.1 => before.pixel(x, y).map(f32::from),
            _ => [0.0; 4],
        }
    }

    /// The picture as it was, read between the pixels' middles at `p` (premultiplied, so clear pixels carry
    /// no colour).
    fn between(&self, before: &Raster, p: Vec2) -> [f32; 4] {
        let (x, y) = (p.x - 0.5, p.y - 0.5);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let (ix, iy) = (x.floor() as i32, y.floor() as i32);
        let [a, b, c, d] = match self.inside_a_tile(ix, iy) {
            Some(((tx, ty), at)) => {
                let Some(t) = before.tile(tx, ty) else { return [0.0; 4] };
                let row = |at: usize| match t.px.get(at * 4..at * 4 + 8) {
                    Some(&[r, g, b, a, s, h, c, o]) => ([r, g, b, a].map(f32::from), [s, h, c, o].map(f32::from)),
                    _ => ([0.0; 4], [0.0; 4]),
                };
                let ((a, b), (c, d)) = (row(at), row(at + TILE as usize));
                [a, b, c, d]
            }
            None => {
                let (jx, jy) = (ix.saturating_add(1), iy.saturating_add(1));
                [self.was(before, ix, iy), self.was(before, jx, iy), self.was(before, ix, jy), self.was(before, jx, jy)]
            }
        };
        mix(mix(a, b, fx), mix(c, d, fx), fy)
    }
}

/// `a` to `b`, `f` of the way.
fn mix([a, b, c, d]: [f32; 4], [e, f, g, h]: [f32; 4], t: f32) -> [f32; 4] {
    [a + (e - a) * t, b + (f - b) * t, c + (g - c) * t, d + (h - d) * t]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 200 x 200 canvas with a black column 4 px wide at x = 98..102.
    fn column() -> Raster {
        let mut r = Raster::new(200, 200);
        for y in 0..200 {
            for x in 98..102 {
                r.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        r
    }

    /// The middle of the column's ink on row `y`.
    fn ink_x(r: &Raster, y: u32) -> f32 {
        let (mut sum, mut n) = (0.0, 0.0);
        for x in 0..200 {
            let a = f32::from(r.pixel(x, y)[3]);
            sum += a * (x as f32 + 0.5);
            n += a;
        }
        if n > 0.0 { sum / n } else { f32::NAN }
    }

    /// One dab laid on `r`; whether it changed any pixel.
    fn dab(r: &mut Raster, l: &Liquify, from: Vec2, at: Vec2, pressure: f32, sel: Option<&Selection>) -> bool {
        let mut w = Warp::of(r);
        w.dab(l, from, at, pressure, sel);
        w.lay(r, l.anti_alias)
    }

    /// A stroke's dabs along `path`, pressed hard.
    fn stroke(w: &mut Warp, l: &Liquify, path: &[Vec2]) {
        let mut last = path[0];
        for p in path {
            while last.distance(*p) >= l.spacing() {
                let next = last + (*p - last) * (l.spacing() / last.distance(*p));
                w.dab(l, last, next, 1.0, None);
                last = next;
            }
        }
    }

    /// A picture of `side` x `side` whose pixels are ink where `ink` says so.
    fn drawn(side: u32, ink: impl Fn(u32, u32) -> bool) -> Raster {
        let mut r = Raster::new(side, side);
        for y in 0..side {
            for x in 0..side {
                if ink(x, y) {
                    r.set_pixel(x, y, [0, 0, 0, 255]);
                }
            }
        }
        r
    }

    #[test]
    fn a_push_carries_the_paint_along_the_move() {
        let mut r = column();
        let l = Liquify { size: 60.0, hardness: 100.0, ..Liquify::default() };
        // a dab moving right 10 px over the column's middle
        let changed = dab(&mut r, &l, Vec2::new(90.0, 100.0), Vec2::new(100.0, 100.0), 1.0, None);
        assert!(changed);
        // 0.75 x 0.7 of the move: about 5 px right at the middle, nothing far off
        let moved = ink_x(&r, 100) - 100.0;
        assert!((moved - 5.25).abs() < 0.6, "{moved}");
        assert!((ink_x(&r, 10) - 100.0).abs() < 1e-3);
        // a sideways push left of a move to the right goes up the screen: the column stays
        let mut r = column();
        let left = Liquify { mode: LiquifyMode::PushLeft, ..l };
        dab(&mut r, &left, Vec2::new(100.0, 110.0), Vec2::new(100.0, 100.0), 1.0, None);
        // moving up, its left is towards smaller x
        assert!(ink_x(&r, 100) < 99.0, "{}", ink_x(&r, 100));
        let mut r = column();
        dab(
            &mut r,
            &Liquify { mode: LiquifyMode::PushRight, ..l },
            Vec2::new(100.0, 110.0),
            Vec2::new(100.0, 100.0),
            1.0,
            None,
        );
        assert!(ink_x(&r, 100) > 101.0, "{}", ink_x(&r, 100));
    }

    #[test]
    fn expand_and_pinch_and_the_twirls_go_opposite_ways() {
        // a dab beside the column: expanding pushes it away, pinching pulls it in
        let at = Vec2::new(80.0, 100.0);
        let l = Liquify { size: 80.0, hardness: 100.0, strength: 100.0, ..Liquify::default() };
        let mut ex = column();
        dab(&mut ex, &Liquify { mode: LiquifyMode::Expand, ..l }, at, at, 1.0, None);
        let mut pi = column();
        dab(&mut pi, &Liquify { mode: LiquifyMode::Pinch, ..l }, at, at, 1.0, None);
        assert!(ink_x(&ex, 100) > 100.0 && ink_x(&pi, 100) < 100.0, "{} {}", ink_x(&ex, 100), ink_x(&pi, 100));
        // standing still the amount is 0.025 of the strength: half a pixel at 20 px out
        assert!((ink_x(&ex, 100) - 100.0 - 0.5).abs() < 0.2, "{}", ink_x(&ex, 100));
        // twirled clockwise round a middle left of the column, the column's rows above it go right
        // (clockwise on the screen), below it left
        let mut cw = column();
        dab(&mut cw, &Liquify { mode: LiquifyMode::TwirlClockwise, ..l }, at, at, 1.0, None);
        assert!(ink_x(&cw, 95) > 100.0 + 0.05 && ink_x(&cw, 105) < 100.0 - 0.05);
        let mut acw = column();
        dab(&mut acw, &Liquify { mode: LiquifyMode::TwirlAntiClockwise, ..l }, at, at, 1.0, None);
        assert!(ink_x(&acw, 95) < 100.0 - 0.05 && ink_x(&acw, 105) > 100.0 + 0.05);
        // Alt's opposite modes
        assert_eq!(LiquifyMode::Expand.flipped(), LiquifyMode::Pinch);
        assert_eq!(LiquifyMode::TwirlClockwise.flipped(), LiquifyMode::TwirlAntiClockwise);
        assert_eq!(LiquifyMode::PushLeft.flipped(), LiquifyMode::PushRight);
    }

    #[test]
    fn the_disc_ends_in_a_ramp_of_two_and_a_half_pixels_and_softer_gathers_at_the_middle() {
        let at = Vec2::new(60.0, 60.0);
        let weight = |hardness: f32, r: f32| {
            let l = Liquify { hardness, size: 100.0, mode: LiquifyMode::Expand, ..Liquify::default() };
            Dab::new(&l, at, at, 1.0).unwrap().weight(at + Vec2::new(r, 0.0))
        };
        assert_eq!(weight(100.0, 10.0), 1.0);
        assert!((weight(100.0, 48.75) - 0.5).abs() < 1e-4);
        assert_eq!(weight(100.0, 50.0), 0.0);
        assert!(weight(1.0, 40.0) < 0.2 && weight(1.0, 2.0) > 0.95);
        // nothing to move, nothing changed; no move, no push
        let l = Liquify { hardness: 100.0, ..Liquify::default() };
        let mut r = Raster::new(50, 50);
        assert!(!dab(&mut r, &l, Vec2::new(10.0, 25.0), Vec2::new(25.0, 25.0), 1.0, None));
        let mut r = column();
        assert!(!dab(&mut r, &l, Vec2::new(100.0, 100.0), Vec2::new(100.0, 100.0), 1.0, None));
        assert!(!dab(&mut r, &l, Vec2::new(f32::NAN, 100.0), Vec2::new(100.0, 100.0), 1.0, None));
    }

    #[test]
    fn a_swept_push_weighs_as_the_discs_laid_one_after_another_on_the_way() {
        for hardness in [1.0, 40.0, 100.0] {
            let l = Liquify { size: 100.0, hardness, ..Liquify::default() };
            let (from, at) = (Vec2::new(100.0, 100.0), Vec2::new(108.0, 106.0));
            let swept = Dab::new(&l, from, at, 1.0).unwrap();
            // (without the rim's ramp, which is the whole way's, not each disc's)
            for p in [(104.0, 103.0), (130.0, 90.0), (60.0, 110.0), (146.0, 128.0), (95.0, 143.0)] {
                let p = Vec2::new(p.0, p.1);
                let mean = (0..2000)
                    .map(|k| p.distance(from + (at - from) * ((k as f32 + 0.5) / 2000.0)))
                    .map(|r| if r < 50.0 { swept.shape(r) } else { 0.0 })
                    .sum::<f32>()
                    / 2000.0;
                let want = mean * swept.ramp((p - from).cross(at - from).abs() / 10.0);
                assert!((swept.weight(p) - want).abs() < 2e-3, "{hardness} {p:?}: {} {want}", swept.weight(p));
            }
        }
    }

    #[test]
    fn no_dab_folds_the_picture_over() {
        // neighbours keep their order under every mode's dab at the hardest and strongest
        for size in [30.0, 147.0, 700.0] {
            for mode in LiquifyMode::ALL {
                let l = Liquify { size, mode, strength: 100.0, hardness: 100.0, ..Liquify::default() };
                let side = size as u32 + 160;
                let mut w = Warp::of(&Raster::new(side, side));
                let at = Vec2::new(side as f32 / 2.0, side as f32 / 2.0);
                w.dab(&l, at - Vec2::new(l.spacing(), 0.0), at, 1.0, None);
                let mut least = f32::MAX;
                for y in 0..side as i32 {
                    for x in 0..side as i32 {
                        let [dx, dy] = w.way_at(x, y);
                        least = least.min(1.0 + w.way_at(x + 1, y)[0] - dx).min(1.0 + w.way_at(x, y + 1)[1] - dy);
                    }
                }
                assert!(least > 0.0, "{mode:?} at {size}: {least}");
            }
        }
    }

    #[test]
    fn strokes_one_after_another_blur_no_more_than_one() {
        let stripes = drawn(300, |x, _| x / 4 % 2 == 0);
        let sharp = |r: &Raster| {
            let row = |y: u32| (80..220).map(move |x| (x, y));
            let step = |(x, y): (u32, u32)| (f32::from(r.pixel(x + 1, y)[3]) - f32::from(r.pixel(x, y)[3])).abs();
            (100..200).map(|y| row(y).map(step).fold(0.0, f32::max)).sum::<f32>() / 100.0 / 255.0
        };
        assert_eq!(sharp(&stripes), 1.0);
        let l = Liquify { size: 147.0, strength: 60.0, hardness: 98.0, ..Liquify::default() };
        let (a, b) = (Vec2::new(90.0, 150.0), Vec2::new(210.0, 150.0));
        // (`again`: each stroke from the pixels the last one left)
        let after = |strokes: usize, again: bool| {
            let mut r = stripes.clone();
            let mut w = Warp::of(&r);
            for k in 0..strokes {
                assert!(w.left(&r));
                stroke(&mut w, &l, &if k % 2 == 0 { [a, b] } else { [b, a] });
                assert!(!w.left(&r) && w.lay(&mut r, true) && w.left(&r));
                if again {
                    w = Warp::of(&r);
                }
            }
            sharp(&r)
        };
        let (one, forty) = (after(1, false), after(40, false));
        assert!(one > 0.95 && forty > 0.95, "after 1 stroke {one}, after 40 {forty}");
        // what going on from the pixels each time costs
        assert!(after(10, true) < 0.9 * after(10, false), "{}", after(10, true));
    }

    #[test]
    fn an_edge_pushed_at_a_slant_has_no_teeth() {
        // a level edge pushed down and right by the hardest disc: how far its rows leave their own mean
        // along the way
        let ink = drawn(400, |_, y| y < 200);
        for mode in LiquifyMode::ALL {
            let l = Liquify { size: 147.0, strength: 75.0, hardness: 100.0, mode, ..Liquify::default() };
            let mut r = ink.clone();
            let mut w = Warp::of(&r);
            stroke(&mut w, &l, &[Vec2::new(90.0, 160.0), Vec2::new(310.0, 230.0)]);
            w.lay(&mut r, true);
            let edge: Vec<f32> =
                (100..300).map(|x| (0..400).map(|y| f32::from(r.pixel(x, y)[3])).sum::<f32>() / 255.0).collect();
            let off = |k: usize| (edge[k] - edge[k - 7..=k + 7].iter().sum::<f32>() / 15.0).abs();
            // (away from where the disc's rim itself bends the edge)
            let teeth = (30..120).map(off).fold(0.0, f32::max);
            // (the turned and sideways edges are bent the most themselves)
            assert!(teeth < if mode == LiquifyMode::Push { 0.3 } else { 0.7 }, "{mode:?}: {teeth} px");
        }
    }

    #[test]
    fn paint_drawn_together_is_averaged_and_a_selection_keeps_the_rest() {
        // one-pixel dots pinched three times smaller: an even grey, not some of the dots
        let dots = drawn(200, |x, y| (x + y) % 2 == 0);
        let l =
            Liquify { mode: LiquifyMode::Pinch, size: 180.0, strength: 100.0, hardness: 100.0, ..Liquify::default() };
        let at = Vec2::new(100.0, 100.0);
        let cover = (0..40_000).map(|i| if i / 200 < 110 { 255 } else { 0 }).collect();
        let selection = Selection::from_cover(200, 200, cover).unwrap();
        let mut r = dots.clone();
        let mut w = Warp::of(&r);
        for _ in 0..45 {
            w.dab(&l, at, at, 1.0, Some(&selection));
        }
        assert!(w.lay(&mut r, true));
        for (x, y) in [(100, 100), (92, 104), (110, 91), (104, 97)] {
            let a = r.pixel(x, y)[3];
            assert!((90..=165).contains(&a), "{x},{y}: {a}");
        }
        for (x, y) in (110..200).flat_map(|y| (0..200).map(move |x| (x, y))) {
            assert_eq!(r.pixel(x, y), dots.pixel(x, y));
        }
        // without smoothing each pixel is one of the dots
        let mut r = dots.clone();
        let mut w = Warp::of(&r);
        w.dab(&l, at, at, 1.0, None);
        assert!(w.lay(&mut r, false));
        assert!((0..200).flat_map(|y| (0..200).map(move |x| (x, y))).all(|(x, y)| matches!(r.pixel(x, y)[3], 0 | 255)));
    }

    #[test]
    fn a_stroke_goes_on_only_from_the_pixels_the_last_one_left() {
        let mut r = column();
        let l = Liquify { size: 60.0, ..Liquify::default() };
        let mut w = Warp::of(&r);
        let was = r.clone();
        w.dab(&l, Vec2::new(90.0, 100.0), Vec2::new(100.0, 100.0), 1.0, None);
        assert!(w.lay(&mut r, true) && w.left(&r) && !w.left(&was));
        let first = w.clone();
        w.dab(&l, Vec2::new(100.0, 100.0), Vec2::new(106.0, 100.0), 1.0, None);
        assert!(w.lay(&mut r, true) && w.left(&r) && !first.left(&r));
        // what two steps' ways hold is counted once where they are the same
        assert!(w.bytes_beside(None) >= w.bytes_beside(Some(&first)) && first.bytes_beside(Some(&first)) == 0);
        // drawn on since: no longer
        r.set_pixel(3, 3, [9, 9, 9, 255]);
        assert!(!w.left(&r));
    }

    #[test]
    fn several_pictures_go_the_same_ways_and_fewer_of_them_go_on() {
        let l = Liquify { size: 60.0, ..Liquify::default() };
        let path = [Vec2::new(80.0, 100.0), Vec2::new(120.0, 100.0)];
        // a column, nothing at all, a dot
        let mut dot = Raster::new(200, 200);
        dot.set_pixel(100, 100, [200, 0, 0, 255]);
        let was = [column(), Raster::new(200, 200), dot];
        let alone: Vec<Raster> = was
            .iter()
            .map(|r| {
                let (mut w, mut r) = (Warp::of(r), r.clone());
                stroke(&mut w, &l, &path);
                w.lay(&mut r, true);
                r
            })
            .collect();
        let mut now = was.clone();
        let mut w = Warp::of_all(&[&was[0], &was[1], &was[2]]);
        stroke(&mut w, &l, &path);
        {
            let [a, b, c] = &mut now;
            assert!(w.lay_all(&mut [a, b, c], true));
        }
        assert!(now[0] == alone[0] && now[1] == alone[1] && now[2] == alone[2]);
        assert!(now[0] != was[0] && now[2] != was[2] && now[1].is_clear());
        // on from there with all, and with the dot alone; not with one it never had
        assert!(w.left_all(&[&now[0], &now[1], &now[2]]) && !w.left_all(&[&now[2]]));
        let some = w.for_some(&[&now[2]]).unwrap();
        assert!(some.left(&now[2]) && w.for_some(&[&now[2], &was[0]]).is_none());
    }
}
