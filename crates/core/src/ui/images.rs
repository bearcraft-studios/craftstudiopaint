//! The pictures the interface shows that the core makes: the colour wheel's ring and square, the
//! navigator's preview, layer thumbnails and the sub tools' stroke previews. A frame names each by
//! an id and a version (and its size in pixels); an app asks for one only when it hasn't that
//! version yet.

use std::collections::HashMap;

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::document::{Layer, LayerKind};
use craftstudiopaint_engine::raster::Raster;
use craftstudiopaint_engine::stroke::{PathPoint, lay_path};
use craftstudiopaint_engine::subtool::BrushSettings;

use crate::editor::Editor;

/// The colour wheel's hue ring and its saturation and value square.
pub const RING: u64 = 1;
pub const SQUARE: u64 = 2;
/// The navigator's preview of the whole canvas.
pub const NAVIGATOR: u64 = 3;
/// The tool settings palette's stroke preview of the sub tool in hand.
pub const SETTINGS_PREVIEW: u64 = 4;
/// The advanced tool settings' stroke (its left half on light grey, measured).
pub const ADVANCED_PREVIEW: u64 = 12;
/// The opacity slider's track: the main colour fading out over a checker.
pub const OPACITY_TRACK: u64 = 5;
/// The colour slider tab's hue, saturation and value tracks.
pub const HUE_TRACK: u64 = 6;
pub const SATURATION_TRACK: u64 = 7;
pub const VALUE_TRACK: u64 = 8;
/// The colour slider tab's red, green and blue tracks.
pub const RED_TRACK: u64 = 9;
pub const GREEN_TRACK: u64 = 10;
pub const BLUE_TRACK: u64 = 11;
/// A face's name drawn in that face (the font list): this plus its place in the list.
pub const FONT_NAME: u64 = 1 << 36;
/// A sub tool's stroke preview: this plus its tool, group and place (8 bits each).
pub const PREVIEW: u64 = 1 << 40;
/// The export preview's picture (the export as it will be written).
pub const EXPORT_PREVIEW: u64 = 13;
/// The Sub View's picture as looked at, and its image list's thumbnails (plus the picture's place).
pub const SUB_VIEW: u64 = 14;
pub const SUB_VIEW_THUMB: u64 = 1 << 32;
/// A layer's thumbnail: this plus its id.
pub const THUMBNAIL: u64 = 1 << 48;
/// A layer's mask thumbnail (plus the layer's id): white where it shows, black where hidden.
pub const MASK_THUMBNAIL: u64 = 1 << 56;

/// A picture for the interface: straight (not premultiplied) RGBA, row by row.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct UiImage {
    pub id: u64,
    pub version: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The biggest picture made, pixels a side.
const MAX_SIDE: u32 = 2048;

/// What a frame asked for: each picture's size and version (and what it needs to be made).
#[derive(Debug, Default)]
pub struct Images {
    wanted: HashMap<u64, Want>,
    made: HashMap<u64, UiImage>,
    /// The settings the export preview's picture is made with.
    export: Option<crate::files::ExportOptions>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Want {
    width: u32,
    height: u32,
    version: u64,
    /// The hue (the square), a share of the picture inside a ring (the ring).
    value: f32,
}

/// A version that changes with the size too.
fn versioned(version: u64, width: u32, height: u32) -> u64 {
    version.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (u64::from(width) << 32 | u64::from(height))
}

impl Images {
    /// Notes that the frame shows picture `id` at `w` × `h` units (`density` pixels a unit);
    /// returns the version to name it by.
    pub fn want(&mut self, id: u64, w: f32, h: f32, density: f32, version: u64, value: f32) -> u64 {
        let px = |v: f32| ((v * density).round().max(1.0) as u32).min(MAX_SIDE);
        let (width, height) = (px(w), px(h));
        let version = versioned(version, width, height);
        self.wanted.insert(id, Want { width, height, version, value });
        version
    }

    /// The settings the export preview's picture is made with (none: no preview open).
    pub fn set_export(&mut self, options: Option<crate::files::ExportOptions>) {
        if self.export != options {
            self.made.remove(&EXPORT_PREVIEW);
        }
        self.export = options;
    }

    /// Whether picture `id` is made at `version` (as `want` named it).
    pub fn has(&self, id: u64, version: u64) -> bool {
        self.made.get(&id).is_some_and(|m| m.version == version)
    }

    /// Picture `id` handed in made (the interface made it from its own state): `rgba` straight,
    /// the size the last `want` asked for.
    pub fn provide(&mut self, id: u64, version: u64, rgba: Vec<u8>) {
        if let Some(w) = self.wanted.get(&id).copied() {
            self.made.insert(id, UiImage { id, version, width: w.width, height: w.height, rgba });
        }
    }

    /// The size in pixels the last `want` of picture `id` asked for.
    pub fn wanted_size(&self, id: u64) -> Option<(u32, u32)> {
        self.wanted.get(&id).map(|w| (w.width, w.height))
    }

    /// Picture `id` as the last frame asked for it.
    pub fn get(&mut self, id: u64, e: &Editor) -> Option<UiImage> {
        let want = *self.wanted.get(&id)?;
        if let Some(img) = self.made.get(&id)
            && img.version == want.version
        {
            return Some(img.clone());
        }
        let rgba = if id == EXPORT_PREVIEW {
            export_preview(e, self.export.as_ref()?, want.width, want.height)
        } else {
            make(id, want, e)?
        };
        let img = UiImage { id, version: want.version, width: want.width, height: want.height, rgba };
        // previews and the wheel are kept; the rest are made again as they change
        self.made.insert(id, img.clone());
        Some(img)
    }

    /// Forgets the pictures (a new document).
    pub fn clear(&mut self) {
        self.made.retain(|id, _| *id < THUMBNAIL && *id != NAVIGATOR);
    }
}

/// The export as it will be written, scaled to `width` × `height` (straight RGBA, clear parts as
/// a checker).
fn export_preview(e: &Editor, o: &crate::files::ExportOptions, width: u32, height: u32) -> Vec<u8> {
    let picture = crate::files::export_picture(e.document(), o);
    let (pw, ph) = (picture.width().max(1), picture.height().max(1));
    let mut out = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        for x in 0..width {
            let sx = (u64::from(x) * u64::from(pw) / u64::from(width.max(1))).min(u64::from(pw - 1)) as u32;
            let sy = (u64::from(y) * u64::from(ph) / u64::from(height.max(1))).min(u64::from(ph - 1)) as u32;
            let [r, g, b, a] = picture.pixel(sx, sy);
            let back: u16 = if (x / 8 + y / 8) % 2 == 0 { 255 } else { 204 };
            let k = 255 - u16::from(a);
            let over = |v: u8| ((u16::from(v) * 255 + back * k + 127) / 255).min(255) as u8;
            out.extend_from_slice(&[over(r), over(g), over(b), 255]);
        }
    }
    out
}

fn make(id: u64, w: Want, e: &Editor) -> Option<Vec<u8>> {
    let (width, height) = (w.width, w.height);
    Some(match id {
        RING => ring(width, height, w.value),
        SQUARE => square(width, height, w.value),
        NAVIGATOR => navigator(e, width, height),
        SETTINGS_PREVIEW => stroke_preview(e.settings(), width, height, w.value, BAND_STROKE, 0x000000, None),
        ADVANCED_PREVIEW => stroke_preview(e.settings(), width, height, w.value, BAND_STROKE, 0x000000, None),
        OPACITY_TRACK => opacity_track(e.colour(), width, height),
        HUE_TRACK | SATURATION_TRACK | VALUE_TRACK => hsv_track(id, e, width, height),
        RED_TRACK | GREEN_TRACK | BLUE_TRACK => rgb_track(id, e.colour(), width, height),
        _ if (FONT_NAME..PREVIEW).contains(&id) => font_name((id - FONT_NAME) as usize, w.value as u32, width, height)?,
        _ if id >= MASK_THUMBNAIL => {
            let layer = e.document().all().into_iter().find(|l| l.id == id - MASK_THUMBNAIL)?;
            mask_thumbnail(layer.mask.as_ref()?, width, height)
        }
        _ if id >= THUMBNAIL => {
            let layer = e.document().all().into_iter().find(|l| l.id == id - THUMBNAIL)?;
            thumbnail(layer, e.document().paper.colour, width, height)
        }
        _ if id >= PREVIEW => {
            let k = id - PREVIEW;
            let (t, g, s) = ((k >> 16) as usize & 0xFF, (k >> 8) as usize & 0xFF, k as usize & 0xFF);
            let sub = e.tools().tools.get(t)?.groups.get(g)?.sub_tools.get(s)?;
            stroke_preview(&sub.settings, width, height, w.value, ROW_STROKE, 0xFFFFFF, None)
        }
        _ => return None,
    })
}

/// Face `i`'s name drawn in its own face, `colour` (`0xRRGGBB`) on clear, its em 55 % of the
/// height, from the left.
fn font_name(i: usize, colour: u32, width: u32, height: u32) -> Option<Vec<u8>> {
    let face = craftstudiopaint_engine::fonts::faces().get(i).copied()?;
    let px = height as f32 * 0.55;
    let mut t =
        craftstudiopaint_engine::text::TextBox::new(&face.info.display(), 2.0, 0.0, px, Rgba::from_rgb_hex(colour));
    t.font = face.info.postscript.clone();
    // the line's middle on the picture's
    let b = t.bounds(72);
    t.y = (height as f32 - (b[3] - b[1])) / 2.0;
    let r = t.render(width, height, 72);
    let mut out = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        for x in 0..width {
            let [pr, pg, pb, pa] = r.pixel(x, y);
            let un = |v: u8| {
                if pa == 0 { 0 } else { ((u32::from(v) * 255 + u32::from(pa) / 2) / u32::from(pa)).min(255) as u8 }
            };
            out.extend_from_slice(&[un(pr), un(pg), un(pb), pa]);
        }
    }
    Some(out)
}

/// The ring's colour at screen angle `theta` (degrees clockwise from +x): red at 210°, the hue
/// rising clockwise (measured), a little short of full strength as measured.
pub fn ring_hue(theta: f32) -> f32 {
    (theta + 150.0).rem_euclid(360.0)
}

/// The screen angle of `hue` on the ring.
pub fn hue_angle(hue: f32) -> f32 {
    (hue - 150.0).rem_euclid(360.0)
}

fn put(out: &mut Vec<u8>, c: [f32; 4]) {
    for v in c {
        out.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
    }
}

fn ring(width: u32, height: u32, thickness: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    let (cx, cy) = (width as f32 / 2.0, height as f32 / 2.0);
    let outer = cx.min(cy);
    let inner = outer * (1.0 - thickness.clamp(0.01, 1.0));
    for j in 0..height {
        for i in 0..width {
            let (dx, dy) = (i as f32 + 0.5 - cx, j as f32 + 0.5 - cy);
            let d = (dx * dx + dy * dy).sqrt();
            let a = (outer - d).clamp(0.0, 1.0) * (d - inner).clamp(0.0, 1.0);
            let hue = ring_hue(dy.atan2(dx).to_degrees());
            let c = Rgba::from_hsv(hue, 1.0, 1.0, 1.0);
            // measured: the ring's strongest channel 239, its weakest 16
            let lift = |v: f32| (16.0 + v * 223.0) / 255.0;
            put(&mut out, [lift(c.r), lift(c.g), lift(c.b), a]);
        }
    }
    out
}

fn square(width: u32, height: u32, hue: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for j in 0..height {
        let v = 1.0 - (j as f32 + 0.5) / height as f32;
        for i in 0..width {
            let s = (i as f32 + 0.5) / width as f32;
            let c = Rgba::from_hsv(hue, s, v, 1.0);
            put(&mut out, [c.r, c.g, c.b, 1.0]);
        }
    }
    out
}

fn opacity_track(colour: Rgba, width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    let cell = (width as f32 / 2.0).max(1.0);
    for j in 0..height {
        // opaque at the top, clear at the bottom
        let a = 1.0 - (j as f32 + 0.5) / height as f32;
        for i in 0..width {
            let check = ((i as f32 / cell) as u32 + (j as f32 / cell) as u32).is_multiple_of(2);
            let bg = if check { 1.0 } else { 0.8 };
            let mix = |c: f32| c * a + bg * (1.0 - a);
            put(&mut out, [mix(colour.r), mix(colour.g), mix(colour.b), 1.0]);
        }
    }
    out
}

fn hsv_track(id: u64, e: &Editor, width: u32, height: u32) -> Vec<u8> {
    let (h, s, v) = e.colour().to_hsv();
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..height {
        for i in 0..width {
            let t = (i as f32 + 0.5) / width as f32;
            let c = match id {
                HUE_TRACK => Rgba::from_hsv(t * 360.0, 1.0, 1.0, 1.0),
                SATURATION_TRACK => Rgba::from_hsv(h, t, v.max(0.05), 1.0),
                _ => Rgba::from_hsv(h, s, t, 1.0),
            };
            put(&mut out, [c.r, c.g, c.b, 1.0]);
        }
    }
    out
}

/// A channel's track: the colour with that channel from none to full (as measured).
fn rgb_track(id: u64, c: Rgba, width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..height {
        for i in 0..width {
            let t = (i as f32 + 0.5) / width as f32;
            let px = match id {
                RED_TRACK => [t, c.g, c.b, 1.0],
                GREEN_TRACK => [c.r, t, c.b, 1.0],
                _ => [c.r, c.g, t, 1.0],
            };
            put(&mut out, px);
        }
    }
    out
}

/// Where a `cw` × `ch` canvas fits in a `width` × `height` picture: its scale and offset.
pub fn fit(cw: u32, ch: u32, width: f32, height: f32) -> (f32, f32, f32) {
    let s = (width / cw.max(1) as f32).min(height / ch.max(1) as f32);
    (s, (width - cw as f32 * s) / 2.0, (height - ch as f32 * s) / 2.0)
}

/// A pixel of `r` (premultiplied) at a point of the canvas, or clear outside it.
fn sample(r: &Raster, x: f32, y: f32) -> [f32; 4] {
    if x < 0.0 || y < 0.0 || x >= r.width() as f32 || y >= r.height() as f32 {
        return [0.0; 4];
    }
    let p = r.pixel(x as u32, y as u32);
    p.map(|v| f32::from(v) / 255.0)
}

/// The canvas worked out, fitted into the picture; clear round it.
fn navigator(e: &Editor, width: u32, height: u32) -> Vec<u8> {
    let picture = e.composite();
    let (cw, ch) = e.canvas_size();
    let (s, ox, oy) = fit(cw, ch, width as f32, height as f32);
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for j in 0..height {
        for i in 0..width {
            let (x, y) = ((i as f32 + 0.5 - ox) / s, (j as f32 + 0.5 - oy) / s);
            let [r, g, b, a] = sample(picture, x, y);
            let inside = x >= 0.0 && y >= 0.0 && x < cw as f32 && y < ch as f32;
            if !inside {
                put(&mut out, [0.0; 4]);
            } else {
                // the picture is premultiplied over the paper (or clear without it): shown over
                // the checker's white where clear
                let bg = 1.0 - a;
                put(&mut out, [r + bg, g + bg, b + bg, 1.0]);
            }
        }
    }
    out
}

/// A layer's thumbnail: its pixels fitted over a checker (a fill or gradient layer its colours).
fn thumbnail(layer: &Layer, paper: Rgba, width: u32, height: u32) -> Vec<u8> {
    let (cw, ch) = (layer.pixels.width(), layer.pixels.height());
    let (s, ox, oy) = fit(cw, ch, width as f32, height as f32);
    let cell = (width as f32 / 6.0).max(2.0);
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    let _ = paper;
    for j in 0..height {
        for i in 0..width {
            let (x, y) = ((i as f32 + 0.5 - ox) / s, (j as f32 + 0.5 - oy) / s);
            let inside = x >= 0.0 && y >= 0.0 && x < cw as f32 && y < ch as f32;
            if !inside {
                put(&mut out, [0.0; 4]);
                continue;
            }
            let [r, g, b, a] = match layer.kind {
                LayerKind::Fill => [layer.fill.r, layer.fill.g, layer.fill.b, 1.0],
                LayerKind::Gradient => {
                    let t = (y / ch.max(1) as f32).clamp(0.0, 1.0);
                    let g = layer.gradient.as_ref();
                    let first = g.and_then(|g| g.stops.first()).map_or(Rgba::BLACK, |s| s.colour);
                    let last = g.and_then(|g| g.stops.last()).map_or(Rgba::WHITE, |s| s.colour);
                    let c = first.lerp(last, t);
                    [c.r, c.g, c.b, 1.0]
                }
                _ => sample(&layer.pixels, x, y),
            };
            let check = ((i as f32 / cell) as u32 + (j as f32 / cell) as u32).is_multiple_of(2);
            let bg = if check { 1.0 } else { 0.8 } * (1.0 - a);
            put(&mut out, [r + bg, g + bg, b + bg, 1.0]);
        }
    }
    out
}

/// A mask's thumbnail: white where the layer shows, black where it is hidden.
fn mask_thumbnail(mask: &craftstudiopaint_engine::document::Mask, width: u32, height: u32) -> Vec<u8> {
    let (cw, ch) = (mask.hidden.width(), mask.hidden.height());
    let (s, ox, oy) = fit(cw, ch, width as f32, height as f32);
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for j in 0..height {
        for i in 0..width {
            let (x, y) = ((i as f32 + 0.5 - ox) / s, (j as f32 + 0.5 - oy) / s);
            if !(x >= 0.0 && y >= 0.0 && x < cw as f32 && y < ch as f32) {
                put(&mut out, [0.0; 4]);
                continue;
            }
            let v = 1.0 - sample(&mask.hidden, x, y)[3];
            put(&mut out, [v, v, v, 1.0]);
        }
    }
    out
}

/// Where a stroke preview runs, in units of the interface (measured at 150 %): a sine through
/// `mid` (from the picture's left and top; a negative `mid_x` or `mid_y` puts it in the picture's
/// middle) with its amplitude and period, its ends `half` either side, the brush no wider than
/// `cap`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewShape {
    pub mid_x: f32,
    pub mid_y: f32,
    pub half: f32,
    pub amplitude: f32,
    pub period: f32,
    pub cap: f32,
}

/// A sub tool row's stroke (measured: the middle 94.5 px from the row's left and 17 px down, the
/// ends 71.5 px either side, 7.15 px high, a period of 122.75 px, the brush capped at 18 px).
pub const ROW_STROKE: PreviewShape =
    PreviewShape { mid_x: 63.0, mid_y: 11.33, half: 47.7, amplitude: 4.77, period: 81.8, cap: 12.0 };
/// The tool settings band's stroke (measured: centred, its ends 122.5 px either side, 12.3 px
/// high, a period of 201.5 px, capped at 31.6 px).
pub const BAND_STROKE: PreviewShape =
    PreviewShape { mid_x: -1.0, mid_y: -1.0, half: 81.7, amplitude: 8.2, period: 134.3, cap: 21.0 };
/// A sub tool row's preview area, units (measured: the preview cache's area).
pub const ROW_AREA: (f32, f32) = (191.0, 35.0);
/// The pressure at the stroke's middle; it falls straight to nothing at both ends (measured: the
/// G-pen's 10 px drawn 8.8 px wide there, sizes from 30 px up 16 px under the 18 px cap).
const PREVIEW_PRESSURE: f32 = 0.89;

/// A stroke drawn with `settings` across a `width` × `height` picture (`density` pixels a unit)
/// along `shape`, in `colour`; on `background` when given, else clear. The brush keeps its size in
/// pixels up to the shape's cap, pressed hardest in the middle and lifting to nothing at both ends
/// (measured).
pub fn stroke_preview(
    settings: &BrushSettings,
    width: u32,
    height: u32,
    density: f32,
    shape: PreviewShape,
    colour: u32,
    background: Option<u32>,
) -> Vec<u8> {
    let d = if density.is_finite() && density > 0.0 { density } else { 1.0 };
    // a brush wider than the cap is drawn as if zoomed out to it, everything about it smaller
    // alike (measured: the droplet spray's 250 px brush shows its 20 px drops as specks)
    let k = (shape.cap * d / settings.size_px()).min(1.0);
    let mut s = settings.zoomed(k);
    // the papers keep their grain (measured: the charcoal's and chalk's previews as crisp as their
    // strokes)
    s.texture.scale = settings.texture.scale;
    s.dual.texture.scale = settings.dual.texture.scale;
    // erasers and blending tools show their shape as a plain stroke like the rest (measured: their
    // rows white strokes too), so no erasing or mixing on the picture; the colour stays the one
    // asked for (measured: white whatever the main colour, so no colour jitter either)
    s.ink.blend = craftstudiopaint_engine::subtool::BlendMode::Normal;
    s.ink.mixing = craftstudiopaint_engine::subtool::ColourMixing::None;
    s.jitter = craftstudiopaint_engine::subtool::ColourJitter::off();
    let (w, h) = (width as f32, height as f32);
    let mid_x = if shape.mid_x < 0.0 { w / 2.0 } else { shape.mid_x * d };
    let mid_y = if shape.mid_y < 0.0 { h / 2.0 } else { shape.mid_y * d };
    let (half, amp, period) = (shape.half * d, shape.amplitude * d, (shape.period * d).max(1.0));
    let n = 96;
    let path: Vec<PathPoint> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let x = mid_x - half + 2.0 * half * t;
            // measured: rising from the left end, down through the middle, up again at the right
            let y = mid_y + amp * ((x - mid_x) / period * std::f32::consts::TAU).sin();
            let pressure = PREVIEW_PRESSURE * (1.0 - (2.0 * t - 1.0).abs());
            PathPoint {
                x,
                y,
                pressure,
                tilt: 1.0,
                azimuth: 0.0,
                twist: 0.0,
                time: f64::from(t) * 0.5,
                speed: 4.0 * half,
                scale: 1.0,
                opacity: 1.0,
            }
        })
        .collect();
    let main = Rgba::from_rgb_hex(colour);
    let dabs = lay_path(&s, &path, main, main, 1.0, 7);
    let mut r = Raster::new(width, height);
    let before = r.clone();
    let mut p = craftstudiopaint_engine::paint::StrokePaint::new(&before, &s, main, 7);
    p.paint(&dabs, &mut r);
    p.finish(&mut r);
    let bg = background.map(Rgba::from_rgb_hex);
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for j in 0..height {
        for i in 0..width {
            let [pr, pg, pb, pa] = r.pixel(i, j).map(|v| f32::from(v) / 255.0);
            match bg {
                Some(b) => put(&mut out, [pr + b.r * (1.0 - pa), pg + b.g * (1.0 - pa), pb + b.b * (1.0 - pa), 1.0]),
                None => {
                    let un = |c: f32| if pa > 0.0 { c / pa } else { 0.0 };
                    put(&mut out, [un(pr), un(pg), un(pb), pa]);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    #[test]
    fn the_ring_runs_round_the_hues_as_measured() {
        // red at 210°, yellow at the top, blue at the bottom
        assert!((ring_hue(210.0) - 0.0).abs() < 1e-3 && (ring_hue(270.0) - 60.0).abs() < 1e-3);
        assert!((ring_hue(90.0) - 240.0).abs() < 1e-3);
        assert!((hue_angle(ring_hue(37.0)) - 37.0).abs() < 1e-3);
        let r = ring(40, 40, 0.15);
        // the middle is clear, the rim at the left (180°: hue 330) a pink-red
        assert_eq!(r[(20 * 40 + 20) * 4 + 3], 0);
        let at = (20 * 40 + 1) * 4;
        assert!(r[at + 3] > 200 && r[at] > 200 && r[at + 1] < 40, "{:?}", &r[at..at + 4]);
    }

    #[test]
    fn the_square_goes_white_to_hue_and_down_to_black() {
        let s = square(10, 10, 0.0);
        assert!(s[0] > 225 && s[1] > 225);
        let tr = 9 * 4;
        assert!(s[tr] > 230 && s[tr + 1] < 30);
        let bottom = (9 * 10 + 5) * 4;
        assert!(s[bottom] < 30);
    }

    #[test]
    fn previews_and_thumbnails_show_what_is_painted() {
        let mut e = Editor::new(Document::new(64, 48, 72));
        let mut images = Images::default();
        // the pencil's preview draws something white on clear
        let v = images.want(PREVIEW | (1 << 16), 60.0, 20.0, 2.0, 1, 0.0);
        let img = images.get(PREVIEW | (1 << 16), &e).expect("preview");
        assert_eq!((img.width, img.height, img.version), (120, 40, v));
        assert!(img.rgba.chunks(4).any(|p| p[3] > 40 && p[0] > 200));
        assert!(img.rgba.chunks(4).any(|p| p[3] == 0));
        // a clear layer's thumbnail is the checker; the navigator shows the white paper
        let id = THUMBNAIL + e.layer();
        images.want(id, 30.0, 20.0, 1.0, 1, 0.0);
        let t = images.get(id, &e).expect("thumbnail");
        assert!(t.rgba.chunks(4).any(|p| p[0] == 255) && t.rgba.chunks(4).any(|p| p[0] == 204));
        e.flush();
        images.want(NAVIGATOR, 64.0, 64.0, 1.0, 1, 0.0);
        let n = images.get(NAVIGATOR, &e).expect("navigator");
        // the canvas fitted across, clear above and below it
        assert_eq!(n.rgba[3], 0);
        let mid = (32 * 64 + 32) * 4;
        assert_eq!(&n.rgba[mid..mid + 4], &[255, 255, 255, 255]);
        // an id nothing asked for gives nothing
        assert!(images.get(99, &e).is_none());
    }
}

#[cfg(test)]
mod probe {
    use super::*;

    /// Prints a default sub tool's row preview's width profile (a probe, run by hand).
    #[test]
    #[ignore]
    fn probe_preview_widths() {
        let set = craftstudiopaint_engine::tools::ToolSet::defaults();
        let who = std::env::var("PROBE").unwrap_or_else(|_| "0/0/0".into());
        let ix: Vec<usize> = who.split('/').filter_map(|v| v.parse().ok()).collect();
        let sub = &set.tools[ix[0]].groups[ix[1]].sub_tools[ix[2]];
        let (w, h) = (287u32, 53u32);
        let mut st = sub.settings.clone();
        if let Some(v) = std::env::var("PROBE_SIZE").ok().and_then(|v| v.parse::<f32>().ok()) {
            st.set_size_px(v);
        }
        if std::env::var("PROBE_FLAT").is_ok() {
            st.size_effector = craftstudiopaint_engine::dynamics::Effector::off();
        }
        println!("size effector {:?}", st.size_effector);
        let px = stroke_preview(&st, w, h, 1.5, ROW_STROKE, 0xFFFFFF, None);
        let mut prof = Vec::new();
        for x in 0..w {
            let s: f32 = (0..h).map(|y| f32::from(px[((y * w + x) * 4 + 3) as usize]) / 255.0).sum();
            prof.push(s);
        }
        let peak = prof.iter().cloned().fold(0.0, f32::max);
        println!("{} size {} peak {peak}", sub.name, sub.settings.size_px());
        for x in (20..200).step_by(10) {
            print!("({x},{:.2}) ", prof[x as usize]);
        }
        println!();
    }
}
