//! The Sub View palette's pictures: pictures to look at beside the canvas, brought in from files and
//! kept between launches, one shown at a time, zoomed, turned and flipped on its own, as measured.
//! The palette (`ui::palettes`) draws it and hands it presses; a press with the eyedropper takes
//! the colour under it.

use std::sync::Arc;

use craftstudiopaint_engine::colour::Rgba;

/// The zooms Zoom In and Zoom Out step through (screen pixels a picture pixel): halves and
/// thirds of the powers of two (measured: 6.2, 8.3, 12.5, 16.7, 25, 33.3, 50, 75).
pub const ZOOM_STEPS: [f32; 22] = [
    1.0 / 128.0,
    1.0 / 96.0,
    1.0 / 64.0,
    1.0 / 48.0,
    1.0 / 32.0,
    1.0 / 24.0,
    1.0 / 16.0,
    1.0 / 12.0,
    1.0 / 8.0,
    1.0 / 6.0,
    1.0 / 4.0,
    1.0 / 3.0,
    1.0 / 2.0,
    3.0 / 4.0,
    1.0,
    1.5,
    2.0,
    3.0,
    4.0,
    6.0,
    8.0,
    16.0,
];

/// The smallest and biggest zooms.
pub const MIN_ZOOM: f32 = 1.0 / 128.0;
pub const MAX_ZOOM: f32 = 16.0;

/// The gap kept round a fitted picture, each side, interface units (measured: 10 px at 150 %).
pub const FIT_GAP: f32 = 20.0 / 3.0;
/// The gap round a picture just brought in (measured: 1 px at 150 %).
pub const IMPORT_GAP: f32 = 2.0 / 3.0;
/// The turn of Rotate Left and Rotate Right, degrees (measured).
pub const TURN_STEP: f32 = 5.0;
/// The most pictures kept.
pub const MAX_PICTURES: usize = 100;

/// One picture: its file's bytes (kept as they came), its name and its pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// The bytes' hash, naming the kept file.
    pub key: String,
    pub name: String,
    pub bytes: Arc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    /// Straight RGBA.
    pub rgba: Arc<Vec<u8>>,
}

impl Picture {
    /// A picture from a file's bytes: PNG, JPEG, BMP, Targa, TIFF or WebP, or a .clip, PSD or PSB
    /// document kept as its flattened picture (a PNG). (Read: the Sub View's filter takes the
    /// pictures and .clip with the import formats; .lip and other apps' work files are not read.)
    pub fn read(name: &str, bytes: Vec<u8>) -> Result<Picture, String> {
        let bytes = match crate::imports::document_png(name, &bytes) {
            Some(png) => png?,
            None => bytes,
        };
        let (width, height, rgba) = crate::imports::any_picture_rgba(name, &bytes)?;
        if width == 0 || height == 0 {
            return Err("The picture is empty.".to_owned());
        }
        Ok(Picture {
            key: key_of(&bytes),
            name: crate::imports::stem(name),
            bytes: Arc::new(bytes),
            width,
            height,
            rgba: Arc::new(rgba),
        })
    }

    /// The colour at picture pixel (x, y) (none outside or where clear).
    pub fn colour_at(&self, x: f32, y: f32) -> Option<Rgba> {
        if !(x >= 0.0 && y >= 0.0 && x < self.width as f32 && y < self.height as f32) {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let &[r, g, b, a] = self.rgba.get(i..i + 4)? else { return None };
        (a > 0).then(|| Rgba::from_rgb_hex(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)))
    }
}

/// A picture's key as a number (its thumbnail's version).
pub fn key_number(key: &str) -> u64 {
    u64::from_str_radix(key, 16).unwrap_or(0)
}

/// A file's bytes as a short name (FNV-1a, hex).
fn key_of(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The palette's pictures and how the shown one is looked at.
#[derive(Clone, Debug, PartialEq)]
pub struct SubView {
    pub pictures: Vec<Picture>,
    pub current: usize,
    /// Screen pixels a picture pixel.
    pub zoom: f32,
    /// The zoom from before Fit to Navigator was turned on (it comes back when turned off).
    before_fit: f32,
    /// The picture's middle from the view's middle, screen pixels.
    pub pan: (f32, f32),
    /// Degrees, clockwise.
    pub angle: f32,
    pub flip_h: bool,
    pub flip_v: bool,
    /// Fit to Navigator: the picture fitted to the view (kept between launches).
    pub fit: bool,
    /// A press takes the picture's colour whatever the tool (kept between launches).
    pub eyedropper: bool,
    /// The image list's pop-up is open.
    pub list_open: bool,
    /// The image list shows a checkbox on each picture (its foot's first button), and which are
    /// ticked (one a picture).
    pub checking: bool,
    pub checked: Vec<bool>,
    /// The view's size, screen pixels, and pixels a unit (as last drawn).
    view: (f32, f32),
    density: f32,
    /// A picture shown before the view had a size: fitted once it has one.
    unfitted: bool,
    /// Changes whenever what shows does.
    pub version: u64,
}

impl Default for SubView {
    fn default() -> SubView {
        SubView {
            pictures: Vec::new(),
            current: 0,
            zoom: 1.0,
            before_fit: 1.0,
            pan: (0.0, 0.0),
            angle: 0.0,
            flip_h: false,
            flip_v: false,
            fit: false,
            eyedropper: false,
            list_open: false,
            checking: false,
            checked: Vec::new(),
            view: (0.0, 0.0),
            density: 1.0,
            unfitted: false,
            version: 0,
        }
    }
}

impl SubView {
    /// The picture shown.
    pub fn picture(&self) -> Option<&Picture> {
        self.pictures.get(self.current)
    }

    fn changed(&mut self) {
        self.version = self.version.wrapping_add(1);
    }

    /// The view is `w` × `h` screen pixels (`density` pixels a unit); a fitted picture fits again.
    pub fn set_view(&mut self, w: f32, h: f32, density: f32) {
        let d = if density.is_finite() && density > 0.0 { density } else { 1.0 };
        if (w, h, d) != (self.view.0, self.view.1, self.density) && w > 0.0 && h > 0.0 {
            self.view = (w, h);
            self.density = d;
            if self.unfitted {
                self.reset_look();
            } else if self.fit {
                self.zoom = self.fitted(FIT_GAP);
            }
            self.changed();
        }
    }

    /// The zoom that shows the whole picture with `gap` units round it.
    fn fitted(&self, gap: f32) -> f32 {
        let Some(p) = self.picture() else { return 1.0 };
        let g = 2.0 * gap * self.density;
        let z = ((self.view.0 - g) / p.width as f32).min((self.view.1 - g) / p.height as f32);
        if z.is_finite() && z > 0.0 { z } else { 1.0 }
    }

    /// The picture shown from the start: unturned, in the middle, fitted (to the view less a pixel
    /// round it, or less the fit's gap while fitting).
    fn reset_look(&mut self) {
        self.angle = 0.0;
        self.flip_h = false;
        self.flip_v = false;
        self.pan = (0.0, 0.0);
        self.unfitted = self.view.0 <= 0.0 || self.view.1 <= 0.0;
        self.zoom = self.fitted(if self.fit { FIT_GAP } else { IMPORT_GAP });
    }

    /// A picture brought in, after the last, shown.
    pub fn add(&mut self, picture: Picture) -> bool {
        if self.pictures.len() >= MAX_PICTURES {
            return false;
        }
        self.pictures.push(picture);
        self.checked.resize(self.pictures.len() - 1, false);
        self.checked.push(false);
        self.current = self.pictures.len() - 1;
        self.reset_look();
        self.changed();
        true
    }

    /// Shows picture `i` (from the start).
    pub fn show(&mut self, i: usize) -> bool {
        if i >= self.pictures.len() || i == self.current {
            return false;
        }
        self.current = i;
        self.reset_look();
        self.changed();
        true
    }

    /// The picture before or after the shown one (none past either end).
    pub fn step(&mut self, forward: bool) -> bool {
        let i = if forward { self.current + 1 } else { self.current.wrapping_sub(1) };
        self.show(i)
    }

    /// Takes the shown picture away (no question, measured); the next one shows, else the one
    /// before.
    pub fn clear(&mut self) -> bool {
        if self.current >= self.pictures.len() {
            return false;
        }
        self.pictures.remove(self.current);
        if self.current < self.checked.len() {
            self.checked.remove(self.current);
        }
        self.current = self.current.min(self.pictures.len().saturating_sub(1));
        if self.pictures.is_empty() {
            self.list_open = false;
        }
        self.reset_look();
        self.changed();
        true
    }

    /// The image list's checkboxes shown or hidden (measured: shown, the picture in view ticked).
    pub fn toggle_checking(&mut self) {
        self.checking = !self.checking;
        self.checked = vec![false; self.pictures.len()];
        if self.checking
            && let Some(c) = self.checked.get_mut(self.current)
        {
            *c = true;
        }
    }

    /// Picture `i`'s checkbox ticked or not.
    pub fn toggle_check(&mut self, i: usize) {
        self.checked.resize(self.pictures.len(), false);
        if let Some(c) = self.checked.get_mut(i) {
            *c = !*c;
        }
    }

    /// Every picture ticked (the foot's Select all).
    pub fn check_all(&mut self) {
        self.checked = vec![true; self.pictures.len()];
    }

    /// Takes the ticked pictures away (Clear while the checkboxes show); the shown one stays shown
    /// if kept, else the one after the last taken (or before).
    pub fn clear_checked(&mut self) -> bool {
        self.checked.resize(self.pictures.len(), false);
        if !self.checked.iter().any(|c| *c) {
            return false;
        }
        let shown_kept = !self.checked.get(self.current).copied().unwrap_or(false);
        let before = self.checked.iter().take(self.current).filter(|c| **c).count();
        let mut k = 0;
        let ticks = std::mem::take(&mut self.checked);
        self.pictures.retain(|_| {
            let keep = !ticks.get(k).copied().unwrap_or(false);
            k += 1;
            keep
        });
        self.checked = vec![false; self.pictures.len()];
        self.current = self.current.saturating_sub(before).min(self.pictures.len().saturating_sub(1));
        if self.pictures.is_empty() {
            self.list_open = false;
            self.checking = false;
        }
        if !shown_kept {
            self.reset_look();
        }
        self.changed();
        true
    }

    /// The zoom set to `z` round screen point `about` (from the view's middle; none: the middle).
    fn zoom_to(&mut self, z: f32, about: Option<(f32, f32)>) {
        if !(z.is_finite() && z > 0.0) || self.picture().is_none() {
            return;
        }
        let k = z / self.zoom;
        if let Some((ax, ay)) = about {
            self.pan = (ax + (self.pan.0 - ax) * k, ay + (self.pan.1 - ay) * k);
        } else {
            self.pan = (self.pan.0 * k, self.pan.1 * k);
        }
        self.zoom = z;
        self.changed();
    }

    /// Zooms in or out a step (measured: the canvas's halves and thirds; the fit stays on).
    pub fn zoom_step(&mut self, inward: bool, about: Option<(f32, f32)>) {
        let now = self.zoom;
        let next = if inward {
            ZOOM_STEPS.iter().copied().find(|z| *z > now * 1.001).unwrap_or(MAX_ZOOM)
        } else {
            ZOOM_STEPS.iter().rev().copied().find(|z| *z < now / 1.001).unwrap_or(MIN_ZOOM)
        };
        self.zoom_to(next, about);
    }

    /// The zoom slider at `t` (0..1, logarithmic over the steps).
    pub fn zoom_slide(&mut self, t: f32) {
        let (lo, hi) = (MIN_ZOOM, MAX_ZOOM);
        self.zoom_to(lo * (hi / lo).powf(t.clamp(0.0, 1.0)), None);
    }

    /// Where the zoom sits along its slider, 0..1.
    pub fn zoom_position(&self) -> f32 {
        let (lo, hi) = (MIN_ZOOM, MAX_ZOOM);
        ((self.zoom / lo).ln() / (hi / lo).ln()).clamp(0.0, 1.0)
    }

    /// Fit to Navigator turned (measured: on fits and centres; off, the zoom from before).
    pub fn toggle_fit(&mut self) {
        self.fit = !self.fit;
        if self.fit {
            self.before_fit = self.zoom;
            self.pan = (0.0, 0.0);
            self.zoom = self.fitted(FIT_GAP);
        } else {
            self.zoom = self.before_fit;
        }
        self.changed();
    }

    /// Turns the picture by `degrees` (kept within -180..180).
    pub fn turn(&mut self, degrees: f32) {
        if self.picture().is_none() || !degrees.is_finite() {
            return;
        }
        let mut a = self.angle + degrees;
        while a > 180.0 {
            a -= 360.0;
        }
        while a < -180.0 {
            a += 360.0;
        }
        self.angle = a;
        self.changed();
    }

    /// The turn set back to none.
    pub fn reset_turn(&mut self) {
        if self.angle != 0.0 {
            self.angle = 0.0;
            self.changed();
        }
    }

    pub fn flip(&mut self, across: bool) {
        if self.picture().is_none() {
            return;
        }
        if across {
            self.flip_h = !self.flip_h;
        } else {
            self.flip_v = !self.flip_v;
        }
        self.changed();
    }

    /// The picture moved by (dx, dy) screen pixels (not held inside the view, measured).
    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        if self.picture().is_some() && dx.is_finite() && dy.is_finite() {
            self.pan = (self.pan.0 + dx, self.pan.1 + dy);
            self.changed();
        }
    }

    /// The picture pixel under the view's screen point (x, y) (from the view's top left).
    pub fn to_picture(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let p = self.picture()?;
        let (cx, cy) = (self.view.0 / 2.0 + self.pan.0, self.view.1 / 2.0 + self.pan.1);
        let (mut dx, mut dy) = (x - cx, y - cy);
        let (s, c) = (-self.angle).to_radians().sin_cos();
        (dx, dy) = (dx * c - dy * s, dx * s + dy * c);
        if self.flip_h {
            dx = -dx;
        }
        if self.flip_v {
            dy = -dy;
        }
        Some((dx / self.zoom + p.width as f32 / 2.0, dy / self.zoom + p.height as f32 / 2.0))
    }

    /// The colour under the view's screen point (x, y).
    pub fn colour_at(&self, x: f32, y: f32) -> Option<Rgba> {
        let (px, py) = self.to_picture(x, y)?;
        self.picture()?.colour_at(px, py)
    }

    /// The view drawn, `w` × `h` pixels: the picture placed as it is looked at, clear round it.
    pub fn render(&self, w: u32, h: u32) -> Vec<u8> {
        let mut out = vec![0u8; w as usize * h as usize * 4];
        let Some(p) = self.picture() else { return out };
        // the view as drawn may differ a little from the size kept: scale the points
        let (sx, sy) = (self.view.0 / w.max(1) as f32, self.view.1 / h.max(1) as f32);
        // a picture made smaller is averaged over its pixels (a few samples a screen pixel)
        let n = if self.zoom < 0.5 { 3 } else { 1 };
        for j in 0..h {
            for i in 0..w {
                let mut acc = [0.0f32; 4];
                let mut hits = 0.0;
                for a in 0..n {
                    for b in 0..n {
                        let fx = (i as f32 + (a as f32 + 0.5) / n as f32) * sx;
                        let fy = (j as f32 + (b as f32 + 0.5) / n as f32) * sy;
                        let Some((px, py)) = self.to_picture(fx, fy) else { continue };
                        if px < 0.0 || py < 0.0 || px >= p.width as f32 || py >= p.height as f32 {
                            continue;
                        }
                        let k = (py as usize * p.width as usize + px as usize) * 4;
                        if let Some(&[r, g, b, a]) = p.rgba.get(k..k + 4) {
                            let al = f32::from(a) / 255.0;
                            acc = [
                                acc[0] + f32::from(r) * al,
                                acc[1] + f32::from(g) * al,
                                acc[2] + f32::from(b) * al,
                                acc[3] + al,
                            ];
                        }
                        hits += 1.0;
                    }
                }
                let total = (n * n) as f32;
                if hits > 0.0 && acc[3] > 0.0 {
                    let o = (j as usize * w as usize + i as usize) * 4;
                    let [r, g, b, a] = acc;
                    let v = [r / a, g / a, b / a, a / total * 255.0].map(|c| c.round().clamp(0.0, 255.0) as u8);
                    if let Some(px) = out.get_mut(o..o + 4) {
                        px.copy_from_slice(&v);
                    }
                }
            }
        }
        out
    }

    /// The zoom as the palette shows it (measured: cut to one decimal, 6.25 showing "6.2").
    pub fn zoom_text(&self) -> String {
        let v = (self.zoom * 1000.0 + 1e-3).floor() / 10.0;
        format!("{v:.1}")
    }

    /// The picture's thumbnail: its middle square, `side` pixels.
    pub fn thumbnail(p: &Picture, side: u32) -> Vec<u8> {
        let s = p.width.min(p.height) as f32;
        let (x0, y0) = ((p.width as f32 - s) / 2.0, (p.height as f32 - s) / 2.0);
        let mut out = Vec::with_capacity(side as usize * side as usize * 4);
        for j in 0..side {
            for i in 0..side {
                let x = (x0 + (i as f32 + 0.5) * s / side as f32) as usize;
                let y = (y0 + (j as f32 + 0.5) * s / side as f32) as usize;
                let k = (y * p.width as usize + x) * 4;
                out.extend_from_slice(p.rgba.get(k..k + 4).unwrap_or(&[0, 0, 0, 0]));
            }
        }
        out
    }

    /// The look kept between launches put back (the pictures by their files, in order).
    pub fn restore(&mut self, pictures: Vec<Picture>, current: usize, fit: bool, eyedropper: bool) {
        self.pictures = pictures.into_iter().take(MAX_PICTURES).collect();
        self.checked = vec![false; self.pictures.len()];
        self.current = current.min(self.pictures.len().saturating_sub(1));
        self.fit = fit;
        self.eyedropper = eyedropper;
        self.reset_look();
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        // a picture red on its left half, blue on its right
        let mut rgba = Vec::new();
        for _ in 0..h {
            for x in 0..w {
                rgba.extend_from_slice(if x < w / 2 { &[255, 0, 0, 255] } else { &[0, 0, 255, 255] });
            }
        }
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().unwrap();
            wr.write_image_data(&rgba).unwrap();
        }
        out
    }

    fn view() -> SubView {
        let mut v = SubView::default();
        // the measured view: 347 × 172 px at 150 %
        v.set_view(347.0, 172.0, 1.5);
        v
    }

    #[test]
    fn pictures_come_in_fitted_and_fit_to_navigator_fits_with_its_gap() {
        let mut v = view();
        assert!(v.add(Picture::read("a.png", png(1200, 800)).unwrap()));
        // brought in: the view less a pixel round it (measured 21.2)
        assert_eq!(v.zoom_text(), "21.2");
        v.toggle_fit();
        // fitted: less 10 px round it (measured 19.0), off again the zoom from before
        assert_eq!(v.zoom_text(), "19.0");
        v.zoom_step(true, None);
        assert_eq!(v.zoom_text(), "25.0");
        v.toggle_fit();
        assert_eq!(v.zoom_text(), "21.2");
        v.toggle_fit();
        // a tall picture fitted (measured 16.8)
        assert!(v.add(Picture::read("b.png", png(600, 900)).unwrap()));
        assert_eq!(v.zoom_text(), "16.8");
    }

    #[test]
    fn zoom_steps_turns_and_flips_as_measured() {
        let mut v = view();
        v.add(Picture::read("a.png", png(1200, 800)).unwrap());
        let mut seen = Vec::new();
        for _ in 0..4 {
            v.zoom_step(true, None);
            seen.push(v.zoom_text());
        }
        assert_eq!(seen, ["25.0", "33.3", "50.0", "75.0"]);
        for _ in 0..7 {
            v.zoom_step(false, None);
        }
        assert_eq!(v.zoom_text(), "6.2");
        v.turn(-TURN_STEP);
        v.turn(-TURN_STEP);
        assert_eq!(v.angle, -10.0);
        v.reset_turn();
        v.flip(true);
        assert!(v.flip_h && !v.flip_v);
    }

    #[test]
    fn the_colour_under_a_press_follows_pan_and_flip() {
        let mut v = view();
        v.add(Picture::read("a.png", png(100, 50)).unwrap());
        let (cx, cy) = (347.0 / 2.0, 172.0 / 2.0);
        assert_eq!(v.colour_at(cx - 20.0, cy).map(|c| c.rgb_hex()), Some(0xFF0000));
        v.flip(true);
        assert_eq!(v.colour_at(cx - 20.0, cy).map(|c| c.rgb_hex()), Some(0x0000FF));
        // well outside the picture: nothing
        assert_eq!(v.colour_at(1.0, 1.0), None);
        v.pan_by(-1000.0, 0.0);
        assert_eq!(v.colour_at(cx, cy), None);
    }

    #[test]
    fn steps_and_clear_go_through_the_list() {
        let mut v = view();
        for n in ["a", "b", "c"] {
            v.add(Picture::read(&format!("{n}.png"), png(20, 20)).unwrap());
        }
        assert_eq!(v.current, 2);
        assert!(!v.step(true));
        assert!(v.step(false) && v.current == 1);
        assert!(v.clear());
        assert_eq!((v.pictures.len(), v.current, v.picture().map(|p| p.name.as_str())), (2, 1, Some("c")));
        assert!(v.clear() && v.clear());
        assert!(v.picture().is_none() && !v.clear());
        // not a picture
        assert!(Picture::read("x.txt", b"nothing".to_vec()).is_err());
    }

    #[test]
    fn the_view_draws_the_picture_and_its_thumbnail_its_middle() {
        let mut v = view();
        v.add(Picture::read("a.png", png(40, 20)).unwrap());
        let px = v.render(347, 172);
        let at = |x: usize, y: usize| &px[(y * 347 + x) * 4..(y * 347 + x) * 4 + 4];
        assert_eq!(at(173 - 30, 86), &[255, 0, 0, 255]);
        assert_eq!(at(173 + 30, 86), &[0, 0, 255, 255]);
        assert_eq!(at(1, 1)[3], 0);
        let t = SubView::thumbnail(v.picture().unwrap(), 10);
        assert_eq!((&t[0..4], &t[36..40]), (&[255u8, 0, 0, 255][..], &[0u8, 0, 255, 255][..]));
    }
}
