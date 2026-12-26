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
//!
//! **What a frame costs.** Dabs wait until the layer is next shown ([`StrokePaint::flush`]): nothing at all is
//! worked out for them before, so that the pen's samples cost whoever takes them in next to nothing. Then the
//! threads share out the tiles they reach, and each tile takes its own dabs, the stroke's tail over a
//! copy of its numbers, and is worked out, all while it is at hand. A brush that can't keep up with the pen
//! is laid a part each frame ([`StrokePaint::flush_within`]). A dab wider than the window lies on
//! hundreds of tiles, so what costs nothing to know is known first: which tiles a dab covers whole or not
//! at all ([`crate::tip`]), and which hold all the paint it could lay ([`planes::Mark`]). A tile whose
//! pixels stay as they were is left as it was, for the canvas and the graphics card too.
//!
//! At a lower quality a stroke is painted on larger cells, stretched over the layer ([`coarse`]).

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use crate::area::{Fence, Side};
use crate::blend::{self, Px};
use crate::colour::Rgba;
use crate::geom::{IRect, Vec2};
use crate::materials::tip_image;
use crate::raster::{Raster, TILE, Tile};
use crate::selection::Selection;
use crate::stroke::{Dab, SprayDisc};
use crate::subtool::{BrushSettings, ColourMixing, DualMode};
use crate::tip::Shape;

mod coarse;
mod edge;
mod lay;
mod mix;
mod paper;
mod planes;
#[cfg(test)]
mod reference;
mod stamp;

use coarse::Coarse;
use mix::{Averages, Carried, MIXING_OPACITY_POWER, Paint};
use paper::{PAPERS_KEPT, PaperMap};
use planes::{Bins, Grid, Held, Place, Planes, TILE_PX};
use stamp::Stamp;

/// The time spent stamping strokes' dabs and working their layers out, in all (nanoseconds; the
/// whole process's: a stroke's log line takes the difference across it).
static STAMPS_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn stamped(took: Duration) {
    let ns = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
    STAMPS_NS.fetch_add(ns, std::sync::atomic::Ordering::Relaxed);
}

/// The time spent stamping strokes' dabs so far this run, in all.
pub fn stamps_time() -> Duration {
    Duration::from_nanos(STAMPS_NS.load(std::sync::atomic::Ordering::Relaxed))
}

/// Work on at least this many pixels goes over all threads (a 256 px dab; below that, starting the
/// threads costs about what they save).
const SPREAD_PX: u64 = 256 * 256;

/// The most memory the dabs that wait hold, but for the last of them (a wide one of the running colour has the
/// blurred picture under it, and one held by the reference layers' lines the pixels it may paint).
const WAITING_MOST: usize = 64 << 20;
/// The same for a frame that has only so long: it looks at the time whenever it laid that much, about a dab or
/// two of a wide running colour.
const PART_MOST: usize = 8 << 20;

/// The coverage `held` at a pixel after a dab laying `v` there at `opacity`: it builds up towards the
/// dab's opacity and stays where it already is past it, so that a stronger dab's faint rim lifts a
/// pixel only as far as it paints it (`darken`: the most of the dabs').
#[inline]
fn build_held(held: f32, v: f32, opacity: f32, darken: bool) -> f32 {
    if darken { held.max(v * opacity) } else { held + (opacity - held).max(0.0) * v }
}

/// Which numbers a stroke keeps for each pixel (see [`Held`]).
#[derive(Clone, Copy, Debug, Default)]
struct Has {
    alpha: bool,
    colours: bool,
    cap: bool,
    density: bool,
    dual: bool,
    dual_colours: bool,
    work: bool,
}

/// How a stroke looks: its settings and the layer it is on, the same from its start to its end.
#[derive(Clone, Debug)]
struct Look {
    /// The layer's picture before the stroke.
    before: Raster,
    s: BrushSettings,
    colour: Rgba,
    /// Picks the dissolve's pattern.
    seed: u32,
    has: Has,
    /// The second brush's colours are laid too, not its mask alone ("Apply RGB value").
    dual_rgb: bool,
    /// The papers of the brush's texture and of its second brush's.
    paper: Option<PaperMap>,
    dual_paper: Option<PaperMap>,
    /// The layer's transparent pixels are locked: each pixel keeps its opacity.
    lock_alpha: bool,
    /// Paint lands only inside this selection.
    selection: Option<Selection>,
    /// Every pixel the stroke reaches at all goes whole: opaque, or clear when it loses opacity
    /// (a black-and-white layer).
    whole: bool,
    /// The layer averaged over squares of 2, 4 and 8 pixels, where that was asked for.
    averages: Arc<[OnceLock<Averages>; 3]>,
    /// The tile whose work falls over (to see what becomes of the others).
    #[cfg(test)]
    falls: Option<usize>,
}

impl Look {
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
            strip: dab.ribbon.filter(|_| dab.picture.is_some()),
        }
    }

    /// Whether the watercolour edge shows while the stroke is drawn.
    fn live_edge(&self) -> bool {
        self.s.water_edge.on && !self.s.water_edge.after_stroke
    }

    /// How far from a pixel's coverage the watercolour edge changes, pixels: its width, and its blur's two
    /// passes over that.
    fn edge_margin(&self) -> i32 {
        let w = &self.s.water_edge;
        if w.on { edge_width(w).ceil() as i32 + 1 + 2 * edge_blur(w) as i32 } else { 0 }
    }

    /// The colour a dab lays: the brush's, or with the smear mixed with the colour under the dab.
    fn dab_colour(&self, dab: &Dab, target: &Raster) -> [f32; 3] {
        let brush = [dab.colour.r, dab.colour.g, dab.colour.b];
        if self.s.ink.mixing == ColourMixing::Smear && !dab.dual {
            let shape = Look::picking(self.shape(dab), 1);
            // every other pixel of a big dab is enough; a wide one's are all summed up sooner than some are
            // picked out
            let under = match dab.radius {
                r if r > mix::SMEAR_ALL_PAST => mix::average_of_all(target, &shape, dab),
                r => mix::average(target, &shape, dab, if r > 24.0 { 2 } else { 1 }, |_, _| None).0,
            };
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
}

/// How much a stroke worked at so far, pixels: what it costs, however busy the machine is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    /// Gone over by dabs.
    pub stamped: u64,
    /// Of the layer, worked out again.
    pub shown: u64,
    /// Looked at for the paint a colour-mixing brush picks up.
    pub looked: u64,
    /// The most bytes that dabs held while they waited to be laid.
    pub waited: u64,
}

impl Work {
    fn add(&mut self, more: Work) {
        self.stamped += more.stamped;
        self.shown += more.shown;
        self.looked += more.looked;
        self.waited = self.waited.max(more.waited);
    }
}

/// A stroke being painted on one raster layer.
#[derive(Clone, Debug)]
pub struct StrokePaint {
    look: Look,
    /// What the dabs built up.
    planes: Planes,
    /// The same at one pixel in many, for what a wide colour-mixing dab picks up.
    thin: Option<Planes>,
    /// Dabs that came since the layer was last worked out, and those left then.
    coming: Vec<Dab>,
    /// Dabs taken up and not yet laid into the numbers, and the memory they hold.
    waiting: Vec<Stamp>,
    held_up: usize,
    /// What a colour-mixing brush carries.
    carried: Carried,
    touched: IRect,
    /// Painted but not yet worked out into the layer (see [`StrokePaint::flush`]).
    pending: IRect,
    /// Where the layer shows the stroke's tail.
    shown: IRect,
    /// The tiles that keep papers (some more than once).
    papered: Vec<usize>,
    /// The reference layers' lines each dab's paint stops at.
    fence: Option<Arc<Fence>>,
    /// The spray last held by them, how far out it was looked at, and what it may paint (its particles
    /// share it).
    sprayed: Option<(SprayDisc, f32, Option<Arc<Side>>)>,
    work: Work,
    /// The stroke on larger cells, at a lower quality: that is painted then, and no numbers are kept here.
    coarse: Option<Box<Coarse>>,
}

/// A tile being worked out for a frame: its numbers and its layer's tile, taken out meanwhile.
struct Job {
    i: usize,
    held: Held,
    /// Its papers were worked out before.
    papered: bool,
    tile: Option<Arc<Tile>>,
    changed: bool,
    work: Work,
}

impl Job {
    fn new(i: usize, held: Held, tile: Option<Arc<Tile>>) -> Job {
        Job { i, papered: held.is_papered(), held, tile, changed: false, work: Work::default() }
    }

    /// Lays `stamps` into its numbers.
    fn lay<'a>(&mut self, look: &Look, at: Place, stamps: impl Iterator<Item = &'a Stamp>) {
        for stamp in stamps {
            let changed = look.lay(stamp, at, &mut self.held, &mut self.work.stamped);
            // (the second brush's dabs on a colour-mixing brush only mask the main ones after them)
            self.held.mark.dirty |= changed && !(stamp.dual && look.has.work);
        }
    }

    /// Works its layer's tile out from its numbers (or from `over`).
    fn show(&mut self, look: &Look, at: Place, over: Option<&mut Held>, rim: Option<&edge::Rim>) {
        #[cfg(test)]
        assert!(look.falls != Some(self.i), "tile {} falls over", self.i);
        self.changed |= look.show(at, over.unwrap_or(&mut self.held), rim, &mut self.tile);
        self.work.shown += TILE_PX as u64;
    }
}

/// `f` on each of `jobs` ([`crate::par::each_mut`]). Should one fall over, that is kept for [`told`]: the tiles
/// taken out for them, the person's own picture, must be put back first.
fn each(jobs: &mut [Job], much: bool, f: impl Fn(&mut Job) + Sync) -> std::thread::Result<()> {
    let work = std::panic::AssertUnwindSafe(|| crate::par::each_mut(jobs, much, f));
    let done = std::panic::catch_unwind(work);
    if done.is_err() {
        // (some of them half laid)
        jobs.iter_mut().for_each(|j| j.changed = true);
    }
    done
}

/// Has work that fell over do so on, now that the tiles are back.
fn told(done: std::thread::Result<()>) {
    if let Err(why) = done {
        std::panic::resume_unwind(why);
    }
}

thread_local! {
    /// The numbers of the tile a thread lays the stroke's tail on.
    static TAILED: std::cell::RefCell<Held> = std::cell::RefCell::default();
}

/// The dabs of a frame and which tiles they reach.
struct Dabs {
    stamps: Vec<Stamp>,
    bins: Bins,
    /// All they may reach.
    area: IRect,
    /// How many pixels (or squares of them) were looked at for the running colour under them.
    looked: u64,
}

impl Dabs {
    fn of(stamps: Vec<Stamp>, planes: &Planes, look: &Look) -> Dabs {
        let running: Vec<_> =
            stamps.iter().filter_map(|s| if let Paint::Each(r) = &s.paint { Some(r) } else { None }).collect();
        let looked = crate::par::map(&running, |r| r.prepare(look)).iter().sum();
        let areas: Vec<IRect> = stamps.iter().map(|s| planes.grid.within(s.area)).collect();
        let area = areas.iter().fold(IRect::EMPTY, |all, a| all.union(*a));
        Dabs { bins: Bins::of(&areas, planes), stamps, area, looked }
    }

    /// Tile `i`'s, in their order.
    fn at(&self, i: usize) -> impl Iterator<Item = &Stamp> {
        self.bins.at(i).iter().filter_map(|k| self.stamps.get(*k as usize))
    }

    /// The pixels they go over at the most.
    fn pixels(&self) -> u64 {
        self.stamps.iter().map(|s| u64::from(s.area.width()) * u64::from(s.area.height())).sum()
    }
}

impl StrokePaint {
    /// A stroke of `settings` in `colour` on a layer whose picture is `before`; `seed` picks the
    /// dissolve's pattern.
    pub fn new(before: &Raster, settings: &BrushSettings, colour: Rgba, seed: u32) -> StrokePaint {
        let s = settings.clone();
        // (a tip picture of its own two tones lays the main and sub colours pixel by pixel)
        let two_tones = |ids: &[u16]| ids.iter().any(|&id| tip_image(id).is_some_and(|p| p.has_tone()));
        let varied = s.jitter.per_dab || s.ink.mixing == ColourMixing::Smear || two_tones(&s.tip.pictures);
        let work = s.ink.mixing.paints_directly();
        // (GUESS: the height mode works on how strong the two brushes are, and an eraser has no colours, so
        // for both the second brush is a mask as with the setting off)
        let dual_rgb = s.dual.on
            && s.dual.apply_rgb
            && s.dual.mode != DualMode::LinearHeight
            && s.ink.blend != crate::subtool::BlendMode::Erase;
        let density = s.texture.paper.is_some() && !s.texture.per_dab;
        let has = Has {
            // (a colour-mixing brush needs how far each pixel is covered only where something goes by it)
            alpha: !work || s.stroke.darken_tips || density || s.water_edge.on,
            colours: varied && !work,
            cap: s.ink.opacity_effector.is_on(),
            density,
            dual: s.dual.on,
            // (the second brush's own, when its tip has tones of its own; else the stroke's)
            dual_colours: dual_rgb && two_tones(&s.dual.tip.pictures),
            work,
        };
        let look = Look {
            before: before.clone(),
            colour: colour.clamped(),
            seed,
            has,
            dual_rgb,
            paper: PaperMap::of(&s.texture),
            dual_paper: PaperMap::of(&s.dual.texture),
            lock_alpha: false,
            selection: None,
            whole: false,
            averages: Arc::default(),
            #[cfg(test)]
            falls: None,
            s,
        };
        StrokePaint {
            planes: Planes::new(before, Grid::WHOLE),
            look,
            thin: None,
            coming: Vec::new(),
            waiting: Vec::new(),
            held_up: 0,
            carried: Carried::default(),
            touched: IRect::EMPTY,
            pending: IRect::EMPTY,
            shown: IRect::EMPTY,
            papered: Vec::new(),
            fence: None,
            sprayed: None,
            work: Work::default(),
            coarse: Coarse::new(before, settings, colour, seed),
        }
    }

    /// Keeps each pixel's most opacity from its strongest dab even without opacity dynamics (a
    /// vector line whose opacity was set at its control points). Before the first dab.
    pub fn cap_each_pixel(&mut self) {
        self.look.has.cap = true;
        if let Some(c) = &mut self.coarse {
            c.cap_each_pixel();
        }
    }

    /// The layer's picture before the stroke.
    pub fn before(&self) -> &Raster {
        &self.look.before
    }

    /// Everything the stroke has touched so far.
    pub fn touched(&self) -> IRect {
        let fine = |c: &Coarse| c.fine(c.stroke().touched()).intersect(self.look.before.bounds());
        self.coarse.as_deref().map_or(self.touched, fine)
    }

    /// How much it worked at so far.
    pub fn work(&self) -> Work {
        self.coarse.as_ref().map_or(self.work, |c| c.stroke().work())
    }

    /// Keeps each pixel's opacity as it was before the stroke (the layer's transparent pixels
    /// locked): painting changes colours only, and nothing where the layer is clear; erasing still
    /// erases.
    pub fn lock_alpha(&mut self, on: bool) {
        self.look.lock_alpha = on;
    }

    /// Every pixel the stroke reaches at all goes whole (see [`whole_pixel`]): a black-and-white
    /// layer's strokes (measured: a soft dab draws a solid disc as wide as its faintest edge).
    pub fn whole_pixels(&mut self, on: bool) {
        self.look.whole = on;
    }

    /// Each dab's paint stops at the lines of `fence`, on the side its centre is on (pixel by pixel, whatever
    /// the quality: larger cells reach over them).
    pub fn hold(&mut self, fence: Option<Arc<Fence>>) {
        if fence.is_some() {
            self.coarse = None;
        }
        self.fence = fence;
    }

    /// The lines its paint stops at.
    pub fn fence(&self) -> Option<&Arc<Fence>> {
        self.fence.as_ref()
    }

    /// Paint lands only inside `selection` (as much as each pixel is selected).
    pub fn select(&mut self, selection: Option<Selection>) {
        self.look.selection = selection;
    }

    /// The pixels `dab` of `shape` may paint (none: all it reaches). A spray's particles are held by the
    /// spray's middle, where the pen is.
    fn side(&mut self, dab: &Dab, shape: &Shape) -> Option<Arc<Side>> {
        let fence = self.fence.as_ref()?;
        let reach = shape.reach();
        if !reach.is_finite() {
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

    /// Paints `dabs` and works `target` (the layer) out again where they changed it; returns
    /// those pixels.
    pub fn paint(&mut self, dabs: &[Dab], target: &mut Raster) -> IRect {
        self.add(dabs);
        self.flush(target)
    }

    /// Has `dabs` wait until [`StrokePaint::flush`] works the layer out again, once for however many came since
    /// (a frame's worth, say). They are only noted: what they pick up and lay is the flush's to work out (the
    /// layer stays as it is until then). Whether any of them reaches the canvas.
    pub fn add(&mut self, dabs: &[Dab]) -> bool {
        self.coming.extend_from_slice(dabs);
        dabs.iter().any(|d| self.reached(d).is_some())
    }

    /// How many dabs are still to be laid.
    pub fn waits(&self) -> usize {
        self.coming.len()
    }

    /// Takes up the dabs that wait, in their order: as many as `most` gives the time for, one at least.
    fn take_up(&mut self, most: Duration, target: &Raster) {
        let t = Instant::now();
        let mut dabs = std::mem::take(&mut self.coming);
        let part = if most == Duration::MAX { WAITING_MOST } else { PART_MOST };
        let mut taken = 0;
        for dab in &dabs {
            let area = self.take(dab, target);
            self.pending = self.pending.union(area);
            taken += 1;
            if self.held_up >= part {
                self.settle();
            }
            if t.elapsed() >= most {
                break;
            }
        }
        self.coming = dabs.split_off(taken);
    }

    /// Takes up `dabs` (the tail's), those before them laid whenever they hold too much memory together;
    /// returns the pixels they reach.
    fn take_all(&mut self, dabs: &[Dab], target: &Raster) -> IRect {
        dabs.iter().fold(IRect::EMPTY, |all, dab| {
            let area = self.take(dab, target);
            if self.held_up >= WAITING_MOST {
                self.settle();
            }
            all.union(area)
        })
    }

    /// Takes `dab` up to be laid with others (what it picks up, it picks up now); returns the pixels it reaches.
    fn take(&mut self, dab: &Dab, target: &Raster) -> IRect {
        let Some(stamp) = self.stamp(dab, target) else { return IRect::EMPTY };
        // (the second brush's dabs on a colour-mixing brush only mask the main ones after them)
        let area = if stamp.dual && self.look.has.work { IRect::EMPTY } else { stamp.area };
        // (the running colour looks at the layer alone)
        if let Some(thin) = self.thin.as_mut().filter(|_| self.look.s.ink.mixing == ColourMixing::Blend) {
            let grid = thin.grid;
            let (across, down) = thin.span(grid.within(stamp.area));
            for (tx, ty) in down.flat_map(|ty| across.clone().map(move |tx| (tx, ty))) {
                if let Some(held) = thin.index(tx, ty).and_then(|i| thin.tiles.get_mut(i)) {
                    self.look.lay(&stamp, Place { grid, tx, ty }, held, &mut self.work.stamped);
                }
            }
        }
        self.held_up += stamp.bytes(self.waiting.last());
        self.work.waited = self.work.waited.max(self.held_up as u64);
        self.waiting.push(stamp);
        area
    }

    /// `dab`'s shape and the pixels it reaches, none when there are none.
    fn reached(&self, dab: &Dab) -> Option<(Shape<'static>, IRect)> {
        if !(dab.x.is_finite() && dab.y.is_finite() && dab.radius.is_finite() && dab.radius > 0.0 && dab.flow > 0.0) {
            return None;
        }
        let shape = self.look.shape(dab);
        let area = shape.area(Vec2::new(dab.x, dab.y)).intersect(self.look.before.bounds());
        (!area.is_empty()).then_some((shape, area))
    }

    /// `dab` ready to be laid; none for one that reaches no pixel.
    fn stamp(&mut self, dab: &Dab, target: &Raster) -> Option<Stamp> {
        let (shape, area) = self.reached(dab)?;
        let side = self.side(dab, &shape);
        let mixes = self.look.has.work;
        let paint = if mixes && !dab.dual { self.paint_of(dab, area) } else { Paint::None };
        let s = &self.look.s;
        let darken = match (mixes, dab.dual) {
            (true, dual) => !dual && s.stroke.darken_tips,
            (false, true) => s.dual.stroke.darken_tips,
            (false, false) => s.stroke.darken_tips || dab.ribbon.is_some(),
        };
        let coloured = if dab.dual { self.look.has.dual_colours } else { self.look.has.colours };
        let toned = coloured && shape.picture.is_some_and(|p| p.has_tone());
        Some(Stamp {
            laid: shape.laid(dab.x, dab.y),
            area,
            flow: dab.flow,
            opacity: if mixes { dab.opacity.clamp(0.0, 1.0).powf(MIXING_OPACITY_POWER) } else { dab.opacity },
            density: dab.texture_density,
            dual: dab.dual,
            darken,
            colour: self.look.dab_colour(dab, target),
            toned: toned.then_some([dab.sub.r, dab.sub.g, dab.sub.b]),
            side,
            paint,
        })
    }

    /// Lays the dabs that wait into the stroke's numbers.
    fn settle(&mut self) {
        if self.waiting.is_empty() {
            return;
        }
        self.held_up = 0;
        let dabs = Dabs::of(std::mem::take(&mut self.waiting), &self.planes, &self.look);
        self.work.looked += dabs.looked;
        let mut jobs = self.jobs(dabs.area, None, |i, _| dabs.at(i).next().is_some());
        let (look, planes) = (&self.look, &self.planes);
        let done = each(&mut jobs, dabs.pixels() >= SPREAD_PX, |job| {
            job.lay(look, planes.at(job.i), dabs.at(job.i));
        });
        self.put_back(jobs, None);
        told(done);
    }

    /// The tiles of `area` that are `wanted`, taken out to be worked on by [`each`] (with the layer's, from
    /// `target`) and put back whatever became of that.
    fn jobs(
        &mut self,
        area: IRect,
        mut target: Option<&mut Raster>,
        wanted: impl Fn(usize, &Held) -> bool,
    ) -> Vec<Job> {
        let (across, down) = self.planes.span(area);
        let mut jobs = Vec::new();
        for (tx, ty) in down.flat_map(|ty| across.clone().map(move |tx| (tx, ty))) {
            let Some(i) = self.planes.index(tx, ty) else { continue };
            let Some(held) = self.planes.tiles.get_mut(i).filter(|h| wanted(i, h)) else { continue };
            let tile = target.as_deref_mut().and_then(|t| t.lend(i));
            jobs.push(Job::new(i, std::mem::take(held), tile));
        }
        jobs
    }

    /// Puts the tiles back that [`StrokePaint::jobs`] took out.
    fn put_back(&mut self, jobs: Vec<Job>, mut target: Option<&mut Raster>) {
        let at_hand: Vec<usize> = jobs.iter().map(|j| j.i).collect();
        for job in jobs {
            if !job.papered && job.held.is_papered() {
                self.papered.push(job.i);
            }
            if let Some(held) = self.planes.tiles.get_mut(job.i) {
                *held = job.held;
            }
            if let Some(target) = target.as_deref_mut() {
                target.hand_back(job.i, job.tile, job.changed);
            }
            self.work.add(job.work);
        }
        self.drop_papers(&at_hand);
    }

    /// Lets go of the papers of the tiles not at hand (`at_hand`: in rising order) when many are kept.
    fn drop_papers(&mut self, at_hand: &[usize]) {
        if self.papered.len() <= PAPERS_KEPT {
            return;
        }
        let tiles = &mut self.planes.tiles;
        self.papered.retain(|i| {
            let stays = at_hand.binary_search(i).is_ok();
            if let Some(held) = tiles.get_mut(*i).filter(|_| !stays) {
                (held.paper, held.dual_paper) = (None, None);
            }
            stays
        });
    }

    /// Works `target` (the layer) out again wherever dabs went since the last time; returns those
    /// pixels.
    pub fn flush(&mut self, target: &mut Raster) -> IRect {
        self.flush_with_tail(&[], target)
    }

    /// Works `target` out again as [`StrokePaint::flush`] does, with `tail` (the stroke's end so far, not
    /// kept: the next flush takes it away) laid over it; returns the pixels that may have changed.
    pub fn flush_with_tail(&mut self, tail: &[Dab], target: &mut Raster) -> IRect {
        self.flush_within(tail, Duration::MAX, target)
    }

    /// [`StrokePaint::flush_with_tail`] for a frame that is to be shown soon: once it laid dabs for `most` it
    /// leaves the others to the next ([`StrokePaint::waits`]), one laid at least, and the tail, which comes after
    /// them, with them. (Only a brush that works long at each dab is cut short so: the others' dabs are laid all
    /// at once, tile by tile, which costs less than in parts.)
    pub fn flush_within(&mut self, tail: &[Dab], most: Duration, target: &mut Raster) -> IRect {
        if let Some(c) = &mut self.coarse {
            return c.flush(&self.look, &std::mem::take(&mut self.coming), tail, target);
        }
        let t = Instant::now();
        self.take_up(most, target);
        let tail = if self.coming.is_empty() { tail } else { &[] };
        let fresh = std::mem::replace(&mut self.pending, IRect::EMPTY);
        let was = self.shown;
        let scan = fresh.union(was);
        if self.look.live_edge() || !self.tail_waits(tail) {
            self.shown = self.show_settled(tail, scan, target);
        } else {
            if self.look.s.ink.mixing == ColourMixing::Smear && !tail.is_empty() {
                // (the tail picks up what the layer shows)
                self.show_waiting(Vec::new(), scan, target);
            }
            let (kept, held_up) = (self.waiting.len(), self.held_up);
            let (carried, thin, sprayed) = (self.carried, self.thin.clone(), self.sprayed.clone());
            self.shown = tail.iter().fold(IRect::EMPTY, |all, dab| all.union(self.take(dab, target)));
            let tail = self.waiting.split_off(kept.min(self.waiting.len()));
            (self.carried, self.thin, self.sprayed) = (carried, thin, sprayed);
            self.held_up = held_up;
            self.show_waiting(tail, scan, target);
        }
        let look = &self.look;
        let margin = if look.live_edge() { look.edge_margin() } else { 0 };
        let within = |r: IRect| grow(r, margin).intersect(look.before.bounds());
        let fresh = within(fresh.union(self.shown));
        self.touched = self.touched.union(fresh);
        stamped(t.elapsed());
        fresh.union(within(was))
    }

    /// Whether the `tail` can wait to be laid tile by tile: it holds little memory meanwhile, and nothing it
    /// picks up needs the dabs before it laid first.
    fn tail_waits(&self, tail: &[Dab]) -> bool {
        let looks_thin =
            || self.thin.as_ref().is_some_and(|t| tail.iter().all(|d| d.dual || mix::looks_thin(d, t.grid.step)));
        tail.is_empty()
            || (self.look.s.ink.mixing != ColourMixing::Blend || looks_thin())
                && self.held_up + self.would_hold(tail) < WAITING_MOST
    }

    /// The memory `dabs` would hold while they wait (see [`Stamp::bytes`]), at the most.
    fn would_hold(&self, dabs: &[Dab]) -> usize {
        let canvas = self.look.before.bounds();
        let running = self.look.s.ink.mixing == ColourMixing::RunningColour;
        let mut spray = None;
        let each = dabs.iter().map(|d| {
            let reach = self.look.shape(d).reach();
            let around = |reach: f32| IRect::around(Vec2::new(d.x, d.y), reach).intersect(canvas);
            // (a bit for each pixel round it, a spray's own shared by its particles)
            let shared = d.spray.is_some() && d.spray == std::mem::replace(&mut spray, d.spray);
            let side = match &self.fence {
                Some(_) if !shared => {
                    let a = around(d.spray.map_or(reach, |s| 2.0 * s.radius.max(0.0) + reach));
                    (a.width() as usize + 2 * TILE as usize) * a.height() as usize / 8
                }
                _ => 0,
            };
            let under = if running && !d.dual { mix::under_bytes(around(reach), d.blur) } else { 0 };
            size_of::<Stamp>() + side + under
        });
        each.sum()
    }

    /// Lays the dabs that wait and works out the layer where they changed something, or where it changed
    /// before within `scan`, with `tail` over it: each tile at one go.
    fn show_waiting(&mut self, tail: Vec<Stamp>, scan: IRect, target: &mut Raster) {
        self.held_up = 0;
        let main = Dabs::of(std::mem::take(&mut self.waiting), &self.planes, &self.look);
        let tail = Dabs::of(tail, &self.planes, &self.look);
        self.work.looked += main.looked + tail.looked;
        let wanted = |i: usize, h: &Held| h.mark.stale() || main.at(i).next().is_some() || tail.at(i).next().is_some();
        let mut jobs = self.jobs(main.area.union(tail.area).union(scan), Some(target), wanted);
        let (look, planes) = (&self.look, &self.planes);
        let px = main.pixels() + tail.pixels() + jobs.len() as u64 * TILE_PX as u64;
        let done = each(&mut jobs, px >= SPREAD_PX, |job| {
            let at = planes.at(job.i);
            job.lay(look, at, main.at(job.i));
            let mut tailed = false;
            if tail.at(job.i).any(|s| look.could_change(s, at, &job.held)) {
                TAILED.with_borrow_mut(|over| {
                    over.copy(&job.held);
                    for stamp in tail.at(job.i) {
                        tailed |= look.lay(stamp, at, over, &mut job.work.stamped);
                    }
                    if tailed {
                        job.show(look, at, Some(over), None);
                    }
                    job.held.paper.clone_from(&over.paper);
                    job.held.dual_paper.clone_from(&over.dual_paper);
                });
            }
            if !tailed && job.held.mark.stale() {
                job.show(look, at, None, None);
            }
            (job.held.mark.dirty, job.held.mark.tailed) = (false, tailed);
        });
        self.put_back(jobs, Some(target));
        told(done);
    }

    /// As [`StrokePaint::show_waiting`] in two goes, for what a tile can't tell alone: the watercolour edge
    /// goes by the tiles round it, and a narrow colour-mixing dab by the dabs before it. Returns the pixels
    /// `tail` reaches.
    fn show_settled(&mut self, tail: &[Dab], scan: IRect, target: &mut Raster) -> IRect {
        self.settle();
        let edge = self.look.live_edge();
        let mut stale = self.stale(scan);
        if tail.is_empty() {
            self.show_tiles(&stale, None, edge, target);
            return IRect::EMPTY;
        }
        if self.look.s.ink.mixing == ColourMixing::Smear {
            self.show_tiles(&std::mem::take(&mut stale), None, edge, target);
        }
        // the tail on a copy (which shares the tiles it doesn't change)
        let planes = self.planes.clone();
        let (carried, thin, sprayed) = (self.carried, self.thin.clone(), self.sprayed.clone());
        let shown = self.take_all(tail, target);
        self.settle();
        let tailed = self.stale(shown);
        (self.carried, self.thin, self.sprayed) = (carried, thin, sprayed);
        let copy = std::mem::replace(&mut self.planes, planes);
        stale.extend(&tailed);
        self.show_tiles(&stale, Some(&copy), edge, target);
        for i in tailed {
            if let Some(held) = self.planes.tiles.get_mut(i) {
                held.mark.tailed = true;
            }
        }
        shown
    }

    /// The tiles of `area` the layer is to be worked out again in, which are now taken to be seen to.
    fn stale(&mut self, area: IRect) -> Vec<usize> {
        let (across, down) = self.planes.span(area);
        let mut out = Vec::new();
        for (tx, ty) in down.flat_map(|ty| across.clone().map(move |tx| (tx, ty))) {
            let Some(i) = self.planes.index(tx, ty) else { continue };
            let Some(held) = self.planes.tiles.get_mut(i).filter(|h| h.mark.stale()) else { continue };
            (held.mark.dirty, held.mark.tailed) = (false, false);
            out.push(i);
        }
        out
    }

    /// Works out the tiles `list` of the layer from the stroke's numbers (or those of `copy`), with `edge`
    /// also those near enough for the watercolour edge to change there.
    fn show_tiles(&mut self, list: &[usize], copy: Option<&Planes>, edge: bool, target: &mut Raster) {
        let (look, planes) = (&self.look, copy.unwrap_or(&self.planes));
        let list = planes.round(list, if edge { look.edge_margin() } else { 0 });
        let taken = |i: usize| planes.tiles.get(i).cloned().unwrap_or_default();
        let mut jobs: Vec<Job> = list.iter().map(|&i| Job::new(i, taken(i), target.lend(i))).collect();
        let done = each(&mut jobs, (list.len() * TILE_PX) as u64 >= SPREAD_PX, |job| {
            let at = planes.at(job.i);
            let rim = if edge { look.rim(planes, at.tx, at.ty) } else { None };
            job.show(look, at, None, rim.as_ref());
        });
        for job in jobs {
            if let Some(held) = self.planes.tiles.get_mut(job.i)
                && !held.is_papered()
                && job.held.is_papered()
            {
                (held.paper, held.dual_paper) = (job.held.paper, job.held.dual_paper);
                self.papered.push(job.i);
            }
            target.hand_back(job.i, job.tile, job.changed);
            self.work.add(job.work);
        }
        self.drop_papers(&list);
        told(done);
    }

    /// The stroke is worked out again from scratch with `dabs` (its end corrected); returns the
    /// pixels that may have changed.
    pub fn redo(&mut self, dabs: &[Dab], target: &mut Raster) -> IRect {
        self.coming.clear();
        if let Some(c) = &mut self.coarse {
            return c.redo(&self.look, dabs, target);
        }
        let old = self.touched.union(std::mem::replace(&mut self.pending, IRect::EMPTY)).union(self.shown);
        self.waiting.clear();
        self.held_up = 0;
        for held in &mut self.planes.tiles {
            if !held.is_bare() || held.mark.stale() {
                held.clear();
                // (the layer still shows what was painted here)
                held.mark.tailed = true;
            }
        }
        (self.thin, self.carried, self.sprayed) = (None, Carried::default(), None);
        (self.touched, self.shown) = (IRect::EMPTY, old);
        if self.look.s.ink.mixing == ColourMixing::Smear {
            // (it picks up what the layer shows: none of what is taken away)
            self.flush(target);
        }
        let new = self.paint(dabs, target);
        old.union(new)
    }

    /// The stroke has ended: the watercolour edge worked out after it, if so set. Returns the
    /// pixels changed.
    pub fn finish(&mut self, target: &mut Raster) -> IRect {
        let flushed = self.flush(target);
        if let Some(c) = &mut self.coarse {
            return flushed.union(c.finish(&self.look, target));
        }
        let w = &self.look.s.water_edge;
        if !(w.on && w.after_stroke) || self.touched.is_empty() {
            return flushed;
        }
        let t = Instant::now();
        let region = grow(self.touched, self.look.edge_margin()).intersect(self.look.before.bounds());
        let painted: Vec<usize> =
            self.planes.tiles.iter().enumerate().filter(|(_, h)| !h.is_bare()).map(|(i, _)| i).collect();
        self.show_tiles(&painted, None, true, target);
        self.touched = self.touched.union(region);
        stamped(t.elapsed());
        region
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

/// `rect` grown by `by` pixels all round.
fn grow(rect: IRect, by: i32) -> IRect {
    if rect.is_empty() || by <= 0 { rect } else { IRect::new(rect.x0 - by, rect.y0 - by, rect.x1 + by, rect.y1 + by) }
}

/// A box blur of `radius` over a `w` × `h` field, `passes` times (three is close to a Gaussian): across,
/// then down; past the edges counts as clear.
fn box_blur(src: &[f32], w: usize, h: usize, radius: usize, passes: usize) -> Vec<f32> {
    let mut a = src.to_vec();
    if radius == 0 || w == 0 || h == 0 {
        return a;
    }
    let mut b = vec![0.0f32; a.len()];
    let norm = 1.0 / (2 * radius + 1) as f32;
    let row = |of: usize| of * w..(of + 1) * w;
    let mut sums = vec![0.0f32; w];
    for _ in 0..passes {
        for (from, to) in a.chunks(w).zip(b.chunks_mut(w)) {
            let mut sum: f32 = from.iter().take(radius + 1).sum();
            let coming = from.iter().skip(radius + 1).chain(std::iter::repeat(&0.0));
            let going = std::iter::repeat_n(&0.0, radius).chain(from);
            for ((o, new), old) in to.iter_mut().zip(coming).zip(going) {
                *o = sum * norm;
                sum += new;
                sum -= old;
            }
        }
        // (every column's sum at once)
        sums.fill(0.0);
        for from in b.chunks(w).take(radius + 1) {
            sums.iter_mut().zip(from).for_each(|(s, v)| *s += v);
        }
        for (y, to) in a.chunks_mut(w).enumerate() {
            to.iter_mut().zip(&sums).for_each(|(o, s)| *o = s * norm);
            if let Some(new) = b.get(row(y + radius + 1)) {
                sums.iter_mut().zip(new).for_each(|(s, v)| *s += v);
            }
            if let Some(old) = y.checked_sub(radius).and_then(|y| b.get(row(y))) {
                sums.iter_mut().zip(old).for_each(|(s, v)| *s -= v);
            }
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::reference::{Reference, distance_outside};
    use super::*;
    use crate::dynamics::Effector;
    use crate::materials::{paper, tip};
    use crate::stroke::{Sample, SprayDisc, StrokeEngine};
    use crate::subtool::{AntiAliasing, BlendMode, Length, Texture, TextureMode};
    use crate::tip::Strip;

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

    /// A ribbon's piece run `length` to the right, `half` its width, a whole picture upright on it.
    fn piece(length: f32, half: f32) -> Strip {
        Strip { start: (-length, 0.0), start_way: (0.0, 1.0), halves: (half, half), along: (0.0, 1.0), turns: 1 }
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

    /// The most two pictures differ by, levels.
    fn apart(a: &Raster, b: &Raster) -> i32 {
        assert_eq!(a.bounds(), b.bounds());
        let (a, b) = (a.read_rect(a.bounds()), b.read_rect(b.bounds()));
        a.iter().zip(&b).map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs()).max().unwrap_or(0)
    }

    /// The stroke `p` laid frame by frame (each some dabs kept and a tail shown), ended, and laid again from
    /// the start: the most any of what the layer showed is off what the pixels one by one give.
    fn held_to_reference(name: &str, mut p: StrokePaint, frames: &[(Vec<Dab>, Vec<Dab>)]) -> i32 {
        let live = p.look.live_edge();
        let before = p.before().clone();
        let mut target = before.clone();
        let mut own = Reference::of(&p);
        let mut once = own.clone();
        let mut most = 0;
        for (kept, tail) in frames {
            p.add(kept);
            kept.iter().for_each(|d| own.add(d, &target));
            let region = p.flush_with_tail(tail, &mut target);
            let mut shown = own.layer(live);
            if !tail.is_empty() {
                let mut over = own.clone();
                tail.iter().for_each(|d| over.add(d, &shown));
                shown = over.layer(live);
            }
            most = most.max(apart(&target, &shown));
            assert_eq!(p.touched().union(region), p.touched(), "{name}");
        }
        // laid again from the start (its end corrected): as at one go, whatever the layer showed
        let (mut again, mut other) = (p.clone(), target.clone());
        let all: Vec<Dab> = frames.iter().flat_map(|f| f.0.clone()).collect();
        again.redo(&all, &mut other);
        again.finish(&mut other);
        all.iter().for_each(|d| once.add(d, &before));
        most = most.max(apart(&other, &once.layer(true)));
        p.finish(&mut target);
        most = most.max(apart(&target, &own.layer(true)));
        most
    }

    /// `dabs` four a frame, the one after them its tail (no tail every third frame).
    fn in_frames(dabs: &[Dab]) -> Vec<(Vec<Dab>, Vec<Dab>)> {
        let tail = |k: usize| if k % 3 == 2 { 0..0 } else { (k * 4 + 4).min(dabs.len())..(k * 4 + 6).min(dabs.len()) };
        dabs.chunks(4).enumerate().map(|(k, c)| (c.to_vec(), dabs[tail(k)].to_vec())).collect()
    }

    /// Whether the numbers `p` keeps are, to the bit, those the pixels one by one give.
    fn same_numbers(p: &StrokePaint, own: &Reference) -> bool {
        assert!(p.waiting.is_empty());
        let has = p.look.has;
        let (w, h) = (p.before().width(), p.before().height());
        let at = |slot: &planes::Slot, c: usize, i: usize| slot.as_ref().map_or(0, |s| s[c * TILE_PX + i].to_bits());
        (0..w * h).all(|n| {
            let (x, y) = (n % w, n / w);
            let held = p.planes.held((x / 64) as i32, (y / 64) as i32).unwrap();
            let (i, n) = ((y % 64 * 64 + x % 64) as usize, n as usize);
            let plain = [
                (true, &held.alpha, own.alpha[n]),
                (has.cap, &held.cap, own.cap[n]),
                (has.density, &held.density, own.density[n]),
                (has.dual, &held.dual, own.dual[n]),
            ];
            let coloured = [
                (has.colours, &held.colours, own.colours[n]),
                (has.dual_colours, &held.dual_colours, own.dual_colours[n]),
            ];
            plain.iter().all(|(on, slot, v)| !on || at(slot, 0, i) == v.to_bits())
                && coloured.iter().all(|(on, slot, v)| !on || (0..3).all(|c| at(slot, c, i) == v[c].to_bits()))
        })
    }

    #[test]
    fn a_stroke_is_laid_as_pixel_by_pixel_would() {
        // paint on the left part only (so some tiles have no picture before the stroke)
        let mut layer = Raster::new(440, 300);
        for k in 0..3000u32 {
            layer.set_pixel(k * 7 % 190, k * 13 % 300, [40, 90, 10, 200]);
        }
        let dabs: Vec<Dab> = (0..28)
            .map(|k| {
                let f = k as f32;
                Dab {
                    colour: Rgba::from_rgb_hex(0x203040 + k * 0x050311),
                    opacity: 0.3 + (f * 0.37).sin().abs() * 0.7,
                    texture_density: (f * 0.53).sin().abs(),
                    dual: k % 2 == 0,
                    ..dab(30.0 + f * 14.0, 150.0 + (f * 0.3).sin() * 90.0, [8.0, 30.0, 70.0][k as usize % 3])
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
            ("edge after the stroke", {
                with(&|s| {
                    s.water_edge.on = true;
                    s.water_edge.after_stroke = true;
                    s.water_edge.width = Length::px(70.0);
                })
            }),
            ("blurred edge", {
                with(&|s| {
                    s.water_edge.on = true;
                    s.water_edge.width = Length::px(5.0);
                    s.water_edge.blur = Length::px(3.0);
                })
            }),
            ("paper on each dab", {
                with(&|s| {
                    s.texture = Texture { per_dab: true, ..paper(TextureMode::Overlay) };
                })
            }),
            ("smear", {
                with(&|s| {
                    s.ink.mixing = ColourMixing::Smear;
                    s.dual.on = true;
                })
            }),
            ("smear with an edge", {
                with(&|s| {
                    s.ink.mixing = ColourMixing::Smear;
                    s.water_edge.on = true;
                    s.water_edge.width = Length::px(2.0);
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
        let cover: Vec<u8> = (0..440 * 300u32).map(|i| ((i % 440) * 255 / 440) as u8).collect();
        let selection = Selection::from_cover(440, 300, cover).unwrap_or_else(|| panic!("a selection"));
        for (name, s) in &settings {
            let mut p = StrokePaint::new(&layer, s, red(), 3);
            match *name {
                "lock alpha" => p.lock_alpha(true),
                "selection" => p.select(Some(selection.clone())),
                "whole" => p.whole_pixels(true),
                "cap each pixel" => p.cap_each_pixel(),
                _ => {}
            }
            // (a blur's sums start at another pixel: a level at the most)
            let most = i32::from(*name == "blurred edge");
            let off = held_to_reference(name, p, &in_frames(&dabs));
            assert!(off <= most, "{name}: {off} levels off");
        }
    }

    #[test]
    fn a_colour_mixing_stroke_is_laid_as_pixel_by_pixel_would() {
        let mut layer = Raster::new(440, 300);
        for (x, y) in (0..300u32).flat_map(|y| (0..300u32).map(move |x| (x, y))) {
            let v = (x * 5 + y * 3) as u8;
            layer.set_pixel(x, y, if (x / 40 + y / 40) % 2 == 0 { [v, 90, 10, 255] } else { [10, v / 4, 60, 90] });
        }
        let dabs: Vec<Dab> = (0..24)
            .map(|k| {
                let f = k as f32;
                Dab {
                    colour: Rgba::from_rgb_hex(0x803040),
                    opacity: 0.3 + (f * 0.37).sin().abs() * 0.7,
                    flow: 0.6,
                    texture_density: 0.8,
                    paint_amount: 0.6,
                    paint_density: 0.7,
                    blur: (k % 4) as f32 * 5.0,
                    dual: k % 4 == 1,
                    ..dab(30.0 + f * 15.0, 150.0 + (f * 0.3).sin() * 90.0, [8.0, 30.0, 70.0][k as usize % 3])
                }
            })
            .collect();
        let with = |mixing: ColourMixing, f: &dyn Fn(&mut BrushSettings)| {
            let mut s = pen(80.0, AntiAliasing::Weak);
            s.ink.mixing = mixing;
            s.ink.colour_stretch = 40.0;
            s.ink.perceptual = true;
            f(&mut s);
            s
        };
        let held = Effector { available: 0xF0, on: crate::dynamics::PRESSURE, ..Effector::off() };
        let paper =
            Texture { paper: Some(paper::ROUGH), density: 70.0, mode: TextureMode::Multiply, ..Texture::none() };
        let cover: Vec<u8> = (0..440 * 300u32).map(|i| ((i % 440) * 255 / 440) as u8).collect();
        let selection = Selection::from_cover(440, 300, cover).unwrap_or_else(|| panic!("a selection"));
        for mixing in [ColourMixing::Blend, ColourMixing::RunningColour] {
            let settings = [
                ("plain", with(mixing, &|_| {})),
                ("held", with(mixing, &|s| s.ink.opacity_effector = held.clone())),
                ("darkened", {
                    with(mixing, &|s| {
                        s.stroke.darken_tips = true;
                        s.ink.opacity_effector = held.clone();
                    })
                }),
                ("papered", with(mixing, &|s| s.texture = paper.clone())),
                ("paper on each dab", with(mixing, &|s| s.texture = Texture { per_dab: true, ..paper.clone() })),
                ("masked", with(mixing, &|s| s.dual.on = true)),
                ("locked", with(mixing, &|_| {})),
                ("selected", with(mixing, &|s| s.texture = paper.clone())),
                ("edged", {
                    with(mixing, &|s| {
                        s.water_edge.on = true;
                        s.water_edge.width = Length::px(4.0);
                    })
                }),
                ("two tones", {
                    with(mixing, &|s| {
                        s.dual.on = true;
                        s.dual.apply_rgb = true;
                        s.dual.mode = DualMode::LinearBurn;
                        s.dual.tip.pictures = vec![two_tones()];
                    })
                }),
            ];
            for (name, s) in &settings {
                let mut p = StrokePaint::new(&layer, s, red(), 3);
                p.lock_alpha(*name == "locked");
                p.select((*name == "selected").then(|| selection.clone()));
                let off = held_to_reference(name, p, &in_frames(&dabs));
                assert_eq!(off, 0, "{mixing:?} {name}: {off} levels off");
            }
        }
    }

    #[test]
    fn a_wide_colour_mixing_dab_picks_up_what_all_its_pixels_hold() {
        // squares of colour, some see-through, fine lines and screentones: what all the pixels under a wide dab
        // hold is told from the averages of small squares, and a wide blur too
        let mut layer = Raster::new(1300, 900);
        for (x, y) in (0..900u32).flat_map(|y| (0..1100u32).map(move |x| (x, y))) {
            let dot = |pitch: u32, k: u32| if x % pitch < k && y % pitch < k { [40, 30, 90, 255] } else { [0; 4] };
            let px = match (x / 130 + y / 90) % 5 {
                0 => [200, 60, (x % 7 * 20) as u8, 255],
                1 => [(y % 5 * 12) as u8, 40, 70, 100],
                2 => dot(4, 2),
                3 => dot(8, 5),
                _ => [20, 120, 200, 220],
            };
            layer.set_pixel(x, y, px);
        }
        let mut worst = 0;
        for (mixing, radius) in [
            (ColourMixing::Blend, 140.0f32),
            (ColourMixing::Blend, 560.0),
            (ColourMixing::RunningColour, 270.0),
            (ColourMixing::RunningColour, 560.0),
        ] {
            let mut s = pen(100.0, AntiAliasing::Middle);
            s.ink.mixing = mixing;
            s.ink.colour_stretch = 50.0;
            s.ink.perceptual = true;
            s.ink.high_quality_blur = radius < 500.0;
            let dabs: Vec<Dab> = (0..8)
                .map(|k| Dab {
                    colour: Rgba::from_rgb_hex(0x803040),
                    flow: 0.8,
                    paint_amount: 0.4,
                    paint_density: 0.6,
                    blur: radius / 5.0,
                    // (pressed harder: from the canvas itself to the thin copies of it)
                    ..dab(300.0 + k as f32 * 70.0, 420.0 + k as f32 * 9.0, radius * (0.65 + k as f32 * 0.05))
                })
                .collect();
            let p = StrokePaint::new(&layer, &s, red(), 3);
            let off = held_to_reference("wide", p, &in_frames(&dabs));
            eprintln!("LOOK {mixing:?} {} px: at most {off} levels off all the pixels' own", radius * 2.0);
            worst = worst.max(off);
        }
        assert!(worst <= 2, "{worst} levels off");
    }

    #[test]
    fn all_of_a_pictures_channels_are_blurred_at_once_as_each_on_its_own() {
        // (more than two strips of columns wide, and some narrower than the blur)
        for (w, h, radius, passes) in
            [(600usize, 140usize, 31usize, 3usize), (257, 90, 49, 1), (20, 33, 27, 3), (5, 1, 2, 1)]
        {
            let of = |x: usize, y: usize, c: usize| ((x * 7 + y * 13 + c * 50 + x * y % 31) % 256) as f32 / 255.0;
            let own: Vec<Px> = (0..h).flat_map(|y| (0..w).map(move |x| [0, 1, 2, 3].map(|c| of(x, y, c)))).collect();
            let mut at_once = own.clone();
            mix::blur_pixels(&mut at_once, w, radius, passes);
            for c in 0..4 {
                let alone = box_blur(&own.iter().map(|p| p[c]).collect::<Vec<_>>(), w, h, radius, passes);
                assert!(at_once.iter().zip(&alone).all(|(p, v)| p[c].to_bits() == v.to_bits()), "{w} {h} {radius} {c}");
            }
        }
    }

    /// What lies under a dab 700 pixels wide blurred, all four channels at once and each on its own, turn about in
    /// one run. Run with `--release --ignored --nocapture`.
    #[test]
    #[ignore = "timed: run in release"]
    fn a_pictures_channels_blurred_at_once_timed() {
        let (w, h) = (700usize, 700usize);
        let own: Vec<Px> = (0..w * h).map(|i| [0, 1, 2, 3].map(|c| ((i * 7 + c * 50) % 256) as f32 / 255.0)).collect();
        let of = |f: &dyn Fn()| {
            let run = |_| {
                let t = Instant::now();
                f();
                t.elapsed().as_secs_f64() * 1e9 / (w * h) as f64
            };
            (0..7).map(run).fold(f64::MAX, f64::min)
        };
        let each = of(&|| {
            for c in 0..4 {
                let one: Vec<f32> = own.iter().map(|p| p[c]).collect();
                std::hint::black_box(box_blur(&one, w, h, 40, 3));
            }
        });
        let at_once = of(&|| {
            let mut px = own.clone();
            mix::blur_pixels(&mut px, w, 40, 3);
            std::hint::black_box(px);
        });
        let threads = rayon::current_num_threads();
        eprintln!("LAG a wide blur on {threads} threads: {at_once:.2} ns a pixel, {each:.2} each channel on its own");
        assert!(at_once * 1.3 < each, "{at_once:.2} ns a pixel, {each:.2} each channel on its own");
    }

    /// A pen's frames: each three dabs kept and a tail of the next two shown.
    fn frames(n: usize, radius: f32, step: f32) -> Vec<(Vec<Dab>, Vec<Dab>)> {
        let at = |k: usize| dab(radius + 40.0 + k as f32 * step, radius + 90.0 + (k as f32 * 0.2).sin() * 80.0, radius);
        (0..n).map(|k| ((k * 3..k * 3 + 3).map(at).collect(), (k * 3 + 3..k * 3 + 5).map(at).collect())).collect()
    }

    #[test]
    fn a_wide_brush_goes_over_what_it_changes_alone() {
        // a 1200 px brush, a dab each 24 px, 20 frames: the pixels its dabs lie on and the pixels of the
        // layer under each frame's, against those gone over
        let layer = Raster::new(3000, 1500);
        let frames = frames(20, 600.0, 24.0);
        let mut soft = pen(100.0, AntiAliasing::Middle);
        soft.tip.hardness = 60.0;
        for (name, s, stamped, shown) in
            [("hard", pen(100.0, AntiAliasing::Middle), 0.2, 0.3), ("soft", soft, 0.6, 0.65)]
        {
            let mut p = StrokePaint::new(&layer, &s, red(), 1);
            let mut target = layer.clone();
            let (mut under, mut laid) = (0u64, 0u64);
            for (kept, tail) in &frames {
                let area =
                    |d: &Dab| IRect::around(Vec2::new(d.x, d.y), p.look.shape(d).reach()).intersect(layer.bounds());
                let px = |r: IRect| u64::from(r.width()) * u64::from(r.height());
                under += kept.iter().chain(tail).map(|d| px(area(d))).sum::<u64>();
                laid += px(kept.iter().chain(tail).fold(IRect::EMPTY, |all, d| all.union(area(d))));
                p.add(kept);
                p.flush_with_tail(tail, &mut target);
            }
            let work = p.work();
            eprintln!(
                "LAG a {name} 1200 px brush: its dabs lie on {under} px, {} gone over; frames of {laid} px, {} laid",
                work.stamped, work.shown
            );
            let share = |a: u64, b: u64| a as f64 / b as f64;
            assert!(share(work.stamped, under) <= stamped, "{name}: {} of {under}", work.stamped);
            assert!(share(work.shown, laid) <= shown, "{name}: {} of {laid}", work.shown);
        }
    }

    #[test]
    fn a_wide_smear_picks_up_what_all_its_pixels_hold() {
        // dots and lines of ink on clear and on white, every 4, 8 and 10 pixels: what is picked up against the
        // pixels one by one, and one pixel in four (as narrower dabs look) against them
        let (mut off, mut fourth) = (0.0f64, 0.0f64);
        for pitch in [4u32, 8, 10] {
            for kind in 0..3 {
                let mut layer = Raster::new(1300, 1300);
                for (x, y) in (0..1300u32).flat_map(|y| (0..1300u32).map(move |x| (x, y))) {
                    let ink = x % pitch < pitch / 2 && (kind == 1 || y % pitch < pitch / 2);
                    let ground = if kind == 2 { [255; 4] } else { [0; 4] };
                    layer.set_pixel(x, y, if ink { [10, 20, 60, 255] } else { ground });
                }
                let p = StrokePaint::new(&layer, &pen(100.0, AntiAliasing::Middle), red(), 1);
                // (the last one past the canvas's edges)
                for (at, radius) in [(650.0, 300.0), (651.3, 600.0), (800.4, 900.0)] {
                    let d = Dab { thickness: 0.8, angle: 0.5, ..dab(at, 1290.0 - at, radius) };
                    let shape = Look::picking(p.look.shape(&d), 1);
                    let (mut sum, mut weight) = ([0.0f64; 4], 0.0f64);
                    for (x, y) in (0..1300u32).flat_map(|y| (0..1300u32).map(move |x| (x, y))) {
                        let c = f64::from(shape.coverage(x as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y));
                        if c > 0.0 {
                            sum.iter_mut().zip(layer.pixel(x, y)).for_each(|(s, v)| *s += f64::from(v) * c);
                            weight += c;
                        }
                    }
                    let most = |a: Px| {
                        a.iter().zip(sum).fold(0.0, |m, (a, s)| f64::max(m, (f64::from(*a) * 255.0 - s / weight).abs()))
                    };
                    off = off.max(most(mix::average_of_all(&layer, &shape, &d)));
                    fourth = fourth.max(most(mix::average(&layer, &shape, &d, 2, |_, _| None).0));
                }
            }
        }
        eprintln!("LOOK a wide smear on screentones: {off:.4} levels off all the pixels; one in four {fourth:.1} off");
        assert!(off <= 0.01, "{off}");
        // and the brush lays what it picked up so
        let mut layer = Raster::new(1300, 1300);
        for (x, y) in (0..1300u32).flat_map(|y| (0..1300u32).map(move |x| (x, y))) {
            layer.set_pixel(x, y, if x % 10 < 5 && y % 10 < 5 { [0, 0, 0, 255] } else { [255; 4] });
        }
        let mut s = pen(100.0, AntiAliasing::Middle);
        s.ink.mixing = ColourMixing::Smear;
        let d = Dab { paint_amount: 0.0, ..dab(650.0, 650.0, 600.0) };
        StrokePaint::new(&layer, &s, red(), 1).paint(&[d], &mut layer);
        let grey = layer.pixel(650, 650);
        assert!(grey[..3].iter().all(|c| c.abs_diff(191) <= 1), "{grey:?}");
    }

    /// What a wide brush reads of a layer held packed is what it reads of it open, and leaves it packed.
    #[test]
    fn a_packed_layer_is_picked_up_as_an_open_one_and_stays_packed() {
        let mut open = Raster::new(700, 500);
        for (x, y) in (0..500u32).flat_map(|y| (0..700u32).map(move |x| (x, y))).filter(|(x, _)| x / TILE != 3) {
            open.set_pixel(x, y, [(x % TILE) as u8, (y % TILE) as u8, 9, 255 - (x % TILE) as u8]);
        }
        let mut packed = open.clone();
        packed.pack();
        let (cols, rows) = open.grid();
        let at: Vec<(u32, u32)> = (0..rows).flat_map(|ty| (0..cols).map(move |tx| (tx, ty))).collect();
        let still = |r: &Raster| at.iter().filter(|at| r.tile(at.0, at.1).is_some_and(|t| !t.px.is_open())).count();
        assert_eq!((still(&open), still(&packed)), (0, (cols as usize - 1) * rows as usize));
        for q in [2, 4, 8] {
            let (a, b) = (mix::Averages::new(&open, q), mix::Averages::new(&packed, q));
            assert!(at.iter().all(|&(tx, ty)| a.tile(&open, tx, ty) == b.tile(&packed, tx, ty)), "{q}");
        }
        let mut s = pen(100.0, AntiAliasing::Middle);
        s.ink.mixing = ColourMixing::Smear;
        let p = StrokePaint::new(&open, &s, red(), 1);
        let d = Dab { paint_amount: 0.0, ..dab(350.0, 250.0, 300.0) };
        let shape = Look::picking(p.look.shape(&d), 1);
        let seen = [&open, &packed].map(|r| mix::average_of_all(r, &shape, &d));
        assert!(seen[0] == seen[1] && seen[0][3] > 0.5, "{seen:?}");
        assert_eq!(still(&packed), (cols as usize - 1) * rows as usize);
        // and painted on it comes out the same
        let painted = [open, packed].map(|layer| {
            let mut to = layer.clone();
            let next = Dab { paint_amount: 0.0, ..dab(380.0, 260.0, 300.0) };
            StrokePaint::new(&layer, &s, red(), 1).paint(&[d, next], &mut to);
            assert!(to != layer);
            to
        });
        assert!(painted[0] == painted[1]);
    }

    #[test]
    fn dabs_hold_little_memory_while_they_wait() {
        // a brush held by the reference layers' lines, a long line of it laid at one go: each dab keeps which
        // pixels it may paint
        let mut lines = Raster::new(2600, 1400);
        (0..1400).for_each(|y| lines.set_pixel(1290, y, [0, 0, 0, 255]));
        let s = pen(100.0, AntiAliasing::Middle);
        let dabs: Vec<Dab> = (0..500).map(|k| dab(700.0 + k as f32, 700.0, 600.0)).collect();
        let layer = Raster::new(2600, 1400);
        let lay = |each: usize| {
            let mut target = layer.clone();
            let mut p = StrokePaint::new(&layer, &s, red(), 1);
            p.hold(Some(fence(&lines)));
            for some in dabs.chunks(each) {
                p.paint(some, &mut target);
            }
            (p.work().waited, target)
        };
        let ((once, a), (_, b)) = (lay(500), lay(50));
        assert_eq!(apart(&a, &b), 0);
        assert_eq!((a.pixel(1289, 700)[3], a.pixel(1291, 700)[3]), (255, 0));
        // a wide one of the running colour: each the blurred picture under it; its tail too
        let s = {
            let mut s = pen(100.0, AntiAliasing::Middle);
            s.ink.mixing = ColourMixing::RunningColour;
            s.ink.colour_stretch = 40.0;
            s
        };
        let dabs: Vec<Dab> = (0..18)
            .map(|k| Dab {
                paint_amount: 0.5,
                paint_density: 0.6,
                blur: 20.0,
                ..dab(600.0 + k as f32 * 9.0, 700.0, 500.0)
            })
            .collect();
        let mut target = layer.clone();
        let mut p = StrokePaint::new(&layer, &s, red(), 1);
        p.add(&dabs[..10]);
        p.flush_with_tail(&dabs[10..], &mut target);
        let running = p.work().waited;
        eprintln!(
            "LAG dabs waiting hold {} MB at the most held by lines, {} MB of the running colour",
            once >> 20,
            running >> 20
        );
        // (the last one may go past it: 1000 x 1000 pixels of 16 bytes)
        assert!(once <= (WAITING_MOST + (1 << 20)) as u64, "{once}");
        assert!(running <= (WAITING_MOST + (17 << 20)) as u64, "{running}");
        // and what they are taken to hold is what they do
        for blur in [0.0, 20.0, 60.0, 130.0, 260.0] {
            let area = IRect::new(600, 350, 1400, 1050);
            let Paint::Each(r) = p.paint_of(&Dab { blur, ..dabs[0] }, area) else { panic!("{blur}") };
            let (held, told) = (r.prepare(&p.look) as usize * size_of::<Px>(), r.bytes());
            assert!(held <= told && told <= held * 5 / 4 + 1024, "{blur}: {held} {told}");
        }
    }

    #[test]
    fn dabs_are_only_noted_until_the_layer_is_next_shown() {
        let mut layer = Raster::new(1300, 900);
        let flat = pen(100.0, AntiAliasing::None);
        StrokePaint::new(&layer, &flat, Rgba::BLACK, 1).paint(&[dab(650.0, 450.0, 900.0)], &mut layer);
        let mut s = pen(100.0, AntiAliasing::Middle);
        s.ink.mixing = ColourMixing::RunningColour;
        s.ink.colour_stretch = 40.0;
        let at = |k: usize| Dab {
            colour: red(),
            paint_amount: 0.5,
            paint_density: 0.6,
            blur: 20.0,
            ..dab(420.0 + k as f32 * 30.0, 450.0, 350.0)
        };
        let dabs: Vec<Dab> = (0..12).map(at).collect();
        // a wide running colour, the blurred picture under each dab 7 MB: more of them than may hold it at once
        // wait, and nothing is worked out for them
        let mut once = layer.clone();
        let mut p = StrokePaint::new(&layer, &s, red(), 1);
        assert!(p.add(&dabs));
        assert_eq!((p.work(), p.waits()), (Work::default(), 12));
        p.flush(&mut once);
        assert!(p.work().stamped > 0 && p.waits() == 0);
        assert!(!p.add(&[dab(-400.0, 100.0, 50.0)]));
        // a frame with no time at all lays one of them; the tail waits with the others, and the frame that lays
        // the last of them shows it too: what a pen at rest leaves on the screen is all there
        let mut parts = layer.clone();
        let mut p = StrokePaint::new(&layer, &s, red(), 1);
        let (kept, tail) = dabs.split_at(10);
        let mut rests = layer.clone();
        let mut at_once = StrokePaint::new(&layer, &s, red(), 1);
        at_once.add(kept);
        at_once.flush_with_tail(tail, &mut rests);
        assert!(rests.pixel(1080, 450) != layer.pixel(1080, 450));
        p.add(kept);
        for left in (0..10).rev() {
            p.flush_within(tail, Duration::ZERO, &mut parts);
            assert_eq!(p.waits(), left);
            // (only the tail's last dab reaches this far)
            assert_eq!(parts.pixel(1080, 450) != layer.pixel(1080, 450), left == 0, "{left}");
        }
        assert_eq!(apart(&parts, &rests), 0);
        // and in the end it is the stroke laid at one go
        p.add(tail);
        p.finish(&mut parts);
        assert_eq!(apart(&parts, &once), 0);
    }

    #[test]
    fn work_that_falls_over_takes_none_of_the_picture_with_it() {
        let mut layer = Raster::new(1300, 900);
        let flat = pen(100.0, AntiAliasing::None);
        StrokePaint::new(&layer, &flat, Rgba::BLACK, 1).paint(&[dab(650.0, 450.0, 900.0)], &mut layer);
        let (cols, rows) = layer.grid();
        let mut edged = flat.clone();
        edged.water_edge.on = true;
        for (name, s) in [("plain", flat), ("edged", edged)] {
            let mut shown = layer.clone();
            let mut p = StrokePaint::new(&layer, &s, red(), 1);
            p.look.falls = Some((6 * cols + 9) as usize);
            p.add(&[dab(600.0, 400.0, 350.0)]);
            let stamp = shown.stamp();
            let fell = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.flush(&mut shown)));
            assert!(fell.is_err(), "{name}");
            // every tile is there, as it was or painted, and those that may have changed say so
            for (tx, ty) in (0..rows).flat_map(|ty| (0..cols).map(move |tx| (tx, ty))) {
                let tile = shown.tile(tx, ty).unwrap_or_else(|| panic!("{name}: tile {tx}, {ty} is gone"));
                assert!(tile.pixels()[0][3] == 255, "{name}: {tx}, {ty}");
            }
            assert!(shown.stamp() != stamp);
            // it can be laid again
            p.look.falls = None;
            p.redo(&[dab(600.0, 400.0, 350.0)], &mut shown);
            let mut once = layer.clone();
            StrokePaint::new(&layer, &s, red(), 1).paint(&[dab(600.0, 400.0, 350.0)], &mut once);
            assert_eq!(apart(&shown, &once), 0, "{name}");
        }
    }

    #[test]
    fn a_wide_colour_mixing_brush_looks_at_few_pixels_for_its_paint() {
        // a 1200 px brush, a dab each 24 px: one pixel in 64 under each dab tells what it picks up, and one
        // square of 16 pixels the running colour's blurred picture
        let mut layer = Raster::new(3000, 1500);
        let flat = pen(100.0, AntiAliasing::None);
        StrokePaint::new(&layer, &flat, red(), 1).paint(&[dab(1500.0, 750.0, 1700.0)], &mut layer);
        for (mixing, blur, most) in [(ColourMixing::Blend, 0.0, 0.025), (ColourMixing::RunningColour, 120.0, 0.16)] {
            let mut s = pen(100.0, AntiAliasing::Middle);
            s.ink.mixing = mixing;
            s.ink.colour_stretch = 40.0;
            let mut p = StrokePaint::new(&layer, &s, red(), 1);
            let mut target = layer.clone();
            let mut under = 0.0;
            for (kept, tail) in frames(8, 600.0, 24.0) {
                let paints = |d: &Dab| Dab { paint_amount: 0.5, paint_density: 0.6, blur, ..*d };
                let (kept, tail): (Vec<Dab>, Vec<Dab>) =
                    (kept.iter().map(paints).collect(), tail.iter().map(paints).collect());
                under += (kept.len() + tail.len()) as f64 * 1200.0 * 1200.0;
                p.add(&kept);
                p.flush_with_tail(&tail, &mut target);
            }
            let share = p.work().looked as f64 / under;
            eprintln!("LAG {mixing:?}, 1200 px: {share:.3} of the pixels under its dabs looked at for its paint");
            assert!(share <= most, "{mixing:?}: {share}");
        }
    }

    #[test]
    fn a_frame_that_changes_nothing_leaves_the_layer_its_tiles() {
        // the same tail shown again, and dabs on paint laid whole already
        let mut layer = Raster::new(900, 700);
        let s = pen(100.0, AntiAliasing::Middle);
        let mut p = StrokePaint::new(&layer, &s, red(), 1);
        let tail = [dab(560.0, 350.0, 200.0)];
        p.add(&[dab(300.0, 350.0, 200.0)]);
        p.flush_with_tail(&tail, &mut layer);
        let stamp = layer.stamp();
        p.flush_with_tail(&tail, &mut layer);
        assert_eq!(layer.stamp(), stamp);
        p.add(&[dab(300.0, 350.0, 100.0)]);
        let before = p.work();
        p.flush_with_tail(&tail, &mut layer);
        assert_eq!(layer.stamp(), stamp);
        assert!(p.work().stamped - before.stamped < 8 * 200 * 200, "{:?} {before:?}", p.work());
        // and the tail gone, its tiles are the layer's own again
        p.flush(&mut layer);
        assert_eq!(layer.pixel(740, 350), [0; 4]);
        assert!(layer.tile(700 / 64, 5).is_none());
        assert_eq!(layer.pixel(300, 350), [255, 0, 0, 255]);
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
                    ribbon: (k % 14 == 10).then_some(piece(6.0, radius)),
                    ..dab(-60.0 + f * 27.0, 350.0 + (f * 0.6).sin() * 300.0, radius)
                }
            })
            .collect();
        assert!(dabs.iter().any(|d| {
            let r = (d.radius * 2.0) as u64;
            r * r >= SPREAD_PX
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
            let mut pixels = Reference::of(&tiles);
            let mut copies = None;
            for (k, d) in dabs.iter().enumerate() {
                // (one by one, and several at a time)
                tiles.take(d, &layer);
                pixels.add(d, &layer);
                if k % 5 < 2 {
                    tiles.settle();
                }
                // a copy (the shown tail's) shares the tiles until they change
                if k == 16 {
                    tiles.settle();
                    copies = Some((tiles.clone(), pixels.clone()));
                }
            }
            tiles.settle();
            assert!(same_numbers(&tiles, &pixels), "{n} {held}");
            let (tiles_copy, pixels_copy) = copies.unwrap_or_else(|| panic!("{n}"));
            assert!(same_numbers(&tiles_copy, &pixels_copy), "{n} {held}");
            assert!(!same_numbers(&tiles_copy, &pixels), "{n} {held}");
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
                for frame in dabs.chunks(6) {
                    let (kept, tail) = frame.split_at(4);
                    p.add(kept);
                    p.flush_with_tail(tail, &mut layer);
                    // (the tail as shown keeps to it too)
                    assert!(p.fence().is_none() || most(&layer).is_none_or(|x| x < 100), "{name}: {:?}", most(&layer));
                    p.add(tail);
                }
                p.finish(&mut layer);
                // laid again from the start: as at one go
                let drawn = layer.clone();
                p.redo(&dabs, &mut layer);
                p.finish(&mut layer);
                let mut once = Raster::new(200, 100);
                let mut q = StrokePaint::new(&once, s, red(), 3);
                q.hold(p.fence().cloned());
                q.paint(&dabs, &mut once);
                q.finish(&mut once);
                assert_eq!(apart(&layer, &once), 0, "{name}");
                // (as it was drawn, the smear picked up what the layer showed)
                if s.ink.mixing != ColourMixing::Smear {
                    assert_eq!(apart(&drawn, &once), 0, "{name}");
                }
                most(&drawn)
            };
            assert_eq!(lay(Some(fence(&lines))), Some(99), "{name}");
            assert!(lay(None) > Some(104), "{name}");
        }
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
            for k in (0..36).step_by(4) {
                p.add(&dabs[k..k + 4]);
                p.flush_with_tail(&dabs[k + 4..(k + 6).min(36)], &mut layer);
            }
            p.finish(&mut layer);
            assert_eq!(apart(&layer, &once), 0, "{n}");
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
        let strip = Dab { ribbon: Some(piece(8.0, 15.0)), ..blot };
        StrokePaint::new(&layer, &s, Rgba::BLACK, 1).paint(&[strip], &mut layer);
        assert!(layer.pixel(46, 50)[3] > 200);
        assert_eq!((layer.pixel(51, 50)[3], layer.pixel(40, 50)[3]), (0, 0));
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
