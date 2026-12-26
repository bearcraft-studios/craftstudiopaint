//! A stroke worked at a lower quality ("Speed and Quality"): painted on a picture of larger cells, which
//! is stretched smoothly over the layer.
//!
//! Known: at the low quality a stroke stands on cells of four canvas pixels a side, stretched between
//! their middles, whatever the brush's size, and stays as rough once it is drawn (measured on a 10 px
//! pen's strokes); the brushes that mix colours take the setting only when they smear (the manual).
//! GUESS: the medium quality's cells (two pixels a side); a stroke without anti-aliasing shows its cells
//! as they are; the automatic quality is the high one: the reference says it goes by the brush's size and
//! settings, not from where on, and at 10 px it is as fine.

use std::cell::RefCell;
use std::sync::Arc;
use std::time::Instant;

use super::planes::{Grid, Held, Place, SIDE, opened, part_mut};
use super::{Has, Job, Look, SPREAD_PX, StrokePaint, TILE_PX, Work, each, stamped, told};
use crate::colour::Rgba;
use crate::geom::IRect;
use crate::raster::Raster;
use crate::rows::{Four, ROW};
use crate::stroke::{Dab, SprayDisc};
use crate::subtool::{AntiAliasing, BlendMode, BrushSettings, ColourMixing, Length, Quality, Texture};

/// The stroke on its larger cells.
#[derive(Clone, Debug)]
pub(super) struct Coarse {
    /// A cell's side, canvas pixels.
    side: i32,
    /// The stroke painted by itself on `picture`, a cell to its pixel, at its opacity.
    stroke: StrokePaint,
    picture: Raster,
    /// The picture as the layer shows it: only what differs is stretched again (none: not known).
    laid: Option<Raster>,
    /// The layer's pixels worked out so far.
    shown: u64,
}

/// The side of a cell at `quality`, canvas pixels.
fn side_of(quality: Quality) -> i32 {
    match quality {
        Quality::High | Quality::Automatic => 1,
        Quality::Medium => 2,
        Quality::Low => 4,
    }
}

thread_local! {
    /// The numbers of the tile a thread stretches the cells over.
    static STRETCHED: RefCell<Held> = RefCell::default();
}

impl Look {
    /// How the stroke's own picture goes over the layer: as a stroke of that coverage and those colours, its
    /// opacity, papers, second brush and watercolour edge in them already. (`plain`: the brush's colour is the
    /// only one.)
    fn over(&self, plain: bool) -> Look {
        let mut s = self.s.clone();
        s.texture = Texture::none();
        (s.dual.on, s.water_edge.on) = (false, false);
        let has = Has { alpha: true, colours: !plain, cap: true, ..Has::default() };
        Look { s, has, dual_rgb: false, paper: None, dual_paper: None, ..self.clone() }
    }
}

impl Coarse {
    /// None where the stroke is worked pixel by pixel.
    pub fn new(before: &Raster, settings: &BrushSettings, colour: Rgba, seed: u32) -> Option<Box<Coarse>> {
        let side = side_of(settings.quality);
        if side <= 1 || settings.ink.mixing.paints_directly() {
            return None;
        }
        let k = 1.0 / side as f32;
        let mut s = settings.clone();
        s.quality = Quality::High;
        // laid by itself: how it goes over the layer is worked out for each of its pixels
        s.ink.blend = BlendMode::Normal;
        if s.ink.mixing == ColourMixing::Smear {
            // (each dab comes with the colour it smeared)
            s.ink.mixing = ColourMixing::None;
            s.jitter.per_dab = true;
        }
        s.water_edge.width = Length::px(s.water_edge.width.pixels() * k);
        s.water_edge.blur = Length::px(s.water_edge.blur.pixels() * k);
        for texture in [&mut s.texture, &mut s.dual.texture] {
            texture.scale = (texture.scale * k).max(0.2);
        }
        let picture = Raster::new(before.width().div_ceil(side as u32), before.height().div_ceil(side as u32));
        let stroke = StrokePaint::new(&picture, &s, colour, seed);
        Some(Box::new(Coarse { side, stroke, laid: Some(picture.clone()), picture, shown: 0 }))
    }

    /// See [`StrokePaint::work`].
    pub fn work(&self) -> Work {
        Work { shown: self.shown, ..self.stroke.work() }
    }

    pub fn stroke(&self) -> &StrokePaint {
        &self.stroke
    }

    pub fn cap_each_pixel(&mut self) {
        self.stroke.cap_each_pixel();
    }

    /// The canvas pixels `cells` show on: they reach half a cell further, to the next one's middle.
    pub fn fine(&self, cells: IRect) -> IRect {
        if cells.is_empty() {
            return IRect::EMPTY;
        }
        let s = self.side;
        IRect::new((cells.x0 - 1) * s, (cells.y0 - 1) * s, (cells.x1 + 1) * s, (cells.y1 + 1) * s)
    }

    /// `dabs` on the cells; smearing ones with the colour they take from `layer`. (`look`, here and below: that
    /// of the stroke this one works for.)
    fn on_cells(&self, look: &Look, dabs: &[Dab], layer: &Raster) -> Vec<Dab> {
        let k = 1.0 / self.side as f32;
        let on_cells = |dab: &Dab| {
            let [r, g, b] = look.dab_colour(dab, layer);
            Dab {
                x: dab.x * k,
                y: dab.y * k,
                radius: dab.radius * k,
                blur: dab.blur * k,
                dx: dab.dx * k,
                dy: dab.dy * k,
                colour: Rgba { r, g, b, ..dab.colour },
                ribbon: dab.ribbon.map(|r| r.scaled(k)),
                spray: dab.spray.map(|s| SprayDisc { x: s.x * k, y: s.y * k, radius: s.radius * k }),
                ..*dab
            }
        };
        dabs.iter().map(on_cells).collect()
    }

    /// [`StrokePaint::flush_with_tail`], `dabs` those that came since the last time.
    pub fn flush(&mut self, look: &Look, dabs: &[Dab], tail: &[Dab], layer: &mut Raster) -> IRect {
        self.stroke.add(&self.on_cells(look, dabs, layer));
        let mut region = IRect::EMPTY;
        if look.s.ink.mixing == ColourMixing::Smear && !tail.is_empty() {
            // (the tail picks up what the layer shows)
            let cells = self.stroke.flush(&mut self.picture);
            region = self.lay(look, cells, layer);
        }
        let tail = self.on_cells(look, tail, layer);
        let cells = self.stroke.flush_with_tail(&tail, &mut self.picture);
        region.union(self.lay(look, cells, layer))
    }

    /// [`StrokePaint::redo`].
    pub fn redo(&mut self, look: &Look, dabs: &[Dab], layer: &mut Raster) -> IRect {
        let old = self.stroke.redo(&[], &mut self.picture);
        if look.s.ink.mixing == ColourMixing::Smear {
            // (it picks up what the layer shows: none of what is taken away)
            self.lay(look, old, layer);
        }
        self.stroke.add(&self.on_cells(look, dabs, layer));
        let new = self.stroke.flush(&mut self.picture);
        self.lay(look, old.union(new), layer)
    }

    /// [`StrokePaint::finish`], all dabs laid.
    pub fn finish(&mut self, look: &Look, layer: &mut Raster) -> IRect {
        let cells = self.stroke.finish(&mut self.picture);
        self.lay(look, cells, layer)
    }

    /// Works the layer out where `cells` of the picture show on it and are others than it shows, from what it
    /// was before the stroke; returns those pixels.
    fn lay(&mut self, look: &Look, cells: IRect, layer: &mut Raster) -> IRect {
        let t = Instant::now();
        let region = self.fine(cells).intersect(look.before.bounds());
        let own = &self.stroke.look;
        let over = look.over(!(own.has.colours || own.dual_rgb || own.s.water_edge.on));
        let (cols, _) = look.before.grid();
        let mut jobs: Vec<Job> = look
            .before
            .tiles_in(region)
            .filter(|&at| self.may_differ(at))
            .map(|(tx, ty)| (ty * cols + tx) as usize)
            .map(|i| Job::new(i, Held::default(), layer.lend(i)))
            .collect();
        let much = jobs.len() as u64 * TILE_PX as u64 >= SPREAD_PX;
        let done = each(&mut jobs, much, |job| {
            let at = Place { grid: Grid::WHOLE, tx: job.i as u32 % cols, ty: job.i as u32 / cols };
            let window = self.window((at.tx, at.ty));
            let cells = self.picture.read_rect(window);
            if self.laid.as_ref().is_some_and(|l| l.read_rect(window) == cells) {
                return;
            }
            STRETCHED.with_borrow_mut(|held| {
                let held = self.stretch(&over, at, window, &cells, held).then_some(held);
                job.show(&over, at, held, None);
            });
        });
        for job in jobs {
            layer.hand_back(job.i, job.tile, job.changed);
            self.shown += job.work.shown;
        }
        self.laid = done.is_ok().then(|| self.picture.clone());
        told(done);
        stamped(t.elapsed());
        region
    }

    /// The cells the canvas's tile `tx`, `ty` is stretched from: those over it and one round it.
    fn window(&self, (tx, ty): (u32, u32)) -> IRect {
        let across = SIDE as i32 / self.side;
        let (x, y) = (tx as i32 * across, ty as i32 * across);
        IRect::new(x - 1, y - 1, x + across + 1, y + across + 1).intersect(self.picture.bounds())
    }

    /// Whether the cells under the canvas's tile `at` may be others than the layer shows.
    fn may_differ(&self, at: (u32, u32)) -> bool {
        let Some(laid) = &self.laid else { return true };
        self.picture.tiles_in(self.window(at)).any(|(tx, ty)| match (self.picture.tile(tx, ty), laid.tile(tx, ty)) {
            (Some(now), Some(then)) => !Arc::ptr_eq(now, then),
            (None, None) => false,
            _ => true,
        })
    }

    /// The `cells` of `window` stretched between their middles over tile `at`, as the numbers of a stroke that
    /// covers as much in their colours. False when there is no paint on them.
    fn stretch(&self, over: &Look, at: Place, window: IRect, cells: &[u8], held: &mut Held) -> bool {
        let (cells, _) = cells.as_chunks::<4>();
        if cells.iter().all(|c| c[3] == 0) {
            return false;
        }
        let side = self.side;
        // for each pixel along a side the cell before it (counted from the one round the tile) and how far on to
        // the next
        let as_they_are = over.whole || over.s.anti_aliasing == AntiAliasing::None;
        let place = |l: i32| {
            let on = (l as f32 + 0.5) / side as f32 + 0.5;
            if as_they_are { ((l / side + 1) as usize, 0.0) } else { (on as usize, on.fract()) }
        };
        let places = std::array::from_fn::<_, SIDE, _>(|l| place(l as i32));
        // each row of the cells (past the canvas's edges the edge's) stretched along it
        let on = at.rect();
        let across = SIDE / side as usize + 2;
        let cell = |tile: i32, i: usize, from: i32, to: i32| {
            ((tile / side - 1 + i as i32).clamp(from, (to - 1).max(from)) - from) as usize
        };
        // (one colour alone: how much of it is all there is to tell)
        let first = if over.has.colours { 0 } else { 3 };
        let lines: Vec<Four> = (0..across)
            .map(|j| {
                let row = cells.get(cell(on.y0, j, window.y0, window.y1) * window.width() as usize..).unwrap_or(&[]);
                let mut line: Four = [[0.0; ROW]; 4];
                for i in 0..across {
                    let Some(c) = row.get(cell(on.x0, i, window.x0, window.x1)) else { continue };
                    for (to, v) in line.iter_mut().zip(c).skip(first) {
                        if let Some(to) = to.get_mut(i) {
                            *to = f32::from(*v) / 255.0;
                        }
                    }
                }
                let mut out: Four = [[0.0; ROW]; 4];
                for (out, line) in out.iter_mut().zip(&line).skip(first) {
                    for (out, &(k, t)) in out.iter_mut().zip(&places) {
                        if let Some([from, to]) = line.get(k..).and_then(<[f32]>::first_chunk::<2>) {
                            *out = from + (to - from) * t;
                        }
                    }
                }
                out
            })
            .collect();
        // (the tile's pixels past the canvas's edges stay clear)
        let inside = |edge: u32, from: i32| (edge as i32 - from).clamp(0, SIDE as i32) as usize;
        let (wide, high) = (inside(over.before.width(), on.x0), inside(over.before.height(), on.y0));
        if !over.has.colours {
            held.colours = None;
        }
        let (alpha, cap) = (opened(&mut held.alpha, 1), opened(&mut held.cap, 1));
        let mut colours = over.has.colours.then(|| opened(&mut held.colours, 3));
        for (j, &(k, t)) in places.iter().enumerate() {
            let Some([above, below]) = lines.get(k..).and_then(<[Four]>::first_chunk::<2>) else { continue };
            for (c, (above, below)) in above.iter().zip(below).enumerate().skip(first) {
                let to = match colours.as_deref_mut() {
                    Some(colours) if c < 3 => part_mut(colours, c, 0, j, SIDE),
                    _ => part_mut(alpha, 0, 0, j, SIDE),
                };
                to.iter_mut().zip(above.iter().zip(below)).for_each(|(o, (a, b))| *o = a + (b - a) * t);
            }
            let alpha = part_mut(alpha, 0, 0, j, SIDE);
            alpha.iter_mut().skip(if j < high { wide } else { 0 }).for_each(|a| *a = 0.0);
            // (all of it stays: the opacity is in it)
            part_mut(cap, 0, 0, j, SIDE).copy_from_slice(alpha);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Selection;
    use crate::stroke::{PathPoint, lay_path};

    /// A 10 px pen, smoothed, at `quality`.
    fn pen(quality: Quality) -> BrushSettings {
        BrushSettings { quality, ..BrushSettings::round(10.0) }
    }

    /// Where a slanted, bent line across a canvas of 300 x 200 is, `t` of the way.
    fn on_line(t: f32) -> (f32, f32) {
        (40.0 + 220.0 * t, 60.0 + 70.0 * t + 14.0 * (t * 7.0).sin())
    }

    /// The line's pixel `t` of the way.
    fn pixel_on_line(r: &Raster, t: f32) -> [u8; 4] {
        let (x, y) = on_line(t);
        r.pixel(x as u32, y as u32)
    }

    /// The dabs along that line.
    fn dabs(s: &BrushSettings) -> Vec<Dab> {
        let path: Vec<PathPoint> = (0..=60)
            .map(|i| {
                let t = i as f32 / 60.0;
                let (x, y) = on_line(t);
                PathPoint {
                    x,
                    y,
                    pressure: 1.0,
                    tilt: 1.0,
                    azimuth: 0.0,
                    twist: 0.0,
                    time: f64::from(t),
                    speed: 220.0,
                    scale: 1.0,
                    opacity: 1.0,
                }
            })
            .collect();
        lay_path(s, &path, Rgba::new(0.2, 0.4, 0.8, 1.0), Rgba::WHITE, 1.0, 3)
    }

    /// The stroke of `s` over `under`, drawn at once.
    fn drawn(s: &BrushSettings, under: &Raster) -> Raster {
        let mut layer = under.clone();
        let mut p = StrokePaint::new(under, s, Rgba::new(0.2, 0.4, 0.8, 1.0), 3);
        p.paint(&dabs(s), &mut layer);
        p.finish(&mut layer);
        layer
    }

    /// The most any pixel's opacity of `r` is off what cells of `side` pixels stretched between their middles
    /// give it (a cell's own value read on from the two pixels past its middle, each way).
    fn off_cells(r: &Raster, side: i32) -> f32 {
        let a = |x: i32, y: i32| f32::from(r.pixel(x as u32, y as u32)[3]);
        let h = side / 2;
        let cell = |x: i32, y: i32| {
            let (x, y) = (x * side + h, y * side + h);
            2.25 * a(x, y) - 0.75 * (a(x + 1, y) + a(x, y + 1)) + 0.25 * a(x + 1, y + 1)
        };
        let mut most = 0.0f32;
        for y in 40..160 {
            for x in 30..270 {
                let place = |v: i32| (v as f32 + 0.5) / side as f32 - 0.5;
                let (u, v) = (place(x), place(y));
                let (cx, cy, fu, fv) = (u.floor() as i32, v.floor() as i32, u - u.floor(), v - v.floor());
                let top = cell(cx, cy) + (cell(cx + 1, cy) - cell(cx, cy)) * fu;
                let low = cell(cx, cy + 1) + (cell(cx + 1, cy + 1) - cell(cx, cy + 1)) * fu;
                most = most.max((top + (low - top) * fv - a(x, y)).abs());
            }
        }
        most
    }

    #[test]
    fn the_lower_the_quality_the_larger_the_cells_a_stroke_stands_on() {
        let clear = Raster::new(300, 200);
        let [high, medium, low, automatic] =
            [Quality::High, Quality::Medium, Quality::Low, Quality::Automatic].map(|q| drawn(&pen(q), &clear));
        assert!(automatic == high);
        // the low one's opacity is that of four-pixel cells stretched, the medium one's of cells of two
        let off = [(&low, 4), (&medium, 2), (&medium, 4), (&high, 2)].map(|(r, side)| off_cells(r, side));
        assert!(off[0] < 4.0 && off[1] < 4.0 && off[2] > 40.0 && off[3] > 40.0, "{off:?}");
        let differs = |r: &Raster| {
            let off = |i: u32| r.pixel(i % 300, i / 300)[3].abs_diff(high.pixel(i % 300, i / 300)[3]);
            (0..300 * 200).map(|i| u64::from(off(i))).sum::<u64>()
        };
        let (coarse, coarser) = (differs(&medium), differs(&low));
        assert!(coarse > 10_000 && coarser * 2 > coarse * 3, "{coarse} {coarser}");
        // about as much paint (a pen this thin loses a little of its rim), in the same colour where it is solid
        let ink = |r: &Raster| (0..300 * 200).map(|i| u64::from(r.pixel(i % 300, i / 300)[3])).sum::<u64>() as f64;
        assert!((ink(&low) / ink(&high) - 1.0).abs() < 0.15, "{}", ink(&low) / ink(&high));
        for t in [0.2, 0.5, 0.8] {
            let (fine, coarse) = (pixel_on_line(&high, t), pixel_on_line(&low, t));
            assert!(fine.iter().zip(coarse).all(|(a, b)| a.abs_diff(b) <= 16), "{fine:?} {coarse:?}");
        }
    }

    #[test]
    fn a_coarse_stroke_drawn_frame_by_frame_is_the_one_drawn_at_once() {
        let mut under = Raster::new(300, 200);
        for i in 0..300 * 200 {
            under.set_pixel(i % 300, i / 300, [(i % 200) as u8, 90, 40, 220]);
        }
        let mut paper = pen(Quality::Low);
        paper.water_edge.on = true;
        paper.water_edge.after_stroke = true;
        let mut multiply = pen(Quality::Low);
        multiply.ink.blend = BlendMode::Multiply;
        for s in [pen(Quality::Low), pen(Quality::Medium), paper, multiply] {
            let whole = drawn(&s, &under);
            assert!(whole != under);
            let dabs = dabs(&s);
            let (mut layer, mut p) = (under.clone(), StrokePaint::new(&under, &s, Rgba::new(0.2, 0.4, 0.8, 1.0), 3));
            for (k, some) in dabs.chunks(7).enumerate() {
                p.add(some);
                // a tail shown and gone again
                let tail = dabs.get(k * 7 + 7..(k * 7 + 19).min(dabs.len())).unwrap_or(&[]);
                let region = p.flush_with_tail(tail, &mut layer);
                assert_eq!(p.touched().union(region), p.touched());
            }
            p.finish(&mut layer);
            assert!(layer == whole);
            // and drawn anew with other dabs, as its end's correction does: nothing of the first is left
            let mut p = StrokePaint::new(&under, &s, Rgba::new(0.2, 0.4, 0.8, 1.0), 3);
            let mut layer = under.clone();
            let moved: Vec<Dab> = dabs.iter().map(|d| Dab { y: d.y + 40.0, ..*d }).collect();
            p.add(&moved);
            p.flush_with_tail(&moved[..9], &mut layer);
            p.redo(&dabs, &mut layer);
            p.finish(&mut layer);
            assert!(layer == whole);
        }
    }

    #[test]
    fn a_wide_brush_goes_over_what_it_changes_alone_at_any_quality() {
        // a 1200 px brush, three dabs a frame and a tail of two, 20 frames
        let layer = Raster::new(3000, 1500);
        let of = |k: usize| Dab { x: 640.0 + 24.0 * k as f32, y: 700.0, radius: 600.0, ..dabs(&pen(Quality::High))[0] };
        let all: Vec<Dab> = (0..62).map(of).collect();
        let shown = [Quality::High, Quality::Medium, Quality::Low].map(|quality| {
            let mut p = StrokePaint::new(&layer, &pen(quality), Rgba::BLACK, 3);
            let mut to = layer.clone();
            for k in 0..20 {
                p.add(&all[3 * k..3 * k + 3]);
                p.flush_with_tail(&all[3 * k + 3..3 * k + 5], &mut to);
            }
            p.work().shown
        });
        eprintln!("LAG a 1200 px brush at a high, medium and low quality: {shown:?} px of the layer worked out");
        assert!(shown[1] > 0 && shown[2] > 0);
        assert!(shown[1] * 4 <= shown[0] * 5 && shown[2] * 4 <= shown[0] * 5, "{shown:?}");
    }

    #[test]
    fn a_coarse_stroke_keeps_to_what_holds_a_fine_one() {
        let mut under = Raster::new(300, 200);
        for i in 0..300 * 100 {
            under.set_pixel(i % 300, i / 300, [0, 0, 128, 128]);
        }
        let paint = |s: &BrushSettings, set: &dyn Fn(&mut StrokePaint)| {
            let mut layer = under.clone();
            let mut p = StrokePaint::new(&under, s, Rgba::BLACK, 3);
            set(&mut p);
            p.paint(&dabs(s), &mut layer);
            p.finish(&mut layer);
            layer
        };
        let all = || (0..200u32).flat_map(|y| (0..300u32).map(move |x| (x, y)));
        let low = pen(Quality::Low);
        // locked transparent pixels, a selection's edge, a black-and-white layer: each to the pixel
        let locked = paint(&low, &|p| p.lock_alpha(true));
        assert!(all().all(|(x, y)| locked.pixel(x, y)[3] == under.pixel(x, y)[3]) && locked != under);
        let cover = (0..300 * 200).map(|i| if i % 300 < 151 { 255 } else { 0 }).collect();
        let selection = Selection::from_cover(300, 200, cover).unwrap();
        let selected = paint(&low, &|p| p.select(Some(selection.clone())));
        assert!(all().filter(|(x, _)| *x >= 151).all(|(x, y)| selected.pixel(x, y) == under.pixel(x, y)));
        assert!(selected != under);
        let whole = paint(&low, &|p| p.whole_pixels(true));
        assert!(all().filter(|(_, y)| *y >= 100).all(|(x, y)| matches!(whole.pixel(x, y)[3], 0 | 255)));
        // without anti-aliasing the cells show as they are
        let hard = BrushSettings { anti_aliasing: AntiAliasing::None, ..low.clone() };
        let hard = drawn(&hard, &Raster::new(300, 200));
        assert!(all().all(|(x, y)| hard.pixel(x, y) == hard.pixel(x / 4 * 4, y / 4 * 4)));
        assert!(all().any(|(x, y)| hard.pixel(x, y)[3] == 255));
        // the blending mode goes over each pixel's own colour, and an eraser erases
        let mut erase = low.clone();
        erase.ink.blend = BlendMode::Erase;
        let erased = drawn(&erase, &under);
        assert!(all().all(|(x, y)| erased.pixel(x, y)[3] <= under.pixel(x, y)[3]) && erased != under);
    }

    #[test]
    fn brushes_that_mix_colours_are_coarse_only_when_they_smear() {
        let mut under = Raster::new(300, 200);
        for i in 0..300 * 200 {
            under.set_pixel(i % 300, i / 300, if i % 300 < 150 { [255, 0, 0, 255] } else { [0, 255, 0, 255] });
        }
        let at = |mixing: ColourMixing, quality: Quality| {
            let mut s = pen(quality);
            s.ink.mixing = mixing;
            s.ink.paint_amount = 0.0;
            drawn(&s, &under)
        };
        for mixing in [ColourMixing::Blend, ColourMixing::RunningColour] {
            assert!(at(mixing, Quality::Low) == at(mixing, Quality::High), "{mixing:?}");
        }
        let (low, high) = (at(ColourMixing::Smear, Quality::Low), at(ColourMixing::Smear, Quality::High));
        assert!(low != high && low != under);
        // with no paint of its own it lays what lies under it, on either side
        let (left, right) = (pixel_on_line(&low, 0.25), pixel_on_line(&low, 0.75));
        assert!(left[0] > left[1] && right[1] > right[0], "{left:?} {right:?}");
    }

    /// A ribbon's piece is as long and as wide on larger cells, and lies where it does on fine ones.
    #[test]
    fn a_ribbons_piece_is_as_large_at_a_low_quality() {
        use crate::materials::tip::INK_BLOT;
        use crate::tip::Strip;
        let strip =
            Strip { start: (-60.0, 0.0), start_way: (0.0, 1.0), halves: (20.0, 20.0), along: (0.0, 1.0), turns: 1 };
        let under = Raster::new(200, 100);
        let laid = |quality| {
            let mut s = pen(quality);
            s.set_size_px(40.0);
            let one = Dab { x: 120.0, y: 50.0, radius: 20.0, angle: 0.0, ..dabs(&s)[0] };
            let one = Dab { picture: Some(INK_BLOT), ribbon: Some(strip), ..one };
            let mut layer = under.clone();
            let mut p = StrokePaint::new(&under, &s, Rgba::BLACK, 3);
            p.paint(&[one], &mut layer);
            p.finish(&mut layer);
            layer
        };
        let ink = |r: &Raster| (0..200 * 100).map(|i| u64::from(r.pixel(i % 200, i / 200)[3])).sum::<u64>() as f64;
        let high = laid(Quality::High);
        assert!(high.pixel(90, 50)[3] > 200);
        for low in [laid(Quality::Medium), laid(Quality::Low)] {
            assert!(low.pixel(90, 50)[3] > 200);
            assert!((ink(&low) / ink(&high) - 1.0).abs() < 0.1, "{} of {}", ink(&low), ink(&high));
            // (a cell's softness past its ends and sides, no more)
            for (x, y) in [(50, 50), (130, 50), (90, 22), (90, 78)] {
                assert_eq!(low.pixel(x, y)[3], 0, "{x}, {y}");
            }
        }
    }

    /// A paper held against each faint dab takes as much of it on larger cells, its density emphasised or not.
    /// (Of a stroke without a soft edge: that is as many cells wide as it is pixels, and the fainter a dab's
    /// edge the more of it a paper takes away.)
    #[test]
    fn a_paper_takes_as_much_of_a_faint_stroke_at_a_low_quality() {
        use crate::materials::paper;
        use crate::subtool::TextureMode;
        let clear = Raster::new(300, 200);
        for (emphasize, mode) in [false, true].into_iter().flat_map(|e| {
            [TextureMode::Subtract, TextureMode::Compare, TextureMode::Multiply].into_iter().map(move |m| (e, m))
        }) {
            let ink = |quality, papered: bool| {
                let mut s = pen(quality);
                s.set_size_px(40.0);
                s.tip.flow = 20.0;
                s.anti_aliasing = AntiAliasing::None;
                if papered {
                    let paper = Some(paper::ROUGH);
                    s.texture = Texture { paper, density: 10.0, mode, emphasize, per_dab: true, ..Texture::none() };
                }
                let r = drawn(&s, &clear);
                (0..300 * 200).map(|i| u64::from(r.pixel(i % 300, i / 300)[3])).sum::<u64>() as f64
            };
            let left = |quality| ink(quality, true) / ink(quality, false);
            let high = left(Quality::High);
            assert!((0.05..=1.0).contains(&high), "{mode:?} {emphasize}: {high}");
            for low in [left(Quality::Medium), left(Quality::Low)] {
                assert!((low - high).abs() < 0.03, "{mode:?} {emphasize}: {low} of {high}");
            }
        }
    }

    #[test]
    #[ignore = "prints what to compare"]
    fn the_qualities_timed() {
        let layer = Raster::new(2894, 4093);
        for size in [100.0, 500.0, 1500.0] {
            for quality in [Quality::High, Quality::Medium, Quality::Low] {
                let mut s = pen(quality);
                s.set_size_px(size);
                s.tip.hardness = 40.0;
                let mut p = StrokePaint::new(&layer, &s, Rgba::BLACK, 3);
                let mut to = layer.clone();
                let dab = Dab { radius: size / 2.0, ..dabs(&s)[0] };
                let t = std::time::Instant::now();
                for i in 0..20 {
                    p.add(&[Dab { x: 700.0 + 60.0 * i as f32, y: 900.0 + 90.0 * i as f32, ..dab }]);
                    if i % 4 == 3 {
                        p.flush(&mut to);
                    }
                }
                println!("{size} px, {quality:?}: 20 dabs in 5 frames {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
            }
        }
    }
}
