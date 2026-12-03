//! Text layers: a text of one or more lines set in one face, size and colour, across (lines top to
//! bottom, each lined up left, centred or right in the box as wide as the longest) or down (lines
//! as columns right to left, characters top to bottom: runs of up to two half-width characters
//! stand upright side by side, longer ones lie on their side). Lines stand 1.2 × the size apart
//! as text starts (the stored percentage). Its picture is drawn again whenever the text changes.
//! Characters may carry their own styles (bold, italic, underlined, struck), size, colour and face:
//! those set on a selection while the text was typed (measured: only the selected characters
//! change, a line's characters share one baseline at its biggest characters' ascent, and what is
//! typed after a character takes its look).

use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, point};

use crate::colour::Rgba;
use crate::fonts;
use crate::raster::Raster;

/// How a text's lines line up in its box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
    #[default]
    Left,
    Centre,
    Right,
}

impl TextAlign {
    pub const ALL: [TextAlign; 3] = [TextAlign::Left, TextAlign::Centre, TextAlign::Right];

    pub fn code(self) -> u8 {
        match self {
            TextAlign::Left => 0,
            TextAlign::Centre => 1,
            TextAlign::Right => 2,
        }
    }

    pub fn from_code(c: u8) -> TextAlign {
        match c {
            1 => TextAlign::Centre,
            2 => TextAlign::Right,
            _ => TextAlign::Left,
        }
    }
}

/// A character's look: bold, italic, underlined, struck through, its size (points), its colour
/// and its face (0 the text's own, n the text's `faces[n - 1]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub size: f32,
    pub colour: Rgba,
    pub font: u16,
}

impl CharStyle {
    /// The styles as four bits (bold 1, italic 2, underline 4, strike 8), as kept in files.
    pub fn bits(self) -> u8 {
        u8::from(self.bold) | u8::from(self.italic) << 1 | u8::from(self.underline) << 2 | u8::from(self.strike) << 3
    }

    /// The four styles from their bits (size, colour and face left as `like`'s).
    pub fn from_bits(b: u8, like: CharStyle) -> CharStyle {
        CharStyle { bold: b & 1 != 0, italic: b & 2 != 0, underline: b & 4 != 0, strike: b & 8 != 0, ..like }
    }

    /// Style `which` (0 bold, 1 italic, 2 underline, 3 strike).
    pub fn get(self, which: u8) -> bool {
        self.bits() & (1 << which.min(3)) != 0
    }

    /// The same with style `which` on or off.
    pub fn with(self, which: u8, on: bool) -> CharStyle {
        let bit = 1u8 << which.min(3);
        CharStyle::from_bits(if on { self.bits() | bit } else { self.bits() & !bit }, self)
    }
}

/// A text layer's text and how it is set.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub text: String,
    /// Across: the first line's top left (its ascent line). Down: the press that made it (the
    /// first column's top, a little right of its middle).
    pub x: f32,
    pub y: f32,
    /// The font size, points (at the document's resolution).
    pub size: f32,
    pub colour: Rgba,
    /// The face's PostScript name (empty: the built-in one).
    pub font: String,
    pub align: TextAlign,
    pub vertical: bool,
    /// The lines' spacing, percent of the size.
    pub line_space: f32,
    /// Bold (the family's bold face, else thickened), italic (its italic face, else slanted),
    /// underlined, struck through (measured: see [`STYLE_LINE`]).
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// Each character's own look (one per character of `text`, line breaks included), or empty
    /// when every character is set as the text above.
    pub styles: Vec<CharStyle>,
    /// The other faces characters are set in (PostScript names; a character's `font` n is
    /// `faces[n - 1]`).
    pub faces: Vec<String>,
    /// A text box dragged out: its width and height, canvas pixels, from the text's corner; the
    /// lines wrap at its width and what runs past its foot is hidden (measured). None: each line
    /// runs as long as it is typed.
    pub frame: Option<(f32, f32)>,
    /// How far the text is turned about its box's middle, radians, clockwise as it shows (the
    /// turning handle over the box's top, measured).
    pub angle: f32,
    /// A box's lines filled out to its width (measured: four choices under Wrap text at frame):
    /// 0, 1, 2 the last line of each paragraph left, centred or right; 3 every line filled.
    pub justify: Option<u8>,
}

/// The underline's and the strike's thickness, and the underline's gap under the baseline, ems
/// (measured at 30 px: a 2 px line from 1 px under the baseline; the strike's top 0.4 em above
/// it).
pub const STYLE_LINE: f32 = 1.0 / 15.0;
const UNDERLINE_GAP: f32 = 1.0 / 30.0;
const STRIKE_TOP: f32 = 0.4;
/// The slant of a face drawn italic without an italic face: across per down (measured about 0.2).
pub const SLANT: f32 = 0.2;

/// The face the interface's own text is set in, when the app found the system's (none: the
/// built-in).
static INTERFACE: std::sync::OnceLock<&'static [u8]> = std::sync::OnceLock::new();

/// Sets the interface's text in `face` (a font file's bytes: the system's own interface font, as the
/// app we match sets its text on Windows); false when it isn't a font or one is already set.
pub fn set_interface_face(face: &'static [u8]) -> bool {
    FontRef::try_from_slice(face).is_ok() && INTERFACE.set(face).is_ok()
}

/// The interface's face: the one set, else the built-in.
pub fn interface_face() -> &'static [u8] {
    INTERFACE.get().copied().unwrap_or(fonts::BUILT_IN)
}

/// Whether the interface's text is in the built-in face (no system face set).
pub fn interface_face_is_built_in() -> bool {
    INTERFACE.get().is_none()
}

/// How wide one line of `text` is in the interface's face at `size` (its em), the same units.
pub fn interface_advance(text: &str, size: f32) -> f32 {
    let Ok(font) = FontRef::try_from_slice(interface_face()) else { return advance(text, size) };
    if !(size.is_finite() && size > 0.0) {
        return 0.0;
    }
    let scaled = font.as_scaled(em_scale(&font, size));
    line_advance(&scaled, text)
}

/// How wide one line of `text` is set in the built-in font at `size` (its em, as the apps' text
/// sizes go), the same units.
pub fn advance(text: &str, size: f32) -> f32 {
    let Ok(font) = FontRef::try_from_slice(fonts::BUILT_IN) else { return 0.0 };
    if !(size.is_finite() && size > 0.0) {
        return 0.0;
    }
    let scaled = font.as_scaled(em_scale(&font, size));
    line_advance(&scaled, text)
}

/// The glyph scale that makes a face's em `px` (ab_glyph's scale is its height, ascent to
/// descent).
fn em_scale(font: &impl Font, px: f32) -> PxScale {
    let em = font.units_per_em().unwrap_or(1.0).max(1.0);
    PxScale::from(px * font.height_unscaled() / em)
}

fn line_advance<F: Font>(scaled: &ab_glyph::PxScaleFont<&F>, text: &str) -> f32 {
    let mut x = 0.0;
    let mut prev: Option<GlyphId> = None;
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

/// The font size a new text starts at, points: the text tool's stored default (measured 30).
pub const DEFAULT_SIZE: f32 = 30.0;

/// The size limits, points.
pub const MIN_SIZE: f32 = 0.5;
pub const MAX_SIZE: f32 = 2000.0;

/// Points at `dpi` as pixels (an unusable size read as the default).
fn points_px(pt: f32, dpi: u32) -> f32 {
    let pt = if pt.is_finite() { pt.clamp(MIN_SIZE, MAX_SIZE) } else { DEFAULT_SIZE };
    pt * dpi.max(1) as f32 / 72.0
}

/// The lines' spacing a text starts with, percent of the size (stored).
pub const DEFAULT_LINE_SPACE: f32 = 120.0;

/// Down: how far right of the first column's middle the press is, ems (measured once, at 30 pt).
const DOWN_PRESS_RIGHT: f32 = 0.25;

/// Runs of this many half-width characters or fewer stand upright in a column (stored 2).
pub const UPRIGHT_RUN: usize = 2;

/// Whether `c` is set half-width (Latin and its kin; narrow forms), as opposed to the full-width
/// characters that stand upright in a column.
fn half_width(c: char) -> bool {
    let u = c as u32;
    !(matches!(u, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F)
        || matches!(u, 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x2_0000..=0x3_FFFD))
}

/// A glyph placed: across (its baseline origin) or lying on its side (turned a quarter clockwise
/// about its baseline origin, its baseline running down the page).
#[derive(Clone, Copy, Debug)]
struct Placed {
    id: GlyphId,
    x: f32,
    y: f32,
    turned: bool,
    /// Its face (see [`face_slot`]), its character's place in the text and its size, pixels.
    face: usize,
    index: usize,
    px: f32,
}

/// A face's slot by its family (0 the text's own) and styles: regular, bold, italic, bold italic.
fn face_slot(font: u16, bold: bool, italic: bool) -> usize {
    usize::from(font) * 4 + (usize::from(bold) | usize::from(italic) << 1)
}

/// The faces a text is set in, by slot: each with what of its style it lacks (a bold or italic
/// face its family hasn't, drawn thickened or slanted).
struct Faces<'a> {
    fonts: Vec<Option<(FontRef<'a>, bool, bool)>>,
    /// The slot of the text's own face and styles (what an empty line is measured in).
    main: usize,
}

impl<'a> Faces<'a> {
    fn font(&self, slot: usize) -> Option<&FontRef<'a>> {
        self.fonts
            .get(slot)
            .and_then(Option::as_ref)
            .or_else(|| self.fonts.get(self.main).and_then(Option::as_ref))
            .map(|f| &f.0)
    }

    fn fakes(&self, slot: usize) -> (bool, bool) {
        self.fonts.get(slot).and_then(Option::as_ref).map_or((false, false), |f| (f.1, f.2))
    }
}

impl TextBox {
    /// A text across at (x, y), left-aligned, in the built-in face, lines at the stored spacing.
    pub fn new(text: &str, x: f32, y: f32, size: f32, colour: Rgba) -> TextBox {
        TextBox {
            text: text.to_owned(),
            x,
            y,
            size,
            colour,
            font: String::new(),
            align: TextAlign::Left,
            vertical: false,
            line_space: DEFAULT_LINE_SPACE,
            bold: false,
            italic: false,
            underline: false,
            strike: false,
            styles: Vec::new(),
            faces: Vec::new(),
            frame: None,
            angle: 0.0,
            justify: None,
        }
    }

    /// The turn as used: none for an unusable one.
    pub fn turn(&self) -> f32 {
        if self.angle.is_finite() { self.angle } else { 0.0 }
    }

    /// The middle the text turns about: its box's (canvas pixels at `dpi`).
    pub fn pivot(&self, dpi: u32) -> (f32, f32) {
        let [x0, y0, x1, y1] = self.bounds(dpi);
        ((x0 + x1) / 2.0, (y0 + y1) / 2.0)
    }

    /// Point (`x`, `y`) of the text as set upright, where it shows once turned (canvas pixels).
    pub fn turned_point(&self, x: f32, y: f32, dpi: u32) -> (f32, f32) {
        let (cx, cy) = self.pivot(dpi);
        let (s, c) = self.turn().sin_cos();
        let (dx, dy) = (x - cx, y - cy);
        (cx + dx * c - dy * s, cy + dx * s + dy * c)
    }

    /// Canvas point (`x`, `y`) where it lies on the text as set upright.
    pub fn upright_point(&self, x: f32, y: f32, dpi: u32) -> (f32, f32) {
        let (cx, cy) = self.pivot(dpi);
        let (s, c) = self.turn().sin_cos();
        let (dx, dy) = (x - cx, y - cy);
        (cx + dx * c + dy * s, cy - dx * s + dy * c)
    }

    /// The box's four corners as they show (top left, top right, bottom right, bottom left),
    /// `pad` canvas pixels outside it.
    pub fn corners(&self, dpi: u32, pad: f32) -> [(f32, f32); 4] {
        let [x0, y0, x1, y1] = self.bounds(dpi);
        let (x0, y0, x1, y1) = (x0 - pad, y0 - pad, x1 + pad, y1 + pad);
        [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| self.turned_point(x, y, dpi))
    }

    /// The box's width and height when it is one (across only), canvas pixels.
    pub fn frame_size(&self) -> Option<(f32, f32)> {
        self.frame.filter(|(w, h)| !self.vertical && w.is_finite() && h.is_finite() && *w > 0.0 && *h > 0.0)
    }

    /// Whether canvas point (`x`, `y`) is on the text (its box), at `dpi`.
    pub fn contains(&self, x: f32, y: f32, dpi: u32) -> bool {
        let (x, y) = if self.turn() != 0.0 { self.upright_point(x, y, dpi) } else { (x, y) };
        let [x0, y0, x1, y1] = self.bounds(dpi);
        x >= x0.min(x1) && x <= x0.max(x1) && y >= y0.min(y1) && y <= y0.max(y1)
    }

    /// A layer's name for this text: what it says, its lines joined by spaces (measured: "Hello
    /// there a longer line" for two lines).
    pub fn name(&self) -> String {
        let joined = self.text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
        if joined.is_empty() { "Text".to_owned() } else { joined.chars().take(40).collect() }
    }

    /// The font size in pixels at `dpi`.
    pub fn size_px(&self, dpi: u32) -> f32 {
        points_px(self.size, dpi)
    }

    /// The distance between lines, pixels at `dpi`.
    pub fn pitch(&self, dpi: u32) -> f32 {
        let space = if self.line_space.is_finite() { self.line_space.clamp(1.0, 1000.0) } else { DEFAULT_LINE_SPACE };
        self.size_px(dpi) * space / 100.0
    }

    /// The text's own styles (what a character without its own is set in).
    pub fn base_style(&self) -> CharStyle {
        CharStyle {
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            strike: self.strike,
            size: self.size,
            colour: self.colour,
            font: 0,
        }
    }

    /// The name of face `k` (0 the text's own).
    pub fn face_name(&self, k: u16) -> &str {
        match k {
            0 => &self.font,
            _ => self.faces.get(usize::from(k) - 1).map_or(&self.font, String::as_str),
        }
    }

    /// Face `name`'s number for a character (added to the text's faces when new).
    fn face_number(&mut self, name: &str) -> u16 {
        if name == self.font {
            return 0;
        }
        if let Some(k) = self.faces.iter().position(|f| f == name) {
            return k as u16 + 1;
        }
        self.faces.push(name.to_owned());
        self.faces.len() as u16
    }

    /// Changes the look of the characters from `start` to `end` (a selection) by `f`, or the
    /// whole text's (its own and every character's) with nothing selected.
    fn change_look(&mut self, start: usize, end: usize, f: impl Fn(&mut CharStyle)) {
        let n = self.text.chars().count();
        let (a, b) = (start.min(end).min(n), start.max(end).min(n));
        if a == b {
            let mut base = self.base_style();
            f(&mut base);
            self.set_base(base);
            for st in &mut self.styles {
                f(st);
            }
        } else {
            if self.styles.len() != n {
                self.styles = vec![self.base_style(); n];
            }
            for st in self.styles.iter_mut().take(b).skip(a) {
                f(st);
            }
        }
        self.tidy_styles();
    }

    /// The text's own look set to `s` (a face other than its own becomes its own; characters
    /// in the old one keep it).
    fn set_base(&mut self, s: CharStyle) {
        (self.bold, self.italic, self.underline, self.strike) = (s.bold, s.italic, s.underline, s.strike);
        self.size = s.size;
        self.colour = s.colour;
        if s.font != 0 {
            let name = self.face_name(s.font).to_owned();
            let old = std::mem::replace(&mut self.font, name);
            let old_k = self.face_number(&old);
            let new_k = s.font;
            for st in &mut self.styles {
                st.font = match st.font {
                    0 => old_k,
                    k if k == new_k => 0,
                    k => k,
                };
            }
        }
    }

    /// The size (points) of the characters from `start` to `end`, or of the whole text with
    /// nothing selected (measured: only the selected characters grow).
    pub fn set_size(&mut self, start: usize, end: usize, size: f32) {
        let size = if size.is_finite() { size.clamp(MIN_SIZE, MAX_SIZE) } else { DEFAULT_SIZE };
        self.change_look(start, end, |s| s.size = size);
    }

    /// The colour of the characters from `start` to `end`, or of the whole text.
    pub fn set_colour(&mut self, start: usize, end: usize, colour: Rgba) {
        self.change_look(start, end, |s| s.colour = colour);
    }

    /// The face of the characters from `start` to `end`, or of the whole text.
    pub fn set_font(&mut self, start: usize, end: usize, name: &str) {
        let n = self.text.chars().count();
        if start.min(end).min(n) == start.max(end).min(n) {
            // the whole text: its own face, every character's too
            self.font = name.to_owned();
            for st in &mut self.styles {
                st.font = 0;
            }
            self.tidy_styles();
            return;
        }
        let k = self.face_number(name);
        self.change_look(start, end, |s| s.font = k);
    }

    /// The size the characters from `start` to `end` are set in (the first's), or the text's own
    /// with nothing selected.
    pub fn size_of(&self, start: usize, end: usize) -> f32 {
        if start == end || self.styles.is_empty() { self.size } else { self.style_at(start.min(end)).size }
    }

    /// The face the characters from `start` to `end` are set in (the first's), or the text's own.
    pub fn font_of(&self, start: usize, end: usize) -> &str {
        if start == end || self.styles.is_empty() {
            &self.font
        } else {
            self.face_name(self.style_at(start.min(end)).font)
        }
    }

    /// The styles of the character at `index` (its own, or the text's).
    pub fn style_at(&self, index: usize) -> CharStyle {
        self.styles.get(index).copied().unwrap_or_else(|| self.base_style())
    }

    /// Whether style `which` (0 bold, 1 italic, 2 underline, 3 strike) is on for every character
    /// from `start` to `end` (a selection), or, with nothing selected, for the whole text.
    pub fn style_on(&self, start: usize, end: usize, which: u8) -> bool {
        let n = self.text.chars().count();
        let (a, b) = (start.min(end).min(n), start.max(end).min(n));
        if self.styles.is_empty() {
            return self.base_style().get(which);
        }
        let (a, b) = if a == b { (0, n) } else { (a, b) };
        (a..b).all(|i| self.style_at(i).get(which))
    }

    /// Turns style `which` on or off for the characters from `start` to `end` (a selection, in
    /// characters), or for the whole text when nothing is selected (measured).
    pub fn set_style(&mut self, start: usize, end: usize, which: u8, on: bool) {
        let n = self.text.chars().count();
        let (a, b) = (start.min(end).min(n), start.max(end).min(n));
        if a == b {
            let base = self.base_style().with(which, on);
            self.set_base(base);
            for st in &mut self.styles {
                *st = st.with(which, on);
            }
        } else {
            if self.styles.len() != n {
                self.styles = vec![self.base_style(); n];
            }
            for st in self.styles.iter_mut().take(b).skip(a) {
                *st = st.with(which, on);
            }
        }
        self.tidy_styles();
    }

    /// Characters all in one style: that is the text's own, none kept apart.
    fn tidy_styles(&mut self) {
        if self.styles.len() != self.text.chars().count() {
            self.styles.clear();
            return;
        }
        if let Some(first) = self.styles.first().copied()
            && self.styles.iter().all(|s| *s == first)
        {
            self.set_base(first);
            self.styles.clear();
        }
        if self.styles.is_empty() {
            self.faces.clear();
        }
    }

    /// The text now reads `text`: the characters kept keep their styles, those typed take the
    /// style of the character before them (the first one's after them; measured).
    pub fn replace_text(&mut self, text: &str) {
        if self.styles.is_empty() {
            text.clone_into(&mut self.text);
            return;
        }
        let old: Vec<char> = self.text.chars().collect();
        let new: Vec<char> = text.chars().collect();
        let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let room = old.len().min(new.len()) - prefix;
        let suffix = old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| a == b).count();
        let typed = new.len() - prefix - suffix;
        let like = if prefix > 0 { self.style_at(prefix - 1) } else { self.style_at(old.len() - suffix) };
        let mut styles = Vec::with_capacity(new.len());
        styles.extend(self.styles.iter().take(prefix).copied());
        styles.extend(std::iter::repeat_n(like, typed));
        styles.extend(self.styles.iter().skip(old.len() - suffix).copied());
        text.clone_into(&mut self.text);
        self.styles = styles;
        self.tidy_styles();
    }

    /// The faces the text is set in: each family's, for each mix of bold and italic it uses.
    fn faces(&self) -> Faces<'static> {
        let main = face_slot(0, self.bold, self.italic);
        let slots = (self.faces.len() + 1) * 4;
        let mut used = vec![false; slots];
        if let Some(u) = used.get_mut(main) {
            *u = true;
        }
        for st in &self.styles {
            if let Some(u) = used.get_mut(face_slot(st.font, st.bold, st.italic)) {
                *u = true;
            }
        }
        let mut fonts: Vec<Option<(FontRef<'static>, bool, bool)>> = vec![None; slots];
        for (slot, f) in fonts.iter_mut().enumerate() {
            if !used.get(slot).copied().unwrap_or(false) {
                continue;
            }
            let base = fonts::find(self.face_name((slot / 4) as u16));
            let (bold, italic) = (slot & 1 != 0, slot & 2 != 0);
            let styled = if bold || italic { fonts::styled(base, bold, italic) } else { None };
            let face = styled.unwrap_or(base);
            let (data, index) = face.data().or_else(|| fonts::built_in().data()).unwrap_or((fonts::BUILT_IN, 0));
            let has = |word: &str| styled.is_some_and(|f| f.info.style.contains(word));
            let fake_bold = bold && !has("Bold");
            let fake_italic = italic && !(has("Italic") || has("Oblique"));
            let font = FontRef::try_from_slice_and_index(data, index)
                .or_else(|_| FontRef::try_from_slice(fonts::BUILT_IN))
                .ok();
            *f = font.map(|font| (font, fake_bold, fake_italic));
        }
        Faces { fonts, main }
    }

    /// Each character's face slot and size in pixels (the text's own where it has none).
    fn slots(&self, dpi: u32) -> Vec<(usize, f32)> {
        let n = self.text.chars().count();
        (0..n)
            .map(|i| self.style_at(i))
            .map(|s| (face_slot(s.font, s.bold, s.italic), points_px(s.size, dpi)))
            .collect()
    }

    /// Sets the text out: the glyphs placed, and the box they fill (x0, y0, x1, y1), canvas
    /// pixels. A line's characters share one baseline, as far under its top as its biggest
    /// characters' ascent (measured); lines stand the spacing of their biggest size apart.
    fn set_out(&self, faces: &Faces, dpi: u32) -> (Vec<Placed>, [f32; 4]) {
        let px = self.size_px(dpi);
        let Some(main) = faces.font(faces.main) else { return (Vec::new(), [self.x, self.y, self.x, self.y]) };
        let scaled_main = main.as_scaled(em_scale(main, px));
        let (ascent, descent) = (scaled_main.ascent(), -scaled_main.descent());
        let pitch = self.pitch(dpi);
        let space = self.pitch(dpi) / px.max(1e-3);
        let slots = self.slots(dpi);
        // the lines, each with its first character's place in the text
        let mut lines: Vec<(usize, Vec<char>)> = Vec::new();
        let mut at = 0usize;
        for line in self.text.split('\n') {
            let chars: Vec<char> = line.chars().collect();
            let n = chars.len();
            let kept = chars.iter().rposition(|c| *c != '\r').map_or(0, |p| p + 1);
            lines.push((at, chars.into_iter().take(kept).collect()));
            at += n + 1;
        }
        let slot_of = |i: usize| slots.get(i).copied().unwrap_or((faces.main, px));
        // a line's ascent, descent and biggest size (the text's own for an empty line)
        let metrics = |first: usize, n: usize| -> (f32, f32, f32) {
            if n == 0 {
                return (ascent, descent, px);
            }
            (first..first + n).fold((0.0f32, 0.0f32, 0.0f32), |(a, d, s), i| {
                let (face, cpx) = slot_of(i);
                match faces.font(face) {
                    Some(f) => {
                        let m = f.as_scaled(em_scale(f, cpx));
                        (a.max(m.ascent()), d.max(-m.descent()), s.max(cpx))
                    }
                    None => (a, d, s.max(cpx)),
                }
            })
        };
        // a run of characters (from text place `first`) placed along a line: its length
        let place_run = |out: &mut Vec<Placed>, run: &[char], first: usize, mut x: f32, y: f32, turned: bool| -> f32 {
            let start = if turned { y } else { x };
            let mut along = start;
            let mut prev: Option<(usize, GlyphId)> = None;
            for (k, ch) in run.iter().enumerate() {
                let index = first + k;
                let (face, cpx) = slot_of(index);
                let Some(font) = faces.font(face) else { continue };
                let scaled = font.as_scaled(em_scale(font, cpx));
                let id = scaled.glyph_id(*ch);
                if let Some((pf, p)) = prev
                    && pf == face
                {
                    along += scaled.kern(p, id);
                }
                prev = Some((face, id));
                if turned {
                    out.push(Placed { id, x, y: along, turned, face, index, px: cpx });
                } else {
                    x = along;
                    out.push(Placed { id, x, y, turned, face, index, px: cpx });
                }
                along += scaled.h_advance(id);
            }
            along - start
        };
        let width_of = |run: &[char], first: usize| -> f32 {
            let mut scratch = Vec::new();
            place_run(&mut scratch, run, first, 0.0, 0.0, false)
        };
        let mut out = Vec::new();
        if !self.vertical {
            // a box's lines wrap at its width: after the last space that fits, else before the
            // character that doesn't (the spaces at a wrap stay at the line's end)
            let box_width = self.frame_size().map(|f| f.0);
            if let Some(limit) = box_width {
                let mut wrapped: Vec<(usize, Vec<char>)> = Vec::new();
                for (first, line) in lines {
                    let mut start = 0usize;
                    while start < line.len() {
                        let rest = line.get(start..).unwrap_or_default();
                        let mut end = start + rest.len();
                        if width_of(rest, first + start) > limit {
                            // the most characters that fit (at least one)
                            let mut fit = start + 1;
                            while fit < line.len()
                                && width_of(line.get(start..fit + 1).unwrap_or_default(), first + start) <= limit
                            {
                                fit += 1;
                            }
                            end = match line.get(start..fit).and_then(|seg| seg.iter().rposition(|c| *c == ' ')) {
                                Some(sp) if sp > 0 || line.get(fit) == Some(&' ') => {
                                    // through the spaces after the break
                                    let mut e = start + sp + 1;
                                    while line.get(e) == Some(&' ') {
                                        e += 1;
                                    }
                                    e
                                }
                                _ if line.get(fit) == Some(&' ') => {
                                    let mut e = fit;
                                    while line.get(e) == Some(&' ') {
                                        e += 1;
                                    }
                                    e
                                }
                                _ => fit,
                            };
                        }
                        let seg: Vec<char> = line.get(start..end).unwrap_or_default().to_vec();
                        wrapped.push((first + start, seg));
                        start = end;
                    }
                    if line.is_empty() {
                        wrapped.push((first, Vec::new()));
                    }
                }
                lines = wrapped;
            }
            // a wrapped line's spaces at its end take no room
            let widths: Vec<f32> = lines
                .iter()
                .map(|(first, l)| {
                    let kept = if box_width.is_some() {
                        l.iter().rposition(|c| *c != ' ').map_or(0, |p| p + 1)
                    } else {
                        l.len()
                    };
                    width_of(l.get(..kept).unwrap_or_default(), *first)
                })
                .collect();
            let wide = box_width.unwrap_or_else(|| widths.iter().copied().fold(0.0f32, f32::max));
            let mut baseline = self.y;
            let mut last_descent = descent;
            for (i, ((first, line), w)) in lines.iter().zip(&widths).enumerate() {
                let (a, d, biggest) = metrics(*first, line.len());
                baseline = if i == 0 { self.y + a } else { baseline + biggest * space };
                last_descent = d;
                // justified in a box: each line filled to its width (a paragraph's last line as
                // the choice says), the room shared between its spaces
                let last_of_paragraph = lines.get(i + 1).is_none_or(|(next, _)| *next != *first + line.len());
                let justify = self.justify.filter(|_| box_width.is_some());
                let fill = justify.is_some_and(|j| j == 3 || !last_of_paragraph);
                let kept = line.iter().rposition(|c| *c != ' ').map_or(0, |p| p + 1);
                let gaps = line.iter().take(kept).filter(|c| **c == ' ').count();
                if fill && gaps > 0 && wide > *w {
                    let extra = (wide - w) / gaps as f32;
                    let mut x = self.x;
                    let mut start = 0;
                    while start < line.len() {
                        let end = line.iter().skip(start).position(|c| *c == ' ').map_or(line.len(), |p| start + p + 1);
                        let run = line.get(start..end).unwrap_or_default();
                        x += place_run(&mut out, run, *first + start, x, baseline, false);
                        if end <= kept && run.last() == Some(&' ') {
                            x += extra;
                        }
                        start = end;
                    }
                    continue;
                }
                let align = match justify {
                    Some(0) => TextAlign::Left,
                    Some(1) => TextAlign::Centre,
                    Some(2) => TextAlign::Right,
                    _ => self.align,
                };
                let x = self.x
                    + match align {
                        TextAlign::Left => 0.0,
                        TextAlign::Centre => (wide - w) / 2.0,
                        TextAlign::Right => wide - w,
                    };
                place_run(&mut out, line, *first, x, baseline, false);
            }
            let bottom = if lines.is_empty() { self.y + ascent + descent } else { baseline + last_descent };
            // a box keeps its own size whatever it holds (measured)
            let bottom = self.frame_size().map_or(bottom, |f| self.y + f.1);
            return (out, [self.x, self.y, self.x + wide, bottom]);
        }
        // down: columns right to left, each as long as it runs from the top
        let first_axis = self.x - DOWN_PRESS_RIGHT * px;
        let mut longest = 0.0f32;
        for (i, (first, chars)) in lines.iter().enumerate() {
            let axis = first_axis - i as f32 * pitch;
            let mut y = self.y;
            let mut k = 0;
            while let Some(&c) = chars.get(k) {
                let half = half_width(c);
                let end = if half {
                    chars.iter().skip(k).position(|c| !half_width(*c)).map_or(chars.len(), |n| k + n)
                } else {
                    k + 1
                };
                let run = chars.get(k..end).unwrap_or_default();
                if half && end - k > UPRIGHT_RUN {
                    // on its side, its height (ascent and descent) centred on the column
                    y += place_run(&mut out, run, first + k, axis - (ascent - descent) / 2.0, y, true);
                } else {
                    // upright, side by side in an em-tall cell centred on the column
                    let w = width_of(run, first + k);
                    place_run(&mut out, run, first + k, axis - w / 2.0, y + ascent, false);
                    y += px;
                }
                k = end;
            }
            longest = longest.max(y - self.y);
        }
        let n = lines.len().max(1) as f32;
        let right = first_axis + pitch / 2.0;
        let left = first_axis - (n - 1.0) * pitch - pitch / 2.0;
        (out, [left, self.y, right, self.y + longest.max(px)])
    }

    /// The box the text fills, canvas pixels at `dpi`: (x0, y0, x1, y1).
    pub fn bounds(&self, dpi: u32) -> [f32; 4] {
        self.set_out(&self.faces(), dpi).1
    }

    /// The box of each character from `start` to `end` (a selection, in characters; line breaks
    /// have none), canvas pixels at `dpi`: (x0, y0, x1, y1).
    pub fn char_boxes(&self, start: usize, end: usize, dpi: u32) -> Vec<[f32; 4]> {
        let (a, b) = (start.min(end), start.max(end));
        let faces = self.faces();
        let (placed, _) = self.set_out(&faces, dpi);
        placed
            .iter()
            .filter(|p| p.index >= a && p.index < b)
            .filter_map(|p| {
                let font = faces.font(p.face)?;
                let m = font.as_scaled(em_scale(font, p.px));
                let (ascent, descent, adv) = (m.ascent(), -m.descent(), m.h_advance(p.id));
                Some(if p.turned {
                    [p.x - descent, p.y, p.x + ascent, p.y + adv]
                } else {
                    [p.x, p.y - ascent, p.x + adv, p.y + descent]
                })
            })
            .collect()
    }

    /// The place between characters nearest canvas point (`x`, `y`) at `dpi` (0 before the
    /// first, the character count after the last): on the line under the point, the nearer side
    /// of the character it falls on (a turned text read upright).
    pub fn index_at(&self, x: f32, y: f32, dpi: u32) -> usize {
        let (x, y) = if self.turn() != 0.0 { self.upright_point(x, y, dpi) } else { (x, y) };
        let n = self.text.chars().count();
        let faces = self.faces();
        let (placed, _) = self.set_out(&faces, dpi);
        let mut best: Option<(f32, usize)> = None;
        for p in &placed {
            let Some(font) = faces.font(p.face) else { continue };
            let m = font.as_scaled(em_scale(font, p.px));
            let (ascent, descent, adv) = (m.ascent(), -m.descent(), m.h_advance(p.id));
            // across the line (its band) and along it (which half of the character)
            let (across, along, start, len) = if p.turned {
                (((p.x - descent) - x).max(x - (p.x + ascent)).max(0.0), y, p.y, adv)
            } else {
                (((p.y - ascent) - y).max(y - (p.y + descent)).max(0.0), x, p.x, adv)
            };
            let side = if along < start + len / 2.0 { p.index } else { p.index + 1 };
            let off = if along < start {
                start - along
            } else if along > start + len {
                along - start - len
            } else {
                0.0
            };
            let score = across * 1000.0 + off;
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, side));
            }
        }
        best.map_or(n, |(_, i)| i.min(n))
    }

    /// The text drawn onto a clear `width` × `height` raster at `dpi` (turned as it is).
    pub fn render(&self, width: u32, height: u32, dpi: u32) -> Raster {
        let angle = self.turn();
        if angle == 0.0 {
            return self.render_upright(width, height, dpi, (0, 0));
        }
        // set upright on a raster round its box, then each pixel of where it turns to looks back
        // into that (bilinear, the colours premultiplied)
        let [x0, y0, x1, y1] = self.bounds(dpi);
        let margin = (self.size_px(dpi) * 0.5).ceil().max(4.0);
        let (ox, oy) = ((x0 - margin).floor() as i64, (y0 - margin).floor() as i64);
        let (uw, uh) = ((x1 + margin).ceil() as i64 - ox, (y1 + margin).ceil() as i64 - oy);
        let mut out = Raster::new(width, height);
        if !(1..=20_000).contains(&uw) || !(1..=20_000).contains(&uh) {
            return out;
        }
        let up = self.render_upright(uw as u32, uh as u32, dpi, (ox, oy));
        let corners = [
            (x0 - margin, y0 - margin),
            (x1 + margin, y0 - margin),
            (x1 + margin, y1 + margin),
            (x0 - margin, y1 + margin),
        ]
        .map(|(x, y)| self.turned_point(x, y, dpi));
        let (mut lx, mut ly, mut hx, mut hy) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for (x, y) in corners {
            (lx, ly, hx, hy) = (lx.min(x), ly.min(y), hx.max(x), hy.max(y));
        }
        if ![lx, ly, hx, hy].iter().all(|v| v.is_finite()) {
            return out;
        }
        let (bx0, bx1) = (lx.floor().max(0.0) as u32, hx.ceil().clamp(0.0, width as f32) as u32);
        let (by0, by1) = (ly.floor().max(0.0) as u32, hy.ceil().clamp(0.0, height as f32) as u32);
        let sample = |x: i64, y: i64| -> [f32; 4] {
            if x < 0 || y < 0 || x >= uw || y >= uh {
                return [0.0; 4];
            }
            up.pixel(x as u32, y as u32).map(f32::from)
        };
        for py in by0..by1 {
            for px in bx0..bx1 {
                let (ux, uy) = self.upright_point(px as f32 + 0.5, py as f32 + 0.5, dpi);
                let (fx, fy) = (ux - ox as f32 - 0.5, uy - oy as f32 - 0.5);
                let (ix, iy) = (fx.floor() as i64, fy.floor() as i64);
                let (tx, ty) = (fx - fx.floor(), fy - fy.floor());
                let mut v = [0.0f32; 4];
                for (dx, dy, w) in
                    [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)]
                {
                    let s = sample(ix + dx, iy + dy);
                    for (o, c) in v.iter_mut().zip(s) {
                        *o += c * w;
                    }
                }
                if v[3] > 0.5 {
                    out.set_pixel(px, py, v.map(|c| c.round().clamp(0.0, 255.0) as u8));
                }
            }
        }
        out.drop_clear_tiles();
        out
    }

    /// The text drawn upright onto a clear `width` × `height` raster at `dpi`, the canvas point
    /// `shift` at its top left.
    fn render_upright(&self, width: u32, height: u32, dpi: u32, shift: (i64, i64)) -> Raster {
        let mut r = Raster::new(width, height);
        let faces = self.faces();
        let (placed, _) = self.set_out(&faces, dpi);
        // a box hides what runs past it (measured: a line past its foot cut at the box's edge)
        let clip = self.frame_size().map(|(w, h)| {
            let (x0, y0) = (self.x.floor() as i64, self.y.floor() as i64);
            (x0, y0, (self.x + w).ceil() as i64, (self.y + h).ceil() as i64)
        });
        let mut plot = |c: Rgba, cx: i64, cy: i64, cover: f32| {
            if let Some((x0, y0, x1, y1)) = clip
                && (cx < x0 - 2 || cy < y0 || cx >= x1 + 2 || cy >= y1)
            {
                return;
            }
            let (cx, cy) = (cx - shift.0, cy - shift.1);
            if cx < 0 || cy < 0 || cx >= i64::from(width) || cy >= i64::from(height) {
                return;
            }
            let a = (cover.clamp(0.0, 1.0) * c.a).clamp(0.0, 1.0);
            if a <= 0.0 {
                return;
            }
            let (cx, cy) = (cx as u32, cy as u32);
            // glyphs may overlap a little: the stronger coverage wins
            let was = r.pixel(cx, cy);
            if f32::from(was[3]) / 255.0 >= a {
                return;
            }
            let byte = |v: f32| (v * a * 255.0).round().clamp(0.0, 255.0) as u8;
            r.set_pixel(cx, cy, [byte(c.r), byte(c.g), byte(c.b), (a * 255.0).round() as u8]);
        };
        for p in placed.iter().copied() {
            let Some(font) = faces.font(p.face) else { continue };
            let px = p.px;
            let c = self.style_at(p.index).colour.clamped();
            let scale = em_scale(font, px);
            let (fake_bold, fake_italic) = faces.fakes(p.face);
            if p.turned {
                // drawn across from the origin, then turned a quarter clockwise about it: right
                // becomes down, down becomes left
                let (ox, oy) = (p.x.round() as i64, p.y.round() as i64);
                let Some(o) = font.outline_glyph(p.id.with_scale_and_position(scale, point(0.0, 0.0))) else {
                    continue;
                };
                let b = o.px_bounds();
                o.draw(|gx, gy, cover| {
                    let (u, v) = (b.min.x as i64 + i64::from(gx), b.min.y as i64 + i64::from(gy));
                    plot(c, ox - v - 1, oy + u, cover);
                });
            } else {
                // a bold the face lacks: each glyph drawn again a little to the right
                let bold_shift = if fake_bold { (px / 30.0).max(0.5) } else { 0.0 };
                for shift in if bold_shift > 0.0 { vec![0.0, bold_shift] } else { vec![0.0] } {
                    let Some(o) = font.outline_glyph(p.id.with_scale_and_position(scale, point(p.x + shift, p.y)))
                    else {
                        continue;
                    };
                    let b = o.px_bounds();
                    o.draw(|gx, gy, cover| {
                        let (x, y) = (b.min.x as i64 + i64::from(gx), b.min.y as i64 + i64::from(gy));
                        if fake_italic {
                            // slanted about the baseline, split between the two pixels it falls on
                            let dx = SLANT * (p.y - (y as f32 + 0.5));
                            let (whole, part) = (dx.floor(), dx - dx.floor());
                            plot(c, x + whole as i64, y, cover * (1.0 - part));
                            plot(c, x + whole as i64 + 1, y, cover * part);
                        } else {
                            plot(c, x, y, cover);
                        }
                    });
                }
            }
        }
        // underline and strike: a line under (or through) each character that has it (across
        // only), the characters' pieces joining up
        if !self.vertical {
            for p in placed.iter().filter(|p| !p.turned) {
                let st = self.style_at(p.index);
                if !(st.underline || st.strike) {
                    continue;
                }
                let px = p.px;
                let thick = (px * STYLE_LINE).round().max(1.0);
                let c = st.colour.clamped();
                let Some(font) = faces.font(p.face) else { continue };
                let end = p.x + font.as_scaled(em_scale(font, px)).h_advance(p.id);
                let mut tops = Vec::new();
                if st.underline {
                    tops.push((p.y + px * UNDERLINE_GAP).round());
                }
                if st.strike {
                    tops.push((p.y - px * STRIKE_TOP).round());
                }
                for top in tops {
                    for y in top as i64..(top + thick) as i64 {
                        for x in p.x.round() as i64..end.round() as i64 {
                            plot(c, x, y, 1.0);
                        }
                    }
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

    fn ink(r: &Raster) -> crate::geom::IRect {
        r.painted_bounds()
    }

    #[test]
    fn text_is_drawn_in_its_colour_from_its_corner() {
        let t = TextBox::new("Hello\nHi", 10.0, 10.0, 24.0, Rgba::BLACK);
        // 24 pt at 72 dpi: 24 px
        assert_eq!(t.size_px(72), 24.0);
        let r = t.render(200, 100, 72);
        let painted = ink(&r);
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
        let blank = TextBox::new("  \n", 0.0, 0.0, 9.0, Rgba::BLACK);
        // named by what it says, its lines joined (measured)
        assert_eq!((t.name(), blank.name()), ("Hello Hi".to_owned(), "Text".to_owned()));
        // nothing outside the canvas
        let off = TextBox { x: 500.0, ..t };
        assert!(off.render(200, 100, 72).is_clear());
    }

    #[test]
    fn lines_stand_the_stored_spacing_apart_and_the_em_is_the_size() {
        // 30 pt at 72 dpi: lines 36 px apart (120 %), as measured
        let one = TextBox::new("H", 10.0, 10.0, 30.0, Rgba::BLACK);
        let two = TextBox::new("H\nH", 10.0, 10.0, 30.0, Rgba::BLACK);
        assert_eq!(one.pitch(72), 36.0);
        let (a, b) = (ink(&one.render(200, 200, 72)), ink(&two.render(200, 200, 72)));
        assert_eq!(b.y1 - a.y1, 36, "{a:?} {b:?}");
        // the em is the size: Inter's capital H stands about 0.73 em (22 px at 30)
        let cap = a.y1 - a.y0;
        assert!((20..=24).contains(&cap), "{cap}");
        // its top sits under the press by the face's ascent less the cap height
        assert!(a.y0 > 10 && a.y0 < 22, "{a:?}");
        // an empty line still takes its place
        let gap = TextBox::new("H\n\nH", 10.0, 10.0, 30.0, Rgba::BLACK);
        assert_eq!(ink(&gap.render(200, 200, 72)).y1 - a.y1, 72);
    }

    #[test]
    fn a_text_box_wraps_its_lines_at_its_width() {
        let words = "one two three four five six";
        let mut t = TextBox::new(words, 10.0, 10.0, 30.0, Rgba::BLACK);
        // a box narrower than the text: several lines, as wide as the box
        t.frame = Some((150.0, 300.0));
        let b = t.bounds(72);
        assert!((b[2] - b[0] - 150.0).abs() < 1e-3, "{b:?}");
        // three lines or more, the box 300 high whatever it holds
        assert!((b[3] - b[1] - 300.0).abs() < 1e-3, "{b:?}");
        let rows: Vec<f32> = t.char_boxes(0, words.chars().count(), 72).iter().map(|c| c[1]).collect();
        let mut tops = rows.clone();
        tops.dedup_by(|a, b| (*a - *b).abs() < 1.0);
        assert!(tops.len() >= 3, "{tops:?}");
        // every character lies inside the box: words aren't cut
        for c in t.char_boxes(0, words.chars().count(), 72) {
            assert!(c[2] <= b[2] + 1.0, "{c:?} past {b:?}");
        }
        // a word longer than the box breaks inside it
        let mut long = TextBox::new("abcdefghijklmnopqrstuvwxyz", 0.0, 0.0, 30.0, Rgba::BLACK);
        long.frame = Some((60.0, 1000.0));
        let lb: Vec<f32> = long.char_boxes(0, 26, 72).iter().map(|c| c[2]).collect();
        assert!(lb.iter().all(|x1| *x1 <= 61.0), "{lb:?}");
        // a box wider than the text keeps one line, and the box's own size
        t.frame = Some((2000.0, 100.0));
        let w = t.bounds(72);
        assert!((w[3] - w[1] - 100.0).abs() < 1e-3 && (w[2] - w[0] - 2000.0).abs() < 1e-3);
        // what runs past the box's foot isn't drawn
        let mut short = TextBox::new(words, 0.0, 0.0, 30.0, Rgba::BLACK);
        short.frame = Some((150.0, 40.0));
        let r = short.render(300, 300, 72);
        assert!((0..300).all(|x| r.pixel(x, 60)[3] == 0 && r.pixel(x, 120)[3] == 0));
        assert!((0..150).any(|x| r.pixel(x, 20)[3] > 0));
        assert!(short.contains(140.0, 35.0, 72) && !short.contains(160.0, 35.0, 72));
        // centred in the box
        t.align = TextAlign::Centre;
        let first = t.char_boxes(0, 1, 72)[0];
        assert!(first[0] > 700.0 && first[0] < 1000.0, "{first:?}");
    }

    #[test]
    fn a_turned_text_turns_about_its_box_middle() {
        let mut t = TextBox::new("Wide line of text", 100.0, 100.0, 30.0, Rgba::BLACK);
        t.frame = Some((300.0, 40.0));
        let upright = ink(&t.render(600, 600, 72));
        assert!(upright.width() > upright.height() * 3, "{upright:?}");
        // a quarter turn: tall and narrow, about the same middle (measured: the box's middle stays)
        t.angle = std::f32::consts::FRAC_PI_2;
        let turned = ink(&t.render(600, 600, 72));
        assert!(turned.height() > turned.width() * 3, "{turned:?}");
        let mid = |r: crate::geom::IRect| ((r.x0 + r.x1) as f32 / 2.0, (r.y0 + r.y1) as f32 / 2.0);
        let (a, b) = (mid(upright), mid(turned));
        let (cx, cy) = t.pivot(72);
        assert!((cx - 250.0).abs() < 1e-3 && (cy - 120.0).abs() < 1e-3);
        assert!((b.0 - cx).abs() < 12.0 && (b.1 - cy).abs() < 40.0, "{a:?} {b:?}");
        // where it lies is told turned too
        assert!(t.contains(250.0, 260.0, 72) && !t.contains(380.0, 120.0, 72));
        let (x, y) = t.turned_point(400.0, 100.0, 72);
        assert!((x - 270.0).abs() < 1e-3 && (y - 270.0).abs() < 1e-3, "{x} {y}");
        let (u, v) = t.upright_point(x, y, 72);
        assert!((u - 400.0).abs() < 1e-3 && (v - 100.0).abs() < 1e-3);
        // corners in order, a pad out
        let c = t.corners(72, 5.0);
        assert!((c[0].0 - 275.0).abs() < 1e-3 && (c[0].1 - (-35.0)).abs() < 1e-3, "{c:?}");
        // an unusable turn draws upright
        t.angle = f32::NAN;
        assert_eq!(ink(&t.render(600, 600, 72)), upright);
    }

    #[test]
    fn lines_line_up_left_centred_or_right_in_the_box() {
        let mut t = TextBox::new("Wide line\nI", 10.0, 10.0, 30.0, Rgba::BLACK);
        let bounds = t.bounds(72);
        let short_x = |t: &TextBox| {
            let r = t.render(400, 200, 72);
            // the second line's ink, alone in its band of rows
            (50..80u32)
                .flat_map(|y| (0..400u32).map(move |x| (x, y)))
                .filter(|(x, y)| r.pixel(*x, *y)[3] > 128)
                .map(|(x, _)| x)
                .min()
                .unwrap_or(0)
        };
        let left = short_x(&t);
        t.align = TextAlign::Centre;
        let centre = short_x(&t);
        t.align = TextAlign::Right;
        let right = short_x(&t);
        assert!(left < centre && centre < right, "{left} {centre} {right}");
        // the box stays put whatever the alignment
        assert_eq!(t.bounds(72), bounds);
        assert!((bounds[0] - 10.0).abs() < 1e-3 && bounds[2] > 100.0);
        assert!((right as f32 - (bounds[2] - 12.0)).abs() < 8.0, "{right} {bounds:?}");
    }

    #[test]
    fn down_columns_run_right_to_left_with_short_runs_upright_and_long_ones_on_their_side() {
        // measured: a press at 30 pt: "Ab" upright side by side in the first column, "Cdefgh" on
        // its side in the next one, 36 px to the left
        let mut t = TextBox::new("Ab\nCdefgh", 300.0, 100.0, 30.0, Rgba::BLACK);
        t.vertical = true;
        let r = t.render(400, 400, 72);
        let col_ink = |x0: u32, x1: u32| {
            let mut b = (u32::MAX, 0u32, u32::MAX, 0u32);
            for y in 0..400u32 {
                for x in x0..x1 {
                    if r.pixel(x, y)[3] > 128 {
                        b = (b.0.min(x), b.1.max(x), b.2.min(y), b.3.max(y));
                    }
                }
            }
            b
        };
        // the first column, centred 7.5 px left of the press: "Ab" a line tall
        let first = col_ink(272, 330);
        assert!(first.0 < first.1, "{first:?}");
        assert!(first.3 - first.2 <= 26, "upright: {first:?}");
        assert!(first.2 >= 100 && first.2 < 112, "{first:?}");
        // the second: as wide as an ascent and descent, as long as the run's advance
        let second = col_ink(220, 272);
        assert!(second.1 - second.0 >= 24 && second.1 - second.0 <= 34, "{second:?}");
        assert!(second.3 - second.2 > 70, "on its side: {second:?}");
        let mid1 = (first.0 + first.1) as f32 / 2.0;
        let mid2 = (second.0 + second.1) as f32 / 2.0;
        assert!((mid1 - mid2 - 36.0).abs() < 4.0, "{mid1} {mid2}");
        assert!((mid1 - (300.0 - 7.5)).abs() < 4.0, "{mid1}");
        // the box: from the last column's left to the first's right
        let b = t.bounds(72);
        assert!(b[2] > mid1 && b[0] < mid2 && b[1] == 100.0 && b[3] > 170.0, "{b:?}");
    }

    #[test]
    fn half_and_full_width_are_told_apart() {
        assert!(half_width('A') && half_width('é') && half_width(' '));
        assert!(!half_width('漢') && !half_width('あ') && !half_width('Ａ'));
        assert_eq!(TextAlign::from_code(TextAlign::Right.code()), TextAlign::Right);
        assert_eq!(TextAlign::from_code(9), TextAlign::Left);
    }

    #[test]
    fn selected_characters_take_a_style_alone_and_typing_follows_the_one_before() {
        // measured: bold on three selected characters makes only those bold
        let mut t = TextBox::new("Hillside", 10.0, 10.0, 30.0, Rgba::BLACK);
        let plain = t.render(300, 80, 72);
        let boxes = t.char_boxes(0, 8, 72);
        assert_eq!(boxes.len(), 8);
        assert!(boxes.windows(2).all(|w| w[0][2] <= w[1][0] + 0.01), "{boxes:?}");
        t.set_style(2, 5, 0, true);
        assert_eq!(t.styles.len(), 8);
        assert!(t.style_on(2, 5, 0) && !t.style_on(0, 3, 0) && !t.style_on(0, 0, 0));
        assert!(!t.style_at(1).bold && t.style_at(2).bold && t.style_at(4).bold && !t.style_at(5).bold);
        let bold = t.render(300, 80, 72);
        // the first two characters drawn as before, the selected ones heavier
        let ink = |r: &Raster, x0: f32, x1: f32| {
            (0..80u32)
                .flat_map(|y| (x0.max(0.0) as u32..x1 as u32).map(move |x| (x, y)))
                .map(|(x, y)| u32::from(r.pixel(x, y)[3]))
                .sum::<u32>()
        };
        let (a, b) = (boxes[0][0], boxes[1][2] - 1.0);
        assert_eq!(ink(&plain, a, b), ink(&bold, a, b));
        assert!(ink(&bold, boxes[2][0], boxes[4][2]) > ink(&plain, boxes[2][0], boxes[4][2]) * 11 / 10);
        // typed after a bold character: bold; typed at the start: as the first character
        t.replace_text("HilXlside");
        assert_eq!(t.styles.len(), 9);
        assert!(t.style_at(2).bold && t.style_at(3).bold && !t.style_at(1).bold);
        t.replace_text("HilXls");
        assert_eq!(t.styles.len(), 6);
        assert!(t.style_at(4).bold && t.style_at(5).bold && !t.style_at(1).bold);
        t.replace_text("YHilXls");
        assert!(!t.style_at(0).bold && t.style_at(3).bold);
        // nothing selected: the whole text; all alike, kept as the text's own
        t.set_style(0, 0, 0, true);
        assert!(t.styles.is_empty() && t.bold && t.style_on(0, 0, 0));
        t.set_style(1, 3, 2, true);
        assert!(t.style_on(1, 3, 2) && !t.style_on(0, 7, 2));
        t.set_style(0, 7, 2, true);
        assert!(t.styles.is_empty() && t.underline);
        // the bits as files keep them
        let s = CharStyle { bold: true, italic: false, underline: true, strike: true, ..t.base_style() };
        assert_eq!(CharStyle::from_bits(s.bits(), t.base_style()), s);
        assert_eq!(s.bits(), 13);
    }

    #[test]
    fn selected_characters_take_their_own_size_colour_and_face() {
        // measured: size 60 on three of eight characters grows only those, one baseline for the
        // line at the biggest characters' ascent, the box's top kept and its bottom lower
        let mut t = TextBox::new("ABCDEFGH", 10.0, 10.0, 30.0, Rgba::BLACK);
        let before = t.bounds(72);
        let small = t.char_boxes(0, 8, 72);
        t.set_size(5, 8, 60.0);
        assert_eq!(t.styles.len(), 8);
        assert!((t.size_of(5, 8) - 60.0).abs() < 1e-6 && (t.size_of(0, 2) - 30.0).abs() < 1e-6);
        assert!((t.size_of(0, 0) - 30.0).abs() < 1e-6, "nothing selected: the text's own");
        let after = t.bounds(72);
        assert!((after[1] - before[1]).abs() < 1e-3 && after[3] > before[3] + 25.0, "{before:?} {after:?}");
        let boxes = t.char_boxes(0, 8, 72);
        // the big characters twice as tall; every character on one baseline (their boxes' bottoms
        // a descent apart, the small ones' bottom below the line's baseline only by theirs)
        let tall = |b: &[f32; 4]| b[3] - b[1];
        assert!((tall(&boxes[6]) / tall(&boxes[1]) - 2.0).abs() < 0.01);
        let font = FontRef::try_from_slice(fonts::BUILT_IN).expect("built in");
        let (a30, a60) =
            (font.as_scaled(em_scale(&font, 30.0)).ascent(), font.as_scaled(em_scale(&font, 60.0)).ascent());
        let baseline_small = boxes[1][1] + a30;
        let baseline_big = boxes[6][1] + a60;
        assert!((baseline_small - baseline_big).abs() < 0.01 && (baseline_big - (10.0 + a60)).abs() < 0.01);
        assert!(boxes[1][1] > small[1][1] + 20.0, "the small ones moved down with the baseline");
        // colour: only the selected ones
        t.set_colour(0, 2, Rgba::new(1.0, 0.0, 0.0, 1.0));
        let r = t.render(400, 120, 72);
        let reds = |x0: f32, x1: f32| {
            (0..120u32)
                .flat_map(|y| (x0 as u32..x1 as u32).map(move |x| (x, y)))
                .filter(|(x, y)| {
                    let p = r.pixel(*x, *y);
                    p[3] > 200 && p[0] > 200 && p[1] < 40
                })
                .count()
        };
        assert!(reds(boxes[0][0], boxes[1][2]) > 20 && reds(boxes[3][0], boxes[7][2]) == 0);
        // a face: kept by number, the text's own staying
        t.set_font(2, 3, "NoSuchFace");
        assert_eq!((t.font_of(2, 3), t.font_of(0, 1), t.faces.len()), ("NoSuchFace", "", 1));
        // nothing selected: the whole text, its characters' own looks made one
        t.set_size(0, 0, 40.0);
        assert!(t.styles.iter().all(|s| (s.size - 40.0).abs() < 1e-6) && (t.size - 40.0).abs() < 1e-6);
        t.set_colour(0, 0, Rgba::BLACK);
        t.set_font(0, 0, "");
        assert!(t.styles.is_empty() && t.faces.is_empty(), "{:?}", t.styles.first());
        // typed after a big character: big
        let mut u = TextBox::new("ab", 0.0, 0.0, 30.0, Rgba::BLACK);
        u.set_size(1, 2, 50.0);
        u.replace_text("abc");
        assert!((u.style_at(2).size - 50.0).abs() < 1e-6);
    }

    #[test]
    fn styles_thicken_slant_and_line_the_text() {
        let plain = TextBox::new("Hill", 10.0, 10.0, 30.0, Rgba::BLACK);
        let ink_of = |t: &TextBox| {
            let r = t.render(200, 80, 72);
            (0..80).flat_map(|y| (0..200).map(move |x| (x, y))).map(|(x, y)| u32::from(r.pixel(x, y)[3])).sum::<u32>()
        };
        let base = ink_of(&plain);
        // bold (the built-in face has no bold: thickened) inks more
        let bold = TextBox { bold: true, ..plain.clone() };
        assert!(ink_of(&bold) > base + base / 10);
        // italic slants: the top of the H's left stroke moves right, its foot stays
        let italic = TextBox { italic: true, ..plain.clone() };
        let first_x = |r: &Raster, y: u32| (0..200).find(|x| r.pixel(*x, y)[3] > 128);
        let (pr, ir) = (plain.render(200, 80, 72), italic.render(200, 80, 72));
        let top = ink(&pr).y0 as u32 + 1;
        let foot = ink(&pr).y1 as u32 - 1;
        assert!(first_x(&ir, top).unwrap_or(0) > first_x(&pr, top).unwrap_or(0) + 2);
        assert!(first_x(&ir, foot).unwrap_or(0) <= first_x(&pr, foot).unwrap_or(0) + 1);
        // underline: a 2 px line from 1 px under the baseline at 30 px; strike 0.4 em above it
        let under = TextBox { underline: true, ..plain.clone() };
        let ur = under.render(200, 80, 72);
        let font = FontRef::try_from_slice(fonts::BUILT_IN).expect("built in");
        let ascent = font.as_scaled(em_scale(&font, 30.0)).ascent();
        let baseline = (10.0 + ascent).round() as u32;
        let solid_row = |r: &Raster, y: u32| (12..36).all(|x| r.pixel(x, y)[3] == 255);
        assert!(solid_row(&ur, baseline + 1) && solid_row(&ur, baseline + 2) && !solid_row(&ur, baseline + 3));
        let strike = TextBox { strike: true, ..plain };
        let sr = strike.render(200, 80, 72);
        assert!(solid_row(&sr, baseline - 12) && solid_row(&sr, baseline - 11));
    }

    #[test]
    fn a_point_finds_the_nearest_place_between_characters() {
        let t = TextBox::new(
            "ab
cd",
            10.0,
            10.0,
            24.0,
            Rgba::BLACK,
        );
        let boxes = t.char_boxes(0, 5, 72);
        let mid = |b: [f32; 4]| ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let (ax, ay) = mid(boxes[0]);
        // the left half of "a": before it; its right half: after it
        assert_eq!(t.index_at(ax - 2.0, ay, 72), 0);
        assert_eq!(t.index_at(ax + 2.0, ay, 72), 1);
        // the second line's "d", and past the end
        let (dx, dy) = mid(boxes[3]);
        assert_eq!(t.index_at(dx + 2.0, dy, 72), 5);
        assert_eq!(t.index_at(dx + 200.0, dy, 72), 5);
        assert_eq!(t.index_at(boxes[2][0] - 50.0, dy, 72), 3);
    }

    #[test]
    fn justified_lines_fill_their_box_but_the_last() {
        let mut t = TextBox::new("one two three four five six seven", 10.0, 10.0, 24.0, Rgba::BLACK);
        t.frame = Some((200.0, 200.0));
        let right_end = |t: &TextBox, line: usize| {
            let (placed, _) = t.set_out(&t.faces(), 72);
            let ys: Vec<f32> = {
                let mut v: Vec<f32> = placed.iter().map(|p| p.y).collect();
                v.dedup();
                v
            };
            let y = ys[line];
            placed
                .iter()
                .filter(|p| p.y == y && t.text.chars().nth(p.index) != Some(' '))
                .map(|p| p.x)
                .fold(0.0f32, f32::max)
        };
        let plain = right_end(&t, 0);
        t.justify = Some(0);
        let filled = right_end(&t, 0);
        // the first line now reaches nearer the box's right side; the last stays where it was
        assert!(filled > plain + 5.0, "{plain} {filled}");
        let (placed, _) = t.set_out(&t.faces(), 72);
        let lines = {
            let mut v: Vec<f32> = placed.iter().map(|p| p.y).collect();
            v.dedup();
            v.len()
        };
        t.justify = None;
        let last_plain = right_end(&t, lines - 1);
        t.justify = Some(0);
        assert!((right_end(&t, lines - 1) - last_plain).abs() < 0.01);
        // every line filled: a last (here only) line of two words too
        let mut one = TextBox::new("one two", 10.0, 10.0, 24.0, Rgba::BLACK);
        one.frame = Some((300.0, 100.0));
        one.justify = Some(0);
        let short = right_end(&one, 0);
        one.justify = Some(3);
        assert!(right_end(&one, 0) > short + 50.0);
    }
}
