//! Foil layers: a fill layer whose mask is where metal foil would be stamped. On the canvas, in
//! exports and in what other layers see it is its flat colour; its window shows the picture as a
//! printed card, tilting, the foil catching the light ([`Card`], [`Card::draw`]).
//!
//! The look is ours: a room of soft lights worked out from the way each point of the foil faces,
//! no picture of one, drawn by the processor at the window's size so it is the same everywhere and
//! never waits for a graphics card.

use crate::colour::Rgba;
use crate::compose;
use crate::document::{Document, Layer, LayerId, LayerKind};
use crate::geom::IRect;
use crate::par;
use crate::raster::{Raster, TILE};
use crate::selection::Selection;

/// What a new foil layer is called.
pub const NAME: &str = "Foil layer";

/// How the foil is pressed: standing out of the card, flat, or pressed into it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Finish {
    EmbossedThick,
    EmbossedMedium,
    EmbossedThin,
    #[default]
    Flat,
    DebossedThin,
    DebossedMedium,
    DebossedThick,
}

impl Finish {
    /// In the list's order.
    pub const ALL: [Finish; 7] = [
        Finish::EmbossedThick,
        Finish::EmbossedMedium,
        Finish::EmbossedThin,
        Finish::Flat,
        Finish::DebossedThin,
        Finish::DebossedMedium,
        Finish::DebossedThick,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Finish::EmbossedThick => "Embossed (thick)",
            Finish::EmbossedMedium => "Embossed (medium)",
            Finish::EmbossedThin => "Embossed (thin)",
            Finish::Flat => "Flat",
            Finish::DebossedThin => "Debossed (thin)",
            Finish::DebossedMedium => "Debossed (medium)",
            Finish::DebossedThick => "Debossed (thick)",
        }
    }

    /// Its place in the list.
    pub fn index(self) -> usize {
        Finish::ALL.iter().position(|f| *f == self).unwrap_or(3)
    }

    /// As it is kept in a file: how high it stands, 3 (thick) to -3 (pressed in as deep).
    pub fn level(self) -> i64 {
        3 - self.index() as i64
    }

    /// The finish kept as `level` (one not known: flat).
    pub fn from_level(level: i64) -> Finish {
        usize::try_from(3i64.saturating_sub(level)).ok().and_then(|i| Finish::ALL.get(i)).copied().unwrap_or_default()
    }

    /// How wide its edge is (a share of the card's shorter side), how steep, and which way (none:
    /// flat).
    fn edge(self) -> Option<(f32, f32)> {
        let (wide, steep) = match self {
            Finish::EmbossedThick | Finish::DebossedThick => (0.011, 1.25),
            Finish::EmbossedMedium | Finish::DebossedMedium => (0.0065, 0.95),
            Finish::EmbossedThin | Finish::DebossedThin => (0.0035, 0.65),
            Finish::Flat => return None,
        };
        Some((wide, if self.level() > 0 { steep } else { -steep }))
    }
}

impl Layer {
    /// Whether it is a foil layer (a fill layer with a finish).
    pub fn is_foil(&self) -> bool {
        self.kind == LayerKind::Fill && self.foil.is_some()
    }
}

/// Where the foil is.
#[derive(Clone, Debug)]
pub enum Stamp {
    /// Where the selection is: a layer about to be made.
    Selection(Selection),
    /// Where layer `.0` isn't masked (its mask counts while it is turned off, and the layer while
    /// it is hidden, whatever its opacity and mode).
    Layer(LayerId),
}

/// The picture as a card to be drawn tilted: at about the size it shows.
#[derive(Clone, Debug)]
pub struct Card {
    /// Its size in dots, and in the canvas's pixels over a dot's (the last column and row may be
    /// cut).
    cols: usize,
    rows: usize,
    width: f32,
    height: f32,
    /// Red, green, blue of the picture without the foil (over white where it is clear), and how much
    /// of the dot is foil.
    dots: Vec<[u8; 4]>,
}

/// The foil's slope across and down at each of a card's dots (none: flat).
#[derive(Clone, Debug, Default)]
pub struct Relief {
    slopes: Vec<[f32; 2]>,
}

/// How a card is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// The picture's size, pixels.
    pub width: u32,
    pub height: u32,
    /// Turned about its upright and its level middle line, radians: above 0 its right side, and its
    /// foot, go away.
    pub yaw: f32,
    pub pitch: f32,
}

/// The furthest a card is turned either way.
pub const MOST_TILT: f32 = 1.05;
/// How much of the picture's width or height the card takes, straight on.
const FILLS: f32 = 0.9;
/// How far the eye is, in half the card's longer side.
const EYE: f32 = 3.4;

impl Card {
    /// The card of `doc` with the foil at `stamp`, its longer side about `side` dots. (Slow for a
    /// large canvas: made beside the interface.)
    pub fn new(doc: &Document, stamp: &Stamp, side: u32) -> Card {
        let mut doc = doc.clone();
        let hidden = match stamp {
            Stamp::Layer(id) => {
                let hidden = doc.layer(*id).and_then(|l| l.mask.as_ref()).map(|m| m.hidden.clone());
                if let Some(l) = doc.layer_mut(*id) {
                    l.visible = false;
                }
                hidden
            }
            Stamp::Selection(_) => None,
        };
        let (w, h) = doc.size();
        // whole pixels to a dot, so that every dot is the mean of as many
        let step = ((w.max(h) as f32 / side.max(1) as f32).round() as u32).max(1);
        let (cols, rows) = (w.div_ceil(step).max(1) as usize, h.div_ceil(step).max(1) as usize);
        let tiles: Vec<(u32, u32)> =
            (0..h.div_ceil(TILE)).flat_map(|ty| (0..w.div_ceil(TILE)).map(move |tx| (tx, ty))).collect();
        // each tile's share of the dots it touches: (dot, sums, pixels)
        let parts = par::map(&tiles, |&(tx, ty)| {
            let area = IRect::new(
                (tx * TILE) as i32,
                (ty * TILE) as i32,
                ((tx + 1) * TILE).min(w) as i32,
                ((ty + 1) * TILE).min(h) as i32,
            );
            let picture = compose::compose_tile(&doc, tx, ty);
            let mask = hidden.as_ref().map(|m| m.read_rect(area));
            let (c0, r0) = (tx * TILE / step, ty * TILE / step);
            let across = (area.x1 as u32 - 1) / step - c0 + 1;
            let down = (area.y1 as u32 - 1) / step - r0 + 1;
            let mut sums = vec![([0.0f32; 4], 0.0f32); (across * down) as usize];
            for y in area.y0..area.y1 {
                for x in area.x0..area.x1 {
                    let (ix, iy) = ((x - area.x0) as u32, (y - area.y0) as u32);
                    let [r, g, b, a] = picture.get((iy * TILE + ix) as usize).copied().unwrap_or([0.0; 4]);
                    let foil = match (stamp, &mask) {
                        (Stamp::Selection(s), _) => s.at(x, y),
                        (_, Some(m)) => {
                            let at = (iy as usize * area.width() as usize + ix as usize) * 4 + 3;
                            255 - m.get(at).copied().unwrap_or(0)
                        }
                        // (no mask: all of it)
                        _ => 255,
                    };
                    let at = (y as u32 / step - r0) * across + (x as u32 / step - c0);
                    if let Some((s, n)) = sums.get_mut(at as usize) {
                        let white = 1.0 - a;
                        for (s, v) in s.iter_mut().zip([r + white, g + white, b + white, f32::from(foil) / 255.0]) {
                            *s += v;
                        }
                        *n += 1.0;
                    }
                }
            }
            (c0 as usize, r0 as usize, across as usize, sums)
        });
        let mut sums = vec![([0.0f32; 4], 0.0f32); cols * rows];
        for (c0, r0, across, part) in parts {
            for (i, (s, n)) in part.into_iter().enumerate() {
                let at = (r0 + i / across) * cols + c0 + i % across;
                if let Some((to, m)) = sums.get_mut(at) {
                    to.iter_mut().zip(s).for_each(|(t, v)| *t += v);
                    *m += n;
                }
            }
        }
        let dots = sums
            .into_iter()
            .map(|(s, n)| s.map(|v| (v / n.max(1.0) * 255.0).round().clamp(0.0, 255.0) as u8))
            .collect();
        let (width, height) = (w as f32 / step as f32, h as f32 / step as f32);
        Card { cols, rows, width, height, dots }
    }

    /// The card's dots across and down.
    pub fn size(&self) -> (usize, usize) {
        (self.cols, self.rows)
    }

    /// The slopes `finish` gives the foil's edges: how much of each place's neighbourhood is foil
    /// taken for its height.
    pub fn relief(&self, finish: Finish) -> Relief {
        let Some((wide, steep)) = finish.edge() else { return Relief::default() };
        let reach = ((self.width.min(self.height) * wide).round() as usize).max(1);
        let mut high: Vec<f32> = self.dots.iter().map(|d| f32::from(d[3]) / 255.0).collect();
        for _ in 0..3 {
            high = self.blurred(&high, reach);
        }
        // as steep whatever the edge's width: a wider one is higher
        let k = steep * (2 * reach + 1) as f32 * 0.5;
        let at = |x: usize, y: usize| {
            high.get(y.min(self.rows - 1) * self.cols + x.min(self.cols - 1)).copied().unwrap_or(0.0)
        };
        let rows: Vec<usize> = (0..self.rows).collect();
        let slopes = par::map(&rows, |&y| {
            (0..self.cols)
                .map(|x| {
                    let across = at(x + 1, y) - at(x.saturating_sub(1), y);
                    let down = at(x, y + 1) - at(x, y.saturating_sub(1));
                    [across * k, down * k]
                })
                .collect::<Vec<_>>()
        });
        Relief { slopes: slopes.concat() }
    }

    /// `v`, a number a dot, each the mean of those up to `reach` away across and down (past the edges
    /// the edge's own).
    fn blurred(&self, v: &[f32], reach: usize) -> Vec<f32> {
        let (cols, rows) = (self.cols, self.rows);
        let share = 1.0 / (2 * reach + 1) as f32;
        let lines: Vec<&[f32]> = v.chunks(cols).collect();
        let across: Vec<Vec<f32>> = par::map(&lines, |line| {
            let at = |i: isize| line.get(i.clamp(0, cols as isize - 1) as usize).copied().unwrap_or(0.0);
            let r = reach as isize;
            let mut sum: f32 = (-r..=r).map(at).sum();
            (0..cols as isize)
                .map(|x| {
                    let mean = sum * share;
                    sum += at(x + r + 1) - at(x - r);
                    mean
                })
                .collect()
        });
        // down: a line of running sums, whole lines added and taken away
        let line = |y: isize| across.get(y.clamp(0, rows as isize - 1) as usize);
        let r = reach as isize;
        let mut sums = vec![0.0f32; cols];
        for y in -r..=r {
            if let Some(l) = line(y) {
                sums.iter_mut().zip(l).for_each(|(s, v)| *s += v);
            }
        }
        let mut out = Vec::with_capacity(v.len());
        for y in 0..rows as isize {
            out.extend(sums.iter().map(|s| s * share));
            if let (Some(new), Some(old)) = (line(y + r + 1), line(y - r)) {
                for ((s, n), o) in sums.iter_mut().zip(new).zip(old) {
                    *s += n - o;
                }
            }
        }
        out
    }

    /// The card as it stands in `pose`, its foil of `colour`: straight RGBA, clear round it.
    pub fn draw(&self, relief: &Relief, colour: Rgba, pose: Pose) -> Vec<u8> {
        let (w, h) = (pose.width.max(1) as usize, pose.height.max(1) as usize);
        let view = View::new(self, pose, w as f32, h as f32);
        let foil = Foil::new(colour);
        let mut out = vec![0u8; w * h * 4];
        let mut lines: Vec<(usize, &mut [u8])> = out.chunks_mut(w * 4).enumerate().collect();
        par::each_mut(&mut lines, h > 32, |(y, line)| {
            let sy = *y as f32 + 0.5 - h as f32 / 2.0;
            for (x, p) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let sx = x as f32 + 0.5 - w as f32 / 2.0;
                let Some((u, v, cover)) = view.on_card(sx, sy) else { continue };
                let [r, g, b, metal] = self.dot(u, v);
                let mut c = [r, g, b];
                if metal > 0.002 {
                    let [gx, gy] = self.slope(relief, u, v);
                    let lit = foil.lit(view.mirrored(sx, sy, gx, gy));
                    for (c, l) in c.iter_mut().zip(lit) {
                        *c += (l - *c) * metal;
                    }
                }
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                *p = [byte(c[0]), byte(c[1]), byte(c[2]), byte(cover)];
            }
        });
        out
    }

    /// The four dots round (`u`, `v`) and how much of each.
    fn round(&self, u: f32, v: f32) -> [(usize, f32); 4] {
        let (x, y) = ((u - 0.5).clamp(0.0, (self.cols - 1) as f32), (v - 0.5).clamp(0.0, (self.rows - 1) as f32));
        let (x0, y0) = (x as usize, y as usize);
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let (x1, y1) = ((x0 + 1).min(self.cols - 1), (y0 + 1).min(self.rows - 1));
        [
            (y0 * self.cols + x0, (1.0 - fx) * (1.0 - fy)),
            (y0 * self.cols + x1, fx * (1.0 - fy)),
            (y1 * self.cols + x0, (1.0 - fx) * fy),
            (y1 * self.cols + x1, fx * fy),
        ]
    }

    fn dot(&self, u: f32, v: f32) -> [f32; 4] {
        let mut out = [0.0; 4];
        for (i, k) in self.round(u, v) {
            if let Some(d) = self.dots.get(i) {
                out.iter_mut().zip(d).for_each(|(o, d)| *o += f32::from(*d) * k);
            }
        }
        out.map(|v| v / 255.0)
    }

    fn slope(&self, relief: &Relief, u: f32, v: f32) -> [f32; 2] {
        if relief.slopes.is_empty() {
            return [0.0; 2];
        }
        let mut out = [0.0; 2];
        for (i, k) in self.round(u, v) {
            if let Some([x, y]) = relief.slopes.get(i) {
                out = [out[0] + x * k, out[1] + y * k];
            }
        }
        out
    }
}

/// A card's place before the eye. The eye looks along z from its own side (below 0), x to the right
/// and y down.
struct View {
    /// Where on the card a pixel looks: rows of the matrix from (across, down, 1) in pixels from the
    /// picture's middle to the card's dots.
    back: [[f32; 3]; 3],
    /// The card's own ways across, down and through it.
    across: [f32; 3],
    down: [f32; 3],
    through: [f32; 3],
    /// The eye's distance in pixels.
    eye: f32,
    width: f32,
    height: f32,
}

impl View {
    fn new(card: &Card, pose: Pose, w: f32, h: f32) -> View {
        let tilt = |v: f32| if v.is_finite() { v.clamp(-MOST_TILT, MOST_TILT) } else { 0.0 };
        let ((sy, cy), (sp, cp)) = (tilt(pose.yaw).sin_cos(), tilt(pose.pitch).sin_cos());
        let across = [cy, 0.0, sy];
        let down = [-sp * sy, cp, sp * cy];
        let through = [-cp * sy, -sp, cp * cy];
        // pixels a dot, straight on
        let k = (w / card.width).min(h / card.height) * FILLS;
        let eye = card.width.max(card.height) / 2.0 * k * EYE;
        // from a place on the card (dots from its middle) to the picture: times the eye's distance over
        // how far away it is
        let x = [across[0] * k * eye, down[0] * k * eye, 0.0];
        let y = [across[1] * k * eye, down[1] * k * eye, 0.0];
        let far = [across[2] * k, down[2] * k, eye];
        // (but for its size, which a place, a ratio, doesn't need)
        let size = eye * eye * k;
        let cross = |a: [f32; 3], b: [f32; 3]| {
            [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]].map(|v| v / size)
        };
        let ([a0, a1, a2], [b0, b1, b2], [c0, c1, c2]) = (cross(y, far), cross(far, x), cross(x, y));
        let back = [[a0, b0, c0], [a1, b1, c1], [a2, b2, c2]];
        View { back, across, down, through, eye, width: card.width, height: card.height }
    }

    /// The place on the card (in dots) under a pixel and how much of the pixel is card; none beside it.
    fn on_card(&self, sx: f32, sy: f32) -> Option<(f32, f32, f32)> {
        let [qu, qv, q] = self.back.map(|r| r[0] * sx + r[1] * sy + r[2]);
        if q <= 1e-6 {
            return None;
        }
        let (u, v) = (qu / q + self.width / 2.0, qv / q + self.height / 2.0);
        // how many dots a pixel is, along the card's own two ways
        let [ru, rv, r] = self.back;
        let size = |of: [f32; 3], at: f32| {
            let by = |a: f32, b: f32| (a * q - at * b) / (q * q);
            by(of[0], r[0]).hypot(by(of[1], r[1])).max(1e-6)
        };
        let (du, dv) = (size(ru, qu), size(rv, qv));
        let inside = |d: f32, size: f32| (d / size + 0.5).clamp(0.0, 1.0);
        let cover = inside(u.min(self.width - u), du) * inside(v.min(self.height - v), dv);
        (cover > 0.0).then_some((u, v, cover))
    }

    /// Where a look at the card there goes on to: mirrored by its face, tipped by the slope (`gx`,
    /// `gy`).
    fn mirrored(&self, sx: f32, sy: f32, gx: f32, gy: f32) -> [f32; 3] {
        let along = |v: [f32; 3]| {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
            v.map(|c| c / l)
        };
        let look = along([sx, sy, self.eye]);
        let (a, d, t) = (self.across, self.down, self.through);
        let face = along([-gx * a[0] - gy * d[0] - t[0], -gx * a[1] - gy * d[1] - t[1], -gx * a[2] - gy * d[2] - t[2]]);
        let to = 2.0 * (look[0] * face[0] + look[1] * face[1] + look[2] * face[2]);
        [look[0] - to * face[0], look[1] - to * face[1], look[2] - to * face[2]]
    }
}

/// How much of a light `at` sees that stands at `middle` and fades out `reach` away.
fn glow(at: f32, middle: f32, reach: f32) -> f32 {
    let d = (at - middle) / reach;
    let near = (1.0 - d * d).max(0.0);
    near * near
}

/// The room round the card, as bright as it is where `way` goes: dim under it, lighter over it, a
/// wide window to the upper right and a narrow lamp to the left.
fn room(way: [f32; 3]) -> f32 {
    let (side, up) = (way[0], -way[1]);
    // (what a steep edge sees behind the card)
    let front = (0.5 - way[2] * 2.0).clamp(0.0, 1.0);
    let rise = (up * 0.7 + 0.5).clamp(0.0, 1.0);
    let sky = 0.55 + 0.5 * rise * rise * (3.0 - 2.0 * rise);
    let window = 0.95 * glow(side - up * 0.25, 0.42, 0.36) * glow(up, 0.12, 1.15);
    let lamp = 0.8 * glow(side - up * 0.25, -0.58, 0.2) * glow(up, 0.1, 1.0);
    (sky + window + lamp) * (0.45 + 0.55 * front)
}

/// Foil of one colour.
struct Foil {
    tint: [f32; 3],
}

impl Foil {
    fn new(colour: Rgba) -> Foil {
        let c = colour.clamped();
        // no metal is so dark that it mirrors nothing
        Foil { tint: [c.r, c.g, c.b].map(|v| 0.14 + 0.86 * v) }
    }

    /// Its colour where the mirrored look goes `way`: the room in its tint, the brightest going white.
    fn lit(&self, way: [f32; 3]) -> [f32; 3] {
        let light = room(way);
        let white = (light * 0.22).min(0.25) + (light - 0.95).max(0.0) * 0.18;
        self.tint.map(|t| {
            let v = t * light + white;
            // (nearing white ever slower, so that a bright foil keeps its shape)
            if v <= 0.75 { v } else { 0.75 + 0.25 * (1.0 - (-(v - 0.75) / 0.25).exp()) }
        })
    }
}

/// The mask of a layer that shows where `cover` is selected and nowhere else.
pub fn hidden_outside(cover: &Selection, width: u32, height: u32) -> Raster {
    Raster::by_tile(width, height, |tx, ty| {
        let mut px = vec![0u8; (TILE * TILE * 4) as usize].into_boxed_slice();
        let mut any = false;
        for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (tx * TILE + i as u32 % TILE, ty * TILE + i as u32 / TILE);
            if x < width && y < height {
                p[3] = 255 - cover.at(x as i32, y as i32);
                any |= p[3] > 0;
            }
        }
        any.then_some(px)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Mask;

    /// A 400 x 300 page of mid blue with foil in its middle square.
    fn page() -> (Document, Selection) {
        let mut d = Document::new(400, 300, 72);
        d.paper.colour = Rgba::from_rgb_hex(0x204060);
        let mut cover = vec![0u8; 400 * 300];
        for y in 100..200 {
            for x in 150..250 {
                cover[y * 400 + x] = 255;
            }
        }
        (d, Selection::from_cover(400, 300, cover).unwrap())
    }

    fn pose(yaw: f32, pitch: f32) -> Pose {
        Pose { width: 400, height: 300, yaw, pitch }
    }

    fn at(picture: &[u8], x: usize, y: usize) -> [u8; 4] {
        picture[(y * 400 + x) * 4..][..4].try_into().unwrap()
    }

    fn bright(p: [u8; 4]) -> i32 {
        i32::from(p[0]) + i32::from(p[1]) + i32::from(p[2])
    }

    #[test]
    fn the_finishes_are_seven_in_order_and_come_back_from_their_level() {
        let names: Vec<_> = Finish::ALL.iter().map(|f| f.name()).collect();
        assert_eq!(names[0], "Embossed (thick)");
        assert_eq!(names[3], "Flat");
        assert_eq!(names[6], "Debossed (thick)");
        assert_eq!(Finish::default(), Finish::Flat);
        for f in Finish::ALL {
            assert_eq!(Finish::from_level(f.level()), f);
        }
        assert_eq!((Finish::from_level(99), Finish::from_level(i64::MIN)), (Finish::Flat, Finish::Flat));
    }

    #[test]
    fn a_card_shows_the_page_and_its_foil_only_where_it_is_stamped() {
        let (d, s) = page();
        let card = Card::new(&d, &Stamp::Selection(s), 400);
        assert_eq!(card.size(), (400, 300));
        let p = card.draw(&Relief::default(), Rgba::from_rgb_hex(0xE07020), pose(0.0, 0.0));
        assert_eq!(at(&p, 2, 2)[3], 0, "clear round the card");
        assert_eq!(at(&p, 60, 60), [0x20, 0x40, 0x60, 255], "the page as it is");
        let foil = at(&p, 200, 150);
        assert!(foil[0] > foil[2] + 60, "the foil in its colour: {foil:?}");
    }

    #[test]
    fn foil_changes_with_the_tilt_and_the_page_does_not() {
        let (d, s) = page();
        let card = Card::new(&d, &Stamp::Selection(s), 400);
        let mut seen = Vec::new();
        for yaw in [-0.35, -0.2, 0.0, 0.2, 0.35] {
            let p = card.draw(&Relief::default(), Rgba::from_rgb_hex(0xB08030), pose(yaw, 0.0));
            assert_eq!(at(&p, 120, 150), [0x20, 0x40, 0x60, 255], "{yaw}");
            seen.push(bright(at(&p, 200, 150)));
        }
        let (lo, hi) = (seen.iter().min().unwrap(), seen.iter().max().unwrap());
        assert!(hi - lo > 150, "the light passes over it: {seen:?}");
    }

    #[test]
    fn turned_away_a_side_is_smaller_and_nothing_breaks_at_the_ends() {
        let (d, s) = page();
        let card = Card::new(&d, &Stamp::Selection(s), 400);
        let p = card.draw(&Relief::default(), Rgba::WHITE, pose(0.5, 0.0));
        let tall = |x: usize| (0..300).filter(|y| at(&p, x, *y)[3] > 127).count();
        assert!(tall(80) > tall(320) + 20, "{} and {}", tall(80), tall(320));
        for (yaw, pitch) in [(9.0, -9.0), (f32::NAN, 0.0), (-9.0, f32::INFINITY)] {
            assert_eq!(card.draw(&Relief::default(), Rgba::BLACK, pose(yaw, pitch)).len(), 400 * 300 * 4);
        }
        let one = Pose { width: 0, height: 0, yaw: 0.0, pitch: 0.0 };
        assert_eq!(card.draw(&Relief::default(), Rgba::BLACK, one).len(), 4);
    }

    #[test]
    fn relief_tips_the_edges_alone_and_pressed_in_the_other_way() {
        let (d, s) = page();
        let card = Card::new(&d, &Stamp::Selection(s), 400);
        let colour = Rgba::from_rgb_hex(0xB08030);
        let flat = card.draw(&card.relief(Finish::Flat), colour, pose(0.0, 0.0));
        let out = card.relief(Finish::EmbossedThick);
        let inward = card.relief(Finish::DebossedThick);
        for (a, b) in out.slopes.iter().zip(&inward.slopes) {
            assert!((a[0] + b[0]).abs() < 1e-5 && (a[1] + b[1]).abs() < 1e-5);
        }
        let (raised, sunk) = (card.draw(&out, colour, pose(0.0, 0.0)), card.draw(&inward, colour, pose(0.0, 0.0)));
        assert_eq!(at(&raised, 200, 150), at(&flat, 200, 150), "flat in the middle");
        // along the foil's left edge (150 of 400 across, the card at nine tenths)
        let d = |a: &[u8], b: &[u8]| {
            (150..175).map(|x| (bright(at(a, x, 150)) - bright(at(b, x, 150))).abs()).max().unwrap()
        };
        assert!(d(&raised, &flat) > 40 && d(&raised, &sunk) > 40, "{} {}", d(&raised, &flat), d(&raised, &sunk));
        // a thicker one reaches further in
        let wide =
            |f: Finish| card.relief(f).slopes[150 * 400 + 150..][..50].iter().filter(|s| s[0].abs() > 0.02).count();
        let widths = [Finish::EmbossedThin, Finish::EmbossedMedium, Finish::EmbossedThick].map(wide);
        assert!(widths[0] < widths[1] && widths[1] < widths[2], "{widths:?}");
    }

    #[test]
    fn a_layers_foil_is_where_its_mask_leaves_it_whatever_else_is_set() {
        let (mut d, s) = page();
        let id = d.add_foil(Rgba::from_rgb_hex(0xE07020), Finish::Flat, hidden_outside(&s, 400, 300));
        let new = Card::new(&d, &Stamp::Selection(s.clone()), 400);
        let set = |d: &Document| Card::new(d, &Stamp::Layer(id), 400);
        let kept = set(&d);
        let foil = |c: &Card| c.dots.iter().map(|p| p[3]).collect::<Vec<_>>();
        assert_eq!(foil(&new), foil(&kept));
        // the page under it without the layer's own flat colour
        assert_eq!(&kept.dots[150 * 400 + 200][..3], &[0x20, 0x40, 0x60]);
        // hidden, see-through, its mask off: the same foil
        let l = d.layer_mut(id).unwrap();
        (l.visible, l.opacity) = (false, 0.3);
        l.mask.as_mut().unwrap().enabled = false;
        assert_eq!(set(&d).dots, kept.dots);
        // more of the mask cleared: more foil
        d.layer_mut(id).unwrap().mask = Some(Mask::clear(400, 300));
        assert!(foil(&set(&d)).iter().all(|v| *v == 255));
    }

    #[test]
    fn a_large_canvas_is_taken_down_to_the_size_it_shows_at() {
        let mut d = Document::new(1001, 640, 72);
        d.paper.colour = Rgba::from_rgb_hex(0x808080);
        let mut cover = vec![0u8; 1001 * 640];
        cover.chunks_mut(1001).for_each(|r| r[500..].fill(255));
        let s = Selection::from_cover(1001, 640, cover).unwrap();
        let card = Card::new(&d, &Stamp::Selection(s), 250);
        assert_eq!(card.size(), (251, 160));
        assert!(card.dots.iter().all(|p| p[..3] == [0x80; 3]), "no dot darker at the canvas's cut edge");
        let row = &card.dots[..251];
        assert!(row[..125].iter().all(|p| p[3] == 0) && row[125..].iter().all(|p| p[3] == 255), "{:?}", &row[120..130]);
    }

    #[test]
    fn the_mask_hides_all_but_the_selection() {
        let (_, s) = page();
        let hidden = hidden_outside(&s, 400, 300);
        assert_eq!(hidden.pixel(200, 150)[3], 0);
        assert_eq!((hidden.pixel(149, 150)[3], hidden.pixel(399, 299)[3]), (255, 255));
    }

    /// How long a frame takes at a tablet's size (told, and within what a slow machine may take).
    #[test]
    fn a_frame_is_quick() {
        let (d, s) = page();
        let card = Card::new(&d, &Stamp::Selection(s), 900);
        let relief = card.relief(Finish::EmbossedThick);
        let from = std::time::Instant::now();
        let n = 5;
        for k in 0..n {
            let pose = Pose { width: 960, height: 640, yaw: k as f32 * 0.05, pitch: 0.1 };
            card.draw(&relief, Rgba::from_rgb_hex(0xB08030), pose);
        }
        let ms = from.elapsed().as_secs_f64() * 1000.0 / f64::from(n);
        println!("a 960 x 640 frame of foil: {ms:.1} ms");
        assert!(ms < 400.0, "{ms} ms");
    }
}
