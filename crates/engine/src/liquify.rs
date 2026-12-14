//! The liquify tool: each dab of a stroke pushes, swells, pinches or twirls the pixels under a
//! disc, read back from where the warp takes them.
//!
//! Known: the seven modes in their stored order and which way each goes, the amounts (a push
//! 0.75 times the strength along the move; a swell, pinch or twirl the strength times the move
//! over the size, never under 0.025 of it), the disc's rim ramp (at most 2.5 px), strength and
//! hardness 1 to 100. Ours: how the hardness shapes the disc, the dab spacing, the bilinear read
//! with anti-aliasing (the nearest pixel without).

use crate::geom::{IRect, Vec2};
use crate::raster::Raster;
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

/// The widest the disc's rim ramp gets (px).
const RIM: f32 = 2.5;

impl Liquify {
    /// How far apart (px) a stroke's dabs fall (ours: a tenth of the size, a pixel at least).
    pub fn spacing(&self) -> f32 {
        (self.size / 10.0).max(1.0)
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

    /// The weight (0 to 1) of a pixel `r` px from the dab's middle, radius `radius`: the rim's
    /// straight ramp, and inside it the hardness's shape (ours: full at 100, a bump gathered at
    /// the middle as it falls).
    fn weight(&self, r: f32, radius: f32) -> f32 {
        if r >= radius {
            return 0.0;
        }
        let rim = ((radius - r) / RIM.min(radius).max(1e-3)).min(1.0);
        let t = r / radius;
        let bump = (1.0 - t * t) * (1.0 - t * t);
        let h = (self.hardness / 100.0).clamp(0.0, 1.0);
        rim * (bump + (1.0 - bump) * h)
    }
}

/// One dab at `at` (canvas px), the stroke's last dab at `from`, pressure `pressure` (0 to 1):
/// the pixels of `layer` under the disc read back from where the mode takes them (only inside
/// `selection` when there is one). Returns the pixels changed.
pub fn dab(
    layer: &mut Raster,
    l: &Liquify,
    from: Vec2,
    at: Vec2,
    pressure: f32,
    selection: Option<&Selection>,
) -> IRect {
    let radius = (l.size / 2.0).max(0.5);
    let s = (l.strength / 100.0).clamp(0.0, 1.0) * pressure.clamp(0.0, 1.0);
    let v = at - from;
    let a = l.amount(v.length(), s);
    let area = IRect::new(
        (at.x - radius).floor() as i32,
        (at.y - radius).floor() as i32,
        (at.x + radius).ceil() as i32 + 1,
        (at.y + radius).ceil() as i32 + 1,
    )
    .intersect(IRect::from_size(layer.width(), layer.height()));
    if area.x1 <= area.x0 || area.y1 <= area.y0 || a == 0.0 {
        return IRect::EMPTY;
    }
    // read from the layer as it was before this dab, a little round the disc (off the canvas clear)
    let reach = (radius * 2.0).ceil() as i32 + 2;
    let round = IRect::new(area.x0 - reach, area.y0 - reach, area.x1 + reach, area.y1 + reach)
        .intersect(IRect::from_size(layer.width(), layer.height()));
    let src = layer.cropped(round);
    let (ox, oy) = (round.x0 as f32, round.y0 as f32);
    let (w, h) = (src.width() as i32, src.height() as i32);
    let read = |x: f32, y: f32| -> [f32; 4] {
        if l.anti_alias { bilinear(&src, x - ox, y - oy, w, h) } else { nearest(&src, x - ox, y - oy, w, h) }
    };
    let mut changed = IRect::EMPTY;
    for y in area.y0..area.y1 {
        for x in area.x0..area.x1 {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let d = p - at;
            let k = l.weight(d.length(), radius) * selection.map_or(1.0, |sel| sel.amount(x, y));
            if k <= 0.0 {
                continue;
            }
            // where this pixel reads from: against the move for the pushes (the paint goes with
            // the pen), out from or in to the middle, or round it
            let dir = match l.mode {
                LiquifyMode::Push => v * -a,
                LiquifyMode::PushLeft => Vec2::new(-v.y, v.x) * a,
                LiquifyMode::PushRight => Vec2::new(v.y, -v.x) * a,
                LiquifyMode::Expand | LiquifyMode::Pinch => d * a,
                LiquifyMode::TwirlClockwise | LiquifyMode::TwirlAntiClockwise => Vec2::new(-d.y, d.x) * a,
            };
            let off = dir * k;
            let px = read(p.x + off.x - 0.5, p.y + off.y - 0.5);
            let out = px.map(|c| c.round().clamp(0.0, 255.0) as u8);
            if out != layer.pixel(x as u32, y as u32) {
                layer.set_pixel(x as u32, y as u32, out);
                changed = changed.union(IRect::new(x, y, x + 1, y + 1));
            }
        }
    }
    changed
}

/// The pixel of `r` (a canvas of `w` x `h`) nearest canvas point (x + 0.5, y + 0.5).
fn nearest(r: &Raster, x: f32, y: f32, w: i32, h: i32) -> [f32; 4] {
    let (ix, iy) = ((x + 0.5).floor() as i32, (y + 0.5).floor() as i32);
    if ix < 0 || iy < 0 || ix >= w || iy >= h {
        return [0.0; 4];
    }
    r.pixel(ix as u32, iy as u32).map(f32::from)
}

/// `r` read between pixel centres at (x, y) (premultiplied, so clear pixels carry no colour).
fn bilinear(r: &Raster, x: f32, y: f32, w: i32, h: i32) -> [f32; 4] {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |ix: i32, iy: i32| {
        if ix < 0 || iy < 0 || ix >= w || iy >= h { [0.0; 4] } else { r.pixel(ix as u32, iy as u32).map(f32::from) }
    };
    let (ix, iy) = (x0 as i32, y0 as i32);
    let (a, b, c, d) = (at(ix, iy), at(ix + 1, iy), at(ix, iy + 1), at(ix + 1, iy + 1));
    let mut out = [0.0; 4];
    for (i, o) in out.iter_mut().enumerate() {
        let g = |p: [f32; 4]| p.get(i).copied().unwrap_or(0.0);
        let top = g(a) + (g(b) - g(a)) * fx;
        let bottom = g(c) + (g(d) - g(c)) * fx;
        *o = top + (bottom - top) * fy;
    }
    out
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

    #[test]
    fn a_push_carries_the_paint_along_the_move() {
        let mut r = column();
        let l = Liquify { size: 60.0, hardness: 100.0, ..Liquify::default() };
        // a dab moving right 10 px over the column's middle
        let changed = dab(&mut r, &l, Vec2::new(90.0, 100.0), Vec2::new(100.0, 100.0), 1.0, None);
        assert!(!changed.is_empty());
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
        let l = Liquify { hardness: 100.0, ..Liquify::default() };
        assert_eq!(l.weight(10.0, 50.0), 1.0);
        assert!((l.weight(48.75, 50.0) - 0.5).abs() < 1e-4);
        assert_eq!(l.weight(50.0, 50.0), 0.0);
        let soft = Liquify { hardness: 1.0, ..Liquify::default() };
        assert!(soft.weight(40.0, 50.0) < 0.2 && soft.weight(2.0, 50.0) > 0.95);
        // a selection keeps the dab inside it; nothing to move, nothing changed
        let mut r = Raster::new(50, 50);
        assert!(dab(&mut r, &l, Vec2::new(10.0, 25.0), Vec2::new(25.0, 25.0), 1.0, None).is_empty());
    }
}
