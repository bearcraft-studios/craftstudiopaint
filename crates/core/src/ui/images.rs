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
use craftstudiopaint_engine::tools::SubTool;

use crate::editor::Editor;

/// The colour wheel's hue ring and its saturation and value square.
pub const RING: u64 = 1;
pub const SQUARE: u64 = 2;
/// The colour settings dialog's square (saturation across, value down, at a hue) and its hue bar
/// (red at the foot, the hues rising up it: measured).
pub const PICK_SQUARE: u64 = 15;
pub const PICK_HUE: u64 = 16;
/// Its other ways: the hue ring (its band's share of the radius), the disc at a value, the value bar
/// at a hue and saturation (`hue * 1000 + saturation * 999`, rounded).
pub const PICK_RING: u64 = 17;
pub const PICK_DISC: u64 = 18;
pub const PICK_VALUE: u64 = 19;
/// The square and bar for the other round buttons (S, V, R, G, B, L, a, b), made from the dialog's
/// colour and button.
pub const PICK_AXIS_SQUARE: u64 = 20;
pub const PICK_AXIS_BAR: u64 = 21;
/// The navigator's preview of the whole canvas.
pub const NAVIGATOR: u64 = 3;
/// The tool settings palette's stroke preview of the sub tool in hand.
pub const SETTINGS_PREVIEW: u64 = 4;
/// The phone's of the same: its wave runs over most of the band (measured).
pub const PHONE_PREVIEW: u64 = 34;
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
/// The colour slider tab's CMYK tracks (each ink from none to full, the others as shown) and its
/// L*a*b* tracks (each number across its range, the others the colour's).
pub const CYAN_TRACK: u64 = 22;
pub const MAGENTA_TRACK: u64 = 23;
pub const YELLOW_TRACK: u64 = 24;
pub const BLACK_TRACK: u64 = 25;
pub const LAB_L_TRACK: u64 = 26;
pub const LAB_A_TRACK: u64 = 27;
pub const LAB_B_TRACK: u64 = 28;
/// The colour wheel's triangle of lightness (white at its top corner, black at its foot) and
/// saturation (the hue itself at its right corner) at a hue.
pub const TRIANGLE: u64 = 29;
/// The tablet's opacity readout: a dark checkerboard disc (measured: #151515 and #1A1A1A squares
/// a sixth of its width, the first edge 3.2/30 of it in from its box's left and top, the corner
/// square the lighter).
pub const CHECKER_DISC: u64 = 30;
/// The tablet's opacity track: the main colour fading out over a white and #7F7F7F checker of
/// squares 2.5/6 of its width, its ends round (measured).
pub const ROUND_OPACITY_TRACK: u64 = 31;
/// The phone layout's clear colour: a disc of white and #7F7F7F squares, three and a bit across
/// (measured: 13 px squares on a 43 px disc).
pub const CLEAR_DISC: u64 = 33;
/// A face's name drawn in that face (the font list): this plus its place in the list.
pub const FONT_NAME: u64 = 1 << 36;
/// A sub tool's stroke preview: this plus its number ([`sub_tool_picture`]).
pub const PREVIEW: u64 = 1 << 40;
/// A sub tool's own icon: this plus the same.
pub const SUB_TOOL_ICON: u64 = 1 << 42;

/// The number of the picture of kind `base` ([`PREVIEW`] or [`SUB_TOOL_ICON`]) of sub tool `sub`: by which
/// sub tool it is, never by its place, which is another one's once a list changes. (Short of the next
/// kind's numbers for the first million million sub tools.)
pub(crate) fn sub_tool_picture(base: u64, sub: &SubTool) -> u64 {
    base + sub.id.number()
}

/// The export preview's picture (the export as it will be written).
pub const EXPORT_PREVIEW: u64 = 13;
/// The watermark settings page's preview: the output with the watermark laid on it.
pub const WATERMARK_PREVIEW: u64 = 32;
/// The foil window's tilting picture.
pub const FOIL_PREVIEW: u64 = 35;
/// The Sub View's picture as looked at, and its image list's thumbnails (plus the picture's place).
pub const SUB_VIEW: u64 = 14;
pub const SUB_VIEW_THUMB: u64 = 1 << 32;
/// A cel's thumbnail in the Timeline palette: this plus its layer's id (below the page manager's
/// pictures, `story::PAGE_THUMB`).
pub const CEL_THUMBNAIL: u64 = 1 << 43;
/// A layer's thumbnail: this plus its id.
pub const THUMBNAIL: u64 = 1 << 48;
/// A layer's mask thumbnail (plus the layer's id): white where it shows, black where hidden.
pub const MASK_THUMBNAIL: u64 = 1 << 56;
/// A layer thumbnail's way of showing (the layer palette's display options): only the box round
/// the layer's drawn pixels (Show only layer area), and one flat colour under clear pixels instead
/// of the checker (Display transparent area off, read; the paper's colour, white without paper:
/// GUESS).
pub const THUMB_AREA: u8 = 1;
pub const THUMB_FLAT: u8 = 2;
/// A sub tool row's stroke drawn dark, for the light interface's rows (measured on the phone).
pub const ROW_DARK: u8 = 4;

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
    /// The settings each stroke picture shows a stroke of, and their version.
    strokes: HashMap<u64, Stroke>,
    /// Something is being pressed or dragged: a stroke that takes long to draw waits till it is let go.
    pub(super) held: bool,
    /// The export preview's picture as written.
    export: Option<std::sync::Arc<super::export_look::Written>>,
    /// What the foil window's picture is drawn from, and how long the last one took, milliseconds.
    foil: Option<super::foil::Shot>,
    foil_took: f64,
    /// The settings the watermark page's preview is made with.
    watermark: Option<crate::files::ExportOptions>,
    /// The output under the watermark page's preview as last made (what it was made from, its
    /// size, the picture premultiplied): made again only when they change.
    watermark_base: Option<(String, u32, u32, Raster)>,
    /// The colour settings dialog its other round buttons' pictures are made from.
    pick: Option<super::dialog::ColourPick>,
    /// The inks the CMYK page shows (its tracks are made from them).
    inks: [f32; 4],
    /// The page manager's pages' own pictures (by their image id).
    pages: HashMap<u64, std::sync::Arc<crate::story::Preview>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Want {
    width: u32,
    height: u32,
    version: u64,
    /// The hue (the square), a share of the picture inside a ring (the ring).
    value: f32,
    /// A layer thumbnail's way of showing (`THUMB_AREA`, `THUMB_FLAT`).
    flags: u8,
}

/// What a stroke picture shows a stroke of.
#[derive(Debug)]
struct Stroke {
    settings: BrushSettings,
    /// A number no other settings had since the app started.
    version: u64,
    /// The sub tool's number.
    of: u64,
    /// How long it took to draw the last time, milliseconds.
    took: f64,
}

/// A stroke's picture that takes longer isn't drawn at every step of a slider (measured in a test build,
/// a row's and the band's together: 7 ms for most of our brushes, 264 for the slowest).
const SLOW_MS: f64 = 8.0;

/// A version that changes with the size too.
pub(super) fn versioned(version: u64, width: u32, height: u32) -> u64 {
    version.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (u64::from(width) << 32 | u64::from(height))
}

impl Images {
    /// Notes that the frame shows picture `id` at `w` × `h` units (`density` pixels a unit);
    /// returns the version to name it by.
    pub fn want(&mut self, id: u64, w: f32, h: f32, density: f32, version: u64, value: f32) -> u64 {
        let px = |v: f32| ((v * density).round().max(1.0) as u32).min(MAX_SIDE);
        let (width, height) = (px(w), px(h));
        let version = versioned(version, width, height);
        self.wanted.insert(id, Want { width, height, version, value, flags: 0 });
        version
    }

    /// `want` for a layer's thumbnail shown as `flags` says (`THUMB_AREA`, `THUMB_FLAT`): another
    /// way of showing is another version.
    #[allow(clippy::too_many_arguments)]
    pub fn want_thumb(&mut self, id: u64, w: f32, h: f32, density: f32, version: u64, cell: f32, flags: u8) -> u64 {
        let version = self.want(id, w, h, density, version ^ (u64::from(flags) << 56), cell);
        if let Some(x) = self.wanted.get_mut(&id) {
            x.flags = flags;
        }
        version
    }

    /// `want_thumb` for the picture `id` of a stroke `sub` draws: another version whenever its settings
    /// aren't those it was last wanted with. It is drawn from these, whatever is in hand by the time the
    /// app asks for it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn want_stroke(
        &mut self,
        id: u64,
        w: f32,
        h: f32,
        density: f32,
        sub: &SubTool,
        pixels: f32,
        flags: u8,
    ) -> u64 {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let version = match self.strokes.get(&id) {
            Some(s) if s.settings == sub.settings => s.version,
            Some(s) if self.held && s.took > SLOW_MS && s.of == sub.id.number() => s.version,
            last => {
                let took = last.map_or(0.0, |s| s.took);
                let version = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                self.strokes.insert(id, Stroke { settings: sub.settings.clone(), version, of: sub.id.number(), took });
                version
            }
        };
        self.want_thumb(id, w, h, density, version, pixels, flags)
    }

    /// The export preview's picture as written (none: not yet, or no preview open).
    pub(super) fn set_export(&mut self, written: Option<std::sync::Arc<super::export_look::Written>>) {
        self.export = written;
    }

    /// What the foil window's picture is drawn from (none: the window isn't open).
    pub(super) fn set_foil(&mut self, shot: Option<super::foil::Shot>) {
        if shot.is_none() {
            self.made.remove(&FOIL_PREVIEW);
        }
        self.foil = shot;
    }

    /// How long the foil window's last picture took to draw, milliseconds.
    pub(super) fn foil_took(&self) -> f64 {
        self.foil_took
    }

    #[cfg(test)]
    pub(super) fn pretend_foil_took(&mut self, ms: f64) {
        self.foil_took = ms;
    }

    pub(super) fn forget_foil_took(&mut self) {
        self.foil_took = 0.0;
    }

    /// The settings the watermark page's preview is made with (none: the page isn't open).
    pub fn set_watermark(&mut self, options: Option<crate::files::ExportOptions>) {
        if options.is_none() {
            self.watermark_base = None;
        }
        self.watermark = options;
    }

    /// A page's own picture for the page manager's image `id`.
    pub fn set_page(&mut self, id: u64, picture: std::sync::Arc<crate::story::Preview>) {
        self.pages.insert(id, picture);
    }

    /// The inks the CMYK page's tracks are made from.
    pub fn set_inks(&mut self, inks: [f32; 4]) {
        self.inks = inks;
    }

    /// The colour settings dialog the round buttons' pictures are made from (none: it isn't open).
    pub fn set_pick(&mut self, pick: Option<super::dialog::ColourPick>) {
        self.pick = pick;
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
        let rgba = if let Some(s) = self.strokes.get_mut(&id) {
            let from = std::time::Instant::now();
            let rgba = stroke_picture(id, want, &s.settings);
            s.took = from.elapsed().as_secs_f64() * 1000.0;
            rgba
        } else if (super::story::PAGE_THUMB..THUMBNAIL).contains(&id) {
            let p = self.pages.get(&id)?;
            scaled(p, want.width.max(1), want.height.max(1))
        } else if (SUB_TOOL_ICON..CEL_THUMBNAIL).contains(&id) {
            sub_tool_icon(id, want, e)?
        } else if id == EXPORT_PREVIEW {
            export_preview(self.export.as_ref()?, want.width, want.height)
        } else if id == FOIL_PREVIEW {
            let from = std::time::Instant::now();
            let rgba = self.foil.as_ref()?.draw(want.width, want.height);
            self.foil_took = from.elapsed().as_secs_f64() * 1000.0;
            rgba
        } else if id == WATERMARK_PREVIEW {
            let o = self.watermark.clone()?;
            watermark_preview(e, &o, &mut self.watermark_base, want.width, want.height)
        } else if (CYAN_TRACK..=BLACK_TRACK).contains(&id) {
            ink_track((id - CYAN_TRACK) as usize, self.inks, want.width.max(1), want.height.max(1))
        } else if id == PICK_AXIS_SQUARE || id == PICK_AXIS_BAR {
            let c = self.pick.as_ref()?;
            let (w, h) = (want.width.max(1), want.height.max(1));
            let mut out = Vec::with_capacity(w as usize * h as usize * 4);
            for y in 0..h {
                let ty = (y as f32 + 0.5) / h as f32;
                for x in 0..w {
                    let rgb = if id == PICK_AXIS_SQUARE {
                        c.square_colour((x as f32 + 0.5) / w as f32, ty)
                    } else {
                        c.bar_colour(ty)
                    };
                    out.extend_from_slice(&[(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255]);
                }
            }
            out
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
        self.made.retain(|id, _| *id < CEL_THUMBNAIL && *id != NAVIGATOR);
    }
}

/// A page's picture scaled to `width` x `height` (each pixel the mean of those it covers), over
/// white where clear.
/// Sub tool `id`'s own icon in a picture as `w` wants it: whole, its sides in proportion, in the middle,
/// clear round it.
fn sub_tool_icon(id: u64, w: Want, e: &Editor) -> Option<Vec<u8>> {
    let mut subs = e.tools().tools.iter().flat_map(|t| &t.groups).flat_map(|g| &g.sub_tools);
    let sub = subs.find(|s| sub_tool_picture(SUB_TOOL_ICON, s) == id)?;
    let (pw, ph, px) = crate::imports::picture_rgba("icon", sub.icon_picture.as_ref()?).ok()?;
    let (width, height) = (w.width.max(1), w.height.max(1));
    let times = (width as f32 / pw as f32).min(height as f32 / ph as f32);
    let (left, top) = ((width as f32 - pw as f32 * times) / 2.0, (height as f32 - ph as f32 * times) / 2.0);
    // each pixel the mean of three by three points in it, its colours weighed by how opaque they are
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0u32; 4];
            for k in 0..9u32 {
                let u = (x as f32 + ((k % 3) as f32 + 0.5) / 3.0 - left) / times;
                let v = (y as f32 + ((k / 3) as f32 + 0.5) / 3.0 - top) / times;
                if u < 0.0 || v < 0.0 || u >= pw as f32 || v >= ph as f32 {
                    continue;
                }
                let i = ((v as u32 * pw + u as u32) * 4) as usize;
                let Some([r, g, b, a]) = px.get(i..i + 4).and_then(|p| <[u8; 4]>::try_from(p).ok()) else { continue };
                for (s, c) in sum.iter_mut().zip([r, g, b]) {
                    *s += u32::from(c) * u32::from(a);
                }
                sum[3] += u32::from(a);
            }
            let of = |c: u32| c.checked_div(sum[3]).unwrap_or(0) as u8;
            out.extend_from_slice(&[of(sum[0]), of(sum[1]), of(sum[2]), (sum[3] / 9) as u8]);
        }
    }
    Some(out)
}

fn scaled(p: &crate::story::Preview, width: u32, height: u32) -> Vec<u8> {
    let (pw, ph) = (p.width.max(1), p.height.max(1));
    let mut out = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        let (y0, y1) = (y * ph / height, ((y + 1) * ph).div_ceil(height).max(y * ph / height + 1).min(ph));
        for x in 0..width {
            let (x0, x1) = (x * pw / width, ((x + 1) * pw).div_ceil(width).max(x * pw / width + 1).min(pw));
            let mut sum = [0u32; 3];
            let mut n = 0u32;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let at = ((sy * pw + sx) * 4) as usize;
                    let [r, g, b, a] = p.rgba.get(at..at + 4).and_then(|v| v.try_into().ok()).unwrap_or([255u8; 4]);
                    let a = u32::from(a);
                    for (s, v) in sum.iter_mut().zip([r, g, b]) {
                        *s += (u32::from(v) * a + 255 * (255 - a)) / 255;
                    }
                    n += 1;
                }
            }
            let n = n.max(1);
            out.extend_from_slice(&[(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, 255]);
        }
    }
    out
}

/// The export preview's picture: the file as written for the formats that lose detail (ours: read
/// back, so their loss shows), else the export's picture, scaled to `width` × `height`; over a
/// checker where clear.
fn export_preview(written: &super::export_look::Written, width: u32, height: u32) -> Vec<u8> {
    let (pw, ph, rgba) = (written.width, written.height, &written.rgba);
    let (pw, ph) = (pw.max(1), ph.max(1));
    let mut out = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        for x in 0..width {
            let sx = (u64::from(x) * u64::from(pw) / u64::from(width.max(1))).min(u64::from(pw - 1)) as usize;
            let sy = (u64::from(y) * u64::from(ph) / u64::from(height.max(1))).min(u64::from(ph - 1)) as usize;
            let at = (sy * pw as usize + sx) * 4;
            let [r, g, b, a] = rgba.get(at..at + 4).and_then(|p| p.try_into().ok()).unwrap_or([0u8; 4]);
            let back: u16 = if (x / 8 + y / 8) % 2 == 0 { 255 } else { 204 };
            let (a, k) = (u16::from(a), 255 - u16::from(a));
            let over = |v: u8| ((u16::from(v) * a + back * k + 127) / 255).min(255) as u8;
            out.extend_from_slice(&[over(r), over(g), over(b), 255]);
        }
    }
    out
}

/// The watermark page's preview: the export's picture without its watermark and noise (kept in
/// `base` while what it is made from stays), scaled to `width` x `height`, the watermark laid on it
/// at that size; over a checker where clear (straight RGBA).
fn watermark_preview(
    e: &Editor,
    o: &crate::files::ExportOptions,
    base: &mut Option<(String, u32, u32, Raster)>,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let (width, height) = (width.max(1), height.max(1));
    let bare = crate::files::ExportOptions {
        watermark: Default::default(),
        noise: Default::default(),
        preview: false,
        ..o.clone()
    };
    let key = format!("{}:{bare:?}", e.revision());
    let fresh = base.as_ref().is_none_or(|(k, w, h, _)| *k != key || (*w, *h) != (width, height));
    if fresh {
        let picture = crate::files::export_picture(e.document(), &bare);
        let (pw, ph) = (picture.width().max(1), picture.height().max(1));
        let mut small = Raster::new(width, height);
        for y in 0..height {
            for x in 0..width {
                let sx = (u64::from(x) * u64::from(pw) / u64::from(width)).min(u64::from(pw - 1)) as u32;
                let sy = (u64::from(y) * u64::from(ph) / u64::from(height)).min(u64::from(ph - 1)) as u32;
                small.set_pixel(x, y, picture.pixel(sx, sy));
            }
        }
        *base = Some((key, width, height, small));
    }
    let Some((_, _, _, small)) = base.as_ref() else { return Vec::new() };
    let mut r = small.clone();
    let doc = e.document();
    o.watermark.lay_at(&mut r, o.out_size(doc.width, doc.height, doc.dpi));
    let rgba = crate::files::straight(&r);
    let mut out = Vec::with_capacity(rgba.len());
    for (i, [cr, cg, cb, a]) in rgba.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (i as u32 % width, i as u32 / width);
        let back: u16 = if (x / 8 + y / 8) % 2 == 0 { 255 } else { 204 };
        let (a, k) = (u16::from(*a), 255 - u16::from(*a));
        let over = |v: u8| ((u16::from(v) * a + back * k + 127) / 255).min(255) as u8;
        out.extend_from_slice(&[over(*cr), over(*cg), over(*cb), 255]);
    }
    out
}

fn make(id: u64, w: Want, e: &Editor) -> Option<Vec<u8>> {
    let (width, height) = (w.width, w.height);
    Some(match id {
        RING => ring(width, height, w.value),
        SQUARE | PICK_SQUARE => square(width, height, w.value),
        PICK_HUE => hue_bar(width, height),
        PICK_RING => ring(width, height, w.value),
        PICK_DISC => disc(width, height, w.value),
        PICK_VALUE => value_bar(width, height, (w.value / 1000.0).floor(), (w.value % 1000.0) / 999.0),
        NAVIGATOR => navigator(e, width, height),
        OPACITY_TRACK => opacity_track(e.colour(), width, height),
        CHECKER_DISC => checker_disc(width, height, (CHECKER_LIGHT, CHECKER_DARK), 6.0),
        CLEAR_DISC => checker_disc(width, height, (0xFFFFFF, 0x7F7F7F), 43.0 / 13.0),
        ROUND_OPACITY_TRACK => round_opacity_track(e.colour(), width, height),
        HUE_TRACK | SATURATION_TRACK | VALUE_TRACK => hsv_track(id, e, width, height),
        RED_TRACK | GREEN_TRACK | BLUE_TRACK => rgb_track(id, e.colour(), width, height),
        LAB_L_TRACK | LAB_A_TRACK | LAB_B_TRACK => lab_track(id, e.colour(), width, height),
        TRIANGLE => triangle(width, height, w.value),
        _ if (FONT_NAME..PREVIEW).contains(&id) => font_name((id - FONT_NAME) as usize, w.value as u32, width, height)?,
        _ if id >= MASK_THUMBNAIL => {
            let layer = e.document().all().into_iter().find(|l| l.id == id - MASK_THUMBNAIL)?;
            mask_thumbnail(layer.mask.as_ref()?, width, height)
        }
        _ if (CEL_THUMBNAIL..super::story::PAGE_THUMB).contains(&id) => {
            // the Timeline palette's: transparent parts white (GUESS: its display settings as shipped)
            let layer = e.document().all().into_iter().find(|l| l.id == id - CEL_THUMBNAIL)?;
            let checker = e.prefs().checker.map(|c| {
                let c = Rgba::from_rgb_hex(c);
                [c.r, c.g, c.b]
            });
            thumbnail(layer, width, height, w.value, w.flags, Ground { checker, flat: Some([1.0, 1.0, 1.0]) })
        }
        _ if id >= THUMBNAIL => {
            let layer = e.document().all().into_iter().find(|l| l.id == id - THUMBNAIL)?;
            // Display transparent area off: the paper's colour, white without paper (GUESS)
            let paper = &e.document().paper;
            let c = if paper.present { paper.colour } else { Rgba::WHITE };
            let flat = (w.flags & THUMB_FLAT != 0).then_some([c.r, c.g, c.b]);
            // the checker in Preferences › Canvas › Transparency's colours (read)
            let checker = e.prefs().checker.map(|c| {
                let c = Rgba::from_rgb_hex(c);
                [c.r, c.g, c.b]
            });
            thumbnail(layer, width, height, w.value, w.flags, Ground { checker, flat })
        }
        _ => return None,
    })
}

/// The picture `id` of a stroke drawn with `settings`: the Tool Settings palette's band, the phone's, the
/// advanced settings', or a sub tool's row.
fn stroke_picture(id: u64, w: Want, settings: &BrushSettings) -> Vec<u8> {
    let (shape, colour) = match id {
        SETTINGS_PREVIEW | ADVANCED_PREVIEW => (BAND_STROKE, 0x000000),
        PHONE_PREVIEW => (PHONE_BAND_STROKE, 0x000000),
        _ if w.flags & ROW_DARK != 0 => (ROW_STROKE, 0x000000),
        _ => (ROW_STROKE, row_colour(settings)),
    };
    stroke_preview(settings, w.width, w.height, w.value, shape, colour, None)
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

/// The hues up a bar: red at its foot, then yellow, green, cyan, blue, magenta and red again at its
/// top (measured: the colour settings dialog's bar, about 0.99 of a turn up it).
fn hue_bar(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for j in 0..height {
        let hue = 360.0 * (1.0 - (j as f32 + 0.5) / height as f32);
        let c = Rgba::from_hsv(hue, 1.0, 1.0, 1.0);
        for _ in 0..width {
            put(&mut out, [c.r, c.g, c.b, 1.0]);
        }
    }
    out
}

/// The colour settings dialog's disc at value `v`: the hues round it as the ring's (red at 210°),
/// saturation from nothing in the middle to full at the rim.
fn disc(width: u32, height: u32, v: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    let (cx, cy) = (width as f32 / 2.0, height as f32 / 2.0);
    let outer = cx.min(cy).max(1.0);
    for j in 0..height {
        for i in 0..width {
            let (dx, dy) = (i as f32 + 0.5 - cx, j as f32 + 0.5 - cy);
            let d = (dx * dx + dy * dy).sqrt();
            let c = Rgba::from_hsv(ring_hue(dy.atan2(dx).to_degrees()), (d / outer).min(1.0), v, 1.0);
            put(&mut out, [c.r, c.g, c.b, (outer - d).clamp(0.0, 1.0)]);
        }
    }
    out
}

/// The disc's value bar: the colour at `hue` and saturation `s` from full value at its top to black
/// at its foot.
fn value_bar(width: u32, height: u32, hue: f32, s: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for j in 0..height {
        let c = Rgba::from_hsv(hue, s.clamp(0.0, 1.0), 1.0 - (j as f32 + 0.5) / height as f32, 1.0);
        for _ in 0..width {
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

/// The light and dark squares of the tablet's opacity readout.
pub const CHECKER_LIGHT: u32 = 0x1A1A1A;
pub const CHECKER_DARK: u32 = 0x151515;

/// A disc of squares in two colours, `cells` across, the light one first.
fn checker_disc(width: u32, height: u32, (light, dark): (u32, u32), cells: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    let side = width.min(height).max(1) as f32;
    let (cx, cy, radius) = (width as f32 / 2.0, height as f32 / 2.0, side / 2.0);
    // `cells` squares across (the tablet's six), the first edge 3.2 / 30 of the way in at six: the
    // grid starts 1.8 / 30 before the box
    let cell = side / cells;
    let start = -side * 1.8 / 30.0;
    let channel = |rgb: u32, shift: u32| ((rgb >> shift) & 0xFF) as f32 / 255.0;
    for j in 0..height {
        for i in 0..width {
            let (x, y) = (i as f32 + 0.5, j as f32 + 0.5);
            let a = (radius - ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() + 0.5).clamp(0.0, 1.0);
            let k = ((x - start) / cell).floor() as i64 + ((y - start) / cell).floor() as i64;
            let c = if k % 2 == 0 { light } else { dark };
            put(&mut out, [channel(c, 16), channel(c, 8), channel(c, 0), a]);
        }
    }
    out
}

fn round_opacity_track(colour: Rgba, width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let radius = w / 2.0;
    let cell = w / 2.4;
    for j in 0..height {
        let y = j as f32 + 0.5;
        // opaque at the top, clear at the bottom
        let a = 1.0 - y / h;
        // the round ends: how far the pixel is past the end's half circle
        let end_y = y.clamp(radius, (h - radius).max(radius));
        for i in 0..width {
            let x = i as f32 + 0.5;
            let d = ((x - radius).powi(2) + (y - end_y).powi(2)).sqrt();
            let cover = (radius - d + 0.5).clamp(0.0, 1.0);
            let light = ((x / cell).floor() as u32 + (y / cell).floor() as u32).is_multiple_of(2);
            let bg = if light { 1.0 } else { 127.0 / 255.0 };
            let mix = |c: f32| c * a + bg * (1.0 - a);
            put(&mut out, [mix(colour.r), mix(colour.g), mix(colour.b), cover]);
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

/// An ink's track: the inks shown with that one from none to full (as measured: black's cyan track
/// runs from a dark red to black).
fn ink_track(k: usize, inks: [f32; 4], width: u32, height: u32) -> Vec<u8> {
    let row: Vec<[f32; 4]> = (0..width)
        .map(|i| {
            let mut x = inks;
            if let Some(v) = x.get_mut(k) {
                *v = (i as f32 + 0.5) / width as f32;
            }
            let c = Rgba::from_rgb_hex(crate::spaces::cmyk_hex(x));
            [c.r, c.g, c.b, 1.0]
        })
        .collect();
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..height {
        for px in &row {
            put(&mut out, *px);
        }
    }
    out
}

/// An L*a*b* number's track: L 0 to 100, a* and b* -128 to 127, the others the colour's (past sRGB
/// held at its edges).
fn lab_track(id: u64, c: Rgba, width: u32, height: u32) -> Vec<u8> {
    let (l, a, b) = crate::spaces::lab(c.rgb_hex() & 0xFF_FFFF);
    let row: Vec<[f32; 4]> = (0..width)
        .map(|i| {
            let t = (i as f32 + 0.5) / width as f32;
            let hex = match id {
                LAB_L_TRACK => crate::spaces::lab_hex(t * 100.0, a, b),
                LAB_A_TRACK => crate::spaces::lab_hex(l, t * 255.0 - 128.0, b),
                _ => crate::spaces::lab_hex(l, a, t * 255.0 - 128.0),
            };
            let c = Rgba::from_rgb_hex(hex);
            [c.r, c.g, c.b, 1.0]
        })
        .collect();
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..height {
        for px in &row {
            put(&mut out, *px);
        }
    }
    out
}

/// The colour wheel's triangle in its bounding box (its left side the greys, white at the top and
/// black at the foot; the hue at the right corner), clear outside, its edges smoothed over a pixel.
fn triangle(width: u32, height: u32, hue: f32) -> Vec<u8> {
    let (w, h) = (width as f32, height as f32);
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for j in 0..height {
        let y = j as f32 + 0.5;
        let l = 1.0 - y / h;
        let span = w * (1.0 - (2.0 * l - 1.0).abs());
        for i in 0..width {
            let x = i as f32 + 0.5;
            // distance inside the slanted side (its slope across the half height), and the left side
            let inside = ((span - x) / (1.0 + (2.0 * w / h).powi(2)).sqrt()).min(x);
            let a = (inside + 0.5).clamp(0.0, 1.0);
            let s = if span > 0.0 { (x / span).clamp(0.0, 1.0) } else { 0.0 };
            let c = crate::spaces::from_hls(hue, l, s);
            put(&mut out, [c.r, c.g, c.b, a]);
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

/// The canvas worked out, fitted into the picture; clear round it. The selection layers aren't
/// laid over it (read: its render asks for no such pass).
fn navigator(e: &Editor, width: u32, height: u32) -> Vec<u8> {
    let picture = e.composite_plain();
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

/// The desktop thumbnail's bands beside a canvas of another shape than its box (measured `#606060`).
const DESKTOP_THUMB_BAND: [f32; 4] = [0x60 as f32 / 255.0, 0x60 as f32 / 255.0, 0x60 as f32 / 255.0, 1.0];

/// A layer's thumbnail: its pixels fitted over a checker (a fill or gradient layer its colours).
/// `cell` (pixels) is the tablet app's: its picture fills the box the canvas's shape gave (no clear
/// edge where the box's whole pixels and the canvas's ratio differ), over a checker of `cell` px
/// squares that start a fifth of a square before the picture's corner (measured, 2.5 px a unit:
/// 10 px squares, the first whole ones 8 px in, in 60 x 44 and 36 x 60 pictures alike). A negative
/// `cell` is the desktop's: the canvas fitted in whole-pixel `#606060` bands, over squares of `-cell`
/// px that start a sixth of a square before the box's corner (measured at 150 %: 6 px squares, the
/// first whole ones 5 px in, under Smallest and Largest alike; a 4:3 canvas in Smallest's 22 px box
/// 18 px tall between 2 px bands, a 3:2 one 16 px between 3 px bands); none (0) a checker six
/// squares across. `flags`: `THUMB_AREA` shows only the box round the layer's drawn pixels, fitted
/// whole in the picture and centred, the rest as round a canvas of another shape (the tablet's: its
/// checker) (GUESSES: a layer with nothing drawn, a fill or a gradient layer show the whole canvas);
/// `ground`: the checker's colours, or (Display transparent area off) the flat colour under clear
/// pixels instead of the checker.
fn thumbnail(layer: &Layer, width: u32, height: u32, cell: f32, flags: u8, ground: Ground) -> Vec<u8> {
    let (cw, ch) = (layer.pixels.width(), layer.pixels.height());
    let (tablet, desktop) = (cell > 0.0, cell < 0.0);
    let area = (flags & THUMB_AREA != 0 && !matches!(layer.kind, LayerKind::Fill | LayerKind::Gradient))
        .then(|| layer.pixels.painted_bounds())
        .filter(|b| !b.is_empty() && (b.width(), b.height()) != (cw, ch));
    if let Some(b) = area {
        return area_thumbnail(layer, b, width, height, cell, ground);
    }
    let (sx, sy, ox, oy) = if tablet {
        (width as f32 / cw.max(1) as f32, height as f32 / ch.max(1) as f32, 0.0, 0.0)
    } else if desktop {
        let (_, ox, oy) = fit(cw, ch, width as f32, height as f32);
        let (ox, oy) = (ox.max(0.0).floor(), oy.max(0.0).floor());
        ((width as f32 - 2.0 * ox) / cw.max(1) as f32, (height as f32 - 2.0 * oy) / ch.max(1) as f32, ox, oy)
    } else {
        let (s, ox, oy) = fit(cw, ch, width as f32, height as f32);
        (s, s, ox, oy)
    };
    let (cell, phase) = if tablet {
        (cell, cell / 5.0)
    } else if desktop {
        (-cell, -cell / 6.0)
    } else {
        ((width as f32 / 6.0).max(2.0), 0.0)
    };
    let band = if desktop { DESKTOP_THUMB_BAND } else { [0.0; 4] };
    // (what is looked at of a packed layer goes again with the thumbnail)
    let pixels = layer.pixels.apart();
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for j in 0..height {
        for i in 0..width {
            let (x, y) = ((i as f32 + 0.5 - ox) / sx, (j as f32 + 0.5 - oy) / sy);
            let inside = x >= 0.0 && y >= 0.0 && x < cw as f32 && y < ch as f32;
            if !inside {
                put(&mut out, band);
                continue;
            }
            let [r, g, b, a] = match layer.kind {
                LayerKind::Fill => [layer.fill.r, layer.fill.g, layer.fill.b, 1.0],
                LayerKind::Gradient if layer.gradient.is_some() => {
                    let t = (y / ch.max(1) as f32).clamp(0.0, 1.0);
                    let g = layer.gradient.as_ref();
                    let first = g.and_then(|g| g.stops.first()).map_or(Rgba::BLACK, |s| s.colour);
                    let last = g.and_then(|g| g.stops.last()).map_or(Rgba::WHITE, |s| s.colour);
                    let c = first.lerp(last, t);
                    [c.r, c.g, c.b, 1.0]
                }
                _ => sample(&pixels, x, y),
            };
            let check = (((i as f32 + phase) / cell) as u32 + ((j as f32 + phase) / cell) as u32).is_multiple_of(2);
            put(&mut out, over_ground([r, g, b, a], check, ground));
        }
    }
    out
}

/// Show only layer area's thumbnail: the layer's pixels in `area` fitted whole in the picture and
/// centred, round it the desktop's bands or (the tablet's) the checker; clear pixels over the checker
/// of `cell` (as `thumbnail`), or over the ground's flat colour.
fn area_thumbnail(
    layer: &Layer,
    area: craftstudiopaint_engine::geom::IRect,
    width: u32,
    height: u32,
    cell: f32,
    ground: Ground,
) -> Vec<u8> {
    let (aw, ah) = (area.width(), area.height());
    let (s, ox, oy) = fit(aw, ah, width as f32, height as f32);
    let desktop = cell < 0.0;
    let (cell, phase) = if cell > 0.0 {
        (cell, cell / 5.0)
    } else if cell < 0.0 {
        (-cell, -cell / 6.0)
    } else {
        ((width as f32 / 6.0).max(2.0), 0.0)
    };
    let pixels = layer.pixels.apart();
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for j in 0..height {
        for i in 0..width {
            let (x, y) = ((i as f32 + 0.5 - ox) / s, (j as f32 + 0.5 - oy) / s);
            let inside = x >= 0.0 && y >= 0.0 && x < aw as f32 && y < ah as f32;
            if !inside && desktop {
                put(&mut out, DESKTOP_THUMB_BAND);
                continue;
            }
            let [r, g, b, a] = if inside { sample(&pixels, area.x0 as f32 + x, area.y0 as f32 + y) } else { [0.0; 4] };
            let check = (((i as f32 + phase) / cell) as u32 + ((j as f32 + phase) / cell) as u32).is_multiple_of(2);
            put(&mut out, over_ground([r, g, b, a], check, ground));
        }
    }
    out
}

/// What a thumbnail's clear pixels show: the checker's two colours (Color 1 on its light squares,
/// Color 2 on the others), or one flat colour (Display transparent area off).
#[derive(Clone, Copy, Debug)]
struct Ground {
    checker: [[f32; 3]; 2],
    flat: Option<[f32; 3]>,
}

/// A thumbnail's pixel `c` (premultiplied) over its ground: the checker's light square (Color 1,
/// white at first) or other one (Color 2, `#CCCCCC` at first), or the flat colour.
fn over_ground(c: [f32; 4], light: bool, ground: Ground) -> [f32; 4] {
    let k = 1.0 - c[3];
    let [one, two] = ground.checker;
    let g = ground.flat.unwrap_or(if light { one } else { two });
    [c[0] + g[0] * k, c[1] + g[1] * k, c[2] + g[2] * k, 1.0]
}

/// A mask's thumbnail: white where the layer shows, black where it is hidden.
fn mask_thumbnail(mask: &craftstudiopaint_engine::document::Mask, width: u32, height: u32) -> Vec<u8> {
    let (cw, ch) = (mask.hidden.width(), mask.hidden.height());
    let (s, ox, oy) = fit(cw, ch, width as f32, height as f32);
    let hidden = mask.hidden.apart();
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for j in 0..height {
        for i in 0..width {
            let (x, y) = ((i as f32 + 0.5 - ox) / s, (j as f32 + 0.5 - oy) / s);
            if !(x >= 0.0 && y >= 0.0 && x < cw as f32 && y < ch as f32) {
                put(&mut out, [0.0; 4]);
                continue;
            }
            let v = 1.0 - sample(&hidden, x, y)[3];
            put(&mut out, [v, v, v, 1.0]);
        }
    }
    out
}

/// Where a stroke preview runs, in units of the interface (measured at 150 %): a sine through
/// `mid` (from the picture's left and top; a negative `mid_x` or `mid_y` puts it in the picture's
/// middle) with its amplitude and period, its ends `half` either side, pressed `pressure` in the
/// middle and `end_pressure` at both ends (the rise to the middle raised to `pressure_power`), drawn
/// at `speed` units a second (starting at `speed_start` of it and speeding up evenly), the brush
/// no wider than `cap` (`spray_cap` for a brush that sprays, its dabs `spray_gap` times as far
/// apart).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewShape {
    pub mid_x: f32,
    pub mid_y: f32,
    pub half: f32,
    pub amplitude: f32,
    pub period: f32,
    pub cap: f32,
    pub spray_cap: f32,
    pub pressure: f32,
    pub end_pressure: f32,
    pub pressure_power: f32,
    pub speed: f32,
    pub speed_start: f32,
    pub spray_gap: f32,
    /// A spray's particles keep the plain cap's scale even when linked to the brush's size.
    pub spray_plain_particles: bool,
    /// Brushes that lay paint while blending colours draw with their blending, on the clear picture
    /// (off: measured, the round blending brush's row is solid where blending on a clear layer would
    /// leave it faint; a knob for the probe).
    pub mixing: bool,
    /// A stroke that lays next to nothing is drawn again pressed hard ([`stroke_preview`]).
    pub again: bool,
}

/// A sub tool row's stroke (measured: the middle 94.5 px from the row's left and 17 px down as
/// pixel rows count, so half a pixel on as the pixels' middles count; 7.15 px high, a period of
/// 122.75 px, the brush capped at 18 px; a spray spread over twice that). Fitted against every
/// default sub tool's settled row: pressed 0.98 in the middle with the ends 75.6 px either side (the
/// G-pen's ink 8.8 px against the measured 9.1 at size 10, starting where it starts), drawn fast
/// (the pens that thin with speed as thin as measured).
pub const ROW_STROKE: PreviewShape = PreviewShape {
    mid_x: 63.0 + 1.0 / 3.0,
    mid_y: 11.33 + 1.0 / 3.0,
    half: 50.4,
    amplitude: 4.77,
    period: 81.8,
    cap: 12.0,
    spray_cap: 24.0,
    pressure: PREVIEW_PRESSURE,
    end_pressure: 0.0,
    pressure_power: 1.0,
    speed: PREVIEW_SPEED,
    speed_start: PREVIEW_SPEED_START,
    spray_gap: 1.0,
    spray_plain_particles: false,
    mixing: false,
    again: true,
};
/// The tool settings band's stroke (measured: centred, its ends 122.5 px either side, 12.3 px
/// high, a period of 201.5 px, capped at 31.6 px; pressed and drawn as a row's).
pub const BAND_STROKE: PreviewShape = PreviewShape {
    mid_x: -1.0,
    mid_y: -1.0,
    half: 81.7,
    amplitude: 8.2,
    period: 134.3,
    cap: 21.0,
    spray_cap: 21.0,
    pressure: PREVIEW_PRESSURE,
    end_pressure: 0.0,
    pressure_power: 1.0,
    speed: PREVIEW_SPEED,
    speed_start: PREVIEW_SPEED_START,
    spray_gap: 1.0,
    spray_plain_particles: false,
    mixing: false,
    again: true,
};
/// The phone's band's stroke (measured: from 116 to 878 px of a band 976 px wide, 2.57 px a unit), its
/// wave as many times over as the band's.
pub const PHONE_BAND_STROKE: PreviewShape = PreviewShape { half: 148.2, period: 243.6, ..BAND_STROKE };
/// A sub tool row's preview area, units: 191 x 35 px at 150 % (measured: the preview cache's area,
/// in pixels; the strokes are cut there).
pub const ROW_AREA: (f32, f32) = (191.0 / 1.5, 35.0 / 1.5);
/// What a sub tool's row says in its stroke's place when none of the pictures its file names for its tip
/// could be read (it draws with a round tip).
pub const UNREAD_TIP: &str = "Tip missing: draws round";
/// Where a row says it, its stroke's area `p`: over the name.
pub(crate) fn unread_words(p: super::draw::R) -> super::draw::R {
    super::draw::R::new(p.x + 6.0, p.y + 1.0, (p.w - 12.0).max(0.0), 15.0)
}
/// The pressure at the stroke's middle; it falls straight to nothing at both ends (fitted: the
/// G-pen's 10 px drawn 8.8 px across there as measured, sizes from 30 px up 16 px under the cap).
const PREVIEW_PRESSURE: f32 = 0.98;
/// How fast a preview's stroke is drawn at its end, units a second, starting at a share of it and
/// speeding up evenly (fitted: the two-tip eraser's second tip, which grows with speed, bursting
/// out a fifth of the way along as measured; the felt pen, the fineliner and the brush pens, which
/// thin with speed, as thin as measured).
const PREVIEW_SPEED: f32 = 4800.0;
const PREVIEW_SPEED_START: f32 = 0.15;

/// The colour a sub tool row's preview is drawn in: white, but black for a brush whose texture
/// burns its colour (measured: the thick oil paint's row black whatever the main colour; the wash
/// ink's, its texture turned over, light).
pub fn row_colour(settings: &BrushSettings) -> u32 {
    let t = &settings.texture;
    if t.mode == craftstudiopaint_engine::subtool::TextureMode::ColorBurn && !t.invert { 0x000000 } else { 0xFFFFFF }
}

/// How a preview's stroke is pressed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pressed {
    /// Hardest in the middle, lifting to nothing at both ends, the paper as coarse as on the canvas.
    AsMeasured,
    /// Ours, for a brush that lays next to nothing so: hard for most of its way, the pen leaning as a hand
    /// holds it and the paper as small as the brush, so that the row shows what the brush lays when it does.
    Hard,
    /// The same at the brush's own size, cut out by the row: for a brush of fine specks that drawn small
    /// are too faint for its paper.
    OwnSize,
}

/// Less paint than this for each pixel of a preview's way, in pixels at one pixel a unit, is next to
/// nothing.
const FAINT: f32 = 0.036;

/// The settings a preview draws `settings` with along `shape` at `d` pixels a unit.
fn preview_settings(settings: &BrushSettings, shape: &PreviewShape, d: f32, pressed: Pressed) -> BrushSettings {
    // a brush wider than the cap is drawn as if zoomed out to it, everything about it smaller
    // alike (measured: the droplet spray's 250 px brush shows its 20 px drops as specks); a spray
    // spreads as if capped at `spray_cap` (measured: twice the plain cap)
    let capped = |cap: f32| if pressed == Pressed::OwnSize { 1.0 } else { (cap * d / settings.size_px()).min(1.0) };
    let plain = capped(shape.cap);
    let k = if settings.spray.on { capped(shape.spray_cap) } else { plain };
    let mut s = settings.zoomed(k);
    if settings.spray.on {
        // a spray's own particle size (not linked to the brush's) keeps the plain cap's scale
        // (measured: the fallen leaves' 154 px leaves show about 24 px across over a wider spray)
        if !settings.spray.size_linked || shape.spray_plain_particles {
            // never under a pixel, so a fine grain still marks the pixel it falls on (measured: the
            // sand's 3 px grains, a third of a pixel at that scale, single specks about four times
            // as many as a third of a pixel's chance gives)
            let px = settings.spray.size.value;
            s.spray.size.value = (px * plain).max(px.min(1.0));
        }
        s.stroke.interval *= shape.spray_gap;
    }
    // the papers keep their grain (measured: the charcoal's and chalk's previews as crisp as their
    // strokes)
    if pressed == Pressed::AsMeasured {
        s.texture.scale = settings.texture.scale;
        s.dual.texture.scale = settings.dual.texture.scale;
    }
    // erasers and blending tools show their shape as a plain stroke like the rest (measured: their
    // rows white strokes too, the round blending brush's solid), so no erasing or blending on the
    // picture unless the shape asks for it; the colour stays the one asked for (measured: white
    // whatever the main colour, so no colour jitter either)
    s.ink.blend = craftstudiopaint_engine::subtool::BlendMode::Normal;
    let lays_paint = settings.ink.mixing == craftstudiopaint_engine::subtool::ColourMixing::Blend
        && settings.ink.paint_density > 0.0;
    if !(shape.mixing && lays_paint) {
        s.ink.mixing = craftstudiopaint_engine::subtool::ColourMixing::None;
    }
    s.jitter = craftstudiopaint_engine::subtool::ColourJitter::off();
    // no watercolour edge (fitted: every row with one closer to the reference's without it, the
    // soft bloom 4.2 to 1.9 levels, the dry wash 2.6 to 1.9, the finger tip 4.1 to 3.4, the round
    // and flat watercolours a little)
    s.water_edge.on = false;
    // as fine at any "Speed and Quality" (seen: a pen's row stays smooth at the low one)
    s.quality = craftstudiopaint_engine::subtool::Quality::High;
    s
}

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
    let draw = |pressed| preview_once(settings, (width, height), d, &shape, colour, background, pressed);
    let first = draw(Pressed::AsMeasured);
    if !shape.again || background.is_some() {
        return first;
    }
    let ink = |px: &[u8]| px.iter().skip(3).step_by(4).map(|a| f32::from(*a)).sum::<f32>() / 255.0;
    let mut most = (ink(&first), first);
    for pressed in [Pressed::Hard, Pressed::OwnSize] {
        if most.0 >= FAINT * d * 2.0 * shape.half * d {
            break;
        }
        let again = draw(pressed);
        let laid = ink(&again);
        if laid > most.0 {
            most = (laid, again);
        }
    }
    most.1
}

/// [`stroke_preview`]'s stroke `pressed` so, `d` pixels a unit.
fn preview_once(
    settings: &BrushSettings,
    (width, height): (u32, u32),
    d: f32,
    shape: &PreviewShape,
    colour: u32,
    background: Option<u32>,
    pressed: Pressed,
) -> Vec<u8> {
    let s = preview_settings(settings, shape, d, pressed);
    let (power, tilt) = match pressed {
        Pressed::AsMeasured => (shape.pressure_power, 1.0),
        Pressed::Hard | Pressed::OwnSize => (0.3, 0.6),
    };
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
            let rise = (1.0 - (2.0 * t - 1.0).abs()).powf(power);
            let pressure = shape.end_pressure + (shape.pressure - shape.end_pressure) * rise;
            PathPoint {
                x,
                y,
                pressure,
                tilt,
                azimuth: 0.0,
                twist: 0.0,
                time: f64::from(t) * 0.5,
                speed: shape.speed * d * (shape.speed_start + (1.0 - shape.speed_start) * t),
                scale: 1.0,
                opacity: 1.0,
            }
        })
        .collect();
    let main = Rgba::from_rgb_hex(colour);
    // a tip picture of its own two tones shows its dark parts dark and its light parts in the
    // row's colour (measured: the fallen leaves' row light leaves with darker lines)
    let toned = s
        .tip
        .pictures
        .iter()
        .any(|&id| craftstudiopaint_engine::materials::tip_image(id).is_some_and(|p| p.has_tone()));
    let (main, sub) = if toned { (Rgba::BLACK, main) } else { (main, main) };
    let dabs = lay_path(&s, &path, main, sub, 1.0, 7);
    #[cfg(test)]
    if std::env::var("PROBE_DABS").is_ok_and(|v| v.parse::<f32>().is_ok_and(|n| (n - settings.size.value).abs() < 1e-3))
    {
        for d in &dabs {
            println!(
                "dab x {:.1} y {:.1} r {:.2} t {:.2} pic {:?} flow {:.2} op {:.2} dual {}",
                d.x, d.y, d.radius, d.thickness, d.picture, d.flow, d.opacity, d.dual
            );
        }
    }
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

/// A straight line across the picture's middle, 1000 px long, pressed `pressure` all along at `speed`
/// px a second, the brush at its own size (a canvas stroke drawn as a preview, for tests).
#[cfg(test)]
fn straight_line(pressure: f32, speed: f32) -> PreviewShape {
    PreviewShape {
        mid_x: -1.0,
        mid_y: -1.0,
        half: 500.0,
        amplitude: 0.0,
        period: 100.0,
        cap: 1.0e4,
        spray_cap: 1.0e4,
        pressure,
        end_pressure: pressure,
        pressure_power: 1.0,
        speed,
        speed_start: 1.0,
        spray_gap: 1.0,
        spray_plain_particles: false,
        mixing: false,
        again: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    #[test]
    fn the_tablets_opacity_pictures_are_as_measured() {
        // the readout disc at 2.5 px a unit (75 px): the first square's edge 8 px in from the
        // box, squares 12.5 px, the middle one the lighter; clear past the rim
        let d = checker_disc(75, 75, (CHECKER_LIGHT, CHECKER_DARK), 6.0);
        let at = |x: usize, y: usize| {
            let i = (y * 75 + x) * 4;
            (u32::from(d[i]) << 16 | u32::from(d[i + 1]) << 8 | u32::from(d[i + 2]), d[i + 3])
        };
        assert_eq!(at(37, 37), (CHECKER_LIGHT, 255));
        // measured across the middle row: 142.5 the box's left, #151515 to 150, #1A1A1A from 151
        assert_eq!(at(7, 37).0, CHECKER_DARK);
        assert_eq!(at(8, 37).0, CHECKER_LIGHT);
        // the top row's squares: #151515 at 162, #1A1A1A from 163 (20 and 21 px in)
        assert_eq!(at(19, 3).0, CHECKER_DARK);
        assert_eq!(at(21, 3).0, CHECKER_LIGHT);
        assert_eq!(at(0, 0).1, 0);
        // the track, 15 x 944 px in black: round ends (the top row only its middle seven pixels
        // over half covered), white and #7F7F7F squares 6.25 px at the clear foot
        let t = round_opacity_track(Rgba::BLACK, 15, 944);
        let px = |x: usize, y: usize| {
            let i = (y * 15 + x) * 4;
            (t[i], t[i + 3])
        };
        assert_eq!(px(7, 0), (0, 255));
        assert!(px(4, 0).1 > 64 && px(4, 0).1 < 160 && px(2, 0).1 == 0, "{:?} {:?}", px(4, 0), px(2, 0));
        assert_eq!(px(0, 470).1, 255);
        // measured 939 px down the track (its left 173): white at 174..178, #7F7F7F at 179..184
        assert!(px(3, 939).0 >= 250 && (125..=128).contains(&px(8, 939).0), "{:?} {:?}", px(3, 939), px(8, 939));
    }

    #[test]
    fn a_preview_is_as_fine_at_any_quality() {
        use craftstudiopaint_engine::subtool::Quality;
        let at = |quality: Quality| {
            let s = BrushSettings { quality, ..BrushSettings::round(10.0) };
            stroke_preview(&s, 120, 40, 1.0, PreviewShape { half: 50.0, ..straight_line(1.0, 200.0) }, 0, None)
        };
        assert!(at(Quality::Low) == at(Quality::High) && at(Quality::Low).iter().any(|v| *v > 0));
    }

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
        let pencil = &e.tools().tools[1].groups[0].sub_tools[0];
        let id = sub_tool_picture(PREVIEW, pencil);
        let v = images.want_stroke(id, 60.0, 20.0, 2.0, pencil, 0.0, 0);
        let img = images.get(id, &e).expect("preview");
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

    #[test]
    fn a_stroke_that_takes_long_is_drawn_when_the_slider_is_let_go() {
        let e = Editor::new(Document::new(64, 48, 72));
        let mut subs = e.tools().tools[1].groups[0].sub_tools.clone();
        let mut images = Images::default();
        let want = |images: &mut Images, sub: &SubTool, took: f64| {
            let v = images.want_stroke(SETTINGS_PREVIEW, 60.0, 20.0, 1.0, sub, 1.0, 0);
            images.strokes.get_mut(&SETTINGS_PREVIEW).unwrap().took = took;
            v
        };
        let v = want(&mut images, &subs[0], 1.0);
        // a quick one follows each step
        images.held = true;
        subs[0].settings.set_size_px(21.0);
        let quick = want(&mut images, &subs[0], 100.0);
        assert_ne!(quick, v);
        // a slow one waits, but never shows another brush's stroke meanwhile
        subs[0].settings.set_size_px(22.0);
        assert_eq!(want(&mut images, &subs[0], 100.0), quick);
        let other = want(&mut images, &subs[1], 100.0);
        assert_ne!(other, quick);
        let back = want(&mut images, &subs[0], 100.0);
        subs[0].settings.set_size_px(3.0);
        assert_eq!(want(&mut images, &subs[0], 100.0), back);
        images.held = false;
        assert_ne!(want(&mut images, &subs[0], 100.0), back);
        let own = stroke_preview(&subs[0].settings, 60, 20, 1.0, BAND_STROKE, 0x000000, None);
        assert_eq!(images.get(SETTINGS_PREVIEW, &e).unwrap().rgba, own);
    }

    #[test]
    fn a_thumbnails_checker_takes_the_preferences_transparency_colours() {
        // read: the layer palette's thumbnails read Preferences › Canvas › Transparency's Color 1
        // and Color 2 (white and #CCCCCC at first) for their checker
        let mut e = Editor::new(Document::new(64, 48, 72));
        let mut images = Images::default();
        let id = THUMBNAIL + e.layer();
        // the colours of the picture's opaque pixels (the canvas fitted: clear round it)
        let colours = |img: &UiImage| {
            let mut c: Vec<[u8; 4]> =
                img.rgba.chunks(4).filter_map(|p| p.try_into().ok()).filter(|p: &[u8; 4]| p[3] == 255).collect();
            c.sort_unstable();
            c.dedup();
            c
        };
        images.want_thumb(id, 30.0, 20.0, 1.0, e.revision(), 0.0, 0);
        let img = images.get(id, &e).expect("thumbnail");
        assert_eq!(colours(&img), [[204, 204, 204, 255], [255, 255, 255, 255]]);
        e.set_prefs(crate::prefs::Prefs { checker: [0x102030, 0xA0B0C0], ..e.prefs().clone() });
        images.want_thumb(id, 30.0, 20.0, 1.0, e.revision(), 0.0, 0);
        let img = images.get(id, &e).expect("thumbnail");
        assert_eq!(colours(&img), [[0x10, 0x20, 0x30, 255], [0xA0, 0xB0, 0xC0, 255]]);
        // the light squares Color 1's: the first square's (the tablet's squares start a fifth in;
        // another size, the picture made again)
        images.want_thumb(id, 32.0, 24.0, 1.0, e.revision(), 10.0, 0);
        let img = images.get(id, &e).expect("thumbnail");
        assert_eq!(&img.rgba[..4], &[0x10, 0x20, 0x30, 255]);
        // Display transparent area off: the flat colour still
        images.want_thumb(id, 32.0, 24.0, 1.0, e.revision(), 10.0, THUMB_FLAT);
        let img = images.get(id, &e).expect("thumbnail");
        assert_eq!(colours(&img), [[255, 255, 255, 255]]);
    }

    #[test]
    fn show_only_layer_area_fits_the_drawn_pixels_and_white_takes_the_checkers_place() {
        // read: Thumbnail display settings' two ways (the whole canvas, only the layer's area) and
        // Display transparent area (the checker, else white: GUESS)
        let mut d = Document::new(160, 120, 72);
        let id = d.add_layer();
        if let Some(l) = d.layer_mut(id) {
            for y in 30..40 {
                for x in 40..60 {
                    l.pixels.set_pixel(x, y, [255, 0, 0, 255]);
                }
            }
        }
        let e = Editor::new(d);
        let mut images = Images::default();
        let t = THUMBNAIL + id;
        let red = |img: &UiImage| img.rgba.chunks(4).filter(|p| p[0] == 255 && p[1] == 0).count();
        // the whole canvas: the 20 x 10 square at the canvas's scale (8 x 4 of the 64 x 48)
        let whole = images.want_thumb(t, 64.0, 48.0, 1.0, 1, 0.0, 0);
        let img = images.get(t, &e).expect("thumbnail");
        assert_eq!((img.version, red(&img)), (whole, 32));
        // only the layer's area: the square fitted across the whole picture (64 x 32), centred
        let area = images.want_thumb(t, 64.0, 48.0, 1.0, 1, 0.0, THUMB_AREA);
        assert_ne!(area, whole, "another way of showing is another version");
        let img = images.get(t, &e).expect("thumbnail");
        assert_eq!(red(&img), 64 * 32);
        let at = |img: &UiImage, x: u32, y: u32| {
            let i = ((y * 64 + x) * 4) as usize;
            [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]]
        };
        assert_eq!(at(&img, 0, 8), [255, 0, 0]);
        assert_eq!(at(&img, 63, 39), [255, 0, 0]);
        assert_ne!(at(&img, 32, 7), [255, 0, 0]);
        // the clear parts over the checker, or white
        let greys = |img: &UiImage| img.rgba.chunks(4).filter(|p| p[..3] == [204, 204, 204]).count();
        assert!(greys(&img) > 0);
        images.want_thumb(t, 64.0, 48.0, 1.0, 1, 0.0, THUMB_AREA | THUMB_FLAT);
        let img = images.get(t, &e).expect("thumbnail");
        assert_eq!((greys(&img), red(&img)), (0, 64 * 32));
        assert!(img.rgba.chunks(4).all(|p| p == [255, 255, 255, 255] || p == [255, 0, 0, 255]));
        // the flat colour the paper's, white without paper
        for (paper, want) in [(Some(0x336699), [0x33, 0x66, 0x99, 255]), (None, [255, 255, 255, 255])] {
            let mut d = Document::new(160, 120, 72);
            d.paper.present = paper.is_some();
            d.paper.colour = Rgba::from_rgb_hex(paper.unwrap_or(0x336699));
            let e = Editor::new(d);
            let first = THUMBNAIL + e.layer();
            let v = if paper.is_some() { 2 } else { 3 };
            images.want_thumb(first, 16.0, 12.0, 1.0, v, 0.0, THUMB_FLAT);
            let img = images.get(first, &e).expect("thumbnail");
            assert!(img.rgba.chunks(4).all(|p| p == want), "{paper:?} {:?}", &img.rgba[..4]);
        }
        // the desktop's bands round the area as round a canvas of another shape
        images.want_thumb(t, 64.0, 48.0, 1.0, 1, -6.0, THUMB_AREA);
        let img = images.get(t, &e).expect("thumbnail");
        assert_eq!(at(&img, 32, 0), [0x60, 0x60, 0x60]);
        // a layer with nothing drawn shows the whole canvas
        let empty = THUMBNAIL + e.document().all().iter().map(|l| l.id).find(|i| *i != id).expect("the first layer");
        images.want_thumb(empty, 64.0, 48.0, 1.0, 1, -6.0, THUMB_AREA);
        let img = images.get(empty, &e).expect("thumbnail");
        assert!(greys(&img) > 0 && at(&img, 32, 2) != [0x60, 0x60, 0x60], "{:?}", at(&img, 32, 2));
    }

    #[test]
    fn the_desktops_clear_thumbnail_is_six_pixel_squares_in_whole_pixel_bands_as_measured() {
        // measured at 150 % on the 1600 x 1200 startup canvas: Largest's 126 x 94 px picture fills its
        // box over 6 px squares (white / #CCCCCC), the first whole ones 5 px in across and down
        let e = Editor::new(Document::new(1600, 1200, 72));
        let mut images = Images::default();
        let id = THUMBNAIL + e.layer();
        let cell = -super::super::palettes::DESKTOP_THUMB_CELL * 1.5;
        images.want(id, 126.0 / 1.5, 94.0 / 1.5, 1.5, 1, cell);
        let t = images.get(id, &e).expect("thumbnail");
        assert_eq!((t.width, t.height), (126, 94));
        let px = |t: &UiImage, x: u32, y: u32| t.rgba[((y * t.width + x) * 4) as usize];
        let starts = |v: &[u8]| (1..v.len()).filter(|&k| v[k] != v[k - 1]).collect::<Vec<_>>();
        let row: Vec<u8> = (0..126).map(|x| px(&t, x, 0)).collect();
        let col: Vec<u8> = (0..94).map(|y| px(&t, 0, y)).collect();
        assert_eq!(starts(&row), (0..21).map(|k| 5 + 6 * k).collect::<Vec<_>>(), "across: {row:?}");
        assert_eq!(starts(&col), (0..15).map(|k| 5 + 6 * k).collect::<Vec<_>>(), "down: {col:?}");
        // measured: (89, 230) of the capture, 1 px and 21 px into the picture, is #CCCCCC
        assert_eq!((px(&t, 0, 0), px(&t, 0, 20), px(&t, 5, 20)), (255, 204, 255));
        // Smallest's 22 px square: the 4:3 canvas 18 px tall between 2 px #606060 bands, the squares
        // counted from the box's corner (measured: rows 219-221 #CCCCCC at x 98, 2 px under the band)
        images.want(id, 22.0 / 1.5, 22.0 / 1.5, 1.5, 1, cell);
        let t = images.get(id, &e).expect("thumbnail");
        let col: Vec<u8> = (0..22).map(|y| px(&t, 9, y)).collect();
        assert_eq!(&col[..3], &[96, 96, 204], "down: {col:?}");
        assert_eq!(&col[19..], &[255, 96, 96], "down: {col:?}");
        assert!(t.rgba.chunks(4).all(|p| p[3] == 255), "no clear pixel in the box");
    }

    #[test]
    fn the_tablet_apps_clear_thumbnail_fills_its_box_over_ten_pixel_squares() {
        // measured on the tablet (2.5 px a unit): a clear 1600 x 1200 layer's picture fills all
        // 60 x 44 px (the fitted 4:3 would leave a clear pixel either side), squares of 10 px,
        // white / #CCCCCC, the first whole ones 8 px in, the corner's white
        let e = Editor::new(Document::new(1600, 1200, 72));
        let mut images = Images::default();
        let id = THUMBNAIL + e.layer();
        images.want(id, 60.0 / 2.5, 44.0 / 2.5, 2.5, 1, 10.0);
        let t = images.get(id, &e).expect("thumbnail");
        assert_eq!((t.width, t.height), (60, 44));
        let px = |x: u32, y: u32| t.rgba[((y * 60 + x) * 4) as usize];
        assert!(t.rgba.chunks(4).all(|p| p[3] == 255), "no clear pixel at the picture's edges");
        let row: Vec<u8> = (0..60).map(|x| px(x, 0)).collect();
        let col: Vec<u8> = (0..44).map(|y| px(0, y)).collect();
        let starts = |v: &[u8]| (1..v.len()).filter(|&k| v[k] != v[k - 1]).collect::<Vec<_>>();
        assert_eq!(starts(&row), vec![8, 18, 28, 38, 48, 58], "across: {row:?}");
        assert_eq!(starts(&col), vec![8, 18, 28, 38], "down: {col:?}");
        assert_eq!((px(0, 0), px(8, 0), px(0, 8), px(59, 19)), (255, 204, 204, 255));
        // an upright 1200 x 2000 canvas's 36 x 60 picture alike (measured: 8 px, then 10 px squares)
        let e = Editor::new(Document::new(1200, 2000, 72));
        let id = THUMBNAIL + e.layer();
        images.want(id, 36.0 / 2.5, 60.0 / 2.5, 2.5, 1, 10.0);
        let t = images.get(id, &e).expect("thumbnail");
        let row: Vec<u8> = (0..36).map(|x| t.rgba[(x * 4) as usize]).collect();
        assert_eq!(starts(&row), vec![8, 18, 28], "across: {row:?}");
        // the desktop's (no cell given) still fits the canvas, clear at the sides
        let e = Editor::new(Document::new(1600, 1200, 72));
        let id = THUMBNAIL + e.layer();
        images.want(id, 60.0, 44.0, 1.0, 1, 0.0);
        let t = images.get(id, &e).expect("thumbnail");
        assert_eq!(t.rgba[3], 0, "the fitted picture leaves the left column clear");
    }

    /// A white-on-clear picture's column sums of coverage and the ink's middle down each column.
    fn columns(px: &[u8], w: u32, h: u32) -> Vec<(f32, f32)> {
        (0..w)
            .map(|x| {
                let a: Vec<f32> = (0..h).map(|y| f32::from(px[((y * w + x) * 4 + 3) as usize]) / 255.0).collect();
                let sum: f32 = a.iter().sum();
                let mid = a.iter().enumerate().map(|(y, v)| y as f32 * v).sum::<f32>() / sum.max(1e-6);
                (sum, mid)
            })
            .collect()
    }

    #[test]
    fn a_row_previews_the_pen_as_measured() {
        // measured at 150 %: the row's area 191 x 35 px; the G-pen's column through the stroke's
        // middle 9.38 px of ink at size 10, 17.07 px at 30 and up (the cap), the ink starting 23
        // and 21 px from the left, its middle 17 px down
        let (w, h) = ((ROW_AREA.0 * 1.5).round() as u32, (ROW_AREA.1 * 1.5).round() as u32);
        assert_eq!((w, h), (191, 35));
        let set = craftstudiopaint_engine::tools::ToolSet::defaults();
        let pen = &set.tools[0].groups[0].sub_tools[0];
        for (size, middle, first) in [(10.0, 9.38, 23), (30.0, 17.07, 21), (1000.0, 17.07, 21)] {
            let mut st = pen.settings.clone();
            st.set_size_px(size);
            let cols = columns(&stroke_preview(&st, w, h, 1.5, ROW_STROKE, 0xFFFFFF, None), w, h);
            let ink = cols[90..100].iter().map(|c| c.0).sum::<f32>() / 10.0;
            assert!((ink - middle).abs() < 0.06 * middle, "size {size}: {ink} px against {middle}");
            let start = cols.iter().position(|c| c.0 > 0.3).unwrap_or(0) as i32;
            assert!((start - first).abs() <= 2, "size {size}: starts at {start}, measured {first}");
            let down = cols[94].1;
            assert!((down - 17.0).abs() < 0.35, "size {size}: middle {down} px down");
        }
    }

    #[test]
    fn the_two_tip_erasers_preview_bursts_out_as_the_stroke_speeds_up() {
        // measured at 150 %: its main tip alone for the first fifth of the row, then the second
        // tip, grown with the speed, filling the area to its right edge
        let (w, h) = ((ROW_AREA.0 * 1.5).round() as u32, (ROW_AREA.1 * 1.5).round() as u32);
        let set = craftstudiopaint_engine::tools::ToolSet::defaults();
        let eraser = set.tools[3].groups[0].sub_tools.iter().find(|s| s.name == "Two-tip eraser").expect("eraser");
        let cols = columns(&stroke_preview(&eraser.settings, w, h, 1.5, ROW_STROKE, 0xFFFFFF, None), w, h);
        let early = cols[35].0;
        let late = cols[130].0;
        assert!(early > 6.0 && early < 18.0, "the main tip: {early} px");
        assert!(late > 30.0, "the second tip: {late} px");
    }

    #[test]
    fn the_soft_airbrushs_line_is_as_dark_as_measured() {
        // measured: the soft airbrush at its defaults (150 px), a line at full pressure and 400 px a
        // second, black on white: 0.622 at its middle, 63.5 summed across, half its middle 50 px out
        let set = craftstudiopaint_engine::tools::ToolSet::defaults();
        let mut st = set.tools[4].groups[0].sub_tools[0].settings.clone();
        assert_eq!(set.tools[4].groups[0].sub_tools[0].name, "Soft");
        st.set_size_px(150.0);
        let (w, h) = (1200, 265);
        let px = stroke_preview(&st, w, h, 1.0, straight_line(1.0, 400.0), 0x000000, Some(0xFFFFFF));
        let row =
            |y: u32| (400..800).map(|x| 1.0 - f32::from(px[((y * w + x) * 4) as usize]) / 255.0).sum::<f32>() / 400.0;
        let prof: Vec<f32> = (0..h).map(row).collect();
        let peak = prof.iter().cloned().fold(0.0, f32::max);
        let sum: f32 = prof.iter().sum();
        let half = prof.iter().filter(|&&v| v >= peak / 2.0).count() as f32 / 2.0;
        // (a paper holding all its paint would show 0.94 and 95)
        assert!((peak - 0.622).abs() < 0.035, "peak {peak}");
        assert!((sum / 63.5 - 1.0).abs() < 0.06, "sum {sum}");
        assert!((half - 50.0).abs() < 4.0, "half {half}");
    }

    #[test]
    fn the_pencils_lines_are_as_dark_as_measured() {
        // measured: the pencil at its defaults (10 px), a line at full pressure and 400 px a second,
        // black on white: 0.766 at its middle, 3.68 summed across, a fine grain (its column sums
        // spread 11 %); the mechanical pencil (5 px) 2.99 summed, 0.777 at its middle, spread 9.2 %
        let set = craftstudiopaint_engine::tools::ToolSet::defaults();
        let line = |sub: usize, h: u32| {
            let st = &set.tools[1].groups[0].sub_tools[sub].settings;
            let w = 1200;
            let px = stroke_preview(st, w, h, 1.0, straight_line(1.0, 400.0), 0x000000, Some(0xFFFFFF));
            let cov = |x: u32, y: u32| 1.0 - f32::from(px[((y * w + x) * 4) as usize]) / 255.0;
            let prof: Vec<f32> = (0..h).map(|y| (400..800).map(|x| cov(x, y)).sum::<f32>() / 400.0).collect();
            let cols: Vec<f32> = (400..800).map(|x| (0..h).map(|y| cov(x, y)).sum::<f32>()).collect();
            let mean = cols.iter().sum::<f32>() / 400.0;
            let sd = (cols.iter().map(|c| (c - mean).powi(2)).sum::<f32>() / 400.0).sqrt();
            (prof.iter().cloned().fold(0.0, f32::max), prof.iter().sum::<f32>(), sd / mean)
        };
        assert_eq!(set.tools[1].groups[0].sub_tools[0].name, "Pencil");
        assert_eq!(set.tools[1].groups[0].sub_tools[1].name, "Mechanical pencil");
        let (peak, sum, spread) = line(0, 55);
        // (its paper biting through a grainy picture left 0.32, 1.63 and holes, 45 %)
        assert!((peak - 0.766).abs() < 0.05, "peak {peak}");
        assert!((sum / 3.68 - 1.0).abs() < 0.06, "sum {sum}");
        assert!(spread < 0.2, "spread {spread}");
        let (peak, sum, spread) = line(1, 47);
        // (a round even picture drew 0.84 at its middle, its column sums spread 1.8 %)
        assert!((sum / 2.99 - 1.0).abs() < 0.06, "the mechanical pencil's sum {sum}");
        assert!((peak - 0.777).abs() < 0.05, "the mechanical pencil's peak {peak}");
        assert!(spread > 0.06 && spread < 0.14, "the mechanical pencil's grain {spread}");
    }

    #[test]
    fn a_brush_whose_light_stroke_lays_nothing_shows_in_its_row_pressed_hard() {
        // a wide brush whose paper, as coarse as it is on the canvas, takes the small stroke away whole: its
        // row is drawn again pressed hard, the paper as small as the brush
        let mut s = BrushSettings::round(120.0);
        s.tip.flow = 60.0;
        s.tip.flow_effector = craftstudiopaint_engine::dynamics::Effector::pressure(0.0);
        // (its open squares lie under the row's foot)
        let open = |i: usize| (48..72).contains(&(i / 96)) && i % 96 < 48;
        let paper = (0..96 * 96).map(|i| if open(i) { 255 } else { 0 }).collect();
        s.texture.paper = craftstudiopaint_engine::materials::add_paper(paper, "Far holes");
        s.texture.mode = craftstudiopaint_engine::subtool::TextureMode::Subtract;
        (s.texture.density, s.texture.per_dab) = (100.0, true);
        let first = PreviewShape { again: false, ..ROW_STROKE };
        let ink = |shape| {
            let px = stroke_preview(&s, 191, 35, 1.5, shape, 0xFFFFFF, None);
            px.iter().skip(3).step_by(4).map(|a| f32::from(*a)).sum::<f32>() / 255.0
        };
        assert!(ink(first) < 1.0, "{}", ink(first));
        assert!(ink(ROW_STROKE) > 20.0, "{}", ink(ROW_STROKE));
        // a stroke that shows is drawn once, as measured
        s.texture.paper = None;
        assert_eq!(
            stroke_preview(&s, 191, 35, 1.5, first, 0xFFFFFF, None),
            stroke_preview(&s, 191, 35, 1.5, ROW_STROKE, 0xFFFFFF, None)
        );
    }

    #[test]
    fn a_wide_brush_of_fine_specks_shows_in_its_row_at_its_own_size() {
        // specks of 2 x 2 pixels, one in 8 each way, over an even paper that takes four fifths of each dab:
        // drawn 18 px wide no pixel of the row is all speck
        let tip = (0..96 * 96).map(|i| if i / 96 % 8 < 2 && i % 8 < 2 { 255 } else { 0 }).collect();
        let mut s = BrushSettings::round(96.0);
        s.anti_aliasing = craftstudiopaint_engine::subtool::AntiAliasing::Weak;
        s.tip.pictures = vec![craftstudiopaint_engine::materials::add_tip(tip, "Fine specks").unwrap()];
        s.stroke.gap = craftstudiopaint_engine::subtool::Gap::Narrow;
        s.texture.paper = craftstudiopaint_engine::materials::add_paper(vec![51; 32 * 32], "Even paper");
        s.texture.mode = craftstudiopaint_engine::subtool::TextureMode::Subtract;
        (s.texture.density, s.texture.per_dab) = (100.0, true);
        let ink = |px: Vec<u8>| px.iter().skip(3).step_by(4).map(|a| f32::from(*a)).sum::<f32>() / 255.0;
        let small = ink(preview_once(&s, (191, 35), 1.5, &ROW_STROKE, 0xFFFFFF, None, Pressed::Hard));
        let row = ink(stroke_preview(&s, 191, 35, 1.5, ROW_STROKE, 0xFFFFFF, None));
        assert!(small < 1.0 && row > 20.0, "{small}, {row}");
    }

    #[test]
    fn a_small_pencil_of_a_rough_picture_marks_through_a_dense_paper() {
        // a pencil brought in: a rough picture a little under half painted, drawn 3 px across with the weak
        // anti-aliasing, a paper mostly closed subtracted from each dab. Read from a small even copy of its
        // picture every dab was fainter than the paper takes away: the row blank, the line nothing
        let mut r = craftstudiopaint_engine::random::Random::new(23);
        let blocks: Vec<u8> = (0..24 * 24).map(|_| if r.unit() < 0.45 { 255 } else { 0 }).collect();
        let tip: Vec<u8> = (0..96 * 96).map(|i| blocks[i / 96 / 4 * 24 + i % 96 / 4]).collect();
        let paper: Vec<u8> = (0..64 * 64).map(|_| (52.0 + 44.0 * r.unit()) as u8).collect();
        let mut s = BrushSettings::round(3.2);
        s.anti_aliasing = craftstudiopaint_engine::subtool::AntiAliasing::Weak;
        s.tip.pictures = vec![craftstudiopaint_engine::materials::add_tip(tip, "Rough lead").unwrap()];
        // (turned by chance, else each dab falls on the same pixels of its picture)
        s.tip.direction.sources =
            craftstudiopaint_engine::subtool::direction::BASE | craftstudiopaint_engine::subtool::direction::RANDOM;
        s.tip.direction.random = 100.0;
        s.stroke.gap = craftstudiopaint_engine::subtool::Gap::Narrow;
        s.texture.paper = craftstudiopaint_engine::materials::add_paper(paper, "Closed paper");
        s.texture.mode = craftstudiopaint_engine::subtool::TextureMode::Subtract;
        (s.texture.density, s.texture.per_dab) = (80.0, true);
        let ink = |px: &[u8]| px.iter().skip(3).step_by(4).map(|a| f32::from(*a)).sum::<f32>() / 255.0;
        let line = ink(&stroke_preview(&s, 1200, 40, 1.0, straight_line(1.0, 400.0), 0, None)) / 1000.0;
        assert!(line > 0.12 && line < 1.6, "{line} of ink a pixel of the line");
        let row = ink(&stroke_preview(&s, 191, 35, 1.5, ROW_STROKE, 0xFFFFFF, None));
        assert!(row > 10.0, "the row shows {row}");
        // its paper taken away it lays as much as before, a full line
        s.texture.paper = None;
        let whole = ink(&stroke_preview(&s, 1200, 40, 1.0, straight_line(1.0, 400.0), 0, None)) / 1000.0;
        assert!(whole > 1.5 && whole < 4.2, "{whole}");
    }

    #[test]
    fn the_dry_brush_inks_line_is_as_wide_as_measured() {
        // measured: the dry-brush ink at its defaults (59 px), a line at full pressure and 400 px a
        // second, black on white: solid, 33 px across, 29.3 summed (its picture a flat oval)
        let set = craftstudiopaint_engine::tools::ToolSet::defaults();
        let sub = &set.tools[2].groups[0].sub_tools[8];
        assert_eq!(sub.name, "Dry-brush ink");
        let (w, h) = (1200, 128);
        let px = stroke_preview(&sub.settings, w, h, 1.0, straight_line(1.0, 400.0), 0x000000, Some(0xFFFFFF));
        let row =
            |y: u32| (400..800).map(|x| 1.0 - f32::from(px[((y * w + x) * 4) as usize]) / 255.0).sum::<f32>() / 400.0;
        let prof: Vec<f32> = (0..h).map(row).collect();
        let peak = prof.iter().cloned().fold(0.0, f32::max);
        let sum: f32 = prof.iter().sum();
        // (a round picture drew 43.1)
        assert!(peak > 0.98, "peak {peak}");
        assert!((sum / 29.3 - 1.0).abs() < 0.06, "sum {sum}");
    }

    #[test]
    fn the_dry_brush_inks_light_lines_lay_the_measured_ink() {
        // measured: the dry-brush ink's lines pressed evenly at 400 px a second, their rows summed
        // over 600 px of each (its paper's clouds swing a 100 px stretch by up to 20 %): 14.60 at
        // 0.75, 7.11 at 0.5, 3.97 at 0.35, 1.95 at 0.25 (its streaks at the thumbnail's whole tone
        // laid 1.01, 1.05, 1.17 and 1.18 times as much)
        let set = craftstudiopaint_engine::tools::ToolSet::defaults();
        let sub = &set.tools[2].groups[0].sub_tools[8];
        assert_eq!(sub.name, "Dry-brush ink");
        let (w, h) = (1200, 128);
        for (p, want) in [(0.75, 14.60), (0.5, 7.11), (0.35, 3.97), (0.25, 1.95)] {
            let px = stroke_preview(&sub.settings, w, h, 1.0, straight_line(p, 400.0), 0x000000, Some(0xFFFFFF));
            let row = |y: u32| {
                (400..800).map(|x| 1.0 - f32::from(px[((y * w + x) * 4) as usize]) / 255.0).sum::<f32>() / 400.0
            };
            let sum: f32 = (0..h).map(row).sum();
            assert!((sum / want - 1.0).abs() < 0.08, "pressed {p}: {sum} against {want}");
        }
    }

    #[test]
    fn the_sands_row_shows_as_many_specks_as_measured() {
        // measured: the reference's row about 500 single-pixel specks above its name (557 lit pixels
        // in its top 25 rows); grains read at a third of a pixel lit about 150
        let sand = craftstudiopaint_engine::tools::ToolSet::defaults()
            .tools
            .iter()
            .flat_map(|t| t.groups.iter())
            .flat_map(|g| g.sub_tools.iter())
            .find(|s| s.name == "Sand")
            .map(|s| s.settings.clone())
            .expect("the sand sub tool");
        let px = stroke_preview(&sand, 191, 35, 1.5, ROW_STROKE, 0xFFFFFF, None);
        let lit = px.as_chunks::<4>().0.iter().filter(|p| p[3] > 128).count();
        assert!((400..=750).contains(&lit), "{lit}");
    }

    #[test]
    fn previews_cap_plain_brushes_and_let_sprays_spread_twice_as_far() {
        let d = 1.5;
        // a plain 100 px brush: drawn 18 px wide
        let plain = BrushSettings::round(100.0);
        assert!((preview_settings(&plain, &ROW_STROKE, d, Pressed::AsMeasured).size_px() - 18.0).abs() < 1e-3);
        // a 200 px spray: spread over 36 px, its linked particles shrinking alike
        let mut spray = BrushSettings::round(200.0);
        spray.spray.on = true;
        spray.spray.size_linked = true;
        spray.spray.size = craftstudiopaint_engine::subtool::Length::px(100.0);
        let s = preview_settings(&spray, &ROW_STROKE, d, Pressed::AsMeasured);
        assert!((s.size_px() - 36.0).abs() < 1e-3 && (s.spray.size.pixels() - 18.0).abs() < 1e-3);
        // particles of their own size keep the plain cap's scale (150 px at 200: 13.5 px)
        spray.spray.size_linked = false;
        spray.spray.size = craftstudiopaint_engine::subtool::Length::px(150.0);
        let s = preview_settings(&spray, &ROW_STROKE, d, Pressed::AsMeasured);
        assert!((s.spray.size.pixels() - 13.5).abs() < 1e-3, "{}", s.spray.size.pixels());
        // but never under a pixel (3 px grains at 150: a pixel, not a third of one); a grain under a
        // pixel to start with keeps its size
        spray.size = craftstudiopaint_engine::subtool::Length::px(150.0);
        spray.spray.size = craftstudiopaint_engine::subtool::Length::px(3.0);
        let s = preview_settings(&spray, &ROW_STROKE, d, Pressed::AsMeasured);
        assert!((s.spray.size.pixels() - 1.0).abs() < 1e-3, "{}", s.spray.size.pixels());
        spray.spray.size = craftstudiopaint_engine::subtool::Length::px(0.5);
        assert!((preview_settings(&spray, &ROW_STROKE, d, Pressed::AsMeasured).spray.size.pixels() - 0.5).abs() < 1e-3);
        // a brush under the cap is drawn at its size
        assert!(
            (preview_settings(&BrushSettings::round(5.0), &ROW_STROKE, d, Pressed::AsMeasured).size_px() - 5.0).abs()
                < 1e-3
        );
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

    /// PROBE_LINE `t/g/s`: that default sub tool's straight line, black on white, at its own size
    /// (PROBE_SIZE to change it), pressed PROBE_PRESSURE (1 by default) at PROBE_SPEED px a second
    /// (400); prints the cross-section's coverage every 5 px across its middle third, its peak and its
    /// sum (a probe, run by hand).
    #[test]
    #[ignore]
    fn probe_canvas_line() {
        let Ok(who) = std::env::var("PROBE_LINE") else { return };
        let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok());
        let set = craftstudiopaint_engine::tools::ToolSet::defaults();
        let ix: Vec<usize> = who.split('/').filter_map(|v| v.parse().ok()).collect();
        let sub = &set.tools[ix[0]].groups[ix[1]].sub_tools[ix[2]];
        let mut st = sub.settings.clone();
        if let Some(v) = num("PROBE_SIZE") {
            st.set_size_px(v);
        }
        probe_tweak(&sub.name, &mut st);
        let size = st.size_px();
        let p = num("PROBE_PRESSURE").unwrap_or(1.0);
        let (w, h) = (1200u32, (size * 1.5 + 40.0).round() as u32);
        let shape = straight_line(p, num("PROBE_SPEED").unwrap_or(400.0));
        let px = stroke_preview(&st, w, h, 1.0, shape, 0x000000, Some(0xFFFFFF));
        if let Ok(path) = std::env::var("PROBE_LINE_OUT") {
            std::fs::write(path, &px).expect("write");
            println!("{w} x {h}");
        }
        let cov = |x: u32, y: u32| 1.0 - f32::from(px[((y * w + x) * 4) as usize]) / 255.0;
        let row = |y: u32| (400..800).map(|x| cov(x, y)).sum::<f32>() / 400.0;
        let prof: Vec<f32> = (0..h).map(row).collect();
        let peak = prof.iter().cloned().fold(0.0, f32::max);
        let sum: f32 = prof.iter().sum();
        println!("{} size {size} peak {peak:.3} sum {sum:.2}", sub.name);
        let mid = h / 2;
        for d in (0..=mid).step_by(5) {
            print!("({d},{:.3}) ", prof[(mid + d) as usize]);
        }
        println!();
    }

    /// PROBE_TWEAK: `name:key=value,key=value|name:...` (a probe's settings changes).
    fn probe_tweak(name: &str, st: &mut BrushSettings) {
        use craftstudiopaint_engine::subtool::{DualMode, TextureMode};
        let Ok(all) = std::env::var("PROBE_TWEAK") else { return };
        for part in all.split('|') {
            let Some((who, kvs)) = part.split_once(':') else { continue };
            if who != name {
                continue;
            }
            for kv in kvs.split(',') {
                let Some((k, v)) = kv.split_once('=') else { continue };
                let f: f32 = v.parse().unwrap_or(0.0);
                match k {
                    "texture_off" => st.texture.paper = None,
                    "texture_density" => st.texture.density = f,
                    "texture_mode" => st.texture.mode = TextureMode::from_code(f as i32),
                    "texture_scale" => st.texture.scale = f,
                    "texture_per_dab" => st.texture.per_dab = f > 0.5,
                    "dual_off" => st.dual.on = false,
                    "dual_mode" => st.dual.mode = DualMode::from_code(f as i32),
                    "opacity" => st.ink.opacity = f,
                    "opacity_eff_off" => st.ink.opacity_effector = craftstudiopaint_engine::dynamics::Effector::off(),
                    "size_eff_off" => st.size_effector = craftstudiopaint_engine::dynamics::Effector::off(),
                    "flow" => st.tip.flow = f,
                    "flow_eff_off" => st.tip.flow_effector = craftstudiopaint_engine::dynamics::Effector::off(),
                    "spray_off" => st.spray.on = false,
                    "spray_density" => st.spray.density = f,
                    "interval" => st.stroke.interval = f,
                    "gap" => st.stroke.gap = craftstudiopaint_engine::subtool::Gap::from_code(f as i32),
                    "hardness" => st.tip.hardness = f,
                    "water_edge" => st.water_edge.on = f > 0.5,
                    "spray_size_eff_off" => st.spray.size_effector = craftstudiopaint_engine::dynamics::Effector::off(),
                    "spray_size" => st.spray.size.value = f,
                    "spray_bias" => st.spray.bias = f,
                    "thickness" => st.tip.thickness = f,
                    "angle" => st.tip.direction.angle = f,
                    "darken" => st.stroke.darken_tips = f > 0.5,
                    "size" => st.size.value = f,
                    _ => {}
                }
            }
        }
    }

    /// Writes every default sub tool's row preview as raw RGBA into PROBE_OUT as
    /// `<tool>-<group>-<sub>.rgba` (PROBE_W × PROBE_H pixels at 150 %, the row's area by default),
    /// and the first pen at each of PROBE_SIZES as `size-<n>.rgba`; PROBE_PRESSURE, PROBE_END,
    /// PROBE_HALF, PROBE_CAP and PROBE_SPRAY change the row's stroke (a probe, run by hand).
    #[test]
    #[ignore]
    fn probe_preview_rows() {
        let Ok(out) = std::env::var("PROBE_OUT") else { return };
        let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok());
        let mut shape = ROW_STROKE;
        shape.pressure = num("PROBE_PRESSURE").unwrap_or(shape.pressure);
        shape.end_pressure = num("PROBE_END").unwrap_or(shape.end_pressure);
        shape.half = num("PROBE_HALF").unwrap_or(shape.half);
        shape.cap = num("PROBE_CAP").unwrap_or(shape.cap);
        shape.spray_cap = num("PROBE_SPRAY").unwrap_or(shape.spray_cap);
        shape.pressure_power = num("PROBE_POWER").unwrap_or(shape.pressure_power);
        shape.speed = num("PROBE_SPEED").unwrap_or(shape.speed);
        shape.speed_start = num("PROBE_SPEED_START").unwrap_or(shape.speed_start);
        shape.spray_gap = num("PROBE_GAP").unwrap_or(shape.spray_gap);
        shape.spray_plain_particles = num("PROBE_PLAIN").map_or(shape.spray_plain_particles, |v| v > 0.5);
        shape.mixing = num("PROBE_MIX").map_or(shape.mixing, |v| v > 0.5);
        shape.mid_y = num("PROBE_MIDY").unwrap_or(shape.mid_y);
        shape.mid_x = num("PROBE_MIDX").unwrap_or(shape.mid_x);
        let d = 1.5;
        let w = num("PROBE_W").unwrap_or((ROW_AREA.0 * d).round()) as u32;
        let h = num("PROBE_H").unwrap_or((ROW_AREA.1 * d).round()) as u32;
        let set = craftstudiopaint_engine::tools::ToolSet::defaults();
        // PROBE_PAPERS: a folder whose `paper_<n>.raw` (a square of grey) stands in for our paper n
        let swaps: Vec<Option<u16>> = std::env::var_os("PROBE_PAPERS").map_or_else(Vec::new, |dir| {
            let dir = std::path::PathBuf::from(dir);
            (0..craftstudiopaint_engine::materials::paper::COUNT)
                .map(|i| {
                    std::fs::read(dir.join(format!("paper_{i}.raw")))
                        .ok()
                        .and_then(|px| craftstudiopaint_engine::materials::add_paper(px, "tried"))
                })
                .collect()
        });
        for (t, tool) in set.tools.iter().enumerate() {
            for (g, group) in tool.groups.iter().enumerate() {
                for (s, sub) in group.sub_tools.iter().enumerate() {
                    let mut st = sub.settings.clone();
                    probe_tweak(&sub.name, &mut st);
                    for p in [&mut st.texture.paper, &mut st.dual.texture.paper] {
                        if let Some(Some(to)) = p.and_then(|id| swaps.get(usize::from(id))) {
                            *p = Some(*to);
                        }
                    }
                    let px = stroke_preview(&st, w, h, d, shape, row_colour(&st), None);
                    std::fs::write(format!("{out}/{t}-{g}-{s}.rgba"), px).expect("write");
                }
            }
        }
        let pen = &set.tools[0].groups[0].sub_tools[0];
        let sizes = std::env::var("PROBE_SIZES").unwrap_or_default();
        for v in sizes.split(',').filter_map(|v| v.parse::<f32>().ok()) {
            let mut st = pen.settings.clone();
            st.set_size_px(v);
            let px = stroke_preview(&st, w, h, d, shape, 0xFFFFFF, None);
            std::fs::write(format!("{out}/size-{v}.rgba"), px).expect("write");
        }
        println!("{w} x {h}");
    }
}
