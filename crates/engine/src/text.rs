//! Text layers (basic): a block of text drawn in one font, size and colour, its lines from a top
//! left corner. Its picture is drawn again whenever the text changes. Drawn in Inter (SIL Open Font
//! License, `assets/fonts`) until fonts can be chosen.

use ab_glyph::{Font, FontRef, ScaleFont, point};

use crate::colour::Rgba;
use crate::raster::Raster;

/// The font text layers are drawn in.
static FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");

/// A text layer's text and how it is set.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub text: String,
    /// The top left corner, canvas pixels.
    pub x: f32,
    pub y: f32,
    /// The font size, points (at the document's resolution).
    pub size: f32,
    pub colour: Rgba,
}

/// How wide one line of `text` is set in the built-in font at `size` (its em, as the apps' text
/// sizes go), the same units.
pub fn advance(text: &str, size: f32) -> f32 {
    let Ok(font) = FontRef::try_from_slice(FONT_BYTES) else { return 0.0 };
    if !(size.is_finite() && size > 0.0) {
        return 0.0;
    }
    // the glyph scale is the font's height (ascent to descent), not its em
    let em = font.units_per_em().unwrap_or(1.0).max(1.0);
    let scaled = font.as_scaled(size * font.height_unscaled() / em);
    let mut x = 0.0;
    let mut prev = None;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(p) = prev {
            x += scaled.kern(p, id);
        }
        prev = Some(id);
        x += scaled.h_advance(id);
    }
    x
}

/// The font size a new text starts at, points. (A placeholder until measured.)
pub const DEFAULT_SIZE: f32 = 12.0;

/// The size limits, points.
pub const MIN_SIZE: f32 = 0.5;
pub const MAX_SIZE: f32 = 2000.0;

impl TextBox {
    /// A layer's name for this text: its first line (a text layer is named by what it says).
    pub fn name(&self) -> String {
        let first = self.text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
        if first.is_empty() { "Text".to_owned() } else { first.chars().take(40).collect() }
    }

    /// The font size in pixels at `dpi`.
    pub fn size_px(&self, dpi: u32) -> f32 {
        let pt = if self.size.is_finite() { self.size.clamp(MIN_SIZE, MAX_SIZE) } else { DEFAULT_SIZE };
        pt * dpi.max(1) as f32 / 72.0
    }

    /// The text drawn onto a clear `width` × `height` raster at `dpi`.
    pub fn render(&self, width: u32, height: u32, dpi: u32) -> Raster {
        let mut r = Raster::new(width, height);
        let Ok(font) = FontRef::try_from_slice(FONT_BYTES) else { return r };
        let px = self.size_px(dpi);
        let scaled = font.as_scaled(px);
        let line_height = scaled.ascent() - scaled.descent() + scaled.line_gap();
        let c = self.colour.clamped();
        let mut baseline = self.y + scaled.ascent();
        for line in self.text.lines() {
            let mut x = self.x;
            let mut prev = None;
            for ch in line.chars() {
                let id = scaled.glyph_id(ch);
                if let Some(p) = prev {
                    x += scaled.kern(p, id);
                }
                prev = Some(id);
                let glyph = id.with_scale_and_position(px, point(x, baseline));
                x += scaled.h_advance(id);
                let Some(outlined) = font.outline_glyph(glyph) else { continue };
                let b = outlined.px_bounds();
                outlined.draw(|gx, gy, cover| {
                    let (cx, cy) = (b.min.x as i64 + i64::from(gx), b.min.y as i64 + i64::from(gy));
                    if cx < 0 || cy < 0 || cx >= i64::from(width) || cy >= i64::from(height) {
                        return;
                    }
                    let a = (cover.clamp(0.0, 1.0) * c.a).clamp(0.0, 1.0);
                    if a <= 0.0 {
                        return;
                    }
                    let (cx, cy) = (cx as u32, cy as u32);
                    // glyphs of one line may overlap a little: the stronger coverage wins
                    let was = r.pixel(cx, cy);
                    if f32::from(was[3]) / 255.0 >= a {
                        return;
                    }
                    let byte = |v: f32| (v * a * 255.0).round().clamp(0.0, 255.0) as u8;
                    r.set_pixel(cx, cy, [byte(c.r), byte(c.g), byte(c.b), (a * 255.0).round() as u8]);
                });
            }
            baseline += line_height;
        }
        r.drop_clear_tiles();
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_drawn_in_its_colour_from_its_corner() {
        let t = TextBox { text: "Hello\nHi".into(), x: 10.0, y: 10.0, size: 24.0, colour: Rgba::BLACK };
        // 24 pt at 72 dpi: 24 px
        assert_eq!(t.size_px(72), 24.0);
        let r = t.render(200, 100, 72);
        let painted = r.painted_bounds();
        assert!(!painted.is_empty());
        // within its box: from its corner, two lines
        assert!(painted.x0 >= 10 && painted.y0 >= 10 && painted.y1 < 10 + 24 * 3, "{painted:?}");
        assert!(painted.y1 > 10 + 24, "two lines: {painted:?}");
        // the H's upright is solid black
        let solid = (0..100).flat_map(|y| (0..200).map(move |x| (x, y))).any(|(x, y)| r.pixel(x, y) == [0, 0, 0, 255]);
        assert!(solid);
        // a line's width at an em: Inter's "File" at 12 about 20 wide
        let w = advance("File", 12.0);
        assert!(w > 17.0 && w < 24.0, "{w}");
        assert_eq!((advance("", 12.0), advance("x", f32::NAN)), (0.0, 0.0));
        assert_eq!(
            (t.name(), TextBox { text: "  \n".into(), ..t.clone() }.name()),
            ("Hello".to_owned(), "Text".to_owned())
        );
        // nothing outside the canvas
        let off = TextBox { x: 500.0, ..t };
        assert!(off.render(200, 100, 72).is_clear());
    }
}
