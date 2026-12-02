//! Image material layers (Layer › Convert Layer to an image material layer, measured): the layer
//! keeps its picture as it was and draws it placed: moved, scaled across and down by their own
//! ratios, turned about its middle and flipped, the picture itself never changed by them; tiled,
//! it repeats over the whole canvas.

use crate::geom::Vec2;
use crate::raster::Raster;

/// An image material: its picture and how it is placed on the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageMaterial {
    pub picture: Raster,
    /// Where the picture's middle stands, canvas pixels.
    pub centre: Vec2,
    /// Its scale across and down, percent (measured rows: "Scale ratio" W and H).
    pub scale_x: f32,
    pub scale_y: f32,
    /// Its turn, degrees clockwise (measured row: "Rotation angle").
    pub angle: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    /// Tiling (measured): on, how the tiles repeat and which way.
    pub tiling: bool,
    pub tile_method: TileMethod,
    pub tile_direction: TileDirection,
}

/// How tiles repeat (measured: Repeat, Reverse, Flip).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileMethod {
    /// Every tile the same.
    #[default]
    Repeat,
    /// Every other tile mirrored, across and down.
    Reverse,
    /// Every other tile mirrored across (down when tiling only down).
    Flip,
}

/// Which way tiles repeat (measured: vertical and horizontal, horizontal, vertical).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileDirection {
    #[default]
    Both,
    Across,
    Down,
}

impl TileMethod {
    pub fn from_index(i: u8) -> TileMethod {
        match i {
            1 => TileMethod::Reverse,
            2 => TileMethod::Flip,
            _ => TileMethod::Repeat,
        }
    }
}

impl TileDirection {
    pub fn from_index(i: u8) -> TileDirection {
        match i {
            1 => TileDirection::Across,
            2 => TileDirection::Down,
            _ => TileDirection::Both,
        }
    }
}

impl ImageMaterial {
    /// A material of `picture` standing with its top left at (`x`, `y`), as it was.
    pub fn new(picture: Raster, x: f32, y: f32) -> ImageMaterial {
        let centre = Vec2::new(x + picture.width() as f32 / 2.0, y + picture.height() as f32 / 2.0);
        ImageMaterial {
            picture,
            centre,
            scale_x: 100.0,
            scale_y: 100.0,
            angle: 0.0,
            flip_x: false,
            flip_y: false,
            tiling: false,
            tile_method: TileMethod::Repeat,
            tile_direction: TileDirection::Both,
        }
    }

    /// The map from the picture's pixels (its middle at the origin) to the canvas.
    fn forward(&self, p: Vec2) -> Vec2 {
        let sx = self.scale_x / 100.0 * if self.flip_x { -1.0 } else { 1.0 };
        let sy = self.scale_y / 100.0 * if self.flip_y { -1.0 } else { 1.0 };
        let (s, c) = self.angle.to_radians().sin_cos();
        let q = Vec2::new(p.x * sx, p.y * sy);
        Vec2::new(self.centre.x + q.x * c - q.y * s, self.centre.y + q.x * s + q.y * c)
    }

    /// The canvas point `p` back in the picture's pixels (none where the scale is nothing).
    fn back(&self, p: Vec2) -> Option<Vec2> {
        let sx = self.scale_x / 100.0 * if self.flip_x { -1.0 } else { 1.0 };
        let sy = self.scale_y / 100.0 * if self.flip_y { -1.0 } else { 1.0 };
        if sx.abs() < 1e-6 || sy.abs() < 1e-6 {
            return None;
        }
        let (s, c) = self.angle.to_radians().sin_cos();
        let d = p - self.centre;
        let q = Vec2::new(d.x * c + d.y * s, -d.x * s + d.y * c);
        Some(Vec2::new(q.x / sx, q.y / sy))
    }

    /// The placed picture's corners on the canvas (top left, top right, bottom right, bottom left).
    pub fn corners(&self) -> [Vec2; 4] {
        let (hw, hh) = (self.picture.width() as f32 / 2.0, self.picture.height() as f32 / 2.0);
        [Vec2::new(-hw, -hh), Vec2::new(hw, -hh), Vec2::new(hw, hh), Vec2::new(-hw, hh)].map(|p| self.forward(p))
    }

    /// The picture pixel a point `q` of the picture's own space (its middle at the origin, its
    /// pixels' corners at whole numbers from its top left) falls on, tiled: the tile's own point,
    /// mirrored for every other tile as the method says (none outside the tiles shown).
    fn tiled(&self, u: f32, v: f32) -> Option<(f32, f32)> {
        let (pw, ph) = (self.picture.width() as f32, self.picture.height() as f32);
        if !self.tiling || pw < 1.0 || ph < 1.0 {
            return Some((u, v));
        }
        let (i, j) = ((u / pw).floor(), (v / ph).floor());
        let across = self.tile_direction != TileDirection::Down;
        let down = self.tile_direction != TileDirection::Across;
        if (!across && i != 0.0) || (!down && j != 0.0) {
            return None;
        }
        let (mut lu, mut lv) = (u - i * pw, v - j * ph);
        let odd = |k: f32| (k as i64).rem_euclid(2) == 1;
        let (mx, my) = match self.tile_method {
            TileMethod::Repeat => (false, false),
            TileMethod::Reverse => (odd(i), odd(j)),
            TileMethod::Flip if self.tile_direction == TileDirection::Down => (false, odd(j)),
            TileMethod::Flip => (odd(i), false),
        };
        if mx {
            lu = pw - lu;
        }
        if my {
            lv = ph - lv;
        }
        Some((lu, lv))
    }

    /// The placed picture on a clear `width` × `height` raster (premultiplied, bilinear); tiled,
    /// over the whole canvas.
    pub fn render(&self, width: u32, height: u32) -> Raster {
        let mut r = Raster::new(width, height);
        let cs = self.corners();
        let (x0, y0, x1, y1) =
            cs.iter().fold((f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY), |a, p| {
                (a.0.min(p.x), a.1.min(p.y), a.2.max(p.x), a.3.max(p.y))
            });
        if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
            return r;
        }
        let (x0, y0, x1, y1) = if self.tiling { (0.0, 0.0, width as f32, height as f32) } else { (x0, y0, x1, y1) };
        let (pw, ph) = (self.picture.width() as f32, self.picture.height() as f32);
        let texel = |x: i32, y: i32| -> [f32; 4] {
            // tiles meet without a seam: their edges' neighbours are the next tile's
            let (x, y) = if self.tiling { (x.rem_euclid(pw as i32), y.rem_euclid(ph as i32)) } else { (x, y) };
            if x < 0 || y < 0 || x >= pw as i32 || y >= ph as i32 {
                return [0.0; 4];
            }
            self.picture.pixel(x as u32, y as u32).map(f32::from)
        };
        for y in (y0.floor().max(0.0) as u32)..(y1.ceil().max(0.0) as u32).min(height) {
            for x in (x0.floor().max(0.0) as u32)..(x1.ceil().max(0.0) as u32).min(width) {
                let Some(q) = self.back(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)) else { continue };
                let Some((tu, tv)) = self.tiled(q.x + pw / 2.0, q.y + ph / 2.0) else { continue };
                // the picture's pixel coordinates, its top left at 0
                let (u, v) = (tu - 0.5, tv - 0.5);
                if u < -1.0 || v < -1.0 || u > pw || v > ph {
                    continue;
                }
                let (ix, iy) = (u.floor() as i32, v.floor() as i32);
                let (fx, fy) = (u - ix as f32, v - iy as f32);
                let mut px = [0.0f32; 4];
                for (dx, dy, w) in
                    [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)]
                {
                    let t = texel(ix + dx, iy + dy);
                    for (o, v) in px.iter_mut().zip(t) {
                        *o += v * w;
                    }
                }
                if px[3] > 0.0 {
                    r.set_pixel(x, y, px.map(|v| v.round().clamp(0.0, 255.0) as u8));
                }
            }
        }
        r.drop_clear_tiles();
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Raster {
        let mut p = Raster::new(20, 10);
        for y in 0..10 {
            for x in 0..20 {
                p.set_pixel(x, y, [255, 0, 0, 255]);
            }
        }
        p
    }

    #[test]
    fn tiled_it_repeats_over_the_canvas_as_measured() {
        // a 20 × 10 picture red on its left half, blue on its right, placed at (5, 5)
        let mut p = Raster::new(20, 10);
        for y in 0..10 {
            for x in 0..20 {
                p.set_pixel(x, y, if x < 10 { [255, 0, 0, 255] } else { [0, 0, 255, 255] });
            }
        }
        let mut m = ImageMaterial::new(p, 5.0, 5.0);
        m.tiling = true;
        let r = m.render(100, 60);
        // repeat: the next tile across starts at x 25, the one down at y 15, the one before at -15
        assert_eq!(r.pixel(27, 7), [255, 0, 0, 255]);
        assert_eq!(r.pixel(37, 17), [0, 0, 255, 255]);
        assert_eq!(r.pixel(2, 2), [0, 0, 255, 255]);
        // reverse and flip: the next tile across mirrored
        m.tile_method = TileMethod::Flip;
        let r = m.render(100, 60);
        assert_eq!(r.pixel(27, 7), [0, 0, 255, 255]);
        assert_eq!(r.pixel(47, 7), [255, 0, 0, 255]);
        // one row only: nothing above or below it
        m.tile_method = TileMethod::Repeat;
        m.tile_direction = TileDirection::Across;
        let r = m.render(100, 60);
        assert_eq!(r.pixel(27, 7), [255, 0, 0, 255]);
        assert_eq!(r.pixel(27, 30)[3], 0);
        // half the size: half-sized tiles
        m.tile_direction = TileDirection::Both;
        m.scale_x = 50.0;
        m.scale_y = 50.0;
        let r = m.render(100, 60);
        let reds = (0..100).filter(|x| r.pixel(*x, 10) == [255, 0, 0, 255]).count();
        assert!((45..=55).contains(&reds), "{reds}");
    }

    #[test]
    fn placed_as_it_was_it_draws_the_same_and_scaled_it_grows_about_its_middle() {
        let m = ImageMaterial::new(square(), 30.0, 40.0);
        let r = m.render(100, 100);
        assert_eq!(r.pixel(30, 40), [255, 0, 0, 255]);
        assert_eq!(r.pixel(49, 49), [255, 0, 0, 255]);
        assert_eq!(r.pixel(50, 40)[3], 0);
        let big = ImageMaterial { scale_x: 200.0, ..m.clone() };
        let r = big.render(100, 100);
        // twice as wide about its middle (40, 45): from 20 to 60
        assert_eq!(r.pixel(21, 45)[3], 255);
        assert_eq!(r.pixel(58, 45)[3], 255);
        assert_eq!(r.pixel(18, 45)[3], 0);
        // turned a quarter: as tall as it was wide
        let turned = ImageMaterial { angle: 90.0, ..m };
        let cs = turned.corners();
        let height = cs.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max)
            - cs.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        assert!((height - 20.0).abs() < 1e-3);
    }
}
