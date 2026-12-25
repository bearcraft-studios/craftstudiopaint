//! Painting a stroke's dabs onto a raster layer.
//!
//! **Most brushes** gather their dabs in buffers of the stroke's own: each dab's coverage times its
//! brush density builds up there (or, with "blend tips with darken" and ribbons, the stronger one
//! wins), with the dab's colour when colours vary, the strongest opacity of the dabs over each
//! pixel, and the second brush's mask. The layer is then worked out again from its picture before
//! the stroke wherever that changed: the buffer (masked by the second brush, through the paper
//! texture, with the watercolour edge) at the stroke's opacity, put on by the blending mode. So a
//! stroke is never stronger than its opacity, however often it crosses itself.
//!
//! **Colour-mixing brushes** (blend and running colour) paint each dab straight onto a working copy
//! of the layer, mixing the brush's colour with what they pick up there; the blending mode doesn't
//! apply to them, and their opacity only holds how far the paint goes.

use std::sync::{Arc, Mutex};

use crate::area::{Fence, Side};
use crate::blend::{self, Px};
use crate::colour::Rgba;
use crate::geom::{IRect, Vec2};
use crate::materials::{paper_image, tip_image};
use crate::random::pixel_hash;
use crate::raster::{Raster, TILE, TILE_BYTES};
use crate::selection::Selection;
use crate::stroke::{Dab, SprayDisc};
use crate::subtool::{BrushSettings, ColourMixing, DualMode, Texture, TextureMode};

/// The time spent stamping strokes' dabs and working their layers out, in all (nanoseconds; the
/// whole process's: a stroke's log line takes the difference across it).
static STAMPS_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn stamped(took: std::time::Duration) {
    let ns = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
    STAMPS_NS.fetch_add(ns, std::sync::atomic::Ordering::Relaxed);
}

/// The time spent stamping strokes' dabs so far this run, in all.
pub fn stamps_time() -> std::time::Duration {
    std::time::Duration::from_nanos(STAMPS_NS.load(std::sync::atomic::Ordering::Relaxed))
}
use crate::tip::Shape;

const TILE_PX: usize = (TILE * TILE) as usize;

/// A buffer over the canvas of `channels` numbers a pixel, kept by tile, only where painted.
#[derive(Clone, Debug)]
struct Plane {
    channels: usize,
    cols: u32,
    rows: u32,
    /// Shared until changed, so a copy of the stroke (its shown tail, say) is cheap.
    tiles: Vec<Option<Arc<Vec<f32>>>>,
}

impl Plane {
    fn new(channels: usize, cols: u32, rows: u32) -> Plane {
        Plane { channels, cols, rows, tiles: vec![None; (cols * rows) as usize] }
    }

    fn index(&self, tx: u32, ty: u32) -> Option<usize> {
        (tx < self.cols && ty < self.rows).then_some((ty * self.cols + tx) as usize)
    }

    fn tile(&self, tx: u32, ty: u32) -> Option<&[f32]> {
        self.index(tx, ty).and_then(|i| self.tiles.get(i)).and_then(|t| t.as_deref()).map(|v| v.as_slice())
    }

    /// The tile to change, made (by `init`, else zeros) the first time.
    fn tile_mut(&mut self, tx: u32, ty: u32, init: impl FnOnce(&mut [f32])) -> Option<&mut [f32]> {
        let i = self.index(tx, ty)?;
        let n = TILE_PX * self.channels;
        let slot = self.tiles.get_mut(i)?;
        if slot.is_none() {
            let mut t = vec![0.0; n];
            init(&mut t);
            *slot = Some(Arc::new(t));
        }
        slot.as_mut().map(|t| Arc::make_mut(t).as_mut_slice())
    }

    /// Pixel (`x`, `y`)'s numbers (none where nothing was painted).
    fn at(&self, x: i32, y: i32) -> Option<&[f32]> {
        if x < 0 || y < 0 {
            return None;
        }
        let (x, y) = (x as u32, y as u32);
        let t = self.tile(x / TILE, y / TILE)?;
        let i = (((y % TILE) * TILE + x % TILE) as usize) * self.channels;
        t.get(i..i + self.channels)
    }

    /// Pixel (`x`, `y`)'s first number, 0 where nothing was painted.
    fn value(&self, x: i32, y: i32) -> f32 {
        self.at(x, y).and_then(|v| v.first().copied()).unwrap_or(0.0)
    }

    fn clear(&mut self) {
        self.tiles.iter_mut().for_each(|t| *t = None);
    }
}

/// The tile and the index within it of pixel (`x`, `y`) (both not negative).
/// How far round a spray's middle its paint is picked up, a share of the spray's size without its
/// chance (fitted: the stipple's marks 0.78 at full pressure, 0.70 at a quarter, as measured).
const SPRAY_PICK_REACH: f32 = 0.85;

fn slot(x: i32, y: i32) -> (u32, u32, usize) {
    let (x, y) = (x.max(0) as u32, y.max(0) as u32);
    (x / TILE, y / TILE, ((y % TILE) * TILE + x % TILE) as usize)
}

/// A buffer's tile, none where nothing was painted.
type Slot = Option<Arc<Vec<f32>>>;

/// A dab's picture of its own two tones: its shape, its angle's sine and cosine, the sub colour.
type Toned = (Shape<'static>, f32, f32, [f32; 3]);

/// A dab of at least this many pixels has its tiles stamped on all threads (a 256 px dab; below
/// that, starting the threads costs about what they save).
const DAB_SPREAD_PX: i64 = 256 * 256;

/// The coverage `held` at a pixel after a dab laying `v` there at `opacity`: it builds up towards the
/// dab's opacity and stays where it already is past it, so that a stronger dab's faint rim lifts a
/// pixel only as far as it paints it (`darken`: the most of the dabs').
#[inline]
fn build_held(held: f32, v: f32, opacity: f32, darken: bool) -> f32 {
    if darken { held.max(v * opacity) } else { held + (opacity - held).max(0.0) * v }
}

/// What a dab lays on each pixel of its reach.
struct Coverage<'a> {
    shape: Shape<'static>,
    sin: f32,
    cos: f32,
    x: f32,
    y: f32,
    flow: f32,
    texture_density: f32,
    tex: &'a Texture,
    /// A texture on each dab.
    per_dab: Option<PaperMap<'a>>,
    share: blend::DabShare,
}

impl<'a> Coverage<'a> {
    /// The pixels `dab` (of `shape`) reaches within `bounds` and what it lays there; none for a dab
    /// that reaches none.
    fn of(s: &'a BrushSettings, bounds: IRect, shape: Shape<'static>, dab: &Dab) -> Option<(IRect, Coverage<'a>)> {
        if !(dab.x.is_finite() && dab.y.is_finite() && dab.radius.is_finite() && dab.radius > 0.0 && dab.flow > 0.0) {
            return None;
        }
        let area = IRect::around(Vec2::new(dab.x, dab.y), shape.reach()).intersect(bounds);
        if area.is_empty() {
            return None;
        }
        let (sin, cos) = shape.angle.sin_cos();
        let tex = if dab.dual { &s.dual.texture } else { &s.texture };
        // the second brush's texture always works on each of its dabs
        let per_dab =
            tex.paper.filter(|_| tex.per_dab || dab.dual).and_then(paper_image).map(|p| PaperMap::new(tex, p));
        let (x, y, flow, texture_density) = (dab.x, dab.y, dab.flow, dab.texture_density);
        let share = blend::DabShare { laid: flow, before_gap: dab.flow_before_gap };
        Some((area, Coverage { shape, sin, cos, x, y, flow, texture_density, tex, per_dab, share }))
    }

    /// The dab's coverage times its density at pixel (`x`, `y`); none where it doesn't reach.
    #[inline]
    fn at(&self, x: i32, y: i32) -> Option<f32> {
        let v = self.shape.coverage_turned(x as f32 + 0.5 - self.x, y as f32 + 0.5 - self.y, self.sin, self.cos);
        if v <= 0.0 {
            return None;
        }
        // a texture on each dab works on the dab's own density, its coverage times its flow
        Some(match &self.per_dab {
            Some(p) => {
                blend::texture_on(self.tex.mode, v * self.flow, p.at(x, y), self.texture_density, Some(self.share))
            }
            None => v * self.flow,
        })
    }
}

/// A dab being stamped into the stroke's buffers, one tile at a time.
struct Stamp<'a> {
    cover: Coverage<'a>,
    /// Into the second brush's mask (else the main buffers).
    dual: bool,
    darken: bool,
    colour: [f32; 3],
    toned: Option<Toned>,
    opacity: f32,
    density: f32,
    /// Each buffer's numbers a pixel (0: no buffer): coverage (or the mask), colours, cap, texture
    /// density.
    channels: [usize; 4],
    /// The pixels it may paint (none: all it reaches).
    side: Option<Arc<Side>>,
}

impl Stamp<'_> {
    /// [`Stamp::tile_held`], a dab that nothing holds asked nothing more a pixel.
    fn tile(&self, rect: IRect, slots: &mut [Slot; 4]) {
        if self.side.is_some() { self.tile_held::<true>(rect, slots) } else { self.tile_held::<false>(rect, slots) }
    }

    /// Stamps the dab's pixels in `rect` (within one tile) into the buffers' tiles there; a tile is
    /// made, or copied when shared, only when the dab reaches a pixel of it.
    fn tile_held<const HELD: bool>(&self, rect: IRect, slots: &mut [Slot; 4]) {
        let at = |x: i32, y: i32| {
            if HELD && self.side.as_ref().is_some_and(|s| !s.has(x, y)) {
                return None;
            }
            self.cover.at(x, y)
        };
        let first =
            (rect.y0..rect.y1).flat_map(|y| (rect.x0..rect.x1).map(move |x| (x, y))).find(|&(x, y)| at(x, y).is_some());
        let Some((fx, fy)) = first else { return };
        let mut open = slots.each_mut().into_iter().zip(self.channels).map(|(slot, n)| {
            (n > 0).then(|| Arc::make_mut(slot.get_or_insert_with(|| Arc::new(vec![0.0; TILE_PX * n]))).as_mut_slice())
        });
        let (Some(Some(alpha)), Some(mut colours), Some(mut cap), Some(mut td)) =
            (open.next(), open.next(), open.next(), open.next())
        else {
            return;
        };
        for y in fy..rect.y1 {
            let row = (y as u32 % TILE) * TILE;
            for x in if y == fy { fx } else { rect.x0 }..rect.x1 {
                let Some(v) = at(x, y) else { continue };
                let i = (row + x as u32 % TILE) as usize;
                let Some(a) = alpha.get_mut(i) else { continue };
                if self.dual && colours.is_none() {
                    *a = if self.darken { a.max(v) } else { *a + v * (1.0 - *a) };
                    continue;
                }
                let was = *a;
                let now = if self.darken { was.max(v) } else { was + v * (1.0 - was) };
                *a = now;
                let colour = match &self.toned {
                    Some((shape, s, c, sub)) => {
                        let t = shape
                            .tone_turned(x as f32 + 0.5 - self.cover.x, y as f32 + 0.5 - self.cover.y, *s, *c)
                            .unwrap_or(0.0);
                        [0, 1, 2].map(|k| {
                            let (a, b) =
                                (self.colour.get(k).copied().unwrap_or(0.0), sub.get(k).copied().unwrap_or(0.0));
                            a + (b - a) * t
                        })
                    }
                    None => self.colour,
                };
                if let Some(px) = colours.as_deref_mut().and_then(|t| t.get_mut(i * 3..i * 3 + 3)) {
                    for (p, col) in px.iter_mut().zip(colour) {
                        *p = if self.darken { if v > was { col * now } else { *p } } else { *p * (1.0 - v) + col * v };
                    }
                }
                if let Some(held) = cap.as_deref_mut().and_then(|t| t.get_mut(i)) {
                    *held = build_held(*held, v, self.opacity, self.darken);
                }
                if let Some(td) = td.as_deref_mut().and_then(|t| t.get_mut(i)) {
                    *td = td.max(self.density);
                }
            }
        }
    }
}

/// A stroke being painted on one raster layer.
#[derive(Clone, Debug)]
pub struct StrokePaint {
    before: Raster,
    s: BrushSettings,
    colour: Rgba,
    /// Coverage built up by the dabs, 0..1.
    alpha: Plane,
    /// The dabs' colours, premultiplied by their coverage (when colours vary).
    colours: Option<Plane>,
    /// The coverage each dab built up only as far as its own opacity (when opacity varies: over the
    /// plain coverage, the opacity that holds the pixel); for a brush that mixes colours, the
    /// strongest dab's opacity over each pixel.
    cap: Option<Plane>,
    /// The strongest texture density over each pixel (a texture over the whole stroke).
    texture_density: Option<Plane>,
    /// The second brush's mask.
    dual: Option<Plane>,
    /// The second brush's colours are laid too, not its mask alone ("Apply RGB value").
    dual_rgb: bool,
    /// Those colours, premultiplied by its mask (when its tip has tones of its own; else the stroke's).
    dual_colours: Option<Plane>,
    /// The colour-mixing brushes' working copy of the layer (premultiplied).
    work: Option<Plane>,
    /// The colour-mixing brushes' carried colour (premultiplied) and where it was last picked up.
    carried: Option<(Px, f32, f32)>,
    /// The spray whose paint was last picked up, and that paint (its particles share it).
    shared: Option<(SprayDisc, Px)>,
    touched: IRect,
    /// Painted into the buffers but not yet worked out into the layer (see [`StrokePaint::flush`]).
    pending: IRect,
    /// A dab's pixels, kept between dabs.
    scratch: Vec<(i32, i32, f32)>,
    seed: u32,
    /// The layer's transparent pixels are locked: each pixel keeps its opacity.
    lock_alpha: bool,
    /// Paint lands only inside this selection.
    selection: Option<Selection>,
    /// Every pixel the stroke reaches at all goes whole: opaque, or clear when it loses opacity
    /// (a black-and-white layer).
    whole: bool,
    /// The reference layers' lines each dab's paint stops at.
    fence: Option<Arc<Fence>>,
    /// The spray last held by them, how far out it was looked at, and what it may paint (its particles
    /// share it).
    sprayed: Option<(SprayDisc, f32, Option<Arc<Side>>)>,
}

impl StrokePaint {
    /// A stroke of `settings` in `colour` on a layer whose picture is `before`; `seed` picks the
    /// dissolve's pattern.
    pub fn new(before: &Raster, settings: &BrushSettings, colour: Rgba, seed: u32) -> StrokePaint {
        let (cols, rows) = before.grid();
        let s = settings.clone();
        // (a tip picture of its own two tones lays the main and sub colours pixel by pixel)
        let toned = s.tip.pictures.iter().any(|&id| tip_image(id).is_some_and(|p| p.has_tone()));
        let varied = s.jitter.per_dab || s.ink.mixing == ColourMixing::Smear || toned;
        let direct = s.ink.mixing.paints_directly();
        // (GUESS: the height mode works on how strong the two brushes are, and an eraser has no colours, so
        // for both the second brush is a mask as with the setting off)
        let dual_rgb = s.dual.on
            && s.dual.apply_rgb
            && s.dual.mode != DualMode::LinearHeight
            && s.ink.blend != crate::subtool::BlendMode::Erase;
        let dual_toned = s.dual.tip.pictures.iter().any(|&id| tip_image(id).is_some_and(|p| p.has_tone()));
        StrokePaint {
            before: before.clone(),
            alpha: Plane::new(1, cols, rows),
            colours: varied.then(|| Plane::new(3, cols, rows)),
            cap: s.ink.opacity_effector.is_on().then(|| Plane::new(1, cols, rows)),
            texture_density: (s.texture.paper.is_some() && !s.texture.per_dab).then(|| Plane::new(1, cols, rows)),
            dual: s.dual.on.then(|| Plane::new(1, cols, rows)),
            dual_rgb,
            dual_colours: (dual_rgb && dual_toned).then(|| Plane::new(3, cols, rows)),
            work: direct.then(|| Plane::new(4, cols, rows)),
            carried: None,
            shared: None,
            colour: colour.clamped(),
            touched: IRect::EMPTY,
            pending: IRect::EMPTY,
            scratch: Vec::new(),
            seed,
            lock_alpha: false,
            selection: None,
            whole: false,
            fence: None,
            sprayed: None,
            s,
        }
    }

    /// Keeps each pixel's most opacity from its strongest dab even without opacity dynamics (a
    /// vector line whose opacity was set at its control points).
    pub fn cap_each_pixel(&mut self) {
        if self.cap.is_none() {
            let (cols, rows) = self.before.grid();
            self.cap = Some(Plane::new(1, cols, rows));
        }
    }

    /// The layer's picture before the stroke.
    pub fn before(&self) -> &Raster {
        &self.before
    }

    /// Everything the stroke has touched so far.
    pub fn touched(&self) -> IRect {
        self.touched
    }

    /// How far from a pixel's coverage the watercolour edge changes, pixels: its width, and its blur's two
    /// passes over that.
    fn edge_margin(&self) -> i32 {
        let w = &self.s.water_edge;
        if w.on { edge_width(w).ceil() as i32 + 1 + 2 * edge_blur(w) as i32 } else { 0 }
    }

    /// Keeps each pixel's opacity as it was before the stroke (the layer's transparent pixels
    /// locked): painting changes colours only, and nothing where the layer is clear; erasing still
    /// erases.
    pub fn lock_alpha(&mut self, on: bool) {
        self.lock_alpha = on;
    }

    /// Every pixel the stroke reaches at all goes whole (see [`whole_pixel`]): a black-and-white
    /// layer's strokes (measured: a soft dab draws a solid disc as wide as its faintest edge).
    pub fn whole_pixels(&mut self, on: bool) {
        self.whole = on;
    }

    /// Each dab's paint stops at the lines of `fence`, on the side its centre is on.
    pub fn hold(&mut self, fence: Option<Arc<Fence>>) {
        self.fence = fence;
    }

    /// The lines its paint stops at.
    pub fn fence(&self) -> Option<&Arc<Fence>> {
        self.fence.as_ref()
    }

    /// The pixels `dab` of `shape` may paint (none: all it reaches). A spray's particles are held by the
    /// spray's middle, where the pen is.
    fn side(&mut self, dab: &Dab, shape: &Shape) -> Option<Arc<Side>> {
        let fence = self.fence.as_ref()?;
        let reach = shape.reach();
        if !(dab.x.is_finite() && dab.y.is_finite() && reach.is_finite() && dab.flow > 0.0) {
            return None;
        }
        let Some(d) = dab.spray.filter(|d| d.x.is_finite() && d.y.is_finite() && d.radius.is_finite()) else {
            return fence.side(Vec2::new(dab.x, dab.y), reach).map(Arc::new);
        };
        let out = (dab.x - d.x).hypot(dab.y - d.y) + reach;
        if let Some((k, r, side)) = &self.sprayed
            && *k == d
            && *r >= out
        {
            return side.clone();
        }
        let r = out.max(d.radius.max(0.0) + reach);
        let side = fence.side(Vec2::new(d.x, d.y), r).map(Arc::new);
        self.sprayed = Some((d, r, side.clone()));
        side
    }

    /// Paint lands only inside `selection` (as much as each pixel is selected).
    pub fn select(&mut self, selection: Option<Selection>) {
        self.selection = selection;
    }

    /// `out` where the pixel is selected, `was` where it isn't, mixed by how much it is.
    fn keep_outside(&self, x: i32, y: i32, out: Px, was: Px) -> Px {
        match &self.selection {
            Some(sel) => {
                let k = sel.amount(x, y);
                let mut mixed = out;
                for (m, w) in mixed.iter_mut().zip(was) {
                    *m = w + (*m - w) * k;
                }
                mixed
            }
            None => out,
        }
    }

    /// Paints `dabs` and works `target` (the layer) out again where they changed it; returns
    /// those pixels.
    pub fn paint(&mut self, dabs: &[Dab], target: &mut Raster) -> IRect {
        self.add(dabs, target);
        self.flush(target)
    }

    /// Paints `dabs` into the stroke's buffers only (the layer, `target`, is read by the smear);
    /// returns the pixels they reached. [`StrokePaint::flush`] works the layer out again, once
    /// for however many dabs came since (a frame's worth, say).
    pub fn add(&mut self, dabs: &[Dab], target: &Raster) -> IRect {
        let t = std::time::Instant::now();
        let changed = self.add_untimed(dabs, target);
        stamped(t.elapsed());
        changed
    }

    fn add_untimed(&mut self, dabs: &[Dab], target: &Raster) -> IRect {
        let mut changed = IRect::EMPTY;
        for dab in dabs {
            let r = if self.work.is_some() { self.mix_dab(dab) } else { self.add_dab(dab, target) };
            changed = changed.union(r);
        }
        self.pending = self.pending.union(changed);
        changed
    }

    /// Has `region` worked out again at the next [`StrokePaint::flush`] from the stroke's own
    /// buffers (where a copy of the stroke showed more, say).
    pub fn refresh(&mut self, region: IRect) {
        self.pending = self.pending.union(region);
    }

    /// Works `target` (the layer) out again wherever dabs went since the last time; returns those
    /// pixels.
    pub fn flush(&mut self, target: &mut Raster) -> IRect {
        let t = std::time::Instant::now();
        let changed = self.flush_untimed(target, IRect::EMPTY);
        stamped(t.elapsed());
        changed
    }

    /// Works `target` out again as [`StrokePaint::flush`] does after a [`StrokePaint::refresh`] of
    /// `shown` (the last frame's tail), then lays `tail` (the stroke's end so far, not kept) over
    /// it from a copy of the stroke; returns the pixels the tail reached. The same pixels as doing
    /// those one after the other, without working out first what the tail covers anyway (when
    /// the stroke doesn't pick colours up from the layer, the tail is stamped first to know).
    pub fn flush_with_tail(&mut self, shown: IRect, tail: &[Dab], target: &mut Raster) -> IRect {
        self.refresh(shown);
        if tail.is_empty() {
            self.flush(target);
            return IRect::EMPTY;
        }
        if self.work.is_some() || self.s.ink.mixing == ColourMixing::Smear {
            self.flush(target);
            return self.clone().paint(tail, target);
        }
        // (`flush` changes no buffer, so the copy may be taken before it)
        let mut copy = self.clone();
        copy.pending = IRect::EMPTY;
        copy.add(tail, target);
        let t = std::time::Instant::now();
        let covered = copy.flush_region(copy.pending);
        self.flush_untimed(target, covered);
        stamped(t.elapsed());
        copy.flush(target)
    }

    /// Whether the watercolour edge shows while the stroke is drawn.
    fn live_edge(&self) -> bool {
        self.s.water_edge.on && !self.s.water_edge.after_stroke
    }

    /// The pixels a flush of `changed` works out again.
    fn flush_region(&self, changed: IRect) -> IRect {
        let m = if self.live_edge() { self.edge_margin() } else { 0 };
        grow(changed, m).intersect(self.before.bounds())
    }

    /// `flush`, leaving the pixels in `skip` as they are (another flush lays them next).
    fn flush_untimed(&mut self, target: &mut Raster, skip: IRect) -> IRect {
        let changed = std::mem::replace(&mut self.pending, IRect::EMPTY);
        if changed.is_empty() {
            return changed;
        }
        let region = self.flush_region(changed);
        if self.work.is_some() {
            self.write_work(target, region, self.live_edge());
        } else {
            self.composite(target, region, self.live_edge(), skip);
        }
        self.touched = self.touched.union(region);
        region
    }

    /// The stroke is worked out again from scratch with `dabs` (its end corrected); returns the
    /// pixels that may have changed.
    pub fn redo(&mut self, dabs: &[Dab], target: &mut Raster) -> IRect {
        let old = self.touched.union(std::mem::replace(&mut self.pending, IRect::EMPTY));
        let kept = [&mut self.colours, &mut self.cap, &mut self.texture_density, &mut self.dual, &mut self.work];
        for p in kept.into_iter().chain([&mut self.dual_colours]).flatten() {
            p.clear();
        }
        self.alpha.clear();
        self.carried = None;
        self.sprayed = None;
        // the layer back as it was where the stroke had been
        for (tx, ty) in self.before.tiles_in(old) {
            target.set_tile(tx, ty, self.before.tile(tx, ty).cloned());
        }
        self.touched = IRect::EMPTY;
        let new = self.paint(dabs, target);
        old.union(new)
    }

    /// The stroke has ended: the watercolour edge worked out after it, if so set. Returns the
    /// pixels changed.
    pub fn finish(&mut self, target: &mut Raster) -> IRect {
        let flushed = self.flush(target);
        let w = &self.s.water_edge;
        if !(w.on && w.after_stroke) || self.touched.is_empty() {
            return flushed;
        }
        let region = grow(self.touched, self.edge_margin()).intersect(self.before.bounds());
        if self.work.is_some() {
            self.write_work(target, region, true);
        } else {
            self.composite(target, region, true, IRect::EMPTY);
        }
        self.touched = self.touched.union(region);
        region
    }

    fn shape(&self, dab: &Dab) -> Shape<'static> {
        let (hardness, vertical, edge) = if dab.dual {
            (self.s.dual.tip.hardness, self.s.dual.tip.vertical, self.s.dual.anti_aliasing.edge_width())
        } else {
            (self.s.tip.hardness, self.s.tip.vertical, self.s.anti_aliasing.edge_width())
        };
        Shape {
            radius: dab.radius,
            thickness: dab.thickness,
            vertical,
            angle: dab.angle,
            hardness: (hardness / 100.0).clamp(0.0, 1.0),
            edge,
            picture: dab.picture.and_then(tip_image),
            flip_x: dab.flip_x,
            flip_y: dab.flip_y,
            slice: dab.ribbon.map(|r| (r.u, r.reach)),
        }
    }

    /// A dab's coverage times its density at each pixel of its reach, as (x, y, value) (into a
    /// buffer kept between dabs: hand it back with `self.scratch = hits`).
    fn rasterise(&mut self, dab: &Dab) -> (IRect, Vec<(i32, i32, f32)>) {
        let mut hits = std::mem::take(&mut self.scratch);
        hits.clear();
        let shape = self.shape(dab);
        let side = self.side(dab, &shape);
        let Some((area, cover)) = Coverage::of(&self.s, self.before.bounds(), shape, dab) else {
            return (IRect::EMPTY, hits);
        };
        for y in area.y0..area.y1 {
            for x in area.x0..area.x1 {
                if let Some(v) = cover.at(x, y)
                    && side.as_ref().is_none_or(|s| s.has(x, y))
                {
                    hits.push((x, y, v));
                }
            }
        }
        (area, hits)
    }

    /// Adds a dab to the stroke's buffers tile by tile, a big dab's tiles on all threads; returns
    /// its pixels. Each pixel takes what [`StrokePaint::add_dab_pixel_by_pixel`] gives it.
    fn add_dab(&mut self, dab: &Dab, target: &Raster) -> IRect {
        let colour = self.dab_colour(dab, target);
        let toned = self.toned(dab);
        let shape = self.shape(dab);
        let side = self.side(dab, &shape);
        let Some((area, cover)) = Coverage::of(&self.s, self.before.bounds(), shape, dab) else {
            return IRect::EMPTY;
        };
        let darken =
            if dab.dual { self.s.dual.stroke.darken_tips } else { self.s.stroke.darken_tips || dab.ribbon.is_some() };
        let mut planes: [Option<&mut Plane>; 4] = if dab.dual {
            [self.dual.as_mut(), self.dual_colours.as_mut(), None, None]
        } else {
            [Some(&mut self.alpha), self.colours.as_mut(), self.cap.as_mut(), self.texture_density.as_mut()]
        };
        let Some(cols) = planes.first().and_then(|p| p.as_ref()).map(|p| p.cols) else {
            // the mask changes what the main dabs show
            return area;
        };
        let channels = planes.each_ref().map(|p| p.as_ref().map_or(0, |p| p.channels));
        let stamp = Stamp {
            cover,
            dual: dab.dual,
            darken,
            colour,
            toned,
            opacity: dab.opacity,
            density: dab.texture_density,
            channels,
            side,
        };
        // each tile of the dab with the buffers' tiles there, taken out while it's stamped
        let (t0x, t0y) = (area.x0 as u32 / TILE, area.y0 as u32 / TILE);
        let (t1x, t1y) = ((area.x1 as u32).div_ceil(TILE), (area.y1 as u32).div_ceil(TILE));
        let mut tiles: Vec<(usize, IRect, [Slot; 4])> = Vec::new();
        for ty in t0y..t1y {
            for tx in t0x..t1x {
                let index = (ty * cols + tx) as usize;
                let (x0, y0) = ((tx * TILE) as i32, (ty * TILE) as i32);
                let rect = IRect::new(x0, y0, x0 + TILE as i32, y0 + TILE as i32).intersect(area);
                let slots =
                    planes.each_mut().map(|p| p.as_mut().and_then(|p| p.tiles.get_mut(index)).and_then(std::mem::take));
                tiles.push((index, rect, slots));
            }
        }
        let spread = i64::from(area.width()) * i64::from(area.height()) >= DAB_SPREAD_PX && tiles.len() > 1;
        if spread {
            let jobs: Vec<Mutex<(usize, IRect, [Slot; 4])>> = tiles.into_iter().map(Mutex::new).collect();
            crate::par::map(&jobs, |job| {
                let mut job = job.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                let (_, rect, slots) = &mut *job;
                stamp.tile(*rect, slots);
            });
            tiles =
                jobs.into_iter().map(|j| j.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner)).collect();
        } else {
            for (_, rect, slots) in &mut tiles {
                stamp.tile(*rect, slots);
            }
        }
        for (index, _, slots) in tiles {
            for (plane, slot) in planes.iter_mut().zip(slots) {
                if let Some(t) = plane.as_mut().and_then(|p| p.tiles.get_mut(index)) {
                    *t = slot;
                }
            }
        }
        area
    }

    /// The colour a dab lays: the brush's, or with the smear mixed with the colour under the dab.
    fn dab_colour(&self, dab: &Dab, target: &Raster) -> [f32; 3] {
        let brush = [dab.colour.r, dab.colour.g, dab.colour.b];
        if self.s.ink.mixing == ColourMixing::Smear && !dab.dual {
            let under = self.sample_under(dab, |x, y| px_of(target, x, y));
            if under[3] > 0.0 {
                let ink = &self.s.ink;
                return blend::mix(
                    blend::straight(under),
                    brush,
                    dab.paint_amount,
                    ink.perceptual,
                    ink.brightness_correction,
                );
            }
        }
        brush
    }

    /// A dab's picture of its own two tones, its angle's sine and cosine and the sub colour (the second
    /// brush's only where its colours are laid).
    fn toned(&self, dab: &Dab) -> Option<Toned> {
        let colours = !dab.dual || self.dual_colours.is_some();
        let toned = dab.picture.and_then(tip_image).filter(|p| colours && p.has_tone());
        toned.map(|_| {
            let shape = self.shape(dab);
            let (s, c) = shape.angle.sin_cos();
            (shape, s, c, [dab.sub.r, dab.sub.g, dab.sub.b])
        })
    }

    /// Adds a dab to the stroke's buffers pixel by pixel (the way [`StrokePaint::add_dab`] is
    /// held to); returns its pixels.
    #[cfg(test)]
    fn add_dab_pixel_by_pixel(&mut self, dab: &Dab, target: &Raster) -> IRect {
        let brush = [dab.colour.r, dab.colour.g, dab.colour.b];
        // the smear mixes the brush's colour with the colour under the dab
        let colour = if self.s.ink.mixing == ColourMixing::Smear && !dab.dual {
            let under = self.sample_under(dab, |x, y| px_of(target, x, y));
            if under[3] > 0.0 {
                let ink = &self.s.ink;
                blend::mix(blend::straight(under), brush, dab.paint_amount, ink.perceptual, ink.brightness_correction)
            } else {
                brush
            }
        } else {
            brush
        };
        let (area, hits) = self.rasterise(dab);
        // a picture of its own two tones: its dark parts in the dab's colour, its light ones in the
        // sub colour (measured: the fallen leaves' lines in the drawing colour, their fill light)
        let toned = if dab.dual { None } else { dab.picture.and_then(tip_image).filter(|p| p.has_tone()) };
        let toned = toned.map(|_| {
            let shape = self.shape(dab);
            let (s, c) = shape.angle.sin_cos();
            let sub = [dab.sub.r, dab.sub.g, dab.sub.b];
            (shape, s, c, sub)
        });
        if dab.dual {
            self.mask_dab(dab, &hits, self.s.dual.stroke.darken_tips);
            self.scratch = hits;
            // the mask changes what the main dabs show
            return area;
        }
        let darken = self.s.stroke.darken_tips || dab.ribbon.is_some();
        for &(x, y, v) in &hits {
            let (tx, ty, i) = slot(x, y);
            let Some(a) = self.alpha.tile_mut(tx, ty, |_| {}).and_then(|t| t.get_mut(i)) else { continue };
            let was = *a;
            let now = if darken { was.max(v) } else { was + v * (1.0 - was) };
            *a = now;
            let colour = match &toned {
                Some((shape, s, c, sub)) => {
                    let t = shape.tone_turned(x as f32 + 0.5 - dab.x, y as f32 + 0.5 - dab.y, *s, *c).unwrap_or(0.0);
                    [0, 1, 2].map(|k| {
                        let (a, b) = (colour.get(k).copied().unwrap_or(0.0), sub.get(k).copied().unwrap_or(0.0));
                        a + (b - a) * t
                    })
                }
                None => colour,
            };
            if let Some(px) =
                self.colours.as_mut().and_then(|p| p.tile_mut(tx, ty, |_| {})).and_then(|t| t.get_mut(i * 3..i * 3 + 3))
            {
                for (p, col) in px.iter_mut().zip(colour) {
                    *p = if darken { if v > was { col * now } else { *p } } else { *p * (1.0 - v) + col * v };
                }
            }
            if let Some(held) = self.cap.as_mut().and_then(|p| p.tile_mut(tx, ty, |_| {})).and_then(|t| t.get_mut(i)) {
                *held = build_held(*held, v, dab.opacity, darken);
            }
            if let Some(td) =
                self.texture_density.as_mut().and_then(|p| p.tile_mut(tx, ty, |_| {})).and_then(|t| t.get_mut(i))
            {
                *td = td.max(dab.texture_density);
            }
        }
        self.scratch = hits;
        area
    }

    /// The second brush's dab `dab` into its mask pixel by pixel, and into its colours where they are kept.
    fn mask_dab(&mut self, dab: &Dab, hits: &[(i32, i32, f32)], darken: bool) {
        let toned = self.toned(dab);
        let Some(plane) = self.dual.as_mut() else { return };
        for &(x, y, v) in hits {
            let (tx, ty, i) = slot(x, y);
            let Some(m) = plane.tile_mut(tx, ty, |_| {}).and_then(|t| t.get_mut(i)) else { continue };
            let was = *m;
            let now = if darken { was.max(v) } else { was + v * (1.0 - was) };
            *m = now;
            let Some(px) = self
                .dual_colours
                .as_mut()
                .and_then(|p| p.tile_mut(tx, ty, |_| {}))
                .and_then(|t| t.get_mut(i * 3..i * 3 + 3))
            else {
                continue;
            };
            let t = toned.as_ref().map_or(0.0, |(shape, s, c, _)| {
                shape.tone_turned(x as f32 + 0.5 - dab.x, y as f32 + 0.5 - dab.y, *s, *c).unwrap_or(0.0)
            });
            let ends = [(dab.colour.r, dab.sub.r), (dab.colour.g, dab.sub.g), (dab.colour.b, dab.sub.b)];
            for (p, (main, sub)) in px.iter_mut().zip(ends) {
                let col = main + (sub - main) * t;
                *p = if darken { if v > was { col * now } else { *p } } else { *p * (1.0 - v) + col * v };
            }
        }
    }

    /// The main stroke's colour `rgb` where it covers `total`, with the second brush's laid on it at pixel
    /// (`x`, `y`), where that covers `second`: its own colour over it in normal mode, else blended with it by
    /// the mode, as far as the second brush covers (read: the two brushes' colours are blended where they
    /// overlap; the tips that come with the setting are light under dark, or the other way round).
    fn with_second(&self, rgb: [f32; 3], total: f32, x: i32, y: i32, second: f32) -> [f32; 3] {
        if second <= 0.0 {
            return rgb;
        }
        let own = match self.dual_colours.as_ref().and_then(|c| c.at(x, y)) {
            Some(&[r, g, b]) => [r, g, b].map(|v| (v / second).clamp(0.0, 1.0)),
            _ => [self.colour.r, self.colour.g, self.colour.b],
        };
        let mode = self.s.dual.mode;
        let (to, k) = if mode == DualMode::Normal {
            (own, second / (second + total * (1.0 - second)).max(1e-6))
        } else {
            (blend::dual_colour(mode, rgb, own), second)
        };
        let to_of = |a: f32, b: f32| a + (b - a) * k.clamp(0.0, 1.0);
        [to_of(rgb[0], to[0]), to_of(rgb[1], to[1]), to_of(rgb[2], to[2])]
    }

    /// The average of `px` under the dab, weighted by its shape (premultiplied).
    fn sample_under(&self, dab: &Dab, px: impl Fn(i32, i32) -> Px) -> Px {
        let shape = Shape { picture: None, hardness: 1.0, edge: 1.0, slice: None, ..self.shape(dab) };
        let area = IRect::around(Vec2::new(dab.x, dab.y), shape.reach()).intersect(self.before.bounds());
        let (mut sum, mut w) = ([0.0f32; 4], 0.0f32);
        // every other pixel of a big dab is enough
        let step = if dab.radius > 24.0 { 2 } else { 1 };
        let mut y = area.y0;
        while y < area.y1 {
            let mut x = area.x0;
            while x < area.x1 {
                let c = shape.coverage(x as f32 + 0.5 - dab.x, y as f32 + 0.5 - dab.y);
                if c > 0.0 {
                    for (s, v) in sum.iter_mut().zip(px(x, y)) {
                        *s += v * c;
                    }
                    w += c;
                }
                x += step;
            }
            y += step;
        }
        if w > 0.0 { sum.map(|v| v / w) } else { [0.0; 4] }
    }

    /// The layer worked out again inside `region` from the picture before the stroke and the
    /// buffers, but for the pixels in `skip`.
    fn composite(&self, target: &mut Raster, region: IRect, with_edge: bool, skip: IRect) {
        let rim = if with_edge && self.s.water_edge.on { Some(self.rim(region)) } else { None };
        let mut near = Vec::new();
        for (tx, ty) in self.before.tiles_in(region) {
            let painted = if rim.is_some() {
                self.any_paint_near(tx, ty)
            } else {
                self.alpha.tile(tx, ty).is_some() || self.dual.as_ref().is_some_and(|d| d.tile(tx, ty).is_some())
            };
            let (ox, oy) = ((tx * TILE) as i32, (ty * TILE) as i32);
            let part = region.intersect(IRect::new(ox, oy, ox + TILE as i32, oy + TILE as i32));
            if painted && part.intersect(skip) == part {
                // (laid next, all of it)
            } else if painted {
                near.push((tx, ty));
            } else {
                target.set_tile(tx, ty, self.before.tile(tx, ty).cloned());
            }
        }
        // the tiles with paint near worked out several at once, each from its own pixels alone (a
        // missing tile from clear pixels, its stamp left to `tile_mut` as before)
        let laid = &*target;
        let done = crate::par::map(&near, |&(tx, ty)| {
            let mut px = laid.tile(tx, ty).map_or_else(|| vec![0; TILE_BYTES].into_boxed_slice(), |t| t.px.clone());
            self.composite_tile_skipping(&mut px, tx, ty, region, rim.as_deref(), skip);
            px
        });
        for (&(tx, ty), px) in near.iter().zip(done) {
            if let Some(tile) = target.tile_mut(tx, ty) {
                tile.px = px;
            }
        }
    }

    /// Tile `tx`, `ty`'s `pixels` (the layer's as they are) with the stroke laid over them where
    /// `region` reaches; `rim` the watercolour edge over `region`, row by row.
    #[cfg(test)]
    fn composite_tile(&self, pixels: &mut [u8], tx: u32, ty: u32, region: IRect, rim: Option<&[[f32; 2]]>) {
        self.composite_tile_skipping(pixels, tx, ty, region, rim, IRect::EMPTY);
    }

    /// `composite_tile`, leaving the pixels in `skip` as they are.
    fn composite_tile_skipping(
        &self,
        pixels: &mut [u8],
        tx: u32,
        ty: u32,
        region: IRect,
        rim: Option<&[[f32; 2]]>,
        skip: IRect,
    ) {
        let width = region.width() as usize;
        let mode = self.s.ink.blend;
        let opacity = (self.s.ink.opacity / 100.0).clamp(0.0, 1.0);
        let tex = &self.s.texture;
        let stroke_paper = tex.paper.filter(|_| !tex.per_dab).and_then(paper_image).map(|p| PaperMap::new(tex, p));
        let dissolve = mode == crate::subtool::BlendMode::Dissolve;
        let base = [self.colour.r, self.colour.g, self.colour.b];
        let before = self.before.tile(tx, ty);
        let normal_second = self.s.dual.mode == crate::subtool::DualMode::Normal;
        // each buffer's tile looked up once: every pixel here is in it
        let alpha = self.alpha.tile(tx, ty);
        let dual = self.dual.as_ref().map(|d| d.tile(tx, ty));
        let cap = self.cap.as_ref().and_then(|c| c.tile(tx, ty));
        let density = self.texture_density.as_ref().map(|t| t.tile(tx, ty));
        let colours = self.colours.as_ref().and_then(|c| c.tile(tx, ty));
        let value = |t: Option<&[f32]>, i: usize| t.and_then(|t| t.get(i)).copied().unwrap_or(0.0);
        let (ox, oy) = ((tx * TILE) as i32, (ty * TILE) as i32);
        let part = region.intersect(IRect::new(ox, oy, ox + TILE as i32, oy + TILE as i32));
        for y in part.y0..part.y1 {
            for x in part.x0..part.x1 {
                if x >= skip.x0 && x < skip.x1 && y >= skip.y0 && y < skip.y1 {
                    continue;
                }
                let i = ((y - oy) as u32 * TILE + (x - ox) as u32) as usize;
                let held = before.as_ref().and_then(|t| t.px.get(i * 4..i * 4 + 4));
                let total = value(alpha, i);
                let second = dual.map_or(0.0, |d| value(d, i));
                let second_alone = second > 0.0 && normal_second;
                let Some(px) = pixels.get_mut(i * 4..i * 4 + 4) else { continue };
                let painted = total > 0.0 || second_alone;
                if !painted {
                    // no paint: the picture before the stroke as it was (each byte comes back from
                    // its 0 to 1 number unchanged)
                    match held {
                        Some(held) => px.copy_from_slice(held),
                        None => px.fill(0),
                    }
                    continue;
                }
                let was: Px = match held {
                    Some(&[r, g, b, a]) => [r, g, b, a].map(|v| f32::from(v) / 255.0),
                    _ => [0.0; 4],
                };
                // the stroke's opacity (each pixel's strongest dab's, with dynamics) holds it
                // (and the result never passes it: measured, a stroke never passes its
                // opacity): before the paper's colour burn and height modes, which leave a faint
                // stroke out (fitted: the wash ink's and splatter wash's rows, faint where their
                // opacity is low), after the others (fitted: the grain blender's row under its
                // compare mode); then the second brush works on what shows (measured: its modes
                // see the strengthened stroke; the bleeding ink's height mode on the held stroke)
                let limit = match cap {
                    Some(c) if total > 0.0 => (value(Some(c), i) / total).min(1.0),
                    _ => opacity,
                };
                let mut a = total;
                let paper = stroke_paper.as_ref().filter(|_| total > 0.0);
                let first = paper.is_some() && matches!(tex.mode, TextureMode::ColorBurn | TextureMode::Height);
                if first {
                    a *= limit;
                }
                if let Some(p) = paper {
                    let density = match density.map(|t| value(t, i)) {
                        Some(d) => d,
                        None => tex.density / 100.0,
                    };
                    a = blend::texture_on(tex.mode, a, p.at(x, y), density, None);
                }
                if !first {
                    a *= limit;
                }
                // the stroke as laid before its opacity, for the watercolour edge
                let mut cover = if limit > 0.0 { (a / limit).min(1.0) } else { a };
                // (with the second brush's colours laid, its mode works on those: only in normal mode is
                // its shape beside the main stroke's; read: a second brush of solid colours subtracted
                // shades the stroke, it doesn't take it away)
                if self.dual.is_some() && (!self.dual_rgb || normal_second) {
                    match self.s.dual.mode {
                        // normal: the second brush's own shape beside the main stroke, at the
                        // stroke's opacity
                        crate::subtool::DualMode::Normal => {
                            a = blend::dual(self.s.dual.mode, a, second * limit);
                            cover = blend::dual(self.s.dual.mode, cover, second);
                        }
                        // darken: the second brush held by the opacity too (fitted: the splatter
                        // wash's lines fall with pressure as its opacity does, 0.63 of the full
                        // pressure's ink at half)
                        crate::subtool::DualMode::Darken => {
                            a = blend::dual(self.s.dual.mode, a, second * limit).min(limit);
                            cover = a;
                        }
                        mode => {
                            a = blend::dual(mode, a, second).min(limit);
                            cover = a;
                        }
                    }
                }
                let mut rgb = match colours.and_then(|c| c.get(i * 3..i * 3 + 3)) {
                    Some(&[r, g, b]) if total > 0.0 => [r, g, b].map(|v| (v / total).clamp(0.0, 1.0)),
                    _ => base,
                };
                if self.dual_rgb {
                    rgb = self.with_second(rgb, total, x, y, second);
                }
                let mut alpha = a;
                if let Some(rim) = rim {
                    let k = ((y - region.y0) as usize) * width + (x - region.x0) as usize;
                    let [e, t] = rim.get(k).copied().unwrap_or([0.0, 1.0]);
                    if e > 0.0 {
                        let grain = edge_grain(x, y);
                        (rgb, alpha) = water_edge(&self.s.water_edge, rgb, alpha, cover, e, t, grain);
                    }
                }
                let noise = if dissolve { pixel_hash(x, y, self.seed) } else { 0.0 };
                let mut out = blend::lay(mode, was, rgb, alpha, opacity, noise);
                if self.lock_alpha {
                    out = keep_alpha(out, was);
                }
                out = self.keep_outside(x, y, out, was);
                if self.whole {
                    out = whole_pixel(out, was);
                }
                for (o, v) in px.iter_mut().zip(out) {
                    *o = to_byte(v);
                }
            }
        }
    }

    /// `composite_tile` as it was, each buffer looked up for each pixel: for the tests.
    #[cfg(test)]
    fn composite_tile_pixel_by_pixel(
        &self,
        pixels: &mut [u8],
        tx: u32,
        ty: u32,
        region: IRect,
        rim: Option<&[[f32; 2]]>,
    ) {
        let width = region.width() as usize;
        let mode = self.s.ink.blend;
        let opacity = (self.s.ink.opacity / 100.0).clamp(0.0, 1.0);
        let tex = &self.s.texture;
        let stroke_paper = tex.paper.filter(|_| !tex.per_dab).and_then(paper_image).map(|p| PaperMap::new(tex, p));
        let dissolve = mode == crate::subtool::BlendMode::Dissolve;
        let base = [self.colour.r, self.colour.g, self.colour.b];
        let before = self.before.tile(tx, ty);
        let (ox, oy) = ((tx * TILE) as i32, (ty * TILE) as i32);
        let part = region.intersect(IRect::new(ox, oy, ox + TILE as i32, oy + TILE as i32));
        for y in part.y0..part.y1 {
            for x in part.x0..part.x1 {
                let i = ((y - oy) as u32 * TILE + (x - ox) as u32) as usize;
                let was: Px = match before.as_ref().and_then(|t| t.px.get(i * 4..i * 4 + 4)) {
                    Some(&[r, g, b, a]) => [r, g, b, a].map(|v| f32::from(v) / 255.0),
                    _ => [0.0; 4],
                };
                let total = self.alpha.value(x, y);
                let second = self.dual.as_ref().map_or(0.0, |d| d.value(x, y));
                let mut out = was;
                let second_alone = second > 0.0 && self.s.dual.mode == crate::subtool::DualMode::Normal;
                if total > 0.0 || second_alone {
                    // the stroke's opacity (each pixel's strongest dab's, with dynamics) holds it
                    // (and the result never passes it: measured, a stroke never passes its
                    // opacity): before the paper's colour burn and height modes, which leave a faint
                    // stroke out (fitted: the wash ink's and splatter wash's rows, faint where their
                    // opacity is low), after the others (fitted: the grain blender's row under its
                    // compare mode); then the second brush works on what shows (measured: its modes
                    // see the strengthened stroke; the bleeding ink's height mode on the held stroke)
                    let limit = match self.cap.as_ref().and_then(|c| c.tile(tx, ty).map(|_| c.value(x, y))) {
                        Some(held) if total > 0.0 => (held / total).min(1.0),
                        _ => opacity,
                    };
                    let mut a = total;
                    let paper = stroke_paper.as_ref().filter(|_| total > 0.0);
                    let first = paper.is_some() && matches!(tex.mode, TextureMode::ColorBurn | TextureMode::Height);
                    if first {
                        a *= limit;
                    }
                    if let Some(p) = paper {
                        let density = match self.texture_density.as_ref().map(|t| t.value(x, y)) {
                            Some(d) => d,
                            None => tex.density / 100.0,
                        };
                        a = blend::texture_on(tex.mode, a, p.at(x, y), density, None);
                    }
                    if !first {
                        a *= limit;
                    }
                    // the stroke as laid before its opacity, for the watercolour edge
                    let mut cover = if limit > 0.0 { (a / limit).min(1.0) } else { a };
                    if self.dual.is_some() && (!self.dual_rgb || self.s.dual.mode == crate::subtool::DualMode::Normal) {
                        match self.s.dual.mode {
                            // normal: the second brush's own shape beside the main stroke, at the
                            // stroke's opacity
                            crate::subtool::DualMode::Normal => {
                                a = blend::dual(self.s.dual.mode, a, second * limit);
                                cover = blend::dual(self.s.dual.mode, cover, second);
                            }
                            // darken: the second brush held by the opacity too (fitted: the splatter
                            // wash's lines fall with pressure as its opacity does, 0.63 of the full
                            // pressure's ink at half)
                            crate::subtool::DualMode::Darken => {
                                a = blend::dual(self.s.dual.mode, a, second * limit).min(limit);
                                cover = a;
                            }
                            mode => {
                                a = blend::dual(mode, a, second).min(limit);
                                cover = a;
                            }
                        }
                    }
                    let mut rgb = match self.colours.as_ref().and_then(|c| c.at(x, y)) {
                        Some(&[r, g, b]) if total > 0.0 => [r, g, b].map(|v| (v / total).clamp(0.0, 1.0)),
                        _ => base,
                    };
                    if self.dual_rgb {
                        rgb = self.with_second(rgb, total, x, y, second);
                    }
                    let mut alpha = a;
                    if let Some(rim) = rim {
                        let k = ((y - region.y0) as usize) * width + (x - region.x0) as usize;
                        let [e, t] = rim.get(k).copied().unwrap_or([0.0, 1.0]);
                        if e > 0.0 {
                            let grain = edge_grain(x, y);
                            (rgb, alpha) = water_edge(&self.s.water_edge, rgb, alpha, cover, e, t, grain);
                        }
                    }
                    let noise = if dissolve { pixel_hash(x, y, self.seed) } else { 0.0 };
                    out = blend::lay(mode, was, rgb, alpha, opacity, noise);
                    if self.lock_alpha {
                        out = keep_alpha(out, was);
                    }
                    out = self.keep_outside(x, y, out, was);
                    if self.whole {
                        out = whole_pixel(out, was);
                    }
                }
                if let Some(px) = pixels.get_mut(i * 4..i * 4 + 4) {
                    for (o, v) in px.iter_mut().zip(out) {
                        *o = (v * 255.0).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }

    fn any_paint_near(&self, tx: u32, ty: u32) -> bool {
        let (x0, y0) = (tx.saturating_sub(1), ty.saturating_sub(1));
        let painted = |x: u32, y: u32| {
            self.alpha.tile(x, y).is_some() || self.dual.as_ref().is_some_and(|d| d.tile(x, y).is_some())
        };
        (y0..=ty + 1).any(|y| (x0..=tx + 1).any(|x| painted(x, y)))
    }

    /// The watercolour edge over `region` (row by row): for each pixel, how much it lies in the rim
    /// and how deep into it (0 at the stroke's outline, 1 at the rim's inner side). The rim is the
    /// band of the edge's width inside the stroke's outline (measured: a band of exactly the width,
    /// its inner side a hard step), softened by the edge's blur.
    fn rim(&self, region: IRect) -> Vec<[f32; 2]> {
        let we = &self.s.water_edge;
        let width = edge_width(we);
        let r = self.edge_margin().max(1);
        let ext = grow(region, r);
        let (w, h) = (ext.width() as usize, ext.height() as usize);
        let mut cover = vec![0.0f32; w * h];
        for y in ext.y0..ext.y1 {
            for x in ext.x0..ext.x1 {
                if let Some(slot) = cover.get_mut(((y - ext.y0) as usize) * w + (x - ext.x0) as usize) {
                    *slot = self.alpha.value(x, y);
                }
            }
        }
        // each painted pixel's distance to the nearest pixel outside the stroke
        let dist = distance_outside(&cover, w, h);
        let mut e: Vec<f32> = cover
            .iter()
            .zip(&dist)
            .map(|(&c, &d)| if c > 0.0 { (width + 0.5 - d).clamp(0.0, 1.0) } else { 0.0 })
            .collect();
        let soft = edge_blur(we);
        if soft > 0 {
            e = box_blur(&e, w, h, soft, 2);
        }
        let (rw, rh) = (region.width() as usize, region.height() as usize);
        let mut out = vec![[0.0, 1.0]; rw * rh];
        for y in 0..rh {
            for x in 0..rw {
                let src = (y + r as usize) * w + x + r as usize;
                if let (Some(o), Some(v), Some(d)) = (out.get_mut(y * rw + x), e.get(src), dist.get(src)) {
                    *o = [*v, (d / width).clamp(0.0, 1.0)];
                }
            }
        }
        out
    }

    // ---- the colour-mixing brushes ----

    /// The working copy's pixel (premultiplied), from the layer before the stroke where untouched.
    fn work_px(&self, x: i32, y: i32) -> Px {
        match self.work.as_ref().and_then(|w| w.at(x, y)) {
            Some(&[r, g, b, a]) => [r, g, b, a],
            _ => px_of(&self.before, x, y),
        }
    }

    /// Paints a colour-mixing dab straight onto the working copy; returns its pixels.
    fn mix_dab(&mut self, dab: &Dab) -> IRect {
        // (a spray's particle is thinned by its flow as any dab, its paint showing whole where
        // several cross: measured, the stipple's lone marks at a quarter pressure 0.44, its band's
        // middle 0.68 there)
        let (area, hits) = self.rasterise(dab);
        if dab.dual {
            // the second brush's mask, for the main dabs after it
            self.mask_dab(dab, &hits, false);
            self.scratch = hits;
            return IRect::EMPTY;
        }
        if area.is_empty() {
            self.scratch = hits;
            return area;
        }
        let ink = self.s.ink.clone();
        let brush = [dab.colour.r, dab.colour.g, dab.colour.b];
        let running = ink.mixing == ColourMixing::RunningColour;
        let stretch = (ink.colour_stretch / 100.0).clamp(0.0, 1.0);
        // the amount of paint as it shows (measured: the mixes laid with no stretch over white sit
        // where a perceptual mix at 0.373, 0.817 and 0.966 does for amounts 20, 50 and 80, within
        // 2.5 levels; straight between); the running colour's own (measured too: `running_amount`)
        let amount = if running { running_amount(dab.paint_amount, stretch) } else { shown_amount(dab.paint_amount) };
        // (the running colour's mixes measured as plain perceptual ones, the brightness correction
        // set to the middle level)
        let correction = if running { 0 } else { ink.brightness_correction };
        // `base`: the opacity the paint picks up besides the colour's own (blending: the stroke's own
        // paint under the dab)
        let paint_of = |source: Px, base: f32| -> Px {
            let rgb = if source[3] > 1e-4 {
                blend::mix(blend::straight(source), brush, amount, ink.perceptual, correction)
            } else {
                brush
            };
            let a0 = source[3].max(base);
            let alpha = a0 + (1.0 - a0) * dab.paint_density;
            [rgb[0] * alpha, rgb[1] * alpha, rgb[2] * alpha, alpha]
        };
        // a spray's particles share one paint, picked up once under the whole spray (measured: the
        // stipple's marks each about as dark as the others, never darker where they cross, lighter
        // where the band holds less paint)
        let shared = match (dab.spray, self.shared) {
            (Some(d), Some((k, c))) if d == k => Some(c),
            _ => None,
        };
        let carried = match shared {
            Some(c) => c,
            None => {
                let at = match dab.spray {
                    Some(d) => Dab {
                        x: d.x,
                        y: d.y,
                        radius: d.radius * SPRAY_PICK_REACH,
                        thickness: 1.0,
                        picture: None,
                        ..*dab
                    },
                    None => *dab,
                };
                let carried = self.pick_up(&at, running, stretch, &paint_of);
                self.shared = dab.spray.map(|d| (d, carried));
                carried
            }
        };
        // the running colour reads the layer (as it was) blurred, each pixel's colour mixed with
        // the carried one by the stretch (measured: 0.74 at 50, 0.93 at 100)
        let blur = running.then(|| self.blurred_before(area, dab.blur, ink.high_quality_blur));
        let keep = run_keep(stretch);
        let darken = self.s.stroke.darken_tips;
        // blending: one paint for the whole dab, the paint on the brush
        let carried_paint = if running { None } else { Some(carried) };
        let mut writes = Vec::with_capacity(hits.len());
        for &(x, y, v) in &hits {
            let second = self.dual.as_ref().map_or(0.0, |d| d.value(x, y));
            let v = match &self.dual {
                Some(_) if self.dual_rgb && self.s.dual.mode != DualMode::Normal => v,
                Some(_) => blend::dual(self.s.dual.mode, v, second),
                None => v,
            };
            if v <= 0.0 {
                continue;
            }
            let dst = self.work_px(x, y);
            let paint = match (&blur, carried_paint) {
                (Some(b), _) => {
                    let k = ((y - area.y0) as usize) * area.width() as usize + (x - area.x0) as usize;
                    let blurred = b.get(k).copied().unwrap_or(dst);
                    paint_of(blend::lerp4(blurred, carried, keep), 0.0)
                }
                (None, Some(p)) => p,
                (None, None) => paint_of(carried, 0.0),
            };
            // (the second brush's colours laid on the paint the brush carries)
            let paint = if self.dual_rgb && second > 0.0 && paint[3] > 1e-6 {
                let a = paint[3];
                let [r, g, b] = self.with_second(blend::straight(paint), 1.0, x, y, second);
                [r * a, g * a, b * a, a]
            } else {
                paint
            };
            let mut k = v.clamp(0.0, 1.0);
            if darken {
                // blending tips by darkening: each pixel takes its paint from its strongest dab, the
                // weaker ones after it adding nothing (fitted: the crayon's and pastel's lines, whose
                // ink stays within their strongest dabs' at every pressure)
                let (tx, ty, i) = slot(x, y);
                let Some(most) = self.alpha.tile_mut(tx, ty, |_| {}).and_then(|t| t.get_mut(i)) else { continue };
                if k <= *most {
                    continue;
                }
                let was = *most;
                *most = k;
                k = (k - was) / (1.0 - was).max(1e-6);
            }
            let mut out = blend::lerp4(dst, paint, k);
            // the paint builds no further than the pixel's strongest dab's opacity lets it, as any
            // stroke's (fitted: the wet-in-wet's lines at four pressures lay 0.45, 0.73, 0.84 and
            // 0.95 where its opacity's dynamics give 0.33, 0.55, 0.78 and 1; the fine gouache's
            // opacity at random, its strongest dab near 1 everywhere, holds nothing), never taking
            // away paint already there
            if let Some(cap) = self.cap.as_mut() {
                let (tx, ty, i) = slot(x, y);
                let most = match cap.tile_mut(tx, ty, |_| {}).and_then(|t| t.get_mut(i)) {
                    Some(c) => {
                        *c = c.max(dab.opacity);
                        *c
                    }
                    None => 1.0,
                };
                let limit = most.clamp(0.0, 1.0).powf(MIXING_OPACITY_POWER).max(dst[3]);
                if out[3] > limit && out[3] > 1e-6 {
                    let down = limit / out[3];
                    out = [out[0] * down, out[1] * down, out[2] * down, limit];
                }
            }
            writes.push((x, y, out, k));
        }
        self.scratch = hits;
        // a paper over the whole stroke and the watercolour edge work on what the stroke built up (see
        // `write_work`)
        if !darken && (self.texture_density.is_some() || self.s.water_edge.on) {
            for &(x, y, _, k) in &writes {
                let (tx, ty, i) = slot(x, y);
                if let Some(a) = self.alpha.tile_mut(tx, ty, |_| {}).and_then(|t| t.get_mut(i)) {
                    *a += k * (1.0 - *a);
                }
            }
        }
        if let Some(density) = self.texture_density.as_mut() {
            for &(x, y, _, _) in &writes {
                let (tx, ty, i) = slot(x, y);
                if let Some(td) = density.tile_mut(tx, ty, |_| {}).and_then(|t| t.get_mut(i)) {
                    *td = td.max(dab.texture_density);
                }
            }
        }
        let before = &self.before;
        if let Some(work) = self.work.as_mut() {
            for (x, y, out, _) in writes {
                let (tx, ty, i) = slot(x, y);
                let init = |t: &mut [f32]| fill_from(t, before, tx, ty);
                if let Some(px) = work.tile_mut(tx, ty, init).and_then(|t| t.get_mut(i * 4..i * 4 + 4)) {
                    px.copy_from_slice(&out);
                }
            }
        }
        area
    }

    /// The paint on a colour-mixing brush after dab `dab` picks up what lies under it (`paint_of`:
    /// the brush's colour mixed with a colour and the opacity picked up besides it).
    fn pick_up(&mut self, dab: &Dab, running: bool, stretch: f32, paint_of: &dyn Fn(Px, f32) -> Px) -> Px {
        // blending: what lies under the dab as the layer was before the stroke (the stroke's own
        // paint isn't picked up again), mixed with the brush's colour, is where the paint heads;
        // the paint on the brush starts as the colour under the first dab and follows that over a
        // length set by the colour stretch and the amount (fitted to fourteen measured strokes:
        // (0.8 + 0.052 × stretch) × (1 - amount)^1.9 brush sizes; 4.3 levels off on average)
        // (both read the layer as it was before the stroke: measured, the stroke's own paint isn't
        // picked up again)
        let under = self.sample_under(dab, |x, y| px_of(&self.before, x, y));
        // the opacity blending picks up does count the stroke's own paint (measured on a clear layer:
        // the gouache's single dab lays its density times its flow, its line builds to 0.91 at a
        // density of 60)
        let picked = if running { 0.0 } else { self.sample_under(dab, |x, y| self.work_px(x, y))[3] };
        let size = (dab.radius * 2.0).max(1.0);
        let reach = if running {
            // the running colour carries what it picked up over 0.48 brush sizes at a stretch of 50,
            // never letting go at 100 and at once at 0 (measured: the red carried into white and
            // white into red at the band's edges)
            RUN_FOLLOW * size * stretch / (1.0 - stretch).max(1e-4)
        } else {
            size * (0.8 + 5.2 * stretch) * (1.0 - dab.paint_amount.clamp(0.0, 1.0)).powf(1.9)
        };
        let follow = |moved: f32| if reach > 1e-3 { 1.0 - (-moved / reach).exp() } else { 1.0 };
        let carried = match self.carried {
            // the first dab: the colour under it, as far towards the paint as half a dab goes
            None if !running => blend::lerp4(under, paint_of(under, picked), follow(dab.radius)),
            None => under,
            Some((c, cx, cy)) if !running => {
                let moved = (dab.x - cx).hypot(dab.y - cy);
                blend::lerp4(c, paint_of(under, picked), follow(moved))
            }
            Some((c, cx, cy)) => {
                let moved = (dab.x - cx).hypot(dab.y - cy);
                blend::lerp4(c, under, follow(moved))
            }
        };
        self.carried = Some((carried, dab.x, dab.y));
        carried
    }

    /// The layer as it was before the stroke over `area` blurred by `radius` pixels (row by row,
    /// premultiplied).
    fn blurred_before(&self, area: IRect, radius: f32, high_quality: bool) -> Vec<Px> {
        let r = radius.max(0.0).round() as usize;
        let ext = grow(area, r as i32).intersect(self.before.bounds());
        let (w, h) = (ext.width() as usize, ext.height() as usize);
        let mut chans = [vec![0.0f32; w * h], vec![0.0f32; w * h], vec![0.0f32; w * h], vec![0.0f32; w * h]];
        for y in ext.y0..ext.y1 {
            for x in ext.x0..ext.x1 {
                let k = ((y - ext.y0) as usize) * w + (x - ext.x0) as usize;
                for (c, v) in chans.iter_mut().zip(px_of(&self.before, x, y)) {
                    if let Some(s) = c.get_mut(k) {
                        *s = v;
                    }
                }
            }
        }
        if r > 0 {
            let passes = if high_quality { 3 } else { 1 };
            for c in chans.iter_mut() {
                *c = box_blur(c, w, h, r, passes);
            }
        }
        let (aw, ah) = (area.width() as usize, area.height() as usize);
        let (dx, dy) = ((area.x0 - ext.x0) as usize, (area.y0 - ext.y0) as usize);
        let mut out = vec![[0.0f32; 4]; aw * ah];
        for y in 0..ah {
            for x in 0..aw {
                let k = (y + dy) * w + x + dx;
                if let Some(o) = out.get_mut(y * aw + x) {
                    *o = [0, 1, 2, 3].map(|c| chans.get(c).and_then(|ch| ch.get(k)).copied().unwrap_or(0.0));
                }
            }
        }
        out
    }

    /// The watercolour edge on a colour-mixing brush's pixel `px` (premultiplied, laid over `was`, `total` of it
    /// the stroke's): the stroke's share of it darkened and strengthened as any brush's paint is in the rim
    /// ([`water_edge`]), what still shows of the layer under it left alone. GUESS: that such a brush has the
    /// edge at all, as its files set one; and that the rim lays no more paint than the brush itself carries
    /// (its density of paint), so one that only blends darkens its rim and never colours a clear layer.
    fn edged(&self, px: Px, was: Px, total: f32, e: f32, t: f32, grain: f32) -> Px {
        let total = total.clamp(0.0, 1.0);
        let under = 1.0 - total;
        let own = (px[3] - was[3] * under).clamp(0.0, 1.0);
        if own <= 1e-5 {
            return px;
        }
        let share = |p: f32, w: f32| ((p - w * under) / own).clamp(0.0, 1.0);
        let rgb = [share(px[0], was[0]), share(px[1], was[1]), share(px[2], was[2])];
        let carried = (self.s.ink.paint_density / 100.0).clamp(0.0, 1.0);
        let cover = own + (total - own).max(0.0) * carried;
        let (to, alpha) = water_edge(&self.s.water_edge, rgb, own, cover, e, t, grain);
        let all = (px[3] + alpha - own).clamp(0.0, 1.0);
        let moved = |p: f32, from: f32, to: f32| (p + to * alpha - from * own).clamp(0.0, all);
        [moved(px[0], rgb[0], to[0]), moved(px[1], rgb[1], to[1]), moved(px[2], rgb[2], to[2]), all]
    }

    /// Writes the working copy into the layer inside `rect`, the watercolour edge laid on it `with_edge`.
    fn write_work(&self, target: &mut Raster, rect: IRect, with_edge: bool) {
        let Some(work) = &self.work else { return };
        let rim = (with_edge && self.s.water_edge.on).then(|| self.rim(rect));
        let wide = rect.width() as usize;
        let tex = &self.s.texture;
        let paper = tex.paper.filter(|_| !tex.per_dab).and_then(paper_image).map(|p| PaperMap::new(tex, p));
        let at = |t: Option<&[f32]>, i: usize| t.and_then(|t| t.get(i)).copied().unwrap_or(0.0);
        for (tx, ty) in self.before.tiles_in(rect) {
            let Some(src) = work.tile(tx, ty) else {
                target.set_tile(tx, ty, self.before.tile(tx, ty).cloned());
                continue;
            };
            let before = self.before.tile(tx, ty).cloned();
            let Some(tile) = target.tile_mut(tx, ty) else { continue };
            let laid = self.alpha.tile(tx, ty);
            let dense = self.texture_density.as_ref().and_then(|t| t.tile(tx, ty));
            for (i, (o, v)) in tile.px.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0).enumerate() {
                let (x, y) =
                    ((tx * TILE) as i32 + (i as u32 % TILE) as i32, (ty * TILE) as i32 + (i as u32 / TILE) as i32);
                // (the edge is known in `rect` alone: the rest of the tile stays as it was laid)
                if rim.is_some() && (x < rect.x0 || x >= rect.x1 || y < rect.y0 || y >= rect.y1) {
                    continue;
                }
                let mut px = *v;
                if self.lock_alpha || self.selection.is_some() || paper.is_some() || rim.is_some() {
                    let was: Px = match before.as_ref().and_then(|t| t.px.get(i * 4..i * 4 + 4)) {
                        Some(&[r, g, b, a]) => [r, g, b, a].map(|c| f32::from(c) / 255.0),
                        _ => [0.0; 4],
                    };
                    let mut total = at(laid, i);
                    if let Some(p) = paper.as_ref().filter(|_| total > 0.0) {
                        // as much of the mixed paint as the paper leaves of the stroke's coverage, held
                        // as an opacity holds it
                        let shown = blend::texture_on(tex.mode, total, p.at(x, y), at(dense, i), None);
                        let share = (shown / total).max(0.0).powf(MIXING_OPACITY_POWER);
                        let mixed = blend::lerp4(was, px, share);
                        let a = mixed[3].clamp(0.0, 1.0);
                        px = [mixed[0].clamp(0.0, a), mixed[1].clamp(0.0, a), mixed[2].clamp(0.0, a), a];
                        total = (total * share).min(1.0);
                    }
                    if let Some(rim) = rim.as_ref().filter(|_| total > 0.0) {
                        let k = ((y - rect.y0) as usize) * wide + (x - rect.x0) as usize;
                        let [e, t] = rim.get(k).copied().unwrap_or([0.0, 1.0]);
                        if e > 0.0 {
                            px = self.edged(px, was, total, e, t, edge_grain(x, y));
                        }
                    }
                    if self.lock_alpha {
                        px = keep_alpha(px, was);
                    }
                    px = self.keep_outside(x, y, px, was);
                }
                *o = px.map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8);
            }
        }
    }
}

/// The watercolour edge's width, pixels.
fn edge_width(we: &crate::subtool::WaterEdge) -> f32 {
    we.width.pixels().clamp(0.1, 200.0)
}

/// The radius of each of the two passes the watercolour edge's blur takes, pixels.
fn edge_blur(we: &crate::subtool::WaterEdge) -> usize {
    we.blur.pixels().max(0.0).round() as usize
}

/// How a colour-mixing brush's opacity holds its paint, and its paper over the whole stroke: the paint
/// builds no further than the pixel's strongest dab's opacity to this power, times what the paper leaves
/// to it (fitted on the wet-in-wet's lines, whose paper leaves 0.89: its opacity's 0.33, 0.55, 0.78 and
/// 1 lay 0.45, 0.73, 0.84 and 0.95, here 0.48, 0.65, 0.80 and 0.93).
const MIXING_OPACITY_POWER: f32 = 0.6;

/// The amount of paint a blending brush lays as it shows: the share of a perceptual mix (measured
/// at amounts 20, 50 and 80 over white, straight between).
/// The running colour: how far its carried colour follows what lies under the brush, in brush sizes
/// at a colour stretch of 50 (the length grows as stretch / (1 - stretch)).
const RUN_FOLLOW: f32 = 0.48;
/// How much of each pixel's colour the running colour takes from the carried one at a colour
/// stretch (0..1): none without stretch, 0.74 at 50 and 0.93 at 100 (measured), straight between.
fn run_keep(stretch: f32) -> f32 {
    let s = if stretch.is_finite() { stretch.clamp(0.0, 1.0) } else { 0.0 };
    if s <= 0.5 { 1.48 * s } else { 0.74 + 0.38 * (s - 0.5) }
}

/// The running colour's share of the brush's colour in a perceptual mix for an amount of paint
/// (0..1) and a colour stretch (0..1): measured over white at amounts 40, 80 and 100 (0.672, 0.91,
/// 0.954, no different at stretches 0 and 50), straight between; at a stretch of 100 less (0.762
/// of it at 40, 0.903 at 80), growing in from 50.
fn running_amount(amount: f32, stretch: f32) -> f32 {
    const MEASURED: [(f32, f32); 4] = [(0.0, 0.0), (0.4, 0.672), (0.8, 0.91), (1.0, 0.954)];
    let a = if amount.is_finite() { amount.clamp(0.0, 1.0) } else { 0.0 };
    let s = if stretch.is_finite() { stretch.clamp(0.0, 1.0) } else { 0.0 };
    let mut t = 0.954;
    for w in MEASURED.windows(2) {
        if let [(x0, y0), (x1, y1)] = *w
            && a <= x1
        {
            t = y0 + (y1 - y0) * (a - x0) / (x1 - x0);
            break;
        }
    }
    let at_full = 0.621 + 0.3525 * a;
    let w = ((s - 0.5) / 0.5).clamp(0.0, 1.0);
    t * (1.0 - w * (1.0 - at_full))
}

fn shown_amount(amount: f32) -> f32 {
    const MEASURED: [(f32, f32); 5] = [(0.0, 0.0), (0.2, 0.373), (0.5, 0.817), (0.8, 0.966), (1.0, 1.0)];
    let a = if amount.is_finite() { amount.clamp(0.0, 1.0) } else { 0.0 };
    for w in MEASURED.windows(2) {
        if let [(x0, y0), (x1, y1)] = *w
            && a <= x1
        {
            return y0 + (y1 - y0) * (a - x0) / (x1 - x0);
        }
    }
    1.0
}

/// The premultiplied pixel `px` at the opacity `was` had (the colour `was` had where `px` has
/// none left), except where `px` has less: erasing still erases (measured: the eraser takes
/// opacity away on a layer whose transparent pixels are locked; paint only recolours).
/// A pixel a stroke reached on a black-and-white layer (`px`, premultiplied, over `was`): clear
/// when it lost opacity, fully opaque in its own colour when it gained any (however little).
fn whole_pixel(px: Px, was: Px) -> Px {
    if px[3] < was[3] - 1e-6 {
        return [0.0; 4];
    }
    if px[3] > was[3] && px[3] > 0.0 {
        let a = px[3];
        return [(px[0] / a).min(1.0), (px[1] / a).min(1.0), (px[2] / a).min(1.0), 1.0];
    }
    px
}

fn keep_alpha(px: Px, was: Px) -> Px {
    if px[3] < was[3] - 1e-6 {
        return px;
    }
    if was[3] <= 0.0 {
        return [0.0; 4];
    }
    if px[3] <= 0.0 {
        return was;
    }
    let k = was[3] / px[3];
    [px[0] * k, px[1] * k, px[2] * k, was[3]]
}

/// A watercolour edge on a pixel's colour and opacity: `e` how much the pixel lies in the rim,
/// `t` how deep into it (0 at the outline), `cover` the stroke's coverage there before its
/// opacity. Fitted to the measured rims: within the rim the paint is laid at its full coverage, not
/// the stroke's opacity (by min(1, (opacity / 5)²): opacity 5 already lays it whole), and darkened
/// by 0.79 × darkness × (1 − e^(−9.4 × opacity × (1 − 0.98 t))) (mean 0.021 off the measured
/// darkening across four rims), times the edge's `grain` there ([`edge_grain`]).
fn water_edge(
    we: &crate::subtool::WaterEdge,
    rgb: [f32; 3],
    alpha: f32,
    cover: f32,
    e: f32,
    t: f32,
    grain: f32,
) -> ([f32; 3], f32) {
    if we.vivid {
        let strength = we.strength / 100.0 * e;
        let (h, s, v) = Rgba::new(rgb[0], rgb[1], rgb[2], 1.0).to_hsv();
        let k = we.vividness / 100.0 * e;
        let vivid = Rgba::from_hsv(h, s + (1.0 - s) * 0.5 * k, v * (1.0 - 0.25 * k), 1.0);
        ([vivid.r, vivid.g, vivid.b], (alpha + (1.0 - alpha) * strength * alpha.sqrt()).clamp(0.0, 1.0))
    } else {
        let o = (we.opacity / 100.0).clamp(0.0, 1.0);
        let gain = ((we.opacity / 5.0).powi(2)).clamp(0.0, 1.0) * e;
        let alpha = (alpha + (cover.clamp(0.0, 1.0) - alpha).max(0.0) * gain).clamp(0.0, 1.0);
        let dark =
            (0.79 * (we.darkness / 100.0).clamp(0.0, 1.0) * (1.0 - (-9.4 * o * (1.0 - 0.98 * t)).exp()) * e * grain)
                .min(1.0);
        (rgb.map(|c| c * (1.0 - dark)), alpha)
    }
}

/// A 0 to 1 number as a byte, rounded half away from 0 and held to 0..=255: the same to the bit
/// as `(v * 255.0).round().clamp(0.0, 255.0) as u8`, without the library call `round` is on
/// processors without its own instruction.
#[inline]
fn to_byte(v: f32) -> u8 {
    let x = v * 255.0;
    if x >= 255.0 {
        255
    } else if x > 0.0 {
        // below 255, `x - whole` is exact
        let whole = x as u32;
        (whole + u32::from(x - whole as f32 >= 0.5)) as u8
    } else {
        // (also NaN, as `as u8` takes it)
        0
    }
}

/// The watercolour edge's grain at canvas pixel (`x`, `y`): how much more or less it darkens
/// there, 0.95 to 1.052 from a fixed 16 x 16 tile of our own, so the rim varies by about 5 % with
/// a 16 px period.
pub fn edge_grain(x: i32, y: i32) -> f32 {
    let (i, j) = (x.rem_euclid(16) as u32, y.rem_euclid(16) as u32);
    let mut h = (i * 16 + j).wrapping_mul(0x9E37_79B9) ^ 0x5BD1_E995;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    0.95 + 0.0004 * (h & 0xFF) as f32
}

/// Each pixel's distance to the nearest pixel outside the stroke (coverage under a half) in a
/// `w` × `h` field of coverage; 0 outside. The exact distance between pixel centres, in two
/// passes of the lower envelope of parabolas (rows, then columns).
fn distance_outside(cover: &[f32], w: usize, h: usize) -> Vec<f32> {
    const FAR: f64 = 1e12;
    let mut sq: Vec<f64> = cover.iter().map(|&c| if c < 0.5 { 0.0 } else { FAR }).collect();
    let n = w.max(h);
    let mut line = vec![0.0f64; n];
    let mut out = vec![0.0f64; n];
    for y in 0..h {
        for x in 0..w {
            if let (Some(l), Some(v)) = (line.get_mut(x), sq.get(y * w + x)) {
                *l = *v;
            }
        }
        envelope(line.get(..w).unwrap_or(&[]), out.get_mut(..w).unwrap_or(&mut []));
        for x in 0..w {
            if let (Some(v), Some(o)) = (sq.get_mut(y * w + x), out.get(x)) {
                *v = *o;
            }
        }
    }
    for x in 0..w {
        for y in 0..h {
            if let (Some(l), Some(v)) = (line.get_mut(y), sq.get(y * w + x)) {
                *l = *v;
            }
        }
        envelope(line.get(..h).unwrap_or(&[]), out.get_mut(..h).unwrap_or(&mut []));
        for y in 0..h {
            if let (Some(v), Some(o)) = (sq.get_mut(y * w + x), out.get(y)) {
                *v = *o;
            }
        }
    }
    sq.iter().map(|v| v.sqrt().min(1e6) as f32).collect()
}

/// The squared distance transform of one line `f` (0 at the sources, far elsewhere) into `d`.
fn envelope(f: &[f64], d: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let fv = |i: usize| f.get(i).copied().unwrap_or(1e12);
    // the parabolas of the lower envelope and where each takes over
    let mut v: Vec<usize> = Vec::with_capacity(n);
    let mut z: Vec<f64> = Vec::with_capacity(n + 1);
    v.push(0);
    z.push(f64::NEG_INFINITY);
    for q in 1..n {
        let qf = q as f64;
        while let Some(&vk) = v.last() {
            let vkf = vk as f64;
            let s = ((fv(q) + qf * qf) - (fv(vk) + vkf * vkf)) / (2.0 * qf - 2.0 * vkf);
            let zk = z.last().copied().unwrap_or(f64::NEG_INFINITY);
            if s <= zk && v.len() > 1 {
                v.pop();
                z.pop();
                continue;
            }
            if s <= zk {
                // the first parabola is hidden everywhere: this one takes its place
                v.clear();
                z.clear();
                v.push(q);
                z.push(f64::NEG_INFINITY);
            } else {
                v.push(q);
                z.push(s);
            }
            break;
        }
    }
    let mut k = 0usize;
    for (q, out) in d.iter_mut().enumerate() {
        let qf = q as f64;
        while z.get(k + 1).is_some_and(|&next| next < qf) {
            k += 1;
        }
        let vk = v.get(k).copied().unwrap_or(0);
        let dq = qf - vk as f64;
        *out = dq * dq + fv(vk);
    }
}

/// `rect` grown by `by` pixels all round.
fn grow(rect: IRect, by: i32) -> IRect {
    if rect.is_empty() || by <= 0 { rect } else { IRect::new(rect.x0 - by, rect.y0 - by, rect.x1 + by, rect.y1 + by) }
}

/// A raster's pixel as premultiplied 0..1 numbers (clear outside).
fn px_of(r: &Raster, x: i32, y: i32) -> Px {
    if x < 0 || y < 0 {
        return [0.0; 4];
    }
    r.pixel(x as u32, y as u32).map(|v| f32::from(v) / 255.0)
}

/// Fills a working tile from the picture before the stroke.
fn fill_from(t: &mut [f32], before: &Raster, tx: u32, ty: u32) {
    if let Some(src) = before.tile(tx, ty) {
        for (o, v) in t.iter_mut().zip(src.px.iter()) {
            *o = f32::from(*v) / 255.0;
        }
    }
}

/// A texture's paper laid over the canvas: scaled and turned, its brightness and contrast set.
struct PaperMap<'a> {
    paper: &'static crate::materials::PaperImage,
    tex: &'a Texture,
    levels: blend::PaperLevels,
    mean: f32,
    sin: f32,
    cos: f32,
    inv_scale: f32,
}

impl<'a> PaperMap<'a> {
    fn new(tex: &'a Texture, paper: &'static crate::materials::PaperImage) -> PaperMap<'a> {
        let scale = if tex.scale.is_finite() && tex.scale > 0.1 { tex.scale / 100.0 } else { 1.0 };
        let (sin, cos) = tex.rotation.to_radians().sin_cos();
        let levels = blend::PaperLevels::new(tex.brightness, tex.contrast, tex.invert);
        PaperMap { paper, tex, levels, mean: levels.mean(paper.mean()), sin, cos, inv_scale: 1.0 / scale }
    }

    /// The paper under canvas pixel (`x`, `y`).
    fn at(&self, x: i32, y: i32) -> blend::PaperTone {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let (u, v) =
            ((px * self.cos + py * self.sin) * self.inv_scale, (-px * self.sin + py * self.cos) * self.inv_scale);
        let t = self.levels.of(self.paper.sample(u, v));
        let emphasized = self.tex.emphasize;
        // (height isn't emphasised but over a whole stroke, as fitted)
        let t = if emphasized && self.tex.mode == TextureMode::Height && !self.tex.per_dab {
            blend::steepened(t)
        } else {
            t
        };
        blend::PaperTone { t, mean: self.mean, emphasized }
    }
}

/// A box blur of `radius` over a `w` × `h` field, `passes` times (three is close to a Gaussian).
fn box_blur(src: &[f32], w: usize, h: usize, radius: usize, passes: usize) -> Vec<f32> {
    let mut a = src.to_vec();
    if radius == 0 || w == 0 || h == 0 {
        return a;
    }
    let mut b = vec![0.0f32; a.len()];
    let norm = 1.0 / (2 * radius + 1) as f32;
    let get = |v: &[f32], i: usize| v.get(i).copied().unwrap_or(0.0);
    for _ in 0..passes {
        // across, then down; past the edges counts as clear
        for y in 0..h {
            let row = y * w;
            let mut sum: f32 = (0..=radius.min(w - 1)).map(|x| get(&a, row + x)).sum();
            for x in 0..w {
                if let Some(o) = b.get_mut(row + x) {
                    *o = sum * norm;
                }
                if x + radius + 1 < w {
                    sum += get(&a, row + x + radius + 1);
                }
                if x >= radius {
                    sum -= get(&a, row + x - radius);
                }
            }
        }
        for x in 0..w {
            let mut sum: f32 = (0..=radius.min(h - 1)).map(|y| get(&b, y * w + x)).sum();
            for y in 0..h {
                if let Some(o) = a.get_mut(y * w + x) {
                    *o = sum * norm;
                }
                if y + radius + 1 < h {
                    sum += get(&b, (y + radius + 1) * w + x);
                }
                if y >= radius {
                    sum -= get(&b, (y - radius) * w + x);
                }
            }
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dynamics::Effector;
    use crate::materials::{paper, tip};
    use crate::stroke::{Ribbon, Sample, SprayDisc, StrokeEngine};
    use crate::subtool::{AntiAliasing, BlendMode, DualMode, Length, TextureMode};

    fn dab(x: f32, y: f32, radius: f32) -> Dab {
        Dab {
            x,
            y,
            radius,
            thickness: 1.0,
            angle: 0.0,
            picture: None,
            flip_x: false,
            flip_y: false,
            flow: 1.0,
            flow_before_gap: 1.0,
            opacity: 1.0,
            texture_density: 0.5,
            colour: Rgba::BLACK,
            sub: Rgba::WHITE,
            paint_amount: 0.5,
            paint_density: 0.5,
            blur: 0.0,
            dx: 0.0,
            dy: 0.0,
            ribbon: None,
            dual: false,
            spray: None,
        }
    }

    fn pen(opacity: f32, aa: AntiAliasing) -> BrushSettings {
        let mut s = BrushSettings::round(10.0);
        s.ink.opacity = opacity;
        s.anti_aliasing = aa;
        s
    }

    fn red() -> Rgba {
        Rgba::from_rgb_hex(0xFF0000)
    }

    #[test]
    fn a_stroke_paints_its_colour_at_its_opacity_however_often_it_crosses() {
        let mut layer = Raster::new(200, 200);
        let mut s = StrokePaint::new(&layer, &pen(50.0, AntiAliasing::None), red(), 1);
        let r = s.paint(&[dab(100.0, 100.0, 10.0), dab(102.0, 100.0, 10.0), dab(104.0, 100.0, 10.0)], &mut layer);
        assert_eq!(layer.pixel(102, 100), [128, 0, 0, 128]);
        assert_eq!(layer.pixel(150, 150), [0, 0, 0, 0]);
        assert_eq!(s.touched(), r);
        // brush density (flow) builds up, under the opacity
        let mut layer = Raster::new(100, 100);
        let mut s = StrokePaint::new(&layer, &pen(100.0, AntiAliasing::None), Rgba::BLACK, 1);
        s.paint(&[Dab { flow: 0.5, ..dab(50.0, 50.0, 10.0) }], &mut layer);
        assert_eq!(layer.pixel(50, 50)[3], 128);
        s.paint(&[Dab { flow: 0.5, ..dab(50.0, 50.0, 10.0) }], &mut layer);
        assert_eq!(layer.pixel(50, 50)[3], 191);
    }

    #[test]
    fn without_anti_aliasing_the_edge_is_hard_and_with_it_blended() {
        let row = |aa| {
            let mut layer = Raster::new(40, 40);
            let mut s = StrokePaint::new(&layer, &pen(100.0, aa), Rgba::BLACK, 1);
            s.paint(&[dab(20.0, 20.0, 8.0)], &mut layer);
            (0..40).map(|x| layer.pixel(x, 20)[3]).collect::<Vec<u8>>()
        };
        let hard = row(AntiAliasing::None);
        assert!(hard.iter().all(|&a| a == 0 || a == 255), "{hard:?}");
        assert_eq!(hard.iter().filter(|&&a| a == 255).count(), 16);
        let partial = |r: &[u8]| r.iter().filter(|&&a| a > 0 && a < 255).count();
        let (weak, middle, strong) = (row(AntiAliasing::Weak), row(AntiAliasing::Middle), row(AntiAliasing::Strong));
        assert!(partial(&strong) > partial(&weak) && partial(&weak) > 0, "{strong:?} {weak:?}");
        assert!(partial(&middle) >= partial(&weak));
    }

    #[test]
    fn the_eraser_fades_what_was_there() {
        let mut layer = Raster::new(100, 100);
        StrokePaint::new(&layer, &pen(100.0, AntiAliasing::None), Rgba::BLACK, 1)
            .paint(&[dab(50.0, 50.0, 30.0)], &mut layer);
        let mut eraser = pen(100.0, AntiAliasing::None);
        eraser.ink.blend = BlendMode::Erase;
        let mut erase = StrokePaint::new(&layer, &eraser, Rgba::BLACK, 1);
        erase.paint(&[dab(40.0, 50.0, 5.0)], &mut layer);
        assert_eq!(layer.pixel(40, 50), [0, 0, 0, 0]);
        assert_eq!(layer.pixel(60, 50), [0, 0, 0, 255]);
        assert_eq!(erase.before().pixel(40, 50), [0, 0, 0, 255]);
    }

    #[test]
    fn the_blending_mode_works_on_what_is_there() {
        let mut layer = Raster::new(50, 50);
        let grey = Rgba::from_rgb_hex(0x808080);
        StrokePaint::new(&layer, &pen(100.0, AntiAliasing::None), grey, 1).paint(&[dab(25.0, 25.0, 20.0)], &mut layer);
        let mut multiply = pen(100.0, AntiAliasing::None);
        multiply.ink.blend = BlendMode::Multiply;
        StrokePaint::new(&layer, &multiply, red(), 1).paint(&[dab(25.0, 25.0, 5.0)], &mut layer);
        assert_eq!(layer.pixel(25, 25), [128, 0, 0, 255]);
        // where the layer was clear, the colour as it is
        StrokePaint::new(&layer, &multiply, red(), 1).paint(&[dab(2.0, 2.0, 1.5)], &mut layer);
        assert_eq!(layer.pixel(2, 2), [255, 0, 0, 255]);
    }

    #[test]
    fn opacity_dynamics_cap_each_pixel_by_its_strongest_dab() {
        let mut s = pen(100.0, AntiAliasing::None);
        s.ink.opacity_effector = Effector::pressure(0.0);
        let mut layer = Raster::new(100, 40);
        let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
        p.paint(
            &[Dab { opacity: 0.25, ..dab(20.0, 20.0, 6.0) }, Dab { opacity: 0.75, ..dab(70.0, 20.0, 6.0) }],
            &mut layer,
        );
        assert_eq!(layer.pixel(20, 20)[3], 64);
        assert_eq!(layer.pixel(70, 20)[3], 191);
    }

    #[test]
    fn a_strong_dabs_faint_rim_lifts_the_opacity_only_as_far_as_it_paints() {
        let mut s = pen(100.0, AntiAliasing::None);
        s.ink.opacity_effector = Effector::pressure(0.0);
        let mut layer = Raster::new(100, 40);
        let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
        // a light dab laid whole, then a tenth of a strong one over it: a tenth of the way from the
        // one's opacity to the other's, not the strong one's at once
        p.paint(&[Dab { opacity: 0.25, ..dab(20.0, 20.0, 6.0) }], &mut layer);
        p.paint(&[Dab { flow: 0.1, ..dab(20.0, 20.0, 6.0) }], &mut layer);
        assert!((i32::from(layer.pixel(20, 20)[3]) - 83).abs() <= 1, "{:?}", layer.pixel(20, 20));
        // and a light one over a strong one takes nothing away
        p.paint(&[dab(70.0, 20.0, 6.0), Dab { opacity: 0.25, ..dab(70.0, 20.0, 6.0) }], &mut layer);
        assert_eq!(layer.pixel(70, 20)[3], 255);
    }

    #[test]
    fn a_paper_over_the_whole_stroke_shows_in_a_brush_that_mixes_colours() {
        let drawn = |paper_on: bool| {
            let mut s = pen(100.0, AntiAliasing::None);
            s.ink.mixing = ColourMixing::Blend;
            s.texture.paper = paper_on.then_some(paper::CANVAS);
            s.texture.mode = TextureMode::Multiply;
            let mut layer = Raster::new(80, 80);
            let one = Dab { texture_density: 1.0, paint_amount: 1.0, paint_density: 1.0, ..dab(40.0, 40.0, 30.0) };
            StrokePaint::new(&layer, &s, red(), 1).paint(&[one], &mut layer);
            (20..60).map(|x| layer.pixel(x, 40)[3]).collect::<Vec<u8>>()
        };
        let spread = |v: &[u8]| v.iter().max().unwrap() - v.iter().min().unwrap();
        let (plain, papered) = (drawn(false), drawn(true));
        assert!(spread(&plain) <= 1, "{plain:?}");
        assert!(spread(&papered) > 20, "{papered:?}");
    }

    #[test]
    fn darken_tips_keep_the_strongest_dab() {
        let mut s = pen(100.0, AntiAliasing::None);
        s.stroke.darken_tips = true;
        let mut layer = Raster::new(60, 60);
        let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
        p.paint(&[Dab { flow: 0.4, ..dab(30.0, 30.0, 8.0) }, Dab { flow: 0.4, ..dab(31.0, 30.0, 8.0) }], &mut layer);
        assert_eq!(layer.pixel(30, 30)[3], 102);
    }

    #[test]
    fn varying_colours_mix_in_the_stroke() {
        let mut s = pen(100.0, AntiAliasing::None);
        s.jitter.per_dab = true;
        let mut layer = Raster::new(60, 30);
        let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
        let blue = Rgba::from_rgb_hex(0x0000FF);
        p.paint(
            &[Dab { colour: red(), ..dab(15.0, 15.0, 6.0) }, Dab { colour: blue, ..dab(45.0, 15.0, 6.0) }],
            &mut layer,
        );
        assert_eq!(layer.pixel(15, 15), [255, 0, 0, 255]);
        assert_eq!(layer.pixel(45, 15), [0, 0, 255, 255]);
    }

    #[test]
    fn a_strokes_tiles_are_laid_as_one_at_a_time_did() {
        // a wide stroke over many tiles of a layer with paint on it: plain, on paper, with a
        // live watercolour edge
        let mut layer = Raster::new(700, 450);
        for k in 0..400u32 {
            layer.set_pixel(k * 7 % 700, k * 13 % 450, [40, 90, 10, 200]);
        }
        let dabs: Vec<Dab> =
            (0..60).map(|k| dab(40.0 + k as f32 * 10.0, 220.0 + (k as f32 * 0.3).sin() * 90.0, 70.0)).collect();
        let mut papered = pen(80.0, AntiAliasing::None);
        papered.texture =
            Texture { paper: Some(paper::ROUGH), density: 70.0, mode: TextureMode::Subtract, ..Texture::none() };
        let mut edged = pen(90.0, AntiAliasing::None);
        edged.water_edge.on = true;
        edged.water_edge.width = Length::px(4.0);
        for (s, live) in [(pen(60.0, AntiAliasing::None), false), (papered, false), (edged, true)] {
            let mut p = StrokePaint::new(&layer, &s, red(), 3);
            let mut target = layer.clone();
            let region = grow(p.add(&dabs, &target), if live { p.edge_margin() } else { 0 }).intersect(layer.bounds());
            // one tile at a time, in place
            let mut alone = target.clone();
            let rim = live.then(|| p.rim(region));
            let mut laid = 0;
            for (tx, ty) in layer.tiles_in(region) {
                let near = if live { p.any_paint_near(tx, ty) } else { p.alpha.tile(tx, ty).is_some() };
                if !near {
                    alone.set_tile(tx, ty, layer.tile(tx, ty).cloned());
                } else if let Some(t) = alone.tile_mut(tx, ty) {
                    p.composite_tile(&mut t.px, tx, ty, region, rim.as_deref());
                    laid += 1;
                }
            }
            assert!(laid >= 20, "{laid}");
            assert_eq!(p.flush(&mut target), region);
            let (cols, rows) = layer.grid();
            for (tx, ty) in (0..rows).flat_map(|ty| (0..cols).map(move |tx| (tx, ty))) {
                assert_eq!(target.tile(tx, ty).map(|t| &t.px), alone.tile(tx, ty).map(|t| &t.px), "{tx} {ty}");
            }
        }
    }

    /// A buffer's numbers as bits, tile by tile (none where nothing was painted).
    fn plane_bits(p: Option<&Plane>) -> Option<Vec<Option<Vec<u32>>>> {
        p.map(|p| p.tiles.iter().map(|t| t.as_ref().map(|t| t.iter().map(|v| v.to_bits()).collect())).collect())
    }

    fn buffers_bits(p: &StrokePaint) -> [Option<Vec<Option<Vec<u32>>>>; 6] {
        let main = [Some(&p.alpha), p.colours.as_ref(), p.cap.as_ref(), p.texture_density.as_ref()].map(plane_bits);
        let [a, b, c, d] = main;
        [a, b, c, d, plane_bits(p.dual.as_ref()), plane_bits(p.dual_colours.as_ref())]
    }

    #[test]
    fn bytes_are_rounded_as_round_did() {
        let old = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        // every byte comes back from its 0 to 1 number unchanged (what lets a pixel with no
        // paint keep its bytes)
        for b in 0..=255u8 {
            assert_eq!(old(f32::from(b) / 255.0), b, "{b}");
            assert_eq!(to_byte(f32::from(b) / 255.0), b, "{b}");
        }
        // numbers across the whole range of bits, and every number near each halfway point
        let mut checked = 0u64;
        let mut check = |v: f32| {
            assert_eq!(to_byte(v), old(v), "{v} ({:#x})", v.to_bits());
            checked += 1;
        };
        for bits in (0..=u32::MAX).step_by(251) {
            check(f32::from_bits(bits));
        }
        for k in 0..=256u32 {
            let mid = (k as f32 + 0.5) / 255.0;
            for d in 0..=4096u32 {
                check(f32::from_bits(mid.to_bits() + d));
                check(f32::from_bits(mid.to_bits().saturating_sub(d)));
            }
        }
        for v in [f32::NAN, -f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.0, 0.0, 1.0, 254.5 / 255.0, -0.001, 1.2] {
            check(v);
        }
        assert!(checked > 17_000_000, "{checked}");
    }

    /// A stroke's paint over `layer` in settings `s`, its tiles laid tile at a time and pixel by
    /// pixel from the same (scrambled) pixels: the bytes of every tile, both ways.
    fn composited_both_ways(layer: &Raster, p: &StrokePaint, region: IRect, live: bool) -> usize {
        let rim = live.then(|| p.rim(region));
        let mut laid = 0;
        for (tx, ty) in layer.tiles_in(region) {
            let start: Vec<u8> = (0..TILE_BYTES).map(|i| (i * 31 % 251) as u8).collect();
            let (mut fast, mut slow) = (start.clone(), start);
            p.composite_tile(&mut fast, tx, ty, region, rim.as_deref());
            p.composite_tile_pixel_by_pixel(&mut slow, tx, ty, region, rim.as_deref());
            assert!(fast == slow, "tile {tx} {ty}");
            laid += 1;
        }
        laid
    }

    #[test]
    fn a_tile_is_composited_as_pixel_by_pixel_did() {
        // paint on the left part only (so some tiles have no picture before the stroke)
        let mut layer = Raster::new(700, 450);
        for k in 0..3000u32 {
            layer.set_pixel(k * 7 % 330, k * 13 % 450, [40, 90, 10, 200]);
        }
        let dabs: Vec<Dab> = (0..50)
            .map(|k| {
                let f = k as f32;
                Dab {
                    colour: Rgba::from_rgb_hex(0x203040 + k * 0x050311),
                    opacity: 0.3 + (f * 0.37).sin().abs() * 0.7,
                    texture_density: (f * 0.53).sin().abs(),
                    dual: k % 2 == 0,
                    ..dab(40.0 + f * 12.0, 220.0 + (f * 0.3).sin() * 90.0, [8.0, 30.0, 70.0][k as usize % 3])
                }
            })
            .collect();
        let paper = |mode| Texture { paper: Some(paper::ROUGH), density: 70.0, mode, ..Texture::none() };
        let with = |f: &dyn Fn(&mut BrushSettings)| {
            let mut s = pen(80.0, AntiAliasing::Weak);
            f(&mut s);
            s
        };
        let settings = [
            ("plain", with(&|_| {})),
            ("paper", with(&|s| s.texture = paper(TextureMode::Subtract))),
            ("paper burn", with(&|s| s.texture = paper(TextureMode::ColorBurn))),
            ("paper height", with(&|s| s.texture = paper(TextureMode::Height))),
            ("edge", {
                with(&|s| {
                    s.water_edge.on = true;
                    s.water_edge.width = Length::px(4.0);
                })
            }),
            ("dual", with(&|s| s.dual.on = true)),
            ("dual darken", {
                with(&|s| {
                    s.dual.on = true;
                    s.dual.mode = DualMode::Darken;
                })
            }),
            ("dual multiply", {
                with(&|s| {
                    s.dual.on = true;
                    s.dual.mode = DualMode::Multiply;
                    s.texture = paper(TextureMode::Normal);
                })
            }),
            ("dual colours", {
                with(&|s| {
                    s.dual.on = true;
                    s.dual.apply_rgb = true;
                    s.dual.mode = DualMode::LinearBurn;
                    s.dual.tip.pictures = vec![two_tones()];
                })
            }),
            ("dual colours beside", {
                with(&|s| {
                    s.dual.on = true;
                    s.dual.apply_rgb = true;
                    s.dual.mode = DualMode::Normal;
                    s.jitter.per_dab = true;
                })
            }),
            ("colours", with(&|s| s.jitter.per_dab = true)),
            ("cap", {
                with(&|s| {
                    s.ink.opacity_effector =
                        Effector { available: 0xF0, on: crate::dynamics::PRESSURE, ..Effector::off() }
                })
            }),
            ("dissolve", with(&|s| s.ink.blend = BlendMode::Dissolve)),
            ("erase", with(&|s| s.ink.blend = BlendMode::Erase)),
            ("lock alpha", with(&|_| {})),
            ("selection", with(&|_| {})),
            ("whole", with(&|_| {})),
            ("cap each pixel", with(&|s| s.ink.blend = BlendMode::Multiply)),
        ];
        let cover: Vec<u8> = (0..700 * 450u32).map(|i| ((i % 700) * 255 / 700) as u8).collect();
        let selection = Selection::from_cover(700, 450, cover).unwrap_or_else(|| panic!("a selection"));
        for (name, s) in &settings {
            let mut p = StrokePaint::new(&layer, s, red(), 3);
            match *name {
                "lock alpha" => p.lock_alpha(true),
                "selection" => p.select(Some(selection.clone())),
                "whole" => p.whole_pixels(true),
                "cap each pixel" => p.cap_each_pixel(),
                _ => {}
            }
            let live = s.water_edge.on;
            let touched = p.add(&dabs, &layer);
            let region = grow(touched, if live { p.edge_margin() } else { 0 }).intersect(layer.bounds());
            assert!(composited_both_ways(&layer, &p, region, live) >= 20, "{name}");
        }
    }

    /// How many times faster a 500 px pen's tiles are laid tile at a time than pixel by pixel, at
    /// the least, both timed in one run, turn about (measured: 1.70 to 1.74 times, 121 tiles in 3.6
    /// to 3.7 ms against 6.2 to 6.4).
    const COMPOSITED_FASTER: f64 = 1.3;

    /// The 500 px pen's tiles laid both ways on one thread, timed (`--release --ignored --nocapture`).
    #[test]
    #[ignore]
    fn wide_tiles_composited_timed() {
        let mut layer = Raster::new(2894, 4093);
        for k in 0..20000u32 {
            layer.set_pixel(k * 7 % 2894, k * 13 % 4093, [40, 90, 10, 200]);
        }
        let s = pen(100.0, AntiAliasing::Middle);
        let dabs: Vec<Dab> = (0..3).map(|k| dab(600.0 + k as f32 * 70.0, 900.0 + k as f32 * 95.0, 250.0)).collect();
        let mut p = StrokePaint::new(&layer, &s, red(), 1);
        let region = p.add(&dabs, &layer);
        let tiles: Vec<(u32, u32)> = layer.tiles_in(region).collect();
        let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.0;
        let mut px: Vec<u8> = vec![0; TILE_BYTES];
        let (mut fast, mut slow) = (Vec::new(), Vec::new());
        for _ in 0..9 {
            let t = std::time::Instant::now();
            for &(tx, ty) in &tiles {
                p.composite_tile(&mut px, tx, ty, region, None);
            }
            fast.push(ms(t));
            let t = std::time::Instant::now();
            for &(tx, ty) in &tiles {
                p.composite_tile_pixel_by_pixel(&mut px, tx, ty, region, None);
            }
            slow.push(ms(t));
        }
        std::hint::black_box(&px);
        let median = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        let (fast, slow) = (median(&mut fast), median(&mut slow));
        eprintln!(
            "composited {} tiles of {}x{}: tile at a time {fast:.2} ms, pixel by pixel {slow:.2} ms, {:.2} times as fast",
            tiles.len(),
            region.width(),
            region.height(),
            slow / fast
        );
        assert!(slow / fast >= COMPOSITED_FASTER, "too slow: {fast:.2} ms against {slow:.2} ms");
    }

    /// A frame as it was laid before `flush_with_tail`: last frame's tail worked out again, then
    /// this frame's tail laid from a copy.
    fn frame_one_after_the_other(p: &mut StrokePaint, shown: IRect, tail: &[Dab], target: &mut Raster) -> IRect {
        p.refresh(shown);
        p.flush(target);
        if tail.is_empty() { IRect::EMPTY } else { p.clone().paint(tail, target) }
    }

    /// A pen's frames: each a few dabs kept and a tail of the next few shown.
    fn frames(n: usize, radius: f32, step: f32) -> Vec<(Vec<Dab>, Vec<Dab>)> {
        let at = |k: usize| {
            let f = k as f32;
            Dab {
                opacity: 0.4 + (f * 0.3).sin().abs() * 0.6,
                ..dab(60.0 + f * step, 200.0 + (f * 0.2).sin() * 80.0, radius)
            }
        };
        (0..n)
            .map(|k| ((k * 3..k * 3 + 3).map(at).collect(), (k * 3 + 3..k * 3 + 3 + k % 3).map(at).collect()))
            .collect()
    }

    #[test]
    fn a_frames_tail_is_laid_as_one_after_the_other_did() {
        let mut layer = Raster::new(800, 450);
        for k in 0..3000u32 {
            layer.set_pixel(k * 7 % 800, k * 13 % 450, [40, 90, 10, 200]);
        }
        let mut edged = pen(90.0, AntiAliasing::None);
        edged.water_edge.on = true;
        edged.water_edge.width = Length::px(4.0);
        let mut papered = pen(80.0, AntiAliasing::Weak);
        papered.texture =
            Texture { paper: Some(paper::ROUGH), density: 70.0, mode: TextureMode::Subtract, ..Texture::none() };
        papered.dual.on = true;
        let mut smear = pen(70.0, AntiAliasing::Weak);
        smear.ink.mixing = ColourMixing::Smear;
        let mut varied = pen(100.0, AntiAliasing::Strong);
        varied.jitter.per_dab = true;
        for (n, s) in [pen(60.0, AntiAliasing::None), edged, papered, smear, varied].iter().enumerate() {
            for radius in [6.0, 40.0] {
                let mut new = StrokePaint::new(&layer, s, red(), 3);
                let mut old = new.clone();
                let (mut new_px, mut old_px) = (layer.clone(), layer.clone());
                let (mut new_tail, mut old_tail) = (IRect::EMPTY, IRect::EMPTY);
                for (k, (kept, tail)) in frames(40, radius, radius * 0.3).iter().enumerate() {
                    new.add(kept, &new_px);
                    old.add(kept, &old_px);
                    new_tail = new.flush_with_tail(new_tail, tail, &mut new_px);
                    old_tail = frame_one_after_the_other(&mut old, old_tail, tail, &mut old_px);
                    assert_eq!(new_tail, old_tail, "{n} {radius} {k}");
                    let (cols, rows) = layer.grid();
                    for (tx, ty) in (0..rows).flat_map(|ty| (0..cols).map(move |tx| (tx, ty))) {
                        let (a, b) = (new_px.tile(tx, ty).map(|t| &t.px), old_px.tile(tx, ty).map(|t| &t.px));
                        assert!(a == b, "{n} {radius} {k}: tile {tx} {ty}");
                    }
                }
                assert_eq!(new.touched(), old.touched(), "{n} {radius}");
            }
        }
    }

    /// How many times faster a 500 px pen's frames are laid with the tail's pixels worked out once
    /// than one after the other, at the least, both timed in one run, turn about (measured: 1.24 to
    /// 1.27 times, 0.71 to 0.73 ms a frame against 0.88 to 0.92).
    const TAIL_FASTER: f64 = 1.1;

    /// The 500 px pen's frames laid both ways, timed (`--release --ignored --nocapture`).
    #[test]
    #[ignore]
    fn wide_frames_with_tail_timed() {
        let layer = Raster::new(2894, 4093);
        let s = pen(100.0, AntiAliasing::Middle);
        let frames = frames(30, 250.0, 12.0);
        let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.0;
        let (mut once, mut twice) = (Vec::new(), Vec::new());
        for _ in 0..5 {
            let mut a = StrokePaint::new(&layer, &s, red(), 1);
            let mut b = a.clone();
            let (mut pa, mut pb) = (layer.clone(), layer.clone());
            let (mut ta, mut tb) = (IRect::EMPTY, IRect::EMPTY);
            for (kept, tail) in &frames {
                a.add(kept, &pa);
                let t = std::time::Instant::now();
                ta = a.flush_with_tail(ta, tail, &mut pa);
                once.push(ms(t));
                b.add(kept, &pb);
                let t = std::time::Instant::now();
                tb = frame_one_after_the_other(&mut b, tb, tail, &mut pb);
                twice.push(ms(t));
            }
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let (once, twice) = (mean(&once), mean(&twice));
        eprintln!(
            "frame with tail: worked out once {once:.2} ms, one after the other {twice:.2} ms, {:.2} times as fast",
            twice / once
        );
        assert!(twice / once >= TAIL_FASTER, "too slow: {once:.2} ms against {twice:.2} ms");
    }

    #[test]
    fn a_dab_is_stamped_tile_by_tile_as_pixel_by_pixel_did() {
        // a layer with paint on it (the smear picks it up), dabs from a few pixels to wider than
        // the threads' share (on all threads), some over the edge, in changing colours,
        // opacities and densities
        let mut layer = Raster::new(900, 700);
        for k in 0..3000u32 {
            layer.set_pixel(k * 7 % 900, k * 13 % 700, [40, 90, 10, 200]);
        }
        let toned = (0..64u16).find(|&id| tip_image(id).is_some_and(|p| p.has_tone()));
        let dabs: Vec<Dab> = (0..40)
            .map(|k| {
                let f = k as f32;
                let radius = [3.0, 20.0, 70.0, 230.0, 160.5][k % 5];
                Dab {
                    colour: Rgba::from_rgb_hex(0x203040 + k as u32 * 0x050311),
                    opacity: 0.3 + (f * 0.37).sin().abs() * 0.7,
                    flow: 0.2 + (f * 0.71).cos().abs() * 0.8,
                    texture_density: (f * 0.53).sin().abs(),
                    angle: f * 0.4,
                    thickness: if k % 3 == 0 { 0.6 } else { 1.0 },
                    dual: k % 4 == 1,
                    picture: if k % 7 == 3 { toned } else { None },
                    ribbon: (k % 9 == 5).then_some(Ribbon { u: 0.4, reach: 3.0 }),
                    ..dab(-60.0 + f * 27.0, 350.0 + (f * 0.6).sin() * 300.0, radius)
                }
            })
            .collect();
        assert!(dabs.iter().any(|d| {
            let r = (d.radius * 2.0) as i64;
            r * r >= DAB_SPREAD_PX
        }));
        let paper =
            Texture { paper: Some(paper::ROUGH), density: 70.0, mode: TextureMode::Subtract, ..Texture::none() };
        let plain = pen(60.0, AntiAliasing::Weak);
        let mut every = pen(80.0, AntiAliasing::Strong);
        every.stroke.darken_tips = true;
        every.jitter.per_dab = true;
        every.ink.opacity_effector = Effector { available: 0xF0, on: crate::dynamics::PRESSURE, ..Effector::off() };
        every.texture = paper.clone();
        every.dual.on = true;
        let mut per_dab = pen(90.0, AntiAliasing::None);
        per_dab.texture = Texture { per_dab: true, mode: TextureMode::Normal, ..paper.clone() };
        per_dab.dual.on = true;
        per_dab.dual.texture = paper;
        let mut smear = pen(70.0, AntiAliasing::Weak);
        smear.ink.mixing = ColourMixing::Smear;
        smear.tip.hardness = 40.0;
        if let Some(id) = toned {
            smear.tip.pictures = vec![id];
        }
        // the second brush's own tones laid too, its tips blended both ways
        let mut second = every.clone();
        second.dual.apply_rgb = true;
        second.dual.tip.pictures = vec![two_tones()];
        let mut darkest = second.clone();
        darkest.dual.stroke.darken_tips = true;
        // (each free, and held by slanting lines)
        let mut lines = Raster::new(900, 700);
        for (k, y) in (0..6u32).flat_map(|k| (0..700u32).map(move |y| (k, y))) {
            lines.set_pixel(k * 130 + y / 3, y, [0, 0, 0, 255]);
            lines.set_pixel(k * 130 + y / 3 + 1, y, [0, 0, 0, 255]);
        }
        let brushes = [plain, every, per_dab, smear, second, darkest];
        for ((n, s), held) in brushes.iter().enumerate().flat_map(|b| [(b, false), (b, true)]) {
            let mut tiles = StrokePaint::new(&layer, s, red(), 3);
            tiles.hold(held.then(|| fence(&lines)));
            let mut pixels = tiles.clone();
            let mut copies = None;
            for (k, d) in dabs.iter().enumerate() {
                assert_eq!(tiles.add_dab(d, &layer), pixels.add_dab_pixel_by_pixel(d, &layer), "{n} {k}");
                // a copy (the shown tail's) shares the tiles until they change
                if k == 17 {
                    copies = Some((tiles.clone(), pixels.clone()));
                }
            }
            assert_eq!(buffers_bits(&tiles), buffers_bits(&pixels), "{n}");
            let (tiles_copy, pixels_copy) = copies.unwrap_or_else(|| panic!("{n}"));
            assert_eq!(buffers_bits(&tiles_copy), buffers_bits(&pixels_copy), "{n}");
            assert_ne!(buffers_bits(&tiles_copy), buffers_bits(&tiles), "{n}");
        }
    }

    /// The lines of `lines`, holding a stroke's paint.
    fn fence(lines: &Raster) -> Arc<Fence> {
        use crate::subtool::AntiOverflow;
        Arc::new(Fence::new(Arc::new(lines.clone()), &AntiOverflow { on: true, ..AntiOverflow::off() }))
    }

    #[test]
    fn a_held_stroke_keeps_to_its_side_of_the_line_whatever_brush_lays_it() {
        let mut lines = Raster::new(200, 100);
        (0..100).flat_map(|y| [(100, y), (101, y)]).for_each(|(x, y)| lines.set_pixel(x, y, [0, 0, 0, 255]));
        let with = |f: &dyn Fn(&mut BrushSettings)| {
            let mut s = pen(100.0, AntiAliasing::Weak);
            f(&mut s);
            s
        };
        let brushes = [
            ("plain", with(&|_| {})),
            ("second brush", with(&|s| s.dual.on = true)),
            ("spray", with(&|_| {})),
            ("blend", with(&|s| s.ink.mixing = ColourMixing::Blend)),
            ("running colour", with(&|s| s.ink.mixing = ColourMixing::RunningColour)),
            ("smear", with(&|s| s.ink.mixing = ColourMixing::Smear)),
        ];
        // a stroke of three frames, left of the line, reaching over it; a spray's particles over it too
        let dabs = |name: &str| -> Vec<Dab> {
            (0..18)
                .map(|k| {
                    let y = 20.0 + k as f32 * 3.0;
                    let own = Dab { paint_amount: 1.0, paint_density: 1.0, ..dab(86.0, y, 20.0) };
                    match name {
                        "second brush" => Dab { dual: k % 2 == 1, ..own },
                        "spray" => Dab {
                            x: 86.0 + (k % 6) as f32 * 7.0,
                            radius: 6.0,
                            spray: Some(SprayDisc { x: 86.0, y: 20.0 + (k / 6) as f32 * 18.0, radius: 30.0 }),
                            ..own
                        },
                        _ => own,
                    }
                })
                .collect()
        };
        let most = |r: &Raster| (0..200 * 100u32).filter(|i| r.pixel(i % 200, i / 200)[3] > 0).map(|i| i % 200).max();
        for (name, s) in &brushes {
            let dabs = dabs(name);
            let lay = |fence: Option<Arc<Fence>>| {
                let mut layer = Raster::new(200, 100);
                let mut p = StrokePaint::new(&layer, s, red(), 3);
                p.hold(fence);
                let mut shown = IRect::EMPTY;
                for frame in dabs.chunks(6) {
                    let (kept, tail) = frame.split_at(4);
                    p.add(kept, &layer);
                    shown = p.flush_with_tail(shown, tail, &mut layer);
                    // (the tail as shown keeps to it too)
                    assert!(p.fence().is_none() || most(&layer).is_none_or(|x| x < 100), "{name}: {:?}", most(&layer));
                    p.refresh(shown);
                    p.add(tail, &layer);
                }
                p.finish(&mut layer);
                // laid again from the start, the same
                let mut again = Raster::new(200, 100);
                let mut q = StrokePaint::new(&again, s, red(), 3);
                q.hold(p.fence().cloned());
                q.redo(&dabs, &mut again);
                q.finish(&mut again);
                if s.ink.mixing != ColourMixing::Smear {
                    assert!(again.read_rect(again.bounds()) == layer.read_rect(layer.bounds()), "{name}");
                }
                most(&layer)
            };
            assert_eq!(lay(Some(fence(&lines))), Some(99), "{name}");
            assert!(lay(None) > Some(104), "{name}");
        }
    }

    /// How many times faster a 500 px pen's dabs are stamped tile by tile (on all threads) than
    /// pixel by pixel, at the least. Both are timed in one run, turn about, so a busy PC slows
    /// both alike (measured: 4.9 to 5.3 times on a quiet PC, 4.3 to 4.5 on one five times slower;
    /// the pixel by pixel way against itself gives 1).
    const STAMPED_FASTER: f64 = 2.5;

    /// The 500 px pen's dabs stamped both ways, timed (`--release --ignored --nocapture`).
    #[test]
    #[ignore]
    fn wide_dabs_stamped_timed() {
        let layer = Raster::new(2894, 4093);
        let s = pen(100.0, AntiAliasing::Middle);
        let dabs: Vec<Dab> = (0..24).map(|k| dab(600.0 + k as f32 * 70.0, 900.0 + k as f32 * 95.0, 250.0)).collect();
        let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.0;
        let (mut tiles, mut pixels) = (Vec::new(), Vec::new());
        for round in 0..9 {
            let mut a = StrokePaint::new(&layer, &s, red(), 1);
            let mut b = a.clone();
            let t = std::time::Instant::now();
            for d in &dabs {
                a.add_dab(d, &layer);
            }
            tiles.push(ms(t));
            let t = std::time::Instant::now();
            for d in &dabs {
                b.add_dab_pixel_by_pixel(d, &layer);
            }
            pixels.push(ms(t));
            if round == 0 {
                assert_eq!(buffers_bits(&a), buffers_bits(&b));
            }
        }
        let median = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v.get(v.len() / 2).copied().unwrap_or(0.0)
        };
        let (tiles, pixels) = (median(&mut tiles), median(&mut pixels));
        let faster = pixels / tiles.max(1e-6);
        println!(
            "24 dabs of 500 px stamped in {tiles:.2} ms tile by tile, {pixels:.2} ms pixel by pixel: {faster:.2} times faster"
        );
        assert!(faster >= STAMPED_FASTER, "stamped only {faster:.2} times faster (at least {STAMPED_FASTER})");
    }

    #[test]
    fn a_paper_texture_breaks_up_the_paint() {
        let mut s = pen(100.0, AntiAliasing::None);
        s.texture =
            Texture { paper: Some(paper::ROUGH), density: 100.0, mode: TextureMode::Subtract, ..Texture::none() };
        let mut layer = Raster::new(100, 100);
        StrokePaint::new(&layer, &s, Rgba::BLACK, 1).paint(&[dab(50.0, 50.0, 40.0)], &mut layer);
        let alphas: Vec<u8> = (20..80).map(|x| layer.pixel(x, 50)[3]).collect();
        assert!(alphas.iter().any(|&a| a < 200) && alphas.iter().any(|&a| a > 200), "{alphas:?}");
        // per dab: overlapping dabs build the texture up
        s.texture.per_dab = true;
        s.texture.mode = TextureMode::Normal;
        let d = Dab { texture_density: 1.0, ..dab(50.0, 50.0, 30.0) };
        let mut once = Raster::new(100, 100);
        StrokePaint::new(&once, &s, Rgba::BLACK, 1).paint(&[d], &mut once);
        let mut twice = Raster::new(100, 100);
        StrokePaint::new(&twice, &s, Rgba::BLACK, 1).paint(&[d, d], &mut twice);
        let sum = |r: &Raster| (30..70).map(|x| u32::from(r.pixel(x, 50)[3])).sum::<u32>();
        assert!(sum(&twice) > sum(&once));
    }

    #[test]
    fn the_second_brush_masks_the_stroke() {
        let mut s = pen(100.0, AntiAliasing::None);
        s.dual.on = true;
        s.dual.mode = DualMode::Multiply;
        s.dual.anti_aliasing = AntiAliasing::None;
        let mut layer = Raster::new(100, 40);
        let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
        // main dabs all along, the second brush only over the left half
        let mut dabs: Vec<Dab> = (0..9).map(|i| dab(10.0 + i as f32 * 10.0, 20.0, 8.0)).collect();
        dabs.extend((0..4).map(|i| Dab { dual: true, ..dab(10.0 + i as f32 * 10.0, 20.0, 8.0) }));
        p.paint(&dabs, &mut layer);
        assert_eq!(layer.pixel(20, 20)[3], 255);
        assert_eq!(layer.pixel(80, 20)[3], 0);
    }

    #[test]
    fn in_normal_mode_the_second_brush_lays_its_own_shape_over_the_main_one() {
        let mut s = pen(100.0, AntiAliasing::None);
        s.dual.on = true;
        s.dual.mode = DualMode::Normal;
        s.dual.anti_aliasing = AntiAliasing::None;
        let mut layer = Raster::new(100, 40);
        let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
        p.paint(&[dab(20.0, 20.0, 8.0), Dab { dual: true, ..dab(70.0, 20.0, 8.0) }], &mut layer);
        // (measured: the two-tip eraser erases its second tip's width) the main stroke whole, the
        // second brush's dab too, nothing between them
        assert_eq!(layer.pixel(20, 20)[3], 255);
        assert_eq!(layer.pixel(70, 20)[3], 255);
        assert_eq!(layer.pixel(45, 20)[3], 0);
    }

    /// A square tip picture of its own, dark on its left half and light on its right.
    fn two_tones() -> u16 {
        let px: Vec<u8> = (0..64 * 64).flat_map(|i| if i % 64 < 32 { [0, 0, 0, 255] } else { [255; 4] }).collect();
        crate::materials::add_tip_picture(crate::materials::TipPicture::from_rgba(64, 64, &px), "Two halves").unwrap()
    }

    /// A square tip picture of its own, light throughout.
    fn light_tip() -> u16 {
        crate::materials::add_tip_picture(crate::materials::TipPicture::from_rgba(64, 64, &[255; 64 * 64 * 4]), "Light")
            .unwrap()
    }

    #[test]
    fn a_second_brush_that_applies_its_colours_lays_them_on_the_main_one() {
        // a light square tip under a smaller dark round one: the line in the main colour inside an outline
        // in the sub colour
        let mut s = pen(100.0, AntiAliasing::None);
        s.tip.pictures = vec![light_tip()];
        s.dual.on = true;
        s.dual.mode = DualMode::Normal;
        s.dual.anti_aliasing = AntiAliasing::None;
        let (main, sub) = (Rgba::from_rgb_hex(0x2040C0), Rgba::from_rgb_hex(0xF0E010));
        let square = Dab { picture: s.tip.pictures.first().copied(), sub, colour: main, ..dab(50.0, 50.0, 20.0) };
        let round = Dab { dual: true, picture: None, ..square };
        let laid = |s: &BrushSettings, dabs: &[Dab]| {
            let mut layer = Raster::new(100, 100);
            StrokePaint::new(&layer, s, main, 1).paint(dabs, &mut layer);
            layer
        };
        let small = Dab { radius: 10.0, ..round };
        let masked = laid(&s, &[square, small]);
        assert_eq!(masked.pixel(50, 50), [0xF0, 0xE0, 0x10, 255]);
        s.dual.apply_rgb = true;
        let lined = laid(&s, &[square, small]);
        assert_eq!((lined.pixel(50, 50), lined.pixel(34, 50)), ([0x20, 0x40, 0xC0, 255], [0xF0, 0xE0, 0x10, 255]));
        // the second brush's own two tones beside the main stroke
        s.dual.tip.pictures = vec![two_tones()];
        let halves = Dab { picture: s.dual.tip.pictures.first().copied(), x: 80.0, radius: 8.0, ..round };
        let beside = laid(&s, &[square, halves]);
        assert_eq!((beside.pixel(76, 50), beside.pixel(84, 50)), ([0x20, 0x40, 0xC0, 255], [0xF0, 0xE0, 0x10, 255]));
    }

    #[test]
    fn a_second_brush_that_applies_its_colours_shades_the_stroke_where_the_two_overlap() {
        let grey = Rgba::from_rgb_hex(0x808080);
        // the second brush over the main one's left part and past it (first, as a brush that mixes colours
        // takes it into its next dab)
        let dabs = [Dab { dual: true, ..dab(35.0, 50.0, 18.0) }, dab(50.0, 50.0, 20.0)];
        let dabs = dabs.map(|d| Dab { colour: grey, paint_amount: 1.0, paint_density: 1.0, ..d });
        let laid = |f: &dyn Fn(&mut BrushSettings)| {
            let mut s = pen(100.0, AntiAliasing::None);
            s.dual.on = true;
            s.dual.apply_rgb = true;
            s.dual.anti_aliasing = AntiAliasing::None;
            f(&mut s);
            let mut layer = Raster::new(100, 100);
            if s.ink.blend == BlendMode::Erase {
                (0..100 * 100u32).for_each(|i| layer.set_pixel(i % 100, i / 100, [255; 4]));
            }
            StrokePaint::new(&layer, &s, grey, 1).paint(&dabs, &mut layer);
            // where both are, the main alone, the second alone
            [layer.pixel(40, 50), layer.pixel(60, 50), layer.pixel(22, 50)]
        };
        let shades = [
            (DualMode::Multiply, 64),
            (DualMode::AddGlow, 255),
            (DualMode::Subtract, 0),
            (DualMode::Darken, 128),
            (DualMode::Screen, 192),
            (DualMode::LinearBurn, 1),
        ];
        for mixing in [ColourMixing::None, ColourMixing::Blend] {
            for (mode, both) in shades {
                let [over, alone, past] = laid(&|s| {
                    s.dual.mode = mode;
                    s.ink.mixing = mixing;
                });
                assert!(over[0].abs_diff(both) <= 1 && over[3] == 255, "{mixing:?} {mode:?} {over:?}");
                assert_eq!((alone, past), ([128, 128, 128, 255], [0; 4]), "{mixing:?} {mode:?}");
            }
        }
        // the height mode, and an eraser, take it as a mask as they do with the setting off
        for f in [
            &(|s: &mut BrushSettings| s.dual.mode = DualMode::LinearHeight) as &dyn Fn(&mut BrushSettings),
            &|s: &mut BrushSettings| s.ink.blend = BlendMode::Erase,
        ] {
            let off = laid(&|s| {
                f(s);
                s.dual.apply_rgb = false;
            });
            assert_eq!(laid(f), off);
        }
    }

    #[test]
    fn a_weak_paper_shows_the_stroke_as_on_white_paper() {
        // a soft tip with a paper at its weakest: in normal mode 1.5 times the untextured density
        // (measured at hardness 1, 50, 80, 95 and 100); in subtract mode as it is (measured)
        let draw = |hardness: f32, paper: Option<TextureMode>| {
            let mut s = pen(100.0, AntiAliasing::Strong);
            s.tip.hardness = hardness;
            if let Some(mode) = paper {
                s.texture = Texture { paper: Some(paper::ROUGH), density: 0.0, mode, ..Texture::none() };
            }
            let mut layer = Raster::new(100, 100);
            let d = Dab { texture_density: 0.0, ..dab(50.0, 50.0, 40.0) };
            StrokePaint::new(&layer, &s, Rgba::BLACK, 1).paint(&[d], &mut layer);
            layer
        };
        for (hardness, xs) in [(50.0, vec![70u32, 75, 80, 85]), (100.0, vec![89])] {
            let (plain, normal, subtract) = (
                draw(hardness, None),
                draw(hardness, Some(TextureMode::Normal)),
                draw(hardness, Some(TextureMode::Subtract)),
            );
            for x in xs {
                let a = f32::from(plain.pixel(x, 50)[3]);
                let b = f32::from(normal.pixel(x, 50)[3]);
                assert!((b - (a * 1.5).min(255.0)).abs() <= 1.5, "{hardness} {x}: {a} {b}");
                assert_eq!(subtract.pixel(x, 50), plain.pixel(x, 50), "{hardness} {x}");
            }
        }
    }

    #[test]
    fn locked_transparency_keeps_each_pixels_opacity_but_erasing_erases() {
        let s = pen(100.0, AntiAliasing::None);
        let mut layer = Raster::new(100, 40);
        // half of the layer painted half see-through red
        for y in 0..40 {
            for x in 0..50 {
                layer.set_pixel(x, y, [128, 0, 0, 128]);
            }
        }
        let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
        p.lock_alpha(true);
        p.paint(&[dab(30.0, 20.0, 8.0), dab(70.0, 20.0, 8.0)], &mut layer);
        // black where there was paint, at its opacity; nothing where the layer was clear
        assert_eq!(layer.pixel(30, 20), [0, 0, 0, 128]);
        assert_eq!(layer.pixel(70, 20), [0, 0, 0, 0]);
        // an eraser still erases (measured)
        let mut eraser = pen(100.0, AntiAliasing::None);
        eraser.ink.blend = crate::subtool::BlendMode::Erase;
        let mut p = StrokePaint::new(&layer, &eraser, Rgba::BLACK, 1);
        p.lock_alpha(true);
        p.paint(&[dab(30.0, 20.0, 8.0)], &mut layer);
        assert_eq!(layer.pixel(30, 20), [0, 0, 0, 0]);
        assert_eq!(layer.pixel(10, 20), [128, 0, 0, 128]);
    }

    #[test]
    fn the_watercolour_edge_lays_a_band_of_its_width() {
        // measured: at 40 % the rim is a band of exactly the edge's width laid whole, darker
        let mut s = pen(50.0, AntiAliasing::None);
        s.ink.opacity = 40.0;
        s.water_edge.on = true;
        s.water_edge.width = Length::px(4.0);
        s.water_edge.opacity = 100.0;
        s.water_edge.darkness = 100.0;
        let grey = Rgba::from_rgb_hex(0x808080);
        let mut layer = Raster::new(100, 100);
        StrokePaint::new(&layer, &s, grey, 1).paint(&[dab(50.0, 50.0, 30.0)], &mut layer);
        let (rim, inner, middle) = (layer.pixel(78, 50), layer.pixel(73, 50), layer.pixel(50, 50));
        assert!(rim[3] >= 250, "{rim:?}");
        assert!(
            (i32::from(middle[3]) - 102).abs() <= 2 && (i32::from(inner[3]) - 102).abs() <= 2,
            "{inner:?} {middle:?}"
        );
        // darker in the rim: its colour (straight) under the grey
        assert!(f32::from(rim[0]) / f32::from(rim[3]) < 0.45, "{rim:?}");
        // the rim's darkening has a grain: two places alike but for it differ, by under 6 %
        let other = layer.pixel(50, 78);
        let dark = |p: [u8; 4]| 1.0 - f32::from(p[0]) / f32::from(p[3]) / (128.0 / 255.0);
        let (d1, d2) = (dark(rim), dark(other));
        assert!(rim != other && (d1 / d2 - 1.0).abs() < 0.06, "{rim:?} {other:?}");
        // a weak edge darkens a little and lays the rim whole at opacity 5
        s.water_edge.opacity = 5.0;
        s.water_edge.darkness = 50.0;
        let mut layer = Raster::new(100, 100);
        StrokePaint::new(&layer, &s, grey, 1).paint(&[dab(50.0, 50.0, 30.0)], &mut layer);
        let rim = layer.pixel(79, 50);
        let straight = f32::from(rim[0]) / f32::from(rim[3]);
        assert!(rim[3] >= 250 && straight > 0.4 && straight < 0.5, "{rim:?}");
        // after the stroke: nothing until it ends
        s.water_edge.after_stroke = true;
        let mut layer = Raster::new(100, 100);
        let mut p = StrokePaint::new(&layer, &s, grey, 1);
        p.paint(&[dab(50.0, 50.0, 30.0)], &mut layer);
        let before = layer.pixel(78, 50);
        assert!(!p.finish(&mut layer).is_empty());
        assert!(layer.pixel(78, 50)[3] > before[3]);
    }

    /// A brush that mixes colours, its watercolour edge 4 px wide.
    fn mixing_edged() -> BrushSettings {
        let mut s = pen(100.0, AntiAliasing::None);
        s.ink.mixing = ColourMixing::Blend;
        s.ink.paint_density = 100.0;
        s.water_edge.on = true;
        s.water_edge.width = Length::px(4.0);
        s.water_edge.opacity = 100.0;
        s.water_edge.darkness = 100.0;
        s
    }

    #[test]
    fn a_brush_that_mixes_colours_has_the_watercolour_edge_too() {
        let grey = Rgba::from_rgb_hex(0x808080);
        let whole = Dab { paint_amount: 1.0, paint_density: 1.0, colour: grey, ..dab(50.0, 50.0, 30.0) };
        let mut s = mixing_edged();
        let laid = |s: &BrushSettings, on: Option<[u8; 4]>, d: Dab| {
            let mut layer = Raster::new(100, 100);
            if let Some(c) = on {
                (0..100 * 100u32).for_each(|i| layer.set_pixel(i % 100, i / 100, c));
            }
            StrokePaint::new(&layer, s, grey, 1).paint(&[d], &mut layer);
            layer
        };
        let mut plain = s.clone();
        plain.water_edge.on = false;
        for on in [None, Some([255, 255, 255, 255])] {
            let (with, without) = (laid(&s, on, whole), laid(&plain, on, whole));
            // the band inside the outline darker, as wide as set; the middle and outside as they were
            assert!(with.pixel(78, 50)[0] + 60 < without.pixel(78, 50)[0], "{:?}", with.pixel(78, 50));
            assert_eq!(with.pixel(78, 50)[3], 255);
            for (x, y) in [(50, 50), (74, 50), (84, 50)] {
                assert_eq!(with.pixel(x, y), without.pixel(x, y), "{x} {y}");
            }
        }
        // one that only blends darkens the rim of what it blended, and colours no clear layer
        s.ink.paint_density = 0.0;
        s.ink.paint_amount = 0.0;
        let blends = Dab { paint_amount: 0.0, paint_density: 0.0, ..whole };
        assert!(laid(&s, None, blends).read_rect(IRect::new(0, 0, 100, 100)).iter().all(|b| *b == 0));
        let red = laid(&s, Some([200, 40, 40, 255]), blends);
        assert!(red.pixel(78, 50)[0] < 120 && red.pixel(78, 50)[3] == 255, "{:?}", red.pixel(78, 50));
        assert_eq!((red.pixel(50, 50), red.pixel(84, 50)), ([200, 40, 40, 255], [200, 40, 40, 255]));
        // after the stroke: nothing until it ends
        let mut s = mixing_edged();
        s.water_edge.after_stroke = true;
        let mut layer = Raster::new(100, 100);
        let mut p = StrokePaint::new(&layer, &s, grey, 1);
        p.paint(&[whole], &mut layer);
        let before = layer.pixel(78, 50);
        assert_eq!(before, laid(&plain, None, whole).pixel(78, 50));
        assert!(!p.finish(&mut layer).is_empty());
        assert!(layer.pixel(78, 50)[0] + 60 < before[0]);
    }

    #[test]
    fn a_watercolour_edge_laid_frame_by_frame_is_as_laid_at_once() {
        // blurred, on a brush that mixes colours (over paint, one with a paper too) and on a plain one
        let mut under = Raster::new(300, 200);
        for k in 0..3000u32 {
            under.set_pixel(k * 7 % 300, k * 13 % 200, [40, 90, 10, 200]);
        }
        let mut mixing = mixing_edged();
        mixing.water_edge.blur = Length::px(6.0);
        let mut papered = mixing.clone();
        papered.texture =
            Texture { paper: Some(paper::ROUGH), density: 70.0, mode: TextureMode::Subtract, ..Texture::none() };
        let mut plain = mixing.clone();
        plain.ink.mixing = ColourMixing::None;
        for (n, s) in [mixing, papered, plain].iter().enumerate() {
            let at = |k: usize| Dab {
                paint_amount: 0.7,
                paint_density: 0.8,
                ..dab(40.0 + k as f32 * 6.0, 100.0 + (k as f32 * 0.4).sin() * 40.0, 16.0)
            };
            let dabs: Vec<Dab> = (0..36).map(at).collect();
            let mut once = under.clone();
            let mut p = StrokePaint::new(&under, s, red(), 3);
            p.paint(&dabs, &mut once);
            p.finish(&mut once);
            let mut layer = under.clone();
            let mut p = StrokePaint::new(&under, s, red(), 3);
            let mut shown = IRect::EMPTY;
            for k in (0..36).step_by(4) {
                p.add(&dabs[k..k + 4], &layer);
                shown = p.flush_with_tail(shown, &dabs[k + 4..(k + 6).min(36)], &mut layer);
            }
            p.finish(&mut layer);
            // (the blur's sums start elsewhere: a step at the most)
            let (a, b) = (layer.read_rect(layer.bounds()), once.read_rect(once.bounds()));
            assert!(a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) <= 1), "{n}");
        }
    }

    #[test]
    fn the_watercolour_edge_grain_is_a_16_px_tile_within_5_percent() {
        let tile: Vec<f32> = (0..16).flat_map(|y| (0..16).map(move |x| edge_grain(x, y))).collect();
        assert!(tile.iter().all(|g| (0.95..=1.052).contains(g)));
        let mean = tile.iter().sum::<f32>() / 256.0;
        assert!((mean - 1.0).abs() < 0.01, "{mean}");
        let (lo, hi) = tile.iter().fold((2.0f32, 0.0f32), |(l, h), g| (l.min(*g), h.max(*g)));
        assert!(lo < 0.96 && hi > 1.04, "{lo} {hi}");
        for (x, y) in [(3, 7), (-5, 12), (100, -40)] {
            assert_eq!(edge_grain(x, y), edge_grain(x + 16, y));
            assert_eq!(edge_grain(x, y), edge_grain(x, y - 32));
        }
    }

    #[test]
    fn distances_to_the_outside_are_exact() {
        // a 9 x 9 block inside a 13 x 13 field: the middle is 5 from the nearest outside pixel
        let mut c = vec![0.0f32; 13 * 13];
        for y in 2..11 {
            for x in 2..11 {
                c[y * 13 + x] = 1.0;
            }
        }
        let d = distance_outside(&c, 13, 13);
        assert_eq!(d[6 * 13 + 6], 5.0);
        assert_eq!(d[2 * 13 + 6], 1.0);
        assert_eq!(d[0], 0.0);
        assert!((d[3 * 13 + 3] - 2.0).abs() < 1e-5);
    }

    #[test]
    fn blending_brushes_pick_up_and_carry_colour() {
        // a red half and a blue half
        let mut layer = Raster::new(120, 40);
        let flat = pen(100.0, AntiAliasing::None);
        StrokePaint::new(&layer, &flat, red(), 1).paint(&[dab(30.0, 20.0, 40.0)], &mut layer);
        StrokePaint::new(&layer, &flat, Rgba::from_rgb_hex(0x0000FF), 1).paint(&[dab(90.0, 20.0, 40.0)], &mut layer);
        // a blender (no paint of its own, colour stretch 80) dragged from red into blue
        let mut s = pen(100.0, AntiAliasing::None);
        s.ink.mixing = ColourMixing::Blend;
        s.ink.colour_stretch = 80.0;
        let corner = layer.pixel(0, 0);
        let mut p = StrokePaint::new(&layer, &s, Rgba::WHITE, 1);
        let dabs: Vec<Dab> = (0..20)
            .map(|i| Dab { paint_amount: 0.0, paint_density: 0.0, flow: 0.8, ..dab(40.0 + i as f32 * 2.0, 20.0, 5.0) })
            .collect();
        p.paint(&dabs, &mut layer);
        let pushed = layer.pixel(78, 20);
        assert!(pushed[0] > 40 && pushed[2] > 40, "red carried into the blue: {pushed:?}");
        // full paint and density: the brush's own colour, like a pen
        let mut q = StrokePaint::new(&layer, &s, Rgba::WHITE, 1);
        q.paint(
            &[Dab { paint_amount: 1.0, paint_density: 1.0, colour: Rgba::WHITE, ..dab(30.0, 20.0, 6.0) }],
            &mut layer,
        );
        assert_eq!(layer.pixel(30, 20), [255, 255, 255, 255]);
        // nothing changed away from the dabs
        assert_eq!(layer.pixel(0, 0), corner);
    }

    #[test]
    fn blending_on_a_clear_layer_builds_past_its_density() {
        // measured: a single dab lays its density times its flow (0.45 at density 60, flow 73); a line
        // builds to 0.91 as the paint picks up the stroke's own opacity; the colour stays the brush's
        let mut s = pen(100.0, AntiAliasing::None);
        s.ink.mixing = ColourMixing::Blend;
        s.ink.colour_stretch = 15.0;
        let one = |n: usize| {
            let mut layer = Raster::new(200, 60);
            let mut p = StrokePaint::new(&layer, &s, Rgba::WHITE, 1);
            let dabs: Vec<Dab> = (0..n)
                .map(|i| Dab {
                    paint_amount: 0.78,
                    paint_density: 0.6,
                    flow: 0.73,
                    colour: Rgba::WHITE,
                    ..dab(20.0 + i as f32 * 2.4, 30.0, 20.0)
                })
                .collect();
            p.paint(&dabs, &mut layer);
            p.finish(&mut layer);
            layer
        };
        let single = one(1).pixel(20, 30);
        assert!((f32::from(single[3]) / 255.0 - 0.438).abs() < 0.03, "{single:?}");
        let line = one(60).pixel(120, 30);
        let a = f32::from(line[3]) / 255.0;
        assert!(a > 0.8 && a < 0.97, "the line builds past its density: {a}");
        // white stays white (premultiplied: every channel at the opacity)
        assert!(line[0] == line[3] && line[1] == line[3], "{line:?}");
    }

    #[test]
    fn a_sprays_particles_share_one_paint_and_never_build_where_they_cross() {
        // measured (the stipple): its marks each about as dark as the others, never darker where
        // they cross; a lone mark thinned by its flow (0.44 at a quarter pressure), several
        // reaching the paint they carry where they pile up
        let mut s = pen(100.0, AntiAliasing::None);
        s.ink.mixing = ColourMixing::Blend;
        s.ink.colour_stretch = 15.0;
        let disc = SprayDisc { x: 50.0, y: 30.0, radius: 30.0 };
        let particle = |x: f32, flow: f32| Dab {
            paint_amount: 0.5,
            paint_density: 0.49,
            flow,
            spray: Some(disc),
            ..dab(x, 30.0, 8.0)
        };
        let lay = |dabs: &[Dab]| {
            let mut layer = Raster::new(100, 60);
            let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
            p.paint(dabs, &mut layer);
            p.finish(&mut layer);
            layer
        };
        let alone = lay(&[particle(45.0, 1.0)]).pixel(45, 30)[3];
        let crossed = lay(&[particle(45.0, 1.0), particle(50.0, 1.0)]);
        // where the two cross, no darker than either alone
        assert_eq!(crossed.pixel(48, 30)[3], alone, "the overlap stays at the shared paint");
        assert_eq!(crossed.pixel(50, 30)[3], alone);
        // a particle is thinned by its flow, piling up toward the paint it carries, never past it
        assert!(alone > 0);
        let thin = lay(&[particle(45.0, 0.6)]).pixel(45, 30)[3];
        assert!((f32::from(thin) - 0.6 * f32::from(alone)).abs() <= 2.0, "{thin} against {alone}");
        let piled = lay(&[particle(45.0, 0.6), particle(45.5, 0.6), particle(46.0, 0.6), particle(46.5, 0.6)]);
        let piled = piled.pixel(46, 30)[3];
        assert!(piled > thin && piled <= alone, "{piled}: {thin} .. {alone}");
        // a plain dab still builds where it crosses itself
        let plain = |x: f32| Dab { spray: None, ..particle(x, 1.0) };
        let built = lay(&[plain(45.0), plain(50.0)]).pixel(48, 30)[3];
        assert!(built > alone, "{built} against {alone}");
    }

    #[test]
    fn a_paper_on_each_dab_bites_as_the_flow_falls() {
        // measured: the textured gouaches show no grain at full pressure and break up as the flow
        // falls (the paper works on each dab's coverage times its flow)
        let ink = |flow: f32| {
            let mut s = pen(100.0, AntiAliasing::None);
            s.texture = Texture {
                paper: Some(paper::ROUGH),
                density: 100.0,
                mode: TextureMode::Outline,
                per_dab: true,
                ..Texture::none()
            };
            let mut layer = Raster::new(80, 80);
            let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
            p.paint(&[Dab { flow, texture_density: 1.0, ..dab(40.0, 40.0, 30.0) }], &mut layer);
            p.finish(&mut layer);
            let mut sum = 0.0;
            for y in 20..60 {
                for x in 20..60 {
                    sum += f32::from(layer.pixel(x, y)[3]) / 255.0;
                }
            }
            sum / 1600.0 / flow
        };
        // relative to its flow, a weak dab keeps far less than a full one
        let (full, weak) = (ink(1.0), ink(0.3));
        assert!(full > 0.9, "{full}");
        assert!(weak < 0.8 * full, "{weak} against {full}");
    }

    #[test]
    fn the_second_brush_in_height_mode_works_on_the_stroke_held_by_its_opacity() {
        // measured (the bleeding ink): a main stroke held to 0.83 by its opacity's pressure falls to
        // about 0.66 under a full second brush, and never passes its opacity where the second brush
        // doesn't reach
        let mut s = pen(100.0, AntiAliasing::None);
        s.dual.on = true;
        s.dual.mode = DualMode::LinearHeight;
        s.ink.opacity_effector = Effector { available: 0xF0, on: crate::dynamics::PRESSURE, ..Effector::off() };
        let mut layer = Raster::new(120, 60);
        let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
        let main: Vec<Dab> =
            (0..30).map(|i| Dab { opacity: 0.827, ..dab(20.0 + i as f32 * 2.0, 30.0, 14.0) }).collect();
        let second: Vec<Dab> = (0..30).map(|i| Dab { dual: true, ..dab(20.0 + i as f32 * 2.0, 30.0, 6.0) }).collect();
        p.paint(&second, &mut layer);
        p.paint(&main, &mut layer);
        p.finish(&mut layer);
        let inside = f32::from(layer.pixel(60, 30)[3]) / 255.0;
        let rim = f32::from(layer.pixel(60, 41)[3]) / 255.0;
        assert!((inside - 0.654).abs() < 0.03, "inside {inside}");
        assert!((rim - 0.827).abs() < 0.02, "the rim held to the opacity: {rim}");
    }

    #[test]
    fn the_second_brush_in_darken_mode_falls_with_the_opacity() {
        // fitted (the splatter wash): its lines fall with pressure as their opacity does, the second
        // brush held by the opacity too
        let ink = |opacity: f32| {
            let mut s = pen(100.0, AntiAliasing::None);
            s.dual.on = true;
            s.dual.mode = DualMode::Darken;
            s.dual.stroke.darken_tips = true;
            s.ink.opacity_effector = Effector { available: 0xF0, on: crate::dynamics::PRESSURE, ..Effector::off() };
            let mut layer = Raster::new(120, 60);
            let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
            let main: Vec<Dab> = (0..30).map(|i| Dab { opacity, ..dab(20.0 + i as f32 * 2.0, 30.0, 14.0) }).collect();
            let second: Vec<Dab> =
                (0..30).map(|i| Dab { dual: true, flow: 0.3, ..dab(20.0 + i as f32 * 2.0, 30.0, 14.0) }).collect();
            p.paint(&second, &mut layer);
            p.paint(&main, &mut layer);
            p.finish(&mut layer);
            f32::from(layer.pixel(60, 30)[3]) / 255.0
        };
        let (full, half) = (ink(1.0), ink(0.5));
        assert!((full - 0.3).abs() < 0.03, "the second brush's 0.3: {full}");
        assert!((half / full - 0.5).abs() < 0.03, "{half} against {full}");
    }

    #[test]
    fn a_faint_stroke_under_a_colour_burn_paper_is_held_before_the_paper() {
        // fitted (the wash ink's row): the opacity holds the stroke before the paper's colour burn, so a
        // stroke at a low opacity leaves the paper's light parts out rather than showing it faintly
        let ink = |opacity: f32| {
            let mut s = pen(100.0, AntiAliasing::None);
            s.texture =
                Texture { paper: Some(paper::ROUGH), density: 100.0, mode: TextureMode::ColorBurn, ..Texture::none() };
            s.ink.opacity_effector = Effector { available: 0xF0, on: crate::dynamics::PRESSURE, ..Effector::off() };
            let mut layer = Raster::new(80, 80);
            let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
            p.paint(&[Dab { opacity, ..dab(40.0, 40.0, 30.0) }], &mut layer);
            p.finish(&mut layer);
            let mut sum = 0.0;
            for y in 25..55 {
                for x in 25..55 {
                    sum += f32::from(layer.pixel(x, y)[3]) / 255.0;
                }
            }
            sum / 900.0
        };
        let (full, faint) = (ink(1.0), ink(0.3));
        assert!(full > 0.2, "{full}");
        assert!(faint < 0.3 * full * 0.8, "{faint} against {full}: less than its opacity's share");
    }

    #[test]
    fn a_mixing_brush_blending_tips_by_darkening_keeps_its_strongest_dab() {
        // fitted (the crayon's and pastel's lines): each pixel takes its paint from its strongest dab, the
        // weaker ones over it adding nothing, so a line pressed lightly stays as light as one dab
        let lay = |darken: bool| {
            let mut s = pen(100.0, AntiAliasing::None);
            s.ink.mixing = ColourMixing::Blend;
            s.stroke.darken_tips = darken;
            let mut layer = Raster::new(100, 60);
            let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
            let dabs: Vec<Dab> = (0..20)
                .map(|i| Dab { flow: 0.4, paint_amount: 1.0, paint_density: 1.0, ..dab(30.0 + i as f32, 30.0, 12.0) })
                .collect();
            p.paint(&dabs, &mut layer);
            p.finish(&mut layer);
            f32::from(layer.pixel(45, 30)[3]) / 255.0
        };
        let (built, kept) = (lay(false), lay(true));
        assert!((kept - 0.4).abs() < 0.03, "{kept}");
        assert!(built > 0.9, "{built}");
    }

    #[test]
    fn the_running_colour_blurs_and_smears() {
        let mut layer = Raster::new(60, 60);
        StrokePaint::new(&layer, &pen(100.0, AntiAliasing::None), Rgba::BLACK, 1)
            .paint(&[dab(30.0, 30.0, 10.0)], &mut layer);
        let outside = layer.pixel(41, 30)[3];
        let mut s = pen(100.0, AntiAliasing::None);
        s.ink.mixing = ColourMixing::RunningColour;
        s.ink.colour_stretch = 0.0;
        let mut p = StrokePaint::new(&layer, &s, Rgba::WHITE, 1);
        p.paint(&[Dab { paint_amount: 0.0, paint_density: 0.0, blur: 4.0, ..dab(30.0, 30.0, 20.0) }], &mut layer);
        // the dot's hard rim is softened: paint just outside it, and its middle still solid
        assert!(layer.pixel(41, 30)[3] > outside, "{:?}", layer.pixel(41, 30));
        assert!(layer.pixel(30, 30)[3] > 200);
    }

    #[test]
    fn smear_mixes_the_brush_colour_with_the_layer_like_paint() {
        let mut layer = Raster::new(60, 30);
        StrokePaint::new(&layer, &pen(100.0, AntiAliasing::None), red(), 1).paint(&[dab(30.0, 15.0, 20.0)], &mut layer);
        let mut s = pen(100.0, AntiAliasing::None);
        s.ink.mixing = ColourMixing::Smear;
        let blue = Rgba::from_rgb_hex(0x0000FF);
        let mut p = StrokePaint::new(&layer, &s, blue, 1);
        p.paint(&[Dab { paint_amount: 0.5, colour: blue, ..dab(30.0, 15.0, 4.0) }], &mut layer);
        let px = layer.pixel(30, 15);
        assert!(px[0] > 100 && px[2] > 100, "{px:?}");
    }

    #[test]
    fn redoing_a_stroke_starts_from_the_picture_before_it() {
        let mut layer = Raster::new(80, 40);
        let mut p = StrokePaint::new(&layer, &pen(100.0, AntiAliasing::None), Rgba::BLACK, 1);
        p.paint(&[dab(20.0, 20.0, 5.0)], &mut layer);
        let changed = p.redo(&[dab(60.0, 20.0, 5.0)], &mut layer);
        assert_eq!(layer.pixel(20, 20), [0, 0, 0, 0]);
        assert_eq!(layer.pixel(60, 20)[3], 255);
        assert!(changed.width() > 40);
    }

    #[test]
    fn a_whole_stroke_from_samples_paints_a_line_of_its_size() {
        let mut s = BrushSettings::round(20.0);
        s.size_effector = Effector::pressure(0.0);
        let mut e = StrokeEngine::new(&s, Rgba::BLACK, Rgba::WHITE, 1.0, 1);
        let mut layer = Raster::new(200, 60);
        let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 1);
        for i in 0..=50 {
            let dabs = e.add(Sample::new(20.0 + i as f32 * 3.0, 30.0, 1.0, f64::from(i) * 0.005));
            p.paint(&dabs, &mut layer);
        }
        let end = e.finish();
        p.paint(&end.more, &mut layer);
        // the anti-aliased edge fades inside the rim: 18 rows over half (18.8 summed, measured)
        let width = (0..60).filter(|&y| layer.pixel(100, y)[3] > 127).count();
        assert!((18..=19).contains(&width), "{width}");
    }

    #[test]
    fn picture_tips_and_ribbons_paint() {
        let s = pen(100.0, AntiAliasing::Middle);
        let blot = Dab { picture: Some(tip::INK_BLOT), ..dab(50.0, 50.0, 30.0) };
        let mut layer = Raster::new(100, 100);
        StrokePaint::new(&layer, &s, Rgba::BLACK, 1).paint(&[blot], &mut layer);
        assert!(layer.pixel(50, 50)[3] > 200);
        assert_eq!(layer.pixel(2, 2)[3], 0);
        let mut layer = Raster::new(100, 100);
        let strip = Dab { ribbon: Some(Ribbon { u: 0.5, reach: 2.0 }), ..blot };
        StrokePaint::new(&layer, &s, Rgba::BLACK, 1).paint(&[strip], &mut layer);
        assert!(layer.pixel(50, 50)[3] > 200);
        assert_eq!(layer.pixel(60, 50)[3], 0);
    }

    #[test]
    fn dabs_off_the_canvas_or_not_numbers_paint_nothing() {
        let mut layer = Raster::new(50, 50);
        let mut s = StrokePaint::new(&layer, &BrushSettings::round(10.0), Rgba::BLACK, 1);
        assert!(s.paint(&[dab(-100.0, -100.0, 10.0), dab(f32::NAN, 1.0, 3.0)], &mut layer).is_empty());
        assert!(s.paint(&[dab(10.0, 10.0, 0.0)], &mut layer).is_empty());
        assert!(layer.is_clear());
    }

    #[test]
    fn blur_keeps_the_sum_inside() {
        let mut f = vec![0.0f32; 25];
        f[12] = 1.0;
        let b = box_blur(&f, 5, 5, 1, 1);
        assert!((b.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        assert!((b[12] - 1.0 / 9.0).abs() < 1e-5);
    }
}
