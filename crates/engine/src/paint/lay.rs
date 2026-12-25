//! The layer worked out from its picture before the stroke and the stroke's numbers, tile by tile, a row
//! of pixels at a time.

use std::sync::Arc;

use super::edge::Rim;
use super::planes::{Held, Place, SIDE, Slot, row};
use super::{Look, MIXING_OPACITY_POWER, edge_grain, keep_alpha, water_edge, whole_pixel};
use crate::blend::{self, Px};
use crate::random::pixel_hash;
use crate::raster::Tile;
use crate::rows::{self, Four, ROW, Row};
use crate::subtool::{BlendMode, DualMode, TextureMode};

/// A row of a layer's pixels, their bytes.
type Bytes = [[u8; 4]; ROW];
const CLEAR: Bytes = [[0; 4]; ROW];

/// Whether any of the numbers isn't 0.
fn any(r: &Row) -> bool {
    r.iter().fold(0, |any, v| any | (v.to_bits() << 1)) != 0
}

/// Pixel `i` of a row.
fn pixel(px: &Four, i: usize) -> Px {
    px.each_ref().map(|c| c.get(i).copied().unwrap_or(0.0))
}

fn put_pixel(px: &mut Four, i: usize, to: Px) {
    for (c, v) in px.iter_mut().zip(to) {
        if let Some(c) = c.get_mut(i) {
            *c = v;
        }
    }
}

/// Row `j` of a layer's tile, clear where there is none.
fn bytes_of(tile: Option<&Tile>, j: usize) -> &Bytes {
    tile.and_then(|t| t.pixels().get(j * SIDE..)).and_then(|r| r.first_chunk()).unwrap_or(&CLEAR)
}

impl Look {
    /// Tile `at` of the layer (`tile`) worked out again from its picture before the stroke and what `held`
    /// holds, with the watercolour edge's `rim` there; whether that changed it. Its memory is left alone where
    /// it stays as it was.
    pub fn show(&self, at: Place, held: &mut Held, rim: Option<&Rim>, tile: &mut Option<Arc<Tile>>) -> bool {
        let before = self.before.tile(at.tx, at.ty);
        let painted = if self.has.work { held.work.is_some() } else { held.alpha.is_some() || held.dual.is_some() };
        if !painted {
            let same = match (tile.as_ref(), before) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            };
            if !same {
                *tile = before.cloned();
            }
            return !same;
        }
        let before = before.map(Arc::as_ref);
        let tones = if self.s.texture.per_dab { None } else { self.tones(false, at, held) };
        let mut changed = false;
        let mut was = [[0.0; ROW]; 4];
        for j in 0..SIDE {
            let old = bytes_of(before, j);
            let mut now = *bytes_of(tile.as_deref(), j);
            let tones = tones.as_ref().and_then(|t| t.get(j * SIDE..)).and_then(|t| t.first_chunk());
            let differs = if self.has.work {
                let mut px: Four = [0, 1, 2, 3].map(|c| *row(&held.work, c, j));
                if self.lock_alpha || self.selection.is_some() || tones.is_some() || rim.is_some() {
                    rows::apart(old, &mut was);
                    self.mixed_row(at, held, j, tones, rim, &was, &mut px);
                }
                rows::together(&px, &mut now)
            } else if any(row(&held.alpha, 0, j)) || (self.beside() && any(row(&held.dual, 0, j))) {
                rows::apart(old, &mut was);
                let mut px = was;
                self.stroke_row(at, held, j, tones, rim, &was, &mut px);
                rows::together(&px, &mut now)
            } else {
                // no paint: the picture before the stroke as it was
                rows::put(Some(old), &mut now)
            };
            if differs {
                let tile = Arc::make_mut(tile.get_or_insert_with(|| Arc::new(Tile::transparent())));
                if let Some(to) = tile.pixels_mut().get_mut(j * SIDE..(j + 1) * SIDE) {
                    to.copy_from_slice(&now);
                }
                changed = true;
            }
        }
        changed
    }

    /// Whether the second brush lays its own shape beside the stroke.
    fn beside(&self) -> bool {
        self.has.dual && self.s.dual.mode == DualMode::Normal
    }

    /// Row `j` of a stroke's tile laid on `px` (what `was` there before it).
    fn stroke_row(
        &self,
        at: Place,
        held: &Held,
        j: usize,
        tones: Option<&Row>,
        rim: Option<&Rim>,
        was: &Four,
        px: &mut Four,
    ) {
        let mode = self.s.ink.blend;
        let opacity = (self.s.ink.opacity / 100.0).clamp(0.0, 1.0);
        let (total, second) = (row(&held.alpha, 0, j), row(&held.dual, 0, j));
        // the stroke's opacity (each pixel's strongest dab's, with dynamics) holds it (and the result
        // never passes it: measured, a stroke never passes its opacity): before the paper's colour burn
        // and height modes, which leave a faint stroke out (fitted: the wash ink's and splatter wash's
        // rows, faint where their opacity is low), after the others (fitted: the grain blender's row under
        // its compare mode); then the second brush works on what shows (measured: its modes see the
        // strengthened stroke; the bleeding ink's height mode on the held stroke)
        let mut limit = [opacity; ROW];
        if held.cap.is_some() {
            limit.iter_mut().zip(row(&held.cap, 0, j)).zip(total).for_each(|((l, c), t)| {
                let share = (c / t).min(1.0);
                *l = if *t > 0.0 { share } else { opacity };
            });
        }
        let held_to = |a: &mut Row| a.iter_mut().zip(&limit).for_each(|(a, l)| *a *= l);
        let mut a = *total;
        match (self.paper.as_ref(), tones) {
            (Some(p), Some(tones)) => {
                let first = matches!(p.mode, TextureMode::ColorBurn | TextureMode::Height);
                if first {
                    held_to(&mut a);
                }
                rows::textured(p.mode, &mut a, tones, (p.mean, p.emphasized), row(&held.density, 0, j), None);
                if !first {
                    held_to(&mut a);
                }
            }
            _ => held_to(&mut a),
        }
        // the stroke as laid before its opacity, for the watercolour edge
        let mut cover = a;
        if rim.is_some() {
            cover.iter_mut().zip(&limit).for_each(|(c, l)| *c = if *l > 0.0 { (*c / l).min(1.0) } else { *c });
        }
        // (with the second brush's colours laid, its mode works on those: only in normal mode is its shape
        // beside the main stroke's; read: a second brush of solid colours subtracted shades the stroke, it
        // doesn't take it away)
        if self.has.dual && (!self.dual_rgb || self.beside()) {
            let second_held = || {
                let mut s = *second;
                held_to(&mut s);
                s
            };
            let most = |a: &mut Row| a.iter_mut().zip(&limit).for_each(|(a, l)| *a = a.min(*l));
            match self.s.dual.mode {
                // normal: the second brush's own shape beside the main stroke, at the stroke's opacity
                DualMode::Normal => {
                    rows::dualled(DualMode::Normal, &mut a, &second_held());
                    rows::dualled(DualMode::Normal, &mut cover, second);
                }
                // darken: the second brush held by the opacity too (fitted: the splatter wash's lines fall
                // with pressure as its opacity does, 0.63 of the full pressure's ink at half)
                DualMode::Darken => {
                    rows::dualled(DualMode::Darken, &mut a, &second_held());
                    most(&mut a);
                    cover = a;
                }
                mode => {
                    rows::dualled(mode, &mut a, second);
                    most(&mut a);
                    cover = a;
                }
            }
        }
        let base = [self.colour.r, self.colour.g, self.colour.b];
        let mut rgb = base.map(|c| [c; ROW]);
        if held.colours.is_some() {
            for (k, own) in rgb.iter_mut().enumerate() {
                own.iter_mut().zip(row(&held.colours, k, j)).zip(total).for_each(|((o, c), t)| {
                    let own = (c / t).clamp(0.0, 1.0);
                    *o = if *t > 0.0 { own } else { *o };
                });
            }
        }
        let beside = self.beside();
        let painted = |i: usize| {
            let of = |r: &Row| r.get(i).is_some_and(|v| *v > 0.0);
            of(total) || (beside && of(second))
        };
        let (x0, y) = ((at.tx as usize * SIDE) as i32, (at.ty as usize * SIDE + j) as i32);
        if self.dual_rgb || rim.is_some() {
            let get = |r: &[f32], i: usize| r.get(i).copied().unwrap_or(0.0);
            for i in (0..ROW).filter(|&i| painted(i)) {
                let mut own = rgb.each_ref().map(|c| get(c, i));
                if self.dual_rgb {
                    own = self.with_second(own, get(total, i), &held.dual_colours, j * SIDE + i, get(second, i));
                }
                if let Some(rim) = rim {
                    let (e, t) = (get(&rim.within, j * SIDE + i), get(&rim.depth, j * SIDE + i));
                    if e > 0.0 {
                        let grain = edge_grain(x0 + i as i32, y);
                        let alpha;
                        (own, alpha) = water_edge(&self.s.water_edge, own, get(&a, i), get(&cover, i), e, t, grain);
                        if let Some(a) = a.get_mut(i) {
                            *a = alpha;
                        }
                    }
                }
                for (c, v) in rgb.iter_mut().zip(own) {
                    if let Some(c) = c.get_mut(i) {
                        *c = v;
                    }
                }
            }
        }
        if mode == BlendMode::Dissolve {
            for (i, a) in a.iter().enumerate() {
                let own = rgb.each_ref().map(|c| c.get(i).copied().unwrap_or(0.0));
                let noise = pixel_hash(x0 + i as i32, y, self.seed);
                put_pixel(px, i, blend::lay(mode, pixel(was, i), own, *a, opacity, noise));
            }
        } else {
            rows::lay(mode, px, &rgb, &a, opacity, ROW);
        }
        if self.lock_alpha || self.selection.is_some() || self.whole {
            for i in (0..ROW).filter(|&i| painted(i)) {
                let was = pixel(was, i);
                let mut out = pixel(px, i);
                if self.lock_alpha {
                    out = keep_alpha(out, was);
                }
                out = self.keep_outside(x0 + i as i32, y, out, was);
                if self.whole {
                    out = whole_pixel(out, was);
                }
                put_pixel(px, i, out);
            }
        }
    }

    /// Row `j` of a colour-mixing brush's tile: `px`, its working copy, as it shows over what `was` there
    /// before the stroke: through a paper over the whole stroke, with the watercolour edge, held by the
    /// layer's lock and the selection.
    fn mixed_row(
        &self,
        at: Place,
        held: &Held,
        j: usize,
        tones: Option<&Row>,
        rim: Option<&Rim>,
        was: &Four,
        px: &mut Four,
    ) {
        let (x0, y) = ((at.tx as usize * SIDE) as i32, (at.ty as usize * SIDE + j) as i32);
        let get = |r: &[f32], i: usize| r.get(i).copied().unwrap_or(0.0);
        let (laid, dense) = (row(&held.alpha, 0, j), row(&held.density, 0, j));
        for i in 0..ROW {
            let (was, mut out) = (pixel(was, i), pixel(px, i));
            let mut total = get(laid, i);
            if let (Some(p), Some(tones)) = (self.paper.as_ref().filter(|_| total > 0.0), tones) {
                // as much of the mixed paint as the paper leaves of the stroke's coverage, held as an
                // opacity holds it
                let tone = blend::PaperTone { t: get(tones, i), mean: p.mean, emphasized: p.emphasized };
                let shown = blend::texture_on(p.mode, total, tone, get(dense, i), None);
                let share = (shown / total).max(0.0).powf(MIXING_OPACITY_POWER);
                let mixed = blend::lerp4(was, out, share);
                let a = mixed[3].clamp(0.0, 1.0);
                out = [mixed[0].clamp(0.0, a), mixed[1].clamp(0.0, a), mixed[2].clamp(0.0, a), a];
                total = (total * share).min(1.0);
            }
            if let Some(rim) = rim.filter(|_| total > 0.0) {
                let (e, t) = (get(&rim.within, j * SIDE + i), get(&rim.depth, j * SIDE + i));
                if e > 0.0 {
                    out = self.edged(out, was, total, e, t, edge_grain(x0 + i as i32, y));
                }
            }
            if self.lock_alpha {
                out = keep_alpha(out, was);
            }
            put_pixel(px, i, self.keep_outside(x0 + i as i32, y, out, was));
        }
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

    /// The main stroke's colour `rgb` where it covers `total`, with the second brush's laid on it at pixel
    /// `i` of the tile, where that covers `second` (`colours`: that brush's, where they are kept): its own
    /// colour over it in normal mode, else blended with it by the mode, as far as the second brush covers
    /// (read: the two brushes' colours are blended where they overlap; the tips that come with the setting
    /// are light under dark, or the other way round).
    pub fn with_second(&self, rgb: [f32; 3], total: f32, colours: &Slot, i: usize, second: f32) -> [f32; 3] {
        if second <= 0.0 {
            return rgb;
        }
        let own = match colours.as_ref() {
            Some(c) => [0, 1, 2]
                .map(|k| c.get(k * SIDE * SIDE + i).copied().unwrap_or(0.0))
                .map(|v| (v / second).clamp(0.0, 1.0)),
            None => [self.colour.r, self.colour.g, self.colour.b],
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

    /// The watercolour edge on a colour-mixing brush's pixel `px` (premultiplied, laid over `was`, `total` of it
    /// the stroke's): the stroke's share of it darkened and strengthened as any brush's paint is in the rim
    /// ([`water_edge`]), what still shows of the layer under it left alone. GUESS: that such a brush has the
    /// edge at all, as its files set one; and that the rim lays no more paint than the brush itself carries
    /// (its density of paint), so one that only blends darkens its rim and never colours a clear layer.
    pub fn edged(&self, px: Px, was: Px, total: f32, e: f32, t: f32, grain: f32) -> Px {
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
}
