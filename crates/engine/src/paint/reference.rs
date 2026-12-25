//! What a stroke's pixels are, worked out one after the other over the whole canvas with none of the
//! engine's short cuts: what it is held to.

use super::mix::{
    MIXING_OPACITY_POWER, SMEAR_ALL_PAST, SPRAY_PICK_REACH, THIN_FROM, run_keep, running_amount, shown_amount,
};
use super::*;
use crate::random::pixel_hash;
use crate::subtool::{BlendMode, TextureMode};

/// How far round a mixed colour's opacity the paint goes, by the pixel.
type Paints<'a> = &'a dyn Fn(Px, f32) -> Px;

pub(super) struct Reference {
    /// The stroke held to this: its settings, and what holds its paint. Nothing is painted into it.
    own: StrokePaint,
    w: i32,
    h: i32,
    pub alpha: Vec<f32>,
    pub colours: Vec<[f32; 3]>,
    pub cap: Vec<f32>,
    pub density: Vec<f32>,
    pub dual: Vec<f32>,
    pub dual_colours: Vec<[f32; 3]>,
    pub work: Vec<Px>,
    /// Where the working copy was painted.
    worked: Vec<bool>,
    carried: Option<(Px, f32, f32)>,
    shared: Option<(SprayDisc, Px)>,
}

impl Clone for Reference {
    fn clone(&self) -> Reference {
        Reference {
            own: self.own.clone(),
            alpha: self.alpha.clone(),
            colours: self.colours.clone(),
            cap: self.cap.clone(),
            density: self.density.clone(),
            dual: self.dual.clone(),
            dual_colours: self.dual_colours.clone(),
            work: self.work.clone(),
            worked: self.worked.clone(),
            ..*self
        }
    }
}

/// `was` built up by `v`, and the paint `p` on it by `v` of `col`.
fn laid(was: f32, v: f32, darken: bool, p: &mut [f32; 3], col: [f32; 3]) -> f32 {
    let now = if darken { was.max(v) } else { was + v * (1.0 - was) };
    for (p, col) in p.iter_mut().zip(col) {
        *p = if darken { if v > was { col * now } else { *p } } else { *p * (1.0 - v) + col * v };
    }
    now
}

/// A raster's pixel as premultiplied 0..1 numbers (clear outside).
fn px_of(r: &Raster, x: i32, y: i32) -> Px {
    if x < 0 || y < 0 {
        return [0.0; 4];
    }
    r.pixel(x as u32, y as u32).map(|v| f32::from(v) / 255.0)
}

impl Reference {
    /// For the stroke `own` before its first dab.
    pub fn of(own: &StrokePaint) -> Reference {
        let before = &own.look.before;
        let (w, h) = (before.width() as i32, before.height() as i32);
        let n = (w * h) as usize;
        Reference {
            own: own.clone(),
            w,
            h,
            alpha: vec![0.0; n],
            colours: vec![[0.0; 3]; n],
            cap: vec![0.0; n],
            density: vec![0.0; n],
            dual: vec![0.0; n],
            dual_colours: vec![[0.0; 3]; n],
            work: (0..w * h).map(|i| px_of(before, i % w, i / w)).collect(),
            worked: vec![false; n],
            carried: None,
            shared: None,
        }
    }

    /// A dab's pixels and its coverage times its density at each.
    fn hits(&mut self, dab: &Dab) -> (IRect, Vec<(i32, i32, f32)>) {
        let sound = dab.x.is_finite() && dab.y.is_finite() && dab.radius.is_finite();
        if !(sound && dab.radius > 0.0 && dab.flow > 0.0) {
            return (IRect::EMPTY, Vec::new());
        }
        let shape = self.own.look.shape(dab);
        let area = IRect::around(Vec2::new(dab.x, dab.y), shape.reach()).intersect(IRect::new(0, 0, self.w, self.h));
        if area.is_empty() {
            return (area, Vec::new());
        }
        let side = self.own.side(dab, &shape);
        let look = &self.own.look;
        let paper = look.paper_of(dab.dual).filter(|_| dab.dual || look.s.texture.per_dab);
        let (s, c) = shape.angle.sin_cos();
        let mut hits = Vec::new();
        for (x, y) in (area.y0..area.y1).flat_map(|y| (area.x0..area.x1).map(move |x| (x, y))) {
            let v = shape.coverage_turned(x as f32 + 0.5 - dab.x, y as f32 + 0.5 - dab.y, s, c);
            if v <= 0.0 || side.as_ref().is_some_and(|s| !s.has(x, y)) {
                continue;
            }
            let v = match &paper {
                Some(p) => {
                    let tone = blend::PaperTone { t: p.tone(x, y), mean: p.mean, emphasized: p.emphasized };
                    let share = blend::DabShare { laid: dab.flow, before_gap: dab.flow_before_gap };
                    blend::texture_on(p.mode, v * dab.flow, tone, dab.texture_density, Some(share))
                }
                None => v * dab.flow,
            };
            hits.push((x, y, v));
        }
        (area, hits)
    }

    /// Takes a dab in (the smear reads `target`).
    pub fn add(&mut self, dab: &Dab, target: &Raster) {
        let (area, hits) = self.hits(dab);
        let has = self.own.look.has;
        if area.is_empty() || dab.dual && !has.dual {
            return;
        }
        if has.work && !dab.dual {
            self.mix(dab, area, &hits);
            return;
        }
        let s = &self.own.look.s;
        let shape = self.own.look.shape(dab);
        let (sin, cos) = shape.angle.sin_cos();
        let main = if s.ink.mixing == ColourMixing::Smear && !dab.dual {
            let brush = [dab.colour.r, dab.colour.g, dab.colour.b];
            let under = self.under(dab, |x, y| px_of(target, x, y));
            let (perceptual, correction) = (s.ink.perceptual, s.ink.brightness_correction);
            if under[3] > 0.0 {
                blend::mix(blend::straight(under), brush, dab.paint_amount, perceptual, correction)
            } else {
                brush
            }
        } else {
            [dab.colour.r, dab.colour.g, dab.colour.b]
        };
        let sub = [dab.sub.r, dab.sub.g, dab.sub.b];
        let darken = match (has.work, dab.dual) {
            (true, _) => false,
            (_, true) => s.dual.stroke.darken_tips,
            _ => s.stroke.darken_tips || dab.ribbon.is_some(),
        };
        for (x, y, v) in hits {
            let i = (y * self.w + x) as usize;
            let t = shape.tone_turned(x as f32 + 0.5 - dab.x, y as f32 + 0.5 - dab.y, sin, cos).unwrap_or(0.0);
            let col = [0, 1, 2].map(|k| main[k] + (sub[k] - main[k]) * t);
            if dab.dual {
                self.dual[i] = laid(self.dual[i], v, darken, &mut self.dual_colours[i], col);
                continue;
            }
            self.alpha[i] = laid(self.alpha[i], v, darken, &mut self.colours[i], col);
            self.cap[i] = build_held(self.cap[i], v, dab.opacity, darken);
            self.density[i] = self.density[i].max(dab.texture_density);
        }
    }

    /// The average of `px` under the dab, weighted by its shape.
    fn under(&self, dab: &Dab, px: impl Fn(i32, i32) -> Px) -> Px {
        let shape = Shape { picture: None, hardness: 1.0, edge: 1.0, slice: None, ..self.own.look.shape(dab) };
        let area = IRect::around(Vec2::new(dab.x, dab.y), shape.reach()).intersect(IRect::new(0, 0, self.w, self.h));
        // (every other pixel of a big dab, as the engine looks; all of a wide one's: every other one meets a
        // screentone's dots too often or too seldom, up to 9 levels off; the many sums kept finely)
        let wide = match self.own.look.s.ink.mixing {
            ColourMixing::Smear => dab.radius > SMEAR_ALL_PAST,
            _ => dab.radius >= THIN_FROM,
        };
        let step = if dab.radius > 24.0 && !wide { 2 } else { 1 };
        let (mut sum, mut w) = ([0.0f32; 4], 0.0f32);
        let (mut all, mut whole) = ([0.0f64; 4], 0.0f64);
        for y in (area.y0..area.y1).step_by(step) {
            if wide {
                all.iter_mut().zip(std::mem::take(&mut sum)).for_each(|(a, s)| *a += f64::from(s));
                whole += f64::from(std::mem::take(&mut w));
            }
            for x in (area.x0..area.x1).step_by(step) {
                let c = shape.coverage(x as f32 + 0.5 - dab.x, y as f32 + 0.5 - dab.y);
                if c > 0.0 {
                    sum.iter_mut().zip(px(x, y)).for_each(|(s, v)| *s += v * c);
                    w += c;
                }
            }
        }
        if wide {
            all.iter_mut().zip(sum).for_each(|(a, s)| *a += f64::from(s));
            whole += f64::from(w);
            return if whole > 0.0 { all.map(|a| (a / whole) as f32) } else { [0.0; 4] };
        }
        if w > 0.0 { sum.map(|v| v / w) } else { [0.0; 4] }
    }

    fn mix(&mut self, dab: &Dab, area: IRect, hits: &[(i32, i32, f32)]) {
        let look = &self.own.look;
        let (ink, dual, w) = (look.s.ink.clone(), look.s.dual.clone(), self.w);
        let brush = [dab.colour.r, dab.colour.g, dab.colour.b];
        let running = ink.mixing == ColourMixing::RunningColour;
        let stretch = (ink.colour_stretch / 100.0).clamp(0.0, 1.0);
        let amount = if running { running_amount(dab.paint_amount, stretch) } else { shown_amount(dab.paint_amount) };
        let correction = if running { 0 } else { ink.brightness_correction };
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
        let carried = match (dab.spray, self.shared) {
            (Some(d), Some((k, c))) if d == k => c,
            _ => {
                let at = dab.spray.map_or(*dab, |d| Dab {
                    x: d.x,
                    y: d.y,
                    radius: d.radius * SPRAY_PICK_REACH,
                    thickness: 1.0,
                    picture: None,
                    ..*dab
                });
                let carried = self.pick_up(&at, running, stretch, &paint_of);
                self.shared = dab.spray.map(|d| (d, carried));
                carried
            }
        };
        let look = &self.own.look;
        let blurred = running.then(|| self.blurred(area, dab.blur, ink.high_quality_blur));
        let darken = look.s.stroke.darken_tips;
        for &(x, y, v) in hits {
            let i = (y * w + x) as usize;
            let second = self.dual[i];
            let masks = look.has.dual && !(look.dual_rgb && dual.mode != DualMode::Normal);
            let v = if masks { blend::dual(dual.mode, v, second) } else { v };
            if v <= 0.0 {
                continue;
            }
            let dst = self.work[i];
            let mut paint = match &blurred {
                Some(b) => {
                    let under = b[((y - area.y0) * area.width() as i32 + x - area.x0) as usize];
                    paint_of(blend::lerp4(under, carried, run_keep(stretch)), 0.0)
                }
                None => carried,
            };
            if look.dual_rgb && second > 0.0 && paint[3] > 1e-6 {
                let a = paint[3];
                let [r, g, b] = self.with_second(blend::straight(paint), 1.0, i, second);
                paint = [r * a, g * a, b * a, a];
            }
            let mut k = v.clamp(0.0, 1.0);
            if darken {
                let was = self.alpha[i];
                if k <= was {
                    continue;
                }
                self.alpha[i] = k;
                k = (k - was) / (1.0 - was).max(1e-6);
            } else {
                self.alpha[i] += k * (1.0 - self.alpha[i]);
            }
            let mut out = blend::lerp4(dst, paint, k);
            if look.has.cap {
                self.cap[i] = self.cap[i].max(dab.opacity.clamp(0.0, 1.0).powf(MIXING_OPACITY_POWER));
                let limit = self.cap[i].max(dst[3]);
                if out[3] > limit && out[3] > 1e-6 {
                    let down = limit / out[3];
                    out = [out[0] * down, out[1] * down, out[2] * down, limit];
                }
            }
            self.density[i] = self.density[i].max(dab.texture_density);
            self.work[i] = out;
            self.worked[i] = true;
        }
    }

    fn pick_up(&mut self, dab: &Dab, running: bool, stretch: f32, paint_of: Paints) -> Px {
        let under = self.under(dab, |x, y| px_of(&self.own.look.before, x, y));
        let picked = if running { 0.0 } else { self.under(dab, |x, y| self.work[(y * self.w + x) as usize])[3] };
        let size = (dab.radius * 2.0).max(1.0);
        let reach = if running {
            0.48 * size * stretch / (1.0 - stretch).max(1e-4)
        } else {
            size * (0.8 + 5.2 * stretch) * (1.0 - dab.paint_amount.clamp(0.0, 1.0)).powf(1.9)
        };
        let follow = |moved: f32| if reach > 1e-3 { 1.0 - (-moved / reach).exp() } else { 1.0 };
        let carried = match self.carried {
            None if !running => blend::lerp4(under, paint_of(under, picked), follow(dab.radius)),
            None => under,
            Some((c, cx, cy)) => {
                let moved = (dab.x - cx).hypot(dab.y - cy);
                blend::lerp4(c, if running { under } else { paint_of(under, picked) }, follow(moved))
            }
        };
        self.carried = Some((carried, dab.x, dab.y));
        carried
    }

    /// The layer as it was over `area` blurred: each pass the plain average round each pixel, clear past the
    /// dab's own pixels grown by the radius.
    fn blurred(&self, area: IRect, radius: f32, high_quality: bool) -> Vec<Px> {
        let r = radius.max(0.0).round() as i32;
        let ext = grow(area, r).intersect(IRect::new(0, 0, self.w, self.h));
        let (w, h) = (ext.width() as usize, ext.height() as usize);
        let own: Vec<Px> = (ext.y0..ext.y1)
            .flat_map(|y| (ext.x0..ext.x1).map(move |x| (x, y)))
            .map(|(x, y)| px_of(&self.own.look.before, x, y))
            .collect();
        let passes = if high_quality { 3 } else { 1 };
        let blurred = [0, 1, 2, 3].map(|c| {
            box_blur(&own.iter().map(|p| p[c]).collect::<Vec<f32>>(), w, h, r as usize, if r > 0 { passes } else { 0 })
        });
        let at = |x: i32, y: i32| ((y - ext.y0) as usize) * w + (x - ext.x0) as usize;
        (area.y0..area.y1)
            .flat_map(|y| (area.x0..area.x1).map(move |x| (x, y)))
            .map(|(x, y)| [0, 1, 2, 3].map(|c: usize| blurred[c][at(x, y)]))
            .collect()
    }

    fn with_second(&self, rgb: [f32; 3], total: f32, i: usize, second: f32) -> [f32; 3] {
        let look = &self.own.look;
        if second <= 0.0 {
            return rgb;
        }
        let own = if look.has.dual_colours {
            self.dual_colours[i].map(|v| (v / second).clamp(0.0, 1.0))
        } else {
            [look.colour.r, look.colour.g, look.colour.b]
        };
        let mode = look.s.dual.mode;
        let (to, k) = if mode == DualMode::Normal {
            (own, second / (second + total * (1.0 - second)).max(1e-6))
        } else {
            (blend::dual_colour(mode, rgb, own), second)
        };
        [0, 1, 2].map(|c| rgb[c] + (to[c] - rgb[c]) * k.clamp(0.0, 1.0))
    }

    /// The watercolour edge: each pixel's share of the rim and its depth.
    fn rim(&self) -> Vec<[f32; 2]> {
        let we = &self.own.look.s.water_edge;
        let (width, soft, r) = (edge_width(we), edge_blur(we), self.own.look.edge_margin().max(1));
        let (w, h) = ((self.w + 2 * r) as usize, (self.h + 2 * r) as usize);
        let mut cover = vec![0.0f32; w * h];
        for (x, y) in (0..self.h).flat_map(|y| (0..self.w).map(move |x| (x, y))) {
            cover[(y + r) as usize * w + (x + r) as usize] = self.alpha[(y * self.w + x) as usize];
        }
        let far = distance_outside(&cover, w, h);
        let share = |(c, d): (&f32, &f32)| if *c > 0.0 { (width + 0.5 - d).clamp(0.0, 1.0) } else { 0.0 };
        let e = box_blur(&cover.iter().zip(&far).map(share).collect::<Vec<f32>>(), w, h, soft, 2);
        (0..self.h)
            .flat_map(|y| (0..self.w).map(move |x| (y + r) as usize * w + (x + r) as usize))
            .map(|i| [e[i], (far[i] / width).clamp(0.0, 1.0)])
            .collect()
    }

    /// The layer with the stroke on it.
    pub fn layer(&self, edge: bool) -> Raster {
        let rim = (edge && self.own.look.s.water_edge.on).then(|| self.rim());
        let mut out = Raster::new(self.w as u32, self.h as u32);
        for (x, y) in (0..self.h).flat_map(|y| (0..self.w).map(move |x| (x, y))) {
            let was = px_of(&self.own.look.before, x, y);
            let rim = rim.as_ref().map(|r| r[(y * self.w + x) as usize]);
            let px = if self.own.look.has.work { self.mixed(x, y, was, rim) } else { self.painted(x, y, was, rim) };
            let bytes = px.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
            if bytes != [0; 4] {
                out.set_pixel(x as u32, y as u32, bytes);
            }
        }
        out
    }

    fn paper(&self, x: i32, y: i32) -> Option<(TextureMode, blend::PaperTone)> {
        let look = &self.own.look;
        let p = look.paper_of(false).filter(|_| !look.s.texture.per_dab)?;
        Some((p.mode, blend::PaperTone { t: p.tone(x, y), mean: p.mean, emphasized: p.emphasized }))
    }

    /// An unmixed stroke's pixel.
    fn painted(&self, x: i32, y: i32, was: Px, rim: Option<[f32; 2]>) -> Px {
        let look = &self.own.look;
        let i = (y * self.w + x) as usize;
        let (mode, dual) = (look.s.ink.blend, look.s.dual.mode);
        let opacity = (look.s.ink.opacity / 100.0).clamp(0.0, 1.0);
        let (total, second) = (self.alpha[i], self.dual[i]);
        if !(total > 0.0 || look.has.dual && second > 0.0 && dual == DualMode::Normal) {
            return was;
        }
        let limit = if look.has.cap && total > 0.0 { (self.cap[i] / total).min(1.0) } else { opacity };
        let mut a = total;
        let paper = self.paper(x, y).filter(|_| total > 0.0);
        let first = paper.is_some_and(|(m, _)| matches!(m, TextureMode::ColorBurn | TextureMode::Height));
        if first {
            a *= limit;
        }
        if let Some((mode, tone)) = paper {
            a = blend::texture_on(mode, a, tone, self.density[i], None);
        }
        if !first {
            a *= limit;
        }
        let mut cover = if limit > 0.0 { (a / limit).min(1.0) } else { a };
        if look.has.dual && (!look.dual_rgb || dual == DualMode::Normal) {
            match dual {
                DualMode::Normal => {
                    a = blend::dual(dual, a, second * limit);
                    cover = blend::dual(dual, cover, second);
                }
                DualMode::Darken => {
                    a = blend::dual(dual, a, second * limit).min(limit);
                    cover = a;
                }
                mode => {
                    a = blend::dual(mode, a, second).min(limit);
                    cover = a;
                }
            }
        }
        let mut rgb = [look.colour.r, look.colour.g, look.colour.b];
        if look.has.colours && total > 0.0 {
            rgb = self.colours[i].map(|v| (v / total).clamp(0.0, 1.0));
        }
        if look.dual_rgb {
            rgb = self.with_second(rgb, total, i, second);
        }
        if let Some([e, t]) = rim.filter(|r| r[0] > 0.0) {
            (rgb, a) = water_edge(&look.s.water_edge, rgb, a, cover, e, t, edge_grain(x, y));
        }
        let noise = if mode == BlendMode::Dissolve { pixel_hash(x, y, look.seed) } else { 0.0 };
        let mut out = blend::lay(mode, was, rgb, a, opacity, noise);
        if look.lock_alpha {
            out = keep_alpha(out, was);
        }
        out = self.selected(x, y, out, was);
        if look.whole { whole_pixel(out, was) } else { out }
    }

    /// A colour-mixing stroke's pixel.
    fn mixed(&self, x: i32, y: i32, was: Px, rim: Option<[f32; 2]>) -> Px {
        let look = &self.own.look;
        let i = (y * self.w + x) as usize;
        if !self.worked[i] {
            return was;
        }
        let (mut out, mut total) = (self.work[i], self.alpha[i]);
        if let Some((mode, tone)) = self.paper(x, y).filter(|_| total > 0.0) {
            let shown = blend::texture_on(mode, total, tone, self.density[i], None);
            let share = (shown / total).max(0.0).powf(MIXING_OPACITY_POWER);
            let mixed = blend::lerp4(was, out, share);
            let a = mixed[3].clamp(0.0, 1.0);
            out = [mixed[0].clamp(0.0, a), mixed[1].clamp(0.0, a), mixed[2].clamp(0.0, a), a];
            total = (total * share).min(1.0);
        }
        if let Some([e, t]) = rim.filter(|r| r[0] > 0.0 && total > 0.0) {
            out = look.edged(out, was, total, e, t, edge_grain(x, y));
        }
        if look.lock_alpha {
            out = keep_alpha(out, was);
        }
        self.selected(x, y, out, was)
    }

    fn selected(&self, x: i32, y: i32, out: Px, was: Px) -> Px {
        self.own.look.selection.as_ref().map_or(out, |s| blend::lerp4(was, out, s.amount(x, y)))
    }
}

/// Each pixel's distance to the nearest pixel outside the stroke (coverage under a half) in a
/// `w` × `h` field of coverage; 0 outside. The exact distance between pixel centres, in two
/// passes of the lower envelope of parabolas (rows, then columns).
pub(super) fn distance_outside(cover: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut sq: Vec<f64> = cover.iter().map(|&c| if c < 0.5 { 0.0 } else { 1e12 }).collect();
    for y in 0..h {
        let line = envelope(&sq[y * w..(y + 1) * w]);
        sq[y * w..(y + 1) * w].copy_from_slice(&line);
    }
    for x in 0..w {
        let line = envelope(&(0..h).map(|y| sq[y * w + x]).collect::<Vec<f64>>());
        line.iter().enumerate().for_each(|(y, v)| sq[y * w + x] = *v);
    }
    sq.iter().map(|v| v.sqrt().min(1e6) as f32).collect()
}

/// The squared distance transform of one line `f` (0 at the sources, far elsewhere).
fn envelope(f: &[f64]) -> Vec<f64> {
    // the parabolas of the lower envelope and where each takes over
    let (mut v, mut z) = (vec![0usize], vec![f64::NEG_INFINITY]);
    for q in 1..f.len() {
        let meet = |k: usize| {
            let (qf, kf) = (q as f64, k as f64);
            ((f[q] + qf * qf) - (f[k] + kf * kf)) / (2.0 * qf - 2.0 * kf)
        };
        while v.len() > 1 && meet(v[v.len() - 1]) <= z[z.len() - 1] {
            v.pop();
            z.pop();
        }
        let s = meet(v[v.len() - 1]);
        v.push(q);
        z.push(s);
    }
    let mut k = 0;
    (0..f.len())
        .map(|q| {
            while z.get(k + 1).is_some_and(|&next| next < q as f64) {
                k += 1;
            }
            let dq = q as f64 - v[k] as f64;
            dq * dq + f[v[k]]
        })
        .collect()
}
